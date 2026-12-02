// PROTOTYPE - NOT FOR PRODUCTION
// Question: guidare il carro, anticipare la torretta lenta e dirigere squadre fragili entro il raggio radio su un terreno che si sbriciola è divertente per un run da 15-20 minuti?
// Date: 2026-11-26
// The command tank: driving, the turret, the main gun. (split from sim.js: docs/architecture/rustline-modular-plan.md)
'use strict';

// ---- The command tank ------------------------------------------------------------------------------------
/**
 * The pace (iteration 58): the tank drives at the infantry's pace (march_speed) so the squads keep up; Caps Lock
 * switches to full speed and back (iteration 108: only Caps Lock; Shift is the multiple-target aim). Kept over the whole run.
 */
let tankFastPref = false;
function toggleTankPace() { tankFastPref = !tankFastPref; }
function tankFast() { return tankFastPref; }
/** True while Shift is held driving the tank: the aim of the weapons and systems that fire at several points (iteration 108). */
function shiftHeld() { return state.mode === 'tank' && !state.radio && !state.menu &&(down.has('ShiftLeft') || down.has('ShiftRight')); }
function tankFootprint(x, z, h, dense) {
  const s = Math.sin(h), c = Math.cos(h), out = [];
  // dense (the collision test): every 65-77 cm, so the corner of a wall never slips in between and wedges the hull (iteration 81)
  for (const lx of dense ? [-1.3, -0.65, 0, 0.65, 1.3] : [-1.3, 0, 1.3]) for (const lz of dense ? [-2.3, -1.53, -0.77, 0, 0.77, 1.53, 2.3] : [-2.3, 0, 2.3]) out.push({ x: x + c * lx + s * lz, z: z - s * lx + c * lz, lx, lz });
  return out;
}
/** Ground under a hull point: the smoothed relief (as drawn), or the top of something low and hard it drives onto. */
function rideH(x, z) {
  const ix = Math.floor(x), iz = Math.floor(z); if (!inMap(ix, iz)) return 99;
  const i = ix + world.N * iz, s = smoothH(x, z), top = world.hmap[i];
  return top > world.groundRaw[i] ? Math.max(s, top) : s;
}
/** The tank flattens what is soft in a column it drives into (trees, sandbags, junk, planks). */
function crushColumn(ix, iz, g, px, pz, tk) {
  const rem = [];
  for (let y = world.hmap[ix + world.N * iz] - 1; y >= g; y--) { if (world.fmark[vi(ix, y, iz)]) continue; const t = getV(ix, y, iz); if (SOFTV.has(t)) { setV(ix, y, iz, 0); rem.push(ix, y, iz, t); } else break; } // (a structure's soft cells: vehCrush, js/structs.js)
  if (rem.length) { recomputeColumn(ix, iz); spawnDebris(rem, px, tk.y + 1, pz, 3); sfx('crunch', px, pz); }
}
/**
 * Can the tank stand at (x,z,h)? The hull rides the smoothed relief, the same ground that is drawn:
 * a ramp never stops it; a cliff does, where a hull point would jump more than tank_step_max, and so does a
 * footprint steeper than tank_slope_span. Built
 * things stop it when they rise more than climb above the ground there; soft ones it crushes.
 * Returns the footprint or null.
 */
