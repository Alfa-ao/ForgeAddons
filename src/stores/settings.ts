import { defineStore } from 'pinia';
import { ref } from 'vue';
import { getAppInfo, getSettings, saveSettings, setGamePath } from '../api/commands';
import type { Accent, AppInfo, Settings } from '../api/types';
import { setIntroMuted, setIntroVolume, startIntroMusic } from '../api/intro';

const ACCENTS: Record<Accent, { a: string; b: string; soft: string; ink: string }> = {
    rust: { a: '#ff7a2f', b: '#ffb347', soft: 'rgba(255,122,47,.16)', ink: '#1a0e05' },
    astral: { a: '#a78bfa', b: '#d4c5ff', soft: 'rgba(167,139,250,.16)', ink: '#17102b' },
    liga: { a: '#4c8dff', b: '#8fc1ff', soft: 'rgba(76,141,255,.16)', ink: '#0a1428' },
    empire: { a: '#e5484d', b: '#ff9a9e', soft: 'rgba(229,72,77,.16)', ink: '#2b0a0c' }
};

export const ACCENT_LIST: { key: Accent; label: string; from: string; to: string }[] = [
    { key: 'rust', label: 'Ржавый', from: '#ff7a2f', to: '#ffb347' },
    { key: 'astral', label: 'Астрал', from: '#a78bfa', to: '#d4c5ff' },
    { key: 'liga', label: 'Лига', from: '#4c8dff', to: '#8fc1ff' },
    { key: 'empire', label: 'Империя', from: '#e5484d', to: '#ff9a9e' }
];

function applyAccent(accent: Accent): void {
    const set = ACCENTS[accent] ?? ACCENTS.liga;
    const root = document.documentElement;
    root.style.setProperty('--acc', set.a);
    root.style.setProperty('--acc2', set.b);
    root.style.setProperty('--acc-soft', set.soft);
    root.style.setProperty('--acc-ink', set.ink);
}

function applyAnim(on: boolean): void {
    document.body.classList.toggle('no-anim', !on);
}

export const useSettingsStore = defineStore('settings', () => {
    const info = ref<AppInfo | null>(null);
    const settings = ref<Settings | null>(null);
    const soundOn = ref(false);
    const ready = ref(false);
    const error = ref<string | null>(null);

    // звук живёт отдельным состоянием сессии, оформление и громкость идут из настроек
    function reflect(): void {
        if (!settings.value) return;
        applyAccent(settings.value.accent);
        applyAnim(settings.value.anim);
        setIntroVolume(settings.value.musicVolume / 100);
    }

    async function load(): Promise<void> {
        try {
            settings.value = await getSettings();
            info.value = await getAppInfo();
            soundOn.value = settings.value.musicOn;
            reflect();
            setIntroMuted(!soundOn.value);
            ready.value = true;
        } catch (e) {
            error.value = String(e);
        }
    }

    async function patch(part: Partial<Settings>): Promise<void> {
        try {
            settings.value = await saveSettings(part);
            reflect();
            error.value = null;
        } catch (e) {
            error.value = String(e);
        }
    }

    // одноразовое вступление: флаг и автостарт гасятся на диске, текущая сессия доигрывает
    async function consumeIntro(): Promise<void> {
        try {
            settings.value = await saveSettings({ introMusic: false, musicOn: false });
            reflect();
            error.value = null;
        } catch (e) {
            error.value = String(e);
        }
    }

    async function setSound(on: boolean): Promise<void> {
        soundOn.value = on;
        setIntroMuted(!on);
        if (on) startIntroMusic();
        await patch({ musicOn: on });
    }

    async function reset(): Promise<void> {
        await patch({
            autoCheck: true,
            anim: true,
            accent: 'liga',
            musicVolume: 5,
            toastInMs: 260,
            toastHoldMs: 5200,
            toastOutMs: 320
        });
        await setSound(true);
    }

    async function chooseGamePath(path: string): Promise<void> {
        info.value = await setGamePath(path);
        settings.value = await getSettings();
    }

    return { info, settings, soundOn, ready, error, load, patch, consumeIntro, setSound, reset, chooseGamePath };
});