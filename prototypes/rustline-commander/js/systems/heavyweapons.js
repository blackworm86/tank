// PROTOTYPE - NOT FOR PRODUCTION
// Question: guidare il carro, anticipare la torretta lenta e dirigere squadre fragili entro il raggio radio su un terreno che si sbriciola è divertente per un run da 15-20 minuti?
// Date: 2026-11-30
// Iteration 105: the four new main weapons (design/vehicle-modules-v2.md, section F), each fired its own way:
// the railgun charges while the trigger is held and bores in a straight line through what it meets; the laser is a
// beam that follows the turret, burns harder the longer it stays on one target and locks when it overheats; the
// howitzer drops a shell on any point the tank or a friend in radio reach sees, only standing still and never close;
// the rocket salvo: Shift held, each left click lays a mark and a right click takes the last back (iteration 109); letting Shift go ripples one rocket at each, then reloads an
// empty pod standing still. Every number is in config.js (rail_*, laser_*, how_*, salvo_*); the Arma principale's
// levels (lvl('gun')) add each weapon's own gain.
'use strict';

/** The weapon kinds this file fires (weaponStats(id).kind). */
const HEAVY_KINDS = new Set(['rail', 'laser', 'howitzer', 'salvo']);

/** True while the left button is held to fire the main weapon (not in a menu, the gun line known). */
function mainHeld() { return state.mode === 'tank' && !state.radio && MS.l && !shiftHeld() && !state.menu && !state.menuBlock && !!state.aimP; }
/** True when the hull is (nearly) standing still. */
function hullStill(tk) { return Math.abs(tk.speed) < 0.3; }
/** Raiders within r metres of the tank are alerted to it (the railgun's flash, a salvo's launch). */
function revealTank(tk, r) {
  for (const e of state.ents) if (e.alive && e.team === 1 && dist2(e, tk) < r * r) alertGroup(e.group, tk);
}
/** A straight beam drawn whole from a to b for life seconds (view.js draws tracers with beam set at full length). */
function beamFx(a, b, col, life, w, look) { state.tracers.push(Object.assign({ ax: a.x, ay: a.y, az: a.z, bx: b.x, by: b.y, bz: b.z, t: 0, life, col, beam: true, w }, look)); } // w: drawn as a thick glowing rod (js/view.js); look: its colours gc/hc/cc and width rw
/** The first raider whose body the point (x,y,z) is in, skipping those in skip. */
function unitAtPoint(x, y, z, skip) {
  for (const e of state.ents) {
    if (!e.alive || e === state.tank || e.inside || (skip && skip.has(e))) continue; // iteration 125: ours too
    if (e.veh) { if ((e.x - x) ** 2 + (e.z - z) ** 2 < e.rad * e.rad && y > e.y - 0.3 && y < e.y + 3) return e; }
    else if ((e.x - x) ** 2 + ((e.y + 0.9 - y) * 0.7) ** 2 + (e.z - z) ** 2 < 0.45) return e;
  }
  return null;
}
/** The unit direction from point a to point b. */
function dirTo(a, b) { const dx = b.x - a.x, dy = b.y - a.y, dz = b.z - a.z, L = Math.hypot(dx, dy, dz) || 1; return { x: dx / L, y: dy / L, z: dz / L }; }

