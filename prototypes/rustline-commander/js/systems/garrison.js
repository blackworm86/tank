// PROTOTYPE - NOT FOR PRODUCTION
// Question: guidare il carro, anticipare la torretta lenta e dirigere squadre fragili entro il raggio radio su un terreno che si sbriciola è divertente per un run da 15-20 minuti?
// Date: 2026-11-30
// Buildings held and stormed (iteration 118, design/vehicle-modules-v2.md: "Squadre, fase 4"). Soldiers inside a
// building, ours and theirs, move to the places on the side the enemy is, where they have a line of fire (the
// windows); they leave by the door when it burns or its walls give way under fire. Our infantry storms a building the
// enemy holds: a flashbang through the door (stunned, they cannot fire, their morale drops), then in; inside, the two
// sides fight at close quarters until one is gone.
'use strict';

/** The enemy of team `team` that matters for building b: the nearest one its side sees within bld_look metres, or null. */
function bldThreat(b, team) {
  const cx = b.x0 + b.w / 2, cz = b.z0 + b.d / 2;
  let best = null, bd = tune.bld_look ** 2;
  for (const o of state.ents) {
    if (!o.alive || o.team === team || o.inside || o.surr != null || buildingAt(o.x, o.z) === b) continue;
    if (o.team !== 0 && o.team !== 1) continue;
    const d = (o.x - cx) ** 2 + (o.z - cz) ** 2; if (d >= bd) continue;
    if (team === 0 ? !seenByTeam(o, 0) : !(o.revealed || seenByTeam(o, 1))) continue;
    bd = d; best = o;
  }
  return best;
}
/** How many fires burn in building b (its footprint, one metre round, up to its roof). */
function bldFires(b) {
  if (!state.fires || !state.fires.length) return 0;
  let n = 0;
  for (const f of state.fires) {
    const p = firePos(f);
    if (p.x < b.x0 - 1 || p.x > b.x0 + b.w + 1 || p.z < b.z0 - 1 || p.z > b.z0 + b.d + 1 || p.y < b.g - 1 || p.y > b.g + b.h + 2) continue;
    n++;
  }
  return n;
}
/**
 * The heights over building b's ground floor a man can stand at (iteration 132, the director: "abbastanza sopraelevata
 * da ottenere un vantaggio ma non troppo"): the ground floor, each storey whose slab is there (3 m apart), and the roof
 * when it is flat (a slab with nothing over it: no gable). Read from the voxels, so a fallen floor is gone; kept 5 s.
 */
function bldLevels(b) {
  if (b.levels && state.t - b.levelsT < 5) return b.levels;
  const out = [0];
  for (let y = 3; y <= b.h + 0.01; y += 3) {
    let ok = 0; for (const s of b.slots) if (bldStand(b, s, y)) ok++;
    if (ok >= b.slots.length * 0.3) out.push(y);
  }
  b.levels = out; b.levelsT = state.t; return out;
}
/** True when a man can stand at place s of building b, y over its ground floor: a slab under his feet, room over it. */
function bldStand(b, s, y) {
  return !y || (solidF(s.x, b.g + y - 0.2, s.z) && !solidF(s.x, b.g + y + 0.6, s.z) && !solidF(s.x, b.g + y + 1.4, s.z));
}
/**
 * How much soldier kind `kind` likes standing y metres up, t the enemy (or the point) he faces from (sx,sz): each trade
 * its height (hpref_*: the sniper as high as he can, the anti-tank a storey or two up over a hull's thin roof, the
 * machine gunner low for grazing fire), and never so high the enemy is under his feet (h_steep of the distance).
 */
function heightScore(kind, y, t, sx, sz) {
  const pref = tune['hpref_' + (kind === 'hmg' ? 'mg' : kind)] ?? tune.hpref_rifle;
  let sc = -Math.abs(y - pref) * tune.h_off;
  if (t) { const d = Math.hypot(t.x - sx, t.z - sz), top = d * tune.h_steep; if (y > top) sc -= (y - top) * tune.h_off * 2; }
  return sc;
}
/** The key of a place in a building: its spot and its height. */
function placeKey(s, y) { return s.x + ',' + s.z + ',' + (y || 0); }
/**
 * The best free place in b for soldier m facing t (iteration 132: a spot and a height, {s, y}; the floors and the roof
 * count): toward t, at the wall that faces it, with a line of fire from there, at his trade's height, not across the
 * house for a little better. used: the places already taken (default: everyone else in b).
 */
