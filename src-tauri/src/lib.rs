mod catalog;
mod commands;
mod config;
mod error;
mod forge;
mod fsx;
mod game;
mod github;
mod install;
mod jsonx;
mod logging;
mod model;
mod settings;
mod state;
mod updater;
mod xdb;

use std::sync::Arc;

use tauri::Manager;

fn user_dirs(identifier: &str) -> Option<state::AppDirs> {
    let local = dirs::data_local_dir()?.join(identifier);
    Some(state::AppDirs::new(
        local.join("config"),
        local.join("cache"),
        local.join("logs")
    ))
}

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            logging::info("app", "Повторный запуск, фокус основного окна");
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.show();
                let _ = window.unminimize();
                let _ = window.set_focus();
            }
        }))
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let identifier = app.config().identifier.clone();
            let dirs = match user_dirs(&identifier) {
                Some(value) => value,
                None => {
                    return Err(Box::new(std::io::Error::new(
                        std::io::ErrorKind::PermissionDenied,
                        format!("Каталоги приложения недоступны для {identifier}")
                    )));
                }
            };
            if let Err(error) = dirs.ensure() {
                eprintln!("Не удалось создать каталоги приложения: {error}");
                return Err(Box::new(error));
            }
            if let Err(error) = logging::init(dirs.logs.clone()) {
                eprintln!("Журнал недоступен, работа без логов: {error}");
            }
            logging::install_panic_hook();
            logging::info("app", &format!("ForgeAddons {} запущен", env!("CARGO_PKG_VERSION")));
            logging::info("app", &format!("Конфиг: {}", dirs.config.display()));
            logging::info("app", &format!("Кеш: {}", dirs.cache.display()));
            logging::info("app", &format!("Логи: {}", dirs.logs.display()));

            let loaded = match settings::Settings::load(&dirs.settings_file()) {
                Ok(value) => value,
                Err(error) => {
                    logging::warn("settings", &format!("Настройки не загружены, применены значения по умолчанию: {error}"));
                    settings::Settings::default()
                }
            };

            let client = Arc::new(github::client::GithubClient::new(dirs.cache.clone())?);
            let auth = Arc::new(github::auth::AuthManager::new());
            let token = tauri::async_runtime::block_on(auth.token());
            let has_token = token.is_some();
            tauri::async_runtime::block_on(client.set_token(token));
            logging::info("auth", if has_token { "Токен GitHub загружен" } else { "Токен GitHub отсутствует" });

            let service = Arc::new(catalog::CatalogService::new(
                client.clone(),
                dirs.cache.clone()
            ));
            let installer = Arc::new(install::InstallService::new(client.clone(), dirs.cache.clone()));

            app.manage(state::AppState::new(dirs, loaded, client, auth, service.clone(), installer));
            
            
            catalog::spawn_background(app.handle().clone(), service);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::app::app_info,
            commands::app::get_settings,
            commands::app::save_settings,
            commands::app::set_game_path,
            commands::app::open_addons_folder,
            commands::app::open_url,
            commands::auth::auth_state,
            commands::auth::auth_login_pat,
            commands::auth::auth_start_device,
            commands::auth::auth_cancel_device,
            commands::auth::auth_logout,
            commands::github::github_status,
            commands::github::github_clear_cache,
            commands::catalog::catalog_snapshot,
            commands::catalog::sync_status,
            commands::catalog::sync_now,
            commands::catalog::sync_cancel,
            commands::catalog::addon_history,
            commands::game::game_status,
            commands::game::game_detect,
            commands::game::game_auto_detect,
            commands::game::installed_view,
            commands::game::addon_toggle,
            commands::game::addon_rebuild_xdb,
            commands::game::open_addon_folder,
            commands::install::addon_install,
            commands::install::addon_update,
            commands::install::deps_fix,
            commands::install::addon_remove,
            commands::install::addon_restore,
            commands::install::packages_gc,
            commands::install::task_cancel,
            commands::install::task_busy,
            commands::system::log_write,
            commands::system::logs_tail,
            commands::system::logs_clear,
            commands::system::logs_open,
            commands::system::app_update_check,
            commands::system::app_update_download,
            commands::system::app_update_install,
            commands::system::app_update_cancel
        ])
        .run(tauri::generate_context!())
        .expect("Ошибка запуска ForgeAddons");
}