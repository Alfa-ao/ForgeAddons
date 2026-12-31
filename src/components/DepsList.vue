<script setup lang="ts">
import { computed } from 'vue';
import AppIcon from './AppIcon.vue';
import GameTip from './GameTip.vue';
import { useInstalledStore } from '../stores/installed';
import type { LibraryItem } from '../stores/library';

const props = withDefaults(
    defineProps<{ item: LibraryItem; open: boolean; withAdd?: boolean; gameRunning?: boolean; flat?: boolean }>(),
    { withAdd: true, gameRunning: false, flat: false }
);
const emit = defineEmits<{ (e: 'toggle'): void; (e: 'add'): void }>();
const installed = useInstalledStore();
const rows = computed(() =>
    Object.entries(props.item.requires).map(([tag, version]) => ({
        tag,
        version,
        present: installed.hasPackage(tag, version)
    }))
);
const missingCount = computed(() => rows.value.filter((row) => !row.present).length);
</script>

<template>
    <div class="deps-wrap" :class="{ open: open || flat, flat }">
        <button v-if="!flat" class="deps-btn" :aria-expanded="open" @click="emit('toggle')">
            <AppIcon name="info" :size="15" />
            <span>Зависимости ({{ rows.length }})</span>
            <span v-if="missingCount" class="dep-warn">{{ missingCount }} нет</span>
            <span class="chev"><AppIcon name="chevD" :size="14" /></span>
        </button>
        <div v-else class="deps-head">
            <AppIcon name="box" :size="14" />
            <span>Зависимости:</span>
            <span v-if="missingCount" class="dep-warn">{{ missingCount }} нет</span>
        </div>
        <div class="deps">
            <div class="deps-in">
                <div class="deps-list">
                    <div v-for="row in rows" :key="`${row.tag}@${row.version}`" class="dep-row">
                        <span class="dep-ic" :class="row.present ? 'ok' : 'no'">
                            <AppIcon :name="row.present ? 'check' : 'download'" :size="11" />
                        </span>
                        <span class="dep-name mono" :title="row.tag">{{ row.tag }}</span>
                        <span class="dep-ver mono">{{ row.version }}</span>
                        <GameTip v-if="!row.present && withAdd" :active="gameRunning">
                            <button
                                class="dep-add"
                                :disabled="gameRunning"
                                :title="item.installed ? 'Доустановить зависимости' : 'Установить вместе с аддоном'"
                                @click="emit('add')"
                            >
                                <AppIcon name="plus" :size="12" />
                            </button>
                        </GameTip>
                    </div>
                </div>
            </div>
        </div>
    </div>
</template>