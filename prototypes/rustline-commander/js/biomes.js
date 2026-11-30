// PROTOTYPE - NOT FOR PRODUCTION
// Question: guidare il carro, anticipare la torretta lenta e dirigere squadre fragili entro il raggio radio su un terreno che si sbriciola è divertente per un run da 15-20 minuti?
// Date: 2026-11-26
// Biomes (desert, forest, ice, burnt lands) and zone layouts (open lands, farmland, villages, ruined
// city); the structures they are built of, made to be read at a glance (houses with windows and pitched
// roofs, barns, silos, churches, city blocks, petrol stations, the garage, raider camps); the
// detail props and the site markers drawn over them. Loaded after world.js, before view.js.
'use strict';

// ---- More voxel kinds: building materials -------------------------------------------------------------
Object.assign(V, { BRICK: 16, PLAST: 17, TILE: 18, METAL: 19, GLASS: 20, CLOTH: 21, STRIPE: 22, HAY: 23, PLANK: 24, ADOBE: 25 });
VCOL.push(0x9c5038, 0xd2c3a2, 0xa04428, 0x7d8b92, 0x8e9ea8, 0xbba57c, 0xe4bc32, 0xd9bb62, 0x963f2a, 0xc79c6c);
VHARD.push(0.66, 0.74, 0.82, 0.8, 1.3, 1.3, 0.8, 1.3, 1.0, 0.8);
for (const k of [V.CLOTH, V.HAY, V.PLANK]) SOFTV.add(k);

// ---- Biomes and layouts ---------------------------------------------------------------------------------
/**
 * Each biome tints the five ground textures (rgb, how much), and sets the sky, the light, the water, the
 * trees (share of conifers, broadleaves, dead ones and their colours), the grass tufts and the map's
 * relief (mesa, lakes, forest share). fuel: how readily its bare ground carries a fire (js/fire.js groundFuel; 1 when
 * unset, the ice lands' snow 0.15).
 */
const BIOMES = adopt('biome', {});
/** Adds a biome (the fields above; hut is the lone hut of open lands, a shack when it says none). */
function registerBiome(id, D) { return register('biome', id, D); }
/** The biomes' ids in their order (biome_force counts from 1 in it). */
function biomeIds() { return Object.keys(BIOMES); }
/**
 * What a zone is built of: its name, how much forest it keeps (forestK), how many lone ruins (ruins), how many
 * rocks (rocksK); build(placed, ns) puts its buildings up before the faction's settlement, after(placed, ns) after it.
 */
const LAYOUTS = adopt('layout', {});
/** Adds a zone layout. */
function registerLayout(id, D) { return register('layout', id, D); }
/** The layouts' ids in their order (layout_force counts from 1 in it). */
function layoutIds() { return Object.keys(LAYOUTS); }
/** The biome and layout of the map being built or played (config biome_force / layout_force override, for testing). */
function mapBiomeId() { const f = Math.round(tune.biome_force); return f ? biomeIds()[f - 1] : (world.spec && world.spec.biome) || 'desert'; }
function mapLayoutId() { const f = Math.round(tune.layout_force); return f ? layoutIds()[f - 1] : (world.spec && world.spec.layout) || 'wild'; }
function BIOME() { return BIOMES[world.biome] || BIOMES.desert; }
// ---- Geography: what stands between the start and the exit -------------------------------------------------
/**
 * The geographies. An entry: name, brief (the SITREP line); optional: land(P) (how it changes the preset;
 * the one with the highest landRank in the sector wins), shape(N, ns, SC, EC) (its relief in canonical space:
 * { raise(cx, cz) the height it adds, block(cx, cz) true where no site may sit }), wideRiver (the river is
 * always there, wide, with fords), pairsOnly (the only geographies it can be combined with).
 */
const GEOS = adopt('geo', {});
/** Adds a geography. */
function registerGeo(id, D) { return register('geo', id, D); }
/** The geographies' ids in their order (geo_force counts from 1 in it). */
function geoIds() { return Object.keys(GEOS); }
/** Can two geographies share a sector? */
function geoPairs(a, b) { const A = GEOS[a], B = GEOS[b]; return (!A.pairsOnly || A.pairsOnly.includes(b)) && (!B.pairsOnly || B.pairsOnly.includes(a)); }
/** The sector's geographies, one or two (config geo_force overrides, for testing). */
function mapGeoIds() {
  const f = Math.round(tune.geo_force), S = world.spec || {};
  if (f) return [geoIds()[f - 1]];
  if (S.geos && S.geos.length) return S.geos.slice();
  const ids = geoIds(); return [ids[Math.floor(rng() * ids.length)]];
}
function geoName(ids) { return ids.map(g => GEOS[g].name).join(' + '); }
/**
 * Map shapes: open, a valley between rock walls along the way, a basin ringed by mountains. wall(cx, cz, N, ns, C)
 * is how much of the rock wall stands at a canonical point (0 none, 1 all of it); no wall, an open map.
 */
const SHAPES = adopt('shape', {});
/** Adds a map shape. */
function registerShape(id, D) { return register('shape', id, D); }
/** The shapes' ids in their order (shape_force counts from 1 in it). */
function shapeIds() { return Object.keys(SHAPES); }
function mapShapeId() { const f = Math.round(tune.shape_force); return f ? shapeIds()[f - 1] : (world.spec && world.spec.shape) || 'open'; }
/**
 * The sector's geographies together, in canonical space (start near 0,0, exit near N,N), for genWorld: raise(cx,cz)
 * is the height they add, block(cx,cz) where no site may sit. Each geography's own shape is in its entry.
 */
function geoShape(G, N, ns, SC, EC) {
  const parts = G.map(g => GEOS[g].shape ? GEOS[g].shape(N, ns, SC, EC) : null).filter(Boolean);
  return {
    G, parts,
    raise(cx, cz) { let h = 0; for (const p of parts) if (p.raise) h += p.raise(cx, cz); return h; },
    block(cx, cz) { return parts.some(p => p.block && p.block(cx, cz)); },
  };
}
/** Fits the map preset to the biome and the layout (called by mapPreset). */
function biomePreset(P) {
  world.biome = mapBiomeId(); world.layout = mapLayoutId();
  const B = BIOMES[world.biome].map, L = LAYOUTS[world.layout];
  if (!tune.map_simple) { P.mesa = B.mesa; P.lakes = B.lakes; P.mountains *= B.mountains; }
  P.forest = Math.min(1, B.forest * L.forestK * (tune.map_simple ? 0.5 : 1));
  P.ruins = Math.round(P.ruins * L.ruins);
  if (L.rocksK) P.rocks = Math.round(P.rocks * L.rocksK);
  return P;
}

// ---- Building helpers ---------------------------------------------------------------------------------------
/** A solid box of voxels. */
function fillBox(x0, y0, z0, w, h, d, t) { for (let dz = 0; dz < d; dz++) for (let dx = 0; dx < w; dx++) for (let y = 0; y < h; y++) put(x0 + dx, y0 + y, z0 + dz, t); }
/** The natural ground under a footprint (plus margin m) is levelled to height g: cut down or filled with dirt. */
function levelGround(x0, z0, w, d, g, m = 1) {
  for (let dz = -m; dz < d + m; dz++) for (let dx = -m; dx < w + m; dx++) {
    const x = x0 + dx, z = z0 + dz; if (!inMap(x, z) || x < 1 || z < 1 || x >= world.N - 1 || z >= world.N - 1) continue;
    const edge = dx < 0 || dz < 0 || dx >= w || dz >= d, base = VH * (x + world.N * z);
    let top = 0; while (top < VH && GROUNDV.has(world.vox[base + top])) top++;
    if (edge && Math.abs(top - g) <= 1) continue; // the margin only softens real steps
    for (let y = top; y < g; y++) world.vox[base + y] = V.DIRT;
    for (let y = g; y < top; y++) world.vox[base + y] = 0;
  }
}
/** World prop list: decorations drawn over the voxels, gone when the voxel they stand on goes. */
function addProp(k, x, y, z, o) { world.props.push(Object.assign({ k, x, y, z, yaw: 0, ax: Math.floor(x), ay: Math.floor(y) - 1, az: Math.floor(z) }, o)); }
/** A signboard on two posts (voxels), its painted board a prop facing yaw. */
function signboard(x, z, g, yaw, tex, wide) {
  const ux = Math.round(Math.cos(yaw)), uz = Math.round(-Math.sin(yaw)), half = wide ? 2 : 1;
  for (const s of [-half, half]) for (let y = 0; y < 3; y++) put(x + ux * s, g + y, z + uz * s, V.WOOD);
  addProp('sign', x + 0.5, g + 3.2, z + 0.5, { yaw, tex, w: wide ? 5.2 : 3.2, h: wide ? 1.9 : 1.5, ax: x + ux * half, ay: g + 2, az: z + uz * half });
}
/**
 * A house or block of flats: built on the fine grid by structHouse (js/structs.js), ruined, with a door on the side
 * facing o.face and o.floors storeys of 3 m. Registered as a building soldiers can enter.
 */
function buildHouse(x0, z0, w, d, g, o) { return structHouse(x0, z0, w, d, g, o); }
/** An upright cylinder (silos, fuel and water tanks, wells): built round on the fine grid by fineCylinder (js/structs.js). */
function cylinder(cx, cz, r, g, h, t, band, cap) { fineCylinder(cx, cz, r, g, h, t, band, cap); }
/** A wrecked car: rusty or painted body, the glass gone; built on the fine grid by fineCar (js/structs.js). Cover for infantry. */
function carWreck(x, z, g, ax) { fineCar(x, z, g, ax, [V.RUST, V.RUST, V.METAL, V.RAID, V.STRIPE][Math.floor(rng() * 5)]); } // metal bodies only, all rusting (A7)

// ---- Rural, village and city buildings ------------------------------------------------------------------------
/** A farmhouse: plastered walls, a tiled pitched roof with a chimney. */
function farmhouse(x, z, g, face) { return buildHouse(x, z, 6, 5, g, { lived: 'folk', wall: rng() < 0.6 ? V.PLAST : V.BRICK, corner: V.BRICK, roof: 'gable', roofT: V.TILE, chimney: true, floors: rng() < 0.5 ? 2 : 1, face }); }
/** A barn: red planks, a big door 3 wide on a short side, a metal pitched roof, hay bales by it. */
function barn(x, z, g, face) {
  const b = buildHouse(x, z, 7, 9, g, { lived: 'folk', wall: V.PLANK, corner: V.WOOD, roof: 'gable', roofT: V.METAL, extra: 1, win: false, doorW: 2, doorH: 3, face });
  for (let k = 0; k < 3; k++) { put(x - 2, g, z + 2 + k * 2, V.HAY); if (k !== 1) put(x - 2, g + 1, z + 2 + k * 2, V.HAY); }
  return b;
}
/** A grain silo: a tall ribbed cylinder with a cone cap. */
function silo(x, z, g) {
  const S = fineCylinder(x, z, 2.2, g, 9, V.METAL, V.STRIPE, V.METAL), ox = x + 0.5, oz = z + 0.5, r = 2.55, a = Math.floor(rng() * 4) * Math.PI / 2;
  const dx = Math.round(Math.cos(a)), dz = Math.round(Math.sin(a)), lx = ox + dx * (r + 0.15), lz = oz + dz * (r + 0.15), px = -dz, pz = dx;
  // the ladder (A2: its parts visible): two rails half a metre apart, a rung every 50 cm, from 0.5 m to the top
  for (const s of [-0.3, 0.3]) fbox(S, lx + px * s - 0.12, g + 0.5, lz + pz * s - 0.12, lx + px * s + 0.13, g + 9.5, lz + pz * s + 0.13, FM.RUST);
  for (let yy = g + 0.75; yy < g + 9.5; yy += 0.5) fbox(S, lx - Math.abs(px) * 0.3 - 0.12, yy, lz - Math.abs(pz) * 0.3 - 0.12, lx + Math.abs(px) * 0.3 + 0.13, yy + 0.25, lz + Math.abs(pz) * 0.3 + 0.13, FM.RUST);
  for (let h = 1 + Math.floor(rng() * 3); h > 0; h--) { const b = rng() * 6.28, yy = g + 1.5 + rng() * 7; fhole(S, ox + Math.cos(b) * r, yy, oz + Math.sin(b) * r, 0.3 + rng() * 0.45); }
  if (rng() < 0.5) { const b = rng() * 6.28; fhole(S, ox + Math.cos(b) * 1.4, g + 10, oz + Math.sin(b) * 1.4, 0.9); }
  projectStruct(S); world.sdirty.add(S.id);
}
/**
 * A water tower, one structure on the fine grid: four wooden legs half a metre square, bare for the first 2.5 m,
 * two ring beams with crossed braces between them, a plank deck and the metal tank with a rusty cap on it. Lose
 * two legs (or one, with the tank's weight hanging off the frame) and it tips and comes down whole (staticsFail).
 */
