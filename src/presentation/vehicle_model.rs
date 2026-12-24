//! Visual parity V3a: the tank drawn from its Blender model in place of the boxes (js/assets.js @35266ce,
//! design/asset-pipeline.md phases 6-7). The model is read once: each contract node's meshes are merged into one,
//! flat-shaded, with the materials' colours in the vertices (assetMerge), and the tank is put together as the JS puts
//! it (makeAssetVehicle): the hull with its wheels, sprockets, idlers and loose pieces, the turret with its aerial, the
//! gun with the main weapon drawn for this hull (UPG.<tag>.0, in place of the plain barrel), and the two chains of
//! track shoes laid round the wheels (rigTrackPath, rigLayTracks).
//!
//! Until the model is read, or when it cannot be, the boxes of `[tank_model]` stand in (the JS's code-built stand-in).
//! Every hull is put together the same way (apc_cmd, light_cmd, mbt_cmd share the contract): the hull picked names its
//! model (`[tank_model] models`). The standard systems' levels built in Blender (UPG.<SYS>.<n>) and the main weapons
//! drawn for the hull (UPG.<tag>.<n>) are all fitted, then shown by the loadout as js/modules.js dressTank shows them
//! ([`upg_shown`], [`dress_tank`]): a weapon bought or a level raised in the workshop shows on the model at once. The
//! sockets (SOCK.<type>.<n>, their size in the extras) take the fitted modules (`<id>@<hull>.glb`) as js/assets.js
//! assetMount does ([`mount`], `[tank_model] looks`).
//!
//! Not yet: the vehicle shader's weathering (js/models.js vehMat); the gun's lift profile (gunLift).

use std::{
    collections::HashMap,
    f32::consts::{FRAC_PI_2, PI},
};

use bevy::{
    asset::RenderAssetUsages,
    camera::primitives::Aabb,
    gltf::{Gltf, GltfMaterial, GltfMesh, GltfNode},
    mesh::{PrimitiveTopology, VertexAttributeValues},
    prelude::*,
};
use serde::Deserialize;

use crate::{
    config::GameConfig,
    
    presentation::tank_view::{BarrelModel, BarrelRest, GunModel, StandIn, TankModel, TurretModel},
    systems::tank::Tank,
};

/// Reads the tank's model and swaps it in for the stand-in boxes.
pub struct VehicleModelPlugin;

impl Plugin for VehicleModelPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<VehicleModels>()
            .add_systems(Update, (load_vehicle_models, build_vehicle_models, fit_tank_model).chain())
            .add_systems(Update, (dress_tank, mount_looks, mount_weapon).after(fit_tank_model))
            .add_systems(Update, rig_tank.after(fit_tank_model).after(super::tank_view::pose_tank_model))
            .add_systems(Update, mark_mounts.after(fit_tank_model))
            .add_systems(Update, (walk_mechs.after(rig_tank), raise_arms))
            // RUSTLINE_STRISCE_GUIDA: the tank filmed driving (drive_strips.rs)
            .add_plugins(super::drive_strips::DriveStripsPlugin)
            .add_systems(
                PostUpdate,
                track_fx_nodes.after(bevy::transform::TransformSystems::Propagate),);
    }
}

/// Whether a model's node is one of the contract's (js/assets.js CONTRACT_RE): a part the game moves, swaps or shows
/// by level. Every other node belongs to the nearest contract node above it.
pub fn is_contract(name: &str) -> bool {
    if is_moving(name) {
        return true;
    }
    let mut it = name.split('.');
    let head = it.next().unwrap_or("");
    let rest: Vec<&str> = it.collect();
    let digits = |s: &str, n: Option<usize>| !s.is_empty() && n.is_none_or(|n| s.len() == n) && s.bytes().all(|b| b.is_ascii_digit());
    let word = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_');
    match (head, rest.as_slice()) {
        ("HULL" | "TURRET" | "GUN" | "MODULE" | "MANT" | "PILOT" | "TIMONE", []) => true,
        ("WHEEL", [s, n]) => matches!(*s, "L" | "R") && digits(n, Some(2)),
        ("TYRE", [s, n]) => matches!(*s, "L" | "R" | "C") && digits(n, Some(2)),
        ("SPROCKET" | "IDLER", [s]) => matches!(*s, "L" | "R"),
        ("TRACK", ["SHOE"]) => true,
        ("KIT" | "DEBRIS", [w]) => word(w),
        ("UPG", [w, d]) => word(w) && digits(d, Some(1)),
        ("ANT", [n]) => digits(n, None),
        _ => false,
    }
}

/// Whether a model's node is one of the Desert Rats' hulls' moving parts (design/ratti-nuove-unita.md §5), a part of
/// its own on the models that have one: the drone's rotors (`ROTOR.L.1`) and camera, the mech's pelvis, legs
/// (`LEG.R.SHIN`), arms and guns (`ARM.L`, `GUN.R`), the modular tank's arm (`ARM.0` to `ARM.3`, `ARM.grip`), ramp and
/// wheels numbered with one digit (`WHEEL.L.1`), the hovertank's side plates (`PLATE.L.3`), and the weapons drawn on
/// the sheets (`WEAPON.L`, `WEAPON.2`). No other model names a node so (tests/moving_parts.rs), so every other
/// vehicle is read and built as before.
///
/// ```
/// use rustline::presentation::vehicle_model::is_moving;
/// assert!(is_moving("ROTOR.R.2") && is_moving("LEG.L.FOOT") && is_moving("ARM.3") && is_moving("WHEEL.R.4"));
/// assert!(!is_moving("WHEEL.L.01") && !is_moving("ARM.") && !is_moving("LEG.L.TOE") && !is_moving("GUN"));
/// ```
pub fn is_moving(name: &str) -> bool {
    let parts: Vec<&str> = name.split('.').collect();
    let side = |s: &str| matches!(s, "L" | "R");
    let one = |s: &str| s.len() == 1 && s.bytes().all(|b| b.is_ascii_digit());
    match parts.as_slice() {
        ["RAMP" | "CAMERA" | "PELVIS"] => true,
        ["ROTOR" | "PLATE" | "WHEEL", s, n] => side(s) && one(n),
        ["LEG", s, p] => side(s) && matches!(*p, "THIGH" | "SHIN" | "FOOT"),
        ["ARM", a] => side(a) || one(a) || *a == "grip",
        ["GUN", s] => side(s),
        ["WEAPON", a] => side(a) || one(a),
        _ => false,
    }
}

/// Whether a weapon drawn on a sheet (`WEAPON.*`, [`is_moving`]) stands where the weapon mounted on the gun socket
/// goes, and so hides once one is mounted there, or two guns show: the modular tank's gun in firing position on its
/// GUN (`WEAPON.1`) and the mech's left arm's (`WEAPON.L`). The modular tank's reserves on their racks (`WEAPON.2`,
/// `WEAPON.3`) stay, and the mech's right arm's (`WEAPON.R`) hides only under a second weapon.
///
/// ```
/// use rustline::presentation::vehicle_model::under_mounted_gun;
/// assert!(under_mounted_gun("WEAPON.1") && under_mounted_gun("WEAPON.L"));
/// assert!(!under_mounted_gun("WEAPON.2") && !under_mounted_gun("WEAPON.R") && !under_mounted_gun("GUN"));
/// ```
pub fn under_mounted_gun(name: &str) -> bool {
    matches!(name, "WEAPON.1" | "WEAPON.L")
}

/// A moving part of a Rats' hull as built ([`is_moving`]): its node's name and its place at rest in the part it rides
/// on, so what moves it (the viewer, the walk, the arm) sets its frame from there.
#[derive(Component, Clone, Debug, PartialEq)]
pub struct MovingPart {
    /// The node's name (`ROTOR.L.1`).
    pub name: String,
    /// Its place at rest in its parent part.
    pub rest: Transform,
}

/// The running gear's numbers, the HULL node's `running` extra (tools/asset-pipeline): metres in the hull's frame.
#[derive(Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Running {
    /// A road wheel's radius.
    #[serde(rename = "wheelR")]
    pub wheel_r: f32,
    /// The tracks' middle this far off the hull's centre line.
    #[serde(rename = "trackX")]
    pub track_x: f32,
    /// The sprocket and the idler: z, y, radius.
    pub sprocket: [f32; 3],
    pub idler: [f32; 3],
    /// A shoe's length and the track's thickness.
    pub shoe: f32,
    pub thick: f32,
    /// How far a road wheel's spring lets it ride up or down.
    #[serde(default)]
    pub travel: f32,
}

/// One side's track as a closed line of (z, y) points in the hull's frame, the wheels at rest (js/assets.js
/// rigTrackPath): over the top from the front wheel, lifted by a road wheel that stands above the line, round the rear
/// one, under the road wheels, round the front one. `wheels`: that side's road wheels (z, y); `th`: half the shoe's
/// thickness.
pub fn track_path(r: &Running, wheels: &[Vec2], th: f32) -> Vec<Vec2> {
    let fwd = r.sprocket[0] >= r.idler[0];
    let ([sz, sy, sr], [iz, iy, ir]) = if fwd { (r.sprocket, r.idler) } else { (r.idler, r.sprocket) };
    let (rs, ri) = (sr + th, ir + th);
    let mut ws = wheels.to_vec();
    ws.sort_by(|a, b| b.x.total_cmp(&a.x));
    let (top0, top1) = (sy + rs, iy + ri);
    let mut pts = vec![Vec2::new(sz, top0)];
    for w in &ws {
        let line = top1 + (top0 - top1) * (w.x - iz) / (sz - iz);
        let y = w.y + r.wheel_r + th;
        if y > line {
            pts.push(Vec2::new(w.x, y));
        }
    }
    for k in 0..=6 {
        let a = FRAC_PI_2 + k as f32 * PI / 6.0;
        pts.push(Vec2::new(iz + ri * a.cos(), iy + ri * a.sin()));
    }
    for w in ws.iter().rev() {
        pts.push(Vec2::new(w.x, w.y - r.wheel_r - th));
    }
    for k in 0..=6 {
        let a = -FRAC_PI_2 + k as f32 * PI / 6.0;
        pts.push(Vec2::new(sz + rs * a.cos(), sy + rs * a.sin()));
    }
    pts
}

/// The shoes laid evenly along a closed line, about `shoe` metres apart and at least 8 (js/assets.js rigLayTracks,
/// still): each one's place (z, y) and its turn about the x axis.
pub fn lay_shoes(pts: &[Vec2], shoe: f32) -> Vec<(Vec2, f32)> {
    let tot: f32 = pts.windows(2).map(|p| p[0].distance(p[1])).sum();
    lay_shoes_n(pts, ((tot / shoe.max(1e-3)).round() as usize).max(8), 0.0)
}

/// `n` shoes laid evenly along a closed line, moved on by `phase` metres (the ground the track has covered,
/// js/assets.js rigLayTracks): a moving track keeps its shoes and slides them round.
pub fn lay_shoes_n(pts: &[Vec2], n: usize, phase: f32) -> Vec<(Vec2, f32)> {
    if pts.len() < 2 || n == 0 {
        return Vec::new();
    }
    let mut cum = vec![0.0];
    for i in 1..pts.len() {
        cum.push(cum[i - 1] + pts[i].distance(pts[i - 1]));
    }
    let tot = cum[cum.len() - 1];
    let sp = tot / n as f32;
    let ph = phase.rem_euclid(sp.max(1e-6));
    let mut j = 1;
    (0..n)
        .map(|i| {
            let d = i as f32 * sp + ph;
            while j < cum.len() - 1 && cum[j] < d {
                j += 1;
            }
            let f = ((d - cum[j - 1]) / (cum[j] - cum[j - 1]).max(1e-6)).clamp(0.0, 1.0);
            let (a, b) = (pts[j - 1], pts[j]);
            let (dz, dy) = (b.x - a.x, b.y - a.y);
            (Vec2::new(a.x + dz * f, a.y + dy * f), (-dy).atan2(dz) + PI)
        })
        .collect()
}

/// Pieces merged into one flat-shaded mesh with the colours in the vertices (js/assets.js assetMerge): each piece's
/// triangles (three corners each), carried into the owner's frame by its matrix, its material's colour on every corner.
pub fn merge(pieces: &[(Vec<Vec3>, Mat4, LinearRgba)]) -> Mesh {
    let (mut pos, mut nor, mut col) = (Vec::new(), Vec::new(), Vec::new());
    for (tris, m, c) in pieces {
        for t in tris.chunks_exact(3) {
            let [a, b, d] = [t[0], t[1], t[2]].map(|p| m.transform_point3(p));
            let n = (b - a).cross(d - a).normalize_or_zero();
            for p in [a, b, d] {
                pos.push(p.to_array());
                nor.push(n.to_array());
                col.push(c.to_f32_array());
            }
        }
    }
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, nor)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, col)
}

/// A mesh's triangles as a list of corners.
fn corners(mesh: &Mesh) -> Vec<Vec3> {
    let Some(VertexAttributeValues::Float32x3(p)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION) else { return Vec::new() };
    match mesh.indices() {
        Some(ix) => ix.iter().filter_map(|i| p.get(i)).map(|&v| Vec3::from(v)).collect(),
        None => p.iter().map(|&v| Vec3::from(v)).collect(),
    }
}

/// One contract node of a model: its meshes merged (none for an empty group), where it sits in its contract parent.
#[derive(Clone, Debug)]
pub struct Part {
    pub mesh: Option<Handle<Mesh>>,
    pub at: Transform,
    pub parent: Option<String>,
}

/// A socket of a model (js/assets.js assetParts `P.sockets`): where a fitted module goes. `kind` is its type (`glacis`,
/// `side.L`), `owner` the contract node it rides on, `at` its place in that node, `size` how big a module it takes
/// (across, up, out, metres).
#[derive(Clone, Debug, PartialEq)]
pub struct Socket {
    pub name: String,
    pub kind: String,
    pub owner: Option<String>,
    pub at: Transform,
    pub size: [f32; 3],
}

/// A socket's type from its node's name: `SOCK.side.L.1` is `side.L`.
pub fn socket_kind(name: &str) -> Option<String> {
    let rest = name.strip_prefix("SOCK.")?;
    Some(match rest.rsplit_once('.') {
        Some((k, n)) if !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()) => k.to_string(),
        _ => rest.to_string(),
    })
}

