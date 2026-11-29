// PROTOTYPE - NOT FOR PRODUCTION
// Question: guidare il carro, anticipare la torretta lenta e dirigere squadre fragili entro il raggio radio su un terreno che si sbriciola è divertente per un run da 15-20 minuti?
// Date: 2026-11-29
// The workshop's showcase (iteration 96): the command vehicle in 3D on a stand in the middle of the vehicle screen,
// with every upgrade's look on it, the ones hidden in play too (the director: "Sì, provvisori"). It turns by
// itself; the mouse drags it round and the wheel zooms. With the mouse on a purchase the vehicle turns to that part
// and blinks between now and after. Drawn in its own small scene into a window of the screen, like the models
// sheet (js/models.js), so the battlefield behind does not matter.
'use strict';

const SHOW = { scene: null, cam: null, holder: null, cache: new Map(), yaw: 0.7, pitch: 0.38, zoom: 1, drag: null, last: 0 };
const SHOW_CACHE_MAX = 16;

/** The showcase's scene: warm studio lights, a dark backdrop and a stand. */
function showScene() {
  if (SHOW.scene) return SHOW.scene;
  const s = new THREE.Scene(); modelsLights(s, 0x2b221c); // js/models.js
  const ped = new THREE.Mesh(new THREE.CylinderGeometry(1, 1.03, 0.2, 48), new THREE.MeshLambertMaterial({ color: 0x4a3c2e }));
  ped.position.y = -0.1; s.add(ped);
  const rim = new THREE.Mesh(new THREE.RingGeometry(0.97, 1.0, 48), new THREE.MeshBasicMaterial({ color: 0xc89048, side: THREE.DoubleSide }));
  rim.rotation.x = -Math.PI / 2; rim.position.y = 0.005; s.add(rim);
  SHOW.ped = ped; SHOW.rim = rim; SHOW.holder = new THREE.Group(); s.add(SHOW.holder);
  SHOW.cam = new THREE.PerspectiveCamera(30, 1, 0.1, 400);
  SHOW.scene = s; return s;
}

/**
 * What the mouse is on, as a change to try: { apply, label } (apply() changes the state and returns its undo),
 * or null. hot: the vehicle screen's hover key ('std:radio', 'sys:cage', 'w:c75').
 */
function showTry(hot) {
  if (!hot) return null;
  if (hot.startsWith('std:')) {
    const id = hot.slice(4), S = STD[id], l = lvl(id); if (!S || l >= stdMax()) return null;
    const same = String(S.look[Math.min(l + 1, S.look.length - 1)]) === String(S.look[Math.min(l, S.look.length - 1)]);
    return { label: S.name + ' livello ' + (l + 1) + (same ? ': stesso aspetto del livello ' + l : ''), apply() { state.lv[id] = l + 1; return () => { state.lv[id] = l; }; } };
  }
  if (hot.startsWith('sys:')) {
    const id = hot.slice(4), S = SYSTEMS[id]; if (!S || modOn(id)) return null;
    return { label: S.name + (S.look ? '' : ': non ha ancora un aspetto sul mezzo'), apply() { state.systems.push(id); return () => { state.systems.pop(); }; } };
  }
  if (hot.startsWith('w:')) {
    const id = hot.slice(2), w0 = state.weapon; if (!WEAPONS[id] || id === w0) return null;
    return { label: WEAPONS[id].name, apply() { state.weapon = id; return () => { state.weapon = w0; }; } };
  }
  return null;
}

/** The vehicle as fitted now (with change T tried on it), every look on; kept while nothing changes. */
function showModel(T) {
  let undo = null; if (T) { undo = T.apply(); state.stats = null; }
  try {
    const key = [state.hull, JSON.stringify(state.lv || {}), (state.systems || []).join(','), state.weapon, ASSETS.gen, state.lookKey].join('|');
    let M = SHOW.cache.get(key);
    if (!M) {
      const g = makeCommandModel(true); // js/view.js
      const u = g.userData; if (u.ring) g.remove(u.ring); // the selection ring (hidden) would count in the vehicle's size
      g.updateMatrixWorld(true);
      const box = new THREE.Box3().setFromObject(g), c = box.getCenter(new THREE.Vector3());
      g.position.set(-c.x, -box.min.y, -c.z); g.updateMatrixWorld(true); // centred on the stand, on its top
      const B = o => o ? new THREE.Box3().setFromObject(o) : null;
      M = { g, size: box.getSize(new THREE.Vector3()), at: showAnchors(B(u.hull) || new THREE.Box3().setFromObject(g), B(u.turret), B(u.gun)) };
      SHOW.cache.set(key, M);
      if (SHOW.cache.size > SHOW_CACHE_MAX) SHOW.cache.delete(SHOW.cache.keys().next().value);
    }
    return M;
  } finally { if (undo) { undo(); state.stats = null; } }
}

