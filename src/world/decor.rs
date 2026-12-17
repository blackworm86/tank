//! The big maps' grass tufts and loose stones (porting phase 9e; js/terrain.js `terrainCells` and `rebuildDecor` at
//! commit 35266ce): looks only, never voxels. Each 1 m cell of open ground weighs how much of it is grass, mud, rock
//! and asphalt as the JS's ground drawing does (the rock from the slope and the stony ground, the mud by the water and
//! in hollow patches, the grass in its patches on sand, soil and rock, thinned by the rock, the mud and a road beside
//! it); then a grassy cell grows `grass_tufts` × the biome's tufts in it, and a cell has a stone (a boulder now and
//! then on rock) by `stone_density`, more on rock. Every place, size, bearing and colour comes from the same hashes of
//! the cell as the JS's.
//!
//! Read from the finished map: the top voxel of each cell's middle says sand, soil, grass, rock or road; the cells
//! with a tree, something built, or water on them grow nothing. As the JS, at most 30 000 tufts and 7 000 stones.

use std::collections::HashSet;

use super::{
    MapLand, VoxelMap,
    brickmap::VoxelKind,
    noise::{fbm, hash2, smooth},
    plot::BuildCfg,
};

/// The JS's tuft instances (js/terrain.js `initTerrain`: `instMesh(tuftGeo(), ..., 30000)`).
pub const MAX_TUFTS: usize = 30_000;
/// The JS's stone instances (`instMesh(stone, ..., 7000)`).
pub const MAX_STONES: usize = 7_000;
/// The standing wheat's clumps at most (one mesh: decor drawn in blocks with the pixel filter, light enough for an
/// integrated GPU).
pub const MAX_WHEAT: usize = 24_000;
/// Clumps of wheat a square metre of a wheat field.
pub const WHEAT_PER_M2: f64 = 1.6;
/// The tall grass: where the meadow's own patches (a noise of `TALL_SCALE_M` metres) pass `TALL_PATCH`, its tufts are
/// `TALL_MORE` times as many and `TALL_H` times as tall.
const TALL_SCALE_M: f64 = 9.0;
/// See [`TALL_SCALE_M`].
const TALL_PATCH: f64 = 0.56;
/// See [`TALL_SCALE_M`].
const TALL_MORE: f64 = 1.5;
/// See [`TALL_SCALE_M`]: the least and the most.
const TALL_H: (f64, f64) = (1.9, 2.8);
/// The stones' colours (js/terrain.js `PAL.stone`).
pub const STONE: [u32; 5] = [0x8d877c, 0x77726a, 0x9a9284, 0x6a655e, 0x857d70];
/// The tufts' colours when the map has no biome (`PAL.tuft`).
pub const TUFT: [u32; 6] = [0xb7a467, 0xa39457, 0x8e8a50, 0xc2ad72, 0x7f7a46, 0x9c9a5a];

/// One grass tuft: its foot, bearing, size along x, y, z, and colour.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tuft {
    /// Its foot, metres.
    pub at: [f32; 3],
    /// Bearing, radians.
    pub yaw: f32,
    /// Its size along x, y and z (the model is about half a metre tall).
    pub s: [f32; 3],
    /// 0xRRGGBB.
    pub col: u32,
    /// Tall grass, drawn with long thin blades (a patch of a meadow left to grow), not a low tuft.
    pub tall: bool,
}

/// One stone or boulder: its middle, its turn about x then y, its size along x, y, z, and colour.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stone {
    /// Its middle, metres.
    pub at: [f32; 3],
    /// Turn about x, radians.
    pub tilt: f32,
    /// Bearing, radians.
    pub yaw: f32,
    /// Its size along x, y and z (a rough ball of radius 1 at size 1).
    pub s: [f32; 3],
    /// 0xRRGGBB.
    pub col: u32,
}

/// What a cell's ground is to the weights (js `terrainCells`' `t`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Top {
    /// A road, a street, a square.
    Road,
    /// Rock or its red strata.
    Stony,
    /// Sand, soil or dry grass.
    Soft,
    /// Anything else (mud, bedrock).
    Other,
}

