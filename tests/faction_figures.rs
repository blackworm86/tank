//! Which model a man is drawn from in play (design/fazioni.md 5, `SoldierModelCfg::figure`): a faction's man from his
//! faction's own model, by faction AND role; ours and the Horde's from their role's alone, whatever the factions' tables
//! say; a faction's man of a role its table does not name from the stand-in in the faction's clothes. The own models
//! are in their colours already, so the stand-ins' clothes are never put on them. On the shipped values and models.

use std::{
    collections::HashMap,
    path::PathBuf,
    time::{Duration, Instant},
};

use bevy::{
    animation::AnimationPlugin,
    asset::{AssetPlugin, LoadContext},
    gltf::{
        Gltf, GltfMaterial, GltfMaterialName, GltfPlugin,
        extensions::{ErasedGltfExtensionHandler, GltfExtensionHandler, GltfExtensionHandlers},
        gltf,
    },
    mesh::{MeshPlugin, VertexAttributeValues, skinning::{SkinnedMesh, SkinnedMeshInverseBindposes}},
    pbr::gltf::standard_material_from_gltf_material,
    prelude::*,
    time::TimeUpdateStrategy,
    world_serialization::WorldSerializationPlugin,
};
use rustline::{
    campaign::{CampaignRun, ScreenMode, catalog::Catalog, encounters::Encounters, new_save, region::Camp, runsave::SaveAt},
    config::GameConfig,
    content::data::load,
    presentation::{
        soldier_model::{Figure, SoldierFitted, SoldierModelPlugin, SoldierRig},
        squad_view::{SoldierModel, draw_soldiers},
        tank_view::StandIn,
        tracer_view::Streaks,
    },
    systems::{
        fx::Fx,
        infantry::{Infantry, Side, Soldier, Squad},
        pathing::NavGrid,
    },
    world::geography::MapPick,
};

const FRAME_S: f32 = 1.0 / 60.0;
/// How long, in real time, the men's models may take to be read from disk and rigged.
const LOAD_LIMIT: Duration = Duration::from_secs(180);

/// Who each faction's fighters are (the coordinator, 2026-12-23): faction, role, model.
const OWN: [(&str, &str, &str); 12] = [
    ("mercanti", "rifle", "models/mercanti_guardia.glb"),
    ("mercanti", "mg", "models/mercanti_mitragliere.glb"),
    ("coloni", "recruit", "models/coloni_miliziano.glb"),
    ("coloni", "sniper", "models/coloni_vedetta.glb"),
    ("disertori", "rifle", "models/disertori_fuciliere.glb"),
    ("disertori", "mg", "models/disertori_mitragliere.glb"),
    ("disertori", "at", "models/disertori_anticarro.glb"),
    ("culto", "r_rifle", "models/culto_zelota.glb"),
    ("culto", "r_flame", "models/culto_fiamma.glb"),
    ("culto", "r_bomber", "models/culto_portatore.glb"),
    ("ratti", "scout", "models/ratti_tecnico.glb"),
    ("ratti", "mg", "models/ratti_guardiano.glb"),
];

/// The people who do not fight: faction, the role each stands on, model.
const PEOPLE: [(&str, &str, &str); 3] = [
    ("mercanti", "recruit", "models/mercanti_mercante.glb"),
    ("coloni", "medic", "models/coloni_guaritore.glb"),
    ("ratti", "scout", "models/ratti_lettore.glb"),
];

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn shipped() -> (GameConfig, Catalog) {
    let c = load(&root().join("data")).expect("data/ loads").0;
    (GameConfig::load(&root().join("config/game.toml")).expect("config/game.toml loads"), Catalog::from_content(&c))
}

