// PROTOTYPE - NOT FOR PRODUCTION
// Question: guidare il carro, anticipare la torretta lenta e dirigere squadre fragili entro il raggio radio su un terreno che si sbriciola è divertente per un run da 15-20 minuti?
// Date: 2026-12-02
// The Horde's band AI (iteration 194, design/enemy-ai.md; the director: "voglio testare sul JS anche le logiche dell'AI
// nemica che abbiamo discusso prima"). The JS is the testbed; Rust ports from it. With ai_band 0 the old rules run.
//
// - Perception (sections 4.1-4.2): a band sees ai_sight whatever its rifles reach, in an ai_fov_deg cone while calm or
//   suspicious and all round once it fights. A quiet foe is noticed only within ai_notice_k of that; beyond, the band is
//   only suspicious. It hears the gun, a machine gun and the fast engine at a point off by an error: a suspicion, never a
//   contact. Five states: calm, suspicious (yellow ?), engaged (red !), searching (red ?), retreating (white arrow).
//   Unseen for ai_lose_s it searches the last point for ai_search_s, then the whole band goes back. One leash table.
//   A hunt is no longer told where the tank is: it goes to the Horde's board of reports, or a rumour.
// - Doctrine (section 6): find, fix, flank, finish. A band of quality 3+ with 4+ men splits into a fire base (machine
//   gun, sniper, half the rifles) and a manoeuvre (the rest, rockets, flames, dogs). The base fires blind on the last
//   known point; the manoeuvre waits in cover and leaves when the target is suppressed or after ai_fix_wait_s, for the
//   best scored point on the 70-130 degree arc. Quality 1-2 only pin and charge.
// - Suppression (section 7): a 0-100 meter for every man on both sides, filled by rounds passing near, emptied with
//   time; suppressed at sup_soppresso, pinned at sup_inchiodato (down, crawls to cover, fires only close).
// - Band morale (section 8): the average of the living, the leader counting twice; shaken, retreat to a rally point
//   (where it regroups after ai_regroup_s and defends), rout, and a capped chain to the bands near it.
// - Readability (section 9): symbols over the leader, the flank arrow and the fire base's fan (only when seen), radio
//   lines, and F3: each band's spheres, cone, leash, contact, task and flank point, the hearing rings round the tank.
'use strict';

const BAND_NAME = { calm: 'tranquilla', sus: 'sospettosa', eng: 'ingaggio', search: 'in ricerca', retreat: 'ripiega', rally: 'si riorganizza' };

// ---- Perception -------------------------------------------------------------------------------------------------------
/** How far a raider sees (not capped by his weapon): ai_sight, a sniper's or a crew's, +2 m a rank. */
function bandSight(e) {
  const base = e.veh ? tune.ai_veh_sight : e.kind === 'r_sniper' ? tune.ai_sniper_sight : tune.ai_sight;
  return base + (e.rank || 0) * 2;
}
/** The extra metres from above on o (up to ai_high_max). */
function bandUp(e, o) { return Math.min(tune.ai_high_max, Math.max(0, e.y - o.y) * tune.high_sight); }
/** A foe who shows himself only within ai_notice_k of the sight: the tank at its quiet pace, a still scout, a crawling man. */
function bandQuietK(o) {
  if (state.t - (o.firedT || -99) < 3 || (o.kind === 'tank' && state.t - (state.lastShot || -99) < 3)) return 1; // firing: seen
  if (o.kind === 'tank') return tankFast() ? 1 : tune.ai_notice_k;
  if (o.kind === 'scout' && !o.moving) return tune.ai_notice_k;
  if (!o.veh && stealthy(o)) return tune.ai_notice_k;
  return 1;
}
/** Which way a raider looks: his turret or his face. */
function bandLookDir(e) { return e.veh ? e.turretYaw : e.heading; }
/** True when o is inside e's cone: all round when his band fights, or for an ambush (it watches every way). */
function bandInView(e, o) {
  const g = e.group;
  if (!g || g.alert || g.kind === 'ambush' || tune.ai_fov_deg >= 360) return true;
  return Math.abs(angDiff(bandLookDir(e), angTo(e, o))) <= tune.ai_fov_deg * Math.PI / 360;
}
/** The band looks round (2 Hz): a foe within notice is a contact; one beyond it, but within sight, a suspicion. */
function bandLook(g, ms) {
  let best = null, bd = 1e9, sus = null;
  for (const m of ms) {
    if (m.inside || m.morS === 'broken') continue;
    const S = bandSight(m);
    for (const o of state.ents) {
      if (!o.alive || o.team !== 0 || o.inside || o.surr != null || o.dummy) continue;
      const d2 = dist2(m, o), R = S + bandUp(m, o); if (d2 > R * R) continue;
      if ((lurking(o) || stealthy(o)) && d2 > tune.ambush_reveal ** 2 && !g.alert) continue; // an ambush, a stealthy man, unseen
      if (!bandInView(m, o) || !canSee(m, o)) continue;
      const qk = g.alert ? 1 : bandQuietK(o);
      if (d2 <= (R * qk) ** 2) { if (d2 < bd) { bd = d2; best = o; } }
      else if (!sus) sus = o;
    }
  }
  if (best) alertGroup(g, best);
  else if (sus && !g.alert) bandSuspect(g, sus.x, sus.z);
}
/** True when anyone in the band sees o now (a hit from someone they see tells them where he is). */
function bandSees(g, o) {
  for (const m of g.members) if (m.alive && !m.inside && dist2(m, o) < (bandSight(m) + bandUp(m, o)) ** 2 && canSee(m, o)) return true;
  return false;
}
/** A noise of kind 'gun', 'mg' or 'engine' at (x,z): every band in its reach suspects a point off by the kind's error. */
function bandNoise(x, z, kind) {
  if (!tune.ai_band || !state.groups) return;
  const r = tune['ai_hear_' + kind], er = tune['ai_hear_' + kind + '_err']; if (!r) return;
  for (const g of state.groups) {
    if (!isBand(g)) continue;
    const m = bandRep(g); if (!m || (m.x - x) ** 2 + (m.z - z) ** 2 > r * r) continue;
    if (state.t - ((g.heardT || {})[kind] || -99) < 0.5) continue;
    (g.heardT || (g.heardT = {}))[kind] = state.t;
    const px = x + (rng() * 2 - 1) * er, pz = z + (rng() * 2 - 1) * er;
    g.heard = { x: px, z: pz, t: state.t, kind };
    if (g.st === 'search') { g.known = { x: px, z: pz }; g.stT = state.t; g.searchPt = null; } // a new place to look
    else if (!g.alert) bandSuspect(g, px, pz);
  }
}
/** A band with something to look at: it stops, takes cover and sends one or two men toward the point. */
function bandSuspect(g, x, z) {
  const fresh = g.st !== 'sus';
  g.susPt = { x, z };
  if (!fresh) { g.stT = state.t; return; }
  bandSet(g, 'sus');
  const ms = g.members.filter(m => m.alive && !m.veh && !m.fixed && !m.garrison && m.surr == null && m.morS !== 'broken');
  const n = (g.q || 2) >= 2 ? 2 : 1, lk = ms.filter(m => m !== g.leader).sort((a, b) => Math.hypot(a.x - x, a.z - z) - Math.hypot(b.x - x, b.z - z)).slice(0, n);
  g.lookers = new Set(lk.map(m => m.id));
  for (const m of ms) {
    if (g.lookers.has(m.id)) continue;
    const dx = x - m.x, dz = z - m.z, L = Math.hypot(dx, dz) || 1, sp = findCoverSpots(m.x, m.z, 1, { x: dx / L, z: dz / L }, 3);
    if (sp.length) setDest(m, sp[0].x + 0.5, sp[0].z + 0.5); else { m.path = null; m.moving = false; }
  }
}

