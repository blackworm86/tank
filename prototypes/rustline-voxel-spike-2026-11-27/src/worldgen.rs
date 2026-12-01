// PROTOTYPE - NOT FOR PRODUCTION
// The test map of the voxel spike (PLAN.md S2, DESIGN.md section 10, step S2.1): rolling ground, a ridge cut by a
// gorge, a mesa, an escarpment, a river with a ford, a road through gorge and ford, about twenty box buildings and
// the three test structures of S4. Not a port of the JS generator: it only has to load the renderer like the map.
// Every number comes from spike.toml [map]; the seed makes it repeatable.

use serde::Deserialize;

use crate::materials::{MaterialTable, id};
use crate::voxel::{B, VoxelWorld};

#[derive(Deserialize, Clone, Debug)]
pub struct MapCfg {
    pub seed: u64,
    // Ground and strata (metres).
    pub bed_m: f32,
    pub soil_m: f32,
    pub base_m: f32,
    pub relief_m: f32,
    pub relief_scale_m: f32,
    pub water_m: f32,
    pub shore_m: f32,
    pub sand_band_m: f32,
    pub rock_slope: f32,
    pub water_color: u32,
    // River and ford (positions as a share of the map).
    pub river_x: f32,
    pub river_meander_m: f32,
    pub river_wave_m: f32,
    pub river_width_m: f32,
    pub river_depth_m: f32,
    pub river_bank_m: f32,
    pub ford_z: f32,
    pub ford_width_m: f32,
    pub ford_depth_m: f32,
    pub road_width_m: f32,
    // Ridge and gorge.
    pub ridge_x: f32,
    pub ridge_height_m: f32,
    pub ridge_width_m: f32,
    pub gorge_z: f32,
    pub gorge_width_m: f32,
    pub gorge_wall_m: f32,
    // Mesa.
    pub mesa_x: f32,
    pub mesa_z: f32,
    pub mesa_radius_m: f32,
    pub mesa_height_m: f32,
    pub mesa_edge_m: f32,
    // Escarpment.
    pub scarp_z: f32,
    pub scarp_height_m: f32,
    pub scarp_edge_m: f32,
    // Box buildings.
    pub buildings: u32,
    pub building_min_m: f32,
    pub building_max_m: f32,
    pub floors_min: u32,
    pub floors_max: u32,
    pub storey_m: f32,
    pub wall_m: f32,
    pub slab_m: f32,
    pub window_w_m: f32,
    pub window_h_m: f32,
    pub window_sill_m: f32,
    pub window_step_m: f32,
    pub door_w_m: f32,
    pub door_h_m: f32,
    /// S4.2: least wall between the door and a ground-floor window.
    pub door_clear_m: f32,
    pub flat_tol_m: f32,
    pub building_gap_m: f32,
    pub edge_margin_m: f32,
    pub place_tries: u32,
    // The three test structures of S4, in a row at test_z.
    pub test_z: f32,
    pub tower_x: f32,
    pub tower_size_m: f32,
    pub tower_floors: u32,
    pub pillar_m: f32,
    pub pillar_step_m: f32,
    /// S4.2 (S4-SOLVER.md section 14, point 1): box buildings with a side over this get a row of inner pillars
    /// (inner_pillar_m square, every pillar_step_m) down the middle of the long side.
    pub inner_pillar_over_m: f32,
    pub inner_pillar_m: f32,
    pub infill_m: f32,
    pub house_x: f32,
    pub house_w_m: f32,
    pub house_d_m: f32,
    pub house_floors: u32,
    pub wt_x: f32,
    pub wt_leg_m: f32,
    pub wt_span_m: f32,
    pub wt_height_m: f32,
    pub wt_ring_m: f32,
    pub wt_deck_m: f32,
    pub wt_tank_r_m: f32,
    pub wt_tank_h_m: f32,
}

