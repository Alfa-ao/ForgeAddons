use tauri::{State, Emitter};

use crate::error::{AppError, AppResult};
use crate::forge::installed;
use crate::game::{apiversion, detect, process};
use crate::logging;
use crate::model::game::{GameStatus, InstalledView};
use crate::state::AppState;

pub fn status(state: &AppState) -> GameStatus {
    let configured = state
        .settings
        .lock()
        .ok()
        .and_then(|guard| guard.game_path.clone())
        .unwrap_or_default();
    let found = detect::detect(Some(&configured));
    let text = |value: Option<std::path::PathBuf>| value.map(|item| item.to_string_lossy().into_owned());
    let paths = found.paths.as_ref();
    let result = GameStatus {
        configured: !configured.trim().is_empty(),
        detected: paths.is_some(),
        source: found.source.clone(),
        issue: found.issue.clone(),
        root: text(paths.map(|item| item.root.clone())),
        addons: text(paths.map(|item| item.addons.clone())),
        forge_store: text(paths.map(|item| item.forge_store.clone())),
        packages: text(paths.map(|item| item.packages.clone())),
        addons_exist: paths.map(|item| item.addons.is_dir()).unwrap_or(false),
        api_version: paths.and_then(|item| apiversion::read(&item.root)),
        game_running: process::game_running()
    };
    logging::debug(
        "game",
        &format!(
            "Статус: detected={}, source={}, running={}, issue={:?}",
            result.detected, result.source, result.game_running, result.issue
        )
    );
    result
}

#[tauri::command]
pub async fn game_status(state: State<'_, AppState>) -> AppResult<GameStatus> {
    logging::debug("game", "Команда: game_status");
    Ok(status(&state))
}

// Автодетект: читает реестр и сохраняет путь в настройки
#[tauri::command]
pub async fn game_auto_detect(app: tauri::AppHandle, state: State<'_, AppState>) -> AppResult<GameStatus> {
    logging::info("game", "Команда: game_auto_detect");
    
    let configured = state.settings.lock()
        .map_err(|_| AppError::Message("Настройки заняты".into()))?
        .game_path.clone()
        .unwrap_or_default();
    
    logging::info("game", &format!("Автодетект: настройки game_path = {:?}", configured));
    
    let found = tokio::task::spawn_blocking(move || {
        detect::detect(Some(&configured))
    }).await.map_err(|_| AppError::Message("Автодетект прерван".into()))?;
    
    // Если клиент найден и путь не сохранён - сохраняем
    if let Some(paths) = &found.paths {
        let current = state.settings.lock()
            .map_err(|_| AppError::Message("Настройки заняты".into()))?
            .game_path.clone();
        
        let new_path = paths.root.to_string_lossy().into_owned();
        if current.as_deref() != Some(&new_path) {
            logging::info("game", &format!("Сохраняем путь в настройки: {}", new_path));
            let snapshot = {
                let mut guard = state.settings.lock().map_err(|_| AppError::Message("Настройки заняты".into()))?;
                guard.game_path = Some(new_path.clone());
                guard.clone()
            };
            snapshot.save(&state.dirs.settings_file()).map_err(|error| {
                logging::error("game", &format!("Не удалось сохранить настройки: {error}"));
                error
            })?;
        }
        
        let status = status(&state);
        logging::info("game", "Автодетект: клиент найден, путь сохранён");
        let _ = app.emit("game:detected", serde_json::json!({
            "source": found.source,
            "root": Some(new_path)
        }));
        return Ok(status);
    }
    
    logging::warn("game", &format!("Автодетект: клиент не найден, issue = {:?}", found.issue));
    let _ = app.emit("game:not-detected", serde_json::json!({
        "issue": found.issue
    }));
    
    Ok(status(&state))
}

#[tauri::command]
pub async fn game_detect(state: State<'_, AppState>) -> AppResult<GameStatus> {
    logging::info("game", "Команда: game_detect (чтение реестра)");
    
    let root = detect::read_registry().map_err(|error| {
        logging::error("game", &format!("game_detect: {error}"));
        AppError::Message(error)
    })?;
    
    logging::info("game", &format!("Реестр вернул: {}", root.display()));
    
    let validated = detect::validate(&root).map_err(|error| {
        logging::error("game", &format!("game_detect: {error}"));
        AppError::Message(error)
    })?;
    
    logging::info("game", &format!("Валидация пройдена: {}", validated.root.display()));
    
    let snapshot = {
        let mut guard = state.settings.lock().map_err(|_| AppError::Message("Настройки заняты".into()))?;
        guard.game_path = Some(validated.root.to_string_lossy().into_owned());
        guard.clone()
    };
    
    snapshot.save(&state.dirs.settings_file()).map_err(|error| {
        logging::error("game", &format!("Не удалось сохранить настройки: {error}"));
        error
    })?;
    
    logging::info("game", &format!("Путь клиента сохранён в настройки: {}", validated.root.display()));
    Ok(status(&state))
}

#[tauri::command]
pub async fn installed_view(state: State<'_, AppState>) -> AppResult<InstalledView> {
    logging::debug("game", "Команда: installed_view");
    let current = status(&state);
    let resolved = state.require_paths().ok();
    let catalog = state.catalog.snapshot().await;
    let result = installed::build_view(current, resolved.as_ref(), &catalog);
        logging::debug("game", &format!("Найдено {} аддонов, {} пакетов", result.addons.len(), result.packages.len()));
    Ok(result)
}

#[tauri::command]
pub async fn addon_toggle(folder: String, enabled: bool, state: State<'_, AppState>) -> AppResult<InstalledView> {
    logging::info("toggle", &format!("Команда: addon_toggle folder={} enabled={}", folder, enabled));
    let resolved = state.require_paths()?;
    installed::toggle(&resolved, &folder, enabled)?;
    logging::info("toggle", &format!("{folder}: {}", if enabled { "включён" } else { "отключён" }));
    let current = status(&state);
    let catalog = state.catalog.snapshot().await;
    Ok(installed::build_view(current, Some(&resolved), &catalog))
}

#[tauri::command]
pub async fn addon_rebuild_xdb(folder: String, state: State<'_, AppState>) -> AppResult<InstalledView> {
    logging::info("xdb", &format!("Команда: addon_rebuild_xdb folder={}", folder));
    let resolved = state.require_paths()?;
    installed::rebuild_xdb(&resolved, &folder)?;
    logging::info("xdb", &format!("{folder}: файл пересобран"));
    let current = status(&state);
    let catalog = state.catalog.snapshot().await;
    Ok(installed::build_view(current, Some(&resolved), &catalog))
}

#[tauri::command]
pub async fn open_addon_folder(folder: String, state: State<'_, AppState>) -> AppResult<()> {
    logging::info("game", &format!("Команда: open_addon_folder folder={}", folder));
    let resolved = state.require_paths()?;
    installed::open_folder(&resolved, &folder)
}