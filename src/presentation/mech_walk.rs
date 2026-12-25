//! The mech walking in the game (design/ratti-nuove-unita.md §1.1): a model whose HULL's `walker` extra gives the
//! measured ranges of a three-segment leg (`joints_deg`: tools/asset-pipeline/modelli/mano_src/ratti_mech.py) walks
//! with src/presentation/mech_gait.rs, its cycles read from config/mech_gait.toml: the player's mech and the Rats'
//! (`ratti_mech`), which are one model.
//!
//! The Jump Jets are drawn here too (the director's brief: «l'animazione del salto deve mostrare l'accensione dei
//! jump jet e dare un senso di salto vero»): the jump the game flies (the player's: src/systems/mech.rs
//! `MechArms::jump_state`; a Rats' mech's: src/horde/rats.rs `Kit::jump_of`) is posed by mech_gait.rs `leap`, the
//! torso's nozzles turn, each of the four mouths (`FX.jet.1`-`4`) burns a flame of the volumetric fire
//! (src/presentation/plumes.rs: never a mesh), and the ground's dust is blown out from under them and thrown up in a
//! ring where it lands.
//!
//! Each foot set down walking is told to the sounds (src/presentation/sound.rs `Footfall`).

use std::collections::HashMap;

use bevy::prelude::*;
use serde::Deserialize;

use super::{
    mech_gait::{GaitState, Gaits, Leap, LeapTune, MechPose, MechRig, TOES, Toe, footing, leap_on, sole, walk_on},
    mech_leg::LegLimits,
    vehicle_model::{VehicleParts, rig_tank, walk_ground},
};
use crate::{
    config::GameConfig,
    systems::{
        fx::{self, Fx, Kind, Puff},
        mech::JumpPhase,
    },
};

/// A damped spring's step: `x` goes to `to` at stiffness `k` (1/s), critically damped, in `dt` seconds, however long
/// (mech_gait.rs `settle`).
fn spring(x: &mut f32, v: &mut f32, to: f32, k: f32, dt: f32) {
    super::mech_gait::settle(x, v, to, k, 1.0, dt);
}

/// The main gun's pivot among the player's hull's frames (vehicle_model.rs `fit_tank_model`).
const PIVOT: &str = "GUN.PIVOT";
/// The arms rise freely where the model gives no table.
const NO_ROOF_DEG: f32 = 90.0;
/// The Jump Jets' mouths among the model's effect points.
const JET_FX: &str = "FX.jet.";
/// A jet's flame is three strokes of the volumetric fire, mouth to tip: each one's share of the length, its radius
/// and its heat as shares of the mouth's.
const FLAME: [(f32, f32, f32); 3] = [(0.3, 1.0, 1.0), (0.35, 1.3, 0.85), (0.35, 1.6, 0.6)];
/// The dust the jets blow: how long a puff lives (seconds) and how far it rises (metres).
const WASH_LIFE_S: f32 = 1.4;
const WASH_RISE_M: f32 = 0.5;

/// A number in 0..1 from a count, the same every run.
fn roll(n: u32) -> f32 {
    let mut h = n.wrapping_mul(0x9e37_79b1) ^ 0x85eb_ca6b;
    h ^= h >> 15;
    h = h.wrapping_mul(0x2c1b_3c6d);
    h ^= h >> 12;
    (h & 0xffff) as f32 / 65535.0
}

/// A Jump Jet's flame from its `mouth` along `way`, firing `fire` (0 to 1): [`FLAME`]'s strokes, white-hot at the
/// mouth and wider and cooler to the tip, its length flickering. `kind` 0 the torso's, 1 a calf's; `s` the model's
/// size in the world.
#[allow(clippy::too_many_arguments)]
pub fn jet_flame(out: &mut Vec<super::plumes::Plume>, j: &LeapTune, mouth: Vec3, way: Vec3, fire: f32, kind: usize, s: f32, t: f32, seed: f32) {
    use std::f32::consts::TAU;
    let hz = j.flicker_hz * TAU;
    let flick = 1.0 + j.flicker_k * (0.6 * (t * hz + seed).sin() + 0.4 * (t * hz * 2.7 + seed * 1.7).sin());
    let (len, r) = (j.flame_m[kind] * s * fire.max(0.0).sqrt() * flick, j.flame_r_m[kind] * s * (0.6 + 0.4 * fire));
    let mut p = mouth;
    for (k, (share, rk, hk)) in FLAME.into_iter().enumerate() {
        let seg = way * (len * share);
        out.push(super::plumes::Plume { base: p, r: r * rk, h: 0.0, ball: false, seg, heat: j.flame_heat * hk * (0.5 + 0.5 * fire), albedo: 0.2, density: 0.25, wind: Vec2::ZERO, seed: seed + k as f32 });
        p += seg;
    }
}

/// How far the arms may rise (degrees) with the torso turned `turn` degrees off the legs' line: the least of `table`
/// (one value every 5 degrees from 0, joined by straight lines) from `ahead` degrees before that turn to `ahead` past
/// it, so the arms are already down when the torso comes to a turn where they must be.
pub fn arm_roof(table: &[f32], turn: f32, ahead: f32) -> f32 {
    if table.is_empty() {
        return NO_ROOF_DEG;
    }
    let n = table.len() as f32;
    let step = 360.0 / n;
    let at = |deg: f32| {
        let q = deg.rem_euclid(360.0) / step;
        let (i, f) = (q.floor() as usize % table.len(), q - q.floor());
        table[i] + (table[(i + 1) % table.len()] - table[i]) * f
    };
    let (lo, hi) = (turn - ahead.max(0.0), turn + ahead.max(0.0));
    // the least of a line of straight pieces is at an end or at a knot between them
    let mut least = at(lo).min(at(hi));
    let mut k = (lo / step).ceil();
    while k * step < hi {
        least = least.min(at(k * step));
        k += 1.0;
    }
    least
}

