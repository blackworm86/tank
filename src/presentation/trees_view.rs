//! The big maps' trees drawn as the prototype draws them (porting phase 9d; js/terrain.js `rebuildDecor` and
//! `initTerrain` at commit 35266ce): light models over the voxel ground, never voxels. A conifer is a trunk under
//! three stacked cones, a broadleaf a taller trunk under three rounded crowns, a dead tree a bare trunk with four
//! branches; the share of each, and the colours of the crowns, are the biome's. Each tree's place in its cell, its
//! size, bearing, kind, colour and brightness come from the same hashes of the cell as the JS's.
//!
//! The trees' cells are the world's ([`crate::world::MapLand::trees`]); each part is tagged [`TreePart`] with its cell,
//! so the systems that later fell, burn or crush a tree can find what to change.
//!
//! Phase 9e adds the grass tufts and the loose stones of the same JS pass ([`crate::world::decor`]): a tuft is seven
//! blades lit like the ground under them, pale at the tip; a stone a rough flat-faced ball. All the tufts are one
//! mesh, and all the stones another, as the JS draws them in one go.

use std::collections::HashMap;

use bevy::{
    asset::RenderAssetUsages,
    mesh::{ConeMeshBuilder, ConicalFrustumMeshBuilder, Indices, MeshBuilder, PrimitiveTopology, VertexAttributeValues},
    prelude::*,
};

use super::tank_view::rgb;
use crate::{
    config::GameConfig,
    world::{MapLand, MapReady, VoxelMap, decor, noise::hash2},
};

/// The trunks' colours (js/terrain.js `PAL.trunk`).
const TRUNK: [u32; 3] = [0x4b3a2a, 0x56422f, 0x5e4a38];
/// The date palms' trunks and fronds («Oasi», design/deserto.md).
const PALM_TRUNK: [u32; 3] = [0x8a7258, 0x7d684f, 0x957c60];
/// See [`PALM_TRUNK`].
const PALM_FROND: [u32; 3] = [0x5d7a34, 0x6b8a3a, 0x52702e];
/// The crowns' colours when the map has no biome (js `PAL`).
const CONIFER: [u32; 5] = [0x3c4a2e, 0x46532f, 0x4f5935, 0x5d5a36, 0x64603a];
/// See `CONIFER`.
const LEAF: [u32; 5] = [0x5c6b36, 0x6c7140, 0x7d7440, 0x8a7a44, 0x667a3c];
/// See `CONIFER`.
const DEAD: [u32; 3] = [0x6a5a4a, 0x5d5148, 0x7a6a58];

/// One part of a drawn tree: the 1 m cell of the tree it belongs to.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub struct TreePart {
    /// The tree's cell, metres.
    pub cell: [i32; 2],
}

/// Draws the map's trees once the map is made.
pub struct TreesViewPlugin;

impl Plugin for TreesViewPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(MapReady, (spawn_trees, spawn_decor).after(super::ramps::build_field)).add_systems(Update, lay_felled);
    }
}

/// The palette entry a hash picks (js `pick`).
fn pick(a: &[u32], h: f64) -> u32 {
    a[((h * a.len() as f64).floor() as usize) % a.len()]
}

/// Moves each corner of a mesh by up to `amt` / 2 along each axis, the corners that share a place together (js
/// `jitterGeo`), then smooths its normals.
fn jitter(mut m: Mesh, amt: f32, seed: i32) -> Mesh {
    if let Some(VertexAttributeValues::Float32x3(ps)) = m.attribute_mut(Mesh::ATTRIBUTE_POSITION) {
        for p in ps.iter_mut() {
            let k = (p[0] * 97.0).round() as i32 * 7 + (p[1] * 89.0).round() as i32 * 13 + (p[2] * 83.0).round() as i32 * 31;
            for (a, v) in p.iter_mut().enumerate() {
                *v += (hash2(k, a as i32 + 1, seed) as f32 - 0.5) * amt;
            }
        }
    }
    m.compute_smooth_normals();
    m
}

/// A mesh moved so its base sits at y = 0 (the JS's `translate(0, 0.5, 0)` on a centred shape).
fn base_at_zero(m: Mesh) -> Mesh {
    let lo = match m.attribute(Mesh::ATTRIBUTE_POSITION) {
        Some(VertexAttributeValues::Float32x3(ps)) => ps.iter().map(|p| p[1]).fold(f32::INFINITY, f32::min),
        _ => 0.0,
    };
    m.translated_by(Vec3::new(0.0, -lo, 0.0))
}

