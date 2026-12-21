// The soldiers' portraits as the game makes them (src/presentation/portrait.rs): the same choice from a seed
// (`choose`) and the same composition (`compose`), carried to JavaScript for the test bench (index.html).
// The game counts in f32: every sum and product here goes through Math.fround so the draws and the colours come
// out the same, byte for byte; verifica.mjs checks it against the game's own reference.

export const W = 40, H = 71, FH = H + 1, CARD_H = 44, FRAMES = 10;
export const FRAME_NAMES = ["neutra", "sguardo a sinistra", "sguardo a destra", "occhi chiusi", "dolore", "urlo", "ghigno", "paura", "parla", "caduto"];
const FRAME_EXPR = [null, "sx", "dx", "chiusi", "dolore", "urlo", "ghigno", "paura", "urlo", "chiusi"];
const [LEFT, RIGHT, CLOSED, PAIN, SCREAM, GRIN, FEAR, TALK, FALLEN] = [1, 2, 3, 4, 5, 6, 7, 8, 9];
const f = Math.fround;
const M64 = (1n << 64n) - 1n;

/** The kit: `json` as kit.json, `rgba` its pictures' bytes (W x H x 4 each, in the items' order). */
export function makeKit(json, rgba) {
  const items = json.items;
  if (json.w !== W || json.h !== H) throw new Error(`il kit è ${json.w} x ${json.h}`);
  if (rgba.length !== items.length * W * H * 4) throw new Error("il kit non torna con i suoi byte");
  const px = (i, x, y) => { const o = ((i * H + y) * W + x) * 4; return [rgba[o], rgba[o + 1], rgba[o + 2], rgba[o + 3]]; };
  const beardFor = (beard, expr) => {
    const code = items[beard].code;
    if (expr) { const k = items.findIndex(i => i.layer === "beard" && i.code === code && i.expr === expr); if (k >= 0) return k; }
    return beard;
  };
  const expression = (head, expr) => { const k = items.findIndex(i => i.layer === "expression" && i.code === head && i.expr === expr); return k < 0 ? null : k; };
  const wound = (n, skull) => {
    const code = `G${n}`, of = i => i.layer === "wound" && i.code === code;
    let k = items.findIndex(i => of(i) && i.skull === skull);
    if (k < 0) k = items.findIndex(of);
    return k < 0 ? null : k;
  };
  return { items, px, beardFor, expression, wound, mannequins: json.mannequins || null };
}

/** The values of config/ritratti.toml, read as the game reads them (its numbers as f32). */
export function makeCfg(c) {
  const p = c.pick;
  const ff = o => Object.fromEntries(Object.entries(o).map(([k, v]) => [k, f(v)]));
  return {
    pick: { female: f(p.female), age: ff(p.age), build: ff(p.build), headgear: f(p.headgear), beard: f(p.beard), face: f(p.face), mark: f(p.mark), skin_shift: f(p.skin_shift), skin_step: f(p.skin_step) },
    weights: Object.fromEntries(Object.entries(c.weights || {}).map(([k, v]) => [k, { f: f(v.f), m: f(v.m) }])),
    exclude: c.exclude || [],
    hair: c.hair.map(h => ({ name: h.name, w: f(h.w), old: f(h.old), ramp: h.ramp.map(rgb) })),
    anchors: c.anchors,
    anim: { blink_every_s: c.anim.blink_every_s.map(f), glance_every_s: c.anim.glance_every_s.map(f), fallen_color: f(c.anim.fallen_color) },
  };
}

function rgb(s) { const v = parseInt(s.slice(1), 16); return [(v >> 16) & 255, (v >> 8) & 255, v & 255]; }
export const weightOf = (cfg, code, female) => { const w = cfg.weights[code]; return w ? (female ? w.f : w.m) : 1; };
export const excluded = (cfg, a, b) => cfg.exclude.some(([x, y]) => (x === a && y === b) || (x === b && y === a));

/** SplitMix64, as the game's `Rng`. */
export class Rng {
  constructor(seed) { this.s = BigInt.asUintN(64, BigInt(seed)); }
  next() {
    this.s = (this.s + 0x9e3779b97f4a7c15n) & M64;
    let z = this.s;
    z = ((z ^ (z >> 30n)) * 0xbf58476d1ce4e5b9n) & M64;
    z = ((z ^ (z >> 27n)) * 0x94d049bb133111ebn) & M64;
    return z ^ (z >> 31n);
  }
  unit() { return Number(this.next() >> 40n) / 16777216; }
  weighted(ws) {
    let total = 0;
    for (const w of ws) total = f(total + Math.max(w, 0));
    if (total <= 0) return null;
    let r = f(this.unit() * total);
    for (let i = 0; i < ws.length; i++) { r = f(r - Math.max(ws[i], 0)); if (r < 0) return i; }
    for (let i = ws.length - 1; i >= 0; i--) if (ws[i] > 0) return i;
    return null;
  }
}

