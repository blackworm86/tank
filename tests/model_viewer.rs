//! The model viewer (src/presentation/visore.rs; the coordinator 2026-12-21: «una prova automatica che il visore
//! carichi ogni modello del catalogo senza errori»): its list holds every model the values file names, each faction's
//! stand-ins among them, and every model of it is read from its real `.glb` and put on the stand by the viewer's own
//! systems, in a window-less app: a vehicle put together with its parts, a figure with his clips, each with triangles
//! drawn.

use std::{
    collections::HashSet,
    path::PathBuf,
    time::{Duration, Instant},
};

use bevy::{
    animation::AnimationPlugin, asset::AssetPlugin, gltf::GltfPlugin, mesh::MeshPlugin, prelude::*, time::TimeUpdateStrategy,
    world_serialization::WorldSerializationPlugin,
};
use rustline::{
    config::GameConfig,
    presentation::visore::{Entry, Kind, ShowState, Visore, VisoreCorePlugin, catalogue, faction_wear},
};

const FRAME_S: f32 = 1.0 / 60.0;
/// How long, in real time, the whole list may take to be read from disk and shown, one model after the other.
const LOAD_LIMIT: Duration = Duration::from_secs(300);

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn shipped() -> (GameConfig, Vec<Entry>) {
    let cfg = GameConfig::load(&root().join("config/game.toml")).expect("config/game.toml loads");
    let text = std::fs::read_to_string(root().join(&cfg.data.dir).join("base/factions.toml")).expect("data/base/factions.toml reads");
    let list = catalogue(&cfg, &faction_wear(&text, &cfg.soldier_model.faction_mats));
    (cfg, list)
}

#[test]
fn the_list_holds_every_model_of_the_values_file() {
    let (cfg, list) = shipped();
    let paths: HashSet<&str> = list.iter().map(|e| e.path.as_str()).collect();
    let m = &cfg.tank_model;
    let named = cfg
        .soldier_model
        .models
        .values()
        .chain(m.models.values())
        .chain(m.units.values())
        .chain(m.riders.values())
        .chain(m.structures.values())
        .chain(m.banners.values())
        .chain(m.merchants.values())
        .chain(cfg.soldier_model.merchants.values())
        .chain(cfg.soldier_model.faction_men.values().flat_map(|m| m.values()))
        .chain(m.faction_vehicles.values().flat_map(|m| m.values()))
        .chain(m.faction_things.values().flat_map(|m| m.values()))
        .chain(m.weapon_models.values())
        .chain(m.projectile_models.values())
        .chain(cfg.infantry.ride.model.values())
        .chain(std::iter::once(&m.model));
    let missing: Vec<&String> = named.filter(|p| !paths.contains(p.as_str())).collect();
    assert!(missing.is_empty(), "models of the values file missing from the viewer: {missing:?}");
    for group in ["Nostri / soldati", "Nostri / mezzi", "Orda / predoni", "Orda / mezzi", "Orda / strutture"] {
        assert!(list.iter().any(|e| e.group == group), "the viewer has no «{group}»");
    }
    // every faction of data/ with each role of its militia, dressed as the faction dresses
    let text = std::fs::read_to_string(root().join(&cfg.data.dir).join("base/factions.toml")).expect("factions.toml");
    for f in faction_wear(&text, &cfg.soldier_model.faction_mats) {
        let men: Vec<&Entry> = list.iter().filter(|e| e.group == format!("Fazioni / {}", f.id)).collect();
        assert_eq!(men.len(), f.roles.len(), "the faction {}'s roles {:?} in the viewer: {men:?}", f.id, f.roles);
        assert!(men.iter().all(|e| e.wear == f.wear), "the faction {}'s stand-ins not in its clothes", f.id);
    }
}

