import { defineStore } from 'pinia';
import { computed, ref } from 'vue';
import {
    addonInstall,
    addonRemove,
    addonRestore,
    addonUpdate,
    depsFix,
    packagesGc,
    taskCancel
} from '../api/commands';
import { onTaskDone, onTaskProgress, onToast } from '../api/events';
import { useInstalledStore } from './installed';
import { useSettingsStore } from './settings';
import type { TaskProgress, ToastPayload } from '../api/types';

export interface ToastItem {
    id: number;
    kind: ToastPayload['kind'];
    text: string;
    action?: { label: string; run: () => void };
}

const KIND_TEXT: Record<string, string> = {
    install: 'Установка',
    update: 'Обновление',
    remove: 'Удаление',
    fix: 'Доустановка зависимостей',
    toggle: 'Переключение'
};

export const useTasksStore = defineStore('tasks', () => {
    const progress = ref<Record<string, TaskProgress>>({});
    const busy = ref(false);
    const error = ref<string | null>(null);
    const toasts = ref<ToastItem[]>([]);

    let bound = false;
    let counter = 0;

    const active = computed<TaskProgress[]>(() => Object.values(progress.value));
    const activeCount = computed(() => active.value.length);
    const speedBps = computed(() => active.value.reduce((sum, item) => sum + (item.speedBps || 0), 0));
    const headLabel = computed(() => {
        const first = active.value[0];
        if (!first) return null;
        const kind = KIND_TEXT[first.kind] ?? 'Операция';
        const step = first.stepTotal > 1 ? ` (${first.stepIndex + 1}/${first.stepTotal})` : '';
        return `${kind}: ${first.stepLabel}${step}`;
    });

    function dismiss(id: number): void {
        toasts.value = toasts.value.filter((item) => item.id !== id);
    }

    function push(kind: ToastPayload['kind'], text: string, action?: ToastItem['action']): void {
        counter += 1;
        const id = counter;
        const next = [...toasts.value, { id, kind, text, action }];
        toasts.value = next.length > 5 ? next.slice(next.length - 5) : next;
        const hold = useSettingsStore().settings?.toastHoldMs ?? 5200;
        window.setTimeout(() => dismiss(id), action ? hold + 6000 : hold);
    }

    async function init(): Promise<void> {
        if (bound) return;
        bound = true;
        await onTaskProgress((payload) => {
            progress.value = { ...progress.value, [payload.addonId.toLowerCase()]: payload };
            busy.value = true;
        });
        await onTaskDone(async (payload) => {
            const next = { ...progress.value };
            delete next[payload.addonId.toLowerCase()];
            progress.value = next;
            busy.value = Object.keys(next).length > 0;
            
            if (payload.state === 'failed' || payload.state === 'cancelled') {
                const label = KIND_TEXT[payload.kind] ?? 'Операция';
                push(payload.state === 'cancelled' ? 'warn' : 'error', `${label}: ${payload.error ?? 'прервано'}`);
            }
            
            await useInstalledStore().refresh();
        });
        await onToast((payload) => push(payload.kind, payload.text));
    }

    function taskOf(key: string | null | undefined): TaskProgress | null {
        if (!key) return null;
        return progress.value[key.toLowerCase()] ?? null;
    }

    async function run(action: () => Promise<unknown>, successText: string, skipErrorToast = false): Promise<void> {
        error.value = null;
        busy.value = true;
        try {
            await action();
            push('success', successText);
            await useInstalledStore().refresh();
        } catch (e) {
            error.value = String(e);
            if (!skipErrorToast) {
                push('error', String(e));
            }
        } finally {
            busy.value = Object.keys(progress.value).length > 0;
        }
    }

    async function install(id: string, version?: string, label?: string): Promise<void> {
        await run(() => addonInstall(id, version), `${label ?? id}: установка завершена`, true);
    }
    async function update(id: string, label?: string): Promise<void> {
        await run(() => addonUpdate(id), `${label ?? id}: обновлено`, true);
    }
    
    async function fix(folder: string, label?: string): Promise<void> {
        await run(() => depsFix(folder), `${label ?? folder}: зависимости установлены`, true);
    }

    async function remove(folder: string, label?: string): Promise<void> {
        error.value = null;
        busy.value = true;
        try {
            const summary = await addonRemove(folder);
            await useInstalledStore().refresh();
            const token = summary.trashToken;
            push('info', `${label ?? folder}: удалён`, token ? { label: 'Отменить', run: () => void restore(token) } : undefined);
        } catch (e) {
            error.value = String(e);
            push('error', String(e));
        } finally {
            busy.value = Object.keys(progress.value).length > 0;
        }
    }

    async function restore(token: string): Promise<void> {
        await run(() => addonRestore(token), 'Аддон восстановлен');
    }

    async function gc(): Promise<void> {
        await run(() => packagesGc(), 'Неиспользуемые зависимости удалены');
    }

    async function cancel(): Promise<void> {
        try {
            await taskCancel();
        } catch (e) {
            error.value = String(e);
        }
    }

    return {
        progress,
        busy,
        error,
        toasts,
        active,
        activeCount,
        speedBps,
        headLabel,
        init,
        taskOf,
        install,
        update,
        fix,
        remove,
        restore,
        gc,
        cancel,
        push,
        dismiss
    };
});