#[test]
fn our_soldiers_and_the_hordes_come_from_their_role_alone() {
    // Arrange: the shipped values, and the same without the factions' tables
    let (cfg, _) = shipped();
    let c = &cfg.soldier_model;
    let mut before = c.clone();
    before.faction_trades.clear();
    before.faction_people.clear();

    // Act, assert: every role with a model, ours and the Horde's
    assert!(c.models.keys().any(|r| r.starts_with("r_")) && c.models.contains_key("rifle"));
    for (role, path) in &c.models {
        for person in [false, true] {
            let got = c.figure(None, person, role);
            assert_eq!(got, Some(Figure { path, own: false }), "{role}");
            assert_eq!(got, before.figure(None, person, role), "{role}: as without the tables");
        }
        // the Desert Rats' super specialists are theirs in our squads too (design/ratti-nuove-unita.md §2), in the
        // approved model's colours for now (the coordinator, 2026-12-24)
        let rats_own = ["exo", "cloak"].contains(&role.as_str()) && path.contains("ratti_");
        assert!(rats_own || !["mercanti_", "coloni_", "disertori_", "culto_", "ratti_"].iter().any(|f| path.contains(f)), "{role} drawn from a faction's man: {path}");
    }
    assert_eq!(c.figure(None, false, "no such role"), None, "a role without a model keeps its boxes");
}

/// The json of a model in assets/.
fn gltf_json(path: &str) -> serde_json::Value {
    let b = std::fs::read(root().join("assets").join(path)).unwrap_or_else(|e| panic!("{path}: {e}"));
    let n = u32::from_le_bytes([b[12], b[13], b[14], b[15]]) as usize;
    serde_json::from_slice(&b[20..20 + n]).expect("the glb's json")
}

/// The nodes' names of a model in assets/.
fn nodes(path: &str) -> Vec<String> {
    let j = gltf_json(path);
    j["nodes"].as_array().expect("nodes").iter().filter_map(|x| x["name"].as_str().map(str::to_owned)).collect()
}

/// The factions' armed men whom play draws come at the tank as a band when their faction turns hostile, and a band may
/// yield (design/ia-generale.md 2.5): each has the clip «resa».
#[test]
fn every_factions_armed_man_raises_his_hands_when_his_band_yields() {
    // Arrange
    let (cfg, _) = shipped();
    let c = &cfg.soldier_model;
    let mut without = Vec::new();

    // Act
    for (faction, trades) in &c.faction_trades {
        for name in trades.values() {
            let path = c.own_man(faction, name).unwrap_or_else(|| panic!("{faction} {name}: no model"));
            let j = gltf_json(path);
            if !j["animations"].as_array().expect("animations").iter().any(|a| a["name"] == "resa") {
                without.push(path.to_owned());
            }
        }
    }

    // Assert
    assert!(without.is_empty(), "no clip «resa»: {without:?}");
}

/// Who gives himself up lets his weapon fall (the director, 2026-12-24) and raises his hands: our eight soldiers and the
/// Rats' two super specialists have the hand-made clip «resa», with its numbers for the game (`anims`).
#[test]
fn our_eight_soldiers_and_the_rats_two_specialists_raise_their_hands_when_they_yield() {
    // Arrange
    let (cfg, _) = shipped();
    for role in ["rifle", "mg", "sniper", "at", "medic", "eng", "scout", "recruit", "exo", "cloak"] {
        // Act
        let path = &cfg.soldier_model.models[role];
        let j = gltf_json(path);

        // Assert
        let clips: Vec<&str> = j["animations"].as_array().expect("animations").iter().filter_map(|a| a["name"].as_str()).collect();
        assert!(clips.contains(&"resa"), "{path}: no clip «resa» among {clips:?}");
        let anims = j["nodes"].as_array().expect("nodes").iter().find_map(|n| n["extras"]["anims"].as_str()).expect("the clips' numbers");
        let anims: serde_json::Value = serde_json::from_str(anims).expect("the clips' numbers are json");
        assert_eq!(anims["resa"]["loop"], true, "{path}: he keeps his hands up");
    }
}

/// Our dead let their weapons fall (the director, 2026-12-23), which asks for a weapon apart from the body at each
/// distance the body has (`ARMA` beside `BODY`).
#[test]
fn each_of_our_eight_soldiers_holds_his_weapon_in_a_node_of_its_own() {
    // Arrange
    let (cfg, _) = shipped();
    let ours = ["rifle", "mg", "sniper", "at", "medic", "eng", "scout", "recruit"];
    for role in ours {
        // Act
        let path = &cfg.soldier_model.models[role];
        let names = nodes(path);

        // Assert
        for lod in ["", "_LOD1", "_LOD2"] {
            for part in ["BODY", "ARMA"] {
                assert!(names.iter().any(|n| *n == format!("{part}{lod}")), "{path}: no node {part}{lod}");
            }
        }
    }
}

