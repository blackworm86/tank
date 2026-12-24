//! The redrawn mech's rounds leave from where its guns are drawn (src/presentation/mech_walk.rs: the walk tells the
//! tank the height its guns stand at, `Tank::lift_m`; the coordinator, 2026-12-24: «il colpo parte dalla canna
//! disegnata»; the guns stand 3.45 m over the feet, where the game has a tank's muzzle at `muzzle_y_m`). From up there
//! a low target close by is still hit: the round's path is clear down to it, as near as the gun ever lays
//! (`min_range_m`). What the height costs is seen, not played: the drawn barrel lowers `depress_deg` at most, so
//! nearer than some 28 m a target on the mech's own ground is hit by a round that leaves steeper than the barrel is
//! drawn (17 m for a tank's muzzle).
//!
//! Where the guns are is written once in the data for whoever has no model to read (`hull.mech` `arm_x_m`, `gun_h_m`:
//! the Rats' mech on the field, src/horde/rats.rs), and here those two numbers are held to the model's own nodes.

use std::path::PathBuf;

use bevy::prelude::*;
use rustline::{
    config::GameConfig,
    content::data::load,
    systems::{gunnery::line_of_fire, tank::Tank},
    world::{
        VoxelMap,
        brickmap::VoxelWorld,
        damage::DamageProps,
        materials::{GroundIds, MaterialTable},
    },
};

/// The data's measures and the model's nodes agree within this, metres.
const NEAR_M: f32 = 0.01;
/// The ground's height and the mech's place on it, metres.
const GROUND: f32 = 4.0;
const AT: Vec2 = Vec2::new(32.0, 12.0);
/// A man's chest over his ground, metres.
const CHEST_M: f32 = 1.2;

fn shipped() -> GameConfig {
    GameConfig::load(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("config/game.toml")).expect("config/game.toml loads")
}

/// The mech's guns as the data has them (`hull.mech`): off the torso's line and over the feet, metres.
fn guns() -> (f32, f32) {
    let c = load(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("data")).expect("data/ loads").0;
    let mech = c.entry("hull", "mech").expect("hull.mech in data/");
    (mech.num("arm_x_m").expect("hull.mech arm_x_m") as f32, mech.num("gun_h_m").expect("hull.mech gun_h_m") as f32)
}

/// Where the model at `path` (under assets/) has its node `name` at rest, in the model's own frame (glTF: x its
/// left, y up): the node's place and its parents', none of them turned.
fn node_at(path: &str, name: &str) -> Vec3 {
    let b = std::fs::read(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("assets").join(path)).expect("the model reads");
    let n = u32::from_le_bytes(b[12..16].try_into().unwrap()) as usize;
    let j: serde_json::Value = serde_json::from_slice(&b[20..20 + n]).expect("its JSON parses");
    let nodes = j["nodes"].as_array().expect("its nodes");
    let mut i = nodes.iter().position(|n| n["name"] == name).unwrap_or_else(|| panic!("{path}: no {name}"));
    let mut at = Vec3::ZERO;
    loop {
        assert!(nodes[i]["rotation"].is_null() && nodes[i]["scale"].is_null(), "{path}: {} is turned or scaled", nodes[i]["name"]);
        if let Some(t) = nodes[i]["translation"].as_array() {
            at += Vec3::new(t[0].as_f64().unwrap() as f32, t[1].as_f64().unwrap() as f32, t[2].as_f64().unwrap() as f32);
        }
        let parent = nodes.iter().position(|n| n["children"].as_array().is_some_and(|c| c.iter().any(|k| k.as_u64() == Some(i as u64))));
        match parent {
            Some(p) => i = p,
            None => return at,
        }
    }
}

/// 64 m square of flat dirt.
fn map(cfg: &GameConfig) -> VoxelMap {
    let materials = MaterialTable::new(&cfg.material).expect("the materials");
    let ids = GroundIds::resolve(&materials).expect("the ground's materials");
    let vm = cfg.world.voxel_m;
    let n = (64.0 / vm) as i32;
    let mut world = VoxelWorld::new([n as usize, 64, n as usize], 40_000).expect("the voxels");
    for z in 0..n {
        for x in 0..n {
            for y in 0..(GROUND / vm) as i32 {
                world.set(x, y, z, ids.dirt, 0).expect("a voxel on the map");
            }
        }
    }
    world.commit(0);
    world.flush_skip();
    world.take_changed();
    let props = DamageProps::new(&materials);
    VoxelMap { world, voxel_m: vm, materials, ids, props, zones: Vec::new(), missing: Vec::new(), seed: 0, gen_ms: 0.0 }
}

