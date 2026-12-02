// PROTOTYPE - NOT FOR PRODUCTION
// Question: guidare il carro, anticipare la torretta lenta e dirigere squadre fragili entro il raggio radio su un terreno che si sbriciola è divertente per un run da 15-20 minuti?
// Date: 2026-11-25
// The 2D layer over the 3D view: HUD, minimap, squad cards, the outpost workshop, title and end screens.
'use strict';

const UI = { buttons: [], map: null, mapT: -9, mapGen: -1 };
const HC = { panel: 'rgba(28,20,16,0.82)', edge: '#8e4b27', text: '#f1e4cc', dim: '#c9b79a', ok: '#9fe3a0', warn: '#ffb070', bad: '#ff7a6a', cyan: '#4fe3e0', gold: '#ffd36a' };

function rrect(x, y, w, h, r, fill, stroke) {
  ctx.beginPath(); ctx.moveTo(x + r, y); ctx.arcTo(x + w, y, x + w, y + h, r); ctx.arcTo(x + w, y + h, x, y + h, r); ctx.arcTo(x, y + h, x, y, r); ctx.arcTo(x, y, x + w, y, r); ctx.closePath();
  if (fill) { ctx.fillStyle = fill; ctx.fill(); } if (stroke) { ctx.strokeStyle = stroke; ctx.lineWidth = 1.5; ctx.stroke(); }
}
function panel(x, y, w, h) { rrect(x, y, w, h, 6, HC.panel, HC.edge); ctx.fillStyle = 'rgba(142,75,39,0.55)'; ctx.fillRect(x + 6, y + 3, w - 12, 2); }
function bar(x, y, w, h, k, col, back) { ctx.fillStyle = back || 'rgba(0,0,0,0.5)'; ctx.fillRect(x, y, w, h); ctx.fillStyle = col; ctx.fillRect(x, y, w * Math.max(0, Math.min(1, k)), h); ctx.strokeStyle = 'rgba(255,255,255,0.25)'; ctx.lineWidth = 1; ctx.strokeRect(x + 0.5, y + 0.5, w - 1, h - 1); }
function wrap(s, maxW, size) {
  ctx.font = `${size}px ${FONT}`; const words = s.split(' '), out = []; let line = '';
  for (const w of words) { const t = line ? line + ' ' + w : w; if (ctx.measureText(t).width > maxW && line) { out.push(line); line = w; } else line = t; }
  if (line) out.push(line); return out;
}
function button(x, y, w, h, label, onClick, opts = {}) {
  const hover = MS.x >= x && MS.x <= x + w && MS.y >= y && MS.y <= y + h;
  rrect(x, y, w, h, 5, opts.active ? 'rgba(86,105,58,0.9)' : opts.off ? 'rgba(50,40,34,0.8)' : hover ? 'rgba(120,70,40,0.95)' : 'rgba(70,46,32,0.92)', opts.active ? '#b6d77a' : HC.edge);
  if (label) text(label, x + w / 2, y + h / 2, opts.size || 16, opts.off ? '#9a8a78' : HC.text);
  UI.buttons.push({ x, y, w, h, onClick });
}
function clickButtons() {
  if (!MS.lp) return;
  for (let i = UI.buttons.length - 1; i >= 0; i--) { const b = UI.buttons[i]; if (MS.x >= b.x && MS.x <= b.x + b.w && MS.y >= b.y && MS.y <= b.y + b.h) { b.onClick(); break; } }
}

// ---- Small drawn icons (no emoji, every one drawn) ------------------------------------------------
/** The card's word for a squad walking its plan: what the leg under way does about firing. */
function legLabel(o) { const p = o.pts && o.pts[o.i]; return p && p.supp && p.supp.alive ? 'Marcia, soppressione' : p && p.fire === 'none' ? 'Marcia, non spara' : 'In marcia'; }
/**
 * A unit's icon (iteration 114, design/vehicle-modules-v2.md: "Squadre"): a square after the NATO symbols, its frame in
 * the squad's colour (frame; col when none), the symbol of the specialisation inside. col: the state, '#a8d870' alive,
 * '#5a3a32' fallen (the symbol greyed and crossed out). Rank ticks: rankPips; health and suppression: the squad cards.
 */
function unitIcon(kind, x, y, s, col, frame) {
  const dead = col === '#5a3a32', h = s / 2, lw = Math.max(1.2, s * 0.09), a = h * 0.6;
  ctx.save(); ctx.translate(x, y);
  ctx.fillStyle = 'rgba(28,26,22,0.92)'; ctx.fillRect(-h, -h, s, s);
  ctx.strokeStyle = dead ? '#5a3a32' : frame || col; ctx.lineWidth = lw; ctx.strokeRect(-h + lw / 2, -h + lw / 2, s - lw, s - lw);
  const ink = dead ? '#6a5a50' : col === '#a8d870' ? '#ece6d6' : col;
  ctx.strokeStyle = ink; ctx.fillStyle = ink; ctx.lineWidth = Math.max(1.3, s * 0.1); ctx.lineCap = 'butt'; ctx.lineJoin = 'miter';
  const line = (...p) => { ctx.beginPath(); ctx.moveTo(p[0], p[1]); for (let k = 2; k < p.length; k += 2) ctx.lineTo(p[k], p[k + 1]); ctx.stroke(); };
  const X = (k = 1, dy = 0) => { line(-a * k, -a * k + dy, a * k, a * k + dy); line(a * k, -a * k + dy, -a * k, a * k + dy); };
  const oval = (rx, ry, dy) => { ctx.beginPath(); ctx.ellipse(0, dy, rx, ry, 0, 0, Math.PI * 2); ctx.stroke(); };
  switch (kind) {
    case 'recruit': ctx.setLineDash([s * 0.13, s * 0.1]); X(); ctx.setLineDash([]); break; // a dashed infantry X: not yet trained
    case 'rifle': X(); break; // infantry
    case 'mg': X(); ctx.fillStyle = 'rgb(28,26,22)'; ctx.fillRect(-a * 0.85, -a * 0.28, a * 1.7, a * 0.56); ctx.strokeRect(-a * 0.85, -a * 0.28, a * 1.7, a * 0.56); break; // infantry with a weapon bar
    case 'sniper': ctx.beginPath(); ctx.arc(0, 0, a * 0.58, 0, Math.PI * 2); ctx.stroke(); line(0, -a, 0, -a * 0.3); line(0, a, 0, a * 0.3); line(-a, 0, -a * 0.3, 0); line(a, 0, a * 0.3, 0); break; // a reticle
    case 'scout': line(-a, a, a, -a); break; // reconnaissance: one diagonal
    case 'medic': ctx.strokeStyle = dead ? ink : '#ff6a5a'; ctx.lineWidth = s * 0.2; line(0, -a, 0, a); line(-a, 0, a, 0); break;
    case 'eng': line(-a, a * 0.55, -a, -a * 0.3, a, -a * 0.3, a, a * 0.55); line(0, -a * 0.3, 0, a * 0.55); break; // the engineers' bridge
    case 'radio': ctx.lineJoin = 'round'; line(a * 0.35, -a, -a * 0.4, a * 0.05, a * 0.35, a * 0.05, -a * 0.35, a); break; // signals: a bolt
    case 'at': ctx.globalAlpha = 0.45; X(); ctx.globalAlpha = 1; line(-a, a, 0, -a, a, a); break; // anti-armour: the inverted V
    case 'ltank': oval(a, a * 0.55, 0); break; // armour: the track's oval
    case 'td': oval(a, a * 0.42, a * 0.35); line(-a * 0.7, a * 0.1, 0, -a, a * 0.7, a * 0.1); break; // armour with the anti-armour V
    case 'htrack': X(0.6, -a * 0.3); oval(a * 0.9, a * 0.3, a * 0.65); break; // mechanised infantry: the X over a track
    case 'jeep': line(0, -a, 0, a * 0.3); ctx.beginPath(); ctx.arc(-a * 0.55, a * 0.7, a * 0.25, 0, Math.PI * 2); ctx.arc(a * 0.55, a * 0.7, a * 0.25, 0, Math.PI * 2); ctx.fill(); break; // motorised: the line on wheels
    default: X();
  }
  if (dead) { ctx.strokeStyle = '#c0392b'; ctx.lineWidth = 2; line(-h + 2, -h + 2, h - 2, h - 2); line(h - 2, -h + 2, -h + 2, h - 2); }
  ctx.restore();
}
/** A soldier's rank as gold ticks over his icon (n 0-3), centred on x, bottom at y. */
function rankPips(x, y, n, s = 1) {
  ctx.fillStyle = '#ffd36a'; const w = 3 * s, g = 1.6 * s, W = n * w + (n - 1) * g;
  for (let k = 0; k < n; k++) ctx.fillRect(x - W / 2 + k * (w + g), y - 2.4 * s, w, 2.4 * s);
}
function gearIcon(x, y, r, col) {
  ctx.save(); ctx.translate(x, y); ctx.fillStyle = col;
  for (let i = 0; i < 8; i++) { ctx.rotate(Math.PI / 4); ctx.fillRect(-r * 0.22, -r, r * 0.44, r * 0.5); }
  ctx.beginPath(); ctx.arc(0, 0, r * 0.68, 0, Math.PI * 2); ctx.fill();
  ctx.fillStyle = '#2a1e18'; ctx.beginPath(); ctx.arc(0, 0, r * 0.28, 0, Math.PI * 2); ctx.fill(); ctx.restore();
}
function tagIcon(x, y, s, col) {
  ctx.save(); ctx.translate(x, y); rrect(-s * 0.6, -s * 0.4, s * 1.2, s * 0.8, s * 0.2, col);
  ctx.fillStyle = '#2a1e18'; ctx.beginPath(); ctx.arc(-s * 0.36, 0, s * 0.1, 0, Math.PI * 2); ctx.fill();
  ctx.fillRect(-s * 0.15, -s * 0.12, s * 0.6, s * 0.08); ctx.fillRect(-s * 0.15, s * 0.06, s * 0.45, s * 0.08); ctx.restore();
}
function partIcon(slot, x, y, s) {
  ctx.save(); ctx.translate(x, y); ctx.scale(s / 24, s / 24); ctx.fillStyle = '#d8c6a4'; ctx.strokeStyle = '#d8c6a4'; ctx.lineWidth = 2;
  if (slot === 'cannon') { ctx.fillRect(-10, -3, 20, 6); ctx.fillRect(6, -5, 5, 10); ctx.fillRect(-12, -6, 6, 12); }
  if (slot === 'tracks') { rrect(-11, -6, 22, 12, 6, null, '#d8c6a4'); for (let i = -7; i <= 7.5; i += 4.6) { ctx.beginPath(); ctx.arc(i, 0, 2.2, 0, Math.PI * 2); ctx.fill(); } }
  if (slot === 'armor') { ctx.beginPath(); ctx.moveTo(-9, -9); ctx.lineTo(9, -9); ctx.lineTo(9, 2); ctx.lineTo(0, 10); ctx.lineTo(-9, 2); ctx.closePath(); ctx.fill(); ctx.fillStyle = '#5b3a28'; ctx.fillRect(-1.5, -6, 3, 10); }
  if (slot === 'radio') { ctx.fillRect(-8, 0, 16, 9); ctx.fillRect(4, -11, 2, 11); for (const r of [4, 7]) { ctx.beginPath(); ctx.arc(5, -11, r, -2.4, -0.7); ctx.stroke(); } }
  if (slot === 'engine') { ctx.fillRect(-9, -6, 14, 12); ctx.fillRect(5, -3, 5, 6); ctx.fillRect(-7, -10, 3, 4); ctx.fillRect(-2, -10, 3, 4); ctx.fillStyle = '#5b3a28'; ctx.fillRect(-6, -3, 8, 2); ctx.fillRect(-6, 1, 8, 2); }
  if (slot === 'turret') { ctx.beginPath(); ctx.arc(0, 2, 8, Math.PI, 0); ctx.fill(); ctx.fillRect(-10, 2, 20, 5); ctx.fillRect(4, -3, 9, 3); }
  if (slot === 'seats') { for (const sx of [-7, 0, 7]) { ctx.fillRect(sx - 2, -9, 4, 4); ctx.fillRect(sx - 3, -4, 6, 7); } ctx.fillRect(-11, 4, 22, 4); }
  if (slot === 'sensor') { ctx.beginPath(); ctx.arc(0, 4, 3, 0, Math.PI * 2); ctx.fill(); for (const r of [6, 10]) { ctx.beginPath(); ctx.arc(0, 4, r, -2.5, -0.6); ctx.stroke(); } ctx.fillRect(-1, 4, 2, 7); }
  if (slot === 'frame') { ctx.strokeRect(-10, -7, 20, 14); ctx.fillRect(-10, -1, 20, 2); ctx.fillRect(-1, -7, 2, 14); for (const [a, b] of [[-10, -7], [10, -7], [-10, 7], [10, 7]]) { ctx.beginPath(); ctx.arc(a, b, 2.2, 0, 6.3); ctx.fill(); } }
  if (slot === 'coax') { ctx.fillRect(-11, -2, 18, 4); ctx.fillRect(-11, -5, 6, 10); for (let i = -3; i <= 5; i += 3) ctx.fillRect(i, -4, 1.5, 8); ctx.fillRect(7, -1, 5, 2); }
  if (slot === 'stab') { ctx.beginPath(); ctx.arc(0, 0, 9, 0, Math.PI * 2); ctx.stroke(); ctx.beginPath(); ctx.ellipse(0, 0, 9, 3.5, 0.5, 0, Math.PI * 2); ctx.stroke(); ctx.beginPath(); ctx.arc(0, 0, 2.5, 0, Math.PI * 2); ctx.fill(); }
  ctx.restore();
}

