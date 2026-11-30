// PROTOTYPE - NOT FOR PRODUCTION
// Question: guidare il carro, anticipare la torretta lenta e dirigere squadre fragili entro il raggio radio su un terreno che si sbriciola è divertente per un run da 15-20 minuti?
// Date: 2026-11-30
// Morale (iteration 117, design/vehicle-modules-v2.md: "Squadre, fase 3"): every soldier on foot, ours and theirs, has
// a morale from 0 to 100. Being pinned, hit, a comrade falling close by and, for the enemy, our tank close in bring it
// down; quiet, cover and the tank close by (ours) bring it back. Below mor_shaken he is shaken and aims worse; below
// mor_break he breaks: he stops firing and runs (ours behind the tank, the enemy away from us) until he is back over
// mor_rally. A broken enemy caught by one of ours within surr_r surrenders. And a soldier of ours dodges a shell he
// sees coming down beside him.
// Iteration 123 (the director: "il morale massimo dovrebbe anche tenere conto del livello di esperienza del soldato,
// sia amico che nemico"): one rule for both sides. The morale a soldier starts with and climbs back to is his training
// (the kind of troops: rabble, raiders, regulars, elite, fanatics) plus mor_rank_up a level of experience (rank 0-3;
// the enemy's from the camp's tier, foeRank). Each level takes mor_rank_k off every loss and lowers the rally mark by
// mor_rally_rank. And the level decides what a broken man does (brokenMode): a recruit runs (an enemy may give up), an
// expert falls back to the nearest cover, a veteran withdraws in order still firing, and the elite never break: at
// worst shaken, they hold, and never give up.
'use strict';

/** The training of each kind (its class, mor_train_<class>); ours are regulars, the enemy raiders, unless listed. */
const TRAIN_OF = { r_rabble: 'rabble', dog: 'rabble', recruit: 'raider', r_bomber: 'fanatic' };
/** A unit's training class: its own (e.train, set by a faction), its kind's, or its side's. */
function trainOf(e) { return e.train || TRAIN_OF[e.kind] || (e.team ? 'raider' : 'regular'); }
/** A unit's level of experience, 0-3 (a recruit counts as 0). */
function expOf(e) { return e.kind === 'recruit' ? 0 : Math.max(0, Math.min(3, e.rank || 0)); }
/**
 * An enemy's level for a camp of tier t (1-3): t-1, one more with foe_rank_up, one less with foe_rank_down (0-3).
 * Rolled when he is set down (run.js addRaider).
 */
function foeRank(t) { const r = rng(); return Math.max(0, Math.min(3, (t || 1) - 1 + (r < tune.foe_rank_up ? 1 : r > 1 - tune.foe_rank_down ? -1 : 0))); }
/** What a broken man does, by his level: 'run' (0), 'cover' (1), 'withdraw' (2 and the elite, routed). */
function brokenMode(e) { const r = expOf(e); return r >= 2 ? 'withdraw' : r === 1 ? 'cover' : 'run'; }
/** The mark a broken man must climb back over to rally: mor_rally, less mor_rally_rank a level. */
function rallyAt(e) { return tune.mor_rally - expOf(e) * tune.mor_rally_rank; }

