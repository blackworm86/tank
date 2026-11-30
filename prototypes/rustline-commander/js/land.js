// PROTOTYPE - NOT FOR PRODUCTION
// Question: guidare il carro, anticipare la torretta lenta e dirigere squadre fragili entro il raggio radio su un terreno che si sbriciola è divertente per un run da 15-20 minuti?
// Date: 2026-11-28
// The natural land (iteration 80), built before anything human: the rolling ground warped so it never looks
// gridded, mountains, the mesa, the geography's ridges and plateaus, worn down by rain (droplet erosion), then
// the water's beds: a river that runs downhill from the high end of the map to the low one (its surface drops
// along its course), lakes sunk in the low ground, ponds in the hollows. The levels the water will stand at are
// G.wt (world.wgen): the settlements (js/world.js, js/biomes.js) read them to keep dry and to bridge.
'use strict';

/** A local seeded generator (the erosion's many draws leave the game's rng() stream alone). */
function landRng(seed) {
  let s = (seed >>> 0) || 1;
  return () => { s = (s + 0x6D2B79F5) | 0; let t = Math.imul(s ^ (s >>> 15), 1 | s); t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t; return ((t ^ (t >>> 14)) >>> 0) / 4294967296; };
}
/** The nearest point of a polyline of [x, z, t] to (x, z): [its distance, its t]. */
function distT(pts, x, z) {
  let best = 1e18, bt = 0;
  for (let i = 0; i < pts.length; i++) { const p = pts[i], dx = p[0] - x, dz = p[1] - z, d = dx * dx + dz * dz; if (d < best) { best = d; bt = p[2]; } }
  return [Math.sqrt(best), bt];
}
/** A river's water surface at t along its course (R.up at its source, R.down where it leaves the map). */
function riverLevel(R, t) { const u = R.flip ? 1 - t : t; return R.up + (R.down - R.up) * u; }

/** The long lines: the river's course (meandering), the mesa and its canyon, the fords. */
function wgWater(G) {
  const { N, ns, SC, EC } = G;
  const wideRiver = world.geos.some(g => GEOS[g].wideRiver);
  // a meandering line in canonical space: a long bend, a shorter one on it, and noise
  const poly = (ax, az, bx, bz, wig, freq, s, n) => {
    const pts = [], L = Math.hypot(bx - ax, bz - az), px = -(bz - az) / L, pz = (bx - ax) / L;
    const ph = rng() * 6.28, ph2 = rng() * 6.28;
    for (let i = 0; i <= n; i++) {
      const t = i / n, off = Math.sin(t * freq + ph) * wig + Math.sin(t * freq * 2.3 + ph2) * wig * 0.35 + (vnoise(t * 4, 0.5, s) - 0.5) * wig * 1.4;
      pts.push([ax + (bx - ax) * t + px * off, az + (bz - az) * t + pz * off, t]);
    }
    return pts;
  };
  // the river crosses the way somewhere between a third and two thirds of it, at a slant of its own (or there is none)
  const rt = 0.35 + rng() * 0.3, rb = (rng() - 0.5) * 1.3, rmx = SC[0] + (EC[0] - SC[0]) * rt, rmz = SC[1] + (EC[1] - SC[1]) * rt;
  const rdir = [Math.cos(-Math.PI / 4 + rb), Math.sin(-Math.PI / 4 + rb)], RL = N * 0.95;
  const river = wideRiver || rng() < tune.river_chance ? poly(rmx - rdir[0] * RL, rmz - rdir[1] * RL, rmx + rdir[0] * RL, rmz + rdir[1] * RL, 11, 7, ns + 3, 320) : [];
  const mesa = poly(N * 0.3, N * 1.1, N * 1.1, N * 0.3, 5, 4, ns + 4, 160);
  const canyon = poly(N * 0.5, N * 0.5, N * 0.9, N * 0.9, 7, 7, ns + 5, 120);
  const wide = wideRiver && river.length > 0, fords = wide ? [river[Math.floor(river.length * (0.3 + rng() * 0.12))], river[Math.floor(river.length * (0.6 + rng() * 0.12))]] : [];
  // every river can be forded somewhere (iteration 57): a narrow one gets river_fords fords spread along the way
  const nf = Math.round(tune.river_fords);
  if (!wide && river.length) for (let k = 0; k < nf; k++) fords.push(river[Math.floor(river.length * (0.36 + (k + 0.2 + rng() * 0.6) * 0.28 / nf))]);
  world.fords = fords; // in canonical space (G.canon): for checks
  Object.assign(G, { river, mesa, canyon, lakes: [], wide, fords });
}

