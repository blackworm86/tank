// PROTOTYPE - NOT FOR PRODUCTION
// Question: guidare il carro, anticipare la torretta lenta e dirigere squadre fragili entro il raggio radio su un terreno che si sbriciola è divertente per un run da 15-20 minuti?
// Date: 2026-11-28
// The water (iteration 80). Each 1 m cell holds a depth over its floor; the water moves between cells by a
// shallow-water simulation (virtual pipes: a flow along each side of a cell, pushed by the difference in
// surface level, never taking more than the cell holds), so it runs downhill, fills a hollow up to its rim and
// spills over it, and keeps its volume: blow a lake's bank and the lake drains into the land below; blow a
// river's bank and the river floods the low ground beside it. A river's own cells hold their level (it is fed
// from upstream and drains downstream), so a river always flows. This file also draws the surface, following
// the level and the flow (js/ground.js draws the 25 cm ground it lies on).
'use strict';

/** Water state not kept on world: the step's clock, the floors, the drawn depths, the chunks to redraw. */
const WAT = { acc: 0, tick: 0, fl: null, drawn: null, dirty: new Set(), meshes: new Map(), group: null, mat: null, t: 0 };
const WNB = [[1, 0], [-1, 0], [0, 1], [0, -1]];

/** The floor water lies on in cell i: the top of the column, or the river bed under a bridge's deck. */
function waterFloor(i) { const h = world.hmap[i]; return (world.road[i] === 2 || (world.wunder && world.wunder[i])) && world.wbed && world.wbed[i] ? Math.min(h, world.wbed[i]) : h; }
/** The water's surface in cell i, or -1 where it is dry. While the map is being built: the planned level (js/land.js). */
function waterLevelI(i) {
  if (world.wd) { const d = world.wd[i]; return d > 0.02 ? waterFloor(i) + d : -1; }
  const g = world.wgen; return g ? g[i] : -1;
}
/** The water's surface at a point, or -1 where it is dry (off the map: dry). */
function waterLevelAt(x, z) { const ix = Math.floor(x), iz = Math.floor(z); return inMap(ix, iz) ? waterLevelI(ix + world.N * iz) : -1; }
/** True when ground at height g in cell i lies under the water or within `above` metres over it (building the map, or in play). */
function wetGround(i, g, above = 0) { const l = waterLevelI(i); return l >= 0 && g < l + above; }

/**
 * After the map is built (order 96): the water stands at the levels js/land.js planned (rivers, lakes, ponds),
 * then runs into every low cell joined to it, so it starts at rest; a river's cells, and the low ground its
 * water reaches, hold the river's level.
 */
