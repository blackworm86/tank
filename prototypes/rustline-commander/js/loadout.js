// PROTOTYPE - NOT FOR PRODUCTION
// Question: guidare il carro, anticipare la torretta lenta e dirigere squadre fragili entro il raggio radio su un terreno che si sbriciola è divertente per un run da 15-20 minuti?
// Date: 2026-11-26
// The tank's loadout and the soldiers' trades: counted main-gun rounds, hull modules found on the
// battlefield (second weapon, protection, system), the squads' specialisations and each role's skill.
'use strict';

// ---- The main weapon and its rounds ------------------------------------------------------------------------
/**
 * The main weapons a hull can mount (bought once at a garage, swapped free after). kind shell: counted
 * rounds of three types; bullet: a machine gun, never counted. Numbers come from config (weaponStats).
 * pen: the piercing round's penetration in mm (js/damage.js: the 25mm glances off a tank's front); dtype: a weapon that fires one
 * kind only (the rocket launcher: heat); weight slows the hull.
 */
const WEAPONS = adopt('weapon_main', {});
/** Adds a main weapon (its numbers come from config, by id, in weaponStats). */
function registerWeapon(id, D) { return register('weapon_main', id, D); }
/** The main weapons' ids in their order. */
function weaponIds() { return Object.keys(WEAPONS); }
/** A main weapon's live numbers. */
function weaponStats(id) {
  switch (id) {
    // iteration 105: the four new weapons (js/systems/heavyweapons.js fires them; none uses counted rounds)
    case 'railgun': return { kind: 'rail', dmg: tune.rail_damage, reload: tune.rail_reload, range: tune.rail_range, pen: tune.rail_pen, spreadK: 0.3, barrel: 3.6, ammo: 0, weight: tune.rail_weight, moveK: 1 };
    case 'laser': return { kind: 'laser', dmg: tune.laser_dps, reload: 0, range: tune.laser_range, pen: tune.laser_pen, spreadK: 0, barrel: 2.2, ammo: 0, weight: tune.laser_weight, moveK: 1 };
    case 'howitzer': return { kind: 'howitzer', dmg: tune.how_damage, reload: tune.how_reload * (lvl('gun') >= 1 ? tune.how_l1 : 1), blast: tune.how_blast, range: tune.how_range, min: tune.how_min * (lvl('gun') >= 2 ? tune.how_l2 : 1), spreadK: 0, barrel: 2.4, ammo: 0, weight: tune.how_weight, moveK: 1 };
    case 'mlrs': return { kind: 'salvo', dmg: tune.salvo_damage, reload: tune.salvo_ripple, blast: tune.salvo_blast, range: tune.salvo_range, min: tune.salvo_min, spreadK: 0, barrel: 1.0, ammo: 0, weight: tune.salvo_weight, moveK: 1, speedK: tune.salvo_speed / tune.shell_speed, gK: 0.5 };
    case 'flamer': return { kind: 'flame', dmg: tune.flamer_dps, reload: 0.08, range: tune.flamer_range, barrel: 1.2, ammo: 0, weight: tune.flamer_weight, moveK: tune.flamer_move }; // iteration 75
    case 'gl': return { kind: 'shell', dmg: tune.cannon_damage * 0.5, reload: tune.gl_reload, range: tune.range_gl, min: tune.gl_min, blast: tune.cannon_blast * 1.05, spreadK: 1.3, barrel: 1.1, ammo: tune.ammo_gl, pen: tune.pen_gl, weight: tune.gl_weight, moveK: tune.gl_move, speedK: tune.gl_speed_k, gK: tune.gl_g_k };
    case 'c75': return { kind: 'shell', dmg: tune.cannon_damage, reload: tune.c75_reload, range: tune.range_c75, blast: tune.cannon_blast, spreadK: 1, barrel: 2.6, ammo: tune.ammo_c75, pen: tune.pen_c75, weight: tune.c75_weight, moveK: tune.c75_move };
    case 'rl': return { kind: 'shell', dtype: 'heat', dmg: tune.rl_damage, reload: tune.rl_reload, range: tune.range_rl, blast: tune.rl_blast, spreadK: 0.8, barrel: 1.4, ammo: tune.ammo_rl, pen: tune.pen_rl, weight: tune.rl_weight, moveK: tune.rl_move };
    case 'c105': return { kind: 'shell', dmg: tune.cannon_damage * 1.7, reload: tune.cannon_reload + 1, range: tune.range_c105, blast: tune.cannon_blast * tune.c105_blast_k, spreadK: 1.15, barrel: 3.8, ammo: tune.ammo_c105, pen: tune.pen_c105, weight: tune.c105_weight, moveK: tune.c105_move };
    default: return { kind: 'shell', dmg: tune.tank_ac_damage, reload: tune.tank_ac_reload, range: tune.range_ac25, blast: tune.tank_ac_blast, spreadK: 0.25, barrel: 1.6, ammo: tune.ammo_ac, pen: tune.pen_ac25, weight: 0, moveK: tune.ac25_move };
  }
}
/** True when the hull in play can mount weapon id (a weapon with no hulls list fits every hull). */
function weaponFits(id) { const H = WEAPONS[id] && WEAPONS[id].hulls; return !H || H.includes(state.hull || 'apc'); }
/** Buys (once) or equips a main weapon at the garage. The rounds carried scale to the new racks. */
function equipWeapon(id) {
  if (state.weapon === id) { state.shopMsg = 'Già montata.'; return; }
  const W = WEAPONS[id];
  if (!weaponFits(id)) { state.shopMsg = W.name + ': non su questo scafo.'; return; }
  if (!state.weaponsOwned.includes(id)) {
    if (state.scrap < W.cost) { state.shopMsg = 'Servono ' + W.cost + ' rottami.'; return; }
    state.scrap -= W.cost; state.weaponsOwned.push(id);
  }
  const max0 = ammoMax(); state.weapon = id; state.stats = null; state.lookKey++;
  const max1 = ammoMax();
  for (const k of SHELL_IDS) state.ammo[k] = max0 && max1 ? Math.round(state.ammo[k] * max1 / max0) : max1 ? (k === 'he' ? Math.round(max1 * 0.6) : k === 'ap' ? max1 - Math.round(max1 * 0.6) : 0) : 0;
  state.shopMsg = W.name + ' montata.'; sfx('coin');
}
/**
 * The four kinds of round for the main gun (iteration 74: each one good at something and bad at something). Their numbers
 * are in config.js (shell_<id>_unit, _ground, _bld; dk_<dtype>_inf and _veh for men and vehicles): shellK reads them.
 */
