use std::path::{Path, PathBuf};
use crate::error::AppResult;
use crate::fsx;

enum Entry {
    Created(PathBuf),
    Replaced { target: PathBuf, backup: PathBuf },
    Removed { target: PathBuf, backup: PathBuf }
}

pub struct Transaction {
    root: PathBuf,
    backup: PathBuf,
    entries: Vec<Entry>,
    dirs: Vec<PathBuf>,
    counter: u32
}

impl Transaction {
    pub fn new(cache: &Path, task_id: &str) -> AppResult<Self> {
        let root = cache.join("tasks").join(task_id);
        let backup = root.join("rollback");
        fsx::ensure_dir(&backup)?;
        fsx::ensure_dir(&root.join("staging"))?;
        Ok(Self { root, backup, entries: Vec::new(), dirs: Vec::new(), counter: 0 })
    }

    pub fn staging(&self) -> PathBuf {
        self.root.join("staging")
    }

    fn slot(&mut self) -> PathBuf {
        self.counter += 1;
        self.backup.join(format!("{:05}.bak", self.counter))
    }

    fn track_dir(&mut self, path: &Path) -> AppResult<()> {
        if path.is_dir() {
            return Ok(());
        }
        fsx::ensure_dir(path)?;
        self.dirs.push(path.to_path_buf());
        Ok(())
    }

    fn ensure_parent(&mut self, target: &Path) -> AppResult<()> {
        let mut missing: Vec<PathBuf> = Vec::new();
        let mut cursor = target.parent();
        while let Some(dir) = cursor {
            if dir.is_dir() {
                break;
            }
            missing.push(dir.to_path_buf());
            cursor = dir.parent();
        }
        for dir in missing.iter().rev() {
            self.track_dir(dir)?;
        }
        Ok(())
    }

    // Бэкап в кеше и цель в папке игры могут быть на разных дисках
    pub fn put(&mut self, staged: &Path, target: &Path) -> AppResult<()> {
        self.ensure_parent(target)?;
        if target.exists() {
            let slot = self.slot();
            fsx::move_file(target, &slot)?;
            self.entries.push(Entry::Replaced { target: target.to_path_buf(), backup: slot });
        } else {
            self.entries.push(Entry::Created(target.to_path_buf()));
        }
        std::fs::copy(staged, target)?;
        Ok(())
    }

    pub fn remove(&mut self, target: &Path) -> AppResult<()> {
        if !target.exists() {
            return Ok(());
        }
        let slot = self.slot();
        fsx::move_file(target, &slot)?;
        self.entries.push(Entry::Removed { target: target.to_path_buf(), backup: slot });
        Ok(())
    }

    pub fn rollback(&mut self) -> AppResult<()> {
        for entry in self.entries.iter().rev() {
            match entry {
                Entry::Created(target) => {
                    let _ = std::fs::remove_file(target);
                }
                Entry::Replaced { target, backup } | Entry::Removed { target, backup } => {
                    if target.exists() {
                        let _ = std::fs::remove_file(target);
                    }
                    if let Some(parent) = target.parent() {
                        let _ = fsx::ensure_dir(parent);
                    }
                    let _ = fsx::move_file(backup, target);
                }
            }
        }
        for dir in self.dirs.iter().rev() {
            let _ = std::fs::remove_dir(dir);
        }
        self.entries.clear();
        Ok(())
    }

    pub fn commit(self) -> AppResult<()> {
        if self.root.exists() {
            std::fs::remove_dir_all(&self.root)?;
        }
        Ok(())
    }

    pub fn abandon(self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}