/// A structure's box, in voxels: the "zone" its statics will be worked out over in S4 (DESIGN.md section 6).
#[derive(Clone, Debug)]
pub struct Zone {
    pub name: String,
    pub lo: [i32; 3],
    pub hi: [i32; 3],
    /// Top of the foundation (the ground floor's level), in voxels; S4 scripts cut relative to it.
    pub base: i32,
}

pub struct GenOut {
    pub zones: Vec<Zone>,
    /// Water surface height in voxels.
    pub water_v: i32,
    pub buildings: u32,
}

// ---- Small deterministic helpers -------------------------------------------------------------------------------

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }
    fn f(&mut self) -> f32 {
        (self.next() >> 40) as f32 / (1u64 << 24) as f32
    }
    fn range(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.f()
    }
    fn pick(&mut self, n: u32) -> u32 {
        (self.next() % n as u64) as u32
    }
}

fn hash2(ix: i32, iz: i32, seed: u64) -> f32 {
    let mut r = Rng(seed ^ (ix as u32 as u64).wrapping_mul(0x8da6_b343) ^ ((iz as u32 as u64) << 32).wrapping_mul(0xd816_3841));
    r.f()
}

fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Value noise in [-1, 1].
fn noise(x: f32, z: f32, seed: u64) -> f32 {
    let (ix, iz) = (x.floor() as i32, z.floor() as i32);
    let (fx, fz) = (x - ix as f32, z - iz as f32);
    let (u, v) = (fx * fx * (3.0 - 2.0 * fx), fz * fz * (3.0 - 2.0 * fz));
    let a = hash2(ix, iz, seed);
    let b = hash2(ix + 1, iz, seed);
    let c = hash2(ix, iz + 1, seed);
    let d = hash2(ix + 1, iz + 1, seed);
    let top = a + (b - a) * u;
    let bot = c + (d - c) * u;
    (top + (bot - top) * v) * 2.0 - 1.0
}

/// Four octaves of value noise, in [-1, 1].
fn fbm(x: f32, z: f32, seed: u64) -> f32 {
    let (mut s, mut amp, mut freq, mut norm) = (0.0, 1.0, 1.0, 0.0);
    for o in 0..4 {
        s += amp * noise(x * freq, z * freq, seed.wrapping_add(o * 1013));
        norm += amp;
        amp *= 0.5;
        freq *= 2.0;
    }
    s / norm
}

// ---- The ground ------------------------------------------------------------------------------------------------

/// Ground height (voxels) and surface material per voxel column, index x + X * z.
pub struct Ground {
    pub h: Vec<i32>,
    pub surf: Vec<u8>,
}

