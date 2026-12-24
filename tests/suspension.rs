//! The modular tank's wheels stay on the ground and the hovertank floats over it (the director, 2026-12-24: «le ruote
//! non seguono il terreno con le sospensioni ... l'hovertank ... dovrebbe fluttuare leggermente a circa 50cm dal
//! terreno»; design/ratti-nuove-unita.md 1.2, 1.3): each driven over flat ground, a slope, voxel steps and a crater,
//! on the models' own wheels and belly (src/presentation/suspension.rs).

use std::{
    path::PathBuf,
    time::{Duration, Instant},
};

use bevy::{asset::AssetPlugin, gltf::GltfPlugin, mesh::MeshPlugin, mesh::VertexAttributeValues, prelude::*, world_serialization::WorldSerializationPlugin};
use rustline::presentation::{
    suspension::{Drive, Hover, HoverCfg, Sprung, SprungCfg, settle, wheel_centre},
    vehicle_model::{VehicleModels, VehicleParts, build_vehicle_models},
};

const LOAD_LIMIT: Duration = Duration::from_secs(60);
const DT: f32 = 1.0 / 60.0;
/// How far a wheel may stand off the ground (metres): the coordinator's 3 cm.
const WHEEL_TOL: f32 = 0.03;
/// The voxels' size, the height of one step (metres).
const VOXEL: f32 = 0.25;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

/// The models read as the game reads them.
fn read(paths: &[&str]) -> App {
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
    let handles: Vec<(String, Handle<bevy::gltf::Gltf>)> = {
        let server = app.world().resource::<AssetServer>().clone();
        paths.iter().map(|p| (p.to_string(), server.load(p.to_string()))).collect()
    };
    app.world_mut().resource_mut::<VehicleModels>().asked.extend(handles);
    let start = Instant::now();
    while app.world().resource::<VehicleModels>().built.len() < paths.len() {
        assert!(app.world().resource::<VehicleModels>().failed.is_empty(), "a model failed to read");
        assert!(start.elapsed() < LOAD_LIMIT, "the models not read in {LOAD_LIMIT:?}");
        app.update();
        std::thread::sleep(Duration::from_millis(1));
    }
    app
}

/// A part's mesh box.
fn bounds(app: &App, p: &VehicleParts, name: &str) -> (Vec3, Vec3) {
    let meshes = app.world().resource::<Assets<Mesh>>();
    let m = meshes.get(p.parts[name].mesh.as_ref().expect("a mesh")).expect("read");
    let Some(VertexAttributeValues::Float32x3(ps)) = m.attribute(Mesh::ATTRIBUTE_POSITION) else { panic!("no positions") };
    ps.iter().map(|p| Vec3::from(*p)).fold((Vec3::MAX, Vec3::MIN), |(lo, hi), p| (lo.min(p), hi.max(p)))
}

/// The grounds: flat, a 10 degree slope up the way it drives, an 8 degree slope across, voxel steps a voxel high
/// every metre, a cannon's crater (2 m round, config crater_max_m 2.5; 0.75 m deep) with a low rim, in voxel steps.
/// A hole deeper than the wheels' travel leaves a wheel hanging over it, as a truck's would.
fn grounds() -> Vec<(&'static str, Box<dyn Fn(Vec2) -> f32>)> {
    vec![
        ("piano", Box::new(|_| 0.0)),
        ("pendio", Box::new(|p: Vec2| (p.y.max(0.0)) * 10f32.to_radians().tan())),
        ("pendio di lato", Box::new(|p: Vec2| p.x * 8f32.to_radians().tan())),
        ("gradini", Box::new(|p: Vec2| (p.y.max(0.0)).floor() * VOXEL)),
        (
            "cratere",
            Box::new(|p: Vec2| {
                let r = p.distance(Vec2::new(0.0, 12.0));
                let bowl = if r < 2.0 { -0.75 * (1.0 - (r / 2.0).powi(2)) } else { 0.0 };
                let rim = 0.25 * (-((r - 2.3) / 0.4).powi(2)).exp();
                ((bowl + rim) / VOXEL).round() * VOXEL
            }),
        ),
    ]
}

