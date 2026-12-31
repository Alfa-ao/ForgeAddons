<script setup lang="ts">
import { computed } from 'vue';
import AppIcon from './AppIcon.vue';
import { fmtSpeed } from '../api/format';
import type { TaskProgress } from '../api/types';

const props = defineProps<{ task: TaskProgress }>();
const emit = defineEmits<{ (e: 'cancel'): void }>();

const KIND: Record<string, string> = {
    install: 'Загрузка',
    update: 'Обновление',
    remove: 'Удаление',
    fix: 'Зависимости',
    toggle: 'Переключение'
};

const percent = computed(() => Math.max(0, Math.min(100, props.task.percent)));
const label = computed(() => {
    const kind = KIND[props.task.kind] ?? 'Операция';
    const step = props.task.stepTotal > 1 ? ` · ${props.task.stepIndex + 1}/${props.task.stepTotal}` : '';
    return `${kind}: ${props.task.stepLabel}${step}`;
});
</script>

<template>
    <div class="taskbox">
        <div class="tf" :style="{ width: `${percent}%` }"></div>
        <div class="tinfo">
            <span class="tl" :title="label">{{ label }}</span>
            <span class="tstats mono">{{ Math.floor(percent) }}% · {{ fmtSpeed(task.speedBps) }}</span>
        </div>
        <button class="tcancel" aria-label="Отменить задачу" @click="emit('cancel')">
            <AppIcon name="x" :size="12" />
        </button>
    </div>
</template>