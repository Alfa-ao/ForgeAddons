<script setup lang="ts">
const embers: Record<string, string>[] = Array.from({ length: 14 }, () => {
    const size = 3 + Math.random() * 3.5;
    const duration = 13 + Math.random() * 14;
    return {
        left: `${(Math.random() * 100).toFixed(1)}%`,
        width: `${size.toFixed(1)}px`,
        height: `${size.toFixed(1)}px`,
        animationDuration: `${duration.toFixed(1)}s`,
        animationDelay: `-${(Math.random() * duration).toFixed(1)}s`,
        '--sway': `${(Math.random() * 120 - 60).toFixed(0)}px`
    };
});
</script>

<template>
    <div class="bgfx">
        <div class="glow g1"></div>
        <div class="glow g2"></div>
        <div class="embers">
            <span v-for="(ember, index) in embers" :key="index" :style="ember"></span>
        </div>
    </div>
    <div class="grain"></div>
</template>
