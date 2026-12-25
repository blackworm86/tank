//! The mech's walk in play at any frame pace (the coordinator, 2026-12-25, on Puntamento's measures of the feet drawn
//! in play: running, the two feet touched 1 to 3 frames apart and a foot's height jumped 20 to 50 cm from a frame to
//! the next; stopping, a foot fell 68 cm in a frame; the Rats' mech at a walk, 52 steps of 123 jumped).
//!
//! What was wrong: each frame the walk read where its root was drawn the frame BEFORE (its `GlobalTransform`, set at
//! the end of a frame) and took that way over THIS frame's length. With frames of one length that is the true speed;
//! in play no two frames are as long, the speed read was anything from under a half to over twice the true one, the
//! walk changed pace frame by frame and put its feet down from mid air. A film stepped 1/30 s a frame never showed it.
//!
//! Here the mech is fitted as the player's hull and its root driven as the game drives a hull (fixed steps of 1/60 s,
//! shown between the last two), at 30, 60 and 144 frames a second and at uneven frames; its feet are read where they
//! are drawn (src/presentation/mech_walk.rs `walk_new_mechs`, src/presentation/mech_gait.rs).

use std::{
    path::PathBuf,
    time::{Duration, Instant},
};

use bevy::{asset::AssetPlugin, ecs::system::RunSystemOnce, gltf::GltfPlugin, mesh::MeshPlugin, prelude::*, time::TimeUpdateStrategy, world_serialization::WorldSerializationPlugin};
use rustline::presentation::{
    mech_walk::{MechGaits, MechWalker, WalkCost, walk_new_mechs},
    tank_view::{BarrelModel, BarrelRest, GunModel, TankModel, TurretModel},
    vehicle_model::{MovingPart, VehicleModels, WalkGround, build_vehicle_models, fit_tank_model},
};

const MECH: &str = "models/ratti_mech.glb";
/// How long, in real time, the model may take to be read.
const LOAD_LIMIT: Duration = Duration::from_secs(120);
/// The game's fixed step, seconds (config/game.toml `sim.fixed_hz`).
const STEP_S: f32 = 1.0 / 60.0;
/// The paces the walk is seen at: 30, 60 and 144 frames a second, and uneven frames.
const PACES: [Option<f32>; 4] = [Some(30.0), Some(60.0), Some(144.0), None];
/// No foot goes faster than this, m/s: so much, and so much for each m/s of the fastest the hull went in the last half
/// second (a running leg's swing is the fastest true motion: 23 m/s at 8.4 m/s, and a step home standing takes 8.5);
/// and up or down (14 m/s running). The jumps measured in play were 60 to 280 m/s.
const FOOT_MPS: (f32, f32) = (10.0, 3.0);
const FOOT_UP_MPS: (f32, f32) = (7.0, 1.5);
/// A lifted foot is in the air at least this long, seconds (a running step: a third of a second).
const FLIGHT_S: f32 = 0.2;
/// Running, two touches are never nearer than this, seconds (half a stride at full speed takes a third).
const TOUCH_GAP_S: f32 = 0.25;
/// The mech's full speed (m/s, data/base/upgrades.toml `[hull.mech]`: 6.79 on the road), what it gains and how hard it
/// stops (m/s²: from full speed in a third of a second, as Puntamento's record has it).
const RUN_MPS: f32 = 6.8;
const HARD: (f32, f32) = (6.0, 20.0);

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