pub fn ground(map: &MapCfg, dims: [usize; 3], vm: f32) -> Ground {
    let (nx, nz) = (dims[0], dims[2]);
    let (wm, dm) = (nx as f32 * vm, nz as f32 * vm);
    let mut hm = vec![0f32; nx * nz];
    let mut mesa_mask = vec![0f32; nx * nz];
    let mut road = vec![false; nx * nz];
    for z in 0..nz {
        for x in 0..nx {
            let (xm, zm) = ((x as f32 + 0.5) * vm, (z as f32 + 0.5) * vm);
            let mut h = map.base_m + map.relief_m * fbm(xm / map.relief_scale_m, zm / map.relief_scale_m, map.seed);
            // The ridge along z, cut across by the gorge.
            let t = ((xm - map.ridge_x * wm) / (map.ridge_width_m * 0.5)).abs();
            if t < 1.0 {
                let bump = (1.0 - t * t) * (1.0 - t * t);
                let rough = 0.85 + 0.15 * fbm(xm / 20.0, zm / 20.0, map.seed ^ 7);
                let gorge = smoothstep(map.gorge_width_m * 0.5, map.gorge_width_m * 0.5 + map.gorge_wall_m, (zm - map.gorge_z * dm).abs());
                h += map.ridge_height_m * bump * rough * gorge;
            }
            // The mesa: a flat top with steep sides.
            let dmesa = ((xm - map.mesa_x * wm).powi(2) + (zm - map.mesa_z * dm).powi(2)).sqrt();
            let mm = 1.0 - smoothstep(map.mesa_radius_m - map.mesa_edge_m, map.mesa_radius_m, dmesa);
            let top = map.base_m + map.mesa_height_m;
            h = h * (1.0 - mm) + h.max(top) * mm;
            // The escarpment: the far band of the map stands higher.
            h += map.scarp_height_m * smoothstep(map.scarp_z * dm - map.scarp_edge_m * 0.5, map.scarp_z * dm + map.scarp_edge_m * 0.5, zm);
            // Dry land stays over the water; the river and its ford cut into it.
            h = h.max(map.water_m + map.shore_m);
            let cx = map.river_x * wm + map.river_meander_m * (std::f32::consts::TAU * zm / map.river_wave_m).sin();
            let ford = (zm - map.ford_z * dm).abs() < map.ford_width_m * 0.5;
            let bed = map.water_m - if ford { map.ford_depth_m } else { map.river_depth_m };
            let tr = smoothstep(map.river_width_m * 0.5, map.river_width_m * 0.5 + map.river_bank_m, (xm - cx).abs());
            h = bed + (h - bed) * tr;
            let i = x + nx * z;
            hm[i] = h;
            mesa_mask[i] = mm;
            road[i] = (zm - map.ford_z * dm).abs() < map.road_width_m * 0.5;
        }
    }
    let mut g = Ground { h: vec![0; nx * nz], surf: vec![0; nx * nz] };
    for z in 0..nz {
        for x in 0..nx {
            let i = x + nx * z;
            let at = |xx: usize, zz: usize| hm[xx + nx * zz];
            let sx = (at((x + 1).min(nx - 1), z) - at(x.saturating_sub(1), z)) / (2.0 * vm);
            let sz = (at(x, (z + 1).min(nz - 1)) - at(x, z.saturating_sub(1))) / (2.0 * vm);
            let slope = (sx * sx + sz * sz).sqrt();
            let h = hm[i];
            g.surf[i] = if h < map.water_m + map.sand_band_m {
                id::SAND
            } else if road[i] {
                id::ROAD
            } else if mesa_mask[i] > 0.5 {
                id::RED
            } else if slope > map.rock_slope {
                id::ROCK
            } else {
                id::DIRT
            };
            g.h[i] = ((h / vm).round() as i32).clamp(1, dims[1] as i32 - 1);
        }
    }
    g
}

/// Writes the ground into the world, cell column by cell column. Strata follow the cell grid (DESIGN.md S2.1):
/// bedrock at the bottom, rock under it all, the surface material in the top soil_m of each column; a cell with
/// no voxel within soil_m of the surface is uniform rock (or bedrock), so the hidden layers cost no bricks.
pub fn write_ground(w: &mut VoxelWorld, g: &Ground, map: &MapCfg, vm: f32) {
    let nx = w.dims[0];
    let bed_v = (map.bed_m / vm).round() as i32;
    let soil_v = (map.soil_m / vm).round() as i32;
    let bi = B as i32;
    for cz in 0..w.cdims[2] {
        for cx in 0..w.cdims[0] {
            let (mut lo, mut hi) = (i32::MAX, 0);
            for lz in 0..B {
                for lx in 0..B {
                    let h = g.h[cx * B + lx + nx * (cz * B + lz)];
                    lo = lo.min(h);
                    hi = hi.max(h);
                }
            }
            for cy in 0..w.cdims[1] {
                let (y0, y1) = (cy as i32 * bi, cy as i32 * bi + bi);
                if y0 >= hi {
                    break;
                }
                if y1 <= lo - soil_v && (y1 <= bed_v || y0 >= bed_v) {
                    let c = w.cell_index(cx, cy, cz);
                    w.set_cell(c, if y1 <= bed_v { id::BED } else { id::ROCK });
                    continue;
                }
                w.write_cell(cx, cy, cz, |lx, ly, lz| {
                    let i = cx * B + lx + nx * (cz * B + lz);
                    let (h, y) = (g.h[i], y0 + ly as i32);
                    if y >= h {
                        id::AIR
                    } else if y < bed_v {
                        id::BED
                    } else if y >= h - soil_v {
                        g.surf[i]
                    } else {
                        id::ROCK
                    }
                });
            }
        }
    }
}

