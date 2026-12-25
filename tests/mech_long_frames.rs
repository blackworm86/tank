//! The mech drawn through frames as long as a slow machine's (the coordinator, 2026-12-25: the game fell loading the
//! mech as the player's hull, «min > max, min = -0.17453292, max = -0.57901835», at the clamp that lays its arms under
//! their roof).
//!
//! What was wrong: the arms' roof follows the torso's turn on a spring, and the spring's step took its pull once for
//! the whole frame. Past stiffness x frame = 0.83 each step threw it further off than the one before: at the roof's
//! stiffness (12), any frame slower than 14 a second. A few on end, as a loading game's are, and the roof was 33
//! degrees under how far the arms lower. The pelvis' springs went the same way under 19 frames a second
//! (src/presentation/mech_gait.rs `settle` and its tests).
//!
//! Here the mech is fitted as the player's hull, its gun laid high, and its torso turned from where the arms rise
//! highest to where they rise least through ten frames of 0.1, 0.25 and 0.5 s.

use std::{
    path::PathBuf,
    time::{Duration, Instant},
};

use bevy::{asset::AssetPlugin, ecs::system::RunSystemOnce, gltf::GltfPlugin, mesh::MeshPlugin, prelude::*, time::TimeUpdateStrategy, world_serialization::WorldSerializationPlugin};
use rustline::{
    config::GameConfig,
    presentation::{
        mech_walk::{MechGaits, MechWalker, WalkCost, arm_roof, walk_new_mechs},
        tank_view::{BarrelModel, BarrelRest, GunModel, TankModel, TurretModel},
        vehicle_model::{VehicleModels, build_vehicle_models, fit_tank_model},
    },
    systems::{
        gunnery::Gun,
        tank::{Ground, Tank},
    },
};

const MECH: &str = "models/ratti_mech.glb";
/// How long, in real time, the model may take to be read.
const LOAD_LIMIT: Duration = Duration::from_secs(120);
/// A frame of a game that runs well, seconds.
const SHORT_S: f32 = 1.0 / 60.0;
/// Frames as long as a slow machine's, seconds (the game eases over a tenth of a second of a frame at most, Bevy's
/// clock hands on a quarter).
const LONG_S: [f32; 3] = [0.1, 0.25, 0.5];
/// How many long frames on end.
const LONG_FRAMES: usize = 10;
/// The torso's turn while the frames are long, degrees a second: a fast traverse.
const TURN_DEG_S: f32 = 120.0;
/// The gun laid this high, degrees: over every roof, so the roof is what stops the arms.
const LAID_DEG: f32 = 60.0;
/// The roofs of the two turns tried are at least this far apart, degrees (the model's go from 17 to 38).
const ROOFS_APART_DEG: f32 = 10.0;
/// The eased roof is never further than this past the model's lowest and highest, degrees (a spring on the move
/// carries a little past its rest).
const ROOF_PAST_DEG: f32 = 4.0;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

/// Level ground.
struct Flat;

impl Ground for Flat {
    fn sample(&self, _: f32, _: f32) -> Option<(f32, f32)> {
        Some((0.0, 0.0))
    }
}

/// The mech fitted as the player's hull, standing, its gun laid [`LAID_DEG`] up: the app and the hull's root.
fn mech() -> (App, Entity) {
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
    let mut cfg = GameConfig::load(&root().join("config/game.toml")).expect("the values file");
    cfg.tank_model.model = MECH.into();
    cfg.tank_model.model_scale = 1.0;
    cfg.tank_model.elev_max_deg = cfg.tank_model.elev_max_deg.max(LAID_DEG);
    let mut gun = Gun::new(&cfg.gun, &[], 1);
    gun.elev = LAID_DEG.to_radians();
    let tank = Tank::new(&cfg.tank, &Flat, Vec2::ZERO, 0.0);
    app.insert_resource(cfg);
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(SHORT_S)));
    let world = app.world_mut();
    world.spawn((tank, gun));
    let barrel = world.spawn((BarrelModel, BarrelRest(0.0), Transform::default())).id();
    let gun = world.spawn((GunModel, Transform::default())).add_child(barrel).id();
    let turret = world.spawn((TurretModel, Transform::default())).add_child(gun).id();
    let hull = world.spawn((TankModel, Transform::default(), Visibility::default())).add_child(turret).id();
    world.run_system_once(fit_tank_model).expect("the mech fits");
    app.update();
    assert!(app.world().get::<MechWalker>(hull).is_some(), "the mech walks");
    app.insert_resource(MechGaits::shipped()).init_resource::<WalkCost>().add_systems(Update, walk_new_mechs);
    (app, hull)
}

