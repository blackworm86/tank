//! The mech's walk (src/presentation/walker.rs; design/ratti-nuove-unita.md §1.1, the approved proposal), walked on
//! made-up ground at 60 frames a second: slow and fast, in a curve, turning on the spot, starting, braking, backing
//! up and turning back, on flat ground, a slope, a side slope, rubble and a crater. Each walk holds: a planted foot
//! slips at most 5 cm, every joint stays inside the model's ranges, nothing jumps from one frame to the next, a
//! planted foot stands on the ground (at top speed the mech runs, both feet up a moment between its steps); the outer foot steps longer in a curve, a turn on the spot is walked in steps of
//! at most 20 degrees, a fast walk takes longer steps than a slow one.

use bevy::math::{Vec2, Vec3};
use rustline::presentation::walker::{Body, Jump, Limits, Pose, WalkState, WalkTune, WalkerRig, walk};

const DT: f32 = 1.0 / 60.0;
/// A planted foot's slip at most, metres (§1.1: «non scivola mai più di 5 cm»).
const SLIP_M: f32 = 0.05;
/// A joint turns at most this much in a frame (degrees: 720 a second, a fast stride's quickest) ...
const JOINT_STEP_DEG: f32 = 12.0;
/// ... and how fast it turns changes smoothly: its change from one frame to the next (its acceleration, degrees a
/// frame a frame) itself changes at most this much a frame. A jump (a joint that starts or stops turning at once)
/// shows there as a lone spike; a quick, even swing does not, though a stride at 7 m/s reverses a foot in a fifth of a
/// second and accelerates its knee hard.
const JOINT_JERK_DEG: f32 = 2.5;
/// ... and the pelvis moves at most this much (metres).
const PELVIS_STEP_M: f32 = 0.03;

/// The mech's legs as `assets/models/ratti_mech.glb` builds them (its nodes' places at rest, glTF frame:
/// tools/asset-pipeline/modelli/mano_src/ratti_mech.py).
fn rig() -> WalkerRig {
    let pelvis = Vec3::new(0.0, 1.986, 0.0);
    let knee = Vec3::new(0.0, -0.577, -1.004);
    let ankle = Vec3::new(0.0, -0.961, 0.854);
    WalkerRig {
        pelvis,
        hip: [Vec3::new(1.222, 0.0, -0.064), Vec3::new(-1.222, 0.0, -0.064)],
        knee,
        ankle,
        ankle_h: (pelvis + knee + ankle).y,
        limits: Limits::default(),
    }
}

/// A ground: its height at a point (x, z).
type Ground = Box<dyn Fn(Vec2) -> f32>;

fn flat() -> Ground {
    Box::new(|_| 0.0)
}
/// Up 25 % along +z (14 degrees).
fn slope() -> Ground {
    Box::new(|p| 0.25 * p.y)
}
/// Up 25 % across, along +x.
fn side_slope() -> Ground {
    Box::new(|p| 0.25 * p.x)
}
/// Rubble: lumps up to 0.3 m, in 0.25 m voxel steps.
fn rubble() -> Ground {
    Box::new(|p| {
        let h = 0.15 * ((1.7 * p.x).sin() * (2.3 * p.y).cos() + 1.0);
        (h / 0.25).round() * 0.25
    })
}
/// A crater 1.5 m deep, 4 m round, its middle at (0, 6).
fn crater() -> Ground {
    Box::new(|p| -1.5 * (-(p - Vec2::new(0.0, 6.0)).length_squared() / 16.0).exp())
}

/// A walk: its speed (m/s along the heading, backwards below 0) and turn (rad/s) at each time.
#[derive(Clone, Copy)]
struct Script {
    name: &'static str,
    secs: f32,
    speed: fn(f32) -> f32,
    turn: fn(f32) -> f32,
}

/// What a walk did: the poses, and the feet's landings (foot, place, heading turned since its last landing).
struct Walked {
    poses: Vec<Pose>,
    landings: Vec<(usize, Vec3, f32)>,
}

fn run(s: &Script, ground: &Ground) -> Walked {
    let (rig, tune) = (rig(), WalkTune::default());
    let mut st = WalkState::default();
    let (mut at, mut yaw) = (Vec2::ZERO, 0.0f32);
    let mut poses = Vec::new();
    let mut landings = Vec::new();
    let mut last_yaw: Option<[f32; 2]> = None;
    let mut t = 0.0;
    while t < s.secs {
        let (v, w) = ((s.speed)(t), (s.turn)(t));
        yaw += w * DT;
        let dir = Vec2::new(yaw.sin(), yaw.cos());
        at += dir * v * DT;
        let body = Body { at: Vec3::new(at.x, ground(at), at.y), yaw, vel: Vec3::new(dir.x, 0.0, dir.y) * v, turn: w };
        let was = [st.feet[0].swing.is_some(), st.feet[1].swing.is_some()];
        let pose = walk(&rig, &tune, &mut st, &body, Jump::Ground, DT, ground.as_ref());
        // the feet's headings when they first stand, to measure each landing's turn from
        let last = last_yaw.get_or_insert([st.feet[0].yaw, st.feet[1].yaw]);
        for i in 0..2 {
            if was[i] && st.feet[i].swing.is_none() {
                landings.push((i, st.feet[i].at, (st.feet[i].yaw - last[i]).abs()));
                last[i] = st.feet[i].yaw;
            }
        }
        poses.push(pose);
        t += DT;
    }
    Walked { poses, landings }
}

