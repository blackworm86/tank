// PROTOTYPE - NOT FOR PRODUCTION
// Question: guidare il carro, anticipare la torretta lenta e dirigere squadre fragili entro il raggio radio su un terreno che si sbriciola è divertente per un run da 15-20 minuti?
// Date: 2026-11-28
// Formations (iteration 68, design/game-brief.md "Formazioni"). Two levels: each squad's own formation, which its
// soldiers and vehicles keep while they move and take where they arrive; and the tank's, which places the squads
// that follow it (Seguimi). The leader (the first soldier alive, or the tank) is at the head; the others take
// slots behind or beside him in his frame. Free is the old behaviour. Small effects: a column marches faster, a
// line aims better ahead and is hit harder on its flanks, a wedge or an echelon aims a little better.
'use strict';

/** The formations, in the order the key and the menu cycle them. */
const FORMS = [
  { k: 'free', name: 'Libera', short: 'LIB', col: '#d8ccb4', desc: 'Nessuna formazione: all\'arrivo cercano copertura, come sempre.' },
  { k: 'column', name: 'Colonna', short: 'COL', col: '#9fd8ff', desc: 'Uno dietro l\'altro: più veloci in marcia, ottima per strade e gole.' },
  { k: 'line', name: 'Riga', short: 'RIG', col: '#ffb070', desc: 'Affiancati: più fuoco in avanti, ma più esposti sui fianchi.' },
  { k: 'wedge', name: 'Cuneo', short: 'CUN', col: '#b9f59a', desc: 'A V dietro al capo: equilibrata, mira un po\' migliore.' },
  { k: 'echR', name: 'Scaglione dx', short: 'SC-D', col: '#ffd36a', desc: 'In diagonale indietro a destra: copre il fianco destro, mira un po\' migliore.' },
  { k: 'echL', name: 'Scaglione sx', short: 'SC-S', col: '#ffd36a', desc: 'In diagonale indietro a sinistra: copre il fianco sinistro, mira un po\' migliore.' },
];
/** The formation entry of key k (free for an unknown key). */
function formEntry(k) { return FORMS.find(f => f.k === k) || FORMS[0]; }
/** A squad's formation entry. */
function formOf(sq) { return formEntry(sq && sq.form); }
/** The formation of the squads that follow the tank. */
function tankForm() { return formEntry(state.tankForm); }

/**
 * Slot i (0 = the leader) of formation k, in the leader's frame: {r, f} metres to his right and ahead, gap apart.
 * Column: straight behind. Line: abreast, alternating right and left. Wedge: a V opening backwards.
 * Echelons: one diagonal back to the right or to the left.
 */
function formOffset(k, i, gap) {
  if (!i) return { r: 0, f: 0 };
  const c = Math.ceil(i / 2), side = i % 2 ? 1 : -1;
  switch (k) {
    case 'column': return { r: 0, f: -i * gap };
    case 'line': return { r: side * c * gap, f: 0 };
    case 'wedge': return { r: side * c * gap, f: -c * gap };
    case 'echR': return { r: i * gap * 0.8, f: -i * gap * 0.8 };
    case 'echL': return { r: -i * gap * 0.8, f: -i * gap * 0.8 };
  }
  return { r: 0, f: 0 };
}
/** Slot i of formation k around (x,z) facing heading h (0 = +z), in world metres. */
function formPoint(k, i, gap, x, z, h) {
  const o = formOffset(k, i, gap), s = Math.sin(h), c = Math.cos(h);
  return { x: x + s * o.f + c * o.r, z: z + c * o.f - s * o.r };
}

/** Sets squad sq's formation. */
function setForm(sq, k) { sq.form = k; const f = formOf(sq); say(sq.name, 'Formazione: ' + f.name.toLowerCase() + '.', f.col); }
/** The squad's next formation. */
function cycleForm(sq) { setForm(sq, nextOf(FORMS, formOf(sq).k).k); }
/** Sets the formation of the squads that follow the tank. */
/** The tank's next formation (iteration 121: the button over the squad cards). */
function cycleTankForm() { setTankForm(nextOf(FORMS, tankForm().k).k); }
function setTankForm(k) { state.tankForm = k; const f = tankForm(); say('Radio', 'Seguendo il carro: ' + tankFormName(f).toLowerCase() + '.', f.col); }

/**
 * Where squad sq puts its units arriving at (x,z), facing h, in its formation: soldiers form_gap apart and vehicles
 * form_veh_gap apart, each group led from (x,z). Each point is then cleared by claimSpot. Returns Map unit -> point.
 */
