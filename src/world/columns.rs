//! The voxel columns of a map: bedrock, rock strata, soil and sand, and the water standing over its beds.
//!
//! The rules of the JS prototype's js/world.js `wgColumns` at commit 2d9cd4d, carried from its 1 m voxels to 25 cm
//! ones: every rule keeps its distances in metres (`[columns]` in config/game.toml), and the 1 m height grid of the
//! relief is sampled bilinearly, so slopes are smooth instead of metre-high steps. The JS's roads and bridges come
//! with the sites (P6+).

use serde::Deserialize;

use super::{
    brickmap::{B, BrickmapError, VoxelWorld},
    biome::BiomeGround,
    materials::GroundIds,
    noise::{fbm, smooth},
    relief::Relief,
};

/// The rules of the columns, in metres, from `[columns]` in config/game.toml.
#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct ColumnsCfg {
    /// The bottom of every column is bedrock this deep.
    pub bed_m: f32,
    /// The top layer, whose material depends on slope, height and water.
    pub top_m: f32,
    /// Soil under gentle, low ground reaches this deep.
    pub dirt_depth_m: f32,
    /// A slope of this many metres to a neighbour 1 m away shows rock.
    pub rock_slope_m: f32,
    /// Ground at least this high shows rock.
    pub rock_above_m: f32,
    /// The diorama's section (M2): a cliff low enough to be soil at its top keeps its grass and this much soil under
    /// its rim before the rock strata show, so a terrace reads as a cut bank of earth, not a wall of brick.
    pub face_soil_m: f32,
    /// Ground this close above the water is a beach.
    pub beach_m: f32,
    /// The strata repeat every band (metres) ...
    pub strata_band_m: i32,
    /// ... the first metres of each band red.
    pub strata_red_m: i32,
    /// Sandy patches: the noise's scale (metres) ...
    pub sandy_scale_m: f64,
    /// ... and the share under which ground is sandy.
    pub sandy_below: f64,
}

/// What one column holds: its ground height and its water's top, in voxels, and the facts its top layer depends on.
#[derive(Clone, Copy, Debug)]
struct Column {
    ground: usize,
    water: usize,
    slope_m: f32,
    sandy: bool,
    /// Under a patch of dry grass (a biome map only): 0 none, 1 its edge, 2 its heart.
    grass: u8,
    /// The water level here, metres (negative: none).
    wt: f32,
    /// No neighbour a metre away stands higher: a cliff's rim, not a step down its face.
    rim: bool,
    /// A dune's soft sand (design/deserto.md D1).
    soft: bool,
}

/// Ground height of the relief at (x, z) metres, bilinear between the 1 m cells' centres.
pub(crate) fn ground_at(r: &Relief, x: f32, z: f32) -> f32 {
    let n = r.n;
    let (fx, fz) = ((x - 0.5).clamp(0.0, (n - 1) as f32), (z - 0.5).clamp(0.0, (n - 1) as f32));
    let (ix, iz) = ((fx as usize).min(n - 2), (fz as usize).min(n - 2));
    let (tx, tz) = (fx - ix as f32, fz - iz as f32);
    let h = |x: usize, z: usize| r.hf[x + n * z];
    let a = h(ix, iz) + (h(ix + 1, iz) - h(ix, iz)) * tx;
    let b = h(ix, iz + 1) + (h(ix + 1, iz + 1) - h(ix, iz + 1)) * tx;
    a + (b - a) * tz
}

/// A neighbour higher than this (metres) makes a column a step down a cliff's face rather than its rim.
const RIM_UP_M: f32 = 0.5;

