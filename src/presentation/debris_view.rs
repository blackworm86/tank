//! The debris on screen (P6): a cube a chip, in its material's colour, turned as it spins (js/view.js:1013).
//!
//! The cubes are a pool that only grows to the most chips seen at once (`[debris] max` at most): a frame poses the
//! ones it needs and hides the rest, so nothing is spawned or freed while the debris flies.

use std::collections::HashMap;

use bevy::{
    light::{NotShadowCaster, NotShadowReceiver},
    prelude::*,
};

use crate::{systems::debris::Debris, world::VoxelMap};

/// Marks a debris cube of the pool.
#[derive(Component)]
pub struct DebrisCube;

/// Poses a cube of the pool on every chip, in its material's colour, and hides the cubes left over.
#[allow(clippy::too_many_arguments)]
pub fn draw_debris(
    mut commands: Commands,
    debris: Res<Debris>,
    map: Option<Res<VoxelMap>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut cube: Local<Option<Handle<Mesh>>>,
    mut colours: Local<HashMap<u8, Handle<StandardMaterial>>>,
    mut pool: Local<Vec<Entity>>,
    mut q: Query<(&mut Transform, &mut Visibility, &mut MeshMaterial3d<StandardMaterial>), With<DebrisCube>>,
) {
    let Some(map) = map else { return };
    if debris.chips.is_empty() && pool.is_empty() {
        return;
    }
    let mesh = cube.get_or_insert_with(|| meshes.add(Cuboid::new(1.0, 1.0, 1.0))).clone();
    // Grow the pool to the chips there are (the new cubes are posed from the next frame).
    while pool.len() < debris.chips.len() {
        let e = commands
            .spawn((Mesh3d(mesh.clone()), MeshMaterial3d::<StandardMaterial>::default(), Transform::default(), Visibility::Hidden, NotShadowCaster, NotShadowReceiver, DebrisCube))
            .id();
        pool.push(e);
    }
    for (i, &e) in pool.iter().enumerate() {
        let Ok((mut t, mut vis, mut mat)) = q.get_mut(e) else { continue };
        let Some(c) = debris.chips.get(i) else {
            *vis = Visibility::Hidden;
            continue;
        };
        let handle = colours
            .entry(c.mat)
            .or_insert_with(|| {
                let col = map.materials.get(c.mat).map_or(0x808080, |d| d.color);
                materials.add(StandardMaterial { base_color: super::tank_view::rgb(col), perceptual_roughness: 0.95, ..default() })
            })
            .clone();
        if mat.0 != handle {
            mat.0 = handle;
        }
        *vis = Visibility::Inherited;
        t.translation = c.pos;
        t.rotation = Quat::from_euler(EulerRot::XYZ, c.rot.x, c.rot.y, 0.0);
        t.scale = Vec3::splat(c.size);
    }
}
