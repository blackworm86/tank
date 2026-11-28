// PROTOTYPE - NOT FOR PRODUCTION
// Question: guidare il carro, anticipare la torretta lenta e dirigere squadre fragili entro il raggio radio su un terreno che si sbriciola è divertente per un run da 15-20 minuti?
// Date: 2026-11-28
// The ground on the fine grid (iteration 80): the natural ground is a height for every 25 cm column
// (struct_res a metre, the same cells the houses are built of), drawn as 25 cm voxels. It is laid over the
// finished 1 m map: a 1 m step becomes a slope of 25 cm terraces, a cliff stays a wall whose edge wanders,
// the rough ground gets a little relief and its kinds of ground meet in ragged edges. The 1 m world stays the
// one paths, cover and sight read: a blast carves the fine ground (a crater as round as the blast) and the 1 m
// columns follow it; when the 1 m ground changes another way (wreckage, a filled hole) the fine ground follows it.
'use strict';

/** The fine ground: F cells a metre, NF a side; h heights (fine units), m top kinds (V), g1 the 1 m heights it was last laid over. */
const FG = { F: 4, NF: 0, h: null, m: null, g1: null, data: null, tex: null, mat: null, group: null, meshes: new Map(), texDirty: false, lut: null, shader: null };

/** Cleared before a new map is built: the 1 m world is built alone until groundBuild. */
registerWorldStep('groundReset', { order: 5, run: () => { FG.h = null; FG.m = null; FG.g1 = null; } });

/**
 * After the map and its water (order 97): the fine heights and kinds. Columns holding a building stand level at
 * their ground; roads and yards follow the ridden surface (1 m steps as slopes) without bumps; open ground also
 * gets its cliffs' edges wandered (ground_warp) and a little relief (ground_rough, rock rougher).
 */
function groundBuild() {
  const N = world.N, F = structRes(), NF = N * F;
  FG.F = F; FG.NF = NF; FG.h = new Uint16Array(NF * NF); FG.m = new Uint8Array(NF * NF); FG.g1 = new Uint8Array(N * N);
  const g1 = FG.g1, top = new Uint8Array(N * N), lvl = new Uint8Array(N * N), plain = new Uint8Array(N * N);
  for (let z = 0; z < N; z++) for (let x = 0; x < N; x++) {
    const i = x + N * z, g = groundOf(x, z); g1[i] = g; top[i] = g ? world.vox[VH * i + g - 1] : V.BED;
    lvl[i] = world.sown[i] || world.bld[i] ? 1 : 0;
    plain[i] = lvl[i] || world.road[i] || world.keep[i] ? 1 : 0;
  }
  const cl = v => v < 0 ? 0 : v >= N ? N - 1 : v, gh = (x, z) => g1[cl(x) + N * cl(z)];
  const cor = new Float32Array(N * N * 4);
  for (let z = 0; z < N; z++) for (let x = 0; x < N; x++) {
    const i = x + N * z, g = g1[i], k = 4 * i;
    if (lvl[i]) { cor[k] = cor[k + 1] = cor[k + 2] = cor[k + 3] = g; continue; }
    cor[k] = cornerOf(gh, x, z, g, 0, 0); cor[k + 1] = cornerOf(gh, x, z, g, 1, 0); cor[k + 2] = cornerOf(gh, x, z, g, 0, 1); cor[k + 3] = cornerOf(gh, x, z, g, 1, 1);
  }
  const C = tune.map_cliff, warp = tune.ground_warp, rough = tune.ground_rough;
  const ROCKY = new Set([V.ROCK, V.RED]);
  for (let fz = 0; fz < NF; fz++) for (let fx = 0; fx < NF; fx++) {
    const px = (fx + 0.5) / F, pz = (fz + 0.5) / F, ix = (fx / F) | 0, iz = (fz / F) | 0, i = ix + N * iz;
    let j = i, sx = px, sz = pz;
    if (!plain[i] && warp > 0) { // a cliff's edge wanders: the side whose ground this point takes is read a little off
      const wx = px + ((vnoise(px * 0.7, pz * 0.7, 911) - 0.5) * 1.4 + (vnoise(px * 2.1, pz * 2.1, 912) - 0.5) * 0.6) * warp;
      const wz = pz + ((vnoise(px * 0.7, pz * 0.7, 921) - 0.5) * 1.4 + (vnoise(px * 2.1, pz * 2.1, 922) - 0.5) * 0.6) * warp;
      const jx = cl(Math.floor(wx)), jz = cl(Math.floor(wz)), jj = jx + N * jz;
      if (jj !== i && !plain[jj] && Math.abs(g1[jj] - g1[i]) >= C) { j = jj; sx = Math.min(jx + 0.98, Math.max(jx + 0.02, px)); sz = Math.min(jz + 0.98, Math.max(jz + 0.02, pz)); }
    }
    const k = 4 * j, u = sx - (j % N), v = sz - ((j / N) | 0);
    let y = (cor[k] + (cor[k + 1] - cor[k]) * u) * (1 - v) + (cor[k + 2] + (cor[k + 3] - cor[k + 2]) * u) * v;
    const t0 = top[j];
    if (!plain[j]) y += (fbm(px / 2.3, pz / 2.3, 913, 2) - 0.5) * rough * (ROCKY.has(t0) ? 2 : 1) + (ROCKY.has(t0) ? (vnoise(px * 1.6, pz * 1.6, 914) - 0.5) * rough * 0.8 : 0);
    const f = fx + NF * fz;
    FG.h[f] = Math.max(F, Math.min(VH * F - 1, Math.round(y * F)));
    // the kind of ground: read a little off too, so roads, sand and rock meet in ragged edges
    let t = t0;
    if (j === i && !lvl[i]) {
      const mx = cl(Math.floor(px + (vnoise(px * 1.9, pz * 1.9, 915) - 0.5) * 0.7)), mz = cl(Math.floor(pz + (vnoise(px * 1.9, pz * 1.9, 916) - 0.5) * 0.7)), mj = mx + N * mz;
      if (!lvl[mj] && Math.abs(g1[mj] - g1[i]) < C) t = top[mj];
    }
    FG.m[f] = t || V.DIRT;
  }
  // (the colours are painted when the view is rebuilt: rebuildGroundView, once the biome's colours are set)
}
registerWorldStep('groundBuild', { order: 97, run: groundBuild });

