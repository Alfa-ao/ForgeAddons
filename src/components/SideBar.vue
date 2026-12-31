<script setup lang="ts">
import AppIcon from './AppIcon.vue';
import type { LibraryFilter } from '../api/types';

defineProps<{
    filter: LibraryFilter;
    counts: Record<LibraryFilter, number>;
}>();

const emit = defineEmits<{ (e: 'nav', value: LibraryFilter): void }>();

const items = [
    { key: 'all', icon: 'grid', label: 'Все аддоны' },
    { key: 'installed', icon: 'download', label: 'Установленные' },
    { key: 'updates', icon: 'sync', label: 'Доступны обновления' }
] as const;
</script>

<template>
    <aside class="sidebar" aria-label="Навигация">
        <div class="nav-sec-label">Библиотека</div>
        <button
            v-for="item in items"
            :key="item.key"
            class="nav-item"
            :class="{ on: filter === item.key }"
            @click="emit('nav', item.key)"
        >
            <AppIcon :name="item.icon" :size="17" />
            <span>{{ item.label }}</span>
            <span class="nav-count" :class="{ hot: item.key === 'updates' && counts.updates > 0 }">
                {{ counts[item.key] }}
            </span>
        </button>
    </aside>
</template>
