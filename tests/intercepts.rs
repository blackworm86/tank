//! Step P11 of design/percezione-informazione.md (§8.6, §12): the intercepts. An order or a report the Horde sends by
//! radio, with the tank within `intercept_m` of either end (or one of our scouts within `intercept_scout_m`), reaches
//! our radio with its kind and the wind the band lies in; with the radio upgraded, also its place, off by
//! `intercept_err_m`. An order by runner or by voice is never heard. On a flat grid with the bands set by hand, nobody
//! fires; the shipped values.

use std::path::PathBuf;

use bevy::prelude::*;
use rustline::{
    config::GameConfig,
    systems::{
        ai::{Contact, Why},
        combat::{Battle, Rules},
        command::{Command, Place, PlaceKind, Task},
        infantry::{Infantry, Side, Soldier, Squad},
        pathing::NavGrid,
        tank::{Ground, Tank},
    },
};

const DT: f32 = 1.0 / 60.0;
/// The reserve's place and the band holding the place the report falls beside.
const RESERVE: Vec2 = Vec2::new(120.0, 100.0);
const HELD: Vec2 = Vec2::new(100.0, 100.0);
/// Where the tank stands out of every reach, and our one man when he is no scout.
const FAR: Vec2 = Vec2::new(5.0, 5.0);
const FIRST_THOUGHT: f32 = 0.5;

fn shipped_config() -> GameConfig {
    GameConfig::load(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("config/game.toml")).expect("config/game.toml loads")
}

struct Flat;
impl Ground for Flat {
    fn sample(&self, x: f32, z: f32) -> Option<(f32, f32)> {
        ((0.0..200.0).contains(&x) && (0.0..200.0).contains(&z)).then_some((1.0, 0.0))
    }
}

fn rules(cfg: &GameConfig) -> Rules<'_> {
    Rules { combat: &cfg.combat, enemy: &cfg.enemy, ai: &cfg.ai, inf: &cfg.infantry, roles: &cfg.role, pc: &cfg.pathing, tank: &cfg.tank }
}

fn role(cfg: &GameConfig, id: &str) -> usize {
    cfg.role.iter().position(|r| r.id == id).unwrap_or_else(|| panic!("the role {id} is shipped"))
}

/// Two bands (the held place's of three, the reserve's of two, the reserve with a radio man when `reserve_radio`), the radio post
/// on the reserve's place, a level 2 commander; our one man of trade `ours_role` at `ours`; the tank at `tank_at`.
fn world(cfg: &GameConfig, tank_at: Vec2, ours_role: &str, ours: Vec2, reserve_radio: bool) -> (Infantry, Battle, Tank) {
    let hp = cfg.infantry.hp;
    let man = |p: Vec2, role: usize| {
        let mut m = Soldier::new(role, p, 1.0, 0.0, hp);
        m.cool = 1e9;
        m
    };
    let rifle = role(cfg, &cfg.enemy.role);
    let band = |at: Vec2, n: usize| Squad::new(Side::Raider, (0..n).map(|i| man(at + Vec2::new(i as f32, 0.0), rifle)).collect());
    let inf = Infantry {
        squads: vec![Squad::new(Side::Player, vec![man(ours, role(cfg, ours_role))]), band(HELD, 3), band(RESERVE, 2)],
        nav: NavGrid::flat(200, 1.0),
        selected: None,
        links: Default::default(),
    };
    let mut b = Battle::new(&cfg.combat, 7);
    b.add_band(&cfg.ai, 1, 3, 3, vec![HELD]);
    b.add_band(&cfg.ai, 2, 2, 3, vec![RESERVE]);
    b.bands[0].radio = Some(1);
    b.bands[1].radio = reserve_radio.then_some(1);
    b.cmd_level = 2;
    let places = vec![Place { kind: PlaceKind::Choke, at: HELD, face: 0.0, value: 0.8 }, Place { kind: PlaceKind::Camp, at: RESERVE, face: 0.0, value: 0.5 }];
    b.command = Some(Command { level: 2, places, radio_post: Some(1), start: Vec2::new(5.0, 100.0), exit: Vec2::new(195.0, 100.0), think_t: FIRST_THOUGHT, ..Default::default() });
    let mut tank = Tank::spawn(&cfg.tank, &Flat, 200.0).expect("the tank on flat ground");
    tank.pos = tank_at;
    (inf, b, tank)
}

/// The commander's reserve sent to the held place: tasks set, a report beside it, the fight run past the order.
fn send_the_reserve(cfg: &GameConfig, inf: &mut Infantry, b: &mut Battle, tank: &Tank) {
    let r = rules(cfg);
    for (k, t) in [Task::Hold(0), Task::Reserve(1)].into_iter().enumerate() {
        b.apply_task(&r, inf, k, t);
    }
    b.step(&r, inf, tank, None, DT);
    let t = b.t;
    b.board.push(Contact { at: HELD - Vec2::new(20.0, 0.0), err_m: 5.0, t, seen: true, why: Why::Seen });
    for _ in 0..((FIRST_THOUGHT + cfg.ai.perception.order_s + 0.5) / DT) as usize {
        b.step(&r, inf, tank, None, DT);
    }
}

