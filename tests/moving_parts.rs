//! The Desert Rats' hulls' moving parts (src/presentation/vehicle_model.rs `is_moving`; design/ratti-nuove-unita.md
//! §5; the coordinator 2026-12-24: «restano parti proprie solo per i modelli che li hanno ... Gli altri mezzi devono
//! restare identici, con un test»): no other model names a node as a moving part, so every other vehicle is read and
//! built as before; on the four Rats' hulls each moving part stands on a frame of its own, on the part it rides on.
//! The mech as the player's hull: its torso on its pelvis, its main gun on its left arm, each arm its own weapon, its legs
//! walking. The modular tank, the player's or the Rats', with a weapon on its mount: the sheet's gun in firing position
//! hidden under it, its two reserves on their racks kept.
//! Our weapons' effects start only from our tank's own effect points, never from a Rats hull's in the field.

use std::{
    path::PathBuf,
    time::{Duration, Instant},
};

use bevy::{
    asset::AssetPlugin, ecs::system::RunSystemOnce, gltf::GltfPlugin, mesh::MeshPlugin, prelude::*, world_serialization::WorldSerializationPlugin,
};
use rustline::horde::view::{VehGun, VehTurret, hide_sheet_guns};
use rustline::systems::{heavy::Heavy, loadout::Loadout, mech::MechArms};
use rustline::presentation::{
    mech_walk::{MechGaits, MechWalker, WalkCost, walk_new_mechs},
    tank_view::{BarrelModel, BarrelRest, GunModel, TankModel, TurretModel},
    vehicle_model::{FxNode, MovingPart, RaisedArm, TankRig, VehicleModels, build_vehicle_models, fit_tank_model, is_moving, mount_weapon, raise_arms, spawn_unit, track_fx_nodes, weapon_model},
};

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

/// An app that reads the vehicles' models `paths` (glTF, meshes, no window), once they are read.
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
        assert!(app.world().resource::<VehicleModels>().failed.is_empty(), "a hull failed to read");
        assert!(start.elapsed() < LOAD_LIMIT, "the hulls not read in {LOAD_LIMIT:?}");
        app.update();
        std::thread::sleep(Duration::from_millis(1));
    }
    app
}

#[test]
fn each_moving_part_of_the_rats_hulls_stands_on_the_part_it_rides_on() {
    let mut app = read(&HULLS);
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
                    assert_eq!(by_name(&format!("LEG.{s}.FOOT")).2, by_name(&format!("LEG.{s}.META")).0, "{s} foot on its metatarsus");
                    assert_eq!(by_name(&format!("LEG.{s}.META")).2, by_name(&format!("LEG.{s}.SHIN")).0, "{s} metatarsus on its shin");
                    assert_eq!(by_name(&format!("LEG.{s}.SHIN")).2, by_name(&format!("LEG.{s}.THIGH")).0, "{s} shin on its thigh");
                    for k in ["F", "O", "I", "B"] {
                        assert_eq!(by_name(&format!("LEG.{s}.TOE.{k}.1")).2, by_name(&format!("LEG.{s}.FOOT")).0, "{s} toe {k} on its foot");
                        assert_eq!(by_name(&format!("LEG.{s}.TOE.{k}.2")).2, by_name(&format!("LEG.{s}.TOE.{k}.1")).0, "{s} toe {k}'s claw on its toe");
                    }
                    assert_eq!(by_name(&format!("LEG.{s}.THIGH")).2, by_name("PELVIS").0, "{s} thigh on the pelvis");
                    if s == "R" {
            assert_eq!(by_name("ARM.R").2, turret, "the right arm on the torso");
        }
                    assert_eq!(by_name(&format!("GUN.{s}")).2, by_name(&format!("ARM.{s}")).0, "{s} gun on its arm");
                }
                assert_eq!(app.world().get::<ChildOf>(turret).map(ChildOf::parent), Some(by_name("PELVIS").0), "the torso rides on the pelvis");
                assert_eq!((by_name("JET.1").2, by_name("JET.2").2), (turret, turret), "the torso's two jets on the torso");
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

