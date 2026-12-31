<script setup lang="ts">
import { computed, watch } from 'vue';
import AppIcon from './AppIcon.vue';
import MarkdownText from './MarkdownText.vue';
import { openUrl } from '../api/commands';
import { dateFmt, fmtSize, fmtSpeed } from '../api/format';
import { useSystemStore } from '../stores/system';

const props = defineProps<{ open: boolean }>();
const emit = defineEmits<{ (e: 'close'): void }>();

const system = useSystemStore();

const info = computed(() => system.update);
const progress = computed(() => system.updateProgress);
const percent = computed(() => Math.max(0, Math.min(100, progress.value?.percent ?? 0)));

watch(
    () => props.open,
    (value) => {
        if (value && !system.update) void system.checkUpdate();
    }
);
</script>

<template>
    <div class="overlay" :class="{ open }">
        <div class="ov-bg" @click="emit('close')"></div>
        <div class="modal" role="dialog" aria-modal="true" aria-label="Обновление лаунчера">
            <div class="modal-head">
                <AppIcon name="zap" :size="19" />
                <h3>Обновление ForgeAddons</h3>
                <button class="icon-btn" aria-label="Закрыть" @click="emit('close')"><AppIcon name="x" /></button>
            </div>

            <div class="modal-body">
                <div class="upd-head">
                    <span class="upd-ver old">Текущая <b>{{ info?.current ?? 'N/A' }}</b></span>
                    <AppIcon name="chevR" :size="16" />
                    <span class="upd-ver">Релиз <b>{{ info?.latest ?? 'N/A' }}</b></span>
                    <span v-if="info?.publishedAt" class="chip-off">{{ dateFmt(info.publishedAt) }}</span>
                </div>

                <p v-if="info && !info.available" class="hint">
                    Установлена последняя версия. Проверка берётся из релизов репозитория Alfa-ao/ForgeAddons.
                </p>

                <template v-if="info?.available">
                    <div v-if="info.assetName" class="set-stat">
                        <span>Установщик: <b class="mono">{{ info.assetName }}</b></span>
                        <span>Размер: <b>{{ fmtSize(info.assetSize) }}</b></span>
                        <span>SHA-256: <b class="mono">{{ info.sha256 ? 'проверяется' : 'не опубликован' }}</b></span>
                    </div>

                    <template v-if="progress">
                        <div class="upd-bar"><i :style="{ width: `${percent}%` }"></i></div>
                        <div class="upd-stat">
                            <span>{{ progress.message ?? 'Загрузка' }}</span>
                            <span class="mono">{{ Math.floor(percent) }}% · {{ fmtSpeed(progress.speedBps) }}</span>
                        </div>
                    </template>

                    <div class="upd-notes">
                        <MarkdownText v-if="info.notes" :text="info.notes" />
                        <p v-else class="hint">Описание релиза автором не заполнено.</p>
                    </div>

                    <div class="diag-row">
                        <button
                            v-if="!system.installerPath"
                            class="btn btn-primary"
                            :disabled="system.updateBusy || !info.assetUrl"
                            @click="system.downloadUpdate()"
                        >
                            <AppIcon name="download" :size="15" />Скачать установщик
                        </button>
                        <button v-else class="btn btn-primary" @click="system.installUpdate()">
                            <AppIcon name="zap" :size="15" />Установить и перезапустить
                        </button>
                        <button v-if="system.updateBusy" class="btn btn-ghost" @click="system.cancelUpdate()">
                            <AppIcon name="x" :size="15" />Отменить
                        </button>
                        <button class="btn btn-ghost" @click="openUrl(info.pageUrl)">
                            <AppIcon name="github" :size="15" />Страница релиза
                        </button>
                    </div>
                    <p class="hint">Установка закрывает лаунчер. Аддоны, реестры и настройки сохраняются.</p>
                </template>

                <div class="diag-row">
                    <button class="btn btn-ghost" :disabled="system.updateBusy" @click="system.checkUpdate()">
                        <AppIcon name="sync" :size="15" />Проверить снова
                    </button>
                </div>

                <div v-if="system.error" class="err-line"><AppIcon name="warn" :size="16" /><span>{{ system.error }}</span></div>
            </div>

            <div class="modal-foot mono">Кеш установщиков: %LOCALAPPDATA%\com.alfaao.forgeaddons\updates</div>
        </div>
    </div>
</template>