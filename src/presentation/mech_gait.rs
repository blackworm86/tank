//! The redrawn mech's walk (design/ratti-nuove-unita.md §1.1, the director 2026-12-24: «il rigging e l'animazione
//! devono essere sexy, perfetti, adattabili al terreno irregolare del gioco, camminare e muoversi in modo naturale»),
//! as a pure function: where the body is now in, the whole pose out ([`walk`]). Nothing here reads the world: the
//! ground is a function handed in.
//!
//! How it walks:
//! - cycles drawn by hand, one for each pace (config/mech_gait.toml: how long a stride, how much of it a foot stands,
//!   the pelvis' rise, sway, roll and swing, the lifted foot's path, the foot's roll over its toes, the hock's play),
//!   blended by the true speed ([`Gaits`]);
//! - the cycle goes on with the DISTANCE walked, never with time, so a planted foot stays where it is at any speed;
//! - a planted foot is held at its place in the world and the leg solved to it (three segments, the limits inside the
//!   solution: [`super::mech_leg`]); a lifted one is carried with the body, then goes to where its place will be when
//!   the body is over it, along the body's curve: in a turn the outer foot goes further, turning on the spot it steps
//!   round;
//! - the foot rolls over its front toe's hinge at the end of a standing and touches heel first; each toe is laid on
//!   the ground by its two hinges, its tip left where it touched ([`toes`]); the hind toe, then the side ones, leave
//!   the ground as the heel lifts;
//! - the pelvis and its lean are springs: it sinks at each touch, noses down when it speeds up, leans into a turn.
//!
//! Frames: the model's (glTF): x across (the mech's left +), y up, z forward. A heading is radians about up, 0 faces
//! +z, + turns left. The legs' joints turn about a node's own x ([`super::mech_leg`] gives the signs); the hip also
//! turns about y (the thigh's turn, + outwards for the left leg) and rolls about z.

use super::mech_leg::{Leg3, LegLimits, Planar};
use bevy::math::{Mat3, Quat, Vec2, Vec3};
use serde::Deserialize;
use std::f32::consts::{PI, TAU};

/// A hand-drawn curve: keys `[place, value]`, the place from 0 to 1, eased from each key to the next (flat at each).
#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(transparent)]
pub struct Curve(pub Vec<[f32; 2]>);

impl Curve {
    /// The curve's value at `u`.
    pub fn at(&self, u: f32) -> f32 {
        let k = &self.0;
        let Some(first) = k.first() else { return 0.0 };
        if u <= first[0] {
            return first[1];
        }
        for w in k.windows(2) {
            if u <= w[1][0] {
                let t = (u - w[0][0]) / (w[1][0] - w[0][0]).max(1e-6);
                return w[0][1] + (w[1][1] - w[0][1]) * t * t * (3.0 - 2.0 * t);
            }
        }
        k[k.len() - 1][1]
    }
}

/// One pace's cycle (config/mech_gait.toml explains each field).
#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct Cycle {
    /// Its name, for whoever tunes it.
    pub name: String,
    /// The speed at which it is itself, m/s.
    pub speed: f32,
    /// One whole cycle, metres.
    pub stride: f32,
    /// The share of the cycle a foot stands.
    pub duty: f32,
    /// How far behind its place a foot's standing is centred, metres.
    pub back: f32,
    /// The pelvis lower than at rest, metres.
    pub crouch: f32,
    /// The pelvis towards the standing foot, metres.
    pub sway: f32,
    /// The pelvis' roll, degrees.
    pub roll: f32,
    /// The pelvis' swing, degrees.
    pub yaw: f32,
    /// The nose down, degrees.
    pub lean: f32,
    /// A lifted foot's toes' droop, degrees.
    pub curl: f32,
    /// The pelvis' rise over one step, metres.
    pub bob: Curve,
    /// The lifted foot's height along its flight, metres.
    pub lift: Curve,
    /// How far along its flight the lifted foot is.
    pub go: Curve,
    /// The standing foot's toes down, degrees.
    pub pitch_st: Curve,
    /// The lifted foot's toes down, degrees.
    pub pitch_sw: Curve,
    /// The hock's play standing, degrees.
    pub delta_st: Curve,
    /// The hock's play lifted, degrees.
    pub delta_sw: Curve,
}

/// What is not drawn pace by pace (config/mech_gait.toml `[tune]` explains each field).
#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
pub struct Tune {
    /// Under this speed (m/s) ...
    pub moving_mps: f32,
    /// ... and this turn (rad/s) it stands.
    pub moving_rad_s: f32,
    /// Starting, stopping and turning back, the cycle's shapes come and go over this long, seconds.
    pub ease_s: f32,
    /// The cycle is chosen by the speed eased over this long, seconds: one frame's speed does not change the walk.
    pub speed_ease_s: f32,
    /// Whoever walks it each frame walks a longer frame than this (seconds) in pieces ...
    pub frame_max_s: f32,
    /// ... and takes a hull turned faster than this (rad/s) from a frame to the next as put down afresh.
    pub fresh_turn_rad_s: f32,
    /// The cycle is whole from this speed up.
    pub full_mps: f32,
    /// The stride of a turn on the spot, metres.
    pub turn_stride_m: f32,
    /// On the move the body turns at most this much (degrees) while a foot stands: a tighter turn shortens the steps.
    pub turn_step_deg: f32,
    /// The pelvis leaves its place in the cycle by at most this (metres) for a leg that cannot reach its foot ...
    pub reach_max_m: f32,
    /// ... and comes back this fast (a share a second) when the legs reach again.
    pub reach_back: f32,
    /// Standing, a foot steps home when it is this far off ...
    pub settle_m: f32,
    /// ... or turned this much (radians).
    pub settle_rad: f32,
    /// A stride of those steps takes this long, seconds.
    pub settle_s: f32,
    /// A step home keeps this share of the lifted foot's pitch.
    pub settle_pitch: f32,
    /// The share of its flight a lifted foot is carried with the body.
    pub carry: f32,
    /// A lifted foot clears what stands in its way by this much, metres.
    pub clear_m: f32,
    /// The height that gives a lifted foot changes this fast at most, metres a second, and this many metres more for
    /// each metre the foot goes over the ground (a step in its way is a slope no steeper than that to it): ground
    /// that comes or goes under it from a frame to the next (a bank that is ground now, a crater) it meets in a few.
    pub clear_mps: f32,
    pub clear_slope: f32,
    /// A foot is lifted out of what its sole or a toe's tip would be in (a step's edge under a foot that lands or
    /// rolls) this fast at most, metres a second; it stays in it meanwhile.
    pub dig_mps: f32,
    /// The pelvis' height's spring, 1/s.
    pub pelvis_k: f32,
    /// Standing still it breathes: the pelvis rises and sinks this much (metres) once every `breath_s` seconds, its
    /// nose nodding `breath_nose_deg` with it; the breath comes over `breath_in_s` once it stands and goes as soon as
    /// it moves.
    pub breath_m: f32,
    pub breath_s: f32,
    pub breath_nose_deg: f32,
    pub breath_in_s: f32,
    /// Its lean's spring, 1/s ...
    pub lean_k: f32,
    /// ... and its damping's share.
    pub lean_damp: f32,
    /// Standing, the share of the cycle's crouch.
    pub rest_crouch: f32,
    /// How quickly the measured acceleration follows the true one, 1/s.
    pub accel_k: f32,
    /// The nose down, degrees for each m/s² ...
    pub accel_lean_deg: f32,
    /// ... at most this.
    pub accel_lean_max_deg: f32,
    /// The lean into a turn, degrees for each m/s x rad/s ...
    pub turn_lean_deg: f32,
    /// ... at most this.
    pub turn_lean_max_deg: f32,
    /// The gun pods take this share of the pelvis' lean ...
    pub arm_lean: f32,
    /// ... this many degrees for each m/s it rises ...
    pub arm_bob_deg: f32,
    /// ... at most this.
    pub arm_max_deg: f32,
    /// A lifted foot the leg cannot hold level turns its toes up, up to this.
    pub toes_up_max_deg: f32,
    /// The hock's play leaves what the cycle draws by this much at most, degrees, to hold the foot's pitch: beyond,
    /// the pitch gives way.
    pub delta_play_deg: f32,
    /// The front toe's hinge lifted as the foot rolls over it, metres: over the first degrees, over the next.
    pub pivot_clear_m: [f32; 2],
    /// Those degrees.
    pub pivot_clear_deg: [f32; 2],
    /// The heel up more than this, the hind toe leaves the ground ...
    pub hind_toe_off_deg: f32,
    /// ... drooping this much for each degree more ...
    pub hind_toe_curl: f32,
    /// ... at most this.
    pub hind_toe_curl_max_deg: f32,
    /// The heel up more than this, the side toes leave the ground ...
    pub side_toe_off_deg: f32,
    /// ... by this for each degree more ...
    pub side_toe_per_deg_m: f32,
    /// ... up to this, metres.
    pub side_toe_up_m: f32,
    /// A toe's turn under this is none, degrees.
    pub toe_still_deg: f32,
    /// A foot takes the ground's slope under it, from its hind toe's hinge to its front one's, up to this, degrees.
    pub tilt_max_deg: f32,
    /// Whoever hands the walk its ground reads it on a grid this fine (metres) and eases across it: voxel steps and
    /// rubble are slopes to the feet.
    pub ground_cell_m: f32,
    /// A foot stands on the drawn ground itself ([`seat`]). Where that is no plane under its sole by more than
    /// `seat_edge_m[0]` (metres: a step's edge, a heap of rubble) it gives the slope up, flat once the ground is
    /// `seat_edge_m[1]` more off a plane than that.
    pub seat_edge_m: [f32; 2],
    /// A foot's place follows the drawn ground under it this fast, metres a second, and its slope degrees a second.
    pub seat_mps: f32,
    pub seat_deg_s: f32,
    /// What stands higher than this over the body's own ground (metres) is no ground for a foot (a wall, a wreck): the
    /// foot keeps to the body's ground there ...
    pub ground_up_m: f32,
    /// ... not all at once: what stands higher is less and less ground over this many metres more ([`footing`]) ...
    pub ground_fade_m: f32,
    /// ... and under a drop deeper than this the foot reaches no further down.
    pub ground_down_m: f32,
    /// The arms' roof (how far the torso's turn lets them rise) is the least from this many degrees before the turn to
    /// as many past it ...
    pub arm_roof_ahead_deg: f32,
    /// ... and follows it this fast (a spring's stiffness, 1/s): the arms come down softly.
    pub arm_roof_k: f32,
    /// The pelvis rolls with this share of the slope between its feet ...
    pub pelvis_roll_k: f32,
    /// ... and noses up or down with this share of the slope it walks.
    pub pelvis_pitch_k: f32,
}

/// The walk's data: the cycles, slowest first, and the rest.
#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct Gaits {
    /// What is not drawn pace by pace.
    pub tune: Tune,
    /// The cycles, slowest first.
    #[serde(rename = "gait")]
    pub cycles: Vec<Cycle>,
    /// The jump's shapes.
    pub jump: LeapTune,
}

/// The jump's shapes (config/mech_gait.toml `[jump]` explains each): curves over each of its three parts, 0 to 1.
#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct LeapTune {
    /// Loading the legs: the pelvis' height off its standing, metres ...
    pub crouch: Curve,
    /// ... the nose down, degrees ...
    pub crouch_nose: Curve,
    /// ... and the feet up on their toes, degrees.
    pub tiptoe: Curve,
    /// In the air the pelvis is back at its standing height over the feet's line by this share of the flight.
    pub gather: f32,
    /// In the air: the feet's height over the line they would stand on, metres ...
    pub tuck: Curve,
    /// ... how far behind their place under the body they hang, metres (- ahead) ...
    pub feet_back: Curve,
    /// ... their toes down, degrees ...
    pub toe: Curve,
    /// ... their toes' droop, degrees ...
    pub curl: Curve,
    /// ... and the nose down, degrees.
    pub fly_nose: Curve,
    /// From this share of the flight on, the feet look for the ground they will land on.
    pub reach_from: f32,
    /// Taking the fall up: the pelvis' height off its standing, metres ...
    pub land: Curve,
    /// ... and the nose down, degrees.
    pub land_nose: Curve,
    /// The jets' fire, 0 to 1: loading the legs ...
    pub jet_crouch: Curve,
    /// ... in the air ...
    pub jet_fly: Curve,
    /// ... and landed.
    pub jet_land: Curve,
    /// The torso's nozzles' turn in the air, degrees (- turns their fire down).
    pub nozzle: Curve,
    /// ... loading the legs ...
    pub nozzle_crouch: Curve,
    /// ... and landed.
    pub nozzle_land: Curve,
    /// A jet's flame at full fire: its length, metres (the torso's, the calves') ...
    pub flame_m: [f32; 2],
    /// ... its radius at the mouth, metres ...
    pub flame_r_m: [f32; 2],
    /// ... how hot (plumes.rs: 1.5 is white-hot) ...
    pub flame_heat: f32,
    /// ... and its flicker: how fast (1/s) and how much of it.
    pub flicker_hz: f32,
    /// See `flicker_hz`.
    pub flicker_k: f32,
    /// The jets blow the ground's dust out from under them while their mouths are within this of it, metres ...
    pub wash_m: f32,
    /// ... this many puffs a second at full fire ...
    pub wash_per_s: f32,
    /// ... each this wide, metres, running out at this speed, m/s.
    pub wash_size_m: f32,
    /// See `wash_size_m`.
    pub wash_mps: f32,
    /// The landing's ring of dust: how many puffs, how wide each (metres) and how fast they run out (m/s).
    pub land_puffs: usize,
    /// See `land_puffs`.
    pub land_size_m: f32,
    /// See `land_puffs`.
    pub land_mps: f32,
}

/// Where a jump is, for the walk: how far through each of its parts, 0 to 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Leap {
    /// Loading its legs, the jets lighting.
    Crouch(f32),
    /// In the air: the body's place is the line its feet would stand on.
    Flight(f32),
    /// Down, taking the fall up.
    Land(f32),
}

/// What a jump adds to a walk's frame on the ground: the pelvis' height (metres), the nose down and the feet on
/// their toes (degrees).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Extra {
    rise: f32,
    nose: f32,
    tiptoe: f32,
}

/// What a frame asks of a foot: its place on the ground and its heading, the ground's slope there, how high it is
/// lifted, its toes down, the hock's play, its toes' droop and how far along its standing or its flight it is.
struct Ask {
    place: Vec3,
    heading: f32,
    tilt: f32,
    lift: f32,
    pitch: f32,
    delta: f32,
    curl: f32,
    u: f32,
    /// How much more the leg's solving had the foot lifted the frame before (metres: a toe's tip that would be in the
    /// ground), and by how much that may change in this one.
    dug: f32,
    may: f32,
}

/// The cycle at a speed: two neighbours and how far from the first to the second.
struct Blend<'a> {
    a: &'a Cycle,
    b: &'a Cycle,
    t: f32,
}

impl Blend<'_> {
    fn num(&self, f: impl Fn(&Cycle) -> f32) -> f32 {
        f(self.a) + (f(self.b) - f(self.a)) * self.t
    }

    fn curve(&self, f: impl Fn(&Cycle) -> &Curve, u: f32) -> f32 {
        let a = f(self.a).at(u);
        if self.t <= 0.0 { a } else { a + (f(self.b).at(u) - a) * self.t }
    }
}

impl Gaits {
    /// The walk's data from config/mech_gait.toml's text; an error names what is wrong with it.
    pub fn from_toml(text: &str) -> Result<Self, String> {
        let mut g: Self = toml::from_str(text).map_err(|e| e.to_string())?;
        if g.cycles.is_empty() {
            return Err("no [[gait]]".into());
        }
        if let Some(c) = g.cycles.iter().find(|c| !(c.stride > 0.0 && c.duty > 0.0 && c.duty < 1.0)) {
            return Err(format!("gait «{}»: stride must be over 0 and duty between 0 and 1", c.name));
        }
        g.cycles.sort_by(|a, b| a.speed.total_cmp(&b.speed));
        Ok(g)
    }

    fn blend(&self, speed: f32) -> Blend<'_> {
        let s = speed.abs();
        let c = &self.cycles;
        for w in c.windows(2) {
            if s <= w[1].speed {
                let t = ((s - w[0].speed) / (w[1].speed - w[0].speed).max(1e-6)).clamp(0.0, 1.0);
                return Blend { a: &w[0], b: &w[1], t };
            }
        }
        Blend { a: &c[c.len() - 1], b: &c[c.len() - 1], t: 0.0 }
    }
}

/// A toe of the left foot, as the model builds it: its first hinge on the foot (from the ankle), its second hinge from
/// the first, its tip's point on the sole from the second (metres, the model's frame), and each hinge's range
/// (degrees, + lifts the toe).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Toe {
    /// The first hinge, from the ankle.
    pub root: Vec3,
    /// The second hinge, from the first.
    pub mid: Vec3,
    /// The tip's point on the sole, from the second hinge.
    pub tip: Vec3,
    /// The two hinges' ranges, degrees, + lifts.
    pub lim: [[f32; 2]; 2],
}

/// A standing sole this far in the ground (metres) is on it: a toe's edge, a slope's rounding.
const SOLE_IN_M: f32 = 0.01;

/// The pelvis is moved for a leg's reach at most this many times a frame, and not for less than this (metres).
const REACH_PASSES: usize = 3;
const REACH_NEAR_M: f32 = 1e-3;

/// The toes' order everywhere here: front, outer, inner, hind.
pub const TOES: usize = 4;
const FRONT: usize = 0;
const OUTER: usize = 1;
const INNER: usize = 2;
const HIND: usize = 3;

