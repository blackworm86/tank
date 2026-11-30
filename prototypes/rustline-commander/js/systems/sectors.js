// PROTOTYPE - NOT FOR PRODUCTION
// Question: guidare il carro, anticipare la torretta lenta e dirigere squadre fragili entro il raggio radio su un terreno che si sbriciola è divertente per un run da 15-20 minuti?
// Date: 2026-11-30
// Sectors of fire (iteration 121, design/vehicle-modules-v2.md: "Ordini direzionali"). A right-click dragged out gives the
// squad a sector to hold: the arrow follows the mouse on a flat plane at the clicked height (no jumps over walls and
// roofs), and a cone under it shows the arc and the reach. Arrived (or inside a building), they fire on what comes into
// it, aiming better; an enemy close by is answered whatever its side. Inside a building each soldier takes the windows
// on that side. Machine gunners may instead put suppression fire on the sector: a steady stream at the arrow's tip,
// seen or not, which pins down whoever is there.
'use strict';

/** The point under the screen point (mx,my) on the flat plane at height y (null when the ray never meets it). */
function planeAt(mx, my, y) {
  if (!R3.ready) return null;
  const { o, d } = screenRay(mx, my); if (d.y > -1e-4) return null;
  const t = (y - o.y) / d.y; return t > 0 ? { x: o.x + d.x * t, y, z: o.z + d.z * t } : null;
}
/** The width of squad sq's sector in radians: narrower for a squad with a sniper. */
function sectorArc(sq) { return (sq && alive(sq).some(m => m.kind === 'sniper') ? tune.sector_arc_sniper : tune.watch_arc) * Math.PI / 180; }
/** How far squad sq can hold a sector: its longest weapon, within sight (a sniper: as far as his rifle). */
function squadReach(sq) {
  let R = 0;
  for (const m of alive(sq)) {
    if (m.inside) continue;
    const w = UT[m.kind] && weapon(UT[m.kind].w); if (!w || !w.range) continue;
    R = Math.max(R, m.kind === 'sniper' ? w.range * (modOf(m).range || 1) : Math.min(w.range, tune.sight_range));
  }
  return R || tune.sight_range;
}
/** Gives squad sq (after its new order) the sector from (x,z) along face; nothing without a face. */
function setSector(sq, x, z, face) { if (face == null || !sq.order) return; sq.order.watch = { x, z, face, arc: sectorArc(sq) }; }
/** True when soldier e holds his squad's sector now: arrived on the spot, or inside the building. */
function sectorSet(e) {
  const o = e.squad && e.squad.order; if (!o || !o.watch) return false;
  return o.t === 'garrison' || o.t === 'garrisoned' ? !!e.garrison : !!o.done;
}
/** True when (x,z) lies inside sector w. */
function inSector(w, x, z) { return Math.abs(angDiff(w.face, Math.atan2(x - w.x, z - w.z))) <= w.arc / 2; }
/**
 * Where soldier m in building b should look (garrison.js): his squad's sector, unless the enemy t is in it; the enemy
 * t with no sector. A point bld_look away along the sector stands for the enemy to face.
 */
function bldAim(b, m, t) {
  const o = m.squad && m.squad.order;
  if (o && o.focus && o.focus.alive && (o.t === 'garrison' || o.t === 'garrisoned')) return o.focus; // iteration 124: an attack from the windows
  const w = o && (o.t === 'garrison' || o.t === 'garrisoned') && o.watch;
  if (!w) return t;
  if (t && inSector(w, t.x, t.z)) return t;
  return { x: w.x + Math.sin(w.face) * tune.bld_look * 0.5, z: w.z + Math.cos(w.face) * tune.bld_look * 0.5, y: b.g + (m.floorY || 0), veh: false };
}
/** Soppressione sul settore: the squad goes to p, then keeps a steady fire on the arrow's tip, seen or not. */
function orderSuppArea(sq, p, tip, face) {
  if (!tip) return false;
  leaveBuilding(sq);
  orderMove(sq, p.x, p.z, 'cover', false, face);
  sq.order.area = { x: tip.x, z: tip.z, y: hAt(tip.x, tip.z) }; setSector(sq, p.x, p.z, face);
  say(sq.name, 'Ricevuto: fuoco di soppressione sul settore.', '#9fd8ff'); mark(tip.x, tip.z, 0x9fd8ff);
  return true;
}
/** True for a member of a squad set on a suppressed sector (unitstep.js suppressing). */
function areaFiring(e) { const o = e.squad && e.squad.order; return !!(o && o.area && o.done); }
/**
 * Each step, the squads on a suppressed sector: an enemy near the tip is the target of all of them (seen or not); with
 * nobody there they fire blind at it, every round pinning down whoever is within supp_area_r.
 */
