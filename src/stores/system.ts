import { defineStore } from 'pinia';
import { ref } from 'vue';
import {
    appUpdateCancel,
    appUpdateCheck,
    appUpdateDownload,
    appUpdateInstall,
    logWrite,
    logsClear,
    logsOpen,
    logsTail,
    onUpdateProgress,
    type LogEntry,
    type UpdateInfo,
    type UpdateProgress
} from '../api/system';

export const useSystemStore = defineStore('system', () => {
    const logs = ref<LogEntry[]>([]);
    const logsLoading = ref(false);
    const update = ref<UpdateInfo | null>(null);
    const updateProgress = ref<UpdateProgress | null>(null);
    const updateBusy = ref(false);
    const installerPath = ref<string | null>(null);
    const error = ref<string | null>(null);

    let bound = false;

    async function init(): Promise<void> {
        if (bound) return;
        bound = true;
        await onUpdateProgress((payload) => {
            updateProgress.value = payload;
            updateBusy.value = payload.state === 'running';
            if (payload.path) installerPath.value = payload.path;
        });
    }

    async function refreshLogs(): Promise<void> {
        logsLoading.value = true;
        try {
            logs.value = await logsTail(600);
        } catch (e) {
            error.value = String(e);
        } finally {
            logsLoading.value = false;
        }
    }

    async function clearLogs(): Promise<void> {
        await logsClear();
        await refreshLogs();
    }

    async function openLogs(): Promise<void> {
        try {
            await logsOpen();
        } catch (e) {
            error.value = String(e);
        }
    }

    async function checkUpdate(): Promise<UpdateInfo | null> {
        try {
            update.value = await appUpdateCheck();
            error.value = null;
            return update.value;
        } catch (e) {
            error.value = String(e);
            return null;
        }
    }

    async function downloadUpdate(): Promise<void> {
        updateBusy.value = true;
        error.value = null;
        try {
            installerPath.value = await appUpdateDownload();
        } catch (e) {
            error.value = String(e);
            updateProgress.value = null;
        } finally {
            updateBusy.value = false;
        }
    }

    async function installUpdate(): Promise<void> {
        if (!installerPath.value) return;
        try {
            await appUpdateInstall(installerPath.value);
        } catch (e) {
            error.value = String(e);
        }
    }

    async function cancelUpdate(): Promise<void> {
        await appUpdateCancel();
    }

    function log(level: string, scope: string, message: string): void {
        void logWrite(level, scope, message).catch(() => undefined);
    }

    return {
        logs,
        logsLoading,
        update,
        updateProgress,
        updateBusy,
        installerPath,
        error,
        init,
        refreshLogs,
        clearLogs,
        openLogs,
        checkUpdate,
        downloadUpdate,
        installUpdate,
        cancelUpdate,
        log
    };
});