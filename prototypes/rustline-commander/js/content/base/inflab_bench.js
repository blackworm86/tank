// PROTOTYPE - NOT FOR PRODUCTION
// Question: guidare il carro, anticipare la torretta lenta e dirigere squadre fragili entro il raggio radio su un terreno che si sbriciola è divertente per un run da 15-20 minuti?
// Date: 2026-12-01
// The infantry benchmark (the director: "Prima il benchmark", after the research reports/Fanteria RTS e pipeline
// Blender.md): the Blender rifleman drawn 24 to 250 times at the game's zoom, walking, running, aiming and crouching,
// in four ways, to learn which one the game can afford before the soldiers are modelled again.
//   A   one skeleton and one AnimationMixer per soldier, the model as it is (one mesh per material): today's way
//   A2  the same with the model merged into one mesh (one draw call per soldier)
//   B   vertex animation textures (VAT): every vertex's position, every frame of every clip, baked into a texture;
//       one InstancedMesh draws them all, each soldier with its clip, time and place as instance attributes
//   C   baked bone textures: every bone's matrix, every frame, in a small texture; one InstancedMesh skins them in the
//       vertex shader (the instanced skeleton, written here instead of a library, so nothing is downloaded)
// Each run warms up, then measures 3 s: frames per second, the CPU time of a frame (moving them, animating, the render
// call), the GPU time when the browser gives it (EXT_disjoint_timer_query_webgl2), draw calls and triangles. Reached
// from the infantry bench (B); Esc goes back to it. Nothing of a run is read or changed.
'use strict';

let BENCH = null;
const BENCH_NS = [24, 60, 100, 150, 250];
const BENCH_CLIPS = ['idle', 'walk', 'run', 'aim', 'crouch', 'crouch_walk'];
const BENCH_METHODS = [
  ['A', 'A · oggi: uno scheletro e un mixer per soldato, una mesh per materiale'],
  ['A2', 'A2 · uno scheletro e un mixer per soldato, una mesh unica'],
  ['B', 'B · VAT: vertici cotti in texture, un solo disegno per tutti'],
  ['C', 'C · ossa cotte in texture, scheletro istanziato, un solo disegno'],
];

function goInfantryBench() { scene = 'infbench'; if (BENCH) BENCH.last = 0; }

/** A small fixed random, so every run places and animates the soldiers the same way. */
function benchRng(seed) { let s = seed >>> 0; return () => { s = (s * 1664525 + 1013904223) >>> 0; return s / 4294967296; }; }

/** The model's skinned meshes (one per material) merged into one: positions, material colours as vertex colours, skin. */
function benchMerge(src) {
  src.updateMatrixWorld(true);
  const parts = []; src.traverse(o => { if (o.isSkinnedMesh) parts.push(o); });
  const skel = parts[0].skeleton;
  let nv = 0, ni = 0;
  for (const m of parts) { nv += m.geometry.attributes.position.count; ni += m.geometry.index ? m.geometry.index.count : m.geometry.attributes.position.count; }
  const pos = new Float32Array(nv * 3), col = new Float32Array(nv * 3), si = new Float32Array(nv * 4), sw = new Float32Array(nv * 4), idx = new Uint32Array(ni);
  let v0 = 0, i0 = 0;
  for (const m of parts) {
    const g = m.geometry, P = g.attributes.position, SI = g.attributes.skinIndex, SW = g.attributes.skinWeight, c = m.material.color;
    const map = m.skeleton.bones.map(b => skel.bones.findIndex(x => x.name === b.name));
    for (let k = 0; k < P.count; k++) {
      const v = v0 + k; pos[v * 3] = P.getX(k); pos[v * 3 + 1] = P.getY(k); pos[v * 3 + 2] = P.getZ(k);
      col[v * 3] = c.r; col[v * 3 + 1] = c.g; col[v * 3 + 2] = c.b;
      for (let j = 0; j < 4; j++) { si[v * 4 + j] = map[SI.getComponent(k, j)]; sw[v * 4 + j] = SW.getComponent(k, j); }
    }
    if (g.index) for (let k = 0; k < g.index.count; k++) idx[i0 + k] = g.index.getX(k) + v0;
    else for (let k = 0; k < P.count; k++) idx[i0 + k] = v0 + k;
    v0 += P.count; i0 += g.index ? g.index.count : P.count;
  }
  return { pos, col, si, sw, idx, nv, ni, skel, parts: parts.length };
}

