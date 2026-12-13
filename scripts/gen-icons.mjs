/**
 * 生成应用图标（PNG + ICO），不依赖任何第三方库。
 * 用法：node scripts/gen-icons.mjs
 */
import fs from "node:fs";
import path from "node:path";
import zlib from "node:zlib";
import { fileURLToPath } from "node:url";

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const OUT = path.join(ROOT, "src-tauri", "icons");

/* ---------------- PNG 编码 ---------------- */
const CRC_TABLE = (() => {
  const t = new Int32Array(256);
  for (let n = 0; n < 256; n++) {
    let c = n;
    for (let k = 0; k < 8; k++) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
    t[n] = c;
  }
  return t;
})();

function crc32(buf) {
  let c = 0xffffffff;
  for (let i = 0; i < buf.length; i++) c = CRC_TABLE[(c ^ buf[i]) & 0xff] ^ (c >>> 8);
  return (c ^ 0xffffffff) >>> 0;
}

function chunk(type, data) {
  const len = Buffer.alloc(4);
  len.writeUInt32BE(data.length);
  const t = Buffer.from(type, "ascii");
  const crc = Buffer.alloc(4);
  crc.writeUInt32BE(crc32(Buffer.concat([t, data])));
  return Buffer.concat([len, t, data, crc]);
}

function encodePng(width, height, rgba) {
  const stride = width * 4;
  const raw = Buffer.alloc((stride + 1) * height);
  for (let y = 0; y < height; y++) {
    raw[y * (stride + 1)] = 0;
    rgba.copy(raw, y * (stride + 1) + 1, y * stride, (y + 1) * stride);
  }
  const ihdr = Buffer.alloc(13);
  ihdr.writeUInt32BE(width, 0);
  ihdr.writeUInt32BE(height, 4);
  ihdr[8] = 8;
  ihdr[9] = 6;
  return Buffer.concat([
    Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]),
    chunk("IHDR", ihdr),
    chunk("IDAT", zlib.deflateSync(raw, { level: 9 })),
    chunk("IEND", Buffer.alloc(0)),
  ]);
}

/* ---------------- 图形绘制（SDF + 超采样） ---------------- */
function sdRoundRect(px, py, hw, hh, r) {
  const qx = Math.abs(px) - hw + r;
  const qy = Math.abs(py) - hh + r;
  const ax = Math.max(qx, 0);
  const ay = Math.max(qy, 0);
  return Math.hypot(ax, ay) + Math.min(Math.max(qx, qy), 0) - r;
}

function lerp(a, b, t) {
  return a + (b - a) * t;
}

/** 返回 size×size 的 RGBA Buffer */
function renderIcon(size) {
  const SS = 4; // 超采样倍数
  const n = size * SS;
  const acc = new Float32Array(size * size * 4);

  for (let sy = 0; sy < n; sy++) {
    for (let sx = 0; sx < n; sx++) {
      const u = (sx + 0.5) / n;
      const v = (sy + 0.5) / n;
      const px = u - 0.5;
      const py = v - 0.5;

      // 背景圆角方块
      const bgD = sdRoundRect(px, py, 0.5, 0.5, 0.235);
      if (bgD > 0) continue;

      // 渐变 #4a7bff -> #7b5bff
      const t = Math.min(1, Math.max(0, (u * 0.55 + v * 0.75)));
      let r = lerp(74, 128, t);
      let g = lerp(123, 91, t);
      let b = lerp(255, 255, t);

      // 白色取景框
      const frameD = sdRoundRect(px, py, 0.275, 0.275, 0.07);
      const strokeW = 0.042;
      const inFrame = Math.abs(frameD) <= strokeW;

      // 右下角把手
      const hx = px - 0.275;
      const hy = py - 0.275;
      const handleD = Math.hypot(hx, hy) - 0.075;

      // 左上角小圆点
      const dx = px + 0.275;
      const dy = py + 0.275;
      const dotD = Math.hypot(dx, dy) - 0.045;

      if (inFrame || handleD <= 0 || dotD <= 0) {
        r = 255;
        g = 255;
        b = 255;
      }

      const ix = Math.floor(sx / SS);
      const iy = Math.floor(sy / SS);
      const idx = (iy * size + ix) * 4;
      acc[idx] += r;
      acc[idx + 1] += g;
      acc[idx + 2] += b;
      acc[idx + 3] += 255;
    }
  }

  const per = SS * SS;
  const out = Buffer.alloc(size * size * 4);
  for (let i = 0; i < size * size; i++) {
    const a = acc[i * 4 + 3];
    if (a <= 0) continue;
    const alpha = a / per;
    // 未覆盖部分按覆盖率分摊颜色，保持边缘透明
    const cov = alpha / 255;
    out[i * 4] = Math.round(acc[i * 4] / (per * cov));
    out[i * 4 + 1] = Math.round(acc[i * 4 + 1] / (per * cov));
    out[i * 4 + 2] = Math.round(acc[i * 4 + 2] / (per * cov));
    out[i * 4 + 3] = Math.round(alpha);
  }
  return out;
}