// ---- Structures ------------------------------------------------------------------------------------------------

/// Metres to voxels.
fn v(m: f32, vm: f32) -> i32 {
    (m / vm).round() as i32
}

/// Lowest and highest ground under the footprint [x0, x1) x [z0, z1).
fn footprint_range(g: &Ground, nx: usize, x0: i32, z0: i32, x1: i32, z1: i32) -> (i32, i32) {
    let (mut lo, mut hi) = (i32::MAX, i32::MIN);
    for z in z0..z1 {
        for x in x0..x1 {
            let h = g.h[x as usize + nx * z as usize];
            lo = lo.min(h);
            hi = hi.max(h);
        }
    }
    (lo, hi)
}

/// A box building: a concrete foundation up to the highest ground under it, then storeys of walls with windows,
/// a slab under each and one on top; a door on side `door` (0 -z, 1 +x, 2 +z, 3 -x). Returns its zone.
#[allow(clippy::too_many_arguments)]
fn box_building(
    w: &mut VoxelWorld, map: &MapCfg, vm: f32, name: String, (x0, z0, x1, z1): (i32, i32, i32, i32), (lo, g): (i32, i32),
    floors: u32, wall_mat: u8, slab_mat: u8, door: u32,
) -> Zone {
    let (st, wl, sl) = (v(map.storey_m, vm), v(map.wall_m, vm).max(1), v(map.slab_m, vm).max(1));
    let (ww, wh, sill, step) = (v(map.window_w_m, vm), v(map.window_h_m, vm), v(map.window_sill_m, vm), v(map.window_step_m, vm).max(1));
    w.fill_box([x0, lo, z0], [x1, g, z1], id::CONC);
    for f in 0..floors as i32 {
        let y = g + f * st;
        w.fill_box([x0, y, z0], [x1, y + sl, z1], slab_mat);
        let (ya, yb) = (y + sl, y + st);
        w.fill_box([x0, ya, z0], [x1, yb, z0 + wl], wall_mat);
        w.fill_box([x0, ya, z1 - wl], [x1, yb, z1], wall_mat);
        w.fill_box([x0, ya, z0], [x0 + wl, yb, z1], wall_mat);
        w.fill_box([x1 - wl, ya, z0], [x1, yb, z1], wall_mat);
        // S4.2: the row of inner concrete pillars, so no slab reaches past the concrete's overhang.
        let (lx, lz) = (x1 - x0, z1 - z0);
        if lx.max(lz) as f32 * vm > map.inner_pillar_over_m {
            let ip = v(map.inner_pillar_m, vm).max(1);
            let len = lx.max(lz);
            let n = (len as f32 * vm / map.pillar_step_m).round().max(2.0) as i32;
            for k in 1..n {
                let c = len * k / n - ip / 2;
                let (px, pz) = if lx >= lz { (x0 + c, (z0 + z1) / 2 - ip / 2) } else { ((x0 + x1) / 2 - ip / 2, z0 + c) };
                w.fill_box([px, ya, pz], [px + ip, yb, pz + ip], id::CONC);
            }
        }
        // Windows: holes through the walls every window_step, the corners kept. S4.2: on the ground floor a window
        // that would leave less than door_clear_m of wall beside the door is left out (a sliver of wall one voxel wide
        // there was crushed at rest by the door's lintel: S4-SOLVER.md section 14, point 1, decided 2026-12-01).
        let (wy0, wy1) = (ya + sill, (ya + sill + wh).min(yb - 1));
        let (dw, clear) = (v(map.door_w_m, vm), v(map.door_clear_m, vm));
        let (mx, mz) = ((x0 + x1) / 2, (z0 + z1) / 2);
        let by_door = |side: u32, a: i32| {
            let c = if side % 2 == 0 { mx } else { mz };
            f == 0 && door % 4 == side && a < c + dw / 2 + clear && a + ww > c - dw / 2 - clear
        };
        let mut x = x0 + wl + step / 2;
        while x + ww <= x1 - wl {
            if !by_door(0, x) {
                w.fill_box([x, wy0, z0], [x + ww, wy1, z0 + wl], id::AIR);
            }
            if !by_door(2, x) {
                w.fill_box([x, wy0, z1 - wl], [x + ww, wy1, z1], id::AIR);
            }
            x += step;
        }
        let mut z = z0 + wl + step / 2;
        while z + ww <= z1 - wl {
            if !by_door(3, z) {
                w.fill_box([x0, wy0, z], [x0 + wl, wy1, z + ww], id::AIR);
            }
            if !by_door(1, z) {
                w.fill_box([x1 - wl, wy0, z], [x1, wy1, z + ww], id::AIR);
            }
            z += step;
        }
        if f == 0 {
            let dh = v(map.door_h_m, vm);
            let (a, b) = match door % 4 {
                0 => ([mx - dw / 2, ya, z0], [mx + dw / 2, ya + dh, z0 + wl]),
                1 => ([x1 - wl, ya, mz - dw / 2], [x1, ya + dh, mz + dw / 2]),
                2 => ([mx - dw / 2, ya, z1 - wl], [mx + dw / 2, ya + dh, z1]),
                _ => ([x0, ya, mz - dw / 2], [x0 + wl, ya + dh, mz + dw / 2]),
            };
            w.fill_box(a, b, id::AIR);
        }
    }
    let top = g + floors as i32 * st;
    w.fill_box([x0, top, z0], [x1, top + sl, z1], slab_mat);
    Zone { name, lo: [x0, lo, z0], hi: [x1, top + sl, z1], base: g }
}

