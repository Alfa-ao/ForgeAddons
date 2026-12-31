<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue';
/* import { open as openDialog } from '@tauri-apps/plugin-dialog'; */
import BackFx from './components/BackFx.vue';
import TopBar from './components/TopBar.vue';
import SideBar from './components/SideBar.vue';
import StatusBar from './components/StatusBar.vue';
import CatalogList from './components/CatalogList.vue';
import InstalledList from './components/InstalledList.vue';
import AddonDrawer from './components/AddonDrawer.vue';
import SettingsModal from './components/SettingsModal.vue';
import ConfirmModal from './components/ConfirmModal.vue';
import ProfilePopover from './components/ProfilePopover.vue';
import AuthModal from './components/AuthModal.vue';
import LogsModal from './components/LogsModal.vue';
import UpdateModal from './components/UpdateModal.vue';
import Toasts from './components/Toasts.vue';
import AppIcon from './components/AppIcon.vue';
import AppSelect from './components/AppSelect.vue';
import BootSplash from './components/BootSplash.vue';
import { startIntroMusic } from './api/intro';
import { bootHold, setBootHold } from './api/boot';
import { useSettingsStore } from './stores/settings';
import { useAuthStore } from './stores/auth';
import { useCatalogStore } from './stores/catalog';
import { useInstalledStore } from './stores/installed';
import { useTasksStore } from './stores/tasks';
import { useSystemStore } from './stores/system';
import { useUiStore } from './stores/ui';
import { useLibraryStore, type LibraryItem } from './stores/library';
import { openAddonsFolder, openUrl } from './api/commands';
import { plural } from './api/format';
import type { SortKey } from './api/types';

const SORT_OPTIONS = [
    { value: 'updated', label: 'По дате обновления' },
    { value: 'popular', label: 'По популярности' },
    { value: 'name', label: 'По названию' },
    { value: 'stars', label: 'По звёздам' },
    { value: 'size', label: 'По размеру' }
];
const store = useSettingsStore();
const auth = useAuthStore();
const catalog = useCatalogStore();
const installed = useInstalledStore();
const tasks = useTasksStore();
const system = useSystemStore();
const ui = useUiStore();
const library = useLibraryStore();
const notice = ref<string | null>(null);
const booting = ref(true);
const bootHeld = ref(bootHold());
const bootUpdate = ref<string | null>(null);
const anchor = ref({ top: 64, right: 150 });
const version = computed(() => store.info?.version ?? '1.0.0');
const game = computed(() => installed.status);
const busyAll = computed(() => tasks.busy || installed.busy);

watch(() => auth.state.authorized, (value) => {
    if (value) notice.value = null;
});
watch(() => catalog.syncing, (value, prev) => {
    if (prev && !value) void auth.refreshStatus();
});
watch(() => tasks.activeCount, (value, prev) => {
    if (prev > 0 && value === 0) void auth.refreshStatus();
});

const drawerItem = computed(() => library.byKey(ui.drawerKey));
const confirmItem = computed(() => library.byKey(ui.confirmKey));
const drawerTask = computed(() => {
    const item = drawerItem.value;
    return item ? tasks.taskOf(item.id) ?? tasks.taskOf(item.folder) : null;
});
const rateLabel = computed(() => {
    const rate = auth.status?.rate;
    if (!rate?.known) return 'Подключено';
    return `API ${rate.remaining} / ${rate.limit}`;
});
const title = computed(() => {
    const count = library.visible.length;
    if (catalog.filter === 'installed') return `Установлено ${count}`;
    if (catalog.filter === 'updates') return `Обновлений ${count}`;
    return `Найдено ${count} ${plural(count, ['аддон', 'аддона', 'аддонов'])}`;
});

function versionOf(item: LibraryItem): string | undefined {
    const picked = ui.versionOf(item.key);
    return picked === 'latest' ? undefined : picked;
}

async function onSync(): Promise<void> {
    notice.value = null;
    await catalog.sync();
    await auth.refreshStatus();
    await installed.refresh();
}

