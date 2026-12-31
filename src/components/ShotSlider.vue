<script setup lang="ts">
import { computed, ref } from 'vue';
import AppIcon from './AppIcon.vue';
import CoverArt from './CoverArt.vue';

const props = withDefaults(defineProps<{ images: string[]; seed: string; index: number; label?: string }>(), {
    label: 'Скриншот'
});

const emit = defineEmits<{ (e: 'update:index', value: number): void; (e: 'open'): void }>();

const total = computed(() => Math.max(1, props.images.length));
const current = computed(() => ((props.index % total.value) + total.value) % total.value);
const startX = ref<number | null>(null);

function go(value: number): void {
    emit('update:index', ((value % total.value) + total.value) % total.value);
}

function step(delta: number): void {
    go(current.value + delta);
}

function onKey(event: KeyboardEvent): void {
    if (event.key === 'ArrowLeft') {
        event.preventDefault();
        step(-1);
    }
    if (event.key === 'ArrowRight') {
        event.preventDefault();
        step(1);
    }
    if (event.key === 'Enter') {
        event.preventDefault();
        emit('open');
    }
}

function onDown(event: PointerEvent): void {
    startX.value = event.clientX;
}

function onUp(event: PointerEvent): void {
    if (startX.value === null) return;
    const delta = event.clientX - startX.value;
    startX.value = null;
    if (Math.abs(delta) > 42) {
        step(delta < 0 ? 1 : -1);
        return;
    }
    emit('open');
}
</script>

<template>
    <div
        class="shot"
        tabindex="0"
        role="button"
        :aria-label="`${label}: подробности аддона`"
        @keydown="onKey"
        @pointerdown="onDown"
        @pointerup="onUp"
        @pointercancel="startX = null"
    >
        <template v-if="images.length">
            <div v-for="(image, position) in images" :key="image" class="slide" :class="{ on: position === current }">
                <img :src="image" :alt="`${label} ${position + 1}`" :loading="position === 0 ? 'eager' : 'lazy'" draggable="false" />
            </div>
        </template>
        <div v-else class="slide on"><CoverArt :seed="seed" /></div>

        <template v-if="total > 1">
            <button class="shot-nav prev" aria-label="Предыдущий скриншот" @click.stop="step(-1)" @pointerdown.stop @pointerup.stop>
                <AppIcon name="chevL" :size="16" />
            </button>
            <button class="shot-nav next" aria-label="Следующий скриншот" @click.stop="step(1)" @pointerdown.stop @pointerup.stop>
                <AppIcon name="chevR" :size="16" />
            </button>
            <div class="dots">
                <button
                    v-for="position in total"
                    :key="position"
                    class="dot"
                    :class="{ on: position - 1 === current }"
                    :aria-label="`Скриншот ${position}`"
                    @click.stop="go(position - 1)"
                    @pointerdown.stop
                    @pointerup.stop
                />
            </div>
            <span class="shot-count mono">{{ current + 1 }}/{{ total }}</span>
        </template>
    </div>
</template>