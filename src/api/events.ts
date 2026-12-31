import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import type { AuthDeviceCode, AuthState, Settings, SyncProgress, TaskProgress, ToastPayload } from './types';

export const EV = {
    syncProgress: 'sync:progress',
    catalogUpdated: 'catalog:updated',
    taskProgress: 'task:progress',
    taskDone: 'task:done',
    authDevice: 'auth:device',
    authChanged: 'auth:changed',
    authFailed: 'auth:failed',
    settingsChanged: 'settings:changed',
    toast: 'ui:toast',
    gameDetected: 'game:detected',
    gameNotDetected: 'game:not-detected'
} as const;

type Handler<T> = (payload: T) => void;

function on<T>(name: string, cb: Handler<T>): Promise<UnlistenFn> {
    return listen<T>(name, (event) => cb(event.payload));
}

export const onSyncProgress = (cb: Handler<SyncProgress>) => on(EV.syncProgress, cb);
export const onCatalogUpdated = (cb: Handler<number>) => on(EV.catalogUpdated, cb);
export const onTaskProgress = (cb: Handler<TaskProgress>) => on(EV.taskProgress, cb);
export const onTaskDone = (cb: Handler<TaskProgress>) => on(EV.taskDone, cb);
export const onAuthDevice = (cb: Handler<AuthDeviceCode>) => on(EV.authDevice, cb);
export const onAuthChanged = (cb: Handler<AuthState>) => on(EV.authChanged, cb);
export const onAuthFailed = (cb: Handler<string>) => on(EV.authFailed, cb);
export const onSettingsChanged = (cb: Handler<Settings>) => on(EV.settingsChanged, cb);
export const onToast = (cb: Handler<ToastPayload>) => on(EV.toast, cb);
export const onGameDetected = (cb: Handler<{ source: string; root: string | null }>) => on(EV.gameDetected, cb);
export const onGameNotDetected = (cb: Handler<{ issue: string | null }>) => on(EV.gameNotDetected, cb);