function tankFits(tk, x, z, h, climb) {
  const pts = tankFootprint(x, z, h, true), now = tankFootprint(tk.x, tk.z, tk.heading, true), N = world.N;
  let lo = 1e9, hi = -1e9, l0 = 1e9, h0 = -1e9;
  for (let k = 0; k < pts.length; k++) {
    const p = pts[k], ix = Math.floor(p.x), iz = Math.floor(p.z);
    if (!inMap(ix, iz) || deepWater(p.x, p.z)) return null;
    const i = ix + N * iz, g = world.groundRaw[i], s = smoothH(p.x, p.z);
    let top = world.hmap[i];
    if (top > g && top - s > 0.6) { // something built or grown stands here
      const t = world.vox[VH * i + top - 1];
      if (t === V.TREE && treeAt(i) === 2) { if (treeBlocks(i, vehHeavy(tk))) return null; treeFell(ix, iz, tk.heading); top = world.hmap[i]; } // a trunk stops it; a heavy hull pushes a thin one over (js/trees.js)
      if (SOFTV.has(t)) { if (world.fmark[VH * i + top - 1] === 1) structCrushColumn(ix, iz, g, top); crushColumn(ix, iz, g, p.x, p.z, tk); top = world.hmap[i]; } // (a pile on the fine grid too: js/structs.js)
      // hard: a wall when it rises past climb above where this point of the hull rides now (a bridge deck does not)
      // (measured from its own ground at least, as the paths do, hardNear: a 1 m stub is never a wall to them and one to the hull)
      if (top > g && top - Math.max(g, Math.min(rideH(now[k].x, now[k].z), tk.y + 3)) > climb) return null;
    }
    if (Math.abs(s - smoothH(now[k].x, now[k].z)) > tune.tank_step_max) return null; // a cliff wall, up or down: never driven (M1)
    const r = rideH(p.x, p.z), r0 = rideH(now[k].x, now[k].z);
    lo = Math.min(lo, r); hi = Math.max(hi, r); l0 = Math.min(l0, r0); h0 = Math.max(h0, r0);
  }
  // too steep (a cliff), unless no steeper than where the hull stands now
  if (hi - lo > tune.tank_slope_span && hi - lo > h0 - l0 + 0.01) return null;
  return pts;
}
function updateTank(dt) {
  const tk = state.tank, S = tankStats();
  if (!tk.alive) return;
  tk.maxhp = S.hp; if (tk.hp > S.hp) tk.hp = S.hp;
  const drive = state.mode !== 'cmd' && !state.rename; // in command mode WASD pans the map and the tank holds still
  const fwd = drive ? (down.has('KeyW') || down.has('ArrowUp') ? 1 : 0) - (down.has('KeyS') || down.has('ArrowDown') ? 1 : 0) : 0;
  const turn = drive ? (down.has('KeyA') || down.has('ArrowLeft') ? 1 : 0) - (down.has('KeyD') || down.has('ArrowRight') ? 1 : 0) : 0;
  const wet = shallow(tk.x, tk.z) ? 0.6 : 1;
  const target = state.t < (tk.lockT || 0) ? 0 : fwd > 0 ? (tankFast() ? S.speed : Math.min(S.speed, tune.march_speed)) * wet : fwd < 0 ? -S.reverse * wet : 0;
  const acc = S.accel * (Math.sign(target) !== Math.sign(tk.speed) && tk.speed !== 0 ? 2 : 1);
  tk.speed += Math.max(-acc * dt, Math.min(acc * dt, target - tk.speed));
  const prevHead = tk.heading, px0 = tk.x, pz0 = tk.z;
  if (turn) {
    const nh = tk.heading + turn * S.turn * Math.PI / 180 * dt * (fwd < 0 ? -1 : 1);
    if (tankFits(tk, tk.x, tk.z, nh, S.climb)) tk.heading = nh;
  }
  const hullTurn = Math.abs(angDiff(prevHead, tk.heading)) / dt;
  if (Math.abs(tk.speed) > 0.01) {
    const nx = tk.x + Math.sin(tk.heading) * tk.speed * dt, nz = tk.z + Math.cos(tk.heading) * tk.speed * dt;
    let pts = tankFits(tk, nx, nz, tk.heading, S.climb), bx = nx, bz = nz;
    if (pts && vehicleBlocked(tk, nx, nz)) pts = null;
    if (!pts) { // slide along the obstacle: the nearest bearing off the line of travel that fits
      const v = tk.speed * dt;
      for (const a of [0.3, -0.3, 0.65, -0.65, 1.0, -1.0, 1.35, -1.35]) {
        const k = Math.cos(a), mx = tk.x + Math.sin(tk.heading + a) * v * k, mz = tk.z + Math.cos(tk.heading + a) * v * k;
        const p2 = tankFits(tk, mx, mz, tk.heading, S.climb);
        if (p2 && !vehicleBlocked(tk, mx, mz)) { pts = p2; bx = mx; bz = mz; break; }
      }
      if (!pts) { // a caught corner: steer the hull a little off it and try again
        for (const sg of [1, -1]) {
          const nh = tk.heading + sg * tune.tank_glance * Math.PI / 180 * dt, mx = tk.x + Math.sin(nh) * tk.speed * dt * 0.6, mz = tk.z + Math.cos(nh) * tk.speed * dt * 0.6;
          const p2 = tankFits(tk, mx, mz, nh, S.climb);
          if (p2 && !vehicleBlocked(tk, mx, mz)) { pts = p2; bx = mx; bz = mz; tk.heading = nh; break; }
        }
      }
      tk.speed *= pts ? 0.92 : 0.6;
    }
    if (pts) { tk.x = bx; tk.z = bz; }
  }
  // wedged (the driver pushes, nothing moves or turns): slide the hull to the nearest pose that fits
  const tried = fwd || turn, still = Math.hypot(tk.x - px0, tk.z - pz0) < 0.002 && tk.heading === prevHead;
  tk.stuckT = tried && still ? (tk.stuckT || 0) + dt : 0;
  if (tk.stuckT > tune.tank_unstick_time) {
    tk.stuckT = 0;
    search: for (const r of [0.4, 0.8, 1.2, 1.7, 2.3, 3.0]) for (let k = 0; k < 16; k++) {
      const a = k / 16 * Math.PI * 2, nx = tk.x + Math.sin(a) * r, nz = tk.z + Math.cos(a) * r;
      for (const dh of [0, 0.3, -0.3, 0.7, -0.7]) {
        if (tankFits(tk, nx, nz, tk.heading + dh, S.climb + 1) && !vehicleBlocked(tk, nx, nz)) { tk.x = nx; tk.z = nz; tk.heading += dh; tk.speed = 0; break search; }
      }
    }
  }
  // ground, pitch and roll from the footprint
  const pts = tankFootprint(tk.x, tk.z, tk.heading);
  let sum = 0, front = 0, backH = 0, left = 0, right = 0;
  for (const p of pts) { const g = Math.min(rideH(p.x, p.z), tk.y + 3); sum += g; if (p.lz > 0) front += g; if (p.lz < 0) backH += g; if (p.lx < 0) right += g; if (p.lx > 0) left += g; }
  tk.y = Math.max(sum / pts.length, rideH(tk.x, tk.z) - 0.5);
  tk.vy += (tk.y - tk.vy) * Math.min(1, dt * 10);
  tk.pitch += (-(front - backH) / 3 / 4.6 - tk.pitch) * Math.min(1, dt * 8);
  tk.roll += ((left - right) / 3 / 2.6 - tk.roll) * Math.min(1, dt * 8);
  // crush infantry in the way
  crushUnder(tk, tk.speed);
  // the turret follows the mouse at its own speed: the hook
  // the turret sits on the hull: it turns with it, then traverses on its own toward the mouse
  tk.turretYaw += angDiff(tk.prevHd ?? tk.heading, tk.heading); tk.prevHd = tk.heading;
  const prevT = tk.turretYaw;
  const P = tankPivot(tk); // the turret turns about its own ring, off the hull's centre on some hulls
  if (state.radio) { /* iteration 182: the radio held, the gunner holds his bearing while the mouse gives orders */ }
  else if (state.mode === 'tank' && state.mouse3 && !state.menu) {
    const want = Math.atan2(state.mouse3.x - P.x, state.mouse3.z - P.z);
    tk.aimWant = want; // the bearing the turret is swinging to (the sight's traverse arc, hud.js)
    tk.turretYaw = turnToward(tk.turretYaw, want, S.turret * Math.PI / 180 * dt);
    tk.aligned = Math.abs(angDiff(tk.turretYaw, want)) < tune.aligned_deg * Math.PI / 180;
  } else { // command mode: gun back to the front, or onto the man the gunner fires the coax at (iteration 181, loadout.js)
    const ca = state.mode === 'cmd' && state.coaxAuto && state.coaxAuto.alive ? state.coaxAuto : null;
    tk.aligned = false; tk.turretYaw = turnToward(tk.turretYaw, ca ? Math.atan2(ca.x - P.x, ca.z - P.z) : tk.heading, S.turret * Math.PI / 180 * dt);
  }
  const tTurn = Math.abs(angDiff(prevT, tk.turretYaw)) / dt;
  // dispersion: grows with motion, closes while still
  const mv = Math.min(1, Math.abs(tk.speed) / Math.max(1, S.speed));
  const want = tune.spread_min * S.spread + tune.spread_move * S.moveSpread * mv * S.spread
    + tune.spread_turn * S.moveSpread * Math.min(1, hullTurn / (S.turn * Math.PI / 180)) + tune.spread_turn * 0.6 * Math.min(1, tTurn / (S.turret * Math.PI / 180));
  if (want > tk.spread) tk.spread += (want - tk.spread) * Math.min(1, dt * 6);
  else tk.spread += (want - tk.spread) * (1 - Math.exp(-dt / (tune.aim_time * S.aim)));
  tk.reload = Math.max(0, tk.reload - dt);
  tk.recoil = Math.max(0, tk.recoil - dt * 2.5);
  // where the gun points now, at the mouse's distance
  if (state.mouse3) {
    const m = state.mouse3, maxD = S.range || 150, minD = Math.max(5, S.minRange || 0); // iteration 106: each gun its own range; iteration 108: every kind, the 25 mm's bursts too
    const raw = Math.hypot(m.x - P.x, m.z - P.z), d = Math.max(minD, Math.min(maxD, raw));
    const ax = P.x + Math.sin(tk.turretYaw) * d, az = P.z + Math.cos(tk.turretYaw) * d;
    const ay = tk.aligned && Math.abs(raw - d) < 0.5 ? m.y : Math.max(waterLevelAt(ax, az), Math.min(hAt(ax, az), 60));
    state.aimP = { x: ax, y: ay, z: az, dist: d, out: raw > maxD + 0.5 || raw < minD - 0.5 }; // out: past the range, the shot falls at its end
    state.fireLine = lineOfFire(tk, S, state.aimP);
    // the coax (right click): the same bearing, as far as its range reaches, a straight line (fireTankMG)
    const sec = secWeapon(), d2 = Math.min(d, sec.range), bx = P.x + Math.sin(tk.turretYaw) * d2, bz = P.z + Math.cos(tk.turretYaw) * d2;
    state.aimS = { x: bx, y: d2 < d ? Math.max(waterLevelAt(bx, bz), hAt(bx, bz)) : ay, z: bz, dist: d2, short: d > sec.range };
    state.fireLine2 = lineOfFire(tk, S, state.aimS, true);
    // the gun's elevation: the angle the round leaves the muzzle at, reached at the gun's own speed
    const q = state.fireLine.pts, el = Math.atan2(q[1].y - q[0].y, Math.hypot(q[1].x - q[0].x, q[1].z - q[0].z));
    tk.gunElev = turnToward(tk.gunElev || 0, el, tune.gun_elev_speed * Math.PI / 180 * dt);
  }
  if (HEAVY_KINDS.has(S.wkind)) updateHeavy(tk, S, dt); // iteration 105: railgun, laser, howitzer, rocket salvo (js/systems/heavyweapons.js)
  else if (state.mode === 'tank' && !state.radio && MS.l && !shiftHeld() && !state.menu && !state.menuBlock && tk.reload <= 0 && state.aimP && !gunJamSay(tk)) { if (S.wkind === 'bullet') fireTankMG(tk, S); else if (S.wkind === 'flame') fireFlame(tk, S); else if (useRound()) fireCannon(tk, S); else tk.reload = 0.4; }
  if (S.wkind === 'flame' && state.t - (tk.flameT ?? -9) > tune.flamer_wait) state.fuel = Math.min(tune.flamer_fuel, (state.fuel ?? tune.flamer_fuel) + tune.flamer_regen * dt); // the flamethrower's fuel comes back
  tankSystems(tk, dt);
  // tutorial: the first moves
  if (state.tut === 0 && Math.hypot(tk.x - state.startPos.x, tk.z - state.startPos.z) > 6) {
    state.tut = 1; say('Radio', 'Il mouse punta il cannone, ma la torretta gira lenta. Da fermo il cerchio si stringe. Click sinistro: cannone (colpi contati). Click destro: arma secondaria.', '#9fe3a0');
  }
}
const _tv = new THREE.Vector3();
/** The turret ring's centre on the ground plane: from the drawn model when there is one, else the hull's centre. */
function tankPivot(tk) {
  const u = tk.model && tk.model.userData;
  if (u && u.turret && !u.tossed) { u.turret.getWorldPosition(_tv); return { x: _tv.x, z: _tv.z }; }
  return { x: tk.x, z: tk.z };
}
/**
 * The gun's muzzle in the world: the tip of the drawn barrel (it turns, rises and recoils with the model), or, with no
 * model yet, `off` metres ahead of the hull's centre at a fixed height.
 */
