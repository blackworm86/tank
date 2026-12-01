// PROTOTYPE - NOT FOR PRODUCTION
// S3.1-S3.2, damage to the voxels (DESIGN.md section 9, "Danno"; js/structs.js structHurt, structChip @fc9b0d0).
// The strength of a hit is struct_dmg x damage^struct_dmg_exp (215 for the cannon). A voxel hurt by an amount takes
// that share of its material's integrity into its damage byte; at 255 it goes. Bedrock (integrity 0) never breaks.
// - HE: every voxel within the blast radius (round's radius x struct_he_r) is hurt by strength x (1 - d)^2 x a
//   rough-edge factor (0.85-1.15), d the distance as a share of the radius.
// - AP (S3.2): half a voxel a step along the flight; each solid voxel crossed is hurt by strength x struct_ap_k x the
//   share of penetration left, and spends its material's millimetres (FMARM); round it a rim (an HE sphere of
//   struct_ap_hole x the round's radius, at 0.6 of that); where it stops, a small burst (0.3 of the strength).
//   Departure from the JS: the path is decided on the intact voxels first, then the damage applied. In the JS one
//   cell's rim can clear the next cell before the round reaches it, so a 90 mm round would cross two voxels of
//   concrete although its 90 mm buy only 1.5 (DESIGN.md section 11, S3.2 test).
// - Bullets (S3.2): the struck voxel and those within struct_chip metres (heavy rounds 1.8 times as far) are hurt by
//   struct_bullet x their softness (FMSOFT), the neighbours by half; heavy rounds bite 3 times as hard.
// The caller commits the world afterwards (heights, skip distances, cells queued for the GPU).

use bevy::math::{IVec3, Vec3};
use serde::Deserialize;

use crate::materials::MaterialTable;
use crate::voxel::VoxelWorld;

/// spike.toml `[damage]`: the rules shared by every hit.
#[derive(Deserialize, Clone, Debug)]
pub struct DamageCfg {
    pub struct_dmg: f32,
    pub struct_dmg_exp: f32,
    /// HE radius multiplier.
    pub struct_he_r: f32,
    /// Rough edge: each voxel's share times edge_min + hash x edge_span.
    pub edge_min: f32,
    pub edge_span: f32,
    /// AP: strength on each voxel crossed (times the share of penetration left).
    pub struct_ap_k: f32,
    /// AP: the hole's rim, times the round's radius, never under ap_rim_min voxels, at ap_rim_k of the crossing.
    pub struct_ap_hole: f32,
    pub ap_rim_min: f32,
    pub ap_rim_k: f32,
    /// AP: the burst where it stops: radius round's radius x struct_he_r, never under ap_burst_min_m; ap_burst_k of
    /// the strength.
    pub ap_burst_min_m: f32,
    pub ap_burst_k: f32,
    /// AP: steps of half a voxel before it gives up.
    pub ap_steps: u32,
    /// Bullets: chip radius (m) and damage on the struck voxel (times its softness); heavy rounds' factors.
    pub struct_chip: f32,
    pub struct_bullet: f32,
    pub heavy_chip: f32,
    pub heavy_bullet: f32,
}

/// spike.toml `[shell]` and `[ap_shell]`: a cannon round.
#[derive(Deserialize, Clone, Debug)]
pub struct ShellCfg {
    pub name: String,
    pub dmg: f32,
    pub blast_r_m: f32,
    /// Penetration in mm (AP rounds).
    #[serde(default)]
    pub pen_mm: f32,
}

/// spike.toml `[gun]`: the machine gun.
#[derive(Deserialize, Clone, Debug)]
pub struct GunCfg {
    pub name: String,
    pub heavy: bool,
    /// Bullets one click fires at the same point.
    pub burst: u32,
}

/// What one hit did.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BlastOut {
    /// Solid voxels hurt (damaged or removed).
    pub touched: usize,
    /// Voxels removed.
    pub gone: usize,
}

impl std::ops::AddAssign for BlastOut {
    fn add_assign(&mut self, o: Self) {
        self.touched += o.touched;
        self.gone += o.gone;
    }
}

/// Per material id: integrity (0 = never damaged), millimetres a voxel stops, softness to bullets.
#[derive(Clone)]
pub struct Props {
    pub hp: [f32; 256],
    pub armor: [f32; 256],
    pub soft: [f32; 256],
}

pub fn props(mats: &MaterialTable) -> Props {
    let mut p = Props { hp: [0.0; 256], armor: [0.0; 256], soft: [0.0; 256] };
    for i in 0..256 {
        if let Some(m) = mats.get(i as u8) {
            p.hp[i] = m.hp;
            p.armor[i] = m.armor_mm;
            p.soft[i] = m.soft;
        }
    }
    p
}

