use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::config;

fn schema_version() -> String {
    config::SCHEMA_VERSION.into()
}

// Реестр /Mods/ForgeAddons/ForgeAddons.json
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstalledAddon {
    pub id: String,
    pub owner: String,
    pub repository: String,
    pub name: String,
    pub folder: String,
    pub version: String,
    #[serde(default)]
    pub manifest_sha: Option<String>,
    #[serde(default)]
    pub package_sha: Option<String>,
    pub enabled: bool,
    pub installed_at: String,
    #[serde(default)]
    pub require: BTreeMap<String, String>,
    #[serde(default)]
    pub resolved: BTreeMap<String, String>,
    #[serde(default)]
    pub files: Vec<String>
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ForgeAddonsRegistry {
    #[serde(default = "schema_version")]
    pub version: String,
    #[serde(default)]
    pub addons: Vec<InstalledAddon>
}

impl Default for ForgeAddonsRegistry {
    fn default() -> Self {
        Self { version: schema_version(), addons: Vec::new() }
    }
}

// Индекс общих зависимостей /Mods/ForgeAddons/Packages/packages.json
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstalledPackage {
    pub tag: String,
    pub name: String,
    pub version: String,
    #[serde(default)]
    pub manifest_sha: Option<String>,
    #[serde(default)]
    pub package_sha: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub manifest: Option<crate::model::forge::PackageManifest>,
    #[serde(default)]
    pub used_by: Vec<String>,
    #[serde(default)]
    pub files: Vec<String>
}

impl InstalledPackage {
    pub fn key(tag: &str, version: &str) -> String {
        format!("{}@{}", tag.to_lowercase(), version.trim())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PackagesRegistry {
    #[serde(default = "schema_version")]
    pub version: String,
    #[serde(default)]
    pub packages: Vec<InstalledPackage>
}

impl Default for PackagesRegistry {
    fn default() -> Self {
        Self { version: schema_version(), packages: Vec::new() }
    }
}