#[test]
fn the_mech_as_the_players_hull_has_its_torso_on_its_pelvis_its_gun_on_its_left_arm_and_walks() {
    let mut cfg = rustline::config::GameConfig::load(&root().join("config/game.toml")).expect("the values file");
    let gun_path = weapon_model(&cfg.tank_model, "c75").expect("the 75 mm's model").clone();
    let mut app = read(&["models/ratti_mech.glb", gun_path.as_str()]);
    cfg.tank_model.model = "models/ratti_mech.glb".into();
    cfg.tank_model.model_scale = 1.0;
    app.insert_resource(cfg);
    app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(1.0 / 60.0)));
    let world = app.world_mut();
    let barrel = world.spawn((BarrelModel, BarrelRest(0.0), Transform::default())).id();
    let gun = world.spawn((GunModel, Transform::default())).add_child(barrel).id();
    let turret = world.spawn((TurretModel, Transform::default())).add_child(gun).id();
    let tank = world.spawn((TankModel, Transform::default(), Visibility::default())).add_child(turret).id();
    world.run_system_once(fit_tank_model).expect("the mech fits");
    app.update();
    let world = app.world_mut();
    let mut q = world.query::<(Entity, &MovingPart, &ChildOf)>();
    let parts: Vec<(Entity, String, Entity)> = q.iter(world).map(|(e, m, c)| (e, m.name.clone(), c.parent())).collect();
    let by_name = |n: &str| parts.iter().find(|(_, m, _)| m == n).cloned().unwrap_or_else(|| panic!("no {n}"));
    for s in ["L", "R"] {
        assert_eq!(by_name(&format!("LEG.{s}.FOOT")).2, by_name(&format!("LEG.{s}.META")).0, "{s} foot on its metatarsus");
        assert_eq!(by_name(&format!("LEG.{s}.THIGH")).2, by_name("PELVIS").0, "{s} thigh on the pelvis");
        if s == "R" {
            assert_eq!(by_name("ARM.R").2, turret, "the right arm on the torso");
        }
    }
    assert_eq!(app.world().get::<ChildOf>(turret).map(ChildOf::parent), Some(by_name("PELVIS").0), "the torso rides on the pelvis");
    // the left arm (the tank's main gun, design/ratti-nuove-unita.md 1.1) raises with the gun: the gun's pivot at its
    // shoulder, the arm on it, the gun's frame on its hand; the right arm follows the pivot
    assert_eq!(app.world().get::<ChildOf>(gun).map(ChildOf::parent), Some(turret), "the main gun's pivot on the torso");
    assert_eq!(by_name("ARM.L").2, gun, "the left arm on the gun's pivot");
    assert_eq!(app.world().get::<ChildOf>(barrel).map(ChildOf::parent), Some(by_name("ARM.L").0), "the main gun on the left arm");
    assert!(app.world().get::<RaisedArm>(by_name("ARM.R").0).is_some(), "the right arm follows the elevation");
    assert!(app.world().get::<MechWalker>(tank).is_some(), "the mech walks");
    // raised 10 degrees: both arms turn up by it, round their shoulders
    app.world_mut().get_mut::<Transform>(gun).unwrap().rotation = Quat::from_rotation_x(-10f32.to_radians());
    app.world_mut().run_system_once(raise_arms).expect("the arms follow");
    let arm_r = app.world().get::<Transform>(by_name("ARM.R").0).unwrap().rotation;
    assert!((arm_r.angle_between(Quat::IDENTITY).to_degrees() - 10.0).abs() < 0.1, "the right arm raised {:.1} degrees", arm_r.angle_between(Quat::IDENTITY).to_degrees());
    let hand = |w: &mut World, n: &str| {
        let e = parts.iter().find(|(_, m, _)| m == n).unwrap().0;
        w.run_system_once(move |q: Query<&GlobalTransform>| q.get(e).unwrap().translation()).unwrap()
    };
    app.update();
    let (r, l) = (hand(app.world_mut(), "GUN.R"), app.world_mut().run_system_once(move |q: Query<&GlobalTransform>| q.get(barrel).unwrap().translation()).unwrap());
    assert!((l.y - r.y).abs() < 0.01 && (l.z - r.z).abs() < 0.01 && (l.x + r.x).abs() < 0.01, "the hands raised apart: {l} {r}");
    // the 75 mm on both arms (the right arm's its own pick, MechArms::weapon), the right mirrored (what sticks out of
    // a weapon goes outwards on both arms: the HULL's `weapon_mirror`), the arms' own guns hidden, a muzzle on each
    app.insert_resource(arms_with("c75"));
    app.world_mut().run_system_once(mount_weapon).expect("the weapon mounts");
    app.update();
    let rig_weapon = app.world_mut().query::<&TankRig>().single(app.world()).unwrap().weapon.clone();
    let (id, drawn) = rig_weapon.expect("a weapon mounted");
    assert_eq!(id, "c75");
    let on = |w: &World, f: Entity| drawn.iter().filter(|e| w.get::<ChildOf>(**e).map(ChildOf::parent) == Some(f)).count();
    assert!(on(app.world(), barrel) >= 1, "no weapon on the left arm");
    assert!(on(app.world(), by_name("GUN.R").0) >= 1, "no weapon on the right arm");
    let gun_r = by_name("GUN.R").0;
    let mirrored = |f: Entity| -> Vec<bool> { drawn.iter().filter(|e| app.world().get::<ChildOf>(**e).map(ChildOf::parent) == Some(f)).map(|e| app.world().get::<Transform>(*e).unwrap().scale.x < 0.0).collect() };
    assert!(mirrored(gun_r).iter().all(|m| *m), "the right weapon is not mirrored");
    assert!(mirrored(barrel).iter().all(|m| !*m), "the left weapon is mirrored");
    for n in ["WEAPON.L", "WEAPON.R"] {
        assert_eq!(app.world().get::<Visibility>(by_name(n).0), Some(&Visibility::Hidden), "{n} still drawn under the weapon");
    }
    let muzzles: Vec<String> = app.world_mut().query::<&FxNode>().iter(app.world()).map(|f| f.0.clone()).collect();
    assert!(muzzles.iter().any(|m| m.ends_with(".R")) && muzzles.iter().any(|m| !m.ends_with(".R")), "the muzzles: {muzzles:?}");
    // it walks: a second forward at a walk, and its thighs swing off their rest
    app.insert_resource(MechGaits::shipped()).init_resource::<WalkCost>().add_systems(Update, walk_new_mechs);
    let thigh = by_name("LEG.L.THIGH").0;
    let rest = app.world().get::<MovingPart>(thigh).unwrap().rest.rotation;
    let mut most = 0.0f32;
    for k in 0..60 {
        app.world_mut().get_mut::<Transform>(tank).unwrap().translation.z = 1.5 * k as f32 / 60.0;
        app.update();
        most = most.max(app.world().get::<Transform>(thigh).unwrap().rotation.angle_between(rest).to_degrees());
    }
    assert!(most > 5.0, "the left thigh swings only {most:.1} degrees walking");
    // put down somewhere else at once (a new map, the viewer's next walk), it stands there: no step aimed at the
    // speed of the jump
    let mut worst = 0.0f32;
    for k in 0..30 {
        app.world_mut().get_mut::<Transform>(tank).unwrap().translation = Vec3::new(40.0, 0.0, -25.0);
        app.update();
        if k > 0 {
            worst = worst.max(app.world().get::<Transform>(thigh).unwrap().rotation.angle_between(rest).to_degrees());
        }
    }
    assert!(worst < 20.0, "put down elsewhere, the left thigh turns {worst:.1} degrees standing");
}