/**
 * Rain wearing the land (droplet erosion, iteration 80): each drop runs downhill with some inertia, picks up
 * soil where it speeds up and drops it where it slows, so hillsides get gullies and spurs and the valley floors
 * fill in. amount 0 is off; no cell sinks more than land_erode_max metres or rises more than 0.6 of it.
 */
function landErode(H, N, seed, amount) {
  if (amount <= 0) return;
  const R = landRng(seed), drops = Math.round(N * N * 0.45 * amount), H0 = Float32Array.from(H);
  const inertia = 0.35, capK = 5, minSlope = 0.02, erodeK = 0.35, depositK = 0.3, evap = 0.025, grav = 4, maxSteps = 48;
  const put = (i, fx, fz, v) => { H[i] += v * (1 - fx) * (1 - fz); H[i + 1] += v * fx * (1 - fz); H[i + N] += v * (1 - fx) * fz; H[i + N + 1] += v * fx * fz; };
  for (let k = 0; k < drops; k++) {
    let x = 1 + R() * (N - 3), z = 1 + R() * (N - 3), dx = 0, dz = 0, sp = 1, w = 1, sed = 0;
    for (let s = 0; s < maxSteps; s++) {
      const ix = x | 0, iz = z | 0, fx = x - ix, fz = z - iz, i = ix + N * iz;
      const a = H[i], b = H[i + 1], c = H[i + N], d = H[i + N + 1];
      const gx = (b - a) * (1 - fz) + (d - c) * fz, gz = (c - a) * (1 - fx) + (d - b) * fx;
      const h0 = a * (1 - fx) * (1 - fz) + b * fx * (1 - fz) + c * (1 - fx) * fz + d * fx * fz;
      dx = dx * inertia - gx * (1 - inertia); dz = dz * inertia - gz * (1 - inertia);
      const L = Math.hypot(dx, dz); if (L < 1e-6) break;
      dx /= L; dz /= L;
      const nx = x + dx, nz = z + dz; if (nx < 1 || nz < 1 || nx >= N - 2 || nz >= N - 2) break;
      const jx = nx | 0, jz = nz | 0, gx2 = nx - jx, gz2 = nz - jz, j = jx + N * jz;
      const h1 = H[j] * (1 - gx2) * (1 - gz2) + H[j + 1] * gx2 * (1 - gz2) + H[j + N] * (1 - gx2) * gz2 + H[j + N + 1] * gx2 * gz2;
      const dh = h1 - h0, cap = Math.max(-dh, minSlope) * sp * w * capK;
      if (sed > cap || dh > 0) { const amt = dh > 0 ? Math.min(dh, sed) : (sed - cap) * depositK; sed -= amt; put(i, fx, fz, amt); }
      else { const amt = Math.min((cap - sed) * erodeK, -dh); put(i, fx, fz, -amt); sed += amt; }
      sp = Math.sqrt(Math.max(0, sp * sp - dh * grav)); w *= 1 - evap; x = nx; z = nz;
      if (w < 0.05) break;
    }
  }
  const M = tune.land_erode_max;
  for (let i = 0; i < N * N; i++) H[i] = Math.max(H0[i] - M, Math.min(H0[i] + M * 0.6, H[i]));
}

/**
 * The relief: the bones (warped rolling ground, mountains, the mesa, the geography), worn by rain, then the
 * water's beds cut into it (the river valley falling along its course, the fords, the lakes in the low ground),
 * the shape's rock walls, and the soft blurs. Sets G.Hf, G.wt (the level the water stands at near each cell,
 * -1 where none), G.wriv (the river's own cells, which hold their level) and G.lakes.
 */