function waterInit(G) {
  const N = world.N, NN = N * N, wt = world.wgen, wriv = G && G.wriv;
  const wd = new Float32Array(NN), pin = new Float32Array(NN).fill(-1), lv = new Float32Array(NN).fill(-1);
  if (!world.wbed || world.wbed.length !== NN) world.wbed = new Uint8Array(NN);
  const q = [], far = new Uint8Array(NN); // far: cells from the planned water (iteration 137)
  if (wt) for (let i = 0; i < NN; i++) if (wt[i] >= 0 && waterFloor(i) < wt[i] - 0.02) { lv[i] = wt[i]; if (wriv && wriv[i]) pin[i] = wt[i]; q.push(i); }
  for (let k = 0; k < q.length; k++) {
    const c = q[k], x = c % N, z = (c / N) | 0;
    // a river fills the low ground it reaches; a lake or a pond only its own bowl and a few cells past it (iteration
    // 137: a pond planned in a hollow whose rim the later steps lowered ran 110 m and drowned the start's pad)
    if (pin[c] < 0 && far[c] >= 3) continue;
    for (const [a, b] of WNB) {
      const xx = x + a, zz = z + b; if (!inMap(xx, zz)) continue;
      const n = xx + N * zz; if (lv[n] >= 0 || waterFloor(n) >= lv[c] - 0.02) continue;
      lv[n] = lv[c]; if (pin[c] >= 0) pin[n] = lv[c]; else far[n] = far[c] + 1; q.push(n);
    }
  }
  for (let i = 0; i < NN; i++) if (lv[i] >= 0) wd[i] = lv[i] - waterFloor(i);
  world.wd = wd; world.wpin = pin; world.wF = new Float32Array(NN * 4); world.wvx = new Float32Array(NN); world.wvz = new Float32Array(NN);
  world.wcls = new Uint8Array(NN);
  // the river's current, drawn from the first frame: down its course
  const R = G && G.riverR, river = G && G.river;
  if (R && river && river.length) for (let i = 0; i < NN; i++) {
    if (pin[i] < 0) continue;
    const x = i % N, z = (i / N) | 0, [cx, cz] = G.canon(x + 0.5, z + 0.5);
    let best = 1e18, k = 0; for (let j = 0; j < river.length; j += 4) { const p = river[j], d = (p[0] - cx) ** 2 + (p[1] - cz) ** 2; if (d < best) { best = d; k = j; } }
    const a = river[Math.max(0, k - 4)], b = river[Math.min(river.length - 1, k + 4)], s = R.flip ? -1 : 1;
    const ex = (b[0] - a[0]) * s, ez = (b[1] - a[1]) * s, L = Math.hypot(ex, ez) || 1; // canonical, turned back to the real map
    const { ca, sa } = world.frame, rx = (ex * ca - ez * sa) / L, rz = (ex * sa + ez * ca) / L;
    world.wvx[i] = rx * tune.water_current; world.wvz[i] = rz * tune.water_current;
  }
  WAT.cvx = Float32Array.from(world.wvx); WAT.cvz = Float32Array.from(world.wvz); // the river's own current, added to the simulated flow
  WAT.fl = new Float32Array(NN); for (let i = 0; i < NN; i++) WAT.fl[i] = waterFloor(i);
  WAT.acc = 0; WAT.tick = 0; WAT.dirty.clear();
  waterClasses();
  WAT.drawn = Float32Array.from(wd);
  world.wgen = null;
}
registerWorldStep('waterInit', { order: 96, run: waterInit });

/**
 * Sorts every cell by its depth over the ground a soldier stands on (the column's top, so a bridge's deck stays
 * dry): 0 dry, 1 wet (a ford: slower going), 2 deep (water_deep or more: no way through, and drowning).
 * A cell that turns deep or dry again changes the paths.
 */
function waterClasses() {
  const N = world.N, wd = world.wd, C = world.wcls, H = world.hmap, deep = tune.water_deep;
  let nav = false;
  for (let i = 0; i < N * N; i++) {
    const d = wd[i] > 0.02 ? waterFloor(i) + wd[i] - H[i] : 0;
    const c = d >= deep ? 2 : d > 0.12 ? 1 : 0;
    if (c !== C[i]) { if ((c === 2) !== (C[i] === 2)) nav = true; C[i] = c; }
  }
  if (nav) { world.navGen = (world.navGen || 0) + 1; world.mapDirty = true; }
}

