// PROTOTYPE - NOT FOR PRODUCTION
// Question: guidare il carro, anticipare la torretta lenta e dirigere squadre fragili entro il raggio radio su un terreno che si sbriciola è divertente per un run da 15-20 minuti?
// Date: 2026-12-02
// The shooting gallery (iteration 193; the director: "voglio una "shooting gallery" per testare tutte le armi contro
// tutti i nemici"): the test map with every Horde vehicle and every Horde man standing in a row at a range picked,
// turned the way picked (front, 45°, side, rear). They do not move or fire; shot down, they stand again in 3 s. Over
// each one what the hits did (got through, did not, glanced off, the damage, how many to bring it down). U shows the
// table of every weapon in the game against every target at that range and turn, from the same armour rule
// (js/armour.js armourOdds): the chance to get through and the hits needed. I turns them, O changes the range.
'use strict';

/** The targets: the Horde's vehicles, then its men. */
const GAL_VEH = ['bike', 'buggy', 'technical', 'truck', 'r_tank', 'r_spg', 'boss'];
const GAL_INF = ['r_rifle', 'r_mg', 'r_rpg', 'r_sniper', 'r_mortar', 'r_flame', 'r_rabble', 'r_bomber', 'dog'];
/** How they stand to the tank: the name and the turn off facing it, in degrees. */
const GAL_FACES = [['di fronte', 0], ['a 45°', 45], ['di fianco', 90], ['di spalle', 180]];
/** The ranges, metres. */
const GAL_RANGES = [15, 30, 50, 80, 120, 200];
/** The gallery's settings, kept from one visit to the next. */
const GAL = { face: 0, range: 1, table: true };

/** Starts the gallery: the test map with its own targets in place of the usual ones, the squads holding fire. */
function startGallery() {
  startTestMap(); state.gallery = { stats: {}, back: [], slots: [] };
  if (state.testTargets) { for (const e of state.testTargets.g.members) e.alive = false; state.ents = state.ents.filter(e => e.alive || !e.dummy); state.testTargets = null; }
  for (const sq of state.squads) { sq.roe = 'hold'; sq.order = { t: 'hold' }; }
  galPlace();
  say('Poligono', 'Tutti i mezzi e gli uomini dell\'Orda in fila, fermi e disarmati. Y cambia arma, Tab il colpo. I: come stanno girati; O: la distanza; U: la tabella di tutte le armi contro tutti i bersagli.', '#ffd36a');
}
/** The spot of target slot i at the range picked: vehicles on the left of the gun line, men on the right. */
function galSpot(i) {
  const tk = state.tank, G = state.gallery, R = GAL_RANGES[GAL.range];
  if (G.h0 == null) { G.h0 = tk.heading; G.x0 = tk.x; G.z0 = tk.z; }
  const nv = GAL_VEH.length, lat = i < nv ? (i - nv) * 11 + 4 : (i - nv) * 4 + 6;
  const fx = Math.sin(G.h0), fz = Math.cos(G.h0), rx = Math.cos(G.h0), rz = -Math.sin(G.h0);
  return spotNear(G.x0 + fx * R + rx * lat, G.z0 + fz * R + rz * lat, i);
}
/** Stands every target again at the range and turn picked (the old ones go). */
function galPlace() {
  const G = state.gallery; if (!G) return;
  for (const e of state.ents) if (e.gal) e.alive = false;
  state.ents = state.ents.filter(e => !e.gal);
  G.g = newGroup('target', state.tank.x, state.tank.z, null); G.back = [];
  [...GAL_VEH, ...GAL_INF].forEach((k, i) => { G.slots[i] = galSpot(i); galStand(i); });
}
/** Target slot i stands at its spot, turned as picked, its turret along its hull. */
function galStand(i) {
  const G = state.gallery, k = [...GAL_VEH, ...GAL_INF][i], p = G.slots[i];
  if (!ENEMY[k]) return null;
  const e = addRaider(G.g, k, p.x, p.z, 1, true);
  e.dummy = true; e.gal = { slot: i };
  e.heading = e.turretYaw = Math.atan2(G.x0 - p.x, G.z0 - p.z) + GAL_FACES[GAL.face][1] * Math.PI / 180;
  e.y = e.vy = e.veh ? surfaceY(p.x, p.z) : hAt(p.x, p.z);
  G.stats[i] = G.stats[i] || { hits: 0, pen: 0, nopen: 0, ric: 0, dmg: 0, kills: 0, life: 0, toKill: null };
  return e;
}
/** A hit on a gallery target, from dmgTo (js/systems/combat.js): counted on its slot. */
function galHit(e, amt, res) {
  const s = state.gallery && state.gallery.stats[e.gal.slot]; if (!s) return;
  s.hits++; s.life++; s.dmg += amt;
  if (res === 'pen' || res === 'full') s.pen++; else if (res === 'ricochet') s.ric++; else if (res === 'nopen' || res === 'cage') s.nopen++;
}
on('kill', e => {
  if (!e.gal || !state.gallery) return;
  const s = state.gallery.stats[e.gal.slot]; s.kills++; s.toKill = s.life; s.life = 0;
  state.gallery.back.push({ i: e.gal.slot, t: state.t + 3 });
});
/** Each step in the gallery: its keys, and the targets shot down standing again. */
on('playStep', () => {
  const G = state.gallery; if (!G || state.menu || state.rename) return;
  if (pressed('KeyU')) { hit.delete('KeyU'); GAL.table = !GAL.table; }
  if (pressed('KeyI')) { hit.delete('KeyI'); GAL.face = (GAL.face + 1) % GAL_FACES.length; galPlace(); say('Poligono', 'Bersagli ' + GAL_FACES[GAL.face][0] + '.', '#ffd36a'); }
  if (pressed('KeyO')) { hit.delete('KeyO'); GAL.range = (GAL.range + 1) % GAL_RANGES.length; galPlace(); say('Poligono', 'Bersagli a ' + GAL_RANGES[GAL.range] + ' m.', '#ffd36a'); }
  for (let j = G.back.length - 1; j >= 0; j--) if (state.t >= G.back[j].t) { const b = G.back.splice(j, 1)[0]; galStand(b.i); }
});

