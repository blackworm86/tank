//! The Desert Rats' hulls the player drives are drawn in the player's colours (the director, 2026-12-24: «assicurati
//! che i nuovi scafi dei Ratti, se sono usati dal giocatore, abbiano i colori del giocatore, non dei ratti!»;
//! design/ratti-nuove-unita.md §1): one model per hull, read twice, by whose it is.

use std::{
    path::PathBuf,
    time::{Duration, Instant},
};

use bevy::{asset::AssetPlugin, gltf::GltfPlugin, mesh::MeshPlugin, prelude::*, world_serialization::WorldSerializationPlugin};
use rustline::presentation::vehicle_model::{VehicleModels, VehicleParts, build_vehicle_models};

const LOAD_LIMIT: Duration = Duration::from_secs(60);

/// The Rats' hulls the player may pick and their wrecks (config/game.toml tank_model.models, wrecks).
const RATS_HULLS: [&str; 6] = [
    "models/ratti_mech.glb",
    "models/ratti_hovertank.glb",
    "models/ratti_carro_modulare.glb",
    "models/ratti_mech_distrutto.glb",
    "models/ratti_hovertank_distrutto.glb",
    "models/ratti_carro_modulare_distrutto.glb",
];
/// One of the player's own hulls, made in the player's colours from the start.
const OURS: &str = "models/scafo_leggero.glb";

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

/// A palette colour (tools/asset-pipeline/modelli/palette.toml) as the linear colour on a model's vertices.
fn palette(key: &str) -> [f32; 3] {
    let text = std::fs::read_to_string(root().join("tools/asset-pipeline/modelli/palette.toml")).expect("the palette reads");
    let t: toml::Table = text.parse().expect("the palette parses");
    let hex = t["colore"][key]["hex"].as_str().unwrap_or_else(|| panic!("{key}: no hex"));
    let v = u32::from_str_radix(hex.trim_start_matches('#'), 16).expect("a hex colour");
    let c = Color::srgb_u8((v >> 16) as u8, (v >> 8) as u8, v as u8).to_linear();
    [c.red, c.green, c.blue]
}

/// The Rats' colours, the ones a player's hull must not show.
fn rats_colours() -> Vec<(&'static str, [f32; 3])> {
    ["fgrigio", "frosa", "fcerchio", "fasta", "fcatrame", "frosporca", "fruggine", "finsegna"].into_iter().map(|k| (k, palette(k))).collect()
}

/// An app that has read `paths`, whole and, where they carry the Rats' colours, in the player's.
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

/// Every vertex colour of a model's parts, and its mesh handles.
fn colours(app: &App, p: &VehicleParts) -> (Vec<[f32; 3]>, Vec<AssetId<Mesh>>) {
    let meshes = app.world().resource::<Assets<Mesh>>();
    let mut out = Vec::new();
    let mut ids = Vec::new();
    for part in p.parts.values() {
        let Some(h) = &part.mesh else { continue };
        ids.push(h.id());
        let m = meshes.get(h).expect("a part's mesh");
        if let Some(bevy::mesh::VertexAttributeValues::Float32x4(c)) = m.attribute(Mesh::ATTRIBUTE_COLOR) {
            out.extend(c.iter().map(|c| [c[0], c[1], c[2]]));
        }
    }
    (out, ids)
}

fn near(a: [f32; 3], b: [f32; 3]) -> bool {
    a.iter().zip(b).all(|(x, y)| (x - y).abs() < 0.004)
}

#[test]
fn the_rats_hulls_driven_by_the_player_show_no_rats_colour_and_the_rats_own_keep_theirs() {
    let mut paths = RATS_HULLS.to_vec();
    paths.push(OURS);
    let app = read(&paths);
    let models = app.world().resource::<VehicleModels>();
    let rats = rats_colours();
    let stripe = palette("nstriscia");
    let pink = [palette("frosa"), palette("frosporca")];
    for path in RATS_HULLS {
        let theirs = &models.built[path];
        let ours = models.players.get(path).unwrap_or_else(|| panic!("{path}: no player's version"));
        let (tc, tid) = colours(&app, theirs);
        let (oc, oid) = colours(&app, ours);
        assert!(!oc.is_empty() && !tc.is_empty(), "{path}: no coloured vertices");
        // the player's version: none of the Rats' colours, and on the hulls our green stripe where the crescent was
        let left: Vec<&str> = rats.iter().filter(|(_, r)| oc.iter().any(|c| near(*c, *r))).map(|(k, _)| *k).collect();
        assert!(left.is_empty(), "{path} as the player's still shows the Rats' {left:?}");
        let whole = !path.contains("distrutto");
        if whole {
            assert!(oc.iter().any(|c| near(*c, stripe)), "{path} as the player's has no stripe");
        }
        // the Rats' own: their pink (dirty on the wrecks), never our stripe
        assert!(tc.iter().any(|c| pink.iter().any(|p| near(*c, *p))), "{path} as the Rats' has lost its pink");
        assert!(!tc.iter().any(|c| near(*c, stripe)), "{path} as the Rats' shows the player's stripe");
        // each its own meshes: painting one never repaints the other
        assert!(oid.iter().all(|id| !tid.contains(id)), "{path}: the two versions share a mesh");
        // the same parts, in the same places
        let mut a: Vec<&String> = theirs.parts.keys().collect();
        let mut b: Vec<&String> = ours.parts.keys().collect();
        a.sort();
        b.sort();
        assert_eq!(a, b, "{path}: the two versions' parts differ");
        assert_eq!(models.for_player(path).map(|p| p as *const _), Some(ours as *const _), "{path}: the player's tank is not drawn from it");
    }
    // the player's own hull is read once, as built, and is what the player is drawn with
    assert!(!models.players.contains_key(OURS), "{OURS} read twice");
    assert_eq!(models.for_player(OURS).map(|p| p as *const _), models.built.get(OURS).map(|p| p as *const _));
}
