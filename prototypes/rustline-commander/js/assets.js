// PROTOTYPE - NOT FOR PRODUCTION
// Rustline Commander - assets.js: the asset pipeline's game side (design/asset-pipeline.md, phases 6 and 7).
// The models built in Blender (tools/asset-pipeline) come packed in assets/models/models.js with their catalog. Here
// they are read once, each contract node's parts merged into one mesh with its colours in the vertices (the
// vehicle shader weathers them, js/models.js), and put together for the game: modules on sockets, the track laid
// round the wheels, the wheels on their springs, the aerials swinging, the turret thrown when the vehicle blows up.
// The game never names an asset: it asks the catalog for a role ('hull:apc', 'unit:apc', 'look:f_plates'). Until
// a model is read, or when there is none, the code-built stand-in is used (js/models.js, js/view.js).

const ASSETS = { cat: {}, scene: {}, parts: {}, gen: 0, pending: 0 };
const CONTRACT_RE = /^(HULL|TURRET|GUN|WHEEL\.[LR]\.\d\d|SPROCKET\.[LR]|IDLER\.[LR]|TRACK\.SHOE|ANT\.\d+|DEBRIS\.\w+|MODULE)$/;

/** Reads every packed model (window.RL_ASSETS) with three's glTF loader; ASSETS.gen counts the ones ready. */
function assetsInit() {
  const A = window.RL_ASSETS, X = window.THREE_ADDONS;
  if (!A || !X) return;
  ASSETS.cat = A.catalog || {};
  const loader = new X.GLTFLoader();
  for (const id in A.glb) {
    const s = atob(A.glb[id]), b = new Uint8Array(s.length);
    for (let i = 0; i < s.length; i++) b[i] = s.charCodeAt(i);
    ASSETS.pending++;
    loader.parse(b.buffer, '', gl => { ASSETS.scene[id] = gl.scene; ASSETS.pending--; ASSETS.gen++; }, err => { ASSETS.pending--; console.warn('asset ' + id, err); });
  }
}
/** The catalog's model for a game role ('hull:apc', 'unit:apc', 'look:f_plates'), or null. */
function assetFor(use) { for (const id in ASSETS.cat) { const u = ASSETS.cat[id].use; if (u && u.includes(use)) return id; } return null; }
function assetReady(id) { return !!(id && ASSETS.scene[id]); }
function aName(o) { return (o.userData && o.userData.name) || o.name || ''; }

/**
 * What the game needs from a model, worked out once: each contract node's merged geometry (in the node's own frame,
 * flat faces, colours from the materials, aGY the height over the ground), where each node sits in its contract
 * parent, the sockets (type, size), the FX points and the running gear's numbers (HULL's extras).
 */