// ---- What each weapon does to each target ------------------------------------------------------------------------
/**
 * Every weapon in the game, for the table: its name, whose it is, its damage profile (js/damage.js), its damage and
 * calibre. The tank's guns once for each round they fire.
 */
function galWeapons() {
  const R = GAL_RANGES[GAL.range], L = [];
  const shell = (name, who, dmg, dt, pen, cal) => L.push({ name, who, dmg, cal, D: dmgProfile(dt === 'heat' ? 'rocket' : 'shell', { dtype: dt, pen: dt === 'ap' || dt === 'heat' ? pen : undefined, range: R }) });
  const bullet = (name, who, dmg, heavy) => L.push({ name, who, dmg, cal: heavy ? 13 : 8, D: dmgProfile(heavy ? 'heavy' : 'bullet') });
  for (const id of ['ac25', 'gl', 'c75', 'c105']) {
    const W = weaponStats(id), n = { ac25: '25mm', gl: 'Lanciagranate', c75: '75mm', c105: '105mm' }[id];
    for (const r of (id === 'gl' ? ['he', 'frag'] : ['he', 'ap', 'frag'])) shell(n + ' ' + SHELLS[r].short, 'carro', W.dmg, SHELLS[r].dtype, W.pen, CAL_WPN[id]);
  }
  { const W = weaponStats('rl'); shell('Lanciarazzi HEAT', 'carro', W.dmg, 'heat', W.pen, 90); }
  L.push({ name: 'Railgun', who: 'carro', dmg: tune.rail_damage, cal: 30, D: dmgProfile('shell', { dtype: 'ap', pen: tune.rail_pen }) });
  bullet('Coassiale', 'carro', tune.tank_mg_damage, false);
  bullet('Fucile', 'alleati', tune.rifle_damage, false); bullet('Mitragliatrice', 'alleati', tune.mg_damage, false);
  bullet('Cecchino', 'alleati', tune.sniper_damage, false); bullet('MG pesante', 'alleati', tune.mg_damage * tune.hmg_k, true);
  shell('Bazooka', 'alleati', tune.at_damage, 'heat', tune.pen_heat, 85);
  shell('Carro leggero', 'alleati', tune.ltank_damage, 'ap', tune.pen_r_gun, 75);
  shell('Cacciacarri', 'alleati', tune.td_damage, 'ap', tune.pen_ap, 57);
  bullet('Fucile predone', 'Orda', tune.rifle_damage, false); bullet('MG predone', 'Orda', tune.mg_damage, false);
  shell('RPG', 'Orda', tune.rpg_damage, 'heat', tune.pen_heat, 85);
  shell('Cannone rottame', 'Orda', tune.ltank_damage * 0.85, 'ap', tune.pen_r_gun, 75);
  shell('Cannone del Capo', 'Orda', tune.boss_damage, 'ap', tune.pen_r_gun, 75);
  return L;
}
/**
 * What weapon w does to target e from the gallery's firing point, with no dice: { p (chance to get through, null for
 * a man), per (the damage a hit does on average), n (hits to bring it down) }.
 */