#[test]
fn a_factions_man_comes_from_his_factions_model_for_his_role() {
    let (cfg, _) = shipped();
    let c = &cfg.soldier_model;
    for (f, role, path) in OWN {
        assert_eq!(c.figure(Some(f), false, role), Some(Figure { path, own: true }), "{f} {role}");
    }
    for (f, role, path) in PEOPLE {
        assert_eq!(c.figure(Some(f), true, role), Some(Figure { path, own: true }), "{f}'s person");
    }
}

#[test]
fn every_man_the_factions_send_has_a_model_and_every_name_of_the_tables_a_file() {
    let (cfg, cat) = shipped();
    let c = &cfg.soldier_model;
    // the shipped militias and people: their own model, but for the army, which wears our own uniforms
    for (f, (men, people)) in &cat.militia {
        for (role, person) in men.iter().map(|r| (r, false)).chain(people.iter().map(|r| (r, true))) {
            let fig = c.figure(Some(f), person, role).unwrap_or_else(|| panic!("{f} {role}: no model"));
            assert_eq!(fig.own, f != "esercito", "{f} {role} (person {person}): {}", fig.path);
        }
    }
    for (f, name) in c.linked_men() {
        let path = c.own_man(f, name).unwrap_or_else(|| panic!("{f}: no man called {name}"));
        assert!(root().join("assets").join(path).is_file(), "{path} is not on disk");
    }
    for (f, role) in c.faction_trades.iter().flat_map(|(f, m)| m.keys().map(move |r| (f, r))) {
        assert!(cfg.role.iter().any(|r| &r.id == role), "{f}: {role} is no role");
    }
}

#[test]
fn a_pair_the_tables_do_not_name_keeps_the_stand_in() {
    let (cfg, _) = shipped();
    let c = &cfg.soldier_model;
    // the cult's rocketeers, a healer who is not one of the people, the army, a faction nobody knows
    for (f, role) in [("culto", "r_rpg"), ("coloni", "medic"), ("esercito", "rifle"), ("nessuno", "mg")] {
        assert_eq!(c.figure(Some(f), false, role), Some(Figure { path: &c.models[role], own: false }), "{f} {role}");
    }
    // a person of a faction with no one named
    assert_eq!(c.figure(Some("disertori"), true, "rifle"), Some(Figure { path: &c.models["rifle"], own: false }));
    // a table that names a man who is not there
    let mut wrong = c.clone();
    wrong.faction_trades.entry("coloni".into()).or_default().insert("recruit".into(), "nobody".into());
    assert_eq!(wrong.figure(Some("coloni"), false, "recruit"), Some(Figure { path: &c.models["recruit"], own: false }));
}

/// A campaign in sector 0, for the factions' clothes (`Catalog::wear`).
fn campaign(cfg: &GameConfig, cat: &Catalog) -> CampaignRun {
    CampaignRun {
        save: new_save(cat, Camp::new(cat, 7), None, SaveAt::Sector, 0, "light"),
        cat: cat.clone(),
        path: PathBuf::new(),
        auto: None,
        screen: ScreenMode::Shut,
        dirty: false,
        msg: String::new(),
        scrap: 0,
        kills_paid: 0,
        horde_t: 0.0,
        hp_set: true,
        departed: false,
        ended: false,
        enter: None,
        pick: MapPick::default(),
        modules: None,
        shop: false,
        shop_msg: String::new(),
        recruit_n: 0,
        tank_max: f64::from(cfg.combat.tank_hp),
        doc: String::new(),
        foes: Vec::new(),
        title: None,
    }
}

/// The materials of a model's meshes, as Bevy's PBR plugin puts them on (bevy_pbr gltf.rs), without its renderer.
#[derive(Default, Clone)]
struct Paint;

