//! The Desert Rats' two super specialists wear their owner's colours (the director, 2026-12-24: «I miei colori»;
//! design/ratti-nuove-unita.md §2): in the player's squads the powered armour and the covert operative, and their
//! weapons, take our soldiers' colours, no pink and no grey of the Rats', the Rats' crescent left out; only the plasma's
//! chamber, the weapon's light, keeps its pink. The Rats' own, hostile or allies beside us, stay as modelled. One model each, read
//! two ways (`paint_players_men`). On the shipped values and models.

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
    mesh::{MeshPlugin, VertexAttributeValues},
    pbr::gltf::standard_material_from_gltf_material,
    prelude::*,
    time::TimeUpdateStrategy,
    world_serialization::WorldSerializationPlugin,
};
use rustline::{
    config::GameConfig,
    presentation::{
        soldier_model::{SoldierModelPlugin, SoldierRig, WeaponLight, WearMark},
        squad_view::SoldierModel,
        tank_view::StandIn,
        tracer_view::Streaks,
    },
    systems::{
        fx::Fx,
        infantry::{Infantry, Side, Soldier, Squad},
        pathing::NavGrid,
    },
};

const FRAME_S: f32 = 1.0 / 60.0;
/// How long, in real time, the men's models may take to be read from disk and rigged.
const LOAD_LIMIT: Duration = Duration::from_secs(180);
/// The Rats' pink (tools/asset-pipeline/modelli/palette.toml `colore.frosa`), as their models carry it.
const RATS_PINK: &str = "VC.frosa";

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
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

/// What is drawn under a man: each piece's material name (none for a weapon's light), colour, whether it is a light,
/// and its mesh.
struct Piece {
    name: Option<String>,
    col: Srgba,
    light: bool,
    mesh: Handle<Mesh>,
}