/// The first free socket that takes a module (js/assets.js assetMount): its type among `fits` (in that order), and
/// big enough every way for `size`.
pub fn mount(sockets: &[Socket], used: &[bool], fits: &[String], size: [f32; 3]) -> Option<usize> {
    fits.iter().find_map(|t| {
        sockets.iter().enumerate().find(|(i, k)| &k.kind == t && !used.get(*i).copied().unwrap_or(false) && k.size.iter().any(|v| *v > 0.0) && size.iter().zip(&k.size).all(|(m, z)| *m <= z + 1e-6)).map(|(i, _)| i)
    })
}

/// A model read for the game: its contract nodes by name, the running gear, the track shoe's half thickness, its
/// sockets.
#[derive(Clone, Debug, Default)]
pub struct VehicleParts {
    pub parts: HashMap<String, Part>,
    pub running: Option<Running>,
    pub shoe_half: f32,
    pub sockets: Vec<Socket>,
    /// The effect points (`FX.*` empties, production/piano-armi.md): by name, the contract node they ride on and their
    /// place in it.
    pub fx: Vec<(String, Option<String>, Transform)>,
    /// A walking hull's legs' joint ranges (the HULL's `walker` extra, its `limits_deg`): the mech walks
    /// ([`walk_mechs`]).
    pub walker: Option<crate::presentation::walker::Limits>,
    /// A hull that flies (the HULL's `hover` extra: the hovertank), its height set by `[tank_model] hover`.
    pub hover: bool,
}

/// The models asked for, by asset path, and the ones read; the material every vehicle part is drawn with.
#[derive(Resource, Default)]
pub struct VehicleModels {
    pub asked: HashMap<String, Handle<Gltf>>,
    pub built: HashMap<String, VehicleParts>,
    /// The models drawn in the Desert Rats' colours read again in the player's ([`Paint::Players`]): their hulls the
    /// player may drive, and their wrecks. Meshes of their own, so the player's mech and the Rats' keep each theirs.
    pub players: HashMap<String, VehicleParts>,
    pub failed: Vec<String>,
    pub material: Option<Handle<StandardMaterial>>,
}

impl VehicleModels {
    /// The model at `path` as the player's vehicle is drawn: in the player's colours where it has the Rats' (the
    /// director, 2026-12-24), else as built.
    pub fn for_player(&self, path: &str) -> Option<&VehicleParts> {
        self.players.get(path).or_else(|| self.built.get(path))
    }
}

/// Whose colours a model is drawn in (the director, 2026-12-24: «assicurati che i nuovi scafi dei Ratti, se sono usati
/// dal giocatore, abbiano i colori del giocatore, non dei ratti!»).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Paint {
    /// As the model is built: the Desert Rats' hulls in their pink and grey with the crescent ([`RATS_SIGN`]), our
    /// stripe ([`PLAYERS_SIGN`]) left out.
    AsBuilt,
    /// The player's: the Rats' colours turned into the player's hulls' ([`PLAYERS_PAINT`]), the crescent left out and
    /// our stripe in its place.
    Players,
}

/// The Rats' colours (tools/asset-pipeline/modelli/palette.toml, materials `VC.<key>`) and the player's hulls' that
/// take their place, keeping what each does (scafo_apc, scafo_leggero, scafo_mbt): the sheet the olive `paint`, the
/// pink caps the second olive `paint2`, the hatches and rings the dark olive `paint3`, the joints `gunmetal`, the tar
/// black parts `rubber`; on the wrecks the dirty pink `paint3` and the rust the player's brown `stock`. Hex as the
/// palette writes them (sRGB).
pub const PLAYERS_PAINT: [(&str, &str); 10] = [
    ("VC.fgrigio", "#5f6b3b"),
    ("VC.frosa", "#525d33"),
    ("VC.fcerchio", "#434b2d"),
    ("VC.fasta", "#3b3b38"),
    ("VC.fcatrame", "#3b3835"),
    ("VC.frosporca", "#434b2d"),
    ("VC.fruggine", "#7a4527"),
    ("VC.fgrigiochiaro", "#5f6b3b"),
    ("VC.fgrigioscuro", "#434b2d"),
    ("VC.frosapolvere", "#525d33"),
];

/// The Rats' crescent on their hulls the player may drive: left out of the player's version.
pub const RATS_SIGN: &str = "VC.finsegna";
/// Our green stripe in the crescent's place: only in the player's version.
pub const PLAYERS_SIGN: &str = "VC.nstriscia";

/// A palette hex (`#rrggbb`, sRGB) as the linear colour a model's vertices carry.
fn hex_linear(hex: &str) -> LinearRgba {
    let v = u32::from_str_radix(hex.trim_start_matches('#'), 16).unwrap_or(0);
    Color::srgb_u8((v >> 16) as u8, (v >> 8) as u8, v as u8).to_linear()
}

/// The player's colour for a piece of material `name` (a Rats' colour), if it has one.
pub fn players_colour(name: &str) -> Option<LinearRgba> {
    PLAYERS_PAINT.iter().find(|(k, _)| *k == name).map(|(_, h)| hex_linear(h))
}

/// Whether a model carries the Rats' colours or signs, so it is read a second time in the player's.
fn has_rats_paint(gltf: &Gltf) -> bool {
    gltf.named_materials.keys().any(|n| &**n == RATS_SIGN || &**n == PLAYERS_SIGN || players_colour(n).is_some())
}

/// Asks for the tank's model and the modules its looks mount.
pub fn load_vehicle_models(cfg: Res<GameConfig>, server: Res<AssetServer>, mut models: ResMut<VehicleModels>) {
    let m = &cfg.tank_model;
    let looks = m.looks.iter().filter_map(|l| m.modules.get(l)).map(|md| module_path(&md.model, &m.model));
    for path in std::iter::once(m.model.clone()).chain(looks).chain(m.weapon_models.values().cloned())
        .chain(m.projectile_models.values().cloned()) {
        if !path.is_empty() && !models.asked.contains_key(&path) {
            models.asked.insert(path.clone(), server.load(path.clone()));
        }
    }
}

/// A fitted module's model for the hull of model `hull_model` (design/asset-pipeline.md, Modules: `<id>@<hull>.glb`):
/// `{hull}` in `pattern` becomes the hull model's file name (`apc_cmd`).
pub fn module_path(pattern: &str, hull_model: &str) -> String {
    let stem = std::path::Path::new(hull_model).file_stem().and_then(|s| s.to_str()).unwrap_or("");
    pattern.replace("{hull}", stem)
}

/// Reads each model once it is loaded with its meshes and materials.
#[allow(clippy::too_many_arguments)]
pub fn build_vehicle_models(
    server: Res<AssetServer>,
    mut models: ResMut<VehicleModels>,
    gltfs: Res<Assets<Gltf>>,
    nodes: Res<Assets<GltfNode>>,
    gmeshes: Res<Assets<GltfMesh>>,
    gmats: Res<Assets<GltfMaterial>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    if models.material.is_none() {
        // Lambert as the JS draws its vehicles: the colour in the vertices, no shine, both faces (the models' thin sheets).
        models.material = Some(materials.add(StandardMaterial {
            base_color: Color::WHITE,
            perceptual_roughness: 1.0,
            metallic: 0.0,
            reflectance: 0.0,
            double_sided: true,
            cull_mode: None,
            ..default()
        }));
    }
    let todo: Vec<(String, Handle<Gltf>)> =
        models.asked.iter().filter(|(p, _)| !models.built.contains_key(*p) && !models.failed.contains(p)).map(|(p, h)| (p.clone(), h.clone())).collect();
    for (path, h) in todo {
        if server.load_state(&h).is_failed() {
            warn!("the model {path} cannot be read: the stand-in stays");
            models.failed.push(path);
            continue;
        }
        if !server.is_loaded_with_dependencies(&h) {
            continue;
        }
        let Some(gltf) = gltfs.get(&h) else { continue };
        let parts = read_parts(gltf, &nodes, &gmeshes, &gmats, &mut meshes, Paint::AsBuilt);
        info!("model {path}: {} contract nodes", parts.parts.len());
        if has_rats_paint(gltf) {
            let players = read_parts(gltf, &nodes, &gmeshes, &gmats, &mut meshes, Paint::Players);
            models.players.insert(path.clone(), players);
        }
        models.built.insert(path, parts);
    }
}

/// A model's contract nodes, each with its meshes merged in its own frame (js/assets.js assetParts).
fn read_parts(gltf: &Gltf, nodes: &Assets<GltfNode>, gmeshes: &Assets<GltfMesh>, gmats: &Assets<GltfMaterial>, meshes: &mut Assets<Mesh>, paint: Paint) -> VehicleParts {
    // each piece's colour by whose the model is drawn for (its material's name), or none: a sign that is not theirs
    let names: HashMap<AssetId<GltfMaterial>, &str> = gltf.named_materials.iter().map(|(n, h)| (h.id(), &**n)).collect();
    let colour = |m: Option<&Handle<GltfMaterial>>| -> Option<LinearRgba> {
        let c = m.and_then(|h| gmats.get(h)).map_or(LinearRgba::WHITE, |g| g.base_color.to_linear());
        let name = m.and_then(|h| names.get(&h.id())).copied().unwrap_or("");
        match paint {
            Paint::AsBuilt if name == PLAYERS_SIGN => None,
            Paint::Players if name == RATS_SIGN => None,
            Paint::Players => Some(players_colour(name).unwrap_or(c)),
            Paint::AsBuilt => Some(c),
        }
    };
    let all: Vec<&GltfNode> = gltf.nodes.iter().filter_map(|h| nodes.get(h)).collect();
    let by_index: HashMap<usize, &GltfNode> = all.iter().map(|n| (n.index, *n)).collect();
    let mut parent: HashMap<usize, usize> = HashMap::new();
    for n in &all {
        for c in &n.children {
            if let Some(c) = nodes.get(c) {
                parent.insert(c.index, n.index);
            }
        }
    }
    // Each node's matrix in the model's frame, from the roots down.
    let mut world: HashMap<usize, Mat4> = HashMap::new();
    let mut stack: Vec<(usize, Mat4)> = all.iter().filter(|n| !parent.contains_key(&n.index)).map(|n| (n.index, Mat4::IDENTITY)).collect();
    while let Some((i, up)) = stack.pop() {
        let Some(n) = by_index.get(&i) else { continue };
        let m = up * n.transform.to_matrix();
        world.insert(i, m);
        for c in &n.children {
            if let Some(c) = nodes.get(c) {
                stack.push((c.index, m));
            }
        }
    }
    let above = |i: usize, me: bool| {
        let mut a = if me { Some(i) } else { parent.get(&i).copied() };
        while let Some(k) = a {
            if by_index.get(&k).is_some_and(|n| is_contract(&n.name)) {
                return Some(k);
            }
            a = parent.get(&k).copied();
        }
        None
    };
    let mut pieces: HashMap<usize, Vec<(Vec<Vec3>, Mat4, LinearRgba)>> = HashMap::new();
    // a projectile's pieces (BODY_*, under no contract node): one body in the model's frame
    let mut body: Vec<(Vec<Vec3>, Mat4, LinearRgba)> = Vec::new();
    for n in &all {
        let Some(mesh) = n.mesh.as_ref().and_then(|h| gmeshes.get(h)) else { continue };
        let Some(owner) = above(n.index, true) else {
            if n.name.starts_with("BODY") {
                for p in &mesh.primitives {
                    let Some(m) = meshes.get(&p.mesh) else { continue;
                    };
                    let Some(c) = colour(p.material.as_ref()) else { continue };
                    body.push((corners(m), world[&n.index], c));
                }
            }
            continue; };
        let rel = world[&owner].inverse() * world[&n.index];
        for p in &mesh.primitives {
            let Some(m) = meshes.get(&p.mesh) else { continue };
            let Some(c) = colour(p.material.as_ref()) else { continue };
            pieces.entry(owner).or_default().push((corners(m), rel, c));
        }
    }
    let mut out = VehicleParts::default();
    if !body.is_empty() {
        out.parts.insert(
            "BODY".to_string(),
            Part {
                mesh: Some(meshes.add(merge(&body))),
                at: Transform::IDENTITY,
                parent: None,
            },
        );
    }
    for n in &all {
        let Some(kind) = socket_kind(&n.name) else { continue };
        let up = above(n.index, false);
        let at = Transform::from_matrix(up.map_or(Mat4::IDENTITY, |u| world[&u].inverse()) * world[&n.index]);
        let size = n.extras.as_ref().and_then(|e| serde_json::from_str::<serde_json::Value>(&e.value).ok()).and_then(|v| serde_json::from_value::<[f32; 3]>(v["size"].clone()).ok()).unwrap_or_default();
        out.sockets.push(Socket { name: n.name.clone(), kind, owner: up.and_then(|u| by_index.get(&u)).map(|u| u.name.clone()), at, size });
    }
    out.sockets.sort_by(|a, b| a.name.cmp(&b.name));
    for n in all.iter().filter(|n| n.name.starts_with("FX.")) {
        let up = above(n.index, false);
        let at = Transform::from_matrix(
            up.map_or(Mat4::IDENTITY, |u| world[&u].inverse()) * world[&n.index],
        );
        out.fx.push((
            n.name.clone(),
            up.and_then(|u| by_index.get(&u)).map(|u| u.name.clone()),
            at,
        ));
    }
    out.fx.sort_by(|a, b| a.0.cmp(&b.0));
    for n in all.iter().filter(|n| is_contract(&n.name)) {
        let up = above(n.index, false);
        let at = Transform::from_matrix(up.map_or(Mat4::IDENTITY, |u| world[&u].inverse()) * world[&n.index]);
        let mesh = pieces.get(&n.index).map(|p| {
            if n.name == "TRACK.SHOE" {
                let ys = p.iter().flat_map(|(t, m, _)| t.iter().map(|v| m.transform_point3(*v).y));
                out.shoe_half = ys.fold(0.0f32, |h, y| h.max(y.abs()));
            }
            meshes.add(merge(p))
        });
        if n.name == "HULL" {
            let extras = n.extras.as_ref().and_then(|e| serde_json::from_str::<serde_json::Value>(&e.value).ok());
            // an extra is written as JSON or as a string holding JSON
            let read = |v: &serde_json::Value| match v {
                serde_json::Value::String(s) => serde_json::from_str::<serde_json::Value>(s).ok(),
                serde_json::Value::Null => None,
                other => Some(other.clone()),
            };
            out.running = extras.as_ref().and_then(|v| read(&v["running"])).and_then(|v| serde_json::from_value(v).ok());
            out.walker = extras.as_ref().and_then(|v| read(&v["walker"])).and_then(|v| serde_json::from_value(v["limits_deg"].clone()).ok());
            out.hover = extras.as_ref().is_some_and(|v| !v["hover"].is_null());
        }
        out.parts.insert(n.name.clone(), Part { mesh, at, parent: up.and_then(|u| by_index.get(&u)).map(|u| u.name.clone()) });
    }
    out
}

