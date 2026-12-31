use tauri::{AppHandle, State};

use crate::catalog::{CatalogSnapshot, HistoryEntry, SyncMode, SyncStatus};
use crate::error::{AppError, AppResult};
use crate::logging;
use crate::state::AppState;

fn timings(state: &AppState) -> (u64, u64) {
    match state.settings.lock() {
        Ok(guard) => (guard.passive_sync_sec, guard.sync_cooldown_sec),
        Err(_) => (crate::config::PASSIVE_SYNC_SEC, crate::config::MANUAL_SYNC_COOLDOWN_SEC)
    }
}

#[tauri::command]
pub async fn catalog_snapshot(state: State<'_, AppState>) -> AppResult<CatalogSnapshot> {
    Ok(state.catalog.snapshot().await)
}

#[tauri::command]
pub async fn sync_status(state: State<'_, AppState>) -> AppResult<SyncStatus> {
    let (passive, cooldown) = timings(&state);
    Ok(state.catalog.status(passive, cooldown).await)
}

#[tauri::command]
pub async fn sync_now(app: AppHandle, state: State<'_, AppState>) -> AppResult<CatalogSnapshot> {
    let (_, cooldown) = timings(&state);
    logging::info("sync", "Запуск синхронизации вручную");
    match state.catalog.sync(&app, SyncMode::Manual, cooldown).await {
        Ok(snapshot) => {
            logging::info(
                "sync",
                &format!("Каталог обновлён: {} карточек, {} замечаний", snapshot.cards.len(), snapshot.issues.len())
            );
            Ok(snapshot)
        }
        Err(error) => {
            logging::error("sync", &error.to_string());
            Err(error)
        }
    }
}

#[tauri::command]
pub async fn sync_cancel(state: State<'_, AppState>) -> AppResult<()> {
    if !state.catalog.is_syncing() {
        return Err(AppError::Message("Синхронизация не запущена".into()));
    }
    logging::warn("sync", "Синхронизация прервана пользователем");
    state.catalog.cancel();
    Ok(())
}

#[tauri::command]
pub async fn addon_history(id: String, state: State<'_, AppState>) -> AppResult<Vec<HistoryEntry>> {
    state.catalog.history(&id).await
}