/// The mech facing +z with its muzzles at the height its guns are drawn, laid on its target.
fn mech(cfg: &GameConfig, m: &VoxelMap) -> Tank {
    let mut t = Tank::new(&cfg.tank, m, AT, 0.0);
    t.lift_m = guns().1 - cfg.gun.muzzle_y_m;
    t.aligned = true;
    t
}

/// How steeply the round leaves for a point `ahead` metres in front of the mech and `up` over its ground, degrees
/// (- down): the gun's elevation as the sight reads it (gunnery.rs `sight_path`).
fn leaves_deg(cfg: &GameConfig, m: &VoxelMap, t: &Tank, ahead: f32, up: f32) -> f32 {
    let line = line_of_fire(&cfg.gun, m, t, Vec3::new(AT.x, GROUND + up, AT.y + ahead));
    let (a, b) = (line.pts[0], line.pts[1]);
    (b.y - a.y).atan2((b - a).xz().length()).to_degrees()
}

#[test]
fn from_the_guns_height_a_low_target_close_by_is_still_hit() {
    // Arrange
    let cfg = shipped();
    let m = map(&cfg);
    let t = mech(&cfg, &m);
    // Act, Assert: the round's path is clear down to a man's chest and to the ground itself, from the nearest the gun
    // lays to the middle of its range, and it starts at the guns' height
    for ahead in [cfg.gun.min_range_m, 8.0, 12.0, 20.0, 30.0] {
        for up in [0.0, CHEST_M] {
            let to = Vec3::new(AT.x, GROUND + up, AT.y + ahead);
            let line = line_of_fire(&cfg.gun, &m, &t, to);
            assert!((line.pts[0].y - (GROUND + guns().1)).abs() < 0.05, "the round starts at the guns' height: {}", line.pts[0].y);
            assert_eq!(line.obstructed(), None, "a target {ahead} m ahead, {up} m up: something stands in the way");
            let end = *line.pts.last().unwrap();
            assert!(end.distance(to) < 0.3, "a target {ahead} m ahead, {up} m up: the round ends {} m from it", end.distance(to));
        }
    }
}

#[test]
fn the_drawn_barrel_follows_a_target_on_the_ground_from_some_28_metres_on() {
    // Arrange
    let cfg = shipped();
    let m = map(&cfg);
    let t = mech(&cfg, &m);
    let low = -cfg.tank_model.depress_deg;
    // Act, Assert: at 30 m the round leaves no steeper than the barrel lowers; at 25 m it does (the round still lands:
    // the test above), and for a tank's muzzle the same line is crossed between 15 and 20 m
    assert!(leaves_deg(&cfg, &m, &t, 30.0, 0.0) >= low, "at 30 m: {}", leaves_deg(&cfg, &m, &t, 30.0, 0.0));
    assert!(leaves_deg(&cfg, &m, &t, 25.0, 0.0) < low, "at 25 m: {}", leaves_deg(&cfg, &m, &t, 25.0, 0.0));
    let mut tank = t.clone();
    tank.lift_m = 0.0;
    assert!(leaves_deg(&cfg, &m, &tank, 20.0, 0.0) >= low && leaves_deg(&cfg, &m, &tank, 15.0, 0.0) < low);
}

#[test]
fn the_datas_measures_of_the_guns_are_where_the_model_has_them() {
    // Arrange: the mech's model as the game reads it, and hull.mech's two measures
    let cfg = shipped();
    let model = cfg.tank_model.models.get("mech").expect("[tank_model] models: mech");
    let (arm_x, gun_h) = guns();
    // Act, Assert: each arm's gun (its pivot's node) that far off the middle on its own side and that high over the
    // feet (the model stands on y 0); a model redrawn with its guns elsewhere is told here
    for (node, side) in [("GUN.L", 1.0), ("GUN.R", -1.0)] {
        let at = node_at(model, node);
        assert!((at.x - side * arm_x).abs() < NEAR_M, "{node} is {} m off the middle, the data's arm_x_m says {arm_x}", at.x);
        assert!((at.y - gun_h).abs() < NEAR_M, "{node} is {} m over the feet, the data's gun_h_m says {gun_h}", at.y);
    }
}
