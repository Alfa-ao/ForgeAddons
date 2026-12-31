use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tauri::{AppHandle, Emitter};

use crate::config;
use crate::error::{AppError, AppResult};
use crate::github::client::{Freshness, GithubClient};
use crate::{fsx, logging};

const UA: &str = concat!("ForgeAddons/", env!("CARGO_PKG_VERSION"));
const EMIT_STEP: u64 = 262_144;

static CANCEL: AtomicBool = AtomicBool::new(false);

#[derive(Debug, Clone, Deserialize)]
struct ReleaseAsset {
    name: String,
    browser_download_url: String,
    #[serde(default)]
    size: u64,
    #[serde(default)]
    digest: Option<String>
}

#[derive(Debug, Clone, Deserialize)]
struct Release {
    tag_name: String,
    name: Option<String>,
    body: Option<String>,
    published_at: Option<String>,
    html_url: String,
    #[serde(default)]
    assets: Vec<ReleaseAsset>
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateInfo {
    pub current: String,
    pub latest: String,
    pub available: bool,
    pub title: Option<String>,
    pub notes: Option<String>,
    pub published_at: Option<String>,
    pub page_url: String,
    pub asset_url: Option<String>,
    pub asset_name: Option<String>,
    pub asset_size: u64,
    pub sha256: Option<String>
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateProgress {
    pub state: String,
    pub percent: f32,
    pub bytes: u64,
    pub total: u64,
    pub speed_bps: u64,
    pub message: Option<String>,
    pub path: Option<String>
}

pub fn cancel() {
    CANCEL.store(true, Ordering::SeqCst);
}

fn numbers(value: &str) -> Vec<u64> {
    value
        .trim()
        .trim_start_matches(['v', 'V'])
        .split(|ch: char| !ch.is_ascii_digit())
        .filter(|part| !part.is_empty())
        .map(|part| part.parse::<u64>().unwrap_or(0))
        .collect()
}

fn newer(current: &str, latest: &str) -> bool {
    let left = numbers(current);
    let right = numbers(latest);
    for index in 0..left.len().max(right.len()) {
        let a = right.get(index).copied().unwrap_or(0);
        let b = left.get(index).copied().unwrap_or(0);
        if a != b {
            return a > b;
        }
    }
    false
}

fn pick_asset(assets: &[ReleaseAsset]) -> Option<&ReleaseAsset> {
    assets
        .iter()
        .find(|item| item.name.to_lowercase().ends_with("-setup.exe"))
        .or_else(|| assets.iter().find(|item| item.name.to_lowercase().ends_with(".exe")))
        .or_else(|| assets.iter().find(|item| item.name.to_lowercase().ends_with(".msi")))
}

fn digest_of(asset: Option<&ReleaseAsset>) -> Option<String> {
    let raw = asset?.digest.as_ref()?;
    let clean = raw.split(':').next_back()?.trim().to_string();
    if clean.len() == 64 {
        Some(clean)
    } else {
        None
    }
}

pub async fn check(client: &GithubClient) -> AppResult<UpdateInfo> {
    let current = env!("CARGO_PKG_VERSION").to_string();
    let release: Release = client
        .api_json(
            &format!("/repos/{}/{}/releases/latest", config::CATALOG_OWNER, config::CATALOG_REPO),
            Freshness::Ttl(300)
        )
        .await?;
    let asset = pick_asset(&release.assets);
    let latest = release.tag_name.trim().to_string();
    Ok(UpdateInfo {
        available: newer(&current, &latest),
        current,
        latest,
        title: release.name,
        notes: release.body,
        published_at: release.published_at,
        page_url: release.html_url,
        asset_url: asset.map(|item| item.browser_download_url.clone()),
        asset_name: asset.map(|item| item.name.clone()),
        asset_size: asset.map(|item| item.size).unwrap_or(0),
        sha256: digest_of(asset)
    })
}

fn emit(app: &AppHandle, value: UpdateProgress) {
    let _ = app.emit("app:update:progress", value);
}

fn target_dir(cache: &Path) -> PathBuf {
    cache.join("updates")
}

pub async fn download(app: &AppHandle, client: &GithubClient, cache: &Path, info: &UpdateInfo) -> AppResult<PathBuf> {
    let url = info.asset_url.clone().ok_or_else(|| AppError::Message("Установщик в релизе не найден".into()))?;
    let name = info.asset_name.clone().unwrap_or_else(|| "ForgeAddons-setup.exe".into());
    let dir = target_dir(cache);
    fsx::ensure_dir(&dir)?;
    let part = dir.join(format!("{name}.part"));
    let target = dir.join(&name);

    CANCEL.store(false, Ordering::SeqCst);
    logging::info("update", &format!("Загрузка установщика {name}"));
    emit(app, UpdateProgress {
        state: "running".into(),
        percent: 0.0,
        bytes: 0,
        total: info.asset_size,
        speed_bps: 0,
        message: Some(name.clone()),
        path: None
    });

    let response = client
        .http()
        .get(&url)
        .header(reqwest::header::USER_AGENT, UA)
        .send()
        .await
        .map_err(|error| AppError::Network(error.to_string()))?;

    if !response.status().is_success() {
        return Err(AppError::Github(format!("Загрузка установщика: {}", response.status())));
    }
    let total = response.content_length().unwrap_or(info.asset_size);
    let mut stream = response.bytes_stream();
    let mut file = std::fs::File::create(&part)?;
    let mut hasher = Sha256::new();
    let mut done = 0u64;
    let mut reported = 0u64;
    let started = Instant::now();

    while let Some(chunk) = stream.next().await {
        if CANCEL.load(Ordering::SeqCst) {
            drop(file);
            let _ = std::fs::remove_file(&part);
            emit(app, UpdateProgress {
                state: "cancelled".into(),
                percent: 0.0,
                bytes: done,
                total,
                speed_bps: 0,
                message: Some("Загрузка отменена".into()),
                path: None
            });
            return Err(AppError::Cancelled);
        }
        let bytes = chunk.map_err(|error| AppError::Network(error.to_string()))?;
        file.write_all(&bytes)?;
        hasher.update(&bytes);
        done += bytes.len() as u64;

        if done - reported >= EMIT_STEP {
            reported = done;
            let elapsed = started.elapsed().as_secs_f64().max(0.001);
            emit(app, UpdateProgress {
                state: "running".into(),
                percent: if total > 0 { (done as f32 / total as f32) * 100.0 } else { 0.0 },
                bytes: done,
                total,
                speed_bps: (done as f64 / elapsed) as u64,
                message: Some(name.clone()),
                path: None
            });
        }
    }
    file.flush()?;
    drop(file);

    let digest = hex::encode(hasher.finalize());
    if let Some(expected) = &info.sha256 {
        if !expected.eq_ignore_ascii_case(&digest) {
            let _ = std::fs::remove_file(&part);
            logging::error("update", "Контрольная сумма установщика не совпала");
            return Err(AppError::Message("Контрольная сумма установщика не совпала".into()));
        }
    } else {
        logging::warn("update", "Релиз без digest, проверка суммы пропущена");
    }

    if target.exists() {
        let _ = std::fs::remove_file(&target);
    }
    std::fs::rename(&part, &target)?;
    logging::info("update", &format!("Установщик сохранён: {}", target.display()));

    emit(app, UpdateProgress {
        state: "done".into(),
        percent: 100.0,
        bytes: done,
        total,
        speed_bps: 0,
        message: Some("Установщик загружен".into()),
        path: Some(target.to_string_lossy().into_owned())
    });
    Ok(target)
}

pub fn install(app: &AppHandle, path: &Path) -> AppResult<()> {
    if !path.is_file() {
        return Err(AppError::NotFound(path.to_string_lossy().into_owned()));
    }
    logging::info("update", &format!("Запуск установщика {}", path.display()));
    std::process::Command::new(path)
        .spawn()
        .map_err(|error| AppError::Message(format!("Запуск установщика: {error}")))?;
    app.exit(0);
    Ok(())
}