function formArrival(sq, ms, x, z, h) {
  const k = formOf(sq).k, out = new Map();
  const inf = ms.filter(m => !m.veh), veh = ms.filter(m => m.veh);
  inf.forEach((m, i) => out.set(m, formPoint(k, i, tune.form_gap, x, z, h)));
  // the vehicles keep the same shape, set back behind the soldiers
  const back = inf.length ? tune.form_veh_gap : 0;
  veh.forEach((v, i) => out.set(v, formPoint(k, i, tune.form_veh_gap, x - Math.sin(h) * back, z - Math.cos(h) * back, h)));
  return out;
}
/** The way the squad heads to (x,z): from its soldiers' middle. */
function headingTo(ms, x, z) {
  const c = ms.reduce((a, m) => ({ x: a.x + m.x / ms.length, z: a.z + m.z / ms.length }), { x: 0, z: 0 });
  return Math.atan2(x - c.x, z - c.z);
}

/**
 * On the march (a move order under way, not bounding): the leader walks his own path a little slower
 * (form_lead_speed); the others keep their slots in his frame, facing where he walks; within form_join of his
 * end the formation breaks and each goes to the place goTo gave him (m.fDest).
 */
function formMarch(sq, ms) {
  const f = formOf(sq), body = f.k === 'free' && !!tune.squad_body; // iteration 183: a squad on Libera marches as one body
  if (f.k === 'free' && !body) { for (const m of ms) m.formLead = false; return; }
  const fk = body ? 'wedge' : f.k;
  const inf = ms.filter(m => !m.veh && !m.inside && !m.rideOn && !m.garrison); if (inf.length < 2) return;
  const L = inf[0]; L.formLead = true; for (let i = 1; i < inf.length; i++) inf[i].formLead = false;
  const end = L.fDest || L.dest; if (!end) return;
  if (Math.hypot(end.x - L.x, end.z - L.z) < tune.form_join) { // there: everyone to his own place
    for (const m of inf) if (m.fDest && !m.formDone) { m.formDone = true; setDest(m, m.fDest.x, m.fDest.z); }
    L.formLead = false; return;
  }
  const nx = L.path && L.pi < L.path.length ? L.path[Math.min(L.pi + 1, L.path.length - 1)] : end;
  const h = Math.atan2(nx.x - L.x, nx.z - L.z);
  let lag = 0, filed = 0;
  for (let i = 1; i < inf.length; i++) {
    const m = inf[i];
    let p = formPoint(fk, i, tune.form_gap, L.x + Math.sin(h) * tune.form_lead, L.z + Math.cos(h) * tune.form_lead, h); // a step ahead of him: they walk into their slots, not behind them
    // the body (iteration 183): a slot the leader cannot walk straight to (a wall, a drop, the far side of a gap) is
    // no slot; that man files along the leader's own steps instead, so the squad squeezes through and opens again
    if (body && !bodyOpen(L, p)) { p = trailPoint(L, (++filed) * tune.body_file_gap); m.filed = true; } else m.filed = false;
    const cx = Math.floor(p.x), cz = Math.floor(p.z);
    if (!inMap(cx, cz) || !walkable(cx, cz) || deepWater(p.x, p.z)) continue; // no ground for the slot: he keeps walking
    m.formDone = false; lag = Math.max(lag, Math.hypot(p.x - m.x, p.z - m.z) - tune.form_lead);
    if (Math.hypot(p.x - m.x, p.z - m.z) > 0.8) { const fd = m.fDest; setDest(m, p.x, p.z); m.fDest = fd; }
  }
  L.formLeadK = lag > tune.form_wait_lag ? tune.form_wait_speed : tune.form_lead_speed; // a man far off his slot: the leader all but waits
  sq.tick = Math.min(sq.tick, 0.5); // the slots move with him: look again soon
}
/** Iteration 183: a man can walk straight from leader L to slot p: ground all the way, no rise over body_step_h. */
function bodyOpen(L, p) {
  const d = Math.hypot(p.x - L.x, p.z - L.z), n = Math.max(1, Math.ceil(d / 0.5));
  let h0 = hAt(L.x, L.z);
  for (let k = 1; k <= n; k++) {
    const x = L.x + (p.x - L.x) * k / n, z = L.z + (p.z - L.z) * k / n, cx = Math.floor(x), cz = Math.floor(z);
    if (!inMap(cx, cz) || !walkable(cx, cz) || deepWater(x, z)) return false;
    const hh = hAt(x, z); if (Math.abs(hh - h0) > tune.body_step_h) return false; h0 = hh;
  }
  return true;
}
/** Iteration 183: the point s metres back along the way leader L has walked (his path behind him), or its start. */
function trailPoint(L, s) {
  let px = L.x, pz = L.z;
  const P = L.path || [], i0 = Math.min(L.pi || 0, P.length) - 1;
  for (let i = i0; i >= 0; i--) {
    const q = P[i], d = Math.hypot(q.x - px, q.z - pz);
    if (d >= s) { const k = s / (d || 1); return { x: px + (q.x - px) * k, z: pz + (q.z - pz) * k }; }
    s -= d; px = q.x; pz = q.z;
  }
  return { x: px, z: pz };
}