/// The root as the tank puts it: on the blend of the columns between their centres (VoxelMap::ground_at, bilinear),
/// pitched and rolled on that ground 2.5 m round it.
fn root_at(raw: &dyn Fn(Vec2) -> f32, p: Vec2) -> Transform {
    let ground = |q: Vec2| {
        let f = q / VOXEL - Vec2::splat(0.5);
        let (i, t) = (f.floor(), f - f.floor());
        let at = |dx: f32, dz: f32| raw((i + Vec2::new(dx, dz) + Vec2::splat(0.5)) * VOXEL);
        let a = at(0.0, 0.0) + (at(1.0, 0.0) - at(0.0, 0.0)) * t.x;
        let b = at(0.0, 1.0) + (at(1.0, 1.0) - at(0.0, 1.0)) * t.x;
        a + (b - a) * t.y
    };
    let (f, b) = (ground(p + Vec2::Y * 2.5), ground(p - Vec2::Y * 2.5));
    let (l, r) = (ground(p + Vec2::X * 1.5), ground(p - Vec2::X * 1.5));
    let pitch = ((f - b) / 5.0).atan();
    let roll = ((l - r) / 3.0).atan();
    let y = (f + b + l + r) / 4.0;
    Transform::from_xyz(p.x, y, p.y).with_rotation(Quat::from_rotation_x(-pitch) * Quat::from_rotation_z(roll))
}

/// A point of the hull's frame (model units) in the world, the hull lifted and settled by `x`.
fn world(base: &Transform, x: Vec3, s: f32, local: Vec3) -> Vec3 {
    let hull = Transform { translation: Vec3::Y * x.x * s, rotation: settle(x), scale: Vec3::splat(s) };
    base.transform_point(hull.transform_point(local))
}

#[test]
fn every_wheel_of_the_modular_tank_stays_on_the_ground_within_3_cm_on_flat_slope_steps_and_crater() {
    let path = "models/ratti_carro_modulare.glb";
    let app = read(&[path]);
    let models = app.world().resource::<VehicleModels>();
    let p = &models.built[path];
    let mut names: Vec<&String> = p.parts.keys().filter(|n| n.starts_with("WHEEL.")).collect();
    names.sort();
    assert_eq!(names.len(), 8, "the eight wheels");
    let wheels: Vec<(Entity, String, Transform, f32)> = names
        .iter()
        .map(|n| {
            let (lo, hi) = bounds(&app, p, n);
            (Entity::PLACEHOLDER, (*n).clone(), p.parts[*n].at, (hi.y - lo.y) / 2.0)
        })
        .collect();
    let cfg = SprungCfg::default();
    let s = 1.0;
    for (name, ground) in grounds() {
        let mut sp = Sprung::of(wheels.clone()).expect("wheels");
        let track_x = 1.52;
        let mut worst = 0.0f32;
        let (mut hang, mut hung) = (0.0f32, 0);
        let mut prev_x: Option<Vec3> = None;
        let mut jump = 0.0f32;
        // standing a second, then 2 m/s on for 20 m
        for k in 0..(60 + 600) {
            let z = if k < 60 { 0.0 } else { (k - 60) as f32 * DT * 2.0 } - 4.0;
            let base = root_at(&*ground, Vec2::new(0.0, z));
            let df = if k < 60 { 0.0 } else { 2.0 * DT / s };
            let x = sp.step(&cfg, &Drive { base, s, df, dh: 0.0, dt: DT }, &*ground, track_x);
            let lift = world(&base, x, s, Vec3::ZERO).y;
            if let Some(px) = prev_x {
                jump = jump.max((lift - px.x).abs() - 2.0 * DT * 0.2);
            }
            prev_x = Some(Vec3::splat(lift));
            if k < 30 {
                continue; // settling on the springs
            }
            let fwd = (base.rotation * Vec3::Z).xz().normalize();
            for w in &sp.wheels {
                let c = world(&base, x, s, w.transform().translation);
                let want = wheel_centre(&*ground, c.xz(), fwd, w.r * s);
                // a wheel at the end of its travel down hangs over a hole deeper than it reaches
                if (w.off - (-cfg.ride_m - cfg.travel_m) / s).abs() < 1e-4 && c.y > want {
                    hang = hang.max(c.y - want);
                    hung += 1;
                    continue;
                }
                worst = worst.max((c.y - want).abs());
            }
        }
        assert!(worst <= WHEEL_TOL, "{name}: a wheel {worst:.3} m off the ground");
        // only the crater is deeper than the wheels reach, and not by much
        assert!(name == "cratere" || hung == 0, "{name}: wheels hang {hung} times");
        assert!(hang < 0.2, "{name}: a wheel hangs {hang:.2} m over the hole");
        eprintln!("{name}: wheels within {worst:.3} m, hanging {hung} wheel-frames, at most {hang:.2} m");
        assert!(jump < 0.05, "{name}: the hull jumps {jump:.3} m in a frame");
    }
}

/// A wall 3 m high along the hull's left side, `into` metres inside the hull's width (the collision's slack): its top
/// is no ground to climb.
fn wall(side_x: f32, into: f32) -> Box<dyn Fn(Vec2) -> f32> {
    Box::new(move |p: Vec2| if p.x > side_x - into { 3.0 } else { 0.0 })
}

