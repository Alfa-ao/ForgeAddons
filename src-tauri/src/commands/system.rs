use tauri::{AppHandle, State};

use crate::error::{AppError, AppResult};
use crate::logging::{self, LogEntry};
use crate::state::AppState;
use crate::updater::{self, UpdateInfo};

#[tauri::command]
pub async fn log_write(level: String, scope: String, message: String) -> AppResult<()> {
    logging::write(level.trim(), scope.trim(), &message);
    Ok(())
}

#[tauri::command]
pub async fn logs_tail(limit: Option<u32>) -> AppResult<Vec<LogEntry>> {
    logging::tail(limit.unwrap_or(400).clamp(1, 5000) as usize)
}

#[tauri::command]
pub async fn logs_clear() -> AppResult<()> {
    logging::clear()
}

#[tauri::command]
pub async fn logs_open() -> AppResult<()> {
    let dir = logging::dir().ok_or_else(|| AppError::Message("Журнал не инициализирован".into()))?;
    tauri_plugin_opener::open_path(dir.to_string_lossy().to_string(), None::<&str>)
        .map_err(|error| AppError::Message(error.to_string()))
}

#[tauri::command]
pub async fn app_update_check(state: State<'_, AppState>) -> AppResult<UpdateInfo> {
    let info = updater::check(&state.github).await?;
    logging::info(
        "update",
        &format!("Проверка версии: текущая {}, релиз {}, обновление {}", info.current, info.latest, info.available)
    );
    Ok(info)
}

#[tauri::command]
pub async fn app_update_download(app: AppHandle, state: State<'_, AppState>) -> AppResult<String> {
    let info = updater::check(&state.github).await?;
    if !info.available {
        return Err(AppError::Message("Обновление не требуется".into()));
    }
    let path = updater::download(&app, &state.github, &state.dirs.cache, &info).await?;
    Ok(path.to_string_lossy().into_owned())
}

#[tauri::command]
pub async fn app_update_install(app: AppHandle, path: String) -> AppResult<()> {
    updater::install(&app, std::path::Path::new(&path))
}

#[tauri::command]
pub async fn app_update_cancel() -> AppResult<()> {
    updater::cancel();
    Ok(())
}