fn lines(b: &Battle) -> Vec<String> {
    b.radio.iter().filter(|l| l.who == "Radio" && l.text.starts_with("Intercettato")).map(|l| l.text.clone()).collect()
}

#[test]
fn an_order_within_120_m_is_heard_with_its_kind_and_bearing() {
    // Arrange: the tank 60 m south of the reserve's band, which the radio post orders to reinforce
    let cfg = shipped_config();
    let (mut inf, mut b, tank) = world(&cfg, RESERVE - Vec2::new(0.0, 60.0), "rifle", FAR, true);
    // Act
    send_the_reserve(&cfg, &mut inf, &mut b, &tank);
    // Assert: a line with the order's kind and the wind the band lies in, no place
    let heard = lines(&b);
    // the band sent to a fight is a group, and the order names it (design/ia-generale.md §2.8)
    assert!(heard.iter().any(|l| l == "Intercettato: Gruppo Corvo a nord, ordine: rinforzare"), "{heard:?}");
    assert!(b.intercepts.is_empty(), "the base radio gives no place");
}

#[test]
fn beyond_the_reach_nothing_is_heard() {
    // Arrange: the tank 160 m from both ends, our one man no scout
    let cfg = shipped_config();
    let (mut inf, mut b, tank) = world(&cfg, FAR, "rifle", FAR, true);
    // Act
    send_the_reserve(&cfg, &mut inf, &mut b, &tank);
    // Assert: the order was sent (it is on its way or taken) but not a word of it on our radio
    assert!(b.command.as_ref().is_some_and(|c| c.tasks[1] == Some(Task::Reinforce(0))), "the order went");
    assert!(lines(&b).is_empty(), "{:?}", lines(&b));
}

#[test]
fn the_upgraded_radio_gives_the_place_within_10_m() {
    // Arrange: the radio upgraded
    let cfg = shipped_config();
    let (mut inf, mut b, tank) = world(&cfg, RESERVE - Vec2::new(0.0, 60.0), "rifle", FAR, true);
    b.radio_level = 1;
    // Act
    send_the_reserve(&cfg, &mut inf, &mut b, &tank);
    // Assert: the line gives a distance, and a circle round the band off by at most the error
    let heard = lines(&b);
    assert!(heard.iter().any(|l| l.starts_with("Intercettato: Gruppo Corvo a nord, ") && l.ends_with(" m, ordine: rinforzare")), "{heard:?}");
    let err = cfg.ai.command.intercept_err_m;
    assert_eq!(err, 10.0);
    let i = b.intercepts.first().expect("a place intercepted");
    assert_eq!(i.err_m, err);
    assert!(i.at.distance(RESERVE) <= err + 1.0, "the circle holds the band: {i:?}");
}

#[test]
fn a_runners_order_is_never_intercepted() {
    // Arrange: the reserve with no radio, 60 m from any band (beyond a shout), the tank by the radio post: the order goes by a runner, and so does nothing in the air
    let cfg = shipped_config();
    let (mut inf, mut b, tank) = world(&cfg, RESERVE - Vec2::new(0.0, 20.0), "rifle", FAR, false);
    for (i, m) in inf.squads[2].soldiers.iter_mut().enumerate() {
        m.pos = RESERVE + Vec2::new(i as f32, 60.0);
    }
    // Act
    send_the_reserve(&cfg, &mut inf, &mut b, &tank);
    // Assert
    let via = b.command.as_ref().and_then(|c| c.orders.iter().find(|o| o.band == 1).map(|o| o.via));
    assert!(matches!(via, Some(rustline::systems::command::OrderVia::Runner(..))), "by runner: {via:?}");
    assert!(lines(&b).iter().all(|l| !l.contains("ordine")), "no order heard: {:?}", lines(&b));
}

#[test]
fn a_scout_squad_hears_within_60_m_of_itself() {
    // Arrange, act, assert: the tank far away; a scout of ours 50 m from the reserve hears its order, one 70 m off does not
    let cfg = shipped_config();
    let reach = cfg.ai.command.intercept_scout_m;
    assert_eq!(reach, 60.0);
    for (d, hears) in [(50.0, true), (70.0, false)] {
        let (mut inf, mut b, tank) = world(&cfg, FAR, "scout", RESERVE - Vec2::new(0.0, d), true);
        send_the_reserve(&cfg, &mut inf, &mut b, &tank);
        assert_eq!(!lines(&b).is_empty(), hears, "scout at {d} m: {:?}", lines(&b));
    }
}

#[test]
fn a_report_by_radio_is_heard_and_with_the_post_destroyed_nothing_is() {
    // Arrange: the held band's radio man sees our man within touch; the tank 60 m from it
    let cfg = shipped_config();
    let r = rules(&cfg);
    for cut in [false, true] {
        let (mut inf, mut b, tank) = world(&cfg, HELD - Vec2::new(0.0, 60.0), "rifle", HELD + Vec2::new(0.0, 2.0), true);
        b.command.as_mut().expect("a commander").cut = cut;
        // Act
        for _ in 0..(2.0 / DT) as usize {
            b.step(&r, &mut inf, &tank, None, DT);
        }
        // Assert
        let heard = lines(&b);
        assert_eq!(heard.iter().any(|l| l.contains("rapporto")), !cut, "cut {cut}: {heard:?}");
    }
}
