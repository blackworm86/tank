// PROTOTYPE - NOT FOR PRODUCTION
// Question: guidare il carro, anticipare la torretta lenta e dirigere squadre fragili entro il raggio radio su un terreno che si sbriciola è divertente per un run da 15-20 minuti?
// Date: 2026-11-26
// Damage, death and explosions, and the effects they leave. (split from sim.js: docs/architecture/rustline-modular-plan.md)
'use strict';

// ---- Damage, death, explosions ------------------------------------------------------------------------
const SIDE_NAME = { front: 'FRONTE', side: 'FIANCO', rear: 'RETRO', top: 'TETTO' };
/**
 * Which face of a vehicle a hit lands on: 'front', 'side', 'rear' or 'top'. hit carries the round's
 * velocity (vx,vy,vz), a blast point (x,z), or top for a falling mortar round; else the shooter's
 * position decides.
 */
function armorSide(e, hit, src) {
  if (hit && hit.top) return 'top';
  if (hit && hit.vx !== undefined && hit.vy < 0 && -hit.vy > 0.9 * Math.hypot(hit.vx, hit.vz)) return 'top';
  let ax, az;
  if (hit && hit.vx !== undefined) { ax = -hit.vx; az = -hit.vz; }
  else if (hit && hit.x !== undefined) { ax = hit.x - e.x; az = hit.z - e.z; }
  else if (src) { ax = src.x - e.x; az = src.z - e.z; }
  else return 'side';
  const rel = Math.abs(angDiff(e.heading, Math.atan2(ax, az)));
  return rel < tune.armor_front_arc * Math.PI / 180 ? 'front' : rel > Math.PI - tune.armor_rear_arc * Math.PI / 180 ? 'rear' : 'side';
}
function dmgTo(e, amt, kind, src, hit) {
  if (!e.alive) return;
  if (!tune.friendly_fire && src && src.team === e.team) return; // iteration 170: no friendly fire (his own side, himself included)
  if (e.kind === 'tank' && state.god) return;
  const D = dmgProfile(kind, hit); // js/damage.js: its type and penetration
  let res = 'full', side = null;
  if (e.kind === 'tank') { // the command tank keeps its own armour: sides, the standard armour, advanced systems
    if (kind === 'bullet' || kind === 'heavy') amt *= kind === 'heavy' ? 0.3 : tune.small_arms_vs_tank;
    if (kind !== 'crush' && kind !== 'drown') {
      side = armorSide(e, hit, src);
      amt *= tune['armor_' + side] * tankModDmg(side, kind, src) * armorTake(side); // modules.js: the standard armour's level
      if (kind !== 'bullet' && kind !== 'heavy') { e.lastHit = { side, t: state.t }; floatText(e.x, e.y + 4.2, e.z, SIDE_NAME[side] + ' x' + tune['armor_' + side].toFixed(1), side === 'front' ? '#c8c8c8' : side === 'side' ? '#ffd36a' : '#ff8a4a'); }
    }
  } else if (e.veh && D.dtype) { // any other vehicle: the round's penetration against the face's thickness
    side = armorSide(e, hit, src);
    const A = armourHit(e, D, side); res = A.res;
    amt *= dtypeK(D.dtype, true) * A.k;
    if (!D.splash && D.dtype !== 'bullet') e.lastHit = { side, t: state.t };
  } else if (D.dtype) amt *= dtypeK(D.dtype, false); // a soldier: how much of that type counts
  if (e.veh && src && !D.splash && kind !== 'blast' && kind !== 'crush' && kind !== 'drown' && typeof hullDown === 'function' && hullDown(e, src)) { // iteration 152: only the turret shows over the crest (hulldown.js)
    amt *= tune.hd_taken; if (state.t - (e.hdShownT || -99) > 2) { e.hdShownT = state.t; floatText(e.x, e.y + 5.2, e.z, 'scafo coperto', '#9fd0ff'); }
  }
  if (e.kind === 'tank' && kind !== 'bullet' && kind !== 'heavy') amt *= 1 - Math.min(0.9, tankStats().armor);
  if (e.kind === 'tank') amt *= tankStats().hullArmor;
  if (kind === 'blast' && ENEMY[e.kind] && ENEMY[e.kind].blastK) amt *= ENEMY[e.kind].blastK;
  if (e.team === 0 && !e.veh) amt *= modOf(e).taken;
  amt *= formTakenK(e, src); // iteration 68: a line hit on its flank
  if (e.garrison && !e.veh && kind !== 'blast') amt *= tune.bld_taken; // iteration 65: walls around him take part of it
  if (e.kind === 'tank') { state.hurtT = state.t; cam.shake = Math.max(cam.shake, tune.shake * Math.min(1.6, amt / 30)); }
  e.hp -= amt;
  if (!e.veh && e.maxhp) moraleHit(e, amt / e.maxhp * tune.mor_hit); // morale.js (iteration 117)
  dmgNumber(e, amt, D, res, side, src); // js/damage.js
  if (res === 'ricochet' && e.veh) ricochetFx(e); // iteration 110: a spark that glances off
  if (src && src.team !== e.team) { e.shotBy = src; e.shotT = state.t; e.revealed = true; if (!e.team && e.squad) e.squad.attackedT = state.t; } // (a friend's round is no enemy to answer, iteration 125)
  if (lurking(e)) springAmbush(e.squad);
  if (e.team === 1 && src && src.team === 0) { alertGroup(e.group, src); giveXp(src, tune.xp_hit * xpFactor(src, e)); }
  if (e.team === 0 && e.squad && src && src.team === 1 && state.t - (e.squad.fireMsgT || -99) > 12) { e.squad.fireMsgT = state.t; say(e.squad.name, 'Siamo sotto fuoco!', '#ff9a7a'); }
  if (e.hp <= 0 && !medicSave(e, kind)) kill(e, src, kind);
}
function kill(e, src, kind) {
  if (e.carry) dropCarry(e); // what he carried stays where he fell (iteration 71)
  e.alive = false; e.hp = 0; e.deathT = state.t; e.path = null; e.moving = false; e.selected = false;
  emit('kill', e, src, kind); // enemies.js: a bomber's charge, a fuel depot going up
  moraleDeath(e); // morale.js (iteration 117): his comrades lose heart
  if (e.veh) {
    blastFx(e.x, e.y + 1.2, e.z, 2.2);
    for (let i = 0; i < 6; i++) state.fx.push({ kind: 'smoke', x: e.x + (rng() - 0.5) * 2, y: e.y + 2, z: e.z + (rng() - 0.5) * 2, t: -i * 0.4, life: 3.5, s: 1.4, rise: 7, col: 0x2e2824 });
    sfx('boom', e.x, e.z);
    if (e.team === 1) {
      state.pickups.push({ x: e.x, z: e.z, value: tune.scrap_vehicle, taken: false });
      dropAmmo(e.x + 1.5, e.z + 1, 3, tune.ammo_drop_veh);
      dropLoot(e.x - 1.5, e.z - 1, ENEMY[e.kind] && ENEMY[e.kind].loot ? ENEMY[e.kind].loot() : tune.loot_technical);
    }
  }
  if (e.team === 1) {
    state.kills++;
    const D = ENEMY[e.kind];
    if (D && D.tally) state[D.tally] = (state[D.tally] || 0) + 1; // a counter an achievement reads
    if (kind === 'crush') state.crushes = (state.crushes || 0) + 1;
    if (src && src.team === 0) giveXp(src, killXp(src, e)); // jobs.js: the enemy's strength, less for those far above it
    if (!e.veh) { state.scrap += tune.scrap_infantry; floatText(e.x, e.y + 2.2, e.z, '+' + tune.scrap_infantry, '#ffd36a'); }
    if (D && D.deathSay && !e.dev) say('Radio', D.deathSay, '#9fe3a0');
  } else if (e.kind === 'tank') {
    state.result = 'lose'; state.endT = state.t + 3;
    say('Radio', 'Il carro comando è distrutto...', '#ff7a6a');
  } else if (e.squad) {
    const sq = e.squad; // he stays on the card, crossed out, till pruneFallen takes him off (squads.js)
    say(sq.name, alive(sq).length ? (kind === 'drown' ? 'Uomo in acqua, l\'abbiamo perso!' : (e.name ? e.name + (e.fem ? ' è caduta!' : ' è caduto!') : 'Uomo a terra!')) : 'Squadra annientata.', '#ff7a6a');
    if (!alive(sq).length) sq.selected = false;
  }
}
/** A shell, rocket or mortar round goes off: voxels fly, units in the radius are hurt. */
function explode(p, x, y, z, direct) {
  if (p.smoke) { smokeAt(x, z, p.smokeR, p.smokeT); return; } // a smoke grenade (iteration 71); the tank's is bigger (iteration 108)
  const gr = p.groundR ?? p.blast; // the main gun's rounds dig their own crater (iteration 74): fragmentation scarcely scratches
  const removed = gr > 0.05 ? blastVoxels(x, y, z, gr, { dtype: p.dtype, dmg: p.dmg * (p.bldK ?? 1), pen: p.pen, vx: p.vx, vy: p.vy, vz: p.vz }) : [];
  const wet = inWater(x, y, z); // js/fxplus.js: a column of spray where the water takes it
  if (wet) waterSplash(x, z, Math.max(0.4, Math.min(2.5, p.blast / 1.8)));
  spawnDebris(removed, x, y, z, 40);
  if (!wet || y > waterLevelAt(x, z) + 0.2) { blastFx(x, y, z, p.blast); impactFx(p, x, y, z); }
  if (p.blast >= 1) { state.dusts = (state.dusts || []).filter(s => state.t < s.until); state.dusts.push({ x, z, r: p.blast * 1.6, until: state.t + 2.5 }); } // the dust a laser beam dims in (iteration 105)
  if (p.fire || p.dtype === 'fire') { fireSplash(x, y, z); igniteArea(x, y, z, p.blast * tune.fire_inc_r, p.owner); } // a molotov, an incendiary round (js/fire.js)
  sfx(p.kind === 'rpg' ? 'boomS' : 'boom', x, z);
  const tk = state.tank, d = Math.hypot(x - tk.x, z - tk.z);
  cam.shake = Math.max(cam.shake, tune.shake * Math.max(0, 1 - d / 60) * (p.kind === 'shell' ? 1 : 0.6));
  for (const e of state.ents) {
    if (!e.alive || e.inside) continue;
    if (e === direct) { dmgTo(e, p.dmg, p.kind === 'rpg' ? 'rocket' : 'shell', p.owner, { vx: p.vx, vy: p.vy, vz: p.vz, top: p.kind === 'mortar', dtype: p.dtype, pen: p.pen, range: Math.hypot(x - (p.ox ?? x), z - (p.oz ?? z)) }); continue; }
    const dx = e.x - x, dy = e.y + 0.9 - y, dz = e.z - z, R = p.blast * 1.8 + (e.veh ? e.rad * 0.6 : 0), dd = Math.hypot(dx, dy, dz);
    if (dd < R) {
      let a = p.dmg * (1 - dd / R) * (e.veh ? tune.splash_veh : 1) * (p.dtype === 'ap' || p.dtype === 'heat' ? tune.splash_pierce : 1); // a piercing round's splash is a small one
      if (p.shell === 'frag' && e.team === 1 && !e.veh) e.supT = state.t + tune.suppress_time * 1.5; // splinters pin them down
      if (p.owner && e.team === p.owner.team) a *= 0.5;
      const cq = e.veh || e.rideOn || p.grenade ? 0 : coverFrom(e, x, z); // a grenade lands behind the cover, inside the room
      const ck = p.shell === 'frag' ? tune.shell_frag_cover : 1; // splinters come over cover: light cover none, heavy cover part (iteration 74)
      if (cq === 2) a *= 1 - (1 - tune.cover_blast) * ck; else if (cq === 1 && p.shell !== 'frag') a *= tune.cover_blast_light;
      dmgTo(e, a, 'blast', p.owner, { x, z, top: p.kind === 'mortar', dtype: p.dtype === 'frag' || p.dtype === 'fire' ? p.dtype : 'he' });
    }
  }
}
function updateProjectiles(dt) {
  const N = world.N;
  if (state.throws) for (let i = state.throws.length - 1; i >= 0; i--) { // the riders' bottles still in the hand (molotovFire): thrown when the arm comes over, or dropped with him
    const T = state.throws[i]; if (state.t < T.at && T.e.alive) continue;
    state.throws.splice(i, 1); if (T.e.alive) throwRelease(T);
  }
  for (let i = state.proj.length - 1; i >= 0; i--) {
    const p = state.proj[i];
    if (p.home && p.home.alive) { // a guided rocket of the salvo (iteration 105) steers to the vehicle it was marked on
      const dx = p.home.x - p.x, dz = p.home.z - p.z, L = Math.hypot(dx, dz) || 1, hs = Math.hypot(p.vx, p.vz), k = Math.min(1, tune.salvo_turn * dt);
      p.vx += (dx / L * hs - p.vx) * k; p.vz += (dz / L * hs - p.vz) * k;
    }
    const sp = Math.hypot(p.vx, p.vy, p.vz), n = Math.max(1, Math.ceil(sp * dt / 0.2)), h = dt / n;
    let done = false;
    for (let k = 0; k < n && !done; k++) {
      p.vy -= p.g * h; p.x += p.vx * h; p.y += p.vy * h; p.z += p.vz * h;
      // past where it was aimed (endD: the player's shells, fireCannon) a round that met nothing drops almost straight down,
      // so it falls inside its circle instead of skimming on over low ground (iteration 108)
      if (p.endD && (p.x - p.ox) ** 2 + (p.z - p.oz) ** 2 > p.endD * p.endD) { p.vx *= 0.08; p.vz *= 0.08; p.vy = Math.min(p.vy, -6); p.endD = 0; }
      if (p.x < 0 || p.z < 0 || p.x >= N || p.z >= N || p.y < -2) { done = true; break; }
      if (solidF(p.x, p.y, p.z) || p.y < waterLevelAt(p.x, p.z)) { // a wall, the ground, or the water's surface
        explode(p, p.x - p.vx * h * 0.5, p.y - p.vy * h * 0.5, p.z - p.vz * h * 0.5, null); done = true; break;
      }
      if (p.kind !== 'mortar' || p.vy < 0) for (const e of state.ents) {
        if (!e.alive || e.inside || e === p.owner) continue; // iteration 125: friendly fire, past ff_safe from where it left
        if (e.team === p.team && (!tune.friendly_fire || (p.x - p.ox) ** 2 + (p.z - p.oz) ** 2 < tune.ff_safe ** 2)) continue; // iteration 170: without friendly fire it flies past its own side
        if (e.veh) { const dx = e.x - p.x, dz = e.z - p.z; if (dx * dx + dz * dz < e.rad * e.rad && p.y > e.y - 0.2 && p.y < e.y + 2.8) { explode(p, p.x, p.y, p.z, e); done = true; break; } }
        else { const dx = e.x - p.x, dy = e.y + 0.9 - p.y, dz = e.z - p.z; if (dx * dx + dy * dy + dz * dz < 0.55) { explode(p, p.x, p.y, p.z, e); done = true; break; } }
      }
    }
    p.life -= dt;
    if (done || p.life < 0) state.proj.splice(i, 1);
    else projTrail(p);
  }
}

