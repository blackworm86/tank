// PROTOTYPE - NOT FOR PRODUCTION
// Question: guidare il carro, anticipare la torretta lenta e dirigere squadre fragili entro il raggio radio su un terreno che si sbriciola è divertente per un run da 15-20 minuti?
// Date: 2026-11-28
// The bridges (iteration 81): real bridges, apart from the land under them. Each stretch of road the roads
// carried over water (world.road 2) becomes a structure on the fine grid (js/structs.js): a wooden one (a deck
// of planks on joists and stringers, rows of piles down to the river bed, a railing of posts and rails) or a
// concrete one (a slab on girders, piers every few metres, a parapet). The river runs under it over its own bed;
// shells break it piece by piece, its statics bring down what loses its piles, and a span that falls leaves
// a ford of wreckage (bridgeRubble, js/world.js).
'use strict';

/**
 * Builds every bridge (order 65: after the columns, which fill a bridge's columns only up to the river bed).
 * world.wunder marks the columns a bridge stands over (its deck and its railings: the water runs under them),
 * world.bkind a deck's kind (1 wood, 2 concrete), world.bridges the list.
 */
function wgBridges(G) {
  const N = world.N, R = world.road;
  world.wunder = new Uint8Array(N * N); world.bkind = new Uint8Array(N * N); world.bdeck = new Uint8Array(N * N); world.bridges = [];
  const seen = new Uint8Array(N * N);
  for (let i0 = 0; i0 < N * N; i0++) {
    if (R[i0] !== 2 || seen[i0]) continue;
    const B = [i0]; seen[i0] = 1;
    for (let k = 0; k < B.length; k++) {
      const c = B[k], x = c % N, z = (c / N) | 0;
      for (const [a, b] of [[1, 0], [-1, 0], [0, 1], [0, -1]]) {
        const xx = x + a, zz = z + b; if (!inMap(xx, zz)) continue;
        const n = xx + N * zz; if (R[n] === 2 && !seen[n]) { seen[n] = 1; B.push(n); }
      }
    }
    if (B.length >= tune.bridge_min_cells) { bridgeBuild(G, B); continue; }
    // a crossing too small for a bridge (a puddle, a ditch): the road runs on as a causeway of earth
    for (const c of B) {
      const x = c % N, z = (c / N) | 0, h = G.hi[c];
      for (let y = groundOf(x, z); y < h; y++) world.vox[vi(x, y, z)] = y === h - 1 ? V.ROAD : V.DIRT;
      R[c] = 1; world.wbed[c] = 0; recomputeColumn(x, z);
    }
  }
}
registerWorldStep('bridges', { order: 65, run: wgBridges });

/** The river bed under a deck cell: the ground the road was carved over, at least 1 under the deck. */
function bridgeBed(G, c) { const h = G.hi[c], w = world.wbed[c]; return Math.max(1, Math.min(h - 1, w || h - 1)); }

/**
 * One bridge over the deck cells B (column indices). Its axis is the long axis of B (s along the span, t across);
 * a railing runs in the cells beside the deck that stand 2 or more below it (water, a low bank), none where the
 * bank meets the deck (the abutments). Concrete in the city, over a long span (bridge_conc_len) or by chance
 * (bridge_conc); wood otherwise.
 */
