// PROTOTYPE - NOT FOR PRODUCTION
// Question: guidare il carro, anticipare la torretta lenta e dirigere squadre fragili entro il raggio radio su un terreno che si sbriciola è divertente per un run da 15-20 minuti?
// Date: 2026-12-01
// The infantry bench (the director: "puoi creare un piccolo ambiente di test con l'engine attuale per provarlo come
// movimenti e dimensioni (l'ambiente deve essere accessibile dal gioco principale)"): the rifleman built in Blender
// (tools/asset-pipeline/soldier.py, the skeleton and the animations of the contract) on flat ground with a metre grid,
// rulers, a wall, a crate, a step, the command APC and the old code-built soldier beside him for size. He is not in the
// game: this scene is reached from the title (F) and reads nothing of a run.
//
// How he moves, which the game will reuse: the animations split in two layers, the legs (hips, thighs, shins, feet)
// and the torso (spine to the hands), so he can walk with the legs of one clip and aim with the torso of another; the
// torso then turns toward the target, by the difference between the two clips' hips (hips_yaw in the model's extras)
// plus the angle to the target, up to 100 degrees, and past that he walks backwards. The shot and the flinch are
// additive clips, laid over whatever he is doing.
'use strict';

/** The bench's scene and its rifleman, built once the model is read (labBuild). */
let LAB = null;
/** The torso's bones (three's names: glTF node names lose their dots): the upper layer. */
const LAB_UPPER = new Set(['spine', 'chest', 'neck', 'head', 'upperarmL', 'upperarmR', 'forearmL', 'forearmR', 'handL', 'handR']);
/** The animations in the panel, with their names on the buttons. */
const LAB_ANIMS = [['idle', 'Fermo'], ['walk', 'Cammina'], ['run', 'Corre'], ['crouch', 'Accovacciato'], ['crouch_walk', 'Accovacciato, avanza'],
  ['prone', 'A terra'], ['crawl', 'Striscia'], ['aim', 'Mira'], ['fire', 'Spara'], ['reload', 'Ricarica'], ['hit', 'Colpito'], ['death_1', 'Morte 1'], ['death_2', 'Morte 2']];
/** The cameras: close, the game's nearest zoom, the game's usual zoom. */
const LAB_CAMS = ['Ravvicinata', 'Gioco, zoom vicino', 'Gioco, zoom normale'];

function goInfantryLab() { scene = 'inflab'; if (LAB) labReset(); }

