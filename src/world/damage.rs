//! Damage to the voxels: the HE blast, the AP round's tunnel, and the ray that finds what a shot meets. Rewritten from
//! the voxel spike's S3 (`damage.rs`, DESIGN.md section 9), which follows js/structs.js `structHurt` @fc9b0d0; the
//! rules did not change up to 2d9cd4d.
//!
//! The strength of a hit is `struct_dmg x damage^struct_dmg_exp` (215 for the 366.7-damage cannon, the JS 110 x10/3). A voxel hurt by an
//! amount adds `255 x amount / integrity` to its damage byte; at 255 it goes. Integrity 0 (bedrock, water) never
//! breaks.
//! - HE: every voxel within the radius is hurt by `strength x (1 - d)^2 x a rough-edge factor`, d the distance as a
//!   share of the radius.
//! - AP: half a voxel a step along the flight; each solid voxel crossed spends its material's millimetres and is hurt by
//!   `strength x struct_ap_k x the share of penetration left`, with a small HE rim round it; where the round stops, a
//!   small burst. The path is decided on the intact voxels first, then the damage applied (the spike's correction of
//!   the JS, DESIGN.md section 11, S3.2).
//!
//! Coordinates are voxels here; the callers convert from metres. After a hit the caller commits the world
//! ([`VoxelWorld::commit`]).

use bevy::math::{IVec3, Vec3};
use serde::Deserialize;

use super::{brickmap::VoxelWorld, materials::MaterialTable};

/// `[damage]` of config/game.toml: the rules every hit shares.
#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct DamageCfg {
    /// Strength of a hit: `struct_dmg x damage^struct_dmg_exp`.
    pub struct_dmg: f32,
    pub struct_dmg_exp: f32,
    /// The charge model (production/piano-armi.md step C2): a voxel `d` metres from `W` kg of explosive takes
    /// `charge_a x W / d^3` (never nearer than `charge_core_m`); it goes when that reaches its integrity. The hole in
    /// a material of integrity `hp` is so `cbrt(charge_a x W / hp)` metres round.
    pub charge_a: f32,
    /// See `charge_a`.
    pub charge_core_m: f32,
    /// The weakest integrity a blast still scratches: it reaches no farther than its hole in this.
    pub charge_hp_floor: f32,
    /// The ground's integrity (dirt): the weapons with no charge of their own yet dig the crater of today in it.
    pub charge_ground_hp: f32,
    /// A gun's shell weighs `charge_shell_k x (calibre / 100 mm)^3` kg.
    pub charge_shell_k: f32,
    /// A charge's reach on men: `charge_men_k x cbrt(W) x (1 + frag)` metres.
    pub charge_men_k: f32,
    /// Its blast wave's penetration on a vehicle near it: `charge_pen_k x cbrt(W)` mm.
    pub charge_pen_k: f32,
    /// Rough edge: each voxel's share is multiplied by `edge_min + hash x edge_span`.
    pub edge_min: f32,
    pub edge_span: f32,
    /// AP: strength on each voxel crossed, times the share of penetration left.
    pub struct_ap_k: f32,
    /// AP: the hole's rim is the round's radius times this, never under `ap_rim_min` voxels, at `ap_rim_k` of the
    /// crossing's strength.
    pub struct_ap_hole: f32,
    pub ap_rim_min: f32,
    pub ap_rim_k: f32,
    /// AP: steps of half a voxel before it gives up.
    pub ap_steps: u32,
}

/// What one hit did.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BlastOut {
    /// Solid voxels hurt (damaged or removed).
    pub touched: usize,
    /// Voxels removed.
    pub gone: usize,
    /// Voxels left as they were because the brick store was full.
    pub refused: usize,
}

impl std::ops::AddAssign for BlastOut {
    fn add_assign(&mut self, o: Self) {
        self.touched += o.touched;
        self.gone += o.gone;
        self.refused += o.refused;
    }
}

/// Integrity and armour of every material id, from the table (0 where no material is defined).
#[derive(Clone, Debug)]
pub struct DamageProps {
    hp: [f32; 256],
    armor: [f32; 256],
}