/// Several shapes baked into one mesh, each placed by its transform and painted by its colour (linear, in the
/// corners): a tree or a bush drawn as one entity with one shared material, so the renderer handles a few thousand
/// entities in a batch rather than each crown and trunk alone (the director, 2026-12-17: slow on an Intel UHD 770).
#[derive(Default)]
pub(crate) struct Bake {
    pos: Vec<[f32; 3]>,
    nor: Vec<[f32; 3]>,
    col: Vec<[f32; 4]>,
    idx: Vec<u32>,
}

impl Bake {
    /// `src` placed by `tf` (relative to the entity's own place) in colour `col`.
    pub(crate) fn add(&mut self, src: &Mesh, tf: &Transform, col: [f32; 4]) {
        let Some(VertexAttributeValues::Float32x3(ps)) = src.attribute(Mesh::ATTRIBUTE_POSITION) else { return };
        let ns = match src.attribute(Mesh::ATTRIBUTE_NORMAL) {
            Some(VertexAttributeValues::Float32x3(ns)) => Some(ns),
            _ => None,
        };
        let base = self.pos.len() as u32;
        let inv = Vec3::ONE / tf.scale.max(Vec3::splat(1e-6));
        for (i, p) in ps.iter().enumerate() {
            self.pos.push(tf.transform_point(Vec3::from(*p)).to_array());
            // a normal under a non-uniform scale: by the inverse scale, then turned
            let n = ns.map_or(Vec3::Y, |ns| Vec3::from(ns[i]));
            self.nor.push((tf.rotation * (n * inv)).normalize_or(Vec3::Y).to_array());
            self.col.push(col);
        }
        match src.indices() {
            Some(Indices::U32(ix)) => self.idx.extend(ix.iter().map(|i| base + i)),
            Some(Indices::U16(ix)) => self.idx.extend(ix.iter().map(|i| base + u32::from(*i))),
            None => self.idx.extend(base..base + ps.len() as u32),
        }
    }

    /// The mesh made.
    pub(crate) fn mesh(self) -> Mesh {
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.pos)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.nor)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.col)
            .with_inserted_indices(Indices::U32(self.idx))
    }
}

/// A colour in linear light times a brightness, for a baked corner (the old per-part material's base colour).
pub(crate) fn lin_k(hex: u32, k: f64) -> [f32; 4] {
    let c = rgb(hex).to_linear() * k as f32;
    [c.red, c.green, c.blue, 1.0]
}

/// The trees felled since the last frame lie down (js trees.js `treeFell`, the drawing's fallen trunk): every part of
/// each turned a quarter about the trunk's foot, toward the bearing it fell along. A tree felled where nobody looks
/// stands in the memory until its cell is seen (design/fog-of-war.md): it waits in the list.
pub fn lay_felled(
    trees: Option<ResMut<crate::systems::trees::Trees>>,
    view: Option<Res<super::fog_view::FogView>>,
    mut parts: Query<(&TreePart, &mut Transform)>,
) {
    let Some(mut trees) = trees else { return };
    if trees.felled.is_empty() {
        return;
    }
    let seen = |c: [i32; 2]| view.as_ref().is_none_or(|v| v.at(Vec2::new(c[0] as f32 + 0.5, c[1] as f32 + 0.5)) == super::fog_view::SEEN);
    let (now, wait): (Vec<_>, Vec<_>) = std::mem::take(&mut trees.felled).into_iter().partition(|(c, _)| seen(*c));
    trees.felled = wait;
    if now.is_empty() {
        return;
    }
    let felled: HashMap<[i32; 2], f32> = now.into_iter().collect();
    // the foot of each: its lowest part's place
    let mut foot: HashMap<[i32; 2], Vec3> = HashMap::new();
    for (p, tf) in &parts {
        if felled.contains_key(&p.cell) {
            let f = foot.entry(p.cell).or_insert(tf.translation);
            if tf.translation.y < f.y {
                *f = tf.translation;
            }
        }
    }
    for (p, mut tf) in &mut parts {
        let (Some(&yaw), Some(&pivot)) = (felled.get(&p.cell), foot.get(&p.cell)) else { continue };
        let dir = Vec3::new(yaw.sin(), 0.0, yaw.cos());
        let q = Quat::from_axis_angle(Vec3::Y.cross(dir).normalize_or(Vec3::X), std::f32::consts::FRAC_PI_2);
        tf.translation = pivot + q * (tf.translation - pivot) + Vec3::Y * 0.15;
        tf.rotation = q * tf.rotation;
    }
}

