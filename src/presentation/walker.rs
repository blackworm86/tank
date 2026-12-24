//! The mech's walk (design/ratti-nuove-unita.md §1.1, the director 2026-12-23: «deve essere fluida, con camminata a
//! velocità bassa e alta, deve adattarsi alle curve che fa il giocatore e al terreno»), as a pure function: the body's
//! place, heading, speed and turn, the jump's phase and the ground in; the legs' and the pelvis' pose out
//! ([`walk`]). Nothing here reads the world, so tests/walker.rs walks it on made-up ground.
//!
//! How it walks (the approved proposal, point by point):
//! - the step follows the true speed: slow, short slow steps; fast, long strides with more spring; the length and the
//!   time of a step change smoothly with the speed, so starting, braking and backing up never jump;
//! - a planted foot stays where it was set: it is fixed in the world until it lifts, and the legs reach it
//!   ([`LegPose`], two bones in the leg's plane); only a joint at its limit lets it slip, and the tests hold that under
//!   5 cm;
//! - in a turn each foot steps to where its place on the turning body will be, so the outer one steps longer, and
//!   each foot turns a little at every step; standing, a turn is walked in small steps of at most
//!   [`WalkTune::turn_step`];
//! - each foot is set at the ground's true height and takes its slope; the pelvis rises, sinks and leans with the feet,
//!   so the mech stands on slopes, steps, rubble and craters; the torso rides on the pelvis and aims freely;
//! - the jump: legs bent before, gathered in flight, a spring at the landing.
//!
//! Frames: the model's (glTF): x across (the mech's left +), y up, z forward (the guns' muzzles at +z). The joints'
//! angles are turns from the model's rest pose, glTF axes, x pitch (+ lifts what is behind the joint), y the turn,
//! z the roll, kept inside the model's limits ([`Limits`], the HULL's `walker` extra).

use bevy::math::{EulerRot, Quat, Vec2, Vec3};
use serde::Deserialize;

/// A joint's free ranges, degrees, about glTF's x (pitch), y (turn) and z (roll); `None` where it does not turn.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
pub struct Range3 {
    /// Pitch, degrees.
    pub x: [f32; 2],
    /// Turn, degrees.
    #[serde(default)]
    pub y: Option<[f32; 2]>,
    /// Roll, degrees.
    #[serde(default)]
    pub z: Option<[f32; 2]>,
}

/// The legs' joints' free ranges (the HULL's `walker.limits_deg`, measured on the model: nothing enters anything
/// inside them).
#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
pub struct Limits {
    /// The hip.
    pub hip: Range3,
    /// The knee (pitch only).
    pub knee: Range3,
    /// The ankle (its pitch with the foot on the ground).
    pub ankle: Range3,
}

impl Default for Limits {
    /// The model's measured ranges (design/ratti-nuove-unita.md §5).
    fn default() -> Self {
        Self {
            hip: Range3 { x: [-95.0, 45.0], y: Some([-20.0, 25.0]), z: Some([-40.0, 30.0]) },
            knee: Range3 { x: [-40.0, 120.0], y: None, z: None },
            ankle: Range3 { x: [-40.0, 25.0], y: Some([-85.0, 85.0]), z: Some([-30.0, 30.0]) },
        }
    }
}

/// The mech's legs as the model builds them: the pelvis on the hull, each thigh on the pelvis at its hip, the shin
/// on the thigh at the knee, the foot on the shin at the ankle (their places at rest, metres, model frame), the
/// ankle's height over the sole, the joints' ranges.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WalkerRig {
    /// The pelvis' place on the hull.
    pub pelvis: Vec3,
    /// Each hip on the pelvis, left then right.
    pub hip: [Vec3; 2],
    /// The knee on the thigh (the same both sides).
    pub knee: Vec3,
    /// The ankle on the shin.
    pub ankle: Vec3,
    /// The ankle over the sole, metres.
    pub ankle_h: f32,
    /// The joints' ranges.
    pub limits: Limits,
}

impl WalkerRig {
    /// The rig from the model's nodes at rest (each on its parent: the pelvis on the hull, a thigh on the pelvis, the
    /// shin on the thigh, the foot on the shin; the right leg mirrors the left) and the HULL's limits. The ankle's
    /// height is its rest height over the hull's origin, which stands on the ground.
    pub fn from_nodes(pelvis: Vec3, hip_l: Vec3, hip_r: Vec3, knee: Vec3, ankle: Vec3, limits: Limits) -> Self {
        Self { pelvis, hip: [hip_l, hip_r], knee, ankle, ankle_h: (pelvis + hip_l + knee + ankle).y, limits }
    }

    /// The rig `s` times bigger (a model drawn at a scale): lengths scale, the joints' ranges do not.
    pub fn scaled(&self, s: f32) -> Self {
        Self { pelvis: self.pelvis * s, hip: [self.hip[0] * s, self.hip[1] * s], knee: self.knee * s, ankle: self.ankle * s, ankle_h: self.ankle_h * s, limits: self.limits }
    }

    /// The thigh's and the shin's lengths, metres.
    pub fn lengths(&self) -> (f32, f32) {
        (self.knee.length(), self.ankle.length())
    }