const SHELLS = {
  he: { name: 'Esplosivo', short: 'HE', dtype: 'he', desc: 'Il colpo di base: buono sulla fanteria allo scoperto, apre brecce in muri e coperture. Debole sui corazzati.' },
  ap: { name: 'Perforante', short: 'AP', dtype: 'ap', desc: 'Buca le corazze e trapassa i muri con un foro stretto: il colpo per i mezzi. Quasi nessuno scoppio, poco utile sulla fanteria.' },
  frag: { name: 'Frammentazione', short: 'FRAG', dtype: 'frag', desc: "Schegge su un'area larga: inchioda la fanteria e la raggiunge anche dietro i ripari leggeri. Quasi non scalfisce muri, terreno e mezzi." },
  inc: { name: 'Incendiario', short: 'INC', dtype: 'fire', desc: 'Appicca il fuoco a legno, fieno, teli e sacchi: brucia e fa fuggire la fanteria, nega una zona. Non scava, quasi nulla sui mezzi.' },
};
/** A round's factor: 'unit' (blast on men and vehicles), 'ground' (crater), 'bld' (walls), 'inf' and 'veh' (its damage type on each). */
function shellK(k, what) {
  if (what === 'inf' || what === 'veh') return dtypeK(SHELLS[k].dtype, what === 'veh');
  return tune['shell_' + k + '_' + what];
}
const SHELL_IDS = ['he', 'ap', 'frag', 'inc'];
/** True while the weapon in use fires counted rounds. */
function countedGun() { return weaponStats(state.weapon).kind === 'shell'; }
/** How many rounds fit in the racks (all types together; 0 for a machine gun). */
function ammoMax() { const W = weaponStats(state.weapon); return W.ammo ? Math.round(W.ammo * (modOn('rack') ? tune.mod_rack_ammo : 1)) : 0; }
function ammoTotal() { return SHELL_IDS.reduce((a, k) => a + ((state.ammo && state.ammo[k]) || 0), 0); }
/** Full racks: 60% explosive, 40% piercing. */
function freshAmmo() { const m = ammoMax(); return { he: Math.round(m * 0.6), ap: m - Math.round(m * 0.6), frag: 0, inc: 0 }; }
/** X while driving: the next type of round that has any left. */
function cycleShell() {
  if (!countedGun()) return;
  const i = SHELL_IDS.indexOf(state.shell);
  for (let k = 1; k <= SHELL_IDS.length; k++) {
    const s = SHELL_IDS[(i + k) % SHELL_IDS.length];
    if (state.ammo[s] > 0 || k === SHELL_IDS.length) {
      if (s !== state.shell) { state.shell = s; state.tank.reload = Math.max(state.tank.reload, 0.8); say('Equipaggio', 'Carico ' + SHELLS[s].name.toLowerCase() + ' (' + state.ammo[s] + ').', '#ffe08a'); }
      return;
    }
  }
}
/** Spends one round of the loaded type. Empty: switches to a type with rounds, or says the racks are dry. */
function useRound() {
  if (!countedGun()) return true;
  if (!(state.ammo[state.shell] > 0)) {
    const other = SHELL_IDS.find(s => state.ammo[s] > 0);
    if (other) { state.shell = other; say('Equipaggio', 'Finiti quelli: carico ' + SHELLS[other].name.toLowerCase() + '.', '#e0a070'); state.tank.reload = 1; return false; }
    if (state.t - (state.dryT || -9) > 2.5) { state.dryT = state.t; say('Equipaggio', 'Colpi finiti! Cerca casse di munizioni o comprale all\'officina.', '#ff9a7a'); }
    return false;
  }
  state.ammo[state.shell]--;
  if (ammoTotal() === Math.ceil(ammoMax() * 0.2)) say('Equipaggio', 'Restano ' + ammoTotal() + ' colpi!', '#e0a070');
  return true;
}
function shellCost(type) { return Math.round(tune.ammo_cost * (type === 'he' ? 1 : 1.4)); }
/** The garage sells rounds of one type: n of them (0: fill the racks with it). */
function buyAmmo(type, n) {
  const max = ammoMax(), room = max - ammoTotal(); if (!max) { state.shopMsg = 'Questa arma non usa colpi contati.'; return; }
  if (room <= 0) { state.shopMsg = 'Rastrelliere piene.'; return; }
  const cost = shellCost(type);
  let k = n ? Math.min(n, room) : room; k = Math.min(k, Math.floor(state.scrap / Math.max(1, cost)));
  if (k <= 0) { state.shopMsg = 'Non bastano i rottami.'; return; }
  state.scrap -= k * cost; state.ammo[type] += k; state.shopMsg = '+' + k + ' ' + SHELLS[type].name.toLowerCase() + '.'; sfx('coin');
}

// ---- Advanced systems (3 slots on the modular APC, up to 5 with its frame) --------------------------------------
/**
 * Systems: passive ones work while mounted; active ones fire with their key (1 to 6, iterations 60 and 120) while
 * driving, then recharge (cd seconds). Bought at garages (each sells a couple) or found in rare crates.
 */
