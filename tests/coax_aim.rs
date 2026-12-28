//! The player's aim (the director, 2026-12-28: «il "mirino" con il cerchio di impatto delle armi si aggancia sempre ai
//! piedi delle unità di fanteria», «il punto di impatto della mitragliatrice coassiale è spostato in avanti»; before,
//! 2026-12-23: «spara solo quando è allineata con il cursore», «non posso "annaffiare" i nemici»).
//!
//! One rule for every weapon ([`cursor_aim`]): the point aimed at is on the camera's ray under the cross, on the first
//! thing the ray meets: a man's figure as drawn, a vehicle's body, a wall, the ground. The coax fires at once, all the
//! while the button is held, along the turret's line at that point's distance and height, and what the cross covers is
//! what its rounds strike. Each still case is measured over every bearing round the tank, three heights on the figure
//! and two camera pitches: rounds that strike the man over rounds fired. A flat field.

use std::path::PathBuf;

use bevy::prelude::*;
use rustline::{
    config::GameConfig,
    systems::{
        combat::{Battle, COAX_BY, CoaxHit, Rules, coax_dir, coax_flight, player_flight},
        gunnery::{DrawnMan, coax_muzzle, cursor_aim, slide_aim},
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

/// The aim of a cross that covers the world point `on`, the camera looking down `back`, as tank_view.rs
/// `read_controls` finds it.
fn pick(on: Vec3, back: Vec3, figs: &[DrawnMan]) -> Vec3 {
    let ground = on - back * (on.y / back.y);
    cursor_aim(on + back * 80.0, -back, Some(ground), figs).expect("the ground under the cursor")
}

/// The turret of a tank at [`TANK`] laid on `at`.
fn laid(cfg: &GameConfig, at: Vec3) -> Tank {
    let mut tank = Tank::new(&cfg.tank, &Flat, TANK, 0.0);
    let pv = tank.pivot();
    tank.turret_yaw = (at.x - pv.x).atan2(at.z - pv.y);
    tank
}

/// One coax round from the tank along its turret's line at `at`: what it met.
fn round(cfg: &GameConfig, inf: &Infantry, tank: &Tank, at: Vec3, rng: &mut Lcg) -> CoaxHit {
    let from = coax_muzzle(&cfg.gun, tank);
    let rolls = (rng.next(), rng.next(), rng.next(), rng.next());
    let dir = coax_dir(from, tank.pivot(), at, tank.turret_yaw, cfg.combat.coax_spread_mrad * 0.001, rolls);
    coax_flight(&cfg.combat, &cfg.infantry, inf, &[], from, dir)
}

/// [`round`]: the raider it struck, if any.
fn round_hits(cfg: &GameConfig, inf: &Infantry, tank: &Tank, at: Vec3, rng: &mut Lcg) -> Option<usize> {
    match round(cfg, inf, tank, at, rng) {
        CoaxHit::Man(0, i, _) => Some(i),
        _ => None,
    }
}

/// Rounds that struck a still man over rounds fired, the cursor on his drawn figure, the turret laid on him.
fn rate(cfg: &GameConfig, case: Case) -> (u32, u32) {
    let ic = &cfg.infantry;
    let mut rng = Lcg(7);
    let (mut hits, mut shots) = (0, 0);
    for pitch in [cfg.camera.pitch_near_deg, (cfg.camera.pitch_near_deg + cfg.camera.pitch_far_deg) * 0.5] {
        let back = cam_back(cfg.camera.start_yaw_deg, pitch);
        for b in 0..12 {
            let bearing = (b as f32 * 30.0 + 7.0).to_radians();
            let pos = TANK + Vec2::new(bearing.sin(), bearing.cos()) * case.d;
            let mut man = Soldier::new(0, pos, 0.0, 0.0, ic.hp);
            man.crouch = case.crouch;
            let drawn = DrawnMan::of(ic, &man);
            let inf = raiders(vec![man]);
            for frac in [0.2, 0.55, 0.75] {
                let at = pick(drawn.feet + Vec3::Y * drawn.h * frac, back, &[drawn]);
                let tank = laid(cfg, at);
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
    for crouch in [false, true] {
        for d in [15.0, 30.0, 40.0, 60.0, 80.0] {
            let r = rate(&cfg, Case { d, crouch });
            println!("coax {} {d:>4} m: {:>5.1}% ({}/{})", if crouch { "accucciato" } else { "in piedi" }, pct(r) * 100.0, r.0, r.1);
        }
    }
}

/// With the cursor on a still man's figure, legs or chest, standing or crouched, the coax strikes him nearly always out
/// to 35 m.
#[test]
fn the_coax_strikes_a_still_man_under_the_cursor() {
    let cfg = shipped_config();
    for crouch in [false, true] {
        for d in [10.0, 20.0, 35.0] {
            let r = pct(rate(&cfg, Case { d, crouch }));
            assert!(r >= 0.85, "{} a {d} m: {:.0}% dei colpi", if crouch { "accucciato" } else { "in piedi" }, r * 100.0);
        }
    }
}

/// Wherever the cross is on a man (head, chest, legs, his side) or a vehicle, from every side and at both ends of the
/// zoom, the aim is on the camera's ray, so on the screen it stands under the cross, and inside the figure: never at
/// his feet, never on his middle line. The cross off him, it is on the ground.
#[test]
fn the_aim_is_always_on_the_ray_under_the_cross() {
    let cfg = shipped_config();
    let ic = &cfg.infantry;
    let tank = DrawnMan { feet: Vec3::new(110.0, 0.0, 120.0), h: 2.6, r: 2.2 };
    for crouch in [false, true] {
        let mut man = Soldier::new(0, TANK + Vec2::new(0.0, 25.0), 0.0, 0.0, ic.hp);
        man.crouch = crouch;
        for fig in [DrawnMan::of(ic, &man), tank] {
            for pitch in [cfg.camera.pitch_near_deg, cfg.camera.pitch_far_deg] {
                for yaw in (0..8).map(|k| k as f32 * 45.0 + 3.0) {
                    let back = cam_back(yaw, pitch);
                    let right = Vec3::new(back.z, 0.0, -back.x).normalize();
                    for frac in [0.05, 0.2, 0.6, 0.9] {
                        for side in [-0.8, 0.0, 0.5] {
                            let on = fig.feet + Vec3::Y * fig.h * frac + right * fig.r * side;
                            // Act
                            let p = pick(on, back, &[fig]);
                            // Assert
                            let off = (p - on) - back * (p - on).dot(back);
                            assert!(off.length() < 1e-3, "{} m off the ray, at {frac} of the figure, side {side}", off.length());
                            assert!(p.xz().distance(fig.feet.xz()) <= fig.r + 1e-3 && (-1e-3..=fig.h + 1e-3).contains(&p.y), "outside the figure: {p:?}");
                        }
                    }
                    let beside = fig.feet + right * (fig.r + 1.0);
                    assert!(pick(beside, back, &[fig]).distance(beside) < 1e-3, "beside him it is the ground");
                }
            }
        }
    }
}

/// The cursor drawn slowly up a man from the ground before him, a centimetre at a time: the aim moves with it, no jump,
/// till the cross leaves his head for the ground behind.
#[test]
fn the_aim_climbs_a_man_without_a_jump() {
    let cfg = shipped_config();
    let man = Soldier::new(0, TANK + Vec2::new(0.0, 25.0), 0.0, 0.0, 100.0);
    let fig = DrawnMan::of(&cfg.infantry, &man);
    let back = cam_back(cfg.camera.start_yaw_deg, cfg.camera.pitch_near_deg);
    let toward = Vec3::new(back.x, 0.0, back.z).normalize();
    let (mut last, mut worst) = (None::<Vec3>, 0.0f32);
    // Act: from half a metre before his figure to his crown
    for k in 0..400 {
        let s = k as f32 * 0.01 - fig.r - 0.5;
        let on = if s < 0.0 { fig.feet - toward * s } else { fig.feet + Vec3::Y * s };
        if on.y > fig.h {
            break;
        }
        let p = pick(on, back, &[fig]);
        if let Some(q) = last {
            worst = worst.max(p.distance(q));
        }
        last = Some(p);
    }
    // Assert: the old rule jumped to his feet, half a metre and more
    assert!(worst < 0.06, "a jump of {worst:.2} m");
}

/// The cross on open ground: the coax's rounds come down round it, their middle on it, not past it (they flew on 0.88 m
/// over it before 2026-12-28 and came down 10 m further on).
#[test]
fn on_the_ground_the_rounds_come_down_round_the_cross() {
    let cfg = shipped_config();
    let inf = raiders(Vec::new());
    let back = cam_back(cfg.camera.start_yaw_deg, cfg.camera.pitch_near_deg);
    for d in [15.0, 40.0, 80.0] {
        let mut rng = Lcg(3);
        let g = Vec3::new(TANK.x + 3.0, 0.0, TANK.y + d);
        let at = pick(g, back, &[]);
        let tank = laid(&cfg, at);
        let mut along = Vec::new();
        for _ in 0..200 {
            let CoaxHit::Wall(p) = round(&cfg, &inf, &tank, at, &mut rng) else { panic!("a round that met no ground") };
            along.push((p.xz() - tank.pivot()).length() - (g.xz() - tank.pivot()).length());
        }
        let mean = along.iter().sum::<f32>() / along.len() as f32;
        println!("coassiale a terra a {d} m: in media {mean:+.2} m oltre la croce");
        assert!(mean.abs() < 0.3 + 0.01 * d, "a {d} m: {mean:+.2} m past the cross");
    }
}

/// A round of the player's that the cross lays on a vehicle's side strikes it, out to the edge of its body; one laid
/// beside it passes.
#[test]
fn the_coax_strikes_a_vehicle_wherever_the_cross_is_on_it() {
    let cfg = shipped_config();
    let inf = raiders(Vec::new());
    let body = DrawnMan { feet: Vec3::new(TANK.x, 0.0, TANK.y + 30.0), h: 2.4, r: 2.3 };
    let back = cam_back(cfg.camera.start_yaw_deg, cfg.camera.pitch_near_deg);
    let right = Vec3::new(back.z, 0.0, -back.x).normalize();
    for side in [-0.85, -0.5, 0.0, 0.5, 0.85] {
        let at = pick(body.feet + Vec3::Y * 1.2 + right * body.r * side, back, &[body]);
        let tank = laid(&cfg, at);
        let from = coax_muzzle(&cfg.gun, &tank);
        let dir = coax_dir(from, tank.pivot(), at, tank.turret_yaw, 0.0, (0.5, 0.5, 0.5, 0.5));
        let hit = player_flight(&cfg.combat, &cfg.infantry, &inf, &[], &[(9, body)], Some(at), from, dir);
        assert!(matches!(hit, CoaxHit::Hull(9, _)), "side {side}: {hit:?}");
    }
}

/// The player's rounds meet a raider's figure as drawn, the others' his body; our own men are met by their bodies.
#[test]
fn only_the_players_rounds_meet_the_figure_as_drawn() {
    let cfg = shipped_config();
    let ic = &cfg.infantry;
    let mut inf = raiders(vec![Soldier::new(0, TANK, 0.0, 0.0, 100.0)]);
    let edge = Vec3::new(TANK.x, ic.body_h_m + 0.2, TANK.y);
    assert_eq!((inf.struck_by_ours(edge, ic), inf.struck_at(edge, ic)), (Some((0, 0)), None));
    inf.squads[0].side = Side::Player;
    assert_eq!(inf.struck_by_ours(edge, ic), None, "no more of ours struck than before");
    assert_eq!(inf.struck_by_ours(edge - Vec3::Y * 0.5, ic), Some((0, 0)));
    // the Rats' power armour, 2.7 m tall, is met up to its head
    let exo = cfg.role.iter().position(|r| r.id == "exo").expect("the power armour's role");
    inf.squads[0].side = Side::Raider;
    inf.squads[0].soldiers[0].role = exo;
    assert_eq!(inf.struck_by_ours(Vec3::new(TANK.x, 3.3, TANK.y), ic), Some((0, 0)));
}

/// The cross leaving a man's edge for the ground behind him: the aim stays on the cross's ray on every frame, the turret
/// can follow it, and it gets to the ground within a fraction of a second; another target far off is aimed at at once.
#[test]
fn past_a_mans_edge_the_aim_slides_along_the_crosss_ray() {
    let (origin, dir) = (Vec3::new(-20.0, 40.0, 30.0), (Vec3::new(8.0, 1.5, 15.0) - Vec3::new(-20.0, 40.0, 30.0)).normalize());
    let man = Vec3::new(8.0, 1.5, 15.0);
    let ground = origin + dir * (origin.y / -dir.y);
    let pivot = Vec2::ZERO;
    let bearing = |p: Vec3| p.x.atan2(p.z);
    let step = 40f32.to_radians() / 60.0;
    let (mut at, mut n) = (man, 0);
    while at != ground {
        let next = slide_aim(at, origin, dir, ground, pivot, step, 0.3);
        assert!((next - origin).normalize().dot(dir) > 1.0 - 1e-6, "off the ray");
        assert!((bearing(next) - bearing(at)).abs() <= step * 1.01, "faster than the turret");
        (at, n) = (next, n + 1);
        assert!(n < 20, "never there");
    }
    assert!(n > 1, "the case turns the turret more than one step");
    assert_eq!(slide_aim(man, origin, dir, ground, pivot, step, 0.01), ground);
}

/// A config from before 2026-12-28, with the large men's keys and the coax's lift, still loads.
#[test]
fn a_config_with_the_old_keys_still_loads() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let text = std::fs::read_to_string(root.join("config/game.toml")).expect("config/game.toml");
    let content = rustline::content::data::load(&root.join("data")).expect("data/ loads").0;
    let old = text.replacen("\n[aids]", "\n[aids]\nfig_big = true\nfig_big_scale = 1.4", 1).replacen("\ncoax_muzzle_m", "\nbullet_lift_m = 0.6\ncoax_muzzle_m", 1);
    assert_ne!(old, text);
    let cfg = GameConfig::from_toml_str(&old, "old", &content).expect("the old keys are left alone");
    assert_eq!(cfg.infantry.drawn.k, cfg.soldier_model.fig_scale, "one size for the men");
}

/// The tracer the battle draws for a coax round is the round's own simulated line: from the coax's muzzle to the point
/// where it struck the man under the cursor, on his figure, and he took the round.
#[test]
fn the_coax_tracer_runs_along_the_simulated_round_to_the_man_it_struck() {
    // Arrange: a raider 20 m north-east, the cursor on his drawn chest, the turret on him
    let cfg = shipped_config();
    let rules = Rules { combat: &cfg.combat, enemy: &cfg.enemy, ai: &cfg.ai, inf: &cfg.infantry, roles: &cfg.role, pc: &cfg.pathing, tank: &cfg.tank };
    let mut inf = raiders(vec![Soldier::new(0, TANK + Vec2::new(14.0, 14.0), 0.0, 0.0, cfg.infantry.hp)]);
    let mut tank = Tank::new(&cfg.tank, &Flat, TANK, 0.0);
    let drawn = DrawnMan::of(&cfg.infantry, &inf.squads[0].soldiers[0]);
    let back = cam_back(cfg.camera.start_yaw_deg, cfg.camera.pitch_near_deg);
    let at = pick(drawn.feet + Vec3::Y * drawn.h * 0.6, back, &[drawn]);
    let pv = tank.pivot();
    tank.turret_yaw = (at.x - pv.x).atan2(at.z - pv.y);
    let mut b = Battle::new(&cfg.combat, 5);
    b.coax_from = Some(coax_muzzle(&cfg.gun, &tank));
    let hp0 = inf.squads[0].soldiers[0].hp;
    // Act: one step with the coax held
    b.step(&rules, &mut inf, &tank, Some(at), 1.0 / 64.0);
    // Assert
    let tr = b.tracers.iter().rev().find(|t| t.by == COAX_BY).expect("a coax tracer");
    assert_eq!(Some(tr.from), b.coax_from, "the tracer leaves the coax's muzzle");
    let m = &inf.squads[0].soldiers[0];
    assert!(tr.to.xz().distance(m.pos) <= drawn.r + 0.05 && (m.y..=m.y + drawn.h).contains(&tr.to.y), "the tracer ends on his figure: {:?}, his feet {:?}", tr.to, m.pos);
    assert!(m.hp < hp0, "the man took the round ({} -> {})", hp0, m.hp);
}

/// The coax held, the fight is given the point under the cross, the cannon's own, at once (no wait for the turret, which
/// the controls do not even know); nothing with the button up.
#[test]
fn the_held_coax_is_laid_on_the_cannons_point_at_once() {
    let mouse = Vec3::new(120.0, 1.1, 100.0);
    let mut c = PlayerControls { mouse: Some(mouse), coax: true, ..Default::default() };
    assert_eq!(coax_target(&c), Some(mouse));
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
    let mouse = Vec3::new(pos.x, 1.2, pos.y);
    let mut b = Battle::new(&cfg.combat, 3);
    b.raiders_still = true;
    let (dt, mut t) = (1.0 / 64.0, 0.0_f32);
    let (mut first, mut seen, mut off) = (None, 0, 0.0_f32);
    // Act: 3 s of the fixed step, the turret turning at its speed
    while t < 3.0 {
        tank.aim_turret(&cfg.tank, Some(mouse), dt);
        b.coax_from = Some(coax_muzzle(&cfg.gun, &tank));
        b.step(&rules, &mut inf, &tank, Some(mouse), dt);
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

/// One pass over a group of four standing (or crouched) across the line `d` metres north, at -3, -1, +1 and +3 m:
/// the cross swept over them at `over` metres from the ground, from 4 m left of the group's middle to 4 m right in two
/// seconds, on their figures as it passes them and on the ground behind between them, the turret
/// starting `start_deg` left of the sweep's start and following the cursor at its speed, the coax firing all along
/// at its rate. The rounds on each man, and the rounds fired.
fn sweep(cfg: &GameConfig, d: f32, crouch: bool, start_deg: f32, over: f32, seed: u64) -> ([u32; 4], u32) {
    let ic = &cfg.infantry;
    let men: Vec<Soldier> = [-3.0, -1.0, 1.0, 3.0]
        .into_iter()
        .map(|x| {
            let mut m = Soldier::new(0, TANK + Vec2::new(x, d), 0.0, 0.0, ic.hp);
            m.crouch = crouch;
            m
        })
        .collect();
    let figs: Vec<DrawnMan> = men.iter().map(|m| DrawnMan::of(ic, m)).collect();
    let inf = raiders(men);
    let back = cam_back(cfg.camera.start_yaw_deg, cfg.camera.pitch_near_deg);
    let mut tank = Tank::new(&cfg.tank, &Flat, TANK, 0.0);
    let pv = tank.pivot();
    tank.turret_yaw = (TANK.x - 4.0 - pv.x).atan2(TANK.y + d - pv.y) - start_deg.to_radians();
    let mut rng = Lcg(seed);
    let (dt, mut t, mut cool) = (1.0 / 64.0, 0.0_f32, 0.0_f32);
    let (mut struck, mut shots) = ([0u32; 4], 0);
    while t < 2.0 {
        let x = -4.0 + 8.0 * t / 2.0;
        let at = pick(Vec3::new(TANK.x + x, over, TANK.y + d), back, &figs);
        tank.aim_turret(&cfg.tank, Some(at), dt);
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
    for (start, over) in [(0.0, 0.9), (45.0, 0.9), (0.0, 0.0)] {
        for crouch in [false, true] {
            for d in [15.0, 30.0] {
                let mut count = [0u32; 5];
                let (mut hits, mut shots) = (0, 0);
                for seed in 1..=20 {
                    let (s, n) = sweep(&cfg, d, crouch, start, over, seed);
                    count[s.iter().filter(|&&k| k > 0).count()] += 1;
                    hits += s.iter().sum::<u32>();
                    shots += n;
                }
                let mean = (1..=4).map(|k| k as f32 * count[k] as f32).sum::<f32>() / 20.0;
                println!(
                    "passata di 2 s sul gruppo, {d} m, {}, croce a {over} m da terra, torretta {start}° fuori: uomini colpiti in media {mean:.2} su 4 (0..4 uomini: {count:?} passate su 20), colpi a segno {hits}/{shots}",
                    if crouch { "accucciati" } else { "in piedi" }
                );
            }
        }
    }
}

/// Spraying: a group of four across the line at 30 m, the cross swept over their bodies from one side to the other in
/// two seconds, the turret following it at its speed and the coax firing all along: the burst crosses the bodies,
/// three men or more struck.
#[test]
fn a_burst_swept_over_a_group_strikes_most_of_its_men() {
    // Arrange
    let cfg = shipped_config();
    // Act
    let (struck, shots) = sweep(&cfg, 30.0, false, 0.0, 0.9, 5);
    // Assert
    println!("raffica sul gruppo a 30 m: {} a segno su {shots}, per uomo {struck:?}", struck.iter().sum::<u32>());
    assert!(struck.iter().filter(|&&n| n > 0).count() >= 3, "men struck {struck:?} of {shots} rounds");
}