function galCell(w, e) {
  const hp = e.maxhp || unitHp(e);
  if (!e.veh) { const per = w.dmg * dtypeK(w.D.dtype, false); return { p: null, per, n: per > 0 ? Math.ceil(hp / per) : Infinity }; }
  const G = state.gallery, O = armourOdds(e, w.D, { x: G.x0, y: hAt(G.x0, G.z0) + 2.4, z: G.z0 }, w.cal); if (!O) return { p: 0, per: 0, n: Infinity };
  const dt = w.D.dtype, pen = w.D.pen, pierce = dt === 'ap' || dt === 'heat';
  let k;
  if (pierce) k = O.pPen * (0.6 + 0.4 * Math.max(0, Math.min(1, (pen - O.eff) / O.eff))) + Math.max(0, 1 - O.pPen - O.pRic) * (dt === 'ap' ? tune.arm_nopen_ap : tune.arm_nopen_heat);
  else { const r = pen / O.eff; k = r >= 1 ? 0.6 + 0.4 * Math.min(1, r - 1) : Math.max(tune.arm_graze, dt === 'he' ? tune.arm_he_k * r : r * r); }
  const per = w.dmg * dtypeK(dt, true) * k;
  return { p: pierce ? O.pPen : O.pPen ? 1 : 0, per, n: per > 0 ? Math.ceil(hp / per) : Infinity, face: O.face, eff: O.eff };
}

// ---- On screen -----------------------------------------------------------------------------------------------------
/** The gallery's tag, the line over each target and, with U, the table. */
function drawGallery() {
  const G = state.gallery; if (!G) return;
  const s = 'Poligono · bersagli ' + GAL_FACES[GAL.face][0] + ' a ' + GAL_RANGES[GAL.range] + ' m · I gira · O distanza · U tabella';
  ctx.font = 'bold 13px ' + FONT; const w = ctx.measureText(s).width + 28;
  rrect(W / 2 - w / 2, 40, w, 24, 6, 'rgba(60,40,22,0.92)', '#ffd36a'); text(s, W / 2, 52, 13, '#ffe8b0');
  for (const e of state.ents) {
    if (!e.gal || !e.alive) continue;
    const p = toScreen(e.x, e.y + (e.veh ? 6.2 : 2.7), e.z); if (!p.on) continue;
    const st = G.stats[e.gal.slot], name = (ENEMY[e.kind] && ENEMY[e.kind].short) || e.kind;
    text(name + ' ' + Math.max(0, Math.round(e.hp)) + '/' + Math.round(e.maxhp), p.x, p.y - 14, 12, '#ffe8b0', 'center');
    if (st && st.hits) text(st.hits + ' colpi · ' + (e.veh ? st.pen + ' perf. · ' + st.nopen + ' no · ' + st.ric + ' rimb. · ' : '') + Math.round(st.dmg / st.hits) + ' a colpo' + (st.toKill != null ? ' · giù in ' + st.toKill : ''), p.x, p.y, 11, '#d8d0c0', 'center');
  }
}
/** The table: every weapon down the side, every target across, each cell the chance to get through and the hits needed. */
function drawGalTable() {
  const K = [...GAL_VEH, ...GAL_INF], ents = K.map((k, i) => state.ents.find(e => e.gal && e.gal.slot === i && e.alive) || null);
  const Wl = galWeapons(), cw = 54, lw = 170, rh = 17, x0 = 14, y0 = 74, nC = ents.length;
  const tw = lw + cw * nC, th = rh * (Wl.length + 2) + 8;
  rrect(x0 - 6, y0 - 6, tw + 12, th + 12, 6, 'rgba(18,14,10,0.9)', '#6a5640');
  text('Ogni arma contro ogni bersaglio, ' + GAL_FACES[GAL.face][0] + ' a ' + GAL_RANGES[GAL.range] + ' m: probabilità di perforare · colpi per abbatterlo (U chiude)', x0, y0 + 6, 12, '#ffd36a', 'left');
  K.forEach((k, j) => text((ENEMY[k] && ENEMY[k].short) || k, x0 + lw + j * cw + cw / 2, y0 + rh + 6, 11, j < GAL_VEH.length ? '#e8c890' : '#c8d8b0', 'center'));
  Wl.forEach((w, i) => {
    const y = y0 + rh * (i + 2) + 6;
    if (i % 2) { ctx.fillStyle = 'rgba(255,255,255,0.04)'; ctx.fillRect(x0 - 2, y - rh / 2, tw + 4, rh); }
    text(w.name + ' (' + w.who + ')', x0, y, 11, w.who === 'Orda' ? '#ff9a7a' : w.who === 'alleati' ? '#a8d870' : '#e8dcc8', 'left');
    ents.forEach((e, j) => {
      if (!e) { text('·', x0 + lw + j * cw + cw / 2, y, 11, '#6a6a6a', 'center'); return; }
      const c = galCell(w, e), n = c.n === Infinity ? '∞' : c.n > 99 ? '99+' : String(c.n);
      const col = c.n <= 2 ? '#8fd18a' : c.n <= 5 ? '#d8e070' : c.n <= 12 ? '#f2c15a' : c.n <= 40 ? '#ff9a6a' : '#8a7a70';
      text((c.p == null ? '' : Math.round(c.p * 100) + '% ') + n, x0 + lw + j * cw + cw / 2, y, 11, col, 'center');
    });
  });
}
