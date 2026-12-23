//! The coax's rate by its level in the K menu (the director, 2026-12-23: «Più cadenza, con cadenza che aumenta col
//! miglioramento della coassiale dal menu k»; design/bilanciamento.md D-3). Each level's numbers come from the
//! loadout as the game applies them (`Loadout::stats`, `Base::write`, the heat the battle bears), then the battle
//! itself fires: a two-second pass over a group of four raiders, a still raider brought down, the seconds of fire
//! before the coax locks hot and the damage it keeps up over a minute.

use std::path::PathBuf;

use bevy::prelude::*;
use rustline::{
    config::GameConfig,
    content::data::load,
    systems::{
        combat::{Battle, COAX_BY, Rules},
        gunnery::{DrawnMan, coax_line_h, coax_muzzle, coax_point},
        infantry::{Infantry, Side, Soldier, Squad},
        loadout::{Base, Catalog, Loadout, std_index},
        pathing::NavGrid,
        tank::{Ground, Tank},
    },
};

const TANK: Vec2 = Vec2::new(100.0, 100.0);
const DT: f32 = 1.0 / 64.0;

struct Flat;
impl Ground for Flat {
    fn sample(&self, x: f32, z: f32) -> Option<(f32, f32)> {
        ((0.0..200.0).contains(&x) && (0.0..200.0).contains(&z)).then_some((0.0, 0.0))
    }
}

fn flat_grid() -> NavGrid {
    let mut g = NavGrid::flat(200, 1.0);
    g.top.iter_mut().for_each(|t| *t = 0.0);
    g
}

fn shipped_config() -> GameConfig {
    GameConfig::load(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("config/game.toml")).expect("config/game.toml loads")
}

/// The coax at a level: the config with its rate written, and the heat it bears and sheds (as interface.rs applies
/// a loadout).
struct Level {
    cfg: GameConfig,
    bear: f32,
    cool_k: f32,
}

fn at_level(cfg: &GameConfig, level: u32) -> Level {
    let content = load(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("data")).expect("data/ loads").0;
    let cat = Catalog::from_content(&content, "light", "c75").expect("the light hull's catalog");
    let mut lo = Loadout::new("c75");
    lo.lv[std_index("coax").expect("the coax is a standard system")] = level;
    let st = lo.stats(&Base::from_config(cfg), &cat);
    let mut out = cfg.clone();
    st.live.write(&mut out);
    Level { cfg: out, bear: st.mg_heat, cool_k: st.mg_cool }
}

fn battle(l: &Level, seed: u64) -> Battle {
    let mut b = Battle::new(&l.cfg.combat, seed);
    b.raiders_still = true;
    (b.coax_bear, b.coax_cool_k) = (l.bear, l.cool_k);
    b
}

fn rules(cfg: &GameConfig) -> Rules<'_> {
    Rules { combat: &cfg.combat, enemy: &cfg.enemy, ai: &cfg.ai, inf: &cfg.infantry, roles: &cfg.role, pc: &cfg.pathing, tank: &cfg.tank }
}

fn raiders(cfg: &GameConfig, at: &[Vec2]) -> Infantry {
    let men = at.iter().map(|p| Soldier::new(0, *p, 0.0, 0.0, cfg.enemy.hp)).collect();
    Infantry { squads: vec![Squad::new(Side::Raider, men)], nav: flat_grid(), selected: None, links: Default::default() }
}

fn cam_back(cfg: &GameConfig) -> Vec3 {
    let (y, p) = (cfg.camera.start_yaw_deg.to_radians(), cfg.camera.pitch_near_deg.to_radians());
    Vec3::new(y.sin() * p.cos(), p.sin(), y.cos() * p.cos())
}

/// The coax point of the cursor on the ground at `on`, or on the figure of `man` (60% of it), as read_controls finds
/// it.
fn point(cfg: &GameConfig, on: Vec3, man: Option<DrawnMan>, k: f32) -> Vec3 {
    let back = cam_back(cfg);
    let on = man.map_or(on, |m| m.feet + Vec3::Y * m.h * 0.6);
    let ground = on - back * (on.y / back.y);
    let men: Vec<DrawnMan> = man.into_iter().collect();
    coax_point(on + back * 80.0, -back, Some(ground), true, &men, k, coax_line_h(&cfg.combat, &cfg.infantry)).expect("a point")
}

/// A pass over four raiders across the line `d` m north (at -3, -1, +1, +3 m), the cursor swept on the ground from
/// 4 m left of their middle to 4 m right in two seconds, the turret starting `start_deg` left of the sweep's start:
/// the rounds on each man and the men down.
fn pass(l: &Level, d: f32, start_deg: f32, seed: u64) -> ([u32; 4], u32) {
    let cfg = &l.cfg;
    let r = rules(cfg);
    let mut inf = raiders(cfg, &[-3.0, -1.0, 1.0, 3.0].map(|x| TANK + Vec2::new(x, d)));
    let mut tank = Tank::new(&cfg.tank, &Flat, TANK, 0.0);
    let pv = tank.pivot();
    tank.turret_yaw = (TANK.x - 4.0 - pv.x).atan2(TANK.y + d - pv.y) - start_deg.to_radians();
    let mut b = battle(l, seed);
    let mut on = [0u32; 4];
    let mut t = 0.0;
    while t < 2.0 {
        let x = -4.0 + 8.0 * t / 2.0;
        let mouse = Vec3::new(TANK.x + x, 0.0, TANK.y + d);
        tank.aim_turret(&cfg.tank, Some(mouse), DT);
        b.coax_from = Some(coax_muzzle(&cfg.gun, &tank));
        let hp: Vec<f32> = inf.squads[0].soldiers.iter().map(|m| m.hp).collect();
        b.step(&r, &mut inf, &tank, Some(point(cfg, mouse, None, 1.0)), DT);
        for (i, m) in inf.squads[0].soldiers.iter().enumerate() {
            on[i] += u32::from(m.hp < hp[i]);
        }
        t += DT;
    }
    (on, inf.squads[0].soldiers.iter().filter(|m| !m.alive()).count() as u32)
}