const SYSTEMS = adopt('system', {});
/** Adds an advanced system (active ones: use(tk), what the key does). */
function registerSystem(id, D) { return register('system', id, D); }
/** The systems' ids in their order. */
function systemIds() { return Object.keys(SYSTEMS); }
/** True when system id is mounted. */
function modOn(id) { return !!state.systems && state.systems.includes(id); }
/** How many advanced systems the hull takes now. */
function sysSlots() { return tankStats().slots; }
/** Mounts an owned system in a free slot. */
function mountSystem(id) {
  if (modOn(id)) return;
  if (state.systems.length >= sysSlots()) { state.shopMsg = 'Nessuno slot libero: smonta prima un sistema.'; return; }
  const hp0 = tankStats().hp; state.systems.push(id); state.stats = null; state.lookKey++;
  const hp1 = tankStats().hp; if (hp1 > hp0) state.tank.hp += hp1 - hp0;
  const k = SYSTEMS[id].active && sysKey(id); state.shopMsg = SYSTEMS[id].name + ' montato' + (k ? ' (tasto ' + keyName(k) + ').' : '.'); sfx('coin');
}
/** Takes a system off (it stays in the store). */
function unmountSystem(id) {
  const i = state.systems.indexOf(id); if (i < 0) return;
  state.systems.splice(i, 1); state.stats = null; state.lookKey++;
  const m = ammoMax(); while (ammoTotal() > m) { const k = SHELL_IDS.find(s => state.ammo[s] > 0); state.ammo[k]--; }
  state.shopMsg = SYSTEMS[id].name + ' smontato.';
}
/** Fewer slots than systems (a lighter frame): the extra ones go back to the store. */
function trimSystems() { state.stats = null; while (state.systems.length > sysSlots()) state.systems.pop(); }
/** A garage's stock: two systems the player lacks, picked once per garage. */
function garageStock(site) {
  if (!site.stock) {
    const pool = systemIds().filter(id => !state.owned.includes(id)), out = [];
    for (let k = 0; k < 2 && pool.length; k++) out.push(pool.splice(Math.floor(rng() * pool.length), 1)[0]);
    site.stock = out;
  }
  return site.stock.filter(id => !state.owned.includes(id));
}
function systemCost(id) { return Math.round(tune.sys_cost * (SYSTEMS[id].active ? 1.35 : 1)); }
function buySystem(id) {
  const c = systemCost(id); if (state.scrap < c) { state.shopMsg = 'Servono ' + c + ' rottami.'; return; }
  state.scrap -= c; state.owned.push(id); sfx('coin');
  if (state.systems.length < sysSlots()) mountSystem(id); else state.shopMsg = SYSTEMS[id].name + ' comprato: in magazzino.';
}
/** The mounted systems' effect on the tank's numbers (called by tankStats). */
function applyMods(s) {
  s.sight = tune.tank_sight * (modOn('thermal') ? tune.mod_thermal : 1);
  if (modOn('blade')) s.climb += tune.mod_blade_climb;
  if (modOn('radar')) { s.sensor = Math.max(s.sensor, tune.mod_radar_map); s.radar = tune.mod_radar_blip; s.radarT = tune.mod_radar_every; }
  if (state.t < (state.turboUntil || 0)) { s.speed *= 1.6; s.accel *= 2; }
}
/** The mounted protection against a hit on the command tank: a damage multiplier. */
function tankModDmg(side, kind, src) {
  let k = 1;
  if (modOn('cage') && (kind === 'rocket' || (kind === 'blast' && src && ENEMY[src.kind] && ENEMY[src.kind].rocket))) k *= 1 - tune.mod_cage;
  if (modOn('skirts') && (side === 'side' || side === 'rear')) k *= 1 - tune.mod_skirts;
  if (modOn('blade') && side === 'front') k *= 1 - tune.mod_blade;
  if (modOn('era') && (kind === 'rocket' || kind === 'shell') && (state.eraLeft ?? 3) > 0) {
    state.eraLeft = (state.eraLeft ?? 3) - 1; floatText(state.tank.x, state.tank.y + 3.6, state.tank.z, 'carica reattiva! (' + state.eraLeft + ')', '#ffd36a'); return 0;
  }
  return k;
}
/** The coaxial machine gun every hull carries: right button while driving. */
function secWeapon() { return { id: 'coax', kind: 'bullet', dmg: tune.tank_mg_damage, rate: tune.tank_mg_rate, range: tune.tank_mg_range, heavy: false }; }
/** One anti-tank rocket from the hull toward the aim. */
function fireRocket(tk, pt) { // pt: the point chosen with Shift (iteration 108), else the gun line's
  const a = pt || state.aimP; if (!a) return;
  const R = pt ? tune.sys_rocket_scatter : tk.spread * a.dist * 0.6, an = rng() * 6.28, rr = Math.sqrt(rng()) * R;
  const tx = a.x + Math.cos(an) * rr, tz = a.z + Math.sin(an) * rr, ty = (tk.aligned && rr < 1 ? a.y : hAt(tx, tz)) + 0.8;
  const sx = Math.cos(tk.turretYaw) * 0.9, sz = -Math.sin(tk.turretYaw) * 0.9;
  const P = tankPivot(tk), mx = P.x + Math.sin(tk.turretYaw) * 1.4 + sx, mz = P.z + Math.cos(tk.turretYaw) * 1.4 + sz, my = tk.vy + 2.3;
  launch({ kind: 'rpg', team: 0, owner: tk, dmg: tune.mod_rocket_damage, blast: 1.5 }, mx, my, mz, tx, ty, tz, tune.rpg_speed * 1.2, 3);
  muzzle(mx, my, mz, 0.6); sfx('rpg', tk.x, tk.z); state.lastShot = state.t;
}
/** Seconds until system id is ready again (0: ready). */
function sysWait(id) { return Math.max(0, ((state.sysCd || {})[id] || 0) - state.t); }
/** Fires an active system; one aimed at points (S.aim) is armed instead, and fired with Shift (sysAiming). */
function activateSystem(id) {
  const S = SYSTEMS[id], tk = state.tank; if (!S || !S.active || !tk.alive) return;
  if (sysWait(id) > 0) { say('Equipaggio', S.name + ': pronto tra ' + Math.ceil(sysWait(id)) + ' s.', '#e0a070'); return; }
  if (S.aim) { // iteration 108: pick it, hold Shift, choose the point(s), let go
    if (state.armSys === id) { disarmSystem(); say('Equipaggio', S.name + ': annullato.', '#c9b79a'); return; }
    disarmSystem(); state.armSys = id; state.sysPts = [];
    say('Equipaggio', S.name + ' pronto: tieni Maiusc, ' + (S.aim.n > 1 ? 'clicca fino a ' + S.aim.n + ' punti' : 'clicca il punto') + ' (destro: togli l\'ultimo) e rilascia.', '#8fe0ff'); return;
  }
  state.sysCd[id] = state.t + S.cd;
  if (S.use) S.use(tk); // the entry's own effect
  say('Equipaggio', S.name + '!', '#8fe0ff');
}
/** Drops the armed system and the points laid for it. */
function disarmSystem() { for (const m of state.sysPts || []) m.life = m.t; state.armSys = null; state.sysPts = []; }
/** A value of an aimed system's aim: a number, or a function of the tuning. */
function aimVal(v) { return typeof v === 'function' ? v() : v; }
/** The point under the cursor for an aimed system, brought within its range of the tank; out: it was past it. */
function sysPoint(tk, S) {
  const m = state.mouse3; if (!m) return null;
  const P = tankPivot(tk), dx = m.x - P.x, dz = m.z - P.z, d = Math.hypot(dx, dz) || 1, r = aimVal(S.aim.range), k = Math.min(1, r / d);
  const x = P.x + dx * k, z = P.z + dz * k;
  return { x, z, y: k < 1 ? Math.max(waterLevelAt(x, z), hAt(x, z)) : m.y, out: d > r + 0.5 };
}
/**
 * The armed system's aim (iterations 108, 109): while Shift is held each left click lays a point (up to S.aim.n; with one
 * point a new click moves it) and a right click takes the last one back; when Shift is let go the system fires at them
 * and its cooldown starts, or, with no point laid, it is called off.
 */
