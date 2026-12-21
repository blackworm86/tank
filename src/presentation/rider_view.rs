//! The riders the Horde's vehicles carry in plain sight: the bike's biker (design/pipeline-modelli.md 6.1, the
//! coordinator 2026-12-21). His model is a soldier's made by hand (tools/asset-pipeline/modelli/ricette/
//! orda_motociclista.toml) whose clip `guida` was made by hand on the bike's own points (its saddle, its grips, its
//! footpegs, its model's empties RIDE.* in assets/models/orda_moto.glb): put at the vehicle's origin under its drawn root
//! (crate::horde::view::VehBox), the clip sits him astride the saddle with his hands on the grips and his feet on the
//! pegs, and he leans, turns and pitches with the bike. While the vehicle runs he is drawn; a wreck has thrown him.
//! Only the look: the vehicle's rules know no rider (`[tank_model] riders`, by kind).

use std::collections::{HashMap, HashSet};

use bevy::{prelude::*, world_serialization::WorldAssetRoot};

use crate::{config::GameConfig, horde::{Fleet, view::VehBox}};

/// The clip a rider plays, made by hand on his model (tools/asset-pipeline/modelli/clip_mano.py).
pub const RIDE_CLIP: &str = "guida";

/// A rider's model on the vehicle `id` (its [`crate::horde::drive::Drive::id`]).
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub struct Rider(pub u32);

/// A rider whose clip plays.
#[derive(Component)]
pub struct RiderRigged;

/// The riders' models asked for, and each one's graph with its riding clip.
#[derive(Resource, Default)]
pub struct RiderModels {
    pub asked: HashMap<String, Handle<Gltf>>,
    graphs: HashMap<String, (Handle<AnimationGraph>, AnimationNodeIndex)>,
    flat: HashSet<String>,
}

/// The rider's model a vehicle of `kind` carries, if any.
pub fn rider_model<'a>(riders: &'a HashMap<String, String>, kind: &str) -> Option<&'a str> {
    riders.get(kind).map(String::as_str).filter(|p| !p.is_empty())
}

/// Draws the Horde's vehicles' riders.
pub struct RiderViewPlugin;

impl Plugin for RiderViewPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<RiderModels>()
            .add_systems(Update, (mount_riders, rig_riders, show_riders).chain().after(crate::horde::view::sync).run_if(resource_exists::<Fleet>));
    }
}

/// A vehicle drawn whose kind carries a rider, once his model is read: his scene under the vehicle's root, at its
/// origin, his faces drawn flat as the soldiers' are.
#[allow(clippy::too_many_arguments)]
pub fn mount_riders(
    mut commands: Commands,
    cfg: Res<GameConfig>,
    fleet: Res<Fleet>,
    server: Res<AssetServer>,
    mut models: ResMut<RiderModels>,
    gltfs: Res<Assets<Gltf>>,
    gmeshes: Res<Assets<bevy::gltf::GltfMesh>>,
    mut meshes: ResMut<Assets<Mesh>>,
    boxes: Query<(Entity, &VehBox)>,
    riders: Query<&Rider>,
) {
    let mounted: HashSet<u32> = riders.iter().map(|r| r.0).collect();
    for (e, b) in &boxes {
        if mounted.contains(&b.0) {
            continue;
        }
        let Some(kind) = fleet.vehs.iter().find(|v| v.d.id == b.0).and_then(|v| fleet.defs.get(v.kind)) else { continue };
        let Some(path) = rider_model(&cfg.tank_model.riders, &kind.id) else { continue };
        let h = models.asked.entry(path.to_string()).or_insert_with(|| server.load(path.to_string())).clone();
        if !server.is_loaded_with_dependencies(&h) {
            continue;
        }
        let Some(gltf) = gltfs.get(&h) else { continue };
        if models.flat.insert(path.to_string()) {
            for p in gltf.meshes.iter().filter_map(|m| gmeshes.get(m)).flat_map(|m| m.primitives.iter()) {
                if let Some(mut mesh) = meshes.get_mut(&p.mesh) {
                    mesh.duplicate_vertices();
                    mesh.compute_flat_normals();
                }
            }
        }
        let Some(scene) = gltf.default_scene.clone().or_else(|| gltf.scenes.first().cloned()) else { continue };
        let rider = commands.spawn((WorldAssetRoot(scene), Transform::IDENTITY, Visibility::default(), Rider(b.0))).id();
        commands.entity(e).add_child(rider);
    }
}

/// A rider whose scene is in: his riding clip looped on his player, his far bodies hidden (he is drawn near).
#[allow(clippy::too_many_arguments)]
pub fn rig_riders(
    mut commands: Commands,
    cfg: Res<GameConfig>,
    fleet: Res<Fleet>,
    mut models: ResMut<RiderModels>,
    gltfs: Res<Assets<Gltf>>,
    mut graphs: ResMut<Assets<AnimationGraph>>,
    riders: Query<(Entity, &Rider), Without<RiderRigged>>,
    kids: Query<&Children>,
    mut players: Query<&mut AnimationPlayer>,
    names: Query<&Name>,
    mut vis: Query<&mut Visibility>,
) {
    for (e, r) in &riders {
        let Some(player) = kids.iter_descendants(e).find(|d| players.contains(*d)) else { continue };
        let Some(kind) = fleet.vehs.iter().find(|v| v.d.id == r.0).and_then(|v| fleet.defs.get(v.kind)) else { continue };
        let Some(path) = rider_model(&cfg.tank_model.riders, &kind.id) else { continue };
        if !models.graphs.contains_key(path) {
            let Some(clip) = models.asked.get(path).and_then(|h| gltfs.get(h)).and_then(|g| g.named_animations.get(RIDE_CLIP)).cloned() else { continue };
            let (graph, node) = AnimationGraph::from_clip(clip);
            models.graphs.insert(path.to_string(), (graphs.add(graph), node));
        }
        let (graph, node) = models.graphs[path].clone();
        for d in kids.iter_descendants(e) {
            if names.get(d).is_ok_and(|n| n.as_str().starts_with("BODY_LOD"))
                && let Ok(mut v) = vis.get_mut(d)
            {
                *v = Visibility::Hidden;
            }
        }
        commands.entity(player).insert(AnimationGraphHandle(graph));
        if let Ok(mut p) = players.get_mut(player) {
            p.play(node).repeat();
        }
        commands.entity(e).insert(RiderRigged);
    }
}

/// A rider drawn while his vehicle runs; its wreck has thrown him.
pub fn show_riders(fleet: Res<Fleet>, mut riders: Query<(&Rider, &mut Visibility)>) {
    for (r, mut v) in &mut riders {
        let runs = fleet.vehs.iter().any(|x| x.d.id == r.0 && x.hit.alive());
        *v = if runs { Visibility::Inherited } else { Visibility::Hidden };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_kind_with_a_rider_model_carries_one() {
        let riders: HashMap<String, String> = [("bike".to_string(), "models/x.glb".to_string()), ("buggy".to_string(), String::new())].into_iter().collect();
        assert_eq!(rider_model(&riders, "bike"), Some("models/x.glb"));
        assert_eq!(rider_model(&riders, "buggy"), None, "an empty path is none");
        assert_eq!(rider_model(&riders, "truck"), None);
    }
}
