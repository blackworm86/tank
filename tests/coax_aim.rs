//! The coax laid with the cursor on a man as he is drawn (the director, 2026-12-20: «la mitragliatrice coassiale é
//! ancora imprecisa da usare, e usando lo zoom dei soldati, non colpisce nulla»).
//!
//! The player puts the cursor on a raider's drawn figure, seen down the RTS camera's pitch; the game turns that into a
//! point, the turret lays on it and the coax fires along the turret's line. Each case is measured over every bearing
//! round the tank, three heights on the figure and two camera pitches: rounds that strike the man over rounds fired.
//! A flat field, the tank cold and still.

use std::path::PathBuf;

use bevy::prelude::*;
use rustline::{
    config::GameConfig,
    systems::{
        combat::{Battle, COAX_BY, CoaxHit, Rules, coax_dir, coax_flight, coax_mark},
        gunnery::{DrawnMan, coax_fires, coax_lay, coax_muzzle, cursor_aim},
        infantry::{Infantry, Side, Soldier, Squad},
        pathing::NavGrid,
        tank::{Ground, Tank, turn_toward},
    },
};

const TANK: Vec2 = Vec2::new(100.0, 100.0);

struct Flat;
impl Ground for Flat {
    fn sample(&self, x: f32, z: f32) -> Option<(f32, f32)> {
        ((0.0..200.0).contains(&x) && (0.0..200.0).contains(&z)).then_some((0.0, 0.0))
    }
}

/// The soldiers' grid of the flat field: its ground at 0 m, where the men and the tank stand (a flat grid is 1 m high).
fn flat_grid() -> NavGrid {
    let mut g = NavGrid::flat(200, 1.0);
    g.top.iter_mut().for_each(|t| *t = 0.0);
    g
}

fn shipped_config() -> GameConfig {
    GameConfig::load(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("config/game.toml")).expect("config/game.toml loads")
}

/// How the cursor on the screen becomes the point the tank aims at.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Pick {
    /// The camera's ray to the first ground it meets (the game before 2026-12-20).
    Ground,
    /// The man whose drawn figure the ray meets first, at his feet; else the ground.
    Figure,
}

/// A target as the director tried it.
#[derive(Clone, Copy, Debug)]
struct Case {
    d: f32,
    crouch: bool,
    moving: bool,
    big: bool,
}

/// A small deterministic generator for the coax's scatter (0-1).
struct Lcg(u64);
impl Lcg {
    fn next(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        ((self.0 >> 40) as f32) / (1u64 << 24) as f32
    }
}

/// The camera's back vector (from the focus toward the eye) for its yaw and pitch, as camera.rs sets the rig.
fn cam_back(yaw_deg: f32, pitch_deg: f32) -> Vec3 {
    let (y, p) = (yaw_deg.to_radians(), pitch_deg.to_radians());
    Vec3::new(y.sin() * p.cos(), p.sin(), y.cos() * p.cos())
}