// ---- States and memory -----------------------------------------------------------------------------------------------
/** A band's state: calm, sus, eng, search, retreat, rally (g.alert follows: true while it fights, searches or falls back). */
function bandSet(g, st) {
  if (g.st === st) return;
  g.st = st; g.stT = state.t;
  g.alert = st === 'eng' || st === 'search' || st === 'retreat' || st === 'rally';
  if (st !== 'eng') g.bplan = null;
  if (st === 'search') g.searchPt = null;
  for (const m of g.members) if (m.alive) m.think = Math.min(m.think, 0.1 + rng() * 0.3);
}
/** A real contact (alertGroup): the band engages, unless it is falling back; the report goes on the Horde's board. */
function bandContact(g, src, x, z) {
  if (!isBand(g)) return;
  if (g.st !== 'retreat') bandSet(g, 'eng');
  g.contact = { x, z, t: state.t, ent: src && src.team === 0 ? src : null };
  const B = state.hordeBoard || (state.hordeBoard = []);
  if (!B.length || state.t - B[B.length - 1].t > 1 || B[B.length - 1].g !== g) { B.push({ x, z, t: state.t, g }); if (B.length > 12) B.shift(); }
}
/** The whole band goes back to its post or round: a calm band again. */
function bandCalm(g) {
  bandSet(g, 'calm'); g.known = null; g.susPt = null; g.lookers = null;
  for (const m of g.members) if (m.alive && m.homeSpot && !m.fixed && !m.veh) setDest(m, m.homeSpot.x, m.homeSpot.z);
}
/** True for a real band (not the practice targets of the test map or the gallery). */
function isBand(g) { return g.kind !== 'target' && !g.members.every(m => m.dummy); }
/** The band member drawn and checked for range: the leader if he lives, else the first standing. */
function bandRep(g) {
  if (g.leader && g.leader.alive && g.leader.surr == null) return g.leader;
  return g.members.find(m => m.alive && m.surr == null) || null;
}
/** One leash table (ai_leash_*): camp, fort, ambush, patrol; a hunt or a reinforcement none (999). */
function bandLeash(g) {
  if (g.reinf || g.kind === 'hunt') return 999;
  if (g.defend) return tune.ai_leash_fort;
  return g.kind === 'camp' ? tune.ai_leash_camp : g.kind === 'fort' ? tune.ai_leash_fort : g.kind === 'ambush' ? tune.ai_leash_ambush : g.kind === 'patrol' ? tune.ai_leash_patrol : tune.ai_leash_camp;
}
/** Where the leash is tied: the home, or for a patrol the point of its round nearest to the band. */
function bandAnchor(g) {
  if (g.kind === 'patrol' && g.wps && g.wps.length && !g.defend) {
    const r = bandRep(g) || g.home; let best = g.wps[0], bd = 1e9;
    for (const w of g.wps) { const d = (w.x - r.x) ** 2 + (w.z - r.z) ** 2; if (d < bd) { bd = d; best = w; } }
    return best;
  }
  return g.home;
}
/** A point clamped inside the band's leash. */
function bandClamp(g, x, z) {
  const A = bandAnchor(g), lim = bandLeash(g); let dx = x - A.x, dz = z - A.z; const L = Math.hypot(dx, dz);
  if (L > lim) { dx *= lim / L; dz *= lim / L; }
  return { x: A.x + dx, z: A.z + dz };
}
/** Where a hunt goes: the newest report on the Horde's board, else a rumour of the tank off by ai_hunt_err. */
function bandHuntPoint(g) {
  const r = bandRep(g), near = g.huntPt && r && Math.hypot(r.x - g.huntPt.x, r.z - g.huntPt.z) < 6;
  if (g.huntPt && !near && state.t - g.huntT < tune.ai_hunt_rumor_s) return g.huntPt;
  const B = state.hordeBoard || [], rep = B.length && state.t - B[B.length - 1].t < tune.ai_report_s ? B[B.length - 1] : null;
  const tk = state.tank, er = tune.ai_hunt_err;
  g.huntPt = rep && !(near && g.huntRep === rep) ? { x: rep.x, z: rep.z } : { x: tk.x + (rng() * 2 - 1) * er, z: tk.z + (rng() * 2 - 1) * er };
  g.huntRep = rep; g.huntT = state.t;
  return g.huntPt;
}

