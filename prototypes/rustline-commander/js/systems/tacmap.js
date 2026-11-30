// PROTOTYPE - NOT FOR PRODUCTION
// Question: guidare il carro, anticipare la torretta lenta e dirigere squadre fragili entro il raggio radio su un terreno che si sbriciola è divertente per un run da 15-20 minuti?
// Date: 2026-11-30
// The tactical map (iteration 149, design "Mappe e IA", approved by the director: "le mappe producono conflitto,
// opportunità, coperture, strettoie, vie di fuga, sentieri nascosti per cogliere di sorpresa il nemico o aggirarlo,
// ottenere intelligence e accedere a zone nascoste"). Built once with the map: zones of 4 m cells (open plain, rough,
// forest, town, high ground, water), the overlooks (natural heights that see far), the chokepoints on the road, a hidden
// trail from the start to the exit, the ambush posts over the chokepoints, each camp's fallback, hidden caches and the
// mine spots. The AI and the exploration read it (js/systems/intel.js, js/tactics.js) instead of scanning cells.
'use strict';

/** The zones of the tactical map, one per 4 m cell. */
const ZONE = { plain: 0, rough: 1, forest: 2, urban: 3, high: 4, water: 5 };
const ZONE_NAME = ['pianura', 'terreno rotto', 'bosco', 'abitato', 'altura', 'acqua'];

/** The tactical map's zone at world (x,z), or -1 off the map. */
function zoneAt(x, z) {
  const T = world.tac; if (!T) return -1;
  const cx = Math.floor(x / T.C), cz = Math.floor(z / T.C); if (cx < 0 || cz < 0 || cx >= T.M || cz >= T.M) return -1;
  return T.zone[cx + T.M * cz];
}

