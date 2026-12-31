import { defineStore } from 'pinia';
import { ref } from 'vue';
import {
    authCancelDevice,
    authLoginPat,
    authLogout,
    authStartDevice,
    authState,
    githubClearCache,
    githubStatus
} from '../api/commands';
import { onAuthChanged, onAuthDevice, onAuthFailed } from '../api/events';
import type { AuthDeviceCode, AuthState, GithubStatus } from '../api/types';

const EMPTY: AuthState = {
    authorized: false,
    login: null,
    avatarUrl: null,
    scope: null,
    kind: null,
    expiresAt: null
};

export const useAuthStore = defineStore('auth', () => {
    const state = ref<AuthState>({ ...EMPTY });
    const device = ref<AuthDeviceCode | null>(null);
    const status = ref<GithubStatus | null>(null);
    const busy = ref(false);
    const error = ref<string | null>(null);
    const secondsLeft = ref(0);

    let bound = false;
    let ticker: number | undefined;

    function stopTicker(): void {
        if (ticker !== undefined) {
            window.clearInterval(ticker);
            ticker = undefined;
        }
    }

    function startTicker(): void {
        stopTicker();
        secondsLeft.value = device.value?.expiresIn ?? 0;
        ticker = window.setInterval(() => {
            secondsLeft.value = Math.max(0, secondsLeft.value - 1);
            if (secondsLeft.value === 0) stopTicker();
        }, 1000);
    }

    async function refreshStatus(): Promise<void> {
        try {
            status.value = await githubStatus();
        } catch {
            status.value = null;
        }
    }

    async function init(): Promise<void> {
        if (bound) return;
        bound = true;
        state.value = await authState();
        await refreshStatus();

        await onAuthDevice((payload) => {
            device.value = payload;
            startTicker();
        });
        await onAuthChanged(async (payload) => {
            state.value = payload;
            device.value = null;
            busy.value = false;
            error.value = null;
            stopTicker();
            await refreshStatus();
        });
        await onAuthFailed(async (message) => {
            error.value = message;
            busy.value = false;
            device.value = null;
            stopTicker();
            await refreshStatus();
        });
    }

    async function loginPat(token: string): Promise<void> {
        busy.value = true;
        error.value = null;
        try {
            state.value = await authLoginPat(token);
            await refreshStatus();
        } catch (e) {
            error.value = String(e);
        } finally {
            busy.value = false;
        }
    }

    async function startDevice(): Promise<void> {
        busy.value = true;
        error.value = null;
        try {
            device.value = await authStartDevice();
            startTicker();
        } catch (e) {
            error.value = String(e);
            busy.value = false;
        }
    }

    async function cancelDevice(): Promise<void> {
        await authCancelDevice();
        device.value = null;
        busy.value = false;
        stopTicker();
    }

    async function logout(): Promise<void> {
        state.value = await authLogout();
        device.value = null;
        await refreshStatus();
    }

    async function clearCache(): Promise<void> {
        await githubClearCache();
        await refreshStatus();
    }

    return {
        state,
        device,
        status,
        busy,
        error,
        secondsLeft,
        init,
        refreshStatus,
        loginPat,
        startDevice,
        cancelDevice,
        logout,
        clearCache
    };
});