//! Visual parity V3b: the soldiers from their Blender models (js/soldiers.js @35266ce, design/soldier-procedure.md).
//! Each role with a model in `[soldier_model] models` is drawn from it instead of the stand-in boxes: the model's
//! scene with its skeleton, the three bodies (BODY, BODY_LOD1, BODY_LOD2) shown one at a time by the camera's distance
//! (`soldier_lod1`, `soldier_lod2`), and its clips played in two layers, the legs and the torso, as soldierLayers plays
//! them: each clip twice in one animation graph, once masked to the legs and once to the torso, cross-faded over
//! `fade_s`. What he plays comes from his state each frame (soldierAnimate): dead, moving (walk, run, or the crouched
//! walk), crouched, aiming after a shot (the torso aims while the legs walk), idle. The torso turns and tilts toward
//! where his shot went (the tracer that starts at him), eased at `soldier_twist_rate`; standing aimed, each shot plays
//! the `fire` clip on the torso; the faces are drawn flat, as three's flatShading draws them.
//!
//! A difference from the JS: the shot is the `fire` clip played on the torso, not laid additively over the aim (the
//! clip is the aim with the kick, so it looks the same standing; kneeling, no kick). Not yet: every other frame far
//! away; the radio man, the medic and the other roles without a model in the port.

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
    /// Radians a second the torso turns and tilts toward its target (data/ world.soldier_twist_rate), which way the
    /// chest tilts up (world.soldier_tilt_sign), how much of the legs' pelvis lean the chest takes back
    /// (world.soldier_tilt_lean).
    pub twist_rate: f32,
    pub tilt_sign: f32,
    pub tilt_lean: f32,
    /// A tracer starting this close (m, on the ground) to a man is his shot: its end is his target.
    pub tracer_match_m: f32,
}

// js/soldiers.js soldierAnimate's own numbers.
/// The most the torso turns from the legs (rad); on the move it aims only within `AIM_MOVE_MAX`.
const TWIST_MAX: f32 = 1.75;
const AIM_MOVE_MAX: f32 = 1.5;
/// The most the chest tilts up or down toward the target (rad).
const TILT_MAX: f32 = 0.6;
/// The share of the turn the spine takes; the chest takes the rest.
const SPINE_SHARE: f32 = 0.4;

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
    /// How far the clip turns and pitches the hips (degrees): the torso's turn to the target makes up for it.
    #[serde(default)]
    pub hips_yaw: f32,
    #[serde(default)]
    pub hips_pitch: f32,
    /// Its length: frames at fps.
    #[serde(default)]
    pub frames: f32,
    #[serde(default)]
    pub fps: f32,
}

impl ClipMeta {
    /// The clip's length in seconds (0 when the model does not say).
    pub fn seconds(&self) -> f32 {
        if self.fps > 0.0 { self.frames / self.fps } else { 0.0 }
    }
}

/// The torso's turn and tilt toward a target (js/soldiers.js soldierAnimate): the turn from his heading to the target,
/// the legs' clip's hips turn made up against the torso's (`hips_yaw`), within ±`TWIST_MAX`; the tilt to the target's
/// height from the muzzle, within ±`TILT_MAX`, plus the pelvis lean of the legs' clip taken back (`lean` of it).
pub fn torso_aim(heading: f32, from: Vec3, to: Vec3, lo: &ClipMeta, up: &ClipMeta, lean: f32) -> (f32, f32) {
    let d = Vec2::new(to.x - from.x, to.z - from.z);
    let bearing = d.x.atan2(d.y);
    let tw = (crate::systems::tank::ang_diff(heading, bearing) + (up.hips_yaw - lo.hips_yaw).to_radians()).clamp(-TWIST_MAX, TWIST_MAX);
    let el = (to.y - from.y).atan2(d.length().max(1.0)).clamp(-TILT_MAX, TILT_MAX) + (lo.hips_pitch - up.hips_pitch).to_radians() * lean;
    (tw, el)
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
    /// The models whose faces are already drawn flat.
    pub flat: HashSet<String>,
}

