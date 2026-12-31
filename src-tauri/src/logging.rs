use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

use chrono::Local;
use serde::Serialize;

use crate::error::{AppError, AppResult};
use crate::fsx;

const MAX_BYTES: u64 = 2_000_000;
const KEEP_ARCHIVES: usize = 5;
const CURRENT: &str = "forgeaddons.log";

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LogEntry {
    pub stamp: String,
    pub level: String,
    pub scope: String,
    pub message: String
}

struct Sink {
    file: Option<File>,
    size: u64
}

struct Logger {
    dir: PathBuf,
    sink: Mutex<Sink>
}

static LOGGER: OnceLock<Logger> = OnceLock::new();

fn open_append(path: &Path) -> AppResult<(File, u64)> {
    let file = OpenOptions::new().create(true).append(true).open(path)?;
    let size = file.metadata().map(|meta| meta.len()).unwrap_or(0);
    Ok((file, size))
}

fn prepare(dir: &Path) -> AppResult<(PathBuf, File, u64)> {
    fsx::ensure_dir(dir)?;
    let (file, size) = open_append(&dir.join(CURRENT))?;
    Ok((dir.to_path_buf(), file, size))
}

pub fn init(dir: PathBuf) -> AppResult<()> {
    let prepared = prepare(&dir).or_else(|primary| {
        let fallback = std::env::temp_dir().join("ForgeAddons").join("logs");
        prepare(&fallback).map_err(|secondary| {
            AppError::Message(format!(
                "{}: {primary}; {}: {secondary}",
                dir.display(),
                fallback.display()
            ))
        })
    })?;

    let (path, file, size) = prepared;
    let shown = path.display().to_string();
    let _ = LOGGER.set(Logger { dir: path, sink: Mutex::new(Sink { file: Some(file), size }) });
    info("log", &format!("Журнал открыт: {shown}"));
    Ok(())
}

fn archives(dir: &Path) -> Vec<PathBuf> {
    let mut items: Vec<PathBuf> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|item| item.path())
        .filter(|path| {
            let name = path.file_name().unwrap_or_default().to_string_lossy().to_string();
            name.starts_with("forgeaddons.") && name.ends_with(".log") && name != CURRENT
        })
        .collect();
    items.sort();
    items.reverse();
    items
}

fn rotate(logger: &Logger, sink: &mut Sink) {
    sink.file = None;
    let current = logger.dir.join(CURRENT);
    let stamp = Local::now().format("%Y%m%d_%H%M%S");
    let target = logger.dir.join(format!("forgeaddons.{stamp}.log"));
    let _ = std::fs::rename(&current, &target);
    for path in archives(&logger.dir).into_iter().skip(KEEP_ARCHIVES) {
        let _ = std::fs::remove_file(path);
    }
    match open_append(&current) {
        Ok((file, size)) => {
            sink.file = Some(file);
            sink.size = size;
        }
        Err(_) => {
            sink.size = 0;
        }
    }
}

pub fn debug(scope: &str, message: &str) {
    #[cfg(debug_assertions)]
    write("debug", scope, message);
    #[cfg(not(debug_assertions))]
    let _ = (scope, message);
}

pub fn write(level: &str, scope: &str, message: &str) {
    let Some(logger) = LOGGER.get() else { return };
    let line = format!(
        "{}\t{}\t{}\t{}\n",
        Local::now().format("%Y-%m-%d %H:%M:%S%.3f"),
        level,
        scope,
        message.replace(['\t', '\n', '\r'], " ")
    );

    let mut guard = match logger.sink.lock() {
        Ok(guard) => guard,
        Err(_) => return
    };
    if guard.size + line.len() as u64 > MAX_BYTES {
        rotate(logger, &mut guard);
    }

    // Запись и обновление размера разделены, чтобы не было двух мут-заёмов одновременно
    let written = match guard.file.as_mut() {
        Some(file) => file.write_all(line.as_bytes()).is_ok(),
        None => false
    };
    if written {
        guard.size += line.len() as u64;
        if let Some(file) = guard.file.as_mut() {
            let _ = file.flush();
        }
    }

    #[cfg(debug_assertions)]
    println!("[{level}] {scope}: {message}");
}

pub fn info(scope: &str, message: &str) {
    write("info", scope, message);
}

pub fn warn(scope: &str, message: &str) {
    write("warn", scope, message);
}

pub fn error(scope: &str, message: &str) {
    write("error", scope, message);
}

pub fn dir() -> Option<PathBuf> {
    LOGGER.get().map(|logger| logger.dir.clone())
}

pub fn tail(limit: usize) -> AppResult<Vec<LogEntry>> {
    let Some(logger) = LOGGER.get() else { return Ok(Vec::new()) };
    let text = std::fs::read_to_string(logger.dir.join(CURRENT)).unwrap_or_default();
    let mut rows: Vec<LogEntry> = text
        .lines()
        .filter_map(|line| {
            let mut parts = line.splitn(4, '\t');
            let stamp = parts.next()?.to_string();
            let level = parts.next()?.to_string();
            let scope = parts.next()?.to_string();
            let message = parts.next()?.to_string();
            Some(LogEntry { stamp, level, scope, message })
        })
        .collect();
    if rows.len() > limit {
        rows = rows.split_off(rows.len() - limit);
    }
    rows.reverse();
    Ok(rows)
}

// Сброс файла и удаление архивов выполняются без удержания мут-заёма,
// новый файл открывается отдельно и только потом присваивается в sink
pub fn clear() -> AppResult<()> {
    let Some(logger) = LOGGER.get() else { return Ok(()) };

    // Фаза 1: освобождаем текущий файл и чистим каталог
    {
        let mut guard = logger
            .sink
            .lock()
            .map_err(|_| AppError::Message("Журнал занят".into()))?;
        guard.file = None;
    }
    for path in archives(&logger.dir) {
        let _ = std::fs::remove_file(path);
    }
    let _ = std::fs::remove_file(logger.dir.join(CURRENT));

    // Фаза 2: открываем новый файл вне мут-заёма
    let (file, size) = open_append(&logger.dir.join(CURRENT))?;

    // Фаза 3: присваиваем под свежим мут-заёмом
    let mut guard = logger
        .sink
        .lock()
        .map_err(|_| AppError::Message("Журнал занят".into()))?;
    guard.file = Some(file);
    guard.size = size;
    Ok(())
}

pub fn install_panic_hook() {
    let default = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        error("panic", &info.to_string());
        default(info);
    }));
}