/// A standard system's levels and the main weapon on the model, as js/modules.js dressTank shows them (assetLevels,
/// assetTracks): whether level `k` of group `sys` (UPG.<sys>.<k>) shows with the loadout's levels `lv` (by standard
/// system id), the weapon tag `wtag` drawn for this hull, and whether the model has a troop bay (the APC) or handles.
/// A level `k` of 1 or more shows up to the system's level; the Coassiale shows one gun (its level, 0 the base one);
/// a weapon shows its base and its levels up to the Cannone's only when it is the one mounted; the stabiliser's rams
/// follow the weapon (STAB<tag>) or the plain barrel (STABG).
pub fn upg_shown(sys: &str, k: u32, lv: &dyn Fn(&str) -> u32, wtag: Option<&str>, has_bay: bool) -> bool {
    let upto = |id: &str| k >= 1 && k <= lv(id);
    let weapon = |s: &str| s.len() > 1 && s.starts_with('W') && s[1..].bytes().all(|b| b.is_ascii_uppercase() || b.is_ascii_digit());
    match sys {
        "TRACKS" => upto("tracks"),
        "RADIO" => upto("radio"),
        "COAX" => k == lv("coax").min(3),
        "ARMOR" | "ARMORT" => upto("armor"),
        "ENGINE" => upto("engine"),
        "TURRET" => upto("turret"),
        "STAB" => upto("stab"),
        "STABG" => wtag.is_none() && upto("stab"),
        "BAY" | "RAMP" => has_bay && k >= 1 && k <= lv("bay").min(3),
        "HANDLES" | "HANDLEST" => !has_bay && k >= 1 && k <= lv("bay").min(3),
        s if s.starts_with("STABW") => wtag == Some(&s[4..]) && upto("stab"),
        s if weapon(s) => wtag == Some(s) && (k == 0 || upto("gun")),
        _ => k == 0,
    }
}

/// Whether a contract node is shown on a vehicle as built (js/assets.js makeAssetVehicle): the base levels of the
/// upgrades (`.0`), and among the main weapons drawn in Blender only the one mounted (`weapon`, its tag); the swap
/// shapes (KIT), the track shoe (laid apart) and the plain barrel's own node (GUN, the caller's) are not parts.
fn shown(name: &str, weapon: Option<&str>) -> bool {
    if let Some(rest) = name.strip_prefix("UPG.") {
        let Some((sys, lv)) = rest.rsplit_once('.') else { return false };
        let is_weapon = sys.starts_with('W') && sys.len() > 1 && sys[1..].bytes().all(|b| b.is_ascii_uppercase() || b.is_ascii_digit());
        return lv == "0" && (!is_weapon || weapon == Some(sys));
    }
    !(name.starts_with("KIT.") || name == "TRACK.SHOE" || name == "HULL" || name == "TURRET" || name == "GUN" || name == "MODULE")
}

/// A walking hull's legs and their walk (design/ratti-nuove-unita.md §1.1): on the vehicle's root, the frames the
/// pose moves (the hull's, the pelvis, each leg's thigh, shin and foot, with their places at rest) and the walk's
/// memory. [`walk_mechs`] walks it each frame from where its root goes.
#[derive(Component)]
pub struct Walker {
    /// The legs as the model builds them (model units).
    pub rig: crate::presentation::walker::WalkerRig,
    /// How it walks.
    pub tune: crate::presentation::walker::WalkTune,
    /// The walk's memory.
    pub state: crate::presentation::walker::WalkState,
    /// The jump's phase: set by whoever flies it (the Jump Jets); on its feet until then.
    pub jump: crate::presentation::walker::Jump,
    /// The hull's frame: it faces the way the mech walks, upright (the legs stand it on the ground).
    pub hull: Entity,
    /// The pelvis and its place at rest.
    pub pelvis: (Entity, Transform),
    /// Each leg's thigh, shin and foot (left, right) and their places at rest.
    pub legs: [[(Entity, Transform); 3]; 2],
    /// The root's place and heading last frame.
    pub last: Option<(Vec3, f32)>,
    /// The heading the mech is drawn at and its rate: it follows the root's within a fifth of a second, so a turn the
    /// game starts or stops at once starts and stops smoothly on its legs.
    pub heading: (f32, f32),
}

impl Walker {
    /// The walk of a model's legs, if it has them (the HULL's `walker` extra and the nodes PELVIS, LEG.<L|R>.THIGH,
    /// .SHIN, .FOOT, spawned as the frames in `frames`, the hull's among them).
    pub fn of(p: &VehicleParts, frames: &HashMap<String, Entity>) -> Option<Self> {
        let limits = p.walker?;
        let part = |n: &str| Some((*frames.get(n)?, p.parts.get(n)?.at));
        let pelvis = part("PELVIS")?;
        let leg = |side: &str| -> Option<[(Entity, Transform); 3]> {
            Some([part(&format!("LEG.{side}.THIGH"))?, part(&format!("LEG.{side}.SHIN"))?, part(&format!("LEG.{side}.FOOT"))?])
        };
        let legs = [leg("L")?, leg("R")?];
        let rig = crate::presentation::walker::WalkerRig::from_nodes(
            pelvis.1.translation,
            legs[0][0].1.translation,
            legs[1][0].1.translation,
            legs[0][1].1.translation,
            legs[0][2].1.translation,
            limits,
        );
        Some(Self {
            rig,
            tune: default(),
            state: default(),
            jump: default(),
            hull: *frames.get("HULL")?,
            pelvis,
            legs,
            last: None,
            heading: (0.0, 0.0),
        })
    }
}

/// A ground of its own for the mechs' feet, over any map: its height at a point (x, z), metres (the viewer's walk
/// strips, src/presentation/walk_strips.rs).
#[derive(Resource, Clone, Copy)]
pub struct WalkGround(pub fn(Vec2) -> f32);

/// The ground a mech's feet stand on at a point (x, z), metres: [`WalkGround`] if there is one, else the drawn ground
/// (its ramps, else its voxels' tops); without a map (the viewer's stand) flat at `stand`.
fn walk_ground(own: Option<&WalkGround>, map: Option<&crate::world::VoxelMap>, ramps: Option<&super::ramps::RampField>, stand: f32, p: Vec2) -> f32 {
    match (own, map) {
        (Some(g), _) => (g.0)(p),
        (None, Some(m)) => ramps.and_then(|r| r.surface_m(p)).unwrap_or_else(|| m.height_at(p.x, p.y)),
        (None, None) => stand,
    }
}

/// Each frame, after the hull has settled: every mech walks (src/presentation/walker.rs). Its body is where its root
/// is, heading as it heads (eased: [`Walker::heading`]), at the speed and turn its root moved since last frame; its
/// feet stand on the drawn ground. The pose sets the hull's frame upright on the eased heading and turns the pelvis
/// and the legs from their rest.
pub fn walk_mechs(
    time: Res<Time>,
    (own, map, ramps): (Option<Res<WalkGround>>, Option<Res<crate::world::VoxelMap>>, Option<Res<super::ramps::RampField>>),
    mut walkers: Query<(&mut Walker, &GlobalTransform)>,
    globals: Query<&GlobalTransform, Without<Walker>>,
    mut parts: Query<&mut Transform, Without<Walker>>,
) {
    use crate::presentation::walker::{Body, spring, walk};
    let dt = time.delta_secs().clamp(0.0, 0.1);
    for (mut w, root) in &mut walkers {
        let w = &mut *w;
        let (_, rot, at) = root.to_scale_rotation_translation();
        let fwd = rot * Vec3::Z;
        let yaw = fwd.x.atan2(fwd.z);
        // the model's size in the world: the hull frame's scale (the player's tank draws its model scaled)
        let s = globals.get(w.hull).map_or(1.0, |g| g.scale().y).max(1e-3);
        let (mut vel, jumped) = match w.last {
            Some((p, _)) if dt > 0.0 => ((at - p) / dt, (at - p).length() > 3.0),
            _ => (Vec3::ZERO, true),
        };
        if jumped {
            // a new place (spawned, a new map): it stands there afresh, still
            w.state = default();
            w.heading = (yaw, 0.0);
            vel = Vec3::ZERO;
        }
        w.last = Some((at, yaw));
        let (mut h, mut hv) = w.heading;
        let to = h + crate::systems::tank::ang_diff(h, yaw);
        spring(&mut h, &mut hv, to, 1.0 / 0.07, dt);
        w.heading = (h, hv);
        let body = Body { at, yaw: h, vel: Vec3::new(vel.x, 0.0, vel.z), turn: hv };
        let rig = w.rig.scaled(s);
        let ground = |p: Vec2| walk_ground(own.as_deref(), map.as_deref(), ramps.as_deref(), at.y, p);
        let (tune, jump) = (w.tune, w.jump);
        let pose = walk(&rig, &tune, &mut w.state, &body, jump, dt, &ground);
        if let Ok(mut t) = parts.get_mut(w.hull) {
            t.translation = Vec3::ZERO;
            t.rotation = rot.inverse() * Quat::from_rotation_y(h);
        }
        if let Ok(mut t) = parts.get_mut(w.pelvis.0) {
            t.translation = w.pelvis.1.translation + pose.pelvis / s;
            t.rotation = pose.pelvis_rot * w.pelvis.1.rotation;
        }
        for (i, leg) in w.legs.iter().enumerate() {
            let turns = [pose.legs[i].thigh, pose.legs[i].shin, pose.legs[i].foot];
            for ((e, rest), q) in leg.iter().zip(turns) {
                if let Ok(mut t) = parts.get_mut(*e) {
                    t.rotation = q * rest.rotation;
                }
            }
        }
    }
}

/// A unit's model built under `root` as js/assets.js makeAssetVehicle builds an allied or raider vehicle (the hull
/// with its running gear and loose pieces, the turret and the gun on their frames, the base levels, the track's shoes
/// laid once round the wheels), every mesh tagged with `paint`. Returns the turret's frame and the tyres and wheels
/// (entity, place at rest, radius).
pub fn spawn_unit<B: Bundle + Clone>(commands: &mut Commands, root: Entity, p: &VehicleParts, mat: &Handle<StandardMaterial>, paint: B) -> (Entity, Vec<(Entity, Transform, f32)>) {
    let hull = commands.spawn((Transform::IDENTITY, Visibility::default())).id();
    commands.entity(root).add_child(hull);
    let spawn = |commands: &mut Commands, f: Entity, mesh: Handle<Mesh>, at: Transform| {
        let e = commands.spawn((Mesh3d(mesh), MeshMaterial3d(mat.clone()), at, paint.clone())).id();
        commands.entity(f).add_child(e);
        e
    };
    // the turret on its frame and the gun on the turret's; the mech's torso, its turret, rides on its pelvis (a moving
    // part, below), every other turret on the vehicle's root as ever
    let tur_on = p.parts.get("TURRET").and_then(|t| t.parent.clone()).filter(|n| is_moving(n));
    let turret_and_gun = |commands: &mut Commands, up: Entity, t: Vec3| {
        let turret = commands.spawn((Transform::from_translation(t), Visibility::default())).id();
        commands.entity(up).add_child(turret);
        let gun = commands.spawn((p.parts.get("GUN").map_or(Transform::IDENTITY, |g| Transform::from_translation(g.at.translation)), Visibility::default())).id();
        commands.entity(turret).add_child(gun);
        (turret, gun)
    };
    let mut turret_gun = None;
    if tur_on.is_none() {
        let tur_at = match (p.parts.get("HULL"), p.parts.get("TURRET")) {
            (Some(h), Some(t)) => h.at.transform_point(t.at.translation),
            (_, Some(t)) => t.at.translation,
            _ => Vec3::ZERO,
        };
        turret_gun = Some(turret_and_gun(commands, root, tur_at));
    }
    // the Rats' hulls' moving parts, each a frame of its own on the part it rides on, parents first (none on every
    // other model)
    let mut frames: HashMap<String, Entity> = HashMap::from([("HULL".to_string(), hull)]);
    if let Some((t, g)) = turret_gun {
        frames.insert("TURRET".to_string(), t);
        frames.insert("GUN".to_string(), g);
    }
    let mut todo: Vec<(&String, &Part)> = p.parts.iter().filter(|(n, _)| is_moving(n)).collect();
    todo.sort_by_key(|(n, _)| n.as_str());
    loop {
        let before = todo.len();
        todo.retain(|(name, part)| {
            let up = part.parent.clone().unwrap_or_else(|| "HULL".to_string());
            let Some(&f) = frames.get(&up) else { return true };
            let e = match part.mesh.clone() {
                Some(m) => spawn(commands, f, m, part.at),
                None => {
                    let e = commands.spawn((part.at, Visibility::default())).id();
                    commands.entity(f).add_child(e);
                    e
                }
            };
            commands.entity(e).insert(MovingPart { name: (*name).clone(), rest: part.at });
            frames.insert((*name).clone(), e);
            false
        });
        let mut grew = todo.len() < before;
        if turret_gun.is_none()
            && let Some(&f) = tur_on.as_ref().and_then(|on| frames.get(on))
        {
            let (t, g) = turret_and_gun(commands, f, p.parts.get("TURRET").map_or(Vec3::ZERO, |t| t.at.translation));
            frames.insert("TURRET".to_string(), t);
            frames.insert("GUN".to_string(), g);
            turret_gun = Some((t, g));
            grew = true;
        }
        if todo.is_empty() || !grew {
            break;
        }
    }
    if let Some(w) = Walker::of(p, &frames) {
        commands.entity(root).insert(w);
    }
    let (turret, gun) = turret_gun.unwrap_or_else(|| turret_and_gun(commands, root, Vec3::ZERO));
    let frame = |name: &str| match name {
        "HULL" => Some(hull),
        "TURRET" => Some(turret),
        "GUN" => Some(gun),
        _ => None,
    };
    for name in ["HULL", "TURRET", "GUN"] {
        if let (Some(f), Some(m)) = (frame(name), p.parts.get(name).and_then(|q| q.mesh.clone())) {
            spawn(commands, f, m, Transform::IDENTITY);
        }
    }
    let running = p.running.clone().unwrap_or_default();
    let mut tyres = Vec::new();
    for (name, part) in p.parts.iter().filter(|(n, _)| !is_moving(n) && (shown(n, None) || n.starts_with("UPG.") && n.ends_with(".0"))) {
        let (Some(f), Some(m)) = (part.parent.as_deref().and_then(frame), part.mesh.clone()) else { continue };
        let e = spawn(commands, f, m, part.at);
        if name.starts_with("TYRE.") || name.starts_with("WHEEL.") {
            let r = if name.starts_with("WHEEL.") { running.wheel_r } else { part.at.translation.y.max(0.3) };
            tyres.push((e, part.at, r));
        }
    }
    if let (Some(r), Some(shoe)) = (&p.running, p.parts.get("TRACK.SHOE").and_then(|q| q.mesh.clone())) {
        let th = (r.thick / 2.0).max(p.shoe_half);
        for (side, tag) in [(1.0, "WHEEL.L."), (-1.0, "WHEEL.R.")] {
            let wheels: Vec<Vec2> = p.parts.iter().filter(|(n, _)| n.starts_with(tag)).map(|(_, w)| Vec2::new(w.at.translation.z, w.at.translation.y)).collect();
            if wheels.is_empty() {
                continue;
            }
            for (at, turn) in lay_shoes(&track_path(r, &wheels, th), r.shoe) {
                spawn(commands, hull, shoe.clone(), Transform::from_xyz(side * r.track_x, at.y, at.x).with_rotation(Quat::from_rotation_x(turn)));
            }
        }
    }
    (turret, tyres)
}

