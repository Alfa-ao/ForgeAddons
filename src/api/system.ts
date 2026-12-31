import { invoke } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';

export interface LogEntry {
    stamp: string;
    level: string;
    scope: string;
    message: string;
}

export interface UpdateInfo {
    current: string;
    latest: string;
    available: boolean;
    title: string | null;
    notes: string | null;
    publishedAt: string | null;
    pageUrl: string;
    assetUrl: string | null;
    assetName: string | null;
    assetSize: number;
    sha256: string | null;
}

export interface UpdateProgress {
    state: 'running' | 'done' | 'cancelled' | 'failed';
    percent: number;
    bytes: number;
    total: number;
    speedBps: number;
    message: string | null;
    path: string | null;
}

export const logWrite = (level: string, scope: string, message: string): Promise<void> =>
    invoke<void>('log_write', { level, scope, message });

export const logsTail = (limit = 400): Promise<LogEntry[]> => invoke<LogEntry[]>('logs_tail', { limit });

export const logsClear = (): Promise<void> => invoke<void>('logs_clear');

export const logsOpen = (): Promise<void> => invoke<void>('logs_open');

export const appUpdateCheck = (): Promise<UpdateInfo> => invoke<UpdateInfo>('app_update_check');

export const appUpdateDownload = (): Promise<string> => invoke<string>('app_update_download');

export const appUpdateInstall = (path: string): Promise<void> => invoke<void>('app_update_install', { path });

export const appUpdateCancel = (): Promise<void> => invoke<void>('app_update_cancel');

export const onUpdateProgress = (cb: (payload: UpdateProgress) => void): Promise<UnlistenFn> =>
    listen<UpdateProgress>('app:update:progress', (event) => cb(event.payload));

export function logError(scope: string, error: unknown): void {
    void logWrite('error', scope, String(error)).catch(() => undefined);
}