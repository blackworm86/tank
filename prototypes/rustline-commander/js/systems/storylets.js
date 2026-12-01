// PROTOTYPE - NOT FOR PRODUCTION
// Question: guidare il carro, anticipare la torretta lenta e dirigere squadre fragili entro il raggio radio su un terreno che si sbriciola è divertente per un run da 15-20 minuti?
// Date: 2026-12-01
// Iteration 157 (the director: "passo 2", the scheda engine of "Quest, incontri e fazioni: proposte",
// https://claude.ai/artifact/HU9uKrxoNhEfTjGZE2R4MA). Every encounter on the road and every settlement's window is a
// scheda: data in js/content/base/encounters.js, read here. A scheda says where it appears, what it needs, how often
// it repeats, its choices, their outcomes (with chances) and their effects. The campaign's memory is state.camp.q,
// numbers with a name ("qualità"), kept in the run's save. Loaded after factions.js; the content registers itself.
'use strict';

/** The schede, by id, in the order they register (the order the roadside pick walks them). */
const SCHEDE = adopt('scheda', {});
/** Registers a scheda (js/content/base/encounters.js). */
function registerScheda(id, D) { D.id = id; return register('scheda', id, D); }

// ---- The context a scheda is read in --------------------------------------------------------------------------
/** The campaign's qualities: numbers with a name, kept for the whole campaign and in the run's save. */
function quals() { return state.camp.q || (state.camp.q = {}); }
/** The context of scheda S met through npc p: its faction, the values its effects leave for the texts. */
function schedaCtx(S, p) { const ins = S.dove && S.dove.insediamento; return { s: S, p, f: (ins && ins !== '*' ? ins : null) || (p && p.fac) || S.fazione || null, vars: {} }; } // '*': the settlement's own faction (iteration 159)
/** A value: a number, 'tune.<key>', or 'costo' (the price of the choice being made). */
function sVal(v, C) {
  if (typeof v === 'string') { if (v.startsWith('tune.')) return tune[v.slice(5)]; if (v === 'costo') return C.costo || 0; }
  return v;
}
/** The faction a condition or effect names: 'fazione' or nothing is the scheda's own. */
function sFac(f, C) { return !f || f === 'fazione' ? C.f : f === 'orig' ? state.node && state.node.orig : f; } // 'orig': who held the sector before (iteration 159)
/** The key of a once-per-campaign mark (the same names iteration 156 used: once_coloni_medic). */
function campKey(C, k) { return 'once_' + (C.f || C.s.id) + '_' + k; }
function cmp(a, op, b) { return op === '>=' ? a >= b : op === '<=' ? a <= b : op === '>' ? a > b : op === '<' ? a < b : op === '!=' ? a !== b : a === b; }
function aliveOf(kind) { let k = 0; for (const sq of state.squads) for (const m of alive(sq)) if (m.kind === kind) k++; return k; }

// ---- Conditions (richiede, mostra, se) -------------------------------------------------------------------------
/** One condition, a list: ['rottami', 30], ['amici'], ['rep', 'culto', '>=', 0], ['qualita', 'x', '=', 1], ... */
function sCond(c, C) {
  const tk = state.tank;
  switch (c[0]) {
    case 'rottami': return state.scrap >= sVal(c[1], C);
    case 'scafo_danneggiato': return tk.hp < tk.maxhp;
    case 'munizioni_spazio': return ammoTotal() < ammoMax();
    case 'amici': return repLabel(sFac(c[1], C)) === 'amici';
    case 'ostili': return repLabel(sFac(c[1], C)) === 'ostili';
    case 'rep': return cmp(rep(sFac(c[1], C)), c[2], c[3]);
    case 'qualita': return cmp(quals()[c[1]] || 0, c[2], c[3]);
    case 'settore': { const s = state.node.col + 1; return s >= c[1] && s <= (c[2] || 8); }
    case 'sistema_libero': return !!randomSystem(!!c[1]);
    case 'campo_vicino': return !!nearestCamp();
    case 'arma_posseduta': return state.weaponsOwned.includes(c[1]);
    case 'gruppo': return aliveOf(c[1]) >= (c[2] || 1);
    case 'fatto': return c[1] === 'campagna' ? !!quals()[campKey(C, c[2])] : !!(C.p && C.p['o_' + c[2]]);
    case 'tiro': { const k = c[1] + 'Ok'; if (C.p[k] == null) C.p[k] = rng() < sVal(c[2], C); return C.p[k]; } // a settlement's roll, once (vetOk)
    case 'stato_insediamento': return !!C.p && C.p.stato === c[1];
    case 'gesta': return cmp(deeds()[c[1]] || 0, c[2] || '>=', c[3] == null ? 1 : c[3]); // iteration 160: what is said of the commander
    case 'stato_settore': return !!state.node && state.node.st === c[1]; // iteration 159: the sector's settlement, from the campaign
    case 'non': return !sCond(c[1], C);
  }
  console.warn('scheda ' + C.s.id + ': condizione sconosciuta ' + c[0]); return false;
}
function sAll(list, C) { return !list || list.every(c => sCond(c, C)); }