/// Writes the voxel world of a relief: `dims` voxels of `voxel_m` metres, at most `capacity` bricks.
///
/// `biome` (phase 9b, a biome map): the top voxel of open soil and sand under a patch of dry grass is GRASS where
/// js/ground.js `groundPaint` mixes most of its grass tint in (`smooth(0.42, 0.62, fbm(x / 9, z / 9, 502, 3))` over
/// 0.6) and GRASS_THIN on the patch's edge (over 0.2), and the soil under the water is MUD. `None` keeps the P1 test map's columns.
///
/// Cells are written whole: a cell under every one of its columns' soil holds only bedrock and strata, the same in
/// every column, so it is filled by rows; the others are filled voxel by voxel. The rows of cells are worked out on
/// every core and written in order. Leaves the heights set ([`VoxelWorld::rebuild_heights`]), not the skip
/// distances: the generator's last [`VoxelWorld::rebuild`] does those.
pub fn build(
    r: &Relief,
    cfg: &ColumnsCfg,
    ids: GroundIds,
    dims: [usize; 3],
    voxel_m: f32,
    capacity: u32,
    biome: Option<BiomeGround>,
) -> Result<VoxelWorld, BrickmapError> {
    let mut w = VoxelWorld::new(dims, capacity)?;
    let cd = w.cdims();
    let top = dims[1];
    let to_vox = |m: f32| ((m / voxel_m).round().max(0.0) as usize).min(top);
    let strata = |ym: f32| if (ym.floor() as i32).rem_euclid(cfg.strata_band_m) < cfg.strata_red_m { ids.red } else { ids.rock };
    // One row of cells (all cx at one cz): the cells that hold anything, each (cx, cy) and its B³ materials.
    let row = |cz: usize| -> Vec<(usize, usize, Box<[u8; B * B * B]>)> {
        let mut out = Vec::new();
        let mut cols = [Column { ground: 0, water: 0, slope_m: 0.0, sandy: false, grass: 0, wt: -1.0, rim: true, soft: false }; B * B];
        for cx in 0..cd[0] {
            // The 64 columns of this cell column.
            let (mut lowest, mut highest) = (usize::MAX, 0);
            for lz in 0..B {
                for lx in 0..B {
                    let (x, z) = (cx * B + lx, cz * B + lz);
                    let (xm, zm) = ((x as f32 + 0.5) * voxel_m, (z as f32 + 0.5) * voxel_m);
                    let h = ground_at(r, xm, zm);
                    let around = [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)].map(|(dx, dz)| ground_at(r, xm + dx, zm + dz) - h);
                    let slope_m = around.iter().map(|d| d.abs()).fold(0.0, f32::max);
                    let rim = around.iter().all(|&d| d < RIM_UP_M);
                    let cell = ((xm as usize).min(r.n - 1)) + r.n * ((zm as usize).min(r.n - 1));
                    let wt = r.wt[cell];
                    let ground = to_vox(h).max(1);
                    let water = if wt >= 0.0 { to_vox(wt) } else { 0 };
                    let sandy = fbm(f64::from(xm) / cfg.sandy_scale_m, f64::from(zm) / cfg.sandy_scale_m, r.ns + 11, 2)
                        < cfg.sandy_below;
                    let patch = if biome.is_some() { smooth(0.42, 0.62, fbm(f64::from(xm) / 9.0, f64::from(zm) / 9.0, 502, 3)) } else { 0.0 };
                    let grass = if patch > 0.6 { 2 } else { u8::from(patch > 0.2) };
                    let soft = r.soft.get(cell).copied().unwrap_or(false);
                    cols[lx + B * lz] = Column { ground, water, slope_m, sandy, grass, wt, rim, soft };
                    lowest = lowest.min(ground);
                    highest = highest.max(ground.max(water));
                }
            }
            let deep_below = (lowest as f32 * voxel_m - cfg.top_m.max(cfg.dirt_depth_m)).max(0.0);
            for cy in 0..cd[1] {
                let (y0, y1) = (cy * B, cy * B + B);
                if y0 >= highest {
                    break; // air above every column: the cell stays empty
                }
                let mut mats = Box::new([0u8; B * B * B]);
                if (y1 as f32) * voxel_m <= deep_below {
                    // Under every column's soil: one material per row.
                    for ly in 0..B {
                        let ym = ((y0 + ly) as f32 + 0.5) * voxel_m;
                        let m = if ym < cfg.bed_m { ids.bed } else { strata(ym) };
                        for lz in 0..B {
                            let row = B * (ly + B * lz);
                            mats[row..row + B].fill(m);
                        }
                    }
                } else {
                    for lz in 0..B {
                        for ly in 0..B {
                            for lx in 0..B {
                                let c = cols[lx + B * lz];
                                mats[lx + B * (ly + B * lz)] = voxel(c, y0 + ly, voxel_m, cfg, ids, biome, &strata);
                            }
                        }
                    }
                }
                out.push((cx, cy, mats));
            }
        }
        out
    };
    // km-2: the rows worked out on every core, a batch at a time, then written in order (the same world as one by one)
    let threads = std::thread::available_parallelism().map_or(1, std::num::NonZero::get);
    let mut cz = 0;
    while cz < cd[2] {
        let batch: Vec<usize> = (cz..(cz + threads).min(cd[2])).collect();
        let rows: Vec<_> = std::thread::scope(|sc| {
            let hs: Vec<_> = batch.iter().map(|&z| sc.spawn(move || row(z))).collect();
            hs.into_iter().map(|h| h.join().expect("a row of columns")).collect()
        });
        for (&z, cells) in batch.iter().zip(rows) {
            for (cx, cy, mats) in cells {
                w.put_cell(cx, cy, z, &mats)?;
            }
        }
        cz += batch.len();
    }
    // the heights for what stands on the ground; the skip distances wait for the generator's last rebuild
    w.rebuild_heights();
    Ok(w)
}