/// The root of a soldier's model scene, scaled `man_scale * fig_scale` (and larger when the settings pick the large
/// figures, aids.rs `size_figures`).
#[derive(Component)]
pub struct FigRoot;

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
    /// The hips (read: the frame the torso's turn is laid in), the spine's and the chest's bones, turned toward the
    /// target on top of the clip.
    pub hips: Option<Entity>,
    pub spine: Option<Entity>,
    pub chest: Option<Entity>,
    /// Where his last shot went (a tracer from him), and when.
    pub target: Option<(Vec3, Vec3)>,
    /// The torso's turn and tilt now, eased toward what is wanted.
    pub tw: f32,
    pub el: f32,
    /// The turn put on the spine and the chest last frame, taken off before the clip writes them again.
    pub applied: [Quat; 2],
    /// Until when the torso plays his shot.
    pub fire_until: f32,
}

/// Reads the soldiers' models and animates them.
pub struct SoldierModelPlugin;

impl Plugin for SoldierModelPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<SoldierModels>()
            .add_systems(
                Update,
                (load_soldier_models, fit_soldier_models, rig_soldiers, animate_soldiers)
                    .chain()
                    .after(super::squad_view::draw_soldiers)
                    .run_if(resource_exists::<Infantry>),
            )
            .add_systems(
                PostUpdate,
                (
                    unwind_twist.before(bevy::app::AnimationSystems),
                    apply_twist.after(bevy::app::AnimationSystems).before(bevy::transform::TransformSystems::Propagate),
                ),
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
    mut models: ResMut<SoldierModels>,
    gltfs: Res<Assets<Gltf>>,
    gmeshes: Res<Assets<bevy::gltf::GltfMesh>>,
    mut meshes: ResMut<Assets<Mesh>>,
    men: Query<(Entity, &SoldierModel, &Children), Without<SoldierFitted>>,
    stand_ins: Query<(), With<StandIn>>,
) {
    let c = &cfg.soldier_model;
    for (e, key, children) in &men {
        let Some(role) = inf.squads.get(key.0).and_then(|s| s.soldiers.get(key.1)).and_then(|m| cfg.role.get(m.role)) else { continue };
        let Some(path) = c.models.get(&role.id) else { continue };
        let Some(h) = models.asked.get(path).cloned() else { continue };
        if !server.is_loaded_with_dependencies(&h) {
            continue;
        }
        let Some(gltf) = gltfs.get(&h) else { continue };
        // Once a model: its faces drawn flat, each with its own normal, as three's flatShading draws them.
        if models.flat.insert(path.clone()) {
            for p in gltf.meshes.iter().filter_map(|m| gmeshes.get(m)).flat_map(|m| m.primitives.iter()) {
                if let Some(mut mesh) = meshes.get_mut(&p.mesh) {
                    mesh.duplicate_vertices();
                    mesh.compute_flat_normals();
                }
            }
        }
        let Some(scene) = gltf.default_scene.clone().or_else(|| gltf.scenes.first().cloned()) else { continue };
        for child in children.iter().filter(|ch| stand_ins.contains(*ch)) {
            commands.entity(child).despawn();
        }
        let s = c.man_scale * c.fig_scale;
        let fig = commands.spawn((WorldAssetRoot(scene), Transform::from_scale(Vec3::splat(s)), Visibility::default(), FigRoot)).id();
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
        commands.entity(e).insert(SoldierRig {
            player,
            bodies,
            lod: 0,
            lo: "",
            up: "",
            weights: HashMap::new(),
            cool: 0.0,
            shot_t: f32::NEG_INFINITY,
            hips: body("hips"),
            spine: body("spine"),
            chest: body("chest"),
            target: None,
            tw: 0.0,
            el: 0.0,
            applied: [Quat::IDENTITY; 2],
            fire_until: f32::NEG_INFINITY,
        });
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
    battle: Option<Res<crate::systems::combat::Battle>>,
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
        let shot = m.cool > rig.cool + 0.05;
        if shot {
            rig.shot_t = now;
        }
        rig.cool = m.cool;
        // His shot's tracer, a new one starting at him: where it ends is his target.
        if let Some(b) = battle.as_deref() {
            for t in b.tracers.iter().filter(|t| t.age < step * 1.5) {
                if Vec2::new(t.from.x - m.pos.x, t.from.z - m.pos.y).length() < c.tracer_match_m {
                    rig.target = Some((t.from, t.to));
                }
            }
        }
        let pose = Pose {
            alive: m.alive(),
            // a rider goes where his vehicle goes: he sits, he does not walk (phase 6, slice 4)
            speed: if m.afoot() { m.pos.distance(m.prev) / step } else { 0.0 },
            crouch: m.crouch,
            aiming: now - rig.shot_t < c.aim_hold_s,
            death: (key.0 * 7 + key.1) as u8,
        };
        let (lo, mut up) = pick_clips(&pose, &kit.meta, c.moving_mps);
        // The torso toward the target: on the move only within AIM_MOVE_MAX, else he does not aim at all rather than
        // whip the torso round (js/soldiers.js soldierAnimate).
        let meta_of = |n: &str| kit.meta.get(n).copied().unwrap_or_default();
        let (mut tw, mut el) = (0.0, 0.0);
        if pose.alive
            && (up == "aim" || up == "crouch_aim")
            && let Some((from, to)) = rig.target
        {
            let (t, e) = torso_aim(m.heading, from, to, &meta_of(lo), &meta_of(up), c.tilt_lean);
            if pose.speed > c.moving_mps && lo != up && t.abs() >= AIM_MOVE_MAX {
                up = lo;
            } else {
                (tw, el) = (t, e);
            }
        }
        // The shot: standing aimed, the torso plays the clip of a shot once (the JS lays it over the pose, additive).
        if shot && up == "aim" && kit.nodes.contains_key("fire") {
            rig.fire_until = now + meta_of("fire").seconds();
        }
        if up == "aim" && now < rig.fire_until {
            up = "fire";
        }
        let k = c.twist_rate * dt;
        rig.tw += (tw - rig.tw).clamp(-k, k);
        rig.el += (el - rig.el).clamp(-k, k);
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

/// Before the clips write the bones: the turn put on the torso last frame taken off, so a bone the clip leaves alone
/// does not turn further each frame (js/soldiers.js keeps the clean pose, q0, for the same reason).
pub fn unwind_twist(mut rigs: Query<&mut SoldierRig>, mut bones: Query<&mut Transform, Without<SoldierRig>>) {
    for mut rig in &mut rigs {
        for (i, b) in [rig.spine, rig.chest].into_iter().enumerate() {
            if let Some(b) = b
                && let Ok(mut t) = bones.get_mut(b)
            {
                t.rotation = rig.applied[i].inverse() * t.rotation;
            }
        }
        rig.applied = [Quat::IDENTITY; 2];
    }
}

/// The turns put on the spine and the chest (each laid before its bone's own rotation, `local = d * local`) so that,
/// in the model's frame (y up, facing +z), the spine turns `tw * SPINE_SHARE` round the vertical and the chest, with
/// the arms and the gun on it, turns `tw` round the vertical and tilts `el` up (director 2026-12-19: the gun on the
/// line of the shot). In the bones' own frames, as the JS did, a torso leaning into the aim turned the barrel on a cone:
/// a target to the side lifted it by up to 28 degrees. `rh`, `rs`: the hips' and the spine's rotations from the clip.
pub fn twist_deltas(rh: Quat, rs: Quat, tw: f32, el: f32, tilt_sign: f32) -> [Quat; 2] {
    let qs = Quat::from_rotation_y(tw * SPINE_SHARE);
    let qt = Quat::from_rotation_y(tw) * Quat::from_rotation_x(-el * tilt_sign);
    let rhs = rh * rs;
    [rh.inverse() * qs * rh, rhs.inverse() * qs.inverse() * qt * rhs]
}

/// After the clips: the torso turned toward the target, the spine a share of the turn and the chest the rest, the
/// chest tilted to the target's height (js/soldiers.js soldierAnimate), in the model's frame (`twist_deltas`).
pub fn apply_twist(cfg: Res<GameConfig>, mut rigs: Query<&mut SoldierRig>, mut bones: Query<&mut Transform, Without<SoldierRig>>) {
    for mut rig in &mut rigs {
        if rig.tw == 0.0 && rig.el == 0.0 {
            continue;
        }
        let rot = |b: Option<Entity>| b.and_then(|b| bones.get(b).ok()).map(|t| t.rotation).unwrap_or(Quat::IDENTITY);
        let q = twist_deltas(rot(rig.hips), rot(rig.spine), rig.tw, rig.el, cfg.soldier_model.tilt_sign);
        for (i, b) in [rig.spine, rig.chest].into_iter().enumerate() {
            if let Some(b) = b
                && let Ok(mut t) = bones.get_mut(b)
            {
                t.rotation = q[i] * t.rotation;
                rig.applied[i] = q[i];
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn meta() -> HashMap<String, ClipMeta> {
        [("walk", 1.255, true), ("run", 3.45, true), ("crouch_walk", 3.0, true), ("idle", 0.0, true), ("crouch", 0.0, true), ("crouch_aim", 0.0, true), ("aim", 0.0, true)]
            .into_iter()
            .map(|(n, speed, looping)| (n.to_string(), ClipMeta { looping, speed, ..ClipMeta::default() }))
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
    fn the_gun_on_the_chest_points_down_the_line_of_the_shot_however_the_torso_leans() {
        // A torso leaning into the aim (the hips pitched 32 degrees, the spine turned a little) and a gun level and
        // straight ahead in the clip: turned 80 degrees to his left and tilted 20 up, the barrel points exactly there.
        let (rh, rs, rc) = (Quat::from_rotation_x(-32f32.to_radians()) * Quat::from_rotation_y(0.05), Quat::from_rotation_x(0.1), Quat::from_rotation_x(0.12));
        let barrel_in_chest = (rh * rs * rc).inverse() * Vec3::Z;
        let (tw, el) = (80f32.to_radians(), 20f32.to_radians());
        let [ds, dc] = twist_deltas(rh, rs, tw, el, 1.0);
        let b = rh * (ds * rs) * (dc * rc) * barrel_in_chest;
        let want = Vec3::new(tw.sin() * el.cos(), el.sin(), tw.cos() * el.cos());
        assert!(b.angle_between(want).to_degrees() < 0.1, "barrel {b:?}, wanted {want:?}");
        // and taken off again (unwind_twist), the clip's own pose comes back
        assert!((ds.inverse() * (ds * rs)).angle_between(rs) < 1e-3 && (dc.inverse() * (dc * rc)).angle_between(rc) < 1e-3);
    }

    #[test]
    fn the_torso_turns_to_a_target_beside_him_within_its_reach_and_tilts_to_its_height() {
        let (still, aim) = (ClipMeta::default(), ClipMeta::default());
        // Facing +z (heading 0), a target 10 m to his +x side and 10 m ahead: 45 degrees round, level.
        let (tw, el) = torso_aim(0.0, Vec3::new(0.0, 1.5, 0.0), Vec3::new(10.0, 1.5, 10.0), &still, &aim, 1.0);
        assert!((tw - std::f32::consts::FRAC_PI_4).abs() < 1e-4 && el.abs() < 1e-4, "{tw} {el}");
        // Right behind him: the torso stops at its reach.
        let (tw, _) = torso_aim(0.0, Vec3::ZERO, Vec3::new(0.1, 0.0, -10.0), &still, &aim, 1.0);
        assert!((tw.abs() - TWIST_MAX).abs() < 1e-4, "{tw}");
        // 10 m up a wall 10 m off: the chest tilts up to its reach (45 degrees asked, 0.6 rad given).
        let (_, el) = torso_aim(0.0, Vec3::ZERO, Vec3::new(0.0, 10.0, 10.0), &still, &aim, 1.0);
        assert!((el - TILT_MAX).abs() < 1e-4, "{el}");
        // The idle clip turns his hips 12 degrees away: the torso makes it up.
        let idle = ClipMeta { hips_yaw: -12.0, ..ClipMeta::default() };
        let (tw, _) = torso_aim(0.0, Vec3::ZERO, Vec3::new(0.0, 0.0, 10.0), &idle, &aim, 1.0);
        assert!((tw - 12f32.to_radians()).abs() < 1e-4, "{tw}");
    }

    #[test]
    fn the_far_bodies_take_over_past_their_distances() {
        assert_eq!(lod_for(30.0, 55.0, 115.0), 0);
        assert_eq!(lod_for(60.0, 55.0, 115.0), 1);
        assert_eq!(lod_for(200.0, 55.0, 115.0), 2);
    }
}