impl DamageProps {
    /// The props of every material in the table.
    pub fn new(mats: &MaterialTable) -> Self {
        let mut p = Self { hp: [0.0; 256], armor: [0.0; 256] };
        for i in 1..=255u8 {
            if let Some(m) = mats.get(i) {
                p.hp[i as usize] = m.hp;
                p.armor[i as usize] = m.armor_mm;
            }
        }
        p
    }

    /// Integrity of material `m`.
    pub fn hp(&self, m: u8) -> f32 {
        self.hp[m as usize]
    }

    /// Millimetres one voxel of material `m` stops.
    pub fn armor_mm(&self, m: u8) -> f32 {
        self.armor[m as usize]
    }
}

/// The strength of a hit with damage `dmg` (structs.js structHurt: I).
///
/// ```
/// use rustline::world::damage::strength;
/// let cfg = rustline::config::GameConfig::load("config/game.toml".as_ref()).unwrap();
/// assert!((strength(&cfg.damage, 366.7) - 215.0).abs() < 0.5, "the cannon of the spike's S3, its damage x10/3");
/// ```
pub fn strength(cfg: &DamageCfg, dmg: f32) -> f32 {
    cfg.struct_dmg * dmg.max(1.0).powf(cfg.struct_dmg_exp)
}

/// A hash of a voxel position in [0, 1), fixed per voxel, so a rough edge stays the same shot after shot.
fn hash01(x: i32, y: i32, z: i32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x8da6_b343) ^ (y as u32).wrapping_mul(0xd816_3841) ^ (z as u32).wrapping_mul(0xcb1a_b31f);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2c1b_3c6d);
    h ^= h >> 12;
    (h & 0xffff) as f32 / 65536.0
}

/// One voxel hurt by `amt` (structs.js cellHurt). A voxel removed is added to `gone` with its material, for the
/// debris it throws.
pub fn hurt(world: &mut VoxelWorld, p: &DamageProps, v: IVec3, amt: f32, gone: &mut Vec<(IVec3, u8)>) -> BlastOut {
    let (m, dmg) = world.get(v.x, v.y, v.z);
    let h = p.hp(m);
    if m == 0 || h <= 0.0 || amt <= 0.0 {
        return BlastOut::default();
    }
    let val = f32::from(dmg) + 255.0 * amt / h;
    let (gone_n, write) = if val >= 255.0 { (1, (0, 0)) } else { (0, (m, val as u8)) };
    if write == (m, dmg) {
        return BlastOut { touched: 1, ..Default::default() };
    }
    match world.set(v.x, v.y, v.z, write.0, write.1) {
        Ok(()) => {
            if gone_n == 1 {
                gone.push((v, m));
            }
            BlastOut { touched: 1, gone: gone_n, refused: 0 }
        }
        Err(_) => BlastOut { refused: 1, ..Default::default() },
    }
}

/// The HE sphere: centre and radius in voxels, strength `k`; the voxels removed are added to `gone`.
#[allow(clippy::too_many_arguments)]
pub fn he_sphere(world: &mut VoxelWorld, p: &DamageProps, cfg: &DamageCfg, c: Vec3, rad: f32, k: f32, gone: &mut Vec<(IVec3, u8)>) -> BlastOut {
    let mut out = BlastOut::default();
    if rad <= 0.0 || k <= 0.0 {
        return out;
    }
    let lo = (c - Vec3::splat(rad)).floor().as_ivec3();
    let hi = (c + Vec3::splat(rad)).floor().as_ivec3();
    for z in lo.z..=hi.z {
        for y in lo.y..=hi.y {
            for x in lo.x..=hi.x {
                let d = (Vec3::new(x as f32 + 0.5, y as f32 + 0.5, z as f32 + 0.5) - c).length() / rad;
                if d >= 1.0 {
                    continue;
                }
                let f = (1.0 - d) * (1.0 - d) * (cfg.edge_min + hash01(x, y, z) * cfg.edge_span);
                out += hurt(world, p, IVec3::new(x, y, z), k * f, gone);
            }
        }
    }
    out
}