function bldSlotFor(b, m, t, used) {
  used = used || new Set(b.occ.filter(o => o !== m && o.alive && o.slotP).map(o => placeKey(o.slotP, o.floorY)));
  const Ls = bldLevels(b), cx = b.x0 + b.w / 2, cz = b.z0 + b.d / 2, R = Math.max(b.w, b.d) / 2;
  const dx = t ? t.x - cx : 0, dz = t ? t.z - cz : 0, L = Math.hypot(dx, dz) || 1;
  const cand = [];
  for (const s of b.slots) for (const y of Ls) {
    if (used.has(placeKey(s, y)) || !bldStand(b, s, y)) continue;
    let sc = heightScore(m.kind, y, t, s.x, s.z) - Math.hypot(s.x - m.x, s.z - m.z) * 0.15 - Math.abs(y - (m.floorY || 0)) * 0.05;
    if (t) sc += ((s.x - cx) * dx + (s.z - cz) * dz) / L / R * 3; // toward the enemy: at the wall that faces it
    else sc += ((((m.id || 0) * 7 + s.x * 13 + s.z * 31) % 17) / 17) * 0.5; // nobody to face: spread out
    cand.push({ s, y, sc });
  }
  if (!cand.length) return m.slotP ? { s: m.slotP, y: m.floorY || 0 } : { s: b.slots[0], y: 0 };
  cand.sort((a, b2) => b2.sc - a.sc);
  if (t) { // a window with a line of fire, looked for among the best half-dozen of each height only (an attic with no window loses to a floor with one)
    const seen = {};
    // iteration 170: a rocket man wants a window his rocket goes out of, not one he only sees from (blastLineClear)
    const rk = m.kind === 'at' || m.kind === 'r_rpg';
    for (const c of cand) {
      if ((seen[c.y] = (seen[c.y] || 0) + 1) > (rk ? 12 : 6)) continue;
      if (!lineClearPast(c.s.x, b.g + c.y + 1.5, c.s.z, t.x, (t.y ?? b.g) + chestH(t), t.z, b, null)) continue;
      c.sc += 4;
      if (rk) { const a = Math.atan2(t.x - c.s.x, t.z - c.s.z); if (blastLineClear(c.s.x + Math.sin(a) * 0.6, b.g + c.y + 1.3, c.s.z + Math.cos(a) * 0.6, t.x, (t.y ?? b.g) + chestH(t), t.z)) c.sc += tune.rocket_window; }
    }
    cand.sort((a, b2) => b2.sc - a.sc);
  }
  return cand[0];
}
/** Everyone in b leaves by the door; ours then get clear of the enemy into cover. why: what the radio says (ours). */
function bldAbandon(b, why) {
  const ms = b.occ.filter(m => m.alive && m.garrison === b), t0 = bldThreat(b, 0);
  const sqs = new Set();
  ms.forEach((m, i) => { exitBuilding(m, i); if (m.team === 0 && m.squad) sqs.add(m.squad); else if (m.team === 1) { m.roleT = -99; m.wantB = null; m.bldOutT = state.t; } });
  for (const sq of sqs) {
    const away = t0 ? Math.atan2(b.out.x - t0.x, b.out.z - t0.z) : 0, d = 7;
    say(sq.name, why, '#ffb070');
    orderMove(sq, b.out.x + Math.sin(away) * d, b.out.z + Math.cos(away) * d, 'cover', false, t0 ? Math.atan2(t0.x - b.out.x, t0.z - b.out.z) : null);
  }
}
/**
 * Each bld_tick seconds, every building with soldiers in it: burning, or its walls past bld_leave with the enemy firing on
 * it, they leave; otherwise each takes the best place against the enemy his side sees; the two sides inside fight.
 */
