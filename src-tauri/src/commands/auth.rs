use tauri::{AppHandle, Emitter, State};

use crate::error::{AppError, AppResult};
use crate::logging;
use crate::model::task::{AuthDeviceCode, AuthState, ToastPayload};
use crate::state::AppState;

// Продление пары токенов до истечения срока
#[tauri::command]
pub async fn auth_state(state: State<'_, AppState>) -> AppResult<AuthState> {
    if let Err(error) = state.auth.ensure_fresh(&state.github).await {
        logging::warn("auth", &format!("Продление токена не выполнено: {error}"));
    }
    Ok(state.auth.state().await)
}

#[tauri::command]
pub async fn auth_login_pat(token: String, state: State<'_, AppState>) -> AppResult<AuthState> {
    let result = state.auth.login_pat(&state.github, &token).await?;
    logging::info("auth", &format!("Вход по токену: {}", result.login.clone().unwrap_or_default()));
    Ok(result)
}

#[tauri::command]
pub async fn auth_start_device(app: AppHandle, state: State<'_, AppState>) -> AppResult<AuthDeviceCode> {
    let device = state.auth.start_device(&state.github).await?;
    let payload = AuthDeviceCode {
        user_code: device.user_code.clone(),
        verification_uri: device.verification_uri.clone(),
        expires_in: device.expires_in,
        interval: device.interval
    };
    logging::info("auth", "Device flow запущен, ожидание подтверждения");
    let _ = app.emit("auth:device", payload.clone());

    let github = state.github.clone();
    let auth = state.auth.clone();
    let handle = app.clone();
    tauri::async_runtime::spawn(async move {
        match auth.poll_device(&github, device).await {
            Ok(snapshot) => {
                logging::info("auth", &format!("Device flow завершён: {}", snapshot.login.clone().unwrap_or_default()));
                let _ = handle.emit("auth:changed", snapshot);
                let _ = handle.emit(
                    "ui:toast",
                    ToastPayload { kind: "success".into(), text: "GitHub подключён".into() }
                );
            }
            Err(AppError::Cancelled) => {
                logging::warn("auth", "Device flow отменён");
                let _ = handle.emit("auth:failed", "Авторизация отменена");
            }
            Err(error) => {
                logging::error("auth", &error.to_string());
                let _ = handle.emit("auth:failed", error.to_string());
            }
        }
    });

    Ok(payload)
}

#[tauri::command]
pub async fn auth_cancel_device(state: State<'_, AppState>) -> AppResult<()> {
    state.auth.cancel_device();
    Ok(())
}

#[tauri::command]
pub async fn auth_logout(state: State<'_, AppState>) -> AppResult<AuthState> {
    let result = state.auth.logout(&state.github).await?;
    logging::info("auth", "Выход из GitHub");
    Ok(result)
}