/**
 * A raider's think under the band rules (unitstep.js raiderThink): what a suspicious, searching or hunting band does.
 * True when it set his move; false lets the old fighting code run (engaged, falling back) or the patrol walk (calm).
 */
function bandMan(e, w, g) {
  if (e.fixed || e.garrison) return false;
  if (g.st === 'sus' && g.susPt) {
    const P = g.susPt;
    if (e.veh) { e.turretYaw = turnToward(e.turretYaw, Math.atan2(P.x - e.x, P.z - e.z), 0.8); e.path = null; return true; }
    if (g.lookers && g.lookers.has(e.id)) { // one or two go to look
      const T = bandClamp(g, P.x + (e.id % 3 - 1) * 2, P.z + (e.id % 2) * 2);
      if (Math.hypot(T.x - e.x, T.z - e.z) > 4 && (!e.path || e.pi >= e.path.length || state.t - (e.pathT || -9) > 3)) setDest(e, T.x, T.z);
    } else if (!e.moving) e.heading = turnToward(e.heading, Math.atan2(P.x - e.x, P.z - e.z), 1.2); // the others watch that way
    return true;
  }
  if (g.st === 'search' && g.known) { // to the last point, in pairs, then looking round it
    if (!g.searchPt) g.searchPt = bandClamp(g, g.known.x, g.known.z);
    const P = g.searchPt;
    if (e.veh) { if (Math.hypot(P.x - e.x, P.z - e.z) > 10 && (!e.path || e.pi >= e.path.length)) setDest(e, P.x, P.z); return true; }
    if (!e.path || e.pi >= e.path.length) {
      const far = Math.hypot(P.x - e.x, P.z - e.z) > 6, a = (e.id % 6) * 1.05 + (far ? 0 : rng() * 2), r = far ? 2 + (e.id % 3) : 3 + rng() * 6;
      const T = bandClamp(g, P.x + Math.sin(a) * r, P.z + Math.cos(a) * r);
      if (state.t - (e.pathT || -9) > (far ? 1 : 4)) setDest(e, T.x, T.z);
    }
    return true;
  }
  if (g.kind === 'hunt' && !g.base && (g.st === 'calm' || g.st === 'sus' || !g.st)) { // a hunt: to the board's report or a rumour
    const P = bandHuntPoint(g), T = { x: P.x + (e.id % 5 - 2) * 2, z: P.z + (e.id % 3 - 1) * 2 };
    if (Math.hypot(T.x - e.x, T.z - e.z) > 3 && (!e.path || e.pi >= e.path.length || state.t - (e.pathT || -9) > 4)) setDest(e, T.x, T.z);
    return true;
  }
  return false;
}

// ---- Morale ------------------------------------------------------------------------------------------------------------
/** The band's morale: the living on foot, the leader counting twice (100 for a band of vehicles). */
function bandMorale(g, ms) {
  let s = 0, n = 0;
  for (const m of ms) { if (!hasMorale(m)) continue; const k = m === g.leader ? 2 : 1; s += (m.mor ?? moraleCap(m)) * k; n += k; }
  return n ? s / n : 100;
}
/** Back to the rally point: behind the camp from the contact, or away from it. */
function bandRetreat(g, ms) {
  if (g.retreat || g.kind === 'fort' || (g.q || 2) >= 5) return;
  g.retreat = state.t; bandSet(g, 'retreat');
  const F = g.site && g.site.fallback, C = g.known || g.contact || state.tank;
  let R = F ? { x: F.x, z: F.z } : null;
  if (!R) {
    const H = g.kind === 'camp' ? g.home : centre(ms);
    const dx = H.x - C.x, dz = H.z - C.z, L = Math.hypot(dx, dz) || 1, k = g.kind === 'camp' ? 12 : 24;
    R = openSpot(H.x + dx / L * k, H.z + dz / L * k) || openSpot(H.x + dx / L * k * 0.6, H.z + dz / L * k * 0.6) || { x: H.x, z: H.z };
  }
  g.fallTo = R; g.rally = R; g.fellBack = false;
  for (const m of ms) if (!m.fixed && !m.veh) { m.role = 'retreat'; m.roleT = -99; }
  if (bandSeen(g)) say('Radio', 'Ripiegano!', '#9fe3a0');
}
/** The band's morale each tick: shaken (no flanking), retreat, rout, and the chain to the bands near a rout. */
function bandMoraleTick(g, ms) {
  g.mor = bandMorale(g, ms);
  if (!g.alert || g.st === 'rally') return;
  if (g.mor < tune.ai_mor_rout && !g.routT) {
    g.routT = state.t; bandRetreat(g, ms);
    for (const m of ms) if (hasMorale(m) && expOf(m) < 3) { m.mor = Math.min(m.mor ?? 100, tune.mor_break - 1); moraleState(m); }
    if (bandSeen(g)) say('Radio', 'Sono in rotta!', '#9fe3a0');
    const r = bandRep(g) || ms[0];
    for (const o of state.groups) {
      if (o === g || state.t - (o.chainT || -99) < tune.ai_chain_cd) continue;
      const q = bandRep(o); if (!q || Math.hypot(q.x - r.x, q.z - r.z) > tune.ai_chain_r) continue;
      o.chainT = state.t; for (const m of o.members) if (m.alive) moraleHit(m, tune.ai_chain_mor);
    }
    return;
  }
  if (g.mor < tune.ai_mor_retreat && (g.st === 'eng' || g.st === 'search')) bandRetreat(g, ms);
}
/** True when the player sees anyone of the band (the radio and the arrows speak only of what is seen). */
function bandSeen(g) { return g.members.some(m => m.alive && !hiddenFoe(m)); }

