use std::collections::BTreeMap;
use indexmap::IndexMap;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::Value;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum AddonKind {
    #[default]
    Addon,
    Library
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct UserAddonInfo {
    pub version: String,
    pub author: String
}

impl UserAddonInfo {
    pub fn is_empty(&self) -> bool {
        self.version.trim().is_empty() && self.author.trim().is_empty()
    }
}

// require: служебные ключи отдельно, остальные трактовка Owner/Repo
#[derive(Debug, Clone, Default)]
pub struct Require {
    pub api: Option<String>,
    pub use_common_scripts: bool,
    pub packages: BTreeMap<String, String>
}

impl<'de> Deserialize<'de> for Require {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let map = serde_json::Map::<String, Value>::deserialize(deserializer)?;
        let mut result = Require::default();
        for (key, value) in map {
            match key.trim() {
                "api" => result.api = value.as_str().map(|item| item.trim().to_string()),
                "useCommonScripts" => result.use_common_scripts = value.as_bool().unwrap_or(false),
                _ => {
                    if key.contains('/') {
                        if let Some(tag) = value.as_str() {
                            result.packages.insert(key.trim().to_string(), tag.trim().to_string());
                        }
                    }
                }
            }
        }
        Ok(result)
    }
}

impl Serialize for Require {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serde_json::Map::new();
        if let Some(api) = &self.api {
            map.insert("api".into(), Value::String(api.clone()));
        }
        map.insert("useCommonScripts".into(), Value::Bool(self.use_common_scripts));
        for (key, tag) in &self.packages {
            map.insert(key.clone(), Value::String(tag.clone()));
        }
        map.serialize(serializer)
    }
}

// Описание архива релиза, имя задаёт адрес ассета
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ForgePackage {
    pub name: String,
    #[serde(default)]
    pub size: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sha256: Option<String>
}

impl ForgePackage {
    pub fn valid(&self) -> bool {
        !self.name.trim().is_empty()
    }

    // Допустим префикс алгоритма вида sha256:abcd
    pub fn digest(&self) -> Option<String> {
        let raw = self.sha256.as_ref()?.trim().to_lowercase();
        let clean = raw.rsplit(':').next().unwrap_or(raw.as_str()).to_string();
        let ok = clean.len() == 64 && clean.chars().all(|ch| ch.is_ascii_hexdigit());
        if ok { Some(clean) } else { None }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ForgeSection {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub downloads: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub package: Option<ForgePackage>
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ForgeManifest {
    pub version: String,
    #[serde(default, skip_serializing_if = "UserAddonInfo::is_empty")]
    pub user_addon_info: UserAddonInfo,
    pub name: String,
    #[serde(rename = "type")]
    pub kind: AddonKind,
    pub require: Require,
    #[serde(rename = "ScriptFileRefs", alias = "scriptFileRefs", alias = "files", skip_serializing_if = "IndexMap::is_empty")]
    pub script_file_refs: IndexMap<String, f64>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub style_sheets: Vec<String>,
    #[serde(skip_serializing_if = "IndexMap::is_empty")]
    pub texts_groups: IndexMap<String, String>,
    #[serde(skip_serializing_if = "IndexMap::is_empty")]
    pub textures_groups: IndexMap<String, String>,
    #[serde(skip_serializing_if = "IndexMap::is_empty")]
    pub widget_groups: IndexMap<String, String>,
    #[serde(skip_serializing_if = "IndexMap::is_empty")]
    pub sounds_groups: IndexMap<String, String>,
    #[serde(rename = "forge", alias = "ForgeAddons", alias = "forgeAddons", skip_serializing_if = "Option::is_none")]
    pub forge: Option<ForgeSection>
}

impl ForgeManifest {
    pub fn package(&self) -> Option<&ForgePackage> {
        self.forge.as_ref()?.package.as_ref().filter(|item| item.valid())
    }

    pub fn is_compatible(&self) -> bool {
        self.version.trim() == crate::config::SCHEMA_VERSION
    }

    pub fn prune(&mut self) {
        if let Some(section) = &self.forge {
            if section.downloads.is_empty() && section.package.is_none() {
                self.forge = None;
            }
        }
    }
}

// Минимальный срез манифеста пакета, достаточный для пересборки XDB
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PackageManifest {
    #[serde(rename = "useCommonScripts")]
    pub use_common_scripts: bool,
    #[serde(rename = "ScriptFileRefs", skip_serializing_if = "IndexMap::is_empty")]
    pub script_file_refs: IndexMap<String, f64>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub style_sheets: Vec<String>,
    #[serde(skip_serializing_if = "IndexMap::is_empty")]
    pub texts_groups: IndexMap<String, String>,
    #[serde(skip_serializing_if = "IndexMap::is_empty")]
    pub textures_groups: IndexMap<String, String>,
    #[serde(skip_serializing_if = "IndexMap::is_empty")]
    pub widget_groups: IndexMap<String, String>,
    #[serde(skip_serializing_if = "IndexMap::is_empty")]
    pub sounds_groups: IndexMap<String, String>
}

impl PackageManifest {
    pub fn from_full(value: &ForgeManifest) -> Self {
        Self {
            use_common_scripts: value.require.use_common_scripts,
            script_file_refs: value.script_file_refs.clone(),
            style_sheets: value.style_sheets.clone(),
            texts_groups: value.texts_groups.clone(),
            textures_groups: value.textures_groups.clone(),
            widget_groups: value.widget_groups.clone(),
            sounds_groups: value.sounds_groups.clone()
        }
    }

    // Развёртка в полный манифест для merge, имя и владелец не нужны
    pub fn into_forge(self) -> ForgeManifest {
        ForgeManifest {
            require: Require {
                use_common_scripts: self.use_common_scripts,
                ..Default::default()
            },
            script_file_refs: self.script_file_refs,
            style_sheets: self.style_sheets,
            texts_groups: self.texts_groups,
            textures_groups: self.textures_groups,
            widget_groups: self.widget_groups,
            sounds_groups: self.sounds_groups,
            ..Default::default()
        }
    }
}