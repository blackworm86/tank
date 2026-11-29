// PROTOTYPE - NOT FOR PRODUCTION
// Rustline Commander - trees.js (iteration 91): trees as obstacles, cover and fuel.
// A tree is a column ending in TREE voxels (js/world.js, plantTrees): two standing, one fallen (a stump and the trunk
// lying beside it, drawn by js/terrain.js). Here its state and its rules:
// - a standing tree stops every vehicle; the MBT (and heavy raider vehicles) push over the thin ones (young or dead);
//   the paths keep a cell clear of trunks, so a thick wood is no place for a vehicle;
// - its trunk is heavy cover for infantry; its leaves hide a soldier under it from a vehicle farther than tree_hide_dist;
// - HE (and HEAT) brings it down away from the blast; AP and FRAG chip it, tree_hits hits fell it; a fallen trunk is
//   light cover and a vehicle crushes it;
// - fire: a burning ground patch or an incendiary sets it alight; the crown burns tree_burn_s seconds, hurts who is
//   under it, smokes (a screen nobody sees through) and passes to the crowns within tree_fire_r; it ends charred,
//   light cover that no longer stops vehicles.
// world.tfire: 0 green, 1 burning, 2 charred; world.thit: hits taken; world.tfall: the fallen trunk's bearing (0-255).
'use strict';

