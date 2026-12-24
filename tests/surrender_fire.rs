//! A man of ours who has surrendered fires no more (the coordinator, 2026-12-24: «un nostro uomo arreso che spara ancora
//! è un difetto vero»): the battle gives him no shot, and a round he fired just before putting his hands up, held for his
//! fire clip that will never play, is drawn at once, not seconds later out of his raised hands.

use std::path::PathBuf;

use bevy::prelude::*;
use rustline::{
    config::GameConfig,
    presentation::soldier_model::shot_due,
    systems::{
        combat::{Battle, Rules},
        infantry::{Infantry, Side, Soldier, Squad},
        pathing::NavGrid,
        tank::{Ground, Tank},
    },
};

const DT: f32 = 1.0 / 60.0;
const FOE: Vec2 = Vec2::new(100.0, 100.0);

fn shipped() -> GameConfig {
    GameConfig::load(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("config/game.toml")).expect("config/game.toml loads")
}

struct Flat;
impl Ground for Flat {
    fn sample(&self, x: f32, z: f32) -> Option<(f32, f32)> {
        ((0.0..200.0).contains(&x) && (0.0..200.0).contains(&z)).then_some((1.0, 0.0))
    }
}

/// A raider in the open `d` metres from one of ours of role `id`, who has surrendered (`yielded`) or not, `secs` of
/// battle: the raider's health left.
fn fight(cfg: &GameConfig, id: &str, d: f32, yielded: bool, secs: f32) -> f32 {
    let r = Rules { combat: &cfg.combat, enemy: &cfg.enemy, ai: &cfg.ai, inf: &cfg.infantry, roles: &cfg.role, pc: &cfg.pathing, tank: &cfg.tank };
    let role = cfg.role.iter().position(|x| x.id == id).unwrap_or_else(|| panic!("the role {id}"));
    let mut foe = Soldier::new(0, FOE, 1.0, 0.0, cfg.enemy.hp);
    foe.cool = 1e9;
    let mut ours = Soldier::new(role, FOE + Vec2::new(0.0, d), 1.0, std::f32::consts::PI, 1e6);
    ours.yielded = yielded;
    let mut inf = Infantry {
        squads: vec![Squad::new(Side::Player, vec![ours]), Squad::new(Side::Raider, vec![foe])],
        nav: NavGrid::flat(200, 1.0),
        selected: None,
        links: Default::default(),
    };
    let mut b = Battle::new(&cfg.combat, 7);
    b.add_band(&cfg.ai, 1, 1, 2, vec![FOE]);
    let mut tank = Tank::spawn(&cfg.tank, &Flat, 200.0).expect("the tank on flat ground");
    tank.pos = Vec2::new(195.0, 5.0);
    for _ in 0..(secs / DT) as usize {
        b.step(&r, &mut inf, &tank, None, DT);
    }
    inf.squads[1].soldiers[0].hp
}

#[test]
fn a_man_of_ours_who_surrendered_gives_no_shot_to_a_raider_beside_him() {
    // Arrange
    let cfg = shipped();
    // Act / Assert: each, free, hurts the raider at 15 m within 20 s (the railgun: one round in 4.5 s); with his hands up, never
    for id in ["rifle", "mg", "exo", "cloak"] {
        let free = fight(&cfg, id, 15.0, false, 20.0);
        let up = fight(&cfg, id, 15.0, true, 20.0);
        assert!(free < cfg.enemy.hp, "{id}, free, never hit the raider");
        assert_eq!(up, cfg.enemy.hp, "{id} fired with his hands up");
    }
}

#[test]
fn a_round_held_for_his_fire_clip_shows_at_once_when_he_has_surrendered() {
    // Arrange: a round fired at 10.0 s, held 0.4 s at most for the pose (`shot_hold_s`), no fire frame come
    let (since, hold) = (10.0, 0.4);
    // Act / Assert: still his, it waits; once his hands are up, out at once; with no model, out at once; at its frame, out
    assert!(!shot_due(true, None, since, since + 0.1, hold, false));
    assert!(shot_due(true, None, since, since + 0.1, hold, true));
    assert!(shot_due(false, None, since, since, hold, false));
    assert!(shot_due(true, Some(since + 0.05), since, since + 0.1, hold, false));
}
