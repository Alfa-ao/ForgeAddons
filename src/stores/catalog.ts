import { defineStore } from 'pinia';
import { ref } from 'vue';
import { catalogSnapshot, syncCancel, syncNow, syncStatus } from '../api/commands';
import { onCatalogUpdated, onSyncProgress } from '../api/events';
import type { CatalogSnapshot, LibraryFilter, SortKey, SyncProgress, SyncStatus } from '../api/types';

export const useCatalogStore = defineStore('catalog', () => {
    const snapshot = ref<CatalogSnapshot | null>(null);
    const status = ref<SyncStatus | null>(null);
    const progress = ref<SyncProgress | null>(null);
    const syncing = ref(false);
    const error = ref<string | null>(null);
    const filter = ref<LibraryFilter>('all');
    const search = ref('');
    const sort = ref<SortKey>('updated');
    const cooldown = ref(0);
    let bound = false;
    let ticker: number | undefined;

    // содержимое витрины не изменилось — объект сохраняется, карточки не пересоздаются
    function accept(next: CatalogSnapshot): void {
        const current = snapshot.value;
        if (
            current &&
            JSON.stringify(current.cards) === JSON.stringify(next.cards) &&
            JSON.stringify(current.authors) === JSON.stringify(next.authors) &&
            JSON.stringify(current.issues) === JSON.stringify(next.issues)
        ) {
            current.fetchedAt = next.fetchedAt;
            return;
        }
        snapshot.value = next;
    }

    async function refreshStatus(): Promise<void> {
        try {
            status.value = await syncStatus();
            cooldown.value = status.value.cooldownLeft;
            syncing.value = status.value.syncing;
        } catch {
            status.value = null;
        }
    }

    async function reload(): Promise<void> {
        accept(await catalogSnapshot());
        await refreshStatus();
    }

    async function init(): Promise<void> {
        if (bound) return;
        bound = true;
        await reload();
        await onSyncProgress((payload) => {
            progress.value = payload;
            syncing.value = payload.phase !== 'done' && payload.phase !== 'failed';
            if (payload.phase === 'failed') error.value = payload.message;
        });
        await onCatalogUpdated(async () => {
            await reload();
            progress.value = null;
            syncing.value = false;
        });
        ticker = window.setInterval(() => {
            cooldown.value = Math.max(0, cooldown.value - 1);
        }, 1000);
    }

    async function sync(): Promise<void> {
        error.value = null;
        syncing.value = true;
        try {
            const next = await syncNow();
            accept(next);
            if (!next.cards.length && !next.authors.length) {
                error.value = 'Каталог пуст: репозиторий Alfa-ao/ForgeAddons не содержит registered.json или он пустой';
            }
        } catch (e) {
            error.value = String(e);
        } finally {
            syncing.value = false;
            progress.value = null;
            await refreshStatus();
        }
    }

    async function cancel(): Promise<void> {
        try {
            await syncCancel();
        } catch (e) {
            error.value = String(e);
        }
        await refreshStatus();
    }

    function resetFilters(): void {
        search.value = '';
        filter.value = 'all';
    }

    function dispose(): void {
        if (ticker !== undefined) window.clearInterval(ticker);
        ticker = undefined;
    }

    return {
        snapshot,
        status,
        progress,
        syncing,
        error,
        filter,
        search,
        sort,
        cooldown,
        init,
        reload,
        refreshStatus,
        sync,
        cancel,
        resetFilters,
        dispose
    };
});