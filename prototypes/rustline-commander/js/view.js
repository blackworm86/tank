// PROTOTYPE - NOT FOR PRODUCTION
// Question: guidare il carro, anticipare la torretta lenta e dirigere squadre fragili entro il raggio radio su un terreno che si sbriciola è divertente per un run da 15-20 minuti?
// Date: 2026-11-25
// The 3D view (three.js): voxel chunks, voxel-built figures, effects, rings and the isometric camera.
'use strict';

const R3 = { ready: false };
/** Figure palette: the player's olive drab, the raiders' blood red and yellow. */
const PC = {
  olive: 0x5b6c3b, olive2: 0x6f7f47, drab: 0x4a5931, stripe: 0x93b24a, track: 0x2f2a26, wheel: 0x4a4440,
  metal: 0x3a3a38, skin: 0xc99a72, khaki: 0x8b7b55, helmet: 0x3f4b2c, rust: 0x8e4b27, rustD: 0x6a3518,
  red: 0xa62f28, yel: 0xdab33d, leather: 0x4e3a2c, rshirt: 0x7a3b2a, grey: 0x7d7a74, white: 0xe8e2d0,
  cyan: 0x4fe3e0, black: 0x1d1b1a, glass: 0x2a3a40, brass: 0xc9a23a, ghillie: 0x6f7a45, ghillie2: 0x8a8a55,
};
const cam = { x: 0, y: 0, z: 0, yaw: Math.PI / 4, yawT: Math.PI / 4, dist: 70, shake: 0 };

// ---- Setup ----------------------------------------------------------------------------------------
function initView() {
  const gl = document.createElement('canvas'); gl.id = 'gl';
  document.body.insertBefore(gl, document.getElementById('game'));
  const Q = qualityStart(); // js/quality.js: the graphics level for this GPU (antialiasing is fixed with the context)
  const r = new THREE.WebGLRenderer({ canvas: gl, antialias: !CHEAP && Q.aa, powerPreference: 'high-performance', preserveDrawingBuffer: true });
  r.setPixelRatio(CHEAP ? 0.5 : Math.min(devicePixelRatio || 1, 1.5));
  r.shadowMap.enabled = !CHEAP; r.shadowMap.type = THREE.PCFSoftShadowMap;
  R3.renderer = r; R3.gl = gl;
  const sc = new THREE.Scene();
  sc.background = new THREE.Color(0xd9c9a8);
  sc.fog = new THREE.Fog(0xd9c9a8, 120, 320);
  R3.scene = sc;
  R3.camera = new THREE.PerspectiveCamera(tune.cam_fov, W / H, 1, 1500);
  sc.add(new THREE.HemisphereLight(0xffeedd, 0x5e5238, 1.35));
  const sun = new THREE.DirectionalLight(0xfff0d8, 2.5);
  sun.castShadow = !CHEAP;
  sun.shadow.mapSize.set(2048, 2048);
  Object.assign(sun.shadow.camera, { left: -80, right: 80, top: 80, bottom: -80, near: 1, far: 320 });
  sun.shadow.bias = -0.0006; sun.shadow.normalBias = 0.04;
  sc.add(sun); sc.add(sun.target); R3.sun = sun;
  qualityApply(); // pixel ratio, shadows and bloom for the level picked

  // every voxel face gets a thin darker rim: the voxel look stays readable from far away
  const tc = document.createElement('canvas'); tc.width = tc.height = 16;
  const x = tc.getContext('2d');
  x.fillStyle = '#fff'; x.fillRect(0, 0, 16, 16);
  x.fillStyle = 'rgb(205,200,195)'; x.fillRect(0, 0, 16, 1); x.fillRect(0, 15, 16, 1); x.fillRect(0, 0, 1, 16); x.fillRect(15, 0, 1, 16);
  x.fillStyle = 'rgb(238,236,232)'; for (let i = 0; i < 9; i++) x.fillRect(2 + (i * 5) % 12, 2 + (i * 7) % 12, 1, 1);
  const tex = new THREE.CanvasTexture(tc);
  tex.magFilter = THREE.NearestFilter; tex.minFilter = THREE.NearestMipmapLinearFilter; tex.colorSpace = THREE.SRGBColorSpace;
  R3.atlas = makeVoxAtlas(); // biomes.js: a patterned tile per voxel kind (bricks, tiles, panes, planks...)
  R3.voxMat = new THREE.MeshLambertMaterial({ vertexColors: true, map: R3.atlas.tex });
  R3.vlin = VCOL.map(h => new THREE.Color(h || 0));
  R3.chunks = new Map(); R3.chunkGroup = new THREE.Group(); sc.add(R3.chunkGroup);

  initTerrain(); // terrain.js: ground textures, ground material, trees, tufts, stones
  R3.water = new THREE.Mesh(new THREE.PlaneGeometry(1, 1), new THREE.MeshPhongMaterial({ color: 0x3d5a50, specular: 0x9fb0a6, shininess: 90, transparent: true, opacity: 0.84, depthWrite: false, normalMap: R3.terTex.wn, normalScale: new THREE.Vector2(0.55, 0.55) }));
  R3.water.rotation.x = -Math.PI / 2; R3.water.receiveShadow = !CHEAP; sc.add(R3.water); R3.water.visible = false; // the water is drawn cell by cell (js/water.js)
  R3.outer = new THREE.Mesh(new THREE.PlaneGeometry(4000, 4000), new THREE.MeshBasicMaterial({ color: 0x000000, fog: false })); // the void past the map's edge
  R3.outer.rotation.x = -Math.PI / 2; sc.add(R3.outer);

  R3.units = new THREE.Group(); sc.add(R3.units);
  R3.box = new THREE.BoxGeometry(1, 1, 1);
  R3.mats = new Map();
  // debris cubes
  R3.debris = new THREE.InstancedMesh(R3.box, new THREE.MeshLambertMaterial({ color: 0xffffff }), 2000);
  R3.debris.instanceMatrix.setUsage(THREE.DynamicDrawUsage);
  R3.debris.setColorAt(0, new THREE.Color(1, 1, 1)); R3.debris.count = 0; R3.debris.castShadow = !CHEAP;
  R3.debris.frustumCulled = false;
  sc.add(R3.debris);
  // tracers
  R3.tracerGeo = new THREE.BufferGeometry();
  R3.tracerPos = new Float32Array(600 * 6); R3.tracerCol = new Float32Array(600 * 6);
  R3.tracerGeo.setAttribute('position', new THREE.BufferAttribute(R3.tracerPos, 3).setUsage(THREE.DynamicDrawUsage));
  R3.tracerGeo.setAttribute('color', new THREE.BufferAttribute(R3.tracerCol, 3).setUsage(THREE.DynamicDrawUsage));
  R3.tracers = new THREE.LineSegments(R3.tracerGeo, new THREE.LineBasicMaterial({ vertexColors: true, transparent: true, opacity: 0.95, fog: false }));
  R3.tracers.frustumCulled = false; sc.add(R3.tracers);
  // iteration 192: a bullet's tracer is a glowing rod, never thinner than fx_tracer_px on screen: a coloured glow and a
  // white-hot core, both brighter than white so they bloom (js/post.js); the thin lines above are left for the beams
  {
    const rod = new THREE.CylinderGeometry(1, 1, 1, 6, 1, true), mk = op => {
      const m = new THREE.InstancedMesh(rod, new THREE.MeshBasicMaterial({ color: 0xffffff, transparent: true, opacity: op, blending: THREE.AdditiveBlending, depthWrite: false, fog: false }), 900);
      m.instanceMatrix.setUsage(THREE.DynamicDrawUsage); m.setColorAt(0, new THREE.Color(1, 1, 1)); m.count = 0; m.frustumCulled = false; sc.add(m); return m;
    };
    R3.trGlow = mk(0.55); R3.trCore = mk(1);
  }
  // pools for flashes, smoke, shells, order marks, scrap pickups
  R3.pools = {};
  makePool('shell', () => new THREE.Mesh(R3.box, new THREE.MeshBasicMaterial({ color: 0xffd27a, fog: false })));
  makePool('mark', () => { const m = new THREE.Mesh(new THREE.RingGeometry(0.8, 1.05, 24), new THREE.MeshBasicMaterial({ color: 0x4fe3e0, transparent: true, side: THREE.DoubleSide, fog: false })); m.rotation.x = -Math.PI / 2; return m; });
  // the laser's rod: a wide red halo, a red glow and a white-hot core (beam tracers with a w, js/systems/heavyweapons.js);
  // the halo and the glow blend normally, so they stay red on pale sand, where an additive red would wash out
  R3.cyl = new THREE.CylinderGeometry(1, 1, 1, 8, 1, true);
  makePool('beamHalo', () => new THREE.Mesh(R3.cyl, new THREE.MeshBasicMaterial({ color: 0xff3018, transparent: true, opacity: 0.2, depthWrite: false, fog: false })));
  makePool('beamGlow', () => new THREE.Mesh(R3.cyl, new THREE.MeshBasicMaterial({ color: 0xff1a08, transparent: true, opacity: 0.6, depthWrite: false, fog: false })));
  makePool('beamCore', () => new THREE.Mesh(R3.cyl, new THREE.MeshBasicMaterial({ color: 0xffd0b0, transparent: true, opacity: 0.95, blending: THREE.AdditiveBlending, depthWrite: false, fog: false })));
  // iteration 110: the rounds' bodies, by family (projFamily, js/systems/combat.js); each built along +Z, nose forward
  {
    const cyl = (r0, r1, l, seg) => new THREE.CylinderGeometry(r1, r0, l, seg).rotateX(Math.PI / 2);
    const lam = c => new THREE.MeshLambertMaterial({ color: c }), glow = c => new THREE.MeshBasicMaterial({ color: c, transparent: true, blending: THREE.AdditiveBlending, depthWrite: false, fog: false });
    const slugG = cyl(1, 1, 0.75, 8).translate(0, 0, -0.125), tipG = cyl(1, 0, 0.25, 8).translate(0, 0, 0.375);
    makePool('pSlug', () => { const g = new THREE.Group(), m = new THREE.MeshBasicMaterial({ color: 0xffffff, fog: false }); g.add(new THREE.Mesh(slugG, m), new THREE.Mesh(tipG, m)); g.userData.mat = m; return g; });
    makePool('pBall', () => { const m = new THREE.Mesh(new THREE.SphereGeometry(1, 10, 8), lam(0x3b3d30)); m.userData.mat = m.material; return m; });
    makePool('pCan', () => { const m = new THREE.Mesh(cyl(1, 1, 1, 8), lam(0xd8d6cf)); m.userData.mat = m.material; return m; });
    makePool('pRocket', () => {
      const g = new THREE.Group(), body = lam(0x5f6248);
      g.add(new THREE.Mesh(cyl(1, 1, 0.8, 8).translate(0, 0, -0.1), body), new THREE.Mesh(cyl(1, 0, 0.3, 8).translate(0, 0, 0.45), lam(0x8a3a2a)));
      for (let i = 0; i < 4; i++) { const f = new THREE.Mesh(new THREE.BoxGeometry(0.15, 2.4, 0.22).translate(0, 1.2, -0.42), body); f.rotation.z = i * Math.PI / 2; g.add(f); }
      const fl = new THREE.Mesh(cyl(0.8, 0, 0.9, 8).rotateY(Math.PI).translate(0, 0, -0.9), glow(0xffb050)); g.add(fl); g.userData.flame = fl;
      return g;
    });
    makePool('pStreak', () => new THREE.Mesh(cyl(0.2, 1, 1, 8).translate(0, 0, -0.5), glow(0xffa040)));
    makePool('pBlink', () => new THREE.Mesh(new THREE.SphereGeometry(1, 8, 6), glow(0x60ff80)));
  }
  makePool('pick', () => makePickupModel());
  makePool('ammo', () => makeCrateModel(0x5a6a30, PC.yel));
  makePool('loot', () => makeCrateModel(0x2f6f8f, 0x8fe0ff));
  // rings: radio (dashed cyan), dispersion circle, gun line, mouse mark
  R3.radio = makeLoop(128, new THREE.LineDashedMaterial({ color: 0x4fe3e0, dashSize: 1.4, gapSize: 0.9, transparent: true, opacity: 0.9, fog: false }));
  R3.aim = makeLoop(56, new THREE.LineBasicMaterial({ color: 0xffffff, transparent: true, fog: false }));
  R3.aim2 = makeLoop(56, new THREE.LineBasicMaterial({ color: 0x1d1b1a, transparent: true, opacity: 0.5, fog: false }));
  R3.gunLine = makeLine(33, new THREE.LineBasicMaterial({ color: 0xffd080, transparent: true, opacity: 0.7, fog: false }));
  R3.gunRed = makeLine(33, new THREE.LineBasicMaterial({ color: 0xff3a2a, transparent: true, opacity: 0.9, fog: false, depthTest: false }));
  // the coax's scatter (dashed), and a red cross where each weapon's round would hit something in the way
  R3.aimS = makeLoop(40, new THREE.LineDashedMaterial({ color: 0xffffff, dashSize: 0.45, gapSize: 0.35, transparent: true, opacity: 0.95, fog: false }));
  R3.hitX = makeX(0xff3a2a); R3.hitX2 = makeX(0xff7a5a);
  for (const l of [R3.aim, R3.aim2, R3.aimS]) { l.material.depthTest = false; l.renderOrder = 4; } // seen through trees and walls: they mark where the round goes
  // iteration 108: each circle is also painted, flat at the height where the round lands (never stretched up a wall),
  // in a colour that reads on sand, grass, rock and roofs: orange for the main weapon, yellow for the coax
  const disc = (col, op) => { const m = new THREE.Mesh(new THREE.CircleGeometry(1, 48), new THREE.MeshBasicMaterial({ color: col, transparent: true, opacity: op, depthTest: false, depthWrite: false, fog: false, side: THREE.DoubleSide })); m.renderOrder = 3; m.visible = false; R3.scene.add(m); return m; };
  R3.aimFill = disc(0xff7a10, tune.aim_fill); R3.aimSFill = disc(0xffd040, tune.aim_fill * 0.7);
  R3.aimDot = disc(0xffffff, 0.95); R3.aimSDot = disc(0xfff0c0, 0.9); // iteration 141: where the round goes, a solid dot at the ring's centre
  // an armed aimed system (iteration 108): where its round lands, painted, and the dashed edge of what it spreads (the smoke)
  R3.sysFill = disc(0xff7a10, 0.45); R3.sysCloud = disc(0xcfc8bd, 0.18);
  R3.sysRing = makeLoop(64, new THREE.LineDashedMaterial({ color: 0xffffff, dashSize: 0.8, gapSize: 0.5, transparent: true, opacity: 0.95, fog: false, depthTest: false })); R3.sysRing.renderOrder = 4;
  R3.ready = true;
  fitGL();
}
/** A cross of two lines (where a round meets an obstacle), drawn over everything. */
function makeX(col) {
  const g = new THREE.BufferGeometry(); g.setAttribute('position', new THREE.BufferAttribute(new Float32Array(12), 3));
  const l = new THREE.LineSegments(g, new THREE.LineBasicMaterial({ color: col, transparent: true, fog: false, depthTest: false })); l.frustumCulled = false; l.renderOrder = 5; R3.scene.add(l); return l;
}
function placeX(l, x, y, z, r) {
  const p = l.geometry.attributes.position;
  p.setXYZ(0, x - r, y + r, z); p.setXYZ(1, x + r, y - r, z); p.setXYZ(2, x, y + r, z - r); p.setXYZ(3, x, y - r, z + r); p.needsUpdate = true;
}
/**
 * An ellipse lying on the ground (or level at height y when y is given): half-axes ra along the bearing ang
 * (radians, 0 = +z) and rb across it.
 */