function garrisonStep(dt) {
  state.gsT = (state.gsT || 0) - dt; if (state.gsT > 0) return; state.gsT = tune.bld_tick;
  for (const b of world.buildings) {
    b.occ = b.occ.filter(m => m.alive && m.garrison === b); if (!b.occ.length) continue;
    const fires = bldFires(b);
    if (fires >= tune.bld_fire_leave) { bldAbandon(b, 'L\'edificio brucia! Fuori!'); for (const m of b.occ) moraleHit(m, tune.bld_fire_mor); continue; }
    const shot = b.occ.some(m => state.t - (m.shotT || -99) < 6), walls = buildingWalls(b);
    if (shot && walls < b.walls0 * tune.bld_leave) { bldAbandon(b, 'Non regge, crolla tutto! Fuori!'); continue; }
    const teams = new Set(b.occ.map(m => m.team));
    if (teams.size > 1) { closeQuarters(b); continue; } // a fight inside: no time for windows
    if (state.t - (b.reposT || -99) < tune.bld_repos) continue; b.reposT = state.t;
    const team = b.occ[0].team, t = bldThreat(b, team);
    for (const m of b.occ) { const p = bldSlotFor(b, m, bldAim(b, m, t)); if (p && (p.s !== m.slotP || p.y !== (m.floorY || 0))) { m.slotP = p.s; m.floorY = p.y; m.slotGo = { x: p.s.x, z: p.s.z }; } } // iteration 132: a floor or the roof too
  }
}
/** Close quarters (iteration 118): each soldier inside not stunned fires at an enemy inside; a stunned one is easier to hit. */
function closeQuarters(b) {
  const ms = b.occ.slice();
  for (const m of ms) {
    if (!m.alive || (m.stunT || 0) > state.t || m.surr != null) continue;
    const foes = ms.filter(o => o.alive && o.team !== m.team && o.surr == null); if (!foes.length) continue;
    const t = foes[Math.floor(rng() * foes.length)], p = tune.cqb_hit * ((t.stunT || 0) > state.t ? tune.cqb_stun_k : 1) * (m.team === 0 ? 1 + (m.rank || 0) * 0.1 : 1);
    muzzle(m.x, m.y + 1.4, m.z, 0.6); sfx('mg', m.x, m.z);
    if (rng() < p) dmgTo(t, tune.cqb_dmg, 'bullet', m, { x: m.x, z: m.z });
  }
  const left = b.occ.filter(m => m.alive && m.surr == null);
  if (new Set(left.map(m => m.team)).size === 1 && left[0] && left[0].team === 0 && left[0].squad) say(left[0].squad.name, 'Edificio ripulito!', '#9fe3a0');
}
/** A soldier inside walks across the floor to his new place (unitstep keeps him at the floor's height). */
function garrisonSlide(e, dt) {
  const g = e.slotGo; if (!g) return;
  const dx = g.x - e.x, dz = g.z - e.z, L = Math.hypot(dx, dz), st = tune.inf_speed * 0.8 * dt;
  if (L <= st) { e.x = g.x; e.z = g.z; e.slotGo = null; return; }
  e.x += dx / L * st; e.z += dz / L * st; e.heading = Math.atan2(dx, dz);
}

