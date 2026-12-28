//! A squad that cannot hold falls back on the tank by itself (js/tactics.js `squadSense` @35266ce, its first half):
//! in a fight, on its own, when few of it are left and hurt or the raiders round it are too many, "Non reggiamo!
//! Ripieghiamo sul carro!". On a flat grid; the tank at the middle, the squad 40 m off.

use std::{collections::HashMap, path::PathBuf};

use bevy::prelude::*;
use rustline::{
    config::GameConfig,
    systems::{
        combat::Rules,
        infantry::{Infantry, Side, Soldier, Squad},
        orders::{self, Command, Field, Solo, Task},
        pathing::NavGrid,
    },
};

const TANK: Vec2 = Vec2::new(100.0, 100.0);
const SQUAD: Vec2 = Vec2::new(140.0, 100.0);
const SENSE_S: f32 = 20.0;

fn shipped_config() -> GameConfig {
    GameConfig::load(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("config/game.toml")).expect("config/game.toml loads")
}

fn rules(cfg: &GameConfig) -> Rules<'_> {
    Rules { combat: &cfg.combat, enemy: &cfg.enemy, ai: &cfg.ai, inf: &cfg.infantry, roles: &cfg.role, pc: &cfg.pathing, tank: &cfg.tank }
}

/// Our squad of four at `at`, and `raiders` raiders 10 m beyond it.
fn setup(cfg: &GameConfig, at: Vec2, raiders: usize) -> Infantry {
    setup_off(cfg, at, raiders, 10.0)
}

/// The same, the raiders `off` metres beyond it.
fn setup_off(cfg: &GameConfig, at: Vec2, raiders: usize, off: f32) -> Infantry {
    let hp = cfg.infantry.hp;
    let ours = Squad::new(Side::Player, (0..4).map(|i| Soldier::new(0, at + Vec2::new(0.0, i as f32 * 1.5), 1.0, 0.0, hp)).collect());
    let band = Squad::new(Side::Raider, (0..raiders).map(|i| Soldier::new(0, at + Vec2::new(off, i as f32), 1.0, 0.0, hp)).collect());
    Infantry { squads: vec![ours, band], nav: NavGrid::flat(200, 1.0), selected: None, links: Default::default() }
}

/// One sense at `now`, everyone in a fight unless `fighting` says not.
fn sense(cfg: &GameConfig, inf: &mut Infantry, now: f32, sensed: &mut HashMap<usize, f32>, fighting: bool) -> Vec<usize> {
    orders::retreat_sense(inf, &rules(cfg), &[], (TANK, 0.0, cfg.tank.half_length_m), now, SENSE_S, sensed, |_| fighting)
}

#[test]
fn outnumbered_two_and_a_half_to_one_it_falls_back_on_the_tank() {
    // Arrange: four of ours, ten raiders (2.5 each).
    let cfg = shipped_config();
    assert_eq!((cfg.infantry.retreat_alive, cfg.infantry.retreat_odds), (0.5, 2.5), "data tactics.ai_retreat_*");
    let mut inf = setup(&cfg, SQUAD, 10);
    // Act
    let sent = sense(&cfg, &mut inf, 30.0, &mut HashMap::new(), true);
    // Assert: sent back, to the tank's far side, walking there.
    assert_eq!(sent, vec![0]);
    assert_eq!(inf.squads[0].task, Task::Retreat);
    assert!(inf.squads[0].soldiers.iter().any(|m| m.moving()));
}

#[test]
fn nine_raiders_to_four_are_not_enough_and_nothing_near_is_nothing() {
    // Arrange
    let cfg = shipped_config();
    for raiders in [9, 0] {
        let mut inf = setup(&cfg, SQUAD, raiders);
        // Act
        let sent = sense(&cfg, &mut inf, 30.0, &mut HashMap::new(), true);
        // Assert
        assert!(sent.is_empty(), "{raiders} raiders");
        assert_eq!(inf.squads[0].task, Task::Free);
    }
    // and ten raiders 35 m off do not count (js: within 30 m)
    let mut inf = setup_off(&cfg, SQUAD, 10, 35.0);
    assert!(sense(&cfg, &mut inf, 30.0, &mut HashMap::new(), true).is_empty());
}

#[test]
fn half_of_it_left_and_hurt_it_falls_back_but_not_half_left_and_whole() {
    // Arrange: two of the four dead, the two left at 0.5 of their life; then the two left whole.
    let cfg = shipped_config();
    for (life, back) in [(0.5, true), (1.0, false)] {
        let mut inf = setup(&cfg, SQUAD, 0);
        for (i, m) in inf.squads[0].soldiers.iter_mut().enumerate() {
            m.hp = if i < 2 { 0.0 } else { m.max_hp * life };
        }
        // Act
        let sent = sense(&cfg, &mut inf, 30.0, &mut HashMap::new(), true);
        // Assert
        assert_eq!(!sent.is_empty(), back, "the two left at {life}");
    }
}

#[test]
fn not_out_of_a_fight_not_beside_the_tank_and_not_twice_within_its_sense_time() {
    // Arrange
    let cfg = shipped_config();
    // Act and assert: not in a fight.
    let mut inf = setup(&cfg, SQUAD, 10);
    assert!(sense(&cfg, &mut inf, 30.0, &mut HashMap::new(), false).is_empty());
    // already within 8 m of the tank's hull
    let mut inf = setup(&cfg, TANK + Vec2::X * (cfg.tank.half_length_m + 6.0), 10);
    assert!(sense(&cfg, &mut inf, 30.0, &mut HashMap::new(), true).is_empty());
    // sent back, then put on its own again: not again before 20 s, again after
    let mut inf = setup(&cfg, SQUAD, 10);
    let mut sensed = HashMap::new();
    assert_eq!(sense(&cfg, &mut inf, 30.0, &mut sensed, true), vec![0]);
    let fresh = setup(&cfg, SQUAD, 10);
    inf.squads[0] = fresh.squads[0].clone();
    assert!(sense(&cfg, &mut inf, 30.0 + SENSE_S - 1.0, &mut sensed, true).is_empty());
    assert_eq!(sense(&cfg, &mut inf, 30.0 + SENSE_S, &mut sensed, true), vec![0]);
}

#[test]
fn a_man_on_the_players_order_stays_on_it_when_his_squad_falls_back_by_itself() {
    // Arrange: four of ours, ten raiders; the first man on his way to lay a charge
    let cfg = shipped_config();
    let mut inf = setup(&cfg, SQUAD, 10);
    let at = inf.squads[0].soldiers[0].pos + Vec2::new(6.0, 0.0);
    let own = Solo::Charge { at };
    {
        let Infantry { squads, nav, .. } = &mut inf;
        let m = &mut squads[0].soldiers[0];
        m.solo = Some(own);
        m.go_to(nav, &cfg.pathing, at);
    }
    let to = inf.squads[0].soldiers[0].dest;
    // Act
    let sent = sense(&cfg, &mut inf, 30.0, &mut HashMap::new(), true);
    // Assert: the others go, he does not
    assert_eq!((sent, inf.squads[0].task), (vec![0], Task::Retreat));
    let m = &inf.squads[0].soldiers[0];
    assert_eq!((m.solo, m.dest), (Some(own), to));
    assert!(inf.squads[0].soldiers[1..].iter().any(|m| m.moving()));
    // the player's own order to the squad is his too
    orders::give(&mut inf, 0, Command::Retreat, &rules(&cfg), &mut Field::tank(Some((TANK, 0.0, cfg.tank.half_length_m))));
    assert_eq!(inf.squads[0].soldiers[0].solo, None);
}
