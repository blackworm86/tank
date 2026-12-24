//! The Rats' automatic turrets drawn ([`crate::systems::auto_turret`]): each one standing is
//! `assets/models/ratti_torretta.glb` where it was set down, turned whole to where its gun aims (its model is one piece:
//! the tripod turns with the dome); destroyed, `ratti_torretta_distrutta.glb` lies there till its wreck is gone. Its
//! rounds are the fight's tracers, from its muzzle.

use bevy::{gltf::Gltf, prelude::*, world_serialization::WorldAssetRoot};

use crate::systems::auto_turret::Turrets;

/// The model drawn for turret `id`, and whether it is the wreck's.
#[derive(Component, Clone, Copy, Debug)]
pub struct TurretModel {
    /// See the type.
    pub id: u32,
    /// See the type.
    pub wreck: bool,
}

/// The two models' scenes.
const MODEL: &str = "models/ratti_torretta.glb";
/// See [`MODEL`].
const WRECK: &str = "models/ratti_torretta_distrutta.glb";

/// The two models, asked for once.
#[derive(Default)]
pub struct TurretGltfs(Vec<Handle<Gltf>>);

/// Each frame: a model for each turret, its wreck once destroyed, turned to its aim; none for a turret gone. The models
/// are drawn as their scenes are, with their own colours, as the viewer shows them (in metres, facing +Z as the
/// vehicles do).
pub fn draw_turrets(
    mut commands: Commands,
    server: Res<AssetServer>,
    gltfs: Res<Assets<Gltf>>,
    tr: Option<Res<Turrets>>,
    mut asked: Local<TurretGltfs>,
    mut made: Query<(Entity, &TurretModel, &mut Transform)>,
) {
    let list = tr.as_deref().map_or(&[][..], |t| t.list.as_slice());
    if list.is_empty() && made.is_empty() {
        return;
    }
    if asked.0.is_empty() {
        asked.0 = vec![server.load(MODEL), server.load(WRECK)];
    }
    let mut have = Vec::new();
    for (e, m, mut at) in &mut made {
        match list.iter().find(|t| t.id == m.id) {
            Some(t) if t.alive() != m.wreck => {
                at.translation = Vec3::new(t.at.x, t.y, t.at.y);
                if t.alive() {
                    at.rotation = Quat::from_rotation_y(t.yaw);
                }
                have.push(m.id);
            }
            // gone, or its state changed: drawn again below
            _ => commands.entity(e).despawn(),
        }
    }
    for t in list.iter().filter(|t| !have.contains(&t.id)) {
        let wreck = !t.alive();
        let h = &asked.0[usize::from(wreck)];
        let Some(gltf) = gltfs.get(h).filter(|_| server.is_loaded_with_dependencies(h)) else { continue };
        let Some(scene) = gltf.default_scene.clone().or_else(|| gltf.scenes.first().cloned()) else { continue };
        let at = Transform::from_xyz(t.at.x, t.y, t.at.y).with_rotation(Quat::from_rotation_y(t.yaw));
        commands.spawn((WorldAssetRoot(scene), at, Visibility::default(), TurretModel { id: t.id, wreck }));
    }
}
