//! The collapses' pieces on screen (P3): one mesh per piece built from its own voxels, coloured by material, posed
//! where the physics has it each frame, taken away when the piece is gone.
//!
//! The spike drew its pieces by ray marching an atlas of their volumes (S4.4); here a piece is a plain mesh of its
//! outer faces (production/porting-plan.md, P3): a piece lives a few seconds and has at most a few thousand voxels.

use std::collections::{HashMap, HashSet};

use bevy::{
    asset::RenderAssetUsages,
    light::{NotShadowCaster, NotShadowReceiver},
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
};

use crate::{
    config::GameConfig,
    systems::destruction::Destruction,
    world::{VoxelMap, materials::MaterialTable},
};

/// Marks a piece's mesh with the piece's id.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub struct PieceView(pub u64);

/// The six faces of a voxel: the normal and the four corners (counter-clockwise seen from outside), unit cube.
const FACES: [([i32; 3], [[f32; 3]; 4]); 6] = [
    ([1, 0, 0], [[1., 0., 0.], [1., 1., 0.], [1., 1., 1.], [1., 0., 1.]]),
    ([-1, 0, 0], [[0., 0., 1.], [0., 1., 1.], [0., 1., 0.], [0., 0., 0.]]),
    ([0, 1, 0], [[0., 1., 0.], [0., 1., 1.], [1., 1., 1.], [1., 1., 0.]]),
    ([0, -1, 0], [[0., 0., 1.], [0., 0., 0.], [1., 0., 0.], [1., 0., 1.]]),
    ([0, 0, 1], [[1., 0., 1.], [1., 1., 1.], [0., 1., 1.], [0., 0., 1.]]),
    ([0, 0, -1], [[0., 0., 0.], [0., 1., 0.], [1., 1., 0.], [1., 0., 0.]]),
];

/// The mesh of a volume of `size` voxels (two bytes a voxel, material then damage, laid out `x + sx * (y + sy * z)`)
/// centred on its middle, `vm` metres a voxel: the faces between a solid voxel and air, coloured by material and a
/// little darker where damaged, and lit as the voxel renderer lights the world: `ambient + (1 - ambient) x max(n . sun,
/// 0)` with the face's normal in the piece's frame (a piece turns little before it is set down). `None` when nothing
/// is solid.
#[allow(clippy::too_many_arguments)]
pub fn piece_mesh(vol: &[u8], size: IVec3, vm: f32, mats: &MaterialTable, solid: &[bool; 256], sun: Vec3, ambient: f32) -> Option<Mesh> {
    let at = |x: i32, y: i32, z: i32| -> u8 {
        if x < 0 || y < 0 || z < 0 || x >= size.x || y >= size.y || z >= size.z {
            return 0;
        }
        vol[2 * (x + size.x * (y + size.y * z)) as usize]
    };
    let half = size.as_vec3() * 0.5;
    let (mut pos, mut nor, mut col, mut idx) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for z in 0..size.z {
        for y in 0..size.y {
            for x in 0..size.x {
                let m = at(x, y, z);
                if !solid[m as usize] {
                    continue;
                }
                let dmg = vol[2 * (x + size.x * (y + size.y * z)) as usize + 1];
                let c = mats.get(m).map_or(0x808080, |d| d.color);
                let k = 1.0 - 0.35 * f32::from(dmg) / 255.0;
                let rgb = [(c >> 16 & 255) as f32 / 255.0 * k, (c >> 8 & 255) as f32 / 255.0 * k, (c & 255) as f32 / 255.0 * k, 1.0];
                for (n, corners) in FACES {
                    if solid[at(x + n[0], y + n[1], z + n[2]) as usize] {
                        continue;
                    }
                    let nv = Vec3::new(n[0] as f32, n[1] as f32, n[2] as f32);
                    let lit = ambient + (1.0 - ambient) * nv.dot(sun).max(0.0);
                    let shaded = [rgb[0] * lit, rgb[1] * lit, rgb[2] * lit, 1.0];
                    let base = pos.len() as u32;
                    for q in corners {
                        pos.push([(x as f32 + q[0] - half.x) * vm, (y as f32 + q[1] - half.y) * vm, (z as f32 + q[2] - half.z) * vm]);
                        nor.push([n[0] as f32, n[1] as f32, n[2] as f32]);
                        col.push(shaded);
                    }
                    idx.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
                }
            }
        }
    }
    if idx.is_empty() {
        return None;
    }
    Some(
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, nor)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, col)
            .with_inserted_indices(Indices::U32(idx)),
    )
}