/** One tick of the heavy weapon mounted: its trigger, charge, heat, salvo and reload. Called by updateTank. */
function updateHeavy(tk, S, dt) {
  const lv = lvl('gun'), held = mainHeld();
  if (S.wkind === 'rail') {
    const tCharge = tune.rail_charge * (lv >= 1 ? tune.rail_l1 : 1) * (!hullStill(tk) && lv < 3 ? tune.rail_charge_move : 1);
    if (held && tk.reload <= 0) {
      tk.charge = Math.min(1, (tk.charge || 0) + dt / tCharge);
      if (tk.charge >= 1) {
        tk.holdT = (tk.holdT || 0) + dt;
        if (tk.holdT > tune.rail_hold) { tk.charge = 0; tk.holdT = 0; tk.reload = S.reload * 0.5; say('Equipaggio', 'Condensatori surriscaldati: carica persa!', '#ff9a7a'); }
      }
    } else if (!held && (tk.charge || 0) > 0) {
      if (tk.charge >= tune.rail_min && state.mode === 'tank' && !state.menu && state.aimP) fireRail(tk, S, tk.charge);
      tk.charge = 0; tk.holdT = 0;
    }
  } else if (S.wkind === 'laser') {
    const tHeat = tune.laser_heat * (lv >= 1 ? tune.laser_l1 : 1);
    if (tk.lzLock && (tk.lzHeat || 0) <= tune.laser_unlock) tk.lzLock = false;
    if (held && !tk.lzLock) {
      tk.lzHeat = Math.min(1, (tk.lzHeat || 0) + dt / tHeat);
      fireLaser(tk, S, dt);
      if (tk.lzHeat >= 1) { tk.lzLock = true; say('Equipaggio', 'Laser surriscaldato: aspetta che si raffreddi.', '#ff9a7a'); }
    } else tk.lzHeat = Math.max(0, (tk.lzHeat || 0) - tune.laser_cool * dt);
  } else if (S.wkind === 'howitzer') {
    tk.howWhy = howBlocked(tk, S);
    if (held && tk.reload <= 0) {
      if (tk.howWhy) { if (state.t - (tk.howMsgT ?? -9) > 2) { tk.howMsgT = state.t; say('Equipaggio', howWhyText(tk.howWhy, S), '#e0a070'); } }
      else fireHowitzer(tk, S);
    }
  } else if (S.wkind === 'salvo') {
    const podMax = tune.salvo_pod + (lv >= 2 ? tune.salvo_pod2 : 0); // iteration 112: the second pod adds salvo_pod2
    if (tk.pod == null || tk.pod > podMax) tk.pod = podMax;
    tk.marks = tk.marks || []; tk.queue = tk.queue || [];
    const m = state.mouse3, mark = shiftHeld() && !state.armSys; // Shift held: the marking (a system armed takes Shift for itself)
    if (mark && !tk.queue.length) { // iteration 109: each left click lays a mark, a right click takes the last one back
      if (MS.lp && m) {
        MS.lp = false;
        const P = tankPivot(tk), d = Math.hypot(m.x - P.x, m.z - P.z);
        if (tk.pod <= 0) say('Equipaggio', 'Cassone vuoto: fermati per ricaricarlo.', '#e0a070');
        else if (tk.marks.length >= Math.min(podMax, tk.pod)) say('Equipaggio', 'Tutti i razzi hanno un bersaglio.', '#e0a070');
        else if (d < S.minRange) say('Equipaggio', 'Troppo vicino: i razzi non scendono sotto i ' + Math.round(S.minRange) + ' m.', '#e0a070');
        else {
          const k = Math.min(1, S.range / d), x = P.x + (m.x - P.x) * k, z = P.z + (m.z - P.z) * k; // past the range: at its edge
          const mk = { x, y: k < 1 ? Math.max(waterLevelAt(x, z), hAt(x, z)) : m.y, z, t: 0, life: 600, col: 0xffb040 };
          tk.marks.push(mk); state.marks.push(mk);
        }
      }
      if (MS.rp) { MS.rp = false; const mk = tk.marks.pop(); if (mk) mk.life = mk.t; }
    } else if (!mark && tk.marks.length) { // Shift let go: the salvo goes
      tk.queue = tk.marks; tk.marks = []; tk.qT = 0;
      for (const mk of tk.queue) mk.life = mk.t + 3;
      revealTank(tk, tune.salvo_reveal);
    }
    if (tk.queue.length) {
      tk.qT -= dt;
      while (tk.qT <= 0 && tk.queue.length && tk.pod > 0) { fireSalvoRocket(tk, S, tk.queue.shift()); tk.pod--; tk.qT += tune.salvo_ripple; }
      if (tk.pod <= 0) tk.queue = [];
    }
    if (tk.pod <= 0 && !tk.queue.length) { // an empty pod reloads whole, standing still
      if (hullStill(tk)) {
        tk.podT = (tk.podT || 0) + dt;
        if (tk.podT >= salvoReload()) { tk.pod = podMax; tk.podT = 0; say('Equipaggio', 'Cassone ricaricato.', '#9fe3a0'); }
      }
    } else tk.podT = 0;
  }
}
/** Seconds to reload an empty pod. */
function salvoReload() { return tune.salvo_reload * (lvl('gun') >= 1 ? tune.salvo_l1 : 1); }

// ---- Railgun -----------------------------------------------------------------------------------------------------
/**
 * The railgun's shot at charge c (0-1): a straight line from the muzzle toward the gun line's point, as far as the
 * charge throws it. Each unit on the line takes the full hit (any armour), each metre of solid it crosses (and each
 * vehicle) spends its bite, and it bores a tunnel through what it crosses. The flash alerts raiders near the tank.
 */
