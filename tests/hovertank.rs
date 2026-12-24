//! The Rats' hovertank (design/ratti-nuove-unita.md §1.2): fast, no malus on any ground nor on the middling slopes, no
//! cliffs nor walls, across deep rivers and lakes; back a step at each shot by the table of §1.2 (its numbers in the
//! data), stopped by a wall or a tree without harm. The numbers are the shipped ones.

use std::path::PathBuf;

use bevy::prelude::*;
use rustline::{
    config::GameConfig,
    content::data::{self, Content},
    systems::{
        gunnery, hull,
        recoil::{Recoil, RecoilTable},
        tank::{DriveInput, Ground, Tank, TankCfg},
    },
};

const DT: f32 = 1.0 / 60.0;
const FWD: DriveInput = DriveInput { fwd: 1.0, turn: 0.0, fast: true };

fn shipped() -> (GameConfig, Content) {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let cfg = GameConfig::load(&root.join("config/game.toml")).expect("config/game.toml loads");
    let content = data::load(&root.join("data")).expect("data/ loads").0;
    (cfg, content)
}

/// The tank's numbers with hull `id` on.
fn tank_cfg(id: &str) -> TankCfg {
    let (mut cfg, content) = shipped();
    hull::apply(&mut cfg, &content, id).unwrap();
    cfg.tank
}

/// The hovertank's recoil from the shipped data, nothing pending.
fn recoil() -> Recoil {
    let (_, content) = shipped();
    Recoil { table: RecoilTable::from_content(&content, "hovertank"), ..default() }
}

/// A ground of (x, z) → (height, water), soft sand where `soft` is; a 200 m square.
struct Land {
    f: Box<dyn Fn(f32, f32) -> (f32, f32)>,
    soft: bool,
}

impl Land {
    fn new(f: impl Fn(f32, f32) -> (f32, f32) + 'static) -> Self {
        Self { f: Box::new(f), soft: false }
    }
}

impl Ground for Land {
    fn sample(&self, x: f32, z: f32) -> Option<(f32, f32)> {
        ((0.0..=200.0).contains(&x) && (0.0..=200.0).contains(&z)).then(|| (self.f)(x, z))
    }
    fn soft(&self, _x: f32, _z: f32) -> bool {
        self.soft
    }
}

fn run(t: &mut Tank, c: &TankCfg, g: &Land, secs: f32) {
    for _ in 0..(secs / DT).round() as usize {
        t.drive(c, g, FWD, DT);
    }
}

fn speed_on(c: &TankCfg, g: &Land, z0: f32, secs: f32) -> f32 {
    let mut t = Tank::new(c, g, Vec2::new(100.0, z0), 0.0);
    run(&mut t, c, g, secs);
    t.speed
}

#[test]
fn it_is_the_fastest_hull_and_keeps_its_speed_on_sand_in_fords_and_up_a_middling_slope() {
    let hover = tank_cfg("hovertank");
    for id in ["apc", "light", "mbt", "mech", "carro_modulare"] {
        assert!(hover.speed_m_s > tank_cfg(id).speed_m_s, "faster than the {id}");
    }
    // soft sand everywhere, a ford everywhere, a 30 % grade: each at full speed, where the light hull slows
    let sand = Land { soft: true, ..Land::new(|_, _| (0.0, 0.0)) };
    let ford = Land::new(|_, _| (0.0, 0.5));
    let ramp = Land::new(|_, z| ((z - 40.0).max(0.0) * 0.3, 0.0));
    let light = tank_cfg("light");
    for (what, g, z0, secs) in [("sand", &sand, 20.0, 5.0), ("ford", &ford, 20.0, 5.0), ("slope", &ramp, 45.0, 3.0)] {
        let s = speed_on(&hover, g, z0, secs);
        assert!((s - hover.speed_m_s).abs() < 1e-3, "{what}: at full speed ({s} of {})", hover.speed_m_s);
        let l = speed_on(&light, g, z0, secs);
        assert!(l < light.speed_m_s - 0.05, "{what}: the light hull slows there ({l} of {})", light.speed_m_s);
    }
}

#[test]
fn it_crosses_a_deep_lake_at_full_speed_on_the_water_and_a_tracked_hull_stops_at_it() {
    // a lake 4 m deep from z = 40 on, its bed 4 m under the bank
    let lake = Land::new(|_, z| if z > 40.0 { (-4.0, 4.0) } else { (0.0, 0.0) });
    let c = tank_cfg("hovertank");
    let mut t = Tank::new(&c, &lake, Vec2::new(100.0, 20.0), 0.0);
    run(&mut t, &c, &lake, 12.0);
    assert!(t.pos.y > 80.0, "it went on over the lake: z {}", t.pos.y);
    assert!((t.speed - c.speed_m_s).abs() < 1e-3, "at full speed on the water: {}", t.speed);
    assert!(t.vy > -0.2, "on the water's surface, not on the bed: y {}", t.vy);
    let m = tank_cfg("mbt");
    let mut b = Tank::new(&m, &lake, Vec2::new(100.0, 20.0), 0.0);
    run(&mut b, &m, &lake, 12.0);
    assert!(b.pos.y < 40.0, "the MBT stops at the shore: z {}", b.pos.y);
}

#[test]
fn a_cliff_stops_it_as_it_stops_the_others() {
    // a wall 3 m high at z = 40
    let cliff = Land::new(|_, z| (if z > 40.0 { 3.0 } else { 0.0 }, 0.0));
    let c = tank_cfg("hovertank");
    let mut t = Tank::new(&c, &cliff, Vec2::new(100.0, 20.0), 0.0);
    run(&mut t, &c, &cliff, 8.0);
    assert!(t.pos.y < 40.0, "no climbing a cliff: z {}", t.pos.y);
}

