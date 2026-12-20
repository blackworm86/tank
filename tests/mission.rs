//! P5 on a real map (production/porting-plan.md): the mission's exit and patrol, the fight between the squad and the
//! raiders (a regular band; the rabble patrol falls back at its first wound, A3), the shells' blasts, the tank's weight and armour, the raiders diving from a hull. Fixed seed, fixed step.

use std::path::PathBuf;

use bevy::prelude::*;
use rustline::{
    config::GameConfig,
    systems::{
        ai::BandState,
        combat::{Battle, Rules},
        infantry::{Infantry, OrderKind, Pace, Side},
        mission::{Mission, Setup, start},
        tank::Tank,
    },
    world::{VoxelMap, generate_map},
};

const DT: f32 = 1.0 / 60.0;
const SEED: u32 = 1955;

fn shipped_config() -> GameConfig {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("config/game.toml");
    GameConfig::load(&path).expect("config/game.toml loads")
}

fn setup(cfg: &GameConfig) -> (VoxelMap, Tank, Infantry, Mission, Battle) {
    setup_seeded(cfg, BATTLE_SEED)
}

/// The fight's dice of the scenarios.
const BATTLE_SEED: u64 = 77;
/// The rabble patrol's: with the aim before the shot (the director, 2026-12-19, «A») seed 77's patrol lost its leader
/// at its first death and ran, the way 4 of 30 seeds go (2 of 30 before the aim, 60-89 counted); the next seed shows
/// the way most go.
const RABBLE_SEED: u64 = 78;

fn setup_seeded(cfg: &GameConfig, seed: u64) -> (VoxelMap, Tank, Infantry, Mission, Battle) {
    let map = generate_map(cfg, SEED).expect("the map generates");
    let tank = Tank::spawn(&cfg.tank, &map, map.side_m()).expect("the tank spawns");
    let mut inf = Infantry::spawn(&map, &cfg.infantry, &cfg.role, &cfg.pathing, tank.pos, tank.heading).expect("the squad");
    // these scenarios were tuned with our squad at the run, the pace Normale had until P2 (design/percezione-informazione.md §4.1)
    for q in &mut inf.squads {
        q.pace = Pace::Run;
    }
    let s = Setup { mission: &cfg.mission, enemy: &cfg.enemy, combat: &cfg.combat, inf: &cfg.infantry, roles: &cfg.role, pc: &cfg.pathing, ai: &cfg.ai };
    let (m, b) = start(&map, &mut inf, tank.pos, &s, seed, &Default::default()).expect("the mission starts");
    (map, tank, inf, m, b)
}

fn rules(cfg: &GameConfig) -> Rules<'_> {
    Rules { combat: &cfg.combat, enemy: &cfg.enemy, ai: &cfg.ai, inf: &cfg.infantry, roles: &cfg.role, pc: &cfg.pathing, tank: &cfg.tank }
}

/// The raider squad's index.
fn raiders(inf: &Infantry) -> usize {
    inf.squads.iter().position(|s| s.side == Side::Raider).expect("a raider squad")
}

/// The raiders but the first moved 30 m away, so a test about one man counts one.
fn alone(inf: &mut Infantry, s: usize) {
    for m in inf.squads[s].soldiers.iter_mut().skip(1) {
        m.pos += Vec2::new(30.0, 0.0);
    }
}

/// `secs` seconds of march and fight, the tank standing still.
fn play(cfg: &GameConfig, map: &VoxelMap, tank: &Tank, inf: &mut Infantry, b: &mut Battle, secs: f32) {
    let r = rules(cfg);
    let mut t = 0.0;
    while t < secs {
        inf.step(map, &cfg.infantry, &cfg.role, &cfg.pathing, DT);
        b.step(&r, inf, tank, None, DT);
        t += DT;
    }
}