/// The model of the tank once fitted, so it is fitted once.
#[derive(Component)]
pub struct ModelFitted;

/// When the tank's model is read: the stand-in boxes go, the model's parts go on the same moving frames (the hull,
/// the turret, the gun and its barrel), and the shoes are laid round the wheels.
#[allow(clippy::type_complexity)]
pub fn fit_tank_model(
    mut commands: Commands,
    cfg: Res<GameConfig>,
    models: Res<VehicleModels>,
    roots: Query<Entity, (With<TankModel>, Without<ModelFitted>)>,
    mut turrets: Query<(Entity, &mut Transform), (With<TurretModel>, Without<GunModel>, Without<BarrelModel>)>,
    mut guns: Query<(Entity, &mut Transform), (With<GunModel>, Without<BarrelModel>)>,
    mut barrels: Query<(Entity, &mut Transform, &mut BarrelRest), With<BarrelModel>>,
    stand_ins: Query<Entity, With<StandIn>>,
    children: Query<&Children>,
    meshes: Option<Res<Assets<Mesh>>>,
) {
    let Ok(root) = roots.single() else { return };
    let m = &cfg.tank_model;
    // the player's tank in the player's colours (a Rats' hull too: [`Paint::Players`])
    let (Some(p), Some(mat)) = (models.for_player(&m.model), models.material.clone()) else { return };
    // the main gun: GUN, or the mech's left arm's gun (design/ratti-nuove-unita.md 1.1: the left arm holds the tank's
    // main weapon, the right a second one)
    let gun_name = if p.parts.contains_key("GUN") { "GUN" } else { "GUN.L" };
    let (Some(hull_part), Some(tur_part), Some(gun_part)) = (p.parts.get("HULL"), p.parts.get("TURRET"), p.parts.get(gun_name)) else {
        warn!("the model {} has no HULL, TURRET or GUN: the stand-in stays", m.model);
        commands.entity(root).insert(ModelFitted);
        return;
    };
    let (Ok((turret, mut ttr)), Ok((gun, mut gtr)), Ok((barrel, mut btr, mut rest))) = (turrets.single_mut(), guns.single_mut(), barrels.single_mut()) else { return };
    // the tank's own boxes only: the soldiers' stand-ins are theirs to swap (soldier_model.rs)
    for e in children.iter_descendants(root).filter(|e| stand_ins.contains(*e)) {
        commands.entity(e).despawn();
    }
    let s = m.model_scale;
    let weapon = Some(m.weapon_tag.as_str()).filter(|t| p.parts.contains_key(&format!("UPG.{t}.0")));
    let mesh_of = |part: &Part, at: Transform| part.mesh.clone().map(|h| (Mesh3d(h), MeshMaterial3d(mat.clone()), at));
    // The hull: its own frame scaled; the turret and the gun on the moving frames, at the model's places. The turret
    // rides on the hull's frame, so it lifts, pitches and rolls with the hull settling on its wheels (rig_tank) and
    // turns only round the hull's own up: it sits on its ring on any slope.
    // The mech's torso (its TURRET) rides on its pelvis and its gun on its right arm, moving parts placed below.
    let hull = commands.spawn((Transform::from_scale(Vec3::splat(s)), Visibility::default())).id();
    commands.entity(root).add_child(hull);
    let tur_on = tur_part.parent.clone().filter(|n| is_moving(n));
    let gun_on = gun_part.parent.clone().filter(|n| is_moving(n));
    let mut frames: HashMap<String, Entity> = HashMap::from([("HULL".to_string(), hull)]);
    if tur_on.is_none() {
        commands.entity(hull).add_child(turret);
        ttr.translation = hull_part.at.transform_point(tur_part.at.translation);
        frames.insert("TURRET".to_string(), turret);
    } else {
        ttr.translation = tur_part.at.translation;
    }
    if gun_on.is_none() {
        frames.insert(gun_name.to_string(), barrel);
    }
    ttr.scale = Vec3::ONE;
    gtr.translation = gun_part.at.translation;
    btr.translation = Vec3::ZERO;
    rest.0 = 0.0;
    // The mech: its main gun's arm raises with the elevation, round its shoulder. The gun's pivot goes where the
    // arm's shoulder is, the arm on the pivot, the gun's frame (the barrel, its recoil) on the arm's hand; the other
    // arms follow the pivot's elevation ([`RaisedArm`], [`raise_arms`]).
    let arm = gun_on.clone();
    let arm_part = arm.as_ref().and_then(|a| p.parts.get(a));
    let arm_up = arm_part.map(|a| a.parent.clone().unwrap_or_else(|| "HULL".to_string()));
    // the moving parts (the Rats' hulls'), each a frame of its own on the part it rides on, parents first; the turret
    // and the gun go on theirs once they are there
    let mut todo: Vec<(&String, &Part)> = p.parts.iter().filter(|(n, _)| is_moving(n) && n.as_str() != gun_name).collect();
    todo.sort_by_key(|(n, _)| n.as_str());
    loop {
        let before = todo.len();
        todo.retain(|(name, part)| {
            let raised = arm.as_deref() == Some(name.as_str());
            let up = if raised { PIVOT.to_string() } else { part.parent.clone().unwrap_or_else(|| "HULL".to_string()) };
            let Some(&f) = frames.get(&up) else { return true };
            // the raised arm sits on the pivot, which is at its shoulder already
            let at = if raised { Transform { translation: Vec3::ZERO, ..part.at } } else { part.at };
            let mut e = commands.spawn((at, Visibility::default(), MovingPart { name: (*name).clone(), rest: at }));
            if let Some(b) = mesh_of(part, at) {
                e.insert(b);
            }
            if arm.is_some() && !raised && name.starts_with("ARM.") && part.parent.as_deref() == arm_up.as_deref() {
                e.insert(RaisedArm(at.rotation));
            }
            let e = e.id();
            commands.entity(f).add_child(e);
            frames.insert((*name).clone(), e);
            false
        });
        let mut grew = todo.len() < before;
        if let Some(&f) = tur_on.as_ref().and_then(|n| frames.get(n))
            && !frames.contains_key("TURRET")
        {
            commands.entity(f).add_child(turret);
            frames.insert("TURRET".to_string(), turret);
            grew = true;
        }
        if let (Some(a), Some(&f)) = (arm_part, arm_up.as_ref().and_then(|n| frames.get(n)))
            && !frames.contains_key(PIVOT)
        {
            commands.entity(f).add_child(gun);
            gtr.translation = a.at.translation;
            frames.insert(PIVOT.to_string(), gun);
            grew = true;
        }
        if let Some(&f) = gun_on.as_ref().and_then(|n| frames.get(n))
            && !frames.contains_key(gun_name)
        {
            commands.entity(f).add_child(barrel);
            btr.translation = gun_part.at.translation;
            rest.0 = gun_part.at.translation.z;
            frames.insert(gun_name.to_string(), barrel);
            grew = true;
        }
        if todo.is_empty() || !grew {
            break;
        }
    }
    if let Some(w) = Walker::of(p, &frames) {
        commands.entity(root).insert(w);
    }
    let frame = |name: &str| frames.get(name).copied();
    let mut plain_gun = None;
    for (name, part, at) in [("HULL", hull_part, Transform::IDENTITY), ("TURRET", tur_part, Transform::IDENTITY), (gun_name, gun_part, Transform::IDENTITY)] {
        if let (Some(f), Some(b)) = (frame(name), mesh_of(part, at)) {
            // the plain barrel: hidden while a weapon drawn for the hull is mounted (dress_tank)
            let vis = if name == gun_name && weapon.is_some() { Visibility::Hidden } else { Visibility::Inherited };
            let e = commands.spawn((b, vis)).id();
            commands.entity(f).add_child(e);
            if name == gun_name {
                plain_gun = Some(e);
            }
        }
    }
    let mut placed: HashMap<String, Entity> = HashMap::new();
    let mut upg = Vec::new();
    for (name, part) in &p.parts {
        // every upgrade level and weapon is fitted, shown by the loadout (dress_tank); the rest as built
        let is_upg = name.starts_with("UPG.");
        if is_moving(name) || !is_upg && !shown(name, weapon) {
            continue;
        }
        let Some(f) = part.parent.as_deref().and_then(frame) else { continue };
        if let Some(b) = mesh_of(part, part.at) {
            let vis = if shown(name, weapon) { Visibility::Inherited } else { Visibility::Hidden };
            let e = commands.spawn((b, vis)).id();
            commands.entity(f).add_child(e);
            if is_upg {
                upg.push((name.clone(), e));
            } else {
                placed.insert(name.clone(), e);
            }
        }
    }
    let has_bay = p.parts.keys().any(|n| n.starts_with("UPG.BAY."));
    // the running gear's swap shapes by the Cingoli level (assetTracks): the base and the kit meshes by name
    let mut kit: HashMap<String, Handle<Mesh>> = p.parts.iter().filter(|(n, _)| n.starts_with("KIT.") || *n == "TRACK.SHOE").filter_map(|(n, q)| q.mesh.clone().map(|m| (n.clone(), m))).collect();
    for (n, q) in p.parts.iter().filter(|(n, _)| n.starts_with("WHEEL.") || n.starts_with("SPROCKET.") || n.starts_with("IDLER.")) {
        if let Some(m) = q.mesh.clone() {
            kit.insert(n.clone(), m);
        }
    }
    let gear: Vec<(String, Entity)> = placed.iter().filter(|(n, _)| n.starts_with("WHEEL.") || n.starts_with("SPROCKET.") || n.starts_with("IDLER.")).map(|(n, e)| (n.clone(), *e)).collect();
    // The two chains of shoes round each side's wheels.
    let mut shoes: [Vec<Entity>; 2] = [Vec::new(), Vec::new()];
    let th = p.running.as_ref().map_or(0.0, |r| (r.thick / 2.0).max(p.shoe_half));
    if let (Some(r), Some(shoe)) = (&p.running, p.parts.get("TRACK.SHOE").and_then(|s| s.mesh.clone())) {
        for (k, (side, tag)) in [(1.0, "WHEEL.L."), (-1.0, "WHEEL.R.")].into_iter().enumerate() {
            let wheels: Vec<Vec2> = p.parts.iter().filter(|(n, _)| n.starts_with(tag)).map(|(_, w)| Vec2::new(w.at.translation.z, w.at.translation.y)).collect();
            for (at, turn) in lay_shoes(&track_path(r, &wheels, th), r.shoe) {
                let e = commands
                    .spawn((Mesh3d(shoe.clone()), MeshMaterial3d(mat.clone()), Transform::from_xyz(side * r.track_x, at.y, at.x).with_rotation(Quat::from_rotation_x(turn))))
                    .id();
                commands.entity(hull).add_child(e);
                shoes[k].push(e);
            }
        }
    }
    // The rig: what moves with the ground and the driving (js/assets.js makeAssetVehicle's rig).
    let side_of = |n: &str| if n.contains(".L") { 1.0 } else { -1.0 };
    let pick = |pre: &str| -> Vec<(String, Entity)> { placed.iter().filter(|(n, _)| n.starts_with(pre)).map(|(n, e)| (n.clone(), *e)).collect() };
    let running = p.running.clone().unwrap_or_default();
    let wheels = pick("WHEEL.")
        .into_iter()
        .map(|(n, e)| Wheel { e, side: side_of(&n), rest: p.parts[&n].at, r: running.wheel_r, off: 0.0, spin: 0.0 })
        .collect();
    let gears = pick("SPROCKET.")
        .into_iter()
        .map(|(n, e)| (n, e, running.sprocket[2]))
        .chain(pick("IDLER.").into_iter().map(|(n, e)| (n, e, running.idler[2])))
        .map(|(n, e, r)| Wheel { e, side: side_of(&n), rest: p.parts[&n].at, r, off: 0.0, spin: 0.0 })
        .collect();
    let ants = pick("ANT.").into_iter().map(|(n, e)| Ant { e, rest: p.parts[&n].at, t: Vec2::ZERO, v: Vec2::ZERO }).collect();
    let debris = pick("DEBRIS.").into_iter().map(|(n, e)| (e, p.parts[&n].at)).collect();
    // the modular tank's wheels on springs of their own, the hovertank's flight (suspension.rs)
    let bounds = |part: &Part| part.mesh.as_ref().and_then(|h| meshes.as_ref()?.get(h)).and_then(mesh_box);
    let half_y = |part: &Part| bounds(part).map(|(lo, hi)| (hi - lo) / 2.0);
    let mut own_wheels: Vec<(Entity, String, Transform, f32)> = p
        .parts
        .iter()
        .filter(|(n, _)| n.starts_with("WHEEL.") && is_moving(n))
        .filter_map(|(n, q)| Some((*frames.get(n)?, n.clone(), q.at, half_y(q).map_or(running.wheel_r, |h| h.y))))
        .collect();
    own_wheels.sort_by(|a, b| a.1.cmp(&b.1));
    let sprung = super::suspension::Sprung::of(own_wheels);
    let hover = p.hover.then(|| {
        let (lo, hi) = bounds(hull_part).unwrap_or((Vec3::new(-1.5, 0.0, -3.5), Vec3::new(1.5, 1.0, 3.5)));
        super::suspension::Hover::of(lo, hi)
    });
    commands.entity(root).insert((
        ModelFitted,
        TankRig {
            hull,
            turret,
            gun,
            turret_at: Transform::from_translation(ttr.translation).with_scale(ttr.scale),
            running,
            th,
            wheels,
            gears,
            shoes,
            phase: [0.0; 2],
            ants,
            debris,
            prev: None,
            adj: None,
            vl: 0.0,
            recoil: 0.0,
            blast: None,
            upg,
            plain_gun,
            has_bay,
            kit,
            gear,
            dressed: None,
            barrel,
            looks_done: false,
            weapon: None,
            right_weapon: None,
            frames,
            sprung,
            hover,
            lift: 0.0,
        },
    ));
    let _ = gun;
}

