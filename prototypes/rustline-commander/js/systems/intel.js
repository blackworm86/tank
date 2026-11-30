// PROTOTYPE - NOT FOR PRODUCTION
// Question: guidare il carro, anticipare la torretta lenta e dirigere squadre fragili entro il raggio radio su un terreno che si sbriciola è divertente per un run da 15-20 minuti?
// Date: 2026-11-30
// Reasoned exploration and the signs before contact (iterations 148, 150 and 152; design "Mappe e IA", approved by the
// director: "dovremmo ispirarci a come Zelda breath of the wild invita il giocatore a esplorare - l'esplorazione
// dovrebbe essere incentivata; una esplorazione ragionata però, usando quando possibile movimento cauto, esploratori o
// altri sistemi"). What a sector shows before a fight: a camp's smoke over the trees, voices and engines picked up on
// the radio as a "?" on the minimap, the overlooks (natural heights) a tank or a scout climbs to see the land round,
// caches off the road, and the mines and bombs on the road that a scout or an engineer finds before a hull does.
'use strict';

/** The sector's intelligence state, made fresh with each map (world.tac, js/systems/tacmap.js). */
function intel() {
  const T = world.tac;
  if (!state.intel || state.intel.tac !== T) {
    state.intel = { tac: T, hints: [], t: 0, smokeT: 0, mineT: 0, overT: new Map(), mines: [], caches: [] };
    if (T) {
      for (const m of T.mines) state.intel.mines.push({ x: m.x, z: m.z, kind: m.kind, seen: false, dead: false });
      for (const c of T.caches) {
        state.pickups.push({ x: c.x, z: c.z, value: tune.cache_scrap, taken: false, cache: true });
        dropAmmo(c.x + 1.2, c.z, 6, 1); dropLoot(c.x - 1.2, c.z, 0.6);
        state.intel.caches.push({ x: c.x, z: c.z, found: false });
      }
    }
  }
  return state.intel;
}
/** The hour on the clock from the tank to (x,z), its nose at 12. */
function clockTo(x, z) {
  const tk = state.tank, rel = angDiff(tk.heading, Math.atan2(x - tk.x, z - tk.z));
  return ((Math.round(-rel / (Math.PI / 6)) % 12) + 12) % 12 || 12;
}
/** The listeners and spotters: the tank and our men in radio reach (scouts and snipers always). */
function intelEyes() { const tk = state.tank; return state.ents.filter(f => f.alive && f.team === 0 && !f.inside && (f === tk || heardAt(f))); }

// ---- 148: the signs before contact ---------------------------------------------------------------------------------
/** Smoke from every camp still held, a column seen over the trees from far away. */
function campSmoke(I, dt) {
  I.smokeT -= dt; if (I.smokeT > 0) return; I.smokeT = tune.camp_smoke_t;
  for (const g of state.groups) {
    if (g.kind !== 'camp' || g.cleared || !g.members.some(m => m.alive)) continue;
    const x = g.home.x + (rng() - 0.5) * 2, z = g.home.z + (rng() - 0.5) * 2;
    state.fx.push({ kind: 'smoke', x, y: hAt(x, z) + 2.5, z, t: 0, life: 7, s: 2.2, rise: 3.2, col: 0x4e4a44 });
  }
}
/**
 * Voices, engines, a radio: a group not yet alerted is heard before it is seen. Within intel_hear of the tank (a scout
 * hears farther), once: the radio says what and where, and a "?" stands on the minimap. An ambush is quiet: only a
 * scout picks it up, and closer.
 */
function interceptStep(I) {
  const eyes = intelEyes(); if (!eyes.length) return;
  for (const g of state.groups) {
    if (g.heard || g.alert || g.cleared) continue;
    const ms = g.members.filter(m => m.alive); if (!ms.length || ms.some(m => m.seen)) continue;
    const cx = ms.reduce((s, m) => s + m.x, 0) / ms.length, cz = ms.reduce((s, m) => s + m.z, 0) / ms.length;
    const base = tune.intel_hear * (g.kind === 'camp' ? 1 : g.kind === 'ambush' ? 0.45 : 0.75);
    const who = eyes.find(f => (g.kind !== 'ambush' || f.kind === 'scout') && Math.hypot(f.x - cx, f.z - cz) < base * (f.kind === 'scout' ? tune.intel_scout_k : 1));
    if (!who) continue;
    g.heard = true;
    const hx = cx + (rng() - 0.5) * 12, hz = cz + (rng() - 0.5) * 12, d = Math.round(Math.hypot(hx - state.tank.x, hz - state.tank.z) / 10) * 10;
    I.hints.push({ x: hx, z: hz, g, t: state.t });
    const what = g.kind === 'camp' ? 'voci e un generatore' : g.kind === 'ambush' ? 'qualcuno appostato, in silenzio' : (ms.some(m => m.veh) ? 'motori' : 'passi e voci');
    say(who === state.tank ? 'Radio' : (who.squad ? who.squad.name : 'Esploratore'), 'Sento ' + what + ' a ore ' + clockTo(hx, hz) + ', circa ' + d + ' m.', '#ffd36a');
    if (who !== state.tank) giveXp(who, tune.xp_spot * 0.5);
  }
}

