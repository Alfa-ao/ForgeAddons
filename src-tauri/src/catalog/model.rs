use serde::{Deserialize, Serialize};

use crate::model::catalog::AddonCard;

pub const SNAPSHOT_VERSION: u32 = 1;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncIssue {
    pub scope: String,
    pub target: String,
    pub message: String
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AuthorState {
    pub login: String,
    pub repository: String,
    pub branch: String,
    pub entries: u32,
    pub ok: bool,
    pub error: Option<String>
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalogSnapshot {
    pub version: u32,
    pub fetched_at: u64,
    #[serde(default)]
    pub authors: Vec<AuthorState>,
    #[serde(default)]
    pub cards: Vec<AddonCard>,
    #[serde(default)]
    pub issues: Vec<SyncIssue>
}

impl Default for CatalogSnapshot {
    fn default() -> Self {
        Self {
            version: SNAPSHOT_VERSION,
            fetched_at: 0,
            authors: Vec::new(),
            cards: Vec::new(),
            issues: Vec::new()
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryEntry {
    pub tag: String,
    pub date: Option<String>,
    pub name: Option<String>,
    pub notes: Option<String>,
    pub readme: Option<String>
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SyncMode {
    Startup,
    Manual,
    Passive
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncStatus {
    pub syncing: bool,
    pub authorized: bool,
    pub cooldown_left: u64,
    pub last_sync_at: u64,
    pub passive_sec: u64,
    pub cards: u32
}