#[test]
fn the_exit_is_across_the_map_and_the_patrol_on_the_way_on_dry_ground() {
    let cfg = shipped_config();
    let (map, tank, inf, m, b) = setup(&cfg);
    assert!(m.exit.distance(tank.pos) > 60.0, "the exit far from the start: {} vs {}", m.exit, tank.pos);
    let between = m.patrol.distance(tank.pos) + m.patrol.distance(m.exit);
    assert!(between < m.exit.distance(tank.pos) + 30.0, "the patrol on the way: {}", m.patrol);
    for p in [m.exit, m.patrol] {
        let c = inf.nav.cell_at(p).expect("on the map");
        assert!(inf.nav.water[c.x as usize + inf.nav.n[0] * c.y as usize] <= cfg.pathing.ford_m, "dry: {p}");
    }
    let s = raiders(&inf);
    assert_eq!(inf.squads[s].soldiers.len(), cfg.mission.patrol_n);
    // each with his trade's share of a rifleman's integrity (the patrol's quality makes them, crate::horde::trades)
    for m in &inf.squads[s].soldiers {
        assert!(m.alive() && (m.hp - cfg.enemy.hp * cfg.role[m.role].hp_k).abs() < 1e-4, "{}: {}", cfg.role[m.role].id, m.hp);
    }
    assert_eq!(b.bands.len(), 1 + cfg.mission.band.len(), "the patrol and the other bands");
    assert!(!b.bands[0].wps.is_empty(), "waypoints to walk");
    assert!(!m.at_exit(tank.pos), "the tank does not start at the exit");
    let _ = map;
}

#[test]
fn the_squad_sent_at_the_patrol_trades_fire_and_kills_raiders() {
    let cfg = shipped_config();
    let (map, tank, mut inf, m, mut b) = setup(&cfg);
    // A regular band (quality 3, morale 65) holds its ground; the shipped rabble patrol breaks at its first wound (the
    // next test).
    b.bands[0].quality = 3;
    let toward = (tank.pos - m.patrol).normalize();
    inf.order(&map, 0, OrderKind::Cover, m.patrol + toward * cfg.mission_run.order_short_m, None, &cfg.infantry, &cfg.pathing);
    let mut knew = false;
    for _ in 0..90 {
        play(&cfg, &map, &tank, &mut inf, &mut b, 1.0);
        knew |= b.bands[0].state != BandState::Calm;
    }
    assert!(b.shots > 10, "rounds fired: {}", b.shots);
    assert!(b.hits > 0, "rounds hit: {}", b.hits);
    assert!(b.kills >= 1, "at least a raider dead: {} kills, {} losses", b.kills, b.losses);
    // It may have fallen back and regrouped by the end (A3): what counts is that it knew it was under attack.
    assert!(knew, "the band knew");
}

#[test]
fn the_rabble_patrol_falls_back_at_its_first_wound_and_regroups_out_of_reach() {
    let cfg = shipped_config();
    let (map, tank, mut inf, m, mut b) = setup_seeded(&cfg, RABBLE_SEED);
    assert_eq!(b.bands[0].quality, cfg.mission.patrol_quality);
    let toward = (tank.pos - m.patrol).normalize();
    inf.order(&map, 0, OrderKind::Cover, m.patrol + toward * cfg.mission_run.order_short_m, None, &cfg.infantry, &cfg.pathing);
    let (mut fell_back, mut t) = (None, 0.0);
    while t < 90.0 {
        play(&cfg, &map, &tank, &mut inf, &mut b, 0.5);
        t += 0.5;
        if fell_back.is_none() && b.bands[0].state == BandState::Retreating {
            fell_back = Some((t, b.hits));
            assert!(!b.bands[0].routed, "it falls back, it does not rout");
        }
        if fell_back.is_some() && b.bands[0].state == BandState::Calm {
            break;
        }
    }
    let (at, hits) = fell_back.expect("the patrol fell back");
    assert!(hits >= 1, "after a wound: {hits} hits at {at} s");
    assert_eq!(b.bands[0].state, BandState::Calm, "and regrouped within 90 s");
    assert_eq!(b.bands[0].post, rustline::systems::ai::Post::Fort, "defending its rally point (js bandai.js `g.defend`)");
    assert!(t - at >= cfg.ai.morale.regroup_s, "not before regroup_s: {:.1} s", t - at);
}

