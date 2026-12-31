<script setup lang="ts">
import { computed, ref, watch } from 'vue';
import AppIcon from './AppIcon.vue';
import { openUrl } from '../api/commands';
import { useAuthStore } from '../stores/auth';

defineProps<{ open: boolean; oauthConfigured: boolean }>();
const emit = defineEmits<{ (e: 'close'): void }>();

const store = useAuthStore();
const tab = ref<'device' | 'pat'>('device');
const token = ref('');
const copied = ref(false);

watch(
    () => store.state.authorized,
    (value) => {
        if (value) emit('close');
    }
);

const timeLeft = computed(() => {
    const total = store.secondsLeft;
    const min = Math.floor(total / 60);
    const sec = total % 60;
    return `${min}:${String(sec).padStart(2, '0')}`;
});

async function copyCode(): Promise<void> {
    if (!store.device) return;
    try {
        await navigator.clipboard.writeText(store.device.userCode);
        copied.value = true;
        window.setTimeout(() => (copied.value = false), 1600);
    } catch {
        copied.value = false;
    }
}

async function openVerification(): Promise<void> {
    await openUrl(store.device?.verificationUri ?? 'https://github.com/login/device');
}

async function openTokenSettings(): Promise<void> {
    await openUrl('https://github.com/settings/tokens/new?scopes=read:user&description=ForgeAddons');
}

async function submitPat(): Promise<void> {
    await store.loginPat(token.value);
    if (!store.error) {
        token.value = '';
        emit('close');
    }
}

async function close(): Promise<void> {
    if (store.device) await store.cancelDevice();
    emit('close');
}
</script>

<template>
    <div class="overlay" :class="{ open }">
        <div class="ov-bg" @click="close"></div>
        <div class="modal" role="dialog" aria-modal="true" aria-label="Авторизация GitHub">
            <div class="modal-head">
                <AppIcon name="github" :size="20" />
                <h3>Вход через GitHub</h3>
                <button class="icon-btn" aria-label="Закрыть" @click="close"><AppIcon name="x" /></button>
            </div>

            <div class="modal-body">
                <div class="tabs">
                    <button :class="{ on: tab === 'device' }" @click="tab = 'device'">Код устройства</button>
                    <button :class="{ on: tab === 'pat' }" @click="tab = 'pat'">Токен доступа</button>
                </div>

                <template v-if="tab === 'device'">
                    <p class="hint">
                        Лаунчер показывает код, страница GitHub принимает его и подтверждает доступ.
                        Секрет приложения не используется, токен хранится в диспетчере учётных данных Windows.
                    </p>

                    <template v-if="store.device">
                        <div class="code-box">
                            <b>{{ store.device.userCode }}</b>
                            <button class="btn btn-ghost" @click="copyCode">
                                <AppIcon :name="copied ? 'check' : 'box'" :size="15" />
                                {{ copied ? 'Скопировано' : 'Копировать' }}
                            </button>
                        </div>
                        <div class="code-meta">
                            <span>Ожидание подтверждения · {{ timeLeft }}</span>
                            <button class="link-btn" @click="openVerification">Открыть github.com/login/device</button>
                        </div>
                        <button class="btn btn-ghost" @click="store.cancelDevice()">Отменить ожидание</button>
                    </template>

                    <template v-else>
                        <p v-if="!oauthConfigured" class="hint">
                            Client ID приложения не задан в конфигурации. Доступен вход по токену доступа.
                        </p>
                        <button class="btn btn-primary" :disabled="!oauthConfigured || store.busy" @click="store.startDevice()">
                            <AppIcon name="github" :size="16" />
                            Получить код
                        </button>
                    </template>
                </template>

                <template v-else>
                    <div class="field">
                        <label for="pat">Персональный токен доступа</label>
                        <input id="pat" v-model="token" type="password" placeholder="github_pat_…" autocomplete="off" spellcheck="false" />
                    </div>
                    <p class="hint">
                        Достаточно прав чтения профиля. Токен проверяется запросом к API и сохраняется локально.
                        <button class="link-btn" @click="openTokenSettings">Создать токен на GitHub</button>
                    </p>
                    <button class="btn btn-primary" :disabled="store.busy || token.trim().length === 0" @click="submitPat">
                        <AppIcon name="check" :size="16" />
                        Войти
                    </button>
                </template>

                <div v-if="store.error" class="err-line">
                    <AppIcon name="warn" :size="16" />
                    <span>{{ store.error }}</span>
                </div>
            </div>

            <div class="modal-foot mono">
                Лимит API: {{ store.status?.rate.known ? `${store.status.rate.remaining} / ${store.status.rate.limit}` : 'нет данных' }}
                · кеш: {{ store.status?.cache.entries ?? 0 }} записей
            </div>
        </div>
    </div>
</template>