// PROTOTYPE - NOT FOR PRODUCTION
// Rustline Commander - fxfire.js (iteration 94): fire, smoke and napalm from fluid simulations baked in Blender.
// tools/asset-pipeline/fx bakes a Mantaflow fire per variant ('flame', 'blaze') into flipbook atlases (assets/fx/fx.js):
// a: the smoke lit from the right, top, front + its coverage; b: from the left, bottom, back + the fire's own light;
// mv: the motion from each frame to the next. One instanced layer per variant draws them as quads facing the camera
// (a flame) or stretched along a line (the napalm stream): two frames blended along their motion vectors, the smoke lit
// by the game's sun from six sides ("six-way" lighting), the fire brighter than white so the bloom (js/post.js) makes
// it glow. Fires are gathered in clusters, each burning with a few flames of different phases and sizes; trees burn at
// their crowns; napalm pools burn low. Visual only: js/fire.js and js/trees.js keep the rules.
'use strict';

const FXF = { ready: false, L: {} };
const FXF_VS = `
  attribute vec4 iA; attribute vec4 iB; attribute vec4 iC;
  uniform vec3 sunW;
  varying vec2 vUv; varying vec4 vC; varying vec3 vL; varying float vDepth, vMode;
  void main() {
    vMode = iA.w;
    vec4 a = viewMatrix * vec4(iA.xyz, 1.0), b = viewMatrix * vec4(iB.xyz, 1.0), p;
    vec3 ax, ay;
    if (iA.w < 0.5) {                     // a flame: base at A, upright on screen, iB.x wide, iB.y tall, iB.z lean
      ay = normalize(vec3(iB.z, 1.0, 0.0)); ax = vec3(ay.y, -ay.x, 0.0);
      p = a + vec4(ax * (uv.x - 0.5) * iB.x + ay * uv.y * iB.y, 0.0);
    } else {                              // a stretch from A to B, iC.w wide: the flipbook's base at A, its top at B
      vec2 d = b.xy - a.xy; float l = max(length(d), 1e-3); ay = vec3(d / l, 0.0); ax = vec3(ay.y, -ay.x, 0.0);
      p = mix(a, b, uv.y) + vec4(ax * (uv.x - 0.5) * iC.w, 0.0);
    }
    vec3 lv = normalize((viewMatrix * vec4(sunW, 0.0)).xyz);            // the sun in the quad's own frame
    vL = vec3(dot(lv, ax), dot(lv, ay), lv.z);
    vUv = uv; vC = iC; vDepth = -p.z;
    gl_Position = projectionMatrix * p;
  }`;
const FXF_FS = `
  uniform sampler2D ta, tb, tm; uniform float time, frames, cols, rows, mvs, fps, heat, fogNear, fogFar;
  uniform vec2 fpx; uniform vec3 sunC, amb, smokeC;
  varying vec2 vUv; varying vec4 vC; varying vec3 vL; varying float vDepth, vMode;
  vec2 cell(float f, vec2 uv) { float r = floor(f / cols), c = f - r * cols; return vec2((c + uv.x) / cols, 1.0 - (r + 1.0 - uv.y) / rows); }
  void main() {
    // vC: x phase, y fire strength, z smoke strength, w width (stretch)
    vec2 uv = vMode > 0.5 ? vec2(vUv.x, 0.03 + vUv.y * 0.32) : vUv;                       // a stretch shows only the burning foot of the frames
    float ph = fract(time * fps / frames + vC.x) * frames, f0 = floor(ph), f1 = mod(f0 + 1.0, frames), t = ph - f0;
    vec2 m = (texture2D(tm, cell(f0, uv)).rg - 0.5) * 2.0 * mvs / fpx; m.y = -m.y;          // the motion, frame f0 to f1
    vec2 u0 = clamp(uv - m * t, 0.002, 0.998), u1 = clamp(uv + m * (1.0 - t), 0.002, 0.998);
    vec4 a = mix(texture2D(ta, cell(f0, u0)), texture2D(ta, cell(f1, u1)), t);
    vec4 b = mix(texture2D(tb, cell(f0, u0)), texture2D(tb, cell(f1, u1)), t);
    vec3 l = vL;
    float lit = a.r * max(l.x, 0.0) + b.r * max(-l.x, 0.0) + a.g * max(l.y, 0.0) + b.g * max(-l.y, 0.0) + a.b * max(l.z, 0.0) + b.b * max(-l.z, 0.0);
    float edge = vMode > 0.5 ? 1.0 - smoothstep(0.5, 1.0, abs(vUv.x - 0.5) * 2.0)
      : 1.0 - smoothstep(0.55, 1.0, length(vec2((vUv.x - 0.5) * 2.0, max(vUv.y - 0.3, 0.0) * 1.45))); // a soft oval: the frame's border never shows
    float alpha = a.a * vC.z * edge;
    float e = b.a * b.a * vC.y * edge;                                                              // the fire's own light (stored as its square root)
    vec3 fire = mix(vec3(0.9, 0.16, 0.02), vec3(1.0, 0.55, 0.12), smoothstep(0.05, 0.45, e));
    fire = mix(fire, vec3(1.0, 0.9, 0.65), smoothstep(0.45, 0.9, e)) * e * heat;
    vec3 smoke = smokeC * (amb + sunC * lit * 1.6) + fire * 0.15;                           // a little of the fire's light on its own smoke
    float fog = 1.0 - smoothstep(fogNear, fogFar, vDepth) * 0.7;
    gl_FragColor = vec4((smoke * alpha + fire) * fog, alpha * fog);
  }`;