/// Each frame: a mesh for every new piece, every piece posed, the meshes of the pieces gone despawned.
#[allow(clippy::too_many_arguments)]
pub fn draw_pieces(
    mut commands: Commands,
    cfg: Res<GameConfig>,
    d: Option<Res<Destruction>>,
    map: Res<VoxelMap>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut shared: Local<Option<Handle<StandardMaterial>>>,
    mut drawn: Local<HashMap<u64, Entity>>,
    mut q: Query<&mut Transform, With<PieceView>>,
) {
    let Some(d) = d else { return };
    let mat = shared
        .get_or_insert_with(|| materials.add(StandardMaterial { base_color: Color::WHITE, unlit: true, ..default() }))
        .clone();
    let solid: [bool; 256] = std::array::from_fn(|m| map.world.is_solid(m as u8));
    let vm = map.voxel_m;
    let sun = Vec3::from(cfg.render.sun_dir).normalize_or(Vec3::Y);
    let mut alive = HashSet::with_capacity(d.phys.pieces.len());
    for (i, p) in d.phys.pieces.iter().enumerate() {
        alive.insert(p.id);
        let (pos, rot) = d.phys.pose(i);
        if let Some(&e) = drawn.get(&p.id) {
            if let Ok(mut t) = q.get_mut(e) {
                t.translation = pos;
                t.rotation = rot;
            }
            continue;
        }
        let size = (p.half * 2.0 / vm).round().as_ivec3().max(IVec3::ONE);
        let mesh = match p.vol.as_deref() {
            Some(vol) => piece_mesh(vol, size, vm, &map.materials, &solid, sun, cfg.render.ambient),
            None => Some(Mesh::from(Cuboid::new(p.half.x * 2.0, p.half.y * 2.0, p.half.z * 2.0))),
        };
        let Some(mesh) = mesh else { continue };
        let e = commands
            .spawn((
                Mesh3d(meshes.add(mesh)),
                MeshMaterial3d(mat.clone()),
                Transform { translation: pos, rotation: rot, ..default() },
                NotShadowCaster,
                NotShadowReceiver,
                PieceView(p.id),
            ))
            .id();
        drawn.insert(p.id, e);
    }
    // The falling blocks' storeys (design/collapse-progressive.md section 4): posed and squashed by the block.
    for f in &d.falling {
        for p in f.parts.iter().filter(|p| p.born && !p.gone) {
            alive.insert(p.view);
            let scale = Vec3::new(1.0, p.scale_y, 1.0);
            if let Some(&e) = drawn.get(&p.view) {
                if let Ok(mut t) = q.get_mut(e) {
                    t.translation = p.pos;
                    t.rotation = p.rot;
                    t.scale = scale;
                }
                continue;
            }
            let Some(mesh) = piece_mesh(&p.vol, p.size, vm, &map.materials, &solid, sun, cfg.render.ambient) else { continue };
            let e = commands
                .spawn((
                    Mesh3d(meshes.add(mesh)),
                    MeshMaterial3d(mat.clone()),
                    Transform { translation: p.pos, rotation: p.rot, scale },
                    NotShadowCaster,
                    NotShadowReceiver,
                    PieceView(p.view),
                ))
                .id();
            drawn.insert(p.view, e);
        }
    }
    drawn.retain(|id, e| {
        let keep = alive.contains(id);
        if !keep {
            commands.entity(*e).despawn();
        }
        keep
    });
}