function treeArrs() {
  const n = world.N * world.N;
  if (!world.tfire || world.tfire.length !== n) { world.tfire = new Uint8Array(n); world.thit = new Uint8Array(n); world.tfall = new Uint8Array(n); world.tfallSet = new Uint8Array(n); }
}
/** 2: a standing tree in column i, 1: a fallen one, 0: none. */
function treeAt(i) {
  const h = world.hmap[i]; if (h < 2 || world.vox[VH * i + h - 1] !== V.TREE) return 0;
  return world.vox[VH * i + h - 2] === V.TREE ? 2 : 1;
}
/** A thin tree (young or dead): what a heavy vehicle pushes over. The same hashes as the drawing (js/terrain.js). */
function treeThin(x, z) { return hash2(x, z, 821) >= BIOME().trees[1] || hash2(x, z, 822) < tune.tree_thin; }
/** True when column i holds a tree a vehicle cannot pass (heavy: one that pushes the thin ones over). */
function treeBlocks(i, heavy) {
  if (treeAt(i) !== 2) return false;
  treeArrs(); if (world.tfire[i] === 2) return false; // a charred trunk snaps under a hull
  return !heavy || !treeThin(i % world.N, (i / world.N) | 0);
}
/** A vehicle heavy enough to push the thin trees over: the MBT, the raiders' heavy vehicles. */
function vehHeavy(e) { return !!e && ((e.kind === 'tank' && state.hull === 'mbt') || !!(ENEMY[e.kind] && ENEMY[e.kind].heavy)); }
/** Cover from the tree in column i: 2 a green standing trunk, 1 a charred or fallen one, -1 no tree. */
function treeCover(i) {
  const t = treeAt(i); if (!t) return -1;
  treeArrs(); return t === 2 && world.tfire[i] !== 2 ? 2 : 1;
}
/** True when (x,z) is under a green crown (a standing tree within a cell). */
function underLeaves(x, z) {
  const ix = Math.floor(x), iz = Math.floor(z); treeArrs();
  for (let b = -1; b <= 1; b++) for (let a = -1; a <= 1; a++) {
    if (!inMap(ix + a, iz + b)) continue;
    const i = ix + a + world.N * (iz + b); if (treeAt(i) === 2 && world.tfire[i] !== 2 && (ix + a + 0.5 - x) ** 2 + (iz + b + 0.5 - z) ** 2 < 2.2) return true;
  }
  return false;
}
/** The leaves hide b from a: a soldier under a crown is not seen from a vehicle farther than tree_hide_dist. */
function leavesHide(a, b) {
  return !!a.veh && !b.veh && Math.hypot(a.x - b.x, a.z - b.z) > tune.tree_hide_dist && underLeaves(b.x, b.z);
}
/** Fells the tree in column (x,z): the crown comes off, the trunk lies along bearing yaw (radians). */
function treeFell(x, z, yaw) {
  const i = x + world.N * z; if (treeAt(i) !== 2) return false;
  treeArrs();
  const h = world.hmap[i]; world.vox[VH * i + h - 1] = 0;
  world.tfall[i] = Math.round(((yaw % 6.2832) + 6.2832) % 6.2832 / 6.2832 * 255); world.tfallSet[i] = 1;
  recomputeColumn(x, z); markDirty(x, z); TER.decorDirty = true;
  spawnDebris([x, h - 1, z, V.TREE], x + 0.5, h - 0.5, z + 0.5, 3);
  if (typeof sfx === 'function') sfx('crunch', x + 0.5, z + 0.5);
  return true;
}
/** A blast at (cx,cy,cz) of radius r and type dtype on the trees round it: HE fells, AP and FRAG chip, fire lights. */
function treeBlast(cx, cy, cz, r, dtype) {
  if (dtype === 'fire') return; // an incendiary's flames: igniteArea (js/fire.js)
  treeArrs();
  const R = Math.ceil(r + 0.5), N = world.N;
  for (let z = Math.floor(cz) - R; z <= Math.floor(cz) + R; z++) for (let x = Math.floor(cx) - R; x <= Math.floor(cx) + R; x++) {
    if (!inMap(x, z)) continue;
    const i = x + N * z; if (treeAt(i) !== 2) continue;
    const dx = x + 0.5 - cx, dz = z + 0.5 - cz, d = Math.hypot(dx, dz), g = world.groundRaw[i];
    if (d > r + 0.5 || cy > world.hmap[i] + 1.5 || cy < g - 1.5) continue;
    const yaw = d > 0.05 ? Math.atan2(dx, dz) : rng() * 6.28; // away from the blast
    if (dtype === 'ap' || dtype === 'frag') { if (++world.thit[i] >= tune.tree_hits) treeFell(x, z, yaw); }
    else treeFell(x, z, yaw);
  }
}
/** Sets the tree in column i alight (once). */
function treeIgnite(i, src) {
  treeArrs();
  if (treeAt(i) !== 2 || world.tfire[i]) return false;
  if (!state.fires) { state.fires = []; state.fireKeys = new Set(); }
  if (state.fires.length >= tune.fire_max) return false;
  const x = i % world.N, z = (i / world.N) | 0, g = world.groundRaw[i];
  world.tfire[i] = 1; TER.decorDirty = true;
  state.fireKeys.add('t' + i);
  state.fires.push({ ground: true, tree: i, x: x + 0.5, y: g + 2.6, z: z + 0.5, until: state.t + tune.tree_burn_s * (0.8 + rng() * 0.4), src, tick: rng() * 0.3, gen: 99, t0: state.t });
  if (tune.tree_smoke_r > 0) { // its smoke: a screen (loadout.js, smokeBlocks), one for a few crowns
    state.smokes = state.smokes || [];
    const near = state.smokes.some(s => state.t < s.until && (s.x - x) ** 2 + (s.z - z) ** 2 < (s.r * 0.8) ** 2);
    if (!near) state.smokes.push({ x: x + 0.5, z: z + 0.5, r: tune.tree_smoke_r, until: state.t + tune.tree_burn_s + 4 });
  }
  return true;
}
/** Every crown within r metres of (x,z) catches fire with probability p (an incendiary's reach). */
function treesIgniteNear(x, z, r, p, src) {
  const R = Math.ceil(r), N = world.N;
  for (let b = -R; b <= R; b++) for (let a = -R; a <= R; a++) {
    const ix = Math.floor(x) + a, iz = Math.floor(z) + b; if (!inMap(ix, iz)) continue;
    if ((ix + 0.5 - x) ** 2 + (iz + 0.5 - z) ** 2 <= r * r && rng() < p) treeIgnite(ix + N * iz, src);
  }
}
/** Each half second a burning crown (fire f): passes to the crowns near it, sets the ground under it alight. */
function treeFireTick(f) {
  treesIgniteNear(f.x, f.z, tune.tree_fire_r, tune.tree_fire_spread, f.src);
  if (rng() < 0.3) groundFire(f.x + (rng() - 0.5), f.z + (rng() - 0.5), f.src, 0);
}
/** A crown has burnt out: the tree stands charred. */
function treeBurntOut(f) {
  treeArrs(); world.tfire[f.tree] = 2; state.fireKeys.delete('t' + f.tree); TER.decorDirty = true;
}
