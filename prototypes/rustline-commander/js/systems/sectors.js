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
  tracer(mx, my, mz, sh.x, sh.y, sh.z, sideCol(m.team)); // iteration 192: the side's colour
  for (const t of state.ents) {
    if (!t.alive || t.team !== 1 || t.veh || (t.x - A.x) ** 2 + (t.z - A.z) ** 2 > tune.supp_area_r ** 2) continue;
    if (!suppressed(t)) floatText(t.x, t.y + 2.4, t.z, 'soppresso', '#9fd8ff');
    t.supT = state.t + tune.suppress_time * modOf(m).sup * (m.nest ? tune.nest_sup : 1);
  }
  sfx(w.snd || 'small', m.x, m.z);
}
on('playStep', dt => areaFireStep(dt));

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
// ---- The sight, painted on the world (iteration 132) -----------------------------------------------------------
// The director: "i coni di tiro ... vorrei fossero tridimensionali e dipinti sulle superfici che toccano". From each eye
// (where the men will stand, at their eye height), rays fan out over the sector's arc; along each, a step at a time,
// what lies above every sightline so far is seen: the ground, a roof, and the face of a wall turned toward the eye.
// Those are painted on the world in the squad's colour, fading with the distance; what lies behind is left bare.

const SIGHT = new Map(); // id -> { mesh, key, t }
/** A HUD frame begins: every painted sight hides until a draw this frame shows it again. */
function sightFrame() { for (const s of SIGHT.values()) s.mesh.visible = false; }
/** The surface at (x,z): the ground, a roof, or the water over a bed. */
function surfAt(x, z) { const h = hAt(x, z); return h < 99 ? Math.max(h, waterLevelAt(x, z)) : world.WL; }
/** The quads (positions, colours with alpha) of what eyes see along face, arc wide, R long, in colour col. */
function sightGeom(eyes, face, arc, R, col) {
  const st = tune.sight_step, cs = tune.sight_cell, grid = new Map(), walls = [];
  for (const e of eyes) {
    const n = Math.min(tune.sight_rays, Math.max(8, Math.ceil(arc * R / cs)));
    for (let i = 0; i < n; i++) {
      const a = face - arc / 2 + arc * i / (n - 1), sx = Math.sin(a), sz = Math.cos(a), wd = Math.max(cs, R * arc / n) * 0.5;
      let top = -1e9, hp = surfAt(e.x, e.z);
      for (let r = st; r <= R; r += st) {
        const px = e.x + sx * r, pz = e.z + sz * r, h = surfAt(px, pz), line = e.y + top * r;
        if (h > hp + 0.6 && h > line) walls.push({ x: px - sx * st * 0.5, z: pz - sz * st * 0.5, lo: Math.max(hp, line), hi: h, a, wd, r }); // a wall's face turned to the eye
        if ((h + 0.2 - e.y) / r >= top) { const gx = Math.floor(px / cs), gz = Math.floor(pz / cs), key = gx + ',' + gz, o = grid.get(key); if (!o || o.r > r) grid.set(key, { x: gx * cs, z: gz * cs, h, r }); }
        top = Math.max(top, (h - e.y) / r); hp = h;
      }
    }
  }
  const C = new THREE.Color(col), P = [], K = [];
  const quad = (v, al) => { for (const q of [0, 1, 2, 0, 2, 3]) { P.push(...v[q]); K.push(C.r, C.g, C.b, al); } };
  const alpha = r => tune.sight_alpha * (1 - 0.65 * Math.min(1, r / R));
  for (const g of grid.values()) { const y = g.h + 0.06; quad([[g.x, y, g.z], [g.x + cs, y, g.z], [g.x + cs, y, g.z + cs], [g.x, y, g.z + cs]], alpha(g.r)); }
  for (const w of walls) { const tx = Math.cos(w.a) * w.wd, tz = -Math.sin(w.a) * w.wd; quad([[w.x - tx, w.lo, w.z - tz], [w.x + tx, w.lo, w.z + tz], [w.x + tx, w.hi, w.z + tz], [w.x - tx, w.hi, w.z - tz]], alpha(w.r) * 1.2); }
  return { P, K };
}
/**
 * Paints (or keeps) sight `id`: what eyes see along face, arc wide, R long, in colour col. Worked out again when the
 * eyes, the bearing or the colour change (at most every sight_redraw seconds) and each second (the world breaks).
 */
