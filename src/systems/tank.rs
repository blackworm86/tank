//! The player's tank: the hull driven with WASD on the voxel ground, the turret that turns toward the mouse at its own
//! speed. The rules of js/systems/tank.js `updateTank` and `tankFits` @2d9cd4d, in metres; the numbers are `[tank]`
//! of config/game.toml, each with its config.js source.
//!
//! The hull rides the ground under any water ([`Ground`]). A move is refused when a point of the footprint would leave
//! the map or stand in deep water, when a point would change height by more than `step_max_m` in one step (a cliff),
//! or when the footprint would get steeper than `slope_span_m` and steeper than it is now (so a ramp never stops it).
//! When the straight move fails the hull slides along the obstacle, then glances off a caught corner; when the driver
//! pushes and nothing moves for `unstick_s`, it is set on the nearest pose that fits (the JS's lessons on the tank that
//! got stuck: iterations 4, 26 and 81).
//!
//! The other hulls alive (ours and the Horde's, [`Tank::hulls`]) stop it too: a pose that would overlap one, nearer it
//! than the hull is now, does not fit (js tank.js `vehicleBlocked`); backing away from one is always free.

use bevy::prelude::*;
use serde::Deserialize;

use crate::world::VoxelMap;

fn one() -> f32 {
    1.0
}

/// `[tank]` of config/game.toml: the light hull with the 75 mm gun; the hull picked rewrites its chassis and its fords
/// ([`crate::systems::hull::apply`]).
#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct TankCfg {
    /// Top speed forward, m/s, and the pace it keeps with the infantry until Caps Lock frees it.
    pub speed_m_s: f32,
    pub march_m_s: f32,
    /// Top speed in reverse, m/s.
    pub reverse_m_s: f32,
    /// Acceleration toward the speed asked, m/s²; twice this when braking or changing direction.
    pub accel_m_s2: f32,
    /// Hull turn rate, degrees a second (it turns in place too).
    pub turn_deg_s: f32,
    /// Footprint: half width and half length, metres, and the points across and along it.
    pub half_width_m: f32,
    pub half_length_m: f32,
    pub points_across: usize,
    pub points_along: usize,
    /// A footprint point may not change height by more than this in one step (a cliff), metres.
    pub step_max_m: f32,
    /// The footprint's spread of heights may not grow past this, metres.
    pub slope_span_m: f32,
    /// S1 (design/montagna.md): uphill the hull slows by `slope_k` for each unit of grade over `slope_free`, to no less
    /// than `slope_min_k` of its speed (0 for `slope_k`: no slowing).
    #[serde(default)]
    pub slope_free: f32,
    /// See `slope_free`.
    #[serde(default)]
    pub slope_k: f32,
    /// See `slope_free`.
    #[serde(default = "one")]
    pub slope_min_k: f32,
    /// S1: the steepest the hull climbs nose up or down (a grade, 0.6 = 60 %) and leans to a side; a move that would
    /// tilt it past either, and more than it is tilted now, is refused (0: no limit).
    #[serde(default)]
    pub pitch_max: f32,
    /// See `pitch_max`.
    #[serde(default)]
    pub roll_max: f32,
    /// Water from this depth slows the hull by `ford_slow`; from `deep_water_m` it stops it.
    pub ford_depth_m: f32,
    pub ford_slow: f32,
    /// design/deserto.md D1: on a dune's soft sand ([`Ground::soft`]) the hull keeps this share of its speed.
    #[serde(default = "one")]
    pub sand_k: f32,
    pub deep_water_m: f32,
    /// An amphibious hull (the APC, `hull.<id>.swims`) swims in deep water instead of stopping: at `swim_slow` of its
    /// speed, floating `swim_draft_m` under the water's surface. Set from the hull picked ([`crate::systems::hull`]).
    #[serde(default)]
    pub swims: bool,
    #[serde(default = "one")]
    pub swim_slow: f32,
    #[serde(default)]
    pub swim_draft_m: f32,
    /// Sliding along an obstacle: the bearings tried off the line of travel, radians, in order.
    pub slide_rad: Vec<f32>,
    /// Glancing off a caught corner: degrees a second the hull is steered, and the share of the step it moves.
    pub glance_deg_s: f32,
    pub glance_step: f32,
    /// What the speed keeps after a blocked move: when a slide or glance worked, when nothing did.
    pub slide_keep: f32,
    pub blocked_keep: f32,
    /// Unsticking: seconds of pushing without moving, then the radii (m), bearings and heading offsets (rad) tried.
    pub unstick_s: f32,
    pub unstick_radii_m: Vec<f32>,
    pub unstick_bearings: u32,
    pub unstick_turns_rad: Vec<f32>,
    /// A step shorter than this, metres, counts as not moving.
    pub still_m: f32,
    /// Settling on the ground: a footprint point counts at most this far above the hull (m); the hull sinks at most
    /// `sink_m` below the ground at its centre; the drawn height and the tilt follow at these rates, 1/s.
    pub reach_up_m: f32,
    pub sink_m: f32,
    pub height_follow: f32,
    pub tilt_follow: f32,
    /// Turret traverse, degrees a second, and the error under which it is on target, degrees.
    pub turret_deg_s: f32,
    pub aligned_deg: f32,
    /// Where it starts: a share of the map's side (x, z), and the heading, degrees (0 faces south, +z).
    pub spawn_at: [f32; 2],
    pub spawn_heading_deg: f32,
    /// The spawn search: rings this far apart, metres, up to `spawn_search_m`.
    pub spawn_ring_m: f32,
    pub spawn_search_m: f32,
}

/// The height a hull point rests at over ground `g` under water `w` (metres): the ground, or for a hull swimming in deep
/// water (`swims`, water from `deep_water_m`) the water's surface less its draft, never under the ground.
pub fn ride_height(cfg: &TankCfg, g: f32, w: f32) -> f32 {
    if swimming(cfg, w) { g.max(g + w - cfg.swim_draft_m) } else { g }
}

/// Whether water `w` deep is swum by this hull (an amphibious hull in deep water).
pub fn swimming(cfg: &TankCfg, w: f32) -> bool {
    cfg.swims && w >= cfg.deep_water_m
}

