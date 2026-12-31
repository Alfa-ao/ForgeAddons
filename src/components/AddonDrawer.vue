<script setup lang="ts">
import { computed, ref, watch } from 'vue';
import AppIcon from './AppIcon.vue';
import AppSelect from './AppSelect.vue';
import ShotSlider from './ShotSlider.vue';
import TaskBox from './TaskBox.vue';
import DepsList from './DepsList.vue';
import GameTip from './GameTip.vue';
import MarkdownText from './MarkdownText.vue';
import ShotViewer from './ShotViewer.vue';
import { addonHistory, openUrl } from '../api/commands';
import { dateFmt, fmtSize, relTime } from '../api/format';
import { useUiStore } from '../stores/ui';
import type { LibraryItem } from '../stores/library';
import type { HistoryEntry, TaskProgress } from '../api/types';

const props = defineProps<{
    item: LibraryItem | null;
    task: TaskProgress | null;
    busy: boolean;
    gameRunning: boolean;
}>();

const emit = defineEmits<{
    (e: 'close'): void;
    (e: 'install', item: LibraryItem): void;
    (e: 'update', item: LibraryItem): void;
    (e: 'remove', item: LibraryItem): void;
    (e: 'toggle', item: LibraryItem, enabled: boolean): void;
    (e: 'fix', item: LibraryItem): void;
    (e: 'rebuild', item: LibraryItem): void;
    (e: 'folder', item: LibraryItem): void;
    (e: 'cancel'): void;
}>();

const ui = useUiStore();
const history = ref<HistoryEntry[]>([]);
const historyLoading = ref(false);
const historyError = ref<string | null>(null);
const showAllHistory = ref(false);
const cache = new Map<string, HistoryEntry[]>();
const viewerOpen = ref(false);

const open = computed(() => props.item !== null);
const accent = computed(() => {
    if (!props.item) return 'var(--acc)';
    let sum = 0;
    for (const ch of props.item.name) sum += ch.charCodeAt(0);
    const colors = ['#ff7a2f', '#4c8dff', '#a78bfa', '#39c5cf', '#3fd68f', '#f5b83d'];
    return colors[sum % colors.length];
});
const versionText = computed(() => {
    const item = props.item;
    if (!item) return 'N/A';
    if (item.version && item.updateTag) return `${item.version} → ${item.updateTag}`;
    return item.version ?? item.latestTag ?? 'N/A';
});
const repoLabel = computed(() => {
    const item = props.item;
    if (!item) return '';
    return item.owner && item.repository ? `${item.owner}/${item.repository}` : item.folder ?? item.name;
});
const visibleHistory = computed(() => (showAllHistory.value ? history.value : history.value.slice(0, 4)));
const pickedVersion = computed(() => (props.item ? ui.versionOf(props.item.key) : 'latest'));
//const depsOpen = computed(() => (props.item ? Boolean(ui.depsOpen[props.item.key]) : false));

watch(
    () => props.item?.key,
    async (key) => {
        history.value = [];
        historyError.value = null;
        showAllHistory.value = false;
        viewerOpen.value = false;
        const item = props.item;
        if (!key || !item?.id) return;
        const cached = cache.get(item.id.toLowerCase());
        if (cached) {
            history.value = cached;
            return;
        }
        historyLoading.value = true;
        try {
            const list = await addonHistory(item.id);
            cache.set(item.id.toLowerCase(), list);
            history.value = list;
        } catch (e) {
            historyError.value = String(e);
        } finally {
            historyLoading.value = false;
        }
    },
    { immediate: true }
);

async function openRepo(): Promise<void> {
    const item = props.item;
    if (item?.owner && item.repository) await openUrl(`https://github.com/${item.owner}/${item.repository}`);
}

function versionLabel(tag: string): string {
    return tag === 'latest' ? `Последняя (${props.item?.latestTag ?? 'latest'})` : tag;
}

const versionItems = computed(() =>
    (props.item?.versionOptions ?? []).map((tag) => ({ value: tag, label: versionLabel(tag) }))
);
</script>