/** Builds the bench once the rifleman's model is read; false until then. */
function labBuild() {
  const id = assetFor('soldier:rifle');
  if (!assetReady(id) || !window.THREE_ADDONS || !R3.ready) return false;
  const s = new THREE.Scene(); modelsLights(s, 0xb9c4c8);
  const gnd = new THREE.Mesh(new THREE.PlaneGeometry(120, 120), new THREE.MeshLambertMaterial({ color: 0x8c8266 }));
  gnd.rotation.x = -Math.PI / 2; s.add(gnd);
  const g1 = new THREE.GridHelper(120, 120, 0x6e6650, 0x6e6650); g1.position.y = 0.005; s.add(g1); // 1 m
  const g5 = new THREE.GridHelper(120, 24, 0x3e3828, 0x3e3828); g5.position.y = 0.01; s.add(g5);  // 5 m
  const box = (w, h, d, col, x, y, z, ry = 0) => { const m = new THREE.Mesh(new THREE.BoxGeometry(w, h, d), new THREE.MeshLambertMaterial({ color: col })); m.position.set(x, y, z); m.rotation.y = ry; s.add(m); return m; };
  box(4, 1, 0.3, 0x9a968c, -3, 0.5, 3.5);        // a wall, 1 m high
  box(1, 1, 1, 0x8a6a3a, -6, 0.5, 0.5);          // a crate, 1 m
  box(2, 0.3, 1.2, 0x7d786c, -3, 0.15, -2.5);     // a step, 30 cm
  box(3, 0.6, 0.5, 0x8d7d58, 3, 0.3, 4.5);        // sandbags, 60 cm (a low cover)
  // the rulers: 2 m and 1 m, a band every 50 cm
  for (const [x, z, h] of [[-0.9, -1.7, 2], [-0.4, -1.9, 1]]) for (let k = 0; k < h * 2; k++) box(0.06, 0.5, 0.06, k % 2 ? 0xf1e4cc : 0xb0402a, x, 0.25 + k * 0.5, z);
  const apc = modelsAPC(1.6, 1); apc.position.set(8, 0, 2); apc.rotation.y = -2.2; if (apc.userData.ring) apc.userData.ring.visible = false; s.add(apc);
  const old = makeSoldier('rifle'); old.position.set(-1.5, 0, -0.4); old.rotation.y = 0.7; s.add(old);
  // the rifleman: the model cloned with its skeleton, flat shaded like the rest
  const fig = THREE_ADDONS.SkeletonUtils.clone(ASSETS.scene[id]);
  fig.traverse(o => { if (o.isMesh) { o.frustumCulled = false; o.material = o.material.clone(); o.material.flatShading = true; o.material.needsUpdate = true; } });
  // the LODs (BODY, BODY_LOD1, BODY_LOD2): one shown at a time, L cycles them
  const lods = [0, 1, 2].map(k => fig.getObjectByName(k ? 'BODY_LOD' + k : 'BODY')).filter(Boolean);
  s.add(fig);
  const root = fig.getObjectByName('SOLDIER'), meta = JSON.parse((root && root.userData.anims) || '{}');
  fig.updateMatrixWorld(true); const bb = new THREE.Box3().setFromObject(fig, true); // the rest pose, skinned: standing, the helmet's top
  const shadow = new THREE.Mesh(new THREE.CircleGeometry(0.42, 20), new THREE.MeshBasicMaterial({ color: 0x000000, transparent: true, opacity: 0.25 }));
  shadow.rotation.x = -Math.PI / 2; shadow.position.y = 0.02; s.add(shadow);
  // the clips, whole and split into the two layers; the shot and the flinch also as additive layers
  const mixer = new THREE.AnimationMixer(fig), clips = {};
  for (const c of ASSETS.anims[id]) {
    const up = c.tracks.filter(t => LAB_UPPER.has(t.name.split('.')[0])), lo = c.tracks.filter(t => !LAB_UPPER.has(t.name.split('.')[0]));
    clips[c.name] = { up: new THREE.AnimationClip(c.name + '_up', c.duration, up), lo: new THREE.AnimationClip(c.name + '_lo', c.duration, lo) };
  }
  const add = n => { const c = THREE.AnimationUtils.makeClipAdditive(ASSETS.anims[id].find(c => c.name === n).clone(), 0); const a = mixer.clipAction(c); a.setLoop(THREE.LoopOnce, 1); a.clampWhenFinished = false; return a; };
  const flash = new THREE.Mesh(new THREE.OctahedronGeometry(0.09), new THREE.MeshBasicMaterial({ color: 0xffd36a })); flash.visible = false; s.add(flash);
  const tracer = new THREE.Line(new THREE.BufferGeometry().setFromPoints([new THREE.Vector3(), new THREE.Vector3()]), new THREE.LineBasicMaterial({ color: 0xffe9a0 })); tracer.visible = false; s.add(tracer);
  const cam = new THREE.PerspectiveCamera(tune.cam_fov, W / H, 0.05, 800);
  LAB = { s, fig, meta, mixer, clips, fire: add('fire'), hit: add('hit'), flash, tracer, shadow, cam, apc, old,
    spine: fig.getObjectByName('spine'), chest: fig.getObjectByName('chest'), muzzle: fig.getObjectByName('FXmuzzle'),
    height: bb.max.y - bb.min.y, tris: (root && root.userData.tris) || 0, budget: (root && root.userData.budget) || 0,
    lods, lodTris: JSON.parse((root && root.userData.lods) || '[]'), lod: 0, ray: new THREE.Raycaster(), plane: new THREE.Plane(new THREE.Vector3(0, 1, 0), 0) };
  mixer.addEventListener('finished', e => labFinished(e.action));
  labLod(0);
  labReset();
  return true;
}