// ---- Minimap -------------------------------------------------------------------------------------------
function minimapImage() {
  const N = world.N;
  if (!UI.map || UI.map.width !== N) { UI.map = document.createElement('canvas'); UI.map.width = UI.map.height = N; UI.mapGen = -1; }
  if (UI.mapGen !== world.gen || (world.mapDirty && state.t - UI.mapT > 1)) {
    UI.mapT = state.t; UI.mapGen = world.gen; world.mapDirty = false;
    const c = UI.map.getContext('2d'), img = c.createImageData(N, N), d = img.data;
    for (let z = 0; z < N; z++) for (let x = 0; x < N; x++) {
      const h = world.hmap[x + N * z], i = (x + N * z) * 4, wet = world.wcls ? world.wcls[x + N * z] : 0;
      let col;
      if (wet) col = wet === 2 ? 0x3e6470 : 0x6c8f86; // deep water, a ford (js/water.js)
      else { const t = world.vox[vi(x, h - 1, z)]; col = VCOL[t] || 0x888888; }
      const k = wet ? 1 : 0.72 + Math.min(1, h / 22) * 0.45;
      d[i] = Math.min(255, ((col >> 16) & 255) * k); d[i + 1] = Math.min(255, ((col >> 8) & 255) * k); d[i + 2] = Math.min(255, (col & 255) * k); d[i + 3] = 255;
    }
    c.putImageData(img, 0, 0);
  }
  return UI.map;
}
/** Iteration 161 (the director: "un tasto nel gioco che mostra la mappa dall'alto del settore ... e la mappa globale"): the sector seen from above, full size. */
function drawSectorMap() {
  ctx.fillStyle = 'rgba(12,9,7,0.88)'; ctx.fillRect(0, 0, W, H);
  const S = Math.min(H - 110, W - 80), x0 = (W - S) / 2, y0 = 74;
  text('MAPPA DEL SETTORE', W / 2, 28, 26, '#ffcf8a');
  text((state.camp && state.camp.nodes ? 'G: mappa della regione   ·   ' : '') + 'Esc: torna al gioco   ·   il gioco è in pausa', W / 2, 54, 13, HC.dim);
  drawMinimap(x0, y0, S);
}
function drawMinimap(x0, y0, S) {
  const N = world.N, tk = state.tank;
  panel(x0 - 6, y0 - 6, S + 12, S + 12);
  ctx.save();
  ctx.beginPath(); ctx.rect(x0, y0, S, S); ctx.clip();
  ctx.fillStyle = '#2a1e18'; ctx.fillRect(x0, y0, S, S);
  const vy = cam.vyaw ?? cam.yaw, fx = -Math.sin(vy), fz = -Math.cos(vy), rx = -fz, rz = fx; // camera forward and right on the ground (the view's real bearing)
  const k = S / (N * 1.05);
  ctx.translate(x0 + S / 2, y0 + S / 2);
  ctx.transform(rx * k, -fx * k, rz * k, -fz * k, 0, 0);
  ctx.translate(-N / 2, -N / 2);
  ctx.imageSmoothingEnabled = false;
  ctx.drawImage(minimapImage(), 0, 0);
  // the fog of war: what nobody sees now is dark
  if (tune.fog && world.vis) {
    const G = world.visG;
    if (!UI.fogC || UI.fogC.width !== G) { UI.fogC = document.createElement('canvas'); UI.fogC.width = UI.fogC.height = G; UI.fogN = -1; }
    if (UI.fogN !== world.visN) {
      UI.fogN = world.visN; const c2 = UI.fogC.getContext('2d'), im = c2.createImageData(G, G);
      const X = world.exp && world.exp.length === G * G ? world.exp : null;
      // iteration 154 (the director: "come un qualsiasi RTS tipo Warcraft 3"): the unknown solid black, the known but
      // unseen under a grey veil
      for (let i = 0; i < G * G; i++) {
        const e = X ? X[i] : 0, u = 1 - e, vis = world.vis[i], d = im.data, o = i * 4;
        d[o] = d[o + 1] = Math.round(e * 70); d[o + 2] = Math.round(e * 76);
        d[o + 3] = Math.round(u * 255 + e * (1 - vis) * 150);
      }
      c2.putImageData(im, 0, 0);
    }
    ctx.imageSmoothingEnabled = true; ctx.drawImage(UI.fogC, 0, 0, G * 2, G * 2); ctx.imageSmoothingEnabled = false;
  }
  const sites = world.sites;
  const flagMark = (sx, sz, col, s2) => { ctx.fillStyle = '#1d1b1a'; ctx.fillRect(sx - s2 - 1, sz - s2 - 1, s2 * 2 + 2, s2 * 2 + 2); ctx.fillStyle = col; ctx.fillRect(sx - s2, sz - s2, s2 * 2, s2 * 2); };
  for (const o of [sites.start, ...sites.outposts]) { flagMark(o.x, o.z, '#7fc85a', 4); ctx.fillStyle = '#1d1b1a'; ctx.fillRect(o.x - 1, o.z - 2.5, 2, 5); ctx.fillRect(o.x - 2.5, o.z - 1, 5, 2); }
  for (const c of sites.camps) if (explored(c.x, c.z) || state.campsKnown || c.spotted) flagMark(c.x, c.z, c.cleared ? '#8a8378' : '#d0402e', 4); // camps show once found
  const f = sites.fortress;
  if (f.kind === 'exit') { ctx.strokeStyle = '#ffd36a'; ctx.lineWidth = 2.4 / k; ctx.strokeRect(f.x - 7, f.z - 7, 14, 14); ctx.fillStyle = '#ffd36a'; ctx.fillRect(f.x - 3, f.z - 3, 6, 6); }
  else { flagMark(f.x, f.z, '#d0402e', 7); ctx.fillStyle = '#1d1b1a'; for (let i = -6; i <= 4; i += 4) ctx.fillRect(f.x + i, f.z - 7, 2, 3); }
  if (typeof minimapMarks === 'function') minimapMarks(k);
  if (typeof intelMinimap === 'function') intelMinimap(k);
  if (typeof callFireMinimap === 'function') callFireMinimap(k); // iteration 153: who a pinned squad asked fire on (js/systems/recon.js) // iteration 148-152: what was heard, the overlooks, caches, mines, the trail (js/systems/intel.js)
  minimapBlips(k);
  ctx.strokeStyle = 'rgba(79,227,224,0.85)'; ctx.lineWidth = 1.2 / k; ctx.setLineDash([3 / k, 2 / k]);
  ctx.beginPath(); ctx.arc(tk.x, tk.z, tankStats().radio, 0, Math.PI * 2); ctx.stroke();
  for (const o of relays()) { ctx.beginPath(); ctx.arc(o.x, o.z, tune.radio_op_range, 0, Math.PI * 2); ctx.stroke(); } // linked radio operators
  ctx.setLineDash([]);
  // the player's view: the screen's corners carried down to the ground
  if (R3.ready && R3.camera) {
    const pts = [[0, 0], [W, 0], [W, H], [0, H]].map(([sx, sy]) => { const { o, d } = screenRay(sx, sy); const t = d.y < -0.02 ? Math.min(600, (cam.y - o.y) / d.y) : 600; return { x: o.x + d.x * t, z: o.z + d.z * t }; });
    ctx.fillStyle = 'rgba(255,240,200,0.10)'; ctx.strokeStyle = 'rgba(255,240,200,0.9)'; ctx.lineWidth = 1.3 / k;
    ctx.beginPath(); pts.forEach((p, i) => i ? ctx.lineTo(p.x, p.z) : ctx.moveTo(p.x, p.z)); ctx.closePath(); ctx.fill(); ctx.stroke();
  }
  for (const e of state.ents) {
    if (!e.alive || e.kind === 'tank') continue;
    if (e.team === 1 && hiddenFoe(e)) continue; // the fog of war
    ctx.fillStyle = e.team ? '#ff5a40' : e.squad ? sqColor(e.squad) : '#c8f07a';
    const s = e.veh ? 2.6 : 1.6; ctx.fillRect(e.x - s / 2, e.z - s / 2, s, s);
  }
  ctx.save(); ctx.translate(tk.x, tk.z); ctx.rotate(-tk.heading);
  ctx.fillStyle = HC.cyan; ctx.strokeStyle = '#0c1a1a'; ctx.lineWidth = 0.8;
  ctx.beginPath(); ctx.moveTo(0, 6); ctx.lineTo(4, -4); ctx.lineTo(0, -2); ctx.lineTo(-4, -4); ctx.closePath(); ctx.fill(); ctx.stroke();
  ctx.restore();
  ctx.restore();
  // each squad's number where it stands (upright, outside the map's rotation)
  const toMini = (x, z) => { const X = x - N / 2, Z = z - N / 2; return { x: x0 + S / 2 + rx * k * X + rz * k * Z, y: y0 + S / 2 - fx * k * X - fz * k * Z }; };
  state.squads.forEach((sq, i) => {
    const ms = alive(sq).filter(m => !m.inside); if (!ms.length) return;
    let ax = 0, az = 0; for (const m of ms) { ax += m.x; az += m.z; } const p = toMini(ax / ms.length, az / ms.length);
    if (p.x < x0 || p.y < y0 || p.x > x0 + S || p.y > y0 + S) return;
    const col = sqColor(sq);
    rrect(p.x - 7, p.y - 16, 14, 13, 3, sq.selected ? col : 'rgba(20,24,20,0.85)', col);
    text(String(i + 1), p.x, p.y - 9, 10, sq.selected ? '#101010' : col);
  });
}
function objective() {
  const tk = state.tank, s = world.sites;
  const camps = s.camps.filter(c => !c.cleared);
  let best = null, bd = 1e9;
  for (const c of camps) { const d = Math.hypot(c.x - tk.x, c.z - tk.z); if (d < bd) { bd = d; best = c; } }
  if (!best) { best = s.fortress; bd = Math.hypot(best.x - tk.x, best.z - tk.z); }
  return { site: best, d: bd, left: camps.length };
}

