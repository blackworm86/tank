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
 * bank meets the deck (the abutments). The kind by the span (B8, iteration 137): wood, concrete or a steel truss,
 * its bays, piers, edges and abutments the tiles of its kit (bridgeKit), worn by rule A8 (bridgeWear).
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
  const spanC = B.filter(c => !ab.has(c));
  let mx = 0, mz = 0; for (const c of spanC) { mx += c % N + 0.5; mz += ((c / N) | 0) + 0.5; } mx /= spanC.length; mz /= spanC.length;
  let cxx = 0, czz = 0, cxz = 0;
  for (const c of spanC) { const dx = c % N + 0.5 - mx, dz = ((c / N) | 0) + 0.5 - mz; cxx += dx * dx; czz += dz * dz; cxz += dx * dz; }
  const ang = axis ? Math.atan2(axis.uz, axis.ux) : 0.5 * Math.atan2(2 * cxz, cxx - czz), u0 = Math.cos(ang), u1 = Math.sin(ang);
  const sOf = (x, z) => (x - mx) * u0 + (z - mz) * u1, tOf = (x, z) => -(x - mx) * u1 + (z - mz) * u0;
  let sMin = 1e9, sMax = -1e9, tMin = 1e9, tMax = -1e9;
  for (const c of B) { if (ab.has(c)) continue; const x = c % N + 0.5, z = ((c / N) | 0) + 0.5, s = sOf(x, z), t = tOf(x, z); sMin = Math.min(sMin, s); sMax = Math.max(sMax, s); tMin = Math.min(tMin, t); tMax = Math.max(tMax, t); }
  const tA = tMin - 0.65, tB = tMax + 0.65, s0 = sMin + 0.2, s1 = sMax - 0.2, len = sMax - sMin + 1;
  // Architecture rule B8 (iteration 137): the kind by the span - wood up to bridge_wood_len, concrete up to
  // bridge_steel_len, a steel truss beyond (or now and then over a long concrete span); the city builds no wooden ones
  const city = world.layout === 'city';
  const kind = len > tune.bridge_steel_len || (len > tune.bridge_wood_len && rng() < tune.bridge_steel) ? 3 : len > tune.bridge_wood_len || city || rng() < tune.bridge_conc ? 2 : 1;
  const K = bridgeKit(kind);
  // the structure: from the lowest bed to the kit's top over the highest deck, over the deck and railing columns
  const cols = new Set([...B, ...rails.keys()]);
  let x0 = N, z0 = N, x1 = -1, z1 = -1, lo = VH, top = 0;
  for (const c of cols) {
    const x = c % N, z = (c / N) | 0; x0 = Math.min(x0, x); z0 = Math.min(z0, z); x1 = Math.max(x1, x); z1 = Math.max(z1, z);
    lo = Math.min(lo, inB.has(c) ? bridgeBed(G, c) : hi[c]); top = Math.max(top, inB.has(c) ? hi[c] : rails.get(c));
  }
  const above = Math.ceil(K.above) + 1;
  if (top + above >= VH) return;
  const S = newStruct(x0, z0, x1 - x0 + 1, z1 - z0 + 1, lo, top + above - lo, 0, cols);
  S.bridge = kind;
  const set = (fx, fy, fz, m) => { if (fy >= 0 && fy < S.sy) sset(S, fx, fy, fz, m); };
  // the bays: whole tiles from end to end (stretched a little to fit), a pier at every pierEvery-th joint; A8: one bay
  // now and then came down and was bridged again with the kit's mended bay
  const wear = tune.bridge_wear, sid = Math.floor(rng() * 9999), span = s1 - s0, nS = Math.max(1, Math.round(span / K.L)), stS = span / nS, kU = K.L / stS;
  const rebuilt = nS >= 2 && rng() < tune.bridge_rebuilt ? Math.floor(rng() * nS) : -1;
  const tMid = (tA + tB) / 2, h = (a, b) => hash2(a, b, sid), Tl = K.tiles;
  for (let fz = 0; fz < S.sz; fz++) for (let fx = 0; fx < S.sx; fx++) {
    const cx = (fx / F) | 0, cz = (fz / F) | 0; if (!S.own[cx + S.w * cz]) continue;
    const i = S.x0 + cx + N * (S.z0 + cz), deck = inB.has(i);
    const px = S.x0 + (fx + 0.5) / F, pz = S.z0 + (fz + 0.5) / F, s = sOf(px, pz), t = tOf(px, pz);
    const D = deck ? hi[i] : rails.get(i), bed = deck ? bridgeBed(G, i) : hi[i];
    const T = (D - S.yb) * F, bot = (bed - S.yb) * F; // the deck's top fine layer is T - 1
    if (ab.has(i)) { // an abutment: the kit's wall on its faces toward the water, its fill inside, its cap on top
      const solid = (dx, dz) => { const ax = ((fx + dx) / F) | 0, az = ((fz + dz) / F) | 0, n = S.x0 + ax + N * (S.z0 + az); return fx + dx < 0 || fz + dz < 0 || fx + dx >= S.sx || fz + dz >= S.sz ? hi[n] >= H - 1 : ab.has(n) || inB.has(n) || hi[n] >= H - 1; };
      const face = !solid(1, 0) || !solid(-1, 0) || !solid(0, 1) || !solid(0, -1);
      for (let fy = bot; fy < T; fy++) set(fx, fy, fz, bridgeAbutCell(K, face, fx, fy, fz, T, h));
      continue;
    }
    const e = Math.min(t - tA, tB - t); // metres in from the nearer edge of the deck (below 0: outside it)
    if (e < -K.out) continue;
    const sl = Math.max(0, Math.min(span - 1e-4, s - s0)), k = Math.min(nS - 1, Math.floor(sl / stS)), u = (sl - k * stS) * kU, mend = k === rebuilt;
    // the nearest joint along the span, and whether a pier stands there (the ends are the abutments)
    const j = Math.round(sl / stS), dJ = (sl - j * stS) * kU, pier = j > 0 && j < nS && j % K.pierEvery === 0 && Math.abs(dJ) <= K.pierHalf;
    const capB = T + K.capY0 * F;
    for (let fy = Math.max(0, bot); fy < S.sy; fy++) {
      const y = (fy + 0.5 - T) / F;
      let m = 0;
      // the edge: kerb, railing, parapet or truss along each side (a truss's end panels lean in)
      if (e < K.edgeV) {
        let et = mend && Tl.mendEdge ? Tl.mendEdge : Tl.edge, ue = ((u % K.P) + K.P) % K.P;
        if (K.endPanel && (k === 0 || k === nS - 1) && Tl.edgeEnd) { et = Tl.edgeEnd; ue = k === 0 ? u : K.L - u; }
        m = kitCell(et, ue, e, y);
      }
      // the bay: deck, stringers, girders, floor beams
      if (!m && e >= 0) {
        const bt = mend && Tl.mend ? Tl.mend : Tl.bay;
        if (!(K.endPanel && (k === 0 || k === nS - 1) && y > 1.5 && (k === 0 ? u : K.L - u) < 0.5)) // no strut over a truss's sloping end
          m = kitCell(bt, u, (((t - tA) % K.SW) + K.SW) % K.SW, y);
      }
      // the pier: its cap across the deck, its columns (or wall) down to the bed, a footing at the bottom
      if (!m && pier && e >= 0) {
        if (fy >= capB) m = kitCell(Tl.cap, dJ, (((t - tA) % 1) + 1) % 1, y);
        else {
          const tc = ((((t - tMid) % K.CS) + K.CS * 1.5) % K.CS) - K.CS / 2, yc = (((capB - fy - 1) / F % K.colPeriod) + K.colPeriod) % K.colPeriod;
          m = kitCell(Tl.col, dJ, tc, K.colPeriod - yc - 0.5 / F);
          if (!m && K.foot && fy < bot + K.foot.h * F && Math.hypot(dJ, tc) < K.foot.r) m = FM[K.foot.mat];
        }
      }
      if (!m) continue;
      m = bridgeWear(K, m, u, e, y, k, t < tMid ? 1 : 0, fx, fy, fz, h, wear);
      if (m) set(fx, fy, fz, m);
    }
  }
  for (const c of cols) { world.wunder[c] = 1; if (inB.has(c)) { world.bkind[c] = S.bridge; world.bdeck[c] = hi[c]; } else world.wbed[c] = hi[c]; }
  projectStruct(S);
  world.bridges.push({ id: S.id, kind: S.bridge, kit: K.id, len: Math.round(len), rebuilt: rebuilt >= 0, cells: spanC.length, ab: ab.size, x: mx, z: mz });
}

