<script setup lang="ts">
import { computed, ref, watch } from 'vue';
import AppIcon from './AppIcon.vue';
import { fmtSize } from '../api/format';
import { ACCENT_LIST, useSettingsStore } from '../stores/settings';
import { useAuthStore } from '../stores/auth';
import { useCatalogStore } from '../stores/catalog';
import { useInstalledStore } from '../stores/installed';
import { useSystemStore } from '../stores/system';
import { useUiStore } from '../stores/ui';
import { useTasksStore } from '../stores/tasks';
import { setIntroVolume } from '../api/intro';
import type { Accent } from '../api/types';

defineProps<{ open: boolean }>();
const emit = defineEmits<{ (e: 'close'): void }>();

const store = useSettingsStore();
const auth = useAuthStore();
const catalog = useCatalogStore();
const installed = useInstalledStore();
const system = useSystemStore();
const ui = useUiStore();
const tasks = useTasksStore();
const toastDraft = ref({ in: 260, hold: 5200, out: 320 });
const volumeDraft = ref(5);
watch(
    () => store.settings,
    (value) => {
        if (!value) return;
        toastDraft.value = { in: value.toastInMs, hold: value.toastHoldMs, out: value.toastOutMs };
        volumeDraft.value = value.musicVolume;
    },
    { immediate: true, deep: true }
);
async function applyToast(): Promise<void> {
    await store.patch({
        toastInMs: toastDraft.value.in,
        toastHoldMs: toastDraft.value.hold,
        toastOutMs: toastDraft.value.out
    });
}
function previewToast(): void {
    tasks.push('success', 'Пример уведомления с текущими настройками');
}

function onVolumeInput(): void {
    setIntroVolume(volumeDraft.value / 100);
}
async function applyVolume(): Promise<void> {
    setIntroVolume(volumeDraft.value / 100);
    await store.patch({ musicVolume: volumeDraft.value });
}

const settings = computed(() => store.settings);
/* const gamePath = computed(() => installed.status?.root ?? settings.value?.gamePath ?? ''); */
const version = computed(() => store.info?.version ?? '1.0.0');
const cacheEntries = computed(() => auth.status?.cache.entries ?? 0);
const cacheBytes = computed(() => auth.status?.cache.bytes ?? 0);
const updateLabel = computed(() => {
    const info = system.update;
    if (!info) return 'Проверить обновления';
    return info.available ? `Доступна ${info.latest}` : 'Обновлений нет';
});

async function toggle(key: 'autoCheck' | 'anim'): Promise<void> {
    if (!settings.value) return;
    await store.patch({ [key]: !settings.value[key] } as Partial<{ autoCheck: boolean; anim: boolean }>);
}

async function pickAccent(accent: Accent): Promise<void> {
    await store.patch({ accent });
}

async function clearCache(): Promise<void> {
    await auth.clearCache();
    await catalog.reload();
}

async function openLogs(): Promise<void> {
    emit('close');
    ui.logsOpen = true;
    await system.refreshLogs();
}

async function openUpdate(): Promise<void> {
    emit('close');
    ui.updateOpen = true;
    await system.checkUpdate();
}
</script>