function ellipsePoints(line, cx, cz, ra, rb, ang, lift, y, dashed) {
  const a = line.geometry.attributes.position, n = a.count, s = Math.sin(ang), c = Math.cos(ang);
  for (let i = 0; i < n; i++) {
    const t = i / n * Math.PI * 2, u = Math.cos(t) * ra, v = Math.sin(t) * rb, x = cx + s * u + c * v, z = cz + c * u - s * v;
    const h = y != null ? y : hAt(x, z);
    a.setXYZ(i, x, (h < 99 ? Math.max(h, waterLevelAt(x, z)) : world.WL) + lift, z);
  }
  a.needsUpdate = true;
  if (dashed) line.computeLineDistances();
}
/**
 * One round in flight (iteration 110): its family's body, nose along its path, and for a gun's round a glowing tracer
 * streak in its type's colour, as long as it is fast. Far out the rounds grow a little so they still read.
 */
/** A glowing colour above white that keeps its hue under the bloom (iteration 192): each channel squared, then times k. */
function hotCol(c, hex, k) { c.setHex(hex); return c.setRGB(c.r * c.r * k, c.g * c.g * k, c.b * c.b * k); }
const ROUND_SIZE = { small: [0.07, 0.45], shell: [0.11, 0.75], big: [0.15, 1.0], how: [0.2, 1.2], salvo: [0.08, 0.8], rocket: [0.1, 1.1] };
function drawRound(p) {
  const f = projFamily(p), sc = Math.max(1, cam.dist / 55), t = state.t || 0, sp = Math.hypot(p.vx, p.vy, p.vz) || 1;
  const aim = (m) => { m.position.set(p.x, p.y, p.z); m.lookAt(p.x + p.vx, p.y + p.vy, p.z + p.vz); };
  const col = ROUND_COL[p.dtype] ?? ROUND_COL.he, gl = tune.fx_round_glow;
  // iteration 192: never thinner than fx_round_px on screen, and brighter than white in its type's colour (it blooms)
  const cp = R3.camera.position, minR = Math.hypot(p.x - cp.x, p.y - cp.y, p.z - cp.z) * 2 * Math.tan(R3.camera.fov * Math.PI / 360) / Math.max(200, canvas.clientHeight || 800) * tune.fx_round_px / 2;
  if (f === 'small' || f === 'shell' || f === 'big' || f === 'how') {
    const [r0, l0] = ROUND_SIZE[f], thin = p.dtype === 'ap' ? 0.75 : 1, m = poolGet('pSlug'); aim(m);
    const r = Math.max(r0 * thin * sc, f === 'how' ? minR * 0.6 : minR * 0.45);
    m.scale.set(r, r, l0 * sc); if (f === 'how') m.userData.mat.color.setHex(0x3a3630); else hotCol(m.userData.mat.color, col, gl * 0.8);
    if (f !== 'how') { // the tracer: longer the faster, longer still for a piercing round
      const s = poolGet('pStreak'), L = Math.min(5, Math.max(0.8, sp * 0.06)) * (p.dtype === 'ap' ? 1.6 : 1), rs = Math.max(r0 * 1.7 * sc, minR);
      aim(s); s.scale.set(rs, rs, L * sc); hotCol(s.material.color, col, gl); s.material.opacity = 0.9;
    }
  } else if (f === 'gren' || f === 'nade' || f === 'bottle') {
    const m = poolGet('pBall'), r = (f === 'gren' ? 0.16 : f === 'bottle' ? 0.13 : 0.12) * sc; aim(m); m.scale.setScalar(r);
    m.rotation.x += t * 9; m.userData.mat.color.setHex(f === 'bottle' ? 0x4a6a3a : f === 'gren' ? 0x3b3d30 : 0x44503a);
    if (f === 'bottle' || p.dtype === 'fire') { const b = poolGet('pBlink'); b.position.set(p.x, p.y, p.z); b.scale.setScalar(0.18 * sc); b.material.color.setHex(0xff7a30); b.material.opacity = 0.7 + 0.3 * Math.sin(t * 40); }
    else if (f === 'gren') { const s = poolGet('pStreak'); aim(s); s.scale.set(0.2 * sc, 0.2 * sc, 0.8 * sc); s.material.color.setHex(col); s.material.opacity = 0.45; }
  } else if (f === 'canister') {
    const m = poolGet('pCan'); m.position.set(p.x, p.y, p.z); m.rotation.set(t * 7, t * 5, 0); m.scale.set(0.1 * sc, 0.1 * sc, 0.32 * sc);
  } else { // a rocket: body, fins, a flickering motor flame; a guided one blinks green at the nose
    const [r0, l0] = ROUND_SIZE[f], m = poolGet('pRocket'); aim(m); const rr = Math.max(r0 * sc, minR * 0.5); m.scale.set(rr, rr, l0 * sc * Math.max(1, rr / (r0 * sc)));
    if (p.team === 1 && !p.home) { // iteration 192: the Horde's home-made rockets wobble as they fly (the body only: the round keeps its path)
      const ph = t * 14 + (p.ox || 0) * 3.1, wa = 0.22 * Math.min(1, (p.ox != null ? Math.hypot(p.x - p.ox, p.z - p.oz) : 4) / 4);
      m.position.x += -p.vz / sp * Math.sin(ph) * wa; m.position.z += p.vx / sp * Math.sin(ph) * wa; m.position.y += Math.cos(ph * 1.3) * wa * 0.6;
    }
    const fl = m.userData.flame; fl.scale.set(1.2, 1.2, 1 + 0.6 * Math.sin(t * 50 + p.x)); fl.material.opacity = 1; fl.material.color.setHex(0xffb050).multiplyScalar(gl * 1.4);
    if (p.home && p.home.alive && Math.sin(t * 18) > 0) { const b = poolGet('pBlink'); b.position.set(p.x + p.vx / sp * l0 * 0.6, p.y + p.vy / sp * l0 * 0.6, p.z + p.vz / sp * l0 * 0.6); b.scale.setScalar(0.12 * sc); b.material.color.setHex(0x60ff80); b.material.opacity = 1; }
  }
}
/** Lays a painted disc flat at height y: radius ra along the bearing ang, rb across (iteration 108). */
/**
 * Iteration 139 (the director: "il reticolo ... è sempre orientato in orizzontale, non si adegua alla superficie contro
 * cui si sta prendendo la mira; ... non si capisce effettivamente dove cadranno i colpi"): where a round meets what it
 * hits and which way that surface faces. From p (in the open) toward q (in or past the obstacle): the first solid
 * point (rayVoxel, the fine cells of a structure too) and its normal, the side the round comes from, read off which
 * of the six neighbours round the contact are solid (a wall faces sideways, a roof or the ground up, a slope between).
 */
function surfaceHit(p, q) {
  const dx = q.x - p.x, dy = q.y - p.y, dz = q.z - p.z, L = Math.hypot(dx, dy, dz) || 1, ux = dx / L, uy = dy / L, uz = dz / L;
  const h = rayVoxel(p.x, p.y, p.z, ux, uy, uz, L + 1.5);
  const c = h ? { x: p.x + ux * h.t, y: p.y + uy * h.t, z: p.z + uz * h.t } : { x: q.x, y: q.y, z: q.z };
  const e = 0.3, b = { x: c.x - ux * 0.05, y: c.y - uy * 0.05, z: c.z - uz * 0.05 };
  let nx = 0, ny = 0, nz = 0;
  for (const [a, bb, cc] of [[1, 0, 0], [-1, 0, 0], [0, 1, 0], [0, -1, 0], [0, 0, 1], [0, 0, -1]]) if (solidF(b.x + a * e, b.y + bb * e, b.z + cc * e)) { nx -= a; ny -= bb; nz -= cc; }
  let n = Math.hypot(nx, ny, nz);
  if (n < 0.5) { nx = -ux; ny = -uy; nz = -uz; n = 1; } // a lone cell or the open ground: face the round
  nx /= n; ny /= n; nz /= n;
  if (nx * ux + ny * uy + nz * uz > 0) { nx = -nx; ny = -ny; nz = -nz; } // always the side the round comes from
  if (ny > 0.8) { nx = 0; ny = 1; nz = 0; } // the ground and roofs: level, as before
  return { c, n: { x: nx, y: ny, z: nz }, u: { x: ux, y: uy, z: uz } };
}
const _ax = new THREE.Vector3(), _ay = new THREE.Vector3(), _an = new THREE.Vector3(), _aM = new THREE.Matrix4();
/** The two axes of an ellipse lying on the surface S (surfaceHit): the first along the shot as it meets it, the second across. */
function surfAxes(S) {
  _an.set(S.n.x, S.n.y, S.n.z);
  _ax.set(S.u.x, S.u.y, S.u.z).addScaledVector(_an, -_ax.dot(_an)); // the shot's direction laid on the surface
  if (_ax.lengthSq() < 0.04) _ax.set(0, 1, 0).addScaledVector(_an, -_an.y); // head-on into a wall: the range error lands up or down it
  if (_ax.lengthSq() < 1e-4) _ax.set(1, 0, 0);
  _ax.normalize(); _ay.crossVectors(_an, _ax).normalize();
}
/** An ellipse on the surface S: half-axes ra along the shot and rb across, lifted lift off it. */
function surfEllipse(line, S, ra, rb, lift, dashed) {
  surfAxes(S); const a = line.geometry.attributes.position, n = a.count, c = S.c;
  for (let i = 0; i < n; i++) {
    const t = i / n * Math.PI * 2, u = Math.cos(t) * ra, v = Math.sin(t) * rb;
    a.setXYZ(i, c.x + _ax.x * u + _ay.x * v + _an.x * lift, c.y + _ax.y * u + _ay.y * v + _an.y * lift, c.z + _ax.z * u + _ay.z * v + _an.z * lift);
  }
  a.needsUpdate = true;
  if (dashed) line.computeLineDistances();
}
/**
 * Iteration 181: an ellipse on the surface S (surfaceHit) as screen points, for the sight drawn on the HUD with lines of
 * any width: n points from angle a0 round to a1 (radians in the ellipse's own frame), half-axes ra along the shot, rb across.
 */
function surfScreen(S, ra, rb, lift, n, a0 = 0, a1 = Math.PI * 2) {
  surfAxes(S); const c = S.c, out = [];
  for (let i = 0; i <= n; i++) {
    const t = a0 + (a1 - a0) * i / n, u = Math.cos(t) * ra, v = Math.sin(t) * rb;
    const p = toScreen(c.x + _ax.x * u + _ay.x * v + _an.x * lift, c.y + _ax.y * u + _ay.y * v + _an.y * lift, c.z + _ax.z * u + _ay.z * v + _an.z * lift);
    if (p.on) out.push(p);
  }
  return out;
}
/** A painted disc on the surface S (the circle mesh's x along the shot, its y across, its face out of the surface). */
function surfDisc(m, S, ra, rb, lift, col, op) {
  surfAxes(S); m.visible = true;
  m.position.set(S.c.x + _an.x * lift, S.c.y + _an.y * lift, S.c.z + _an.z * lift);
  m.quaternion.setFromRotationMatrix(_aM.makeBasis(_ax, _ay, _an)); m.scale.set(ra, rb, 1);
  m.material.color.setHex(col); m.material.opacity = op;
}
function fillDisc(m, x, y, z, ra, rb, ang, col, op) {
  m.visible = true; m.position.set(x, y, z); m.rotation.set(-Math.PI / 2, ang - Math.PI / 2, 0, 'YXZ'); m.scale.set(ra, rb, 1);
  m.material.color.setHex(col); m.material.opacity = op;
}
function makePool(name, make) { R3.pools[name] = { make, items: [], used: 0 }; }
function poolGet(name) {
  const p = R3.pools[name];
  if (p.used >= p.items.length) { const m = p.make(); p.items.push(m); R3.scene.add(m); }
  const m = p.items[p.used++]; m.visible = true; return m;
}
function poolsBegin() { for (const k in R3.pools) R3.pools[k].used = 0; }
function poolsEnd() { for (const k in R3.pools) { const p = R3.pools[k]; for (let i = p.used; i < p.items.length; i++) p.items[i].visible = false; } }
function makeLoop(n, m) {
  const g = new THREE.BufferGeometry(); g.setAttribute('position', new THREE.BufferAttribute(new Float32Array(n * 3), 3));
  const l = new THREE.LineLoop(g, m); l.frustumCulled = false; R3.scene.add(l); return l;
}
function makeLine(n, m) {
  const g = new THREE.BufferGeometry(); g.setAttribute('position', new THREE.BufferAttribute(new Float32Array(n * 3), 3));
  const l = new THREE.Line(g, m); l.frustumCulled = false; R3.scene.add(l); return l;
}
/** Sizes the GL canvas to match the HUD canvas. */
function fitGL() {
  if (!R3.ready) return;
  const c = document.getElementById('game');
  const w = parseInt(c.style.width) || W, h = parseInt(c.style.height) || H;
  R3.renderer.setSize(w, h, false);
  Object.assign(R3.gl.style, { width: w + 'px', height: h + 'px', left: c.style.left, top: c.style.top });
}

// ---- Voxel chunks ---------------------------------------------------------------------------------
const FACES = [
  { n: [1, 0, 0], c: [[1, 0, 0], [1, 1, 0], [1, 1, 1], [1, 0, 1]] },
  { n: [-1, 0, 0], c: [[0, 0, 1], [0, 1, 1], [0, 1, 0], [0, 0, 0]] },
  { n: [0, 1, 0], c: [[0, 1, 1], [1, 1, 1], [1, 1, 0], [0, 1, 0]] },
  { n: [0, -1, 0], c: [[0, 0, 0], [1, 0, 0], [1, 0, 1], [0, 0, 1]] },
  { n: [0, 0, 1], c: [[1, 0, 1], [1, 1, 1], [0, 1, 1], [0, 0, 1]] },
  { n: [0, 0, -1], c: [[0, 0, 0], [0, 1, 0], [1, 1, 0], [1, 0, 0]] },
];
const UVS = [[0, 0], [0, 1], [1, 1], [1, 0]];
const NATURAL = new Set([V.SAND, V.DIRT, V.ROCK, V.RED, V.ROAD]);
/**
 * The voxel look's ground: each column's natural ground is one top surface through its four corner heights
 * (cornerOf in world.js, the same surface the tank rides: a 1-voxel step is a slope, a cliff a wall), and side
 * walls, layer by layer, wherever this column's edge stands above its neighbour's. gh(x, z) is the ground height.
 */
