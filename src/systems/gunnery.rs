//! The tank's cannon: the aim point the turret brings the gun to, the line of fire that turns red past an obstacle, the
//! spread that opens with motion and closes while still, the shot with its scatter, the shell's ballistic flight and
//! what its blast does to the voxels. The rules of js/systems/tank.js (`updateTank`, `lineOfFire`, `fireCannon`,
//! `launch`) and js/systems/combat.js (the shells' flight) @2d9cd4d; the numbers are `[gun]` of config/game.toml.
//!
//! The blast uses the voxel damage of the spike's S3 ([`crate::world::damage`]) and the charge model
//! (production/piano-armi.md C2): a round bursts with its charge, kg (the gun's shell by its calibre, times the
//! Colpo's `fill`), which removes each voxel by its material's integrity; an AP round tunnels with the gun's
//! penetration, which falls with range, and bursts with its small charge where it stops.
//! Rounds hurt no unit yet: units come with the infantry and the enemies (P4, P5).

use bevy::prelude::*;
use serde::Deserialize;

use super::{
    tank::{Tank, TankCfg, turn_toward},
    trees::Trees,
};
use crate::{
    content::shells::{ShellDef, rack},
    world::{
        VoxelMap,
        damage::{ApRound, BlastOut, DamageCfg, ap_tunnel, charge_sphere, hole_r_m, strength},
        noise::LandRng,
    },
};

/// `[gun]` of config/game.toml: the 75 mm gun of the light tank.
#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct GunCfg {
    /// Seconds between rounds.
    pub reload_s: f32,
    /// B6 (production/piano-correzioni-collaudo.md): rounds a pull of the trigger fires (0 or 1: one) and the seconds
    /// between them; the reload after a round that struck a man or a vehicle (0: the usual one); the damage an AP round
    /// keeps after going through a man (0: it stops on him). The main weapon's own, from `weapons.toml`.
    #[serde(default)]
    pub burst: u32,
    /// See `burst`.
    #[serde(default)]
    pub burst_gap_s: f32,
    /// See `burst`.
    #[serde(default)]
    pub hit_reload_s: f32,
    /// See `burst`.
    #[serde(default)]
    pub overpen_k: f32,
    /// B2: how far its round flies before it falls unseen, metres (0: the flight's time plus `life_extra_s`).
    #[serde(default)]
    pub range_max_m: f32,
    /// Damage of a round; the blast's radius, metres; penetration of an AP round, mm.
    pub damage: f32,
    pub blast_m: f32,
    pub pen_mm: f32,
    /// Calibre, mm: the shell's weight and so its Colpi's charges (production/piano-armi.md C2).
    pub calibre_mm: f32,
    /// AP penetration falls with range: times max(`ap_falloff_min`, 1 - range / `ap_falloff_m`).
    pub ap_falloff_m: f32,
    pub ap_falloff_min: f32,
    /// Range, metres: past it the round falls at its end; never closer than `min_range_m`.
    pub range_m: f32,
    pub min_range_m: f32,
    /// The muzzle: `muzzle_ahead_m + barrel_m` ahead of the hull's centre along the turret, `muzzle_y_m` above the
    /// hull (js/systems/tank.js tankMuzzle without a model).
    pub barrel_m: f32,
    pub muzzle_ahead_m: f32,
    pub muzzle_y_m: f32,
    /// Rounds in a full rack.
    pub ammo: u32,
    /// The director's trial (2026-12-20, `rules.tank_weapons.ammo_limited`): 1, the racks count the rounds; 0, no
    /// weapon of the tank spends any, each fires on its own reload. Read it with [`GunCfg::counted`].
    pub ammo_limited: u32,
    /// The shell: speed (m/s) and gravity (m/s²) of its arc; a flight step of at most `substep_m`; it lives the
    /// flight's time plus `life_extra_s`.
    pub shell_speed: f32,
    pub shell_gravity: f32,
    pub substep_m: f32,
    pub life_extra_s: f32,
    /// Spread (a share of the distance): its floor; what speed and turning add; this gun's factors on them.
    pub spread_min: f32,
    pub spread_move: f32,
    pub spread_turn: f32,
    pub spread_turret_k: f32,
    pub spread_k: f32,
    pub move_k: f32,
    /// What a shot adds; how fast it opens (1/s) and closes (seconds); where it starts.
    pub spread_fire: f32,
    pub spread_grow: f32,
    pub aim_time_s: f32,
    pub spread_start: f32,
    /// The scatter is an ellipse this many times longer along the shot than across it, the circle's area.
    pub spread_long: f32,
    /// Reload after Tab changes the round, after the loaded kind runs dry, and when every rack is dry.
    pub cycle_reload_s: f32,
    pub switch_reload_s: f32,
    pub dry_reload_s: f32,
    /// The drawn gun's recoil: its kick (a share), how fast it returns (1/s), how far back at full kick (m).
    pub recoil_kick: f32,
    pub recoil_return: f32,
    pub recoil_m: f32,
    /// The drawn gun's elevation follows the line of fire at this rate, degrees a second.
    pub elev_deg_s: f32,
    /// The line of fire: points along the arc; nothing within `line_clear_m` of the hull blocks it; the last stretch
    /// is checked this far below the arc, metres.
    pub line_points: usize,
    pub line_clear_m: f32,
    pub line_tail_drop_m: f32,
    /// A round falling faster than this (m/s²) is lobbed: the sight draws its arc (js lineOfFire `curved`: the
    /// factory shell's gravity times 1.5).
    pub curved_g_m_s2: f32,
    /// The coax's muzzle this far ahead of the hull's centre along the turret (js `tankMuzzle(tk, 2.2)`).
    pub coax_muzzle_m: f32,
    /// The main weapon's own ways of firing (production/piano-armi.md E), from its `weapon.<id>`.
    #[serde(default)]
    pub own: GunOwn,
}

impl GunCfg {
    /// True when the tank's weapons count their rounds (`rules.tank_weapons.ammo_limited` 1, as before the trial).
    pub fn counted(&self) -> bool {
        self.ammo_limited > 0
    }
}

/// A main weapon's own ways of firing (production/piano-armi.md E, the sheet's twists), from its `weapon.<id>`; all
/// zero is a plain gun.
#[derive(Deserialize, Clone, Copy, Debug, PartialEq, Default)]
#[serde(default, deny_unknown_fields)]
pub struct GunOwn {
    /// Rounds that spend one Colpo (the Gatling's 5; 0 or 1: each round one).
    pub per_colpo: u32,
    /// A spinning gun (the Gatling): rounds a second when the trigger is first held, at full spin, and the seconds
    /// held from one to the other; it spins down twice as fast when let go.
    pub spin_lo_hz: f32,
    /// See `spin_lo_hz`.
    pub spin_hi_hz: f32,
    /// See `spin_lo_hz`.
    pub spin_s: f32,
    /// Seconds of steady fire before it overheats (0: never), and how long it then stays stopped; it cools a second
    /// a second when not firing.
    pub heat_s: f32,
    /// See `heat_s`.
    pub heat_lock_s: f32,
    /// A drum: rounds fired `mag_gap_s` apart before the long reload (0: none).
    pub mag: u32,
    /// See `mag`.
    pub mag_gap_s: f32,
    /// After a shot the aim stays open this long, the shot adding `open_k` times the usual to the spread (the 120's
    /// recoil); and the camera shakes `shake_k` of its shake.
    pub open_s: f32,
    /// See `open_s`.
    pub open_k: f32,
    /// See `open_s`.
    pub shake_k: f32,
    /// Two barrels this far either side of the line, firing in turn (0: one).
    pub twin_m: f32,
    /// Its tracer's colour, 0xRRGGBB (0: the shell's), and thickness (0: the shell's).
    pub tracer: u32,
    /// See `tracer`.
    pub tracer_r_k: f32,
    /// The Arma principale's factor on the spin's gaps (its reload factor; 0 counts as 1).
    pub rate_k: f32,
}

/// A shell's own look: its weapon's tracer (production/piano-armi.md, «Modelli ed effetti»).
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub struct Tracer {
    /// 0xRRGGBB, 0: the shell's.
    pub col: u32,
    /// Its thickness, times the shell's.
    pub r_k: f32,
}

/// Where the gun points, along the turret at the mouse's distance.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AimPoint {
    /// The point, metres.
    pub p: Vec3,
    /// Its horizontal distance from the hull, metres.
    pub dist: f32,
    /// The mouse is past the range (or nearer than its floor): the round falls at the limit.
    pub out_of_range: bool,
}

/// The arc a round would fly to the aim point, and where it first meets the ground.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LineOfFire {
    /// The arc's points, muzzle first.
    pub pts: Vec<Vec3>,
    /// The first point inside the ground (the line is red from there), or `None` for a clear line.
    pub block: Option<usize>,
    /// Where a standing trunk stops the round, short of any wall ([`LineOfFire::meet_trees`]).
    pub trunk: Option<Vec3>,
    /// A lobbed round: the sight draws its arc and its top (js lineOfFire `curved`).
    pub curved: bool,
}

/// How a round flies to the aim point, for its line of fire (js lineOfFire: a shell, the howitzer's and the salvo's
/// lob, a beam or a bullet in a straight line).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Path {
    /// The gun's shell, at `[gun]`'s speed and gravity.
    #[default]
    Shell,
    /// A lobbed round: its gravity (m/s²) and flight time (s).
    Lob { g: f32, t: f32 },
    /// A beam or a bullet: straight, from the muzzle to a man's chest over the point.
    Straight,
}

/// The standing trees on the lines of fire: they stop the coax's rounds, and with `shell` the main weapon's too (a gun's
/// shell bursts on a trunk; a heavy weapon's beam, stream, lob or missile passes it).
#[derive(Clone, Copy)]
pub struct Trunks<'a> {
    /// The map's.
    pub trees: &'a Trees,
    /// See the type.
    pub shell: bool,
}

/// Where a round meets what it hits and which way that surface faces (js/view.js `surfaceHit`, iteration 139): the
/// point, the surface's normal toward the side the round comes from, and the round's direction.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Surface {
    /// The point, metres.
    pub c: Vec3,
    /// The surface's normal: up for the ground and roofs, sideways for a wall, between for a slope.
    pub n: Vec3,
    /// The round's direction as it meets it.
    pub u: Vec3,
}

impl Surface {
    /// Level ground at `c`, the shot along the bearing `yaw`.
    pub fn level(c: Vec3, yaw: f32) -> Self {
        Self { c, n: Vec3::Y, u: Vec3::new(yaw.sin(), 0.0, yaw.cos()) }
    }