function waterTower(x, z, g, steel) { // steel: a rusty steel frame (industrial zones)
  // B9 (iteration 138): at true size - legs wtower_h tall (was 6.5 m), braced in three bays, a tank 3.5 m tall on top
  const top = g + tune.wtower_h, S = objStruct(x - 1, z - 1, 6, 6, g, top - g + 8), W = steel ? FM.RUST : FM.WOOD, rings = [g + 2.5, g + (top - g) * 0.55, top - 0.75];
  const legs = [[x + 0.25, z + 0.25], [x + 3.75, z + 0.25], [x + 3.75, z + 3.75], [x + 0.25, z + 3.75]];
  for (const [a, b] of legs) fbox(S, a - 0.25, g, b - 0.25, a + 0.25, top, b + 0.25, W);
  for (let i = 0; i < 4; i++) {
    const [a, b] = legs[i], [c, d] = legs[(i + 1) % 4];
    for (const ry of rings) fbox(S, Math.min(a, c) - 0.125, ry, Math.min(b, d) - 0.125, Math.max(a, c) + 0.125, ry + 0.25, Math.max(b, d) + 0.125, W); // the ring beams
    for (let k = 0; k < rings.length - 1; k++) {
      const r0 = rings[k], r1 = rings[k + 1];
      if (rng() < 0.75) fbeam(S, a, r0 + 0.25, b, c, r1, d, 0.25, W); else fbeam(S, a, r0 + 0.25, b, (a + c) / 2, r0 + 0.25, (b + d) / 2, 0.25, W); // a brace snapped and hanging
      fbeam(S, c, r0 + 0.25, d, a, r1, b, 0.25, W); // the crossed braces
    }
  }
  fbox(S, x - 0.25, top, z - 0.25, x + 4.25, top + 0.5, z + 4.25, W); // the deck
  for (let y = g + 0.5; y < top; y += 0.5) fbox(S, x + 3.75, y, z + 1.75, x + 4.25, y + 0.25, z + 2.25, FM.RUST); // the ladder up a leg's side
  fineCylinder(x + 1.5, z + 1.5, 1.9, top + 0.5, 3.5, steel ? V.STRIPE : V.METAL, null, V.RUST, S);
  for (let h = Math.floor(rng() * 3); h > 0; h--) { const b = rng() * 6.28; fhole(S, x + 2 + Math.cos(b) * 2.2, top + 1.2 + rng() * 1.8, z + 2 + Math.sin(b) * 2.2, 0.25 + rng() * 0.3); }
  projectStruct(S); world.sdirty.add(S.id);
}
/** A church: a plastered nave with a tiled roof and a bell tower with open arches and a cross. */
function church(x, z, g, face) { return buildHouse(x, z, 6, 10, g, { wall: V.PLAST, corner: V.CONC, floors: 2, roof: 'gable', roofT: V.TILE, doorW: 2, doorH: 3, face: [0, 1] }); }
/**
 * A city block: masonry of two to four storeys (a rectangle, an L or a U), a concrete frame of three to six (shops,
 * balconies), or, city_tower of the time on a wide lot, a tower of eight to fifteen storeys on a frame, some of
 * them shot to a skeleton of pillars and slabs. Flat roofs, half shot away.
 */
function cityBlock(x, z, w, d, g, face) {
  const tower = w >= 7 && d >= 7 && (world.towerN || 0) < tune.tower_max && rng() < tune.city_tower, frame = tower || rng() < 0.45; // iteration 136: a landmark or two, not a skyline
  if (tower) world.towerN = (world.towerN || 0) + 1;
  const maxF = Math.max(3, Math.floor((VH - g - 4) / 3)), floors = Math.min(maxF, tower ? tune.tower_floors_min + Math.floor(rng() * (tune.tower_floors_max - tune.tower_floors_min + 1)) : frame ? 3 + Math.floor(rng() * 3) : 2 + Math.floor(rng() * 3)), brick = !frame && rng() < 0.55; // iteration 136: towers 6-8 storeys, frames 3-5
  const shape = tower ? (rng() < 0.3 ? 'L' : 'rect') : w >= 7 && d >= 7 ? ['rect', 'L', 'U', 'court'][Math.floor(rng() * (w >= 10 && d >= 10 ? 4 : 3))] : 'rect';
  return buildHouse(x, z, w, d, g, { wall: brick ? V.BRICK : frame ? (rng() < 0.5 ? V.PLAST : V.BRICK) : V.CONC, corner: V.CONC, floors, face, shape, system: frame ? 'frame' : 'masonry', shop: frame && rng() < 0.7, balcony: frame && !tower && rng() < 0.6, skeleton: tower && rng() < 0.4, ruin: tune.struct_ruin * (0.8 + rng() * 0.6) });
}
/** A desert hut: adobe walls, a flat roof with a low parapet, small windows. */
function adobeHut(x, z, g, face) { return buildHouse(x, z, 4 + Math.floor(rng() * 3), 4 + Math.floor(rng() * 2), g, { wall: V.ADOBE, roof: 'flat', roofSlab: V.ADOBE, face }); }
/** A tin shack: corrugated walls and roof. */
function shack(x, z, g, face) { return buildHouse(x, z, 5, 4, g, { wall: V.METAL, corner: V.RUST, roof: 'shed', roofT: V.RUST, face }); }
/** A petrol station: a canopy on four posts over two pumps, a little shop, a sign. */
function petrolStation(x, z, g) {
  const S = objStruct(x, z, 6, 4, g, 5), top = g + 3; // the canopy, one structure on the fine grid: four posts, a slab with a striped rim
  const posts = [[0.5, 0.5], [5.5, 0.5], [0.5, 3.5], [5.5, 3.5]], lost = rng() < 0.6 ? Math.floor(rng() * 4) : -1, sag = lost < 0 ? 0 : 0.75 + Math.floor(rng() * 3) * 0.25;
  posts.forEach(([a, b], i) => { if (i === lost) fbox(S, x + a - 0.25, g, z + b - 0.25, x + a + 0.25, g + 0.5, z + b + 0.25, FM.RUST); // a stump
    else fbox(S, x + a - 0.25, g, z + b - 0.25, x + a + 0.25, top, z + b + 0.25, FM.METAL); });
  for (let a = 0; a < 6; a += 0.5) for (let b = 0; b < 4; b += 0.5) { // the slab in 50 cm tiles, sagging toward the lost post, a few gone
    const d = lost < 0 ? 9 : Math.hypot(a + 0.25 - posts[lost][0], b + 0.25 - posts[lost][1]), dy = Math.round(sag * Math.max(0, 1 - d / 3.5) * 4) / 4;
    if (hash2(x * 4 + a * 2, z * 4 + b * 2, 98) < 0.08 && a > 0.4 && a < 5.5 && b > 0.4 && b < 3.5) continue;
    const rim = a < 0.4 || a > 5.4 || b < 0.4 || b > 3.4;
    fbox(S, x + a, top - dy, z + b, x + a + 0.5, top + 0.5 - dy, z + b + 0.5, !rim ? FM.METAL : hash2(a * 2, b * 2, x + 99) < 0.3 ? FM.RUST : FM.STRIPE);
  }
  projectStruct(S); world.sdirty.add(S.id);
  addProp('pump', x + 2, g, z + 2, { ay: g - 1 }); addProp('pump', x + 4, g, z + 2, { ay: g - 1 });
  buildHouse(x, z + 6, 6, 4, g, { wall: V.PLAST, corner: V.STRIPE, roof: 'flat', shop: true, face: [0, -1] });
  signboard(x + 8, z + 1, g, 0, 'fuel', false);
  for (let k = 0; k < 3; k++) addProp('barrel', x + 7 + k * 0.9, g, z + 6 + (k % 2) * 0.9, { ay: g - 1, crush: true, col: [0x7e3a2a, 0x56693a, 0x6f777a][k] });
}

// ---- Obstacles and industry: objects on the fine grid (js/structs.js kit) -----------------------------------------
/** A hole of radius r (metres) punched through S around the world point (cx, cy, cz), its ragged edge gone to rust (A7). */
function fhole(S, cx, cy, cz, r) {
  const F = S.F, R = Math.ceil((r + 0.3) * F), ix = Math.floor((cx - S.x0) * F), iy = Math.floor((cy - S.yb) * F), iz = Math.floor((cz - S.z0) * F), ns = Math.floor(rng() * 9999);
  for (let dy = -R; dy <= R; dy++) for (let dz = -R; dz <= R; dz++) for (let dx = -R; dx <= R; dx++) {
    const x = ix + dx, y = iy + dy, z = iz + dz, m = sget(S, x, y, z); if (!m) continue;
    const d = Math.hypot(dx, dy, dz) / F - (hash2(x * 7 + y, z, ns) - 0.5) * 0.3;
    if (d < r) sset(S, x, y, z, 0); else if (d < r + 0.3) sset(S, x, y, z, FM.RUST);
  }
}
/** A shipping container, 6 x 2.5 m (along x when ax; B9: a real one is 6.06 x 2.44), 2.5 m tall, hollow with one end open; stack: a second on top. */
function container(x, z, g, ax, stack) {
  const L = 6, Wd = 2.5, H = 2.5, n = stack ? 2 : 1, x1 = x + (ax ? L : Wd), z1 = z + (ax ? Wd : L), S = objStruct(x, z, Math.ceil(x1 - x), Math.ceil(z1 - z), g, H * n + 1);
  // in the container's own frame: l along it (0..L), w across (0..Wd); world box from a frame box
  const bx = (l0, y0, w0, l1, y1, w1, m) => ax ? fbox(S, x + l0, y0, z + w0, x + l1, y1, z + w1, m) : fbox(S, x + w0, y0, z + l0, x + w1, y1, z + l1, m);
  for (let k = 0; k < n; k++) {
    const m = [FM.RUST, FM.RAID, FM.METAL, FM.STRIPE, FM.METAL][Math.floor(rng() * 5)], y = g + k * H, open = !k;
    bx(0, y, 0, L, y + H, Wd, m);
    bx(0.5, y + 0.25, 0.5, L - (open ? 0 : 0.5), y + H - 0.5, Wd - 0.5, 0); // hollow, the end at L open on the ground
    // corrugated sides: every other 25 cm strip of the outer skin pressed in, the four corner posts and the sill whole
    for (let l = 0.25; l < L - 0.25; l += 0.5) { bx(l, y + 0.25, 0, l + 0.25, y + H - 0.25, 0.25, 0); bx(l, y + 0.25, Wd - 0.25, l + 0.25, y + H - 0.25, Wd, 0); }
    for (const [l0, w0] of [[0, 0], [L - 0.25, 0], [0, Wd - 0.25], [L - 0.25, Wd - 0.25]]) bx(l0, y, w0, l0 + 0.25, y + H, w0 + 0.25, FM.RUST);
    bx(0, y, 0, L, y + 0.25, Wd, FM.RUST); // the rusted sill
    if (open) { // the doors: gone, or one shut with its lock bars and the other gone, or one hanging half open inside the end
      const v = rng();
      if (v < 0.45) { bx(L - 0.25, y + 0.25, 0.25, L, y + H - 0.25, 1, m); for (const w of [0.5]) bx(L - 0.25, y + 0.25, w, L, y + H - 0.25, w + 0.25, FM.RUST); }
      else if (v < 0.7) bx(L - 1, y + 0.25, Wd - 0.5, L - 0.25, y + H - 0.5, Wd - 0.25, m); // a door swung in against the wall
    } else bx(L - 0.25, y + 0.5, 0.75, L, y + H - 0.5, 1, FM.RUST); // the shut doors of the top one: their lock bar
    // shot through and dented: a hole or two in the walls, a panel pressed in
    for (let h = rng() < 0.6 ? 1 + Math.floor(rng() * 2) : 0; h > 0; h--) {
      const l = 0.8 + rng() * (L - 1.6), side = rng() < 0.5 ? 0.12 : Wd - 0.12, yy = y + 0.6 + rng() * (H - 1.2);
      ax ? fhole(S, x + l, yy, z + side, 0.25 + rng() * 0.3) : fhole(S, x + side, yy, z + l, 0.25 + rng() * 0.3);
    }
    if (rng() < 0.5) { const l = 1 + Math.floor(rng() * 3), side = rng() < 0.5 ? 0 : Wd - 0.25; bx(l, y + 0.75, side, l + 1.5, y + 1.75, side + 0.25, 0); }
  }
  projectStruct(S); world.sdirty.add(S.id);
}
/**
 * A power-line pylon (B9, iteration 138: at true size) pylon_h tall on a 4 x 4 m base: four steel legs leaning in to
 * a metre square at the top, braced in rings every 4 m with crossed diagonals on each face, two cross arms across
 * the line (lx, lz) - 4.5 m each side low, 3.5 m high - each end with its string of insulators. Shot through the
 * legs, it falls. Returns its four wire ends (the upper arm's far end may be gone: then it holds no wire).
 */