/// The share of its speed the hull keeps in water `w` deep: all of it on dry ground and in shallow water, `ford_slow`
/// in a ford, `swim_slow` swimming.
pub fn water_k(cfg: &TankCfg, w: f32) -> f32 {
    if swimming(cfg, w) {
        cfg.swim_slow
    } else if w > cfg.ford_depth_m {
        cfg.ford_slow
    } else {
        1.0
    }
}

/// What the top of a column is, for the words that say why the mech cannot come down on it (`mech::landing_fault`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TopKind {
    /// Soil, sand, grass, a road.
    Land,
    /// Bare rock.
    Rock,
    /// A building: its roof, its floors, its walls.
    Building,
    /// What a fall left.
    Rubble,
    /// Sandbags.
    Sandbags,
    /// A pavement, its kerb with it: built, and flat ground to land on all the same.
    Pavement,
    /// A bridge, its abutments with it.
    Bridge,
    /// Built, and none of these: a wall on its own, a container, a cistern, a watchtower.
    Work,
    /// A standing tree.
    Tree,
    /// Another thing that stands there: a wreck, a hedgehog, a container.
    Thing,
}

/// What the hull rides on.
pub trait Ground {
    /// Height of the ground under (x, z), metres, and the water's depth over it; `None` off the map.
    fn sample(&self, x: f32, z: f32) -> Option<(f32, f32)>;

    /// Height of the tallest of the columns round (x, z), as they stand, unsmoothed, metres; `None` off the map. A step
    /// is measured on it too: [`Self::sample`] blends those columns, so a wall a voxel or two thick would read as a ramp
    /// a hull climbs a frame at a time, and a thin wall on the slant leaves gaps between its voxels' corners a single
    /// point slips through (production/porting-gaps/ia-mezzi.md; the JS reads whole 1 m columns). By default the
    /// sampled ground.
    fn top(&self, x: f32, z: f32) -> Option<f32> {
        self.sample(x, z).map(|s| s.0)
    }

    /// Whether the top of the column at (x, z) is built (a roof, a slab, rubble) rather than the land. By default not.
    fn built_top(&self, _x: f32, _z: f32) -> bool {
        false
    }

    /// What the top of the column at (x, z) is. By default a building where [`Self::built_top`], the land elsewhere.
    fn top_kind(&self, x: f32, z: f32) -> TopKind {
        if self.built_top(x, z) { TopKind::Building } else { TopKind::Land }
    }

    /// Whether the ground at (x, z) is a dune's soft sand (design/deserto.md D1). By default not.
    fn soft(&self, _x: f32, _z: f32) -> bool {
        false
    }
}

impl Ground for VoxelMap {
    fn built_top(&self, x: f32, z: f32) -> bool {
        let side = self.side_m();
        if !(0.0..side).contains(&x) || !(0.0..side).contains(&z) {
            return false;
        }
        let [nx, _, _] = self.world.dims();
        let (ix, iz) = ((x / self.voxel_m) as usize, (z / self.voxel_m) as usize);
        let h = i32::from(self.world.heights()[ix + nx * iz]);
        h > 0 && self.world.is_built(self.world.get(ix as i32, h - 1, iz as i32).0)
    }

    fn top_kind(&self, x: f32, z: f32) -> TopKind {
        let side = self.side_m();
        if !(0.0..side).contains(&x) || !(0.0..side).contains(&z) {
            return TopKind::Land;
        }
        let (ix, iz) = ((x / self.voxel_m) as usize, (z / self.voxel_m) as usize);
        let y = i32::from(self.column(ix, iz).0) - 1;
        let m = self.world.get(ix as i32, y, iz as i32).0;
        if !self.world.is_built(m) {
            return if m == self.ids.rock || m == self.ids.red { TopKind::Rock } else { TopKind::Land };
        }
        // the name without its shade (`BRICK~d9a55a`) or its strength (`CONC*2.00`)
        let name = self.materials.get(m).map_or("", |d| d.name.split(['~', '*']).next().unwrap_or(""));
        match name {
            "RUBC" | "RUBB" => return TopKind::Rubble,
            "BAG" => return TopKind::Sandbags,
            _ => {}
        }
        let (px, pz) = (ix as i32, iz as i32);
        let over = |b: &&crate::world::collapse::Zone| (b.lo[0]..b.hi[0]).contains(&px) && (b.lo[2]..b.hi[2]).contains(&pz);
        let bridge = || self.zones.iter().filter(over).any(|b| ["ponte", "spalla", "passerella"].iter().any(|n| b.name.starts_with(n)));
        // a pavement goes round its building (kit.rs `pavement`): its slabs, and its kerb of concrete along its box's
        // edge; a stone bridge is paved too
        let kerb = |b: &crate::world::collapse::Zone| px == b.lo[0] || px == b.hi[0] - 1 || pz == b.lo[2] || pz == b.hi[2] - 1;
        if name == "PAVE" && !bridge() || name == "CONC" && self.zones.iter().filter(over).any(|b| b.name == "marciapiede" && kerb(b)) {
            TopKind::Pavement
        } else if self.zones.iter().filter(over).any(|b| !b.slabs.is_empty()) {
            TopKind::Building
        } else if bridge() {
            TopKind::Bridge
        } else {
            TopKind::Work
        }
    }

    fn sample(&self, x: f32, z: f32) -> Option<(f32, f32)> {
        self.ground_at(x, z).map(|g| (g.ground_m, g.water_m))
    }

    fn top(&self, x: f32, z: f32) -> Option<f32> {
        let side = self.side_m();
        if !(0.0..=side).contains(&x) || !(0.0..=side).contains(&z) {
            return None;
        }
        // the four columns ground_at blends
        let [nx, _, nz] = self.world.dims();
        let fx = (x / self.voxel_m - 0.5).clamp(0.0, (nx - 1) as f32);
        let fz = (z / self.voxel_m - 0.5).clamp(0.0, (nz - 1) as f32);
        let (x0, z0) = (fx.floor() as usize, fz.floor() as usize);
        let (x1, z1) = ((x0 + 1).min(nx - 1), (z0 + 1).min(nz - 1));
        let g = [(x0, z0), (x1, z0), (x0, z1), (x1, z1)].iter().map(|&(ix, iz)| self.column(ix, iz).0).max().unwrap_or(0);
        Some(f32::from(g) * self.voxel_m)
    }