// ---- The storm: flashbang, then in ------------------------------------------------------------------------------
/** The enemies in building b, alive and not given up. */
function bldFoes(b, team = 0) { return b.occ.filter(m => m.alive && m.team !== team && m.garrison === b && m.surr == null); }
/** Assalta l'edificio: the squad's infantry goes to the door, throws a flashbang in, then storms in. */
function orderStorm(sq, b) {
  const ms = alive(sq).filter(m => !m.veh && !m.inside); if (!ms.length) return false;
  leaveBuilding(sq);
  sq.order = { t: 'storm', b, phase: 'go', t0: state.t }; sq.tick = 0;
  for (const m of ms) { setDest(m, b.out.x, b.out.z); m.face = null; m.pref = null; }
  const n = sq.flashes ?? tune.squad_flashes;
  say(sq.name, n > 0 ? 'Assaltiamo l\'edificio! Flashbang pronto.' : 'Assaltiamo l\'edificio! Niente flashbang: entriamo e basta.', '#ff8a6a');
  mark(b.door.x, b.door.z, 0xff6a4a);
  return true;
}
/** The storm order, each squad tick: to the door; a flashbang in; when it has gone off, everyone in; done when no enemy is left inside. */
function stormUpkeep(sq, ms) {
  const o = sq.order, b = o.b, inf = ms.filter(m => !m.veh && !m.inside && !m.rideOn);
  if (!inf.length) { sq.order = { t: 'hold' }; return; }
  if (b.ruined) { sq.order = { t: 'hold' }; say(sq.name, 'È crollato: niente da assaltare.', '#e0a070'); return; }
  if (state.t - o.t0 > tune.storm_time) { sq.order = { t: 'hold' }; say(sq.name, 'Non riusciamo a entrare, assalto annullato.', '#e0a070'); return; }
  const foes = bldFoes(b);
  if (!foes.length && o.phase !== 'go') {
    for (const m of inf) if (!m.garrison && Math.hypot(m.x - b.out.x, m.z - b.out.z) < 2.5) enterBuilding(m, b);
    sq.order = alive(sq).some(m => m.garrison === b) ? { t: 'garrisoned', b } : { t: 'hold' };
    say(sq.name, 'Edificio preso!', '#9fe3a0'); return;
  }
  const near = inf.filter(m => Math.hypot(m.x - b.out.x, m.z - b.out.z) < tune.flash_throw);
  if (o.phase === 'go') {
    for (const m of inf) if (!m.garrison && (!m.path || m.pi >= m.path.length || state.t - m.pathT > 3)) setDest(m, b.out.x, b.out.z);
    if (!near.length) return;
    const n = sq.flashes ?? tune.squad_flashes;
    if (n > 0 && foes.length) { const m = near[0]; sq.flashes = n - 1; throwFlash(m, b); o.phase = 'wait'; o.tf = state.t; }
    else { o.phase = 'in'; o.tf = state.t; }
    return;
  }
  if (o.phase === 'wait') { if (state.t - o.tf > tune.flash_fuse + 0.3) { o.phase = 'in'; say(sq.name, 'Dentro, dentro!', '#ff8a6a'); } return; }
  // in: through the door, whatever the room left (a storm may take one more than the house holds)
  for (const m of inf) {
    if (m.garrison === b) continue;
    if (Math.hypot(m.x - b.out.x, m.z - b.out.z) < 1.9 || Math.hypot(m.x - b.door.x, m.z - b.door.z) < 1.5) { enterBuilding(m, b); m.slotGo = null; continue; }
    if (!m.path || m.pi >= m.path.length || state.t - m.pathT > 2) setDest(m, b.out.x, b.out.z);
  }
}
/** Soldier m throws a flashbang through b's door: it goes off flash_fuse seconds later inside (flashAt). */
function throwFlash(m, b) {
  const tx = b.door.x + (b.x0 + b.w / 2 - b.door.x) * 0.5, tz = b.door.z + (b.z0 + b.d / 2 - b.door.z) * 0.5;
  floatText(m.x, m.y + 2.4, m.z, 'flashbang!', '#ffffff'); sfx('radio', m.x, m.z);
  state.flashes = state.flashes || [];
  state.flashes.push({ b, x: tx, z: tz, at: state.t + tune.flash_fuse, by: m });
}
/** The flashbangs whose fuse ran out go off. */
function flashStep() {
  if (!state.flashes || !state.flashes.length) return;
  for (let i = state.flashes.length - 1; i >= 0; i--) { const f = state.flashes[i]; if (state.t < f.at) continue; state.flashes.splice(i, 1); flashAt(f); }
}
/**
 * A flashbang goes off in building f.b: a white flash and a bang; every enemy inside (and any within flash_r outside) is
 * stunned for flash_time (no fire, pinned) and loses flash_mor morale.
 */
function flashAt(f) {
  const b = f.b, y = b.g + 1.2;
  state.fx.push({ kind: 'flash', x: f.x, y, z: f.z, t: 0, life: 0.35, s: 6 });
  for (let i = 0; i < 6; i++) state.fx.push({ kind: 'smoke', x: f.x + (rng() - 0.5) * 2, y: y + rng(), z: f.z + (rng() - 0.5) * 2, t: -i * 0.05, life: 2.2, s: 1.2, rise: 1.2, col: 0xe8e4dc });
  sfx('boomS', f.x, f.z); cam.shake = Math.max(cam.shake, tune.shake * 0.25);
  for (const e of state.ents) {
    if (!e.alive || e.team === 0 || e.veh || e.inside) continue;
    if (!(e.garrison === b || Math.hypot(e.x - f.x, e.z - f.z) < tune.flash_r)) continue;
    e.stunT = state.t + tune.flash_time; e.supT = Math.max(e.supT || 0, e.stunT); e.cool = Math.max(e.cool || 0, tune.flash_time);
    moraleHit(e, tune.flash_mor);
    floatText(e.x, e.y + 2.3, e.z, 'stordito', '#ffffff');
  }
}
on('playStep', dt => { garrisonStep(dt); flashStep(); });