function sysAiming(tk) {
  const id = state.armSys; if (!id) return;
  const S = SYSTEMS[id]; if (!S || !state.systems.includes(id) || !tk.alive) { disarmSystem(); return; }
  const P = sysPoint(tk, S);
  if (shiftHeld()) {
    if (MS.lp && P) { // a left click lays a point; with one point to lay (the smoke) it moves it
      MS.lp = false;
      if (S.aim.n === 1) for (const m of state.sysPts.splice(0)) m.life = m.t;
      if (state.sysPts.length < S.aim.n) { const mk = { x: P.x, y: P.y, z: P.z, t: 0, life: 600, col: S.aim.col }; state.sysPts.push(mk); state.marks.push(mk); }
      else say('Equipaggio', S.name + ': al massimo ' + S.aim.n + ' punti.', '#e0a070');
    }
    if (MS.rp) { MS.rp = false; const m = state.sysPts.pop(); if (m) m.life = m.t; } // a right click takes the last point back
    state.sysShift = true;
  } else if (state.sysShift) {
    state.sysShift = false;
    const pts = state.sysPts.map(m => ({ x: m.x, y: m.y, z: m.z }));
    disarmSystem();
    if (!pts.length) { say('Equipaggio', S.name + ': nessun punto scelto, annullato.', '#c9b79a'); return; } // no point: nothing goes, nothing waits
    state.sysCd[id] = state.t + S.cd; S.useAt(tk, pts); say('Equipaggio', S.name + '!', '#8fe0ff');
  }
}
/** True when the line from a to b crosses a smoke screen (they cannot see each other through it). */
function smokeBlocks(a, b) {
  for (const s of state.smokes || []) {
    if (state.t > s.until) continue;
    const dx = b.x - a.x, dz = b.z - a.z, L2 = dx * dx + dz * dz || 1, t = Math.max(0, Math.min(1, ((s.x - a.x) * dx + (s.z - a.z) * dz) / L2));
    if ((a.x + dx * t - s.x) ** 2 + (a.z + dz * t - s.z) ** 2 < s.r * s.r) return true;
  }
  return false;
}
/**
 * The keys of the active systems (iterations 60, 120): 1 to 6, given in the
 * order the active systems sit in their slots (passive ones take none). sysKey(id): the code, or null.
 */
const SYS_KEYS = ['Digit1', 'Digit2', 'Digit3', 'Digit4', 'Digit5', 'Digit6']; // iteration 120: the digits, the left hand stays on WASD
function sysKey(id) { const k = state.systems.filter(s => SYSTEMS[s].active).indexOf(id); return k >= 0 ? SYS_KEYS[k] || null : null; }
/** The key's name as the player sees it ("1"). */
function keyName(code) { return code ? code.replace(/^(Key|Digit)/, '') : ''; }
/**
 * Iteration 181: the man the gunner would fire the coax at on his own: an enemy soldier in the open, seen, in the coax's
 * range, within deg degrees of the gun's line and with a clear line from the coax; the nearest to the line first.
 */
function coaxTarget(tk, w, deg) {
  const P = tankPivot(tk), m = coaxMuzzle(tk, 0), lim = deg * Math.PI / 180; let best = null, bs = 1e9;
  for (const e of state.ents) {
    if (!e.alive || e.team !== 1 || e.veh || e.inside || hiddenFoe(e)) continue;
    const d = Math.hypot(e.x - P.x, e.z - P.z); if (d > w.range || d < 3) continue;
    const off = Math.abs(angDiff(tk.turretYaw, Math.atan2(e.x - P.x, e.z - P.z))); if (off > lim) continue;
    const s = off * 20 + d; if (s >= bs || !lineClear(m.x, m.y, m.z, e.x, e.y + chestH(e), e.z)) continue;
    best = e; bs = s;
  }
  return best;
}
/** The tank's systems each step: coax on the right button, the active systems on 1-6, Tab for rounds, repairs, salvos, the field hospital. */
function tankSystems(tk, dt) {
  tk.reload2 = Math.max(0, (tk.reload2 || 0) - dt);
  const driving = state.mode === 'tank' && !state.tpause && !state.radio && !state.menu && !state.menuBlock; // the radio held (iteration 182): the digits and the right button are the orders'
  const w = secWeapon(), S = tankStats();
  // the coax heats with every round: a full heat locks it until it has cooled to mg_unjam
  tk.heat = tk.heat || 0; tk.heatIdle = (tk.heatIdle || 0) + dt;
  if (tk.heatIdle > tune.mg_cool_wait || tk.jammed) tk.heat = Math.max(0, tk.heat - dt * tune.mg_cool * S.mgCool);
  if (tk.jammed && tk.heat <= tune.mg_unjam) tk.jammed = false;
  if (driving && MS.r && !shiftHeld() && tk.reload2 <= 0 && state.aimP) { // Shift held: the right button takes marks back
    if (tk.jammed) { if (state.t - (state.jamSay || -9) > 4) { state.jamSay = state.t; say('Equipaggio', 'Coassiale surriscaldata! Lasciala raffreddare.', '#ff9a7a'); } }
    else {
      const rate = w.rate * S.mgRate; tk.reload2 = rate; tk.heatIdle = 0;
      const sp = tk.spread; tk.spread *= 1 + tk.heat * tune.mg_heat_spread; fireTankMG(tk, S, w); tk.spread = sp; // a hot barrel scatters
      tk.heat = Math.min(1, tk.heat + rate / (tune.mg_heat_time * S.mgHeat));
      if (tk.heat >= 1) { tk.jammed = true; sfx('crunch', tk.x, tk.z); }
    }
  }
  // iteration 181: the gunner fires the coax on his own at men in the open near the gun's line: always in command mode
  // (the turret swings onto them, tank.js), and from coax_auto_level of the Coassiale up while driving with the right button free
  const cmdMode = state.mode === 'cmd' && !state.tpause && !state.menu;
  const auto = (cmdMode && tune.coax_auto_cmd) || ((driving || state.radio) && !MS.r && lvl('coax') >= tune.coax_auto_level);
  state.coaxAuto = auto ? coaxTarget(tk, w, cmdMode ? 60 : tune.coax_auto_deg) : null;
  if (state.coaxAuto && !tk.jammed && tk.reload2 <= 0) {
    const e = state.coaxAuto, P = tankPivot(tk), brg = Math.atan2(e.x - P.x, e.z - P.z);
    if (Math.abs(angDiff(tk.turretYaw, brg)) < tune.coax_auto_deg * Math.PI / 180) {
      const rate = w.rate * S.mgRate; tk.reload2 = rate; tk.heatIdle = 0;
      const a0 = state.aimP, y0 = tk.turretYaw, sp = tk.spread, d = Math.hypot(e.x - P.x, e.z - P.z);
      state.aimP = { x: e.x, y: hAt(e.x, e.z), z: e.z, dist: d, out: false }; tk.turretYaw = brg; // the gunner lays the coax on the man
      tk.spread *= 1 + tk.heat * tune.mg_heat_spread; fireTankMG(tk, S, w); tk.spread = sp; tk.turretYaw = y0; state.aimP = a0;
      tk.heat = Math.min(1, tk.heat + rate / (tune.mg_heat_time * S.mgHeat));
      if (tk.heat >= 1) { tk.jammed = true; sfx('crunch', tk.x, tk.z); }
    }
  }
  if (tk.heat > 0.45 && rng() < dt * 8 * tk.heat) { const m = coaxMuzzle(tk, Math.floor(rng() * 2)); state.fx.push({ kind: 'smoke', x: m.x, y: m.y, z: m.z, t: 0, life: 1.2, s: 0.16 + tk.heat * 0.14, rise: 1.4, col: 0xd8d4cc }); } // iteration 111: a hot coax barrel smokes
  if (driving) for (const id of state.systems) { const k = SYSTEMS[id].active && sysKey(id); if (k && pressed(k)) activateSystem(id); }
  if (driving && pressed('Tab')) cycleShell();
  if (driving || state.armSys) sysAiming(tk);
  if (state.salvo && state.salvo.n > 0 && state.t >= state.salvo.next) { const q = state.salvo; fireRocket(tk, q.pts && q.pts[(q.i = (q.i ?? -1) + 1) % q.pts.length]); q.n--; q.next = state.t + 0.25; }
  if (state.t < (state.repairUntil || 0)) tk.hp = Math.min(tk.maxhp, tk.hp + tk.maxhp * 0.35 / 4 * dt);
  if (modOn('autorep') && tk.hp < tk.maxhp && state.t - state.hurtT > tune.mod_autorep_wait) tk.hp = Math.min(tk.maxhp, tk.hp + tune.mod_autorep * dt);
  if (modOn('medbay')) for (const o of state.ents) if (o.alive && o.team === 0 && !o.veh && o.hp < o.maxhp && (o.inside || dist2(o, tk) < 64)) o.hp = Math.min(o.maxhp, o.hp + tune.mod_medbay * dt);
  if (state.turboUntil && state.t > state.turboUntil) { state.turboUntil = 0; state.stats = null; }
}

