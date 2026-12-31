use std::path::{Path, PathBuf};

use chrono::Local;
use indexmap::IndexMap;

use crate::config;
use crate::error::AppResult;
use crate::forge::schema;
use crate::fsx;

use super::merge::Merged;
use super::xml::{self, Element};

pub fn load_or_new(path: &Path) -> AppResult<Element> {
    if path.is_file() {
        let text = std::fs::read_to_string(path)?;
        if let Ok(root) = xml::parse(&text) {
            if root.name == "UIAddon" {
                return Ok(root);
            }
        }
    }
    Ok(Element::new("UIAddon"))
}

// Активный файл зависит от состояния аддона
pub fn active_path(addon_root: &Path) -> PathBuf {
    let enabled = addon_root.join(config::XDB_FILE);
    if enabled.is_file() {
        return enabled;
    }
    let disabled = addon_root.join(config::XDB_DISABLED_FILE);
    if disabled.is_file() {
        return disabled;
    }
    enabled
}

pub fn backup(addon_root: &Path) -> AppResult<Option<PathBuf>> {
    let source = active_path(addon_root);
    if !source.is_file() {
        return Ok(None);
    }
    let dir = addon_root.join(config::BACKUPS_DIR);
    fsx::ensure_dir(&dir)?;
    let stamp = Local::now().format("%Y-%m-%d_%H-%M-%S");
    let name = format!("{}_{stamp}.dump", source.file_name().unwrap_or_default().to_string_lossy());
    let target = dir.join(name);
    std::fs::copy(&source, &target)?;
    Ok(Some(target))
}

fn write_href_list(root: &mut Element, section: &str, items: &[String]) {
    if items.is_empty() {
        if section == schema::SCRIPT_SECTION {
            if let Some(index) = root.children.iter().position(|item| item.name == section) {
                root.children[index].children.clear();
            }
        } else {
            root.remove_child(section);
        }
        return;
    }
    let node = root.ensure_child(section);
    node.children.clear();
    node.text.clear();
    for href in items {
        let mut item = Element::new("Item");
        item.set_attr("href", href);
        node.children.push(item);
    }
}

fn write_groups(root: &mut Element, section: &str, item_name: &str, map: &IndexMap<String, String>) {
    if map.is_empty() {
        root.remove_child(section);
        return;
    }
    let node = root.ensure_child(section);
    node.children.clear();
    node.text.clear();
    for (name, href) in map {
        let mut item = Element::new("Item");
        item.set_child_text("groupName", name);
        let mut reference = Element::new(item_name);
        reference.set_attr("href", href);
        item.children.push(reference);
        node.children.push(item);
    }
}

pub fn build(root: &mut Element, merged: &Merged) {
    let info = root.ensure_child("userAddonInfo");
    info.set_child_text("useCommonScripts", if merged.use_common { "true" } else { "false" });
    if let Some(version) = &merged.version {
        info.set_child_text("version", version);
    }
    if let Some(author) = &merged.author {
        info.set_child_text("author", author);
    }

    let scripts: Vec<String> = merged.scripts.iter().map(|(path, _)| path.clone()).collect();
    write_href_list(root, schema::SCRIPT_SECTION, &scripts);
    write_href_list(root, schema::STYLE_SECTION, &merged.styles);
    for (section, item_name, map) in &merged.groups {
        write_groups(root, section, item_name, map);
    }
}

pub fn apply(path: &Path, merged: &Merged) -> AppResult<()> {
    let mut root = load_or_new(path)?;
    build(&mut root, merged);
    let text = xml::document(&root);
    fsx::write_atomic(path, text.as_bytes())
}