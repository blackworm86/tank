//! The tank's cannon: the aim point the turret brings the gun to, the line of fire that turns red past an obstacle, the
//! spread that opens with motion and closes while still, the shot with its scatter, the shell's ballistic flight and
//! what its blast does to the voxels. The rules of js/systems/tank.js (`updateTank`, `lineOfFire`, `fireCannon`,
//! `launch`) and js/systems/combat.js (the shells' flight) @2d9cd4d; the numbers are `[gun]` of config/game.toml.
//!
//! The blast uses the voxel damage of the spike's S3 ([`crate::world::damage`]): an HE round digs a sphere of the
//! gun's blast times the round's `ground_k`; an AP round tunnels with the gun's penetration, which falls with range.
//! Rounds hurt no unit yet: units come with the infantry and the enemies (P4, P5).

use bevy::prelude::*;
use serde::Deserialize;

use super::tank::{Tank, TankCfg, turn_toward};
use crate::{
    content::shells::{ShellDef, rack},
    world::{
        VoxelMap,
        damage::{ApRound, BlastOut, DamageCfg, ap_tunnel, he_sphere, strength},
        noise::LandRng,
    },
};

/// `[gun]` of config/game.toml: the 75 mm gun of the light tank.
#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct GunCfg {
    /// Seconds between rounds.
    pub reload_s: f32,
    /// Damage of a round; the blast's radius, metres; penetration of an AP round, mm.
    pub damage: f32,
    pub blast_m: f32,
    pub pen_mm: f32,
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
    /// The shell: speed (m/s) and gravity (m/s²) of its arc; a flight step of at most `substep_m`; it lives the
    /// flight's time plus `life_extra_s`.
    pub shell_speed: f32,
    pub shell_gravity: f32,
    pub substep_m: f32,
    pub life_extra_s: f32,
    /// Past the aim point by `overfly_m`, a shell keeps `overfly_keep` of its speed across and falls at least
    /// `overfly_fall_m_s`: it lands inside its circle.
    pub overfly_m: f32,
    pub overfly_keep: f32,
    pub overfly_fall_m_s: f32,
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
}

impl LineOfFire {
    /// The first point where something stands in the way. A block at the last point is the round landing where it
    /// was aimed, not an obstacle (js/view.js @2d9cd4d).
    pub fn obstructed(&self) -> Option<usize> {
        self.block.filter(|&b| b + 1 < self.pts.len())
    }
}

