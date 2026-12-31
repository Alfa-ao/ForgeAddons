use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use reqwest::header::{HeaderMap, HeaderValue, ACCEPT, AUTHORIZATION, IF_MODIFIED_SINCE, IF_NONE_MATCH, USER_AGENT};
use reqwest::StatusCode;
use serde::de::DeserializeOwned;
use tokio::sync::{Mutex, RwLock, Semaphore};

use crate::config;
use crate::error::{AppError, AppResult};
use crate::jsonx;

use super::cache::{CacheMeta, CacheStats, HttpCache};
use super::ratelimit::{now_unix, RateLimitInfo, RateState};
use super::types::UserInfo;

const UA: &str = concat!("ForgeAddons/", env!("CARGO_PKG_VERSION"));
const NOT_FOUND_TTL: u64 = 600;
const ATTEMPTS: u32 = 3;

#[derive(Debug, Clone, Copy)]
pub enum Freshness {
    Ttl(u64),
    Revalidate
}

#[derive(Debug, Clone)]
pub struct Fetched {
    pub bytes: Vec<u8>,
    pub from_cache: bool,
    pub status: u16,
    pub url: String
}

impl Fetched {
    pub fn text(&self) -> String {
        String::from_utf8_lossy(&self.bytes).into_owned()
    }
}

pub struct GithubClient {
    http: reqwest::Client,
    cache: HttpCache,
    rate: Arc<RateState>,
    token: RwLock<Option<String>>,
    api_lock: Mutex<()>,
    raw_gate: Semaphore,
    max_wait: u64
}

impl GithubClient {
    pub fn new(cache_root: PathBuf) -> AppResult<Self> {
        let http = reqwest::Client::builder()
            .user_agent(UA)
            .connect_timeout(Duration::from_secs(10))
            .timeout(Duration::from_secs(60))
            .pool_idle_timeout(Duration::from_secs(30))
            .build()
            .map_err(|e| AppError::Network(e.to_string()))?;
        Ok(Self {
            http,
            cache: HttpCache::new(cache_root),
            rate: Arc::new(RateState::default()),
            token: RwLock::new(None),
            api_lock: Mutex::new(()),
            raw_gate: Semaphore::new(3),
            max_wait: 20
        })
    }

    pub fn http(&self) -> &reqwest::Client {
        &self.http
    }

    pub async fn set_token(&self, token: Option<String>) {
        *self.token.write().await = token;
    }

    pub async fn has_token(&self) -> bool {
        self.token.read().await.is_some()
    }

    pub fn rate(&self) -> RateLimitInfo {
        self.rate.snapshot()
    }
    
    fn note(&self, url: &str, fetched: &Fetched) {
        let source = if fetched.from_cache { "кеш" } else { "сеть" };
        crate::logging::debug(
            "http",
            &format!("{} {} · {} байт · {}", fetched.status, url, fetched.bytes.len(), source)
        );
    }
    
    pub fn rate_wait(&self) -> u64 {
        self.rate.wait_seconds()
    }

    pub fn cache_stats(&self) -> CacheStats {
        self.cache.stats()
    }

    pub fn cached_path(&self, url: &str) -> Option<PathBuf> {
        self.cache.stored_path(url)
    }
    
    pub fn clear_cache(&self) -> AppResult<CacheStats> {
        self.cache.clear()?;
        Ok(self.cache.stats())
    }

    async fn wait_gate(&self) -> AppResult<()> {
        let wait = self.rate.wait_seconds();
        if wait == 0 {
            return Ok(());
        }
        if wait > self.max_wait {
            return Err(AppError::RateLimited(wait));
        }
        tokio::time::sleep(Duration::from_secs(wait)).await;
        Ok(())
    }

