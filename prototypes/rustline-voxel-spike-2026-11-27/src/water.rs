// PROTOTYPE - NOT FOR PRODUCTION
// S3.6, simple water (DESIGN.md section 11): water is a material in the voxels (WATER), drawn see-through by the voxel
// pass, instead of the S2.3 plane that flooded every crater under the water level across the whole map.
// - At start-up every air voxel below the water level under open sky (above the column's top) becomes water: the river
//   and the ford.
// - The river is a reservoir at a fixed level: an air voxel below the level next to water (one of the four sides or
//   the one above) becomes water, a few hundred a tick, so a crater opened beside the bank fills before your eyes up to
//   the river's level and no higher. Water is not conserved, there are no waves and no pressure.
// - Blasts do not remove water (integrity 0); they mark their box, and the next tick looks there for air beside water.

use std::collections::{HashSet, VecDeque};

use bevy::math::IVec3;
use serde::Deserialize;

use crate::materials::id;
use crate::voxel::VoxelWorld;

/// spike.toml `[water]`.
#[derive(Deserialize, Clone, Debug)]
pub struct WaterCfg {
    pub enabled: bool,
    /// Seconds between two ticks, and the most voxels a tick fills.
    pub tick_s: f32,
    pub per_tick: usize,
}

#[derive(Default)]
pub struct Water {
    /// Voxels below this y can hold water (the river's level).
    pub level: i32,
    frontier: VecDeque<IVec3>,
    queued: HashSet<IVec3>,
    boxes: Vec<(IVec3, IVec3)>,
    acc: f32,
    pub filled: usize,
}

const SIDES: [IVec3; 4] = [IVec3::X, IVec3::NEG_X, IVec3::Z, IVec3::NEG_Z];

impl Water {
    pub fn new(level: i32) -> Self {
        Self { level, ..Default::default() }
    }

    /// Fills the open water at start-up: every air voxel below the level above its column's top. Returns the count.
    pub fn fill_initial(&self, world: &mut VoxelWorld) -> usize {
        let mut n = 0;
        for z in 0..world.dims[2] {
            for x in 0..world.dims[0] {
                let top = world.heights[x + world.dims[0] * z] as i32;
                for y in top..self.level {
                    world.set(x as i32, y, z as i32, id::WATER, 0);
                    n += 1;
                }
            }
        }
        n
    }

    /// Something changed in this voxel box: the next tick looks there for air beside water.
    pub fn touch(&mut self, lo: IVec3, hi: IVec3) {
        if lo.y < self.level {
            self.boxes.push((lo, hi.min(IVec3::new(i32::MAX, self.level - 1, i32::MAX))));
        }
    }

    fn can_fill(&self, world: &VoxelWorld, v: IVec3) -> bool {
        v.y >= 0 && v.y < self.level && world.get(v.x, v.y, v.z).0 == 0
            && v.x >= 0 && v.z >= 0 && (v.x as usize) < world.dims[0] && (v.z as usize) < world.dims[2]
    }

    fn wet_beside(world: &VoxelWorld, v: IVec3) -> bool {
        SIDES.iter().chain(std::iter::once(&IVec3::Y)).any(|d| {
            let n = v + *d;
            world.get(n.x, n.y, n.z).0 == id::WATER
        })
    }

    fn push(&mut self, v: IVec3) {
        if self.queued.insert(v) {
            self.frontier.push_back(v);
        }
    }

    /// Advances by dt: on each tick, the touched boxes are scanned and up to per_tick voxels fill. Returns how many
    /// voxels it filled (the caller commits when > 0).
    pub fn update(&mut self, world: &mut VoxelWorld, cfg: &WaterCfg, dt: f32) -> usize {
        self.acc += dt;
        if self.acc < cfg.tick_s {
            return 0;
        }
        self.acc = 0.0;
        for (lo, hi) in std::mem::take(&mut self.boxes) {
            for z in lo.z..=hi.z {
                for y in lo.y.max(0)..=hi.y {
                    for x in lo.x..=hi.x {
                        let v = IVec3::new(x, y, z);
                        if self.can_fill(world, v) && Self::wet_beside(world, v) {
                            self.push(v);
                        }
                    }
                }
            }
        }
        let mut n = 0;
        while n < cfg.per_tick {
            let Some(v) = self.frontier.pop_front() else { break };
            self.queued.remove(&v);
            if !self.can_fill(world, v) {
                continue;
            }
            world.set(v.x, v.y, v.z, id::WATER, 0);
            n += 1;
            for d in SIDES.iter().chain(std::iter::once(&IVec3::NEG_Y)) {
                let w = v + *d;
                if self.can_fill(world, w) {
                    self.push(w);
                }
            }
        }
        self.filled += n;
        n
    }

    /// Voxels waiting to fill.
    pub fn pending(&self) -> usize {
        self.frontier.len() + self.boxes.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cfg() -> WaterCfg {
        WaterCfg { enabled: true, tick_s: 0.1, per_tick: 200 }
    }

    /// Ground at y < 10 with a river trench (x 0..8, down to y 4) filled to level 8.
    fn bank() -> (VoxelWorld, Water) {
        let mut w = VoxelWorld::new([64, 32, 32], 1024, 64);
        w.fill_box([0, 0, 0], [64, 10, 32], id::DIRT);
        w.fill_box([0, 4, 0], [8, 10, 32], 0);
        w.rebuild();
        let water = Water::new(8);
        let n = water.fill_initial(&mut w);
        assert_eq!(n, 8 * 32 * 4, "the trench fills from y 4 to 7");
        w.commit();
        (w, water)
    }

    fn run(w: &mut VoxelWorld, water: &mut Water, secs: f32) {
        for _ in 0..(secs / 0.05) as usize {
            water.update(w, &cfg(), 0.05);
        }
    }

    #[test]
    fn a_crater_beside_the_bank_fills_to_the_river_level_and_no_higher() {
        let (mut w, mut water) = bank();
        // A crater cut into the bank (x 8..16), open to the river, down to y 2.
        w.fill_box([8, 2, 10], [16, 10, 20], 0);
        water.touch(IVec3::new(7, 0, 9), IVec3::new(17, 11, 21));
        run(&mut w, &mut water, 5.0);
        assert_eq!(w.get(12, 2, 15).0, id::WATER, "the bottom of the crater is wet");
        assert_eq!(w.get(12, 7, 15).0, id::WATER, "up to the level");
        assert_eq!(w.get(12, 8, 15).0, 0, "and no higher");
        assert_eq!(water.pending(), 0);
    }

    #[test]
    fn a_crater_away_from_the_water_stays_dry() {
        let (mut w, mut water) = bank();
        w.fill_box([30, 2, 10], [40, 10, 20], 0);
        water.touch(IVec3::new(29, 0, 9), IVec3::new(41, 11, 21));
        run(&mut w, &mut water, 5.0);
        assert_eq!(w.get(35, 2, 15).0, 0, "no water reaches it");
    }

    #[test]
    fn filling_is_paced_per_tick() {
        let (mut w, mut water) = bank();
        w.fill_box([8, 2, 0], [40, 10, 32], 0);
        water.touch(IVec3::new(7, 0, 0), IVec3::new(41, 11, 31));
        let first = water.update(&mut w, &cfg(), 0.1);
        assert_eq!(first, 200, "one tick fills per_tick voxels at most");
        assert!(water.pending() > 0, "the rest waits for the next ticks");
    }
}
