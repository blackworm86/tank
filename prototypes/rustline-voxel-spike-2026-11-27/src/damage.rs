// PROTOTYPE - NOT FOR PRODUCTION
// S3.1, the HE sphere (DESIGN.md section 9, "Danno"; js/structs.js structHurt @fc9b0d0). The strength of a hit is
// struct_dmg x damage^struct_dmg_exp (215 for the cannon). Every voxel within the blast radius (round's radius x
// struct_he_r) takes strength x (1 - d)^2 x a rough-edge factor (0.85-1.15), d the distance as a share of the radius;
// that share of its material's integrity adds to its damage byte, and at 255 the voxel goes. Bedrock (integrity 0)
// never breaks. The caller commits the world afterwards (heights, skip distances, cells queued for the GPU).

use bevy::math::Vec3;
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
}

/// spike.toml `[shell]`: the round a click fires.
#[derive(Deserialize, Clone, Debug)]
pub struct ShellCfg {
    pub name: String,
    pub dmg: f32,
    pub blast_r_m: f32,
}

/// What one blast did.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BlastOut {
    /// Solid voxels inside the sphere (damaged or removed).
    pub touched: usize,
    /// Voxels removed.
    pub gone: usize,
}

/// Strength of a hit with damage `dmg` (structs.js structHurt: I).
pub fn strength(cfg: &DamageCfg, dmg: f32) -> f32 {
    cfg.struct_dmg * dmg.max(1.0).powf(cfg.struct_dmg_exp)
}

/// Integrity per material id (0 = never damaged, also for ids with no material).
pub fn hp_table(mats: &MaterialTable) -> [f32; 256] {
    let mut t = [0.0; 256];
    for (i, h) in t.iter_mut().enumerate() {
        *h = mats.get(i as u8).map(|m| m.hp).unwrap_or(0.0);
    }
    t
}

/// A hash of a voxel position in [0, 1), fixed per voxel (the rough edge stays the same shot after shot).
fn hash01(x: i32, y: i32, z: i32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x8da6_b343) ^ (y as u32).wrapping_mul(0xd816_3841) ^ (z as u32).wrapping_mul(0xcb1a_b31f);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2c1b_3c6d);
    h ^= h >> 12;
    (h & 0xffff) as f32 / 65536.0
}

/// The HE sphere: centre and radius in voxels (the radius already times struct_he_r), strength k.
pub fn he_sphere(world: &mut VoxelWorld, hp: &[f32; 256], cfg: &DamageCfg, c: Vec3, rad: f32, k: f32) -> BlastOut {
    let mut out = BlastOut::default();
    if rad <= 0.0 || k <= 0.0 {
        return out;
    }
    let lo = (c - Vec3::splat(rad)).floor().as_ivec3();
    let hi = (c + Vec3::splat(rad)).floor().as_ivec3();
    for z in lo.z..=hi.z {
        for y in lo.y..=hi.y {
            for x in lo.x..=hi.x {
                let (m, dmg) = world.get(x, y, z);
                if m == 0 {
                    continue;
                }
                let h = hp[m as usize];
                if h <= 0.0 {
                    continue;
                }
                let d = (Vec3::new(x as f32 + 0.5, y as f32 + 0.5, z as f32 + 0.5) - c).length() / rad;
                if d >= 1.0 {
                    continue;
                }
                let f = (1.0 - d) * (1.0 - d) * (cfg.edge_min + hash01(x, y, z) * cfg.edge_span);
                out.touched += 1;
                let v = dmg as f32 + 255.0 * k * f / h;
                if v >= 255.0 {
                    world.set(x, y, z, 0, 0);
                    out.gone += 1;
                } else if v as u8 != dmg {
                    world.set(x, y, z, m, v as u8);
                }
            }
        }
    }
    out
}

/// The first solid voxel along a ray (origin and direction in voxels), within `max_t` voxels: its position, and the
/// point just before it where the ray entered (the blast centre). A voxel DDA.
pub fn ray_hit(world: &VoxelWorld, o: Vec3, d: Vec3, max_t: f32) -> Option<(bevy::math::IVec3, Vec3)> {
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

    fn setup() -> (DamageCfg, ShellCfg, [f32; 256], f32) {
        let cfg = crate::load_config_from(&std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/spike.toml")));
        let mats = MaterialTable::from_list(&cfg.material).unwrap();
        (cfg.damage.expect("[damage]"), cfg.shell.expect("[shell]"), hp_table(&mats), cfg.world.voxel_m)
    }

    /// Radius of the sphere with the volume of n voxels.
    fn equivalent_radius(n: usize) -> f32 {
        (3.0 * n as f32 / (4.0 * std::f32::consts::PI)).cbrt()
    }

    /// A cannon shell bursting inside a block of material m: (equivalent radius removed, the world).
    fn burst_in(m: u8) -> (f32, BlastOut, VoxelWorld) {
        let (dc, shell, hp, vm) = setup();
        let mut w = VoxelWorld::new([64, 64, 64], 4096, 64);
        w.fill_box([0, 0, 0], [64, 64, 64], m);
        w.commit();
        let rad = shell.blast_r_m * dc.struct_he_r / vm;
        let out = he_sphere(&mut w, &hp, &dc, Vec3::splat(36.0), rad, strength(&dc, shell.dmg));
        w.commit();
        (equivalent_radius(out.gone), out, w)
    }

    #[test]
    fn cannon_strength_is_215() {
        let (dc, shell, _, _) = setup();
        assert!((strength(&dc, shell.dmg) - 215.0).abs() < 0.5, "{}", strength(&dc, shell.dmg));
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
        let (dc, shell, hp, vm) = setup();
        let mut w = VoxelWorld::new([64, 64, 64], 4096, 64);
        w.fill_box([0, 0, 0], [64, 64, 64], id::CONC);
        let rad = shell.blast_r_m * dc.struct_he_r / vm;
        let k = strength(&dc, shell.dmg);
        let first = he_sphere(&mut w, &hp, &dc, Vec3::splat(36.0), rad, k);
        let cracked = (20..52).flat_map(|x| (20..52).map(move |y| (x, y))).filter(|&(x, y)| w.get(x, y, 36).1 > 0).count();
        assert!(cracked > 0, "damage bytes written on the rim");
        let second = he_sphere(&mut w, &hp, &dc, Vec3::splat(36.0), rad, k);
        assert!(second.gone > 0, "cracked voxels give way to the second shot");
        assert!(equivalent_radius(first.gone + second.gone) > equivalent_radius(first.gone));
    }

    #[test]
    fn ray_finds_the_first_solid_voxel() {
        let mut w = VoxelWorld::new([32, 32, 32], 64, 64);
        w.fill_box([0, 0, 0], [32, 10, 32], id::DIRT);
        let (v, p) = ray_hit(&w, Vec3::new(5.5, 30.0, 5.5), Vec3::new(0.0, -1.0, 0.0), 100.0).unwrap();
        assert_eq!(v, bevy::math::IVec3::new(5, 9, 5));
        assert!((p.y - 10.0).abs() < 1e-4, "enters through the top face");
        assert!(ray_hit(&w, Vec3::new(5.5, 30.0, 5.5), Vec3::Y, 100.0).is_none());
    }
}