// ---- Doctrine: find, fix, flank, finish ------------------------------------------------------------------------------
/** True for the fire base's trades: the machine gun, the sniper, the mortar. */
function bandBaseKind(m) { const w = weapon(UT[m.kind].w); return m.kind === 'r_sniper' || !!w.indirect || !!w.chip; }
/** True for the manoeuvre's trades: rockets, flames, dogs, bombers. */
function bandManKind(m) { const D = ENEMY[m.kind] || {}, w = weapon(UT[m.kind].w); return !!D.rocket || !!D.beast || !!D.charge || w.kind === 'flame'; }
/** The men on foot who take a part (no vehicles, fixed guns or men inside). */
function bandInf(ms) { return ms.filter(m => !m.veh && !m.fixed && !m.inside && m.morS !== 'broken'); }
/** The middle of a few men. */
function centre(ms) { return ms.reduce((a, m) => ({ x: a.x + m.x / ms.length, z: a.z + m.z / ms.length }), { x: 0, z: 0 }); }
/** How suppressed the band's target is (its squad's average, 0-100); a vehicle is never. */
function bandTgtSup(g) {
  const t = g.contact && g.contact.ent; if (!t || !t.alive || t.veh) return 0;
  const ms = t.squad ? alive(t.squad).filter(m => !m.veh && !m.inside) : [t];
  return ms.length ? ms.reduce((a, m) => a + (m.sup || 0), 0) / ms.length : 0;
}
/** The best flank point (section 6.3): ai_flank_tries a side on the arc 70-130 degrees off the front, scored. */
function bandFlankPoint(g, base, man) {
  const T = g.known, bc = centre(base.length ? base : man), mc = centre(man), front = Math.atan2(bc.x - T.x, bc.z - T.z);
  const w = weapon(UT[man[0].kind].w), r = Math.max(10, Math.min(26, w.range * tune.foe_band)), tgt = g.contact && g.contact.ent;
  const A = bandAnchor(g), lim = bandLeash(g), n = tune.ai_flank_tries;
  let best = null;
  for (const side of [1, -1]) for (let k = 0; k < n; k++) {
    const ang = front + side * (70 + 60 * k / Math.max(1, n - 1)) * Math.PI / 180;
    const p = openSpot(T.x + Math.sin(ang) * r, T.z + Math.cos(ang) * r); if (!p) continue;
    if (lim < 999 && Math.hypot(p.x - A.x, p.z - A.z) > lim) continue;
    const cov = coverFrom({ x: p.x, z: p.z, y: hAt(p.x, p.z) }, T.x, T.z) / 2;
    const len = Math.hypot(p.x - mc.x, p.z - mc.z) / 20;
    const ang0 = tgt && tgt.veh ? Math.abs(angDiff(tgt.heading, Math.atan2(p.x - T.x, p.z - T.z))) / Math.PI : Math.abs(angDiff(front, ang)) / Math.PI; // a hull: its side and rear
    let ally = 0; for (const o of state.groups) if (o !== g && o.bplan && o.bplan.pt && Math.hypot(o.bplan.pt.x - p.x, o.bplan.pt.z - p.z) < 14) ally = 1;
    const s = tune.ai_flank_w_cov * cov - tune.ai_flank_w_len * len + tune.ai_flank_w_ang * ang0 - tune.ai_flank_w_ally * ally;
    if (!best || s > best.s) best = { x: p.x, z: p.z, s, side, rel: angDiff(front, ang) };
  }
  return best && best.s >= tune.ai_flank_min ? best : null;
}
/** The band's fight (2 Hz while engaged): fix and flank for the trained, pin and charge for the rabble. */
function bandDoctrine(g, ms) {
  if (!g.known || g.retreat) return;
  const q = g.q || 2, inf = bandInf(ms);
  if (q <= 2) { // the rabble: pin, then charge once the target is pinned or after a while
    g.task = 'inchioda e carica';
    const go = bandTgtSup(g) >= tune.sup_soppresso || state.t - g.stT > tune.ai_fix_wait_s * 1.5;
    for (const m of inf) if (!bandManKind(m) && (m.role === 'pin' || m.role === 'charge' || m.role === 'flank')) { const r = go ? 'charge' : 'pin'; if (m.role !== r) { m.role = r; m.roleT = -99; } }
    if (go && !g.chargeSaid && bandSeen(g)) { g.chargeSaid = true; say('Radio', 'Caricano!', '#ff9a7a'); }
    return;
  }
  if (inf.length < 4 || g.mor < tune.ai_mor_shaken || !led(g)) { // too few, shaken or leaderless: pin only
    g.task = g.mor < tune.ai_mor_shaken ? 'scossa: inchioda' : !led(g) ? 'senza capo: tiene' : 'inchioda';
    for (const m of inf) if (m.role === 'wait' || (m.role === 'flank' && g.bplan)) { m.role = 'pin'; m.roleT = -99; }
    if (g.bplan) g.bplan.pt = null;
    return;
  }
  let D = g.bplan;
  const T = g.known;
  if (!D || (D.ph !== 'fix' && Math.hypot(T.x - D.T0.x, T.z - D.T0.z) > 15 && state.t - D.t0 > 10)) { // a new fight, or the target moved off: fix again
    const base = [], man = [];
    const rifles = inf.filter(m => !bandBaseKind(m) && !bandManKind(m));
    for (const m of inf) if (bandBaseKind(m)) base.push(m); else if (bandManKind(m)) man.push(m);
    rifles.forEach((m, i) => (i % 2 ? man : base).push(m));
    if (!man.length && base.length > 2) man.push(base.pop());
    D = g.bplan = { ph: 'fix', t0: state.t, T0: { x: T.x, z: T.z }, base: new Set(base.map(m => m.id)), man: new Set(man.map(m => m.id)), pt: null, said: false };
    D.pt = man.length ? bandFlankPoint(g, base, man) : null;
    for (const m of inf) {
      if (D.base.has(m.id)) { if (m.role !== 'rocket') m.role = 'pin'; }
      else if (m.role !== 'rocket') m.role = D.pt ? 'wait' : 'pin';
      m.flankN = null; m.docArr = false; m.roleT = -99;
    }
  }
  const man = inf.filter(m => D.man.has(m.id));
  for (const m of inf) { // each tick the parts stand (the old plan's roles, tactics.js groupPlan, would undo them)
    if (m.role === 'rocket' || m.role === 'retreat' || m.role === 'assault') continue;
    const want = !D.man.has(m.id) || !D.pt || m.docArr || D.ph === 'finish' ? 'pin' : D.ph === 'fix' ? 'wait' : 'flank';
    if (m.role !== want) { m.role = want; m.roleT = -99; m.flankN = null; }
  }
  if (D.ph === 'fix') {
    g.task = D.pt ? 'inchioda, la manovra aspetta' : 'inchioda (nessun aggiramento)';
    if (D.pt && (bandTgtSup(g) >= tune.sup_soppresso || state.t - D.t0 > tune.ai_fix_wait_s)) {
      D.ph = 'flank'; D.t1 = state.t;
      for (const m of man) if (m.role !== 'rocket') { m.role = 'flank'; m.roleT = -99; }
    }
  } else if (D.ph === 'flank') {
    g.task = 'aggira ' + (D.pt.rel < 0 ? 'a destra' : 'a sinistra');
    const there = man.filter(m => m.docArr || Math.hypot(m.x - D.pt.x, m.z - D.pt.z) < 5).length;
    if (there * 2 >= man.length || state.t - D.t1 > tune.ai_flank_go_s) { D.ph = 'finish'; for (const m of man) if (m.role === 'flank') { m.role = 'pin'; m.roleT = -99; } }
  } else g.task = 'finisce dal fianco';
  // the radio: our side hears it only when a man of the manoeuvre is seen on the move
  if (D.ph === 'flank' && !D.said && man.some(m => !hiddenFoe(m))) {
    D.said = true;
    const t = g.contact && g.contact.ent, who = t && t.squad ? t.squad.name : 'Radio';
    say(who, 'Ci aggirano ' + (D.pt.rel < 0 ? 'a destra' : 'a sinistra') + '!', '#ff9a7a');
  }
}
/** The fire base fires blind on the last known point (each step): its rounds need not hit, only pass near. */
function bandAreaFire(g, dt) {
  const D = g.bplan; if (!D || !g.known || D.ph === 'finish' || state.t - D.t0 > tune.ai_suppress_s) { g.fan = null; return; }
  if (bandTgtSup(g) >= tune.sup_inchiodato) { g.fan = null; return; }
  const A = g.known; let n = 0;
  for (const m of g.members) {
    if (!m.alive || !D.base.has(m.id) || m.moving || m.inside || m.morS === 'broken' || pinned(m)) continue;
    const w = weapon(UT[m.kind].w); if (w.kind !== 'bullet' || w.special) continue;
    if ((m.x - A.x) ** 2 + (m.z - A.z) ** 2 > w.range * w.range) continue;
    n++;
    if (m.target && m.target.alive && state.t - (m.firedT || -99) < w.rate * 2) continue; // he sees something: he fires at it
    m.blindT = (m.blindT || 0) - dt; if (m.blindT > 0) continue;
    m.blindT = w.rate * (1.2 + rng() * 0.5);
    m.heading = Math.atan2(A.x - m.x, A.z - m.z); m.firedT = state.t; m.recoil = 1;
    const mx = m.x + Math.sin(m.heading) * 0.6, mz = m.z + Math.cos(m.heading) * 0.6, my = m.y + eyeH(m) - 0.2;
    const sp = tune.supp_area_r, tx = A.x + (rng() - 0.5) * sp * 1.2, tz = A.z + (rng() - 0.5) * sp * 1.2, ty = hAt(tx, tz) + 0.3 + rng() * 1.2;
    const sh = structShot(mx, my, mz, tx, ty, tz, w.heavy, 2, null);
    tracer(mx, my, mz, sh.x, sh.y, sh.z, sideCol(1));
    supNear(sh.x, sh.z, w.chip ? 'mg' : 'rifle', m, tune.supp_area_r); // fire on an area: whoever is in it keeps his head down
    sfx(w.snd || 'small', m.x, m.z);
  }
  g.fan = n ? { t: state.t } : null;
}