    fn soft(&self, x: f32, z: f32) -> bool {
        let side = self.side_m();
        if self.ids.dune == self.ids.sand || !(0.0..side).contains(&x) || !(0.0..side).contains(&z) {
            return false;
        }
        let [nx, _, _] = self.world.dims();
        let (ix, iz) = ((x / self.voxel_m) as usize, (z / self.voxel_m) as usize);
        let h = i32::from(self.world.heights()[ix + nx * iz]);
        h > 0 && self.world.get(ix as i32, h - 1, iz as i32).0 == self.ids.dune
    }
}

/// The driver's keys for one step.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct DriveInput {
    /// 1 forward (W), -1 back (S), 0 neither.
    pub fwd: f32,
    /// 1 left (A), -1 right (D), 0 neither.
    pub turn: f32,
    /// Full speed (Caps Lock) instead of the infantry's pace.
    pub fast: bool,
}

/// The tank: its pose on the ground, its speed and its turret. Forward is (sin heading, cos heading) in x, z.
#[derive(Component, Clone, Debug, PartialEq)]
pub struct Tank {
    /// Position on the ground, metres (x, z).
    pub pos: Vec2,
    /// Height the hull rides at, and its smoothed value the model and the muzzle use, metres.
    pub y: f32,
    pub vy: f32,
    /// Heading, radians.
    pub heading: f32,
    /// Speed along the heading, m/s (negative in reverse).
    pub speed: f32,
    /// Pitch (negative: nose up) and roll (positive: left side up), radians.
    pub pitch: f32,
    pub roll: f32,
    /// Turret bearing in the world, radians, and whether it is on its target.
    pub turret_yaw: f32,
    pub aligned: bool,
    /// The hull's and the turret's turn rates in the last step, rad/s (they open the gun's spread).
    pub hull_rate: f32,
    pub turret_rate: f32,
    /// The bearing the turret is swinging to, radians (js `tk.aimWant`, the sight's traverse arc); `None` with no
    /// target.
    pub aim_want: Option<f32>,
    /// Where the turret turns on the hull, off the hull's middle in the hull's frame (x across, y forward), metres:
    /// the model's turret ring, set by the view once the model is read (zero until then).
    pub turret_at: Vec2,
    /// The coax's muzzle in the turret's frame (x across, y over the hull's ride height, z forward), metres: the
    /// model's coaxial gun, set by the view; `None` until then (the gun's `coax_muzzle_m` stands in).
    pub coax_at: Option<Vec3>,
    /// How far the drawn hull rides over `vy` (the hovertank's flight, the modular tank's springs), metres; set by the
    /// presentation each frame (vehicle_model.rs). The muzzles rise with it ([`super::gunnery::muzzle`]); 0 on the
    /// hulls that sit on the ground.
    pub lift_m: f32,
    /// Seconds the driver has pushed without the hull moving.
    stuck_s: f32,
    /// Times the hull was set free by the unstick search.
    pub unsticks: u32,
    /// The other hulls alive on the field, centre and radius (metres), set before each step: they stop it.
    pub hulls: Vec<(Vec2, f32)>,
}

/// A point `p` of a frame turned `yaw` (x across, y forward) in the world's (x, z), metres: the frame's forward is
/// (sin yaw, cos yaw), as the hull's and the turret's.
///
/// ```
/// use bevy::math::Vec2;
/// use rustline::systems::tank::turn;
/// // a metre ahead of a hull facing east (+x) is a metre east
/// let p = turn(Vec2::new(0.0, 1.0), std::f32::consts::FRAC_PI_2);
/// assert!((p.x - 1.0).abs() < 1e-5 && p.y.abs() < 1e-5);
/// ```
pub fn turn(p: Vec2, yaw: f32) -> Vec2 {
    let (s, c) = yaw.sin_cos();
    Vec2::new(p.x * c + p.y * s, -p.x * s + p.y * c)
}

/// The signed difference b - a between two angles, in (-pi, pi].
///
/// ```
/// use rustline::systems::tank::ang_diff;
/// assert!((ang_diff(3.0, -3.0) - (2.0 * std::f32::consts::PI - 6.0)).abs() < 1e-5);
/// ```
pub fn ang_diff(a: f32, b: f32) -> f32 {
    use std::f32::consts::{PI, TAU};
    let d = (b - a).rem_euclid(TAU);
    if d > PI { d - TAU } else { d }
}

/// From angle `a` toward `b` by at most `step` radians, landing exactly on `b` (js/systems/entities.js turnToward).
pub fn turn_toward(a: f32, b: f32, step: f32) -> f32 {
    let d = ang_diff(a, b);
    if d.abs() <= step { b } else { a + step * d.signum() }
}

/// Math.sign: 0 for 0.
fn sign(v: f32) -> f32 {
    if v > 0.0 {
        1.0
    } else if v < 0.0 {
        -1.0
    } else {
        0.0
    }
}

/// One point of the footprint: its offset in the hull's frame (lx to the left, lz forward) and in the world.
#[derive(Clone, Copy, Debug)]
pub struct FootPoint {
    pub lx: f32,
    pub lz: f32,
    pub at: Vec2,
}

/// The footprint of a hull at (pos, heading): `across x along` points, evenly from side to side and end to end.
pub fn footprint(cfg: &TankCfg, pos: Vec2, heading: f32, across: usize, along: usize) -> impl Iterator<Item = FootPoint> {
    let (s, c) = heading.sin_cos();
    let (hw, hl) = (cfg.half_width_m, cfg.half_length_m);
    let lerp = |n: usize, i: usize, h: f32| if n < 2 { 0.0 } else { -h + 2.0 * h * i as f32 / (n - 1) as f32 };
    (0..along).flat_map(move |j| {
        (0..across).map(move |i| {
            let (lx, lz) = (lerp(across, i, hw), lerp(along, j, hl));
            FootPoint { lx, lz, at: Vec2::new(pos.x + c * lx + s * lz, pos.y - s * lx + c * lz) }
        })
    })
}

