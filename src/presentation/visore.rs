//! The model viewer (the director, 2026-12-21: «Aggiungi al gioco, solo per la fase di sviluppo, un viewer di mezzi e
//! soldati, così che possa vederli in 3d»): every model the game draws, one at a time, turned with the mouse.
//!
//! It opens from the title's development button «Visore modelli (V)» as a process of its own (`--visore`), so the game
//! itself never meets it. Its list ([`catalogue`]) is read from the values file as the game reads it, so a model set
//! there shows here by itself:
//! - ours: the soldiers (`[soldier_model] models`), the hulls and the transports (`[tank_model]`, `[infantry.ride]`),
//!   the allied units of `[tank_model] units`, the main weapons, the rounds in flight, the fitted modules;
//! - the Horde: its men and the dog, the biker (`riders`), its vehicles ([`crate::horde::KINDS`]), its structures
//!   whole and in their second state (`[tank_model] structures`: the cage open, the mast fallen, the depot destroyed);
//! - the factions' stand-ins (design/fazioni.md 5): the men of each faction's `militia` (data/base/factions.toml), our
//!   models or the Horde's in its clothes (its `wear`, else its colour on `[soldier_model] faction_mats`), as the game
//!   tints them.
//!
//! Each is drawn as in play: a vehicle put together by the game's own [`spawn_unit`] (its parts, its tracks laid round
//! the wheels), a soldier from his scene with only the near body shown, flat-shaded, his clips played whole; F12 turns
//! the pixel filter on and off as in play ([`super::pixel_units`]), the models drawn in its pass. On screen: the
//! model's name, its file and its triangles (what is drawn: the near body, the laid track shoes).
//!
//! Keys: ← → (or A, D) the model before or after; drag with the left button to turn round it, the wheel to come
//! closer; C the next clip of a soldier (fermo, corsa, sparo, morti, resa, guida, then the others), Space plays it
//! again; F12 the pixel filter; M stops or starts what moves on a vehicle (its turret turning, a drone's rotors);
//! Esc closes.
//!
//! `RUSTLINE_VISORE_FOTO=<folder>`: the photos of the proof (a soldier of ours, one of our vehicles, one of the Horde's,
//! each with the filter on and off), then exit; with `RUSTLINE_VISORE_MODELLI=<a,b,...>` the models of those files
//! (`orda_gabbia` for models/orda_gabbia.glb) instead, and with `RUSTLINE_VISORE_DISTANZA=<m>` from the game's camera
//! at that distance; `RUSTLINE_VISORE_MOVIMENTO=1` keeps what moves on a vehicle moving in the photos.
//! `RUSTLINE_VISORE_PASSI=<folder>`: the mech's walk strips instead (walk_strips.rs). A mech on the stand stands on its
//! legs ([`walk_mechs`]).

use std::{
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
};

use bevy::{
    animation::graph::AnimationNodeIndex,
    app::AppExit,
    asset::AssetPlugin,
    camera::primitives::Aabb,
    gltf::{Gltf, GltfMaterialName},
    input::mouse::{AccumulatedMouseMotion, AccumulatedMouseScroll},
    prelude::*,
    render::view::screenshot::{Screenshot, save_to_disk},
    world_serialization::WorldAssetRoot,
};

use super::{
    camera::RtsCamera,
    pixel_units::{PixelUnits, PixelUnitsPlugin},
    vehicle_model::{MovingPart, VehicleModels, build_vehicle_models, module_path, spawn_unit, walk_mechs},
};
use crate::config::GameConfig;

/// How a model is put on the stand.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// A vehicle by the contract (HULL, TURRET, GUN, wheels and tracks), put together as in play.
    Vehicle,
    /// A man or a beast with clips, his near body shown.
    Figure,
    /// Anything else (a weapon, a round, a module): its scene as it is.
    Thing,
}

/// One model of the list.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    /// Its group on screen («Nostri / mezzi», «Orda / predoni», «Fazioni / coloni» ...).
    pub group: String,
    /// The keys of the values file that name it («light», «c75, c105»).
    pub key: String,
    /// The asset path (`models/orda_carro.glb`).
    pub path: String,
    /// How it is drawn.
    pub kind: Kind,
    /// A faction's clothes: these materials, by name, in these colours (0xRRGGBB); empty for the model's own.
    pub wear: Vec<(String, u32)>,
    /// Drawn as the player's: a Rats' hull in the player's colours (the «Nostri» groups,
    /// [`super::vehicle_model::Paint::Players`]); the factions' groups show it as the Rats build it.
    pub players: bool,
}

/// A faction's men as the viewer shows them (data/base/factions.toml).
#[derive(Clone, Debug, PartialEq)]
pub struct FactionMen {
    /// Its id (`coloni`).
    pub id: String,
    /// What its men wear: materials, by name, in these colours (0xRRGGBB); empty for the models' own clothes.
    pub wear: Vec<(String, u32)>,
    /// The roles of its men, each once, in the order of its `militia` (its `figure` when it has none).
    pub roles: Vec<String>,
}

/// The soldiers' and beasts' roles of the Horde among `[soldier_model] models`.
fn horde_man(role: &str) -> bool {
    role.starts_with("r_") || role == "dog"
}

