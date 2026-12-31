use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use reqwest::header::{ACCEPT, USER_AGENT};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tokio::sync::RwLock;

use crate::config;
use crate::error::{AppError, AppResult};
use crate::model::task::AuthState;

use super::client::GithubClient;
use super::ratelimit::now_unix;
use super::types::{DeviceCodeResponse, TokenResponse};

const SERVICE: &str = "ForgeAddons";
const ACCOUNT: &str = "github";
const DEVICE_CODE_URL: &str = "https://github.com/login/device/code";
const TOKEN_URL: &str = "https://github.com/login/oauth/access_token";
const UA: &str = concat!("ForgeAddons/", env!("CARGO_PKG_VERSION"));

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StoredCredential {
    pub access_token: String,
    pub refresh_token: Option<String>,
    pub expires_at: Option<u64>,
    pub scope: Option<String>,
    pub login: Option<String>,
    pub avatar_url: Option<String>,
    pub kind: String
}

pub struct AuthManager {
    credential: RwLock<Option<StoredCredential>>,
    device_cancel: AtomicBool,
    device_busy: AtomicBool
}

fn entry() -> AppResult<keyring::Entry> {
    keyring::Entry::new(SERVICE, ACCOUNT).map_err(|e| AppError::Credential(e.to_string()))
}

fn read_credential() -> Option<StoredCredential> {
    let item = entry().ok()?;
    let text = item.get_password().ok()?;
    serde_json::from_str(&text).ok()
}

fn write_credential(value: &StoredCredential) -> AppResult<()> {
    let text = serde_json::to_string(value)?;
    entry()?.set_password(&text).map_err(|e| AppError::Credential(e.to_string()))
}

fn drop_credential() -> AppResult<()> {
    match entry()?.delete_credential() {
        Ok(()) => Ok(()),
        Err(keyring::Error::NoEntry) => Ok(()),
        Err(error) => Err(AppError::Credential(error.to_string()))
    }
}

impl AuthManager {
    pub fn new() -> Self {
        Self {
            credential: RwLock::new(read_credential()),
            device_cancel: AtomicBool::new(false),
            device_busy: AtomicBool::new(false)
        }
    }

    pub async fn token(&self) -> Option<String> {
        self.credential.read().await.as_ref().map(|item| item.access_token.clone())
    }

    pub async fn state(&self) -> AuthState {
        match self.credential.read().await.as_ref() {
            Some(item) => AuthState {
                authorized: true,
                login: item.login.clone(),
                avatar_url: item.avatar_url.clone(),
                scope: item.scope.clone(),
                kind: Some(item.kind.clone()),
                expires_at: item.expires_at
            },
            None => AuthState {
                authorized: false,
                login: None,
                avatar_url: None,
                scope: None,
                kind: None,
                expires_at: None
            }
        }
    }

    async fn apply(&self, client: &GithubClient, value: StoredCredential) -> AppResult<AuthState> {
        write_credential(&value)?;
        client.set_token(Some(value.access_token.clone())).await;
        *self.credential.write().await = Some(value);
        Ok(self.state().await)
    }

    pub async fn login_pat(&self, client: &GithubClient, token: &str) -> AppResult<AuthState> {
        let clean = token.trim();
        if clean.is_empty() {
            return Err(AppError::Message("Токен не задан".into()));
        }
        let user = client.probe_user(clean).await?;
        let value = StoredCredential {
            access_token: clean.to_string(),
            refresh_token: None,
            expires_at: None,
            scope: None,
            login: Some(user.login),
            avatar_url: user.avatar_url,
            kind: "pat".into()
        };
        self.apply(client, value).await
    }

    pub async fn logout(&self, client: &GithubClient) -> AppResult<AuthState> {
        self.cancel_device();
        drop_credential()?;
        client.set_token(None).await;
        *self.credential.write().await = None;
        Ok(self.state().await)
    }

    pub fn cancel_device(&self) {
        self.device_cancel.store(true, Ordering::SeqCst);
    }

    pub fn device_busy(&self) -> bool {
        self.device_busy.load(Ordering::SeqCst)
    }

