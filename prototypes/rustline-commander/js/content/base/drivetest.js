// PROTOTYPE - NOT FOR PRODUCTION
// Question: guidare il carro, anticipare la torretta lenta e dirigere squadre fragili entro il raggio radio su un terreno che si sbriciola è divertente per un run da 15-20 minuti?
// Date: 2026-11-30
// The vehicle test (iteration 143, the director: "aggiungi una modalità di test in cui posso testare tutti i mezzi,
// anche quelli nemici, in modo che possa guidarli"): the test map, with the player at the wheel of any vehicle in the
// game, the three command hulls, the allied ones and the raiders', each with its own model, speed, turn and size, driven
// with the tank's keys (W A S D, the mouse aims what it has for a turret). Comma and full stop change vehicle where it
// stands. The gun stays the one picked (Y changes it); the test is about how each vehicle moves and looks.
'use strict';

/**
 * The vehicles to drive, in order: hull (a command hull, driven as it is in a run) or kind (a unit's or a raider's,
 * with that kind's model and handling). side: whose it is, for the label.
 */
const DRIVE_LIST = [
  { hull: 'apc' }, { hull: 'light' }, { hull: 'mbt' },
  { kind: 'jeep', side: 'alleati' }, { kind: 'htrack', side: 'alleati' }, { kind: 'ltank', side: 'alleati' }, { kind: 'td', side: 'alleati' },
  { kind: 'bike', side: 'predoni' }, { kind: 'buggy', side: 'predoni' }, { kind: 'technical', side: 'predoni' },
  { kind: 'truck', side: 'predoni' }, { kind: 'r_tank', side: 'predoni' }, { kind: 'r_spg', side: 'predoni' },
];
/** The vehicle picked (an index into DRIVE_LIST), kept from one test to the next. */
let DRIVE_PICK = 0;

/** A vehicle's name on the label: the hull's, or the unit's or raider's, with whose it is. */
function driveName(d) {
  if (d.hull) return HULLS[d.hull] ? HULLS[d.hull].name : d.hull;
  const n = (UT[d.kind] && UT[d.kind].name) || (ENEMY[d.kind] && ENEMY[d.kind].name) || d.kind;
  return n + ' (' + d.side + ')';
}
/** The kind the command vehicle is drawn and handled as, or null for its own hull (view.js modelFor, vehicle.js tankStats). */
function driveKind() { return state && state.driveTest && state.drive || null; }
/**
 * Puts the player in vehicle i where the tank stands: a command hull through the sandbox's setHull, any other kind as
 * that kind's model with its speed, turn, size and health. The model is made again (state.lookKey).
 */
function driveSet(i) {
  const n = DRIVE_LIST.length; DRIVE_PICK = ((i % n) + n) % n;
  const d = DRIVE_LIST[DRIVE_PICK], tk = state.tank;
  if (d.hull) { state.drive = null; if (HULLS[d.hull]) { const h = state.hull; setHull(d.hull); if (h === d.hull) { state.stats = null; state.lookKey++; } } }
  else { state.drive = d.kind; state.stats = null; state.lookKey++; }
  if (tk) {
    const S = tankStats(); tk.maxhp = S.hp; tk.hp = tk.maxhp;
    tk.rad = d.hull ? HULLS[state.hull].rad : ((UT[d.kind] && UT[d.kind].rad) || (ENEMY[d.kind] && ENEMY[d.kind].rad) || 2);
    tk.speed = 0;
  }
  say('Prova mezzi', 'Ora guidi: ' + driveName(d) + ' (' + (DRIVE_PICK + 1) + ' di ' + n + '). Virgola e punto cambiano mezzo.', '#9fe3a0');
}
/**
 * The handling of a non-command vehicle in tankStats: its own top speed (the same number its AI drives with), half of
 * it in reverse, its hull's turn, and the health its kind has. Returns s changed.
 */
function driveStats(s) {
  const k = driveKind(); if (!k) return s;
  const e = { kind: k, team: ENEMY[k] ? 1 : 0, veh: true };
  s.speed = baseSpeed(e); s.reverse = s.speed * 0.5; s.turn = hullTurn(e);
  const E = ENEMY[k]; s.hp = E ? (E.hp ? E.hp() : E.hpOf ? E.hpOf(e, 1) : s.hp) : (tune[k + '_hp'] || s.hp);
  return s;
}
/** Starts the vehicle test: the test map, then the vehicle picked. */
function startDriveTest() {
  startTestMap(); state.driveTest = true;
  if (!tankFast()) toggleTankPace(); // full speed, not the infantry's pace: each vehicle's own top speed shows (Caps Lock still switches)
  say('Prova mezzi', 'Tutti i mezzi del gioco, tuoi, alleati e dei predoni: W A S D guidano, il mouse punta la torretta se c\'è. Virgola e punto cambiano mezzo; Y cambia arma. Andatura massima (Bloc Maiusc torna al passo della fanteria).', '#ffd36a');
  driveSet(DRIVE_PICK);
}
/** The test's keys while driving: comma the vehicle before, full stop the next. */
on('playStep', () => {
  if (!state.driveTest || state.menu || state.rename) return;
  if (pressed('Comma')) driveSet(DRIVE_PICK - 1);
  else if (pressed('Period')) driveSet(DRIVE_PICK + 1);
});
/** The tag under the mode tag: the vehicle driven and the keys. */
function drawDriveTag() {
  if (!state.driveTest) return;
  const s = 'Prova mezzi · ' + driveName(DRIVE_LIST[DRIVE_PICK]) + ' · , e . cambiano';
  ctx.font = 'bold 13px ' + FONT; const w = ctx.measureText(s).width + 28;
  rrect(W / 2 - w / 2, 40, w, 24, 6, 'rgba(26,48,22,0.9)', '#9fe3a0');
  text(s, W / 2, 52, 13, '#cfeec0');
}