/** The fine ground's height (metres) at a point: bilinear between the 25 cm columns' tops. */
function fineY(x, z) {
  if (!FG.h) return smoothH(x, z);
  const F = FG.F, NF = FG.NF, H = FG.h;
  let u = x * F - 0.5, v = z * F - 0.5; u = u < 0 ? 0 : u > NF - 1.001 ? NF - 1.001 : u; v = v < 0 ? 0 : v > NF - 1.001 ? NF - 1.001 : v;
  const a = u | 0, b = v | 0, fu = u - a, fv = v - b, i = a + NF * b;
  return ((H[i] * (1 - fu) + H[i + 1] * fu) * (1 - fv) + (H[i + NF] * (1 - fu) + H[i + NF + 1] * fu) * fv) / F;
}

// ---- Colours ---------------------------------------------------------------------------------------------
/** Linear (0..1) to an sRGB byte, through a table. */
function srgbByte(v) {
  if (!FG.lut) { FG.lut = new Uint8Array(4096); for (let k = 0; k < 4096; k++) { const x = k / 4095; FG.lut[k] = Math.round(255 * (x <= 0.0031308 ? 12.92 * x : 1.055 * Math.pow(x, 1 / 2.4) - 0.055)); } }
  return FG.lut[v <= 0 ? 0 : v >= 1 ? 4095 : (v * 4095) | 0];
}
/**
 * The colour of each fine column's top in the box (fine cells), into the texture the ground's shader reads:
 * the kind's colour with a faint shade a cell, the biome's dry grass, soil, rock and road over it in patches, the
 * ground under water muddy and dark and the shore damp, high ground lighter and low ground darker, a cliff's
 * rim lit and its foot shaded (iteration 77), scorch.
 */