function pushGround(x, z, gh, quad) {
  const g = gh(x, z); if (g <= 0) return;
  const base = VH * (x + world.N * z), top = world.vox[base + g - 1];
  const c = [cornerOf(gh, x, z, g, 0, 0), cornerOf(gh, x, z, g, 1, 0), cornerOf(gh, x, z, g, 0, 1), cornerOf(gh, x, z, g, 1, 1)];
  const cov = world.vox[base + g]; // a built voxel on the ground hides its top
  if (!cov || cov === V.TREE || world.fmark[base + g] === 1) { // (a structure's cell: its fine cells stand on the drawn ground)
    const dx = ((c[1] - c[0]) + (c[3] - c[2])) / 2, dz = ((c[2] - c[0]) + (c[3] - c[1])) / 2, L = Math.hypot(dx, 1, dz);
    quad(top, g - 1, [-dx / L, 1 / L, -dz / L], [[0, c[2], 1], [1, c[3], 1], [1, c[1], 0], [0, c[0], 0]], true);
  }
  // side walls: the edge between two corners (px, pz) of this column against the neighbour across it
  for (const [nx, nz, e0, e1] of [[1, 0, [1, 0], [1, 1]], [-1, 0, [0, 1], [0, 0]], [0, 1, [1, 1], [0, 1]], [0, -1, [0, 0], [1, 0]]]) {
    const xx = x + nx, zz = z + nz, inside = inMap(xx, zz), gn = inside ? gh(xx, zz) : 0;
    const tops = [c[e0[0] + 2 * e0[1]], c[e1[0] + 2 * e1[1]]];
    const bots = [e0, e1].map(([px, pz]) => inside ? Math.min(cornerOf(gh, xx, zz, gn, px - nx, pz - nz), gn) : 0);
    if (tops[0] <= bots[0] + 1e-3 && tops[1] <= bots[1] + 1e-3) continue;
    const lo = Math.floor(Math.min(bots[0], bots[1])), hi = Math.ceil(Math.max(tops[0], tops[1]));
    for (let y = lo; y < hi; y++) {
      const t0 = Math.min(Math.max(tops[0], y), y + 1), t1 = Math.min(Math.max(tops[1], y), y + 1);
      const b0 = Math.min(Math.max(bots[0], y), y + 1), b1 = Math.min(Math.max(bots[1], y), y + 1);
      if (t0 - b0 < 1e-3 && t1 - b1 < 1e-3) continue;
      const t = y < g ? world.vox[base + y] || top : top;
      quad(t, y, [nx, 0, nz], [[e0[0], b0, e0[1]], [e0[0], t0, e0[1]], [e1[0], t1, e1[1]], [e1[0], b1, e1[1]]], false);
    }
  }
  return Math.min(c[0], c[1], c[2], c[3]);
}
function buildChunkGeo(cx, cz) {
  const N = world.N, x0 = cx * 16, z0 = cz * 16;
  const pos = [], nor = [], col = [], uv = [], idx = [];
  let vcount = 0;
  const sm = smoothLook(), snowy = !!BIOME().snow;
  // the voxel look: the chunk's ground heights with a margin, read once
  const GH = sm ? null : new Int16Array(20 * 20);
  if (!sm) for (let b = 0; b < 20; b++) for (let a = 0; a < 20; a++) { const x = Math.min(N - 1, Math.max(0, x0 - 2 + a)), z = Math.min(N - 1, Math.max(0, z0 - 2 + b)); GH[a + 20 * b] = groundOf(x, z); }
  const gh = (x, z) => { const a = x - x0 + 2, b = z - z0 + 2; if (a >= 0 && b >= 0 && a < 20 && b < 20) return GH[a + 20 * b]; return groundOf(Math.min(N - 1, Math.max(0, x)), Math.min(N - 1, Math.max(0, z))); };
  let qx = 0, qz = 0;
  const quad = (t, y, n, pts, isTop) => { // one face of the drawn ground: corners [px, height, pz] of column (qx, qz)
    const bc = R3.vlin[t];
    let k = 0.96 + hash2(qx * 7 + y * 3, qz * 13 - y, 77) * tune.vox_jitter; // a faint per-voxel shade, no checkerboard
    if (isTop) {
      k *= 0.92 + vnoise(qx / 6, qz / 6, 5) * 0.16;
      // iteration 77: height reads as light, a drop the tank cannot drive as a lit rim over a dark foot
      k *= 1 + tune.height_tint * Math.max(-0.5, Math.min(0.7, (y + 1 - world.WL) / 16 - 0.25));
      const g = y + 1; let lo = g, hi = g;
      for (const [a, b] of [[1, 0], [-1, 0], [0, 1], [0, -1]]) { const n = gh(qx + a, qz + b); if (n < lo) lo = n; if (n > hi) hi = n; }
      if (g - lo >= tune.map_cliff) k *= tune.cliff_rim; else if (hi - g >= tune.map_cliff) k *= tune.cliff_foot;
    } else k *= tune.side_dark * (0.85 + 0.15 * Math.min(1, y / 14));
    for (let i = 0; i < 4; i++) {
      const [px, h, pz] = pts[i];
      pos.push(qx + px, h, qz + pz); nor.push(n[0], n[1], n[2]);
      const uu = isTop ? px : (n[0] ? pz : px), vv = isTop ? pz : h - y, au = atlasUV(t, n[0] < 0 || n[2] > 0 ? 1 - uu : uu, vv);
      col.push(bc.r * k, bc.g * k, bc.b * k); uv.push(au[0], au[1]);
    }
    idx.push(vcount, vcount + 1, vcount + 2, vcount, vcount + 2, vcount + 3);
    vcount += 4;
  };
  // smooth look: a neighbour that is ground below the drawn surface, or a tree, counts as open
  const solidN = (x, y, z) => { const t = getV(x, y, z); if (!t || t === V.TREE) return false; if (inMap(x, z) && y >= 0 && y < VH && world.fmark[vi(x, y, z)] === 1) return false; if (!sm || !GROUNDV.has(t) || !inMap(x, z)) return true; return y >= TER.ground[x + N * z]; };
  for (let z = z0; z < z0 + 16; z++) for (let x = x0; x < x0 + 16; x++) {
    if (!inMap(x, z)) continue;
    const top = world.hmap[x + N * z], base = VH * (x + N * z), gtop = sm ? TER.ground[x + N * z] : 0;
    // a building's walls reach down past the drawn ground so no gap shows under them
    let skirt = 0, g0 = 0, low = 0;
    if (!sm) { qx = x; qz = z; g0 = gh(x, z); if (FG.h) low = 0.6; else { const m = pushGround(x, z, gh, quad); low = m === undefined ? g0 : g0 - m; } } // the ground drawn on its 25 cm grid (js/ground.js) or as a surface; built voxels from its top
    if (sm && top > gtop) { let lo = gtop; for (let dz = -2; dz <= 2; dz++) for (let dx = -2; dx <= 2; dx++) if (inMap(x + dx, z + dz)) lo = Math.min(lo, TER.gs[x + dx + N * (z + dz)]); skirt = gtop - lo + 0.6; }
    for (let y = sm ? gtop : g0; y < top; y++) {
      const t = world.vox[base + y]; if (!t || t === V.TREE || world.fmark[base + y] === 1) continue; // a structure draws its own fine cells (js/structs.js)
      const bc = R3.vlin[t], snowTop = snowy && y === top - 1 && !GROUNDV.has(t); // snow on the roofs in the ice lands
      const v = 0.96 + hash2(x * 7 + y * 3, z * 13 - y, 77) * tune.vox_jitter;
      // voxel look: the lowest built voxel's sides reach down to the column's lowest ground corner, so no gap shows
      if (!sm && y === g0 && low > 0) skirt = low;
      else if (!sm) skirt = 0;
      for (let f = 0; f < 6; f++) {
        const F = FACES[f];
        if (f === 3 && (y === 0 || y === (sm ? gtop : g0))) continue;
        if (solidN(x + F.n[0], y + F.n[1], z + F.n[2])) continue;
        let k = v;
        if (f === 2 && NATURAL.has(t)) k *= 0.92 + vnoise(x / 6, z / 6, 5) * 0.16;
        if (f !== 2 && f !== 3) k *= 0.8 + 0.2 * Math.min(1, y / 14);
        for (let i = 0; i < 4; i++) {
          const c = F.c[i];
          pos.push(x + c[0], y + c[1] - (skirt && y === (sm ? gtop : g0) && !c[1] && f !== 2 ? skirt : 0), z + c[2]); nor.push(F.n[0], F.n[1], F.n[2]);
          const uu = F.n[0] ? c[2] : c[0], vv = F.n[1] ? c[2] : c[1], au = atlasUV(t, F.n[0] < 0 || F.n[2] > 0 ? 1 - uu : uu, vv);
          if (snowTop && f === 2) col.push(0.62 + bc.r * k * 0.3, 0.64 + bc.g * k * 0.3, 0.68 + bc.b * k * 0.3); else col.push(bc.r * k, bc.g * k, bc.b * k);
          uv.push(au[0], au[1]);
        }
        idx.push(vcount, vcount + 1, vcount + 2, vcount, vcount + 2, vcount + 3);
        vcount += 4;
      }
    }
  }
  const g = new THREE.BufferGeometry();
  g.setAttribute('position', new THREE.Float32BufferAttribute(pos, 3));
  g.setAttribute('normal', new THREE.Float32BufferAttribute(nor, 3));
  g.setAttribute('color', new THREE.Float32BufferAttribute(col, 3));
  g.setAttribute('uv', new THREE.Float32BufferAttribute(uv, 2));
  g.setIndex(vcount > 65535 ? new THREE.Uint32BufferAttribute(idx, 1) : new THREE.Uint16BufferAttribute(idx, 1));
  g.computeBoundingSphere();
  return g;
}
function setChunk(key) {
  const cx = key % 64, cz = Math.floor(key / 64);
  if (cx * 16 >= world.N || cz * 16 >= world.N) return;
  let m = R3.chunks.get(key);
  if (smoothLook()) terrainCells(cx * 16 - 2, cz * 16 - 2, cx * 16 + 17, cz * 16 + 17);
  const g = buildChunkGeo(cx, cz);
  if (m) { m.geometry.dispose(); m.geometry = g; }
  else { m = new THREE.Mesh(g, R3.voxMat); m.castShadow = !CHEAP; m.receiveShadow = !CHEAP; R3.chunks.set(key, m); R3.chunkGroup.add(m); }
  setTerrainChunk(key);
  if (!smoothLook()) groundChunk(key); // the 25 cm ground (js/ground.js)
  TER.decorDirty = true;
}
/** Throws away every chunk and builds the new world's. */
function rebuildWorldView() {
  if (!R3.ready) return;
  for (const m of R3.chunks.values()) { m.geometry.dispose(); R3.chunkGroup.remove(m); }
  R3.chunks.clear(); clearTerrainChunks();
  R3.look = smoothLook(); terrainReset();
  const n = world.N / 16;
  for (let cz = 0; cz < n; cz++) for (let cx = 0; cx < n; cx++) setChunk(cx + cz * 64);
  world.dirty.clear();
  applyBiomeView(); rebuildDecor(); buildPropsView();
  rebuildStructsView(); // js/structs.js: one mesh a structure
  if (!smoothLook()) rebuildGroundView(); // js/ground.js: the 25 cm ground
  rebuildWaterView(); // js/water.js: the water, cell by cell
  const WS = world.N;
  R3.terTex.wn.repeat.set(WS / 9, WS / 9);
  R3.water.scale.set(WS, WS, 1); R3.water.position.set(world.N / 2, world.WL - 0.2, world.N / 2);
  R3.outer.position.set(world.N / 2, -0.5, world.N / 2);
  for (const c of R3.units.children.slice()) dropFigure(c);
  R3.worldGen = world.gen;
}
function rebuildDirty(max) {
  let n = 0;
  for (const k of world.dirty) { setChunk(k); world.dirty.delete(k); if (++n >= max) break; }
}

// ---- Figures, every one built from voxels ---------------------------------------------------------
function mat(hex) { let m = R3.mats.get(hex); if (!m) { m = new THREE.MeshLambertMaterial({ color: hex }); R3.mats.set(hex, m); } return m; }
function bx(p, sx, sy, sz, hex, x, y, z, rx = 0, ry = 0, rz = 0) {
  const m = new THREE.Mesh(R3.box, mat(hex)); m.scale.set(sx, sy, sz); m.position.set(x, y, z); m.rotation.set(rx, ry, rz);
  m.castShadow = !CHEAP; p.add(m); return m;
}
/** The one material of the merged figures: each box keeps its colour in its vertices. */
function figMat() { return R3.figMat || (R3.figMat = new THREE.MeshLambertMaterial({ vertexColors: true })); }
/**
 * A figure built from boxes (bx), drawn in far fewer calls (iteration 99): in each group of the figure, the boxes that
 * never move on their own become one mesh with the boxes' colours in its vertices. A group still turns, swings or
 * recoils as one (a turret, a gun, an arm), so nothing the game moves changes. Left as they are: the parts the figure
 * names in its userData (legs, a radar dish), hidden boxes, and any box not in a plain mat() colour.
 */