    /// The ankle's place on the hull at rest, side `i` (0 left, 1 right).
    pub fn ankle_rest(&self, i: usize) -> Vec3 {
        self.pelvis + self.hip[i] + self.knee + self.ankle
    }
}

/// How the walk is tuned (a look, not a rule of play): step lengths and times, lifts, springs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WalkTune {
    /// A step's length (metres) at no speed, what each m/s adds, and its most.
    pub step_min: f32,
    /// See `step_min`.
    pub step_per_mps: f32,
    /// See `step_min`.
    pub step_max: f32,
    /// A step's time (seconds): never shorter than this (fast) ...
    pub time_min: f32,
    /// ... nor longer than this (slow).
    pub time_max: f32,
    /// A foot lifts this high (metres) for no step, plus `lift_k` of the step's length.
    pub lift_min: f32,
    /// See `lift_min`.
    pub lift_k: f32,
    /// The pelvis' spring at each step (metres) at no speed, plus `bob_k` of the step's length.
    pub bob_min: f32,
    /// See `bob_min`.
    pub bob_k: f32,
    /// Standing, a foot steps back home when it is this far off (metres) ...
    pub settle_m: f32,
    /// ... or turned this much (radians).
    pub settle_rad: f32,
    /// A step turns a foot at most this much (radians).
    pub turn_step: f32,
    /// A planted foot stays within this far (metres) before or behind its place along the way it walks: the ankle's
    /// pitch reaches its limits beyond (−40° behind, +25° before, the model's ranges); a step lands at most this far
    /// ahead and ends before the other foot gets this far behind.
    pub reach: f32,
    /// A lifted foot's aim follows the body at most this fast (m/s, rad/s), so a sudden turn or stop never jerks it.
    pub aim_mps: f32,
    /// See `aim_mps`.
    pub aim_rad_s: f32,
    /// On the ground, the body's height changing more than this in a frame (metres) is a snap onto a voxel, not a
    /// climb: the pelvis takes it up.
    pub snap_m: f32,
    /// A lifted foot's aim stops moving this far through its step (0 to 1): then it comes down onto the true ground
    /// there.
    pub aim_settle: f32,
    /// The ground is read on a grid this fine (metres) where things must move smoothly over it.
    pub ground_cell: f32,
    /// A planted foot steps when its ankle comes this near its limit (degrees).
    pub ankle_margin: f32,
    /// A step takes at most this share of the time a planted foot can stand (see [`step_of`]).
    pub duty: f32,
    /// How quickly a step's pace follows what it is asked (1/s).
    pub pace_k: f32,
    /// How quickly a lifted foot's aim follows its place (1/s): its path bends smoothly when the body's speed
    /// changes.
    pub aim_k: f32,
    /// The pelvis follows its height and lean with this stiffness (1/s, critically damped).
    pub pelvis_k: f32,
    /// The pelvis leans with the feet's height difference and the slope by this share ...
    pub lean_k: f32,
    /// ... at most this much (radians).
    pub lean_max: f32,
    /// The jump: how low the pelvis crouches before it (metres) ...
    pub crouch_m: f32,
    /// ... how high the feet are gathered in flight (metres over their rest) ...
    pub tuck_m: f32,
    /// ... and how deep the landing's spring goes (metres).
    pub land_m: f32,
}

impl Default for WalkTune {
    fn default() -> Self {
        Self {
            step_min: 0.35,
            step_per_mps: 0.3,
            step_max: 1.44,
            time_min: 0.3,
            time_max: 0.7,
            lift_min: 0.14,
            lift_k: 0.14,
            bob_min: 0.03,
            bob_k: 0.05,
            settle_m: 0.12,
            settle_rad: 0.1,
            turn_step: 20f32.to_radians(),
            reach: 0.66,
            aim_mps: 12.0,
            aim_rad_s: 4.0,
            snap_m: 0.08,
            aim_settle: 0.7,
            ground_cell: 0.5,
            ankle_margin: 9.0,
            duty: 0.8,
            pace_k: 12.0,
            aim_k: 20.0,
            pelvis_k: 14.0,
            lean_k: 0.5,
            lean_max: 7f32.to_radians(),
            crouch_m: 0.6,
            tuck_m: 0.7,
            land_m: 0.45,
        }
    }
}

/// The body: where its hull's origin is (metres, world), its heading (radians about up; 0 faces +z), its velocity
/// over the ground (m/s, world) and its turn (radians a second).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Body {
    /// The hull's origin, on the ground under the mech's middle.
    pub at: Vec3,
    /// Heading, radians.
    pub yaw: f32,
    /// Velocity over the ground, m/s.
    pub vel: Vec3,
    /// Turn, radians a second.
    pub turn: f32,
}

/// The jump's phase (the Jump Jets, design/ratti-nuove-unita.md §1.1), each with how far along it is (0 to 1).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Jump {
    /// On its feet.
    #[default]
    Ground,
    /// Crouching before the jump.
    Crouch(f32),
    /// In flight.
    Air(f32),
    /// The landing's spring.
    Land(f32),
}