function wgRelief(G) {
  const { P, N, WL, ns, C, canon, real, GS, river, mesa, canyon, wide, fords, SC, EC } = G;
  const SH = SHAPES[world.shape], wallK = SH && SH.wall ? (cx, cz) => SH.wall(cx, cz, N, ns, C) : () => 0;
  const Hf = new Float32Array(N * N), wt = new Float32Array(N * N).fill(-1), wriv = new Uint8Array(N * N);
  const warp = tune.land_warp;
  // 1. the bones
  for (let z = 0; z < N; z++) for (let x = 0; x < N; x++) {
    const [cx, cz] = canon(x, z);
    const wx = cx + (fbm(cx / 45, cz / 45, ns + 71, 3) - 0.5) * warp, wz = cz + (fbm(cx / 45, cz / 45, ns + 72, 3) - 0.5) * warp; // warped: no grid, no straight ridges
    let h = 6 + fbm(wx / 36, wz / 36, ns, 4) * P.relief;
    const rg = 1 - Math.abs(vnoise(wx / 20, wz / 20, ns + 7) * 2 - 1);
    const mask = smooth(0.52, 0.75, fbm(wx / 50, wz / 50, ns + 9, 3));
    h += mask * rg * rg * 20 * P.mountains;
    if (P.mesa) h += 9 * smooth(13, 9, distTo(mesa, cx, cz)) * (1 - smooth(5.5, 3, distTo(canyon, cx, cz))); // the mesa band, cut by a canyon
    h += GS.raise(cx, cz); // ridges and passes, plateaus
    Hf[x + N * z] = h;
  }
  // 2. the rain
  landErode(Hf, N, ns + 77, tune.land_erosion);
  // 3. the river: it runs from the map's high end to its low one, its surface dropping river_drop metres
  const R = { up: WL + tune.river_drop / 2, down: WL - tune.river_drop / 2, flip: false };
  if (river.length) {
    const endH = (a, b) => { let s = 0, n = 0; for (let k = a; k < b; k++) { const p = real(river[k][0], river[k][1]); if (p.x > 2 && p.z > 2 && p.x < N - 3 && p.z < N - 3) { s += Hf[p.x + N * p.z]; n++; } } return n ? s / n : 0; };
    const n = river.length; R.flip = endH(0, n * 0.3 | 0) < endH(n * 0.7 | 0, n);
  }
  G.riverR = R; world.riverR = R;
  // the lakes: in the low ground, off the start, the exit and the river
  const lakes = [];
  if (P.lakes) for (let k = 0; k < 40 && lakes.length < 2 + (rng() < 0.4 ? 1 : 0); k++) {
    let best = null;
    for (let c = 0; c < 6; c++) { // the lowest of a few spots: water gathers where the land is low
      const [x, z] = canon(16 + rng() * (N - 32), 16 + rng() * (N - 32));
      if (Math.hypot(x - SC[0], z - SC[1]) < 36 || Math.hypot(x - EC[0], z - EC[1]) < 36 || (river.length && distTo(river, x, z) < 24)) continue;
      if (lakes.some(L => Math.hypot(x - L.x, z - L.z) < L.r + 26)) continue;
      const p = real(x, z), h = Hf[p.x + N * p.z]; if (!best || h < best.h) best = { x, z, h };
    }
    if (best) lakes.push({ x: best.x, z: best.z, r: 6 + rng() * 7, s: ns + 300 + k, e: 0.7 + rng() * 0.6, a: rng() * 3.14, hb: best.h });
  }
  G.lakes = lakes;
  const wlake = new Uint8Array(N * N); // a lake's bowl: its level is found by the hollows step (wgBasins)
  // 4. the water's beds, then the shape's walls
  for (let z = 0; z < N; z++) for (let x = 0; x < N; x++) {
    const [cx, cz] = canon(x, z), i = x + N * z;
    let h = Hf[i];
    if (river.length) {
      const [dr, t] = distT(river, cx, cz), wd = (wide ? 3.2 : 0) + (vnoise(t * 9, 2.5, ns + 81) - 0.5) * 2.2, L = riverLevel(R, t); // the width breathes along the course
      if (dr < 12 + wd * 1.5) {
        h = Math.min(h, L + 0.9 + Math.max(0, dr - 4.4 - wd) * (0.75 + vnoise(cx / 9, cz / 9, ns + 82) * 0.4)); // the banks
        if (dr >= 7 + wd) h = Math.max(h, L + 0.6); // and never lower than the water: low land past them keeps dry behind a levee
        wt[i] = L;
      }
      if (dr < 4.2 + wd) { h = Math.min(h, L - 1.2); wriv[i] = 1; }
      if (dr < 2.6 + wd) h = Math.min(h, L - 2.4 - smooth(2.6 + wd, 0, dr) * 0.8); // the deep channel
      if (fords.length && dr < 4.2 + wd && fords.some(f => Math.hypot(cx - f[0], cz - f[1]) < 6)) h = Math.max(h, L - 0.7); // a ford: shallow enough to drive
      for (const f of fords) { const df = Math.hypot(cx - f[0], cz - f[1]); if (df < 16) h = Math.min(h, L - 0.7 + Math.max(0, df - 5) * 0.5); } // its banks come down to it as a track
    }
    for (const Lk of lakes) {
      const dx = cx - Lk.x, dz = cz - Lk.z, u = dx * Math.cos(Lk.a) + dz * Math.sin(Lk.a), v = -dx * Math.sin(Lk.a) + dz * Math.cos(Lk.a);
      const a = Math.atan2(v, u), r = Lk.r * (0.72 + vnoise(Math.cos(a) * 1.6 + 5, Math.sin(a) * 1.6 + 5, Lk.s) * 0.56); // an irregular shore
      const dl = Math.hypot(u / Lk.e, v * Lk.e), hb = Lk.hb;
      // a bowl sunk in the land round it, with a low shoulder where that land falls away, so the water has a rim to fill to
      if (dl < r + 9) h = Math.max(h, hb + 0.1 - Math.max(0, dl - r - 4) * 0.45);
      if (dl < r + 5) { h = Math.min(h, hb - 0.4 + (dl - r) * 0.5); wt[i] = Math.max(wt[i], hb - 0.6); wlake[i] = 1; }
      if (dl < r) h = Math.min(h, hb - 1.6 - (r - dl) * 0.22);
    }
    const wk = wallK(cx, cz); if (wk > 0) h = h * (1 - wk) + (tune.wall_height + fbm(cx / 9, cz / 9, ns + 52, 2) * 4) * wk; // the rock walls of a valley or a basin
    Hf[i] = h;
  }
  // 5. soft blurs: hills become ramps a tank can climb, while mesas and ridges stay cliffs; a river bed stays a bed
  for (let pass = 0; pass < Math.round(tune.terrain_smooth); pass++) {
    const B = new Float32Array(N * N);
    for (let z = 0; z < N; z++) for (let x = 0; x < N; x++) {
      let s = 0, n = 0;
      for (let dz = -1; dz <= 1; dz++) for (let dx = -1; dx <= 1; dx++) { const xx = x + dx, zz = z + dz; if (xx < 0 || zz < 0 || xx >= N || zz >= N) continue; s += Hf[xx + N * zz]; n++; }
      const i = x + N * z, m = s / n;
      B[i] = Math.abs(m - Hf[i]) < 2.5 ? m : Hf[i];
      if (wriv[i]) B[i] = Math.min(B[i], Hf[i] + 0.2);
    }
    Hf.set(B);
  }
  // 6. iteration 136 (the director chose proposal B, "livelli leggibili": "i grattacieli sono fin troppo alti, così
  // come le montagne; l'orografia ... genera problemi di visualizzazione e lettura della mappa"): the high land settles on
  // terrace_levels levels terrace_step apart (a valley's or basin's rock wall one more). The levels follow the land's own
  // shape: the top terrace_share of the dry land is the first level, half of that the second, half again the third, so
  // every geography keeps its ridges, mesas and hills as clean tiers. Between two levels a ramp where the slow noise
  // says so (a tank drives up it), a clean step of one level elsewhere; never a wall of many. The low ground, the
  // water, its banks and the lakes keep their own shape.
  if (tune.terrace_on) {
    const land = []; for (let i = 0; i < N * N; i++) if (wt[i] < 0) land.push(Hf[i]);
    land.sort((a, b) => a - b);
    const S = tune.terrace_step, L = Math.round(tune.terrace_levels), q = k => land[Math.min(land.length - 1, Math.floor(land.length * k))];
    const th = []; for (let k = 0; k <= L; k++) th.push(q(k < L ? 1 - tune.terrace_share * 0.5 ** k : 0.985)); // th[L]: the rock walls' extra level
    for (let k = 1; k < th.length; k++) th[k] = Math.max(th[k], th[k - 1] + 2); // two levels never crowd into one hillside
    // iteration 148 (the director: "la montagna é veramente eccessiva, con dislivelli complicatissimi"; approved: at most 15 m,
    // 2-3 levels): the low ground under the first level is pressed toward its middle height (terrace_low_k), so it rolls
    // gently instead of climbing in steps everywhere; the levels stand on it as clean tiers
    const lo = q(0.3), low = v => lo + (v - lo) * tune.terrace_low_k;
    for (let z = 0; z < N && land.length; z++) for (let x = 0; x < N; x++) {
      const i = x + N * z, h = Hf[i]; if (wt[i] >= 0) continue;
      if (h <= th[0] - 3) { Hf[i] = low(h); continue; }
      const [cx, cz] = canon(x, z), n = L + (wallK(cx, cz) > 0.5 ? 1 : 0);
      const ramp = smooth(0.42, 0.62, fbm(cx / 38, cz / 38, ns + 91, 2)); // 0: a step a metre or two wide; 1: a long ramp
      let up = 0;
      for (let k = 0; k < n; k++) { const gap = (th[k + 1] ?? th[k] + 3) - th[k], w = Math.max(0.15, (0.06 + ramp * 0.44) * Math.min(gap, 6)); up += smooth(th[k] - w, th[k] + w, h); }
      Hf[i] = low(Math.min(h, th[0])) + up * S;
    }
    // where the old slope was steep enough to cross two levels in one cell, the lower cell is raised to a ledge: a
    // stair of one level at a time, never a cliff of two (the water and its banks excepted)
    for (let pass = 0, ch = 1; pass < 8 && ch; pass++) {
      ch = 0;
      for (let z = 0; z < N; z++) for (let x = 0; x < N; x++) {
        const i = x + N * z; if (wt[i] >= 0) continue;
        let m = 0; for (const [dx, dz] of [[1, 0], [-1, 0], [0, 1], [0, -1]]) { const xx = x + dx, zz = z + dz; if (xx >= 0 && zz >= 0 && xx < N && zz < N && wt[xx + N * zz] < 0) m = Math.max(m, Hf[xx + N * zz]); }
        if (m - Hf[i] > S + 0.25) { Hf[i] = m - S; ch = 1; }
      }
    }
    G.terraceTh = th;
  }
  world.wgen = wt;
  Object.assign(G, { wallK, Hf, wt, wriv, wlake });
}