// ---- Suppression: one meter, both sides -------------------------------------------------------------------------------
/** True for a man the meter can fill (no vehicles, the tank, practice targets or dogs). */
function supable(e) { return !!e && e.alive && !e.veh && !e.inside && e.kind !== 'tank' && !e.dummy && !(e.team && ENEMY[e.kind] && ENEMY[e.kind].beast); }
/** Pinned: the meter at sup_inchiodato or over. */
function pinned(e) { return !!tune.ai_band && (e.sup || 0) >= tune.sup_inchiodato; }
/** amt into e's meter: heavy or light cover against src keeps part out, each rank a little more. */
function supAdd(e, amt, src, kind) {
  if (!supable(e) || amt <= 0) return;
  let k = 1;
  if (src) { const c = e.garrison ? 2 : coverFrom(e, src.x, src.z); k = c === 2 ? tune.sup_cover_heavy : c === 1 ? tune.sup_cover_light : 1; }
  k *= Math.max(0.3, 1 - expOf(e) * tune.sup_rank_k);
  const was = e.sup || 0; e.sup = Math.min(100, was + amt * k); e.supHitT = state.t;
  if (src) { e.supBy = kind; e.supSide = src.team; }
  if (e.team === 1 && state.t - (e.supTxtT || -99) > 2) {
    if (was < tune.sup_inchiodato && e.sup >= tune.sup_inchiodato) { e.supTxtT = state.t; floatText(e.x, e.y + 2.4, e.z, 'inchiodato', '#ffb070'); }
    else if (was < tune.sup_soppresso && e.sup >= tune.sup_soppresso) { e.supTxtT = state.t; floatText(e.x, e.y + 2.4, e.z, 'soppresso', '#9fd8ff'); }
  }
}
/** A round of kind ('rifle', 'mg') passing at (x,z): every man of the other side within r (sup_near) takes it. */
function supNear(x, z, kind, src, r) {
  if (!tune.ai_band) return;
  const R = r || tune.sup_near, amt = tune['sup_' + kind] || 0;
  for (const e of state.ents) {
    if (!supable(e) || (src && e.team === src.team)) continue;
    if ((e.x - x) ** 2 + (e.z - z) ** 2 <= R * R) supAdd(e, amt, src, kind);
  }
}
/** A blast at (x,z) of round p: sup_cannon (a gun's shell) or sup_frag, times how near, within its reach. */
function supBlast(p, x, z) {
  if (!tune.ai_band) return;
  const cannon = p.kind === 'shell', amt = cannon ? tune.sup_cannon : tune.sup_frag, R = (p.blast || 1) * 3.6 + tune.sup_near;
  const team = p.team ?? (p.owner && p.owner.team);
  for (const e of state.ents) {
    if (!supable(e) || (team != null && e.team === team)) continue;
    const d = Math.hypot(e.x - x, e.z - z); if (d < R) supAdd(e, amt * (1 - d / R), { x, z, team }, cannon ? 'cannon' : 'frag');
  }
}
/** Each step: the meters drain after sup_recover_after; a pinned man loses heart. */
function supStep(dt) {
  for (const e of state.ents) {
    if (!e.sup) continue;
    if (!e.alive) { e.sup = 0; continue; }
    if (state.t - (e.supHitT || -99) > tune.sup_recover_after) e.sup = Math.max(0, e.sup - tune.sup_recover * dt);
    if (e.sup >= tune.sup_inchiodato) moraleHit(e, tune.sup_pin_mor * dt);
  }
}
/**
 * A pinned man does not move (unitstep.js updateUnits): down where he is, unless he lies in the open, when he crawls
 * once to the nearest cover. True when it stopped him.
 */
