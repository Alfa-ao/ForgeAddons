<script setup lang="ts">
import { computed, onBeforeUnmount, ref, watch } from 'vue';
import AppIcon from './AppIcon.vue';
import { useSettingsStore } from '../stores/settings';
import type { ToastItem } from '../stores/tasks';

type Phase = 'pre' | 'in' | 'out' | 'gone';
interface Row extends ToastItem {
    phase: Phase;
}

const props = defineProps<{ items: ToastItem[] }>();
const emit = defineEmits<{ (e: 'dismiss', id: number): void }>();
const store = useSettingsStore();
const ICONS = { info: 'info', success: 'check', warn: 'warn', error: 'warn' } as const;
const rows = ref<Row[]>([]);
const timers = new Map<number, number>();
const motion = computed(() => ({
    '--toast-in': `${store.settings?.toastInMs ?? 260}ms`,
    '--toast-out': `${store.settings?.toastOutMs ?? 320}ms`
}));

function clearTimer(id: number): void {
    const handle = timers.get(id);
    if (handle === undefined) return;
    window.clearTimeout(handle);
    timers.delete(id);
}

function setPhase(id: number, phase: Phase): void {
    rows.value = rows.value.map((row) => (row.id === id ? { ...row, phase } : row));
}

function drop(id: number): void {
    clearTimer(id);
    rows.value = rows.value.filter((row) => row.id !== id);
}

// два кадра: стартовое состояние обязано попасть в раскладку до включения перехода
function enter(id: number): void {
    requestAnimationFrame(() => {
        requestAnimationFrame(() => {
            if (rows.value.some((row) => row.id === id && row.phase === 'pre')) setPhase(id, 'in');
        });
    });
}

// вылет обратный въезду: тот же путь вправо, строка схлопывается уже после затухания
function leave(id: number): void {
    clearTimer(id);
    setPhase(id, 'out');
    const flight = (store.settings?.toastOutMs ?? 320) + 40;
    timers.set(
        id,
        window.setTimeout(() => {
            setPhase(id, 'gone');
            timers.set(id, window.setTimeout(() => drop(id), 250));
        }, flight)
    );
}

watch(
    () => props.items,
    (list) => {
        const alive = new Set(list.map((item) => item.id));
        for (const item of list) {
            if (rows.value.some((row) => row.id === item.id)) continue;
            rows.value = [...rows.value, { ...item, phase: 'pre' }];
            enter(item.id);
        }
        for (const row of rows.value) {
            if (alive.has(row.id)) continue;
            if (row.phase === 'pre' || row.phase === 'in') leave(row.id);
        }
    },
    { immediate: true }
);

function runAction(row: Row): void {
    row.action?.run();
    emit('dismiss', row.id);
}

onBeforeUnmount(() => {
    for (const handle of timers.values()) window.clearTimeout(handle);
    timers.clear();
});
</script>

<template>
    <div class="toasts" aria-live="polite" :style="motion">
        <div v-for="row in rows" :key="row.id" class="toast-slot" :class="row.phase">
            <div class="toast-clip">
                <div class="toast-pad">
                    <div class="toast" :class="row.kind">
                        <AppIcon :name="ICONS[row.kind]" :size="16" />
                        <span class="toast-text">{{ row.text }}</span>
                        <button v-if="row.action" class="toast-action" @click="runAction(row)">
                            {{ row.action?.label }}
                        </button>
                        <button class="toast-x" aria-label="Закрыть" @click="emit('dismiss', row.id)">
                            <AppIcon name="x" :size="13" />
                        </button>
                    </div>
                </div>
            </div>
        </div>
    </div>
</template>