/// The checks every walk holds.
fn holds(s: &Script, ground: &Ground, w: &Walked) {
    let l = Limits::default();
    let ranges = [Some(l.hip.x), l.hip.y, l.hip.z, Some(l.knee.x), Some(l.ankle.x), l.ankle.y, l.ankle.z];
    for (k, p) in w.poses.iter().enumerate() {
        for i in 0..2 {
            if p.planted[i] {
                let slip = (p.ankles[i] - p.ankle_goal[i]).length();
                assert!(slip <= SLIP_M, "{}: frame {k}, foot {i} slips {slip:.3} m", s.name);
                let g = ground(Vec2::new(p.wanted[i].x, p.wanted[i].z));
                assert!((p.wanted[i].y - g).abs() < 0.01, "{}: frame {k}, foot {i} off the ground by {:.3}", s.name, p.wanted[i].y - g);
            }
            for (j, r) in ranges.iter().enumerate() {
                if let Some([lo, hi]) = r {
                    let a = p.legs[i].angles[j];
                    assert!(a >= lo - 0.01 && a <= hi + 0.01, "{}: frame {k}, leg {i} angle {j} = {a:.1} outside {lo}..{hi}", s.name);
                }
            }
        }
        if k > 0 {
            let q = &w.poses[k - 1];
            // the pelvis in the world, less the body's own travel
            let dp = ((p.pelvis_at - q.pelvis_at) - Vec3::new(p.pelvis_at.x - q.pelvis_at.x, 0.0, p.pelvis_at.z - q.pelvis_at.z)).length();
            assert!(dp <= PELVIS_STEP_M, "{}: frame {k}, the pelvis jumps {dp:.3} m", s.name);
            for i in 0..2 {
                for j in 0..7 {
                    let d = p.legs[i].angles[j] - q.legs[i].angles[j];
                    assert!(d.abs() <= JOINT_STEP_DEG, "{}: frame {k}, leg {i} angle {j} turns {d:.1} degrees in a frame", s.name);
                    if k > 2 {
                        let series = [3, 2, 1, 0].map(|b| w.poses[k - b].legs[i].angles[j]);
                        let jerk = jerk_of(series);
                        assert!(jerk <= JOINT_JERK_DEG, "{}: frame {k}, leg {i} angle {j} jumps ({series:.1?} degrees)", s.name);
                    }
                }
            }
        }
    }
}

/// How much a joint's acceleration changes over four frames of its angle (degrees): the third difference.
fn jerk_of(a: [f32; 4]) -> f32 {
    ((a[3] - a[2]) - 2.0 * (a[2] - a[1]) + (a[1] - a[0])).abs()
}

/// Each foot's mean stride (metres) over its last `n` landings.
fn strides(w: &Walked, n: usize) -> [f32; 2] {
    let mut out = [0.0f32; 2];
    for (i, o) in out.iter_mut().enumerate() {
        let at: Vec<Vec3> = w.landings.iter().filter(|(f, _, _)| *f == i).map(|(_, a, _)| *a).collect();
        let d: Vec<f32> = at.windows(2).map(|p| (p[1] - p[0]).length()).collect();
        let last: Vec<f32> = d.iter().rev().take(n).copied().collect();
        *o = last.iter().sum::<f32>() / last.len().max(1) as f32;
    }
    out
}

/// The tank's speeding up (m/s², `tank_accel`) and its top speed (m/s, `tank_speed` × `hull_mech_speed`):
/// data/base/rules/tank.toml.
const ACCEL: f32 = 6.0;
const TOP: f32 = 7.0;
/// A turn starts and stops over this long (seconds): the walk system eases the hull's turn so (the game turns it at
/// once).
const TURN_EASE: f32 = 0.2;

/// Speeding up from standing to `v` at the tank's pace.
fn up_to(v: f32, t: f32) -> f32 {
    (ACCEL * t).min(v)
}
/// A turn of `w` from `t0` to `t1`, eased in and out.
fn turn_between(w: f32, t0: f32, t1: f32, t: f32) -> f32 {
    let e = |x: f32| {
        let x = (x / TURN_EASE).clamp(0.0, 1.0);
        x * x * (3.0 - 2.0 * x)
    };
    w * e(t - t0) * (1.0 - e(t - t1))
}

