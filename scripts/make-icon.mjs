import { deflateSync } from 'node:zlib';
import { mkdirSync, writeFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const SIZE = 1024;
const SS = 2;

const CRC_TABLE = (() => {
    const table = new Int32Array(256);
    for (let index = 0; index < 256; index += 1) {
        let value = index;
        for (let bit = 0; bit < 8; bit += 1) {
            value = value & 1 ? 0xedb88320 ^ (value >>> 1) : value >>> 1;
        }
        table[index] = value;
    }
    return table;
})();

function crc32(buffer) {
    let crc = -1;
    for (let index = 0; index < buffer.length; index += 1) {
        crc = (crc >>> 8) ^ CRC_TABLE[(crc ^ buffer[index]) & 0xff];
    }
    return (crc ^ -1) >>> 0;
}

function chunk(type, data) {
    const length = Buffer.alloc(4);
    length.writeUInt32BE(data.length, 0);
    const body = Buffer.concat([Buffer.from(type, 'ascii'), data]);
    const crc = Buffer.alloc(4);
    crc.writeUInt32BE(crc32(body), 0);
    return Buffer.concat([length, body, crc]);
}

function encodePng(width, height, rgba) {
    const stride = width * 4;
    const raw = Buffer.alloc((stride + 1) * height);
    for (let y = 0; y < height; y += 1) {
        raw[y * (stride + 1)] = 0;
        rgba.copy(raw, y * (stride + 1) + 1, y * stride, (y + 1) * stride);
    }
    const ihdr = Buffer.alloc(13);
    ihdr.writeUInt32BE(width, 0);
    ihdr.writeUInt32BE(height, 4);
    ihdr[8] = 8;
    ihdr[9] = 6;
    return Buffer.concat([
        Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]),
        chunk('IHDR', ihdr),
        chunk('IDAT', deflateSync(raw, { level: 9 })),
        chunk('IEND', Buffer.alloc(0))
    ]);
}

function clamp(value, low = 0, high = 1) {
    return Math.min(high, Math.max(low, value));
}

function mix(a, b, t) {
    return [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
        a[3] + (b[3] - a[3]) * t
    ];
}

function over(base, top) {
    const alpha = top[3];
    return [
        top[0] * alpha + base[0] * (1 - alpha),
        top[1] * alpha + base[1] * (1 - alpha),
        top[2] * alpha + base[2] * (1 - alpha),
        alpha + base[3] * (1 - alpha)
    ];
}

function roundRectDistance(x, y, half, radius) {
    const dx = Math.abs(x - 0.5) - (half - radius);
    const dy = Math.abs(y - 0.5) - (half - radius);
    const ax = Math.max(dx, 0);
    const ay = Math.max(dy, 0);
    return Math.hypot(ax, ay) + Math.min(Math.max(dx, dy), 0) - radius;
}

function insidePolygon(x, y, points) {
    let inside = false;
    for (let index = 0, previous = points.length - 1; index < points.length; previous = index, index += 1) {
        const [xi, yi] = points[index];
        const [xj, yj] = points[previous];
        const crosses = yi > y !== yj > y && x < ((xj - xi) * (y - yi)) / (yj - yi) + xi;
        if (crosses) inside = !inside;
    }
    return inside;
}

const ANVIL_TOP = [[0.20, 0.36], [0.70, 0.36], [0.86, 0.40], [0.70, 0.47], [0.20, 0.47]];
const ANVIL_WAIST = [[0.40, 0.47], [0.60, 0.47], [0.57, 0.62], [0.43, 0.62]];
const ANVIL_BASE = [[0.28, 0.62], [0.72, 0.62], [0.76, 0.72], [0.24, 0.72]];

function spark(x, y, cx, cy, radius) {
    const dx = Math.abs(x - cx);
    const dy = Math.abs(y - cy);
    const star = (dx / radius) ** 0.65 + (dy / radius) ** 0.65;
    return clamp(1 - star);
}

function sample(x, y) {
    const distance = roundRectDistance(x, y, 0.47, 0.21);
    if (distance > 0.004) return [0, 0, 0, 0];

    let color = mix([11, 13, 17, 1], [26, 33, 44, 1], clamp((x + y) / 2));
    const glow = clamp(1 - Math.hypot(x - 0.28, y - 0.24) / 0.72);
    color = over(color, [255, 122, 47, 0.22 * glow]);
    const glowTwo = clamp(1 - Math.hypot(x - 0.78, y - 0.82) / 0.6);
    color = over(color, [76, 141, 255, 0.16 * glowTwo]);

    const anvil = insidePolygon(x, y, ANVIL_TOP) || insidePolygon(x, y, ANVIL_WAIST) || insidePolygon(x, y, ANVIL_BASE);
    if (anvil) {
        const shade = clamp((y - 0.34) / 0.4);
        color = over(color, mix([255, 179, 71, 1], [232, 93, 31, 1], shade));
    }

    const sparkValue = spark(x, y, 0.74, 0.26, 0.15);
    if (sparkValue > 0) {
        color = over(color, [255, 214, 150, 0.9 * sparkValue]);
    }

    const rim = clamp(1 - Math.abs(distance + 0.012) / 0.012);
    color = over(color, [255, 122, 47, 0.4 * rim]);

    const edge = clamp(1 - Math.abs(distance) / 0.004);
    return [color[0], color[1], color[2], color[3] * edge];
}

const rgba = Buffer.alloc(SIZE * SIZE * 4);
for (let py = 0; py < SIZE; py += 1) {
    for (let px = 0; px < SIZE; px += 1) {
        let acc = [0, 0, 0, 0];
        for (let sy = 0; sy < SS; sy += 1) {
            for (let sx = 0; sx < SS; sx += 1) {
                const x = (px + (sx + 0.5) / SS) / SIZE;
                const y = (py + (sy + 0.5) / SS) / SIZE;
                const value = sample(x, y);
                acc[0] += value[0] * value[3];
                acc[1] += value[1] * value[3];
                acc[2] += value[2] * value[3];
                acc[3] += value[3];
            }
        }
        const count = SS * SS;
        const alpha = acc[3] / count;
        const offset = (py * SIZE + px) * 4;
        rgba[offset] = Math.round(alpha > 0 ? acc[0] / acc[3] : 0);
        rgba[offset + 1] = Math.round(alpha > 0 ? acc[1] / acc[3] : 0);
        rgba[offset + 2] = Math.round(alpha > 0 ? acc[2] / acc[3] : 0);
        rgba[offset + 3] = Math.round(alpha * 255);
    }
}

const target = resolve(ROOT, 'assets', 'icon-1024.png');
mkdirSync(dirname(target), { recursive: true });
writeFileSync(target, encodePng(SIZE, SIZE, rgba));
process.stdout.write(`${target}\n`);