function fireRail(tk, S, c) {
  const a = state.aimP, M = tankMuzzle(tk, 1.2 + S.barrel), lv = lvl('gun');
  const R = tk.spread * a.dist * 0.5, ang = rng() * Math.PI * 2, rr = Math.sqrt(rng()) * R;
  const D = dirTo(M, { x: a.x + Math.cos(ang) * rr, y: a.y + 1.0, z: a.z + Math.sin(ang) * rr });
  const range = S.range * (0.5 + 0.5 * c);
  let power = tune.rail_pierce * (lv >= 2 ? tune.rail_l2 : 1) * c, end = range, lastBore = -9;
  const hit = new Set();
  for (let d = 1; d <= range; d += 0.5) {
    const x = M.x + D.x * d, y = M.y + D.y * d, z = M.z + D.z * d;
    if (x < 0 || z < 0 || x >= world.N || z >= world.N || y < -1) { end = d; break; }
    if (solidF(x, y, z)) {
      if (d - lastBore >= 0.9) { lastBore = d; blastVoxels(x, y, z, tune.rail_bore, { dtype: 'ap', dmg: S.dmg * c, pen: S.pen, vx: D.x, vy: D.y, vz: D.z }); }
      power -= 0.5;
    }
    let e;
    while ((e = unitAtPoint(x, y, z, hit))) {
      hit.add(e);
      dmgTo(e, S.dmg * c, 'shell', tk, { vx: D.x, vy: D.y, vz: D.z, dtype: 'ap', pen: S.pen });
      if (e.veh) power -= tune.rail_veh_cost;
    }
    if (power <= 0) { end = d; break; }
  }
  const B = { x: M.x + D.x * end, y: M.y + D.y * end, z: M.z + D.z * end };
  // iteration 110: an electric blue rod that fades over a second (the ionised trail) and arcs crackling along it
  beamFx(M, B, [0.55, 0.85, 1], 1.0, 1, { gc: 0x2a8cff, hc: 0x4fb8ff, cc: 0xeef8ff, rw: 0.8 });
  const L = Math.hypot(B.x - M.x, B.y - M.y, B.z - M.z), nA = Math.min(14, Math.ceil(L / 4));
  for (let i = 0; i < nA; i++) {
    let px = M.x + (B.x - M.x) * (i / nA), py = M.y + (B.y - M.y) * (i / nA), pz = M.z + (B.z - M.z) * (i / nA);
    for (let j = 0; j < 3; j++) {
      const f = (i + (j + 1) / 3) / nA, qx = M.x + (B.x - M.x) * f + (rng() - 0.5) * 0.9, qy = M.y + (B.y - M.y) * f + (rng() - 0.5) * 0.9, qz = M.z + (B.z - M.z) * f + (rng() - 0.5) * 0.9;
      state.tracers.push({ ax: px, ay: py, az: pz, bx: qx, by: qy, bz: qz, t: -rng() * 0.4, life: 0.18 + rng() * 0.2, col: [0.55, 0.8, 1], beam: true });
      px = qx; py = qy; pz = qz;
    }
  }
  state.fx.push({ kind: 'flash', x: M.x, y: M.y, z: M.z, t: 0, life: 0.18, s: 1.6, col: 0x8fd8ff });
  state.fx.push({ kind: 'flash', x: B.x, y: B.y, z: B.z, t: 0, life: 0.22, s: 1.2, col: 0x8fd8ff });
  tk.reload = S.reload; tk.recoil = 1; tk.spread += S.fireSpread; state.lastShot = state.t;
  sfx('cannon', tk.x, tk.z); cam.shake = Math.max(cam.shake, tune.shake * 0.8);
  revealTank(tk, tune.rail_reveal);
}