// ---- Achievements: the only way to unlock new hulls --------------------------------------------------------------
const ACHIEVEMENTS = [
  { id: 'sector4', name: 'Oltre metà strada', desc: 'Raggiungi il settore 4.', unlock: 'light' },
  { id: 'techs', name: 'Sfasciatecniche', desc: 'Distruggi 6 tecniche in un solo run.', unlock: 'light' },
  { id: 'win', name: 'L\'Orda respinta', desc: 'Vinci l\'ultima difesa.', unlock: 'mbt' },
  { id: 'camps', name: 'Terra bruciata', desc: 'Ripulisci 6 campi in un solo run.', unlock: 'mbt' },
  { id: 'allhome', name: 'Nessuno resta indietro', desc: 'Lascia un settore con 3 squadre e nessuno indietro.' },
  { id: 'crush', name: 'Schiacciasassi', desc: 'Investi 10 predoni in un solo run.' },
];
/** Gives an achievement (once ever) and the hull it unlocks. */
function grantAch(id) {
  if (meta.ach[id]) return;
  const A = ACHIEVEMENTS.find(a => a.id === id); if (!A) return;
  meta.ach[id] = true;
  let line = 'Achievement: ' + A.name + '.';
  if (A.unlock && !meta.unlocked.includes(A.unlock)) { meta.unlocked.push(A.unlock); line += ' Sbloccato: ' + HULLS[A.unlock].name + '!'; }
  saveMeta(); sfx('coin'); say('Comando', line, '#ffd36a');
  (state.newAch = state.newAch || []).push(A.name);
}
/** Checks the run's counters against the achievements (each second, and at the end of a run). */
function checkAch() {
  if (!state.camp) return;
  if (state.camp.sector >= 4) grantAch('sector4');
  if ((state.techKills || 0) >= 6) grantAch('techs');
  if (state.camps >= 6) grantAch('camps');
  if ((state.crushes || 0) >= 10) grantAch('crush');
  if (state.result === 'win') grantAch('win');
}
/** Development: wipes achievements and unlocks (the title's RESET button). */
function resetMeta() {
  meta.ach = {}; meta.unlocked = ['apc']; saveMeta();
  try { localStorage.removeItem('rustline_meta_v1'); } catch (e) { /* none */ }
  HULL_PICK.id = 'apc'; state.titleMsg = 'Dati azzerati: si riparte dall\'APC modulare.';
}

// ---- Crates on the battlefield: rounds and systems ---------------------------------------------------------
/** Leaves a crate of a system the tank does not have yet at (x,z), with probability chance. */
function dropLoot(x, z, chance) {
  if (rng() >= chance) return;
  const lying = new Set(state.pickups.filter(p => p.loot && !p.taken).map(p => p.loot));
  const pool = systemIds().filter(id => !state.owned.includes(id) && !lying.has(id)); if (!pool.length) return;
  const q = spotNear(x, z, 0); state.pickups.push({ x: q.x, z: q.z, value: 0, loot: pool[Math.floor(rng() * pool.length)], taken: false });
}
/** Leaves a crate of n rounds at (x,z), with probability chance (none while the gun is a machine gun). */
function dropAmmo(x, z, n, chance) {
  if (rng() >= chance || !ammoMax()) return;
  const q = spotNear(x, z, 1); state.pickups.push({ x: q.x, z: q.z, value: 0, ammo: n, taken: false });
}
/** The tank drives over a crate: true when it was taken (full racks leave a rounds crate lying). */
function takeCrate(p) {
  if (p.ammo) {
    const room = ammoMax() - ammoTotal(); if (room <= 0) return false;
    const k = Math.min(room, p.ammo), type = rng() < 0.5 ? 'he' : rng() < 0.6 ? 'ap' : 'frag';
    state.ammo[type] += k; floatText(p.x, hAt(p.x, p.z) + 2, p.z, '+' + k + ' ' + SHELLS[type].short, '#ffe08a'); sfx('coin');
    say('Equipaggio', 'Cassa di munizioni: +' + k + ' ' + SHELLS[type].name.toLowerCase() + '.', '#ffe08a');
    return true;
  }
  const M = SYSTEMS[p.loot]; state.owned.push(p.loot); sfx('coin');
  floatText(p.x, hAt(p.x, p.z) + 2, p.z, M.name, '#8fe0ff');
  if (state.systems.length < sysSlots()) { state.systems.push(p.loot); state.stats = null; say('Equipaggio', 'Trovato e montato: ' + M.name + '. ' + M.desc, '#8fe0ff'); }
  else say('Equipaggio', 'Trovato: ' + M.name + '. Montalo all\'officina, all\'uscita (Sistemi avanzati).', '#8fe0ff');
  return true;
}
/** A few crates of rounds by the road of a new map (they are rare). */
function scatterCrates() {
  const rm = world.sites.roadMain; if (rm.length < 30) return;
  for (let k = 0; k < tune.ammo_crates; k++) {
    const p = rm[Math.floor(rm.length * (0.25 + rng() * 0.6))], side = rng() < 0.5 ? 1 : -1;
    dropAmmo(p[0] + side * 5, p[1] + side * 3, tune.ammo_crate_size, 1);
  }
}

