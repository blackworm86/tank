//! The Horde bike carries its biker in sight (design/pipeline-modelli.md 6.1, the coordinator 2026-12-21: «monta il
//! pilota animato (clip «guida») alla sella di raider_bike», the bike now assets/models/orda_moto.glb). The shipped rider model is read from its real `.glb` in a
//! window-less app with the riders' own systems (src/presentation/rider_view.rs), on a bike set down by hand and turned
//! off the axes: in the frames his clip plays, his hips sit on the saddle and his palms on the grips and his ankles
//! on the footpegs, the bike model's empties RIDE.seat, RIDE.grip.L/R, RIDE.peg.L/R (assets/models/orda_moto.glb), all
//! turned with the bike; once the bike is destroyed he is no longer drawn.

use std::{
    path::PathBuf,
    time::{Duration, Instant},
};

use bevy::{
    animation::AnimationPlugin, asset::AssetPlugin, gltf::GltfPlugin,
    mesh::{MeshPlugin, skinning::{SkinnedMesh, SkinnedMeshInverseBindposes}}, prelude::*,
    time::TimeUpdateStrategy, world_serialization::WorldSerializationPlugin,
};
use rustline::{
    config::GameConfig,
    content::data::{Content, load},
    horde::{Fleet, Veh, VehDef, drive::Drive, view::VehBox},
    presentation::rider_view::{Rider, RiderRigged, RiderViewPlugin},
    systems::hittable::Hittable,
};

const FRAME_S: f32 = 1.0 / 60.0;
/// The bike's points in its model's frame (glTF: +z forward, +y up), its empties RIDE.seat, RIDE.grip.L, RIDE.peg.L
/// (Blender's frame (0, 0.18, 0.85), (0.455, -0.56, 1.17), (0.25, 0, 0.32)): the saddle's top, the left grip, the left
/// footpeg's top.
const SEAT: Vec3 = Vec3::new(0.0, 0.85, -0.18);
const GRIP_L: Vec3 = Vec3::new(0.455, 1.17, 0.56);
const PEG_L: Vec3 = Vec3::new(0.25, 0.32, 0.0);
/// The hips' head over the saddle, the palm over the grip's middle, the ankle over and behind the peg
/// (tools/asset-pipeline/modelli/clip_mano.py).
const HIPS_UP: f32 = 0.085;
const PALM_UP: f32 = 0.02;
const ANKLE: Vec3 = Vec3::new(0.0, 0.075, -0.06);
/// The palm's middle along the hand bone (animazioni.PALM_M).
const PALM_M: f32 = 0.075;
/// How far off a point may be, metres (the clip's sway moves the hips by a few millimetres).
const TOL_M: f32 = 0.03;
const BIKE_ID: u32 = 4;

fn shipped() -> (GameConfig, Content) {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    (GameConfig::load(&root.join("config/game.toml")).expect("config/game.toml loads"), load(&root.join("data")).expect("data/ loads").0)
}

fn bike(c: &Content) -> (VehDef, Veh) {
    let def = VehDef::from_content(c, "bike").expect("the bike in data/");
    let v = Veh {
        kind: 0,
        d: Drive { id: BIKE_ID, pos: Vec2::new(30.0, 40.0), heading: 0.7, rad: def.rad, ..Default::default() },
        y: 0.0,
        vy: 0.0,
        pitch: 0.0,
        roll: 0.0,
        turret_yaw: 0.0,
        hit: Hittable::new(BIKE_ID, &def.id, def.tracked(), def.hp, def.rad, 2.8),
        tier: 1,
        band: None,
        wps: vec![Vec2::new(30.0, 40.0)],
        wp_i: 0,
        alert: None,
        dest: None,
        path_t: 0.0,
        think: 1.0,
        cool: 0.0,
        foe: None,
        unloaded: false,
        hd_t: -99.0,
        hd_go: false,
        crest_at: None,
        title: None,
        last_foe: None,
        alert_t: 0.0,
        notice: 0.0,
        notice_rate: 0.0,
        notice_t: f32::NEG_INFINITY,
    };
    (def, v)
}

/// The app with the riders' systems, the bike in the fleet and its drawn root set as the Horde's drawing sets it
/// (crate::horde::view::sync): at its place, turned to its heading, tilted.
fn app() -> (App, Transform) {
    let (cfg, c) = shipped();
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        AssetPlugin { file_path: PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("assets").to_string_lossy().into_owned(), ..default() },
        TransformPlugin,
        WorldSerializationPlugin,
        MeshPlugin,
        GltfPlugin::default(),
        AnimationPlugin,
    ));
    app.init_asset::<StandardMaterial>().init_asset::<Image>();
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(FRAME_S)));
    app.insert_resource(cfg);
    let (def, v) = bike(&c);
    let at = Transform::from_xyz(v.d.pos.x, 1.5, v.d.pos.y).with_rotation(Quat::from_rotation_y(v.d.heading) * Quat::from_rotation_z(0.12));
    let mut fleet = Fleet::default();
    (fleet.defs, fleet.vehs) = (vec![def], vec![v]);
    app.insert_resource(fleet);
    app.add_plugins(RiderViewPlugin);
    app.finish();
    app.cleanup();
    app.world_mut().spawn((VehBox(BIKE_ID), at, Visibility::default()));
    (app, at)
}