/// A foot: where it stands (world: the point of the ground under its ankle) and its heading; lifted, its step.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Foot {
    /// Its point on the ground, world.
    pub at: Vec3,
    /// Its heading, radians.
    pub yaw: f32,
    /// Its step, when lifted.
    pub swing: Option<Swing>,
}

/// A step under way: from where, how far along (0 to 1), how long it takes (seconds), how high it lifts.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Swing {
    /// Where it lifted, world.
    pub from: Vec3,
    /// Its heading then.
    pub from_yaw: f32,
    /// How far along, 0 to 1.
    pub t: f32,
    /// Its time as planned, seconds.
    pub dur: f32,
    /// How fast it goes on (its share a second): it follows smoothly what the planned time and the other foot ask,
    /// so a step that must end sooner quickens without a jolt.
    pub rate: f32,
    /// Its lift, metres.
    pub lift: f32,
    /// Where it goes, world (aimed again every frame).
    pub to: Vec3,
    /// The heading it lands with.
    pub to_yaw: f32,
    /// How fast its aim's height is changing (m/s): it follows the ground under the aim as a spring, so a voxel step
    /// under the aim bends the foot's path, it does not kink it.
    pub to_vy: f32,
}

/// The walk's memory between frames: the feet, which one steps next, the pelvis' height, lean and their speeds.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct WalkState {
    /// Set once the feet stand somewhere.
    pub started: bool,
    /// Left, right.
    pub feet: [Foot; 2],
    /// The foot that steps next.
    pub next: usize,
    /// Seconds since the last foot landed.
    pub since: f32,
    /// The pelvis' height over its rest (metres) ...
    pub lift: f32,
    /// ... and its rate.
    pub lift_v: f32,
    /// The pelvis' roll (radians) ...
    pub roll: f32,
    /// ... its rate ...
    pub roll_v: f32,
    /// ... its pitch ...
    pub pitch: f32,
    /// ... and its rate.
    pub pitch_v: f32,
    /// The jump's phase seen last frame.
    pub jump: Jump,
    /// The ankles on the hull when the flight began (model frame), to gather them from there.
    pub air_from: [Vec3; 2],
    /// The body's speed last frame (m/s) ...
    pub speed_was: f32,
    /// ... and how fast it is changing (m/s², smoothed): a foot behind falls behind sooner when the body speeds up.
    pub accel: f32,
    /// The body's height last frame (metres): on the ground, a snap of it (a voxel stepped onto at once) is taken
    /// up by the pelvis, which stays where it was in the world.
    pub body_y: f32,
    /// ... and its rate (m/s): at the landing the pelvis keeps falling at it a moment, the legs' spring.
    pub body_vy: f32,
    /// Each ankle's pitch last frame (degrees): a planted foot whose ankle nears its limit (a slope, a long stride)
    /// steps.
    pub ankle_x: [f32; 2],
}

/// How long (seconds) a body at `v` m/s, speeding up by `a` m/s², takes to go `d` metres (never, while it cannot).
fn time_to(d: f32, v: f32, a: f32) -> f32 {
    if d <= 0.0 {
        return 0.0;
    }
    if a.abs() < 1e-3 {
        return if v > 1e-3 { d / v } else { f32::INFINITY };
    }
    let disc = v * v + 2.0 * a * d;
    if disc < 0.0 { f32::INFINITY } else { ((disc.sqrt() - v) / a).max(0.0) }
}

/// One leg's turns from its rest: the thigh's at the hip, the shin's at the knee, the foot's at the ankle; and the
/// angles, degrees, as the limits read them.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LegPose {
    /// The thigh's turn on the pelvis.
    pub thigh: Quat,
    /// The shin's turn on the thigh.
    pub shin: Quat,
    /// The foot's turn on the shin.
    pub foot: Quat,
    /// The angles, degrees: hip pitch, turn, roll; knee pitch; ankle pitch, turn, roll.
    pub angles: [f32; 7],
}

/// The pose out: the pelvis' place and turn on the hull (beyond its rest), each leg's turns, where each sole ends up
/// in the world (the pose's forward kinematics, to measure a slip), where each foot was wanted, and which stand.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pose {
    /// The pelvis' offset on the hull, model frame (metres).
    pub pelvis: Vec3,
    /// The pelvis' turn on the hull.
    pub pelvis_rot: Quat,
    /// Left, right.
    pub legs: [LegPose; 2],
    /// Each sole's point under its ankle, world, as the pose puts it (it tilts off the ground when the ankle is at
    /// its limit: the heel lifting at the end of a stride).
    pub soles: [Vec3; 2],
    /// Each ankle, world, as the pose puts it ...
    pub ankles: [Vec3; 2],
    /// ... and where it was wanted: their distance is the foot's slip.
    pub ankle_goal: [Vec3; 2],
    /// Each foot's wanted point, world (its planted place or its step's place).
    pub wanted: [Vec3; 2],
    /// Each foot standing on the ground.
    pub planted: [bool; 2],
    /// The pelvis' place, world.
    pub pelvis_at: Vec3,
}