/** One step of the simulation (dt seconds). */
function waterStep(dt) {
  const N = world.N, NN = N * N, wd = world.wd, F = world.wF, pin = world.wpin, fl = WAT.fl, g = 9.81, damp = tune.water_damp;
  for (let i = 0; i < NN; i++) fl[i] = waterFloor(i);
  // 1. the flows out of each wet cell, pushed by the difference in surface level
  for (let i = 0; i < NN; i++) {
    const d = wd[i], k = 4 * i;
    if (d <= 1e-4) { F[k] = F[k + 1] = F[k + 2] = F[k + 3] = 0; continue; }
    const h = fl[i] + d, x = i % N, z = (i / N) | 0;
    let f0 = x < N - 1 ? F[k] * damp + dt * g * (h - fl[i + 1] - wd[i + 1]) : 0;
    let f1 = x > 0 ? F[k + 1] * damp + dt * g * (h - fl[i - 1] - wd[i - 1]) : 0;
    let f2 = z < N - 1 ? F[k + 2] * damp + dt * g * (h - fl[i + N] - wd[i + N]) : 0;
    let f3 = z > 0 ? F[k + 3] * damp + dt * g * (h - fl[i - N] - wd[i - N]) : 0;
    if (f0 < 0) f0 = 0; if (f1 < 0) f1 = 0; if (f2 < 0) f2 = 0; if (f3 < 0) f3 = 0;
    const s = (f0 + f1 + f2 + f3) * dt;
    if (s > d) { const r = d / s; f0 *= r; f1 *= r; f2 *= r; f3 *= r; }
    F[k] = f0; F[k + 1] = f1; F[k + 2] = f2; F[k + 3] = f3;
  }
  // 2. the depths: what came in less what went out; a river's cells come back to their level; the map's edge drains
  const vk = 0.15;
  for (let i = 0; i < NN; i++) {
    const x = i % N, z = (i / N) | 0, k = 4 * i;
    const inL = x > 0 ? F[k - 4] : 0, inR = x < N - 1 ? F[k + 5] : 0, inB = z > 0 ? F[4 * (i - N) + 2] : 0, inT = z < N - 1 ? F[4 * (i + N) + 3] : 0;
    const out = F[k] + F[k + 1] + F[k + 2] + F[k + 3], inn = inL + inR + inB + inT;
    if (!out && !inn && wd[i] <= 1e-4 && pin[i] < 0) continue;
    let d = wd[i] + dt * (inn - out); if (d < 0) d = 0;
    if (pin[i] >= 0) { const td = Math.max(0, pin[i] - fl[i]); d += (td - d) * Math.min(1, dt * tune.water_pin); }
    else if (x === 0 || z === 0 || x === N - 1 || z === N - 1) d *= 1 - Math.min(1, dt * 0.6);
    wd[i] = d;
    if (d > 0.05) { // the drawn current: the flow through the cell over its depth
      const dd = Math.max(d, 0.3), vx = (inL + F[k] - inR - F[k + 1]) / 2 / dd + WAT.cvx[i], vz = (inB + F[k + 2] - inT - F[k + 3]) / 2 / dd + WAT.cvz[i];
      world.wvx[i] += (vx - world.wvx[i]) * vk; world.wvz[i] += (vz - world.wvz[i]) * vk;
    } else { world.wvx[i] = 0; world.wvz[i] = 0; }
  }
}

/** The water in play: steps at water_hz, sorts the cells, marks the drawn chunks that moved. */
function waterUpdate(dt) {
  if (!world.wd || world.wd.length !== world.N * world.N) return;
  const h = 1 / tune.water_hz;
  WAT.acc = Math.min(WAT.acc + dt, h * 3);
  while (WAT.acc >= h) {
    WAT.acc -= h; waterStep(h); WAT.tick++;
    if (WAT.tick % 4 === 0) { waterClasses(); waterMarkMoved(); }
  }
}
on('playStep', dt => waterUpdate(dt));
/** Chunks whose surface moved more than 3 cm since they were drawn. */
function waterMarkMoved() {
  const N = world.N, wd = world.wd, D = WAT.drawn;
  for (let i = 0; i < N * N; i++) {
    const a = wd[i], b = D[i];
    if (Math.abs(a - b) > 0.03 || ((a > 0.02) !== (b > 0.02))) { const x = i % N, z = (i / N) | 0; WAT.dirty.add((x >> 4) + (z >> 4) * 64); D[i] = a; }
  }
}