/// The mech fitted as the player's hull, walking: the app, the hull's root and its two feet's frames (left, right).
fn mech() -> (App, Entity, [Entity; 2]) {
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        AssetPlugin { file_path: root().join("assets").to_string_lossy().into_owned(), ..default() },
        TransformPlugin,
        WorldSerializationPlugin,
        MeshPlugin,
        GltfPlugin::default(),
    ));
    app.init_asset::<StandardMaterial>().init_asset::<Image>();
    app.init_resource::<VehicleModels>().add_systems(Update, build_vehicle_models);
    app.finish();
    app.cleanup();
    let handle = app.world().resource::<AssetServer>().load(MECH.to_string());
    app.world_mut().resource_mut::<VehicleModels>().asked.insert(MECH.to_string(), handle);
    let start = Instant::now();
    while app.world().resource::<VehicleModels>().built.is_empty() {
        assert!(app.world().resource::<VehicleModels>().failed.is_empty(), "the mech failed to read");
        assert!(start.elapsed() < LOAD_LIMIT, "the mech not read in {LOAD_LIMIT:?}");
        app.update();
        std::thread::sleep(Duration::from_millis(1));
    }
    let mut cfg = rustline::config::GameConfig::load(&root().join("config/game.toml")).expect("the values file");
    cfg.tank_model.model = MECH.into();
    cfg.tank_model.model_scale = 1.0;
    app.insert_resource(cfg);
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(STEP_S)));
    let world = app.world_mut();
    let barrel = world.spawn((BarrelModel, BarrelRest(0.0), Transform::default())).id();
    let gun = world.spawn((GunModel, Transform::default())).add_child(barrel).id();
    let turret = world.spawn((TurretModel, Transform::default())).add_child(gun).id();
    let tank = world.spawn((TankModel, Transform::default(), Visibility::default())).add_child(turret).id();
    world.run_system_once(fit_tank_model).expect("the mech fits");
    app.update();
    let world = app.world_mut();
    let mut q = world.query::<(Entity, &MovingPart)>();
    let named: Vec<(Entity, String)> = q.iter(world).map(|(e, m)| (e, m.name.clone())).collect();
    let foot = |s: &str| named.iter().find(|(_, n)| *n == format!("LEG.{s}.FOOT")).map(|(e, _)| *e).unwrap_or_else(|| panic!("no {s} foot"));
    let feet = [foot("L"), foot("R")];
    assert!(app.world().get::<MechWalker>(tank).is_some(), "the mech walks");
    app.insert_resource(MechGaits::shipped()).init_resource::<WalkCost>().add_systems(Update, walk_new_mechs);
    (app, tank, feet)
}

/// Frames' lengths for `secs` seconds: `fps` of them a second, or (`None`) uneven as a game's are (short and long
/// ones mixed, a slow one now and then; the same run every time).
fn frames(secs: f32, fps: Option<f32>) -> Vec<f32> {
    let (mut out, mut t, mut seed) = (Vec::new(), 0.0, 12345u32);
    while t < secs {
        let dt = match fps {
            Some(f) => 1.0 / f,
            None => {
                seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                let r = (seed >> 8) as f32 / (1u32 << 24) as f32;
                if r > 0.97 { 0.07 } else { 0.006 + 0.03 * r * r }
            }
        };
        out.push(dt);
        t += dt;
    }
    out
}

/// A stretch of a drive: from `from` to `to` seconds, the speed asked (m/s) and the turn asked (rad/s).
struct Leg(f32, f32, f32, f32);

/// A frame as drawn: how long since the frame before, the hull's true speed (m/s) and turn (rad/s), where its feet's
/// frames are in the world, which stand, and whether the walk rests.
#[derive(Clone, Copy)]
struct Seen {
    dt: f32,
    v: f32,
    w: f32,
    feet: [Vec3; 2],
    down: [bool; 2],
    still: bool,
}

/// The mech driven over level ground as the game drives a hull (it gains `HARD.0` m/s² and brakes `HARD.1` in fixed
/// steps, a frame shows it between the last two), drawn at the frames `dts`.
fn drive(dts: &[f32], legs: &[Leg]) -> Vec<Seen> {
    let (mut app, tank, feet) = mech();
    let secs: f32 = dts.iter().sum();
    let (mut at, mut h, mut v, mut w) = (Vec2::ZERO, 0.0f32, 0.0f32, 0.0f32);
    let mut sim = vec![(at, h, v, w)];
    for i in 0..(secs / STEP_S) as usize + 4 {
        let t = i as f32 * STEP_S;
        let (tv, tw) = legs.iter().find(|l| l.0 <= t && t < l.1).map_or((0.0, 0.0), |l| (l.2, l.3));
        v += (tv - v).clamp(-HARD.1 * STEP_S, HARD.0 * STEP_S);
        w += (tw - w).clamp(-6.0 * STEP_S, 6.0 * STEP_S);
        h += w * STEP_S;
        at += Vec2::new(h.sin(), h.cos()) * (v * STEP_S);
        sim.push((at, h, v, w));
    }
    let mut out = Vec::new();
    let mut t = 0.0;
    for &dt in dts {
        t += dt;
        let (k, a) = ((t / STEP_S) as usize, (t / STEP_S).fract());
        let (p, q) = (sim[k], sim[k + 1]);
        let (place, heading) = (p.0.lerp(q.0, a), p.1 + (q.1 - p.1) * a);
        app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(dt)));
        let mut root = app.world_mut().get_mut::<Transform>(tank).expect("the hull's root");
        (root.translation, root.rotation) = (Vec3::new(place.x, 0.0, place.y), Quat::from_rotation_y(heading));
        app.update();
        let world = app.world();
        let state = world.get::<MechWalker>(tank).expect("the walker").state;
        let place = |e: Entity| world.get::<GlobalTransform>(e).expect("a foot's frame").translation();
        out.push(Seen { dt, v: q.2, w: q.3, feet: [place(feet[0]), place(feet[1])], down: [state.feet[0].planted, state.feet[1].planted], still: state.still });
    }
    out
}

