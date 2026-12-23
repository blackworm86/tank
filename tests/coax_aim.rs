//! The coax laid with the cursor (the director, 2026-12-20: «la mitragliatrice coassiale é ancora imprecisa da usare,
//! e usando lo zoom dei soldati, non colpisce nulla»; 2026-12-23: «spara solo quando è allineata con il cursore, e il
//! cursore ... si "aggancia" ai piedi del soldato, e spara ai piedi ... non posso "annaffiare" i nemici»).
//!
//! The player puts the cursor on a raider's drawn figure, or on the ground among raiders, seen down the RTS camera's
//! pitch; the game turns it into the coax's point ([`coax_point`]: the man's body at the height the cursor shows, or
//! a chest over the ground), and the coax fires at once, all the while the button is held, along the turret's line
//! at that point's distance and height. Each still case is measured over every bearing round the tank, three heights
//! on the figure and two camera pitches: rounds that strike the man over rounds fired. A flat field.

use std::path::PathBuf;

use bevy::prelude::*;
use rustline::{
    config::GameConfig,
    systems::{
        combat::{Battle, COAX_BY, CoaxHit, Rules, coax_dir, coax_flight},
        gunnery::{DrawnMan, coax_line_h, coax_muzzle, coax_point, cursor_aim},
        infantry::{Infantry, Side, Soldier, Squad},
        pathing::NavGrid,
        tank::{Ground, Tank},
        PlayerControls, coax_target,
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

fn raiders(men: Vec<Soldier>) -> Infantry {
    Infantry { squads: vec![Squad::new(Side::Raider, men)], nav: flat_grid(), selected: None, links: Default::default() }
}

/// A target as the director tried it.
#[derive(Clone, Copy, Debug)]
struct Case {
    d: f32,
    crouch: bool,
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

/// The figure scale the game draws the men at.
fn draw_k(cfg: &GameConfig, big: bool) -> f32 {
    cfg.soldier_model.fig_scale * if big { cfg.aids.fig_big_scale } else { 1.0 }
}

/// The cursor on the world point `on`, the camera looking down `back`: the turret's point (the feet of a man under
/// it, else the ground) and the coax's point, as tank_view.rs `read_controls` finds them.
fn pick(on: Vec3, back: Vec3, drawn: &[DrawnMan], k: f32, line_h: f32) -> (Vec3, Vec3) {
    let (origin, dir) = (on + back * 80.0, -back);
    let ground = on - back * (on.y / back.y);
    let mouse = cursor_aim(origin, dir, Some(ground), drawn).expect("the ground under the cursor");
    (mouse, coax_point(origin, dir, Some(ground), true, drawn, k, line_h).expect("a coax point"))
}

/// One coax round from the tank along its turret's line at `at`: the raider it struck, if any.
fn round_hits(cfg: &GameConfig, inf: &Infantry, tank: &Tank, at: Vec3, rng: &mut Lcg) -> Option<usize> {
    let from = coax_muzzle(&cfg.gun, tank);
    let rolls = (rng.next(), rng.next(), rng.next(), rng.next());
    let dir = coax_dir(from, tank.pivot(), at, tank.turret_yaw, cfg.combat.coax_spread_mrad * 0.001, rolls);
    match coax_flight(&cfg.combat, &cfg.infantry, inf, &[], from, dir) {
        CoaxHit::Man(0, i, _) => Some(i),
        _ => None,
    }
}

/// Rounds that struck a still man over rounds fired, the cursor on his drawn figure, the turret laid on him.
fn rate(cfg: &GameConfig, case: Case) -> (u32, u32) {
    let ic = &cfg.infantry;
    let k = draw_k(cfg, case.big);
    let line_h = coax_line_h(&cfg.combat, ic);
    let mut rng = Lcg(7);
    let (mut hits, mut shots) = (0, 0);
    for pitch in [cfg.camera.pitch_near_deg, (cfg.camera.pitch_near_deg + cfg.camera.pitch_far_deg) * 0.5] {
        let back = cam_back(cfg.camera.start_yaw_deg, pitch);
        for b in 0..12 {
            let bearing = (b as f32 * 30.0 + 7.0).to_radians();
            let pos = TANK + Vec2::new(bearing.sin(), bearing.cos()) * case.d;
            let mut man = Soldier::new(0, pos, 0.0, 0.0, ic.hp);
            man.crouch = case.crouch;
            let drawn = DrawnMan::of(ic, &man, k);
            let inf = raiders(vec![man]);
            for frac in [0.35, 0.55, 0.75] {
                let (mouse, at) = pick(drawn.feet + Vec3::Y * drawn.h * frac, back, &[drawn], k, line_h);
                let mut tank = Tank::new(&cfg.tank, &Flat, TANK, 0.0);
                let pv = tank.pivot();
                tank.turret_yaw = (mouse.x - pv.x).atan2(mouse.z - pv.y);
                for _ in 0..10 {
                    shots += 1;
                    hits += u32::from(round_hits(cfg, &inf, &tank, at, &mut rng).is_some());
                }
            }
        }
    }
    (hits, shots)
}

fn pct(h: (u32, u32)) -> f32 {
    h.0 as f32 / h.1.max(1) as f32
}

/// The measure, printed for the report.
#[test]
fn the_hit_rates_with_the_cursor_on_the_man_are_measured() {
    let cfg = shipped_config();
    for big in [false, true] {
        for crouch in [false, true] {
            for d in [15.0, 30.0, 60.0] {
                let r = rate(&cfg, Case { d, crouch, big });
                println!(
                    "coax {} {} {d:>4} m: {:>5.1}% ({}/{})",
                    if big { "unità grandi" } else { "nessuno zoom" },
                    if crouch { "accucciato" } else { "in piedi" },
                    pct(r) * 100.0,
                    r.0,
                    r.1
                );
            }
        }
    }
}

/// With the cursor anywhere on a still man's figure, standing or crouched, the coax strikes him nearly always out to
/// 35 m.
#[test]
fn the_coax_strikes_a_still_man_under_the_cursor() {
    let cfg = shipped_config();
    for crouch in [false, true] {
        for d in [10.0, 20.0, 35.0] {
            let r = pct(rate(&cfg, Case { d, crouch, big: false }));
            assert!(r >= 0.85, "{} a {d} m: {:.0}% dei colpi", if crouch { "accucciato" } else { "in piedi" }, r * 100.0);
        }
    }
}

/// «Unità grandi» only draws the men larger: the cursor on the larger figure strikes the man as often as without.
#[test]
fn the_large_figures_are_hit_as_often_as_the_plain_ones() {
    let cfg = shipped_config();
    for crouch in [false, true] {
        for d in [10.0, 20.0, 35.0] {
            let plain = pct(rate(&cfg, Case { d, crouch, big: false }));
            let big = pct(rate(&cfg, Case { d, crouch, big: true }));
            assert!(big >= 0.8 && (big - plain).abs() <= 0.05, "a {d} m (accucciato {crouch}): grandi {big:.2}, normali {plain:.2}");
        }
    }
}

/// The cursor at the top of a man's enlarged figure (his head drawn 3 m up) lays the coax inside his real body, not
/// over it; at the bottom, not under his feet. No snap: a cursor beside him is not on him.
#[test]
fn the_cursor_on_an_enlarged_figure_lays_the_coax_inside_the_real_body() {
    // Arrange: a standing and a crouched man drawn with «unità grandi»
    let cfg = shipped_config();
    let ic = &cfg.infantry;
    let k = draw_k(&cfg, true);
    let line_h = coax_line_h(&cfg.combat, ic);
    let back = cam_back(cfg.camera.start_yaw_deg, cfg.camera.pitch_near_deg);
    for crouch in [false, true] {
        let mut man = Soldier::new(0, TANK + Vec2::new(0.0, 25.0), 0.0, 0.0, ic.hp);
        man.crouch = crouch;
        let body = ic.body_h_m * if crouch { ic.crouch_k } else { 1.0 };
        let drawn = DrawnMan::of(ic, &man, k);
        for frac in [0.05, 0.5, 0.97] {
            // Act
            let (mouse, at) = pick(drawn.feet + Vec3::Y * drawn.h * frac, back, &[drawn], k, line_h);
            // Assert
            assert_eq!(mouse, drawn.feet, "the cannon lays on his feet");
            assert!(at.xz() == drawn.feet.xz() && at.y > 0.0 && at.y < body, "a {frac} della figura (accucciato {crouch}): {at:?}, corpo {body} m");
        }
        // a cursor on the ground 1.5 m beside him stays on the ground
        let side = drawn.feet + Vec3::new(drawn.r + 1.5, 0.0, 0.0);
        let (mouse, at) = pick(side, back, &[drawn], k, line_h);
        assert!(mouse.distance(side) < 1e-3 && (at - side - Vec3::Y * line_h).length() < 1e-3, "no snap: {mouse:?} {at:?}");
    }
}

/// The tracer the battle draws for a coax round is the round's own simulated line: from the coax's muzzle to the point
/// where it struck the man under the cursor, inside his body, and he took the round.
#[test]
fn the_coax_tracer_runs_along_the_simulated_round_to_the_man_it_struck() {
    // Arrange: a raider 20 m north-east, the cursor on his drawn chest, the turret on him
    let cfg = shipped_config();
    let rules = Rules { combat: &cfg.combat, enemy: &cfg.enemy, ai: &cfg.ai, inf: &cfg.infantry, roles: &cfg.role, pc: &cfg.pathing, tank: &cfg.tank };
    let mut inf = raiders(vec![Soldier::new(0, TANK + Vec2::new(14.0, 14.0), 0.0, 0.0, cfg.infantry.hp)]);
    let mut tank = Tank::new(&cfg.tank, &Flat, TANK, 0.0);
    let k = draw_k(&cfg, true);
    let drawn = DrawnMan::of(&cfg.infantry, &inf.squads[0].soldiers[0], k);
    let back = cam_back(cfg.camera.start_yaw_deg, cfg.camera.pitch_near_deg);
    let (mouse, at) = pick(drawn.feet + Vec3::Y * drawn.h * 0.6, back, &[drawn], k, coax_line_h(&cfg.combat, &cfg.infantry));
    let pv = tank.pivot();
    tank.turret_yaw = (mouse.x - pv.x).atan2(mouse.z - pv.y);
    let mut b = Battle::new(&cfg.combat, 5);
    b.coax_from = Some(coax_muzzle(&cfg.gun, &tank));
    let hp0 = inf.squads[0].soldiers[0].hp;
    // Act: one step with the coax held
    b.step(&rules, &mut inf, &tank, Some(at), 1.0 / 64.0);
    // Assert
    let tr = b.tracers.iter().rev().find(|t| t.by == COAX_BY).expect("a coax tracer");
    assert_eq!(Some(tr.from), b.coax_from, "the tracer leaves the coax's muzzle");
    let m = &inf.squads[0].soldiers[0];
    assert!(tr.to.xz().distance(m.pos) <= cfg.infantry.body_r_m + 0.05 && (m.y..=m.y + cfg.infantry.body_h_m).contains(&tr.to.y), "the tracer ends in his body: {:?}, his feet {:?}", tr.to, m.pos);
    assert!(m.hp < hp0, "the man took the round ({} -> {})", hp0, m.hp);
}

/// The coax held, the cursor on a man 90 degrees off the turret: the fight is given the cursor's coax point at once
/// (no wait for the turret, which the controls do not even know), the mouse when the point was found for another
/// mouse, and nothing with the button up.
#[test]
fn the_held_coax_is_laid_on_the_cursors_point_at_once() {
    // Arrange
    let mouse = Vec3::new(120.0, 0.0, 100.0);
    let point = mouse + Vec3::Y * 0.88;
    let mut c = PlayerControls { mouse: Some(mouse), coax: true, coax_at: Some((mouse, point)), ..Default::default() };
    // Act / Assert
    assert_eq!(coax_target(&c), Some(point), "held: the coax point");
    c.coax_at = Some((mouse + Vec3::X, point));
    assert_eq!(coax_target(&c), Some(mouse), "a stale point: the mouse");
    c.coax = false;
    assert_eq!(coax_target(&c), None, "the button up: no fire");
}

/// The cursor put on a man 90 degrees off the turret, the coax held: the first round leaves on the first step, and
/// every round goes along the turret's line as it swings, not along the cursor's (the old rule held fire till the
/// turret was laid, the director: «spara solo quando è allineata con il cursore»).
#[test]
fn the_coax_fires_at_once_along_the_turret_while_it_swings() {
    // Arrange: a raider 20 m east, the turret pointing north
    let cfg = shipped_config();
    let rules = Rules { combat: &cfg.combat, enemy: &cfg.enemy, ai: &cfg.ai, inf: &cfg.infantry, roles: &cfg.role, pc: &cfg.pathing, tank: &cfg.tank };
    let pos = TANK + Vec2::new(20.0, 0.0);
    let mut inf = raiders(vec![Soldier::new(0, pos, 0.0, 0.0, 1e5)]);
    let mut tank = Tank::new(&cfg.tank, &Flat, TANK, 0.0);
    let mouse = Vec3::new(pos.x, 0.0, pos.y);
    let at = mouse + Vec3::Y * coax_line_h(&cfg.combat, &cfg.infantry);
    let mut b = Battle::new(&cfg.combat, 3);
    b.raiders_still = true;
    let (dt, mut t) = (1.0 / 64.0, 0.0_f32);
    let (mut first, mut seen, mut off) = (None, 0, 0.0_f32);
    // Act: 3 s of the fixed step, the turret turning at its speed
    while t < 3.0 {
        tank.aim_turret(&cfg.tank, Some(mouse), dt);
        b.coax_from = Some(coax_muzzle(&cfg.gun, &tank));
        b.step(&rules, &mut inf, &tank, Some(at), dt);
        for tr in b.tracers.iter().filter(|tr| tr.by == COAX_BY && tr.age == 0.0) {
            first.get_or_insert(t);
            seen += 1;
            let d = (tr.to - tr.from).xz();
            off = off.max((d.x.atan2(d.y) - tank.turret_yaw).abs());
        }
        t += dt;
    }
    // Assert: a round on the first step, one every coax_rate_s (heat and jam aside), each on the turret's bearing
    assert_eq!(first, Some(0.0), "the coax fires at once");
    assert!(seen as f32 >= 3.0 / cfg.combat.coax_rate_s * 0.6, "{seen} rounds in 3 s");
    assert!(off < 0.08, "a round {off:.3} rad off the turret's line");
}

/// The cursor on the ground among raiders: the coax holds its line a chest high at the cursor's distance, so a cursor a
/// metre short of a man or past him still sends the rounds through him. Laid on the ground itself (`line_h` 0, the
/// rule before 2026-12-23 for a cursor off the men) the same rounds come down in front of him.
#[test]
fn a_cursor_on_the_ground_by_a_man_still_sends_the_rounds_through_him() {
    // Arrange
    let cfg = shipped_config();
    let ic = &cfg.infantry;
    let back = cam_back(cfg.camera.start_yaw_deg, cfg.camera.pitch_near_deg);
    let rate = |line_h: f32, crouch: bool, d: f32| {
        let mut rng = Lcg(11);
        let (mut hits, mut shots) = (0, 0);
        for b in 0..12 {
            let bearing = (b as f32 * 30.0 + 7.0).to_radians();
            let u = Vec2::new(bearing.sin(), bearing.cos());
            let pos = TANK + u * d;
            let mut man = Soldier::new(0, pos, 0.0, 0.0, ic.hp);
            man.crouch = crouch;
            let inf = raiders(vec![man]);
            for off in [-1.0, 1.0] {
                let g = pos + u * off;
                // Act: the cursor on the ground there, no figure under it
                let (mouse, at) = pick(Vec3::new(g.x, 0.0, g.y), back, &[], 1.0, line_h);
                let mut tank = Tank::new(&cfg.tank, &Flat, TANK, 0.0);
                let pv = tank.pivot();
                tank.turret_yaw = (mouse.x - pv.x).atan2(mouse.z - pv.y);
                for _ in 0..10 {
                    shots += 1;
                    hits += u32::from(round_hits(&cfg, &inf, &tank, at, &mut rng).is_some());
                }
            }
        }
        (hits, shots)
    };
    let line_h = coax_line_h(&cfg.combat, ic);
    for crouch in [false, true] {
        for d in [15.0, 30.0] {
            let (lifted, ground) = (pct(rate(line_h, crouch, d)), pct(rate(0.0, crouch, d)));
            println!("cursore a terra a 1 m dall'uomo, {d} m, accucciato {crouch}: linea al petto {:.0}%, linea a terra {:.0}%", lifted * 100.0, ground * 100.0);
            // Assert
            assert!(lifted >= 0.85, "a {d} m (accucciato {crouch}): {:.0}%", lifted * 100.0);
            assert!(lifted >= ground + 0.25, "a {d} m (accucciato {crouch}): al petto {lifted:.2}, a terra {ground:.2}");
        }
    }
}

/// One pass over a group of four standing (or crouched) across the line `d` metres north, at -3, -1, +1 and +3 m:
/// the cursor swept over the ground from 4 m left of the group's middle to 4 m right in two seconds, the turret
/// starting `start_deg` left of the sweep's start and following the cursor at its speed, the coax firing all along
/// at its rate. The rounds on each man, and the rounds fired.
fn sweep(cfg: &GameConfig, d: f32, crouch: bool, start_deg: f32, seed: u64) -> ([u32; 4], u32) {
    let ic = &cfg.infantry;
    let men: Vec<Soldier> = [-3.0, -1.0, 1.0, 3.0]
        .into_iter()
        .map(|x| {
            let mut m = Soldier::new(0, TANK + Vec2::new(x, d), 0.0, 0.0, ic.hp);
            m.crouch = crouch;
            m
        })
        .collect();
    let inf = raiders(men);
    let back = cam_back(cfg.camera.start_yaw_deg, cfg.camera.pitch_near_deg);
    let line_h = coax_line_h(&cfg.combat, ic);
    let mut tank = Tank::new(&cfg.tank, &Flat, TANK, 0.0);
    let pv = tank.pivot();
    tank.turret_yaw = (TANK.x - 4.0 - pv.x).atan2(TANK.y + d - pv.y) - start_deg.to_radians();
    let mut rng = Lcg(seed);
    let (dt, mut t, mut cool) = (1.0 / 64.0, 0.0_f32, 0.0_f32);
    let (mut struck, mut shots) = ([0u32; 4], 0);
    while t < 2.0 {
        let x = -4.0 + 8.0 * t / 2.0;
        let (mouse, at) = pick(Vec3::new(TANK.x + x, 0.0, TANK.y + d), back, &[], 1.0, line_h);
        tank.aim_turret(&cfg.tank, Some(mouse), dt);
        cool -= dt;
        if cool <= 0.0 {
            cool = cfg.combat.coax_rate_s;
            shots += 1;
            if let Some(i) = round_hits(cfg, &inf, &tank, at, &mut rng) {
                struck[i] += 1;
            }
        }
        t += dt;
    }
    (struck, shots)
}

/// The measure of a pass over a group, printed for the director (the coordinator, 2026-12-23: a round every
/// 0.23 s may leave spraying weak): men struck of four, over 20 scatters, at 15 and 30 m, standing and crouched,
/// the turret already on the group's edge or 45 degrees off when the button is pressed.
#[test]
fn the_men_struck_in_a_pass_over_a_group_are_measured() {
    let cfg = shipped_config();
    for start in [0.0, 45.0] {
        for crouch in [false, true] {
            for d in [15.0, 30.0] {
                let mut count = [0u32; 5];
                let (mut hits, mut shots) = (0, 0);
                for seed in 1..=20 {
                    let (s, n) = sweep(&cfg, d, crouch, start, seed);
                    count[s.iter().filter(|&&k| k > 0).count()] += 1;
                    hits += s.iter().sum::<u32>();
                    shots += n;
                }
                let mean = (1..=4).map(|k| k as f32 * count[k] as f32).sum::<f32>() / 20.0;
                println!(
                    "passata di 2 s sul gruppo, {d} m, {}, torretta {start}° fuori: uomini colpiti in media {mean:.2} su 4 (0..4 uomini: {count:?} passate su 20), colpi a segno {hits}/{shots}",
                    if crouch { "accucciati" } else { "in piedi" }
                );
            }
        }
    }
}

/// Spraying: a group of four across the line at 30 m, the cursor swept over the ground from one side to the other in
/// two seconds, the turret following it at its speed and the coax firing all along: the burst crosses the bodies,
/// three men or more struck.
#[test]
fn a_burst_swept_over_a_group_strikes_most_of_its_men() {
    // Arrange
    let cfg = shipped_config();
    // Act
    let (struck, shots) = sweep(&cfg, 30.0, false, 0.0, 5);
    // Assert
    println!("raffica sul gruppo a 30 m: {} a segno su {shots}, per uomo {struck:?}", struck.iter().sum::<u32>());
    assert!(struck.iter().filter(|&&n| n > 0).count() >= 3, "men struck {struck:?} of {shots} rounds");
}
