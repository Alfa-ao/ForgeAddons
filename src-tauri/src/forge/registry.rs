use std::path::{Path, PathBuf};

use crate::config;
use crate::error::AppResult;
use crate::fsx;
use crate::jsonx;
use crate::model::registry::{ForgeAddonsRegistry, InstalledAddon, InstalledPackage, PackagesRegistry};

pub struct Store {
    pub root: PathBuf
}

impl Store {
    pub fn new(root: PathBuf) -> Self {
        Self { root }
    }

    pub fn addons_file(&self) -> PathBuf {
        self.root.join(config::FORGE_ADDONS_FILE)
    }

    pub fn packages_file(&self) -> PathBuf {
        self.packages_dir().join(config::PACKAGES_FILE)
    }

    pub fn packages_dir(&self) -> PathBuf {
        self.root.join(config::PACKAGES_DIR)
    }

    pub fn package_dir(&self, owner: &str, name: &str, version: &str) -> PathBuf {
        self.packages_dir().join(owner).join(name).join(version)
    }

    pub fn ensure(&self) -> AppResult<()> {
        fsx::ensure_dir(&self.root)?;
        fsx::ensure_dir(&self.packages_dir())
    }

    fn read<T: serde::de::DeserializeOwned + Default>(path: &Path) -> AppResult<T> {
        if !path.is_file() {
            return Ok(T::default());
        }
        let text = std::fs::read_to_string(path)?;
        Ok(jsonx::parse(&text).unwrap_or_default())
    }

    pub fn load_addons(&self) -> AppResult<ForgeAddonsRegistry> {
        Self::read(&self.addons_file())
    }

    pub fn save_addons(&self, value: &ForgeAddonsRegistry) -> AppResult<()> {
        self.ensure()?;
        fsx::write_json(&self.addons_file(), value)
    }

    pub fn load_packages(&self) -> AppResult<PackagesRegistry> {
        let mut registry: PackagesRegistry = Self::read(&self.packages_file())?;
        let mut dirty = false;
        for package in registry.packages.iter_mut() {
            if package.manifest.is_some() {
                continue;
            }
            // Ленивая миграция: старые записи без manifest читают файл из папки (HELP) wtf ???
            let parts: Vec<&str> = package.tag.split('/').collect();
            if parts.len() != 2 {
                continue;
            }
            let dir = self.package_dir(parts[0], &package.name, &package.version);
            let path = dir.join(config::FORGE_FILE);
            if let Some(manifest) = crate::forge::manifest::try_load(&path) {
                package.manifest = Some(crate::model::forge::PackageManifest::from_full(&manifest));
                dirty = true;
            }
        }
        if dirty {
            let _ = self.save_packages(&registry);
        }
        Ok(registry)
    }

    pub fn save_packages(&self, value: &PackagesRegistry) -> AppResult<()> {
        self.ensure()?;
        fsx::write_json(&self.packages_file(), value)
    }

    pub fn upsert_addon(registry: &mut ForgeAddonsRegistry, value: InstalledAddon) {
        match registry
            .addons
            .iter_mut()
            .find(|item| item.id.eq_ignore_ascii_case(&value.id))
        {
            Some(slot) => *slot = value,
            None => registry.addons.push(value)
        }
    }

    pub fn upsert_package(registry: &mut PackagesRegistry, value: InstalledPackage) {
        let key = InstalledPackage::key(&value.tag, &value.version);
        match registry
            .packages
            .iter_mut()
            .find(|item| InstalledPackage::key(&item.tag, &item.version) == key)
        {
            Some(slot) => *slot = value,
            None => registry.packages.push(value)
        }
    }

    pub fn sync_refs(addons: &ForgeAddonsRegistry, packages: &mut PackagesRegistry) {
        for package in packages.packages.iter_mut() {
            let key = InstalledPackage::key(&package.tag, &package.version);
            let users: Vec<String> = addons
                .addons
                .iter()
                .filter(|addon| {
                    let pinned = addon
                        .resolved
                        .iter()
                        .find(|(tag, _)| tag.eq_ignore_ascii_case(&package.tag));
                    match pinned {
                        Some((_, version)) => InstalledPackage::key(&package.tag, version) == key,
                        // Запись без снимка: требование диапазоном сравнивается по версии
                        None => addon.require.iter().any(|(tag, spec)| {
                            tag.eq_ignore_ascii_case(&package.tag)
                                && crate::install::version::matches(&package.version, spec)
                        })
                    }
                })
                .map(|addon| addon.id.clone())
                .collect();
            package.used_by = users;
        }
    }

    pub fn orphans(packages: &PackagesRegistry) -> Vec<String> {
        packages
            .packages
            .iter()
            .filter(|item| item.used_by.is_empty())
            .map(|item| InstalledPackage::key(&item.tag, &item.version))
            .collect()
    }
}