// ---- The play HUD ------------------------------------------------------------------------------------------
/** Rank chevrons (1 to 3) centred at (x,y). */
function chevrons(x, y, n, s = 1) {
  ctx.save(); ctx.strokeStyle = '#ffd36a'; ctx.lineWidth = 1.6 * s; ctx.lineCap = 'round';
  for (let k = 0; k < n; k++) { const yy = y - k * 3.4 * s; ctx.beginPath(); ctx.moveTo(x - 4 * s, yy); ctx.lineTo(x, yy - 2.6 * s); ctx.lineTo(x + 4 * s, yy); ctx.stroke(); }
  ctx.restore();
}
/** The enemy squad leader's mark: a small gold star with a dark edge (iteration 127). */
function leaderMark(x, y) {
  ctx.save(); ctx.beginPath();
  for (let i = 0; i < 10; i++) { const a = -Math.PI / 2 + i * Math.PI / 5, r = i % 2 ? 2.6 : 6; ctx.lineTo(x + Math.cos(a) * r, y + Math.sin(a) * r); }
  ctx.closePath(); ctx.fillStyle = '#ffd36a'; ctx.strokeStyle = 'rgba(30,20,10,0.85)'; ctx.lineWidth = 1.5; ctx.stroke(); ctx.fill(); ctx.restore();
}
function drawHUD() {
  sightFrame(); // iteration 132: the painted sights show only while drawn (sectors.js)
  const tk = state.tank, S = tankStats(), cmd = ordersOn(), tp = state.tpause; // iteration 182: the radio held counts as giving orders
  try { // iteration 196: the marks over the world; if one of them fails, the panels below still draw (index.html reportError)
  drawCampCapture(); // iteration 119: the ring and bar of a camp being taken (camps.js)
  // iteration 114: every soldier of ours wears his icon over his head, framed in the squad's colour, with his rank
  for (const e of state.ents) { // iteration 123: an enemy's level over his head, when he is seen (morale.js foeRank)
    if (!e.alive || e.team !== 1 || (!e.rank && !e.leader) || e.veh || e.surr != null || hiddenFoe(e)) continue;
    const p = toScreen(e.x, surfaceY(e.x, e.z) + 0.5 + 1.8 * figScale(e), e.z); if (!p.on) continue; // over his head at the size he is drawn (iteration 188)
    if (e.rank) rankPips(p.x, p.y, e.rank, 0.85);
    if (e.leader) leaderMark(p.x, p.y - 10); // iteration 127: the squad leader (doctrine.js)
  }
  for (const e of state.ents) {
    if (!e.alive || e.team !== 0 || e.veh || e.inside || e.kind === 'tank' || !e.squad) continue;
    const p = toScreen(e.x, surfaceY(e.x, e.z) + 0.7 + 1.8 * figScale(e), e.z); if (!p.on) continue; // over his head at the size he is drawn (iteration 188)
    ctx.globalAlpha = 0.9; unitIcon(e.kind, p.x, p.y, 13, '#a8d870', sqColor(e.squad));
    if (e.rank && e.kind !== 'recruit') rankPips(p.x, p.y - 8.5, e.rank, 0.85);
    if (e.morS === 'broken') text('!', p.x + 10, p.y - 2, 13, '#ff5a4a'); // iteration 117: broken, running to the tank
    else if (e.morS === 'shaken') text('!', p.x + 10, p.y - 2, 11, '#f0a040');
    ctx.globalAlpha = 1;
  }
  bandHud(); // iteration 194: the bands' symbols, their arrows when seen, F3 (bandai.js)
  drawCoverShields(); // iteration 183: the cover each squad (each man, giving orders) has, read from afar
  if (ordersOn()) drawEscortPosts(); // iteration 183: Seguimi's posts round the tank
  // iteration 117: an enemy with his hands up carries a small white flag
  for (const e of state.ents) {
    if (!e.alive || e.surr == null) continue;
    const p = toScreen(e.x, surfaceY(e.x, e.z) + 2.4, e.z); if (!p.on) continue;
    ctx.strokeStyle = '#d8d0c0'; ctx.lineWidth = 1.5; ctx.beginPath(); ctx.moveTo(p.x, p.y + 6); ctx.lineTo(p.x, p.y - 10); ctx.stroke();
    ctx.fillStyle = '#ffffff'; ctx.fillRect(p.x, p.y - 10, 10, 6);
  }
  // buildings held by soldiers: a badge over the roof with how many are inside
  for (const b of world.buildings) {
    if (!b.occ.length) continue;
    const mine = b.occ[0].team === 0, p = toScreen(b.x0 + b.w / 2, b.g + b.h + 1.5, b.z0 + b.d / 2); if (!p.on) continue;
    const lab = b.occ.length + '/' + b.cap;
    rrect(p.x - 22, p.y - 11, 44, 22, 5, 'rgba(10,14,12,0.85)', mine ? '#7fe35a' : '#e05a4a');
    for (let k = 0; k < 3; k++) { ctx.fillStyle = mine ? '#b9f59a' : '#f0a090'; ctx.fillRect(p.x - 16 + k * 4, p.y - 4 - k * 2, 3, 8 + k * 2); }
    text(lab, p.x + 8, p.y + 1, 12, mine ? '#b9f59a' : '#f0a090');
  }
  if (tp) { ctx.fillStyle = 'rgba(10,22,34,0.22)'; ctx.fillRect(0, 0, W, H); ctx.strokeStyle = 'rgba(255,210,122,0.55)'; ctx.lineWidth = 4; ctx.strokeRect(2, 2, W - 4, H - 4); }
  if (state.radio) { ctx.strokeStyle = 'rgba(79,227,224,0.5)'; ctx.lineWidth = 3; ctx.strokeRect(2, 2, W - 4, H - 4); } // iteration 182: the radio held
  // iteration 182: the squads waiting for the go; iteration 184 (the director: "la visualizzazione dei comandi dovrebbe
  // essere diversa, magari mutata finché i comandi vengono attivati da V"): their stops greyed and dashed, numbered
  for (const sq of state.squads) {
    const W2 = sq.goWait, ms = W2 && W2.length && alive(sq); if (!ms || !ms.length) continue;
    const lead = ms[0], p = toScreen(lead.x, surfaceY(lead.x, lead.z) + 6.2, lead.z), pts = [toScreen(lead.x, surfaceY(lead.x, lead.z) + 0.3, lead.z)];
    for (const w of W2) pts.push(toScreen(w.pt.x, w.pt.y + 0.3, w.pt.z));
    ctx.save(); ctx.globalAlpha = 0.75; ctx.setLineDash([4, 6]); ctx.lineCap = 'round';
    ctx.strokeStyle = 'rgba(10,10,10,0.6)'; ctx.lineWidth = 4; ctx.beginPath(); pts.forEach((q, k) => q.on && (k ? ctx.lineTo(q.x, q.y) : ctx.moveTo(q.x, q.y))); ctx.stroke();
    ctx.strokeStyle = '#b8b2a6'; ctx.lineWidth = 2; ctx.stroke(); ctx.setLineDash([]);
    pts.slice(1).forEach((q, k) => { if (!q.on) return; ctx.fillStyle = 'rgba(40,38,34,0.9)'; ctx.strokeStyle = '#c8c2b4'; ctx.lineWidth = 1.5; ctx.beginPath(); ctx.moveTo(q.x, q.y - 9); ctx.lineTo(q.x + 9, q.y); ctx.lineTo(q.x, q.y + 9); ctx.lineTo(q.x - 9, q.y); ctx.closePath(); ctx.fill(); ctx.stroke(); text(String(k + 1), q.x, q.y + 1, 10, '#e0dace'); });
    ctx.restore();
    if (p.on) { rrect(p.x - 38, p.y - 9, 76, 18, 5, 'rgba(46,44,40,0.92)', '#c8c2b4'); text('ASPETTA V', p.x, p.y, 11, '#e0dace'); }
  }

  // drawn paths: each selected squad's remaining stops (every squad's in the tactical pause)
  for (const sq of state.squads) {
    const ms = alive(sq), o = sq.order; if (!ms.length || !(sq.selected || tp) || !(cmd || state.gest || state.menu)) continue; // iteration 128: the orders show in command mode only
    let cx = 0, cz = 0, cy = 0; for (const m of ms) { cx += m.x; cz += m.z; cy += m.y; } cx /= ms.length; cz /= ms.length; cy /= ms.length;
    let prev = toScreen(cx, cy + 0.6, cz);
    // (iteration 128: the old flat fan of iteration 70 is gone; the sector is the cone of sectors.js drawSectors, with its reach over the ground)
    ctx.lineWidth = 2; ctx.setLineDash([6, 5]);
    if (o.t === 'move' && !o.done) {
      for (let i = o.i; i < o.pts.length; i++) {
        const p = o.pts[i], q = toScreen(p.x, hAt(p.x, p.z) + 0.6, p.z); if (!q.on || !prev.on) { prev = q; continue; }
        const col = sqColor(sq), sp = p.supp && p.supp.alive ? p.supp : null;
        ctx.strokeStyle = p.fire === 'none' ? '#9a9488' : sp ? '#9fd8ff' : col; ctx.globalAlpha = sq.selected ? 0.95 : 0.5;
        ctx.beginPath(); ctx.moveTo(prev.x, prev.y); ctx.lineTo(q.x, q.y); ctx.stroke();
        // the leg's fire: a thin blue line from its middle to the enemy it suppresses, or 'non spara'
        const mx = (prev.x + q.x) / 2, my = (prev.y + q.y) / 2;
        if (sp) { const s = toScreen(sp.x, sp.y + 1, sp.z); if (s.on) { ctx.save(); ctx.setLineDash([2, 4]); ctx.lineWidth = 1.5; ctx.strokeStyle = '#9fd8ff'; ctx.beginPath(); ctx.moveTo(mx, my); ctx.lineTo(s.x, s.y); ctx.stroke(); ctx.restore(); } text('soppressione', mx, my - 8, 10, '#9fd8ff'); }
        else if (p.fire === 'none') text('non spara', mx, my - 8, 10, '#c8c0b0');
        ctx.setLineDash([]); ctx.fillStyle = col;
        ctx.beginPath(); ctx.moveTo(q.x, q.y - 7); ctx.lineTo(q.x + 7, q.y); ctx.lineTo(q.x, q.y + 7); ctx.lineTo(q.x - 7, q.y); ctx.closePath(); ctx.fill();
        text(String(i - o.i + 1), q.x, q.y - 15, 12, col);
        if (p.face != null) groundArrow(p.x, p.z, p.face, 4.5, p.assault ? '#ff6a4a' : col, 2.5);
        ctx.setLineDash([6, 5]);
        prev = q;
      }
      if (o.final && o.final.alive && prev.on) { // the plan's end: from the last stop, fire on it
        const s = toScreen(o.final.x, o.final.y + 1, o.final.z);
        if (s.on) { ctx.strokeStyle = '#ff6a4a'; ctx.globalAlpha = sq.selected ? 0.95 : 0.5; ctx.beginPath(); ctx.moveTo(prev.x, prev.y); ctx.lineTo(s.x, s.y); ctx.stroke(); ctx.globalAlpha = 1; text('all\'arrivo: fuoco', (prev.x + s.x) / 2, (prev.y + s.y) / 2 - 8, 10, '#ff9a7a'); }
      }
    } else if ((o.t === 'attack' || o.t === 'suppress') && o.target && o.target.alive) {
      const q = toScreen(o.target.x, o.target.y + 1, o.target.z);
      if (q.on && prev.on) { ctx.strokeStyle = o.t === 'suppress' ? '#9fd8ff' : '#ff6a4a'; ctx.globalAlpha = sq.selected ? 0.95 : 0.5; ctx.beginPath(); ctx.moveTo(prev.x, prev.y); ctx.lineTo(q.x, q.y); ctx.stroke(); }
    }
    ctx.setLineDash([]); ctx.globalAlpha = 1;
  }
  if (cmd && !state.gest && !state.menu) drawSectors(); // iteration 121: the chosen squads' sectors (sectors.js)
  if ((cmd || state.gest) && !state.menu) { const pl = !!state.goHeld; if (pl) { ctx.save(); ctx.filter = 'grayscale(1)'; ctx.globalAlpha = 0.6; } drawOrderAids(); if (pl) ctx.restore(); } // iteration 184: V held, the order being laid is a plan: greyed
  // bars over units
  for (const e of state.ents) {
    if (!e.alive || e.kind === 'tank' || e.inside || hiddenFoe(e)) continue;
    if (!(e.selected || e.hp < e.maxhp - 0.5 || (ENEMY[e.kind] && ENEMY[e.kind].bigBar && e.group.alert))) continue;
    const p = toScreen(e.x, e.y + (e.veh ? 3.6 : 2.6), e.z); if (!p.on) continue;
    const big = ENEMY[e.kind] && ENEMY[e.kind].bigBar, w = big ? 80 : e.veh ? 36 : 22;
    bar(p.x - w / 2, p.y, w, big ? 7 : 4, e.hp / e.maxhp, e.team ? '#e0503a' : '#8fd86a');
  }
  if (cmd) for (const sq of state.squads) {
    const m = alive(sq)[0]; if (!m) continue;
    const p = toScreen(m.x, m.y + 3.4, m.z); if (!p.on) continue;
    const heard = inRadio(sq), col = heard ? sqColor(sq) : '#8a7a68';
    rrect(p.x - 9, p.y - 9, 18, 18, 4, sq.selected ? col : 'rgba(16,14,12,0.8)', col);
    text(String(sq.id + 1), p.x, p.y + 1, 12, sq.selected ? '#101010' : col);
  }
  // picked soldiers: a white mark over the head
  if (state.picked) for (const m of state.picked) {
    if (!m.alive || m.inside) continue; const p = toScreen(m.x, m.y + 2.9, m.z); if (!p.on) continue;
    ctx.fillStyle = '#ffffff'; ctx.strokeStyle = '#101010'; ctx.lineWidth = 1;
    ctx.beginPath(); ctx.moveTo(p.x, p.y + 6); ctx.lineTo(p.x - 5, p.y - 1); ctx.lineTo(p.x + 5, p.y - 1); ctx.closePath(); ctx.fill(); ctx.stroke();
  }
  drawBlips3D();
  for (const f of state.floats) { const p = toScreen(f.x, f.y + f.t * 1.5, f.z); if (p.on) { ctx.globalAlpha = Math.max(0, 1 - f.t / 1.6); text(f.s, p.x, p.y, f.size || 16, f.col); ctx.globalAlpha = 1; } }
  } catch (err) { reportError(err); ctxReset(); }
  const hurt = Math.max(0, 1 - (state.t - state.hurtT) * 2.5);
  if (hurt > 0) { const g = ctx.createRadialGradient(W / 2, H / 2, H * 0.3, W / 2, H / 2, H * 0.8); g.addColorStop(0, 'rgba(160,20,10,0)'); g.addColorStop(1, `rgba(160,20,10,${0.45 * hurt})`); ctx.fillStyle = g; ctx.fillRect(0, 0, W, H); }

  // tank panel: integrity, the gun, the scrap; beside it the tank's state, always on show (iteration 195)
  drawArmor(252, 14, tk);
  const nsys = state.systems.length, pb = nsys ? 110 : 88; // pb: the panel's height before the pace row
  panel(14, 14, 230, pb + 18);
  { // the pace (iteration 58): infantry or full speed; Caps Lock switches (iteration 108: Shift is the multiple-target aim)
    const fast = tankFast(), py = 14 + pb + 6;
    text('Andatura', 24, py, 11, HC.dim, 'left');
    rrect(80, py - 8, 78, 16, 4, fast ? 'rgba(90,60,20,0.85)' : 'rgba(40,70,30,0.85)', fast ? '#ffb040' : '#a8d870');
    text(fast ? 'MASSIMA' : 'FANTERIA', 119, py, 10, fast ? '#ffd27a' : '#cfeeb0');
    text('Bloc Maiusc', 234, py, 10, HC.dim, 'right');
  }
  text((driveKind() ? driveName(DRIVE_LIST[DRIVE_PICK]) : HULLS[state.hull || 'apc'].short).toUpperCase(), 24, 29, 12, HC.dim, 'left'); // iteration 143: the vehicle test names the kind driven
  gearIcon(184, 29, 6, HC.gold); text(String(state.scrap), 194, 29, 13, HC.gold, 'left');
  bar(24, 40, 210, 13, tk.hp / tk.maxhp, tk.hp / tk.maxhp > 0.35 ? '#8fd86a' : '#e0503a');
  text(Math.ceil(tk.hp) + ' / ' + Math.round(tk.maxhp), 129, 47, 11, '#10140c');
  bar(24, 58, 210, 13, S.reload > 0 ? 1 - tk.reload / S.reload : 1, tk.reload > 0 ? '#c9a35a' : '#ffe08a');
  const st = tk.reload > 0 && S.wkind !== 'bullet' && S.wkind !== 'flame' && S.wkind !== 'salvo' ? 'RICARICA' : cmd ? S.wname : S.wname + (state.aimP && state.aimP.out ? ' · FUORI GITTATA' : tk.aligned ? ' · IN LINEA' : ' · ALLINEA');
  text(st, 129, 65, 11, '#1a120c');
  // the rounds by type (X changes the loaded one), the coax on the right button
  if (countedGun()) {
    let tx = 24; ctx.font = 'bold 12px ' + FONT;
    for (const k of SHELL_IDS) {
      if (k === 'inc' && !state.ammo.inc && state.shell !== 'inc') continue;
      const s = SHELLS[k].short + ' ' + (state.ammo[k] || 0), on = state.shell === k, tw = ctx.measureText(s).width;
      if (on) rrect(tx - 3, 78, tw + 6, 16, 3, 'rgba(255,224,138,0.18)', '#ffe08a');
      text(s, tx, 86, 12, on ? '#ffe08a' : state.ammo[k] ? HC.text : '#7a6a58', 'left'); tx += tw + 10;
    }
    text('Tab', tx + 2, 86, 11, HC.dim, 'left');
  } else if (HEAVY_KINDS.has(S.wkind)) { // iteration 105: charge, heat, battery or rockets (js/systems/heavyweapons.js)
    const [s, col, f, bc] = heavyHudLine(tk, S) || ['', HC.text, null];
    text(s, 24, 86, 12, col, 'left');
    if (f != null) { ctx.font = 'bold 12px ' + FONT; bar(Math.min(150, 30 + ctx.measureText(s).width), 81, 60, 9, Math.max(0, Math.min(1, f)), bc || col); }
  } else if (S.wkind === 'flame') { // the flamethrower's fuel (iteration 75)
    const f = (state.fuel ?? tune.flamer_fuel) / tune.flamer_fuel; text('Carburante', 24, 86, 12, f > 0.05 ? '#ffb070' : '#ff7a5a', 'left'); bar(96, 81, 80, 9, f, '#ff8a3a');
  } else text('Colpi non contati', 24, 86, 12, '#ffe08a', 'left');
  const ht = tk.heat || 0; // the coax's heat: it locks when full
  text(tk.jammed ? 'COASS. CALDA' : 'Dx coass.', 234, 82, 10, tk.jammed ? '#ff7a5a' : '#8fe0ff', 'right');
  ctx.fillStyle = 'rgba(255,255,255,0.14)'; ctx.fillRect(184, 89, 50, 4);
  ctx.fillStyle = tk.jammed ? '#ff5a3a' : ht > 0.7 ? '#ffb040' : '#8fe0ff'; ctx.fillRect(184, 89, 50 * ht, 4);
  // the advanced systems: key, name, recharge
  state.systems.forEach((id, i) => {
    const S2 = SYSTEMS[id], bx = 24 + i * 42, wait = S2.active ? sysWait(id) : 0;
    rrect(bx, 96, 39, 16, 3, S2.active ? (wait ? 'rgba(60,40,30,0.9)' : 'rgba(30,70,80,0.9)') : 'rgba(40,40,36,0.8)', S2.active ? '#8fe0ff' : '#6a6458');
    if (wait) { ctx.fillStyle = 'rgba(143,224,255,0.35)'; ctx.fillRect(bx, 96, 39 * (1 - wait / S2.cd), 16); }
    const key = S2.active && sysKey(id);
    text((key ? keyName(key) + ' ' : '') + S2.short.slice(0, key ? 4 : 6), bx + 19.5, 104, 9, S2.active ? '#eaf7ff' : '#b8b0a0');
  });
  // mode tag
  if (tp) {
    rrect(W / 2 - 170, 10, 340, 26, 6, 'rgba(70,52,16,0.94)', '#ffd27a');
    text('PAUSA TATTICA · ordini · WASD vista · Spazio riprende', W / 2, 23, 13, '#ffd27a');
  } else if (state.radio) { // iteration 182
    rrect(W / 2 - 230, 10, 460, 26, 6, 'rgba(18,56,58,0.92)', HC.cyan);
    text('RADIO · tempo ' + Math.round(tune.radio_slow * 100) + '% · F+1-' + maxSquads() + ' squadra · V tenuto: al mio via · Backspace: alt', W / 2, 23, 13, '#bff6f4');
  } else {
    rrect(W / 2 - 140, 10, 280, 26, 6, cmd ? 'rgba(18,56,58,0.88)' : 'rgba(60,40,22,0.88)', cmd ? HC.cyan : '#d9a35a');
    text(tune.radio_hold ? 'CARRO · F tenuto: radio · Spazio: pausa' : 'CARRO · Spazio: comando e ordini', W / 2, 23, 13, '#ffd9a0');
  }
  drawGallery(); // iteration 193: the shooting gallery (js/content/base/gallery.js)
  drawDriveTag(); // iteration 143: the vehicle test's vehicle and keys (js/content/base/drivetest.js)

  // minimap and objective
  const MSZ = 180; drawMinimap(W - MSZ - 20, 20, MSZ);
  const ob = objective();
  text(state.mission ? missionLine() : ob.site.name + ' · ' + Math.round(ob.d) + ' m', W - MSZ / 2 - 20, MSZ + 40, 12, HC.dim);
  // iteration 188 (the director: "voglio testare la crescita con lo zoom, aggiungi un selettore in gioco"): under the
  // minimap, a click steps the figures' growth with the zoom (fig_scale_far) (squads.js cycleFigFar); its click is read in cardInput
  { const fz = tune.fig_scale_far, on = fz > 1.001, lab = 'Figure con lo zoom: ' + (on ? 'fino a ' + (tune.fig_scale * fz).toFixed(2).replace('.', ',') + 'x' : 'fisse ' + tune.fig_scale.toFixed(1).replace('.', ',') + 'x');
    UI.figBtn = { x: W - MSZ - 20, y: MSZ + 52, w: MSZ, h: 20 }; rrect(UI.figBtn.x, UI.figBtn.y, MSZ, 20, 4, 'rgba(24,18,14,0.8)', on ? '#b6d77a' : HC.edge);
    text(lab + ' ▸', UI.figBtn.x + MSZ / 2, UI.figBtn.y + 10, 11, on ? '#b6d77a' : HC.text); }

  // squad cards
  let y = (nsys ? 134 : 112) + 18; UI.cards = []; // below the tank panel and its pace row
  const dragging = state.dragSoldier && state.dragSoldier.moved ? state.dragSoldier : null;
  if (state.squads.length) { // iteration 121: the formation of the squads following the tank (click: the next one)
    const tf = tankForm(), lab = 'Col carro: ' + tankFormName(tf); ctx.font = `bold 11px ${FONT}`; const fw = ctx.measureText(lab).width + 20;
    UI.formBtn = { x: 14, y, w: fw, h: 18 }; rrect(14, y, fw, 18, 4, 'rgba(24,18,14,0.8)', tf.col); text(lab + ' ▸', 24, y + 9, 11, tf.col, 'left'); y += 24;
  } else UI.formBtn = null;
  state.squads.forEach((sq, i) => {
    squadMod(sq);
    const heard = inRadio(sq), ms = alive(sq), h = (sq.traits && sq.traits.length) ? 64 : 52, col = sqColor(sq), ps = postureOf(sq), card = { sq, x: 14, y, w: 230, h, icons: [] };
    const over = dragging && cardAt(MS.x, MS.y) && cardAt(MS.x, MS.y).sq === sq && sq !== dragging.m.squad;
    rrect(14, y, 230, h, 6, over ? 'rgba(60,70,50,0.95)' : sq.selected ? 'rgba(32,36,32,0.92)' : 'rgba(24,18,14,0.72)', sq.selected || over ? col : 'rgba(142,75,39,0.55)');
    ctx.fillStyle = col; ctx.fillRect(15, y + 4, 4, h - 8);
    text(String(i + 1), 29, y + 14, 13, heard ? col : '#8a7a68');
    const renaming = state.rename && state.rename.sq === sq;
    const nm = renaming ? state.rename.text + (Math.floor(performance.now() / 400) % 2 ? '|' : ' ') : sq.name;
    ctx.font = `bold 13px ${FONT}`; const nw = Math.min(120, ctx.measureText(nm).width);
    if (renaming) rrect(39, y + 4, Math.max(90, nw + 12), 19, 3, 'rgba(0,0,0,0.55)', col);
    text(nm, 44, y + 14, 13, ms.length ? HC.text : '#8a7a68', 'left');
    card.edit = { x: 46 + nw, y: y + 4, w: 18, h: 19 }; if (!renaming) text('✎', 55 + nw, y + 14, 12, HC.dim);
    // the posture (click: the next; iteration 115)
    ctx.font = `bold 10px ${FONT}`; const pw = ctx.measureText(ps.short).width + 12, gt = gaitOf(sq);
    card.post = { x: 238 - pw, y: y + 5, w: pw, h: 17 };
    rrect(card.post.x, card.post.y, pw, 17, 4, 'rgba(0,0,0,0.45)', ps.col); text(ps.short, card.post.x + pw / 2, y + 14, 10, ps.col);
    if (ms.some(m => !m.veh)) { const gs = gt.short, gw = ctx.measureText(gs).width + 10; rrect(card.post.x - gw - 4, y + 5, gw, 17, 4, 'rgba(0,0,0,0.3)', null); text(gs, card.post.x - gw / 2 - 4, y + 14, 10, gt.col); } // iteration 121: the gait, run or stealth
    card.form = null; // iteration 115: the formation and the gait are in the posture

    sq.slots.forEach((k, j) => {
      const m = sq.members[j], ix = 32 + j * 25, iy = y + 36, pk = !!(m && state.picked && state.picked.has(m));
      if (pk) rrect(ix - 10, iy - 11, 20, 22, 3, 'rgba(255,255,255,0.22)', '#ffffff');
      const lifted = dragging && m && (dragging.m === m || (pk && state.picked.has(dragging.m)));
      unitIcon(k, ix, iy, 20, lifted ? 'rgba(168,216,112,0.25)' : m && m.alive ? '#a8d870' : '#5a3a32', col);
      if (m && m.alive && suppressed(m)) { ctx.fillStyle = pinned(m) ? 'rgba(255,90,60,0.4)' : 'rgba(240,192,64,0.3)'; ctx.fillRect(ix - 10, iy - 10, 20, 20); } // iteration 114: pinned down
      if (m && m.alive) { const f = Math.max(0, m.hp / m.maxhp); ctx.fillStyle = 'rgba(0,0,0,0.6)'; ctx.fillRect(ix - 13.5, iy - 10, 3, 20); ctx.fillStyle = f > 0.6 ? '#7bd36a' : f > 0.3 ? '#f0c040' : '#e0503a'; ctx.fillRect(ix - 13.5, iy + 10 - 20 * f, 3, 20 * f); } // health
      if (m && m.alive && m.rank && m.kind !== 'recruit') rankPips(ix, iy - 11.5, m.rank, 0.9);
      if (m && m.alive && m.mor != null && !m.veh) { // iteration 117: morale, a thin bar at the right, blue, amber when shaken, red broken
        const f = Math.max(0, m.mor / 100); ctx.fillStyle = 'rgba(0,0,0,0.6)'; ctx.fillRect(ix + 10, iy - 10, 2, 20);
        ctx.fillStyle = m.morS === 'broken' ? '#ff5a4a' : m.morS === 'shaken' ? '#f0a040' : '#6ab0ff'; ctx.fillRect(ix + 10, iy + 10 - 20 * f, 2, 20 * f);
        if (m.morS === 'broken') { ctx.strokeStyle = 'rgba(255,90,74,' + (0.5 + 0.5 * Math.sin(performance.now() / 120)) + ')'; ctx.lineWidth = 2; ctx.strokeRect(ix - 10, iy - 10, 20, 20); }
      }
      if (m && m.alive && m.kind === 'medic') { const f = Math.max(0, medPower(m)) / tune.medic_power; ctx.fillStyle = 'rgba(0,0,0,0.5)'; ctx.fillRect(ix - 8, iy + 10, 16, 3); ctx.fillStyle = f > 0.3 ? '#7fe07a' : '#e0a050'; ctx.fillRect(ix - 8, iy + 10, 16 * f, 3); } // the medic's bandages
      if (m && m.alive && !m.veh) { const xp = xpProgress(m); if (xp) { ctx.fillStyle = 'rgba(0,0,0,0.5)'; ctx.fillRect(ix - 8, iy + 14, 16, 2); ctx.fillStyle = xp.ready ? '#ffd36a' : '#e0b860'; ctx.fillRect(ix - 8, iy + 14, 16 * xp.f, 2); } } // iteration 69: XP toward the next level
      const job = !!(m && jobOptions(m).length); // jobs.js: a new Job to choose, the gold arrow opens it
      if (job) { const p = 0.6 + 0.4 * Math.sin(performance.now() / 180); ctx.fillStyle = 'rgba(255,211,106,' + p + ')'; ctx.beginPath(); ctx.moveTo(ix + 10, iy - 10); ctx.lineTo(ix + 10, iy - 1); ctx.lineTo(ix + 1, iy - 10); ctx.closePath(); ctx.fill(); } // iteration 114: a gold corner on the icon
      if (m && !m.alive) { // fallen: crossed out till he leaves the card (pruneFallen), fading in the last second
        ctx.globalAlpha = Math.max(0.2, Math.min(1, tune.fallen_show - (state.t - (m.deathT || 0))));
        ctx.strokeStyle = '#ff4a3a'; ctx.lineWidth = 3; ctx.lineCap = 'round';
        ctx.beginPath(); ctx.moveTo(ix - 7, iy - 8); ctx.lineTo(ix + 7, iy + 8); ctx.moveTo(ix + 7, iy - 8); ctx.lineTo(ix - 7, iy + 8); ctx.stroke();
        ctx.globalAlpha = 1; ctx.lineCap = 'butt';
      }
      card.icons.push({ m, x: ix, y: iy, job });
    });
    UI.cards.push(card);
    const riding = ms.length && ms.every(m => m.inside || m.veh) && ms.some(m => m.inside);
    const ord = !ms.length ? 'Persa' : riding ? 'A bordo' : sq.order.t === 'board' ? 'Sale a bordo' : sq.order.t === 'ride' ? (ms.some(m => m.rideOn) && sq.order.done ? 'Sulla jeep' : 'Sale sulla jeep') : sq.order.t === 'garrison' ? 'Entra' : sq.order.t === 'garrisoned' ? 'Nell\'edificio' : sq.order.t === 'follow' ? 'Segue' : sq.order.t === 'recon' ? (sq.order.halt ? 'Contatto' : 'Ricognizione') :sq.order.t === 'escort' ? 'Scorta' : sq.order.watch && sq.order.done ? 'Sorveglia' : sq.order.retreat && !sq.order.done ? 'Ripiega' : sq.order.t === 'attack' ? 'Attacca' : sq.order.t === 'suppress' ? 'Soppressione' : sq.order.t === 'move' ? (sq.order.ambush ? (sq.order.sprung ? 'Agguato: fuoco!' : sq.order.done ? 'In agguato' : 'Si apposta') : sq.order.done ? 'In posizione' : sq.order.pts && sq.order.pts[sq.order.i] && sq.order.pts[sq.order.i].assault ? 'Assalto' : legLabel(sq.order)) : 'Ferma';
    { const nr = ms.reduce((a, m) => a + (seatsOf(m) > 0 ? ridersOf(m).length : 0), 0); if (nr) text(nr + ' a bordo', 238, y + 25, 10, '#4fe3e0', 'right'); } // a jeep's riders
    text(heard ? ord : 'Fuori portata', 238, y + 39, 11, heard ? HC.dim : HC.warn, 'right');
    card.gait = null;
    if (h > 52) { let tx = 24; ctx.font = 'bold 10px ' + FONT; for (const t of sq.traits) { const tw = ctx.measureText(t.name).width; if (tx + tw > 238) break; text(t.name, tx, y + 55, 10, t.bad ? '#e0a070' : '#b6d77a', 'left'); tx += tw + 8; } }
    y += h + 5;
  });
  // dragging a soldier: an empty slot for a new squad, and the soldier under the mouse
  UI.newCard = null;
  if (dragging) {
    if (state.squads.length < maxSquads()) {
      UI.newCard = { x: 14, y, w: 230, h: 34 }; const on = inRect(UI.newCard, MS.x, MS.y);
      rrect(14, y, 230, 34, 6, on ? 'rgba(79,227,224,0.25)' : 'rgba(79,227,224,0.08)', HC.cyan); text('+ nuova squadra', 129, y + 17, 13, HC.cyan);
    }
    const n = state.picked && state.picked.has(dragging.m) ? state.picked.size : 1;
    unitIcon(dragging.m.kind, MS.x + 6, MS.y + 6, 20, '#ffffff'); if (n > 1) text('×' + n, MS.x + 20, MS.y - 6, 12, '#ffffff', 'left');
  }

  drawJobPick(); // jobs.js: a soldier's choice of Job, beside his card
  if (!state.jobPick && !state.dragSoldier) drawXpTip(); // jobs.js: the soldier under the mouse, his Job, level and XP

  // radio log
  const msgs = state.msgs.filter(m => state.t - m.t < 8).slice(-3);
  if (msgs.length) {
    // with the development panel open the log moves left of it
    const bw = state.dev ? Math.min(560, W - 352) : 560, bx0 = state.dev ? Math.max(14, W - 324 - bw) : (W - bw) / 2, by = H - 24 - msgs.length * 22;
    rrect(bx0, by - 12, bw, msgs.length * 22 + 14, 6, 'rgba(20,14,10,0.78)', null);
    msgs.forEach((m, i) => {
      ctx.globalAlpha = Math.max(0.15, Math.min(1, (8 - (state.t - m.t)) / 2));
      ctx.font = `bold 14px ${FONT}`; ctx.textAlign = 'left'; ctx.textBaseline = 'middle'; ctx.fillStyle = m.col;
      const yy = by + 3 + i * 22; ctx.fillText(m.who + ':', bx0 + 12, yy);
      const ww = ctx.measureText(m.who + ': ').width;
      const line = wrap(m.text, bw - 30 - ww, 14)[0];
      text(line + (line.length < m.text.length ? '...' : ''), bx0 + 12 + ww, yy, 14, HC.text, 'left');
      ctx.globalAlpha = 1;
    });
  }
  if (state.canShop) {
    const py = ordersOn() ? H - 226 : H - 200;
    rrect(W / 2 - 200, py, 400, 34, 6, 'rgba(40,70,30,0.92)', '#b6d77a');
    text('Garage - ' + state.canShop.name + '   [E] apri', W / 2, py + 17, 15, '#eaf7d0');
  }
  // controls
  const lines = state.tpause || state.mode === 'cmd' // the radio held: WASD still drives, the driving keys stand
    ? ['WASD vista   Q/E ruota   Rotella zoom   Spazio riprende', '1-' + maxSquads() + ' squadra (Maiusc aggiunge)   \\ tutte   Alt+1-' + maxSquads() + ' sposta i soldati scelti', 'Click sinistro: scegli   trascina: riquadro', 'Click destro: ordine ovvio   trascina: settore di tiro   tieni premuto: menu (1-4)', 'Maiusc + click destro: tappa del percorso   V tenuto: aspetta il via', 'Z seguimi   X cambia postura (squadre scelte, o tutte)']
    : ['WASD: guida   Bloc Maiusc: passo fanteria / massima', 'Mouse: punta   Click: cannone   Destro: coassiale', 'Maiusc tenuto + click: segna bersagli (destro toglie)', 'Tab: proiettile   1-6: sistemi attivi', 'Z seguimi   X cambia postura (tutte le squadre)', 'F tenuto: radio, ordini senza fermarsi (F+1-' + maxSquads() + ' squadra)', 'V tenuto + ordine: al mio via, V da solo: via   Backspace: alt', 'Spazio: modo comando (pausa, ordini)', 'Q/E: ruota camera   Rotella: zoom   K: carro', 'G: mappa del settore, poi della regione'];
  if (state.dev) drawDevPanel();
  else if (!state.help) text('F1 comandi · F2 sviluppo', W - 16, H - 14, 11, 'rgba(201,183,154,0.75)', 'right');
  else {
    ctx.font = '13px ' + FONT; // the panel fits its longest line and grows with the lines
    const pw = Math.max(286, ...lines.map(l => ctx.measureText(l).width + 20)), ph = lines.length * 18 + 14;
    panel(W - pw - 14, H - ph - 14, pw, ph);
    lines.forEach((l, i) => text(l, W - pw - 4, H - ph + 3 + i * 18, 13, HC.dim, 'left'));
  }
  if (state.gallery && GAL.table) drawGalTable(); // iteration 193: the gallery's table over everything (js/content/base/gallery.js)
}
/**
 * Around the gun cross: the main weapon's reload (inner arc, white when ready), the coax's heat (outer arc,
 * yellow to red, blinking when jammed), a faint line to where the gun points now while the turret swings,
 * and "MG fuori portata" by the coax's circle when the mouse is past its range.
 */
