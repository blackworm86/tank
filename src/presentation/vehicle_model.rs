//! Visual parity V3a: the tank drawn from its Blender model in place of the boxes (js/assets.js @35266ce,
//! design/asset-pipeline.md phases 6-7). The model is read once: each contract node's meshes are merged into one,
//! flat-shaded, with the materials' colours in the vertices (assetMerge), and the tank is put together as the JS puts
//! it (makeAssetVehicle): the hull with its wheels, sprockets, idlers and loose pieces, the turret with its aerial, the
//! gun with the main weapon drawn for this hull (UPG.<tag>.0, in place of the plain barrel), and the two chains of
//! track shoes laid round the wheels (rigTrackPath, rigLayTracks).
//!
//! Until the model is read, or when it cannot be, the boxes of `[tank_model]` stand in (the JS's code-built stand-in).
//! Not yet: the springs, the turning wheels and moving track, the swinging aerial, the blast (rigUpdate, rigBlast);
//! the vehicle shader's weathering (js/models.js vehMat); the other hulls and the raiders' vehicles.

use std::{
    collections::HashMap,
    f32::consts::{FRAC_PI_2, PI},
};

use bevy::{
    asset::RenderAssetUsages,
    gltf::{Gltf, GltfMaterial, GltfMesh, GltfNode},
    mesh::{PrimitiveTopology, VertexAttributeValues},
    prelude::*,
};
use serde::Deserialize;

use crate::{
    config::GameConfig,
    presentation::tank_view::{BarrelModel, BarrelRest, GunModel, StandIn, TankModel, TurretModel},
};

/// Reads the tank's model and swaps it in for the stand-in boxes.
pub struct VehicleModelPlugin;

impl Plugin for VehicleModelPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<VehicleModels>().add_systems(Update, (load_vehicle_models, build_vehicle_models, fit_tank_model).chain());
    }
}