// ---- The kits (iteration 137, architecture rule B8; tools/asset-pipeline/voxkit.py) ----------------------------------
/**
 * The kit of a bridge kind (1 wood, 2 concrete, 3 steel) from assets/vox/voxkits.js: its tiles decoded once, and what
 * the builder reads off them (edgeV: how far in from the edge the edge tile reaches; out: how far out; above: its top).
 */
function bridgeKit(kind) {
  const id = ['', 'bridge_wood', 'bridge_conc', 'bridge_steel'][kind], V0 = window.RL_VOX, K = V0 && V0.kits[id];
  if (!K) throw new Error('bridges.js: no kit ' + id + ' (assets/vox/voxkits.js: python tools/asset-pipeline/voxkit.py)');
  if (!K.ready) {
    const R = V0.res;
    for (const T of Object.values(K.tiles)) { const b = atob(T.c), c = new Uint8Array(b.length); for (let i = 0; i < b.length; i++) c[i] = b.charCodeAt(i); T.cells = c; T.R = R; }
    const E = K.tiles.edge; K.edgeV = E.v0 + E.nv / R; K.out = -E.v0;
    K.above = Math.max(...Object.values(K.tiles).map(T => T.y0 + T.ny / R)); K.id = id; K.ready = true;
  }
  return K;
}
/** The fine material of tile T at (u, v, y) metres in its own frame; 0 outside it or where it is empty. */
function kitCell(T, u, v, y) {
  const iu = Math.floor((u - T.u0) * T.R), iv = Math.floor((v - T.v0) * T.R), iy = Math.floor((y - T.y0) * T.R);
  if (iu < 0 || iv < 0 || iy < 0 || iu >= T.nu || iv >= T.nv || iy >= T.ny) return 0;
  return T.cells[iu + T.nu * (iv + T.nv * iy)];
}
/**
 * An abutment's fine cell (the kit's abut): on a face toward the water the wall (a crib of logs with posts every 2 m
 * on a wooden bridge, concrete with patches of the brick under it on the others), inside the fill (stones), the top
 * layer the cap the road runs over.
 */
