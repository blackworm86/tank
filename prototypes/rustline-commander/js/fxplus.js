// PROTOTYPE - NOT FOR PRODUCTION
// Rustline Commander - fxplus.js (iteration 92): fire that licks, napalm that flows, water that splashes.
// Two more instanced layers beside js/particles.js:
// - FLAME: camera-facing tongues drawn by a shader, not a picture: a teardrop eaten by rising, warped noise, coloured by
//   its own heat per pixel (white core, yellow, orange, red rim, gone), so every flame flickers and splits by itself;
//   the same layer draws napalm drops as hot blobs stretched along their flight;
// - DECAL: quads lying on the ground or the water: pools of burning liquid (flowing veins of fire), foam rings that
//   spread and fade, foam left behind a hull.
// The napalm stream is simulated: drops leave the nozzle in an arc, fall, splash and leave burning pools that stick to
// the ground or float on water. Water: a shell or a burst hitting the water throws up spray (a column, droplets, mist,
// rings); a vehicle in a river pushes a bow wave, throws spray to the sides and leaves foam; a soldier wading leaves
// rings. Visual only: the damage and the fires the game counts stay in js/systems/tank.js and js/fire.js.
'use strict';

const FXP = { ready: false };
const FXP_NOISE = `
  float fh(vec2 p) { return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453); }
  float fn(vec2 p) { vec2 i = floor(p), f = fract(p); f = f * f * (3.0 - 2.0 * f);
    return mix(mix(fh(i), fh(i + vec2(1.0, 0.0)), f.x), mix(fh(i + vec2(0.0, 1.0)), fh(i + vec2(1.0, 1.0)), f.x), f.y); }
  float fbm(vec2 p) { float v = 0.0, a = 0.5; for (int i = 0; i < 4; i++) { v += a * fn(p); p = p * 2.03 + 17.1; a *= 0.5; } return v; }
  vec3 fireRamp(float h) {
    vec3 c = mix(vec3(0.35, 0.03, 0.0), vec3(0.95, 0.22, 0.02), smoothstep(0.0, 0.3, h));
    c = mix(c, vec3(1.0, 0.58, 0.1), smoothstep(0.3, 0.6, h));
    c = mix(c, vec3(1.0, 0.86, 0.45), smoothstep(0.6, 0.85, h));
    return mix(c, vec3(1.0, 0.98, 0.9), smoothstep(0.85, 1.0, h));
  }`;