/** FNV-1a over the numbers' little-endian bytes, as the game's `face_seed`. */
export function faceSeed(parts) {
  let h = 0xcbf29ce484222325n;
  for (const p of parts) {
    let v = BigInt.asUintN(64, BigInt(p));
    for (let b = 0; b < 8; b++) { h ^= v & 255n; h = (h * 0x100000001b3n) & M64; v >>= 8n; }
  }
  return h;
}

/** A soldier's seed in a campaign of seed `salt`, as the game's `salted` (0: no campaign). */
export const salted = (seed, salt) => (BigInt(salt) === 0n ? BigInt(seed) : faceSeed([salt, seed]));

const fitsSkull = layer => layer === "hair" || layer === "headgear";

/** The recipe of face seed `seed`, as the game's `choose`. */
export function choose(seed, kit, cfg) {
  const rng = new Rng(seed), p = cfg.pick, items = kit.items;
  const sex = rng.unit() < p.female ? "F" : "M";
  const heads = items.map((_, i) => i).filter(i => items[i].layer === "head");
  const ofSex = heads.filter(i => items[i].sex === sex);
  const pool = ofSex.length ? ofSex : heads;
  const w = pool.map(i => { const it = items[i]; const a = it.age in p.age ? p.age[it.age] : 1; const b = it.build in p.build ? p.build[it.build] : 1; return f(a * b); });
  const head = pool[rng.weighted(w) ?? 0];
  const h = items[head], female = h.sex === "F", old = h.age === "old";
  const chosen = [];
  const pick = (layer, chance, noneW) => {
    const roll = rng.unit();
    const cands = items.map((_, i) => i).filter(i => {
      const it = items[i];
      return it.layer === layer && it.expr == null && (!fitsSkull(layer) || it.skull === h.skull) && !chosen.some(c => excluded(cfg, items[c].code, it.code));
    });
    if (roll >= chance || !cands.length) return null;
    const ws = cands.map(i => weightOf(cfg, items[i].code, female));
    ws.push(noneW);
    const k = rng.weighted(ws);
    if (k === null) return null;
    const got = k < cands.length ? cands[k] : null;
    if (got !== null) chosen.push(got);
    return got;
  };
  const headgear = pick("headgear", p.headgear, 0);
  const hair = pick("hair", 1, 1);
  const beard = female ? null : pick("beard", p.beard, 0);
  const face = pick("face", p.face, 0);
  const mark = pick("mark", p.mark, 0);
  const hair_color = rng.weighted(cfg.hair.map(c => (old ? c.old : c.w))) ?? 0;
  const skin = rng.unit() < p.skin_shift ? (rng.unit() < 0.5 ? -1 : 1) : 0;
  let [a, b] = cfg.anim.blink_every_s;
  const blink_every = f(a + f(f(b - a) * rng.unit()));
  const blink_phase = rng.unit();
  [a, b] = cfg.anim.glance_every_s;
  const glance_every = f(a + f(f(b - a) * rng.unit()));
  return { head, skin, hair, hair_color, beard, face, mark, headgear, blink_phase, blink_every, glance_every };
}

/** Whether a colour is skin, as the game's `is_skin`. */
export const isSkin = ([r, g, b, a]) => a > 0 && r - g >= 14 && r - b >= 28 && g >= b - 6;
const light = (c, k) => { const m = v => Math.min(255, Math.max(0, Math.round(f(v * k)))); return [m(c[0]), m(c[1]), m(c[2]), c[3]]; };
const luma = c => Math.floor((c[0] * 3 + c[1] * 6 + c[2]) / 10);
const over = (u, t) => {
  const a = t[3];
  if (a === 255) return t;
  const mix = (x, y) => Math.floor((x * a + y * (255 - a)) / 255);
  return [mix(t[0], u[0]), mix(t[1], u[1]), mix(t[2], u[2]), Math.max(u[3], t[3])];
};
const recolor = (c, ramp) => {
  const l = luma(c), k = l < 45 ? 0 : l < 70 ? 1 : l < 100 ? 2 : l < 135 ? 3 : 4;
  const [r, g, b] = ramp[Math.min(k, ramp.length - 1)];
  return [r, g, b, c[3]];
};