function tankMuzzle(tk, off) {
  const u = tk.model && tk.model.userData;
  if (u && u.gun && u.muzzleZ && !u.tossed) { u.gun.localToWorld(_tv.set(0, 0, u.muzzleZ)); return { x: _tv.x, y: _tv.y, z: _tv.z }; }
  return { x: tk.x + Math.sin(tk.turretYaw) * off, y: tk.vy + 1.95, z: tk.z + Math.cos(tk.turretYaw) * off };
}
/**
 * The coaxial gun's muzzles in the gun's own frame (iteration 126, the director: "i colpi della mitragliatrice
 * coassiale devono provenire dalla bocca (o bocche) della mitragliatrice, non dall'arma principale"): the front ends
 * of the visible UPG.COAX level's barrels, one point per barrel (the twin has two), read once from its geometry and
 * kept until the level or the gun's stretch changes. Null with no coaxial model.
 */
function coaxMuzzles(u) {
  const U = u.rig && u.rig.upg; if (!U) return null;
  let o = null, nm = ''; for (const n in U) if (n.startsWith('UPG.COAX.') && U[n].visible) { o = U[n]; nm = n; break; }
  if (!o) return null;
  const key = nm + ':' + u.gun.scale.z.toFixed(3);
  if (u.coaxMz && u.coaxMz.key === key) return u.coaxMz.pts;
  u.gun.updateMatrixWorld(true); o.updateMatrixWorld(true);
  const inv = new THREE.Matrix4().copy(u.gun.matrixWorld).invert(), v = new THREE.Vector3(), all = [];
  o.traverse(m => { const p = m.geometry && m.geometry.attributes.position; if (!p) return; for (let i = 0; i < p.count; i++) { v.fromBufferAttribute(p, i).applyMatrix4(m.matrixWorld).applyMatrix4(inv); all.push([v.x, v.y, v.z]); } });
  if (!all.length) return null;
  let zmax = -1e9; for (const p of all) zmax = Math.max(zmax, p[2]);
  const tip = all.filter(p => p[2] > zmax - 0.04), x0 = Math.min(...tip.map(p => p[0])), x1 = Math.max(...tip.map(p => p[0])), mid = (x0 + x1) / 2;
  const groups = x1 - x0 > 0.12 ? [tip.filter(p => p[0] < mid), tip.filter(p => p[0] >= mid)] : [tip]; // wider than one barrel: the twin's two (each a hollow ring)
  const pts = groups.map(g => { let x = 0, y = 0; for (const p of g) { x += p[0]; y += p[1]; } return { x: x / g.length, y: y / g.length, z: zmax + 0.02 }; });
  u.coaxMz = { key, pts }; return pts;
}
/** The coaxial gun's muzzle in the world for round k (the twin alternates its barrels); the main gun's with no model. */
function coaxMuzzle(tk, k) {
  const u = tk.model && tk.model.userData, P = u && u.gun && !u.tossed && coaxMuzzles(u);
  if (!P || !P.length) return tankMuzzle(tk, 2.2);
  const p = P[(k || 0) % P.length]; u.gun.localToWorld(_tv.set(p.x, p.y, p.z)); return { x: _tv.x, y: _tv.y, z: _tv.z };
}
/**
 * The path the round would take now (the gun's bearing, the mouse's distance): 33 points from the
 * muzzle along the shell's arc (straight for the machine gun), and the index of the first point
 * inside something solid (-1: a clear line). The HUD draws it red from there on.
 */