function mergeFigure(g) {
  const keep = new Set(), note = v => { if (v && v.isObject3D) keep.add(v); else if (Array.isArray(v)) v.forEach(note); };
  for (const k in g.userData) note(g.userData[k]);
  const by = new Map();
  g.traverse(o => {
    if (!o.isMesh || o.isInstancedMesh || o.geometry !== R3.box || !o.visible || keep.has(o) || !o.parent) return;
    if (o.material !== R3.mats.get(o.material.color.getHex())) return; // a material of its own (a glow, a flash): not a plain colour
    (by.get(o.parent) || by.set(o.parent, []).get(o.parent)).push(o);
  });
  const B = R3.box, bp = B.attributes.position, bn = B.attributes.normal, bi = B.index, nv = bp.count, v = new THREE.Vector3(), N = new THREE.Matrix3();
  for (const [p, list] of by) {
    if (list.length < 2) continue;
    const pos = new Float32Array(list.length * nv * 3), nor = new Float32Array(list.length * nv * 3), col = new Float32Array(list.length * nv * 3), idx = [];
    let cast = false;
    list.forEach((o, j) => {
      o.updateMatrix(); N.getNormalMatrix(o.matrix); const c = o.material.color; cast = cast || o.castShadow;
      for (let i = 0; i < nv; i++) {
        const k = (j * nv + i) * 3;
        v.fromBufferAttribute(bp, i).applyMatrix4(o.matrix); pos[k] = v.x; pos[k + 1] = v.y; pos[k + 2] = v.z;
        v.fromBufferAttribute(bn, i).applyMatrix3(N).normalize(); nor[k] = v.x; nor[k + 1] = v.y; nor[k + 2] = v.z;
        col[k] = c.r; col[k + 1] = c.g; col[k + 2] = c.b;
      }
      for (let i = 0; i < bi.count; i++) idx.push(bi.getX(i) + j * nv);
      p.remove(o);
    });
    const G = new THREE.BufferGeometry();
    G.setAttribute('position', new THREE.BufferAttribute(pos, 3)); G.setAttribute('normal', new THREE.BufferAttribute(nor, 3)); G.setAttribute('color', new THREE.BufferAttribute(col, 3));
    G.setIndex(idx); G.computeBoundingSphere();
    const m = new THREE.Mesh(G, figMat()); m.castShadow = cast; m.userData.merged = true; p.add(m);
  }
  return g;
}
/** Takes a figure out of the scene and frees the shapes mergeFigure made for it. */
function dropFigure(m) {
  if (!m) return;
  if (m.parent) m.parent.remove(m);
  m.traverse(o => { if (o.userData.merged) o.geometry.dispose(); });
}
function selRing(g, r) {
  const m = new THREE.Mesh(new THREE.RingGeometry(r * 0.78, r, 24), new THREE.MeshBasicMaterial({ color: 0x4fe3e0, side: THREE.DoubleSide, fog: false, transparent: true, opacity: 0.95 }));
  m.rotation.x = -Math.PI / 2; m.position.y = 0.08; m.visible = false; g.add(m); g.userData.ring = m;
}
/** The command tank. Barrel length, antenna height and armour skirts follow the fitted parts. */
function makeTankModel(look) {
  const g = new THREE.Group(), hull = new THREE.Group(); g.add(hull);
  for (const s of [-1, 1]) {
    bx(hull, 0.9, 1.0, 5.4, PC.track, s * 1.45, 0.5, 0);
    for (let i = -2; i <= 2; i++) bx(hull, 0.96, 0.5, 0.5, PC.wheel, s * 1.45, 0.38, i * 1.05);
    bx(hull, 0.96, 0.2, 5.0, 0x3a3430, s * 1.45, 1.02, 0);
  }
  bx(hull, 2.2, 0.8, 5.0, PC.olive, 0, 0.75, 0);
  bx(hull, 3.1, 0.35, 4.6, PC.olive2, 0, 1.3, -0.1);
  bx(hull, 2.8, 0.45, 0.7, PC.olive, 0, 1.0, 2.55, -0.5);
  bx(hull, 3.14, 0.1, 0.55, PC.stripe, 0, 1.5, 1.4);
  bx(hull, 0.7, 0.06, 0.9, PC.rust, 0.8, 1.49, -1.3); bx(hull, 0.5, 0.06, 0.6, PC.rust, -1.0, 1.49, 0.6);
  bx(hull, 0.3, 0.3, 0.7, PC.metal, -1.0, 1.6, -2.3); bx(hull, 0.3, 0.3, 0.7, PC.metal, 1.0, 1.6, -2.3);
  bx(hull, 0.5, 0.6, 0.28, 0x6b7a3a, -0.6, 1.55, -2.5); bx(hull, 0.5, 0.6, 0.28, 0x6b7a3a, 0.0, 1.55, -2.5);
  if (look.armor >= 1) for (const s of [-1, 1]) bx(hull, 0.16, 0.75, 4.6, PC.drab, s * 2.0, 0.95, 0);
  if (look.armor >= 2) for (const s of [-1, 1]) for (let i = -2; i <= 2; i++) bx(hull, 0.22, 0.4, 0.75, PC.olive2, s * 2.1, 1.15, i * 0.9);
  const tur = new THREE.Group(); tur.position.set(0, 1.47, -0.25); g.add(tur);
  bx(tur, 2.2, 0.8, 2.5, PC.olive, 0, 0.4, 0);
  bx(tur, 1.8, 0.28, 2.0, PC.olive2, 0, 0.92, -0.1);
  bx(tur, 2.24, 0.12, 0.5, PC.stripe, 0, 0.6, 0.5);
  bx(tur, 0.95, 0.65, 0.45, PC.olive2, 0, 0.42, 1.35);
  const L = look.barrel;
  const gun = new THREE.Group(); gun.position.set(0, 0.45, 1.4); tur.add(gun);
  bx(gun, 0.3, 0.3, L, PC.metal, 0, 0, L / 2);
  bx(gun, 0.46, 0.46, 0.42, PC.black, 0, 0, L);
  bx(tur, 0.75, 0.2, 0.75, PC.black, 0.45, 1.1, -0.5);
  bx(tur, 0.46, 0.46, 0.4, 0x6b6a45, 0.45, 1.38, -0.5);
  bx(tur, 0.3, 0.3, 0.3, PC.skin, 0.45, 1.75, -0.5);
  bx(tur, 0.36, 0.12, 0.36, PC.helmet, 0.45, 1.95, -0.5);
  const A = look.antenna;
  bx(tur, 0.08, A, 0.08, PC.black, -0.75, 0.9 + A / 2, -0.95);
  bx(tur, 0.2, 0.2, 0.2, PC.cyan, -0.75, 0.9 + A, -0.95);
  if (look.radio >= 2) bx(tur, 0.6, 0.08, 0.08, PC.black, -0.75, 0.9 + A * 0.8, -0.95);
  g.userData = { turret: tur, gun, hull, gunZ: 1.4 };
  selRing(g, 3.6);
  return g;
}
function legs(g, pants) { const a = bx(g, 0.22, 0.6, 0.26, pants, -0.13, 0.3, 0), b = bx(g, 0.22, 0.6, 0.26, pants, 0.13, 0.3, 0); return [a, b]; }
function makeSoldier(kind) {
  const g = new THREE.Group(), s = new THREE.Group(); g.add(s); s.scale.setScalar(tune.model_man_scale); // iteration 145: a 1.8 m man, the vehicles' metres
  const raider = kind.startsWith('r_');
  const pants = raider ? PC.leather : PC.khaki, shirt = raider ? PC.rshirt : PC.olive;
  const lg = legs(s, pants);
  const wide = kind === 'mg' || kind === 'r_mg';
  bx(s, wide ? 0.66 : 0.55, 0.6, 0.34, shirt, 0, 0.9, 0);
  // the arms hang from a shoulder pivot (iteration 59: they swing as he walks and reach up on a rock face)
  const arms = [-1, 1].map(sd => { const a = new THREE.Group(); a.position.set(sd * (wide ? 0.42 : 0.36), 1.18, 0.06); s.add(a); bx(a, 0.16, 0.5, 0.18, shirt, 0, -0.23, 0); return a; });
  bx(s, 0.3, 0.3, 0.3, PC.skin, 0, 1.37, 0);
  if (kind === 'rifle') { bx(s, 0.4, 0.16, 0.4, PC.helmet, 0, 1.56, 0); bx(s, 0.08, 0.1, 0.95, 0x3a2e24, 0.22, 0.98, 0.42); bx(s, 0.3, 0.3, 0.2, 0x4f5a34, 0, 0.95, -0.24); }
  if (kind === 'sniper') {
    bx(s, 0.74, 0.55, 0.48, PC.ghillie, 0, 1.0, -0.04); bx(s, 0.46, 0.38, 0.46, PC.ghillie2, 0, 1.44, -0.02);
    for (let i = 0; i < 5; i++) bx(s, 0.16, 0.22, 0.16, i % 2 ? PC.ghillie : PC.ghillie2, -0.3 + i * 0.15, 0.62, -0.18 + (i % 3) * 0.12);
    bx(s, 0.07, 0.09, 1.5, 0x2e2a20, 0.24, 1.08, 0.55); bx(s, 0.11, 0.12, 0.32, PC.black, 0.24, 1.18, 0.4);
  }
  if (kind === 'mg') {
    bx(s, 0.42, 0.16, 0.42, PC.helmet, 0, 1.56, 0);
    bx(s, 0.1, 0.62, 0.1, PC.brass, 0, 0.95, 0.19, 0, 0, 0.7);
    bx(s, 0.16, 0.18, 1.05, PC.metal, 0.25, 0.98, 0.5); bx(s, 0.3, 0.22, 0.3, PC.metal, 0.25, 0.85, 0.2);
    bx(s, 0.45, 0.42, 0.26, 0x4a4a30, 0, 0.95, -0.3);
  }
  if (kind === 'medic') {
    bx(s, 0.42, 0.16, 0.42, PC.white, 0, 1.56, 0); bx(s, 0.3, 0.04, 0.08, PC.red, 0, 1.65, 0); bx(s, 0.08, 0.04, 0.3, PC.red, 0, 1.65, 0);
    bx(s, 0.48, 0.52, 0.28, PC.white, 0, 0.98, -0.3); bx(s, 0.3, 0.08, 0.04, PC.red, 0, 1.02, -0.45); bx(s, 0.08, 0.3, 0.04, PC.red, 0, 1.02, -0.45);
    bx(s, 0.18, 0.06, 0.2, PC.red, -0.36, 1.08, 0.06);
  }
  if (kind === 'eng') {
    bx(s, 0.42, 0.16, 0.42, PC.yel, 0, 1.56, 0);
    bx(s, 0.46, 0.46, 0.26, 0x6a5a30, 0, 0.98, -0.3); bx(s, 0.08, 0.08, 0.9, PC.metal, -0.18, 1.1, -0.4, 0.9);
    bx(s, 0.3, 0.12, 0.3, PC.metal, -0.18, 0.62, -0.75); bx(s, 0.08, 0.1, 0.8, 0x3a2e24, 0.22, 0.98, 0.38);
  }
  if (kind === 'radio') {
    bx(s, 0.4, 0.16, 0.4, PC.helmet, 0, 1.56, 0);
    bx(s, 0.5, 0.6, 0.3, 0x4f5a34, 0, 1.0, -0.32); bx(s, 0.04, 1.3, 0.04, PC.black, -0.16, 1.9, -0.36); bx(s, 0.12, 0.06, 0.12, PC.red, -0.16, 2.55, -0.36);
    bx(s, 0.08, 0.1, 0.8, 0x3a2e24, 0.22, 0.98, 0.38);
  }
  if (kind === 'scout') {
    bx(s, 0.38, 0.12, 0.38, 0x8a7a48, 0, 1.55, 0); bx(s, 0.44, 0.04, 0.5, 0x8a7a48, 0, 1.5, 0.04);
    bx(s, 0.22, 0.1, 0.1, PC.black, 0, 1.38, 0.18); bx(s, 0.08, 0.1, 0.7, 0x3a2e24, 0.22, 0.98, 0.36);
    bx(s, 0.5, 0.2, 0.2, 0x8a7a48, 0, 0.75, -0.2);
  }
  if (kind === 'recruit') { bx(s, 0.38, 0.1, 0.38, PC.khaki, 0, 1.55, 0); bx(s, 0.08, 0.1, 0.75, 0x3a2e24, 0.22, 0.98, 0.34); } // a field cap, a short carbine
  if (kind === 'at') { // helmet, the rocket tube on the right shoulder, two rockets on the back
    bx(s, 0.4, 0.16, 0.4, PC.helmet, 0, 1.56, 0);
    bx(s, 0.18, 0.18, 1.5, 0x4f5a34, 0.3, 1.34, 0.1); bx(s, 0.24, 0.24, 0.2, PC.black, 0.3, 1.34, 0.86);
    for (const dx of [-0.12, 0.12]) bx(s, 0.12, 0.5, 0.12, 0x6a5a30, dx, 1.0, -0.3);
  }
  if (raider) {
    bx(s, 0.34, 0.14, 0.33, PC.red, 0, 1.3, 0.02);
    if (kind === 'r_rifle') {
      bx(s, 0.08, 0.22, 0.34, PC.yel, 0, 1.62, 0); bx(s, 0.08, 0.14, 0.2, PC.yel, 0, 1.78, -0.04);
      bx(s, 0.28, 0.16, 0.32, PC.leather, 0.36, 1.24, 0); bx(s, 0.06, 0.24, 0.06, 0xcfc8bd, 0.42, 1.4, 0);
      bx(s, 0.08, 0.1, 0.85, 0x3a2e24, 0.22, 0.98, 0.4);
    }
    if (kind === 'r_mg') {
      bx(s, 0.36, 0.36, 0.36, PC.grey, 0, 1.39, 0); bx(s, 0.3, 0.06, 0.04, PC.black, 0, 1.42, 0.19);
      bx(s, 0.62, 0.42, 0.1, PC.yel, 0, 0.95, 0.19); bx(s, 0.06, 0.42, 0.11, PC.black, -0.12, 0.95, 0.2); bx(s, 0.06, 0.42, 0.11, PC.black, 0.12, 0.95, 0.2);
      bx(s, 0.18, 0.2, 1.1, PC.metal, 0.28, 0.98, 0.5); bx(s, 0.12, 0.3, 0.12, PC.brass, 0.28, 0.8, 0.35);
    }
    if (kind === 'r_rpg') {
      bx(s, 0.36, 0.2, 0.38, PC.leather, 0, 1.52, -0.02);
      bx(s, 0.1, 0.08, 0.06, PC.yel, -0.07, 1.4, 0.16); bx(s, 0.1, 0.08, 0.06, PC.yel, 0.07, 1.4, 0.16);
      bx(s, 0.2, 0.2, 1.5, 0x5a5a3a, 0.3, 1.36, 0.1); bx(s, 0.27, 0.27, 0.34, PC.red, 0.3, 1.36, 0.95); bx(s, 0.14, 0.14, 0.2, PC.yel, 0.3, 1.36, 1.18);
    }
  }
  // what is held in the hands in front (a rifle, a machine gun, a launcher): slung on the back on a rock face
  const sling = new THREE.Group(); sling.position.set(0, 0.98, 0); s.add(sling);
  for (const o of [...s.children]) if (o.isMesh && o.position.x > 0.15 && o.position.z > 0.1 && o.position.y > 0.75 && o.position.y < 1.5) { o.position.y -= 0.98; sling.add(o); }
  g.userData = { body: s, legs: lg, arms, sling };
  selRing(g, 0.95);
  return g;
}
/**
 * A soldier's limbs (iteration 59). Walking: the legs swing, the arms a little against them. On a rock face
 * (climbStep): facing the rock, leaning into it, the hands reaching up over the head one after the other while
 * the legs push in turn, the pace tied to the height gained so a pinned climber hangs still and one going down
 * plays it backwards.
 */
