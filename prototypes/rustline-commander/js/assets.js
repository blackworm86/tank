// PROTOTYPE - NOT FOR PRODUCTION
// Rustline Commander - assets.js: the asset pipeline's game side (design/asset-pipeline.md, phases 6 and 7).
// The models built in Blender (tools/asset-pipeline) come packed in assets/models/models.js with their catalog. Here
// they are read once, each contract node's parts merged into one mesh with its colours in the vertices (the
// vehicle shader weathers them, js/models.js), and put together for the game: modules on sockets, the track laid
// round the wheels, the wheels on their springs, the aerials swinging, the turret thrown when the vehicle blows up.
// The game never names an asset: it asks the catalog for a role ('hull:apc', 'unit:apc', 'look:f_plates'). Until
// a model is read, or when there is none, the code-built stand-in is used (js/models.js, js/view.js).

const ASSETS = { cat: {}, scene: {}, anims: {}, parts: {}, gen: 0, pending: 0 };
const GUN_REF = 2.6; // the 75 mm's barrel in js/loadout.js: the gun every hull concept is drawn with (a model's gun is scaled by barrel / GUN_REF)
const WEAPON_TAG = { ac25: 'WAC25', c105: 'W105', c75: 'WC75', flamer: 'WFLAM', gl: 'WGL', rl: 'WRL', railgun: 'WRAIL', laser: 'WLAS', howitzer: 'WHOW', mlrs: 'WMLRS' }; // the main weapons drawn in Blender: their level groups' tag (tools/asset-pipeline/build.py, weapon_upgrades)
/** The raider vehicles' roles in the catalog, by enemy kind (iteration 140, tools/asset-pipeline/unit_specs.py); view.js modelFor asks for them. */
const RAIDER_ROLE = { boss: 'raider:boss', bike: 'raider:bike', buggy: 'raider:buggy', truck: 'raider:truck', r_tank: 'raider:tank', r_spg: 'raider:spg', technical: 'raider:technical' };
const CONTRACT_RE =/^(HULL|TURRET|GUN|WHEEL\.[LR]\.\d\d|TYRE\.[LRC]\.\d\d|SPROCKET\.[LR]|IDLER\.[LR]|TRACK\.SHOE|KIT\.\w+|UPG\.\w+\.\d|ANT\.\d+|DEBRIS\.\w+|MODULE)$/;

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
    loader.parse(b.buffer, '', gl => { ASSETS.scene[id] = gl.scene; ASSETS.anims[id] = gl.animations || []; ASSETS.pending--; ASSETS.gen++; }, err => { ASSETS.pending--; console.warn('asset ' + id, err); }); // anims: a soldier's clips (tools/asset-pipeline/soldier.py)
  }
}
/**
 * The catalog's model for a game role ('hull:apc', 'unit:apc', 'look:f_plates'), or null. hull: the hull's model id;
 * a fitted module has one model per hull (id@hull, design/asset-pipeline.md, Modules): that hull's is preferred, and
 * one made for another hull is never returned.
 */
