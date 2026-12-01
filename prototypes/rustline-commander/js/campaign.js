// PROTOTYPE - NOT FOR PRODUCTION
// Question: guidare il carro, anticipare la torretta lenta e dirigere squadre fragili entro il raggio radio su un terreno che si sbriciola è divertente per un run da 15-20 minuti?
// Date: 2026-11-26
// The campaign: an open region of sectors joined by roads (iteration 158), each a battle map to escape from by its exit
// or by finishing its mission; the Horde's front sweeping the region one step per move; neutral people met on the way
// with choices and side jobs; the Horde's hunters after a while on a map; and the last stand at the army's camp.
'use strict';

// ---- The campaign map ---------------------------------------------------------------------------------
// FACTIONS: js/factions.js
const LEVEL = ['', 'bassa', 'media', 'alta'], PLENTY = ['', 'pochi', 'discreti', 'molti'];
/**
 * The mission registry (missions.js fills it; this file runs whatever is there). An entry:
 *   name, brief (the SITREP), tag (the label over its target), sign (the hint on the campaign map),
 *   w (its chance in pickMission, in registration order; minCol + instead: before that column it is
 *   another), fallback (picked when the chances run out), startsDone, exitOnly (only the exit lets you go);
 * and its steps, all optional: prepare(M, n) right after the map is built, setup(M, n) after the factions,
 *   update(M, dt) each step while not done, exitShut(M) (true keeps the exit shut), leave(M) on leaving,
 *   line(M) (the line under the minimap, or null), tags(M, tag) (marks on the map), minimap(M, ring).
 */
const MISSIONS = adopt('mission', {});
function registerMission(id, D) { return register('mission', id, D); }
/** The entry of the sector's mission (its kind can change in prepare: a camp mission with no camp). */
function missionOf(M) { return MISSIONS[M.kind]; }
/** A sector's mission (not in the first sector: that one is set by hand): one roll over the chances. */
function pickMission(col) {
  const m = rng(); let acc = 0;
  for (const id in MISSIONS) {
    const D = MISSIONS[id]; if (!D.w) continue;
    acc += D.w; if (m < acc) return col < (D.minCol || 0) ? D.instead : id;
  }
  for (const id in MISSIONS) if (MISSIONS[id].fallback) return id;
  return 'exit';
}

/** The biomes' colours on the campaign screen (iteration 158). */
const BIOME_MAPCOL = { desert: '#6e5532', forest: '#34492c', ice: '#5c6874', ash: '#463e38' };
/** The region is this many times wider than tall: distances on it are measured so. */
const REGION_AX = 1.8;
function regionDist(a, b) { return Math.hypot((a.u - b.u) * REGION_AX, a.v - b.v); }
/**
 * A new campaign (iteration 158, the director: "Regione aperta, ma l'avanzamento dell'Orda elimina opzioni"): an open
 * region of sectors joined by roads, the start on the left, the army's camp on the right. The land comes first
 * (biome patches, the great road, cities, wells, passes), then each sector's own rolls. A sector: u, v its place
 * (0..1), col its depth 0..7 (the difficulty, as the old columns were), next its roads (both ways). The Horde's
 * front (camp.front) sweeps from the left one step per move; the sectors it reaches are lost for good.
 */
