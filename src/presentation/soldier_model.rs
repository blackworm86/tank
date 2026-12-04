//! Visual parity V3b: the soldiers from their Blender models (js/soldiers.js @35266ce, design/soldier-procedure.md).
//! Each role with a model in `[soldier_model] models` is drawn from it instead of the stand-in boxes: the model's
//! scene with its skeleton, the three bodies (BODY, BODY_LOD1, BODY_LOD2) shown one at a time by the camera's distance
//! (`soldier_lod1`, `soldier_lod2`), and its clips played in two layers, the legs and the torso, as soldierLayers plays
//! them: each clip twice in one animation graph, once masked to the legs and once to the torso, cross-faded over
//! `fade_s`. What he plays comes from his state each frame (soldierAnimate): dead, moving (walk, run, or the crouched
//! walk), crouched, aiming after a shot (the torso aims while the legs walk), idle.
//!
//! Not yet: the shot laid over the pose (the additive `fire` clip), the torso turned and tilted toward the target
//! (soldier_twist_rate), the faces drawn flat (three's flatShading), every other frame far away; the radio man, the
//! medic and the other roles without a model in the port.

use std::collections::{HashMap, HashSet};

use bevy::{
    animation::{AnimationTargetId, graph::AnimationNodeIndex},
    gltf::{Gltf, GltfNode},
    prelude::*,
    world_serialization::WorldAssetRoot,
};
use serde::Deserialize;

use crate::{
    config::GameConfig,
    presentation::{squad_view::SoldierModel, tank_view::StandIn},
    systems::infantry::Infantry,
};

/// `[soldier_model]` of config/game.toml with the JS's numbers from data/.
#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct SoldierModelCfg {
    /// The model of each role id, under assets/; a role without one keeps its boxes.
    pub models: HashMap<String, String>,
    /// Seconds a clip takes to fade into the next (js/soldiers.js soldierLayers' 0.22).
    pub fade_s: f32,
    /// Seconds he keeps aiming after a shot (the target held 1.5 s, iteration 170).
    pub aim_hold_s: f32,
    /// Ground speed (m/s) above which he counts as moving.
    pub moving_mps: f32,
    /// Metres from the camera past which the LOD1 body, then the LOD2 body, is shown (data/ world.soldier_lod1, 2).
    pub lod1_m: f32,
    pub lod2_m: f32,
    /// The figure's scale (data/ world.model_man_scale) and the size it is drawn at to read at the game's camera
    /// (data/ world.fig_scale).
    pub man_scale: f32,
    pub fig_scale: f32,
}

/// The torso's bones: the upper layer (js/soldiers.js SOLDIER_UPPER, with the glTF's dotted names).
pub const UPPER: [&str; 10] = ["spine", "chest", "neck", "head", "upperarm.L", "upperarm.R", "forearm.L", "forearm.R", "hand.L", "hand.R"];
/// The animation graph's mask groups: the legs and the rest, the torso.
const LOWER_GROUP: u32 = 0;
const UPPER_GROUP: u32 = 1;

/// A clip's numbers, the SOLDIER node's `anims` extra (tools/asset-pipeline/soldier.py).
#[derive(Deserialize, Clone, Copy, Debug, Default, PartialEq)]
pub struct ClipMeta {
    /// Whether it loops (a gait, a stance) or plays once (a death, a hit).
    #[serde(rename = "loop", default)]
    pub looping: bool,
    /// The ground speed it was made for (m/s); 0 for a stance.
    #[serde(default)]
    pub speed: f32,
}

/// What a soldier is doing, for his clips.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pose {
    pub alive: bool,
    /// Ground speed, m/s.
    pub speed: f32,
    pub crouch: bool,
    /// He shot a moment ago and still aims.
    pub aiming: bool,
    /// Which of the two deaths he dies (js: by his id).
    pub death: u8,
}