function pinnedHold(e) {
  if (!pinned(e) || e.veh || e.garrison || e.rideOn || e.morS === 'broken') return false;
  if (e.crawl && state.t - e.crawl < 4 && e.path && e.pi < e.path.length) return false; // crawling to cover
  if (!e.inCover && state.t - (e.crawl || -99) > 6) {
    const f = nearestEnemyTo(e.x, e.z, e.team, 40), dx = f ? f.x - e.x : 0, dz = f ? f.z - e.z : 1, L = Math.hypot(dx, dz) || 1;
    const sp = findCoverSpots(e.x, e.z, 1, { x: dx / L, z: dz / L }, 3);
    e.crawl = state.t;
    if (sp.length) { setDest(e, sp[0].x + 0.5, sp[0].z + 0.5); return false; }
  }
  if (e.path || e.moving) { e.path = null; e.moving = false; }
  return true;
}
/** Our squads: "soppresso" and "inchiodato" over the squad when it crosses, and the radio when a machine gun pins it. */
function supSquads() {
  for (const sq of state.squads) {
    const ms = alive(sq).filter(m => !m.veh && !m.inside); if (!ms.length) continue;
    const s = ms.reduce((a, m) => a + (m.sup || 0), 0) / ms.length, was = sq.supS || 0;
    const st = s >= tune.sup_inchiodato ? 2 : s >= tune.sup_soppresso ? 1 : 0; sq.supAvg = s;
    if (st > was) {
      const c = centre(ms), y = hAt(c.x, c.z) + 2.8;
      floatText(c.x, y, c.z, st === 2 ? 'inchiodato' : 'soppresso', st === 2 ? '#ff8a6a' : '#f0c040');
      if (st === 2 && state.t - (sq.pinSayT || -99) > 20) {
        sq.pinSayT = state.t;
        const mg = ms.filter(m => m.supSide === 1 && m.supBy === 'mg').length * 2 >= ms.length;
        say(sq.name, mg ? 'Mitragliatrice nemica ci inchioda!' : 'Siamo inchiodati!', '#ff9a7a');
      }
    }
    sq.supS = st;
  }
}

