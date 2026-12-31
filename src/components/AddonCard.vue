<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue';
import AppIcon from './AppIcon.vue';
import AppSelect from './AppSelect.vue';
import ShotSlider from './ShotSlider.vue';
import TaskBox from './TaskBox.vue';
import DepsList from './DepsList.vue';
import GameTip from './GameTip.vue';
import { openUrl } from '../api/commands';
import { fmtSize, highlight, leadText, relTime } from '../api/format';
import { useUiStore, type ViewMode } from '../stores/ui';
import type { LibraryItem } from '../stores/library';
import type { TaskProgress } from '../api/types';

const props = defineProps<{
    item: LibraryItem;
    index: number;
    query: string;
    view: ViewMode;
    task: TaskProgress | null;
    busy: boolean;
    gameRunning: boolean;
}>();
const emit = defineEmits<{
    (e: 'open', item: LibraryItem): void;
    (e: 'install', item: LibraryItem): void;
    (e: 'update', item: LibraryItem): void;
    (e: 'remove', item: LibraryItem): void;
    (e: 'toggle', item: LibraryItem, enabled: boolean): void;
    (e: 'fix', item: LibraryItem): void;
    (e: 'cancel'): void;
}>();
const ui = useUiStore();
const CAT_COLORS = ['#ff7a2f', '#4c8dff', '#a78bfa', '#39c5cf', '#3fd68f', '#f5b83d'];
const accent = computed(() => {
    let sum = 0;
    for (const ch of props.item.name) sum += ch.charCodeAt(0);
    return CAT_COLORS[sum % CAT_COLORS.length];
});
const delay = computed(() => `${Math.min(props.index * 45, 400)}ms`);
const tile = computed(() => props.view === 'tile');
const expanded = computed(() => Boolean(ui.expanded[props.item.key]));
const depsOpen = computed(() => Boolean(ui.depsOpen[props.item.key]));
const shot = computed(() => ui.shotOf(props.item.key));
const shortText = computed(() => leadText(props.item.readme) || props.item.description || '');
const cardText = computed(() => shortText.value || 'Описание автором не заполнено.');
const descRef = ref<HTMLElement | null>(null);
const clipped = ref(false);
let resizeObserver: ResizeObserver | null = null;

function measureDesc(): void {
    const node = descRef.value;
    if (!node || expanded.value) return;
    clipped.value = node.scrollHeight > node.clientHeight + 2;
}

const canExpand = computed(() => expanded.value || clipped.value || shortText.value.length > 220);

watch(shortText, () => requestAnimationFrame(measureDesc));
watch(expanded, () => requestAnimationFrame(measureDesc));
watch(descRef, (node) => {
    resizeObserver?.disconnect();
    resizeObserver = null;
    if (!node) return;
    resizeObserver = new ResizeObserver(() => measureDesc());
    resizeObserver.observe(node);
    requestAnimationFrame(measureDesc);
});
onMounted(() => measureDesc());
onBeforeUnmount(() => resizeObserver?.disconnect());

const repoLabel = computed(() =>
    props.item.owner && props.item.repository ? `${props.item.owner}/${props.item.repository}` : props.item.folder ?? props.item.name
);
const versionOptions = computed(() => props.item.versionOptions);
const pickedVersion = computed(() => ui.versionOf(props.item.key));
const showVersionPick = computed(() => !props.item.installed && versionOptions.value.length > 1);

function versionLabel(tag: string): string {
    return tag === 'latest' ? `Последняя (${props.item.latestTag ?? 'latest'})` : tag;
}

const versionItems = computed(() =>
    versionOptions.value.map((tag) => ({ value: tag, label: versionLabel(tag) }))
);

async function openRepo(): Promise<void> {
    if (props.item.owner && props.item.repository) {
        await openUrl(`https://github.com/${props.item.owner}/${props.item.repository}`);
    }
}

function onAddDeps(): void {
    if (props.item.installed) emit('fix', props.item);
    else emit('install', props.item);
}
</script>