/// Most points the dense footprint may have (`points_across x points_along`): its heights live on the stack, so a
/// step allocates nothing.
pub const MAX_FOOT_POINTS: usize = 64;

/// The heights of the dense footprint of the pose now, smoothed and of the columns under each point ([`Ground::top`]),
/// and their spread: what each move is measured against.
struct Now {
    heights: [f32; MAX_FOOT_POINTS],
    tops: [f32; MAX_FOOT_POINTS],
    spread: f32,
    /// Its tilt nose up and to a side, grades (S1).
    tilt: (f32, f32),
}

/// The footprint's tilt from its heights (`along` rows of `across` points, rear row first): the grade nose up (front
/// row over rear row) and to the right (right column over left column).
fn tilt(cfg: &TankCfg, h: &[f32]) -> (f32, f32) {
    let (a, l) = (cfg.points_across.max(1), cfg.points_along.max(1));
    if h.len() < a * l || a < 2 || l < 2 {
        return (0.0, 0.0);
    }
    let row = |j: usize| h[j * a..j * a + a].iter().sum::<f32>() / a as f32;
    let col = |i: usize| (0..l).map(|j| h[j * a + i]).sum::<f32>() / l as f32;
    ((row(l - 1) - row(0)) / (2.0 * cfg.half_length_m), (col(a - 1) - col(0)) / (2.0 * cfg.half_width_m))
}

impl Tank {
    /// A tank standing at (pos, heading), settled on the ground.
    pub fn new(cfg: &TankCfg, ground: &impl Ground, pos: Vec2, heading: f32) -> Self {
        let mut t = Self {
            pos,
            y: 0.0,
            vy: 0.0,
            heading,
            speed: 0.0,
            pitch: 0.0,
            roll: 0.0,
            turret_yaw: heading,
            aligned: false,
            hull_rate: 0.0,
            turret_rate: 0.0,
            aim_want: None,
            turret_at: Vec2::ZERO,
            coax_at: None,
            lift_m: 0.0,
            stuck_s: 0.0,
            unsticks: 0,
            hulls: Vec::new(),
        };
        t.y = ground.sample(pos.x, pos.y).map_or(0.0, |g| g.0);
        t.settle(cfg, ground, 1.0);
        t.vy = t.y;
        t
    }

    /// The first pose that fits, searched in rings round `spawn_at` (the hull may not start in water or on a cliff).
    pub fn spawn(cfg: &TankCfg, ground: &impl Ground, side_m: f32) -> Option<Self> {
        Self::spawn_near(cfg, ground, Vec2::from(cfg.spawn_at) * side_m, cfg.spawn_heading_deg.to_radians())
    }

    /// The first pose at `heading` that fits, searched in rings round `centre` (metres) out to `spawn_search_m`.
    pub fn spawn_near(cfg: &TankCfg, ground: &impl Ground, centre: Vec2, heading: f32) -> Option<Self> {
        // the director's test 2026-12-10: the tank was set on roofs and rubble heaps; a spot raised more than a step
        // over the ground round it, on something built, is no place to put it
        let raised = |p: Vec2, hs: &[f32]| {
            let mid = hs.iter().sum::<f32>() / hs.len().max(1) as f32;
            let r = cfg.half_length_m + 3.0;
            let low = (0..16)
                .filter_map(|k| {
                    let a = k as f32 / 16.0 * std::f32::consts::TAU;
                    ground.sample(p.x + a.sin() * r, p.y + a.cos() * r).map(|g| g.0)
                })
                .fold(f32::INFINITY, f32::min);
            mid - low > cfg.step_max_m
                && footprint(cfg, p, heading, cfg.points_across, cfg.points_along).any(|f| ground.built_top(f.at.x, f.at.y))
        };
        let flat = |p: Vec2| {
            let hs: Option<Vec<f32>> = footprint(cfg, p, heading, cfg.points_across, cfg.points_along)
                .map(|f| ground.sample(f.at.x, f.at.y).filter(|g| g.1 <= cfg.ford_depth_m).map(|g| g.0))
                .collect();
            hs.filter(|h| spread(h) <= cfg.step_max_m && !raised(p, h))
        };
        let rings = (cfg.spawn_search_m / cfg.spawn_ring_m).ceil() as u32;
        for r in 0..=rings {
            let rad = r as f32 * cfg.spawn_ring_m;
            let n = if r == 0 { 1 } else { (std::f32::consts::TAU * rad / cfg.spawn_ring_m).ceil() as u32 };
            for k in 0..n {
                let a = k as f32 / n as f32 * std::f32::consts::TAU;
                let p = centre + Vec2::new(a.sin(), a.cos()) * rad;
                if flat(p).is_some() {
                    return Some(Self::new(cfg, ground, p, heading));
                }
            }
        }
        None
    }

    /// The pose now, measured on the dense footprint.
    fn now(&self, cfg: &TankCfg, ground: &impl Ground) -> Now {
        let (mut heights, mut tops) = ([0.0; MAX_FOOT_POINTS], [0.0; MAX_FOOT_POINTS]);
        let mut n = 0;
        for ((h, t), f) in heights.iter_mut().zip(tops.iter_mut()).zip(footprint(cfg, self.pos, self.heading, cfg.points_across, cfg.points_along)) {
            let s = ground.sample(f.at.x, f.at.y);
            *h = s.map_or(self.y, |g| ride_height(cfg, g.0, g.1));
            // afloat, the bed under it is no step
            *t = if s.is_some_and(|g| swimming(cfg, g.1)) { *h } else { ground.top(f.at.x, f.at.y).unwrap_or(*h) };
            n += 1;
        }
        Now { heights, tops, spread: spread(&heights[..n]), tilt: tilt(cfg, &heights[..n]) }
    }

