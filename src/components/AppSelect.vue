<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, ref } from 'vue';
import AppIcon from './AppIcon.vue';

interface SelectOption {
    value: string;
    label: string;
}

const props = withDefaults(
    defineProps<{
        modelValue: string;
        options: SelectOption[];
        ariaLabel?: string;
        variant?: 'field' | 'bare';
    }>(),
    { ariaLabel: 'Выбор значения' }
);

const emit = defineEmits<{ (e: 'update:modelValue', value: string): void }>();

const open = ref(false);
const cursor = ref(0);
const trigger = ref<HTMLButtonElement | null>(null);
const menu = ref<HTMLDivElement | null>(null);
const pos = ref({ top: 0, left: 0, width: 0, up: false });

const current = computed(
    () => props.options.find((option) => option.value === props.modelValue) ?? props.options[0] ?? null
);

function place(): void {
    const node = trigger.value;
    if (!node) return;
    const rect = node.getBoundingClientRect();
    const estimate = Math.min(264, props.options.length * 35 + 14);
    const below = window.innerHeight - rect.bottom - 10;
    const up = below < estimate && rect.top > below;
    const width = Math.max(rect.width, 190);
    const left = Math.min(Math.max(8, rect.left), Math.max(8, window.innerWidth - width - 8));
    pos.value = { top: up ? Math.max(8, rect.top - estimate - 6) : rect.bottom + 6, left, width, up };
}

function onOutside(event: MouseEvent): void {
    const target = event.target as Node | null;
    if (!target) return;
    if (menu.value?.contains(target) || trigger.value?.contains(target)) return;
    close();
}

function onScroll(event: Event): void {
    const target = event.target as Node | null;
    if (target && menu.value?.contains(target)) return;
    close();
}

function onResize(): void {
    close();
}

function bind(): void {
    document.addEventListener('mousedown', onOutside);
    window.addEventListener('scroll', onScroll, true);
    window.addEventListener('resize', onResize);
}

function unbind(): void {
    document.removeEventListener('mousedown', onOutside);
    window.removeEventListener('scroll', onScroll, true);
    window.removeEventListener('resize', onResize);
}

function close(focusBack = false): void {
    if (!open.value) return;
    open.value = false;
    unbind();
    if (focusBack) trigger.value?.focus();
}

async function openMenu(): Promise<void> {
    if (open.value) return;
    cursor.value = Math.max(0, props.options.findIndex((option) => option.value === props.modelValue));
    open.value = true;
    place();
    bind();
    await nextTick();
    const node = menu.value;
    if (!node) return;
    if (pos.value.up) {
        const rect = trigger.value?.getBoundingClientRect();
        if (rect) pos.value.top = Math.max(8, rect.top - node.offsetHeight - 6);
    }
    node.focus();
    reveal();
}

function reveal(): void {
    menu.value
        ?.querySelector<HTMLElement>(`[data-index="${cursor.value}"]`)
        ?.scrollIntoView({ block: 'nearest' });
}

function pick(index: number): void {
    const option = props.options[index];
    if (option) emit('update:modelValue', option.value);
    close(true);
}

function onMenuKey(event: KeyboardEvent): void {
    const last = props.options.length - 1;
    switch (event.key) {
        case 'ArrowDown':
            event.preventDefault();
            cursor.value = Math.min(last, cursor.value + 1);
            break;
        case 'ArrowUp':
            event.preventDefault();
            cursor.value = Math.max(0, cursor.value - 1);
            break;
        case 'Home':
            event.preventDefault();
            cursor.value = 0;
            break;
        case 'End':
            event.preventDefault();
            cursor.value = last;
            break;
        case 'Enter':
        case ' ':
            event.preventDefault();
            pick(cursor.value);
            return;
        case 'Escape':
            event.preventDefault();
            event.stopPropagation();
            close(true);
            return;
        case 'Tab':
            close();
            return;
        default:
            return;
    }
    reveal();
}

function onTriggerKey(event: KeyboardEvent): void {
    if (event.key === 'ArrowDown' || event.key === 'ArrowUp') {
        event.preventDefault();
        void openMenu();
    }
}

function toggle(): void {
    if (open.value) close(true);
    else void openMenu();
}

onBeforeUnmount(() => unbind());
</script>

<template>
    <button
        ref="trigger"
        type="button"
        class="sel"
        :class="[variant, { open }]"
        :aria-label="ariaLabel"
        aria-haspopup="listbox"
        :aria-expanded="open"
        @click="toggle"
        @keydown="onTriggerKey"
    >
        <span class="sel-value">{{ current?.label ?? '—' }}</span>
        <span class="sel-chev"><AppIcon name="chevD" :size="14" /></span>
    </button>
    <Teleport to="body">
        <div
            v-if="open"
            ref="menu"
            class="sel-menu"
            role="listbox"
            :aria-label="ariaLabel"
            tabindex="-1"
            :style="{ top: `${pos.top}px`, left: `${pos.left}px`, minWidth: `${pos.width}px` }"
            @keydown="onMenuKey"
        >
            <button
                v-for="(option, index) in options"
                :key="option.value"
                type="button"
                class="sel-opt"
                role="option"
                :aria-selected="option.value === modelValue"
                :class="{ on: option.value === modelValue, focus: index === cursor }"
                :data-index="index"
                @mouseenter="cursor = index"
                @click="pick(index)"
            >
                <span class="sel-label">{{ option.label }}</span>
                <AppIcon v-if="option.value === modelValue" name="check" :size="14" />
            </button>
        </div>
    </Teleport>
</template>