<template>
    <div class="overlay" :class="{ open }">
        <div class="ov-bg" @click="emit('close')"></div>
        <div class="modal" role="dialog" aria-modal="true" aria-label="Настройки">
            <div class="modal-head">
                <AppIcon name="gear" :size="19" />
                <h3>Настройки</h3>
                <button class="icon-btn" aria-label="Закрыть" @click="emit('close')"><AppIcon name="x" /></button>
            </div>

            <div class="modal-body">
                <div class="set-row">
                    <div>
                        <b>Проверять обновления при запуске</b>
                        <small>Синхронизация каталога после старта и проверка релизов лаунчера</small>
                    </div>
                    <button
                        class="switch"
                        :class="{ on: settings?.autoCheck }"
                        role="switch"
                        :aria-checked="Boolean(settings?.autoCheck)"
                        aria-label="Проверка обновлений"
                        @click="toggle('autoCheck')"
                    >
                        <span class="knob"></span>
                    </button>
                </div>

                <div class="set-row">
                    <div>
                        <b>Анимации интерфейса</b>
                        <small>Частицы, плавные переходы, свечения и появление карточек</small>
                    </div>
                    <button
                        class="switch"
                        :class="{ on: settings?.anim }"
                        role="switch"
                        :aria-checked="Boolean(settings?.anim)"
                        aria-label="Анимации"
                        @click="toggle('anim')"
                    >
                        <span class="knob"></span>
                    </button>
                </div>

                <div class="set-col">
                    <b>Акцент оформления</b>
                    <div class="acc-row">
                        <button
                            v-for="accent in ACCENT_LIST"
                            :key="accent.key"
                            class="acc-btn"
                            :class="{ on: settings?.accent === accent.key }"
                            @click="pickAccent(accent.key)"
                        >
                            <i class="acc-sw" :style="{ background: `linear-gradient(135deg,${accent.from},${accent.to})` }"></i>
                            <span>{{ accent.label }}</span>
                        </button>
                    </div>
                </div>
                
                <div class="set-col">
                    <b>Уведомления</b>
                    <div class="toast-tune">
                        <label>
                            <span class="tt-head">Плавное появление <b>{{ toastDraft.in }} мс</b></span>
                            <input v-model.number="toastDraft.in" type="range" min="0" max="1200" step="20" @change="applyToast" />
                        </label>
                        <label>
                            <span class="tt-head">Выдержка на экране <b>{{ (toastDraft.hold / 1000).toFixed(1) }} с</b></span>
                            <input v-model.number="toastDraft.hold" type="range" min="1000" max="20000" step="200" @change="applyToast" />
                        </label>
                        <label>
                            <span class="tt-head">Плавное исчезание <b>{{ toastDraft.out }} мс</b></span>
                            <input v-model.number="toastDraft.out" type="range" min="0" max="1200" step="20" @change="applyToast" />
                        </label>
                    </div>
                    <button class="btn btn-ghost btn-slim" @click="previewToast">
                        <AppIcon name="info" :size="14" />Показать пример
                    </button>
                </div>
                
                <div class="set-col">
                    <b>Фоновая музыка</b>
                    <div class="sound-row">
                        <input
                            v-model.number="volumeDraft"
                            type="range"
                            min="0"
                            max="100"
                            step="1"
                            aria-label="Громкость фоновой музыки"
                            :disabled="!store.soundOn"
                            @input="onVolumeInput"
                            @change="applyVolume"
                        />
                        <span class="sound-val mono">{{ volumeDraft }}%</span>
                        <button
                            class="icon-btn sound-btn"
                            :class="{ on: store.soundOn }"
                            :aria-pressed="store.soundOn"
                            :title="store.soundOn ? 'Выключить фоновую музыку' : 'Включить фоновую музыку'"
                            :aria-label="store.soundOn ? 'Выключить фоновую музыку' : 'Включить фоновую музыку'"
                            @click="store.setSound(!store.soundOn)"
                        >
                            <AppIcon :name="store.soundOn ? 'sound' : 'soundOff'" :size="18" />
                        </button>
                    </div>
                    <!-- <small class="set-note">Трек intro.mp3 идёт по кругу с плавным стыком. Выбор сохраняется в settings.json и действует при следующем запуске.</small> -->
                </div>

                <div class="set-col">
                    <b>Папка клиента игры</b>
                    <div class="set-stat">
                        <span>Аддоны: <b class="mono">{{ installed.status?.addons ?? 'N/A' }}</b></span>
                        <span>Хранилище: <b class="mono">{{ installed.status?.forgeStore ?? 'N/A' }}</b></span>
                        <span>API: <b class="mono">{{ installed.status?.apiVersion ?? 'N/A' }}</b></span>
                    </div>
                </div>

                <div class="set-col">
                    <b>Диагностика и обновления</b>
                    <div class="diag-row">
                        <button class="btn btn-ghost" @click="openLogs">
                            <AppIcon name="info" :size="15" />Журнал работы
                        </button>
                        <button class="btn btn-ghost" :disabled="system.updateBusy" @click="openUpdate">
                            <AppIcon name="zap" :size="15" />{{ updateLabel }}
                        </button>
                    </div>
                    <div class="set-stat">
                        <span>Версия: <b class="mono">{{ version }}</b></span>
                        <span>Кеш: <b>{{ cacheEntries }} записей · {{ fmtSize(cacheBytes) }}</b></span>
                    </div>
                </div>

                <div class="set-danger">
                    <div class="row">
                        <button class="btn btn-ghost" @click="clearCache">
                            <AppIcon name="trash" :size="15" />Очистить кеш загрузок
                        </button>
                        <button class="btn btn-ghost" @click="store.reset()">
                            <AppIcon name="sync" :size="15" />Сбросить оформление
                        </button>
                    </div>
                    <small>Установленные аддоны, реестры и резервные копии не затрагиваются.</small>
                </div>

                <div v-if="store.error" class="err-line"><AppIcon name="warn" :size="16" /><span>{{ store.error }}</span></div>
            </div>

            <div class="modal-foot mono">ForgeAddons v{{ version }} · Windows 10/11 · Tauri + Vue</div>
        </div>
    </div>
</template>