impl GltfExtensionHandler for Paint {
    fn dyn_clone(&self) -> Box<dyn ErasedGltfExtensionHandler> {
        Box::new(self.clone())
    }

    fn on_material(&mut self, ctx: &mut LoadContext<'_>, _: &gltf::Material, _: Handle<GltfMaterial>, m: &GltfMaterial, label: &str) {
        ctx.add_labeled_asset(format!("{label}/std"), standard_material_from_gltf_material(m));
    }

    fn on_spawn_mesh_and_material(
        &mut self,
        ctx: &mut LoadContext<'_>,
        _: &gltf::Primitive,
        _: &gltf::Mesh,
        _: &gltf::Material,
        entity: &mut EntityWorldMut,
        label: &str,
    ) {
        entity.insert(MeshMaterial3d(ctx.get_label_handle::<StandardMaterial>(format!("{label}/std"))));
    }
}

/// The colours of the materials under a man, by the name his model gives each.
fn colours(app: &mut App, man: Entity) -> HashMap<String, Srgba> {
    let w = app.world_mut();
    let mut below = vec![man];
    let mut out = HashMap::new();
    let mut kids = w.query::<&Children>();
    let mut meshes = w.query::<(&GltfMaterialName, &MeshMaterial3d<StandardMaterial>)>();
    while let Some(e) = below.pop() {
        if let Ok(c) = kids.get(w, e) {
            below.extend(c.iter());
        }
        if let Ok((name, mat)) = meshes.get(w, e) {
            let col = w.resource::<Assets<StandardMaterial>>().get(&mat.0).expect("his material").base_color.to_srgba();
            out.insert(name.0.clone(), col);
        }
    }
    out
}

/// The colours a model's materials have in its file, by name.
fn modelled(app: &App, path: &str) -> HashMap<String, Srgba> {
    let w = app.world();
    let h: Handle<Gltf> = w.resource::<AssetServer>().load(path.to_owned());
    let mats = w.resource::<Assets<GltfMaterial>>();
    let gltf = w.resource::<Assets<Gltf>>().get(&h).expect("the model is read");
    gltf.named_materials.iter().map(|(n, m)| (n.to_string(), mats.get(m).expect("its material").base_color.to_srgba())).collect()
}

fn near(a: Srgba, b: Srgba) -> bool {
    (a.red - b.red).abs() + (a.green - b.green).abs() + (a.blue - b.blue).abs() < 0.02
}