/** Piece `i` carried from its mannequin (`m`, a frame of kit.json `mannequins`) onto the head of frame `h`, as the
 * game's `fit`: each row of the head takes the mannequin's row its marks match (the skull's top, the eyes' row, the
 * mouth's row, the chin), and each pixel the one at the same place between the mannequin's edges and the middle (a
 * pixel outside the edges keeps its distance from them). W x H pixels. */
export function fit(kit, i, h, m, a) {
  const T = [0, h.top, a.eye_rows[1], a.mouth_rows[0], h.chin, H - 1], S = [0, m.top, a.eye_rows[1], a.mouth_rows[0], m.chin, H - 1];
  const c = (W - 1) / 2, out = [];
  for (let y = 0; y < H; y++) {
    let k = 0;
    while (k < T.length - 2 && y > T[k + 1]) k++;
    const sy = T[k + 1] > T[k] ? S[k] + ((y - T[k]) * (S[k + 1] - S[k])) / (T[k + 1] - T[k]) : S[k];
    const syi = Math.min(H - 1, Math.max(0, Math.floor(sy + 0.5)));
    const [hl, hr] = h.edges[y], [ml, mr] = m.edges[syi];
    for (let x = 0; x < W; x++) {
      let sx;
      if (x < c) sx = x >= hl && hl < c ? c - ((c - x) * (c - ml)) / (c - hl) : x + (ml - hl);
      else sx = x <= hr && hr > c ? c + ((x - c) * (mr - c)) / (hr - c) : x + (mr - hr);
      const sxi = Math.floor(sx + 0.5);
      out.push(sxi >= 0 && sxi < W ? kit.px(i, sxi, syi) : [0, 0, 0, 0]);
    }
  }
  return out;
}