/// The mech's arms with `w` picked for the right one.
fn arms_with(w: &str) -> MechArms {
    let mut a = MechArms::default();
    a.weapon = Some(w.into());
    a
}

/// The mech's two arms each draw their own weapon (the coordinator 2026-12-24: «il braccio destro deve mostrare la sua
/// arma, non quella principale»): the railgun on the left, the gat40 on the right, each arm's meshes and effect points
/// its own weapon's; the arms swapped, the other way round; no second weapon picked, the right arm's own gun shows.
#[test]
fn each_arm_of_the_mech_draws_its_own_weapon_and_swaps_with_the_other() {
    // Arrange: the mech fitted as the player's hull, with the two weapons' models read
    let mut cfg = rustline::config::GameConfig::load(&root().join("config/game.toml")).expect("the values file");
    let (rail, gat) = (weapon_model(&cfg.tank_model, "railgun").expect("railgun").clone(), weapon_model(&cfg.tank_model, "gat40").expect("gat40").clone());
    let mut app = read(&["models/ratti_mech.glb", rail.as_str(), gat.as_str()]);
    cfg.tank_model.model = "models/ratti_mech.glb".into();
    cfg.tank_model.model_scale = 1.0;
    app.insert_resource(cfg);
    let world = app.world_mut();
    let barrel = world.spawn((BarrelModel, BarrelRest(0.0), Transform::default())).id();
    let gun = world.spawn((GunModel, Transform::default())).add_child(barrel).id();
    let turret = world.spawn((TurretModel, Transform::default())).add_child(gun).id();
    world.spawn((TankModel, Transform::default(), Visibility::default())).add_child(turret);
    world.run_system_once(fit_tank_model).expect("the mech fits");
    app.update();
    let frame = |app: &mut App, n: &str| app.world_mut().query::<&TankRig>().single(app.world()).unwrap().frames[n];
    let gun_r = frame(&mut app, "GUN.R");
    let weapon_r = frame(&mut app, "WEAPON.R");
    // the meshes drawn under a frame, and a weapon model's own (its MANT and GUN)
    let meshes_on = |app: &mut App, f: Entity| -> Vec<AssetId<Mesh>> {
        let drawn = app.world_mut().query::<&TankRig>().single(app.world()).unwrap().weapon.clone().unwrap().1;
        drawn.iter().filter(|e| app.world().get::<ChildOf>(**e).map(ChildOf::parent) == Some(f)).filter_map(|e| app.world().get::<Mesh3d>(*e)).map(|m| m.0.id()).collect()
    };
    let own = |app: &App, path: &str| -> Vec<AssetId<Mesh>> {
        let p = &app.world().resource::<VehicleModels>().built[path];
        ["MANT", "GUN"].iter().filter_map(|n| p.parts.get(*n).and_then(|x| x.mesh.as_ref()).map(|m| m.id())).collect()
    };
    let right_fx = |app: &mut App| -> Vec<String> {
        let mut v: Vec<String> = app.world_mut().query::<&FxNode>().iter(app.world()).map(|f| f.0.clone()).filter(|n| n.ends_with(".R")).collect();
        v.sort();
        v
    };
    let fx_of = |app: &App, path: &str| -> Vec<String> {
        let mut v: Vec<String> = app.world().resource::<VehicleModels>().built[path].fx.iter().map(|(n, _, _)| format!("{n}.R")).collect();
        v.sort();
        v
    };
    for (left, right, lp, rp) in [("railgun", "gat40", &rail, &gat), ("gat40", "railgun", &gat, &rail)] {
        // Act: the loadout's main weapon on the left arm, its second on the right
        app.insert_resource(Loadout::new(left));
        app.insert_resource(arms_with(right));
        app.world_mut().run_system_once(mount_weapon).expect("the weapons mount");
        app.update();
        // Assert
        let (on_left, on_right) = (meshes_on(&mut app, barrel), meshes_on(&mut app, gun_r));
        assert!(!on_right.is_empty(), "{right}: nothing on the right arm");
        let (lo, ro) = (own(&app, lp), own(&app, rp));
        assert!(on_right.iter().all(|m| ro.contains(m)), "{left} left, {right} right: the right arm draws another weapon");
        assert!(on_right.iter().all(|m| !lo.contains(m)), "{left} left, {right} right: the right arm draws the left's {left}");
        assert!(on_left.iter().all(|m| lo.contains(m)) && !on_left.is_empty(), "{left} left: the left arm draws another weapon");
        assert_eq!(right_fx(&mut app), fx_of(&app, rp), "{right} right: its effect points are not the right arm's");
        assert_eq!(app.world().get::<Visibility>(weapon_r), Some(&Visibility::Hidden), "the right arm's own gun under the {right}");
    }
    // Act: no second weapon picked
    app.insert_resource(MechArms::default());
    app.world_mut().run_system_once(mount_weapon).expect("the weapon mounts");
    app.update();
    // Assert
    assert!(meshes_on(&mut app, gun_r).is_empty(), "a weapon drawn on the right arm with none picked");
    assert_ne!(app.world().get::<Visibility>(weapon_r), Some(&Visibility::Hidden), "the right arm's own gun hidden with none picked");
}

