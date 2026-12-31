use std::path::Path;
use serde::{Deserialize, Serialize};
use crate::config;
use crate::error::AppResult;
use crate::fsx;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub auto_check: bool,
    pub anim: bool,
    pub accent: String,
    pub game_path: Option<String>,
    pub sync_cooldown_sec: u64,
    pub passive_sync_sec: u64,
    pub intro_music: bool,
    pub music_on: bool,
    pub music_volume: u64,
    pub toast_in_ms: u64,
    pub toast_hold_ms: u64,
    pub toast_out_ms: u64
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            auto_check: true,
            anim: true,
            accent: "liga".into(),
            game_path: None,
            sync_cooldown_sec: config::MANUAL_SYNC_COOLDOWN_SEC,
            passive_sync_sec: config::PASSIVE_SYNC_SEC,
            intro_music: true,
            music_on: true,
            music_volume: 5,
            toast_in_ms: 260,
            toast_hold_ms: 5200,
            toast_out_ms: 320
        }
    }
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingsPatch {
    pub auto_check: Option<bool>,
    pub anim: Option<bool>,
    pub accent: Option<String>,
    pub game_path: Option<String>,
    pub sync_cooldown_sec: Option<u64>,
    pub passive_sync_sec: Option<u64>,
    pub intro_music: Option<bool>,
    pub music_on: Option<bool>,
    pub music_volume: Option<u64>,
    pub toast_in_ms: Option<u64>,
    pub toast_hold_ms: Option<u64>,
    pub toast_out_ms: Option<u64>
}

impl Settings {
    pub fn load(path: &Path) -> AppResult<Self> {
        if !path.exists() {
            let fresh = Settings::default();
            fresh.save(path)?;
            return Ok(fresh);
        }
        let text = std::fs::read_to_string(path)?;
        let mut value: Settings = serde_json::from_str(&text).unwrap_or_default();
        let mut dirty = false;
        if value.passive_sync_sec == 60 {
            value.passive_sync_sec = config::PASSIVE_SYNC_SEC;
            dirty = true;
        }
        if value.toast_hold_ms == 0 {
            value.toast_hold_ms = 5200;
            dirty = true;
        }
        if dirty {
            let _ = value.save(path);
        }
        Ok(value)
    }

    pub fn save(&self, path: &Path) -> AppResult<()> {
        fsx::write_json(path, self)
    }

    pub fn apply(&mut self, patch: SettingsPatch) {
        if let Some(value) = patch.auto_check {
            self.auto_check = value;
        }
        if let Some(value) = patch.anim {
            self.anim = value;
        }
        if let Some(value) = patch.accent {
            self.accent = value;
        }
        if let Some(value) = patch.game_path {
            self.game_path = if value.trim().is_empty() { None } else { Some(value) };
        }
        if let Some(value) = patch.sync_cooldown_sec {
            self.sync_cooldown_sec = value;
        }
        if let Some(value) = patch.passive_sync_sec {
            self.passive_sync_sec = value;
        }
        if let Some(value) = patch.intro_music {
            self.intro_music = value;
        }
        if let Some(value) = patch.music_on {
            self.music_on = value;
        }
        if let Some(value) = patch.music_volume {
            self.music_volume = value.min(100);
        }
        if let Some(value) = patch.toast_in_ms {
            self.toast_in_ms = value.clamp(0, 1200);
        }
        if let Some(value) = patch.toast_hold_ms {
            self.toast_hold_ms = value.clamp(1000, 20000);
        }
        if let Some(value) = patch.toast_out_ms {
            self.toast_out_ms = value.clamp(0, 1200);
        }
    }
}