/// Startup, after the map: one entity a tree, its trunk and crowns baked into one mesh ([`Bake`]) about its foot, all
/// the trees sharing one material (their colours in the corners).
pub fn spawn_trees(
    mut commands: Commands,
    land: Option<Res<MapLand>>,
    map: Option<Res<VoxelMap>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let (Some(land), Some(map)) = (land, map) else { return };
    if land.trees.is_empty() {
        return;
    }
    let trunk = base_at_zero(ConicalFrustumMeshBuilder::new(0.6, 1.0, 1.0, 6).build());
    let cone = jitter(base_at_zero(ConeMeshBuilder::new(1.0, 1.0, 8).build()), 0.12, 3);
    let blob = jitter(Sphere::new(1.0).mesh().ico(1).unwrap_or_else(|_| Sphere::new(1.0).mesh().build()), 0.22, 4);
    let b = land.land.spec.biome.as_ref();
    let shares = b.map_or([0.5, 0.95], |b| b.trees);
    let conifer: Vec<u32> = b.map_or(CONIFER.to_vec(), |b| if b.conifer.is_empty() { CONIFER.to_vec() } else { b.conifer.clone() });
    let leaf: Vec<u32> = b.map_or(LEAF.to_vec(), |b| if b.leaf.is_empty() { LEAF.to_vec() } else { b.leaf.clone() });
    let dead: Vec<u32> = b.map_or(DEAD.to_vec(), |b| if b.dead.is_empty() { DEAD.to_vec() } else { b.dead.clone() });
    // one material for every tree: the colours (the JS's colour × k, in linear light) are in the corners
    let white = materials.add(StandardMaterial { base_color: Color::WHITE, perceptual_roughness: 0.95, ..default() });
    let mat = |hex: u32, k: f64| lin_k(hex, k);
    // a tree's parts baked into one mesh about its foot, one entity a tree
    let mut tree: Option<([i32; 2], Vec3, Bake)> = None;
    let done = |t: Option<([i32; 2], Vec3, Bake)>, commands: &mut Commands, meshes: &mut Assets<Mesh>| {
        if let Some((cell, foot, b)) = t {
            commands.spawn((Mesh3d(meshes.add(b.mesh())), MeshMaterial3d(white.clone()), Transform::from_translation(foot), TreePart { cell }));
        }
    };
    let put = |tree: &mut Option<([i32; 2], Vec3, Bake)>, cell: [i32; 2], mesh: &Mesh, col: [f32; 4], at: Vec3, rot: [f32; 3], s: Vec3| {
        let t = tree.get_or_insert_with(|| (cell, at, Bake::default()));
        let tf = Transform { translation: at - t.1, rotation: Quat::from_euler(EulerRot::YXZ, rot[1], rot[0], rot[2]), scale: s };
        t.2.add(mesh, &tf, col);
    };
    let palms: std::collections::HashSet<[i32; 2]> = land.palms.iter().copied().collect();
    for &[x, z] in &land.trees {
        done(tree.take(), &mut commands, &mut meshes);
        let px = x as f32 + 0.3 + hash2(x, z, 820) as f32 * 0.4;
        let pz = z as f32 + 0.3 + hash2(z, x, 820) as f32 * 0.4;
        let Some(gs) = map.ground_at(px, pz) else { continue };
        let y = gs.ground_m - 0.05;
        let s = 0.8 + hash2(x, z, 822) as f32 * 0.55;
        let kind = hash2(x, z, 821);
        let br = 0.88 + hash2(x, z, 824) * 0.24;
        #[allow(clippy::approx_constant)] // the JS's own 6.28, not TAU: the same bearings as its drawing
        let yaw = hash2(x, z, 823) as f32 * 6.28;
        let cell = [x, z];
        if palms.contains(&cell) {
            // a date palm: a tall leaning trunk, a crown of drooping fronds
            let lean = 0.06 + hash2(x, z, 827) as f32 * 0.16;
            let h = 5.4 * s;
            put(&mut tree, cell, &trunk, mat(pick(&PALM_TRUNK, kind), br), Vec3::new(px, y, pz), [lean, yaw, 0.0], Vec3::new(0.2 * s, h, 0.2 * s));
            let top = Vec3::new(px, y, pz) + Quat::from_euler(EulerRot::YXZ, yaw, lean, 0.0) * Vec3::Y * h;
            let fc = pick(&PALM_FROND, hash2(x, z, 828));
            for k in 0..8 {
                let kf = k as f32;
                let droop = 1.75 + hash2(x + k, z, 829) as f32 * 0.45;
                put(&mut tree, cell, &trunk, mat(fc, br * (0.94 + 0.03 * f64::from(k % 3))), top, [droop, yaw + kf * 0.785, 0.0], Vec3::new(0.34 * s, 2.5 * s, 0.07 * s));
            }
            continue;
        }
        if kind < shares[0] {
            // a conifer
            put(&mut tree, cell, &trunk, mat(pick(&TRUNK, kind * 2.0), br), Vec3::new(px, y, pz), [0.0, yaw, 0.0], Vec3::new(0.22 * s, 1.8 * s, 0.22 * s));
            let cc = pick(&conifer, hash2(x, z, 825));
            for (k, (dy, w, h)) in [(1.1, 1.55, 2.3), (2.3, 1.2, 2.0), (3.4, 0.82, 1.8)].into_iter().enumerate() {
                let m = mat(cc, br * (1.0 + 0.04 * k as f64));
                put(&mut tree, cell, &cone, m, Vec3::new(px, y + dy * s, pz), [0.0, yaw + k as f32, 0.0], Vec3::new(w * s, h * s, w * s));
            }
        } else if kind < shares[1] {
            // a broadleaf
            put(&mut tree, cell, &trunk, mat(pick(&TRUNK, kind), br), Vec3::new(px, y, pz), [0.0, yaw, 0.0], Vec3::new(0.28 * s, 2.6 * s, 0.28 * s));
            let lc = pick(&leaf, hash2(x, z, 826));
            let (sy, cy) = (yaw.sin(), yaw.cos());
            put(&mut tree, cell, &blob, mat(lc, br), Vec3::new(px, y + 3.2 * s, pz), [0.0, yaw, 0.0], Vec3::new(1.55 * s, 1.25 * s, 1.55 * s));
            put(&mut tree, cell, &blob, mat(lc, br * 0.94), Vec3::new(px + sy * 0.8 * s, y + 2.7 * s, pz + cy * 0.8 * s), [0.0, yaw, 0.0], Vec3::new(1.1 * s, 0.95 * s, 1.1 * s));
            put(&mut tree, cell, &blob, mat(lc, br * 1.06), Vec3::new(px - cy * 0.7 * s, y + 2.8 * s, pz + sy * 0.7 * s), [0.0, yaw, 0.0], Vec3::new(1.0 * s, 0.9 * s, 1.0 * s));
        } else {
            // a dead tree: a bare trunk and four branches
            let dc = pick(&dead, kind * 3.0);
            put(&mut tree, cell, &trunk, mat(dc, br), Vec3::new(px, y, pz), [0.0, yaw, 0.0], Vec3::new(0.22 * s, 3.6 * s, 0.22 * s));
            for k in 0..4 {
                let kf = k as f32;
                put(
                    &mut tree,
                    cell,
                    &trunk,
                    mat(dc, br * 0.95),
                    Vec3::new(px, y + (1.6 + kf * 0.5) * s, pz),
                    [0.75 + kf * 0.12, yaw + kf * 1.7, 0.0],
                    Vec3::new(0.09 * s, (1.6 - kf * 0.2) * s, 0.09 * s),
                );
            }
        }
    }
    done(tree.take(), &mut commands, &mut meshes);
}

