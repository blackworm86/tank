//! Visual parity V3b: the soldiers from their Blender models (js/soldiers.js @35266ce, design/soldier-procedure.md).
//! Each role with a model in `[soldier_model] models` is drawn from it instead of the stand-in boxes: the model's
//! scene with its skeleton, the three bodies (BODY, BODY_LOD1, BODY_LOD2) shown one at a time by the camera's distance
//! (`soldier_lod1`, `soldier_lod2`), and its clips played in two layers, the legs and the torso, as soldierLayers plays
//! them: each clip twice in one animation graph, once masked to the legs and once to the torso, cross-faded over
//! `fade_s`. What he plays comes from his state each frame (soldierAnimate): dead, moving (walk, run, or the crouched
//! walk), crouched, aiming after a shot (the torso aims while the legs walk), idle. The torso turns and tilts toward
//! where his shot went, eased at `soldier_twist_rate`, and standing his whole figure turns to it too
//! (`body_turn_rate`); the faces are drawn flat, as three's flatShading draws them.
//!
//! His shot (the director, 2026-12-19: «i proiettili non partono dalla loro arma; a volte il proiettile parte dalla
//! schiena, oppure parte prima che l'animazione del soldato dello sparo cominci»): what the battle fired, his round's
//! tracer, his rocket or his bomb, is held ([`HeldShots`]) till he is turned and aimed ([`pose_ready`], at most
//! `shot_hold_s`); then his `fire` clip plays from its start and at its shot frame the round shows out of his weapon's
//! muzzle (`FX.muzzle`, where it is drawn in that frame: [`release_shots`]), a rocket with its back-blast behind his
//! tube. Only the drawing: the rules fired it, and it struck, when they said.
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
    systems::infantry::{Fell, Infantry},
};

/// `[soldier_model]` of config/game.toml with the JS's numbers from data/.
#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct SoldierModelCfg {
    /// The model of each role id, under assets/; a role without one keeps its boxes.
    pub models: HashMap<String, String>,
    /// A local faction's men (design/fazioni.md 5, the F0 stand-ins): our models with these materials, by name, in the
    /// faction's colour times the shade given (the uniform's darker parts darker).
    #[serde(default)]
    pub faction_mats: HashMap<String, f32>,
    /// The Merchants' men, retraced by hand over the director's Meshy models (tools/asset-pipeline/modelli/mano_src/
    /// mercanti_soldati.py), by name: `guardia`, `mitragliere`, `mercante` (unarmed), with our soldiers' clips. Play
    /// draws those that `faction_trades` and `faction_people` name.
    #[serde(default)]
    pub merchants: HashMap<String, String>,
    /// The other factions' men, retopologised by hand over their Meshy models (design/pipeline-modelli.md 6.1), by
    /// faction id (`coloni`, `disertori`, `culto`, `ratti`) then by name, with our soldiers' clips. The viewer shows
    /// them in «Fazioni / <id> / uomini»; play draws those that `faction_trades` and `faction_people` name.
    #[serde(default)]
    pub faction_men: HashMap<String, HashMap<String, String>>,
    /// Which of its own men a faction's fighter is, by faction id then by the role he fights as (`mercanti.mg` =
    /// `mitragliere`): [`SoldierModelCfg::figure`]. A pair that is not here keeps the stand-in in its clothes.
    #[serde(default)]
    pub faction_trades: HashMap<String, HashMap<String, String>>,
    /// Which of its men a faction's person who does not fight is (the merchant, the healer, the reader), by faction id:
    /// the role he stands on may be a fighter's too (the Rats' reader and technicians are both scouts).
    #[serde(default)]
    pub faction_people: HashMap<String, String>,
    /// The covert operative in his optical camouflage, as the player sees him: his model this opaque, 0-1
    /// ([`veil_cloaked`]; design/ratti-nuove-unita.md §2).
    #[serde(default)]
    pub cloak_alpha: f32,
    /// The pale colour his see-through model takes, so his state reads at a glance, pixel filter on or off, at any
    /// quality: his own colours this share of the way to it (`cloak_tint_k`, 0-1), and a glow of it this bright
    /// (`cloak_glow`).
    #[serde(default)]
    pub cloak_tint: String,
    /// See `cloak_tint`.
    #[serde(default)]
    pub cloak_tint_k: f32,
    /// See `cloak_tint`.
    #[serde(default)]
    pub cloak_glow: f32,
    /// The Desert Rats' super specialists in the player's squads (the director, 2026-12-24: «I miei colori»): each of
    /// these materials of their models, by name, in the colour given (`#rrggbb`, sRGB), from our soldiers' own palette;
    /// the steel, the skin and the stock keep theirs ([`paint_players_men`]). The Rats' own keep the model's colours.
    #[serde(default)]
    pub players_wear: HashMap<String, String>,
    /// The pieces of those models the player's version takes apart from the rest of their material: the plasma's
    /// chamber, its light, keeps its colour; the Rats' crescent is left out ([`WearMark`]).
    #[serde(default)]
    pub players_marks: Vec<WearMark>,
    /// The roles whose model is drawn in real metres already (the Desert Rats' super specialists, 2.7 m and 1.79 m,
    /// design/ratti-nuove-unita.md §2): `fig_scale` alone, not `man_scale`, which brings our 1.64 m figures to 1.8 m.
    #[serde(default)]
    pub real_size: Vec<String>,
    /// ... and how tall each of those models stands, metres: the figure the cursor and the player's rounds meet
    /// ([`crate::systems::infantry::Drawn`]).
    #[serde(default)]
    pub real_h_m: HashMap<String, f32>,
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
    /// Radians a second his whole figure turns, standing, toward what he aims at (the torso alone reaches only
    /// `TWIST_MAX`: a target behind him had the shot leave his back, the director 2026-12-19).
    pub body_turn_rate: f32,
    /// The frame of the `fire` clip his round leaves the muzzle in, when the model's clip does not say (`shot`).
    pub shot_frame: f32,
    /// The longest a shot he fired waits, seconds, for his pose (turned, the weapon raised) before it shows anyway.
    pub shot_hold_s: f32,
    /// Radians from the line of the shot within which his figure and his torso count as on it (the pose is ready).
    pub ready_rad: f32,
    /// A rocket's back-blast this far behind his tube's muzzle, figure metres (scaled with him).
    pub tube_back_m: f32,
    /// How a man's death looks (the director, 2026-12-20): a blast that took this share of his integrity tears him
    /// apart (nothing of him left, his blood and dust thrown out); a smaller one leaves him burnt.
    pub blown_share: f32,
    /// Blood thrown out: its colour (0xRRGGBB) and its drops for a man run over (twice for one torn apart).
    pub blood_col: u32,
    /// See `blood_col`.
    pub blood_drops: f32,
    /// A man run over lies flattened to this share of his height.
    pub crush_flat_k: f32,
    /// A man killed by fire, or by a blast that left him whole: his body burnt to this colour (0xRRGGBB) ...
    pub burnt_col: u32,
    /// ... and smoking this long, seconds (a plume, plumes.rs).
    pub smolder_s: f32,
}

/// A piece of a model's material its player's version treats apart ([`SoldierModelCfg::players_marks`]): the triangles
/// of material `mat` in model `model` whose middle lies in the cylinder of radius `r` round the segment `from`-`to`, its
/// ends flat (the model's own metres, as its file has them); `keep`: they keep the model's colour (the light of a weapon), else they are left out
/// (a sign of the Rats').
#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct WearMark {
    pub model: String,
    pub mat: String,
    pub from: [f32; 3],
    pub to: [f32; 3],
    pub r: f32,
    #[serde(default)]
    pub keep: bool,
}

impl WearMark {
    /// Whether a point of the model is in this piece.
    pub fn holds(&self, p: Vec3) -> bool {
        let (a, b) = (Vec3::from(self.from), Vec3::from(self.to));
        let ab = b - a;
        if ab.length_squared() <= 0.0 {
            return false;
        }
        let t = (p - a).dot(ab) / ab.length_squared();
        (0.0..=1.0).contains(&t) && p.distance(a + ab * t) <= self.r
    }
}

