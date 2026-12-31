use std::path::{Path, PathBuf};
use chrono::Local;
use crate::config;
use crate::error::{AppError, AppResult};
use crate::forge::registry::Store;
use crate::fsx;
use crate::model::registry::{ForgeAddonsRegistry, InstalledPackage, PackagesRegistry};

fn walk_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let items = match std::fs::read_dir(dir) {
        Ok(items) => items,
        Err(_) => return
    };
    for item in items.flatten() {
        let path = item.path();
        if path.is_dir() {
            walk_files(&path, out);
        } else if path.is_file() {
            out.push(path);
        }
    }
}

// Обход снизу вверх, наружу признак пустоты каталога после уборки вложений
fn prune_deep(dir: &Path) -> bool {
    let items = match std::fs::read_dir(dir) {
        Ok(items) => items,
        Err(_) => return false
    };
    let mut empty = true;
    for item in items.flatten() {
        let nested = item.file_type().map(|kind| kind.is_dir()).unwrap_or(false);
        if !nested {
            empty = false;
            continue;
        }
        let path = item.path();
        if !prune_deep(&path) || std::fs::remove_dir(&path).is_err() {
            empty = false;
        }
    }
    empty
}

// Ветка чистится от вложений вверх до Packages: src, версия, имя, автор
fn prune_empty(dir: &Path, stop: &Path) {
    if dir == stop || !dir.starts_with(stop) {
        return;
    }
    prune_deep(dir);
    let mut cursor = Some(dir.to_path_buf());
    while let Some(path) = cursor {
        if path == stop {
            break;
        }
        cursor = path.parent().map(|item| item.to_path_buf());
        if !path.is_dir() {
            continue;
        }
        let empty = std::fs::read_dir(&path).map(|mut items| items.next().is_none()).unwrap_or(false);
        if !empty {
            break;
        }
        let _ = std::fs::remove_dir(&path);
    }
}

// Legacy-зависимости аддона: архив в Backups, каталог удаляется
pub fn migrate_legacy(addon_root: &Path) -> AppResult<Option<PathBuf>> {
    let source = addon_root.join(config::PACKAGES_DIR);
    if !source.is_dir() {
        return Ok(None);
    }
    let backups = addon_root.join(config::BACKUPS_DIR);
    fsx::ensure_dir(&backups)?;
    let stamp = Local::now().format("%Y%m%d_%H%M%S");
    let target = backups.join(format!("Packages_{stamp}.zip"));
    let file = std::fs::File::create(&target)?;
    let mut writer = zip::ZipWriter::new(file);
    let options = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    let mut files: Vec<PathBuf> = Vec::new();
    walk_files(&source, &mut files);
    for path in files {
        let relative = path
            .strip_prefix(&source)
            .unwrap_or(&path)
            .to_string_lossy()
            .replace('\\', "/");
        writer.start_file(relative, options).map_err(|error| AppError::Message(error.to_string()))?;
        let bytes = std::fs::read(&path)?;
        std::io::Write::write_all(&mut writer, &bytes)?;
    }
    writer.finish().map_err(|error| AppError::Message(error.to_string()))?;
    std::fs::remove_dir_all(&source)?;
    Ok(Some(target))
}

// Пакеты без ссылок удаляются вместе с файлами
pub fn collect(
    store: &Store,
    addons: &ForgeAddonsRegistry,
    packages: &mut PackagesRegistry
) -> AppResult<Vec<String>> {
    Store::sync_refs(addons, packages);
    let mut removed: Vec<String> = Vec::new();
    let mut keep: Vec<InstalledPackage> = Vec::new();
    for package in packages.packages.drain(..) {
        if !package.used_by.is_empty() {
            keep.push(package);
            continue;
        }
        let parts: Vec<&str> = package.tag.split('/').collect();
        if parts.len() == 2 {
            let dir = store.package_dir(parts[0], &package.name, &package.version);
            for file in &package.files {
                let path = dir.join(file);
                if path.is_file() {
                    let _ = std::fs::remove_file(&path);
                }
            }
            prune_empty(&dir, &store.packages_dir());
        }
        removed.push(InstalledPackage::key(&package.tag, &package.version));
    }
    packages.packages = keep;
    store.save_packages(packages)?;
    Ok(removed)
}