// PROTOTYPE - NOT FOR PRODUCTION
// Question: guidare il carro, anticipare la torretta lenta e dirigere squadre fragili entro il raggio radio su un terreno che si sbriciola è divertente per un run da 15-20 minuti?
// Date: 2026-12-02
// Iteration 193 (design/armour-model.md; the director: "Approvo, (b), ma voglio provare il nuovo sistema di danni in
// JS, prima di girarlo su rust!"): one armour rule for every vehicle, ours too. A hull box and a turret box carry
// plates with a thickness and a slope; where the round strikes picks the plate; the angle sets the plate's effective
// thickness and the ricochet; penetration varies a little shot to shot; a round that gets through may break a
// component (tracks, engine, gun, ammunition, a crewman). dmgTo (js/systems/combat.js) reads armourStrike.
'use strict';

/**
 * Each vehicle's plates, [mm, slope in degrees from the vertical]: h the hull's front, side, rear, top and bottom, t the
 * turret's (null: no turret); H the hull's height in metres. Our hulls by id (apc, light, mbt), the rest by kind.
 * Starting values, scaled by arm_scale (config.js).
 */
const ARMOUR = {
  bike: { h: { f: [4, 0], s: [4, 0], r: [4, 0], t: [2, 0], b: [2, 0] }, t: null, H: 0.9 },
  buggy: { h: { f: [4, 20], s: [4, 0], r: [4, 0], t: [2, 0], b: [2, 0] }, t: null, H: 1.0 },
  technical: { h: { f: [8, 30], s: [6, 0], r: [6, 0], t: [3, 0], b: [3, 0] }, t: null, H: 1.3 },
  jeep: { h: { f: [8, 30], s: [6, 0], r: [6, 0], t: [3, 0], b: [3, 0] }, t: null, H: 1.3 },
  truck: { h: { f: [20, 40], s: [15, 0], r: [10, 0], t: [6, 0], b: [8, 0] }, t: null, H: 2.0 },
  htrack: { h: { f: [30, 50], s: [18, 10], r: [12, 0], t: [8, 0], b: [10, 0] }, t: null, H: 1.6 },
  ltank: { h: { f: [30, 50], s: [18, 0], r: [12, 0], t: [8, 0], b: [10, 0] }, t: { f: [30, 20], s: [18, 0], r: [18, 0], t: [8, 0] }, H: 1.3 },
  td: { h: { f: [60, 45], s: [25, 0], r: [15, 0], t: [10, 0], b: [12, 0] }, t: null, H: 1.7 },
  r_spg: { h: { f: [60, 45], s: [25, 0], r: [15, 0], t: [10, 0], b: [12, 0] }, t: null, H: 1.7 },
  r_tank: { h: { f: [70, 55], s: [35, 0], r: [20, 0], t: [12, 0], b: [12, 0] }, t: { f: [80, 30], s: [35, 0], r: [35, 0], t: [12, 0] }, H: 1.4 },
  boss: { h: { f: [100, 55], s: [50, 0], r: [30, 0], t: [15, 0], b: [15, 0] }, t: { f: [120, 30], s: [50, 0], r: [50, 0], t: [15, 0] }, H: 1.5 },
  depot: { h: { f: [12, 0], s: [12, 0], r: [12, 0], t: [8, 0], b: [12, 0] }, t: null, H: 2.6 },
  apc: { h: { f: [35, 60], s: [25, 0], r: [15, 0], t: [10, 0], b: [10, 0] }, t: { f: [40, 30], s: [20, 0], r: [20, 0], t: [10, 0] }, H: 1.6 },
  light: { h: { f: [25, 55], s: [15, 0], r: [10, 0], t: [8, 0], b: [8, 0] }, t: { f: [30, 25], s: [15, 0], r: [15, 0], t: [8, 0] }, H: 1.3 },
  mbt: { h: { f: [90, 60], s: [45, 0], r: [25, 0], t: [15, 0], b: [15, 0] }, t: { f: [110, 30], s: [50, 0], r: [40, 0], t: [15, 0] }, H: 1.5 },
};
/** A vehicle missing from ARMOUR: its old armour class's thickness (js/damage.js), no slope, no turret. */
function armourFallback(e) {
  const f = tune['armor_mm_' + armourClass(e)], P = k => [f * (k === 'f' ? 1 : tune['armor_mm_' + { s: 'side', r: 'rear', t: 'top', b: 'top' }[k]]), 0];
  return { h: { f: P('f'), s: P('s'), r: P('r'), t: P('t'), b: P('b') }, t: null, H: 1.4 };
}
/** The plates of vehicle e: our tank by its hull (or by the kind driven in the vehicle test), the rest by kind. */
function armourOf(e) {
  const k = e.kind === 'tank' ? ((typeof driveKind === 'function' && driveKind()) || state.hull || 'apc') : e.kind;
  return ARMOUR[k] || (e._armFb || (e._armFb = armourFallback(e)));
}
/** The names of the faces, for the labels. */
const FACE_NAME = { f: 'fronte', s: 'fianco', r: 'retro', t: 'tetto', b: 'fondo' };
/** The old side names (front, side, rear, top) a face stands for, for lastHit and the reticle's ring. */
const FACE_SIDE = { f: 'front', s: 'side', r: 'rear', t: 'top', b: 'top' };
/** Which components lie behind each zone, with their weights (design/armour-model.md 3.8). */
const COMP_ZONES = {
  hf: [['driver', 3], ['tracks', 2], ['ammo', 1]], hsl: [['tracks', 4]], hsh: [['ammo', 2], ['crew', 2], ['engine', 1]],
  hr: [['engine', 4], ['fuel', 1]], ht: [['engine', 2], ['crew', 2], ['ammo', 1]], hb: [['tracks', 2], ['crew', 2], ['engine', 1]],
  t: [['gun', 2], ['gunner', 2], ['commander', 1], ['ammo', 1]],
};
/** The label of each component, when it is hit. */
const COMP_NAME = { tracks: 'CINGOLO!', engine: 'MOTORE!', fuel: 'SERBATOIO!', gun: 'CANNONE!', ammo: 'MUNIZIONI!', driver: 'PILOTA FERITO', gunner: 'CANNONIERE FERITO', commander: 'CAPOCARRO FERITO' };
/** A round's calibre in mm, for the overmatch: the weapon's, else the kind's. */
const CAL_WPN = { ac25: 25, gl: 40, c75: 75, c105: 105, rl: 90 };
const CAL_KIND = { rpg: 85, ap: 57, shell: 75, mortar: 81, rocket: 85 };
function calOf(p) { return p.cal || CAL_WPN[p.wpn] || CAL_KIND[p.kind] || 50; }