/// The 12-storey tower of S4: a concrete frame (pillars and slabs) with brick infill and ribbon windows.
fn tower(w: &mut VoxelWorld, g0: &Ground, map: &MapCfg, vm: f32, cxm: f32, czm: f32) -> Zone {
    let nx = w.dims[0];
    let s = v(map.tower_size_m, vm);
    let (x0, z0) = (v(cxm, vm) - s / 2, v(czm, vm) - s / 2);
    let (x1, z1) = (x0 + s, z0 + s);
    let (lo, g) = footprint_range(g0, nx, x0, z0, x1, z1);
    let (st, sl, p, inf) = (v(map.storey_m, vm), v(map.slab_m, vm).max(1), v(map.pillar_m, vm), v(map.infill_m, vm).max(1));
    let (sill, wh) = (v(map.window_sill_m, vm), v(map.window_h_m, vm));
    let n = ((map.tower_size_m - map.pillar_m) / map.pillar_step_m).round().max(1.0) as i32;
    let pos: Vec<i32> = (0..=n).map(|k| (s - p) * k / n).collect();
    w.fill_box([x0, lo, z0], [x1, g, z1], id::CONC);
    for f in 0..map.tower_floors as i32 {
        let y = g + f * st;
        w.fill_box([x0, y, z0], [x1, y + sl, z1], id::CONC);
        let (ya, yb) = (y + sl, y + st);
        for (lo_y, hi_y) in [(ya, ya + sill), (ya + sill + wh, yb)] {
            w.fill_box([x0, lo_y, z0], [x1, hi_y, z0 + inf], id::BRICK);
            w.fill_box([x0, lo_y, z1 - inf], [x1, hi_y, z1], id::BRICK);
            w.fill_box([x0, lo_y, z0], [x0 + inf, hi_y, z1], id::BRICK);
            w.fill_box([x1 - inf, lo_y, z0], [x1, hi_y, z1], id::BRICK);
        }
        for &px in &pos {
            for &pz in &pos {
                w.fill_box([x0 + px, ya, z0 + pz], [x0 + px + p, yb, z0 + pz + p], id::CONC);
            }
        }
    }
    let top = g + map.tower_floors as i32 * st;
    w.fill_box([x0, top, z0], [x1, top + sl, z1], id::CONC);
    Zone { name: "S4 torre 12 piani".into(), lo: [x0, lo, z0], hi: [x1, top + sl, z1], base: g }
}