function lineOfFire(tk, S, a, asBullet) {
  const beam = !asBullet && (S.wkind === 'rail' || S.wkind === 'laser'), how = !asBullet && S.wkind === 'howitzer';
  const bullet = asBullet || S.wkind === 'bullet' || S.wkind === 'flame' || beam, { x: mx, y: my, z: mz } = asBullet ? coaxMuzzle(tk, 0) : tankMuzzle(tk, bullet && !beam ? 2.2 : 1.2 + S.barrel);
  const D = Math.max(0.5, Math.hypot(a.x - mx, a.z - mz)), arc = !asBullet && S.wkind === 'salvo' ? salvoArc(D) : null; // iteration 113: the salvo's high arc
  const g = how ? tune.how_g : arc ? arc.g : bullet ? 0 : S.shotG || tune.shell_gravity, T = how ? tune.how_flight : arc ? arc.T : D / (S.shotSpeed || tune.shell_speed);
  const ty = (bullet ? a.y + 0.6 : a.y), vy = (ty - my + 0.5 * g * T * T) / T;
  const pts = []; let block = -1;
  for (let k = 0; k <= 32; k++) {
    const t = T * k / 32, x = mx + (a.x - mx) * k / 32, z = mz + (a.z - mz) * k / 32, y = my + vy * t - 0.5 * g * t * t;
    pts.push({ x, y, z });
    if (block < 0 && k > 0 && k < 32 && (x - tk.x) ** 2 + (z - tk.z) ** 2 > 9 && solidF(x, y, z)) block = k;
  }
  if (block < 0) { // the stretch to the last point too: the round lands at the mouse unless something stands right before it
    const p = pts[31], q = pts[32];
    for (let s = 1; s < 4; s++) { const f = s / 4; if (solidF(p.x + (q.x - p.x) * f, p.y + (q.y - p.y) * f - 0.25, p.z + (q.z - p.z) * f)) { block = 32; break; } }
  }
  return { pts, block, T, curved: !bullet && g > 0 && (how || !!arc || g > (tune.shell_gravity || 14) * 1.5) }; // T: seconds of flight; curved: a lobbed round, its arc drawn by the sight
}
function vehicleBlocked(tk, x, z) {
  for (const e of state.ents) {
    if (e === tk || !e.alive || !e.veh) continue;
    const r = e.rad + tk.rad, dx = e.x - x, dz = e.z - z;
    if (dx * dx + dz * dz < r * r && dx * dx + dz * dz < (e.x - tk.x) ** 2 + (e.z - tk.z) ** 2) return true;
  }
  return false;
}
function fireCannon(tk, S) {
  const a = state.aimP, R = tk.spread * a.dist;
  // the scatter: an ellipse spread_long times longer along the shot than across it, the circle's area (the HUD draws it)
  const ang = rng() * Math.PI * 2, rr = Math.sqrt(rng()), k = Math.sqrt(tune.spread_long);
  const al = Math.cos(ang) * rr * R * k, ac = Math.sin(ang) * rr * R / k, sy = Math.sin(tk.turretYaw), cy = Math.cos(tk.turretYaw);
  const tx = a.x + sy * al + cy * ac, tz = a.z + cy * al - sy * ac;
  const ty = tk.aligned && rr < 1.2 ? a.y : Math.max(waterLevelAt(tx, tz), hAt(tx, tz));
  const { x: mx, y: my, z: mz } = tankMuzzle(tk, 1.2 + S.barrel);
  const dt = S.dtype || SHELLS[state.shell].dtype || state.shell; // a rocket launcher fires its own kind; a gun the round loaded (incendiary: fire)
  const own = S.dtype ? null : state.shell; // the round's reach on men, its crater and its strength on walls (iteration 74)
  launch({ kind: 'shell', wpn: state.weapon, team: 0, owner: tk, dmg: S.dmg, blast: S.blast * (own ? shellK(own, 'unit') : 1), groundR: own ? S.blast * shellK(own, 'ground') : undefined, bldK: own ? shellK(own, 'bld') : undefined, shell: state.shell, dtype: dt, pen: dt === 'ap' || dt === 'heat' ? S.pen : undefined, endD: Math.hypot(tx - mx, tz - mz) + tune.shell_overfly }, mx, my, mz, tx, ty, tz, S.shotSpeed || tune.shell_speed, S.shotG || tune.shell_gravity);
  tk.reload = S.reload; tk.recoil = state.weapon === 'c75' || state.weapon === 'c105' ? 1 : 0.35; tk.spread += S.fireSpread;
  bandNoise(tk.x, tk.z, 'gun'); // iteration 194: every band within ai_hear_gun hears it, at a point off by its error (bandai.js)
  state.lastShot = state.t;
  muzzle(mx, my, mz, 1.3); sfx('cannon', tk.x, tk.z); cam.shake = Math.max(cam.shake, tune.shake * 0.6);
  if (state.tut === 1) { state.tut = 2; say('Radio', 'Bel colpo. Spazio: modo comando, in pausa. Lì scegli una squadra (click o 1-4) e click destro: il menu degli ordini, che partono alla ripresa.', '#9fe3a0'); }
}
/**
 * The hull's machine gun: one round along the gun line into the dispersion circle. The first enemy
 * near the line that the gun can see is hit (cover makes it miss more); a miss chews soft cover.
 */
