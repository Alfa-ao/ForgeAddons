<script setup lang="ts">
import AppIcon from './AppIcon.vue';
import type { LibraryItem } from '../stores/library';
import { useSettingsStore } from '../stores/settings';
defineProps<{ open: boolean; item: LibraryItem | null; busy: boolean }>();
const emit = defineEmits<{ (e: 'cancel'): void; (e: 'confirm'): void }>();
const store = useSettingsStore();
</script>
<template>
    <div class="overlay" :class="{ open }">
        <div class="ov-bg" @click="emit('cancel')"></div>
        <div class="modal modal-sm" role="dialog" aria-modal="true" aria-label="Подтверждение удаления">
            <div class="modal-head">
                <AppIcon name="warn" :size="20" />
                <h3>Удалить аддон?</h3>
            </div>
            <div class="modal-body">
                <p class="hint">
                    Папка <b class="mono">{{ item?.folder }}</b> будет перенесена в
                    <b class="mono">Addons\{{ store.info?.trashDir }}</b>.
                    Действие можно отменить сразу после удаления.
                </p>
                <div v-if="item && Object.keys(item.requires).length" class="cf-deps">
                    <div class="sec-title">Зависимости аддона</div>
                    <div v-for="(version, tag) in item.requires" :key="tag" class="dep-row">
                        <span class="dep-name mono">{{ tag }}</span>
                        <span class="dep-ver mono">{{ version }}</span>
                    </div>
                    <p class="cf-note">Общие зависимости без ссылок удаляются автоматически.</p>
                </div>
                <p class="cf-note">Резервная копия хранится в {{ store.info?.trashDir }} рядом с аддонами.</p>
            </div>
            <div class="modal-actions">
                <button class="btn btn-ghost" @click="emit('cancel')">Отмена</button>
                <button class="btn btn-danger" :disabled="busy" @click="emit('confirm')">
                    <AppIcon name="trash" :size="15" />Удалить
                </button>
            </div>
        </div>
    </div>
</template>