/// The material of voxel `y` of a column (js/world.js `wgColumns`, in metres).
fn voxel(c: Column, y: usize, voxel_m: f32, cfg: &ColumnsCfg, ids: GroundIds, biome: Option<BiomeGround>, strata: &impl Fn(f32) -> u8) -> u8 {
    if y >= c.ground {
        return if y < c.water { ids.water } else { 0 };
    }
    let ym = (y as f32 + 0.5) * voxel_m;
    let h = c.ground as f32 * voxel_m;
    let wet = c.wt >= 0.0;
    let high = h >= cfg.rock_above_m;
    // a cliff's rim keeps its grass and a band of soil (the diorama's section); its face lower down, the steps of the
    // face and high ground stay rock
    let rocky = high || (c.slope_m >= cfg.rock_slope_m && (!c.rim || ym < h - cfg.face_soil_m));
    if !rocky && c.slope_m >= cfg.rock_slope_m && y + 1 < c.ground && ym >= h - cfg.face_soil_m && ym >= cfg.bed_m {
        return biome.map_or(ids.dirt, |b| b.mud); // the soil under the rim's grass, darker than the grass's dirt
    }
    if ym < cfg.bed_m {
        ids.bed
    } else if ym >= h - cfg.top_m {
        let top = y + 1 == c.ground;
        if wet && h < c.wt {
            biome.map_or(ids.dirt, |b| b.mud) // under the water
        } else if rocky {
            strata(ym)
        } else if c.soft {
            ids.dune // D1: a dune's soft sand, top to bottom of the top layer
        } else if wet && h <= c.wt + cfg.beach_m && top {
            ids.sand // a beach's top: sand, not the grass patches
        } else if let (true, 1.., Some(b)) = (top, c.grass, biome) {
            if c.grass == 2 { b.grass } else { b.grass_thin }
        } else if wet && h <= c.wt + cfg.beach_m {
            ids.sand // a beach
        } else if c.sandy {
            ids.sand
        } else {
            ids.dirt
        }
    } else if ym >= h - cfg.dirt_depth_m && !rocky {
        ids.dirt
    } else {
        strata(ym)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const IDS: GroundIds = GroundIds { bed: 1, sand: 2, dirt: 3, rock: 4, red: 5, water: 7, dune: 6 };
    /// Voxels of 25 cm per metre.
    const VPM: i32 = 4;

    fn cfg() -> ColumnsCfg {
        let all: toml::Table = toml::from_str(include_str!("../../config/game.toml")).unwrap();
        all["columns"].clone().try_into().unwrap()
    }

    /// A flat 16 m relief at `h` metres, water standing at `wt` (negative: none) over the whole map.
    fn flat(h: f32, wt: f32) -> Relief {
        let n = 16;
        Relief {
            n,
            hf: vec![h; n * n],
            wt: vec![wt; n * n],
            wriv: vec![0; n * n],
            river: Vec::new(),
            fords: Vec::new(),
            streams: Vec::new(),
            crossings: Vec::new(),
            lakes: Vec::new(),
            mesa: Vec::new(),
            terrace_th: Vec::new(),
            ns: 1,
            wlake: vec![0; n * n],
            wall: vec![0.0; n * n],
            canals: Vec::new(),
            quay: Vec::new(),
            road_walls: Vec::new(),
            soft: Vec::new(),
            spec: crate::world::geography::MapSpec::test(),
            frame: crate::world::relief::Frame::new(n, 0.0),
        }
    }

    /// 16 m square, 24 m tall.
    fn world(r: &Relief) -> VoxelWorld {
        build(r, &cfg(), IDS, [64, 96, 64], 0.25, 4096, None).unwrap()
    }

    #[test]
    fn the_bottom_metre_is_bedrock() {
        let w = world(&flat(6.0, -1.0));
        for y in 0..VPM {
            assert_eq!(w.get(10, y, 10).0, IDS.bed, "y {y}");
        }
        assert_ne!(w.get(10, VPM, 10).0, IDS.bed);
    }

    #[test]
    fn flat_dry_ground_is_soil_over_strata_and_air_above() {
        let w = world(&flat(6.0, -1.0));
        let top = 6 * VPM;
        assert_eq!(i32::from(w.heights()[10 + 64 * 10]), top);
        let t = w.get(10, top - 1, 10).0;
        assert!(t == IDS.dirt || t == IDS.sand, "top {t}");
        assert_eq!(w.get(10, top - 9, 10).0, IDS.dirt, "soil 3 m deep");
        let deep = w.get(10, 8, 10).0; // 2.1 m: under the soil
        assert!(deep == IDS.rock || deep == IDS.red, "deep {deep}");
        assert_eq!(w.get(10, top, 10).0, 0);
    }

    #[test]
    fn water_fills_from_the_bed_to_its_level() {
        let w = world(&flat(3.0, 4.0));
        assert_eq!(w.get(10, 3 * VPM - 1, 10).0, IDS.dirt, "a bed under water is soil");
        for y in 3 * VPM..4 * VPM {
            assert_eq!(w.get(10, y, 10).0, IDS.water, "y {y}");
        }
        assert_eq!(w.get(10, 4 * VPM, 10).0, 0);
    }

    #[test]
    fn ground_just_above_the_water_is_a_beach() {
        let w = world(&flat(4.5, 4.0));
        assert_eq!(w.get(10, 4 * VPM + 1, 10).0, IDS.sand);
    }

    /// The diorama's section (M2): a 6 m bank keeps soil under its rim, then shows its rock strata lower down.
    #[test]
    fn a_cliff_shows_soil_under_its_rim_and_rock_strata_below() {
        // Arrange: ground at 10 m for x < 8 m, 4 m beyond
        let mut r = flat(10.0, -1.0);
        for z in 0..r.n {
            for x in 8..r.n {
                r.hf[x + r.n * z] = 4.0;
            }
        }
        // Act
        let w = world(&r);
        // Assert: the column at 7.125 m stands on the bank's rim (its ground 10 m, 6.25 m a metre on)
        let top = 10 * VPM - 1;
        let under = w.get(28, top - 2, 10).0;
        assert!(under != IDS.rock && under != IDS.red, "soil half a metre under the rim, got {under}");
        let deep = w.get(28, top - 12, 10).0;
        assert!(deep == IDS.rock || deep == IDS.red, "rock strata 3 m under the rim, got {deep}");
    }

    #[test]
    fn high_ground_shows_rock() {
        let c = cfg();
        let h = c.rock_above_m + 1.0;
        let w = world(&flat(h, -1.0));
        let t = w.get(10, (h * VPM as f32) as i32 - 1, 10).0;
        assert!(t == IDS.rock || t == IDS.red, "top {t}");
    }

    #[test]
    fn deep_cells_of_one_band_take_no_brick() {
        let w = world(&flat(12.0, -1.0));
        // Only the cells where a band or the soil changes are bricks.
        let s = w.stats();
        assert!(s.uniform > 0 && s.bricks < s.cells / 2, "{s:?}");
    }
}
