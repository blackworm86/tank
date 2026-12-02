// PROTOTYPE - NOT FOR PRODUCTION
// Rustline Commander - models.js: the vehicle kit (design/models-plan.md, phases 2-3, started with the command APC).
// A model is built in real metres from parts (boxes, side profiles pushed out across the hull, cylinders, domes,
// beams between two points), merged into one mesh per moving part (hull, turret, gun) with the colours in the
// vertices, weathered by a shader (faded paint, rust patches and runs, chips, mud low down, dust on top) and drawn
// at the config's vehicle scale (model_veh_scale, rule V1: real proportions, the game's readable sizes).

/** A small rng for looks only, never the gameplay rng(): the same seed, the same vehicle (rule V9). */
function lookRng(seed) {
  let s = Math.imul(seed | 0 || 1, 2654435761) | 0;
  return () => { s = (s + 0x6D2B79F5) | 0; let t = Math.imul(s ^ (s >>> 15), s | 1); t ^= t + Math.imul(t ^ (t >>> 7), t | 61); return ((t ^ (t >>> 14)) >>> 0) / 4294967296; };
}

/**
 * A kit: parts in metres, each with a colour, merged into one geometry with flat faces. r: the look's rng;
 * jit: how much each part's colour strays (faded paint, replaced parts); y0: the kit's height over the ground,
 * so the shader puts the mud low down whatever group the kit is drawn in.
 */
function kitNew(r, jit = 0.06, y0 = 0) {
  const pos = [], col = [], gy = [], c = new THREE.Color(), M = new THREE.Matrix4(), Q = new THREE.Quaternion(), E = new THREE.Euler(), V = new THREE.Vector3(), ONE = new THREE.Vector3(1, 1, 1);
  function put(g, hex, x, y, z, q) {
    M.compose(V.set(x, y, z), q || Q.identity(), ONE);
    const n = g.index ? g.toNonIndexed() : g; n.applyMatrix4(M);
    c.setHex(hex); const k = 1 + (r() - 0.5) * 2 * jit, P = n.attributes.position;
    for (let i = 0; i < P.count; i++) { pos.push(P.getX(i), P.getY(i), P.getZ(i)); col.push(c.r * k, c.g * k, c.b * k); gy.push(P.getY(i) + y0); }
    if (n !== g) n.dispose(); g.dispose();
  }
  const rot = (rx, ry, rz) => new THREE.Quaternion().setFromEuler(E.set(rx || 0, ry || 0, rz || 0));
  return {
    /** A box w (x) by h (y) by l (z), centred at x, y, z, turned by rx, ry, rz. */
    box(w, h, l, hex, x, y, z, rx, ry, rz) { put(new THREE.BoxGeometry(w, h, l), hex, x, y, z, rot(rx, ry, rz)); },
    /**
     * Paint or a thin sheet on a surface, two triangles: w (x) by l (z) facing +y, turned like a box (stripes,
     * slats, bolt heads, grousers). face: 'up' (+y), 'l'/'r' (+x/-x), 'f'/'b' (+z/-z), then rx, ry, rz.
     */
    flat(w, l, hex, x, y, z, face = 'up', rx, ry, rz) {
      const g = new THREE.PlaneGeometry(w, l); g.rotateX(-Math.PI / 2);
      if (face === 'l') g.rotateZ(-Math.PI / 2); else if (face === 'r') g.rotateZ(Math.PI / 2); else if (face === 'f') g.rotateX(Math.PI / 2); else if (face === 'b') g.rotateX(-Math.PI / 2);
      put(g, hex, x, y, z, rot(rx, ry, rz));
    },
    /** A cylinder along 'x', 'y' or 'z', centred; r2 the radius at its far (+axis) end; seg its sides. */
    cyl(r1, len, hex, x, y, z, ax = 'y', seg = 10, r2 = r1) {
      const g = new THREE.CylinderGeometry(r2, r1, len, seg);
      if (ax === 'x') g.rotateZ(-Math.PI / 2); else if (ax === 'z') g.rotateX(Math.PI / 2);
      put(g, hex, x, y, z);
    },
    /** Half a sphere, flattened to sy, its flat face down at y. */
    dome(rad, sy, hex, x, y, z, seg = 12) { const g = new THREE.SphereGeometry(rad, seg, 4, 0, Math.PI * 2, 0, Math.PI / 2); g.scale(1, sy, 1); put(g, hex, x, y, z); },
    /** A side profile [[z, y], ...] pushed out w wide across the hull, centred on x: hulls with sloped plates. */
    prism(profile, w, hex, x = 0) {
      const sh = new THREE.Shape(profile.map(p => new THREE.Vector2(p[0], p[1])));
      const g = new THREE.ExtrudeGeometry(sh, { depth: w, bevelEnabled: false, steps: 1 });
      g.rotateY(-Math.PI / 2); g.translate(x + w / 2, 0, 0); put(g, hex, 0, 0, 0);
    },
    /** A bar t thick (and tw wide) from point a to point b [x, y, z]: track runs, rails, ropes, guards. */
    beam(a, b, t, hex, tw = t) {
      const d = new THREE.Vector3(b[0] - a[0], b[1] - a[1], b[2] - a[2]), L = d.length(); if (L < 1e-4) return;
      put(new THREE.BoxGeometry(tw, t, L), hex, (a[0] + b[0]) / 2, (a[1] + b[1]) / 2, (a[2] + b[2]) / 2, new THREE.Quaternion().setFromUnitVectors(new THREE.Vector3(0, 0, 1), d.divideScalar(L)));
    },
    /** The merged geometry (flat normals, colours, the height over the ground for the shader's mud). */
    geo() {
      const G = new THREE.BufferGeometry();
      G.setAttribute('position', new THREE.Float32BufferAttribute(pos, 3));
      G.setAttribute('color', new THREE.Float32BufferAttribute(col, 3));
      G.setAttribute('aGY', new THREE.Float32BufferAttribute(gy, 1));
      G.computeVertexNormals(); return G;
    },
    tris() { return pos.length / 9; },
  };
}