// ---- The escort (iteration 183): Seguimi as posts round the tank ------------------------------------------------
/** The posts, in the tank's frame: r to its right, f ahead, as shares of (hull + escort_off); with their names. */
const ESCORT_POSTS = [
  { r: 0.85, f: 0.8, name: 'avanti sinistra' }, { r: -0.85, f: 0.8, name: 'avanti destra' }, { r: 0, f: -1.25, name: 'dietro' },
  { r: 1.2, f: -0.35, name: 'fianco sinistro' }, { r: -1.2, f: -0.35, name: 'fianco destro' }, // formPoint's r is to the hull's left on screen
];
/**
 * Post j of the tank's formation in the world, with its name; k: the k-th squad on that post (iteration 184), further
 * out by escort_stack metres each. Protezione: the five posts round the hull (ESCORT_POSTS). The other formations
 * (iteration 184, the director: "le altre formazioni non funzionano più"): slot j+1 of that formation with the tank in
 * slot 0, spaced so the farthest stays well inside the radio's reach, as followInForm spaced them.
 */
function escortPoint(j, tk, k = 0) {
  const h = tk.heading, s = Math.sin(h), c = Math.cos(h), tf = tankForm();
  if (tf.k === 'free') {
    const P = ESCORT_POSTS[j % ESCORT_POSTS.length], L = Math.hypot(P.r, P.f) || 1, R = (tk.rad + tune.escort_off) + k * tune.escort_stack / L;
    return { x: tk.x + s * P.f * R + c * P.r * R, z: tk.z + c * P.f * R - s * P.r * R, name: P.name, h };
  }
  const n = escortPostCount(), far = formOffset(tf.k, n, 1), gap = Math.max(tune.form_gap * 3, tune.form_sq_gap * Math.min(1, tankStats().radio * tune.form_radio_k / (Math.hypot(far.r, far.f) * tune.form_sq_gap || 1)));
  const o = formOffset(tf.k, j + 1, gap), L = Math.hypot(o.r, o.f) || 1, kk = 1 + k * tune.escort_stack / L;
  let f = o.f * kk, r = o.r * kk; if (tf.k === 'line') f -= 3; // abreast, a little back from the hull
  return { x: tk.x + s * f + c * r, z: tk.z + c * f - s * r, name: tf.name.toLowerCase() + ' ' + (j + 1), h };
}
/** How many posts the tank's formation has: five round the hull; in the others one per squad there can be, five at least. */
function escortPostCount() { return tankForm().k === 'free' ? ESCORT_POSTS.length : Math.max(ESCORT_POSTS.length, maxSquads()); }
/** The squads following the tank, in order. */
function escortSquads() { return state.squads.filter(s => s.order.t === 'follow' && alive(s).length); }
/**
 * Iteration 184: who is on which post. A squad given a post (dragged there, or ordered onto it) keeps it; the others
 * take the posts nobody holds, in order, then share from the first. Map squad -> {j, k}: post j, k-th squad on it.
 */