function newCampaign() {
  const nodes = [], K = Math.round(tune.region_sectors);
  const mk = (u, v) => { const n = { id: nodes.length, u, v, next: [] }; nodes.push(n); return n; };
  const start = mk(0.03, 0.42 + rng() * 0.16);
  for (let tries = 0, minD = 0.24; nodes.length < K + 1 && tries < 6000; tries++) {
    if (tries % 300 === 299) minD *= 0.93; // too tight: loosen
    const c = { u: 0.1 + rng() * 0.8, v: 0.06 + rng() * 0.88 };
    if (nodes.every(o => regionDist(o, c) > minD)) mk(c.u, c.v);
  }
  const fin = mk(0.97, 0.4 + rng() * 0.2);
  // roads: the shortest links first, none crossing another, at most 4 out of a sector
  const side = (p, q, r) => Math.sign((q.u - p.u) * (r.v - p.v) - (q.v - p.v) * (r.u - p.u));
  const cross = (a, b, c, d) => a !== c && a !== d && b !== c && b !== d && side(a, b, c) !== side(a, b, d) && side(c, d, a) !== side(c, d, b);
  const edges = [], link = (a, b) => { a.next.push(b.id); b.next.push(a.id); edges.push([a, b]); };
  const free = (a, b) => a !== b && !a.next.includes(b.id) && !edges.some(([c, d]) => cross(a, b, c, d));
  const pairs = [];
  for (let i = 0; i < nodes.length; i++) for (let j = i + 1; j < nodes.length; j++) pairs.push([nodes[i], nodes[j], regionDist(nodes[i], nodes[j])]);
  pairs.sort((p, q) => p[2] - q[2]);
  for (const [a, b, d] of pairs) if (d < 0.46 && a.next.length < 4 && b.next.length < 4 && free(a, b)) link(a, b);
  // no dead ends: every sector has a road deeper, so every one leads to the army (and the region is one piece)
  for (const a of nodes) if (a !== fin && !a.next.some(id => nodes[id].u > a.u)) {
    const deeper = nodes.filter(o => o.u > a.u).sort((p, q) => regionDist(a, p) - regionDist(a, q));
    link(a, deeper.find(o => free(a, o)) || deeper[0]);
  }
  // the land: biome patches, then the places
  const seeds = [];
  for (let k = 0; k < 5; k++) seeds.push({ u: rng(), v: rng(), b: biomeIds()[Math.floor(rng() * biomeIds().length)] });
  const inner = nodes.filter(n => n !== start && n !== fin), pickInner = () => inner[Math.floor(rng() * inner.length)];
  const road = regionPath(nodes, start, fin, (a, b) => regionDist(a, b)); // the great road: the shortest way across
  for (const n of road) n.road = true;
  for (let k = 0; k < 2; k++) { const c = pickInner(); c.city = true; for (const id of c.next) if (nodes[id] !== start && nodes[id] !== fin && rng() < 0.5) nodes[id].city = true; }
  for (let k = 0, t = 0; k < 3 && t < 40; t++) { const w = pickInner(); if (!w.city && !w.wells) { w.wells = true; k++; } }
  for (let k = 0, t = 0; k < 3 && t < 40; t++) { const p = pickInner(); if (!p.city && !p.wells && !p.pass) { p.pass = true; k++; } }
  const plain = layoutIds().filter(l => l !== 'city');
  for (const n of nodes) {
    const c = n.col = Math.max(0, Math.min(7, Math.round(n.u * 7)));
    n.y = n.v;
    n.enemy = Math.max(1, Math.min(3, 1 + Math.floor(c / 3) + (rng() < 0.4 ? 1 : 0) - (rng() < 0.25 ? 1 : 0)));
    n.scrap = 1 + Math.floor(rng() * 3);
    n.faction = null; // who holds the sector: the zones, after the land (iteration 159, js/systems/territory.js)
    n.outpost = rng() < 0.3;
    n.biome = regionBiome(seeds, n.u, n.v);
    n.layout = n.city ? 'city' : n.wells ? (rng() < 0.5 ? 'villages' : 'rural') : plain[Math.floor(rng() * plain.length)];
    n.geo = geoIds()[Math.floor(rng() * geoIds().length)];
    if (rng() < tune.geo_combo) { const o = geoIds().filter(g => g !== n.geo && geoPairs(n.geo, g)); n.geo2 = o[Math.floor(rng() * o.length)]; }
    const sh = rng(); n.shape = n.pass ? 'valley' : sh < 0.55 ? 'open' : sh < 0.7 ? 'valley' : 'basin';
    n.size = n.shape === 'valley' ? 224 : [160, 192, 208][Math.floor(rng() * 3)];
    n.mission = pickMission(c); // the mission registry
  }
  // the first sector: few raiders, prisoners to free and deserters to meet, so the tank finds its first men
  Object.assign(start, { enemy: 1, scrap: 2, faction: 'coloni', outpost: false, mission: 'rescue', layout: rng() < 0.5 ? 'rural' : 'villages' });
  Object.assign(fin, { final: true, enemy: 3, faction: null, outpost: true, mission: 'defend' });
  start.st = 'tranquillo'; start.orig = 'coloni';
  const fac = regionFactions(nodes, start, fin); // iteration 159: each faction takes root where the land is like it
  // the front: it keeps tune.front_spare moves behind a tank that takes the shortest way
  const hops = regionPath(nodes, start, fin, () => 1).length - 1, step = (fin.u - start.u) / hops, F0 = start.u - 0.06 - tune.front_spare * step; // as fast as the tank on the shortest way, front_spare moves behind
  const jag = [rng() * 6.3, rng() * 6.3];
  state.camp = { nodes, seeds, cur: 0, visited: [0], lost: 0, sector: 1, played: 0, moves: 0, rep: {}, front: F0, frontStep: step, jag, hops, fac, news: [] };
  initClocks(state.camp); // iteration 160: the ambitions' clocks, the wars, the deeds (js/systems/territory.js)
  emit('campaignStart'); // core.js events: the trails over several sectors (missions.js)
}
/** The biome at a place in the region: the nearest patch. */
function regionBiome(seeds, u, v) { let b = seeds[0].b, bd = 9; for (const s of seeds) { const d = Math.hypot((s.u - u) * REGION_AX, s.v - v); if (d < bd) { bd = d; b = s.b; } } return b; }
/** The shortest way from a to b on the roads (Dijkstra, cost w per road), as a list of sectors. */
function regionPath(nodes, a, b, w) {
  const D = nodes.map(() => Infinity), P = nodes.map(() => -1), done = new Set(); D[a.id] = 0;
  for (;;) {
    let u = -1; for (let i = 0; i < nodes.length; i++) if (!done.has(i) && D[i] < Infinity && (u < 0 || D[i] < D[u])) u = i;
    if (u < 0 || u === b.id) break;
    done.add(u);
    for (const v of nodes[u].next) { const d = D[u] + w(nodes[u], nodes[v]); if (d < D[v]) { D[v] = d; P[v] = u; } }
  }
  const out = []; for (let i = b.id; i >= 0; i = P[i]) out.unshift(nodes[i]);
  return out[0] === a ? out : [a, b];
}
function campNode(id) { return state.camp.nodes[id] || null; }
/** The sectors of a depth (0..7), the nearest depth if none: the army's camp for 7. For the level test and the trails. */
function nodesAtDepth(c) { const N = state.camp.nodes; if (c >= 7) return N.filter(n => n.final); for (let d = 0; d < 8; d++) { const L = N.filter(n => !n.final && Math.abs(n.col - c) === d); if (L.length) return L; } return [N[0]]; }
/** The roads from n that lead deeper (toward the army): where a trail follows the tank. */
function aheadOf(n) { return n.next.filter(id => state.camp.nodes[id].u > n.u); }
/** The front's bend at height v of the region: it does not advance as a straight line. */
function frontJag(v) { const J = state.camp.jag; return 0.035 * Math.sin(6.28 * v * 1.3 + J[0]) + 0.02 * Math.sin(6.28 * v * 3.1 + J[1]); }
/** Is sector n behind the front (F: the front's place, now by default)? The army's camp never is. */
function overrun(n, F) { if (n.final || (F == null && n.hold === state.camp.moves)) return false; return n.u + frontJag(n.v) < (F ?? state.camp.front); } // a thriving settlement holds it one turn (iteration 159)
/** The roads the tank can take now: not to a lost sector, nor back to a visited one the front reaches with this move. */
function reachable() {
  const C = state.camp, cur = campNode(C.cur); if (!cur) return [];
  const F = C.front + C.frontStep, R = cur.next.map(campNode).filter(n => !overrun(n) && !(C.visited.includes(n.id) && overrun(n, F)));
  return R.length ? R : cur.next.map(campNode).filter(n => n.u > cur.u); // cut off: only forward, through the Horde
}
/** One move on the region: the front steps; a new sector is played, a visited one only crossed. */
function travelTo(n) {
  const C = state.camp; C.front += C.frontStep; C.moves++;
  C.dest = n.id; worldTurn(); politicsTurn(); // iteration 160: ambitions and wars // iteration 159: the front razes, crises end, factions spread (js/systems/territory.js); the sector the tank heads for stays as the SITREP said
  if (overrun(n)) n.caught = true; // the Horde is there first: the hunters come sooner
  if (C.visited.includes(n.id)) {
    C.cur = n.id; state.campMsg = 'Attraversi ' + regionName(n) + ' senza fermarti. Il fronte dell\'Orda avanza.';
    saveRun('map'); sfx('radio'); return;
  }
  state.campMsg = '';
  startNode(n, state.carry);
}
/** A sector's name on the region: its place and its land. */
function regionName(n) { return n.final ? 'il campo dell\'esercito' : (n.city ? 'la città' : n.wells ? 'i pozzi' : n.pass ? 'il passo' : 'il settore') + ' (' + BIOMES[n.biome].name.toLowerCase() + ')'; }
/** What a sector's map holds, from its SITREP. */
function nodeSpec(n) {
  if (n.final) return { final: true, camps: 0, outposts: 0, wrecks: 5, patrolK: 0, startBase: true, tier: 3, biome: n.biome, layout: n.layout, geos: ['hills'], shape: 'open', size: 176 };
  if (n.quiet) return { faction: n.faction, biome: n.biome, layout: n.layout, geos: [n.geo, n.geo2].filter(Boolean), shape: n.shape, size: n.size, camps: 0, outposts: 0, wrecks: 2, patrolK: 0, tier: 1 }; // the level test without enemies
  return { faction: n.st === 'distrutto' ? null : n.faction, ruins: n.st === 'distrutto', biome: n.biome, layout: n.layout, geos: [n.geo, n.geo2].filter(Boolean), shape: n.shape, size: n.size, camps: n.enemy + 1, outposts: 0, wrecks: [0, 1, 2, 3][n.scrap], patrolK: [0, 0.35, 0.7, 1.1][n.enemy], tier: Math.min(3, 1 + Math.floor(n.col / 3)) };
}
/** Leaves for sector n: makes its map and brings the tank and whoever came along. */
function startNode(n, carry) {
  const entry = runEntry(n, carry); // iteration 155: what rebuilds this sector from its entry (js/systems/runsave.js)
  state.camp.cur = n.id; if (!state.camp.visited.includes(n.id)) state.camp.visited.push(n.id);
  state.camp.played = (state.camp.played || 0) + 1; state.camp.sector = state.camp.played; // iteration 158: the sectors played so far
  world.spec = nodeSpec(n); state.node = n; state.final = !!n.final;
  state.t = 0;
  newRun(carry);
  state.entry = entry; saveRun('sector'); // only a real run writes it (state.saveOn)
  state.goScene = 'play';
}