/// The ground's normal at `p` from its heights `r` metres round it.
fn normal(ground: &dyn Fn(Vec2) -> f32, p: Vec2, r: f32) -> Vec3 {
    let dx = ground(p + Vec2::X * r) - ground(p - Vec2::X * r);
    let dz = ground(p + Vec2::Y * r) - ground(p - Vec2::Y * r);
    Vec3::new(-dx, 2.0 * r, -dz).normalize()
}

/// The ground's height at `p` made continuous: read at the corners of the `cell`-metre square round `p` and blended
/// across it, so voxel steps and rubble become slopes for whatever must move smoothly over them (a lifted foot's
/// clearance, the feet's tilt, the pelvis); a planted foot stands on the true ground.
fn smooth_ground(ground: &dyn Fn(Vec2) -> f32, p: Vec2, cell: f32) -> f32 {
    let q = p / cell;
    let (c, f) = (q.floor(), q - q.floor());
    let h = |dx: f32, dz: f32| ground((c + Vec2::new(dx, dz)) * cell);
    let (a, b) = (h(0.0, 0.0) + (h(1.0, 0.0) - h(0.0, 0.0)) * f.x, h(0.0, 1.0) + (h(1.0, 1.0) - h(0.0, 1.0)) * f.x);
    a + (b - a) * f.y
}

/// The angle `a` (radians) wrapped into (−π, π].
fn wrap(a: f32) -> f32 {
    let t = std::f32::consts::TAU;
    let w = a.rem_euclid(t);
    if w > std::f32::consts::PI { w - t } else { w }
}

/// The smooth step 0→1 with zero slope at both ends.
fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The smoother step 0→1: zero slope and zero bend at both ends, so a foot leaves and meets the ground without a
/// jolt.
fn smoother(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * t * (t * (6.0 * t - 15.0) + 10.0)
}

/// A bump 0→1→0 over `t` in 0..1, flat and unbent at both ends (a lift, a spring).
fn bump(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    64.0 * (t * (1.0 - t)).powi(3)
}

/// `x` (degrees) kept inside `[lo, hi]`, easing into each end over its last few degrees instead of stopping there at
/// once: a joint slows as it nears its limit, and it starts to slow gently (the curve `1 − 1/(1 + u + u² + u³)` leaves
/// the straight with the same slope and no bend).
fn soft_clamp(x: f32, [lo, hi]: [f32; 2]) -> f32 {
    let m = ((hi - lo) * 0.25).min(10.0).max(1e-3);
    let ease = |u: f32| m * (1.0 - 1.0 / (1.0 + u + u * u + u * u * u));
    if x > hi - m {
        hi - m + ease((x - (hi - m)) / m)
    } else if x < lo + m {
        lo + m - ease(((lo + m) - x) / m)
    } else {
        x
    }
}

/// One frame of a critically damped spring of stiffness `k` pulling `x` (rate `v`) toward `to` over `dt`.
pub fn spring(x: &mut f32, v: &mut f32, to: f32, k: f32, dt: f32) {
    let a = k * k * (to - *x) - 2.0 * k * *v;
    *v += a * dt;
    *x += *v * dt;
}

/// The signed angle (radians) from `a` to `b` in the plane (y, z): positive as a turn about +x.
fn angle_x(a: Vec3, b: Vec3) -> f32 {
    (a.y * b.z - a.z * b.y).atan2(a.y * b.y + a.z * b.z)
}

/// A step's length (metres) and time (seconds) at `speed` m/s. A walk keeps a foot on the ground while the other
/// steps: a planted foot stands at most `2 × reach` of the way, so a step takes at most `duty` of the time that
/// takes.
pub fn step_of(t: &WalkTune, speed: f32) -> (f32, f32) {
    let len = (t.step_min + t.step_per_mps * speed).min(t.step_max);
    let dur = if speed > 1e-3 { (len / speed).min(t.duty * 2.0 * t.reach / speed).clamp(t.time_min, t.time_max) } else { t.time_max };
    (len, dur)
}

/// Where foot `i` belongs on a body at `at` heading `yaw`: under its ankle at rest (world, on the plane of `at`).
pub fn home(rig: &WalkerRig, i: usize, at: Vec3, yaw: f32) -> Vec3 {
    let a = rig.ankle_rest(i);
    at + Quat::from_rotation_y(yaw) * Vec3::new(a.x, 0.0, a.z)
}