function bridgeBuild(G, Bin) {
  const N = world.N, R = world.road, hi = G.hi, F = structRes(), RW = Math.round(tune.road_half_width);
  // the crossings (js/world.js carveRoad: where the road's own line runs over the water): the deck is a corridor
  // the road's width along each, from bank to bank; the rest of the road's square brush over the water goes back
  // to being river
  const inBin = new Set(Bin), runs = (world.bruns || []).filter(r => inBin.has(r.a[0] + N * r.a[1]) || inBin.has(r.b[0] + N * r.b[1]));
  let B0 = Bin, axis = null;
  if (runs.length) {
    const lines = runs.map(r => { const ax = r.a[0] + 0.5, az = r.a[1] + 0.5, dx = r.b[0] - r.a[0], dz = r.b[1] - r.a[1], L = Math.hypot(dx, dz); return { ax, az, ux: L ? dx / L : 1, uz: L ? dz / L : 0, L }; });
    axis = lines.reduce((p, l) => (l.L > p.L ? l : p));
    const inside = c => { const x = c % N + 0.5, z = ((c / N) | 0) + 0.5; return lines.some(l => { const s = (x - l.ax) * l.ux + (z - l.az) * l.uz, t = -(x - l.ax) * l.uz + (z - l.az) * l.ux; return Math.abs(t) <= RW + 0.5 && s >= -RW - 1 && s <= l.L + RW + 1; }); };
    B0 = [];
    for (const c of Bin) {
      if (inside(c)) { B0.push(c); continue; }
      hi[c] = bridgeBed(G, c); R[c] = 0; world.wbed[c] = 0; // the river again
    }
    if (!B0.length) return;
  }
  // one level for the deck (the height most of it has: the road's run over the water, js/world.js carveRoad);
  // a cell off it where the road comes in from the land is part of the approach, an embankment of earth
  const cnt = new Map(); for (const c of B0) cnt.set(hi[c], (cnt.get(hi[c]) || 0) + 1);
  let H = hi[B0[0]]; for (const [h, n] of cnt) if (n > cnt.get(H) || (n === cnt.get(H) && h > H)) H = h;
  const B = [];
  for (const c of B0) {
    if (hi[c] === H) { B.push(c); continue; }
    const x = c % N, z = (c / N) | 0;
    if ([[1, 0], [-1, 0], [0, 1], [0, -1]].some(([a, b]) => inMap(x + a, z + b) && R[x + a + N * (z + b)] === 1)) {
      for (let y = groundOf(x, z); y < hi[c]; y++) world.vox[vi(x, y, z)] = y === hi[c] - 1 ? V.ROAD : V.DIRT;
      R[c] = 1; world.wbed[c] = 0; recomputeColumn(x, z);
    } else { hi[c] = H; B.push(c); }
  }
  if (!B.length) return;
  const inB = new Set(B);
  // the abutments: where the deck meets a road or the bank on the land, the corners of water or low bank between them are
  // filled up to the deck in masonry, from the bed, so a hull turning off the bridge onto that road has room and
  // never swings over the drop (iteration 81: the command tank wedged against its own railing there)
  const ab = new Set(), landRoad = n => { const x = n % N, z = (n / N) | 0; for (let b = -1; b <= 1; b++) for (let a = -1; a <= 1; a++) { const xx = x + a, zz = z + b; if (!(a || b) || !inMap(xx, zz)) continue; const m = xx + N * zz; if (R[m] === 1 || (!R[m] && !inB.has(m) && !ab.has(m) && hi[m] >= H - 1)) return true; } return false; }; // beside the road, or the bank at the deck's height
  for (let rep = 0; rep < 1; rep++) {
    const add = [];
    for (const c of [...B, ...ab]) {
      const x = c % N, z = (c / N) | 0;
      for (let b = -1; b <= 1; b++) for (let a = -1; a <= 1; a++) {
        const xx = x + a, zz = z + b; if ((!a && !b) || !inMap(xx, zz)) continue;
        const n = xx + N * zz; if (inB.has(n) || ab.has(n) || R[n] || world.sown[n] || hi[n] > H - 2) continue;
        if (landRoad(n)) add.push(n);
      }
    }
    for (const n of add) if (!ab.has(n)) { ab.add(n); world.wbed[n] = hi[n]; hi[n] = H; R[n] = 2; B.push(n); inB.add(n); }
  }
  // the railing cells and the deck height beside them
  const rails = new Map();
  for (const c of B) {
    const x = c % N, z = (c / N) | 0;
    for (let b = -1; b <= 1; b++) for (let a = -1; a <= 1; a++) {
      if (!a && !b) continue;
      const xx = x + a, zz = z + b; if (!inMap(xx, zz)) continue;
      const n = xx + N * zz; if (inB.has(n) || R[n] || world.sown[n]) continue;
      if (hi[n] > hi[c] - 2) continue; // the bank at the deck's height: an abutment
      rails.set(n, Math.max(rails.get(n) || 0, hi[c]));
    }
  }
  // the axis: the long axis of the deck cells
  const span = B.filter(c => !ab.has(c));
  let mx = 0, mz = 0; for (const c of span) { mx += c % N + 0.5; mz += ((c / N) | 0) + 0.5; } mx /= span.length; mz /= span.length;
  let cxx = 0, czz = 0, cxz = 0;
  for (const c of span) { const dx = c % N + 0.5 - mx, dz = ((c / N) | 0) + 0.5 - mz; cxx += dx * dx; czz += dz * dz; cxz += dx * dz; }
  const ang = axis ? Math.atan2(axis.uz, axis.ux) : 0.5 * Math.atan2(2 * cxz, cxx - czz), u0 = Math.cos(ang), u1 = Math.sin(ang);
  const sOf = (x, z) => (x - mx) * u0 + (z - mz) * u1, tOf = (x, z) => -(x - mx) * u1 + (z - mz) * u0;
  let sMin = 1e9, sMax = -1e9, tMin = 1e9, tMax = -1e9;
  for (const c of B) { if (ab.has(c)) continue; const x = c % N + 0.5, z = ((c / N) | 0) + 0.5, s = sOf(x, z), t = tOf(x, z); sMin = Math.min(sMin, s); sMax = Math.max(sMax, s); tMin = Math.min(tMin, t); tMax = Math.max(tMax, t); }
  const tA = tMin - 0.65, tB = tMax + 0.65, s0 = sMin + 0.2, s1 = sMax - 0.2, len = sMax - sMin + 1;
  const conc = world.layout === 'city' || len > tune.bridge_conc_len || rng() < tune.bridge_conc;
  // the structure: from the lowest bed to 2 m over the highest deck, over the deck and railing columns
  const cols = new Set([...B, ...rails.keys()]);
  let x0 = N, z0 = N, x1 = -1, z1 = -1, lo = VH, top = 0;
  for (const c of cols) {
    const x = c % N, z = (c / N) | 0; x0 = Math.min(x0, x); z0 = Math.min(z0, z); x1 = Math.max(x1, x); z1 = Math.max(z1, z);
    lo = Math.min(lo, inB.has(c) ? bridgeBed(G, c) : hi[c]); top = Math.max(top, inB.has(c) ? hi[c] : rails.get(c));
  }
  if (top + 2 >= VH) return;
  const S = newStruct(x0, z0, x1 - x0 + 1, z1 - z0 + 1, lo, top + 2 - lo, 0, cols);
  S.bridge = conc ? 2 : 1;
  const set = (fx, fy, fz, m) => { if (fy >= 0 && fy < S.sy) sset(S, fx, fy, fz, m); };
  // rows along the span from end to end, every `step` metres at most; posts across, every `step` metres from rail to rail
  const rowAt = (s, step, w) => { const n = Math.max(1, Math.round((s1 - s0) / step)), st = (s1 - s0) / n, k = Math.max(0, Math.min(n, Math.round((s - s0) / st))); return Math.abs(s - (s0 + k * st)) < w; };
  // Architecture rule A8 (iteration 87): every bridge is old and mended. The spans between rows of piles or piers;
  // one of them, now and then, came down and was bridged again (logs on a wooden bridge, steel girders under plates
  // on a concrete one). bridge_wear: how much is missing, broken or replaced.
  const wear = tune.bridge_wear, sid = Math.floor(rng() * 9999), nS = Math.max(1, Math.round((s1 - s0) / (conc ? tune.bridge_conc_span : tune.bridge_wood_span))), stS = (s1 - s0) / nS;
  const rebuilt = nS >= 2 && rng() < tune.bridge_rebuilt ? Math.floor(rng() * nS) : -1;
  const acrossAt = (t, step, w) => { const n = Math.max(1, Math.round((tB - tA) / step)), st = (tB - tA) / n, k = Math.max(0, Math.min(n, Math.round((t - tA) / st))); return Math.abs(t - (tA + k * st)) < w; };
  for (let fz = 0; fz < S.sz; fz++) for (let fx = 0; fx < S.sx; fx++) {
    const cx = (fx / F) | 0, cz = (fz / F) | 0; if (!S.own[cx + S.w * cz]) continue;
    const i = S.x0 + cx + N * (S.z0 + cz), deck = inB.has(i);
    const px = S.x0 + (fx + 0.5) / F, pz = S.z0 + (fz + 0.5) / F, s = sOf(px, pz), t = tOf(px, pz);
    const D = deck ? hi[i] : rails.get(i), bed = deck ? bridgeBed(G, i) : hi[i];
    const T = (D - S.yb) * F, bot = (bed - S.yb) * F; // the deck's top fine layer is T - 1
    if (ab.has(i)) { // an abutment: masonry from the bed up to the road (brick under a wooden bridge, concrete under a concrete one)
      for (let fy = bot; fy < T; fy++) set(fx, fy, fz, conc ? FM.CONC : FM.BRICK);
      continue;
    }
    if (t < tA - 0.15 || t > tB + 0.15) continue; // beyond the railing
    // where a deck cell beside stands lower, the slab reaches down to it: the steps of a deck are one piece
    let Tl = T; for (const [a, b] of [[1, 0], [-1, 0], [0, 1], [0, -1]]) { const n = i + a + N * b; if (inB.has(n) || rails.has(n)) Tl = Math.min(Tl, ((inB.has(n) ? hi[n] : rails.get(n)) - S.yb) * F); }
    for (let fy = Tl - 2; fy < T - 2; fy++) set(fx, fy, fz, conc ? FM.CONC : FM.BEAM);
    const railLine = Math.min(Math.abs(t - tA), Math.abs(t - tB)) < (conc ? 0.26 : 0.14);
    const k = Math.max(0, Math.min(nS - 1, Math.floor((s - s0) / stS))), inR = k === rebuilt && s > s0 + k * stS + 0.5 && s < s0 + (k + 1) * stS - 0.5;
    const side = t < 0 ? 1 : 0, pl = Math.floor((s - s0) * 4), h = (a, b) => hash2(a, b, sid);
    // (a deck's 1 m cell keeps at least 24 of its 64 fine cells wherever a plank or a slab is gone: it stays a road, struct_fill)
    if (!conc) {
      if (inR) { // the span rebuilt with logs laid across, 50 cm each, on a bed of beams
        set(fx, T - 3, fz, FM.BEAM); if (pl % 2 === 0) { set(fx, T - 1, fz, FM.WOOD); set(fx, T - 2, fz, FM.WOOD); } else set(fx, T - 2, fz, FM.BEAM);
      } else { // planks on joists: one gone here and there (the joist under it shows), some replaced with new wood or a sheet of tin
        const hp = h(pl, 1);
        if (hp < 0.06 * wear) { set(fx, T - 2, fz, FM.DECK); set(fx, T - 3, fz, FM.BEAM); }
        else { set(fx, T - 1, fz, hp < 0.15 * wear ? FM.WOOD : hp < 0.19 * wear ? FM.METAL : FM.DECK); set(fx, T - 2, fz, FM.DECK); }
      }
      if (rowAt(s, tune.bridge_wood_span, 0.26)) {
        set(fx, T - 3, fz, FM.BEAM); // a pile cap across
        if (acrossAt(t, 1.6, 0.26)) for (let fy = bot; fy < T - 3; fy++) set(fx, fy, fz, h(fy >> 2, pl + fz) < 0.08 ? FM.RUST : FM.BEAM); // a pile (50 cm) down to the bed, iron bands nailed on
      }
      if (railLine) { // posts and two rails: a stretch with the top rail gone, a stretch broken to a stub, the joints lashed with rope
        const post = rowAt(s, 1.5, 0.14), seg = Math.floor((s - s0) / 1.5), hr = h(seg * 2 + side, 11), gap = hr < 0.16 * wear, topGone = hr < 0.5 * wear;
        for (let fy = T; fy < T + 4; fy++) {
          if (gap) { if (post && fy === T) set(fx, fy, fz, FM.WOOD); continue; }
          if (post && fy < (topGone ? T + 3 : T + 4)) set(fx, fy, fz, (fy === T + 1 || fy === T + 3) && h(seg, side + 21) < 0.6 ? FM.HAY : FM.WOOD);
          else if (fy === T + 1 || (fy === T + 3 && !topGone)) set(fx, fy, fz, FM.WOOD);
        }
      }
    } else if (inR) { // the span came down and was bridged again: steel plates on girders, a steel railing
      set(fx, T - 1, fz, h(pl, 5) < 0.12 ? FM.RUST : FM.METAL);
      if (((t - tA) % 1 + 1) % 1 < 0.26) for (let fy = T - 4; fy < T - 1; fy++) set(fx, fy, fz, FM.RUST); // a girder every metre
      if (railLine) { const post = rowAt(s, 1.5, 0.14); for (let fy = T; fy < T + 4; fy++) if (post || fy === T + 3) set(fx, fy, fz, FM.RUST); }
    } else {
      // the slab: a hole patched with a steel plate here and there
      const pa = Math.floor((s - s0) / 1.5), pb = Math.floor((t - tA) / 1.5), plate = h(pa * 7 + pb, 31) < 0.14 * wear;
      const edge = plate && (((s - s0) / 1.5 % 1) < 0.17 || ((t - tA) / 1.5 % 1) < 0.17);
      set(fx, T - 1, fz, plate ? (edge ? FM.RUST : FM.METAL) : FM.CONC); set(fx, T - 2, fz, FM.CONC);
      if (rowAt(s, tune.bridge_conc_span, 0.45)) {
        set(fx, T - 3, fz, FM.CONC); // the pier's head
        if (acrossAt(t, 2.6, 0.45) && t > tA - 0.05 && t < tB + 0.05) for (let fy = bot; fy < T - 3; fy++) set(fx, fy, fz, h(fx * 31 + fy, fz + 7) < 0.05 * wear ? FM.RUST : FM.CONC); // a pier, spalled to its rebar here and there
      }
      if (railLine) { // the parapet: stretches knocked down to a ragged stub with the rebar standing out of it
        const seg = Math.floor((s - s0) / 2), hr = h(seg * 2 + side, 41);
        if (hr < 0.35 * wear) { const stub = T + (h(fx, fz + 43) < 0.5 ? 1 : 0); for (let fy = T; fy < stub; fy++) set(fx, fy, fz, FM.CONC); if ((fx + fz) % 3 === 0 && h(fx, fz + 47) < 0.6) for (let fy = stub; fy < T + 2 + (h(fx, fz) < 0.5 ? 1 : 0); fy++) set(fx, fy, fz, FM.RUST); }
        else for (let fy = T; fy < T + 3; fy++) set(fx, fy, fz, fy === T + 2 && h(fx * 3, fz + 49) < 0.15 ? 0 : FM.CONC);
      }
    }
  }
  for (const c of cols) { world.wunder[c] = 1; if (inB.has(c)) { world.bkind[c] = S.bridge; world.bdeck[c] = hi[c]; } else world.wbed[c] = hi[c]; }
  projectStruct(S);
  world.bridges.push({ id: S.id, kind: S.bridge, len: Math.round(len), rebuilt: rebuilt >= 0, cells: span.length, ab: ab.size, x: mx, z: mz });
}
