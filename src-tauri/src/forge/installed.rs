use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::catalog::CatalogSnapshot;
use crate::config;
use crate::error::{AppError, AppResult};
use crate::game::detect::GamePaths;
use crate::game::process;
use crate::model::catalog::AddonCard;
use crate::model::forge::ForgeManifest;
use crate::model::game::{GameStatus, InstalledAddonView, InstalledView};
use crate::model::registry::{InstalledPackage, PackagesRegistry};
use crate::xdb::{builder, merge};

use super::manifest;
use super::registry::Store;
use super::schema;

pub struct ScanEntry {
    pub folder: String,
    pub path: PathBuf,
    pub manifest: Option<ForgeManifest>,
    pub enabled: bool,
    pub xdb_present: bool,
    pub legacy_packages: bool
}

// Папки на "!" пропускаются, состояние по имени файла XDB
pub fn scan(addons_dir: &Path) -> AppResult<Vec<ScanEntry>> {
    let mut result = Vec::new();
    if !addons_dir.is_dir() {
        return Ok(result);
    }
    let items = std::fs::read_dir(addons_dir)?;
    for item in items.flatten() {
        let path = item.path();
        if !path.is_dir() {
            continue;
        }
        let folder = item.file_name().to_string_lossy().into_owned();
        if folder.starts_with('!') {
            continue;
        }
        let enabled_file = path.join(config::XDB_FILE);
        let disabled_file = path.join(config::XDB_DISABLED_FILE);
        let manifest = manifest::try_load(&path.join(config::FORGE_FILE));
        result.push(ScanEntry {
            folder,
            legacy_packages: path.join(config::PACKAGES_DIR).is_dir(),
            enabled: enabled_file.is_file(),
            xdb_present: enabled_file.is_file() || disabled_file.is_file(),
            manifest,
            path
        });
    }
    result.sort_by(|left, right| left.folder.to_lowercase().cmp(&right.folder.to_lowercase()));
    Ok(result)
}

fn find_card<'a>(catalog: &'a CatalogSnapshot, id: Option<&str>, names: &[String]) -> Option<&'a AddonCard> {
    if let Some(value) = id {
        if let Some(found) = catalog.cards.iter().find(|card| card.id.eq_ignore_ascii_case(value)) {
            return Some(found);
        }
    }
    for name in names {
        let clean = name.trim();
        if clean.is_empty() {
            continue;
        }
        let found = catalog.cards.iter().find(|card| {
            card.repository.eq_ignore_ascii_case(clean)
                || card
                    .forge_name
                    .as_ref()
                    .map(|value| value.eq_ignore_ascii_case(clean))
                    .unwrap_or(false)
        });
        if found.is_some() {
            return found;
        }
    }
    None
}

fn missing_packages(
    requires: &BTreeMap<String, String>,
    resolved: &BTreeMap<String, String>,
    packages: &PackagesRegistry
) -> Vec<String> {
    let mut result = Vec::new();
    for (tag, spec) in requires {
        let version = resolved.iter()
            .find(|(known, _)| known.eq_ignore_ascii_case(tag))
            .map(|(_, value)| value.clone());
        let present = match &version {
            Some(value) => packages.packages.iter()
                .any(|item| InstalledPackage::key(&item.tag, &item.version) == InstalledPackage::key(tag, value)),
            None => packages.packages.iter()
                .any(|item| item.tag.eq_ignore_ascii_case(tag) && crate::install::version::matches(&item.version, spec))
        };
        if !present {
            result.push(format!("{tag}@{}", version.unwrap_or_else(|| spec.clone())));
        }
    }
    result
}