// ---- Laser -------------------------------------------------------------------------------------------------------
/** True when the line from a to b passes through smoke, an explosion's dust or a ground fire. */
function laserDimmed(a, b) {
  if (state.smokes && state.smokes.length && smokeBlocks(a, b)) return true;
  const dx = b.x - a.x, dz = b.z - a.z, L2 = dx * dx + dz * dz || 1;
  const near = (x, z, r) => { const t = Math.max(0, Math.min(1, ((x - a.x) * dx + (z - a.z) * dz) / L2)); return (a.x + dx * t - x) ** 2 + (a.z + dz * t - z) ** 2 < r * r; };
  for (const s of state.dusts || []) if (state.t < s.until && near(s.x, s.z, s.r)) return true;
  for (const f of state.fires || []) if (f.ground && state.t < f.until && near(f.x, f.z, 1.2)) return true;
  return false;
}
/** One tick of the laser: one beam (two side by side at level 3) along the gun line. */
function fireLaser(tk, S, dt) {
  const lv = lvl('gun'), M = tankMuzzle(tk, 1.2 + S.barrel), a = state.aimP;
  const D = dirTo(M, { x: a.x, y: a.y + 1.0, z: a.z }), lx = Math.cos(tk.turretYaw), lz = -Math.sin(tk.turretYaw);
  const offs = lv >= 3 ? [-tune.laser_twin / 2, tune.laser_twin / 2] : [0], share = offs.length > 1 ? 0.6 : 1;
  offs.forEach((o, i) => laserBeam(tk, S, { x: M.x + lx * o, y: M.y, z: M.z + lz * o }, D, dt, share, i));
  tk.lzT = state.t; state.lastShot = state.t;
  if (state.t - (tk.lzSfx ?? -9) > 0.45) { tk.lzSfx = state.t; sfx('sine', tk.x, tk.z); }
}
/**
 * One beam from M along D: it stops on the first unit or solid cell. A unit takes laser_dps, times a factor that grows
 * while the beam stays on it (laser_build, up to laser_build_max); a vehicle's armour against laser_pen times the same
 * factor. A cell held under the beam for laser_cut seconds is cut (rock and thick walls resist, VHARD); it lights fires.
 */
function laserBeam(tk, S, M, D, dt, share, slot) {
  const lv = lvl('gun');
  let end = S.range, tgt = null, solid = false;
  for (let d = 0.6; d <= S.range; d += 0.4) {
    const x = M.x + D.x * d, y = M.y + D.y * d, z = M.z + D.z * d;
    if (solidF(x, y, z)) { end = d; solid = true; break; }
    const e = unitAtPoint(x, y, z, null); if (e) { end = d; tgt = e; break; }
  }
  const B = { x: M.x + D.x * end, y: M.y + D.y * end, z: M.z + D.z * end };
  const dim = laserDimmed(M, B), att = dim ? Math.min(1, tune.laser_smoke * (lv >= 2 ? tune.laser_l2 : 1)) : 1;
  if (tgt) {
    const same = tgt._lzT != null && state.t - tgt._lzT < 0.2;
    tgt._lzK = same ? Math.min(tune.laser_build_max, (tgt._lzK || 1) + tune.laser_build * (lv >= 2 ? tune.laser_l2 : 1) * dt) : 1; tgt._lzT = state.t;
    const amt = S.dmg * tgt._lzK * dt * att * share;
    if (tgt.veh) dmgTo(tgt, amt, 'shell', tk, { x: M.x, z: M.z, dtype: 'heat', pen: S.pen * tgt._lzK * att });
    else dmgTo(tgt, amt, 'fire', tk, { dtype: 'fire' });
  } else if (solid) {
    const cx = B.x + D.x * 0.35, cy = B.y + D.y * 0.35, cz = B.z + D.z * 0.35, key = Math.floor(cx) + ',' + Math.floor(cy) + ',' + Math.floor(cz);
    const C = (tk.lzCut = tk.lzCut || []), c = C[slot] || (C[slot] = { key: '', t: 0 });
    if (c.key === key) c.t += dt * att; else { c.key = key; c.t = 0; }
    if (c.t >= tune.laser_cut) { c.t = 0; const rem = blastVoxels(cx, cy, cz, 0.6, { dtype: 'fire', dmg: 40, pen: S.pen }); spawnDebris(rem, cx, cy, cz, 4); }
  }
  if (state.t - (tk.lzIgn ?? -9) > tune.laser_ignite && (solid || tgt)) { tk.lzIgn = state.t; igniteArea(B.x, B.y, B.z, 0.9, tk); }
  beamFx(M, B, dim ? [0.6, 0.12, 0.06] : [1, 0.12, 0.04], 0.07, att);
  if (rng() < 0.7) state.fx.push({ kind: 'flash', x: B.x, y: B.y, z: B.z, t: 0, life: 0.1, s: (tgt ? 0.75 : 0.5) * att + 0.2, col: 0xff7040 });
  // sparks thrown back off what it burns: more off a unit, fewer off a wall
  const ns = (solid || tgt) ? Math.round(tune.laser_sparks * (tgt ? 1 : 0.5) * att + rng() * 0.6) : 0;
  for (let i = 0; i < ns; i++) { const a = rng() * 6.28, v = 2 + rng() * 5; state.fx.push({ kind: 'ember', x: B.x - D.x * 0.2, y: B.y, z: B.z - D.z * 0.2, t: 0, life: 0.25 + rng() * 0.4, s: 0.07 + rng() * 0.06, rise: 0.4 + rng() * 1.6, vx: Math.cos(a) * v - D.x * 3, vz: Math.sin(a) * v - D.z * 3 }); }
  if (rng() < 0.2) state.fx.push({ kind: 'smoke', x: B.x, y: B.y, z: B.z, t: 0, life: 0.9, s: 0.35, rise: 1.2, col: 0x4a3a30 });
}

