import { convertFileSrc } from '@tauri-apps/api/core';

export function assetUrl(path: string): string {
    return convertFileSrc(path);
}

export function fmtSize(bytes: number): string {
    if (!bytes || bytes <= 0) return 'N/A';
    const mb = bytes / 1048576;
    if (mb >= 1024) return `${(mb / 1024).toFixed(2)} ГБ`;
    if (mb >= 1) return `${mb.toFixed(1)} МБ`;
    return `${Math.max(1, Math.round(bytes / 1024))} КБ`;
}

export function fmtSpeed(bytesPerSecond: number): string {
    return `${(bytesPerSecond / 1048576).toFixed(1)} МБ/с`;
}

export function dateFmt(value: string | null): string {
    if (!value) return 'N/A';
    const parsed = Date.parse(value);
    if (Number.isNaN(parsed)) return 'N/A';
    return new Date(parsed).toLocaleDateString('ru-RU', { day: '2-digit', month: 'short', year: 'numeric' });
}

export function relTime(value: string | number | null): string {
    if (value === null) return 'N/A';
    const stamp = typeof value === 'number' ? (value > 1e12 ? value : value * 1000) : Date.parse(value);
    if (!stamp || Number.isNaN(stamp)) return 'N/A';
    const minutes = Math.round((Date.now() - stamp) / 60000);
    if (minutes < 1) return 'только что';
    if (minutes < 60) return `${minutes} мин назад`;
    const hours = Math.round(minutes / 60);
    if (hours < 24) return `${hours} ч назад`;
    const days = Math.round(hours / 24);
    if (days < 31) return `${days} дн назад`;
    const months = Math.round(days / 30);
    if (months < 12) return `${months} мес назад`;
    return `${Math.round(months / 12)} г назад`;
}

export function plural(count: number, forms: [string, string, string]): string {
    const tail = count % 100;
    if (tail >= 11 && tail <= 14) return forms[2];
    const last = count % 10;
    if (last === 1) return forms[0];
    if (last >= 2 && last <= 4) return forms[1];
    return forms[2];
}

export function esc(value: string): string {
    return String(value ?? '')
        .replace(/&/g, '&amp;')
        .replace(/</g, '&lt;')
        .replace(/>/g, '&gt;')
        .replace(/"/g, '&quot;');
}

export function highlight(text: string, query: string): string {
    const clean = esc(text);
    const needle = esc((query ?? '').trim());
    if (!needle) return clean;
    const index = clean.toLowerCase().indexOf(needle.toLowerCase());
    if (index < 0) return clean;
    const end = index + needle.length;
    return `${clean.slice(0, index)}<mark>${clean.slice(index, end)}</mark>${clean.slice(end)}`;
}

// первая строка описания после главного заголовка, до переноса строки
export function leadText(markdown: string | null | undefined, limit = 600): string {
    if (typeof markdown !== 'string' || !markdown.trim()) return '';
    const lines = markdown.replace(/\r\n/g, '\n').split('\n');
    const isHeading = (line: string): boolean => /^#{1,6}\s+\S/.test(line);
    const isRule = (line: string): boolean => /^(-{3,}|\*{3,}|_{3,})$/.test(line);
    let start = 0;
    let fenced = false;
    for (let index = 0; index < lines.length; index += 1) {
        const trimmed = lines[index].trim();
        if (trimmed.startsWith('```')) {
            fenced = !fenced;
            continue;
        }
        if (fenced) continue;
        if (isHeading(trimmed)) {
            start = index + 1;
            break;
        }
    }
    let lead = '';
    fenced = false;
    for (let index = start; index < lines.length; index += 1) {
        const trimmed = lines[index].trim();
        if (trimmed.startsWith('```')) {
            fenced = !fenced;
            continue;
        }
        if (fenced) continue;
        if (isHeading(trimmed) || isRule(trimmed)) break;
        if (/^={3,}$/.test(trimmed)) continue;
        if (!trimmed) {
            if (lead) break;
            continue;
        }
        if (trimmed.startsWith('<') || trimmed.startsWith('![') || trimmed.startsWith('[![')) continue;
        if (trimmed.includes('shields.io') || trimmed.includes('badge')) continue;
        lead = trimmed.replace(/^[-*+]\s+/, '');
        break;
    }
    const clean = lead
        .replace(/!\[([^\]]*)\]\(([^)]+)\)/g, '$1')
        .replace(/\[([^\]]+)\]\(([^)]+)\)/g, '$1')
        .replace(/[*`_]/g, '')
        .trim();
    return clean.length > limit ? `${clean.slice(0, Math.max(0, limit - 1)).trimEnd()}…` : clean;
}