// ---- What crosses from one map to the next -------------------------------------------------------------
/** The tank, the scrap and the soldiers in radio reach (or on board); everyone else stays behind. */
function carryOut() {
  const tk = state.tank, R = tankStats().radio, with_ = m => m && m.alive && (m.inside || dist2(m, tk) <= R * R);
  let lost = 0;
  const squads = [];
  for (const sq of state.squads) {
    const slots = [], mem = [];
    const with_ = m => m && m.alive && heardAt(m);
    sq.slots.forEach((k, i) => {
      const m = sq.members[i];
      if (!m || !m.alive) return; // the fallen are gone
      if (!with_(m)) { lost++; return; }
      if (!m.veh) giveXp(m, tune.xp_sector); // iteration 147: alive at the end of the map, and along with the tank
      slots.push(k); mem.push({ kind: m.kind, rank: m.rank || 0, xp: m.xp || 0, hp: m.veh ? m.hp / m.maxhp : 1, name: m.name, fem: m.fem });
    });
    if (mem.length) squads.push({ name: sq.name, named: !!sq.named, color: sq.color, roe: roeOf(sq).k, gait: gaitOf(sq).k, form: formOf(sq).k, slots, mem });
  }
  return { hp: tk.hp / tk.maxhp, lv: Object.assign({}, state.lv), systems: state.systems.slice(), owned: state.owned.slice(), weaponsOwned: state.weaponsOwned.slice(),
    ammo: Object.assign({}, state.ammo), shell: state.shell, techKills: state.techKills, crushes: state.crushes, newAch: (state.newAch || []).slice(), hull: state.hull, weapon: state.weapon, scrap: state.scrap, kills: state.kills, camps: state.camps, tankForm: state.tankForm || 'free', squads, lost, time: (state.carryT || 0) + state.t };
}
/** Who would come along now, and who would stay behind (for the exit prompt). */
function exitCount() {
  const tk = state.tank, R = tankStats().radio; let go = 0, stay = 0;
  for (const sq of state.squads) for (const m of alive(sq)) { if (heardAt(m)) go++; else stay++; }
  return { go, stay };
}
/** Brings the carried squads back near (x,z), facing like the tank. */
function restoreSquads(list, x, z) {
  list.forEach((d, j) => {
    const sq = { id: state.squads.length, slots: d.slots.slice(), members: [], order: { t: 'follow' }, selected: false, tick: 0, roe: d.roe || 'free', gait: d.gait === 'stealth' ? 'stealth' : 'run', form: d.form || 'free', name: d.name, named: d.named, color: d.color };
    d.mem.forEach((md, i) => {
      const p = spotNear(x - 3 * (j % 3), z - 3 * Math.floor(j / 3), i);
      const m = spawn(md.kind, p.x, p.z, { rank: md.rank, xp: md.xp, name: md.name, fem: md.fem });
      m.maxhp = unitHp(m); m.hp = Math.max(1, m.maxhp * md.hp); m.squad = sq; m.heading = m.turretYaw = state.tank.heading; sq.members[i] = m;
    });
    state.squads.push(sq); sqColor(sq);
  });
}

// ---- Setting up a sector's map -----------------------------------------------------------------------
/** After newRun built the map: the mission, the people met on the way, the Horde's clock. */
function setupMap() {
  const n = state.node, s = world.sites;
  state.mission = { kind: n.mission, done: !!MISSIONS[n.mission].startsDone, target: null, cache: null };
  state.npcs = []; state.quests = []; state.waveN = 0; state.hordeT = n.final ? tune.final_prep : tune.horde_time * (n.caught ? tune.front_caught_k : 1); state.waveT = 0; state.leaveOK = false; // iteration 158: caught, the front got here first
  const M = state.mission;
  if (missionOf(M).prepare) missionOf(M).prepare(M, n); // right after the map: its target
  // the people met on the way: by the road, away from the camps
  const rm = s.roadMain, want = n.final ? 0 : 1 + (rng() < 0.5 ? 1 : 0);
  const used = new Set();
  for (let k = 0; k < want && rm.length > 30; k++) {
    for (let tries = 0; tries < 30; tries++) {
      const p = rm[Math.floor(rm.length * (0.18 + rng() * 0.6))], side = rng() < 0.5 ? 1 : -1;
      const q = spotNear(p[0] + side * 7, p[1] - side * 5, k);
      if (Math.hypot(q.x - s.start.x, q.z - s.start.z) < 18) continue;
      if (s.camps.some(c => Math.hypot(c.x - q.x, c.z - q.z) < 26)) continue;
      if (state.npcs.some(o => Math.hypot(o.x - q.x, o.z - q.z) < 24)) continue;
      const S = pickRoadScheda(n.faction, used, n.col === 0 && k === 0); used.add(S.id); // iteration 157: a scheda (js/systems/storylets.js)
      state.npcs.push({ x: q.x, z: q.z, ev: S, mk: p => schedaWindow(S, p), done: false, seen: false, kind: S.figura || 'rifle', n: S.figure || 2 });
      break;
    }
  }
  emit('sectorSetup', M, n); // the settlement and its faction (factions.js)
  if (missionOf(M).setup) missionOf(M).setup(M, n); // the mission's own people and places
  emit('sectorSideSetup', M, n); // the trail's step (missions.js)
  if (n.final) setupFinal();
  else {
    say('SITREP', 'Tappa ' + state.camp.sector + ' · profondità ' + (n.col + 1) + '/8' + (n.caught ? ' · L\'ORDA È GIÀ QUI' : '') + ' · ' + BIOME().name + ', ' + LAYOUTS[world.layout].name + ' · ' + MISSIONS[M.kind].brief + ' L\'Orda ci darà la caccia tra ' + fmtT(state.hordeT) + '. (Campagna ' + campSeed + ': ?seed=' + campSeed + ' la rigioca.)', '#ffd9a0');
    say('SITREP', world.geos.map(g => GEOS[g].brief).join(' ') + (world.shape !== 'open' ? ' Mappa: ' + SHAPES[world.shape].name + '.' : '') + ' Nessuna officina qui: riparazioni e modifiche solo all\'uscita dal settore.', '#b6d77a');
    for (const e of newsNow()) say('Notizie', e.t, e.col); // iteration 159: what changed in the region with this move
  }
}
/** The eighth sector: the army's last camp, its squads and tanks, and the Horde's gate. */
function setupFinal() {
  const b = world.sites.start;
  const army = [['rifle', 'rifle', 'rifle', 'rifle', 'mg'], ['rifle', 'rifle', 'at'], ['sniper', 'sniper'], ['ltank'], ['td']];
  let k = 0;
  for (const slots of army) {
    if (state.squads.length >= maxSquads()) break;
    const p = spotNear(b.x + 0.5 + (k % 3 - 1) * 7, b.z + 0.5 + (Math.floor(k / 3) - 0.5) * 7, k);
    const sq = addSquad(slots, p.x, p.z);
    if (sq) { sq.order = { t: 'hold' }; sq.name = (slots[0] === 'ltank' ? 'Carro ' : slots[0] === 'td' ? 'Cacciacarri ' : 'Plotone ') + ['Ascia', 'Brace', 'Corvo', 'Dente', 'Eco'][k]; sq.named = true; }
    k++;
  }
  say('Comando', 'Comandante! Quello che resta dell\'esercito è ai tuoi ordini. Prepara le difese: l\'Orda arriva tra ' + fmtT(state.hordeT) + '.', '#9fe3a0');
}
/** At most this many squads: four more in the last stand, where the army joins. */
function maxSquads() { return tune.max_squads + (state.final ? 4 : 0); }
function fmtT(t) { t = Math.max(0, Math.ceil(t)); return Math.floor(t / 60) + ':' + String(t % 60).padStart(2, '0'); }