/// The mech's legs as the model builds them (the left one; the right mirrors across x) and what was measured on it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MechRig {
    /// The pelvis over the ground at rest, metres.
    pub pelvis_h: f32,
    /// The thigh's node on the pelvis (the hip's ball).
    pub ball: Vec3,
    /// The shin's node on the thigh (the knee).
    pub knee: Vec3,
    /// The metatarsus' node on the shin (the hock).
    pub hock: Vec3,
    /// The foot's node on the metatarsus (the ankle).
    pub ankle: Vec3,
    /// The toes: front, outer, inner, hind.
    pub toes: [Toe; TOES],
    /// The piston's rod's pin on the metatarsus ...
    pub pin_rod: Vec3,
    /// ... and its barrel's pin on the foot.
    pub pin_cyl: Vec3,
    /// The leg in its plane, its limits inside.
    pub leg: Leg3,
    /// The same with the thigh turned in: it stops lower.
    pub leg_in: Leg3,
    /// The thigh's turn, degrees: under `[0]` the leg is `leg_in`.
    pub turned_in: f32,
    /// The hip's turn's range, degrees (- turns the thigh in).
    pub yaw: [f32; 2],
    /// The little the foot rolls on the metatarsus, degrees either way.
    pub ankle_roll: f32,
    /// The hind toe lifts this much at most, degrees, less this for every degree the ankle puts the toes down.
    pub hind_toe_up: [f32; 2],
    /// Half the foot's hub across, metres.
    pub foot_half: f32,
    /// Half a toe across, metres.
    pub toe_half: f32,
    /// The claw's nose ahead of its tip's point, metres.
    pub toe_nose: f32,
}

impl MechRig {
    /// The rig from the model's nodes (each on its parent, the left leg's) and what its HULL's `walker` extra says:
    /// `limits` the planar ranges, `turned_in` = (the thigh's turn under which the hip stops at the second number).
    #[allow(clippy::too_many_arguments)]
    pub fn from_nodes(pelvis_h: f32, ball: Vec3, knee: Vec3, hock: Vec3, ankle: Vec3, toes: [Toe; TOES], pin_rod: Vec3, pin_cyl: Vec3, limits: LegLimits,
                      turned_in: [f32; 2], yaw: [f32; 2], ankle_roll: f32, hind_toe_up: [f32; 2], foot_half: f32, toe_half: f32, toe_nose: f32) -> Self {
        // the leg's plane: back and up
        let p0 = [0.0, 0.0];
        let p1 = [p0[0] - knee.z, p0[1] + knee.y];
        let p2 = [p1[0] - hock.z, p1[1] + hock.y];
        let p3 = [p2[0] - ankle.z, p2[1] + ankle.y];
        let leg = Leg3::from_joints(p0, p1, p2, p3, limits);
        let mut inner = limits;
        inner.hip[0] = turned_in[1];
        Self { pelvis_h, ball, knee, hock, ankle, toes, pin_rod, pin_cyl, leg, leg_in: Leg3 { limits: inner, ..leg }, turned_in: turned_in[0], yaw, ankle_roll,
               hind_toe_up, foot_half, toe_half, toe_nose }
    }

    /// The leg's plane off the hip's ball, metres.
    pub fn leg_x(&self) -> f32 {
        self.knee.x
    }

    /// The ankle over the sole, metres.
    pub fn ankle_h(&self) -> f32 {
        self.pelvis_h + self.ball.y + self.knee.y + self.hock.y + self.ankle.y
    }

    /// The ankle ahead of the pelvis' axis at rest, metres.
    pub fn ankle_fwd(&self) -> f32 {
        self.ball.z + self.knee.z + self.hock.z + self.ankle.z
    }

    /// A foot's place off the body's axis, metres: the radius of the circle the feet walk when it turns on the spot.
    pub fn foot_x(&self) -> f32 {
        self.ball.x + self.knee.x
    }

    /// The toes' two hinges over the sole, metres.
    pub fn toe_h(&self) -> [f32; 2] {
        let h = self.ankle_h() + self.toes[FRONT].root.y;
        [h, h + self.toes[FRONT].mid.y]
    }

    /// Toe `k`'s hinges' axis in the foot's frame, leg `i` (0 left, 1 right): level, across the toe.
    pub fn toe_axis(&self, i: usize, k: usize) -> Vec3 {
        let r = mx(self.toes[k].root, side(i));
        Vec3::Y.cross(Vec3::new(r.x, 0.0, r.z).normalize_or_zero())
    }
}

fn side(i: usize) -> f32 {
    if i == 0 { 1.0 } else { -1.0 }
}

/// A point of the left leg as the leg on `s`'s (+1 left, -1 right).
fn mx(v: Vec3, s: f32) -> Vec3 {
    Vec3::new(v.x * s, v.y, v.z)
}

/// A turn of the left leg's as the right leg's (mirrored across x).
fn mirror(m: Mat3, s: f32) -> Mat3 {
    if s > 0.0 {
        return m;
    }
    Mat3::from_cols(Vec3::new(m.x_axis.x, -m.x_axis.y, -m.x_axis.z), Vec3::new(-m.y_axis.x, m.y_axis.y, m.y_axis.z), Vec3::new(-m.z_axis.x, m.z_axis.y, m.z_axis.z))
}

/// An angle brought into -pi..pi.
pub fn wrap(a: f32) -> f32 {
    (a + PI).rem_euclid(TAU) - PI
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

fn fwd(h: f32) -> Vec2 {
    Vec2::new(h.sin(), h.cos())
}

fn left(h: f32) -> Vec2 {
    Vec2::new(h.cos(), -h.sin())
}

fn xz(v: Vec3) -> Vec2 {
    Vec2::new(v.x, v.z)
}

/// A foot between frames: where it stands (the point of the ground under its ankle when it is flat) and its heading;
/// lifted, where it left the ground and where it goes.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FootState {
    /// On the ground.
    pub planted: bool,
    /// Its place, world.
    pub at: Vec3,
    /// Its heading, radians.
    pub heading: f32,
    /// The ground's slope under it, degrees toes down.
    pub tilt: f32,
    /// Where it lifted ...
    pub from: Vec3,
    /// ... its heading then ...
    pub from_h: f32,
    /// ... and the slope it stood on.
    pub from_tilt: f32,
    /// Where it goes ...
    pub to: Vec3,
    /// ... the heading it lands with ...
    pub to_h: f32,
    /// ... and the slope it lands on.
    pub to_tilt: f32,
    /// Standing: how much higher it stands than its sole's points at rest asked (metres), for what of its pads the
    /// last frames found in the ground all the same (a foot rolled or leaning with its leg is not as it lies at rest).
    pub over: f32,
    /// Lifted: how far along its flight it is, 0 to 1. It only goes on, and the foot lands when it is through:
    /// whatever the speed does meanwhile, a lifted foot is never put down from where it is in the air.
    pub u: f32,
    /// It has taken its step of this turn of the cycle (it lifts once a turn).
    pub done: bool,
    /// Where it was last drawn, its lift over its place included, world.
    pub drawn: Vec3,
    /// Lifted: how high what stands in its way has it over its place, metres (it follows the ground under it no
    /// faster than `clear_mps` and `clear_slope` let it).
    pub rise: f32,
    /// How much more the leg's solving had it lifted, the frame before (metres: over what a toe's tip would be in).
    pub dug: f32,
}

/// The walk's memory between frames.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct GaitState {
    /// Set once the feet stand somewhere.
    pub started: bool,
    /// Where the cycle is, 0 to 1.
    pub phase: f32,
    /// The body last frame: its place over the ground (x, z) ...
    pub at: Vec2,
    /// ... its heading ...
    pub heading: f32,
    /// ... its speed along its heading, m/s (- backwards) ...
    pub v: f32,
    /// ... and its turn, rad/s.
    pub w: f32,
    /// The speed the cycle is chosen by: `v` eased (`speed_ease_s`) ...
    pub pace: f32,
    /// ... and the turn its steps are laid by: `w` eased the same.
    pub turn: f32,
    /// Left, right.
    pub feet: [FootState; 2],
    /// The pelvis' height, world ...
    pub pelvis_y: f32,
    /// ... and its rate.
    pub pelvis_vy: f32,
    /// The pelvis' lean, degrees nose down ...
    pub pitch: f32,
    /// ... and its rate.
    pub pitch_v: f32,
    /// How far the pelvis is moved from where the cycle has it so both legs reach their feet, metres.
    pub reach: Vec3,
    /// Its lean into the turn, degrees ...
    pub lean: f32,
    /// ... and its rate.
    pub lean_v: f32,
    /// Standing with both feet home.
    pub still: bool,
    /// The body's acceleration, smoothed, m/s².
    pub accel: f32,
    /// Walking backwards.
    pub back: bool,
    /// Which way it walks, eased: 1 forwards, -1 backwards.
    pub dir: f32,
    /// How much of the cycle's shapes the feet take, eased: 0 standing, 1 moving.
    pub go: f32,
    /// How much of them the pelvis takes, eased: 0 standing with both feet home, 1 walking.
    pub amp: f32,
    /// Standing still: how much of its breath it takes, eased (0 to 1), and where the breath is (0 to 1).
    pub calm: f32,
    pub breath: f32,
    /// In the air of a jump ...
    pub air: bool,
    /// ... the pelvis' height over the feet's line when it left the ground ...
    pub air_off: f32,
    /// ... its lean then, degrees ...
    pub air_pitch: f32,
    /// ... and how far each foot was then from where a jump carries it (world): a jump taken on the move finds a foot
    /// in the air or a stride ahead, and the feet come under the body as the pelvis comes to its height.
    pub air_feet: [Vec3; 2],
}

/// One leg's pose: the joints' turns (degrees, as the limits read them), the nodes' turns from rest, and what the
/// walk asked of it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LegOut {
    /// The thigh's turn about up, degrees (as the node turns: the right leg's is the mirror of the left's).
    pub yaw: f32,
    /// The thigh's roll, degrees: the node turns by minus this about z.
    pub roll: f32,
    /// The joints in the leg's plane.
    pub planar: Planar,
    /// The foot's little roll on the metatarsus, degrees: the node turns by minus this about z.
    pub ankle_roll: f32,
    /// The thigh's node's turn from rest ...
    pub thigh: Quat,
    /// ... the shin's ...
    pub shin: Quat,
    /// ... the metatarsus' ...
    pub meta: Quat,
    /// ... the foot's.
    pub foot: Quat,
    /// Each toe's two hinges' turns about [`MechRig::toe_axis`], radians: front, outer, inner, hind.
    pub toes: [[f32; 2]; TOES],
    /// The piston's rod's turn from rest (on the metatarsus) ...
    pub rod: Quat,
    /// ... and its barrel's (on the foot): each looks at the other's pin.
    pub cyl: Quat,
    /// Where the pose puts the ankle, world ...
    pub ankle_at: Vec3,
    /// ... and where it was wanted: their distance is `miss`.
    pub want: Vec3,
    /// How far the leg could not reach, metres.
    pub miss: f32,
    /// On the ground.
    pub planted: bool,
    /// Its place on the ground, world (planted: where it stands).
    pub place: Vec3,
    /// Its heading, radians.
    pub heading: f32,
    /// Its toes down from the ground's slope, degrees, as the leg could hold them.
    pub pitch: f32,
    /// The ground's slope under it, degrees toes down: the foot's pitch from level is `tilt + pitch`.
    pub tilt: f32,
    /// How high it is lifted over its place, metres.
    pub lift: f32,
    /// How far along its standing or its flight, 0 to 1.
    pub u: f32,
    /// The foot's turn, world.
    pub foot_rot: Quat,
}

/// The whole pose.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MechPose {
    /// The pelvis' place, world.
    pub pelvis_at: Vec3,
    /// The pelvis' turn, world.
    pub pelvis_rot: Quat,
    /// The pelvis' heading (the body's and the cycle's swing), radians.
    pub pelvis_yaw: f32,
    /// How far the pelvis is from where the cycle has it, gone to a leg that could not reach its foot (metres).
    pub reach: Vec3,
    /// The torso's turn on the pelvis, radians: it keeps facing where it aims while the pelvis swings.
    pub torso: f32,
    /// The gun pods' nod, degrees (- lifts the muzzles).
    pub arms: f32,
    /// Left, right.
    pub legs: [LegOut; 2],
    /// Where the cycle is, 0 to 1.
    pub phase: f32,
    /// The body's speed along its heading, m/s ...
    pub v: f32,
    /// ... and its turn, rad/s.
    pub w: f32,
    /// Standing with both feet home.
    pub still: bool,
    /// A jump's jets' fire, 0 to 1 ...
    pub jets: f32,
    /// ... and the torso's nozzles' turn, degrees (- turns their fire down).
    pub nozzle: f32,
}

/// A foot's place under the body at (`at`, `heading`): the point under its ankle at rest, `back` metres behind.
pub fn home(rig: &MechRig, i: usize, at: Vec2, heading: f32, back: f32) -> Vec2 {
    at + left(heading) * (side(i) * rig.foot_x()) + fwd(heading) * (rig.ankle_fwd() - back)
}

/// The body `dist` metres further on in the way it is going (behind it for a negative one), along its curve; turning
/// on the spot, that far round the feet's circle.
fn ahead(rig: &MechRig, st: &GaitState, dist: f32) -> (Vec2, f32) {
    // (by the speed of a moment: braked to nothing between two frames, the way on does not go with it at once)
    let (v, w, h) = (st.pace, st.turn, st.heading);
    // the feet walk `dist` in this long: slower than a crawl, the way on shrinks to nothing
    let time = dist / v.abs().max(w.abs() * rig.foot_x()).max(0.2);
    let h2 = h + w * time;
    if w.abs() < 1e-4 {
        return (st.at + fwd(h) * (v * time), h);
    }
    let r = v / w;
    (st.at + left(h) * r - left(h2) * r, h2)
}

/// Where a foot stands at `p` (x, z) heading `heading`: it rests on the ground under its hind toe's hinge and under
/// its front one's, so its place (the point under its ankle) is on the line between the two and it takes that line's
/// slope (degrees, + toes down), up to `tilt_max_deg`.
pub fn stand(rig: &MechRig, tune: &Tune, p: Vec2, heading: f32, ground: &dyn Fn(Vec2) -> f32) -> (Vec3, f32) {
    let (toe, heel) = (rig.toes[FRONT].root.z, rig.toes[HIND].root.z);
    let (yt, yh) = (ground(p + fwd(heading) * toe), ground(p + fwd(heading) * heel));
    let tilt = (yh - yt).atan2(toe - heel).to_degrees().clamp(-tune.tilt_max_deg, tune.tilt_max_deg);
    (Vec3::new(p.x, lerp(yh, yt, -heel / (toe - heel)), p.y), tilt)
}

/// How high foot `i`'s place must be at `p` (x, z), heading `heading` on a slope of `tilt` degrees toes down, for no
/// point of its sole to be under `floor`, and how far the floor under it is from that plane (metres). The sole's
/// points: the pads under its four toes' hinges, the one under its ankle and those halfway; and each toe's tip, as
/// far as its first hinge cannot lift it out of the way.
fn sole_y(rig: &MechRig, i: usize, p: Vec2, heading: f32, tilt: f32, floor: &dyn Fn(Vec2) -> f32) -> (f32, f32) {
    let (sn, cs) = tilt.to_radians().sin_cos();
    let need = |v: Vec3| floor(p + left(heading) * v.x + fwd(heading) * (v.z * cs)) + v.z * sn;
    let mid = need(Vec3::ZERO);
    let (mut lo, mut top, mut hi) = (mid, mid, mid);
    let mut tips = f32::NEG_INFINITY;
    for (k, toe) in rig.toes.iter().enumerate() {
        let root = mx(toe.root, side(i));
        for y in [need(root), need(root * 0.5)] {
            hi = hi.max(y);
            // the slope is along the foot: what is off it is told along its middle, heel to front toe
            if k == FRONT || k == HIND {
                (lo, top) = (lo.min(y), top.max(y));
            }
        }
        // (the hind toe lies under the piston: with the ankle bent it cannot lift at all)
        let give = if k == HIND { 0.0 } else { toe.mid.length() * toe.lim[0][1].max(0.0).to_radians().sin() };
        tips = tips.max(need(root + mx(toe.mid + toe.tip, side(i))) - give);
    }
    (hi.max(tips), top - lo)
}

/// A foot standing on the drawn ground itself (`floor`) at `place` heading `heading`, where the eased ground gave it
/// the slope `tilt`: its place so high that no point of its sole is under the floor, and its slope given up where the
/// floor under it is no plane (`seat_edge_m`: on a step's edge, on rubble, it stands flat on the highest of it and
/// its toes reach down).
pub fn seat(rig: &MechRig, tune: &Tune, i: usize, place: Vec3, heading: f32, tilt: f32, floor: &dyn Fn(Vec2) -> f32) -> (Vec3, f32) {
    let (y, off) = sole_y(rig, i, xz(place), heading, tilt, floor);
    let k = ((off - tune.seat_edge_m[0]) / tune.seat_edge_m[1].max(1e-3)).clamp(0.0, 1.0);
    if k <= 0.0 {
        return (place.with_y(y), tilt);
    }
    let tilt = tilt * (1.0 - k);
    (place.with_y(sole_y(rig, i, xz(place), heading, tilt, floor).0), tilt)
}

/// [`stand`] on the eased `ground`, then [`seat`]ed on the drawn one.
fn rest(rig: &MechRig, tune: &Tune, i: usize, p: Vec2, heading: f32, ground: &dyn Fn(Vec2) -> f32, floor: &dyn Fn(Vec2) -> f32) -> (Vec3, f32) {
    let (place, tilt) = stand(rig, tune, p, heading, ground);
    seat(rig, tune, i, place, heading, tilt, floor)
}