/// The toes' names in the model, in the walk's order: front, outer, inner, hind.
const TOE_NAMES: [&str; TOES] = ["F", "O", "I", "B"];

/// The HULL's `walker` extra of a model with three-segment legs.
#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct GaitRig {
    /// The joints' measured ranges, degrees.
    pub joints_deg: Joints,
    /// How far the arms rise (degrees) at each turn of the torso, every 5 degrees from 0.
    #[serde(default)]
    pub arm_up_deg: Vec<f32>,
    /// The left leg's measured points.
    #[serde(rename = "L")]
    pub left: LegPoints,
    /// The foot's sizes the walk keeps off the ground.
    #[serde(default)]
    pub foot: FootSizes,
}

/// The joints' ranges as the model's script writes them (`JOINTS`).
#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct Joints {
    /// The thigh on the hip, in the leg's plane.
    pub hip: [f32; 2],
    /// The thigh's turn about up (- turns it in).
    pub hip_yaw: [f32; 2],
    /// The shin on the thigh.
    pub knee: [f32; 2],
    /// The metatarsus on the shin.
    pub hock: [f32; 2],
    /// The foot on the metatarsus.
    pub ankle: [f32; 2],
    /// The little the foot rolls on the metatarsus.
    pub ankle_roll: [f32; 2],
    /// An arm on its shoulder: - raises it (the roof is `arm_up_deg`), + lowers it.
    pub arm: [f32; 2],
    /// Hock + ankle never under this.
    pub hock_ankle_min: f32,
    /// Hip + knee never over this.
    pub hip_knee_max: f32,
    /// How far the metatarsus leaves its rest line on the thigh.
    pub delta: [f32; 2],
    /// The thigh turned in stops lower.
    pub hip_turned_in: TurnedIn,
    /// The hind toe's lift under the piston.
    pub hind_toe_up: HindToe,
    /// Each toe's two hinges' ranges (+ lifts), by its name: F, O, I, B.
    pub toes: HashMap<String, [[f32; 2]; 2]>,
}

/// The thigh turned in past `yaw_under` degrees stops at `hip_min`.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
pub struct TurnedIn {
    /// The thigh's turn under which the rule holds.
    pub yaw_under: f32,
    /// The hip's least turn then.
    pub hip_min: f32,
}

/// The hind toe lifts `at_rest` degrees at most, less `less_per_ankle_deg` for every degree the ankle puts the toes down.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
pub struct HindToe {
    /// Its most lift with the ankle at rest.
    pub at_rest: f32,
    /// What each degree of the ankle takes off it.
    pub less_per_ankle_deg: f32,
}

/// A leg's points measured on the model, in the script's frame (x left, y back, z up; metres).
#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct LegPoints {
    /// Each toe's tip on the sole, by its name.
    pub tips: HashMap<String, [f32; 3]>,
}

/// Half the foot's hub across, half a toe across, the claw's nose ahead of its tip's point (metres).
#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
pub struct FootSizes {
    /// Half the foot's hub across.
    pub half: f32,
    /// Half a toe across.
    pub toe_half: f32,
    /// The claw's nose ahead of its tip's point.
    pub toe_nose: f32,
}

impl Default for FootSizes {
    /// The redrawn mech's (ratti_mech_nuovo.py `FOOT`), for a model that does not say.
    fn default() -> Self {
        Self { half: 0.30, toe_half: 0.12, toe_nose: 0.06 }
    }
}

/// A frame of the model and its place at rest.
type Frame = (Entity, Transform);

/// One leg's frames.
#[derive(Clone, Copy, Debug)]
pub struct LegFrames {
    /// Thigh, shin, metatarsus, foot.
    pub bones: [Frame; 4],
    /// Each toe's two pieces: front, outer, inner, hind.
    pub toes: [[Frame; 2]; TOES],
    /// The piston's rod (on the metatarsus) and its barrel (on the foot).
    pub piston: [Frame; 2],
}

/// A hull on three-segment legs: on the vehicle's root, the frames the pose moves and the walk's memory.
/// [`walk_new_mechs`] walks it each frame from where its root goes.
#[derive(Component)]
pub struct MechWalker {
    /// The legs as the model builds them (model units).
    pub rig: MechRig,
    /// The walk's memory.
    pub state: GaitState,
    /// The hull's frame: it faces the way the mech walks, upright.
    pub hull: Entity,
    /// The pelvis.
    pub pelvis: Frame,
    /// The torso (the model's TURRET), which the game turns to aim: the pelvis' swing is taken off it.
    pub torso: Option<Entity>,
    /// The torso's turn as the game last set it and as it was left here, to tell a frame the game did not set it.
    pub torso_was: Option<(Quat, Quat)>,
    /// Left, right.
    pub legs: [LegFrames; 2],
    /// The root's place last frame ...
    pub last: Option<Vec3>,
    /// ... the model's size in the world then ...
    pub scale: f32,
    /// ... and the root's heading, radians.
    pub yaw: f32,
    /// The heading the mech is drawn at and its rate: it follows the root's within a fifth of a second.
    pub heading: (f32, f32),
    /// The frames the aim turns, each with its rest: the left arm's pivot (the main gun's) and the right arm. `None`
    /// on a unit whose arms are not laid here.
    pub arms: [Option<Frame>; 2],
    /// The right arm's gun, which its recoil slides back.
    pub gun_r: Option<Frame>,
    /// The guns' height over the feet at rest (model units).
    pub gun_h: f32,
    /// How far the arms rise at each turn of the torso (degrees, every 5 from 0) and how far they lower (degrees).
    pub arm_up: Vec<f32>,
    /// See `arm_up`.
    pub arm_down: f32,
    /// The arms' roof at the torso's turn, eased (degrees), and its rate.
    pub roof: (f32, f32),
    /// How far each arm is drawn under where its gun aims (degrees): its roof stopped it.
    pub short_deg: [f32; 2],
    /// How far the worse foot was left from where the walk wanted it, last frame (metres, the world's).
    pub miss_m: f32,
    /// How far the pelvis had gone to its legs, last frame (metres, the world's).
    pub reach_m: f32,
    /// How far the deepest point of a standing foot's sole was under the drawn ground, last frame (metres, the
    /// world's; 0 when none was).
    pub sunk_m: f32,
    /// ... and which point it was ([`sole`]'s order: the toes' tips front, outer, inner, hind, then their pads).
    pub sunk_point: usize,
    /// The same of a lifted foot's sole (a step's corner it flew through).
    pub grazed_m: f32,
    /// The torso's two Jump Jets' nozzles on their gimbals.
    pub nozzles: [Option<Frame>; 2],
    /// The jets' mouths (`FX.jet.*`): the frame each rides on, its place in it, and whose it is (0 the torso's, 1 a
    /// calf's). The flame goes along the point's own +Z.
    pub flames: Vec<(Entity, Transform, usize)>,
    /// In the air of a jump last frame; the puffs of dust owed to the jets' wash and how many were made.
    pub air: bool,
    /// Which feet stood on the ground, last frame.
    pub down: [bool; 2],
    /// See `air`.
    pub wash: (f32, u32),
}

