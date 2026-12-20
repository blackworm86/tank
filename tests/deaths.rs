//! How the dead die and go (the director, 2026-12-20): «i cadaveri devono sparire dopo un po'» and «mancano
//! animazioni di morte dovute a esplosioni [...] o da schiacciamento». The battle says how each man fell
//! ([`Fell`]); a body lies `corpse_stay_s`, then sinks `corpse_sink_m` over `corpse_sink_s` and is drawn no more
//! ([`corpse_sink`]); the picture of a death follows how he fell ([`DeathLook`]).

use std::path::PathBuf;

use bevy::prelude::*;
use rustline::{
    config::GameConfig,
    presentation::{soldier_model::DeathLook, squad_view::corpse_sink},
    systems::{
        combat::{Battle, Rules},
        infantry::{Fell, Infantry, Side, Soldier, Squad},
        pathing::NavGrid,
        tank::{Ground, Tank},
    },
};

const DT: f32 = 1.0 / 60.0;
/// Where the raider stands, in the middle of the flat grid.
const AT: Vec2 = Vec2::new(100.0, 100.0);

fn shipped_config() -> GameConfig {
    GameConfig::load(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("config/game.toml")).expect("config/game.toml loads")
}

/// Flat ground 200 m square.
struct Flat;
impl Ground for Flat {
    fn sample(&self, x: f32, z: f32) -> Option<(f32, f32)> {
        ((0.0..200.0).contains(&x) && (0.0..200.0).contains(&z)).then_some((1.0, 0.0))
    }
}

fn rules(cfg: &GameConfig) -> Rules<'_> {
    Rules { combat: &cfg.combat, enemy: &cfg.enemy, ai: &cfg.ai, inf: &cfg.infantry, roles: &cfg.role, pc: &cfg.pathing, tank: &cfg.tank }
}

/// One raider of role `r_rabble` at [`AT`], alone on the field.
fn one_raider(cfg: &GameConfig) -> Infantry {
    let role = cfg.role.iter().position(|r| r.id == "r_rabble").expect("the rabble's role");
    let man = Soldier::new(role, AT, 1.0, 0.0, cfg.enemy.hp);
    Infantry { squads: vec![Squad::new(Side::Raider, vec![man])], nav: NavGrid::flat(200, 1.0), selected: None, links: Default::default() }
}

#[test]
fn a_body_lies_then_sinks_and_is_drawn_no_more() {
    // Arrange
    let cfg = shipped_config();
    let c = &cfg.infantry;
    assert!(c.corpse_stay_s > 0.0 && c.corpse_sink_s > 0.0 && c.corpse_sink_m > 0.0, "the corpse's times and depth in the data");
    // Act
    let lying = corpse_sink(c, c.corpse_stay_s * 0.5);
    let half = corpse_sink(c, c.corpse_stay_s + c.corpse_sink_s * 0.5);
    let gone = corpse_sink(c, c.corpse_stay_s + c.corpse_sink_s + DT);
    // Assert
    assert_eq!(lying, Some(0.0), "a body sunk before corpse_stay_s");
    let half = half.expect("a body gone halfway down");
    assert!((half - c.corpse_sink_m * 0.5).abs() < 1e-3, "halfway down: {half} m");
    assert_eq!(gone, None, "a body still drawn past its sinking");
}

#[test]
fn a_dead_mans_time_on_the_ground_runs_and_a_living_mans_stays_nought() {
    // Arrange
    let cfg = shipped_config();
    let mut inf = one_raider(&cfg);
    let role = inf.squads[0].soldiers[0].role;
    inf.squads[0].soldiers.push(Soldier::new(role, AT + Vec2::X * 5.0, 1.0, 0.0, cfg.enemy.hp));
    inf.squads[0].soldiers[0].hp = 0.0;
    // Act: two seconds
    for _ in 0..120 {
        inf.walk_all(&cfg.infantry, &cfg.role, &cfg.pathing, |_| 1.0, DT);
    }
    // Assert
    let (dead, alive) = (&inf.squads[0].soldiers[0], &inf.squads[0].soldiers[1]);
    assert!((dead.dead_s - 2.0).abs() < 0.05, "the dead man's time on the ground: {} s", dead.dead_s);
    assert_eq!(alive.dead_s, 0.0, "the living man's time on the ground");
}

#[test]
fn a_raider_run_over_by_the_tank_falls_crushed() {
    // Arrange
    let cfg = shipped_config();
    let mut inf = one_raider(&cfg);
    let mut tank = Tank::spawn(&cfg.tank, &Flat, 200.0).expect("the tank on flat ground");
    tank.pos = AT;
    tank.speed = cfg.combat.crush_speed + 1.0;
    let mut b = Battle::new(&cfg.combat, 7);
    // Act
    b.step(&rules(&cfg), &mut inf, &tank, None, DT);
    // Assert
    let man = &inf.squads[0].soldiers[0];
    assert!(!man.alive(), "the raider under the hull lives");
    assert_eq!(man.fell, Fell::Crushed);
    assert_eq!(DeathLook::of(man.fell, cfg.soldier_model.blown_share), DeathLook::Crushed);
}

#[test]
fn a_blast_on_a_man_tears_him_apart_and_one_at_its_edge_leaves_him_burnt() {
    // Arrange
    let cfg = shipped_config();
    let tank_pos = Vec2::new(5.0, 5.0);
    let chest = Vec3::new(AT.x, 1.0 + 0.9, AT.y);
    let hp = cfg.enemy.hp;
    let share = cfg.soldier_model.blown_share;
    let r = 3.0;
    // Act: a blast square on him, many times his integrity; one half its radius off that just kills him
    let mut close = one_raider(&cfg);
    Battle::new(&cfg.combat, 7).blast(&cfg.ai, &mut close, chest, r, hp * share * 4.0, tank_pos);
    let mut edge = one_raider(&cfg);
    Battle::new(&cfg.combat, 7).blast(&cfg.ai, &mut edge, chest + Vec3::X * (r * 0.5), r, hp * 2.05, tank_pos);
    // Assert
    let (c, e) = (&close.squads[0].soldiers[0], &edge.squads[0].soldiers[0]);
    assert!(!c.alive() && !e.alive(), "the blasts left a man alive");
    assert_eq!(DeathLook::of(c.fell, share), DeathLook::Torn, "square on him: {:?}", c.fell);
    assert_eq!(DeathLook::of(e.fell, share), DeathLook::Burnt, "half its radius off: {:?}", e.fell);
}

#[test]
fn a_shot_man_falls_with_his_death_clip_and_fire_burns_him_black() {
    // Arrange
    let share = shipped_config().soldier_model.blown_share;
    // Act / Assert
    assert_eq!(DeathLook::of(Fell::Shot, share), DeathLook::Fall);
    assert_eq!(DeathLook::of(Fell::Burnt, share), DeathLook::Burnt);
}