// ---- The soldiers' trades -------------------------------------------------------------------------------------
/** What each kind of soldier does, for the barracks. */
const ROLE_DESC = {
  ltank: 'Carro leggero: cannone esplosivo contro la fanteria e le coperture.',
  td: 'Cacciacarri: cannone lungo e perforante contro carri e mezzi; torretta fissa, lento a girarsi.',
  jeep: 'Jeep: veloce, 4 soldati a bordo sparano dai finestrini, mitragliatrice.',
  htrack: 'Half Track: 6 soldati a bordo sparano dai finestrini, mitragliatrice pesante, scafo leggero.',
  recruit: 'Poco efficace, nessun bonus. Con l\'esperienza sceglie un incarico.',
  rifle: 'Fucile affidabile: la spina dorsale della squadra.',
  mg: 'Più lento; sopprime di più; da fermo alza un nido di mitragliatrice (cadenza e soppressione).',
  medic: 'Cura chi gli sta vicino con 100 di potere per settore; corre dai feriti e può salvare chi cade.',
  eng: 'Fuori dal fuoco ripara i mezzi (anche il carro) coi rottami; granate sulla fanteria, anche negli edifici.',
  radio: 'Raggio radio suo: se tocca quello del carro collega squadra e vicini; fa da ponte con altri operatori.',
  scout: 'Riceve ordini anche fuori portata radio; vede lontano, corre; debole in combattimento.',
  sniper: 'Ordini fuori portata radio, tiro lunghissimo, piano più alto degli edifici, spara su chi vedono gli alleati.',
  at: 'Lanciarazzi a carica cava contro i mezzi, lento a ricaricare; debole con la fanteria.',
};
/** The squads' specialisations: read from who is in the squad, each with its bonus or malus. */
const TRAITS = []; // the make-up bonuses are off for now (iteration 63): they come back if the game needs them
const NO_MOD = Object.freeze({ acc: 1, sup: 1, taken: 1, coverK: 1, rate: 1, sight: 1, speed: 1, scatter: 1, range: 1, build: 1 });
/** The specialisations a squad of these kinds gets. */
function traitsOf(kinds) {
  const c = { n: kinds.length, kinds: new Set(kinds).size };
  for (const k of [...INF_KINDS, ...VEH_KINDS]) c[k] = 0;
  for (const k of kinds) c[k]++;
  return TRAITS.filter(t => t.test(c));
}
/** A squad's combined multipliers from its specialisations (kept until who is alive in it changes). */
function squadMod(sq) {
  if (!sq) return NO_MOD;
  const kinds = sq.members.filter(m => m && m.alive && !m.veh).map(m => m.kind), key = kinds.join();
  if (sq.modKey === key && sq.mod) return sq.mod;
  const m = Object.assign({}, NO_MOD), tr = traitsOf(kinds);
  for (const t of tr) for (const k in t.mod) m[k] *= t.mod[k];
  // iteration 116 (design/vehicle-modules-v2.md: "Squadre, fase 2b"): what a partner adds. A scout beside a sniper spots
  // for him (range and sight); an engineer digs the machine gun's nest and the sandbags faster. Medics already heal.
  if (kinds.includes('sniper') && kinds.includes('scout')) { m.range *= tune.spotter_k; m.sight *= tune.spotter_k; }
  if (kinds.includes('eng')) m.build *= tune.eng_nest_k;
  sq.modKey = key; sq.mod = m; sq.traits = tr;
  return m;
}
/** One unit's multipliers: its squad's, for our soldiers; none for everyone else. */
function modOf(e) { return e && e.team === 0 && e.squad && !e.veh ? squadMod(e.squad) : NO_MOD; }

// ---- The radio: the tank's ring, stretched by radiomen ------------------------------------------------------------
/**
 * Radio operators linked to the tank (iteration 63): one whose own ring (radio_op_range) touches the
 * tank's, and in turn one whose ring touches a linked operator's. Cached for the step.
 */
function relays() {
  if (state.relayN === state.stepN && state.relayL) return state.relayL;
  const tk = state.tank, R = tankStats().radio, r = tune.radio_op_range, out = [];
  if (tk && tk.alive) {
    const ops = state.ents.filter(e => e.alive && e.team === 0 && e.kind === 'radio' && !e.inside);
    for (const o of ops) if (dist2(o, tk) <= (R + r) ** 2) out.push(o);
    for (let k = 0; k < out.length; k++) for (const o of ops) if (!out.includes(o) && dist2(o, out[k]) <= (2 * r) ** 2) out.push(o); // the chain
  }
  state.relayL = out; state.relayN = state.stepN;
  return out;
}
/** True when soldier m gets the tank's orders: scouts and snipers always; else inside the tank's ring or a linked operator's. */
function heardAt(m) {
  const tk = state.tank; if (!tk || !tk.alive || !m) return false;
  if (m === tk || m.inside || m.kind === 'scout' || m.kind === 'sniper') return true;
  const R = tankStats().radio; if (dist2(m, tk) <= R * R) return true;
  return relays().some(r => dist2(r, m) <= tune.radio_op_range ** 2);
}
/** How far a friendly unit spots enemies. */
function sightOf(f) {
  if (f === state.tank) return tankStats().sight;
  const r = f.kind === 'sniper' ? tune.sniper_sight : f.kind === 'scout' ? tune.scout_sight : tune.sight_range;
  return r * modOf(f).sight;
}

// ---- Exploration and sensors --------------------------------------------------------------------------------
/**
 * The map is unknown until explored: a 2x2 cell counts as explored once someone saw it, or once it was
 * inside the tank's sensor bubble (a plain circle, wider than sight, needing no line of view). T holds
 * the cells seen this tick. world.exp eases toward world.expT so the edge moves softly.
 */
function exploreUpdate(T, G) {
  if (!world.expT || world.expT.length !== G * G || world.expGen !== world.gen) { world.expT = new Uint8Array(G * G); world.exp = new Float32Array(G * G); world.expGen = world.gen; }
  const E = world.expT, tk = state.tank, r = tankStats().sensor;
  if (!tune.fog) E.fill(1); else for (let i = 0; i < G * G; i++) if (T[i]) E[i] = 1;
  if (r && tk && tk.alive) {
    const cx = tk.x / 2, cz = tk.z / 2, rr = r / 2;
    for (let z = Math.max(0, Math.floor(cz - rr)); z <= Math.min(G - 1, Math.ceil(cz + rr)); z++)
      for (let x = Math.max(0, Math.floor(cx - rr)); x <= Math.min(G - 1, Math.ceil(cx + rr)); x++)
        if ((x + 0.5 - cx) ** 2 + (z + 0.5 - cz) ** 2 <= rr * rr) E[x + G * z] = 1;
  }
  // iteration 154: a pocket the eye missed behind a wall (a cell with 6 of its 8 neighbours known) counts as known, so
  // the dust's edge does not ring every courtyard
  for (let z = 1; z < G - 1; z++) for (let x = 1; x < G - 1; x++) {
    const i = x + G * z; if (E[i]) continue;
    const k = E[i - 1] + E[i + 1] + E[i - G] + E[i + G] + E[i - G - 1] + E[i - G + 1] + E[i + G - 1] + E[i + G + 1];
    if (k >= 6) E[i] = 1;
  }
  const X = world.exp; for (let i = 0; i < G * G; i++) X[i] += (E[i] - X[i]) * 0.5;
}
/** True when the map cell at world (x,z) has been explored. */
function explored(x, z) {
  const G = world.visG, E = world.expT; if (!E || !G) return false;
  const cx = Math.max(0, Math.min(G - 1, Math.floor(x) >> 1)), cz = Math.max(0, Math.min(G - 1, Math.floor(z) >> 1));
  return E[cx + G * cz] === 1;
}
/**
 * The radar (advanced sensors): every radarT seconds it marks where the unseen enemies within its range
 * stand, as blips that say nothing of what they are. Called with the fog's tick.
 */