/// The clips for the legs and for the torso (js/soldiers.js soldierAnimate): dead, the death on both; moving, the
/// crouched walk when low, else run past the middle of walk and run, else walk, the torso aiming if he aims; still,
/// crouched (kneeling aimed if he aims and the model has it) or standing (aim or idle).
pub fn pick_clips(p: &Pose, meta: &HashMap<String, ClipMeta>, moving_mps: f32) -> (&'static str, &'static str) {
    if !p.alive {
        let d = if p.death % 2 == 0 { "death_1" } else { "death_2" };
        return (d, d);
    }
    let speed = |n: &str, or: f32| meta.get(n).map_or(or, |m| if m.speed > 0.0 { m.speed } else { or });
    if p.speed > moving_mps {
        let lo = if p.crouch {
            "crouch_walk"
        } else if p.speed > (speed("walk", 1.25) + speed("run", 3.4)) / 2.0 {
            "run"
        } else {
            "walk"
        };
        return (lo, if p.aiming && !p.crouch { "aim" } else { lo });
    }
    if p.crouch {
        let c = if p.aiming && meta.contains_key("crouch_aim") { "crouch_aim" } else { "crouch" };
        return (c, c);
    }
    let s = if p.aiming { "aim" } else { "idle" };
    (s, s)
}

/// Which body to show at `dist` metres from the camera: 0 close in, 1 past `lod1`, 2 past `lod2`.
pub fn lod_for(dist: f32, lod1: f32, lod2: f32) -> usize {
    if dist > lod2 {
        2
    } else if dist > lod1 {
        1
    } else {
        0
    }
}

/// A model's animation graph: each clip as a legs node and a torso node.
pub struct Kit {
    pub graph: Handle<AnimationGraph>,
    pub nodes: HashMap<String, (AnimationNodeIndex, AnimationNodeIndex)>,
    pub meta: HashMap<String, ClipMeta>,
}

/// The soldier models asked for and their graphs, by asset path.
#[derive(Resource, Default)]
pub struct SoldierModels {
    pub asked: HashMap<String, Handle<Gltf>>,
    pub kits: HashMap<String, Kit>,
}

/// A soldier drawn from a model: the path, the model's scene under him.
#[derive(Component)]
pub struct SoldierFitted {
    pub path: String,
}

/// A fitted soldier's animation once his scene is in: the player, the three bodies, the clips playing and their
/// weights, his last shot.
#[derive(Component)]
pub struct SoldierRig {
    pub player: Entity,
    pub bodies: [Option<Entity>; 3],
    pub lod: usize,
    pub lo: &'static str,
    pub up: &'static str,
    /// Each node's weight now, fading toward 1 for the clips playing and 0 for the others.
    pub weights: HashMap<AnimationNodeIndex, f32>,
    pub cool: f32,
    pub shot_t: f32,
}

/// Reads the soldiers' models and animates them.
pub struct SoldierModelPlugin;

impl Plugin for SoldierModelPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<SoldierModels>().add_systems(
            Update,
            (load_soldier_models, fit_soldier_models, rig_soldiers, animate_soldiers)
                .chain()
                .after(super::squad_view::draw_soldiers)
                .run_if(resource_exists::<Infantry>),
        );
    }
}

/// Asks for every role's model.
pub fn load_soldier_models(cfg: Res<GameConfig>, server: Res<AssetServer>, mut models: ResMut<SoldierModels>) {
    for path in cfg.soldier_model.models.values() {
        if !models.asked.contains_key(path) {
            models.asked.insert(path.clone(), server.load(path.clone()));
        }
    }
}

