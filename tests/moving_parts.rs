//! The Desert Rats' hulls' moving parts (src/presentation/vehicle_model.rs `is_moving`; design/ratti-nuove-unita.md
//! §5; the coordinator 2026-12-24: «restano parti proprie solo per i modelli che li hanno ... Gli altri mezzi devono
//! restare identici, con un test»): no other model names a node as a moving part, so every other vehicle is read and
//! built as before; on the four Rats' hulls each moving part stands on a frame of its own, on the part it rides on.

use std::{
    path::PathBuf,
    time::{Duration, Instant},
};

use bevy::{
    asset::AssetPlugin, ecs::system::RunSystemOnce, gltf::GltfPlugin, mesh::MeshPlugin, prelude::*, world_serialization::WorldSerializationPlugin,
};
use rustline::presentation::vehicle_model::{MovingPart, VehicleModels, build_vehicle_models, is_moving, spawn_unit};

/// The four hulls with moving parts, whole (their wrecks are one body).
const HULLS: [&str; 4] = ["models/ratti_mech.glb", "models/ratti_hovertank.glb", "models/ratti_carro_modulare.glb", "models/ratti_drone.glb"];
/// How long, in real time, the four files may take to be read.
const LOAD_LIMIT: Duration = Duration::from_secs(120);

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

/// A `.glb`'s node names, from its JSON chunk.
fn node_names(path: &std::path::Path) -> Vec<String> {
    let b = std::fs::read(path).expect("the model reads");
    let n = u32::from_le_bytes(b[12..16].try_into().unwrap()) as usize;
    let j: serde_json::Value = serde_json::from_slice(&b[20..20 + n]).expect("its JSON parses");
    j["nodes"].as_array().map_or(Vec::new(), |a| a.iter().filter_map(|n| n["name"].as_str().map(String::from)).collect())
}

#[test]
fn no_model_but_the_rats_hulls_names_a_moving_part() {
    let dir = root().join("assets/models");
    let mut seen = 0;
    let mut wrong = Vec::new();
    for f in std::fs::read_dir(&dir).expect("assets/models lists").flatten().map(|e| e.path()) {
        if f.extension().is_none_or(|x| x != "glb") {
            continue;
        }
        let rel = format!("models/{}", f.file_name().unwrap().to_string_lossy());
        if HULLS.contains(&rel.as_str()) {
            continue;
        }
        seen += 1;
        wrong.extend(node_names(&f).into_iter().filter(|n| is_moving(n)).map(|n| format!("{rel}: {n}")));
    }
    assert!(seen > 50, "only {seen} models looked at");
    assert!(wrong.is_empty(), "models other than the Rats' hulls with moving parts (they would be built otherwise): {wrong:?}");
}

#[test]
fn each_moving_part_of_the_rats_hulls_stands_on_the_part_it_rides_on() {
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
        HULLS.iter().map(|p| (p.to_string(), server.load(p.to_string()))).collect()
    };
    app.world_mut().resource_mut::<VehicleModels>().asked.extend(handles);
    let start = Instant::now();
    while app.world().resource::<VehicleModels>().built.len() < HULLS.len() {
        assert!(app.world().resource::<VehicleModels>().failed.is_empty(), "a hull failed to read");
        assert!(start.elapsed() < LOAD_LIMIT, "the hulls not read in {LOAD_LIMIT:?}");
        app.update();
        std::thread::sleep(Duration::from_millis(1));
    }
    for path in HULLS {
        let turret = app
            .world_mut()
            .run_system_once(move |mut commands: Commands, models: Res<VehicleModels>| {
                let mat = models.material.clone().expect("the vehicles' material");
                let root = commands.spawn((Transform::IDENTITY, Visibility::default())).id();
                spawn_unit(&mut commands, root, &models.built[path], &mat, ()).0
            })
            .expect("the hull spawns");
        app.update();
        let world = app.world_mut();
        let mut q = world.query::<(Entity, &MovingPart, &ChildOf)>();
        let parts: Vec<(Entity, String, Entity)> = q.iter(world).map(|(e, m, c)| (e, m.name.clone(), c.parent())).collect();
        let by_name = |n: &str| parts.iter().find(|(_, m, _)| m == n).cloned().unwrap_or_else(|| panic!("{path}: no {n}"));
        let count = |prefix: &str| parts.iter().filter(|(_, m, _)| m.starts_with(prefix)).count();
        match path {
            "models/ratti_mech.glb" => {
                for s in ["L", "R"] {
                    assert_eq!(by_name(&format!("LEG.{s}.FOOT")).2, by_name(&format!("LEG.{s}.SHIN")).0, "{s} foot on its shin");
                    assert_eq!(by_name(&format!("LEG.{s}.SHIN")).2, by_name(&format!("LEG.{s}.THIGH")).0, "{s} shin on its thigh");
                    assert_eq!(by_name(&format!("LEG.{s}.THIGH")).2, by_name("PELVIS").0, "{s} thigh on the pelvis");
                    assert_eq!(by_name(&format!("ARM.{s}")).2, turret, "{s} arm on the torso");
                    assert_eq!(by_name(&format!("GUN.{s}")).2, by_name(&format!("ARM.{s}")).0, "{s} gun on its arm");
                }
                assert_eq!(app.world().get::<ChildOf>(turret).map(ChildOf::parent), Some(by_name("PELVIS").0), "the torso rides on the pelvis");
            }
            "models/ratti_hovertank.glb" => assert_eq!(count("PLATE."), 10, "five plates a side"),
            "models/ratti_carro_modulare.glb" => {
                assert_eq!(by_name("ARM.0").2, turret, "the arm's turntable on the turret");
                assert_eq!(by_name("ARM.grip").2, by_name("ARM.3").0, "the grip on the gripper");
                assert_eq!((count("WHEEL."), count("RAMP")), (8, 1), "eight wheels and the ramp");
                assert_eq!(count("WEAPON."), 3, "the three weapons drawn");
            }
            _ => {
                assert_eq!(count("ROTOR."), 4, "four rotors");
                assert_eq!(count("CAMERA"), 1, "the camera");
            }
        }
        let world = app.world_mut();
        let all: Vec<Entity> = world.query_filtered::<Entity, With<MovingPart>>().iter(world).collect();
        for e in all {
            if let Ok(em) = world.get_entity_mut(e) {
                em.despawn();
            }
        }
    }
}