function bridgeAbutCell(K, face, fx, fy, fz, T, h) {
  const A = K.abut, F = structRes();
  if (fy === T - 1) return FM[A.cap];
  if (!face) return FM[A.fill];
  if (A.post && ((fx + fz) % (2 * F) === 0)) return FM[A.post];
  if (A.post) return ((fy / (F >> 1)) | 0) % 2 ? FM[A.face] : FM.BEAM; // the crib's logs, two to a metre
  if (A.patch && h((fx >> 1) * 13 + (fy >> 1), (fz >> 1) + 5) < 0.12) return FM[A.patch];
  return FM[A.face];
}
/**
 * Architecture rule A8 on a kit's cell (iteration 87, now on the kits): planks gone, replaced or patched with tin; a
 * railing's stretch broken off or its top rail gone; steel plates over holes in the road; a parapet knocked down to a
 * stub with its rebar standing; steel rusting in patches. side: which side of the deck (each its own breaks).
 */
function bridgeWear(K, m, u, e, y, k, side, fx, fy, fz, h, wear) {
  const seg = Math.floor(u / K.P) + k * 17;
  if (m === FM.DECK && y > -0.25) {
    const hp = h(Math.floor(u * 4) + k * 101, 1);
    return hp < 0.06 * wear ? 0 : hp < 0.15 * wear ? FM.WOOD : hp < 0.19 * wear ? FM.METAL : m;
  }
  if (K.id === 'bridge_wood' && e < 0 && y > 0) { // the railing
    const hr = h(seg * 2 + side, 11);
    if (hr < 0.16 * wear) return y < 0.25 ? m : 0;
    if (hr < 0.5 * wear && y > 0.75) return 0;
    return m;
  }
  if (m === FM.ASPH) {
    const pa = Math.floor(u / 1.5) + k * 13, pb = Math.floor(e / 1.5);
    if (h(pa * 7 + pb, 31) < 0.14 * wear) return ((u / 1.5) % 1 < 0.17 || (e / 1.5) % 1 < 0.17) ? FM.RUST : FM.METAL;
    return m;
  }
  if (K.id === 'bridge_conc' && e < 0.5 && y > 0 && (m === FM.CONC || m === FM.RUBC)) { // the parapet knocked down here and there
    if (h(seg * 2 + side, 41) < 0.35 * wear) { if (y < 0.25 + (h(fx, fz + 43) < 0.5 ? 0.25 : 0)) return m; return (fx + fz) % 3 === 0 && y < 0.75 && h(fx, fz + 47) < 0.6 ? FM.RUST : 0; }
    return m;
  }
  if (m === FM.METAL && h((fx >> 1) * 7 + (fy >> 1) * 3, (fz >> 1) + 61) < 0.18 * wear) return FM.RUST;
  return m;
}