/// Each frame, where the model has the turret's ring on the hull and the coax's muzzle on the turret, told to the
/// tank ([`Tank::turret_at`], [`Tank::coax_at`], metres): the turret turns round its own ring and the coax fires
/// from its own muzzle, as drawn (the director, 2026-12-11: the rounds came from the hull's middle). Read from last
/// frame's placed parts; the coax's muzzle is the front of the coaxial gun shown (the loadout's level).
fn mark_mounts(
    rigs: Query<(&TankRig, &GlobalTransform), With<TankModel>>,
    parts: Query<(&GlobalTransform, Option<&Aabb>, &InheritedVisibility)>,
    mut tanks: Query<&mut Tank>,
) {
    let (Ok((rig, root)), Ok(mut tank)) = (rigs.single(), tanks.single_mut()) else { return };
    // the drawn hull's ride over its ground (the hovertank's flight, the modular tank's springs): the muzzles rise with it
    let lift = if rig.blast.is_some() { 0.0 } else { rig.lift };
    if (tank.lift_m - lift).abs() > 1e-4 {
        tank.lift_m = lift;
    }
    let Ok((tur, _, _)) = parts.get(rig.turret) else { return };
    if rig.blast.is_some() {
        return;
    }
    let yaw = |g: &GlobalTransform| {
        let f = g.rotation() * Vec3::Z;
        f.x.atan2(f.z)
    };
    let (r, t) = (root.translation(), tur.translation());
    let at = crate::systems::tank::turn((t - r).xz(), -yaw(root));
    let coax = rig
        .upg
        .iter()
        .filter(|(n, _)| n.starts_with("UPG.COAX."))
        .filter_map(|(_, e)| parts.get(*e).ok())
        .find(|(_, b, v)| v.get() && b.is_some())
        .and_then(|(g, b, _)| b.map(|b| g.transform_point(Vec3::new(b.center.x, b.center.y, b.center.z + b.half_extents.z))))
        .map(|w| {
            let p = crate::systems::tank::turn((w - t).xz(), -yaw(tur));
            // over the hull's ride height: the model's muzzle is drawn lifted, and coax_muzzle adds the lift itself
            Vec3::new(p.x, w.y - r.y - lift, p.y)
        });
    if !at.is_finite() || coax.is_some_and(|c| !c.is_finite()) {
        return;
    }
    let moved = tank.turret_at.distance(at) > 1e-3 || tank.coax_at.zip(coax).map_or(tank.coax_at.is_some() != coax.is_some(), |(a, b)| a.distance(b) > 1e-3);
    if moved {
        tank.turret_at = at;
        tank.coax_at = coax;
    }
}

/// A wheel of the rig: its entity, side (1 left, -1 right), place at rest, radius, how far its spring has it off its
/// rest, and how far it has turned.
pub struct Wheel {
    pub e: Entity,
    pub side: f32,
    pub rest: Transform,
    pub r: f32,
    pub off: f32,
    pub spin: f32,
}

/// An aerial: its entity, place at rest, its sway (about x and z) and the sway's speed.
pub struct Ant {
    pub e: Entity,
    pub rest: Transform,
    pub t: Vec2,
    pub v: Vec2,
}

/// A piece thrown by the blast: where it is in its parent's frame, how it turns, its speed and spin, and whether it
/// has landed.
pub struct Fly {
    pub e: Entity,
    pub at: Transform,
    pub v: Vec3,
    pub w: Vec3,
    pub rest: bool,
    /// On the hull's frame (hull units: the debris and the turret) or the tank's (metres).
    pub on_hull: bool,
}

/// The tank's moving parts (js/assets.js rigUpdate, rigBlast): the hull settling on its wheels, the wheels turning,
/// the track sliding round them, the aerials swaying, and in the blast the turret and the loose pieces flying off.
#[derive(Component)]
pub struct TankRig {
    pub hull: Entity,
    pub turret: Entity,
    /// The gun's pivot (its elevation): the hull's own tilt on its wheels taken off it, so the barrel points where
    /// the gun aims.
    pub gun: Entity,
    pub turret_at: Transform,
    pub running: Running,
    pub th: f32,
    pub wheels: Vec<Wheel>,
    pub gears: Vec<Wheel>,
    pub shoes: [Vec<Entity>; 2],
    /// The ground each side's track has covered (m), for its shoes' places.
    pub phase: [f32; 2],
    pub ants: Vec<Ant>,
    pub debris: Vec<(Entity, Transform)>,
    /// Last frame's place and heading.
    pub prev: Option<(Vec2, f32)>,
    /// The hull's lift, pitch and roll on its wheels (a, b, c of rigUpdate), eased.
    pub adj: Option<Vec3>,
    /// Last frame's forward speed and the gun's recoil, for the aerials' push.
    pub vl: f32,
    pub recoil: f32,
    pub blast: Option<Vec<Fly>>,
    /// Every upgrade level and weapon fitted (UPG.*), by name; the plain barrel; whether the model has a troop bay.
    pub upg: Vec<(String, Entity)>,
    pub plain_gun: Option<Entity>,
    pub has_bay: bool,
    /// The track shoe, the running gear's own meshes and their kit shapes by name; the wheels, sprockets and idlers.
    pub kit: HashMap<String, Handle<Mesh>>,
    pub gear: Vec<(String, Entity)>,
    /// The weapon tag and the levels last shown.
    pub dressed: Option<(Option<String>, [u32; 9])>,
    /// The gun's frame (the modules on the mantlet ride on it); the looks mounted already.
    pub barrel: Entity,
    pub looks_done: bool,
    /// The weapon mounted on the standard mount (its id) and the parts drawn for it ([`mount_weapon`]).
    pub weapon: Option<(String, Vec<Entity>)>,
    /// The weapon drawn on the mech's right arm (its id), with the main one's in `weapon`; `None` with none there.
    pub right_weapon: Option<String>,
    /// The model's frames by contract name (HULL, TURRET, the gun's, each moving part's), where a socket's owner is.
    pub frames: HashMap<String, Entity>,
    /// A hull on wheels of its own (its WHEEL.<side>.<n> moving parts: the modular tank) on its springs, or a hull that
    /// flies (the hovertank): src/presentation/suspension.rs. Neither for the tracked hulls.
    pub sprung: Option<super::suspension::Sprung>,
    pub hover: Option<super::suspension::Hover>,
    /// How far the drawn hull rides over the root this frame (metres; 0 for the hulls on the ground): told to the tank
    /// as [`Tank::lift_m`], so the muzzles rise with it.
    pub lift: f32,
}

/// The frame name of the mech's gun pivot at its arm's shoulder ([`fit_tank_model`]).
const PIVOT: &str = "GUN.PIVOT";

/// An arm of the mech that follows the main gun's elevation (its rest turn): the arm that does not hold the main
/// gun (design/ratti-nuove-unita.md 1.1: the two arms raise their weapons together).
#[derive(Component, Clone, Copy, Debug)]
pub struct RaisedArm(pub Quat);

/// Each frame: the mech's other arms raised as far as the main gun's pivot (its elevation, tank_view.rs).
pub fn raise_arms(rigs: Query<&TankRig>, guns: Query<&Transform, (With<GunModel>, Without<RaisedArm>)>, mut arms: Query<(&RaisedArm, &mut Transform)>) {
    let Some(el) = rigs.iter().find_map(|r| guns.get(r.gun).ok()).map(|t| t.rotation) else { return };
    for (rest, mut tr) in &mut arms {
        tr.rotation = rest.0 * el;
    }
}

/// The weapon's model path for weapon `id` on a hull with the standard mount: its own, else the stock gun's (the id
/// whose tag is `weapon_tag`), so a weapon not yet drawn still shows a gun.
pub fn weapon_model<'a>(m: &'a super::tank_view::TankModelCfg, id: &str) -> Option<&'a String> {
    m.weapon_models.get(id).or_else(|| m.weapon_tags.iter().find(|(_, t)| **t == m.weapon_tag).and_then(|(k, _)| m.weapon_models.get(k)))
}

/// The main weapon on the hull's standard mount (design/pipeline-modelli.md 4.1): the hull's `SOCK.gun.1` on the
/// turret takes the weapon's plate (MANT) where it is, and the gun's frame (on the hull's GUN, the elevation axis)
/// takes what elevates (GUN). The weapon mounted in the workshop shows at once; a hull without the mount keeps the
/// weapons drawn in it (dress_tank).
pub fn mount_weapon(
    mut commands: Commands,
    cfg: Res<GameConfig>,
    lo: Option<Res<crate::systems::loadout::Loadout>>,
    arms: Option<Res<crate::systems::mech::MechArms>>,
    models: Res<VehicleModels>,
    mut rigs: Query<&mut TankRig>,
) {
    let m = &cfg.tank_model;
    let (Some(hull), Some(mat)) = (models.built.get(&m.model), models.material.clone()) else { return };
    // the standard mount; on the mech the left arm's (its main gun's, mirrored: design/ratti-nuove-unita.md 1.1), and
    // the right arm's for the second weapon
    let socks: Vec<&Socket> = hull.sockets.iter().filter(|k| k.kind == "gun").collect();
    let on_arm = |a: &str| socks.iter().copied().find(|k| k.owner.as_deref() == Some(a));
    let Some(sock) = on_arm("ARM.L").or_else(|| socks.first().copied()) else { return };
    let mech = sock.owner.as_deref() == Some("ARM.L");
    let right = on_arm("ARM.R").filter(|_| mech);
    // `RUSTLINE_WEAPON_SHOT=<id>` (the evidence of production/qa/evidence, with `--shot`): that weapon on the mount
    let id = match (std::env::var("RUSTLINE_WEAPON_SHOT").ok().filter(|s| !s.is_empty()), &lo) {
        (Some(w), _) => w,
        (None, Some(l)) => l.weapon.clone(),
        (None, None) => m.weapon_tags.iter().find(|(_, t)| **t == m.weapon_tag).map_or_else(String::new, |(k, _)| k.clone()),
    };
    let Some(path) = weapon_model(m, &id) else { return };
    let Some(w) = models.built.get(path) else { return }; // still loading, or not readable
    // the right arm's own weapon (MechArms::weapon, the loadout's second, any of the 21): on any model with a gun
    // socket on ARM.R and its GUN.R frame; none picked, the arm keeps the gun drawn in the model
    let right_id = right.and(arms.as_deref().and_then(|a| a.weapon.clone()));
    let wr = match right_id.as_deref().and_then(|r| weapon_model(m, r)) {
        Some(p) => match models.built.get(p) {
            Some(wr) => Some(wr),
            None => return, // still loading
        },
        None => None,
    };
    for mut rig in &mut rigs {
        if rig.weapon.as_ref().is_some_and(|(k, _)| *k == id) && rig.right_weapon == right_id {
            continue;
        }
        if let Some((_, old)) = rig.weapon.take() {
            for e in old {
                commands.entity(e).despawn();
            }
        }
        let mut drawn = Vec::new();
        // the mantlet on its socket's frame: the turret, or the mech's arm
        let owner = |k: &Socket| k.owner.as_deref().filter(|o| o.starts_with("ARM.")).and_then(|o| rig.frames.get(o).copied()).unwrap_or(rig.turret);
        // the left arm's weapon mirrored, so what sticks out goes towards the torso on both arms (1.1)
        let mirror = Transform::from_scale(Vec3::new(-1.0, 1.0, 1.0));
        let flip = if mech { mirror } else { Transform::IDENTITY };
        for (name, frame, at) in [("MANT", owner(sock), sock.at * flip), ("GUN", rig.barrel, flip)] {
            if let Some(mesh) = w.parts.get(name).and_then(|p| p.mesh.clone()) {
                let e = commands.spawn((Mesh3d(mesh), MeshMaterial3d(mat.clone()), at)).id();
                commands.entity(frame).add_child(e);
                drawn.push(e);
            }
        }
        // The mech's right arm: its own weapon's model, its effect points named `.R` (where its rockets, beam and flame
        // start); the sheet's own drawn guns hidden under the weapons mounted (under_mounted_gun: the mech's arms', the
        // modular tank's on its GUN).
        let right_gun = rig.frames.get("GUN.R").copied();
        let mut right_drawn = false;
        if let (Some(ls), Some(gl), Some(wr)) = (right, right_gun, wr) {
            right_drawn = true;
            for (name, frame, at) in [("MANT", owner(ls), ls.at), ("GUN", gl, Transform::IDENTITY)] {
                if let Some(mesh) = wr.parts.get(name).and_then(|p| p.mesh.clone()) {
                    let e = commands.spawn((Mesh3d(mesh), MeshMaterial3d(mat.clone()), at)).id();
                    commands.entity(frame).add_child(e);
                    drawn.push(e);
                }
            }
            for (name, owner_name, at) in &wr.fx {
                let (frame, at) = if owner_name.as_deref() == Some("MANT") { (owner(ls), ls.at * *at) } else { (gl, *at) };
                let e = commands.spawn((at, Visibility::default(), FxNode(format!("{name}.R")))).id();
                commands.entity(frame).add_child(e);
                drawn.push(e);
            }
            if let (Some(p), Some(_)) = (wr.parts.get("PILOT"), &m.pilot_flame) {
                let e = commands.spawn((p.at, Visibility::default(), PilotFlame)).id();
                commands.entity(gl).add_child(e);
                drawn.push(e);
            }
        }
        for (n, &e) in &rig.frames {
            let hide = match n.as_str() {
                "WEAPON.R" => right_drawn,
                n if under_mounted_gun(n) => true,
                _ => continue,
            };
            commands.entity(e).insert(if hide { Visibility::Hidden } else { Visibility::Inherited });
        }
        // the flamethrower's pilot flame: a point on the GUN at the nozzle, where plumes.rs lights a small fire
        if let (Some(p), Some(_)) = (w.parts.get("PILOT"), &m.pilot_flame) {
            let e = commands.spawn((p.at, Visibility::default(), PilotFlame)).id();
            commands.entity(rig.barrel).add_child(e);
            drawn.push(e);
        }
        // the effect points: on the gun's frame (or the plate's), where the weapons' effects start (heavy.rs FxPoints)
        let mant_frame = owner(sock);
        for (name, owner, at) in &w.fx {
            let (frame, at) = if owner.as_deref() == Some("MANT") {
                (mant_frame, sock.at * flip * *at)
            } else {
                (rig.barrel, flip * *at)
            };
            let e = commands
                .spawn((at, Visibility::default(), FxNode(name.clone())))
                .id();
            commands.entity(frame).add_child(e);
            drawn.push(e);
        }
        rig.weapon = Some((id.clone(), drawn));
        rig.right_weapon = right_id.clone();
    }
}