#[test]
fn in_the_field_each_side_wears_its_own_and_the_factions_models_are_not_dyed_again() {
    // Arrange: a merchants' gunner and their merchant, one of our riflemen, a raider, a cult rocketeer (no model of his
    // own: the stand-in)
    let (cfg, cat) = shipped();
    let role = |id: &str| cfg.role.iter().position(|r| r.id == id).unwrap_or_else(|| panic!("role {id}"));
    let men: [(&str, Option<&str>, Side); 5] = [
        ("mg", Some("mercanti"), Side::Player),
        ("recruit", Some("mercanti"), Side::Player),
        ("rifle", None, Side::Player),
        ("r_rifle", None, Side::Raider),
        ("r_rpg", Some("culto"), Side::Raider),
    ];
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
    app.init_asset::<StandardMaterial>().init_asset::<Image>().register_type::<MeshMaterial3d<StandardMaterial>>();
    app.world_mut().resource_mut::<GltfExtensionHandlers>().0.write_blocking().push(Box::new(Paint));
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(FRAME_S)));
    app.insert_resource(cfg.clone()).insert_resource(campaign(&cfg, &cat));
    app.init_resource::<Streaks>().init_resource::<Fx>();
    let mut enc = Encounters::default();
    enc.people.push((1, "mercanti".into()));
    app.insert_resource(enc);
    let at = |k: usize| Vec2::new(10.0 + k as f32 * 6.0, 20.0);
    let squads = men
        .iter()
        .enumerate()
        .map(|(k, (id, f, side))| {
            let mut q = Squad::new(*side, vec![Soldier::new(role(id), at(k), 0.0, 0.0, 100.0)]);
            q.faction = f.map(str::to_owned);
            q
        })
        .collect();
    app.insert_resource(Infantry { squads, nav: NavGrid::flat(200, 1.0), selected: None, links: Default::default() });
    app.add_plugins(SoldierModelPlugin);
    app.finish();
    app.cleanup();
    let ents: Vec<Entity> = (0..men.len())
        .map(|k| {
            let e = app.world_mut().spawn((SoldierModel(k, 0), Transform::from_xyz(at(k).x, 0.0, at(k).y), Visibility::default())).id();
            let box_ = app.world_mut().spawn((StandIn, Transform::default(), Visibility::default())).id();
            app.world_mut().entity_mut(e).add_child(box_);
            e
        })
        .collect();

    // Act: till every model is read and rigged (only the real clock bounds it), and a few frames more
    let start = Instant::now();
    while app.world_mut().query::<&SoldierRig>().iter(app.world()).count() < men.len() {
        assert!(start.elapsed() < LOAD_LIMIT, "the men were not rigged in {LOAD_LIMIT:?}");
        app.update();
        std::thread::sleep(Duration::from_millis(1));
    }
    for _ in 0..10 {
        app.update();
    }

    // Assert: whose model each is drawn from
    let c = &cfg.soldier_model;
    let want = ["models/mercanti_mitragliere.glb", "models/mercanti_mercante.glb", &c.models["rifle"], &c.models["r_rifle"], &c.models["r_rpg"]];
    for (k, path) in want.iter().enumerate() {
        let f = app.world().get::<SoldierFitted>(ents[k]).expect("drawn from a model");
        assert_eq!((f.path.as_str(), f.own), (*path, k < 2), "{:?}", men[k]);
    }
    // the first four as modelled; the gunner has a material his faction's clothes name (his gun's paint), so a second
    // dye would show on him
    for (k, path) in want.iter().enumerate().take(4) {
        let (his, file) = (colours(&mut app, ents[k]), modelled(&app, path));
        assert!(his.len() >= 4, "{:?}: {his:?}", men[k]);
        if k == 0 {
            assert!(his.keys().any(|n| cat.wear["mercanti"].contains_key(n)), "nothing of his would be dyed: {his:?}");
        }
        for (name, col) in his {
            assert!(near(col, file[&name]), "{:?}: {name} is {col:?}, modelled {:?}", men[k], file[&name]);
        }
    }
    // the rocketeer dyed as the cult
    let (his, wear) = (colours(&mut app, ents[4]), &cat.wear["culto"]);
    let dyed: Vec<(&String, u32)> = his.keys().filter_map(|n| wear.get(n).map(|&c| (n, c))).collect();
    assert!(!dyed.is_empty(), "the stand-in has none of the cult's clothes: {his:?}");
    for (n, c) in dyed {
        assert!(near(his[n], Srgba::rgb_u8((c >> 16) as u8, (c >> 8) as u8, c as u8)), "{n} of the stand-in is {:?}", his[n]);
    }
}

/// A window-less app that reads the models and draws `inf`'s men with the game's own systems
/// ([`draw_soldiers`], and with `models` [`SoldierModelPlugin`]).
fn drawing(cfg: &GameConfig, cat: &Catalog, inf: Infantry, models: bool) -> App {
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
    app.init_asset::<StandardMaterial>().init_asset::<Image>().register_type::<MeshMaterial3d<StandardMaterial>>();
    app.world_mut().resource_mut::<GltfExtensionHandlers>().0.write_blocking().push(Box::new(Paint));
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(FRAME_S)));
    app.insert_resource(cfg.clone()).insert_resource(campaign(cfg, cat)).insert_resource(inf);
    app.init_resource::<Streaks>().init_resource::<Fx>().init_resource::<Encounters>();
    app.add_systems(Update, draw_soldiers);
    if models {
        app.add_plugins(SoldierModelPlugin);
    }
    app.finish();
    app.cleanup();
    app
}