// ---- Each step on a sector's map ---------------------------------------------------------------------
function campaignUpdate(dt) {
  const tk = state.tank, M = state.mission; if (!M || !tk.alive) return;
  // the mission, then the trail
  if (!M.done && missionOf(M).update) missionOf(M).update(M, dt);
  emit('sectorStep', M, dt); // missions.js: the trail
  // side jobs
  for (const q of state.quests) {
    if (q.done) continue;
    if ((q.kind === 'camp' && q.site.cleared) || (q.kind === 'kills' && state.kills - q.k0 >= q.n)) {
      q.done = true; state.scrap += q.scrap; sfx('coin');
      say(q.giver, 'Lavoro fatto. Eccovi ' + q.scrap + ' rottami' + (q.recruits ? ' e ' + q.recruits.length + ' volontari.' : '.'), '#ffd36a');
      if (q.recruits) joinSquad(q.recruits, 'Volontari', tk.x - 4, tk.z - 4);
    }
  }
  factionUpdate(dt); // factions.js: jobs, raids, the cult's eyes
  // people on the way: spotted from afar, talked to up close
  for (const p of state.npcs) {
    if (p.done) continue;
    const d = Math.hypot(p.x - tk.x, p.z - tk.z);
    if (!p.seen && d < 46) { p.seen = true; say('Radio', p.fac ? FACTIONS[p.fac].sign + ' in vista. Avvicinati col carro per parlarci.' : 'Gente in vista, sembrano neutrali. Avvicinati col carro per parlarci.', p.fac ? FACTIONS[p.fac].col : '#cfd8e0'); }
    if (d < (p.r || tune.npc_radius) && !state.goScene && !state.tpause) { p.done = true; tk.speed = 0; state.event = { p, ev: withLeave(p.mk ? p.mk(p) : p.ev), res: null }; state.goScene = 'event'; }
  }
  // the Horde's clock
  state.hordeT -= dt;
  if (state.final) finalUpdate(dt);
  else if (state.hordeT <= 0) {
    state.waveT -= dt;
    if (state.waveT <= 0) {
      state.waveN++; state.waveT = tune.wave_every;
      const n = Math.round(tune.wave_size + state.waveN * tune.wave_grow);
      spawnWave(n, Math.min(3, (state.node.col >> 1) + 1 + (state.waveN > 3 ? 1 : 0)), null);
      say('Radio', state.waveN === 1 ? 'L\'Orda ci ha trovati! Cacciatori in arrivo: muoviti verso l\'uscita.' : 'Altri cacciatori dell\'Orda (ondata ' + state.waveN + ').', '#ff9a7a');
    }
  }
  // leaving: at the exit, or anywhere once the mission is done
  const ex = world.sites.fortress;
  state.atExitRaw = !state.final && Math.hypot(ex.x - tk.x, ex.z - tk.z) < tune.exit_radius;
  state.atExit = state.atExitRaw && exitOpen(M); // a spot still to hold keeps the exit shut
  state.leaveOK = !state.final && (state.atExit || (M.done && !missionOf(M).exitOnly));
  if (state.leaveOK && pressed('Enter') && !state.goScene) leaveSector();
}
/** Can the tank leave by the exit? (a mission can keep it shut: a spot still to hold) */
function exitOpen(M) { const D = M && MISSIONS[M.kind]; return !(D && D.exitShut && D.exitShut(M)); }
/** At the exit: the field workshop opens first (upgrades, rounds, repairs, men); closing it leaves the map. */
function leaveSector() {
  const n = state.node;
  n.ws = n.ws || { name: 'Officina da campo', field: true };
  Object.assign(n.ws, { x: state.tank.x - 4, z: state.tank.z - 4 }); // recruits and reinforcements gather by the tank
  state.shopSite = n.ws; state.leaving = true; state.shopTab = 'tank'; state.shopMsg = ''; state.confirm = null; state.tank.speed = 0;
  state.goScene = 'shop'; sfx('radio');
}
/** The tank leaves the map: the soldiers in radio reach come, the others stay behind. */
function departSector() {
  state.leaving = false;
  const M = state.mission; if (M && missionOf(M).leave) missionOf(M).leave(M); // what the mission leaves behind
  emit('sectorLeave', M); // missions.js: the trail follows
  const c = carryOut();
  if (!c.lost && c.squads.length >= 3) grantAch('allhome');
  state.carry = c; state.carryT = c.time; state.camp.lost = c.lost;
  saveRun('map'); // iteration 155: the checkpoint on the campaign map
  state.goScene = 'campaign'; sfx('radio');
}
/** The hunters: a group sent at the tank (or at the army's camp) from far away. */
function spawnWave(n, tier, from) {
  const tk = state.tank, N = world.N;
  let p = from;
  for (let tries = 0; !p && tries < 60; tries++) {
    const a = rng() * 6.28, r = 58 + rng() * 14, x = tk.x + Math.sin(a) * r, z = tk.z + Math.cos(a) * r;
    if (x < 6 || z < 6 || x > N - 6 || z > N - 6) continue;
    if (!walkable(Math.floor(x), Math.floor(z)) || shallow(x, z) || !canReach(x, z, false)) continue;
    p = { x, z };
  }
  if (!p) p = { x: N - 10, z: N - 10 };
  const g = newGroup('hunt', p.x, p.z, null); g.alert = true; g.seenT = state.t; g.known = { x: tk.x, z: tk.z };
  waveKinds(n, tier, state.waveN || 0, g).forEach((k, i) => { // enemies.js: dogs, bikes, rabble, trucks, tanks by turns
    const q = spotNear(p.x, p.z, i), e = addRaider(g, k, q.x, q.z, tier); e.think = 0.2 + rng() * 0.5;
  });
  if (tier >= 2 && n >= 6) { const q = spotNear(p.x + 4, p.z, 7); addRaider(g, 'technical', q.x, q.z, tier); }
  return g;
}
/** The last stand: the waves come from the Horde's gate at the army's camp; the last brings the Chief. */
function finalUpdate(dt) {
  const s = world.sites, gate = s.fortress, base = s.start;
  const hunters = state.groups.filter(g => g.kind === 'hunt'), left = hunters.reduce((a, g) => a + g.members.filter(m => m.alive).length, 0);
  if (state.waveN > 0 && state.waveN < tune.final_waves && left === 0 && state.hordeT > 12) { state.hordeT = 12; say('Comando', 'Ondata respinta! La prossima tra pochi secondi.', '#9fe3a0'); } // a beaten wave: a short breather
  if (state.waveN < tune.final_waves && state.hordeT <= 0) {
    state.waveN++; state.hordeT = tune.final_gap;
    const last = state.waveN === tune.final_waves, n = Math.round(tune.wave_size + 2 + state.waveN * 2);
    const g = spawnWave(n, Math.min(3, 1 + state.waveN), { x: gate.x + 0.5, z: gate.z + 0.5 });
    g.base = { x: base.x + 0.5, z: base.z + 0.5 };
    if (state.waveN >= 3) { const q = spotNear(gate.x + 6, gate.z, 3); addRaider(g, 'technical', q.x, q.z, 3); }
    if (last) { const q = spotNear(gate.x, gate.z + 5, 9); state.boss = addRaider(g, 'boss', q.x, q.z, 3); say('Radio', 'Il Carro del Capo guida l\'ultimo assalto!', '#ff7a6a'); }
    say('Comando', 'Ondata ' + state.waveN + ' di ' + tune.final_waves + ' in arrivo dal cancello dell\'Orda!', '#ff9a7a');
  }
  if (state.waveN >= tune.final_waves && left === 0 && !state.result) {
    state.result = 'win'; state.endT = state.t + 3;
    say('Comando', 'L\'Orda si ritira! Abbiamo tenuto la linea, comandante.', '#9fe3a0');
  }
}