/// Strength of a hit with damage `dmg` (structs.js structHurt: I).
pub fn strength(cfg: &DamageCfg, dmg: f32) -> f32 {
    cfg.struct_dmg * dmg.max(1.0).powf(cfg.struct_dmg_exp)
}

/// A hash of a voxel position in [0, 1), fixed per voxel (the rough edge stays the same shot after shot).
fn hash01(x: i32, y: i32, z: i32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x8da6_b343) ^ (y as u32).wrapping_mul(0xd816_3841) ^ (z as u32).wrapping_mul(0xcb1a_b31f);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2c1b_3c6d);
    h ^= h >> 12;
    (h & 0xffff) as f32 / 65536.0
}

/// One voxel hurt by `amt` (structs.js cellHurt). Returns what happened.
pub fn hurt(world: &mut VoxelWorld, p: &Props, v: IVec3, amt: f32) -> BlastOut {
    let (m, dmg) = world.get(v.x, v.y, v.z);
    let h = p.hp[m as usize];
    if m == 0 || h <= 0.0 || amt <= 0.0 {
        return BlastOut::default();
    }
    let val = dmg as f32 + 255.0 * amt / h;
    if val >= 255.0 {
        world.set(v.x, v.y, v.z, 0, 0);
        return BlastOut { touched: 1, gone: 1 };
    }
    if val as u8 != dmg {
        world.set(v.x, v.y, v.z, m, val as u8);
    }
    BlastOut { touched: 1, gone: 0 }
}

/// The HE sphere: centre and radius in voxels (the radius already times struct_he_r), strength k.
pub fn he_sphere(world: &mut VoxelWorld, p: &Props, cfg: &DamageCfg, c: Vec3, rad: f32, k: f32) -> BlastOut {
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
                out += hurt(world, p, IVec3::new(x, y, z), k * f);
            }
        }
    }
    out
}