/** Where each standard system sits on the model, in the showcase's frame (the gun along +z), from the hull's, turret's and gun's boxes. */
function showAnchors(hb, tb, gb) {
  const V = (x, y, z) => new THREE.Vector3(x, y, z), lerp = (a, b, k) => a + (b - a) * k;
  const hc = hb.getCenter(V()), y = k => lerp(hb.min.y, hb.max.y, k);
  const tc = tb ? tb.getCenter(V()) : V(hc.x, hb.max.y, hc.z); tb = tb || new THREE.Box3(tc.clone(), tc.clone());
  const gc = gb ? gb.getCenter(V()) : V(tc.x, tc.y, tb.max.z); gb = gb || new THREE.Box3(gc.clone(), gc.clone());
  return {
    turret: V(tc.x, tb.max.y, tc.z),
    stab: V(tb.max.x, tc.y, tc.z),
    gun: V(gc.x, gc.y, gb.max.z - 0.1),
    coax: V(lerp(tc.x, tb.max.x, 0.35), gc.y, tb.max.z),
    radio: V(lerp(tc.x, tb.min.x, 0.6), tb.max.y, lerp(tc.z, tb.min.z, 0.8)),
    armor: V(hc.x, y(0.55), lerp(hc.z, hb.max.z, 0.92)),
    engine: V(hc.x, y(0.75), lerp(hc.z, hb.min.z, 0.88)),
    tracks: V(hb.max.x, y(0.2), hc.z),
    bay: V(lerp(hc.x, hb.min.x, 0.45), y(0.85), lerp(hc.z, hb.min.z, 0.5)),
  };
}

/** The shortest turn from angle a to angle b. */
function showTurn(a, b) { return Math.atan2(Math.sin(b - a), Math.cos(b - a)); }

/**
 * Draws the showcase into the screen window x, y, w, h (the 2D canvas is cleared there so the 3D shows) and
 * returns where each standard system's anchor falls on the screen, { id: [x, y] }. hot: the hover key of the
 * last frame; live: in the workshop, where the purchase under the mouse is tried on.
 */
function drawShowcase(x, y, w, h, hot, live) {
  if (!R3.ready) return {};
  const now = performance.now(), dt = Math.min(0.1, (now - (SHOW.last || now)) / 1000); SHOW.last = now;
  const inside = MS.x >= x && MS.x <= x + w && MS.y >= y && MS.y <= y + h;
  // the mouse: drag turns, the wheel zooms
  if (MS.l && inside && !SHOW.drag) SHOW.drag = { x: MS.x, y: MS.y, yaw: SHOW.yaw, pitch: SHOW.pitch };
  if (!MS.l) SHOW.drag = null;
  if (SHOW.drag) { SHOW.yaw = SHOW.drag.yaw - (MS.x - SHOW.drag.x) * 0.012; SHOW.pitch = Math.max(0.08, Math.min(1.2, SHOW.drag.pitch + (MS.y - SHOW.drag.y) * 0.008)); }
  if (inside && MS.wheel) { SHOW.zoom = Math.max(0.55, Math.min(1.8, SHOW.zoom * (MS.wheel > 0 ? 0.9 : 1.1))); MS.wheel = 0; }
  const T = live ? showTry(hot) : null, base = showModel(null), tried = T ? showModel(T) : null;
  const sid = hot && hot.startsWith('std:') ? hot.slice(4) : null, aim = sid && base.at[sid];
  if (!SHOW.drag) {
    if (aim && Math.hypot(aim.x, aim.z) > 0.6) SHOW.yaw += showTurn(SHOW.yaw, Math.atan2(aim.x, aim.z)) * Math.min(1, dt * 4); // the part turns to the viewer
    else if (!inside) SHOW.yaw += dt * 0.3;
  }
  // the model on show: with a try, it blinks between after (longer) and now
  const s = showScene(), M = tried && (now / 1000) % 1.2 < 0.8 ? tried : base;
  if (SHOW.shown !== M.g) { SHOW.holder.clear(); SHOW.holder.add(M.g); SHOW.shown = M.g; }
  const R = Math.max(base.size.x, base.size.z) * 0.56;
  SHOW.ped.scale.set(R, 1, R); SHOW.rim.scale.set(R, R, 1);
  // the camera: on a circle round the stand, far enough for the whole vehicle to fit
  const cam = SHOW.cam, d = Math.max(base.size.x, base.size.z, base.size.y * 1.6) * 1.75 / SHOW.zoom, cy = base.size.y * 0.45;
  cam.aspect = w / h; cam.updateProjectionMatrix();
  cam.position.set(Math.sin(SHOW.yaw) * Math.cos(SHOW.pitch) * d, cy + Math.sin(SHOW.pitch) * d, Math.cos(SHOW.yaw) * Math.cos(SHOW.pitch) * d);
  cam.lookAt(0, cy * 0.8, 0); cam.updateMatrixWorld();
  vehWeatherSync();
  const r = R3.renderer, k = (parseInt(R3.gl.style.width) || W) / W;
  r.setScissorTest(true);
  r.setViewport(x * k, (H - y - h) * k, w * k, h * k); r.setScissor(x * k, (H - y - h) * k, w * k, h * k);
  r.render(s, cam);
  r.setScissorTest(false); r.setViewport(0, 0, W * k, H * k);
  ctx.clearRect(x, y, w, h);
  rrect(x, y, w, h, 6, null, '#8a6a40');
  // what is on show, and how to move it
  text(T ? 'Prova: ' + T.label : 'Trascina per girarlo · rotella per lo zoom', x + w / 2, y + h - 12, 13, T ? '#ffe08a' : HC.dim);
  if (T) text(M === tried ? 'DOPO' : 'ORA', x + 10, y + 14, 13, M === tried ? '#ffe08a' : HC.dim, 'left');
  // the anchors on the screen
  const out = {};
  for (const [id, p] of Object.entries(base.at)) { const v = p.clone().project(cam); out[id] = [x + (v.x + 1) / 2 * w, y + (1 - v.y) / 2 * h]; }
  return out;
}