// ---- Help for the events -----------------------------------------------------------------------------
/**
 * New men join near (x,z). Iteration 76: a few men (own false) fill a squad of ours with room first, the one with
 * the most Recruits; otherwise, or for a squad that comes whole (own), they are a squad of their own; with no room
 * left they bring scrap instead. rank: the newcomers' level (an expert), the others' stays. Returns their squad.
 */
function joinSquad(kinds, name, x, z, own, rank) {
  const lift = m => { if (rank) { m.rank = rank; m.xp = tune['rank_xp_' + rank]; m.maxhp = unitHp(m); m.hp = m.maxhp; } };
  if (!own) {
    const foot = sq => alive(sq).filter(m => !m.veh), recr = sq => foot(sq).filter(m => m.kind === 'recruit').length;
    const room = state.squads.filter(sq => foot(sq).length && foot(sq).length + kinds.length <= tune.squad_max_size).sort((a, b) => recr(b) - recr(a))[0];
    if (room) {
      kinds.forEach((k, i) => {
        const p = spotNear(x, z, i), m = spawn(k, p.x, p.z);
        m.squad = room; m.heading = m.turretYaw = state.tank ? state.tank.heading : 0; room.slots.push(k); room.members.push(m); lift(m);
      });
      if (!room.named) room.name = squadName(room.slots);
      say('Radio', name + ': ' + (kinds.length > 1 ? kinds.length + ' uomini entrano' : 'entra') + ' nella squadra ' + room.name + '.', '#9fe3a0');
      return room;
    }
  }
  if (state.squads.length >= maxSquads()) { const v = 10 * kinds.length; state.scrap += v; say('Radio', 'Non abbiamo posto per altre squadre: ci lasciano ' + v + ' rottami.', '#ffd36a'); return null; }
  const sq = addSquad(kinds, x, z); if (!sq) return null;
  sq.order = { t: 'follow' }; sq.name = name; sq.named = true;
  for (const m of sq.members) lift(m);
  return sq;
}
/** A random module for free (modules.js); returns its name (or null if there is none left to give). */
function freeUpgrade() { return giveModule(); }
function hurtTank(k) { const tk = state.tank; tk.hp = Math.max(1, tk.hp - tk.maxhp * k); state.hurtT = state.t; }
function ambush(n) { const tk = state.tank; return spawnWave(n, Math.min(3, 1 + (state.node.col >> 1)), spotNear(tk.x + 14, tk.z + 10, 0)); }
function nearestCamp() { const tk = state.tank; return world.sites.camps.filter(c => !c.cleared).sort((a, b) => Math.hypot(a.x - tk.x, a.z - tk.z) - Math.hypot(b.x - tk.x, b.z - tk.z))[0]; }
function promote(sq, r) { if (sq) for (const m of alive(sq)) { m.rank = r; m.xp = tune['rank_xp_' + r]; m.maxhp = unitHp(m); m.hp = m.maxhp; } }

/**
 * Iteration 146 (the director: "serve sempre un'opzione 'declini e te ne vai'"): every encounter can be left. An event
 * with no choice marked leave (a plain no that costs nothing) gets "Declini e te ne vai" last, always open.
 */
function withLeave(ev) {
  if (!ev || ev.choices.some(c => c.leave)) return ev;
  return Object.assign({}, ev, { choices: ev.choices.concat([{ label: 'Declini e te ne vai', leave: true, act: () => 'Un cenno di saluto, e riparti.' }]) });
}
/** The event window's input: a number or a click picks; after the outcome Enter or a click goes on. */
function eventInput() {
  const E = state.event; if (!E) { state.goScene = 'play'; return; }
  if (E.res) { if (pressed('Enter') || pressed('Space') || pressed('Escape')) { state.event = null; state.goScene = 'play'; } clickButtons(); return; }
  E.ev.choices.forEach((c, i) => { if (pressed('Digit' + (i + 1)) && (!c.need || c.need())) chooseEvent(c); });
  clickButtons();
}
function chooseEvent(c) { const E = state.event; if (!E || E.res) return; E.res = c.act(); sfx('radio'); }