function drawGunnerArcs() {
  const tk = state.tank; if (!tk || !tk.alive || !state.aimP) return;
  // iteration 126 (the director chose proposal A, "parentesi"): the centre stays clear to see what is hit; the
  // reload is the left bracket, filling from the bottom up, the coax's heat the right one; both GUN_R from the cross
  const S = tankStats(), R = tune.cursor_bracket_r, span = tune.cursor_bracket_deg * Math.PI / 180, cl = f => Math.max(0, Math.min(1, f));
  const left = (f, col, w) => { if (f <= 0) return; ctx.strokeStyle = col; ctx.lineWidth = w; ctx.beginPath(); ctx.arc(MS.x, MS.y, R, Math.PI - span / 2, Math.PI - span / 2 + span * cl(f), false); ctx.stroke(); };
  const right = (f, col, w) => { if (f <= 0) return; ctx.strokeStyle = col; ctx.lineWidth = w; ctx.beginPath(); ctx.arc(MS.x, MS.y, R, span / 2, span / 2 - span * cl(f), true); ctx.stroke(); };
  ctx.lineCap = 'round'; left(1, 'rgba(20,16,12,0.45)', 5); right(1, 'rgba(20,16,12,0.45)', 5);
  const ready = tk.reload <= 0, fr = ready ? 1 : 1 - tk.reload / Math.max(0.01, S.reload);
  left(fr, ready ? (tk.aligned ? '#ffffff' : '#ffb060') : '#9a9a9a', 3);
  const heat = tk.heat || 0, hot = tk.jammed ? (Math.floor(state.t * 6) % 2 ? '#ff3a2a' : '#7a2a1a') : heat > 0.75 ? '#ff6a3a' : heat > 0.4 ? '#f2b13a' : '#e8d070';
  right(tk.jammed ? 1 : heat, hot, 3); ctx.lineCap = 'butt';
  if (!tk.aligned) { // where the gun points now: the turret still swinging toward the cross
    const a = state.aimP, p = toScreen(a.x, a.y + 0.2, a.z);
    if (p.on && Math.hypot(p.x - MS.x, p.y - MS.y) > 26) { ctx.save(); ctx.strokeStyle = 'rgba(255,176,96,0.55)'; ctx.lineWidth = 1.5; ctx.setLineDash([4, 4]); ctx.beginPath(); ctx.moveTo(MS.x, MS.y); ctx.lineTo(p.x, p.y); ctx.stroke(); ctx.restore(); }
  }
  if (state.aimS && state.aimS.short) { const s = state.aimS, p = toScreen(s.x, s.y + 0.6, s.z); if (p.on) text('MG fuori portata', p.x, p.y - 12, 11, '#d8c8a8'); }
}
/**
 * Iteration 181, the convergence sight (design/vehicle-modules-v2.md, iterazione 181; the studies of War Thunder,
 * World of Tanks, Brigador Killers and Helldivers 2): one intent and one solution. The mouse is a small cross; on the
 * surface the round would meet there is one ring, where the gun would hit now, as big as its scatter. The reload fills
 * an arc round it; while the turret swings a thin line ties the cross to it, and past ret_traverse_deg an arc round the
 * turret shows the swing; when the gun comes on line the ring swells, settles and turns white with a click. A lobbed
 * round shows its arc, a blocked one the red stretch past what is in the way. Over a vehicle the ring shows its faces and
 * what this round would do to the one it hits. Holding the coax dims the gun's ring and shows the coax's own.
 * Everything is projected from the 3D points (view.js surfScreen) and drawn here, so lines keep their width.
 */
