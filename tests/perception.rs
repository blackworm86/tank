//! Step P1 of design/percezione-informazione.md (§2.1, §12): the cones by state. A band marching sees 120 degrees ahead,
//! at rest 120 degrees that turn all round in `scan_rest_s`, searching 180 degrees swinging toward the point it
//! suspects, fighting 180 degrees toward its contact, falling back 120 degrees, waiting in ambush 180 degrees toward
//! its chokepoint; anyone within `touch_m` is seen whatever the cone. Our men look the same way; the tank and the
//! vehicles all round. The shipped values; the bands on a flat grid with the men set by hand.
//!
//! Step P4 (§2.3): a raider inside a veil, still for `hide_still_s` and silent for `fired_seen_s`, shows to our eyes
//! only within `hide_see_k` of their sight (a scout's `hide_see_scout_k`); moving or firing, as anyone. The fog and
//! the radio (`combat::seen_by_player`) ask the same eyes the same question.

use std::{f32::consts::TAU, path::PathBuf};

use bevy::prelude::*;
use rustline::{
    config::GameConfig,
    systems::{
        ai::{BandState, Contact, Look, Post, fov, gaze, hidden, in_view, look_of},
        combat::{Battle, Rules, seen_by_player},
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
    b.bands[0].contact = Some(Contact { at: ahead, err_m: 0.0, t: 0.0, seen: true, why: rustline::systems::ai::Why::Order });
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
    let eye = Eye { pos: Vec2::new(50.0, 50.0), y: 1.5, r: 30.0, face: 0.0, arc: 120f32.to_radians(), hide_k: 1.0, by: None };
    assert!(f.sees(&[eye], Vec2::new(50.0, 50.0 - touch + 0.1), 1.8, false));
    assert!(!f.sees(&[eye], Vec2::new(50.0, 50.0 - touch - 0.5), 1.8, false));
}

#[test]
fn our_man_does_not_spot_a_raider_behind_him_and_the_tank_does() {
    // Arrange: flat ground, our man at (50, 50) marching toward +z, the tank beside him; a raider 15 m behind them.
    let mut f = Fog::new(100.0);
    f.set_heights(|_, _| 0.0);
    f.touch_m = 4.0;
    let man = Eye { pos: Vec2::new(50.0, 50.0), y: 1.5, r: 34.0, face: 0.0, arc: 120f32.to_radians(), hide_k: 1.0, by: None };
    let tank = Eye::all_round(Vec2::new(53.0, 50.0), 2.4, 40.0);
    let raider = Vec2::new(51.0, 35.0);
    // Act, assert
    assert!(!f.sees(&[man], raider, 1.8, false), "behind our man");
    assert!(f.sees(&[man], Vec2::new(51.0, 65.0), 1.8, false), "ahead of him");
    assert!(f.sees(&[tank], raider, 1.8, false), "the tank's crew looks all round");
    assert!((tank.arc - TAU).abs() < 1e-6);
}

/// Flat ground 100 m square with a hedge 3 m deep round (50, 70), as the fog and the grid both read it. A raider in its
/// front row (z 69) looks out of it; one deeper in is hidden beyond `veil_see_m` by the bushes before him, as ever.
fn hedge_world() -> (NavGrid, Fog) {
    let mut nav = NavGrid::flat(100, 1.0);
    nav.veil = vec![0.0; nav.n[0] * nav.n[1]];
    for x in 48..53 {
        for z in 69..72 {
            let k = nav.idx_of(IVec2::new(x, z));
            nav.veil[k] = 2.0;
        }
    }
    nav.veil_see_m = 7.0;
    let mut f = Fog::new(100.0);
    let top = |x: f32, z: f32| nav.cell_at(Vec2::new(x, z)).map_or(0.0, |c| nav.top_at(c));
    let veil = |x: f32, z: f32| nav.cell_at(Vec2::new(x, z)).map_or(0.0, |c| nav.veil_at(c));
    f.set_heights(top);
    f.set_veils(veil);
    f.veil_see_m = nav.veil_see_m;
    f.touch_m = 4.0;
    (nav, f)
}

/// One of our eyes at (50, `z`) facing +z, a soldier's or a scout's `hide_k`.
fn our_eye(r: f32, z: f32, hide_k: f32) -> Eye {
    Eye { pos: Vec2::new(50.0, z), y: 1.5, r, face: 0.0, arc: 180f32.to_radians(), hide_k, by: None }
}

#[test]
fn a_still_raider_in_a_hedge_shows_within_a_third_of_the_sight() {
    // Arrange: a raider still in the hedge's front row; our soldier before him, his sight 34 m.
    let cfg = shipped_config();
    let p = &cfg.ai.perception;
    let (_, f) = hedge_world();
    let raider = Vec2::new(50.5, 69.5);
    let near = p.hide_see_k * 34.0;
    // Act, assert: hidden, he shows within hide_see_k of the sight and not a metre beyond (design §2.3, 11 m).
    assert_eq!(p.hide_see_k, 0.33);
    assert!(f.sees(&[our_eye(34.0, raider.y - near + 0.5, p.hide_see_k)], raider, 1.8, true), "within {near:.1} m");
    assert!(!f.sees(&[our_eye(34.0, raider.y - near - 1.0, p.hide_see_k)], raider, 1.8, true), "past {near:.1} m");
}

#[test]
fn a_scout_sees_him_from_two_thirds() {
    // Arrange: the same raider; a scout's eye, its sight 34 m as in the design's table.
    let cfg = shipped_config();
    let p = &cfg.ai.perception;
    let (_, f) = hedge_world();
    let raider = Vec2::new(50.5, 69.5);
    let near = p.hide_see_scout_k * 34.0;
    // Act, assert: a scout makes him out within hide_see_scout_k (22 m), a soldier there does not.
    assert_eq!(p.hide_see_scout_k, 0.66);
    assert!(f.sees(&[our_eye(34.0, raider.y - near + 0.5, p.hide_see_scout_k)], raider, 1.8, true), "the scout within {near:.1} m");
    assert!(!f.sees(&[our_eye(34.0, raider.y - near + 0.5, p.hide_see_k)], raider, 1.8, true), "a soldier there does not");
    assert!(!f.sees(&[our_eye(34.0, raider.y - near - 1.0, p.hide_see_scout_k)], raider, 1.8, true), "past {near:.1} m");
}

#[test]
fn once_he_moves_or_fires_he_shows_as_anyone() {
    // Arrange: the rule for who is hidden (design §2.3): in a veil, still for hide_still_s, not fired for fired_seen_s.
    let cfg = shipped_config();
    let (p, quiet) = (&cfg.ai.perception, cfg.combat.fired_seen_s);
    let still = p.hide_still_s + 0.5;
    // Act, assert: the rule.
    assert!(hidden(p, true, still, quiet + 1.0, quiet), "still and silent in a veil: hidden");
    assert!(!hidden(p, false, still, quiet + 1.0, quiet), "in the open: never");
    assert!(!hidden(p, true, p.hide_still_s - 0.5, quiet + 1.0, quiet), "on the move a moment ago");
    assert!(!hidden(p, true, still, quiet - 1.0, quiet), "fired a moment ago");
    // Not hidden, the hedge he stands in no longer hides him: seen at 20 m as anyone.
    let (_, f) = hedge_world();
    let raider = Vec2::new(50.5, 69.5);
    assert!(f.sees(&[our_eye(34.0, raider.y - 20.0, p.hide_see_k)], raider, 1.8, false), "moving or firing: seen at 20 m");
    assert!(!f.sees(&[our_eye(34.0, raider.y - 20.0, p.hide_see_k)], raider, 1.8, true), "still and silent: not at 20 m");
}

#[test]
fn the_radio_and_the_fog_agree_on_who_is_seen() {
    // Arrange: the hedge world, our soldier at (50, 50) facing +z (180 degrees), the tank's crew at (85, 50) all round;
    // raiders about, hidden or not.
    let cfg = shipped_config();
    let p = &cfg.ai.perception;
    let (nav, f) = hedge_world();
    let r = rules(&cfg);
    let ground = |_: f32, _: f32| Some((0.0, 0.0));
    struct G<F: Fn(f32, f32) -> Option<(f32, f32)>>(F);
    impl<F: Fn(f32, f32) -> Option<(f32, f32)>> Ground for G<F> {
        fn sample(&self, x: f32, z: f32) -> Option<(f32, f32)> {
            (self.0)(x, z)
        }
    }
    let mut tank = Tank::spawn(&cfg.tank, &G(ground), 100.0).expect("the tank on flat ground");
    (tank.pos, tank.y) = (Vec2::new(85.0, 50.0), 0.0);
    let inf = Infantry { squads: vec![Squad::new(Side::Player, vec![Soldier::new(0, Vec2::new(50.0, 50.0), 0.0, 0.0, 1e6)])], nav, selected: None, links: Default::default() };
    let eyes = [our_eye(34.0, 50.0, p.hide_see_k), Eye { hide_k: p.hide_see_k, ..Eye::all_round(tank.pos, 2.4, 50.0) }];
    let spots = [
        (Vec2::new(50.5, 69.5), false),
        (Vec2::new(50.5, 69.5), true),
        (Vec2::new(50.5, 70.5), false),
        (Vec2::new(50.5, 58.0), true),
        (Vec2::new(50.0, 30.0), false),
        (Vec2::new(10.0, 50.0), false),
        (Vec2::new(70.0, 80.0), false),
        (Vec2::new(85.0, 95.0), false),
        (Vec2::new(85.0, 70.0), true),
    ];
    // Act, assert: the same answer from both, and both answers among them.
    let mut answers = Vec::new();
    for (at, hid) in spots {
        let fog = f.sees(&eyes, at, 1.8, hid);
        let radio = seen_by_player(&r, &inf, &tank, true, &eyes, at, 0.0, hid);
        assert_eq!(fog, radio, "at {at}, hidden {hid}: the fog {fog}, the radio {radio}");
        answers.push(fog);
    }
    assert!(answers.contains(&true) && answers.contains(&false), "{answers:?}");
}