/// Each faction of data/base/factions.toml (the text given) with its men: the roles of its `militia`, and what they
/// wear: the `wear` colours when it has them (an empty `wear`: their own clothes), else its `colour` shaded on
/// `faction_mats` (as the game tints them, soldier_model.rs `tint_faction_men`).
///
/// ```
/// use std::collections::HashMap;
/// let text = "[faction.a]\ncolour = \"#102030\"\nfigure = \"rifle\"\n\
///             [faction.b]\ncolour = \"#FFFFFF\"\nmilitia = [\"mg\", \"mg\", \"at\"]\nwear = { \"VC.helmet\" = \"#00FF00\" }\n";
/// let shades: HashMap<String, f32> = [("VC.uniform".to_string(), 0.5)].into();
/// let f = rustline::presentation::visore::faction_wear(text, &shades);
/// assert_eq!((f[0].id.as_str(), f[0].wear.clone(), f[0].roles.clone()), ("a", vec![("VC.uniform".to_string(), 0x081018)], vec!["rifle".to_string()]));
/// assert_eq!((f[1].wear.clone(), f[1].roles.clone()), (vec![("VC.helmet".to_string(), 0x00FF00)], vec!["mg".to_string(), "at".to_string()]));
/// ```
pub fn faction_wear(text: &str, shades: &HashMap<String, f32>) -> Vec<FactionMen> {
    let hex = |s: &str| u32::from_str_radix(s.trim_start_matches('#'), 16).ok();
    let Ok(v) = text.parse::<toml::Table>() else { return Vec::new() };
    let Some(all) = v.get("faction").and_then(|f| f.as_table()) else { return Vec::new() };
    let mut out = Vec::new();
    for (id, f) in all {
        let Some(col) = f.get("colour").and_then(|c| c.as_str()).and_then(hex) else { continue };
        let mut wear: Vec<(String, u32)> = match f.get("wear").and_then(|w| w.as_table()) {
            Some(w) => w.iter().filter_map(|(k, c)| c.as_str().and_then(hex).map(|c| (k.clone(), c))).collect(),
            None => shades
                .iter()
                .map(|(k, s)| {
                    let ch = |sh: u32| ((((col >> sh) & 0xFF) as f32 * s).round().clamp(0.0, 255.0) as u32) << sh;
                    (k.clone(), ch(16) | ch(8) | ch(0))
                })
                .collect(),
        };
        wear.sort();
        let mut roles: Vec<String> = Vec::new();
        let militia = f.get("militia").and_then(|m| m.as_array()).into_iter().flatten().filter_map(|r| r.as_str());
        for r in militia.chain(f.get("figure").and_then(|r| r.as_str())) {
            if !roles.iter().any(|k| k == r) {
                roles.push(r.to_string());
            }
        }
        if f.get("militia").and_then(|m| m.as_array()).is_some_and(|m| !m.is_empty())
            && let Some(fig) = f.get("figure").and_then(|r| r.as_str())
            && !f.get("militia").and_then(|m| m.as_array()).into_iter().flatten().any(|r| r.as_str() == Some(fig))
        {
            // the figure only stands for a faction with no militia
            roles.retain(|r| r != fig);
        }
        out.push(FactionMen { id: id.clone(), wear, roles });
    }
    out
}

/// Every model the game draws, from its values file and the factions' clothes ([`faction_wear`]), in the viewer's
/// order: ours (soldiers, vehicles, weapons, rounds, modules), the Horde's (men, vehicles), the factions' stand-ins. A
/// file named by several keys of one group is shown once, with all its keys; a file already shown in another group is
/// not shown again.
pub fn catalogue(cfg: &GameConfig, factions: &[FactionMen]) -> Vec<Entry> {
    let m = &cfg.tank_model;
    let soldiers = &cfg.soldier_model.models;
    let sorted = |map: &HashMap<String, String>| -> Vec<(String, String)> {
        let mut v: Vec<(String, String)> = map.iter().map(|(k, p)| (k.clone(), p.clone())).collect();
        v.sort();
        v
    };
    let mut out: Vec<Entry> = Vec::new();
    let mut add = |group: &str, key: &str, path: &str, kind: Kind, wear: Vec<(String, u32)>| {
        if path.is_empty() {
            return;
        }
        if !group.starts_with("Fazioni")
            && let Some(e) = out.iter_mut().find(|e| e.path == path && e.wear.is_empty())
        {
            if e.group == group {
                e.key = format!("{}, {key}", e.key);
            }
            return;
        }
        let players = group.starts_with("Nostri");
        out.push(Entry { group: group.into(), key: key.into(), path: path.into(), kind, wear, players });
    };
    for (k, p) in sorted(soldiers).iter().filter(|(k, _)| !horde_man(k)) {
        add("Nostri / soldati", k, p, Kind::Figure, Vec::new());
    }
    add("Nostri / mezzi", "comando", &m.model, Kind::Vehicle, Vec::new());
    for (k, p) in sorted(&m.models) {
        add("Nostri / mezzi", &format!("scafo {k}"), &p, Kind::Vehicle, Vec::new());
    }
    for (k, p) in sorted(&m.wrecks) {
        add("Nostri / mezzi", &format!("relitto {k}"), &p, Kind::Vehicle, Vec::new());
    }
    for (k, p) in sorted(&cfg.infantry.ride.model) {
        add("Nostri / mezzi", &k, &p, Kind::Vehicle, Vec::new());
    }
    for (k, p) in sorted(&m.units).iter().filter(|(k, _)| !crate::horde::KINDS.contains(&k.as_str())) {
        add("Nostri / mezzi", k, p, Kind::Vehicle, Vec::new());
    }
    for (k, p) in sorted(&m.weapon_models) {
        add("Nostri / armi", &k, &p, Kind::Thing, Vec::new());
    }
    for (k, p) in sorted(&m.projectile_models) {
        add("Proiettili", &k, &p, Kind::Thing, Vec::new());
    }
    let mut modules: Vec<(&String, &super::tank_view::ModuleCfg)> = m.modules.iter().collect();
    modules.sort_by_key(|(k, _)| k.as_str());
    for (k, md) in modules {
        add("Nostri / moduli", k, &module_path(&md.model, &m.model), Kind::Thing, Vec::new());
    }
    for (k, p) in sorted(soldiers).iter().filter(|(k, _)| horde_man(k)) {
        add("Orda / predoni", k, p, Kind::Figure, Vec::new());
    }
    for (k, p) in sorted(&m.riders) {
        add("Orda / predoni", &format!("pilota {k}"), &p, Kind::Figure, Vec::new());
    }
    for kind in crate::horde::KINDS {
        if let Some(p) = m.units.get(kind) {
            add("Orda / mezzi", kind, p, Kind::Vehicle, Vec::new());
        }
    }
    for (k, p) in sorted(&m.structures) {
        add("Orda / strutture", &k, &p, Kind::Thing, Vec::new());
    }
    for (k, p) in sorted(&m.banners) {
        if k.starts_with("bandiera") {
            for id in factions.iter().map(|f| f.id.as_str()).chain(["orda"]) {
                add("Fazioni / bandiera", &format!("{k} {id}"), &p, Kind::Thing, Vec::new());
            }
        } else {
            add("Orda / strutture", &k, &p, Kind::Thing, Vec::new());
        }
    }
    for (k, p) in sorted(&m.merchants) {
        add("Mercanti / mezzi", &k, &p, Kind::Vehicle, Vec::new());
    }
    for (k, p) in sorted(&cfg.soldier_model.merchants) {
        add("Mercanti / uomini", &k, &p, Kind::Figure, Vec::new());
    }
    for f in factions {
        for role in &f.roles {
            if let Some(p) = soldiers.get(role) {
                add(&format!("Fazioni / {}", f.id), &format!("controfigura {role}"), p, Kind::Figure, f.wear.clone());
            }
        }
    }
    // the factions' own models, each faction's in groups of their own after its stand-ins (the stand-ins' group holds
    // only its militia's roles: tests/model_viewer.rs)
    let by_faction = |map: &HashMap<String, HashMap<String, String>>| -> Vec<(String, String, String)> {
        let mut v: Vec<(String, String, String)> =
            map.iter().flat_map(|(f, m)| m.iter().map(move |(k, p)| (f.clone(), k.clone(), p.clone()))).collect();
        v.sort();
        v
    };
    for (f, k, p) in by_faction(&cfg.soldier_model.faction_men) {
        add(&format!("Fazioni / {f} / uomini"), &k, &p, Kind::Figure, Vec::new());
    }
    for (f, k, p) in by_faction(&m.faction_vehicles) {
        add(&format!("Fazioni / {f} / mezzi"), &k, &p, Kind::Vehicle, Vec::new());
    }
    for (f, k, p) in by_faction(&m.faction_things) {
        add(&format!("Fazioni / {f} / oggetti"), &k, &p, Kind::Thing, Vec::new());
    }
    out
}

