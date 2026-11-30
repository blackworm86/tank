// PROTOTYPE - NOT FOR PRODUCTION
// Question: guidare il carro, anticipare la torretta lenta e dirigere squadre fragili entro il raggio radio su un terreno che si sbriciola è divertente per un run da 15-20 minuti?
// Date: 2026-11-30
// Hull-down (iteration 152, design/vehicle-modules-v2.md; the director approved "mezzi in scafo coperto, nemici e alleati"):
// a vehicle standing still behind a crest, a bank of rock or a low wall shows only its turret to the shooter on the
// other side and takes hd_taken of each hit. Enemy armour and our own vehicles look for such a spot when they fight
// from a standing position; the command tank gets it too, wherever the player stops it.
'use strict';

/** True when, seen from the direction (ax,az), the ground 2.5-4.5 m ahead of (x,z) rises hd_min-hd_max above y: a crest the gun clears. */
function hullDownAt(x, z, y, ax, az) {
  const L = Math.hypot(ax, az); if (L < 1) return false;
  const ux = ax / L, uz = az / L;
  for (let d = 2.5; d <= 4.5; d += 1) {
    const r = hAt(x + ux * d, z + uz * d) - y;
    if (r >= tune.hd_min && r <= tune.hd_max) return true;
  }
  return false;
}
/** True while vehicle e stands still hull-down toward src (a shooter, or a point). */
function hullDown(e, src) {
  if (!e || !e.veh || !src || !e.alive) return false;
  if (e.kind === 'tank' ? Math.abs(e.speed || 0) > 0.5 : e.moving) return false;
  return hullDownAt(e.x, e.z, e.y, src.x - e.x, src.z - e.z);
}
/**
 * The nearest spot within r of vehicle e where it is hull-down toward T and its gun (hd_gun_h up) still sees T,
 * a hull fits and it can drive there. Null when there is none.
 */
function hullDownSpot(e, T, r) {
  let best = null, bs = 1e9;
  const hd = Math.atan2(T.x - e.x, T.z - e.z);
  for (let dz = -r; dz <= r; dz += 1.5) for (let dx = -r; dx <= r; dx += 1.5) {
    const x = e.x + dx, z = e.z + dz, d = Math.hypot(dx, dz); if (d > r) continue;
    const ix = Math.floor(x), iz = Math.floor(z);
    if (!inMap(ix, iz) || !walkable(ix, iz) || shallow(x, z) || hardNear(ix, iz)) continue;
    const y = hAt(x, z); if (Math.abs(y - e.y) > 3) continue;
    if (Math.hypot(T.x - x, T.z - z) < 10 || !hullDownAt(x, z, y, T.x - x, T.z - z)) continue;
    if (!vehFits({ x, z, rad: e.rad }, x, z, hd)) continue;
    if (!lineClear(x, y + tune.hd_gun_h, z, T.x, (T.y || hAt(T.x, T.z)) + 1.2, T.z)) continue;
    const s = d + Math.abs(Math.hypot(T.x - x, T.z - z) - Math.hypot(T.x - e.x, T.z - e.z)) * 0.3;
    if (s < bs) { bs = s; best = { x, z }; }
  }
  return best;
}
/**
 * A vehicle that fights from where it stands (enemy armour at its standoff, our vehicles holding) moves to a
 * hull-down spot toward T when it is not in one, at most every hd_rethink seconds. True while it drives there.
 */
function seekHullDown(e, T) {
  if (!tune.hd_on || !T || !e.veh || hullDown(e, T)) return false;
  if (e.hdGo && e.moving && state.t - e.hdT < 8) return true;
  if (state.t - (e.hdT || -99) < tune.hd_rethink) return false;
  e.hdT = state.t; e.hdGo = false;
  const sp = hullDownSpot(e, T, tune.hd_seek);
  if (!sp || Math.hypot(sp.x - e.x, sp.z - e.z) < 1.2) return false;
  setDest(e, sp.x, sp.z); e.hdGo = true; return true;
}
/** Our vehicles in a squad, holding or done moving and in a fight: to a hull-down spot toward who shoots at them. */
function alliedHullDown() {
  if (!tune.hd_on || state.test) return;
  for (const v of state.ents) {
    if (!v.alive || v.team !== 0 || !v.veh || v === state.tank || !v.squad || v.inert) continue;
    const o = v.squad.order; if (!o || !(o.t === 'hold' || (o.t === 'move' && o.done))) continue;
    const foe = v.target && v.target.alive ? v.target : v.shotBy && v.shotBy.alive && state.t - (v.shotT || -99) < 10 ? v.shotBy : null;
    if (!foe) continue;
    if (!v.hdHome) v.hdHome = { x: v.x, z: v.z }; // it never wanders off the spot it was sent to
    if (Math.hypot(v.x - v.hdHome.x, v.z - v.hdHome.z) > tune.hd_seek + 2) continue;
    seekHullDown(v, foe);
  }
}
on('playStep', () => {
  if (!state.tank) return;
  if ((state.hdTick = (state.hdTick || 0) + 1) % 30) return; // twice a second
  alliedHullDown();
  for (const v of state.ents) if (v.veh && v.team === 0 && v.hdHome && !(v.squad && v.squad.order && (v.squad.order.t === 'hold' || v.squad.order.done))) v.hdHome = null; // a new order: a new spot
  const tk = state.tank; // the first time the command tank stands hull-down under fire, the radio says what it gains
  if (!state.hdTold && tk.alive && tk.shotBy && state.t - (tk.shotT || -99) < 3 && hullDown(tk, tk.shotBy)) { state.hdTold = true; say('Radio', 'Scafo coperto: dietro una cresta il carro mostra solo la torretta e prende meno colpi.', '#9fe3a0'); }
});
