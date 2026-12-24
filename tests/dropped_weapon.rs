//! A dead man's weapon falls, bounces once and lies on the ground without entering it (the director, 2026-12-23:
//! «L'arma rimbalza leggermente e poi si ferma sul terreno, senza penetrarlo»). On flat ground, a 25 degree slope,
//! a 25 cm step and a crater's rim, the shortest and the longest weapon, from several ways of leaving the hand.

use bevy::prelude::*;
use rustline::presentation::dropped_weapon::{Drop, DropCfg, EDGES, Floor, Shape, fall_line, side_push};

const DT: f32 = 1.0 / 60.0;

/// The grounds tried, each with its exact height at a point and its highest over a straight piece.
#[derive(Clone, Copy, Debug)]
enum Ground {
    Flat,
    /// Rising 25 degrees along +x.
    Slope,
    /// 25 cm higher past x = 0.
    Step,
    /// A bowl 1 m deep, 2.5 m across its radius, round the origin.
    Crater,
    /// A wall 1.5 m high from x = 0.3 on (a house's side).
    Wall,
}

const WALL_X: f32 = 0.3;
const WALL_H: f32 = 1.5;

const CRATER_R: f32 = 2.5;
const CRATER_D: f32 = 1.0;
const STEP_M: f32 = 0.25;

impl Ground {
    fn at(self, p: Vec2) -> f32 {
        match self {
            Ground::Flat => 0.0,
            Ground::Slope => p.x * 25f32.to_radians().tan(),
            Ground::Step => {
                if p.x >= 0.0 {
                    STEP_M
                } else {
                    0.0
                }
            }
            Ground::Crater => {
                let r = p.length();
                if r < CRATER_R { -CRATER_D * (1.0 - (r / CRATER_R).powi(2)) } else { 0.0 }
            }
            Ground::Wall => {
                if p.x >= WALL_X {
                    WALL_H
                } else {
                    0.0
                }
            }
        }
    }
}

impl Floor for Ground {
    // flat and sloped grounds are planes and the bowl is convex along any line: their highest over a piece is at an
    // end; the step's is the step's height if any of the piece is past it
    fn max_on(&self, a: Vec2, b: Vec2, _near_y: f32) -> f32 {
        match self {
            Ground::Step if a.x.max(b.x) >= 0.0 => STEP_M,
            Ground::Wall if a.x.max(b.x) >= WALL_X => WALL_H,
            _ => self.at(a).max(self.at(b)),
        }
    }
}