// ---- How each round looks (iteration 110, design/vehicle-modules-v2.md: "Proiettili") ----------------------------
// The shape tells the weapon, the colour the round's type, the trail its weight. Raiders' rounds look the same.
/** The round's family, for its shape and trail: small, shell, big, gren, nade, canister, bottle, how, rocket, salvo. */
function projFamily(p) {
  if (p.smoke) return 'canister';
  if (p.grenade) return 'nade';
  if (p.kind === 'mortar') return p.fire ? 'bottle' : 'how'; // the howitzer and the raiders' mortars; a molotov
  if (p.kind === 'rpg') return p.salvo ? 'salvo' : 'rocket';
  if (p.wpn === 'gl') return 'gren';
  if (p.wpn === 'rl' || p.dtype === 'heat') return 'rocket';
  if (p.wpn === 'ac25') return 'small';
  if (p.wpn === 'c105') return 'big';
  return 'shell'; // the 75 mm, the raiders' guns and anti-tank guns
}
/** The colour of each type of round: its tracer and its burst. */
const ROUND_COL = { he: 0xffa040, ap: 0xcfe8ff, frag: 0xffe060, fire: 0xff4a20, heat: 0xffc070 };
/** What a round leaves behind it in flight, each step: smoke, a thread, sparks. */
function projTrail(p) {
  const f = projFamily(p), puff = (ch, s, life, rise, col) => { if (rng() < ch) state.fx.push({ kind: 'smoke', x: p.x, y: p.y, z: p.z, t: 0, life, s, rise, col }); };
  if (f === 'rocket') { puff(1, 0.38, tune.fx_rocket_smoke, 0.5, 0xbdb3a6); if (rng() < 0.4) state.fx.push({ kind: 'ember', x: p.x, y: p.y, z: p.z, t: 0, life: 0.2, s: 0.08, rise: 0.1, col: 0xffb050 }); } // iteration 192: a thick lasting trail and sparks off the motor
  else if (f === 'salvo') puff(0.8, 0.42, 1.6, 0.3, 0xeeece6);
  else if (f === 'canister') puff(0.6, 0.32, 1.2, 0.5, 0xe8e6e0);
  else if (f === 'gren' || f === 'nade') puff(0.3, 0.16, 0.6, 0.2, 0x8a8478);
  else if (f === 'how') puff(0.12, 0.22, 0.5, 0.2, 0x9a948a);
  if (p.dtype === 'frag' && f !== 'nade') puff(0.25, 0.2, 0.6, 0.3, 0x8f8a80);
  if ((p.dtype === 'fire' || f === 'bottle') && rng() < 0.5) state.fx.push({ kind: 'ember', x: p.x, y: p.y, z: p.z, t: 0, life: 0.4 + rng() * 0.3, s: 0.09, rise: 0.4 });
}
/** The burst of each type of round, on top of the blast's own fire and smoke (blastFx). */
function impactFx(p, x, y, z) {
  const sp = Math.hypot(p.vx, p.vz) || 1, dx = p.vx / sp, dz = p.vz / sp;
  const spark = (n, vmin, vmax, rmin, rmax, col, fwd) => { for (let i = 0; i < n; i++) { const a = rng() * 6.28, v = vmin + rng() * (vmax - vmin); state.fx.push({ kind: 'ember', x, y: y + 0.2, z, t: 0, life: 0.25 + rng() * 0.35, s: 0.07 + rng() * 0.05, rise: rmin + rng() * (rmax - rmin), vx: Math.cos(a) * v + dx * fwd, vz: Math.sin(a) * v + dz * fwd, col }); } };
  if (p.dtype === 'ap') { // a piercing round: a white flash and metal sparks, almost no fire
    state.fx.push({ kind: 'flash', x, y, z, t: 0, life: 0.08, s: 0.55, col: ROUND_COL.ap });
    spark(9, 4, 9, 0.3, 1.2, 0xe8f4ff, 2);
  } else if (p.dtype === 'frag') { // splinters: a wide flat ring of sparks and grey dust
    spark(16, 6, 12, 0.1, 0.5, 0xffe070, 0);
    for (let i = 0; i < 7; i++) { const a = i / 7 * 6.28, r = (p.blast || 1) * 0.9; state.fx.push({ kind: 'smoke', x: x + Math.cos(a) * r, y: y + 0.3, z: z + Math.sin(a) * r, t: 0, life: 1.1, s: 0.5, rise: 0.8, col: 0x8f8a80 }); }
  } else if (p.dtype === 'heat') { // a shaped charge: a narrow jet of fire forward
    for (let k = 0; k < 4; k++) state.fx.push({ kind: 'flash', x: x + dx * k * 0.6, y: y + 0.2, z: z + dz * k * 0.6, t: k * 0.01, life: 0.1, s: 0.55 - k * 0.1, col: ROUND_COL.heat });
    spark(6, 3, 6, 0.2, 0.8, 0xffd080, 6);
  }
  const he = !p.dtype || p.dtype === 'he', R = p.blast || 0;
  if (he && R >= 0.8 && tune.fx_he_ring > 0) { // iteration 192: high explosive throws a ring of dust off the ground, in the ground's own colour
    let gc = 0x8a7b6c; const ix = Math.floor(x), iz = Math.floor(z);
    if (ix >= 0 && iz >= 0 && ix < world.N && iz < world.N) for (let iy = Math.min(VH - 1, Math.floor(y + 0.5)); iy >= Math.max(0, Math.floor(y) - 3); iy--) { const t = world.vox[vi(ix, iy, iz)]; if (t) { gc = VCOL[t]; break; } }
    const n = Math.round(10 * tune.fx_he_ring);
    for (let i = 0; i < n; i++) { const a = i / n * 6.28 + rng() * 0.4, r = R * (0.9 + rng() * 0.6) * tune.fx_he_ring; state.fx.push({ kind: 'smoke', x: x + Math.cos(a) * r, y: y + 0.2, z: z + Math.sin(a) * r, t: -rng() * 0.08, life: 1.4 + rng() * 0.8, s: 0.45 + R * 0.2, rise: 0.5 + rng() * 0.5, col: gc }); }
    state.fx.push({ kind: 'flash', x, y: y + 0.4, z, t: 0, life: 0.1, s: R * 1.1, col: ROUND_COL.he }); // and a hotter, wider flash in its colour
  }
  if (p.howitzer || (p.kind === 'mortar' && !p.grenade && !p.smoke && (p.blast || 0) >= 2)) // from above: a tall column of dust
    for (let i = 0; i < 8; i++) state.fx.push({ kind: 'smoke', x: x + (rng() - 0.5) * 2, y: y + 0.5, z: z + (rng() - 0.5) * 2, t: -i * 0.05, life: 3.5 + rng(), s: 1.3 + rng() * 0.6, rise: 6 + rng() * 4, col: 0x7a6a58 });
}
/** A piercing round glancing off a vehicle: a small white flash and a few sparks thrown up and away. */
function ricochetFx(e) {
  const x = e.x, y = e.y + 1.3, z = e.z;
  state.fx.push({ kind: 'flash', x, y, z, t: 0, life: 0.08, s: 0.35, col: 0xe8f4ff });
  for (let i = 0; i < 5; i++) { const a = rng() * 6.28, v = 5 + rng() * 4; state.fx.push({ kind: 'ember', x, y, z, t: 0, life: 0.3 + rng() * 0.25, s: 0.08, rise: 2 + rng(), vx: Math.cos(a) * v, vz: Math.sin(a) * v, col: 0xfff0c0 }); }
}

