import { invoke } from '@tauri-apps/api/core';
import type {
    AppInfo,
    AuthDeviceCode,
    AuthState,
    CacheStats,
    CatalogSnapshot,
    GameStatus,
    GithubStatus,
    HistoryEntry,
    InstalledView,
    Settings,
    SyncStatus,
    TaskSummary
} from './types';

export const getAppInfo = (): Promise<AppInfo> => invoke<AppInfo>('app_info');

export const getSettings = (): Promise<Settings> => invoke<Settings>('get_settings');

export const saveSettings = (patch: Partial<Settings>): Promise<Settings> =>
    invoke<Settings>('save_settings', { patch });

export const setGamePath = (path: string): Promise<AppInfo> =>
    invoke<AppInfo>('set_game_path', { path });

export const openAddonsFolder = (): Promise<void> => invoke<void>('open_addons_folder');

export const openUrl = (url: string): Promise<void> => invoke<void>('open_url', { url });

export const authState = (): Promise<AuthState> => invoke<AuthState>('auth_state');

export const authLoginPat = (token: string): Promise<AuthState> =>
    invoke<AuthState>('auth_login_pat', { token });

export const authStartDevice = (): Promise<AuthDeviceCode> => invoke<AuthDeviceCode>('auth_start_device');

export const authCancelDevice = (): Promise<void> => invoke<void>('auth_cancel_device');

export const authLogout = (): Promise<AuthState> => invoke<AuthState>('auth_logout');

export const githubStatus = (): Promise<GithubStatus> => invoke<GithubStatus>('github_status');

export const githubClearCache = (): Promise<CacheStats> => invoke<CacheStats>('github_clear_cache');

export const catalogSnapshot = (): Promise<CatalogSnapshot> => invoke<CatalogSnapshot>('catalog_snapshot');

export const syncStatus = (): Promise<SyncStatus> => invoke<SyncStatus>('sync_status');

export const syncNow = (): Promise<CatalogSnapshot> => invoke<CatalogSnapshot>('sync_now');

export const syncCancel = (): Promise<void> => invoke<void>('sync_cancel');

export const addonHistory = (id: string): Promise<HistoryEntry[]> =>
    invoke<HistoryEntry[]>('addon_history', { id });

export const gameStatus = (): Promise<GameStatus> => invoke<GameStatus>('game_status');

export const gameDetect = (): Promise<GameStatus> => invoke<GameStatus>('game_detect');

export const gameAutoDetect = (): Promise<GameStatus> => invoke<GameStatus>('game_auto_detect');

export const installedView = (): Promise<InstalledView> => invoke<InstalledView>('installed_view');

export const addonToggle = (folder: string, enabled: boolean): Promise<InstalledView> =>
    invoke<InstalledView>('addon_toggle', { folder, enabled });

export const addonRebuildXdb = (folder: string): Promise<InstalledView> =>
    invoke<InstalledView>('addon_rebuild_xdb', { folder });

export const openAddonFolder = (folder: string): Promise<void> =>
    invoke<void>('open_addon_folder', { folder });

export const addonInstall = (id: string, version?: string): Promise<InstalledView> =>
    invoke<InstalledView>('addon_install', { id, version: version ?? null });

export const addonUpdate = (id: string): Promise<InstalledView> =>
    invoke<InstalledView>('addon_update', { id });

export const depsFix = (folder: string): Promise<InstalledView> =>
    invoke<InstalledView>('deps_fix', { folder });

export const addonRemove = (folder: string): Promise<TaskSummary> =>
    invoke<TaskSummary>('addon_remove', { folder });

export const addonRestore = (token: string): Promise<InstalledView> =>
    invoke<InstalledView>('addon_restore', { token });

export const packagesGc = (): Promise<InstalledView> => invoke<InstalledView>('packages_gc');

export const taskCancel = (): Promise<void> => invoke<void>('task_cancel');

export const taskBusy = (): Promise<boolean> => invoke<boolean>('task_busy');