/// The shortest and the longest weapon drawn (a carbine, a railgun at the figures' scale), metres.
fn shapes() -> [(&'static str, Shape); 2] {
    [
        ("corta", Shape { centre: Vec3::new(0.0, 0.03, 0.12), half: Vec3::new(0.025, 0.07, 0.24) }),
        ("lunga", Shape { centre: Vec3::new(0.0, 0.04, 0.55), half: Vec3::new(0.035, 0.09, 1.0) }),
    ]
}

/// Ways of leaving the hand over the ground's place of interest: turned every way, 0.6-1.2 m up, at a hand's speed.
fn starts(g: Ground) -> Vec<Drop> {
    let over = match g {
        Ground::Crater => Vec2::new(CRATER_R - 0.2, 0.0),
        _ => Vec2::ZERO,
    };
    let turns = [(0.0, 0.0, 0.0), (90.0, 0.0, 0.0), (35.0, -50.0, 20.0), (200.0, 70.0, -40.0), (300.0, -85.0, 90.0), (140.0, 15.0, 170.0)];
    turns
        .into_iter()
        .enumerate()
        .map(|(i, (yaw, pitch, roll))| {
            let rot = Quat::from_euler(EulerRot::YXZ, f32::to_radians(yaw), f32::to_radians(pitch), f32::to_radians(roll));
            let h = 0.6 + 0.12 * i as f32;
            let vel = Vec3::new((i as f32 * 1.7).sin(), 0.4, (i as f32 * 2.3).cos()) * 0.8;
            Drop::new(Vec3::new(over.x, g.at(over) + h, over.y), rot, vel)
        })
        .collect()
}

/// The lowest any point of the weapon's box edges comes to the ground under it, checked every 5 mm (negative: in).
fn clearance(g: Ground, s: &Shape, d: &Drop) -> f32 {
    let c = s.corners().map(|p| d.pos + d.rot * p);
    let mut low = f32::INFINITY;
    for (a, b) in EDGES {
        let n = ((c[a].distance(c[b]) / 0.005).ceil() as usize).max(1);
        for k in 0..=n {
            let p = c[a].lerp(c[b], k as f32 / n as f32);
            low = low.min(p.y - g.at(p.xz()));
        }
    }
    low
}

/// One fall to rest: the lowest clearance seen, the bounces, the highest it rose after first touching, when it
/// rested, and how it lies.
struct Fall {
    low: f32,
    bounces: u32,
    rise: f32,
    rest_t: Option<f32>,
    end: Drop,
}

fn fall(g: Ground, s: &Shape, start: &Drop) -> Fall {
    let cfg = DropCfg::default();
    let mut d = start.clone();
    let (mut low, mut rise, mut floor_y, mut rest_t) = (f32::INFINITY, 0.0_f32, None::<f32>, None);
    let mut t = 0.0;
    while t < 3.0 {
        d.step(&cfg, s, &g, DT);
        t += DT;
        low = low.min(clearance(g, s, &d));
        let y = (d.pos + d.rot * s.centre).y;
        if d.landed {
            let f = *floor_y.get_or_insert(y);
            rise = rise.max(y - f);
        }
        if d.rest && rest_t.is_none() {
            rest_t = Some(t);
        }
    }
    Fall { low, bounces: d.bounces, rise, rest_t, end: d }
}

/// Every step of every fall: no point of the weapon under the ground; one bounce at most, a few centimetres; at rest
/// within about 1.5 s, lying on the ground (not hanging over it).
#[test]
fn the_dropped_weapon_never_enters_the_ground_bounces_once_and_rests() {
    for g in [Ground::Flat, Ground::Slope, Ground::Step, Ground::Crater] {
        for (name, s) in shapes() {
            for (i, start) in starts(g).iter().enumerate() {
                // Act
                let f = fall(g, &s, start);
                // Assert
                let what = format!("{g:?}, arma {name}, partenza {i}");
                assert!(f.low >= -0.001, "{what}: entra nel terreno di {:.1} mm", -f.low * 1000.0);
                assert!(f.bounces <= 1 && f.rise <= 0.06, "{what}: {} rimbalzi, risale di {:.3} m", f.bounces, f.rise);
                assert!(f.rest_t.is_some_and(|t| t <= 1.5), "{what}: ferma dopo {:?} s", f.rest_t);
                let lie = clearance(g, &s, &f.end);
                assert!((-0.001..=0.012).contains(&lie), "{what}: a riposo sospesa di {:.1} mm", lie * 1000.0);
            }
        }
    }
}

/// The same start, the same fall: the drop is pure.
#[test]
fn the_same_start_gives_the_same_fall() {
    // Arrange
    let (_, s) = shapes()[1];
    let start = &starts(Ground::Step)[3];
    // Act
    let (a, b) = (fall(Ground::Step, &s, start), fall(Ground::Step, &s, start));
    // Assert
    assert_eq!(a.end, b.end);
}

/// Across a step's edge the long weapon lies tilted on two points, the edge and the ground below, not hanging.
#[test]
fn across_a_step_the_long_weapon_lies_tilted_on_the_edge_and_the_ground() {
    // Arrange: the long weapon's middle 10 cm off the step's edge, over the ground below (balanced on the edge itself
    // it would have no side to fall to), its barrel along +x, falling flat
    let (_, s) = shapes()[1];
    let rot = Quat::from_rotation_y(90f32.to_radians());
    let at = Vec3::new(-0.1, 0.8, 0.0) - rot * s.centre;
    // Act
    let f = fall(Ground::Step, &s, &Drop::new(at, rot, Vec3::ZERO));
    // Assert: the end below the step touches the ground; the weapon tilts (not level, hanging off the step's edge),
    // and is not wholly up on the step
    let c = s.corners().map(|p| f.end.pos + f.end.rot * p);
    let near = |p: Vec3| p.y - Ground::Step.at(p.xz());
    let low_end = c.iter().filter(|p| p.x < -0.3).map(|p| near(*p)).fold(f32::INFINITY, f32::min);
    let lowest = c.iter().map(|p| p.y).fold(f32::INFINITY, f32::min);
    assert!(low_end <= 0.012, "the end below the step hangs {:.1} mm over the ground", low_end * 1000.0);
    let long = f.end.rot * Vec3::Z;
    assert!(long.y.abs() > 0.05, "it lies level ({long:?}), hanging off the step");
    assert!(lowest < STEP_M, "it lies wholly up on the step");
}

/// The push aside goes across the line the man falls along (feet to chest), to his hand's side, as fast as takes the
/// weapon's middle to `side_m` off that line by the time it reaches his feet's height; while he has hardly leaned,
/// across his heading; none when it gets there by itself; level.
#[test]
fn the_push_aside_goes_across_his_fall_to_his_hand_side() {
    // Arrange: his feet at the origin on the ground; leaning toward +z, his hand to his -x side, the weapon's middle
    // 0.8 m up over the line; then hardly leaning, facing +x (heading 90 degrees), his hand to his -z side; then the
    // weapon already 1 m off to his hand's side
    let c = DropCfg::default();
    let feet = Vec3::ZERO;
    let fall_s = (2.0 * 0.8 / c.gravity_mps2).sqrt();
    // Act
    let leaning = side_push(feet, Vec2::new(0.0, 0.4), Vec2::new(-0.3, 0.2), 0.0, Vec3::new(0.0, 0.8, 0.2), Vec3::ZERO, &c);
    let upright = side_push(feet, Vec2::new(0.02, 0.0), Vec2::new(0.3, -0.25), 90f32.to_radians(), Vec3::new(0.3, 0.8, 0.0), Vec3::ZERO, &c);
    let already = side_push(feet, Vec2::new(0.0, 0.4), Vec2::new(-0.3, 0.2), 0.0, Vec3::new(-1.0, 0.8, 0.2), Vec3::ZERO, &c);
    // Assert
    let want = (c.side_m / fall_s).min(c.side_max_mps);
    assert!((leaning - Vec3::new(-want, 0.0, 0.0)).length() < 1e-3, "across his fall, to his hand, {want:.2} m/s: {leaning:?}");
    assert!((upright - Vec3::new(0.0, 0.0, -want)).length() < 1e-3, "across his heading, to his hand: {upright:?}");
    assert_eq!(already, Vec3::ZERO, "already off the body: no push");
    assert!((fall_line(Vec2::ZERO, Vec2::new(0.0, 0.4), 0.0) - Vec2::Y).length() < 1e-4);
}

/// Dropped from a falling man's hand (the coordinator, 2026-12-24: the weapon stopped under his right boot), the
/// weapon lies off the body that will lie along his fall: its middle past half a body's width and its own from that
/// line, to his hand's side, held every way, even a long one held across him; still never in the ground, one bounce,
/// at rest within 1.5 s.
#[test]
fn pushed_aside_the_weapon_lies_off_the_line_the_body_falls_along() {
    // Body half a width, metres: the shoulders of a figure lying down.
    const BODY_HALF_M: f32 = 0.25;
    let c = DropCfg::default();
    for (name, s) in shapes() {
        for (i, (yaw, pitch)) in [(0.0f32, 0.0f32), (60.0, -30.0), (150.0, 20.0), (270.0, -60.0), (90.0, 0.0), (-90.0, 10.0)].into_iter().enumerate() {
            // Arrange: his feet at the origin, falling toward +z (his chest 0.4 m ahead), the hand 0.25 m to his side
            // (+x or -x by turns) and 0.8 m up, the weapon turned every way, at the hand's speed of a man going down
            let side = if i % 2 == 0 { 1.0 } else { -1.0 };
            let hand = Vec3::new(0.25 * side, 0.8, 0.2);
            let rot = Quat::from_euler(EulerRot::YXZ, yaw.to_radians(), pitch.to_radians(), 0.0);
            let carried = Vec3::new(0.0, -0.4, 0.3) * c.hand_k;
            let aside = side_push(Vec3::ZERO, Vec2::new(0.0, 0.4), hand.xz(), 0.0, hand + rot * s.centre, carried, &c);
            // Act
            let f = fall(Ground::Flat, &s, &Drop::new(hand, rot, carried + aside));
            // Assert
            let what = format!("arma {name}, partenza {i}");
            let mid = f.end.pos + f.end.rot * s.centre;
            assert!(mid.x * side > BODY_HALF_M + s.half.y, "{what}: lies {:.2} m aside, under the body", mid.x * side);
            assert!(f.low >= -0.001, "{what}: in the ground by {:.1} mm", -f.low * 1000.0);
            assert!(f.bounces <= 1 && f.rise <= 0.06, "{what}: {} bounces, up {:.3} m", f.bounces, f.rise);
            assert!(f.rest_t.is_some_and(|t| t <= 1.5), "{what}: at rest after {:?} s", f.rest_t);
        }
    }
}

/// Thrown at a wall (pushed aside toward a house's side, a blast's throw), the weapon stops at its foot and goes down
/// along it: never into the wall, never up onto its top.
#[test]
fn thrown_at_a_wall_the_weapon_stops_at_its_foot_and_never_climbs_it() {
    for (name, s) in shapes() {
        for (i, (yaw, v)) in [(0.0f32, 2.0f32), (90.0, 2.0), (45.0, 3.5), (90.0, 5.0)].into_iter().enumerate() {
            // Arrange: the weapon 0.8 m up, its end nearest the wall 5 cm short of it, thrown at it
            let rot = Quat::from_rotation_y(yaw.to_radians());
            let reach = s.corners().map(|p| (rot * p).x).iter().fold(f32::NEG_INFINITY, |a, &b| a.max(b));
            let at = Vec3::new(WALL_X - 0.05 - reach, 0.8, 0.0);
            // Act
            let f = fall(Ground::Wall, &s, &Drop::new(at, rot, Vec3::new(v, 0.5, 0.0)));
            // Assert
            let what = format!("arma {name}, lancio {i}");
            let top = s.corners().map(|p| f.end.pos + f.end.rot * p).iter().map(|p| p.y).fold(f32::NEG_INFINITY, f32::max);
            assert!(top < WALL_H - 0.5, "{what}: up the wall, its top at {top:.2} m");
            assert!(f.low >= -0.001, "{what}: into the wall or the ground by {:.1} mm", -f.low * 1000.0);
            assert!(f.rest_t.is_some_and(|t| t <= 1.5), "{what}: at rest after {:?} s", f.rest_t);
        }
    }
}

/// Left by a hand that the clip put through a wall (a sniper's rifle raised against a bunker), the weapon starts stuck
/// in the wall: it comes out of it toward the man's feet and lies at the wall's foot, never up on its top.
#[test]
fn a_weapon_left_stuck_in_a_wall_comes_out_of_it_and_lies_at_its_foot() {
    let c = DropCfg::default();
    for (name, s) in shapes() {
        for (i, yaw) in [0.0f32, 90.0, 30.0].into_iter().enumerate() {
            // Arrange: its middle 8 cm inside the wall, 1.1 m up (the wall 1.5 m), going toward the man at -x
            let rot = Quat::from_rotation_y(yaw.to_radians());
            let at = Vec3::new(WALL_X + 0.08, 1.1, 0.0) - rot * s.centre;
            let start = Drop::new(at, rot, Vec3::new(-c.side_max_mps, 0.0, 0.0)).stuck();
            // Act
            let f = fall(Ground::Wall, &s, &start);
            // Assert
            let what = format!("arma {name}, partenza {i}");
            let top = s.corners().map(|p| f.end.pos + f.end.rot * p).iter().map(|p| p.y).fold(f32::NEG_INFINITY, f32::max);
            assert!(top < WALL_H - 0.5, "{what}: up the wall, its top at {top:.2} m");
            assert!(f.rest_t.is_some_and(|t| t <= 1.5), "{what}: at rest after {:?} s", f.rest_t);
            let lie = clearance(Ground::Wall, &s, &f.end);
            assert!(lie >= -0.001, "{what}: at rest still {:.1} mm in the wall or the ground", -lie * 1000.0);
        }
    }
}
