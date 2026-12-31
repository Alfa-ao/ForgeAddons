use std::path::{Path, PathBuf};

use crate::config;
use crate::error::{AppError, AppResult};
use crate::fsx;
use crate::logging;

#[derive(Debug, Clone)]
pub struct GamePaths {
    pub root: PathBuf,
    pub addons: PathBuf,
    pub forge_store: PathBuf,
    pub packages: PathBuf
}

impl GamePaths {
    pub fn new(root: PathBuf) -> Self {
        let addons = root.join(config::ADDONS_SUBDIR);
        let forge_store = root.join(config::FORGE_STORE_SUBDIR);
        let packages = forge_store.join(config::PACKAGES_DIR);
        Self { root, addons, forge_store, packages }
    }
}

#[derive(Debug, Clone)]
pub struct Detection {
    pub paths: Option<GamePaths>,
    pub source: String,
    pub issue: Option<String>
}

fn expand_env(value: &str) -> String {
    let mut result = String::new();
    let mut rest = value;
    while let Some(start) = rest.find('%') {
        result.push_str(&rest[..start]);
        let tail = &rest[start + 1..];
        match tail.find('%') {
            Some(end) => {
                let name = &tail[..end];
                match std::env::var(name) {
                    Ok(value) => result.push_str(&value),
                    Err(_) => {
                        result.push('%');
                        result.push_str(name);
                        result.push('%');
                    }
                }
                rest = &tail[end + 1..];
            }
            None => {
                result.push('%');
                rest = tail;
            }
        }
    }
    result.push_str(rest);
    result
}

// Кавычки, пробелы и хвостовой разделитель убираются, корень диска сохраняется
fn normalize(raw: &str) -> String {
    let mut value = expand_env(raw.trim()).trim().trim_matches('"').trim().to_string();
    while value.ends_with('\\') && !value.ends_with(":\\") {
        value.pop();
    }
    value
}

#[cfg(windows)]
pub fn read_registry() -> Result<PathBuf, String> {
    use winreg::enums::{HKEY_CURRENT_USER, KEY_READ};
    use winreg::RegKey;

    logging::info("game", &format!("Читаем реестр: HKCU\\{}", config::GAME_REGISTRY_KEY));
    
    let hive = RegKey::predef(HKEY_CURRENT_USER);
    let key = hive
        .open_subkey_with_flags(config::GAME_REGISTRY_KEY, KEY_READ)
        .map_err(|error| {
            let message = format!("Ключ HKCU\\{} не открыт: {error}", config::GAME_REGISTRY_KEY);
            logging::warn("game", &message);
            message
        })?;
    
    logging::info("game", "Ключ открыт, читаем InstallLocation");
    
    // Пробуем прочитать InstallLocation
    match key.get_value::<String, _>("InstallLocation") {
        Ok(raw) => {
            let clean = normalize(&raw);
            logging::info("game", &format!("InstallLocation: \"{raw}\" → \"{clean}\""));
            
            if clean.is_empty() {
                let message = "InstallLocation пуст".to_string();
                logging::warn("game", &message);
                return Err(message);
            }
            
            Ok(PathBuf::from(clean))
        }
        Err(error) => {
            let message = format!(
                "Ключ реестра существует, но значение InstallLocation отсутствует: {error}. \
                 Возможно, игра установлена, но реестр повреждён или используется нестандартная установка."
            );
            logging::warn("game", &message);
            Err(message)
        }
    }
}

#[cfg(not(windows))]
pub fn read_registry() -> Result<PathBuf, String> {
    let message = "Реестр доступен только в Windows".to_string();
    logging::warn("game", &message);
    Err(message)
}

pub fn validate(root: &Path) -> Result<GamePaths, String> {
    logging::debug("game", &format!("Проверка корня клиента: {}", root.display()));
    if !root.is_dir() {
        let message = format!("Папка недоступна процессу: {}", root.display());
        logging::warn("game", &message);
        return Err(message);
    }
    let data_mods = root.join("data").join("Mods");
    if !data_mods.is_dir() {
        let message = format!("Нет data\\Mods внутри {}", root.display());
        logging::warn("game", &message);
        return Err(message);
    }
    let paths = GamePaths::new(root.to_path_buf());
    if !paths.addons.is_dir() {
        logging::info("game", &format!("Папка Addons создаётся: {}", paths.addons.display()));
        fsx::ensure_dir(&paths.addons).map_err(|error| {
            let message = format!("Папка Addons не создана: {error}");
            logging::error("game", &message);
            message
        })?;
    }
    if !paths.forge_store.is_dir() {
        logging::info("game", &format!("Папка ForgeAddons создаётся: {}", paths.forge_store.display()));
        fsx::ensure_dir(&paths.forge_store).map_err(|error| {
            let message = format!("Папка ForgeAddons не создана: {error}");
            logging::error("game", &message);
            message
        })?;
    }
    Ok(paths)
}

// Настройка приоритетнее реестра, причина отказа возвращается всегда
pub fn detect(configured: Option<&str>) -> Detection {
    if let Some(value) = configured {
        let clean = normalize(value);
        if !clean.is_empty() {
            return match validate(Path::new(&clean)) {
                Ok(paths) => Detection { paths: Some(paths), source: "settings".into(), issue: None },
                Err(issue) => {
                    logging::debug("game", &format!("Путь из настроек отклонён: {issue}"));
                    Detection { paths: None, source: "settings".into(), issue: Some(issue) }
                }
            };
        }
    }
    match read_registry() {
        Ok(root) => match validate(&root) {
            Ok(paths) => Detection { paths: Some(paths), source: "registry".into(), issue: None },
            Err(issue) => Detection { paths: None, source: "registry".into(), issue: Some(issue) }
        },
        Err(issue) => {
            logging::debug("game", &format!("Чтение реестра не выполнено: {issue}"));
            Detection { paths: None, source: "none".into(), issue: Some(issue) }
        }
    }
}

pub fn resolve(configured: Option<&str>) -> AppResult<(GamePaths, String)> {
    let found = detect(configured);
    match found.paths {
        Some(paths) => Ok((paths, found.source)),
        None => Err(AppError::Message(
            found.issue.unwrap_or_else(|| "Клиент игры не найден".into())
        ))
    }
}