function fxpLayer(max, flat) {
  const g = new THREE.InstancedBufferGeometry(), q = new THREE.PlaneGeometry(1, 1);
  g.index = q.index; g.setAttribute('position', q.getAttribute('position')); g.setAttribute('uv', q.getAttribute('uv'));
  const pos = new Float32Array(max * 3), sz = new Float32Array(max * 4), col = new Float32Array(max * 4);
  g.setAttribute('iPos', new THREE.InstancedBufferAttribute(pos, 3).setUsage(THREE.DynamicDrawUsage));
  g.setAttribute('iSz', new THREE.InstancedBufferAttribute(sz, 4).setUsage(THREE.DynamicDrawUsage)); // w, h, rot, seed + kind * 10
  g.setAttribute('iCol', new THREE.InstancedBufferAttribute(col, 4).setUsage(THREE.DynamicDrawUsage)); // tint, strength (or life)
  g.instanceCount = 0;
  const vs = flat ? `
      attribute vec3 iPos; attribute vec4 iSz; attribute vec4 iCol;
      varying vec2 vUv; varying vec4 vCol; varying float vSeed; varying float vKind; varying float vDepth;
      void main() {
        float c = cos(iSz.z), s = sin(iSz.z); vec2 p = position.xy * iSz.xy;
        vec3 w = iPos + vec3(c * p.x - s * p.y, 0.0, s * p.x + c * p.y);
        vec4 mv = viewMatrix * vec4(w, 1.0);
        vUv = uv; vCol = iCol; vKind = floor(iSz.w / 10.0); vSeed = iSz.w - vKind * 10.0; vDepth = -mv.z;
        gl_Position = projectionMatrix * mv;
      }` : `
      attribute vec3 iPos; attribute vec4 iSz; attribute vec4 iCol;
      varying vec2 vUv; varying vec4 vCol; varying float vSeed; varying float vKind; varying float vDepth;
      void main() {
        vec4 mv = modelViewMatrix * vec4(iPos, 1.0);
        float c = cos(iSz.z), s = sin(iSz.z); vec2 p = (position.xy + vec2(0.0, 0.5)) * iSz.xy; // the base at iPos, the tongue above
        mv.xy += vec2(c * p.x - s * p.y, s * p.x + c * p.y);
        vUv = uv; vCol = iCol; vKind = floor(iSz.w / 10.0); vSeed = iSz.w - vKind * 10.0; vDepth = -mv.z;
        gl_Position = projectionMatrix * mv;
      }`;
  const fsFlame = `
      uniform float time, occ, fogNear, fogFar;
      varying vec2 vUv; varying vec4 vCol; varying float vSeed; varying float vKind; varying float vDepth;
      ${FXP_NOISE}
      void main() {
        float h;
        if (vKind < 0.5) { // a tongue of flame
          float y = vUv.y, x = vUv.x - 0.5, t = time * 1.7 + vSeed * 13.0;
          vec2 q = vec2(x * 3.2 + vSeed * 7.0, y * 2.4 - t * 1.5);
          float n = fbm(q + vec2(fbm(q * 1.6 - vec2(0.0, t * 0.7)) * 0.9, 0.0));
          x += (n - 0.5) * 0.42 * y;                                        // the tip sways, the base holds
          float w = 0.36 * pow(max(0.0, 1.0 - y), 0.65) * smoothstep(0.0, 0.16, y + 0.04);
          float body = 1.0 - smoothstep(0.0, w + 0.001, abs(x));
          h = body * (1.15 - y * 1.1) + (n - 0.48) * 0.9 * (0.4 + y);
        } else {          // a napalm drop: a hot blob
          vec2 d = vUv - vec2(0.5); float r = length(d * 2.0);
          float n = fbm(vUv * 5.0 + vec2(vSeed * 9.0, -time * 3.0));
          h = (1.0 - r) * 1.25 + (n - 0.5) * 0.7;
        }
        h *= vCol.a; h = clamp(h * 1.35, 0.0, 1.0);
        if (h < 0.03) discard;
        vec3 c = fireRamp(h) * vCol.rgb;
        float a = smoothstep(0.03, 0.32, h);
        a *= 1.0 - smoothstep(fogNear, fogFar, vDepth) * 0.7;
        gl_FragColor = vec4(c * a, a * occ);
      }`;
  const fsDecal = `
      uniform float time, fogNear, fogFar;
      varying vec2 vUv; varying vec4 vCol; varying float vSeed; varying float vKind; varying float vDepth;
      ${FXP_NOISE}
      void main() {
        vec2 d = (vUv - 0.5) * 2.0; float r = length(d);
        vec3 c; float a;
        if (vKind < 0.5) {          // a pool of burning liquid: flowing veins of fire
          float n = fbm(d * 2.6 + vec2(vSeed * 5.0) + vec2(time * 0.35, -time * 0.5));
          float v = fbm(d * 5.5 - vec2(time * 0.8, vSeed * 3.0) + n * 1.5);
          float edge = 1.0 - smoothstep(0.55 + n * 0.35, 1.0, r);
          float h = edge * (0.45 + v * 0.75) * vCol.a;
          c = fireRamp(clamp(h, 0.0, 1.0)) * vCol.rgb * (0.75 + 0.25 * sin(time * 9.0 + vSeed * 30.0 + v * 8.0));
          a = smoothstep(0.08, 0.5, h);
          c *= a;
        } else if (vKind < 1.5) {   // a ring of foam spreading on the water (vCol.a: 0 born .. 1 gone)
          float k = vCol.a, n = fbm(d * 4.0 + vSeed * 6.0);
          float ring = 1.0 - smoothstep(0.0, 0.1 + 0.12 * k, abs(r - (0.35 + 0.6 * k) - (n - 0.5) * 0.15));
          a = min(1.0, ring * (1.0 - k) * (0.8 + n * 0.8));
          c = vCol.rgb * a;
        } else {                    // foam left on the water: a lacy patch
          float k = vCol.a, n = fbm(d * 3.0 + vSeed * 4.0 + time * 0.1), m = fbm(d * 9.0 - vSeed * 3.0);
          a = (1.0 - smoothstep(0.2, 1.0, r + (n - 0.5) * 0.6)) * smoothstep(0.3, 0.65, m + n * 0.3) * (1.0 - k);
          c = vCol.rgb * a;
        }
        if (a < 0.01) discard;
        float f = 1.0 - smoothstep(fogNear, fogFar, vDepth) * 0.7;
        gl_FragColor = vec4(c * f, a * f * (vKind < 0.5 ? 0.35 : 0.85)); // foam covers the water it lies on
      }`;
  const m = new THREE.ShaderMaterial({
    uniforms: { time: { value: 0 }, occ: { value: 0.35 }, fogNear: { value: 100 }, fogFar: { value: 300 } },
    vertexShader: vs, fragmentShader: flat ? fsDecal : fsFlame,
    transparent: true, depthWrite: false, fog: false,
    blending: THREE.CustomBlending, blendSrc: THREE.OneFactor, blendDst: THREE.OneMinusSrcAlphaFactor, blendEquation: THREE.AddEquation,
    polygonOffset: !!flat, polygonOffsetFactor: -2, polygonOffsetUnits: -4,
  });
  const mesh = new THREE.Mesh(g, m); mesh.frustumCulled = false; mesh.renderOrder = flat ? 1 : 3;
  R3.scene.add(mesh);
  return { mesh, g, pos, sz, col, n: 0, max };
}
function fxpInit() { FXP.flame = fxpLayer(3000, false); FXP.decal = fxpLayer(1500, true); FXP.ready = true; }
function fxpPut(L, x, y, z, w, h, rot, seed, kind, r, g, b, a) {
  if (L.n >= L.max || a <= 0.003 || w <= 0) return;
  const i = L.n++;
  L.pos[i * 3] = x; L.pos[i * 3 + 1] = y; L.pos[i * 3 + 2] = z;
  L.sz[i * 4] = w; L.sz[i * 4 + 1] = h; L.sz[i * 4 + 2] = rot; L.sz[i * 4 + 3] = kind * 10 + (((seed % 1) + 1) % 1) * 9.9;
  L.col[i * 4] = r; L.col[i * 4 + 1] = g; L.col[i * 4 + 2] = b; L.col[i * 4 + 3] = a;
}
/** A flame standing at (x,y,z), w wide and h tall, its strength a (0-1), tint (r,g,b), lean in radians. */
function fxFlame(x, y, z, w, h, seed, a, r = 1, g = 1, b = 1, lean = 0) { if (FXP.ready && !tune.fx_flip) fxpPut(FXP.flame, x, y, z, w, h, lean, seed, 0, r, g, b, a); }
/** Begins a frame (from drawParticles). */
function fxpBegin() { if (!FXP.ready) fxpInit(); FXP.flame.n = 0; FXP.decal.n = 0; }