/// How long, in real time, the rider's `.glb` may take to be read from disk and rigged: the frames carry a fixed
/// game time, so on a loaded machine the asset tasks lag behind any count of frames; only the real clock bounds them.
const LOAD_LIMIT: Duration = Duration::from_secs(180);

/// Runs frames till the rider is mounted and rigged (his model read from disk), however many it takes, within
/// `LOAD_LIMIT` of real time; then a few more for his clip to settle.
fn till_rigged(app: &mut App) {
    let start = Instant::now();
    while start.elapsed() < LOAD_LIMIT {
        app.update();
        if app.world_mut().query::<&RiderRigged>().iter(app.world()).count() == 1 {
            for _ in 0..20 {
                app.update();
            }
            return;
        }
        // leave the asset tasks the processor between frames
        std::thread::sleep(Duration::from_millis(1));
    }
    panic!("the bike's rider was not mounted and rigged in {LOAD_LIMIT:?}");
}

/// A bone of the rider by name: its world transform.
fn bone(app: &mut App, name: &str) -> GlobalTransform {
    let mut q = app.world_mut().query::<(&Name, &GlobalTransform)>();
    q.iter(app.world()).find(|(n, _)| n.as_str() == name).map(|(_, g)| *g).unwrap_or_else(|| panic!("no bone {name}"))
}

#[test]
fn the_bike_carries_its_biker_on_the_saddle_hands_on_the_grips_feet_on_the_pegs() {
    let (mut app, at) = app();
    till_rigged(&mut app);
    let mut riders = app.world_mut().query::<(&Rider, &ChildOf)>();
    let parents: Vec<(u32, Entity)> = riders.iter(app.world()).map(|(r, p)| (r.0, p.parent())).collect();
    let mut boxes = app.world_mut().query::<(Entity, &VehBox)>();
    let bx = boxes.iter(app.world()).next().unwrap().0;
    assert_eq!(parents, vec![(BIKE_ID, bx)], "one rider, under the bike's drawn root");
    let w = |p: Vec3| at.transform_point(p);
    // over the loop (2 s), every 0.25 s
    for k in 0..8 {
        for _ in 0..15 {
            app.update();
        }
        let hips = bone(&mut app, "hips").translation();
        assert!(hips.distance(w(SEAT + Vec3::Y * HIPS_UP)) < TOL_M, "step {k}: the hips {hips} off the saddle {}", w(SEAT + Vec3::Y * HIPS_UP));
        for (side, sx) in [("L", 1.0), ("R", -1.0)] {
            let flip = Vec3::new(sx, 1.0, 1.0);
            let h = bone(&mut app, &format!("hand.{side}"));
            let palm = h.transform_point(Vec3::Y * PALM_M / h.scale().y);
            let grip = w(GRIP_L * flip + Vec3::Y * PALM_UP);
            assert!(palm.distance(grip) < TOL_M, "step {k}: the {side} palm {palm} off its grip {grip}");
            let ankle = bone(&mut app, &format!("foot.{side}")).translation();
            let peg = w(PEG_L * flip + ANKLE);
            assert!(ankle.distance(peg) < TOL_M, "step {k}: the {side} ankle {ankle} off its peg {peg}");
        }
    }
}

/// The biker is drawn in the metres of his file under the bike (the director, 2026-12-28: no factor on any man): his
/// bones, taken from their rest to where they are, neither grow nor shrink him.
#[test]
fn the_biker_is_drawn_at_his_own_size() {
    let (mut app, _) = app();
    till_rigged(&mut app);
    let mut skins = app.world_mut().query::<&SkinnedMesh>();
    let w = app.world();
    let mut n = 0;
    for skin in skins.iter(w) {
        let bind = w.resource::<Assets<SkinnedMeshInverseBindposes>>().get(&skin.inverse_bindposes).expect("his bones' rest");
        for (&j, b) in skin.joints.iter().zip(bind.iter()) {
            let k = (w.get::<GlobalTransform>(j).expect("a bone").to_matrix() * *b).determinant().abs().cbrt();
            assert!((k - 1.0).abs() < 0.01, "a bone draws him {k} times his size");
            n += 1;
        }
    }
    assert!(n > 0, "the biker has no bones");
}

#[test]
fn a_destroyed_bike_no_longer_shows_its_biker() {
    let (mut app, _) = app();
    till_rigged(&mut app);
    let shown = |app: &mut App| {
        let mut q = app.world_mut().query::<(&Rider, &Visibility)>();
        q.iter(app.world()).all(|(_, v)| *v != Visibility::Hidden)
    };
    assert!(shown(&mut app), "drawn while the bike runs");
    app.world_mut().resource_mut::<Fleet>().vehs[0].hit.hp = 0.0;
    app.update();
    assert!(!shown(&mut app), "a wreck has thrown him");
}