/// The brick house of S4: two storeys, wooden floors, a stepped tiled gable roof on brick gable ends.
fn house(w: &mut VoxelWorld, g0: &Ground, map: &MapCfg, vm: f32, cxm: f32, czm: f32) -> Zone {
    let nx = w.dims[0];
    let (hw, hd) = (v(map.house_w_m, vm), v(map.house_d_m, vm));
    let (x0, z0) = (v(cxm, vm) - hw / 2, v(czm, vm) - hd / 2);
    let (x1, z1) = (x0 + hw, z0 + hd);
    let (lo, g) = footprint_range(g0, nx, x0, z0, x1, z1);
    let mut zone = box_building(w, map, vm, "S4 casa di mattoni".into(), (x0, z0, x1, z1), (lo, g), map.house_floors, id::BRICK, id::BEAM, 0);
    // Roof: layer k is a voxel higher and a voxel in from each eave, two voxels deep, so it rests on the one below.
    let wl = v(map.wall_m, vm).max(1);
    let mut y = zone.hi[1];
    let mut k = 0;
    while z0 + k + 2 <= z1 - k - 2 {
        let (a, b) = (z0 + k, z1 - k);
        if b - a <= 4 {
            w.fill_box([x0, y, a], [x1, y + 1, b], id::TILE);
        } else {
            w.fill_box([x0, y, a], [x1, y + 1, a + 2], id::TILE);
            w.fill_box([x0, y, b - 2], [x1, y + 1, b], id::TILE);
            w.fill_box([x0, y, a + 2], [x0 + wl, y + 1, b - 2], id::BRICK);
            w.fill_box([x1 - wl, y, a + 2], [x1, y + 1, b - 2], id::BRICK);
        }
        y += 1;
        k += 1;
    }
    zone.hi[1] = y;
    zone
}

/// The wooden water tower of S4: four legs with rings and one brace a face, a deck, a round tank with a lid.
fn water_tower(w: &mut VoxelWorld, g0: &Ground, map: &MapCfg, vm: f32, cxm: f32, czm: f32) -> Zone {
    let nx = w.dims[0];
    let (leg, span, hgt) = (v(map.wt_leg_m, vm).max(1), v(map.wt_span_m, vm), v(map.wt_height_m, vm));
    let (cx, cz) = (v(cxm, vm), v(czm, vm));
    let (x0, z0) = (cx - span / 2, cz - span / 2);
    let (x1, z1) = (x0 + span, z0 + span);
    let (lo, g) = footprint_range(g0, nx, x0, z0, x1, z1);
    let legs = [(x0, z0), (x1 - leg, z0), (x0, z1 - leg), (x1 - leg, z1 - leg)];
    for &(lx, lz) in &legs {
        w.fill_box([lx, lo, lz], [lx + leg, g, lz + leg], id::CONC);
        w.fill_box([lx, g, lz], [lx + leg, g + hgt, lz + leg], id::BEAM);
    }
    // Rings every wt_ring_m, and a diagonal brace on each face between them.
    let ring = v(map.wt_ring_m, vm).max(leg + 1);
    let mut y = g + ring;
    let mut prev = g;
    while y < g + hgt {
        w.fill_box([x0, y, z0], [x1, y + leg, z0 + 1], id::BEAM);
        w.fill_box([x0, y, z1 - 1], [x1, y + leg, z1], id::BEAM);
        w.fill_box([x0, y, z0], [x0 + 1, y + leg, z1], id::BEAM);
        w.fill_box([x1 - 1, y, z0], [x1, y + leg, z1], id::BEAM);
        let n = span - leg;
        // S4.2: each step starts at the height of the one before, so the steps share a face (a step that rose 2 voxels
        // touched the one before only at an edge, and the statics held it from nowhere: S4-SOLVER.md section 14,
        // point 1, the generator's geometry).
        let mut last = prev;
        for t in 0..=n {
            let yy = prev + (y - prev) * t / n.max(1);
            let y0 = last.min(yy);
            last = yy;
            w.fill_box([x0 + leg / 2 + t, y0, z0], [x0 + leg / 2 + t + 1, yy + leg, z0 + 1], id::BEAM);
            w.fill_box([x1 - leg / 2 - t - 1, y0, z1 - 1], [x1 - leg / 2 - t, yy + leg, z1], id::BEAM);
            w.fill_box([x0, y0, z1 - leg / 2 - t - 1], [x0 + 1, yy + leg, z1 - leg / 2 - t], id::BEAM);
            w.fill_box([x1 - 1, y0, z0 + leg / 2 + t], [x1, yy + leg, z0 + leg / 2 + t + 1], id::BEAM);
        }
        prev = y;
        y += ring;
    }
    let top = g + hgt;
    let dk = v(map.wt_deck_m, vm);
    w.fill_box([cx - dk / 2, top, cz - dk / 2], [cx + dk / 2, top + 1, cz + dk / 2], id::DECK);
    let (r, th) = (map.wt_tank_r_m / vm, v(map.wt_tank_h_m, vm));
    let ri = r.ceil() as i32;
    for dz in -ri..=ri {
        for dx in -ri..=ri {
            let d = ((dx as f32 + 0.5).powi(2) + (dz as f32 + 0.5).powi(2)).sqrt();
            if d <= r && d > r - 1.0 {
                w.fill_box([cx + dx, top + 1, cz + dz], [cx + dx + 1, top + 1 + th, cz + dz + 1], id::WOOD);
            } else if d <= r - 1.0 {
                w.set(cx + dx, top + th, cz + dz, id::WOOD, 0);
            }
        }
    }
    Zone { name: "S4 torre dell'acqua".into(), lo: [cx - ri.max(dk / 2), lo, cz - ri.max(dk / 2)], hi: [cx + ri.max(dk / 2) + 1, top + 1 + th, cz + ri.max(dk / 2) + 1], base: g }
}