/// The drawn sheet weapons' frames (`WEAPON.*`) and whether each is hidden, by name, sorted.
fn sheet_weapons(app: &mut App) -> Vec<(String, bool)> {
    let world = app.world_mut();
    let mut q = world.query::<(&MovingPart, Option<&Visibility>)>();
    let mut v: Vec<(String, bool)> = q.iter(world).filter(|(m, _)| m.name.starts_with("WEAPON.")).map(|(m, vis)| (m.name.clone(), vis == Some(&Visibility::Hidden))).collect();
    v.sort();
    v
}

#[test]
fn the_modular_tank_as_the_players_hull_hides_its_sheet_gun_under_the_mounted_weapon_and_keeps_its_reserves() {
    // Arrange: the modular tank as the player's hull, the 75 mm in the loadout
    let mut cfg = rustline::config::GameConfig::load(&root().join("config/game.toml")).expect("the values file");
    let gun_path = weapon_model(&cfg.tank_model, "c75").expect("the 75 mm's model").clone();
    let mut app = read(&["models/ratti_carro_modulare.glb", gun_path.as_str()]);
    cfg.tank_model.model = "models/ratti_carro_modulare.glb".into();
    cfg.tank_model.model_scale = 1.0;
    app.insert_resource(cfg);
    let world = app.world_mut();
    let barrel = world.spawn((BarrelModel, BarrelRest(0.0), Transform::default())).id();
    let gun = world.spawn((GunModel, Transform::default())).add_child(barrel).id();
    let turret = world.spawn((TurretModel, Transform::default())).add_child(gun).id();
    world.spawn((TankModel, Transform::default(), Visibility::default())).add_child(turret);
    world.run_system_once(fit_tank_model).expect("the modular tank fits");
    app.update();
    // Act
    app.world_mut().run_system_once(mount_weapon).expect("the weapon mounts");
    app.update();
    // Assert
    let rig_weapon = app.world_mut().query::<&TankRig>().single(app.world()).unwrap().weapon.clone();
    assert_eq!(rig_weapon.map(|(id, _)| id).as_deref(), Some("c75"), "the 75 mm on the mount");
    let expect = |n: &str, hidden: bool| (n.to_string(), hidden);
    assert_eq!(sheet_weapons(&mut app), [expect("WEAPON.1", true), expect("WEAPON.2", false), expect("WEAPON.3", false)], "the sheet's gun hidden, the reserves kept");
}