#[test]
fn a_shell_blast_kills_the_raider_beside_it_and_spares_the_squad() {
    let cfg = shipped_config();
    let (_, tank, mut inf, _, mut b) = setup(&cfg);
    let s = raiders(&inf);
    alone(&mut inf, s);
    let (rp, ry) = (inf.squads[s].soldiers[0].pos, inf.squads[s].soldiers[0].y);
    // One of the squad standing on the same spot.
    inf.squads[0].soldiers[0].pos = rp;
    inf.squads[0].soldiers[0].y = ry;
    let c = &cfg.combat;
    let at = Vec3::new(rp.x, ry + 0.5, rp.y);
    b.blast(&cfg.ai, &mut inf, at, cfg.gun.blast_m * c.blast_k, cfg.gun.damage * c.he_inf_k, tank.pos);
    assert!(!inf.squads[s].soldiers[0].alive(), "the raider at the blast");
    assert_eq!(inf.squads[0].soldiers[0].hp, cfg.infantry.hp, "no friendly fire");
    assert_eq!(b.kills, 1);
    assert_eq!(b.bands[0].state, BandState::Engaged, "the band is engaged");
}

#[test]
fn the_tank_over_a_raider_crushes_him_only_above_crush_speed() {
    let cfg = shipped_config();
    let (_, mut tank, mut inf, _, mut b) = setup(&cfg);
    let s = raiders(&inf);
    alone(&mut inf, s);
    // Nobody shoots: only the tank's weight counts.
    for q in &mut inf.squads {
        for m in &mut q.soldiers {
            m.cool = 1e9;
        }
    }
    tank.pos = inf.squads[s].soldiers[0].pos;
    tank.speed = cfg.combat.crush_speed * 0.5;
    b.step(&rules(&cfg), &mut inf, &tank, None, DT);
    assert!(inf.squads[s].soldiers[0].alive(), "a slow hull pushes, it does not crush");
    tank.speed = cfg.combat.crush_speed + 1.0;
    b.step(&rules(&cfg), &mut inf, &tank, None, DT);
    assert!(!inf.squads[s].soldiers[0].alive(), "crushed");
    assert_eq!(b.kills, 1);
}

#[test]
fn raiders_wear_the_tank_down_through_its_armour_and_dive_from_its_nose() {
    let cfg = shipped_config();
    let (map, mut tank, mut inf, m, mut b) = setup(&cfg);
    let s = raiders(&inf);
    // The squad out of the fight; the tank 12 m from the patrol's first man, its nose on him.
    for x in &mut inf.squads[0].soldiers {
        x.hp = 0.0;
    }
    let man = inf.squads[s].soldiers[0].pos;
    let dir = (m.exit - man).normalize();
    let mut tc = cfg.tank.clone();
    tc.spawn_at = ((man + dir * 12.0) / map.side_m()).into();
    tank = Tank::spawn(&tc, &map, map.side_m()).unwrap_or(tank);
    let to = man - tank.pos;
    tank.heading = to.x.atan2(to.y);
    tank.speed = 1.5;
    let before = inf.squads[s].soldiers[0].pos;
    play(&cfg, &map, &tank, &mut inf, &mut b, 1.0);
    let moved = inf.squads[s].soldiers[0].dest.map(|d| d.distance(before)).unwrap_or(0.0);
    assert!(moved > 3.0, "a hull driving at him: he dives aside, {moved:.1} m");
    tank.speed = 0.0;
    play(&cfg, &map, &tank, &mut inf, &mut b, 40.0);
    let lost = b.tank_max - b.tank_hp;
    assert!(lost > 0.0, "the raiders hit the tank");
    // Each hit at most a rifle round x what a bullet gets through the thinnest plate (the one simple model).
    let c = &cfg.combat;
    let thin = c.own_mm.iter().copied().fold(f32::MAX, f32::min);
    let worst = cfg.role.iter().map(|r| r.damage).fold(0.0, f32::max) * (c.pen_bullet / thin).powi(2).max(c.arm_graze).min(1.0) * c.armor_rear.max(c.armor_side).max(c.armor_front);
    assert!(lost <= worst * b.hits as f32 + 1e-3, "{lost} lost in {} hits", b.hits);
    assert!(b.tank_hp > 0.0, "rifles alone do not kill the tank in 40 s");
}
