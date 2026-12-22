//! P5 of the powers' plan (design/soldati.md §5): the machine gunner's suppression cone (his aim on a raider seen in
//! it at a share, the raiders in it down to a share of their morale, less with his anti-infantry rounds), the sniper's
//! .50 rounds (light cover as none, a chip of the cover each shot) and his anti-materiel shot, pressed on his card or
//! given to his squad. The shot itself, the vehicle slowed and the chipped voxels: jobs.rs's and armour.rs's tests.

use std::path::PathBuf;

use bevy::prelude::*;
use rustline::{
    config::GameConfig,
    systems::{
        combat::{Battle, Rules},
        infantry::{Infantry, Side, Soldier, Squad},
        jobs::{JobState, Power, PowerFx, TradeRules},
        orders::{self, Command, Field, Solo, Task},
        pathing::{NavGrid, TOP_SOFT},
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

/// The shipped powers' numbers (data/base/rules/jobs.toml).
fn fx() -> PowerFx {
    let c = rustline::content::data::load(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("data")).expect("data/ loads").0;
    TradeRules::from_content(&c).fx
}

/// Our squad at (50, 50): a man of role `id` with the powers `open` of his trade, his level read; the raiders `foes`
/// standing still, holding their fire, their morale full.
fn field(cfg: &GameConfig, id: &str, open: &[Power], foes: &[Vec2]) -> Infantry {
    let mut man = Soldier::new(role(cfg, id), Vec2::new(50.0, 50.0), 1.0, 0.0, 1e6);
    man.cool = 0.0;
    man.job = JobState { rank: 2, gated: true, open: open.iter().fold(0, |b, p| b | p.bit()), ..Default::default() };
    let mut ours = Squad::new(Side::Player, vec![man]);
    (ours.name, ours.num) = ("Squadra 1".into(), 1);
    let foe = |p: Vec2| {
        let mut m = Soldier::new(role(cfg, "r_rifle"), p, 1.0, 0.0, 1e6);
        (m.cool, m.morale, m.morale_max) = (1e9, 100.0, 100.0);
        m
    };
    Infantry { squads: vec![ours, Squad::new(Side::Raider, foes.iter().map(|&p| foe(p)).collect())], nav: NavGrid::flat(200, 1.0), selected: None, links: Default::default() }
}

/// The tank, far off.
fn tank(cfg: &GameConfig) -> Tank {
    let mut t = Tank::spawn(&cfg.tank, &Flat, 200.0).expect("the tank");
    t.pos = Vec2::new(190.0, 190.0);
    t
}

/// The machine gunner with powers `open` sent alone to suppress a sector whose tip is on one raider, another raider
/// out of it to his side; at the apex, `secs` of his fire with the fight's powers `fx`. The morale shares of the
/// raider in the cone and of the one out of it, and the hit points the one in it lost.
fn cone(cfg: &GameConfig, open: &[Power], fx: Option<PowerFx>, secs: f32) -> (f32, f32, f32) {
    let r = rules(cfg);
    let tip = Vec2::new(50.0, 72.0);
    let mut inf = field(cfg, "mg", open, &[tip, Vec2::new(76.0, 54.0)]);
    orders::give_man(&mut inf, (0, 0), Command::SuppArea { at: Vec2::new(50.0, 53.0), tip, face: 0.0 }, &r, &mut Field::tank(None)).expect("taken");
    for _ in 0..(20.0 / DT) as usize {
        orders::solo_upkeep(&mut inf, &r, &[]);
        inf.walk_all(&cfg.infantry, &cfg.role, &cfg.pathing, |_| 1.0, DT);
        if !inf.squads[0].soldiers[0].moving() {
            break;
        }
    }
    assert!(!inf.squads[0].soldiers[0].moving(), "never at the apex");
    let mut b = Battle::new(&cfg.combat, 7);
    b.fx = fx;
    let tank = tank(cfg);
    for _ in 0..(secs / DT) as usize {
        b.step(&r, &mut inf, &tank, None, DT);
    }
    let f = &inf.squads[1].soldiers;
    (f[0].morale / f[0].morale_max, f[1].morale / f[1].morale_max, 1e6 - f[0].hp)
}

#[test]
fn the_raiders_in_a_suppressing_machine_gunners_cone_drop_to_half_their_morale_the_one_out_of_it_keeps_his() {
    // Arrange
    let cfg = cfg();
    let fx = fx();
    // Act
    let (inside, outside, _) = cone(&cfg, &[Power::Suppress], Some(fx), 6.0);
    let (without, _, _) = cone(&cfg, &[Power::Suppress], None, 6.0);
    // Assert
    assert!(inside <= fx.supp_morale + 0.02, "in the cone: {inside}");
    assert!(without > fx.supp_morale + 0.05, "the same fire without the power: {without}");
    assert!((outside - 1.0).abs() < 1e-3, "out of the cone: {outside}");
}

#[test]
fn with_anti_infantry_rounds_the_raiders_in_the_cone_drop_to_a_quarter_of_their_morale() {
    // Arrange
    let cfg = cfg();
    let fx = fx();
    // Act
    let (inside, _, _) = cone(&cfg, &[Power::Suppress, Power::AntiInf], Some(fx), 6.0);
    // Assert
    assert!(inside <= fx.anti_inf_morale + 0.02, "in the cone: {inside}");
}

#[test]
fn a_suppressing_machine_gunner_aims_worse_at_the_raider_seen_in_his_cone() {
    // Arrange: his aim on the cone at none and at all of it
    let cfg = cfg();
    let none = PowerFx { supp_acc: 0.0, ..fx() };
    let full = PowerFx { supp_acc: 1.0, ..fx() };
    // Act
    let (_, _, lost_none) = cone(&cfg, &[Power::Suppress], Some(none), 10.0);
    let (_, _, lost_full) = cone(&cfg, &[Power::Suppress], Some(full), 10.0);
    // Assert
    assert!(lost_full > 0.0, "his fire hits the raider at the tip");
    assert!(lost_none * 4.0 < lost_full, "aim × 0: {lost_none} hit points, × 1: {lost_full}");
}

/// The sniper with powers `open` on a raider 50 m off behind light cover (a soft top 1 m over his feet, the cell on
/// the sniper's side), a light cover that keeps nine rounds in ten off so its way through shows; `secs` of his fire.
/// The hit points the raider lost, the covers the rounds chipped (where the man stood, where the shooter did).
fn behind_cover(open: &[Power], secs: f32) -> (f32, Vec<(Vec2, Vec2)>) {
    let mut cfg = cfg();
    cfg.combat.cover_light_k = 0.1;
    let r = rules(&cfg);
    let foe = Vec2::new(50.5, 100.5);
    let mut inf = field(&cfg, "sniper", open, &[foe]);
    let c = inf.nav.cell_at(foe - Vec2::Y).expect("on the grid");
    let i = inf.nav.idx_of(c);
    (inf.nav.top[i], inf.nav.made[i]) = (2.0, TOP_SOFT);
    let mut b = Battle::new(&cfg.combat, 7);
    b.fx = Some(fx());
    let tank = tank(&cfg);
    for _ in 0..(secs / DT) as usize {
        b.step(&r, &mut inf, &tank, None, DT);
    }
    (1e6 - inf.squads[1].soldiers[0].hp, b.chips.clone())
}

#[test]
fn a_snipers_fifty_rounds_go_through_light_cover_and_chip_it_each_shot() {
    // Act
    let (with, chips) = behind_cover(&[Power::AntiMat, Power::Fifty], 60.0);
    let (without, none) = behind_cover(&[Power::AntiMat], 60.0);
    // Assert
    assert!(with > 2.0 * without, "through light cover: {with} hit points lost, without the .50 {without}");
    assert!(chips.len() >= 5, "a chip each shot: {}", chips.len());
    assert!(chips.iter().all(|&(at, from)| at.distance(Vec2::new(50.5, 100.5)) < 0.1 && from.distance(Vec2::new(50.0, 50.0)) < 0.1), "{chips:?}");
    assert!(none.is_empty(), "plain rounds chip nothing");
}

#[test]
fn a_sniper_sent_at_a_vehicle_keeps_his_weapon_for_the_shot_and_fires_at_no_raider_on_the_way() {
    // Arrange: a raider in his reach, in the open; the same sniper sent at a vehicle or not
    let cfg = cfg();
    let r = rules(&cfg);
    let fired = |sent: bool| {
        let mut inf = field(&cfg, "sniper", &[Power::AntiMat], &[Vec2::new(50.0, 95.0)]);
        if sent {
            inf.squads[0].soldiers[0].solo = Some(Solo::AntiMat { veh: 9 });
        }
        let mut b = Battle::new(&cfg.combat, 7);
        let tank = tank(&cfg);
        let mut n = 0;
        for _ in 0..(8.0 / DT) as usize {
            let k = b.tracers.len();
            b.step(&r, &mut inf, &tank, None, DT);
            n += b.tracers[k.min(b.tracers.len())..].iter().filter(|t| t.side == Side::Player).count();
        }
        n
    };
    // Act / Assert
    assert!(fired(false) > 0, "free, he fires at the raider");
    assert_eq!(fired(true), 0, "sent at a vehicle, his rounds are for it");
}

#[test]
fn the_anti_materiel_shot_pressed_on_the_snipers_card_is_his_given_to_the_squad_each_snipers() {
    // Arrange: a sniper, a rifleman and a sniper without the power
    let cfg = cfg();
    let r = rules(&cfg);
    let mut inf = field(&cfg, "sniper", &[Power::AntiMat], &[]);
    let mut rifle = Soldier::new(role(&cfg, "rifle"), Vec2::new(48.0, 50.0), 1.0, 0.0, 1e6);
    rifle.job = JobState { gated: true, ..Default::default() };
    let mut green = Soldier::new(role(&cfg, "sniper"), Vec2::new(52.0, 50.0), 1.0, 0.0, 1e6);
    green.job = JobState { gated: true, ..Default::default() };
    inf.squads[0].soldiers.extend([rifle, green]);
    // Act / Assert: on his card, his alone
    let said = orders::give_man(&mut inf, (0, 0), Command::AntiMat(9), &r, &mut Field::tank(None));
    assert_eq!(said.as_deref(), Some("Colpo antimateriale sul mezzo."));
    assert_eq!(inf.squads[0].soldiers[0].solo, Some(Solo::AntiMat { veh: 9 }));
    assert!(orders::give_man(&mut inf, (0, 2), Command::AntiMat(9), &r, &mut Field::tank(None)).is_none(), "not opened at his level");
    assert!(orders::give_man(&mut inf, (0, 1), Command::AntiMat(9), &r, &mut Field::tank(None)).is_none(), "not his trade");
    // to the squad: each of its snipers who has it, the squad's own order untouched
    inf.squads[0].soldiers[0].solo = None;
    orders::give(&mut inf, 0, Command::AntiMat(7), &r, &mut Field::tank(None)).expect("taken");
    let solos: Vec<_> = inf.squads[0].soldiers.iter().map(|m| m.solo).collect();
    assert_eq!(solos, [Some(Solo::AntiMat { veh: 7 }), None, None]);
    assert_eq!(inf.squads[0].task, Task::Free);
}
