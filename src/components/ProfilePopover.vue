<script setup lang="ts">
import { onBeforeUnmount, onMounted } from 'vue';
import AppIcon from './AppIcon.vue';
import type { AuthState } from '../api/types';

const props = defineProps<{
    open: boolean;
    anchor: { top: number; right: number };
    auth: AuthState;
    rateLabel: string;
}>();

const emit = defineEmits<{
    (e: 'close'): void;
    (e: 'login'): void;
    (e: 'logout'): void;
    (e: 'profile'): void;
}>();

function onPointer(event: MouseEvent): void {
    if (!props.open) return;
    const target = event.target as HTMLElement | null;
    if (target?.closest('.popover') || target?.closest('.avatar')) return;
    emit('close');
}

function onKey(event: KeyboardEvent): void {
    if (props.open && event.key === 'Escape') emit('close');
}

onMounted(() => {
    document.addEventListener('mousedown', onPointer);
    document.addEventListener('keydown', onKey);
});

onBeforeUnmount(() => {
    document.removeEventListener('mousedown', onPointer);
    document.removeEventListener('keydown', onKey);
});
</script>

<template>
    <div class="popover" :class="{ open }" :style="{ top: `${anchor.top}px`, right: `${anchor.right}px` }">
        <div class="pop-head">
            <img v-if="auth.avatarUrl" :src="auth.avatarUrl" alt="" />
            <div>
                <b>{{ auth.login ?? 'Гость' }}</b>
                <small>
                    <i class="dot" :class="auth.authorized ? 'ok' : 'idle'"></i>
                    {{ auth.authorized ? rateLabel : 'Вход не выполнен' }}
                </small>
            </div>
        </div>

        <button v-if="!auth.authorized" class="pop-item" @click="emit('login')">
            <AppIcon name="github" :size="15" />
            Войти через GitHub
        </button>
        <button v-if="auth.authorized" class="pop-item" @click="emit('profile')">
            <AppIcon name="ext" :size="15" />
            Профиль на GitHub
        </button>
        <button v-if="auth.authorized" class="pop-item danger" @click="emit('logout')">
            <AppIcon name="x" :size="15" />
            Выйти
        </button>
    </div>
</template>