/// The clips in the order the C key walks them: stand, run, fire, the deaths, the surrender, the ride, then the rest.
const CLIP_ORDER: [&str; 8] = ["idle", "run", "fire", "death_1", "death_2", "death_3", "resa", "guida"];

/// A clip's name on screen.
///
/// ```
/// use rustline::presentation::visore::clip_label;
/// assert_eq!(clip_label("idle"), "fermo");
/// assert_eq!(clip_label("death_2"), "morte 2");
/// assert_eq!(clip_label("wave"), "wave");
/// ```
pub fn clip_label(name: &str) -> String {
    match name {
        "idle" => "fermo".into(),
        "run" => "corsa".into(),
        "walk" => "cammina".into(),
        "fire" => "sparo".into(),
        "aim" => "mira".into(),
        "reload" => "ricarica".into(),
        "hit" => "colpito".into(),
        "crouch" => "accovacciato".into(),
        "crouch_aim" => "accovacciato, mira".into(),
        "crouch_walk" => "accovacciato, cammina".into(),
        "resa" => "resa".into(),
        "guida" => "guida".into(),
        n => match n.strip_prefix("death_") {
            Some(k) => format!("morte {k}"),
            None => n.into(),
        },
    }
}

/// A model's clips in the C key's order ([`CLIP_ORDER`], then the others by name).
///
/// ```
/// use rustline::presentation::visore::clip_order;
/// let o = clip_order(vec!["walk".into(), "fire".into(), "idle".into(), "aim".into()]);
/// assert_eq!(o, vec!["idle", "fire", "aim", "walk"]);
/// ```
pub fn clip_order(mut names: Vec<String>) -> Vec<String> {
    names.sort_by_key(|n| (CLIP_ORDER.iter().position(|o| o == n).unwrap_or(CLIP_ORDER.len()), n.clone()));
    names
}

/// The nodes a soldier's model keeps for the far view: not shown on the stand (the game shows them only far away).
fn far_node(name: &str) -> bool {
    name.ends_with("_LOD1") || name.ends_with("_LOD2")
}

/// Whether a node is a flag's cloth (`TELO.<faction>`, and its meshes under it) of another faction than `shown`.
///
/// ```
/// use rustline::presentation::visore::other_cloth;
/// assert!(other_cloth("TELO.ratti", "coloni") && !other_cloth("TELO.coloni.001", "coloni") && !other_cloth("asta", "coloni"));
/// ```
pub fn other_cloth(name: &str, shown: &str) -> bool {
    name.strip_prefix("TELO.").is_some_and(|rest| rest.split('.').next() != Some(shown))
}

/// Whether a clip loops on the stand (a death, a hit or the surrender plays once and holds).
fn loops(name: &str) -> bool {
    !(name.starts_with("death") || name == "hit" || name == "resa")
}

/// How the model on the stand stands.
#[derive(Clone, Debug, PartialEq)]
pub enum ShowState {
    /// Its file is being read.
    Loading,
    /// Its scene is spawned, waiting for its nodes.
    Spawned,
    /// On the stand.
    Ready,
    /// It cannot be shown: why.
    Failed(String),
}

/// The model on the stand.
#[derive(Debug)]
pub struct Shown {
    /// Its index in the list.
    pub index: usize,
    /// The stand's root entity, holding the model.
    pub root: Entity,
    /// How it stands.
    pub state: ShowState,
    /// Its clips (name, node of its graph), in the C key's order.
    pub clips: Vec<(String, AnimationNodeIndex)>,
    /// The clip playing.
    pub clip: usize,
    /// Its animation player.
    pub player: Option<Entity>,
    /// Its triangles drawn.
    pub tris: usize,
    /// Its centre and radius on the stand, once its bounds are known.
    pub bounds: Option<(Vec3, f32)>,
    /// A vehicle's turret frame (the mech's torso), which the stand turns ([`StandMotion`]).
    pub turret: Option<Entity>,
}

