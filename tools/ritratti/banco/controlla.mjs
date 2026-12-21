// The portraits' automatic check (design/ritratti.md §8): every head with every headgear and hair, every beard and
// every pair of glasses, composed as the game composes them (ritratto.js), and measured for the faults the director
// reported on 21 December:
//   staccati      opaque pixels off the head touching neither it nor anything that does (strands floating in the air)
//   sopracciglia  headgear over the brows and the eyes
//   buchi         small enclosed holes in a piece, what is under it showing through (eyes through the lenses)
//   pelle         light headgear pixels of the head's own skin colours (a hole in the helmet, a camo patch reading as
//                 skin); the dark outlines, as dark as a dark head's shadows, are not counted
// A beard is not measured off the face: the game clips it to the head and the pixel around it.
//
//   node tools/ritratti/banco/controlla.mjs [dati] [prima]
// `dati` holds kit.json, kit.bin and cfg.json (costruisci.py); `prima`, optional, another such folder with its own
// ritratto.js (a version before a fix): then the worst cases are drawn before and after, in `dati`/prima-dopo.png.
import { readFileSync, writeFileSync } from "node:fs";
import { join, dirname } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { sheet } from "./png.mjs";

const here = dirname(fileURLToPath(import.meta.url));
const dir = process.argv[2] || join(here, "dati"), before = process.argv[3];

async function load(d, module) {
  const R = await import(pathToFileURL(module).href);
  const kit = R.makeKit(JSON.parse(readFileSync(join(d, "kit.json"), "utf8")), new Uint8Array(readFileSync(join(d, "kit.bin"))));
  return { R, kit, cfg: R.makeCfg(JSON.parse(readFileSync(join(d, "cfg.json"), "utf8"))) };
}
const now = await load(dir, join(here, "ritratto.js"));
const old = before ? await load(before, join(before, "ritratto.js")) : null;
const { W, H } = now.R;
const STEPS4 = [[1, 0], [-1, 0], [0, 1], [0, -1]];

const index = (kit, layer, code, skull) => kit.items.findIndex(i => i.layer === layer && i.code === code && i.expr == null && (!skull || i.skull === skull));
/** The recipe of a bench code (testa/copricapo/capelli/barba/viso/segno/colore/pelle/ferite). */
export function recipe(env, code) {
  const p = code.split("/"), kit = env.kit, head = index(kit, "head", p[0]), sk = kit.items[head].skull;
  const get = (l, c, fits) => (c === "-" ? null : index(kit, l, c, fits ? sk : null));
  return { head, headgear: get("headgear", p[1], 1), hair: get("hair", p[2], 1), beard: get("beard", p[3]), face: get("face", p[4]), mark: get("mark", p[5]),
    hair_color: Math.max(0, env.cfg.hair.findIndex(c => c.name === p[6])), skin: +p[7], wound: +p[8].slice(1) };
}
const still = (env, r) => env.R.compose(r, r.wound, env.kit, env.cfg); // face 0 is columns 0-39
const px = (rgba, x, y) => { const o = (y * W * 10 + x) * 4; return [rgba[o], rgba[o + 1], rgba[o + 2], rgba[o + 3]]; };
const luma = c => 0.299 * c[0] + 0.587 * c[1] + 0.114 * c[2];
const inside = (x, y) => x >= 0 && y >= 0 && x < W && y < H;

function groups(mask, diagonal) {
  const seen = new Uint8Array(W * H), out = [];
  const steps = diagonal ? STEPS4.concat([[1, 1], [1, -1], [-1, 1], [-1, -1]]) : STEPS4;
  for (let s = 0; s < W * H; s++) {
    if (!mask[s] || seen[s]) continue;
    const g = [], todo = [s]; seen[s] = 1;
    while (todo.length) {
      const k = todo.pop(), x = k % W, y = (k / W) | 0; g.push(k);
      for (const [dx, dy] of steps) { const nx = x + dx, ny = y + dy, n = ny * W + nx; if (inside(nx, ny) && mask[n] && !seen[n]) { seen[n] = 1; todo.push(n); } }
    }
    out.push(g);
  }
  return out;
}