/// A soldier whose role has a model, once it is loaded: the boxes go and the model's scene goes under him.
#[allow(clippy::too_many_arguments)]
pub fn fit_soldier_models(
    mut commands: Commands,
    cfg: Res<GameConfig>,
    inf: Res<Infantry>,
    server: Res<AssetServer>,
    models: Res<SoldierModels>,
    gltfs: Res<Assets<Gltf>>,
    men: Query<(Entity, &SoldierModel, &Children), Without<SoldierFitted>>,
    stand_ins: Query<(), With<StandIn>>,
) {
    let c = &cfg.soldier_model;
    for (e, key, children) in &men {
        let Some(role) = inf.squads.get(key.0).and_then(|s| s.soldiers.get(key.1)).and_then(|m| cfg.role.get(m.role)) else { continue };
        let Some(path) = c.models.get(&role.id) else { continue };
        let Some(h) = models.asked.get(path) else { continue };
        if !server.is_loaded_with_dependencies(h) {
            continue;
        }
        let Some(scene) = gltfs.get(h).and_then(|g| g.default_scene.clone().or_else(|| g.scenes.first().cloned())) else { continue };
        for child in children.iter().filter(|ch| stand_ins.contains(*ch)) {
            commands.entity(child).despawn();
        }
        let s = c.man_scale * c.fig_scale;
        let fig = commands.spawn((WorldAssetRoot(scene), Transform::from_scale(Vec3::splat(s)), Visibility::default())).id();
        commands.entity(e).add_child(fig).insert(SoldierFitted { path: path.clone() });
    }
}

/// A fitted soldier whose scene is in: his model's graph (made from the first one's bones), the player bound to it,
/// the far bodies hidden.
#[allow(clippy::too_many_arguments)]
pub fn rig_soldiers(
    mut commands: Commands,
    mut models: ResMut<SoldierModels>,
    gltfs: Res<Assets<Gltf>>,
    gnodes: Res<Assets<GltfNode>>,
    mut graphs: ResMut<Assets<AnimationGraph>>,
    men: Query<(Entity, &SoldierFitted), Without<SoldierRig>>,
    kids: Query<&Children>,
    players: Query<(), With<AnimationPlayer>>,
    bones: Query<(&Name, Option<&AnimationTargetId>)>,
    mut vis: Query<&mut Visibility>,
) {
    for (e, fitted) in &men {
        let Some(player) = kids.iter_descendants(e).find(|d| players.contains(*d)) else { continue };
        let named: Vec<(Entity, String, Option<AnimationTargetId>)> =
            kids.iter_descendants(e).filter_map(|d| bones.get(d).ok().map(|(n, t)| (d, n.as_str().to_string(), t.copied()))).collect();
        if !models.kits.contains_key(&fitted.path) {
            let Some(gltf) = models.asked.get(&fitted.path).and_then(|h| gltfs.get(h)) else { continue };
            let kit = make_kit(gltf, &gnodes, &named, &mut graphs);
            models.kits.insert(fitted.path.clone(), kit);
        }
        let Some(kit) = models.kits.get(&fitted.path) else { continue };
        let body = |n: &str| named.iter().find(|(_, name, _)| name == n).map(|(d, _, _)| *d);
        let bodies = [body("BODY"), body("BODY_LOD1"), body("BODY_LOD2")];
        for (i, b) in bodies.iter().enumerate() {
            if let Some(b) = b
                && let Ok(mut v) = vis.get_mut(*b)
            {
                *v = if i == 0 { Visibility::Inherited } else { Visibility::Hidden };
            }
        }
        commands.entity(player).insert(AnimationGraphHandle(kit.graph.clone()));
        commands.entity(e).insert(SoldierRig { player, bodies, lod: 0, lo: "", up: "", weights: HashMap::new(), cool: 0.0, shot_t: f32::NEG_INFINITY });
    }
}