/// An effect point of the mounted weapon's model ([`mount_weapon`]): its `FX.*` name.
#[derive(Component, Clone, Debug)]
pub struct FxNode(pub String);

/// Each frame, once the places are worked out: the mounted weapon's effect points in the world, each with the way
/// it looks (its +z, the barrel's way), for the weapons' effects (heavy.rs FxPoints). Only our tank's own, the ones
/// [`mount_weapon`] drew for it (the mech's right arm's `.R` among them), never another model's in the field, so a
/// shot of ours never leaves from a Rats hull's barrel. None while the weapon has no model with points: the effects
/// keep their fixed points.
pub fn track_fx_nodes(
    rigs: Query<&TankRig>,
    nodes: Query<(&FxNode, &GlobalTransform)>,
    heavy: Option<ResMut<crate::systems::heavy::Heavy>>,
) {
    let Some(mut heavy) = heavy else { return };
    let mounted = rigs.iter().find_map(|r| r.weapon.as_ref());
    let weapon = mounted.map(|(k, _)| k.clone()).unwrap_or_default();
    let at: Vec<(String, Vec3, Vec3)> = mounted
        .into_iter()
        .flat_map(|(_, drawn)| drawn.iter())
        .filter_map(|e| nodes.get(*e).ok())
        .map(|(n, g)| (n.0.clone(), g.translation(), g.rotation() * Vec3::Z))
        .collect();
    if heavy.fx_points.weapon != weapon && !at.is_empty() {
        let names: Vec<String> = at
            .iter()
            .map(|p| format!("{} verso ({:.2}, {:.2}, {:.2})", p.0, p.2.x, p.2.y, p.2.z))
            .collect();
        println!(
            "rustline armi: punti degli effetti di {weapon}: {}",
            names.join(", ")
        );
    }
    if heavy.fx_points.weapon != weapon || heavy.fx_points.at != at {
        heavy.fx_points = crate::systems::heavy::FxPoints { weapon, at };
    }
}

/// A weapon's pilot flame ([`mount_weapon`]): the point at its nozzle where a small fire always burns (plumes.rs);
/// it looks along +z, the barrel's way.
#[derive(Component, Clone, Copy, Debug)]
pub struct PilotFlame;

/// The pilot flame's flicker at time `t` (s): (length, width) as shares of its rest size. Two waves at unrelated
/// rates so it never settles into a beat; the length swings by `k`, the width by half of it.
pub fn pilot_flicker(t: f32, hz: f32, k: f32) -> (f32, f32) {
    let w = std::f32::consts::TAU * hz * t;
    let n = 0.6 * w.sin() + 0.4 * (2.37 * w + 1.3).sin();
    (1.0 + k * n, 1.0 + 0.5 * k * (1.7 * w + 0.4).sin())
}

/// The loadout on the model (js/modules.js dressTank): each fitted level and weapon shown or hidden by the systems'
/// levels and the weapon mounted ([`upg_shown`]); the plain barrel only when the weapon has no model for this hull; the
/// Cingoli's shoes and wheels swapped by its level (assetTracks). Done again whenever the loadout changes.
pub fn dress_tank(
    cfg: Res<GameConfig>,
    lo: Option<Res<crate::systems::loadout::Loadout>>,
    mut rigs: Query<&mut TankRig>,
    mut vis: Query<&mut Visibility>,
    mut meshes: Query<&mut Mesh3d>,
) {
    use crate::systems::loadout::STD_IDS;
    for mut rig in &mut rigs {
        let lv: [u32; 9] = std::array::from_fn(|i| lo.as_ref().map_or(0, |l| l.lvl(STD_IDS[i])));
        let tag = match &lo {
            Some(l) => cfg.tank_model.weapon_tags.get(&l.weapon).cloned(),
            None => Some(cfg.tank_model.weapon_tag.clone()),
        }
        .filter(|t| rig.upg.iter().any(|(n, _)| *n == format!("UPG.{t}.0")));
        let key = (tag.clone(), lv);
        if rig.dressed.as_ref() == Some(&key) {
            continue;
        }
        let level = |id: &str| STD_IDS.iter().position(|s| *s == id).map_or(0, |i| lv[i]);
        for (name, e) in &rig.upg {
            let Some((sys, k)) = name.strip_prefix("UPG.").and_then(|r| r.rsplit_once('.')) else { continue };
            let on = upg_shown(sys, k.parse().unwrap_or(0), &level, tag.as_deref(), rig.has_bay);
            if let Ok(mut v) = vis.get_mut(*e) {
                *v = if on { Visibility::Inherited } else { Visibility::Hidden };
            }
        }
        if let Some(g) = rig.plain_gun
            && let Ok(mut v) = vis.get_mut(g)
        {
            *v = if tag.is_some() { Visibility::Hidden } else { Visibility::Inherited };
        }
        let tracks = level("tracks");
        let shoe = [(2, "KIT.SHOE2"), (1, "KIT.SHOE1")].into_iter().find(|(l, _)| tracks >= *l).and_then(|(_, n)| rig.kit.get(n)).or_else(|| rig.kit.get("TRACK.SHOE")).cloned();
        if let Some(shoe) = shoe {
            for e in rig.shoes.iter().flatten() {
                if let Ok(mut m) = meshes.get_mut(*e) {
                    m.0 = shoe.clone();
                }
            }
        }
        for (name, e) in &rig.gear {
            let base = name.split('.').next().unwrap_or("");
            let m = if tracks >= 3 { rig.kit.get(&format!("KIT.{base}3")) } else { None }.or_else(|| rig.kit.get(name)).cloned();
            if let (Some(m), Ok(mut mm)) = (m, meshes.get_mut(*e)) {
                mm.0 = m;
            }
        }
        rig.dressed = Some(key);
    }
}

/// The looks asked for in `[tank_model] looks`, each on the first free socket that takes it (js/assets.js assetMount,
/// js/modules.js dressTank's `ids`), from its model fitted to this hull; once, when the models are read.
pub fn mount_looks(mut commands: Commands, cfg: Res<GameConfig>, models: Res<VehicleModels>, mut rigs: Query<&mut TankRig>) {
    let m = &cfg.tank_model;
    let (Some(hull), Some(mat)) = (models.built.get(&m.model), models.material.clone()) else { return };
    for mut rig in &mut rigs {
        if rig.looks_done {
            continue;
        }
        let paths: Vec<(String, &super::tank_view::ModuleCfg)> = m.looks.iter().filter_map(|l| m.modules.get(l)).map(|md| (module_path(&md.model, &m.model), md)).collect();
        if paths.iter().any(|(p, _)| !models.built.contains_key(p) && !models.failed.contains(p)) {
            continue; // a module still loading
        }
        let mut used = vec![false; hull.sockets.len()];
        for (path, md) in paths {
            let Some(part) = models.built.get(&path).and_then(|b| b.parts.get("MODULE")) else { continue };
            let Some(i) = mount(&hull.sockets, &used, &md.fits, md.size) else {
                warn!("il modulo {path} non trova un attacco libero");
                continue;
            };
            used[i] = true;
            let k = &hull.sockets[i];
            let frame = match k.owner.as_deref() {
                Some("TURRET") => rig.turret,
                Some("GUN") => rig.barrel,
                _ => rig.hull,
            };
            if let Some(mesh) = part.mesh.clone() {
                let e = commands.spawn((Mesh3d(mesh), MeshMaterial3d(mat.clone()), k.at)).id();
                commands.entity(frame).add_child(e);
            }
        }
        rig.looks_done = true;
    }
}

// js/assets.js rigUpdate and rigBlast's own numbers.
/// Per second, how fast the hull's lift, pitch and roll follow the ground, and a wheel its spring.
const SETTLE_RATE: f32 = 12.0;
const WHEEL_RATE: f32 = 14.0;
/// The most the hull pitches or rolls on its wheels (as a slope), and its lift's range (hull units).
const TILT_MAX: f32 = 0.25;
const LIFT_MIN: f32 = -0.3;
const LIFT_MAX: f32 = 0.8;
/// An aerial: its spring, its damping, the gun's kick, and how far speeding up and turning push it.
const ANT_SPRING: f32 = 70.0;
const ANT_DAMP: f32 = 4.5;
const ANT_KICK: f32 = -4.0;
const ANT_ACC_K: f32 = 0.025;
const ANT_TURN_K: f32 = 0.02;
/// The blast: gravity, a piece lands this far over the ground; the turret's and the debris' throw (up, spread) and spin.
const GRAVITY: f32 = 9.8;
const LAND_M: f32 = 0.15;
const TURRET_THROW: (f32, f32) = (9.0, 4.0);
const DEBRIS_THROW: (f32, f32) = (6.0, 7.0);
const SPIN: Vec3 = Vec3::new(7.0, 5.0, 7.0);