/**
 * Rule V6 (a dead world) on the vehicles: the shader fades the paint, rusts it in patches and in runs down the
 * sides, chips it to the bare steel, muds the running gear and the lower hull, dusts what faces up. It works in the
 * model's own space, so the rust stays put on a moving hull. The amounts are config (veh_rust and the rest).
 */
function vehWeatherShader(sh) {
  const U = { uRust: 'veh_rust', uChip: 'veh_chip', uGrime: 'veh_grime', uDull: 'veh_dull' };
  for (const k in U) sh.uniforms[k] = { value: tune[U[k]] };
  R3.vehShader = sh; R3.vehU = U;
  sh.vertexShader = sh.vertexShader.replace('#include <common>', '#include <common>\nattribute float aGY; varying vec3 vOP; varying vec3 vON; varying float vGY;')
    .replace('#include <begin_vertex>', '#include <begin_vertex>\nvOP = position; vON = normal; vGY = aGY;');
  sh.fragmentShader = sh.fragmentShader.replace('#include <common>', `#include <common>
    uniform float uRust; uniform float uChip; uniform float uGrime; uniform float uDull; varying vec3 vOP; varying vec3 vON; varying float vGY;
    float vh(vec3 p) { return fract(sin(dot(p, vec3(12.9898, 78.233, 37.719))) * 43758.5453); }
    float vn(vec3 p) { vec3 i = floor(p), f = fract(p); f = f * f * (3.0 - 2.0 * f);
      return mix(mix(mix(vh(i), vh(i + vec3(1, 0, 0)), f.x), mix(vh(i + vec3(0, 1, 0)), vh(i + vec3(1, 1, 0)), f.x), f.y),
                 mix(mix(vh(i + vec3(0, 0, 1)), vh(i + vec3(1, 0, 1)), f.x), mix(vh(i + vec3(0, 1, 1)), vh(i + vec3(1, 1, 1)), f.x), f.y), f.z); }`)
    .replace('#include <color_fragment>', `#include <color_fragment>
    {
      vec3 col = diffuseColor.rgb;
      float L = dot(col, vec3(0.299, 0.587, 0.114)), sat = max(col.r, max(col.g, col.b)) - min(col.r, min(col.g, col.b));
      col = mix(col, vec3(L) * vec3(1.04, 1.0, 0.9), uDull);                       // faded
      float paint = smoothstep(0.03, 0.12, sat);                                      // only paint rusts and chips, not rubber or steel
      float n = vn(vOP * 2.3) * 0.6 + vn(vOP * 5.1 + 7.0) * 0.4, nf = vn(vOP * 6.5 + 3.0) * 0.6 + vn(vOP * 14.0) * 0.4;
      float rr = smoothstep(0.7, 0.84, nf) * smoothstep(0.45, 0.7, n) * uRust;        // rust in small patches, where the paint is already bad
      if (abs(vON.y) < 0.55) {                                                        // runs down the sides
        float al = dot(vOP.xz, vec2(-vON.z, vON.x));
        rr = max(rr, smoothstep(0.66, 0.9, vn(vec3(al * 9.0, vOP.y * 0.8, 3.0))) * smoothstep(0.4, 0.75, vn(vec3(al * 1.3, vOP.y * 1.7, 9.0))) * uRust * 0.7);
      }
      col = mix(col, mix(vec3(0.24, 0.09, 0.035), vec3(0.45, 0.19, 0.07), vn(vOP * 9.0)), rr * paint);
      float ch = smoothstep(0.8, 0.86, vn(vOP * 13.0 + 1.7)) * uChip;                // chips to the bare steel
      col = mix(col, vec3(0.23, 0.22, 0.2), ch * paint);
      col = mix(col, vec3(0.28, 0.23, 0.17), uGrime * (1.0 - smoothstep(0.15, 1.5, vGY)) * (0.55 + 0.45 * n)); // mud low down
      if (vON.y > 0.6) col = mix(col, vec3(0.5, 0.47, 0.39), 0.22 * uGrime * smoothstep(0.45, 0.8, n));         // dust on top
      col *= 0.92 + 0.12 * vn(vOP * 1.1 + 5.0);                                                                   // the paint never quite even
      diffuseColor.rgb = col;
    }`);
}
/** Keeps the vehicle shader's amounts on the config's (they can be tuned live). */
function vehWeatherSync() { const sh = R3.vehShader; if (!sh) return; for (const k in R3.vehU) sh.uniforms[k].value = tune[R3.vehU[k]]; }
function vehMat() { if (!R3.vehMat) { R3.vehMat = new THREE.MeshLambertMaterial({ vertexColors: true }); R3.vehMat.onBeforeCompile = vehWeatherShader; } return R3.vehMat; }
/** A kit made into a mesh on group p. */
function kitMesh(K, p) { const m = new THREE.Mesh(K.geo(), vehMat()); m.castShadow = !CHEAP; p.add(m); m.userData.tris = K.tris(); return m; }

