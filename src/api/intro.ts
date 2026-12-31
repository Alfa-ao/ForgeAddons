import { logError } from './system';

const SRC = `${import.meta.env.BASE_URL}intro.mp3`;
const CROSSFADE_SEC = 20.3;
const TICK_MS = 200;

const decks: HTMLAudioElement[] = [];
let current: HTMLAudioElement | null = null;
let incoming: HTMLAudioElement | null = null;
let mixStart = 0;
let mixSpan = CROSSFADE_SEC;
let mixProgress = 1;
let ticker: number | undefined;
let running = false;
let reported = false;
let volume = 0.05;
let muted = false;

function level(): number {
    return muted ? 0 : volume;
}

// единая точка применения громкости, кроссфейд сохраняет равномощную кривую
function applyLevel(): void {
    const value = level();
    if (current && incoming) {
        const angle = (mixProgress * Math.PI) / 2;
        current.volume = value * Math.cos(angle);
        incoming.volume = value * Math.sin(angle);
        return;
    }
    if (current) current.volume = value;
}

export function setIntroVolume(value: number): void {
    volume = Number.isFinite(value) ? Math.min(1, Math.max(0, value)) : 0;
    applyLevel();
}

export function setIntroMuted(value: boolean): void {
    muted = value;
    applyLevel();
}

function fail(error: unknown): void {
    if (reported) return;
    reported = true;
    logError('audio', `Фоновая музыка intro.mp3: ${String(error)}`);
}

function spanOf(audio: HTMLAudioElement): number {
    const total = audio.duration;
    if (!Number.isFinite(total) || total <= 0) return CROSSFADE_SEC;
    return Math.min(CROSSFADE_SEC, Math.max(1, total / 2));
}

function swap(): void {
    const next = incoming;
    if (!next) return;
    if (current) {
        current.pause();
        current.currentTime = 0;
        current.volume = 0;
    }
    current = next;
    incoming = null;
    mixProgress = 1;
    applyLevel();
}

function tick(): void {
    const lead = current;
    if (!lead || lead.paused) return;
    const total = lead.duration;
    if (!Number.isFinite(total) || total <= 0) return;
    const left = total - lead.currentTime;
    if (!incoming && left <= spanOf(lead)) {
        const next = decks.find((item) => item !== lead) ?? null;
        if (next) {
            incoming = next;
            mixSpan = Math.max(0.4, Math.min(spanOf(lead), left));
            mixStart = performance.now();
            mixProgress = 0;
            next.currentTime = 0;
            next.volume = 0;
            void next.play().catch((error) => {
                incoming = null;
                mixProgress = 1;
                applyLevel();
                fail(error);
            });
        }
    }
    if (!incoming) return;
    mixProgress = Math.min(1, (performance.now() - mixStart) / (mixSpan * 1000));
    applyLevel();
    if (mixProgress >= 1) swap();
}

function makeDeck(): HTMLAudioElement {
    const audio = new Audio(SRC);
    audio.loop = false;
    audio.preload = 'auto';
    audio.volume = 0;
    audio.addEventListener('error', () => fail('файл не найден или формат не поддерживается'));
    audio.addEventListener('timeupdate', tick);
    audio.addEventListener('ended', () => {
        if (audio !== current) return;
        if (incoming) {
            swap();
            return;
        }
        audio.currentTime = 0;
        applyLevel();
        void audio.play().catch(fail);
    });
    return audio;
}

export function startIntroMusic(): void {
    if (running) return;
    running = true;
    const first = makeDeck();
    decks.push(first, makeDeck());
    current = first;
    applyLevel();
    void first
        .play()
        .then(() => {
            if (ticker === undefined) ticker = window.setInterval(tick, TICK_MS);
        })
        .catch((error) => {
            running = false;
            current = null;
            fail(error);
        });
}