function poseLimbs(e, u) {
  const A = u.arms, climbing = e.climbH != null;
  if (climbing) {
    const ph = e.vy * tune.climb_anim, s = Math.sin(ph), pull = Math.max(0, Math.sin(ph * 2)) * 0.06;
    if (A) { A[0].rotation.x = -2.85 - 0.3 * s; A[1].rotation.x = -2.85 + 0.3 * s; A[0].rotation.z = -0.15; A[1].rotation.z = 0.15; }
    u.legs[0].rotation.x = -0.1 - 0.5 * Math.max(0, s); u.legs[1].rotation.x = -0.1 - 0.5 * Math.max(0, -s);
    u.body.rotation.x = 0.1; u.body.position.y = pull;
    if (u.sling) { u.sling.rotation.x = -1.35; u.sling.position.z = -0.34; } // the gun on his back, muzzle up
    return;
  }
  if (u.sling) { u.sling.rotation.x = 0; u.sling.position.z = 0; }
  const sw = e.moving ? Math.sin(state.t * 11 + e.id) * 0.6 : 0;
  u.legs[0].rotation.x = sw; u.legs[1].rotation.x = -sw;
  if (A) { A[0].rotation.x = -sw * 0.5; A[1].rotation.x = sw * 0.5; A[0].rotation.z = A[1].rotation.z = 0; }
  u.body.rotation.x = 0; u.body.position.y = 0;
}
/** The jeep: open, low, a windscreen, a machine gun on a post at the back with its gunner. */
function makeJeepModel() {
  const g = new THREE.Group(), b = new THREE.Group(); g.add(b);
  bx(b, 1.7, 0.55, 3.2, PC.olive, 0, 0.8, 0); bx(b, 1.6, 0.3, 1.1, PC.olive2, 0, 1.0, 1.0, -0.15);
  for (const sx of [-1, 1]) for (const sz of [-1.05, 1.05]) bx(b, 0.35, 0.75, 0.75, PC.track, sx * 0.92, 0.38, sz);
  bx(b, 1.5, 0.5, 0.06, PC.glass, 0, 1.35, 0.45); bx(b, 1.6, 0.06, 0.08, PC.black, 0, 1.6, 0.45);
  bx(b, 0.5, 0.35, 0.5, PC.olive2, -0.4, 1.25, -0.2); bx(b, 0.5, 0.35, 0.5, PC.olive2, 0.4, 1.25, -0.2); // the seats
  bx(b, 1.72, 0.1, 0.3, PC.stripe, 0, 1.1, -1.2);
  const tur = new THREE.Group(); tur.position.set(0, 1.1, -0.9); g.add(tur);
  bx(tur, 0.12, 0.8, 0.12, PC.metal, 0, 0.4, 0);
  const gun = new THREE.Group(); gun.position.set(0, 0.85, 0.1); tur.add(gun);
  bx(gun, 0.14, 0.16, 1.1, PC.metal, 0, 0, 0.45); bx(gun, 0.4, 0.3, 0.05, PC.grey, 0, 0.08, 0.05);
  bx(tur, 0.42, 0.5, 0.3, PC.olive2, 0, 0.75, -0.42); bx(tur, 0.26, 0.26, 0.26, PC.skin, 0, 1.15, -0.42); bx(tur, 0.3, 0.12, 0.3, PC.olive, 0, 1.3, -0.42);
  bx(b, 0.05, 1.2, 0.05, PC.black, 0.7, 1.6, -1.4); bx(b, 0.1, 0.1, 0.1, PC.cyan, 0.7, 2.2, -1.4); // the radio aerial
  g.userData = { turret: tur, gun, hull: b, gunZ: 0.1 };
  selRing(g, 2.2);
  return g;
}
function makeTechnicalModel() {
  const g = new THREE.Group(), b = new THREE.Group(); g.add(b);
  bx(b, 2.0, 0.5, 4.0, PC.rustD, 0, 0.75, 0);
  bx(b, 1.9, 0.9, 1.4, PC.rust, 0, 1.45, 0.9); bx(b, 1.7, 0.4, 0.05, PC.glass, 0, 1.62, 1.62);
  bx(b, 1.9, 0.12, 1.0, PC.yel, 0, 1.06, 1.6); bx(b, 0.12, 0.45, 2.0, PC.rust, -0.94, 1.2, -0.9); bx(b, 0.12, 0.45, 2.0, PC.rust, 0.94, 1.2, -0.9);
  for (const sx of [-1, 1]) for (const sz of [-1.3, 1.3]) bx(b, 0.4, 0.8, 0.8, PC.track, sx * 1.05, 0.4, sz);
  bx(b, 2.1, 0.3, 0.2, PC.grey, 0, 0.7, 2.05); for (const s of [-0.7, 0, 0.7]) bx(b, 0.08, 0.08, 0.4, 0xcfc8bd, s, 0.7, 2.3);
  const tur = new THREE.Group(); tur.position.set(0, 1.0, -0.9); g.add(tur);
  bx(tur, 0.14, 0.9, 0.14, PC.metal, 0, 0.45, 0);
  const gun = new THREE.Group(); gun.position.set(0, 0.95, 0.1); tur.add(gun);
  bx(gun, 0.18, 0.2, 1.2, PC.metal, 0, 0, 0.5); bx(gun, 0.5, 0.4, 0.06, PC.grey, 0, 0.1, 0.05);
  bx(tur, 0.45, 0.5, 0.3, PC.rshirt, 0, 0.9, -0.45); bx(tur, 0.26, 0.26, 0.26, PC.skin, 0, 1.3, -0.45); bx(tur, 0.28, 0.1, 0.28, PC.red, 0, 1.25, -0.43);
  g.userData = { turret: tur, gun, hull: b, gunZ: 0.1 };
  selRing(g, 2.6);
  return g;
}
function makeBossModel() {
  const g = new THREE.Group(), hull = new THREE.Group(); g.add(hull);
  for (const s of [-1, 1]) {
    bx(hull, 1.1, 1.2, 6.6, PC.track, s * 1.95, 0.6, 0);
    for (let i = -3; i <= 3; i++) bx(hull, 1.16, 0.6, 0.6, PC.wheel, s * 1.95, 0.45, i * 0.95);
  }
  bx(hull, 2.8, 1.0, 6.2, 0x7d2a1f, 0, 0.95, 0);
  bx(hull, 4.2, 0.45, 5.6, PC.rustD, 0, 1.6, -0.2);
  bx(hull, 4.6, 1.1, 0.35, PC.grey, 0, 0.8, 3.45);
  for (let i = 0; i < 6; i++) bx(hull, 0.72, 0.36, 0.37, i % 2 ? PC.yel : PC.black, -1.85 + i * 0.74, 1.1, 3.47);
  for (const s of [-1.6, -0.5, 0.5, 1.6]) bx(hull, 0.14, 0.14, 0.6, 0xcfc8bd, s, 0.7, 3.8);
  for (const s of [-1, 1]) { bx(hull, 0.3, 1.5, 0.3, PC.metal, s * 1.4, 2.4, -2.6); bx(hull, 0.4, 0.2, 0.4, PC.black, s * 1.4, 3.2, -2.6); }
  const tur = new THREE.Group(); tur.position.set(0, 1.85, -0.5); g.add(tur);
  bx(tur, 2.9, 1.1, 3.1, 0x7d2a1f, 0, 0.55, 0);
  bx(tur, 2.4, 0.3, 2.5, PC.rust, 0, 1.25, -0.1);
  bx(tur, 0.5, 0.4, 0.06, PC.white, -0.6, 0.65, 1.56); bx(tur, 0.5, 0.4, 0.06, PC.white, 0.6, 0.65, 1.56); bx(tur, 1.6, 0.2, 0.06, PC.white, 0, 0.3, 1.56);
  bx(tur, 0.2, 0.25, 0.07, PC.black, -0.6, 0.65, 1.58); bx(tur, 0.2, 0.25, 0.07, PC.black, 0.6, 0.65, 1.58);
  const gun = new THREE.Group(); gun.position.set(0, 0.55, 1.6); tur.add(gun);
  bx(gun, 0.42, 0.42, 4.2, PC.metal, 0, 0, 2.1); bx(gun, 0.62, 0.62, 0.5, PC.black, 0, 0, 4.2);
  bx(tur, 0.08, 2.6, 0.08, PC.black, 1.1, 2.4, -1.2); bx(tur, 0.7, 0.45, 0.04, PC.red, 1.45, 3.4, -1.2); bx(tur, 0.3, 0.2, 0.05, PC.yel, 1.45, 3.4, -1.2);
  g.userData = { turret: tur, gun, hull, gunZ: 1.6 };
  selRing(g, 4.2);
  return g;
}
/** The support tank: a smaller tank in the player's paint, short gun, no commander. */
/** The half-track (iteration 64): wheels in front, tracks behind, an open armoured bed with six seats and a heavy machine gun on a ring. */
function makeHalfTrackModel() {
  const g = new THREE.Group(), b = new THREE.Group(); g.add(b);
  for (const s of [-1, 1]) { bx(b, 0.38, 0.8, 0.8, PC.track, s * 1.0, 0.4, 1.5); bx(b, 0.5, 0.7, 2.6, PC.track, s * 0.95, 0.35, -0.9); }
  bx(b, 1.9, 0.7, 4.4, PC.olive, 0, 0.9, -0.1); bx(b, 1.7, 0.45, 1.2, PC.olive2, 0, 1.2, 1.55, -0.12);
  for (const s of [-1, 1]) bx(b, 0.1, 0.55, 3.0, PC.olive2, s * 0.95, 1.5, -0.9);
  bx(b, 1.9, 0.55, 0.1, PC.olive2, 0, 1.5, -2.35); // the bed's walls
  bx(b, 1.6, 0.5, 0.08, PC.glass, 0, 1.6, 0.85); bx(b, 1.92, 0.08, 0.3, PC.stripe, 0, 1.25, 0.4);
  const tur = new THREE.Group(); tur.position.set(0, 1.5, 0.55); g.add(tur);
  bx(tur, 0.7, 0.1, 0.7, PC.metal, 0, 0.2, 0); bx(tur, 0.12, 0.6, 0.12, PC.metal, 0, 0.45, 0);
  const gun = new THREE.Group(); gun.position.set(0, 0.75, 0.1); tur.add(gun);
  bx(gun, 0.18, 0.2, 1.4, PC.black, 0, 0, 0.6); bx(gun, 0.5, 0.36, 0.06, PC.grey, 0, 0.1, 0.05);
  bx(b, 0.05, 1.3, 0.05, PC.black, -0.8, 2.0, -2.2); bx(b, 0.1, 0.1, 0.1, PC.cyan, -0.8, 2.65, -2.2);
  g.userData = { turret: tur, gun, hull: b, gunZ: 0.1 };
  selRing(g, 2.8);
  return g;
}
/** The tank destroyer (iteration 64): a low sloped hull, a long gun in a casemate that turns little. */
function makeTDModel(L = 3.6) {
  const g = new THREE.Group(), hull = new THREE.Group(); g.add(hull);
  for (const s of [-1, 1]) { bx(hull, 0.8, 0.8, 4.6, PC.track, s * 1.25, 0.4, 0); for (let i = -2; i <= 2; i++) bx(hull, 0.84, 0.4, 0.4, PC.wheel, s * 1.25, 0.32, i * 0.95); }
  bx(hull, 2.0, 0.7, 4.4, PC.drab, 0, 0.7, 0); bx(hull, 2.6, 0.25, 4.0, PC.olive, 0, 1.12, -0.2);
  bx(hull, 2.2, 0.8, 2.0, PC.olive, 0, 1.6, 0.3, -0.25); bx(hull, 2.22, 0.08, 0.4, PC.stripe, 0, 1.95, -0.4);
  const tur = new THREE.Group(); tur.position.set(0, 1.55, 1.25); g.add(tur);
  const gun = new THREE.Group(); tur.add(gun);
  bx(tur, 0.7, 0.6, 0.5, PC.drab, 0, 0, 0); bx(gun, 0.26, 0.26, L, PC.metal, 0, 0, L / 2); bx(gun, 0.4, 0.4, 0.4, PC.black, 0, 0, L);
  g.userData = { turret: tur, gun, hull, gunZ: 0 };
  selRing(g, 3.1);
  return g;
}
function makeLightTankModel(L = 2.0) {
  const g = new THREE.Group(), hull = new THREE.Group(); g.add(hull);
  for (const s of [-1, 1]) {
    bx(hull, 0.75, 0.85, 4.2, PC.track, s * 1.2, 0.43, 0);
    for (let i = -1.5; i <= 1.5; i++) bx(hull, 0.8, 0.42, 0.42, PC.wheel, s * 1.2, 0.33, i * 1.0);
  }
  bx(hull, 1.8, 0.7, 3.9, PC.drab, 0, 0.65, 0);
  bx(hull, 2.5, 0.3, 3.6, PC.olive, 0, 1.12, -0.1);
  bx(hull, 2.3, 0.4, 0.55, PC.drab, 0, 0.85, 2.0, -0.5);
  bx(hull, 2.52, 0.08, 0.45, PC.stripe, 0, 1.3, 1.1);
  bx(hull, 0.4, 0.4, 0.5, PC.metal, -0.7, 1.4, -1.6);
  const tur = new THREE.Group(); tur.position.set(0, 1.27, -0.2); g.add(tur);
  bx(tur, 1.7, 0.65, 1.9, PC.olive, 0, 0.33, 0); bx(tur, 1.4, 0.2, 1.5, PC.drab, 0, 0.75, -0.1);
  bx(tur, 0.7, 0.5, 0.35, PC.drab, 0, 0.33, 1.05);
  const gun = new THREE.Group(); gun.position.set(0, 0.35, 1.1); tur.add(gun);
  bx(gun, 0.24, 0.24, L, PC.metal, 0, 0, L / 2); bx(gun, 0.34, 0.34, 0.3, PC.black, 0, 0, L);
  bx(tur, 0.06, 1.1, 0.06, PC.black, -0.55, 1.1, -0.6); bx(tur, 0.12, 0.12, 0.12, PC.cyan, -0.55, 1.66, -0.6);
  g.userData = { turret: tur, gun, hull, gunZ: 1.1 };
  selRing(g, 3.0);
  return g;
}
// The troop carrier and the command APC: js/models.js (the vehicle kit, built from its concept).
function makePickupModel() {
  const g = new THREE.Group(), s = new THREE.Group(); g.add(s);
  bx(s, 0.9, 0.6, 0.9, PC.rust, 0, 0.3, 0); bx(s, 0.92, 0.12, 0.2, PC.yel, 0, 0.62, 0);
  bx(s, 0.5, 0.5, 0.5, PC.grey, 0.25, 0.85, 0.1, 0.4, 0.3, 0); bx(s, 0.16, 0.6, 0.16, PC.metal, -0.3, 0.8, -0.2, 0, 0, 0.6);
  g.userData = { spin: s };
  return g;
}
/** A crate on the battlefield: rounds (olive, yellow band) or a hull module (blue). */
function makeCrateModel(body, band) {
  const g = new THREE.Group(), s = new THREE.Group(); g.add(s);
  bx(s, 1.0, 0.7, 0.7, body, 0, 0.35, 0); bx(s, 1.02, 0.14, 0.72, band, 0, 0.5, 0); bx(s, 0.2, 0.72, 0.74, band, 0, 0.36, 0);
  g.userData = { spin: s };
  return g;
}
function modelFor(e) {
  // a role with a model in the catalog (js/assets.js) is drawn from it; until the model is read, the code-built stand-in, swapped later
  const fromAsset = (use, make, fall) => { const id = assetFor(use); if (assetReady(id)) return make(id); const g = fall(); if (id) g.userData.fallback = true; return g; };
  if (e.kind === 'tank') return driveKind() ? modelFor({ kind: driveKind(), id: 1 }) : makeCommandModel(false); // iteration 143: the vehicle test drives any kind (drivetest.js)
  if (e.kind === 'apc') return fromAsset('unit:apc', id => makeAssetVehicle(id, 1.44), () => makeAPCModel(1.44, { command: false, seed: e.id || 1 }));
  // iteration 140: the allied and raider vehicles from their concepts (tools/asset-pipeline/unit_specs.py), the code-built figure until read
  if (e.kind === 'jeep') return fromAsset('unit:jeep', id => makeAssetVehicle(id), makeJeepModel);
  if (e.kind === 'ltank') return fromAsset('unit:ltank', id => makeAssetVehicle(id), () => makeLightTankModel());
  if (e.kind === 'td') return fromAsset('unit:td', id => makeAssetVehicle(id), () => makeTDModel());
  if (e.kind === 'htrack') return fromAsset('unit:htrack', id => makeAssetVehicle(id), makeHalfTrackModel);
  // iteration 165: the soldiers built in Blender (js/soldiers.js), skinned and animated; the code-built figure until read
  if (SOLDIER_ROLE[e.kind] && tune.soldier_models) return fromAsset(SOLDIER_ROLE[e.kind], id => makeAssetSoldier(id), () => makeSoldier(e.kind));
  const mk = registry('model')[e.kind], role = RAIDER_ROLE[e.kind];
  if (role) return fromAsset(role, id => makeAssetVehicle(id), () => mk ? mk() : makeSoldier(e.kind));
  if (mk) return mk(); // each registered kind's own figure (content/horde.js, enemies.js, missions.js)
  return makeSoldier(e.kind);
}