/// The feet of a drive: none goes from a frame to the next faster than a leg swings, none is in the air for less than
/// a step takes. Returns each touch: when (seconds) and which foot.
fn feet_move_as_legs_do(name: &str, seen: &[Seen]) -> Vec<(f32, usize)> {
    // (the feet are a hull's width apart: what a turn adds to their speed)
    const OUT_M: f32 = 1.5;
    let (mut t, mut up, mut touches) = (0.0, [None::<f32>; 2], Vec::new());
    let mut fast: Vec<(f32, f32)> = Vec::new();
    for (n, pair) in seen.windows(2).enumerate() {
        let (a, b) = (pair[0], pair[1]);
        t += b.dt;
        fast.push((t, b.v.abs().max(a.v.abs()) + b.w.abs().max(a.w.abs()) * OUT_M));
        let hull = fast.iter().rev().take_while(|(s, _)| *s > t - 0.5).map(|(_, v)| *v).fold(0.0, f32::max);
        for i in 0..2 {
            let (speed, rise) = (a.feet[i].distance(b.feet[i]) / b.dt, (b.feet[i].y - a.feet[i].y).abs() / b.dt);
            assert!(speed < FOOT_MPS.0 + FOOT_MPS.1 * hull, "{name} frame {n} ({t:.2} s) foot {i}: {speed:.1} m/s, the hull at {hull:.1} ({} -> {})", a.feet[i], b.feet[i]);
            assert!(rise < FOOT_UP_MPS.0 + FOOT_UP_MPS.1 * hull, "{name} frame {n} ({t:.2} s) foot {i}: {rise:.1} m/s up or down, the hull at {hull:.1}");
            if a.down[i] && !b.down[i] {
                up[i] = Some(t);
            }
            if !a.down[i] && b.down[i] {
                if let Some(from) = up[i] {
                    assert!(t - from > FLIGHT_S, "{name} ({t:.2} s) foot {i}: down again {:.3} s after it lifted", t - from);
                }
                touches.push((t, i));
            }
        }
    }
    touches
}

/// A way up the stairs (a metre in four steps of 25 cm, 1.5 m each, from 8 m on) with a bank 1.75 m high all along
/// one side of it, half a metre off its middle: under one foot, a wall to it while the hull is low and more and more
/// ground as the hull climbs (the Rats' mech among banks, 2026-12-25: its hull's height passed the bank's top less
/// `ground_up_m` and a foot in the air went up 66 cm in a frame).
fn beside_a_bank(p: Vec2) -> f32 {
    const UP: [f32; 5] = [0.25, 0.5, 0.75, 1.0, 1.0];
    if p.x > 0.5 {
        1.75
    } else if p.y < 8.0 {
        0.0
    } else {
        UP[(((p.y - 8.0) / 1.5) as usize).min(UP.len() - 1)]
    }
}
/// Among banks no foot goes up or down faster than this, m/s, over what the hull itself does: so much, and so much for
/// each m/s the foot goes over the ground (src/presentation/mech_gait.rs `BANK_UP_MPS`).
const BANK_UP_MPS: (f32, f32) = (22.0, 3.0);

#[test]
fn in_play_up_the_stairs_beside_a_tall_bank_no_foot_jumps_as_the_bank_comes_to_be_ground() {
    for speed in [1.5, 3.8f32] {
        for fps in PACES {
            // Arrange: the mech on that ground, its hull's height following the stairs' as the Horde's hulls do (a
            // twelfth of a second behind, in fixed steps, shown between the last two)
            let (mut app, tank, feet) = mech();
            app.insert_resource(WalkGround(beside_a_bank));
            let dts = frames(16.0 / speed + 2.0, fps);
            let (mut z, mut v, mut y) = (0.0f32, 0.0f32, 0.0f32);
            let mut sim = vec![(z, y)];
            for _ in 0..(dts.iter().sum::<f32>() / STEP_S) as usize + 4 {
                v = (v + HARD.0 * STEP_S).min(speed);
                z += v * STEP_S;
                y += (beside_a_bank(Vec2::new(0.0, z)) - y) * (STEP_S * 12.0).min(1.0);
                sim.push((z, y));
            }
            // Act
            let (mut t, mut was) = (0.0, None::<([Vec3; 2], f32)>);
            for (n, &dt) in dts.iter().enumerate() {
                t += dt;
                let (k, a) = ((t / STEP_S) as usize, (t / STEP_S).fract());
                let (p, q) = (sim[k], sim[k + 1]);
                let (z, y) = (p.0 + (q.0 - p.0) * a, p.1 + (q.1 - p.1) * a);
                app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(dt)));
                app.world_mut().get_mut::<Transform>(tank).expect("the hull's root").translation = Vec3::new(0.0, y, z);
                app.update();
                let place = |e: Entity| app.world().get::<GlobalTransform>(e).expect("a foot's frame").translation();
                let now = [place(feet[0]), place(feet[1])];
                // Assert
                if let Some((before, y_was)) = was {
                    let hull = (y - y_was).abs() / dt;
                    for i in 0..2 {
                        let (along, up) = (before[i].xz().distance(now[i].xz()) / dt, (now[i].y - before[i].y).abs() / dt);
                        assert!(
                            up < hull + BANK_UP_MPS.0 + BANK_UP_MPS.1 * along,
                            "at {speed} m/s, {fps:?} frames a second, frame {n} ({t:.2} s) foot {i}: {up:.1} m/s up or down ({:.2} m in the frame) going {along:.1} m/s over the ground, the hull {hull:.1} m/s up or down",
                            (now[i].y - before[i].y).abs()
                        );
                    }
                }
                was = Some((now, y));
            }
        }
    }
}