// ---- The step ----------------------------------------------------------------------------------------------------------
/** One band's tick (2 Hz, round robin): look, remember, morale, doctrine. */
function bandTick(g) {
  const ms = g.members.filter(m => m.alive && m.surr == null);
  if (!ms.length || !isBand(g)) return;
  if (!g.st) g.st = g.alert ? 'eng' : 'calm';
  const tk = state.tank, r = bandRep(g);
  const awake = g.alert || g.st === 'sus' || (r && (r.x - tk.x) ** 2 + (r.z - tk.z) ** 2 < 110 * 110) || state.squads.some(sq => alive(sq).some(m => (m.x - r.x) ** 2 + (m.z - r.z) ** 2 < 60 * 60));
  if (awake) bandLook(g, ms);
  if (g.retreat && g.st !== 'retreat') bandSet(g, 'retreat'); // the old plan's fall back (tactics.js groupPlan)
  if (g.st === 'retreat' && !g.retreat) { bandSet(g, 'rally'); g.rallyT = state.t; } // there, or out of time: it regroups
  if (g.st === 'eng' && state.t - g.seenT > tune.ai_lose_s) bandSet(g, 'search');
  else if (g.st === 'search' && state.t - g.stT > tune.ai_search_s) bandCalm(g);
  else if (g.st === 'sus' && state.t - g.stT > tune.ai_sus_s) bandCalm(g);
  else if (g.st === 'rally') {
    const hit = ms.some(m => state.t - (m.morHitT || -99) < tune.ai_regroup_s || state.t - (m.supHitT || -99) < tune.ai_regroup_s);
    if (!hit && state.t - g.rallyT > tune.ai_regroup_s) { // regrouped: it defends here
      const c = centre(ms); g.home = { x: c.x, z: c.z }; g.defend = true; g.routT = null; g.chargeSaid = false;
      ms.forEach((m, i) => { m.homeSpot = spotNear(c.x, c.z, i); if (m.role === 'retreat') m.role = 'pin'; });
      if (bandSeen(g)) say('Radio', 'I predoni si riorganizzano e tengono la posizione.', '#ffd36a');
      if (state.t - g.seenT < tune.ai_lose_s) bandSet(g, 'eng'); else bandCalm(g);
    }
  }
  bandMoraleTick(g, ms);
  if (g.st === 'eng') bandDoctrine(g, ms); else { g.task = BAND_NAME[g.st] || g.st; g.fan = null; }
}
on('playStep', dt => {
  if (!tune.ai_band || !state.groups) return;
  const n = (state.bandTick = (state.bandTick || 0) + 1), G = state.groups;
  for (let i = 0; i < G.length; i++) if ((i + n) % 30 === 0) bandTick(G[i]); // each band every half second, spread over the steps
  for (const g of G) if (g.st === 'eng' && g.bplan) bandAreaFire(g, dt);
  supStep(dt);
  if (n % 15 === 0) {
    supSquads();
    const tk = state.tank; if (tk && tk.alive && tankFast() && Math.abs(tk.speed || 0) > 3) bandNoise(tk.x, tk.z, 'engine');
  }
});
on('playStep', () => { if (pressed('F3')) { hit.delete('F3'); state.bandDbg = !state.bandDbg; say('Radio', state.bandDbg ? 'F3: le sfere delle bande dell\'Orda.' : 'F3 chiuso.', '#c8a0ff'); } });