const RET = { amber: '#f0a64a', ready: '#f4f7f2', bad: '#ff6b55', grey: '#9a9a9a', cream: '#ffe6a0', dark: 'rgba(15,13,11,0.6)', full: '#8fd18a', part: '#f2c15a' };
function retStroke(pts, col, w, dash, close) {
  if (pts.length < 2) return;
  ctx.beginPath(); pts.forEach((p, i) => i ? ctx.lineTo(p.x, p.y) : ctx.moveTo(p.x, p.y)); if (close) ctx.closePath();
  ctx.setLineDash(dash || []); ctx.strokeStyle = RET.dark; ctx.lineWidth = w + 3; ctx.stroke();
  ctx.strokeStyle = col; ctx.lineWidth = w; ctx.stroke(); ctx.setLineDash([]);
}
function retDot(p, r, col) { ctx.beginPath(); ctx.arc(p.x, p.y, r + 1.2, 0, 6.3); ctx.fillStyle = RET.dark; ctx.fill(); ctx.beginPath(); ctx.arc(p.x, p.y, r, 0, 6.3); ctx.fillStyle = col; ctx.fill(); }
/** A ring of the ground round (x, z) at radius r from bearing a0 to a1 (0 = +z), as screen points. */
function retGroundArc(x, z, r, a0, a1, n, lift) {
  const out = [];
  for (let i = 0; i <= n; i++) { const t = a0 + (a1 - a0) * i / n, px = x + Math.sin(t) * r, pz = z + Math.cos(t) * r, h = hAt(px, pz); const p = toScreen(px, (h < 99 ? Math.max(h, waterLevelAt(px, pz)) : world.WL) + (lift || 0.3), pz); if (p.on) out.push(p); }
  return out;
}
/** The part of a closed ring of screen points that the fraction f covers, from its top point clockwise on screen. */
function retFrom(pts, f) {
  if (pts.length < 3 || f <= 0) return [];
  let top = 0; for (let i = 1; i < pts.length; i++) if (pts[i].y < pts[top].y) top = i;
  const n = pts.length - 1, cw = ((pts[(top + 1) % n].x - pts[top].x) >= 0) ? 1 : -1, out = [];
  for (let k = 0; k <= Math.round(n * Math.min(1, f)); k++) out.push(pts[((top + cw * k) % n + n) % n]);
  return out;
}
/** The small cross at the mouse: where the player wants to fire. */
function retCross() {
  const g0 = tune.ret_cross_gap, g1 = g0 + tune.ret_cross_len;
  for (const [dx, dy] of [[1, 0], [-1, 0], [0, 1], [0, -1]]) {
    ctx.beginPath(); ctx.moveTo(MS.x + dx * g0, MS.y + dy * g0); ctx.lineTo(MS.x + dx * g1, MS.y + dy * g1);
    ctx.strokeStyle = RET.dark; ctx.lineWidth = 4; ctx.stroke(); ctx.strokeStyle = RET.cream; ctx.lineWidth = 1.6; ctx.stroke();
  }
}
/**
 * What the loaded round would do to vehicle e from the gun as it is now (iteration 193, js/armour.js armourOdds): the
 * plate it meets, its effective thickness, the chance it glances off and the chance it gets through. Null for the flamer.
 */
function retRoundOn(e, S, P, tk) {
  if (S.wkind === 'flame') return null;
  let D, cal;
  const range = Math.hypot(e.x - P.x, e.z - P.z);
  if (S.wkind === 'bullet') { D = dmgProfile(S.heavy ? 'heavy' : 'bullet'); cal = S.heavy ? 13 : 8; }
  else { const dt = S.dtype || (SHELLS[state.shell] && SHELLS[state.shell].dtype) || state.shell; D = dmgProfile('shell', { dtype: dt, pen: dt === 'ap' || dt === 'heat' ? S.pen : undefined, range }); cal = calOf({ wpn: state.weapon, kind: 'shell' }); }
  const O = armourOdds(e, D, { x: P.x, y: (tk.y || 0) + 2.4, z: P.z }, cal, null, tk);
  if (O) O.dtype = D.dtype;
  return O;
}
/** A vehicle under the ring: its four faces round it, the one this shot meets lit, and what the round would do there. */
function retFaces(tk, S, c) {
  // the vehicle the round meets: under the ring, or (a flat round) the first one across the gun line on its way there,
  // since the mouse ray over a hull runs on to the ground behind it
  let best = null, bd = 1e9;
  const P0 = tankPivot(tk), lx = c.x - P0.x, lz = c.z - P0.z, L2 = lx * lx + lz * lz || 1, flat = !(state.fireLine && state.fireLine.curved);
  for (const e of state.ents) {
    if (!e.alive || !e.veh || e.team !== 1 || hiddenFoe(e)) continue;
    const d = Math.hypot(e.x - c.x, e.z - c.z);
    if (d < e.rad + 0.8) { if (d - 1e3 < bd) { bd = d - 1e3; best = e; } continue; }
    if (!flat) continue;
    const t = Math.max(0, Math.min(1, ((e.x - P0.x) * lx + (e.z - P0.z) * lz) / L2));
    if (Math.hypot(P0.x + lx * t - e.x, P0.z + lz * t - e.z) < e.rad + 0.2 && t < bd) { bd = t; best = e; }
  }
  if (!best) return;
  const e = best, P = tankPivot(tk), O = retRoundOn(e, S, P, tk), side = O ? O.side : armorSide(e, null, P), res = !O ? null : O.pPen >= 0.8 ? 'full' : O.pPen >= 0.2 ? 'partial' : 'bad';
  const fa = tune.armor_front_arc * Math.PI / 180, ra = tune.armor_rear_arc * Math.PI / 180, r = e.rad + 1.1, h = e.heading, gap = 0.07;
  const faces = [['front', -fa, fa], ['side', fa, Math.PI - ra], ['rear', Math.PI - ra, Math.PI + ra], ['side', Math.PI + ra, Math.PI * 2 - fa]];
  const col = res === 'full' ? RET.full : res === 'partial' ? RET.part : RET.bad;
  const toTank = angDiff(h, Math.atan2(P.x - e.x, P.z - e.z)); // which side faces the tank: the lit one of the two
  for (const [k, a0, a1] of faces) {
    const mid = angDiff(0, (a0 + a1) / 2), lit = k === side && (k !== 'side' || Math.sign(mid) === Math.sign(toTank));
    const pts = retGroundArc(e.x, e.z, r, h + a0 + gap, h + a1 - gap, 16, 0.35);
    if (lit) retStroke(pts, col, 4); else { ctx.globalAlpha = 0.45; retStroke(pts, 'rgba(230,225,214,0.7)', 1.6); ctx.globalAlpha = 1; }
  }
  const p = toScreen(e.x, e.y + 3.4, e.z);
  if (p.on && O) { // iteration 193: the plate, its thickness as the round meets it, and the odds
    const pierce = O.dtype === 'ap' || O.dtype === 'heat', pct = v => Math.round(v * 100) + '%';
    const odds = pierce ? 'perfora ' + pct(O.pPen) + (O.pRic > 0.05 ? ' · rimbalza ' + pct(O.pRic) : '') : O.pPen ? 'perfora' : 'non perfora, graffia';
    text((O.box === 't' ? 'torretta, ' : '') + FACE_NAME[O.face] + ' ' + Math.round(O.mm) + ' mm (' + Math.round(O.eff) + ' effettivi)', p.x, p.y - 16, 13, col, 'center');
    text(odds, p.x, p.y, 14, col, 'center');
  }
}
function drawReticle() {
  const tk = state.tank, r = state.ret;
  if (!tk || !tk.alive || !state.aimP || !r) { retCross(); return; }
  const S = tankStats(), a = state.aimP, fl = state.fireLine, ready = tk.reload <= 0;
  const coax = MS.r && !shiftHeld() && state.mode === 'tank' && !state.menu;
  const col = a.out || r.grey ? RET.grey : r.hit ? RET.bad : tk.aligned && ready ? RET.ready : RET.amber;
  // the click as the gun comes on line, the chime as its round is loaded
  const H = state.retH || (state.retH = { al: true, lockT: -9, rdy: true });
  if (tk.aligned && !H.al && !a.out) { H.lockT = state.t; sfx('lock'); }
  if (ready && !H.rdy) sfx('ready');
  H.al = tk.aligned; H.rdy = ready;
  const snap = Math.max(0, 1 - (state.t - H.lockT) / 0.25) * tune.ret_snap, sc = 1 + snap + (tk.recoil || 0) * 0.12;
  const dim = coax ? tune.ret_coax_dim : 1;
  ctx.save(); ctx.lineCap = 'round'; ctx.lineJoin = 'round'; ctx.globalAlpha = dim;
  // a lobbed round's arc, red past what is in the way, its top marked, its least range round the tank
  if (fl && fl.curved) {
    const end = fl.block >= 0 ? fl.block : 32, A = [], B = [];
    let top = 0; for (let k = 0; k <= 32; k++) { const q = fl.pts[k], p = toScreen(q.x, q.y + 0.05, q.z); if (q.y > fl.pts[top].y) top = k; if (!p.on) continue; (k <= end ? A : B).push(p); }
    if (B.length && A.length) B.unshift(A[A.length - 1]);
    retStroke(A, a.out ? RET.grey : 'rgba(240,166,74,0.85)', 1.5, [3, 5]); if (B.length) retStroke(B, RET.bad, 1.8, [3, 4]);
    const tp = fl.pts[top], pt = toScreen(tp.x, tp.y, tp.z); if (pt.on && top > 0 && top < 32) retDot(pt, 2.6, RET.amber);
    // the least range: only as the mouse comes near it, a stretch of it facing the mouse, stronger the closer
    const m3 = state.mouse3;
    if ((S.minRange || 0) > 0 && m3) {
      const P = tankPivot(tk), dm = Math.hypot(m3.x - P.x, m3.z - P.z), near = 1 - (dm - S.minRange) / (S.minRange * 0.6);
      if (near > 0) {
        const am = Math.atan2(m3.x - P.x, m3.z - P.z), w = 0.8;
        ctx.globalAlpha = dim * Math.min(1, near) * 0.8;
        retStroke(retGroundArc(P.x, P.z, S.minRange, am - w, am + w, 24), dm < S.minRange ? RET.bad : RET.amber, 1.6, [4, 5]);
        ctx.globalAlpha = dim;
      }
    }
  } else if (fl && fl.block >= 0 && fl.block < 32) { // a straight round: only the stretch past what blocks it
    const B = []; for (let k = fl.block; k <= 32; k++) { const q = fl.pts[k], p = toScreen(q.x, q.y + 0.05, q.z); if (p.on) B.push(p); }
    retStroke(B, RET.bad, 1.8, [5, 4]);
  }
  if (r.hit) { const p = toScreen(r.S.c.x, r.S.c.y, r.S.c.z); if (p.on) { retStroke([{ x: p.x - 7, y: p.y - 7 }, { x: p.x + 7, y: p.y + 7 }], RET.bad, 2.4); retStroke([{ x: p.x - 7, y: p.y + 7 }, { x: p.x + 7, y: p.y - 7 }], RET.bad, 2.4); } }
  // the ring: where the gun would hit now, as big as its scatter
  const ring = surfScreen(r.S, r.ra * sc, r.rb * sc, 0.2, 56), on = tk.aligned && ready && !a.out && !r.hit && !r.grey;
  if (on) { ctx.save(); ctx.shadowColor = 'rgba(244,247,242,0.85)'; ctx.shadowBlur = 10; retStroke(ring, col, tune.ret_ring_w + 0.6, null, true); ctx.restore(); }
  else retStroke(ring, col, tune.ret_ring_w, a.out ? [5, 5] : null, true);
  // the reload: an arc round the ring filling clockwise from its top
  if (!ready) { const f = 1 - tk.reload / Math.max(0.01, S.reload), pad = tune.ret_reload_pad; retStroke(retFrom(surfScreen(r.S, r.ra * sc + pad, r.rb * sc + pad, 0.2, 64), f), RET.amber, 3.2); }
  const cp = toScreen(r.S.c.x, r.S.c.y, r.S.c.z); if (cp.on) retDot(cp, 2.2, col);
  // the swing: past ret_traverse_deg an arc round the turret from where it points to where it is going
  const err = tk.aimWant != null ? angDiff(tk.turretYaw, tk.aimWant) : 0;
  if (!tk.aligned && Math.abs(err) > tune.ret_traverse_deg * Math.PI / 180) {
    const P = tankPivot(tk), arc = retGroundArc(P.x, P.z, tune.ret_traverse_r, tk.turretYaw, tk.turretYaw + err, Math.max(6, Math.round(Math.abs(err) * 20)), 0.5);
    retStroke(arc, 'rgba(240,166,74,0.85)', 2.6); if (arc.length) retDot(arc[arc.length - 1], 3.2, RET.cream);
  }
  // the tether from the cross to the ring while the turret turns, fading as they meet
  if (tune.ret_tether && !tk.aligned && cp.on) { const k = Math.min(1, Math.abs(err) / 0.3); ctx.globalAlpha = dim * (0.25 + 0.5 * k); ctx.beginPath(); ctx.moveTo(MS.x, MS.y); ctx.lineTo(cp.x, cp.y); ctx.strokeStyle = RET.amber; ctx.lineWidth = 1.2; ctx.stroke(); }
  ctx.restore();
  if (tune.ret_faces && !coax) retFaces(tk, S, r.S.c);
  // the coax held: its own dashed ring and its heat round it
  if (coax && state.retS) {
    const s = state.retS, heat = tk.heat || 0, cc = tk.jammed ? RET.bad : s.hit ? '#ff9a7a' : s.short ? '#b0a090' : RET.cream;
    ctx.save(); ctx.lineCap = 'round';
    retStroke(surfScreen(s.S, s.r, s.r, 0.25, 40), cc, 1.8, [4, 4], true);
    const hc = tk.jammed ? (Math.floor(state.t * 6) % 2 ? RET.bad : '#7a2a1a') : heat > 0.75 ? RET.bad : heat > 0.45 ? RET.amber : RET.part;
    retStroke(retFrom(surfScreen(s.S, s.r + 0.45, s.r + 0.45, 0.25, 48), tk.jammed ? 1 : heat), hc, 3);
    const p = toScreen(s.S.c.x, s.S.c.y + 0.6, s.S.c.z);
    if (p.on && tk.jammed) text('INCEPPATA', p.x, p.y - 14, 12, RET.bad, 'center'); else if (p.on && s.short) text('MG fuori portata', p.x, p.y - 14, 11, '#d8c8a8', 'center');
    ctx.restore();
  }
  // the gunner's own target when he fires the coax alone (loadout.js tankSystems)
  const ca = state.coaxAuto; if (ca && ca.alive) { const p = toScreen(ca.x, ca.y + 2.3, ca.z); if (p.on) retStroke([{ x: p.x - 6, y: p.y - 5 }, { x: p.x, y: p.y + 1 }, { x: p.x + 6, y: p.y - 5 }], RET.cream, 1.6); }
  retCross();
}
/**
 * The game's own cursor, drawn last so nothing covers it (the order menu opens right under it): the command
 * arrow in command mode or over the menu, the gun's cross while driving.
 */