/// Rounds that struck the man over rounds fired, for one case and one way of picking.
fn rate(cfg: &GameConfig, case: Case, pick: Pick) -> (u32, u32) {
    let (c, ic) = (&cfg.combat, &cfg.infantry);
    let draw_k = cfg.soldier_model.fig_scale * if case.big { cfg.aids.fig_big_scale } else { 1.0 };
    let mut rng = Lcg(7);
    let (mut hits, mut shots) = (0, 0);
    for pitch in [cfg.camera.pitch_near_deg, (cfg.camera.pitch_near_deg + cfg.camera.pitch_far_deg) * 0.5] {
        let back = cam_back(cfg.camera.start_yaw_deg, pitch);
        for b in 0..12 {
            let bearing = (b as f32 * 30.0 + 7.0).to_radians();
            let line = Vec2::new(bearing.sin(), bearing.cos());
            let across = Vec2::new(line.y, -line.x);
            for frac in [0.35, 0.55, 0.75] {
                let mut tank = Tank::new(&cfg.tank, &Flat, TANK, 0.0);
                let mut settled = false;
                for k in 0..10 {
                    // a moving man runs across the line of fire, the cursor kept on him
                    let run = if case.moving { (k as f32 - 5.0) * c.coax_rate_s * ic.speed * 1.5 } else { 0.0 };
                    let pos = TANK + line * case.d + across * run;
                    let mut man = Soldier::new(0, pos, 0.0, 0.0, ic.hp);
                    man.crouch = case.crouch;
                    let inf = Infantry { squads: vec![Squad::new(Side::Raider, vec![man.clone()])], nav: flat_grid(), selected: None, links: Default::default() };
                    // the cursor on the figure as drawn, the camera's ray through it
                    let drawn = DrawnMan::of(ic, &man, draw_k);
                    let on = Vec3::new(pos.x, 0.0, pos.y) + Vec3::Y * drawn.h * frac;
                    let (origin, dir) = (on + back * 80.0, -back);
                    let ground = on - back * (on.y / back.y);
                    let mouse = match pick {
                        Pick::Ground => ground,
                        Pick::Figure => cursor_aim(origin, dir, Some(ground), &[drawn], c.coax_snap_m).expect("the ground under the cursor"),
                    };
                    // the turret lays on the point at its own speed (settled before the first round)
                    let pv = tank.pivot();
                    let want = (mouse.x - pv.x).atan2(mouse.z - pv.y);
                    tank.turret_yaw = if settled { turn_toward(tank.turret_yaw, want, cfg.tank.turret_deg_s.to_radians() * c.coax_rate_s) } else { want };
                    settled = true;
                    // the game before 2026-12-20 laid the coax with combat::coax_mark, now with gunnery::coax_lay
                    let at = match pick {
                        Pick::Ground => coax_mark(c, &inf, mouse),
                        Pick::Figure => coax_lay(c, ic, &inf, mouse),
                    };
                    let from = coax_muzzle(&cfg.gun, &tank);
                    let rolls = (rng.next(), rng.next(), rng.next(), rng.next());
                    let dir = coax_dir(from, tank.pivot(), at, tank.turret_yaw, c.coax_spread_mrad * 0.001, rolls);
                    shots += 1;
                    if matches!(coax_flight(c, ic, &inf, &[], from, dir), CoaxHit::Man(0, 0, _)) {
                        hits += 1;
                    }
                }
            }
        }
    }
    (hits, shots)
}

fn pct(h: (u32, u32)) -> f32 {
    h.0 as f32 / h.1.max(1) as f32
}

/// The measure, printed for the report: every case, both picks.
#[test]
fn the_hit_rates_with_the_cursor_on_the_man_are_measured() {
    let cfg = shipped_config();
    for big in [false, true] {
        for (crouch, moving) in [(false, false), (true, false), (false, true)] {
            for d in [10.0, 20.0, 35.0] {
                let case = Case { d, crouch, moving, big };
                let (g, f) = (rate(&cfg, case, Pick::Ground), rate(&cfg, case, Pick::Figure));
                println!(
                    "coax {} {}{} {d:>4} m: terreno {:>5.1}% ({}/{}), figura {:>5.1}% ({}/{})",
                    if big { "unità grandi" } else { "nessuno zoom" },
                    if crouch { "accucciato" } else { "in piedi" },
                    if moving { " in corsa" } else { "" },
                    pct(g) * 100.0,
                    g.0,
                    g.1,
                    pct(f) * 100.0,
                    f.0,
                    f.1
                );
            }
        }
    }
}

/// With the cursor on a still man, standing or crouched, the coax strikes him nearly always out to 35 m.
#[test]
fn the_coax_strikes_a_still_man_under_the_cursor() {
    let cfg = shipped_config();
    for crouch in [false, true] {
        for d in [10.0, 20.0, 35.0] {
            let r = pct(rate(&cfg, Case { d, crouch, moving: false, big: false }, Pick::Figure));
            assert!(r >= 0.85, "{} a {d} m: {:.0}% dei colpi", if crouch { "accucciato" } else { "in piedi" }, r * 100.0);
        }
    }
}

