//! Step P1 of design/percezione-informazione.md (§2.1, §12): the cones by state. A band marching sees 120 degrees ahead,
//! at rest 120 degrees that turn all round in `scan_rest_s`, searching 180 degrees swinging toward the point it
//! suspects, fighting 180 degrees toward its contact, falling back 120 degrees, waiting in ambush 180 degrees toward
//! its chokepoint; anyone within `touch_m` is seen whatever the cone. Our men look the same way; the tank and the
//! vehicles all round. The shipped values; the bands on a flat grid with the men set by hand.

use std::{f32::consts::TAU, path::PathBuf};

use bevy::prelude::*;
use rustline::{
    config::GameConfig,
    systems::{
        ai::{BandState, Contact, Look, Post, fov, gaze, in_view, look_of},
        combat::{Battle, Rules},
        fog::{Eye, Fog},
        infantry::{Infantry, Side, Soldier, Squad},
        pathing::NavGrid,
        tank::{Ground, Tank},
    },
};

const DT: f32 = 1.0 / 60.0;
/// The raider band's three men, side by side, facing +z.
const BAND: [Vec2; 3] = [Vec2::new(100.0, 100.0), Vec2::new(101.0, 100.0), Vec2::new(99.0, 100.0)];
/// Far from everything.
const AWAY: Vec2 = Vec2::new(195.0, 5.0);

fn shipped_config() -> GameConfig {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("config/game.toml");
    GameConfig::load(&path).expect("config/game.toml loads")
}

struct Flat;
impl Ground for Flat {
    fn sample(&self, x: f32, z: f32) -> Option<(f32, f32)> {
        ((0.0..200.0).contains(&x) && (0.0..200.0).contains(&z)).then_some((1.0, 0.0))
    }
}

fn rules(cfg: &GameConfig) -> Rules<'_> {
    Rules { combat: &cfg.combat, enemy: &cfg.enemy, ai: &cfg.ai, inf: &cfg.infantry, roles: &cfg.role, pc: &cfg.pathing, tank: &cfg.tank }
}

/// Our men at `ours` (standing, nobody fires), the band at [`BAND`] facing +z, the tank parked at [`AWAY`].
fn setup(cfg: &GameConfig, ours: &[Vec2]) -> (Infantry, Battle, Tank) {
    let man = |p: Vec2| {
        let mut m = Soldier::new(0, p, 1.0, 0.0, 1e6);
        m.cool = 1e9;
        m
    };
    let inf = Infantry {
        squads: vec![Squad::new(Side::Player, ours.iter().map(|&p| man(p)).collect()), Squad::new(Side::Raider, BAND.iter().map(|&p| man(p)).collect())],
        nav: NavGrid::flat(200, 1.0),
        selected: None,
        links: Default::default(),
    };
    let mut b = Battle::new(&cfg.combat, 7);
    b.add_band(&cfg.ai, 1, BAND.len(), 2, vec![BAND[0]]);
    let mut tank = Tank::spawn(&cfg.tank, &Flat, 200.0).expect("the tank on flat ground");
    tank.pos = AWAY;
    (inf, b, tank)
}

fn run(cfg: &GameConfig, inf: &mut Infantry, b: &mut Battle, tank: &Tank, secs: f32) {
    let r = rules(cfg);
    for _ in 0..(secs / DT) as usize {
        b.step(&r, inf, tank, None, DT);
    }
}

/// A point `d` metres off at `deg` degrees from +z.
fn at(deg: f32, d: f32) -> Vec2 {
    let a = deg.to_radians();
    Vec2::new(a.sin(), a.cos()) * d
}

