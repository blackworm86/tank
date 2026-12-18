//! Our side fires by itself at the enemy only, never at the map's obstacles (the director's report of 6 December
//! 2026: three of our men firing at a cheval-de-frise; "i target sono sempre i nemici"). The bodies the men, the coax
//! and the transports' guns pick from are the Horde's vehicles (src/systems/hittable.rs `targets`).

use std::path::PathBuf;

use bevy::prelude::*;
use rustline::{
    config::GameConfig,
    systems::{
        combat::{Battle, Rules},
        hittable::{Mark, PROP_BASE, targets},
        infantry::{Infantry, Side, Soldier, Squad},
        pathing::NavGrid,
        tank::{Ground, Tank},
    },
};

const DT: f32 = 1.0 / 60.0;

struct Flat;
impl Ground for Flat {
    fn sample(&self, x: f32, z: f32) -> Option<(f32, f32)> {
        ((0.0..200.0).contains(&x) && (0.0..200.0).contains(&z)).then_some((1.0, 0.0))
    }
}

/// A body of id `id` standing 12 m east of our squad: a cheval-de-frise is 1.2 m tall and 1.5 m round.
fn body(id: u32) -> Mark {
    Mark { id, pos: Vec2::new(62.0, 50.0), y: 1.0, rad: 1.5, top: 1.2, aim: 0.6, moving: false, mm: [0.0; 3], yaw: 0.0 }
}

/// Our squad of three, weapons ready, at (50, 50), no raider on the map, the tank far off, the bodies `marks` as
/// `relay` hands them on; `secs` of the fight. Our side's rounds fired.
fn fire_at(marks: &[Mark], secs: f32) -> usize {
    let cfg = GameConfig::load(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("config/game.toml")).expect("config");
    let r = Rules { combat: &cfg.combat, enemy: &cfg.enemy, ai: &cfg.ai, inf: &cfg.infantry, roles: &cfg.role, pc: &cfg.pathing, tank: &cfg.tank };
    let man = |p: Vec2| {
        let mut m = Soldier::new(0, p, 1.0, 0.0, 1e6);
        m.cool = 0.0;
        m
    };
    let mut ours = Squad::new(Side::Player, vec![man(Vec2::new(50.0, 50.0)), man(Vec2::new(50.0, 51.0)), man(Vec2::new(50.0, 49.0))]);
    ours.num = 1;
    let mut inf = Infantry { squads: vec![ours], nav: NavGrid::flat(200, 1.0), selected: None, links: Default::default() };
    let mut b = Battle::new(&cfg.combat, 7);
    let mut tank = Tank::spawn(&cfg.tank, &Flat, 200.0).expect("the tank on flat ground");
    tank.pos = Vec2::new(150.0, 150.0);
    let mut fired = 0;
    for _ in 0..(secs / DT) as usize {
        b.hulls = targets(marks);
        let before = b.tracers.len();
        b.step(&r, &mut inf, &tank, None, DT);
        fired += b.tracers[before.min(b.tracers.len())..].iter().filter(|t| t.side == Side::Player).count();
    }
    fired
}

#[test]
fn a_squad_beside_a_cheval_de_frise_with_no_enemy_fires_no_round() {
    // Arrange / Act: the obstacle 12 m off, in plain sight, 10 s
    let fired = fire_at(&[body(PROP_BASE + 3)], 10.0);
    // Assert
    assert_eq!(fired, 0, "our men fired at an obstacle of the map");
}

#[test]
fn the_same_squad_fires_at_a_horde_vehicle_standing_there() {
    // Arrange / Act: a vehicle of the Horde in the same place (the setup can fire at all)
    let fired = fire_at(&[body(5)], 10.0);
    // Assert
    assert!(fired > 0, "no round at a vehicle in sight");
}
