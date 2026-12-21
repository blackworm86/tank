// A minimal PNG writer for the test bench's node tools (controlla.mjs): RGBA, no filter, zlib from node.
import { deflateSync } from "node:zlib";
import { writeFileSync } from "node:fs";

const CRC = new Int32Array(256).map((_, n) => { let c = n; for (let k = 0; k < 8; k++) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1; return c; });
const crc = b => { let c = -1; for (const x of b) c = CRC[(c ^ x) & 255] ^ (c >>> 8); return (c ^ -1) >>> 0; };
const chunk = (type, data) => {
  const out = Buffer.alloc(12 + data.length), t = Buffer.from(type, "ascii");
  out.writeUInt32BE(data.length, 0); t.copy(out, 4); data.copy(out, 8);
  out.writeUInt32BE(crc(Buffer.concat([t, data])), 8 + data.length);
  return out;
};

/** Writes `rgba` (w x h, RGBA bytes) to `path` as a PNG. */
export function writePng(path, w, h, rgba) {
  const raw = Buffer.alloc((w * 4 + 1) * h);
  for (let y = 0; y < h; y++) { raw[y * (w * 4 + 1)] = 0; Buffer.from(rgba.buffer, rgba.byteOffset + y * w * 4, w * 4).copy(raw, y * (w * 4 + 1) + 1); }
  const ihdr = Buffer.alloc(13);
  ihdr.writeUInt32BE(w, 0); ihdr.writeUInt32BE(h, 4); ihdr[8] = 8; ihdr[9] = 6;
  writeFileSync(path, Buffer.concat([Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]), chunk("IHDR", ihdr), chunk("IDAT", deflateSync(raw)), chunk("IEND", Buffer.alloc(0))]));
}

/** A canvas of w x h filled with `bg` ([r, g, b]), and ways to paste portraits and boxes on it. */
export function sheet(w, h, bg = [40, 44, 30]) {
  const px = new Uint8Array(w * h * 4);
  for (let i = 0; i < w * h; i++) { px[i * 4] = bg[0]; px[i * 4 + 1] = bg[1]; px[i * 4 + 2] = bg[2]; px[i * 4 + 3] = 255; }
  const put = (x, y, c) => { if (x < 0 || y < 0 || x >= w || y >= h) return; const o = (y * w + x) * 4; px[o] = c[0]; px[o + 1] = c[1]; px[o + 2] = c[2]; px[o + 3] = 255; };
  /** Pastes face `frame` of a composed portrait (`rgba`, `faces` faces of 40 wide) at (x, y), `s` times, over `card`. */
  const face = (rgba, frame, x, y, s, card = [47, 111, 224], rows = [0, 71], faces = 10) => {
    for (let py = rows[0]; py < rows[1]; py++) for (let qx = 0; qx < 40; qx++) {
      const o = (py * 40 * faces + frame * 40 + qx) * 4, a = rgba[o + 3] / 255;
      const c = [0, 1, 2].map(k => Math.round(rgba[o + k] * a + card[k] * (1 - a)));
      for (let dy = 0; dy < s; dy++) for (let dx = 0; dx < s; dx++) put(x + qx * s + dx, y + (py - rows[0]) * s + dy, c);
    }
  };
  const rect = (x, y, rw, rh, c) => { for (let j = 0; j < rh; j++) for (let i = 0; i < rw; i++) put(x + i, y + j, c); };
  return { w, h, px, put, face, rect, save: path => writePng(path, w, h, px) };
}