/// The radius, metres, of the hole `kg` of explosive blows in a material of integrity `hp` (piano-armi.md C2).
///
/// ```
/// use rustline::world::damage::hole_r_m;
/// let cfg = rustline::config::GameConfig::load("config/game.toml".as_ref()).unwrap();
/// let (dirt, brick) = (hole_r_m(&cfg.damage, 2.6, 6.0), hole_r_m(&cfg.damage, 2.6, 40.0));
/// assert!((dirt - 2.2).abs() < 0.05 && brick < dirt, "the 105's FRAG: {dirt} m in dirt, {brick} m in brick");
/// ```
pub fn hole_r_m(cfg: &DamageCfg, kg: f32, hp: f32) -> f32 {
    (cfg.charge_a * kg.max(0.0) / hp.max(1e-3)).cbrt()
}

/// The charge that digs a crater `r_m` metres round in the ground: what the weapons with no charge of their own yet
/// (the Horde's, the heavy ones, the mines) burst with.
pub fn kg_for_ground_r(cfg: &DamageCfg, r_m: f32) -> f32 {
    r_m.max(0.0).powi(3) * cfg.charge_ground_hp / cfg.charge_a
}

/// The reach, metres, of `kg` of explosive on men, `frag` its fragments (0 none, 1 twice the reach).
pub fn men_reach_m(cfg: &DamageCfg, kg: f32, frag: f32) -> f32 {
    cfg.charge_men_k * kg.max(0.0).cbrt() * (1.0 + frag)
}

/// The penetration, mm, of the blast wave of `kg` on a vehicle near it.
pub fn shock_pen_mm(cfg: &DamageCfg, kg: f32) -> f32 {
    cfg.charge_pen_k * kg.max(0.0).cbrt()
}

/// The blast of `kg` of explosive at `c` (voxels; `vm` the voxel side, metres): each voxel `d` metres away takes
/// `charge_a x kg / d^3` with a rough edge, so it goes where that passes its material's integrity and is only hurt
/// farther out. The voxels removed are added to `gone`.
#[allow(clippy::too_many_arguments)]
pub fn charge_sphere(world: &mut VoxelWorld, p: &DamageProps, cfg: &DamageCfg, c: Vec3, kg: f32, vm: f32, gone: &mut Vec<(IVec3, u8)>) -> BlastOut {
    let mut out = BlastOut::default();
    if kg <= 0.0 {
        return out;
    }
    let rad = hole_r_m(cfg, kg, cfg.charge_hp_floor) / vm;
    let lo = (c - Vec3::splat(rad)).floor().as_ivec3();
    let hi = (c + Vec3::splat(rad)).floor().as_ivec3();
    let a = cfg.charge_a * kg;
    for z in lo.z..=hi.z {
        for y in lo.y..=hi.y {
            for x in lo.x..=hi.x {
                let d = (Vec3::new(x as f32 + 0.5, y as f32 + 0.5, z as f32 + 0.5) - c).length();
                if d >= rad {
                    continue;
                }
                let dm = (d * vm).max(cfg.charge_core_m);
                let f = cfg.edge_min + hash01(x, y, z) * cfg.edge_span;
                out += hurt(world, p, IVec3::new(x, y, z), a / (dm * dm * dm) * f, gone);
            }
        }
    }
    out
}

/// What an AP round did.
#[derive(Clone, Copy, Debug, Default)]
pub struct ApOut {
    /// The voxels hurt.
    pub hit: BlastOut,
    /// Voxels of material it went through (each counts the share of penetration it had left, up to 1).
    pub depth: f32,
    /// Solid voxels it crossed.
    pub crossed: usize,
    /// Penetration left when it gave up (0 when it stopped in the material).
    pub pen_left: f32,
    /// Where it stopped or gave up, in voxels.
    pub end: Vec3,
}

/// The round's numbers for an AP hit, in voxels.
#[derive(Clone, Copy, Debug)]
pub struct ApRound {
    /// Penetration, mm.
    pub pen_mm: f32,
    /// The round's radius, voxels.
    pub rad: f32,
    /// Strength ([`strength`]).
    pub k: f32,
    /// Its charge, kg: the burst where it stops ([`charge_sphere`]).
    pub kg: f32,
}

