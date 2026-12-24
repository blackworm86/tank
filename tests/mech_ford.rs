//! In a ford the redrawn mech's feet stand on the bed (src/presentation/mech_walk.rs `bed`): the game's ground at a
//! point is the top of its column, water included (`VoxelMap::height_at`), and a mech wading with its hull on the bed
//! would walk on the water with its legs folded under it.

use std::path::PathBuf;

use bevy::prelude::*;
use rustline::{
    config::GameConfig,
    presentation::mech_walk::bed,
    world::{
        VoxelMap,
        brickmap::VoxelWorld,
        damage::DamageProps,
        materials::{GroundIds, MaterialTable},
    },
};

/// The dry ground's height, the pool's bed and its water's top, metres; the pool from x 8 to 16 m.
const GROUND: f32 = 4.0;
const BED: f32 = 2.5;
const POOL: (f32, f32) = (8.0, 16.0);

fn shipped() -> GameConfig {
    GameConfig::load(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("config/game.toml")).expect("config/game.toml loads")
}

/// 32 m square of flat dirt with a pool across it, full to the dry ground's height.
fn map(cfg: &GameConfig) -> VoxelMap {
    let materials = MaterialTable::new(&cfg.material).expect("the materials");
    let ids = GroundIds::resolve(&materials).expect("the ground's materials");
    let vm = cfg.world.voxel_m;
    let n = (32.0 / vm) as i32;
    let mut world = VoxelWorld::new([n as usize, 64, n as usize], 40_000).expect("the voxels");
    for z in 0..n {
        for x in 0..n {
            let wet = (POOL.0..POOL.1).contains(&(x as f32 * vm));
            for y in 0..(GROUND / vm) as i32 {
                let m = if wet && y >= (BED / vm) as i32 { ids.water } else { ids.dirt };
                world.set(x, y, z, m, 0).expect("a voxel on the map");
            }
        }
    }
    world.commit(0);
    world.flush_skip();
    world.take_changed();
    let props = DamageProps::new(&materials);
    VoxelMap { world, voxel_m: vm, materials, ids, props, zones: Vec::new(), missing: Vec::new(), seed: 0, gen_ms: 0.0 }
}

#[test]
fn in_a_ford_the_feet_find_the_bed_under_the_water_and_on_dry_ground_nothing() {
    // Arrange
    let cfg = shipped();
    let m = map(&cfg);
    // Act / Assert: the game's ground in the pool is the water's top, the feet's is the bed
    let wet = Vec2::new(12.0, 10.0);
    assert_eq!(m.height_at(wet.x, wet.y), GROUND);
    assert_eq!(bed(&m, wet), Some(BED));
    // dry, and off the map, there is no bed to find
    assert_eq!(bed(&m, Vec2::new(4.0, 10.0)), None);
    assert_eq!(bed(&m, Vec2::new(20.0, 10.0)), None);
    assert_eq!(bed(&m, Vec2::new(-3.0, 10.0)), None);
    assert_eq!(bed(&m, Vec2::new(12.0, 400.0)), None);
}