/// One tuft's blades (js/terrain.js `tuftGeo`): seven thin triangles leaning out of a ring, both faces, each corner
/// with its position and its shade (dark at the foot, pale at the tip).
#[allow(clippy::approx_constant)] // the JS's own 6.28
pub fn tuft_blades() -> Vec<([f32; 3], f32)> {
    let mut out = Vec::new();
    for b in 0..7 {
        let h = |s: i32| hash2(b, s, 1);
        let a = f64::from(b) / 7.0 * 6.28 + h(5) * 0.6;
        let (r, ht, lean) = (0.05 + h(6) * 0.12, 0.32 + h(7) * 0.34, 0.12 + h(8) * 0.2);
        let (cx, cz) = (a.cos() * r, a.sin() * r);
        let (tx, tz) = (a.cos() * (r + lean), a.sin() * (r + lean));
        let (px, pz) = (-a.sin() * 0.035, a.cos() * 0.035);
        let foot0 = [(cx - px) as f32, 0.0, (cz - pz) as f32];
        let foot1 = [(cx + px) as f32, 0.0, (cz + pz) as f32];
        let tip = [tx as f32, ht as f32, tz as f32];
        for tri in [[foot0, foot1, tip], [foot1, foot0, tip]] {
            out.push((tri[0], 0.0));
            out.push((tri[1], 0.0));
            out.push((tri[2], 1.0));
        }
    }
    out
}