/// The ankle over a foot's place on the ground, the foot heading `heading`, the ground sloping `tilt` degrees toes
/// down under it, and the foot pitched `pitch` degrees more: it rolls over the front toe's hinge (pitch over 0) or over
/// the hind toe's (under 0), so that toe stays flat on the ground.
pub fn ankle_of(rig: &MechRig, tune: &Tune, place: Vec3, heading: f32, tilt: f32, pitch: f32) -> Vec3 {
    let toe = if pitch >= 0.0 { rig.toes[FRONT].root } else { rig.toes[HIND].root };
    let (pf, mut py) = (toe.z, rig.ankle_h() + toe.y);
    let a = pitch.abs();
    py += tune.pivot_clear_m[0] * (a / tune.pivot_clear_deg[0]).min(1.0) + tune.pivot_clear_m[1] * ((a - tune.pivot_clear_deg[0]) / tune.pivot_clear_deg[1]).max(0.0);
    let (s, c) = pitch.to_radians().sin_cos();
    let (back, up) = (pf, rig.ankle_h() - py);
    // along the slope and square to it
    let (along, over) = (pf - (back * c - up * s), py + back * s + up * c);
    let (st, ct) = tilt.to_radians().sin_cos();
    let f = fwd(heading) * (along * ct + over * st);
    Vec3::new(place.x + f.x, place.y - along * st + over * ct, place.z + f.y)
}

/// A leg solved in the world.
struct Solved {
    yaw: f32,
    roll: f32,
    planar: Planar,
    at: Vec3,
    miss: f32,
    ankle_roll: f32,
    edge: f32,
}

/// Leg `i` put with its ankle at `ankle` (world), its foot heading `heading` and pitched `pitch` degrees toes down, the
/// hock's play `delta` as near as the joints let it (`play`: within that much, or `None` comes back; `None`: wherever,
/// and where the leg cannot reach, the nearest place it can).
#[allow(clippy::too_many_arguments)]
fn solve_leg(rig: &MechRig, i: usize, pelvis_at: Vec3, pelvis_rot: Mat3, pelvis_yaw: f32, ankle: Vec3, heading: f32, pitch: f32, delta: f32, play: Option<f32>) -> Option<Solved> {
    let s = side(i);
    // the right leg is solved as a left one, mirrored
    let d = mx(pelvis_rot.transpose() * (ankle - pelvis_at), s) - rig.ball;
    let yaw = (wrap(heading - pelvis_yaw).to_degrees() * s).clamp(rig.yaw[0], rig.yaw[1]);
    let d1 = Mat3::from_rotation_y(-yaw.to_radians()) * d;
    let r = d1.x.hypot(d1.y);
    let roll = -d1.y.atan2(d1.x) - (rig.leg_x() / r.max(1e-6)).clamp(-1.0, 1.0).acos();
    let t = Mat3::from_rotation_z(roll) * d1;
    let (alpha, length) = (t.z.atan2(-t.y).to_degrees(), t.z.hypot(t.y));
    let turn = Mat3::from_rotation_y(yaw.to_radians()) * Mat3::from_rotation_z(-roll);
    let base = mirror(pelvis_rot, s) * turn;
    let plane_pitch = (-base.z_axis.y).clamp(-1.0, 1.0).asin().to_degrees();
    let leg = if yaw < rig.turned_in { &rig.leg_in } else { &rig.leg };
    let (a2, l2, planar) = match play {
        // as near as the leg reaches
        None => leg.place(alpha, length, delta, pitch - plane_pitch).unwrap_or((alpha, length, Planar { delta, hip: 0.0, knee: 0.0, hock: 0.0, ankle: pitch - plane_pitch })),
        // exactly there, the hock's play within `play` of what was asked, or not at all
        Some(play) => (alpha, length, leg.pose(alpha, length, delta, pitch - plane_pitch, 1.0).filter(|p| (p.delta - delta).abs() <= play)?),
    };
    let (sa, ca) = a2.to_radians().sin_cos();
    let p = rig.ball + turn * Vec3::new(rig.leg_x(), -l2 * ca, l2 * sa);
    let at = pelvis_at + pelvis_rot * mx(p, s);
    let bend = (planar.hip + planar.knee + planar.hock + planar.ankle).to_radians();
    let foot = pelvis_rot * mirror(turn * Mat3::from_rotation_x(bend), s);
    // the foot rolls with the leg (its ankle is a hinge): the little it rolls on the metatarsus brings it back towards
    // level, and what is left lifts the ankle so that the hub's lower edge stands on the ground, not in it
    let lean = foot.x_axis.y.clamp(-1.0, 1.0).asin().to_degrees();
    let ankle_roll = lean.clamp(-rig.ankle_roll, rig.ankle_roll);
    Some(Solved { yaw: yaw * s, roll: roll.to_degrees() * s, planar, at, miss: at.distance(ankle), ankle_roll, edge: rig.foot_half * (lean - ankle_roll).to_radians().sin().abs() })
}

/// The turn about `u` (the node's own frame; `rot`, `pos` its place in the world with no turn) that brings its point
/// `c` to the height `y`: the one nearest none; `None` where it cannot.
fn hinge(rot: Mat3, pos: Vec3, u: Vec3, c: Vec3, y: f32) -> Option<f32> {
    let row = rot.transpose() * Vec3::Y;
    let par = u * u.dot(c);
    let (a, b, k) = (row.dot(c - par), row.dot(u.cross(c)), y - pos.y - row.dot(par));
    let h = a.hypot(b);
    if h < 1e-6 || (k / h).abs() > 1.0 {
        return None;
    }
    let (base, d) = (b.atan2(a), (k / h).acos());
    let (p, q) = (wrap(base + d), wrap(base - d));
    Some(if p.abs() <= q.abs() { p } else { q })
}

/// Both hinges of a toe at once: the first one's turn about `u` that puts the tip on `target` (world), as near as the
/// toe's own plane lets it; `None` out of its reach.
fn toe_reach(rot: Mat3, pos: Vec3, u: Vec3, c1: Vec3, c2: Vec3, target: Vec3) -> Option<f32> {
    let p = rot.transpose() * (target - pos);
    let flat = c1 - u * u.dot(c1);
    let (a, l1) = (flat.normalize_or_zero(), flat.length());
    let b = u.cross(a);
    let (x2, y2) = (c2.dot(a), c2.dot(b));
    let (l2, rest) = (x2.hypot(y2), y2.atan2(x2));
    let (tx, ty) = (p.dot(a), p.dot(b));
    let k = (tx * tx + ty * ty - l1 * l1 - l2 * l2) / (2.0 * l1 * l2).max(1e-9);
    if k.abs() > 1.0 {
        return None;
    }
    // bent the way it is at rest
    let bend = k.acos().copysign(if rest.abs() > 1e-3 { rest } else { -1.0 });
    Some(wrap(ty.atan2(tx) - (l2 * bend.sin()).atan2(l1 + l2 * bend.cos())))
}

/// A hinge's turn kept inside its limits (degrees, + lifts the toe).
fn clamp_toe(t: f32, up: f32, lim: [f32; 2]) -> f32 {
    up * (up * t).to_degrees().clamp(lim[0], lim[1]).to_radians()
}

/// What [`toes`] is told of the foot.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FootPose {
    /// The foot's turn, world ...
    pub rot: Mat3,
    /// ... and its ankle, world.
    pub ankle_at: Vec3,
    /// Standing: its place on the ground (the point under the ankle when flat) and its heading.
    pub planted: Option<(Vec3, f32)>,
    /// Its toes down, degrees.
    pub pitch: f32,
    /// Lifted, its toes' droop, degrees.
    pub curl: f32,
    /// The ankle's turn, degrees.
    pub ankle: f32,
}

/// Leg `i`'s toes: each one's two hinges' turns about [`MechRig::toe_axis`], radians.
///
/// A toe hangs as the foot carries it (a lifted foot's droop a little) unless the ground is in its way: then it lies
/// on the ground, pushed up by it. So the toes of a foot coming down are laid one after the other as the ground
/// reaches them, and those of a foot leaving peel off it: nothing snaps. Lying, a toe has one freedom left, its
/// knuckle's height: flat on the ground at the lowest, and at the most as much higher as its root is carried (the first
/// piece level, the claw going down to the ground); under a standing foot, between the two, the height that leaves its
/// tip where it touched. The heel up, the hind toe is carried off the ground with it and the side ones are lifted a
/// little: the foot turning over the front toe would drag them sideways.
pub fn toes(rig: &MechRig, tune: &Tune, i: usize, foot: &FootPose, ground: &dyn Fn(Vec2) -> f32) -> [[f32; 2]; TOES] {
    let s = side(i);
    let th = rig.toe_h();
    let still = tune.toe_still_deg.to_radians();
    let mut out = [[0.0; 2]; TOES];
    for (k, toe) in rig.toes.iter().enumerate() {
        let (root, c1, c2) = (mx(toe.root, s), mx(toe.mid, s), mx(toe.tip, s));
        let u = rig.toe_axis(i, k);
        let up = if u.cross(c1).y > 0.0 { 1.0 } else { -1.0 };
        let pos = foot.ankle_at + foot.rot * root;
        // where its root, its knuckle and its tip are over the ground (lying flat), its droop where the ground is not
        // in its way, and whether its tip is held
        let (mut over, curl, mut hold) = match foot.planted {
            Some((place, heading)) => {
                let o = |v: Vec3| Vec2::new(place.x, place.z) + left(heading) * v.x + fwd(heading) * v.z;
                ([o(root), o(root + c1), o(root + c1 + c2)], 0.0, true)
            }
            None => ([xz(pos), xz(pos + foot.rot * c1), xz(pos + foot.rot * (c1 + c2))], foot.curl, false),
        };
        // the heel up, the hind toe is carried off the ground with it, standing or just lifted
        let curl = if k == HIND { curl.max(((foot.pitch - tune.hind_toe_off_deg) * tune.hind_toe_curl).clamp(0.0, tune.hind_toe_curl_max_deg)) } else { curl };
        // a toe whose hinges are not level (a splayed one under a pitched foot, any under a foot leaning with its leg)
        // lies a little rolled: its lower edge on the ground, not in it
        let mut edge = rig.toe_half * (foot.rot * u).y.abs();
        if (k == OUTER || k == INNER) && foot.planted.is_some() && foot.pitch > tune.side_toe_off_deg {
            edge += (tune.side_toe_per_deg_m * (foot.pitch - tune.side_toe_off_deg)).min(tune.side_toe_up_m);
            hold = false;
            // carried with the heel, it is over the ground where the foot has it now, not where it lay
            over = [xz(pos), xz(pos + foot.rot * c1), xz(pos + foot.rot * (c1 + c2))];
        }
        let at = over[2];
        // the ground under its tip, and under its knuckle: on a slope the toe lies along it
        let (g, g1) = (ground(at) + edge, ground(over[1]) + edge);
        let second = |t1: f32| {
            let r = foot.rot * Mat3::from_axis_angle(u, t1);
            (r, pos + r * c1)
        };
        // the turns here as lifts: + lifts the toe
        let free = [-curl.to_radians(), -curl.to_radians() * 0.5];
        let (lo, hi) = (g1 + th[1], g1 + th[1] + (pos.y - ground(over[0]) - edge - th[0]).max(0.0));
        let h = if hold { toe_reach(foot.rot, pos, u, c1, c2, Vec3::new(at.x, g, at.y)).map_or(lo, |a| second(a).1.y.min(hi).max(lo)) } else { hi };
        let mut lift = free[0].max(hinge(foot.rot, pos, u, c1, h).map_or(f32::NEG_INFINITY, |t| up * t));
        // the hind toe under the piston: the more the ankle is bent, the less it lifts
        let cap = (rig.hind_toe_up[0] - rig.hind_toe_up[1] * foot.ankle.max(0.0)).max(0.0).to_radians();
        if k == HIND {
            lift = lift.min(cap);
        }
        let mut t1 = clamp_toe(up * lift, up, toe.lim[0]);
        let claw = |t1: f32| {
            let (r, p) = second(t1);
            let laid = hinge(r, p, u, c2, g).map(|t| {
                // the claw's nose is ahead of its tip's point: turned nose down it would dig in by its overhang
                let dig = -(r * (Mat3::from_axis_angle(u, t) * Vec3::new(c2.x, 0.0, c2.z).normalize_or_zero())).y;
                if dig > 0.0 { hinge(r, p, u, c2, g + rig.toe_nose * dig).unwrap_or(t) } else { t }
            });
            clamp_toe(up * free[1].max(laid.map_or(f32::NEG_INFINITY, |t| up * t)), up, toe.lim[1])
        };
        let tip_y = |t1: f32, t2: f32| {
            let (r, p) = second(t1);
            (p + r * (Mat3::from_axis_angle(u, t2) * c2)).y
        };
        let mut t2 = claw(t1);
        if tip_y(t1, t2) < g - 0.002 {
            // a toe whose claw cannot come level (its hinge at its limit): the first hinge lifts the toe until the tip
            // is on the ground, not in it, as far as it goes
            let most = if k == HIND { cap } else { f32::INFINITY };
            let top = clamp_toe(up * most.min(toe.lim[0][1].to_radians()), up, toe.lim[0]);
            let (mut lo, mut hi) = (0.0f32, 1.0f32);
            for _ in 0..7 {
                let mid = (lo + hi) * 0.5;
                let t = lerp(t1, top, mid);
                if tip_y(t, claw(t)) < g - 0.002 { lo = mid } else { hi = mid }
            }
            t1 = lerp(t1, top, hi);
            t2 = claw(t1);
        }
        if t1.abs() < still && t2.abs() < still {
            // a toe lying as it rests is at rest: no turn smaller than the eye sees
            (t1, t2) = (0.0, 0.0);
        }
        out[k] = [t1, t2];
    }
    out
}

/// Toe `k` of leg `i`: its tip's point in the world, as the pose turns it.
pub fn toe_tip(rig: &MechRig, i: usize, l: &LegOut, k: usize) -> Vec3 {
    let s = side(i);
    let toe = rig.toes[k];
    let u = rig.toe_axis(i, k);
    let r = Mat3::from_quat(l.foot_rot);
    let r1 = r * Mat3::from_axis_angle(u, l.toes[k][0]);
    l.ankle_at + r * mx(toe.root, s) + r1 * (mx(toe.mid, s) + Mat3::from_axis_angle(u, l.toes[k][1]) * mx(toe.tip, s))
}

/// The points of leg `i`'s sole in the world, as the pose has them: each toe's tip, then the pad under each toe's first
/// hinge (front, outer, inner, hind). What must never be under the ground.
pub fn sole(rig: &MechRig, i: usize, l: &LegOut) -> [Vec3; 2 * TOES] {
    let r = Mat3::from_quat(l.foot_rot);
    std::array::from_fn(|n| {
        if n < TOES {
            toe_tip(rig, i, l, n)
        } else {
            let root = rig.toes[n - TOES].root;
            l.ankle_at + r * mx(Vec3::new(root.x, -rig.ankle_h(), root.z), side(i))
        }
    })
}

/// A damped spring's step: `x` and its rate `v` go to `to` at stiffness `k` (1/s) for `dt` seconds, `damp` its damping
/// as a share of the one that settles with no swing back (1). The step is the spring's own motion over `dt`, worked
/// out whole, not its pull taken once for the whole frame: a frame of any length leaves it nearer its rest. Taken
/// once (v += a dt, x += v dt), past k dt = 0.83 each frame threw it further off than the one before: the arms' roof
/// (k 12) under 14 frames a second, the pelvis (k 16) under 19, and a few slow frames on end sent them anywhere
/// (the game fell on it loading the mech, 2026-12-25: the arms' roof 33 degrees under their lowest).
pub fn settle(x: &mut f32, v: &mut f32, to: f32, k: f32, damp: f32, dt: f32) {
    if !(x.is_finite() && v.is_finite()) {
        (*x, *v) = (to, 0.0);
    }
    if !(k > 0.0 && dt > 0.0) {
        return;
    }
    let (c, z) = (*x - to, damp.max(0.0));
    let (off, rate) = if (z - 1.0).abs() < 1e-3 {
        let (b, e) = (*v + k * c, (-k * dt).exp());
        ((c + b * dt) * e, (b - k * (c + b * dt)) * e)
    } else if z < 1.0 {
        let w = k * (1.0 - z * z).sqrt();
        let (b, e) = ((*v + z * k * c) / w, (-z * k * dt).exp());
        let (sin, cos) = (w * dt).sin_cos();
        ((c * cos + b * sin) * e, ((b * w - z * k * c) * cos - (c * w + z * k * b) * sin) * e)
    } else {
        let r = k * (z * z - 1.0).sqrt();
        let (r1, r2) = (-z * k + r, -z * k - r);
        let a = (*v - r2 * c) / (r1 - r2);
        let (e1, e2) = ((r1 * dt).exp(), (r2 * dt).exp());
        (a * e1 + (c - a) * e2, a * r1 * e1 + (c - a) * r2 * e2)
    };
    (*x, *v) = (to + off, rate);
}

/// The ground a foot may stand on where the drawn ground is at `y` and the body's own at `body` (metres): the drawn
/// ground itself, down to `down` under the body's and up to `up` over it; what stands higher is less and less ground
/// over the next `fade` metres, then none (a wall, a wreck: the foot keeps to the body's ground there). Eased, not
/// switched: as a hull climbs, a bank beside it comes to be ground little by little, not from a frame to the next (the
/// Rats' mech among banks, 2026-12-25: a foot in the air went up 66 cm in a frame as its hull's height passed the
/// bank's top less `up`).
pub fn footing(y: f32, body: f32, up: f32, fade: f32, down: f32) -> f32 {
    let over = y - body;
    if over <= up { y.max(body - down) } else { body + up * (1.0 - (over - up) / fade.max(1e-3)).max(0.0) }
}

/// A number brought towards another by at most `step`.
fn towards(x: f32, to: f32, step: f32) -> f32 {
    x + (to - x).clamp(-step, step)
}