<template>
    <div class="drawer-scrim" :class="{ open }" @click="emit('close')"></div>
    <aside class="drawer" :class="{ open }" role="dialog" aria-modal="true" aria-label="Подробности аддона">
        <template v-if="item">
            <div class="drawer-head">
                <i class="cat-dot" :style="{ background: accent }"></i>
                <h3>{{ item.name }}</h3>
                <button class="icon-btn" aria-label="Закрыть" @click="emit('close')"><AppIcon name="x" :size="18" /></button>
            </div>

            <div class="drawer-body">
                <div class="repo-row">
                    <button class="repo" title="Открыть репозиторий на GitHub" @click="openRepo">
                        <AppIcon name="github" :size="14" />
                        <span class="mono">{{ repoLabel }}</span>
                        <AppIcon name="ext" :size="11" />
                    </button>
                    <span
                        v-if="item.tags.length"
                        class="cat-tag"
                        :style="{ color: accent, background: `${accent}1c`, borderColor: `${accent}40` }"
                    >
                        {{ item.tags[0] }}
                    </span>
                    <span v-if="item.external" class="chip-off">вне каталога</span>
                </div>

                <ShotSlider
                    :images="item.images"
                    :seed="item.name"
                    :index="ui.shotOf(item.key)"
                    :label="item.name"
                    @update:index="(value) => ui.setShot(item!.key, value)"
                    @open="viewerOpen = true"
                />

                <div class="drawer-actions">
                    <TaskBox v-if="task" :task="task" @cancel="emit('cancel')" />
                    <template v-else>
                        <GameTip v-if="!item.installed && item.card && item.latestTag" :active="gameRunning">
                            <button
                                class="btn btn-primary"
                                :disabled="busy || gameRunning"
                                @click="emit('install', item)"
                            >
                                <AppIcon name="download" :size="16" />Установить
                            </button>
                        </GameTip>
                        <GameTip v-else-if="item.updateTag && (item.card || item.id)" :active="gameRunning">
                            <button
                                class="btn btn-primary"
                                :disabled="busy || gameRunning"
                                @click="emit('update', item)"
                            >
                                <AppIcon name="sync" :size="16" />Обновить до {{ item.updateTag }}
                            </button>
                        </GameTip>

                        <div v-if="!item.installed && item.versionOptions.length > 1" class="version-row">
                            <span>Версия</span>
                            <AppSelect
                                aria-label="Версия для установки"
                                :model-value="pickedVersion"
                                :options="versionItems"
                                @update:model-value="(value) => ui.pickVersion(item!.key, value)"
                            />
                        </div>

                        <div v-if="item.installed" class="enable-row">
                            <span>{{ item.enabled ? 'Аддон активен в игре' : 'Аддон отключён' }}</span>
                            <!-- <button
                                class="switch"
                                :class="{ on: item.enabled }"
                                role="switch"
                                :aria-checked="item.enabled"
                                :disabled="busy || gameRunning || !item.xdbPresent"
                                :title="gameRunning ? 'Требуется закрыть клиент игры' : 'Активность аддона'"
                                @click="emit('toggle', item, !item.enabled)"
                            >
                                <span class="knob"></span>
                            </button> -->
                            <GameTip :active="gameRunning">
                                <button
                                    class="switch"
                                    :class="{ on: item.enabled }"
                                    role="switch"
                                    :aria-checked="item.enabled"
                                    :disabled="busy || gameRunning || !item.xdbPresent"
                                    title="Активность аддона"
                                    @click="emit('toggle', item, !item.enabled)"
                                >
                                    <span class="knob"></span>
                                </button>
                            </GameTip>
                        </div>

                        <div v-if="item.installed" class="drawer-row">
                            <GameTip v-if="item.missing.length && !item.external" :active="gameRunning">
                                <button
                                    class="btn btn-ghost"
                                    :disabled="busy || gameRunning"
                                    @click="emit('fix', item)"
                                >
                                    <AppIcon name="download" :size="15" />Доустановить
                                </button>
                            </GameTip>
                            <GameTip :active="gameRunning">
                                <button
                                    class="btn btn-ghost"
                                    :disabled="busy || gameRunning || !item.forgeCompatible"
                                    @click="emit('rebuild', item)"
                                >
                                    <AppIcon name="sync" :size="15" />Пересобрать XDB
                                </button>
                            </GameTip>
                            <button class="btn btn-ghost" @click="emit('folder', item)">
                                <AppIcon name="folder" :size="15" />Папка
                            </button>
                            <GameTip :active="gameRunning">
                                <button class="btn btn-danger" :disabled="busy || gameRunning" @click="emit('remove', item)">
                                    <AppIcon name="trash" :size="15" />Удалить
                                </button>
                            </GameTip>
                        </div>
                    </template>
                </div>

                <div class="meta-grid">
                    <div class="mg-cell"><small>Версия</small><b>{{ versionText }}</b></div>
                    <div class="mg-cell"><small>Размер</small><b>{{ item.sizeApprox ? '~' : '' }}{{ fmtSize(item.sizeBytes) }}</b></div>
                    <div class="mg-cell"><small>Звёзды</small><b>{{ item.stars || 0 }}</b></div>
                    <div class="mg-cell"><small>Обновлён</small><b>{{ relTime(item.updatedAt) }}</b></div>
                    <div class="mg-cell"><small>Лицензия</small><b>{{ item.license ?? 'N/A' }}</b></div>
                    <div class="mg-cell">
                        <small>API игры</small>
                        <b :class="{ warn: item.apiMismatch }">{{ item.apiRequired ?? 'N/A' }}</b>
                    </div>
                </div>

                <template v-if="item.readme">
                    <div class="sec-title">Описание</div>
                    <MarkdownText :text="item.readme" />
                </template>
                <template v-else>
                    <div class="sec-title">Описание</div>
                    <p class="drawer-note">
                        {{ item.description ?? 'README.md в репозитории отсутствует. Аддон установлен вне каталога, описание недоступно.' }}
                    </p>
                </template>

                <template v-if="Object.keys(item.requires).length">
                    <DepsList
                        :item="item"
                        :open="true"
                        flat
                        :game-running="gameRunning"
                        :with-add="!item.external"
                        @add="item.installed ? emit('fix', item) : emit('install', item)"
                    />
                </template>

                <div class="sec-title">История изменений</div>
                <div v-if="historyLoading" class="drawer-loading">
                    <AppIcon name="sync" :size="15" />Чтение тегов и заметок релизов…
                </div>
                <p v-else-if="historyError" class="drawer-note">{{ historyError }}</p>
                <p v-else-if="!item.id" class="drawer-note">История доступна для аддонов из каталога.</p>
                <p v-else-if="!history.length" class="drawer-note">Заметки релизов и README по тегам не найдены.</p>
                <template v-else>
                    <div v-for="entry in visibleHistory" :key="entry.tag" class="log-entry">
                        <div class="log-head">
                            <span class="log-ver">{{ entry.tag }}</span>
                            <span v-if="entry.name" class="log-name">{{ entry.name }}</span>
                            <span class="log-date">{{ dateFmt(entry.date) }}</span>
                        </div>
                        <MarkdownText v-if="entry.notes" :text="entry.notes" />
                        <p v-else-if="entry.readme" class="drawer-note">{{ (entry.readme ?? '').slice(0, 420) }}…</p>
                        <p v-else class="drawer-note">Описание версии отсутствует.</p>
                    </div>
                    <button v-if="history.length > 4" class="btn btn-ghost btn-slim" @click="showAllHistory = !showAllHistory">
                        <AppIcon :name="showAllHistory ? 'chevD' : 'chevR'" :size="14" />
                        {{ showAllHistory ? 'Свернуть историю' : `Показать все (${history.length})` }}
                    </button>
                </template>
            </div>
        </template>
    </aside>
    <ShotViewer
        :open="viewerOpen && Boolean(item)"
        :images="item?.images ?? []"
        :index="item ? ui.shotOf(item.key) : 0"
        :label="item?.name ?? ''"
        :seed="item?.name ?? 'ForgeAddons'"
        @close="viewerOpen = false"
        @update:index="(value) => item && ui.setShot(item.key, value)"
    />
</template>