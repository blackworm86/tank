//! Fire on a real map (P6, src/systems/fire.rs, the rules of js/fire.js): an incendiary on the wooden water tower's
//! leg burns its beams out through the change log (so the statics see them go), a fire on the bare ground creeps a
//! little and goes out, and the same dice give the same fire.

use std::path::PathBuf;

use bevy::math::Vec3;
use rustline::{
    config::GameConfig,
    systems::fire::{Fires, burn_tables},
    world::{VoxelMap, brickmap::EditKind, generate_map},
};

const DT: f32 = 1.0 / 60.0;

fn setup() -> (GameConfig, VoxelMap) {
    let cfg = GameConfig::load(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("config/game.toml")).expect("config");
    let map = generate_map(&cfg, 1955).expect("the map generates");
    (cfg, map)
}

/// The middle of the water tower's first leg, 2 m over its foot (metres).
fn leg(map: &VoxelMap) -> Vec3 {
    let z = map.zones.iter().find(|z| z.name == "torre dell'acqua").expect("the water tower");
    let vm = map.voxel_m;
    Vec3::new(z.lo[0] as f32 * vm + 0.25, z.base as f32 * vm + 2.0, z.lo[2] as f32 * vm + 0.25)
}

/// Steps the fires `s` seconds; returns the voxels taken out through the change log.
fn burn_for(cfg: &GameConfig, map: &mut VoxelMap, fires: &mut Fires, s: f32) -> usize {
    let (burn, fuel) = burn_tables(map);
    let mut removed = 0;
    let mut edits = Vec::new();
    for _ in 0..(s / DT) as usize {
        fires.step(map, &burn, &fuel, &cfg.fire, DT);
        map.world.take_edits(&mut edits);
        removed += edits.iter().filter(|e| e.kind() == EditKind::Removed).count();
    }
    removed
}

#[test]
fn an_incendiary_on_the_water_towers_leg_burns_its_beams_out() {
    // Arrange
    let (cfg, mut map) = setup();
    map.world.set_tracking(true);
    let mut fires = Fires::new(7);
    let (burn, _) = burn_tables(&map);
    // Act
    fires.ignite(&map, &burn, &cfg.fire, leg(&map), cfg.gun.blast_m * 0.9);
    let lit = fires.list.iter().filter(|f| f.voxel.is_some()).count();
    let removed = burn_for(&cfg, &mut map, &mut fires, 20.0);
    // Assert: a few beams caught (at most ignite_max), and in 20 s some burnt out through the log.
    println!("accesi {lit}, bruciati {} ({removed} tolti nel registro), fuochi ancora {}", fires.burnt_out, fires.list.len());
    assert!(lit > 0 && lit <= cfg.fire.ignite_max, "{lit} beams caught");
    assert!(fires.burnt_out > 0, "beams burnt out within 20 s");
    assert!(removed >= fires.burnt_out, "every burnt-out voxel went through the change log");
}

#[test]
fn a_fire_on_the_bare_ground_creeps_a_little_and_goes_out() {
    let (cfg, mut map) = setup();
    let mut fires = Fires::new(11);
    let (burn, _) = burn_tables(&map);
    // The middle of the map, away from the buildings: dirt or sand.
    let c = map.side_m() * 0.5;
    fires.ignite(&map, &burn, &cfg.fire, Vec3::new(c, map.height_at(c, c), c), 1.0);
    let mut most = 0;
    let (b, f) = burn_tables(&map);
    for _ in 0..(40.0 / DT) as usize {
        fires.step(&mut map, &b, &f, &cfg.fire, DT);
        most = most.max(fires.list.len());
    }
    assert!(most <= cfg.fire.ground_max + 1, "a creeping fire stays small: {most}");
    assert!(fires.list.is_empty(), "out within 40 s: {} left", fires.list.len());
}

#[test]
fn the_same_dice_give_the_same_fire() {
    let run = || {
        let (cfg, mut map) = setup();
        let mut fires = Fires::new(3);
        let (burn, _) = burn_tables(&map);
        fires.ignite(&map, &burn, &cfg.fire, leg(&map), cfg.gun.blast_m * 0.9);
        burn_for(&cfg, &mut map, &mut fires, 6.0);
        (fires.list.len(), fires.burnt_out)
    };
    assert_eq!(run(), run());
}

#[test]
fn the_flamethrowers_fuel_held_on_one_spot_burns_longer_and_bigger() {
    // Arrange: an open spot of the map, the flamethrower's numbers (data/base/rules/tank_weapons.toml)
    let (cfg, map) = setup();
    let mut fires = Fires::new(3);
    let (x, z) = (map.side_m() * 0.5, map.side_m() * 0.5);
    let (add, max_s, grow, top) = (2.0, 20.0, 0.35, 3.0);
    // Act: one splash, then twenty more on the same spot
    assert!(fires.napalm(&map, &cfg.fire, x, z, add, max_s, grow, top));
    let first = fires.list.iter().find(|f| f.voxel.is_none()).map(|f| (f.until, f.fuel)).expect("a pool");
    for _ in 0..20 {
        fires.napalm(&map, &cfg.fire, x, z, add, max_s, grow, top);
    }
    let pools: Vec<_> = fires.list.iter().filter(|f| f.voxel.is_none()).collect();
    // Assert: still one pool, burning longer (never past max_s ahead) and bigger (never past top)
    assert_eq!(pools.len(), 1);
    assert!(pools[0].until > first.0 && pools[0].until <= fires.t + max_s, "{} then {}", first.0, pools[0].until);
    assert!(pools[0].fuel > first.1 && pools[0].fuel <= top, "{} then {}", first.1, pools[0].fuel);
}