function groundPaint(fx0, fz0, fx1, fz1) {
  if (!FG.h || typeof R3 === 'undefined' || !R3.vlin) return;
  const N = world.N, F = FG.F, NF = FG.NF, H = FG.h, M = FG.m, B = BIOME();
  if (!FG.data || FG.data.length !== NF * NF * 4) FG.data = new Uint8Array(NF * NF * 4);
  const D = FG.data, C = tune.map_cliff * F, WL = world.WL;
  const lin = hex => new THREE.Color(hex);
  const tg = lin(B.tint.g[0]), tm = lin(B.tint.m[0]), tr = lin(B.tint.r[0]), ta = lin(B.tint.a[0]), td = lin(B.tint.d[0]);
  const sg = B.tint.g[1], sm = B.tint.m[1], sr = B.tint.r[1], sa = B.tint.a[1], sd = B.tint.d[1];
  fx0 = Math.max(0, fx0); fz0 = Math.max(0, fz0); fx1 = Math.min(NF - 1, fx1); fz1 = Math.min(NF - 1, fz1);
  const hAtF = (x, z) => H[(x < 0 ? 0 : x >= NF ? NF - 1 : x) + NF * (z < 0 ? 0 : z >= NF ? NF - 1 : z)];
  for (let fz = fz0; fz <= fz1; fz++) for (let fx = fx0; fx <= fx1; fx++) {
    const f = fx + NF * fz, t = M[f], c = R3.vlin[t] || R3.vlin[V.DIRT], px = (fx + 0.5) / F, pz = (fz + 0.5) / F, i1 = (px | 0) + N * (pz | 0), y = H[f] / F;
    let r = c.r, g = c.g, b = c.b;
    const mix = (col, a) => { r += (col.r - r) * a; g += (col.g - g) * a; b += (col.b - b) * a; };
    if (t === V.SAND || t === V.DIRT) {
      mix(tg, smooth(0.42, 0.62, fbm(px / 9, pz / 9, 502, 3)) * sg * 0.85);
      mix(td, smooth(0.5, 0.7, fbm(px / 5, pz / 5, 503, 2)) * sd * 0.5);
    } else if (t === V.ROCK || t === V.RED) mix(tr, sr * 0.6);
    else if (t === V.ROAD) mix(ta, sa);
    let k = (0.95 + hash2(fx, fz, 77) * tune.vox_jitter * 1.5) * (0.9 + vnoise(px / 6, pz / 6, 5) * 0.2);
    // water: the ground under it muddy and dark, the shore damp
    const lv = waterLevelI(i1);
    if (lv >= 0 && y < lv) { mix(tm, 0.45 + sm * 0.3); k *= 0.72 - Math.min(0.2, (lv - y) * 0.08); }
    else {
      let near = -1; for (let dz = -1; dz <= 1; dz++) for (let dx = -1; dx <= 1; dx++) { const xx = (px | 0) + dx, zz = (pz | 0) + dz; if (inMap(xx, zz)) near = Math.max(near, waterLevelI(xx + N * zz)); }
      if (near >= 0 && y < near + 0.7) { mix(tm, 0.3 * (1 - (y - near) / 0.7)); k *= 0.86; }
    }
    // high ground lighter, low ground darker; a cliff's rim lit and its foot shaded
    k *= 1 + tune.height_tint * Math.max(-0.5, Math.min(0.7, (y - WL) / 16 - 0.25));
    const h = H[f]; let lo = h, hi = h;
    for (const [a, bb] of [[2, 0], [-2, 0], [0, 2], [0, -2]]) { const n = hAtF(fx + a, fz + bb); if (n < lo) lo = n; if (n > hi) hi = n; }
    if (h - lo >= C) k *= tune.cliff_rim; else if (hi - h >= C) k *= tune.cliff_foot;
    const s = world.scorch ? world.scorch[i1] : 0;
    r *= k; g *= k; b *= k;
    if (s) { const a = Math.min(0.75, s / 255 * 1.2); r += (0.05 - r) * a; g += (0.045 - g) * a; b += (0.04 - b) * a; }
    const o = 4 * f; D[o] = srgbByte(r); D[o + 1] = srgbByte(g); D[o + 2] = srgbByte(b); D[o + 3] = 255;
  }
  FG.texDirty = true;
}

