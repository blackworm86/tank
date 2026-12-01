// PROTOTYPE - NOT FOR PRODUCTION
// Question: guidare il carro, anticipare la torretta lenta e dirigere squadre fragili entro il raggio radio su un terreno che si sbriciola è divertente per un run da 15-20 minuti?
// Date: 2026-12-01
// Iteration 159 (the director: "Approvo, procedi", on step 4 of "Quest, incontri e fazioni: proposte"): the factions on
// the region. Each faction takes root where the land is like it and holds a zone of sectors; each of its settlements
// has a state (fiorente, tranquillo, in crisi, occupato, distrutto); each faction has a strength 1-5 that sets how many
// men it sends and whether it grows. On every move the world takes a turn: the Horde's front razes what it reaches,
// crises turn into occupations or ruins, strong factions spread and weak ones pull back. The news say what changed.
'use strict';

/** The states of a settlement: their name, colour and mark on the campaign map. */
const SETTLE_STATES = {
  fiorente: { name: 'fiorente', col: '#9fe3a0', mark: '+' },
  tranquillo: { name: 'tranquillo', col: '#e8d8c0', mark: '' },
  crisi: { name: 'in crisi', col: '#ffb060', mark: '!' },
  occupato: { name: 'occupato', col: '#ff9a7a', mark: '⚑' },
  distrutto: { name: 'distrutto', col: '#9a8a7a', mark: '✕' },
};
/** The factions as a group of people in the news: i Ratti, i Cultisti (not "i Culto"). */
const FAC_PLURAL = { culto: 'Cultisti' };
function facThe(f, cap) { return (cap ? 'I ' : 'i ') + (FAC_PLURAL[f] || FACTIONS[f].short); }
function facOf(f) { return 'dei ' + (FAC_PLURAL[f] || FACTIONS[f].short); }
/** Where each faction takes root (decision: the land first, then the faction that is like it). */
const FACTION_HOME = {
  coloni: n => !!n.wells, mercanti: n => !!n.road, culto: n => n.biome === 'desert' || n.biome === 'ash',
  ratti: n => !!n.city, disertori: n => !!n.pass,
};

/**
 * The zones, at a new campaign: each faction takes root in a sector like it, then grows along the roads to 3-4
 * sectors, the ones like it (or of the same land) first. What is left is no one's. Returns the factions' table.
 */
function regionFactions(nodes, start, fin) {
  const inner = nodes.filter(n => n !== start && n !== fin), ids = FACTION_IDS.slice();
  for (let i = ids.length - 1; i > 0; i--) { const j = Math.floor(rng() * (i + 1)); [ids[i], ids[j]] = [ids[j], ids[i]]; }
  const fac = {}, zone = {}, size = {};
  for (const f of ids) { fac[f] = { str: 2 + Math.floor(rng() * 3), alive: true, lost: 0 }; size[f] = Math.round(tune.zone_min) + Math.floor(rng() * 2); zone[f] = []; }
  const like = (f, n) => (FACTION_HOME[f](n) ? 2 : 0) + (zone[f][0] && n.biome === zone[f][0].biome ? 1 : 0);
  for (const f of ids) {
    const free = inner.filter(n => !n.faction), home = free.filter(FACTION_HOME[f]), pool = home.length ? home : free;
    if (!pool.length) continue;
    const n = pool[Math.floor(rng() * pool.length)]; n.faction = f; zone[f].push(n);
  }
  for (let grew = true; grew;) {
    grew = false;
    for (const f of ids) {
      if (!zone[f].length || zone[f].length >= size[f]) continue;
      const cand = [];
      for (const z of zone[f]) for (const id of z.next) { const m = nodes[id]; if (!m.faction && m !== start && m !== fin && !cand.includes(m)) cand.push(m); }
      if (!cand.length) continue;
      const m = cand.map(c => [like(f, c), rng(), c]).sort((a, b) => b[0] - a[0] || b[1] - a[1])[0][2];
      m.faction = f; zone[f].push(m); grew = true;
    }
  }
  for (const n of nodes) if (n.faction) { n.st = 'tranquillo'; n.orig = n.faction; }
  return fac;
}

