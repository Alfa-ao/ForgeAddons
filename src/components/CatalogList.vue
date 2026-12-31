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
    fetchedAt: number;
    syncing: boolean;
}>();

const emit = defineEmits<{
    (e: 'open', item: LibraryItem): void;
    (e: 'install', item: LibraryItem): void;
    (e: 'update', item: LibraryItem): void;
    (e: 'remove', item: LibraryItem): void;
    (e: 'toggle', item: LibraryItem, enabled: boolean): void;
    (e: 'fix', item: LibraryItem): void;
    (e: 'cancel'): void;
    (e: 'reset'): void;
    (e: 'sync'): void;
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
            <div class="empty-ic"><AppIcon :name="query.trim() ? 'search' : 'box'" :size="30" /></div>
            <template v-if="query.trim()">
                <h3>Ничего не найдено</h3>
                <p>По запросу «{{ query.trim() }}» совпадений нет. Поиск идёт по имени, автору и репозиторию.</p>
                <button class="btn btn-ghost" @click="emit('reset')"><AppIcon name="x" :size="15" />Сбросить поиск</button>
            </template>
            <template v-else-if="syncing">
                <h3>Каталог загружается</h3>
                <p>Чтение registered.json, каталогов авторов и тегов репозиториев.</p>
            </template>
            <template v-else-if="fetchedAt > 0">
                <h3>Каталог пуст</h3>
                <p>Авторы не разрешили показ карточек либо addons.json не содержит записей.</p>
                <button class="btn btn-ghost" @click="emit('sync')"><AppIcon name="sync" :size="15" />Синхронизировать</button>
            </template>
            <template v-else>
                <h3>Данные ещё не загружены</h3>
                <p>Синхронизация запускается сама, либо кнопкой в шапке.</p>
                <button class="btn btn-primary" @click="emit('sync')"><AppIcon name="sync" :size="15" />Синхронизировать</button>
            </template>
        </div>
    </div>
</template>