/** The vehicles' colours (rule V6: our side faded olive with grey and rust, never sand or camouflage). */
const VC = {
  paint: 0x5f6b3b, paint2: 0x525d33, wheel: 0x5a643b, rubber: 0x2b2927, track: 0x37332f, steel: 0x6a6b65, plate: 0x7b7c73,
  rust: 0x8a4524, canvas: 0x9d906a, canvas2: 0x807758, duffel: 0x56643b, wood: 0x6e6a44, rope: 0x7a5e3d,
  yel: 0xd0a32e, black: 0x1f1d1b, lens: 0xe6dfb0, red: 0x9c2a20, dark: 0x272523,
};

/**
 * The command APC, in metres, read off its concept (references/concepts/apc-comando/apc-comando-v01.webp; additions
 * from v03 and v04, design/models-plan.md). z forward, x to the vehicle's left, y up from the ground.
 */
const APC_SPEC = {
  len: 6.3, w: 2.9, belly: 0.45, roof: 2.5, spon: 1.2,  // hull length, width over the sponsons, belly, roof, sponsons' underside
  glacisZ: 1.55, noseY: 1.4,                             // the upper glacis: from the roof at z 1.55 down to the nose at 1.4 m (55 degrees from upright, V3)
  lowW: 1.9, lowZ: 2.75,                                 // the lower hull between the tracks; its front plate slopes back to the belly at z 2.75
  wheels: 5, wheelR: 0.37, wheelGap: 1.05, wheelY: 0.4,  // road wheels a side (V2)
  trackX: 1.2, trackW: 0.48, sprocket: [2.72, 0.7, 0.3], idler: [-2.78, 0.52, 0.29], // [z, y, radius]; the drive sprocket in front
  turret: [0.35, -0.35], ringR: 0.72, cupola: [-0.6, 0.95], // the one-man turret off to the left; the commander's cupola front right
};

/**
 * The APC (the command vehicle's 'apc' hull, and the troop carrier): L the autocannon's length in metres;
 * o.command: the command version (o.seed: its looks, V9). Same groups as before: hull, turret, gun.
 */