function escortAssign() {
  const fl = escortSquads(), out = new Map(), n = escortPostCount(), count = new Array(n).fill(0);
  for (const sq of fl) if (sq.post != null) { const j = sq.post % n; out.set(sq, { j, k: count[j]++ }); }
  let free = 0;
  for (const sq of fl) if (sq.post == null) {
    let j = -1; for (let t = 0; t < n; t++) if (!count[(free + t) % n]) { j = (free + t) % n; break; }
    if (j < 0) j = free % n; free = j + 1;
    out.set(sq, { j, k: count[j]++ });
  }
  return out;
}
/** Iteration 184: the post whose ring is under screen point (mx,my), within 30 px, or -1. */
function escortPostAt(mx, my) {
  const tk = state.tank; if (!tk || !tk.alive || !tune.escort_posts) return -1;
  let best = -1, bd = 30 * 30;
  for (let j = 0; j < escortPostCount(); j++) { const P = escortPoint(j, tk), p = toScreen(P.x, hAt(P.x, P.z) + 0.3, P.z); if (!p.on) continue; const d = (p.x - mx) ** 2 + (p.y - my) ** 2; if (d < bd) { bd = d; best = j; } }
  return best;
}
/** Iteration 184: squad sq takes post j round the tank (and follows it, if it was not). */
function assignPost(sq, j) {
  if (!inRadio(sq)) { say(sq.name, 'Fuori portata radio: non vi sentiamo.', '#e0a070'); return false; }
  for (const [o, a] of escortAssign()) if (o !== sq && o.post == null) o.post = a.j; // the others keep the posts they hold
  sq.post = j; if (sq.order.t !== 'follow') orderFollow(sq); else sq.esc = null;
  say(sq.name, 'Ricevuto, scorta ' + escortPoint(j, state.tank).name + '.'); sfx('radio'); return true;
}
/** The tank formation's name: Libera, round the hull on the escort posts, is called Protezione (iteration 184). */
function tankFormName(f) { return f.k === 'free' && tune.escort_posts ? 'Protezione' : f.name; }
/**
 * Seguimi as an escort (iteration 183): on the march each squad keeps a small wedge on its post, turned with the hull;
 * once the tank has stood escort_settle seconds they take the cover nearest their post, facing the nearest enemy seen
 * or, with none, where the gun points. True when it placed the squad (false: posts off, or a tank formation chosen).
 */
function escortPosts(sq, ms) {
  if (!tune.escort_posts) return false;
  const tk = state.tank, A = escortAssign().get(sq); if (!A) return false;
  const tfk = tankForm().k, mk = tfk === 'free' ? 'wedge' : tfk; // on the march the squad keeps the tank's formation's shape
  const j = A.j * 16 + A.k, P = escortPoint(A.j, tk, A.k), e = sq.esc || (sq.esc = { x: tk.x, z: tk.z, h: tk.heading, movedT: state.t, cover: false, post: -1 });
  if (Math.hypot(tk.x - e.x, tk.z - e.z) > 0.6 || Math.abs(angDiff(e.h, tk.heading)) > 0.12 || e.post !== j || e.tf !== tfk) { e.x = tk.x; e.z = tk.z; e.h = tk.heading; e.movedT = state.t; e.cover = false; e.post = j; e.tf = tfk; } // a new post or formation: to it again
  const settled = state.t - e.movedT > tune.escort_settle;
  const inf = ms.filter(m => !m.veh), veh = ms.filter(m => m.veh);
  const busy = m => (state.t - (m.combatT || -99) < 6 && !m.veh && !settled) || m.task || m.morS === 'broken' || (m.kind === 'sniper' && !m.veh);
  if (!settled) {
    const put = (m, p) => {
      if (busy(m)) return;
      const d2 = (m.x - p.x) ** 2 + (m.z - p.z) ** 2; m.formCatch = d2 > tune.form_catch_d ** 2;
      if (d2 > 1.2 && (!m.path || m.pi >= m.path.length || state.t - m.pathT > 1 || Math.hypot(m.dest.x - p.x, m.dest.z - p.z) > 1.5)) setDest(m, p.x, p.z);
      m.face = null;
    };
    inf.forEach((m, i) => put(m, formPoint(mk, i, tune.escort_gap, P.x, P.z, P.h)));
    veh.forEach((v, i) => put(v, formPoint('line', i, tune.form_veh_gap, P.x - Math.sin(P.h) * 4, P.z - Math.cos(P.h) * 4, P.h)));
    sq.formFace = P.h; sq.tick = Math.min(sq.tick, 0.4);
    return true;
  }
  if (!e.cover) { // the tank stands: the cover nearest the post, against the threat or the gun's way
    e.cover = true;
    const foe = nearestSeenFoe(tk, 60), ax = foe ? foe.x - P.x : Math.sin(tk.turretYaw), az = foe ? foe.z - P.z : Math.cos(tk.turretYaw), L = Math.hypot(ax, az) || 1;
    const th = { x: ax / L, z: az / L }, fh = Math.atan2(th.x, th.z);
    const spots = coverSpotsAt(P.x, P.z, inf.length, th, false).filter(c => Math.hypot(c.x - P.x, c.z - P.z) <= tune.escort_cover_r);
    const taken = takenSpots(new Set(ms)); for (const c of spots) taken.push({ x: c.x, z: c.z, gap: 0.65 });
    let k = 0, n = 0;
    inf.forEach((m, i) => {
      if (m.task || m.morS === 'broken' || (m.kind === 'sniper' && !m.veh)) return;
      let d = spots[k] ? spots[k++] : null;
      if (d) n++; else { const p = formPoint('line', i, tune.escort_gap, P.x, P.z, fh); d = claimSpot(m, p.x, p.z, taken); }
      setDest(m, d.x, d.z); m.face = fh; m.formCatch = false;
    });
    sq.formFace = fh; e.n = n;
  }
  sq.tick = Math.min(sq.tick, 0.4);
  return true;
}