// ---- Drawing the water -----------------------------------------------------------------------------------
const WATER_VS = `
attribute float aDep; attribute vec2 aFlow; attribute float aShore;
varying vec3 vW; varying float vDep; varying vec2 vFlow; varying float vShore;
#include <common>
#include <fog_pars_vertex>
void main() {
  vW = position; vDep = aDep; vFlow = aFlow; vShore = aShore;
  vec4 mvPosition = modelViewMatrix * vec4(position, 1.0);
  gl_Position = projectionMatrix * mvPosition;
  #include <fog_vertex>
}`;
const WATER_FS = `
uniform sampler2D uNorm; uniform float uTime; uniform vec3 uDeep; uniform vec3 uShallow; uniform vec3 uSky; uniform vec3 uSunDir; uniform vec3 uSunCol; uniform float uAlpha;
varying vec3 vW; varying float vDep; varying vec2 vFlow; varying float vShore;
#include <common>
#include <fog_pars_fragment>
vec3 nrm(vec2 uv) { return texture2D(uNorm, uv).xyz * 2.0 - 1.0; }
void main() {
  float sp = length(vFlow);
  // two layers of ripples carried by the current, the second faster, so the surface never freezes
  vec2 f = vFlow * uTime;
  vec3 n1 = nrm(vW.xz / 7.0 - f * 0.16 + vec2(uTime * 0.012, 0.0));
  vec3 n2 = nrm(vW.xz / 3.3 + vec2(0.37, 0.71) - f * 0.3 - vec2(0.0, uTime * 0.017));
  vec3 tn = normalize(n1 + n2 * 0.8);
  vec3 N = normalize(vec3(tn.x * 0.5, 1.0, tn.y * 0.5));
  vec3 V = normalize(cameraPosition - vW);
  float depthK = smoothstep(0.05, 2.2, vDep);
  vec3 col = mix(uShallow, uDeep, depthK);
  float diff = 0.8 + 0.2 * max(dot(N, uSunDir), 0.0);
  float fres = pow(1.0 - max(dot(N, V), 0.0), 2.0);
  float spec = pow(max(dot(reflect(-uSunDir, N), V), 0.0), 220.0);
  col *= diff * (0.92 + (tn.x + tn.y) * 0.09); // the ripples in relief
  col = mix(col, uSky, 0.06 + 0.3 * fres); // the sky in it, more at a slant
  col += uSunCol * spec * 0.55; // glints of the sun
  // foam: along the shore, and in streaks where the current runs fast
  vec2 fl = vW.xz / 2.6 - f * 0.45; float streak = smoothstep(0.66, 0.8, texture2D(uNorm, vec2(fl.x, fl.y * 0.35)).x) * smoothstep(0.4, 1.3, sp); // thin streaks drawn out along the current
  float shore = vShore * (0.55 + 0.45 * sin(uTime * 1.7 + vW.x * 1.3 + vW.z * 0.9)) * (1.0 - depthK);
  col = mix(col, vec3(0.86, 0.9, 0.86), clamp(shore * 0.3 + streak * 0.3, 0.0, 0.5));
  float a = mix(0.62, uAlpha, smoothstep(0.02, 1.1, vDep));
  gl_FragColor = vec4(col, a);
  #include <colorspace_fragment>
  #include <fog_fragment>
}`;
/** The water's material (one for every chunk). */
function waterMaterial() {
  if (WAT.mat) return WAT.mat;
  const nm = R3.terTex.wn; nm.wrapS = nm.wrapT = THREE.RepeatWrapping;
  WAT.mat = new THREE.ShaderMaterial({
    uniforms: THREE.UniformsUtils.merge([THREE.UniformsLib.fog, { uNorm: { value: null }, uTime: { value: 0 }, uDeep: { value: new THREE.Color() }, uShallow: { value: new THREE.Color() },
      uSky: { value: new THREE.Color() }, uSunDir: { value: new THREE.Vector3(0.4, 0.8, 0.3) }, uSunCol: { value: new THREE.Color(1, 1, 1) }, uAlpha: { value: 0.88 } }]),
    vertexShader: WATER_VS, fragmentShader: WATER_FS, transparent: true, depthWrite: false, fog: true });
  WAT.mat.uniforms.uNorm.value = nm;
  return WAT.mat;
}
/** The biome's water colours on the material. */
function waterColours() {
  const m = waterMaterial(), B = BIOME(), c = new THREE.Color(B.water[0]);
  m.uniforms.uDeep.value.copy(c).multiplyScalar(0.6);
  m.uniforms.uShallow.value.copy(c).lerp(new THREE.Color(0x7fa89c), 0.4);
  m.uniforms.uSky.value.setHex(B.sky); m.uniforms.uAlpha.value = Math.min(0.95, B.water[1] + 0.04);
}
/**
 * One 16 m chunk of water: a quad on every wet cell and on every dry cell beside one (the 25 cm ground rising
 * through it draws the shore), its corners at the mean level of the wet cells round them, with the depth (the
 * colour), the current (the ripples' drift) and the shore (the foam) at each corner.
 */