function pylon(x, z, g, lx = 1, lz = 0) {
  const H = tune.pylon_h, cx = x + 2, cz = z + 2, R = 6, S = objStruct(x + 2 - R, z + 2 - R, 2 * R, 2 * R, g, H + 3), M = FM.STEEL, px = -lz, pz = lx;
  const foot = [[x + 0.25, z + 0.25], [x + 3.75, z + 0.25], [x + 3.75, z + 3.75], [x + 0.25, z + 3.75]], lean = (p, k) => [p[0] + (cx - p[0]) * 0.55 * k, p[1] + (cz - p[1]) * 0.55 * k];
  for (const f of foot) { const t = lean(f, 1); fbeam(S, f[0], g, f[1], t[0], g + H, t[1], 0.5, M); }
  let h0 = 0, zig = 0;
  for (let h = 4; h < H; h += 4) { // a lattice: a ring every 4 m, one diagonal a face, zig-zagging up (light, so it reads as one)
    const r0 = foot.map(f => lean(f, h0 / H)), r1 = foot.map(f => lean(f, h / H));
    for (let i = 0; i < 4; i++) {
      const a = r1[i], b = r1[(i + 1) % 4], c = r0[i], e = r0[(i + 1) % 4];
      if (rng() > 0.08) fbeam(S, a[0], g + h, a[1], b[0], g + h, b[1], 0.25, M); // the ring
      if (rng() > 0.1) { if ((i + zig) % 2) fbeam(S, c[0], g + h0, c[1], b[0], g + h, b[1], 0.25, M); else fbeam(S, e[0], g + h0, e[1], a[0], g + h, a[1], 0.25, M); }
    }
    h0 = h; zig++;
  }
  const ends = [], ins = FM.GLASS, arm = (y, L, cut) => {
    fbeam(S, cx - px * L, y, cz - pz * L, cx + px * (cut ? L * 0.45 : L), y, cz + pz * (cut ? L * 0.45 : L), 0.25, M);
    for (const s of cut ? [-1] : [-1, 1]) { // the brace up to the mast, the string of insulators, the wire's end
      const ex = cx + px * L * s, ez = cz + pz * L * s;
      fbeam(S, cx + px * 0.6 * s, y + 1.5, cz + pz * 0.6 * s, cx + px * L * 0.7 * s, y, cz + pz * L * 0.7 * s, 0.25, M);
      fbox(S, ex - 0.125, y - 1.25, ez - 0.125, ex + 0.125, y, ez + 0.125, ins);
      ends.push({ p: [ex, y - 1.25, ez], at: [ex, y + 0.125, ez] });
    }
  };
  const cut = rng() < 0.25; // the upper arm's far end shot away
  arm(g + H - 6, 4.5, false); arm(g + H - 2, 3.5, cut);
  fbeam(S, cx, g + H, cz, cx, g + H + 2, cz, 0.25, M); // the earth wire's peak
  projectStruct(S); world.sdirty.add(S.id);
  return ends;
}
/** A Czech hedgehog: three rusty steel beams crossed at the middle, 1.6 m tall; its core stops a vehicle. */
function hedgehog(x, z, g) {
  const S = objStruct(x - 1, z - 1, 3, 3, g, 3), cx = x + 0.5, cz = z + 0.5, M = FM.RUST;
  fbeam(S, cx - 0.9, g + 0.25, cz - 0.9, cx + 0.9, g + 1.6, cz + 0.9, 0.5, M);
  fbeam(S, cx + 0.9, g + 0.25, cz - 0.9, cx - 0.9, g + 1.6, cz + 0.9, 0.5, M);
  fbeam(S, cx, g + 0.25, cz + 1.1, cx, g + 1.6, cz - 1.1, 0.5, M);
  fbox(S, cx - 0.5, g, cz - 0.5, cx + 0.5, g + 1, cz + 0.5, M); // the core where they cross
  projectStruct(S); world.sdirty.add(S.id);
}
/** A perimeter wall len metres long from (x0, z0) along x (ax) or z: half a metre thick, 2.5 m tall, a pillar every 3 m, here and there broken down. */
function perimWall(x0, z0, len, ax, g, t) {
  const S = objStruct(x0, z0, ax ? len : 1, ax ? 1 : len, g, 4), m = fmOf(t, FM.CONC);
  for (let k = 0; k < len; k++) {
    const x = ax ? x0 + k : x0, z = ax ? z0 : z0 + k, pil = k % 3 === 0, h = hash2(x, z, 91);
    const pan = (y0, y1, mm) => fbox(S, ax ? x : x + 0.25, y0, ax ? z + 0.25 : z, ax ? x + 1 : x + 0.75, y1, ax ? z + 0.75 : z + 1, mm);
    if (!pil && h < 0.12) { // a gap: the panel fell, a stub and a low heap of its rubble left
      pan(g, g + 0.25 + Math.floor(hash2(x, z, 92) * 2) * 0.25, m === FM.CONC ? FM.RUBC : FM.RUBB);
      if (m === FM.CONC && hash2(x, z, 93) < 0.6) fbox(S, x + 0.375, g + 0.25, z + 0.375, x + 0.625, g + 1, z + 0.625, FM.RUST);
      continue;
    }
    const top = pil ? 3 : h < 0.3 ? 1.25 + Math.floor(hash2(x, z, 94) * 3) * 0.25 : 2.5; // broken down to half height here and there
    if (pil) { fbox(S, x, g, z, x + 1, g + top, z + 1, FM.CONC); if (hash2(x, z, 95) < 0.7) fbox(S, x, g + top - 0.25, z, x + 1, g + top, z + 1, FM.RUBC); }
    else { pan(g, g + top, m); pan(g, g + 0.25, m === FM.BRICK ? FM.CONC : FM.RUBC); // a plinth
      if (top < 2.5) { if (m === FM.CONC && hash2(x, z, 96) < 0.5) fbox(S, x + 0.375, g + top, z + 0.375, x + 0.625, g + top + 0.5, z + 0.625, FM.RUST); } // rebar out of the broken top
      else if (hash2(x, z, 97) < 0.5) pan(g + top - 0.25, g + top, FM.RUBC); } // a chipped coping
  }
  projectStruct(S); world.sdirty.add(S.id);
}
/**
 * An industrial zone, 28 x 22 m: a hangar (one tall hall on a steel frame, a wide door, a pitched metal roof),
 * rows of containers (some stacked), a steel water tower, a perimeter wall behind and on one side with a gate, a
 * line of hedgehogs at the gate.
 */
function industrialZone(sites) {
  const W = 28, D = 22, A = findArea(W, D, { sites, flat: 4, margin: 1, road: 2, tries: 200 });
  if (!A) return false;
  levelGround(A.x, A.z, W, D, A.g, 1); recomputeArea(A.x - 2, A.z - 2, W + 4, D + 4);
  const x = A.x, z = A.z, g = A.g;
  buildHouse(x + 2, z + 2, 12, 9, g, { wall: rng() < 0.5 ? V.METAL : V.RUST, corner: V.CONC, floors: 2, hall: true, trusses: true, system: 'frame', roof: rng() < 0.6 ? 'gable' : 'shed', roofT: V.METAL, doorW: 3, doorH: 3, face: [0, 1], ruin: tune.struct_ruin * (0.3 + rng() * 0.6) }); // B2: a warehouse on steel trusses
  for (let k = 0; k < 3; k++) { container(x + 16, z + 2 + k * 3, g, true, rng() < 0.4); if (rng() < 0.6) container(x + 16, z + 11 + k * 3, g, true, rng() < 0.3); }
  waterTower(x + 3, z + 14, g, true);
  cylinder(x + 10, z + 16, 2.6, g, 6, V.METAL, V.STRIPE, V.RUST); // B9: a fuel storage tank, 6 m across and 6 m tall
  perimWall(x, z + D - 1, W, true, g, rng() < 0.5 ? V.CONC : V.BRICK);
  perimWall(x + W - 1, z, D - 6, false, g, V.CONC);
  for (let k = 0; k < 3; k++) hedgehog(x + W - 1 + (k % 2 ? 2 : 0), z + D - 5 + k * 1.5 | 0, g);
  keepArea(x, z, W, D, 1); recomputeArea(x - 4, z - 4, W + 8, D + 8);
  return true;
}
/** A power line across the map: a straight run from edge to edge, a pylon every pylon_gap metres where the ground lets it. */
function powerLine(sites) {
  if (tune.pylon_gap <= 0) return 0;
  const N = world.N, a = rng() * Math.PI, cx = N * (0.3 + rng() * 0.4), cz = N * (0.3 + rng() * 0.4), dx = Math.cos(a), dz = Math.sin(a), gap = Math.max(10, tune.pylon_gap);
  let n = 0, prev = null;
  for (let t = -N; t <= N; t += gap) {
    const ox = Math.round(cx + dx * t), oz = Math.round(cz + dz * t);
    if (ox < 7 || oz < 7 || ox > N - 11 || oz > N - 11 || !areaOK(ox - 1, oz - 1, 6, 6, 0, 2, 1, sites)) { prev = null; continue; }
    const g = areaG(ox, oz, 4, 4); levelGround(ox, oz, 4, 4, g, 0); recomputeArea(ox - 1, oz - 1, 6, 6);
    const ends = pylon(ox, oz, g, dx, dz); keepArea(ox - 2, oz - 2, 8, 8, 0); n++;
    stringWires(prev, ends, 0.04); prev = ends; // B7: the conductors from the last pylon
  }
  return n;
}
/** A free spot for a hedgehog at (x, z): dry, level, nothing built or grown, no road under it or beside it. */
function trapSpot(x, z) {
  const N = world.N, g = groundOf(x, z);
  if (x < 3 || z < 3 || x > N - 4 || z > N - 4 || wetGround(x + N * z, g, 1)) return false;
  for (let b = -1; b <= 1; b++) for (let a = -1; a <= 1; a++) { const i = x + a + N * (z + b); if (world.road[i] || world.sown[i] || world.bld[i] || world.hmap[i] > groundOf(x + a, z + b) || Math.abs(groundOf(x + a, z + b) - g) > 0) return false; }
  return true;
}
/** trap_clusters clusters of three to five hedgehogs beside the roads, a few metres off them: obstacles for vehicles, cover for infantry. */
function trapClusters(sites) {
  const N = world.N, roads = [];
  for (let i = 0; i < N * N; i++) if (world.road[i]) roads.push(i);
  let n = 0;
  for (let c = 0; c < Math.round(tune.trap_clusters) && roads.length; c++) {
    const r = roads[Math.floor(rng() * roads.length)], ax = r % N, az = (r / N) | 0, k0 = 3 + Math.floor(rng() * 3);
    for (let k = 0, tries = 0; k < k0 && tries < 30; tries++) {
      const x = Math.round(ax + (rng() - 0.5) * 12), z = Math.round(az + (rng() - 0.5) * 12);
      if (!trapSpot(x, z)) continue;
      hedgehog(x, z, groundOf(x, z)); keepArea(x - 1, z - 1, 3, 3, 0); n++; k++;
    }
  }
  return n;
}

/**
 * Finds a free, dry, fairly flat footprint w x d (plus margin) away from the sites, the roads and anything
 * already built. Returns {x, z, g} with g the height to level it to, or null.
 */
/**
 * A free area for a w x d building. With o.score (js/settle.js: farmScore, villageScore...) the best of up to
 * o.pick good areas found: buildings go where the land suits them (iteration 80); without it, the first found.
 */
function findArea(w, d, o) {
  const N = world.N, m = o.margin ?? 2, flat = o.flat ?? 3, road = o.road ?? 3;
  let best = null, bs = -1e9, got = 0;
  for (let tries = 0; tries < (o.tries || 60); tries++) {
    const x = o.cx != null ? Math.round(o.cx + (rng() - 0.5) * 2 * o.r - w / 2) : 6 + Math.floor(rng() * (N - 12 - w));
    const z = o.cz != null ? Math.round(o.cz + (rng() - 0.5) * 2 * o.r - d / 2) : 6 + Math.floor(rng() * (N - 12 - d));
    if (x < 5 || z < 5 || x + w > N - 5 || z + d > N - 5) continue;
    if (!areaOK(x, z, w, d, m, flat, road, o.sites)) continue;
    const A = { x, z, g: areaG(x, z, w, d) };
    if (!o.score) return A;
    const s = o.score(A, w, d) + rng() * 0.5; if (s > bs) { bs = s; best = A; }
    if (++got >= (o.pick || 6)) break;
  }
  return best;
}
function areaG(x, z, w, d) { let s = 0, n = 0; for (let dz = 0; dz < d; dz++) for (let dx = 0; dx < w; dx++) { s += groundOf(x + dx, z + dz); n++; } return Math.max(world.WL + 1, Math.round(s / n)); }
function areaOK(x, z, w, d, m, flat, road, sites) {
  const N = world.N, WL = world.WL;
  let lo = 99, hi = 0;
  for (let dz = -m; dz < d + m; dz++) for (let dx = -m; dx < w + m; dx++) {
    const xx = x + dx, zz = z + dz; if (!inMap(xx, zz)) return false;
    const i = xx + N * zz, g = groundOf(xx, zz);
    if (wetGround(i, g, 1) || world.bld[i] || world.keep[i] || world.hmap[i] > g) return false; // water, a building, a kept place (the garage), anything built or grown
    if (dx >= 0 && dz >= 0 && dx < w && dz < d) { lo = Math.min(lo, g); hi = Math.max(hi, g); }
  }
  if (hi - lo > flat) return false;
  for (let dz = -road; dz < d + road; dz++) for (let dx = -road; dx < w + road; dx++) if (inMap(x + dx, z + dz) && world.road[x + dx + N * (z + dz)]) return false;
  for (const s of sites || []) { const r = padR(s) + 4, cx = Math.max(x, Math.min(x + w, s.x)), cz = Math.max(z, Math.min(z + d, s.z)); if (Math.hypot(cx - s.x, cz - s.z) < r) return false; }
  return true;
}
/** Builds something on a found area: levels the ground first, then calls make(x, z, g). */
function onArea(A, w, d, make) { if (!A) return false; levelGround(A.x, A.z, w, d, A.g, 1); recomputeArea(A.x - 2, A.z - 2, w + 4, d + 4); make(A.x, A.z, A.g); keepArea(A.x, A.z, w, d, 1); recomputeArea(A.x - 5, A.z - 5, w + 10, d + 10); return true; }
/** Marks a box (plus margin) as kept: nothing else is built there and no tree grows. */
function keepArea(x0, z0, w, d, m) { for (let z = z0 - m; z < z0 + d + m; z++) for (let x = x0 - m; x < x0 + w + m; x++) if (inMap(x, z)) world.keep[x + world.N * z] = 1; }
function recomputeArea(x0, z0, w, d) { for (let z = z0; z < z0 + d; z++) for (let x = x0; x < x0 + w; x++) if (inMap(x, z)) recomputeColumn(x, z); }