/// A clump of standing wheat about a metre tall: five straight stalks and their ears, as corners and a shade marker (0 the
/// stalk's foot, 1 its top, 2 the ear), each triangle both ways round.
pub fn wheat_stalks() -> Vec<([f32; 3], f32)> {
    let mut out = Vec::new();
    let mut tri = |t: [[f32; 3]; 3], k: [f32; 3]| {
        for (a, b) in [(0, 1), (1, 0)] {
            out.push((t[a], k[a]));
            out.push((t[b], k[b]));
            out.push((t[2], k[2]));
        }
    };
    for b in 0..5 {
        let h = |s: i32| hash2(b, s, 41) as f32;
        let a = b as f32 / 5.0 * std::f32::consts::TAU + h(1) * 0.8;
        let r = 0.04 + h(2) * 0.14;
        let (cx, cz) = (a.cos() * r, a.sin() * r);
        let ht = 0.85 + h(3) * 0.3;
        let lean = Vec2::new(a.cos(), a.sin()) * (0.04 + h(4) * 0.06);
        let (px, pz) = (-a.sin() * 0.012, a.cos() * 0.012);
        let top = [cx + lean.x * 0.8, ht * 0.8, cz + lean.y * 0.8];
        tri([[cx - px, 0.0, cz - pz], [cx + px, 0.0, cz + pz], top], [0.0, 0.0, 1.0]);
        // the ear: a narrow diamond from where the stalk ends to its tip
        let (ex, ez) = (-a.sin() * 0.035, a.cos() * 0.035);
        let mid = [cx + lean.x * 0.9, ht * 0.9, cz + lean.y * 0.9];
        let tip = [cx + lean.x, ht, cz + lean.y];
        tri([[mid[0] - ex, mid[1], mid[2] - ez], [mid[0] + ex, mid[1], mid[2] + ez], tip], [2.0, 2.0, 2.0]);
        tri([[mid[0] + ex, mid[1], mid[2] + ez], [mid[0] - ex, mid[1], mid[2] - ez], top], [2.0, 2.0, 1.0]);
    }
    out
}

/// A mesh of separate triangles from corners, normals and linear colours.
fn tri_mesh(pos: Vec<[f32; 3]>, nor: Vec<[f32; 3]>, col: Vec<[f32; 4]>) -> Mesh {
    let n = pos.len() as u32;
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, nor)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, col)
        .with_inserted_indices(Indices::U32((0..n).collect()))
}