/**
 * Seguimi with a tank formation: the following squads take slots 1, 2, 3... of the tank's formation (form_sq_gap
 * apart, the tank in slot 0), and inside its slot each squad keeps its own formation facing the tank's heading.
 * Returns true when it placed the squad (false: free, the old ring behind the tank).
 */
function followInForm(sq, ms) {
  const tf = tankForm(); if (tf.k === 'free') return false;
  const tk = state.tank, fl = state.squads.filter(s => s.order.t === 'follow' && alive(s).length), j = fl.indexOf(sq);
  if (j < 0) return false;
  // the spacing shrinks so the farthest slot stays well inside the radio's reach (form_radio_k of it)
  const far = formOffset(tf.k, fl.length, 1), gap = tune.form_sq_gap * Math.min(1, tankStats().radio * tune.form_radio_k / (Math.hypot(far.r, far.f) * tune.form_sq_gap || 1));
  const h = tk.heading, a = formPoint(tf.k, j + 1, Math.max(tune.form_gap * 3, gap), tk.x, tk.z, h);
  if (tf.k === 'line') { a.x -= Math.sin(h) * 3; a.z -= Math.cos(h) * 3; } // abreast, a little back from the hull
  const k = formOf(sq).k === 'free' ? 'wedge' : formOf(sq).k, inf = ms.filter(m => !m.veh), veh = ms.filter(m => m.veh);
  const put = (m, p) => {
    if (m.kind === 'sniper' && !m.veh) return; // its own post (roleUpkeep)
    if ((state.t - (m.combatT || -99) < 6 && !m.veh) || m.task) return; // fighting, or on a task (iteration 71): not now
    const d2 = (m.x - p.x) ** 2 + (m.z - p.z) ** 2; m.formCatch = d2 > tune.form_catch_d ** 2; // far off its slot: it hurries
    if (d2 > 4 && (!m.path || m.pi >= m.path.length || state.t - m.pathT > 2)) setDest(m, p.x, p.z);
  };
  inf.forEach((m, i) => put(m, formPoint(k, i, tune.form_gap, a.x, a.z, h)));
  const vb = inf.length ? tune.form_veh_gap : 0; // behind its soldiers, or in the squad's slot itself
  veh.forEach((v, i) => put(v, formPoint(k, i, tune.form_veh_gap, a.x - Math.sin(h) * vb, a.z - Math.cos(h) * vb, h)));
  return true;
}

// ---- The small effects ------------------------------------------------------------------------------------------
/** Speed factor for unit e of the player's: a column on the march, a leader holding back for his men. */
function formSpeedK(e) {
  const sq = e.squad; if (!sq || e.team) return 1;
  let k = 1;
  if (formOf(sq).k === 'column' && sq.order.t === 'move' && !sq.order.done) k *= tune.form_col_speed;
  if (e.formLead) k *= e.formLeadK || tune.form_lead_speed;
  if (e.formCatch && (sq.order.t === 'follow' || sq.order.t === 'escort')) k *= tune.form_catch_speed;
  if (sq.order.retreat && !sq.order.done && !e.veh) k *= tune.retreat_speed; // falling back on the tank: at a run (iteration 70)
  return k;
}
/** The squad's front: the way it last faced or marched (radians), or null. */
function formFront(sq) { return sq && sq.formFace != null ? sq.formFace : null; }
/** Aim factor for e firing at t: a line ahead of it, a wedge or an echelon a little everywhere. */
function formAccK(e, t) {
  const sq = e.squad; if (!sq || e.team) return 1;
  const k = formOf(sq).k, fr = formFront(sq);
  if (k === 'line') return fr != null && Math.abs(angDiff(fr, Math.atan2(t.x - e.x, t.z - e.z))) < Math.PI / 3 ? tune.form_line_acc : 1;
  if (k === 'wedge' || k === 'echR' || k === 'echL') return tune.form_wedge_acc;
  return 1;
}
/** Damage factor for e of a squad in line hit from its flank or back (more than 60 degrees off its front). */
function formTakenK(e, src) {
  const sq = e.squad; if (!sq || e.team || e.veh || !src || src.x == null || formOf(sq).k !== 'line') return 1;
  const fr = formFront(sq); if (fr == null) return 1;
  return Math.abs(angDiff(fr, Math.atan2(src.x - e.x, src.z - e.z))) > Math.PI / 3 ? tune.form_line_flank : 1;
}
