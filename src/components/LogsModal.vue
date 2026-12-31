<script setup lang="ts">
import { computed, ref, watch } from 'vue';
import AppIcon from './AppIcon.vue';
import { useSystemStore } from '../stores/system';

const props = defineProps<{ open: boolean }>();
const emit = defineEmits<{ (e: 'close'): void }>();

const system = useSystemStore();
const level = ref<'all' | 'info' | 'warn' | 'error'>('all');

const rows = computed(() =>
    level.value === 'all' ? system.logs : system.logs.filter((entry) => entry.level === level.value)
);

watch(
    () => props.open,
    (value) => {
        if (value) void system.refreshLogs();
    }
);

async function copyAll(): Promise<void> {
    const text = rows.value.map((entry) => `${entry.stamp}\t${entry.level}\t${entry.scope}\t${entry.message}`).join('\n');
    try {
        await navigator.clipboard.writeText(text);
    } catch {
        /* буфер недоступен */
    }
}
</script>

<template>
    <div class="overlay" :class="{ open }">
        <div class="ov-bg" @click="emit('close')"></div>
        <div class="modal" role="dialog" aria-modal="true" aria-label="Журнал работы">
            <div class="modal-head">
                <AppIcon name="info" :size="19" />
                <h3>Журнал работы</h3>
                <button class="icon-btn" aria-label="Закрыть" @click="emit('close')"><AppIcon name="x" /></button>
            </div>

            <div class="modal-body">
                <div class="log-tools">
                    <div class="log-seg">
                        <button :class="{ on: level === 'all' }" @click="level = 'all'">Все</button>
                        <button :class="{ on: level === 'info' }" @click="level = 'info'">Info</button>
                        <button :class="{ on: level === 'warn' }" @click="level = 'warn'">Warn</button>
                        <button :class="{ on: level === 'error' }" @click="level = 'error'">Error</button>
                    </div>
                    <button class="btn btn-ghost btn-slim" :disabled="system.logsLoading" @click="system.refreshLogs()">
                        <AppIcon name="sync" :size="14" />Обновить
                    </button>
                    <button class="btn btn-ghost btn-slim" @click="copyAll">
                        <AppIcon name="box" :size="14" />Копировать
                    </button>
                    <button class="btn btn-ghost btn-slim" @click="system.openLogs()">
                        <AppIcon name="folder" :size="14" />Папка
                    </button>
                    <button class="btn btn-danger btn-slim" @click="system.clearLogs()">
                        <AppIcon name="trash" :size="14" />Очистить
                    </button>
                </div>

                <div class="log-list">
                    <div v-for="(entry, index) in rows" :key="`${entry.stamp}-${index}`" class="log-row" :class="entry.level">
                        <span class="log-time">{{ entry.stamp }}</span>
                        <span class="log-level">{{ entry.level }}</span>
                        <span class="log-scope">{{ entry.scope }}</span>
                        <span class="log-msg">{{ entry.message }}</span>
                    </div>
                    <div v-if="!rows.length" class="log-empty">
                        {{ system.logsLoading ? 'Чтение журнала…' : 'Записей нет.' }}
                    </div>
                </div>

                <div v-if="system.error" class="err-line"><AppIcon name="warn" :size="16" /><span>{{ system.error }}</span></div>
            </div>

            <div class="modal-foot mono">Ротация при 2 МБ, хранится 5 архивов · %LOCALAPPDATA%\com.alfaao.forgeaddons\logs</div>
        </div>
    </div>
</template>