/// What the gunner sees: the aim point and the line of fire.
#[derive(Component, Clone, Debug, Default, PartialEq)]
pub struct Sight {
    pub aim: Option<AimPoint>,
    pub line: LineOfFire,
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
    /// Horizontal distance after which it overflies and drops.
    pub end_d: f32,
    pub overflown: bool,
    /// Seconds it has left.
    pub life: f32,
    /// The kind of round (`[[shell]]` index).
    pub kind: usize,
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
    Vec3::new(tank.pos.x + tank.turret_yaw.sin() * off, tank.vy + cfg.muzzle_y_m, tank.pos.y + tank.turret_yaw.cos() * off)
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
    let m = muzzle(cfg, tank);
    let (v, t_all) = launch_velocity(cfg, m, to);
    let n = cfg.line_points.max(2);
    let g = cfg.shell_gravity;
    out.pts.clear();
    out.block = None;
    for k in 0..=n {
        let f = k as f32 / n as f32;
        let t = t_all * f;
        let p = Vec3::new(m.x + (to.x - m.x) * f, m.y + v.y * t - 0.5 * g * t * t, m.z + (to.z - m.z) * f);
        out.pts.push(p);
        let clear = (p.xz() - tank.pos).length() > cfg.line_clear_m;
        if out.block.is_none() && k > 0 && k < n && clear && blocks_line(map, p) {
            out.block = Some(k);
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
            rng: LandRng::new(seed),
        }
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
        } else {
            self.spread += (want - self.spread) * (1.0 - (-dt / cfg.aim_time_s).exp());
        }
        self.reload = (self.reload - dt).max(0.0);
        self.recoil = (self.recoil - cfg.recoil_return * dt).max(0.0);
    }

    /// The aim point and the line of fire for a mouse on the ground at `mouse` (metres), written into `out`; the drawn
    /// gun's elevation follows the line. No aim without a mouse point.
    pub fn sight(&mut self, cfg: &GunCfg, map: &VoxelMap, tank: &Tank, mouse: Option<Vec3>, dt: f32, out: &mut Sight) {
        let Some(m) = mouse else {
            out.aim = None;
            return;
        };
        let raw = (m.xz() - tank.pos).length();
        let d = raw.clamp(cfg.min_range_m, cfg.range_m);
        let (ax, az) = (tank.pos.x + tank.turret_yaw.sin() * d, tank.pos.y + tank.turret_yaw.cos() * d);
        let ay = if tank.aligned && (raw - d).abs() < 0.5 { m.y } else { map.height_at(ax, az) };
        let out_of_range = raw > cfg.range_m + 0.5 || raw < cfg.min_range_m - 0.5;
        let aim = AimPoint { p: Vec3::new(ax, ay, az), dist: d, out_of_range };
        line_of_fire_into(cfg, map, tank, aim.p, &mut out.line);
        let (a, b) = (out.line.pts[0], out.line.pts[1]);
        let el = (b.y - a.y).atan2((b - a).xz().length());
        self.elev = turn_toward(self.elev, el, cfg.elev_deg_s.to_radians() * dt);
        out.aim = Some(aim);
    }

    /// Tab: the next kind of round that has any left; the crew needs `cycle_reload_s` to change it.
    pub fn cycle(&mut self, cfg: &GunCfg) {
        let n = self.ammo.len();
        if let Some(next) = (1..n).map(|i| (self.loaded + i) % n).find(|&i| self.ammo[i] > 0) {
            self.loaded = next;
            self.reload = self.reload.max(cfg.cycle_reload_s);
        }
    }

    /// The trigger: a round toward the aim point, scattered within the spread, when the gun is loaded. An empty kind
    /// makes the crew load another; with every rack dry nothing goes.
    pub fn try_fire(&mut self, cfg: &GunCfg, map: &VoxelMap, tank: &Tank, aim: &AimPoint) -> Option<Shell> {
        if self.reload > 0.0 {
            return None;
        }
        if self.ammo[self.loaded] == 0 {
            match (0..self.ammo.len()).find(|&i| self.ammo[i] > 0) {
                Some(i) => {
                    self.loaded = i;
                    self.reload = cfg.switch_reload_s;
                }
                None => self.reload = cfg.dry_reload_s,
            }
            return None;
        }
        self.ammo[self.loaded] -= 1;
        // The scatter: a uniform disc stretched into an ellipse along the shot, with the circle's area.
        let r = self.spread * aim.dist;
        let ang = self.rng.next_f64() as f32 * std::f32::consts::TAU;
        let rr = (self.rng.next_f64() as f32).sqrt();
        let k = cfg.spread_long.sqrt();
        let (al, ac) = (ang.cos() * rr * r * k, ang.sin() * rr * r / k);
        let (sy, cy) = tank.turret_yaw.sin_cos();
        let (tx, tz) = (aim.p.x + sy * al + cy * ac, aim.p.z + cy * al - sy * ac);
        let ty = if tank.aligned { aim.p.y } else { map.height_at(tx, tz) };
        let from = muzzle(cfg, tank);
        let to = Vec3::new(tx, ty, tz);
        let (vel, t) = launch_velocity(cfg, from, to);
        self.reload = cfg.reload_s;
        self.recoil = cfg.recoil_kick;
        self.spread += cfg.spread_fire * cfg.spread_k;
        self.shots += 1;
        Some(Shell {
            pos: from,
            vel,
            origin: from.xz(),
            end_d: (to - from).xz().length() + cfg.overfly_m,
            overflown: false,
            life: t + cfg.life_extra_s,
            kind: self.loaded,
        })
    }
}