/// The viewer: the list, the model asked for, the one on the stand.
#[derive(Resource)]
pub struct Visore {
    /// Every model ([`catalogue`]).
    pub list: Vec<Entry>,
    /// The model asked for.
    pub index: usize,
    /// The model on the stand.
    pub shown: Option<Shown>,
    /// Each file asked for once.
    pub handles: HashMap<String, Handle<Gltf>>,
    /// The soldiers' files whose meshes are flat-shaded already.
    flat: HashSet<String>,
}

impl Visore {
    /// The viewer on `list`, its first model asked for.
    pub fn new(list: Vec<Entry>) -> Self {
        Self { list, index: 0, shown: None, handles: HashMap::new(), flat: HashSet::new() }
    }

    /// The model `by` places after (or before) the one asked for, round the list.
    pub fn step(&mut self, by: i32) {
        let n = self.list.len().max(1) as i32;
        self.index = (self.index as i32 + by).rem_euclid(n) as usize;
    }
}

/// The stand's root.
#[derive(Component)]
pub struct StandRoot;

/// What a mesh of the stand lets through, so it is drawn in the pixel filter's pass as the units are (aids.rs
/// `units_after_twins`): nothing to see.
const STAND_TRANSMISSION: f32 = 1e-4;

/// The viewer's model systems, without window or camera: the files asked for, the model asked for put on the stand
/// (a vehicle by [`spawn_unit`], a figure or a thing from its scene), its clips, its triangles. Needs the assets, the
/// glTF, the scenes, the meshes and the animation plugins, a [`GameConfig`] and a [`Visore`].
pub struct VisoreCorePlugin;

impl Plugin for VisoreCorePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<VehicleModels>()
            .init_resource::<TriCache>()
            .add_systems(Startup, ask_models)
            .add_systems(Update, (build_vehicle_models, show_model, rig_figure, cache_tris, count_tris).chain())
            .add_systems(Update, walk_mechs.after(show_model));
    }
}

/// Every file of the list asked for at once (a small model each); the vehicles' to the game's reader too.
fn ask_models(server: Res<AssetServer>, mut v: ResMut<Visore>, mut models: ResMut<VehicleModels>) {
    let list = v.list.clone();
    for e in &list {
        let h = v.handles.entry(e.path.clone()).or_insert_with(|| server.load(e.path.clone())).clone();
        if e.kind == Kind::Vehicle {
            models.asked.entry(e.path.clone()).or_insert(h);
        }
    }
}

/// The model asked for on the stand: the one before goes; once its file is read, a vehicle is put together as in
/// play, a figure or a thing gets its scene.
#[allow(clippy::too_many_arguments)]
fn show_model(
    mut commands: Commands,
    server: Res<AssetServer>,
    mut v: ResMut<Visore>,
    models: Res<VehicleModels>,
    gltfs: Res<Assets<Gltf>>,
    gmeshes: Res<Assets<bevy::gltf::GltfMesh>>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    let want = v.index;
    if v.shown.as_ref().is_none_or(|s| s.index != want) {
        if let Some(s) = v.shown.take() {
            commands.entity(s.root).despawn();
        }
        let root = commands.spawn((StandRoot, Transform::IDENTITY, Visibility::default())).id();
        v.shown = Some(Shown { index: want, root, state: ShowState::Loading, clips: Vec::new(), clip: 0, player: None, tris: 0, bounds: None, turret: None });
    }
    let Some(e) = v.list.get(want).cloned() else { return };
    let Some(h) = v.handles.get(&e.path).cloned() else { return };
    let Some(shown) = v.shown.as_ref() else { return };
    if shown.state != ShowState::Loading {
        return;
    }
    let root = shown.root;
    if server.load_state(&h).is_failed() || models.failed.contains(&e.path) {
        if let Some(s) = v.shown.as_mut() {
            s.state = ShowState::Failed(format!("{} non si legge", e.path));
        }
        return;
    }
    match e.kind {
        Kind::Vehicle => {
            let p = if e.players { models.for_player(&e.path) } else { models.built.get(&e.path) };
            let (Some(p), Some(mat)) = (p, models.material.clone()) else { return };
            let (turret, _) = spawn_unit(&mut commands, root, p, &mat, ());
            if let Some(s) = v.shown.as_mut() {
                s.state = ShowState::Ready;
                s.turret = Some(turret);
            }
        }
        Kind::Figure | Kind::Thing => {
            if !server.is_loaded_with_dependencies(&h) {
                return;
            }
            let Some(gltf) = gltfs.get(&h) else { return };
            // a figure's faces drawn flat, as the game draws them (soldier_model.rs `fit_soldier_models`)
            if e.kind == Kind::Figure && v.flat.insert(e.path.clone()) {
                for p in gltf.meshes.iter().filter_map(|m| gmeshes.get(m)).flat_map(|m| m.primitives.iter()) {
                    if let Some(mut mesh) = meshes.get_mut(&p.mesh)
                        && mesh.try_duplicate_vertices().is_ok()
                    {
                        let _ = mesh.try_compute_flat_normals();
                    }
                }
            }
            let Some(scene) = gltf.default_scene.clone().or_else(|| gltf.scenes.first().cloned()) else {
                if let Some(s) = v.shown.as_mut() {
                    s.state = ShowState::Failed(format!("{} non ha una scena", e.path));
                }
                return;
            };
            let fig = commands.spawn((WorldAssetRoot(scene), Transform::IDENTITY, Visibility::default())).id();
            commands.entity(root).add_child(fig);
            if let Some(s) = v.shown.as_mut() {
                s.state = ShowState::Spawned;
            }
        }
    }
}