/** A farmstead: farmhouse, barn, a silo or a water tower, hay, a fence round the yard. */
function farmstead(sites) {
  const A = findArea(18, 16, { sites, flat: 3, margin: 2, score: farmScore, tries: 120 }); // low, flat land near water (js/settle.js)
  if (!A) return false;
  levelGround(A.x, A.z, 18, 16, A.g, 1); recomputeArea(A.x - 2, A.z - 2, 22, 20);
  const g = A.g;
  farmhouse(A.x + 1, A.z + 1, g, [0, 1]);
  barn(A.x + 10, A.z + 1, g, [0, 1]);
  if (rng() < 0.5) silo(A.x + 4, A.z + 12, g); else waterTower(A.x + 2, A.z + 10, g);
  for (let k = 0; k < 4; k++) { const hx = A.x + 9 + k * 2, hz = A.z + 13; put(hx, g, hz, V.HAY); put(hx + 1, g, hz, V.HAY); if (k % 2) put(hx, g + 1, hz, V.HAY); }
  plotFence(A.x, A.z + 15, 18, true, 'fence', 7, 9); plotFence(A.x + 17, A.z, 15, false, 'fence', 5, 7); // B1: a fence round the yard, a gate in each side
  addProp('barrel', A.x + 8.5, g, A.z + 7.5, { ay: g - 1, crush: true, col: 0x56693a });
  keepArea(A.x, A.z, 18, 16, 1);
  recomputeArea(A.x - 4, A.z - 4, 26, 24);
  settleTrack(A.x + 8, A.z + 9); // a dirt track from the yard down to the road (js/settle.js)
  return true;
}
/** A village: a church (or a well) on a paved square, houses round it with their doors to the square. */
function village(sites) {
  const C = findArea(12, 12, { sites, flat: 3, margin: 3, tries: 160, score: villageScore }); // off a road, near water (js/settle.js)
  if (!C) return false;
  const cx = C.x + 6, cz = C.z + 6;
  levelGround(C.x, C.z, 12, 12, C.g, 1);
  for (let dz = 0; dz < 12; dz++) for (let dx = 0; dx < 12; dx++) { const x = C.x + dx, z = C.z + dz, g = groundOf(x, z); if (g > 0) world.vox[vi(x, g - 1, z)] = V.ROAD; }
  recomputeArea(C.x - 2, C.z - 2, 16, 16); keepArea(C.x, C.z, 12, 12, 1);
  if (rng() < 0.65) { church(C.x + 3, C.z + 2, C.g, [0, 1]); belltower(C.x + 10, C.z + 8, C.g); keepArea(C.x + 10, C.z + 8, 3, 3, 1); } // B2: the bell tower stands apart, a metre off the nave
  else { cylinder(cx, cz, 1.6, C.g, 1, V.CONC, null, null); addProp('well', cx + 0.5, C.g + 1, cz + 0.5, { ay: C.g }); }
  recomputeArea(C.x - 4, C.z - 4, 20, 20);
  let n = 0; const lived = rng() < tune.village_lived ? 'folk' : null; // (some villages still have people: A6)
  const P = Math.round(tune.plot_margin); // B1: each house on its plot, walled or fenced, its gate toward the square
  for (let k = 0; k < 40 && n < 7; k++) {
    const a = rng() * 6.283, rr = 13 + P + rng() * 6, w = 5 + Math.floor(rng() * 3), d = 5 + Math.floor(rng() * 2);
    const hx = Math.round(cx + Math.cos(a) * rr - w / 2), hz = Math.round(cz + Math.sin(a) * rr - d / 2);
    if (hx < 5 + P || hz < 5 + P || hx + w > world.N - 5 - P || hz + d > world.N - 5 - P || !areaOK(hx, hz, w, d, 1 + P, 3, 2, sites)) continue;
    const face = [cx - (hx + w / 2), cz - (hz + d / 2)];
    onArea({ x: hx, z: hz, g: areaG(hx, hz, w, d) }, w, d, (x, z, gg) => buildHouse(x, z, w, d, gg, { lived, wall: [V.PLAST, V.BRICK, V.PLAST, V.ADOBE][Math.floor(rng() * 4)], corner: V.BRICK, roof: rng() < 0.8 ? 'gable' : 'flat', roofT: rng() < 0.75 ? V.TILE : V.METAL, chimney: rng() < 0.5, floors: rng() < 0.3 ? 2 : 1, shape: rng() < 0.3 ? 'L' : 'rect', face }));
    if (P > 0) plotRing(hx - P - 1, hz - P - 1, w + 2 * P + 2, d + 2 * P + 2, face, rng() < 0.5 ? 'wall' : 'fence');
    n++;
  }
  settleTrack(C.x + 1, C.z + 11); // a track from the square to the road (js/settle.js)
  return true;
}
/**
 * The ruined city (B1, iteration 138: an urban fabric, not houses scattered on a grid): a street grid over a
 * district of the map. Each block is a lot 20 x 12 m ringed by a sidewalk a metre wide with its kerb, between
 * carriageways street_w wide of asphalt broken in patches. A lot holds (B2):
 *  - a terrace (city_rows of them): row houses 5-7 m wide along both long streets, back to back over a 2 m yard,
 *    a metre's alley between two (closed at the street by a wall, some of them): a continuous street front;
 *  - a small block of flats, masonry of 3-5 storeys, or a frame block of 3-5 with balconies and shops (or, a
 *    landmark or two a map, a tower), along the front street, yard walls closing the rest of both fronts;
 *  - an empty lot: rubble, a broken wall along the street.
 * Then its street furniture (B7): lamps on the sidewalks, a dumpster or two, a burnt-out wreck in the street.
 */
function cityGrid(sites, ns) {
  const N = world.N, BX = 20, BZ = 12, SW = Math.round(tune.street_w), SX = BX + 2 + SW, SZ = BZ + 2 + SW, ox = 6 + Math.floor(rng() * 6), oz = 6 + Math.floor(rng() * 6);
  const district = (x, z) => fbm(x / 60, z / 60, ns + 91, 2) > 0.36;
  const lots = [];
  for (let bz = 0; oz + bz * SZ + BZ < N - 6; bz++) for (let bx = 0; ox + bx * SX + BX < N - 6; bx++) {
    const x = ox + bx * SX, z = oz + bz * SZ; if (district(x + BX / 2, z + BZ / 2)) lots.push([x, z]);
  }
  // the carriageways round every lot of the district: asphalt, broken in patches to the gravel under it (B7)
  for (const [x, z] of lots) for (let dz = -1 - SW; dz < BZ + 1 + SW; dz++) for (let dx = -1 - SW; dx < BX + 1 + SW; dx++) {
    if (dx >= -1 && dz >= -1 && dx <= BX && dz <= BZ) continue; // the lot and its sidewalk
    const xx = x + dx, zz = z + dz; if (!inMap(xx, zz) || world.road[xx + N * zz]) continue;
    if (sites.some(s => Math.hypot(xx - s.x, zz - s.z) < padR(s) + 1)) continue;
    paveCol(xx, zz, fbm(xx / 3.5, zz / 3.5, ns + 17, 2) < tune.asph_broken ? V.DIRT : V.ROAD);
  }
  let built = 0;
  for (const [lx, z] of lots) {
    // a lot the water, a road or the land's levels cut into: its halves, 9 m each, a paved passage of 2 m between them
    const parts = areaOK(lx, z, BX, BZ, 0, 4, 1, sites) ? [[lx, BX]] : [[lx, 9], [lx + BX - 9, 9]].filter(([px, pw]) => areaOK(px, z, pw, BZ, 0, 4, 1, sites));
    for (const [x, W] of parts) {
      const g = areaG(x, z, W, BZ), r = rng();
      levelGround(x, z, W, BZ, g, 1); recomputeArea(x - 2, z - 2, W + 4, BZ + 4);
      if (r < tune.city_rows) terraceBlock(x, z, g, W, BZ);
      else if (r < tune.city_rows + 0.3) flatsBlock(x, z, g, W, BZ, false);
      else if (r < tune.city_rows + 0.47) flatsBlock(x, z, g, W, BZ, true);
      else emptyLot(x, z, g, W, BZ);
      keepArea(x, z, W, BZ, 1);
      sidewalk(x - 1, z - 1, W + 2, BZ + 2);
      streetFurniture(x, z, g, W, BZ, sites);
      recomputeArea(x - 4, z - 4, W + 8, BZ + 8);
      built++;
    }
  }
  return built;
}
/** Sets a column's top ground voxel to t (asphalt, its broken patches) where nothing stands on the natural ground. */
function paveCol(x, z, t) {
  if (!inMap(x, z)) return false;
  const i = x + world.N * z, g = groundOf(x, z);
  if (g < 1 || world.hmap[i] !== g || wetGround(i, g, 0.5)) return false;
  world.vox[vi(x, g - 1, z)] = t; return true;
}
/**
 * B1: a sidewalk round a lot, a metre wide (the ring of the box w x d from (x0, z0)): slabs 25 cm thick on the ground
 * (PAVE), a concrete kerb along the street edge, a slab gone here and there (pave_broken). Its own structure where the
 * columns are free; written into the buildings' margins (where their eaves and rubble go) where they are not.
 */
function sidewalk(x0, z0, w, d) {
  const N = world.N, cols = new Set(), ring = [];
  let lo = 99, hi = 0;
  for (let dz = 0; dz < d; dz++) for (let dx = 0; dx < w; dx++) {
    if (dx > 0 && dz > 0 && dx < w - 1 && dz < d - 1) continue;
    const x = x0 + dx, z = z0 + dz; if (!inMap(x, z)) continue;
    const i = x + N * z, g = groundOf(x, z); if (g < 1 || wetGround(i, g, 0.5) || world.road[i]) continue;
    ring.push([dx, dz, x, z, g]); if (!world.sown[i]) cols.add(i); lo = Math.min(lo, g); hi = Math.max(hi, g);
  }
  if (!ring.length) return null;
  const S = newStruct(x0, z0, w, d, lo, hi - lo + 1, 0, cols), F = S.F, touched = new Set([S]); S.obj = true;
  for (const [dx, dz, x, z, g] of ring) for (let iz = 0; iz < F; iz++) for (let ix = 0; ix < F; ix++) {
    const kerb = (dx === 0 && ix === 0) || (dx === w - 1 && ix === F - 1) || (dz === 0 && iz === 0) || (dz === d - 1 && iz === F - 1);
    if (!kerb && hash2((x * F + ix) >> 1, (z * F + iz) >> 1, 913) < tune.pave_broken) continue; // a slab gone
    const T = fput(x + (ix + 0.5) / F, g + 0.5 / F, z + (iz + 0.5) / F, kerb ? FM.CONC : FM.PAVE); if (T) touched.add(T);
  }
  for (const T of touched) { projectStruct(T); world.sdirty.add(T.id); }
  return S;
}
/** The wall, half a metre thick, that closes a metre's alley at the street (a column at (x, z), its half toward the street: off 0 or 0.5). */
function alleyWall(x, z, g, ax, off, h, m) {
  const touched = new Set();
  for (let a = 0.125; a < 1; a += 0.25) for (let b = 0.125; b < 0.5; b += 0.25) for (let y = g + 0.125; y < g + h; y += 0.25) {
    const T = fput(ax ? x + a : x + off + b, y, ax ? z + off + b : z + a, y > g + h - 0.25 ? FM.CONC : m); if (T) touched.add(T);
  }
  for (const T of touched) { projectStruct(T); world.sdirty.add(T.id); }
}
/**
 * B2: a row house, w (5-7) metres of street front and d deep, 2-4 storeys of masonry (plaster in its own colour, or
 * brick), a pitched roof with its ridge along the street or a flat one behind a parapet, the door to the street;
 * with shop a shop's front on the ground floor (its shutter half down, shut or gone) and its sign over it.
 */
function rowHouse(x, z, w, d, g, face, shop) {
  const brick = rng() < 0.35, fl = 2 + Math.floor(rng() * 3);
  const b = buildHouse(x, z, w, d, g, { wall: brick ? V.BRICK : V.PLAST, corner: brick ? V.BRICK : rng() < 0.4 ? V.BRICK : V.PLAST, floors: fl,
    roof: rng() < 0.55 ? 'gable' : 'flat', roofT: rng() < 0.8 ? V.TILE : V.METAL, chimney: rng() < 0.4, face, shopFront: shop,
    shutter: shop ? [0, 1, 1, 2][Math.floor(rng() * 4)] : 0, ruin: tune.struct_ruin * (0.5 + rng() * 0.9) });
  if (shop) shopSign(x, z, w, d, g, face);
  return b;
}
/** A shop's sign on the front wall over its windows (gone when that wall is). */
function shopSign(x, z, w, d, g, face) {
  const [fx, fz] = face, len = Math.max(2, Math.min(4.5, (fx ? d : w) - 2.5)), y = g + 2.55, tex = ['farmacia', 'alimentari', 'tabacchi', 'ferramenta', 'bar', 'hotel', 'market'][Math.floor(rng() * 7)];
  const cx = fx > 0 ? x + w + 0.12 : fx < 0 ? x - 0.12 : x + w / 2, cz = fz > 0 ? z + d + 0.12 : fz < 0 ? z - 0.12 : z + d / 2;
  const yaw = fx > 0 ? Math.PI / 2 : fx < 0 ? -Math.PI / 2 : fz < 0 ? Math.PI : 0;
  addProp('sign', cx, y, cz, { yaw, tex, w: len, h: 0.62, ax: Math.floor(fx > 0 ? x + w - 1 : fx < 0 ? x : x + w / 2), ay: g + 2, az: Math.floor(fz > 0 ? z + d - 1 : fz < 0 ? z : z + d / 2) });
}
/** The widths (5-7 m) of the houses in a row len metres long, a metre's alley between two. */
function rowWidths(len) {
  for (let t = 0; t < 40; t++) {
    const ws = []; let s = -1;
    while (s < len - 5) { const w = 5 + Math.floor(rng() * 3); if (s + 1 + w > len) break; ws.push(w); s += 1 + w; }
    if (s === len - 1 || s === len) return ws.map((w, i) => i === ws.length - 1 ? w + (len - s) : w);
  }
  return [len];
}
/** B1/B2: a terrace block - row houses along both long streets, back to back over a 2 m yard, their alleys closed at the street (some). */
function terraceBlock(x, z, g, BX, BZ) {
  const D = Math.floor((BZ - 2) / 2);
  for (const [rz, face, off, wz] of [[z + BZ - D, [0, 1], 0.5, z + BZ - 1], [z, [0, -1], 0, z]]) {
    let px = x;
    const ws = rowWidths(BX);
    ws.forEach((w, k) => {
      rowHouse(px, rz, w, D, g, face, rng() < tune.shop_share);
      px += w;
      if (k < ws.length - 1) { if (rng() < 0.6) alleyWall(px, wz, g, true, off, 2.5, rng() < 0.5 ? FM.BRICK : FM.CONC); px += 1; }
    });
  }
}
/**
 * B2: a block of flats on the front street - masonry of 3-5 storeys (plastered, a stone ground floor, string courses,
 * quoins), or (frame) a concrete frame of 3-5 with balconies and shops, a stair core; a tower now and then (city_tower,
 * at most tower_max a map). Yard walls close the rest of the front and the back street.
 */
