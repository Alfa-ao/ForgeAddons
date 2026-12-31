use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;
use futures_util::StreamExt;
use sha2::{Digest, Sha256};
use crate::error::{AppError, AppResult};
use crate::fsx;
use crate::github::client::{Freshness, GithubClient};
use crate::jsonx;
use crate::logging;
use crate::model::forge::{ForgeManifest, ForgePackage};

pub const MANIFEST: &str = "forge.json";
const EMIT_STEP: u64 = 131_072;

pub struct RemoteManifest {
    pub tag: String,
    pub manifest: ForgeManifest,
    pub sha256: String
}

// Тег из адреса после редиректа
fn tag_from_url(url: &str) -> Option<String> {
    // Ищем сегмент сразу после "/download/"
    let marker = "/download/";
    let index = url.find(marker)? + marker.len();
    let value = url[index..].split('/').next()?;
    
    
    Some(value.to_string())
}

pub async fn fetch(
    client: &GithubClient,
    owner: &str,
    repo: &str,
    reference: Option<&str>,
    freshness: Freshness
) -> AppResult<RemoteManifest> {
    let fetched = match client.asset(owner, repo, reference, MANIFEST, freshness).await {
        Ok(value) => value,
        Err(AppError::NotFound(url)) => {
            logging::debug("assets", &format!("{owner}/{repo}: forge.json не найден в ассетах релиза ({url})"));
            return Err(AppError::NotFound(url));
        }
        Err(e) => return Err(e)
    };

    let tag = match reference {
        Some(value) => value.trim().to_string(),
        None => tag_from_url(&fetched.url)
            .ok_or_else(|| AppError::Message(format!("{owner}/{repo}: тег релиза не определён")))?
    };

    let manifest: ForgeManifest = jsonx::parse_tidy(&fetched.text()).map_err(|error| {
        AppError::Message(format!("{owner}/{repo}@{tag}, forge.json: {error}"))
    })?;
    logging::debug("assets", &format!(
        "{owner}/{repo}@{tag}: forge={}, package={}",
        manifest.forge.is_some(),
        manifest.forge.as_ref().and_then(|s| s.package.as_ref()).map(|p| p.name.as_str()).unwrap_or("NONE")
    ));
    if !manifest.is_compatible() {
        return Err(AppError::Message(format!("{owner}/{repo}@{tag}: версия forge.json не v2")));
    }

    let sha256 = hex::encode(Sha256::digest(&fetched.bytes));
    Ok(RemoteManifest { tag, manifest, sha256 })
}

pub async fn latest(client: &GithubClient, owner: &str, repo: &str) -> AppResult<RemoteManifest> {
    // Получаем актуальный тег через API, так как редирект /latest/download/ 
    // может возвращать 200 OK без изменения URL в некоторых случаях CDN GitHub,
    // что ломает парсинг тега из строки адреса.
    let release: crate::github::types::Release = client
        .api_json(&format!("/repos/{owner}/{repo}/releases/latest"), Freshness::Ttl(60))
        .await
        .map_err(|e| AppError::Message(format!("{owner}/{repo}: не удалось получить последний релиз: {e}")))?;
    
    let tag = release.tag_name.trim().to_string();
    if tag.is_empty() {
        return Err(AppError::Message(format!("{owner}/{repo}: тег релиза пуст")));
    }

    // Теперь запрашиваем манифест по конкретной версии, редирект больше не нужен
    fetch(client, owner, repo, Some(&tag), Freshness::Ttl(60)).await
}

// Точный тег, при отказе вариант с префиксом v или без него
pub async fn exact(client: &GithubClient, owner: &str, repo: &str, spec: &str) -> AppResult<RemoteManifest> {
    let clean = spec.trim();
    match fetch(client, owner, repo, Some(clean), Freshness::Ttl(600)).await {
        Ok(value) => Ok(value),
        Err(AppError::NotFound(_)) => {
            let alt = if clean.starts_with(['v', 'V']) {
                clean[1..].to_string()
            } else {
                format!("v{clean}")
            };
            fetch(client, owner, repo, Some(&alt), Freshness::Ttl(600)).await
        }
        Err(error) => Err(error)
    }
}

pub fn package_path(cache: &Path, digest: &str) -> PathBuf {
    cache.join("packages").join(format!("{digest}.zip"))
}

// Загрузка архива релиза, кеш по хешу содержимого
pub async fn package(
    client: &GithubClient,
    cache: &Path,
    owner: &str,
    repo: &str,
    tag: &str,
    pack: &ForgePackage,
    cancel: &AtomicBool,
    progress: &(dyn Fn(u64, u64) + Send + Sync)
) -> AppResult<PathBuf> {
    if !pack.valid() {
        return Err(AppError::Message(format!("{owner}/{repo}@{tag}: пакет в манифесте не указан")));
    }
    let expected = pack.digest();
    if let Some(digest) = &expected {
        let ready = package_path(cache, digest);
        if ready.is_file() {
            let size = std::fs::metadata(&ready).map(|meta| meta.len()).unwrap_or(0);
            progress(size, size);
            logging::info("package", &format!("{owner}/{repo}@{tag}: архив из кеша"));
            return Ok(ready);
        }
    }

    let url = GithubClient::asset_url(owner, repo, Some(tag), pack.name.trim());
    logging::info("package", &format!("{owner}/{repo}@{tag}: {}", pack.name));
    let response = client
        .http()
        .get(&url)
        .send()
        .await
        .map_err(|error| AppError::Network(error.to_string()))?;
    let status = response.status();
    if status == reqwest::StatusCode::NOT_FOUND {
        return Err(AppError::NotFound(url));
    }
    if !status.is_success() {
        return Err(AppError::Github(format!("{url} {status}")));
    }

    let total = response.content_length().unwrap_or(pack.size);
    let dir = cache.join("packages");
    fsx::ensure_dir(&dir)?;
    let part = dir.join(format!("{}.part", tag.replace(['/', '\\'], "_")));
    let mut file = std::fs::File::create(&part)?;
    let mut hasher = Sha256::new();
    let mut stream = response.bytes_stream();
    let mut done = 0u64;
    let mut reported = 0u64;
    let started = Instant::now();
    progress(0, total);

    while let Some(chunk) = stream.next().await {
        if cancel.load(Ordering::SeqCst) {
            drop(file);
            let _ = std::fs::remove_file(&part);
            return Err(AppError::Cancelled);
        }
        let bytes = chunk.map_err(|error| AppError::Network(error.to_string()))?;
        file.write_all(&bytes)?;
        hasher.update(&bytes);
        done += bytes.len() as u64;
        if done - reported >= EMIT_STEP {
            reported = done;
            let _ = started;
            progress(done, total);
        }
    }
    file.flush()?;
    drop(file);
    progress(done, total);

    let digest = hex::encode(hasher.finalize());
    if let Some(value) = &expected {
        if !value.eq_ignore_ascii_case(&digest) {
            let _ = std::fs::remove_file(&part);
            logging::error("package", &format!("{owner}/{repo}@{tag}: хеш архива не совпал"));
            return Err(AppError::Message(format!(
                "{}: хеш архива не совпал с манифестом, автор пересобрал пакет без обновления forge.json",
                pack.name
            )));
        }
    } else {
        logging::warn("package", &format!("{owner}/{repo}@{tag}: манифест без sha256, проверка пропущена"));
    }

    let target = package_path(cache, &digest);
    if target.exists() {
        let _ = std::fs::remove_file(&target);
    }
    std::fs::rename(&part, &target)?;
    Ok(target)
}