// ---- Howitzer ----------------------------------------------------------------------------------------------------
/** What the crew says when the howitzer cannot fire (why: howBlocked's answer). */
function howWhyText(why, S) {
  return why === 'near' ? 'Troppo vicino: l\'obice non spara sotto i ' + Math.round(S.minRange) + ' m.' : why === 'far' ? 'Fuori gittata: al massimo ' + Math.round(S.range) + ' m.'
    : why === 'moving' ? 'Fermati: l\'obice spara solo in batteria.' : 'Nessuno vede quel punto: manda avanti una squadra in contatto radio.';
}
/** Why the howitzer cannot fire at the gun line's point now ('near', 'far', 'moving', 'blind'), or null. */
function howBlocked(tk, S) {
  const a = state.aimP; if (!a) return 'blind';
  const P = tankPivot(tk), d = Math.hypot(a.x - P.x, a.z - P.z);
  if (d < S.minRange) return 'near';
  if (d > S.range + 0.5) return 'far';
  if (!hullStill(tk)) return 'moving';
  if (!pointSeen(a.x, a.z)) return 'blind';
  return null;
}
/** True when the 2x2 cell at (x,z) is seen now by the tank or a friend in radio reach (js/systems/fog.js). */
function pointSeen(x, z) {
  if (!tune.fog) return true;
  const T = world.visT, G = world.visG; if (!T) return false;
  const ix = Math.floor(x), iz = Math.floor(z); if (!inMap(ix, iz)) return false;
  return T[(ix >> 1) + G * (iz >> 1)] === 1;
}
/** The howitzer's shot: a high arc of how_flight seconds onto the gun line's point, within how_scatter; the hull stays in battery. */
function fireHowitzer(tk, S) {
  const a = state.aimP, M = tankMuzzle(tk, 1.2 + S.barrel), sc = tune.how_scatter * (lvl('gun') >= 3 ? tune.how_l3 : 1);
  const ang = rng() * Math.PI * 2, rr = Math.sqrt(rng()) * sc, tx = a.x + Math.cos(ang) * rr, tz = a.z + Math.sin(ang) * rr;
  const ty = Math.max(waterLevelAt(tx, tz), hAt(tx, tz)), D = Math.max(1, Math.hypot(tx - M.x, tz - M.z));
  launch({ kind: 'mortar', team: 0, owner: tk, dmg: S.dmg, blast: S.blast, groundR: S.blast * 1.1, bldK: tune.how_bld, dtype: 'he', howitzer: true }, M.x, M.y, M.z, tx, ty, tz, D / tune.how_flight, tune.how_g);
  tk.reload = S.reload; tk.recoil = 1; tk.lockT = state.t + tune.how_lock; state.lastShot = state.t;
  muzzle(M.x, M.y, M.z, 2.4); sfx('cannon', tk.x, tk.z); cam.shake = Math.max(cam.shake, tune.shake);
}

// ---- Rocket salvo ------------------------------------------------------------------------------------------------
/**
 * One rocket of the salvo at mark mk, within salvo_scatter (at level 3 a mark laid on a vehicle makes a guided rocket
 * that steers to it, combat.js). The blast behind the pod hurts the tank's own soldiers standing there.
 */
/**
 * A salvo rocket's high arc to a point d metres away (iteration 113, design/vehicle-modules-v2.md: "Lanciamissili"):
 * it climbs steeply to a top salvo_loft of the distance (at least salvo_apex_min) and comes down almost straight on its
 * mark. speed: over the ground; g: the pull that brings it down there; T: seconds in flight.
 */