fn pieces(app: &mut App, man: Entity) -> Vec<Piece> {
    let w = app.world_mut();
    let mut below = vec![man];
    let mut out = Vec::new();
    let mut kids = w.query::<&Children>();
    let mut q = w.query::<(Option<&GltfMaterialName>, &MeshMaterial3d<StandardMaterial>, &Mesh3d, Has<WeaponLight>)>();
    while let Some(e) = below.pop() {
        if let Ok(c) = kids.get(w, e) {
            below.extend(c.iter());
        }
        if let Ok((name, mat, mesh, light)) = q.get(w, e) {
            let col = w.resource::<Assets<StandardMaterial>>().get(&mat.0).expect("his material").base_color.to_srgba();
            out.push(Piece { name: name.map(|n| n.0.clone()), col, light, mesh: mesh.0.clone() });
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

/// The triangles of a mesh that are drawn (not emptied to one point) with their middle in `mark`.
fn drawn_in(app: &App, mesh: &Handle<Mesh>, mark: &WearMark) -> usize {
    let m = app.world().resource::<Assets<Mesh>>().get(mesh).expect("its mesh");
    let Some(VertexAttributeValues::Float32x3(p)) = m.attribute(Mesh::ATTRIBUTE_POSITION) else { panic!("no positions") };
    let idx: Vec<usize> = m.indices().map_or_else(|| (0..p.len()).collect(), |i| i.iter().collect());
    idx.chunks_exact(3)
        .map(|t| [Vec3::from(p[t[0]]), Vec3::from(p[t[1]]), Vec3::from(p[t[2]])])
        .filter(|[a, b, c]| (*b - *a).cross(*c - *a).length() > 1e-9 && mark.holds((*a + *b + *c) / 3.0))
        .count()
}

#[test]
fn the_super_specialists_wear_the_players_colours_in_his_squads_and_the_rats_theirs() {
    // Arrange: our powered armour, our covert operative and one of our riflemen beside them; the Rats' two, against us
    // and with us (a ward of our side, `campaign::rats_men`)
    let cfg = GameConfig::load(&root().join("config/game.toml")).expect("config/game.toml loads");
    let role = |id: &str| cfg.role.iter().position(|r| r.id == id).unwrap_or_else(|| panic!("role {id}"));
    let men: [(&str, Option<&str>, Side); 7] = [
        ("exo", None, Side::Player),
        ("cloak", None, Side::Player),
        ("rifle", None, Side::Player),
        ("exo", Some("ratti"), Side::Raider),
        ("cloak", Some("ratti"), Side::Raider),
        ("exo", Some("ratti"), Side::Player),
        ("cloak", Some("ratti"), Side::Player),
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
    app.insert_resource(cfg.clone());
    app.init_resource::<Streaks>().init_resource::<Fx>();
    let at = |k: usize| Vec2::new(10.0 + k as f32 * 6.0, 20.0);
    let squads = men
        .iter()
        .enumerate()
        .map(|(k, (id, f, side))| {
            let mut q = Squad::new(*side, vec![Soldier::new(role(id), at(k), 0.0, 0.0, 100.0)]);
            q.faction = f.map(str::to_owned);
            q.ward = f.is_some() && *side == Side::Player;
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

    // Assert
    let c = &cfg.soldier_model;
    let (exo, cloak) = (&c.models["exo"], &c.models["cloak"]);
    let rats = modelled(&app, exo);
    let pink = rats[RATS_PINK];
    let ours: Vec<Srgba> = modelled(&app, &c.models["rifle"]).into_values().collect();
    let moon = c.players_marks.iter().find(|m| &m.model == exo && !m.keep).expect("the crescent is taken apart");
    for (k, path) in [(0, exo), (1, cloak)] {
        let file = modelled(&app, path);
        let his = pieces(&mut app, ents[k]);
        assert!(his.len() >= 6, "{:?}: {} pieces", men[k], his.len());
        for p in his.iter().filter(|p| !p.light) {
            let name = p.name.as_deref().expect("a piece of the model");
            // none of the Rats' paint left on him: what `players_wear` names is in our soldiers' colours, the rest as
            // modelled (the steel, the skin, the stock)
            if c.players_wear.contains_key(name) {
                assert!(ours.iter().any(|o| near(p.col, *o)), "{:?}: {name} is {:?}, not one of our soldiers' colours", men[k], p.col);
            } else {
                assert!(near(p.col, file[name]), "{:?}: {name} is {:?}, modelled {:?}", men[k], p.col, file[name]);
            }
            assert!(!near(p.col, pink), "{:?}: {name} is still the Rats' pink", men[k]);
        }
        let lights: Vec<&Piece> = his.iter().filter(|p| p.light).collect();
        if k == 0 {
            // the plasma's chamber, at each of its three distances, still pink: the weapon's light
            assert_eq!(lights.len(), 3, "the plasma's light at the three distances");
            assert!(lights.iter().all(|p| near(p.col, pink)), "the plasma's light lost its pink");
            let left: usize = his.iter().filter(|p| p.name.as_deref() == Some(moon.mat.as_str())).map(|p| drawn_in(&app, &p.mesh, moon)).sum();
            assert_eq!(left, 0, "the Rats' crescent is still on our armour's pack");
        } else {
            assert!(lights.is_empty(), "the operative has no light to keep");
        }
    }
    // the Rats' two in the same scene as modelled, foes and allies, their crescent on
    for (k, path) in [(3, exo), (4, cloak), (5, exo), (6, cloak)] {
        let file = modelled(&app, path);
        let his = pieces(&mut app, ents[k]);
        assert!(his.iter().all(|p| !p.light), "{:?}: a light of the player's version", men[k]);
        for p in &his {
            let name = p.name.as_deref().expect("a piece of the model");
            assert!(near(p.col, file[name]), "{:?}: {name} is {:?}, modelled {:?}", men[k], p.col, file[name]);
        }
        if path == exo {
            let on: usize = his.iter().filter(|p| p.name.as_deref() == Some(moon.mat.as_str())).map(|p| drawn_in(&app, &p.mesh, moon)).sum();
            assert!(on > 0, "the Rats' own armour lost its crescent");
        }
    }
}
