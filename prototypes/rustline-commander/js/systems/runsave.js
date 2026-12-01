// PROTOTYPE - NOT FOR PRODUCTION
// Question: guidare il carro, anticipare la torretta lenta e dirigere squadre fragili entro il raggio radio su un terreno che si sbriciola è divertente per un run da 15-20 minuti?
// Date: 2026-12-01
// Iteration 155 (the director: "aggiungi l'opzione di salvare la run in corso; se ne inizio una nuova, la vecchia si
// perde"): one saved run in the browser. It is written at two checkpoints, entering a sector and reaching the campaign
// map, and holds what crosses between sectors (the campaign, the carry, the dice). A sector is rebuilt from its seed,
// so a run resumed mid-sector starts that sector again from its entry. A new run overwrites the save; the run's end
// (won or lost) wipes it.
'use strict';

const RUN_KEY = 'rustline_run_v1';
const clone = o => o == null ? o : JSON.parse(JSON.stringify(o));

/** What startNode needs to rebuild sector n exactly as it was entered (kept on state; written only for a real run). */
function runEntry(n, carry) { return { seed, camp: clone(state.camp), node: n.id, carry: clone(carry), carryT: state.carryT || 0, hull: HULL_PICK.id }; }

/** Writes the save: at 'sector' (its entry) or at 'map' (the campaign map, the next sector still to pick). */
function saveRun(at) {
  if (!state.saveOn) return;
  const E = state.entry, C = at === 'map' ? state.carry : E.carry;
  const R = at === 'map'
    ? { at, seed, camp: clone(state.camp), carry: clone(state.carry), carryT: state.carryT || 0, hull: HULL_PICK.id }
    : Object.assign({ at }, E);
  R.v = 2; R.when = Date.now(); R.campSeed = campSeed; // iteration 158: version 2, the campaign is a region (a version-1 save cannot be resumed)
  const map = at === 'map'; // at a sector's entry the sector is already built: its squads and scrap are the ones on the field
  R.sum = { sector: map ? state.camp.sector + 1 : state.camp.sector, hull: (C && C.hull) || state.hull || HULL_PICK.id, scrap: map ? C.scrap : state.scrap,
    men: map ? C.squads.reduce((a, q) => a + q.mem.length, 0) : state.squads.reduce((a, q) => a + alive(q).length, 0), at };
  try { localStorage.setItem(RUN_KEY, JSON.stringify(R)); } catch (e) { /* not kept: a private window, a full disk */ }
}
/** The saved run, or null. */
function loadRunSave() { try { const R = JSON.parse(localStorage.getItem(RUN_KEY) || 'null'); return R && R.v === 2 && R.camp ? R : null; } catch (e) { return null; } }
function clearRunSave() { try { localStorage.removeItem(RUN_KEY); } catch (e) { /* nothing to wipe */ } }

/** From now on this run writes its checkpoints (a real run, not a test map); the first one is the sector just entered. */
function startSaving() { state.saveOn = true; saveRun('sector'); }

/** Picks the saved run up where it was saved: the campaign map, or the sector it was in, from its entry. */
function resumeRun() {
  const R = loadRunSave(); if (!R) return false;
  HULL_PICK.id = R.hull || HULL_PICK.id; campSeed = R.campSeed || campSeed;
  state = { t: 0, score: 0, gained: '' };
  state.camp = clone(R.camp); state.carryT = R.carryT || 0; seed = R.seed;
  if (R.at === 'map') {
    // the map behind the campaign screen: the sector just left, rebuilt (what was there is gone anyway)
    const n = campNode(state.camp.cur), keep = clone(state.camp);
    startNode(n, R.carry); state.camp = keep; seed = R.seed; state.goScene = null;
    state.carry = clone(R.carry); state.saveOn = true; scene = 'campaign';
  } else {
    startNode(campNode(R.node), R.carry); state.goScene = null; state.saveOn = true; scene = 'play';
    say('Radio', 'Run ripresa: tappa ' + state.camp.sector + ', dal suo ingresso.', '#9fe3a0');
  }
  return true;
}
/** One line about the saved run, for the title. */
function runSaveLine(R) {
  const s = R.sum || {}, d = new Date(R.when);
  return 'Tappa ' + (s.sector || '?') + (s.at === 'map' ? ' (mappa della campagna)' : '') + ' · ' + (HULLS[s.hull] ? HULLS[s.hull].short : s.hull) + ' · ' + (s.scrap || 0) + ' rottami · ' + (s.men || 0) + ' uomini · ' +
    d.toLocaleDateString('it-IT') + ' ' + d.toLocaleTimeString('it-IT', { hour: '2-digit', minute: '2-digit' });
}
/** A save from before iteration 158 (the old campaign map), which cannot be resumed: the title says so. */
function oldRunSave() { try { const R = JSON.parse(localStorage.getItem(RUN_KEY) || 'null'); return !!(R && R.v !== 2); } catch (e) { return false; } }