// ---- Per-frame drawing of the world -----------------------------------------------------------------
/** Zoom fraction: 0 at cam_dist_min, 1 at cam_dist_max. */
function camZoomT() { return Math.max(0, Math.min(1, (cam.dist - tune.cam_dist_min) / Math.max(1, tune.cam_dist_max - tune.cam_dist_min))); }
/** Camera pitch in radians: cam_pitch_near close in (over the tank's shoulders), cam_pitch far out (bird's eye), eased. */
function camPitch() { const t = camZoomT(); return (tune.cam_pitch_near + (tune.cam_pitch - tune.cam_pitch_near) * t * (2 - t)) * Math.PI / 180; } // iteration 109: an even progression
function updateCamera() {
  const p = camPitch(), ah = tune.cam_ahead * (1 - camZoomT()); // close in, the camera looks ahead of the tank
  let dy = cam.yawT - cam.yaw; while (dy > Math.PI) dy -= Math.PI * 2; while (dy < -Math.PI) dy += Math.PI * 2;
  cam.yaw += dy * 0.15;
  // iteration 122 (the director: "togli la telecamera a inseguimento; sballa i punti di vista normali (nord, sud, est,
  // ovest). lascia comunque il punto di vista più inclinato verso l'orizzonte"): the view turns only with Q and E, at
  // every zoom; close in it only tilts toward the horizon (camPitch). cam.vyaw is the bearing the view really has (the
  // minimap and the map panning read it).
  const want = cam.yaw;
  if (cam.vyaw == null) cam.vyaw = want;
  let dv = want - cam.vyaw; while (dv > Math.PI) dv -= Math.PI * 2; while (dv < -Math.PI) dv += Math.PI * 2;
  cam.vyaw += dv * 0.08;
  const yaw = cam.vyaw;
  const c = R3.camera;
  c.fov = tune.cam_fov; c.aspect = W / H; c.updateProjectionMatrix();
  const f = Math.floor((state.t || 0) * 60);
  const sx = (hash2(f, 1, 3) - 0.5) * cam.shake, sz = (hash2(f, 2, 3) - 0.5) * cam.shake;
  const lx = cam.x - Math.sin(yaw) * ah, lz = cam.z - Math.cos(yaw) * ah;
  c.position.set(lx + Math.sin(yaw) * Math.cos(p) * cam.dist + sx, cam.y + Math.sin(p) * cam.dist, lz + Math.cos(yaw) * Math.cos(p) * cam.dist + sz);
  c.lookAt(lx + sx, cam.y, lz + sz);
  c.updateMatrixWorld();
  R3.scene.fog.near = cam.dist * 1.3; R3.scene.fog.far = cam.dist * 3.4 + 60;
  const s = R3.sun;
  s.position.set(cam.x - 45, cam.y + 95, cam.z - 30); s.target.position.set(cam.x, cam.y, cam.z);
  fitSunShadow(c, s);
}
/** h: the two ground heights, under and over the tank's (hills, roofs); pad: metres around; step: the box moves in whole steps; far: the longest corner ray, in camera distances. */
const SUN_FIT = { h: [-6, 24], pad: 4, step: 2, far: 1.85, pts: null, v: null };
/**
 * The sun's shadow box fitted to what the camera sees, not a square around the tank (iteration 99): the four corners
 * of the screen are carried down to the ground at two heights and the box is the smallest one holding them as the sun
 * sees them. A smaller box draws fewer things in the shadow pass (three.js culls what is outside it) and spends the
 * map's pixels on the screen only. A corner ray that never meets the ground stops at SUN_FIT.far camera distances.
 */
function fitSunShadow(c, s) {
  const F = SUN_FIT, sc = s.shadow.camera;
  if (!F.pts) { F.pts = []; for (let i = 0; i < 8; i++) F.pts.push(new THREE.Vector3()); F.v = new THREE.Vector3(); }
  const far = cam.dist * F.far;
  let k = 0;
  for (const hy of F.h) for (const [sx, sy] of [[-1, -1], [1, -1], [1, 1], [-1, 1]]) {
    const d = F.v.set(sx, sy, 0.5).unproject(c).sub(c.position).normalize();
    let t = d.y < -1e-3 ? (cam.y + hy - c.position.y) / d.y : far;
    if (t < 0 || t > far) t = far;
    F.pts[k++].copy(c.position).addScaledVector(d, t);
  }
  sc.position.copy(s.position); sc.lookAt(s.target.position); sc.updateMatrixWorld(); // placed as three.js places it for the shadow pass
  let x0 = 1e9, x1 = -1e9, y0 = 1e9, y1 = -1e9;
  for (const p of F.pts) { const q = F.v.copy(p).applyMatrix4(sc.matrixWorldInverse); x0 = Math.min(x0, q.x); x1 = Math.max(x1, q.x); y0 = Math.min(y0, q.y); y1 = Math.max(y1, q.y); }
  const q = v => Math.round(v / F.step) * F.step; // whole steps: the box does not breathe by a hair every frame
  Object.assign(sc, { left: q(x0 - F.pad), right: q(x1 + F.pad), bottom: q(y0 - F.pad), top: q(y1 + F.pad) }); sc.updateProjectionMatrix();
}
/** World point to logical screen coordinates. */
const _v3 = { v: null };
function toScreen(x, y, z) {
  const v = (_v3.v || (_v3.v = new THREE.Vector3())).set(x, y, z).project(R3.camera);
  return { x: (v.x + 1) / 2 * W, y: (1 - v.y) / 2 * H, on: v.z < 1 && v.z > -1 };
}
/** The ray under a logical screen point: {o, d}. */
function screenRay(mx, my) {
  const c = R3.camera, v = new THREE.Vector3(mx / W * 2 - 1, 1 - my / H * 2, 0.5).unproject(c);
  const d = v.sub(c.position).normalize();
  return { o: c.position.clone(), d };
}
/** The world point under the mouse: the first voxel face, or the water. */
function pickWorld(mx, my) {
  if (!R3.ready) return null;
  const { o, d } = screenRay(mx, my);
  const hit = rayVoxel(o.x, o.y, o.z, d.x, d.y, d.z, 1200);
  const tw = d.y < 0 ? (world.WL - 0.2 - o.y) / d.y : 1e9;
  if (hit && hit.t < tw) {
    const p = { x: o.x + d.x * hit.t, y: o.y + d.y * hit.t, z: o.z + d.z * hit.t }, wl = waterLevelAt(p.x, p.z);
    if (wl > p.y && d.y < 0) { const t2 = (wl - o.y) / d.y; return { x: o.x + d.x * t2, y: wl, z: o.z + d.z * t2 }; } // the water's surface over the bed
    return p;
  }
  if (tw < 1e9) return { x: o.x + d.x * tw, y: world.WL - 0.2, z: o.z + d.z * tw };
  return null;
}
function ringPoints(line, cx, cz, r, lift, dashed) {
  const a = line.geometry.attributes.position, n = a.count;
  for (let i = 0; i < n; i++) {
    const t = i / n * Math.PI * 2, x = cx + Math.cos(t) * r, z = cz + Math.sin(t) * r;
    const h = hAt(x, z);
    a.setXYZ(i, x, (h < 99 ? Math.max(h, waterLevelAt(x, z)) : world.WL) + lift, z);
  }
  a.needsUpdate = true;
  if (dashed) line.computeLineDistances();
}
/**
 * Adds a see-through twin to every part of a figure: drawn only where something stands in front of it
 * (a hill, a tree, a wall), green for the player's units and red for raiders, so hidden units still show.
 */
function addXray(model, hex) {
  if (!R3.xray) R3.xray = {};
  let m = R3.xray[hex];
  // drawn after the ground and before the figures (renderOrder 1 < 2): where the figure itself shows,
  // it covers its twin; only the parts behind a hill, tree or wall stay coloured
  if (!m) m = R3.xray[hex] = new THREE.MeshBasicMaterial({ color: hex, depthWrite: false, depthFunc: THREE.GreaterDepth, fog: false, polygonOffset: true, polygonOffsetFactor: -6, polygonOffsetUnits: -60 }); // a little slack: a hull dipping into a slope is not hidden
  const parts = []; model.traverse(o => { if (o.isMesh && o !== model.userData.ring) { if (o.userData.noXray) o.renderOrder = 2; else parts.push(o); } }); // no twin, but drawn after the twins all the same
  for (const o of parts) {
    let x;
    if (o.isSkinnedMesh) { x = new THREE.SkinnedMesh(o.geometry, m); x.bind(o.skeleton, o.bindMatrix); x.frustumCulled = false; } // a soldier from js/soldiers.js: the twin bends with him
    else x = new THREE.Mesh(o.geometry, m);
    x.userData.xray = true; x.renderOrder = 1; o.renderOrder = 2; o.add(x);
  }
}
/**
 * The command vehicle as fitted now: the hull's model from the catalog ('hull:apc', 'hull:light', 'hull:mbt'), else
 * its code-built stand-in, dressed with the fitted modules (modules.js). all: every look on, the ones hidden in play too.
 */
function makeCommandModel(all) {
  const L = tankLook(), code = { apc: () => makeAPCModel(L.barrel, { command: true, seed: 1 }), light: () => makeLightTankModel(L.barrel) }[L.hull] || (() => makeTankModel(L));
  const id = assetFor('hull:' + L.hull), g = assetReady(id) ? makeAssetVehicle(id, null, { gunK: tankStats().barrel / GUN_REF, weapon: state.weapon }) : code();
  if (id && !assetReady(id)) g.userData.fallback = true;
  dressTank(g, L.hull, all); return g;
}
/**
 * Iteration 187 (the director: "le figure umane sono molto piccole; vorrei provassi ad aumentare la dimensione a
 * 1,3/1,5 - inclusa la motocicletta intera"): the drawn size of a man on foot, a dog and a bike with its rider, over
 * their true metres: fig_scale close in, growing toward fig_scale * fig_scale_far as the camera pulls back (the
 * zoom-dependent size; 1 keeps it fixed). Only the drawing: the simulation, the radii and the cover keep true metres.
 */
function figScale(e) {
  if (e.veh ? e.kind !== 'bike' : e.kind === 'tank') return 1;
  return tune.fig_scale * (1 + (tune.fig_scale_far - 1) * camZoomT());
}
function syncModel(e) {
  if (e.model && e.model.userData.fallback && ASSETS.gen && e.alive) { dropFigure(e.model); e.model = null; } // its model has been read: the stand-in goes
  if (!e.model) {
    e.model = mergeFigure(modelFor(e)); addXray(e.model, e.team ? 0xff4030 : 0x58ff5a); R3.units.add(e.model);
    const ud = e.model.userData; if (ud.turret && ud.hull && ud.turret.parent !== ud.hull) ud.hull.attach(ud.turret); // the turret sits on the hull: it pitches and rolls with it
    if (ud.gun && ud.muzzleZ == null) { // the barrel's tip in the gun's frame, measured once (the asset models know it)
      e.model.updateMatrixWorld(true); const bb = new THREE.Box3().setFromObject(ud.gun), p = ud.gun.getWorldPosition(new THREE.Vector3()), sc = ud.gun.getWorldScale(new THREE.Vector3());
      ud.muzzleZ = bb.isEmpty() ? 0 : Math.max(0.3, (bb.max.z - p.z) / (sc.z || 1));
    }
    if (ud.gun && ud.turret && ud.hull && !ud.lift) ud.lift = gunLift(ud); // js/assets.js: where the gun must lift over the hull and its load
  }
  const m = e.model, u = m.userData;
  m.position.set(e.x, e.vy + (e.kind === 'tank' ? 0 : surfaceY(e.x, e.z) - hAt(e.x, e.z)), e.z);
  m.rotation.set(0, e.heading, 0);
  const fs = figScale(e); if (fs !== m.scale.x) m.scale.setScalar(fs); // iteration 187: men and bikes drawn larger, to read at the game's camera
  if (u.hull) { u.hull.rotation.x = e.pitch || 0; u.hull.rotation.z = e.roll || 0; }
  if (u.turret && !u.tossed) u.turret.rotation.y = (e.turretYaw ?? e.heading) - e.heading;
  if (u.gun) u.gun.position.z = u.gunZ - (e.recoil || 0) * 0.7;
  if (u.gun && e.gunElev != null && !u.tossed) { // the gun rises to the shot's angle less the hull's own tilt along the turret
    const r = (e.turretYaw ?? e.heading) - e.heading, A = u.rig && u.rig.adj; // A: the hull settled on its wheels (js/assets.js)
    const hullEl = (-(e.pitch || 0) + (A ? Math.atan(A.b) : 0)) * Math.cos(r) + ((e.roll || 0) + (A ? Math.atan(A.c) : 0)) * Math.sin(r);
    u.gun.rotation.x = -Math.max(gunLow(u, r), Math.min(tune.gun_elev_max * Math.PI / 180, e.gunElev - hullEl)); // never through the hull or its load
  }
  if (u.ring) { // the squad's colour; a picked soldier in white, the rest of his squad faint
    const on = !!e.selected && e.alive && ordersOn(); u.ring.visible = on; // only while orders are given: the selection stays for the next pause
    if (on) {
      const pk = state.picked && state.picked.size ? state.picked.has(e) : null;
      u.ring.material.color.set(pk ? '#ffffff' : e.squad && e.kind !== 'tank' ? sqColor(e.squad) : '#4fe3e0');
      u.ring.material.opacity = pk === false ? 0.3 : 0.95; u.ring.scale.setScalar(pk ? 1.3 : 1);
    }
  }
  if (!e.alive && !u.xrayOff) { u.xrayOff = true; m.traverse(o => { if (o.userData.xray) o.visible = false; }); }
  if (u.legs && e.alive) poseLimbs(e, u);
  if (u.skin) soldierAnimate(e, m, u); // js/soldiers.js: his clips from his state, the LOD by distance
  if (e.climbH != null) { m.position.x -= Math.sin(e.heading) * 0.35; m.position.z -= Math.cos(e.heading) * 0.35; } // on the rock face, not into it
  if (u.body) u.body.scale.y = tune.model_man_scale * (e.alive && e.rideOn ? 0.72 : e.alive && e.inCover && !e.moving ? 0.72 : e.alive && !e.team && !e.veh && !e.garrison && e.squad && gait(e) === 'stealth' ? 0.8 : 1); // iteration 121: stealthy, crouched
  if (!e.alive) {
    if (e.veh) { if (!u.burnt) { m.traverse(o => { if (o.isMesh && o !== u.ring && !o.userData.xray) o.material = mat(0x2b2522); }); u.burnt = true; } }
    else if (u.skin) m.position.y = e.vy - Math.max(0, state.t - e.deathT - 4) * 0.4; // he falls by his death clip, then sinks away
    else { const k = Math.min(1, (state.t - e.deathT) * 3); m.rotation.z = k * Math.PI / 2 * (e.id % 2 ? 1 : -1); m.position.y = e.vy + 0.2 - Math.max(0, state.t - e.deathT - 4) * 0.4; }
  }
  if (u.rig) rigUpdate(e, m, u); // js/assets.js: springs, wheels, tracks, aerials; the blast
}
/**
 * The fog of war on the map, as in a classic real-time strategy game (iteration 154; the director: "Voglio che la
 * mappa non ancora esplorata sia completamente nera, e quella esplorata ma non attualmente visibile sia "grigiata",
 * come un qualsiasi RTS tipo Warcraft 3"): a sheet laid over the tops of the voxels (ground, trees, roofs), one
 * vertex per 2x2 cell corner. Land nobody has reached (world.exp) is solid black, the sheet raised over its trees and
 * roofs; land seen before but watched by nobody now (world.vis) lies under a grey veil that dulls its colours. The
 * edges blend over a cell or two.
 */