/**
 * How the coax looks at each of its levels (iteration 111, design/vehicle-modules-v2.md: "Coassiale"): every n-th round
 * a tracer (n), its colour, the glowing head's width (g, 0: a thin line only), the muzzle flash, spent cases thrown out.
 */
const COAX_LOOK = [
  { n: 3, col: [1, 0.55, 0.2], g: 0, fl: 0.2, brass: false }, // iteration 192: a tracer more often, so the coax's stream reads at a glance
  { n: 2, col: [1, 0.68, 0.28], g: 0, fl: 0.26, brass: false },
  { n: 2, col: [1, 0.8, 0.4], g: 0.05, fl: 0.32, brass: true },
  { n: 1, col: [1, 0.92, 0.55], g: 0.075, fl: 0.4, brass: true },
];
/** One coax round's effects: the flash, a tracer every few rounds (redder as the barrel heats), the case, the strike. */
function coaxFx(tk, mx, my, mz, sh, hitE) {
  const Lk = COAX_LOOK[Math.min(3, lvl('coax'))], heat = tk.heat || 0;
  tk.mgN = (tk.mgN || 0) + 1;
  state.fx.push({ kind: 'flash', x: mx, y: my, z: mz, t: 0, life: 0.05, s: Lk.fl * (0.8 + rng() * 0.4) });
  if (tk.mgN % Lk.n === 0) {
    const hk = Math.max(0, heat - 0.5) * 2, col = [Lk.col[0], Lk.col[1] * (1 - hk * 0.45), Lk.col[2] * (1 - hk * 0.7)];
    state.tracers.push({ ax: mx, ay: my, az: mz, bx: sh.x, by: sh.y, bz: sh.z, t: 0, life: tune.fx_tracer_life, col, g: Lk.g });
    if (state.tracers.length > 600) state.tracers.shift();
  }
  if (Lk.brass) { // a spent case thrown out of the turret's side, falling to the hull
    const sy = Math.sin(tk.turretYaw), cy = Math.cos(tk.turretYaw), v = 2 + rng() * 1.5, P = tankPivot(tk);
    state.fx.push({ kind: 'brass', x: P.x + cy * 0.6, y: tk.vy + 2.1, z: P.z - sy * 0.6, t: 0, life: 0.55, s: 0.05, vx: cy * v + (rng() - 0.5), vy: 2 + rng(), vz: -sy * v + (rng() - 0.5), gy: tk.vy + 1 });
  }
  const x = sh.x, y = sh.y, z = sh.z;
  if (inWater(x, y, z)) { if (rng() < 0.6) waterSplash(x, z, 0.1); return; }
  if (hitE && hitE.veh) { // on metal: two sparks
    for (let i = 0; i < 2; i++) { const a = rng() * 6.28, s = 2 + rng() * 3; state.fx.push({ kind: 'ember', x, y, z, t: 0, life: 0.2 + rng() * 0.2, s: 0.06, rise: 0.6 + rng(), vx: Math.cos(a) * s, vz: Math.sin(a) * s, col: 0xffe2a0 }); }
  } else if (hitE) { // a man: a little dust at his feet now and then
    if (rng() < 0.3) state.fx.push({ kind: 'smoke', x, y: hitE.y + 0.3, z, t: 0, life: 0.5, s: 0.2, rise: 0.4, col: 0xb8a582 });
  } else if (sh.hit) { // a wall: grey dust and chips
    state.fx.push({ kind: 'smoke', x, y, z, t: 0, life: 0.9, s: 0.42, rise: 0.4, col: 0x9a958c });
    if (rng() < 0.5) state.fx.push({ kind: 'spray', x, y, z, t: 0, life: 0.5, s: 0.07, vx: (rng() - 0.5) * 3, vy: 1.5 + rng() * 2, vz: (rng() - 0.5) * 3, col: 0x8a857c });
  } else { // the ground: a puff of dust and a clod kicked up
    const g = hAt(x, z);
    state.fx.push({ kind: 'smoke', x, y: g + 0.15, z, t: 0, life: 0.8 + rng() * 0.4, s: 0.38 + rng() * 0.25, rise: 0.6, col: 0xb59d78 });
    if (rng() < 0.6) state.fx.push({ kind: 'spray', x, y: g + 0.1, z, t: 0, life: 0.5, s: 0.13, vx: (rng() - 0.5) * 2, vy: 2 + rng() * 2, vz: (rng() - 0.5) * 2, col: 0x8f7a5a });
  }
}
function fireTankMG(tk, S, sec) {
  const W = sec || { dmg: S.dmg, range: S.range, heavy: false };
  const a = state.aimP, d = Math.min(a.dist, W.range), R = tk.spread * d + 0.25;
  const ang = rng() * Math.PI * 2, rr = Math.sqrt(rng()) * R;
  const P = tankPivot(tk), ex = P.x + Math.sin(tk.turretYaw) * d + Math.cos(ang) * rr, ez = P.z + Math.cos(tk.turretYaw) * d + Math.sin(ang) * rr;
  const ey = d < a.dist ? tk.vy + 1.6 : (tk.aligned ? a.y : hAt(ex, ez)) + 0.6;
  const { x: mx, y: my, z: mz } = sec ? coaxMuzzle(tk, tk.coaxK = (tk.coaxK || 0) + 1) : tankMuzzle(tk, 2.2); // iteration 126: the coax's own muzzle(s)
  const vx = ex - mx, vy = ey - my, vz = ez - mz, L2 = vx * vx + vy * vy + vz * vz || 1;
  let best = null, bt = 2;
  for (const e of state.ents) {
    if (!e.alive || e === tk || e.inside) continue; // iteration 125: our own soldiers in the burst are hit too
    const cy = e.y + chestH(e), t = ((e.x - mx) * vx + (cy - my) * vy + (e.z - mz) * vz) / L2;
    if (t < 0 || t > 1.08 || t >= bt) continue;
    const px = mx + vx * t, py = my + vy * t, pz = mz + vz * t, r = e.veh ? e.rad : 0.75;
    if ((px - e.x) ** 2 + (pz - e.z) ** 2 + ((py - cy) * 0.6) ** 2 > r * r) continue;
    if (!lineClear(mx, my, mz, e.x, cy, e.z)) continue;
    best = e; bt = t;
  }
  let hx = ex, hy = ey, hz = ez;
  if (best) {
    const cov = best.veh ? 0 : coverFrom(best, tk.x, tk.z), miss = cov === 2 ? 0.55 : cov === 1 ? 0.3 : 0;
    hx = best.x; hy = best.y + chestH(best); hz = best.z;
    if (rng() >= miss) dmgTo(best, W.dmg, W.heavy ? 'heavy' : 'bullet', tk);
    else if (rng() < tune.cover_chip) chipCover(best, tk);
  } else if (rng() < 0.25) { // a burst chews soft cover where it lands
    const ix = Math.floor(ex), iz = Math.floor(ez), g = hAt(ex, ez), v = getV(ix, g - 1, iz);
    if (SOFTV.has(v) && v !== V.TREE && !world.fmark[vi(ix, g - 1, iz)]) { setV(ix, g - 1, iz, 0); recomputeColumn(ix, iz); spawnDebris([ix, g - 1, iz, v], ix + 0.5, g - 0.5, iz + 0.5, 1); }
  }
  const sh = structShot(mx, my, mz, hx, hy, hz, W.heavy, best ? 0 : 1, null); // js/structs.js: a miss strikes the wall where it lands and chips it
  if (sec) coaxFx(tk, mx, my, mz, sh, best); else tracer(mx, my, mz, sh.x, sh.y, sh.z, [1, 0.9, 0.5]);
  supNear(sh.x, sh.z, 'mg', tk); bandNoise(tk.x, tk.z, 'mg'); // iteration 194: the burst pins whoever it passes near, and is heard
  if (sec) tk.spread += tune.spread_fire * 0.03; else { tk.reload = S.reload; tk.recoil = 0.25; tk.spread += S.fireSpread; }
  state.lastShot = state.t;
  sfx('mg', tk.x, tk.z);
  if (state.tut === 1) { state.tut = 2; say('Radio', 'Bel tiro. Spazio: modo comando, in pausa. Lì scegli una squadra (click o 1-4) e click destro per muoverla: partirà alla ripresa.', '#9fe3a0'); }
}
/** Sends a projectile on a ballistic arc from (x,y,z) to (tx,ty,tz). */
function launch(p, x, y, z, tx, ty, tz, speed, g) {
  const dx = tx - x, dz = tz - z, D = Math.max(0.5, Math.hypot(dx, dz)), t = D / speed;
  Object.assign(p, { x, y, z, ox: x, oz: z, vx: dx / t, vz: dz / t, vy: (ty - y + 0.5 * g * t * t) / t, g, life: t + 2 });
  // iteration 110: a shell from above (the howitzer, a mortar, a molotov) shows where it falls, a ring shrinking until it lands
  if ((p.kind === 'mortar' && !p.grenade && !p.smoke) || p.salvo) state.marks.push({ x: tx, y: ty, z: tz, t: 0, life: t, col: (p.team ?? p.owner?.team) === 1 ? 0xff2818 : 0xff7a10, r: /* iteration 192: the Horde's rounds ring red */ Math.max(1, (p.blast || 1) * 0.8) });
  if (!p.dtype) p.dtype = DTYPE_OF_KIND[p.kind] || 'he'; // js/damage.js
  state.proj.push(p);
}