// ---- Effects --------------------------------------------------------------------------------------------------
/** One effect, a list: ['rottami', 60], ['rep', 'fazione', -45], ['arruola', ['medic'], 'Medico dei pozzi', { d: 3 }], ... */
function sEff(e, C) {
  const tk = state.tank, p = C.p;
  switch (e[0]) {
    case 'rottami': state.scrap += sVal(e[1], C); return;
    case 'rep': addRep(sFac(e[1], C), e[2]); return;
    case 'qualita': { const Q = quals(); Q[e[1]] = e[2] === '+' ? (Q[e[1]] || 0) + e[3] : e[3]; return; }
    case 'segna': if (e[1] === 'campagna') quals()[campKey(C, e[2])] = 1; else if (p) p['o_' + e[2]] = true; return;
    case 'arruola': {
      const o = e[3] || {}, d = o.d || 4, sq = joinSquad(e[1], e[2], tk.x - d, tk.z - d, o.own, o.rank);
      if (o.promuovi) promote(sq, o.promuovi); return;
    }
    case 'ripara': tk.hp = Math.min(tk.maxhp, tk.hp + tk.maxhp * e[1]); return;
    case 'danno_carro': hurtTank(e[1]); return;
    case 'colpi': C.vars.colpi = (C.vars.colpi || 0) + addAmmo(e[1], e[2]); return;
    case 'sistema': C.vars.sistema = giveSystem(randomSystem(!!e[1])); return;
    case 'modulo_gratis': { const m = freeUpgrade(); if (m) C.vars.modulo = m; else C.vars.fallito = true; return; }
    case 'arma': state.weaponsOwned.push(e[1]); return;
    case 'incarico': state.quests.push(sQuest(e[1], C)); return;
    case 'attacco': factionAttack(sFac(e[1], C), p.x, p.z, e[2]); return;
    case 'imboscata': ambush(e[1]); return;
    case 'sbarra': liftBarrier(); return;
    case 'rivela': revealAround(p.x, p.z, sVal(e[1], C)); return;
    case 'campi_noti': state.campsKnown = true; return;
    case 'flag': state[e[1]] = e[2]; return;
    case 'stato_insediamento': if (p) p.stato = e[1]; settleFromScheda(e[1]); return; // iteration 159: the campaign remembers it
    case 'gesta': addDeed(e[1], e[2] || 1); return; // iteration 160
    case 'orologio': clockStep(sFac(e[1], C), sVal(e[2], C)); return; // iteration 160: a faction's ambition, pushed or held back
    case 'forza': addStr(sFac(e[1], C), sVal(e[2], C)); return; // iteration 159: a faction's strength
  }
  console.warn('scheda ' + C.s.id + ': effetto sconosciuto ' + e[0]);
}
/** A side job from its template: 'qui' (the settlement), 'campo_vicino', '+raid_delay', 'uccisioni', 'fazione'. */
function sQuest(T, C) {
  const q = Object.assign({}, T), F = C.f && FACTIONS[C.f];
  if (q.site === 'qui') q.site = { x: C.p.x, z: C.p.z };
  else if (q.site === 'campo_vicino') { q.site = nearestCamp(); C.vars.campo = q.site.name; }
  if (q.at === '+raid_delay') q.at = state.t + tune.raid_delay;
  if (q.k0 === 'uccisioni') q.k0 = state.kills;
  if (q.fac === 'fazione') q.fac = C.f;
  if (q.giver === 'fazione') q.giver = F ? F.short : '';
  q.scrap = sVal(q.scrap, C);
  if (q.text) q.text = sFmt(q.text, C);
  return q;
}