/* ---------------- ICO 编码（32 位 BMP） ---------------- */
function encodeIco(images) {
  const count = images.length;
  const dir = Buffer.alloc(6 + count * 16);
  dir.writeUInt16LE(0, 0);
  dir.writeUInt16LE(1, 2);
  dir.writeUInt16LE(count, 4);

  const blobs = [];
  let offset = dir.length;

  images.forEach(({ size, rgba }, i) => {
    const maskRow = Math.ceil(size / 32) * 4; // 1bpp，行按 4 字节对齐
    const header = Buffer.alloc(40);
    header.writeUInt32LE(40, 0);
    header.writeInt32LE(size, 4);
    header.writeInt32LE(size * 2, 8); // 高度包含 XOR + AND
    header.writeUInt16LE(1, 12);
    header.writeUInt16LE(32, 14);
    header.writeUInt32LE(0, 16); // BI_RGB
    header.writeUInt32LE(size * size * 4 + maskRow * size, 20);

    const pixels = Buffer.alloc(size * size * 4);
    for (let y = 0; y < size; y++) {
      const srcY = size - 1 - y; // BMP 自下而上
      for (let x = 0; x < size; x++) {
        const s = (srcY * size + x) * 4;
        const d = (y * size + x) * 4;
        pixels[d] = rgba[s + 2];
        pixels[d + 1] = rgba[s + 1];
        pixels[d + 2] = rgba[s];
        pixels[d + 3] = rgba[s + 3];
      }
    }
    const mask = Buffer.alloc(maskRow * size, 0); // 全 0 = 不透明

    const blob = Buffer.concat([header, pixels, mask]);
    const e = 6 + i * 16;
    dir.writeUInt8(size >= 256 ? 0 : size, e);
    dir.writeUInt8(size >= 256 ? 0 : size, e + 1);
    dir.writeUInt8(0, e + 2);
    dir.writeUInt8(0, e + 3);
    dir.writeUInt16LE(1, e + 4);
    dir.writeUInt16LE(32, e + 6);
    dir.writeUInt32LE(blob.length, e + 8);
    dir.writeUInt32LE(offset, e + 12);
    offset += blob.length;
    blobs.push(blob);
  });

  return Buffer.concat([dir, ...blobs]);
}

/* ---------------- 输出 ---------------- */
fs.mkdirSync(OUT, { recursive: true });

const pngSizes = [
  [32, "32x32.png"],
  [128, "128x128.png"],
  [256, "128x128@2x.png"],
  [512, "icon.png"],
];

for (const [size, name] of pngSizes) {
  fs.writeFileSync(path.join(OUT, name), encodePng(size, size, renderIcon(size)));
  console.log(`✓ icons/${name}`);
}

const icoImages = [16, 24, 32, 48, 64, 128, 256].map((size) => ({
  size,
  rgba: renderIcon(size),
}));
fs.writeFileSync(path.join(OUT, "icon.ico"), encodeIco(icoImages));
console.log("✓ icons/icon.ico");