#[test]
fn beside_a_wall_the_modular_tank_keeps_its_wheels_down_and_the_hovertank_its_height() {
    // the modular tank: its hull's side at the fenders, the wall 10 cm into it; the hull stands as on flat ground
    let (tank, hover) = ("models/ratti_carro_modulare.glb", "models/ratti_hovertank.glb");
    let app = read(&[tank, hover]);
    let models = app.world().resource::<VehicleModels>();
    let p = &models.built[tank];
    let mut names: Vec<&String> = p.parts.keys().filter(|n| n.starts_with("WHEEL.")).collect();
    names.sort();
    let wheels: Vec<(Entity, String, Transform, f32)> = names
        .iter()
        .map(|n| {
            let (lo, hi) = bounds(&app, p, n);
            (Entity::PLACEHOLDER, (*n).clone(), p.parts[*n].at, (hi.y - lo.y) / 2.0)
        })
        .collect();
    let side = bounds(&app, p, "HULL").1.x;
    let cfg = SprungCfg::default();
    let flat_lift = |ground: &dyn Fn(Vec2) -> f32| {
        let mut sp = Sprung::of(wheels.clone()).expect("wheels");
        let base = Transform::default();
        let mut x = Vec3::ZERO;
        for _ in 0..180 {
            x = sp.step(&cfg, &Drive { base, s: 1.0, df: 0.0, dh: 0.0, dt: DT }, ground, 1.52);
        }
        x
    };
    let open = flat_lift(&|_| 0.0);
    let beside = flat_lift(&*wall(side, 0.1));
    assert!((beside - open).abs().max_element() < 0.01, "beside the wall the hull stands {beside:?}, on open ground {open:?}");
    // the hovertank: the same, its belly's side 10 cm over the wall
    let p = &models.built[hover];
    let (lo, hi) = bounds(&app, p, "HULL");
    let hc = HoverCfg::default();
    let fly = |ground: &dyn Fn(Vec2) -> f32| {
        let mut h = Hover::of(lo, hi);
        let base = Transform::default();
        let (mut most, mut tilt) = (f32::MIN, 0.0f32);
        for k in 0..240 {
            let x = h.step(&hc, &Drive { base, s: 1.0, df: 0.0, dh: 0.0, dt: DT }, ground, 0.0);
            if k >= 120 {
                most = most.max(x.x);
                tilt = tilt.max(x.y.abs().max(x.z.abs()));
            }
        }
        (most, tilt)
    };
    let (open, _) = fly(&|_| 0.0);
    let (beside, tilt) = fly(&*wall(hi.x, 0.1));
    assert!(beside - open < 0.02, "beside the wall it flies {beside:.2} high, on open ground {open:.2}");
    assert!(tilt < 0.01, "beside the wall it leans {:.1} degrees", tilt.atan().to_degrees());
}

#[test]
fn the_hovertank_floats_half_a_metre_over_flat_slope_steps_crater_and_water_and_never_touches() {
    let path = "models/ratti_hovertank.glb";
    let app = read(&[path]);
    let models = app.world().resource::<VehicleModels>();
    let p = &models.built[path];
    assert!(p.hover, "the hovertank's model says it flies");
    let (lo, hi) = bounds(&app, p, "HULL");
    let cfg = HoverCfg::default();
    let s = 1.0;
    let mut all = grounds();
    // deep water: its surface flat, a metre up
    all.push(("acqua", Box::new(|_| 1.0)));
    for (name, ground) in all {
        let mut h = Hover::of(lo, hi);
        let (mut least, mut flat_sum, mut flat_n) = (f32::MAX, 0.0, 0);
        for k in 0..(120 + 600) {
            let z = if k < 120 { 0.0 } else { (k - 120) as f32 * DT * 3.0 } - 4.0;
            let base = root_at(&*ground, Vec2::new(0.0, z));
            let df = if k < 120 { 0.0 } else { 3.0 * DT / s };
            let x = h.step(&cfg, &Drive { base, s, df, dh: 0.0, dt: DT }, &*ground, 0.0);
            for f in &h.foot {
                let c = world(&base, x, s, *f);
                let air = c.y - ground(c.xz());
                least = least.min(air);
                if (60..120).contains(&k) {
                    flat_sum += air;
                    flat_n += 1;
                }
            }
        }
        assert!(least >= cfg.floor_m - 0.02, "{name}: the belly comes {least:.2} m from the ground");
        if name == "piano" || name == "acqua" {
            let mean = flat_sum / flat_n as f32;
            assert!((mean - cfg.gap_m).abs() < 0.06, "{name}: it floats {mean:.2} m up, not {}", cfg.gap_m);
        }
    }
}
