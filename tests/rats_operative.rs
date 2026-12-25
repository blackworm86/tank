//! The Desert Rats' hostile covert operative (design/ratti-nuove-unita.md §2; the coordinator, 2026-12-24: «deve restare
//! leale: avviso alla radio, un segno quando spara, si vede da vicino», «un colpo solo non deve togliere più di circa un
//! quarto della vita di un carro sano»): whom of ours sees him and fires at him, what his railgun does to the player's
//! hulls, and his shots told once each. On the shipped values.

use std::path::PathBuf;

use bevy::prelude::*;
use rustline::{
    campaign::rats_men::{RatsMan, shot},
    config::GameConfig,
    content::data::load,
    presentation::interface::{fog_cfg, fog_eyes},
    systems::{
        combat::{Battle, Rules, own_face},
        fog::FogCfg,
        hull,
        infantry::{Infantry, Posture, Side, Soldier, Squad},
        jobs::Power,
        pathing::NavGrid,
        shield::Dome,
        tank::{Ground, Tank},
    },
};

const DT: f32 = 1.0 / 60.0;
/// How far off our tank he fires in these fights, metres: within what a raider afoot sees (`ai.ai_sight`).
const AWAY_M: f32 = 26.0;

fn config() -> GameConfig {
    GameConfig::load(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("config/game.toml")).expect("config/game.toml loads")
}

fn rules(cfg: &GameConfig) -> Rules<'_> {
    Rules { combat: &cfg.combat, enemy: &cfg.enemy, ai: &cfg.ai, inf: &cfg.infantry, roles: &cfg.role, pc: &cfg.pathing, tank: &cfg.tank }
}

struct Flat;
impl Ground for Flat {
    fn sample(&self, x: f32, z: f32) -> Option<(f32, f32)> {
        ((0.0..200.0).contains(&x) && (0.0..200.0).contains(&z)).then_some((1.0, 0.0))
    }
}

/// A man of ours `who` at (100, 100) and the operative `d` metres north of him, facing each other on flat ground; our
/// tank far off, out of the fight.
fn duel(cfg: &GameConfig, who: &str, d: f32) -> (Infantry, Battle, Tank) {
    let role = |id: &str| cfg.role.iter().position(|r| r.id == id).expect("the role");
    let ours = Soldier::new(role(who), Vec2::new(100.0, 100.0), 1.0, 0.0, 1e6);
    let him = Soldier::new(role("cloak"), Vec2::new(100.0, 100.0 + d), 1.0, std::f32::consts::PI, 1e6);
    let inf = Infantry { squads: vec![Squad::new(Side::Player, vec![ours]), Squad::new(Side::Raider, vec![him])], nav: NavGrid::flat(200, 1.0), selected: None, links: Default::default() };
    let mut b = Battle::new(&cfg.combat, 7);
    b.add_band(&cfg.ai, 1, 1, 2, vec![Vec2::new(100.0, 100.0 + d)]);
    b.tank_hp = 0.0;
    let mut tank = Tank::spawn(&cfg.tank, &Flat, 200.0).expect("the tank on flat ground");
    tank.pos = Vec2::new(20.0, 20.0);
    (inf, b, tank)
}

/// Whether our man fires within `secs` with the operative holding his fire (`still`) or not.
fn ours_fires(cfg: &GameConfig, who: &str, d: f32, still: bool, secs: f32) -> bool {
    let (mut inf, mut b, tank) = duel(cfg, who, d);
    b.raiders_still = still;
    let r = rules(cfg);
    let mut t = 0.0;
    while t < secs {
        b.step(&r, &mut inf, &tank, None, DT);
        if b.fired_ago(0, 0).is_finite() {
            return true;
        }
        t += DT;
    }
    false
}

#[test]
fn nobody_of_ours_fires_at_him_in_his_camouflage_but_close_by_and_all_do_once_he_has_fired() {
    // Arrange: in our rifleman's reach (22 m), past and within the share of his sight a hidden man is seen at
    let cfg = config();
    let near = cfg.ai.sight_m * cfg.ai.perception.hide_see_k;
    let (far, close) = (20.0, near - 2.0);
    assert!(far > near + 2.0 && close > 3.0, "sight {} m, hidden {near} m", cfg.ai.sight_m);

    // Act, assert
    assert!(!ours_fires(&cfg, "rifle", far, true, 5.0), "unseen at {far} m");
    assert!(ours_fires(&cfg, "rifle", close, true, 5.0), "seen at {close} m");
    assert!(ours_fires(&cfg, "rifle", far, false, 12.0), "seen once he has fired");
    // a scout's eyes are better at it
    let scout = cfg.ai.sight_m * cfg.ai.perception.hide_see_scout_k;
    assert!(scout > near, "{scout} m for a scout");
    let (inf, mut b, tank) = duel(&cfg, "scout", (near + scout) * 0.5);
    let mut inf = inf;
    b.raiders_still = true;
    b.step(&rules(&cfg), &mut inf, &tank, None, DT);
    assert!(b.cloaked.contains_key(&(1, 0)) && !b.veiled.contains(&(1, 0)), "in his camouflage, and the scout sees him");
}

#[test]
fn the_players_order_does_not_find_him_unseen() {
    // Arrange: told to fire on him, 20 m off
    let cfg = config();
    let (mut inf, mut b, tank) = duel(&cfg, "rifle", 20.0);
    b.raiders_still = true;
    inf.squads[0].posture = Posture::Free;
    inf.squads[0].task = rustline::systems::orders::Task::Attack { foe: (1, 0) };
    // Act
    for _ in 0..300 {
        b.step(&rules(&cfg), &mut inf, &tank, None, DT);
    }
    // Assert
    assert!(!b.fired_ago(0, 0).is_finite());
}