function flatsBlock(x, z, g, BX, BZ, frame) {
  const tower = frame && BX >= 12 && (world.towerN || 0) < tune.tower_max && rng() < tune.city_tower;
  if (tower) world.towerN = (world.towerN || 0) + 1;
  const w = tower ? 12 : Math.min(BX, 11 + Math.floor(rng() * 6)), d = tower ? 10 : 8 + Math.floor(rng() * 3), bx = rng() < 0.5 ? x : x + BX - w, bz = z + BZ - d;
  const maxF = Math.max(3, Math.floor((VH - g - 7) / 3));
  const fl = Math.min(maxF, tower ? tune.tower_floors_min + Math.floor(rng() * (tune.tower_floors_max - tune.tower_floors_min + 1)) : 3 + Math.floor(rng() * 3));
  const brick = !frame && rng() < 0.4;
  buildHouse(bx, bz, w, d, g, { wall: brick ? V.BRICK : frame ? (rng() < 0.5 ? V.PLAST : V.BRICK) : V.PLAST, corner: V.CONC, floors: fl, face: [0, 1],
    shape: !tower && w >= 13 && rng() < 0.35 ? 'L' : 'rect', system: frame ? 'frame' : 'masonry', shop: frame && rng() < 0.7, shopFront: !frame && rng() < tune.shop_share,
    shutter: [0, 1, 2][Math.floor(rng() * 3)], balcony: frame && !tower && rng() < 0.75, skeleton: tower && rng() < 0.4, ruin: tune.struct_ruin * (0.8 + rng() * 0.6) });
  const t = rng() < 0.5 ? V.BRICK : V.CONC, rest = bx === x ? [x + w + 1, BX - w - 1] : [x, BX - w - 1];
  if (rest[1] > 1) perimWall(rest[0], z + BZ - 1, rest[1], true, g, t); // the rest of the front
  perimWall(x, z, BX, true, g, t); // the back street
}
/** An empty lot: heaps of rubble, a broken wall along the front street. */
function emptyLot(x, z, g, BX, BZ) {
  for (let k = 0; k < 26; k++) { const rx = x + Math.floor(rng() * BX), rz = z + Math.floor(rng() * BZ); put(rx, colTop(rx, rz), rz, rng() < 0.5 ? V.CONC : V.BRICK); }
  recomputeArea(x, z, BX, BZ);
  perimWall(x, z + BZ - 1, BX, true, g, rng() < 0.5 ? V.BRICK : V.CONC);
}
/**
 * B7: a lot's street furniture - lamps at the sidewalk's corners and along its long sides (some gone), a dumpster or
 * two by the kerb, a burnt-out wreck in the carriageway.
 */
function streetFurniture(x, z, g, BX, BZ, sites) {
  const N = world.N, lamp = (lx, lz, yaw) => { const lg = groundOf(lx, lz); if (inMap(lx, lz) && rng() < tune.lamp_share && Math.abs(lg - g) <= 1) addProp('lamp', lx + 0.5, lg + 0.25, lz + 0.5, { ay: lg - 1, crush: true, yaw }); };
  lamp(x - 1, z - 1, Math.PI * 0.75); lamp(x + BX, z - 1, Math.PI * 0.25); lamp(x - 1, z + BZ, -Math.PI * 0.75); lamp(x + BX, z + BZ, -Math.PI * 0.25);
  if (BX >= 15) for (const lx of [x + Math.round(BX / 3), x + Math.round(BX * 2 / 3)]) { lamp(lx, z - 1, Math.PI / 2); lamp(lx, z + BZ, -Math.PI / 2); }
  for (let k = 0; k < 2; k++) if (rng() < tune.dumpster_share) {
    const south = rng() < 0.5, dx = x + 1 + Math.floor(rng() * (BX - 3)), dz = south ? z + BZ + 1 : z - 2; // the lane by the kerb
    if (areaOK(dx, dz, 2, 1, 0, 1, 0, sites)) dumpster(dx, dz, groundOf(dx, dz), true);
  }
  if (rng() < 0.55) { // a wreck in the street, burnt out (A7)
    const ax = rng() < 0.5, cx = ax ? x + Math.floor(rng() * (BX - 4)) : x + BX + 2, cz = ax ? z + BZ + 2 : z + Math.floor(rng() * (BZ - 4));
    if (areaOK(cx, cz, ax ? 4 : 2, ax ? 2 : 4, 0, 1, 0, sites)) { carWreck(cx, cz, colTop(cx, cz), ax); recomputeArea(cx, cz, 4, 4); }
  }
}
/** B7: a dumpster, 1.75 x 1 m and 1.25 m tall (along x when ax): a painted steel bin, hollow, its lid half open or gone. Cover. */
function dumpster(x, z, g, ax) {
  const S = objStruct(x, z, ax ? 2 : 1, ax ? 1 : 2, g, 2), m = FM.METAL;
  S.tint = { m, hex: [0x3f5a3a, 0x5e6466, 0x7a6232, 0x41536a][Math.floor(rng() * 4)] };
  const bx = (l0, y0, w0, l1, y1, w1, mm) => ax ? fbox(S, x + l0, y0, z + w0, x + l1, y1, z + w1, mm) : fbox(S, x + w0, y0, z + l0, x + w1, y1, z + l1, mm);
  bx(0.125, g, 0, 1.875, g + 1.25, 1, m); bx(0.375, g + 0.25, 0.25, 1.625, g + 1.25, 0.75, 0); // the bin, hollow
  const v = rng(); if (v < 0.5) bx(0.125, g + 1.25, 0, 1, g + 1.5, 1, m); else if (v < 0.8) bx(0.125, g + 1.25, 0.75, 1.875, g + 2, 1, m); // a lid down, or one up against the back
  bx(0, g + 0.75, 0.25, 0.125, g + 1, 0.75, FM.RUST); bx(1.875, g + 0.75, 0.25, 2, g + 1, 0.75, FM.RUST); // the handles
  projectStruct(S); world.sdirty.add(S.id);
}
/** B1: a plot's enclosure, the ring of the box w x d from (x0, z0), its 2 m gate in the middle of the side toward face (a wall or a fence). */
function plotRing(x0, z0, w, d, face, kind) {
  const side = Math.abs(face[0]) > Math.abs(face[1]) ? (face[0] > 0 ? 'e' : 'w') : (face[1] > 0 ? 's' : 'n'), gx = Math.floor(w / 2) - 1, gz = Math.floor(d / 2) - 2;
  const gate = (s, g0) => side === s ? [g0, g0 + 2] : [-1, -1];
  plotFence(x0, z0, w, true, kind, ...gate('n', gx)); plotFence(x0, z0 + d - 1, w, true, kind, ...gate('s', gx));
  plotFence(x0, z0 + 1, d - 2, false, kind, ...gate('w', gz)); plotFence(x0 + w - 1, z0 + 1, d - 2, false, kind, ...gate('e', gz));
}
/**
 * B1: a plot's wall or fence, len metres from (x0, z0) along x (ax) or z, following the ground column by column,
 * a gap from gap0 to gap1 (metres along it) for the gate. A wall: brick or concrete half a metre thick, 1 m tall
 * under a concrete coping, broken down here and there; a fence: posts every 2 m, two rails, pickets with gaps.
 * Never on a road, in water, on what is built.
 */
function plotFence(x0, z0, len, ax, kind, gap0 = -1, gap1 = -1) {
  const N = world.N, cells = []; let lo = 99, hi = 0;
  for (let k = 0; k < len; k++) {
    if (k >= gap0 && k < gap1) continue;
    const x = ax ? x0 + k : x0, z = ax ? z0 : z0 + k; if (!inMap(x, z)) continue;
    const i = x + N * z, g = groundOf(x, z); if (g < 1 || world.sown[i] || world.road[i] || world.bld[i] || wetGround(i, g, 0.5) || world.hmap[i] > g) continue;
    cells.push([k, x, z, g]); lo = Math.min(lo, g); hi = Math.max(hi, g);
  }
  if (!cells.length) return null;
  const S = objStruct(x0, z0, ax ? len : 1, ax ? 1 : len, lo, hi - lo + 2), wall = kind === 'wall', m = wall ? (rng() < 0.5 ? FM.BRICK : FM.CONC) : FM.WOOD, ns = Math.floor(rng() * 9999);
  if (wall) S.tint = buildingTint(m);
  for (const [k, x, z, g] of cells) {
    const pan = (a0, y0, a1, y1, t0, t1, mm) => ax ? fbox(S, x + a0, y0, z + t0, x + a1, y1, z + t1, mm) : fbox(S, x + t0, y0, z + a0, x + t1, y1, z + a1, mm);
    const h = hash2(x, z, ns);
    if (wall) {
      if (h < 0.1) { pan(0, g, 1, g + 0.25 + Math.floor(hash2(x, z, ns + 1) * 2) * 0.25, 0.25, 0.75, m === FM.BRICK ? FM.RUBB : FM.RUBC); continue; } // broken down
      const top = h < 0.22 ? g + 0.75 : g + 1.25;
      pan(0, g, 1, top - 0.25, 0.25, 0.75, m); pan(0, top - 0.25, 1, top, 0.25, 0.75, FM.CONC); // the wall, its coping
    } else {
      if (k % 2 === 0) pan(0.375, g, 0.625, g + 1.25, 0.375, 0.625, FM.WOOD); // a post
      if (h > 0.15) pan(0, g + 0.5, 1, g + 0.75, 0.375, 0.625, FM.WOOD); // the rails, one gone here and there
      if (hash2(x, z, ns + 3) > 0.15) pan(0, g + 0.95, 1, g + 1.2, 0.375, 0.625, FM.WOOD);
      for (let a = 0; a < 1; a += 0.5) if (hash2(x * 2 + a * 2, z, ns + 5) > 0.35) pan(a + 0.125, g + 0.25, a + 0.375, g + 1.125, 0.375, 0.625, FM.WOOD); // pickets
    }
  }
  projectStruct(S); world.sdirty.add(S.id);
  return S;
}
/**
 * B2 (iteration 138): a village church's bell tower, 3 x 3 m and bell_h tall, a metre off the nave: masonry half a
 * metre thick (one colour), concrete quoins and a course every 4 m, a door at the foot, the belfry's arched openings
 * on all four sides with the bell hung from a beam, a pyramid roof of tiles and a cross. Shot through on one side, some.
 */
function belltower(x, z, g) {
  const H = tune.bell_h, S = objStruct(x, z, 3, 3, g, H + 4), m = rng() < 0.6 ? FM.BRICK : FM.PLAST, F = S.F;
  S.tint = buildingTint(m);
  fbox(S, x, g, z, x + 3, g + H, z + 3, m);
  for (let y = 4; y < H - 3; y += 4) fbox(S, x, g + y, z, x + 3, g + y + 0.25, z + 3, FM.CONC); // the courses
  for (const [a, b] of [[0, 0], [2.5, 0], [0, 2.5], [2.5, 2.5]]) fbox(S, x + a, g, z + b, x + a + 0.5, g + H, z + b + 0.5, FM.CONC); // the quoins
  fbox(S, x, g + H - 3.25, z, x + 3, g + H - 3, z + 3, FM.CONC); fbox(S, x, g + H - 0.25, z, x + 3, g + H, z + 3, FM.CONC); // the belfry's sill and cornice
  fbox(S, x + 0.5, g + 0.25, z + 0.5, x + 2.5, g + H - 0.25, z + 2.5, 0); // hollow, on a floor
  fbox(S, x + 1, g + 0.25, z + 2.5, x + 2, g + 2.5, z + 3, 0); // the door
  fbox(S, x + 1, g + H - 3, z, x + 2, g + H - 1, z + 3, 0); fbox(S, x, g + H - 3, z + 1, x + 3, g + H - 1, z + 2, 0); // the belfry's openings
  fbox(S, x + 1.25, g + H - 1, z, x + 1.75, g + H - 0.75, z + 3, 0); fbox(S, x, g + H - 1, z + 1.25, x + 3, g + H - 0.75, z + 1.75, 0); // their arched heads
  fbox(S, x + 0.5, g + H - 1.25, z + 1.375, x + 2.5, g + H - 1, z + 1.625, FM.BEAM); fbox(S, x + 1.125, g + H - 2.25, z + 1.125, x + 1.875, g + H - 1.25, z + 1.875, FM.RUST); // the bell on its beam
  for (let k = 0; k < 6; k++) { const i = k * 0.25; fbox(S, x + i, g + H + k * 0.25, z + i, x + 3 - i, g + H + (k + 1) * 0.25, z + 3 - i, FM.TILE); } // the pyramid roof
  fbox(S, x + 1.375, g + H + 1.5, z + 1.375, x + 1.625, g + H + 3, z + 1.625, FM.RUST); fbox(S, x + 1.125, g + H + 2.25, z + 1.375, x + 1.875, g + H + 2.5, z + 1.625, FM.RUST); // the cross
  if (rng() < tune.struct_ruin) { const a = rng() * 6.28, y = 3 + rng() * (H - 7); carveSphere(S, (1.5 + Math.cos(a) * 1.5) * F, y * F, (1.5 + Math.sin(a) * 1.5) * F, F * (0.7 + rng() * 0.6), true); }
  projectStruct(S); world.sdirty.add(S.id);
}
/**
 * B7 (iteration 138): a wooden power pole 7.5 m tall, a cross arm 1.5 m across the line (ux, uz) with two glass
 * insulators. Returns where its two wires hang from (and the arm's cells, to know when it is gone).
 */
function powerPole(x, z, g, ux, uz) {
  const H = tune.pole_h, S = objStruct(x - 1, z - 1, 3, 3, g, H + 1), cx = x + 0.5, cz = z + 0.5, lean = rng() < 0.2 ? (rng() - 0.5) * 0.8 : 0;
  fbeam(S, cx, g, cz, cx + lean * uz, g + H, cz - lean * ux, 0.25, FM.WOOD);
  const tx = cx + lean * uz, tz = cz - lean * ux, y = g + H - 0.5;
  fbeam(S, tx - ux * 0.9, y, tz - uz * 0.9, tx + ux * 0.9, y, tz + uz * 0.9, 0.25, FM.WOOD);
  const ends = [-0.75, 0.75].map(s => { const px = tx + ux * s, pz = tz + uz * s; fbox(S, px - 0.125, y + 0.25, pz - 0.125, px + 0.125, y + 0.5, pz + 0.125, FM.GLASS); return { p: [px, y + 0.5, pz], at: [px, y + 0.125, pz] }; });
  projectStruct(S); world.sdirty.add(S.id);
  return ends;
}
/** B7: wires from the ends of one line of supports to the next (each end {p: where it hangs from, at: the cell that holds it}), sagging sag x span. */
function stringWires(A, B, sag) {
  if (!A || !B) return;
  for (let k = 0; k < Math.min(A.length, B.length); k++) {
    // pair each end with the nearer of the next support's ends (the arms may face either way)
    const a = A[k], b = B.reduce((m, e) => Math.hypot(e.p[0] - a.p[0], e.p[2] - a.p[2]) < Math.hypot(m.p[0] - a.p[0], m.p[2] - a.p[2]) ? e : m, B[0]);
    world.wires.push({ a: a.p, b: b.p, ha: a.at, hb: b.at, sag });
  }
}
/**
 * B7: a line of power poles along a road (each road of a rural or village map), pole_gap cells apart and a few metres
 * off its side, wires from each to the next.
 */