    /// Whether the hull fits at (pos, heading) from the pose now (js/systems/tank.js tankFits).
    fn fits(&self, cfg: &TankCfg, ground: &impl Ground, now: &Now, pos: Vec2, heading: f32) -> bool {
        // another hull in the way, and nearer than it is now (js tank.js vehicleBlocked)
        if self.hulls.iter().any(|&(c, r)| {
            let rr = r + cfg.half_length_m;
            c.distance_squared(pos) < rr * rr && c.distance_squared(pos) < c.distance_squared(self.pos)
        }) {
            return false;
        }
        let (mut lo, mut hi) = (f32::INFINITY, f32::NEG_INFINITY);
        let mut hs = [0.0f32; MAX_FOOT_POINTS];
        let mut n = 0;
        for (k, f) in footprint(cfg, pos, heading, cfg.points_across, cfg.points_along).take(MAX_FOOT_POINTS).enumerate() {
            let Some((g, water)) = ground.sample(f.at.x, f.at.y) else { return false };
            let afloat = swimming(cfg, water);
            if water >= cfg.deep_water_m && !afloat {
                return false;
            }
            let g = ride_height(cfg, g, water);
            if (g - now.heights[k]).abs() > cfg.step_max_m {
                return false;
            }
            // the column itself: a thin wall is no ramp (afloat, the bed under it is none)
            if !afloat && ground.top(f.at.x, f.at.y).is_some_and(|t| (t - now.tops[k]).abs() > cfg.step_max_m) {
                return false;
            }
            lo = lo.min(g);
            hi = hi.max(g);
            hs[k] = g;
            n = k + 1;
        }
        let span = hi - lo;
        // S1: no steeper nose up or down, no more leaning than the hull takes, unless it already is; past the limit no
        // move may tilt it any further (with a margin of 5 mm a metre, slides of a few centimetres a frame crept up a
        // 90 % slope)
        let (p, r) = tilt(cfg, &hs[..n]);
        let over = |v: f32, max: f32, was: f32| max > 0.0 && v.abs() > max && v.abs() > was.abs() + 1e-5;
        if over(p, cfg.pitch_max, now.tilt.0) || over(r, cfg.roll_max, now.tilt.1) {
            return false;
        }
        !(span > cfg.slope_span_m && span > now.spread + 0.01)
    }

    /// The hull pushed by `d` (x, z) without turning, when it fits there (the hovertank's recoil,
    /// [`crate::systems::recoil`]): a wall, a cliff or another hull in the way leaves it where it is. True when it moved.
    pub fn shove(&mut self, cfg: &TankCfg, ground: &impl Ground, d: Vec2) -> bool {
        let now = self.now(cfg, ground);
        let to = self.pos + d;
        if !self.fits(cfg, ground, &now, to, self.heading) {
            return false;
        }
        self.pos = to;
        true
    }

    /// One step of driving: speed, turn, move (sliding or glancing when blocked), the unstick search, then the hull
    /// settles on the ground.
    pub fn drive(&mut self, cfg: &TankCfg, ground: &impl Ground, input: DriveInput, dt: f32) {
        let wet = ground.sample(self.pos.x, self.pos.y).map_or(1.0, |(_, w)| water_k(cfg, w));
        // D1: a dune's soft sand
        let wet = if ground.soft(self.pos.x, self.pos.y) { wet * cfg.sand_k } else { wet };
        // S1: uphill the hull slows (the grade along its length, the way it drives)
        let dir = Vec2::new(self.heading.sin(), self.heading.cos()) * cfg.half_length_m;
        let grade = match (ground.sample(self.pos.x + dir.x, self.pos.y + dir.y), ground.sample(self.pos.x - dir.x, self.pos.y - dir.y)) {
            (Some((f, _)), Some((b, _))) => (f - b) / (2.0 * cfg.half_length_m),
            _ => 0.0,
        };
        let up = |g: f32| (1.0 - cfg.slope_k * (g - cfg.slope_free).max(0.0)).max(cfg.slope_min_k);
        let wet = wet * if input.fwd > 0.0 { up(grade) } else if input.fwd < 0.0 { up(-grade) } else { 1.0 };
        let target = if input.fwd > 0.0 {
            let top = if input.fast { cfg.speed_m_s } else { cfg.speed_m_s.min(cfg.march_m_s) };
            top * wet
        } else if input.fwd < 0.0 {
            -cfg.reverse_m_s * wet
        } else {
            0.0
        };
        let acc = cfg.accel_m_s2 * if sign(target) != sign(self.speed) && self.speed != 0.0 { 2.0 } else { 1.0 };
        self.speed += (target - self.speed).clamp(-acc * dt, acc * dt);
        let (prev_heading, prev_pos) = (self.heading, self.pos);
        let now = self.now(cfg, ground);
        if input.turn != 0.0 {
            let back = if input.fwd < 0.0 { -1.0 } else { 1.0 };
            let nh = self.heading + input.turn * cfg.turn_deg_s.to_radians() * dt * back;
            if self.fits(cfg, ground, &now, self.pos, nh) {
                self.heading = nh;
            }
        }
        self.hull_rate = ang_diff(prev_heading, self.heading).abs() / dt;
        if self.speed.abs() > 0.01 {
            self.advance(cfg, ground, &now, dt);
        }
        let tried = input.fwd != 0.0 || input.turn != 0.0;
        let still = self.pos.distance(prev_pos) < cfg.still_m && self.heading == prev_heading;
        self.stuck_s = if tried && still { self.stuck_s + dt } else { 0.0 };
        if self.stuck_s > cfg.unstick_s {
            self.stuck_s = 0.0;
            self.unstick(cfg, ground, &now);
        }
        self.turret_yaw += ang_diff(prev_heading, self.heading);
        self.settle(cfg, ground, dt);
    }

    /// The move along the heading, or a slide along the obstacle, or a glance off it.
    fn advance(&mut self, cfg: &TankCfg, ground: &impl Ground, now: &Now, dt: f32) {
        let v = self.speed * dt;
        let along = |h: f32, d: f32| Vec2::new(h.sin(), h.cos()) * d;
        let straight = self.pos + along(self.heading, v);
        if self.fits(cfg, ground, now, straight, self.heading) {
            self.pos = straight;
            return;
        }
        for &a in &cfg.slide_rad {
            let p = self.pos + along(self.heading + a, v * a.cos());
            if self.fits(cfg, ground, now, p, self.heading) {
                self.pos = p;
                self.speed *= cfg.slide_keep;
                return;
            }
        }
        for sg in [1.0, -1.0] {
            let nh = self.heading + sg * cfg.glance_deg_s.to_radians() * dt;
            let p = self.pos + along(nh, v * cfg.glance_step);
            if self.fits(cfg, ground, now, p, nh) {
                self.pos = p;
                self.heading = nh;
                self.speed *= cfg.slide_keep;
                return;
            }
        }
        self.speed *= cfg.blocked_keep;
    }