/// What an AP round did.
#[derive(Clone, Copy, Debug, Default)]
pub struct ApOut {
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

/// An AP round from `start` along `dir` (voxels), penetration `pen_mm`, round's radius `rad` (voxels), strength k,
/// voxel side `vm` (m).
#[allow(clippy::too_many_arguments)]
pub fn ap_tunnel(world: &mut VoxelWorld, p: &Props, cfg: &DamageCfg, start: Vec3, dir: Vec3, pen_mm: f32, rad: f32, k: f32, vm: f32) -> ApOut {
    let mut out = ApOut::default();
    let u = dir.normalize_or_zero();
    if u == Vec3::ZERO {
        return out;
    }
    // The path, on the intact voxels: (voxel, share of penetration left).
    let mut path: Vec<(IVec3, f32)> = Vec::new();
    let mut pen = pen_mm;
    let mut pos = start;
    let mut last = None;
    let dims = IVec3::new(world.dims[0] as i32, world.dims[1] as i32, world.dims[2] as i32);
    for s in 0..cfg.ap_steps {
        if pen <= 0.0 {
            break;
        }
        pos += u * 0.5;
        let v = pos.floor().as_ivec3();
        if v.cmplt(IVec3::ZERO).any() || v.cmpge(dims).any() {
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
        let arm = p.armor[m as usize].max(1e-3);
        let left = (pen / arm).min(1.0);
        pen -= arm;
        path.push((v, left));
        out.depth += left;
    }
    out.crossed = path.len();
    out.pen_left = pen.max(0.0);
    out.end = pos;
    // Then the damage: each voxel crossed, its rim, the burst at the end.
    let rim = (rad * cfg.struct_ap_hole).max(cfg.ap_rim_min);
    for &(v, left) in &path {
        let a = k * cfg.struct_ap_k * left;
        out.hit += hurt(world, p, v, a);
        out.hit += he_sphere(world, p, cfg, v.as_vec3() + Vec3::splat(0.5), rim, a * cfg.ap_rim_k);
    }
    let burst = (rad * cfg.struct_he_r).max(cfg.ap_burst_min_m / vm);
    out.hit += he_sphere(world, p, cfg, pos, burst, k * cfg.ap_burst_k);
    out
}

/// One bullet striking voxel `v` at point `at` (voxels): the chip round it (structs.js structChip).
pub fn chip(world: &mut VoxelWorld, p: &Props, cfg: &DamageCfg, v: IVec3, at: Vec3, heavy: bool, vm: f32) -> BlastOut {
    let r = cfg.struct_chip * if heavy { cfg.heavy_chip } else { 1.0 } / vm;
    let amt = cfg.struct_bullet * if heavy { cfg.heavy_bullet } else { 1.0 };
    let reach = r.ceil() as i32 + 1;
    let mut out = BlastOut::default();
    for z in v.z - reach..=v.z + reach {
        for y in v.y - reach..=v.y + reach {
            for x in v.x - reach..=v.x + reach {
                let w = IVec3::new(x, y, z);
                let m = world.get(x, y, z).0;
                if m == 0 {
                    continue;
                }
                let own = w == v;
                if !own && (w.as_vec3() + Vec3::splat(0.5) - at).length_squared() > r * r {
                    continue;
                }
                out += hurt(world, p, w, amt * p.soft[m as usize] * if own { 1.0 } else { 0.5 });
            }
        }
    }
    out
}

/// The first solid voxel along a ray (origin and direction in voxels), within `max_t` voxels: its position, and the
/// point where the ray entered it. A voxel DDA.
pub fn ray_hit(world: &VoxelWorld, o: Vec3, d: Vec3, max_t: f32) -> Option<(IVec3, Vec3)> {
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
        if world.get(v.x, v.y, v.z).0 != 0 {
            return Some((v, o + d * t));
        }
        let a = if tmax.x <= tmax.y && tmax.x <= tmax.z { 0 } else if tmax.y <= tmax.z { 1 } else { 2 };
        t = tmax[a];
        v[a] += step[a];
        tmax[a] += tdelta[a];
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::materials::id;
    use crate::voxel::Cell;

    struct T {
        dc: DamageCfg,
        shell: ShellCfg,
        ap: ShellCfg,
        p: Props,
        vm: f32,
    }

    fn setup() -> T {
        let cfg = crate::load_config_from(&std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/spike.toml")));
        let mats = MaterialTable::from_list(&cfg.material).unwrap();
        T {
            dc: cfg.damage.expect("[damage]"),
            shell: cfg.shell.expect("[shell]"),
            ap: cfg.ap_shell.expect("[ap_shell]"),
            p: props(&mats),
            vm: cfg.world.voxel_m,
        }
    }

    /// Radius of the sphere with the volume of n voxels.
    fn equivalent_radius(n: usize) -> f32 {
        (3.0 * n as f32 / (4.0 * std::f32::consts::PI)).cbrt()
    }

    /// A cannon shell bursting inside a block of material m: (equivalent radius removed, the world).
    fn burst_in(m: u8) -> (f32, BlastOut, VoxelWorld) {
        let t = setup();
        let mut w = VoxelWorld::new([64, 64, 64], 4096, 64);
        w.fill_box([0, 0, 0], [64, 64, 64], m);
        w.commit();
        let rad = t.shell.blast_r_m * t.dc.struct_he_r / t.vm;
        let out = he_sphere(&mut w, &t.p, &t.dc, Vec3::splat(36.0), rad, strength(&t.dc, t.shell.dmg));
        w.commit();
        (equivalent_radius(out.gone), out, w)
    }

    #[test]
    fn cannon_strength_is_215() {
        let t = setup();
        assert!((strength(&t.dc, t.shell.dmg) - 215.0).abs() < 0.5, "{}", strength(&t.dc, t.shell.dmg));
    }

    #[test]
    fn concrete_loses_a_radius_of_4_8_voxels() {
        let (r, out, _) = burst_in(id::CONC);
        eprintln!("concrete: radius removed {r:.2} voxels, {} touched, {} gone", out.touched, out.gone);
        assert!((r - 4.8).abs() <= 1.0, "concrete radius {r}");
        assert!(out.touched > out.gone, "the rim is cracked, not removed");
    }

    #[test]
    fn dirt_makes_a_crater_of_8_4_voxels() {
        let (r, out, w) = burst_in(id::DIRT);
        eprintln!("dirt: radius removed {r:.2} voxels, {} touched, {} gone", out.touched, out.gone);
        assert!((r - 8.4).abs() <= 1.0, "dirt radius {r}");
        // The cell round the centre is all air now: its brick went back to the free list.
        let c = w.cell_index(4, 4, 4);
        assert!(matches!(w.cell(c), Cell::Empty(s) if s >= 1));
    }

    #[test]
    fn bedrock_never_breaks() {
        let (_, out, _) = burst_in(id::BED);
        assert_eq!(out, BlastOut::default());
    }

    #[test]
    fn the_rim_keeps_its_damage_and_a_second_shot_goes_deeper() {
        let t = setup();
        let mut w = VoxelWorld::new([64, 64, 64], 4096, 64);
        w.fill_box([0, 0, 0], [64, 64, 64], id::CONC);
        let rad = t.shell.blast_r_m * t.dc.struct_he_r / t.vm;
        let k = strength(&t.dc, t.shell.dmg);
        let first = he_sphere(&mut w, &t.p, &t.dc, Vec3::splat(36.0), rad, k);
        let cracked = (20..52).flat_map(|x| (20..52).map(move |y| (x, y))).filter(|&(x, y)| w.get(x, y, 36).1 > 0).count();
        assert!(cracked > 0, "damage bytes written on the rim");
        let second = he_sphere(&mut w, &t.p, &t.dc, Vec3::splat(36.0), rad, k);
        assert!(second.gone > 0, "cracked voxels give way to the second shot");
        assert!(equivalent_radius(first.gone + second.gone) > equivalent_radius(first.gone));
    }

    /// An AP round fired along +x at a concrete wall `thick` voxels thick (x = 20..20+thick), 30 voxels across.
    fn ap_at_wall(thick: i32, pen: f32) -> ApOut {
        let t = setup();
        let mut w = VoxelWorld::new([64, 64, 64], 4096, 64);
        w.fill_box([20, 10, 10], [20 + thick, 50, 50], id::CONC);
        let rad = t.ap.blast_r_m / t.vm;
        ap_tunnel(&mut w, &t.p, &t.dc, Vec3::new(10.25, 30.5, 30.5), Vec3::X, pen, rad, strength(&t.dc, t.ap.dmg), t.vm)
    }

    #[test]
    fn ninety_mm_goes_one_and_a_half_voxels_into_concrete() {
        let t = setup();
        assert_eq!(t.ap.pen_mm, 90.0, "the anti-tank gun of config.js pen_ap");
        let o = ap_at_wall(2, 90.0);
        eprintln!("90 mm into 2 voxels of concrete: depth {:.2}, crossed {}, removed {}", o.depth, o.crossed, o.hit.gone);
        assert!((o.depth - 1.5).abs() < 1e-4, "depth {}", o.depth);
        assert_eq!(o.crossed, 2);
        assert_eq!(o.pen_left, 0.0, "it stops in the wall");
        assert!(o.end.x < 22.0, "it ends inside the wall, not past it");
        assert!(o.hit.gone > 0);
    }

    #[test]
    fn a_thin_wall_does_not_stop_it() {
        let o = ap_at_wall(1, 90.0);
        assert_eq!(o.crossed, 1);
        assert!((o.pen_left - 30.0).abs() < 1e-3, "60 mm spent, 30 left");
    }

    fn bullets_to_break(m: u8, heavy: bool, most: usize) -> Option<usize> {
        let t = setup();
        let mut w = VoxelWorld::new([32, 32, 32], 256, 64);
        w.fill_box([8, 8, 8], [24, 24, 24], m);
        let v = IVec3::new(8, 16, 16);
        let at = Vec3::new(8.0, 16.5, 16.5);
        for n in 1..=most {
            chip(&mut w, &t.p, &t.dc, v, at, heavy, t.vm);
            if w.get(v.x, v.y, v.z).0 == 0 {
                return Some(n);
            }
        }
        None
    }

    #[test]
    fn glass_and_wood_give_way_to_bullets_concrete_does_not() {
        let glass = bullets_to_break(id::GLASS, false, 10);
        let wood = bullets_to_break(id::WOOD, false, 20);
        let conc = bullets_to_break(id::CONC, false, 50);
        eprintln!("bullets to break a voxel: glass {glass:?}, wood {wood:?}, concrete {conc:?} (of 50)");
        assert_eq!(glass, Some(1));
        assert!(wood.is_some_and(|n| n <= 8), "wood {wood:?}");
        assert_eq!(conc, None, "50 bullets only mark concrete");
        assert!(bullets_to_break(id::WOOD, true, 20).unwrap() < wood.unwrap(), "a heavy round bites harder");
    }

    #[test]
    fn ray_finds_the_first_solid_voxel() {
        let mut w = VoxelWorld::new([32, 32, 32], 64, 64);
        w.fill_box([0, 0, 0], [32, 10, 32], id::DIRT);
        let (v, p) = ray_hit(&w, Vec3::new(5.5, 30.0, 5.5), Vec3::new(0.0, -1.0, 0.0), 100.0).unwrap();
        assert_eq!(v, IVec3::new(5, 9, 5));
        assert!((p.y - 10.0).abs() < 1e-4, "enters through the top face");
        assert!(ray_hit(&w, Vec3::new(5.5, 30.0, 5.5), Vec3::Y, 100.0).is_none());
    }
}
