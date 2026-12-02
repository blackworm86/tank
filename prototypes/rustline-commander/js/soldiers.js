// PROTOTYPE - NOT FOR PRODUCTION
// Rustline Commander - soldiers.js: the soldiers built in Blender, in play (iteration 165; the director: "Modellali tutti
// e inseriscili nel prototipo"). Each kind with a model in the catalog (soldier:rifle, soldier:mg, ...; made by
// tools/asset-pipeline/soldier.py, the procedure in design/soldier-procedure.md) is drawn from it instead of the
// code-built figure of js/view.js makeSoldier.
//
// Per model, once: its skinned parts (one per material) merged into one mesh per LOD (BODY, BODY_LOD1, BODY_LOD2)
// with the colours in the vertices, and its clips split in two layers, the legs and the torso, as on the infantry bench
// (js/content/base/inflab.js). Per soldier: a copy of the skeleton, the three meshes bound to it (one shown, by the
// camera's distance), a mixer. What he plays comes from his state each frame: dead, moving (walk or run by his speed,
// crouched when stealthy), in cover, aiming at a target (the torso turned toward it while the legs walk), the shot laid
// over it when his weapon's cooldown restarts.
'use strict';

/** The game's soldier kinds and their models' roles. The radio man has no model yet: his code-built figure stays.
 *  Iteration 185: the raiders from their concepts (tools/asset-pipeline/soldiers/raider*.py); the rabble, the raider
 *  sniper and the mortar man keep their code-built figures until they have concepts. */
const SOLDIER_ROLE = { rifle: 'soldier:rifle', mg: 'soldier:mg', sniper: 'soldier:sniper', at: 'soldier:at', medic: 'soldier:medic',
  eng: 'soldier:engineer', scout: 'soldier:scout', recruit: 'soldier:recruit',
  r_rifle: 'soldier:raider', r_bomber: 'soldier:raider_bomb', r_flame: 'soldier:raider_flame', r_mg: 'soldier:raider_mg', r_rpg: 'soldier:raider_rpg',
  r_sniper: 'soldier:raider_sniper', r_mortar: 'soldier:raider_mortar', r_rabble: 'soldier:raider_rabble' }; // iteration 190
/** The torso's bones (three's names: glTF node names lose their dots): the upper layer. */
const SOLDIER_UPPER = new Set(['spine', 'chest', 'neck', 'head', 'upperarmL', 'upperarmR', 'forearmL', 'forearmR', 'handL', 'handR']);
/** Each model's shared pieces, by asset id (soldierKit). */
const SOLDIER_KIT = {};

/** The catalog's model for a soldier kind, or null (none, or the code-built figures chosen in config.js). */
function soldierAsset(kind) { return tune.soldier_models && SOLDIER_ROLE[kind] ? assetFor(SOLDIER_ROLE[kind]) : null; }

/** Skinned parts (one per material) merged into one geometry: positions, the material colours in the vertices, skin. */
function soldierMerge(parts, skel) {
  let nv = 0, ni = 0;
  for (const m of parts) { nv += m.geometry.attributes.position.count; ni += m.geometry.index ? m.geometry.index.count : m.geometry.attributes.position.count; }
  const pos = new Float32Array(nv * 3), col = new Float32Array(nv * 3), si = new Uint16Array(nv * 4), sw = new Float32Array(nv * 4), idx = new Uint32Array(ni);
  let v0 = 0, i0 = 0;
  for (const m of parts) {
    const g = m.geometry, P = g.attributes.position, SI = g.attributes.skinIndex, SW = g.attributes.skinWeight, c = m.material.color;
    const map = m.skeleton.bones.map(b => skel.bones.findIndex(x => x.name === b.name));
    for (let k = 0; k < P.count; k++) {
      const v = v0 + k; pos[v * 3] = P.getX(k); pos[v * 3 + 1] = P.getY(k); pos[v * 3 + 2] = P.getZ(k);
      col[v * 3] = c.r; col[v * 3 + 1] = c.g; col[v * 3 + 2] = c.b;
      for (let j = 0; j < 4; j++) { si[v * 4 + j] = Math.max(0, map[SI.getComponent(k, j)]); sw[v * 4 + j] = SW.getComponent(k, j); }
    }
    if (g.index) for (let k = 0; k < g.index.count; k++) idx[i0 + k] = g.index.getX(k) + v0;
    else for (let k = 0; k < P.count; k++) idx[i0 + k] = v0 + k;
    v0 += P.count; i0 += g.index ? g.index.count : P.count;
  }
  const G = new THREE.BufferGeometry();
  G.setAttribute('position', new THREE.BufferAttribute(pos, 3)); G.setAttribute('color', new THREE.BufferAttribute(col, 3));
  G.setAttribute('skinIndex', new THREE.Uint16BufferAttribute(si, 4)); G.setAttribute('skinWeight', new THREE.BufferAttribute(sw, 4));
  G.setIndex(new THREE.BufferAttribute(idx, 1)); G.computeVertexNormals(); G.computeBoundingSphere();
  return G;
}