function drawCursor() {
  const cmd = ordersOn() || !!state.menu;
  if (cmd) {
    if (MS.drag) { ctx.strokeStyle = HC.cyan; ctx.lineWidth = 1.5; ctx.setLineDash([5, 4]); ctx.strokeRect(MS.drag.x, MS.drag.y, MS.x - MS.drag.x, MS.y - MS.drag.y); ctx.setLineDash([]); ctx.fillStyle = 'rgba(79,227,224,0.08)'; ctx.fillRect(MS.drag.x, MS.drag.y, MS.x - MS.drag.x, MS.y - MS.drag.y); }
    const plan = !!state.goHeld; // iteration 184: V held, the orders are planned: the pointer greys and says so
    ctx.fillStyle = plan ? '#c8c2b4' : HC.cyan; ctx.strokeStyle = '#0c1a1a'; ctx.lineWidth = 1.5;
    ctx.beginPath(); ctx.moveTo(MS.x, MS.y); ctx.lineTo(MS.x + 13, MS.y + 5); ctx.lineTo(MS.x + 6, MS.y + 7); ctx.lineTo(MS.x + 4, MS.y + 14); ctx.closePath(); ctx.fill(); ctx.stroke();
    if (plan) { rrect(MS.x + 14, MS.y + 12, 96, 20, 4, 'rgba(46,44,40,0.94)', '#c8c2b4'); text('PIANIFICA · V', MS.x + 62, MS.y + 22, 11, '#e0dace'); }
    if (state.cardDrag && state.cardDrag.moved) { const sq = state.cardDrag.sq; rrect(MS.x + 14, MS.y - 26, 110, 20, 4, 'rgba(10,14,12,0.9)', sqColor(sq)); text((state.squads.indexOf(sq) + 1) + ' ' + sq.name.slice(0, 12) + ' → posto', MS.x + 69, MS.y - 16, 11, sqColor(sq)); }
  } else if (tune.reticle_style >= 1) drawReticle(); // iteration 181: the convergence sight
  else {
    ctx.strokeStyle = '#ffe6a0'; ctx.lineWidth = 2;
    // iteration 126: four short ticks outside a clear centre (cursor_gap), no dot: what is aimed at stays in view
    const g0 = tune.cursor_gap, g1 = g0 + 6; ctx.lineWidth = 1.5;
    for (const [dx, dy] of [[1, 0], [-1, 0], [0, 1], [0, -1]]) { ctx.strokeStyle = 'rgba(20,16,12,0.5)'; ctx.lineWidth = 3; ctx.beginPath(); ctx.moveTo(MS.x + dx * g0, MS.y + dy * g0); ctx.lineTo(MS.x + dx * g1, MS.y + dy * g1); ctx.stroke(); ctx.strokeStyle = '#ffe6a0'; ctx.lineWidth = 1.5; ctx.stroke(); }
    drawGunnerArcs();
  }
}

// The workshop screen and its tabs: js/systems/workshop.js (the frame), modules.js, loadout.js, barracks.js (the tabs)

// ---- Title and end screens ------------------------------------------------------------------------------
/** The achievements: done ones ticked, with the hull each unlocks. */
function drawAchievements(x, y) {
  text('Achievement  (' + ACHIEVEMENTS.filter(a => meta.ach[a.id]).length + ' / ' + ACHIEVEMENTS.length + ')', x, y, 18, '#ffd9a0', 'left');
  ACHIEVEMENTS.forEach((a, i) => {
    const yy = y + 26 + i * 22, done = !!meta.ach[a.id];
    text((done ? '✔ ' : '· ') + a.name, x, yy, 14, done ? HC.ok : HC.text, 'left');
    text(a.desc + (a.unlock ? '  → ' + HULLS[a.unlock].short : ''), x + 170, yy, 12, done ? '#8fa87a' : HC.dim, 'left');
  });
}
function drawTitle() {
  UI.buttons = [];
  const g = ctx.createLinearGradient(0, 0, 0, H); g.addColorStop(0, 'rgba(30,16,10,0.2)'); g.addColorStop(1, 'rgba(30,16,10,0.88)');
  ctx.fillStyle = g; ctx.fillRect(0, 0, W, H);
  rrect(W / 2 - 430, 70, 860, 120, 8, 'rgba(28,20,16,0.7)', null);
  text('RUSTLINE COMMANDER', W / 2, 115, 62, '#ffcf8a');
  text('Un carro, una radio, poche squadre di disperati. La terra bruciata cambia a ogni run.', W / 2, 162, 18, HC.text);
  drawLevelPanel(W / 2 - 470, 220); // the level test (js/content/base/leveltest.js); the keys go to a menu of their own later
  panel(W / 2 + 20, 220, 450, 190);
  drawAchievements(W / 2 + 40, 246);
  drawHullPicker(W / 2 + 20, 420);
  const R = loadRunSave(); // iteration 155: the saved run, if there is one (js/systems/runsave.js)
  if (R) {
    button(W / 2 - 470, H - 190, 450, 44, 'Continua la run  (C)', resumeRun, { size: 20 }); // under the level panel, clear of the hull cards
    text(runSaveLine(R), W / 2 - 245, H - 130, 13, '#e8dcc8');
  }
  else if (oldRunSave()) text('La run salvata è di una versione precedente (la mappa della campagna è cambiata): non si può riprendere.', W / 2 - 245, H - 150, 13, '#c8a888'); // iteration 158
  rrect(W / 2 - 200, H - 100, 400, 50, 8, 'rgba(60,40,22,0.92)', '#d9a35a');
  text(R ? 'Invio: nuova run (sovrascrive quella salvata)' : 'Invio per iniziare', W / 2, H - 75, R ? 17 : 26, '#fff2d8');
  button(W / 2 + 220, H - 96, 200, 42, 'Mappa di test  (T)', goTest, { size: 15 }); // no enemies: driving, orders, cover
  button(W / 2 - 420, H - 96, 200, 42, 'Prova mezzi  (V)', goDriveTest, { size: 15 });
  button(W / 2 - 630, H - 96, 200, 42, 'Poligono  (G)', goGallery, { size: 15 }); // iteration 193: every weapon against every Horde target // iteration 143: drive any vehicle, the raiders' too
  button(W / 2 + 430, H - 96, 190, 42, 'Banco modelli  (F)', goInfantryLab, { size: 15 }); // the Blender soldiers on a test ground, and every model of the game on show (js/content/base/inflab.js)
  text(state.titleMsg || 'Fuggi per 8 settori fino all\'esercito e resisti all\'ultimo assalto dell\'Orda. Nuovi mezzi solo con gli achievement.', W / 2, H - 28, 15, state.titleMsg ? HC.gold : HC.text);
  // development only: wipes achievements and unlocked hulls
  button(W - 170, 16, 150, 32, 'RESET dati', resetMeta, { size: 13 });
}
function drawEnd(win) {
  UI.buttons = [];
  ctx.fillStyle = 'rgba(14,10,8,0.7)'; ctx.fillRect(0, 0, W, H);
  panel(W / 2 - 360, 80, 720, 540);
  text(state.gained || (win ? 'Vittoria' : 'Game over'), W / 2, 130, 44, win ? '#b6f08a' : '#ff9a7a');
  const mins = Math.floor(state.t / 60), secs = Math.floor(state.t % 60);
  const T = (state.carryT || 0) + state.t, mm = Math.floor(T / 60), ss = Math.floor(T % 60);
  const rows = [['Settori giocati', String(state.camp ? state.camp.sector : 1)], ['Campi ripuliti', state.camps], ['Predoni abbattuti', state.kills], ['Rottami in tasca', state.scrap], ['Durata', mm + ' min ' + ss + ' s'], ['Nuovi achievement', (state.newAch || []).length ? state.newAch.join(', ') : 'nessuno']];
  rows.forEach((r, i) => { text(r[0], W / 2 - 300, 186 + i * 28, 18, HC.text, 'left'); text(String(r[1]), W / 2 + 300, 186 + i * 28, i === 5 ? 14 : 18, i === 5 ? HC.gold : HC.text, 'right'); });
  drawAchievements(W / 2 - 300, 370);
  button(W / 2 - 330, 556, 320, 46, 'Nuova run · ' + HULLS[HULL_PICK.id].name + '  (R / Invio)', restartRun, { size: 15 });
  button(W / 2 + 10, 556, 320, 46, 'Menu principale  (Esc)', goTitle, { size: 15 });
}
function drawFiguresLabels(labels) {
  rrect(W / 2 - 220, 14, 440, 40, 6, 'rgba(28,20,16,0.82)', null);
  text('Le figure di Rustline Commander', W / 2, 34, 22, HC.text);
  for (const l of labels) { ctx.font = `14px ${FONT}`; const w = ctx.measureText(l.name).width + 14; rrect(l.x - w / 2, l.y - 12, w, 24, 5, 'rgba(28,20,16,0.85)', null); text(l.name, l.x, l.y, 14, HC.text); }
}

// ---- Order aids: where infantry would take cover, the facing arrow ----------------------------------
/** An arrow lying on the ground from (x,z) along bearing a, len units long. */
/** An arrow on the screen from (ax,ay) to (bx,by) (iteration 130: the dragged bearing, its head under the cursor). */
function screenArrow(ax, ay, bx, by, col, w) {
  const dx = bx - ax, dy = by - ay, L = Math.hypot(dx, dy); if (L < 4) return;
  const ux = dx / L, uy = dy / L, hs = Math.min(16, L * 0.45);
  ctx.save(); ctx.strokeStyle = col; ctx.fillStyle = col; ctx.lineWidth = w || 3; ctx.lineCap = 'round';
  ctx.beginPath(); ctx.moveTo(ax, ay); ctx.lineTo(bx - ux * hs * 0.6, by - uy * hs * 0.6); ctx.stroke();
  ctx.beginPath(); ctx.moveTo(bx, by); ctx.lineTo(bx - ux * hs - uy * hs * 0.55, by - uy * hs + ux * hs * 0.55); ctx.lineTo(bx - ux * hs + uy * hs * 0.55, by - uy * hs - ux * hs * 0.55); ctx.closePath(); ctx.fill();
  ctx.restore();
}
function groundArrow(x, z, a, len, col, w) {
  const y = hAt(x, z) + 0.4, ex = x + Math.sin(a) * len, ez = z + Math.cos(a) * len;
  const p0 = toScreen(x, y, z), p1 = toScreen(ex, hAt(ex, ez) + 0.4, ez); if (!p0.on || !p1.on) return;
  const dx = p1.x - p0.x, dy = p1.y - p0.y, L = Math.hypot(dx, dy) || 1, ux = dx / L, uy = dy / L, hs = Math.min(16, L * 0.45);
  ctx.save(); ctx.strokeStyle = col; ctx.fillStyle = col; ctx.lineWidth = w || 3; ctx.lineCap = 'round';
  ctx.beginPath(); ctx.moveTo(p0.x, p0.y); ctx.lineTo(p1.x - ux * hs * 0.6, p1.y - uy * hs * 0.6); ctx.stroke();
  ctx.beginPath(); ctx.moveTo(p1.x, p1.y); ctx.lineTo(p1.x - ux * hs - uy * hs * 0.55, p1.y - uy * hs + ux * hs * 0.55); ctx.lineTo(p1.x - ux * hs + uy * hs * 0.55, p1.y - uy * hs - ux * hs * 0.55); ctx.closePath(); ctx.fill();
  ctx.restore();
}
/** A small shield on the ground: green for heavy cover, yellow for light. */
function coverPip(x, z, q, alpha) {
  const p = toScreen(x, hAt(x, z) + 0.3, z); if (!p.on) return;
  const col = q === 2 ? '#7fe35a' : '#f2d04a';
  ctx.save(); ctx.globalAlpha = alpha;
  ctx.fillStyle = 'rgba(10,14,8,0.75)'; ctx.beginPath(); ctx.ellipse(p.x, p.y + 2, 10, 5, 0, 0, 6.3); ctx.fill();
  ctx.fillStyle = col; ctx.strokeStyle = '#10140c'; ctx.lineWidth = 1.5;
  ctx.beginPath(); ctx.moveTo(p.x - 6, p.y - 11); ctx.lineTo(p.x + 6, p.y - 11); ctx.lineTo(p.x + 6, p.y - 5); ctx.quadraticCurveTo(p.x + 5, p.y + 1, p.x, p.y + 3); ctx.quadraticCurveTo(p.x - 5, p.y + 1, p.x - 6, p.y - 5); ctx.closePath(); ctx.fill(); ctx.stroke();
  if (q === 2) { ctx.fillStyle = '#10140c'; ctx.fillRect(p.x - 1, p.y - 9, 2, 9); ctx.fillRect(p.x - 4, p.y - 6, 8, 2); }
  ctx.restore();
}
/**
 * The cover map around (x,z), the way the command screen shows it: every cell a soldier can stand on within
 * cover_show metres that gives cover against the threat (from any side when there is none), 1 light or 2 heavy.
 */
function coverMapAt(x, z, threat) {
  const R = tune.cover_show, out = [], x0 = Math.floor(x), z0 = Math.floor(z);
  for (let cz = z0 - R; cz <= z0 + R; cz++) for (let cx = x0 - R; cx <= x0 + R; cx++) {
    const px = cx + 0.5, pz = cz + 0.5, d = Math.hypot(px - x, pz - z);
    if (d > R || !inMap(cx, cz) || !walkable(cx, cz) || shallow(px, pz)) continue;
    const q = coverOfPoint(px, pz, threat);
    if (q) out.push({ cx, cz, q, d });
  }
  return out;
}
/** The cover a soldier standing at (x,z) would have against the threat (or the best from any side). */
function coverOfPoint(x, z, threat) {
  const p = { x, z };
  if (threat) return coverFrom(p, x + threat.x * 10, z + threat.z * 10);
  let q = 0; for (let k = 0; k < 4 && q < 2; k++) q = Math.max(q, coverFrom(p, x + Math.sin(k * 1.57) * 10, z + Math.cos(k * 1.57) * 10));
  return q;
}
/** Tints the cells of a cover map on the ground: green heavy, yellow light, fading away from the mouse. */
function drawCoverMap(map) {
  ctx.save();
  for (const c of map) {
    const h = hAt(c.cx + 0.5, c.cz + 0.5) + 0.05, a = toScreen(c.cx + 0.08, h, c.cz + 0.08), b = toScreen(c.cx + 0.92, h, c.cz + 0.08), d = toScreen(c.cx + 0.92, h, c.cz + 0.92), e = toScreen(c.cx + 0.08, h, c.cz + 0.92);
    if (!a.on || !d.on) continue;
    ctx.globalAlpha = 0.3 + 0.4 * (1 - c.d / tune.cover_show);
    ctx.fillStyle = c.q === 2 ? '#7fe35a' : '#f2d04a';
    ctx.beginPath(); ctx.moveTo(a.x, a.y); ctx.lineTo(b.x, b.y); ctx.lineTo(d.x, d.y); ctx.lineTo(e.x, e.y); ctx.closePath(); ctx.fill();
  }
  ctx.restore();
}
/** A shield on the screen at (x,y): green heavy cover, yellow light, red in the open (a slash across it). */
function shieldIcon(x, y, q) {
  const col = q === 2 ? '#7fe35a' : q === 1 ? '#f2d04a' : '#ff5a4a';
  ctx.save(); ctx.fillStyle = col; ctx.strokeStyle = '#10140c'; ctx.lineWidth = 1.5;
  ctx.beginPath(); ctx.moveTo(x - 7, y - 8); ctx.lineTo(x + 7, y - 8); ctx.lineTo(x + 7, y - 1); ctx.quadraticCurveTo(x + 6, y + 6, x, y + 9); ctx.quadraticCurveTo(x - 6, y + 6, x - 7, y - 1); ctx.closePath(); ctx.fill(); ctx.stroke();
  ctx.fillStyle = '#10140c';
  if (q === 2) { ctx.fillRect(x - 1, y - 6, 2, 11); ctx.fillRect(x - 5, y - 2, 10, 2); } else if (q === 1) ctx.fillRect(x - 5, y - 2, 10, 2); else { ctx.strokeStyle = '#10140c'; ctx.lineWidth = 2; ctx.beginPath(); ctx.moveTo(x - 5, y - 6); ctx.lineTo(x + 5, y + 5); ctx.stroke(); }
  ctx.restore();
}
// ---- Cover read from afar (iteration 183) --------------------------------------------------------------------------
/**
 * Each soldier's cover against the nearest enemy he can see (from every side when none), and each squad's: the cover
 * most of its men have at least. A cover that drops while the man stands still has crumbled: covDropT, for the blink.
 * Refreshed every 12 steps.
 */