function assetParts(id) {
  if (ASSETS.parts[id]) return ASSETS.parts[id];
  const sc = ASSETS.scene[id]; sc.updateMatrixWorld(true);
  const nodes = {}, owned = {}, P = { geo: {}, rel: {}, sockets: [], fx: [], running: null, tris: 0 };
  const ownerOf = o => { for (let a = o; a; a = a.parent) if (CONTRACT_RE.test(aName(a))) return aName(a); return null; };
  const parentOf = o => { for (let a = o.parent; a; a = a.parent) if (CONTRACT_RE.test(aName(a))) return aName(a); return null; };
  sc.traverse(o => { const n = aName(o); if (CONTRACT_RE.test(n) && !nodes[n]) nodes[n] = o; });
  sc.traverse(o => { if (o.isMesh) { const w = ownerOf(o); if (w) (owned[w] = owned[w] || []).push(o); } });
  const rel = (o, par) => {
    const M = new THREE.Matrix4(); if (par) M.copy(nodes[par].matrixWorld).invert(); M.multiply(o.matrixWorld);
    const pos = new THREE.Vector3(), quat = new THREE.Quaternion(), scl = new THREE.Vector3(); M.decompose(pos, quat, scl); return { pos, quat, parent: par };
  };
  for (const n in nodes) P.rel[n] = rel(nodes[n], parentOf(nodes[n]));
  for (const n in owned) { const r = assetMerge(owned[n], nodes[n], n === 'MODULE' ? 2.0 : null); P.geo[n] = r; if (n !== 'TRACK.SHOE') P.tris += r.tris; }
  sc.traverse(o => {
    const n = aName(o);
    if (n.startsWith('SOCK.')) { const r = rel(o, parentOf(o)); P.sockets.push({ name: n, type: n.slice(5).replace(/\.\d+$/, ''), owner: r.parent, pos: r.pos, quat: r.quat, size: o.userData.size || [0, 0, 0] }); }
    else if (n.startsWith('FX.')) { const r = rel(o, parentOf(o)); P.fx.push({ name: n, owner: r.parent, pos: r.pos }); }
  });
  if (nodes.HULL && nodes.HULL.userData.running) P.running = typeof nodes.HULL.userData.running === 'string' ? JSON.parse(nodes.HULL.userData.running) : nodes.HULL.userData.running;
  return (ASSETS.parts[id] = P);
}
/** Meshes merged into one geometry in the frame of `owner`; gy0: a fixed height over the ground (modules), else the real one. */
function assetMerge(meshes, owner, gy0) {
  const inv = new THREE.Matrix4().copy(owner.matrixWorld).invert(), M = new THREE.Matrix4(), v = new THREE.Vector3(), w = new THREE.Vector3();
  const pos = [], col = [], gy = [];
  for (const m of meshes) {
    const g = m.geometry.index ? m.geometry.toNonIndexed() : m.geometry, P = g.attributes.position, c = (Array.isArray(m.material) ? m.material[0] : m.material).color;
    M.multiplyMatrices(inv, m.matrixWorld);
    for (let i = 0; i < P.count; i++) {
      v.fromBufferAttribute(P, i); w.copy(v).applyMatrix4(m.matrixWorld); v.applyMatrix4(M);
      pos.push(v.x, v.y, v.z); col.push(c.r, c.g, c.b); gy.push(gy0 ?? w.y);
    }
    if (g !== m.geometry) g.dispose();
  }
  const G = new THREE.BufferGeometry();
  G.setAttribute('position', new THREE.Float32BufferAttribute(pos, 3));
  G.setAttribute('color', new THREE.Float32BufferAttribute(col, 3));
  G.setAttribute('aGY', new THREE.Float32BufferAttribute(gy, 1));
  G.computeVertexNormals(); G.computeBoundingBox(); G.computeBoundingSphere();
  return { geo: G, tris: pos.length / 9 };
}

/**
 * A tracked vehicle from its model, with the same groups the game drives (hull, turret, gun) and its rig: wheels on
 * springs, the track chain, aerials, the pieces that fly off. L: the gun's length in metres (the weapon's).
 */
function makeAssetVehicle(id, L, o = {}) {
  const P = assetParts(id), S = tune.model_veh_scale, R = P.running;
  const g = new THREE.Group(), hull = new THREE.Group(); hull.scale.setScalar(S); g.add(hull);
  const mesh = (name, parent) => { const m = new THREE.Mesh(P.geo[name].geo, vehMat()); m.castShadow = !CHEAP; m.userData.tris = P.geo[name].tris; parent.add(m); return m; };
  const place = (name, parent) => { // the running gear has no see-through twin: behind its own track it would glow through
    const r = P.rel[name], grp = new THREE.Group(); grp.position.copy(r.pos); grp.quaternion.copy(r.quat); parent.add(grp);
    if (P.geo[name]) { const m = mesh(name, grp); if (/^(WHEEL|SPROCKET|IDLER)/.test(name)) m.userData.noXray = true; }
    return grp;
  };
  mesh('HULL', hull);
  const rig = { id, R, wheels: [], spr: [], ants: [], debris: [], track: [], phase: [0, 0], N: [0, 0] };
  for (const n in P.rel) {
    const side = n.includes('.L') ? 1 : -1;
    if (n.startsWith('WHEEL.')) { const w = place(n, hull); rig.wheels.push({ o: w, side, rest: w.position.clone(), off: 0, r: R.wheelR }); }
    else if (n.startsWith('SPROCKET.')) rig.spr.push({ o: place(n, hull), side, r: R.sprocket[2] });
    else if (n.startsWith('IDLER.')) rig.spr.push({ o: place(n, hull), side, r: R.idler[2] });
    else if (n.startsWith('ANT.')) rig.ants.push({ o: place(n, hull), tx: 0, tz: 0, vx: 0, vz: 0 });
    else if (n.startsWith('DEBRIS.')) rig.debris.push({ o: place(n, hull) });
  }
  const tr = P.rel.TURRET, tur = new THREE.Group(); tur.position.copy(tr.pos).multiplyScalar(S); tur.quaternion.copy(tr.quat); tur.scale.setScalar(S); g.add(tur); mesh('TURRET', tur);
  const gr = P.rel.GUN, gun = new THREE.Group(); gun.position.copy(gr.pos); tur.add(gun);
  const gm = mesh('GUN', gun), gl = P.geo.GUN.geo.boundingBox.max.z; if (L && gl > 0.3) gm.scale.z = L / gl; // the weapon's length (the gun upgrades)
  const sockets = {};
  for (const s of P.sockets) {
    const par = s.owner === 'TURRET' ? tur : s.owner === 'GUN' ? gun : hull, k = new THREE.Object3D();
    k.position.copy(s.pos); k.quaternion.copy(s.quat); k.userData = { type: s.type, size: s.size, used: false }; par.add(k);
    (sockets[s.type] = sockets[s.type] || []).push(k);
  }
  for (let i = 0; i < 2; i++) { const im = new THREE.InstancedMesh(P.geo['TRACK.SHOE'].geo, vehMat(), 200); im.userData.noXray = true; im.frustumCulled = false; im.castShadow = !CHEAP; hull.add(im); rig.track.push(im); }
  rigLayTracks(rig);
  g.userData = { turret: tur, gun, hull, gunZ: gun.position.z, rig, sockets, asset: id };
  selRing(g, 3.4);
  return g;
}

