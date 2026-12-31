const KEY = 'forgeaddons-boot-hold';
const HOLD: boolean = false;

export function bootHold(): boolean {
    if (HOLD) return true;
    try {
        return localStorage.getItem(KEY) === '1';
    } catch {
        return false;
    }
}

export function setBootHold(on: boolean): void {
    try {
        if (on) localStorage.setItem(KEY, '1');
        else localStorage.removeItem(KEY);
    } catch {
        /* хранилище недоступно */
    }
}