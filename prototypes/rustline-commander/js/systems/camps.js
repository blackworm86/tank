// PROTOTYPE - NOT FOR PRODUCTION
// Question: guidare il carro, anticipare la torretta lenta e dirigere squadre fragili entro il raggio radio su un terreno che si sbriciola è divertente per un run da 15-20 minuti?
// Date: 2026-11-30
// Camps taken or destroyed (iteration 119, design/vehicle-modules-v2.md: "Squadre, fase 5"). A raider camp no longer
// has to be emptied to the last man. Captured: our infantry holds the ring round its centre (cap_r) with no enemy able
// to fight in it, and a bar fills (faster with more soldiers, held while contested, slowly back when they leave);
// destroyed: its bunker, the concrete house in the middle, collapses. Either way the camp falls and those still
// defending it break for good (they run or give up). Captured pays the most, destroyed the least, killing them all as
// before.
'use strict';

/** The camp's bunker: the building at its centre (null if it has none). */
function campHouse(g) { const c = g.site; return c ? buildingAt(c.x + 0.5, c.z + 0.5) : null; }
/** Our soldiers able to take camp g: on foot, alive, not broken, within cap_r of its centre (or inside its bunker). */
function campTakers(g) {
  const c = g.site, R2 = tune.cap_r ** 2, b = campHouse(g);
  return state.ents.filter(e => e.alive && e.team === 0 && !e.veh && e.kind !== 'tank' && !e.inside && !e.rideOn && e.morS !== 'broken'
    && (e.garrison ? e.garrison === b : (e.x - c.x - 0.5) ** 2 + (e.z - c.z - 0.5) ** 2 < R2));
}
/** The camp's men still able to hold it: alive, not given up or routed, within cap_r + 2 (or in its bunker). */
function campHolders(g) {
  const c = g.site, R2 = (tune.cap_r + 2) ** 2, b = campHouse(g);
  return g.members.filter(e => e.alive && e.surr == null && !e.routed && e.morS !== 'broken' && !(UT[e.kind] && UT[e.kind].inert)
    && (e.garrison ? e.garrison === b : (e.x - c.x - 0.5) ** 2 + (e.z - c.z - 0.5) ** 2 < R2));
}
/**
 * The camp falls. how: 'captured' (the full bonus x camp_cap_k, a crate and rounds), 'destroyed' (x camp_destroy_k,
 * rounds only, the stores burnt with the bunker) or 'cleared' (every man down, as before). The men left break for good.
 */