/**
 * Every bone's matrix (from the mesh's rest vertex to its place under the model's root) at every frame of the clips,
 * in a float texture: one row per frame, four texels (the matrix's columns) per bone. rows[clip] = { start, frames }.
 */
function benchBakeBones(src, clips, mg) {
  const fig = THREE_ADDONS.SkeletonUtils.clone(src); fig.position.set(0, 0, 0); fig.rotation.set(0, 0, 0); fig.updateMatrixWorld(true);
  const parts = []; fig.traverse(o => { if (o.isSkinnedMesh) parts.push(o); });
  const m0 = parts[0], bones = m0.skeleton.bones, inv = m0.skeleton.boneInverses;
  const order = mg.skel.bones.map(b => bones.findIndex(x => x.name === b.name)), nb = order.length;
  const rows = {}, list = []; let r = 0;
  for (const n of BENCH_CLIPS) { const c = clips.find(c => c.name === n); const fr = Math.max(1, Math.round(c.duration * 24)); rows[n] = { start: r, frames: fr }; r += fr; list.push([c, fr]); }
  const data = new Float32Array(nb * 4 * r * 4), M = new THREE.Matrix4(), mixer = new THREE.AnimationMixer(fig);
  for (const [c, fr] of list) {
    const a = mixer.clipAction(c); a.play();
    for (let f = 0; f < fr; f++) {
      mixer.setTime(f / 24); fig.updateMatrixWorld(true);
      const row = rows[c.name].start + f;
      for (let b = 0; b < nb; b++) {
        const bi = order[b];
        M.multiplyMatrices(m0.matrixWorld, m0.bindMatrixInverse).multiply(bones[bi].matrixWorld).multiply(inv[bi]).multiply(m0.bindMatrix);
        data.set(M.elements, (row * nb * 4 + b * 4) * 4);
      }
    }
    a.stop();
  }
  const tex = new THREE.DataTexture(data, nb * 4, r, THREE.RGBAFormat, THREE.FloatType); tex.needsUpdate = true;
  return { tex, rows, data, nb, nrows: r };
}

/** Every vertex's position at every frame, skinned on the CPU from the baked bones: the VAT (one row per frame). */
function benchBakeVAT(mg, bk) {
  const Wd = mg.nv, Hh = bk.nrows, data = new Float32Array(Wd * Hh * 4), e = bk.data, nb = bk.nb;
  for (let row = 0; row < Hh; row++) for (let v = 0; v < Wd; v++) {
    const x = mg.pos[v * 3], y = mg.pos[v * 3 + 1], z = mg.pos[v * 3 + 2]; let px = 0, py = 0, pz = 0;
    for (let j = 0; j < 4; j++) {
      const w = mg.sw[v * 4 + j]; if (!w) continue;
      const o = (row * nb * 4 + mg.si[v * 4 + j] * 4) * 4;
      px += w * (e[o] * x + e[o + 4] * y + e[o + 8] * z + e[o + 12]);
      py += w * (e[o + 1] * x + e[o + 5] * y + e[o + 9] * z + e[o + 13]);
      pz += w * (e[o + 2] * x + e[o + 6] * y + e[o + 10] * z + e[o + 14]);
    }
    const t = (row * Wd + v) * 4; data[t] = px; data[t + 1] = py; data[t + 2] = pz; data[t + 3] = 1;
  }
  const tex = new THREE.DataTexture(data, Wd, Hh, THREE.RGBAFormat, THREE.FloatType); tex.needsUpdate = true;
  return { tex, bytes: data.byteLength };
}

const BENCH_HEAD = 'uniform highp sampler2D uTex;\nuniform float uTime;\nattribute vec4 aAnim;\nattribute vec4 aSkinI;\nattribute vec4 aSkinW;\n';
const BENCH_FRAME = 'float ff = mod((uTime + aAnim.z) * 24.0 * aAnim.w, aAnim.y); float f0 = floor(ff); float kk = ff - f0; float f1 = mod(f0 + 1.0, aAnim.y);\n';
const BENCH_BONE = 'mat4 bMat(float b, float row) { int x = int(b) * 4; int y = int(row); return mat4(texelFetch(uTex, ivec2(x, y), 0), texelFetch(uTex, ivec2(x + 1, y), 0), texelFetch(uTex, ivec2(x + 2, y), 0), texelFetch(uTex, ivec2(x + 3, y), 0)); }\n';