/** True for a unit with a morale: a soldier on foot (no vehicles, the tank, practice targets or fixed guns). */
function hasMorale(e) { return !!e && !e.veh && e.kind !== 'tank' && !e.dummy && !e.fixed && !(UT[e.kind] && UT[e.kind].inert); }
/** The morale a unit starts with and climbs back to: its training and mor_rank_up a level of experience (both sides). */
function moraleCap(e) { return Math.min(100, (tune['mor_train_' + trainOf(e)] ?? tune.mor_train_regular) + expOf(e) * tune.mor_rank_up); }
/** Morale lost: amt, less for veterans (mor_rank_k a level, both sides). */
function moraleHit(e, amt) {
  if (!hasMorale(e) || !e.alive || e.surr != null) return;
  if (e.mor == null) e.mor = moraleCap(e);
  const k = Math.max(0.3, 1 - expOf(e) * tune.mor_rank_k);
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
  if (was === 'broken' && e.mor < rallyAt(e)) s = 'broken';
  if (s === 'broken' && expOf(e) >= 3) s = 'shaken'; // iteration 123: the elite never break
  if (e.routed) s = 'broken'; // iteration 119: his camp has fallen, he does not come back (camps.js)
  if (s === was) return;
  e.morS = s;
  const sq = !e.team && e.squad, who = e.name || UT[e.kind].name, talk = sq && state.t - (sq.morMsgT || -99) > tune.mor_msg_cd;
  if (s === 'broken') {
    const md = brokenMode(e);
    e.pref = null; e.fleeTo = null; e.fleeT = -99;
    if (e.garrison && md === 'run') exitBuilding(e, (e.id || 0) % 6); // the others fall back from inside too, later (brokenRun)
    floatText(e.x, e.y + 2.6, e.z, md === 'run' ? 'in rotta!' : md === 'cover' ? 'ripiega!' : 'ripiega sparando', e.team ? '#ffd36a' : '#ff7a6a');
    if (sq) { sq.morMsgT = state.t; say(sq.name, who + (md === 'run' ? ': non ce la faccio, ripiego sul carro!' : md === 'cover' ? ': ripiego al riparo!' : ': ripieghiamo combattendo!'), '#ff9a7a'); }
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
  if (brokenMode(e) !== 'run' && fallBack(e)) return; // iteration 123: an expert or a veteran falls back to cover
  if (e.team === 1) {
    const o = nearestEnemyTo(e.x, e.z, 1, 40);
    const beast = ENEMY[e.kind] && ENEMY[e.kind].beast; // iteration 134: a dog never gives up, it runs
    if (!beast && o && dist2(o, e) < tune.surr_r ** 2 && (!o.veh || o.kind === 'tank') && expOf(e) <= 1) { surrender(e, o); return; } // veterans and the elite never give up
    if (state.t - (e.fleeT || -99) < tune.mor_flee_cd && e.path && e.pi < e.path.length) return;
    e.fleeT = state.t;
    let ax = 0, az = 0;
    if (o) { const L = Math.sqrt(dist2(o, e)) || 1; ax = (e.x - o.x) / L; az = (e.z - o.z) / L; }
    const h = !e.routed && e.group && e.group.home, hl = h ? Math.hypot(h.x - e.x, h.z - e.z) : 0;
    if (h && hl > 4) { ax += (h.x - e.x) / hl * 0.4; az += (h.z - e.z) / hl * 0.4; }
    const L = Math.hypot(ax, az) || 1, a0 = Math.atan2(ax / L, az / L);
    let p = null; for (const da of [0, 0.6, -0.6, 1.2, -1.2]) for (const r of [10, 5]) if (!p) p = openSpot(e.x + Math.sin(a0 + da) * r, e.z + Math.cos(a0 + da) * r); // iteration 134: round an obstacle (a hull close by) if straight back is shut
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
/**
 * An expert or a veteran broken (iteration 123): to the nearest cover mor_fall_d metres back from the nearest enemy,
 * facing him; there he stays down till he rallies. A veteran fires on the way (unitstep.js). An enemy caught there by
 * one of ours within surr_r, still an expert, gives up as before (brokenRun). False: no cover found, he runs.
 */
function fallBack(e) {
  if (e.garrison) { if (!bldFoes(e.garrison, e.team).length && state.t - (e.shotT || -99) > 3) return true; exitBuilding(e, (e.id || 0) % 6); } // inside and nobody shooting in: he stays
  if (e.team === 1) { const o = nearestEnemyTo(e.x, e.z, 1, 40); if (o && dist2(o, e) < tune.surr_r ** 2 && (!o.veh || o.kind === 'tank') && expOf(e) <= 1) return false; }
  if (e.fleeTo && state.t - (e.fleeT || -99) < tune.mor_flee_cd * 3) { if (Math.hypot(e.fleeTo.x - e.x, e.fleeTo.z - e.z) < 1.2) e.path = null; return true; }
  // away from every enemy within 50 m, the nearer weighing more (not only the nearest: he would run into the others)
  let ax = 0, az = 0;
  for (const o of state.ents) {
    if (!o.alive || o.team === e.team || o.inside || o.surr != null || (o.team !== 0 && o.team !== 1) || (e.team === 0 && hiddenFoe(o))) continue;
    const dx = e.x - o.x, dz = e.z - o.z, d2 = dx * dx + dz * dz; if (d2 > 2500 || d2 < 0.01) continue;
    ax += dx / d2; az += dz / d2;
  }
  if (!ax && !az) return false;
  const L = Math.hypot(ax, az), ux = ax / L, uz = az / L, d = tune.mor_fall_d;
  const c = findCoverSpots(e.x + ux * d, e.z + uz * d, 1, { x: -ux, z: -uz }, 6)[0];
  if (!c) return false;
  e.fleeT = state.t; e.fleeTo = { x: c.x, z: c.z }; e.face = Math.atan2(-ux, -uz);
  setDest(e, c.x, c.z);
  return true;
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
  for (const e of state.ents) { // iteration 133: the shell has burst, back to the post (unless the order changed meanwhile)
    const b = e.dodgeBack; if (!b || state.t < b.t) continue; e.dodgeBack = null;
    if (!e.alive || (e.squad && e.squad.order !== b.ord) || e.morS === 'broken') continue;
    setDest(e, b.x, b.z); e.face = b.face; e.coverT = state.t;
  }
  for (const p of state.proj) {
    if (p.team !== 1 || !(p.blast >= 0.8) || p.smoke || !p.g) continue;
    const gy = hAt(p.x, p.z), disc = p.vy * p.vy + 2 * p.g * Math.max(0, p.y - gy);
    const t = (p.vy + Math.sqrt(Math.max(0, disc))) / p.g; if (!(t > tune.dodge_min) || t > 5) continue;
    const lx = p.x + p.vx * t, lz = p.z + p.vz * t, R = p.blast + tune.dodge_margin;
    for (const e of state.ents) {
      if (!e.alive || e.team !== 0 || e.veh || e.inside || e.garrison || e.rideOn || e.surr != null || e.kind === 'tank') continue;
      const dx = e.x - lx, dz = e.z - lz, d = Math.hypot(dx, dz); if (d > R || state.t - (e.dodgeT || -99) < 1) continue;
      // iteration 133 (the audit: he left his cover for the open, and never went back): a wall between him and where it
      // lands shields him, he stays; else the nearest cover out of the blast (toward where it came from), the open only
      // with none; and settled at his post, he goes back to it once it has burst
      if (!lineClear(lx, hAt(lx, lz) + 0.6, lz, e.x, e.y + 1, e.z)) continue;
      const vL = Math.hypot(p.vx, p.vz) || 1, thr = { x: -p.vx / vL, z: -p.vz / vL };
      const cov = coverSpotsAt(e.x, e.z, 6, thr).filter(c => Math.hypot(c.x - lx, c.z - lz) > R + 0.5 && Math.hypot(c.x - e.x, c.z - e.z) < R + 6).sort((a, b) => (b.q - a.q) * 3 + Math.hypot(a.x - e.x, a.z - e.z) - Math.hypot(b.x - e.x, b.z - e.z))[0];
      const a = d > 0.2 ? Math.atan2(dx, dz) : (e.id || 0) * 2.4, r = R + 1.2;
      const s = cov || openSpot(lx + Math.sin(a) * r, lz + Math.cos(a) * r) || openSpot(lx + Math.sin(a + 0.8) * r, lz + Math.cos(a + 0.8) * r);
      if (!s) continue;
      if (!e.moving && !e.dodgeBack) e.dodgeBack = { x: e.x, z: e.z, face: e.face, ord: e.squad && e.squad.order, t: state.t + t + tune.dodge_back };
      e.dodgeT = state.t; setDest(e, s.x, s.z);
      if (e.squad && state.t - (e.squad.dodgeMsgT || -99) > 6) { e.squad.dodgeMsgT = state.t; say(e.squad.name, 'Colpo in arrivo, al riparo!', '#ffd36a'); }
    }
  }
}