impl Shell {
    /// One step of flight in substeps of at most `substep_m`: gravity, the overfly drop, and the first solid voxel
    /// or water met (the hit is half a substep back, outside it).
    pub fn fly(&mut self, cfg: &GunCfg, map: &VoxelMap, dt: f32) -> Flight {
        let n = (self.vel.length() * dt / cfg.substep_m).ceil().max(1.0);
        let h = dt / n;
        let side = map.side_m();
        for _ in 0..n as u32 {
            self.vel.y -= cfg.shell_gravity * h;
            self.pos += self.vel * h;
            if !self.overflown && (self.pos.xz() - self.origin).length() > self.end_d {
                self.overflown = true;
                self.vel.x *= cfg.overfly_keep;
                self.vel.z *= cfg.overfly_keep;
                self.vel.y = self.vel.y.min(-cfg.overfly_fall_m_s);
            }
            let p = self.pos;
            if p.x < 0.0 || p.z < 0.0 || p.x > side || p.z > side || p.y < 0.0 {
                return Flight::Gone;
            }
            if stops_shell(map, p) {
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
    let k = strength(dmg_cfg, gun.damage * def.bld_k);
    let rad = gun.blast_m * def.ground_k / vm;
    let c = at / vm;
    if def.pierce {
        let pen = gun.pen_mm * (1.0 - range / gun.ap_falloff_m).max(gun.ap_falloff_min);
        let u = dir.normalize_or_zero();
        // From a voxel before the hit, so the voxel it entered is the first it crosses.
        let round = ApRound { pen_mm: pen, rad, k };
        ap_tunnel(&mut map.world, &map.props, dmg_cfg, c - u, u, round, vm, gone).hit
    } else {
        blast_crater(map, dmg_cfg, at, gun.blast_m * def.ground_k, gun.damage * def.bld_k, gone)
    }
}

/// The crater of a blast at `at` (metres): `ground_r_m` metres round on the ground, dug with the strength of `damage`,
/// as an HE round digs its own; the voxels it removes are added to `gone`. A round's ([`explode`]) and a mine's or a
/// bomb's on the road (js/systems/intel.js: `explode` with its `groundR`).
pub fn blast_crater(map: &mut VoxelMap, dmg_cfg: &DamageCfg, at: Vec3, ground_r_m: f32, damage: f32, gone: &mut Vec<(IVec3, u8)>) -> BlastOut {
    let vm = map.voxel_m;
    let k = strength(dmg_cfg, damage);
    he_sphere(&mut map.world, &map.props, dmg_cfg, at / vm, ground_r_m / vm * dmg_cfg.struct_he_r, k, gone)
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
        let he = cfg.shell.iter().find(|s| !s.pierce).unwrap();
        let ap = cfg.shell.iter().find(|s| s.pierce).unwrap();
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
    fn a_mine_digs_its_crater_as_an_he_round_of_its_radius_and_strength_does() {
        // Arrange: two copies of the flat map, the blast 0.3 m over the ground as a mine's (js intel.js).
        let (cfg, mut round, _) = setup();
        let (_, mut mine, _) = setup();
        let he = cfg.shell.iter().find(|s| !s.pierce).unwrap();
        let at = Vec3::new(20.0, 4.3, 20.0);
        let (r, dmg) = (cfg.gun.blast_m * he.ground_k, cfg.gun.damage * he.bld_k);
        let (mut by_round, mut by_mine) = (Vec::new(), Vec::new());
        // Act
        explode(&mut round, &cfg.damage, &cfg.gun, he, at, Vec3::NEG_Y, 20.0, &mut by_round);
        let out = blast_crater(&mut mine, &cfg.damage, at, r, dmg, &mut by_mine);
        // Assert: the same voxels go, and none beyond the crater's reach.
        assert!(out.gone > 0, "a crater");
        assert_eq!(by_round, by_mine, "a round's crater and a mine's of its radius and strength are one");
        let reach = r * cfg.damage.struct_he_r + cfg.world.voxel_m * 2.0;
        let far = by_mine.iter().map(|(v, _)| (v.as_vec3() + 0.5) * cfg.world.voxel_m).map(|p| p.distance(at)).fold(0.0, f32::max);
        assert!(far <= reach, "the farthest voxel gone {far:.2} m, the reach {reach:.2} m");
    }
}
