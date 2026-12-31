<script setup lang="ts">
import { computed } from 'vue';
import AppIcon from './AppIcon.vue';
import WindowControls from './WindowControls.vue';

const props = defineProps<{
    syncing: boolean;
    cooldownLeft: number;
    authorized: boolean;
    avatarUrl: string | null;
    query: string;
}>();

const emit = defineEmits<{
    (e: 'sync'): void;
    (e: 'folder'): void;
    (e: 'settings'): void;
    (e: 'profile', anchor: { top: number; right: number }): void;
    (e: 'search', value: string): void;
}>();

const syncTitle = computed(() => {
    if (props.cooldownLeft <= 0) return 'Синхронизировать с GitHub';
    const min = Math.floor(props.cooldownLeft / 60);
    const sec = props.cooldownLeft % 60;
    return `Повторный запуск через ${min}:${String(sec).padStart(2, '0')}`;
});

function onInput(event: Event): void {
    emit('search', (event.target as HTMLInputElement).value);
}

function clear(): void {
    emit('search', '');
}

function openProfile(event: MouseEvent): void {
    const node = event.currentTarget as HTMLElement;
    const rect = node.getBoundingClientRect();
    emit('profile', { top: rect.bottom + 8, right: Math.max(8, window.innerWidth - rect.right) });
}
</script>

<template>
    <header class="topbar" data-tauri-drag-region>
        <div class="tb-drag" data-tauri-drag-region></div>

        <div class="search">
            <AppIcon name="search" :size="16" />
            <input
                id="addonSearch"
                :value="query"
                placeholder="Поиск аддонов из GitHub…"
                autocomplete="off"
                spellcheck="false"
                aria-label="Поиск аддонов"
                @input="onInput"
            />
            <button
                class="search-clear"
                :class="{ show: query.length > 0 }"
                aria-label="Очистить поиск"
                @click="clear"
            >
                <AppIcon name="x" :size="14" />
            </button>
            <kbd>/</kbd>
        </div>

        <div class="tb-right" data-tauri-drag-region>
            <div class="top-actions" data-tauri-drag-region>
                <button
                    class="icon-btn"
                    :class="{ busy: syncing }"
                    :disabled="cooldownLeft > 0 || syncing"
                    :title="syncTitle"
                    aria-label="Синхронизация"
                    @click="emit('sync')"
                >
                    <AppIcon name="sync" />
                </button>
                <button class="icon-btn" title="Папка аддонов" aria-label="Папка аддонов" @click="emit('folder')">
                    <AppIcon name="folder" />
                </button>
                <button class="icon-btn" title="Настройки" aria-label="Настройки" @click="emit('settings')">
                    <AppIcon name="gear" />
                </button>
                <button class="avatar" title="Профиль GitHub" aria-label="Профиль GitHub" @click="openProfile">
                    <img v-if="avatarUrl" :src="avatarUrl" alt="" />
                    <AppIcon v-else name="user" :size="18" />
                    <i v-if="authorized" class="presence"></i>
                </button> <!-- (HELP) Временно отключена авторизация -->
            </div>
            <span class="tb-sep" data-tauri-drag-region></span>
            <WindowControls />
        </div>
    </header>
</template>