/// Generates the whole map into an empty world. Call `w.rebuild()` after it.
pub fn generate(w: &mut VoxelWorld, map: &MapCfg, vm: f32, _mats: &MaterialTable) -> GenOut {
    let g = ground(map, w.dims, vm);
    write_ground(w, &g, map, vm);
    let (nx, nz) = (w.dims[0], w.dims[2]);
    let (wm, dm) = (nx as f32 * vm, nz as f32 * vm);
    let water_v = v(map.water_m, vm);
    let mut zones = vec![
        tower(w, &g, map, vm, map.tower_x * wm, map.test_z * dm),
        house(w, &g, map, vm, map.house_x * wm, map.test_z * dm),
        water_tower(w, &g, map, vm, map.wt_x * wm, map.test_z * dm),
    ];
    // Box buildings: random footprints on flat dry ground off the road, apart from each other and the test row.
    let mut rng = Rng(map.seed ^ 0xb01d);
    let (gap, margin, tol) = (v(map.building_gap_m, vm), v(map.edge_margin_m, vm), v(map.flat_tol_m, vm));
    let mut placed = 0;
    for _ in 0..map.place_tries {
        if placed >= map.buildings {
            break;
        }
        let bw = v(rng.range(map.building_min_m, map.building_max_m).round(), vm);
        let bd = v(rng.range(map.building_min_m, map.building_max_m).round(), vm);
        let x0 = margin + rng.pick((nx as i32 - 2 * margin - bw).max(1) as u32) as i32;
        let z0 = margin + rng.pick((nz as i32 - 2 * margin - bd).max(1) as u32) as i32;
        let (x1, z1) = (x0 + bw, z0 + bd);
        if zones.iter().any(|q| x0 - gap < q.hi[0] && q.lo[0] < x1 + gap && z0 - gap < q.hi[2] && q.lo[2] < z1 + gap) {
            continue;
        }
        let (lo, hi) = footprint_range(&g, nx, x0, z0, x1, z1);
        if hi - lo > tol || lo <= water_v + v(map.shore_m, vm) {
            continue;
        }
        let on_road = (z0..z1).any(|z| (x0..x1).any(|x| g.surf[x as usize + nx * z as usize] == id::ROAD));
        if on_road {
            continue;
        }
        let floors = map.floors_min + rng.pick(map.floors_max - map.floors_min + 1);
        let wall = [id::BRICK, id::PLAST, id::CONC][rng.pick(3) as usize];
        let top = hi + floors as i32 * v(map.storey_m, vm) + v(map.slab_m, vm);
        if top >= w.dims[1] as i32 {
            continue;
        }
        let door = rng.pick(4);
        zones.push(box_building(w, map, vm, format!("edificio {}", placed + 1), (x0, z0, x1, z1), (lo, hi), floors, wall, id::CONC, door));
        placed += 1;
    }
    GenOut { zones, water_v, buildings: placed }
}