/// «Unità grandi» only draws the men larger: the cursor on the larger figure strikes the man as often as without the
/// zoom.
#[test]
fn the_large_figures_are_hit_as_often_as_the_plain_ones() {
    let cfg = shipped_config();
    for (crouch, moving) in [(false, false), (true, false), (false, true)] {
        for d in [10.0, 20.0, 35.0] {
            let plain = pct(rate(&cfg, Case { d, crouch, moving, big: false }, Pick::Figure));
            let big = pct(rate(&cfg, Case { d, crouch, moving, big: true }, Pick::Figure));
            assert!(big >= 0.8 && (big - plain).abs() <= 0.05, "a {d} m (accucciato {crouch}, in corsa {moving}): grandi {big:.2}, normali {plain:.2}");
        }
    }
}

/// The tracer the battle draws for a coax round is the round's own simulated line: from the coax's muzzle to the point
/// where it struck the man under the cursor, inside his body, and he took the round.
#[test]
fn the_coax_tracer_runs_along_the_simulated_round_to_the_man_it_struck() {
    // Arrange: a raider 20 m north-east, the cursor on his drawn chest, the turret on him
    let cfg = shipped_config();
    let rules = Rules { combat: &cfg.combat, enemy: &cfg.enemy, ai: &cfg.ai, inf: &cfg.infantry, roles: &cfg.role, pc: &cfg.pathing, tank: &cfg.tank };
    let pos = TANK + Vec2::new(14.0, 14.0);
    let mut inf = Infantry {
        squads: vec![Squad::new(Side::Raider, vec![Soldier::new(0, pos, 0.0, 0.0, cfg.infantry.hp)])],
        nav: flat_grid(),
        selected: None,
        links: Default::default(),
    };
    let mut tank = Tank::new(&cfg.tank, &Flat, TANK, 0.0);
    let drawn = DrawnMan::of(&cfg.infantry, &inf.squads[0].soldiers[0], cfg.soldier_model.fig_scale * cfg.aids.fig_big_scale);
    let back = cam_back(cfg.camera.start_yaw_deg, cfg.camera.pitch_near_deg);
    let on = drawn.feet + Vec3::Y * drawn.h * 0.6;
    let ground = on - back * (on.y / back.y);
    let mouse = cursor_aim(on + back * 80.0, -back, Some(ground), &[drawn], cfg.combat.coax_snap_m).expect("a point");
    let pv = tank.pivot();
    tank.turret_yaw = (mouse.x - pv.x).atan2(mouse.z - pv.y);
    let mut b = Battle::new(&cfg.combat, 5);
    b.coax_from = Some(coax_muzzle(&cfg.gun, &tank));
    let hp0 = inf.squads[0].soldiers[0].hp;
    // Act: one step with the coax held
    let lay = coax_lay(&cfg.combat, &cfg.infantry, &inf, mouse);
    b.step(&rules, &mut inf, &tank, Some(lay), 1.0 / 64.0);
    // Assert
    let tr = b.tracers.iter().rev().find(|t| t.by == COAX_BY).expect("a coax tracer");
    assert_eq!(Some(tr.from), b.coax_from, "the tracer leaves the coax's muzzle");
    let m = &inf.squads[0].soldiers[0];
    assert!(tr.to.xz().distance(m.pos) <= cfg.infantry.body_r_m + 0.05 && (m.y..=m.y + cfg.infantry.body_h_m).contains(&tr.to.y), "the tracer ends in his body: {:?}, his feet {:?}", tr.to, m.pos);
    assert!(m.hp < hp0, "the man took the round ({} -> {})", hp0, m.hp);
}