function areaFireStep(dt) {
  for (const sq of state.squads) {
    const o = sq.order; if (!o || !o.area || !o.done) continue;
    const A = o.area, r2 = tune.supp_area_r ** 2;
    let foe = null, bd = r2;
    for (const t of state.ents) { if (!t.alive || t.team !== 1 || t.inside || t.surr != null) continue; const d = (t.x - A.x) ** 2 + (t.z - A.z) ** 2; if (d < bd) { bd = d; foe = t; } }
    for (const m of alive(sq)) {
      if (m.inside || m.kind === 'medic' || m.moving) continue;
      const w = UT[m.kind] && weapon(UT[m.kind].w); if (!w || w.kind !== 'bullet') continue;
      if ((m.x - A.x) ** 2 + (m.z - A.z) ** 2 > w.range * w.range) continue;
      if (foe) { m.pref = foe; m.areaPref = true; continue; }
      if (m.areaPref) { m.pref = null; m.areaPref = false; }
      if (state.t - (m.firedT || -99) < w.rate * 1.5) continue; // firing at something he sees
      m.blindT = (m.blindT || 0) - dt; if (m.blindT > 0) continue;
      m.blindT = w.rate * (1.15 + rng() * 0.4) / (modOf(m).rate || 1);
      blindShot(m, A, w);
    }
  }
}
/** One round from m at the area A: a tracer at a point near it, a wall chipped if one is in the way, its people pinned. */
function blindShot(m, A, w) {
  m.face = Math.atan2(A.x - m.x, A.z - m.z); m.firedT = state.t; m.recoil = 1;
  const yaw = m.veh ? m.turretYaw : m.heading, off = m.veh ? 1.6 : 0.6;
  const mx = m.x + Math.sin(yaw) * off, mz = m.z + Math.cos(yaw) * off, my = m.y + eyeH(m) - 0.2;
  const sp = tune.supp_area_r, tx = A.x + (rng() - 0.5) * sp * 1.2, tz = A.z + (rng() - 0.5) * sp * 1.2, ty = hAt(tx, tz) + 0.3 + rng() * 1.2;
  const sh = structShot(mx, my, mz, tx, ty, tz, w.heavy, 2, m.garrison);
  tracer(mx, my, mz, sh.x, sh.y, sh.z, [1, 0.88, 0.45]);
  for (const t of state.ents) {
    if (!t.alive || t.team !== 1 || t.veh || (t.x - A.x) ** 2 + (t.z - A.z) ** 2 > tune.supp_area_r ** 2) continue;
    if (!suppressed(t)) floatText(t.x, t.y + 2.4, t.z, 'soppresso', '#9fd8ff');
    t.supT = state.t + tune.suppress_time * modOf(m).sup * (m.nest ? tune.nest_sup : 1);
  }
  sfx(w.snd || 'small', m.x, m.z);
}
on('playStep', dt => areaFireStep(dt));

// ---- Drawing: the cone under the arrow, and the sectors of the chosen squads -----------------------------------
/**
 * The far edge of a cone from (x,z) along face, arc wide, at most R long, its eye cone_eye above y0 (iteration 129, the
 * director: "i coni di attacco seguissero terreno ed edifici"): on each of 24 rays the sight goes on in steps of
 * cone_step while the line from the eye to a man's chest there is clear, and ends on the first wall, roof or crest in
 * the way; each end point sits at the height of the ground (or the roof, or the water) under it. Kept for half a second.
 */