// ---- The napalm stream ---------------------------------------------------------------------------------
/** Sends a burst of burning liquid from (x,y,z) along yaw to land about L metres away (fireFlame, js/systems/tank.js). */
function napalmEmit(x, y, z, yaw, L) {
  state.napalm = state.napalm || [];
  const G = tune.fx_napalm_g, n = Math.round(tune.fx_napalm_drops);
  for (let i = 0; i < n; i++) {
    const d = L * (0.55 + rng() * 0.5), vh = tune.fx_napalm_speed * (0.85 + rng() * 0.3), T = d / vh;
    const lx = x + Math.sin(yaw) * d, lz = z + Math.cos(yaw) * d, land = Math.max(hAt(lx, lz), waterLevelAt(lx, lz));
    const vy = ((land - y) + 0.5 * G * T * T) / T; // the arc that lands it there
    const a = yaw + (rng() - 0.5) * 0.12, back = rng() * 0.6;
    if (i === 0) state.napJet = { x, y, z, vx: Math.sin(yaw) * vh, vy, vz: Math.cos(yaw) * vh, T, t: state.t, seed: rng() }; // the stream's arc (js/fxfire.js)
    state.napalm.push({ x: x + Math.sin(a) * back, y, z: z + Math.cos(a) * back, vx: Math.sin(a) * vh, vy: vy + (rng() - 0.5) * 0.8, vz: Math.cos(a) * vh, t: 0, s: 0.1 + rng() * 0.1, seed: rng() });
  }
}
/** Moves the drops; where one lands it splashes and leaves a burning pool (on water it floats and drifts). */
function napalmStep(dt) {
  state.napPools = state.napPools || [];
  const fxK = Math.min(1, 30 / Math.max(1, state.napPools.length));
  for (let i = state.napPools.length - 1; i >= 0; i--) {
    const q = state.napPools[i]; q.t += dt; if (q.water) { q.x += tune.fx_wind_x * 0.08 * dt; q.z += tune.fx_wind_z * 0.08 * dt; }
    if (rng() < dt * 2.2 * fxK) state.fx.push({ kind: 'smoke', x: q.x, y: q.y + 0.8, z: q.z, t: 0, life: 3.5 + rng() * 2, s: 0.6 + q.r * 0.6, rise: 6 + rng() * 4, col: rng() < 0.5 ? 0x141110 : 0x221b16, heat: 1 }); // napalm burns black
    if (rng() < dt * 1.5 * fxK * tune.fx_embers) state.fx.push({ kind: 'ember', x: q.x, y: q.y + 0.3, z: q.z, t: 0, life: 1 + rng(), s: 0.08 + rng() * 0.05, rise: 2 + rng() * 2, vx: (rng() - 0.5) * 0.8, vz: (rng() - 0.5) * 0.8 });
    if (q.t > q.life) state.napPools.splice(i, 1);
  }
  const D = state.napalm; if (!D || !D.length) return;
  const G = tune.fx_napalm_g;
  for (let i = D.length - 1; i >= 0; i--) {
    const p = D[i]; p.t += dt; p.vy -= G * dt; p.x += p.vx * dt; p.y += p.vy * dt; p.z += p.vz * dt;
    if (!inMap(Math.floor(p.x), Math.floor(p.z))) { D.splice(i, 1); continue; }
    const wl = waterLevelAt(p.x, p.z), gy = hAt(p.x, p.z), floor = Math.max(gy, wl);
    if (p.y <= floor || solidF(p.x, p.y, p.z) || p.t > 2.5) {
      const onWater = wl >= gy - 0.05, y = Math.min(p.y, floor + 0.5);
      if (rng() < 0.55 && state.napPools.length < tune.fx_napalm_pools) state.napPools.push({ x: p.x, y: Math.max(floor, y - 0.4) + 0.04, z: p.z, r: 0.6 + rng() * 0.8, t: 0, life: tune.fx_napalm_pool_s * (0.6 + rng() * 0.8), seed: rng(), water: onWater });
      for (let k = 0; k < 2; k++) state.fx.push({ kind: 'ember', x: p.x, y: y + 0.1, z: p.z, t: 0, life: 0.5 + rng() * 0.5, s: 0.08 + rng() * 0.05, rise: 0.6 + rng(), vx: (rng() - 0.5) * 3 + p.vx * 0.1, vz: (rng() - 0.5) * 3 + p.vz * 0.1 });
      if (onWater && rng() < 0.3) ripple(p.x, wl, p.z, 0.7, 0xffb070);
      D.splice(i, 1);
    }
  }
}