/// A frame `dt` seconds long with the torso turned `turn` degrees off the legs, as the game turns it to aim. Returns
/// the arms' eased roof, degrees.
fn frame(app: &mut App, hull: Entity, turn: f32, dt: f32) -> f32 {
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(dt)));
    let torso = app.world().get::<MechWalker>(hull).expect("the walker").torso.expect("the mech's torso");
    app.world_mut().get_mut::<Transform>(torso).expect("the torso's frame").rotation = Quat::from_rotation_y(turn.to_radians());
    app.update();
    app.world().get::<MechWalker>(hull).expect("the walker").roof.0
}

#[test]
fn through_long_frames_the_arms_stay_between_their_lowest_and_their_roof() {
    for long in LONG_S {
        // Arrange: the torso where the arms rise highest, long enough at a good pace for the roof to be there
        let (mut app, hull) = mech();
        let table = app.world().get::<MechWalker>(hull).expect("the walker").arm_up.clone();
        let down = app.world().get::<MechWalker>(hull).expect("the walker").arm_down;
        let at = |pick: fn(f32, f32) -> bool| (0..table.len()).fold(0, |a, i| if pick(table[i], table[a]) { i } else { a }) as f32 * 5.0;
        let (high, low) = (at(|a, b| a > b), at(|a, b| a < b));
        let (lowest, highest) = (arm_roof(&table, low, 0.0), arm_roof(&table, high, 0.0));
        assert!(highest - lowest > ROOFS_APART_DEG, "the model's roofs: {lowest} to {highest}");
        let mut roof = 0.0;
        for _ in 0..120 {
            roof = frame(&mut app, hull, high, SHORT_S);
        }
        let began = roof;
        // Act: the torso turned to where they rise least, the short way round, through frames `long` seconds long,
        // then left there at a good pace again
        let (mut turn, mut seen) = (high, Vec::new());
        for n in 0..LONG_FRAMES + 240 {
            let dt = if n < LONG_FRAMES { long } else { SHORT_S };
            let left = (low - turn + 540.0).rem_euclid(360.0) - 180.0;
            turn = if left.abs() <= TURN_DEG_S * dt { low } else { turn + left.signum() * TURN_DEG_S * dt };
            roof = frame(&mut app, hull, turn, dt);
            let w = app.world().get::<MechWalker>(hull).expect("the walker");
            let arms: Vec<f32> = w.arms.iter().flatten().map(|(e, rest)| {
                let t = app.world().get::<Transform>(*e).expect("an arm's frame");
                // how far the arm is lifted off its rest, degrees
                -(rest.rotation.inverse() * t.rotation).to_euler(EulerRot::XYZ).0.to_degrees()
            }).collect();
            seen.push((n, dt, turn, roof, arms));
        }
        // Assert: the roof went from the one to the other and never anywhere else, and the arms were always between
        // how far they lower and the roof of the turn they were at
        assert!(began - roof > ROOFS_APART_DEG, "frames of {long} s: the roof from {began} to {roof}, the model's {highest} to {lowest}");
        for (n, dt, turn, roof, arms) in &seen {
            let what = format!("frames of {long} s, frame {n} ({dt} s) at {turn} degrees");
            assert!((lowest - ROOF_PAST_DEG..=highest + ROOF_PAST_DEG).contains(roof), "{what}: the roof at {roof}, the model's {lowest} to {highest}");
            assert_eq!(arms.len(), 2, "{what}: the mech's two arms");
            for a in arms {
                assert!((-down - 0.01..=highest + 0.01).contains(a), "{what}: an arm at {a} degrees, between {} and {highest}", -down);
            }
        }
        let (.., arms) = &seen[seen.len() - 1];
        for a in arms {
            assert!((a - lowest).abs() < 1.5, "frames of {long} s: at the end an arm at {a} degrees, its roof {lowest}");
        }
    }
}
