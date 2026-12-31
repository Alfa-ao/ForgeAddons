<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref } from 'vue';
import { getCurrentWindow } from '@tauri-apps/api/window';
import AppIcon from './AppIcon.vue';

const win = getCurrentWindow();
const maximized = ref(false);
let unlisten: (() => void) | undefined;

async function refresh(): Promise<void> {
    maximized.value = await win.isMaximized();
}

async function minimize(): Promise<void> {
    await win.minimize();
}

async function toggleMaximize(): Promise<void> {
    await win.toggleMaximize();
    await refresh();
}

async function close(): Promise<void> {
    await win.close();
}

onMounted(async () => {
    await refresh();
    unlisten = await win.onResized(() => {
        void refresh();
    });
});

onBeforeUnmount(() => {
    unlisten?.();
});
</script>

<template>
    <div class="win-group" data-tauri-drag-region>
        <button class="win-btn" title="Свернуть" aria-label="Свернуть" @click="minimize">
            <AppIcon name="winMin" :size="16" />
        </button>
        <button
            class="win-btn"
            :title="maximized ? 'Восстановить' : 'Развернуть'"
            :aria-label="maximized ? 'Восстановить' : 'Развернуть'"
            @click="toggleMaximize"
        >
            <AppIcon :name="maximized ? 'winRestore' : 'winMax'" :size="15" />
        </button>
        <button class="win-btn close" title="Закрыть" aria-label="Закрыть" @click="close">
            <AppIcon name="x" :size="16" />
        </button>
    </div>
</template>