/// A scene on the stand, once its nodes are in: the far bodies hidden, a faction's clothes put on, its clips set up
/// and the first played.
#[allow(clippy::too_many_arguments)]
fn rig_figure(
    mut commands: Commands,
    mut v: ResMut<Visore>,
    gltfs: Res<Assets<Gltf>>,
    mut graphs: ResMut<Assets<AnimationGraph>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    kids: Query<&Children>,
    names: Query<&Name>,
    mut players: Query<&mut AnimationPlayer>,
    mut vis: Query<&mut Visibility>,
    mut mats: Query<(&GltfMaterialName, &mut MeshMaterial3d<StandardMaterial>)>,
    meshes: Query<(), With<Mesh3d>>,
) {
    let Some(shown) = v.shown.as_ref() else { return };
    if shown.state != ShowState::Spawned {
        return;
    }
    let root = shown.root;
    let Some(e) = v.list.get(shown.index).cloned() else { return };
    if !kids.iter_descendants(root).any(|d| meshes.contains(d)) {
        return;
    }
    let player = kids.iter_descendants(root).find(|d| players.contains(*d));
    let cloth = if e.group == "Fazioni / bandiera" { e.key.rsplit(' ').next().unwrap_or_default().to_string() } else { String::new() };
    for d in kids.iter_descendants(root) {
        if names.get(d).is_ok_and(|n| far_node(n.as_str()) || (!cloth.is_empty() && other_cloth(n.as_str(), &cloth)))
            && let Ok(mut vv) = vis.get_mut(d)
        {
            *vv = Visibility::Hidden;
        }
    }
    if !e.wear.is_empty() {
        let mut made: HashMap<String, Handle<StandardMaterial>> = HashMap::new();
        for d in kids.iter_descendants(root) {
            let Ok((name, mut mm)) = mats.get_mut(d) else { continue };
            let Some((_, rgb)) = e.wear.iter().find(|(k, _)| *k == name.0) else { continue };
            let h = made
                .entry(name.0.clone())
                .or_insert_with(|| {
                    let mut m = materials.get(mm.0.id()).cloned().unwrap_or_default();
                    m.base_color = super::tank_view::rgb(*rgb);
                    materials.add(m)
                })
                .clone();
            mm.0 = h;
        }
    }
    let mut clips = Vec::new();
    if let (Some(p), Some(gltf)) = (player, v.handles.get(&e.path).and_then(|h| gltfs.get(h))) {
        let mut graph = AnimationGraph::new();
        let root_node = graph.root;
        for n in clip_order(gltf.named_animations.keys().map(|k| k.to_string()).collect()) {
            if let Some(clip) = gltf.named_animations.get(n.as_str()) {
                let node = graph.add_clip(clip.clone(), 1.0, root_node);
                clips.push((n, node));
            }
        }
        commands.entity(p).insert(AnimationGraphHandle(graphs.add(graph)));
        if let (Ok(mut pl), Some((n, node))) = (players.get_mut(p), clips.first()) {
            let a = pl.play(*node);
            if loops(n) {
                a.repeat();
            }
        }
    }
    if let Some(s) = v.shown.as_mut() {
        s.clips = clips;
        s.clip = 0;
        s.player = player;
        s.state = ShowState::Ready;
    }
}

/// Plays clip `i` of the model on the stand from its start (none: nothing).
fn play_clip(s: &mut Shown, i: usize, players: &mut Query<&mut AnimationPlayer>) {
    let (Some(p), Some((n, node))) = (s.player, s.clips.get(i)) else { return };
    let Ok(mut pl) = players.get_mut(p) else { return };
    pl.stop_all();
    let a = pl.play(*node);
    if loops(n) {
        a.repeat();
    }
    a.replay();
    s.clip = i;
}

/// The triangles of a mesh, while its data are still in the main world (a vehicle's parts keep them only in the render
/// world, vehicle_model.rs).
fn triangles(mesh: &Mesh) -> Option<usize> {
    match mesh.try_indices_option().ok()? {
        Some(i) => Some(i.len() / 3),
        None => Some(mesh.try_attribute(Mesh::ATTRIBUTE_POSITION).ok()?.len() / 3),
    }
}

/// Each mesh's triangles, read the frame it is made (before the render world takes its data).
#[derive(Resource, Default)]
pub struct TriCache(HashMap<AssetId<Mesh>, usize>);

/// Every new mesh's triangles into [`TriCache`].
fn cache_tris(meshes: Res<Assets<Mesh>>, mut cache: ResMut<TriCache>) {
    for (id, m) in meshes.iter() {
        if !cache.0.contains_key(&id)
            && let Some(n) = triangles(m)
        {
            cache.0.insert(id, n);
        }
    }
}

/// The model on the stand: its triangles drawn (the far bodies left out) and every material it is drawn with sent to
/// the pixel filter's pass.
fn count_tris(
    mut v: ResMut<Visore>,
    kids: Query<&Children>,
    parents: Query<&ChildOf>,
    names: Query<&Name>,
    drawn: Query<(Entity, &Mesh3d, Option<&MeshMaterial3d<StandardMaterial>>)>,
    cache: Res<TriCache>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let Some(s) = v.shown.as_mut() else { return };
    if s.state != ShowState::Ready {
        return;
    }
    let mut n = 0;
    for d in kids.iter_descendants(s.root) {
        let Ok((e, m, mat)) = drawn.get(d) else { continue };
        if std::iter::once(e).chain(parents.iter_ancestors(e)).any(|a| names.get(a).is_ok_and(|n| far_node(n.as_str()))) {
            continue;
        }
        n += cache.0.get(&m.0.id()).copied().unwrap_or(0);
        if let Some(mat) = mat
            && materials.get(mat.0.id()).is_some_and(|m| m.alpha_mode == AlphaMode::Opaque && m.specular_transmission <= 0.0)
            && let Some(mut m) = materials.get_mut(mat.0.id())
        {
            m.specular_transmission = STAND_TRANSMISSION;
        }
    }
    s.tris = n;
}

// ---- the window: the camera round the stand, the keys, the text, the photos -----------------------------------------

/// The camera round the stand: its turn, its height (radians over the ground) and its distance, the point it looks at.
#[derive(Component)]
pub(crate) struct Orbit {
    pub(crate) yaw: f32,
    pub(crate) pitch: f32,
    pub(crate) dist: f32,
    pub(crate) at: Vec3,
}