    /// The two axes of an ellipse lying on the surface (js view.js `surfAxes`): along the shot as it meets it, and
    /// across. Head-on into a wall the range error lands up or down it.
    pub fn axes(&self) -> (Vec3, Vec3) {
        let n = self.n;
        let mut ax = self.u - n * self.u.dot(n);
        if ax.length_squared() < 0.04 {
            ax = Vec3::Y - n * n.y;
        }
        if ax.length_squared() < 1e-4 {
            ax = Vec3::X;
        }
        let ax = ax.normalize();
        (ax, n.cross(ax).normalize_or_zero())
    }

    /// `n + 1` points of an ellipse on the surface (js `surfScreen` before the projection): half-axes `ra` along the
    /// shot and `rb` across, lifted `lift` off it, from angle `a0` round to `a1` in the ellipse's own frame.
    pub fn ellipse(&self, ra: f32, rb: f32, lift: f32, n: usize, a0: f32, a1: f32) -> impl Iterator<Item = Vec3> + '_ {
        let (ax, ay) = self.axes();
        let n = n.max(1);
        (0..=n).map(move |i| {
            let t = a0 + (a1 - a0) * i as f32 / n as f32;
            self.c + ax * (t.cos() * ra) + ay * (t.sin() * rb) + self.n * lift
        })
    }
}

/// The side of the trunk met at `p` by a round flying along `u`: upright, facing where the round comes from.
fn trunk_side(p: Vec3, u: Vec3) -> Surface {
    Surface { c: p, n: -Vec3::new(u.x, 0.0, u.z).normalize_or(Vec3::Z), u }
}

/// The surface a round meets going from `p` (in the open) toward `q` (in or past the obstacle): the first solid point
/// and its normal, read off which of the six neighbours round the contact are solid (js view.js `surfaceHit`).
pub fn surface_hit(map: &VoxelMap, p: Vec3, q: Vec3) -> Surface {
    let d = q - p;
    let len = d.length().max(1e-3);
    let u = d / len;
    let vm = map.voxel_m;
    let water = map.ids.water;
    let c = crate::world::damage::ray_hit(&map.world, p / vm, u, (len + 1.5) / vm, |m| m != 0 && m != water).map_or(q, |(_, at)| at * vm);
    let (e, b) = (0.3, c - u * 0.05);
    let mut n = Vec3::ZERO;
    for a in [Vec3::X, Vec3::NEG_X, Vec3::Y, Vec3::NEG_Y, Vec3::Z, Vec3::NEG_Z] {
        if blocks_line(map, b + a * e) {
            n -= a;
        }
    }
    let mut n = if n.length() < 0.5 { -u } else { n.normalize() };
    if n.dot(u) > 0.0 {
        n = -n;
    }
    if n.y > 0.8 {
        n = Vec3::Y;
    }
    Surface { c, n, u }
}

/// Where the coax's rounds go now (js tank.js `state.aimS`, `state.fireLine2`; the director, 2026-12-23: the sight
/// shows where the rounds really go): the point on the turret's line at the distance and height of the player's aim
/// ([`cursor_aim`]), wherever the turret points while it turns; with the turret laid it is that very point, so the
/// ring's middle stands under the cross (the director, 2026-12-28).
#[derive(Clone, Debug, PartialEq)]
pub struct CoaxSight {
    /// The point on the turret's line, metres.
    pub p: Vec3,
    /// The point is past the coax's longest flight (js `short`: "MG fuori portata").
    pub short: bool,
    /// The coax's straight line, from its muzzle to the point, or to what stands in the way short of it.
    pub line: LineOfFire,
    /// Where the sight's ring lies: on the point, or on what stands in the way short of it.
    pub surface: Surface,
    /// Something stands in the line's way short of the point.
    pub blocked: bool,
}

impl LineOfFire {
    /// The first point where something stands in the way. A block at the last point is the round landing where it
    /// was aimed, not an obstacle (js/view.js @2d9cd4d).
    pub fn obstructed(&self) -> Option<usize> {
        self.block.filter(|&b| b + 1 < self.pts.len())
    }

    /// The first standing trunk on the line, short of the wall that blocks it, as the shell meets it
    /// ([`Shell::fly_past`], in steps of `step` metres): the line stops there. The tree the round is aimed at is where
    /// it lands, not an obstacle.
    fn meet_trees(&mut self, trees: &Trees, step: f32) {
        let Some((&to, n)) = self.pts.last().zip(self.pts.len().checked_sub(1)) else { return };
        for k in 1..=self.block.unwrap_or(n) {
            let (a, b) = (self.pts[k - 1], self.pts[k]);
            let parts = ((b - a).length() / step.max(0.05)).ceil().max(1.0) as i32;
            let Some(p) = (1..=parts).map(|i| a.lerp(b, i as f32 / parts as f32)).find(|p| trees.stands(*p)) else { continue };
            self.trunk = Some(p);
            let its_own = trees.stands(to) && Trees::cell(p.xz()) == Trees::cell(to.xz());
            self.block = Some(if its_own { n } else { k.min(n - 1).max(1) });
            return;
        }
    }
}

/// What the gunner sees: the aim point, the line of fire, the surface the round meets and the coax's own sight.
#[derive(Component, Clone, Debug, Default, PartialEq)]
pub struct Sight {
    pub aim: Option<AimPoint>,
    pub line: LineOfFire,
    /// Where the round meets: the first thing in the way, or the surface at the aim point (js view.js `state.ret.S`).
    pub surface: Option<Surface>,
    /// The coax's sight, while there is an aim.
    pub coax: Option<CoaxSight>,
}

/// The gun's state.
#[derive(Component, Clone, Debug)]
pub struct Gun {
    /// Seconds to the next round.
    pub reload: f32,
    /// Spread, a share of the distance.
    pub spread: f32,
    /// The drawn gun's recoil, 0-1, and elevation, radians.
    pub recoil: f32,
    pub elev: f32,
    /// Rounds of each kind (`[[shell]]` order) and the kind loaded.
    pub ammo: Vec<u32>,
    pub loaded: usize,
    /// Rounds fired.
    pub shots: u32,
    /// Rounds of the burst still to go (B6): they fire on their own, `burst_gap_s` apart.
    pub burst_left: u32,
    /// Rounds still to come out of the Colpo begun ([`GunOwn::per_colpo`]).
    pub colpo_left: u32,
    /// A spinning gun's spin, 0-1; its seconds of steady fire; the seconds it stays stopped, overheated.
    pub spin: f32,
    /// See `spin`.
    pub heat: f32,
    /// See `spin`.
    pub lock: f32,
    /// Rounds left in the drum ([`GunOwn::mag`]).
    pub mag_left: u32,
    /// Seconds the aim stays open after a shot ([`GunOwn::open_s`]).
    pub open_t: f32,
    /// The barrel the next round leaves from, of two ([`GunOwn::twin_m`]).
    pub side: bool,
    rng: LandRng,
}

/// Whether the main weapon `weapon` (its id) fires rockets, not shells (js loadout.js:185: the rocket launcher's round
/// is an `rpg`, with a rocket's trail, its HEAT burst and its sound).
pub fn fires_rockets(weapon: &str) -> bool {
    weapon == "rl"
}

/// A shell in flight.
#[derive(Component, Clone, Debug, PartialEq)]
pub struct Shell {
    /// Position and velocity, metres and m/s.
    pub pos: Vec3,
    pub vel: Vec3,
    /// Where it was fired from (x, z), for the AP's range.
    pub origin: Vec2,
    /// Seconds it has left.
    pub life: f32,
    /// The kind of round (`[[shell]]` index).
    pub kind: usize,
    /// Its damage as a part of a fresh round's: an AP round that went through a man keeps `overpen_k` (B6).
    pub dmg_k: f32,
}

/// What a flight step did.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Flight {
    /// Still flying.
    Flying,
    /// Left the map or ran out of time.
    Gone,
    /// Met the ground (or water) here, metres.
    Hit(Vec3),
}

/// The muzzle of a tank, metres.
pub fn muzzle(cfg: &GunCfg, tank: &Tank) -> Vec3 {
    let off = cfg.muzzle_ahead_m + cfg.barrel_m;
    let c = tank.pivot();
    Vec3::new(c.x + tank.turret_yaw.sin() * off, tank.vy + tank.lift_m + cfg.muzzle_y_m, c.y + tank.turret_yaw.cos() * off)
}

/// The launch velocity of a shell from `from` to land at `to`: constant across, an arc up and down (launch).
fn launch_velocity(cfg: &GunCfg, from: Vec3, to: Vec3) -> (Vec3, f32) {
    let d = (to - from).xz();
    let t = d.length().max(0.5) / cfg.shell_speed;
    let g = cfg.shell_gravity;
    let vy = (to.y - from.y + 0.5 * g * t * t) / t;
    (Vec3::new(d.x / t, vy, d.y / t), t)
}

/// Solid for the line of fire: any voxel but air and water (a round bursts on water; the line looks through it).
fn blocks_line(map: &VoxelMap, p: Vec3) -> bool {
    let v = (p / map.voxel_m).floor().as_ivec3();
    let m = map.world.get(v.x, v.y, v.z).0;
    m != 0 && m != map.ids.water
}

/// Solid for a shell: any voxel, water included.
fn stops_shell(map: &VoxelMap, p: Vec3) -> bool {
    let v = (p / map.voxel_m).floor().as_ivec3();
    map.world.get(v.x, v.y, v.z).0 != 0
}

/// The line of fire from the muzzle to the aim point (lineOfFire): the same arc the shell will fly.
pub fn line_of_fire(cfg: &GunCfg, map: &VoxelMap, tank: &Tank, to: Vec3) -> LineOfFire {
    let mut out = LineOfFire::default();
    line_of_fire_into(cfg, map, tank, to, &mut out);
    out
}

/// [`line_of_fire`] written into `out`, reusing its points' buffer: what the fixed step calls, allocating nothing
/// once the buffer has grown.
pub fn line_of_fire_into(cfg: &GunCfg, map: &VoxelMap, tank: &Tank, to: Vec3, out: &mut LineOfFire) {
    path_into(cfg, map, tank, muzzle(cfg, tank), to, Path::Shell, out);
}

/// The coax's muzzle: where the model has it beside the gun ([`Tank::coax_at`], turned with the turret round its
/// ring), or `coax_muzzle_m` ahead of the ring on the gun's line before the model is read (js `tankMuzzle(tk, 2.2)`).
pub fn coax_muzzle(cfg: &GunCfg, tank: &Tank) -> Vec3 {
    let c = tank.pivot();
    match tank.coax_at {
        Some(m) => {
            let p = c + crate::systems::tank::turn(Vec2::new(m.x, m.z), tank.turret_yaw);
            Vec3::new(p.x, tank.vy + tank.lift_m + m.y, p.y)
        }
        None => {
            let off = cfg.coax_muzzle_m;
            Vec3::new(c.x + tank.turret_yaw.sin() * off, tank.vy + tank.lift_m + cfg.muzzle_y_m, c.y + tank.turret_yaw.cos() * off)
        }
    }
}

