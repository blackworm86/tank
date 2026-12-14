//! Step A7 of design/enemy-ai.md (§10, §12): the load run. Sixty raiders in ten bands close on the tank and three of
//! our squads on a generated map, every one of them alerted by the gun; for 30 s of battle the raiders' minds and
//! fire (`Battle::step`) are timed each fixed step. The budget is 2 ms a step (§10); the infantry's march, paths
//! included, is timed beside it. The same with the Horde's commander (design/percezione-informazione.md P10): its
//! bands deployed on twelve places, a report on its board every 2 s, its thought in the same budget.
//!
//! A timing, so it is not run with the suite (it shares the cores with the other tests): run it on its own with
//! `cargo test --profile fast --test ai_load -- --ignored --nocapture --test-threads=1`.

use std::{path::PathBuf, time::Instant};

use bevy::prelude::*;
use rustline::{
    config::GameConfig,
    systems::{
        ai::{BandState, Contact, NoiseKind, Why},
        combat::{Battle, Rules},
        command::{Command, Place, PlaceKind},
        infantry::{Infantry, Side},
        tank::Tank,
    },
    world::{VoxelMap, generate_map},
};

const DT: f32 = 1.0 / 60.0;
/// design/enemy-ai.md §10: the enemy AI under 2 ms a step with 60 raiders in 10 bands.
const BUDGET_MS: f64 = 2.0;
const BANDS: usize = 10;
const MEN: usize = 6;
/// The bands start on a ring this far from the tank: inside the gun's earshot (90 m), outside their sight (32 m).
const RING_M: f32 = 60.0;
/// Seconds of battle timed.
const SECS: f32 = 30.0;
const SEED: u32 = 1;

fn shipped_config() -> GameConfig {
    GameConfig::load(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("config/game.toml")).expect("config/game.toml loads")
}

fn rules(cfg: &GameConfig) -> Rules<'_> {
    Rules { combat: &cfg.combat, enemy: &cfg.enemy, ai: &cfg.ai, inf: &cfg.infantry, roles: &cfg.role, pc: &cfg.pathing, tank: &cfg.tank }
}

/// The share `q` (0-1) of a sorted list.
fn at_share(sorted: &[f64], q: f64) -> f64 {
    sorted[((sorted.len() - 1) as f64 * q).round() as usize]
}

/// The map, the tank in its middle, our three squads round it, ten bands of six on a ring, all hearing the gun.
/// Nobody dies (each man has a hundred lives), so the sixty stay in it to the end.
fn setup(cfg: &GameConfig) -> (VoxelMap, Tank, Infantry, Battle) {
    let map = generate_map(cfg, SEED).expect("the map generates");
    let side = map.side_m();
    let mid = Vec2::splat(side * 0.5);
    let mut tank = Tank::spawn(&cfg.tank, &map, side).expect("the tank on the map");
    tank.pos = mid;
    let mut inf = Infantry::spawn(&map, &cfg.infantry, &cfg.role, &cfg.pathing, mid, 0.0).expect("our squad");
    let hp = cfg.infantry.hp * 100.0;
    for m in &mut inf.squads[0].soldiers {
        m.hp = hp;
        m.max_hp = hp;
    }
    for dx in [-10.0, 10.0] {
        inf.spawn_band(&map, &cfg.infantry, &cfg.role, &cfg.pathing, mid + Vec2::new(dx, -6.0), &cfg.infantry.squad[0], 4, hp, Side::Player).expect("our squads");
    }
    let mut b = Battle::new(&cfg.combat, 7);
    for k in 0..BANDS {
        let a = k as f32 / BANDS as f32 * std::f32::consts::TAU;
        let c = (mid + Vec2::new(a.cos(), a.sin()) * RING_M).clamp(Vec2::splat(10.0), Vec2::splat(side - 10.0));
        let s = inf.spawn_band(&map, &cfg.infantry, &cfg.role, &cfg.pathing, c, &cfg.enemy.role, MEN, cfg.enemy.hp * 100.0, Side::Raider).expect("a band");
        b.add_band(&cfg.ai, s, MEN, 1 + (k % 3) as u8, vec![c, mid]);
    }
    let raiders: usize = inf.squads.iter().filter(|q| q.side == Side::Raider).map(|q| q.soldiers.len()).sum();
    assert_eq!(raiders, BANDS * MEN);
    b.hear(NoiseKind::Gun, tank.pos);
    (map, tank, inf, b)
}

/// Path searches of all the men so far.
fn searches(inf: &Infantry) -> u32 {
    inf.squads.iter().flat_map(|q| q.soldiers.iter()).map(|m| m.searches).sum()
}

#[test]
fn ten_bands_alerted_at_once_search_their_ways_in_turn_not_all_in_one_step() {
    // Arrange
    let cfg = shipped_config();
    let (map, tank, mut inf, mut b) = setup(&cfg);
    let r = rules(&cfg);
    let mut most = 0;
    // Act: the first 3 s, when every band goes.
    for _ in 0..180 {
        inf.step(&map, &cfg.infantry, &cfg.role, &cfg.pathing, DT);
        let s0 = searches(&inf);
        b.step(&r, &mut inf, &tank, None, DT);
        most = most.max(searches(&inf) - s0);
    }
    // Assert: a step searches for the men thinking in it (`thinks`) and a band sent (its two cores' heads), not for
    // one man of each of the ten bands at once.
    let bound = cfg.ai.thinks as u32 + 2;
    assert!(most <= bound, "{most} searches in one step, at most {bound}");
}

