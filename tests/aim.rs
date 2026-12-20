//! The aim before the shot (the director, 2026-12-19, «A»: «prima il soldato si gira verso il bersaglio e va in posa di
//! mira, poi spara»; design/regolamento.md 7.1): a man fires only once his weapon is turned on what he fires at and
//! raised, half a turn in `aim_max_s`, a lowered weapon raised in `aim_raise_s`; held on the same target his rate is
//! his weapon's. On a flat grid, one rifleman of ours and a raider that does not fire back (his weapon cooling for
//! ever, his health past any wound), the fight's own step ([`Battle::step`]) at 60 a second.

use std::{f32::consts::PI, path::PathBuf};

use bevy::prelude::*;
use rustline::{
    config::GameConfig,
    systems::{
        combat::{Battle, Rules},
        infantry::{Infantry, Side, Soldier, Squad, aim_time},
        pathing::NavGrid,
        tank::{Ground, Tank, ang_diff},
    },
};

const DT: f32 = 1.0 / 60.0;
/// Our rifleman, facing +z (heading 0).
const OURS: Vec2 = Vec2::new(100.0, 100.0);
/// Far from everything: where the tank stands.
const AWAY: Vec2 = Vec2::new(195.0, 5.0);
/// The raider's distance from him, metres (well within the rifle's reach).
const FOE_M: f32 = 15.0;

fn shipped_config() -> GameConfig {
    GameConfig::load(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("config/game.toml")).expect("config/game.toml loads")
}

/// Flat ground 200 m square.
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
    cfg.role.iter().position(|r| r.id == id).unwrap_or_else(|| panic!("the role {id}"))
}

/// What the duel showed: the fight seconds of each of his shots and, at each, how far his weapon pointed off the
/// raider (radians).
struct Duel {
    shots: Vec<(f32, f32)>,
}

/// Our rifleman with his weapon lowered, the raider `FOE_M` off at `bearing` from him (0: ahead, π: behind), `secs`
/// of the fight.
fn duel(cfg: &GameConfig, bearing: f32, secs: f32) -> Duel {
    let foe_at = OURS + Vec2::new(bearing.sin(), bearing.cos()) * FOE_M;
    let mut ours = Soldier::new(role(cfg, "rifle"), OURS, 1.0, 0.0, cfg.infantry.hp);
    ours.cool = 0.0;
    let mut foe = Soldier::new(role(cfg, "r_rifle"), foe_at, 1.0, bearing + PI, 1e9);
    foe.cool = 1e9;
    let mut inf = Infantry { squads: vec![Squad::new(Side::Player, vec![ours]), Squad::new(Side::Raider, vec![foe])], nav: NavGrid::flat(200, 1.0), selected: None, links: Default::default() };
    let mut b = Battle::new(&cfg.combat, 7);
    let mut tank = Tank::spawn(&cfg.tank, &Flat, 200.0).expect("the tank on flat ground");
    tank.pos = AWAY;
    let r = rules(cfg);
    let mut shots = Vec::new();
    for _ in 0..(secs / DT).round() as usize {
        b.step(&r, &mut inf, &tank, None, DT);
        let man = &inf.squads[0].soldiers[0];
        let foe = inf.squads[1].soldiers[0].pos;
        for _ in b.tracers.iter().filter(|t| t.age == 0.0 && t.by == (0, 0)) {
            let d = foe - man.pos;
            shots.push((b.t, ang_diff(man.aim, d.x.atan2(d.y)).abs()));
        }
    }
    Duel { shots }
}

#[test]
fn the_first_shot_at_a_target_behind_him_comes_only_after_his_half_turn() {
    let cfg = shipped_config();
    let c = &cfg.combat;
    let d = duel(&cfg, PI, 3.0);
    let (t0, _) = *d.shots.first().expect("he fired");
    // half a turn takes `aim_max_s`, less the tolerance he fires within; not a step sooner, and not later
    let turn = aim_time(c, PI);
    assert!(t0 >= turn - DT * 0.5, "his first shot at {t0:.3} s, before his half turn ({turn:.3} s)");
    assert!(t0 <= c.aim_max_s + DT * 2.0, "his first shot at {t0:.3} s, later than the half turn's {:.3} s", c.aim_max_s);
}

#[test]
fn a_target_ahead_waits_only_for_the_weapon_to_be_raised() {
    let cfg = shipped_config();
    let c = &cfg.combat;
    let d = duel(&cfg, 0.0, 2.0);
    let (t0, _) = *d.shots.first().expect("he fired");
    assert!((t0 - c.aim_raise_s).abs() <= DT * 1.5, "his first shot at {t0:.3} s, the raise takes {:.3} s", c.aim_raise_s);
}

#[test]
fn held_on_the_same_target_his_rate_is_his_weapons() {
    let cfg = shipped_config();
    let c = &cfg.combat;
    let rate = cfg.role[role(&cfg, "rifle")].rate_s;
    let d = duel(&cfg, PI, 12.0);
    assert!(d.shots.len() >= 6, "{} shots in 12 s", d.shots.len());
    // after the first: each gap is the rifle's time between rounds, ± its jitter, to the step
    for w in d.shots.windows(2) {
        let gap = w[1].0 - w[0].0;
        assert!(gap >= rate * (1.0 - c.rate_jitter) - DT && gap <= rate * (1.0 + c.rate_jitter) + DT, "a gap of {gap:.3} s for a rate of {rate} s");
    }
}

#[test]
fn no_round_leaves_before_his_weapon_is_on_the_target() {
    let cfg = shipped_config();
    let c = &cfg.combat;
    for bearing in [0.0, PI * 0.5, -PI * 0.75, PI] {
        let d = duel(&cfg, bearing, 6.0);
        assert!(!d.shots.is_empty(), "he fired at a raider at {bearing:.2} rad");
        for (t, off) in d.shots {
            assert!(off <= c.aim_ready_deg.to_radians() + 1e-3, "a round at {t:.3} s with his weapon {:.1} degrees off the raider at {bearing:.2} rad", off.to_degrees());
        }
    }
}