/// Each frame, after the tank is placed: the hull settles on its wheels, the wheels turn with the ground they cover,
/// the track slides round them, the aerials sway with the speeding up, the turning and the gun's kick (js/assets.js
/// rigUpdate). When the tank is lost, the turret is thrown (`turret_toss` of the times) and the loose pieces fly, fall
/// and land (rigBlast).
#[allow(clippy::too_many_arguments)]
pub fn rig_tank(
    cfg: Res<GameConfig>,
    time: Res<Time>,
    map: Option<Res<crate::world::VoxelMap>>,
    battle: Option<Res<crate::systems::combat::Battle>>,
    guns: Query<&crate::systems::gunnery::Gun>,
    mut rigs: Query<(&Transform, &mut TankRig), With<TankModel>>,
    mut parts: Query<&mut Transform, Without<TankRig>>,
    ramps: Option<Res<super::ramps::RampField>>,
) {
    let Some(map) = map else { return };
    let dt = time.delta_secs().clamp(0.0, 0.05);
    let s = cfg.tank_model.model_scale.max(1e-3);
    for (root, mut rig) in &mut rigs {
        let rig = &mut *rig;
        let ground = |p: Vec3| map.height_at(p.x, p.z);
        if battle.as_ref().is_some_and(|b| b.tank_hp <= 0.0) {
            blast(rig, root, &ground, dt, s, cfg.tank_model.turret_toss, &mut parts);
            continue;
        }
        let fwd = root.rotation * Vec3::Z;
        let heading = fwd.x.atan2(fwd.z);
        let pos = Vec2::new(root.translation.x, root.translation.z);
        let (mut df, mut dh) = (0.0, 0.0);
        if let Some((pp, ph)) = rig.prev {
            df = ((pos.x - pp.x) * heading.sin() + (pos.y - pp.y) * heading.cos()) / s;
            dh = crate::systems::tank::ang_diff(ph, heading);
            if df.abs() > 3.0 {
                (df, dh) = (0.0, 0.0); // a jump (a new map), not driving
            }
        }
        rig.prev = Some((pos, heading));
        let r = rig.running.clone();
        // The left track (+x) covers less ground in a left turn.
        let dist = [df - dh * r.track_x, df + dh * r.track_x];
        // What each road wheel needs to touch the ground (hull units), a plane through those needs (lift, pitch, roll),
        // and whatever the springs cannot take lifts the whole hull.
        let base = Transform { translation: root.translation, rotation: root.rotation, scale: Vec3::ONE };
        // The modular tank on its own wheels' springs, the hovertank in flight (suspension.rs): the drawn ground under
        // them (the wheels on the bed under any water, the hovertank over the water's surface).
        if rig.sprung.is_some() || rig.hover.is_some() {
            let d = super::suspension::Drive { base, s, df, dh, dt };
            let ramp = |p: Vec2| ramps.as_deref().and_then(|f| f.surface_m(p));
            let x = if let Some(sp) = rig.sprung.as_mut() {
                let bed = |p: Vec2| ramp(p).unwrap_or_else(|| bed_at(&map, p));
                let track_x = sp.wheels.iter().map(|w| w.rest.translation.x.abs()).sum::<f32>() / sp.wheels.len().max(1) as f32;
                sp.step(&cfg.tank_model.sprung, &d, &bed, track_x)
            } else {
                let top = |p: Vec2| ramp(p).unwrap_or_else(|| map.height_at(p.x, p.y));
                let recoil = guns.iter().next().map_or(0.0, |g| g.recoil);
                rig.hover.as_mut().map_or(Vec3::ZERO, |h| h.step(&cfg.tank_model.hover, &d, &top, recoil))
            };
            let settle = super::suspension::settle(x);
            if let Ok(mut h) = parts.get_mut(rig.hull) {
                h.translation.y = x.x * s;
                h.rotation = settle;
            }
            rig.lift = x.x * s;
            let yaw = parts.get(rig.turret).map_or(0.0, |t| t.rotation.to_euler(EulerRot::YXZ).0);
            if let Ok(mut g) = parts.get_mut(rig.gun) {
                g.rotation *= Quat::from_rotation_x(gun_lift(settle, yaw));
            }
            for w in rig.sprung.iter().flat_map(|sp| sp.wheels.iter()) {
                if let Ok(mut t) = parts.get_mut(w.e) {
                    *t = w.transform();
                }
            }
            continue;
        }
        let need: Vec<f32> = rig
            .wheels
            .iter()
            .map(|w| {
                let p = base.transform_point(w.rest.translation * s);
                (ground(p) + (w.r + 2.0 * rig.th) * s - p.y) / s
            })
            .collect();
        let n = rig.wheels.len().max(1) as f32;
        let zm = rig.wheels.iter().map(|w| w.rest.translation.z).sum::<f32>() / n;
        let nm = need.iter().sum::<f32>() / n;
        let (mut sb, mut sbz, mut sc, mut scx) = (0.0, 0.0, 0.0, 0.0);
        for (w, nd) in rig.wheels.iter().zip(&need) {
            let (dz, x) = (w.rest.translation.z - zm, w.rest.translation.x);
            sb += nd * dz;
            sbz += dz * dz;
            sc += nd * x;
            scx += x * x;
        }
        let b = if sbz > 0.0 { sb / sbz } else { 0.0 }.clamp(-TILT_MAX, TILT_MAX);
        let c = if scx > 0.0 { sc / scx } else { 0.0 }.clamp(-TILT_MAX, TILT_MAX);
        let mut a = nm - b * zm;
        for (w, nd) in rig.wheels.iter().zip(&need) {
            a = a.max(nd - b * w.rest.translation.z - c * w.rest.translation.x - r.travel);
        }
        let want = Vec3::new(a.clamp(LIFT_MIN, LIFT_MAX), b, c);
        let adj = rig.adj.get_or_insert(want);
        *adj += (want - *adj) * (dt * SETTLE_RATE).min(1.0);
        let adj = *adj;
        let settle = Quat::from_rotation_x(-adj.y.atan()) * Quat::from_rotation_z(adj.z.atan());
        if let Ok(mut h) = parts.get_mut(rig.hull) {
            h.translation.y = adj.x * s;
            h.rotation = settle;
        }
        // The turret rides on the settled hull: its tilt along the turret comes off the gun's elevation (the gun's
        // rotation was set this frame by pose_tank_model, so this is not piled up).
        let yaw = parts.get(rig.turret).map_or(0.0, |t| t.rotation.to_euler(EulerRot::YXZ).0);
        let lift = gun_lift(settle, yaw);
        if let Ok(mut g) = parts.get_mut(rig.gun) {
            g.rotation *= Quat::from_rotation_x(lift);
        }
        let kw = (dt * WHEEL_RATE).min(1.0);
        let track = |side: f32| dist[if side > 0.0 { 0 } else { 1 }];
        for (w, nd) in rig.wheels.iter_mut().zip(&need) {
            let tgt = (nd - adj.x - adj.y * w.rest.translation.z - adj.z * w.rest.translation.x).clamp(-r.travel, r.travel);
            w.off += (tgt - w.off) * kw;
            w.spin += track(w.side) / w.r.max(1e-3);
            if let Ok(mut t) = parts.get_mut(w.e) {
                t.translation = w.rest.translation + Vec3::Y * w.off;
                t.rotation = w.rest.rotation * Quat::from_rotation_x(w.spin);
            }
        }
        for g in &mut rig.gears {
            g.spin += track(g.side) / g.r.max(1e-3);
            if let Ok(mut t) = parts.get_mut(g.e) {
                t.rotation = g.rest.rotation * Quat::from_rotation_x(g.spin);
            }
        }
        // The shoes slide round each side's line, the line over the wheels as their springs have them.
        rig.phase[0] -= dist[0];
        rig.phase[1] -= dist[1];
        for (k, side) in [1.0f32, -1.0].into_iter().enumerate() {
            let ws: Vec<Vec2> = rig.wheels.iter().filter(|w| w.side == side).map(|w| Vec2::new(w.rest.translation.z, w.rest.translation.y + w.off)).collect();
            let laid = lay_shoes_n(&track_path(&r, &ws, rig.th), rig.shoes[k].len(), rig.phase[k]);
            for (e, (at, turn)) in rig.shoes[k].iter().zip(laid) {
                if let Ok(mut t) = parts.get_mut(*e) {
                    t.translation = Vec3::new(side * r.track_x, at.y, at.x);
                    t.rotation = Quat::from_rotation_x(turn);
                }
            }
        }
        // The aerials: a damped spring pushed by the speeding up, the turning, and the gun's kick.
        if dt > 0.0 {
            let vl = df / dt;
            let acc = (vl - rig.vl) / dt;
            let turn = dh / dt * vl;
            rig.vl = vl;
            let recoil = guns.iter().next().map_or(0.0, |g| g.recoil);
            let kick = if recoil > rig.recoil + 0.2 { ANT_KICK } else { 0.0 };
            rig.recoil = recoil;
            let push = Vec2::new((-acc * ANT_ACC_K).clamp(-0.5, 0.5), (turn * ANT_TURN_K).clamp(-0.4, 0.4));
            for an in &mut rig.ants {
                an.v += (-(an.t - push) * ANT_SPRING - an.v * ANT_DAMP) * dt + Vec2::new(kick, 0.0);
                an.t += an.v * dt;
                if let Ok(mut t) = parts.get_mut(an.e) {
                    t.rotation = an.rest.rotation * Quat::from_euler(EulerRot::XYZ, an.t.x, 0.0, an.t.y);
                }
            }
        }
    }
}

/// A mesh's box (its least and greatest corner), from its positions.
fn mesh_box(m: &Mesh) -> Option<(Vec3, Vec3)> {
    let Some(VertexAttributeValues::Float32x3(ps)) = m.attribute(Mesh::ATTRIBUTE_POSITION) else { return None };
    ps.iter().map(|p| Vec3::from(*p)).fold(None, |b, p| Some(b.map_or((p, p), |(lo, hi): (Vec3, Vec3)| (lo.min(p), hi.max(p)))))
}

/// The top of the ground under any water at `p` (metres): the bed a wheel rolls on in a ford.
fn bed_at(map: &crate::world::VoxelMap, p: Vec2) -> f32 {
    let [nx, _, nz] = map.world.dims();
    let ix = ((p.x / map.voxel_m) as isize).clamp(0, nx as isize - 1) as usize;
    let iz = ((p.y / map.voxel_m) as isize).clamp(0, nz as isize - 1) as usize;
    f32::from(map.column(ix, iz).0) * map.voxel_m
}

/// How far the hull settled by `settle` lifts a turret turned `yaw` round the hull's up (radians, nose up positive).
pub fn gun_lift(settle: Quat, yaw: f32) -> f32 {
    (settle * Vec3::new(yaw.sin(), 0.0, yaw.cos())).y.clamp(-1.0, 1.0).asin()
}