/**
 * A model's shared pieces, worked out once: its bare skeleton (the scene without the meshes, to be copied per soldier),
 * one merged geometry per LOD with where it hangs and its bind matrix, the clips whole and in two layers, the shot as
 * an additive clip, the animations' numbers (the SOLDIER node's extras: loop, ground speed, hips_yaw).
 */
function soldierKit(id) {
  if (SOLDIER_KIT[id]) return SOLDIER_KIT[id];
  const bare = THREE_ADDONS.SkeletonUtils.clone(ASSETS.scene[id]); bare.updateMatrixWorld(true);
  const lodOf = o => { for (let a = o; a; a = a.parent) { const m = /^BODY(?:_LOD(\d))?$/.exec(a.name); if (m) return Math.min(2, +(m[1] || 0)); } return 0; };
  const parts = [[], [], []]; bare.traverse(o => { if (o.isSkinnedMesh) parts[lodOf(o)].push(o); });
  const skel = parts[0][0].skeleton;
  const lods = parts.map(list => {
    if (!list.length) return null;
    const p = list[0];
    return { geo: soldierMerge(list, skel), parent: p.parent.name, pos: p.position.clone(), quat: p.quaternion.clone(), scale: p.scale.clone(), bind: p.bindMatrix.clone() };
  });
  for (const list of parts) for (const p of list) p.parent.remove(p);
  const root = bare.getObjectByName('SOLDIER'), meta = JSON.parse((root && root.userData.anims) || '{}');
  const clips = {};
  for (const c of ASSETS.anims[id]) {
    const up = c.tracks.filter(t => SOLDIER_UPPER.has(t.name.split('.')[0])), lo = c.tracks.filter(t => !SOLDIER_UPPER.has(t.name.split('.')[0]));
    clips[c.name] = { up: new THREE.AnimationClip(c.name + '_up', c.duration, up), lo: new THREE.AnimationClip(c.name + '_lo', c.duration, lo) };
  }
  const fc = ASSETS.anims[id].find(c => c.name === 'fire');
  const fire = fc ? THREE.AnimationUtils.makeClipAdditive(fc.clone(), 0) : null;
  const mat = R3.soldierMat || (R3.soldierMat = new THREE.MeshLambertMaterial({ vertexColors: true, flatShading: true }));
  return (SOLDIER_KIT[id] = { bare, lods, boneNames: skel.bones.map(b => b.name), boneInv: skel.boneInverses.map(m => m.clone()), meta, clips, fire, mat });
}

