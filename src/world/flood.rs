//! The water that runs into a hole (P6, the director's playtest: "l'acqua che riempie i crateri"). js/water.js moves
//! water between 1 m cells with a shallow-water simulation; here the water is voxels, and the map's water stands at
//! one level (`[relief] water_level_m`), so a body of water is a reservoir: a hole joined to it, at or under its
//! surface, fills up to that surface and no higher, a few voxels a step from the water's edge outwards, the way it
//! would pour in through the breach. A hole that no water reaches stays dry.
//!
//! Scarto dal JS: the volume is not kept (a lake whose bank is blown does not drain into the land below it). With
//! one water level on the map there is no land under the water's surface that the water does not already cover.

use std::collections::VecDeque;

use bevy::math::IVec3;
use serde::Deserialize;

use super::brickmap::{EditKind, VoxelWorld};

/// How fast the water pours in, from `[water]` in config/game.toml.
#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct WaterCfg {
    /// Cubic metres a second that run into the holes, all together.
    pub flow_m3_s: f32,
}

/// The six neighbours of a voxel.
const SIDES: [IVec3; 6] = [IVec3::X, IVec3::NEG_X, IVec3::Z, IVec3::NEG_Z, IVec3::Y, IVec3::NEG_Y];

/// The water running into holes: the air voxels it reaches next, each with the surface it fills up to.
#[derive(Clone, Debug, Default)]
pub struct Flood {
    /// Air voxels next to water, and the voxel height of that water's surface (its top voxel).
    front: VecDeque<(IVec3, i32)>,
    /// One over the highest water voxel of the map: no water is ever above it.
    top: i32,
    /// The water's material.
    water: u8,
    /// Voxels filled since the start.
    pub filled: usize,
}

impl Flood {
    /// The flood of a world whose water is material `water`; the highest water is found once.
    pub fn new(world: &VoxelWorld, water: u8) -> Self {
        let [nx, _, nz] = world.dims();
        let mut top = 0;
        for z in 0..nz {
            for x in 0..nx {
                let h = i32::from(world.heights()[x + nx * z]);
                if h > top && world.get(x as i32, h - 1, z as i32).0 == water {
                    top = h;
                }
            }
        }
        Self { front: VecDeque::new(), top, water, filled: 0 }
    }

    /// Whether water is still running in.
    pub fn busy(&self) -> bool {
        !self.front.is_empty()
    }

    /// The top voxel of the water at `p` (scanning up its column).
    fn surface(&self, world: &VoxelWorld, mut p: IVec3) -> i32 {
        while p.y + 1 < self.top && world.get(p.x, p.y + 1, p.z).0 == self.water {
            p.y += 1;
        }
        p.y
    }

    /// Looks at the columns the logged changes `edits` took voxels out of: an air voxel there next to water, at or
    /// under that water's surface, is where the water starts to run in.
    pub fn wake(&mut self, world: &VoxelWorld, edits: &[super::brickmap::Edit]) {
        if self.top <= 0 {
            return;
        }
        let nx = world.dims()[0];
        let mut cols: Vec<usize> = edits.iter().filter(|e| e.kind() == EditKind::Removed).map(|e| e.column()).collect();
        cols.sort_unstable();
        cols.dedup();
        for c in cols {
            let (x, z) = ((c % nx) as i32, (c / nx) as i32);
            for y in 0..self.top {
                let p = IVec3::new(x, y, z);
                if world.get(x, y, z).0 != 0 {
                    continue;
                }
                for d in SIDES {
                    let q = p + d;
                    if world.in_bounds(q.x, q.y, q.z) && world.get(q.x, q.y, q.z).0 == self.water {
                        let level = self.surface(world, q);
                        if y <= level {
                            self.front.push_back((p, level));
                            break;
                        }
                    }
                }
            }
        }
    }

