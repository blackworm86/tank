//! The roles' specials (design/orders.md table 3, schema step e): each role's special in the orders' table, given by
//! the order menu (no key for now); the sniper covers its sector and fires only into it, however close a raider out of it is; the
//! anti-tank lies in wait for vehicles and lets the infantry go by (the rocket into its sector: jobs.rs's unit test); the scout goes quietly and comes back; a special is
//! refused to a squad without its role.

use std::path::PathBuf;

use bevy::prelude::*;
use rustline::{
    config::GameConfig,
    presentation::squad_view::keyed,
    systems::{
        combat::{Battle, Rules},
        hittable::targets,
        infantry::{FireOnly, Infantry, Side, Soldier, Squad},
        order_table::OrderTable,
        orders::{self, Command, Field, Task},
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

fn cfg() -> GameConfig {
    GameConfig::load(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("config/game.toml")).expect("config")
}

fn rules(cfg: &GameConfig) -> Rules<'_> {
    Rules { combat: &cfg.combat, enemy: &cfg.enemy, ai: &cfg.ai, inf: &cfg.infantry, roles: &cfg.role, pc: &cfg.pathing, tank: &cfg.tank }
}

fn role(cfg: &GameConfig, id: &str) -> usize {
    cfg.role.iter().position(|d| d.id == id).expect("a role of the game")
}

/// Our squad of two of role `id` at (50, 50), weapons ready and tough; the raiders `foes` standing still, holding fire.
fn field(cfg: &GameConfig, id: &str, foes: &[Vec2]) -> Infantry {
    let r = role(cfg, id);
    let man = |p: Vec2| {
        let mut m = Soldier::new(r, p, 1.0, 0.0, 1e6);
        m.cool = 0.0;
        m
    };
    let mut ours = Squad::new(Side::Player, vec![man(Vec2::new(50.0, 50.0)), man(Vec2::new(50.0, 51.0))]);
    (ours.name, ours.num) = ("Squadra 1".into(), 1);
    let foe = |p: Vec2| {
        let mut m = Soldier::new(role(cfg, "r_rifle"), p, 1.0, 0.0, 1e6);
        m.cool = 1e9;
        m
    };
    let mut squads = vec![ours];
    if !foes.is_empty() {
        squads.push(Squad::new(Side::Raider, foes.iter().map(|&p| foe(p)).collect()));
    }
    Infantry { squads, nav: NavGrid::flat(200, 1.0), selected: None, links: Default::default() }
}

fn give(cfg: &GameConfig, inf: &mut Infantry, cmd: Command) -> Option<String> {
    orders::give(inf, 0, cmd, &rules(cfg), &mut Field::tank(None))
}

/// `secs` of the fight with the vehicles `hulls` standing there; our side's rounds fired.
fn fight(cfg: &GameConfig, inf: &mut Infantry, hulls: &[rustline::systems::hittable::Mark], secs: f32) -> usize {
    let r = rules(cfg);
    let mut b = Battle::new(&cfg.combat, 7);
    let mut tank = Tank::spawn(&cfg.tank, &Flat, 200.0).expect("the tank");
    tank.pos = Vec2::new(150.0, 150.0);
    let mut fired = 0;
    for _ in 0..(secs / DT) as usize {
        b.hulls = targets(hulls);
        let before = b.tracers.len();
        b.step(&r, inf, &tank, None, DT);
        fired += b.tracers[before.min(b.tracers.len())..].iter().filter(|t| t.side == Side::Player).count();
    }
    fired
}

#[test]
fn each_role_has_its_special_and_no_key_gives_one() {
    // Arrange: the shipped table
    let t = OrderTable::builtin();
    let special = |role: &str| t.rows.iter().find(|r| r.is_special() && r.for_roles([role].into_iter())).map(|r| r.id.as_str());
    // Act / Assert (design/orders.md table 3)
    assert_eq!(special("rifle"), Some("storm_flash"));
    assert_eq!(special("mg"), Some("supp_area"));
    assert_eq!(special("sniper"), Some("overwatch"));
    assert_eq!(special("scout"), Some("recon"));
    assert_eq!(special("medic"), Some("heal"));
    assert_eq!(special("at"), Some("ambush_vehicles"));
    assert_eq!(special("eng"), Some("charge"));
    assert_eq!(special("recruit"), None, "no special for a role without one");
    // the director, 2026-12-12: no key for a special for now (E turns the view), the order menu gives them
    for k in [KeyCode::KeyE, KeyCode::KeyT] {
        assert!(keyed(&t, |p| p == k, &["rifle", "mg", "sniper", "scout", "medic", "at", "eng"]).is_none(), "{k:?} gives no order");
    }
}

#[test]
fn the_sniper_covering_a_sector_fires_only_into_it_however_close() {
    // Arrange: a raider 6 m off, behind the sector's back
    let cfg = cfg();
    let behind = Vec2::new(50.0, 44.0);
    let mut sniper = field(&cfg, "sniper", &[behind]);
    give(&cfg, &mut sniper, Command::Overwatch { at: Vec2::new(50.0, 50.5), face: 0.0 }).expect("taken");
    // the same with a plain sector: a raider that close is answered (sector_close_m)
    let mut plain = field(&cfg, "sniper", &[behind]);
    give(&cfg, &mut plain, Command::Ground { kind: rustline::systems::infantry::OrderKind::Cover, at: Vec2::new(50.0, 50.5), face: Some(0.0), quiet: false, append: false }).expect("taken");
    // Act
    let covering = fight(&cfg, &mut sniper, &[], 6.0);
    let holding = fight(&cfg, &mut plain, &[], 6.0);
    // Assert
    assert_eq!(sniper.squads[0].only, FireOnly::Sector);
    assert_eq!(covering, 0, "the sniper fired out of his sector");
    assert!(holding > 0, "a plain sector answers a raider that close");
}

#[test]
fn the_anti_tank_ambush_lets_the_infantry_go_by() {
    // Arrange: an anti-tank man and a rifleman lying in wait for vehicles; a raider 20 m ahead, in the sector
    let cfg = cfg();
    let ahead = Vec2::new(50.0, 70.0);
    let mut inf = field(&cfg, "at", &[ahead]);
    inf.squads[0].soldiers[1].role = role(&cfg, "rifle");
    give(&cfg, &mut inf, Command::AmbushVehicles { at: Vec2::new(50.0, 50.5), face: 0.0 }).expect("taken");
    // Act
    let at_men = fight(&cfg, &mut inf, &[], 6.0);
    // Assert: the rocket at a vehicle in the sector is jobs.rs's (`at_fire`, its unit test)
    assert_eq!(inf.squads[0].only, FireOnly::Vehicles);
    assert_eq!(at_men, 0, "the ambush fired at the infantry");
}

#[test]
fn the_scout_goes_quietly_and_comes_back() {
    // Arrange
    let cfg = cfg();
    let r = rules(&cfg);
    let mut inf = field(&cfg, "scout", &[]);
    give(&cfg, &mut inf, Command::Recon { at: Vec2::new(80.0, 50.0) }).expect("taken");
    assert!(inf.squads[0].quiet_leg, "out without firing");
    // Act: walk till it is back
    let mut went = false;
    for _ in 0..(90.0 / DT) as usize {
        orders::upkeep(&mut inf, &r, DT);
        inf.walk_all(&cfg.infantry, &cfg.role, &cfg.pathing, |_| 1.0, DT);
        went |= inf.squads[0].soldiers[0].pos.x > 75.0;
        if inf.squads[0].task == Task::Free {
            break;
        }
    }
    // Assert: it got there and is back where it set out from
    assert!(went, "never reached the point");
    assert_eq!(inf.squads[0].task, Task::Free);
    assert!(inf.squads[0].soldiers[0].pos.distance(Vec2::new(50.0, 50.5)) < 6.0, "{}", inf.squads[0].soldiers[0].pos);
}

#[test]
fn a_special_is_refused_to_a_squad_without_its_role() {
    // Arrange: riflemen
    let cfg = cfg();
    let mut inf = field(&cfg, "rifle", &[]);
    // Act / Assert
    assert_eq!(give(&cfg, &mut inf, Command::Overwatch { at: Vec2::new(60.0, 60.0), face: 0.0 }), None);
    assert_eq!(give(&cfg, &mut inf, Command::Heal { at: Vec2::new(60.0, 60.0) }), None);
    assert_eq!(inf.squads[0].task, Task::Free);
    let mut medic = field(&cfg, "medic", &[]);
    assert!(give(&cfg, &mut medic, Command::Heal { at: Vec2::new(60.0, 60.0) }).is_some());
}