/// The tank blows up (js/assets.js rigBlast): once, the turret thrown with chance `toss` and the loose pieces with it,
/// each with its own push and spin from a sequence fixed by where the tank stood; then they fly, fall and land.
fn blast(rig: &mut TankRig, root: &Transform, ground: &dyn Fn(Vec3) -> f32, dt: f32, s: f32, toss: f32, parts: &mut Query<&mut Transform, Without<TankRig>>) {
    if rig.blast.is_none() {
        // splitmix64 over where the tank stood: the same blast for the same place.
        let mut seed = ((root.translation.x.to_bits() as u64) << 32) ^ root.translation.z.to_bits() as u64;
        let mut rnd = move || {
            seed = seed.wrapping_add(0x9e37_79b9_7f4a_7c15);
            let mut z = seed;
            z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
            ((z ^ (z >> 31)) >> 40) as f32 / (1u64 << 24) as f32
        };
        let throw = |e: Entity, at: Transform, (up, spread): (f32, f32), on_hull: bool, rnd: &mut dyn FnMut() -> f32| Fly {
            e,
            at,
            v: Vec3::new((rnd() - 0.5) * spread, up * (0.7 + rnd() * 0.5), (rnd() - 0.5) * spread),
            w: Vec3::new(rnd() - 0.5, rnd() - 0.5, rnd() - 0.5) * SPIN,
            rest: false,
            on_hull,
        };
        let mut fly = Vec::new();
        if rnd() < toss {
            let at = parts.get(rig.turret).map_or(rig.turret_at, |t| *t);
            // the turret rides on the hull's frame: its throw in hull units
            fly.push(throw(rig.turret, at, (TURRET_THROW.0 / s, TURRET_THROW.1 / s), true, &mut rnd));
        }
        for &(e, at) in &rig.debris {
            fly.push(throw(e, at, DEBRIS_THROW, true, &mut rnd));
        }
        rig.blast = Some(fly);
        if let Ok(mut h) = parts.get_mut(rig.hull) {
            h.translation.y = 0.0;
            h.rotation = Quat::IDENTITY;
        }
    }
    let Some(fly) = rig.blast.as_mut() else { return };
    for f in fly.iter_mut() {
        if !f.rest {
            f.v.y -= GRAVITY * dt;
            f.at.translation += f.v * dt;
            f.at.rotation *= Quat::from_euler(EulerRot::XYZ, f.w.x * dt, f.w.y * dt, f.w.z * dt);
            let world = root.transform_point(if f.on_hull { f.at.translation * s } else { f.at.translation });
            let g = ground(world) + LAND_M;
            if world.y < g && f.v.y < 0.0 {
                f.at.translation.y += (g - world.y) / if f.on_hull { s } else { 1.0 };
                f.rest = true;
            }
        }
        if let Ok(mut t) = parts.get_mut(f.e) {
            *t = f.at;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pilot_flame_flickers_within_its_share_and_never_goes_out() {
        let k = 0.3;
        let (mut lo, mut hi) = (f32::MAX, f32::MIN);
        for i in 0..600 {
            let (len, wide) = pilot_flicker(i as f32 / 60.0, 6.0, k);
            assert!(len >= 1.0 - k - 1e-4 && len <= 1.0 + k + 1e-4, "length {len}");
            assert!(wide >= 1.0 - k / 2.0 - 1e-4 && wide <= 1.0 + k / 2.0 + 1e-4, "width {wide}");
            (lo, hi) = (lo.min(len), hi.max(len));
        }
        assert!(hi - lo > k, "it should visibly flicker: {lo}..{hi}");
        assert!(is_contract("PILOT"));
    }

    #[test]
    fn a_weapon_without_its_own_model_shows_the_stock_gun_on_the_mount() {
        let mut cfg = GameConfig::load(std::path::Path::new("config/game.toml")).unwrap();
        let m = &mut cfg.tank_model;
        m.weapon_models = HashMap::from([("c75".to_string(), "c75.glb".to_string()), ("rl".to_string(), "rl.glb".to_string())]);
        assert_eq!(weapon_model(m, "rl").map(String::as_str), Some("rl.glb"));
        assert_eq!(weapon_model(m, "howitzer").map(String::as_str), Some("c75.glb"), "the stock gun (weapon_tag WC75)");
        assert!(is_contract("MANT"), "the weapon's plate is a part the game places");
    }

    #[test]
    fn the_contract_takes_the_parts_the_game_moves_and_leaves_their_pieces() {
        for yes in ["HULL", "TURRET", "GUN", "WHEEL.L.01", "TYRE.C.02", "SPROCKET.R", "IDLER.L", "TRACK.SHOE", "KIT.SHOE2", "UPG.WC75.0", "UPG.STABWC75.2", "ANT.1", "DEBRIS.2"] {
            assert!(is_contract(yes), "{yes}");
        }
        for no in ["HULL.p00", "TURRET.p05.L", "KIT.IDLER3.p01", "WHEEL.L.001", "UPG.W105.10", "FX.muzzle", "SOCK.glacis.1", "ANT."] {
            assert!(!is_contract(no), "{no}");
        }
        // the Rats' hulls' moving parts are parts of their own (design/ratti-nuove-unita.md §5)
        for yes in ["ROTOR.L.1", "CAMERA", "PELVIS", "LEG.R.THIGH", "ARM.L", "ARM.0", "ARM.grip", "GUN.R", "PLATE.L.5", "WHEEL.L.1", "RAMP", "WEAPON.2"] {
            assert!(is_contract(yes) && is_moving(yes), "{yes}");
        }
    }

    #[test]
    fn only_the_mounted_weapon_and_the_base_levels_are_shown() {
        assert!(shown("UPG.WC75.0", Some("WC75")));
        assert!(!shown("UPG.W105.0", Some("WC75")));
        assert!(shown("UPG.COAX.0", Some("WC75")), "a system's base level stays");
        assert!(!shown("UPG.COAX.1", Some("WC75")));
        assert!(!shown("UPG.STABWC75.2", Some("WC75")));
        assert!(shown("WHEEL.L.01", None) && shown("ANT.1", None));
        assert!(!shown("KIT.WHEEL3", None) && !shown("TRACK.SHOE", None));
    }

    #[test]
    fn the_loadout_shows_the_levels_and_the_weapon_mounted_as_dress_tank_does() {
        let lv = |id: &str| match id {
            "armor" => 2,
            "coax" => 1,
            "gun" => 1,
            "stab" => 2,
            "bay" => 1,
            _ => 0,
        };
        let w = Some("WAC25");
        assert!(upg_shown("ARMOR", 1, &lv, w, true) && upg_shown("ARMOR", 2, &lv, w, true) && !upg_shown("ARMOR", 3, &lv, w, true));
        assert!(upg_shown("COAX", 1, &lv, w, true) && !upg_shown("COAX", 0, &lv, w, true), "one coaxial gun, the level's");
        assert!(upg_shown("WAC25", 0, &lv, w, true) && upg_shown("WAC25", 1, &lv, w, true) && !upg_shown("WAC25", 2, &lv, w, true));
        assert!(!upg_shown("WC75", 0, &lv, w, true), "another hull's weapon stays hidden");
        assert!(upg_shown("STABWAC25", 2, &lv, w, true) && !upg_shown("STABWC75", 2, &lv, w, true) && !upg_shown("STABG", 2, &lv, w, true));
        assert!(upg_shown("STABG", 2, &lv, None, true), "the plain barrel's rams without a drawn weapon");
        assert!(upg_shown("BAY", 1, &lv, w, true) && !upg_shown("HANDLES", 1, &lv, w, true), "the APC's bay");
        assert!(upg_shown("HANDLES", 1, &lv, w, false) && !upg_shown("BAY", 1, &lv, w, false), "a tank's handles");
        assert!(!upg_shown("TRACKS", 1, &lv, w, true) && !upg_shown("RADIO", 1, &lv, w, true));
    }

    fn sock(name: &str, size: [f32; 3]) -> Socket {
        Socket { name: name.into(), kind: socket_kind(name).unwrap(), owner: Some("HULL".into()), at: Transform::IDENTITY, size }
    }

    #[test]
    fn a_socket_is_typed_by_its_name_and_takes_the_first_module_that_fits() {
        assert_eq!(socket_kind("SOCK.side.L.1").as_deref(), Some("side.L"));
        assert_eq!(socket_kind("SOCK.glacis.1").as_deref(), Some("glacis"));
        assert_eq!(socket_kind("GUN"), None);
        // the glacis sockets of apc_cmd, light_cmd and mbt_cmd (assets/models, their extras) all take the glacis plates
        let plates = [1.2, 0.6, 0.2];
        for g in [[2.6, 1.5, 0.35], [2.1, 1.1, 0.22], [2.86, 1.54, 0.275]] {
            let s = vec![sock("SOCK.rear.1", [2.6, 1.6, 0.5]), sock("SOCK.glacis.1", g)];
            assert_eq!(mount(&s, &[false, false], &["glacis".into()], plates), Some(1));
            assert_eq!(mount(&s, &[false, true], &["glacis".into()], plates), None, "a socket takes one module");
        }
        let small = vec![sock("SOCK.glacis.1", [1.0, 1.0, 1.0])];
        assert_eq!(mount(&small, &[false], &["glacis".into()], plates), None, "too narrow");
        assert_eq!(module_path("models/mod_glacis_plates@{hull}.glb", "models/mbt_cmd.glb"), "models/mod_glacis_plates@mbt_cmd.glb");
    }

    #[test]
    fn a_merged_piece_is_carried_into_its_owner_and_takes_its_colour_and_face() {
        let tri = vec![Vec3::ZERO, Vec3::X, Vec3::Z];
        let red = LinearRgba::rgb(1.0, 0.0, 0.0);
        let mesh = merge(&[(tri, Mat4::from_translation(Vec3::new(0.0, 2.0, 0.0)), red)]);
        let Some(VertexAttributeValues::Float32x3(p)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION) else { panic!("positions") };
        assert_eq!(p, &vec![[0.0, 2.0, 0.0], [1.0, 2.0, 0.0], [0.0, 2.0, 1.0]]);
        let Some(VertexAttributeValues::Float32x3(n)) = mesh.attribute(Mesh::ATTRIBUTE_NORMAL) else { panic!("normals") };
        assert_eq!(n[0], [0.0, -1.0, 0.0], "x then z turns clockwise seen from above: the face looks down");
        let Some(VertexAttributeValues::Float32x4(c)) = mesh.attribute(Mesh::ATTRIBUTE_COLOR) else { panic!("colours") };
        assert!(c.iter().all(|c| *c == [1.0, 0.0, 0.0, 1.0]));
    }

    /// A flat ground 200 m square, for a tank to stand on.
    struct Flat;

    impl crate::systems::tank::Ground for Flat {
        fn sample(&self, x: f32, z: f32) -> Option<(f32, f32)> {
            ((0.0..=200.0).contains(&x) && (0.0..=200.0).contains(&z)).then_some((0.0, 0.0))
        }
    }

    #[test]
    fn the_hull_drawn_over_its_ground_lifts_the_tanks_muzzles_and_a_blown_hull_lets_them_down() {
        use bevy::ecs::system::RunSystemOnce;
        // Arrange: a fitted model whose hull rides 0.5 m over the root (the hovertank's flight), a tank on flat ground
        let mut world = World::new();
        let mut cfg = GameConfig::load(std::path::Path::new("config/game.toml")).unwrap();
        cfg.tank_model.model = "t.glb".into();
        let part = |at: Transform, parent: Option<&str>| Part { mesh: None, at, parent: parent.map(str::to_string) };
        let mut parts = HashMap::new();
        parts.insert("HULL".to_string(), part(Transform::default(), None));
        parts.insert("TURRET".to_string(), part(Transform::from_xyz(0.0, 1.1, 0.0), Some("HULL")));
        parts.insert("GUN".to_string(), part(Transform::from_xyz(0.0, 0.3, 1.2), Some("TURRET")));
        let mut models = VehicleModels::default();
        models.built.insert("t.glb".into(), VehicleParts { parts, running: None, shoe_half: 0.0, sockets: vec![],
                fx: vec![], walker: None, hover: false });
        models.material = Some(Handle::default());
        let tank = Tank::spawn(&cfg.tank, &Flat, 200.0).expect("a tank");
        world.insert_resource(cfg);
        world.insert_resource(models);
        let barrel = world.spawn((BarrelModel, BarrelRest(0.0), Transform::default())).id();
        let gun = world.spawn((GunModel, Transform::default())).add_child(barrel).id();
        let turret = world.spawn((TurretModel, Transform::default())).add_child(gun).id();
        let root = world.spawn((TankModel, Transform::default(), GlobalTransform::default())).add_child(turret).id();
        let tank = world.spawn(tank).id();
        world.run_system_once(fit_tank_model).unwrap();
        world.get_mut::<TankRig>(root).unwrap().lift = 0.5;
        // Act
        world.run_system_once(mark_mounts).unwrap();
        // Assert
        assert!((world.get::<Tank>(tank).unwrap().lift_m - 0.5).abs() < 1e-6, "the tank is told the hull's lift");
        // Act: the hull blown up
        world.get_mut::<TankRig>(root).unwrap().blast = Some(default());
        world.run_system_once(mark_mounts).unwrap();
        // Assert
        assert_eq!(world.get::<Tank>(tank).unwrap().lift_m, 0.0, "a blown hull's muzzles are back on the ground");
    }

    /// The light hull's running gear (light_cmd.glb's HULL extra).
    fn light() -> (Running, Vec<Vec2>) {
        let r = Running { wheel_r: 0.3, track_x: 1.12, sprocket: [2.12, 0.66, 0.27], idler: [-2.06, 0.62, 0.26], shoe: 0.2, thick: 0.06, travel: 0.14 };
        (r, [-1.4, -0.7, 0.0, 0.7, 1.4].map(|z| Vec2::new(z, 0.36)).to_vec())
    }

    #[test]
    fn the_track_runs_under_the_wheels_and_closes_round_the_sprocket() {
        let (r, w) = light();
        let pts = track_path(&r, &w, 0.03);
        let bottom = 0.36 - 0.3 - 0.03;
        assert!(pts.iter().filter(|p| (p.y - bottom).abs() < 1e-5).count() == 5, "one point under each road wheel");
        assert!(pts[0].distance(*pts.last().unwrap()) < 1e-4, "the line comes back to where it starts");
        assert!(pts.iter().all(|p| p.x >= -2.06 - 0.29 - 1e-4 && p.x <= 2.12 + 0.3 + 1e-4), "within the idler and the sprocket");
    }

    #[test]
    fn the_shoes_are_laid_a_shoe_apart_all_round() {
        let (r, w) = light();
        let pts = track_path(&r, &w, 0.03);
        let shoes = lay_shoes(&pts, r.shoe);
        let tot: f32 = pts.windows(2).map(|p| p[0].distance(p[1])).sum();
        assert_eq!(shoes.len(), (tot / r.shoe).round() as usize);
        let gaps: Vec<f32> = shoes.windows(2).map(|s| s[0].0.distance(s[1].0)).collect();
        assert!(gaps.iter().all(|g| *g <= r.shoe * 1.1), "{gaps:?}");
        // The top run going back (toward -z) keeps its shoes as drawn; the bottom run going forward turns them half
        // round, their grousers down on the ground.
        let turn = |i: usize| shoes[i].1.rem_euclid(2.0 * PI);
        assert!(turn(1) < 0.2 || turn(1) > 2.0 * PI - 0.2, "{}", turn(1));
        let under = shoes.iter().position(|s| (s.0.y - (0.36 - 0.3 - 0.03)).abs() < 1e-4).expect("a shoe under the wheels");
        assert!((turn(under) - PI).abs() < 0.2, "{}", turn(under));
    }

    /// The world frame of `e`: its transform under each parent's, as the propagation makes it.
    fn global(w: &World, e: Entity) -> Transform {
        let t = *w.get::<Transform>(e).unwrap();
        match w.get::<ChildOf>(e) {
            Some(c) => global(w, c.parent()).mul_transform(t),
            None => t,
        }
    }

    #[test]
    fn the_turret_sits_on_its_ring_and_turns_round_the_hull_on_a_slope() {
        use bevy::ecs::system::RunSystemOnce;
        let mut world = World::new();
        let mut cfg = GameConfig::load(std::path::Path::new("config/game.toml")).unwrap();
        cfg.tank_model.model = "t.glb".into();
        cfg.tank_model.model_scale = 1.0;
        let part = |at: Transform, parent: Option<&str>| Part { mesh: None, at, parent: parent.map(str::to_string) };
        let hull_at = Transform::from_xyz(0.0, 0.9, 0.1);
        let ring = Vec3::new(0.0, 1.1, -0.4);
        let mut parts = HashMap::new();
        parts.insert("HULL".to_string(), part(hull_at, None));
        parts.insert("TURRET".to_string(), part(Transform::from_translation(ring), Some("HULL")));
        parts.insert("GUN".to_string(), part(Transform::from_xyz(0.0, 0.3, 1.2), Some("TURRET")));
        let mut models = VehicleModels::default();
        models.built.insert("t.glb".into(), VehicleParts { parts, running: None, shoe_half: 0.0, sockets: vec![],
                fx: vec![], walker: None, hover: false });
        models.material = Some(Handle::default());
        world.insert_resource(cfg);
        world.insert_resource(models);
        let barrel = world.spawn((BarrelModel, BarrelRest(0.0), Transform::default())).id();
        let gun = world.spawn((GunModel, Transform::default())).add_child(barrel).id();
        let turret = world.spawn((TurretModel, Transform::default())).add_child(gun).id();
        let root = world.spawn((TankModel, Transform::default())).add_child(turret).id();
        world.run_system_once(fit_tank_model).unwrap();
        let hull = world.get::<TankRig>(root).unwrap().hull;
        // The tank 15 degrees nose up and 15 degrees rolled on a slope, the hull settled on its wheels over that (lifted,
        // pitched, rolled as rig_tank does), the turret turned 90 degrees.
        let slope = Quat::from_rotation_y(0.7) * Quat::from_rotation_x(-15f32.to_radians()) * Quat::from_rotation_z(15f32.to_radians());
        *world.get_mut::<Transform>(root).unwrap() = Transform::from_xyz(5.0, 2.0, -3.0).with_rotation(slope);
        {
            let mut h = world.get_mut::<Transform>(hull).unwrap();
            h.translation.y = 0.4;
            h.rotation = Quat::from_rotation_x(-0.2) * Quat::from_rotation_z(0.15);
        }
        world.get_mut::<Transform>(turret).unwrap().rotation = Quat::from_rotation_y(std::f32::consts::FRAC_PI_2);
        let (h, t) = (global(&world, hull), global(&world, turret));
        let on_ring = h.transform_point(hull_at.transform_point(ring));
        assert!(t.translation.distance(on_ring) < 0.01, "the turret's base {} off its ring {}", t.translation, on_ring);
        let (hu, tu) = (h.rotation * Vec3::Y, t.rotation * Vec3::Y);
        assert!(hu.angle_between(tu) < 1e-3, "the turret turns round the hull's up: {hu} {tu}");
        // the base stays on the ring whichever way the turret is turned
        for yaw in [0.0f32, 1.0, 2.5, -2.0] {
            world.get_mut::<Transform>(turret).unwrap().rotation = Quat::from_rotation_y(yaw);
            assert!(global(&world, turret).translation.distance(on_ring) < 0.01);
        }
    }

    #[test]
    fn the_hull_settling_comes_off_the_gun_along_the_turret_only() {
        let nose_up = Quat::from_rotation_x(-0.2);
        assert!((gun_lift(nose_up, 0.0) - 0.2).abs() < 1e-4, "facing the nose: all of it");
        assert!(gun_lift(nose_up, std::f32::consts::FRAC_PI_2).abs() < 1e-4, "across: none");
        assert!((gun_lift(nose_up, std::f32::consts::PI) + 0.2).abs() < 1e-4, "facing back: the other way");
        assert_eq!(gun_lift(Quat::IDENTITY, 1.3), 0.0);
    }

    #[test]
    fn a_moving_track_slides_its_shoes_along_the_line_and_keeps_their_count() {
        let (r, w) = light();
        let pts = track_path(&r, &w, 0.03);
        let still = lay_shoes_n(&pts, 60, 0.0);
        let moved = lay_shoes_n(&pts, 60, 0.05);
        assert_eq!(moved.len(), 60);
        // The first shoe sits on the top run going back (toward -z): 5 cm of phase carry it 5 cm back.
        assert!((still[0].0.x - moved[0].0.x - 0.05).abs() < 1e-4, "{:?} -> {:?}", still[0].0, moved[0].0);
        // A whole shoe's spacing of phase brings the chain back to where it was.
        let tot: f32 = pts.windows(2).map(|p| p[0].distance(p[1])).sum();
        let round = lay_shoes_n(&pts, 60, tot / 60.0);
        assert!(round.iter().zip(&still).all(|(a, b)| a.0.distance(b.0) < 1e-3));
    }
}