function roadPoles(sites, path) {
  if (!path || path.length < 30 || tune.pole_gap <= 0) return 0;
  const N = world.N, off = tune.road_half_width + tune.road_shoulder + 2, gap = Math.round(tune.pole_gap), sd = rng() < 0.5 ? -1 : 1;
  let prev = null, n = 0;
  for (let i = 4; i < path.length - 4; i += gap) {
    const a = path[i - 3], b = path[i + 3], L = Math.hypot(b[0] - a[0], b[1] - a[1]) || 1, dx = (b[0] - a[0]) / L, dz = (b[1] - a[1]) / L;
    const x = Math.round(path[i][0] - dz * off * sd), z = Math.round(path[i][1] + dx * off * sd);
    if (x < 3 || z < 3 || x > N - 4 || z > N - 4 || !areaOK(x - 1, z - 1, 3, 3, 0, 3, 1, sites)) { prev = null; continue; }
    const ends = powerPole(x, z, groundOf(x, z), -dz, dx); keepArea(x - 1, z - 1, 3, 3, 0); n++;
    stringWires(prev, ends, 0.035); prev = ends;
  }
  return n;
}
/** B7: the wires drawn - each a sagging line between its two supports; gone when either support's cell is. */
function wiresView() {
  if (R3.wireMesh) { R3.propG.remove(R3.wireMesh); R3.wireMesh.geometry.dispose(); R3.wireMesh = null; }
  const W = (world.wires || []).filter(w => !w.dead); if (!W.length || !R3.propG) return;
  const pos = [], SEG = 10;
  for (const w of W) {
    const L = Math.hypot(w.b[0] - w.a[0], w.b[2] - w.a[2]), s = w.sag * L;
    for (let k = 0; k < SEG; k++) for (const t of [k / SEG, (k + 1) / SEG]) pos.push(w.a[0] + (w.b[0] - w.a[0]) * t, w.a[1] + (w.b[1] - w.a[1]) * t - 4 * s * t * (1 - t), w.a[2] + (w.b[2] - w.a[2]) * t);
  }
  const g = new THREE.BufferGeometry(); g.setAttribute('position', new THREE.Float32BufferAttribute(pos, 3));
  R3.wireMesh = new THREE.LineSegments(g, R3.wireMat || (R3.wireMat = new THREE.LineBasicMaterial({ color: 0x1c1915 })));
  R3.wireMesh.frustumCulled = false; R3.wireMesh.userData.own = true; R3.propG.add(R3.wireMesh);
}
/** Whether a wire's supports still hold it (their cell on the fine grid). */
function wireHeld(w) { return structSolidAt(w.ha[0], w.ha[1], w.ha[2]) === 1 && structSolidAt(w.hb[0], w.hb[1], w.hb[2]) === 1; }
/**
 * The structures of the map's layout, after the sites and the roads: farmsteads, villages, the city, petrol
 * stations, desert huts and lone ruins. freeSpot is genWorld's helper for the old ruins.
 */
function buildLayout(sites, placed, freeSpot, P, ns) {
  const L = LAYOUTS[world.layout];
  settleMaps(); // how far each cell lies from water and from a road (js/settle.js)
  if (L.build) L.build(placed, ns); // the layout's own buildings (the LAYOUTS entry)
  buildSettlement(sites, placed); // factions.js: the settlement of the faction holding the sector
  if (L.after) L.after(placed, ns);
  const rm = sites.roadMain; // a petrol station beside the main road
  if (rm && rm.length > 40 && rng() < 0.8) {
    const p = rm[Math.floor(rm.length * (0.4 + rng() * 0.3))];
    const A = findArea(9, 10, { sites: placed, cx: p[0], cz: p[1], r: 12, road: 2, tries: 90 });
    onArea(A, 9, 10, (x, z, g) => petrolStation(x, z, g));
  }
  for (let k = 0; k < P.ruins; k++) { const s = freeSpot(18, 2); if (s) { buildRuin(s); recomputeAll(); } }
  if (rng() < tune.industry_p) industrialZone(placed); // obstacles and industry
  world.pylons = powerLine(placed); world.traps = trapClusters(placed);
  world.poles = world.layout === 'rural' || world.layout === 'villages' ? (sites.roadPaths || [rm]).reduce((n, p) => n + roadPoles(placed, p), 0) : 0; // B7: power poles and their wires along the main road
}

// ---- The sites, rebuilt ---------------------------------------------------------------------------------------
/** A friendly outpost: three ruined houses in the corners no road crosses, doors to the yard, barrels and crates. */
function buildOutpost(s, home) {
  const g = s.g, N = world.N;
  const corners = [[-9, -9], [5, -9], [-9, 5], [5, 5]].filter(([a, b]) => {
    for (let dz = -1; dz <= 4; dz++) for (let dx = -1; dx <= 5; dx++) if (inMap(s.x + a + dx, s.z + b + dz) && world.road[s.x + a + dx + N * (s.z + b + dz)]) return false;
    return true;
  });
  corners.slice(0, 3).forEach(([a, b], k) => buildHouse(s.x + a, s.z + b, 5, 4, g, { lived: 'folk', wall: k === 1 ? V.PLAST : V.CONC, corner: V.CONC, face: [0, b < 0 ? 1 : -1], ruin: 0.3 + rng() * 0.3 }));
  for (let k = 0; k < 4; k++) addProp('barrel', s.x - 3 + k * 0.9, g, s.z + 3.5 + (k % 2) * 0.8, { ay: g - 1, crush: true, col: k % 2 ? 0x56693a : 0x8e4b27 });
  addProp('crate', s.x + 3.5, g, s.z - 3.5, { ay: g - 1, crush: true }); addProp('crate', s.x + 4.4, g, s.z - 3.3, { ay: g - 1, crush: true });
  s.home = home;
}
/**
 * The garage: a workshop hall open at the front, metal walls, a flat roof with a hazard-striped edge and the
 * OFFICINA sign, outside the outpost beside a gate, on levelled ground. Driving into it opens the garage menu.
 */
function buildGarage(s, R) {
  const N = world.N, WL = world.WL, W = 9, D = 8;
  let best = null;
  for (const [ux, uz] of [[1, 0], [-1, 0], [0, 1], [0, -1]]) for (const side of [1, -1]) {
    const px = -uz * side, pz = ux * side; // along the wall; the hall opens toward -p, the gate's axis
    const cx = s.x + ux * (R + 6) + px * 10, cz = s.z + uz * (R + 6) + pz * 10;
    let score = 0, lo = 99, hi = 0;
    for (let b = -5; b <= 5; b++) for (let a = -5; a <= 5; a++) {
      const x = cx + a, z = cz + b; if (!inMap(x, z) || x < 3 || z < 3 || x > N - 4 || z > N - 4) { score += 100; continue; }
      if (world.road[x + N * z] && Math.abs(a) <= 4 && Math.abs(b) <= 4) score += 100;
      const h = colTop(x, z); lo = Math.min(lo, h); hi = Math.max(hi, h);
      if (wetGround(x + N * z, h, 1)) score += 20;
    }
    score += (hi - lo) * 2;
    const gx = s.x + ux * (R + 2), gz = s.z + uz * (R + 2);
    if (inMap(gx, gz) && world.road[gx + N * gz]) score -= 4; // by the road's gate
    if (!best || score < best.score) best = { score, cx, cz, px, pz };
  }
  if (best.score >= 100) best = { cx: s.x + 6, cz: s.z + 6, px: 1, pz: 0 }; // nowhere outside: in the yard
  const { cx, cz, px, pz } = best;
  const alongX = px !== 0, w = alongX ? D : W, d = alongX ? W : D;
  const x0 = cx - Math.floor(w / 2), z0 = cz - Math.floor(d / 2);
  const g = Math.max(WL + 1, groundOf(cx, cz));
  levelGround(x0, z0, w, d, g, 2); recomputeArea(x0 - 3, z0 - 3, w + 6, d + 6);
  for (let dz = -4; dz < d + 4; dz++) for (let dx = -4; dx < w + 4; dx++) if (inMap(x0 + dx, z0 + dz)) world.keep[x0 + dx + N * (z0 + dz)] = 1; // nothing else is built here
  const front = (dx, dz) => alongX ? (px > 0 ? dx === 0 : dx === w - 1) : (pz > 0 ? dz === 0 : dz === d - 1);
  for (let dz = 0; dz < d; dz++) for (let dx = 0; dx < w; dx++) {
    const edge = dx === 0 || dz === 0 || dx === w - 1 || dz === d - 1, corner = (dx === 0 || dx === w - 1) && (dz === 0 || dz === d - 1);
    if (edge && (!front(dx, dz) || corner)) for (let y = 0; y < 4; y++) put(x0 + dx, g + y, z0 + dz, corner ? V.STRIPE : y === 3 ? V.RUST : V.METAL);
    put(x0 + dx, g + 4, z0 + dz, front(dx, dz) ? V.STRIPE : V.METAL);
  }
  // inside: a workbench along the back wall, a crane beam with its hook; outside: the sign over the front, tyres, barrels
  const bx = alongX ? (px > 0 ? x0 + w - 2 : x0 + 1) : x0 + 2, bz = alongX ? z0 + 2 : (pz > 0 ? z0 + d - 2 : z0 + 1);
  for (let k = 0; k < 3; k++) put(bx + (alongX ? 0 : k), g, bz + (alongX ? k : 0), V.WOOD);
  const fx = alongX ? (px > 0 ? x0 - 0.1 : x0 + w + 0.1) : cx + 0.5, fz = alongX ? cz + 0.5 : (pz > 0 ? z0 - 0.1 : z0 + d + 0.1);
  addProp('sign', fx, g + 5.5, fz, { yaw: Math.atan2(-px, -pz), tex: 'garage', w: 5.4, h: 1.8, ax: Math.floor(fx + px * 0.6), ay: g + 4, az: Math.floor(fz + pz * 0.6) });
  addProp('hook', cx + 0.5, g + 3.95, cz + 0.5, { ay: g + 4, ax: cx, az: cz, hang: true, yaw: alongX ? Math.PI / 2 : 0 });
  const outX = alongX ? (px > 0 ? x0 - 2 : x0 + w + 1) : x0 - 1, outZ = alongX ? z0 - 1 : (pz > 0 ? z0 - 2 : z0 + d + 1);
  addProp('tyres', outX + 0.5, g, outZ + 0.5, { ay: g - 1, crush: true }); addProp('tyres', outX + 1.4, g, outZ + 0.3, { ay: g - 1, crush: true });
  addProp('barrel', bx + 0.5 + (alongX ? 0 : 4), g, bz + 0.5 + (alongX ? 4 : 0), { ay: g - 1, crush: true, col: 0xa62f28 });
  s.shed = { x: cx + 0.5, z: cz + 0.5 };
}
/** A raider camp: a ruined concrete house in the middle (its garrison), the raiders' places round it, two fires. */
function buildCamp(c) {
  const g = c.g;
  c.spots = [];
  for (let a = 0; a < 64; a++) {
    const ang = a / 64 * Math.PI * 2;
    if ((a % 16) < 3) continue; // four ways in
    if (a % 5 === 0) c.spots.push({ x: c.x + 0.5 + Math.cos(ang) * 5.2, z: c.z + 0.5 + Math.sin(ang) * 5.2 });
  }
  buildHouse(c.x - 2, c.z - 2, 5, 5, g, { lived: 'raid', wall: V.CONC, corner: V.CONC, face: [0, 1], ruin: 0.35 + rng() * 0.3 });
  c.tower = { x: c.x + 3.5, z: c.z - 6.5 }; // the lookout's place (its tower comes back on the fine grid later)
  addProp('fire', c.x + 4.5, g, c.z + 3.5, { ay: g - 1 }); addProp('fire', c.x - 3.5, g, c.z + 3.5, { ay: g - 1 });
}
/** A sector's exit: a dashed yellow ring on the ground and striped beacon posts with green lights. */
function buildExit(s) {
  for (let dz = -9; dz <= 9; dz++) for (let dx = -9; dx <= 9; dx++) {
    const d = Math.hypot(dx, dz); if (d < 7.5 || d > 9) continue;
    if (((Math.atan2(dz, dx) + 7) * 4 | 0) % 2) continue; // dashed
    const x = s.x + dx, z = s.z + dz; if (!inMap(x, z)) continue;
    const t = colTop(x, z); if (t > 1) put(x, t - 1, z, V.YEL);
  }
  for (const [a, b] of [[-7, -7], [7, -7], [-7, 7], [7, 7]]) {
    const x = s.x + a, z = s.z + b, t = colTop(x, z); if (!inMap(x, z) || world.road[x + world.N * z]) continue;
    for (let y = 0; y < 4; y++) put(x, t + y, z, y % 2 ? V.STRIPE : V.METAL);
    addProp('beacon', x + 0.5, t + 4, z + 0.5, { ay: t + 3, ax: x, az: z });
  }
}
/** Extra dress for the Horde's fortress: stakes along the wall tops, skull banners on the towers. */
function dressFortress(f) {
  const g = f.g, R = 15;
  for (let k = -R; k <= R; k += 3) for (const [x, z] of [[f.x + k, f.z - R], [f.x + k, f.z + R], [f.x - R, f.z + k], [f.x + R, f.z + k]]) if (getV(x, g + 3, z) === V.CONC) put(x, g + 4, z, V.WOOD);
  for (const t of f.towers || []) addProp('sign', t.x, g + 9.6, t.z, { yaw: Math.PI / 4, tex: 'horde', w: 2.6, h: 2.6, ax: Math.floor(t.x), ay: g + 7, az: Math.floor(t.z) });
}