/// The highest point of a mesh, in its own metres.
fn top_of(app: &App, mesh: &Mesh3d) -> f32 {
    let Some(VertexAttributeValues::Float32x3(p)) = app.world().resource::<Assets<Mesh>>().get(&mesh.0).and_then(|m| m.attribute(Mesh::ATTRIBUTE_POSITION)) else { panic!("a mesh without points") };
    p.iter().map(|p| p[1]).fold(0.0, f32::max)
}

/// Everything under `of`, itself too.
fn under(app: &App, of: Entity) -> Vec<Entity> {
    let mut out = vec![of];
    let mut i = 0;
    while i < out.len() {
        out.extend(app.world().get::<Children>(out[i]).iter().flat_map(|c| c.iter()));
        i += 1;
    }
    out
}

/// How tall the man under `man` is drawn, metres, his pose apart: his body's own height times the scale his bones
/// give it on screen, whatever node or bone a factor were put on.
fn drawn_height(app: &App, man: Entity) -> f32 {
    let w = app.world();
    let body = |e: Entity| w.get::<ChildOf>(e).and_then(|p| w.get::<Name>(p.parent())).is_some_and(|n| n.as_str() == "BODY");
    let mut h = 0.0_f32;
    for e in under(app, man).into_iter().filter(|&e| body(e)) {
        let (Some(mesh), Some(skin)) = (w.get::<Mesh3d>(e), w.get::<SkinnedMesh>(e)) else { continue };
        let bind = w.resource::<Assets<SkinnedMeshInverseBindposes>>().get(&skin.inverse_bindposes).expect("his bones' rest");
        let k = skin.joints.iter().zip(bind.iter()).map(|(&j, b)| (w.get::<GlobalTransform>(j).expect("a bone").to_matrix() * *b).determinant().abs().cbrt()).fold(0.0, f32::max);
        h = h.max(top_of(app, mesh) * k);
    }
    h
}

/// No man is drawn larger or smaller than the body the player's rounds meet (the director, 2026-12-28: «ogni modello nei
/// metri del suo file, senza nessun fattore»): every role's model and every faction's man, the dog too, put on screen by
/// the game's own systems and measured there, stand as tall as
/// [`rustline::systems::infantry::InfantryCfg::figure`], a hat or a pack apart.
#[test]
fn every_man_is_drawn_as_tall_as_the_body_that_is_struck() {
    // Arrange: one man of each role with a model, one of each faction's trades
    let (cfg, cat) = shipped();
    let c = &cfg.soldier_model;
    let mut men: Vec<(String, Option<String>)> = c.models.keys().map(|r| (r.clone(), None)).collect();
    men.extend(c.faction_trades.iter().flat_map(|(f, t)| t.keys().map(move |r| (r.clone(), Some(f.clone())))));
    men.sort();
    // ... and those who do not fight
    let first = men.len();
    men.extend(PEOPLE.iter().map(|(f, r, _)| (r.to_string(), Some(f.to_string()))));
    let squads = men
        .iter()
        .enumerate()
        .map(|(k, (role, f))| {
            let r = cfg.role.iter().position(|r| &r.id == role).unwrap_or_else(|| panic!("role {role}"));
            let side = if role.starts_with("r_") || role == "dog" { Side::Raider } else { Side::Player };
            let mut q = Squad::new(side, vec![Soldier::new(r, Vec2::new(5.0 + (k % 10) as f32 * 6.0, 5.0 + (k / 10) as f32 * 6.0), 0.0, 0.0, 100.0)]);
            q.faction = f.clone();
            q
        })
        .collect();
    let mut app = drawing(&cfg, &cat, Infantry { squads, nav: NavGrid::flat(200, 1.0), selected: None, links: Default::default() }, true);
    app.world_mut().resource_mut::<Encounters>().people.extend(PEOPLE.iter().enumerate().map(|(k, p)| (first + k, p.0.to_owned())));

    // Act: till every one is rigged, and a few frames more
    let start = Instant::now();
    while app.world_mut().query::<&SoldierRig>().iter(app.world()).count() < men.len() {
        assert!(start.elapsed() < LOAD_LIMIT, "the men were not rigged in {LOAD_LIMIT:?}");
        app.update();
        std::thread::sleep(Duration::from_millis(1));
    }
    for _ in 0..10 {
        app.update();
    }

    // Assert
    let drawn: HashMap<usize, Entity> = app.world_mut().query::<(Entity, &SoldierModel)>().iter(app.world()).map(|(e, k)| (k.0, e)).collect();
    let mut off = Vec::new();
    for (k, (role, f)) in men.iter().enumerate() {
        let (h, body) = (drawn_height(&app, drawn[&k]), cfg.infantry.figure(&app.world().resource::<Infantry>().squads[k].soldiers[0]).0);
        println!("{role} {}: drawn {h:.2} m, struck {body:.2} m", f.as_deref().unwrap_or("-"));
        if (h - body).abs() > 0.15 {
            off.push(format!("{role} {f:?}: drawn {h:.2} m, struck {body:.2} m"));
        }
    }
    assert!(off.is_empty(), "{off:#?}");
}