<template>
    <article
        class="card"
        :class="{ off: item.installed && !item.enabled, tile }"
        :style="{ '--d': delay, '--cat': accent }"
    >
        <span class="edge"></span>
        <template v-if="tile">
            <ShotSlider
                :images="item.images"
                :seed="item.name"
                :index="shot"
                :label="item.name"
                @update:index="(value) => ui.setShot(item.key, value)"
                @open="emit('open', item)"
            />
            <button class="title tile-title" :title="item.name" @click="emit('open', item)" v-html="highlight(item.name, query)"></button>
            <TaskBox v-if="task" :task="task" @cancel="emit('cancel')" />
            <button v-else class="btn btn-ghost btn-slim" @click="emit('open', item)">
                <AppIcon name="info" :size="14" />Подробнее
            </button>
        </template>
        <template v-else>
            <ShotSlider
                :images="item.images"
                :seed="item.name"
                :index="shot"
                :label="item.name"
                @update:index="(value) => ui.setShot(item.key, value)"
                @open="emit('open', item)"
            />
            <div class="card-body">
                <div class="title-row">
                    <button class="title" @click="emit('open', item)" v-html="highlight(item.name, query)"></button>
                    <span v-if="item.version" class="chip-ver">{{ item.version }}</span>
                    <span v-else-if="item.latestTag" class="chip-ver">{{ item.latestTag }}</span>
                    <span v-if="item.updateTag" class="chip-upd"><AppIcon name="zap" :size="11" />{{ item.updateTag }}</span>
                    <span v-if="item.installed && !item.enabled" class="chip-off">отключён</span>
                    <span v-if="item.external" class="chip-off">вне каталога</span>
                </div>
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
                </div>
                <p ref="descRef" class="desc" :class="{ clamped: !expanded }">
                    {{ cardText }}
                </p>
                <button v-if="canExpand" class="readmore" @click="ui.toggleExpanded(item.key)">
                    {{ expanded ? 'Свернуть' : 'Читать далее…' }}
                </button>
                <div v-if="item.missing.length" class="warn-chip">
                    <AppIcon name="warn" :size="14" />
                    <span>Не хватает зависимостей</span>
                </div>
                <div v-else-if="item.issues.length" class="warn-chip">
                    <AppIcon name="warn" :size="14" />
                    <span>{{ item.issues[0] }}</span>
                </div>
                <div class="meta">
                    <span class="m"><AppIcon name="box" :size="13" />{{ item.sizeApprox ? '~' : '' }}{{ fmtSize(item.sizeBytes) }}</span>
                    <span class="m star"><AppIcon name="star" :size="13" />{{ item.stars || 0 }}</span>
                    <span class="m"><AppIcon name="clock" :size="13" />{{ relTime(item.updatedAt) }}</span>
                    <span v-if="item.license" class="m"><AppIcon name="info" :size="13" />{{ item.license }}</span>
                    <span v-if="item.apiRequired" class="m mono" :class="{ 'text-warn': item.apiMismatch }">API {{ item.apiRequired }}</span>
                    <span v-if="item.tags.length > 1" class="tags">
                        <span v-for="tag in item.tags.slice(1, 5)" :key="tag" class="tag">{{ tag }}</span>
                    </span>
                </div>
            </div>
            <div class="card-side">
                <TaskBox v-if="task" :task="task" @cancel="emit('cancel')" />
                <template v-else>
                    <GameTip v-if="!item.installed && item.card && item.latestTag" :active="gameRunning">
                        <button
                            class="btn btn-primary"
                            :disabled="busy || gameRunning"
                            title="Установить аддон"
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
                            <AppIcon name="sync" :size="16" />Обновить
                        </button>
                    </GameTip>
                    <GameTip v-else-if="item.installed" :active="gameRunning">
                        <button class="btn btn-danger" :disabled="busy || gameRunning" @click="emit('remove', item)">
                            <AppIcon name="trash" :size="16" />Удалить
                        </button>
                    </GameTip>
                    <div v-if="showVersionPick" class="version-row">
                        <span>Версия</span>
                        <AppSelect
                            aria-label="Версия для установки"
                            :model-value="pickedVersion"
                            :options="versionItems"
                            @update:model-value="(value) => ui.pickVersion(item.key, value)"
                        />
                    </div>
                    <div v-if="item.installed" class="enable-row">
                        <span>Активен</span>
                        <GameTip :active="gameRunning">
                            <button
                                class="switch"
                                :class="{ on: item.enabled }"
                                role="switch"
                                :aria-checked="item.enabled"
                                :disabled="busy || gameRunning || !item.xdbPresent"
                                title="Активность аддона в игре"
                                @click="emit('toggle', item, !item.enabled)"
                            >
                                <span class="knob"></span>
                            </button>
                        </GameTip>
                    </div>
                    <DepsList
                        v-if="Object.keys(item.requires).length"
                        :item="item"
                        :open="depsOpen"
                        :game-running="gameRunning"
                        :with-add="!item.external"
                        @toggle="ui.toggleDeps(item.key)"
                        @add="onAddDeps"
                    />
                    <button class="btn btn-ghost btn-slim" @click="emit('open', item)">
                        <AppIcon name="info" :size="14" />Подробности
                    </button>
                </template>
            </div>
        </template>
    </article>
</template>