async function onFolder(): Promise<void> {
    ui.profileOpen = false;
    try {
        await openAddonsFolder();
        notice.value = null;
    } catch (e) {
        notice.value = String(e);
    }
}

/* async function onPickGame(): Promise<void> {
    const picked = await openDialog({ directory: true, multiple: false, title: 'Папка клиента Allods Online' });
    if (typeof picked === 'string') await installed.choose(picked);
} */

function onProfile(value: { top: number; right: number }): void {
    anchor.value = value;
    ui.profileOpen = !ui.profileOpen;
}

function onLogin(): void {
    ui.profileOpen = false;
    ui.authOpen = true;
}

async function onLogout(): Promise<void> {
    ui.profileOpen = false;
    await auth.logout();
    await catalog.refreshStatus();
    notice.value = 'Выход из GitHub выполнен';
}

async function onGithubProfile(): Promise<void> {
    ui.profileOpen = false;
    if (auth.state.login) await openUrl(`https://github.com/${auth.state.login}`);
}

async function onInstall(item: LibraryItem): Promise<void> {
    if (!item.card) return;
    await tasks.install(item.card.id, versionOf(item), item.name);
}

async function onUpdate(item: LibraryItem): Promise<void> {
    const id = item.card?.id ?? item.id;
    if (!id) return;
    await tasks.update(id, item.name);
}

async function onToggle(item: LibraryItem, enabled: boolean): Promise<void> {
    const row = library.rowOf(item);
    if (row) await installed.toggle(row, enabled);
}

async function onFix(item: LibraryItem): Promise<void> {
    if (item.folder) await tasks.fix(item.folder, item.name);
}

async function onRebuild(item: LibraryItem): Promise<void> {
    const row = library.rowOf(item);
    if (row) await installed.rebuild(row);
}

async function onItemFolder(item: LibraryItem): Promise<void> {
    const row = library.rowOf(item);
    if (row) await installed.openFolder(row);
}

function onRemove(item: LibraryItem): void {
    ui.confirmKey = item.key;
}

async function onConfirmRemove(): Promise<void> {
    const item = confirmItem.value;
    ui.confirmKey = null;
    if (item?.folder) await tasks.remove(item.folder, item.name);
}

function onKey(event: KeyboardEvent): void {
    if (event.key === 'F9') {
        event.preventDefault();
        booting.value = !booting.value;
        bootHeld.value = booting.value;
        if (event.shiftKey) setBootHold(booting.value);
        return;
    }
    const target = event.target as HTMLElement | null;
    const typing = target?.tagName === 'INPUT' || target?.tagName === 'TEXTAREA' || target?.tagName === 'SELECT';
    if (event.key === '/' && !typing) {
        event.preventDefault();
        document.getElementById('addonSearch')?.focus();
        return;
    }
    if (event.key === 'Escape') {
        if (typing) {
            (target as HTMLInputElement).blur();
            return;
        }
        ui.closeAll();
    }
}

const bootLabel = computed(() => {
    const item = catalog.progress;
    if (!item) return 'Ожидание';
    const labels: Record<string, string> = {
        registered: 'Список авторов',
        authors: 'Каталоги авторов',
        addons: 'Аддоны',
        tags: 'Теги',
        readme: 'Описания'
    };
    const label = labels[item.phase] ?? 'Синхронизация';
    const counter = item.total > 0 ? ` · ${item.done} / ${item.total}` : '';
    return `${label}${counter}`;
});

// ожидание не зависит от состояния клиента игры, при простое запускается запасной прогон
async function waitCatalogSync(startedAt: number): Promise<void> {
    const begin = performance.now();
    const deadline = begin + 45000;
    let seenRunning = false;
    let kicked = false;
    while (performance.now() < deadline) {
        await catalog.refreshStatus();
        const status = catalog.status;
        if (status?.syncing) {
            seenRunning = true;
        } else if (seenRunning || catalog.error || (status && status.lastSyncAt >= startedAt)) {
            return;
        } else if (!kicked && performance.now() - begin > 6000) {
            kicked = true;
            system.log('warn', 'ui', 'Стартовая синхронизация не обнаружена, запуск повторно');
            void catalog.sync();
        }
        await new Promise((resolve) => setTimeout(resolve, 250));
    }
}