function radarUpdate(dt) {
  const S = tankStats(), tk = state.tank;
  if (!S.radar || !tk.alive) { state.blips = []; return; }
  state.radarT = (state.radarT || 0) - dt;
  if (state.radarT > 0) return;
  state.radarT = S.radarT; state.radarAt = state.t;
  state.blips = state.ents.filter(e => e.alive && e.team === 1 && !e.seen && dist2(e, tk) <= S.radar * S.radar).map(e => ({ x: e.x, z: e.z }));
  if (state.blips.length) sfx('radio');
}
/** Blip markers on the 3D view: pulsing red rings that fade before the next sweep. */
function drawBlips3D() {
  if (!state.blips || !state.blips.length) return;
  const age = (state.t - (state.radarAt || 0)) / Math.max(0.5, tankStats().radarT || 1), a = Math.max(0.15, 1 - age * 0.8);
  for (const b of state.blips) {
    const p = toScreen(b.x, hAt(b.x, b.z) + 0.5, b.z); if (!p.on) continue;
    const r = 7 + (age * 14) % 10;
    ctx.globalAlpha = a; ctx.strokeStyle = '#ff6a4a'; ctx.lineWidth = 2;
    ctx.beginPath(); ctx.arc(p.x, p.y, r, 0, Math.PI * 2); ctx.stroke();
    ctx.fillStyle = '#ff6a4a'; ctx.beginPath(); ctx.arc(p.x, p.y, 2.5, 0, Math.PI * 2); ctx.fill();
    ctx.globalAlpha = 1;
  }
}
/** Blips on the minimap (inside its transform; k: its scale). */
function minimapBlips(k) {
  if (!state.blips || !state.blips.length) return;
  const age = (state.t - (state.radarAt || 0)) / Math.max(0.5, tankStats().radarT || 1);
  ctx.globalAlpha = Math.max(0.25, 1 - age * 0.7); ctx.strokeStyle = '#ff6a4a'; ctx.lineWidth = 1.6 / k;
  for (const b of state.blips) { ctx.beginPath(); ctx.arc(b.x, b.z, 3 + (age * 3) % 3, 0, Math.PI * 2); ctx.stroke(); }
  const tk = state.tank; ctx.globalAlpha = 0.35; ctx.setLineDash([2 / k, 3 / k]);
  ctx.beginPath(); ctx.arc(tk.x, tk.z, tankStats().radar, 0, Math.PI * 2); ctx.stroke(); ctx.setLineDash([]);
  ctx.globalAlpha = 1;
}

// ---- Each role's skill, every step -------------------------------------------------------------------------
/** The medic, the engineer, the machine gunner: what they do on their own beside fighting. */
function roleSkill(e, dt) {
  if (e.team !== 0 || e.inside) return;
  if (e.kind === 'eng') engGrenade(e); // from a window too
  if (e.garrison) return;
  if (e.kind === 'medic') medicSkill(e, dt);
  else if (e.kind === 'eng') engSkill(e, dt);
  else if (e.kind === 'mg') mgNest(e);
}
/** A medic's healing power (iteration 63): medic_power at the start of each sector, spent hp for hp. */
function medPower(e) { return e.med ?? (e.med = tune.medic_power); }
function medicSkill(e, dt) {
  let tended = false;
  if (medPower(e) <= 0) return; // nothing left in the bag
  for (const o of state.ents) {
    if (!o.alive || o.team !== 0 || o.veh || o.inside || o.hp >= o.maxhp || dist2(o, e) > tune.medic_radius ** 2) continue;
    const h = Math.min(o.maxhp - o.hp, tune.medic_heal * dt, e.med); o.hp += h; e.med -= h; tended = true;
    giveXp(e, h * tune.xp_heal); // iteration 147: a medic learns by healing
    if (e.med <= 0) { say(e.squad ? e.squad.name : 'Medico', 'Il medico ha finito le bende.', '#e0a070'); break; }
    o.healAcc = (o.healAcc || 0) + h;
    if (o.healAcc >= 5) { floatText(o.x, o.y + 2.2, o.z, '+' + Math.round(o.healAcc), '#7fe07a'); o.healAcc = 0; }
  }
  if (tended) { if (state.t - (e.fxT || -9) > 0.5) { e.fxT = state.t; state.fx.push({ kind: 'smoke', x: e.x, y: e.y + 1.4, z: e.z, t: 0, life: 0.6, s: 0.3, rise: 1.2, col: 0x8fe08a }); } return; }
  // nobody to tend here: to the nearest wounded friend not too far, unless the squad is on the march
  const sq = e.squad, marching = sq && sq.order && sq.order.t === 'move' && !sq.order.done;
  if (e.moving || marching || state.t - (e.seekT || -9) < 1.5) return;
  e.seekT = state.t;
  // iteration 133 (the audit: the medic went to a wounded man, the squad called him back to his place, and again): the
  // worst hurt within medic_seek (the nearer the better) becomes his task, as if the player had given it (squads.js
  // taskStep): he stays beside him till he is well, and nothing else moves him meanwhile
  if (e.task) return;
  let best = null, bs = -1e9;
  for (const o of state.ents) {
    if (!o.alive || o === e || o.team !== 0 || o.veh || o.inside || o.garrison || o.hp >= o.maxhp * 0.85) continue;
    const d = Math.sqrt(dist2(o, e)); if (d > tune.medic_seek) continue;
    const s = (1 - o.hp / o.maxhp) * 20 - d; if (s > bs) { bs = s; best = o; }
  }
  if (best && dist2(best, e) > (tune.medic_radius * 0.6) ** 2) e.task = { k: 'heal', o: best, auto: true, ord: sq && sq.order, t0: state.t, goT: -9 };
}
/**
 * A soldier of ours who would die with a medic close by is saved (once or twice a sector, by chance):
 * he gets up with a little health. True when he was saved.
 */