/// The map seen from above, one pixel a voxel column: the top voxel's colour, shaded by the slope, water tinted.
/// RGBA8, rows along z.
pub fn top_view(w: &VoxelWorld, mats: &MaterialTable, water_v: i32, water_color: u32) -> Vec<u8> {
    let (nx, nz) = (w.dims[0], w.dims[2]);
    let hh = |x: i64, z: i64| w.heights[x.clamp(0, nx as i64 - 1) as usize + nx * z.clamp(0, nz as i64 - 1) as usize] as f32;
    let light = {
        let l = [-0.45f32, 0.8, -0.4];
        let n = (l[0] * l[0] + l[1] * l[1] + l[2] * l[2]).sqrt();
        [l[0] / n, l[1] / n, l[2] / n]
    };
    let wc = [(water_color >> 16) as u8 as f32, (water_color >> 8) as u8 as f32, water_color as u8 as f32];
    let mut px = vec![0u8; nx * nz * 4];
    for z in 0..nz {
        for x in 0..nx {
            let h = w.heights[x + nx * z] as i32;
            let m = if h > 0 { w.get(x as i32, h - 1, z as i32).0 } else { 0 };
            let c = mats.rgb(m);
            let (xi, zi) = (x as i64, z as i64);
            let dx = hh(xi + 1, zi) - hh(xi - 1, zi);
            let dz = hh(xi, zi + 1) - hh(xi, zi - 1);
            let n = [-dx, 2.0, -dz];
            let nl = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
            let lam = ((n[0] * light[0] + n[1] * light[1] + n[2] * light[2]) / nl).max(0.0);
            let k = 0.45 + 0.65 * lam;
            let mut rgb = [c[0] as f32 * k, c[1] as f32 * k, c[2] as f32 * k];
            if h <= water_v {
                let depth = ((water_v - h) as f32 / 8.0).clamp(0.0, 1.0);
                let a = 0.55 + 0.35 * depth;
                for i in 0..3 {
                    rgb[i] = rgb[i] * (1.0 - a) + wc[i] * a;
                }
            }
            let o = 4 * (x + nx * z);
            px[o] = rgb[0].clamp(0.0, 255.0) as u8;
            px[o + 1] = rgb[1].clamp(0.0, 255.0) as u8;
            px[o + 2] = rgb[2].clamp(0.0, 255.0) as u8;
            px[o + 3] = 255;
        }
    }
    px
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_seed_same_world() {
        let cfg = crate::load_config_from(&std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/spike.toml")));
        let mats = MaterialTable::from_list(&cfg.material).unwrap();
        let make = || {
            let mut w = VoxelWorld::from_cfg(&cfg.world);
            let out = generate(&mut w, &cfg.map, cfg.world.voxel_m, &mats);
            w.rebuild();
            (w.content_hash(), out.buildings, out.zones.len())
        };
        let a = make();
        let b = make();
        assert_eq!(a, b, "the same seed must build the same world");
        assert_eq!(a.1, cfg.map.buildings, "all box buildings placed");
        assert_eq!(a.2, cfg.map.buildings as usize + 3, "a zone for each building and test structure");
    }
}