/// A mesh's triangles split by `inside` (on the middle of each): the mesh with those inside made empty and the mesh with
/// only them, or `None` when none is inside (or its data is gone to the renderer). An emptied triangle keeps its place
/// with its three corners on one point, so every vertex attribute (the skin's joints and weights too) stays as it was.
pub fn split_tris(mesh: &Mesh, inside: impl Fn(Vec3) -> bool) -> Option<(Mesh, Mesh)> {
    use bevy::mesh::{Indices, VertexAttributeValues};
    let Ok(Some(VertexAttributeValues::Float32x3(pos))) = mesh.try_attribute_option(Mesh::ATTRIBUTE_POSITION) else { return None };
    let idx: Vec<usize> = match mesh.try_indices_option() {
        Ok(Some(i)) => i.iter().collect(),
        Ok(None) => (0..pos.len()).collect(),
        Err(_) => return None,
    };
    let tris: Vec<[usize; 3]> = idx.chunks_exact(3).map(|t| [t[0], t[1], t[2]]).collect();
    let mid = |t: &[usize; 3]| t.iter().map(|&i| Vec3::from(pos[i])).sum::<Vec3>() / 3.0;
    let ins: Vec<bool> = tris.iter().map(|t| inside(mid(t))).collect();
    if !ins.contains(&true) {
        return None;
    }
    let empty = |want: bool| {
        let mut m = mesh.clone();
        if let Ok(Some(i)) = m.try_indices_mut_option() {
            let mut flat: Vec<u32> = i.iter().map(|v| v as u32).collect();
            for (k, &inn) in ins.iter().enumerate() {
                if inn == want {
                    let first = flat[3 * k];
                    flat[3 * k + 1] = first;
                    flat[3 * k + 2] = first;
                }
            }
            *i = Indices::U32(flat);
        } else if let Ok(Some(VertexAttributeValues::Float32x3(p))) = m.try_attribute_mut_option(Mesh::ATTRIBUTE_POSITION) {
            for (t, &inn) in tris.iter().zip(&ins) {
                if inn == want {
                    let c = mid(t).to_array();
                    for &i in t {
                        p[i] = c;
                    }
                }
            }
        }
        m
    };
    Some((empty(true), empty(false)))
}

/// The light of a weapon in the player's version of a Rats' model (the plasma's chamber): its triangles, apart from the
/// rest of their material, in the model's own colour ([`WearMark::keep`]).
#[derive(Component)]
pub struct WeaponLight;

/// The model a man is drawn from: its path under assets/, and whether it is a faction's own, already in its colours
/// (then `tint_faction_men` leaves it alone).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Figure<'a> {
    pub path: &'a str,
    pub own: bool,
}

impl SoldierModelCfg {
    /// The model of a man of `role`: his faction's own when he is of one and the tables name one for him (`person`: one
    /// of its people who do not fight), else the role's, which for a faction is its stand-in; `None` keeps the boxes.
    /// Ours and the Horde's have no faction, so they never look at the tables.
    pub fn figure(&self, faction: Option<&str>, person: bool, role: &str) -> Option<Figure<'_>> {
        faction
            .and_then(|f| {
                let name = if person { self.faction_people.get(f) } else { self.faction_trades.get(f)?.get(role) }?;
                self.own_man(f, name)
            })
            .map(|path| Figure { path, own: true })
            .or_else(|| self.models.get(role).map(|path| Figure { path, own: false }))
    }

    /// The model of faction `f`'s man called `name`.
    pub fn own_man(&self, f: &str, name: &str) -> Option<&str> {
        let men = if f == crate::campaign::caravan::MERCHANTS { &self.merchants } else { self.faction_men.get(f)? };
        men.get(name).map(String::as_str)
    }

    /// Every faction's man play may draw, by the two tables: (faction, name).
    pub fn linked_men(&self) -> impl Iterator<Item = (&str, &str)> {
        self.faction_trades
            .iter()
            .flat_map(|(f, m)| m.values().map(move |n| (f.as_str(), n.as_str())))
            .chain(self.faction_people.iter().map(|(f, n)| (f.as_str(), n.as_str())))
    }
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
    /// The hips' mean rotation in the clip (x, y, z, w), which the clip's torso was made on; `None` in a model that
    /// does not say. With it the torso over other legs is set level exactly ([`level_turn`]).
    #[serde(default)]
    pub hips: Option<[f32; 4]>,
    /// Its length: frames at fps.
    #[serde(default)]
    pub frames: f32,
    #[serde(default)]
    pub fps: f32,
    /// The frame the round leaves the muzzle in (the `fire` clip; 0: the model does not say).
    #[serde(default)]
    pub shot: f32,
}

impl ClipMeta {
    /// The clip's length in seconds (0 when the model does not say).
    pub fn seconds(&self) -> f32 {
        if self.fps > 0.0 { self.frames / self.fps } else { 0.0 }
    }

    /// Seconds from the clip's start to the frame its round leaves the muzzle: its own `shot` frame, else
    /// `default_frame`, at its fps (24 when it does not say).
    pub fn shot_s(&self, default_frame: f32) -> f32 {
        let f = if self.shot > 0.0 { self.shot } else { default_frame };
        f / if self.fps > 0.0 { self.fps } else { 24.0 }
    }
}

/// How far his whole figure turns from his heading toward a target at `to` (his torso does the rest): the turn from
/// his heading to its bearing, radians.
pub fn body_turn(heading: f32, from: Vec3, to: Vec3) -> f32 {
    let d = to.xz() - from.xz();
    if d.length_squared() < 1e-6 { 0.0 } else { crate::systems::tank::ang_diff(heading, d.x.atan2(d.y)) }
}

/// Whether his pose is ready for the shot (the director, 2026-12-19: «prima il soldato si gira verso il bersaglio e
/// va in posa di mira, poi spara»): his figure and his torso within `ready_rad` of where they turn to, the aiming
/// clip faded in past `AIM_IN`.
pub fn pose_ready(face: f32, face_want: f32, tw: f32, tw_want: f32, aim_weight: f32, ready_rad: f32) -> bool {
    crate::systems::tank::ang_diff(face, face_want).abs() <= ready_rad && (tw - tw_want).abs() <= ready_rad && aim_weight >= AIM_IN
}

/// The aiming clip's weight from which his weapon counts as raised.
pub const AIM_IN: f32 = 0.85;
/// What he last fired at counts as along the battle's aim within this (rad): its height is what his chest tilts to.
const ALONG_RAD: f32 = 0.35;
/// The point he looks at along the battle's aim when he has fired at nothing along it, metres off.
const LOOK_M: f32 = 10.0;

/// A shot of a man waiting for his fire frame (the director, 2026-12-19: «i proiettili non partono dalla loro arma»):
/// what the battle fired, held till his figure is turned and aimed and his `fire` clip gets to the frame the round
/// leaves it, then let out of his weapon's muzzle (`FX.muzzle`, read in the frame: [`release_shots`]). Only the
/// drawing: the round flew and struck as the rules say.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HeldShot {
    /// Who fired: (squad, man).
    pub by: (usize, usize),
    /// The battle's line: from his eye (or his rocket's start) to where it went.
    pub from: Vec3,
    /// See `from`.
    pub to: Vec3,
    /// What shows when it is let out.
    pub what: Held,
    /// When it was fired, game seconds (the drawing's clock).
    pub since: f32,
    /// When it leaves his muzzle: set once his pose is ready (or he waited `shot_hold_s`), his fire frame then.
    pub out_at: Option<f32>,
}

/// What a held shot shows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Held {
    /// A rifle's or a machine gun's round: its streak in its side's colour, what it throws where it lands.
    Tracer([f32; 3], Option<super::tracer_view::Land>),
    /// A round of the Horde's volley by its id (a rocket, a mortar's bomb): it shows out of his muzzle.
    Volley(u32, crate::horde::fire::WKind),
    /// One of our men's rockets, its entity.
    Rocket(Entity),
}