function coverUpkeepUI() {
  if (UI.covStep != null && state.stepN >= UI.covStep && state.stepN - UI.covStep < 12) return;
  UI.covStep = state.stepN;
  for (const sq of state.squads) {
    const ms = alive(sq).filter(m => !m.veh && !m.inside && !m.rideOn), qs = [];
    let tx = 0, tz = 0, nt = 0, drop = false;
    for (const m of ms) {
      const foe = nearestSeenFoe(m, 60), q = m.garrison ? 2 : foe ? coverFrom(m, foe.x, foe.z) : coverAround(m);
      // crumbled: the wall or rock in front of him (not a vehicle that drove off) is less than it was, he on the same spot
      let vq = 0; if (foe) vq = voxCover(m, foe.x, foe.z); else for (let k = 0; k < 4 && vq < 2; k++) vq = Math.max(vq, voxCover(m, m.x + Math.sin(k * 1.57) * 10, m.z + Math.cos(k * 1.57) * 10));
      const still = m.covX != null && Math.hypot(m.x - m.covX, m.z - m.covZ) < 0.3;
      if (still && m.covV != null && vq < m.covV) { m.covDropT = state.t; drop = true; }
      m.covV = vq; m.covX = m.x; m.covZ = m.z; m.covQ = q; m.covTh = foe ? Math.atan2(foe.x - m.x, foe.z - m.z) : null; qs.push(q);
      if (foe) { tx += Math.sin(m.covTh); tz += Math.cos(m.covTh); nt++; }
    }
    qs.sort((a, b) => a - b);
    const q = qs.length ? qs[Math.floor((qs.length - 1) / 2)] : null;
    if (drop && sq.covQ != null && q != null && q < sq.covQ) sq.covDropT = state.t;
    sq.covQ = q; sq.covTh = nt ? Math.atan2(tx, tz) : null;
  }
}
/** The voxel cover alone (walls, rocks, houses; no vehicles) of e against fire from (fx,fz), as coverFrom reckons it. */
function voxCover(e, fx, fz) {
  const h = hAt(e.x, e.z), dx = fx - e.x, dz = fz - e.z, L = Math.hypot(dx, dz) || 1, ux = dx / L, uz = dz / L;
  let q = 0;
  for (const a of [0, 0.7, -0.7]) { const c = Math.cos(a), sn = Math.sin(a), rx = ux * c - uz * sn, rz = ux * sn + uz * c; q = Math.max(q, coverQuality(Math.floor(e.x + rx * 1.1), Math.floor(e.z + rz * 1.1), h)); }
  return q;
}
/** A shield of cover q at (x,y), s times its size, a tick toward bearing th (world, from wx,wz), blinking after dropT. */
function coverShield(x, y, q, s, th, wx, wz, dropT) {
  const blink = state.t - (dropT ?? -99) < tune.cover_blink;
  ctx.save(); ctx.globalAlpha = blink && Math.floor(state.t * 6) % 2 ? 0.25 : 1;
  if (th != null) { // the tick: which way the cover is reckoned against
    const a = toScreen(wx, surfaceY(wx, wz) + 1, wz), b = toScreen(wx + Math.sin(th) * 3, surfaceY(wx, wz) + 1, wz + Math.cos(th) * 3);
    if (a.on && b.on) { const dx = b.x - a.x, dy = b.y - a.y, L = Math.hypot(dx, dy) || 1, ux = dx / L, uy = dy / L, r0 = 9 * s, r1 = 16 * s;
      ctx.lineCap = 'round'; ctx.strokeStyle = 'rgba(10,14,8,0.85)'; ctx.lineWidth = 4.5 * s; ctx.beginPath(); ctx.moveTo(x + ux * r0, y + uy * r0); ctx.lineTo(x + ux * r1, y + uy * r1); ctx.stroke();
      ctx.strokeStyle = q === 2 ? '#7fe35a' : q === 1 ? '#f2d04a' : '#ff5a4a'; ctx.lineWidth = 2.2 * s; ctx.stroke(); }
  }
  ctx.translate(x, y); ctx.scale(s, s); shieldIcon(0, 0, q);
  if (blink) { ctx.globalAlpha = 1; ctx.strokeStyle = '#ff5a4a'; ctx.lineWidth = 2.5; ctx.beginPath(); ctx.arc(0, 0, 14 + 4 * ((state.t * 3) % 1), 0, 6.3); ctx.stroke(); }
  ctx.restore();
}
/** The shields: one per squad over its men while driving; giving orders, one per man beside his icon. */
function drawCoverShields() {
  if (!tune.cover_shields) return;
  coverUpkeepUI();
  if (ordersOn()) {
    for (const e of state.ents) {
      if (!e.alive || e.team !== 0 || e.veh || e.inside || e.rideOn || e.garrison || !e.squad || e.covQ == null) continue;
      const p = toScreen(e.x, surfaceY(e.x, e.z) + 2.5, e.z); if (p.on) coverShield(p.x + 17, p.y + 1, e.covQ, 0.8, e.covTh, e.x, e.z, e.covDropT);
    }
    return;
  }
  for (const sq of state.squads) {
    const ms = alive(sq).filter(m => !m.veh && !m.inside && !m.rideOn && !m.garrison); if (!ms.length || sq.covQ == null) continue;
    let cx = 0, cz = 0, hy = -99; for (const m of ms) { cx += m.x / ms.length; cz += m.z / ms.length; hy = Math.max(hy, surfaceY(m.x, m.z)); }
    const p = toScreen(cx, hy + 3.4, cz); if (p.on) coverShield(p.x, p.y, sq.covQ, 1.1, sq.covTh, cx, cz, sq.covDropT);
  }
}
/** A man's ghost standing at (x,z): where a soldier will stand on the order being given (iteration 183). */
function ghostMan(x, z, col) {
  const y = hAt(x, z), a = toScreen(x, y + 0.15, z), b = toScreen(x, y + 1.45, z), c = toScreen(x, y + 1.75, z); if (!a.on || !c.on) return;
  ctx.save(); ctx.globalAlpha = 0.5; ctx.lineCap = 'round'; ctx.strokeStyle = col; ctx.lineWidth = Math.max(3, (a.y - c.y) * 0.28);
  ctx.beginPath(); ctx.moveTo(a.x, a.y); ctx.lineTo(b.x, b.y); ctx.stroke();
  ctx.fillStyle = col; ctx.beginPath(); ctx.arc(c.x, c.y, Math.max(2.5, (a.y - c.y) * 0.16), 0, 6.3); ctx.fill(); ctx.restore();
}
/**
 * Seguimi's posts round the tank (formation.js escortPoint): iteration 184, every post shows while orders are given, an
 * empty one grey with a plus; each squad on a post in its colour with its number, a second one further out. The post
 * under the mouse lights up while a card is dragged.
 */
function drawEscortPosts() {
  if (!tune.escort_posts) return;
  const tk = state.tank; if (!tk || !tk.alive) return;
  const A = escortAssign(), used = new Set([...A.values()].map(a => a.j)), drag = state.cardDrag && state.cardDrag.moved, hot = drag ? escortPostAt(MS.x, MS.y) : -1;
  for (let j = 0; j < escortPostCount(); j++) {
    if (used.has(j) && j !== hot) continue;
    const P = escortPoint(j, tk), ring = retGroundArc(P.x, P.z, 1.3, 0, Math.PI * 2, 24, 0.25);
    ctx.save(); ctx.globalAlpha = j === hot ? 1 : 0.55; retStroke(ring, j === hot ? '#ffffff' : '#b8b2a6', j === hot ? 3 : 1.6, [3, 4], true); ctx.restore();
    const p = toScreen(P.x, hAt(P.x, P.z) + 0.4, P.z); if (p.on && !used.has(j)) text('+', p.x, p.y, 15, j === hot ? '#ffffff' : 'rgba(200,194,180,0.75)');
  }
  for (const [sq, a] of A) {
    const P = escortPoint(a.j, tk, a.k), col = sqColor(sq), ring = retGroundArc(P.x, P.z, 1.3, 0, Math.PI * 2, 24, 0.25);
    ctx.save(); ctx.globalAlpha = 0.85; retStroke(ring, col, a.j === hot ? 3 : 2, [4, 4], true); ctx.restore();
    const p = toScreen(P.x, hAt(P.x, P.z) + 0.4, P.z); if (p.on) { rrect(p.x - 9, p.y - 9, 18, 18, 4, 'rgba(10,14,12,0.85)', col); text(String(state.squads.indexOf(sq) + 1), p.x, p.y, 12, col); }
  }
}
/** The cover the selected infantry would take where the mouse is (or where the order arrow starts), and the arrow itself. */
function drawOrderAids() {
  const g = state.gest, at = g ? g.p : state.mouse3;
  const sel = selectedSquads().filter(sq => inRadio(sq));
  const bIn = at && !g && sel.length && !enemyUnderMouse() && sel.some(sq => alive(sq).some(m => !m.veh)) ? buildingAt(at.x, at.z) : null;
  if (bIn) { // a building under the mouse: the order is to go in
    if (!bIn.ruined && buildingWalls(bIn) < bIn.walls0 * tune.garrison_ruin) bIn.ruined = true;
    const lab = bIn.ruined ? 'Edificio crollato' : 'Entra nell\'edificio  ' + bIn.occ.length + '/' + bIn.cap;
    if (!bIn.ruined) coverPip(bIn.door.x, bIn.door.z, 2, 0.95);
    ctx.font = `bold 12px ${FONT}`; const w = ctx.measureText(lab).width + 16;
    rrect(MS.x + 16, MS.y - 30, w, 20, 4, 'rgba(10,14,12,0.85)', bIn.ruined ? '#e05a4a' : '#7fe35a');
    text(lab, MS.x + 24, MS.y - 20, 12, bIn.ruined ? '#f0a090' : '#b9f59a', 'left');
  } else if (at && sel.length && !(g && g.b) && !(g ? g.tgt && g.face == null : enemyUnderMouse())) { // iteration 131: a building's order shows no ground cover
    const nInf = sel.reduce((a, sq) => a + alive(sq).filter(m => !m.veh).length, 0);
    const face = g ? g.face : null, kind = g ? g.kind : null;
    if (nInf) {
      // where the threat is: the dragged bearing, or the nearest enemy
      const cell = Math.floor(at.x) + ',' + Math.floor(at.z) + ',' + (face == null ? '-' : face.toFixed(2));
      const threatAt = () => { let th = face != null ? { x: Math.sin(face), z: Math.cos(face) } : null; if (!th) { const en = nearestEnemyTo(at.x, at.z, 0, 45); if (en) { const dx = en.x - at.x, dz = en.z - at.z, L = Math.hypot(dx, dz) || 1; th = { x: dx / L, z: dz / L }; } } return th; };
      // the cover map around the mouse (Company of Heroes style): refreshed when the mouse changes cell, or twice a second
      const mkey = cell + ',' + Math.floor(state.t * 2);
      if (UI.coverMapKey !== mkey) { UI.coverMapKey = mkey; const th = threatAt(); UI.coverMap = coverMapAt(at.x, at.z, th); UI.coverHere = coverOfPoint(at.x, at.z, th); UI.coverTh = !!th; }
      if (g) drawCoverMap(UI.coverMap || []); // iteration 183: the coloured map only while an order is given
      // where the soldiers would go on a cover order
      const key = cell + ',' + nInf + ',' + state.stepN;
      if (kind !== 'move' && kind !== 'attack') {
        if (UI.coverKey !== key) { UI.coverKey = key; UI.coverSpots = coverSpotsAt(at.x, at.z, nInf, threatAt(), face != null); }
        { const gc = sqColor(sel[0]); for (const c of UI.coverSpots || []) { ghostMan(c.x, c.z, gc); coverPip(c.x, c.z, c.q, 0.95); } } // iteration 183: each man where he will stand
      }
      if (!g) { // the badge by the mouse: the cover of the very point under it
        const q = UI.coverHere || 0, veh = q === 2 && (UI.coverSpots || []).some(c => c.veh && Math.hypot(c.x - at.x, c.z - at.z) < 1.5);
        const lab = (veh ? 'Al riparo del mezzo' : q === 2 ? 'Copertura pesante' : q === 1 ? 'Copertura leggera' : 'Allo scoperto') + (UI.coverTh ? '' : ' (da qualche lato)');
        const col = q === 2 ? '#7fe35a' : q === 1 ? '#f2d04a' : '#ff5a4a';
        ctx.font = `bold 12px ${FONT}`; const w = ctx.measureText(lab).width + 36;
        rrect(MS.x + 16, MS.y - 32, w, 24, 4, 'rgba(10,14,12,0.88)', col);
        shieldIcon(MS.x + 29, MS.y - 20, q);
        text(lab, MS.x + 42, MS.y - 20, 12, q === 2 ? '#b9f59a' : q === 1 ? '#f7e39a' : '#ffb0a0', 'left');
      }
    }
  }
  if (g && (g.face != null || g.b)) { // iteration 132: the sight painted on the world from where the men will be; the arrow from a pin that never moves
    const col = sel.length ? sqColor(sel[0]) : '#8fe36a', pin = gestPin(g), p0 = toScreen(pin.x, pin.y + 0.3, pin.z);
    if (g.face != null) { drawDragSight(g); if (p0.on) screenArrow(p0.x, p0.y, MS.x, MS.y, col, 4); }
    if (p0.on) { ctx.strokeStyle = col; ctx.lineWidth = 3; ctx.beginPath(); ctx.arc(p0.x, p0.y, 7, 0, 6.3); ctx.stroke(); ctx.fillStyle = col; ctx.beginPath(); ctx.arc(p0.x, p0.y, 3, 0, 6.3); ctx.fill(); }
    text(g.face == null ? 'trascina fuori dal tetto: il lato da tenere' : g.b ? 'lato dell\'edificio da tenere' : 'settore da tenere', MS.x + 18, MS.y + 18, 12, col, 'left');
  }
}