/** The instanced material: B reads each vertex's baked position, C skins with the baked bones. */
function benchMat(kind, tex) {
  const m = new THREE.MeshLambertMaterial({ vertexColors: true, flatShading: true });
  m.onBeforeCompile = sh => {
    sh.uniforms.uTex = { value: tex }; sh.uniforms.uTime = BENCH.uTime;
    const body = kind === 'B'
      ? BENCH_FRAME + 'vec3 transformed = mix(texelFetch(uTex, ivec2(gl_VertexID, int(aAnim.x + f0)), 0).xyz, texelFetch(uTex, ivec2(gl_VertexID, int(aAnim.x + f1)), 0).xyz, kk);\n'
      : BENCH_FRAME + 'vec4 pp = vec4(position, 1.0); vec4 s0 = vec4(0.0); vec4 s1 = vec4(0.0);\n'
        + 'for (int j = 0; j < 4; j++) { float w = aSkinW[j]; if (w > 0.0) { s0 += bMat(aSkinI[j], aAnim.x + f0) * pp * w; s1 += bMat(aSkinI[j], aAnim.x + f1) * pp * w; } }\n'
        + 'vec3 transformed = mix(s0.xyz, s1.xyz, kk);\n';
    sh.vertexShader = BENCH_HEAD + (kind === 'C' ? BENCH_BONE : '') + sh.vertexShader.replace('#include <begin_vertex>', body);
  };
  m.customProgramCacheKey = () => 'bench' + kind;
  return m;
}

/** Builds the bench: the scene, the merged model, the baked textures. False until the model is read. */
function benchSetup() {
  const id = assetFor('soldier:rifle');
  if (!assetReady(id) || !window.THREE_ADDONS || !R3.ready) return false;
  const s = new THREE.Scene(); modelsLights(s, 0xb9c4c8);
  const gnd = new THREE.Mesh(new THREE.PlaneGeometry(200, 200), new THREE.MeshLambertMaterial({ color: 0x8c8266 })); gnd.rotation.x = -Math.PI / 2; s.add(gnd);
  const g5 = new THREE.GridHelper(200, 40, 0x6e6650, 0x6e6650); g5.position.y = 0.01; s.add(g5);
  // the full model (LOD0) only: the worst case; BODY_LOD1 and BODY_LOD2 taken off a copy
  const src = THREE_ADDONS.SkeletonUtils.clone(ASSETS.scene[id]), clips = ASSETS.anims[id];
  const lodNodes = []; src.traverse(o => { if (/^BODY_LOD\d/.test(o.name)) lodNodes.push(o); });
  for (const o of lodNodes) o.parent.remove(o);
  const root = src.getObjectByName('SOLDIER'), meta = JSON.parse((root && root.userData.anims) || '{}');
  BENCH = { s, src, clips, meta, uTime: { value: 0 }, cam: new THREE.PerspectiveCamera(tune.cam_fov, W / H, 1, 1500), results: [], samples: [], gpu: [], method: 'C', n: 100, near: false, units: [], objs: [], t: 0, last: 0 };
  const t0 = performance.now();
  const mg = benchMerge(src), bk = benchBakeBones(src, clips, mg), vat = benchBakeVAT(mg, bk);
  const geo = new THREE.BufferGeometry();
  geo.setAttribute('position', new THREE.BufferAttribute(mg.pos, 3)); geo.setAttribute('color', new THREE.BufferAttribute(mg.col, 3));
  geo.setAttribute('aSkinI', new THREE.BufferAttribute(mg.si, 4)); geo.setAttribute('aSkinW', new THREE.BufferAttribute(mg.sw, 4));
  geo.setIndex(new THREE.BufferAttribute(mg.idx, 1));
  const skinGeo = new THREE.BufferGeometry();
  skinGeo.setAttribute('position', new THREE.BufferAttribute(mg.pos, 3)); skinGeo.setAttribute('color', new THREE.BufferAttribute(mg.col, 3));
  skinGeo.setAttribute('skinIndex', new THREE.Uint16BufferAttribute(Array.from(mg.si), 4)); skinGeo.setAttribute('skinWeight', new THREE.BufferAttribute(mg.sw, 4));
  skinGeo.setIndex(new THREE.BufferAttribute(mg.idx, 1));
  Object.assign(BENCH, { mg, bk, vat, geo, skinGeo, skinMat: new THREE.MeshLambertMaterial({ vertexColors: true, flatShading: true }),
    matB: benchMat('B', vat.tex), matC: benchMat('C', bk.tex), bakeMs: performance.now() - t0, tris: mg.ni / 3 });
  const gl = R3.renderer.getContext(); BENCH.gl = gl; BENCH.ext = gl.getExtension('EXT_disjoint_timer_query_webgl2');
  benchBuild('C', 100);
  return true;
}

