//! P2 on real maps (production/porting-plan.md): the tank spawns on dry ground, drives and turns over the generated
//! relief without getting wedged for good, and its shells fly, land and dig the voxels. Fixed seeds, fixed step.

use std::path::PathBuf;

use bevy::prelude::*;
use rustline::{
    config::GameConfig,
    systems::{
        gunnery::{Flight, Gun, Sight, explode},
        tank::{DriveInput, Tank},
    },
    world::{VoxelMap, generate_map},
};

const DT: f32 = 1.0 / 60.0;

fn shipped_config() -> GameConfig {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("config/game.toml");
    GameConfig::load(&path).expect("config/game.toml loads")
}

fn map(cfg: &GameConfig, seed: u32) -> VoxelMap {
    generate_map(cfg, seed).expect("the map generates")
}

#[test]
fn the_tank_drives_over_generated_maps_and_keeps_moving() {
    let cfg = shipped_config();
    for seed in [7, 1955, 424_242] {
        let m = map(&cfg, seed);
        let mut t = Tank::spawn(&cfg.tank, &m, m.side_m()).expect("a dry spot near the middle");
        let water = m.ground_at(t.pos.x, t.pos.y).unwrap().water_m;
        assert!(water <= cfg.tank.ford_depth_m, "seed {seed}: spawned dry");
        let start = t.pos;
        let mut travelled = 0.0;
        // 30 s of a simple driver: full speed ahead with a turn every 4 s; when the hull has been stopped for 1 s
        // (a river bank, a cliff), it backs off turning for 1.5 s, as a player would. Driving blindly into a river is
        // refused, as in the JS: a hull whose bow touches deep water can neither go on nor swing its bow deeper.
        // Since S1 (design/montagna.md) a slope over 60 % stops the hull, so after backing off the driver swings its bow
        // away for a further second in place, as a player turns from a bank, before it drives on.
        let (mut stopped_s, mut backing_s, mut pivot_s) = (0.0, 0.0, 0.0);
        for step in 0..(30.0 / DT) as usize {
            let turn = if (step / 240) % 2 == 0 { 0.0 } else if (step / 480) % 2 == 0 { 1.0 } else { -1.0 };
            let input = if backing_s > 0.0 {
                backing_s -= DT;
                if backing_s <= 0.0 {
                    pivot_s = 1.0;
                }
                DriveInput { fwd: -1.0, turn: 1.0, fast: true }
            } else if pivot_s > 0.0 {
                pivot_s -= DT;
                DriveInput { fwd: 0.0, turn: 1.0, fast: true }
            } else {
                DriveInput { fwd: 1.0, turn, fast: true }
            };
            let before = t.pos;
            t.drive(&cfg.tank, &m, input, DT);
            stopped_s = if input.fwd > 0.0 && t.pos.distance(before) < 0.01 { stopped_s + DT } else { 0.0 };
            // Sooner than the unstick search (0.8 s), or it keeps nudging the hull along the obstacle instead.
            if stopped_s > 0.5 {
                stopped_s = 0.0;
                backing_s = 1.5;
            }
            travelled += t.pos.distance(before);
            assert!(t.pos.is_finite() && t.vy.is_finite(), "seed {seed}: the pose stays a number");
            let s = m.ground_at(t.pos.x, t.pos.y).expect("on the map");
            let (g, w) = (s.ground_m, s.water_m);
            assert!(w < cfg.tank.deep_water_m, "seed {seed}: never in deep water");
            assert!((t.y - g).abs() < cfg.tank.reach_up_m, "seed {seed}: rides on the ground");
        }
        println!("seed {seed}: travelled {travelled:.1} m, {:.1} m from the start, {} unsticks", t.pos.distance(start), t.unsticks);
        assert!(travelled > 60.0, "seed {seed}: it kept moving ({travelled:.1} m in 30 s)");
    }
}

#[test]
fn a_shell_lands_on_a_generated_map_and_digs_it() {
    let cfg = shipped_config();
    let mut m = map(&cfg, 1955);
    let mut t = Tank::spawn(&cfg.tank, &m, m.side_m()).expect("spawned");
    let mut gun = Gun::new(&cfg.gun, &cfg.shell, 3);
    let mut sight = Sight::default();
    let a = t.heading;
    let target = t.pos + Vec2::new(a.sin(), a.cos()) * 25.0;
    let mouse = Some(Vec3::new(target.x, m.height_at(target.x, target.y), target.y));
    for _ in 0..120 {
        t.aim_turret(&cfg.tank, mouse, DT);
        gun.tick(&cfg.gun, &cfg.tank, &t, DT);
        gun.sight(&cfg.gun, &m, &t, mouse, DT, &mut sight);
    }
    let aim = sight.aim.expect("an aim point");
    assert!(t.aligned, "the turret came round in 2 s");
    // Where the line of fire says the round meets the ground: the first obstacle, or the aim point.
    let expected = sight.line.obstructed().map_or(aim.p, |b| sight.line.pts[b]);
    gun.spread = 0.0;
    let mut shell = gun.try_fire(&cfg.gun, &m, &t, &aim).expect("loaded");
    let hit = (0..600).find_map(|_| match shell.fly(&cfg.gun, &m, DT) {
        Flight::Hit(p) => Some(p),
        _ => None,
    });
    let at = hit.expect("the shell lands within 10 s");
    let step = (cfg.gun.line_points as f32).recip() * (aim.p - sight.line.pts[0]).length();
    assert!(at.distance(expected) < step + 0.5, "it lands where the line of fire says: {at:?} against {expected:?}");
    let before = m.world.bricks_in_use();
    let out = explode(&mut m, &cfg.damage, &cfg.gun, &cfg.shell[shell.kind], at, shell.vel, 25.0, &mut Vec::new());
    m.world.commit(cfg.world.skip_boxes_per_commit);
    m.world.flush_skip();
    assert!(out.gone > 0, "it dug something");
    assert_eq!(out.refused, 0, "the brick store had room");
    assert!(!m.world.take_changed().is_empty(), "the changed cells wait for the GPU");
    println!("landed {:.1} m from where the line said, {} voxels gone, bricks {before} -> {}", at.distance(expected), out.gone, m.world.bricks_in_use());
}

