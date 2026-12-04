//! The big maps' trees drawn as the prototype draws them (porting phase 9d; js/terrain.js `rebuildDecor` and
//! `initTerrain` at commit 35266ce): light models over the voxel ground, never voxels. A conifer is a trunk under
//! three stacked cones, a broadleaf a taller trunk under three rounded crowns, a dead tree a bare trunk with four
//! branches; the share of each, and the colours of the crowns, are the biome's. Each tree's place in its cell, its
//! size, bearing, kind, colour and brightness come from the same hashes of the cell as the JS's.
//!
//! The trees' cells are the world's ([`crate::world::MapLand::trees`]); each part is tagged [`TreePart`] with its cell,
//! so the systems that later fell, burn or crush a tree can find what to change.

use std::collections::HashMap;

use bevy::{
    mesh::{ConeMeshBuilder, ConicalFrustumMeshBuilder, MeshBuilder, VertexAttributeValues},
    prelude::*,
};

use super::tank_view::rgb;
use crate::world::{MapLand, VoxelMap, WorldSet, noise::hash2};

/// The trunks' colours (js/terrain.js `PAL.trunk`).
const TRUNK: [u32; 3] = [0x4b3a2a, 0x56422f, 0x5e4a38];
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
        app.add_systems(Startup, spawn_trees.after(WorldSet::Generate));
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

/// Startup, after the map: one entity a part of every tree, sharing three meshes and a material per colour.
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
    let trunk = meshes.add(base_at_zero(ConicalFrustumMeshBuilder::new(0.6, 1.0, 1.0, 6).build()));
    let cone = meshes.add(jitter(base_at_zero(ConeMeshBuilder::new(1.0, 1.0, 8).build()), 0.12, 3));
    let blob = meshes.add(jitter(Sphere::new(1.0).mesh().ico(1).unwrap_or_else(|_| Sphere::new(1.0).mesh().build()), 0.22, 4));
    let b = land.land.spec.biome.as_ref();
    let shares = b.map_or([0.5, 0.95], |b| b.trees);
    let conifer: Vec<u32> = b.map_or(CONIFER.to_vec(), |b| if b.conifer.is_empty() { CONIFER.to_vec() } else { b.conifer.clone() });
    let leaf: Vec<u32> = b.map_or(LEAF.to_vec(), |b| if b.leaf.is_empty() { LEAF.to_vec() } else { b.leaf.clone() });
    let dead: Vec<u32> = b.map_or(DEAD.to_vec(), |b| if b.dead.is_empty() { DEAD.to_vec() } else { b.dead.clone() });
    // a material per colour and brightness (the JS's colour × k, in linear light), the brightness in steps of 2 %
    let mut cache: HashMap<(u32, i32), Handle<StandardMaterial>> = HashMap::new();
    let mut mat = |hex: u32, k: f64| {
        let q = (k * 50.0).round() as i32;
        cache
            .entry((hex, q))
            .or_insert_with(|| {
                let c = rgb(hex).to_linear() * (q as f32 / 50.0);
                materials.add(StandardMaterial { base_color: Color::LinearRgba(c.with_alpha(1.0)), perceptual_roughness: 0.95, ..default() })
            })
            .clone()
    };
    let mut put = |cell: [i32; 2], mesh: &Handle<Mesh>, m: Handle<StandardMaterial>, at: Vec3, rot: [f32; 3], s: Vec3| {
        commands.spawn((
            Mesh3d(mesh.clone()),
            MeshMaterial3d(m),
            Transform { translation: at, rotation: Quat::from_euler(EulerRot::YXZ, rot[1], rot[0], rot[2]), scale: s },
            TreePart { cell },
        ));
    };
    for &[x, z] in &land.trees {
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
        if kind < shares[0] {
            // a conifer
            put(cell, &trunk, mat(pick(&TRUNK, kind * 2.0), br), Vec3::new(px, y, pz), [0.0, yaw, 0.0], Vec3::new(0.22 * s, 1.8 * s, 0.22 * s));
            let cc = pick(&conifer, hash2(x, z, 825));
            for (k, (dy, w, h)) in [(1.1, 1.55, 2.3), (2.3, 1.2, 2.0), (3.4, 0.82, 1.8)].into_iter().enumerate() {
                let m = mat(cc, br * (1.0 + 0.04 * k as f64));
                put(cell, &cone, m, Vec3::new(px, y + dy * s, pz), [0.0, yaw + k as f32, 0.0], Vec3::new(w * s, h * s, w * s));
            }
        } else if kind < shares[1] {
            // a broadleaf
            put(cell, &trunk, mat(pick(&TRUNK, kind), br), Vec3::new(px, y, pz), [0.0, yaw, 0.0], Vec3::new(0.28 * s, 2.6 * s, 0.28 * s));
            let lc = pick(&leaf, hash2(x, z, 826));
            let (sy, cy) = (yaw.sin(), yaw.cos());
            put(cell, &blob, mat(lc, br), Vec3::new(px, y + 3.2 * s, pz), [0.0, yaw, 0.0], Vec3::new(1.55 * s, 1.25 * s, 1.55 * s));
            put(cell, &blob, mat(lc, br * 0.94), Vec3::new(px + sy * 0.8 * s, y + 2.7 * s, pz + cy * 0.8 * s), [0.0, yaw, 0.0], Vec3::new(1.1 * s, 0.95 * s, 1.1 * s));
            put(cell, &blob, mat(lc, br * 1.06), Vec3::new(px - cy * 0.7 * s, y + 2.8 * s, pz + sy * 0.7 * s), [0.0, yaw, 0.0], Vec3::new(1.0 * s, 0.9 * s, 1.0 * s));
        } else {
            // a dead tree: a bare trunk and four branches
            let dc = pick(&dead, kind * 3.0);
            put(cell, &trunk, mat(dc, br), Vec3::new(px, y, pz), [0.0, yaw, 0.0], Vec3::new(0.22 * s, 3.6 * s, 0.22 * s));
            for k in 0..4 {
                let kf = k as f32;
                put(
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
}