onMounted(async () => {
    const bootStart = performance.now();
    const bootStamp = Math.floor(Date.now() / 1000);
    let pendingUpdate: string | null = null;
    document.addEventListener('keydown', onKey);
    system.log('info', 'ui', 'Интерфейс загружается');
    try {
        await store.load();
        if (store.soundOn) {
            startIntroMusic();
            if (store.settings?.introMusic) await store.consumeIntro();
        }
        await auth.init();
        await catalog.init();
        await tasks.init();
        const gameReady = installed.init().catch(() => undefined);
        await system.init();
        system.log('info', 'ui', 'Интерфейс загружен');
        const updateProbe = store.settings?.autoCheck
            ? system.checkUpdate().catch(() => null)
            : Promise.resolve(null);
        await waitCatalogSync(bootStamp);
        await gameReady;
        const info = await updateProbe;
        if (info?.available) {
            bootUpdate.value = info.latest;
            pendingUpdate = info.latest;
            system.log('info', 'ui', `Доступно обновление лаунчера ${info.latest}`);
            await new Promise((resolve) => setTimeout(resolve, 1600));
        }
    } finally {
        const elapsed = performance.now() - bootStart;
        if (elapsed < 4200) {
            await new Promise((resolve) => setTimeout(resolve, 4200 - elapsed));
        }
        if (!bootHeld.value) booting.value = false;
        if (pendingUpdate) {
            const latest = pendingUpdate;
            window.setTimeout(() => {
                tasks.push('info', `Доступна версия лаунчера ${latest}`, {
                    label: 'Открыть',
                    run: () => {
                        ui.updateOpen = true;
                    }
                });
            }, 600);
        }
    }
});

onBeforeUnmount(() => {
    document.removeEventListener('keydown', onKey);
    catalog.dispose();
    installed.dispose();
});
</script>