/** Shows the model's LOD k (0 the full one) and hides the others. The box measured at build is BODY's. */
function labLod(k) {
  const L = LAB; if (!L.lods.length) return;
  L.lod = k % L.lods.length; L.lods.forEach((o, i) => { o.visible = i === L.lod; });
}

/** Back on his feet at the start, the camera close. */
function labReset() {
  const L = LAB; L.mixer.stopAllAction();
  Object.assign(L, { x: 0, z: 0, yaw: 0, stance: 'stand', dead: false, reload: false, demo: null, slow: 1, aimHold: 0, fireT: 0, flashT: 0,
    camMode: L.camMode || 0, camYaw: L.camYaw != null ? L.camYaw : 0.6, camDist: null, lo: null, up: null, loName: '', upName: '', tw: 0, back: false, speed: 0 });
  labLayers('idle', 'idle', true);
}

/** Plays clip lo on the legs and up on the torso, cross-fading from what played (instant: no fade). */
function labLayers(lo, up, instant) {
  const L = LAB, f = instant ? 0 : 0.22;
  const swap = (key, name, part) => {
    if (L[key + 'Name'] === name) return;
    const def = L.meta[name] || {}, a = L.mixer.clipAction(L.clips[name][part]);
    a.reset(); a.setLoop(def.loop || L.demo ? THREE.LoopRepeat : THREE.LoopOnce, Infinity); a.clampWhenFinished = !def.loop && !L.demo;
    if (key === 'up' && L.loName === name && L.lo) a.time = L.lo.time; // the same clip on both layers runs in step
    a.play(); if (L[key] && L[key] !== a && f) { a.fadeIn(f); L[key].fadeOut(f); } else if (L[key] && L[key] !== a) L[key].stop();
    L[key] = a; L[key + 'Name'] = name;
  };
  swap('lo', lo, 'lo'); swap('up', up, 'up');
}

/** A one-shot on the torso ended (reload): back to what the stance plays. */
function labFinished(a) { const L = LAB; if (a === L.up && L.reload) { L.reload = false; L.upName = ''; } }

/** The clips the stance and the motion call for: [legs, torso]. */
function labPick(moving, aiming, running) {
  const L = LAB;
  if (L.stance === 'prone') return moving ? ['crawl', 'crawl'] : ['prone', 'prone'];
  if (L.stance === 'crouch') return moving ? ['crouch_walk', aiming ? 'crouch' : 'crouch_walk'] : ['crouch', 'crouch'];
  if (moving) return running ? ['run', 'run'] : ['walk', aiming ? 'aim' : 'walk'];
  return aiming ? ['aim', 'aim'] : ['idle', 'idle'];
}

function labAngle(a) { while (a > Math.PI) a -= 2 * Math.PI; while (a < -Math.PI) a += 2 * Math.PI; return a; }

