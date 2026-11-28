// PROTOTYPE - NOT FOR PRODUCTION
// Question: guidare il carro, anticipare la torretta lenta e dirigere squadre fragili entro il raggio radio su un terreno che si sbriciola è divertente per un run da 15-20 minuti?
// Date: 2026-11-28
// The settlements on the land (iteration 80): where people build, read from the geography js/land.js made.
// Raiders hold the high ground that looks down on the way through (a hard fight, but one you can see
// coming); friendly outposts, farms and villages sit on dry flat ground near water and near the roads, with a
// dirt track down to the road; the roads cross the water where it is narrowest (js/world.js roadAStar).
'use strict';

/**
 * Distance maps for placing settlements: world.sdW the metres (4-neighbour steps, at most 99) to the nearest
 * water, world.sdR to the nearest road. Read while the map is built (the water as planned, js/land.js).
 */
function settleMaps() {
  const N = world.N, W = new Uint8Array(N * N).fill(99), R = new Uint8Array(N * N).fill(99), qw = [], qr = [];
  for (let i = 0; i < N * N; i++) {
    if (wetGround(i, world.hmap[i])) { W[i] = 0; qw.push(i); }
    if (world.road[i]) { R[i] = 0; qr.push(i); }
  }
  const bfs = (D, q) => {
    for (let k = 0; k < q.length; k++) {
      const c = q[k], x = c % N, z = (c / N) | 0, d = D[c] + 1; if (d >= 99) continue;
      if (x > 0 && D[c - 1] > d) { D[c - 1] = d; q.push(c - 1); }
      if (x < N - 1 && D[c + 1] > d) { D[c + 1] = d; q.push(c + 1); }
      if (z > 0 && D[c - N] > d) { D[c - N] = d; q.push(c - N); }
      if (z < N - 1 && D[c + N] > d) { D[c + N] = d; q.push(c + N); }
    }
  };
  bfs(W, qw); bfs(R, qr);
  world.sdW = W; world.sdR = R;
}
/** A distance map's value at (x, z), 99 off the map or before the maps are made. */
function sdAt(D, x, z) { x = Math.round(x); z = Math.round(z); return D && inMap(x, z) ? D[x + world.N * z] : 99; }

/** How a spot stands over the land round it (metres, the relief before the roads, G.Hf): + on a rise, - in a hollow. Canonical coordinates. */
function riseAt(G, cx, cz, r = 14) {
  const { N, real, Hf } = G, p = real(cx, cz);
  let s = 0; for (let k = 0; k < 12; k++) { const a = k / 12 * 6.2832, q = real(cx + Math.cos(a) * r, cz + Math.sin(a) * r); s += Hf[q.x + N * q.z]; }
  return Hf[p.x + N * p.z] - s / 12;
}
/** How far (m) a canonical point lies off the straight way from the start to the exit. */
function offWay(G, cx, cz) {
  const [ax, az] = G.SC, [bx, bz] = G.EC, dx = bx - ax, dz = bz - az, L2 = dx * dx + dz * dz;
  const t = Math.max(0, Math.min(1, ((cx - ax) * dx + (cz - az) * dz) / L2));
  return Math.hypot(cx - ax - dx * t, cz - az - dz * t);
}
/** The best of n tries: each try() gives a candidate or null, score() ranks them (a little chance in it). */
function siteBest(n, tryOne, score) {
  let best = null, bs = -1e9;
  for (let k = 0; k < n; k++) { const c = tryOne(); if (!c) continue; const s = score(c) + rng() * 1.2; if (s > bs) { bs = s; best = c; } }
  return best;
}
/** A camp's ground: the higher it stands over the land round it and the nearer the way through, the better (camp_high_k). */
function campScore(G, c) { return riseAt(G, c.cx, c.cz) * tune.camp_high_k - offWay(G, c.cx, c.cz) / 25; }
/** An outpost's ground: near water (15 to 35 m off it), not in a hollow nor on a peak. */
function outpostScore(G, c) {
  let dw = G.river && G.river.length ? distTo(G.river, c.cx, c.cz) : 99;
  for (const L of G.lakes || []) dw = Math.min(dw, Math.hypot(c.cx - L.x, c.cz - L.z) - L.r);
  return -Math.abs(Math.min(60, dw) - 24) / 12 - Math.abs(riseAt(G, c.cx, c.cz)) * 0.3;
}
/** A farm's ground (findArea's score): low, flat land near water, a short way from a road. */
function farmScore(A, w, d) { const cx = A.x + w / 2, cz = A.z + d / 2; return -sdAt(world.sdW, cx, cz) / 12 - sdAt(world.sdR, cx, cz) / 40 - (A.g - world.WL) / 8; }
/** A village's ground: a little way off a road (about 10 m) and near water. */
function villageScore(A, w, d) { const cx = A.x + w / 2, cz = A.z + d / 2; return -Math.abs(sdAt(world.sdR, cx, cz) - 10) / 8 - sdAt(world.sdW, cx, cz) / 20; }
/** A hut's ground: near water. */
function hutScore(A, w, d) { return -sdAt(world.sdW, A.x + w / 2, A.z + d / 2) / 15; }

/**
 * A dirt track from (x, z) down to the nearest road (world.road 3): the easiest way over the ground as it is
 * (no step over 1 m, no water, round buildings and yards), two cells wide, its top turned to road.
 * Nothing is carved: the track lies on the land. Returns the cells it took.
 */
function settleTrack(x, z) {
  const N = world.N, R = world.sdR; if (!R) return 0;
  x = Math.round(x); z = Math.round(z); if (!inMap(x, z)) return 0;
  const g = new Float32Array(N * N).fill(1e9), from = new Int32Array(N * N).fill(-1), heap = new MinHeap();
  const s = x + N * z; g[s] = 0; heap.push(s, R[s]);
  let goal = -1, it = 0;
  while (heap.size && it++ < 9000) {
    const c = heap.pop(); if (R[c] === 0) { goal = c; break; }
    const cx = c % N, cz = (c / N) | 0, hc = world.hmap[c];
    for (const [a, b] of [[1, 0], [-1, 0], [0, 1], [0, -1]]) {
      const nx = cx + a, nz = cz + b; if (nx < 2 || nz < 2 || nx > N - 3 || nz > N - 3) continue;
      const n = nx + N * nz, hn = world.hmap[n], gn = groundOf(nx, nz);
      if (Math.abs(hn - hc) > 1 || wetGround(n, gn) || (hn > gn && !world.road[n]) || world.bld[n]) continue; // a step, water, anything built
      const cost = g[c] + 1 + Math.abs(hn - hc) * 2 + (world.keep[n] ? 3 : 0);
      if (cost < g[n]) { g[n] = cost; from[n] = c; heap.push(n, cost + R[n]); }
    }
  }
  if (goal < 0) return 0;
  let n = 0;
  for (let c = from[goal]; c >= 0 && c !== s; c = from[c]) {
    const dir = from[c] >= 0 ? from[c] - c : 1, side = Math.abs(dir) === 1 ? N : 1; // the second cell beside the way
    for (const k of [c, c + side]) {
      if (k < 0 || k >= N * N || world.road[k] || world.bld[k] || world.sown[k]) continue;
      const kx = k % N, kz = (k / N) | 0, gk = groundOf(kx, kz); if (!gk || world.hmap[k] !== gk) continue;
      world.vox[vi(kx, gk - 1, kz)] = V.ROAD; world.road[k] = 3; n++;
    }
  }
  return n;
}