    /// Wedged: the nearest pose that fits, ring by ring.
    fn unstick(&mut self, cfg: &TankCfg, ground: &impl Ground, now: &Now) {
        for &r in &cfg.unstick_radii_m {
            for k in 0..cfg.unstick_bearings {
                let a = k as f32 / cfg.unstick_bearings as f32 * std::f32::consts::TAU;
                let p = self.pos + Vec2::new(a.sin(), a.cos()) * r;
                for &dh in &cfg.unstick_turns_rad {
                    if self.fits(cfg, ground, now, p, self.heading + dh) {
                        self.pos = p;
                        self.heading += dh;
                        self.speed = 0.0;
                        self.unsticks += 1;
                        return;
                    }
                }
            }
        }
    }

    /// Height, pitch and roll from the coarse footprint (3 x 3).
    fn settle(&mut self, cfg: &TankCfg, ground: &impl Ground, dt: f32) {
        let (mut sum, mut n, mut front, mut back, mut left, mut right) = (0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
        for f in footprint(cfg, self.pos, self.heading, 3, 3) {
            let g = ground.sample(f.at.x, f.at.y).map_or(self.y, |g| ride_height(cfg, g.0, g.1)).min(self.y + cfg.reach_up_m);
            sum += g;
            n += 1.0;
            if f.lz > 0.0 {
                front += g;
            } else if f.lz < 0.0 {
                back += g;
            }
            if f.lx > 0.0 {
                left += g;
            } else if f.lx < 0.0 {
                right += g;
            }
        }
        let centre = ground.sample(self.pos.x, self.pos.y).map_or(self.y, |g| ride_height(cfg, g.0, g.1));
        self.y = (sum / n).max(centre - cfg.sink_m);
        self.vy += (self.y - self.vy) * (cfg.height_follow * dt).min(1.0);
        let k = (cfg.tilt_follow * dt).min(1.0);
        self.pitch += (-(front - back) / 3.0 / (2.0 * cfg.half_length_m) - self.pitch) * k;
        self.roll += ((left - right) / 3.0 / (2.0 * cfg.half_width_m) - self.roll) * k;
    }

    /// Where the turret turns, on the ground (x, z), metres: [`Tank::turret_at`] off the hull's middle.
    pub fn pivot(&self) -> Vec2 {
        self.pos + turn(self.turret_at, self.heading)
    }

    /// The turret turns toward `target` (a point in the world, metres) at its own speed, round its own ring
    /// ([`Tank::pivot`]); with none it comes back to the front. `aligned` is set when it is on target.
    pub fn aim_turret(&mut self, cfg: &TankCfg, target: Option<Vec3>, dt: f32) {
        let prev = self.turret_yaw;
        let rate = cfg.turret_deg_s.to_radians() * dt;
        let c = self.pivot();
        match target {
            Some(m) => {
                let want = (m.x - c.x).atan2(m.z - c.y);
                self.aim_want = Some(want);
                self.turret_yaw = turn_toward(self.turret_yaw, want, rate);
                self.aligned = ang_diff(self.turret_yaw, want).abs() < cfg.aligned_deg.to_radians();
            }
            None => {
                self.turret_yaw = turn_toward(self.turret_yaw, self.heading, rate);
                self.aligned = false;
                self.aim_want = None;
            }
        }
        self.turret_rate = ang_diff(prev, self.turret_yaw).abs() / dt;
    }
}

/// Highest less lowest.
fn spread(h: &[f32]) -> f32 {
    let (lo, hi) = h.iter().fold((f32::INFINITY, f32::NEG_INFINITY), |(lo, hi), &v| (lo.min(v), hi.max(v)));
    hi - lo
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::GameConfig;

    fn cfg() -> TankCfg {
        GameConfig::load(concat!(env!("CARGO_MANIFEST_DIR"), "/config/game.toml").as_ref()).unwrap().tank
    }

    /// A ground made of a function of (x, z): (height, water depth), on a square map of 200 m.
    struct Fake<F: Fn(f32, f32) -> (f32, f32)>(F);

    impl<F: Fn(f32, f32) -> (f32, f32)> Ground for Fake<F> {
        fn sample(&self, x: f32, z: f32) -> Option<(f32, f32)> {
            ((0.0..=200.0).contains(&x) && (0.0..=200.0).contains(&z)).then(|| (self.0)(x, z))
        }
    }

    /// A flat ground whose sand is soft past z 60 (design/deserto.md D1).
    struct Sandy;

    impl Ground for Sandy {
        fn sample(&self, x: f32, z: f32) -> Option<(f32, f32)> {
            ((0.0..=200.0).contains(&x) && (0.0..=200.0).contains(&z)).then_some((0.0, 0.0))
        }
        fn soft(&self, _x: f32, z: f32) -> bool {
            z > 60.0
        }
    }

    const DT: f32 = 1.0 / 60.0;

    fn run(t: &mut Tank, c: &TankCfg, g: &impl Ground, input: DriveInput, secs: f32) {
        for _ in 0..(secs / DT).round() as usize {
            t.drive(c, g, input, DT);
        }
    }

    const FWD: DriveInput = DriveInput { fwd: 1.0, turn: 0.0, fast: true };

    #[test]
    fn on_flat_ground_it_reaches_its_top_speed_and_keeps_its_line() {
        let c = cfg();
        let g = Fake(|_, _| (5.0, 0.0));
        let mut t = Tank::new(&c, &g, Vec2::new(100.0, 20.0), 0.0);
        run(&mut t, &c, &g, FWD, 5.0);
        assert!((t.speed - c.speed_m_s).abs() < 1e-3, "speed {}", t.speed);
        assert!((t.pos.x - 100.0).abs() < 1e-3, "heading 0 drives along +z");
        assert!(t.pos.y > 20.0 + c.speed_m_s * 3.0);
        assert!((t.vy - 5.0).abs() < 1e-3 && t.pitch.abs() < 1e-4);
    }

    #[test]
    fn the_march_pace_holds_it_back_until_caps_lock() {
        let c = cfg();
        let g = Fake(|_, _| (0.0, 0.0));
        let mut t = Tank::new(&c, &g, Vec2::new(100.0, 20.0), 0.0);
        run(&mut t, &c, &g, DriveInput { fast: false, ..FWD }, 4.0);
        assert!((t.speed - c.march_m_s).abs() < 1e-3);
    }

    #[test]
    fn it_climbs_a_ramp_and_pitches_nose_up() {
        // 30 % up along +z: steep, but a ramp, not a cliff.
        let c = cfg();
        let g = Fake(|_, z| ((z - 40.0).max(0.0) * 0.3, 0.0));
        let mut t = Tank::new(&c, &g, Vec2::new(100.0, 30.0), 0.0);
        run(&mut t, &c, &g, FWD, 6.0);
        assert!(t.pos.y > 60.0, "it kept going: z {}", t.pos.y);
        assert!(t.pitch < -0.2, "nose up: pitch {}", t.pitch);
        assert_eq!(t.unsticks, 0);
    }

    /// design/deserto.md D1: on a dune's soft sand it goes at its `sand_k` share of its firm ground's speed.
    #[test]
    fn on_soft_sand_it_slows_to_its_share_of_the_firm_speed() {
        // Arrange
        let c = cfg();
        assert!(c.sand_k < 1.0, "sand_k {}", c.sand_k);
        let g = Sandy;
        let mut firm = Tank::new(&c, &g, Vec2::new(100.0, 4.0), 0.0);
        let mut soft = Tank::new(&c, &g, Vec2::new(100.0, 70.0), 0.0);
        // Act
        run(&mut firm, &c, &g, FWD, 4.0);
        run(&mut soft, &c, &g, FWD, 4.0);
        // Assert
        assert!(firm.pos.y < 60.0, "still on firm ground: z {}", firm.pos.y);
        assert!((firm.speed - c.speed_m_s).abs() < 1e-3, "firm speed {}", firm.speed);
        assert!((soft.speed - c.speed_m_s * c.sand_k).abs() < 1e-3, "soft speed {} (firm {})", soft.speed, c.speed_m_s);
    }

    /// S1 (design/montagna.md): a slope past its pitch stops it at the foot, though it has no step it could not climb
    /// (with no limit to its pitch it went up); a gentler one it climbs, slower than on the flat.
    #[test]
    fn a_slope_past_its_pitch_stops_it_and_a_gentler_one_slows_it() {
        // Arrange: 90 % and 40 % up along +z from z 40, and the flat
        let c = cfg();
        let steep = Fake(|_, z| ((z - 40.0).max(0.0) * 0.9, 0.0));
        let gentle = Fake(|_, z| ((z - 40.0).max(0.0) * 0.4, 0.0));
        let flat = Fake(|_, _| (0.0, 0.0));
        let mut free = c.clone();
        (free.pitch_max, free.roll_max) = (0.0, 0.0);
        // Act
        let mut a = Tank::new(&c, &steep, Vec2::new(100.0, 30.0), 0.0);
        run(&mut a, &c, &steep, FWD, 8.0);
        let mut b = Tank::new(&free, &steep, Vec2::new(100.0, 30.0), 0.0);
        run(&mut b, &free, &steep, FWD, 8.0);
        let mut u = Tank::new(&c, &gentle, Vec2::new(100.0, 30.0), 0.0);
        run(&mut u, &c, &gentle, FWD, 8.0);
        let mut f = Tank::new(&c, &flat, Vec2::new(100.0, 30.0), 0.0);
        run(&mut f, &c, &flat, FWD, 8.0);
        // Assert
        assert!(a.pos.y < 40.0 + c.half_length_m + 1.0, "stopped at the foot of 90 %: z {}", a.pos.y);
        assert!(b.pos.y > 55.0, "with no limit it went up: z {}", b.pos.y);
        assert!(u.pos.y > 55.0, "it climbs 40 %: z {}", u.pos.y);
        assert!(u.pos.y - 30.0 < (f.pos.y - 30.0) * 0.8, "slower up 40 % ({}) than on the flat ({})", u.pos.y, f.pos.y);
    }

    #[test]
    fn a_cliff_stops_it_and_it_does_not_wedge() {
        let c = cfg();
        let g = Fake(|_, z| (if z > 40.0 { 4.0 } else { 0.0 }, 0.0));
        let mut t = Tank::new(&c, &g, Vec2::new(100.0, 30.0), 0.0);
        run(&mut t, &c, &g, FWD, 4.0);
        assert!(t.pos.y < 40.0 - c.half_length_m + 0.5, "stopped at the foot: z {}", t.pos.y);
        // Back off and turn: it moves again.
        let before = t.pos;
        run(&mut t, &c, &g, DriveInput { fwd: -1.0, turn: 1.0, fast: true }, 2.0);
        assert!(t.pos.distance(before) > 1.0);
    }

    #[test]
    fn it_slides_along_a_wall_met_at_an_angle() {
        // A cliff along the line x = z + 60, met heading south-east-ish: it slides instead of stopping.
        let c = cfg();
        let g = Fake(|x, z| (if x > z + 60.0 { 4.0 } else { 0.0 }, 0.0));
        let mut t = Tank::new(&c, &g, Vec2::new(70.0, 30.0), 0.4);
        run(&mut t, &c, &g, FWD, 6.0);
        assert!(t.pos.y > 50.0, "it went on along the wall: {:?}", t.pos);
        assert!(t.pos.x < t.pos.y + 60.0, "and stayed off it");
    }

    #[test]
    fn deep_water_stops_it_and_a_ford_slows_it() {
        let c = cfg();
        let deep = Fake(|_, z| (0.0, if z > 40.0 { c.deep_water_m + 0.1 } else { 0.0 }));
        let mut t = Tank::new(&c, &deep, Vec2::new(100.0, 30.0), 0.0);
        run(&mut t, &c, &deep, FWD, 4.0);
        assert!(t.pos.y < 40.0);
        let ford = Fake(|_, _| (0.0, c.ford_depth_m + 0.2));
        let mut t = Tank::new(&c, &ford, Vec2::new(100.0, 30.0), 0.0);
        run(&mut t, &c, &ford, FWD, 4.0);
        assert!((t.speed - c.speed_m_s * c.ford_slow).abs() < 1e-3);
    }

    #[test]
    fn an_amphibious_hull_swims_slowly_afloat_across_deep_water() {
        // A river 2.5 m deep from z = 40 on, its bed 2.5 m under the bank: the APC goes in and swims.
        let mut c = cfg();
        (c.swims, c.swim_slow, c.swim_draft_m) = (true, 0.35, 1.1);
        let river = Fake(|_, z| if z > 40.0 { (-2.5, 2.5) } else { (0.0, 0.0) });
        let mut t = Tank::new(&c, &river, Vec2::new(100.0, 30.0), 0.0);
        run(&mut t, &c, &river, FWD, 8.0);
        assert!(t.pos.y > 46.0, "it went into the river: z {}", t.pos.y);
        assert!((t.speed - c.speed_m_s * c.swim_slow).abs() < 1e-3, "at swimming pace: {}", t.speed);
        assert!((t.y - (-1.1)).abs() < 0.05, "afloat, its draft under the surface: y {}", t.y);
    }

    #[test]
    fn a_heavy_hull_stops_at_water_a_lighter_one_fords() {
        // Water 1 m deep: under the light hull's 1.3 m, over the MBT's 0.8 m.
        let light = cfg();
        let mut mbt = cfg();
        mbt.deep_water_m = 0.8;
        let water = Fake(|_, z| (0.0, if z > 40.0 { 1.0 } else { 0.0 }));
        let mut a = Tank::new(&light, &water, Vec2::new(100.0, 30.0), 0.0);
        run(&mut a, &light, &water, FWD, 6.0);
        assert!(a.pos.y > 46.0, "the light hull fords it: z {}", a.pos.y);
        let mut b = Tank::new(&mbt, &water, Vec2::new(100.0, 30.0), 0.0);
        run(&mut b, &mbt, &water, FWD, 6.0);
        assert!(b.pos.y < 40.0, "the MBT stops at the bank: z {}", b.pos.y);
    }

    #[test]
    fn reversing_steers_the_other_way() {
        let c = cfg();
        let g = Fake(|_, _| (0.0, 0.0));
        let mut a = Tank::new(&c, &g, Vec2::new(100.0, 100.0), 0.0);
        let mut b = a.clone();
        run(&mut a, &c, &g, DriveInput { fwd: 1.0, turn: 1.0, fast: true }, 0.5);
        run(&mut b, &c, &g, DriveInput { fwd: -1.0, turn: 1.0, fast: true }, 0.5);
        assert!(a.heading > 0.0 && b.heading < 0.0);
    }

    #[test]
    fn a_hull_in_a_pit_stays_there_and_the_search_gives_up() {
        // A pit 5 cm larger than the hull each way with walls of 3 m: no pose of the search (0.4 m and out) fits.
        let c = cfg();
        let g = Fake(|x: f32, z: f32| (if (x - 100.0).abs() < c.half_width_m + 0.05 && (z - 100.0).abs() < c.half_length_m + 0.05 { 0.0 } else { 3.0 }, 0.0));
        let mut t = Tank::new(&c, &g, Vec2::new(100.0, 100.0), 0.0);
        run(&mut t, &c, &g, FWD, c.unstick_s + 0.5);
        assert_eq!(t.unsticks, 0);
        assert!(t.pos.distance(Vec2::new(100.0, 100.0)) < 0.5);
    }

    #[test]
    fn a_wedged_hull_is_set_on_the_nearest_pose_that_fits() {
        // A pole 1 m wide stands across the hull's path and the bow is pressed against it. Driving on fails, the
        // slides and glances fail (the pole is wider than a step's reach), so after unstick_s the search moves it.
        let c = cfg();
        let g = Fake(|x: f32, z: f32| (if (x - 100.0).abs() < 0.5 && (z - 103.0).abs() < 0.5 { 4.0 } else { 0.0 }, 0.0));
        let mut t = Tank::new(&c, &g, Vec2::new(100.0, 103.0 - 0.5 - c.half_length_m - 0.05), 0.0);
        run(&mut t, &c, &g, FWD, c.unstick_s * 3.0);
        assert!(t.unsticks > 0 || t.pos.y > 104.0, "it got past the pole: {:?}, {} unsticks", t.pos, t.unsticks);
    }

    #[test]
    fn the_turret_turns_at_its_speed_and_is_carried_by_the_hull() {
        let c = cfg();
        let g = Fake(|_, _| (0.0, 0.0));
        let mut t = Tank::new(&c, &g, Vec2::new(100.0, 100.0), 0.0);
        let east = Some(Vec3::new(150.0, 0.0, 100.0));
        t.aim_turret(&c, east, 0.5);
        assert!((t.turret_yaw - c.turret_deg_s.to_radians() * 0.5).abs() < 1e-5);
        assert!(!t.aligned);
        for _ in 0..200 {
            t.aim_turret(&c, east, DT);
        }
        assert!(t.aligned && (t.turret_yaw - std::f32::consts::FRAC_PI_2).abs() < 1e-5);
        // The hull turns; the turret keeps its world bearing only by turning back at its own speed.
        t.drive(&c, &g, DriveInput { fwd: 0.0, turn: 1.0, fast: false }, DT);
        assert!(t.turret_yaw > std::f32::consts::FRAC_PI_2);
    }

    #[test]
    fn it_spawns_on_dry_ground() {
        let c = cfg();
        let g = Fake(|x: f32, _| (0.0, if x < 110.0 { 2.0 } else { 0.0 }));
        let t = Tank::spawn(&c, &g, 200.0).expect("a dry spot exists");
        assert!(t.pos.x - c.half_width_m >= 110.0 - 1e-3, "spawned at {:?}", t.pos);
    }
}