/**
 * The flamethrower (iteration 75), each tick the trigger is held: a straight stream out to flamer_range or the first
 * solid cell; every raider in its cone burns (fire type, cover or not) and is pinned, where it ends the ground and what
 * burns there catch. It runs on fuel that comes back when it rests (state.fuel, seconds).
 */
function fireFlame(tk, S) {
  if (state.fuel == null) state.fuel = tune.flamer_fuel;
  if (state.fuel <= 0) { tk.reload = 0.3; return; }
  const dt = S.reload; state.fuel = Math.max(0, state.fuel - dt); tk.flameT = state.t; tk.reload = dt;
  const yaw = tk.turretYaw, sx = Math.sin(yaw), cz = Math.cos(yaw), my = tk.vy + 1.6;
  let L = S.range;
  for (let d = 2; d <= S.range; d += 0.5) if (solidF(tk.x + sx * d, my - d * 0.05, tk.z + cz * d)) { L = d; break; }
  const half = tune.flamer_cone * Math.PI / 180;
  for (const e of state.ents) {
    if (!e.alive || e === tk || e.inside) continue; // iteration 125: the flame burns whoever is in it
    const dx = e.x - tk.x, dz = e.z - tk.z, d = Math.hypot(dx, dz);
    if (d < 1 || d > L + (e.veh ? e.rad : 0.5)) continue;
    if (Math.abs(angDiff(yaw, Math.atan2(dx, dz))) > half + (e.veh ? e.rad / d : 0.4 / d)) continue;
    dmgTo(e, S.dmg * dt, 'fire', tk, { dtype: 'fire', x: tk.x, z: tk.z });
    if (!e.veh) e.supT = state.t + tune.suppress_time;
  }
  const ex = tk.x + sx * L, ez = tk.z + cz * L;
  if (state.t - (tk.igniteT ?? -9) > tune.flamer_ignite) { tk.igniteT = state.t; igniteArea(ex, hAt(ex, ez) + 0.5, ez, 1.6, tk); }
  const N0 = tankMuzzle(tk, 1.2); // the stream: burning liquid thrown in an arc (js/fxplus.js), a flicker at the nozzle
  napalmEmit(N0.x, N0.y, N0.z, yaw, L);
  if (rng() < 0.5) state.fx.push({ kind: 'flash', x: N0.x, y: N0.y, z: N0.z, t: 0, life: 0.12, s: 0.35, col: 0xff8a30 });
  if (rng() < 0.3) state.fx.push({ kind: 'smoke', x: ex, y: hAt(ex, ez) + 0.8, z: ez, t: 0, life: 1.4, s: 0.9, rise: 2, col: 0x3a2a20 });
}