/// A man as he is drawn, or a vehicle's body, for the cursor and the player's rounds: his feet, metres, and the upright
/// cylinder his figure fills ([`InfantryCfg::figure`]).
///
/// [`InfantryCfg::figure`]: crate::systems::infantry::InfantryCfg::figure
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DrawnMan {
    /// Where his feet are, metres.
    pub feet: Vec3,
    /// His figure's height on screen, metres.
    pub h: f32,
    /// His figure's half-width on screen, metres.
    pub r: f32,
}

impl DrawnMan {
    /// The man `m` as he is drawn.
    pub fn of(ic: &crate::systems::infantry::InfantryCfg, m: &crate::systems::infantry::Soldier) -> Self {
        let (h, r) = ic.figure(m);
        Self { feet: Vec3::new(m.pos.x, m.y, m.pos.y), h, r }
    }

    /// The body of a vehicle or an obstacle ([`Mark`]): the cylinder the gun's rounds burst on.
    ///
    /// [`Mark`]: crate::systems::hittable::Mark
    pub fn of_mark(m: &crate::systems::hittable::Mark) -> Self {
        Self { feet: Vec3::new(m.pos.x, m.y, m.pos.y), h: m.top, r: m.rad }
    }
}

/// The first of `men` whose drawn figure the camera's ray (`origin`, `dir` a unit vector) meets nearer than `until`
/// metres (the ground or wall it meets first, so a man behind a wall is not picked through it), pure.
///
/// ```
/// use bevy::math::Vec3;
/// use rustline::systems::gunnery::{DrawnMan, man_under_ray};
/// let man = DrawnMan { feet: Vec3::new(10.0, 0.0, 0.0), h: 2.3, r: 0.5 };
/// // looking down at 45 degrees through his chest
/// let dir = Vec3::new(0.0, -1.0, 1.0).normalize();
/// let origin = Vec3::new(10.0, 1.5, 0.0) - dir * 50.0;
/// assert_eq!(man_under_ray(origin, dir, 100.0, &[man]), Some(0));
/// // a wall the ray meets first hides him
/// assert_eq!(man_under_ray(origin, dir, 40.0, &[man]), None);
/// ```
pub fn man_under_ray(origin: Vec3, dir: Vec3, until: f32, men: &[DrawnMan]) -> Option<usize> {
    figure_under_ray(origin, dir, until, men).map(|(i, _, _)| i)
}

/// [`man_under_ray`] with where along the ray it is inside his figure: the index, and the ray's lengths where it
/// enters and leaves the figure's cylinder.
pub fn figure_under_ray(origin: Vec3, dir: Vec3, until: f32, men: &[DrawnMan]) -> Option<(usize, f32, f32)> {
    let flat = dir.xz();
    let a = flat.length_squared();
    men.iter()
        .enumerate()
        .filter_map(|(i, m)| {
            let o = origin.xz() - m.feet.xz();
            let (b, c) = (o.dot(flat), o.length_squared() - m.r * m.r);
            // the ray meets the upright cylinder between t0 and t1 (looking straight down: over it all the way)
            let (t0, t1) = if a < 1e-9 {
                if c > 0.0 {
                    return None;
                }
                (f32::NEG_INFINITY, f32::INFINITY)
            } else {
                let disc = b * b - a * c;
                if disc < 0.0 {
                    return None;
                }
                let s = disc.sqrt();
                ((-b - s) / a, (-b + s) / a)
            };
            // ... and its slab from his feet to his head
            let (lo, hi) = (m.feet.y, m.feet.y + m.h);
            let (u0, u1) = if dir.y.abs() < 1e-6 {
                if origin.y < lo || origin.y > hi {
                    return None;
                }
                (f32::NEG_INFINITY, f32::INFINITY)
            } else {
                let (ua, ub) = ((lo - origin.y) / dir.y, (hi - origin.y) / dir.y);
                (ua.min(ub), ua.max(ub))
            };
            let (t_in, t_out) = (t0.max(u0).max(0.0), t1.min(u1));
            (t_in <= t_out && t_in < until).then_some((i, t_in, t_out))
        })
        .min_by(|x, y| x.1.total_cmp(&y.1))
}

/// What the player aims at (pure), for every weapon alike (the director, 2026-12-28): the point of the camera's ray that
/// the player's cross covers. The first thing the ray meets: on a figure (`figs`: a man as drawn, a vehicle's body)
/// the middle of the ray's way through it; else `ground`, the voxel the ray meets (the ground, a wall, a roof). It is
/// always on the ray, so it is drawn under the cross whatever it is on: never a man's feet, never his middle line,
/// nothing that draws the cursor to itself.
///
/// ```
/// use bevy::math::Vec3;
/// use rustline::systems::gunnery::{DrawnMan, cursor_aim};
/// let man = DrawnMan { feet: Vec3::new(10.0, 0.0, 0.0), h: 2.3, r: 0.5 };
/// let dir = Vec3::new(0.0, -1.0, 1.0).normalize();
/// // the cursor on his chest: a point of his figure, on the ray
/// let origin = Vec3::new(10.2, 1.4, 0.0) - dir * 50.0;
/// let p = cursor_aim(origin, dir, Some(Vec3::new(10.2, 0.0, 1.4)), &[man]).unwrap();
/// assert!((p - Vec3::new(10.2, 1.4, 0.0)).length() < 1e-3);
/// // the cursor on the ground a metre off him: the ground
/// let off = Vec3::new(11.0, 0.0, 0.0);
/// assert_eq!(cursor_aim(off - dir * 50.0, dir, Some(off), &[man]), Some(off));
/// ```
pub fn cursor_aim(origin: Vec3, dir: Vec3, ground: Option<Vec3>, figs: &[DrawnMan]) -> Option<Vec3> {
    let until = ground.map_or(f32::INFINITY, |g| (g - origin).length());
    match figure_under_ray(origin, dir, until + 1e-3, figs) {
        Some((_, t_in, t_out)) => Some(origin + dir * (t_in + t_out.min(until).max(t_in)) * 0.5),
        None => ground,
    }
}

/// The player's aim passing from one thing to the one behind it (a man's edge to the ground, 2026-12-28): `goal` lies on
/// the cross's ray (`origin`, unit `dir`), the aim was `last`. The turret stands aside of the camera, so the jump in
/// depth is a turn for it and the ring would leave the cross till it is laid again: the aim slides along the ray
/// instead, never off the cross, no faster than the turret at `pivot` can follow, `step` radians this frame. A turn of
/// more than `most` radians is another target: the goal at once.
pub fn slide_aim(last: Vec3, origin: Vec3, dir: Vec3, goal: Vec3, pivot: Vec2, step: f32, most: f32) -> Vec3 {
    let t0 = (last - origin).dot(dir);
    let t1 = (goal - origin).dot(dir);
    let at = |t: f32| origin + dir * t;
    let bearing = |p: Vec3| (p.x - pivot.x).atan2(p.z - pivot.y);
    let b0 = bearing(at(t0));
    let turn = |t: f32| crate::systems::tank::ang_diff(b0, bearing(at(t))).abs();
    let whole = turn(t1);
    if whole <= step || whole > most {
        return goal;
    }
    let (mut lo, mut hi) = (0.0, 1.0);
    for _ in 0..14 {
        let k = (lo + hi) * 0.5;
        if turn(t0 + (t1 - t0) * k) <= step { lo = k } else { hi = k }
    }
    at(t0 + (t1 - t0) * lo)
}

/// The height, metres, of the player's aim `m` carried to `at` on the turret's line: `m`'s own once the turret is laid
/// on it; while it turns, over the ground there as `m` stands over its own (never under it).
fn carried_y(map: &VoxelMap, laid: bool, m: Vec3, at: Vec2) -> f32 {
    if laid { m.y } else { map.height_at(at.x, at.y) + (m.y - map.height_at(m.x, m.z)).max(0.0) }
}

/// The surface the sight's ring lies on at the aim point `p`, met along `u` from `before`: level on open ground and on
/// a figure (so the ring keeps its shape as the cursor passes over a man), the wall's face on a wall. A step of the
/// ground of one voxel is ground.
fn aimed_surface(map: &VoxelMap, before: Vec3, p: Vec3, yaw: f32) -> Surface {
    if p.y >= map.height_at(p.x, p.z) - map.voxel_m * 1.5 {
        return Surface::level(p, yaw);
    }
    let s = surface_hit(map, before, p + (p - before).normalize_or_zero() * 0.05);
    if s.c.distance(p) < 1.0 { Surface { c: p, ..s } } else { Surface::level(p, yaw) }
}

/// The coax's sight for the player's aim `at` (pure over the map): the point on the turret's line at `at`'s distance from
/// the turret's ring and at its height (where [`crate::systems::combat::coax_dir`] lays the rounds, before their
/// scatter), the straight line from the coax's muzzle to it, stopped by the first wall or ground in its way
/// ([`blocks_line`], clear of our own hull; a step of the ground near the point is no obstacle, as for the rounds:
/// [`COAX_GRAZE_M`]) or by a standing trunk of `trees`, and the surface the ring lies on. `line` is reused.
pub fn coax_sight(cfg: &GunCfg, map: &VoxelMap, tank: &Tank, at: Vec3, range: f32, trees: Option<&Trees>, mut line: LineOfFire) -> CoaxSight {
    let pv = tank.pivot();
    let d = (at.xz() - pv).length().max(3.0);
    let (bx, bz) = (pv.x + tank.turret_yaw.sin() * d, pv.y + tank.turret_yaw.cos() * d);
    let p = Vec3::new(bx, carried_y(map, tank.aligned, at, Vec2::new(bx, bz)), bz);
    let from = coax_muzzle(cfg, tank);
    let u = (p - from).normalize_or(Vec3::Z);
    let step = map.voxel_m.max(0.1);
    let len = (p - from).length().min(range);
    // clear of the muzzle's first metre, as the rounds (combat::bullet_flight)
    let on_trunk = |q: Vec3| trees.is_some_and(|t| t.stands(q)) && q.distance(from) > 1.0;
    let end = (1..(len / step) as i32)
        .map(|k| from + u * (k as f32 * step))
        .find(|q| on_trunk(*q) || (q.xz() - tank.pos).length() > cfg.line_clear_m && blocks_line(map, *q) && !grazes(map.height_at(q.x, q.z), from, p, *q));
    line.trunk = end.filter(|q| on_trunk(*q));
    // the tree the coax is laid at is where its rounds land, not an obstacle
    let its_own = line.trunk.is_some_and(|q| on_trunk(p) && Trees::cell(q.xz()) == Trees::cell(p.xz()));
    line.pts.clear();
    line.pts.extend([from, end.unwrap_or(from + u * len)]);
    line.block = end.map(|_| 0);
    line.curved = false;
    let surface = match end {
        Some(q) if line.trunk.is_some() => trunk_side(q, u),
        Some(q) => surface_hit(map, q - u * step, q),
        None => aimed_surface(map, p - u * step, p, tank.turret_yaw),
    };
    CoaxSight { p, short: (p.xz() - pv).length() > range, line, surface, blocked: end.is_some() && !its_own }
}

