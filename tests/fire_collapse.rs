//! Fire brings a building down (js/fire.js: "a burning beam that goes can bring the rest down, the statics at the next
//! settle"): on a real map, the four wooden legs of the water tower set alight burn through, the burnt voxels go out
//! through the change log, and the collapse solver sees them and brings the tank down, with nothing left floating.
//!
//! The fires and the destruction step together as in the game (`systems::burn`, then the destruction's step); the
//! analyses run inline and off the wall clock, so the run does not depend on the machine's load.

use std::path::PathBuf;

use bevy::math::Vec3;
use rustline::{
    config::GameConfig,
    systems::{
        destruction::{Destruction, before, checks},
        fire::{Fires, burn_tables},
    },
    world::{VoxelMap, collapse::Exec, generate_map},
};

const DT: f32 = 1.0 / 60.0;
const TOWER: &str = "torre dell'acqua";

fn setup() -> (GameConfig, VoxelMap) {
    let cfg = GameConfig::load(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("config/game.toml")).expect("config");
    let map = generate_map(&cfg, 1955).expect("the map generates");
    (cfg, map)
}

/// The middles of the tower's four corner legs, 2 m over its foot (metres).
fn legs(map: &VoxelMap) -> Vec<Vec3> {
    let z = map.zones.iter().find(|z| z.name == TOWER).expect("the water tower");
    let vm = map.voxel_m;
    let (x0, x1) = (z.lo[0] as f32 * vm + 0.25, z.hi[0] as f32 * vm - 0.25);
    let (z0, z1) = (z.lo[2] as f32 * vm + 0.25, z.hi[2] as f32 * vm - 0.25);
    let y = z.base as f32 * vm + 2.0;
    vec![Vec3::new(x0, y, z0), Vec3::new(x1, y, z0), Vec3::new(x0, y, z1), Vec3::new(x1, y, z1)]
}

#[test]
fn the_water_tower_burnt_on_its_legs_comes_down_and_nothing_is_left_floating() {
    // Arrange
    let (cfg, mut map) = setup();
    let b = before(&map, &[TOWER], 20.0);
    let mut d = Destruction::new(&map, &cfg.collapse, &cfg.storeys, &cfg.physics, &cfg.damage, cfg.gun.damage, 60.0, Exec::Inline)
        .expect("destruction")
        .without_wall_clock();
    let mut fires = Fires::new(5);
    let (burn, fuel) = burn_tables(&map);
    for at in legs(&map) {
        fires.ignite(&map, &burn, &cfg.fire, at, cfg.gun.blast_m * 0.9);
    }
    // Act: the fire and the destruction a step each, until the fire is out and the solver quiet (at most 180 s)
    let mut quiet = 0.0;
    while d.now() < 180.0 && quiet < 2.0 {
        fires.step(&mut map, &burn, &fuel, &cfg.fire, DT);
        d.step(&mut map, DT, cfg.world.skip_boxes_per_commit);
        quiet = if d.busy() || !fires.list.is_empty() { 0.0 } else { quiet + DT };
    }
    let c = checks(&map, &d, &b, fires.burnt_out);
    println!("bruciati {}, {:?}\n{}", fires.burnt_out, d.stats, c.line());
    // Assert: the legs burnt, the tower fell, and the run passes the collapse's checks
    assert!(fires.burnt_out > 0, "the legs burnt");
    assert!(d.stats.falls > 0 && (d.stats.births > 0 || d.stats.dust > 0), "the tower came down: {:?}", d.stats);
    assert!(c.floating.is_empty(), "nothing left floating: {}", c.line());
}
