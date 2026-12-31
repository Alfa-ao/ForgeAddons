use tauri::State;

use crate::error::{AppError, AppResult};
use crate::model::app::AppInfo;
use crate::settings::{Settings, SettingsPatch};
use crate::state::AppState;

#[tauri::command]
pub async fn app_info(state: State<'_, AppState>) -> AppResult<AppInfo> {
    Ok(state.info())
}

#[tauri::command]
pub async fn get_settings(state: State<'_, AppState>) -> AppResult<Settings> {
    let guard = state.settings.lock().map_err(|_| AppError::Message("Настройки заняты".into()))?;
    Ok(guard.clone())
}

#[tauri::command]
pub async fn save_settings(patch: SettingsPatch, state: State<'_, AppState>) -> AppResult<Settings> {
    let snapshot = {
        let mut guard = state.settings.lock().map_err(|_| AppError::Message("Настройки заняты".into()))?;
        guard.apply(patch);
        guard.clone()
    };
    snapshot.save(&state.dirs.settings_file())?;
    Ok(snapshot)
}

#[tauri::command]
pub async fn set_game_path(path: String, state: State<'_, AppState>) -> AppResult<AppInfo> {
    let root = std::path::PathBuf::from(path.trim());
    if !root.join("data").join("Mods").is_dir() {
        return Err(AppError::BadPath(root.to_string_lossy().into_owned()));
    }
    let snapshot = {
        let mut guard = state.settings.lock().map_err(|_| AppError::Message("Настройки заняты".into()))?;
        guard.game_path = Some(root.to_string_lossy().into_owned());
        guard.clone()
    };
    snapshot.save(&state.dirs.settings_file())?;
    Ok(state.info())
}

#[tauri::command]
pub async fn open_addons_folder(state: State<'_, AppState>) -> AppResult<()> {
    let path = state.addons_path().ok_or(AppError::GamePathMissing)?;
    if !path.is_dir() {
        return Err(AppError::AddonsMissing(path.to_string_lossy().into_owned()));
    }
    tauri_plugin_opener::open_path(path.to_string_lossy().to_string(), None::<&str>)
        .map_err(|e| AppError::Message(e.to_string()))
}

#[tauri::command]
pub async fn open_url(url: String) -> AppResult<()> {
    if !(url.starts_with("https://") || url.starts_with("http://")) {
        return Err(AppError::BadPath(url));
    }
    tauri_plugin_opener::open_url(url, None::<&str>).map_err(|e| AppError::Message(e.to_string()))
}