#[test]
fn the_rats_modular_tank_with_a_weapon_on_its_mount_hides_the_sheets_gun_and_without_one_keeps_it() {
    // Arrange: two Rats' modular tanks drawn as the Horde draws them (horde::view::sync), the first with a weapon on
    // its mount, the second without (its weapon's model unread)
    let mut app = read(&["models/ratti_carro_modulare.glb"]);
    app.add_systems(Update, hide_sheet_guns);
    for (id, armed) in [(7u32, true), (8, false)] {
        app.world_mut()
            .run_system_once(move |mut commands: Commands, models: Res<VehicleModels>| {
                let mat = models.material.clone().expect("the vehicles' material");
                let root = commands.spawn((Transform::IDENTITY, Visibility::default())).id();
                let (turret, _) = spawn_unit(&mut commands, root, &models.built["models/ratti_carro_modulare.glb"], &mat, ());
                commands.entity(turret).insert(VehTurret(id));
                if armed {
                    let g = commands.spawn((Transform::IDENTITY, Visibility::default(), VehGun(id, "c75".into()))).id();
                    commands.entity(turret).add_child(g);
                }
            })
            .expect("the hull spawns");
    }
    // Act
    app.update();
    app.update();
    // Assert: on each hull, by its turret's id
    let world = app.world_mut();
    let mut q = world.query::<(Entity, &MovingPart, Option<&Visibility>)>();
    let frames: Vec<(Entity, String, bool)> = q.iter(world).filter(|(_, m, _)| m.name.starts_with("WEAPON.")).map(|(e, m, v)| (e, m.name.clone(), v == Some(&Visibility::Hidden))).collect();
    let owner = |w: &mut World, e: Entity| w.run_system_once(move |up: Query<&ChildOf>, t: Query<&VehTurret>| up.iter_ancestors(e).find_map(|a| t.get(a).ok()).map(|t| t.0)).unwrap();
    let mut seen: Vec<(u32, String, bool)> = frames.iter().map(|(e, n, h)| (owner(app.world_mut(), *e).expect("a sheet weapon under a turret"), n.clone(), *h)).collect();
    seen.sort();
    let row = |id: u32, n: &str, hidden: bool| (id, n.to_string(), hidden);
    assert_eq!(
        seen,
        [row(7, "WEAPON.1", true), row(7, "WEAPON.2", false), row(7, "WEAPON.3", false), row(8, "WEAPON.1", false), row(8, "WEAPON.2", false), row(8, "WEAPON.3", false)],
        "armed: the sheet's gun hidden, the reserves kept; unarmed: all kept"
    );
}