/// The Desert Rats' four new hulls (design/ratti-nuove-unita.md 1.1-1.3, 3; the coordinator 2026-12-24: «il direttore
/// deve poter vedere i quattro mezzi nel VISORE»), whole and wrecked, stand in the viewer as vehicles under «Fazioni /
/// ratti / mezzi». The three hulls are ours to drive too (the director, 2026-12-24: «includi subito i ratti»): the
/// hull picked draws its model and leaves its wreck; the drone is not met in play yet, and the rover stays the Rats'
/// vehicle.
#[test]
fn the_rats_new_hulls_are_in_the_viewer_and_the_three_hulls_in_play() {
    let (cfg, list) = shipped();
    let hulls = ["mech", "hovertank", "carro_modulare", "drone"];
    for h in hulls {
        for k in [h.to_string(), format!("{h}_distrutto")] {
            let path = format!("models/ratti_{k}.glb");
            // (the three hulls stand among our vehicles too, as the hulls we drive)
            let e = list.iter().find(|e| e.path == path && e.group.starts_with("Fazioni")).unwrap_or_else(|| panic!("{path} not in the viewer"));
            assert_eq!((e.group.as_str(), e.kind), ("Fazioni / ratti / mezzi", Kind::Vehicle), "{path} in the viewer: {e:?}");
        }
    }
    let m = &cfg.tank_model;
    let play = m.models.values().chain(m.units.values()).chain(m.riders.values()).chain(m.merchants.values()).chain(cfg.infantry.ride.model.values()).chain(std::iter::once(&m.model));
    let met: Vec<&String> = play.filter(|p| p.contains("ratti_drone")).collect();
    assert!(met.is_empty(), "play names the Rats' drone: {met:?}");
    for h in ["mech", "hovertank", "carro_modulare"] {
        assert_eq!(m.models.get(h), Some(&format!("models/ratti_{h}.glb")), "{h}: the hull picked draws it");
        assert_eq!(m.wrecks.get(h), Some(&format!("models/ratti_{h}_distrutto.glb")), "{h}: its wreck");
    }
    assert!(m.faction_vehicles["ratti"].get("rover").is_some_and(|p| p == "models/ratti_rover.glb"), "the rover stays");
}

#[test]
fn every_model_of_the_list_is_shown() {
    let (cfg, list) = shipped();
    let n = list.len();
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        AssetPlugin { file_path: root().join("assets").to_string_lossy().into_owned(), ..default() },
        TransformPlugin,
        WorldSerializationPlugin,
        MeshPlugin,
        GltfPlugin::default(),
        AnimationPlugin,
    ));
    app.init_asset::<StandardMaterial>().init_asset::<Image>();
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(FRAME_S)));
    app.insert_resource(cfg).insert_resource(Visore::new(list));
    app.add_plugins(VisoreCorePlugin);
    app.finish();
    app.cleanup();
    let start = Instant::now();
    let mut failed: Vec<String> = Vec::new();
    for i in 0..n {
        app.world_mut().resource_mut::<Visore>().index = i;
        loop {
            app.update();
            let v = app.world().resource::<Visore>();
            let e = &v.list[i];
            let label = format!("{} {} ({})", e.group, e.key, e.path);
            match v.shown.as_ref().filter(|s| s.index == i).map(|s| (&s.state, s.tris, s.clips.len(), s.player.is_some())) {
                Some((ShowState::Ready, tris, _, _)) if tris == 0 => {
                    // the triangles are counted the frame after it stands: one more look, then it has none
                    app.update();
                    let s = app.world().resource::<Visore>().shown.as_ref().map_or(0, |s| s.tris);
                    if s == 0 {
                        failed.push(format!("{label}: no triangles drawn"));
                    }
                    break;
                }
                Some((ShowState::Ready, _, clips, player)) => {
                    if e.kind == Kind::Figure && player && clips == 0 {
                        failed.push(format!("{label}: a figure without clips"));
                    }
                    break;
                }
                Some((ShowState::Failed(why), ..)) => {
                    failed.push(format!("{label}: {why}"));
                    break;
                }
                _ => {}
            }
            assert!(start.elapsed() < LOAD_LIMIT, "the viewer did not show {label} in {LOAD_LIMIT:?}");
            std::thread::sleep(Duration::from_millis(1));
        }
    }
    assert!(failed.is_empty(), "{} of {n} models not shown:\n{}", failed.len(), failed.join("\n"));
}
