use indexmap::IndexMap;

use crate::config;
use crate::model::forge::ForgeManifest;

pub const SCRIPT_SECTION: &str = "ScriptFileRefs";
pub const STYLE_SECTION: &str = "styleSheets";

pub const GROUP_SECTIONS: [(&str, &str); 4] = [
    ("textsGroups", "texts"),
    ("texturesGroups", "textures"),
    ("widgetGroups", "widgets"),
    ("soundsGroups", "sounds")
];

// Жёсткие приоритеты CoreScripts выше значений forge.json
const COMMON_PRIORITY: [(&str, f64); 11] = [
    ("/Mods/SampleCommon/CoreScripts/AddonBaseUserMods.lua", 100.0),
    ("/Mods/SampleCommon/CoreScripts/AddonBase.lua", 99.99),
    ("/Mods/SampleCommon/CoreScripts/ClassesImplementation.lua", 99.98),
    ("/Mods/SampleCommon/CoreScripts/WidgetCoreUserMods.lua", 99.97),
    ("/Mods/SampleCommon/CoreScripts/AdvancedHandlersUserMods.lua", 99.96),
    ("/Mods/SampleCommon/CoreScripts/WidgetBaseClasses.lua", 99.95),
    ("/Mods/SampleCommon/SampleAddonBase.lua", 99.94),
    ("/Mods/SampleCommon/Scripts/CommonUtilityUserMods.lua", 99.93),
    ("/Mods/SampleCommon/Scripts/EscapeSequencePlugInUserMods.lua", 99.92),
    ("/Mods/SampleCommon/Scripts/WidgetDynamicList.lua", 99.91),
    ("/Mods/SampleCommon/Scripts/WidgetFactory.lua", 99.90)
];

pub fn common_priority(path: &str) -> Option<f64> {
    COMMON_PRIORITY
        .iter()
        .find(|(known, _)| *known == path)
        .map(|(_, value)| *value)
}

pub fn normalize(path: &str) -> Option<String> {
    let clean = path.replace('\\', "/").trim().to_string();
    if clean.is_empty() {
        None
    } else {
        Some(clean)
    }
}

pub fn is_sample_common(path: &str) -> bool {
    let clean = path.trim_start_matches('/');
    clean.starts_with("Mods/SampleCommon")
}

// SampleCommon абсолютный, остальное получает префикс источника
pub fn format_path(path: &str, prefix: &str) -> Option<String> {
    let normalized = normalize(path)?;
    if is_sample_common(&normalized) {
        return Some(if normalized.starts_with('/') {
            normalized
        } else {
            format!("/{normalized}")
        });
    }
    let clean = normalized.trim_start_matches('/').to_string();
    if prefix.is_empty() {
        Some(clean)
    } else {
        Some(format!("{prefix}/{clean}"))
    }
}

// Защита от выхода за пределы целевой папки
pub fn safe_relative(path: &str) -> bool {
    let clean = normalize(path).unwrap_or_default();
    !clean.is_empty()
        && !clean.starts_with('/')
        && !clean.contains(':')
        && clean.split('/').all(|part| part != ".." && part != ".")
}

pub fn group<'a>(manifest: &'a ForgeManifest, section: &str) -> Option<&'a IndexMap<String, String>> {
    match section {
        "textsGroups" => Some(&manifest.texts_groups),
        "texturesGroups" => Some(&manifest.textures_groups),
        "widgetGroups" => Some(&manifest.widget_groups),
        "soundsGroups" => Some(&manifest.sounds_groups),
        _ => None
    }
}

pub fn package_prefix(owner: &str, name: &str, version: &str) -> String {
    config::package_href_prefix(owner, name, version)
}

pub fn folder_name(manifest: &ForgeManifest, fallback: &str) -> String {
    let clean = manifest.name.trim();
    if clean.is_empty() {
        fallback.to_string()
    } else {
        clean.to_string()
    }
}

pub fn resolve_use_common(addon: &ForgeManifest, packages: &[ForgeManifest]) -> bool {
    addon.require.use_common_scripts || packages.iter().any(|item| item.require.use_common_scripts)
}