function fxfLayer(D, max) {
  const g = new THREE.InstancedBufferGeometry(), q = new THREE.PlaneGeometry(1, 1);
  q.translate(0.5, 0.5, 0); // uv and position both 0..1
  g.index = q.index; g.setAttribute('position', q.getAttribute('position')); g.setAttribute('uv', q.getAttribute('uv'));
  const A = {};
  for (const k of ['iA', 'iB', 'iC']) { A[k] = new Float32Array(max * 4); g.setAttribute(k, new THREE.InstancedBufferAttribute(A[k], 4).setUsage(THREE.DynamicDrawUsage)); }
  g.instanceCount = 0;
  const tl = new THREE.TextureLoader(), tex = k => { const t = tl.load(D[k]); t.colorSpace = THREE.NoColorSpace; t.minFilter = THREE.LinearFilter; t.generateMipmaps = false; return t; };
  const M = D.meta;
  const m = new THREE.ShaderMaterial({
    uniforms: {
      ta: { value: tex('a') }, tb: { value: tex('b') }, tm: { value: tex('mv') }, time: { value: 0 }, frames: { value: M.frames }, cols: { value: M.cols }, rows: { value: M.rows },
      mvs: { value: M.mvScale || 1 }, fpx: { value: new THREE.Vector2(M.fw, M.fh) }, fps: { value: 24 }, heat: { value: 4 }, fogNear: { value: 100 }, fogFar: { value: 300 },
      sunW: { value: new THREE.Vector3(-0.4, 0.8, -0.3).normalize() }, sunC: { value: new THREE.Color(1.0, 0.92, 0.8) }, amb: { value: new THREE.Color(0.45, 0.43, 0.42) }, smokeC: { value: new THREE.Color(0.11, 0.1, 0.095) },
    },
    vertexShader: FXF_VS, fragmentShader: FXF_FS, transparent: true, depthWrite: false, side: THREE.DoubleSide,
    blending: THREE.CustomBlending, blendSrc: THREE.OneFactor, blendDst: THREE.OneMinusSrcAlphaFactor, blendEquation: THREE.AddEquation,
  });
  const mesh = new THREE.Mesh(g, m); mesh.frustumCulled = false; mesh.renderOrder = 3; R3.scene.add(mesh);
  return { g, A, m, mesh, max, list: [], meta: M };
}
function fxfInit() {
  const X = window.RL_FX; if (!X || !R3.scene) return false;
  for (const name in X) FXF.L[name] = fxfLayer(X[name], 400);
  FXF.ready = true; return true;
}
/** A flame of a variant standing at (x,y,z): w wide, h tall, phase 0-1, fire and smoke strength, lean (screen). */
function fxfFlame(v, x, y, z, w, h, ph, fire, smoke, lean = 0) { const L = FXF.L[v] || FXF.L.flame; if (L) L.list.push([x, y, z, 0, w, h, lean, 0, ph, fire, smoke, 0]); }
/** The variant stretched from a to b, w wide (its base at a). */
function fxfStretch(v, a, b, w, ph, fire, smoke) { const L = FXF.L[v] || FXF.L.flame; if (L) L.list.push([a[0], a[1], a[2], 1, b[0], b[1], b[2], 0, ph, fire, smoke, w]); }