/// Startup, after the map: the map's tufts in one mesh and its stones in another.
pub fn spawn_decor(
    mut commands: Commands,
    land: Option<Res<MapLand>>,
    map: Option<Res<VoxelMap>>,
    cfg: Option<Res<GameConfig>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    ramps: Option<Res<super::ramps::RampField>>,
) {
    let (Some(land), Some(map), Some(cfg)) = (land, map, cfg) else { return };
    // the P1 test map has neither a layout nor a biome: no decor; a stage of modules has its biome and no layout, and
    // its grass, tall grass and wheat (it had none before: the guard looked at the layout alone)
    if land.land.spec.layout.is_none() && land.land.spec.biome.is_none() {
        return;
    }
    let (mut tufts, mut stones) = decor::scatter(&map, &land, &cfg.build);
    let mut wheat = decor::wheat(&map, &land);
    println!("rustline decor: {} ciuffi d'erba ({} alti), {} di grano, {} sassi", tufts.len(), tufts.iter().filter(|t| t.tall).count(), wheat.len(), stones.len());
    // the tufts and stones stand on the blend of the columns' tops: drawn on the ramps where the ground is
    if let Some(f) = ramps.as_deref().filter(|f| f.on()) {
        for t in &mut tufts {
            t.at[1] += f.over_blend_m(&map, Vec2::new(t.at[0], t.at[2]));
        }
        for s in &mut stones {
            s.at[1] += f.over_blend_m(&map, Vec2::new(s.at[0], s.at[2]));
        }
        for t in &mut wheat {
            t.at[1] += f.over_blend_m(&map, Vec2::new(t.at[0], t.at[2]));
        }
    }
    let lin = |hex: u32, k: f32| {
        let c = rgb(hex).to_linear();
        [c.red * k, c.green * k, c.blue * k, 1.0]
    };
    let white = materials.add(StandardMaterial { base_color: Color::WHITE, perceptual_roughness: 0.95, ..default() });
    if !tufts.is_empty() {
        let blades = tuft_blades();
        let (mut pos, mut col) = (Vec::with_capacity(tufts.len() * blades.len()), Vec::with_capacity(tufts.len() * blades.len()));
        for t in &tufts {
            let tf = Transform::from_xyz(t.at[0], t.at[1], t.at[2]).with_rotation(Quat::from_rotation_y(t.yaw)).with_scale(Vec3::from(t.s));
            for &(p, tip) in &blades {
                pos.push(tf.transform_point(Vec3::from(p)).to_array());
                // the JS's vertex shades: 0.62, 0.58, 0.46 at the foot, 1.1, 1.08, 1.0 at the tip
                let k = if tip > 0.5 { [1.1, 1.08, 1.0] } else { [0.62, 0.58, 0.46] };
                let c = lin(t.col, 1.0);
                col.push([c[0] * k[0], c[1] * k[1], c[2] * k[2], 1.0]);
            }
        }
        let nor = vec![[0.0, 1.0, 0.0]; pos.len()]; // lit like the ground under it
        commands.spawn((Mesh3d(meshes.add(tri_mesh(pos, nor, col))), MeshMaterial3d(white.clone()), Transform::default(), super::fog_view::DecorPart));
    }
    if !wheat.is_empty() {
        // the standing wheat: dark at the stalks' feet, the field's gold at their tops, the ears a little paler
        let stalks = wheat_stalks();
        let (mut pos, mut col) = (Vec::with_capacity(wheat.len() * stalks.len()), Vec::with_capacity(wheat.len() * stalks.len()));
        for t in &wheat {
            let tf = Transform::from_xyz(t.at[0], t.at[1], t.at[2]).with_rotation(Quat::from_rotation_y(t.yaw)).with_scale(Vec3::from(t.s));
            let c = lin(t.col, 1.0);
            for &(p, k) in &stalks {
                pos.push(tf.transform_point(Vec3::from(p)).to_array());
                let m = [[0.55, 0.52, 0.42], [1.0, 1.0, 0.95], [1.12, 1.08, 0.92]][k as usize];
                col.push([c[0] * m[0], c[1] * m[1], c[2] * m[2], 1.0]);
            }
        }
        let nor = vec![[0.0, 1.0, 0.0]; pos.len()];
        commands.spawn((Mesh3d(meshes.add(tri_mesh(pos, nor, col))), MeshMaterial3d(white.clone()), Transform::default(), super::fog_view::DecorPart));
    }
    if !stones.is_empty() {
        let rock = jitter(Sphere::new(1.0).mesh().ico(0).unwrap_or_else(|_| Sphere::new(1.0).mesh().build()), 0.45, 5).with_duplicated_vertices().with_computed_flat_normals();
        let (Some(VertexAttributeValues::Float32x3(rp)), Some(VertexAttributeValues::Float32x3(rn))) =
            (rock.attribute(Mesh::ATTRIBUTE_POSITION), rock.attribute(Mesh::ATTRIBUTE_NORMAL))
        else {
            return;
        };
        let (mut pos, mut nor, mut col) = (Vec::new(), Vec::new(), Vec::new());
        for s in &stones {
            let tf = Transform::from_xyz(s.at[0], s.at[1], s.at[2])
                .with_rotation(Quat::from_euler(EulerRot::YXZ, s.yaw, s.tilt, 0.0))
                .with_scale(Vec3::from(s.s));
            let c = lin(s.col, 1.0);
            for (p, n) in rp.iter().zip(rn) {
                pos.push(tf.transform_point(Vec3::from(*p)).to_array());
                nor.push((tf.rotation * (Vec3::from(*n) / Vec3::from(s.s))).normalize_or_zero().to_array());
                col.push(c);
            }
        }
        commands.spawn((Mesh3d(meshes.add(tri_mesh(pos, nor, col))), MeshMaterial3d(white), Transform::default(), super::fog_view::DecorPart));
    }
}
