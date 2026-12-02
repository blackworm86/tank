// PROTOTYPE - NOT FOR PRODUCTION
// Question: guidare il carro, anticipare la torretta lenta e dirigere squadre fragili entro il raggio radio su un terreno che si sbriciola è divertente per un run da 15-20 minuti?
// Date: 2026-11-26
// The play step: what runs each fixed step in a sector, in order. (split from sim.js: docs/architecture/rustline-modular-plan.md)
'use strict';

// ---- The play step ----------------------------------------------------------------------------------
/** One fixed step of play. */
function stepPlay(dt) {
  if (pressed('Space') && state.tank.alive) setTacticalPause(!state.tpause);
  if (state.tpause) { // frozen: only orders and the camera move
    if (R3.ready) state.mouse3 = pickWorld(MS.x, MS.y);
    handleInput();
    if (!state.rename && !state.menu) panCamera(dt); // the menu open: no letter moves the view
    MS.lp = MS.rp = MS.lr = MS.rr = false; MS.wheel = 0;
    return;
  }
  radioUpkeep();
  if (state.radio) dt *= tune.radio_slow; // iteration 182: F held, time runs slow while the orders go out
  state.t += dt; state.stepN++; state.snd = 0;
  // iteration 146: with the F2 panel open each part of the step is timed (core.js PERF), so a slow moment names its cause
  const pf = PERF.on, s0 = pf ? performance.now() : 0; let t0 = s0;
  const lap = k => { if (!pf) return; const t = performance.now(); perfAdd(k, t - t0); t0 = t; };
  if (R3.ready) state.mouse3 = pickWorld(MS.x, MS.y);
  handleInput(); lap('mouse e comandi');
  updateTank(dt); lap('carro');
  for (const sq of state.squads) { squadUpkeep(sq, dt); for (const m of sq.members) if (m) m.selected = sq.selected && m.alive; }
  pruneFallen(); // the fallen leave their cards, an empty squad goes (squads.js)
  lap('ordini delle squadre');
  updateUnits(dt); lap('soldati, nemici e mezzi');
  updateProjectiles(dt); lap('proiettili');
  updateEffects(dt); lap('effetti');
  updateRun(dt); lap('partita');
  emit('playStep', dt); // core.js events: anything that runs each step of play (the test map's targets)
  if (pf) { const e = performance.now() - s0; PERF.steps++; if (e > PERF.maxStep) PERF.maxStep = e; }
  const tk = state.tank, aim = state.mode === 'tank' && !state.radio && state.mouse3 ? state.mouse3 : null; // the radio's pointer does not drag the view
  let lx = 0, lz = 0;
  if (aim) { lx = (aim.x - tk.x) * 0.22; lz = (aim.z - tk.z) * 0.22; const L = Math.hypot(lx, lz); if (L > 12) { lx *= 12 / L; lz *= 12 / L; } }
  const k = Math.min(1, dt * 4);
  if (state.mode === 'cmd') { if (!state.rename && !state.menu) panCamera(dt); } // command mode: the view is the player's to move
  else { cam.x += (tk.x + lx - cam.x) * k; cam.z += (tk.z + lz - cam.z) * k; cam.y += (tk.vy - cam.y) * k; }
  cam.shake *= 0.9;
  MS.lp = MS.rp = MS.lr = MS.rr = false; MS.wheel = 0;
}
/** Orders are given now: in the tactical pause, or with the radio key held while driving (iteration 182). */
function ordersOn() { return state.mode === 'cmd' || !!state.tpause || !!state.radio; }
/**
 * Iteration 182 (orders without stopping, the CoH and Ground Control study): F held while driving is the radio. The mouse
 * gives orders as in the pause, F+1-4 picks a squad, WASD still drives, the turret holds and time runs at radio_slow.
 */
function radioUpkeep() {
  const tk = state.tank, on = !!tune.radio_hold && tk.alive && state.mode === 'tank' && !state.tpause && !state.rename && down.has('KeyF');
  if (on && !state.radio) { MS.drag = null; state.menuBlock = true; sfx('radio'); }
  if (!on && state.radio) { state.menu = null; state.gest = null; MS.drag = null; state.cardDrag = null; state.menuBlock = MS.l; } // let go: the gun again; a held left button is not a shot
  state.radio = on;
}
/**
 * Iteration 182: "al mio via". An order given with V held waits (squads.js issueOrder); a tap of V with no order given
 * sends every waiting squad at once.
 */