/// The graph of a model: its bones in two mask groups (the torso's `UPPER`, the legs and the rest), each clip added
/// twice, once for the legs (the torso masked out) and once for the torso.
fn make_kit(gltf: &Gltf, gnodes: &Assets<GltfNode>, named: &[(Entity, String, Option<AnimationTargetId>)], graphs: &mut Assets<AnimationGraph>) -> Kit {
    let mut graph = AnimationGraph::new();
    let upper: HashSet<&str> = UPPER.into_iter().collect();
    for (_, name, target) in named {
        if let Some(t) = target {
            graph.add_target_to_mask_group(*t, if upper.contains(name.as_str()) { UPPER_GROUP } else { LOWER_GROUP });
        }
    }
    let root = graph.root;
    let mut nodes = HashMap::new();
    for (name, clip) in &gltf.named_animations {
        let lo = graph.add_clip_with_mask(clip.clone(), 1 << UPPER_GROUP, 1.0, root);
        let up = graph.add_clip_with_mask(clip.clone(), 1 << LOWER_GROUP, 1.0, root);
        nodes.insert(name.to_string(), (lo, up));
    }
    let meta = gltf
        .named_nodes
        .get("SOLDIER")
        .and_then(|h| gnodes.get(h))
        .and_then(|n| n.extras.as_ref())
        .and_then(|e| serde_json::from_str::<serde_json::Value>(&e.value).ok())
        .and_then(|v| match &v["anims"] {
            serde_json::Value::String(s) => serde_json::from_str(s).ok(),
            other => serde_json::from_value(other.clone()).ok(),
        })
        .unwrap_or_default();
    Kit { graph: graphs.add(graph), nodes, meta }
}