function assetFor(use, hull) {
  let any = null;
  for (const id in ASSETS.cat) {
    const c = ASSETS.cat[id]; if (!c.use || !c.use.includes(use)) continue;
    if (c.hull) { if (hull && c.hull === hull) return id; continue; }
    if (!any) any = id;
  }
  return any;
}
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
  const nodes = {}, owned = {}, P = { geo: {}, rel: {}, ud: {}, sockets: [], fx: [], running: null, tris: 0 };
  const ownerOf = o => { for (let a = o; a; a = a.parent) if (CONTRACT_RE.test(aName(a))) return aName(a); return null; };
  const parentOf = o => { for (let a = o.parent; a; a = a.parent) if (CONTRACT_RE.test(aName(a))) return aName(a); return null; };
  sc.traverse(o => { const n = aName(o); if (CONTRACT_RE.test(n) && !nodes[n]) nodes[n] = o; });
  sc.traverse(o => { if (o.isMesh) { const w = ownerOf(o); if (w) (owned[w] = owned[w] || []).push(o); } });
  const rel = (o, par) => {
    const M = new THREE.Matrix4(); if (par) M.copy(nodes[par].matrixWorld).invert(); M.multiply(o.matrixWorld);
    const pos = new THREE.Vector3(), quat = new THREE.Quaternion(), scl = new THREE.Vector3(); M.decompose(pos, quat, scl); return { pos, quat, parent: par };
  };
  for (const n in nodes) { P.rel[n] = rel(nodes[n], parentOf(nodes[n])); P.ud[n] = nodes[n].userData || {}; } // the node's extras (a tyre's radius, whether it steers)
  for (const n in owned) { const r = assetMerge(owned[n], nodes[n], n === 'MODULE' ? 2.0 : null); P.geo[n] = r; if (n !== 'TRACK.SHOE' && !/^(KIT|UPG)\./.test(n)) P.tris += r.tris; } // a swap shape or an upgrade level is not the base model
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
 * springs, the track chain, aerials, the pieces that fly off. L: the gun's length in metres (the weapon's); o.gunK the
 * plain barrel's stretch, o.weapon the main weapon mounted (one drawn in Blender replaces the plain barrel).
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
  const tr = P.rel.TURRET, tur = new THREE.Group(); tur.position.copy(tr.pos).multiplyScalar(S); tur.quaternion.copy(tr.quat); tur.scale.setScalar(S); g.add(tur); mesh('TURRET', tur);
  const rig = { id, R, P, wheels: [], tyres: [], susp: [], spr: [], ants: [], debris: [], track: [], upg: {}, dx: 0, phase: [0, 0], N: [0, 0], steer: 0, lean: 0, th: (R.thick || 0) / 2 };
  for (const n in P.rel) {
    const side = n.includes('.L') ? 1 : n.includes('.C') ? 0 : -1;
    if (n.startsWith('WHEEL.')) { const w = place(n, hull); const wh = { o: w, side, rest: w.position.clone(), off: 0, r: R.wheelR, track: true }; rig.wheels.push(wh); rig.susp.push(wh); }
    else if (n.startsWith('TYRE.')) { // a road tyre (iteration 140): it spins with its own side's ground, a steering one turns with the turning rate
      const w = place(n, hull), d = P.ud[n]; w.rotation.order = 'YXZ'; w.children[0] && (w.children[0].userData.noXray = true);
      const ty = { o: w, side, rest: w.position.clone(), off: 0, r: d.r || 0.4, steer: !!d.steer }; rig.tyres.push(ty); rig.susp.push(ty);
    }
    else if (n.startsWith('SPROCKET.')) rig.spr.push({ o: place(n, hull), side, r: R.sprocket[2], kind: 'SPROCKET' });
    else if (n.startsWith('IDLER.')) rig.spr.push({ o: place(n, hull), side, r: R.idler[2], kind: 'IDLER' });
    else if (n.startsWith('UPG.')) { const par = P.rel[n].parent; if (par === 'GUN') continue; const u = place(n, par === 'TURRET' ? tur : hull); u.visible = /\.0$/.test(n); rig.upg[n] = u; } // an upgrade level's parts: hidden until bought (assetTracks, assetLevels); a level 0 is the base part
    else if (n.startsWith('ANT.')) rig.ants.push({ o: place(n, P.rel[n].parent === 'TURRET' ? tur : hull), tx: 0, tz: 0, vx: 0, vz: 0 }); // on the turret it turns with it
    else if (n.startsWith('DEBRIS.')) rig.debris.push({ o: place(n, hull) });
  }
  const gr = P.rel.GUN, gun = new THREE.Group(); gun.position.copy(gr.pos); tur.add(gun);
  // the barrel: L metres long (a weapon on a vehicle drawn in code), or o.gunK times the drawn one (the command
  // vehicle: the concept's gun is the 75 mm, a longer weapon or the barrel upgrades stretch it)
  const gm = mesh('GUN', gun), gl = P.geo.GUN.geo.boundingBox.max.z, k = o.gunK ? o.gunK : L && gl > 0.3 ? L / gl : 1;
  // o.weapon: the main weapon mounted; one drawn in Blender for this hull (UPG.<tag>.0, design/vehicle-modules-v2.md, B)
  // takes the plain barrel's place, at its own length, its muzzle where the build marked it (FX.muzzle.<tag>)
  const WT = WEAPON_TAG[o.weapon], wtag = WT && P.rel['UPG.' + WT + '.0'] ? WT : null, mz = wtag && P.fx.find(f => f.name === 'FX.muzzle.' + wtag);
  gm.scale.z = k; gm.visible = !wtag;
  const muzzleZ = mz ? mz.pos.z : gl * k; // the barrel's tip in the gun's frame: shots and the line of fire start there
  for (const n in P.rel) if (n.startsWith('UPG.') && P.rel[n].parent === 'GUN') { const u = place(n, gun); u.visible = /^UPG\.W[A-Z0-9]+\.0$/.test(n) ? n === 'UPG.' + wtag + '.0' : /\.0$/.test(n); rig.upg[n] = u; } // the coaxial's levels elevate with the gun; not stretched with the barrel
  const sockets = {};
  for (const s of P.sockets) {
    const par = s.owner === 'TURRET' ? tur : s.owner === 'GUN' ? gun : hull, k = new THREE.Object3D();
    k.position.copy(s.pos); k.quaternion.copy(s.quat); k.userData = { type: s.type, size: s.size, used: false }; par.add(k);
    (sockets[s.type] = sockets[s.type] || []).push(k);
  }
  if (P.geo['TRACK.SHOE']) { // a tracked vehicle (or a half-track): the two chains of shoes
    for (let i = 0; i < 2; i++) { const im = new THREE.InstancedMesh(P.geo['TRACK.SHOE'].geo, vehMat(), 200); im.userData.noXray = true; im.frustumCulled = false; im.castShadow = !CHEAP; hull.add(im); rig.track.push(im); }
    const sb = P.geo['TRACK.SHOE'].geo.boundingBox; rig.th = Math.max(R.thick / 2, -sb.min.y, sb.max.y); // the shoe's real half-thickness (grousers included)
    rigLayTracks(rig);
  }
  // the wheelbase the steering tyres turn about: from them to the middle of the rest (the rear axles, or the track)
  const st = rig.susp.filter(w => w.steer), rest = rig.susp.filter(w => !w.steer);
  if (st.length && rest.length) rig.wb = st.reduce((a, w) => a + w.rest.z, 0) / st.length - rest.reduce((a, w) => a + w.rest.z, 0) / rest.length;
  const C = ASSETS.cat[id] || {}; rig.bike = C.family === 'unit.bike';
  if (rig.bike && !o.noRider) rig.rider = riderMount(hull);
  g.userData = { turret: tur, gun, hull, gunZ: gun.position.z, muzzleZ, rig, sockets, asset: id, wtag };
  selRing(g, /^unit\./.test(C.family || '') && C.collision ? C.collision.radius * S * 1.1 : 3.4); // a unit's ring fits its size; the command vehicles keep theirs
  return g;
}