impl MechWalker {
    /// The walk of a model's three-segment legs, if it has them: the HULL's `walker` extra with `joints_deg`, and the
    /// nodes PELVIS, LEG.<L|R>.THIGH, .SHIN, .META, .FOOT, .TOE.<F|O|I|B>.<1|2>, .PISTON.ROD and .PISTON.CYL, spawned
    /// as the frames in `frames`, the hull's among them.
    pub fn of(p: &VehicleParts, frames: &HashMap<String, Entity>) -> Option<Self> {
        let data = p.gait.as_ref()?;
        let part = |n: &str| -> Option<Frame> { Some((*frames.get(n)?, p.parts.get(n)?.at)) };
        let pelvis = part("PELVIS")?;
        let leg = |s: &str| -> Option<LegFrames> {
            let f = |n: &str| part(&format!("LEG.{s}.{n}"));
            let mut toes = [[pelvis; 2]; TOES];
            for (k, name) in TOE_NAMES.iter().enumerate() {
                toes[k] = [f(&format!("TOE.{name}.1"))?, f(&format!("TOE.{name}.2"))?];
            }
            Some(LegFrames { bones: [f("THIGH")?, f("SHIN")?, f("META")?, f("FOOT")?], toes, piston: [f("PISTON.ROD")?, f("PISTON.CYL")?] })
        };
        let legs = [leg("L")?, leg("R")?];
        let rig = rig_of(data, pelvis.1.translation, &legs[0])?;
        // a part's height over the model's ground at rest: its own place and those of the parts it rides on
        let height = |n: &str| {
            let (mut y, mut at) = (0.0, Some(n.to_string()));
            while let Some(part) = at.as_ref().and_then(|k| p.parts.get(k)) {
                y += part.at.translation.y;
                at = part.parent.clone();
            }
            y
        };
        Some(Self {
            rig,
            state: default(),
            hull: *frames.get("HULL")?,
            pelvis,
            torso: frames.get("TURRET").copied(),
            torso_was: None,
            legs,
            last: None,
            scale: 0.0,
            yaw: 0.0,
            heading: (0.0, 0.0),
            arms: [frames.get(PIVOT).map(|e| (*e, Transform::IDENTITY)), part("ARM.R")],
            gun_r: part("GUN.R"),
            gun_h: height("GUN.L"),
            arm_up: data.arm_up_deg.clone(),
            arm_down: data.joints_deg.arm[1],
            roof: (0.0, 0.0),
            short_deg: [0.0; 2],
            miss_m: 0.0,
            reach_m: 0.0,
            sunk_m: 0.0,
            sunk_point: 0,
            grazed_m: 0.0,
            nozzles: [part("JET.1"), part("JET.2")],
            flames: p
                .fx
                .iter()
                .filter(|(name, ..)| name.starts_with(JET_FX))
                .filter_map(|(_, on, place)| {
                    let on = on.as_ref()?;
                    Some((*frames.get(on)?, *place, if on.starts_with("JET") { 0 } else { 1 }))
                })
                .collect(),
            air: false,
            down: [true; 2],
            wash: (0.0, 0),
        })
    }
}

/// The walk's rig from the model's extra, its pelvis' place on the hull and its left leg's frames at rest.
pub fn rig_of(data: &GaitRig, pelvis: Vec3, leg: &LegFrames) -> Option<MechRig> {
    let j = &data.joints_deg;
    let at = |f: &Frame| f.1.translation;
    let [ball, knee, hock, ankle] = leg.bones.map(|f| at(&f));
    let mut toes = [Toe { root: Vec3::ZERO, mid: Vec3::ZERO, tip: Vec3::ZERO, lim: [[0.0; 2]; 2] }; TOES];
    for (k, name) in TOE_NAMES.iter().enumerate() {
        let (root, mid) = (at(&leg.toes[k][0]), at(&leg.toes[k][1]));
        // the tip as the script measured it (x left, y back, z up) in the model's frame (y up, z forward)
        let [x, y, z] = *data.left.tips.get(*name)?;
        let tip = Vec3::new(x, z, -y) - (pelvis + ball + knee + hock + ankle + root + mid);
        toes[k] = Toe { root, mid, tip, lim: *j.toes.get(*name)? };
    }
    let limits = LegLimits { hip: j.hip, knee: j.knee, hock: j.hock, ankle: j.ankle, hock_ankle_min: j.hock_ankle_min, hip_knee_max: j.hip_knee_max, delta: j.delta };
    Some(MechRig::from_nodes(
        pelvis.y,
        ball,
        knee,
        hock,
        ankle,
        toes,
        at(&leg.piston[0]),
        at(&leg.piston[1]),
        limits,
        [j.hip_turned_in.yaw_under, j.hip_turned_in.hip_min],
        j.hip_yaw,
        j.ankle_roll[1],
        [j.hind_toe_up.at_rest, j.hind_toe_up.less_per_ankle_deg],
        data.foot.half,
        data.foot.toe_half,
        data.foot.toe_nose,
    ))
}