#[test]
fn a_fighting_band_does_not_see_a_man_behind_it() {
    // Arrange: the cone of a fight is 180 degrees toward the contact.
    let cfg = shipped_config();
    let c = &cfg.ai;
    assert_eq!(fov(c, Look::Fight), 180f32.to_radians());
    let g = gaze(c, Look::Fight, 0.0, Some(Vec2::new(0.0, 20.0)), 0.0, 0.0);
    assert!(in_view(c, Look::Fight, g, at(80.0, 15.0)), "beside, within 90 degrees of the contact");
    assert!(!in_view(c, Look::Fight, g, at(180.0, 15.0)), "behind it");

    // Arrange: one man of ours 20 m ahead of the band, one 10 m behind it; the band fights the one ahead.
    let (ahead, behind) = (BAND[0] + Vec2::new(0.0, 20.0), BAND[0] - Vec2::new(0.0, 10.0));
    let (mut inf, mut b, tank) = setup(&cfg, &[ahead, behind]);
    b.bands[0].state = BandState::Engaged;
    b.bands[0].contact = Some(Contact { at: ahead, err_m: 0.0, t: 0.0, seen: true });
    // Act
    run(&cfg, &mut inf, &mut b, &tank, 1.0);
    // Assert: its contact is still the man ahead; the nearer one behind it was not seen.
    let k = b.bands[0].contact.expect("a contact");
    assert!(k.at.distance(ahead) < 1.0, "the contact stays ahead: {k:?}");
}

#[test]
fn a_man_at_rest_sees_all_round_within_one_scan() {
    // Arrange: a man at rest facing +z, phase 0.
    let cfg = shipped_config();
    let c = &cfg.ai;
    assert_eq!(look_of(BandState::Calm, Post::Camp, false), Look::Rest);
    assert_eq!(fov(c, Look::Rest), 120f32.to_radians());
    let steps = 200;
    // Act, assert: every bearing, 10 m off, is in his cone at some moment of one scan, and the one behind not at first.
    for deg in (0..360).step_by(15) {
        let off = at(deg as f32, 10.0);
        let seen = (0..steps).any(|k| {
            let t = c.perception.scan_rest_s * k as f32 / steps as f32;
            in_view(c, Look::Rest, gaze(c, Look::Rest, 0.0, None, t, 0.0), off)
        });
        assert!(seen, "{deg} degrees seen within one scan");
    }
    assert!(!in_view(c, Look::Rest, gaze(c, Look::Rest, 0.0, None, 0.0, 0.0), at(180.0, 10.0)), "not behind at first");
    // Two men of one band at rest never look the same way.
    assert_ne!(gaze(c, Look::Rest, 0.0, None, 3.0, 0.0), gaze(c, Look::Rest, 0.0, None, 3.0, 1.0 / 3.0));
}

#[test]
fn a_marching_band_sees_120_degrees_ahead() {
    // Arrange
    let cfg = shipped_config();
    let c = &cfg.ai;
    assert_eq!(look_of(BandState::Calm, Post::Patrol, true), Look::March);
    let g = gaze(c, Look::March, 0.0, None, 7.0, 0.5);
    // Act, assert: 60 degrees each side of his way, and not a degree more.
    assert!(in_view(c, Look::March, g, at(59.0, 20.0)));
    assert!(!in_view(c, Look::March, g, at(61.0, 20.0)));
    assert!(!in_view(c, Look::March, g, at(0.0, c.sight_m + 1.0)), "nor beyond his sight");
    // The other states' cones (§2.1).
    for (look, deg) in [(Look::Search, 180.0), (Look::Retreat, 120.0), (Look::Ambush, 180.0)] {
        assert_eq!(fov(c, look), f32::to_radians(deg), "{look:?}");
    }
    assert_eq!(look_of(BandState::Suspicious, Post::Camp, false), Look::Search);
    assert_eq!(look_of(BandState::Searching, Post::Patrol, true), Look::Search);
    assert_eq!(look_of(BandState::Retreating, Post::Camp, true), Look::Retreat);
    assert_eq!(look_of(BandState::Engaged, Post::Ambush, false), Look::Fight);
    // Searching, the head swings ±scan_search_deg about the point it suspects.
    let toward = Some(Vec2::new(10.0, 0.0));
    let swing: Vec<f32> = (0..80).map(|k| gaze(c, Look::Search, 0.0, toward, c.perception.scan_search_s * k as f32 / 80.0, 0.0)).collect();
    let most = swing.iter().map(|a| (a - 90f32.to_radians()).abs()).fold(0.0, f32::max);
    assert!((most - c.perception.scan_search_deg.to_radians()).abs() < 0.05, "it swings {} degrees", most.to_degrees());
}

