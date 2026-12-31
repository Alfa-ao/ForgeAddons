<script setup lang="ts">
import { computed } from 'vue';
import AppIcon from './AppIcon.vue';
import { fmtSpeed, plural, relTime } from '../api/format';
import type { SyncProgress } from '../api/types';

const props = defineProps<{
    version: string;
    syncing: boolean;
    connected: boolean;
    installed: number;
    active: number;
    total: number;
    notice: string | null;
    progress: SyncProgress | null;
    lastSyncAt: number;
    tasksCount: number;
    taskLabel: string | null;
    speedBps: number;
}>();

const LABELS: Record<string, string> = {
    registered: 'Список авторов',
    authors: 'Каталоги авторов',
    addons: 'Аддоны',
    tags: 'Теги',
    readme: 'Описания',
    done: 'Готово',
    failed: 'Ошибка'
};

const progressText = computed(() => {
    const item = props.progress;
    if (!item) return 'Синхронизация с GitHub…';
    const label = LABELS[item.phase] ?? item.phase;
    const counter = item.total > 0 ? ` · ${item.done} / ${item.total}` : '';
    const target = item.message ? ` · ${item.message}` : '';
    return `${label}${counter}${target}`;
});

const centerText = computed(() => {
    if (props.tasksCount && props.taskLabel) return props.taskLabel;
    if (props.syncing) return progressText.value;
    if (props.notice) return props.notice;
    if (props.lastSyncAt > 0) return `Синхронизация с GitHub завершена · ${relTime(props.lastSyncAt)}`;
    return 'Готово к работе';
});
</script>

<template>
    <footer class="statusbar">
        <div>
            <i class="dot" :class="syncing || tasksCount ? 'busy' : connected ? 'ok' : 'idle'"></i>
            <span>v{{ version }} · GitHub: {{ syncing ? 'синхронизация…' : connected ? 'подключено' : 'без входа' }}</span>
        </div>
        <div class="st-center">
            <template v-if="syncing || tasksCount">
                <span class="spin-wrap"><AppIcon name="sync" :size="14" /></span>
                <span>{{ centerText }}</span>
            </template>
            <template v-else-if="notice">
                <span>{{ centerText }}</span>
            </template>
            <template v-else>
                <span class="ok-ic"><AppIcon name="check" :size="14" /></span>
                <span>{{ centerText }}</span>
            </template>
        </div>
        <div>
            <span v-if="tasksCount" class="mono dl">↓ {{ fmtSpeed(speedBps) }}</span>
            <span v-else>
                Установлено {{ installed }} из {{ total }} {{ plural(total, ['аддона', 'аддонов', 'аддонов']) }} · активны {{ active }}
            </span>
        </div>
    </footer>
</template>