// ---- Changes in play -------------------------------------------------------------------------------------
/**
 * A blast carves the fine ground: every 25 cm column the blast's sphere (r times the ground's hardness) reaches
 * from above is cut down to the sphere's bottom, its top churned to dirt (rock stays rock). Each 1 m column
 * then follows its fine columns' mean height: the 1 m ground voxels above it go (pushed onto removed as
 * x, y, z, kind for the debris).
 */
function groundCarve(cx, cy, cz, r, removed) {
  if (!FG.h) return;
  const N = world.N, F = FG.F, NF = FG.NF, H = FG.h, M = FG.m;
  const fx0 = Math.max(0, Math.floor((cx - r * 1.4) * F)), fx1 = Math.min(NF - 1, Math.ceil((cx + r * 1.4) * F));
  const fz0 = Math.max(0, Math.floor((cz - r * 1.4) * F)), fz1 = Math.min(NF - 1, Math.ceil((cz + r * 1.4) * F));
  const cols = new Set();
  for (let fz = fz0; fz <= fz1; fz++) for (let fx = fx0; fx <= fx1; fx++) {
    const f = fx + NF * fz, t = M[f], dx = (fx + 0.5) / F - cx, dz = (fz + 0.5) / F - cz, d2 = dx * dx + dz * dz;
    const rr = r * (VHARD[t] || 1) * (0.88 + hash2(fx, fz, 41) * 0.24); if (d2 >= rr * rr) continue;
    const dy = Math.sqrt(rr * rr - d2), topY = H[f] / F; if (cy + dy < topY - 0.05) continue; // the sphere does not reach this ground
    const nb = Math.max(F, Math.floor((cy - dy) * F)); if (nb >= H[f]) continue;
    H[f] = nb; if (t !== V.ROCK && t !== V.RED) M[f] = V.DIRT;
    cols.add(((fx / F) | 0) + N * ((fz / F) | 0));
  }
  for (const i of cols) {
    const x = i % N, z = (i / N) | 0; let s = 0;
    for (let b = 0; b < F; b++) for (let a = 0; a < F; a++) s += H[x * F + a + NF * (z * F + b)];
    const proj = Math.max(1, Math.round(s / (F * F) / F)), g = groundOf(x, z);
    if (proj < g) for (let y = proj; y < g; y++) { const k = vi(x, y, z), t = world.vox[k]; if (t && t !== V.BED) { removed.push(x, y, z, t); world.vox[k] = 0; } }
    FG.g1[i] = Math.min(g, proj);
    markDirty(x, z);
  }
  if (cols.size) groundPaint(fx0 - 2, fz0 - 2, fx1 + 2, fz1 + 2);
}
/**
 * Called from recomputeColumn: when a 1 m column's ground changed by some other hand than groundCarve (wreckage
 * filling a hole, a pit filled with dirt), its fine columns follow: raised ground is filled up to it, lowered
 * ground cut down to it.
 */
function groundReconcile(x, z) {
  const N = world.N, i = x + N * z, g = groundOf(x, z), was = FG.g1[i];
  if (g === was) return;
  FG.g1[i] = g;
  const F = FG.F, NF = FG.NF, H = FG.h, M = FG.m, T = g * F, t = g ? world.vox[VH * i + g - 1] : V.DIRT;
  for (let b = 0; b < F; b++) for (let a = 0; a < F; a++) {
    const f = x * F + a + NF * (z * F + b);
    if (g > was) { if (H[f] < T) { H[f] = T; M[f] = GROUNDV.has(t) ? t : V.DIRT; } }
    else if (H[f] > T) H[f] = T;
  }
  groundPaint(x * F - 2, z * F - 2, x * F + F + 1, z * F + F + 1);
}

// ---- Drawing ----------------------------------------------------------------------------------------------
/**
 * The ground's material: the scene's lights and shadows (Lambert), its colour read from the fine colour texture
 * at the column under each point; side faces darker (side_dark), banded every metre like rock strata, each
 * 25 cm course a shade apart.
 */