/// Firing up a slope, a step of the ground within this of the point the coax is laid at, and no higher than it, does not
/// stop its rounds: they would end on the riser in front of the ground the cross is on.
pub const COAX_GRAZE_M: f32 = 3.0;
/// ... nor more than this deep in it, metres.
const COAX_GRAZE_DEEP_M: f32 = 0.35;

/// Whether the ground `top` high at `q`, on the line from `from` to the point `p` it is laid at, is only such a step
/// ([`COAX_GRAZE_M`]).
pub fn grazes(top: f32, from: Vec3, p: Vec3, q: Vec3) -> bool {
    from.y < p.y && top <= p.y + 0.05 && q.y >= top - COAX_GRAZE_DEEP_M && q.xz().distance(p.xz()) <= COAX_GRAZE_M && from.xz().distance_squared(q.xz()) < from.xz().distance_squared(p.xz())
}

/// The line of fire from `m` to `to` for a round flying `path` (js lineOfFire), into `out`.
pub fn path_into(cfg: &GunCfg, map: &VoxelMap, tank: &Tank, m: Vec3, to: Vec3, path: Path, out: &mut LineOfFire) {
    let (g, t_all, to) = match path {
        Path::Shell => (cfg.shell_gravity, launch_velocity(cfg, m, to).1, to),
        Path::Lob { g, t } => (g, t.max(0.05), to),
        Path::Straight => (0.0, 1.0, to),
    };
    let v = Vec3::new(0.0, (to.y - m.y + 0.5 * g * t_all * t_all) / t_all, 0.0);
    let n = cfg.line_points.max(2);
    out.pts.clear();
    (out.block, out.trunk) = (None, None);
    out.curved = g > 0.0 && (matches!(path, Path::Lob { .. }) || g > cfg.curved_g_m_s2);
    for k in 0..=n {
        let f = k as f32 / n as f32;
        let t = t_all * f;
        let p = Vec3::new(m.x + (to.x - m.x) * f, m.y + v.y * t - 0.5 * g * t * t, m.z + (to.z - m.z) * f);
        out.pts.push(p);
        // the stretch up to it, a voxel at a time: a thin wall between two points stops the round too
        if out.block.is_none() && k > 0 && k < n {
            let q = out.pts[k - 1];
            let parts = ((p - q).length() / map.voxel_m.max(0.05)).ceil().max(1.0) as i32;
            let met = |i| {
                let s = q.lerp(p, i as f32 / parts as f32);
                (s.xz() - tank.pos).length() > cfg.line_clear_m && blocks_line(map, s)
            };
            if (1..=parts).any(met) {
                out.block = Some(k);
            }
        }
    }
    if out.block.is_none() {
        let (p, q) = (out.pts[n - 1], out.pts[n]);
        for s in 1..4 {
            let f = s as f32 / 4.0;
            if blocks_line(map, p + (q - p) * f - Vec3::Y * cfg.line_tail_drop_m) {
                out.block = Some(n);
                break;
            }
        }
    }
}

impl Gun {
    /// A gun with full racks, its scatter drawn from `seed`.
    pub fn new(cfg: &GunCfg, shells: &[ShellDef], seed: u32) -> Self {
        Self {
            reload: 0.0,
            spread: cfg.spread_start,
            recoil: 0.0,
            elev: 0.0,
            ammo: rack(shells, cfg.ammo),
            loaded: 0,
            shots: 0,
            burst_left: 0,
            colpo_left: 0,
            spin: 0.0,
            heat: 0.0,
            lock: 0.0,
            mag_left: cfg.own.mag,
            open_t: 0.0,
            side: false,
            rng: LandRng::new(seed),
        }
    }

    /// Each step, with the trigger `held` or not: a spinning gun spins up while held and down when let go, heats
    /// while it fires and, past `heat_s`, stops `heat_lock_s` (true then: it has just overheated); it cools a second
    /// a second at rest. A drum emptied by another weapon's numbers is filled.
    pub fn hold(&mut self, cfg: &GunCfg, held: bool, dt: f32) -> bool {
        let o = &cfg.own;
        if self.mag_left > o.mag {
            self.mag_left = o.mag;
        }
        if self.lock > 0.0 {
            self.lock = (self.lock - dt).max(0.0);
            self.spin = 0.0;
            return false;
        }
        if o.spin_hi_hz <= 0.0 {
            self.spin = 0.0;
            self.heat = 0.0;
            return false;
        }
        let up = dt / o.spin_s.max(0.01);
        if held {
            self.spin = (self.spin + up).min(1.0);
            self.heat += dt;
            if o.heat_s > 0.0 && self.heat >= o.heat_s {
                (self.lock, self.heat, self.spin) = (o.heat_lock_s, 0.0, 0.0);
                return true;
            }
        } else {
            self.spin = (self.spin - 2.0 * up).max(0.0);
            self.heat = (self.heat - dt).max(0.0);
        }
        false
    }

    /// One step of the gun's clock: the spread follows the hull's motion and turning, reload and recoil run down.
    pub fn tick(&mut self, cfg: &GunCfg, tank_cfg: &TankCfg, tank: &Tank, dt: f32) {
        let mv = (tank.speed.abs() / tank_cfg.speed_m_s.max(1.0)).min(1.0);
        let hull = (tank.hull_rate / tank_cfg.turn_deg_s.to_radians()).min(1.0);
        let turret = (tank.turret_rate / tank_cfg.turret_deg_s.to_radians()).min(1.0);
        let want = cfg.spread_min * cfg.spread_k
            + cfg.spread_move * cfg.move_k * mv * cfg.spread_k
            + cfg.spread_turn * cfg.move_k * hull
            + cfg.spread_turn * cfg.spread_turret_k * turret;
        if want > self.spread {
            self.spread += (want - self.spread) * (cfg.spread_grow * dt).min(1.0);
        } else if self.open_t <= 0.0 {
            // a recoil that shakes the aim (the 120's) keeps it open `open_s` after the shot
            self.spread += (want - self.spread) * (1.0 - (-dt / cfg.aim_time_s).exp());
        }
        self.open_t = (self.open_t - dt).max(0.0);
        self.reload = (self.reload - dt).max(0.0);
        self.recoil = (self.recoil - cfg.recoil_return * dt).max(0.0);
    }

    /// The aim point and the line of fire for a mouse on the ground at `mouse` (metres), written into `out`; the drawn
    /// gun's elevation follows the line. No aim without a mouse point.
    pub fn sight(&mut self, cfg: &GunCfg, map: &VoxelMap, tank: &Tank, mouse: Option<Vec3>, dt: f32, out: &mut Sight) {
        self.sight_path(cfg, map, tank, mouse, dt, Path::Shell, None, out);
    }

    /// [`Gun::sight`] for a round flying `path`, and with `coax` (the player's aim and the coax's longest flight,
    /// metres) the coax's sight (js tank.js `updateTank`: `state.aimP`, `fireLine`, `aimS`, `fireLine2`), and the
    /// surfaces each meets (js view.js).
    #[allow(clippy::too_many_arguments)]
    pub fn sight_path(&mut self, cfg: &GunCfg, map: &VoxelMap, tank: &Tank, mouse: Option<Vec3>, dt: f32, path: Path, coax: Option<(Vec3, f32)>, out: &mut Sight) {
        self.sight_from(cfg, map, tank, tank, mouse, dt, path, coax, None, out);
    }

    /// [`Gun::sight_path`] for a gun that fires from `arm` (the mech's arms, `mech::arm_tank`): the point is the
    /// turret's, on its line from its own ring, the line of fire from that arm's muzzle to it, so both arms and the
    /// coax meet under the cross. A standing trunk stops a round as a wall does (`trunks`).
    #[allow(clippy::too_many_arguments)]
    pub fn sight_from(&mut self, cfg: &GunCfg, map: &VoxelMap, tank: &Tank, arm: &Tank, mouse: Option<Vec3>, dt: f32, path: Path, coax: Option<(Vec3, f32)>, trunks: Option<Trunks>, out: &mut Sight) {
        let Some(m) = mouse else {
            out.aim = None;
            out.surface = None;
            out.coax = None;
            return;
        };
        let c = tank.pivot();
        let raw = (m.xz() - c).length();
        let d = raw.clamp(cfg.min_range_m, cfg.range_m);
        let at = c + Vec2::new(tank.turret_yaw.sin(), tank.turret_yaw.cos()) * d;
        let laid = tank.aligned && (raw - d).abs() < 0.5;
        let out_of_range = raw > cfg.range_m + 0.5 || raw < cfg.min_range_m - 0.5;
        let ay = if (raw - d).abs() < 0.5 { carried_y(map, laid, m, at) } else { map.height_at(at.x, at.y) };
        let aim = AimPoint { p: Vec3::new(at.x, ay, at.y), dist: d, out_of_range };
        path_into(cfg, map, tank, muzzle(cfg, arm), aim.p, path, &mut out.line);
        if let Some(k) = trunks.filter(|k| k.shell) {
            out.line.meet_trees(k.trees, cfg.substep_m);
        }
        let (a, b) = (out.line.pts[0], out.line.pts[1]);
        let el = (b.y - a.y).atan2((b - a).xz().length());
        self.elev = turn_toward(self.elev, el, cfg.elev_deg_s.to_radians() * dt);
        out.aim = Some(aim);
        // the ring lies on the aim point, or on the first thing in the way short of it (js view.js iteration 141)
        let pts = &out.line.pts;
        out.surface = Some(match out.line.obstructed().filter(|&b| b >= 1) {
            _ if let Some(p) = out.line.trunk => trunk_side(p, (aim.p - pts[0]).normalize_or(Vec3::Z)),
            Some(b) => surface_hit(map, pts[b - 1], pts[b] + (pts[b] - pts[b - 1]).normalize_or_zero() * 0.05),
            None => aimed_surface(map, pts[pts.len() - 2], aim.p, tank.turret_yaw),
        });
        // the coax: the turret's bearing, at the distance and height it is laid at
        let old = out.coax.take();
        out.coax = coax.map(|(at, range)| coax_sight(cfg, map, tank, at, range, trunks.map(|k| k.trees), old.map(|c| c.line).unwrap_or_default()));
    }