/** Each frame (from drawParticles): fires in clusters, napalm pools and the stream, as flipbook flames. */
function fxfDraw(T) {
  if (!tune.fx_flip || (!FXF.ready && !fxfInit())) { for (const k in FXF.L) FXF.L[k].g.instanceCount = 0; return; }
  for (const k in FXF.L) FXF.L[k].list.length = 0;
  const C = new Map(), cs = tune.fx_fire_cluster;
  const add = (x, y, z, w, tree) => {
    const k = Math.floor(x / cs) + ',' + Math.floor(z / cs) + (tree ? 't' : '');
    let c = C.get(k); if (!c) C.set(k, c = { x: 0, y: 0, z: 0, w: 0, tree, pts: [] });
    c.x += x * w; c.y += y * w; c.z += z * w; c.w += w; if (c.pts.length < 4) c.pts.push([x, y, z, w]);
  };
  for (const f of state.fires || []) {
    const p = firePos(f), life = f.ground ? Math.max(0, Math.min(1, (f.until - T) / 2, 0.25 + Math.max(0, T - (f.t0 ?? -9)) / 1.8)) : 1;
    if (life > 0.05) add(p.x, f.tree != null ? p.y - 1.6 : p.y, p.z, life, f.tree != null);
  }
  for (const q of state.napPools || []) { const k = q.t / q.life, life = Math.min(1, q.t * 4) * Math.min(1, (1 - k) * 3); if (life > 0.05) add(q.x, q.y, q.z, life * 0.7, false); }
  const fs = tune.fx_flame_size, lean = -tune.fx_wind_x * 0.12;
  for (const c of C.values()) {
    const x = c.x / c.w, y = c.y / c.w, z = c.z / c.w, s = Math.sqrt(c.w), h0 = ((x * 0.137 + z * 0.311) % 1 + 1) % 1;
    if (c.tree || s > 1.3) { // a big fire: the blaze, and small flames round its foot
      const k = Math.min(1.6, 0.7 + s * 0.25) * (c.tree ? 1.25 : 1) * fs;
      fxfFlame('blaze', x, y - 0.15, z, 3.0 * k, 4.5 * k, h0, Math.min(1, c.w), Math.min(1, 0.6 + s * 0.2), lean);
    }
    for (let j = 0; j < c.pts.length; j++) { // the flames of the patch, each its own phase and size
      const p = c.pts[j], hj = (h0 + j * 0.37) % 1, k = (1.0 + hj * 0.6) * fs * (c.tree ? 1.2 : 1);
      fxfFlame('flame', p[0] + (hj - 0.5) * 0.4, p[1] - 0.1, p[2] + (hj - 0.5) * 0.3, 1.6 * k, 3.2 * k, hj, Math.min(1, p[3] * 1.3), 0.8 * p[3], lean * 0.7);
    }
  }
  // the flamethrower's pilot flame: a small flame always lit at the nozzle while the flamethrower is mounted (the
  // director, 2026-11-29), flickering, bent by the wind; it rides the muzzle as the turret turns and the gun rises
  const tk = state.tank;
  if (tk && state.weapon === 'flamer' && !(tk.hp <= 0) && tk.model) {
    const m = tankMuzzle(tk, 1.2), f = 1 + tune.fx_pilot_flicker * (Math.sin(T * 23.0) * 0.6 + Math.sin(T * 37.3 + 1.3) * 0.4), k = tune.fx_pilot_size * f;
    fxfFlame('flame', m.x, m.y - 0.08 * k, m.z, 0.7 * k, 1.6 * k, (T * 0.9) % 1, 1, 0.05, lean * 1.5);
  }
  // the napalm stream: the flame stretched along the arc of the last pulse, wider as it flies, the phases scrolling with it
  const J = state.napJet;
  if (J && T - J.t < 0.15) {
    const G = tune.fx_napalm_g, n = 10, at = t => [J.x + J.vx * t, J.y + J.vy * t - 0.5 * G * t * t, J.z + J.vz * t];
    for (let i = 0; i < n; i++) { // overlapping pieces, each from a little behind the last one's end: one unbroken tongue
      const k = (i + 1) / n, p0 = at(J.T * Math.max(0, i - 0.4) / n), p1 = at(J.T * k);
      fxfStretch('flame', p0, p1, 0.7 + 1.7 * k, (T * 2.3 + i * 0.29) % 1, 0.75, 0.2 + 0.6 * k);
    }
  }
  // to the GPU, far to near
  const cp = R3.camera.position, s = R3.sun, fg = R3.scene.fog;
  for (const name in FXF.L) {
    const L = FXF.L[name], li = L.list, A = L.A;
    for (const v of li) v.d = (v[0] - cp.x) ** 2 + (v[1] - cp.y) ** 2 + (v[2] - cp.z) ** 2;
    li.sort((p, q) => p.d - q.d); // the nearest kept when there are too many, then drawn far to near
    const n = Math.min(li.length, L.max); li.length = n; li.reverse();
    for (let i = 0; i < n; i++) { const v = li[i]; for (let k = 0; k < 4; k++) { A.iA[i * 4 + k] = v[k]; A.iB[i * 4 + k] = v[4 + k]; A.iC[i * 4 + k] = v[8 + k]; } }
    L.g.instanceCount = n; for (const k in A) L.g.getAttribute(k).needsUpdate = true;
    const u = L.m.uniforms; u.time.value = T; u.heat.value = tune.fx_fire_hdr; u.fps.value = tune.fx_flip_fps;
    if (s) { u.sunW.value.copy(s.position).sub(s.target.position).normalize(); u.sunC.value.copy(s.color); }
    if (fg && fg.near != null) { u.fogNear.value = fg.near; u.fogFar.value = fg.far; }
  }
}
