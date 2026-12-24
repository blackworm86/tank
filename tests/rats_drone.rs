//! The Rats' scout drone for the tank (design/ratti-nuove-unita.md §3): launched with its key, it flies, unseen by the
//! enemies; picked and steered with the movement orders, a path too (Shift); it reveals the fog under it; after
//! `drone_s` (60 s) it blows up, for the scene only; back in 2 minutes. The numbers are the shipped ones.

use std::path::PathBuf;

use bevy::prelude::*;
use rustline::{
    content::data::{Content, load},
    systems::{
        drone::{DroneNews, DroneRules, Drones, picks},
        loadout::Catalog,
    },
};

const DT: f32 = 1.0 / 60.0;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn shipped() -> Content {
    load(&root().join("data")).expect("data/ loads").0
}

/// Flat ground at 2 m.
fn flat(_: Vec2) -> f32 {
    2.0
}

/// `secs` seconds of flight from fight second `t0`; the fight second at the end.
fn fly(d: &mut Drones, r: &DroneRules, t0: f32, secs: f32, ground: impl Fn(Vec2) -> f32) -> f32 {
    let mut t = t0;
    for _ in 0..(secs / DT).round() as usize {
        t += DT;
        d.step(r, t, DT, &ground);
    }
    t
}

#[test]
fn the_drone_is_found_and_bought_as_the_other_systems_and_lasts_60_s() {
    // Arrange
    let c = shipped();

    // Act
    let cat = Catalog::from_content(&c, "light", "c75").expect("the catalog");
    let r = DroneRules::from_content(&c);

    // Assert: decided by the director, 2026-12-23: 60 s, 2 minutes; launched with its key, no point to aim
    let s = cat.system("scout_drone").expect("the scout drone in the catalog");
    assert!(s.active && !s.aim_click && s.aim_n == 0 && s.cost > 0, "{s:?}");
    assert_eq!(s.cd, 120.0);
    assert_eq!(s.name, "Drone esploratore");
    assert_eq!(r.life_s, 60.0);
    assert!(r.speed_mps > 0.0 && r.alt_m > 0.0 && r.sight_m > 0.0 && r.pick_m > 0.0 && r.climb_mps > 0.0, "{r:?}");
}

#[test]
fn it_rises_over_the_tank_flies_straight_where_it_is_sent_and_hovers_there() {
    // Arrange
    let r = DroneRules::from_content(&shipped());
    let mut d = Drones::default();
    d.launch(Vec2::new(10.0, 10.0), 2.0, 0.0, &r);
    let to = Vec2::new(10.0, 10.0 + r.speed_mps * 3.0);

    // Act
    d.order(to, false);
    let t = fly(&mut d, &r, 0.0, 2.0, flat);
    let half = d.drone.clone().expect("flying");
    fly(&mut d, &r, t, 3.0, flat);

    // Assert: straight at its speed, on its height over the ground, then still at the point
    let end = d.drone.clone().expect("still flying");
    assert!((half.at.y - (10.0 + r.speed_mps * 2.0)).abs() < 0.5 && half.at.x == 10.0, "{half:?}");
    assert!(end.at.distance(to) < 0.05 && end.path.is_empty(), "{end:?}");
    assert!((end.y - (2.0 + r.alt_m)).abs() < 0.3, "flies at its height over the ground: {end:?}");
}

#[test]
fn with_shift_the_points_are_a_path_flown_in_order_a_plain_order_starts_it_again() {
    // Arrange
    let r = DroneRules::from_content(&shipped());
    let mut d = Drones::default();
    d.launch(Vec2::ZERO, 2.0, 0.0, &r);
    let (a, b) = (Vec2::new(0.0, 20.0), Vec2::new(20.0, 20.0));

    // Act: a path of two stops, then a plain order elsewhere
    d.order(a, false);
    d.order(b, true);
    let path = d.drone.clone().expect("flying").path;
    let t = fly(&mut d, &r, 0.0, 20.0 / r.speed_mps + 0.2, flat);
    let at_a = d.drone.clone().expect("flying");
    fly(&mut d, &r, t, 20.0 / r.speed_mps + 0.5, flat);
    let at_b = d.drone.clone().expect("flying").at;
    d.order(Vec2::new(-5.0, 0.0), false);

    // Assert
    assert_eq!(path, vec![a, b]);
    assert!(at_a.at.distance(a) < 3.0 && at_a.path == vec![b], "first stop, the second next: {at_a:?}");
    assert!(at_b.distance(b) < 0.05, "{at_b}");
    assert_eq!(d.drone.clone().expect("flying").path, vec![Vec2::new(-5.0, 0.0)]);
}