function buildWaterGeo(cx, cz) {
  const N = world.N, x0 = cx * 16, z0 = cz * 16, wd = world.wd, fl = WAT.fl && WAT.fl.length === N * N ? WAT.fl : null;
  const floorOf = i => fl ? fl[i] : waterFloor(i);
  const pos = [], dep = [], flow = [], shore = [], idx = [];
  const CW = 17, cLv = new Float32Array(CW * CW), cDp = new Float32Array(CW * CW), cVx = new Float32Array(CW * CW), cVz = new Float32Array(CW * CW), cSh = new Float32Array(CW * CW), cN = new Uint8Array(CW * CW);
  for (let b = 0; b < CW; b++) for (let a = 0; a < CW; a++) { // each corner: the wet cells round it
    let n = 0, lv = 0, dp = 0, vx = 0, vz = 0, dry = 0;
    for (let dz = -1; dz <= 0; dz++) for (let dx = -1; dx <= 0; dx++) {
      const x = x0 + a + dx, z = z0 + b + dz; if (!inMap(x, z)) continue;
      const i = x + N * z;
      if (wd[i] > 0.02) { n++; lv += floorOf(i) + wd[i]; dp += wd[i]; vx += world.wvx[i]; vz += world.wvz[i]; } else dry++;
    }
    const k = a + CW * b; cN[k] = n;
    if (n) { cLv[k] = lv / n; cDp[k] = dp / n; cVx[k] = vx / n; cVz[k] = vz / n; cSh[k] = dry ? 1 : 0; }
  }
  let vc = 0;
  const cr = [[0, 0], [1, 0], [0, 1], [1, 1]];
  for (let b = 0; b < 16; b++) for (let a = 0; a < 16; a++) {
    const x = x0 + a, z = z0 + b; if (!inMap(x, z)) continue;
    const ks = [a + CW * b, a + 1 + CW * b, a + CW * (b + 1), a + 1 + CW * (b + 1)];
    let n = 0, lv = 0; for (const k of ks) if (cN[k]) { n++; lv += cLv[k]; }
    if (!n) continue; // no water at any corner: dry land
    lv /= n;
    for (let c = 0; c < 4; c++) {
      const k = ks[c], has = cN[k] > 0;
      pos.push(x + cr[c][0], (has ? cLv[k] : lv) - 0.06, z + cr[c][1]);
      dep.push(has ? cDp[k] : 0); flow.push(has ? cVx[k] : 0, has ? cVz[k] : 0); shore.push(has ? cSh[k] : 1);
    }
    idx.push(vc, vc + 2, vc + 1, vc + 1, vc + 2, vc + 3); vc += 4;
  }
  if (!vc) return null;
  const g = new THREE.BufferGeometry();
  g.setAttribute('position', new THREE.Float32BufferAttribute(pos, 3));
  g.setAttribute('aDep', new THREE.Float32BufferAttribute(dep, 1));
  g.setAttribute('aFlow', new THREE.Float32BufferAttribute(flow, 2));
  g.setAttribute('aShore', new THREE.Float32BufferAttribute(shore, 1));
  g.setIndex(idx); g.computeBoundingSphere();
  return g;
}
/** Redraws one chunk of water (or takes it away when it went dry). */
function setWaterChunk(key) {
  const cx = key % 64, cz = Math.floor(key / 64); if (cx * 16 >= world.N || cz * 16 >= world.N) return;
  const g = buildWaterGeo(cx, cz); let m = WAT.meshes.get(key);
  if (!g) { if (m) { m.geometry.dispose(); WAT.group.remove(m); WAT.meshes.delete(key); } return; }
  if (m) { m.geometry.dispose(); m.geometry = g; }
  else { m = new THREE.Mesh(g, waterMaterial()); m.renderOrder = 2; WAT.meshes.set(key, m); WAT.group.add(m); }
}
/** Throws away the water's chunks and draws the new map's. */
function rebuildWaterView() {
  if (!WAT.group) { WAT.group = new THREE.Group(); R3.scene.add(WAT.group); }
  for (const m of WAT.meshes.values()) { m.geometry.dispose(); WAT.group.remove(m); }
  WAT.meshes.clear(); WAT.dirty.clear();
  if (!world.wd) return;
  waterColours();
  const n = Math.ceil(world.N / 16);
  for (let cz = 0; cz < n; cz++) for (let cx = 0; cx < n; cx++) setWaterChunk(cx + cz * 64);
}
/** Each frame: the ripples' clock, the sun, and a few chunks that moved. */
function drawWater(dt) {
  if (!WAT.group || !world.wd) return;
  const m = waterMaterial(); WAT.t += dt; m.uniforms.uTime.value = WAT.t;
  const s = R3.sun; m.uniforms.uSunDir.value.copy(s.position).sub(s.target.position).normalize(); m.uniforms.uSunCol.value.copy(s.color);
  let n = 0;
  for (const k of WAT.dirty) { setWaterChunk(k); WAT.dirty.delete(k); if (++n >= 4) break; }
}