const FOG_VS = `
  attribute float aE; attribute float aV;
  varying float vE; varying float vV;
  void main() { vE = aE; vV = aV; gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.0); }`;
const FOG_FS = `
  uniform float uUnknown, uDark; uniform vec3 uGrey;
  varying float vE; varying float vV;
  void main() {
    float unk = 1.0 - smoothstep(0.1, 0.9, vE);      // 1 where nobody has been
    float aK = (1.0 - vV) * uDark;                     // seen before, unseen now: the grey veil
    gl_FragColor = vec4(mix(uGrey, vec3(0.0), unk), mix(aK, uUnknown, unk));
  }`;
function updateFogMesh() {
  const G = world.visG, V = world.vis, N = world.N;
  if (!G || !V || !tune.fog) { if (R3.fog) R3.fog.visible = false; return; }
  const n = G + 1;
  if (!R3.fog || R3.fogG !== G) {
    if (R3.fog) R3.scene.remove(R3.fog);
    const g = new THREE.BufferGeometry(), idx = [];
    g.setAttribute('position', new THREE.BufferAttribute(new Float32Array(n * n * 3), 3));
    g.setAttribute('aE', new THREE.BufferAttribute(new Float32Array(n * n), 1));
    g.setAttribute('aV', new THREE.BufferAttribute(new Float32Array(n * n), 1));
    for (let z = 0; z < G; z++) for (let x = 0; x < G; x++) { const a = x + n * z, b = a + 1, c = a + n, d = c + 1; idx.push(a, c, b, b, c, d); }
    g.setIndex(idx);
    const mt = new THREE.ShaderMaterial({ vertexShader: FOG_VS, fragmentShader: FOG_FS, transparent: true, depthWrite: false, fog: false, side: THREE.DoubleSide, polygonOffset: true, polygonOffsetFactor: -2, polygonOffsetUnits: -4,
      uniforms: { uUnknown: { value: 1 }, uDark: { value: 0.6 }, uGrey: { value: new THREE.Color(0.09, 0.092, 0.097) } } });
    R3.fog = new THREE.Mesh(g, mt);
    R3.fog.renderOrder = 20; R3.fog.frustumCulled = false; R3.scene.add(R3.fog); R3.fogG = G; R3.fogN = -1;
  }
  R3.fog.visible = true;
  const U = R3.fog.material.uniforms; U.uUnknown.value = tune.fog_unknown; U.uDark.value = tune.fog_dark;
  if (R3.fogN === world.visN) return; R3.fogN = world.visN;
  const P = R3.fog.geometry.attributes.position, AE = R3.fog.geometry.attributes.aE, AV = R3.fog.geometry.attributes.aV, H = world.hmap;
  const vis = (x, z) => V[Math.max(0, Math.min(G - 1, x)) + G * Math.max(0, Math.min(G - 1, z))];
  const X = world.exp && world.exp.length === G * G ? world.exp : null, ex = (x, z) => X[Math.max(0, Math.min(G - 1, x)) + G * Math.max(0, Math.min(G - 1, z))];
  const top = (x, z) => { x = Math.max(0, Math.min(N - 1, x)); z = Math.max(0, Math.min(N - 1, z)); return Math.max(world.gsm[x + N * z], H[x + N * z]); };
  // the black's lid: over each corner the highest top within 8 m, smoothed twice, so it lies as a soft sheet over
  // trees and roofs instead of draping into tents (once per map: it stands only over land nobody has reached, where
  // nothing is blown away; 2-8 ms, so never every frame)
  if (!R3.fogLid || R3.fogLidGen !== world.gen || R3.fogLid.length !== n * n) {
    R3.fogLidGen = world.gen;
    let L = new Float32Array(n * n), T2 = new Float32Array(n * n);
    for (let z = 0; z <= G; z++) for (let x = 0; x <= G; x++) { let m = world.WL; for (let dz = -4; dz <= 4; dz += 2) for (let dx = -4; dx <= 4; dx += 2) m = Math.max(m, top(x * 2 + dx, z * 2 + dz)); L[x + n * z] = m; }
    for (let pass = 0; pass < 2; pass++) {
      for (let z = 0; z <= G; z++) for (let x = 0; x <= G; x++) { let s = 0, c = 0; for (let dz = -2; dz <= 2; dz++) for (let dx = -2; dx <= 2; dx++) { const xx = x + dx, zz = z + dz; if (xx < 0 || zz < 0 || xx > G || zz > G) continue; s += L[xx + n * zz]; c++; } T2[x + n * z] = Math.max(L[x + n * z] - 1.5, s / c); }
      const t = L; L = T2; T2 = t;
    }
    R3.fogLid = L;
  }
  const LID = R3.fogLid;
  for (let z = 0; z <= G; z++) for (let x = 0; x <= G; x++) {
    const i = x + n * z, wx = x * 2, wz = z * 2;
    const v = (vis(x - 1, z - 1) + vis(x, z - 1) + vis(x - 1, z) + vis(x, z)) / 4;
    const e = X ? (ex(x - 1, z - 1) + ex(x, z - 1) + ex(x - 1, z) + ex(x, z)) / 4 : 0;
    const h = Math.max(world.WL, top(wx - 1, wz - 1), top(wx, wz - 1), top(wx - 1, wz), top(wx, wz));
    // known land: the veil lies on it; anything short of fully known: the sheet stays up on its smooth lid, so the
    // black's soft edge never slices through a roof or a tree
    P.setXYZ(i, wx, e > 0.995 ? h + 0.15 : LID[i] + tune.fog_lid, wz);
    AE.setX(i, e); AV.setX(i, v); // the shader makes the black and the grey veil from these
  }
  P.needsUpdate = true; AE.needsUpdate = true; AV.needsUpdate = true;
}
/** The workshop's Moduli tab looks at the command vehicle up close, turning; the play camera comes back after. */
function previewCam() {
  const tk = state.tank; if (!tk) return;
  if (!state.camSave) state.camSave = { x: cam.x, y: cam.y, z: cam.z, dist: cam.dist, yaw: cam.yaw, yawT: cam.yawT };
  cam.x = tk.x; cam.z = tk.z; cam.y = tk.y + 1.2; cam.dist = 22; cam.yaw = cam.yawT = state.camSave.yaw + performance.now() / 1000 * 0.35;
}
function restoreCam() { if (state.camSave) { Object.assign(cam, state.camSave); state.camSave = null; } }
/** Draws the play world: chunks, figures, effects, rings, camera. */
function renderWorld() {
  if (!R3.ready || !state.ents) return;
  if (typeof scene !== 'undefined' && scene === 'shop' && shopTab().preview) previewCam(); else restoreCam();
  if (R3.worldGen !== world.gen || R3.look !== smoothLook()) rebuildWorldView();
  rebuildDirty(10); vehWeatherSync();
  rebuildStructsDirty(8);
  { const now = performance.now(), dt = Math.min(0.1, (now - (R3.lastFrame || now)) / 1000); R3.lastFrame = now; groundUpload(); drawWater(dt); } // js/ground.js, js/water.js
  if (TER.decorDirty && performance.now() - TER.decorAt > 400) rebuildDecor();
  R3.terTex.wn.offset.set((state.t || 0) * 0.011, (state.t || 0) * 0.006);
  updateCamera();
  for (const e of state.ents) {
    if (e.gone) { if (e.model) { dropFigure(e.model); e.model = null; } continue; }
    if (e.inside) { if (e.model) e.model.visible = false; continue; }
    if (e.kind === 'tank' && e.lookKey !== state.lookKey) { dropFigure(e.model); e.model = null; e.lookKey = state.lookKey; }
    syncModel(e);
    if (e.model && e.model.userData.radar) e.model.userData.radar.rotation.y += 0.04; // a radar dish turns
    if (e.model) e.model.visible = !hiddenFoe(e); // the fog of war: a raider nobody sees is not drawn
  }
  for (const p of state.npcs || []) {
    if (!explored(p.x, p.z)) { if (p.models) for (const m of p.models) m.visible = false; continue; } // in unexplored land nobody is drawn // neutral people by the road: plain figures turned to the tank
    if (!p.models || p.models[0].parent !== R3.units) { p.models = []; for (let i = 0; i < p.n; i++) { const m = mergeFigure(makeSoldier(p.kind)); R3.units.add(m); p.models.push(m); } }
    p.models.forEach((m, i) => { const x = p.x + (i - (p.n - 1) / 2) * 1.5, z = p.z + (i % 2) * 0.9; m.position.set(x, surfaceY(x, z), z); m.rotation.set(0, Math.atan2(state.tank.x - x, state.tank.z - z), 0); m.visible = !p.done; });
  }
  updateFogMesh();
  updatePropsView();
  poolsBegin();
  // debris
  const D = R3.debris;
  if (!R3.tmp) R3.tmp = { m: new THREE.Matrix4(), q: new THREE.Quaternion(), e: new THREE.Euler(), s: new THREE.Vector3(), p: new THREE.Vector3() };
  const T = R3.tmp;
  let n = 0;
  for (const d of state.debris) {
    if (n >= 2000) break;
    const k = Math.min(1, d.life / 1.2) * d.s;
    T.e.set(d.rx, d.ry, 0); T.q.setFromEuler(T.e); T.s.set(k, k, k); T.p.set(d.x, d.y, d.z);
    T.m.compose(T.p, T.q, T.s); D.setMatrixAt(n, T.m); D.setColorAt(n, R3.vlin[d.t] || R3.vlin[V.ROCK]); n++;
  }
  D.count = n; D.instanceMatrix.needsUpdate = true; if (D.instanceColor) D.instanceColor.needsUpdate = true;
  // flashes, flames, embers and smoke: soft particles (js/particles.js, iteration 78)
  drawParticles();
  for (const p of state.proj) drawRound(p);
  state.marks = state.marks.filter(o => !o.rt || performance.now() - o.rt < o.life * 1000); // iteration 129: an order's ring goes in the pause too
  for (const o of state.marks) { const m = poolGet('mark'); const k = Math.min(0.99, o.rt ? Math.max(o.t / o.life, (performance.now() - o.rt) / 1000 / o.life) : o.t / o.life); m.position.set(o.x, o.y + 0.15, o.z); m.scale.setScalar((o.r || 1) * (1.6 - k)); /* r: a landing ring's size (iteration 110) */ m.material.opacity = 1 - k; m.material.color.setHex(o.col); }
  for (const p of state.pickups) { if (p.taken) continue; const m = poolGet(p.loot ? 'loot' : p.ammo ? 'ammo' : 'pick'); m.position.set(p.x, hAt(p.x, p.z) + 0.6 + Math.sin(state.t * 3 + p.x) * 0.2, p.z); m.userData.spin.rotation.y = state.t * 1.5; }
  for (const t of state.tracers) { // the laser's thick glowing beams
    if (t.w == null) continue;
    const dx = t.bx - t.ax, dy = t.by - t.ay, dz = t.bz - t.az, L = Math.hypot(dx, dy, dz) || 1, k = 1 - t.t / t.life, fl = 0.85 + 0.15 * Math.sin(state.t * 70 + t.ax);
    T.p.set(dx / L, dy / L, dz / L); T.q.setFromUnitVectors(R3.up || (R3.up = new THREE.Vector3(0, 1, 0)), T.p);
    const rw = t.rw ?? 1; // a rod's own width and colours (the railgun's is blue, iteration 110)
    for (const [pool, r, op, c] of [['beamHalo', tune.laser_beam_w * 2.2 * fl * rw, 0.22, t.hc ?? 0xff3018], ['beamGlow', tune.laser_beam_w * fl * rw, 0.6, t.gc ?? 0xff1a08], ['beamCore', tune.laser_core_w * rw, 0.95, t.cc ?? 0xffd0b0]]) {
      const m = poolGet(pool); m.position.set((t.ax + t.bx) / 2, (t.ay + t.by) / 2, (t.az + t.bz) / 2); m.quaternion.copy(T.q); m.scale.set(r, L, r); m.material.color.setHex(c); m.material.opacity = op * k * (0.35 + 0.65 * t.w);
    }
  }
  for (const t of state.tracers) { // iteration 111: a coax tracer's glowing head, wider at a higher level (coaxFx, js/systems/tank.js)
    if (!t.g) continue;
    const h = Math.min(1, t.t / t.life * 2.2), k = 1 - t.t / t.life, dx = t.bx - t.ax, dy = t.by - t.ay, dz = t.bz - t.az, L = Math.hypot(dx, dy, dz) || 1;
    const s = poolGet('pStreak'), hx = t.ax + dx * h, hy = t.ay + dy * h, hz = t.az + dz * h;
    s.position.set(hx, hy, hz); s.lookAt(hx + dx, hy + dy, hz + dz); s.scale.set(t.g, t.g, Math.min(6, L * 0.18));
    s.material.color.setRGB(t.col[0], t.col[1], t.col[2]); s.material.opacity = 0.9 * k;
  }
  poolsEnd();
  // tracers
  let tn = 0; const tp = R3.tracerPos, tcl = R3.tracerCol;
  // iteration 192: a bullet's tracer is a glowing rod (R3.trGlow, R3.trCore): its head flies the path in the first 45 %
  // of its life, the streak behind it fx_tracer_len of the path long (at least fx_tracer_min_m), as wide as
  // fx_tracer_px pixels wherever the camera is, then it fades where it struck
  let rn = 0; const G = R3.trGlow, C = R3.trCore, cp = R3.camera.position, ppx = 2 * Math.tan(R3.camera.fov * Math.PI / 360) / Math.max(200, canvas.clientHeight || 800);
  const hdr = tune.fx_tracer_hdr, up = R3.up || (R3.up = new THREE.Vector3(0, 1, 0)), cc = R3.tcTmp || (R3.tcTmp = new THREE.Color());
  for (const t of state.tracers) {
    if (tn >= 600) break;
    const k = 1 - t.t / t.life, c = t.col, i = tn * 6, h = Math.min(1, t.t / t.life * 2.2);
    if (t.beam) { // a railgun or laser beam: drawn whole from end to end, fading (js/systems/heavyweapons.js)
      tp[i] = t.ax; tp[i + 1] = t.ay; tp[i + 2] = t.az; tp[i + 3] = t.bx; tp[i + 4] = t.by; tp[i + 5] = t.bz;
      for (let j = 0; j < 6; j += 3) { tcl[i + j] = c[0] * k; tcl[i + j + 1] = c[1] * k; tcl[i + j + 2] = c[2] * k; }
      tn++; continue;
    }
    if (rn >= 900) continue;
    const dx = t.bx - t.ax, dy = t.by - t.ay, dz = t.bz - t.az, L = Math.hypot(dx, dy, dz); if (L < 0.05) continue;
    const len = Math.min(h * L, Math.max(tune.fx_tracer_min_m, tune.fx_tracer_len * L)), fade = h < 1 ? 1 : Math.max(0, (1 - t.t / t.life) / (1 - 1 / 2.2));
    if (len < 0.02 || fade <= 0) continue;
    const ux = dx / L, uy = dy / L, uz = dz / L, hx = t.ax + dx * h, hy = t.ay + dy * h, hz = t.az + dz * h;
    const mx = hx - ux * len / 2, my = hy - uy * len / 2, mz = hz - uz * len / 2, w = Math.hypot(mx - cp.x, my - cp.y, mz - cp.z) * ppx * tune.fx_tracer_px / 2;
    T.p.set(ux, uy, uz); T.q.setFromUnitVectors(up, T.p); T.p.set(mx, my, mz);
    T.s.set(w, len, w); T.m.compose(T.p, T.q, T.s); G.setMatrixAt(rn, T.m);
    G.setColorAt(rn, cc.setRGB(c[0] * c[0] * hdr * fade, c[1] * c[1] * hdr * fade, c[2] * c[2] * hdr * fade)); // squared: the bloom keeps the side's hue instead of washing it to white
    T.s.set(w * 0.35, len * 0.9, w * 0.35); T.m.compose(T.p, T.q, T.s); C.setMatrixAt(rn, T.m);
    C.setColorAt(rn, cc.setRGB((0.3 + c[0] * 0.7) * hdr * fade, (0.25 + c[1] * 0.7) * hdr * fade, (0.2 + c[2] * 0.7) * hdr * fade));
    rn++;
  }
  for (const m of [G, C]) { m.count = rn; m.instanceMatrix.needsUpdate = true; if (m.instanceColor) m.instanceColor.needsUpdate = true; }
  R3.tracerGeo.setDrawRange(0, tn * 2);
  R3.tracerGeo.attributes.position.needsUpdate = true; R3.tracerGeo.attributes.color.needsUpdate = true;
  // rings: radio, dispersion circle, gun line
  const tk = state.tank;
  const show = !!tk && tk.alive && scene !== 'title';
  R3.radio.visible = show; if (!show && R3.opRings) for (const l of R3.opRings) l.visible = false;
  R3.aim.visible = R3.aim2.visible = R3.gunLine.visible = show && state.mode === 'tank' && !!state.aimP;
  R3.gunRed.visible = R3.gunLine.visible && !!state.fireLine && state.fireLine.block >= 0;
  R3.aimS.visible = R3.aim.visible && !!state.aimS && !!state.fireLine2;
  R3.aimFill.visible = R3.aimSFill.visible = R3.aimDot.visible = R3.aimSDot.visible = false; // painted again below while their rings show
  R3.sysFill.visible = R3.sysCloud.visible = R3.sysRing.visible = false;
  if (show && state.mode === 'tank' && state.armSys && SYSTEMS[state.armSys] && SYSTEMS[state.armSys].aim) { // the armed system's reticle at the cursor
    const A = SYSTEMS[state.armSys].aim, P = sysPoint(tk, SYSTEMS[state.armSys]);
    if (P) {
      const hr = aimVal(A.hit), cr = A.cloud ? aimVal(A.cloud) : 0, gr = P.out ? 0x9a9a9a : 0xff7a10;
      fillDisc(R3.sysFill, P.x, P.y + 0.21, P.z, hr, hr, 0, gr, 0.45);
      if (cr) { fillDisc(R3.sysCloud, P.x, P.y + 0.2, P.z, cr, cr, 0, 0xcfc8bd, 0.18); R3.sysRing.visible = true; ellipsePoints(R3.sysRing, P.x, P.z, cr, cr, 0, 0.25, P.y, true); R3.sysRing.material.color.setHex(P.out ? 0x9a9a9a : 0xffffff); }
    }
  }
  // (a block at the last point is the round landing where it was aimed, not something in the way)
  R3.hitX.visible = R3.aim.visible && !!state.fireLine && state.fireLine.block >= 0 && state.fireLine.block < 32;
  R3.hitX2.visible = R3.aimS.visible && state.fireLine2.block >= 0 && state.fireLine2.block < 32;
  if (show) {
    ringPoints(R3.radio, tk.x, tk.z, tankStats().radio, 0.35, true);
    const ops = relays(); R3.opRings = R3.opRings || []; // the linked radio operators' own rings (loadout.js)
    while (R3.opRings.length < ops.length) R3.opRings.push(makeLoop(64, R3.radio.material));
    R3.opRings.forEach((l, i) => { l.visible = i < ops.length; if (l.visible) ringPoints(l, ops[i].x, ops[i].z, tune.radio_op_range, 0.35, true); });
    R3.radio.material.opacity = state.mode === 'cmd' ? 1 : 0.6;
    if (R3.aim.visible) {
      // the main weapon's scatter where its round really lands: on the first thing in the way, or at the mouse;
      // a shell's is an ellipse spread_long times longer along the shot (fireCannon), a bullet's a circle
      const S = tankStats(), fl0 = state.fireLine, a = state.aimP, hit = fl0 && fl0.block >= 0 && fl0.block < 32 ? fl0.pts[fl0.block] : null;
      // iteration 141: the scatter lies on what the round meets, a wall, a roof, a slope or the ground, with a dot where it goes
      const bi = fl0 ? (fl0.block >= 1 ? fl0.block : 32) : 0, SH = fl0 ? surfaceHit(fl0.pts[bi - 1], fl0.pts[bi]) : { c: a, n: { x: 0, y: 1, z: 0 }, u: { x: Math.sin(tk.turretYaw), y: 0, z: Math.cos(tk.turretYaw) } };
      // (no block: the round lands at the mouse; the ray runs on past it to the surface there, for its facing)
      const at = SH.c, dd = Math.hypot(at.x - tk.x, at.z - tk.z), hR = HEAVY_KINDS.has(S.wkind) ? heavyAimR(S, tk, dd) : null;
      const R = hR ?? Math.max(0.4, tk.spread * dd), kl = S.wkind === 'bullet' || hR != null ? 1 : Math.sqrt(tune.spread_long);
      surfEllipse(R3.aim, SH, R * kl, R / kl, 0.2); surfEllipse(R3.aim2, SH, R * kl + 0.14, R / kl + 0.14, 0.18);
      const grey = a.out || tk.reload > 0;
      surfDisc(R3.aimFill, SH, R * kl, R / kl, 0.19, grey ? 0x9a9a9a : hit ? 0xff4a2a : 0xff7a10, tune.aim_fill);
      surfDisc(R3.aimDot, SH, tune.aim_dot, tune.aim_dot, 0.22, grey ? 0xbdbdbd : hit ? 0xff6a4a : tk.aligned ? 0xffffff : 0xffa040, 0.95);
      R3.aim.material.color.setHex(tk.reload > 0 || a.out || (S.wkind === 'howitzer' && tk.howWhy) || (S.wkind === 'laser' && tk.lzLock) ? 0x9a9a9a : hit ? 0xff6a4a : tk.aligned ? 0xffffff : 0xffa040);
      if (hit) placeX(R3.hitX, at.x, at.y, at.z, 1.1);
      // iteration 181: what the convergence sight (hud.js drawReticle) needs, read off the same surface and scatter
      state.ret = { S: SH, ra: R * kl, rb: R / kl, hit: !!hit, heavy: hR != null, grey: (S.wkind === 'howitzer' && !!tk.howWhy) || (S.wkind === 'laser' && !!tk.lzLock) };
      state.retS = null;
      // the coax: its own dashed circle, as far as its range, on what it would hit
      if (R3.aimS.visible) {
        const f2 = state.fireLine2, s = state.aimS, h2 = f2.block >= 0 && f2.block < 32 ? f2.pts[f2.block] : null;
        const b2 = f2.block >= 1 ? f2.block : 32, S2 = surfaceHit(f2.pts[b2 - 1], f2.pts[b2]);
        if (!h2 && f2.block < 0) S2.c = { x: s.x, y: s.y, z: s.z };
        const c2 = S2.c, r2 = tk.spread * (1 + (tk.heat || 0) * tune.mg_heat_spread) * Math.hypot(c2.x - tk.x, c2.z - tk.z) + 0.25;
        surfEllipse(R3.aimS, S2, r2, r2, 0.25, true);
        surfDisc(R3.aimSFill, S2, r2, r2, 0.22, s.short ? 0xb0a090 : 0xffd040, tune.aim_fill * 0.7);
        surfDisc(R3.aimSDot, S2, tune.aim_dot * 0.7, tune.aim_dot * 0.7, 0.24, s.short ? 0xb0a090 : 0xfff0c0, 0.9);
        R3.aimS.material.color.setHex(tk.jammed ? 0xff3a2a : h2 ? 0xff9a7a : s.short ? 0xb0a090 : 0xfff0c0);
        if (h2) placeX(R3.hitX2, c2.x, c2.y, c2.z, 0.7);
        state.retS = { S: S2, r: r2, hit: !!h2, short: !!s.short };
      }
      // the line of fire: the round's real path, red from the first thing in the way to the mouse
      const fl = state.fireLine, gp = R3.gunLine.geometry.attributes.position, rp = R3.gunRed.geometry.attributes.position;
      if (fl) {
        const end = fl.block >= 0 ? fl.block : 32;
        for (let k = 0; k <= end; k++) gp.setXYZ(k, fl.pts[k].x, fl.pts[k].y + 0.05, fl.pts[k].z);
        R3.gunLine.geometry.setDrawRange(0, end + 1); gp.needsUpdate = true;
        if (fl.block >= 0) { for (let k = fl.block; k <= 32; k++) rp.setXYZ(k - fl.block, fl.pts[k].x, fl.pts[k].y + 0.05, fl.pts[k].z); R3.gunRed.geometry.setDrawRange(0, 33 - fl.block); rp.needsUpdate = true; }
      }
      // the convergence sight draws all of this on the HUD instead: the 3D rings and lines stay hidden
      if (tune.reticle_style >= 1) for (const o of [R3.aim, R3.aim2, R3.aimFill, R3.aimDot, R3.gunLine, R3.gunRed, R3.hitX, R3.aimS, R3.aimSFill, R3.aimSDot, R3.hitX2]) o.visible = false;
    } else state.ret = state.retS = null;
  } else state.ret = state.retS = null;
  postRender(R3.scene, R3.camera); // js/post.js: HDR, bloom
}

