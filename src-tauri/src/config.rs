pub const APP_NAME: &str = "ForgeAddons";

pub const CATALOG_OWNER: &str = "Alfa-ao";
pub const CATALOG_REPO: &str = "ForgeAddons";
pub const CATALOG_BRANCH: &str = "main";
pub const REGISTERED_FILE: &str = "registered.json";
pub const ADDONS_FILE: &str = "addons.json";

pub const GAME_REGISTRY_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\gcgame_0.359";
pub const GAME_PROCESS: &str = "AOgame.exe";

pub const ADDONS_SUBDIR: &str = r"data\Mods\Addons";
pub const FORGE_STORE_SUBDIR: &str = r"data\Mods\ForgeAddons";
pub const FORGE_ADDONS_FILE: &str = "ForgeAddons.json";
pub const PACKAGES_DIR: &str = "Packages";
pub const PACKAGES_FILE: &str = "packages.json";
pub const BACKUPS_DIR: &str = "Backups";
pub const TRASH_DIR: &str = "!backups";

pub const XDB_FILE: &str = "AddonDesc.(UIAddon).xdb";
pub const XDB_DISABLED_FILE: &str = "_AddonDesc.(UIAddon).xdb";
pub const FORGE_FILE: &str = "forge.json";

pub const SCHEMA_VERSION: &str = "v2"; // версия схемы манифеста forge.json
pub const MANUAL_SYNC_COOLDOWN_SEC: u64 = 600;
pub const PASSIVE_SYNC_SEC: u64 = 300;

pub const OAUTH_CLIENT_ID: &str = "Ov23liUh5gntDSBWq2IC";
pub const OAUTH_SCOPES: &str = "read:user";

pub const RAW_BASE: &str = "https://raw.githubusercontent.com";
pub const API_BASE: &str = "https://api.github.com";

pub fn raw_url(owner: &str, repo: &str, reference: &str, path: &str) -> String {
    format!("{RAW_BASE}/{owner}/{repo}/{reference}/{path}")
}

// Префикс href для общей зависимости, абсолютный от корня data
pub fn package_href_prefix(owner: &str, name: &str, tag: &str) -> String {
    format!("/Mods/ForgeAddons/{PACKAGES_DIR}/{owner}/{name}/{tag}")
}