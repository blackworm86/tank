// PROTOTYPE - NOT FOR PRODUCTION
// Question: guidare il carro, anticipare la torretta lenta e dirigere squadre fragili entro il raggio radio su un terreno che si sbriciola è divertente per un run da 15-20 minuti?
// Date: 2026-11-30
// The level test (iteration 139, title screen panel "Prova livelli", key L): a campaign sector of the kind picked on the
// title screen, zone, geography, biome, map shape, the sector's column (how hard it is) and whether there are enemies,
// to look at how each kind of map is built. R on the end screen makes another map of the same kind.
'use strict';

/**
 * The picks, each an index into its list; 0 in geo, biome and shape is "a caso" (the campaign's own roll).
 * col: the sector's column, 0 to 6 (the enemies grow with it). quiet: no camps, no patrols, no Horde.
 * same: the next test keeps the map's seed (the same map again), otherwise a new map each time.
 */
const LEVEL_PICK = { layout: 3, geo: 0, biome: 0, shape: 0, col: 2, quiet: false, same: false };
/** The last level test's campaign seed (the "same map" pick replays it). */
let LEVEL_SEED = 0;

/** The rows of the panel: label, the list of choices ({id, name}), the pick's key. */
function levelRows() {
  const any = [{ id: null, name: 'a caso' }];
  return [
    ['Zona', layoutIds().map(id => ({ id, name: LAYOUTS[id].name })), 'layout'],
    ['Geografia', any.concat(geoIds().map(id => ({ id, name: GEOS[id].name }))), 'geo'],
    ['Bioma', any.concat(biomeIds().map(id => ({ id, name: BIOMES[id].name }))), 'biome'],
    ['Forma', any.concat(shapeIds().map(id => ({ id, name: SHAPES[id].name }))), 'shape'],
    ['Settore', [1, 2, 3, 4, 5, 6, 7].map(c => ({ id: c - 1, name: c + ' di 8' })), 'col'],
  ];
}
/** Steps one pick by d (wrapping round its list). */
function levelStep(key, d) {
  const row = levelRows().find(r => r[2] === key), n = row[1].length;
  LEVEL_PICK[key] = ((LEVEL_PICK[key] + d) % n + n) % n;
}

/** Starts the level test: a new campaign whose sector is the one picked, with the hull picked on the title screen. */
function startLevelTest() {
  const P = LEVEL_PICK, R = levelRows(), pick = k => R.find(r => r[2] === k)[1][P[k]].id;
  if (P.same && LEVEL_SEED) { CONFIG.seed = LEVEL_SEED; runNo = 0; }
  reset(n0 => {
    const c = pick('col'), n = nodesAtDepth(c)[0]; // the sector of that depth (iteration 158) (its enemies, scrap and mission)
    n.layout = pick('layout');
    const g = pick('geo'), b = pick('biome'), s = pick('shape');
    if (g) { n.geo = g; n.geo2 = null; }
    if (b) n.biome = b;
    if (s) { n.shape = s; n.size = s === 'valley' ? 224 : n.size; }
    if (P.quiet) { n.quiet = true; n.mission = 'exit'; }
    n.levelTest = true;
    return n;
  });
  if (P.same && LEVEL_SEED) CONFIG.seed = 0; else LEVEL_SEED = campSeed;
  state.levelTest = true;
  if (P.quiet) { state.hordeT = 1e9; state.npcs = []; }
  const n = state.node;
  say('Prova', 'Prova livelli: ' + LAYOUTS[n.layout].name + ', ' + geoName([n.geo, n.geo2].filter(Boolean)) + ', ' + BIOMES[n.biome].name.toLowerCase() + ', forma ' + SHAPES[n.shape].name + ', settore ' + (n.col + 1) + (P.quiet ? ', senza nemici' : '') + '. Mappa n. ' + LEVEL_SEED + '.', '#9fe3a0');
}

/** The panel on the title screen (x, y its top left, 450 x 300). */
function drawLevelPanel(x, y) {
  panel(x, y, 450, 300);
  text('Prova livelli', x + 20, y + 26, 18, '#ffd9a0', 'left');
  text('una mappa del tipo scelto, per guardarla', x + 150, y + 27, 12, HC.dim, 'left');
  levelRows().forEach(([label, list, key], i) => {
    const yy = y + 50 + i * 34;
    text(label, x + 20, yy + 14, 15, HC.text, 'left');
    button(x + 120, yy, 30, 28, '<', () => levelStep(key, -1), { size: 15 });
    rrect(x + 154, yy, 236, 28, 5, 'rgba(28,20,16,0.75)', null);
    text(list[LEVEL_PICK[key]].name, x + 272, yy + 14, 14, LEVEL_PICK[key] || key === 'layout' || key === 'col' ? HC.text : HC.dim);
    button(x + 394, yy, 30, 28, '>', () => levelStep(key, 1), { size: 15 });
  });
  const yb = y + 50 + 5 * 34;
  button(x + 20, yb, 196, 28, LEVEL_PICK.quiet ? 'Nemici: no' : 'Nemici: sì', () => { LEVEL_PICK.quiet = !LEVEL_PICK.quiet; }, { size: 14, active: !LEVEL_PICK.quiet });
  button(x + 228, yb, 196, 28, LEVEL_PICK.same && LEVEL_SEED ? 'Mappa: la stessa' : 'Mappa: nuova', () => { LEVEL_PICK.same = !LEVEL_PICK.same; }, { size: 14, active: LEVEL_PICK.same && !!LEVEL_SEED, off: !LEVEL_SEED });
  button(x + 20, yb + 40, 404, 38, 'Avvia la prova  (L)', goLevelTest, { size: 16 });
}