    /// Tab: the next kind of round that has any left; the crew needs `cycle_reload_s` to change it.
    pub fn cycle(&mut self, cfg: &GunCfg) {
        let n = self.ammo.len();
        if let Some(next) = (1..n).map(|i| (self.loaded + i) % n).find(|&i| self.ammo[i] > 0) {
            self.loaded = next;
            self.reload = self.reload.max(cfg.cycle_reload_s);
        }
    }

    /// Loads the kind `i` (a click on its box, design/interfaccia-v01.md): as a cycle, but straight to it; nothing when
    /// it is the one loaded, unknown or spent.
    pub fn pick(&mut self, cfg: &GunCfg, i: usize) {
        if i != self.loaded && self.ammo.get(i).is_some_and(|&n| n > 0) {
            self.loaded = i;
            self.reload = self.reload.max(cfg.cycle_reload_s);
        }
    }

    /// The trigger: a round toward the aim point, scattered within the spread, when the gun is loaded. An empty kind
    /// makes the crew load another; with every rack dry nothing goes.
    pub fn try_fire(&mut self, cfg: &GunCfg, map: &VoxelMap, tank: &Tank, aim: &AimPoint) -> Option<Shell> {
        let o = &cfg.own;
        if self.reload > 0.0 || self.lock > 0.0 {
            return None;
        }
        // a burst's rounds, and a Colpo's of several (the Gatling's 5), go on from the Colpo that began them: the
        // sheet's «ogni Colpo è una raffica» (piano-armi.md D, E)
        let new_colpo = self.burst_left == 0 && self.colpo_left == 0;
        if new_colpo && self.ammo[self.loaded] == 0 {
            match (0..self.ammo.len()).find(|&i| self.ammo[i] > 0) {
                Some(i) => {
                    self.loaded = i;
                    self.reload = cfg.switch_reload_s;
                }
                None => self.reload = cfg.dry_reload_s,
            }
            return None;
        }
        // the director's trial: with no round limit the racks only say which kinds it loads
        if new_colpo && cfg.counted() {
            self.ammo[self.loaded] -= 1;
        }
        if o.per_colpo > 1 {
            self.colpo_left = if new_colpo { o.per_colpo - 1 } else { self.colpo_left.saturating_sub(1) };
        }
        // The scatter: a uniform disc stretched into an ellipse along the shot, with the circle's area.
        let r = self.spread * aim.dist;
        let ang = self.rng.next_f64() as f32 * std::f32::consts::TAU;
        let rr = (self.rng.next_f64() as f32).sqrt();
        let k = cfg.spread_long.sqrt();
        let (al, ac) = (ang.cos() * rr * r * k, ang.sin() * rr * r / k);
        let (sy, cy) = tank.turret_yaw.sin_cos();
        let (tx, tz) = (aim.p.x + sy * al + cy * ac, aim.p.z + cy * al - sy * ac);
        // while the turret turns, over the ground there as the aim stands over its own
        let ty = carried_y(map, tank.aligned, aim.p, Vec2::new(tx, tz));
        // two barrels fire in turn, each from its own muzzle (the twin barrel)
        let side = Vec3::new(tank.turret_yaw.cos(), 0.0, -tank.turret_yaw.sin());
        let from = muzzle(cfg, tank) + side * if o.twin_m > 0.0 { if self.side { o.twin_m } else { -o.twin_m } } else { 0.0 };
        self.side = !self.side;
        let to = Vec3::new(tx, ty, tz) + if o.twin_m > 0.0 { from - muzzle(cfg, tank) } else { Vec3::ZERO };
        let (vel, t) = launch_velocity(cfg, from, to);
        // a burst's next round comes on its own after `burst_gap_s`; the last one, the reload (B6)
        if cfg.burst > 1 {
            self.burst_left = if self.burst_left == 0 { cfg.burst - 1 } else { self.burst_left - 1 };
        }
        self.reload = if self.burst_left > 0 { cfg.burst_gap_s } else { cfg.reload_s };
        // a spinning gun fires as fast as it spins (the Gatling); a drum fires its rounds quick, then reloads long
        if o.spin_hi_hz > 0.0 {
            let hz = o.spin_lo_hz + (o.spin_hi_hz - o.spin_lo_hz) * self.spin;
            // a hair under the gap, so a step of the fixed clock that ends on it fires (10 a second is 6 steps of 60)
            self.reload = if o.rate_k > 0.0 { o.rate_k } else { 1.0 } / hz.max(0.1) - 1e-4;
        } else if o.mag > 0 {
            // a drum just mounted is full
            if self.mag_left == 0 {
                self.mag_left = o.mag;
            }
            self.mag_left -= 1;
            if self.mag_left > 0 {
                self.reload = o.mag_gap_s;
            } else {
                self.mag_left = o.mag;
            }
        }
        self.recoil = cfg.recoil_kick;
        self.spread += cfg.spread_fire * cfg.spread_k * if o.open_k > 0.0 { o.open_k } else { 1.0 };
        self.open_t = o.open_s;
        self.shots += 1;
        Some(Shell {
            pos: from,
            vel,
            origin: from.xz(),
            // it flies on past the point to its longest reach (B2: the weapon's `range_max_m`; 0: the old life)
            life: if cfg.range_max_m > 0.0 { (cfg.range_max_m / cfg.shell_speed.max(1.0)).max(t + 0.1) } else { t + cfg.life_extra_s },
            kind: self.loaded,
            dmg_k: 1.0,
        })
    }
}

impl Shell {
    /// One step of flight in substeps of at most `substep_m`: gravity and the first solid voxel or water met (the hit
    /// is half a substep back, outside it). Past the point it was aimed at it flies on till it meets something: no
    /// brake (the director's test 2026-12-10, production/piano-correzioni-collaudo.md B1).
    pub fn fly(&mut self, cfg: &GunCfg, map: &VoxelMap, dt: f32) -> Flight {
        self.fly_past(cfg, map, |_| false, dt)
    }

    /// [`Self::fly`], a point where `stops` holds (a standing trunk, crate::systems::trees) met as a solid voxel.
    pub fn fly_past(&mut self, cfg: &GunCfg, map: &VoxelMap, stops: impl Fn(Vec3) -> bool, dt: f32) -> Flight {
        let n = (self.vel.length() * dt / cfg.substep_m).ceil().max(1.0);
        let h = dt / n;
        let side = map.side_m();
        for _ in 0..n as u32 {
            self.vel.y -= cfg.shell_gravity * h;
            self.pos += self.vel * h;
            let p = self.pos;
            if p.x < 0.0 || p.z < 0.0 || p.x > side || p.z > side || p.y < 0.0 {
                return Flight::Gone;
            }
            if stops_shell(map, p) || stops(p) {
                return Flight::Hit(p - self.vel * h * 0.5);
            }
        }
        self.life -= dt;
        if self.life <= 0.0 { Flight::Gone } else { Flight::Flying }
    }
}

/// The blast of a round of kind `def` at `at` (metres), flying along `dir`, fired `range` metres away. The voxels it
/// removes are added to `gone` (voxel coordinates and material), for the debris.
#[allow(clippy::too_many_arguments)]
pub fn explode(
    map: &mut VoxelMap,
    dmg_cfg: &DamageCfg,
    gun: &GunCfg,
    def: &ShellDef,
    at: Vec3,
    dir: Vec3,
    range: f32,
    gone: &mut Vec<(IVec3, u8)>,
) -> BlastOut {
    let vm = map.voxel_m;
    let kg = def.kg(gun.calibre_mm, dmg_cfg.charge_shell_k);
    let c = at / vm;
    if def.pierce {
        let pen = def.pen(gun.pen_mm, range, gun.ap_falloff_min);
        let u = dir.normalize_or_zero();
        // From a voxel before the hit, so the voxel it entered is the first it crosses; its rim the hole its charge
        // would dig in the ground, its strength the gun's damage.
        let rad = hole_r_m(dmg_cfg, kg, dmg_cfg.charge_ground_hp) / vm;
        let round = ApRound { pen_mm: pen, rad, k: strength(dmg_cfg, gun.damage * def.damage_k), kg };
        let out = ap_tunnel(&mut map.world, &map.props, dmg_cfg, c - u, u, round, vm, gone);
        // a delay fuze bursts its charge where the tunnel ends, inside what it broke through (B2)
        if def.fuze == "delay" && out.crossed > 0 {
            let inner = charge_sphere(&mut map.world, &map.props, dmg_cfg, out.end, kg, vm, gone);
            return BlastOut { touched: out.hit.touched + inner.touched, gone: out.hit.gone + inner.gone, refused: out.hit.refused + inner.refused };
        }
        out.hit
    } else {
        blast_crater(map, dmg_cfg, at, kg, gone)
    }
}