/// Seconds to bring down a still raider `d` m north, the turret on him, the cursor on his figure.
fn time_to_down(l: &Level, d: f32, seed: u64) -> Option<f32> {
    let cfg = &l.cfg;
    let r = rules(cfg);
    let pos = TANK + Vec2::new(0.0, d);
    let mut inf = raiders(cfg, &[pos]);
    let mut tank = Tank::new(&cfg.tank, &Flat, TANK, 0.0);
    let pv = tank.pivot();
    tank.turret_yaw = (pos.x - pv.x).atan2(pos.y - pv.y);
    let k = cfg.soldier_model.fig_scale;
    let at = point(cfg, Vec3::ZERO, Some(DrawnMan::of(&cfg.infantry, &inf.squads[0].soldiers[0], k)), k);
    let mut b = battle(l, seed);
    b.coax_from = Some(coax_muzzle(&cfg.gun, &tank));
    let mut t = 0.0;
    while t < 10.0 {
        b.step(&r, &mut inf, &tank, Some(at), DT);
        t += DT;
        if !inf.squads[0].soldiers[0].alive() {
            return Some(t);
        }
    }
    None
}

/// Held on empty ground 20 m ahead: the seconds of fire before it locks hot, and the rounds it fires in 60 s.
fn heat(l: &Level) -> (f32, u32) {
    let cfg = &l.cfg;
    let r = rules(cfg);
    let mut inf = raiders(cfg, &[]);
    let tank = Tank::new(&cfg.tank, &Flat, TANK, 0.0);
    let at = Vec3::new(TANK.x, coax_line_h(&cfg.combat, &cfg.infantry), TANK.y + 20.0);
    let mut b = battle(l, 1);
    b.coax_from = Some(coax_muzzle(&cfg.gun, &tank));
    let (mut t, mut jam, mut rounds) = (0.0, None, 0);
    while t < 60.0 {
        b.step(&r, &mut inf, &tank, Some(at), DT);
        t += DT;
        rounds += b.tracers.iter().filter(|tr| tr.by == COAX_BY && tr.age == 0.0).count() as u32;
        if b.coax_jam && jam.is_none() {
            jam = Some(t);
        }
    }
    (jam.unwrap_or(f32::INFINITY), rounds)
}

/// The measure for the director, printed: every level.
#[test]
fn the_coax_at_each_level_is_measured() {
    let cfg = shipped_config();
    for level in 0..=3 {
        let l = at_level(&cfg, level);
        let c = &l.cfg.combat;
        println!("livello {level}: un colpo ogni {:.3} s ({:.1} colpi/s), danno {}", c.coax_rate_s, 1.0 / c.coax_rate_s, c.coax_damage);
        for start in [0.0, 45.0] {
            for d in [15.0, 30.0] {
                let (mut hit, mut rounds, mut down) = (0u32, 0u32, 0u32);
                for seed in 1..=20 {
                    let (on, dn) = pass(&l, d, start, seed);
                    hit += on.iter().filter(|&&n| n > 0).count() as u32;
                    rounds += on.iter().sum::<u32>();
                    down += dn;
                }
                println!(
                    "  passata 2 s, gruppo di 4 a {d} m, torretta {start}° fuori: uomini colpiti {:.2}, colpi per uomo colpito {:.2}, abbattuti {:.2}",
                    hit as f32 / 20.0,
                    rounds as f32 / hit.max(1) as f32,
                    down as f32 / 20.0
                );
            }
        }
        for d in [15.0, 30.0] {
            let ts: Vec<f32> = (1..=10).filter_map(|s| time_to_down(&l, d, s)).collect();
            println!("  predone fermo a {d} m abbattuto in {:.2} s (media di {} su 10)", ts.iter().sum::<f32>() / ts.len().max(1) as f32, ts.len());
        }
        let (jam, rounds) = heat(&l);
        println!("  fuoco continuo: si inceppa dopo {jam:.2} s; in 60 s {rounds} colpi, {:.1} danni al secondo", rounds as f32 * c.coax_damage / 60.0);
    }
}

/// The rate grows at every level of the coax, from a round every 0.150 s at level 0 to one every 0.090 s at level 3
/// (the director, 2026-12-23; the rate before 2026-12-17 at the top).
#[test]
fn the_coax_fires_faster_at_every_level() {
    // Arrange
    let cfg = shipped_config();
    // Act
    let rate: Vec<f32> = (0..=3).map(|lv| at_level(&cfg, lv).cfg.combat.coax_rate_s).collect();
    // Assert
    assert!(rate.windows(2).all(|w| w[1] < w[0]), "intervals by level {rate:?}");
    assert!((rate[0] - 0.150).abs() < 0.0015 && (rate[3] - 0.090).abs() < 0.0015, "intervals by level {rate:?}");
}

/// The heat is time under fire: at every level the coax locks after `mg_heat_time` times the heat its level bears,
/// whatever its rate.
#[test]
fn the_coax_locks_after_the_same_seconds_of_fire_at_any_rate() {
    let cfg = shipped_config();
    for level in 0..=3 {
        // Arrange
        let l = at_level(&cfg, level);
        // Act
        let (jam, _) = heat(&l);
        // Assert
        let want = l.cfg.combat.mg_heat_time * l.bear;
        assert!((jam - want).abs() <= 0.25, "level {level}: locked after {jam:.2} s, {want:.2} s expected");
    }
}
