use serde::Serialize;
use tauri::State;

use crate::error::AppResult;
use crate::github::cache::CacheStats;
use crate::github::ratelimit::RateLimitInfo;
use crate::state::AppState;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GithubStatus {
    pub authorized: bool,
    pub rate: RateLimitInfo,
    pub cache: CacheStats,
    pub wait_seconds: u64
}

#[tauri::command]
pub async fn github_status(state: State<'_, AppState>) -> AppResult<GithubStatus> {
    Ok(GithubStatus {
        authorized: state.github.has_token().await,
        rate: state.github.rate(),
        cache: state.github.cache_stats(),
        wait_seconds: state.github.rate_wait()
    })
}

#[tauri::command]
pub async fn github_clear_cache(state: State<'_, AppState>) -> AppResult<CacheStats> {
    state.github.clear_cache()
}