function labUpdate(dt) {
  if (!LAB && !labBuild()) { if (pressed('Escape')) scene = 'title'; return; }
  const L = LAB;
  if (pressed('Escape')) { scene = 'title'; return; }
  clickButtons();
  const overUI = UI.buttons.some(b => MS.x >= b.x && MS.x <= b.x + b.w && MS.y >= b.y && MS.y <= b.y + b.h);
  if (pressed('KeyB')) { goInfantryBench(); return; } // the benchmark: four ways to draw many soldiers (inflab_bench.js)
  if (pressed('KeyT')) L.slow = L.slow === 1 ? 0.25 : 1;
  if (pressed('KeyL')) labLod(L.lod + 1);
  if (pressed('KeyV')) { L.camMode = (L.camMode + 1) % LAB_CAMS.length; L.camDist = null; }
  if (down.has('KeyQ')) L.camYaw += dt * 1.6;
  if (down.has('KeyE')) L.camYaw -= dt * 1.6;
  if (MS.wheel) { L.camDist = Math.max(2, Math.min(160, labCamDist() * (1 + 0.12 * MS.wheel))); MS.wheel = 0; }
  const d = dt * L.slow;
  // the cursor on the ground
  L.cam.updateMatrixWorld();
  L.ray.setFromCamera(new THREE.Vector2(MS.x / W * 2 - 1, 1 - MS.y / H * 2), L.cam);
  const P = new THREE.Vector3(); if (L.ray.ray.intersectPlane(L.plane, P)) L.aimPt = P;
  if (L.dead) { if (pressed('Space')) labReset(); }
  else if (L.demo) {
    if (['KeyW', 'KeyA', 'KeyS', 'KeyD', 'KeyC', 'KeyZ', 'Space'].some(pressed)) { L.demo = null; L.loName = L.upName = ''; }
    else if (L.demo === 'fire') { L.fireT -= d; if (L.fireT <= -0.3) labFire(); }
  }
  else {
    if (pressed('KeyC')) L.stance = L.stance === 'crouch' ? 'stand' : 'crouch';
    if (pressed('KeyZ')) L.stance = L.stance === 'prone' ? 'stand' : 'prone';
    if (pressed('KeyH')) L.hit.reset().play();
    if (pressed('KeyK')) { L.dead = true; L.reload = false; L.deathNo = ((L.deathNo || 0) % 2) + 1; const n = 'death_' + L.deathNo; labLayers(n, n); }
    if (pressed('KeyR') && L.stance !== 'prone' && !L.reload) { L.reload = true; L.upName = ''; const a = L.mixer.clipAction(L.clips.reload.up); L.upName = 'reload'; a.reset(); a.setLoop(THREE.LoopOnce, 1); a.clampWhenFinished = true; a.play(); if (L.up && L.up !== a) L.up.fadeOut(0.15); a.fadeIn(0.15); L.up = a; }
  }
  if (!L.dead && !L.demo) {
    const fx = -Math.sin(L.camYaw), fz = -Math.cos(L.camYaw), rx = Math.cos(L.camYaw), rz = -Math.sin(L.camYaw);
    const f = (down.has('KeyW') ? 1 : 0) - (down.has('KeyS') ? 1 : 0), r = (down.has('KeyD') ? 1 : 0) - (down.has('KeyA') ? 1 : 0);
    let mx = fx * f + rx * r, mz = fz * f + rz * r; const ml = Math.hypot(mx, mz);
    const moving = ml > 0.01; if (moving) { mx /= ml; mz /= ml; }
    if (MS.lp && !overUI && !L.reload && L.fireT <= 0) labFire();
    L.fireT -= d; L.aimHold = Math.max(0, L.aimHold - d);
    const aimKey = MS.r || L.aimHold > 0;
    const running = (down.has('ShiftLeft') || down.has('ShiftRight')) && L.stance === 'stand' && !aimKey;
    const [lo, up] = labPick(moving, aimKey && L.stance !== 'prone', running);
    labLayers(lo, L.reload ? 'reload' : up);
    const aimYaw = L.aimPt ? Math.atan2(L.aimPt.x - L.x, L.aimPt.z - L.z) : L.yaw;
    let want = L.yaw; L.back = false;
    if (moving) {
      const my = Math.atan2(mx, mz); want = my;
      if (aimKey && L.stance !== 'prone' && Math.abs(labAngle(my - aimYaw)) > 1.75) { want = my + Math.PI; L.back = true; } // past 100 degrees: backwards
    } else if (aimKey) want = aimYaw;
    const rate = L.stance === 'prone' ? 1.4 : L.stance === 'crouch' ? 5 : 8;
    const dy = labAngle(want - L.yaw); L.yaw += Math.sign(dy) * Math.min(Math.abs(dy), rate * d);
    L.speed = moving ? ((L.meta[lo] && L.meta[lo].speed) || 1) : 0;
    L.x += mx * L.speed * d; L.z += mz * L.speed * d;
    if (L.lo) L.lo.timeScale = L.back ? -1 : 1;
    // the torso toward the target: the two clips' hips apart, plus the angle off the legs
    const Hy = n => (L.meta[n] && L.meta[n].hips_yaw || 0) * Math.PI / 180;
    L.tw = aimKey && L.stance !== 'prone' ? Math.max(-1.75, Math.min(1.75, labAngle(aimYaw - L.yaw) + Hy(L.upName) - Hy(L.loName))) : 0;
  } else L.tw = 0;
  L.mixer.update(d);
  if (L.tw) { const q = new THREE.Quaternion(); q.setFromAxisAngle(new THREE.Vector3(0, 1, 0), L.tw * 0.4); L.spine.quaternion.multiply(q); q.setFromAxisAngle(new THREE.Vector3(0, 1, 0), L.tw * 0.6); L.chest.quaternion.multiply(q); }
  L.fig.position.set(L.x, 0, L.z); L.fig.rotation.y = L.yaw; L.shadow.position.set(L.x, 0.02, L.z);
  L.flashT -= d; L.flash.visible = L.tracer.visible = L.flashT > 0;
  MS.lp = MS.rp = MS.lr = MS.rr = false;
}

