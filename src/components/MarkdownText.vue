<script setup lang="ts">
import { computed } from 'vue';
import { esc } from '../api/format';
import { openUrl } from '../api/commands';

const props = defineProps<{ text: string }>();

function inline(source: string): string {
    let html = esc(source);
    html = html.replace(/!\[([^\]]*)\]\(([^)]+)\)/g, (_match, alt: string) =>
        alt ? `<span class="md-alt">${alt}</span>` : ''
    );
    html = html.replace(/\[([^\]]+)\]\(([^)\s]+)\)/g, (_match, label: string, url: string) => {
        const safe = /^(https?:|mailto:)/i.test(url) ? url : '';
        return safe ? `<a href="#" data-url="${safe}">${label}</a>` : label;
    });
    html = html.replace(/`([^`]+)`/g, '<code>$1</code>');
    html = html.replace(/\*\*([^*]+)\*\*/g, '<strong>$1</strong>');
    html = html.replace(/(^|\s)\*([^*\n]+)\*/g, '$1<em>$2</em>');
    return html;
}

const html = computed(() => {
    const lines = props.text.replace(/\r\n/g, '\n').split('\n');
    const out: string[] = [];
    const list: string[] = [];
    const code: string[] = [];
    let fenced = false;

    const flushList = () => {
        if (!list.length) return;
        out.push(`<ul>${list.map((entry) => `<li>${inline(entry)}</li>`).join('')}</ul>`);
        list.length = 0;
    };

    for (const raw of lines) {
        const line = raw.trimEnd();
        if (line.trim().startsWith('```')) {
            if (fenced) {
                out.push(`<pre><code>${esc(code.join('\n'))}</code></pre>`);
                code.length = 0;
                fenced = false;
            } else {
                flushList();
                fenced = true;
            }
            continue;
        }
        if (fenced) {
            code.push(raw);
            continue;
        }
        if (!line.trim()) {
            flushList();
            continue;
        }
        const heading = /^(#{1,6})\s+(.*)$/.exec(line);
        if (heading) {
            flushList();
            const level = Math.min(6, heading[1].length + 2);
            out.push(`<h${level}>${inline(heading[2])}</h${level}>`);
            continue;
        }
        if (/^(-{3,}|\*{3,}|_{3,})$/.test(line.trim())) {
            flushList();
            out.push('<hr>');
            continue;
        }
        const bullet = /^\s*[-*+]\s+(.*)$/.exec(line);
        if (bullet) {
            list.push(bullet[1]);
            continue;
        }
        const quote = /^>\s?(.*)$/.exec(line);
        if (quote) {
            flushList();
            out.push(`<blockquote>${inline(quote[1])}</blockquote>`);
            continue;
        }
        if (line.trim().startsWith('<')) continue;
        flushList();
        out.push(`<p>${inline(line)}</p>`);
    }
    if (code.length) out.push(`<pre><code>${esc(code.join('\n'))}</code></pre>`);
    flushList();
    return out.join('');
});

async function onClick(event: MouseEvent): Promise<void> {
    const anchor = (event.target as HTMLElement | null)?.closest('a[data-url]') as HTMLAnchorElement | null;
    if (!anchor) return;
    event.preventDefault();
    const url = anchor.dataset.url;
    if (url) await openUrl(url);
}
</script>

<template>
    <div class="md" @click="onClick" v-html="html"></div>
</template>