// ---- The view: material textures, props, markers, the biome's light -----------------------------------------------
/**
 * The voxel face atlas: one 32px tile per kind, a grey pattern the face colour multiplies (bricks, plaster,
 * roof tiles, corrugated metal, window panes, planks, sandbags, canvas, hazard stripes...). The patterns
 * give the buildings detail finer than a voxel.
 */
function makeVoxAtlas() {
  const T = 32, C = 8, Rw = 4, cv = document.createElement('canvas'); cv.width = T * C; cv.height = T * Rw;
  const x = cv.getContext('2d');
  const gr = v => 'rgb(' + v + ',' + v + ',' + v + ')';
  for (let k = 0; k < C * Rw; k++) {
    const ox = (k % C) * T, oy = Math.floor(k / C) * T, r = (a, b, w, h, v) => { x.fillStyle = gr(Math.max(0, Math.min(255, v | 0))); x.fillRect(ox + a, oy + b, w, h); };
    const noise = (n, lo, hi) => { for (let i = 0; i < n; i++) r(Math.floor(hash2(k, i, 41) * T), Math.floor(hash2(i, k, 42) * T), 1 + (hash2(k, i, 43) * 2 | 0), 1 + (hash2(i, k, 44) * 2 | 0), lo + hash2(k * 7, i, 45) * (hi - lo)); };
    r(0, 0, T, T, 255);
    switch (k) {
      case V.BRICK: case V.ADOBE: {
        const adobe = k === V.ADOBE;
        r(0, 0, T, T, adobe ? 230 : 150);
        for (let row = 0; row < 8; row++) for (let c = 0; c < 5; c++) { const bx2 = c * 8 - (row % 2) * 4; r(bx2 + 1, row * 4, 6, 3, (adobe ? 225 : 205) + hash2(row, c, k) * 45); }
        if (adobe) noise(40, 200, 250); break;
      }
      case V.PLAST: r(0, 0, T, T, 238); noise(90, 222, 255); break;
      case V.TILE: r(0, 0, T, T, 140); for (let row = 0; row < 4; row++) for (let c = 0; c < 5; c++) { const ox2 = c * 8 - (row % 2) * 4; r(ox2, row * 8, 7, 6, 205 + hash2(row, c, 9) * 50); r(ox2, row * 8 + 5, 7, 1, 170); } break;
      case V.METAL: for (let c = 0; c < 8; c++) { r(c * 4, 0, 2, T, 240); r(c * 4 + 2, 0, 1, T, 195); r(c * 4 + 3, 0, 1, T, 160); } noise(25, 150, 200); break;
      case V.GLASS: r(0, 0, T, T, 228); r(3, 3, T - 6, T - 6, 60); r(15, 3, 2, T - 6, 228); r(3, 15, T - 6, 2, 228); for (let i = 0; i < 8; i++) r(6 + i, 12 - i, 2, 1, 150); for (let i = 0; i < 6; i++) r(20 + i, 28 - i, 2, 1, 130); break;
      case V.CLOTH: for (let c = 0; c < 4; c++) { r(c * 8, 0, 4, T, 238); r(c * 8 + 4, 0, 4, T, 205); } noise(30, 180, 230); break;
      case V.STRIPE: for (let i = -T; i < T * 2; i += 12) for (let j = 0; j < T; j++) r(i + j, j, 6, 1, 36); break;
      case V.HAY: r(0, 0, T, T, 230); for (let i = 0; i < 70; i++) r(Math.floor(hash2(i, 1, 9) * T), Math.floor(hash2(i, 2, 9) * T), 5, 1, 170 + hash2(i, 3, 9) * 80); r(0, 10, T, 2, 130); r(0, 22, T, 2, 130); break;
      case V.PLANK: case V.WOOD: for (let c = 0; c < 4; c++) { r(c * 8, 0, 1, T, 130); r(c * 8 + 1, 0, 7, T, 205 + hash2(c, k, 3) * 45); for (let j = 0; j < 4; j++) r(c * 8 + 2 + (hash2(c, j, 4) * 5 | 0), hash2(j, c, 5) * T | 0, 1, 5, 170); } break;
      case V.CONC: r(0, 0, T, T, 236); noise(70, 205, 250); break;
      case V.BAG: r(0, 0, T, T, 150); for (let row = 0; row < 4; row++) for (let c = 0; c < 3; c++) { const bx2 = c * 16 - (row % 2) * 8; r(bx2 + 1, row * 8 + 1, 14, 6, 228); r(bx2 + 7, row * 8 + 3, 1, 2, 175); } break;
      case V.RUST: case V.JUNK: r(0, 0, T, T, 220); noise(140, 150, 255); break;
      case V.RAID: r(0, 0, T, T, 230); noise(60, 170, 255); r(0, 13, T, 6, 120); break;
      default: noise(40, 232, 255);
    }
  }
  const tex = new THREE.CanvasTexture(cv);
  tex.magFilter = THREE.LinearFilter; tex.minFilter = THREE.LinearMipmapLinearFilter; tex.colorSpace = THREE.SRGBColorSpace; tex.anisotropy = 4;
  return { tex, C, Rw };
}
/** Atlas UV of a corner (u along the face, v up it, both 0..1) of a face of kind t. */
function atlasUV(t, u, v) { const A = R3.atlas, e = 0.05; return [((t % A.C) + e + u * (1 - 2 * e)) / A.C, 1 - (Math.floor(t / A.C) + e + (1 - v) * (1 - 2 * e)) / A.Rw]; }

/** A painted board texture: garage, exit, raiders, the Horde, petrol, bar. */
function signTex(kind) {
  R3.signTex = R3.signTex || {};
  if (R3.signTex[kind]) return R3.signTex[kind];
  const sq = kind === 'raid' || kind === 'horde' || kind === 'cult';
  const cv = document.createElement('canvas'); cv.width = 256; cv.height = sq ? 256 : 96;
  const x = cv.getContext('2d'), Wd = cv.width, Hd = cv.height;
  const S = {
    garage: ['#26211c', '#ffc93c', 'OFFICINA'], exit: ['#1c3a24', '#c8ffb0', 'USCITA'], fuel: ['#e8e0cc', '#a62f28', 'BENZINA'], bar: ['#3a2418', '#ffd36a', 'BAR'],
    raid: ['#2a1210', '#e8dcc8', 'PREDONI'], horde: ['#1a0a08', '#ff5a40', "L'ORDA"], cult: ['#2a1408', '#e8905a', 'RUGGINE'],
    market: ['#2a1e10', '#ffd36a', 'MERCATO'], toll: ['#e8e0cc', '#a62f28', 'ALT · 4ª'], ratti: ['#1e1e1e', '#d0c0b0', 'RATTI'], village: ['#e8e0cc', '#3a5a2a', 'I POZZI'],
    // B2 (iteration 138): the city's shops
    farmacia: ['#e8e0cc', '#2f7a3a', 'FARMACIA'], alimentari: ['#2a3a5a', '#e8e0cc', 'ALIMENTARI'], tabacchi: ['#1e2a3a', '#e8e0cc', 'TABACCHI'],
    ferramenta: ['#5a2a18', '#ffd36a', 'FERRAMENTA'], hotel: ['#3a1e2a', '#ffd8a0', 'HOTEL'],
  }[kind];
  x.fillStyle = S[0]; x.fillRect(0, 0, Wd, Hd);
  x.strokeStyle = S[1]; x.lineWidth = 8; x.strokeRect(6, 6, Wd - 12, Hd - 12);
  x.fillStyle = S[1]; x.textAlign = 'center'; x.textBaseline = 'middle';
  if (sq) { // a skull and the name
    x.beginPath(); x.arc(128, 100, 58, 0, 6.3); x.fill(); x.fillRect(92, 134, 72, 44);
    x.fillStyle = S[0]; x.beginPath(); x.arc(104, 100, 17, 0, 6.3); x.arc(152, 100, 17, 0, 6.3); x.fill();
    x.beginPath(); x.moveTo(128, 116); x.lineTo(118, 136); x.lineTo(138, 136); x.fill();
    for (let i = 0; i < 4; i++) x.fillRect(99 + i * 18, 152, 6, 26);
    x.fillStyle = S[1]; x.font = 'bold 34px sans-serif'; x.fillText(S[2], 128, 220);
  } else if (kind === 'garage') { // a spanner before the word
    x.save(); x.translate(40, 48); x.rotate(-0.7); x.fillRect(-6, -22, 12, 48); x.beginPath(); x.arc(0, -24, 14, 0, 6.3); x.fill(); x.fillStyle = S[0]; x.fillRect(-5, -40, 10, 16); x.restore();
    x.fillStyle = S[1]; x.font = 'bold 44px sans-serif'; x.fillText(S[2], 150, 50);
  } else { let fs = kind === 'bar' ? 56 : 46; x.font = 'bold ' + fs + 'px sans-serif'; const tw = x.measureText(S[2]).width; if (tw > 224) { fs = Math.floor(fs * 224 / tw); x.font = 'bold ' + fs + 'px sans-serif'; } x.fillText(S[2], 128, 50); } // (a long word smaller, to fit)
  const t = new THREE.CanvasTexture(cv); t.colorSpace = THREE.SRGBColorSpace; t.anisotropy = 4;
  return (R3.signTex[kind] = t);
}
/** A geometry made of boxes, cylinders, cones and rings [kind, sx, sy, sz, x, y, z, hex], with vertex colours. */
function partsGeo(parts) {
  const pos = [], nor = [], col = [], c = new THREE.Color();
  for (const [k, sx, sy, sz, px, py, pz, hex] of parts) {
    let g = k === 'cyl' ? new THREE.CylinderGeometry(sx / 2, sx / 2, sy, 10) : k === 'cone' ? new THREE.ConeGeometry(sx / 2, sy, 8) : k === 'torus' ? new THREE.TorusGeometry(sx / 2, sz, 6, 12) : new THREE.BoxGeometry(sx, sy, sz);
    if (k === 'torus' && sy !== 'up') g.rotateX(Math.PI / 2); // flat rings, or upright wheels
    g.translate(px, py + (k === 'torus' ? 0 : sy / 2), pz); g = g.toNonIndexed(); // (a torus's sy is only its orientation)
    c.setHex(hex);
    const P = g.attributes.position, Nn = g.attributes.normal;
    for (let i = 0; i < P.count; i++) { pos.push(P.getX(i), P.getY(i), P.getZ(i)); nor.push(Nn.getX(i), Nn.getY(i), Nn.getZ(i)); col.push(c.r, c.g, c.b); }
    g.dispose();
  }
  const G = new THREE.BufferGeometry();
  G.setAttribute('position', new THREE.Float32BufferAttribute(pos, 3));
  G.setAttribute('normal', new THREE.Float32BufferAttribute(nor, 3));
  G.setAttribute('color', new THREE.Float32BufferAttribute(col, 3));
  return G;
}
/** The prop models (one instanced mesh each). */
function propModels() {
  return {
    barrel: partsGeo([['cyl', 0.62, 0.86, 0, 0, 0, 0, 0xffffff], ['cyl', 0.66, 0.06, 0, 0, 0.2, 0, 0xcccccc], ['cyl', 0.66, 0.06, 0, 0, 0.62, 0, 0xcccccc]]),
    crate: partsGeo([['box', 0.8, 0.7, 0.8, 0, 0, 0, 0x8a6a3c], ['box', 0.84, 0.08, 0.84, 0, 0.32, 0, 0x6a4e2a], ['box', 0.1, 0.72, 0.84, 0, 0, 0, 0x6a4e2a]]),
    tyres: partsGeo([['torus', 0.8, 0, 0.16, 0, 0.16, 0, 0x2a2828], ['torus', 0.8, 0, 0.16, 0, 0.46, 0, 0x2e2c2c], ['torus', 0.8, 0, 0.16, 0, 0.76, 0, 0x2a2828]]),
    pump: partsGeo([['box', 0.6, 0.15, 0.5, 0, 0, 0, 0x8a8a84], ['box', 0.46, 1.3, 0.36, 0, 0.15, 0, 0x8e3a2c], ['box', 0.36, 0.3, 0.38, 0, 1.0, 0, 0xe8e0cc], ['box', 0.08, 0.5, 0.08, 0.28, 0.55, 0, 0x222222]]),
    lamp: partsGeo([['cyl', 0.14, 4.2, 0, 0, 0, 0, 0x4a4e52], ['box', 1.1, 0.1, 0.12, 0.5, 4.1, 0, 0x4a4e52], ['box', 0.36, 0.14, 0.24, 1.0, 3.98, 0, 0xe8e4c0]]),
    antenna: partsGeo([['cyl', 0.08, 3.6, 0, 0, 0, 0, 0x9aa0a4], ['box', 0.7, 0.05, 0.05, 0, 2.6, 0, 0x9aa0a4], ['box', 0.5, 0.05, 0.05, 0, 3.1, 0, 0x9aa0a4], ['cone', 0.2, 0.3, 0, 0, 3.6, 0, 0xd03a2a]]),
    tank: partsGeo([['cyl', 1.6, 1.2, 0, 0, 0.3, 0, 0x7a6450], ['cone', 1.7, 0.5, 0, 0, 1.5, 0, 0x5a4a3c], ['box', 0.1, 0.3, 0.1, -0.6, 0, -0.6, 0x3a3a3a], ['box', 0.1, 0.3, 0.1, 0.6, 0, 0.6, 0x3a3a3a]]),
    well: partsGeo([['box', 0.1, 1.6, 0.1, -1, 0, 0, 0x5e4a38], ['box', 0.1, 1.6, 0.1, 1, 0, 0, 0x5e4a38], ['box', 2.4, 0.5, 0.9, 0, 1.6, 0, 0x8f3b26], ['cyl', 0.12, 1.9, 0, 0, 1.2, 0, 0x3a3a3a]]),
    beacon: partsGeo([['cyl', 0.5, 0.4, 0, 0, 0, 0, 0x8cff6a]]),
    fire: partsGeo([['cyl', 0.62, 0.86, 0, 0, 0, 0, 0x5a3a2a], ['cone', 0.5, 0.7, 0, 0, 0.86, 0, 0xff8a2a], ['cone', 0.3, 0.5, 0, 0.1, 0.9, 0.05, 0xffd34a]]),
    barrier: partsGeo([['box', 0.3, 1.1, 0.3, 0, 0, 0, 0x5a5a5a], ...Array.from({ length: 12 }, (_, i) => ['box', 1, 0.18, 0.18, i - 5.5, 0.9, 0, i % 2 ? 0xe8e0cc : 0xc8302a])]),
    bike: partsGeo([['torus', 0.6, 'up', 0.08, -0.55, 0.3, 0, 0x1a1a1a], ['torus', 0.6, 'up', 0.08, 0.55, 0.3, 0, 0x1a1a1a], ['box', 1.1, 0.3, 0.22, 0, 0.45, 0, 0xffffff], ['box', 0.06, 0.4, 0.5, 0.5, 0.7, 0, 0x777777]]),
    hook: partsGeo([['box', 0.06, 1.6, 0.06, 0, -1.6, 0, 0x333333], ['torus', 0.4, 0, 0.06, 0, -1.7, 0, 0xd8b030], ['box', 6.5, 0.25, 0.3, 0, -0.25, 0, 0xd8b030]]),
  };
}
/**
 * Architecture rules A4/A7 for the props (iteration 86): barrels, pumps, lamps, tanks, barriers are old too. The
 * colours faded toward grey (struct_dull), rust in patches over the paint (struct_rust, less on dark rubber and wood),
 * dirt at the foot (struct_grime), each prop a little different from the next.
 */