/** Removes the last run's soldiers and places n new ones, drawn by method m. */
function benchBuild(m, n) {
  const B = BENCH;
  for (const o of B.objs) B.s.remove(o);
  B.objs = []; B.units = []; B.im = null; B.method = m; B.n = n; B.samples = []; B.gpu = [];
  const R = benchRng(7 + n), side = Math.sqrt(n) * 4.2;
  for (let i = 0; i < n; i++) {
    const clip = BENCH_CLIPS[Math.floor(R() * BENCH_CLIPS.length)], sp = (B.meta[clip] && B.meta[clip].speed) || 0;
    B.units.push({ clip, sp, cx: (R() - 0.5) * side, cz: (R() - 0.5) * side, r: 2 + R() * 4, ang: R() * 6.283, dir: R() < 0.5 ? 1 : -1, off: R() * 3, rate: 0.9 + R() * 0.2, yaw: R() * 6.283 });
  }
  if (m === 'A' || m === 'A2') {
    for (const u of B.units) {
      const f = THREE_ADDONS.SkeletonUtils.clone(B.src);
      if (m === 'A2') {
        const parts = []; f.traverse(o => { if (o.isSkinnedMesh) parts.push(o); });
        const sm = new THREE.SkinnedMesh(B.skinGeo, B.skinMat); sm.position.copy(parts[0].position); sm.quaternion.copy(parts[0].quaternion); sm.scale.copy(parts[0].scale);
        parts[0].parent.add(sm); sm.bind(parts[0].skeleton, parts[0].bindMatrix); for (const p of parts) p.parent.remove(p);
      }
      f.traverse(o => { if (o.isMesh) o.frustumCulled = false; });
      const mx = new THREE.AnimationMixer(f), a = mx.clipAction(B.clips.find(c => c.name === u.clip)); a.play(); a.time = u.off; a.timeScale = u.rate;
      u.obj = f; u.mixer = mx; B.s.add(f); B.objs.push(f);
    }
  } else {
    const g = new THREE.BufferGeometry();
    for (const key in B.geo.attributes) g.setAttribute(key, B.geo.attributes[key]);
    g.setIndex(B.geo.index);
    const anim = new Float32Array(n * 4);
    B.units.forEach((u, i) => { const r = B.bk.rows[u.clip]; anim.set([r.start, r.frames, u.off, u.rate], i * 4); });
    g.setAttribute('aAnim', new THREE.InstancedBufferAttribute(anim, 4));
    const im = new THREE.InstancedMesh(g, m === 'B' ? B.matB : B.matC, n); im.frustumCulled = false; im.instanceMatrix.setUsage(THREE.DynamicDrawUsage);
    B.im = im; B.s.add(im); B.objs.push(im);
  }
}

/** One frame of the soldiers: the movers go round their circles, every one animates. */
function benchStep(dt) {
  const B = BENCH, q = new THREE.Quaternion(), p = new THREE.Vector3(), one = new THREE.Vector3(1, 1, 1), M = new THREE.Matrix4(), Y = new THREE.Vector3(0, 1, 0);
  B.t += dt; B.uTime.value = B.t;
  B.units.forEach((u, i) => {
    let x = u.cx, z = u.cz, yaw = u.yaw;
    if (u.sp) { u.ang += u.dir * u.sp * u.rate * dt / u.r; x += Math.cos(u.ang) * u.r; z += Math.sin(u.ang) * u.r; yaw = Math.atan2(-Math.sin(u.ang) * u.dir, Math.cos(u.ang) * u.dir); }
    if (u.obj) { u.obj.position.set(x, 0, z); u.obj.rotation.y = yaw; u.mixer.update(dt); }
    else { p.set(x, 0, z); q.setFromAxisAngle(Y, yaw); M.compose(p, q, one); B.im.setMatrixAt(i, M); }
  });
  if (B.im) B.im.instanceMatrix.needsUpdate = true;
}