#[test]
fn the_recoil_table_has_every_main_weapon_and_the_other_hulls_none() {
    let (_, content) = shipped();
    let r = RecoilTable::from_content(&content, "hovertank").expect("the hovertank recoils");
    let cat = rustline::systems::loadout::Catalog::from_content(&content, "hovertank", hull::CONFIG_WEAPON).unwrap();
    let mains: Vec<String> = cat.weapons.iter().map(|w| w.id.clone()).collect();
    assert_eq!(mains.len(), 21, "the 21 main weapons: {mains:?}");
    for w in &mains {
        assert!(r.per.contains_key(w), "{w} in the table");
    }
    // §1.2, a few of its rows
    for (w, m) in [("laser", 0.0), ("arc", 0.0), ("minelayer", 0.0), ("rl", 0.1), ("gas", 0.2), ("c75", 1.2), ("c105", 2.5), ("c120", 3.5), ("twin", 1.7)] {
        assert!((r.per[w] - m).abs() < 1e-6, "{w}: {m} m");
    }
    for id in ["apc", "light", "mbt", "mech", "carro_modulare"] {
        assert!(RecoilTable::from_content(&content, id).is_none(), "{id} does not recoil");
    }
}

#[test]
fn a_shot_pushes_it_back_against_the_line_of_fire_by_its_weapons_share() {
    let c = tank_cfg("hovertank");
    let flat = Land::new(|_, _| (0.0, 0.0));
    let mut rec = recoil();
    // a 105 fired toward +x: 2.5 m toward -x
    let mut t = Tank::new(&c, &flat, Vec2::new(100.0, 100.0), 0.0);
    let m = rec.fired("c105", 0.0);
    assert!((m - 2.5).abs() < 1e-6);
    rec.push(Vec2::X, m);
    for _ in 0..60 {
        rec.step(&mut t, &c, &flat, DT);
    }
    assert!((t.pos.x - 97.5).abs() < 0.01 && (t.pos.y - 100.0).abs() < 1e-4, "back 2.5 m: {:?}", t.pos);
    // a burst of the 25 mm is one push, not one a round
    let first = rec.fired("ac25", 10.0);
    let next = rec.fired("ac25", 10.1);
    assert!((first - 0.3).abs() < 1e-6 && next == 0.0, "a burst: {first} then {next}");
    assert!((rec.fired("ac25", 12.0) - 0.3).abs() < 1e-6, "the next burst pushes again");
    // the Gatling pushes by the second of fire: a second of rounds is about 0.6 m
    let mut now = 20.0;
    let mut held = rec.fired("gat40", now);
    for _ in 0..10 {
        now += 0.1;
        held += rec.fired("gat40", now);
    }
    assert!((held - 0.6).abs() < 0.07, "a second of the Gatling: {held} m");
}

#[test]
fn a_wall_behind_it_stops_the_push_and_the_rest_of_it_is_spent() {
    let c = tank_cfg("hovertank");
    // a wall 3 m high a metre behind the hull's back (heading +z, its back at z = 100 - half length)
    let back = 100.0 - c.half_length_m;
    let walled = Land::new(move |_, z| (if z < back - 1.0 { 3.0 } else { 0.0 }, 0.0));
    let mut t = Tank::new(&c, &walled, Vec2::new(100.0, 100.0), 0.0);
    let mut rec = recoil();
    // a 120 fired ahead: 3.5 m back, the wall a metre away
    let m = rec.fired("c120", 0.0);
    rec.push(Vec2::Y, m);
    for _ in 0..60 {
        rec.step(&mut t, &c, &walled, DT);
    }
    assert!(t.pos.y > 100.0 - 1.0 - 0.3 && t.pos.y < 100.0 - 0.5, "stopped at the wall: z {}", t.pos.y);
    assert_eq!(rec.left, Vec2::ZERO, "the rest of the push is spent on the wall");
}

/// The hull drawn higher than its ground (the hovertank 0.5 m up, the modular tank on its springs): the gun's and the
/// coax's muzzles rise with it, so the round leaves the barrel drawn; a hull on the ground fires as before.
#[test]
fn the_muzzles_rise_with_the_hull_drawn_over_its_ground() {
    // Arrange
    let (cfg, _) = shipped();
    let mut t = Tank::spawn(&tank_cfg("hovertank"), &Land::new(|_, _| (2.0, 0.0)), 200.0).expect("the hovertank");
    assert_eq!(t.lift_m, 0.0, "a new hull sits on its ground");
    let (gun, coax) = (gunnery::muzzle(&cfg.gun, &t), gunnery::coax_muzzle(&cfg.gun, &t));
    // Act
    t.lift_m = 0.5;
    // Assert
    assert!((gunnery::muzzle(&cfg.gun, &t) - gun - Vec3::Y * 0.5).length() < 1e-5, "the gun's muzzle 0.5 m higher, nowhere else");
    assert!((gunnery::coax_muzzle(&cfg.gun, &t) - coax - Vec3::Y * 0.5).length() < 1e-5, "the coax's too");
    t.coax_at = Some(Vec3::new(0.4, 1.8, 1.0));
    let before = { let mut g = t.clone(); g.lift_m = 0.0; gunnery::coax_muzzle(&cfg.gun, &g) };
    assert!((gunnery::coax_muzzle(&cfg.gun, &t).y - before.y - 0.5).abs() < 1e-5, "the model's coax too");
}