// ---- The two boxes ------------------------------------------------------------------------------------------------
/** A world vector (x, y, z) in a frame turned by yaw: [right, up, forward]. */
function toLocal(yaw, x, y, z) { const s = Math.sin(yaw), c = Math.cos(yaw); return [x * c - z * s, y, x * s + z * c]; }
/**
 * The boxes of vehicle e: the hull (turned by its heading) and the turret (by its turret's yaw), each with its half
 * width X, half length Z, bottom and top heights over e.y, and its centre's offset along the hull.
 */
function armourBoxes(e) {
  const A = armourOf(e), r = e.rad || 2, L = r * 1.8, W = r * 1.15, c0 = Math.min(0.35, A.H * 0.25), y0 = c0, y1 = c0 + A.H;
  const B = [{ box: 'h', yaw: e.heading || 0, X: W / 2, Z: L / 2, Y0: y0, Y1: y1, oz: 0, P: A.h }];
  if (A.t) B.push({ box: 't', yaw: e.turretYaw ?? e.heading ?? 0, X: W * 0.31, Z: L * 0.21, Y0: y1, Y1: y1 + 0.8, oz: -L * 0.05, P: A.t });
  return B;
}
/** Where the ray o + d·t enters box B (in e's frame): { t, face, y (0 bottom..1 top), sx (the side it came from) } or null. */
function boxRay(e, B, o, d) {
  // the box's centre in the world: the turret sits oz along the hull
  const hs = Math.sin(e.heading || 0), hc = Math.cos(e.heading || 0), cx = e.x + hs * B.oz, cz = e.z + hc * B.oz;
  const O = toLocal(B.yaw, o[0] - cx, o[1] - e.y, o[2] - cz), D = toLocal(B.yaw, d[0], d[1], d[2]);
  const lo = [-B.X, B.Y0, -B.Z], hi = [B.X, B.Y1, B.Z];
  let tmin = -1e9, tmax = 1e9, ax = -1;
  for (let i = 0; i < 3; i++) {
    if (Math.abs(D[i]) < 1e-9) { if (O[i] < lo[i] || O[i] > hi[i]) return null; continue; }
    let t1 = (lo[i] - O[i]) / D[i], t2 = (hi[i] - O[i]) / D[i]; if (t1 > t2) { const s = t1; t1 = t2; t2 = s; }
    if (t1 > tmin) { tmin = t1; ax = i; }
    if (t2 < tmax) tmax = t2;
    if (tmin > tmax) return null;
  }
  if (tmax < 0 || ax < 0) return null;
  const face = ax === 2 ? (D[2] < 0 ? 'f' : 'r') : ax === 0 ? 's' : (D[1] < 0 ? 't' : 'b');
  return { t: tmin, face, y: (O[1] + D[1] * tmin - B.Y0) / (B.Y1 - B.Y0), sx: D[0] > 0 ? -1 : 1, D };
}
/** The plate's normal in the box's frame: a front plate sloped a degrees leans back, its normal up. */
function plateNormal(face, a, sx) {
  const s = Math.sin(a), c = Math.cos(a);
  return face === 'f' ? [0, s, c] : face === 'r' ? [0, s, -c] : face === 's' ? [sx * c, s, 0] : face === 't' ? [0, 1, 0] : [0, -1, 0];
}
/** The first box a ray from o along d meets: { B, h } or null. */
function firstBox(e, o, d, only) {
  let best = null;
  for (const B of armourBoxes(e)) { if (only && B.box !== only) continue; const h = boxRay(e, B, o, d); if (h && (!best || h.t < best.h.t)) best = { B, h }; }
  return best;
}
/** A unit vector. */
function unit3(x, y, z) { const L = Math.hypot(x, y, z) || 1; return [x / L, y / L, z / L]; }
/** The centre of e's box b ('h' or 't'), in the world. */
function boxCentre(e, b) {
  const B = armourBoxes(e).find(q => q.box === b) || armourBoxes(e)[0];
  return [e.x + Math.sin(e.heading || 0) * B.oz, e.y + (B.Y0 + B.Y1) / 2, e.z + Math.cos(e.heading || 0) * B.oz];
}

