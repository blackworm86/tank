// PROTOTYPE - NOT FOR PRODUCTION
// Question: guidare il carro, anticipare la torretta lenta e dirigere squadre fragili entro il raggio radio su un terreno che si sbriciola è divertente per un run da 15-20 minuti?
// Date: 2026-11-30
// Morale (iteration 117, design/vehicle-modules-v2.md: "Squadre, fase 3"): every soldier on foot, ours and theirs, has
// a morale from 0 to 100. Being pinned, hit, a comrade falling close by and, for the enemy, our tank close in bring it
// down; quiet, cover and the tank close by (ours) bring it back. Below mor_shaken he is shaken and aims worse; below
// mor_break he breaks: he stops firing and runs (ours behind the tank, the enemy away from us) until he is back over
// mor_rally. A broken enemy caught by one of ours within surr_r surrenders. And a soldier of ours dodges a shell he
// sees coming down beside him.
'use strict';

/** True for a unit with a morale: a soldier on foot (no vehicles, the tank, practice targets or fixed guns). */
function hasMorale(e) { return !!e && !e.veh && e.kind !== 'tank' && !e.dummy && !e.fixed && !(UT[e.kind] && UT[e.kind].inert); }
/** The morale a unit starts with and climbs back to: ours mor_base and mor_rank_up a level, the enemy mor_foe. */
function moraleCap(e) { return e.team ? tune.mor_foe : Math.min(100, tune.mor_base + (e.rank || 0) * tune.mor_rank_up); }
/** Morale lost: amt, less for our veterans (mor_rank_k a level). */
function moraleHit(e, amt) {
  if (!hasMorale(e) || !e.alive || e.surr != null) return;
  if (e.mor == null) e.mor = moraleCap(e);
  const k = e.team ? 1 : Math.max(0.3, 1 - (e.rank || 0) * tune.mor_rank_k);
  e.mor = Math.max(0, e.mor - amt * k); e.morHitT = state.t;
  moraleState(e);
}
/** A unit fell (kill): those of its side close by lose heart, those of the other side take some. */
function moraleDeath(e) {
  if (e.veh && e.kind !== 'tank') return; // a vehicle's loss is not a comrade's
  const R2 = tune.mor_death_r ** 2;
  for (const o of state.ents) {
    if (o === e || !o.alive || !hasMorale(o) || dist2(o, e) > R2) continue;
    if (o.team === e.team) moraleHit(o, tune.mor_death);
    else if (o.mor != null && o.surr == null) o.mor = Math.min(moraleCap(o), o.mor + tune.mor_kill);
  }
}
/** Each step for every soldier awake: what pulls the morale down or brings it back, then the state and a broken man's run. */
function moraleStep(e, dt) {
  if (!hasMorale(e)) return;
  if (e.mor == null) e.mor = moraleCap(e);
  const tk = state.tank;
  if (suppressed(e)) moraleHit(e, tune.mor_sup_drain * dt);
  if (e.team === 1 && tk && tk.alive && dist2(e, tk) < tune.mor_tank_r ** 2) moraleHit(e, tune.mor_tank * dt); // the steel beast close in
  if (state.t - (e.morHitT || -99) > tune.mor_calm) {
    let k = e.inCover ? tune.mor_cover_k : 1;
    if (!e.team && tk && tk.alive) {
      const d2 = dist2(e, tk);
      if (d2 < tune.mor_tank_aura ** 2) k *= tune.mor_aura_k; // the command tank beside them
      if (e.morS === 'broken' && d2 < (tk.rad + 5) ** 2) k *= tune.mor_safe_k; // safe behind its hull
      if (e.squad && alive(e.squad).some(m => m.kind === 'radio' && m !== e)) k *= tune.mor_aura_k; // a radioman: the voice of command
    }
    e.mor = Math.min(moraleCap(e), e.mor + tune.mor_regen * k * dt);
  }
  moraleState(e);
  if (e.morS === 'broken' && !e.garrison && !e.rideOn && !e.inside) brokenRun(e);
}
/** Ok, shaken or broken from the morale (a broken man rallies only over mor_rally); what changing state does. */
function moraleState(e) {
  const was = e.morS || 'ok';
  let s = e.mor < tune.mor_break ? 'broken' : e.mor < tune.mor_shaken ? 'shaken' : 'ok';
  if (was === 'broken' && e.mor < tune.mor_rally) s = 'broken';
  if (e.routed) s = 'broken'; // iteration 119: his camp has fallen, he does not come back (camps.js)
  if (s === was) return;
  e.morS = s;
  const sq = !e.team && e.squad, who = e.name || UT[e.kind].name, talk = sq && state.t - (sq.morMsgT || -99) > tune.mor_msg_cd;
  if (s === 'broken') {
    e.pref = null; e.fleeTo = null; e.fleeT = -99;
    if (e.garrison) exitBuilding(e, (e.id || 0) % 6);
    floatText(e.x, e.y + 2.6, e.z, 'in rotta!', e.team ? '#ffd36a' : '#ff7a6a');
    if (sq) { sq.morMsgT = state.t; say(sq.name, who + ': non ce la faccio, ripiego sul carro!', '#ff9a7a'); }
  } else if (was === 'broken') {
    e.path = null; e.fleeTo = null;
    if (sq) say(sq.name, who + (e.fem ? ' si è ripresa.' : ' si è ripreso.'), '#9fe3a0');
  } else if (s === 'shaken' && talk) { sq.morMsgT = state.t; say(sq.name, who + (e.fem ? ' è scossa.' : ' è scosso.'), '#e0c890'); }
}
/**
 * A broken soldier runs. Ours: to the far side of the command tank from the nearest enemy (never surrender). The enemy:
 * away from the nearest of ours, a little toward home; one of ours within surr_r and he gives up (surrender).
 */
