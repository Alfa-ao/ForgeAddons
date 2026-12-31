import { defineStore } from 'pinia';
import { computed } from 'vue';
import { useCatalogStore } from './catalog';
import { useInstalledStore } from './installed';
import { assetUrl } from '../api/format';
import type { AddonCard, InstalledAddonView, LibraryFilter } from '../api/types';

export interface LibraryItem {
    key: string;
    id: string | null;
    card: AddonCard | null;
    name: string;
    owner: string | null;
    repository: string | null;
    folder: string | null;
    installed: boolean;
    external: boolean;
    enabled: boolean;
    version: string | null;
    latestTag: string | null;
    updateTag: string | null;
    versionOptions: string[];
    description: string | null;
    readme: string | null;
    images: string[];
    tags: string[];
    stars: number;
    sizeBytes: number;
    sizeApprox: boolean;
    updatedAt: string | null;
    license: string | null;
    apiRequired: string | null;
    apiMismatch: boolean;
    requires: Record<string, string>;
    missing: string[];
    issues: string[];
    legacyPackages: boolean;
    forgeCompatible: boolean;
    xdbPresent: boolean;
}

function stamp(value: string | null): number {
    if (!value) return 0;
    const parsed = Date.parse(value);
    return Number.isNaN(parsed) ? 0 : parsed;
}

function optionsOf(card: AddonCard): string[] {
    const list: string[] = [];
    if (card.latestTag) list.push('latest');
    for (const tag of card.versions) {
        if (card.latestTag && tag === card.latestTag) continue;
        if (!list.includes(tag)) list.push(tag);
    }
    return list;
}

function fromCard(card: AddonCard, row: InstalledAddonView | null): LibraryItem {
    const updateTag = row
        ? row.updateTag ??
          (card.latestTag && row.version && row.version !== card.latestTag ? card.latestTag : null)
        : null;
    const missingList = row
        ? row.missingPackages
        : Object.entries(card.requires).map(([tag, version]) => `${tag}@${version}`);
    return {
        key: card.id.toLowerCase(),
        id: card.id,
        card,
        name: card.displayName,
        owner: card.owner,
        repository: card.repository,
        folder: row?.folder ?? null,
        installed: row !== null,
        external: row?.external ?? false,
        enabled: row?.enabled ?? false,
        version: row?.version ?? null,
        latestTag: card.latestTag,
        updateTag,
        versionOptions: optionsOf(card),
        description: card.description,
        readme: card.readme,
        images: card.imagePaths.map(assetUrl),
        tags: card.categories,
        stars: card.stars,
        sizeBytes: card.sizeBytes,
        sizeApprox: card.sizeSource === 'repo',
        updatedAt: card.updatedAt,
        license: card.license,
        apiRequired: card.apiRequired ?? row?.apiRequired ?? null,
        apiMismatch: row?.apiMismatch ?? false,
        requires: row?.requires ?? card.requires,
        missing: missingList,
        issues: row?.issues ?? [],
        legacyPackages: row?.legacyPackages ?? false,
        forgeCompatible: row?.forgeCompatible ?? true,
        xdbPresent: row?.xdbPresent ?? false
    };
}

function fromRow(row: InstalledAddonView): LibraryItem {
    return {
        key: `folder:${row.folder.toLowerCase()}`,
        id: row.id,
        card: null,
        name: row.displayName ?? row.name,
        owner: row.owner,
        repository: row.repository,
        folder: row.folder,
        installed: true,
        external: true,
        enabled: row.enabled,
        version: row.version,
        latestTag: null,
        updateTag: row.updateTag,
        versionOptions: [],
        description: null,
        readme: null,
        images: [],
        tags: [],
        stars: 0,
        sizeBytes: 0,
        sizeApprox: false,
        updatedAt: null,
        license: null,
        apiRequired: row.apiRequired,
        apiMismatch: row.apiMismatch,
        requires: row.requires,
        missing: row.missingPackages,
        issues: row.issues,
        legacyPackages: row.legacyPackages,
        forgeCompatible: row.forgeCompatible,
        xdbPresent: row.xdbPresent
    };
}

export const useLibraryStore = defineStore('library', () => {
    const catalog = useCatalogStore();
    const installed = useInstalledStore();

    const items = computed<LibraryItem[]>(() => {
        const rows = installed.addons;
        const claimed = new Set<string>();
        const result: LibraryItem[] = [];

        for (const card of catalog.snapshot?.cards ?? []) {
            const id = card.id.toLowerCase();
            const repo = card.repository.toLowerCase();
            const row =
                rows.find((item) => item.id?.toLowerCase() === id) ??
                rows.find((item) => (item.repository ?? '').toLowerCase() === repo) ??
                rows.find((item) => item.folder.toLowerCase() === repo) ??
                null;
            if (row) claimed.add(row.folder.toLowerCase());
            result.push(fromCard(card, row));
        }
        for (const row of rows) {
            if (claimed.has(row.folder.toLowerCase())) continue;
            result.push(fromRow(row));
        }
        return result;
    });

    const counts = computed<Record<LibraryFilter, number>>(() => ({
        all: items.value.length,
        installed: items.value.filter((item) => item.installed).length,
        updates: items.value.filter((item) => item.updateTag).length
    }));

    const visible = computed<LibraryItem[]>(() => {
        let source = items.value;
        if (catalog.filter === 'installed') source = source.filter((item) => item.installed);
        if (catalog.filter === 'updates') source = source.filter((item) => item.updateTag);

        const query = catalog.search.trim().toLowerCase();
        if (query) {
            source = source.filter((item) =>
                [item.name, item.owner ?? '', item.repository ?? '', item.folder ?? '', item.description ?? '', item.tags.join(' ')]
                    .join(' ')
                    .toLowerCase()
                    .includes(query)
            );
        }

        const byName = (left: LibraryItem, right: LibraryItem) => left.name.localeCompare(right.name, 'ru');
        const list = [...source];
        switch (catalog.sort) {
            case 'name':
                return list.sort(byName);
            case 'updated':
                return list.sort((left, right) => stamp(right.updatedAt) - stamp(left.updatedAt) || byName(left, right));
            case 'stars':
                return list.sort((left, right) => right.stars - left.stars || byName(left, right));
            case 'size':
                return list.sort((left, right) => right.sizeBytes - left.sizeBytes || byName(left, right));
            default:
                return list.sort(
                    (left, right) =>
                        right.stars * 1000 +
                        stamp(right.updatedAt) / 1e10 -
                        (left.stars * 1000 + stamp(left.updatedAt) / 1e10) ||
                        Number(right.installed) - Number(left.installed) ||
                        byName(left, right)
                );
        }
    });

    function byKey(key: string | null): LibraryItem | null {
        if (!key) return null;
        const clean = key.toLowerCase();
        return items.value.find((item) => item.key === clean) ?? null;
    }

    function rowOf(item: LibraryItem): InstalledAddonView | null {
        if (!item.folder) return null;
        const clean = item.folder.toLowerCase();
        return installed.addons.find((row) => row.folder.toLowerCase() === clean) ?? null;
    }

    return { items, counts, visible, byKey, rowOf };
});