/// An AP round from `start` along `dir` (voxels); `voxel_m` is the voxel side in metres. The voxels removed are added
/// to `gone`.
#[allow(clippy::too_many_arguments)]
pub fn ap_tunnel(
    world: &mut VoxelWorld,
    p: &DamageProps,
    cfg: &DamageCfg,
    start: Vec3,
    dir: Vec3,
    round: ApRound,
    voxel_m: f32,
    gone: &mut Vec<(IVec3, u8)>,
) -> ApOut {
    let mut out = ApOut::default();
    let u = dir.normalize_or_zero();
    if u == Vec3::ZERO {
        return out;
    }
    // The path, on the intact voxels: (voxel, share of penetration left).
    let mut path: Vec<(IVec3, f32)> = Vec::new();
    let mut pen = round.pen_mm;
    let mut pos = start;
    let mut last = None;
    for s in 0..cfg.ap_steps {
        if pen <= 0.0 {
            break;
        }
        pos += u * 0.5;
        let v = pos.floor().as_ivec3();
        if !world.in_bounds(v.x, v.y, v.z) {
            // Out of the world after its first steps: it left (a round fired from outside still gets in).
            if s > 4 {
                break;
            }
            continue;
        }
        if last == Some(v) {
            continue;
        }
        last = Some(v);
        let m = world.get(v.x, v.y, v.z).0;
        if m == 0 {
            continue;
        }
        let arm = p.armor_mm(m).max(1e-3);
        let left = (pen / arm).min(1.0);
        pen -= arm;
        path.push((v, left));
        out.depth += left;
    }
    out.crossed = path.len();
    out.pen_left = pen.max(0.0);
    out.end = pos;
    let rim = (round.rad * cfg.struct_ap_hole).max(cfg.ap_rim_min);
    for &(v, left) in &path {
        let a = round.k * cfg.struct_ap_k * left;
        out.hit += hurt(world, p, v, a, gone);
        out.hit += he_sphere(world, p, cfg, v.as_vec3() + Vec3::splat(0.5), rim, a * cfg.ap_rim_k, gone);
    }
    out.hit += charge_sphere(world, p, cfg, pos, round.kg, voxel_m, gone);
    out
}