// ---- 150: the overlooks, the caches, the quiet tank ----------------------------------------------------------------
/**
 * An overlook (a natural height, js/systems/tacmap.js) a tank or one of our men stands on for overlook_time seconds:
 * the land round it is explored to overlook_reveal, and the camps, groups and caches within it are marked.
 */
function overlookStep(I, dt) {
  const T = I.tac; if (!T) return;
  const eyes = intelEyes();
  for (const o of T.overlooks) {
    if (o.used) continue;
    const on = eyes.find(f => Math.hypot(f.x - o.x, f.z - o.z) < tune.overlook_r && (f.y ?? 0) >= o.h - 1.2);
    const t = on ? (I.overT.get(o) || 0) + dt : 0; I.overT.set(o, t);
    if (!on || t < tune.overlook_time) continue;
    o.used = true;
    const R = tune.overlook_reveal; revealAround(o.x, o.z, R);
    let camps = 0, groups = 0, caches = 0;
    for (const c of world.sites.camps) if (!c.cleared && Math.hypot(c.x - o.x, c.z - o.z) < R * 1.3) { c.spotted = true; camps++; }
    for (const g of state.groups) {
      if (g.kind === 'camp' || g.cleared || g.alert) continue;
      const m = g.members.find(q => q.alive); if (!m || Math.hypot(m.x - o.x, m.z - o.z) > R) continue;
      if (g.kind === 'ambush' && on.kind !== 'scout') continue; // a hidden post shows only to a scout's eye
      g.heard = true; I.hints.push({ x: m.x, z: m.z, g, t: state.t, sure: true }); groups++;
    }
    for (const c of I.caches) if (!c.found && Math.hypot(c.x - o.x, c.z - o.z) < R) { c.found = true; caches++; }
    for (const mn of I.mines) if (!mn.seen && on.kind === 'scout' && Math.hypot(mn.x - o.x, mn.z - o.z) < R * 0.6) mineSeen(mn, on);
    const parts = [camps && camps + (camps > 1 ? ' campi' : ' campo'), groups && groups + (groups > 1 ? ' gruppi in movimento' : ' gruppo in movimento'), caches && caches + (caches > 1 ? ' depositi nascosti' : ' deposito nascosto')].filter(Boolean);
    say(on === state.tank ? 'Radio' : (on.squad ? on.squad.name : 'Esploratore'), 'Ricognizione dall\'altura: ' + (parts.length ? parts.join(', ') + ' segnati sulla mappa.' : 'nessuno in vista, la zona è tranquilla.'), '#9fe3a0');
    if (on !== state.tank) giveXp(on, tune.xp_spot * (on.kind === 'scout' ? 3 : 1.5));
    sfx('radio');
  }
}
/** A cache found: the radio says so when its scrap is taken (the pickup itself is taken as any other). */
function cacheStep(I) {
  for (const c of I.caches) {
    if (c.taken) continue;
    const p = state.pickups.find(q => q.cache && Math.abs(q.x - c.x) < 0.01 && Math.abs(q.z - c.z) < 0.01);
    if (p && p.taken) { c.taken = true; say('Radio', 'Un deposito nascosto: rottami, colpi e roba utile.', '#ffd36a'); }
  }
}

// ---- 152: mines and roadside bombs ---------------------------------------------------------------------------------
/** Mine mn is seen: a marker on the minimap and on the ground, and the radio says so. */
function mineSeen(mn, by) {
  if (mn.seen) return; mn.seen = true;
  say(by && by.squad ? by.squad.name : 'Radio', (mn.kind === 'at' ? 'Mina anticarro' : 'Ordigno') + ' sulla strada a ore ' + clockTo(mn.x, mn.z) + '! Segnato.', '#ff9a7a');
  floatText(mn.x, hAt(mn.x, mn.z) + 1.5, mn.z, mn.kind === 'at' ? 'MINA' : 'ORDIGNO', '#ff6a4a');
  if (by && by !== state.tank) giveXp(by, tune.xp_spot);
}
/**
 * The mines, five times a second: a scout or an engineer close enough with a line to it sees it; an engineer near a
 * seen one with no fight about walks to it and makes it safe; our vehicle (an anti-tank mine) or anyone of ours (a
 * bomb) over an unmade one sets it off.
 */
