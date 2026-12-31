pub mod addons;
pub mod author;
pub mod model;
pub mod registered;

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use tauri::{AppHandle, Emitter, Manager};
use tokio::sync::RwLock;

use crate::error::{AppError, AppResult};
use crate::fsx;
use crate::github::client::GithubClient;
use crate::github::ratelimit::now_unix;
use crate::jsonx;
use crate::model::catalog::{AddonCard, CatalogEntry};
use crate::model::task::{SyncPhase, SyncProgress};

use self::author::AuthorRepos;

pub use model::{AuthorState, CatalogSnapshot, HistoryEntry, SyncIssue, SyncMode, SyncStatus};

pub struct CatalogService {
    client: Arc<GithubClient>,
    file: PathBuf,
    snapshot: RwLock<CatalogSnapshot>,
    syncing: AtomicBool,
    cancel: AtomicBool,
    last_manual: Mutex<u64>,
    last_activity: AtomicU64
}

impl CatalogService {
    pub fn new(client: Arc<GithubClient>, cache_dir: PathBuf) -> Self {
        let file = cache_dir.join("catalog.json");
        let loaded = std::fs::read_to_string(&file)
            .ok()
            .and_then(|text| jsonx::parse::<CatalogSnapshot>(&text).ok())
            .unwrap_or_default();
        Self {
            client,
            file,
            snapshot: RwLock::new(loaded),
            syncing: AtomicBool::new(false),
            cancel: AtomicBool::new(false),
            last_manual: Mutex::new(0),
            last_activity: AtomicU64::new(0)
        }
    }
    
    // Пути к очищенным файлам не отдаются, карточка покажет сгенерированную обложку
    pub async fn snapshot(&self) -> CatalogSnapshot {
        let mut snapshot = self.snapshot.read().await.clone();
        for card in snapshot.cards.iter_mut() {
            card.image_paths.retain(|path| std::path::Path::new(path).is_file());
        }
        snapshot
    }

    pub fn is_syncing(&self) -> bool {
        self.syncing.load(Ordering::SeqCst)
    }

    pub fn cancel(&self) {
        self.cancel.store(true, Ordering::SeqCst);
    }
    
    pub fn last_activity(&self) -> u64 {
        self.last_activity.load(Ordering::SeqCst)
    }

    pub async fn authorized(&self) -> bool {
        self.client.has_token().await
    }

    // Кулдаун снимается при авторизации
    pub fn cooldown_left(&self, authorized: bool, cooldown_sec: u64) -> u64 {
        if authorized {
            return 0;
        }
        let last = *self.last_manual.lock().unwrap_or_else(|error| error.into_inner());
        if last == 0 {
            return 0;
        }
        cooldown_sec.saturating_sub(now_unix().saturating_sub(last))
    }

    pub async fn status(&self, passive_sec: u64, cooldown_sec: u64) -> SyncStatus {
        let snapshot = self.snapshot.read().await;
        let authorized = self.authorized().await;
        SyncStatus {
            syncing: self.is_syncing(),
            authorized,
            cooldown_left: self.cooldown_left(authorized, cooldown_sec),
            last_sync_at: snapshot.fetched_at,
            passive_sec,
            cards: snapshot.cards.len() as u32
        }
    }

    pub async fn sync(&self, app: &AppHandle, mode: SyncMode, cooldown_sec: u64) -> AppResult<CatalogSnapshot> {
        let authorized = self.authorized().await;
        if mode == SyncMode::Manual {
            let left = self.cooldown_left(authorized, cooldown_sec);
            if left > 0 {
                return Err(AppError::Message(format!("Повторная синхронизация через {left} с")));
            }
        }
        
        if self.syncing.compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst).is_err() {
            return Err(AppError::Message("Синхронизация уже выполняется".into()));
        }
        self.cancel.store(false, Ordering::SeqCst);

        let result = self.run(app).await;
        self.syncing.store(false, Ordering::SeqCst);
        self.last_activity.store(now_unix(), Ordering::SeqCst);

