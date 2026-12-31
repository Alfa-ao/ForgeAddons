use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use crate::catalog::CatalogService;
use crate::config;
use crate::error::{AppError, AppResult};
use crate::fsx;
use crate::game::detect::{self, GamePaths};
use crate::github::auth::AuthManager;
use crate::github::client::GithubClient;
use crate::install::InstallService;
use crate::model::app::{AppInfo, CatalogSource, PathsInfo};
use crate::settings::Settings;

pub struct AppDirs {
    pub config: PathBuf,
    pub cache: PathBuf,
    pub logs: PathBuf
}

impl AppDirs {
    pub fn new(config: PathBuf, cache: PathBuf, logs: PathBuf) -> Self {
        Self { config, cache, logs }
    }

    pub fn ensure(&self) -> AppResult<()> {
        for dir in [&self.config, &self.cache, &self.logs] {
            fsx::ensure_dir(dir)?;
        }
        Ok(())
    }

    pub fn settings_file(&self) -> PathBuf {
        self.config.join("settings.json")
    }
}

pub struct AppState {
    pub dirs: AppDirs,
    pub settings: Mutex<Settings>,
    pub github: Arc<GithubClient>,
    pub auth: Arc<AuthManager>,
    pub catalog: Arc<CatalogService>,
    pub install: Arc<InstallService>
}

impl AppState {
    pub fn new(
        dirs: AppDirs,
        settings: Settings,
        github: Arc<GithubClient>,
        auth: Arc<AuthManager>,
        catalog: Arc<CatalogService>,
        install: Arc<InstallService>
    ) -> Self {
        Self {
            dirs,
            settings: Mutex::new(settings),
            github,
            auth,
            catalog,
            install
        }
    }

    pub fn game_path(&self) -> Option<PathBuf> {
        let guard = self.settings.lock().ok()?;
        guard.game_path.as_ref().map(PathBuf::from)
    }

    pub fn addons_path(&self) -> Option<PathBuf> {
        self.game_path().map(|root| root.join(config::ADDONS_SUBDIR))
    }

    pub fn require_paths(&self) -> AppResult<GamePaths> {
        let configured = self
            .settings
            .lock()
            .map_err(|_| AppError::Message("Настройки заняты".into()))?
            .game_path
            .clone()
            .unwrap_or_default();
        let (paths, _) = detect::resolve(Some(&configured))?;
        Ok(paths)
    }

    pub fn info(&self) -> AppInfo {
        let settings = self.settings.lock().expect("Состояние настроек недоступно");
        let game_path_buf = settings.game_path.as_ref().map(PathBuf::from);
        let game_path_str = settings.game_path.clone();
        let sync_cooldown = settings.sync_cooldown_sec;
        let passive_sync = settings.passive_sync_sec;
        drop(settings);
        
        let text = |path: Option<PathBuf>| path.map(|item| item.to_string_lossy().into_owned());
        
        AppInfo {
            name: config::APP_NAME.into(),
            version: env!("CARGO_PKG_VERSION").into(),
            catalog: CatalogSource {
                owner: config::CATALOG_OWNER.into(),
                repo: config::CATALOG_REPO.into(),
                branch: config::CATALOG_BRANCH.into(),
                registered_file: config::REGISTERED_FILE.into()
            },
            manual_cooldown_sec: sync_cooldown,
            passive_sync_sec: passive_sync,
            oauth_configured: !config::OAUTH_CLIENT_ID.is_empty(),
            paths: PathsInfo {
                config: self.dirs.config.to_string_lossy().into_owned(),
                cache: self.dirs.cache.to_string_lossy().into_owned(),
                logs: self.dirs.logs.to_string_lossy().into_owned(),
                addons: text(game_path_buf.as_ref().map(|root| root.join(config::ADDONS_SUBDIR))),
                forge_store: text(game_path_buf.as_ref().map(|root| root.join(config::FORGE_STORE_SUBDIR))),
                packages: text(game_path_buf.as_ref().map(|root| root.join(config::FORGE_STORE_SUBDIR).join(config::PACKAGES_DIR)))
            },
            game_path: game_path_str,
            trash_dir: config::TRASH_DIR.into()
        }
    }
}