/** A module's model on the first free socket that takes it (its type in `fits`, big enough). False when none does. */
function assetMount(sockets, id) {
  if (!assetReady(id) || !sockets) return false;
  const c = ASSETS.cat[id], P = assetParts(id); if (!P.geo.MODULE) return false;
  for (const t of c.fits || []) for (const k of sockets[t] || []) {
    const z = k.userData.size;
    if (k.userData.used || !z || c.size.some((v, i) => v > z[i] + 1e-6)) continue;
    const m = new THREE.Mesh(P.geo.MODULE.geo, vehMat()); m.castShadow = !CHEAP; m.userData.tris = P.geo.MODULE.tris; k.add(m); k.userData.used = true;
    return true;
  }
  return false;
}

// ---- The rig (phase 7): the running gear, the track, the aerials, the blast -----------------------------------
/** One side's track (s 1 left, -1 right) as a closed line [z, y] round the sprocket, over the wheels, round the idler. */
function rigTrackPath(rig, s) {
  const R = rig.R, t = R.thick / 2, [sz, sy, sr] = R.sprocket, [iz, iy, ir] = R.idler, rs = sr + t, ri = ir + t, pts = [];
  const ws = rig.wheels.filter(w => w.side === s).map(w => [w.o.position.z, w.o.position.y, w.r]).sort((a, b) => b[0] - a[0]);
  const top0 = sy + rs, top1 = iy + ri;
  pts.push([sz, top0]);
  for (const [z, y, r] of ws) { const line = top1 + (top0 - top1) * (z - iz) / (sz - iz); if (y + r + t > line) pts.push([z, y + r + t]); } // the top run, lifted by a wheel pushed up
  for (let k = 0; k <= 6; k++) { const a = Math.PI / 2 + k * Math.PI / 6; pts.push([iz + ri * Math.cos(a), iy + ri * Math.sin(a)]); } // round the idler
  for (let i = ws.length - 1; i >= 0; i--) { const [z, y, r] = ws[i]; pts.push([z, y - r - t]); } // under the wheels, on the ground
  for (let k = 0; k <= 6; k++) { const a = -Math.PI / 2 + k * Math.PI / 6; pts.push([sz + rs * Math.cos(a), sy + rs * Math.sin(a)]); } // round the sprocket
  return pts;
}
const _rM = new THREE.Matrix4();
/** Lays both chains of shoes along their lines, moved on by each side's phase (the ground they have covered). */
function rigLayTracks(rig) {
  for (let k = 0; k < 2; k++) {
    const s = k ? -1 : 1, pts = rigTrackPath(rig, s), cum = [0];
    for (let i = 1; i < pts.length; i++) cum.push(cum[i - 1] + Math.hypot(pts[i][0] - pts[i - 1][0], pts[i][1] - pts[i - 1][1]));
    const tot = cum[cum.length - 1]; if (!rig.N[k]) rig.N[k] = Math.max(8, Math.round(tot / rig.R.shoe));
    const N = rig.N[k], sp = tot / N, ph = ((rig.phase[k] % sp) + sp) % sp, im = rig.track[k], x = s * rig.R.trackX;
    let j = 1;
    for (let i = 0; i < N; i++) {
      const d = i * sp + ph;
      while (j < cum.length - 1 && cum[j] < d) j++;
      const seg = cum[j] - cum[j - 1] || 1e-6, f = Math.min(1, Math.max(0, (d - cum[j - 1]) / seg));
      const a = pts[j - 1], b = pts[j], dz = b[0] - a[0], dy = b[1] - a[1];
      _rM.makeRotationX(Math.atan2(-dy, dz) + Math.PI).setPosition(x, a[1] + dy * f, a[0] + dz * f);
      im.setMatrixAt(i, _rM);
    }
    im.count = N; im.instanceMatrix.needsUpdate = true;
  }
}
const _rv = new THREE.Vector3();
/** Each frame, after the model is placed (view.js syncModel): springs, spinning wheels, the track, the aerials. */
function rigUpdate(e, m, u) {
  const rig = u.rig, now = performance.now() / 1000, dt = rig.t ? Math.min(0.05, Math.max(0, now - rig.t)) : 0; rig.t = now;
  if (!e.alive) { rigBlast(e, m, u, dt); return; }
  const S = tune.model_veh_scale, R = rig.R;
  let dF = 0, dH = 0;
  if (rig.px !== undefined) {
    dF = ((e.x - rig.px) * Math.sin(e.heading) + (e.z - rig.pz) * Math.cos(e.heading)) / S;
    dH = Math.atan2(Math.sin(e.heading - rig.ph), Math.cos(e.heading - rig.ph));
    if (Math.abs(dF) > 3) dF = dH = 0; // a jump (a new map), not driving
  }
  rig.px = e.x; rig.pz = e.z; rig.ph = e.heading;
  const dist = [dF - dH * R.trackX, dF + dH * R.trackX]; // the left track (+x) slows in a left turn
  m.updateMatrixWorld(true);
  const k = Math.min(1, dt * 14);
  for (const w of rig.wheels) { // the wheel looks for the ground under it, within its travel
    _rv.copy(w.rest); u.hull.localToWorld(_rv);
    const tgt = Math.max(-R.travel, Math.min(R.travel, (surfaceY(_rv.x, _rv.z) + R.wheelR * S - _rv.y) / S));
    w.off += (tgt - w.off) * k; w.o.position.y = w.rest.y + w.off;
    w.o.rotation.x += dist[w.side > 0 ? 0 : 1] / w.r;
  }
  for (const w of rig.spr) w.o.rotation.x += dist[w.side > 0 ? 0 : 1] / w.r;
  rig.phase[0] -= dist[0]; rig.phase[1] -= dist[1];
  rigLayTracks(rig);
  if (dt > 0) { // the aerials: a damped spring pushed by the hull's speeding up, turning and the gun's kick
    const vl = dF / dt, acc = (vl - (rig.vl || 0)) / dt, turn = dH / dt * vl; rig.vl = vl;
    const kick = (e.recoil || 0) > (rig.rec || 0) + 0.2 ? -4 : 0; rig.rec = e.recoil || 0;
    const tx = Math.max(-0.5, Math.min(0.5, -acc * 0.025)), tz = Math.max(-0.4, Math.min(0.4, turn * 0.02));
    for (const a of rig.ants) {
      a.vx += (-(a.tx - tx) * 70 - a.vx * 4.5) * dt + kick; a.tx += a.vx * dt;
      a.vz += (-(a.tz - tz) * 70 - a.vz * 4.5) * dt; a.tz += a.vz * dt;
      a.o.rotation.set(a.tx, 0, a.tz);
    }
  }
}
/** The vehicle blows up: the turret thrown (veh_turret_toss of the times), the loose pieces flying, falling, landing. */
function rigBlast(e, m, u, dt) {
  const rig = u.rig;
  if (!rig.dead) {
    rig.dead = true; rig.fly = [];
    const r = lookRng((e.id || 1) * 7 + 3);
    const toss = (o, up, spread) => { m.attach(o); rig.fly.push({ o, v: new THREE.Vector3((r() - 0.5) * spread, up * (0.7 + r() * 0.5), (r() - 0.5) * spread), w: new THREE.Vector3((r() - 0.5) * 7, (r() - 0.5) * 5, (r() - 0.5) * 7) }); };
    if (r() < tune.veh_turret_toss) { toss(u.turret, 9, 4); u.tossed = true; }
    for (const d of rig.debris) toss(d.o, 6, 7);
  }
  for (const f of rig.fly) {
    if (f.rest) continue;
    f.v.y -= 9.8 * dt; f.o.position.addScaledVector(f.v, dt);
    f.o.rotation.x += f.w.x * dt; f.o.rotation.y += f.w.y * dt; f.o.rotation.z += f.w.z * dt;
    _rv.copy(f.o.position); m.localToWorld(_rv);
    const g = surfaceY(_rv.x, _rv.z) + 0.15;
    if (_rv.y < g && f.v.y < 0) { f.o.position.y += g - _rv.y; f.rest = true; f.o.rotation.x *= 0.3; f.o.rotation.z *= 0.3; }
  }
}