function campNeutralize(g, how) {
  if (g.cleared) return; g.cleared = true; g.how = how;
  const c = g.site; if (!c) return;
  c.cleared = true; state.camps++;
  for (const sq of state.squads) for (const m of alive(sq)) giveXp(m, tune.xp_camp * (how === 'captured' ? 1.5 : 1));
  const k = how === 'captured' ? tune.camp_cap_k : how === 'destroyed' ? tune.camp_destroy_k : 1, bonus = Math.round(tune.scrap_camp * c.tier * k);
  if (how !== 'destroyed') dropLoot(g.home.x + 2, g.home.z + 1, how === 'captured' ? Math.min(1, tune.loot_camp * 2) : tune.loot_camp);
  dropAmmo(g.home.x - 2, g.home.z - 1, 6, how === 'captured' ? Math.min(1, tune.ammo_drop_camp * 2) : tune.ammo_drop_camp);
  state.scrap += bonus; sfx('coin');
  const what = how === 'captured' ? ' catturato!' : how === 'destroyed' ? ' distrutto!' : ' ripulito!';
  say('Radio', c.name + what + ' +' + bonus + ' rottami. Spendili all\'officina, all\'uscita dal settore.', '#9fe3a0');
  floatText(g.home.x, c.g + 4, g.home.z, '+' + bonus + ' rottami', '#ffd36a');
  let left = 0;
  for (const e of g.members) { // the rest lose heart for good: they run, or give up when caught (morale.js)
    if (!e.alive || e.surr != null || !hasMorale(e)) continue;
    e.routed = true; e.mor = 0; if (e.garrison) exitBuilding(e, (e.id || 0) % 6); moraleState(e); left++;
  }
  if (left) say('Radio', 'I predoni rimasti scappano!', '#9fe3a0');
}
/** Each cap_tick seconds: every camp's bar and whether its bunker still stands. */
function campStep(dt) {
  state.cpT = (state.cpT || 0) - dt; if (state.cpT > 0) return; const step = tune.cap_tick; state.cpT = step;
  for (const g of state.groups) {
    if (g.cleared || g.kind !== 'camp' || !g.site) continue;
    const b = campHouse(g);
    if (b && b.walls0 && (b.ruined || buildingWalls(b) < b.walls0 * tune.camp_destroy_frac)) { b.ruined = true; campNeutralize(g, 'destroyed'); continue; }
    const us = campTakers(g), them = campHolders(g), was = g.capState || 'idle';
    let st = 'idle';
    if (us.length && !them.length) { st = 'taking'; g.cap = Math.min(1, (g.cap || 0) + step / tune.cap_time * Math.min(tune.cap_max_k, 1 + (us.length - 1) * tune.cap_per_man)); }
    else if (us.length) st = 'contested';
    else if (g.cap > 0) { st = 'losing'; g.cap = Math.max(0, g.cap - step / tune.cap_time * tune.cap_decay); }
    g.capState = st;
    if (st !== was && st === 'taking' && state.t - (g.capMsgT || -99) > 10) { g.capMsgT = state.t; say('Radio', 'Stiamo prendendo ' + g.site.name + ': tenete la posizione!', '#9fe3a0'); }
    if (st !== was && st === 'contested' && state.t - (g.conMsgT || -99) > 10) { g.conMsgT = state.t; say('Radio', g.site.name + ': campo conteso, ci sono ancora difensori.', '#e0c890'); }
    if (g.cap >= 1) campNeutralize(g, 'captured');
  }
}
/** The capture ring and bar over a camp our soldiers are near or taking (hud.js). */
function drawCampCapture() {
  for (const g of state.groups) {
    if (g.cleared || g.kind !== 'camp' || !g.site) continue;
    const c = g.site, cx = c.x + 0.5, cz = c.z + 0.5, near = state.ents.some(e => e.alive && e.team === 0 && !e.veh && e.kind !== 'tank' && (e.x - cx) ** 2 + (e.z - cz) ** 2 < (tune.cap_r + 12) ** 2);
    if (!near && !(g.cap > 0)) continue;
    const st = g.capState || 'idle', col = st === 'taking' ? '#9fe3a0' : st === 'contested' ? '#f0c040' : st === 'losing' ? '#ff9a7a' : 'rgba(232,220,196,0.55)';
    ctx.save(); ctx.strokeStyle = col; ctx.lineWidth = 2; ctx.setLineDash([7, 6]); ctx.beginPath(); let first = true;
    for (let k = 0; k <= 40; k++) { const a = k / 40 * Math.PI * 2, x = cx + Math.cos(a) * tune.cap_r, z = cz + Math.sin(a) * tune.cap_r, p = toScreen(x, hAt(x, z) + 0.15, z); if (!p.on) { first = true; continue; } if (first) ctx.moveTo(p.x, p.y); else ctx.lineTo(p.x, p.y); first = false; }
    ctx.stroke(); ctx.restore();
    const p = toScreen(cx, (c.g || hAt(cx, cz)) + 6, cz); if (!p.on) continue;
    const lab = st === 'contested' ? 'Conteso' : st === 'taking' ? 'Cattura' : st === 'losing' ? 'Perdiamo la presa' : 'Campo';
    rrect(p.x - 62, p.y - 22, 124, 30, 5, 'rgba(24,18,14,0.82)', col);
    text(lab + (g.cap > 0 ? ' ' + Math.round(g.cap * 100) + '%' : ''), p.x, p.y - 13, 11, col);
    bar(p.x - 54, p.y - 4, 108, 7, g.cap || 0, col);
  }
}
on('playStep', dt => campStep(dt));
