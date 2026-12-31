use std::collections::BTreeMap;
use serde::{Deserialize, Serialize};

fn true_default() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalogEntry {
    #[serde(default = "true_default")]
    pub enable: bool,
    #[serde(default)]
    pub name: String,
    pub repository: String,
    #[serde(default, alias = "old", alias = "repository_old")]
    pub repository_old: Option<String>,
    #[serde(default)]
    pub images: Vec<String>,
    #[serde(default)]
    pub categories: Vec<String>,
    #[serde(default)]
    pub versions: Vec<String>
}

// Карточка каталога: витрина плюс данные из батча автора, ленты и манифеста
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AddonCard {
    pub id: String,
    pub owner: String,
    pub repository: String,
    pub display_name: String,
    pub latest_tag: Option<String>,
    #[serde(default)]
    pub versions: Vec<String>,
    #[serde(default)]
    pub manifest_sha: Option<String>,
    #[serde(default)]
    pub package_size: u64,
    #[serde(default)]
    pub supported: bool,
    pub image_urls: Vec<String>,
    pub image_paths: Vec<String>,
    pub readme: Option<String>,
    pub description: Option<String>,
    pub stars: u32,
    pub size_bytes: u64,
    pub size_source: String,
    pub updated_at: Option<String>,
    pub license: Option<String>,
    pub api_required: Option<String>,
    pub use_common_scripts: bool,
    pub requires: BTreeMap<String, String>,
    pub categories: Vec<String>,
    pub repository_old: Option<String>,
    pub default_branch: String,
    pub forge_name: Option<String>
}

impl AddonCard {
    pub fn make_id(owner: &str, repository: &str) -> String {
        format!("{}/{}", owner.to_lowercase(), repository.to_lowercase())
    }
}