// ---- Water -----------------------------------------------------------------------------------------------
/** A ring of foam spreading from (x,y,z) on the water, r metres at the end. */
function ripple(x, y, z, r, col = 0xdfeaec, life = 1.4) { state.fx.push({ kind: 'ring', x, y, z, t: 0, life, s: r, col }); }
/** True when (x,y,z) is at or under the surface of real water. */
function inWater(x, y, z) { const wl = waterLevelAt(x, z); return wl >= 0 && shallow(x, z) && y <= wl + 0.6 && wl > hAt(x, z) - 0.05; }
/** A shell or a burst hits the water at (x,z): p 0.1 a bullet, 1 a shell, more a big one. */
function waterSplash(x, z, p) {
  const wl = waterLevelAt(x, z); if (wl < 0) return;
  const n = Math.round(6 + p * 60 * tune.fx_water), col = 0xe6eef0, sp = Math.sqrt(p);
  for (let i = 0; i < n; i++) { // the column: fast, thick and narrow in the middle; a crown of drops thrown wider and lower
    const a = rng() * 6.28, out = rng() * rng(), up = (5 + 11 * (1 - out) * (0.7 + rng() * 0.5)) * sp, side = (0.3 + out * 4) * sp;
    state.fx.push({ kind: 'spray', x: x + Math.cos(a) * 0.15 * p, y: wl, z: z + Math.sin(a) * 0.15 * p, vx: Math.cos(a) * side, vy: up, vz: Math.sin(a) * side, t: 0, life: 0.3 + up / 9.8 * 1.8, s: (0.35 + rng() * 0.45) * sp * (1.3 - out) + 0.08, col });
  }
  for (let i = 0; i < 4 + p * 4; i++) state.fx.push({ kind: 'smoke', x: x + (rng() - 0.5) * p, y: wl + 0.2, z: z + (rng() - 0.5) * p, t: 0, life: 1.4 + rng(), s: 0.7 * p + 0.3, rise: 0.8, col: 0xe2eaec }); // the white burst at its foot
  if (p >= 0.5) for (let i = 0; i < 3 + p * 3; i++) state.fx.push({ kind: 'smoke', x: x + (rng() - 0.5) * p, y: wl + 0.5 + rng() * p * 2, z: z + (rng() - 0.5) * p, t: -rng() * 0.3, life: 2 + rng() * 1.5, s: 0.8 * p + 0.3, rise: 1.2, col: 0xd9e3e6 });
  ripple(x, wl, z, 1.2 + p * 2.6, col, 1.2 + p * 0.6); if (p >= 0.5) ripple(x, wl, z, 2 + p * 4.5, col, 2 + p * 0.5);
}
/** Each step: vehicles in water push spray and leave foam; soldiers wading leave rings. */
function wadeStep(dt) {
  if (!state.ents || tune.fx_water <= 0) return;
  for (const e of state.ents) {
    if (!e.alive || e.inside) continue;
    const px = e._wx ?? e.x, pz = e._wz ?? e.z; e._wx = e.x; e._wz = e.z;
    if (!shallow(e.x, e.z)) { e._inW = false; continue; }
    const wl = waterLevelAt(e.x, e.z), dep = wl - hAt(e.x, e.z);
    const sp = Math.hypot(e.x - px, e.z - pz) / Math.max(dt, 1e-3);
    if (wl < 0 || dep < 0.12 || sp > 60) { e._inW = false; continue; }
    const hd = e.heading || 0, s = Math.sin(hd), c = Math.cos(hd), R = e.veh ? (e.rad || 2) : 0.3;
    if (!e._inW && sp > 2) waterSplash(e.x + s * R * 0.6, e.z + c * R * 0.6, e.veh ? 0.9 : 0.25); // going in
    e._inW = true;
    if (sp < 0.4) continue;
    if (e.veh) {
      const k = Math.min(1, sp / 8) * Math.min(1, dep / 0.8) * tune.fx_water;
      const bx = e.x + s * R * 0.85, bz = e.z + c * R * 0.85;
      const nb = k * dt * 90; // the bow wave: spray thrown forward and out to each side
      for (let j = 0; j < nb || (j === 0 && rng() < nb % 1); j++) for (const side of [-1, 1]) {
        const ox = c * side * R * (0.2 + rng() * 0.35), oz = -s * side * R * (0.2 + rng() * 0.35), out = 1.5 + rng() * 3 * k;
        state.fx.push({ kind: 'spray', x: bx + ox, y: wl + 0.1, z: bz + oz, vx: s * sp * 0.6 + c * side * out, vy: 2 + rng() * 3.5 * k, vz: c * sp * 0.6 - s * side * out, t: 0, life: 0.7 + rng() * 0.5, s: 0.4 + rng() * 0.5, col: 0xeef4f5 });
      }
      if (rng() < k * dt * 30) for (const side of [-1, 1]) { // the tracks churn it up along the flanks, thrown back and up
        const tz = (rng() - 0.3) * R * 1.4, x0 = e.x + c * side * R * 0.5 + s * tz, z0 = e.z - s * side * R * 0.5 + c * tz;
        state.fx.push({ kind: 'spray', x: x0, y: wl + 0.05, z: z0, vx: -s * 1.5 + c * side * 1.2, vy: 1.5 + rng() * 2.5, vz: -c * 1.5 - s * side * 1.2, t: 0, life: 0.6 + rng() * 0.4, s: 0.3 + rng() * 0.35, col: 0xc9d1cc });
      }
      e._foamT = (e._foamT || 0) - dt;
      if (e._foamT <= 0) { e._foamT = 0.12; state.fx.push({ kind: 'foam', x: e.x - s * R * 0.4 + (rng() - 0.5), y: wl, z: e.z - c * R * 0.4 + (rng() - 0.5), t: 0, life: 3.5, s: R * 0.9 + rng() * 0.6, col: 0xdfeaec }); }
      if (rng() < k * dt * 6) ripple(bx, wl, bz, R * 1.6, 0xdfeaec, 1.6);
    } else {
      e._rpT = (e._rpT || 0) - dt;
      if (e._rpT <= 0) { e._rpT = 0.45; ripple(e.x, wl, e.z, 0.9, 0xdfeaec, 1.1); }
    }
  }
}
on('playStep', dt => { napalmStep(dt); wadeStep(dt); });

