// PROTOTYPE - NOT FOR PRODUCTION
// Question: guidare il carro, anticipare la torretta lenta e dirigere squadre fragili entro il raggio radio su un terreno che si sbriciola è divertente per un run da 15-20 minuti?
// Date: 2026-11-30
// The tank and its infantry look after each other (iteration 153, design/vehicle-modules-v2.md; the director: "la fanteria
// va in esplorazione davanti, protegge il carro; il carro protegge la fanteria"). Avanti in ricognizione: a squad goes
// recon_ahead metres before the tank, quiet and cover to cover, and stops at the first contact to report it; a squad
// pinned down asks the tank for fire on who pins it, marked on the ground and the minimap.
'use strict';

/** Avanti in ricognizione: the squad goes ahead of the tank, quietly, and stops in cover at the first contact. */
function orderRecon(sq) {
  leaveBuilding(sq);
  for (const m of alive(sq)) if (m.rideOn && m.rideOn.squad !== sq) dismount(m);
  sq.order = { t: 'recon' }; sq.tick = 0;
  say(sq.name, 'Ricevuto, andiamo avanti in ricognizione. Vi diciamo cosa troviamo.', '#9fd8ff');
}
/** True while a soldier is on recon and has not met the enemy yet: he moves quietly (squads.js stealthy, entities.js speed). */
function onRecon(o) { const r = o.squad && o.squad.order; return !!(r && r.t === 'recon' && !r.halt); }
/** The recon squad's tick (squads.js squadUpkeep): ahead of the tank in cover; at contact, down and report. */
function reconUpkeep(sq, ms) {
  const tk = state.tank, o = sq.order;
  // the enemy any of them sees (not one still hidden): the nearest
  let foe = null, fd = 1e9;
  for (const e of state.ents) {
    if (!e.alive || e.team !== 1 || hiddenFoe(e)) continue;
    for (const m of ms) { const d = dist2(m, e); if (d < fd && d < sightOf(m) ** 2 && canSee(m, e)) { fd = d; foe = e; } }
  }
  if (foe) {
    o.seenT = state.t;
    if (!o.halt) {
      o.halt = true;
      for (const m of ms) if (!m.task) m.path = null;
      const near = state.ents.filter(e => e.alive && e.team === 1 && !hiddenFoe(e) && dist2(e, foe) < 25 * 25);
      const d = Math.round(Math.hypot(foe.x - tk.x, foe.z - tk.z) / 5) * 5;
      say(sq.name, 'Contatto! ' + (near.length > 1 ? near.length + ' nemici' : UT[foe.kind].name.toLowerCase()) + ' a ore ' + clockTo(foe.x, foe.z) + ', ' + d + ' m dal carro. Ci fermiamo al coperto.', '#ffd36a');
      mark(foe.x, foe.z, 0xffd36a); sfx('radio');
      // into the nearest cover, facing it
      const inf = ms.filter(m => !m.veh); if (!inf.length) return;
      const spots = coverSpotsAt(inf[0].x, inf[0].z, inf.length, { x: foe.x - inf[0].x, z: foe.z - inf[0].z }, true);
      inf.forEach((m, i) => { const s = spots[i]; if (s && Math.hypot(s.x - m.x, s.z - m.z) < 8) setDest(m, s.x, s.z); });
    }
    return;
  }
  if (o.halt) { // quiet for recon_resume seconds: on again
    if (state.t - (o.seenT || 0) < tune.recon_resume) return;
    o.halt = false; o.ax = null; say(sq.name, 'Zona libera, proseguiamo.', '#9fd8ff');
  }
  // the point ahead of the tank; a new one only when the tank has moved on
  const ax = tk.x + Math.sin(tk.heading) * tune.recon_ahead, az = tk.z + Math.cos(tk.heading) * tune.recon_ahead;
  if (o.ax != null && Math.hypot(ax - o.ax, az - o.az) < tune.recon_step) return;
  o.ax = ax; o.az = az;
  const P = openSpot(ax, az) || { x: ax, z: az }, inf = ms.filter(m => !m.veh);
  const spots = inf.length ? coverSpotsAt(P.x, P.z, inf.length, { x: Math.sin(tk.heading), z: Math.cos(tk.heading) }, false) : [];
  inf.forEach((m, i) => { if (m.task || m.morS === 'broken') return; const s = spots[i] || { x: P.x + (i % 3 - 1) * 2, z: P.z + ((i / 3) | 0) * 2 }; setDest(m, s.x, s.z); });
  ms.filter(m => m.veh).forEach(v => setDest(v, P.x - Math.sin(tk.heading) * 8, P.z - Math.cos(tk.heading) * 8)); // its vehicle a little behind its men
}

/**
 * A squad pinned down (half its men or more suppressed) asks the tank for fire on who pins it, every callfire_cd at
 * most: the radio names him and his hour, a mark goes on the ground and a ring on the minimap for callfire_keep s.
 */
function callFireStep() {
  const tk = state.tank; if (!tk || !tk.alive) return;
  for (const sq of state.squads) {
    const ms = alive(sq).filter(m => !m.veh && !m.inside); if (!ms.length || !inRadio(sq)) continue;
    if (state.t - (sq.callT || -99) < tune.callfire_cd) continue;
    if (ms.filter(m => suppressed(m)).length < Math.ceil(ms.length / 2)) continue;
    // who pins them: one that shot at them lately, seen, the nearest
    let foe = null, fd = 1e9;
    for (const m of ms) { const s = m.shotBy; if (s && s.alive && s.team === 1 && !hiddenFoe(s) && state.t - (m.shotT || -99) < 6) { const d = dist2(m, s); if (d < fd) { fd = d; foe = s; } } }
    if (!foe) continue;
    sq.callT = state.t; foe.callFireT = state.t; foe.callSq = sq;
    const d = Math.round(Math.hypot(foe.x - tk.x, foe.z - tk.z) / 5) * 5;
    say(sq.name, 'Siamo inchiodati! Chiediamo fuoco su ' + UT[foe.kind].name.toLowerCase() + ', ore ' + clockTo(foe.x, foe.z) + ', ' + d + ' m.', '#ff9a7a');
    mark(foe.x, foe.z, 0xff6a4a);
  }
}
/** The minimap ring over each enemy someone asked fire on (hud.js minimap, world coordinates, k its scale). */
function callFireMinimap(k) {
  ctx.save(); ctx.strokeStyle = '#ff6a4a'; ctx.lineWidth = 2 / k;
  for (const e of state.ents) {
    if (!e.alive || !e.callFireT || state.t - e.callFireT > tune.callfire_keep || hiddenFoe(e)) continue;
    ctx.beginPath(); ctx.arc(e.x, e.z, (5 + Math.sin(state.t * 8) * 1.5) / k * 1.5, 0, Math.PI * 2); ctx.stroke();
  }
  ctx.restore();
}
on('kill', (e, src) => { // the fire asked for, answered
  if (!e.callFireT || state.t - e.callFireT > tune.callfire_keep || !e.callSq || !src || src.kind !== 'tank') return;
  say(e.callSq.name, 'Colpito! Grazie, carro.', '#9fe3a0');
});
on('playStep', () => {
  if (!state.tank || state.test) return;
  if ((state.cfTick = (state.cfTick || 0) + 1) % 30) return; // twice a second
  callFireStep();
});