const STRAIGHT_SLOW: Script = Script { name: "piano, lento", secs: 6.0, speed: |t| up_to(1.5, t), turn: |_| 0.0 };
const STRAIGHT_FAST: Script = Script { name: "piano, forte", secs: 6.0, speed: |t| up_to(TOP, t), turn: |_| 0.0 };
const CURVE: Script = Script { name: "in curva", secs: 8.0, speed: |t| up_to(3.0, t), turn: |t| turn_between(0.45, 0.0, 99.0, t) };
const SPIN: Script = Script { name: "giro da fermo", secs: 5.0, speed: |_| 0.0, turn: |t| turn_between(0.6, 0.0, 3.0, t) };
const START_STOP_BACK: Script = Script {
    name: "partenza, frenata, retromarcia, inversione",
    secs: 8.0,
    speed: |t| match t {
        t if t < 0.5 => 0.0,
        t if t < 1.5 => 3.0 * (t - 0.5),
        t if t < 2.5 => 3.0,
        t if t < 3.2 => 3.0 * (1.0 - (t - 2.5) / 0.7),
        t if t < 3.7 => 0.0,
        t if t < 4.7 => -2.0 * (t - 3.7),
        t if t < 5.7 => -2.0,
        t if t < 6.7 => -2.0 + 5.0 * (t - 5.7),
        _ => 3.0,
    },
    turn: |_| 0.0,
};

#[test]
fn the_jump_check_catches_a_joint_that_starts_at_once_and_lets_a_quick_even_swing_pass() {
    // a knee standing still, then turning 4 degrees a frame at once: a jump
    assert!(jerk_of([0.0, 0.0, 0.0, 4.0]) > JOINT_JERK_DEG);
    // the fast walk's knee as it lifts its foot (degrees, frame by frame): quick, but its speed changes evenly
    let knee = [14.8, 16.8, 19.0, 21.3, 21.4, 17.4, 10.7, 3.1, -4.3, -10.3, -14.2];
    for k in 3..knee.len() {
        assert!(jerk_of([knee[k - 3], knee[k - 2], knee[k - 1], knee[k]]) <= JOINT_JERK_DEG, "frame {k}");
    }
}

#[test]
fn a_slow_walk_and_a_fast_one_on_flat_ground() {
    let g = flat();
    let slow = run(&STRAIGHT_SLOW, &g);
    holds(&STRAIGHT_SLOW, &g, &slow);
    let fast = run(&STRAIGHT_FAST, &g);
    holds(&STRAIGHT_FAST, &g, &fast);
    let (ls, lf) = (strides(&slow, 3), strides(&fast, 3));
    assert!(lf[0] > ls[0] * 1.5 && lf[1] > ls[1] * 1.5, "the fast strides {lf:?} are not much longer than the slow ones {ls:?}");
}

#[test]
fn in_a_curve_the_outer_foot_steps_longer() {
    let g = flat();
    let w = run(&CURVE, &g);
    holds(&CURVE, &g, &w);
    // turning with a positive turn the heading swings toward +x, the left side (+x): the right foot (1) is the outer one
    let s = strides(&w, 6);
    assert!(s[1] > s[0], "the outer foot steps {:.2} m, the inner {:.2} m", s[1], s[0]);
}

#[test]
fn standing_it_turns_in_small_steps() {
    let g = flat();
    let w = run(&SPIN, &g);
    holds(&SPIN, &g, &w);
    assert!(w.landings.len() >= 6, "only {} steps for a 1.8 rad turn", w.landings.len());
    for (i, _, turned) in &w.landings {
        assert!(*turned <= 20f32.to_radians() + 1e-3, "foot {i} turned {:.1} degrees in a step", turned.to_degrees());
    }
}

#[test]
fn it_starts_brakes_backs_up_and_turns_back_without_a_jump() {
    let g = flat();
    let w = run(&START_STOP_BACK, &g);
    holds(&START_STOP_BACK, &g, &w);
}

/// A jump (the Jump Jets): standing for `t0` seconds, crouching, a flight `H` metres high, the landing, standing or
/// walking on; its phases and how high the body is at each time.
const CROUCH: f32 = 0.3;
const FLIGHT: f32 = 0.9;
const LANDING: f32 = 0.35;
const HIGH: f32 = 3.0;
fn jump_at(t0: f32, t: f32) -> (Jump, f32) {
    let t = t - t0;
    if t < 0.0 {
        (Jump::Ground, 0.0)
    } else if t < CROUCH {
        (Jump::Crouch(t / CROUCH), 0.0)
    } else if t < CROUCH + FLIGHT {
        let k = (t - CROUCH) / FLIGHT;
        (Jump::Air(k), 4.0 * HIGH * k * (1.0 - k))
    } else if t < CROUCH + FLIGHT + LANDING {
        (Jump::Land((t - CROUCH - FLIGHT) / LANDING), 0.0)
    } else {
        (Jump::Ground, 0.0)
    }
}

