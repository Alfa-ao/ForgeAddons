use std::path::Path;
use crate::error::{AppError, AppResult};
use crate::fsx;
use crate::jsonx;
use crate::model::forge::ForgeManifest;

pub fn load(path: &Path) -> AppResult<ForgeManifest> {
    if !path.is_file() {
        return Err(AppError::ForgeMissing(path.to_string_lossy().into_owned()));
    }
    let text = std::fs::read_to_string(path)?;
    jsonx::parse(&text).map_err(|error| AppError::Message(format!("{}: {error}", path.display())))
}

pub fn try_load(path: &Path) -> Option<ForgeManifest> {
    load(path).ok()
}

// Отступ 4 пробела, пустые секции не пишутся
pub fn to_text(manifest: &ForgeManifest) -> AppResult<String> {
    let mut clean = manifest.clone();
    clean.prune();
    fsx::json_text(&clean)
}