/// The cursor put on a man 90 degrees off the turret, the coax held: no round leaves while the turret swings toward
/// him (they flew wherever its line swept), and from the moment it is laid nearly every round strikes him.
#[test]
fn the_coax_holds_its_fire_while_the_turret_swings_onto_the_man() {
    // Arrange: a raider 20 m east, the turret pointing north
    let cfg = shipped_config();
    let (c, ic) = (&cfg.combat, &cfg.infantry);
    let pos = TANK + Vec2::new(20.0, 0.0);
    let inf = Infantry { squads: vec![Squad::new(Side::Raider, vec![Soldier::new(0, pos, 0.0, 0.0, ic.hp)])], nav: flat_grid(), selected: None, links: Default::default() };
    let mut tank = Tank::new(&cfg.tank, &Flat, TANK, 0.0);
    let mouse = Vec3::new(pos.x, 0.0, pos.y);
    let mut rng = Lcg(3);
    let (dt, mut cool, mut t) = (1.0 / 64.0, 0.0_f32, 0.0_f32);
    let (mut first, mut hits, mut shots) = (None, 0, 0);
    // Act: 5 s of the fixed step, the turret turning at its speed, a round each coax_rate_s once it may fire
    while t < 5.0 {
        tank.aim_turret(&cfg.tank, Some(mouse), dt);
        cool -= dt;
        let lay = coax_lay(c, ic, &inf, mouse);
        if coax_fires(true, &tank, Some(lay), ic.body_r_m * 0.5) && cool <= 0.0 {
            cool = c.coax_rate_s;
            first.get_or_insert(t);
            let from = coax_muzzle(&cfg.gun, &tank);
            let rolls = (rng.next(), rng.next(), rng.next(), rng.next());
            let dir = coax_dir(from, tank.pivot(), lay, tank.turret_yaw, c.coax_spread_mrad * 0.001, rolls);
            shots += 1;
            hits += u32::from(matches!(coax_flight(c, ic, &inf, &[], from, dir), CoaxHit::Man(0, 0, _)));
        }
        t += dt;
    }
    // Assert: 90 degrees at turret_deg_s, then laid
    let swing = 90.0 / cfg.tank.turret_deg_s;
    let first = first.expect("the coax fires once laid");
    assert!(first >= swing - 0.1 && first <= swing + 0.1, "first round at {first:.2} s, the swing takes {swing:.2} s");
    assert!(shots >= 12 && hits as f32 >= shots as f32 * 0.9, "{hits} of {shots} rounds on him");
}

/// The fight lays the coax before the raiders think; a man found standing may crouch in that same step, before the
/// round flies (seen in the sandbox: every round passed 0.17 m over his head). Laid on him standing, the rounds strike
/// him crouched, at 10, 20 and 35 m.
#[test]
fn a_man_laid_on_standing_who_crouches_before_the_round_flies_is_struck() {
    // Arrange
    let cfg = shipped_config();
    let (c, ic) = (&cfg.combat, &cfg.infantry);
    for d in [10.0, 20.0, 35.0] {
        let pos = TANK + Vec2::new(0.0, d);
        let mut inf = Infantry { squads: vec![Squad::new(Side::Raider, vec![Soldier::new(0, pos, 0.0, 0.0, ic.hp)])], nav: flat_grid(), selected: None, links: Default::default() };
        let mut tank = Tank::new(&cfg.tank, &Flat, TANK, 0.0);
        let pv = tank.pivot();
        tank.turret_yaw = (pos.x - pv.x).atan2(pos.y - pv.y);
        let lay = coax_lay(c, ic, &inf, Vec3::new(pos.x, 0.0, pos.y));
        // Act: he crouches, then the round flies
        inf.squads[0].soldiers[0].crouch = true;
        let from = coax_muzzle(&cfg.gun, &tank);
        let dir = coax_dir(from, tank.pivot(), lay, tank.turret_yaw, 0.0, (0.5, 0.5, 0.5, 0.5));
        // Assert
        assert!(matches!(coax_flight(c, ic, &inf, &[], from, dir), CoaxHit::Man(0, 0, _)), "a {d} m il colpo passa sopra l'uomo accucciato");
    }
}