/// The grass, mud, rock and asphalt of every 1 m cell of the map, each 0-1 and together at most 1 (js `TER.cellW`).
pub fn weights(map: &VoxelMap, land: &MapLand, cfg: &BuildCfg) -> Vec<[f32; 4]> {
    let n = land.land.n as i32;
    let ground = |x: i32, z: i32| {
        let (x, z) = (x.clamp(0, n - 1), z.clamp(0, n - 1));
        map.ground_at(x as f32 + 0.5, z as f32 + 0.5).map_or((0.0, 0.0), |g| (g.ground_m, g.water_m))
    };
    let road = |x: i32, z: i32| x >= 0 && z >= 0 && x < n && z < n && land.roads.mask.get((x + n * z) as usize).is_some_and(|&r| r != 0);
    let f = (1.0 / map.voxel_m).round() as i32;
    let ids = map.ids;
    // T4 (road revision): every class's surface and the markings read as road
    let road_ids: Vec<u8> = ["ROAD", "ASPHALT", "ASPHALT_WORN", "LINE_Y", "LINE_W"].iter().filter_map(|m| map.materials.id_of(m)).collect();
    let soft: Vec<u8> = ["GRASS", "GRASS_THIN"].iter().filter_map(|m| map.materials.id_of(m)).chain([ids.sand, ids.dirt]).collect();
    let mud_k = land.land.spec.biome.as_ref().map_or(1.0, |b| b.mud_k);
    let mut out = vec![[0.0f32; 4]; (n * n) as usize];
    // km-2: the rows on every core, each cell from its own neighbourhood alone
    super::par_rows(&mut out, n as usize, |z, row| {
        let z = z as i32;
        for (x, cell) in row.iter_mut().enumerate() {
            let x = x as i32;
            let (g, water) = ground(x, z);
            let (vx, vz) = (x * f + f / 2, z * f + f / 2);
            let gy = (g / map.voxel_m).round() as i32 - 1;
            let m = map.world.get(vx, gy.max(0), vz).0;
            let t = if road_ids.contains(&m) {
                Top::Road
            } else if m == ids.rock || m == ids.red {
                Top::Stony
            } else if soft.contains(&m) {
                Top::Soft
            } else {
                Top::Other
            };
            let slope = [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().map(|&(dx, dz)| (ground(x + dx, z + dz).0 - g).abs()).fold(0.0f32, f32::max);
            let slope = f64::from(slope);
            let (mut grass, mut mud, mut rock, mut asph) = (0.0, 0.0, 0.0, 0.0);
            if t == Top::Road {
                asph = 1.0;
            } else {
                let stony = t == Top::Stony;
                rock = if stony { smooth(0.5, 1.6, slope).max(0.3) } else { smooth(1.0, 2.6, slope) };
                if water > 0.05 {
                    mud = 1.0;
                } else {
                    let mut wd = 9;
                    for dz in -2i32..=2 {
                        for dx in -2i32..=2 {
                            if ground(x + dx, z + dz).1 > 0.05 {
                                wd = wd.min(dx.abs().max(dz.abs()));
                            }
                        }
                    }
                    mud = if wd <= 1 {
                        0.9
                    } else if wd <= 2 {
                        0.5
                    } else {
                        0.0
                    };
                }
                let patch = smooth(0.6, 0.7, fbm(f64::from(x) / 7.0, f64::from(z) / 7.0, 501, 2)) * cfg.mud_patches * 1.6 * mud_k;
                mud = f64::min(1.0, f64::max(mud, patch));
                let near_road = (-1..=1).any(|dz| (-1..=1).any(|dx| road(x + dx, z + dz)));
                grass = if t == Top::Soft || stony { 0.3 + 0.7 * smooth(0.3, 0.52, fbm(f64::from(x) / 11.0, f64::from(z) / 11.0, 502, 3)) } else { 0.0 };
                grass *= (1.0 - rock) * (1.0 - mud) * if near_road { 0.3 } else { 1.0 };
                mud *= 1.0 - rock * 0.7;
            }
            let d = f64::max(1.0, asph + rock + mud + grass);
            *cell = [(grass / d) as f32, (mud / d) as f32, (rock / d) as f32, (asph / d) as f32];
        }
    });
    out
}

/// The palette entry a hash picks (js `pick`).
fn pick(a: &[u32], h: f64) -> u32 {
    a[((h * a.len() as f64).floor() as usize) % a.len()]
}

/// The tufts and stones of a map (js `rebuildDecor`'s open ground): on dry open ground with nothing on it.
#[allow(clippy::approx_constant)] // the JS's own 6.28, not TAU: the same bearings as its drawing
pub fn scatter(map: &VoxelMap, land: &MapLand, cfg: &BuildCfg) -> (Vec<Tuft>, Vec<Stone>) {
    let n = land.land.n as i32;
    let w = weights(map, land, cfg);
    let trees: HashSet<[i32; 2]> = land.trees.iter().copied().collect();
    let b = land.land.spec.biome.as_ref();
    let tufts_k = b.map_or(1.0, |b| b.tufts);
    let tuft_pal: Vec<u32> = b.map_or(TUFT.to_vec(), |b| if b.tuft.is_empty() { TUFT.to_vec() } else { b.tuft.clone() });
    let f = (1.0 / map.voxel_m).round() as i32;
    let nx = map.world.dims()[0] as i32;
    let (mut tufts, mut stones) = (Vec::new(), Vec::new());
    for z in 0..n {
        for x in 0..n {
            if trees.contains(&[x, z]) {
                continue;
            }
            let Some(gs) = map.ground_at(x as f32 + 0.5, z as f32 + 0.5) else { continue };
            if gs.water_m > 0.0 {
                continue;
            }
            // something built or standing on the cell's middle: no tufts there (js `h !== g`)
            let (vx, vz) = (x * f + f / 2, z * f + f / 2);
            let top = i32::from(map.world.heights()[(vx + nx * vz) as usize]);
            if top > 0 && map.world.kind(map.world.get(vx, top - 1, vz).0) == VoxelKind::Built {
                continue;
            }
            let [gw, _, rw, aw] = w[(x + n * z) as usize].map(f64::from);
            if aw > 0.3 {
                continue;
            }
            // the tall grass: the meadow's own patches, deep in the grass, away from the roads
            let tall = gw > 0.55 && fbm(f64::from(x) / TALL_SCALE_M, f64::from(z) / TALL_SCALE_M, 509, 3) > TALL_PATCH;
            let want = gw * cfg.grass_tufts * tufts_k * if tall { TALL_MORE } else { 1.0 };
            let cnt = want.floor() as i32 + i32::from(hash2(x, z, 801) < want % 1.0);
            for j in 0..cnt {
                if tufts.len() >= MAX_TUFTS {
                    break;
                }
                let px = f64::from(x) + hash2(x * 3 + j, z, 802);
                let pz = f64::from(z) + hash2(x, z * 3 + j, 803);
                let s = 0.6 + hash2(x + j, z, 804) * 0.9;
                let up = if tall { TALL_H.0 + hash2(z + j, x, 809) * (TALL_H.1 - TALL_H.0) } else { 1.0 };
                // a cell dry in its middle may be wet at its edge: a tuft whose own point is under water grows nothing
                let at = map.ground_at(px as f32, pz as f32);
                if at.is_some_and(|g| g.water_m > 0.0) {
                    continue;
                }
                let y = at.map_or(gs.ground_m, |g| g.ground_m) - 0.04;
                tufts.push(Tuft {
                    at: [px as f32, y, pz as f32],
                    yaw: (hash2(x, z + j, 805) * 6.28) as f32,
                    s: [s as f32, (s * (0.8 + hash2(j, x, 806) * 0.5) * up) as f32, s as f32],
                    col: pick(&tuft_pal, hash2(x, z + j * 7, 807)),
                    tall,
                });
            }
            if stones.len() < MAX_STONES && hash2(x, z, 811) < cfg.stone_density * (0.5 + rw * 1.5) {
                let big = rw > 0.5 && hash2(x, z, 812) < 0.08;
                let s = if big { 0.5 + hash2(x, z, 813) * 0.5 } else { 0.1 + hash2(x, z, 813) * 0.22 };
                let px = f64::from(x) + 0.2 + hash2(x, z, 814) * 0.6;
                let pz = f64::from(z) + 0.2 + hash2(z, x, 814) * 0.6;
                let y = f64::from(map.ground_at(px as f32, pz as f32).map_or(gs.ground_m, |g| g.ground_m)) + s * 0.15;
                stones.push(Stone {
                    at: [px as f32, y as f32, pz as f32],
                    tilt: hash2(x, z, 815) as f32,
                    yaw: (hash2(x, z, 816) * 6.28) as f32,
                    s: [(s * (1.0 + hash2(x, z, 817) * 0.5)) as f32, (s * 0.65) as f32, s as f32],
                    col: pick(&STONE, hash2(x, z, 818)),
                });
            }
        }
    }
    (tufts, stones)
}

/// The standing wheat of the map's wheat fields ([`MapLand::wheat`]): [`WHEAT_PER_M2`] clumps a square metre where the
/// field is dry and nothing stands, each about a metre tall, of the field's own colour a little varied, at most
/// [`MAX_WHEAT`]. Looks only, never voxels (the director, 2026-12-17: «erba alta, grano»).
pub fn wheat(map: &VoxelMap, land: &MapLand) -> Vec<Tuft> {
    let n = land.land.n as i32;
    if land.wheat.len() != (n * n) as usize {
        return Vec::new();
    }
    let f = (1.0 / map.voxel_m).round() as i32;
    let nx = map.world.dims()[0] as i32;
    let trees: HashSet<[i32; 2]> = land.trees.iter().copied().collect();
    let mut out = Vec::new();
    for z in 0..n {
        for x in 0..n {
            if !land.wheat[(x + n * z) as usize] || trees.contains(&[x, z]) {
                continue;
            }
            let Some(gs) = map.ground_at(x as f32 + 0.5, z as f32 + 0.5) else { continue };
            if gs.water_m > 0.0 {
                continue;
            }
            let (vx, vz) = (x * f + f / 2, z * f + f / 2);
            let top = i32::from(map.world.heights()[(vx + nx * vz) as usize]);
            if top <= 0 {
                continue;
            }
            let m = map.world.get(vx, top - 1, vz).0;
            if map.world.kind(m) == VoxelKind::Built {
                continue;
            }
            let col = map.materials.get(m).map_or(0xc9a94a, |d| d.color);
            let cnt = WHEAT_PER_M2.floor() as i32 + i32::from(hash2(x, z, 821) < WHEAT_PER_M2 % 1.0);
            for j in 0..cnt {
                if out.len() >= MAX_WHEAT {
                    return out;
                }
                let px = f64::from(x) + hash2(x * 3 + j, z, 822);
                let pz = f64::from(z) + hash2(x, z * 3 + j, 823);
                let y = map.ground_at(px as f32, pz as f32).map_or(gs.ground_m, |g| g.ground_m) - 0.04;
                let s = 0.85 + hash2(x + j, z, 824) * 0.3;
                let k = 0.9 + hash2(z, x + j, 825) * 0.2;
                out.push(Tuft {
                    at: [px as f32, y, pz as f32],
                    yaw: (hash2(x, z + j, 826) * std::f64::consts::TAU) as f32,
                    s: [s as f32, (s * (0.9 + hash2(j, x, 827) * 0.25)) as f32, s as f32],
                    col: super::biome::shade(col, k as f32),
                    tall: true,
                });
            }
        }
    }
    out
}
