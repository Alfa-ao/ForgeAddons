import { defineStore } from 'pinia';
import { ref, watch } from 'vue';

export type ViewMode = 'list' | 'grid' | 'tile';

const LS = 'forgeaddons-ui-v1';

function readView(): ViewMode {
    try {
        const raw = localStorage.getItem(LS);
        if (!raw) return 'list';
        const parsed = JSON.parse(raw) as { view?: ViewMode };
        return parsed.view === 'grid' || parsed.view === 'tile' ? parsed.view : 'list';
    } catch {
        return 'list';
    }
}

export const useUiStore = defineStore('ui', () => {
    const view = ref<ViewMode>(readView());
    const expanded = ref<Record<string, boolean>>({});
    const depsOpen = ref<Record<string, boolean>>({});
    const shots = ref<Record<string, number>>({});
    const versions = ref<Record<string, string>>({});
    const drawerKey = ref<string | null>(null);
    const confirmKey = ref<string | null>(null);
    const settingsOpen = ref(false);
    const profileOpen = ref(false);
    const authOpen = ref(false);
    const logsOpen = ref(false);
    const updateOpen = ref(false);

    watch(view, (value) => {
        try {
            localStorage.setItem(LS, JSON.stringify({ view: value }));
        } catch {
            /* хранилище недоступно */
        }
    });

    function toggleExpanded(key: string): void {
        expanded.value = { ...expanded.value, [key]: !expanded.value[key] };
    }

    function toggleDeps(key: string): void {
        depsOpen.value = { ...depsOpen.value, [key]: !depsOpen.value[key] };
    }

    function setShot(key: string, index: number): void {
        shots.value = { ...shots.value, [key]: index };
    }

    function shotOf(key: string): number {
        return shots.value[key] ?? 0;
    }

    function pickVersion(key: string, tag: string): void {
        versions.value = { ...versions.value, [key]: tag };
    }

    function versionOf(key: string): string {
        return versions.value[key] ?? 'latest';
    }

    function openDrawer(key: string): void {
        drawerKey.value = key;
        profileOpen.value = false;
    }

    function closeAll(): void {
        drawerKey.value = null;
        confirmKey.value = null;
        settingsOpen.value = false;
        profileOpen.value = false;
        authOpen.value = false;
        logsOpen.value = false;
        updateOpen.value = false;
    }

    return {
        view,
        expanded,
        depsOpen,
        shots,
        versions,
        drawerKey,
        confirmKey,
        settingsOpen,
        profileOpen,
        authOpen,
        logsOpen,
        updateOpen,
        toggleExpanded,
        toggleDeps,
        setShot,
        shotOf,
        pickVersion,
        versionOf,
        openDrawer,
        closeAll
    };
});