// ---- Texts ----------------------------------------------------------------------------------------------------
/** Fills a text: {costo}, {colpi}, {sistema}, {modulo}, {campo}, {tune:key}, {nome:kind} (a soldier of yours). */
function sFmt(s, C) {
  return String(s).replace(/\{(\w+)(?::(\w+))?\}/g, (all, k, a) => {
    if (k === 'costo') return String(C.costo || 0);
    if (k === 'orig') return state.node && state.node.orig ? FACTIONS[state.node.orig].short : 'gente del posto'; // iteration 159
    if (k === 'tune') return String(tune[a]);
    if (k === 'nome') { for (const sq of state.squads) for (const m of alive(sq)) if (m.kind === a) return m.name || a; return a; }
    return C.vars[k] != null ? String(C.vars[k]) : all;
  });
}
/** A text that can change with the state: a string, or [{ se: [...], testo }, ...] (the first that holds). */
function sText(t, C) {
  if (!Array.isArray(t)) return t || '';
  for (const v of t) if (sAll(v.se, C)) return v.testo; return '';
}
/** The price of a choice: a number, 'tune.key', or { base | tune | arma, k, fazione } (fazione: the faction's discount). */
function sCost(c, C) {
  if (c == null) return 0;
  if (typeof c !== 'object') return sVal(c, C);
  let v = c.base != null ? c.base : c.tune ? tune[c.tune] : c.arma ? WEAPONS[c.arma].cost : 0;
  if (c.k) v = Math.round(v * c.k);
  return c.fazione ? fprice(C.f, v) : v;
}

// ---- Chance (decision 3: a word and who helps) -----------------------------------------------------------------
const CHANCE_WORDS = [[0.9, 'sicuro'], [0.6, 'probabile'], [0.35, 'rischioso'], [0, 'azzardo']];
function chanceWord(p) { p = Math.round(p * 100) / 100; for (const [t, w] of CHANCE_WORDS) if (p >= t) return w; return 'azzardo'; } // rounded: 0.6 + 0.3 is 0.8999...
/** The help a choice gets from whoever is with the tank: { bonus, chi } of the first aiuto that holds. */
function sHelp(ch, C) { for (const a of ch.aiuto || []) if (sAll([a.se], C)) return { bonus: a.p, chi: a.chi }; return null; }
/** Picks one outcome: those whose se holds; with chances, a roll (the help raises the first); else the first. */
function sPick(ch, C) {
  const E = (ch.esiti || []).filter(e => sAll(e.se, C));
  if (E.length <= 1 || !E.some(e => e.p != null)) return E[0] || null;
  const h = sHelp(ch, C), p0 = E[0].p, q0 = h ? Math.min(0.95, p0 + h.bonus) : p0, rest = p0 < 1 ? (1 - q0) / (1 - p0) : 0;
  let r = rng(), acc = 0;
  for (let i = 0; i < E.length; i++) { acc += i === 0 ? q0 : (E[i].p || 0) * rest; if (r < acc) return E[i]; }
  return E[E.length - 1];
}
/** The label's risk words, for a choice with chances: "· rischioso" or "· rischioso · con il geniere: probabile". */
function sRisk(ch, C) {
  const E = ch.esiti || []; if (ch.nascondi_rischio || E.filter(e => e.p != null).length < 2) return '';
  const p0 = E[0].p, h = sHelp(ch, C);
  return ' · ' + chanceWord(p0) + (h ? ' · con ' + h.chi + ': ' + chanceWord(Math.min(0.95, p0 + h.bonus)) : '');
}

