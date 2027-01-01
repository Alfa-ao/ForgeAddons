import { existsSync, mkdirSync, writeFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import sharp from 'sharp';

const src = process.argv[2] ?? 'icon.png';
const out = process.argv[3] ?? 'src-tauri/icons/icon.ico';
const overrideDir = 'tools/icon-src';
const sizes = [16, 20, 24, 32, 40, 48, 64, 72, 96, 128, 256];
const transparent = { r: 0, g: 0, b: 0, alpha: 0 };

const meta = await sharp(src).metadata();

if (!meta.width || !meta.height) {
    throw new Error(`источник не читается: ${src}`);
}

if (meta.width !== meta.height) {
    console.log(`источник ${meta.width}x${meta.height} не квадратный, будет вписан с прозрачными полями`);
}

if (meta.width < 256) {
    console.log('источник меньше 256px, крупные размеры будут растянуты');
}

function pick(size) {
    const custom = `${overrideDir}/${size}.png`;
    return existsSync(custom) ? custom : src;
}

async function bmp(size) {
    const { data } = await sharp(pick(size))
        .resize(size, size, { fit: 'contain', background: transparent, kernel: 'lanczos3' })
        .ensureAlpha()
        .raw()
        .toBuffer({ resolveWithObject: true });

    const xor = Buffer.alloc(size * size * 4);
    const andStride = Math.ceil(size / 32) * 4;
    const mask = Buffer.alloc(andStride * size);

    for (let y = 0; y < size; y++) {
        const dst = size - 1 - y;
        for (let x = 0; x < size; x++) {
            const s = (y * size + x) * 4;
            const d = (dst * size + x) * 4;
            const a = data[s + 3] < 8 ? 0 : data[s + 3];
            xor[d] = data[s + 2];
            xor[d + 1] = data[s + 1];
            xor[d + 2] = data[s];
            xor[d + 3] = a;
            if (a === 0) {
                mask[dst * andStride + (x >> 3)] |= 1 << (7 - (x & 7));
            }
        }
    }

    const header = Buffer.alloc(40);
    header.writeUInt32LE(40, 0);
    header.writeInt32LE(size, 4);
    header.writeInt32LE(size * 2, 8);
    header.writeUInt16LE(1, 12);
    header.writeUInt16LE(32, 14);
    header.writeUInt32LE(0, 16);
    header.writeUInt32LE(xor.length + mask.length, 20);
    return Buffer.concat([header, xor, mask]);
}

const entries = [];

for (const size of sizes) {
    const data = size >= 256
        ? await sharp(pick(size))
            .resize(size, size, { fit: 'contain', background: transparent, kernel: 'lanczos3' })
            .png({ compressionLevel: 9 })
            .toBuffer()
        : await bmp(size);
    entries.push({ size, data });
    console.log(`${size}x${size}  ${size >= 256 ? 'PNG' : 'BMP32'}  ${data.length} байт`);
}

const dir = Buffer.alloc(6 + entries.length * 16);
dir.writeUInt16LE(0, 0);
dir.writeUInt16LE(1, 2);
dir.writeUInt16LE(entries.length, 4);

let offset = dir.length;

entries.forEach((entry, i) => {
    const e = 6 + i * 16;
    dir[e] = entry.size >= 256 ? 0 : entry.size;
    dir[e + 1] = entry.size >= 256 ? 0 : entry.size;
    dir.writeUInt16LE(1, e + 4);
    dir.writeUInt16LE(32, e + 6);
    dir.writeUInt32LE(entry.data.length, e + 8);
    dir.writeUInt32LE(offset, e + 12);
    offset += entry.data.length;
});

mkdirSync(dirname(resolve(out)), { recursive: true });
writeFileSync(out, Buffer.concat([dir, ...entries.map((entry) => entry.data)]));
console.log(`готово: ${out}  ${offset} байт  записей=${entries.length}`);