/// The leg's inverse kinematics: leg `i` reaching its ankle to `ankle` (pelvis frame) with its foot turned to `foot`
/// (pelvis frame), inside the limits. `relax` (0 to 1) lets the foot go back toward its rest on the shin instead
/// (a lifted foot in mid-step: it hangs from the leg, it is not held flat while the leg swings).
pub fn solve_leg(rig: &WalkerRig, i: usize, ankle: Vec3, foot: Quat, relax: f32) -> LegPose {
    let l = &rig.limits;
    let (a, b) = rig.lengths();
    let d0 = ankle - rig.hip[i];
    // the thigh turns toward the foot's heading as far as the hip lets it (the ankle takes the rest)
    let (fy, _, _) = foot.to_euler(EulerRot::YXZ);
    let hy = l.hip.y.unwrap_or([0.0, 0.0]);
    let yaw = soft_clamp(fy.to_degrees(), hy).to_radians();
    let d1 = Quat::from_rotation_y(-yaw) * d0;
    // the leg's plane leans to the ankle's side (the hip's roll), as far as the hip lets it
    let hz = l.hip.z.unwrap_or([0.0, 0.0]);
    let rest = rig.knee + rig.ankle;
    let roll = soft_clamp((d1.x.atan2(-d1.y) - rest.x.atan2(-rest.y)).to_degrees(), hz).to_radians();
    let d2 = Quat::from_rotation_z(-roll) * d1;
    let t = Vec3::new(0.0, d2.y, d2.z);
    // two bones in the plane: the knee on the side the model bends it
    let dist = t.length().clamp((a - b).abs() + 1e-3, (a + b) * 0.999);
    let dir = t.normalize_or(Vec3::NEG_Y);
    let cos_h = ((a * a + dist * dist - b * b) / (2.0 * a * dist)).clamp(-1.0, 1.0);
    let side = angle_x(rest, rig.knee).signum();
    let knee = (Quat::from_rotation_x(side * cos_h.acos()) * dir) * a;
    let shin_dir = (dir * dist - knee).normalize_or(Vec3::NEG_Y);
    let hx = soft_clamp(angle_x(rig.knee, knee).to_degrees(), l.hip.x);
    let thigh_x = Quat::from_rotation_x(hx.to_radians());
    let kx = soft_clamp(angle_x(rig.ankle, thigh_x.inverse() * shin_dir).to_degrees(), l.knee.x);
    let thigh = Quat::from_rotation_y(yaw) * Quat::from_rotation_z(roll) * thigh_x;
    let shin = Quat::from_rotation_x(kx.to_radians());
    // the foot: what is left of its turn after the thigh's and the shin's, inside the ankle's ranges
    let (ay, ax, az) = ((thigh * shin).inverse() * foot).to_euler(EulerRot::YXZ);
    let keep = 1.0 - relax.clamp(0.0, 1.0);
    let (ay, ax, az) = (ay * keep, ax * keep, az * keep);
    let ya = l.ankle.y.unwrap_or([0.0, 0.0]);
    let za = l.ankle.z.unwrap_or([0.0, 0.0]);
    let (ay, ax, az) = (
        soft_clamp(ay.to_degrees(), ya),
        soft_clamp(ax.to_degrees(), l.ankle.x),
        soft_clamp(az.to_degrees(), za),
    );
    let foot_q = Quat::from_euler(EulerRot::YXZ, ay.to_radians(), ax.to_radians(), az.to_radians());
    LegPose { thigh, shin, foot: foot_q, angles: [hx, yaw.to_degrees(), roll.to_degrees(), kx, ax, ay, az] }
}

/// Where leg `i`'s ankle and its foot's turn end up (pelvis frame) under `leg`.
pub fn ankle_of(rig: &WalkerRig, i: usize, leg: &LegPose) -> (Vec3, Quat) {
    (rig.hip[i] + leg.thigh * (rig.knee + leg.shin * rig.ankle), leg.thigh * leg.shin * leg.foot)
}

