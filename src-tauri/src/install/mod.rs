pub mod gc;
pub mod package;
pub mod planner;
pub mod transaction;
pub mod version;

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Instant;
use std::collections::BTreeMap;

use chrono::Local;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter};

use crate::error::{AppError, AppResult};
use crate::forge::{manifest, registry::Store};
use crate::fsx;
use crate::game::{apiversion, detect::GamePaths, process};
use crate::github::client::GithubClient;
use crate::github::ratelimit::now_unix;
use crate::model::catalog::AddonCard;
use crate::model::registry::{InstalledAddon, InstalledPackage};
use crate::model::task::{TaskKind, TaskProgress, TaskState};
use crate::xdb::{builder, merge};
use crate::github::assets;
use crate::config;

use planner::{Plan, PlanNode, Target};
use transaction::Transaction;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TaskSummary {
    pub task_id: String,
    pub kind: TaskKind,
    pub addon_id: String,
    pub installed: Vec<String>,
    pub removed: Vec<String>,
    pub bytes: u64,
    pub issues: Vec<String>,
    pub trash_token: Option<String>
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct TrashMeta {
    folder: String,
    record: Option<InstalledAddon>
}

pub struct InstallService {
    client: Arc<GithubClient>,
    cache: PathBuf,
    busy: AtomicBool,
    cancel: AtomicBool
}

fn kind_label(kind: TaskKind) -> &'static str {
    match kind {
        TaskKind::Install => "install",
        TaskKind::Update => "update",
        TaskKind::Remove => "remove",
        TaskKind::Fix => "fix",
        TaskKind::Toggle => "toggle"
    }
}

fn safe_folder(value: &str, fallback: &str) -> String {
    let clean = value.trim();
    let invalid = clean.is_empty()
        || clean.contains('/')
        || clean.contains('\\')
        || clean.contains("..")
        || clean.contains(':');
    if invalid {
        fallback.to_string()
    } else {
        clean.to_string()
    }
}

fn copy_dir(source: &Path, target: &Path) -> AppResult<()> {
    fsx::ensure_dir(target)?;
    for item in std::fs::read_dir(source)?.flatten() {
        let path = item.path();
        let destination = target.join(item.file_name());
        if path.is_dir() {
            copy_dir(&path, &destination)?;
        } else {
            std::fs::copy(&path, &destination)?;
        }
    }
    Ok(())
}

// Перенос каталога между томами через копирование
fn move_dir(source: &Path, target: &Path) -> AppResult<()> {
    if let Some(parent) = target.parent() {
        fsx::ensure_dir(parent)?;
    }
    match std::fs::rename(source, target) {
        Ok(()) => Ok(()),
        Err(_) => {
            copy_dir(source, target)?;
            std::fs::remove_dir_all(source)?;
            Ok(())
        }
    }
}

/* pub fn pick_version(requested: Option<String>) -> String {
    requested.map(|value| value.trim().to_string()).filter(|value| !value.is_empty()).unwrap_or_else(|| "latest".into())
} */
 
fn pick_allowed(card: &AddonCard, requested: Option<String>) -> AppResult<String> {
    let clean = requested.map(|value| value.trim().to_string()).filter(|value| !value.is_empty());
    let label = format!("{}/{}", card.owner, card.repository);
    match clean {
        Some(value) if !value.eq_ignore_ascii_case("latest") => {
            if card.versions.iter().any(|tag| tag.eq_ignore_ascii_case(&value)) {
                Ok(value)
            } else {
                Err(AppError::Message(format!(
                    "{label}: версия {value} не разрешена ограничением versions в addons.json"
                )))
            }
        }
        _ => card.latest_tag.clone().ok_or_else(|| {
            AppError::Message(format!(
                "{label}: доступных версий нет — релизы отсутствуют либо скрыты ограничением versions"
            ))
        })
    }
}

impl InstallService {
    pub fn new(client: Arc<GithubClient>, cache: PathBuf) -> Self {
        Self { client, cache, busy: AtomicBool::new(false), cancel: AtomicBool::new(false) }
    }

    pub fn is_busy(&self) -> bool {
        self.busy.load(Ordering::SeqCst)
    }

    pub fn cancel(&self) {
        self.cancel.store(true, Ordering::SeqCst);
    }