pub fn build_view(status: GameStatus, paths: Option<&GamePaths>, catalog: &CatalogSnapshot) -> InstalledView {
    let Some(paths) = paths else {
        return InstalledView {
            status,
            addons: Vec::new(),
            packages: Vec::new(),
            orphans: Vec::new(),
            issues: vec!["Путь клиента игры не задан".into()]
        };
    };

    let store = Store::new(paths.forge_store.clone());
    let registry = store.load_addons().unwrap_or_default();
    let mut packages = store.load_packages().unwrap_or_default();
    Store::sync_refs(&registry, &mut packages);

    let mut issues: Vec<String> = Vec::new();
    let mut addons: Vec<InstalledAddonView> = Vec::new();

    let entries = match scan(&paths.addons) {
        Ok(entries) => entries,
        Err(error) => {
            issues.push(error.to_string());
            Vec::new()
        }
    };

    for entry in entries {
        let record = registry
            .addons
            .iter()
            .find(|item| item.folder.eq_ignore_ascii_case(&entry.folder));
        let manifest = entry.manifest.as_ref();

        let mut names: Vec<String> = vec![entry.folder.clone()];
        if let Some(value) = manifest {
            names.push(value.name.clone());
        }
        if let Some(value) = record {
            names.push(value.repository.clone());
            names.push(value.name.clone());
        }
        let card = find_card(catalog, record.map(|item| item.id.as_str()), &names);

        let version = record
            .map(|item| item.version.clone())
            .or_else(|| manifest.map(|item| item.user_addon_info.version.clone()))
            .filter(|value| !value.trim().is_empty());
        let compatible = manifest.map(|item| item.is_compatible()).unwrap_or(false);
        let requires = match manifest {
            Some(item) if compatible => item.require.packages.clone(),
            Some(_) => BTreeMap::new(),
            None => record.map(|item| item.require.clone()).unwrap_or_default()
        };
        let api_required = manifest.and_then(|item| item.require.api.clone());
        let api_mismatch = match (&api_required, &status.api_version) {
            (Some(required), Some(actual)) => required.trim() != actual.trim(),
            _ => false
        };
        let resolved = record
            .map(|item| item.resolved.clone())
            .unwrap_or_default();
        let missing = missing_packages(&requires, &resolved, &packages);

        // Обновление доступно, если последний тег отличается от установленного
        let update_tag = match (card, &version) {
            (Some(found), Some(current)) => found
                .latest_tag
                .clone()
                .filter(|tag| tag.trim() != current.trim()),
            _ => None
        };

        // Манифест редактируемый: хеш снимка сравнивается с текущим в каталоге
        let manifest_changed = match (card, record) {
            (Some(found), Some(item)) => match (&found.manifest_sha, &item.manifest_sha) {
                (Some(current), Some(stored)) => current.trim() != stored.trim(),
                _ => false
            },
            _ => false
        };

        let mut local_issues: Vec<String> = Vec::new();
        if manifest.is_none() {
            local_issues.push("forge.json отсутствует".into());
        } else if !manifest.map(|item| item.is_compatible()).unwrap_or(false) {
            local_issues.push("Версия forge.json несовместима".into());
        }
        if !entry.xdb_present {
            local_issues.push("Файл AddonDesc.(UIAddon).xdb не найден".into());
        }
        if entry.legacy_packages {
            local_issues.push("Папка Packages внутри аддона подлежит переносу".into());
        }
        if !missing.is_empty() {
            local_issues.push(format!("Не хватает зависимостей: {}", missing.join(", ")));
        }

        addons.push(InstalledAddonView {
            id: record.map(|item| item.id.clone()).or_else(|| card.map(|item| item.id.clone())),
            folder: entry.folder.clone(),
            path: entry.path.to_string_lossy().into_owned(),
            name: manifest
                .map(|item| schema::folder_name(item, &entry.folder))
                .unwrap_or_else(|| entry.folder.clone()),
            display_name: card.map(|item| item.display_name.clone()),
            owner: record.map(|item| item.owner.clone()).or_else(|| card.map(|item| item.owner.clone())),
            repository: record
                .map(|item| item.repository.clone())
                .or_else(|| card.map(|item| item.repository.clone())),
            version,
            enabled: entry.enabled,
            registered: record.is_some(),
            external: record.is_none(),
            forge_present: manifest.is_some(),
            /* forge_compatible: manifest.map(|item| item.is_compatible()).unwrap_or(false), */
            forge_compatible: compatible,
            xdb_present: entry.xdb_present,
            legacy_packages: entry.legacy_packages,
            api_required,
            api_mismatch,
            requires,
            missing_packages: missing,
            update_tag,
            manifest_changed,
            issues: local_issues
        });
    }

    let orphans = Store::orphans(&packages);
    InstalledView { status, addons, packages: packages.packages, orphans, issues }
}

