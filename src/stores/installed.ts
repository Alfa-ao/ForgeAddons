import { defineStore } from 'pinia';
import { computed, ref } from 'vue';
import {
    addonRebuildXdb,
    addonToggle,
    gameAutoDetect,
    gameDetect,
    gameStatus,
    installedView,
    openAddonFolder,
    setGamePath
} from '../api/commands';
import { useTasksStore } from './tasks';
import type { GameStatus, InstalledAddonView, InstalledPackage, InstalledView } from '../api/types';

const POLL_MS = 5000;

export const useInstalledStore = defineStore('installed', () => {
    const view = ref<InstalledView | null>(null);
    const busy = ref(false);
    const error = ref<string | null>(null);
    const autoDetectDone = ref(false);
    let poll: number | undefined;
    let probing = false;

    const addons = computed<InstalledAddonView[]>(() => view.value?.addons ?? []);
    const updates = computed<InstalledAddonView[]>(() => addons.value.filter((item) => item.updateTag));
    const packages = computed<InstalledPackage[]>(() => view.value?.packages ?? []);
    const activeCount = computed(() => addons.value.filter((item) => item.enabled).length);
    const status = computed(() => view.value?.status ?? null);

    function hasPackage(tag: string, version: string): boolean {
        const key = `${tag.trim().toLowerCase()}@${version.trim()}`;
        return packages.value.some((item) => `${item.tag.trim().toLowerCase()}@${item.version.trim()}` === key);
    }

    function accept(next: InstalledView): void {
        if (view.value && JSON.stringify(view.value) === JSON.stringify(next)) return;
        view.value = next;
    }

    async function refresh(): Promise<void> {
        try {
            accept(await installedView());
            error.value = null;
        } catch (e) {
            error.value = String(e);
        }
    }

    // лёгкий такт: только состояние игры и путей, полный снимок при изменении
    async function probe(): Promise<void> {
        if (probing || document.hidden) return;
        if (useTasksStore().activeCount > 0) return;
        probing = true;
        try {
            const next: GameStatus = await gameStatus();
            const current = view.value?.status ?? null;
            const changed =
                !current ||
                current.gameRunning !== next.gameRunning ||
                current.detected !== next.detected ||
                current.root !== next.root ||
                current.addons !== next.addons ||
                current.apiVersion !== next.apiVersion;
            if (!changed) return;
            if (view.value) view.value = { ...view.value, status: next };
            await refresh();
        } catch {
            /* такт пропущен */
        } finally {
            probing = false;
        }
    }

    function onWake(): void {
        if (document.hidden) return;
        void probe();
    }

    function startPoll(): void {
        if (poll !== undefined) return;
        poll = window.setInterval(() => void probe(), POLL_MS);
        document.addEventListener('visibilitychange', onWake);
        window.addEventListener('focus', onWake);
    }

    function dispose(): void {
        if (poll !== undefined) window.clearInterval(poll);
        poll = undefined;
        document.removeEventListener('visibilitychange', onWake);
        window.removeEventListener('focus', onWake);
    }

    async function init(): Promise<void> {
        if (autoDetectDone.value) return;
        autoDetectDone.value = true;
        await autoDetect();
        await refresh();
        if (!status.value?.detected) {
            const tasks = useTasksStore();
            tasks.push('error', status.value?.issue ?? 'Клиент игры не найден в реестре');
        }
        startPoll();
    }

    async function detect(): Promise<void> {
        busy.value = true;
        try {
            await gameDetect();
            await refresh();
        } catch (e) {
            error.value = String(e);
        } finally {
            busy.value = false;
        }
    }

    async function autoDetect(): Promise<void> {
        busy.value = true;
        try {
            await gameAutoDetect();
        } catch (e) {
            error.value = String(e);
        } finally {
            busy.value = false;
        }
    }

    async function choose(path: string): Promise<void> {
        busy.value = true;
        try {
            await setGamePath(path);
            await refresh();
        } catch (e) {
            error.value = String(e);
        } finally {
            busy.value = false;
        }
    }

    async function toggle(row: InstalledAddonView, enabled: boolean): Promise<void> {
        busy.value = true;
        try {
            accept(await addonToggle(row.folder, enabled));
            error.value = null;
        } catch (e) {
            error.value = String(e);
        } finally {
            busy.value = false;
        }
    }

    async function rebuild(row: InstalledAddonView): Promise<void> {
        busy.value = true;
        try {
            accept(await addonRebuildXdb(row.folder));
            error.value = null;
        } catch (e) {
            error.value = String(e);
        } finally {
            busy.value = false;
        }
    }

    async function openFolder(row: InstalledAddonView): Promise<void> {
        try {
            await openAddonFolder(row.folder);
        } catch (e) {
            error.value = String(e);
        }
    }

    return {
        view,
        busy,
        error,
        addons,
        updates,
        packages,
        activeCount,
        status,
        hasPackage,
        init,
        refresh,
        detect,
        autoDetect,
        choose,
        toggle,
        rebuild,
        openFolder,
        dispose
    };
});