function mineStep(I, dt) {
  I.mineT -= dt; if (I.mineT > 0) return; I.mineT = 0.2;
  // a marked mine keeps its label on the ground near the tank, so the driver can go round it
  if ((I.labelT = (I.labelT || 0) - 0.2) <= 0) { I.labelT = 2; const tk = state.tank; for (const mn of I.mines) if (mn.seen && !mn.dead && tk && Math.hypot(mn.x - tk.x, mn.z - tk.z) < 60) floatText(mn.x, hAt(mn.x, mn.z) + 1.2, mn.z, mn.kind === 'at' ? '✖ MINA' : '✖ ORDIGNO', '#ff6a4a'); }
  for (const mn of I.mines) {
    if (mn.dead) continue;
    const g = hAt(mn.x, mn.z);
    for (const e of state.ents) {
      if (!e.alive || e.team !== 0 || e.inside) continue;
      const d = Math.hypot(e.x - mn.x, e.z - mn.z);
      if (!mn.seen && (e.kind === 'scout' || e.kind === 'eng') && d < (e.kind === 'scout' ? tune.mine_spot_scout : tune.mine_spot_eng) && lineClear(e.x, e.y + eyeH(e), e.z, mn.x, g + 0.3, mn.z)) mineSeen(mn, e);
      const trig = e.veh ? (e.rad || 1.5) * 0.7 + 0.6 : mn.kind === 'at' ? 0 : 1.2; // an anti-tank mine takes a hull's weight
      if (trig && d < trig) { mineBlow(mn, e); break; }
      if (mn.seen && e.kind === 'eng' && !e.target && state.t - (e.combatT || -99) > tune.eng_calm) {
        if (d < 1.6) {
          mn.disT = (mn.disT || 0) + 0.2;
          if (mn.disT >= tune.mine_disarm) { mn.dead = true; say(e.squad ? e.squad.name : 'Geniere', 'Disinnescato.', '#9fe3a0'); floatText(mn.x, g + 1.4, mn.z, 'disinnescato', '#9fe3a0'); giveXp(e, tune.xp_build * 1.5); break; }
        } else if (d < tune.mine_eng_go && !e.task && (!e.path || e.pi >= e.path.length) && state.t - (e.mineGoT || -9) > 3) { e.mineGoT = state.t; setDest(e, mn.x + 0.8, mn.z); }
      }
    }
  }
}
/** Mine mn goes off under e: a direct blow to it, splash round, a crater. */
function mineBlow(mn, e) {
  mn.dead = true;
  const g = hAt(mn.x, mn.z), at = mn.kind === 'at';
  explode({ blast: at ? 2.4 : 1.8, dmg: at ? tune.mine_dmg : tune.ied_dmg, kind: 'shell', dtype: 'heat', pen: 999, owner: null, groundR: at ? 1.8 : 1.2 }, mn.x, g + 0.3, mn.z, e);
  say('Radio', at ? 'Mina! Abbiamo preso una mina!' : 'Ordigno sulla strada!', '#ff6a4a');
}

// ---- The step and the minimap --------------------------------------------------------------------------------------
on('playStep', dt => {
  if (!state.tank || !world.tac || state.test) return;
  const I = intel(); I.t += dt;
  campSmoke(I, dt);
  if (Math.floor(I.t * 2) !== Math.floor((I.t - dt) * 2)) { interceptStep(I); cacheStep(I); } // twice a second
  overlookStep(I, dt);
  mineStep(I, dt);
});
/** The intelligence on the minimap: "?" where something was heard, triangles on the overlooks, caches, mines, the trail. */
function intelMinimap(k) {
  const I = state.intel, T = world.tac, tk = state.tank; if (!I || !T || !tk) return;
  const near = (x, z, r) => Math.hypot(x - tk.x, z - tk.z) < r;
  ctx.save();
  ctx.fillStyle = 'rgba(190,230,150,0.8)'; // the hidden trail, where it is explored
  for (let i = 0; i < T.trail.length; i += 2) { const p = T.trail[i]; if (explored(p.x, p.z)) ctx.fillRect(p.x - 0.8, p.z - 0.8, 1.6, 1.6); }
  ctx.font = 'bold ' + (13 / k).toFixed(1) + 'px ' + FONT; ctx.textAlign = 'center'; ctx.textBaseline = 'middle';
  const tag = (x, z, s, col) => { ctx.lineWidth = 3 / k; ctx.strokeStyle = '#1a120c'; ctx.strokeText(s, x, z); ctx.fillStyle = col; ctx.fillText(s, x, z); };
  for (const h of I.hints) if (!h.g || (!h.g.alert && !h.g.cleared && h.g.members.some(m => m.alive && !m.seen))) tag(h.x, h.z, '?', h.sure ? '#ff9a6a' : '#ffd36a');
  for (const o of T.overlooks) if (!o.used && (explored(o.x, o.z) || near(o.x, o.z, tune.overlook_hint))) tag(o.x, o.z, '▲', '#bfe8ff');
  for (const c of I.caches) if (!c.taken && (c.found || near(c.x, c.z, tune.cache_hint))) tag(c.x, c.z, c.found ? '◆' : '?', '#ffe08a');
  for (const mn of I.mines) if (mn.seen && !mn.dead) tag(mn.x, mn.z, '✖', '#ff5a40');
  for (const c of world.sites.camps) if (c.spotted && !c.cleared) { ctx.strokeStyle = '#ff5a40'; ctx.lineWidth = 2 / k; ctx.beginPath(); ctx.arc(c.x, c.z, 11, 0, 6.3); ctx.stroke(); }
  ctx.restore();
}