/// What a jump shows: the lowest pelvis crouching, the feet's highest gathering in flight (over their rest, on the
/// hull), the lowest pelvis at the landing.
fn jump_walk(speed: f32) -> (Vec<(Jump, Pose)>, Ground) {
    let (rig, tune, g) = (rig(), WalkTune::default(), flat());
    let mut st = WalkState::default();
    let (mut at, mut out) = (Vec2::ZERO, Vec::new());
    let mut t = 0.0;
    while t < 4.0 {
        let v = up_to(speed, t);
        let (jump, h) = jump_at(1.5, t);
        at += Vec2::Y * v * DT;
        let body = Body { at: Vec3::new(at.x, g(at) + h, at.y), yaw: 0.0, vel: Vec3::Z * v, turn: 0.0 };
        out.push((jump, walk(&rig, &tune, &mut st, &body, jump, DT, g.as_ref())));
        t += DT;
    }
    (out, g)
}

#[test]
fn it_jumps_with_its_legs_bent_gathered_in_flight_and_a_spring_at_the_landing() {
    let l = Limits::default();
    let rest_y = rig().ankle_rest(0).y;
    for speed in [0.0, 3.0] {
        let (w, g) = jump_walk(speed);
        let (mut crouch, mut tuck, mut dip) = (0.0f32, 0.0f32, 0.0f32);
        for (k, (jump, p)) in w.iter().enumerate() {
            for i in 0..2 {
                if p.planted[i] {
                    assert!((p.ankles[i] - p.ankle_goal[i]).length() <= SLIP_M, "{speed} m/s: frame {k}, foot {i} slips");
                    assert!((p.wanted[i].y - g(Vec2::new(p.wanted[i].x, p.wanted[i].z))).abs() < 0.01, "{speed} m/s: frame {k}, foot {i} off the ground");
                }
                let ranges = [Some(l.hip.x), l.hip.y, l.hip.z, Some(l.knee.x), Some(l.ankle.x), l.ankle.y, l.ankle.z];
                for (j, r) in ranges.iter().enumerate() {
                    if let Some([lo, hi]) = r {
                        let a = p.legs[i].angles[j];
                        assert!(a >= lo - 0.01 && a <= hi + 0.01, "{speed} m/s: frame {k}, leg {i} angle {j} = {a:.1}");
                    }
                }
                if k > 0 {
                    for j in 0..7 {
                        let d = p.legs[i].angles[j] - w[k - 1].1.legs[i].angles[j];
                        assert!(d.abs() <= JOINT_STEP_DEG, "{speed} m/s: frame {k} ({jump:?}), leg {i} angle {j} turns {d:.1} degrees");
                    }
                }
            }
            match jump {
                Jump::Crouch(_) => crouch = crouch.min(p.pelvis.y),
                Jump::Air(_) => {
                    let body_y = p.pelvis_at.y - rig().pelvis.y - p.pelvis.y;
                    tuck = tuck.max(p.ankles[0].y - body_y - rest_y);
                }
                Jump::Land(_) => dip = dip.min(p.pelvis.y),
                Jump::Ground => {}
            }
        }
        // it bends its legs at least half the crouch the tune asks, in the jump's short crouch
        assert!(crouch < -0.5 * WalkTune::default().crouch_m, "{speed} m/s: it crouches only {crouch:.2} m before the jump");
        assert!(tuck > 0.4, "{speed} m/s: its feet gather only {tuck:.2} m in flight");
        assert!(dip < -0.2, "{speed} m/s: the landing springs only {dip:.2} m");
        // once it stands again it walks on without a jump
        let after: Vec<Pose> = w.iter().skip(((1.5 + CROUCH + FLIGHT + LANDING + 0.4) / DT) as usize).map(|(_, p)| *p).collect();
        let s = Script { name: "dopo il salto", secs: 0.0, speed: |_| 0.0, turn: |_| 0.0 };
        holds(&s, &g, &Walked { poses: after, landings: Vec::new() });
    }
}

#[test]
fn it_walks_on_slopes_rubble_and_through_a_crater() {
    for (name, g) in [("pendio", slope()), ("pendio di sbieco", side_slope()), ("macerie", rubble()), ("cratere", crater())] {
        for base in [STRAIGHT_SLOW, CURVE] {
            let s = Script { name, ..base };
            let w = run(&s, &g);
            holds(&s, &g, &w);
        }
    }
}