    fn base_headers(accept: &str, token: Option<&String>) -> AppResult<HeaderMap> {
        let mut headers = HeaderMap::new();
        headers.insert(USER_AGENT, HeaderValue::from_static(UA));
        headers.insert(
            ACCEPT,
            HeaderValue::from_str(accept).map_err(|e| AppError::Message(e.to_string()))?
        );
        if let Some(value) = token {
            let bearer = format!("Bearer {value}");
            headers.insert(
                AUTHORIZATION,
                HeaderValue::from_str(&bearer).map_err(|e| AppError::Message(e.to_string()))?
            );
        }
        Ok(headers)
    }

    pub async fn get(&self, url: &str, freshness: Freshness, accept: &str, is_api: bool) -> AppResult<Fetched> {
        if let Freshness::Ttl(ttl) = freshness {
            if let Some(entry) = self.cache.read(url) {
                let age = now_unix().saturating_sub(entry.meta.stored_at);
                let allowed = if entry.meta.status == 404 { NOT_FOUND_TTL } else { ttl };
                if age < allowed {
                    let fetched = Fetched { 
                        bytes: entry.bytes, 
                        from_cache: true, 
                        status: entry.meta.status,
                        url: entry.meta.final_url.clone().unwrap_or_else(|| url.to_string())
                    };
                    self.note(url, &fetched);
                    return Ok(fetched);
                }
            }
        }

        let _api_guard = if is_api { Some(self.api_lock.lock().await) } else { None };
        let _raw_permit = if is_api {
            None
        } else {
            Some(self.raw_gate.acquire().await.map_err(|_| AppError::Cancelled)?)
        };

        let mut conditional = true;
        let mut attempt = 0u32;

        loop {
            attempt += 1;
            self.wait_gate().await?;

            let cached = if conditional { self.cache.read(url) } else { None };
            let token = self.token.read().await.clone();
            let mut headers = Self::base_headers(accept, token.as_ref())?;
            if let Some(entry) = &cached {
                if let Some(etag) = &entry.meta.etag {
                    if let Ok(value) = HeaderValue::from_str(etag) {
                        headers.insert(IF_NONE_MATCH, value);
                    }
                } else if let Some(stamp) = &entry.meta.last_modified {
                    if let Ok(value) = HeaderValue::from_str(stamp) {
                        headers.insert(IF_MODIFIED_SINCE, value);
                    }
                }
            }

            let sent = self.http.get(url).headers(headers).send().await;
            let response = match sent {
                Ok(response) => response,
                Err(error) => {
                    if attempt >= ATTEMPTS {
                        return Err(AppError::Network(error.to_string()));
                    }
                    tokio::time::sleep(Duration::from_secs(1 << attempt)).await;
                    continue;
                }
            };

            let status = response.status();
            self.rate.observe(response.headers(), token.is_some());

            if status == StatusCode::NOT_MODIFIED {
                if let Some(entry) = self.cache.read(url) {
                    self.cache.touch(url, &entry.meta)?;
                    let fetched = Fetched { 
                        bytes: entry.bytes, 
                        from_cache: true, 
                        status: 200,
                        url: entry.meta.final_url.clone().unwrap_or_else(|| url.to_string())
                    };
                    self.note(url, &fetched);
                    return Ok(fetched);
                }
                conditional = false;
                continue;
            }

            if status == StatusCode::UNAUTHORIZED {
                return Err(AppError::Unauthorized);
            }

            if status == StatusCode::FORBIDDEN || status == StatusCode::TOO_MANY_REQUESTS {
                let retry_after = response
                    .headers()
                    .get("retry-after")
                    .and_then(|value| value.to_str().ok())
                    .and_then(|value| value.parse::<u64>().ok());
                let wait = retry_after.unwrap_or_else(|| self.rate.wait_seconds().max(60));
                self.rate.block_for(wait);
                if attempt >= ATTEMPTS || wait > self.max_wait {
                    return Err(AppError::RateLimited(wait));
                }
                tokio::time::sleep(Duration::from_secs(wait)).await;
                continue;
            }

            if status == StatusCode::NOT_FOUND {
                let meta = CacheMeta {
                    url: url.to_string(),
                    final_url: None,
                    etag: None,
                    last_modified: None,
                    content_type: None,
                    status: 404,
                    stored_at: now_unix(),
                    body: None
                };
                let _ = self.cache.write(url, &meta, b"");
                return Err(AppError::NotFound(url.to_string()));
            }

            if status.is_server_error() {
                if attempt >= ATTEMPTS {
                    return Err(AppError::Github(format!("{} {status}", url)));
                }
                tokio::time::sleep(Duration::from_secs(1 << attempt)).await;
                continue;
            }

            if !status.is_success() {
                return Err(AppError::Github(format!("{} {status}", url)));
            }

            let text_header = |name: &str| {
                response
                    .headers()
                    .get(name)
                    .and_then(|value| value.to_str().ok())
                    .map(|value| value.to_string())
            };
            let etag = text_header("etag");
            let last_modified = text_header("last-modified");
            let content_type = text_header("content-type");
            
            // Успешный ответ, адрес снимается до чтения тела
            let final_url = response.url().to_string();
            let bytes = response.bytes().await.map_err(|e| AppError::Network(e.to_string()))?;
            let meta = CacheMeta {
                url: url.to_string(),
                final_url: Some(final_url.clone()),
                etag,
                last_modified,
                content_type,
                status: status.as_u16(),
                stored_at: now_unix(),
                body: None
            };
            
            let _ = self.cache.write(url, &meta, &bytes);
            let fetched = Fetched { 
                bytes: bytes.to_vec(), 
                from_cache: false, 
                status: status.as_u16(), 
                url: final_url 
            };
            self.note(url, &fetched);
            return Ok(fetched)
        }
    }