// ---- Effects ---------------------------------------------------------------------------------------------
function spawnDebris(rem, cx, cy, cz, maxN) {
  const n = rem.length / 4; if (!n) return;
  const step = Math.max(1, Math.floor(n / maxN));
  for (let i = 0; i < n; i += step) {
    const x = rem[i * 4] + 0.5, y = rem[i * 4 + 1] + 0.5, z = rem[i * 4 + 2] + 0.5, t = rem[i * 4 + 3];
    const dx = x - cx, dy = y - cy, dz = z - cz, L = Math.hypot(dx, dy, dz) || 1, f = 3 + rng() * 6;
    state.debris.push({ x, y, z, vx: dx / L * f + (rng() - 0.5) * 3, vy: 3 + rng() * 7 + Math.max(0, dy / L) * 3, vz: dz / L * f + (rng() - 0.5) * 3,
      rx: rng() * 3, ry: rng() * 3, vr: (rng() - 0.5) * 12, life: tune.debris_life * (0.7 + rng() * 0.6), s: 0.4 + rng() * 0.4, t, rest: false });
  }
  const over = state.debris.length - tune.debris_max; if (over > 0) state.debris.splice(0, over);
}
function blastFx(x, y, z, r) {
  state.fx.push({ kind: 'flash', x, y, z, t: 0, life: 0.28, s: r * 1.3 });
  for (let i = 0; i < 5; i++) state.fx.push({ kind: 'smoke', x: x + (rng() - 0.5) * r, y: y + rng(), z: z + (rng() - 0.5) * r, t: -i * 0.05, life: 1.6 + rng(), s: 0.8 + r * 0.4, rise: 3 + rng() * 2, col: i % 2 ? 0x6f6259 : 0x8a7b6c });
  // iteration 78: a dark column that lingers, a hot core of flame and a spray of sparks
  for (let i = 0; i < 3; i++) state.fx.push({ kind: 'smoke', x: x + (rng() - 0.5) * r * 0.5, y: y + 0.5, z: z + (rng() - 0.5) * r * 0.5, t: -0.1 - i * 0.12, life: 3.2 + rng(), s: 0.7 + r * 0.4, rise: 4.5 + r, col: 0x221d1a, heat: 0.7 });
  for (let i = 0; i < 4; i++) state.fx.push({ kind: 'smoke', x: x + (rng() - 0.5) * r * 0.6, y: y + 0.2, z: z + (rng() - 0.5) * r * 0.6, t: -i * 0.03, life: 0.45 + rng() * 0.2, s: 0.4 + r * 0.3, rise: 1.5 + r * 0.6, col: 0xffa030 });
  const ne = Math.round(Math.min(18, 4 + r * 4) * tune.fx_embers);
  for (let i = 0; i < ne; i++) { const a = rng() * 6.28, v = 2 + rng() * 4 * Math.min(2, r); state.fx.push({ kind: 'ember', x, y: y + 0.3, z, t: 0, life: 0.5 + rng() * 0.7, s: 0.1 + rng() * 0.07, rise: 1.5 + rng() * 3, vx: Math.cos(a) * v, vz: Math.sin(a) * v }); }
}
function muzzle(x, y, z, s) { state.fx.push({ kind: 'flash', x, y, z, t: 0, life: 0.09, s: s * 0.6 }); state.fx.push({ kind: 'smoke', x, y, z, t: 0, life: 0.9, s: s * 0.7, rise: 1.2, col: 0xb8ab9c }); }
function tracer(ax, ay, az, bx, by, bz, col) {
  state.tracers.push({ ax, ay, az, bx, by, bz, t: 0, life: tune.fx_tracer_life, col }); if (state.tracers.length > 600) state.tracers.shift(); // iteration 192: a glowing streak that flies, not a 1-pixel line
  if (inWater(bx, by, bz)) { if (rng() < 0.6) waterSplash(bx, bz, 0.1); } // a bullet in the water: a small splash (js/fxplus.js)
  else if (rng() < tune.fx_bullet_puff) bulletPuff(bx, by, bz);
}
/** A small-arms tracer's colour by side (iteration 192): ours amber, the Horde red, anyone else green. */
function sideCol(team) { return team === 0 ? [1, 0.75, 0.3] : team === 1 ? [1, 0.25, 0.15] : [0.45, 1, 0.4]; }
/** Where a bullet strikes (iteration 192): stone and metal throw sparks and grey dust, earth and sand a puff of their own colour, wood splinters. Nothing on a man or in the air. */
function bulletPuff(x, y, z) {
  const N = world.N; let t = 0;
  for (const dy of [0, -0.5, 0.5]) { const ix = Math.floor(x), iy = Math.floor(y + dy), iz = Math.floor(z); if (ix < 0 || iz < 0 || ix >= N || iz >= N || iy < 0 || iy >= VH) continue; t = world.vox[vi(ix, iy, iz)]; if (t) break; }
  if (!t) return;
  const hard = t === V.ROCK || t === V.CONC || t === V.RUST || t === V.JUNK || t === V.RED || t === V.RAID || t === V.YEL || t === V.BED;
  const soft = t === V.WOOD || t === V.TREE || t === V.GREEN || t === V.BAG;
  if (hard) { // a spark or two and a grey puff of grit
    for (let i = 0; i < 2; i++) { const a = rng() * 6.28, v = 2 + rng() * 3; state.fx.push({ kind: 'ember', x, y: y + 0.05, z, t: 0, life: 0.18 + rng() * 0.15, s: 0.05, rise: 0.4 + rng() * 0.6, vx: Math.cos(a) * v, vz: Math.sin(a) * v, col: 0xffe8b0 }); }
    state.fx.push({ kind: 'smoke', x, y, z, t: 0, life: 0.6, s: 0.16, rise: 0.4, col: 0x9a948a });
  } else state.fx.push({ kind: 'smoke', x, y, z, t: 0, life: soft ? 0.45 : 0.8, s: soft ? 0.13 : 0.2, rise: soft ? 0.3 : 0.5, col: VCOL[t] }); // earth and sand kick up their own colour
}
/** An order's ring at (x,z) (iteration 129: in the colour of the one squad given it; rt: it fades on the real clock, so in the tactical pause too). */
function mark(x, z, col) {
  const s = typeof selectedSquads === 'function' ? selectedSquads() : []; if (s.length === 1 && !state.goHeld) col = parseInt(sqColor(s[0]).slice(1), 16); // iteration 184: a planned order (V held) keeps its grey
  state.marks.push({ x, y: hAt(x, z), z, t: 0, life: 0.9, col, rt: performance.now() });
}
function floatText(x, y, z, s, col) { state.floats.push({ x, y, z, s, col, t: 0 }); }
function say(who, text, col) {
  state.msgs.push({ who, text, t: state.t, col: col || '#e8dcc8' });
  if (state.msgs.length > 7) state.msgs.shift();
}
function updateEffects(dt) {
  for (const f of state.fx) f.t += dt;
  state.fx = state.fx.filter(f => f.t < f.life);
  for (const t of state.tracers) t.t += dt;
  state.tracers = state.tracers.filter(t => t.t < t.life);
  for (const m of state.marks) m.t += dt;
  state.marks = state.marks.filter(m => m.t < m.life);
  for (const f of state.floats) f.t += dt;
  state.floats = state.floats.filter(f => f.t < 1.6);
  for (const d of state.debris) {
    d.life -= dt;
    if (d.rest) continue;
    d.vy -= 24 * dt; d.x += d.vx * dt; d.y += d.vy * dt; d.z += d.vz * dt; d.rx += d.vr * dt; d.ry += d.vr * 0.7 * dt;
    const g = hAt(d.x, d.z);
    if (g < 99 && d.y - d.s * 0.5 < g) {
      if (d.vy < 0 && d.y - d.s * 0.5 > g - 1.2) { d.y = g + d.s * 0.5; d.vy *= -0.3; d.vx *= 0.55; d.vz *= 0.55; d.vr *= 0.5; if (Math.abs(d.vy) < 1) d.rest = true; }
      else { d.vx *= -0.4; d.vz *= -0.4; }
    }
  }
  state.debris = state.debris.filter(d => d.life > 0);
}