// ---- The plate a hit meets -----------------------------------------------------------------------------------------
/**
 * The plate a hit on e meets: the direction it comes from (a round's own flight, else from its shooter to a point on
 * the silhouette, else from a blast), the box and face it enters, the plate's thickness and slope, the angle.
 * { box, face, side, mm, slope, theta (rad), y, d, hd (hull-down: the hull hidden, no turret to take it) }.
 */
function armourGeom(e, hit, src) {
  let d, aim;
  const C = boxCentre(e, 'h');
  if (hit && hit.vx !== undefined) {
    d = unit3(hit.vx, hit.vy, hit.vz);
    aim = hit.px !== undefined ? [hit.px, hit.py, hit.pz] : C;
  } else if (src && src.x !== undefined && src !== e) {
    // a hit with no flight of its own (rifle, machine gun): from the shooter's eye to a point on the silhouette
    const bs = armourBoxes(e), B = bs[Math.floor(rng() * bs.length)], hs = Math.sin(e.heading || 0), hc = Math.cos(e.heading || 0);
    const ox = (rng() - 0.5) * 1.6 * B.X, oy = B.Y0 + rng() * (B.Y1 - B.Y0), rs = Math.sin(B.yaw), rc = Math.cos(B.yaw);
    aim = [e.x + hs * B.oz + rc * ox, e.y + oy, e.z + hc * B.oz - rs * ox];
    const sy = (src.y ?? hAt(src.x, src.z)) + (typeof eyeH === 'function' ? eyeH(src) : 1.5) - 0.2;
    d = unit3(aim[0] - src.x, aim[1] - sy, aim[2] - src.z);
  } else if (hit && hit.x !== undefined) {
    aim = C; d = hit.top ? [0, -1, 0] : unit3(C[0] - hit.x, C[1] - (hit.y ?? e.y + 0.4), C[2] - hit.z);
  } else { const a = rng() * 6.283; aim = C; d = [Math.sin(a), -0.1, Math.cos(a)]; }
  if (hit && hit.top) d = unit3(d[0] * 0.3, -1, d[2] * 0.3); // a plunging round: the roof
  const back = o => [o[0] - d[0] * 12, o[1] - d[1] * 12, o[2] - d[2] * 12];
  let F = firstBox(e, back(aim), d) || firstBox(e, back(C), d);
  if (!F) F = { B: armourBoxes(e)[0], h: { face: 's', y: 0.5, sx: 1, D: toLocal(e.heading || 0, d[0], d[1], d[2]) } };
  // hull-down (js/systems/hulldown.js): the crest hides the hull's sides toward the shooter; the turret takes the hit
  let hd = false;
  if (F.B.box === 'h' && F.h.face !== 't' && src && typeof hullDown === 'function' && hullDown(e, src)) {
    const T = firstBox(e, back(boxCentre(e, 't')), d, 't');
    if (T && armourOf(e).t) F = T; else hd = true;
  }
  const pl = F.B.P[F.h.face] || [10, 0], slope = pl[1] * Math.PI / 180;
  const n = plateNormal(F.h.face, slope, F.h.sx), D = F.h.D;
  const cosT = Math.min(1, Math.abs(D[0] * n[0] + D[1] * n[1] + D[2] * n[2]));
  return { box: F.B.box, face: F.h.face, side: FACE_SIDE[F.h.face], mm: pl[0] * tune.arm_scale, slope: pl[1], theta: Math.acos(cosT), y: F.h.y, d, hd };
}
/**
 * Our tank's plates with its systems on (design/armour-model.md 3.10): the armour levels add mm, the blade the hull's
 * front, the skirts the sides against a shaped charge. Returns the plate's mm for this round.
 */