/// One frame of the walk: the body now at `at` (x, z over the ground) facing `heading`, its torso aiming `aim`
/// (a heading; `None`: ahead), `dt` seconds after the frame before; `ground` gives the ground's height at (x, z).
#[allow(clippy::too_many_arguments)]
pub fn walk(rig: &MechRig, gaits: &Gaits, st: &mut GaitState, at: Vec2, heading: f32, aim: Option<f32>, dt: f32, ground: &dyn Fn(Vec2) -> f32) -> MechPose {
    walk_with(rig, gaits, st, at, heading, aim, dt, ground, ground, Extra::default())
}

/// [`walk`] where the ground is drawn in steps: `ground` is that ground eased (what the feet fly over and the body
/// follows), `floor` the drawn ground itself, which a standing foot's sole is set on ([`seat`]).
#[allow(clippy::too_many_arguments)]
pub fn walk_on(rig: &MechRig, gaits: &Gaits, st: &mut GaitState, at: Vec2, heading: f32, aim: Option<f32>, dt: f32, ground: &dyn Fn(Vec2) -> f32, floor: &dyn Fn(Vec2) -> f32) -> MechPose {
    walk_with(rig, gaits, st, at, heading, aim, dt, ground, floor, Extra::default())
}

/// [`leap`] over one ground, eased and drawn the same.
#[allow(clippy::too_many_arguments)]
pub fn leap(rig: &MechRig, gaits: &Gaits, st: &mut GaitState, at: Vec2, floor: f32, heading: f32, aim: Option<f32>, dt: f32, ground: &dyn Fn(Vec2) -> f32, leap: Leap) -> MechPose {
    leap_on(rig, gaits, st, at, floor, heading, aim, dt, ground, ground, leap)
}