// ---- What the player sees (hud.js drawHUD) -----------------------------------------------------------------------------
/** A ring on the ground round (x,z), drawn on the HUD. */
function bandRing(x, z, r, col, dash, w) {
  ctx.save(); ctx.strokeStyle = col; ctx.lineWidth = w || 1.5; ctx.setLineDash(dash || []); ctx.beginPath();
  let on = false;
  for (let i = 0; i <= 48; i++) {
    const a = i / 48 * Math.PI * 2, px = x + Math.sin(a) * r, pz = z + Math.cos(a) * r, p = toScreen(px, hAt(px, pz) + 0.3, pz);
    if (!p.on) { on = false; continue; }
    if (on) ctx.lineTo(p.x, p.y); else ctx.moveTo(p.x, p.y); on = true;
  }
  ctx.stroke(); ctx.restore();
}
/** A line on the ground from a to b (an arrowhead at b with head). */
function bandLine(a, b, col, dash, head, w) {
  const p = toScreen(a.x, hAt(a.x, a.z) + 0.5, a.z), q = toScreen(b.x, hAt(b.x, b.z) + 0.5, b.z); if (!p.on || !q.on) return;
  ctx.save(); ctx.strokeStyle = col; ctx.fillStyle = col; ctx.lineWidth = w || 2.5; ctx.setLineDash(dash || []);
  ctx.beginPath(); ctx.moveTo(p.x, p.y); ctx.lineTo(q.x, q.y); ctx.stroke(); ctx.setLineDash([]);
  if (head) { const a2 = Math.atan2(q.y - p.y, q.x - p.x); ctx.beginPath(); ctx.moveTo(q.x, q.y); ctx.lineTo(q.x - Math.cos(a2 - 0.45) * 13, q.y - Math.sin(a2 - 0.45) * 13); ctx.lineTo(q.x - Math.cos(a2 + 0.45) * 13, q.y - Math.sin(a2 + 0.45) * 13); ctx.closePath(); ctx.fill(); }
  ctx.restore();
}
/** A suppression bar under a man (F3, and always under ours while it is up). */
function supBar(e) {
  const p = toScreen(e.x, surfaceY(e.x, e.z) + 0.3, e.z); if (!p.on) return;
  ctx.fillStyle = 'rgba(0,0,0,0.6)'; ctx.fillRect(p.x - 10, p.y + 4, 20, 3);
  ctx.fillStyle = e.sup >= tune.sup_inchiodato ? '#ff7a5a' : e.sup >= tune.sup_soppresso ? '#f0c040' : '#9fd8ff'; ctx.fillRect(p.x - 10, p.y + 4, 20 * e.sup / 100, 3);
}
/** The band's symbol, its intentions when seen, and with F3 its spheres and task. */
function bandHud() {
  if (!tune.ai_band || !state.groups) return;
  const dbg = state.bandDbg, tk = state.tank;
  if (dbg && tk) { // the hearing rings round the tank: a band whose man stands inside hears it
    bandRing(tk.x, tk.z, tune.ai_hear_gun, 'rgba(255,140,90,0.35)', [10, 8]);
    bandRing(tk.x, tk.z, tune.ai_hear_mg, 'rgba(255,200,90,0.35)', [10, 8]);
    bandRing(tk.x, tk.z, tune.ai_hear_engine, 'rgba(160,200,255,0.4)', [10, 8]);
  }
  // F3 reads the three bands nearest the middle of the view, within 90 m (all of them at once is a tangle)
  const near = dbg ? new Set(state.groups.map(g => [g, bandRep(g)]).filter(([g, r]) => r && isBand(g) && (r.x - cam.x) ** 2 + (r.z - cam.z) ** 2 < 90 * 90)
    .sort((a, b) => ((a[1].x - cam.x) ** 2 + (a[1].z - cam.z) ** 2) - ((b[1].x - cam.x) ** 2 + (b[1].z - cam.z) ** 2)).slice(0, 3).map(a => a[0])) : null;
  for (const g of state.groups) {
    const ms = g.members.filter(m => m.alive && m.surr == null); if (!ms.length || !isBand(g)) continue;
    const r = bandRep(g), seen = ms.some(m => !hiddenFoe(m)), dbgG = dbg && near.has(g);
    if (!seen && !dbgG) continue;
    const D = g.bplan;
    if (D && D.pt && D.ph === 'flank' && (dbgG || ms.some(m => D.man.has(m.id) && !hiddenFoe(m)))) { // the flank arrow, only when the manoeuvre is seen
      const man = ms.filter(m => D.man.has(m.id)); if (man.length) bandLine(centre(man), D.pt, 'rgba(255,70,50,0.85)', [9, 7], true);
    }
    if (g.fan && g.known && D && (dbgG || ms.some(m => D.base.has(m.id) && !hiddenFoe(m)))) { // the fire base's fan on the area it suppresses
      const base = ms.filter(m => D.base.has(m.id)); if (base.length) {
        const c = centre(base), A = g.known, p = toScreen(c.x, hAt(c.x, c.z) + 1, c.z), ang = Math.atan2(A.x - c.x, A.z - c.z), s = tune.supp_area_r;
        const l = toScreen(A.x + Math.cos(ang) * s, hAt(A.x, A.z) + 0.4, A.z - Math.sin(ang) * s), rr = toScreen(A.x - Math.cos(ang) * s, hAt(A.x, A.z) + 0.4, A.z + Math.sin(ang) * s);
        if (p.on && l.on && rr.on) { ctx.save(); ctx.fillStyle = 'rgba(255,150,50,0.16)'; ctx.strokeStyle = 'rgba(255,150,50,0.55)'; ctx.lineWidth = 1.5; ctx.beginPath(); ctx.moveTo(p.x, p.y); ctx.lineTo(l.x, l.y); ctx.lineTo(rr.x, rr.y); ctx.closePath(); ctx.fill(); ctx.stroke(); ctx.restore(); }
      }
    }
    // the symbol over the leader (or the first of them the player sees)
    const who = r && !hiddenFoe(r) ? r : ms.find(m => !hiddenFoe(m)) || (dbgG ? r : null);
    if (who && g.st && g.st !== 'calm' && g.st !== 'rally') {
      const p = toScreen(who.x, surfaceY(who.x, who.z) + 0.5 + 1.8 * figScale(who), who.z);
      if (p.on) {
        const y = p.y - (who.leader ? 26 : 16);
        if (g.st === 'sus') text('?', p.x, y, 26, '#ffd84a');
        else if (g.st === 'eng') text('!', p.x, y, 26, '#ff4a3a');
        else if (g.st === 'search') text('?', p.x, y, 26, '#ff4a3a');
        else if (g.st === 'retreat') text('⬅', p.x, y, 18, '#ffffff');
      }
    }
    if (!dbgG || !r) continue;
    // F3: the spheres of the band (its representative), its cone, leash, contact, suspicion and task
    const S = bandSight(r);
    bandRing(r.x, r.z, S, 'rgba(255,255,255,0.55)');
    bandRing(r.x, r.z, S * tune.ai_notice_k, 'rgba(255,216,74,0.6)', [6, 5]);
    if (!g.alert && g.kind !== 'ambush' && tune.ai_fov_deg < 360) { const h = bandLookDir(r), c = tune.ai_fov_deg * Math.PI / 360; for (const s of [-1, 1]) bandLine(r, { x: r.x + Math.sin(h + s * c) * S, z: r.z + Math.cos(h + s * c) * S }, 'rgba(255,255,255,0.45)', [4, 4], false, 1.5); }
    const lim = bandLeash(g); if (lim < 999) { const A = bandAnchor(g); bandRing(A.x, A.z, lim, 'rgba(110,170,255,0.6)', [3, 6]); }
    if (g.susPt && g.st === 'sus') { const p = toScreen(g.susPt.x, hAt(g.susPt.x, g.susPt.z) + 0.5, g.susPt.z); if (p.on) text('?', p.x, p.y, 16, '#ffd84a'); }
    if (g.known && g.alert) { const p = toScreen(g.known.x, hAt(g.known.x, g.known.z) + 0.5, g.known.z); if (p.on) text('✕', p.x, p.y, 16, '#ff4a3a'); }
    if (g.heard && state.t - g.heard.t < 3) { const p = toScreen(g.heard.x, hAt(g.heard.x, g.heard.z) + 0.5, g.heard.z); if (p.on) text('♪ ' + g.heard.kind, p.x, p.y - 12, 12, '#a0c8ff'); }
    if (D && D.pt) bandRing(D.pt.x, D.pt.z, 2, 'rgba(255,70,50,0.9)', null, 2.5);
    if (g.rally && (g.st === 'retreat' || g.st === 'rally')) bandRing(g.rally.x, g.rally.z, 3, 'rgba(255,255,255,0.8)', [4, 3], 2);
    for (const m of ms) if ((m.sup || 0) > 1) supBar(m);
    const p = toScreen(r.x, surfaceY(r.x, r.z) + 3.4, r.z);
    if (p.on) {
      const ln = [`${g.kind} q${g.q || 2} · ${BAND_NAME[g.st] || g.st}`, g.task || '', `morale ${Math.round(g.mor ?? 100)} · ${ms.length} uomini`];
      ctx.save(); ctx.font = `11px ${FONT}`; const wd = Math.max(...ln.map(s => ctx.measureText(s).width)) + 10;
      rrect(p.x - wd / 2, p.y - 92, wd, 42, 4, 'rgba(10,8,6,0.72)', null); // above the symbol
      ln.forEach((s, i) => text(s, p.x, p.y - 80 + i * 13, 11, i ? '#e8dcc8' : '#ffd36a'));
      ctx.restore();
    }
  }
  for (const e of state.ents) if (e.alive && e.team === 0 && (e.sup || 0) > (dbg ? 1 : 10) && supable(e)) supBar(e); // ours: the bar under him while it is up
}