function ownPlate(e, G, dtype) {
  if (e.kind !== 'tank' || (typeof driveKind === 'function' && driveKind())) return G.mm;
  let mm = G.mm;
  if (G.face !== 't' && G.face !== 'b') mm += lvl('armor') * tune.arm_std_mm * (G.face === 'r' ? 0.5 : 1);
  if (G.box === 'h' && G.face === 'f' && modOn('blade')) mm += tune.arm_blade_mm;
  if (G.box === 'h' && (G.face === 's' || G.face === 'r') && modOn('skirts')) mm += dtype === 'heat' ? tune.arm_skirt_heat : tune.arm_skirt_ke;
  return mm;
}

// ---- The strike ----------------------------------------------------------------------------------------------------
/**
 * A hit of profile D (js/damage.js dmgProfile) on vehicle e: the plate it meets and what happens there.
 * { res: 'pen'|'nopen'|'ricochet'|'cage'|'partial', k (share of the damage that counts), comp (the component hit, or
 * null), side, face, box, mm, eff (effective mm), hd }. A component's effect is applied here (armourComp).
 */
function armourStrike(e, D, kind, hit, src) {
  const G = armourGeom(e, hit, src), dt = D.dtype, own = e.kind === 'tank';
  const out = { res: 'pen', k: 1, comp: null, side: G.side, face: G.face, box: G.box, mm: G.mm, eff: G.mm, hd: G.hd };
  if (dt === 'fire') { out.res = 'partial'; return out; } // flames: their own share (dk_fire_veh), no plate
  let mm = ownPlate(e, G, dt);
  const cal = (hit && hit.cal) || (kind === 'heavy' ? 13 : kind === 'bullet' ? 8 : 50);
  // a shaped charge on our tank: the cage may set it off outside; the reactive armour adds a block's worth
  if (own && dt === 'heat' && modOn('cage') && rng() < tune.mod_cage) { out.res = 'cage'; out.k = tune.arm_he_k * 0.5; floatText(e.x, e.y + 3.6, e.z, 'gabbia!', '#ffd36a'); return out; }
  if (own && (dt === 'heat' || dt === 'ap') && modOn('era') && (state.eraLeft ?? 3) > 0 && G.face !== 'r' && G.face !== 'b' && G.face !== 't') {
    state.eraLeft = (state.eraLeft ?? 3) - 1; mm += dt === 'heat' ? tune.arm_era_heat : tune.arm_era_ke;
    floatText(e.x, e.y + 3.6, e.z, 'carica reattiva! (' + state.eraLeft + ')', '#ffd36a');
  }
  const pierce = dt === 'ap' || dt === 'heat', norm = dt === 'ap' ? tune.arm_norm_ap * Math.PI / 180 : 0;
  const thn = Math.max(0, G.theta - norm), eff = mm / Math.max(0.1, Math.cos(thn));
  out.mm = mm; out.eff = eff;
  if (pierce) {
    const ang = (dt === 'ap' ? tune.arm_ric_ap : tune.arm_ric_heat) * Math.PI / 180, w = 5 * Math.PI / 180;
    const pr = cal >= 3 * mm ? 0 : Math.max(0, Math.min(1, (G.theta - (ang - w)) / (2 * w)));
    if (pr > 0 && rng() < pr) { out.res = 'ricochet'; out.k = 0; return out; }
    const pe = D.pen * (1 + (rng() - 0.5) * 2 * tune.arm_pen_var);
    if (pe >= eff) { out.k = 0.6 + 0.4 * Math.min(1, (pe - eff) / eff); out.comp = rollComp(e, G, out.k); return out; }
    out.res = 'nopen'; out.k = dt === 'ap' ? tune.arm_nopen_ap : tune.arm_nopen_heat;
    if ((!own || tune.arm_own_ext) && rng() < tune.arm_ext_ap) out.comp = extComp(G); // iteration 195: not on our tank
    return out;
  }
  // blast, splinters, bullets: they get through thin plate only; else a scratch, and the outside parts take some
  const r = D.pen / eff;
  if (r >= 1) { out.k = 0.6 + 0.4 * Math.min(1, r - 1); out.comp = rollComp(e, G, out.k * (dt === 'he' ? 1 : 0.4)); return out; }
  out.res = 'nopen';
  out.k = dt === 'he' ? Math.max(tune.arm_graze, tune.arm_he_k * r) : Math.max(tune.arm_graze, r * r);
  if (dt === 'he' && (!own || tune.arm_own_ext) && rng() < tune.arm_ext_he) out.comp = extComp(G);
  return out;
}
/** A component behind the plate hit, with chance crit_ch × k (k: how cleanly it got through), or null. */
function rollComp(e, G, k) {
  if (ENEMY[e.kind] && ENEMY[e.kind].inert) return null; // a fuel depot has no crew or gun
  if (rng() >= tune.arm_crit * k) return null;
  const Z = COMP_ZONES[G.box === 't' ? 't' : G.face === 's' ? (G.y < 0.4 ? 'hsl' : 'hsh') : 'h' + G.face] || COMP_ZONES.hsh;
  let sum = 0; for (const z of Z) sum += z[1];
  let x = rng() * sum; for (const [c, w] of Z) { x -= w; if (x <= 0) return c === 'crew' ? ['driver', 'gunner', 'commander'][Math.floor(rng() * 3)] : c; }
  return Z[0][0];
}
/** An outside part a round that did not get through can still break: the tracks low on the hull, the gun on the turret. */
function extComp(G) { return G.box === 't' ? 'gun' : (G.face === 's' || G.face === 'f') && G.y < 0.45 ? 'tracks' : null; }

