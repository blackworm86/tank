//! The Horde's structures drawn as their models by hand (`[tank_model] structures`, tools/asset-pipeline/modelli/
//! mano_src/orda_strutture.py, Studio steps 111-117), never voxels (the director's rule: voxels only for the ground,
//! the buildings and cover): the base's radio mast, the relay's antenna, the cage, the raiders' tents and the building
//! site's scaffold, each a prop of the map ([`PropKind`], placed by crate::world::modular and crate::world::sites).
//! Each has two states: the mast, the tent and the scaffold fall once destroyed; the relay's antenna, which a hit does
//! not bring down (design/ia-generale.md §3.1), shows fallen once the relay falls (its radio post destroyed or taken,
//! crate::campaign::ops::relay_step); the cage shows open once its prisoners are out (freed, or taken away). A mast
//! and an antenna fall away from the tank (their fallen models lie along their +X). What the fog of war hides changes
//! only when its cell is seen again, as the other props do (design/fog-of-war.md). `RUSTLINE_ORDA_GIU=1` draws every
//! piece in its second state from the start, for a look at those models in play (the map run's close-ups).

use std::collections::HashMap;

use bevy::{gltf::Gltf, prelude::*, world_serialization::WorldAssetRoot};

use super::{
    fog_view::{FogView, SEEN},
    props_view::{PropPart, anchor_stands},
};
use crate::{
    config::GameConfig,
    systems::{
        combat::{Battle, PrisonEnd},
        hittable::Hittable,
        obstacles::ObstaclesPlugin,
        tank::Tank,
    },
    world::{VoxelMap, plot::PropKind},
};

/// A structure of the Horde's on the map, by its kind.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub struct HordePiece(pub PropKind);

impl HordePiece {
    /// The piece a prop of kind `k` is, `None` for the other props.
    pub fn of(k: PropKind) -> Option<Self> {
        matches!(k, PropKind::HordeMast | PropKind::HordeRelay | PropKind::HordeCage | PropKind::HordeTent | PropKind::HordeScaffold).then_some(Self(k))
    }

    /// Its model, a key of `[tank_model] structures`: whole, or in its second state (`down`).
    pub fn model_key(self, down: bool) -> &'static str {
        match (self.0, down) {
            (PropKind::HordeMast, false) => "palo_radio",
            (PropKind::HordeMast, true) => "palo_radio_abbattuto",
            (PropKind::HordeRelay, false) => "antenna_ponte",
            (PropKind::HordeRelay, true) => "antenna_ponte_abbattuto",
            (PropKind::HordeCage, false) => "gabbia",
            (PropKind::HordeCage, true) => "gabbia_aperta",
            (PropKind::HordeTent, false) => "tenda",
            (PropKind::HordeTent, true) => "tenda_distrutto",
            (_, false) => "impalcatura",
            (_, true) => "impalcatura_distrutto",
        }
    }
}

/// What a structure is drawn as now.
#[derive(Component, Clone, Copy, Debug)]
pub struct Drawn {
    /// Its scene.
    root: Entity,
    /// In its second state.
    down: bool,
}

/// Whether every piece is drawn in its second state (`RUSTLINE_ORDA_GIU=1`), the fleet's radio post and depot too
/// (crate::horde::view::structures).
pub(crate) fn all_down() -> bool {
    std::env::var("RUSTLINE_ORDA_GIU").is_ok_and(|v| v == "1")
}

/// Whether the piece is in its second state by the rules: the relay's antenna once the relay is down, the cage once its
/// prisoners are out, the rest once destroyed.
fn fallen(piece: HordePiece, hit: Option<&Hittable>, battle: Option<&Battle>) -> bool {
    if all_down() {
        return true;
    }
    match piece.0 {
        PropKind::HordeRelay => battle.and_then(|b| b.command.as_ref()).is_some_and(|c| c.cut || c.radio_taken()),
        PropKind::HordeCage => battle.and_then(|b| b.prison.as_ref()).is_some_and(|p| matches!(p.end, Some(PrisonEnd::Freed | PrisonEnd::Moved))),
        _ => hit.is_some_and(|h| !h.alive()),
    }
}

/// Each structure gets its model, once read, and its second state's once it falls and is seen; one destroyed whose
/// ground is gone goes too. A state once reached stays.
#[allow(clippy::too_many_arguments)]
fn draw_structures(
    mut commands: Commands,
    cfg: Res<GameConfig>,
    server: Res<AssetServer>,
    gltfs: Res<Assets<Gltf>>,
    view: Option<Res<FogView>>,
    map: Option<Res<VoxelMap>>,
    battle: Option<Res<Battle>>,
    tanks: Query<&Tank>,
    mut asked: Local<HashMap<&'static str, Handle<Gltf>>>,
    q: Query<(Entity, &HordePiece, Option<&Hittable>, &PropPart, &Transform, Option<&Drawn>)>,
) {
    for (e, &piece, hit, part, tf, drawn) in &q {
        // both states are asked for at once: the second is ready when it is needed
        for down in [false, true] {
            let k = piece.model_key(down);
            if let (false, Some(p)) = (asked.contains_key(k), cfg.tank_model.structures.get(k)) {
                asked.insert(k, server.load(p.clone()));
            }
        }
        let seen = view.as_ref().is_none_or(|v| v.at(tf.translation.xz()) == SEEN);
        let dead = hit.is_some_and(|h| !h.alive());
        if dead && seen && map.as_ref().is_some_and(|m| !anchor_stands(m, part.anchor)) {
            commands.entity(e).despawn();
            continue;
        }
        let down = drawn.is_some_and(|d| d.down) || (seen && fallen(piece, hit, battle.as_deref()));
        if drawn.is_some_and(|d| d.down == down) {
            continue;
        }
        let Some(gltf) = asked.get(piece.model_key(down)).filter(|h| server.is_loaded_with_dependencies(*h)).and_then(|h| gltfs.get(h)) else { continue };
        let Some(scene) = gltf.default_scene.clone().or_else(|| gltf.scenes.first().cloned()) else { continue };
        if let Some(d) = drawn {
            commands.entity(d.root).despawn();
        }
        // a mast falls away from the tank, its fallen model's +X turned that way (in the prop's own frame)
        let turn = match (down, piece.0, tanks.iter().next()) {
            (true, PropKind::HordeMast | PropKind::HordeRelay, Some(t)) if t.pos.distance(tf.translation.xz()) > 0.1 => {
                let away = (tf.translation.xz() - t.pos).normalize();
                Quat::from_rotation_y((-away.y).atan2(away.x)) * tf.rotation.inverse()
            }
            _ => Quat::IDENTITY,
        };
        let root = commands.spawn((WorldAssetRoot(scene), Transform::from_rotation(turn), Visibility::default())).id();
        commands.entity(e).add_child(root).insert(Drawn { root, down });
    }
}

/// The Horde's structures on screen.
pub struct HordeStructuresViewPlugin;

impl Plugin for HordeStructuresViewPlugin {
    fn build(&self, app: &mut App) {
        if !app.is_plugin_added::<ObstaclesPlugin>() {
            app.add_plugins(ObstaclesPlugin);
        }
        app.add_systems(Update, draw_structures.after(crate::systems::obstacles::obstacles_destroyed));
    }
}