function groundMaterial() {
  if (FG.mat) return FG.mat;
  const m = new THREE.MeshLambertMaterial({ color: 0xffffff });
  m.onBeforeCompile = sh => {
    sh.uniforms.uFG = { value: FG.tex }; sh.uniforms.uNF = { value: FG.NF }; sh.uniforms.uF = { value: FG.F }; sh.uniforms.uSide = { value: tune.side_dark };
    FG.shader = sh;
    sh.vertexShader = sh.vertexShader.replace('#include <common>', '#include <common>\nvarying vec3 vFW; varying vec3 vFN;')
      .replace('#include <begin_vertex>', '#include <begin_vertex>\nvFW = (modelMatrix * vec4(transformed, 1.0)).xyz; vFN = normal;');
    sh.fragmentShader = sh.fragmentShader.replace('#include <common>', '#include <common>\nuniform sampler2D uFG; uniform float uNF; uniform float uF; uniform float uSide; varying vec3 vFW; varying vec3 vFN;')
      .replace('vec4 diffuseColor = vec4( diffuse, opacity );', `
        vec3 fp = vFW - vFN * (0.5 / uF);
        vec2 cell = floor(fp.xz * uF);
        vec3 fc = texture2D(uFG, (cell + 0.5) / uNF).rgb;
        if (abs(vFN.y) < 0.5) {
          float course = floor(fp.y * uF);
          float j = fract(sin(dot(vec3(cell, course), vec3(12.9898, 78.233, 37.719))) * 43758.5453);
          fc *= uSide * (0.9 + 0.1 * step(0.5, fract(fp.y * 0.5))) * (0.85 + 0.15 * clamp(fp.y / 14.0, 0.0, 1.0)) * (0.94 + 0.08 * j);
        }
        vec4 diffuseColor = vec4( fc, opacity );`);
  };
  m.customProgramCacheKey = () => 'fineGround';
  FG.mat = m;
  return m;
}
/** The colour texture (made, or remade for a new size). */
function groundTexture() {
  const NF = FG.NF;
  if (!FG.tex || FG.tex.image.width !== NF) {
    if (FG.tex) FG.tex.dispose();
    FG.tex = new THREE.DataTexture(FG.data, NF, NF, THREE.RGBAFormat, THREE.UnsignedByteType);
    FG.tex.magFilter = THREE.NearestFilter; FG.tex.minFilter = THREE.NearestFilter; FG.tex.generateMipmaps = false; FG.tex.colorSpace = THREE.SRGBColorSpace;
    if (FG.shader) { FG.shader.uniforms.uFG.value = FG.tex; FG.shader.uniforms.uNF.value = NF; FG.shader.uniforms.uF.value = FG.F; }
  } else FG.tex.image.data = FG.data;
  FG.tex.needsUpdate = true; FG.texDirty = false;
}
/**
 * One 16 m chunk of fine ground (64 x 64 columns at 25 cm): the tops merged into the largest level rectangles,
 * the side faces between a column and a lower neighbour merged along runs of the same two heights.
 */