fn addon_dir(paths: &GamePaths, folder: &str) -> AppResult<PathBuf> {
    if folder.contains("..") || folder.contains('/') || folder.contains('\\') {
        return Err(AppError::BadPath(folder.into()));
    }
    let path = paths.addons.join(folder);
    if !path.is_dir() {
        return Err(AppError::AddonMissing(folder.into()));
    }
    Ok(path)
}

// Переименование XDB, только при закрытом клиенте
pub fn toggle(paths: &GamePaths, folder: &str, enabled: bool) -> AppResult<()> {
    if process::game_running() {
        return Err(AppError::GameRunning);
    }
    let root = addon_dir(paths, folder)?;
    let active = root.join(config::XDB_FILE);
    let inactive = root.join(config::XDB_DISABLED_FILE);

    if enabled {
        if active.is_file() {
            return Ok(());
        }
        if !inactive.is_file() {
            return Err(AppError::XdbMissing(inactive.to_string_lossy().into_owned()));
        }
        std::fs::rename(&inactive, &active)?;
    } else {
        if inactive.is_file() {
            return Ok(());
        }
        if !active.is_file() {
            return Err(AppError::XdbMissing(active.to_string_lossy().into_owned()));
        }
        std::fs::rename(&active, &inactive)?;
    }

    let store = Store::new(paths.forge_store.clone());
    let mut registry = store.load_addons()?;
    if let Some(record) = registry
        .addons
        .iter_mut()
        .find(|item| item.folder.eq_ignore_ascii_case(folder))
    {
        record.enabled = enabled;
        store.save_addons(&registry)?;
    }
    Ok(())
}

// Пересборка XDB из forge.json и установленных зависимостей
pub fn rebuild_xdb(paths: &GamePaths, folder: &str) -> AppResult<()> {
    if process::game_running() {
        return Err(AppError::GameRunning);
    }
    let root = addon_dir(paths, folder)?;
    let addon = manifest::load(&root.join(config::FORGE_FILE))?;
    if !addon.is_compatible() {
        return Err(AppError::Message("Версия forge.json несовместима".into()));
    }
    let store = Store::new(paths.forge_store.clone());
    let packages = store.load_packages()?;
    let addons_registry = store.load_addons()?;
    let record = addons_registry.addons.iter().find(|item| item.folder.eq_ignore_ascii_case(folder));

    // Резолвнутые версии из реестра, запасной путь по require
    let deps: BTreeMap<String, String> = match record {
        Some(item) if !item.resolved.is_empty() => item.resolved.clone(),
        Some(item) => item.require.clone(),
        None => addon.require.packages.clone()
    };

    let mut sources: Vec<merge::PackageSource> = Vec::new();
    for (tag, version) in &deps {
        let parts: Vec<&str> = tag.split('/').collect();
        if parts.len() != 2 {
            continue;
        }
        let key = InstalledPackage::key(tag, version);
        let Some(record) = packages.packages.iter().find(|item| {
            InstalledPackage::key(&item.tag, &item.version) == key
        }) else { continue };
        let Some(slice) = record.manifest.clone() else { continue };
        sources.push(merge::PackageSource {
            manifest: slice.into_forge(),
            owner: parts[0].to_string(),
            name: record.name.clone(),
            version: version.clone()
        });
    }
    let merged = merge::merge(&addon, &sources);
    builder::backup(&root)?;
    builder::apply(&builder::active_path(&root), &merged)
}

pub fn open_folder(paths: &GamePaths, folder: &str) -> AppResult<()> {
    let path = addon_dir(paths, folder)?;
    tauri_plugin_opener::open_path(path.to_string_lossy().to_string(), None::<&str>)
        .map_err(|error| AppError::Message(error.to_string()))
}