/// Whether, both in their camouflage `d` metres apart, ours (`ours`) or theirs fires within ten seconds, the other
/// holding his fire; our eyes as the game's fog gives them (`fc`), our man at level 1 or, with his `thermal` sight, 3.
fn first_shot(cfg: &GameConfig, fc: &FogCfg, d: f32, ours: bool, thermal: bool) -> bool {
    let (mut inf, mut b, tank) = duel(cfg, "cloak", d);
    let job = &mut inf.squads[0].soldiers[0].job;
    (job.gated, job.open) = (true, if thermal { Power::Thermal.bit() } else { 0 });
    if ours {
        b.raiders_still = true;
    } else {
        inf.squads[0].posture = Posture::Hold;
    }
    let who = if ours { (0, 0) } else { (1, 0) };
    for _ in 0..600 {
        b.eyes = fog_eyes(cfg, fc, &inf, None, &[]);
        b.step(&rules(cfg), &mut inf, &tank, None, DT);
        if b.fired_ago(who.0, who.1).is_finite() {
            return true;
        }
    }
    false
}

#[test]
fn of_two_operatives_in_their_camouflage_ours_sees_theirs_first() {
    // Arrange
    let cfg = config();
    let fc = fog_cfg(&load(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("data")).expect("data/ loads").0, None, None);
    // Act: the farthest each finds the other, on open ground
    let far = |ours: bool, thermal: bool| (2..=70).rev().map(|d| d as f32).find(|&d| first_shot(&cfg, &fc, d, ours, thermal)).unwrap_or(0.0);
    let (ours, thermal, theirs) = (far(true, false), far(true, true), far(false, false));
    println!("OPERATIVI mimetizzati: il nostro spara al loro da {ours} m (col visore termico {thermal} m), il loro al nostro da {theirs} m");
    // Assert: ours has a scout's eyes, farther with the thermal sight; theirs a raider's
    assert!(thermal > ours && ours > theirs && theirs > 0.0, "ours from {ours} and {thermal} m, theirs from {theirs} m");
}

#[test]
fn a_railgun_shot_takes_a_quarter_of_a_healthy_tank_at_most_on_each_of_the_players_hulls() {
    let content = load(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("data")).expect("data/ loads").0;
    // (ours, then the Rats' three when the player drives them)
    for id in ["light", "mbt", "apc", "mech", "hovertank", "carro_modulare"] {
        let mut cfg = config();
        hull::apply(&mut cfg, &content, id).expect("the hull");
        for (face, heading) in [(0, 0.0), (1, std::f32::consts::FRAC_PI_2), (2, std::f32::consts::PI)] {
            // Arrange: the operative north of our tank, which shows him this face
            let (mut inf, mut b, mut tank) = duel(&cfg, "rifle", 20.0 + AWAY_M);
            inf.squads[0].soldiers[0].hp = 0.0;
            (tank.pos, tank.heading, tank.turret_yaw) = (Vec2::new(100.0, 120.0), heading, heading);
            let him = inf.squads[1].soldiers[0].pos;
            assert_eq!(own_face(&cfg.combat, tank.pos, tank.heading, him), face);
            b.tank_hp = b.tank_max;
            // Act: his shots for two minutes, the tank mended after each
            let (mut worst, mut hits) = (0.0_f32, 0);
            let r = rules(&cfg);
            for _ in 0..60 * 120 {
                inf.squads[1].soldiers[0].heading = std::f32::consts::PI;
                b.step(&r, &mut inf, &tank, None, DT);
                let lost = (b.tank_max - b.tank_hp) / b.tank_max;
                if lost > 0.0 {
                    hits += 1;
                    worst = worst.max(lost);
                    b.tank_hp = b.tank_max;
                }
            }
            println!("RAILGUN {id}, faccia {face}: {hits} colpi a segno, il peggiore {:.0} su {:.0} ({:.1}%)", worst * b.tank_max, b.tank_max, worst * 100.0);
            // Assert: it bites, on the thickest front too (which lets 40% through), and never past a quarter
            assert!(hits > 3, "{id}, face {face}: {hits} hits");
            assert!(worst > 0.05 && worst <= 0.25 + 1e-4, "{id}, face {face}: {:.1}% of the tank in a shot", worst * 100.0);
        }
    }
}

#[test]
fn his_railgun_stops_on_a_pulse_shield_over_our_tank() {
    // Arrange: a dome over our tank
    let cfg = config();
    let (mut inf, mut b, mut tank) = duel(&cfg, "rifle", 20.0 + AWAY_M);
    inf.squads[0].soldiers[0].hp = 0.0;
    (tank.pos, tank.heading) = (Vec2::new(100.0, 120.0), 0.0);
    b.tank_hp = b.tank_max;
    // Act
    for _ in 0..60 * 40 {
        b.dome = Some(Dome { at: Vec3::new(100.0, 1.0, 120.0), r: 8.0 });
        b.step(&rules(&cfg), &mut inf, &tank, None, DT);
    }
    // Assert
    assert!(b.dome_hits > 1, "{} rounds on the dome", b.dome_hits);
    assert_eq!(b.tank_hp, b.tank_max);
}

#[test]
fn each_shot_of_his_is_told_once() {
    let mut man = RatsMan { squad: 1, kind: "cloak", next: 0.0, shot: None };
    assert_eq!(shot(&man, 30.0, f32::INFINITY), None, "he has not fired");
    let t = shot(&man, 30.0, 0.5).expect("his first");
    assert_eq!(t, 29.5);
    man.shot = Some((Vec2::ZERO, t));
    assert_eq!(shot(&man, 31.0, 1.5), None, "told already");
    assert!(shot(&man, 34.6, 0.1).is_some(), "the next");
}