function buildGroundGeo(cx, cz) {
  const F = FG.F, NF = FG.NF, H = FG.h, S = 16 * F, fx0 = cx * S, fz0 = cz * S;
  const sw = Math.min(S, NF - fx0), sd = Math.min(S, NF - fz0); if (sw <= 0 || sd <= 0) return null;
  const at = (x, z) => x < 0 || z < 0 || x >= NF || z >= NF ? 0 : H[x + NF * z];
  const pos = [], nor = [], idx = []; let vc = 0;
  const quad = (p, n) => { for (let k = 0; k < 12; k += 3) { pos.push(p[k], p[k + 1], p[k + 2]); nor.push(n[0], n[1], n[2]); } idx.push(vc, vc + 1, vc + 2, vc, vc + 2, vc + 3); vc += 4; };
  const iF = 1 / F, UP = [0, 127, 0];
  // tops
  const used = new Uint8Array(sw * sd);
  for (let b = 0; b < sd; b++) for (let a = 0; a < sw; a++) {
    if (used[a + sw * b]) continue;
    const h = H[fx0 + a + NF * (fz0 + b)];
    let w = 1; while (a + w < sw && !used[a + w + sw * b] && H[fx0 + a + w + NF * (fz0 + b)] === h) w++;
    let d = 1;
    grow: while (b + d < sd) { for (let k = 0; k < w; k++) if (used[a + k + sw * (b + d)] || H[fx0 + a + k + NF * (fz0 + b + d)] !== h) break grow; d++; }
    for (let q = 0; q < d; q++) for (let k = 0; k < w; k++) used[a + k + sw * (b + q)] = 1;
    const x0 = (fx0 + a) * iF, x1 = (fx0 + a + w) * iF, z0 = (fz0 + b) * iF, z1 = (fz0 + b + d) * iF, y = h * iF;
    quad([x0, y, z1, x1, y, z1, x1, y, z0, x0, y, z0], UP);
  }
  // sides facing +x / -x: runs along z; facing +z / -z: runs along x
  for (const [nx, nz] of [[1, 0], [-1, 0], [0, 1], [0, -1]]) {
    const alongZ = nx !== 0, n = [nx * 127, 0, nz * 127];
    const outer = alongZ ? sw : sd, inner = alongZ ? sd : sw;
    for (let o = 0; o < outer; o++) {
      let r = 0;
      while (r < inner) {
        const ax = alongZ ? fx0 + o : fx0 + r, az = alongZ ? fz0 + r : fz0 + o;
        const t = H[ax + NF * az], bt = at(ax + nx, az + nz);
        if (t <= bt) { r++; continue; }
        let len = 1;
        while (r + len < inner) {
          const bx = alongZ ? ax : ax + len, bz = alongZ ? az + len : az;
          if (H[bx + NF * bz] !== t || at(bx + nx, bz + nz) !== bt) break;
          len++;
        }
        const yt = t * iF, yb = bt * iF;
        if (alongZ) {
          const X = (ax + (nx > 0 ? 1 : 0)) * iF, z0 = az * iF, z1 = (az + len) * iF;
          quad(nx > 0 ? [X, yb, z0, X, yt, z0, X, yt, z1, X, yb, z1] : [X, yb, z1, X, yt, z1, X, yt, z0, X, yb, z0], n);
        } else {
          const Z = (az + (nz > 0 ? 1 : 0)) * iF, x0 = ax * iF, x1 = (ax + len) * iF;
          quad(nz > 0 ? [x1, yb, Z, x1, yt, Z, x0, yt, Z, x0, yb, Z] : [x0, yb, Z, x0, yt, Z, x1, yt, Z, x1, yb, Z], n);
        }
        r += len;
      }
    }
  }
  if (!vc) return null;
  const g = new THREE.BufferGeometry();
  g.setAttribute('position', new THREE.Float32BufferAttribute(pos, 3));
  g.setAttribute('normal', new THREE.BufferAttribute(new Int8Array(nor), 3, true));
  g.setIndex(vc > 65535 ? new THREE.Uint32BufferAttribute(idx, 1) : new THREE.Uint16BufferAttribute(idx, 1));
  g.computeBoundingSphere();
  return g;
}
/** Redraws one chunk of fine ground (key as world.dirty's: cx + cz * 64). */
function groundChunk(key) {
  if (!FG.h || !FG.group) return;
  const cx = key % 64, cz = Math.floor(key / 64), g = buildGroundGeo(cx, cz);
  let m = FG.meshes.get(key);
  if (!g) { if (m) { m.geometry.dispose(); FG.group.remove(m); FG.meshes.delete(key); } return; }
  if (m) { m.geometry.dispose(); m.geometry = g; }
  else { m = new THREE.Mesh(g, groundMaterial()); m.castShadow = !CHEAP; m.receiveShadow = !CHEAP; FG.meshes.set(key, m); FG.group.add(m); }
}
/** Throws away the fine ground's chunks and draws the new map's. */
function rebuildGroundView() {
  if (!FG.group) { FG.group = new THREE.Group(); R3.scene.add(FG.group); }
  for (const m of FG.meshes.values()) { m.geometry.dispose(); FG.group.remove(m); }
  FG.meshes.clear();
  if (!FG.h) return;
  groundPaint(0, 0, FG.NF - 1, FG.NF - 1); // the biome's colours are set by now
  groundTexture(); groundMaterial();
  const n = Math.ceil(world.N / 16);
  for (let cz = 0; cz < n; cz++) for (let cx = 0; cx < n; cx++) groundChunk(cx + cz * 64);
}
/** Each frame: the colour texture sent again when something repainted it. */
function groundUpload() { if (FG.h && FG.texDirty && FG.tex) groundTexture(); }