    pub async fn raw(&self, owner: &str, repo: &str, reference: &str, path: &str, freshness: Freshness) -> AppResult<Fetched> {
        let url = config::raw_url(owner, repo, reference, path);
        self.get(&url, freshness, "application/vnd.github.raw", false).await
    }

    pub async fn api_value(&self, path: &str, freshness: Freshness) -> AppResult<serde_json::Value> {
        let url = format!("{}{path}", config::API_BASE);
        let fetched = self.get(&url, freshness, "application/vnd.github+json", true).await?;
        jsonx::parse(&fetched.text())
    }

    pub async fn api_json<T: DeserializeOwned>(&self, path: &str, freshness: Freshness) -> AppResult<T> {
        let value = self.api_value(path, freshness).await?;
        jsonx::from_value(&value)
    }
     
    // Адрес ассета предсказуем, обращение к API не требуется
    pub fn asset_url(owner: &str, repo: &str, reference: Option<&str>, name: &str) -> String {
        match reference {
            Some(tag) => format!("https://github.com/{owner}/{repo}/releases/download/{tag}/{name}"),
            None => format!("https://github.com/{owner}/{repo}/releases/latest/download/{name}")
        }
    }

    pub async fn asset(
        &self,
        owner: &str,
        repo: &str,
        reference: Option<&str>,
        name: &str,
        freshness: Freshness
    ) -> AppResult<Fetched> {
        let url = Self::asset_url(owner, repo, reference, name);
        self.get(&url, freshness, "application/octet-stream", false).await
    }

    // Проверка токена без кеша и без условных заголовков
    pub async fn probe_user(&self, token: &str) -> AppResult<UserInfo> {
        let url = format!("{}/user", config::API_BASE);
        let headers = Self::base_headers("application/vnd.github+json", Some(&token.to_string()))?;
        let response = self
            .http
            .get(&url)
            .headers(headers)
            .send()
            .await
            .map_err(|e| AppError::Network(e.to_string()))?;
        let status = response.status();
        self.rate.observe(response.headers(), true);
        if status == StatusCode::UNAUTHORIZED {
            return Err(AppError::Unauthorized);
        }
        if !status.is_success() {
            return Err(AppError::Github(format!("Проверка токена: {status}")));
        }
        let value: serde_json::Value = response.json().await.map_err(|e| AppError::Network(e.to_string()))?;
        Ok(serde_json::from_value(value)?)
    }
}