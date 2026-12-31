use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::error::AppResult;
use crate::fsx;

use super::ratelimit::now_unix;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CacheMeta {
    pub url: String,
    #[serde(default)]
    pub final_url: Option<String>,
    pub etag: Option<String>,
    pub last_modified: Option<String>,
    pub content_type: Option<String>,
    pub status: u16,
    pub stored_at: u64,
    #[serde(default)]
    pub body: Option<String>
}

#[derive(Debug, Clone)]
pub struct CachedBody {
    pub meta: CacheMeta,
    pub bytes: Vec<u8>
}

#[derive(Debug, Clone, Copy, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CacheStats {
    pub entries: u32,
    pub bytes: u64
}

pub struct HttpCache {
    dir: PathBuf
}

impl HttpCache {
    pub fn new(root: PathBuf) -> Self {
        Self { dir: root.join("http") }
    }

    fn key(url: &str) -> String {
        let mut hasher = Sha256::new();
        hasher.update(url.as_bytes());
        hex::encode(hasher.finalize())
    }

    fn meta_path(&self, url: &str) -> PathBuf {
        self.dir.join(format!("{}.json", Self::key(url)))
    }

    fn body_ext(url: &str, content_type: Option<&str>) -> &'static str {
        const IMAGE_EXT: [&str; 8] = ["png", "jpg", "jpeg", "gif", "webp", "bmp", "avif", "ico"];
        let tail = url.rsplit('/').next().unwrap_or_default();
        let ext = tail.rsplit('.').next().unwrap_or_default().to_ascii_lowercase();
        if let Some(found) = IMAGE_EXT.iter().copied().find(|known| *known == ext) {
            return found;
        }
        let mime = content_type.unwrap_or_default();
        let clean = mime.split(';').next().unwrap_or_default().trim().to_ascii_lowercase();
        match clean.as_str() {
            "image/png" => "png",
            "image/jpeg" | "image/jpg" => "jpg",
            "image/gif" => "gif",
            "image/webp" => "webp",
            "image/bmp" => "bmp",
            "image/avif" => "avif",
            "image/x-icon" | "image/vnd.microsoft.icon" => "ico",
            _ => "bin"
        }
    }
    // Старые записи без поля body лежат под именем {sha}.bin
    fn body_file(&self, url: &str, meta: &CacheMeta) -> PathBuf {
        match &meta.body {
            Some(name) => self.dir.join(name),
            None => self.dir.join(format!("{}.bin", Self::key(url)))
        }
    }
    pub fn stored_path(&self, url: &str) -> Option<PathBuf> {
        let text = std::fs::read_to_string(self.meta_path(url)).ok()?;
        let meta: CacheMeta = serde_json::from_str(&text).ok()?;
        let path = self.body_file(url, &meta);
        if path.is_file() { Some(path) } else { None }
    }

    pub fn read(&self, url: &str) -> Option<CachedBody> {
        let text = std::fs::read_to_string(self.meta_path(url)).ok()?;
        let meta: CacheMeta = serde_json::from_str(&text).ok()?;
        let bytes = std::fs::read(self.body_file(url, &meta)).ok()?;
        Some(CachedBody { meta, bytes })
    }

    pub fn write(&self, url: &str, meta: &CacheMeta, bytes: &[u8]) -> AppResult<()> {
        fsx::ensure_dir(&self.dir)?;
        let name = format!("{}.{}", Self::key(url), Self::body_ext(url, meta.content_type.as_deref()));
        fsx::write_atomic(&self.dir.join(&name), bytes)?;
        let mut stored = meta.clone();
        stored.body = Some(name);
        fsx::write_json(&self.meta_path(url), &stored)
    }

    pub fn touch(&self, url: &str, meta: &CacheMeta) -> AppResult<()> {
        let mut fresh = meta.clone();
        fresh.stored_at = now_unix();
        fsx::write_json(&self.meta_path(url), &fresh)
    }

    pub fn stats(&self) -> CacheStats {
        let mut result = CacheStats::default();
        let items = match std::fs::read_dir(&self.dir) {
            Ok(items) => items,
            Err(_) => return result
        };
        for item in items.flatten() {
            let path = item.path();
            if path.extension().and_then(|ext| ext.to_str()) == Some("json") {
                result.entries += 1;
                continue;
            }
            if let Ok(meta) = item.metadata() {
                if meta.is_file() {
                    result.bytes += meta.len();
                }
            }
        }
        result
    }

    pub fn clear(&self) -> AppResult<()> {
        if self.dir.exists() {
            std::fs::remove_dir_all(&self.dir)?;
        }
        fsx::ensure_dir(&self.dir)
    }
}