    pub async fn start_device(&self, client: &GithubClient) -> AppResult<DeviceCodeResponse> {
        if config::OAUTH_CLIENT_ID.is_empty() {
            return Err(AppError::Message("Client ID приложения GitHub не задан".into()));
        }
        if self.device_busy() {
            return Err(AppError::Message("Авторизация уже запущена".into()));
        }
        let response = client
            .http()
            .post(DEVICE_CODE_URL)
            .header(USER_AGENT, UA)
            .header(ACCEPT, "application/json")
            .form(&[("client_id", config::OAUTH_CLIENT_ID), ("scope", config::OAUTH_SCOPES)])
            .send()
            .await
            .map_err(|e| AppError::Network(e.to_string()))?;
        let value: Value = response.json().await.map_err(|e| AppError::Network(e.to_string()))?;
        if let Some(error) = value.get("error").and_then(|item| item.as_str()) {
            let detail = value
                .get("error_description")
                .and_then(|item| item.as_str())
                .unwrap_or(error);
            return Err(AppError::Github(detail.to_string()));
        }
        let parsed: DeviceCodeResponse = serde_json::from_value(value)?;
        self.device_cancel.store(false, Ordering::SeqCst);
        self.device_busy.store(true, Ordering::SeqCst);
        Ok(parsed)
    }

    // Опрос до подтверждения, интервал растёт по slow_down
    pub async fn poll_device(&self, client: &GithubClient, device: DeviceCodeResponse) -> AppResult<AuthState> {
        let mut interval = device.interval.max(5);
        let deadline = now_unix() + device.expires_in;
        let result = loop {
            if self.device_cancel.load(Ordering::SeqCst) {
                break Err(AppError::Cancelled);
            }
            if now_unix() >= deadline {
                break Err(AppError::Github("Код подтверждения истёк".into()));
            }
            tokio::time::sleep(Duration::from_secs(interval)).await;

            let sent = client
                .http()
                .post(TOKEN_URL)
                .header(USER_AGENT, UA)
                .header(ACCEPT, "application/json")
                .form(&[
                    ("client_id", config::OAUTH_CLIENT_ID),
                    ("device_code", device.device_code.as_str()),
                    ("grant_type", "urn:ietf:params:oauth:grant-type:device_code")
                ])
                .send()
                .await;

            let response = match sent {
                Ok(response) => response,
                Err(_) => continue
            };
            let value: Value = match response.json().await {
                Ok(value) => value,
                Err(_) => continue
            };

            if let Some(error) = value.get("error").and_then(|item| item.as_str()) {
                match error {
                    "authorization_pending" => continue,
                    "slow_down" => {
                        interval = value.get("interval").and_then(|item| item.as_u64()).unwrap_or(interval + 5);
                        continue;
                    }
                    "expired_token" => break Err(AppError::Github("Код подтверждения истёк".into())),
                    "access_denied" => break Err(AppError::Github("Авторизация отклонена".into())),
                    other => break Err(AppError::Github(other.to_string()))
                }
            }

            let token: TokenResponse = match serde_json::from_value(value) {
                Ok(token) => token,
                Err(error) => break Err(AppError::Json(error))
            };
            let access = match token.access_token {
                Some(access) => access,
                None => break Err(AppError::Github("Токен не получен".into()))
            };
            let user = match client.probe_user(&access).await {
                Ok(user) => user,
                Err(error) => break Err(error)
            };
            let value = StoredCredential {
                access_token: access,
                refresh_token: token.refresh_token,
                expires_at: token.expires_in.map(|seconds| now_unix() + seconds),
                scope: token.scope,
                login: Some(user.login),
                avatar_url: user.avatar_url,
                kind: "device".into()
            };
            break self.apply(client, value).await;
        };
        self.device_busy.store(false, Ordering::SeqCst);
        result
    }

    // Обновление пары токенов до истечения срока
    pub async fn ensure_fresh(&self, client: &GithubClient) -> AppResult<()> {
        let snapshot = self.credential.read().await.clone();
        let Some(mut value) = snapshot else { return Ok(()) };
        let Some(expires_at) = value.expires_at else { return Ok(()) };
        if now_unix() + 120 < expires_at {
            return Ok(());
        }
        let Some(refresh) = value.refresh_token.clone() else {
            return Err(AppError::Unauthorized);
        };
        let response = client
            .http()
            .post(TOKEN_URL)
            .header(USER_AGENT, UA)
            .header(ACCEPT, "application/json")
            .form(&[
                ("client_id", config::OAUTH_CLIENT_ID),
                ("grant_type", "refresh_token"),
                ("refresh_token", refresh.as_str())
            ])
            .send()
            .await
            .map_err(|e| AppError::Network(e.to_string()))?;
        let parsed: TokenResponse = response.json().await.map_err(|e| AppError::Network(e.to_string()))?;
        if let Some(error) = parsed.error {
            return Err(AppError::Github(error));
        }
        let Some(access) = parsed.access_token else {
            return Err(AppError::Unauthorized);
        };
        value.access_token = access;
        if parsed.refresh_token.is_some() {
            value.refresh_token = parsed.refresh_token;
        }
        value.expires_at = parsed.expires_in.map(|seconds| now_unix() + seconds);
        self.apply(client, value).await?;
        Ok(())
    }
}