use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use crate::config;
use crate::error::{AppError, AppResult};
use crate::forge::schema;
use crate::fsx;

pub struct Unpacked {
    pub files: Vec<String>
}

const SKIP_DIRS: [&str; 4] = ["Packages", "Backups", ".git", ".github"];

fn map_zip(error: zip::result::ZipError) -> AppError {
    AppError::Message(format!("Архив: {error}"))
}

// Общий корневой компонент архива, pack кладёт файлы внутрь папки
fn common_root(names: &[String]) -> Option<String> {
    let mut root: Option<String> = None;
    for name in names {
        let (head, tail) = name.split_once('/')?;
        if tail.is_empty() {
            return None;
        }
        match &root {
            Some(value) if value != head => return None,
            None => root = Some(head.to_string()),
            _ => {}
        }
    }
    root
}

pub fn unpack(
    archive: &Path,
    target: &Path,
    cancel: &AtomicBool,
    progress: &(dyn Fn(u64, u64) + Send + Sync)
) -> AppResult<Unpacked> {
    let file = std::fs::File::open(archive)?;
    let mut zip = zip::ZipArchive::new(file).map_err(map_zip)?;
    let mut names: Vec<String> = Vec::new();
    for index in 0..zip.len() {
        let entry = zip.by_index_raw(index).map_err(map_zip)?;
        if entry.is_dir() {
            continue;
        }
        let Some(path) = entry.enclosed_name() else { continue };
        names.push(path.to_string_lossy().replace('\\', "/"));
    }
    let root = common_root(&names);
    let total = names.len() as u64;
    let mut files: Vec<String> = Vec::new();

    for index in 0..zip.len() {
        if cancel.load(Ordering::SeqCst) {
            return Err(AppError::Cancelled);
        }
        let mut entry = zip.by_index(index).map_err(map_zip)?;
        if entry.is_dir() {
            continue;
        }
        let Some(path) = entry.enclosed_name() else { continue };
        let full = path.to_string_lossy().replace('\\', "/");
        let relative = match &root {
            Some(value) => full.strip_prefix(&format!("{value}/")).unwrap_or(&full).to_string(),
            None => full.clone()
        };
        if !schema::safe_relative(&relative) {
            continue;
        }
        let head = relative.split('/').next().unwrap_or_default();
        if SKIP_DIRS.iter().any(|item| item.eq_ignore_ascii_case(head)) {
            continue;
        }
        if relative.eq_ignore_ascii_case(config::FORGE_FILE) {
            continue;
        }
        let destination = target.join(&relative);
        if let Some(parent) = destination.parent() {
            fsx::ensure_dir(parent)?;
        }
        let mut out = std::fs::File::create(&destination)?;
        std::io::copy(&mut entry, &mut out)?;
        files.push(relative);
        progress(index as u64 + 1, total);
    }
    files.sort();
    Ok(Unpacked { files })
}