/// What the walks have cost since the start: microseconds in all, and how many mechs' frames they were.
#[derive(Resource, Clone, Copy, Debug, Default)]
pub struct WalkCost {
    /// Microseconds.
    pub us: f64,
    /// Mechs walked, a frame each.
    pub walks: u32,
}

/// The cycles the redrawn mech walks with (config/mech_gait.toml).
#[derive(Resource, Clone, Debug)]
pub struct MechGaits(pub Gaits);

impl MechGaits {
    /// The cycles the game was built with.
    pub fn shipped() -> Self {
        Self(Gaits::from_toml(include_str!("../../config/mech_gait.toml")).expect("the shipped config/mech_gait.toml reads"))
    }
}

/// The cycles from the game's folder; where the file is missing or wrong, the ones the game was built with (and the
/// fault is said).
fn load_gaits() -> Gaits {
    let shipped = || MechGaits::shipped().0;
    let cwd = std::env::current_dir().unwrap_or_default();
    let exe = std::env::current_exe().ok();
    let Some(path) = crate::config::find_config(&cwd, exe.as_deref().and_then(std::path::Path::parent), |p| p.exists()) else { return shipped() };
    let path = crate::config::game_root(&path).join("config/mech_gait.toml");
    match std::fs::read_to_string(&path).map_err(|e| e.to_string()).and_then(|t| Gaits::from_toml(&t)) {
        Ok(g) => g,
        Err(e) => {
            warn!("{}: {e}; il mech cammina coi cicli di fabbrica", path.display());
            shipped()
        }
    }
}

/// The redrawn mech's walk in the game.
pub struct MechWalkPlugin;

impl Plugin for MechWalkPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(MechGaits(load_gaits()))
            .init_resource::<WalkCost>()
            .add_plugins(super::mech_film::MechFilmPlugin)
            // after whoever sets a walker's root this frame (the player's hull, a Rats' vehicle): the walk reads where
            // the root is now, and how far it went in this frame's time
            .add_systems(Update, walk_new_mechs.after(rig_tank).after(super::tank_view::pose_tank_model).after(crate::horde::view::sync).after(super::vehicle_model::raise_arms).before(super::plumes::GatherPlumes));
    }
}


/// The bed under the water at (x, z), metres: the top of the ground under it; `None` where there is no water (or no
/// map there).
pub fn bed(map: &crate::world::VoxelMap, p: Vec2) -> Option<f32> {
    let [nx, _, nz] = map.world.dims();
    let (ix, iz) = ((p.x / map.voxel_m).floor(), (p.y / map.voxel_m).floor());
    if ix < 0.0 || iz < 0.0 || ix >= nx as f32 || iz >= nz as f32 {
        return None;
    }
    let (ground, top) = map.column(ix as usize, iz as usize);
    (top > ground).then(|| f32::from(ground) * map.voxel_m)
}

/// The ground read on a grid `cell` metres fine and eased across it, so voxel steps and rubble are slopes to the feet.
fn eased(ground: &dyn Fn(Vec2) -> f32, p: Vec2, cell: f32) -> f32 {
    let q = p / cell;
    let (c, f) = (q.floor(), q - q.floor());
    let h = |dx: f32, dz: f32| ground((c + Vec2::new(dx, dz)) * cell);
    let (a, b) = (h(0.0, 0.0) + (h(1.0, 0.0) - h(0.0, 0.0)) * f.x, h(0.0, 1.0) + (h(1.0, 1.0) - h(0.0, 1.0)) * f.x);
    a + (b - a) * f.y
}