function propWeatherShader(sh) {
  sh.uniforms.uRust = { value: tune.struct_rust }; sh.uniforms.uGrime = { value: tune.struct_grime }; sh.uniforms.uDull = { value: tune.struct_dull };
  sh.vertexShader = sh.vertexShader.replace('#include <common>', '#include <common>\nvarying vec3 vPW; varying float vPY;')
    .replace('#include <begin_vertex>', `#include <begin_vertex>
    { vec4 wq = vec4(transformed, 1.0);
      #ifdef USE_INSTANCING
      wq = instanceMatrix * wq;
      #endif
      vPW = (modelMatrix * wq).xyz; vPY = transformed.y; }`);
  sh.fragmentShader = sh.fragmentShader.replace('#include <common>', `#include <common>
    uniform float uRust; uniform float uGrime; uniform float uDull; varying vec3 vPW; varying float vPY;
    float ph(vec3 p) { return fract(sin(dot(p, vec3(12.9898, 78.233, 37.719))) * 43758.5453); }
    float pn(vec3 p) { vec3 i = floor(p), f = fract(p); f = f * f * (3.0 - 2.0 * f);
      return mix(mix(mix(ph(i), ph(i + vec3(1, 0, 0)), f.x), mix(ph(i + vec3(0, 1, 0)), ph(i + vec3(1, 1, 0)), f.x), f.y),
                 mix(mix(ph(i + vec3(0, 0, 1)), ph(i + vec3(1, 0, 1)), f.x), mix(ph(i + vec3(0, 1, 1)), ph(i + vec3(1, 1, 1)), f.x), f.y), f.z); }`)
    .replace('#include <color_fragment>', `#include <color_fragment>
    {
      vec3 col = diffuseColor.rgb; float L = dot(col, vec3(0.299, 0.587, 0.114)), mx = max(col.r, max(col.g, col.b));
      col = mix(col, vec3(L) * vec3(1.03, 0.98, 0.9), min(1.0, uDull * 1.8));
      float n = pn(vPW * 3.0) * 0.6 + pn(vPW * 7.0) * 0.4, r = smoothstep(0.42, 0.7, n) * uRust * smoothstep(0.12, 0.3, mx);
      col = mix(col, mix(vec3(0.22, 0.08, 0.03), vec3(0.42, 0.17, 0.06), pn(vPW * 11.0)), r);
      col *= 1.0 - uGrime * 1.2 * (1.0 - smoothstep(0.0, 0.6, vPY)) * (0.5 + 0.5 * n);
      col *= 0.85 + 0.25 * pn(floor(vPW * 0.7) + 3.0);
      diffuseColor.rgb = col;
    }`);
}
/** Builds the prop meshes for the new world: instanced models, signboards, the site markers. */
function buildPropsView() {
  if (R3.propG) { R3.scene.remove(R3.propG); R3.propG.traverse(o => { if (o.userData.own) { o.geometry && o.geometry.dispose(); if (o.material && o.material.map && o.isSprite) o.material.map.dispose(); } }); }
  const G = new THREE.Group(); R3.propG = G; R3.scene.add(G);
  if (!R3.propModels) { R3.propModels = propModels(); R3.propMat = new THREE.MeshLambertMaterial({ vertexColors: true }); R3.propMat.onBeforeCompile = propWeatherShader; R3.propGlow = new THREE.MeshBasicMaterial({ vertexColors: true }); }
  R3.propInst = {};
  const props = world.props || [];
  for (const k of Object.keys(R3.propModels)) {
    const n = props.filter(p => p.k === k).length; if (!n) continue;
    const m = new THREE.InstancedMesh(R3.propModels[k], k === 'beacon' || k === 'fire' ? R3.propGlow : R3.propMat, n);
    m.castShadow = !CHEAP; m.receiveShadow = !CHEAP; m.frustumCulled = false; m.count = 0; m.setColorAt(0, new THREE.Color(1, 1, 1));
    G.add(m); R3.propInst[k] = m;
  }
  for (const p of props) if (p.k === 'sign') {
    const b = new THREE.Mesh(new THREE.PlaneGeometry(p.w, p.h), new THREE.MeshLambertMaterial({ map: signTex(p.tex) })); b.userData.own = true; b.position.z = 0.05;
    const b2 = new THREE.Mesh(new THREE.PlaneGeometry(p.w, p.h), new THREE.MeshLambertMaterial({ map: signTex(p.tex) })); b2.userData.own = true; b2.rotation.y = Math.PI; b2.position.z = -0.05;
    const back = new THREE.Mesh(new THREE.BoxGeometry(p.w + 0.14, p.h + 0.14, 0.08), mat(0x3a2c22)); back.userData.own = true; back.castShadow = !CHEAP;
    const s = new THREE.Group(); s.add(back, b, b2); s.position.set(p.x, p.y, p.z); s.rotation.y = p.yaw;
    p.mesh = s; G.add(s);
  }
  // site markers: what each place is, floating over it once explored
  R3.markers = [];
  const S = world.sites; if (!S) return;
  const mk = (site, x, z, txt, col, icon) => { const sp = markerSprite(txt, col, icon); sp.position.set(x, 0, z); G.add(sp); R3.markers.push({ sp, site, x, z }); };
  for (const c of S.camps) mk(c, c.x + 0.5, c.z + 0.5, 'CAMPO PREDONI', '#ff6a50', 'skull');
  if (S.settle) mk(S.settle, S.settle.x, S.settle.z, FACTIONS[S.settle.fac].short.toUpperCase(), FACTIONS[S.settle.fac].col, 'flag');
  if (S.fortress) mk(S.fortress, S.fortress.x + 0.5, S.fortress.z + 0.5, S.fortress.kind === 'exit' ? 'USCITA' : S.fortress.name.toUpperCase(), S.fortress.kind === 'exit' ? '#8cff6a' : '#ff5a40', S.fortress.kind === 'exit' ? 'arrow' : 'skull');
  R3.propT = -1;
  wiresView(); // B7: the wires between the poles and the pylons
}
/** A floating label: an icon in a disc and the place's name. */
function markerSprite(txt, col, icon) {
  const cv = document.createElement('canvas'); cv.width = 512; cv.height = 128;
  const x = cv.getContext('2d');
  x.font = 'bold 46px sans-serif'; const tw = x.measureText(txt).width;
  const w = Math.min(504, tw + 130), x0 = (512 - w) / 2;
  x.fillStyle = 'rgba(16,11,8,0.8)'; x.beginPath(); x.roundRect(x0, 20, w, 88, 44); x.fill();
  x.strokeStyle = col; x.lineWidth = 5; x.stroke();
  x.fillStyle = col; x.beginPath(); x.arc(x0 + 46, 64, 30, 0, 6.3); x.fill();
  x.fillStyle = '#1a120c'; x.save(); x.translate(x0 + 46, 64);
  if (icon === 'spanner') { x.rotate(-0.7); x.fillRect(-4, -12, 8, 30); x.beginPath(); x.arc(0, -14, 10, 0, 6.3); x.fill(); x.fillStyle = col; x.fillRect(-3.5, -26, 7, 11); }
  else if (icon === 'skull') { x.beginPath(); x.arc(0, -3, 15, 0, 6.3); x.fill(); x.fillRect(-9, 6, 18, 11); x.fillStyle = col; x.beginPath(); x.arc(-6, -3, 4.5, 0, 6.3); x.arc(6, -3, 4.5, 0, 6.3); x.fill(); }
  else if (icon === 'flag') { x.fillRect(-12, -16, 4, 32); x.beginPath(); x.moveTo(-8, -16); x.lineTo(16, -8); x.lineTo(-8, 0); x.fill(); }
  else { x.beginPath(); x.moveTo(-12, -14); x.lineTo(16, 0); x.lineTo(-12, 14); x.fill(); }
  x.restore();
  x.fillStyle = '#fff2d8'; x.textAlign = 'left'; x.textBaseline = 'middle'; x.fillText(txt, x0 + 90, 66);
  const t = new THREE.CanvasTexture(cv); t.colorSpace = THREE.SRGBColorSpace;
  const sp = new THREE.Sprite(new THREE.SpriteMaterial({ map: t, depthTest: false, transparent: true, fog: false }));
  sp.scale.set(12, 3, 1); sp.renderOrder = 40; sp.userData.own = true;
  return sp;
}
/** Each frame: props the tank drove over or whose voxel is gone disappear; unexplored ones are not drawn; markers float over their sites. */
function updatePropsView() {
  if (!R3.propG || !world.props) return;
  const now = performance.now(), tk = state.tank;
  if (tk && tk.alive) for (const p of world.props) if (!p.dead && p.crush && Math.abs(tk.x - p.x) < 2 && Math.abs(tk.z - p.z) < 2 && Math.hypot(tk.x - p.x, tk.z - p.z) < 1.8) { p.dead = true; R3.propT = -1; }
  const k = (cam.dist || 70) / 70;
  for (const m of R3.markers || []) {
    const on = !!tune.site_markers && scene === 'play' && explored(m.x, m.z) && !m.site.cleared; // not over the campaign map or the title
    m.sp.visible = on;
    if (on) { m.sp.position.y = hAt(m.x, m.z) + 8 + 4 * k; m.sp.scale.set(11 * k, 2.75 * k, 1); }
  }
  if (now - R3.propT < 400) return; R3.propT = now;
  let cut = false; for (const w of world.wires || []) if (!w.dead && !wireHeld(w)) { w.dead = true; cut = true; } // a support shot away: its wires go
  if (cut) wiresView();
  const T = R3.decT, counts = {};
  for (const p of world.props) {
    if (!p.dead && p.ay >= 1 && !getV(p.ax, p.ay, p.az)) p.dead = true; // its voxel was blown away
    const vis = !p.dead && explored(p.x, p.z);
    if (p.k === 'sign') { if (p.mesh) p.mesh.visible = vis; continue; }
    const m = R3.propInst[p.k]; if (!m || !vis) continue;
    const n = counts[p.k] || 0;
    const y = p.hang || p.ay >= p.y - 1.5 ? p.y : surfaceAt(p.x, p.z, p.y);
    T.e.set(0, p.yaw + (p.k === 'barrel' || p.k === 'crate' ? hash2(p.x * 9 | 0, p.z * 9 | 0, 3) * 6.28 : 0), 0, 'YXZ'); T.q.setFromEuler(T.e); T.s.set(1, 1, 1); T.p.set(p.x, y, p.z);
    T.m.compose(T.p, T.q, T.s); m.setMatrixAt(n, T.m); T.c.setHex(p.col || 0xffffff); m.setColorAt(n, T.c);
    counts[p.k] = n + 1;
  }
  for (const key in R3.propInst) { const m = R3.propInst[key]; m.count = counts[key] || 0; m.instanceMatrix.needsUpdate = true; if (m.instanceColor) m.instanceColor.needsUpdate = true; }
}
/** Where a prop set on the ground stands: the drawn surface of natural ground, or the top of what it was put on. */
function surfaceAt(x, z, y) { const ix = Math.floor(x), iz = Math.floor(z), h = hAt(ix, iz); return smoothLook() && TER.ground && h === TER.ground[ix + world.N * iz] ? terrainY(x, z) : h; }
/** Sky, fog, lights, water and ground tints of the map's biome; the void past the map is black. */
function applyBiomeView() {
  const B = BIOME(), sc = R3.scene;
  sc.background = new THREE.Color(0x000000);
  sc.fog.color.setHex(B.sky);
  if (!R3.hemi) sc.traverse(o => { if (o.isHemisphereLight) R3.hemi = o; });
  if (R3.hemi) { R3.hemi.color.setHex(B.hemi[0]); R3.hemi.groundColor.setHex(B.hemi[1]); R3.hemi.intensity = B.hemi[2]; }
  R3.sun.color.setHex(B.sun[0]); R3.sun.intensity = B.sun[1];
  R3.water.material.color.setHex(B.water[0]); R3.water.material.opacity = B.water[1];
  const U = R3.terU; if (U) for (const [k, u] of [['g', 'uTG'], ['m', 'uTM'], ['r', 'uTR'], ['a', 'uTA'], ['d', 'uTD']]) { const c = new THREE.Color(B.tint[k][0]); U[u].value.set(c.r, c.g, c.b, B.tint[k][1]); }
  PAL.conifer = B.conifer; PAL.leaf = B.leaf; PAL.dead = B.dead; PAL.tuft = B.tuft;
}