function paintSight(id, eyes, face, arc, R, col) {
  if (!R3.ready || !eyes.length || face == null) return;
  let s = SIGHT.get(id);
  if (!s) {
    const mat = new THREE.MeshBasicMaterial({ vertexColors: true, transparent: true, depthWrite: false, side: THREE.DoubleSide, fog: false, polygonOffset: true, polygonOffsetFactor: -2, polygonOffsetUnits: -4 });
    const mesh = new THREE.Mesh(new THREE.BufferGeometry(), mat); mesh.frustumCulled = false; mesh.renderOrder = 2; R3.scene.add(mesh);
    s = { mesh, key: '', t: -1e9 }; SIGHT.set(id, s);
  }
  s.mesh.visible = true;
  const now = performance.now(), key = eyes.map(e => e.x.toFixed(1) + ',' + e.z.toFixed(1) + ',' + e.y.toFixed(1)).join(';') + '|' + face.toFixed(3) + '|' + arc.toFixed(2) + '|' + R.toFixed(0) + '|' + col + '|' + Math.floor(now / 1000);
  if (key === s.key || now - s.t < tune.sight_redraw * 1000) return;
  s.key = key; s.t = now;
  const { P, K } = sightGeom(eyes, face, arc, R, col), g = new THREE.BufferGeometry();
  g.setAttribute('position', new THREE.Float32BufferAttribute(P, 3)); g.setAttribute('color', new THREE.Float32BufferAttribute(K, 4));
  s.mesh.geometry.dispose(); s.mesh.geometry = g;
}
/** Where order gesture g's arrow starts, fixed from the press to the release: the top of its building's roof, or the point pressed. */
function gestPin(g) { return g.b ? { x: g.b.x0 + g.b.w / 2, y: g.b.g + g.b.h, z: g.b.z0 + g.b.d / 2 } : g.p; }
/** Where building b's man at (x,z), y metres up, looks out along face: his window, just outside the wall, at his eye. */
function bldEye(b, x, z, y, face) {
  const s = Math.sin(face), c = Math.cos(face);
  const tx = s > 1e-6 ? (b.x0 + b.w - x) / s : s < -1e-6 ? (b.x0 - x) / s : 1e9, tz = c > 1e-6 ? (b.z0 + b.d - z) / c : c < -1e-6 ? (b.z0 - z) / c : 1e9;
  const t = Math.min(tx, tz) + tune.bld_facade_out; return { x: x + s * t, z: z + c * t, y: b.g + y + tune.eye_h };
}
/** At most four eyes, kept apart (two within 2 m at the same height are one). */
function fewEyes(es) { const out = []; for (const e of es) { if (out.length >= 4) break; if (!out.some(o => Math.hypot(o.x - e.x, o.z - e.z) < 2 && Math.abs(o.y - e.y) < 1)) out.push(e); } return out; }
/**
 * Where the chosen squads' men would look from, for order gesture g (its bearing set): in a building, the places they
 * would take on that side (the floors and the roof their trades want, bldSlotFor), at their windows; on open ground,
 * the cover they would take round the point (coverSpotsAt). Kept on g while the bearing moves less than 3 degrees.
 */
function gestEyes(g, sel) {
  if (g.eyes && g.eyesF != null && Math.abs(angDiff(g.eyesF, g.face)) < 0.05) return g.eyes;
  const ms = sel.filter(inRadio).flatMap(sq => alive(sq)).filter(m => !m.inside && !m.rideOn), inf = ms.filter(m => !m.veh);
  let es = [];
  if (g.b && inf.length) {
    const b = g.b, cx = b.x0 + b.w / 2, cz = b.z0 + b.d / 2, t = { x: cx + Math.sin(g.face) * tune.bld_look * 0.5, z: cz + Math.cos(g.face) * tune.bld_look * 0.5, y: b.g, veh: false };
    const used = new Set(b.occ.filter(o => o.alive && !inf.includes(o) && o.slotP).map(o => placeKey(o.slotP, o.floorY)));
    const pl = inf.map(m => { const p = bldSlotFor(b, m, t, used); used.add(placeKey(p.s, p.y)); return p; }).sort((a, c) => c.y - a.y);
    es = pl.map(p => bldEye(b, p.s.x, p.s.z, p.y, g.face));
  } else if (inf.length) {
    es = coverSpotsAt(g.p.x, g.p.z, inf.length, { x: Math.sin(g.face), z: Math.cos(g.face) }, true).map(c => ({ x: c.x, z: c.z, y: surfAt(c.x, c.z) + tune.eye_h }));
  }
  if (!es.length) es = [{ x: g.p.x, z: g.p.z, y: surfAt(g.p.x, g.p.z) + (inf.length ? tune.eye_h : 2.5) }];
  g.eyes = fewEyes(es); g.eyesF = g.face; return g.eyes;
}
/** The sight of the sector being dragged out (g: the order gesture, or the open menu's), painted on the world. */
function drawDragSight(g) {
  const sel = selectedSquads().filter(inRadio); if (!sel.length || g.face == null) return;
  const R = Math.max(...sel.map(squadReach)), arc = Math.max(...sel.map(sectorArc));
  paintSight('drag', gestEyes(g, sel), g.face, arc, R, sqColor(sel[0]));
}
/** Where squad sq's men look from over its sector w: each at his window or where he stands; with nobody there yet, w's tip. */
function sectorEyes(sq, w) {
  const es = [];
  for (const m of alive(sq)) {
    if (m.inside || m.rideOn) continue;
    if (m.garrison) es.push(bldEye(m.garrison, m.x, m.z, m.floorY || 0, w.face));
    else if (Math.hypot(m.x - w.x, m.z - w.z) < 8) es.push({ x: m.x, z: m.z, y: m.y + (m.veh ? 2.5 : tune.eye_h) });
  }
  es.sort((a, b) => b.y - a.y);
  return es.length ? fewEyes(es) : [{ x: w.x, z: w.z, y: surfAt(w.x, w.z) + tune.eye_h }];
}
/** The sectors the chosen squads hold, painted on the world (command mode). */
function drawSectors() {
  for (const sq of state.squads) {
    const w = sq.order && sq.order.watch; if (!sq.selected || !w || !alive(sq).length) continue;
    paintSight('sq' + sq.id, sectorEyes(sq, w), w.face, w.arc, squadReach(sq), sq.order.area ? '#9fd8ff' : sqColor(sq));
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
