<script setup lang="ts">
import AddonCard from './AddonCard.vue';
import AppIcon from './AppIcon.vue';
import type { LibraryItem } from '../stores/library';
import type { ViewMode } from '../stores/ui';
import type { TaskProgress } from '../api/types';

defineProps<{
    items: LibraryItem[];
    query: string;
    view: ViewMode;
    tasks: Record<string, TaskProgress>;
    busy: boolean;
    gameRunning: boolean;
    updatesOnly: boolean;
}>();

const emit = defineEmits<{
    (e: 'open', item: LibraryItem): void;
    (e: 'install', item: LibraryItem): void;
    (e: 'update', item: LibraryItem): void;
    (e: 'remove', item: LibraryItem): void;
    (e: 'toggle', item: LibraryItem, enabled: boolean): void;
    (e: 'fix', item: LibraryItem): void;
    (e: 'cancel'): void;
    (e: 'catalog'): void;
}>();

function taskOf(item: LibraryItem, tasks: Record<string, TaskProgress>): TaskProgress | null {
    const keys = [item.id, item.folder].filter(Boolean) as string[];
    for (const key of keys) {
        const found = tasks[key.toLowerCase()];
        if (found) return found;
    }
    return null;
}
</script>

<template>
    <div class="list" :class="{ grid: view === 'grid', tile: view === 'tile' }">
        <AddonCard
            v-for="(item, index) in items"
            :key="item.key"
            :item="item"
            :index="index"
            :query="query"
            :view="view"
            :task="taskOf(item, tasks)"
            :busy="busy"
            :game-running="gameRunning"
            @open="(value) => emit('open', value)"
            @install="(value) => emit('install', value)"
            @update="(value) => emit('update', value)"
            @remove="(value) => emit('remove', value)"
            @toggle="(value, enabled) => emit('toggle', value, enabled)"
            @fix="(value) => emit('fix', value)"
            @cancel="emit('cancel')"
        />
        
        <div v-if="!items.length" class="empty">
            <div class="empty-ic" :class="{ ok: updatesOnly }">
                <AppIcon :name="updatesOnly ? 'check' : 'download'" :size="32" />
            </div>
            <template v-if="query.trim()">
                <h3>Совпадений нет</h3>
                <p>Запрос «{{ query.trim() }}» не найден среди установленных аддонов.</p>
            </template>
            <template v-else-if="updatesOnly">
                <h3>Все аддоны актуальны</h3>
                <button class="btn btn-ghost" @click="emit('catalog')"><AppIcon name="grid" :size="15" />К каталогу</button>
            </template>
            <template v-else>
                <h3>Пока ничего не установлено</h3>
                <p>Выбор аддонов из каталога появится здесь после первой установки.</p>
                <button class="btn btn-ghost" @click="emit('catalog')"><AppIcon name="grid" :size="15" />Открыть каталог</button>
            </template>
        </div>
    </div>
</template>