// ---- Components ---------------------------------------------------------------------------------------------------
/** The components' state of e, made on first need: levels 0 whole, 1 damaged, 2 wrecked; timers for repairs. */
function cmpOf(e) { return e.cmp || (e.cmp = { tracks: 0, engine: 0, gun: 0, driver: 0, gunner: 0, commander: 0, tracksT: 0, gunT: 0 }); }
/** Component c of e hit by a round from src: its effect, its label, the crew's word on our tank. */
function armourComp(e, c, src) {
  const C = cmpOf(e), own = e.kind === 'tank', top = own && !tune.arm_own_wreck ? 1 : 2; // iteration 195: our engine and gun only damaged
  C.hitT = state.t; C.hitC = c;
  if (c === 'ammo') {
    const p = own ? tune.arm_ammo_boom_own : tune.arm_ammo_boom;
    if (rng() < p) { floatText(e.x, e.y + 4, e.z, 'SANTABARBARA!', '#ff5a3a'); blastFx(e.x, e.y + 1.5, e.z, 4); for (let i = 0; i < 6; i++) state.fx.push({ kind: 'smoke', x: e.x, y: e.y + 2, z: e.z, t: -i * 0.1, life: 3, s: 2, rise: 8, col: 0xff8030 }); return 'boom'; }
    if (own) { for (const k of SHELL_IDS) state.ammo[k] = Math.floor((state.ammo[k] || 0) * 0.7); say('Equipaggio', 'Colpite le munizioni! Ne abbiamo perse un terzo.', '#ff9a7a'); }
    floatText(e.x, e.y + 3.6, e.z, COMP_NAME.ammo, '#ffd36a'); return 'hurt';
  }
  if (c === 'fuel' || c === 'engine') {
    if (c === 'engine') C.engine = Math.min(top, C.engine + 1);
    if (rng() < (c === 'fuel' ? tune.arm_fuel_fire : tune.arm_engine_fire)) { e.burnT = state.t + tune.arm_burn_s; e.burnSrc = src; }
    if (own) say('Equipaggio', c === 'fuel' ? 'Serbatoio colpito!' : C.engine >= 2 ? 'Motore distrutto, siamo fermi!' : 'Motore colpito, perdiamo potenza!', '#ff9a7a');
  } else if (c === 'tracks') {
    const fix = own ? tune.arm_own_track_fix_s : tune.arm_track_fix_s;
    C.tracks = 1; C.tracksT = state.t + fix;
    if (own) say('Equipaggio', 'Cingolo rotto! Andiamo piano, lo rimettiamo in ' + Math.round(fix) + ' s.', '#ff9a7a');
  } else if (c === 'gun') {
    const jam = own ? tune.arm_own_gun_jam_s : tune.arm_gun_jam_s;
    C.gun = Math.min(top, C.gun + 1); C.gunT = state.t + jam;
    if (own) say('Equipaggio', C.gun >= 2 ? 'Cannone distrutto! Resta la coassiale.' : 'Cannone colpito, inceppato per ' + Math.round(jam) + ' s.', '#ff9a7a');
  } else if (c === 'driver' || c === 'gunner' || c === 'commander') {
    C[c] = Math.min(2, C[c] + 1);
    if (own) say('Equipaggio', { driver: 'Pilota ferito: sterziamo piano.', gunner: 'Cannoniere ferito: la torretta è lenta.', commander: 'Capocarro ferito: la radio arriva meno lontano.' }[c], '#ff9a7a');
  }
  if (own) state.stats = null; // tankStats again, with the damage in
  floatText(e.x, e.y + 3.6, e.z, COMP_NAME[c] || c, '#ffd36a');
  return 'hurt';
}
/** A crewman's share of his job left: 1 whole, arm_crew_k wounded, its square at worst. */
function crewK(lv) { return lv <= 0 ? 1 : lv === 1 ? tune.arm_crew_k : tune.arm_crew_k * tune.arm_crew_k; }
/** The speed share of vehicle e its components leave: 0 with a broken track or a wrecked engine (our tank: arm_own_track_k on a broken track). */
function cmpSpeedK(e) {
  const C = e.cmp; if (!C) return 1;
  let trk = 1;
  if (C.tracks && state.t < C.tracksT) { if (e.kind !== 'tank') return 0; trk = tune.arm_own_track_k; }
  return trk * (C.engine >= 2 ? 0 : C.engine === 1 ? tune.arm_engine_k : 1) * (C.driver ? 0.5 + 0.5 * crewK(C.driver) : 1);
}
/** True while e's gun cannot fire: jammed for a while after a hit, or wrecked. */
function gunDown(e) { const C = e.cmp; return !!C && (C.gun >= 2 || (C.gun === 1 && state.t < C.gunT)); }
/** True while our tank's gun is down; the gunner says so, now and then, when the trigger is pulled. */
function gunJamSay(tk) {
  if (!gunDown(tk)) return false;
  if (state.t - (state.jamGunSay || -9) > 2.5) { state.jamGunSay = state.t; const C = tk.cmp; floatText(tk.x, tk.y + 4, tk.z, C.gun >= 2 ? 'cannone distrutto' : 'cannone inceppato ' + Math.ceil(C.gunT - state.t) + ' s', '#ff9a7a'); }
  return true;
}
/** Our tank's numbers with its components' damage (tankStats calls it last). */
function applyTankCmp(s) {
  const C = state.tank && state.tank.cmp; if (!C) return s;
  const k = cmpSpeedK(state.tank); s.speed *= k; s.reverse *= k;
  s.turn *= crewK(C.driver); s.turret *= crewK(C.gunner); s.radio *= C.commander ? 0.5 + 0.5 * crewK(C.commander) : 1;
  return s;
}
/** Each step: tracks back on when their time is up, a burning engine eats its vehicle and smokes. */
on('playStep', () => {
  for (const e of state.ents) {
    if (!e.alive || !e.veh) continue;
    const C = e.cmp;
    if (C && C.tracks && state.t >= C.tracksT) { C.tracks = 0; if (e.kind === 'tank') { state.stats = null; say('Equipaggio', 'Cingolo a posto, possiamo muoverci.', '#9fe3a0'); } }
    if (e.cmp && e.kind === 'tank' && C.gun === 1 && state.t >= C.gunT && !C.gunSaid) { C.gunSaid = true; }
    if (C && C.engine && rng() < STEP * 1.5) state.fx.push({ kind: 'smoke', x: e.x, y: e.y + 1.8, z: e.z, t: 0, life: 2.4, s: 0.6, rise: 3, col: 0x3a3430, heat: 0.4 });
    if (e.burnT && state.t < e.burnT) {
      if (rng() < STEP * 6) state.fx.push({ kind: 'smoke', x: e.x + (rng() - 0.5), y: e.y + 1.6, z: e.z + (rng() - 0.5), t: 0, life: 0.6, s: 0.5, rise: 1.6, col: 0xff7a20 });
      dmgTo(e, tune.arm_burn_dps * STEP, 'collapse', e.burnSrc || null);
    }
  }
});