/// Each frame, after the hull has settled: every mech on three-segment legs walks (src/presentation/mech_gait.rs). Its
/// body is where its root is, heading as it heads (eased: [`MechWalker::heading`]); its feet stand on the drawn
/// ground. The pose sets the hull's frame upright on the eased heading, the pelvis in it, and turns the legs, the
/// toes and the pistons from their rest; the pelvis' swing is taken off the torso, which keeps facing where it aims.
///
/// The player's mech lays its arms here too: each on its own gun's elevation (the right arm's own weapon's, when it
/// has one), the torso's lean taken off so the barrel points where the gun aims, under the roof the torso's turn
/// leaves it ([`arm_roof`]: never the legs' pose, or the guns would nod at every stride); the right gun slides back
/// with its own recoil; and the tank's muzzles are told the height the guns are drawn at ([`TankRig::lift`]).
#[allow(clippy::type_complexity)]
pub fn walk_new_mechs(
    time: Res<Time>,
    gaits: Res<MechGaits>,
    cfg: Res<GameConfig>,
    (own, map, ramps): (Option<Res<super::vehicle_model::WalkGround>>, Option<Res<crate::world::VoxelMap>>, Option<Res<super::ramps::RampField>>),
    (guns, right, fleet): (Query<&crate::systems::gunnery::Gun, With<crate::systems::tank::Tank>>, Option<Res<crate::systems::mech::MechArms>>, Option<Res<crate::horde::Fleet>>),
    mut walkers: Query<(Entity, &mut MechWalker, &Transform, Option<&mut super::vehicle_model::TankRig>, Option<&crate::horde::view::VehBox>)>,
    globals: Query<&GlobalTransform, Without<MechWalker>>,
    mut parts: Query<&mut Transform, Without<MechWalker>>,
    parents: Query<&ChildOf>,
    (mut asked, mut puffs, mut cost, mut steps): (Option<ResMut<super::plumes::Asked>>, Option<ResMut<Fx>>, ResMut<WalkCost>, Option<ResMut<Messages<super::sound::Footfall>>>),
) {
    // the frame's whole length for the walk (the root has moved for all of it), a tenth of a second of it at most
    // for what only eases
    let span = time.delta_secs();
    let dt = span.min(0.1);
    if span <= 0.0 {
        return;
    }
    let started = std::time::Instant::now();
    cost.walks += walkers.iter().len() as u32;
    for (root_e, mut w, root_local, rig, unit) in &mut walkers {
        let w = &mut *w;
        // its jump, as the game flies it: the player's mech's, a Rats' mech's
        let flown = match unit {
            Some(u) => fleet.as_deref().and_then(|f| f.kit.jump_of(u.0)),
            None => right.as_deref().filter(|_| rig.is_some()).and_then(|a| a.jump_state()),
        };
        let jump = flown.and_then(|j| match j.phase {
            JumpPhase::Crouch => Some(Leap::Crouch(j.frac)),
            JumpPhase::Flight => Some(Leap::Flight(j.frac)),
            JumpPhase::Land => Some(Leap::Land(j.frac)),
            JumpPhase::Idle => None,
        });
        // Where the root is this frame: its own Transform, set earlier in the frame by whoever draws its hull, on its
        // parent's place if it has one. Its GlobalTransform is the frame before's until this frame ends, and a place
        // of the frame before over this frame's length is a wrong speed whenever two frames are not as long: the walk
        // then changed pace from a frame to the next and put its feet down from mid air (Puntamento's measures in
        // play, 2026-12-25: a foot 1.9 m off in a frame).
        let root = parents.get(root_e).ok().and_then(|p| globals.get(p.parent()).ok()).map_or_else(|| GlobalTransform::from(*root_local), |g| g.mul_transform(*root_local));
        let (_, rot, at) = root.to_scale_rotation_translation();
        let fwd = rot * Vec3::Z;
        let yaw = fwd.x.atan2(fwd.z);
        // the model's size in the world: the hull frame's scale (the player's tank draws its model scaled)
        let s = globals.get(w.hull).map_or(1.0, |g| g.scale().y).max(1e-3);
        // a new place (spawned, a new map), a new size (the frame after it is spawned, its scale is known) or a new
        // heading faster than a hull turns (put down facing one way, then turned to its foe at once): it stands there
        // afresh, still
        let spun = crate::systems::tank::ang_diff(w.yaw, yaw).abs() > gaits.0.tune.fresh_turn_rad_s * span;
        let fresh = w.last.is_none_or(|p| jump.is_none() && (at - p).length() > 3.0) || (s - w.scale).abs() > 1e-3 * s || (jump.is_none() && spun);
        if fresh {
            w.state = default();
            w.heading = (yaw, 0.0);
        }
        let was = if fresh { at } else { w.last.unwrap_or(at) };
        (w.last, w.scale, w.yaw) = (Some(at), s, yaw);
        // the walk in the model's own metres
        let cell = gaits.0.tune.ground_cell_m;
        let (up, down) = (gaits.0.tune.ground_up_m, gaits.0.tune.ground_down_m);
        let true_ground = |p: Vec2| {
            let y = walk_ground(own.as_deref(), map.as_deref(), ramps.as_deref(), at.y, p);
            // in a ford the feet stand on the bed, not on the water
            let y = match (own.as_deref(), map.as_deref()) {
                (None, Some(m)) => bed(m, p).map_or(y, |b| y.min(b)),
                _ => y,
            };
            // a wall beside it is not ground to step on, nor a pit a place to reach into
            footing(y, at.y, up, gaits.0.tune.ground_fade_m, down)
        };
        // eased for the feet's way and the body, itself for the standing soles
        let ground = |p: Vec2| eased(&true_ground, p * s, cell) / s;
        let floor = |p: Vec2| true_ground(p * s) / s;
        // a long frame (a hitch) is walked in pieces no longer than `frame_max_s`, the root on its way from where it
        // was: the walk's springs are not asked a step they cannot take
        let pieces = (span / gaits.0.tune.frame_max_s.max(1e-3)).ceil().clamp(1.0, 8.0) as u32;
        let (mut h, mut hv) = w.heading;
        let mut pose = MechPose::default();
        for k in 1..=pieces {
            let (now, piece) = (was.lerp(at, k as f32 / pieces as f32), span / pieces as f32);
            let to = h + crate::systems::tank::ang_diff(h, yaw);
            spring(&mut h, &mut hv, to, 1.0 / 0.07, piece);
            pose = match jump {
                Some(j) => leap_on(&w.rig, &gaits.0, &mut w.state, Vec2::new(now.x, now.z) / s, now.y / s, h, None, piece, &ground, &floor, j),
                None => walk_on(&w.rig, &gaits.0, &mut w.state, Vec2::new(now.x, now.z) / s, h, None, piece, &ground, &floor),
            };
        }
        w.heading = (h, hv);
        // a foot set down walking, told to the sounds (not a jump's landing: the jump's state tells that)
        let down = [pose.legs[0].planted, pose.legs[1].planted];
        for i in 0..2 {
            if down[i] && !w.down[i] && jump.is_none() && !fresh && let Some(steps) = steps.as_deref_mut() {
                steps.write(super::sound::Footfall { at: pose.legs[i].place.xz() * s, speed_mps: pose.v.abs() * s });
            }
        }
        w.down = down;
        w.miss_m = pose.legs.iter().map(|l| l.miss).fold(0.0, f32::max) * s;
        w.reach_m = pose.reach.length() * s;
        // the drawn ground itself (its ramps, its voxels' tops, a ford's bed), not eased
        let drawn = |p: Vec2| {
            let y = walk_ground(own.as_deref(), map.as_deref(), ramps.as_deref(), at.y, p);
            match (own.as_deref(), map.as_deref()) {
                (None, Some(m)) => bed(m, p).map_or(y, |b| y.min(b)),
                _ => y,
            }
        };
        let under = |stands: bool| {
            let legs = pose.legs.iter().enumerate().filter(|(_, l)| l.planted == stands);
            let points = legs.flat_map(|(i, l)| sole(&w.rig, i, l).into_iter().enumerate());
            points.map(|(n, q)| (drawn(q.xz() * s) - q.y * s, n)).fold((0.0, 0), |a, b| if b.0 > a.0 { b } else { a })
        };
        ((w.sunk_m, w.sunk_point), (w.grazed_m, _)) = (under(true), under(false));
        let level = Quat::from_rotation_y(-h);
        if let Ok(mut t) = parts.get_mut(w.hull) {
            t.translation = Vec3::ZERO;
            t.rotation = rot.inverse() * Quat::from_rotation_y(h);
        }
        let pelvis_rot = level * pose.pelvis_rot * w.pelvis.1.rotation;
        if let Ok(mut t) = parts.get_mut(w.pelvis.0) {
            t.translation = level * (pose.pelvis_at - at / s);
            t.rotation = pelvis_rot;
        }
        let mut torso_rot = Quat::IDENTITY;
        if let Some(mut t) = w.torso.and_then(|e| parts.get_mut(e).ok()) {
            // what the game set this frame (a frame it did not, the turn is still the one left here)
            let aim = match w.torso_was {
                Some((aim, left)) if t.rotation == left => aim,
                _ => t.rotation,
            };
            t.rotation = Quat::from_rotation_y(-(pose.pelvis_yaw - h)) * aim;
            w.torso_was = Some((aim, t.rotation));
            torso_rot = t.rotation;
        }
        // The player's mech's arms and muzzles.
        if let (Some(mut rig), Ok(gun)) = (rig, guns.single()) {
            let tune = &gaits.0.tune;
            // the torso in the hull's frame (upright on the eased heading): how far its nose is up, how far it is
            // turned off the legs' line
            let nose = pelvis_rot * torso_rot * Vec3::Z;
            let (lean, turn) = (nose.y.clamp(-1.0, 1.0).asin(), nose.x.atan2(nose.z).to_degrees());
            let roof = arm_roof(&w.arm_up, turn, tune.arm_roof_ahead_deg);
            if fresh {
                w.roof = (roof, 0.0);
            } else {
                spring(&mut w.roof.0, &mut w.roof.1, roof, tune.arm_roof_k, dt);
            }
            // eased, but never over what this very turn leaves, nor under how far the arms lower
            let low = -w.arm_down.to_radians();
            let top = w.roof.0.min(arm_roof(&w.arm_up, turn, 0.0)).to_radians().max(low);
            let m = &cfg.tank_model;
            let right_gun = right.as_deref().filter(|a| a.weapon.is_some()).and_then(|a| a.gun.as_ref().zip(a.cfg.as_ref()));
            for (i, el) in [gun.elev, right_gun.map_or(gun.elev, |(g, _)| g.elev)].into_iter().enumerate() {
                let want = el.clamp(-m.depress_deg.to_radians(), m.elev_max_deg.to_radians()) - lean;
                let drawn = want.min(top).max(low);
                w.short_deg[i] = (want - drawn).to_degrees();
                if let Some((e, rest)) = w.arms[i]
                    && let Ok(mut t) = parts.get_mut(e)
                {
                    t.rotation = rest.rotation * Quat::from_rotation_x(-drawn);
                }
            }
            if let (Some((e, rest)), Some((g, c))) = (w.gun_r, right_gun)
                && let Ok(mut t) = parts.get_mut(e)
            {
                t.translation.z = rest.translation.z - g.recoil * c.gun.recoil_m / s;
            }
            // the guns' height as drawn, over the height the game gives a tank's muzzle
            rig.lift = (w.gun_h + pose.pelvis_at.y - at.y / s - w.rig.pelvis_h) * s - cfg.gun.muzzle_y_m;
        }
        for (i, leg) in w.legs.iter().enumerate() {
            let l = &pose.legs[i];
            for ((e, rest), q) in leg.bones.iter().zip([l.thigh, l.shin, l.meta, l.foot]) {
                if let Ok(mut t) = parts.get_mut(*e) {
                    t.rotation = rest.rotation * q;
                }
            }
            for (k, toe) in leg.toes.iter().enumerate() {
                let axis = w.rig.toe_axis(i, k);
                for ((e, rest), turn) in toe.iter().zip(l.toes[k]) {
                    if let Ok(mut t) = parts.get_mut(*e) {
                        t.rotation = rest.rotation * Quat::from_axis_angle(axis, turn);
                    }
                }
            }
            for ((e, rest), q) in leg.piston.iter().zip([l.rod, l.cyl]) {
                if let Ok(mut t) = parts.get_mut(*e) {
                    t.rotation = rest.rotation * q;
                }
            }
        }
        // ---- the Jump Jets: the torso's nozzles turned, a flame in each mouth, the dust blown from under them
        for (e, rest) in w.nozzles.iter().flatten() {
            if let Ok(mut t) = parts.get_mut(*e) {
                t.rotation = rest.rotation * Quat::from_rotation_x(pose.nozzle.to_radians());
            }
        }
        let tune = &gaits.0.jump;
        let landed = w.air && matches!(jump, Some(Leap::Land(_)));
        w.air = matches!(jump, Some(Leap::Flight(_)));
        let dust = |fx: &mut Fx, n: u32, p: Vec2, out: Vec2, size: f32| {
            if fx.puffs.len() >= cfg.fx.max {
                return;
            }
            let y = true_ground(p);
            let col = map.as_deref().map_or(fx::GROUND_COL, |m| fx::ground_col(m, Vec3::new(p.x, y, p.y)));
            let k = 0.7 + 0.6 * roll(n.wrapping_mul(7) + 3);
            fx.puffs.push(Puff { kind: Kind::Smoke, at: Vec3::new(p.x, y + 0.05, p.y), t: 0.0, life: WASH_LIFE_S * k, s: size * k, rise: WASH_RISE_M, col, heat: 0.0, v: out });
        };
        if landed && let Some(fx) = puffs.as_deref_mut() {
            // where it comes down: a ring of dust thrown out from under its feet
            for n in 0..tune.land_puffs {
                let a = (n as f32 + roll(w.wash.1 + n as u32)) / tune.land_puffs.max(1) as f32 * std::f32::consts::TAU;
                let out = Vec2::new(a.sin(), a.cos());
                dust(fx, w.wash.1 + n as u32, Vec2::new(at.x, at.z) + out * (w.rig.foot_x() * s), out * tune.land_mps, tune.land_size_m * s);
            }
            w.wash.1 += tune.land_puffs as u32;
        }
        if pose.jets > 0.01 {
            // a frame's place in the world this frame: its own and its parents' places up to the root's
            let world = |mut e: Entity| -> Option<bevy::math::Affine3A> {
                let mut m = bevy::math::Affine3A::IDENTITY;
                for _ in 0..16 {
                    if e == root_e {
                        return Some(root_local.compute_affine() * m);
                    }
                    m = parts.get(e).ok()?.compute_affine() * m;
                    e = parents.get(e).ok()?.parent();
                }
                None
            };
            let now = time.elapsed_secs();
            let mut flames = Vec::new();
            let mut blown = Vec::new();
            for (n, (e, place, kind)) in w.flames.iter().enumerate() {
                let Some(m) = world(*e).map(|m| m * place.compute_affine()) else { continue };
                let (mouth, way) = (Vec3::from(m.translation), m.transform_vector3(Vec3::Z).normalize_or(Vec3::NEG_Y));
                jet_flame(&mut flames, tune, mouth, way, pose.jets, *kind, s, now, n as f32 * 3.7);
                // where its fire meets the ground, if the ground is near
                let over = mouth.y - true_ground(mouth.xz());
                if way.y < -0.2 && over < tune.wash_m * s {
                    blown.push((mouth.xz() + way.xz() * (over.max(0.0) / -way.y), 1.0 - (over / (tune.wash_m * s)).clamp(0.0, 1.0)));
                }
            }
            if let Some(a) = asked.as_deref_mut() {
                a.0.push((at, flames));
            }
            if let Some(fx) = puffs.as_deref_mut() {
                for (p, near) in blown {
                    w.wash.0 += tune.wash_per_s * pose.jets * near * dt;
                    while w.wash.0 >= 1.0 {
                        w.wash.0 -= 1.0;
                        w.wash.1 += 1;
                        let a = roll(w.wash.1) * std::f32::consts::TAU;
                        let out = Vec2::new(a.sin(), a.cos());
                        dust(fx, w.wash.1, p + out * 0.3, out * tune.wash_mps * (0.5 + 0.5 * near), tune.wash_size_m * s);
                    }
                }
            }
        }
    }
    cost.us += started.elapsed().as_secs_f64() * 1e6;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_jets_flame_runs_from_its_mouth_along_its_way_and_grows_with_its_fire() {
        // Arrange: the shipped jump, a torso's mouth 3 m up looking down and back
        let tune = Gaits::from_toml(include_str!("../../config/mech_gait.toml")).expect("config/mech_gait.toml reads").jump;
        let (mouth, way) = (Vec3::new(1.0, 3.0, 2.0), Vec3::new(0.0, -0.8, -0.6));
        let flame = |fire: f32, kind: usize, t: f32| {
            let mut out = Vec::new();
            jet_flame(&mut out, &tune, mouth, way, fire, kind, 1.0, t, 0.0);
            out
        };
        let length = |f: &[crate::presentation::plumes::Plume]| f.iter().map(|p| p.seg.length()).sum::<f32>();
        // Act
        let full = flame(1.0, 0, 0.3);
        // Assert: strokes (never a column or a ball) end to end from the mouth along the way, wider and cooler to the tip
        assert_eq!(full.len(), FLAME.len());
        assert_eq!(full[0].base, mouth);
        for w in full.windows(2) {
            assert!((w[0].base + w[0].seg).distance(w[1].base) < 1e-5 && w[1].r > w[0].r && w[1].heat < w[0].heat);
        }
        assert!(full.iter().all(|p| p.seg != Vec3::ZERO && !p.ball && p.seg.normalize().distance(way) < 1e-4));
        // its length is the data's, within its flicker, whenever it is looked at; a calf's is shorter; lighting, shorter
        for k in 0..40 {
            let l = length(&flame(1.0, 0, k as f32 * 0.013));
            assert!((l / tune.flame_m[0] - 1.0).abs() <= tune.flicker_k + 1e-4, "at {k}: {l} m");
        }
        assert!(length(&flame(1.0, 1, 0.3)) < length(&full));
        assert!(length(&flame(0.3, 0, 0.3)) < length(&full) * 0.6);
    }

    /// A table of four turns, a quarter apart: the arms rise 38 degrees but with the torso turned right back, 24.
    const TABLE: [f32; 4] = [38.0, 38.0, 24.0, 38.0];

    #[test]
    fn the_arms_roof_is_read_between_the_tables_turns_and_round_the_circle() {
        assert_eq!(arm_roof(&TABLE, 0.0, 0.0), 38.0);
        assert_eq!(arm_roof(&TABLE, 180.0, 0.0), 24.0);
        assert!((arm_roof(&TABLE, 135.0, 0.0) - 31.0).abs() < 1e-4, "half way between two turns, half way between their roofs");
        assert!((arm_roof(&TABLE, -135.0, 0.0) - 31.0).abs() < 1e-4, "a turn to the right is read round the circle");
        assert_eq!(arm_roof(&TABLE, 725.0, 0.0), 38.0);
    }

    #[test]
    fn the_arms_roof_is_the_least_near_the_torsos_turn() {
        assert_eq!(arm_roof(&TABLE, 135.0, 45.0), 24.0, "the low turn is within reach: the arms are down already");
        assert_eq!(arm_roof(&TABLE, 350.0, 20.0), 38.0, "across the circle's start nothing is low");
        assert!((arm_roof(&TABLE, 100.0, 10.0) - arm_roof(&TABLE, 110.0, 0.0)).abs() < 1e-4, "towards the low turn the reach's far end is the least");
    }

    #[test]
    fn a_model_without_a_table_leaves_the_arms_free() {
        assert_eq!(arm_roof(&[], 40.0, 8.0), NO_ROOF_DEG);
    }

    /// The redrawn mech's `walker` extra as its script writes it (tools/asset-pipeline/modelli/mano_src/
    /// ratti_mech_nuovo.py), the points the game does not read left out.
    const NEW: &str = concat!(
        r#"{"rig":2,"joints_deg":{"hip":[-42,55],"hip_yaw":[-43,38],"hip_roll":[-18,8],"knee":[-37,43],"hock":[-31,58],"#,
        r#""ankle":[-49,18],"ankle_roll":[-4,4],"hock_ankle_min":-46,"hip_knee_max":76,"delta":[-40,60],"torso":"free","#,
        r#""hip_turned_in":{"yaw_under":-8,"hip_min":-36},"hind_toe_up":{"at_rest":27,"less_per_ankle_deg":1.15},"#,
        r#""arm":[-45,10],"jet":[-67,9],"toes":{"F":[[-47,61],[-18,20]],"O":[[-47,37],[-18,20]],"I":[[-47,37],[-18,"#,
        r#"20]],"B":[[-42,27],[-18,20]]}},"arm_up_deg":[38,38,34,29,25,24,24,28,38,38,38,38,38,38,38,38,38,38,38,38,38,"#,
        r#"38,38,38,38,38,38,38,38,35,24,24,22,20,18,17,29,30,31,28,25,24,24,28,38,38,38,38,38,38,38,38,38,38,38,38,38,"#,
        r#"22,17,17,17,17,19,23,29,28,24,24,25,29,34,38],"foot":{"half":0.3,"toe_half":0.12,"toe_nose":0.06},"#,
        r#""L":{"tips":{"F":[1.4403,-1.314,0.0],"O":[2.1765,-1.0748,0.0],"I":[0.704,-1.0748,0.0],"B":[1.4403,0.9181,"#,
        r#"0.0]}}}"#,
    );
    /// The first mech's: legs of two pieces and their limits.
    const FIRST: &str = r#"{"L":{"hip":[1.222,0.064,1.986],"knee":[1.222,1.068,1.41],"ankle":[1.222,0.214,0.449]},"limits_deg":{"hip":[-60,60]}}"#;

    #[test]
    fn the_mechs_extra_reads_and_the_first_mechs_is_not_taken_for_it() {
        let new: GaitRig = serde_json::from_str(NEW).expect("the redrawn mech's extra reads");
        assert_eq!(new.joints_deg.hip, [-42.0, 55.0]);
        assert_eq!(new.joints_deg.arm, [-45.0, 10.0]);
        assert_eq!(new.arm_up_deg.len(), 72, "a roof every 5 degrees round the torso's turn");
        assert_eq!(new.left.tips.len(), TOES);
        assert_eq!(new.foot, FootSizes::default());
        assert!(TOE_NAMES.iter().all(|k| new.joints_deg.toes.contains_key(*k) && new.left.tips.contains_key(*k)));
        assert!(serde_json::from_str::<GaitRig>(FIRST).is_err(), "the first mech's extra is no leg of three pieces");
    }

    #[test]
    fn the_walks_rig_is_made_from_the_extra_and_the_frames_at_rest() {
        // the left leg's nodes where the model has them (metres, each on the one before)
        let new: GaitRig = serde_json::from_str(NEW).unwrap();
        let at = |x: f32, y: f32, z: f32| (Entity::PLACEHOLDER, Transform::from_xyz(x, y, z));
        let pelvis = Vec3::new(0.0, 2.35495, 0.0);
        let toe = |root: Frame, mid: Frame| [root, mid];
        let leg = LegFrames {
            bones: [at(0.9215, 0.0, 0.00341), at(0.51877, -0.61945, 0.75939), at(0.0, -0.70137, -1.48635), at(0.0, -0.68259, 0.78498)],
            toes: [
                toe(at(0.0, -0.22355, 0.34812), at(0.0, 0.004266, 0.40102)),
                toe(at(0.20462, -0.22355, 0.28164), at(0.23572, 0.004266, 0.32444)),
                toe(at(-0.20462, -0.22355, 0.28164), at(-0.23572, 0.004266, 0.32444)),
                toe(at(0.0, -0.22355, -0.34812), at(0.0, 0.004266, -0.21502)),
            ],
            piston: [at(0.0, -0.23038, -0.11092), at(0.0, -0.0529, -0.28328)],
        };
        let rig = rig_of(&new, pelvis, &leg).expect("the rig is made");
        assert!((rig.pelvis_h - 2.35495).abs() < 1e-5);
        assert!((rig.foot_x() - 1.44027).abs() < 1e-3, "the foot stands the hip's ball and the leg's plane out: {}", rig.foot_x());
        // each toe's tip rests on the ground: its height over the model's ground, from the measured tip, is nothing
        for (k, t) in rig.toes.iter().enumerate() {
            let tip_y = pelvis.y + leg.bones.iter().map(|f| f.1.translation.y).sum::<f32>() + t.root.y + t.mid.y + t.tip.y;
            assert!(tip_y.abs() < 0.02, "toe {k}'s tip stands {tip_y} m off the ground");
        }
    }
}