/** Builds world.tac after the map is finished (order 110, after the patrols). */
function buildTacMap(G) {
  const N = world.N, C = 4, M = Math.ceil(N / C), gr = world.groundRaw, sites = G.sites || world.sites; // (world.sites is set when the last step is done)
  const T = { C, M, zone: new Uint8Array(M * M), h: new Float32Array(M * M), overlooks: [], chokes: [], trail: [], ambush: [], caches: [], mines: [] };
  world.tac = T;
  if (!gr || !sites) return;
  const bld = new Uint8Array(N * N);
  for (const b of world.buildings || []) for (let z = Math.max(0, b.z0); z < Math.min(N, b.z0 + b.d); z++) for (let x = Math.max(0, b.x0); x < Math.min(N, b.x0 + b.w); x++) bld[x + N * z] = 1;
  const wet = i => world.wcls && world.wcls[i] >= 2;
  // 1. each cell: its height, water, trees, buildings, roughness
  const dry = [];
  for (let cz = 0; cz < M; cz++) for (let cx = 0; cx < M; cx++) {
    let n = 0, sh = 0, w = 0, t = 0, b = 0, lo = 1e9, hi = -1e9;
    for (let z = cz * C; z < Math.min(N, cz * C + C); z++) for (let x = cx * C; x < Math.min(N, cx * C + C); x++) {
      const i = x + N * z, g = gr[i]; n++; sh += g; if (wet(i)) w++; if (treeAt(i) === 2) t++; if (bld[i]) b++;
      if (g < lo) lo = g; if (g > hi) hi = g;
    }
    const k = cx + M * cz; T.h[k] = sh / n;
    T.zone[k] = w >= n * 0.5 ? ZONE.water : b >= n * 0.12 ? ZONE.urban : t >= n * 0.1 ? ZONE.forest : hi - lo > 2 ? ZONE.rough : ZONE.plain;
    if (T.zone[k] !== ZONE.water) dry.push(T.h[k]);
  }
  dry.sort((a, b) => a - b);
  const hq = q => dry[Math.min(dry.length - 1, Math.floor(dry.length * q))] || 0;
  const around = (k, r) => { const cx = k % M, cz = (k / M) | 0; let s = 0, n = 0; for (let z = Math.max(0, cz - r); z <= Math.min(M - 1, cz + r); z++) for (let x = Math.max(0, cx - r); x <= Math.min(M - 1, cx + r); x++) { s += T.h[x + M * z]; n++; } return s / n; };
  const high = hq(tune.tac_high_q);
  for (let k = 0; k < M * M; k++) if (T.zone[k] !== ZONE.water && T.zone[k] !== ZONE.urban && T.h[k] >= high && T.h[k] - around(k, 3) >= 1.2) T.zone[k] = ZONE.high;
  const st = sites.start, ex = sites.fortress, camps = sites.camps || [];
  const farFrom = (x, z, L) => L.every(([px, pz, r]) => Math.hypot(x - px, z - pz) >= r);
  const standOn = (x, z) => inMap(x, z) && walkable(x, z) && !shallow(x + 0.5, z + 0.5) && !bld[x + N * z] && treeAt(x + N * z) !== 2;
  // 2. the overlooks: the cells that stand well over the land round them, spread out, off the start
  const cand = [];
  for (let k = 0; k < M * M; k++) {
    if (T.zone[k] === ZONE.water || T.zone[k] === ZONE.urban) continue;
    const prom = T.h[k] - around(k, 6); if (prom < tune.tac_overlook_prom) continue;
    cand.push({ k, prom });
  }
  cand.sort((a, b) => b.prom - a.prom);
  for (const c of cand) {
    if (T.overlooks.length >= tune.tac_overlooks) break;
    const cx = c.k % M, cz = (c.k / M) | 0;
    let best = null; // the highest cell of the block a man can stand on
    for (let z = cz * C; z < Math.min(N, cz * C + C); z++) for (let x = cx * C; x < Math.min(N, cx * C + C); x++) if (standOn(x, z) && (!best || gr[x + N * z] > best.h)) best = { x: x + 0.5, z: z + 0.5, h: gr[x + N * z] };
    if (!best || !farFrom(best.x, best.z, [[st.x, st.z, 30], ...T.overlooks.map(o => [o.x, o.z, tune.tac_overlook_gap])])) continue;
    T.overlooks.push({ x: best.x, z: best.z, h: best.h, prom: c.prom, used: false });
  }
  // 3. the chokepoints on the road: where the way is narrow across it (water, rock walls, houses, trees on both sides);
  // if none is narrow enough, the narrowest stretches still are the places to watch
  const blocked = (i, h0) => !walkable(i % N, (i / N) | 0) || bld[i] || treeAt(i) === 2 || Math.abs(gr[i] - h0) >= tune.map_cliff;
  const width = [];
  for (const P of sites.roadPaths || []) for (let j = 4; j < P.length - 4; j += 3) {
    const [x, z] = P[j], [ax, az] = P[j - 3], [bx, bz] = P[j + 3], L = Math.hypot(bx - ax, bz - az) || 1, px = -(bz - az) / L, pz = (bx - ax) / L, h0 = gr[x + N * z];
    let w = 1;
    for (const s of [1, -1]) for (let r = 1; r <= 14; r++) { const xx = Math.round(x + px * r * s), zz = Math.round(z + pz * r * s); if (!inMap(xx, zz) || blocked(xx + N * zz, h0)) break; w++; }
    width.push({ x: x + 0.5, z: z + 0.5, w });
  }
  width.sort((a, b) => a.w - b.w);
  for (const c of width) {
    if (T.chokes.length >= 4 || c.w > (T.chokes.length < 2 ? tune.tac_choke_w * 1.8 : tune.tac_choke_w)) continue;
    if (!farFrom(c.x, c.z, [[st.x, st.z, 35], [ex.x, ex.z, 20], ...camps.map(cp => [cp.x, cp.z, padR(cp) + 14]), ...T.chokes.map(o => [o.x, o.z, 40])])) continue;
    T.chokes.push({ x: c.x, z: c.z, width: c.w });
  }
  // 4. the hidden trail: from the start to the exit on foot, through the woods and the low ground, away from the
  // road and the camps (a 2 m grid; the road's eyes cost, open ground costs a little, trees are cheap)
  const G2 = Math.ceil(N / 2), rd = new Float32Array(G2 * G2).fill(99), Q = [];
  for (let z = 0; z < G2; z++) for (let x = 0; x < G2; x++) { const i = x * 2 + N * z * 2; if (inMap(x * 2, z * 2) && world.road[i]) { rd[x + G2 * z] = 0; Q.push(x + G2 * z); } }
  for (let q = 0; q < Q.length; q++) { const c = Q[q], cx = c % G2, cz = (c / G2) | 0; for (const [a, b] of [[1, 0], [-1, 0], [0, 1], [0, -1]]) { const x = cx + a, z = cz + b; if (x < 0 || z < 0 || x >= G2 || z >= G2) continue; const n = x + G2 * z; if (rd[n] <= rd[c] + 2) continue; rd[n] = rd[c] + 2; if (rd[n] < 30) Q.push(n); } }
  T.roadD = rd; T.G2 = G2;
  const node = (x, z) => x + G2 * z, cell = c => [(c % G2) * 2, ((c / G2) | 0) * 2];
  // (loose: the second try, when the first found no way on foot: it wades shallow water, crosses on the bridges and
  // takes steps of 3, all dear, so the trail still exists on a map cut by a river or a ridge)
  let loose = false;
  const hh = i => world.road[i] === 2 ? world.hmap[i] : gr[i]; // a bridge's deck, not the bed under it
  const cost = (c, n) => {
    const [x, z] = cell(n), [px, pz] = cell(c), i = x + N * z; if (!inMap(x, z) || bld[i]) return -1;
    const wade = shallow(x + 0.5, z + 0.5) && world.road[i] !== 2;
    if (!(walkable(x, z) || (loose && world.road[i])) || (wade && !loose)) return -1;
    const dh = Math.abs(hh(i) - hh(px + N * pz)); if (dh > (loose ? 3 : 2)) return -1;
    let k = wade ? 4 : dh > 2 ? 3 : 1; const zn = zoneAt(x, z);
    if (rd[n] < 14) k += (14 - rd[n]) * 0.6; // seen from the road
    for (const cp of camps) { const d = Math.hypot(x - cp.x, z - cp.z) - padR(cp); if (d < 28) k += (28 - d) * 0.5; }
    if (zn === ZONE.forest) k *= 0.55; else if (zn === ZONE.plain) k *= 1.6; else if (zn === ZONE.high) k *= 1.2;
    return k;
  };
  const s0 = node(Math.floor(st.x / 2), Math.floor(st.z / 2)), s1 = node(Math.floor(ex.x / 2), Math.floor(ex.z / 2));
  const [tx, tz] = cell(s1);
  for (const lz of [false, true]) {
  loose = lz;
  const g = new Float32Array(G2 * G2).fill(1e9), from = new Int32Array(G2 * G2).fill(-1), closed = new Uint8Array(G2 * G2), heap = new MinHeap();
  g[s0] = 0; heap.push(s0, 0); let it = 0;
  let end = -1;
  while (heap.size && it++ < 400000) { // (the weak pull toward the exit lets it wander the woods: room for every cell's few pushes)
    const c = heap.pop(); if (closed[c]) continue; closed[c] = 1;
    const [qx, qz] = cell(c); if (Math.hypot(qx - tx, qz - tz) < 8) { end = c; break; } // by the exit (its own walls stand on it)
    const cx = c % G2, cz = (c / G2) | 0;
    for (let dz = -1; dz <= 1; dz++) for (let dx = -1; dx <= 1; dx++) {
      if (!dx && !dz) continue; const x = cx + dx, z = cz + dz; if (x < 1 || z < 1 || x >= G2 - 1 || z >= G2 - 1) continue;
      const n = node(x, z); if (closed[n]) continue; const k = cost(c, n); if (k < 0) continue;
      const ng = g[c] + k * (dx && dz ? 1.414 : 1);
      if (ng < g[n]) { g[n] = ng; from[n] = c; heap.push(n, ng + Math.hypot(tx - x * 2, tz - z * 2) * 0.35); }
    }
  }
  if (end >= 0) { const path = []; for (let c = end; c >= 0; c = from[c]) { const [x, z] = cell(c); path.push({ x: x + 1, z: z + 1 }); } T.trail = path.reverse(); break; }
  }
  // 5. the ambush posts: over each chokepoint, 9-15 m off the road, on ground as high, with cover and a line to the road
  for (const ch of T.chokes) {
    const g0 = gr[Math.floor(ch.x) + N * Math.floor(ch.z)]; let best = null;
    for (let a = 0; a < 16; a++) for (const r of [9, 12, 15]) {
      const x = Math.floor(ch.x + Math.cos(a / 16 * 6.283) * r), z = Math.floor(ch.z + Math.sin(a / 16 * 6.283) * r);
      if (!standOn(x, z) || world.road[x + N * z]) continue;
      const h = gr[x + N * z], up = h - g0; if (up < -0.5) continue;
      let cov = 0; for (const [ox, oz] of [[1, 0], [-1, 0], [0, 1], [0, -1]]) cov += coverQuality(x + ox, z + oz, h);
      if (!lineClear(x + 0.5, h + 1.5, z + 0.5, ch.x, g0 + 1.2, ch.z)) continue;
      const s = cov * 2 + Math.min(up, 4) + (zoneAt(x, z) === ZONE.forest ? 2 : 0) - r * 0.05;
      if (!best || s > best.s) best = { x: x + 0.5, z: z + 0.5, s, face: Math.atan2(ch.x - x, ch.z - z), choke: ch };
    }
    if (best) T.ambush.push(best);
  }
  // 6. each camp's fallback: 20-30 m from it, away from the start, with cover; where its men retreat in order
  for (const c of camps) {
    const a0 = Math.atan2(c.x - st.x, c.z - st.z), gc = gr[Math.floor(c.x) + N * Math.floor(c.z)]; let best = null;
    for (let k = -3; k <= 3; k++) for (const r of [20, 25, 30]) {
      const a = a0 + k * 0.35, x = Math.floor(c.x + Math.sin(a) * r), z = Math.floor(c.z + Math.cos(a) * r);
      if (!standOn(x, z)) continue;
      const h = gr[x + N * z]; let cov = 0; for (const [ox, oz] of [[1, 0], [-1, 0], [0, 1], [0, -1], [1, 1], [-1, -1]]) cov += coverQuality(x + ox, z + oz, h);
      const s = cov + (h - gc) * 0.5 - Math.abs(k) * 0.3;
      if (!best || s > best.s) best = { x: x + 0.5, z: z + 0.5, s };
    }
    c.fallback = best;
  }
  // 7. hidden caches: off the road, away from the camps and the start, in the woods or up high, near the trail if it can
  const cc = [], tp = T.trail.filter((_, i) => i % 3 === 0);
  for (let k = 0; k < M * M; k++) {
    const zn = T.zone[k]; if (zn !== ZONE.forest && zn !== ZONE.high && zn !== ZONE.rough) continue;
    const x = (k % M) * C + 2, z = ((k / M) | 0) * C + 2; if (!standOn(x, z)) continue;
    if (rd[node(Math.floor(x / 2), Math.floor(z / 2))] < tune.tac_cache_road) continue;
    if (!farFrom(x, z, [[st.x, st.z, 45], [ex.x, ex.z, 30], ...camps.map(c2 => [c2.x, c2.z, padR(c2) + 30])])) continue;
    let dT = 99; for (const p of tp) dT = Math.min(dT, Math.hypot(p.x - x, p.z - z));
    cc.push({ x: x + 0.5, z: z + 0.5, s: (dT < 12 ? 3 : 0) + (zn === ZONE.high ? 1 : 0) + rng() * 2 });
  }
  cc.sort((a, b) => b.s - a.s);
  for (const c of cc) { if (T.caches.length >= tune.tac_caches) break; if (farFrom(c.x, c.z, T.caches.map(o => [o.x, o.z, 50]))) T.caches.push({ x: c.x, z: c.z, found: false }); }
  // 8. the mine spots: on the road at the chokepoints, and where the road passes a camp (more with the sector's tier)
  const tier = (world.spec && world.spec.tier) || 1, cap = tier <= 1 ? 1 : tier * 2;
  for (const ch of T.chokes) if (T.mines.length < cap && rng() < 0.75) T.mines.push({ x: ch.x, z: ch.z, kind: 'at' });
  for (const c of camps) {
    if (T.mines.length >= cap || rng() > 0.55) continue;
    let best = null; for (const P of sites.roadPaths || []) for (const [x, z] of P) { const d = Math.hypot(x - c.x, z - c.z); if (d > padR(c) + 6 && (!best || d < best.d)) best = { x: x + 0.5, z: z + 0.5, d }; }
    if (best && farFrom(best.x, best.z, [[st.x, st.z, 40], ...T.mines.map(m => [m.x, m.z, 12])])) T.mines.push({ x: best.x, z: best.z, kind: 'ied' });
  }
}
registerWorldStep('tacmap', { order: 110, run: buildTacMap });