// ---- The odds, for the reticle and the shooting gallery ------------------------------------------------------------
/**
 * The odds of a round of profile D fired from point `from` (x, y, z) at vehicle e, with no dice: the plate it would
 * meet aiming at the hull's centre, its effective thickness, the chance it glances off and the chance it gets through.
 * { face, box, mm, eff, pRic, pPen, side }.
 */
function armourOdds(e, D, from, cal, aimAt, src) {
  const C = aimAt || boxCentre(e, 'h'), d = unit3(C[0] - from.x, C[1] - from.y, C[2] - from.z);
  let F = firstBox(e, [C[0] - d[0] * 12, C[1] - d[1] * 12, C[2] - d[2] * 12], d); if (!F) return null;
  // hull-down toward the shooter (src): the round meets the turret, as armourGeom has it
  if (src && F.B.box === 'h' && F.h.face !== 't' && armourOf(e).t && typeof hullDown === 'function' && hullDown(e, src)) {
    const T = boxCentre(e, 't'), dt3 = unit3(T[0] - from.x, T[1] - from.y, T[2] - from.z), Ft = firstBox(e, [T[0] - dt3[0] * 12, T[1] - dt3[1] * 12, T[2] - dt3[2] * 12], dt3, 't'); if (Ft) F = Ft;
  }
  const pl = F.B.P[F.h.face] || [10, 0], n = plateNormal(F.h.face, pl[1] * Math.PI / 180, F.h.sx), Dl = F.h.D;
  const theta = Math.acos(Math.min(1, Math.abs(Dl[0] * n[0] + Dl[1] * n[1] + Dl[2] * n[2])));
  const G = { box: F.B.box, face: F.h.face, mm: pl[0] * tune.arm_scale };
  const mm = ownPlate(e, G, D.dtype), dt = D.dtype, pierce = dt === 'ap' || dt === 'heat';
  const thn = Math.max(0, theta - (dt === 'ap' ? tune.arm_norm_ap * Math.PI / 180 : 0)), eff = mm / Math.max(0.1, Math.cos(thn));
  let pRic = 0, pPen;
  if (pierce) {
    const ang = (dt === 'ap' ? tune.arm_ric_ap : tune.arm_ric_heat) * Math.PI / 180, w = 5 * Math.PI / 180;
    pRic = (cal || 50) >= 3 * mm ? 0 : Math.max(0, Math.min(1, (theta - (ang - w)) / (2 * w)));
    const v = tune.arm_pen_var; pPen = v > 0 ? Math.max(0, Math.min(1, (D.pen * (1 + v) - eff) / (2 * v * D.pen))) : D.pen >= eff ? 1 : 0;
  } else pPen = D.pen >= eff ? 1 : 0;
  return { face: G.face, box: G.box, side: FACE_SIDE[G.face], mm, eff, theta, pRic, pPen: (1 - pRic) * pPen };
}
