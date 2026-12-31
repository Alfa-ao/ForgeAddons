<script setup lang="ts">
import { computed, onBeforeUnmount, ref, watch } from 'vue';
import AppIcon from './AppIcon.vue';
import CoverArt from './CoverArt.vue';

const props = defineProps<{ open: boolean; images: string[]; index: number; label: string; seed: string }>();
const emit = defineEmits<{ (e: 'close'): void; (e: 'update:index', value: number): void }>();

const actual = ref(false);
const broken = ref(false);
const total = computed(() => Math.max(1, props.images.length));
const current = computed(() => ((props.index % total.value) + total.value) % total.value);
const source = computed(() => props.images[current.value] ?? null);

function step(delta: number): void {
    if (total.value < 2) return;
    emit('update:index', (current.value + delta + total.value) % total.value);
}

// перехват в фазе capture: Escape закрывает просмотр, шторка остаётся открытой
function onKey(event: KeyboardEvent): void {
    if (!props.open) return;
    if (event.key === 'Escape') {
        event.preventDefault();
        event.stopPropagation();
        emit('close');
        return;
    }
    if (event.key === 'ArrowLeft' || event.key === 'ArrowRight') {
        event.preventDefault();
        event.stopPropagation();
        step(event.key === 'ArrowLeft' ? -1 : 1);
    }
}

watch(
    () => props.open,
    (value) => {
        actual.value = false;
        broken.value = false;
        if (value) document.addEventListener('keydown', onKey, true);
        else document.removeEventListener('keydown', onKey, true);
    },
    { immediate: true }
);

watch(current, () => {
    actual.value = false;
    broken.value = false;
});

onBeforeUnmount(() => document.removeEventListener('keydown', onKey, true));
</script>

<template>
    <Transition name="shotv">
        <div
            v-if="open"
            class="shotv"
            role="dialog"
            :aria-label="`${label}: просмотр изображения`"
            @click.self="emit('close')"
        >
            <div class="shotv-head">
                <b>{{ label }}</b>
                <span v-if="images.length" class="shotv-count mono">{{ current + 1 }} / {{ total }}</span>
                <button class="btn btn-ghost btn-slim" :disabled="!source || broken" @click="actual = !actual">
                    <AppIcon :name="actual ? 'zoomOut' : 'zoomIn'" :size="14" />{{ actual ? 'Вписать' : '1:1' }}
                </button>
                <button class="icon-btn" aria-label="Закрыть просмотр" @click="emit('close')">
                    <AppIcon name="x" :size="16" />
                </button>
            </div>
            <div class="shotv-view">
                <div class="shotv-stage" :class="{ actual }" @click.self="emit('close')">
                    <img
                        v-if="source && !broken"
                        :src="source"
                        :alt="`${label} ${current + 1}`"
                        draggable="false"
                        @error="broken = true"
                    />
                    <CoverArt v-else-if="!source" :seed="seed" />
                    <p v-else class="shotv-note">Файл изображения недоступен в кеше.</p>
                </div>
                <button v-if="total > 1" class="shotv-nav prev" aria-label="Предыдущее изображение" @click="step(-1)">
                    <AppIcon name="chevL" :size="18" />
                </button>
                <button v-if="total > 1" class="shotv-nav next" aria-label="Следующее изображение" @click="step(1)">
                    <AppIcon name="chevR" :size="18" />
                </button>
            </div>
            <!-- <div class="shotv-foot">
                <span>Клик по фону — закрыть</span>
                <span>← → — листать</span>
                <span>Esc — выход</span>
            </div> -->
        </div>
    </Transition>
</template>