#[test]
fn an_ambush_watches_its_chokepoint_not_its_back() {
    // Arrange: an ambush at ease, its men facing +z, the chokepoint; our man 15 m behind it.
    let cfg = shipped_config();
    assert_eq!(look_of(BandState::Calm, Post::Ambush, false), Look::Ambush);
    let (mut inf, mut b, tank) = setup(&cfg, &[BAND[0] - Vec2::new(0.0, 15.0)]);
    b.bands[0].post = Post::Ambush;
    // Act: 4 s, more than the counter takes for him ahead (design/percezione-informazione.md §3.2)
    run(&cfg, &mut inf, &mut b, &tank, 4.0);
    // Assert: unseen behind it.
    assert_eq!(b.bands[0].state, BandState::Calm, "its back is not watched");

    // Arrange: the same man 15 m ahead, toward the chokepoint.
    let (mut inf, mut b, tank) = setup(&cfg, &[BAND[0] + Vec2::new(0.0, 15.0)]);
    b.bands[0].post = Post::Ambush;
    // Act
    run(&cfg, &mut inf, &mut b, &tank, 4.0);
    // Assert
    assert_eq!(b.bands[0].state, BandState::Engaged, "the chokepoint is watched");
}

#[test]
fn anyone_within_touch_is_seen_whatever_the_cone() {
    // Arrange: a man marching, his cone ahead; one behind him.
    let cfg = shipped_config();
    let c = &cfg.ai;
    let g = gaze(c, Look::March, 0.0, None, 0.0, 0.0);
    let touch = c.perception.touch_m;
    // Act, assert
    assert!(in_view(c, Look::March, g, at(180.0, touch - 0.1)), "within touch_m");
    assert!(!in_view(c, Look::March, g, at(180.0, touch + 0.1)), "past it, behind is behind");
    // Our side: an eye with a cone sees a man behind it within touch_m and not past it.
    let mut f = Fog::new(100.0);
    f.set_heights(|_, _| 0.0);
    f.touch_m = touch;
    let eye = Eye { pos: Vec2::new(50.0, 50.0), y: 1.5, r: 30.0, face: 0.0, arc: 120f32.to_radians() };
    assert!(f.sees(&[eye], Vec2::new(50.0, 50.0 - touch + 0.1), 1.8));
    assert!(!f.sees(&[eye], Vec2::new(50.0, 50.0 - touch - 0.5), 1.8));
}

#[test]
fn our_man_does_not_spot_a_raider_behind_him_and_the_tank_does() {
    // Arrange: flat ground, our man at (50, 50) marching toward +z, the tank beside him; a raider 15 m behind them.
    let mut f = Fog::new(100.0);
    f.set_heights(|_, _| 0.0);
    f.touch_m = 4.0;
    let man = Eye { pos: Vec2::new(50.0, 50.0), y: 1.5, r: 34.0, face: 0.0, arc: 120f32.to_radians() };
    let tank = Eye::all_round(Vec2::new(53.0, 50.0), 2.4, 40.0);
    let raider = Vec2::new(51.0, 35.0);
    // Act, assert
    assert!(!f.sees(&[man], raider, 1.8), "behind our man");
    assert!(f.sees(&[man], Vec2::new(51.0, 65.0), 1.8), "ahead of him");
    assert!(f.sees(&[tank], raider, 1.8), "the tank's crew looks all round");
    assert!((tank.arc - TAU).abs() < 1e-6);
}