/// One frame of the walk: the feet stepped and set, the pelvis placed, the legs solved, for `body` at `jump` over
/// `ground` (heights, metres, at a world point (x, z)) after `dt` seconds. `st` carries the walk from frame to frame.
pub fn walk(rig: &WalkerRig, tune: &WalkTune, st: &mut WalkState, body: &Body, jump: Jump, dt: f32, ground: &dyn Fn(Vec2) -> f32) -> Pose {
    use std::f32::consts::PI;
    let dt = dt.clamp(0.0, 0.1);
    let flat = |v: Vec3| Vec2::new(v.x, v.z);
    let on_ground = |p: Vec3| Vec3::new(p.x, ground(flat(p)), p.z);
    // the height a step comes down to: its aim's height over the smoothed ground while the aim still moves, then,
    // with the aim settled, the true ground it will stand on
    let land_y = |s: &Swing| s.to.y + (ground(flat(s.to)) - s.to.y) * smoother((s.t - tune.aim_settle) / (1.0 - tune.aim_settle));
    let soft_ground = |p: Vec2| smooth_ground(ground, p, tune.ground_cell);
    let vel = Vec3::new(body.vel.x, 0.0, body.vel.z);
    let speed = vel.length();
    // how fast the body is speeding up; a step is planned for the speed it will have halfway through
    if !st.started {
        st.speed_was = speed;
    }
    if dt > 0.0 {
        let a = (speed - st.speed_was) / dt;
        st.accel += (a - st.accel) * (1.0 - (-10.0 * dt).exp());
        st.speed_was = speed;
    }
    let accel = st.accel;
    let (_, dur_now) = step_of(tune, speed);
    let (len, dur) = step_of(tune, speed + accel.max(0.0) * dur_now * 0.5);
    // turning, a foot steps at least as often as half its step's turn takes the body
    let dur = if body.turn.abs() > 1e-3 { dur.min((0.5 * tune.turn_step / body.turn.abs()).max(tune.time_min)) } else { dur };
    let hull_rot = Quat::from_rotation_y(body.yaw);
    let to_local = |w: Vec3| hull_rot.inverse() * (w - body.at);
    if !st.started {
        for i in 0..2 {
            st.feet[i] = Foot { at: on_ground(home(rig, i, body.at, body.yaw)), yaw: body.yaw, swing: None };
        }
        st.started = true;
        st.since = dur;
        st.body_y = body.at.y;
    }
    // how long until a planted foot `along` ahead of its place falls `reach` behind it
    let left_for = |along: f32| {
        if speed > 0.05 { time_to(along + tune.reach, speed, accel) } else { f32::INFINITY }
    };
    // the jump's edges: at the flight's start the feet leave the ground from where they are; at the landing they stand
    // again under their places
    let airborne = matches!(jump, Jump::Air(_));
    let was_air = matches!(st.jump, Jump::Air(_));
    if airborne && !was_air {
        for i in 0..2 {
            st.feet[i].swing = None;
            st.air_from[i] = to_local(st.feet[i].at + Vec3::Y * rig.ankle_h);
        }
    }
    if !airborne && was_air {
        for i in 0..2 {
            st.feet[i] = Foot { at: on_ground(home(rig, i, body.at, body.yaw)), yaw: body.yaw, swing: None };
        }
        st.since = 0.0;
        // the hull stops on the ground at once; the pelvis goes on falling as it fell, and the legs catch it
        st.lift_v += st.body_vy.min(0.0);
    }
    st.jump = jump;
    // the steps: a lifted foot flies on toward where its place will be when it lands, half a step on (at most `reach`
    // ahead); it lands before the planted foot falls `reach` behind its own place, quicker if it must. A planted foot
    // lifts when the other stands and it has fallen half a step behind its place (or turned too far); standing, a
    // foot off its place steps home
    st.since += dt;
    let dir = if speed > 1e-3 { vel / speed } else { hull_rot * Vec3::Z };
    let lead = (0.5 * len).min(tune.reach);
    let aim = |rem: f32| {
        let (p, y) = (body.at + vel * rem, body.yaw + body.turn * rem);
        (p + dir * lead * (speed / (speed + 0.2)), y + body.turn * dur * 0.5)
    };
    // how far a planted foot stands ahead of its place along the way (metres; behind below 0)
    let along = |f: &Foot, i: usize| (f.at - home(rig, i, body.at, body.yaw)).dot(dir);
    // a planted foot whose ankle nears its limit on the side it is falling to
    let ax = rig.limits.ankle.x;
    let ankle_spent = |i: usize| {
        let fwd = vel.dot(hull_rot * Vec3::Z);
        (fwd > 0.05 && st.ankle_x[i] <= ax[0] + tune.ankle_margin) || (fwd < -0.05 && st.ankle_x[i] >= ax[1] - tune.ankle_margin)
    };
    if !airborne {
        for i in 0..2 {
            let Some(mut s) = st.feet[i].swing else { continue };
            let other = st.feet[1 - i];
            // the time it has left: as planned, less if the other foot would fall behind before, but never quicker
            // than the quickest step (the other foot then lifts in its turn: running)
            let mut want = (1.0 - s.t) * s.dur;
            if other.swing.is_none() {
                want = want.min(left_for(along(&other, 1 - i)).max((1.0 - s.t) * tune.time_min));
            }
            let want_rate = (1.0 - s.t) / want.max(1e-3);
            s.rate += (want_rate - s.rate) * (1.0 - (-tune.pace_k * dt).exp());
            s.t = (s.t + s.rate * dt).min(1.0);
            let rem = if s.t >= 1.0 { -(s.t - 1.0) / s.rate.max(1e-3) } else { (1.0 - s.t) / s.rate.max(1e-3) };
            // a step that ends between two frames ended `-rem` ago: its place is where the body was then
            let (p, y) = aim(rem);
            // the aim follows its place smoothly (a sudden change of the body's speed bends its path, it does not kink
            // it) and less and less as the foot comes down, so it meets the ground standing still
            let to = on_ground(home(rig, i, p, y));
            // its height follows the ground under the aim smoothly too (over rubble the aim crosses voxel steps)
            let follow = (1.0 - (-tune.aim_k * dt).exp()) * (1.0 - smoother(s.t / tune.aim_settle));
            let step = (to - s.to) * follow;
            let next = s.to + Vec3::new(step.x, 0.0, step.z).clamp_length_max(tune.aim_mps * dt);
            let mut h = s.to.y;
            spring(&mut h, &mut s.to_vy, soft_ground(flat(next)), tune.aim_k, dt);
            s.to = Vec3::new(next.x, h, next.z);
            let want_yaw = s.from_yaw + wrap(y - s.from_yaw).clamp(-tune.turn_step, tune.turn_step);
            s.to_yaw += wrap(want_yaw - s.to_yaw).clamp(-tune.aim_rad_s * dt, tune.aim_rad_s * dt);
            if s.t >= 1.0 {
                st.feet[i] = Foot { at: on_ground(s.to), yaw: s.to_yaw, swing: None };
                st.since = 0.0;
                st.next = 1 - i;
            } else {
                st.feet[i].swing = Some(s);
            }
        }
        let lifted = st.feet.iter().any(|f| f.swing.is_some());
        let moving = speed > 0.05 || body.turn.abs() > 0.05;
        // running: a planted foot at its back limit lifts even while the other is still in the air (fast, a step
        // cannot be quick enough for a walk: the mech runs, with a short flight between its steps)
        if lifted && speed > 0.05 {
            for i in 0..2 {
                let f = st.feet[i];
                if f.swing.is_none() && (along(&f, i) <= -tune.reach || ankle_spent(i)) {
                    let (p, y) = aim(dur);
                    st.feet[i].swing = Some(Swing {
                        from: f.at,
                        from_yaw: f.yaw,
                        t: 0.0,
                        dur,
                        rate: 1.0 / dur,
                        lift: tune.lift_min + tune.lift_k * len,
                        to: { let h = home(rig, i, p, y); Vec3::new(h.x, soft_ground(flat(h)), h.z) },
                        to_yaw: f.yaw + wrap(y - f.yaw).clamp(-tune.turn_step, tune.turn_step),
                        to_vy: 0.0,
                    });
                }
            }
        }
        if !lifted && st.since >= dur * 0.1 && !matches!(jump, Jump::Crouch(_)) {
            let wants = |i: usize| {
                let f = &st.feet[i];
                let h = home(rig, i, body.at, body.yaw);
                let d = flat(f.at - h).length();
                let a = wrap(body.yaw - f.yaw).abs();
                // the other foot can stand only so long before it falls `reach` behind: a step must start while it
                // still can take its whole time
                let o = 1 - i;
                let other_left = left_for(along(&st.feet[o], o));
                if moving {
                    -along(f, i) >= lead * 0.9 || d >= tune.reach * 0.9 || a >= tune.settle_rad * 1.2 || other_left <= dur * 1.1 || ankle_spent(i)
                } else {
                    d >= tune.settle_m || a >= tune.settle_rad
                }
            };
            // the foot further behind first, else the one whose turn it is
            let order = if moving && -along(&st.feet[1 - st.next], 1 - st.next) > -along(&st.feet[st.next], st.next) + 0.2 {
                [1 - st.next, st.next]
            } else {
                [st.next, 1 - st.next]
            };
            if let Some(i) = order.into_iter().find(|&i| wants(i)) {
                let f = st.feet[i];
                let other = st.feet[1 - i];
                let mut d = dur;
                d = d.min(left_for(along(&other, 1 - i))).max(tune.time_min);
                let (p, y) = aim(d);
                st.feet[i].swing = Some(Swing {
                    from: f.at,
                    from_yaw: f.yaw,
                    t: 0.0,
                    dur: d,
                    rate: 1.0 / d,
                    lift: tune.lift_min + tune.lift_k * len,
                    to: { let h = home(rig, i, p, y); Vec3::new(h.x, soft_ground(flat(h)), h.z) },
                    to_yaw: f.yaw + wrap(y - f.yaw).clamp(-tune.turn_step, tune.turn_step),
                    to_vy: 0.0,
                });
            }
        }
    }
    // each foot's wanted sole point and turn (world), and how far it hangs free of them (mid-step)
    let mut wanted = [Vec3::ZERO; 2];
    let mut foot_rot = [Quat::IDENTITY; 2];
    let mut relax = [0.0f32; 2];
    for i in 0..2 {
        let f = st.feet[i];
        let (at, yaw, n) = match (jump, f.swing) {
            (Jump::Air(k), _) => {
                // gathered in flight: from where they left up to their rest raised by the tuck, then down again to
                // meet the ground
                let rest = rig.ankle_rest(i);
                let tucked = Vec3::new(rest.x, rest.y + tune.tuck_m, rest.z);
                let local = if k < 0.6 { st.air_from[i].lerp(tucked, smooth(k / 0.25)) } else { tucked.lerp(rest, smooth((k - 0.6) / 0.4)) };
                (body.at + hull_rot * local - Vec3::Y * rig.ankle_h, body.yaw, Vec3::Y)
            }
            (_, Some(s)) => {
                let e = smoother(s.t);
                let mut p = s.from.lerp(s.to, e);
                let base = s.from.y + (land_y(&s) - s.from.y) * e;
                let up = bump(s.t);
                // clear of the ground under it in mid-step (rubble, a lump between two places), never held up where it
                // lifts or lands: the margin is soft and fades with the arc
                let clear = soft_ground(flat(p)) + 0.05 - (base + s.lift * up);
                p.y = base + s.lift * up + 0.05 * (clear / 0.05).exp().ln_1p() * up;
                relax[i] = 0.4 * (PI * s.t).sin().powi(2);
                let n0 = normal(&soft_ground, flat(s.from), 0.35);
                let n1 = normal(&soft_ground, flat(s.to), 0.35);
                (p, s.from_yaw + wrap(s.to_yaw - s.from_yaw) * e, n0.lerp(n1, e).normalize())
            }
            (_, None) => (f.at, f.yaw, normal(&soft_ground, flat(f.at), 0.35)),
        };
        wanted[i] = at;
        foot_rot[i] = Quat::from_rotation_arc(Vec3::Y, n) * Quat::from_rotation_y(yaw);
    }
    // the pelvis: at its rest height over the feet's ground (and the ground under the body), springing at each step,
    // crouching for the jump, dipping at the landing; leaning with the feet and the slope; never so high a leg cannot
    // reach its foot
    let (a, b) = rig.lengths();
    let foot_y = |f: &Foot| f.swing.map_or(f.at.y, |s| s.from.y + (land_y(&s) - s.from.y) * smoother(s.t));
    let feet_y = (foot_y(&st.feet[0]) + foot_y(&st.feet[1])) * 0.5;
    let base = if airborne { 0.0 } else { 0.5 * (feet_y + soft_ground(flat(body.at))) - body.at.y };
    let bob = st.feet.iter().filter_map(|f| f.swing).map(|s| (tune.bob_min + tune.bob_k * len) * bump(s.t)).fold(0.0, f32::max);
    let jump_dy = match jump {
        Jump::Crouch(k) => -tune.crouch_m * smooth(k),
        // the legs straighten as it leaves the ground
        Jump::Air(k) => -tune.crouch_m * (1.0 - smoother(k / 0.3)),
        Jump::Land(k) => -tune.land_m * (PI * k.clamp(0.0, 1.0)).sin() * (1.0 - 0.3 * k),
        _ => 0.0,
    };
    // how high the pelvis may stand for each leg to reach its foot `k` × the legs' length away from the hip
    let lift_for = |k: f32, roll: f32, pitch: f32| {
        let rot = Quat::from_rotation_z(roll) * Quat::from_rotation_x(pitch);
        let r = (a + b) * k;
        let mut most = f32::INFINITY;
        for i in 0..2 {
            let ank = to_local(wanted[i] + Vec3::Y * rig.ankle_h);
            let hip = rig.pelvis + rot * rig.hip[i];
            let d = ank - hip;
            let flat2 = d.x * d.x + d.z * d.z;
            if flat2 < r * r {
                most = most.min(ank.y + (r * r - flat2).sqrt() - hip.y);
            }
        }
        most
    };
    let soft = lift_for(0.9, st.roll, st.pitch);
    let snap = body.at.y - st.body_y;
    if !airborne && snap.abs() > tune.snap_m {
        st.lift -= snap;
    } else if dt > 0.0 {
        st.body_vy = snap / dt;
    }
    st.body_y = body.at.y;
    spring(&mut st.lift, &mut st.lift_v, (base + bob + jump_dy).min(soft), tune.pelvis_k, dt);
    let fwd = hull_rot * Vec3::Z;
    let width = (rig.hip[0].x - rig.hip[1].x).abs().max(0.1);
    let roll_to = if airborne { 0.0 } else { ((wanted[0].y - wanted[1].y) * tune.lean_k / width).atan().clamp(-tune.lean_max, tune.lean_max) };
    let pitch_to = if airborne {
        0.0
    } else {
        let g = |d: f32| soft_ground(flat(body.at + fwd * d));
        (-(g(1.5) - g(-1.5)) / 3.0 * tune.lean_k).atan().clamp(-tune.lean_max, tune.lean_max)
    };
    spring(&mut st.roll, &mut st.roll_v, roll_to, tune.pelvis_k, dt);
    spring(&mut st.pitch, &mut st.pitch_v, pitch_to, tune.pelvis_k, dt);
    let pelvis_rot = Quat::from_rotation_z(st.roll) * Quat::from_rotation_x(st.pitch);
    // a leg reaches at most this far from its hip (short of straight, where the knee would turn fast for a little
    // reach): the pelvis comes down to let it, at once
    let lift = st.lift.min(lift_for(0.95, st.roll, st.pitch));
    if lift < st.lift {
        st.lift = lift;
        st.lift_v = st.lift_v.min(0.0);
    }
    let pelvis = Vec3::Y * st.lift;
    // the legs, each in the pelvis' frame
    let pelvis_world = hull_rot * pelvis_rot;
    let mut legs = [LegPose::default(); 2];
    let mut soles = [Vec3::ZERO; 2];
    let mut ankles = [Vec3::ZERO; 2];
    let mut ankle_goal = [Vec3::ZERO; 2];
    for i in 0..2 {
        let ank_w = wanted[i] + foot_rot[i] * Vec3::Y * rig.ankle_h;
        ankle_goal[i] = ank_w;
        let ank_p = pelvis_rot.inverse() * (to_local(ank_w) - rig.pelvis - pelvis);
        legs[i] = solve_leg(rig, i, ank_p, pelvis_world.inverse() * foot_rot[i], relax[i]);
        let (at_p, rot_p) = ankle_of(rig, i, &legs[i]);
        let at_w = body.at + hull_rot * (rig.pelvis + pelvis + pelvis_rot * at_p);
        soles[i] = at_w - pelvis_world * rot_p * Vec3::Y * rig.ankle_h;
        ankles[i] = at_w;
    }
    st.ankle_x = [legs[0].angles[4], legs[1].angles[4]];
    let planted = [!airborne && st.feet[0].swing.is_none(), !airborne && st.feet[1].swing.is_none()];
    let pelvis_at = body.at + hull_rot * (rig.pelvis + pelvis);
    Pose { pelvis, pelvis_rot, legs, soles, ankles, ankle_goal, wanted, planted, pelvis_at }
}
