//! The gunner fires the coax on his own (js/loadout.js `coaxTarget`, `tankSystems` @35266ce): a raider in the open,
//! within the coax's range, at least 3 m off and within `coax_auto_deg` of the gun's line; the one nearest the line
//! first. On a flat grid, the tank at the middle facing +z.

use std::path::PathBuf;

use bevy::prelude::*;
use rustline::{
    config::GameConfig,
    systems::{
        combat::{Battle, Rules},
        infantry::{Infantry, Side, Soldier, Squad},
        pathing::NavGrid,
        tank::{Ground, Tank},
    },
};

const TANK: Vec2 = Vec2::new(100.0, 100.0);

struct Flat;
impl Ground for Flat {
    fn sample(&self, x: f32, z: f32) -> Option<(f32, f32)> {
        ((0.0..200.0).contains(&x) && (0.0..200.0).contains(&z)).then_some((0.0, 0.0))
    }
}

fn shipped_config() -> GameConfig {
    GameConfig::load(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("config/game.toml")).expect("config/game.toml loads")
}

fn rules(cfg: &GameConfig) -> Rules<'_> {
    Rules { combat: &cfg.combat, enemy: &cfg.enemy, ai: &cfg.ai, inf: &cfg.infantry, roles: &cfg.role, pc: &cfg.pathing, tank: &cfg.tank }
}

/// Raiders at these offsets from the tank, metres (x, z).
fn raiders(cfg: &GameConfig, at: &[Vec2]) -> Infantry {
    let band = Squad::new(Side::Raider, at.iter().map(|o| Soldier::new(0, TANK + *o, 0.0, 0.0, cfg.infantry.hp)).collect());
    Infantry { squads: vec![band], nav: NavGrid::flat(200, 1.0), selected: None, links: Default::default() }
}

#[test]
fn the_gunner_picks_the_man_nearest_the_gun_line_within_its_angle_and_range() {
    // Arrange: one man 20 m ahead and 5 m aside (about 14 degrees off: 0.245 x 20 + 20.6 = 25.5), one 22 m ahead
    // square on the line (22): the score is the angle off x 20 plus the distance (js coaxTarget).
    let cfg = shipped_config();
    let tank = Tank::new(&cfg.tank, &Flat, TANK, 0.0);
    let inf = raiders(&cfg, &[Vec2::new(5.0, 20.0), Vec2::new(0.0, 22.0)]);
    let b = Battle::new(&cfg.combat, 3);
    // Act
    let t = b.coax_target(&rules(&cfg), &inf, &tank, cfg.combat.coax_auto_deg).expect("a target");
    // Assert: the one on the line, at his chest.
    assert!((t.x - TANK.x).abs() < 1e-3 && (t.z - (TANK.y + 22.0)).abs() < 1e-3, "{t:?}");
    assert!(t.y > 0.5);
}

#[test]
fn nobody_off_the_line_too_near_or_past_the_range_is_a_target() {
    // Arrange: about 31 degrees off, 2 m off, and past the coax's range, all ahead.
    let cfg = shipped_config();
    let tank = Tank::new(&cfg.tank, &Flat, TANK, 0.0);
    let far = cfg.combat.coax_range_m + 5.0;
    let inf = raiders(&cfg, &[Vec2::new(12.0, 20.0), Vec2::new(0.0, 2.0), Vec2::new(0.0, far)]);
    let b = Battle::new(&cfg.combat, 3);
    // Act
    let t = b.coax_target(&rules(&cfg), &inf, &tank, cfg.combat.coax_auto_deg);
    // Assert
    assert_eq!(t, None, "{} degrees allowed", cfg.combat.coax_auto_deg);
    assert_eq!(cfg.combat.coax_auto_level, 2, "data/base: from level 2 of the Coassiale (js coax_auto_level)");
}
