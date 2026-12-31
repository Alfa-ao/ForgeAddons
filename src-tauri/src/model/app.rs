use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalogSource {
    pub owner: String,
    pub repo: String,
    pub branch: String,
    pub registered_file: String
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PathsInfo {
    pub config: String,
    pub cache: String,
    pub logs: String,
    pub addons: Option<String>,
    pub forge_store: Option<String>,
    pub packages: Option<String>
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    pub name: String,
    pub version: String,
    pub catalog: CatalogSource,
    pub manual_cooldown_sec: u64,
    pub passive_sync_sec: u64,
    pub oauth_configured: bool,
    pub paths: PathsInfo,
    pub game_path: Option<String>,
    pub trash_dir: String
}