/**
 * The gun's lift profile (design/asset-pipeline.md, the turret's free zone): for each of 72 bearings of the turret
 * on the hull, the lowest elevation (radians, over the hull) at which the barrel clears everything fixed to the hull
 * (the hull, its load, the modules mounted on it, drawn in code or from a model); positive where the gun must lift
 * over something, as real tanks lift the gun over the engine deck. Wheels, track and aerials (whips that bend) are
 * left out. Measured once on the model as it stands, with the barrel it has. u: the model's userData.
 */
function gunLift(u) {
  const N = 72, lift = new Float32Array(N).fill(-Math.PI / 2), hull = u.hull, tur = u.turret, gun = u.gun;
  if (!hull || !tur || !gun) return lift;
  const z0 = gun.position.z, rx = gun.rotation.x, ry = tur.rotation.y; gun.position.z = u.gunZ ?? z0; gun.rotation.x = 0; tur.rotation.y = 0;
  hull.updateMatrixWorld(true);
  const inv = new THREE.Matrix4().copy(hull.matrixWorld).invert(), toHull = p => p.applyMatrix4(inv);
  const T = toHull(tur.getWorldPosition(new THREE.Vector3())), Gp = toHull(gun.getWorldPosition(new THREE.Vector3()));
  const tip = toHull(gun.localToWorld(new THREE.Vector3(0, 0, u.muzzleZ || 1)));
  const pivD = Math.hypot(Gp.x - T.x, Gp.z - T.z), pivY = Gp.y, R = Math.hypot(tip.x - T.x, tip.z - T.z);
  const unit = 1 / new THREE.Vector3().setFromMatrixScale(hull.matrixWorld).x * new THREE.Vector3().setFromMatrixScale(gun.matrixWorld).x; // a gun-frame metre in hull units
  const rb = 0.1 * unit, m = 0.04 * unit;
  gun.position.z = z0; gun.rotation.x = rx; tur.rotation.y = ry;
  const skip = new Set(); tur.traverse(o => skip.add(o)); if (u.rig) for (const a of u.rig.ants) a.o.traverse(o => skip.add(o));
  const M = new THREE.Matrix4(), a = new THREE.Vector3(), b = new THREE.Vector3(), c = new THREE.Vector3(), q = new THREE.Vector3();
  const test = p => {
    const dx = p.x - T.x, dz = p.z - T.z, d = Math.hypot(dx, dz); if (d < pivD * 0.9 || d > R + rb + m) return;
    const bv = Math.atan2(dx, dz), w = Math.asin(Math.min(1, (rb + m) / Math.max(d, 1e-3)));
    for (let k = Math.floor((bv - w) / (2 * Math.PI) * N); k <= Math.ceil((bv + w) / (2 * Math.PI) * N); k++) {
      const bk = k * 2 * Math.PI / N, t = d * Math.cos(bv - bk) - pivD; if (t <= 0.05) continue;
      const i = ((k % N) + N) % N, need = Math.atan2(p.y + rb + m - pivY, t); if (need > lift[i]) lift[i] = need;
    }
  };
  hull.traverseVisible(o => { // what is shown only: an upgrade level not bought is hidden and never in the gun's way
    if (!o.isMesh || o.isInstancedMesh || o.userData.xray || o.userData.noXray || skip.has(o)) return;
    const P = o.geometry.attributes.position, I = o.geometry.index; if (!P) return;
    M.multiplyMatrices(inv, o.matrixWorld);
    const n = I ? I.count : P.count, at = j => I ? I.getX(j) : j;
    for (let j = 0; j + 2 < n; j += 3) { // each triangle: its corners, the middle of its edges, its centre
      a.fromBufferAttribute(P, at(j)).applyMatrix4(M); b.fromBufferAttribute(P, at(j + 1)).applyMatrix4(M); c.fromBufferAttribute(P, at(j + 2)).applyMatrix4(M);
      test(a); test(b); test(c); test(q.copy(a).add(b).multiplyScalar(0.5)); test(q.copy(b).add(c).multiplyScalar(0.5)); test(q.copy(a).add(c).multiplyScalar(0.5)); test(q.copy(a).add(b).add(c).multiplyScalar(1 / 3));
    }
  });
  return lift;
}
/** The lowest elevation the gun may take at turret bearing r (radians, on the hull): the lift profile and the depression limit. */
function gunLow(u, r) {
  const low = -tune.gun_depress * Math.PI / 180;
  if (!u.lift) return low;
  const N = u.lift.length, i = ((Math.round(r / (2 * Math.PI) * N) % N) + N) % N;
  return Math.max(low, u.lift[i]);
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

/**
 * A standard system's levels built in Blender on an asset vehicle g (design/vehicle-modules-v2.md, B): the parts
 * UPG.<sys>.n, shown up to level lv (the Radio: each level adds to the one before) or, with one, only level lv (the
 * Coassiale: each level replaces the gun, level 0 being the base one). Returns false when the model has no levels.
 */
function assetLevels(g, sys, lv, one) {
  const U = g.userData.rig && g.userData.rig.upg, pre = 'UPG.' + sys + '.';
  if (!U || !Object.keys(U).some(n => n.startsWith(pre))) return false;
  for (const n in U) if (n.startsWith(pre)) { const k = +n.slice(pre.length); U[n].visible = one ? k === lv : k >= 1 && k <= lv; }
  return true;
}

/**
 * The Cingoli e ruote level lv (0-3) on an asset vehicle g (design/vehicle-modules-v2.md, B): each level adds its
 * fixed parts (UPG.TRACKS.n) and swaps in its shapes, fitted by the build to this hull: 1 the wider track, 2 its
 * grousers, 3 the reinforced wheels and the spoked sprocket and idler. Returns false when the model has no levels.
 */
function assetTracks(g, lv) {
  const rig = g.userData.rig; if (!rig || !rig.upg['UPG.TRACKS.1']) return false;
  const P = rig.P, geo = n => P.geo[n] && P.geo[n].geo;
  for (let k = 1; k <= 3; k++) if (rig.upg['UPG.TRACKS.' + k]) rig.upg['UPG.TRACKS.' + k].visible = lv >= k;
  const shoe = geo(lv >= 2 ? 'KIT.SHOE2' : lv >= 1 ? 'KIT.SHOE1' : 'TRACK.SHOE') || geo('TRACK.SHOE');
  for (const im of rig.track) im.geometry = shoe;
  shoe.computeBoundingBox(); rig.th = Math.max(rig.R.thick / 2, -shoe.boundingBox.min.y, shoe.boundingBox.max.y);
  rig.dx = lv >= 1 ? rig.R.upDx || 0 : 0;
  const swap = (o, base, up) => { const m = o.children[0], G = lv >= 3 && geo(up); if (!m) return; if (!m.userData.baseGeo) m.userData.baseGeo = m.geometry; m.geometry = G || m.userData.baseGeo; };
  for (const w of rig.wheels) swap(w.o, 'WHEEL', 'KIT.WHEEL3');
  for (const s of rig.spr) swap(s.o, s.kind, 'KIT.' + s.kind + '3');
  rigLayTracks(rig);
  return true;
}

// ---- The rig (phase 7): the running gear, the track, the aerials, the blast -----------------------------------
/** One side's track (s 1 left, -1 right) as a closed line [z, y] round the sprocket, over the wheels, round the idler. */
function rigTrackPath(rig, s) {
  // the wheel at the front and the one at the back, whichever drives (the sprocket is at the front on some hulls, at the rear on others)
  const R = rig.R, t = rig.th || R.thick / 2, fwd = R.sprocket[0] >= R.idler[0];
  const [sz, sy, sr] = fwd ? R.sprocket : R.idler, [iz, iy, ir] = fwd ? R.idler : R.sprocket, rs = sr + t, ri = ir + t, pts = [];
  const ws = rig.wheels.filter(w => w.side === s).map(w => [w.o.position.z, w.o.position.y, w.r]).sort((a, b) => b[0] - a[0]);
  const top0 = sy + rs, top1 = iy + ri;
  pts.push([sz, top0]);
  for (const [z, y, r] of ws) { const line = top1 + (top0 - top1) * (z - iz) / (sz - iz); if (y + r + t > line) pts.push([z, y + r + t]); } // the top run, lifted by a wheel pushed up
  for (let k = 0; k <= 6; k++) { const a = Math.PI / 2 + k * Math.PI / 6; pts.push([iz + ri * Math.cos(a), iy + ri * Math.sin(a)]); } // round the idler
  const mids = rig.mids && rig.mids[s > 0 ? 0 : 1];
  for (let i = ws.length - 1; i >= 0; i--) { // under the wheels, on the ground; between two wheels it rides over a bump rather than through it
    const [z, y, r] = ws[i]; pts.push([z, y - r - t]);
    if (i > 0 && mids && mids[i]) { const n = ws[i - 1], y0 = y - r - t, y1 = n[1] - n[2] - t; for (const [f, g] of mids[i]) { const line = y0 + (y1 - y0) * f, gy = g + t; if (gy > line) pts.push([z + (n[0] - z) * f, gy]); } }
  }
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
    const N = rig.N[k], sp = tot / N, ph = ((rig.phase[k] % sp) + sp) % sp, im = rig.track[k], x = s * (rig.R.trackX + (rig.dx ? rig.R.upShift ?? rig.dx / 2 : 0)); // a wider track grows outward, or into the room under skirts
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
/**
 * Iteration 186 (the director: a rider "che si adatti perfettamente alla guida della moto" and throws the incendiary
 * bottle with his LEFT hand): the raider bike's rider, soldier_raider_rider, built and animated in the bike's own frame
 * (seat, grips, pegs), so he hangs on the hull as he is and leans with it. Riding by default; a bottle shows in his
 * left hand from when he pulls it off the bandolier until it leaves (the sim throws it then: molotovFire).
 */
function riderMount(hull) {
  const id = assetFor('soldier:raider_rider'); if (!assetReady(id)) return null;
  const g = makeAssetSoldier(id), u = g.userData; if (u.ring) { g.remove(u.ring); u.ring = null; }
  hull.add(g);
  const S = u.skin, hand = g.getObjectByName('hand.L'), bottle = new THREE.Group();
  const glass = new THREE.Mesh(new THREE.CylinderGeometry(0.03, 0.035, 0.2, 6), new THREE.MeshLambertMaterial({ color: 0xb48a33 }));
  const rag = new THREE.Mesh(new THREE.BoxGeometry(0.04, 0.07, 0.04), new THREE.MeshBasicMaterial({ color: 0xff7a20 })); rag.position.y = 0.13;
  bottle.add(glass, rag); bottle.position.y = 0.06; bottle.visible = false; if (hand) hand.add(bottle);
  soldierLayers(S, 'ride', 'ride', 0); S.mixer.update(0); // seated at once: a bike shown still (the units page) has him riding too
  return { g, S, bottle, throwT: null, end: 0, dead: false };
}
/** The rider each frame (rigUpdate): his LOD, the throw when the bike's throwT changes (timed so the bottle leaves the hand when the sim throws it), the fall when the bike dies. */
function riderUpdate(e, m, R) {
  const S = R.S, now = state.t || 0; let dt = S.t == null ? 0 : now - S.t; S.t = now; dt = Math.max(0, Math.min(0.25, dt));
  const cd = R3.camera.position.distanceTo(m.position), lod = Math.min(S.lods.length - 1, cd > tune.soldier_lod2 ? 2 : cd > tune.soldier_lod1 ? 1 : 0);
  if (lod !== S.lod) { S.lods[S.lod].visible = false; S.lods[lod].visible = true; S.lod = lod; }
  const D = tune.rider_throw_delay;
  if (!e.alive) { if (!R.dead) { R.dead = true; R.end = 0; soldierLayers(S, 'death_1', 'death_1', 0.1); } }
  else if (e.throwT != null && e.throwT !== R.throwT && S.K.clips.throw_l) {
    R.throwT = e.throwT; S.loName = S.upName = ''; soldierLayers(S, 'throw_l', 'throw_l', 0.1);
    const dur = S.K.clips.throw_l.lo.duration, rel = ((S.K.meta.throw_l || {}).release || 0.45) * dur, ts = D > 0.05 ? rel / D : 1;
    S.lo.timeScale = S.up.timeScale = ts; R.end = now + dur / ts;
  } else if (R.end && now > R.end) { R.end = 0; soldierLayers(S, 'ride', 'ride', 0.15); S.lo.timeScale = S.up.timeScale = 1; }
  const k = e.alive && R.throwT != null ? now - R.throwT : -1;
  R.bottle.visible = k > D * 0.3 && k < D;
  S.mixer.update(dt);
}
const _rv = new THREE.Vector3();
/** Each frame, after the model is placed (view.js syncModel): springs, spinning wheels, the track, the aerials. */
function rigUpdate(e, m, u) {
  const rig = u.rig, now = performance.now() / 1000, dt = rig.t ? Math.min(0.05, Math.max(0, now - rig.t)) : 0; rig.t = now;
  if (rig.rider) riderUpdate(e, m, rig.rider);
  if (!e.alive) { rigBlast(e, m, u, dt); return; }
  const S = tune.model_veh_scale, SW = S * (m.scale.x || 1), R = rig.R; // SW: hull units to world, with the figure scale a bike takes (figScale, js/view.js)
  let dF = 0, dH = 0;
  if (rig.px !== undefined) {
    dF = ((e.x - rig.px) * Math.sin(e.heading) + (e.z - rig.pz) * Math.cos(e.heading)) / SW;
    dH = Math.atan2(Math.sin(e.heading - rig.ph), Math.cos(e.heading - rig.ph));
    if (Math.abs(dF) > 3) dF = dH = 0; // a jump (a new map), not driving
  }
  rig.px = e.x; rig.pz = e.z; rig.ph = e.heading;
  const tx = R.trackX || 0, dist = [dF - dH * tx, dF + dH * tx]; // the left track (+x) slows in a left turn
  // the hull settles on its wheels: what each wheel needs to touch the ground (hull units), a plane through those needs
  // (lift, pitch, roll on top of the simulation's), and anything the travel cannot take lifts the whole hull
  u.hull.position.y = 0; m.updateMatrixWorld(true);
  const W = rig.susp, need = W.map(w => { _rv.copy(w.rest); u.hull.localToWorld(_rv); return (surfaceY(_rv.x, _rv.z) + (w.r + (w.track ? 2 * rig.th : 0)) * SW - _rv.y) / SW; }); // the track runs under a road wheel: its thickness too; a tyre sits on the ground
  const zm = W.reduce((a, w) => a + w.rest.z, 0) / W.length, nm = need.reduce((a, v) => a + v, 0) / W.length;
  let sb = 0, sbz = 0, sc = 0, scx = 0;
  W.forEach((w, i) => { const dz = w.rest.z - zm; sb += need[i] * dz; sbz += dz * dz; sc += need[i] * w.rest.x; scx += w.rest.x * w.rest.x; });
  const b = Math.max(-0.25, Math.min(0.25, sbz ? sb / sbz : 0)), c = Math.max(-0.25, Math.min(0.25, scx ? sc / scx : 0));
  let a = nm - b * zm; for (let i = 0; i < W.length; i++) a = Math.max(a, need[i] - b * W[i].rest.z - c * W[i].rest.x - R.travel);
  a = Math.max(-0.3, Math.min(0.8, a));
  const A = rig.adj || (rig.adj = { a, b, c }), ks = Math.min(1, dt * 12);
  A.a += (a - A.a) * ks; A.b += (b - A.b) * ks; A.c += (c - A.c) * ks;
  u.hull.position.y = A.a * S; u.hull.rotation.x -= Math.atan(A.b); u.hull.rotation.z += Math.atan(A.c);
  const ramp = rig.upg['UPG.RAMP.3'];
  if (ramp && ramp.visible && dt > 0) { // the APC's rear ramp (Vano truppe 3): down to the ground after a moment stopped, up as soon as it moves
    rig.still = Math.abs(dF) / dt < 0.3 && Math.abs(dH) / dt < 0.1 ? (rig.still || 0) + dt : 0;
    const want = rig.still > 1.2 ? -1.85 : 0;
    ramp.rotation.x += (want - ramp.rotation.x) * Math.min(1, dt * (want ? 1.5 : 4));
  }
  if (rig.bike && dt > 0) { // a bike leans into the turn (a left turn, dH > 0, rolls it to the left: rotation.z negative)
    const want = Math.max(-0.45, Math.min(0.45, -(dH / dt) * (dF / dt) * 0.05));
    rig.lean += (want - rig.lean) * Math.min(1, dt * 6); u.hull.rotation.z += rig.lean;
  }
  const k = Math.min(1, dt * 14);
  W.forEach((w, i) => { // each wheel takes the rest within its travel
    const tgt = Math.max(-R.travel, Math.min(R.travel, need[i] - A.a - A.b * w.rest.z - A.c * w.rest.x));
    w.off += (tgt - w.off) * k; w.o.position.y = w.rest.y + w.off;
    w.o.rotation.x += (w.track ? dist[w.side > 0 ? 0 : 1] : dF - dH * w.rest.x) / w.r; // a road wheel turns with its track; a tyre with the ground under its own side
  });
  if (rig.wb && Math.abs(dF) > 1e-4) { // the steering tyres point where the vehicle turns: the angle a wheelbase wb needs for the turn made
    const want = Math.max(-0.6, Math.min(0.6, Math.atan(rig.wb * dH / dF)));
    rig.steer += (want - rig.steer) * Math.min(1, dt * 8);
  } else if (dt > 0) rig.steer *= Math.max(0, 1 - dt * 2);
  for (const t of rig.tyres) if (t.steer) t.o.rotation.y = rig.steer;
  // the ground between two wheels, for the track's bottom run (rigTrackPath)
  m.updateMatrixWorld(true);
  rig.mids = [1, -1].map(s => {
    const ws = rig.wheels.filter(w => w.side === s).sort((p, q) => q.o.position.z - p.o.position.z), out = [];
    for (let i = 1; i < ws.length; i++) {
      out[i] = [0.25, 0.5, 0.75].map(f => { // three points across the gap: a 25 cm bump between two wheels is not missed
        const p = ws[i].o.position, q = ws[i - 1].o.position, y0 = p.y + (q.y - p.y) * f - R.wheelR;
        _rv.set(s * R.trackX, y0, p.z + (q.z - p.z) * f); u.hull.localToWorld(_rv);
        return [f, y0 + (surfaceY(_rv.x, _rv.z) - _rv.y) / S];
      });
    }
    return out;
  });
  for (const w of rig.spr) w.o.rotation.x += dist[w.side > 0 ? 0 : 1] / w.r;
  rig.phase[0] -= dist[0]; rig.phase[1] -= dist[1];
  if (rig.track.length) rigLayTracks(rig);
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