/** The order menu: the squads' name, then one row per order with its letter; the clicked point is marked on the ground. */
function drawMenu() {
  const m = state.menu; if (!m) return;
  const p0 = toScreen(m.p.x, m.p.y + 0.3, m.p.z);
  const sc = selectedSquads()[0], mc = sc ? sqColor(sc) : HC.cyan; // iteration 129: the squad's colour
  if (p0.on) { ctx.strokeStyle = mc; ctx.lineWidth = 2; ctx.beginPath(); ctx.arc(p0.x, p0.y, 9, 0, 6.3); ctx.stroke(); ctx.beginPath(); ctx.moveTo(p0.x, p0.y); ctx.lineTo(m.x, m.y + 12); ctx.stroke(); }
  if (m.face != null) { drawDragSight(m.g); const pin = gestPin(m.g), a = toScreen(pin.x, pin.y + 0.3, pin.z), t = m.g.tip, q = t && toScreen(t.x, m.p.y + 0.3, t.z); if (a.on && q && q.on) screenArrow(a.x, a.y, q.x, q.y, mc, 3); } // iteration 132: from the pin to where the mouse let go
  rrect(m.x, m.y, MENU.w, m.h, 7, 'rgba(18,14,11,0.94)', HC.edge);
  text(m.title, m.x + 12, m.y + 14, 13, HC.gold, 'left');
  text('Tab · Invio · Esc', m.x + MENU.w - 10, m.y + 14, 11, HC.dim, 'right');
  const hv = m.sel;
  const sd = m.items[hv] || null, fy = m.y + m.h - (m.foot || MENU.foot); // the foot: what the highlighted order does
  ctx.fillStyle = 'rgba(142,75,39,0.45)'; ctx.fillRect(m.x + 8, fy, MENU.w - 16, 1);
  wrap(sd ? (sd.desc || sd.label) : 'Mouse, Tab o frecce: scegli · Invio o click: ordina', MENU.w - 24, 11).slice(0, m.lines || 2).forEach((l, i) => text(l, m.x + 12, fy + 11 + i * 13, 11, sd && sd.desc ? '#e8dcc4' : HC.dim, 'left'));
  m.items.forEach((it, k) => {
    const y = m.y + MENU.head + k * MENU.row;
    if (k === hv && !it.off) rrect(m.x + 4, y + 1, MENU.w - 8, MENU.row - 2, 4, 'rgba(79,227,224,0.18)', null);
    rrect(m.x + 10, y + 4, 20, 18, 3, it.off ? 'rgba(60,50,40,0.8)' : 'rgba(60,44,30,0.95)', it.off ? '#5a4a3a' : HC.edge);
    text(it.key || '·', m.x + 20, y + 13, 12, it.off ? '#7a6a5a' : HC.gold);
    text(it.label, m.x + 40, y + 13, 13, it.off ? '#7a6a5a' : (it.col || HC.text), 'left');
  });
}

// ---- The tank's state, seen from above (iteration 195, road B) ------------------------------------------------
/**
 * Our tank's state, always on show: the hull from above with its tracks, engine and gun coloured by their state (green
 * whole, yellow damaged or jammed, red broken), the face just hit flashing, the front and rear plates in mm; beside it
 * one line a part with what is wrong and the seconds to the repair (js/armour.js keeps the state).
 */
function drawArmor(x, y, tk) {
  const C = tk.cmp || {}, now = state.t, W = 196, Hh = 128;
  panel(x, y, W, Hh);
  text('STATO CARRO', x + W / 2, y + 14, 11, HC.dim);
  const OK = '#8fd86a', DMG = '#f2d04a', BAD = '#e0503a';
  const trackBad = C.tracks && now < C.tracksT, gunJam = C.gun === 1 && now < C.gunT;
  const colTrack = trackBad ? BAD : OK, colEngine = C.engine >= 2 ? BAD : C.engine === 1 ? DMG : OK, colGun = C.gun >= 2 ? BAD : gunJam ? DMG : OK;
  const recent = C.hitT !== undefined && now - C.hitT < 1.2 && Math.floor(now * 8) % 2 === 0 ? C.hitC : null; // the part just hit blinks
  const blink = (part, col) => recent === part ? '#ffffff' : col;
  const cx = x + 40, cy = y + 66, hw = 13, hh = 24;
  const flash = tk.lastHit && now - tk.lastHit.t < 0.9 && Math.floor(now * 10) % 2 === 0 ? tk.lastHit.side : null;
  // the hull, its faces red while a hit on them is fresh
  ctx.fillStyle = '#2a2420'; ctx.fillRect(cx - hw, cy - hh, hw * 2, hh * 2);
  ctx.fillStyle = flash === 'front' ? '#ff4a2a' : '#6b6152'; ctx.fillRect(cx - hw, cy - hh - 3, hw * 2, 4);
  ctx.fillStyle = flash === 'rear' ? '#ff4a2a' : '#6b6152'; ctx.fillRect(cx - hw, cy + hh - 1, hw * 2, 4);
  if (flash === 'side' || flash === 'top') { ctx.strokeStyle = '#ff4a2a'; ctx.lineWidth = 2; ctx.strokeRect(cx - hw - 7, cy - hh - 3, hw * 2 + 14, hh * 2 + 6); }
  // the tracks either side, the engine at the back
  ctx.fillStyle = blink('tracks', colTrack); ctx.fillRect(cx - hw - 6, cy - hh, 5, hh * 2); ctx.fillRect(cx + hw + 1, cy - hh, 5, hh * 2);
  ctx.fillStyle = blink('engine', colEngine); ctx.fillRect(cx - hw + 4, cy + hh - 13, hw * 2 - 8, 9);
  // the turret and gun, turned as they are on the hull
  const a = angDiff(tk.heading, tk.turretYaw);
  ctx.save(); ctx.translate(cx, cy - 3); ctx.rotate(-a);
  ctx.fillStyle = '#6f7f47'; ctx.fillRect(-7, -7, 14, 14); ctx.fillStyle = blink('gun', colGun); ctx.fillRect(-1.5, -25, 3, 19);
  ctx.restore();
  // the plates: front and rear mm, our levels and systems in (js/armour.js ownPlate)
  const A = typeof armourOf === 'function' ? armourOf(tk) : null;
  if (A && A.h) {
    const mm = f => Math.round(ownPlate(tk, { box: 'h', face: f, mm: A.h[f][0] * tune.arm_scale }, 'ap'));
    text(mm('f') + ' mm', cx, y + 30, 10, '#b9f59a'); text(mm('r') + ' mm', cx, y + Hh - 12, 10, '#f0a070');
  }
  // one line a part: what is wrong, and the seconds left
  const left = t => Math.max(0, Math.ceil(t - now)) + ' s';
  const crew = lv => lv >= 2 ? ['GRAVE', BAD] : lv === 1 ? ['FERITO', DMG] : ['ok', OK];
  const rows = [
    ['Cingoli', trackBad ? 'ROTTO, piano ' + left(C.tracksT) : 'ok', trackBad ? BAD : OK, 'tracks'],
    ['Motore', C.engine >= 2 ? 'DISTRUTTO' : C.engine === 1 ? 'COLPITO, -' + Math.round((1 - tune.arm_engine_k) * 100) + '%' : 'ok', colEngine, 'engine'],
    ['Cannone', C.gun >= 2 ? 'DISTRUTTO' : gunJam ? 'INCEPPATO ' + left(C.gunT) : 'ok', colGun, 'gun'],
    ['Pilota', ...crew(C.driver || 0), 'driver'], ['Cannoniere', ...crew(C.gunner || 0), 'gunner'], ['Capocarro', ...crew(C.commander || 0), 'commander'],
  ];
  if (tk.burnT && now < tk.burnT) rows.push(['Fuoco', 'IN FIAMME ' + left(tk.burnT), BAD, 'fuel']);
  let ry = y + 32;
  for (const [name, st, col, part] of rows) {
    text(name, x + 78, ry, 10, recent === part ? '#ffffff' : HC.dim, 'left');
    text(st, x + W - 8, ry, 10, col, 'right');
    ry += 14;
  }
  const S = tankStats();
  if (S.seats) { const n = passengers().length; text('Posti ' + n + '/' + S.seats, x + 78, ry, 10, n ? '#9fe3a0' : HC.dim, 'left'); }
}

// ---- The development panel (F2) --------------------------------------------------------------------------
/**
 * The meter (iteration 146), beside the F2 panel: frames a second, steps a frame, the dearest step, game time let go,
 * and the milliseconds each part of the game took per frame in the last second (core.js PERF), dearest first.
 */
function drawPerfMeter() {
  const L = PERF.last.slice(0, 14), w = 268, x0 = W - 314 - w - 8, y0 = 270, h = 74 + L.length * 16;
  rrect(x0, y0, w, h, 6, 'rgba(26,18,34,0.94)', '#b48cff');
  text('MISURATORE · ms per frame', x0 + 12, y0 + 14, 13, '#d8c0ff', 'left');
  const fps = PERF.fps || 0, bad = fps < 40;
  text((fps ? fps.toFixed(0) : '–') + ' fps · ' + (PERF.spf || 0).toFixed(1) + ' passi/frame (max ' + tune.max_steps_frame + ')', x0 + 12, y0 + 34, 12, bad ? '#ff9a7a' : HC.text, 'left');
  text('passo più caro ' + PERF.maxStepLast.toFixed(1) + ' ms · tempo lasciato ' + PERF.lostLast.toFixed(2) + ' s', x0 + 12, y0 + 52, 12, PERF.lostLast > 0 ? '#ff9a7a' : '#a890c8', 'left');
  L.forEach(([k, v], i) => {
    const y = y0 + 72 + i * 16, col = v > 8 ? '#ff9a7a' : v > 3 ? '#ffd36a' : HC.text;
    text(k, x0 + 12, y, 12, col, 'left'); text(v.toFixed(1), x0 + w - 12, y, 12, col, 'right');
  });
}
function drawDevPanel() {
  drawPerfMeter();
  UI.buttons = [];
  const x0 = W - 314, y0 = 270, w = 300, h = H - y0 - 14;
  UI.devRect = { x: x0, y: y0, w, h };
  rrect(x0, y0, w, h, 6, 'rgba(26,18,34,0.94)', '#b48cff');
  text('SVILUPPO', x0 + 12, y0 + 14, 14, '#d8c0ff', 'left'); text('F2 · K nemico · J alleato · L carro · N settore', x0 + w - 10, y0 + 14, 11, '#a890c8', 'right');
  let y = y0 + 30;
  if (!state.squads.length) { text('Nessuna squadra: scegli un tipo e "Nuova".', x0 + 12, y + 8, 12, '#a890c8', 'left'); y += 22; }
  state.squads.forEach((sq, i) => {
    const on = state.devSq === i;
    button(x0 + 8, y, w - 16, 20, '', () => { state.devSq = i; }, { active: on });
    text((i + 1) + '. ' + sq.name, x0 + 14, y + 10, 12, on ? '#eaf7d0' : HC.text, 'left');
    sq.slots.forEach((k, j) => { const m = sq.members[j]; unitIcon(k, x0 + 186 + j * 13, y + 10, 11, m && m.alive ? '#a8d870' : '#5a3a32'); });
    y += 22;
  });
  y += 4;
  text('Tipo', x0 + 12, y + 6, 11, '#a890c8', 'left'); y += 14;
  DEV_KINDS.forEach((k, i) => {
    const bx0 = x0 + 8 + (i % 4) * 71, by0 = y + Math.floor(i / 4) * 24;
    button(bx0, by0, 68, 22, '', () => { state.devKind = k; }, { active: state.devKind === k });
    unitIcon(k, bx0 + 11, by0 + 11, 14, '#a8d870');
    text(UT[k].name.split(' ')[0].slice(0, 9), bx0 + 21, by0 + 11, 11, HC.text, 'left');
  });
  y += 52;
  const sq = devSquad(), B = (i, row, label, fn, o) => button(x0 + 8 + i * 71, y + row * 26, 68, 23, label, fn, Object.assign({ size: 11 }, o || {}));
  B(0, 0, '+ Aggiungi', () => devAddMember(sq, state.devKind), { off: !sq });
  B(1, 0, '− Togli', () => devRemoveMember(sq), { off: !sq });
  B(2, 0, 'Nuova', () => devAddSquad(state.devKind));
  B(3, 0, 'Elimina', () => devDeleteSquad(sq), { off: !sq });
  B(0, 1, 'Rimpiazza', () => devRefill(sq), { off: !sq });
  B(1, 1, 'Cura carro', () => { state.tank.hp = state.tank.maxhp; });
  B(2, 1, '+500', () => { state.scrap += 500; });
  B(3, 1, state.god ? 'Dio: ON' : 'Dio: off', () => { state.god = !state.god; }, { active: !!state.god });
  B(0, 2, 'Sblocca mezzi', () => { meta.unlocked = HULL_IDS.slice(); saveMeta(); });
  B(1, 2, tune.fog ? 'Nebbia ON' : 'Nebbia off', () => { CONFIG.fog.value = tune.fog ? 0 : 1; state.fogT = 0; }, { active: !!tune.fog });
  B(2, 2, 'Uccidi vicini', () => devKillNear(45));
  B(3, 2, 'Alleato', () => devSpawnAlly(state.devKind || 'rifle', state.tank.x + 5, state.tank.z + 5));
  y += 84;
  text('Nemico da piazzare (K)', x0 + 12, y + 6, 11, '#a890c8', 'left'); y += 14;
  DEV_ENEMIES.forEach((k, i) => {
    const bx0 = x0 + 8 + (i % 5) * 57, by0 = y + Math.floor(i / 5) * 25;
    button(bx0, by0, 54, 22, '', () => { state.devEnemy = k; }, { active: state.devEnemy === k });
    text((ENEMY[k] && ENEMY[k].short) || k, bx0 + 27, by0 + 11, 11, HC.text);
  });
}

// ---- The hull picker on the title screen ------------------------------------------------------------------
function drawHullPicker(x, y) {
  panel(x, y, 450, 184);
  text('Mezzo di comando  (click o frecce)', x + 20, y + 18, 16, '#ffd9a0', 'left');
  HULL_IDS.forEach((id, i) => {
    const H0 = HULLS[id], bx0 = x + 14 + i * 144, on = HULL_PICK.id === id, open = meta.unlocked.includes(id);
    button(bx0, y + 34, 138, 140, '', () => { if (open) HULL_PICK.id = id; }, { active: on, off: !open });
    hullIcon(id, bx0 + 69, y + 66, !open ? '#4a4038' : on ? '#b6d77a' : '#8a9a6a');
    text(H0.name, bx0 + 69, y + 98, 14, on ? '#eaf7d0' : open ? HC.text : '#7a6a58');
    if (open) H0.desc.forEach((l, k) => text(l, bx0 + 69, y + 120 + k * 15, 11, HC.dim));
    else { // locked: which achievements open it
      text('BLOCCATO', bx0 + 69, y + 120, 12, '#e08a6a');
      ACHIEVEMENTS.filter(a => a.unlock === id).forEach((a, k) => text(a.name, bx0 + 69, y + 137 + k * 14, 10, HC.dim));
    }
  });
}
/** A side view of a hull, drawn small. */
function hullIcon(id, x, y, col) {
  ctx.save(); ctx.translate(x, y); ctx.fillStyle = col;
  if (id === 'mbt') { ctx.fillRect(-30, -2, 60, 12); ctx.fillRect(-14, -12, 28, 10); ctx.fillRect(14, -9, 30, 4); }
  if (id === 'light') { ctx.fillRect(-24, 0, 48, 10); ctx.fillRect(-10, -9, 20, 9); ctx.fillRect(10, -6, 20, 3); }
  if (id === 'apc') { ctx.fillRect(-30, -8, 60, 18); ctx.fillRect(-4, -14, 12, 6); ctx.fillRect(8, -12, 14, 2); ctx.fillStyle = '#1d1b1a'; ctx.fillRect(-26, -4, 6, 6); ctx.fillRect(-16, -4, 6, 6); }
  ctx.fillStyle = '#1d1b1a'; ctx.fillRect(id === 'light' ? -24 : -30, 10, id === 'light' ? 48 : 60, 5);
  ctx.restore();
}