// ---- Strength, states, news ----------------------------------------------------------------------------------
/** A faction's strength, 0-5 (3 when there is no table: a test map). */
function facStr(f) { const F = state.camp && state.camp.fac && state.camp.fac[f]; return F ? F.str : 3; }
function facAlive(f) { const F = state.camp && state.camp.fac && state.camp.fac[f]; return !F || F.alive; }
/** Changes a faction's strength; at 0 it is gone from the region. */
function addStr(f, d, why) {
  const C = state.camp, F = C && C.fac && C.fac[f]; if (!F || !F.alive || !d) return;
  const was = F.str; F.str = Math.max(0, Math.min(5, F.str + d));
  if (F.str === was) return;
  news(facThe(f, 1) + (d > 0 ? ' sono più forti' : ' sono più deboli') + (why ? ' (' + why + ')' : '') + ': forza ' + F.str + '.', d > 0 ? '#9fe3a0' : '#ffb060');
  if (F.str <= 0) facGone(f);
}
/** A faction that is no more: its sectors are no one's, its settlements ruins with survivors. */
function facGone(f) {
  const C = state.camp; C.fac[f].alive = false;
  for (const n of C.nodes) if (n.faction === f && !n.final) { n.faction = null; if (n.st) n.st = 'distrutto'; }
  news(facThe(f, 1) + ' non esistono più. Chi è sopravvissuto vaga per la regione.', '#ff9a7a');
}
/** A line of news for this turn (the campaign map shows the turn's, the next SITREP repeats them). */
function news(t, col) {
  const C = state.camp; if (!C) return;
  (C.news || (C.news = [])).push({ turn: C.moves || 0, t, col: col || '#e8d8c0' });
  if (C.news.length > 24) C.news.splice(0, C.news.length - 24);
}
function newsNow() { const C = state.camp; return C && C.news ? C.news.filter(e => e.turn === (C.moves || 0)) : []; }
/** A sector as the news name it. */
function placeName(n) { return (n.city ? 'la città' : n.wells ? 'i pozzi' : n.pass ? 'il passo' : n.road ? 'il borgo sulla strada grande' : 'il settore') + ' a profondità ' + (n.col + 1); }
/** Sets a settlement's state; why, if given, is the news line. */
function setSettle(n, st, why) {
  if (!n || n.st === st || (!n.faction && st !== 'distrutto')) return;
  n.st = st; n.crisisT = 0;
  if (why) news(why, SETTLE_STATES[st].col);
}
/** A scheda changed the settlement's state (stato_insediamento): robbed is a crisis, and the faction is weaker. */
function settleFromScheda(st) {
  const n = state.node; if (!n || !n.faction) return;
  const f = n.faction, F = FACTIONS[f];
  if (st === 'derubato') { setSettle(n, 'crisi', 'Hai razziato ' + placeName(n) + ' ' + facOf(f) + ': ora è in crisi.'); addStr(f, -1, 'razziati'); }
  else if (SETTLE_STATES[st]) setSettle(n, st, F.short + ': ' + placeName(n) + ' ora è ' + SETTLE_STATES[st].name + '.');
}
/** The sectors next to a faction's zone that are not its own (alive, not lost, not the army's camp). */
function borderOf(f) {
  const N = state.camp.nodes, out = [];
  for (const z of N) if (z.faction === f) for (const id of z.next) { const m = N[id]; if (m.faction !== f && !m.lost && !m.final && m.id !== 0 && !out.includes(m)) out.push(m); }
  return out;
}

// ---- The world's turn ----------------------------------------------------------------------------------------
/** One turn of the world, on each move on the region, after the front's step. */
function worldTurn() {
  const C = state.camp, N = C.nodes; if (!C.fac) return; // a save from before iteration 159
  // 1. the front razes what it reaches; a thriving settlement holds it for one turn
  for (const n of N) if (!n.final && !n.lost && n.u + frontJag(n.v) < C.front) {
    if (n.faction && n.st === 'fiorente' && n.hold == null) { n.hold = C.moves; news(FACTIONS[n.faction].short + ': ' + placeName(n) + ' resiste all\'Orda per un turno.', '#9fe3a0'); continue; }
    n.lost = true;
    if (n.faction && n.st !== 'distrutto') {
      const f = n.faction; n.st = 'distrutto'; news('L\'Orda ha travolto ' + placeName(n) + ' ' + facOf(f) + '.', '#ff9a7a');
      const F = C.fac[f]; if (F && ++F.lost % Math.round(tune.front_loss_str) === 0) addStr(f, -1, 'terre perdute');
    }
  }
  // 2. crises: after crisis_turns turns a strong neighbour takes the place, or the raiders burn it
  const busy = m => m.id === C.cur || m.id === C.dest; // where the tank is, and where it is going
  for (const n of N) if (n.st === 'crisi' && n.faction && !n.lost && !busy(n)) {
    n.crisisT = (n.crisisT || 0) + 1;
    if (n.crisisT < Math.round(tune.crisis_turns)) continue;
    const f = n.faction, nb = n.next.map(id => N[id].faction).filter(g => g && g !== f && facAlive(g) && facStr(g) >= 3).sort((a, b) => facStr(b) - facStr(a))[0];
    if (nb) { n.orig = f; n.faction = nb; n.st = 'occupato'; n.crisisT = 0; news(facThe(nb, 1) + ' hanno preso ' + placeName(n) + ': ' + facThe(f) + ' sono profughi.', '#ff9a7a'); }
    else { n.st = 'distrutto'; news('Nessuno ha aiutato ' + placeName(n) + ' ' + facOf(f) + ': i predoni l\'hanno bruciato.', '#ff9a7a'); }
    addStr(f, -1, 'un insediamento perso');
  }
  // 3. the strong spread (to no one's land, or a raid on a weaker neighbour); the weak pull back
  const ids = FACTION_IDS.filter(f => facAlive(f) && C.fac[f]);
  for (const f of ids) {
    const s = facStr(f);
    if (s >= 4 && rng() < tune.expand_chance) {
      const B = borderOf(f).filter(m => !busy(m) && (!m.faction || (facStr(m.faction) < s && m.st !== 'crisi')));
      const m = B[Math.floor(rng() * B.length)]; if (!m) continue;
      if (!m.faction) { m.faction = f; m.st = 'tranquillo'; m.orig = f; m.crisisT = 0; news(facThe(f, 1) + ' si allargano: ora tengono ' + placeName(m) + '.', FACTIONS[f].col); }
      else { const g = m.faction; m.st = 'crisi'; m.crisisT = 0; news(facThe(f, 1) + ' razziano ' + placeName(m) + ' ' + facOf(g) + ': chiedono aiuto.', '#ffb060'); }
    } else if (s <= 1 && rng() < tune.retreat_chance) {
      const Z = N.filter(n => n.faction === f && !busy(n) && n.next.some(id => N[id].faction !== f));
      const m = Z[Math.floor(rng() * Z.length)]; if (!m) continue;
      m.faction = null; m.st = null; news(facThe(f, 1) + ' sono troppo deboli: abbandonano ' + placeName(m) + '.', '#c8b89a');
    }
  }
}