function salvoArc(d) {
  const H = Math.max(tune.salvo_apex_min, d * tune.salvo_loft), T = Math.max(0.6, d / tune.salvo_hspeed);
  return { speed: Math.max(0.5, d) / T, g: 8 * H / (T * T), T };
}
function fireSalvoRocket(tk, S, mk) {
  const M = tankMuzzle(tk, 1.2 + S.barrel);
  let home = null;
  if (lvl('gun') >= 3) for (const e of state.ents) if (e.alive && e.team === 1 && e.veh && (e.x - mk.x) ** 2 + (e.z - mk.z) ** 2 < 3.5 * 3.5) { home = e; break; }
  const sc = home ? 0 : tune.salvo_scatter, ang = rng() * Math.PI * 2, rr = Math.sqrt(rng()) * sc;
  const tx = (home ? home.x : mk.x) + Math.cos(ang) * rr, tz = (home ? home.z : mk.z) + Math.sin(ang) * rr, ty = Math.max(waterLevelAt(tx, tz), hAt(tx, tz));
  const arc = salvoArc(Math.hypot(tx - M.x, tz - M.z)); // iteration 113: a high arc, not a straight shot
  launch({ kind: 'rpg', salvo: true, team: 0, owner: tk, dmg: S.dmg, blast: S.blast, bldK: 1.2, dtype: 'he', home }, M.x, M.y, M.z, tx, ty, tz, arc.speed, arc.g);
  const by = tk.turretYaw + Math.PI; // the back-blast
  if (tune.friendly_fire) for (const e of state.ents) { // iteration 170: without friendly fire the back-blast hurts nobody of ours
    if (!e.alive || e.team !== 0 || e.veh || e.inside || e === tk) continue;
    const dx = e.x - tk.x, dz = e.z - tk.z, d = Math.hypot(dx, dz);
    if (d < tune.salvo_back && Math.abs(angDiff(by, Math.atan2(dx, dz))) < 0.9) dmgTo(e, tune.salvo_back_dmg, 'blast', null, { dtype: 'he', x: tk.x, z: tk.z });
  }
  state.fx.push({ kind: 'smoke', x: M.x - Math.sin(tk.turretYaw) * 2, y: M.y, z: M.z - Math.cos(tk.turretYaw) * 2, t: 0, life: 1.6, s: 1.4, rise: 1.5, col: 0xbdb3a6 });
  muzzle(M.x, M.y, M.z, 0.9); sfx('rpg', tk.x, tk.z); tk.recoil = 0.3; state.lastShot = state.t;
}

// ---- HUD and aim ---------------------------------------------------------------------------------------------------
/** The scatter circle's radius drawn at the aim point for a heavy weapon (null: the usual dispersion). */
function heavyAimR(S, tk, d) {
  if (S.wkind === 'laser') return 0.35;
  if (S.wkind === 'howitzer') return lvl('gun') >= 3 ? tune.how_scatter * tune.how_l3 : 0.9;
  if (S.wkind === 'salvo') return tune.salvo_scatter;
  if (S.wkind === 'rail') return Math.max(0.3, tk.spread * d * 0.5);
  return null;
}
/** The HUD line under the weapon's bar for a heavy weapon: [text, colour, bar 0-1 or null, bar colour]. */
function heavyHudLine(tk, S) {
  if (S.wkind === 'rail') return tk.reload > 0 ? ['Condensatori in ricarica', '#8fd8ff', null] : ['Carica (tieni premuto)', (tk.charge || 0) >= 1 ? '#ffffff' : '#8fd8ff', tk.charge || 0, (tk.holdT || 0) > tune.rail_hold * 0.6 ? '#ff7a5a' : '#8fd8ff'];
  if (S.wkind === 'laser') return [tk.lzLock ? 'LASER BLOCCATO' : 'Calore', tk.lzLock ? '#ff7a5a' : '#ffb070', tk.lzHeat || 0, tk.lzLock ? '#ff5a3a' : '#ff8a3a'];
  if (S.wkind === 'howitzer') {
    if (state.t < (tk.lockT || 0)) return ['In batteria', '#ffe08a', null];
    const w = tk.howWhy; return [w === 'near' ? 'Troppo vicino' : w === 'far' ? 'Fuori gittata' : w === 'moving' ? 'Fermati per sparare' : w === 'blind' ? 'Punto non visto' : 'Pronto: punto visto', w ? '#e0a070' : '#b6d77a', null];
  }
  if (S.wkind === 'salvo') {
    if (tk.pod <= 0) return [hullStill(tk) ? 'Ricarica cassone' : 'Fermati per ricaricare', '#e0a070', (tk.podT || 0) / salvoReload(), '#c9a35a'];
    return ['Razzi ' + tk.pod + (tk.marks && tk.marks.length ? ' · segnati ' + tk.marks.length : ''), '#ffe08a', null];
  }
  return null;
}