// ---- Drawing (called by drawParticles, js/particles.js) ---------------------------------------------------
/** Napalm drops and pools, water rings and foam; then hands both layers to the GPU. */
function fxpDraw(T) {
  const F = FXP.flame, D = FXP.decal, wx = tune.fx_wind_x, cam = R3.camera;
  // the drops: a hot blob stretched along its flight on screen, and its glow
  const a = new THREE.Vector3(), b = new THREE.Vector3();
  for (const p of tune.fx_flip ? [] : state.napalm || []) {
    a.set(p.x, p.y, p.z).project(cam); b.set(p.x + p.vx * 0.05, p.y + p.vy * 0.05, p.z + p.vz * 0.05).project(cam);
    const sx = (b.x - a.x) * W, sy = (b.y - a.y) * H, ang = Math.atan2(sy, sx) - Math.PI / 2, st = 1 + Math.min(6, Math.hypot(sx, sy) / 4);
    const cool = Math.min(1, p.t * 1.5); // fresh out of the nozzle it is a bright liquid, then it burns redder
    fxpPut(F, p.x, p.y, p.z, p.s * 2, p.s * 2 * st, ang, p.seed, 1, 1, 0.95 - cool * 0.25, 0.8 - cool * 0.45, 0.95);
    if (p.seed < 0.35) fxpPut(F, p.x, p.y, p.z, p.s * 5, p.s * 5, 0, p.seed + 0.5, 1, 0.45, 0.2, 0.08, 0.3);
  }
  for (const q of state.napPools || []) { // a pool of burning napalm: liquid fire on the ground, flames standing on it
    const k = q.t / q.life, life = Math.min(1, q.t * 4) * Math.min(1, (1 - k) * 3);
    fxpPut(D, q.x, q.y, q.z, q.r * 2.4, q.r * 2.4, q.seed * 6.28, q.seed, 0, 1, 1, 1, life);
    const n = q.r > 0.8 ? 2 : 1;
    for (let j = 0; j < n; j++) fxFlame(q.x + (j - 0.5) * q.r * 0.6, q.y, q.z + Math.sin(q.seed * 9 + j) * q.r * 0.4, q.r * 0.9, q.r * (1.1 + q.seed * 0.9), q.seed + j * 0.37, 0.85 * life, 1, 1, 1, -wx * 0.08);
  }
  for (const f of state.fx || []) {
    if (f.t < 0 || (f.kind !== 'ring' && f.kind !== 'foam')) continue;
    const k = f.t / f.life, c = f.col ?? 0xdfeaec, r = (c >> 16 & 255) / 255, g = (c >> 8 & 255) / 255, bl = (c & 255) / 255, R = f.kind === 'ring' ? f.s * 2 : f.s * (1 + k * 0.8);
    fxpPut(D, f.x, f.y + 0.03, f.z, R, R, (f.x * 3.1 + f.z) % 6.28, (f.x * 0.37 + f.z * 0.71) % 1, f.kind === 'ring' ? 1 : 2, r, g, bl, k);
  }
  for (const Lr of [F, D]) {
    Lr.g.instanceCount = Lr.n;
    for (const n of ['iPos', 'iSz', 'iCol']) Lr.g.getAttribute(n).needsUpdate = true;
    const u = Lr.mesh.material.uniforms, fg = R3.scene.fog; u.time.value = T; u.occ.value = tune.fx_fire_occlude;
    if (fg) { u.fogNear.value = fg.near; u.fogFar.value = fg.far; }
  }
}