function makeAPCModel(L = 1.44, o = {}) {
  const A = APC_SPEC, S = tune.model_veh_scale, r = lookRng(o.seed || 1), hz = A.len / 2, R = A.roof;
  const g = new THREE.Group(), hull = new THREE.Group(); hull.scale.setScalar(S); g.add(hull);
  const H = kitNew(r, 0.05);
  // ---- the hull: sponsons over the tracks with a flat roof, the glacis, an upright rear; the lower hull between the tracks
  H.prism([[-hz, A.spon], [hz, A.spon], [hz, A.noseY], [A.glacisZ, R], [-hz, R]], A.w, VC.paint);
  H.prism([[-hz + 0.1, A.belly], [A.lowZ, A.belly], [hz - 0.02, A.spon + 0.02], [-hz + 0.1, A.spon + 0.02]], A.lowW, VC.paint2);
  const gdz = hz - A.glacisZ, gdy = R - A.noseY, gth = Math.atan2(gdy, gdz), gn = [Math.cos(gth), Math.sin(gth)]; // the glacis: slope and outward normal [y, z]
  /** A plate lying on the glacis at fraction t from its top edge. */
  const onGlacis = (t, x, w, l, th, hex) => H.box(w, th, l, hex, x, R - t * gdy + gn[0] * th / 2, A.glacisZ + t * gdz + gn[1] * th / 2, gth);
  for (const s of [-1, 1]) { // the fenders along the sponsons' foot: four lengths, one now and then gone, one bent
    const miss = r() < 0.55 ? Math.floor(r() * 4) : -1, bent = Math.floor(r() * 4);
    for (let i = 0; i < 4; i++) if (i !== miss) H.box(0.1, 0.05, A.len / 4 - 0.04, VC.paint2, s * (A.w / 2 + 0.03), A.spon + 0.02, -hz + (i + 0.5) * A.len / 4, i === bent ? 0.08 : 0, 0, i === bent ? s * 0.12 : 0);
  }
  // ---- the running gear (V2): five road wheels, the drive sprocket in front, the idler behind, the track round them
  for (const s of [-1, 1]) {
    const x = s * A.trackX, tw = A.trackW, [sz, sy, sr] = A.sprocket, [iz, iy, ir] = A.idler;
    for (let i = 0; i < A.wheels; i++) {
      const z = (i - (A.wheels - 1) / 2) * A.wheelGap;
      H.cyl(A.wheelR, tw - 0.06, VC.rubber, x, A.wheelY, z, 'x', 9);           // the wheel (a pair seen as one), its rubber rim
      H.flat(A.wheelR * 1.3, A.wheelR * 1.3, VC.wheel, x + s * (tw / 2 - 0.02), A.wheelY, z, s > 0 ? 'l' : 'r', 0.39); // its disc
      H.flat(0.16, 0.16, VC.steel, x + s * (tw / 2 - 0.01), A.wheelY, z, s > 0 ? 'l' : 'r');                         // the hub
    }
    H.cyl(sr, tw + 0.04, VC.wheel, x, sy, sz, 'x', 8); H.flat(0.2, 0.2, VC.steel, x + s * (tw / 2 + 0.03), sy, sz, s > 0 ? 'l' : 'r', 0.4); // the sprocket
    H.cyl(ir, tw + 0.02, VC.wheel, x, iy, iz, 'x', 8);                                                                                  // the idler
    const top = A.wheelY + A.wheelR + 0.05, t = 0.08;
    H.beam([x, 0.04, -2.3], [x, 0.04, 2.3], t, VC.track, tw);                                        // the run on the ground
    H.beam([x, iy + ir + 0.03, iz], [x, top, -1.6], t, VC.track, tw); H.beam([x, top, -1.6], [x, top, 1.6], t, VC.track, tw); H.beam([x, top, 1.6], [x, sy + sr + 0.03, sz], t, VC.track, tw); // the top run, sagging
    H.beam([x, sy - sr - 0.02, sz + 0.1], [x, 0.04, 2.25], t, VC.track, tw); H.beam([x, iy - ir - 0.02, iz - 0.05], [x, 0.04, -2.25], t, VC.track, tw); // up to the sprocket and the idler
    for (let z = -1.5; z <= 1.55; z += 0.5) H.flat(tw, 0.1, VC.dark, x, top + 0.045, z);   // the shoes' grousers (50 cm links)
  }
  // ---- the front: a welded plate over the glacis, a smaller patch on it, lights in guards, a tow bar, the hazard stripe, shackles
  onGlacis(0.55, -0.15 + (r() - 0.5) * 0.2, 1.7, 0.95, 0.04, VC.plate);
  const glacisFlat = (t, x, w, l, lift, hex) => H.flat(w, l, hex, x, R - t * gdy + gn[0] * lift, A.glacisZ + t * gdz + gn[1] * lift, 'up', gth);
  for (const [dx, dt] of [[-0.95, 0.12], [0.65, 0.12], [-0.95, 0.98], [0.65, 0.98]]) glacisFlat(0.55 + (dt - 0.55) * 0.97, dx * 0.98 - 0.15, 0.07, 0.07, 0.045, VC.dark); // its bolts
  onGlacis(0.3, 0.78, 0.5, 0.42, 0.06, r() < 0.5 ? VC.plate : VC.rust);
  glacisFlat(0.9, 0, A.w - 0.3, 0.22, 0.012, VC.yel); for (let i = 0; i < 4; i++) glacisFlat(0.9, -A.w / 2 + 0.15 + (2 * i + 1.5) * (A.w - 0.3) / 8, (A.w - 0.3) / 8, 0.22, 0.016, VC.black); // the stripe, seen from above (V5)
  H.cyl(0.04, 1.4, VC.rust, 0.0, R - 0.36 * gdy + gn[0] * 0.07, A.glacisZ + 0.36 * gdz + gn[1] * 0.07, 'x', 6);   // a tow bar clamped across
  for (const s of [-1, 1]) {
    const lx = s * 1.12, ly = R + 0.08, lz = A.glacisZ + 0.28;
    H.box(0.38, 0.22, 0.22, VC.paint2, lx, ly, lz);                                                     // the light cluster
    for (const d of [-0.09, 0.09]) H.cyl(0.06, 0.05, VC.lens, lx + d, ly + 0.01, lz + 0.12, 'z', 8);
    H.beam([lx - 0.22, ly - 0.1, lz + 0.18], [lx - 0.22, ly + 0.16, lz + 0.22], 0.03, VC.dark); H.beam([lx + 0.22, ly - 0.1, lz + 0.18], [lx + 0.22, ly + 0.16, lz + 0.22], 0.03, VC.dark); // the guard
    H.beam([lx - 0.22, ly + 0.16, lz + 0.22], [lx + 0.22, ly + 0.16, lz + 0.22], 0.03, VC.dark);
    H.box(0.06, 0.2, 0.06, VC.dark, s * 0.6 - 0.06, 0.8, hz - 0.12, 0.45); H.box(0.06, 0.2, 0.06, VC.dark, s * 0.6 + 0.06, 0.8, hz - 0.12, 0.45); // shackles
    H.box(0.18, 0.05, 0.06, VC.dark, s * 0.6, 0.71, hz - 0.17, 0.45);
  }
  // ---- the roof: the cupola, two engine grilles, the cargo hatch, the cargo lashed on it
  const [cx, cz] = A.cupola;
  H.cyl(0.4, 0.14, VC.paint2, cx, R + 0.07, cz, 'y', 10); H.cyl(0.33, 0.06, VC.paint, cx, R + 0.17, cz, 'y', 10);
  for (let i = 0; i < 4; i++) { const a = -0.9 + i * 0.6; H.box(0.14, 0.09, 0.08, VC.dark, cx + Math.sin(a) * 0.36, R + 0.12, cz + Math.cos(a) * 0.36, 0, a); }
  H.box(0.06, 0.05, 0.3, VC.dark, cx + 0.12, R + 0.22, cz);
  for (const [gz, gl] of [[1.2, 0.5], [0.62, 0.48]]) {
    H.box(0.86, 0.04, gl, VC.dark, 0.72, R + 0.02, gz);
    for (let i = 0; i < 5; i++) H.flat(0.8, 0.05, VC.paint2, 0.72, R + 0.045, gz - gl / 2 + 0.07 + i * (gl - 0.14) / 4);
  }
  H.box(1.4, 0.03, 1.3, VC.paint2, -0.3, R + 0.015, -2.15); H.box(1.42, 0.06, 0.08, VC.dark, -0.3, R + 0.03, -1.52); // the cargo hatch and its hinge
  const cy = R + 0.02, jx = (r() - 0.5) * 0.15;
  H.box(1.0, 0.42, 0.78, VC.canvas, -0.45 + jx, cy + 0.21, -1.75); for (const dz of [-0.39, 0.39]) H.cyl(0.21, 1.0, VC.canvas, -0.45 + jx, cy + 0.21, -1.75 + dz, 'x', 8); // a canvas bundle
  H.box(0.9, 0.36, 0.7, VC.canvas2, -0.5 + jx, cy + 0.18, -2.62); H.cyl(0.18, 0.7, VC.canvas2, -0.95 + jx, cy + 0.18, -2.62, 'z', 8);
  H.cyl(0.17, 0.95, VC.duffel, -0.45 + jx, cy + 0.6, -2.2, 'x', 8);                         // a duffel on top
  if (r() < 0.7) H.cyl(0.15, 0.85, VC.duffel, 0.22, cy + 0.15, -2.55, 'z', 8);
  H.box(0.5, 0.34, 0.45, VC.wood, 0.25, cy + 0.17, -1.65, 0, 0.2);                            // an ammunition crate
  for (const z of [-1.6, -2.7]) {                                                               // the ropes over it all
    const a = [-1.05, cy, z], b = [-0.95, cy + 0.5, z], c = [0.05, cy + 0.5, z], d = [0.15, cy, z];
    H.beam(a, b, 0.035, VC.rope); H.beam(b, c, 0.035, VC.rope); H.beam(c, d, 0.035, VC.rope);
  }
  H.beam([-0.45 + jx, cy + 0.79, -1.4], [-0.45 + jx, cy + 0.79, -2.95], 0.035, VC.rope);
  // the built-in whip aerial (the radio modules add the tall mast at the rear left, HULL_DIM.apc.roofHull)
  H.box(0.16, 0.1, 0.16, VC.dark, 1.15, R + 0.05, -2.65); H.cyl(0.02, o.command === false ? 1.2 : 1.7, VC.dark, 1.15, R + 0.1 + (o.command === false ? 0.6 : 0.85), -2.65, 'y', 5);
  // ---- the sides: welded plates, a jerrycan, rolled bags lashed at the back, the stripe at the rear corner
  for (const s of [-1, 1]) {
    const xs = s * A.w / 2, np = 1 + Math.floor(r() * 2.4);
    for (let i = 0; i < np; i++) {
      const pw = 0.6 + r() * 0.5, ph = 0.42 + r() * 0.28, pz = 0.4 + i * 1.05 + (r() - 0.5) * 0.3, py = 1.65 + r() * 0.35, col = r() < 0.75 ? VC.plate : VC.rust;
      H.box(0.04, ph, pw, col, xs + s * 0.02, py, pz);
      const fc = s > 0 ? 'l' : 'r';
      H.flat(0.05, pw * 0.9, VC.rust, xs + s * 0.042, py - ph / 2 + 0.03, pz, fc);           // rust weeping from its lower edge
      for (const [dy, dz] of [[-1, -1], [1, -1], [-1, 1], [1, 1]]) H.flat(0.05, 0.05, VC.dark, xs + s * 0.043, py + dy * (ph / 2 - 0.06), pz + dz * (pw / 2 - 0.06), fc);
    }
    const jz = -0.85 + (r() - 0.5) * 0.4;                                                         // the jerrycan in its rack
    H.box(0.15, 0.46, 0.34, VC.duffel, xs + s * 0.09, 1.78, jz); H.box(0.04, 0.05, 0.4, VC.dark, xs + s * 0.05, 1.54, jz);
    H.box(0.02, 0.48, 0.05, VC.paint2, xs + s * 0.17, 1.78, jz, 0.62); H.box(0.02, 0.48, 0.05, VC.paint2, xs + s * 0.17, 1.78, jz, -0.62);
    for (const [by, bc] of [[1.72, VC.canvas], [2.1, VC.canvas2]]) H.cyl(0.19, 1.15, bc, xs + s * 0.2, by, -2.15, 'z', 8); // rolled bags
    for (const z of [-2.45]) { H.beam([xs, 2.42, z], [xs + s * 0.42, 2.1, z], 0.03, VC.rope); H.beam([xs + s * 0.42, 2.1, z], [xs + s * 0.42, 1.7, z], 0.03, VC.rope); H.beam([xs + s * 0.42, 1.7, z], [xs, 1.5, z], 0.03, VC.rope); }
    H.flat(1.04, 0.24, VC.yel, xs + s * 0.01, 1.79, -hz + 0.14, s > 0 ? 'l' : 'r'); for (const i of [1, 3]) H.flat(0.26, 0.24, VC.black, xs + s * 0.013, 1.4 + i * 0.26, -hz + 0.14, s > 0 ? 'l' : 'r'); // the stripe
  }
  // ---- the rear (z = -hz): the troop door with its small door, jerrycans, the ladder (v04), stripes, tail lights, tow hooks
  const rz = -hz;
  H.box(1.3, 1.6, 0.06, VC.paint2, 0, 1.3, rz - 0.03); H.box(0.56, 1.05, 0.03, VC.paint, -0.25, 1.35, rz - 0.07);
  H.box(0.05, 0.3, 0.05, VC.dark, 0.15, 1.35, rz - 0.1); for (const hy of [0.7, 1.9]) H.box(0.14, 0.12, 0.08, VC.dark, -0.66, hy, rz - 0.06);
  for (const s of [-1, 1]) {
    H.box(0.34, 0.46, 0.15, VC.duffel, s * 1.15, 1.85, rz - 0.09); H.box(0.05, 0.48, 0.02, VC.paint2, s * 1.15, 1.85, rz - 0.17, 0, 0, 0.62); H.box(0.05, 0.48, 0.02, VC.paint2, s * 1.15, 1.85, rz - 0.17, 0, 0, -0.62);
    H.flat(0.44, 0.36, VC.yel, s * 1.105, 1.0, rz - 0.005, 'b'); for (const i of [1, 3]) H.flat(0.11, 0.36, VC.black, s * (0.94 + i * 0.11), 1.0, rz - 0.008, 'b');
    H.box(0.14, 0.1, 0.05, VC.red, s * 1.28, 2.32, rz - 0.02);
    H.box(0.16, 0.1, 0.18, VC.dark, s * 0.75, 0.62, rz - 0.08);
  }
  for (const lx of [0.72, 1.02]) H.box(0.04, 1.9, 0.04, VC.dark, lx - 0.15, 1.45, rz - 0.12);
  for (let i = 0; i < 6; i++) H.box(0.3, 0.03, 0.03, VC.dark, 0.72, 0.65 + i * 0.32, rz - 0.12);
  kitMesh(H, hull);

  // ---- the turret: a ring, a cast body rounded to a dome, a hatch, periscopes, the mantlet, smoke dischargers
  const tur = new THREE.Group(); tur.position.set(A.turret[0] * S, R * S, A.turret[1] * S); tur.scale.setScalar(S); g.add(tur);
  const T = kitNew(r, 0.04, R);
  T.cyl(A.ringR, 0.1, VC.paint2, 0, 0.05, 0, 'y', 12);
  T.cyl(0.66, 0.38, VC.paint, 0, 0.29, 0, 'y', 12, 0.55);
  T.dome(0.55, 0.5, VC.paint, 0, 0.48, 0, 12);
  T.cyl(0.21, 0.06, VC.paint2, 0.12, 0.75, -0.18, 'y', 10); T.box(0.05, 0.04, 0.26, VC.dark, 0.2, 0.79, -0.18);
  for (const d of [-0.2, 0.2]) T.box(0.13, 0.09, 0.1, VC.dark, d, 0.66, 0.36);
  T.box(0.44, 0.32, 0.3, VC.paint2, 0, 0.34, 0.6);
  for (const s of [-1, 1]) for (let i = 0; i < 2; i++) T.cyl(0.05, 0.22, VC.paint2, s * (0.52 + i * 0.08), 0.42 + i * 0.03, 0.3 - i * 0.14, 'z', 5);
  if (r() < 0.6) T.box(0.38, 0.05, 0.3, VC.plate, -0.3, 0.6, -0.35, -0.3, 0.4);                 // a patch welded on the dome
  kitMesh(T, tur);
  // ---- the autocannon (and its coaxial gun): a muzzle brake (v03)
  const gun = new THREE.Group(); gun.position.set(0, 0.34, 0.72); tur.add(gun);
  const Gk = kitNew(r, 0.03, R + 0.34);
  Gk.cyl(0.09, 0.32, VC.paint2, 0, 0, 0.12, 'z', 8);
  Gk.cyl(0.055, L, VC.steel, 0, 0, L / 2, 'z', 8);
  Gk.cyl(0.085, 0.2, VC.dark, 0, 0, L - 0.06, 'z', 8); Gk.box(0.2, 0.04, 0.06, VC.dark, 0, 0, L - 0.08);
  Gk.cyl(0.025, 0.5, VC.dark, 0.17, -0.03, 0.2, 'z', 6);
  kitMesh(Gk, gun);

  g.userData = { turret: tur, gun, hull, gunZ: 0.72 };
  selRing(g, 3.4);
  return g;
}
/** Triangles in a model's kit meshes (rule V10's budget). */
function modelTris(g) { let n = 0; g.traverse(o => { if (o.isMesh && o.userData.tris) n += o.userData.tris; }); return n; }