/// The shots waiting for their men's fire frames.
#[derive(Resource, Default, Debug)]
pub struct HeldShots {
    /// Oldest first.
    pub list: Vec<HeldShot>,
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
    /// He fell to a blast ([`Fell::Blast`]: a grenade, an HE or FRAG round, a mine, a barrel, a bomb): thrown back,
    /// the model's `death_3` (Mixamo «morte_esplosione») when it has one.
    pub blast: bool,
    /// He has surrendered (`Soldier::yielded`): his hands up, the model's hand-made `resa` when it has one.
    pub yielded: bool,
}

/// The clips for the legs and for the torso (js/soldiers.js soldierAnimate): dead, the death on both; moving, the
/// crouched walk when low, else run past the middle of walk and run, else walk, the torso aiming if he aims; still,
/// crouched (kneeling aimed if he aims and the model has it) or standing (aim or idle).
pub fn pick_clips(p: &Pose, meta: &HashMap<String, ClipMeta>, moving_mps: f32) -> (&'static str, &'static str) {
    if !p.alive {
        // a blast throws him back (the coordinator, 2026-12-21); one torn apart is hidden at once
        // (super::squad_view::draw_soldiers), one only burnt by it goes black as he is thrown
        if p.blast && meta.contains_key("death_3") {
            return ("death_3", "death_3");
        }
        let d = if p.death % 2 == 0 { "death_1" } else { "death_2" };
        return (d, d);
    }
    let speed = |n: &str, or: f32| meta.get(n).map_or(or, |m| if m.speed > 0.0 { m.speed } else { or });
    // a man who has surrendered keeps his hands up, his weapon gone from them (the director's «resa», G3c): standing,
    // the whole clip; led off or leaving, his legs walk or run under it
    if p.yielded && meta.contains_key("resa") {
        if p.speed > moving_mps {
            return (if p.speed > (speed("walk", 1.25) + speed("run", 3.4)) / 2.0 { "run" } else { "walk" }, "resa");
        }
        return ("resa", "resa");
    }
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

/// The root of a soldier's model scene, scaled `man_scale * fig_scale` (`fig_scale` alone for the models in real
/// metres, `real_size`).
#[derive(Component)]
pub struct FigRoot;

/// A soldier drawn from a model: the path, the model's scene under him, and whether it is his faction's own, already in
/// its colours ([`Figure`]).
#[derive(Component)]
pub struct SoldierFitted {
    pub path: String,
    pub own: bool,
}

/// A fitted soldier's animation once his scene is in: the player, the three bodies, the clips playing and their
/// weights, his last shot.
#[derive(Component)]
pub struct SoldierRig {
    pub player: Entity,
    pub bodies: [Option<Entity>; 3],
    /// His weapon at each of the bodies' distances (`ARMA`, `ARMA_LOD1`, `ARMA_LOD2`: a node of its own in the models
    /// built since 2026-12-21), shown with its body while he holds it; none in an older model, whose gun is the body's.
    pub arms: [Option<Entity>; 3],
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
    /// The torso's aim over legs that walk or run ([`Level`]).
    pub level: Level,
    /// Until when the torso plays his shot.
    pub fire_until: f32,
    /// His model's scene root (turned with his figure) and his weapon's muzzle (`FX.muzzle`).
    pub fig: Option<Entity>,
    pub muzzle: Option<Entity>,
    /// How far his whole figure is turned from his heading now, eased toward his target standing (`body_turn_rate`).
    pub face: f32,
    /// Whether his pose is ready for a shot this frame ([`pose_ready`]).
    pub ready: bool,
}

/// Reads the soldiers' models and animates them.
pub struct SoldierModelPlugin;

impl Plugin for SoldierModelPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<SoldierModels>()
            .init_resource::<HeldShots>()
            .add_systems(
                Update,
                (load_soldier_models, fit_soldier_models, rig_soldiers, tint_faction_men, paint_players_men, veil_cloaked, take_rounds, animate_soldiers, death_looks)
                    .chain()
                    .after(super::squad_view::draw_soldiers)
                    .run_if(resource_exists::<Infantry>),
            )
            .add_systems(
                PostUpdate,
                (
                    unwind_twist.before(bevy::app::AnimationSystems),
                    apply_twist.after(bevy::app::AnimationSystems).before(bevy::transform::TransformSystems::Propagate),
                    release_shots.after(bevy::transform::TransformSystems::Propagate),
                ),
            );
    }
}

/// Asks for every role's model and for the factions' own men play draws.
pub fn load_soldier_models(cfg: Res<GameConfig>, server: Res<AssetServer>, mut models: ResMut<SoldierModels>) {
    let c = &cfg.soldier_model;
    for path in c.models.values().map(String::as_str).chain(c.linked_men().filter_map(|(f, n)| c.own_man(f, n))) {
        if !models.asked.contains_key(path) {
            models.asked.insert(path.to_owned(), server.load(path.to_owned()));
        }
    }
}

/// A soldier whose role has a model, once it is loaded: the boxes go and the model's scene goes under him.
#[allow(clippy::too_many_arguments)]
pub fn fit_soldier_models(
    mut commands: Commands,
    cfg: Res<GameConfig>,
    inf: Res<Infantry>,
    enc: Option<Res<crate::campaign::encounters::Encounters>>,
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
        let Some(squad) = inf.squads.get(key.0) else { continue };
        let Some(role) = squad.soldiers.get(key.1).and_then(|m| cfg.role.get(m.role)) else { continue };
        let person = enc.as_deref().is_some_and(|e| e.people.iter().any(|(s, _)| *s == key.0));
        let Some(Figure { path, own }) = c.figure(squad.faction.as_deref(), person, &role.id) else { continue };
        let Some(h) = models.asked.get(path).cloned() else { continue };
        if !server.is_loaded_with_dependencies(&h) {
            continue;
        }
        let Some(gltf) = gltfs.get(&h) else { continue };
        // Once a model: its faces drawn flat, each with its own normal, as three's flatShading draws them.
        if models.flat.insert(path.to_owned()) {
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
        let s = if c.real_size.contains(&role.id) { c.fig_scale } else { c.man_scale * c.fig_scale };
        let fig = commands.spawn((WorldAssetRoot(scene), Transform::from_scale(Vec3::splat(s)), Visibility::default(), FigRoot)).id();
        commands.entity(e).add_child(fig).insert(SoldierFitted { path: path.to_owned(), own });
    }
}

/// A local faction's man drawn from our model (design/fazioni.md 5, step F0): once his scene is in, the materials
/// `faction_mats` names take his faction's colour (data/base/factions.toml), so he never reads as ours or the Horde's.
/// One drawn from his faction's own model is in its colours already and is left as he was modelled.
#[allow(clippy::too_many_arguments)]
pub fn tint_faction_men(
    cfg: Res<GameConfig>,
    inf: Res<Infantry>,
    run: Option<Res<crate::campaign::CampaignRun>>,
    mut done: Local<HashSet<Entity>>,
    mut made: Local<HashMap<(String, String), Handle<StandardMaterial>>>,
    men: Query<(Entity, &SoldierModel, &SoldierFitted)>,
    kids: Query<&Children>,
    mut meshes: Query<(&bevy::gltf::GltfMaterialName, &mut MeshMaterial3d<StandardMaterial>)>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let Some(run) = run else { return };
    let k = &cfg.soldier_model.faction_mats;
    for (e, key, fitted) in &men {
        if fitted.own || done.contains(&e) {
            continue;
        }
        let Some(f) = inf.squads.get(key.0).and_then(|q| q.faction.as_deref()) else { continue };
        let Some(col) = run.cat.colours.get(&format!("faction.{f}")).and_then(|h| u32::from_str_radix(h.trim_start_matches('#'), 16).ok()) else { continue };
        // F1 (design/fazioni.md 5): the faction's own clothes, a colour for each material (none: our own, the army's),
        // else its colour shaded on `faction_mats`
        let wear = run.cat.wear.get(f);
        let mut seen = false;
        for d in kids.iter_descendants(e) {
            let Ok((name, mut mm)) = meshes.get_mut(d) else { continue };
            seen = true;
            let (rgb, shade) = match wear {
                Some(w) => match w.get(name.0.as_str()) {
                    Some(&c) => (c, 1.0),
                    None => continue,
                },
                None => match k.get(name.0.as_str()) {
                    Some(&shade) => (col, shade),
                    None => continue,
                },
            };
            let h = made
                .entry((f.to_owned(), name.0.clone()))
                .or_insert_with(|| {
                    let mut m = materials.get(mm.0.id()).cloned().unwrap_or_default();
                    let c = super::tank_view::rgb(rgb).to_srgba();
                    m.base_color = Color::srgb(c.red * shade, c.green * shade, c.blue * shade);
                    materials.add(m)
                })
                .clone();
            mm.0 = h;
        }
        if seen {
            done.insert(e);
        }
    }
}