// ---- Drawing ---------------------------------------------------------------------------------------
function drawEvent() {
  const E = state.event; if (!E) return;
  UI.buttons = [];
  ctx.fillStyle = 'rgba(14,10,8,0.55)'; ctx.fillRect(0, 0, W, H);
  const w = 640, x0 = W / 2 - w / 2, lines = wrap(E.ev.text, w - 48, 16), rl = E.res ? wrap(E.res, w - 48, 16) : [];
  const h = 110 + lines.length * 22 + (E.res ? rl.length * 22 + 70 : E.ev.choices.length * 46), y0 = H / 2 - h / 2;
  panel(x0, y0, w, h);
  text(E.ev.title, x0 + 24, y0 + 30, 24, '#ffd9a0', 'left');
  lines.forEach((l, i) => text(l, x0 + 24, y0 + 66 + i * 22, 16, HC.text, 'left'));
  let y = y0 + 80 + lines.length * 22;
  if (!E.res) {
    E.ev.choices.forEach((c, i) => {
      const ok = !c.need || c.need();
      button(x0 + 24, y, w - 48, 38, '', () => { if (ok) chooseEvent(c); }, { off: !ok });
      text((i + 1) + '.  ' + c.label, x0 + 40, y + 19, 15, ok ? HC.text : '#8a7a68', 'left');
      y += 46;
    });
  } else {
    rl.forEach((l, i) => text(l, x0 + 24, y + 6 + i * 22, 16, HC.gold, 'left'));
    button(W / 2 - 100, y0 + h - 52, 200, 38, 'Continua (Invio)', () => { state.event = null; state.goScene = 'play'; });
  }
}
/** The map's own HUD: the Horde's clock, the exit prompt, labels over the exit, the mission and the people. */
function drawMapHUD() {
  if (!state.mission) return;
  const s = world.sites;
  let line, col = '#ffd9a0';
  if (state.final) line = state.waveN ? 'ULTIMA DIFESA · ondata ' + state.waveN + '/' + tune.final_waves + (state.waveN < tune.final_waves ? ' · prossima tra ' + fmtT(state.hordeT) : '') : 'ULTIMA DIFESA · l\'Orda arriva tra ' + fmtT(state.hordeT);
  else if (state.hordeT > 0) line = 'Tappa ' + state.camp.sector + ' · l\'Orda ci troverà tra ' + fmtT(state.hordeT);
  else { line = 'Tappa ' + state.camp.sector + ' · CACCIATORI DELL\'ORDA · ondata ' + state.waveN; col = '#ff9a7a'; }
  ctx.font = `bold 12px ${FONT}`; const lw = ctx.measureText(line).width + 20;
  rrect(W / 2 - lw / 2, 40, lw, 20, 5, 'rgba(20,14,10,0.78)', null); text(line, W / 2, 50, 12, col);
  const qs = state.quests.filter(q => !q.done);
  qs.forEach((q, i) => text('Incarico: ' + q.text + (q.kind === 'kills' ? ' (' + Math.min(q.n, state.kills - q.k0) + '/' + q.n + ')' : ''), W - 110, 240 + i * 16, 11, '#ffd36a'));
  const tag = (x, z, lab, c, lift) => { const p = toScreen(x, hAt(x, z) + (lift || 4), z); if (!p.on) return; ctx.font = `bold 12px ${FONT}`; const w = ctx.measureText(lab).width + 14; rrect(p.x - w / 2, p.y - 10, w, 20, 5, 'rgba(14,10,8,0.82)', c); text(lab, p.x, p.y, 12, c); };
  if (!state.final) tag(s.fortress.x, s.fortress.z, 'USCITA', '#ffd36a', 6);
  const M = state.mission;
  if (M.target && !M.done) tag(M.target.x, M.target.z, missionOf(M).tag || 'OBIETTIVO', '#ff8a6a', 7);
  if (missionOf(M).tags) missionOf(M).tags(M, tag); // the boss, the refugees, the ring to hold
  emit('mapTags', tag); // missions.js: the trail
  for (const p of state.npcs) if (p.seen && !p.done) tag(p.x, p.z, p.fac ? FACTIONS[p.fac].short : '?', p.fac ? FACTIONS[p.fac].col : '#b9f59a', 3.4);
  if (state.leaveOK) {
    const c = exitCount(), msg = (state.atExit ? 'USCITA' : 'MISSIONE COMPIUTA') + ' · Invio: lascia il settore · con te ' + c.go + (c.stay ? ', ' + c.stay + ' restano indietro (fuori radio)' : '');
    ctx.font = `bold 14px ${FONT}`; const w = ctx.measureText(msg).width + 30;
    rrect(W / 2 - w / 2, H - 150, w, 32, 6, 'rgba(40,70,30,0.92)', '#b6d77a'); text(msg, W / 2, H - 134, 14, '#eaf7d0');
  }
}
/** One line for under the minimap: what this sector asks. */
function missionLine() {
  const M = state.mission, tk = state.tank, s = world.sites; if (!M) return '';
  if (state.final) return 'Difendi il campo dell\'esercito';
  const ex = missionOf(M).line && missionOf(M).line(M); if (ex) return ex; // the mission's own line
  if (!M.done && M.target) return MISSIONS[M.kind].name + ' · ' + Math.round(Math.hypot(M.target.x - tk.x, M.target.z - tk.z)) + ' m';
  return 'Uscita · ' + Math.round(Math.hypot(s.fortress.x - tk.x, s.fortress.z - tk.z)) + ' m';
}
/** Marks on the minimap, drawn in world units inside its transform. */
function minimapMarks(k) {
  const M = state.mission; if (!M) return;
  const ring = (x, z, r, c) => { ctx.strokeStyle = c; ctx.lineWidth = 2 / k; ctx.beginPath(); ctx.arc(x, z, r, 0, 6.3); ctx.stroke(); };
  if (M.target && !M.done) ring(M.target.x, M.target.z, 7, '#ff8a6a');
  if (missionOf(M).minimap) missionOf(M).minimap(M, ring);
  emit('minimapMarks', ring); // missions.js: the trail
  for (const p of state.npcs) if (p.seen && !p.done) { ctx.fillStyle = '#b9f59a'; ctx.beginPath(); ctx.arc(p.x, p.z, 2.6, 0, 6.3); ctx.fill(); }
  for (const q of state.quests) if (!q.done && q.site) ring(q.site.x, q.site.z, 9, '#ffd36a');
  if (state.campsKnown) for (const c of world.sites.camps) if (!c.cleared) ring(c.x, c.z, 11, '#ff5a40');
}