/// The stand's floor (hidden where the walk strips lay a ground of their own: walk_strips.rs).
#[derive(Component)]
pub(crate) struct StandFloor;

/// The text on screen.
#[derive(Component)]
struct StandText;

/// The photo run's state (`RUSTLINE_VISORE_FOTO`).
#[derive(Resource, Default)]
struct PhotoRun {
    /// The folder, none outside the photo run.
    dir: Option<PathBuf>,
    /// The models to photograph (indices of the list), the one at, its step, real seconds the step began.
    picks: Vec<usize>,
    at: usize,
    step: u8,
    t0: f32,
}

/// The models of the proof's photos, by file: a soldier of ours, one of our vehicles, one of the Horde's (the first
/// of the group when the file is not in the list).
const PHOTO_FILES: [(&str, &str); 3] =
    [("models/soldato_fuciliere.glb", "Nostri / soldati"), ("models/alleato_carro.glb", "Nostri / mezzi"), ("models/orda_carro.glb", "Orda / mezzi")];

/// The viewer in a window of its own, on the values file `cfg` and the game's folder `root`; returns when the window
/// closes.
pub fn run(cfg: GameConfig, root: &Path) -> AppExit {
    let factions = std::fs::read_to_string(root.join(&cfg.data.dir).join("base/factions.toml")).unwrap_or_default();
    let list = catalogue(&cfg, &faction_wear(&factions, &cfg.soldier_model.faction_mats));
    let mut window = cfg.window.clone();
    window.title = "Rustline / Visore modelli (sviluppo)".into();
    let mut app = App::new();
    app.add_plugins(
        DefaultPlugins
            .set(super::window_plugin(&window))
            .set(bevy::render::RenderPlugin { render_creation: super::recover::gpu_settings().into(), ..default() })
            .set(AssetPlugin { file_path: root.join("assets").to_string_lossy().into_owned(), ..default() }),
    );
    // the pixel filter as the game has it: its shader built in, the map's material kinds it looks for
    super::shaders::embed(&mut app);
    app.init_asset::<super::fog_view::FogMat>().init_asset::<super::voxel_render::VoxelMaterial>();
    let photos = std::env::var_os("RUSTLINE_VISORE_FOTO").map(PathBuf::from);
    let picks = match std::env::var("RUSTLINE_VISORE_MODELLI") {
        Ok(names) => names
            .split(',')
            .filter_map(|n| list.iter().position(|e| e.path == format!("models/{}.glb", n.trim()) && e.wear.is_empty()))
            .collect(),
        Err(_) => PHOTO_FILES
            .iter()
            .filter_map(|(f, g)| list.iter().position(|e| e.path == *f && e.wear.is_empty()).or_else(|| list.iter().position(|e| e.group == *g)))
            .collect(),
    };
    // `RUSTLINE_VISORE_PASSI=<folder>`: the mech's walk strips (walk_strips.rs) instead of the stand
    let strips = std::env::var_os("RUSTLINE_VISORE_PASSI").map(PathBuf::from);
    let mut visore = Visore::new(list);
    if strips.is_some()
        && let Some(i) = visore.list.iter().position(|e| e.path == "models/ratti_mech.glb")
    {
        visore.index = i;
    }
    if let Some(dir) = strips.clone() {
        app.add_plugins(super::walk_strips::WalkStripsPlugin(dir));
    }
    app.insert_resource(cfg)
        .insert_resource(visore)
        .insert_resource(StandMotion { on: strips.is_none() && (photos.is_none() || std::env::var_os("RUSTLINE_VISORE_MOVIMENTO").is_some()) })
        .insert_resource(PhotoRun { dir: photos, picks, ..default() })
        .insert_resource(ClearColor(Color::srgb(0.53, 0.62, 0.70)))
        .add_plugins((VisoreCorePlugin, PixelUnitsPlugin, super::recover::RecoverPlugin))
        .add_systems(Startup, spawn_stand)
        .add_systems(Update, (stand_keys, frame_model, move_stand, orbit_camera, write_text).chain().after(count_tris))
        .add_systems(Last, drive_photos);
    app.run()
}

/// The camera (as the game's: its transmissive pass, its depth readable, no tonemapping), the sun and the sky's
/// light, the ground, the text.
fn spawn_stand(mut commands: Commands, cfg: Res<GameConfig>, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>) {
    let r = &cfg.render;
    let lights = super::voxel_render::Lights::of(r, None);
    let lin = super::voxel_render::linear_rgb;
    let hemi = lin(lights.hemi_sky).lerp(lin(lights.hemi_ground), 0.5);
    let orbit = Orbit { yaw: 0.7, pitch: 0.45, dist: 12.0, at: Vec3::new(0.0, 1.0, 0.0) };
    commands.spawn((
        Camera3d {
            depth_texture_usages: (bevy::render::render_resource::TextureUsages::RENDER_ATTACHMENT
                | bevy::render::render_resource::TextureUsages::TEXTURE_BINDING
                | bevy::render::render_resource::TextureUsages::COPY_SRC)
                .into(),
            ..default()
        },
        Projection::Perspective(PerspectiveProjection { fov: cfg.camera.fov_deg.to_radians(), ..default() }),
        Msaa::Off,
        bevy::core_pipeline::tonemapping::Tonemapping::None,
        bevy::pbr::ScreenSpaceTransmission { steps: 0, ..default() },
        bevy::core_pipeline::tonemapping::DebandDither::Disabled,
        bevy::camera::Exposure { ev100: -(1.2f32.log2()) },
        bevy::light::AmbientLight {
            color: Color::LinearRgba(LinearRgba::from_vec3(hemi)),
            brightness: lights.hemi_k / std::f32::consts::PI,
            affects_lightmapped_meshes: true,
        },
        Transform::from_xyz(8.0, 6.0, 8.0).looking_at(orbit.at, Vec3::Y),
        RtsCamera { focus: Vec2::ZERO, focus_y: 0.0, yaw: 0.0, yaw_target: 0.0, dist: orbit.dist },
        orbit,
    ));
    let sun = Vec3::from(r.sun_dir).normalize();
    commands.spawn((
        DirectionalLight {
            color: Color::LinearRgba(LinearRgba::from_vec3(lin(lights.sun_color))),
            illuminance: lights.sun_k,
            shadow_maps_enabled: true,
            ..default()
        },
        Transform::from_translation(sun * 50.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));
    commands.spawn((
        StandFloor,
        Mesh3d(meshes.add(Cylinder::new(9.0, 0.1))),
        MeshMaterial3d(materials.add(StandardMaterial { base_color: Color::srgb(0.62, 0.55, 0.42), perceptual_roughness: 1.0, reflectance: 0.0, ..default() })),
        Transform::from_xyz(0.0, -0.05, 0.0),
    ));
    commands.spawn((
        Text::new(""),
        TextFont { font_size: bevy::text::FontSize::Px(18.0), ..default() },
        TextColor(Color::srgb(1.0, 1.0, 0.95)),
        Node { position_type: PositionType::Absolute, top: Val::Px(12.0), left: Val::Px(14.0), ..default() },
        BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.55)),
        StandText,
    ));
}

