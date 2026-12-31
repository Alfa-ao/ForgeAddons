use std::sync::Mutex;

use chrono::Utc;
use reqwest::header::HeaderMap;
use serde::Serialize;

pub fn now_unix() -> u64 {
    Utc::now().timestamp().max(0) as u64
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RateLimitInfo {
    pub known: bool,
    pub limit: u32,
    pub remaining: u32,
    pub used: u32,
    pub reset_at: u64,
    pub authenticated: bool,
    pub blocked_until: u64
}

#[derive(Default)]
pub struct RateState {
    inner: Mutex<RateLimitInfo>
}

impl RateState {
    pub fn snapshot(&self) -> RateLimitInfo {
        self.inner.lock().map(|guard| guard.clone()).unwrap_or_default()
    }

    pub fn observe(&self, headers: &HeaderMap, authenticated: bool) {
        let number = |name: &str| {
            headers
                .get(name)
                .and_then(|value| value.to_str().ok())
                .and_then(|value| value.parse::<u64>().ok())
        };
        let mut guard = match self.inner.lock() {
            Ok(guard) => guard,
            Err(_) => return
        };
        if let Some(value) = number("x-ratelimit-limit") {
            guard.limit = value as u32;
            guard.known = true;
        }
        if let Some(value) = number("x-ratelimit-remaining") {
            guard.remaining = value as u32;
            guard.known = true;
        }
        if let Some(value) = number("x-ratelimit-used") {
            guard.used = value as u32;
        }
        if let Some(value) = number("x-ratelimit-reset") {
            guard.reset_at = value;
        }
        guard.authenticated = authenticated;
    }

    pub fn block_for(&self, seconds: u64) {
        if let Ok(mut guard) = self.inner.lock() {
            let until = now_unix() + seconds;
            if until > guard.blocked_until {
                guard.blocked_until = until;
            }
        }
    }

    // Остаток ожидания до ближайшего разрешённого запроса
    pub fn wait_seconds(&self) -> u64 {
        let now = now_unix();
        let guard = match self.inner.lock() {
            Ok(guard) => guard,
            Err(_) => return 0
        };
        let mut wait = guard.blocked_until.saturating_sub(now);
        if guard.known && guard.remaining == 0 {
            wait = wait.max(guard.reset_at.saturating_sub(now) + 1);
        }
        wait
    }
}