const _coneCache = new Map();
function coneEdge(x, z, y0, face, arc, R) {
  const key = [x, z, y0, face, arc, R].map(v => v.toFixed(2)).join(',') + ',' + Math.floor(performance.now() / 500);
  const had = _coneCache.get(key); if (had) return had;
  if (_coneCache.size > 64) _coneCache.clear();
  const ey = y0 + tune.cone_eye, out = [];
  const lay = (px, pz) => { const h = hAt(px, pz); return { x: px, z: pz, y: h < 99 ? Math.max(h, waterLevelAt(px, pz)) : world.WL }; };
  for (let k = 0; k <= 24; k++) {
    const a = face - arc / 2 + arc * k / 24, sx = Math.sin(a), sz = Math.cos(a);
    let end = lay(x + sx * R, z + sz * R);
    for (let r = tune.cone_step; r <= R; r += tune.cone_step) {
      const q = lay(x + sx * r, z + sz * r);
      if (!lineClear(x, ey, z, q.x, q.y + 1.2, q.z)) { end = q; break; }
    }
    out.push(end);
  }
  _coneCache.set(key, out); return out;
}
/**
 * A cone from (x,z) along face, arc wide and R long, at height y0 at its tip (hud canvas): its edge on the ground and
 * roofs where the sight ends, or, flat (iteration 130, while it is being dragged), every point at the tip's height, so
 * the cone lies on the very plane the mouse moves on and its middle runs under the cursor.
 */
function drawCone(x, z, y0, face, arc, R, col, alpha, flat) {
  const p0 = toScreen(x, y0 + 0.3, z); if (!p0.on) return;
  const pts = [];
  for (const q of coneEdge(x, z, y0, face, arc, R)) { const p = toScreen(q.x, (flat ? y0 : q.y) + 0.3, q.z); if (p.on) pts.push(p); } // iteration 129: the edge where the sight ends
  if (pts.length < 2) return;
  ctx.save(); ctx.globalAlpha = alpha; ctx.fillStyle = col; ctx.strokeStyle = col; ctx.lineWidth = 1.5;
  ctx.beginPath(); ctx.moveTo(p0.x, p0.y); for (const p of pts) ctx.lineTo(p.x, p.y); ctx.closePath(); ctx.fill();
  ctx.globalAlpha = Math.min(1, alpha * 4); ctx.setLineDash([6, 5]); ctx.stroke(); ctx.restore();
}
/**
 * The building whose box the screen ray at (mx,my) enters first (windows, doors and gaps in its walls count: the whole
 * silhouette is the building), and how far along the ray; null with none. Ruins do not count.
 */
function bldUnderRay(mx, my) {
  const { o, d } = screenRay(mx, my); let best = null;
  for (const b of world.buildings) {
    if (b.ruined) continue;
    let t0 = 0, t1 = 1e9;
    for (const [oo, dd, lo, hi] of [[o.x, d.x, b.x0, b.x0 + b.w], [o.y, d.y, b.g, b.g + b.h + tune.bld_roof], [o.z, d.z, b.z0, b.z0 + b.d]]) {
      if (Math.abs(dd) < 1e-9) { if (oo < lo || oo > hi) { t0 = 1e9; break; } continue; }
      let a = (lo - oo) / dd, c = (hi - oo) / dd; if (a > c) [a, c] = [c, a];
      t0 = Math.max(t0, a); t1 = Math.min(t1, c); if (t0 > t1) break;
    }
    if (t0 <= t1 && t0 < 1e9 && (!best || t0 < best.t)) best = { b, t: t0 };
  }
  return best;
}
/**
 * Where an order pressed at the screen point (mx,my) lands (iteration 131, the director: "il cono e la freccia vengono
 * disegnati in base a dove si clicca sull'edificio, non dalla miglior posizione di tiro"; "situazioni concitate in cui
 * il giocatore non clicca esattamente"). Read once, at the press, and never again during the drag. With infantry
 * chosen, anywhere on a building's silhouette (roof, wall, window, door, or the ground a hand's breadth before it) is
 * that building: the anchor is its middle at the height men fire from inside; otherwise the point under the mouse.
 */
function orderAnchor(mx, my, sel) {
  const p = pickWorld(mx, my); if (!p) return null;
  if (sel.some(sq => alive(sq).some(m => !m.veh))) {
    const h = bldUnderRay(mx, my), { o } = screenRay(mx, my), tp = Math.hypot(p.x - o.x, p.y - o.y, p.z - o.z);
    const hit = buildingAt(p.x, p.z); // the ray stopped on it (a roof's ridge too)
    const b = hit && !hit.ruined ? hit : h && h.t <= tp + tune.bld_snap ? h.b : null;
    if (b) { return { x: b.x0 + b.w / 2, y: b.g + tune.bld_fire_h, z: b.z0 + b.d / 2, b }; }
  }
  return { x: p.x, y: p.y, z: p.z, b: null };
}
/**
 * The middle of building b's side that faces along face, a little outside its wall: where its men fire from on that
 * side. One of four points, so the arrow's start only moves when the arrow swings round to another side.
 */