<template>
    <BackFx />
    <div id="app">
        <TopBar
            :syncing="catalog.syncing"
            :cooldown-left="catalog.cooldown"
            :authorized="auth.state.authorized"
            :avatar-url="auth.state.avatarUrl"
            :query="catalog.search"
            @sync="onSync"
            @folder="onFolder"
            @settings="ui.settingsOpen = true"
            @profile="onProfile"
            @search="(value) => (catalog.search = value)"
        />
        <div class="mid">
            <SideBar :filter="catalog.filter" :counts="library.counts" @nav="(value) => (catalog.filter = value)" />
            <main class="main">
                <div class="content-head">
                    <h2>{{ title }}</h2>
                    <div class="head-tools">
                        <div class="sort">
                            <span>Сортировка:</span>
                            <AppSelect
                                variant="bare"
                                aria-label="Сортировка"
                                :model-value="catalog.sort"
                                :options="SORT_OPTIONS"
                                @update:model-value="(value) => (catalog.sort = value as SortKey)"
                            />
                        </div>
                        <div class="viewseg" role="group" aria-label="Вид списка">
                            <button :class="{ on: ui.view === 'list' }" title="Список" aria-label="Список" @click="ui.view = 'list'">
                                <AppIcon name="rows" :size="16" />
                            </button>
                            <button :class="{ on: ui.view === 'grid' }" title="Сетка" aria-label="Сетка" @click="ui.view = 'grid'">
                                <AppIcon name="grid" :size="16" />
                            </button>
                            <button :class="{ on: ui.view === 'tile' }" title="Плитка" aria-label="Плитка" @click="ui.view = 'tile'">
                                <AppIcon name="tiles" :size="16" />
                            </button>
                        </div>
                        <button v-if="catalog.syncing" class="btn btn-ghost" @click="catalog.cancel()">
                            <AppIcon name="x" :size="15" />Прервать
                        </button>
                        <button v-else-if="tasks.activeCount" class="btn btn-ghost" @click="tasks.cancel()">
                            <AppIcon name="x" :size="15" />Отменить задачу
                        </button>
                        <button
                            v-else-if="installed.view?.orphans.length"
                            class="btn btn-ghost"
                            :disabled="busyAll"
                            @click="tasks.gc()"
                        >
                            <AppIcon name="trash" :size="15" />Очистить зависимости
                        </button>
                    </div>
                </div>
                <CatalogList
                    v-if="catalog.filter === 'all'"
                    :items="library.visible"
                    :query="catalog.search"
                    :view="ui.view"
                    :tasks="tasks.progress"
                    :busy="busyAll"
                    :game-running="game?.gameRunning ?? false"
                    :fetched-at="catalog.snapshot?.fetchedAt ?? 0"
                    :syncing="catalog.syncing"
                    @open="(item) => ui.openDrawer(item.key)"
                    @install="onInstall"
                    @update="onUpdate"
                    @remove="onRemove"
                    @toggle="onToggle"
                    @fix="onFix"
                    @cancel="tasks.cancel()"
                    @reset="catalog.resetFilters()"
                    @sync="onSync"
                />
                <InstalledList
                    v-else
                    :items="library.visible"
                    :query="catalog.search"
                    :view="ui.view"
                    :tasks="tasks.progress"
                    :busy="busyAll"
                    :game-running="game?.gameRunning ?? false"
                    :updates-only="catalog.filter === 'updates'"
                    @open="(item) => ui.openDrawer(item.key)"
                    @install="onInstall"
                    @update="onUpdate"
                    @remove="onRemove"
                    @toggle="onToggle"
                    @fix="onFix"
                    @cancel="tasks.cancel()"
                    @catalog="catalog.filter = 'all'"
                />
            </main>
        </div>
        <StatusBar
            :version="version"
            :syncing="catalog.syncing"
            :connected="auth.state.authorized"
            :installed="library.counts.installed"
            :active="installed.activeCount"
            :total="library.counts.all"
            :notice="notice ?? store.error"
            :progress="catalog.progress"
            :last-sync-at="catalog.snapshot?.fetchedAt ?? 0"
            :tasks-count="tasks.activeCount"
            :task-label="tasks.headLabel"
            :speed-bps="tasks.speedBps"
        />
    </div>
    <AddonDrawer
        :item="drawerItem"
        :task="drawerTask"
        :busy="busyAll"
        :game-running="game?.gameRunning ?? false"
        @close="ui.drawerKey = null"
        @install="onInstall"
        @update="onUpdate"
        @remove="onRemove"
        @toggle="onToggle"
        @fix="onFix"
        @rebuild="onRebuild"
        @folder="onItemFolder"
        @cancel="tasks.cancel()"
    />
    <ProfilePopover
        :open="ui.profileOpen"
        :anchor="anchor"
        :auth="auth.state"
        :rate-label="rateLabel"
        @close="ui.profileOpen = false"
        @login="onLogin"
        @logout="onLogout"
        @profile="onGithubProfile"
    />
    <SettingsModal :open="ui.settingsOpen" @close="ui.settingsOpen = false" />
    <AuthModal :open="ui.authOpen" :oauth-configured="store.info?.oauthConfigured ?? false" @close="ui.authOpen = false" />
    <LogsModal :open="ui.logsOpen" @close="ui.logsOpen = false" />
    <UpdateModal :open="ui.updateOpen" @close="ui.updateOpen = false" />
    <ConfirmModal :open="confirmItem !== null" :item="confirmItem" :busy="busyAll" @cancel="ui.confirmKey = null" @confirm="onConfirmRemove" />
    <Toasts :items="tasks.toasts" @dismiss="(id) => tasks.dismiss(id)" />
    <Transition name="boot-fade">
        <BootSplash v-if="booting" :held="bootHeld" :label="bootLabel" :update="bootUpdate" />
    </Transition>
</template>