/** A shot: the additive recoil over whatever he does, the flash at the muzzle, a tracer to the cursor (or 40 m ahead). */
function labFire() {
  const L = LAB;
  if (L.stance === 'stand' && !MS.r && !L.demo) L.aimHold = 1.2; // from the low ready he shoulders the rifle first
  L.fire.reset().play(); L.fireT = 0.16; L.flashT = 0.08;
  L.fig.updateMatrixWorld(true);
  const m = new THREE.Vector3(); L.muzzle.getWorldPosition(m); L.flash.position.copy(m);
  const to = L.aimPt && !L.demo ? L.aimPt.clone().setY(Math.max(0.3, m.y * 0.6)) : m.clone().add(new THREE.Vector3(Math.sin(L.yaw) * 40, 0, Math.cos(L.yaw) * 40));
  L.tracer.geometry.setFromPoints([m, to]);
  tone(150, 0.06, 'square', 0.18);
}

/** The camera's distance: the one set with the wheel, or the mode's. */
function labCamDist() { const L = LAB; return L.camDist || [5.5, tune.cam_dist_min, tune.cam_dist][L.camMode]; }

function labDraw() {
  ctx.clearRect(0, 0, W, H); UI.buttons = [];
  if (!LAB) { ctx.fillStyle = '#2a2622'; ctx.fillRect(0, 0, W, H); text('Banco fanteria: il modello del Fuciliere si sta caricando...  (Esc: titolo)', W / 2, H / 2, 20, HC.text); return; }
  const L = LAB, r = R3.renderer, k = (parseInt(R3.gl.style.width) || W) / W;
  vehWeatherSync();
  // the camera: close, or the game's pitch for that distance (between its near and far pitch)
  const dist = labCamDist(), zk = Math.max(0, Math.min(1, (dist - tune.cam_dist_min) / (tune.cam_dist_max - tune.cam_dist_min)));
  const pitch = (dist < 12 ? 16 : tune.cam_pitch_near + (tune.cam_pitch - tune.cam_pitch_near) * zk) * Math.PI / 180;
  const ty = dist < 12 ? 0.9 : 0;
  L.cam.position.set(L.x + Math.sin(L.camYaw) * Math.cos(pitch) * dist, ty + Math.sin(pitch) * dist, L.z + Math.cos(L.camYaw) * Math.cos(pitch) * dist);
  L.cam.lookAt(L.x, ty, L.z); L.cam.fov = tune.cam_fov; L.cam.aspect = W / H; L.cam.updateProjectionMatrix();
  r.setViewport(0, 0, W * k, H * k); r.render(L.s, L.cam);
  // labels on the scene, at the close camera
  if (dist < 30) {
    const lab = (x, y, z, s) => { const v = new THREE.Vector3(x, y, z).project(L.cam); if (v.z < 1) text(s, (v.x + 1) / 2 * W, (1 - v.y) / 2 * H, 13, '#1e1a14'); };
    lab(-0.9, 2.2, -1.7, '2 m'); lab(-0.4, 1.2, -1.9, '1 m'); lab(-1.5, 2.0, -0.4, 'soldato di oggi (cubi)'); lab(-3, 1.2, 3.5, 'muro 1 m');
    lab(-6, 1.2, 0.5, 'cassa 1 m'); lab(-3, 0.5, -2.5, 'gradino 30 cm'); lab(3, 0.8, 4.5, 'sacchi 60 cm'); lab(8, 3.6, 2, 'APC di comando');
  }
  // the panel: what he does, the keys
  panel(14, 14, 400, 268);
  text('Banco fanteria · Fuciliere', 28, 34, 18, HC.gold, 'left');
  const st = { stand: 'in piedi', crouch: 'accovacciato', prone: 'a terra' }[L.stance];
  const lines = [
    `Modello: ${L.height.toFixed(2).replace('.', ',')} m con l'elmetto · LOD${L.lod} ${L.lodTris[L.lod] || L.tris} triangoli (budget ${L.budget}; LOD ${L.lodTris.join(' / ')})`,
    `Postura: ${L.dead ? 'a terra, colpito' : st}${L.demo ? ' · prova: ' + L.demo : ''}`,
    `Gambe: ${L.loName}${L.back ? ' (all\'indietro)' : ''} · busto: ${L.upName}${L.tw ? ' · busto girato ' + Math.round(L.tw * 180 / Math.PI) + '°' : ''}`,
    `Velocità: ${L.speed.toFixed(2).replace('.', ',')} m/s${L.slow < 1 ? ' · rallentatore 1/4' : ''} · camera: ${LAB_CAMS[L.camMode]}`,
    'W A S D muovono · Maiusc corre · C accovacciato · Z a terra',
    'tasto destro mira · clic spara · R ricarica · H colpito · K muore',
    'Spazio si rialza · T rallentatore · V camera · L dettaglio (LOD) · Q E ruotano · rotella zoom',
    'B benchmark (molti soldati) · Esc torna al titolo',
  ];
  lines.forEach((s, i) => text(s, 28, 62 + i * 27, i < 4 ? 14 : 13, i < 4 ? HC.text : HC.dim, 'left'));
  // the animations, one by one, looped where he stands
  panel(W - 230, 14, 216, 40 + LAB_ANIMS.length * 34);
  text('Animazioni', W - 122, 34, 15, HC.gold);
  LAB_ANIMS.forEach(([n, label], i) => button(W - 220, 50 + i * 34, 196, 28, label, () => labDemo(n), { size: 13, active: L.demo === n }));
  drawCursor();
}

/** Plays one animation whole, looped, where he stands (any move key or stance key ends it). */
function labDemo(n) {
  const L = LAB;
  if (L.demo === n) { L.demo = null; L.loName = L.upName = ''; return; }
  L.dead = false; L.reload = false; L.demo = n; L.loName = L.upName = ''; L.tw = 0; L.speed = 0;
  if (n === 'fire') { labLayers('aim', 'aim'); L.fireT = 0; } else labLayers(n, n);
}