/// The first voxel along a ray for which `stop(material)` holds, within `max_t` voxels: the voxel, and the point where
/// the ray entered it (voxels). A voxel DDA; outside the world is air.
pub fn ray_hit(world: &VoxelWorld, o: Vec3, d: Vec3, max_t: f32, stop: impl Fn(u8) -> bool) -> Option<(IVec3, Vec3)> {
    let d = d.normalize_or_zero();
    if d == Vec3::ZERO {
        return None;
    }
    let mut v = o.floor().as_ivec3();
    let step = d.signum().as_ivec3();
    let inv = Vec3::new(1.0 / d.x, 1.0 / d.y, 1.0 / d.z);
    // Distance to the first boundary on each axis; never along an axis the ray does not move on.
    let first = |i: usize| match d[i] {
        x if x > 0.0 => (v[i] as f32 + 1.0 - o[i]) * inv[i],
        x if x < 0.0 => (v[i] as f32 - o[i]) * inv[i],
        _ => f32::INFINITY,
    };
    let mut tmax = Vec3::new(first(0), first(1), first(2));
    let tdelta = inv.abs();
    let mut t = 0.0;
    while t <= max_t {
        let m = world.get(v.x, v.y, v.z).0;
        if m != 0 && stop(m) {
            return Some((v, o + d * t));
        }
        let a = if tmax.x <= tmax.y && tmax.x <= tmax.z {
            0
        } else if tmax.y <= tmax.z {
            1
        } else {
            2
        };
        t = tmax[a];
        v[a] += step[a];
        tmax[a] += tdelta[a];
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::GameConfig;

    struct Setup {
        dc: DamageCfg,
        p: DamageProps,
        mats: MaterialTable,
        vm: f32,
    }

    fn setup() -> Setup {
        let cfg = GameConfig::load(concat!(env!("CARGO_MANIFEST_DIR"), "/config/game.toml").as_ref()).unwrap();
        let mats = MaterialTable::new(&cfg.material).unwrap();
        Setup { dc: cfg.damage.clone(), p: DamageProps::new(&mats), mats, vm: cfg.world.voxel_m }
    }

    fn block(m: u8) -> VoxelWorld {
        let mut w = VoxelWorld::new([64, 64, 64], 4096).unwrap();
        for z in 0..64 {
            for y in 0..64 {
                for x in 0..64 {
                    w.set(x, y, z, m, 0).unwrap();
                }
            }
        }
        w.commit(0);
        w
    }

    /// Radius of the sphere with the volume of n voxels.
    fn equivalent_radius(n: usize) -> f32 {
        (3.0 * n as f32 / (4.0 * std::f32::consts::PI)).cbrt()
    }

    /// The 105 mm's FRAG (2.6 kg, piano-armi.md C2) bursting inside material `name`: the equivalent radius removed (voxels).
    fn crater(name: &str) -> (f32, BlastOut) {
        let s = setup();
        let mut w = block(s.mats.id_of(name).unwrap());
        let mut gone = Vec::new();
        let out = charge_sphere(&mut w, &s.p, &s.dc, Vec3::splat(32.0), 2.6, s.vm, &mut gone);
        assert_eq!(gone.len(), out.gone, "every voxel removed is listed");
        (equivalent_radius(out.gone), out)
    }

    #[test]
    fn dirt_takes_the_105_frags_crater_of_2_2_metres() {
        // piano-armi.md C2: cbrt(24.6 x 2.6 / 6) = 2.2 m, 8.8 voxels of 25 cm.
        let (r, out) = crater("DIRT");
        assert!((r - 8.8).abs() <= 1.0, "dirt radius {r}");
        assert!(out.touched >= out.gone);
    }

    #[test]
    fn rock_takes_a_smaller_crater() {
        // cbrt(24.6 x 2.6 / 63) = 1.0 m, 4 voxels
        let (r, _) = crater("ROCK");
        assert!((r - 4.0).abs() <= 1.0, "rock radius {r}");
    }

    #[test]
    fn bedrock_and_water_never_break() {
        assert_eq!(crater("BED").1, BlastOut::default());
        assert_eq!(crater("WATER").1, BlastOut::default());
    }

    #[test]
    fn ap_spends_its_millimetres_on_the_voxels_it_crosses() {
        let s = setup();
        let rock = s.mats.id_of("ROCK").unwrap();
        let mut w = VoxelWorld::new([64, 64, 64], 4096).unwrap();
        for z in 10..50 {
            for y in 10..50 {
                for x in 20..30 {
                    w.set(x, y, z, rock, 0).unwrap();
                }
            }
        }
        let round = ApRound { pen_mm: 110.0, rad: 2.1 / s.vm, k: strength(&s.dc, 110.0), kg: 0.06 };
        let o = ap_tunnel(&mut w, &s.p, &s.dc, Vec3::new(10.25, 30.5, 30.5), Vec3::X, round, s.vm, &mut Vec::new());
        let arm = s.p.armor_mm(rock);
        assert!((o.depth - 110.0 / arm).abs() < 1e-3, "depth {} voxels", o.depth);
        assert_eq!(o.pen_left, 0.0, "it stops in the rock");
        assert!(o.hit.gone > 0);
    }

    #[test]
    fn the_ray_stops_where_the_test_says() {
        let s = setup();
        let water = s.mats.id_of("WATER").unwrap();
        let dirt = s.mats.id_of("DIRT").unwrap();
        let mut w = VoxelWorld::new([16, 16, 16], 64).unwrap();
        for z in 0..16 {
            for x in 0..16 {
                for y in 0..4 {
                    w.set(x, y, z, dirt, 0).unwrap();
                }
                w.set(x, 4, z, water, 0).unwrap();
            }
        }
        let down = Vec3::new(0.0, -1.0, 0.0);
        let (v, p) = ray_hit(&w, Vec3::new(5.5, 12.0, 5.5), down, 100.0, |_| true).unwrap();
        assert_eq!(v, IVec3::new(5, 4, 5), "water stops a shell");
        assert!((p.y - 5.0).abs() < 1e-4, "enters through the top face");
        let (v, _) = ray_hit(&w, Vec3::new(5.5, 12.0, 5.5), down, 100.0, |m| m != water).unwrap();
        assert_eq!(v.y, 3, "the line of fire sees through water");
        assert!(ray_hit(&w, Vec3::new(5.5, 12.0, 5.5), Vec3::Y, 100.0, |_| true).is_none());
    }
}