function measure(env, code) {
  const r = recipe(env, code), kit = env.kit, a = env.cfg.anchors, head = kit.items[r.head];
  const img = still(env, r), headA = new Uint8Array(W * H);
  for (let y = 0; y < H; y++) for (let x = 0; x < W; x++) headA[y * W + x] = kit.px(r.head, x, y)[3] > 0 ? 1 : 0;
  const out = { code, staccati: 0, sopracciglia: 0, buchi: 0, pelle: 0 };
  // strands off the head: groups of opaque pixels off it, none of which touches it
  const off = new Uint8Array(W * H);
  for (let k = 0; k < W * H; k++) off[k] = !headA[k] && px(img, k % W, (k / W) | 0)[3] > 0 ? 1 : 0;
  for (const g of groups(off, true)) {
    const touches = g.some(k => STEPS4.some(([dx, dy]) => { const nx = (k % W) + dx, ny = ((k / W) | 0) + dy; return inside(nx, ny) && headA[ny * W + nx]; }));
    if (!touches) out.staccati += g.length;
  }
  // each piece's footprint: what changes when it is taken away
  const foot = l => {
    if (r[l] == null) return null;
    const o = still(env, { ...r, [l]: null }), f = new Uint8Array(W * H);
    for (let k = 0; k < W * H; k++) { const p = px(img, k % W, (k / W) | 0), q = px(o, k % W, (k / W) | 0); f[k] = p.some((v, i) => v !== q[i]) ? 1 : 0; }
    return f;
  };
  const brow = head.frame ? head.frame.brow : 27;
  const eyes = a.eyes_x.flatMap(([x0, x1]) => Array.from({ length: x1 - x0 + 1 }, (_, k) => x0 + k));
  const feet = { headgear: foot("headgear"), hair: foot("hair"), beard: foot("beard"), face: foot("face") };
  const g = feet.headgear;
  if (g) {
    for (let y = brow; y <= a.eye_rows[1]; y++) for (const x of eyes) out.sopracciglia += g[y * W + x];
    const tones = [];
    for (let y = 30; y < 50; y++) for (let x = 8; x < 32; x++) { const c = kit.px(r.head, x, y); if (now.R.isSkin(c)) tones.push(c); }
    const lit = tones.map(luma).sort((p, q) => p - q), light = Math.max(70, 0.8 * (lit[lit.length >> 1] || 0));
    for (let k = 0; k < W * H; k++) {
      if (!g[k]) continue;
      const c = px(img, k % W, (k / W) | 0);
      if (luma(c) >= light && now.R.isSkin(c) && tones.some(t => Math.hypot(t[0] - c[0], t[1] - c[1], t[2] - c[2]) < 14)) out.pelle++;
    }
  }
  // small holes in the pieces put on: transparent groups inside a piece's footprint, enclosed by it
  for (const f of Object.values(feet)) {
    if (!f) continue;
    for (const grp of groups(f.map(v => 1 - v), false)) {
      if (grp.length > 30 || grp.some(k => k % W === 0 || k % W === W - 1 || k < W || k >= W * (H - 1))) continue;
      out.buchi += grp.length;
    }
  }
  return out;
}

function codes(env) {
  const it = env.kit.items, list = new Set();
  const heads = it.filter(i => i.layer === "head").map(i => i.code);
  const of = l => [...new Set(it.filter(i => i.layer === l && i.expr == null).map(i => i.code))];
  for (const h of heads) {
    for (const g of ["-", ...of("headgear")]) for (const hr of ["-", ...of("hair")]) list.add(`${h}/${g}/${hr}/-/-/-/castano/0/G0`);
    if (h[0] === "M") for (const b of of("beard")) for (const g of ["-", "A5", "A1"]) list.add(`${h}/${g}/-/${b}/-/-/castano/0/G0`);
    for (const d of of("face")) for (const g of ["-", "A1"]) list.add(`${h}/${g}/-/-/${d}/-/castano/0/G0`);
  }
  return [...list];
}

const keys = ["staccati", "sopracciglia", "buchi", "pelle"];
const all = codes(now), after = all.map(c => measure(now, c)), prior = old ? all.map(c => measure(old, c)) : null;
const sum = rs => Object.fromEntries(keys.map(k => [k, [rs.filter(r => r[k] > 0).length, rs.reduce((s, r) => s + r[k], 0)]]));
const lines = [`controllo dei ritratti: ${all.length} combinazioni`];
for (const k of keys) {
  const [n, p] = sum(after)[k];
  lines.push(`${k}: ${n} combinazioni, ${p} pixel` + (prior ? ` (prima ${sum(prior)[k][0]} combinazioni, ${sum(prior)[k][1]} pixel)` : ""));
}
const worst = after.map(r => ({ r, s: keys.reduce((s, k) => s + r[k], 0) })).filter(w => w.s > 0).sort((a, b) => b.s - a.s);
lines.push("le peggiori ora:", ...worst.slice(0, 25).map(w => `  ${w.r.code}  ` + keys.filter(k => w.r[k]).map(k => `${k} ${w.r[k]}`).join(", ")));
console.log(lines.join("\n"));
writeFileSync(join(dir, "controllo.txt"), lines.join("\n") + "\n");
writeFileSync(join(dir, "controllo.json"), JSON.stringify({ after, prior }));

if (old) {
  const pick = (process.env.RITRATTI_CASI || "").split(",").filter(Boolean);
  for (const k of keys) prior.map((r, i) => ({ r, i })).filter(w => w.r[k] > 0).sort((a, b) => b.r[k] - a.r[k]).slice(0, 6).forEach(w => pick.includes(all[w.i]) || pick.push(all[w.i]));
  const s = 3, cw = 2 * 40 * s + 18, ch = 71 * s + 10, cols = 6, sh = sheet(cols * cw, Math.ceil(pick.length / cols) * ch + 4);
  pick.forEach((code, k) => {
    const x = (k % cols) * cw, y = ((k / cols) | 0) * ch;
    sh.face(still(old, recipe(old, code)), 0, x, y, s);
    sh.face(still(now, recipe(now, code)), 0, x + 40 * s + 4, y, s);
  });
  sh.save(join(dir, "prima-dopo.png"));
  writeFileSync(join(dir, "prima-dopo.txt"), pick.map((c, k) => `${k + 1}. ${c}`).join("\n") + "\n");
  console.log(`prima e dopo: ${pick.length} casi in ${join(dir, "prima-dopo.png")}`);
}