// ---- A scheda's window ----------------------------------------------------------------------------------------
/** Is a choice spent? ripeti 'insediamento' (this settlement) or 'campagna' (the whole campaign), by its chiave. */
function sSpent(ch, C) { return ch.ripeti === 'insediamento' ? !!(C.p && C.p['o_' + ch.chiave]) : ch.ripeti === 'campagna' ? !!quals()[campKey(C, ch.chiave)] : false; }
/** The window of scheda S met through npc p: { title, text, choices } as the event screen draws it (campaign.js). */
function schedaWindow(S, p) {
  const C = schedaCtx(S, p), F = C.f && FACTIONS[C.f];
  let text = sText(S.testo, C);
  for (const a of S.aggiunte || []) if (sAll(a.se, C)) text += a.testo;
  text = sFmt(text, C); // iteration 159: {orig} and the other placeholders in the scheda's own text
  const choices = [];
  for (const ch of S.scelte) {
    if (!sAll(ch.mostra, C) || sSpent(ch, C)) continue;
    if ((deeds().tradimenti || 0) >= 2 && (ch.effetti || []).some(e => e[0] === 'incarico')) continue; // iteration 160: no one trusts a traitor with a job // shown or hidden (mostra first: a settlement's roll is made when the window is)
    const cost = sCost(ch.costo, C), Cc = Object.assign({}, C, { costo: cost, vars: {} });
    choices.push({
      label: sFmt(ch.testo, Cc) + sRisk(ch, Cc), leave: !!ch.uscita,
      need: () => sAll(ch.richiede, Cc) && state.scrap >= cost,
      act: () => sAct(ch, Cc),
    });
  }
  return { title: S.dove && S.dove.insediamento ? F.name + ' · ' + repLabel(C.f) + ' (' + rep(C.f) + ')' : S.titolo, text, choices };
}
/** A choice made: the price paid, the mark set, its effects, one outcome and its effects; returns the outcome's text. */
function sAct(ch, C) {
  C.vars = {};
  state.scrap -= C.costo;
  if (ch.ripeti === 'insediamento' && C.p) C.p['o_' + ch.chiave] = true;
  else if (ch.ripeti === 'campagna') quals()[campKey(C, ch.chiave)] = 1;
  for (const e of ch.effetti || []) sEff(e, C);
  const o = sPick(ch, C);
  if (!o) return sFmt(ch.esito || '', C);
  for (const e of o.effetti || []) sEff(e, C);
  if (C.vars.fallito && o.se_fallisce) { for (const e of o.se_fallisce.effetti || []) sEff(e, C); return sFmt(o.se_fallisce.testo, C); }
  return sFmt(o.testo, C);
}

// ---- Picking a scheda -----------------------------------------------------------------------------------------
/** The settlement's window: the scheda of its faction that holds, the highest priorita first (a stripped hamlet). */
function settlementScheda(p) {
  let best = null;
  for (const id in SCHEDE) {
    const S = SCHEDE[id]; if (!S.dove || (S.dove.insediamento !== p.fac && S.dove.insediamento !== '*')) continue; // '*': any faction's (iteration 159)
    if (!sAll(S.richiede, schedaCtx(S, p))) continue;
    if (!best || (S.priorita || 0) > (best.priorita || 0)) best = S;
  }
  return best;
}
/** The window of a faction's settlement (factions.js puts it on the settlement's people as mk). */
function factionEvent(p) {
  const S = settlementScheda(p);
  return S ? schedaWindow(S, p) : { title: FACTIONS[p.fac].name, text: '', choices: [] };
}
/**
 * A roadside scheda for a sector: as the old pickEvent, one not used yet in this sector, of the sector's faction or (70%)
 * a neutral one; the first sector's first is the deserters, the first men of the run. Then its richiede.
 */
function pickRoadScheda(fac, used, firstRecruit) {
  const road = Object.values(SCHEDE).filter(S => S.dove === 'strada');
  if (firstRecruit && SCHEDE.disertori) return SCHEDE.disertori;
  const ok = S => sAll(S.richiede, schedaCtx(S, null));
  const first = road.filter(S => S.priorita && !used.has(S.id) && ok(S)).sort((a, b) => b.priorita - a.priorita)[0]; // iteration 159: what the sector's fate brings comes first
  if (first) return first;
  const pool = road.filter(S => !used.has(S.id) && (S.fazione === fac || (!S.fazione && rng() < 0.7)) && ok(S));
  const any = pool.length ? pool : road.filter(S => !used.has(S.id) && ok(S));
  return any[Math.floor(rng() * any.length)] || road[0];
}