#[test]
fn in_play_at_every_frame_pace_the_mechs_feet_never_jump() {
    // a run braked hard to a stop, and a Rats' mech's patrol: fast and slow by turns, turning, stopping
    let run = || vec![Leg(0.5, 5.0, RUN_MPS, 0.0)];
    let patrol = || {
        vec![Leg(0.5, 1.5, 1.5, 0.0), Leg(1.5, 2.2, 4.5, 0.3), Leg(2.2, 3.0, 2.5, 0.0), Leg(3.0, 4.0, 5.3, -0.4), Leg(4.0, 4.6, 0.5, 0.0), Leg(4.6, 5.5, 3.8, 0.5), Leg(5.5, 6.0, 5.3, 0.0), Leg(6.0, 7.0, 1.0, -0.6),
             Leg(7.0, 8.0, 4.8, 0.0), Leg(8.5, 9.5, 5.3, 0.2), Leg(9.5, 10.0, 2.0, 0.0)]
    };
    for fps in PACES {
        let _ = feet_move_as_legs_do(&format!("run and stop at {fps:?}"), &drive(&frames(8.0, fps), &run()));
        let _ = feet_move_as_legs_do(&format!("patrol at {fps:?}"), &drive(&frames(12.0, fps), &patrol()));
    }
}

#[test]
fn in_play_running_the_mechs_feet_touch_by_turns() {
    for fps in PACES {
        // Arrange, Act: eight seconds at full speed
        let seen = drive(&frames(9.0, fps), &[Leg(0.5, 9.0, RUN_MPS, 0.0)]);
        let touches = feet_move_as_legs_do(&format!("run at {fps:?}"), &seen);
        // Assert: once it runs, left and right by turns, never two touches together
        let running: Vec<_> = touches.iter().filter(|(t, _)| *t > 2.5).collect();
        assert!(running.len() > 12, "at {fps:?}: {} touches", running.len());
        for w in running.windows(2) {
            assert!(w[0].1 != w[1].1 && w[1].0 - w[0].0 > TOUCH_GAP_S, "at {fps:?}: foot {} at {:.3} s, foot {} at {:.3} s", w[0].1, w[0].0, w[1].1, w[1].0);
        }
    }
}

#[test]
fn in_play_braked_from_a_run_the_mech_ends_on_a_true_step() {
    for fps in PACES {
        // Arrange, Act: a run, the hull stopped as hard as the game stops one
        let seen = drive(&frames(9.0, fps), &[Leg(0.5, 5.0, RUN_MPS, 0.0)]);
        let _ = feet_move_as_legs_do(&format!("stop at {fps:?}"), &seen);
        // Assert: after the hull has stopped a foot still comes down (the step it was taking, and the steps home), in
        // a step's time, and the mech ends standing on both feet
        let mut t = 0.0;
        let stopped = seen.iter().position(|s| {
            t += s.dt;
            t > 5.0 && s.v == 0.0
        });
        let stopped = stopped.expect("it stops");
        let mut last = None;
        let mut after = 0.0;
        for w in seen.windows(2).skip(stopped) {
            after += w[1].dt;
            if (0..2).any(|i| !w[0].down[i] && w[1].down[i]) {
                last = Some(after);
            }
        }
        let end = seen[seen.len() - 1];
        assert!(end.still && end.down == [true; 2], "at {fps:?}: not standing at the end");
        assert!(last.is_some_and(|t| t < 2.5), "at {fps:?}: its last step {last:?} s after the hull stopped");
    }
}