function bldFacade(b, face) {
  const s = Math.sin(face), c = Math.cos(face), hx = b.w / 2, hz = b.d / 2, cx = b.x0 + hx, cz = b.z0 + hz, out = tune.bld_facade_out;
  return Math.abs(s) * hz > Math.abs(c) * hx ? { x: cx + Math.sign(s) * (hx + out), z: cz } : { x: cx, z: cz + Math.sign(c) * (hz + out) };
}
/** Where order gesture g's arrow and cone start: the side of its building along the bearing, or the point pressed. */
function gestOrigin(g) {
  if (g.b && g.face != null) { const f = bldFacade(g.b, g.face); return { x: f.x, y: g.p.y, z: f.z }; }
  return g.p;
}
/** Where a sector drawn from ground point p starts: the middle of the building there (infantry going in), or p itself. */
function sectorOrigin(p, sel) {
  const b = sel.some(sq => alive(sq).some(m => !m.veh)) ? buildingAt(p.x, p.z) : null;
  return b && !b.ruined ? { x: p.x, z: p.z, y: b.g + b.h, b } : { x: p.x, z: p.z, y: hAt(p.x, p.z), b: null }; // iteration 128: where the button went down, never the roof's middle
}
/** The cone of the sector being dragged out (g: the order gesture, or the open menu's). */
function drawDragCone(g) {
  const sel = selectedSquads().filter(inRadio); if (!sel.length || g.face == null) return;
  const R = Math.max(...sel.map(squadReach)), arc = Math.max(...sel.map(sectorArc));
  const o = gestOrigin(g); drawCone(o.x, o.z, o.y, g.face, arc, R, sqColor(sel[0]), 0.22, true); // iteration 131: from the firing spot (a building: its side along the arrow), flat on the mouse's plane; 129: the squad's colour
}
/** The sectors the chosen squads hold, faint (command mode). */
function drawSectors() {
  for (const sq of state.squads) {
    const w = sq.order && sq.order.watch; if (!sq.selected || !w || !alive(sq).length) continue;
    drawCone(w.x, w.z, hAt(w.x, w.z), w.face, w.arc, squadReach(sq), sq.order.area ? '#9fd8ff' : sqColor(sq), tune.sector_alpha); // iteration 128: the only sector drawn, so readable
    const A = sq.order.area; if (A) { const p = toScreen(A.x, A.y + 0.4, A.z); if (p.on) { ctx.strokeStyle = '#9fd8ff'; ctx.lineWidth = 2; ctx.setLineDash([4, 4]); ctx.beginPath(); ctx.arc(p.x, p.y, 14, 0, 6.3); ctx.stroke(); ctx.setLineDash([]); } }
  }
}
/** True when a dragged sector should ask (machine gunners chosen, on open ground, not on the tank or a building). */
function sectorMenuFor(g) {
  const sel = selectedSquads(); if (!sel.some(sq => inRadio(sq) && alive(sq).some(m => m.kind === 'mg' || m.kind === 'hmg' || m.kind === 'jeepmg' || (UT[m.kind] && UT[m.kind].w === 'mg')))) return false;
  const tk = state.tank, fu = g.fu; if (Math.hypot(g.p.x - tk.x, g.p.z - tk.z) < tk.rad + 0.9 || fu === tk || (fu && seatsOf(fu) > 0 && !(fu.squad && fu.squad.selected))) return false; // iteration 122: our soldiers near the click do not stop it
  return !buildingAt(g.p.x, g.p.z);
}
/** The menu after a dragged sector for machine gunners: hold it, or put suppression fire on it. */
function sectorItems(g, sel) {
  const p = g.p, f = g.face, tip = g.tip;
  return [
    { key: '1', label: 'Presidia il settore', col: '#b9f59a', desc: DESC.sector(), act: () => issueOrder(null, false, p, f, null) },
    { key: '2', label: 'Soppressione sul settore', col: '#9fd8ff', desc: DESC.areaSupp(), act: () => { let any = false; for (const sq of sel) { if (inRadio(sq)) any = orderSuppArea(sq, p, tip, f) || any; else say(sq.name, 'Fuori portata radio: non vi sentiamo.', '#e0a070'); } if (any) sfx('radio'); } },
  ];
}