/// Each frame, each rigged soldier: his body by the camera's distance, his clips from his state, faded in and out.
#[allow(clippy::too_many_arguments)]
pub fn animate_soldiers(
    cfg: Res<GameConfig>,
    inf: Res<Infantry>,
    time: Res<Time>,
    fixed: Res<Time<Fixed>>,
    models: Res<SoldierModels>,
    cams: Query<&GlobalTransform, With<Camera3d>>,
    mut men: Query<(&SoldierModel, &SoldierFitted, &mut SoldierRig, &GlobalTransform)>,
    mut players: Query<&mut AnimationPlayer>,
    mut vis: Query<&mut Visibility, Without<SoldierModel>>,
) {
    let c = &cfg.soldier_model;
    let cam = cams.iter().next().map(|g| g.translation());
    let dt = time.delta_secs();
    let now = time.elapsed_secs();
    let step = fixed.timestep().as_secs_f32().max(1e-4);
    for (key, fitted, mut rig, at) in &mut men {
        let Some(m) = inf.squads.get(key.0).and_then(|s| s.soldiers.get(key.1)) else { continue };
        let Some(kit) = models.kits.get(&fitted.path) else { continue };
        if let Some(cam) = cam {
            let lod = lod_for(cam.distance(at.translation()), c.lod1_m, c.lod2_m);
            if lod != rig.lod && rig.bodies[lod].is_some() {
                for (i, b) in rig.bodies.iter().enumerate() {
                    if let Some(b) = b
                        && let Ok(mut v) = vis.get_mut(*b)
                    {
                        *v = if i == lod { Visibility::Inherited } else { Visibility::Hidden };
                    }
                }
                rig.lod = lod;
            }
        }
        if m.cool > rig.cool + 0.05 {
            rig.shot_t = now;
        }
        rig.cool = m.cool;
        let pose = Pose {
            alive: m.alive(),
            speed: m.pos.distance(m.prev) / step,
            crouch: m.crouch,
            aiming: now - rig.shot_t < c.aim_hold_s,
            death: (key.0 * 7 + key.1) as u8,
        };
        let (lo, up) = pick_clips(&pose, &kit.meta, c.moving_mps);
        let Ok(mut player) = players.get_mut(rig.player) else { continue };
        let want: Vec<AnimationNodeIndex> = [kit.nodes.get(lo).map(|n| n.0), kit.nodes.get(up).map(|n| n.1)].into_iter().flatten().collect();
        // A clip starting: from its beginning, looping or held at its end; on the torso the same clip as the legs
        // runs in step with them.
        for (layer, name) in [(0, lo), (1, up)] {
            let changed = if layer == 0 { rig.lo != name } else { rig.up != name };
            let Some(&(nl, nu)) = kit.nodes.get(name) else { continue };
            let node = if layer == 0 { nl } else { nu };
            if changed {
                let looping = kit.meta.get(name).is_some_and(|m| m.looping);
                let synced = (layer == 1 && rig.lo == name).then(|| player.animation(nl).map(|a| a.seek_time())).flatten();
                let a = player.play(node);
                a.replay();
                if looping {
                    a.repeat();
                }
                if let Some(t) = synced {
                    a.seek_to(t);
                }
                rig.weights.entry(node).or_insert(0.0);
                if layer == 0 {
                    rig.lo = name;
                } else {
                    rig.up = name;
                }
            }
        }
        // The legs' pace from his ground speed (a gait made for walk m/s played faster when he goes faster).
        if let Some(&(nl, _)) = kit.nodes.get(lo)
            && let Some(a) = player.animation_mut(nl)
        {
            let made = kit.meta.get(lo).map_or(0.0, |m| m.speed);
            a.set_speed(if pose.alive && pose.speed > c.moving_mps && made > 0.0 { (pose.speed / made).clamp(0.5, 2.5) } else { 1.0 });
        }
        let k = if c.fade_s > 0.0 { dt / c.fade_s } else { 1.0 };
        let mut gone = Vec::new();
        for (node, w) in rig.weights.iter_mut() {
            let target = if want.contains(node) { 1.0 } else { 0.0 };
            *w = if target > *w { (*w + k).min(1.0) } else { (*w - k).max(0.0) };
            if let Some(a) = player.animation_mut(*node) {
                a.set_weight(*w);
            }
            if *w <= 0.0 && target == 0.0 {
                gone.push(*node);
            }
        }
        for node in gone {
            player.stop(node);
            rig.weights.remove(&node);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn meta() -> HashMap<String, ClipMeta> {
        [("walk", 1.255, true), ("run", 3.45, true), ("crouch_walk", 3.0, true), ("idle", 0.0, true), ("crouch", 0.0, true), ("crouch_aim", 0.0, true), ("aim", 0.0, true)]
            .into_iter()
            .map(|(n, speed, looping)| (n.to_string(), ClipMeta { looping, speed }))
            .collect()
    }

    #[test]
    fn a_man_walks_runs_or_creeps_by_his_speed_and_aims_with_his_torso_on_the_move() {
        let m = meta();
        let go = |speed, crouch, aiming| pick_clips(&Pose { alive: true, speed, crouch, aiming, death: 0 }, &m, 0.2);
        assert_eq!(go(1.3, false, false), ("walk", "walk"));
        assert_eq!(go(3.0, false, false), ("run", "run"), "past the middle of walk (1.255) and run (3.45)");
        assert_eq!(go(3.0, true, false), ("crouch_walk", "crouch_walk"));
        assert_eq!(go(1.3, false, true), ("walk", "aim"), "the torso aims while the legs walk");
    }

    #[test]
    fn a_man_standing_still_idles_aims_or_kneels_and_a_dead_one_dies() {
        let m = meta();
        let still = |crouch, aiming| pick_clips(&Pose { alive: true, speed: 0.0, crouch, aiming, death: 0 }, &m, 0.2);
        assert_eq!(still(false, false), ("idle", "idle"));
        assert_eq!(still(false, true), ("aim", "aim"));
        assert_eq!(still(true, false), ("crouch", "crouch"));
        assert_eq!(still(true, true), ("crouch_aim", "crouch_aim"));
        let dead = |death| pick_clips(&Pose { alive: false, speed: 2.0, crouch: false, aiming: true, death }, &m, 0.2);
        assert_eq!(dead(0), ("death_1", "death_1"));
        assert_eq!(dead(1), ("death_2", "death_2"));
    }

    #[test]
    fn the_far_bodies_take_over_past_their_distances() {
        assert_eq!(lod_for(30.0, 55.0, 115.0), 0);
        assert_eq!(lod_for(60.0, 55.0, 115.0), 1);
        assert_eq!(lod_for(200.0, 55.0, 115.0), 2);
    }
}