// ---- The campaign screen ----------------------------------------------------------------------------
/** The region's box on the campaign screen (iteration 158). */
function regionBox() { return { x: 30, y: 84, w: W - 60 - 232, h: H - 84 - 162 }; } // the politics panel on the right (iteration 160)
/** Iteration 160: the commander's name and deeds, the factions' ambition clocks, the wars. Beside the region. */
function drawPolitics(C) {
  const g = regionBox(), x = g.x + g.w + 12, y0 = g.y, w = W - 30 - x; panel(x, y0, w, g.h);
  let y = y0 + 16;
  text('IL COMANDANTE', x + 12, y, 13, '#ffd9a0', 'left'); y += 18;
  text(commanderTitle(), x + 12, y, 13, HC.text, 'left'); y += 16;
  const D = deeds(), ks = Object.keys(DEEDS).filter(k => D[k]);
  for (const l of wrap(ks.length ? ks.map(k => DEEDS[k].name + ' ' + D[k]).join(', ') : 'nessuna gesta, per ora', w - 24, 11)) { text(l, x + 12, y, 11, HC.dim, 'left'); y += 14; }
  y += 8; text('AMBIZIONI', x + 12, y, 13, '#ffd9a0', 'left'); y += 20;
  for (const f of FACTION_IDS) {
    const K = C.clocks && C.clocks[f], nm = K && clockName(f);
    const cx = x + 24, cy = y;
    if (K && nm) for (let i = 0; i < K.max; i++) { // the clock: one slice per step
      const a0 = -Math.PI / 2 + i / K.max * 6.283, a1 = a0 + 6.283 / K.max;
      ctx.fillStyle = i < K.seg ? FACTIONS[f].col : 'rgba(255,255,255,0.1)'; ctx.beginPath(); ctx.moveTo(cx, cy); ctx.arc(cx, cy, 11, a0 + 0.06, a1 - 0.06); ctx.closePath(); ctx.fill();
    } else { ctx.strokeStyle = 'rgba(255,255,255,0.2)'; ctx.lineWidth = 1; ctx.beginPath(); ctx.arc(cx, cy, 11, 0, 6.3); ctx.stroke(); }
    text(FACTIONS[f].short, x + 42, cy - 6, 12, facAlive(f) ? FACTIONS[f].col : '#6a5a4a', 'left');
    text(!facAlive(f) ? 'sparita' : nm ? nm + ' · ' + K.seg + '/' + K.max : 'ambizione compiuta', x + 42, cy + 8, 11, HC.dim, 'left');
    y += 32;
  }
  y += 4; text('GUERRE', x + 12, y, 13, '#ffd9a0', 'left'); y += 18;
  const Wr = C.wars || [];
  if (!Wr.length) text('nessuna', x + 12, y, 11, HC.dim, 'left');
  for (const wr of Wr) { text(FACTIONS[wr.a].short + ' contro ' + FACTIONS[wr.b].short, x + 12, y, 12, '#ff9a7a', 'left'); y += 15; }
}
function campPos(n) { const g = regionBox(); return { x: g.x + n.u * g.w, y: g.y + n.v * g.h }; }
let REGION_BG = null; // the biome patches, painted once per campaign and screen size
function regionBg(C) {
  const g = regionBox(), key = JSON.stringify(C.seeds) + W + 'x' + H;
  if (REGION_BG && REGION_BG.key === key) return REGION_BG.cv;
  const cv = document.createElement('canvas'); cv.width = g.w; cv.height = g.h;
  const c2 = cv.getContext('2d'), s = 6;
  for (let y = 0; y < g.h; y += s) for (let x = 0; x < g.w; x += s) {
    const b = regionBiome(C.seeds, x / g.w, y / g.h);
    c2.fillStyle = BIOME_MAPCOL[b] || '#4a3c30'; c2.fillRect(x, y, s, s);
  }
  REGION_BG = { key, cv }; return cv;
}
/** The front as a line down the region at its place F (it bends with frontJag). */
function frontPath(F) { const g = regionBox(), P = []; for (let v = 0; v <= 1.0001; v += 0.02) P.push([g.x + Math.max(0, Math.min(1, F - frontJag(v))) * g.w, g.y + v * g.h]); return P; }
function campaignInput() {
  const R = reachable();
  R.forEach((n, i) => { if (pressed('Digit' + (i + 1))) travelTo(n); });
  if (!state.goScene) clickButtons();
}
function drawCampaign() {
  UI.buttons = [];
  ctx.fillStyle = 'rgba(16,11,8,0.95)'; ctx.fillRect(0, 0, W, H);
  const view = !!state.mapView; // iteration 161: opened from a sector with G, to look at, not to travel
  const C = state.camp, R = view ? [] : reachable(), N = C.nodes, g = regionBox(), Fn = C.front + C.frontStep;
  text('LA RITIRATA', W / 2, 28, 30, '#ffcf8a');
  text('Raggiungi quello che resta dell\'esercito, a destra. Il fronte dell\'Orda avanza di un passo a ogni mossa: i settori che raggiunge sono perduti.', W / 2, 56, 14, HC.dim);
  if (view) text('Sei nel settore azzurro. G o Esc: torna al gioco (il gioco è in pausa).', W / 2, 74, 13, HC.gold);
  else if (state.campMsg) text(state.campMsg, W / 2, 74, 13, HC.gold);
  if (state.saveOn && !view) button(W - 250, 12, 230, 32, 'Salva ed esci al menu  (Esc)', goTitle, { size: 13 }); // iteration 155: the run is saved here
  // the land
  ctx.globalAlpha = 0.55; ctx.drawImage(regionBg(C), g.x, g.y); ctx.globalAlpha = 1;
  ctx.strokeStyle = 'rgba(201,183,154,0.35)'; ctx.lineWidth = 1; ctx.strokeRect(g.x, g.y, g.w, g.h);
  // the great road under the others
  ctx.strokeStyle = 'rgba(150,110,70,0.75)'; ctx.lineWidth = 7; ctx.lineCap = 'round';
  for (const n of N) if (n.road) for (const id of n.next) { const m = N[id]; if (m.road && m.id > n.id) { const a = campPos(n), b = campPos(m); ctx.beginPath(); ctx.moveTo(a.x, a.y); ctx.lineTo(b.x, b.y); ctx.stroke(); } }
  ctx.lineCap = 'butt';
  for (const n of N) for (const id of n.next) {
    if (id < n.id) continue;
    const m = N[id], a = campPos(n), b = campPos(m), here = (n.id === C.cur && R.includes(m)) || (m.id === C.cur && R.includes(n));
    const been = C.visited.includes(n.id) && C.visited.includes(m.id), dead = overrun(n) || overrun(m);
    ctx.strokeStyle = here ? 'rgba(255,211,106,0.9)' : been ? 'rgba(255,211,106,0.45)' : dead ? 'rgba(120,60,50,0.35)' : 'rgba(225,205,170,0.35)';
    ctx.lineWidth = here ? 3 : 1.5; ctx.setLineDash(here || been ? [] : [5, 5]);
    ctx.beginPath(); ctx.moveTo(a.x, a.y); ctx.lineTo(b.x, b.y); ctx.stroke(); ctx.setLineDash([]);
  }
  // the front: the lost land, and where it reaches with the next move
  ctx.save(); ctx.beginPath(); ctx.rect(g.x, g.y, g.w, g.h); ctx.clip();
  const P = frontPath(C.front);
  ctx.fillStyle = 'rgba(110,18,10,0.5)'; ctx.beginPath(); ctx.moveTo(g.x, g.y); for (const [x, y] of P) ctx.lineTo(x, y); ctx.lineTo(g.x, g.y + g.h); ctx.closePath(); ctx.fill();
  ctx.strokeStyle = '#ff5a3a'; ctx.lineWidth = 3; ctx.beginPath(); P.forEach(([x, y], i) => i ? ctx.lineTo(x, y) : ctx.moveTo(x, y)); ctx.stroke();
  ctx.strokeStyle = 'rgba(255,120,90,0.7)'; ctx.lineWidth = 1.5; ctx.setLineDash([6, 6]); ctx.beginPath(); frontPath(Fn).forEach(([x, y], i) => i ? ctx.lineTo(x, y) : ctx.moveTo(x, y)); ctx.stroke(); ctx.setLineDash([]);
  ctx.restore();
  let hover = null;
  for (const n of N) {
    const p = campPos(n), on = R.includes(n), visited = C.visited.includes(n.id), here = n.id === C.cur, lost = overrun(n) && !here;
    const hv = Math.hypot(MS.x - p.x, MS.y - p.y) < 20; if (hv) hover = n;
    if (n.chain && C.chains && !C.chains[n.chain.id].done && C.chains[n.chain.id].step === n.chain.step && !lost) text('★', p.x + 16, p.y - 16, 15, '#ffd36a'); // a trail goes on here
    const r = n.final ? 20 : 12, pulse = on ? 1 + Math.sin(performance.now() / 220) * 0.12 : 1;
    ctx.fillStyle = here ? '#4fe3e0' : lost ? '#2a2220' : on ? '#ffd36a' : visited ? '#6a5a4a' : n.final ? '#8a2f28' : '#3a2c22';
    ctx.strokeStyle = n.final ? '#ff7a6a' : lost ? '#7a3a30' : on ? '#fff2d8' : '#a8743f'; ctx.lineWidth = on || hv ? 3 : 1.5;
    ctx.beginPath(); ctx.arc(p.x, p.y, r * pulse, 0, 6.3); ctx.fill(); ctx.stroke();
    if (n.faction && !lost && !n.final) { ctx.strokeStyle = FACTIONS[n.faction].col; ctx.lineWidth = 2.5; ctx.beginPath(); ctx.arc(p.x, p.y, r * pulse + 4.5, 0, 6.3); ctx.stroke(); } // iteration 159: who holds it
    const SS = n.st && SETTLE_STATES[n.st]; if (SS && SS.mark && !lost) text(SS.mark, p.x + 16, p.y + 14, 13, SS.col); // and how its settlement is
    if (lost) { ctx.strokeStyle = '#ff5a3a'; ctx.lineWidth = 2; ctx.beginPath(); ctx.moveTo(p.x - 6, p.y - 6); ctx.lineTo(p.x + 6, p.y + 6); ctx.moveTo(p.x + 6, p.y - 6); ctx.lineTo(p.x - 6, p.y + 6); ctx.stroke(); }
    const mark = n.city ? ['▦', '#d8c8b0'] : n.wells ? ['≈', '#8fd0ff'] : n.pass ? ['⋀', '#c8b89a'] : null; // the places
    if (mark && !n.final) text(mark[0], p.x - 17, p.y + 15, 13, lost ? '#6a5040' : mark[1]);
    if (on) { text(String(R.indexOf(n) + 1), p.x, p.y + 1, 13, '#1a120c'); UI.buttons.push({ x: p.x - 20, y: p.y - 20, w: 40, h: 40, onClick: () => travelTo(n) }); }
    if (n.final) text('ESERCITO', p.x, p.y + 32, 12, '#ff9a7a');
    if (here) text('SEI QUI', p.x, p.y - 24, 11, HC.cyan);
  }
  if (C.clocks) drawPolitics(C); // iteration 160
  text('▦ città  ≈ pozzi  ⋀ passo  ━ strada grande  ╌ fronte alla prossima mossa  ◯ colore di chi lo tiene  + fiorente  ! in crisi  ⚑ occupato  ✕ distrutto  ·  settori giocati ' + (C.played || 0) + ', mosse ' + C.moves, g.x, g.y + g.h + 10, 11, HC.dim, 'left');
  const sel = hover && (R.includes(hover) || (view && hover.id !== C.cur)) ? hover : R.length === 1 ? R[0] : null;
  const bx = W - 460, by = H - 140;
  panel(bx, by, 440, 124);
  if (sel) {
    const nm = regionName(sel), seen = C.visited.includes(sel.id);
    text('SITREP · ' + nm.charAt(0).toUpperCase() + nm.slice(1) + ' · profondità ' + (sel.col + 1) + '/8' + (sel.final ? ' · ULTIMA DIFESA' : ''), bx + 16, by + 16, 14, '#ffd9a0', 'left');
    if (sel.biome) text(BIOMES[sel.biome].name + ' · ' + LAYOUTS[sel.layout].name + (sel.geo ? ' · ' + geoName([sel.geo, sel.geo2].filter(Boolean)) + (sel.shape && sel.shape !== 'open' ? ', ' + SHAPES[sel.shape].name : '') : '') + (sel.road ? ' · strada grande' : ''), bx + 16, by + 35, 12, '#9fd8ff', 'left'); // the land: biome, zone, geography, shape
    if (sel.final) wrap('Il campo dell\'esercito. L\'Orda attaccherà con tutto quello che ha: ondate su ondate, poi il Carro del Capo.', 410, 14).forEach((l, i) => text(l, bx + 16, by + 56 + i * 18, 13, HC.text, 'left'));
    else if (seen) wrap('Ci sei già passato: lo attraversi senza fermarti, ma la mossa conta e il fronte avanza.', 410, 13).forEach((l, i) => text(l, bx + 16, by + 58 + i * 18, 13, HC.text, 'left'));
    else {
      text('Presenza nemica: ' + LEVEL[sel.enemy], bx + 16, by + 54, 13, ['', HC.ok, HC.warn, HC.bad][sel.enemy], 'left');
      text('Rottami: ' + PLENTY[sel.scrap], bx + 240, by + 54, 13, HC.gold, 'left');
      const signs = [];
      if (sel.faction) signs.push(FACTIONS[sel.faction].sign + ' (' + repLabel(sel.faction) + (sel.st && sel.st !== 'tranquillo' ? ', ' + SETTLE_STATES[sel.st].name : '') + ', forza ' + facStr(sel.faction) + ')');
      else if (sel.st === 'distrutto') signs.push('rovine di un insediamento');
      if (MISSIONS[sel.mission] && MISSIONS[sel.mission].sign) signs.push(MISSIONS[sel.mission].sign);
      if (sel.chain && !C.chains[sel.chain.id].done) signs.push('pista: ' + CHAINS[sel.chain.id].name);
      wrap((MISSIONS[sel.mission] ? 'Missione: ' + MISSIONS[sel.mission].name.toLowerCase() + '. ' : '') + 'Segnali: ' + (signs.length ? signs.join(', ') : 'nessuno'), 412, 12).slice(0, 2).forEach((l, i) => text(l, bx + 16, by + 73 + i * 16, 12, HC.text, 'left'));
    }
    if (view) text(sel.lost || overrun(sel) ? 'Perduto: l\'Orda è passata di qui.' : C.visited.includes(sel.id) ? 'Già visitato.' : 'Da qui si vede solo il SITREP: si sceglie la strada all\'uscita dal settore.', bx + 16, by + 112, 12, HC.dim, 'left');
    else if (!sel.final && overrun(sel, Fn)) text('Il fronte ci arriva con te: l\'Orda sarà già lì. Tasto ' + (R.indexOf(sel) + 1) + ' per partire', bx + 16, by + 112, 12, HC.bad, 'left');
    else text('Click o tasto ' + (R.indexOf(sel) + 1) + (seen ? ' per attraversarlo' : ' per partire'), bx + 16, by + 112, 12, HC.dim, 'left');
  } else { // iteration 159: no sector picked, the news of this turn
    const NW = newsNow();
    text(NW.length ? 'NOTIZIE · mossa ' + C.moves : 'Passa il mouse su un settore giallo per il SITREP.', bx + 16, by + 16, NW.length ? 14 : 13, NW.length ? '#ffd9a0' : HC.dim, 'left');
    let y = by + 36;
    for (const e of NW) for (const l of wrap(e.t, 410, 12)) { if (y > by + 116) break; text(l, bx + 16, y, 12, e.col, 'left'); y += 15; }
  }
  const rx = 575, ry = H - 140; panel(rx, ry, 230, 124); // the factions' standing and strength (iteration 159)
  text('Reputazione · forza', rx + 12, ry + 16, 13, '#ffd9a0', 'left');
  FACTION_IDS.forEach((f, i) => {
    const y = ry + 36 + i * 18, r = rep(f), gone = !facAlive(f);
    text(FACTIONS[f].short, rx + 12, y, 12, gone ? '#6a5a4a' : FACTIONS[f].col, 'left');
    if (gone) { text('sparita', rx + 218, y, 11, '#8a7a6a', 'right'); return; }
    ctx.fillStyle = 'rgba(255,255,255,0.12)'; ctx.fillRect(rx + 76, y - 4, 60, 8); ctx.fillStyle = repCol(f); ctx.fillRect(rx + 106, y - 4, r * 0.3, 8);
    for (let k = 0; k < 5; k++) { ctx.fillStyle = k < facStr(f) ? FACTIONS[f].col : 'rgba(255,255,255,0.15)'; ctx.fillRect(rx + 140 + k * 7, y - 3, 5, 6); }
    text(repLabel(f), rx + 220, y, 11, repCol(f), 'right');
  });
  const cx = 20, cy = H - 140; panel(cx, cy, 540, 124);
  const ca = state.carry, hpk = ca ? ca.hp : 1;
  text('Carro · integrità', cx + 16, cy + 20, 14, HC.text, 'left'); bar(cx + 150, cy + 13, 200, 13, hpk, hpk > 0.35 ? '#8fd86a' : '#e0503a');
  text((ca ? ca.scrap : state.scrap) + ' rottami', cx + 520, cy + 20, 14, HC.gold, 'right');
  const sqs = ca ? ca.squads : [];
  wrap(sqs.length ? 'Squadre: ' + sqs.map(q => q.name + ' (' + q.mem.length + ')').join(', ') : 'Nessuna squadra con te.', 505, 13).slice(0, 2).forEach((l, i) => text(l, cx + 16, cy + 46 + i * 18, 13, HC.text, 'left'));
  if (C.lost) text(C.lost + ' uomini sono rimasti indietro nell\'ultimo settore.', cx + 16, cy + 84, 13, HC.warn, 'left');
  text("I feriti guariscono in marcia. Il carro si ripara solo all'officina, all'uscita da un settore, o dai mercanti.", cx + 16, cy + 106, 12, HC.dim, 'left');
}