/** A soldier drawn from model id: the skeleton copied, the three LOD meshes bound to it, a mixer; the selection ring. */
function makeAssetSoldier(id) {
  const K = soldierKit(id), g = new THREE.Group();
  const fig = THREE_ADDONS.SkeletonUtils.clone(K.bare); g.add(fig);
  const skel = new THREE.Skeleton(K.boneNames.map(n => fig.getObjectByName(n)), K.boneInv);
  const lods = K.lods.map(L => {
    if (!L) return null;
    const m = new THREE.SkinnedMesh(L.geo, K.mat); m.position.copy(L.pos); m.quaternion.copy(L.quat); m.scale.copy(L.scale);
    (fig.getObjectByName(L.parent) || fig).add(m); m.bind(skel, L.bind);
    m.castShadow = true; m.frustumCulled = false; m.visible = false; return m;
  }).filter(Boolean);
  lods[0].visible = true;
  const mixer = new THREE.AnimationMixer(fig);
  const S = { K, mixer, lods, lod: 0, t: null, acc: 0, frame: 0, lo: null, up: null, loName: '', upName: '', dead: false, cool: 0,
    fire: K.fire ? mixer.clipAction(K.fire) : null, spine: fig.getObjectByName('spine'), chest: fig.getObjectByName('chest') };
  if (S.fire) { S.fire.setLoop(THREE.LoopOnce, 1); S.fire.clampWhenFinished = false; }
  g.userData = { skin: S };
  selRing(g, 0.95);
  return g;
}

/** Plays clip lo on the legs and up on the torso, cross-fading from what played. */
function soldierLayers(S, lo, up, fade) {
  const swap = (key, name) => {
    if (S[key + 'Name'] === name || !S.K.clips[name]) return;
    const def = S.K.meta[name] || {}, a = S.mixer.clipAction(S.K.clips[name][key]);
    a.reset(); a.setLoop(def.loop ? THREE.LoopRepeat : THREE.LoopOnce, Infinity); a.clampWhenFinished = !def.loop;
    if (key === 'up' && S.loName === name && S.lo) a.time = S.lo.time; // the same clip on both layers runs in step
    a.play(); if (S[key] && S[key] !== a) { if (fade) { a.fadeIn(fade); S[key].fadeOut(fade); } else S[key].stop(); }
    S[key] = a; S[key + 'Name'] = name;
  };
  swap('lo', lo); swap('up', up);
}

/**
 * One frame of a soldier drawn from a model (view.js syncModel): the LOD by the camera's distance, the clips from his
 * state, the mixer stepped by the game's clock (a paused game stands still), the torso turned toward his target.
 */
