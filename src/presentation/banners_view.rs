//! The settlements' flags and the Horde's drapes drawn ([`crate::campaign::banners`]): the models of
//! `[tank_model] banners`, the pole with one of its seven cloths shown (`TELO.<faction>`, [`other_cloth`]), and once
//! destroyed their second state (the pole fallen with its cloth, the drape burnt). What the fog of war hides changes
//! only when its cell is seen again, as the other props do (design/fog-of-war.md).

use std::collections::HashMap;

use bevy::{gltf::Gltf, prelude::*, world_serialization::WorldAssetRoot};

use super::{
    fog_view::{FogView, SEEN},
    props_view::{PropPart, anchor_stands},
    visore::other_cloth,
};
use crate::{
    campaign::banners::{Banner, DRAPE_FOOT_M, DRAPE_M},
    config::GameConfig,
    systems::{hittable::Hittable, obstacles::ObstaclesPlugin},
    world::VoxelMap,
};

/// What a banner is drawn as now.
#[derive(Component, Clone, Debug)]
pub struct Drawn {
    /// Its scene.
    root: Entity,
    /// In its second state.
    down: bool,
    /// The cloth shown; `None` till the scene is in.
    cloth: Option<String>,
}

/// The model of a banner, a key of `[tank_model] banners`.
pub fn model_key(drape: bool, down: bool) -> &'static str {
    match (drape, down) {
        (false, false) => "bandiera",
        (false, true) => "bandiera_abbattuta",
        (true, false) => "drappo",
        (true, true) => "drappo_bruciato",
    }
}

/// Each banner gets its model, once read, and its second state's once it is destroyed and seen; one destroyed whose
/// ground or wall is gone goes too.
fn draw_banners(
    mut commands: Commands,
    cfg: Res<GameConfig>,
    server: Res<AssetServer>,
    gltfs: Res<Assets<Gltf>>,
    view: Option<Res<FogView>>,
    map: Option<Res<VoxelMap>>,
    mut asked: Local<HashMap<&'static str, Handle<Gltf>>>,
    q: Query<(Entity, &Banner, &Hittable, &PropPart, &Transform, Option<&Drawn>)>,
) {
    for (e, b, h, part, tf, drawn) in &q {
        // both states are asked for at once: the second is ready when it is needed
        for down in [false, true] {
            let k = model_key(b.drape, down);
            if let (false, Some(p)) = (asked.contains_key(k), cfg.tank_model.banners.get(k)) {
                asked.insert(k, server.load(p.clone()));
            }
        }
        let seen = view.as_ref().is_none_or(|v| v.at(tf.translation.xz()) == SEEN);
        if !h.alive() && seen && map.as_ref().is_some_and(|m| !anchor_stands(m, part.anchor)) {
            commands.entity(e).despawn();
            continue;
        }
        let down = !h.alive() && (seen || drawn.is_some_and(|d| d.down));
        if drawn.is_some_and(|d| d.down == down) {
            continue;
        }
        let Some(gltf) = asked.get(model_key(b.drape, down)).filter(|h| server.is_loaded_with_dependencies(*h)).and_then(|h| gltfs.get(h)) else { continue };
        let Some(scene) = gltf.default_scene.clone().or_else(|| gltf.scenes.first().cloned()) else { continue };
        if let Some(d) = drawn {
            commands.entity(d.root).despawn();
        }
        // the drape's origin is on the wall, its obstacle's at the cloth's lower end
        let at = if b.drape { Vec3::new(0.0, DRAPE_FOOT_M, -DRAPE_M[3] * 0.5) } else { Vec3::ZERO };
        let root = commands.spawn((WorldAssetRoot(scene), Transform::from_translation(at), Visibility::Hidden)).id();
        commands.entity(e).add_child(root).insert(Drawn { root, down, cloth: None });
    }
}

/// The cloth of who holds the settlement shown and the other six hidden, once the scene is in and at each change seen.
fn show_cloth(
    view: Option<Res<FogView>>,
    mut q: Query<(&Banner, &Transform, &mut Drawn)>,
    kids: Query<&Children>,
    names: Query<&Name>,
    mut vis: Query<&mut Visibility>,
) {
    for (b, tf, mut d) in &mut q {
        let seen = view.as_ref().is_none_or(|v| v.at(tf.translation.xz()) == SEEN);
        if d.cloth.as_ref() == Some(&b.cloth) || (d.cloth.is_some() && !seen) || kids.iter_descendants(d.root).next().is_none() {
            continue;
        }
        for k in kids.iter_descendants(d.root) {
            if let (Ok(n), Ok(mut v)) = (names.get(k), vis.get_mut(k))
                && n.as_str().starts_with("TELO.")
            {
                *v = if other_cloth(n.as_str(), &b.cloth) { Visibility::Hidden } else { Visibility::Inherited };
            }
        }
        if let Ok(mut v) = vis.get_mut(d.root) {
            *v = Visibility::Inherited;
        }
        d.cloth = Some(b.cloth.clone());
    }
}

/// The settlements' flags and drapes on screen.
pub struct BannersViewPlugin;

impl Plugin for BannersViewPlugin {
    fn build(&self, app: &mut App) {
        if !app.is_plugin_added::<ObstaclesPlugin>() {
            app.add_plugins(ObstaclesPlugin);
        }
        app.add_systems(Update, (draw_banners, show_cloth).chain().after(crate::systems::obstacles::obstacles_destroyed));
    }
}