/**
 * The hollows (after the slopes): water gathers in every closed hollow, up to where it would spill. Each low
 * point is filled outward, lowest ground first, until the water finds a way out or reaches land_pond_depth: a
 * hollow of a few cells or shallower than a metre fills with earth instead, a wider one becomes a pond or a
 * lake (its level 25 cm under the rim). Roads and site pads never stand in a pond: such a hollow stays dry.
 */
function wgBasins(G) {
  const { N, hi, placed } = G;
  if (!G.wt) { G.wt = new Float32Array(N * N).fill(-1); G.wriv = new Uint8Array(N * N); world.wgen = G.wt; }
  const wt = G.wt, wriv = G.wriv, wlake = G.wlake || new Uint8Array(N * N), road = world.road, pad = new Uint8Array(N * N);
  for (const s of placed || []) { const r = padR(s) + 2; for (let dz = -r; dz <= r; dz++) for (let dx = -r; dx <= r; dx++) if (inMap(s.x + dx, s.z + dz)) pad[s.x + dx + N * (s.z + dz)] = 1; }
  for (let i = 0; i < N * N; i++) if (wlake[i] && !wriv[i]) wt[i] = -1; // a lake's level is where its bowl spills, found here
  const seen = new Uint8Array(N * N), heap = new MinHeap(), inQ = new Uint8Array(N * N);
  const NB8 = [-1, 1, -N, N, -N - 1, -N + 1, N - 1, N + 1];
  const found = []; // every hollow: its cells under the water, its level, whether it is a lake's bowl
  for (let z = 2; z < N - 2; z++) for (let x = 2; x < N - 2; x++) {
    const i0 = x + N * z; if (seen[i0] || wriv[i0] || hi[i0] < wt[i0]) continue;
    let isMin = true; for (const o of NB8) if (hi[i0 + o] < hi[i0]) { isMin = false; break; }
    if (!isMin) continue;
    const lake = !!wlake[i0], maxCells = lake ? 3000 : tune.pond_max_cells, maxD = lake ? tune.land_pond_depth : tune.pond_depth;
    // fill outward from the low point, lowest ground first
    const popped = [], touched = [i0];
    heap.size = 0; heap.push(i0, hi[i0]); inQ[i0] = 1;
    let level = hi[i0], spill = false, big = false;
    const capL = hi[i0] + maxD;
    while (heap.size) {
      const c = heap.pop(), h = hi[c];
      if (h < level || wriv[c] || hi[c] < wt[c]) { spill = true; if (h < level) level = h; break; } // a way out: lower ground, the river, other water (iteration 136: the water stands at the lip it spills over, or it ran down and drowned the valley below, the start's pad with it)
      if (h >= capL) continue; // past the deepest this water gets: it stays a wall
      level = h; popped.push(c); seen[c] = 1;
      if (popped.length > maxCells) { big = true; break; }
      const cx = c % N, cz = (c / N) | 0;
      if (cx < 1 || cz < 1 || cx > N - 2 || cz > N - 2) { spill = true; break; } // the map's edge drains it
      for (let k = 0; k < 4; k++) { const n = c + NB8[k]; if (!inQ[n]) { inQ[n] = 1; touched.push(n); heap.push(n, hi[n]); } }
    }
    for (const t of touched) inQ[t] = 0;
    if (big) continue; // a wide dry hollow, left as it is
    if (!spill) level = capL; // walled in all round below the deepest
    const under = popped.filter(c => hi[c] < level);
    if (!under.length) continue;
    let lo = 1e9; for (const c of under) lo = Math.min(lo, hi[c]);
    found.push({ under, level, depth: level - lo, lake, dry: under.some(c => road[c] || pad[c]) });
  }
  // the lakes always; the widest few other hollows as ponds; small or shallow ones fill with earth; the rest stay dry
  const ponds = found.filter(b => !b.dry && !b.lake && b.under.length >= 16 && b.depth >= 1).sort((a, b) => b.under.length - a.under.length).slice(0, Math.round(tune.pond_max));
  let nPond = 0, filled = 0;
  for (const b of found) {
    if (b.dry) continue; // a road or a pad in it: it stays dry
    if (b.lake || ponds.includes(b)) {
      for (const c of b.under) wt[c] = b.level - 0.25;
      for (const c of b.under) for (const o of NB8) { const n = c + o; if (wt[n] < 0) wt[n] = b.level - 0.25; } // the shore knows its water's level
      nPond++;
    } else if (b.under.length <= 150) { for (const c of b.under) hi[c] = b.level; filled++; } // a pit: earth fills it
  }
  G.ponds = nPond; G.pitsFilled = filled;
}

registerWorldStep('water', { order: 20, run: wgWater });
registerWorldStep('relief', { order: 30, run: wgRelief });
registerWorldStep('basins', { order: 56, run: wgBasins });