/// Whether a model's node is one of the contract's (js/assets.js CONTRACT_RE): a part the game moves, swaps or shows
/// by level. Every other node belongs to the nearest contract node above it.
pub fn is_contract(name: &str) -> bool {
    let mut it = name.split('.');
    let head = it.next().unwrap_or("");
    let rest: Vec<&str> = it.collect();
    let digits = |s: &str, n: Option<usize>| !s.is_empty() && n.is_none_or(|n| s.len() == n) && s.bytes().all(|b| b.is_ascii_digit());
    let word = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_');
    match (head, rest.as_slice()) {
        ("HULL" | "TURRET" | "GUN" | "MODULE", []) => true,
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
    if pts.len() < 2 {
        return Vec::new();
    }
    let mut cum = vec![0.0];
    for i in 1..pts.len() {
        cum.push(cum[i - 1] + pts[i].distance(pts[i - 1]));
    }
    let tot = cum[cum.len() - 1];
    let n = ((tot / shoe.max(1e-3)).round() as usize).max(8);
    let sp = tot / n as f32;
    let mut j = 1;
    (0..n)
        .map(|i| {
            let d = i as f32 * sp;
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
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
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

/// A model read for the game: its contract nodes by name, the running gear, the track shoe's half thickness.
#[derive(Clone, Debug, Default)]
pub struct VehicleParts {
    pub parts: HashMap<String, Part>,
    pub running: Option<Running>,
    pub shoe_half: f32,
}

/// The models asked for, by asset path, and the ones read; the material every vehicle part is drawn with.
#[derive(Resource, Default)]
pub struct VehicleModels {
    pub asked: HashMap<String, Handle<Gltf>>,
    pub built: HashMap<String, VehicleParts>,
    pub failed: Vec<String>,
    pub material: Option<Handle<StandardMaterial>>,
}

/// Asks for the tank's model.
pub fn load_vehicle_models(cfg: Res<GameConfig>, server: Res<AssetServer>, mut models: ResMut<VehicleModels>) {
    let path = &cfg.tank_model.model;
    if !path.is_empty() && !models.asked.contains_key(path) {
        models.asked.insert(path.clone(), server.load(path.clone()));
    }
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
        let parts = read_parts(gltf, &nodes, &gmeshes, &gmats, &mut meshes);
        info!("model {path}: {} contract nodes", parts.parts.len());
        models.built.insert(path, parts);
    }
}

/// A model's contract nodes, each with its meshes merged in its own frame (js/assets.js assetParts).
fn read_parts(gltf: &Gltf, nodes: &Assets<GltfNode>, gmeshes: &Assets<GltfMesh>, gmats: &Assets<GltfMaterial>, meshes: &mut Assets<Mesh>) -> VehicleParts {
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
    for n in &all {
        let Some(mesh) = n.mesh.as_ref().and_then(|h| gmeshes.get(h)) else { continue };
        let Some(owner) = above(n.index, true) else { continue };
        let rel = world[&owner].inverse() * world[&n.index];
        for p in &mesh.primitives {
            let Some(m) = meshes.get(&p.mesh) else { continue };
            let c = p.material.as_ref().and_then(|h| gmats.get(h)).map_or(LinearRgba::WHITE, |g| g.base_color.to_linear());
            pieces.entry(owner).or_default().push((corners(m), rel, c));
        }
    }
    let mut out = VehicleParts::default();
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
            out.running = n.extras.as_ref().and_then(|e| serde_json::from_str::<serde_json::Value>(&e.value).ok()).and_then(|v| match &v["running"] {
                serde_json::Value::String(s) => serde_json::from_str(s).ok(),
                other => serde_json::from_value(other.clone()).ok(),
            });
        }
        out.parts.insert(n.name.clone(), Part { mesh, at, parent: up.and_then(|u| by_index.get(&u)).map(|u| u.name.clone()) });
    }
    out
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
) {
    let Ok(root) = roots.single() else { return };
    let m = &cfg.tank_model;
    let (Some(p), Some(mat)) = (models.built.get(&m.model), models.material.clone()) else { return };
    let (Some(hull_part), Some(tur_part), Some(gun_part)) = (p.parts.get("HULL"), p.parts.get("TURRET"), p.parts.get("GUN")) else {
        warn!("the model {} has no HULL, TURRET or GUN: the stand-in stays", m.model);
        commands.entity(root).insert(ModelFitted);
        return;
    };
    let (Ok((turret, mut ttr)), Ok((gun, mut gtr)), Ok((barrel, mut btr, mut rest))) = (turrets.single_mut(), guns.single_mut(), barrels.single_mut()) else { return };
    for e in &stand_ins {
        commands.entity(e).despawn();
    }
    let s = m.model_scale;
    let weapon = Some(m.weapon_tag.as_str()).filter(|t| p.parts.contains_key(&format!("UPG.{t}.0")));
    let mesh_of = |part: &Part, at: Transform| part.mesh.clone().map(|h| (Mesh3d(h), MeshMaterial3d(mat.clone()), at));
    // The hull: its own frame scaled; the turret and the gun on the moving frames, at the model's places.
    let hull = commands.spawn((Transform::from_scale(Vec3::splat(s)), Visibility::default())).id();
    commands.entity(root).add_child(hull);
    ttr.translation = hull_part.at.transform_point(tur_part.at.translation) * s;
    ttr.scale = Vec3::splat(s);
    gtr.translation = gun_part.at.translation;
    btr.translation = Vec3::ZERO;
    rest.0 = 0.0;
    let frame = |name: &str| match name {
        "HULL" => Some(hull),
        "TURRET" => Some(turret),
        "GUN" => Some(barrel),
        _ => None,
    };
    for (name, part, at) in [("HULL", hull_part, Transform::IDENTITY), ("TURRET", tur_part, Transform::IDENTITY)]
        .into_iter()
        .chain(weapon.is_none().then_some(("GUN", gun_part, Transform::IDENTITY)))
    {
        if let (Some(f), Some(b)) = (frame(name), mesh_of(part, at)) {
            let e = commands.spawn(b).id();
            commands.entity(f).add_child(e);
        }
    }
    for (name, part) in &p.parts {
        if !shown(name, weapon) {
            continue;
        }
        let Some(f) = part.parent.as_deref().and_then(frame) else { continue };
        if let Some(b) = mesh_of(part, part.at) {
            let e = commands.spawn(b).id();
            commands.entity(f).add_child(e);
        }
    }
    // The two chains of shoes round each side's wheels.
    if let (Some(r), Some(shoe)) = (&p.running, p.parts.get("TRACK.SHOE").and_then(|s| s.mesh.clone())) {
        let th = (r.thick / 2.0).max(p.shoe_half);
        for (side, tag) in [(1.0, "WHEEL.L."), (-1.0, "WHEEL.R.")] {
            let wheels: Vec<Vec2> = p.parts.iter().filter(|(n, _)| n.starts_with(tag)).map(|(_, w)| Vec2::new(w.at.translation.z, w.at.translation.y)).collect();
            for (at, turn) in lay_shoes(&track_path(r, &wheels, th), r.shoe) {
                let e = commands
                    .spawn((Mesh3d(shoe.clone()), MeshMaterial3d(mat.clone()), Transform::from_xyz(side * r.track_x, at.y, at.x).with_rotation(Quat::from_rotation_x(turn))))
                    .id();
                commands.entity(hull).add_child(e);
            }
        }
    }
    commands.entity(root).insert(ModelFitted);
    let _ = gun;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_contract_takes_the_parts_the_game_moves_and_leaves_their_pieces() {
        for yes in ["HULL", "TURRET", "GUN", "WHEEL.L.01", "TYRE.C.02", "SPROCKET.R", "IDLER.L", "TRACK.SHOE", "KIT.SHOE2", "UPG.WC75.0", "UPG.STABWC75.2", "ANT.1", "DEBRIS.2"] {
            assert!(is_contract(yes), "{yes}");
        }
        for no in ["HULL.p00", "TURRET.p05.L", "KIT.IDLER3.p01", "WHEEL.L.1", "UPG.W105.10", "FX.muzzle", "SOCK.glacis.1", "ANT."] {
            assert!(!is_contract(no), "{no}");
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

    /// The light hull's running gear (light_cmd.glb's HULL extra).
    fn light() -> (Running, Vec<Vec2>) {
        let r = Running { wheel_r: 0.3, track_x: 1.12, sprocket: [2.12, 0.66, 0.27], idler: [-2.06, 0.62, 0.26], shoe: 0.2, thick: 0.06 };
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
}