/** Runs every method at every count: warm up, measure, next. */
function benchRunAll() {
  const B = BENCH; B.queue = [];
  for (const [m] of BENCH_METHODS) for (const n of BENCH_NS) B.queue.push([m, n]);
  B.results = []; benchNext();
}
function benchNext() {
  const B = BENCH, nx = B.queue && B.queue.shift();
  if (!nx) { B.phase = null; window.BENCH_RESULTS = B.results; console.table(B.results); emit('benchDone'); return; }
  benchBuild(nx[0], nx[1]); B.phase = 'warm'; B.phaseT = 0;
}
function benchSummary() {
  const B = BENCH, S = B.samples; if (!S.length) return null;
  const fr = S.map(s => s.frame).sort((a, b) => a - b), cpu = S.map(s => s.cpu), mean = a => a.reduce((x, y) => x + y, 0) / a.length;
  return { metodo: B.method, soldati: B.n, fps: +(1000 / mean(fr)).toFixed(1), frame_p95_ms: +fr[Math.floor(fr.length * 0.95)].toFixed(1), cpu_ms: +mean(cpu).toFixed(2),
    gpu_ms: B.gpu.length ? +mean(B.gpu).toFixed(2) : null, draw_calls: B.calls, triangoli: B.trisNow };
}

function benchUpdate() {
  if (pressed('Escape')) { scene = 'inflab'; return; }
  if (BENCH && pressed('KeyN')) BENCH.near = !BENCH.near;
  clickButtons(); MS.lp = MS.rp = MS.lr = MS.rr = false;
}