#[test]
#[ignore = "a timing: run alone, see the module's doc"]
fn sixty_raiders_in_ten_bands_think_and_fire_within_2_ms_a_step() {
    let cfg = shipped_config();
    let (map, tank, inf, b) = setup(&cfg);
    timed(&cfg, &map, &tank, inf, b, false);
}

#[test]
#[ignore = "a timing: run alone, see the module's doc"]
fn with_a_level_5_commander_the_sixty_raiders_think_and_fire_within_2_ms_a_step() {
    let cfg = shipped_config();
    let (map, tank, mut inf, mut b) = setup(&cfg);
    let mid = tank.pos;
    let kinds = [PlaceKind::Camp, PlaceKind::Choke, PlaceKind::Rise, PlaceKind::Ambush];
    let places: Vec<Place> = (0..12)
        .map(|k| {
            let a = k as f32 / 12.0 * std::f32::consts::TAU;
            Place { kind: kinds[k % 4], at: mid + Vec2::new(a.cos(), a.sin()) * RING_M * 0.8, face: a, value: 1.0 - k as f32 / 12.0 }
        })
        .collect();
    b.set_level(&cfg.ai, &inf, 5);
    let r = rules(&cfg);
    b.deploy_command(&r, &mut inf, Command { level: 5, places, start: mid - Vec2::Y * RING_M, exit: mid + Vec2::Y * RING_M, ..Default::default() });
    timed(&cfg, &map, &tank, inf, b, true);
}

/// `SECS` of the battle, timed; with `reports`, a report on the Horde's board every 2 s round the tank.
fn timed(cfg: &GameConfig, map: &VoxelMap, tank: &Tank, mut inf: Infantry, mut b: Battle, reports: bool) {
    let raiders: usize = inf.squads.iter().filter(|q| q.side == Side::Raider).map(|q| q.soldiers.len()).sum();
    assert_eq!(raiders, BANDS * MEN);
    let r = rules(cfg);
    let (mut ai, mut walk) = (Vec::new(), Vec::new());
    let mut ai_at: Vec<(usize, f64)> = Vec::new();
    let mut engaged_ever = 0;
    // Act
    let mut t = 0.0;
    let mut next_report = 0.0;
    while t < SECS {
        if reports && t >= next_report {
            next_report += 2.0;
            let a = t * 0.7;
            b.board.push(Contact { at: tank.pos + Vec2::new(a.cos(), a.sin()) * 20.0, err_m: 5.0, t: b.t, seen: true, why: Why::Seen });
        }
        let t0 = Instant::now();
        inf.step(map, &cfg.infantry, &cfg.role, &cfg.pathing, DT);
        walk.push(t0.elapsed().as_secs_f64() * 1000.0);
        let t1 = Instant::now();
        b.step(&r, &mut inf, tank, None, DT);
        ai.push(t1.elapsed().as_secs_f64() * 1000.0);
        ai_at.push((ai_at.len(), ai[ai.len() - 1]));
        engaged_ever = engaged_ever.max(b.bands.iter().filter(|band| band.state == BandState::Engaged).count());
        t += DT;
    }
    // Assert: the bands did fight, and their minds and fire stayed in the budget.
    let mean = |v: &[f64]| v.iter().sum::<f64>() / v.len() as f64;
    let (ai_mean, walk_mean) = (mean(&ai), mean(&walk));
    ai.sort_by(f64::total_cmp);
    walk.sort_by(f64::total_cmp);
    println!(
        "rustline A7: {raiders} predoni in {BANDS} bande, {engaged_ever} in ingaggio insieme, {} colpi a segno; IA media {ai_mean:.3} ms, p99 {:.3} ms, peggiore {:.3} ms; marcia media {walk_mean:.3} ms, p99 {:.3} ms",
        b.hits,
        at_share(&ai, 0.99),
        ai[ai.len() - 1],
        at_share(&walk, 0.99),
    );
    let over: Vec<(usize, f64)> = ai_at.iter().copied().filter(|&(_, ms)| ms > BUDGET_MS).collect();
    println!("rustline A7: passi sopra {BUDGET_MS} ms: {over:?}");
    if let Some(c) = &b.command {
        println!("rustline A7: comandante, compiti {:?}, ordini in viaggio {}", c.tasks.iter().map(|t| t.map(|t| t.name())).collect::<Vec<_>>(), c.orders.len());
    }
    assert!(engaged_ever >= BANDS / 2, "the bands engaged: {engaged_ever}");
    assert!(ai_mean <= BUDGET_MS, "the AI's mean step {ai_mean:.3} ms over {BUDGET_MS} ms");
    assert!(at_share(&ai, 0.99) <= BUDGET_MS, "the AI's p99 step {:.3} ms over {BUDGET_MS} ms", at_share(&ai, 0.99));
}