function goKey() {
  if (pressed('KeyV')) state.goHeld = { n: 0 };
  if (state.goHeld && !down.has('KeyV')) { const n = state.goHeld.n; state.goHeld = null; if (!n && !releaseGo()) say('Radio', 'Nessuna squadra aspetta il via. Tieni V mentre dai un ordine.', '#e0a070'); }
}
function handleInput() {
  const tk = state.tank;
  if (!MS.l) state.menuBlock = false;
  if (state.rename) { MS.lp = MS.rp = false; return; } // typing a squad's name: keys go to the name
  if (pressed('F1')) state.help = !state.help;
  if (cardInput()) return;
  if (state.menu) { // the order menu takes the mouse and the order keys till it closes
    const mh = state.menu.hold; // iteration 131: opened by holding still, the button still down: a drag after it is the drag
    if (mh && MS.r && Math.hypot(MS.x - mh.sx, MS.y - mh.sy) > tune.drag_px) { state.gest = mh; state.menu = null; }
    else {
      if (mh && MS.rp && state.menu.upT != null && performance.now() - state.menu.upT < tune.rel_grace * 1000) { MS.rp = false; state.menu.upT = null; } // iteration 135: a bounce, the button still held
      if (mh && !MS.r) { if (state.menu.upT == null) state.menu.upT = performance.now(); else if (performance.now() - state.menu.upT >= tune.rel_grace * 1000) state.menu.hold = null; }
      else if (mh) state.menu.upT = null;
      if (MS.rp || !tk.alive) state.menu = null; // a new right-click: a new order (and a new menu)
      else { menuInput(); return; }
    }
  }
  if (pressed('KeyQ')) cam.yawT -= Math.PI / 2;
  if (pressed('KeyE') && !state.canShop) cam.yawT += Math.PI / 2;
  if (MS.wheel) cam.dist = Math.max(tune.cam_dist_min, Math.min(tune.cam_dist_max, cam.dist * (MS.wheel > 0 ? 1.1 : 1 / 1.1))); // iteration 117: the same step both ways, so the zoom has fixed steps (view.js camPitch)
  // the left hand: 1-4 pick a squad (Shift adds), Alt+1-4 puts the chosen soldiers in that squad, the key left of 1 picks them all.
  // Iteration 146 (the brief: "1-4 squadra"): one key per squad there can be, so 1-4, and 1-8 in the last stand with the army.
  const alt = down.has('AltLeft') || down.has('AltRight');
  if (state.tpause || state.radio) { // squads are picked in the tactical pause, or with the radio held (F+1-4, iteration 182)
    for (let i = 0; i < maxSquads(); i++) if (pressed('Digit' + (i + 1))) { if (alt) regroupTo(i); else { selectSquad(state.squads[i], down.has('ShiftLeft') || down.has('ShiftRight')); state.picked = null; } }
    if (pressed('Backquote') || pressed('IntlBackslash')) { for (const s of state.squads) s.selected = alive(s).length > 0; state.picked = null; }
  }
  // iteration 120 (the director: "mantieni solo seguimi e cicla postura"): the only two order keys, in both modes; in the
  // pause they go to the chosen squads (all when none is chosen), driving to every squad. Every other order is the mouse's.
  if (tk.alive && pressed('KeyZ')) quickFollow();
  if (tk.alive && pressed('KeyX')) quickPosture();
  if (tk.alive && pressed('Backspace')) quickStop(); // iteration 182: halt, the queue and any wait for the go dropped
  if (tk.alive) goKey();
  if (pressed('F2')) { state.dev = !state.dev; PERF.on = state.dev; PERF.t0 = 0; PERF.ms = {}; PERF.frames = 0; PERF.steps = 0;say('Radio', state.dev ? 'Pannello sviluppo aperto (F2). Shift+J: nemico sotto il mouse.' : 'Pannello sviluppo chiuso.', '#c8a0ff'); }
  if (state.dev) devInput();
  if (!tk.alive) return;
  if (pressed('CapsLock')) { toggleTankPace(); say('Pilota', tankFast() ? 'Massima velocità.' : 'Passo della fanteria.', '#ffd9a0'); } // tank.js
  const cmd = ordersOn(), shift =down.has('ShiftLeft') || down.has('ShiftRight');
  // the order gesture: press the right button on the ground, drag the arrow for the bearing to hold, let go to send it
  // iteration 135 (the director's video: the button held all along, yet the order went and a new arrow began where the
  // cursor was): a mouse button worn or pressed hard bounces, a release and a press a few milliseconds apart. A release
  // waits rel_grace seconds before it counts; a press again within it carries on the same gesture, its pin unmoved
  if (state.gest && state.gest.upT != null && MS.rp && performance.now() - state.gest.upT < tune.rel_grace * 1000) { state.gest.upT = null; MS.rp = false; }
  const anc = cmd && MS.rp ? orderAnchor(MS.x, MS.y, selectedSquads()) : null; // iteration 131: the building (its whole silhouette) or the point, read once
  if (anc) {
    state.gest = { btn: 'r', sx: MS.x, sy: MS.y, p: { x: anc.x, y: anc.y, z: anc.z }, b: anc.b, tgt: enemyUnderMouse(),
      kind: null, face: null, t0: performance.now() };
    { const f = friendlyUnderMouse(); state.gest.fr = f && !(f.squad && f.squad.selected) ? f : null; state.gest.fu = f; } // fu: any of ours, to heal or repair (iteration 71) // a unit of ours: the menu offers to escort it (iteration 70)
  }
  if (state.gest) {
    const g = state.gest;
    // iteration 121: the bearing on a flat plane at the clicked height, so it does not jump over walls and roofs (sectors.js)
    // iteration 131: a drag only past drag_px (a hurried click is a click); on a building the bearing is from its middle
    const q = planeAt(MS.x, MS.y, g.p.y); g.tip = q;
    if (Math.hypot(MS.x - g.sx, MS.y - g.sy) > tune.drag_px) g.moved = true;
    const out = g.b ? Math.max(g.b.w, g.b.d) / 2 + 1 : 1; // on a building, a bearing only once the mouse is off its roof: steady, not swinging round its middle
    g.face = g.moved && q && Math.hypot(q.x - g.p.x, q.z - g.p.z) > out ? Math.atan2(q.x - g.p.x, q.z - g.p.z) : g.moved && g.face != null && q ? g.face : null;
    // iteration 115: the right button held still opens the menu of orders (four rows); a quick click gives the obvious one
    const plain = g.btn === 'r' && !g.kind && tune.context_menu && selectedSquads().length;
    if (plain && !g.moved && MS.r && g.upT == null && performance.now() - g.t0 > tune.menu_hold * 1000) { openMenu(g, shift); if (state.menu) state.menu.hold = g; state.gest = null; return; }
    const up = g.btn === 'r' ? (MS.rr || !MS.r) : (MS.lr || !MS.l);
    if (up && g.upT == null) g.upT = performance.now(); // iteration 135: let go: it counts only if the button stays up rel_grace seconds
    if (!up) g.upT = null;
    if (up && performance.now() - g.upT >= tune.rel_grace * 1000) {
      if (plain && shift) openMenu(g, true); // Shift: the menu of a path stop
      else if (plain && g.face != null && !g.tgt && g.tip && sectorMenuFor(g)) { g.sector = true; openMenu(g); } // machine gunners: hold the sector, or suppress it
      else if (plain) { const it = primaryOrder(g, selectedSquads()); if (it && !it.off) it.act(); }
      else issueOrder(g.kind, shift, g.p, g.face, g.face == null || g.kind === 'attack' ? g.tgt : null);
      state.gest = null;
    }
  }
  if (cmd) {
    if (MS.lp) MS.drag = { x: MS.x, y: MS.y };
    if (MS.lr && MS.drag) {
      const d = MS.drag; MS.drag = null;
      const add = down.has('ShiftLeft') || down.has('ShiftRight');
      if (Math.abs(MS.x - d.x) < 6 && Math.abs(MS.y - d.y) < 6) {
        const f = friendlyUnderMouse(); selectSquad(f ? f.squad : null, add);
        // the soldier clicked is picked too (for Alt+1-4); Shift adds to the picked
        if (!f) state.picked = null; else { if (!add || !state.picked) state.picked = new Set(); state.picked.add(f); }
      }
      else {
        if (!add) for (const s of state.squads) s.selected = false;
        const x0 = Math.min(d.x, MS.x), x1 = Math.max(d.x, MS.x), y0 = Math.min(d.y, MS.y), y1 = Math.max(d.y, MS.y);
        if (!add || !state.picked) state.picked = new Set();
        for (const sq of state.squads) for (const m of alive(sq)) { const p = toScreen(m.x, m.y + 1, m.z); if (p.x >= x0 && p.x <= x1 && p.y >= y0 && p.y <= y1) { selectSquad(sq, true); state.picked.add(m); } }
      }
    }
  } else MS.drag = null;
}