/// One frame of a jump ([`Leap`]), the body at `at` facing `heading` as [`walk`] takes them; `floor` is the height of
/// the line its feet would stand on (the body's own height on its arc).
///
/// Loading its legs it stands as it stood and sinks, noses down, then pushes up on its toes; in the air its feet
/// leave the ground, trail, gather under it and reach down for the landing; landed it takes the fall up on its legs.
/// The pose says how much the jets fire and where the torso's nozzles turn. `ground` and `drawn` are [`walk_on`]'s
/// eased ground and drawn one.
#[allow(clippy::too_many_arguments)]
pub fn leap_on(rig: &MechRig, gaits: &Gaits, st: &mut GaitState, at: Vec2, floor: f32, heading: f32, aim: Option<f32>, dt: f32, ground: &dyn Fn(Vec2) -> f32, drawn: &dyn Fn(Vec2) -> f32,
               leap: Leap) -> MechPose {
    let (t, j) = (&gaits.tune, &gaits.jump);
    match leap {
        Leap::Crouch(u) => {
            let x = Extra { rise: j.crouch.at(u), nose: j.crouch_nose.at(u), tiptoe: j.tiptoe.at(u) };
            MechPose { jets: j.jet_crouch.at(u), nozzle: j.nozzle_crouch.at(u), ..walk_with(rig, gaits, st, at, heading, aim, dt, ground, drawn, x) }
        }
        Leap::Land(u) => {
            if st.air || !st.started {
                // down: both feet stand under it where it landed, the walk starts again from there
                let (y, vy, pitch) = (st.pelvis_y, st.pelvis_vy, st.pitch);
                let begun = st.started;
                *st = GaitState::default();
                let _ = walk_with(rig, gaits, st, at, heading, aim, dt, ground, drawn, Extra::default());
                if begun {
                    (st.pelvis_y, st.pelvis_vy, st.pitch) = (y, vy, pitch);
                }
            }
            let x = Extra { rise: j.land.at(u), nose: j.land_nose.at(u), tiptoe: 0.0 };
            MechPose { jets: j.jet_land.at(u), nozzle: j.nozzle_land.at(u), ..walk_with(rig, gaits, st, at, heading, aim, dt, ground, drawn, x) }
        }
        Leap::Flight(u) => {
            if !st.started {
                let _ = walk_with(rig, gaits, st, at, heading, aim, dt, ground, drawn, Extra::default());
            }
            if !st.air {
                (st.air, st.air_off, st.air_pitch) = (true, st.pelvis_y - floor, st.pitch);
                for i in 0..2 {
                    let hung = home(rig, i, at, heading, j.feet_back.at(u));
                    st.air_feet[i] = st.feet[i].drawn - Vec3::new(hung.x, floor + j.tuck.at(u), hung.y);
                }
            }
            (st.at, st.heading, st.v, st.w, st.accel) = (at, heading, 0.0, 0.0, 0.0);
            (st.still, st.go, st.amp, st.reach) = (false, 0.0, 0.0, Vec3::ZERO);
            let g = gaits.blend(0.0);
            let standing = rig.pelvis_h - g.num(|c| c.crouch) * t.rest_crouch;
            let k = (u / j.gather.max(1e-3)).clamp(0.0, 1.0);
            let k = k * k * (3.0 - 2.0 * k);
            let was = st.pelvis_y;
            st.pelvis_y = floor + lerp(st.air_off, standing, k);
            st.pelvis_vy = (st.pelvis_y - was) / dt.max(1e-5);
            st.pitch = lerp(st.air_pitch, j.fly_nose.at(u), k);
            st.pitch_v = 0.0;
            st.lean *= 1.0 - (6.0 * dt).min(1.0);
            st.lean_v = 0.0;
            let pelvis_rot = Mat3::from_rotation_y(heading) * Mat3::from_rotation_z(-st.lean.to_radians()) * Mat3::from_rotation_x(st.pitch.to_radians());
            let mut pose = MechPose {
                pelvis_at: Vec3::new(at.x, st.pelvis_y, at.y),
                pelvis_rot: Quat::from_mat3(&pelvis_rot),
                pelvis_yaw: heading,
                torso: wrap(aim.unwrap_or(heading) - heading),
                arms: (-st.pitch * t.arm_lean).clamp(-t.arm_max_deg, t.arm_max_deg),
                phase: st.phase,
                jets: j.jet_fly.at(u),
                nozzle: j.nozzle.at(u),
                ..Default::default()
            };
            // the feet: carried under the body over the line they would stand on, then down to the ground they land on
            let near = ((u - j.reach_from) / (1.0 - j.reach_from).max(1e-3)).clamp(0.0, 1.0);
            let near = near * near * (3.0 - 2.0 * near);
            let rest_delta = g.curve(|c| &c.delta_st, 0.3);
            let line = floor + j.tuck.at(u);
            let mut asks = Vec::with_capacity(2);
            for i in 0..2 {
                let hung = home(rig, i, at, heading, j.feet_back.at(u));
                let (place, tilt, lift) = if near > 0.0 {
                    let (real, tilt) = rest(rig, t, i, home(rig, i, at, heading, 0.0), heading, ground, drawn);
                    let p = hung.lerp(xz(real), near);
                    (Vec3::new(p.x, real.y, p.y), tilt * near, (line - real.y).max(0.0))
                } else {
                    (Vec3::new(hung.x, floor, hung.y), 0.0, j.tuck.at(u))
                };
                // (from where the walk had it when it left the ground)
                let place = place + st.air_feet[i] * (1.0 - k);
                st.feet[i] = FootState { planted: false, at: place, heading, tilt, from: place, from_h: heading, from_tilt: tilt, to: place, to_h: heading, to_tilt: tilt, drawn: place + Vec3::Y * lift, ..Default::default() };
                asks.push(Ask { place, heading, tilt, lift, pitch: j.toe.at(u), delta: rest_delta, curl: j.curl.at(u), u, dug: 0.0, may: f32::INFINITY });
            }
            legs(rig, t, &asks, [false; 2], pelvis_rot, heading, Vec3::ZERO, 0.0, ground, drawn, &mut pose);
            pose
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn walk_with(rig: &MechRig, gaits: &Gaits, st: &mut GaitState, at: Vec2, heading: f32, aim: Option<f32>, dt: f32, ground: &dyn Fn(Vec2) -> f32, floor: &dyn Fn(Vec2) -> f32,
             extra: Extra) -> MechPose {
    let t = &gaits.tune;
    st.air = false;
    if !st.started {
        *st = GaitState { started: true, at, heading, still: true, dir: 1.0, ..Default::default() };
        for (i, foot) in st.feet.iter_mut().enumerate() {
            let (place, tilt) = rest(rig, t, i, home(rig, i, at, heading, 0.0), heading, ground, floor);
            *foot = FootState { planted: true, at: place, heading, tilt, ..Default::default() };
        }
        st.pelvis_y = (st.feet[0].at.y + st.feet[1].at.y) * 0.5 + rig.pelvis_h;
    }
    let dt = dt.max(1e-5);
    let v = (at - st.at).dot(fwd(heading)) / dt;
    let w = wrap(heading - st.heading) / dt;
    st.accel = lerp(st.accel, (v - st.v) / dt, (t.accel_k * dt).min(1.0));
    (st.v, st.w, st.at, st.heading) = (v, w, at, heading);
    // the cycle (which pace, how long a stride, how much of it a foot stands) goes by the speed of a moment, not of a
    // frame: a frame's speed can be anything (an uneven frame, a hull held up for one)
    let k = (dt / t.speed_ease_s.max(1e-3)).min(1.0);
    (st.pace, st.turn) = (lerp(st.pace, v, k), lerp(st.turn, w, k));
    let (pace, turn) = (st.pace.abs(), st.turn.abs());
    let g = gaits.blend(pace);
    let moving = v.abs() > t.moving_mps || w.abs() > t.moving_rad_s;
    let mut ds = v.abs().max(w.abs() * rig.foot_x()) * dt;
    if v.abs() > 0.05 {
        st.back = v < 0.0;
    }
    let full = (pace / t.full_mps).min(1.0);
    let duty = g.num(|c| c.duty);
    // turning on the spot it takes short steps round
    let stride = lerp(t.turn_stride_m, g.num(|c| c.stride), full);
    // and in a tight turn on the move it shortens them, so the body never turns more than `turn_step_deg` over a
    // standing foot: the hip is not asked a twist and a reach it has not got
    let swept = turn * duty / pace.max(turn * rig.foot_x()).max(1e-3);
    let stride = if swept * stride > t.turn_step_deg.to_radians() { stride.min((t.turn_step_deg.to_radians() / swept).max(t.turn_stride_m)) } else { stride };
    if moving {
        st.still = false;
    } else {
        // standing: the feet come home, one step each, then the cycle rests in a moment when both stand
        let off = (0..2).map(|i| xz(st.feet[i].at).distance(home(rig, i, at, heading, 0.0))).fold(0.0, f32::max);
        let turned = st.feet.iter().map(|f| wrap(f.heading - heading).abs()).fold(0.0, f32::max);
        let need = st.feet.iter().any(|f| !f.planted) || off > t.settle_m || turned > t.settle_rad;
        ds = if need { stride / t.settle_s * dt } else { 0.0 };
        st.still = !need;
    }
    // (a frame never takes the cycle further than half a foot's flight: a foot is seen in the air)
    let turned = (ds / stride).min(0.5 * (1.0 - duty));
    st.phase = (st.phase + turned).rem_euclid(1.0);
    // the cycle's shapes come and go, and turn round when it walks back, over a moment: nothing jumps when it starts,
    // stops or reverses
    let ease = dt / t.ease_s.max(1e-3);
    st.go = towards(st.go, if moving { 1.0 } else { 0.0 }, ease);
    st.amp = towards(st.amp, if st.still { 0.0 } else { 1.0 }, ease);
    st.dir = towards(st.dir, if st.back { -1.0 } else { 1.0 }, 2.0 * ease);
    let (go, amp, dir) = (st.go, st.amp, st.dir);
    let back = (1.0 - dir) * 0.5;
    // a curve as the walk reads it: backwards, from its end
    let shape = |f: fn(&Cycle) -> &Curve, u: f32| lerp(g.curve(f, u), g.curve(f, 1.0 - u), back);
    let stance = duty * stride;
    // a foot's standing is centred `back` behind its place: it touches this far ahead of it in the way it goes, and
    // lifts the rest of its standing behind
    let a_td = stance * 0.5 - g.num(|c| c.back) * dir * full;
    let a_lo = stance - a_td;

    let rest_delta = g.curve(|c| &c.delta_st, 0.3);
    let mut asks = Vec::with_capacity(2);
    for i in 0..2 {
        let ph = (st.phase + if i == 0 { 0.0 } else { 0.5 }).rem_euclid(1.0);
        let mut f = st.feet[i];
        // The cycle says when a foot lifts; once lifted its flight is its own: it goes on with the cycle and the foot
        // lands when it is through, not when the cycle (whose shares the speed moves) says it stands. So a foot is
        // never put down from mid air, and never lifted into the middle of a flight.
        if turned > 0.0 && ph < turned {
            // the cycle is round: this foot may step again
            f.done = false;
        }
        if !f.planted {
            f.u += turned / (1.0 - duty);
            if f.u >= 1.0 || st.still {
                // it lands where it was going
                (f.planted, f.at, f.heading, f.tilt, f.over) = (true, f.to, f.to_h, f.to_tilt, 0.0);
                // ... and never lower than the ground is there, should its height not have been reached in the air
                f.at.y = f.at.y.max(sole_y(rig, i, xz(f.at), f.heading, f.tilt, floor).0);
                // (ground that came or went under it faster than a lifted foot follows: it is set down from where it
                // was in the air, and its standing brings it the rest of the way)
                let may = t.dig_mps * dt + t.clear_slope * xz(f.drawn).distance(xz(f.at));
                let hung = f.rise - (ground(xz(f.at)) - f.to.y).max(0.0);
                f.at.y = f.at.y.min(f.drawn.y + may) + (hung - may).max(0.0);
            }
        } else if ph >= duty && !f.done && !st.still {
            (f.planted, f.done, f.from, f.from_h, f.from_tilt) = (false, true, f.at, f.heading, f.tilt);
            (f.to, f.to_h, f.to_tilt, f.rise) = (f.at, f.heading, f.tilt, 0.0);
            // as far into its flight as this frame took it past the cycle's share, no further
            f.u = ((ph - duty) / (1.0 - duty)).min(turned / (1.0 - duty));
        }
        let ask = if f.planted {
            // the ground it stands on, should it not have been reached yet or have gone since (a crater under it)
            f.at.y = towards(f.at.y, sole_y(rig, i, xz(f.at), f.heading, f.tilt, floor).0 + f.over, t.seat_mps * dt);
            // (landed before the cycle is round, it stands as it touched until then)
            let u = if f.done && ph >= duty { 0.0 } else { (ph / duty).min(1.0) };
            Ask { place: f.at, heading: f.heading, tilt: f.tilt, lift: 0.0, pitch: shape(|c| &c.pitch_st, u) * go + extra.tiptoe, delta: lerp(rest_delta, shape(|c| &c.delta_st, u), go), curl: 0.0, u, dug: f.dug, may: t.dig_mps * dt }
        } else {
            let u = f.u;
            // it leaves its place on the ground and is carried with the body, then goes on to where it will touch: its
            // place under the body, `a_td` further on along the body's curve
            let (b, bh) = ahead(rig, st, a_td);
            let (c, ch) = ahead(rig, st, -a_lo);
            let k = (u / t.carry).clamp(0.0, 1.0);
            let k = k * k * (3.0 - 2.0 * k);
            let c = home(rig, i, c, ch, 0.0);
            let from = Vec3::new(lerp(f.from.x, c.x, k), f.from.y, lerp(f.from.z, c.y, k));
            let from_h = f.from_h + wrap(ch - f.from_h) * k;
            // where it will stand: on the drawn ground there, which may come and go under its way in one step (a
            // voxel's edge), so its height and slope are followed, not taken
            let (to, tilt) = rest(rig, t, i, home(rig, i, b, bh, 0.0), bh, ground, floor);
            f.to = to.with_y(towards(f.to.y, to.y, t.seat_mps * dt));
            f.to_tilt = towards(f.to_tilt, tilt, t.seat_deg_s * dt);
            f.to_h = bh;
            let e = g.curve(|c| &c.go, u);
            let place = from.lerp(f.to, e);
            // over whatever stands in its way, which it follows as fast as a foot may
            // (no higher than a leg steps: what stands higher in its way it goes into, as into a wall)
            let need = (ground(xz(place)) - place.y + t.clear_m * (PI * u).sin()).clamp(0.0, t.ground_up_m + t.clear_m);
            let may = t.clear_mps * dt + t.clear_slope * xz(place).distance(xz(f.drawn));
            let was = f.rise;
            f.rise = if (need - f.rise).abs() <= may { need } else { towards(f.rise, need, may) };
            // (what the leg's solving may add for a toe's tip in the ground: the rest of the same way, not as much again)
            let may = t.dig_mps * dt + t.clear_slope * xz(place).distance(xz(f.drawn)) - (f.rise - was).abs();
            let lift = g.curve(|c| &c.lift, u).max(f.rise);
            let s = (PI * (u / 0.8).min(1.0)).sin();
            Ask {
                place,
                heading: from_h + wrap(f.to_h - from_h) * e,
                tilt: lerp(f.from_tilt, f.to_tilt, e),
                lift,
                // standing, a step home keeps a little of the flight's shape, from level to level
                pitch: lerp((g.curve(|c| &c.pitch_sw, u) - lerp(g.curve(|c| &c.pitch_sw, 0.0), g.curve(|c| &c.pitch_sw, 1.0), u)) * t.settle_pitch, shape(|c| &c.pitch_sw, u), go),
                delta: lerp(rest_delta, shape(|c| &c.delta_sw, u), go),
                curl: g.num(|c| c.curl) * s * s,
                u,
                dug: f.dug,
                may: may.max(0.0),
            }
        };
        st.feet[i] = f;
        asks.push(ask);
    }

    // ---- the pelvis: over the feet's ground, its cycle on top, springs for its weight
    let gy = (asks[0].place.y + asks[1].place.y) * 0.5;
    // standing still, not loading a jump nor taking one up, it breathes: slowly up and down on its legs
    let calm = st.still && extra.rise == 0.0 && extra.nose == 0.0 && extra.tiptoe == 0.0;
    st.calm = towards(st.calm, if calm { 1.0 } else { 0.0 }, dt / if calm { t.breath_in_s.max(1e-3) } else { t.ease_s.max(1e-3) });
    st.breath = if st.calm > 0.0 { (st.breath + dt / t.breath_s.max(0.1)).rem_euclid(1.0) } else { 0.0 };
    let breath = |late: f32| (TAU * (st.breath - late)).sin() * st.calm;
    let want_y = gy + rig.pelvis_h - g.num(|c| c.crouch) * lerp(t.rest_crouch, 1.0, go) + g.curve(|c| &c.bob, (st.phase * 2.0).rem_euclid(1.0)) * amp + extra.rise + t.breath_m * breath(0.0);
    let k = t.pelvis_k;
    settle(&mut st.pelvis_y, &mut st.pelvis_vy, want_y, k, 1.0, dt);
    // it noses up a climb and down a descent, a share of the slope it walks
    let climb = (ground(at + fwd(heading)) - ground(at - fwd(heading))).atan2(2.0).to_degrees();
    let want_pitch = (st.accel * t.accel_lean_deg).clamp(-t.accel_lean_max_deg, t.accel_lean_max_deg) + g.num(|c| c.lean) * full * dir - climb * t.pelvis_pitch_k + extra.nose + t.breath_nose_deg * breath(0.12);
    let k = t.lean_k;
    settle(&mut st.pitch, &mut st.pitch_v, want_pitch, k, t.lean_damp, dt);
    // into the turn: + rolls the left side down
    // ... and with its feet: the side whose foot stands higher goes up
    let across = (asks[0].place.y - asks[1].place.y).atan2(2.0 * rig.foot_x()).to_degrees();
    let want_lean = (-v * w * t.turn_lean_deg).clamp(-t.turn_lean_max_deg, t.turn_lean_max_deg) - across * t.pelvis_roll_k;
    settle(&mut st.lean, &mut st.lean_v, want_lean, k, 1.0, dt);
    let c = (TAU * (st.phase - duty * 0.5)).cos();
    // towards the left foot while it stands
    let sway = left(heading) * (g.num(|c| c.sway) * c * amp);
    let roll = (-g.num(|c| c.roll) * c * amp + st.lean).to_radians();
    let pelvis_yaw = heading + (-g.num(|c| c.yaw) * (TAU * st.phase).cos() * amp * full).to_radians();
    let pelvis_at = Vec3::new(at.x + sway.x, st.pelvis_y, at.y + sway.y);
    let pelvis_rot = Mat3::from_rotation_y(pelvis_yaw) * Mat3::from_rotation_z(-roll) * Mat3::from_rotation_x(st.pitch.to_radians());
    let mut pose = MechPose {
        pelvis_at,
        pelvis_rot: Quat::from_mat3(&pelvis_rot),
        pelvis_yaw,
        torso: wrap(aim.unwrap_or(heading) - pelvis_yaw),
        arms: (-st.pitch * t.arm_lean + t.arm_bob_deg * st.pelvis_vy).clamp(-t.arm_max_deg, t.arm_max_deg),
        phase: st.phase,
        v,
        w,
        still: st.still,
        ..Default::default()
    };

    // ---- the legs. Where one cannot reach its foot from where the cycle has the pelvis (a foot to fold under it up a
    // steep climb, to stretch to down a drop, far out in a tight turn), the pelvis goes to it by what is missing, no
    // further than `reach_max_m`, and comes back when the legs let it: a body gives before a foot leaves its place.
    let reach = st.reach * (1.0 - (t.reach_back * dt).min(1.0));
    st.reach = legs(rig, t, &asks, [st.feet[0].planted, st.feet[1].planted], pelvis_rot, pelvis_yaw, reach, t.reach_max_m, ground, floor, &mut pose);
    pose.reach = st.reach;
    // where each foot is drawn in the end (a standing one too is lifted, over what its roll puts in the ground)
    for (i, f) in st.feet.iter_mut().enumerate() {
        f.drawn = pose.legs[i].place + Vec3::Y * pose.legs[i].lift;
        f.dug = pose.legs[i].lift - asks[i].lift;
    }
    // what of a standing foot's pads is in the ground as the leg has it now (its toes find their own way), the foot
    // stands higher by from the next frame
    for (i, f) in st.feet.iter_mut().enumerate().filter(|(_, f)| f.planted) {
        f.over += sole(rig, i, &pose.legs[i])[TOES..].iter().map(|q| floor(xz(*q)) - q.y - SOLE_IN_M).fold(0.0, f32::max);
    }
    pose
}

/// The legs solved for what the frame asks of the feet, from the pelvis where the pose has it; `stands` says which
/// feet are on the ground. The pelvis is moved for their reach, from `reach` and by `reach_max` at most (0: not at
/// all); returns how far it is moved now.
#[allow(clippy::too_many_arguments)]
fn legs(rig: &MechRig, t: &Tune, asks: &[Ask], stands: [bool; 2], pelvis_rot: Mat3, pelvis_yaw: f32, mut reach: Vec3, reach_max: f32, ground: &dyn Fn(Vec2) -> f32, floor: &dyn Fn(Vec2) -> f32,
        pose: &mut MechPose) -> Vec3 {
    let cycle_at = pose.pelvis_at;
    for pass in 0..REACH_PASSES {
    let pelvis_at = cycle_at + reach;
    pose.pelvis_at = pelvis_at;
    for (i, a) in asks.iter().enumerate() {
        let planted = stands[i];
        // the leg with its foot lifted `rise` more than the cycle draws
        let solve = |rise: f32| -> Option<LegOut> {
        let gp = a.place + Vec3::Y * (a.lift + rise);
        // the foot pitched so, where the leg holds it exactly with the hock's play near what the cycle draws (no
        // `play`: wherever the leg reaches); solved twice, the second time with the ankle lifted over the foot's edge
        let at_pitch = |pitch: f32, play: Option<f32>| {
            let mut edge = 0.0;
            let mut out = None;
            for _ in 0..2 {
                let want = ankle_of(rig, t, gp + Vec3::Y * edge, a.heading, a.tilt, pitch);
                let s = solve_leg(rig, i, pelvis_at, pelvis_rot, pelvis_yaw, want, a.heading, a.tilt + pitch, a.delta, play)?;
                edge = s.edge;
                out = Some((s, want, pitch));
            }
            out
        };
        // the foot's pitch is a wish and so is the hock's play; its place is not. Where the leg cannot hold the foot
        // so, the two give way together, as little as they must: the pitch comes back towards level while the hock
        // leaves what the cycle draws; a lifted foot far ahead of its hip then turns its toes up. Each way is walked
        // only as far as it must be, so the pose never jumps from a frame to the next
        let play = t.delta_play_deg;
        type Way<'a> = &'a dyn Fn(f32) -> Option<(Solved, Vec3, f32)>;
        let ways: [Way; 2] = [
            &|k| at_pitch(a.pitch * (1.0 - k), Some(play + (180.0 - play) * k * k)),
            &|k| if planted { None } else { at_pitch(-t.toes_up_max_deg * k, Some(180.0)) },
        ];
        let mut got = at_pitch(a.pitch, Some(play));
        for way in ways {
            if got.is_some() {
                break;
            }
            // the first place along the way where the leg holds (the way's end may not, where its middle does: the
            // foot too far down meets the shin), then as near its start as it holds
            const STEPS: usize = 8;
            let Some((n, first)) = (1..=STEPS).find_map(|n| way(n as f32 / STEPS as f32).map(|s| (n, s))) else { continue };
            let (mut lo, mut hi) = ((n - 1) as f32 / STEPS as f32, n as f32 / STEPS as f32);
            got = Some(first);
            for _ in 0..4 {
                let mid = (lo + hi) * 0.5;
                match way(mid) {
                    Some(s) => (hi, got) = (mid, Some(s)),
                    None => lo = mid,
                }
            }
        }
        let (s, want, pitch) = got.or_else(|| at_pitch(0.0, None))?;
        Some(LegOut { tilt: a.tilt, ..leg_out(rig, t, i, pelvis_at, pelvis_rot, &s, want, planted, a.place, a.heading, pitch, a.curl, a.lift + rise, a.u, if planted { floor } else { ground }) })
        };
        // a lifted foot whose toe would go into the ground (a step, a bank ahead of it: the toe is already bent up as
        // far as it goes) rises by as much; and so does a standing one rolled onto its front toe whose side toes,
        // carried with the heel and bent up as far as they go, meet something (a block of rubble beside it)
        let mut rise = 0.0;
        for _ in 0..3 {
            let Some(leg) = solve(rise) else { break };
            pose.legs[i] = leg;
            let dig = if !planted {
                (0..TOES).map(|k| toe_tip(rig, i, &leg, k)).map(|q| ground(xz(q)) - q.y).fold(0.0, f32::max)
            } else if leg.pitch > t.side_toe_off_deg {
                [OUTER, INNER].iter().map(|k| toe_tip(rig, i, &leg, *k)).map(|q| floor(xz(q)) - q.y - SOLE_IN_M).fold(0.0, f32::max)
            } else {
                0.0
            };
            if dig <= 0.002 {
                break;
            }
            rise += dig;
        }
        // ... no faster than a foot goes up or down: a toe's tip that is over a bank's edge from a frame to the next
        // (the foot rolling, the ground come or gone) is lifted out of it in a few frames, and set down again so
        let got = pose.legs[i].lift - a.lift;
        // ... and no higher than a leg steps, all told (a bank taller than that ahead of a toe: the leg has no such
        // step in it, and was thrown about looking for one)
        let most = if a.may.is_finite() { (t.ground_up_m + t.clear_m - a.lift).max(0.0) } else { f32::INFINITY };
        let kept = got.max(a.dug - a.may).min(a.dug + a.may).min(most).max(0.0);
        if kept != got && let Some(leg) = solve(kept) {
            pose.legs[i] = leg;
        }
    }
    let short: Vec3 = pose.legs.iter().map(|l| l.want - l.ankle_at).sum();
    if short.length() < REACH_NEAR_M || pass + 1 == REACH_PASSES || reach_max <= 0.0 {
        break;
    }
    reach = (reach + short).clamp_length_max(reach_max);
    }
    reach
}

/// The solved leg as the model's nodes turn: the four joints, the toes, the piston.
#[allow(clippy::too_many_arguments)]
fn leg_out(rig: &MechRig, tune: &Tune, i: usize, pelvis_at: Vec3, pelvis_rot: Mat3, s: &Solved, want: Vec3, planted: bool, place: Vec3, heading: f32, pitch: f32,
           curl: f32, lift: f32, u: f32, ground: &dyn Fn(Vec2) -> f32) -> LegOut {
    let sd = side(i);
    let p = s.planar;
    let thigh = Mat3::from_rotation_y(s.yaw.to_radians()) * Mat3::from_rotation_z(-s.roll.to_radians()) * Mat3::from_rotation_x(p.hip.to_radians());
    let foot_l = Mat3::from_rotation_x(p.ankle.to_radians()) * Mat3::from_rotation_z(-s.ankle_roll.to_radians());
    // the nodes in the world, down the leg
    let r_thigh = pelvis_rot * thigh;
    let r_shin = r_thigh * Mat3::from_rotation_x(p.knee.to_radians());
    let r_meta = r_shin * Mat3::from_rotation_x(p.hock.to_radians());
    let r_foot = r_meta * foot_l;
    let knee = pelvis_at + pelvis_rot * mx(rig.ball, sd) + r_thigh * mx(rig.knee, sd);
    let hock = knee + r_shin * mx(rig.hock, sd);
    let ankle = hock + r_meta * mx(rig.ankle, sd);
    // the piston: the rod and the barrel each turned towards the other's pin
    let (rod, cyl) = (hock + r_meta * mx(rig.pin_rod, sd), ankle + r_foot * mx(rig.pin_cyl, sd));
    let rest = mx(rig.ankle + rig.pin_cyl - rig.pin_rod, sd).normalize_or_zero();
    let look = |from: Vec3, to: Vec3| if to.length_squared() > 1e-9 { Quat::from_rotation_arc(from, to.normalize()) } else { Quat::IDENTITY };
    let foot = FootPose { rot: r_foot, ankle_at: ankle, planted: planted.then_some((place, heading)), pitch, curl, ankle: p.ankle };
    LegOut {
        yaw: s.yaw,
        roll: s.roll,
        planar: p,
        ankle_roll: s.ankle_roll,
        thigh: Quat::from_mat3(&thigh),
        shin: Quat::from_rotation_x(p.knee.to_radians()),
        meta: Quat::from_rotation_x(p.hock.to_radians()),
        foot: Quat::from_mat3(&foot_l),
        toes: toes(rig, tune, i, &foot, ground),
        rod: look(rest, r_meta.transpose() * (cyl - rod)),
        cyl: look(-rest, r_foot.transpose() * (rod - cyl)),
        ankle_at: ankle,
        want,
        miss: s.miss.max(ankle.distance(s.at)),
        planted,
        place,
        heading,
        pitch,
        tilt: 0.0,
        lift,
        u,
        foot_rot: Quat::from_mat3(&r_foot),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The walk's data as the game ships it.
    fn gaits() -> Gaits {
        Gaits::from_toml(include_str!("../../config/mech_gait.toml")).expect("config/mech_gait.toml reads")
    }

    /// The redrawn mech's legs: the model's nodes and its HULL's `walker` extra (ratti_mech_nuovo.glb).
    fn rig() -> MechRig {
        let v = Vec3::new;
        let (root, mid, tip) = (-0.22355, 0.004266, -0.13225);
        let toes = [
            Toe { root: v(0.0, root, 0.34812), mid: v(0.0, mid, 0.40102), tip: v(0.0, tip, 0.5035), lim: [[-47.0, 61.0], [-18.0, 20.0]] },
            Toe { root: v(0.20462, root, 0.28164), mid: v(0.23572, mid, 0.32444), tip: v(0.2959, tip, 0.4074), lim: [[-47.0, 37.0], [-18.0, 20.0]] },
            Toe { root: v(-0.20462, root, 0.28164), mid: v(-0.23572, mid, 0.32444), tip: v(-0.2959, tip, 0.4074), lim: [[-47.0, 37.0], [-18.0, 20.0]] },
            Toe { root: v(0.0, root, -0.34812), mid: v(0.0, mid, -0.21502), tip: v(0.0, tip, -0.4164), lim: [[-42.0, 27.0], [-18.0, 20.0]] },
        ];
        let limits = LegLimits { hip: [-42.0, 55.0], knee: [-37.0, 43.0], hock: [-31.0, 58.0], ankle: [-49.0, 18.0], hock_ankle_min: -46.0, hip_knee_max: 76.0, delta: [-40.0, 60.0] };
        MechRig::from_nodes(2.35495, v(0.9215, 0.0, 0.00341), v(0.51877, -0.61945, 0.75939), v(0.0, -0.70137, -1.48635), v(0.0, -0.68259, 0.78498), toes,
                            v(0.0, -0.23038, -0.11092), v(0.0, -0.0529, -0.28328), limits, [-8.0, -36.0], [-43.0, 38.0], 4.0, [27.0, 1.15], 0.30, 0.12, 0.06)
    }

    /// A stretch of a drive: from `from` to `to` seconds, the speed asked (m/s) and the turn asked (rad/s).
    struct Leg(f32, f32, f32, f32);

    /// The five drives the walk is tried on: a march with a curve and a stop, a slow walk, a run, a turn on the spot
    /// one way and the other, a reverse.
    fn drives() -> Vec<(&'static str, f32, Vec<Leg>)> {
        vec![
            ("march", 14.0, vec![Leg(1.0, 5.5, 3.8, 0.0), Leg(5.5, 9.5, 3.8, 0.42), Leg(9.5, 11.0, 3.8, 0.0)]),
            ("slow", 16.0, vec![Leg(1.0, 6.0, 1.2, 0.0), Leg(6.0, 11.0, 1.2, 0.2), Leg(11.0, 13.0, 1.2, 0.0)]),
            ("run", 12.0, vec![Leg(1.0, 5.0, 8.4, 0.0), Leg(5.0, 8.0, 8.4, 0.5), Leg(8.0, 9.5, 8.4, 0.0)]),
            ("spot", 9.0, vec![Leg(1.0, 4.0, 0.0, 0.9), Leg(5.0, 8.0, 0.0, -0.9)]),
            ("back", 9.0, vec![Leg(1.0, 6.5, -2.0, 0.0)]),
        ]
    }

    /// The body driven for `secs` seconds as `legs` ask (it speeds up by 5 m/s² and 2.5 rad/s² at most), a pose every
    /// `dt`, on the ground `ground`.
    fn drive(secs: f32, legs: &[Leg], dt: f32, ground: &dyn Fn(Vec2) -> f32) -> Vec<MechPose> {
        let (rig, gaits) = (rig(), gaits());
        let mut st = GaitState::default();
        let (mut at, mut h, mut v, mut w) = (Vec2::ZERO, 0.0f32, 0.0f32, 0.0f32);
        let mut out = Vec::new();
        for i in 0..(secs / dt) as usize {
            let t = i as f32 * dt;
            let (tv, tw) = legs.iter().find(|l| l.0 <= t && t < l.1).map_or((0.0, 0.0), |l| (l.2, l.3));
            v += (tv - v).clamp(-5.0 * dt, 5.0 * dt);
            w += (tw - w).clamp(-2.5 * dt, 2.5 * dt);
            h += w * dt;
            at += fwd(h) * (v * dt);
            out.push(walk(&rig, &gaits, &mut st, at, h, None, dt, ground));
        }
        out
    }

    const DT: f32 = 1.0 / 60.0;

    fn flat(_: Vec2) -> f32 {
        0.0
    }

    /// Frames as long as a slow machine's, seconds: the game hands the walk a tenth of a second at most, and Bevy's
    /// clock a quarter.
    const LONG: [f32; 3] = [0.1, 0.25, 0.5];

    #[test]
    fn a_spring_stepped_by_frames_of_any_length_goes_as_one_stepped_finely() {
        // the walk's springs: the heading's, the arms' roof's, the pelvis', the lean's, the pitch's (it swings back a
        // little), and one damped harder
        for (k, damp) in [(1.0 / 0.07, 1.0), (12.0, 1.0), (16.0, 1.0), (9.0, 1.0), (9.0, 0.8), (9.0, 1.3)] {
            for dt in LONG.into_iter().chain([DT]) {
                // Arrange: 21 off its rest (the arms' roof from its highest to its lowest), still or moving
                for v0 in [0.0f32, 90.0, -90.0] {
                    let (mut x, mut v) = (38.0f32, v0);
                    let (mut fine, mut fine_v, fine_dt) = (38.0f64, v0 as f64, 1e-5f64);
                    let (k2, d2) = (k as f64, damp as f64);
                    for n in 1..=10 {
                        // Act: a frame at once, and the same time in steps of ten microseconds
                        settle(&mut x, &mut v, 17.0, k, damp, dt);
                        for _ in 0..(dt as f64 / fine_dt).round() as usize {
                            fine_v += (k2 * k2 * (17.0 - fine) - 2.0 * d2 * k2 * fine_v) * fine_dt;
                            fine += fine_v * fine_dt;
                        }
                        // Assert
                        let what = format!("k {k} damp {damp} frames of {dt} s, from {v0}/s, frame {n}");
                        assert!((x as f64 - fine).abs() < 0.02 && (v as f64 - fine_v).abs() < 0.5, "{what}: at {x} going {v}, stepped finely {fine} going {fine_v}");
                        // from rest, damped in full: never past its rest, never further than it began
                        assert!(v0 != 0.0 || damp < 1.0 || (16.999..=38.0).contains(&x), "{what}: at {x}");
                    }
                    // a second on (the slowest of them, damped harder, is still coming in)
                    assert!(dt < 0.1 || (x - 17.0).abs() < 0.5, "k {k} damp {damp}: {x} after ten frames of {dt} s");
                }
            }
        }
    }

    #[test]
    fn a_spring_gone_off_comes_back_to_its_rest() {
        for (x0, v0) in [(f32::NAN, 0.0), (3.0, f32::INFINITY), (f32::NEG_INFINITY, f32::NAN)] {
            let (mut x, mut v) = (x0, v0);
            settle(&mut x, &mut v, 17.0, 12.0, 1.0, 0.1);
            assert_eq!((x, v), (17.0, 0.0), "from {x0} going {v0}");
        }
    }

    #[test]
    fn walked_at_frames_as_long_as_a_slow_machines_the_pelvis_keeps_its_height_and_stays_upright() {
        // Arrange: the height it stands at
        let rest = drive(2.0, &[], DT, &flat).last().expect("a pose").pelvis_at.y;
        for dt in LONG {
            for (name, secs, legs) in drives() {
                // Act
                let poses = drive(secs, &legs, dt, &flat);
                // Assert
                for (n, p) in poses.iter().enumerate() {
                    let (y, tilt) = (p.pelvis_at.y, (p.pelvis_rot * Vec3::Y).angle_between(Vec3::Y).to_degrees());
                    assert!((y - rest).abs() < PELVIS_OFF_M && tilt < PELVIS_TILT_DEG, "{name} at frames of {dt} s, frame {n}: the pelvis at {y} m (it stands at {rest}), {tilt} degrees off upright");
                }
            }
        }
    }

    /// At frames that long the pelvis is never further than this from the height it stands at, metres (a run drops it
    /// a hand; gone off, the spring had it tens of metres away), nor tilted more than this, degrees.
    const PELVIS_OFF_M: f32 = 0.5;
    const PELVIS_TILT_DEG: f32 = 25.0;

    #[test]
    fn a_curve_is_flat_at_its_keys_and_eased_between() {
        // Arrange
        let c = Curve(vec![[0.0, 1.0], [0.5, 3.0], [1.0, 2.0]]);
        // Act, Assert: the keys' values at the keys, half way between two keys half way between their values, and
        // barely leaving a key (flat there)
        assert_eq!((c.at(-1.0), c.at(0.0), c.at(0.5), c.at(1.0), c.at(2.0)), (1.0, 1.0, 3.0, 2.0, 2.0));
        assert!((c.at(0.25) - 2.0).abs() < 1e-6);
        assert!((c.at(0.01) - 1.0).abs() < 0.01);
    }

    #[test]
    fn the_shipped_cycles_read_and_come_slowest_first() {
        let g = gaits();
        assert!(g.cycles.len() >= 2);
        assert!(g.cycles.windows(2).all(|w| w[0].speed < w[1].speed));
    }

    #[test]
    fn the_shipped_cycles_join_standing_and_flight_without_a_step() {
        // a foot's pitch and its hock's play at the end of its standing are those at the start of its flight, and
        // back again at the touch: nothing jumps when it lifts or lands
        for c in gaits().cycles {
            for (st, sw) in [(&c.pitch_st, &c.pitch_sw), (&c.delta_st, &c.delta_sw)] {
                assert!((st.at(1.0) - sw.at(0.0)).abs() < 1e-3 && (sw.at(1.0) - st.at(0.0)).abs() < 1e-3, "{}", c.name);
            }
            assert!(c.lift.at(0.0).abs() < 1e-6 && c.lift.at(1.0).abs() < 1e-6 && c.go.at(0.0).abs() < 1e-6 && (c.go.at(1.0) - 1.0).abs() < 1e-6, "{}", c.name);
        }
    }

    #[test]
    fn a_cycle_without_a_stride_is_refused() {
        // Arrange: the shipped data with the first stride at nothing
        let text = include_str!("../../config/mech_gait.toml").replacen("stride = 2.0", "stride = 0.0", 1);
        // Act
        let got = Gaits::from_toml(&text);
        // Assert
        assert!(got.is_err_and(|e| e.contains("stride")));
    }

    #[test]
    fn standing_it_rests_on_both_feet_at_its_height() {
        // Act: two seconds without moving
        let poses = drive(2.0, &[], DT, &flat);
        // Assert
        let (rig, p) = (rig(), poses[poses.len() - 1]);
        assert!(p.still && p.legs.iter().all(|l| l.planted && l.miss < 1e-3 && l.pitch.abs() < 1e-3));
        assert!((p.pelvis_at.y - rig.pelvis_h).abs() < 0.05, "{}", p.pelvis_at.y);
    }

    #[test]
    fn standing_still_it_breathes_on_feet_that_stay_put_and_stops_as_it_walks() {
        // Arrange, Act: ten seconds standing, then four walking
        let tune = gaits().tune;
        let poses = drive(14.0, &[Leg(10.0, 14.0, 1.2, 0.0)], DT, &flat);
        let (still, walking) = poses.split_at((10.0 / DT) as usize);
        // Assert: once the breath has come the pelvis goes up and down by it, slowly, and its feet stay where they are
        let calm = &still[(3.0 / DT) as usize..];
        let ys = calm.iter().map(|p| p.pelvis_at.y);
        let (lo, hi) = (ys.clone().fold(f32::MAX, f32::min), ys.fold(f32::MIN, f32::max));
        assert!((hi - lo - 2.0 * tune.breath_m).abs() < 0.3 * tune.breath_m, "it breathes {} m, of {}", hi - lo, 2.0 * tune.breath_m);
        assert!(calm.windows(2).all(|w| (w[1].pelvis_at.y - w[0].pelvis_at.y).abs() < 2.0 * TAU * tune.breath_m / tune.breath_s * DT));
        assert!(calm.iter().all(|p| p.still && (0..2).all(|i| p.legs[i].planted && p.legs[i].place == calm[0].legs[i].place && p.legs[i].miss < 1e-3)));
        // ... and walking, the pelvis' height is the walk's alone: the same as that of a walk that never stood
        let never = drive(4.0, &[Leg(0.0, 4.0, 1.2, 0.0)], DT, &flat);
        let (a, b) = (walking[walking.len() - 1], never[never.len() - 1]);
        assert!((a.pelvis_at.y - b.pelvis_at.y).abs() < 2e-3, "{} against {}", a.pelvis_at.y, b.pelvis_at.y);
    }

    #[test]
    fn every_foot_is_reached_with_every_joint_in_range_on_the_five_drives() {
        let rig = rig();
        let lim = rig.leg.limits;
        let inside = |v: f32, r: [f32; 2]| v >= r[0] - 0.05 && v <= r[1] + 0.05;
        for (name, secs, legs) in drives() {
            for (n, p) in drive(secs, &legs, DT, &flat).iter().enumerate() {
                for (i, l) in p.legs.iter().enumerate() {
                    let j = l.planar;
                    assert!(l.miss < 2e-3, "{name} frame {n} leg {i}: the ankle is {} m off", l.miss);
                    assert!(inside(j.hip, lim.hip) && inside(j.knee, lim.knee) && inside(j.hock, lim.hock) && inside(j.ankle, lim.ankle), "{name} frame {n} leg {i}: {j:?}");
                    assert!(j.hock + j.ankle >= lim.hock_ankle_min - 0.05 && j.hip + j.knee <= lim.hip_knee_max + 0.05, "{name} frame {n} leg {i}: {j:?}");
                    assert!(inside(l.yaw * side(i), rig.yaw) && l.ankle_roll.abs() <= rig.ankle_roll + 0.01, "{name} frame {n} leg {i}: yaw {} roll {}", l.yaw, l.ankle_roll);
                    for (k, t) in l.toes.iter().enumerate() {
                        let up = if rig.toe_axis(i, k).cross(mx(rig.toes[k].mid, side(i))).y > 0.0 { 1.0 } else { -1.0 };
                        assert!((0..2).all(|h| inside((up * t[h]).to_degrees(), rig.toes[k].lim[h])), "{name} frame {n} leg {i} toe {k}: {t:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn a_standing_foot_stays_where_it_touched() {
        for (name, secs, legs) in drives() {
            let poses = drive(secs, &legs, DT, &flat);
            for w in poses.windows(2) {
                for i in 0..2 {
                    let (a, b) = (w[0].legs[i], w[1].legs[i]);
                    if a.planted && b.planted {
                        assert!(a.place == b.place && a.heading == b.heading, "{name} leg {i}: {:?} -> {:?}", a.place, b.place);
                    }
                }
            }
        }
    }

    #[test]
    fn nothing_snaps_from_a_frame_to_the_next() {
        // the fastest true motion is a running leg's swing, under 12 degrees a frame at 60 a second: a jump is more
        const MOST: f32 = 14.0;
        for (name, secs, legs) in drives() {
            let poses = drive(secs, &legs, DT, &flat);
            for (n, w) in poses.windows(2).enumerate() {
                for i in 0..2 {
                    let (a, b) = (w[0].legs[i], w[1].legs[i]);
                    let turns = [(a.yaw, b.yaw), (a.roll, b.roll), (a.planar.hip, b.planar.hip), (a.planar.knee, b.planar.knee), (a.planar.hock, b.planar.hock), (a.planar.ankle, b.planar.ankle)];
                    assert!(turns.iter().all(|(x, y)| (x - y).abs() < MOST), "{name} frame {n} leg {i}: {:?} -> {:?}", a.planar, b.planar);
                    for k in 0..TOES {
                        assert!((0..2).all(|h| (a.toes[k][h] - b.toes[k][h]).to_degrees().abs() < MOST), "{name} frame {n} leg {i} toe {k}: {:?} -> {:?}", a.toes[k], b.toes[k]);
                    }
                }
            }
        }
    }

    #[test]
    fn a_toe_is_never_under_the_ground_and_a_standing_ones_tip_stays_put() {
        let rig = rig();
        for (name, secs, legs) in drives() {
            let poses = drive(secs, &legs, DT, &flat);
            // each toe's tip where it first lay under the standing foot
            let mut lay: [[Option<Vec3>; TOES]; 2] = [[None; TOES]; 2];
            for (n, p) in poses.iter().enumerate() {
                for (i, l) in p.legs.iter().enumerate() {
                    for (k, lay) in lay[i].iter_mut().enumerate() {
                        let tip = toe_tip(&rig, i, l, k);
                        assert!(tip.y > -0.005, "{name} frame {n} leg {i} toe {k}: its tip is {} m under the ground", -tip.y);
                        if !l.planted || tip.y > 0.012 {
                            *lay = None;
                        } else {
                            let first = *lay.get_or_insert(tip);
                            assert!(first.distance(tip) < 0.05, "{name} frame {n} leg {i} toe {k}: its tip moved {} m on the ground", first.distance(tip));
                        }
                    }
                }
            }
        }
    }

    /// Where each foot of a drive touched the ground, in order: (leg, place).
    fn touches(poses: &[MechPose]) -> Vec<(usize, Vec3)> {
        let mut out = Vec::new();
        for w in poses.windows(2) {
            for i in 0..2 {
                if !w[0].legs[i].planted && w[1].legs[i].planted {
                    out.push((i, w[1].legs[i].place));
                }
            }
        }
        out
    }

    #[test]
    fn the_cycle_goes_on_with_the_distance_not_the_time() {
        // Arrange: the same straight march, seen 60 and 30 times a second
        let legs = [Leg(0.5, 8.0, 3.8, 0.0)];
        // Act
        let (fine, coarse) = (touches(&drive(8.0, &legs, 1.0 / 60.0, &flat)), touches(&drive(8.0, &legs, 1.0 / 30.0, &flat)));
        // Assert: the same steps in the same places (the body itself is a few centimetres off, driven in coarser frames)
        assert!(fine.len() > 10 && fine.len() == coarse.len(), "{} and {} steps", fine.len(), coarse.len());
        for (a, b) in fine.iter().zip(&coarse) {
            assert!(a.0 == b.0 && a.1.distance(b.1) < 0.15, "{a:?} {b:?}");
        }
    }

    #[test]
    fn in_a_turn_the_outer_foot_steps_further() {
        // Arrange: a march turning left all the way: the right foot is the outer one
        let poses = drive(12.0, &[Leg(0.5, 12.0, 3.8, 0.42)], DT, &flat);
        // Act: each foot's last steps' lengths
        let t = touches(&poses);
        let step = |i: usize| {
            let p: Vec<Vec3> = t.iter().filter(|s| s.0 == i).map(|s| s.1).collect();
            p[p.len() - 4..].windows(2).map(|w| w[0].distance(w[1])).sum::<f32>() / 3.0
        };
        // Assert: the feet's circles are 2.88 m apart, a turn of 0.42 rad/s at 3.8 m/s is a circle of 9 m: the outer
        // foot's steps are a third longer
        assert!(step(1) > step(0) * 1.2, "outer {} inner {}", step(1), step(0));
    }

    #[test]
    fn turned_on_the_spot_it_ends_with_both_feet_home_under_it() {
        // Arrange
        let (rig, tune) = (rig(), gaits().tune);
        // Act: a turn of nearly half a circle, then rest
        let poses = drive(7.0, &[Leg(0.5, 4.0, 0.0, 0.9)], DT, &flat);
        // Assert: it stepped round, and stands with each foot at its place under the body as it now faces
        let p = poses[poses.len() - 1];
        // 0.9 rad/s for 3.5 s: what it loses speeding up it turns on slowing down
        let heading = 0.9 * 3.5;
        assert!(touches(&poses).len() >= 6, "{} steps", touches(&poses).len());
        assert!(p.still && (p.pelvis_yaw - heading).abs() < 0.02, "still {} heading {} of {heading}", p.still, p.pelvis_yaw);
        for (i, l) in p.legs.iter().enumerate() {
            assert!(l.planted && xz(l.place).distance(home(&rig, i, Vec2::ZERO, heading, 0.0)) <= tune.settle_m + 1e-3 && wrap(l.heading - heading).abs() <= tune.settle_rad + 1e-3, "leg {i}: {l:?}");
        }
    }

    #[test]
    fn on_slopes_in_a_crater_and_through_a_ford_every_foot_is_reached_and_no_toe_goes_into_the_ground() {
        // Arrange: a climb and a descent of 20 cm a metre, a slope of 15 cm a metre across the way, a crater 10 m wide
        // and 1.2 m deep, a ford half a metre deep; all walked slowly
        let grounds: [(&str, &dyn Fn(Vec2) -> f32); 5] = [
            ("climb", &|p| 0.2 * p.y.max(4.0) - 0.8),
            ("descent", &|p| -0.2 * p.y.max(4.0) + 0.8),
            ("across", &|p| 0.15 * p.x * ((p.y - 3.0) / 3.0).clamp(0.0, 1.0)),
            ("crater", &|p| {
                let d = p.distance(Vec2::new(0.5, 12.0)) / 5.0;
                if d < 1.0 { -1.2 * (1.0 - d * d) } else { 0.0 }
            }),
            ("ford", &|p| -0.5 * ((p.y - 5.0) / 2.0).clamp(0.0, 1.0) * ((16.0 - p.y) / 2.0).clamp(0.0, 1.0)),
        ];
        let rig = rig();
        for (name, ground) in grounds {
            // Act
            let poses = drive(22.0, &[Leg(0.5, 20.0, 1.2, 0.0)], DT, ground);
            // Assert
            for (n, p) in poses.iter().enumerate() {
                for (i, l) in p.legs.iter().enumerate() {
                    assert!(l.miss < 2e-3, "{name} frame {n} leg {i}: the ankle is {} m off", l.miss);
                    for k in 0..TOES {
                        let tip = toe_tip(&rig, i, l, k);
                        assert!(tip.y - ground(xz(tip)) > -0.03, "{name} frame {n} leg {i} toe {k}: its tip is {} m under the ground", ground(xz(tip)) - tip.y);
                    }
                }
            }
        }
    }

    #[test]
    fn running_a_curve_on_a_slope_the_pelvis_gives_and_every_foot_is_reached() {
        // Arrange: a slope of 20 degrees, down the way and up it; a run as fast as the game's mech with a curve of a
        // radian a second in it (in the game it left a foot half a metre from its place)
        let run = [Leg(0.5, 2.5, 6.8, 0.0), Leg(2.5, 3.9, 6.8, 1.05), Leg(3.9, 6.0, 6.8, 0.0)];
        let most = gaits().tune.reach_max_m;
        let k = 20f32.to_radians().tan();
        for (name, slope) in [("down", -k), ("up", k)] {
            let ground = move |p: Vec2| slope * p.y;
            // Act
            let poses = drive(7.0, &run, DT, &ground);
            // Assert: no foot is left behind, and the pelvis went to the legs by no more than it may
            for (n, p) in poses.iter().enumerate() {
                for (i, l) in p.legs.iter().enumerate() {
                    assert!(l.miss < 0.01, "{name} frame {n} leg {i}: the ankle is {} m off", l.miss);
                }
                assert!(p.reach.length() <= most + 1e-4, "{name} frame {n}: the pelvis went {} m", p.reach.length());
            }
            assert!(poses.iter().any(|p| p.reach.length() > 0.02), "{name}: the pelvis never had to give");
        }
        // and on the flat the same run leaves the pelvis where the cycle has it
        assert!(drive(7.0, &run, DT, &flat).iter().all(|p| p.reach == Vec3::ZERO));
    }

    /// Steps of voxels as the game draws them: four of 25 cm up, a landing, two of 50 cm down, each 1.5 m long.
    fn stairs(p: Vec2) -> f32 {
        const UP: [f32; 7] = [0.25, 0.5, 0.75, 1.0, 1.0, 0.5, 0.0];
        if p.y < 8.0 { 0.0 } else { UP[(((p.y - 8.0) / 1.5) as usize).min(UP.len() - 1)] }
    }

    /// The same eased on a grid half a metre fine, as the game hands them to the walk.
    fn eased_stairs(p: Vec2) -> f32 {
        let q = p / 0.5;
        let (c, f) = (q.floor(), q - q.floor());
        let h = |dx: f32, dz: f32| stairs((c + Vec2::new(dx, dz)) * 0.5);
        let (a, b) = (h(0.0, 0.0) + (h(1.0, 0.0) - h(0.0, 0.0)) * f.x, h(0.0, 1.0) + (h(1.0, 1.0) - h(0.0, 1.0)) * f.x);
        a + (b - a) * f.y
    }

    #[test]
    fn up_and_down_voxel_steps_no_standing_sole_is_in_the_step_and_nothing_snaps() {
        let (rig, gaits) = (rig(), gaits());
        // Arrange: at the slow pace, the march and the run, at the game's 60 frames a second
        for speed in [1.2, 3.8, 6.8f32] {
            let mut st = GaitState::default();
            let (mut z, mut v) = (0.0f32, 0.0f32);
            let mut was: Option<MechPose> = None;
            let mut deepest = 0.0f32;
            // Act
            while z < 24.0 {
                v = (v + 5.0 * DT).min(speed);
                z += v * DT;
                let p = walk_on(&rig, &gaits, &mut st, Vec2::new(0.0, z), 0.0, None, DT, &eased_stairs, &stairs);
                // Assert: the ankles where the walk wants them, no point of a standing sole under the step it stands on
                for (i, l) in p.legs.iter().enumerate() {
                    assert!(l.miss < 2e-3, "{speed} m/s at {z}: leg {i}'s ankle is {} m off", l.miss);
                    if l.planted {
                        deepest = sole(&rig, i, l).iter().map(|q| stairs(xz(*q)) - q.y).fold(deepest, f32::max);
                    }
                }
                // ... and no joint jumps from a frame to the next
                if let Some(a) = was {
                    for i in 0..2 {
                        let (a, b) = (a.legs[i].planar, p.legs[i].planar);
                        let turn = [(a.hip, b.hip), (a.knee, b.knee), (a.hock, b.hock), (a.ankle, b.ankle)].iter().map(|(x, y)| (x - y).abs()).fold(0.0, f32::max);
                        assert!(turn < 14.0, "{speed} m/s at {z}: leg {i} turns {turn} degrees in a frame");
                    }
                }
                was = Some(p);
            }
            // (a sole is let that far in before the foot is raised, `SOLE_IN_M`; the rest is the sums' rounding)
            assert!(deepest < SOLE_IN_M + 5e-4, "{speed} m/s: a standing sole is {deepest} m in a step");
        }
    }

    #[test]
    fn a_foot_is_set_on_the_ground_where_it_lands() {
        // Arrange: a slope across the way, 12 cm up for each metre forward
        let slope = |p: Vec2| 0.12 * p.y;
        // Act
        let poses = drive(8.0, &[Leg(0.5, 8.0, 1.2, 0.0)], DT, &slope);
        // Assert: every foot stands at the ground's height where it is and takes its slope (toes up: 6.8 degrees), and
        // the pelvis has climbed with the feet
        for p in &poses {
            for l in p.legs.iter().filter(|l| l.planted) {
                assert!((l.place.y - slope(xz(l.place))).abs() < 1e-4 && (l.tilt + 0.12f32.atan().to_degrees()).abs() < 0.01, "{:?} tilt {}", l.place, l.tilt);
            }
        }
        let (first, last) = (poses[0], poses[poses.len() - 1]);
        assert!(last.pelvis_at.y - first.pelvis_at.y > 0.8, "{} -> {}", first.pelvis_at.y, last.pelvis_at.y);
    }

    /// A jump as the game flies it (data/base/upgrades.toml `[hull.mech]`): its three parts' seconds, how far and how
    /// high over the straight line.
    const JUMP: (f32, f32, f32, f32, f32) = (0.4, 1.6, 0.5, 30.0, 6.0);

    /// The jump flown from standing on `ground`: a pose a frame with its part (0 loading, 1 in the air, 2 landed)
    /// and the line the feet would stand on.
    fn jump(ground: &dyn Fn(Vec2) -> f32) -> Vec<(usize, f32, MechPose)> {
        let (rig, gaits) = (rig(), gaits());
        let (crouch, flight, land, range, apex) = JUMP;
        let mut st = GaitState::default();
        let (from, to) = (Vec2::ZERO, Vec2::new(0.0, range));
        for _ in 0..30 {
            walk(&rig, &gaits, &mut st, from, 0.0, None, DT, ground);
        }
        let mut out = Vec::new();
        for i in 0..((crouch + flight + land) / DT) as usize {
            let t = i as f32 * DT;
            let (part, at, line, leap_now) = if t < crouch {
                (0, from, ground(from), Leap::Crouch(t / crouch))
            } else if t < crouch + flight {
                let u = (t - crouch) / flight;
                (1, from.lerp(to, u), lerp(ground(from), ground(to), u) + 4.0 * u * (1.0 - u) * apex, Leap::Flight(u))
            } else {
                (2, to, ground(to), Leap::Land((t - crouch - flight) / land))
            };
            out.push((part, line, leap(&rig, &gaits, &mut st, at, line, 0.0, None, DT, ground, leap_now)));
        }
        out
    }

    #[test]
    fn the_shipped_jumps_shapes_meet_from_a_part_to_the_next() {
        // Arrange
        let j = gaits().jump;
        // Act / Assert: what a part ends with, the next starts with; the feet leave and meet the ground at its height
        assert_eq!(j.tiptoe.at(1.0), j.toe.at(0.0));
        assert_eq!(j.jet_crouch.at(1.0), j.jet_fly.at(0.0));
        assert_eq!(j.jet_fly.at(1.0), j.jet_land.at(0.0));
        assert_eq!(j.nozzle_crouch.at(1.0), j.nozzle.at(0.0));
        assert_eq!(j.nozzle.at(1.0), j.nozzle_land.at(0.0));
        assert_eq!((j.tuck.at(0.0), j.tuck.at(1.0), j.feet_back.at(0.0), j.feet_back.at(1.0)), (0.0, 0.0, 0.0, 0.0));
        assert_eq!((j.crouch.at(0.0), j.land.at(1.0), j.jet_crouch.at(0.0), j.jet_land.at(1.0)), (0.0, 0.0, 0.0, 0.0));
        // the torso's nozzles never past what the model lets them (ratti_mech_nuovo.py JOINTS `jet`)
        for k in 0..=100 {
            let u = k as f32 / 100.0;
            for c in [&j.nozzle_crouch, &j.nozzle, &j.nozzle_land] {
                assert!((-67.0..=9.0).contains(&c.at(u)), "the nozzles at {u}: {}", c.at(u));
            }
        }
    }

    #[test]
    fn a_jump_loads_the_legs_lifts_the_feet_and_lands_on_them() {
        // Arrange / Act
        let (rig, poses) = (rig(), jump(&flat));
        let standing = poses[0].2.pelvis_at.y;
        // Assert: loading, both feet stand where they stood, every one reached, and the pelvis sinks a good 20 cm
        let load: Vec<&MechPose> = poses.iter().filter(|p| p.0 == 0).map(|p| &p.2).collect();
        assert!(load.iter().all(|p| p.legs.iter().all(|l| l.planted && l.miss < 0.01 && l.place == load[0].legs[0].place.with_x(l.place.x))));
        let low = load.iter().map(|p| p.pelvis_at.y).fold(f32::MAX, f32::min);
        assert!(standing - low > 0.2, "the pelvis sank {} m", standing - low);
        // in the air no foot stands; over the top they are gathered a good 40 cm over the line they would stand on
        let air: Vec<&(usize, f32, MechPose)> = poses.iter().filter(|p| p.0 == 1).collect();
        assert!(air.iter().all(|p| p.2.legs.iter().all(|l| !l.planted)));
        let top = air[air.len() / 2];
        for l in &top.2.legs {
            assert!(l.ankle_at.y - top.1 - rig.ankle_h() > 0.4, "over the top the ankle is {} m over its standing", l.ankle_at.y - top.1 - rig.ankle_h());
        }
        // landed, both feet stand under it, every one reached; the pelvis sinks a good 25 cm and is nearly back at the end
        let down: Vec<&MechPose> = poses.iter().filter(|p| p.0 == 2).map(|p| &p.2).collect();
        assert!(down.iter().all(|p| p.legs.iter().all(|l| l.planted && l.miss < 0.01 && (l.place.z - JUMP.3 - rig.ankle_fwd()).abs() < 1e-3)));
        let low = down.iter().map(|p| p.pelvis_at.y).fold(f32::MAX, f32::min);
        assert!(standing - low > 0.25, "landed the pelvis sank {} m", standing - low);
        assert!((down[down.len() - 1].pelvis_at.y - standing).abs() < 0.12, "it ends {} m off its standing", down[down.len() - 1].pelvis_at.y - standing);
    }

    #[test]
    fn through_a_jump_the_body_follows_its_line_and_nothing_snaps() {
        // Arrange: flat, and landing 5 m higher up a slope
        let slope = |p: Vec2| (p.y - 10.0).max(0.0) * 0.25;
        for (name, ground) in [("flat", &flat as &dyn Fn(Vec2) -> f32), ("slope", &slope)] {
            // Act
            let poses = jump(ground);
            // Assert: in the air the pelvis is never further from the line than a crouch, and from a frame to the next
            // (1/60 s) no joint turns more than 12 degrees, the first frame in the air and on the ground too
            let turns = |p: &MechPose| p.legs.map(|l| [l.planar.hip, l.planar.knee, l.planar.hock, l.planar.ankle, l.yaw, l.roll]);
            for w in poses.windows(2) {
                let (a, b) = (turns(&w[0].2), turns(&w[1].2));
                let most = a.iter().flatten().zip(b.iter().flatten()).map(|(a, b)| (a - b).abs()).fold(0.0, f32::max);
                assert!(most < 12.0, "{name}: a joint turns {most} degrees in a frame (part {} to {})", w[0].0, w[1].0);
            }
            for (_, line, p) in poses.iter().filter(|p| p.0 == 1) {
                let off = p.pelvis_at.y - line - rig().pelvis_h;
                assert!(off.abs() < 0.45, "{name}: in the air the pelvis is {off} m off its line");
            }
        }
    }

    #[test]
    fn the_jets_light_while_the_legs_load_burn_in_the_air_and_are_out_once_landed() {
        // Arrange / Act
        let poses = jump(&flat);
        let fire = |part: usize| poses.iter().filter(move |p| p.0 == part).map(|p| p.2.jets);
        // Assert
        assert_eq!(poses[0].2.jets, 0.0, "standing, no fire");
        assert!(fire(0).last().is_some_and(|f| f > 0.8), "as it leaves the ground the jets are full");
        assert!(fire(0).collect::<Vec<_>>().windows(2).all(|w| w[1] >= w[0]), "loading, the fire only grows");
        assert!(fire(1).all(|f| f > 0.4), "in the air the jets burn all the way");
        assert_eq!(fire(2).last(), Some(0.0), "landed, they are out");
        // walking, none
        assert!(drive(3.0, &[Leg(0.5, 3.0, 3.8, 0.0)], DT, &flat).iter().all(|p| p.jets == 0.0 && p.nozzle == 0.0));
    }

    /// Frames' lengths for `secs` seconds: `fps` of them a second, or (`None`) uneven as a game's are (short and long
    /// ones mixed, a slow one now and then; the same run every time).
    fn frames(secs: f32, fps: Option<f32>) -> Vec<f32> {
        let (mut out, mut t, mut seed) = (Vec::new(), 0.0, 12345u32);
        while t < secs {
            let dt = match fps {
                Some(f) => 1.0 / f,
                None => {
                    seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                    let r = (seed >> 8) as f32 / (1u32 << 24) as f32;
                    if r > 0.97 { 0.07 } else { 0.006 + 0.03 * r * r }
                }
            };
            out.push(dt);
            t += dt;
        }
        out
    }

    /// The paces a walk is seen at: 30, 60 and 144 frames a second, and uneven frames.
    const PACES: [Option<f32>; 4] = [Some(30.0), Some(60.0), Some(144.0), None];

    /// A frame of a drive as the game shows it: how long since the frame before, the hull's true speed (m/s) and turn
    /// (rad/s) then, and the pose.
    #[derive(Clone, Copy)]
    struct Seen {
        dt: f32,
        v: f32,
        w: f32,
        pose: MechPose,
    }

    /// A hull driven as the game drives one, shown at the frames `dts`: it gains `hard.0` m/s² and brakes `hard.1`
    /// in fixed steps of 1/60 s, and a frame shows it between the last two steps. `stale`: the walk is told each
    /// frame where the hull was shown the frame before, with this frame's length, so the speed it reads is wrong by
    /// the two frames' lengths (what a system reading a place set a frame ago does).
    fn shown(dts: &[f32], legs: &[Leg], hard: (f32, f32), stale: bool, ground: &dyn Fn(Vec2) -> f32) -> Vec<Seen> {
        let (rig, gaits) = (rig(), gaits());
        const H: f32 = 1.0 / 60.0;
        let secs: f32 = dts.iter().sum();
        // the hull, a state a fixed step: place, heading, speed, turn
        let (mut at, mut h, mut v, mut w) = (Vec2::ZERO, 0.0f32, 0.0f32, 0.0f32);
        let mut sim = vec![(at, h, v, w)];
        for i in 0..(secs / H) as usize + 4 {
            let t = i as f32 * H;
            let (tv, tw) = legs.iter().find(|l| l.0 <= t && t < l.1).map_or((0.0, 0.0), |l| (l.2, l.3));
            v += (tv - v).clamp(-hard.1 * H, hard.0 * H);
            w += (tw - w).clamp(-6.0 * H, 6.0 * H);
            h += w * H;
            at += fwd(h) * (v * H);
            sim.push((at, h, v, w));
        }
        let at_time = |t: f32| {
            let (k, a) = ((t / H) as usize, (t / H).fract());
            let (p, q) = (sim[k], sim[k + 1]);
            (p.0.lerp(q.0, a), lerp(p.1, q.1, a), q.2, q.3)
        };
        let mut st = GaitState::default();
        let mut out = Vec::new();
        let (mut t, mut dt_was) = (0.0, dts[0]);
        for &dt in dts {
            t += dt;
            let (place, heading, v, w) = at_time(if stale { t - dt } else { t });
            // (stale, a pose is the hull's place of the frame before, but what goes by the clock, a step home standing,
            // is this frame's: its feet's speed is told over the longer of the two)
            out.push(Seen { dt: if stale { dt_was.max(dt) } else { dt }, v, w, pose: walk(&rig, &gaits, &mut st, place, heading, None, dt, ground) });
            dt_was = dt;
        }
        out
    }

    /// No foot of a walk goes faster than this, m/s: so much, and so much for each m/s of the fastest the hull went in
    /// the last half second (a running leg's swing is the fastest true motion: 23 m/s at 8.4, and a step home standing
    /// takes 8.5); and up or down (14 m/s running).
    const FOOT_MPS: (f32, f32) = (10.0, 3.0);
    const FOOT_UP_MPS: (f32, f32) = (7.0, 1.5);
    /// A lifted foot is in the air at least this long, seconds (a running step: a third of a second).
    const FLIGHT_S: f32 = 0.2;
    /// How much faster than that a foot may go when the walk is told a wrong speed every frame, and over voxel steps
    /// (it rises over what is in its way).
    const WRONG: f32 = 1.5;
    const ROUGH: f32 = 1.5;

    /// The feet of a drive: none goes from a frame to the next faster than a leg swings (`slack` times that), none is
    /// in the air for less than a step takes. Returns each touch: when (seconds) and which foot.
    fn feet_move_as_legs_do(name: &str, seen: &[Seen], slack: f32) -> Vec<(f32, usize)> {
        let rig = rig();
        let (mut t, mut up, mut touches) = (0.0, [None::<f32>; 2], Vec::new());
        let mut fast: Vec<(f32, f32)> = Vec::new();
        for (n, pair) in seen.windows(2).enumerate() {
            let (a, b) = (pair[0], pair[1]);
            t += b.dt;
            fast.push((t, b.v.abs().max(a.v.abs()) + b.w.abs().max(a.w.abs()) * rig.foot_x()));
            let hull = fast.iter().rev().take_while(|(s, _)| *s > t - 0.5).map(|(_, v)| *v).fold(0.0, f32::max);
            for i in 0..2 {
                let (p, q) = (a.pose.legs[i], b.pose.legs[i]);
                let (speed, rise) = (p.ankle_at.distance(q.ankle_at) / b.dt, (q.ankle_at.y - p.ankle_at.y).abs() / b.dt);
                assert!(speed < slack * (FOOT_MPS.0 + FOOT_MPS.1 * hull), "{name} frame {n} ({t:.2} s) foot {i}: {speed:.1} m/s, the hull at {hull:.1} ({:?} -> {:?})", p.ankle_at, q.ankle_at);
                assert!(rise < slack * (FOOT_UP_MPS.0 + FOOT_UP_MPS.1 * hull), "{name} frame {n} ({t:.2} s) foot {i}: {rise:.1} m/s up or down, the hull at {hull:.1}");
                if p.planted && !q.planted {
                    up[i] = Some(t);
                }
                if !p.planted && q.planted {
                    if let Some(from) = up[i] {
                        assert!(t - from > FLIGHT_S, "{name} ({t:.2} s) foot {i}: down again {:.3} s after it lifted", t - from);
                    }
                    touches.push((t, i));
                }
            }
        }
        touches
    }

    /// Banks as tall as a mech meets among scarps and ruins, metres: the lowest two are ground to its feet, the rest
    /// more and more a wall (config/mech_gait.toml `ground_up_m`, `ground_fade_m`).
    const BANKS: [f32; 5] = [0.75, 1.0, 1.25, 1.5, 1.75];
    /// Among banks no foot goes up or down faster than this, m/s, over what the body itself does: so much, and so much
    /// for each m/s the foot goes over the ground (a step in its way is a slope to it). The most is a standing foot
    /// brought up out of ground come under it (`seat_mps` and `dig_mps`: 17 to 20). A bank that was a wall and is
    /// ground the frame after moved a foot by 0.8 to 1.3 m in the frame: 65 to 110 m/s over this measure's rest.
    const BANK_UP_MPS: (f32, f32) = (22.0, 3.0);

    /// A way over a bank `tall` metres high: up it at 8 m, along its top, down it at 16 m.
    fn over_a_bank(tall: f32) -> impl Fn(Vec2) -> f32 {
        move |p| if (8.0..16.0).contains(&p.y) { tall } else { 0.0 }
    }

    /// A way up the stairs (a metre in four steps) with a bank `tall` metres high all along one side of it, from
    /// half a metre off its middle: under one foot, and more and more ground to it as the hull climbs.
    fn beside_a_bank(tall: f32) -> impl Fn(Vec2) -> f32 {
        move |p| if p.x > 0.5 { tall } else { stairs(p) }
    }

    /// The body driven straight along a way at `speed`, drawn at the frames `dts`; its own ground's height follows
    /// the way's under its middle as a hull's does in play (the Horde's: a twelfth of a second behind), and its feet
    /// have the ground as the game hands it to the walk ([`footing`], eased on the grid).
    fn climbed(dts: &[f32], speed: f32, way: &dyn Fn(Vec2) -> f32) -> Vec<Seen> {
        let (rig, gaits) = (rig(), gaits());
        let t = &gaits.tune;
        const H: f32 = 1.0 / 60.0;
        let secs: f32 = dts.iter().sum();
        let (mut z, mut v, mut y) = (0.0f32, 0.0f32, way(Vec2::ZERO));
        let mut sim = vec![(z, v, y)];
        for _ in 0..(secs / H) as usize + 4 {
            v = (v + 5.0 * H).min(speed);
            z += v * H;
            y += (way(Vec2::new(0.0, z)) - y) * (H * 12.0).min(1.0);
            sim.push((z, v, y));
        }
        let mut st = GaitState::default();
        let (mut out, mut time) = (Vec::new(), 0.0);
        for &dt in dts {
            time += dt;
            let (k, a) = ((time / H) as usize, (time / H).fract());
            let (p, q) = (sim[k], sim[k + 1]);
            let (z, body) = (lerp(p.0, q.0, a), lerp(p.2, q.2, a));
            let floor = |p: Vec2| footing(way(p), body, t.ground_up_m, t.ground_fade_m, t.ground_down_m);
            let ground = |p: Vec2| {
                let q = p / t.ground_cell_m;
                let (c, f) = (q.floor(), q - q.floor());
                let h = |dx: f32, dz: f32| floor((c + Vec2::new(dx, dz)) * t.ground_cell_m);
                let (a, b) = (h(0.0, 0.0) + (h(1.0, 0.0) - h(0.0, 0.0)) * f.x, h(0.0, 1.0) + (h(1.0, 1.0) - h(0.0, 1.0)) * f.x);
                a + (b - a) * f.y
            };
            out.push(Seen { dt, v: q.1, w: 0.0, pose: walk_on(&rig, &gaits, &mut st, Vec2::new(0.0, z), 0.0, None, dt, &ground, &floor) });
        }
        out
    }

    /// The fastest a foot went up or down over what [`BANK_UP_MPS`] lets it, m/s (under 0: within it), and where.
    fn fastest_up(seen: &[Seen]) -> (f32, String) {
        let (mut worst, mut t) = ((f32::NEG_INFINITY, String::new()), 0.0);
        for (n, pair) in seen.windows(2).enumerate() {
            let (a, b) = (pair[0], pair[1]);
            t += b.dt;
            // (the body's own way up or down: its legs go with it)
            let body = (b.pose.pelvis_at.y - a.pose.pelvis_at.y).abs() / b.dt;
            for i in 0..2 {
                let (p, q) = (a.pose.legs[i].ankle_at, b.pose.legs[i].ankle_at);
                let (along, up) = (xz(p).distance(xz(q)) / b.dt, (q.y - p.y).abs() / b.dt);
                let over = up - body - BANK_UP_MPS.0 - BANK_UP_MPS.1 * along;
                if over > worst.0 {
                    worst = (over, format!("frame {n} ({t:.2} s) foot {i}: {up:.1} m/s up or down ({:.2} m in the frame) going {along:.1} m/s over the ground, the body {body:.1} m/s up or down", (q.y - p.y).abs()));
                }
            }
        }
        worst
    }

    #[test]
    fn the_ground_a_foot_may_stand_on_never_switches_as_the_body_climbs() {
        let t = gaits().tune;
        // Arrange: ground from well under the body's to well over it, the body a millimetre higher each time
        for tall in [-3.0, -1.5, 0.0, 0.5, 0.99, 1.0, 1.01, 1.25, 1.49, 1.5, 1.75, 3.0f32] {
            let at = |body: f32| footing(tall, body, t.ground_up_m, t.ground_fade_m, t.ground_down_m);
            let mut body = -1.0f32;
            while body < tall + 2.0 {
                // Act, Assert: the foot's ground moves no more than a few times as far as the body's did
                let (a, b) = (at(body), at(body + 1e-3));
                assert!((b - a).abs() < 1e-3 * (1.0 + t.ground_up_m / t.ground_fade_m) + 1e-5, "ground at {tall}, the body's at {body}: the foot's goes from {a} to {b}");
                body += 1e-3;
            }
            // what is within reach is itself, what is far over the body's ground is not ground, a pit is reached
            // into only so far
            assert_eq!(at(tall), tall);
            assert_eq!(at(tall - t.ground_up_m), tall, "as high as a foot steps");
            assert_eq!(at(tall - t.ground_up_m - t.ground_fade_m - 0.01), tall - t.ground_up_m - t.ground_fade_m - 0.01, "a wall: the body's own ground");
            assert_eq!(at(tall + t.ground_down_m + 1.0), tall + 1.0, "a pit");
        }
    }

    #[test]
    fn up_and_down_tall_banks_at_every_frame_pace_no_foot_jumps() {
        for tall in BANKS {
            for speed in [1.5, 3.8, 6.8f32] {
                for fps in PACES {
                    // Arrange, Act: over the bank and down again; up the stairs beside one
                    let secs = 26.0 / speed + 2.0;
                    for (name, way) in [("over", &over_a_bank(tall) as &dyn Fn(Vec2) -> f32), ("beside", &beside_a_bank(tall))] {
                        let seen = climbed(&frames(secs, fps), speed, way);
                        // Assert
                        let (over, what) = fastest_up(&seen);
                        assert!(over < 0.0, "{name} a bank of {tall} m at {speed} m/s, {fps:?} frames a second: {what}");
                    }
                }
            }
        }
    }

    /// Drives that change speed as a hull in play does: a run braked hard to a stop, and a Rats' mech's patrol (fast
    /// and slow by turns, turning, stopping).
    fn hard_drives() -> Vec<(&'static str, f32, Vec<Leg>, (f32, f32))> {
        vec![
            ("run and stop", 9.0, vec![Leg(0.5, 5.0, 8.4, 0.0)], (6.0, 20.0)),
            ("patrol", 13.0, vec![Leg(0.5, 1.5, 1.5, 0.0), Leg(1.5, 2.2, 4.5, 0.3), Leg(2.2, 3.0, 2.5, 0.0), Leg(3.0, 4.0, 5.3, -0.4), Leg(4.0, 4.6, 0.5, 0.0), Leg(4.6, 5.5, 3.8, 0.5), Leg(5.5, 6.0, 5.3, 0.0),
                                Leg(6.0, 7.0, 1.0, -0.6), Leg(7.0, 8.0, 4.8, 0.0), Leg(8.5, 9.5, 5.3, 0.2), Leg(9.5, 10.0, 2.0, 0.0)], (6.0, 12.0)),
        ]
    }

    #[test]
    fn at_every_frame_pace_no_foot_jumps_while_the_hull_changes_speed() {
        for (name, secs, legs, hard) in hard_drives() {
            for fps in PACES {
                // the ground level, and rough (voxel steps): the walk the game shows, told the hull's place of this frame
                let _ = feet_move_as_legs_do(&format!("{name} at {fps:?}"), &shown(&frames(secs, fps), &legs, hard, false, &flat), 1.0);
                let _ = feet_move_as_legs_do(&format!("{name} on steps at {fps:?}"), &shown(&frames(secs, fps), &legs, hard, false, &eased_stairs), ROUGH);
            }
        }
    }

    #[test]
    fn told_a_wrong_speed_every_frame_no_foot_jumps() {
        // the hull's place of the frame before with this frame's length: at uneven frames the speed read is anything
        // from under a half to over twice the true one, frame by frame. It shakes the walk (a foot may go half as
        // fast again as a leg swings); it does not break it
        for (name, secs, legs, hard) in hard_drives() {
            let _ = feet_move_as_legs_do(&format!("{name}, stale"), &shown(&frames(secs, None), &legs, hard, true, &flat), WRONG);
        }
        let _ = feet_move_as_legs_do("run, stale", &shown(&frames(8.0, None), &[Leg(0.5, 8.0, 7.0, 0.0)], (6.0, 6.0), true, &flat), WRONG);
    }

    #[test]
    fn running_the_feet_touch_by_turns_half_a_stride_apart() {
        for fps in PACES {
            for stale in [false, true] {
                // Arrange, Act: a run at the speed Puntamento measured the pairs at (5.7 to 7.6 m/s), then faster
                let seen = shown(&frames(10.0, fps), &[Leg(0.5, 5.0, 6.6, 0.0), Leg(5.0, 10.0, 8.4, 0.0)], (6.0, 6.0), stale, &flat);
                let touches = feet_move_as_legs_do(&format!("run at {fps:?}, stale {stale}"), &seen, if stale { WRONG } else { 1.0 });
                // Assert: once it runs, left and right by turns, never two touches nearer than a quarter of a second
                // (half a stride at 8.4 m/s takes a third)
                let running: Vec<_> = touches.iter().filter(|(t, _)| *t > 2.5).collect();
                assert!(running.len() > 15, "{} touches", running.len());
                for w in running.windows(2) {
                    assert!(w[0].1 != w[1].1 && w[1].0 - w[0].0 > 0.25, "at {fps:?}, stale {stale}: foot {} at {:.3} s, foot {} at {:.3} s", w[0].1, w[0].0, w[1].1, w[1].0);
                }
            }
        }
    }

    #[test]
    fn braked_from_a_run_it_ends_on_a_true_step() {
        for fps in PACES {
            // Arrange, Act: a run, the hull stopped as hard as the game stops one (0.4 s from full speed)
            let seen = shown(&frames(9.0, fps), &[Leg(0.5, 5.0, 8.4, 0.0)], (6.0, 20.0), false, &flat);
            let _ = feet_move_as_legs_do(&format!("stop at {fps:?}"), &seen, 1.0);
            // Assert: the foot in the air as the hull stops comes down in its own time, not at once ...
            let mut t = 0.0;
            let stopped = seen.iter().position(|s| { t += s.dt; t > 5.0 && s.v == 0.0 }).expect("it stops");
            let (mut t, mut last_touch) = (0.0, None);
            for (n, w) in seen.windows(2).enumerate().skip(stopped) {
                t += w[1].dt;
                for i in 0..2 {
                    if !w[0].pose.legs[i].planted && w[1].pose.legs[i].planted {
                        // it is set down from a hand's breadth, not dropped
                        let drop = w[0].pose.legs[i].lift;
                        assert!(drop < 0.12 + 0.15 * (w[1].dt * 60.0), "at {fps:?} frame {n}: foot {i} is put down from {drop} m");
                        last_touch = Some(t);
                    }
                }
            }
            // ... and it ends standing still on both feet, home under it
            let last = seen[seen.len() - 1].pose;
            assert!(last.still && last.legs.iter().all(|l| l.planted), "at {fps:?}: not standing at the end");
            assert!(last_touch.is_some_and(|t| t < 2.5), "at {fps:?}: its last step {last_touch:?} s after the hull stopped");
        }
    }

    #[test]
    fn a_jump_taken_at_a_run_leaves_and_lands_without_a_foot_jumping() {
        let (rig, gaits) = (rig(), gaits());
        let (crouch, flight, land, range, apex) = JUMP;
        // the hull runs, is asked the jump at `ASKED` and stopped as hard as the game stops it while it loads its
        // legs, flies, lands and stands
        const ASKED: f32 = 3.0;
        const H: f32 = 1.0 / 60.0;
        let (mut z, mut v) = (0.0f32, 0.0f32);
        let mut sim = vec![0.0f32];
        for i in 0..((ASKED + crouch) / H) as usize + 4 {
            let t = i as f32 * H;
            let want = if (0.5..ASKED).contains(&t) { 6.8 } else { 0.0 };
            v += (want - v).clamp(-20.0 * H, 6.0 * H);
            z += v * H;
            sim.push(z);
        }
        let off = sim[sim.len() - 1];
        for fps in PACES {
            let mut st = GaitState::default();
            let (mut t, mut was) = (0.0f32, None::<(Vec3, MechPose)>);
            for dt in frames(ASKED + crouch + flight + land + 1.5, fps) {
                t += dt;
                let tj = t - ASKED;
                // the hull's place, the line its feet would stand on, and the pose
                let (hull, pose) = if tj < 0.0 || tj >= crouch + flight + land {
                    let z = if tj < 0.0 { lerp(sim[(t / H) as usize], sim[(t / H) as usize + 1], (t / H).fract()) } else { off + range };
                    (Vec3::new(0.0, 0.0, z), walk(&rig, &gaits, &mut st, Vec2::new(0.0, z), 0.0, None, dt, &flat))
                } else if tj < crouch {
                    let z = lerp(sim[(t / H) as usize], sim[(t / H) as usize + 1], (t / H).fract());
                    (Vec3::new(0.0, 0.0, z), leap(&rig, &gaits, &mut st, Vec2::new(0.0, z), 0.0, 0.0, None, dt, &flat, Leap::Crouch(tj / crouch)))
                } else if tj < crouch + flight {
                    let u = (tj - crouch) / flight;
                    let (z, line) = (off + range * u, 4.0 * u * (1.0 - u) * apex);
                    (Vec3::new(0.0, line, z), leap(&rig, &gaits, &mut st, Vec2::new(0.0, z), line, 0.0, None, dt, &flat, Leap::Flight(u)))
                } else {
                    (Vec3::new(0.0, 0.0, off + range), leap(&rig, &gaits, &mut st, Vec2::new(0.0, off + range), 0.0, 0.0, None, dt, &flat, Leap::Land((tj - crouch - flight) / land)))
                };
                // Assert: from the jump's asking on no foot goes faster than a leg steps standing, over the ground or
                // about the hull (the hull's own flight is not the leg's: as it leaves, a foot is still on the ground
                // or already carried), and no point of a standing sole is under the ground
                if let Some((hull_was, pose_was)) = was.filter(|_| tj > 0.0) {
                    for i in 0..2 {
                        let (p, q) = (pose_was.legs[i].ankle_at, pose.legs[i].ankle_at);
                        let speed = (q - p).length().min(((q - hull) - (p - hull_was)).length()) / dt;
                        assert!(speed < FOOT_MPS.0, "at {fps:?}, {tj:.3} s into the jump: foot {i} goes {speed:.1} m/s");
                    }
                }
                for (i, l) in pose.legs.iter().enumerate().filter(|(_, l)| l.planted) {
                    let deep = sole(&rig, i, l).iter().map(|q| -q.y).fold(0.0, f32::max);
                    assert!(deep < 0.02 && l.miss < 0.01, "at {fps:?}, {tj:.3} s into the jump: foot {i}'s sole {deep} m under the ground, its ankle {} m off", l.miss);
                }
                was = Some((hull, pose));
            }
        }
    }
}
