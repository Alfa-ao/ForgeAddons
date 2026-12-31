export type Accent = 'rust' | 'astral' | 'liga' | 'empire';
export type LibraryFilter = 'all' | 'installed' | 'updates';
export type SortKey = 'popular' | 'name' | 'updated' | 'stars' | 'size';
export type AddonKind = 'Addon' | 'Library';
export type TaskKind = 'install' | 'update' | 'remove' | 'fix' | 'toggle';
export type TaskState = 'queued' | 'running' | 'done' | 'failed' | 'cancelled';
export type SyncPhase = 'registered' | 'authors' | 'addons' | 'tags' | 'readme' | 'done' | 'failed';
export type AuthKind = 'pat' | 'device';

export interface CatalogSource {
    owner: string;
    repo: string;
    branch: string;
    registeredFile: string;
}

export interface PathsInfo {
    config: string;
    cache: string;
    logs: string;
    addons: string | null;
    forgeStore: string | null;
    packages: string | null;
}

export interface AppInfo {
    name: string;
    version: string;
    catalog: CatalogSource;
    manualCooldownSec: number;
    passiveSyncSec: number;
    oauthConfigured: boolean;
    paths: PathsInfo;
    gamePath: string | null;
    trashDir: string;
}

export interface Settings {
    autoCheck: boolean;
    anim: boolean;
    accent: Accent;
    gamePath: string | null;
    syncCooldownSec: number;
    passiveSyncSec: number;
    introMusic: boolean;
    musicOn: boolean;
    musicVolume: number;
    toastInMs: number;
    toastHoldMs: number;
    toastOutMs: number;
}

export interface CatalogEntry {
    enable: boolean;
    name: string;
    repository: string;
    repositoryOld: string | null;
    images: string[];
    categories: string[];
    versions: string[];
}

export interface AddonCard {
    id: string;
    owner: string;
    repository: string;
    displayName: string;
    latestTag: string | null;
    versions: string[];
    manifestSha: string | null;
    packageSize: number;
    supported: boolean;
    imageUrls: string[];
    imagePaths: string[];
    readme: string | null;
    description: string | null;
    stars: number;
    sizeBytes: number;
    sizeSource: 'none' | 'repo' | 'package';
    updatedAt: string | null;
    license: string | null;
    apiRequired: string | null;
    useCommonScripts: boolean;
    requires: Record<string, string>;
    categories: string[];
    repositoryOld: string | null;
    defaultBranch: string;
    forgeName: string | null;
}

export interface SyncIssue {
    scope: string;
    target: string;
    message: string;
}

export interface AuthorState {
    login: string;
    repository: string;
    branch: string;
    entries: number;
    ok: boolean;
    error: string | null;
}

export interface CatalogSnapshot {
    version: number;
    fetchedAt: number;
    authors: AuthorState[];
    cards: AddonCard[];
    issues: SyncIssue[];
}

export interface SyncStatus {
    syncing: boolean;
    authorized: boolean;
    cooldownLeft: number;
    lastSyncAt: number;
    passiveSec: number;
    cards: number;
}

export interface HistoryEntry {
    tag: string;
    date: string | null;
    name: string | null;
    notes: string | null;
    readme: string | null;
}

export interface GameStatus {
    configured: boolean;
    detected: boolean;
    source: 'settings' | 'registry' | 'none';
    issue: string | null;
    root: string | null;
    addons: string | null;
    forgeStore: string | null;
    packages: string | null;
    addonsExist: boolean;
    apiVersion: string | null;
    gameRunning: boolean;
}

export interface InstalledAddon {
    id: string;
    owner: string;
    repository: string;
    name: string;
    folder: string;
    version: string;
    enabled: boolean;
    installedAt: string;
    require: Record<string, string>;
    files: string[];
}

export interface InstalledPackage {
    tag: string;
    name: string;
    version: string;
    manifestSha: string | null;
    packageSha: string | null;
    manifest: Record<string, unknown> | null;
    usedBy: string[];
    files: string[];
}

export interface InstalledAddonView {
    id: string | null;
    folder: string;
    path: string;
    name: string;
    displayName: string | null;
    owner: string | null;
    repository: string | null;
    version: string | null;
    enabled: boolean;
    registered: boolean;
    external: boolean;
    forgePresent: boolean;
    forgeCompatible: boolean;
    xdbPresent: boolean;
    legacyPackages: boolean;
    apiRequired: string | null;
    apiMismatch: boolean;
    requires: Record<string, string>;
    missingPackages: string[];
    updateTag: string | null;
    manifestChanged: boolean;
    issues: string[];
}

export interface InstalledView {
    status: GameStatus;
    addons: InstalledAddonView[];
    packages: InstalledPackage[];
    orphans: string[];
    issues: string[];
}

export interface TaskProgress {
    taskId: string;
    addonId: string;
    kind: TaskKind;
    state: TaskState;
    stepIndex: number;
    stepTotal: number;
    stepLabel: string;
    percent: number;
    bytesDone: number;
    bytesTotal: number;
    speedBps: number;
    error: string | null;
}

export interface TaskSummary {
    taskId: string;
    kind: TaskKind;
    addonId: string;
    installed: string[];
    removed: string[];
    bytes: number;
    issues: string[];
    trashToken: string | null;
}

export interface SyncProgress {
    phase: SyncPhase;
    done: number;
    total: number;
    message: string | null;
}

export interface AuthDeviceCode {
    userCode: string;
    verificationUri: string;
    expiresIn: number;
    interval: number;
}

export interface AuthState {
    authorized: boolean;
    login: string | null;
    avatarUrl: string | null;
    scope: string | null;
    kind: AuthKind | null;
    expiresAt: number | null;
}

export interface RateLimitInfo {
    known: boolean;
    limit: number;
    remaining: number;
    used: number;
    resetAt: number;
    authenticated: boolean;
    blockedUntil: number;
}

export interface CacheStats {
    entries: number;
    bytes: number;
}

export interface GithubStatus {
    authorized: boolean;
    rate: RateLimitInfo;
    cache: CacheStats;
    waitSeconds: number;
}

export interface ToastPayload {
    kind: 'info' | 'success' | 'warn' | 'error';
    text: string;
}