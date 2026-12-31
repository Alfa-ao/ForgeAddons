use indexmap::IndexMap;

use crate::forge::schema;
use crate::model::forge::ForgeManifest;

#[derive(Debug, Clone)]
pub struct PackageSource {
    pub manifest: ForgeManifest,
    pub owner: String,
    pub name: String,
    pub version: String
}

impl PackageSource {
    pub fn prefix(&self) -> String {
        schema::package_prefix(&self.owner, &self.name, &self.version)
    }
}

#[derive(Debug, Clone, Default)]
pub struct Merged {
    pub scripts: Vec<(String, f64)>,
    pub styles: Vec<String>,
    pub groups: Vec<(String, String, IndexMap<String, String>)>,
    pub use_common: bool,
    pub version: Option<String>,
    pub author: Option<String>
}

fn collect_scripts(target: &mut IndexMap<String, f64>, manifest: &ForgeManifest, prefix: &str) {
    for (path, priority) in &manifest.script_file_refs {
        let Some(formatted) = schema::format_path(path, prefix) else { continue };
        let value = schema::common_priority(&formatted).unwrap_or(*priority);
        target.insert(formatted, value);
    }
}

fn collect_styles(target: &mut Vec<String>, manifest: &ForgeManifest, prefix: &str) {
    for item in &manifest.style_sheets {
        if let Some(formatted) = schema::format_path(item, prefix) {
            if !target.contains(&formatted) {
                target.push(formatted);
            }
        }
    }
}

fn collect_groups(
    target: &mut Vec<(String, String, IndexMap<String, String>)>,
    manifest: &ForgeManifest,
    prefix: &str
) {
    for (section, item_name) in schema::GROUP_SECTIONS {
        let Some(source) = schema::group(manifest, section) else { continue };
        let Some(slot) = target.iter_mut().find(|(name, _, _)| *name == section) else { continue };
        for (key, value) in source {
            if let Some(formatted) = schema::format_path(value, prefix) {
                slot.2.insert(key.clone(), formatted);
            }
        }
        let _ = item_name;
    }
}

// Порядок: библиотеки, затем аддон, его значения перекрывают совпавшие
pub fn merge(addon: &ForgeManifest, packages: &[PackageSource]) -> Merged {
    let manifests: Vec<ForgeManifest> = packages.iter().map(|item| item.manifest.clone()).collect();
    let use_common = schema::resolve_use_common(addon, &manifests);

    let mut scripts: IndexMap<String, f64> = IndexMap::new();
    let mut styles: Vec<String> = Vec::new();
    let mut groups: Vec<(String, String, IndexMap<String, String>)> = schema::GROUP_SECTIONS
        .iter()
        .map(|(section, item)| (section.to_string(), item.to_string(), IndexMap::new()))
        .collect();

    for package in packages {
        let prefix = package.prefix();
        collect_scripts(&mut scripts, &package.manifest, &prefix);
        collect_styles(&mut styles, &package.manifest, &prefix);
        collect_groups(&mut groups, &package.manifest, &prefix);
    }
    collect_scripts(&mut scripts, addon, "");
    collect_styles(&mut styles, addon, "");
    collect_groups(&mut groups, addon, "");

    if use_common {
        scripts.retain(|path, _| !schema::is_sample_common(path));
        styles.retain(|path| !schema::is_sample_common(path));
        for (_, _, map) in groups.iter_mut() {
            map.retain(|_, path| !schema::is_sample_common(path));
        }
    }

    let mut rows: Vec<(String, f64)> = scripts.into_iter().collect();
    rows.sort_by(|left, right| right.1.partial_cmp(&left.1).unwrap_or(std::cmp::Ordering::Equal));

    let version = Some(addon.user_addon_info.version.trim().to_string()).filter(|value| !value.is_empty());
    let author = Some(addon.user_addon_info.author.trim().to_string()).filter(|value| !value.is_empty());

    Merged { scripts: rows, styles, groups, use_common, version, author }
}