/// The keys: the model before or after, the next clip, the clip again, Esc to close.
fn stand_keys(
    keys: Res<ButtonInput<KeyCode>>,
    photos: Res<PhotoRun>,
    mut motion: ResMut<StandMotion>,
    mut v: ResMut<Visore>,
    mut players: Query<&mut AnimationPlayer>,
    mut exit: MessageWriter<AppExit>,
) {
    if photos.dir.is_some() {
        return;
    }
    if keys.just_pressed(KeyCode::Escape) {
        exit.write(AppExit::Success);
    }
    if keys.any_just_pressed([KeyCode::ArrowRight, KeyCode::KeyD]) {
        v.step(1);
    }
    if keys.any_just_pressed([KeyCode::ArrowLeft, KeyCode::KeyA]) {
        v.step(-1);
    }
    if keys.just_pressed(KeyCode::KeyM) {
        motion.on = !motion.on;
    }
    let Some(s) = v.shown.as_mut() else { return };
    if keys.just_pressed(KeyCode::KeyC) && !s.clips.is_empty() {
        let i = (s.clip + 1) % s.clips.len();
        play_clip(s, i, &mut players);
    }
    if keys.just_pressed(KeyCode::Space) {
        let i = s.clip;
        play_clip(s, i, &mut players);
    }
}

/// Whether what moves on a vehicle on the stand moves (M; still in the photo run, so its photos stay as they were).
#[derive(Resource)]
pub struct StandMotion {
    /// It moves.
    pub on: bool,
}

/// How fast the stand turns a rotor (radians a second) and how far and how fast it swings a turret round (radians,
/// radians a second): enough to see them work, not a rule of play.
const ROTOR_SPIN: f32 = 30.0;
const TURRET_SWING: (f32, f32) = (1.2, 0.5);

/// What moves on the vehicle on the stand: each rotor turning about its own upright (the drone's, design/ratti-nuove-
/// unita.md §5; the front left and back right one way, the other two the other), the turret or the mech's torso
/// swinging round and back; at rest again when [`StandMotion`] is off.
fn move_stand(
    time: Res<Time>,
    motion: Res<StandMotion>,
    v: Res<Visore>,
    mut parts: Query<(&MovingPart, &mut Transform)>,
    mut frames: Query<&mut Transform, Without<MovingPart>>,
) {
    let t = if motion.on { time.elapsed_secs() } else { 0.0 };
    for (m, mut at) in &mut parts {
        if m.name.starts_with("ROTOR.") {
            let way = if matches!(m.name.as_str(), "ROTOR.L.1" | "ROTOR.R.2") { 1.0 } else { -1.0 };
            at.rotation = m.rest.rotation * Quat::from_rotation_y(way * ROTOR_SPIN * t);
        }
    }
    if let Some(mut at) = v.shown.as_ref().and_then(|s| s.turret).and_then(|e| frames.get_mut(e).ok()) {
        at.rotation = Quat::from_rotation_y(TURRET_SWING.0 * (TURRET_SWING.1 * t).sin());
    }
}

/// The model on the stand, once its bounds are known: the camera looks at its middle from a distance that holds it;
/// with `RUSTLINE_VISORE_DISTANZA=<m>`, from the game's camera instead: that far, at the pitch the game gives that
/// distance (`[camera]` pitch_near_deg at dist_min_m to pitch_far_deg at dist_max_m), on the model's front quarter.
fn frame_model(
    cfg: Res<GameConfig>,
    mut v: ResMut<Visore>,
    kids: Query<&Children>,
    boxes: Query<(&GlobalTransform, &Aabb, &InheritedVisibility)>,
    mut cams: Query<(&mut Orbit, &Projection)>,
) {
    let v = &mut *v;
    let Some(s) = v.shown.as_mut() else { return };
    if s.state != ShowState::Ready || s.bounds.is_some() {
        return;
    }
    let (mut lo, mut hi) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
    for d in kids.iter_descendants(s.root) {
        let Ok((g, b, iv)) = boxes.get(d) else { continue };
        if !iv.get() {
            continue;
        }
        for i in 0..8 {
            let c = Vec3::new(if i & 1 == 0 { -1.0 } else { 1.0 }, if i & 2 == 0 { -1.0 } else { 1.0 }, if i & 4 == 0 { -1.0 } else { 1.0 });
            let p = g.transform_point(Vec3::from(b.center) + Vec3::from(b.half_extents) * c);
            lo = lo.min(p);
            hi = hi.max(p);
        }
    }
    if lo.x > hi.x {
        return;
    }
    // a man's skinned box is his bind pose's, a little short of what his clips reach: never less than a man
    let figure = v.list.get(s.index).is_some_and(|e| e.kind == Kind::Figure);
    let (mid, r) = ((lo + hi) * 0.5, ((hi - lo).length() * 0.5).max(if figure { 1.1 } else { 0.3 }));
    s.bounds = Some((mid, r));
    for (mut o, proj) in &mut cams {
        let half = match proj {
            Projection::Perspective(p) => p.fov * 0.5,
            _ => 0.4,
        };
        o.at = mid;
        o.dist = r / half.sin() * 1.15;
        if let Some(d) = std::env::var("RUSTLINE_VISORE_DISTANZA").ok().and_then(|d| d.parse::<f32>().ok()) {
            let c = &cfg.camera;
            let t = ((d - c.dist_min_m) / (c.dist_max_m - c.dist_min_m)).clamp(0.0, 1.0);
            o.dist = d;
            o.pitch = (c.pitch_near_deg + (c.pitch_far_deg - c.pitch_near_deg) * t).to_radians();
            o.yaw = 0.5;
        }
    }
}