    fn begin(&self) -> AppResult<()> {
        if process::game_running() {
            return Err(AppError::GameRunning);
        }
        if self.busy.compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst).is_err() {
            return Err(AppError::Message("Задача уже выполняется".into()));
        }
        self.cancel.store(false, Ordering::SeqCst);
        Ok(())
    }

    fn finish(&self) {
        self.busy.store(false, Ordering::SeqCst);
    }

    fn check(&self) -> AppResult<()> {
        if self.cancel.load(Ordering::SeqCst) {
            Err(AppError::Cancelled)
        } else {
            Ok(())
        }
    }

    fn trash_root(&self, paths: &GamePaths) -> PathBuf {
        paths.addons.join(config::TRASH_DIR)
    }

    pub async fn install(
        &self,
        app: &AppHandle,
        paths: &GamePaths,
        card: &AddonCard,
        version: Option<String>,
        kind: TaskKind
    ) -> AppResult<TaskSummary> {
        let picked = pick_allowed(card, version)?;
        self.begin()?;
        let target = Target {
            owner: card.owner.clone(),
            repository: card.repository.clone(),
            version: Some(picked)
        };
        let result = self.execute(app, paths, target, Some(card), kind, true, None).await;
        self.finish();
        result
    }

    pub async fn fix(&self, app: &AppHandle, paths: &GamePaths, folder: &str) -> AppResult<TaskSummary> {
        self.begin()?;
        let result = self.fix_inner(app, paths, folder).await;
        self.finish();
        result
    }

    async fn fix_inner(&self, app: &AppHandle, paths: &GamePaths, folder: &str) -> AppResult<TaskSummary> {
        let store = Store::new(paths.forge_store.clone());
        let registry = store.load_addons()?;
        let record = registry
            .addons
            .iter()
            .find(|item| item.folder.eq_ignore_ascii_case(folder))
            .cloned()
            /* .ok_or_else(|| AppError::AddonMissing(folder.into()))?; */
            .ok_or_else(|| AppError::Message(format!(
                "{folder}: аддон установлен вне каталога, доустановка зависимостей недоступна"
            )))?;
        let target = Target {
            owner: record.owner.clone(),
            repository: record.repository.clone(),
            version: Some(record.version.clone())
        };
        // Пины из записи воспроизводят зафиксированный снимок зависимостей
        self.execute(app, paths, target, None, TaskKind::Fix, false, Some(&record.resolved)).await
    }

    async fn execute(
        &self,
        app: &AppHandle,
        paths: &GamePaths,
        target: Target,
        card: Option<&AddonCard>,
        kind: TaskKind,
        include_addon: bool,
        pins: Option<&BTreeMap<String, String>>
    ) -> AppResult<TaskSummary> {
        let task_id = format!("{}-{}", kind_label(kind), now_unix());
        let store = Store::new(paths.forge_store.clone());
        store.ensure()?;
        let mut issues: Vec<String> = Vec::new();
        let plan = planner::build(&self.client, &store, &target, pins, &mut issues).await?;
        let addon_node = plan.addon.clone().ok_or_else(|| AppError::Message("План пуст".into()))?;
        let addon_id = AddonCard::make_id(&addon_node.owner, &addon_node.repository);
        let total_bytes = plan.total_bytes();
        let total_steps = plan.step_count().max(1);
        let started = Instant::now();

        let report = |state: TaskState, step: u32, label: &str, bytes: u64, error: Option<String>| {
            let percent = if total_bytes == 0 {
                if matches!(state, TaskState::Done) { 100.0 } else { 0.0 }
            } else {
                (bytes as f32 / total_bytes as f32 * 100.0).min(100.0)
            };
            let elapsed = started.elapsed().as_secs_f64().max(0.001);
            let _ = app.emit("task:progress", TaskProgress {
                task_id: task_id.clone(),
                addon_id: addon_id.clone(),
                kind,
                state,
                step_index: step,
                step_total: total_steps,
                step_label: label.to_string(),
                percent,
                bytes_done: bytes,
                bytes_total: total_bytes,
                speed_bps: (bytes as f64 / elapsed) as u64,
                error
            });
        };

        report(TaskState::Running, 0, "Манифесты", 0, None);
        let mut tx = Transaction::new(&self.cache, &task_id)?;
        let outcome = self.apply(paths, &store, &plan, &addon_node, card, kind, include_addon, &mut tx, &report, &mut issues).await;

        match outcome {
            Ok(mut summary) => {
                tx.commit()?;
                summary.issues = issues;
                report(TaskState::Done, total_steps, "Готово", summary.bytes, None);
                let _ = app.emit("task:done", TaskProgress {
                    task_id: summary.task_id.clone(),
                    addon_id: summary.addon_id.clone(),
                    kind,
                    state: TaskState::Done,
                    step_index: total_steps,
                    step_total: total_steps,
                    step_label: "Готово".into(),
                    percent: 100.0,
                    bytes_done: summary.bytes,
                    bytes_total: total_bytes,
                    speed_bps: 0,
                    error: None
                });
                Ok(summary)
            }
            Err(error) => {
                let _ = tx.rollback();
                tx.abandon();
                let state = if matches!(error, AppError::Cancelled) { TaskState::Cancelled } else { TaskState::Failed };
                report(state, 0, "Откат", 0, Some(error.to_string()));
                let _ = app.emit("task:done", TaskProgress {
                    task_id: task_id.clone(),
                    addon_id: addon_id.clone(),
                    kind,
                    state,
                    step_index: 0,
                    step_total: total_steps,
                    step_label: "Откат".into(),
                    percent: 0.0,
                    bytes_done: 0,
                    bytes_total: total_bytes,
                    speed_bps: 0,
                    error: Some(error.to_string())
                });
                Err(error)
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    async fn apply<F>(
        &self,
        paths: &GamePaths,
        store: &Store,
        plan: &Plan,
        addon_node: &PlanNode,
        card: Option<&AddonCard>,
        kind: TaskKind,
        include_addon: bool,
        tx: &mut Transaction,
        report: &F,
        issues: &mut Vec<String>
    ) -> AppResult<TaskSummary>
    where
        F: Fn(TaskState, u32, &str, u64, Option<String>) + Send + Sync
    {
        if !plan.failed.is_empty() {
            return Err(AppError::Message(plan.failed.join("; ")));
        }
        let task_id = format!("{}-{}", kind_label(kind), now_unix());
        let mut installed: Vec<String> = Vec::new();
        let mut bytes_done = 0u64;
        let mut step = 0u32;
        let mut packages_registry = store.load_packages()?;
        let mut addons_registry = store.load_addons()?;

        for node in &plan.packages {
            if node.already {
                continue;
            }
            self.check()?;
            let dir = store.package_dir(&node.owner, &node.name, &node.version);
            let staging = tx.staging().join(node.key().replace(['/', '@'], "_"));
            let label = format!("{} · {}", node.tag, node.package.name);
            let base = bytes_done;
            let step_now = step;
            let on_download = |done: u64, _total: u64| {
                report(TaskState::Running, step_now, &label, base + done, None);
            };
            let archive = assets::package(
                &self.client, &self.cache, &node.owner, &node.repository, &node.version,
                &node.package, &self.cancel, &on_download
            ).await?;

            let unpacked = package::unpack(&archive, &staging, &self.cancel, &|_, _| {})?;
            for file in &unpacked.files {
                tx.put(&staging.join(file), &dir.join(file))?;
            }

            bytes_done += node.package.size;
            step += 1;
            Store::upsert_package(&mut packages_registry, InstalledPackage {
                tag: node.tag.clone(),
                name: node.name.clone(),
                version: node.version.clone(),
                manifest_sha: Some(node.manifest_sha.clone()),
                package_sha: node.package.digest(),
                manifest: Some(crate::model::forge::PackageManifest::from_full(&node.manifest)),
                used_by: Vec::new(),
                files: unpacked.files
            });
            installed.push(node.key());
        }
        store.save_packages(&packages_registry)?;

        let folder = addons_registry.addons.iter()
            .find(|item| item.id.eq_ignore_ascii_case(&addon_node.tag))
            .map(|item| item.folder.clone())
            .unwrap_or_else(|| safe_folder(&addon_node.name, &addon_node.repository));
        let addon_root = paths.addons.join(&folder);
        let manifest_local = addon_node.manifest.clone();

        if include_addon {
            self.check()?;
            if let Some(path) = gc::migrate_legacy(&addon_root)? {
                issues.push(format!("Legacy Packages перенесены: {}", path.display()));
            }
            if let Some(old) = card.and_then(|item| item.repository_old.clone()) {
                let stale = addons_registry.addons.iter()
                    .find(|item| item.owner.eq_ignore_ascii_case(&addon_node.owner) && item.repository.eq_ignore_ascii_case(&old))
                    .cloned();
                if let Some(record) = stale {
                    let _ = self.to_trash(paths, &record.folder, Some(&record))?;
                    addons_registry.addons.retain(|item| item.id != record.id);
                    issues.push(format!(
                        "Прежний аддон {} перенесён в {}",
                        record.repository,
                        config::TRASH_DIR
                    ));
                }
            }
            let previous = addons_registry.addons.iter()
                .find(|item| item.id.eq_ignore_ascii_case(&addon_node.tag))
                .cloned();

            let staging = tx.staging().join("addon");
            let label = format!("{} · {}", addon_node.tag, addon_node.package.name);
            let base = bytes_done;
            let step_now = step;
            let on_download = |done: u64, _total: u64| {
                report(TaskState::Running, step_now, &label, base + done, None);
            };
            let archive = assets::package(
                &self.client, &self.cache, &addon_node.owner, &addon_node.repository, &addon_node.version,
                &addon_node.package, &self.cancel, &on_download
            ).await?;
            let unpacked = package::unpack(&archive, &staging, &self.cancel, &|_, _| {})?;
            for file in &unpacked.files {
                tx.put(&staging.join(file), &addon_root.join(file))?;
            }
            if let Some(record) = &previous {
                for path in &record.files {
                    if !unpacked.files.iter().any(|item| item.eq_ignore_ascii_case(path)) {
                        tx.remove(&addon_root.join(path))?;
                    }
                }
            }

            // Заявленный API сохраняется, расхождение выводится замечанием
            if let Some(actual) = apiversion::read(&paths.root) {
                if let Some(declared) = &manifest_local.require.api {
                    if declared.trim() != actual.trim() {
                        issues.push(format!("require.api {} отличается от клиента {}", declared, actual));
                    }
                }
            }
            let text = manifest::to_text(&manifest_local)?;
            let staged = tx.staging().join("forge.local.json");
            fsx::write_atomic(&staged, text.as_bytes())?;
            tx.put(&staged, &addon_root.join(config::FORGE_FILE))?;

            let enabled = previous.as_ref().map(|item| item.enabled).unwrap_or(true);
            Store::upsert_addon(&mut addons_registry, InstalledAddon {
                id: addon_node.tag.clone(),
                owner: addon_node.owner.clone(),
                repository: addon_node.repository.clone(),
                name: addon_node.name.clone(),
                folder: folder.clone(),
                version: addon_node.version.clone(),
                manifest_sha: Some(addon_node.manifest_sha.clone()),
                package_sha: addon_node.package.digest(),
                enabled,
                installed_at: Local::now().to_rfc3339(),
                require: manifest_local.require.packages.clone(),
                resolved: plan.resolved(),
                files: unpacked.files
            });
            store.save_addons(&addons_registry)?;
            bytes_done += addon_node.package.size;
            step += 1;
            installed.push(addon_node.key());
        }

        let sources: Vec<merge::PackageSource> = plan.packages.iter()
            .map(|node| merge::PackageSource {
                manifest: node.manifest.clone(),
                owner: node.owner.clone(),
                name: node.name.clone(),
                version: node.version.clone()
            })
            .collect();
        let merged = merge::merge(&manifest_local, &sources);
        builder::backup(&addon_root)?;
        builder::apply(&builder::active_path(&addon_root), &merged)?;
        let removed = gc::collect(store, &addons_registry, &mut packages_registry)?;
        
        report(TaskState::Running, step, "Проверка зависимостей", bytes_done, None);
        Ok(TaskSummary {
            task_id,
            kind,
            addon_id: addon_node.tag.clone(),
            installed,
            removed,
            bytes: bytes_done,
            issues: issues.clone(),
            trash_token: None
        })
    }

    fn to_trash(&self, paths: &GamePaths, folder: &str, record: Option<&InstalledAddon>) -> AppResult<String> {
        let source = paths.addons.join(folder);
        if !source.is_dir() {
            return Err(AppError::AddonMissing(folder.into()));
        }
        let stamp = Local::now().format("%Y%m%d_%H%M%S");
        let token = format!("{folder}_{stamp}");
        let root = self.trash_root(paths);
        fsx::ensure_dir(&root)?;
        move_dir(&source, &root.join(&token))?;
        let meta = TrashMeta { folder: folder.to_string(), record: record.cloned() };
        fsx::write_json(&root.join(format!("{token}.json")), &meta)?;
        Ok(token)
    }

    pub async fn remove(&self, app: &AppHandle, paths: &GamePaths, folder: &str) -> AppResult<TaskSummary> {
        self.begin()?;
        let result = self.remove_inner(paths, folder).await;
        self.finish();
        if let Ok(summary) = &result {
            let _ = app.emit("task:done", TaskProgress {
                task_id: summary.task_id.clone(),
                addon_id: summary.addon_id.clone(),
                kind: TaskKind::Remove,
                state: TaskState::Done,
                step_index: 1,
                step_total: 1,
                step_label: "Удалено".into(),
                percent: 100.0,
                bytes_done: 0,
                bytes_total: 0,
                speed_bps: 0,
                error: None
            });
        }
        result
    }

    async fn remove_inner(&self, paths: &GamePaths, folder: &str) -> AppResult<TaskSummary> {
        let store = Store::new(paths.forge_store.clone());
        let mut addons = store.load_addons()?;
        let mut packages = store.load_packages()?;
        let record = addons.addons.iter().find(|item| item.folder.eq_ignore_ascii_case(folder)).cloned();
        let token = self.to_trash(paths, folder, record.as_ref())?;
        let addon_id = record.as_ref().map(|item| item.id.clone()).unwrap_or_else(|| folder.to_string());
        if let Some(value) = &record {
            addons.addons.retain(|item| item.id != value.id);
            store.save_addons(&addons)?;
        }
        let removed = gc::collect(&store, &addons, &mut packages)?;
        Ok(TaskSummary {
            task_id: format!("remove-{}", now_unix()),
            kind: TaskKind::Remove,
            addon_id,
            installed: Vec::new(),
            removed,
            bytes: 0,
            issues: Vec::new(),
            trash_token: Some(token)
        })
    }

    pub async fn restore(&self, app: &AppHandle, paths: &GamePaths, token: &str) -> AppResult<TaskSummary> {
        if token.contains("..") || token.contains('/') || token.contains('\\') {
            return Err(AppError::BadPath(token.into()));
        }
        self.begin()?;
        let result = self.restore_inner(paths, token).await;
        let outcome = match result {
            Ok(summary) => {
                let fix = self.fix_inner(app, paths, &summary.addon_id).await;
                match fix {
                    Ok(extra) => Ok(TaskSummary { issues: extra.issues, ..summary }),
                    Err(error) => {
                        let mut issues = summary.issues.clone();
                        issues.push(format!("Зависимости не восстановлены: {error}"));
                        Ok(TaskSummary { issues, ..summary })
                    }
                }
            }
            Err(error) => Err(error)
        };
        self.finish();
        if let Ok(summary) = &outcome {
            let _ = app.emit("task:done", TaskProgress {
                task_id: summary.task_id.clone(),
                addon_id: summary.addon_id.clone(),
                kind: TaskKind::Install,
                state: TaskState::Done,
                step_index: 1,
                step_total: 1,
                step_label: "Восстановлено".into(),
                percent: 100.0,
                bytes_done: 0,
                bytes_total: 0,
                speed_bps: 0,
                error: None
            });
        }
        outcome
    }

    async fn restore_inner(&self, paths: &GamePaths, token: &str) -> AppResult<TaskSummary> {
        let root = self.trash_root(paths);
        let dir = root.join(token);
        let meta_path = root.join(format!("{token}.json"));
        let text = std::fs::read_to_string(&meta_path)
            .map_err(|_| AppError::NotFound(token.to_string()))?;
        let meta: TrashMeta = crate::jsonx::parse(&text)?;
        let target = paths.addons.join(&meta.folder);
        if target.exists() {
            return Err(AppError::Message("Папка аддона уже существует".into()));
        }
        move_dir(&dir, &target)?;
        let store = Store::new(paths.forge_store.clone());
        let mut addons = store.load_addons()?;
        if let Some(record) = &meta.record {
            Store::upsert_addon(&mut addons, record.clone());
            store.save_addons(&addons)?;
        }
        let _ = std::fs::remove_file(&meta_path);
        Ok(TaskSummary {
            task_id: format!("restore-{}", now_unix()),
            kind: TaskKind::Install,
            addon_id: meta.folder.clone(),
            installed: vec![meta.folder],
            removed: Vec::new(),
            bytes: 0,
            issues: Vec::new(),
            trash_token: None
        })
    }

    pub fn gc(&self, paths: &GamePaths) -> AppResult<Vec<String>> {
        let store = Store::new(paths.forge_store.clone());
        let addons = store.load_addons()?;
        let mut packages = store.load_packages()?;
        gc::collect(&store, &addons, &mut packages)
    }
}