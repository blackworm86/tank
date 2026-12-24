//! The Rats' automatic turrets drawn ([`crate::systems::auto_turret`]): each one standing is
//! `assets/models/ratti_torretta.glb` where it was set down, turned whole to where its gun aims (its model is one piece:
//! the tripod turns with the dome); destroyed, `ratti_torretta_distrutta.glb` lies there till its wreck is gone. Its
//! rounds are the fight's tracers, from its muzzle. The player's turret wears the player's colours, not the Rats'
//! (the director, 2026-12-24, on the Rats' hulls; the coordinator, the same for the modules): each material the
//! Rats' palette names takes its colour from `vehicle_model::players_colour`, their crescent is hidden; the scene is
//! shown once painted, never pink.

use std::collections::HashMap;

use bevy::{
    gltf::{Gltf, GltfMaterialName},
    prelude::*,
    world_serialization::WorldAssetRoot,
};

use super::vehicle_model::{RATS_SIGN, players_colour};
use crate::systems::auto_turret::Turrets;

/// The model drawn for turret `id`, and whether it is the wreck's.
#[derive(Component, Clone, Copy, Debug)]
pub struct TurretModel {
    /// See the type.
    pub id: u32,
    /// See the type.
    pub wreck: bool,
    /// Whether its scene is in the player's colours and shown.
    pub painted: bool,
}

/// The two models' scenes.
const MODEL: &str = "models/ratti_torretta.glb";
/// See [`MODEL`].
const WRECK: &str = "models/ratti_torretta_distrutta.glb";

/// The two models, asked for once, and their materials in the player's colours, by the Rats' material's name.
#[derive(Resource, Default)]
pub struct TurretGltfs {
    asked: Vec<Handle<Gltf>>,
    paint: HashMap<String, Handle<StandardMaterial>>,
}

/// Each frame: a model for each turret, its wreck once destroyed, turned to its aim; none for a turret gone. The models
/// are drawn as their scenes are (in metres, facing +Z as the vehicles do), hidden till [`paint_turrets`] has them in
/// the player's colours.
pub fn draw_turrets(
    mut commands: Commands,
    server: Res<AssetServer>,
    gltfs: Res<Assets<Gltf>>,
    tr: Option<Res<Turrets>>,
    mut asked: ResMut<TurretGltfs>,
    mut made: Query<(Entity, &TurretModel, &mut Transform)>,
) {
    let list = tr.as_deref().map_or(&[][..], |t| t.list.as_slice());
    if list.is_empty() && made.is_empty() {
        return;
    }
    if asked.asked.is_empty() {
        asked.asked = vec![server.load(MODEL), server.load(WRECK)];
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
        let h = &asked.asked[usize::from(wreck)];
        let Some(gltf) = gltfs.get(h).filter(|_| server.is_loaded_with_dependencies(h)) else { continue };
        let Some(scene) = gltf.default_scene.clone().or_else(|| gltf.scenes.first().cloned()) else { continue };
        let at = Transform::from_xyz(t.at.x, t.y, t.at.y).with_rotation(Quat::from_rotation_y(t.yaw));
        commands.spawn((WorldAssetRoot(scene), at, Visibility::Hidden, TurretModel { id: t.id, wreck, painted: false }));
    }
}

/// A turret's scene, once in: its Rats' colours turned into the player's (each piece by its glTF material's name), the
/// crescent hidden, then shown.
#[allow(clippy::type_complexity)]
pub fn paint_turrets(
    mut asked: ResMut<TurretGltfs>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut roots: Query<(Entity, &mut TurretModel)>,
    kids: Query<&Children>,
    mut pieces: Query<(&GltfMaterialName, &mut MeshMaterial3d<StandardMaterial>, &mut Visibility), Without<TurretModel>>,
    mut shown: Query<&mut Visibility, With<TurretModel>>,
) {
    for (root, mut m) in &mut roots {
        if m.painted || !kids.iter_descendants(root).any(|k| pieces.contains(k)) {
            continue;
        }
        for k in kids.iter_descendants(root) {
            let Ok((name, mut mat, mut vis)) = pieces.get_mut(k) else { continue };
            if name.0 == RATS_SIGN {
                *vis = Visibility::Hidden;
                continue;
            }
            let Some(c) = players_colour(&name.0) else { continue };
            let swap = match asked.paint.get(&name.0) {
                Some(h) => h.clone(),
                None => {
                    let Some(mut sm) = materials.get(&mat.0).cloned() else { continue };
                    sm.base_color = Color::LinearRgba(c);
                    let h = materials.add(sm);
                    asked.paint.insert(name.0.clone(), h.clone());
                    h
                }
            };
            mat.0 = swap;
        }
        if let Ok(mut v) = shown.get_mut(root) {
            *v = Visibility::Inherited;
        }
        m.painted = true;
    }
}

/// The turrets drawn, in the player's colours.
pub struct TurretViewPlugin;

impl Plugin for TurretViewPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<TurretGltfs>().add_systems(Update, (draw_turrets, paint_turrets).chain());
    }
}