/// A man of the player's drawn from a model in the Desert Rats' colours (their two super specialists, design/
/// ratti-nuove-unita.md §2; the director, 2026-12-24: «I miei colori»): once his scene is in, the materials
/// `players_wear` names take our soldiers' colours, the same model read a second way as the Rats' hulls the player
/// drives are (`VehicleModels::for_player`). Of the pieces `players_marks` takes apart, a weapon's light keeps its
/// colour on a copy of its own ([`WeaponLight`]) and the Rats' crescent is left out. The Rats' own, an ally fighting
/// beside us (a ward) too, and ours on our
/// models (none of those names), stay as modelled. Each body (the three distances), his weapon, his body on the ground
/// and the weapon he drops are these same meshes.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn paint_players_men(
    mut commands: Commands,
    cfg: Res<GameConfig>,
    inf: Res<Infantry>,
    mut done: Local<HashSet<Entity>>,
    mut made: Local<HashMap<String, Handle<StandardMaterial>>>,
    mut split: Local<HashMap<(AssetId<Mesh>, usize), Option<(Handle<Mesh>, Handle<Mesh>)>>>,
    men: Query<(Entity, &SoldierModel, &SoldierFitted)>,
    kids: Query<&Children>,
    mut prims: Query<(&bevy::gltf::GltfMaterialName, &mut MeshMaterial3d<StandardMaterial>, &mut Mesh3d, Option<&bevy::mesh::skinning::SkinnedMesh>), Without<WeaponLight>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let c = &cfg.soldier_model;
    if c.players_wear.is_empty() {
        return;
    }
    for (e, key, fitted) in &men {
        if done.contains(&e) || inf.squads.get(key.0).is_none_or(|q| q.side != crate::systems::infantry::Side::Player || q.ward) {
            continue;
        }
        let mut seen = false;
        for d in kids.iter_descendants(e) {
            let Ok((name, mut mm, mut mesh, skin)) = prims.get_mut(d) else { continue };
            seen = true;
            let Some(hex) = c.players_wear.get(name.0.as_str()) else { continue };
            let own = mm.0.clone();
            let h = made
                .entry(name.0.clone())
                .or_insert_with(|| {
                    let mut m = materials.get(own.id()).cloned().unwrap_or_default();
                    m.base_color = super::paint::hex(hex).with_alpha(m.base_color.alpha());
                    materials.add(m)
                })
                .clone();
            mm.0 = h;
            for (k, mark) in c.players_marks.iter().enumerate().filter(|(_, m)| m.model == fitted.path && m.mat == name.0) {
                let id = mesh.0.id();
                let cut = split
                    .entry((id, k))
                    .or_insert_with(|| meshes.get(id).and_then(|src| split_tris(src, |p| mark.holds(p))).map(|(rest, piece)| (meshes.add(rest), meshes.add(piece))))
                    .clone();
                let Some((rest, piece)) = cut else { continue };
                mesh.0 = rest;
                if mark.keep {
                    let mut light = commands.spawn((Mesh3d(piece), MeshMaterial3d(own.clone()), Transform::IDENTITY, Visibility::Inherited, WeaponLight));
                    if let Some(s) = skin {
                        light.insert(s.clone());
                    }
                    let light = light.id();
                    commands.entity(d).add_child(light);
                }
            }
        }
        if seen {
            done.insert(e);
        }
    }
}

