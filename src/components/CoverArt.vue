<script setup lang="ts">
import { computed } from 'vue';

const props = defineProps<{ seed: string }>();

let serial = 0;

function hash(text: string): number {
    let value = 2166136261;
    for (let index = 0; index < text.length; index += 1) {
        value ^= text.charCodeAt(index);
        value = Math.imul(value, 16777619);
    }
    return Math.abs(value);
}

const PALETTE = [
    ['#ff7a2f', '#ffb347'],
    ['#4c8dff', '#8fc1ff'],
    ['#a78bfa', '#d4c5ff'],
    ['#39c5cf', '#7ff0f6'],
    ['#3fd68f', '#a9f5cd'],
    ['#e5484d', '#ff9a9e']
];

const uid = `cover-${(serial += 1)}-${hash(props.seed) % 9973}`;
const code = computed(() => hash(props.seed));
const pair = computed(() => PALETTE[code.value % PALETTE.length]);
const second = computed(() => PALETTE[(code.value >> 3) % PALETTE.length]);

const monogram = computed(() => {
    const letters = props.seed.replace(/[^A-Za-zА-Яа-я0-9]/g, '');
    return (letters.slice(0, 2) || 'AO').toUpperCase();
});

const caption = computed(() => {
    const clean = props.seed.trim();
    return clean.length > 34 ? `${clean.slice(0, 33)}…` : clean;
});

const rings = computed(() => [0, 1, 2].map((index) => 38 + ((code.value >> (index * 2)) % 5) * 14 + index * 26));

const sparks = computed(() =>
    Array.from({ length: 16 }, (_, index) => ({
        x: ((code.value >> (index % 12)) % 300) + 10,
        y: ((code.value >> ((index + 3) % 12)) % 150) + 8,
        r: 0.8 + ((code.value >> (index % 7)) % 3) * 0.5,
        o: 0.2 + ((index % 4) * 0.16)
    }))
);
</script>

<template>
    <svg viewBox="0 0 320 180" preserveAspectRatio="xMidYMid slice" aria-hidden="true">
        <defs>
            <linearGradient :id="`${uid}-bg`" x1="0" y1="0" x2="1" y2="1">
                <stop offset="0" stop-color="#0d1117" />
                <stop offset="0.55" :stop-color="pair[0]" stop-opacity="0.22" />
                <stop offset="1" :stop-color="second[0]" stop-opacity="0.3" />
            </linearGradient>
            <radialGradient :id="`${uid}-glow`" cx="0.7" cy="0.25" r="0.75">
                <stop offset="0" :stop-color="pair[1]" stop-opacity="0.55" />
                <stop offset="1" stop-color="#000" stop-opacity="0" />
            </radialGradient>
            <linearGradient :id="`${uid}-mono`" x1="0" y1="0" x2="1" y2="1">
                <stop offset="0" :stop-color="pair[1]" />
                <stop offset="1" :stop-color="second[1]" />
            </linearGradient>
        </defs>
        <rect width="320" height="180" fill="#080a0e" />
        <rect width="320" height="180" :fill="`url(#${uid}-bg)`" />
        <rect width="320" height="180" :fill="`url(#${uid}-glow)`" />
        <g stroke="#ffffff" stroke-opacity="0.05">
            <path v-for="index in 9" :key="`v${index}`" :d="`M${index * 32} 0V180`" />
            <path v-for="index in 5" :key="`h${index}`" :d="`M0 ${index * 32}H320`" />
        </g>
        <g fill="none" :stroke="pair[1]" stroke-opacity="0.35">
            <circle v-for="(radius, index) in rings" :key="`r${index}`" cx="248" cy="46" :r="radius" />
        </g>
        <g :fill="second[1]">
            <circle v-for="(spark, index) in sparks" :key="`s${index}`" :cx="spark.x" :cy="spark.y" :r="spark.r" :opacity="spark.o" />
        </g>
        <path d="M0 150 Q80 118 160 146 T320 128V180H0Z" fill="#05070a" fill-opacity="0.72" />
        <text
            x="20"
            y="128"
            font-family="Unbounded, Manrope, sans-serif"
            font-size="54"
            font-weight="700"
            :fill="`url(#${uid}-mono)`"
            opacity="0.92"
        >
            {{ monogram }}
        </text>
        <text x="22" y="152" font-family="'JetBrains Mono', monospace" font-size="10" fill="#9aa5b1" opacity="0.75">
            {{ caption }}
        </text>
    </svg>
</template>