function brokenRun(e) {
  const tk = state.tank;
  if (e.team === 1) {
    const o = nearestEnemyTo(e.x, e.z, 1, 40);
    if (o && dist2(o, e) < tune.surr_r ** 2 && (!o.veh || o.kind === 'tank')) { surrender(e, o); return; }
    if (state.t - (e.fleeT || -99) < tune.mor_flee_cd && e.path && e.pi < e.path.length) return;
    e.fleeT = state.t;
    let ax = 0, az = 0;
    if (o) { const L = Math.sqrt(dist2(o, e)) || 1; ax = (e.x - o.x) / L; az = (e.z - o.z) / L; }
    const h = !e.routed && e.group && e.group.home, hl = h ? Math.hypot(h.x - e.x, h.z - e.z) : 0;
    if (h && hl > 4) { ax += (h.x - e.x) / hl * 0.4; az += (h.z - e.z) / hl * 0.4; }
    const L = Math.hypot(ax, az) || 1, p = openSpot(e.x + ax / L * 10, e.z + az / L * 10) || openSpot(e.x + ax / L * 5, e.z + az / L * 5);
    if (p) setDest(e, p.x, p.z);
    return;
  }
  if (!tk || !tk.alive) return;
  if (state.t - (e.fleeT || -99) > tune.mor_flee_cd || !e.fleeTo) {
    e.fleeT = state.t;
    const f = (e.threat && e.threat.alive && e.threat) || nearestEnemyTo(e.x, e.z, 0, 50) || { x: tk.x + Math.sin(tk.heading) * 10, z: tk.z + Math.cos(tk.heading) * 10 };
    const dx = tk.x - f.x, dz = tk.z - f.z, L = Math.hypot(dx, dz) || 1;
    e.fleeTo = spotNear(tk.x + dx / L * (tk.rad + 3), tk.z + dz / L * (tk.rad + 3), (e.id || 0) % 8);
  }
  const p = e.fleeTo;
  if (Math.hypot(p.x - e.x, p.z - e.z) < 1.5) { e.path = null; return; } // there: he stays down behind the hull
  if (!e.dest || Math.hypot(e.dest.x - p.x, e.dest.z - p.z) > 1.5) setDest(e, p.x, p.z); // whatever order came, he runs
}
/** A broken enemy gives up to `by`: hands up, nobody shoots him, and after surr_time he is taken (a kill, no corpse). */
function surrender(e, by) {
  e.surr = state.t; e.surrBy = by; e.path = null; e.moving = false; e.target = null; e.pref = null;
  floatText(e.x, e.y + 2.6, e.z, 'si arrende!', '#ffffff');
  if (state.t - (state.surrMsgT || -99) > 6) { state.surrMsgT = state.t; say('Radio', 'Si arrendono! Teniamoli sotto tiro.', '#9fe3a0'); }
}
/** Each step for a man who surrendered: still, hands up, until he is taken away. True: the unit's step is over. */
function surrStep(e) {
  e.path = null; e.moving = false; e.target = null;
  if (state.t - e.surr >= tune.surr_time) { state.prisoners = (state.prisoners || 0) + 1; kill(e, e.surrBy && e.surrBy.alive ? e.surrBy : null, 'surrender'); e.gone = true; }
  return true;
}
/**
 * Our soldiers see enemy shells coming down (iteration 117): one landing within its blast + dodge_margin of a soldier,
 * more than dodge_min seconds away, sends him out of the radius. Every 0.2 s.
 */
function dodgeShells() {
  if (state.t - (state.dodgeT || -99) < 0.2) return; state.dodgeT = state.t;
  for (const p of state.proj) {
    if (p.team !== 1 || !(p.blast >= 0.8) || p.smoke || !p.g) continue;
    const gy = hAt(p.x, p.z), disc = p.vy * p.vy + 2 * p.g * Math.max(0, p.y - gy);
    const t = (p.vy + Math.sqrt(Math.max(0, disc))) / p.g; if (!(t > tune.dodge_min) || t > 5) continue;
    const lx = p.x + p.vx * t, lz = p.z + p.vz * t, R = p.blast + tune.dodge_margin;
    for (const e of state.ents) {
      if (!e.alive || e.team !== 0 || e.veh || e.inside || e.garrison || e.rideOn || e.surr != null || e.kind === 'tank') continue;
      const dx = e.x - lx, dz = e.z - lz, d = Math.hypot(dx, dz); if (d > R || state.t - (e.dodgeT || -99) < 1) continue;
      const a = d > 0.2 ? Math.atan2(dx, dz) : (e.id || 0) * 2.4, r = R + 1.2;
      const s = openSpot(lx + Math.sin(a) * r, lz + Math.cos(a) * r) || openSpot(lx + Math.sin(a + 0.8) * r, lz + Math.cos(a + 0.8) * r);
      if (!s) continue;
      e.dodgeT = state.t; setDest(e, s.x, s.z);
      if (e.squad && state.t - (e.squad.dodgeMsgT || -99) > 6) { e.squad.dodgeMsgT = state.t; say(e.squad.name, 'Colpo in arrivo, al riparo!', '#ffd36a'); }
    }
  }
}