/// The covert operative in his optical camouflage (design/ratti-nuove-unita.md §2: «per il giocatore l'uomo resta
/// leggibile, semitrasparente»): while the fight holds him hidden from the foe ([`Battle::cloaked`]) his model's materials
/// are see-through copies of themselves, `cloak_alpha` opaque, drawn after the units (so with the pixel filter on he
/// stands out of the blocky ones, smooth and faint); back when he fires, falls or gives himself up.
///
/// [`Battle::cloaked`]: crate::systems::combat::Battle::cloaked
#[allow(clippy::too_many_arguments)]
pub fn veil_cloaked(
    cfg: Res<GameConfig>,
    inf: Res<Infantry>,
    battle: Option<Res<crate::systems::combat::Battle>>,
    mut veils: Local<HashMap<AssetId<StandardMaterial>, Handle<StandardMaterial>>>,
    mut plain: Local<HashMap<AssetId<StandardMaterial>, Handle<StandardMaterial>>>,
    men: Query<(Entity, &SoldierModel), With<SoldierFitted>>,
    kids: Query<&Children>,
    mut meshes: Query<&mut MeshMaterial3d<StandardMaterial>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let c = &cfg.soldier_model;
    let alpha = c.cloak_alpha.clamp(0.0, 1.0);
    let tint = LinearRgba::from(super::paint::hex(&c.cloak_tint));
    let tint_k = c.cloak_tint_k.clamp(0.0, 1.0);
    for (e, key) in &men {
        let Some(m) = inf.squads.get(key.0).and_then(|q| q.soldiers.get(key.1)) else { continue };
        if !cfg.role.get(m.role).is_some_and(|r| r.cloak_k < 1.0) {
            continue;
        }
        let veiled = battle.as_deref().is_some_and(|b| b.cloaked.contains_key(&(key.0, key.1)));
        for d in kids.iter_descendants(e) {
            let Ok(mut mm) = meshes.get_mut(d) else { continue };
            let id = mm.0.id();
            if !veiled {
                if let Some(h) = plain.get(&id) {
                    mm.0 = h.clone();
                }
                continue;
            }
            if plain.contains_key(&id) {
                continue;
            }
            let h = veils
                .entry(id)
                .or_insert_with(|| {
                    let mut v = materials.get(id).cloned().unwrap_or_default();
                    let own = LinearRgba::from(v.base_color);
                    v.base_color = Color::from(own.mix(&tint, tint_k)).with_alpha(alpha);
                    v.emissive = tint * c.cloak_glow;
                    (v.alpha_mode, v.specular_transmission) = (AlphaMode::Blend, 0.0);
                    materials.add(v)
                })
                .clone();
            plain.insert(h.id(), mm.0.clone());
            mm.0 = h;
        }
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
    figs: Query<(), With<FigRoot>>,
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
        let arms = [body("ARMA"), body("ARMA_LOD1"), body("ARMA_LOD2")];
        for (i, b) in bodies.iter().chain(arms.iter()).enumerate() {
            if let Some(b) = b
                && let Ok(mut v) = vis.get_mut(*b)
            {
                *v = if i % 3 == 0 { Visibility::Inherited } else { Visibility::Hidden };
            }
        }
        commands.entity(player).insert(AnimationGraphHandle(kit.graph.clone()));
        commands.entity(e).insert(SoldierRig {
            player,
            bodies,
            arms,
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
            level: Level::default(),
            fire_until: f32::NEG_INFINITY,
            fig: kids.iter_descendants(e).find(|d| figs.contains(*d)),
            muzzle: body("FX.muzzle"),
            face: 0.0,
            ready: false,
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
    mut held: ResMut<HeldShots>,
    cams: Query<&GlobalTransform, With<Camera3d>>,
    mut men: Query<(&SoldierModel, &SoldierFitted, &mut SoldierRig, &GlobalTransform)>,
    mut players: Query<&mut AnimationPlayer>,
    mut vis: Query<&mut Visibility, Without<SoldierModel>>,
    mut figs: Query<&mut Transform, (With<FigRoot>, Without<SoldierModel>)>,
) {
    let c = &cfg.soldier_model;
    let cam = cams.iter().next().map(|g| g.translation());
    let dt = time.delta_secs();
    let now = time.elapsed_secs();
    let step = fixed.timestep().as_secs_f32().max(1e-4);
    for (key, fitted, mut rig, at) in &mut men {
        let Some(m) = inf.squads.get(key.0).and_then(|s| s.soldiers.get(key.1)) else { continue };
        let Some(kit) = models.kits.get(&fitted.path) else { continue };
        // a body gone into the ground (super::squad_view::corpse_sink): not drawn, so nothing of it is played either
        if !m.alive() && super::squad_view::corpse_sink(&cfg.infantry, m.dead_s).is_none() {
            if !rig.lo.is_empty()
                && let Ok(mut player) = players.get_mut(rig.player)
            {
                player.stop_all();
                (rig.lo, rig.up) = ("", "");
            }
            continue;
        }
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
        // his weapon with his body, out of the hands of a man who has surrendered (dropped: the clip «resa»)
        let armed = !(m.yielded && m.alive());
        for (i, a) in rig.arms.iter().enumerate() {
            if let Some(a) = a
                && let Ok(mut v) = vis.get_mut(*a)
            {
                let want = if i == rig.lod && armed { Visibility::Inherited } else { Visibility::Hidden };
                if *v != want {
                    *v = want;
                }
            }
        }
        // His shot waiting for his pose (the oldest he has not let out): what it went at is his target, and he
        // aims from the moment he fired. A shot the battle shows nothing of (a flame, a bite) plays at once.
        let me = (key.0, key.1);
        let waiting = held.list.iter().position(|h| h.by == me && h.out_at.is_none());
        let shot = m.cool > rig.cool + 0.05;
        rig.cool = m.cool;
        if let Some(k) = waiting {
            let h = held.list[k];
            rig.target = Some((h.from, h.to));
            rig.shot_t = now;
        } else if shot {
            rig.shot_t = now;
        }
        let bare = shot && waiting.is_none() && !held.list.iter().any(|h| h.by == me);
        // the battle's aim (Soldier::take_aim, the director 2026-12-19 «A»): his weapon raised and where it points
        let raised = m.aim_idle <= cfg.combat.aim_hold_s;
        let pose = Pose {
            alive: m.alive(),
            // a rider goes where his vehicle goes: he sits, he does not walk (phase 6, slice 4)
            speed: if m.afoot() { m.pos.distance(m.prev) / step } else { 0.0 },
            crouch: m.crouch,
            aiming: raised || now - rig.shot_t < c.aim_hold_s,
            death: (key.0 * 7 + key.1) as u8,
            blast: matches!(m.fell, Fell::Blast(_)),
            yielded: m.yielded,
        };
        let (lo, mut up) = pick_clips(&pose, &kit.meta, c.moving_mps);
        // The torso toward the target: on the move only within AIM_MOVE_MAX, else he does not aim at all rather than
        // whip the torso round (js/soldiers.js soldierAnimate).
        let meta_of = |n: &str| kit.meta.get(n).copied().unwrap_or_default();
        let (mut tw, mut el, mut face) = (0.0, 0.0, 0.0);
        let mut level = None;
        // what he aims at: along the battle's aim while his weapon is raised, at the height of what he last fired at
        // when that lies along it, level otherwise; with no aim of the battle's, what he last fired at
        let eye = Vec3::new(m.pos.x, m.y + cfg.combat.eye_m, m.pos.y);
        let along = Vec3::new(m.aim.sin(), 0.0, m.aim.cos());
        let look = match rig.target {
            Some((from, to)) if !raised || crate::systems::tank::ang_diff(m.aim, body_turn(0.0, from, to)).abs() <= ALONG_RAD => Some((from, to)),
            _ if raised => Some((eye, eye + along * LOOK_M)),
            t => t,
        };
        if pose.alive
            && (up == "aim" || up == "crouch_aim")
            && let Some((from, to)) = look
        {
            // standing, his whole figure turns to it (the torso alone reaches only TWIST_MAX: a target behind him
            // had his shot leave his back), as the battle turns his weapon; the torso aims from where the figure
            // turns to, so both get there together
            if pose.speed <= c.moving_mps {
                face = if raised { crate::systems::tank::ang_diff(m.heading, m.aim) } else { body_turn(m.heading, from, to) };
            }
            let (t, e) = torso_aim(m.heading + face, from, to, &meta_of(lo), &meta_of(up), c.tilt_lean);
            if pose.speed > c.moving_mps && lo != up && t.abs() >= AIM_MOVE_MAX {
                up = lo;
            } else {
                (tw, el) = (t, e);
                if lo != up {
                    level = Level::over(&meta_of(lo), &meta_of(up), c.tilt_lean);
                }
            }
        }
        // His waiting shot: once his pose is ready (turned and aimed, last frame's), or he has waited
        // `shot_hold_s`, or he died, the clip of his shot starts and the round leaves at its shot frame.
        let mut again = false;
        let fire_meta = meta_of("fire");
        if let Some(k) = waiting {
            let h = &mut held.list[k];
            if rig.ready || !pose.alive || now - h.since >= c.shot_hold_s {
                h.out_at = Some(now + fire_meta.shot_s(c.shot_frame));
                if up == "aim" && kit.nodes.contains_key("fire") {
                    rig.fire_until = now + fire_meta.seconds();
                    again = true;
                }
            }
        }
        // A shot the battle shows nothing of: standing aimed, the torso plays the clip of a shot once (the JS lays it
        // over the pose, additive).
        if bare && up == "aim" && kit.nodes.contains_key("fire") {
            rig.fire_until = now + fire_meta.seconds();
            again = true;
        }
        if up == "aim" && now < rig.fire_until {
            up = "fire";
        }
        let k = c.twist_rate * dt;
        rig.tw += (tw - rig.tw).clamp(-k, k);
        rig.el += (el - rig.el).clamp(-k, k);
        rig.level.ease(level, k, if c.fade_s > 0.0 { dt / c.fade_s } else { 1.0 });
        let kf = c.body_turn_rate * dt;
        rig.face += crate::systems::tank::ang_diff(rig.face, face).clamp(-kf, kf);
        if let Some(f) = rig.fig
            && let Ok(mut t) = figs.get_mut(f)
        {
            t.rotation = Quat::from_rotation_y(rig.face);
        }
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
            } else if layer == 1 && again && name == "fire"
                && let Some(a) = player.animation_mut(node)
            {
                // the next shot of a burst: the clip of the shot from its start again
                a.replay();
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
        // his pose for the next frame's shot: turned, his torso on the line, an aiming clip faded in
        let aim_w: f32 = ["aim", "crouch_aim", "fire"].iter().filter_map(|n| kit.nodes.get(*n)).filter_map(|n| rig.weights.get(&n.1)).sum();
        rig.ready = pose.alive && rig.target.is_some() && pose_ready(rig.face, face, rig.tw, tw, aim_w, c.ready_rad);
    }
}

/// The rockets and bombs our men and the Horde's fired since the last frame, held for their men's fire frames: the
/// Horde's by their volley's id (`Volley::by_man`), ours by their entity (`FiredBy`).
pub fn take_rounds(
    time: Res<Time>,
    mut held: ResMut<HeldShots>,
    volley: Option<ResMut<crate::horde::fire::Volley>>,
    ours: Query<(Entity, &crate::systems::infantry::FiredBy, &crate::systems::heavy::HeavyRound), Added<crate::systems::infantry::FiredBy>>,
) {
    let now = time.elapsed_secs();
    if let Some(mut v) = volley {
        let fired: Vec<(u32, (usize, usize), Vec3)> = v.by_man.drain(..).collect();
        for (id, by, to) in fired {
            if let Some(r) = v.rounds.iter().find(|r| r.id == id) {
                held.list.push(HeldShot { by, from: r.origin, to, what: Held::Volley(id, r.kind), since: now, out_at: None });
            }
        }
    }
    for (e, f, r) in &ours {
        held.list.push(HeldShot { by: f.by, from: r.from, to: f.to, what: Held::Rocket(e), since: now, out_at: None });
    }
}

/// A man's round's flash at his muzzle: life (s) and size (m); a rocket's flash and its back-blast as the battle's
/// rockets have them.
const MAN_FLASH_S: f32 = 0.06;
/// See [`MAN_FLASH_S`].
const MAN_FLASH_M: f32 = 0.3;
/// See [`MAN_FLASH_S`].
const ROCKET_FLASH: f32 = 0.6;
/// See [`MAN_FLASH_S`].
const ROCKET_BACK: f32 = 0.8;
/// A held shot whose man never got to his fire frame (gone, his rig never made) shows this long past `shot_hold_s`.
const HELD_LAST_S: f32 = 0.5;

/// Whether a held shot leaves now: at once for a man with no model (`rigged` false) or one who has since put his hands up
/// (`yielded`: his fire clip will never play, and the round left before he did); else at his fire frame (`out_at`), or
/// `hold_s` and [`HELD_LAST_S`] after it was fired (`since`) whatever his pose.
pub fn shot_due(rigged: bool, out_at: Option<f32>, since: f32, now: f32, hold_s: f32, yielded: bool) -> bool {
    !rigged || yielded || out_at.is_some_and(|t| now >= t) || now - since >= hold_s + HELD_LAST_S
}

/// Where each held shot leaves, once its man's fire frame comes (after the frame's transforms, so his weapon's muzzle
/// is where it is drawn): out of `FX.muzzle` toward what it went at, a tracer's streak in its side's colour, a
/// rocket's body (the gap to its flight closing, `crate::horde::fire::Show`), a flash there and, behind a rocket's
/// tube, its back-blast. A man with no model (his boxes) lets it out at once from the battle's own point.
#[allow(clippy::too_many_arguments)]
pub fn release_shots(
    cfg: Res<GameConfig>,
    time: Res<Time>,
    mut held: ResMut<HeldShots>,
    rigs: Query<(&SoldierModel, &SoldierRig)>,
    places: Query<&GlobalTransform>,
    mut streaks: ResMut<super::tracer_view::Streaks>,
    mut fx: ResMut<crate::systems::fx::Fx>,
    mut volley: Option<ResMut<crate::horde::fire::Volley>>,
    mut ours: Query<(&crate::systems::heavy::HeavyRound, &mut crate::systems::infantry::FiredBy)>,
    inf: Option<Res<Infantry>>,
) {
    if held.list.is_empty() {
        return;
    }
    let c = &cfg.soldier_model;
    let now = time.elapsed_secs();
    let men: HashMap<(usize, usize), &SoldierRig> = rigs.iter().map(|(k, r)| ((k.0, k.1), r)).collect();
    let mut keep = Vec::with_capacity(held.list.len());
    for h in held.list.drain(..) {
        let rig = men.get(&h.by);
        let yielded = inf.as_deref().and_then(|i| i.squads.get(h.by.0)).and_then(|q| q.soldiers.get(h.by.1)).is_some_and(|m| m.yielded);
        let due = shot_due(rig.is_some(), h.out_at, h.since, now, c.shot_hold_s, yielded);
        if !due {
            keep.push(h);
            continue;
        }
        let at = rig.and_then(|r| r.muzzle).and_then(|m| places.get(m).ok()).map_or(h.from, |g| g.translation());
        let scale = rig.and_then(|r| r.fig).and_then(|f| places.get(f).ok()).map_or(1.0, |g| g.scale().x);
        let dir = (h.to - at).normalize_or(Vec3::Z);
        let rocket = |pos: Vec3, show: &mut crate::horde::fire::Show, fx: &mut crate::systems::fx::Fx| {
            *show = crate::horde::fire::Show { held: false, off: at - pos };
            fx.muzzle(&cfg.fx, at, ROCKET_FLASH);
            fx.muzzle(&cfg.fx, at - dir * c.tube_back_m * scale, ROCKET_BACK);
        };
        match h.what {
            Held::Tracer(col, land) => {
                let mut s = super::tracer_view::Streak::new(&cfg.fx, at, h.to, col, 0.0);
                s.land = land;
                streaks.push(s);
                fx.flash(&cfg.fx, at, MAN_FLASH_S, MAN_FLASH_M, 0);
            }
            Held::Volley(id, kind) => {
                if let Some(v) = volley.as_deref_mut() {
                    let pos = v.rounds.iter().find(|r| r.id == id).map(|r| r.pos);
                    match (pos, v.show.get_mut(&id)) {
                        (Some(pos), Some(show)) if kind == crate::horde::fire::WKind::Rocket => rocket(pos, show, &mut fx),
                        (Some(pos), Some(show)) => {
                            *show = crate::horde::fire::Show { held: false, off: at - pos };
                            fx.muzzle(&cfg.fx, at, MAN_FLASH_M * 1.6);
                        }
                        _ => fx.muzzle(&cfg.fx, at, MAN_FLASH_M * 1.6),
                    }
                }
            }
            Held::Rocket(e) => match ours.get_mut(e) {
                Ok((r, mut f)) => rocket(r.pos, &mut f.show, &mut fx),
                Err(_) => fx.muzzle(&cfg.fx, at, ROCKET_FLASH),
            },
        }
    }
    held.list = keep;
}

/// What a death looks like, by how he fell ([`Fell`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeathLook {
    /// The death clip, and he lies where he fell.
    Fall,
    /// Torn apart by a blast: his blood and bits thrown out, nothing of him left lying.
    Torn,
    /// Run over: his blood thrown out, he lies flattened.
    Crushed,
    /// Burnt black, smoking a while.
    Burnt,
}

impl DeathLook {
    /// How a man who fell `fell` looks dead, a blast tearing him apart from `blown_share` of his integrity.
    pub fn of(fell: Fell, blown_share: f32) -> Self {
        match fell {
            Fell::Shot => Self::Fall,
            Fell::Blast(k) if k >= blown_share => Self::Torn,
            Fell::Blast(_) | Fell::Burnt => Self::Burnt,
            Fell::Crushed => Self::Crushed,
        }
    }
}

/// Once, as a man falls (the director, 2026-12-20: «mancano animazioni di morte dovute a esplosioni [...] o da
/// schiacciamento»): one torn apart or run over throws his blood out ([`crate::systems::fx::Fx::blood`], drawn in
/// the pixel filter's blocks with the other puffs; his body hidden or flattened by super::squad_view::draw_soldiers);
/// one burnt goes black, every mesh of his model on a darkened copy of its material (his smoke: plumes.rs).
#[allow(clippy::too_many_arguments)]
pub fn death_looks(
    cfg: Res<GameConfig>,
    inf: Res<Infantry>,
    mut fx: Option<ResMut<crate::systems::fx::Fx>>,
    mut fallen: Local<HashSet<(usize, usize)>>,
    mut burnt_mats: Local<HashMap<AssetId<StandardMaterial>, Handle<StandardMaterial>>>,
    men: Query<(Entity, &SoldierModel)>,
    kids: Query<&Children>,
    mut meshes: Query<&mut MeshMaterial3d<StandardMaterial>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    /// Only a man who fell this lately throws his blood out (one lying dead when the view began does not).
    const FRESH_S: f32 = 1.0;
    /// His chest over his feet, and his blood's start when a hull ran him over (low, under the hull), metres.
    const CHEST_M: f32 = 0.9;
    const UNDER_M: f32 = 0.3;
    let c = &cfg.soldier_model;
    let mut blacken: HashSet<(usize, usize)> = HashSet::new();
    for (si, q) in inf.squads.iter().enumerate() {
        for (mi, m) in q.soldiers.iter().enumerate() {
            let key = (si, mi);
            if m.alive() {
                fallen.remove(&key);
                continue;
            }
            if !fallen.insert(key) {
                continue;
            }
            let fresh = m.dead_s <= FRESH_S;
            let feet = Vec3::new(m.pos.x, m.y, m.pos.y);
            match DeathLook::of(m.fell, c.blown_share) {
                DeathLook::Fall => {}
                DeathLook::Torn => {
                    if let Some(fx) = fx.as_deref_mut().filter(|_| fresh) {
                        fx.blood(&cfg.fx, feet + Vec3::Y * CHEST_M, 2.0, c.blood_col, c.blood_drops);
                        fx.blood(&cfg.fx, feet + Vec3::Y * CHEST_M, 1.0, c.burnt_col, c.blood_drops * 0.5);
                    }
                }
                DeathLook::Crushed => {
                    if let Some(fx) = fx.as_deref_mut().filter(|_| fresh) {
                        fx.blood(&cfg.fx, feet + Vec3::Y * UNDER_M, 1.0, c.blood_col, c.blood_drops);
                    }
                }
                DeathLook::Burnt => {
                    blacken.insert(key);
                }
            }
        }
    }
    if blacken.is_empty() {
        return;
    }
    let col = super::tank_view::rgb(c.burnt_col);
    for (e, key) in &men {
        if !blacken.contains(&(key.0, key.1)) {
            continue;
        }
        for d in kids.iter_descendants(e) {
            let Ok(mut mm) = meshes.get_mut(d) else { continue };
            let id = mm.0.id();
            let dark = burnt_mats
                .entry(id)
                .or_insert_with(|| {
                    let mut m = materials.get(id).cloned().unwrap_or_default();
                    m.base_color = col;
                    m.emissive = LinearRgba::BLACK;
                    materials.add(m)
                })
                .clone();
            mm.0 = dark;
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

/// The torso of an aiming clip over the legs of another (he walks or runs, his weapon raised). The clip's torso puts the
/// barrel level on its own pelvis; over a walking one, which leans and rolls with each step, the two clips' mean turn and
/// lean (`hips_yaw`, `hips_pitch`) left a pistol up to 14 degrees above the line of the shot (the director, 2026-12-24:
/// «la canna è rivolta verso l'alto»). With the pelvis the torso was made on, the step's own is taken off exactly.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Level {
    /// The pelvis the aiming clip's torso was made on.
    pub hips: Quat,
    /// What the means already put in the torso's turn and tilt ([`torso_aim`]), radians: taken off again.
    pub yaw: f32,
    pub lean: f32,
    /// How much of it is on (0 to 1): eased in and out with the clips.
    pub weight: f32,
}

impl Default for Level {
    fn default() -> Self {
        Self { hips: Quat::IDENTITY, yaw: 0.0, lean: 0.0, weight: 0.0 }
    }
}

impl Level {
    /// The torso of clip `up` over the legs of `lo`, whole; `None` when the model does not say `up`'s pelvis.
    pub fn over(lo: &ClipMeta, up: &ClipMeta, lean: f32) -> Option<Self> {
        let hips = Quat::from_array(up.hips?).normalize();
        Some(Self { hips, yaw: (up.hips_yaw - lo.hips_yaw).to_radians(), lean: (lo.hips_pitch - up.hips_pitch).to_radians() * lean, weight: 1.0 })
    }

    /// Toward `want` (`None`: off), the turns by `k` radians at most, as the torso's own are eased, the weight by `kw`.
    pub fn ease(&mut self, want: Option<Self>, k: f32, kw: f32) {
        let w = want.unwrap_or(Self { yaw: 0.0, lean: 0.0, weight: 0.0, ..*self });
        self.hips = w.hips;
        self.yaw += (w.yaw - self.yaw).clamp(-k, k);
        self.lean += (w.lean - self.lean).clamp(-k, k);
        self.weight += (w.weight - self.weight).clamp(-kw, kw);
    }

    /// The chest's turn in the model's frame for a torso turned `tw` and tilted `el` (the means in them) over the pelvis
    /// `rh` as it is now.
    pub fn turn(&self, rh: Quat, tw: f32, el: f32, tilt_sign: f32) -> Quat {
        let to = |tw: f32, el: f32| Quat::from_rotation_y(tw) * Quat::from_rotation_x(-el * tilt_sign);
        let by_means = to(tw, el);
        if self.weight <= 0.0 {
            return by_means;
        }
        by_means.slerp(to(tw - self.yaw, el - self.lean) * self.hips * rh.inverse(), self.weight.min(1.0))
    }
}

/// The turns put on the spine and the chest (each laid before its bone's own rotation, `local = d * local`) so that,
/// in the model's frame (y up, facing +z), the spine turns `tw * SPINE_SHARE` round the vertical and the chest, with
/// the arms and the gun on it, turns `tw` round the vertical and tilts `el` up (director 2026-12-19: the gun on the
/// line of the shot). In the bones' own frames, as the JS did, a torso leaning into the aim turned the barrel on a cone:
/// a target to the side lifted it by up to 28 degrees. `rh`, `rs`: the hips' and the spine's rotations from the clip.
/// `level`: his aim over walking legs, where the pelvis is not the one the aim was made on ([`Level::turn`]).
pub fn twist_deltas(rh: Quat, rs: Quat, tw: f32, el: f32, tilt_sign: f32, level: &Level) -> [Quat; 2] {
    let qs = Quat::from_rotation_y(tw * SPINE_SHARE);
    let qt = level.turn(rh, tw, el, tilt_sign);
    let rhs = rh * rs;
    [rh.inverse() * qs * rh, rhs.inverse() * qs.inverse() * qt * rhs]
}

/// After the clips: the torso turned toward the target, the spine a share of the turn and the chest the rest, the
/// chest tilted to the target's height (js/soldiers.js soldierAnimate), in the model's frame (`twist_deltas`).
pub fn apply_twist(cfg: Res<GameConfig>, mut rigs: Query<&mut SoldierRig>, mut bones: Query<&mut Transform, Without<SoldierRig>>) {
    for mut rig in &mut rigs {
        if rig.tw == 0.0 && rig.el == 0.0 && rig.level.weight == 0.0 {
            continue;
        }
        let rot = |b: Option<Entity>| b.and_then(|b| bones.get(b).ok()).map(|t| t.rotation).unwrap_or(Quat::IDENTITY);
        let q = twist_deltas(rot(rig.hips), rot(rig.spine), rig.tw, rig.el, cfg.soldier_model.tilt_sign, &rig.level);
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
        let go = |speed, crouch, aiming| pick_clips(&Pose { alive: true, speed, crouch, aiming, death: 0, blast: false, yielded: false }, &m, 0.2);
        assert_eq!(go(1.3, false, false), ("walk", "walk"));
        assert_eq!(go(3.0, false, false), ("run", "run"), "past the middle of walk (1.255) and run (3.45)");
        assert_eq!(go(3.0, true, false), ("crouch_walk", "crouch_walk"));
        assert_eq!(go(1.3, false, true), ("walk", "aim"), "the torso aims while the legs walk");
    }

    #[test]
    fn a_man_standing_still_idles_aims_or_kneels_and_a_dead_one_dies() {
        let m = meta();
        let still = |crouch, aiming| pick_clips(&Pose { alive: true, speed: 0.0, crouch, aiming, death: 0, blast: false, yielded: false }, &m, 0.2);
        assert_eq!(still(false, false), ("idle", "idle"));
        assert_eq!(still(false, true), ("aim", "aim"));
        assert_eq!(still(true, false), ("crouch", "crouch"));
        assert_eq!(still(true, true), ("crouch_aim", "crouch_aim"));
        let dead = |death| pick_clips(&Pose { alive: false, speed: 2.0, crouch: false, aiming: true, death, blast: false, yielded: false }, &m, 0.2);
        assert_eq!(dead(0), ("death_1", "death_1"));
        assert_eq!(dead(1), ("death_2", "death_2"));
    }

    #[test]
    fn a_man_killed_by_a_blast_is_thrown_back_when_his_model_has_the_clip() {
        // Arrange: a model with the third death (the Horde's, Mixamo «morte_esplosione») and one without
        let mut with = meta();
        with.insert("death_3".into(), ClipMeta::default());
        let without = meta();
        let dead = |m: &HashMap<String, ClipMeta>, death, blast| pick_clips(&Pose { alive: false, death, blast, ..Pose::default() }, m, 0.2);
        // Act / Assert: a blast throws him back; shot, he falls as before; a model without it falls as before
        assert_eq!(dead(&with, 0, true), ("death_3", "death_3"));
        assert_eq!(dead(&with, 1, true), ("death_3", "death_3"));
        assert_eq!(dead(&with, 0, false), ("death_1", "death_1"));
        assert_eq!(dead(&with, 1, false), ("death_2", "death_2"));
        assert_eq!(dead(&without, 1, true), ("death_2", "death_2"));
    }

    #[test]
    fn a_man_who_surrendered_raises_his_hands_when_his_model_has_the_clip() {
        // Arrange: a model with the hand-made «resa» and one without
        let mut with = meta();
        with.insert("resa".into(), ClipMeta::default());
        let without = meta();
        let man = |m: &HashMap<String, ClipMeta>, alive, yielded, speed| pick_clips(&Pose { alive, yielded, speed, aiming: true, ..Pose::default() }, m, 0.2);
        // Act / Assert: surrendered, his hands up, standing or walking off; killed, he falls; a model without it as before
        assert_eq!(man(&with, true, true, 0.0), ("resa", "resa"));
        assert_eq!(man(&with, true, true, 1.2), ("walk", "resa"));
        assert_eq!(man(&with, false, true, 0.0), ("death_1", "death_1"));
        assert_eq!(man(&with, true, false, 0.0), ("aim", "aim"));
        assert_eq!(man(&without, true, true, 0.0), ("aim", "aim"));
    }

    #[test]
    fn the_gun_on_the_chest_points_down_the_line_of_the_shot_however_the_torso_leans() {
        // A torso leaning into the aim (the hips pitched 32 degrees, the spine turned a little) and a gun level and
        // straight ahead in the clip: turned 80 degrees to his left and tilted 20 up, the barrel points exactly there.
        let (rh, rs, rc) = (Quat::from_rotation_x(-32f32.to_radians()) * Quat::from_rotation_y(0.05), Quat::from_rotation_x(0.1), Quat::from_rotation_x(0.12));
        let barrel_in_chest = (rh * rs * rc).inverse() * Vec3::Z;
        let (tw, el) = (80f32.to_radians(), 20f32.to_radians());
        let [ds, dc] = twist_deltas(rh, rs, tw, el, 1.0, &Level::default());
        let b = rh * (ds * rs) * (dc * rc) * barrel_in_chest;
        let want = Vec3::new(tw.sin() * el.cos(), el.sin(), tw.cos() * el.cos());
        assert!(b.angle_between(want).to_degrees() < 0.1, "barrel {b:?}, wanted {want:?}");
        // and taken off again (unwind_twist), the clip's own pose comes back
        assert!((ds.inverse() * (ds * rs)).angle_between(rs) < 1e-3 && (dc.inverse() * (dc * rc)).angle_between(rc) < 1e-3);
    }

    #[test]
    fn over_walking_legs_the_gun_stays_on_the_line_of_the_shot_at_every_step() {
        // Arrange: a gun level and straight ahead on the aim's own pelvis (turned 54 degrees, as a pistol's), and a walk's
        // pelvis, turned otherwise, leaning and rolling with the step
        let (hips, rs, rc) = (Quat::from_rotation_y(-54f32.to_radians()) * Quat::from_rotation_z(0.08), Quat::from_rotation_x(0.1), Quat::from_rotation_x(0.12));
        let barrel_in_chest = (hips * rs * rc).inverse() * Vec3::Z;
        let aim = ClipMeta { hips_yaw: -54.0, hips_pitch: 1.0, hips: Some(hips.to_array()), ..ClipMeta::default() };
        let walk = ClipMeta { hips_yaw: -20.0, hips_pitch: 7.0, ..ClipMeta::default() };
        let (tw, el) = torso_aim(0.0, Vec3::ZERO, Vec3::new(0.0, 0.0, 10.0), &walk, &aim, 1.0);
        let barrel = |level: &Level, step: f32| {
            let rh = Quat::from_rotation_y((-20.0 + 10.0 * step).to_radians()) * Quat::from_rotation_x(0.12) * Quat::from_rotation_z(0.15 * step);
            let [ds, dc] = twist_deltas(rh, rs, tw, el, 1.0, level);
            (rh * (ds * rs) * (dc * rc) * barrel_in_chest).angle_between(Vec3::Z).to_degrees()
        };

        // Act: eased in, a step after the other
        let mut level = Level::default();
        for _ in 0..60 {
            level.ease(Level::over(&walk, &aim, 1.0), 0.1, 0.1);
        }

        // Assert: on the line at every step, where the clips' means alone left it off; and eased out it is off again
        for step in [-1.0, -0.5, 0.0, 0.5, 1.0] {
            assert!(barrel(&level, step) < 0.1, "step {step}: {} degrees off", barrel(&level, step));
        }
        assert!(barrel(&Level::default(), 1.0) > 5.0, "the means alone");
        for _ in 0..60 {
            level.ease(None, 0.1, 0.1);
        }
        assert_eq!(level.weight, 0.0);
        assert!(Level::over(&walk, &walk, 1.0).is_none(), "a model that does not say its pelvis keeps the means");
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
    fn standing_his_figure_turns_all_the_way_to_a_target_behind_him() {
        // Facing +z, a target right behind him: half a turn; one to his +x side: a quarter, toward +x.
        let behind = body_turn(0.0, Vec3::ZERO, Vec3::new(0.0, 0.0, -10.0));
        assert!((behind.abs() - std::f32::consts::PI).abs() < 1e-4, "{behind}");
        let side = body_turn(0.0, Vec3::ZERO, Vec3::new(10.0, 0.0, 0.0));
        assert!((side - std::f32::consts::FRAC_PI_2).abs() < 1e-4, "{side}");
        // a target on his own feet: no turn
        assert_eq!(body_turn(1.0, Vec3::ONE, Vec3::ONE), 0.0);
    }

    #[test]
    fn his_pose_is_ready_only_turned_aimed_and_with_the_weapon_raised() {
        assert!(pose_ready(3.1, 3.14, 0.1, 0.05, 0.9, 0.15));
        assert!(pose_ready(-3.1, 3.1, 0.0, 0.0, 1.0, 0.15), "across the back of the circle it is 0.08 rad");
        assert!(!pose_ready(2.5, 3.14, 0.0, 0.0, 1.0, 0.15), "still turning");
        assert!(!pose_ready(3.14, 3.14, 0.5, 0.0, 1.0, 0.15), "the torso still off the line");
        assert!(!pose_ready(3.14, 3.14, 0.0, 0.0, AIM_IN - 0.1, 0.15), "the weapon not yet raised");
    }

    #[test]
    fn the_round_leaves_at_the_clips_own_shot_frame_or_the_default_one() {
        let fire = ClipMeta { frames: 6.0, fps: 24.0, ..ClipMeta::default() };
        assert!((fire.shot_s(2.0) - 2.0 / 24.0).abs() < 1e-6);
        let own = ClipMeta { shot: 3.0, ..fire };
        assert!((own.shot_s(2.0) - 3.0 / 24.0).abs() < 1e-6);
        assert!((ClipMeta::default().shot_s(2.0) - 2.0 / 24.0).abs() < 1e-6, "no fps: 24");
    }

    #[test]
    fn the_far_bodies_take_over_past_their_distances() {
        assert_eq!(lod_for(30.0, 55.0, 115.0), 0);
        assert_eq!(lod_for(60.0, 55.0, 115.0), 1);
        assert_eq!(lod_for(200.0, 55.0, 115.0), 2);
    }
}