    /// Fills at most `budget` air voxels of the front with water, each passing its air neighbours at or under the
    /// same surface on to the front; returns how many it filled.
    ///
    /// ```
    /// use rustline::world::{brickmap::{VoxelKind, VoxelWorld}, flood::Flood};
    /// // A pool of water 4 voxels deep beside a dry pit as deep, the wall between them taken out.
    /// let (dirt, water) = (1, 7);
    /// let mut w = VoxelWorld::new([16, 16, 16], 64).unwrap();
    /// let mut kinds = [VoxelKind::Empty; 256];
    /// kinds[dirt as usize] = VoxelKind::Natural;
    /// w.set_kinds(kinds);
    /// w.fill_box([0, 0, 0], [16, 8, 16], dirt).unwrap();
    /// w.fill_box([2, 4, 2], [6, 8, 6], water).unwrap();
    /// w.fill_box([7, 4, 2], [10, 8, 6], 0).unwrap();
    /// w.commit(1);
    /// let mut f = Flood::new(&w, water);
    /// w.set_tracking(true);
    /// w.fill_box([6, 4, 2], [7, 8, 6], 0).unwrap();
    /// let mut edits = Vec::new();
    /// w.take_edits(&mut edits);
    /// f.wake(&w, &edits);
    /// while f.busy() {
    ///     f.step(&mut w, 8);
    /// }
    /// assert_eq!(w.get(9, 4, 5).0, water, "the pit filled");
    /// assert_eq!(f.filled, 16 + 48, "the breach and the pit, no more");
    /// ```
    pub fn step(&mut self, world: &mut VoxelWorld, budget: usize) -> usize {
        let mut n = 0;
        while n < budget {
            let Some((p, level)) = self.front.pop_front() else { break };
            if p.y > level || world.get(p.x, p.y, p.z).0 != 0 {
                continue;
            }
            if world.set(p.x, p.y, p.z, self.water, 0).is_err() {
                continue;
            }
            n += 1;
            for d in SIDES {
                let q = p + d;
                if q.y <= level && world.in_bounds(q.x, q.y, q.z) && world.get(q.x, q.y, q.z).0 == 0 {
                    self.front.push_back((q, level));
                }
            }
        }
        self.filled += n;
        n
    }

    /// Voxels a step for `flow_m3_s` at voxels of `voxel_m` and steps of `dt` seconds (at least one).
    ///
    /// ```
    /// use rustline::world::flood::{Flood, WaterCfg};
    /// // 12 m³/s of 25 cm voxels (64 a cubic metre) at 60 Hz: 12.8 voxels a step.
    /// assert_eq!(Flood::budget(&WaterCfg { flow_m3_s: 12.0 }, 0.25, 1.0 / 60.0), 13);
    /// ```
    pub fn budget(cfg: &WaterCfg, voxel_m: f32, dt: f32) -> usize {
        ((cfg.flow_m3_s * dt / voxel_m.powi(3)).round() as usize).max(1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DIRT: u8 = 1;
    const WATER: u8 = 7;

    /// 32³ voxels: dirt up to y 8, a pond of water from y 4 to 8 in x 2..10, z 2..10, the rest of its top dry.
    fn pond() -> VoxelWorld {
        let mut w = VoxelWorld::new([32, 32, 32], 256).unwrap();
        let mut kinds = [super::super::brickmap::VoxelKind::Empty; 256];
        kinds[DIRT as usize] = super::super::brickmap::VoxelKind::Natural;
        w.set_kinds(kinds);
        w.fill_box([0, 0, 0], [32, 8, 32], DIRT).unwrap();
        w.fill_box([2, 4, 2], [10, 8, 10], WATER).unwrap();
        w.commit(1);
        w.set_tracking(true);
        w
    }

    fn run(w: &mut VoxelWorld, f: &mut Flood) {
        let mut edits = Vec::new();
        w.take_edits(&mut edits);
        f.wake(w, &edits);
        while f.busy() {
            f.step(w, 16);
        }
    }

    #[test]
    fn a_crater_on_the_bank_fills_up_to_the_waters_surface_and_no_higher() {
        // Arrange: a crater in the bank, 2 voxels deeper than the pond's floor and up to the open air.
        let mut w = pond();
        let mut f = Flood::new(&w, WATER);
        w.fill_box([10, 2, 4], [14, 8, 8], 0).unwrap();
        // Act
        run(&mut w, &mut f);
        // Assert: full to the pond's top voxel (y 7), nothing over the land at y 8.
        for y in 2..8 {
            assert_eq!(w.get(12, y, 6).0, WATER, "y {y}");
        }
        assert_eq!(w.get(12, 8, 6).0, 0, "no water over the surface");
        assert_eq!(f.filled, 4 * 6 * 4);
    }

    #[test]
    fn a_crater_no_water_reaches_stays_dry() {
        let mut w = pond();
        let mut f = Flood::new(&w, WATER);
        w.fill_box([20, 2, 20], [24, 8, 24], 0).unwrap();
        run(&mut w, &mut f);
        assert_eq!(w.get(22, 3, 22).0, 0);
        assert_eq!(f.filled, 0);
    }

    #[test]
    fn a_step_fills_no_more_than_its_budget() {
        let mut w = pond();
        let mut f = Flood::new(&w, WATER);
        w.fill_box([10, 2, 4], [14, 8, 8], 0).unwrap();
        let mut edits = Vec::new();
        w.take_edits(&mut edits);
        f.wake(&w, &edits);
        assert_eq!(f.step(&mut w, 5), 5);
        assert!(f.busy());
    }
}