        match &result {
            Ok(snapshot) => {
                if mode == SyncMode::Manual {
                    *self.last_manual.lock().unwrap_or_else(|error| error.into_inner()) = now_unix();
                }
                let total = snapshot.cards.len() as u32;
                let _ = app.emit("sync:progress", SyncProgress {
                    phase: SyncPhase::Done,
                    done: total,
                    total,
                    message: None
                });
                let _ = app.emit("catalog:updated", total);
            }
            Err(error) => {
                let _ = app.emit("sync:progress", SyncProgress {
                    phase: SyncPhase::Failed,
                    done: 0,
                    total: 0,
                    message: Some(error.to_string())
                });
            }
        }
        result
    }

    fn stopped(&self) -> bool {
        self.cancel.load(Ordering::SeqCst)
    }

    async fn run(&self, app: &AppHandle) -> AppResult<CatalogSnapshot> {
        let mut issues: Vec<SyncIssue> = Vec::new();
        let mut authors_state: Vec<AuthorState> = Vec::new();
        let mut queue: Vec<(String, AuthorRepos, CatalogEntry)> = Vec::new();

        let _ = app.emit("sync:progress", SyncProgress {
            phase: SyncPhase::Registered,
            done: 0,
            total: 1,
            message: None
        });
        let authors = registered::fetch(&self.client).await?;

        for (index, author) in authors.iter().enumerate() {
            if self.stopped() {
                return Err(AppError::Cancelled);
            }
            let repos = match author::fetch(&self.client, author).await {
                Ok(repos) => repos,
                Err(error) => {
                    authors_state.push(AuthorState {
                        login: author.clone(),
                        repository: author.clone(),
                        branch: String::new(),
                        entries: 0,
                        ok: false,
                        error: Some(error.to_string())
                    });
                    issues.push(SyncIssue { scope: "author".into(), target: author.clone(), message: error.to_string() });
                    let _ = app.emit("sync:progress", SyncProgress {
                        phase: SyncPhase::Authors,
                        done: (index + 1) as u32,
                        total: authors.len() as u32,
                        message: Some(author.clone())
                    });
                    continue;
                }
            };
            match addons::fetch_entries(&self.client, author, &repos.branch).await {
                Ok(entries) => {
                    authors_state.push(AuthorState {
                        login: author.clone(),
                        repository: author.clone(),
                        branch: repos.branch.clone(),
                        entries: entries.len() as u32,
                        ok: true,
                        error: None
                    });
                    for entry in entries {
                        queue.push((author.clone(), repos.clone(), entry));
                    }
                }
                Err(error) => {
                    authors_state.push(AuthorState {
                        login: author.clone(),
                        repository: author.clone(),
                        branch: repos.branch.clone(),
                        entries: 0,
                        ok: false,
                        error: Some(error.to_string())
                    });
                    issues.push(SyncIssue { scope: "author".into(), target: author.clone(), message: error.to_string() });
                }
            }
            let _ = app.emit("sync:progress", SyncProgress {
                phase: SyncPhase::Authors,
                done: (index + 1) as u32,
                total: authors.len() as u32,
                message: Some(author.clone())
            });
        }

        let total = queue.len() as u32;
        let mut cards: Vec<AddonCard> = Vec::new();
        for (index, (author, repos, entry)) in queue.iter().enumerate() {
            if self.stopped() {
                return Err(AppError::Cancelled);
            }
            let _ = app.emit("sync:progress", SyncProgress {
                phase: SyncPhase::Addons,
                done: index as u32,
                total,
                message: Some(format!("{author}/{}", entry.repository))
            });
            let taken = cards
                .iter()
                .any(|card| card.repository.eq_ignore_ascii_case(entry.repository.trim()));
            if taken {
                issues.push(SyncIssue {
                    scope: "duplicate".into(),
                    target: format!("{author}/{}", entry.repository),
                    message: "Имя репозитория уже занято другим автором".into()
                });
                continue;
            }
            cards.push(addons::build_card(&self.client, author, repos, entry, &mut issues).await);
        }

        let snapshot = CatalogSnapshot {
            version: model::SNAPSHOT_VERSION,
            fetched_at: now_unix(),
            authors: authors_state,
            cards,
            issues
        };
        fsx::write_json(&self.file, &snapshot)?;
        *self.snapshot.write().await = snapshot.clone();
        Ok(snapshot)
    }

    pub async fn history(&self, id: &str) -> AppResult<Vec<HistoryEntry>> {
    let snapshot = self.snapshot().await;
    let card = snapshot
        .cards
        .iter()
        .find(|item| item.id.eq_ignore_ascii_case(id))
        .cloned()
        .ok_or_else(|| AppError::NotFound(id.to_string()))?;
    drop(snapshot);
    Ok(addons::history(&self.client, &card).await)
}
}

// Стартовый прогон и пассивный опрос при авторизации
pub fn spawn_background(app: AppHandle, service: Arc<CatalogService>) {
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(Duration::from_secs(2)).await;
        
        // Обёртываем синхронный захват мьютекса
        let (_, cooldown_sec) = tokio::task::spawn_blocking({
            let app = app.clone();
            move || read_timings(&app)
        }).await.unwrap_or((crate::config::PASSIVE_SYNC_SEC, crate::config::MANUAL_SYNC_COOLDOWN_SEC));
        
        let _ = service.sync(&app, SyncMode::Startup, cooldown_sec).await;
        
        loop {
            let (passive_sec, cooldown_sec) = tokio::task::spawn_blocking({
                let app = app.clone();
                move || read_timings(&app)
            }).await.unwrap_or((crate::config::PASSIVE_SYNC_SEC, crate::config::MANUAL_SYNC_COOLDOWN_SEC));
            let interval = passive_sec.max(15);
            let elapsed = now_unix().saturating_sub(service.last_activity());
            if elapsed < interval {
                tokio::time::sleep(Duration::from_secs(interval - elapsed)).await;
                continue;
            }
            if service.is_syncing() || !service.authorized().await {
                tokio::time::sleep(Duration::from_secs(15)).await;
                continue;
            }
            let _ = service.sync(&app, SyncMode::Passive, cooldown_sec).await;
        }
    });
}

fn read_timings(app: &AppHandle) -> (u64, u64) {
  let state = app.state::<crate::state::AppState>();
  let timings = match state.settings.lock() {
      Ok(guard) => (guard.passive_sync_sec, guard.sync_cooldown_sec),
      Err(_) => (crate::config::PASSIVE_SYNC_SEC, crate::config::MANUAL_SYNC_COOLDOWN_SEC),
  };
  timings
}
