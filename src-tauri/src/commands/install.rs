use tauri::{AppHandle, Emitter, State};

use crate::error::{AppError, AppResult};
use crate::forge::installed;
use crate::install::TaskSummary;
use crate::logging;
use crate::model::game::InstalledView;
use crate::model::task::TaskKind;
use crate::state::AppState;

use super::game::status;

async fn view(state: &AppState) -> InstalledView {
    let current = status(state);
    let paths = state.require_paths().ok();
    let catalog = state.catalog.snapshot().await;
    installed::build_view(current, paths.as_ref(), &catalog)
}

#[tauri::command]
pub async fn addon_install(
    id: String,
    version: Option<String>,
    app: AppHandle,
    state: State<'_, AppState>
) -> AppResult<InstalledView> {
    let paths = state.require_paths()?;
    let catalog = state.catalog.snapshot().await;
    let card = catalog
        .cards
        .iter()
        .find(|item| item.id.eq_ignore_ascii_case(&id))
        .cloned()
        .ok_or_else(|| AppError::NotFound(id.clone()))?;

    let already = installed::build_view(status(&state), Some(&paths), &catalog)
        .addons
        .iter()
        .any(|item| item.id.as_deref().map(|value| value.eq_ignore_ascii_case(&id)).unwrap_or(false));
    let kind = if already { TaskKind::Update } else { TaskKind::Install };

    logging::info("install", &format!("{id}: запрос версии {}", version.clone().unwrap_or_else(|| "latest".into())));
    match state.install.install(&app, &paths, &card, version, kind).await {
        Ok(summary) => {
            logging::info(
                "install",
                &format!("{id}: применено {} пакетов, удалено {}, {} байт", summary.installed.len(), summary.removed.len(), summary.bytes)
            );
            for message in &summary.issues {
                logging::warn("install", &format!("{id}: {message}"));
            }
            Ok(view(&state).await)
        }
        Err(error) => {
            logging::error("install", &format!("{id}: {error}"));
            Err(error)
        }
    }
}

#[tauri::command]
pub async fn addon_update(id: String, app: AppHandle, state: State<'_, AppState>) -> AppResult<InstalledView> {
    let paths = state.require_paths()?;
    let catalog = state.catalog.snapshot().await;
    let card = catalog
        .cards
        .iter()
        .find(|item| item.id.eq_ignore_ascii_case(&id))
        .cloned()
        .ok_or_else(|| AppError::NotFound(id.clone()))?;
    logging::info("install", &format!("{id}: обновление до последнего тега"));
    match state.install.install(&app, &paths, &card, None, TaskKind::Update).await {
        Ok(_) => Ok(view(&state).await),
        Err(error) => {
            logging::error("install", &format!("{id}: {error}"));
            Err(error)
        }
    }
}

#[tauri::command]
pub async fn deps_fix(folder: String, app: AppHandle, state: State<'_, AppState>) -> AppResult<InstalledView> {
    let paths = state.require_paths()?;
    logging::info("install", &format!("{folder}: доустановка зависимостей"));
    match state.install.fix(&app, &paths, &folder).await {
        Ok(summary) => {
            logging::info(
                "install",
                &format!("{folder}: установлено {} пакетов, удалено {}", summary.installed.len(), summary.removed.len())
            );
            for message in &summary.issues {
                logging::warn("install", &format!("{folder}: {message}"));
                let _ = app.emit("ui:toast", crate::model::task::ToastPayload {
                    kind: "warn".into(),
                    text: message.clone()
                });
            }
            Ok(view(&state).await)
        }
        /* Err(error) => {
            logging::error("install", &format!("{folder}: {error}"));
            Err(error)
        } */
        Err(error) => {
            logging::error("install", &format!("{folder}: {error}"));
            let _ = app.emit("ui:toast", crate::model::task::ToastPayload {
                kind: "error".into(),
                text: error.to_string()
            });
            Err(error)
        }
    }
}

#[tauri::command]
pub async fn addon_remove(folder: String, app: AppHandle, state: State<'_, AppState>) -> AppResult<TaskSummary> {
    let paths = state.require_paths()?;
    logging::info("remove", &format!("{folder}: удаление аддона"));
    match state.install.remove(&app, &paths, &folder).await {
        Ok(summary) => {
            logging::info("remove", &format!("{folder}: корзина {:?}, пакетов удалено {}", summary.trash_token, summary.removed.len()));
            Ok(summary)
        }
        Err(error) => {
            logging::error("remove", &format!("{folder}: {error}"));
            Err(error)
        }
    }
}

#[tauri::command]
pub async fn addon_restore(token: String, app: AppHandle, state: State<'_, AppState>) -> AppResult<InstalledView> {
    let paths = state.require_paths()?;
    logging::info("remove", &format!("{token}: восстановление из корзины"));
    state.install.restore(&app, &paths, &token).await?;
    Ok(view(&state).await)
}

#[tauri::command]
pub async fn packages_gc(state: State<'_, AppState>) -> AppResult<InstalledView> {
    let paths = state.require_paths()?;
    let removed = state.install.gc(&paths)?;
    logging::info("gc", &format!("Удалено пакетов без ссылок: {}", removed.len()));
    Ok(view(&state).await)
}

#[tauri::command]
pub async fn task_cancel(state: State<'_, AppState>) -> AppResult<()> {
    if !state.install.is_busy() {
        return Err(AppError::Message("Задача не запущена".into()));
    }
    logging::warn("install", "Задача прервана пользователем");
    state.install.cancel();
    Ok(())
}

#[tauri::command]
pub async fn task_busy(state: State<'_, AppState>) -> AppResult<bool> {
    Ok(state.install.is_busy())
}