/// A man whose model is not there is drawn with boxes: they too stand as tall as the body that is struck, a crouched
/// man's as his crouched body.
#[test]
fn a_man_drawn_with_boxes_is_as_tall_as_the_body_that_is_struck() {
    // Arrange: a rifleman, the same crouched, an exoskeleton, a dog, no model read
    let (cfg, cat) = shipped();
    let men = [("rifle", false), ("rifle", true), ("exo", false), ("dog", false)];
    let squads = men
        .iter()
        .enumerate()
        .map(|(k, (role, crouch))| {
            let r = cfg.role.iter().position(|r| r.id == *role).unwrap_or_else(|| panic!("role {role}"));
            let mut m = Soldier::new(r, Vec2::new(5.0 + k as f32 * 5.0, 5.0), 0.0, 0.0, 100.0);
            m.crouch = *crouch;
            Squad::new(Side::Player, vec![m])
        })
        .collect();
    let mut app = drawing(&cfg, &cat, Infantry { squads, nav: NavGrid::flat(200, 1.0), selected: None, links: Default::default() }, false);

    // Act
    for _ in 0..3 {
        app.update();
    }

    // Assert
    let drawn: HashMap<usize, Entity> = app.world_mut().query::<(Entity, &SoldierModel)>().iter(app.world()).map(|(e, k)| (k.0, e)).collect();
    for (k, man) in men.iter().enumerate() {
        let w = app.world();
        let h = under(&app, drawn[&k])
            .into_iter()
            .filter_map(|e| Some(w.get::<GlobalTransform>(e)?.transform_point(Vec3::Y * top_of(&app, w.get::<Mesh3d>(e)?)).y))
            .fold(0.0, f32::max);
        let body = cfg.infantry.figure(&w.resource::<Infantry>().squads[k].soldiers[0]).0;
        assert!((h - body).abs() < 0.01, "{man:?}: boxes {h:.2} m tall, struck {body:.2} m");
    }
}

/// The dog is struck where it is seen, not in the air over its back (the director, 2026-12-28: what is seen is what is
/// hit): by the cannon's rounds and by the coax's.
#[test]
fn over_a_dogs_back_the_rounds_pass() {
    use rustline::systems::combat::{CoaxHit, player_flight};
    let (cfg, _) = shipped();
    let dog = cfg.role.iter().position(|r| r.id == "dog").expect("the dog");
    let mut nav = NavGrid::flat(200, 1.0);
    nav.top.iter_mut().for_each(|t| *t = 0.0);
    let inf = Infantry { squads: vec![Squad::new(Side::Raider, vec![Soldier::new(dog, Vec2::new(20.0, 40.0), 0.0, 0.0, 100.0)])], nav, selected: None, links: Default::default() };
    let coax = |y: f32| player_flight(&cfg.combat, &cfg.infantry, &inf, &[], &[], None, Vec3::new(20.0, y, 20.0), Vec3::Z);
    for (y, hit) in [(0.6, true), (1.4, false)] {
        assert_eq!(inf.struck_by_ours(Vec3::new(20.0, y, 40.0), &cfg.infantry).is_some(), hit, "a shell {y} m up");
        assert_eq!(matches!(coax(y), CoaxHit::Man(..)), hit, "a coax round {y} m up: {:?}", coax(y));
    }
}