#[test]
fn it_climbs_over_a_house_and_its_eye_sees_all_round_from_its_height() {
    // Arrange: a 9 m house over x 30-40
    let r = DroneRules::from_content(&shipped());
    let house = |p: Vec2| if (30.0..40.0).contains(&p.x) { 11.0 } else { 2.0 };
    let mut d = Drones::default();
    d.launch(Vec2::new(0.0, 0.0), 2.0, 0.0, &r);
    d.order(Vec2::new(35.0, 0.0), false);

    // Act
    fly(&mut d, &r, 0.0, 35.0 / r.speed_mps + 3.0, house);
    let eye = d.eye(&r).expect("an eye while it flies");

    // Assert: over the roof at its height; the fog's eye, all round, as far as it sees
    let dr = d.drone.clone().expect("flying");
    assert!((dr.y - (11.0 + r.alt_m)).abs() < 0.3, "{dr:?}");
    assert_eq!(eye.pos, dr.at);
    assert_eq!(eye.y, dr.y);
    assert_eq!(eye.r, r.sight_m);
    assert_eq!(eye.arc, std::f32::consts::TAU);
    assert!(eye.by.is_none());
}

#[test]
fn after_60_s_it_blows_up_for_the_scene_its_wreck_lies_on_the_ground_a_while_then_goes() {
    // Arrange
    let r = DroneRules::from_content(&shipped());
    let mut d = Drones::default();
    d.launch(Vec2::new(5.0, 5.0), 2.0, 0.0, &r);
    d.said.clear();

    // Act
    let t = fly(&mut d, &r, 0.0, r.life_s - 0.5, flat);
    let before = d.drone.is_some();
    let t = fly(&mut d, &r, t, 1.0, flat);
    let gone = d.drone.is_none();
    let news = std::mem::take(&mut d.said);
    let wreck = d.wreck.clone();
    let no_eye = d.eye(&r).is_none();
    fly(&mut d, &r, t, r.wreck_s + 0.5, flat);

    // Assert: a blast in the air where it was (no damage: news only), the wreck on the ground under it
    assert!(before && gone && no_eye);
    assert!(matches!(news.as_slice(), [DroneNews::Blown(p)] if (p.y - (2.0 + r.alt_m)).abs() < 1.0), "{news:?}");
    let w = wreck.expect("its wreck");
    assert!(w.at.distance(Vec2::new(5.0, 5.0)) < 0.01 && w.y == 2.0, "{w:?}");
    assert!(d.wreck.is_none(), "the wreck goes after wreck_s");
}

#[test]
fn a_click_picks_it_on_its_body_or_on_its_shadow_on_the_ground_and_nowhere_else() {
    // Arrange: the drone at 14 m over (20, 20), the camera up and back
    let body = Vec3::new(20.0, 14.0, 20.0);
    let shadow = Vec3::new(20.0, 2.0, 20.0);
    let cam = Vec3::new(20.0, 50.0, -10.0);

    // Act + Assert
    assert!(picks(cam, (body - cam).normalize(), body, shadow, 2.5), "on its body");
    assert!(picks(cam, (shadow + Vec3::X - cam).normalize(), body, shadow, 2.5), "on its shadow");
    assert!(!picks(cam, (Vec3::new(30.0, 2.0, 20.0) - cam).normalize(), body, shadow, 2.5), "10 m off");
}
