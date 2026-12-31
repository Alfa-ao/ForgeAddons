use std::collections::BTreeMap;

use serde::Serialize;

use super::registry::InstalledPackage;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GameStatus {
    pub configured: bool,
    pub detected: bool,
    pub source: String,
    pub issue: Option<String>,
    pub root: Option<String>,
    pub addons: Option<String>,
    pub forge_store: Option<String>,
    pub packages: Option<String>,
    pub addons_exist: bool,
    pub api_version: Option<String>,
    pub game_running: bool
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InstalledAddonView {
    pub id: Option<String>,
    pub folder: String,
    pub path: String,
    pub name: String,
    pub display_name: Option<String>,
    pub owner: Option<String>,
    pub repository: Option<String>,
    pub version: Option<String>,
    pub enabled: bool,
    pub registered: bool,
    pub external: bool,
    pub forge_present: bool,
    pub forge_compatible: bool,
    pub xdb_present: bool,
    pub legacy_packages: bool,
    pub api_required: Option<String>,
    pub api_mismatch: bool,
    pub requires: BTreeMap<String, String>,
    pub missing_packages: Vec<String>,
    pub update_tag: Option<String>,
    pub manifest_changed: bool,
    pub issues: Vec<String>
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InstalledView {
    pub status: GameStatus,
    pub addons: Vec<InstalledAddonView>,
    pub packages: Vec<InstalledPackage>,
    pub orphans: Vec<String>,
    pub issues: Vec<String>
}