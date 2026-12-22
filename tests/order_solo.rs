//! A man alone (design/soldati.md §5, «Un uomo solo»): a power pressed on his card is his, «Solo lui» (the director,
//! 2026-12-22). He goes and acts, his mates keep the order they had; done, he walks back to them; an order to the squad
//! is his too and ends his. One test a power (the scout's recon, the engineer's charge, the medic's Cura qui and
//! Stimolanti, the machine gunner's sector, the anti-tank's rocket, the storm refused), and the two rules: his mates do
//! not move for him, the squad's order calls him back. The medic's tending and the rocket itself: jobs.rs's tests.

use std::path::PathBuf;

use bevy::{ecs::system::RunSystemOnce, prelude::*};
use rustline::{
    config::GameConfig,
    systems::{
        charges::{Charges, set_charges},
        combat::{Battle, HullMark, Rules},
        infantry::{Aboard, Infantry, OrderKind, Side, Soldier, Squad},
        orders::{self, Command, Field, Solo, Task},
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

/// Our squad at (50, 50): a man of role `id` first, two riflemen beside him, weapons ready and tough; the raiders
/// `foes` standing still, holding their fire.
fn field(cfg: &GameConfig, id: &str, foes: &[Vec2]) -> Infantry {
    let man = |r: usize, p: Vec2| {
        let mut m = Soldier::new(r, p, 1.0, 0.0, 1e6);
        m.cool = 0.0;
        m
    };
    let rifle = role(cfg, "rifle");
    let mut ours = Squad::new(Side::Player, vec![man(role(cfg, id), Vec2::new(50.0, 50.0)), man(rifle, Vec2::new(48.0, 50.0)), man(rifle, Vec2::new(52.0, 50.0))]);
    (ours.name, ours.num) = ("Squadra 1".into(), 1);
    let mut squads = vec![ours];
    if !foes.is_empty() {
        let foe = |p: Vec2| {
            let mut m = Soldier::new(role(cfg, "r_rifle"), p, 1.0, 0.0, 1e6);
            m.cool = 1e9;
            m
        };
        squads.push(Squad::new(Side::Raider, foes.iter().map(|&p| foe(p)).collect()));
    }
    Infantry { squads, nav: NavGrid::flat(200, 1.0), selected: None, links: Default::default() }
}

/// The power pressed on man `j`'s card.
fn press(cfg: &GameConfig, inf: &mut Infantry, j: usize, cmd: Command) -> Option<String> {
    orders::give_man(inf, (0, j), cmd, &rules(cfg), &mut Field::tank(None))
}

/// Where the mates (men 1 and 2) stand.
fn mates(inf: &Infantry) -> [Vec2; 2] {
    [inf.squads[0].soldiers[1].pos, inf.squads[0].soldiers[2].pos]
}

/// One step of the orders and the walk, the raiders' vehicles `hulls` on the field.
fn step(cfg: &GameConfig, inf: &mut Infantry, hulls: &[HullMark]) {
    let r = rules(cfg);
    orders::upkeep(inf, &r, DT);
    orders::solo_upkeep(inf, &r, hulls);
    inf.walk_all(&cfg.infantry, &cfg.role, &cfg.pathing, |_| 1.0, DT);
}

/// Steps till `done`, at most `secs`; whether it came.
fn until(cfg: &GameConfig, inf: &mut Infantry, hulls: &[HullMark], secs: f32, mut done: impl FnMut(&Infantry) -> bool) -> bool {
    for _ in 0..(secs / DT) as usize {
        step(cfg, inf, hulls);
        if done(inf) {
            return true;
        }
    }
    false
}

#[test]
fn the_scout_alone_goes_quietly_to_the_point_and_back_his_mates_stay() {
    // Arrange: a raider by the point, in his reach on the way
    let cfg = cfg();
    let r = rules(&cfg);
    let mut inf = field(&cfg, "scout", &[Vec2::new(80.0, 58.0)]);
    let before = mates(&inf);
    let mut b = Battle::new(&cfg.combat, 7);
    let mut tank = Tank::spawn(&cfg.tank, &Flat, 200.0).expect("the tank");
    tank.pos = Vec2::new(150.0, 150.0);
    // Act
    let said = press(&cfg, &mut inf, 0, Command::Recon { at: Vec2::new(80.0, 50.0) });
    let (mut went, mut fired, mut close) = (false, 0, false);
    for _ in 0..(90.0 / DT) as usize {
        let n = b.tracers.len();
        b.step(&r, &mut inf, &tank, None, DT);
        fired += b.tracers[n.min(b.tracers.len())..].iter().filter(|t| t.by == (0, 0)).count();
        step(&cfg, &mut inf, &[]);
        let m = &inf.squads[0].soldiers[0];
        went |= m.pos.x > 75.0;
        close |= m.pos.distance(Vec2::new(80.0, 58.0)) < cfg.role[m.role].range_m;
        if went && m.solo.is_none() {
            break;
        }
    }
    // Assert: there and back by his mates, not a shot, his mates where they were, the squad's order untouched
    assert!(said.is_some(), "the scout takes it");
    assert!(went && close, "never reached the point, the raider in his reach");
    assert_eq!(fired, 0, "the scout fired on his recon");
    let m = &inf.squads[0].soldiers[0];
    assert_eq!(m.solo, None, "back, his squad's man again");
    assert!(m.pos.distance(Vec2::new(50.0, 50.0)) < 4.0, "back by his mates: {}", m.pos);
    assert_eq!(mates(&inf), before, "his mates moved");
    assert_eq!(inf.squads[0].task, Task::Free);
}

#[test]
fn the_engineer_alone_sets_his_charge_at_the_point_and_comes_back() {
    // Arrange
    let cfg = cfg();
    let mut inf = field(&cfg, "eng", &[]);
    let before = mates(&inf);
    press(&cfg, &mut inf, 0, Command::Charge { at: Vec2::new(70.0, 50.0) }).expect("taken");
    // Act: he walks there; the charges' step sets it
    assert!(until(&cfg, &mut inf, &[], 30.0, |i| !i.squads[0].soldiers[0].moving()), "never got there");
    let mut w = World::new();
    w.insert_resource(cfg.clone());
    w.insert_resource(inf);
    w.insert_resource(Charges::default());
    w.run_system_once(set_charges).expect("the charges' step");
    let charges = w.resource::<Charges>().0.clone();
    let mut inf = w.remove_resource::<Infantry>().expect("the men");
    // Assert: one charge at the point, he heads back, his mates did not move
    assert_eq!(charges.len(), 1, "one charge");
    assert!(charges[0].at.xz().distance(Vec2::new(70.0, 50.0)) < 1.5, "{:?}", charges[0].at);
    assert!(matches!(inf.squads[0].soldiers[0].solo, Some(Solo::Rejoin { .. })), "{:?}", inf.squads[0].soldiers[0].solo);
    assert!(until(&cfg, &mut inf, &[], 30.0, |i| i.squads[0].soldiers[0].solo.is_none()), "never back");
    assert!(inf.squads[0].soldiers[0].pos.distance(Vec2::new(50.0, 50.0)) < 4.0);
    assert_eq!(mates(&inf), before, "his mates moved");
}

#[test]
fn the_medic_alone_goes_to_tend_there_and_his_mates_stay() {
    // Arrange
    let cfg = cfg();
    let mut inf = field(&cfg, "medic", &[]);
    let before = mates(&inf);
    // Act
    let said = press(&cfg, &mut inf, 0, Command::Heal { at: Vec2::new(64.0, 50.0) });
    let there = until(&cfg, &mut inf, &[], 30.0, |i| !i.squads[0].soldiers[0].moving());
    // Assert: there, still on his own order (the tending and his return are jobs.rs's), his mates where they were
    assert!(said.is_some() && there);
    let m = &inf.squads[0].soldiers[0];
    assert!(m.pos.distance(Vec2::new(64.0, 50.0)) < 1.5, "{}", m.pos);
    assert_eq!(m.solo, Some(Solo::Heal { at: Vec2::new(64.0, 50.0) }));
    assert_eq!(mates(&inf), before, "his mates moved");
}

#[test]
fn the_medic_alone_gives_his_squad_the_stims_then_waits_and_nobody_moves() {
    // Arrange
    let cfg = cfg();
    let mut inf = field(&cfg, "medic", &[]);
    let before = mates(&inf);
    // Act
    let first = press(&cfg, &mut inf, 0, Command::Stims);
    let again = press(&cfg, &mut inf, 0, Command::Stims);
    // Assert: every man of his squad has them, the second press waits, nobody walks
    assert_eq!(first.as_deref(), Some("Stimolanti! Teniamo duro."));
    assert!(inf.squads[0].soldiers.iter().all(|m| m.stims > 0.0), "the squad has them");
    assert!(again.is_some_and(|l| l.starts_with("Stimolanti non ancora pronti")), "the wait");
    assert!(inf.squads[0].soldiers.iter().all(|m| !m.moving() && m.solo.is_none()));
    assert_eq!(mates(&inf), before);
}

#[test]
fn the_machine_gunner_alone_holds_his_sector_and_fires_on_its_tip_his_mates_hold_their_fire() {
    // Arrange: nobody at the tip: his rounds are the blind ones on it
    let cfg = cfg();
    let r = rules(&cfg);
    let mut inf = field(&cfg, "mg", &[]);
    let before = mates(&inf);
    let tip = Vec2::new(50.0, 75.0);
    press(&cfg, &mut inf, 0, Command::SuppArea { at: Vec2::new(50.0, 53.0), tip, face: 0.0 }).expect("taken");
    assert!(until(&cfg, &mut inf, &[], 20.0, |i| !i.squads[0].soldiers[0].moving()), "never at the apex");
    // Act
    let mut b = Battle::new(&cfg.combat, 7);
    let mut tank = Tank::spawn(&cfg.tank, &Flat, 200.0).expect("the tank");
    tank.pos = Vec2::new(150.0, 150.0);
    let (mut his, mut theirs) = (0, 0);
    for _ in 0..(8.0 / DT) as usize {
        let n = b.tracers.len();
        b.step(&r, &mut inf, &tank, None, DT);
        for t in &b.tracers[n.min(b.tracers.len())..] {
            if t.by == (0, 0) {
                his += 1;
                assert!(t.to.xz().distance(tip) < 8.0, "a round off the tip: {:?}", t.to);
            } else if t.side == Side::Player {
                theirs += 1;
            }
        }
    }
    // Assert
    assert!(his > 0, "no fire on the sector's tip");
    assert_eq!(theirs, 0, "his mates have no sector to fire on");
    assert_eq!(mates(&inf), before);
    assert_eq!(inf.squads[0].task, Task::Free, "the squad's own order is untouched");
}

#[test]
fn the_anti_tank_alone_closes_on_his_vehicle_till_it_is_in_reach_and_back_once_it_is_gone() {
    // Arrange: a raiders' vehicle 90 m off
    let cfg = cfg();
    let mut inf = field(&cfg, "at", &[]);
    let before = mates(&inf);
    let reach = cfg.role[role(&cfg, "at")].range_m;
    let hull = HullMark { id: 3, at: Vec3::new(50.0, 2.0, 140.0), moving: false };
    // Act
    let said = press(&cfg, &mut inf, 0, Command::Rpg(3));
    let near = until(&cfg, &mut inf, &[hull], 60.0, |i| {
        let m = &i.squads[0].soldiers[0];
        !m.moving() && m.pos.distance(hull.at.xz()) <= reach
    });
    let walked = until(&cfg, &mut inf, &[hull], 1.0, |i| i.squads[0].soldiers[0].moving());
    // Assert: within his reach, standing to fire (the rocket is jobs.rs's), his mates where they were
    assert!(said.is_some() && near, "never in reach: {}", inf.squads[0].soldiers[0].pos);
    assert!(!walked, "he walked on");
    assert!(inf.squads[0].soldiers[0].pos.distance(hull.at.xz()) > reach * 0.5, "he stopped under the vehicle, not where it is in reach: {}", inf.squads[0].soldiers[0].pos);
    assert_eq!(inf.squads[0].soldiers[0].solo, Some(Solo::Rpg { veh: 3 }));
    assert_eq!(mates(&inf), before);
    // the vehicle gone: back to his squad
    step(&cfg, &mut inf, &[]);
    assert!(matches!(inf.squads[0].soldiers[0].solo, Some(Solo::Rejoin { .. })));
    assert!(until(&cfg, &mut inf, &[], 60.0, |i| i.squads[0].soldiers[0].solo.is_none()), "never back");
}

#[test]
fn the_storm_alone_is_refused_and_nobody_moves() {
    // Arrange: one man at the door does not take a building held by two (design/soldati.md §5)
    let cfg = cfg();
    let mut inf = field(&cfg, "rifle", &[]);
    // Act
    let said = press(&cfg, &mut inf, 0, Command::Storm(0));
    // Assert
    assert_eq!(said.as_deref(), Some("Da solo non entro: l'assalto è della squadra."));
    assert!(inf.squads[0].soldiers.iter().all(|m| m.solo.is_none() && !m.moving()));
}

#[test]
fn a_power_not_his_job_not_opened_at_his_level_or_pressed_aboard_is_refused() {
    // Arrange
    let cfg = cfg();
    let mut inf = field(&cfg, "scout", &[]);
    // Act / Assert: a rifleman has no recon
    assert_eq!(press(&cfg, &mut inf, 1, Command::Recon { at: Vec2::new(80.0, 50.0) }), None);
    // a scout whose levels were read and did not open it
    inf.squads[0].soldiers[0].job.gated = true;
    inf.squads[0].soldiers[0].job.open = 0;
    assert_eq!(press(&cfg, &mut inf, 0, Command::Recon { at: Vec2::new(80.0, 50.0) }), None);
    // open, but in the tank's bay
    inf.squads[0].soldiers[0].job.gated = false;
    inf.squads[0].soldiers[0].aboard = Aboard::Tank;
    assert_eq!(press(&cfg, &mut inf, 0, Command::Recon { at: Vec2::new(80.0, 50.0) }), None);
    assert!(inf.squads[0].soldiers.iter().all(|m| m.solo.is_none()));
}

#[test]
fn his_mates_keep_their_order_and_do_not_wait_for_him() {
    // Arrange: the squad on its way to (50, 70); the scout sent the other way
    let cfg = cfg();
    let r = rules(&cfg);
    let mut inf = field(&cfg, "scout", &[]);
    orders::give(&mut inf, 0, Command::Ground { kind: OrderKind::Move, at: Vec2::new(50.0, 70.0), face: None, quiet: false, append: false }, &r, &mut Field::tank(None)).expect("taken");
    press(&cfg, &mut inf, 0, Command::Recon { at: Vec2::new(90.0, 50.0) }).expect("taken");
    // Act: walk till the squad is there, he still walking his way
    let there = until(&cfg, &mut inf, &[], 40.0, |i| i.squads[0].soldiers[0].moving() && orders::arrived(&i.squads[0]) && mates(i).iter().all(|p| p.distance(Vec2::new(50.0, 70.0)) < 4.0));
    // Assert: they got there without him, he is still out on his own
    assert!(there, "his mates did not keep their order: {:?}", mates(&inf));
    let m = &inf.squads[0].soldiers[0];
    assert!(m.solo.is_some(), "he was pulled into the squad's march");
    assert!(m.pos.x > 60.0, "he did not go his way: {}", m.pos);
}

#[test]
fn an_order_to_the_squad_calls_him_back() {
    // Arrange: the scout out on his recon
    let cfg = cfg();
    let r = rules(&cfg);
    let mut inf = field(&cfg, "scout", &[]);
    press(&cfg, &mut inf, 0, Command::Recon { at: Vec2::new(110.0, 50.0) }).expect("taken");
    until(&cfg, &mut inf, &[], 4.0, |_| false);
    assert!(inf.squads[0].soldiers[0].solo.is_some() && inf.squads[0].soldiers[0].pos.x > 53.0);
    // Act: the menu gives the squad a move
    let to = Vec2::new(40.0, 40.0);
    orders::give(&mut inf, 0, Command::Ground { kind: OrderKind::Move, at: to, face: None, quiet: false, append: false }, &r, &mut Field::tank(None)).expect("taken");
    // Assert: his order is over, the squad's is his, and he gets there with them
    assert_eq!(inf.squads[0].soldiers[0].solo, None);
    assert!(until(&cfg, &mut inf, &[], 40.0, |i| orders::arrived(&i.squads[0])), "never there");
    assert!(inf.squads[0].soldiers.iter().all(|m| m.pos.distance(to) < 5.0), "{:?}", inf.squads[0].soldiers.iter().map(|m| m.pos).collect::<Vec<_>>());
}