/** Every face of recipe `r` with wounds of degree `wound`, as the game's `compose`: RGBA, FRAMES faces of W x FH side by side. */
export function compose(r, wound, kit, cfg) {
  const a = cfg.anchors, items = kit.items, at = (x, y) => y * W + x, head = items[r.head];
  const base = [];
  for (let y = 0; y < H; y++) for (let x = 0; x < W; x++) base.push(kit.px(r.head, x, y));
  const skin = base.map(isSkin), opaque = base.map(c => c[3] > 0);
  if (r.skin !== 0) {
    const k = f(1 + f(r.skin * cfg.pick.skin_step));
    for (let i = 0; i < base.length; i++) if (skin[i]) base[i] = light(base[i], k);
  }
  const ramp = cfg.hair[r.hair_color] ? cfg.hair[r.hair_color].ramp : [];
  // the pieces that follow the head's shape, carried from their mannequin onto it (`fit`)
  const fitted = i => (items[i].fit && head.frame && kit.mannequins && kit.mannequins[items[i].skull] ? fit(kit, i, head.frame, kit.mannequins[items[i].skull], a) : null);
  const put = (pic, i, clip, cutAbove, rows, src) => {
    const it = items[i], got = src || fitted(i);
    const [y0, y1] = rows || [0, H - 1];
    for (let y = Math.max(y0, 0); y <= Math.min(y1, H - 1); y++) {
      for (let x = 0; x < W; x++) {
        if (cutAbove && y < cutAbove[x]) continue;
        const c = got ? got[at(x, y)] : kit.px(i, x, y);
        if (c[3] === 0 || (clip && !clip[at(x, y)])) continue;
        if (it.mode === "shade") { if (skin[at(x, y)]) pic[at(x, y)] = light(pic[at(x, y)], f(c[0] / 128)); }
        else pic[at(x, y)] = over(pic[at(x, y)], it.recolor && ramp.length ? recolor(c, ramp) : c);
      }
    }
  };
  const near = [];
  for (let i = 0; i < W * H; i++) {
    const x = i % W, y = (i / W) | 0;
    let n = false;
    for (let dy = -1; dy <= 1 && !n; dy++) for (let dx = -1; dx <= 1 && !n; dx++) {
      const nx = x + dx, ny = y + dy;
      if (nx >= 0 && nx < W && ny >= 0 && ny < H && opaque[at(nx, ny)]) n = true;
    }
    near.push(n);
  }
  if (r.mark != null) put(base, r.mark, opaque, null, null);
  if (wound > 0) { const w = kit.wound(Math.min(wound, 4), head.skull); if (w != null) put(base, w, opaque, null, null); }
  // the headgear, carried onto the head and raised until its lowest row over the eyes is above the brows; the hair
  // is hidden above its edge: in each column the headgear covers above the eyes, above its lowest row there; in the
  // others, above the brim (its lowest row over the face's middle)
  let gear = null, brim = null;
  if (r.headgear != null) {
    gear = fitted(r.headgear) || Array.from({ length: W * H }, (_, k) => kit.px(r.headgear, k % W, (k / W) | 0));
    const lowest = cols => { let b = -1; for (let y = 0; y < a.eye_rows[1]; y++) for (const x of cols) if (gear[at(x, y)][3] > 0) b = Math.max(b, y); return b; };
    const eyes = a.eyes_x.flatMap(([x0, x1]) => Array.from({ length: x1 - x0 + 1 }, (_, k) => x0 + k));
    const brow = head.frame ? head.frame.brow : null, low = lowest(eyes);
    if (brow != null && low >= brow) {
      const lift = low - brow + 1, up = [];
      for (let y = 0; y < H; y++) for (let x = 0; x < W; x++) up.push(y + lift < H ? gear[at(x, y + lift)] : [0, 0, 0, 0]);
      gear = up;
    }
    const b = lowest(Array.from({ length: a.brim_x[1] - a.brim_x[0] + 1 }, (_, k) => a.brim_x[0] + k));
    if (b >= 0) brim = Array.from({ length: W }, (_, x) => { const own = lowest([x]); return own >= 0 ? own : b; });
  }
  const shut = pic => {
    for (const [x0, x1] of a.eyes_x) for (let x = x0; x <= x1; x++) {
      const lid = pic[at(x, a.lid_from)];
      if (opaque[at(x, a.eye_rows[0])]) { pic[at(x, a.eye_rows[0])] = lid; pic[at(x, a.eye_rows[1])] = light(lid, f(0.55)); }
    }
  };
  const glance = (pic, left) => {
    for (const [x0, x1] of a.eyes_x) for (let y = a.eye_rows[0]; y <= a.eye_rows[1]; y++) {
      const row = []; for (let x = x0; x <= x1; x++) row.push(pic[at(x, y)]);
      for (let k = 0, x = x0; x <= x1; k++, x++) pic[at(x, y)] = row[left ? Math.min(k + 1, row.length - 1) : Math.max(k - 1, 0)];
    }
  };
  const open = pic => {
    const [x0, x1] = a.mouth_x;
    for (let x = x0; x <= x1; x++) pic[at(x, a.mouth_rows[0])] = [52, 18, 16, 255];
    for (let x = x0 + 1; x < x1; x++) pic[at(x, a.mouth_rows[1])] = [74, 28, 24, 255];
  };
  const mouth = [Math.max(a.mouth_rows[0] - 3, 0), a.mouth_rows[1] + 3];
  const faceOf = fr => {
    const pic = base.slice(), e = FRAME_EXPR[fr];
    const patch = e ? kit.expression(head.code, e) : null;
    const ownMouth = patch === null && (fr === SCREAM || fr === TALK);
    if (patch !== null) put(pic, patch, null, null, null);
    else if (fr === CLOSED || fr === FALLEN) shut(pic);
    else if (fr === LEFT) glance(pic, true);
    else if (fr === RIGHT) glance(pic, false);
    if (r.beard != null) put(pic, kit.beardFor(r.beard, e), near, null, null);
    if (patch !== null && [SCREAM, TALK, PAIN, GRIN, FEAR].includes(fr)) put(pic, patch, null, null, mouth);
    else if (ownMouth) open(pic);
    if (r.hair != null) put(pic, r.hair, null, brim, null);
    if (r.face != null) put(pic, r.face, null, null, null);
    if (r.headgear != null) put(pic, r.headgear, null, null, null, gear);
    if (fr === FALLEN) {
      const k = Math.min(1, Math.max(0, cfg.anim.fallen_color));
      for (let i = 0; i < pic.length; i++) {
        const c = pic[i], l = f(luma(c) * f(0.8));
        const mix = v => Math.min(255, Math.max(0, Math.round(f(l + f(f(v - l) * k)))));
        pic[i] = [mix(c[0]), mix(c[1]), mix(c[2]), c[3]];
      }
    }
    return pic;
  };
  const WIDTH = W * FRAMES, out = new Uint8ClampedArray(WIDTH * FH * 4);
  for (let fr = 0; fr < FRAMES; fr++) {
    const pic = faceOf(fr);
    for (let y = 0; y < FH; y++) for (let x = 0; x < W; x++) {
      const c = pic[at(x, Math.min(y, H - 1))], o = (y * WIDTH + fr * W + x) * 4;
      out[o] = c[0]; out[o + 1] = c[1]; out[o + 2] = c[2]; out[o + 3] = c[3];
    }
  }
  return out;
}

/** FNV-1a 32 over bytes: the reference's checksum. */
export function fnv32(bytes) {
  let h = 0x811c9dc5;
  for (let i = 0; i < bytes.length; i++) h = Math.imul(h ^ bytes[i], 0x01000193) >>> 0;
  return h >>> 0;
}