// ---- The models sheet (?scene=models): the command APC drawn like its concept sheet, and at the game's scale ----
/**
 * Page 'sheet' (key 1): front, rear, top and side views in true proportion and a three-quarter view with a 1.8 m
 * man, in real metres, laid out like the concept. Page 'game' (key 2): at the game's scales from the game's
 * camera, bare and with the standard systems' looks at levels 1 and 3, by two soldiers.
 */
function renderModels(page) {
  if (!R3.ready) return null;
  vehWeatherSync();
  const r = R3.renderer, k = (parseInt(R3.gl.style.width) || W) / W;
  if (!R3.modS || R3.modGen !== ASSETS.gen) { R3.modS = {}; R3.modGen = ASSETS.gen; } // a model read since: build the views again
  if (!R3.modS[page]) R3.modS[page] = page === 'game' ? modelsGameScene() : page === 'units' ? modelsUnitsScene() : modelsSheetScene();
  const M = R3.modS[page];
  r.setScissorTest(true);
  for (const v of M.views) {
    const [x, y, w, h] = v.rect;
    r.setViewport(x * k, (H - y - h) * k, w * k, h * k); r.setScissor(x * k, (H - y - h) * k, w * k, h * k);
    r.render(M.scene, v.cam);
  }
  r.setScissorTest(false); r.setViewport(0, 0, W * k, H * k);
  return M;
}
function modelsLights(s, bg) {
  s.background = new THREE.Color(bg);
  s.add(new THREE.HemisphereLight(0xfff4e6, 0x6a6458, 1.5));
  const d = new THREE.DirectionalLight(0xfff0dc, 2.3); d.position.set(-14, 24, 12); s.add(d);
}
/** A soldier scaled to stand h metres tall (the game's figure, measured). */
function modelsMan(h, kind = 'rifle') {
  const m = makeSoldier(kind), s = m.children[0]; s.scale.setScalar(1); m.updateMatrixWorld(true);
  const b = new THREE.Box3().setFromObject(s); s.scale.setScalar(h / Math.max(0.1, b.max.y - b.min.y)); return m;
}
/** The gallery's hull (?hull=apc|light, the APC by default): from its Blender model when read (js/assets.js, the concept's gun), else the code-built stand-in (gun L long); ?asset=0 forces the stand-in. */
function modelsHullId() { return params.get('hull') || 'apc'; }
function modelsAPC(L, seed) {
  const uid = params.get('unit'); // ?unit=unit_td|raider_tank|...: an allied or raider vehicle on the sheet (iteration 140)
  if (uid && assetReady(uid)) { const m = makeAssetVehicle(uid); m.userData.src = 'dal .glb (Blender)'; return m; }
  const id = assetFor('hull:' + modelsHullId());
  if (assetReady(id) && params.get('asset') !== '0') { const m = makeAssetVehicle(id, null, { gunK: 1 }); m.userData.src = 'dal .glb (Blender)'; return m; }
  if (modelsHullId() === 'light') { const m = makeLightTankModel(L); m.userData.src = 'abbozzo in codice'; return m; }
  const m = makeAPCModel(L, { command: true, seed }); m.userData.src = 'abbozzo in codice'; return m;
}
function modelsSheetScene() {
  const s = new THREE.Scene(); modelsLights(s, 0xdcdcd6);
  const keep = CONFIG.model_veh_scale.value; CONFIG.model_veh_scale.value = 1; // the sheet is in real metres
  const apc = modelsAPC(1.6, 1); CONFIG.model_veh_scale.value = keep;
  const u = apc.userData, D = (u.asset && ASSETS.cat[u.asset].dim) || HULL_DIM.apc; if (u.ring) u.ring.visible = false;
  if (!u.asset && modelsHullId() === 'apc') MODULES.r_radio.build({ hull: u.hull, tur: u.turret, gun: u.gun, root: apc }, D, 1, 1.6, { p: u.hull, x: D.roofHull[0], y: D.roofHull[1], z: D.roofHull[2] }); // the concept's tall mast: the radio at level 1
  s.add(apc);
  const man = modelsMan(1.8); man.position.set(2.4, 0, -3.4); man.rotation.y = -0.5; man.traverse(o => o.layers.set(1)); s.add(man);
  const ppm = 78, oc = (w, h, pos, look, up) => { const c = new THREE.OrthographicCamera(-w / 2 / ppm, w / 2 / ppm, h / 2 / ppm, -h / 2 / ppm, 0.1, 100); c.position.set(...pos); if (up) c.up.set(...up); c.lookAt(...look); c.updateProjectionMatrix(); return c; };
  const views = [
    { rect: [30, 60, 300, 330], cam: oc(300, 330, [0, 2.1, 30], [0, 2.1, 0]), name: 'Fronte' },
    { rect: [340, 60, 300, 330], cam: oc(300, 330, [0, 2.1, -30], [0, 2.1, 0]), name: 'Retro' },
    { rect: [660, 60, 590, 330], cam: oc(590, 330, [0, 30, 0], [0, 0, 0], [-1, 0, 0]), name: 'Dall\'alto (davanti a sinistra)' },
    { rect: [30, 400, 610, 300], cam: oc(610, 300, [-30, 1.7, 0], [0, 1.7, 0]), name: 'Fianco destro' },
  ];
  const p = new THREE.PerspectiveCamera(30, 590 / 300, 0.5, 200); p.position.set(9.0, 6.6, 7.4); p.lookAt(0.6, 1.1, -0.6); p.layers.enable(1); // front left, like the concept's
  views.push({ rect: [660, 400, 590, 300], cam: p, name: 'Tre quarti, con un uomo di 1,8 m' });
  const name = u.asset ? ASSETS.cat[u.asset].name : 'APC di comando';
  return { scene: s, views, tris: modelTris(apc), title: name + ' dal concept, in metri reali, ' + apc.userData.src };
}
function modelsGameScene() {
  const s = new THREE.Scene(); modelsLights(s, 0xb9a27c);
  const gnd = new THREE.Mesh(new THREE.PlaneGeometry(200, 200), new THREE.MeshLambertMaterial({ color: 0x9a8a62 })); gnd.rotation.x = -Math.PI / 2; s.add(gnd);
  const row = [];
  [[], ['f_plates', 'd_diesel', 'd_wide', 't_ring', 'g_brake', 'c_heavy', 'r_radio', 'b_handles'], ['f_comp', 's_comp', 'd_v12', 'd_race', 't_ring', 't_servo', 't_stab', 'g_long', 'g_brake', 'c_twin', 'r_long', 'b_bay']].forEach((ids, i) => {
    const m = modelsAPC(1.44, 1 + i), u = m.userData, G = { hull: u.hull, tur: u.turret, gun: u.gun, root: m }, D = (u.asset && ASSETS.cat[u.asset].dim) || HULL_DIM[modelsHullId()];
    const RF = D.roofHull ? { p: u.hull, x: D.roofHull[0], y: D.roofHull[1], z: D.roofHull[2] } : { p: u.turret, x: D.roofTur[0], y: D.roofTur[1], z: D.roofTur[2] };
    for (const id of ids) if (!assetMount(u.sockets, assetFor('look:' + id, u.asset)) && MODULES[id]) MODULES[id].build(G, D, 1, 1.44, RF);
    if (u.ring) u.ring.visible = false; m.position.set((i - 1) * 9, 0, 0); m.rotation.y = 0.75; s.add(m); row.push(m);
  });
  for (const [x, z] of [[-14.5, 2.5], [-13, 3.6]]) { const m = makeSoldier('rifle'); m.position.set(x, 0, z); m.rotation.y = 0.75; s.add(m); }
  const c = new THREE.PerspectiveCamera(tune.cam_fov, W / (H - 60), 1, 500), pitch = tune.cam_pitch * Math.PI / 180, dist = 24;
  c.position.set(0, Math.sin(pitch) * dist, Math.cos(pitch) * dist); c.lookAt(0, 1, 0);
  return { scene: s, views: [{ rect: [0, 60, W, H - 60], cam: c, name: '' }], tris: modelTris(row[0]), title: 'In gioco: mezzi in scala ' + tune.model_veh_scale + ', soldati ' + tune.model_man_scale + '; nudo, moduli liv. 1, moduli liv. 3; ' + row[0].userData.src };
}
/** Page 'units' (?page=units, key 3): the allied and raider vehicles from their concepts at the game's scale, each with its name, by two soldiers. */
const MODEL_UNITS = ['unit_td', 'unit_ltank', 'unit_htrack', 'unit_jeep', 'raider_boss', 'raider_tank', 'raider_spg', 'raider_truck', 'raider_technical', 'raider_buggy', 'raider_bike'];
function modelsUnitsScene() {
  const s = new THREE.Scene(); modelsLights(s, 0xb9a27c);
  const gnd = new THREE.Mesh(new THREE.PlaneGeometry(300, 300), new THREE.MeshLambertMaterial({ color: 0x9a8a62 })); gnd.rotation.x = -Math.PI / 2; s.add(gnd);
  const labels = [], ids = MODEL_UNITS.filter(assetReady);
  ids.forEach((id, i) => {
    const m = makeAssetVehicle(id), col = i % 5, row = Math.floor(i / 5);
    if (m.userData.ring) m.userData.ring.visible = false;
    const x = (col - 2) * 9.5, z = (row - 0.5) * 10.5;
    m.position.set(x, 0, z); m.rotation.y = 0.75; s.add(m);
    labels.push({ name: ASSETS.cat[id].name, at: new THREE.Vector3(x, 0, z + 3.8) });
    const man = makeSoldier(id.startsWith('raider') ? 'r_rifle' : 'rifle'); man.position.set(x - 2.0, 0, z + 1.85); man.rotation.y = 0.75; s.add(man); // iteration 145: a 1.8 m man beside each
  });
  const c = new THREE.PerspectiveCamera(tune.cam_fov, W / (H - 60), 1, 500), pitch = tune.cam_pitch * Math.PI / 180, dist = 46;
  c.position.set(0, Math.sin(pitch) * dist, Math.cos(pitch) * dist + 1); c.lookAt(0, 0, 0.5);
  return { scene: s, views: [{ rect: [0, 60, W, H - 60], cam: c, name: '' }], labels, cam: c, tris: ids.reduce((a, id) => a + assetParts(id).tris, 0), title: 'Alleati e predoni dai concept, mezzi in scala ' + tune.model_veh_scale + ', soldati ' + tune.model_man_scale + ' (1,8 m)' };
}
/** The sheet's labels (drawn on the 2D canvas over the views). */
function drawModelsLabels(M) {
  if (!M) return;
  rrect(W / 2 - 340, 10, 680, 38, 6, 'rgba(28,24,20,0.85)', null);
  text(M.title + '  ·  ' + M.tris + ' triangoli  ·  tasti 1 / 2', W / 2, 29, 16, '#efe6d2');
  if (M.labels) for (const l of M.labels) { // the units' names under each vehicle (page 'units')
    const v = l.at.clone().project(M.cam), x = (v.x + 1) / 2 * W, y = 60 + (1 - v.y) / 2 * (H - 60);
    ctx.font = `14px ${FONT}`; const w = ctx.measureText(l.name).width + 14; rrect(x - w / 2, y - 11, w, 22, 4, 'rgba(28,24,20,0.8)', null); text(l.name, x, y, 14, '#efe6d2');
  }
  for (const v of M.views) if (v.name) { ctx.font = `14px ${FONT}`; const w = ctx.measureText(v.name).width + 14; rrect(v.rect[0] + 6, v.rect[1] + 6, w, 22, 4, 'rgba(28,24,20,0.75)', null); text(v.name, v.rect[0] + 13, v.rect[1] + 17, 14, '#efe6d2', 'left'); }
}
