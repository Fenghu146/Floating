// Deterministic, dependency-free PNG generator for the six tray icon states.
// Run with: node scripts/generate-tray-icons.mjs
import { deflateSync } from "node:zlib";
import { mkdirSync, writeFileSync } from "node:fs";
import path from "node:path";

const OUT = path.resolve(import.meta.dirname, "..", "apps", "desktop", "src-tauri", "icons", "tray");
const SIZE = 32;

const crcTable = Array.from({ length: 256 }, (_, n) => {
  let c = n;
  for (let k = 0; k < 8; k += 1) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
  return c >>> 0;
});

function crc32(bytes) {
  let crc = 0xffffffff;
  for (const byte of bytes) crc = crcTable[(crc ^ byte) & 0xff] ^ (crc >>> 8);
  return (crc ^ 0xffffffff) >>> 0;
}

function chunk(type, data) {
  const length = Buffer.alloc(4);
  length.writeUInt32BE(data.length);
  const body = Buffer.concat([Buffer.from(type, "ascii"), data]);
  const crc = Buffer.alloc(4);
  crc.writeUInt32BE(crc32(body));
  return Buffer.concat([length, body, crc]);
}

function png(pixels) {
  const header = Buffer.alloc(13);
  header.writeUInt32BE(SIZE, 0);
  header.writeUInt32BE(SIZE, 4);
  header[8] = 8; // bit depth
  header[9] = 6; // RGBA
  const raw = Buffer.alloc((SIZE * 4 + 1) * SIZE);
  for (let y = 0; y < SIZE; y += 1) {
    raw[y * (SIZE * 4 + 1)] = 0;
    pixels.copy(raw, y * (SIZE * 4 + 1) + 1, y * SIZE * 4, (y + 1) * SIZE * 4);
  }
  return Buffer.concat([
    Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]),
    chunk("IHDR", header),
    chunk("IDAT", deflateSync(raw, { level: 9 })),
    chunk("IEND", Buffer.alloc(0)),
  ]);
}

const STATES = [
  { name: "idle", color: [92, 98, 114], ring: false },
  { name: "unread", color: [76, 208, 128], ring: false },
  { name: "approval", color: [64, 208, 240], ring: true },
  { name: "paused-idle", color: [92, 98, 114], ring: false, paused: true },
  { name: "paused-unread", color: [76, 208, 128], ring: false, paused: true },
  { name: "paused-approval", color: [64, 208, 240], ring: true, paused: true },
];

mkdirSync(OUT, { recursive: true });
for (const state of STATES) {
  const pixels = Buffer.alloc(SIZE * SIZE * 4);
  for (let y = 0; y < SIZE; y += 1) {
    for (let x = 0; x < SIZE; x += 1) {
      const offset = (y * SIZE + x) * 4;
      const distance = Math.hypot(x - 15.5, y - 14.5);
      let rgba = [0, 0, 0, 0];
      if (distance <= 11.5) rgba = [20, 24, 33, 255];
      if (state.ring && distance >= 7.2 && distance <= 9.6) rgba = [...state.color, 255];
      if (!state.ring && distance <= 7.2) rgba = [...state.color, 255];
      if (state.paused && ((x >= 21 && x <= 23 && y >= 19 && y <= 28) || (x >= 26 && x <= 28 && y >= 19 && y <= 28))) {
        rgba = [248, 208, 92, 255];
      }
      pixels.set(rgba, offset);
    }
  }
  const file = path.join(OUT, `tray-${state.name}.png`);
  writeFileSync(file, png(pixels));
  console.log(`ICON ${state.name} ${file} bytes=${png(pixels).length}`);
}