function medicSave(e, kind) {
  if (e.team !== 0 || e.veh || e.kind === 'tank' || kind === 'drown' || kind === 'crush' || (e.saved || 0) >= 2) return false;
  const m = state.ents.find(o => o.alive && o !== e && o.kind === 'medic' && o.team === 0 && !o.inside && medPower(o) >= tune.medic_save_cost && dist2(o, e) < tune.medic_save_radius ** 2);
  if (!m || rng() >= tune.medic_save) return false;
  e.saved = (e.saved || 0) + 1; e.hp = e.maxhp * 0.3; e.supT = state.t + 2; m.med -= tune.medic_save_cost;
  giveXp(m, tune.xp_save); // iteration 147
  floatText(e.x, e.y + 2.4, e.z, 'salvato dal medico', '#7fe07a');
  if (e.squad) say(e.squad.name, 'Medico! ...È vivo, lo rimettiamo in piedi!', '#7fe07a');
  return true;
}
function engSkill(e, dt) {
  // repairs our vehicles beside him, the command tank too: out of the fight only, paid in scrap (iteration 63)
  const calm = !e.target && state.t - (e.combatT || -99) > tune.eng_calm;
  if (calm && state.scrap > 0) for (const v of state.ents) {
    if (!v.alive || v.team !== 0 || !v.veh || v.hp >= v.maxhp || dist2(v, e) > (tune.eng_radius + v.rad) ** 2) continue;
    const h = Math.min(v.maxhp - v.hp, tune.eng_repair * dt, state.scrap / Math.max(0.01, tune.eng_scrap_hp));
    v.hp += h; v.fixAcc = (v.fixAcc || 0) + h; e.scrapAcc = (e.scrapAcc || 0) + h * tune.eng_scrap_hp;
    giveXp(e, h * tune.xp_repair); // iteration 147: an engineer learns by repairing
    if (e.scrapAcc >= 1) { const n = Math.floor(e.scrapAcc); state.scrap = Math.max(0, state.scrap - n); e.scrapAcc -= n; }
    if (v.fixAcc >= 8) { floatText(v.x, v.y + 3, v.z, '+' + Math.round(v.fixAcc) + ' riparato', '#9fd8ff'); v.fixAcc = 0; }
    break;
  }
  // standing still without solid cover, a threat about or told to hold: sandbags in front of him
  if (e.moving || e.cover >= 2 || state.t - (e.buildT || -99) < tune.eng_build_time * modOf(e).build) return;
  const th = (e.target && e.target.alive && e.target) || (e.threat && e.threat.alive && state.t - (e.combatT || -99) < 8 && e.threat);
  const sq = e.squad, holding = sq && sq.order && (sq.order.t === 'hold' || (sq.order.t === 'move' && sq.order.done));
  if (!th || !holding) return; // iteration 116: both, never a wall toward wherever he happened to look
  e.buildT = state.t;
  if (placeBags(e, angTo(e, th))) { floatText(e.x, e.y + 2.2, e.z, 'sacchi di sabbia', '#e0c890'); sfx('crunch', e.x, e.z); giveXp(e, tune.xp_build); }
}
/**
 * Sandbags in front of soldier e toward bearing a. A row of three (an engineer's), or with crescent a machine gun's
 * nest (iteration 116): five bags on an arc of +-nest_arc degrees, nest_radius ahead, the gun's field of fire. A cell
 * already taken (bags from before, a wall, a unit) is left as it is, so a nest never doubles. How many went down.
 */
function placeBags(e, a, crescent) {
  const g0 = hAt(e.x, e.z), cells = [];
  if (crescent) {
    const A = tune.nest_arc * Math.PI / 180, r = tune.nest_radius;
    for (let k = -2; k <= 2; k++) { const b = a + A * k / 2; cells.push([Math.floor(e.x + Math.sin(b) * r), Math.floor(e.z + Math.cos(b) * r)]); }
  } else {
    const fx = Math.sin(a), fz = Math.cos(a);
    for (const s of [-1, 0, 1]) cells.push([Math.floor(e.x + fx * 1.4 + fz * s), Math.floor(e.z + fz * 1.4 - fx * s)]);
  }
  let n = 0; const done = new Set();
  for (const [x, z] of cells) {
    if (done.has(x + ',' + z) || !inMap(x, z)) continue; done.add(x + ',' + z);
    if (x === Math.floor(e.x) && z === Math.floor(e.z)) continue; // never on his own feet
    const g = hAt(x + 0.5, z + 0.5); if (Math.abs(g - g0) > 1 || getV(x, g, z) !== V.AIR || structSolidAt(x + 0.5, g - 0.5, z + 0.5) === 1) continue; // bags from before (they raise the ground hAt reads): never a second row on top
    if (state.ents.some(o => o.alive && Math.floor(o.x) === x && Math.floor(o.z) === z)) continue;
    placeFine(x, g, z, V.BAG); n++; // on the fine grid (js/structs.js)
  }
  return n;
}
/**
 * The engineer's grenade (iteration 63): every grenade_cd seconds at the nearest enemy soldier within
 * grenade_range he sees, or who holds a building; splinters that walls and windows do not stop.
 */
function engGrenade(e) {
  if (state.t - (e.nadeT ?? -99) < tune.grenade_cd || (e.squad && roe(e) === 'hold')) return;
  let best = null, bd = tune.grenade_range ** 2;
  for (const o of state.ents) {
    if (!o.alive || o.team !== 1 || o.veh || o.inside) continue;
    const d = dist2(e, o); if (d < 9 || d >= bd) continue;
    if (o.garrison || canSee(e, o)) { bd = d; best = o; }
  }
  if (!best) return;
  e.nadeT = state.t;
  const D = Math.sqrt(bd), tx = best.x + (rng() - 0.5) * 1.2, tz = best.z + (rng() - 0.5) * 1.2;
  launch({ kind: 'mortar', grenade: true, team: 0, owner: e, dmg: tune.grenade_damage, blast: tune.grenade_blast, dtype: 'frag' }, e.x, e.y + 1.7, e.z, tx, best.y + 0.6, tz, D / (1.1 + D / 24), 14);
  floatText(e.x, e.y + 2.4, e.z, 'granata!', '#ffd36a');
}
/**
 * The machine gunner's nest (iteration 63; iteration 116 the "weird nests" fixed): he digs in only when there is a
 * front to face, a threat about or a bearing given by the order (the dragged arrow, a fortify order), and only once
 * still for nest_time (halved by an engineer in the squad). The bags go in a crescent toward that front, never toward
 * wherever he happened to look. Set, his gun fires faster and pins longer, till he moves.
 */
function mgNest(e) {
  if (e.moving) { e.nest = false; e.stillT = state.t; return; }
  if (e.nest) return;
  if (e.stillT == null) e.stillT = state.t; // never moved: still from now
  const th = (e.target && e.target.alive && e.target) || (e.threat && e.threat.alive && state.t - (e.combatT || -99) < 8 && e.threat);
  const sq = e.squad, holding = sq && sq.order && (sq.order.t === 'hold' || (sq.order.t === 'move' && sq.order.done));
  const face = th ? angTo(e, th) : holding && e.face != null ? e.face : null;
  if (face == null || state.t - e.stillT < tune.nest_time * modOf(e).build) return;
  e.nest = true; e.nestFace = face; placeBags(e, face, true);
  floatText(e.x, e.y + 2.2, e.z, 'nido di mitragliatrice', '#e0c890'); sfx('crunch', e.x, e.z);
}

// The weapon, rounds and advanced systems are shown and bought on the vehicle screen (js/systems/tankscreen.js).