function benchDraw() {
  ctx.clearRect(0, 0, W, H); UI.buttons = [];
  if (!BENCH && !benchSetup()) { ctx.fillStyle = '#2a2622'; ctx.fillRect(0, 0, W, H); text('Benchmark fanteria: il modello si sta caricando...  (Esc)', W / 2, H / 2, 20, HC.text); return; }
  const B = BENCH, r = R3.renderer, gl = B.gl, k = (parseInt(R3.gl.style.width) || W) / W, now = performance.now();
  if (BENCH_AUTO === null) BENCH_AUTO = params.get('bench') === 'auto';
  if (BENCH_AUTO) { BENCH_AUTO = false; benchRunAll(); }
  const dt = B.last ? Math.min(0.1, (now - B.last) / 1000) : 1 / 60; B.last = now;
  // the GPU time of an earlier frame, when the browser has it
  if (B.qPending && gl.getQueryParameter(B.qPending, gl.QUERY_RESULT_AVAILABLE)) {
    const ns = gl.getQueryParameter(B.qPending, gl.QUERY_RESULT);
    if (!gl.getParameter(B.ext.GPU_DISJOINT_EXT) && B.phase !== 'warm') B.gpu.push(ns / 1e6);
    gl.deleteQuery(B.qPending); B.qPending = null;
  }
  const t0 = performance.now();
  benchStep(dt);
  const dist = B.near ? tune.cam_dist_min : tune.cam_dist, zk = Math.max(0, Math.min(1, (dist - tune.cam_dist_min) / (tune.cam_dist_max - tune.cam_dist_min)));
  const pitch = (tune.cam_pitch_near + (tune.cam_pitch - tune.cam_pitch_near) * zk) * Math.PI / 180, yaw = Math.PI / 4;
  B.cam.position.set(Math.sin(yaw) * Math.cos(pitch) * dist, Math.sin(pitch) * dist, Math.cos(yaw) * Math.cos(pitch) * dist); B.cam.lookAt(0, 0, 0);
  B.cam.fov = tune.cam_fov; B.cam.aspect = W / H; B.cam.updateProjectionMatrix();
  const auto = r.info.autoReset; r.info.autoReset = false; r.info.reset();
  let q = null; if (B.ext && !B.qPending) { q = gl.createQuery(); gl.beginQuery(B.ext.TIME_ELAPSED_EXT, q); }
  r.setViewport(0, 0, W * k, H * k); r.render(B.s, B.cam);
  if (q) { gl.endQuery(B.ext.TIME_ELAPSED_EXT); B.qPending = q; }
  r.info.autoReset = auto;
  const cpu = performance.now() - t0;
  B.calls = r.info.render.calls; B.trisNow = r.info.render.triangles;
  B.live = B.live ? { cpu: B.live.cpu * 0.95 + cpu * 0.05, frame: B.live.frame * 0.95 + dt * 1000 * 0.05 } : { cpu, frame: dt * 1000 };
  if (B.phase === 'warm') { B.phaseT += dt; if (B.phaseT > 1.5) { B.phase = 'measure'; B.phaseT = 0; B.samples = []; B.gpu = []; } }
  else if (B.phase === 'measure') { B.phaseT += dt; B.samples.push({ cpu, frame: dt * 1000 }); if (B.phaseT > 3) { B.results.push(benchSummary()); benchNext(); } }
  // the panel
  panel(14, 14, 520, 300);
  text('Benchmark fanteria · il Fuciliere, ' + Math.round(B.tris) + ' triangoli', 28, 34, 17, HC.gold, 'left');
  BENCH_METHODS.forEach(([m, label], i) => button(28, 50 + i * 30, 492, 26, label, () => { B.queue = null; B.phase = null; benchBuild(m, B.n); }, { size: 12, active: B.method === m }));
  BENCH_NS.forEach((n, i) => button(28 + i * 62, 176, 56, 26, String(n), () => { B.queue = null; B.phase = null; benchBuild(B.method, n); }, { size: 13, active: B.n === n }));
  button(348, 176, 172, 26, B.phase ? 'In corso... (' + (B.results.length + 1) + '/20)' : 'Esegui tutto (20 prove)', () => { if (!B.phase) benchRunAll(); }, { size: 12, active: !!B.phase });
  const L = B.live;
  text(`Ora: ${B.method}, ${B.n} soldati · ${(1000 / L.frame).toFixed(0)} fps · CPU ${L.cpu.toFixed(2)} ms · GPU ${B.gpu.length ? B.gpu[B.gpu.length - 1].toFixed(2) + ' ms' : (B.ext ? '...' : 'non disponibile')}`, 28, 222, 13, HC.text, 'left');
  text(`Draw call ${B.calls} · triangoli ${B.trisNow} · cottura ${B.bakeMs.toFixed(0)} ms · VAT ${(B.vat.bytes / 1048576).toFixed(1)} MB, ossa ${(B.bk.data.byteLength / 1024).toFixed(0)} KB`, 28, 244, 13, HC.dim, 'left');
  text(`Camera: ${B.near ? 'zoom vicino' : 'zoom normale'} di gioco (N cambia) · Esc torna al banco`, 28, 266, 13, HC.dim, 'left');
  text('CPU: muoverli, animarli e la chiamata di disegno; GPU: il disegno sulla scheda video', 28, 288, 12, HC.dim, 'left');
  // the results
  if (B.results.length) {
    const x0 = W - 520, rows = B.results.length;
    panel(x0, 14, 506, 40 + rows * 19);
    text('metodo  soldati   fps   p95 ms   CPU ms   GPU ms   draw', x0 + 14, 32, 12, HC.gold, 'left');
    B.results.forEach((res, i) => text(`${res.metodo.padEnd(4)}  ${String(res.soldati).padStart(5)}   ${String(res.fps).padStart(5)}   ${String(res.frame_p95_ms).padStart(5)}   ${String(res.cpu_ms).padStart(6)}   ${String(res.gpu_ms == null ? '-' : res.gpu_ms).padStart(6)}   ${res.draw_calls}`, x0 + 14, 52 + i * 19, 12, HC.text, 'left'));
  }
}

// ?bench=auto: straight to the benchmark once the model is read, every run in a row; with &report=<url> (a local
// receiver, for measuring in a foreground window) the results are sent there as JSON when the last run ends.
let BENCH_AUTO = null; // read at the first frame: params is set by index.html after this file
on('benchDone', () => {
  const url = params.get('report'); if (!url || !/^http:\/\/(127\.0\.0\.1|localhost)[:/]/.test(url)) return;
  const info = { results: BENCH.results, ua: navigator.userAgent, gpu: (() => { const d = BENCH.gl.getExtension('WEBGL_debug_renderer_info'); return d ? BENCH.gl.getParameter(d.UNMASKED_RENDERER_WEBGL) : ''; })(), size: [innerWidth, innerHeight, devicePixelRatio] };
  fetch(url, { method: 'POST', body: 'data:application/json;base64,' + btoa(unescape(encodeURIComponent(JSON.stringify(info)))) }).catch(() => {});
});
