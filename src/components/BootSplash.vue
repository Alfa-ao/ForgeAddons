<script setup lang="ts">
withDefaults(defineProps<{ held?: boolean; label?: string; update?: string | null }>(), {
    held: false,
    label: 'Загрузка',
    update: null
});
</script>

<template>
    <div class="boot" role="status" aria-label="Загрузка ForgeAddons">
        <div class="boot-stage">
            <div class="boot-ring r1"><i></i></div>
            <div class="boot-ring r2"><i></i></div>
            <div class="boot-ring r3"><i></i></div>
            <div class="boot-orb">
                <i class="flame f1"></i>
                <i class="flame f2"></i>
                <i class="flame f3"></i>
                <i class="flame f4"></i>
                <i class="core"></i>
            </div>
        </div>
        <div class="boot-title">ForgeAddons</div>
        <div class="boot-sub">{{ label }}<span class="boot-dots"><i>.</i><i>.</i><i>.</i></span></div>
        <div v-if="update" class="boot-update">
            <i class="boot-update-dot"></i>
            <span>Вышло обновление лаунчера <b>{{ update }}</b></span>
        </div>
        <div v-if="held" class="boot-hint">Заставка удержана · <b>F9</b> — продолжить</div>
    </div>
</template>