/// Our weapons' effects start only from our tank's own effect points (vehicle_model::track_fx_nodes; Armi,
/// 2026-12-24: a shot of ours must never leave from the barrel of one of their hulls): the mech as our hull with the
/// 75 mm on both arms, a Rats modular tank in the field with the same 75 mm on its mount and an effect point on it,
/// and our FxPoints hold the two arms' muzzles, the right one's (`.R`) too, and none of the Rats'. The Rats' mount
/// draws no effect point of its own today (horde::view::mount_gun): the one here stands for one it would draw.
#[test]
fn our_weapon_effects_take_only_our_tanks_effect_points_never_a_rats_hulls_in_the_field() {
    // Arrange: the mech as our hull, the 75 mm on both arms
    let mut cfg = rustline::config::GameConfig::load(&root().join("config/game.toml")).expect("the values file");
    let gun_path = weapon_model(&cfg.tank_model, "c75").expect("the 75 mm's model").clone();
    let mut app = read(&["models/ratti_mech.glb", "models/ratti_carro_modulare.glb", gun_path.as_str()]);
    cfg.tank_model.model = "models/ratti_mech.glb".into();
    cfg.tank_model.model_scale = 1.0;
    app.insert_resource(cfg);
    app.init_resource::<Heavy>();
    app.insert_resource(arms_with("c75"));
    let world = app.world_mut();
    let barrel = world.spawn((BarrelModel, BarrelRest(0.0), Transform::default())).id();
    let gun = world.spawn((GunModel, Transform::default())).add_child(barrel).id();
    let turret = world.spawn((TurretModel, Transform::default())).add_child(gun).id();
    let tank = world.spawn((TankModel, Transform::default(), Visibility::default())).add_child(turret).id();
    world.run_system_once(fit_tank_model).expect("the mech fits");
    app.update();
    app.world_mut().run_system_once(mount_weapon).expect("the weapons mount");
    app.update();
    // a Rats modular tank 60 m off, the 75 mm on its mount, an effect point on its gun
    const OFF: Vec3 = Vec3::new(60.0, 0.0, 0.0);
    app.world_mut()
        .run_system_once(|mut commands: Commands, models: Res<VehicleModels>| {
            let mat = models.material.clone().expect("the vehicles' material");
            let root = commands.spawn((Transform::from_translation(OFF), Visibility::default())).id();
            let (turret, _) = spawn_unit(&mut commands, root, &models.built["models/ratti_carro_modulare.glb"], &mat, ());
            commands.entity(turret).insert(VehTurret(9));
            let g = commands.spawn((Transform::IDENTITY, Visibility::default(), VehGun(9, "c75".into()))).id();
            let muzzle = commands.spawn((Transform::from_xyz(0.0, 0.5, 3.0), Visibility::default(), FxNode("FX.muzzle".into()))).id();
            commands.entity(g).add_child(muzzle);
            commands.entity(turret).add_child(g);
        })
        .expect("the Rats hull spawns");
    app.update();
    // Act
    app.world_mut().run_system_once(track_fx_nodes).expect("the effect points are read");
    // Assert
    let ours = app
        .world_mut()
        .run_system_once(move |q: Query<Entity, With<FxNode>>, up: Query<&ChildOf>| q.iter().filter(|e| up.iter_ancestors(*e).any(|a| a == tank)).count())
        .unwrap();
    let pts = app.world().resource::<Heavy>().fx_points.at.clone();
    let names: Vec<&str> = pts.iter().map(|p| p.0.as_str()).collect();
    assert!(names.iter().any(|n| n.ends_with(".R")) && names.iter().any(|n| !n.ends_with(".R")), "both arms' muzzles: {names:?}");
    let far: Vec<String> = pts.iter().filter(|p| p.1.distance(OFF) < p.1.length()).map(|p| format!("{} at {}", p.0, p.1)).collect();
    assert!(far.is_empty(), "our effects would start from the Rats hull: {far:?}");
    assert_eq!(pts.len(), ours, "our FxPoints are not our tank's own effect points: {names:?}");
}