// ---- The figures sheet (?scene=figures) ----------------------------------------------------------
const FIGS = [
  ['tank', 'Carro comando'], ['rifle', 'Fuciliere'], ['sniper', 'Cecchino'], ['mg', 'Mitragliere'], ['medic', 'Medico'], ['recruit', 'Recluta'], ['at', 'Anticarro'], ['eng', 'Geniere'], ['scout', 'Esploratore'], ['radio', 'Operatore radio'], ['jeep', 'Jeep'], ['ltank', 'Carro di supporto'], ['apc', 'Trasporto truppe'],
  // the enemies join from the enemy registry (registerEnemy)
];
function renderFigures() {
  if (!R3.ready) return [];
  if (!R3.figScene) {
    const s = new THREE.Scene(); s.background = new THREE.Color(0xe9b58c);
    s.add(new THREE.HemisphereLight(0xffe6c8, 0x6b4a36, 1.4));
    const d = new THREE.DirectionalLight(0xfff0d8, 2.2); d.position.set(-20, 40, 30); s.add(d);
    const gnd = new THREE.Mesh(new THREE.PlaneGeometry(200, 200), new THREE.MeshLambertMaterial({ color: 0xd8a560 })); gnd.rotation.x = -Math.PI / 2; s.add(gnd);
    R3.figPos = [];
    FIGS.forEach(([k], i) => {
      const row = Math.floor(i / 5), col = i % 5; // three rows of five
      const x = (col - 2) * 8.5, z = -10 + row * 9;
      const m = modelFor({ kind: k }); m.position.set(x, 0, z); m.rotation.y = 0.6; s.add(m);
      R3.figPos.push({ x, z, k });
    });
    const c = new THREE.PerspectiveCamera(30, W / H, 1, 500);
    c.position.set(0, 44, 50); c.lookAt(0, 0, 0.5); c.updateMatrixWorld();
    R3.figScene = s; R3.figCam = c;
  }
  R3.renderer.render(R3.figScene, R3.figCam);
  return R3.figPos.map((p, i) => {
    const v = new THREE.Vector3(p.x, 0, p.z + 3.2).project(R3.figCam);
    return { x: (v.x + 1) / 2 * W, y: (1 - v.y) / 2 * H, name: FIGS[i][1] };
  });
}