function soldierAnimate(e, m, u) {
  const S = u.skin, now = state.t || 0;
  let dt = S.t == null ? 0 : now - S.t; S.t = now; dt = Math.max(0, Math.min(0.25, dt));
  const cd = R3.camera.position.distanceTo(m.position), lod = Math.min(S.lods.length - 1, cd > tune.soldier_lod2 ? 2 : cd > tune.soldier_lod1 ? 1 : 0);
  if (lod !== S.lod) { S.lods[S.lod].visible = false; S.lods[lod].visible = true; S.lod = lod; }
  const meta = S.K.meta, Hy = n => ((meta[n] && meta[n].hips_yaw) || 0) * Math.PI / 180, Hp = n => ((meta[n] && meta[n].hips_pitch) || 0) * Math.PI / 180;
  let tw = 0, el = 0, need = 0;
  if (!e.alive) {
    if (!S.dead) { S.dead = true; const n = 'death_' + ((e.id || 0) % 2 + 1); soldierLayers(S, n, n, 0.12); if (S.lo) S.lo.timeScale = 1; }
  } else {
    // iteration 170 (the director: "quando mirano girano il tronco come una trottola sui fianchi [...] non sembrano
    // prendere la mira"): the target held 1.5 s after it is lost between two shots, so the aim does not flicker to idle
    const t0 = e.target && e.target.alive ? e.target : null; if (t0) { S.tgt = t0; S.tgtT = now; }
    const t = t0 || (S.tgt && S.tgt.alive && now - S.tgtT < 1.5 ? S.tgt : null), climbing = e.climbH != null;
    const moving = !!e.moving && !e.rideOn && !e.garrison;
    const low = !!e.rideOn || (e.inCover && !moving) || (!e.team && !e.veh && !e.garrison && e.squad && gait(e) === 'stealth');
    const sp = moving ? unitSpeed(e) : 0, walk = (meta.walk && meta.walk.speed) || 1.25, run = (meta.run && meta.run.speed) || 3.4;
    let lo, up;
    if (climbing) lo = up = 'walk';
    else if (moving) lo = up = low ? 'crouch_walk' : sp > (walk + run) / 2 ? 'run' : 'walk';
    else if (low) lo = up = t && meta.crouch_aim ? 'crouch_aim' : 'crouch'; // iteration 170: kneeling, the rifle shouldered
    else lo = up = t ? 'aim' : 'idle';
    // with a target the torso aims whatever the legs do (he fires running too), if it can turn that far: past 100
    // degrees (the target behind him) he does not aim at all, rather than whip the torso from one side to the other
    if (t && !climbing && up !== 'aim' && !(low && !moving)) {
      need = angDiff(e.heading, angTo(e, t)) + Hy('aim') - Hy(lo);
      if (Math.abs(need) < (S.aimMv ? 1.75 : 1.5)) up = 'aim'; // a margin, so at the edge he does not flicker
    }
    S.aimMv = moving && up === 'aim';
    soldierLayers(S, lo, up, 0.22);
    // the legs' pace from his ground speed; the crouched clip is a long-strided jog at 3 m/s (iteration 167), so the
    // stealthy gait (2.8-4.3 m/s) plays it at 0.9-1.4 and the feet keep to the ground
    if (S.lo) S.lo.timeScale = moving && !climbing ? Math.max(0.5, Math.min(2.5, sp / ((meta[lo] && meta[lo].speed) || walk))) : 1;
    if (S.fire && e.cool > S.cool + 0.05 && t) S.fire.reset().play(); // the cooldown restarted: a shot
    S.cool = e.cool || 0;
    if (t && (up === 'aim' || up === 'crouch_aim')) {
      tw = Math.max(-1.75, Math.min(1.75, angDiff(e.heading, angTo(e, t)) + Hy(up) - Hy(lo)));
      const d = Math.max(1, Math.sqrt(dist2(e, t))); el = Math.max(-0.6, Math.min(0.6, Math.atan2((t.vy ?? t.y ?? 0) + chestH(t) - ((e.vy ?? e.y ?? 0) + (up === 'crouch_aim' ? 1.1 : 1.5)), d))) + (Hp(lo) - Hp(up)) * tune.soldier_tilt_lean; // the height to the target (from the muzzle's), and the legs' clip's pelvis lean (running) made up
    }
  }
  // the twist and the tilt eased toward what is wanted (soldier_twist_rate): no jump when the target or the gait changes
  const k = tune.soldier_twist_rate * dt, ease = (a, b) => a + Math.max(-k, Math.min(k, b - a));
  S.tw = ease(S.tw || 0, tw); S.el = ease(S.el || 0, el); tw = S.tw;
  S.acc += dt;
  if (S.lod >= 2 && (S.frame++ & 1)) return; // far away: every other frame
  // iteration 170: the twist is put on top of the clip, and three.js writes a bone only when the clip's value changes:
  // where it holds still (the spine in the aim) the twist was added again every frame and the torso spun like a top.
  // So the clean pose goes back before each step, and the twist is put on it afresh
  if (S.q0) { S.spine.quaternion.copy(S.q0[0]); S.chest.quaternion.copy(S.q0[1]); }
  S.mixer.update(S.acc); S.acc = 0;
  if (S.spine && S.chest) { S.q0 = S.q0 || [new THREE.Quaternion(), new THREE.Quaternion()]; S.q0[0].copy(S.spine.quaternion); S.q0[1].copy(S.chest.quaternion); }
  if ((tw || S.el) && S.spine && S.chest) { // the torso toward the target, the legs where they go; the chest tilted to its height
    const q = soldierAnimate.q || (soldierAnimate.q = new THREE.Quaternion()), Y = soldierAnimate.Y || (soldierAnimate.Y = new THREE.Vector3(0, 1, 0)), X = soldierAnimate.X || (soldierAnimate.X = new THREE.Vector3(1, 0, 0));
    q.setFromAxisAngle(Y, tw * 0.4); S.spine.quaternion.multiply(q); q.setFromAxisAngle(Y, tw * 0.6); S.chest.quaternion.multiply(q);
    if (S.el) { q.setFromAxisAngle(X, -S.el * tune.soldier_tilt_sign); S.chest.quaternion.multiply(q); }
  }
}