/// The left button dragged turns the camera round the model, the wheel brings it closer; the camera set from its
/// orbit, and the pixel filter's rig told how far it looks.
fn orbit_camera(
    mouse: Res<ButtonInput<MouseButton>>,
    motion: Res<AccumulatedMouseMotion>,
    scroll: Res<AccumulatedMouseScroll>,
    mut cams: Query<(&mut Orbit, &mut Transform, &mut RtsCamera)>,
) {
    for (mut o, mut t, mut rig) in &mut cams {
        if mouse.pressed(MouseButton::Left) {
            o.yaw -= motion.delta.x * 0.008;
            o.pitch = (o.pitch + motion.delta.y * 0.006).clamp(-0.15, 1.45);
        }
        if scroll.delta.y != 0.0 {
            o.dist = (o.dist * 0.9f32.powf(scroll.delta.y.clamp(-5.0, 5.0))).clamp(1.0, 120.0);
        }
        let dir = Vec3::new(o.yaw.sin() * o.pitch.cos(), o.pitch.sin(), o.yaw.cos() * o.pitch.cos());
        *t = Transform::from_translation(o.at + dir * o.dist).looking_at(o.at, Vec3::Y);
        rig.focus = Vec2::new(o.at.x, o.at.z);
        rig.focus_y = o.at.y;
        rig.dist = o.dist;
    }
}

/// The text: which model of how many, its group and keys, its file and triangles, the clip, the filter, the keys.
fn write_text(v: Res<Visore>, pixel: Res<PixelUnits>, mut q: Query<&mut Text, With<StandText>>) {
    let Ok(mut text) = q.single_mut() else { return };
    let Some(e) = v.list.get(v.index) else {
        text.0 = "Nessun modello nel file dei valori.".into();
        return;
    };
    let state = match v.shown.as_ref().map(|s| &s.state) {
        Some(ShowState::Ready) => format!("{} triangoli", v.shown.as_ref().map_or(0, |s| s.tris)),
        Some(ShowState::Failed(why)) => format!("NON SI CARICA: {why}"),
        _ => "si carica...".into(),
    };
    let clip = v.shown.as_ref().filter(|s| !s.clips.is_empty()).map_or(String::new(), |s| {
        let (n, _) = &s.clips[s.clip];
        format!("\nclip: {} ({}/{})   C: la clip dopo   Spazio: di nuovo", clip_label(n), s.clip + 1, s.clips.len())
    });
    let new = format!(
        " {}/{}  {} / {}\n {}  /  {}{}\n filtro pixel: {} (F12)\n <- -> modello   trascina: ruota   rotella: zoom   M: movimento   Esc: esci ",
        v.index + 1,
        v.list.len(),
        e.group,
        e.key,
        e.path,
        state,
        clip,
        if pixel.on { "acceso" } else { "spento" },
    );
    if text.0 != new {
        text.0 = new;
    }
}

/// `RUSTLINE_VISORE_FOTO=<folder>`: each model of [`PHOTO_FILES`] on the stand, a photo with the filter on and one
/// with it off (`<file>-filtro-acceso.png`, `-spento.png`), then exit.
fn drive_photos(
    mut commands: Commands,
    real: Res<Time<Real>>,
    mut run: ResMut<PhotoRun>,
    mut v: ResMut<Visore>,
    mut pixel: ResMut<PixelUnits>,
    mut exit: MessageWriter<AppExit>,
) {
    let Some(dir) = run.dir.clone() else { return };
    let now = real.elapsed_secs();
    let Some(&i) = run.picks.get(run.at) else {
        if run.step != 9 {
            run.step = 9;
            run.t0 = now;
        } else if now - run.t0 > 1.5 {
            println!("rustline visore: foto in {}", dir.display());
            exit.write(AppExit::Success);
        }
        return;
    };
    if v.index != i {
        v.index = i;
        run.step = 0;
        run.t0 = now;
        return;
    }
    if let Some(ShowState::Failed(why)) = v.shown.as_ref().map(|s| &s.state) {
        println!("rustline visore: {why}");
        run.at += 1;
        return;
    }
    if !v.shown.as_ref().is_some_and(|s| s.index == i && s.bounds.is_some()) {
        run.t0 = now;
        return;
    }
    let stem = Path::new(&v.list[i].path).file_stem().and_then(|s| s.to_str()).unwrap_or("modello").to_string();
    let _ = std::fs::create_dir_all(&dir);
    let wait = now - run.t0;
    let next = match run.step {
        0 if wait > 2.0 => {
            pixel.on = true;
            true
        }
        1 if wait > 1.0 => {
            commands.spawn(Screenshot::primary_window()).observe(save_to_disk(dir.join(format!("{stem}-filtro-acceso.png"))));
            true
        }
        2 if wait > 0.5 => {
            pixel.on = false;
            true
        }
        3 if wait > 1.0 => {
            commands.spawn(Screenshot::primary_window()).observe(save_to_disk(dir.join(format!("{stem}-filtro-spento.png"))));
            true
        }
        4 if wait > 0.5 => {
            run.at += 1;
            run.step = 0;
            run.t0 = now;
            false
        }
        _ => false,
    };
    if next {
        run.step += 1;
        run.t0 = now;
    }
}
