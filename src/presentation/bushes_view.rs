//! The bushes drawn (src/systems/bushes.rs): light models over the voxel ground, never voxels, as the trees
//! ([`super::trees_view`]). A bush is two or three rough green blobs, about two metres tall, its size, bearing, colour
//! and brightness from hashes of its cell; a crushed one is laid flat, a mat of leaves on the ground.

use std::collections::HashMap;

use bevy::prelude::*;

use super::tank_view::rgb;
use crate::world::{MapLand, MapReady, VoxelMap, noise::hash2};

/// The leaves' colours: darker and greener than the trees' crowns, so the bushes read apart.
const LEAVES: [u32; 5] = [0x4a5a2c, 0x55632f, 0x5f6a34, 0x4e5e36, 0x67683a];

/// One part of a drawn bush: the 1 m cell of the bush it belongs to.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub struct BushPart {
    /// The bush's cell, metres.
    pub cell: [i32; 2],
}

/// Draws the map's bushes once the map is made, and lays the crushed ones flat.
pub struct BushesViewPlugin;

impl Plugin for BushesViewPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(MapReady, spawn_bushes.after(super::ramps::build_field)).add_systems(Update, lay_crushed);
    }
}

/// A rough ball: an icosphere with its corners moved by a hash, its normals smoothed.
fn blob_mesh() -> Mesh {
    let mut m = Sphere::new(1.0).mesh().ico(1).unwrap_or_else(|_| Sphere::new(1.0).mesh().build());
    if let Some(bevy::mesh::VertexAttributeValues::Float32x3(ps)) = m.attribute_mut(Mesh::ATTRIBUTE_POSITION) {
        for p in ps.iter_mut() {
            let k = (p[0] * 97.0).round() as i32 * 7 + (p[1] * 89.0).round() as i32 * 13 + (p[2] * 83.0).round() as i32 * 31;
            for (a, v) in p.iter_mut().enumerate() {
                *v += (hash2(k, a as i32 + 1, 9) as f32 - 0.5) * 0.3;
            }
        }
    }
    m.compute_smooth_normals();
    m
}

/// Startup, after the map: one entity a blob of every bush, sharing one mesh and a material per colour.
pub fn spawn_bushes(
    mut commands: Commands,
    land: Option<Res<MapLand>>,
    map: Option<Res<VoxelMap>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let (Some(land), Some(map)) = (land, map) else { return };
    if land.bushes.is_empty() {
        return;
    }
    draw_bushes(&mut commands, land.bushes.iter().copied(), &map, &mut meshes, &mut materials);
}

/// One entity a blob of every bush of `cells` (1 m cells): the map's at its start, or a hedge an automatic run plants
/// ([`crate::presentation::ai_view::drive_ai_run`]).
pub fn draw_bushes(commands: &mut Commands, cells: impl IntoIterator<Item = [i32; 2]>, map: &VoxelMap, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>) {
    let blob = meshes.add(blob_mesh());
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
    for [x, z] in cells {
        let px = x as f32 + 0.5 + (hash2(x, z, 930) as f32 - 0.5) * 0.4;
        let pz = z as f32 + 0.5 + (hash2(z, x, 930) as f32 - 0.5) * 0.4;
        let Some(gs) = map.ground_at(px, pz) else { continue };
        let y = gs.ground_m;
        let s = 0.85 + hash2(x, z, 931) as f32 * 0.35;
        let yaw = hash2(x, z, 932) as f32 * std::f32::consts::TAU;
        let col = LEAVES[(hash2(x, z, 933) * LEAVES.len() as f64) as usize % LEAVES.len()];
        let br = 0.85 + hash2(x, z, 934) * 0.25;
        let (sy, cy) = (yaw.sin(), yaw.cos());
        // a big low blob and one or two smaller over it: the top near 2 m, so a standing man is hidden
        let parts = [(0.0, 0.0, 0.85, 1.05, 0.85, 1.0), (sy * 0.35, cy * 0.35, 1.45, 0.7, 0.6, 0.94), (-cy * 0.3, sy * 0.3, 1.3, 0.65, 0.55, 1.07)];
        let n = 2 + usize::from(hash2(x, z, 935) < 0.5);
        for &(dx, dz, dy, w, h, k) in &parts[..n] {
            commands.spawn((
                Mesh3d(blob.clone()),
                MeshMaterial3d(mat(col, br * k)),
                Transform { translation: Vec3::new(px + dx * s, y + dy * s, pz + dz * s), rotation: Quat::from_rotation_y(yaw), scale: Vec3::new(w * s, h * s, w * s) },
                BushPart { cell: [x, z] },
            ));
        }
    }
}

/// The bushes crushed since the last frame lie flat: every blob squashed to a mat on the ground.
pub fn lay_crushed(
    bushes: Option<ResMut<crate::systems::bushes::Bushes>>,
    map: Option<Res<VoxelMap>>,
    mut parts: Query<(&BushPart, &mut Transform)>,
    ramps: Option<Res<super::ramps::RampField>>,
) {
    let Some(mut bushes) = bushes else { return };
    if bushes.crushed.is_empty() {
        return;
    }
    let crushed: std::collections::HashSet<[i32; 2]> = std::mem::take(&mut bushes.crushed).into_iter().collect();
    for (p, mut tf) in &mut parts {
        if crushed.contains(&p.cell) {
            let g = map.as_ref().and_then(|m| m.ground_at(tf.translation.x, tf.translation.z)).map_or(tf.translation.y - 1.0, |g| g.ground_m);
            let over = ramps.as_deref().zip(map.as_deref()).map_or(0.0, |(f, m)| f.over_blend_m(m, tf.translation.xz()));
            tf.translation.y = g + over + 0.08;
            tf.scale = Vec3::new(tf.scale.x * 1.2, 0.12, tf.scale.z * 1.2);
        }
    }
}