/// The blast of `kg` of explosive at `at` (metres): each voxel goes by its material's integrity
/// ([`charge_sphere`], production/piano-armi.md C2); the voxels it removes are added to `gone`. A round's
/// ([`explode`]), a mine's or a bomb's, the Horde's and the heavy weapons' (theirs from the crater they dig in the
/// ground, [`crate::world::damage::kg_for_ground_r`], until their steps give them a charge of their own).
pub fn blast_crater(map: &mut VoxelMap, dmg_cfg: &DamageCfg, at: Vec3, kg: f32, gone: &mut Vec<(IVec3, u8)>) -> BlastOut {
    let vm = map.voxel_m;
    charge_sphere(&mut map.world, &map.props, dmg_cfg, at / vm, kg, vm, gone)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        config::GameConfig,
        world::{
            brickmap::VoxelWorld,
            damage::DamageProps,
            materials::{GroundIds, MaterialTable},
        },
    };

    /// A map 64 m square of flat dirt 4 m deep, with a ridge of rock 6 m high across z = 40..42.
    fn map(cfg: &GameConfig) -> VoxelMap {
        let materials = MaterialTable::new(&cfg.material).unwrap();
        let ids = GroundIds::resolve(&materials).unwrap();
        let vm = cfg.world.voxel_m;
        let n = (64.0 / vm) as i32;
        let mut world = VoxelWorld::new([n as usize, 64, n as usize], 20_000).unwrap();
        for z in 0..n {
            for x in 0..n {
                let ridge = (40.0..42.0).contains(&(z as f32 * vm));
                let top = if ridge { (6.0 / vm) as i32 } else { (4.0 / vm) as i32 };
                for y in 0..top {
                    world.set(x, y, z, if ridge { ids.rock } else { ids.dirt }, 0).unwrap();
                }
            }
        }
        world.commit(0);
        world.flush_skip();
        world.take_changed();
        let props = DamageProps::new(&materials);
        VoxelMap { world, voxel_m: vm, materials, ids, props, zones: Vec::new(), missing: Vec::new(), seed: 0, gen_ms: 0.0 }
    }

    fn setup() -> (GameConfig, VoxelMap, Tank) {
        let cfg = GameConfig::load(concat!(env!("CARGO_MANIFEST_DIR"), "/config/game.toml").as_ref()).unwrap();
        let m = map(&cfg);
        let t = Tank::new(&cfg.tank, &m, Vec2::new(32.0, 20.0), 0.0);
        (cfg, m, t)
    }

    #[test]
    fn the_line_is_clear_over_flat_ground_and_red_past_a_ridge() {
        let (cfg, m, mut t) = setup();
        t.aligned = true;
        let near = line_of_fire(&cfg.gun, &m, &t, Vec3::new(32.0, 4.0, 35.0));
        assert_eq!(near.obstructed(), None, "flat ground: clear (the landing itself is no obstacle)");
        assert_eq!(near.pts.len(), cfg.gun.line_points + 1);
        let past = line_of_fire(&cfg.gun, &m, &t, Vec3::new(32.0, 4.0, 55.0));
        let b = past.obstructed().expect("the ridge stands in the way");
        let p = past.pts[b];
        assert!((39.5..42.5).contains(&p.z), "blocked at the ridge: {p:?}");
    }

    #[test]
    fn the_impact_climbs_onto_the_wall_that_stops_the_round() {
        // Arrange: the ridge (a 2 m rock wall at z 40-42) between the tank and a mouse 30 m south of it.
        let (cfg, m, mut t) = setup();
        t.aligned = true;
        let mut gun = Gun::new(&cfg.gun, &cfg.shell, 7);
        let mut s = Sight::default();
        // Act
        gun.sight(&cfg.gun, &m, &t, Some(Vec3::new(32.0, 4.0, 55.0)), 1.0 / 60.0, &mut s);
        // Assert: the surface is the wall's face, facing the tank (js view.js surfaceHit, iteration 141).
        let w = s.surface.expect("a surface");
        assert!((39.5..40.6).contains(&w.c.z), "on the wall's face: {:?}", w.c);
        assert!(w.c.y > 4.0, "up the wall, not on the ground past it: {:?}", w.c);
        assert!(w.n.z < -0.7, "the face looks back at the tank: {:?}", w.n);
        // A mouse on open ground: the surface is the ground at the point, level.
        gun.sight(&cfg.gun, &m, &t, Some(Vec3::new(32.0, 4.0, 32.0)), 1.0 / 60.0, &mut s);
        let g = s.surface.unwrap();
        assert_eq!(g.n, Vec3::Y);
        assert!((g.c.z - 32.0).abs() < 1.0 && (g.c.y - 4.0).abs() < 0.3, "at the point: {:?}", g.c);
    }

    #[test]
    fn an_ellipse_on_a_wall_stands_up_its_long_axis_up_the_wall() {
        // Arrange: a wall facing -z, the round coming straight at it along +z.
        let s = Surface { c: Vec3::new(0.0, 5.0, 0.0), n: Vec3::NEG_Z, u: Vec3::Z };
        // Act
        let (ax, ay) = s.axes();
        let pts: Vec<Vec3> = s.ellipse(2.0, 1.0, 0.0, 8, 0.0, std::f32::consts::TAU).collect();
        // Assert: head-on, the range error lands up the wall; every point lies in the wall's plane.
        assert!(ax.y.abs() > 0.99, "along: {ax:?}");
        assert!(ay.x.abs() > 0.99, "across: {ay:?}");
        assert!(pts.iter().all(|p| p.z.abs() < 1e-5));
        assert!((pts[0].y - 7.0).abs() < 1e-4 || (pts[0].y - 3.0).abs() < 1e-4);
    }

    #[test]
    fn a_lob_is_curved_a_shell_and_a_beam_are_not() {
        // Arrange
        let (cfg, m, mut t) = setup();
        t.aligned = true;
        let to = Vec3::new(32.0, 4.0, 35.0);
        let mut l = LineOfFire::default();
        // Act, assert: the howitzer's lob is curved and rises well over the line; the factory shell and a beam are not.
        path_into(&cfg.gun, &m, &t, muzzle(&cfg.gun, &t), to, Path::Lob { g: 30.0, t: 3.0 }, &mut l);
        assert!(l.curved);
        assert!(l.pts.iter().any(|p| p.y > 20.0), "a high arc");
        path_into(&cfg.gun, &m, &t, muzzle(&cfg.gun, &t), to, Path::Shell, &mut l);
        assert!(!l.curved);
        path_into(&cfg.gun, &m, &t, muzzle(&cfg.gun, &t), to, Path::Straight, &mut l);
        assert!(!l.curved);
        assert_eq!(*l.pts.last().unwrap(), to, "a beam ends on the point under the cross");
        // A gun whose round falls faster than curved_g (the grenade launcher's) is lobbed too.
        let mut gl = cfg.gun.clone();
        gl.shell_gravity = cfg.gun.curved_g_m_s2 * 2.0;
        path_into(&gl, &m, &t, muzzle(&gl, &t), to, Path::Shell, &mut l);
        assert!(l.curved);
    }

    #[test]
    fn the_coax_sight_lies_on_the_aim_and_swings_with_the_turret() {
        // Arrange: the player's aim on the ground 12 m ahead, then in the air over it (on a man), the turret laid
        let (cfg, m, mut t) = setup();
        t.aligned = true;
        let g = m.height_at(32.0, 32.0);
        let mut gun = Gun::new(&cfg.gun, &cfg.shell, 7);
        let mut s = Sight::default();
        for y in [0.0, 1.3] {
            let at = Vec3::new(32.0, g + y, 32.0);
            // Act
            gun.sight_path(&cfg.gun, &m, &t, Some(at), 1.0 / 60.0, Path::Shell, Some((at, 150.0)), &mut s);
            // Assert: both rings on the aim itself, level, the coax's line ending there
            let c = s.coax.clone().expect("the coax's sight");
            assert!(c.surface.c.distance(at) < 0.01 && c.surface.n == Vec3::Y, "the coax's ring {:?}, the aim {at:?}", c.surface.c);
            assert!(s.surface.unwrap().c.distance(at) < 0.01, "the cannon's ring {:?}, the aim {at:?}", s.surface.unwrap().c);
            assert!(!c.short && !c.blocked && c.line.pts.last().unwrap().distance(at) < 0.01);
        }
        // the turret turned away: the sights go with it, not with the cursor
        let at = Vec3::new(32.0, g, 32.0);
        (t.turret_yaw, t.aligned) = (0.4, false);
        gun.sight_path(&cfg.gun, &m, &t, Some(at), 1.0 / 60.0, Path::Shell, Some((at, 150.0)), &mut s);
        let c = s.coax.clone().expect("the coax's sight");
        assert!(c.p.x - t.pivot().x > 3.0, "on the turret's line: {:?}", c.p);
        // past the coax's longest flight it says so ("MG fuori portata")
        gun.sight_path(&cfg.gun, &m, &t, Some(at), 1.0 / 60.0, Path::Shell, Some((at, 10.0)), &mut s);
        assert!(s.coax.unwrap().short);
    }

    #[test]
    fn a_turrets_ring_off_the_hulls_middle_and_an_arms_side_leave_the_sight_on_the_aim() {
        // Arrange: the ring 1.2 m behind the hull's middle, the hull across the line of fire, the gun on an arm 1.5 m
        // to the side
        let (cfg, m, mut t) = setup();
        (t.turret_at, t.heading) = (Vec2::new(0.0, -1.2), 1.3);
        let at = Vec3::new(34.0, m.height_at(34.0, 35.0), 35.0);
        let pv = t.pivot();
        (t.turret_yaw, t.aligned) = ((at.x - pv.x).atan2(at.z - pv.y), true);
        let mut arm = t.clone();
        arm.turret_at += Vec2::new(1.5, 0.0);
        let mut gun = Gun::new(&cfg.gun, &cfg.shell, 7);
        let mut s = Sight::default();
        for from in [&t, &arm] {
            // Act
            gun.sight_from(&cfg.gun, &m, &t, from, Some(at), 1.0 / 60.0, Path::Shell, None, None, &mut s);
            // Assert: before 2026-12-28 the point was a metre and more to the side
            assert!(s.aim.unwrap().p.distance(at) < 0.01, "{:?} for {at:?}", s.aim.unwrap().p);
            assert!((s.line.pts[0] - muzzle(&cfg.gun, from)).length() < 1e-3, "the line from its own muzzle");
        }
    }

    /// A thin wall between two points of the drawn line stops the round, and the ring marks it, wherever it stands (found in
    /// play 2026-12-28: the line was looked at only on its 33 points, a metre and a half apart, and the ring lay metres
    /// past the wall that had stopped the shell).
    #[test]
    fn the_ring_marks_a_thin_wall_wherever_it_stands_on_the_line() {
        for k in 0..12 {
            let (cfg, mut m, mut t) = setup();
            t.aligned = true;
            let (vm, rock) = (m.voxel_m, m.ids.rock);
            let z = 27.0 + k as f32 * vm;
            for x in 0..(8.0 / vm) as i32 {
                for y in 0..(3.0 / vm) as i32 {
                    m.world.set((28.0 / vm) as i32 + x, (4.0 / vm) as i32 + y, (z / vm) as i32, rock, 0).unwrap();
                }
            }
            m.world.commit(0);
            m.world.flush_skip();
            let mut gun = Gun::new(&cfg.gun, &cfg.shell, 7);
            let mut s = Sight::default();
            // the mouse 18 m past the tank, on the flat, before the ridge
            gun.sight(&cfg.gun, &m, &t, Some(Vec3::new(32.0, 4.0, 38.0)), 1.0 / 60.0, &mut s);
            let ring = s.surface.unwrap().c;
            assert!(s.line.obstructed().is_some() && (ring.z - z).abs() < 0.3, "a wall at z {z}: the ring at {ring:?}");
        }
    }

    /// A trunk on the line stops the round, and the ring marks it as it marks a wall (the director, 2026-12-28: «il
    /// cerchio della coassiale segna l'albero che la ferma, come fa con un muro»): for the cannon and the coax the ring
    /// lies where the round really stops, on every bearing; a beam passes the trees, and so does its ring.
    #[test]
    fn the_ring_marks_the_tree_that_stops_the_round() {
        use crate::systems::{combat::{CoaxHit, coax_dir, player_flight}, infantry::Infantry, trees::{TRUNK_M, Tree, Trees}};
        let (cfg, m, mut t) = setup();
        let mut inf = Infantry::spawn(&m, &cfg.infantry, &cfg.role, &cfg.pathing, Vec2::new(32.0, 8.0), 0.0).expect("a squad");
        inf.squads.clear();
        let mut trees = Trees::default();
        for cell in [[32, 30], [38, 28], [25, 31]] {
            let at = Vec2::new(cell[0] as f32 + 0.5, cell[1] as f32 + 0.5);
            trees.standing.insert(cell, Tree { ground: m.height_at(at.x, at.y), hits: 0, stamp: None });
            inf.nav.stamp(at, Vec2::splat(0.9), 0.0, TRUNK_M, 2);
        }
        let mut gun = Gun::new(&cfg.gun, &cfg.shell, 7);
        gun.spread = 0.0;
        let mut s = Sight::default();
        let (mut stopped, mut clear) = ([0; 2], [0; 2]);
        for deg in -50..=50 {
            // the cross on the ground 17 m off, past the trees (they stand 8 to 12 m off)
            let pv = t.pivot();
            t.turret_yaw = (deg as f32).to_radians();
            t.aligned = true;
            let g = pv + Vec2::new(t.turret_yaw.sin(), t.turret_yaw.cos()) * 17.0;
            let at = Vec3::new(g.x, m.height_at(g.x, g.y), g.y);
            // a line that only cuts a trunk's corner is met or missed by the round's own steps: left out
            let cut = |a: Vec3| (0..1000).filter(|i| trees.stands(a.lerp(at, *i as f32 / 1000.0))).count() as f32 / 1000.0 * a.distance(at);
            if [muzzle(&cfg.gun, &t), coax_muzzle(&cfg.gun, &t)].iter().any(|a| (0.001..0.4).contains(&cut(*a))) {
                continue;
            }
            let mut sight = |path, shell, s: &mut Sight| gun.sight_from(&cfg.gun, &m, &t, &t, Some(at), 1.0 / 60.0, path, Some((at, cfg.combat.coax_max_m)), Some(Trunks { trees: &trees, shell }), s);
            // a beam: no tree stops it
            sight(Path::Straight, false, &mut s);
            assert!(s.line.obstructed().is_none() && s.surface.unwrap().c.distance(at) < 0.01, "{deg} deg, a beam: {:?}", s.surface);
            sight(Path::Shell, true, &mut s);
            // the shell, as crate::systems::fly_shells flies it
            (gun.reload, gun.spread) = (0.0, 0.0);
            let mut shell = gun.try_fire(&cfg.gun, &m, &t, &s.aim.unwrap()).expect("loaded");
            let end = (0..600).find_map(|_| if let Flight::Hit(p) = shell.fly_past(&cfg.gun, &m, |p| trees.stands(p), 1.0 / 60.0) { Some(p) } else { None }).expect("it lands");
            let ring = s.surface.unwrap();
            let on_tree = end.distance(at) > 2.0;
            assert_eq!(s.line.obstructed().is_some(), on_tree, "{deg} deg: the shell stops at {end:?}, aimed at {at:?}");
            assert!(ring.c.distance(end) < if on_tree { 0.6 } else { 1.0 }, "{deg} deg: the cannon's ring {:?}, the shell stops at {end:?}", ring.c);
            if on_tree {
                assert!(ring.n.y.abs() < 0.01 && ring.n.dot(ring.u) < -0.9, "on the trunk's side, facing the gun: {ring:?}");
            }
            if on_tree { stopped[0] += 1 } else { clear[0] += 1 }
            // the coax's rounds, as the battle flies them
            let c = s.coax.clone().expect("the coax's sight");
            let from = coax_muzzle(&cfg.gun, &t);
            let dir = coax_dir(from, t.pivot(), at, t.turret_yaw, 0.0, (0.5, 0.5, 0.5, 0.5));
            let CoaxHit::Wall(end) = player_flight(&cfg.combat, &cfg.infantry, &inf, &[], &[], Some(at), from, dir) else { panic!("{deg} deg: the round meets nothing") };
            let on_tree = end.distance(at) > 2.0;
            assert_eq!(c.blocked, on_tree, "{deg} deg: the coax's round stops at {end:?}, aimed at {at:?}");
            assert!(c.surface.c.distance(end) < if on_tree { 0.6 } else { 1.0 }, "{deg} deg: the coax's ring {:?}, the round stops at {end:?}", c.surface.c);
            if on_tree { stopped[1] += 1 } else { clear[1] += 1 }
        }
        assert!(stopped.iter().chain(&clear).all(|&n| n > 10), "trees met {stopped:?} times, open field {clear:?}");
    }

    #[test]
    fn a_click_on_a_rounds_box_loads_that_kind_and_never_a_spent_one() {
        let (cfg, _, _) = setup();
        let mut gun = Gun::new(&cfg.gun, &cfg.shell, 7);
        gun.reload = 0.0;
        let other = (0..gun.ammo.len()).find(|&i| i != gun.loaded && gun.ammo[i] > 0).unwrap();
        gun.pick(&cfg.gun, other);
        assert_eq!(gun.loaded, other);
        assert!(gun.reload >= cfg.gun.cycle_reload_s);
        let first = gun.loaded;
        gun.ammo[0] = 0;
        gun.pick(&cfg.gun, 0);
        assert_eq!(gun.loaded, if first == 0 { 0 } else { first });
        gun.pick(&cfg.gun, 99);
        assert_eq!(gun.loaded, first);
    }

    #[test]
    fn the_aim_point_follows_the_turret_and_stops_at_the_range() {
        let (cfg, m, t) = setup();
        let mut gun = Gun::new(&cfg.gun, &cfg.shell, 7);
        // The mouse far to the east; the turret still faces south: the point is south, at the range.
        let mut s = Sight::default();
        gun.sight(&cfg.gun, &m, &t, Some(Vec3::new(32.0 + 500.0, 4.0, 20.0)), 1.0 / 60.0, &mut s);
        let a = s.aim.unwrap();
        assert!(a.out_of_range);
        assert!((a.dist - cfg.gun.range_m).abs() < 1e-4);
        assert!((a.p.x - 32.0).abs() < 1e-3 && a.p.z > 20.0);
    }

    #[test]
    fn a_shell_flies_its_arc_and_lands_where_it_was_aimed() {
        let (cfg, m, mut t) = setup();
        t.aligned = true;
        let mut gun = Gun::new(&cfg.gun, &cfg.shell, 7);
        gun.spread = 0.0;
        let aim = AimPoint { p: Vec3::new(32.0, 4.0, 36.0), dist: 16.0, out_of_range: false };
        let mut s = gun.try_fire(&cfg.gun, &m, &t, &aim).expect("loaded");
        assert_eq!(gun.reload, cfg.gun.reload_s);
        let mut hit = None;
        for _ in 0..600 {
            if let Flight::Hit(p) = s.fly(&cfg.gun, &m, 1.0 / 60.0) {
                hit = Some(p);
                break;
            }
        }
        let p = hit.expect("it lands");
        assert!(p.distance(aim.p) < 0.5, "landed at {p:?}");
    }

    #[test]
    fn a_shell_aimed_at_a_point_in_the_air_flies_on_past_it_till_it_meets_the_ground() {
        // the director's test 2026-12-10: past the aim the shell braked and dropped (B1)
        let (cfg, m, mut t) = setup();
        t.aligned = true;
        let mut gun = Gun::new(&cfg.gun, &cfg.shell, 7);
        gun.spread = 0.0;
        // the chest of a man 14 m ahead, nobody there
        let aim = AimPoint { p: Vec3::new(32.0, 5.0, 34.0), dist: 14.0, out_of_range: false };
        let mut s = gun.try_fire(&cfg.gun, &m, &t, &aim).expect("loaded");
        let mut hit = None;
        for _ in 0..600 {
            match s.fly(&cfg.gun, &m, 1.0 / 60.0) {
                Flight::Hit(p) => {
                    hit = Some(p);
                    break;
                }
                Flight::Gone => break,
                Flight::Flying => {}
            }
        }
        // it meets the rock ridge at z = 40, 6 m on: braked, it fell within 1.5 m of the aim
        let p = hit.expect("it meets the ridge");
        assert!(p.z > 39.0, "it stopped at {p:?}, short of the ridge");
    }

    #[test]
    fn a_shell_stops_on_the_body_of_a_man_in_its_way() {
        use crate::systems::infantry::{Infantry, Side, Soldier, Squad};
        let (cfg, m, mut t) = setup();
        t.aligned = true;
        let mut inf = Infantry::spawn(&m, &cfg.infantry, &cfg.role, &cfg.pathing, Vec2::new(32.0, 8.0), 0.0).expect("a squad");
        inf.squads.clear();
        inf.squads.push(Squad::new(Side::Raider, vec![Soldier::new(0, Vec2::new(32.0, 34.0), 4.0, 0.0, 100.0)]));
        let mut gun = Gun::new(&cfg.gun, &cfg.shell, 7);
        gun.spread = 0.0;
        let aim = AimPoint { p: Vec3::new(32.0, 5.0, 34.0), dist: 14.0, out_of_range: false };
        let mut s = gun.try_fire(&cfg.gun, &m, &t, &aim).expect("loaded");
        let mut hit = None;
        for _ in 0..600 {
            if let Flight::Hit(p) = s.fly_past(&cfg.gun, &m, |p| inf.struck_by_ours(p, &cfg.infantry).is_some(), 1.0 / 60.0) {
                hit = Some(p);
                break;
            }
        }
        let p = hit.expect("it meets him");
        assert!(p.xz().distance(Vec2::new(32.0, 34.0)) < 0.9, "it stopped at {p:?}, not on him");
        assert!(inf.struck_by_ours(p + s.vel.normalize_or_zero() * cfg.infantry.body_r_m, &cfg.infantry).is_some(), "the man is found where it stopped");
    }

    #[test]
    fn the_spread_opens_on_the_move_and_closes_when_still() {
        let (cfg, _, mut t) = setup();
        let mut gun = Gun::new(&cfg.gun, &cfg.shell, 7);
        let dt = 1.0 / 60.0;
        for _ in 0..600 {
            gun.tick(&cfg.gun, &cfg.tank, &t, dt);
        }
        let still = gun.spread;
        assert!((still - cfg.gun.spread_min * cfg.gun.spread_k).abs() < 1e-3, "settles at the floor: {still}");
        t.speed = cfg.tank.speed_m_s;
        for _ in 0..120 {
            gun.tick(&cfg.gun, &cfg.tank, &t, dt);
        }
        assert!(gun.spread > still * 3.0, "moving opens it: {}", gun.spread);
    }

    #[test]
    fn a_burst_spends_one_colpo_for_all_its_rounds() {
        // Arrange: a gun that fires bursts of three (the 25 mm, production/piano-armi.md D)
        let (mut cfg, m, mut t) = setup();
        t.aligned = true;
        (cfg.gun.burst, cfg.gun.burst_gap_s) = (3, 0.12);
        cfg.gun.ammo_limited = 1; // the racks counted, as before the director's trial
        let mut gun = Gun::new(&cfg.gun, &cfg.shell, 7);
        let before: u32 = gun.ammo.iter().sum();
        let aim = AimPoint { p: Vec3::new(32.0, 4.0, 36.0), dist: 16.0, out_of_range: false };
        // Act: the pull and the two rounds that follow on their own
        let mut rounds = 0;
        for _ in 0..3 {
            if gun.try_fire(&cfg.gun, &m, &t, &aim).is_some() {
                rounds += 1;
            }
            gun.reload = 0.0;
        }
        // Assert
        assert_eq!(rounds, 3);
        assert_eq!(gun.ammo.iter().sum::<u32>(), before - 1, "one Colpo for the burst");
        assert_eq!(gun.burst_left, 0);
    }

    #[test]
    fn the_gatling_spins_up_while_held_spends_a_colpo_every_five_rounds_and_stops_when_hot() {
        // Arrange: the sheet's Super Gatling (2 to 10 rounds a second in 2 s, 5 rounds a Colpo, hot after 6 s, 4 s stop)
        let (mut cfg, m, mut t) = setup();
        t.aligned = true;
        cfg.gun.own = GunOwn { per_colpo: 5, spin_lo_hz: 2.0, spin_hi_hz: 10.0, spin_s: 2.0, heat_s: 6.0, heat_lock_s: 4.0, ..Default::default() };
        cfg.gun.ammo_limited = 1; // the racks counted, as before the director's trial
        let mut gun = Gun::new(&cfg.gun, &cfg.shell, 7);
        let before: u32 = gun.ammo.iter().sum();
        let aim = AimPoint { p: Vec3::new(32.0, 4.0, 36.0), dist: 16.0, out_of_range: false };
        let dt = 1.0 / 60.0;
        // Act: held for the first second, then the second one, counting the rounds of each
        let mut per_s = Vec::new();
        let mut hot_at = None;
        for s in 0..8 {
            let mut n = 0;
            for _ in 0..60 {
                if gun.hold(&cfg.gun, true, dt) && hot_at.is_none() {
                    hot_at = Some(s);
                }
                gun.tick(&cfg.gun, &cfg.tank, &t, dt);
                if gun.try_fire(&cfg.gun, &m, &t, &aim).is_some() {
                    n += 1;
                }
            }
            per_s.push(n);
        }
        // Assert: it speeds up, spends a Colpo for 5 rounds, overheats in its sixth second and fires nothing then
        assert!(per_s[0] < per_s[2] && per_s[2] == 10, "rounds a second {per_s:?}");
        let rounds: u32 = per_s.iter().sum();
        assert_eq!(before - gun.ammo.iter().sum::<u32>(), rounds.div_ceil(5), "a Colpo every 5 rounds: {rounds}");
        assert_eq!(hot_at, Some(5), "hot after 6 s held");
        assert_eq!(per_s[6], 0, "stopped while hot: {per_s:?}");
    }

    #[test]
    fn a_drum_fires_six_quick_then_reloads_long_and_two_barrels_fire_in_turn() {
        // Arrange: the sheet's drum (6 at 0.5 s, 15 s) and twin barrel (0.22 m either side)
        let (mut cfg, m, mut t) = setup();
        t.aligned = true;
        cfg.gun.reload_s = 15.0;
        cfg.gun.own = GunOwn { mag: 6, mag_gap_s: 0.5, twin_m: 0.22, ..Default::default() };
        let mut gun = Gun::new(&cfg.gun, &cfg.shell, 7);
        let aim = AimPoint { p: Vec3::new(32.0, 4.0, 36.0), dist: 16.0, out_of_range: false };
        // Act: seven pulls, each as soon as it is loaded
        let mut gaps = Vec::new();
        let mut xs = Vec::new();
        for _ in 0..7 {
            let s = gun.try_fire(&cfg.gun, &m, &t, &aim).expect("loaded");
            gaps.push(gun.reload);
            xs.push(s.pos.x);
            gun.reload = 0.0;
        }
        // Assert
        assert_eq!(gaps[..6], [0.5, 0.5, 0.5, 0.5, 0.5, 15.0], "{gaps:?}");
        assert_eq!(gun.mag_left, 5, "the seventh opens a full drum");
        assert!((xs[0] - xs[1]).abs() > 0.4 && (xs[0] - xs[2]).abs() < 1e-3, "barrels in turn: {xs:?}");
    }

    #[test]
    fn the_120s_recoil_keeps_the_aim_open_a_second() {
        // Arrange: a gun whose shot opens the aim for 1 s, four times the usual
        let (mut cfg, m, mut t) = setup();
        t.aligned = true;
        cfg.gun.own = GunOwn { open_s: 1.0, open_k: 4.0, ..Default::default() };
        let mut gun = Gun::new(&cfg.gun, &cfg.shell, 7);
        let dt = 1.0 / 60.0;
        for _ in 0..600 {
            gun.tick(&cfg.gun, &cfg.tank, &t, dt);
        }
        let still = gun.spread;
        let aim = AimPoint { p: Vec3::new(32.0, 4.0, 36.0), dist: 16.0, out_of_range: false };
        // Act
        gun.try_fire(&cfg.gun, &m, &t, &aim).expect("loaded");
        let open = gun.spread;
        for _ in 0..50 {
            gun.tick(&cfg.gun, &cfg.tank, &t, dt);
        }
        let at_08 = gun.spread;
        for _ in 0..120 {
            gun.tick(&cfg.gun, &cfg.tank, &t, dt);
        }
        // Assert
        assert!((open - still - 4.0 * cfg.gun.spread_fire * cfg.gun.spread_k).abs() < 1e-4);
        assert_eq!(at_08, open, "still open 0.8 s after");
        assert!(gun.spread < open * 0.7, "closing after the second: {} of {open}", gun.spread);
    }

    #[test]
    fn with_no_round_limit_the_gun_fires_on_its_reload_and_never_runs_dry() {
        // Arrange: the data's switch as shipped (the director's trial, 2026-12-20: off), a gun with 30 rounds
        let (cfg, m, mut t) = setup();
        t.aligned = true;
        assert!(!cfg.gun.counted(), "rules.tank_weapons.ammo_limited ships at 0");
        let mut gun = Gun::new(&cfg.gun, &cfg.shell, 7);
        let racks = gun.ammo.clone();
        let aim = AimPoint { p: Vec3::new(32.0, 4.0, 36.0), dist: 16.0, out_of_range: false };
        // Act: three racks' worth of pulls, each after the reload
        let mut shots = 0;
        for _ in 0..cfg.gun.ammo * 3 {
            if gun.try_fire(&cfg.gun, &m, &t, &aim).is_some() {
                shots += 1;
            }
            assert!(gun.reload > 0.0, "every round waits for the reload");
            gun.reload = 0.0;
        }
        // Assert: every pull fired, the racks as full as at the start
        assert_eq!(shots, cfg.gun.ammo * 3);
        assert_eq!(gun.ammo, racks);
    }

    #[test]
    fn tab_and_empty_racks_change_the_round() {
        let (cfg, m, t) = setup();
        let mut gun = Gun::new(&cfg.gun, &cfg.shell, 7);
        gun.cycle(&cfg.gun);
        assert_eq!(gun.loaded, 1);
        assert!(gun.reload >= cfg.gun.cycle_reload_s);
        gun.reload = 0.0;
        gun.ammo[1] = 0;
        let aim = AimPoint { p: Vec3::new(32.0, 4.0, 36.0), dist: 16.0, out_of_range: false };
        assert!(gun.try_fire(&cfg.gun, &m, &t, &aim).is_none());
        assert_eq!(gun.loaded, 0, "the crew loads the kind that is left");
        gun.ammo = vec![0, 0];
        gun.reload = 0.0;
        assert!(gun.try_fire(&cfg.gun, &m, &t, &aim).is_none());
        assert_eq!(gun.reload, cfg.gun.dry_reload_s);
    }

    #[test]
    fn he_digs_a_crater_and_ap_a_deep_narrow_hole() {
        let (cfg, mut m, _) = setup();
        // the HE (round.he: fill 0.15), out of the rack since the four Colpi (piano-armi.md C)
        let ap = cfg.shell.iter().find(|s| s.pierce).unwrap();
        let he = &ShellDef { fill: 0.15, frag: 0.0, pierce: false, dtype: "he".into(), ..ap.clone() };
        let at = Vec3::new(20.0, 4.0, 20.0);
        let down = Vec3::new(0.0, -1.0, 0.5);
        let a = explode(&mut m, &cfg.damage, &cfg.gun, he, at, down, 20.0, &mut Vec::new());
        let b = explode(&mut m, &cfg.damage, &cfg.gun, ap, at + Vec3::X * 20.0, down, 20.0, &mut Vec::new());
        assert!(a.gone > b.gone, "HE {} voxels, AP {}", a.gone, b.gone);
        m.world.commit(1);
        let depth = |x: f32| 4.0 - m.height_at(x, 20.0);
        assert!(depth(20.0) > 1.0, "the HE crater is over a metre deep: {}", depth(20.0));
        assert!(b.gone > 0);
    }

    #[test]
    fn a_mine_digs_its_crater_as_a_round_of_its_charge_does() {
        // Arrange: two copies of the flat map, the blast 0.3 m over the ground as a mine's (js intel.js).
        let (cfg, mut round, _) = setup();
        let (_, mut mine, _) = setup();
        let he = cfg.shell.iter().find(|s| !s.pierce).unwrap();
        let at = Vec3::new(20.0, 4.3, 20.0);
        let kg = he.kg(cfg.gun.calibre_mm, cfg.damage.charge_shell_k);
        let (mut by_round, mut by_mine) = (Vec::new(), Vec::new());
        // Act
        explode(&mut round, &cfg.damage, &cfg.gun, he, at, Vec3::NEG_Y, 20.0, &mut by_round);
        let out = blast_crater(&mut mine, &cfg.damage, at, kg, &mut by_mine);
        // Assert: the same voxels go, and none beyond the crater's reach.
        assert!(out.gone > 0, "a crater");
        assert_eq!(by_round, by_mine, "a round's crater and a mine's of its charge are one");
        let reach = hole_r_m(&cfg.damage, kg, cfg.damage.charge_hp_floor) + cfg.world.voxel_m * 2.0;
        let far = by_mine.iter().map(|(v, _)| (v.as_vec3() + 0.5) * cfg.world.voxel_m).map(|p| p.distance(at)).fold(0.0, f32::max);
        assert!(far <= reach, "the farthest voxel gone {far:.2} m, the reach {reach:.2} m");
    }
}
