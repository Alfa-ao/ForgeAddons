<script setup lang="ts">
import { onBeforeUnmount, ref } from 'vue';
import AppIcon from './AppIcon.vue';

const props = defineProps<{ active: boolean }>();
const wrap = ref<HTMLElement | null>(null);
const show = ref(false);
const pos = ref({ top: 0, left: 0, up: true });

function place(): void {
    const node = wrap.value;
    if (!node) return;
    const rect = node.getBoundingClientRect();
    const up = rect.top > 46;
    pos.value = {
        top: up ? rect.top - 9 : rect.bottom + 9,
        left: Math.min(Math.max(rect.left + rect.width / 2, 92), window.innerWidth - 92),
        up
    };
}

function hide(): void {
    show.value = false;
    window.removeEventListener('scroll', hide, true);
    window.removeEventListener('resize', hide);
}

function reveal(): void {
    if (!props.active) return;
    place();
    show.value = true;
    window.addEventListener('scroll', hide, true);
    window.addEventListener('resize', hide);
}

onBeforeUnmount(hide);
</script>

<template>
    <span ref="wrap" class="gtip" :class="{ guard: active }" @pointerenter="reveal" @pointerleave="hide">
        <slot />
        <Teleport to="body">
            <Transition name="gtip-pop">
                <span
                    v-if="show && active"
                    class="gtip-bubble"
                    :class="{ up: pos.up }"
                    :style="{ top: `${pos.top}px`, left: `${pos.left}px` }"
                    role="tooltip"
                >
                    <AppIcon name="warn" :size="12" />
                    Игра запущена
                </span>
            </Transition>
        </Teleport>
    </span>
</template>