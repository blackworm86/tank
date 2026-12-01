// PROTOTYPE - NOT FOR PRODUCTION
// S3.6, fire (DESIGN.md sections 9 and 11; js/fire.js igniteArea, groundFire, burnCell, updateFires @fc9b0d0).
// The burning voxels are a short list (fire_max at most), not a field per voxel: the fire's damage goes through the
// damage byte, and a voxel that burns through is removed like any other (S4 can bring down what it held).
// - A voxel fire, every half second: hurts its voxel by fire_burn of its integrity a second (a plank lasts ~8 s) and may
//   light each of its six neighbours with chance fire_spread x how readily it burns (up twice, down half).
// - A ground fire: a patch of 1.25 m on the surface that lasts fire_ground_s and creeps to the ground next to it
//   (fire_ground_spread x the ground's fuel), at most fire_ground_gens spreads from where it was lit and
//   fire_ground_max patches. It does not hurt the ground.
// Randomness comes from a seeded generator: the same seed burns the same way.

use std::collections::HashSet;

use bevy::math::{IVec3, Vec3};
use serde::Deserialize;

use crate::damage::{self, Props};
use crate::voxel::VoxelWorld;

/// spike.toml `[fire]`.
#[derive(Deserialize, Clone, Debug)]
pub struct FireCfg {
    pub fire_burn: f32,
    pub fire_spread: f32,
    pub fire_max: usize,
    pub fire_ignite: f32,
    pub fire_ignite_max: u32,
    pub fire_ground_spread: f32,
    pub fire_ground_gens: u8,
    pub fire_ground_s: f32,
    pub fire_ground_tries: u32,
    pub fire_ground_max: usize,
    /// Seconds between two ticks of a fire.
    pub tick_s: f32,
    /// A ground patch's side and how far a ground fire creeps (m).
    pub ground_patch_m: f32,
    pub ground_step_m: f32,
    /// Spread to the voxel above and below, times fire_spread.
    pub up_k: f32,
    pub down_k: f32,
    pub seed: u64,
}

/// A seeded xorshift64* generator.
#[derive(Clone, Debug)]
pub struct Rng(pub u64);

impl Rng {
    pub fn next(&mut self) -> f32 {
        let mut x = self.0.max(1);
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        ((x.wrapping_mul(0x2545_f491_4f6c_dd1d) >> 40) as f32) / (1u64 << 24) as f32
    }
}

#[derive(Clone, Debug)]
pub struct Fire {
    /// The burning voxel; for a ground fire the patch (x, z in patches) and y unused.
    pub key: IVec3,
    pub ground: bool,
    /// Where it burns, in voxels (the voxel's centre, or the top of the ground).
    pub at: Vec3,
    pub until: f32,
    pub tick: f32,
    pub spread_gen: u8,
    pub t0: f32,
}

/// What one update did.
#[derive(Clone, Copy, Debug, Default)]
pub struct FireStep {
    pub ticks: usize,
    pub lit: usize,
    pub burnt: usize,
    /// Voxels the fire hurt (so the caller commits and uploads).
    pub hurt: usize,
}

pub struct Fires {
    pub list: Vec<Fire>,
    keys: HashSet<(bool, IVec3)>,
    pub rng: Rng,
    pub t: f32,
    pub burn: [f32; 256],
    pub fuel: [f32; 256],
}

impl Fires {
    pub fn new(cfg: &FireCfg, mats: &crate::materials::MaterialTable) -> Self {
        let mut burn = [0.0; 256];
        let mut fuel = [0.0; 256];
        for i in 0..256 {
            if let Some(m) = mats.get(i as u8) {
                burn[i] = m.burn;
                fuel[i] = m.fuel;
            }
        }
        Self { list: Vec::new(), keys: HashSet::new(), rng: Rng(cfg.seed), t: 0.0, burn, fuel }
    }

    pub fn ground_count(&self) -> usize {
        self.list.iter().filter(|f| f.ground).count()
    }

    /// Voxel v catches fire if it can burn (once; never past fire_max).
    pub fn burn_voxel(&mut self, world: &VoxelWorld, cfg: &FireCfg, v: IVec3) -> bool {
        if self.burn[world.get(v.x, v.y, v.z).0 as usize] <= 0.0 {
            return false;
        }
        if self.list.len() >= cfg.fire_max || !self.keys.insert((false, v)) {
            return false;
        }
        let tick = self.rng.next() * cfg.tick_s;
        self.list.push(Fire { key: v, ground: false, at: v.as_vec3() + Vec3::splat(0.5), until: f32::INFINITY, tick, spread_gen: 0, t0: self.t });
        true
    }

    /// A burning patch on the ground at (x, z) voxels, `spread_gen` spreads from where it was lit.
    pub fn ground_fire(&mut self, world: &VoxelWorld, cfg: &FireCfg, x: f32, z: f32, spread_gen: u8, vm: f32) -> bool {
        let patch = cfg.ground_patch_m / vm;
        let key = IVec3::new((x / patch).round() as i32, 0, (z / patch).round() as i32);
        if self.list.len() >= cfg.fire_max || self.keys.contains(&(true, key)) {
            return false;
        }
        if spread_gen > 0 && self.ground_count() >= cfg.fire_ground_max {
            return false;
        }
        let (ix, iz) = (x.floor() as i32, z.floor() as i32);
        if ix < 0 || iz < 0 || ix as usize >= world.dims[0] || iz as usize >= world.dims[2] {
            return false;
        }
        self.keys.insert((true, key));
        let top = world.heights[ix as usize + world.dims[0] * iz as usize] as f32;
        let life = cfg.fire_ground_s * if spread_gen > 0 { 0.7 + self.rng.next() * 0.6 } else { 1.0 };
        let tick = self.rng.next() * 0.3;
        self.list.push(Fire { key, ground: true, at: Vec3::new(x, top, z), until: self.t + life, tick, spread_gen, t0: self.t });
        true
    }

    /// How readily the ground at (x, z) voxels carries a fire: the fuel of its top voxel.
    fn ground_fuel(&self, world: &VoxelWorld, x: f32, z: f32) -> f32 {
        let (ix, iz) = (x.floor() as i32, z.floor() as i32);
        if ix < 0 || iz < 0 || ix as usize >= world.dims[0] || iz as usize >= world.dims[2] {
            return 0.0;
        }
        let top = world.heights[ix as usize + world.dims[0] * iz as usize] as i32;
        let m = world.get(ix, top - 1, iz).0;
        self.fuel[m as usize].max(self.burn[m as usize])
    }

    /// Sets fire round `c` (voxels), radius r voxels: a ground patch, and a few burnable voxels in reach.
    pub fn ignite_area(&mut self, world: &VoxelWorld, cfg: &FireCfg, c: Vec3, r: f32, vm: f32) -> usize {
        let mut n = 0;
        if self.ground_fire(world, cfg, c.x, c.z, 0, vm) {
            n += 1;
        }
        let lo = (c - Vec3::splat(r)).floor().as_ivec3();
        let hi = (c + Vec3::splat(r)).floor().as_ivec3();
        let mut lit = 0;
        for y in lo.y..=hi.y {
            for z in lo.z..=hi.z {
                for x in lo.x..=hi.x {
                    let m = world.get(x, y, z).0;
                    let b = self.burn[m as usize];
                    if b <= 0.0 || (Vec3::new(x as f32 + 0.5, y as f32 + 0.5, z as f32 + 0.5) - c).length_squared() > r * r {
                        continue;
                    }
                    if lit < cfg.fire_ignite_max && self.rng.next() < b * cfg.fire_ignite && self.burn_voxel(world, cfg, IVec3::new(x, y, z)) {
                        lit += 1;
                    }
                }
            }
        }
        n + lit as usize
    }

    /// Advances every fire by dt seconds.
    pub fn update(&mut self, world: &mut VoxelWorld, p: &Props, cfg: &FireCfg, dt: f32, vm: f32) -> FireStep {
        self.t += dt;
        let mut out = FireStep::default();
        let mut i = self.list.len();
        while i > 0 {
            i -= 1;
            let f = self.list[i].clone();
            // Out: a ground patch past its time, a voxel already gone.
            let gone = if f.ground { self.t > f.until } else { world.get(f.key.x, f.key.y, f.key.z).0 == 0 };
            if gone {
                self.keys.remove(&(f.ground, f.key));
                self.list.swap_remove(i);
                continue;
            }
            let ticking = f.tick - dt <= 0.0;
            if f.ground && ticking && f.spread_gen < cfg.fire_ground_gens && self.t - f.t0 > 0.8 {
                for _ in 0..cfg.fire_ground_tries {
                    let a = self.rng.next() * std::f32::consts::TAU;
                    let step = cfg.ground_step_m / vm;
                    let (nx, nz) = (f.at.x + a.cos() * step, f.at.z + a.sin() * step);
                    if self.rng.next() < cfg.fire_ground_spread * self.ground_fuel(world, nx, nz)
                        && self.ground_fire(world, cfg, nx, nz, f.spread_gen + 1, vm)
                    {
                        out.lit += 1;
                    }
                }
            }
            self.list[i].tick -= dt;
            if self.list[i].tick > 0.0 {
                continue;
            }
            self.list[i].tick = cfg.tick_s;
            out.ticks += 1;
            if f.ground {
                continue;
            }
            let v = f.key;
            let m = world.get(v.x, v.y, v.z).0;
            let hurt = damage::hurt(world, p, v, p.hp[m as usize] * cfg.fire_burn * cfg.tick_s);
            out.hurt += hurt.touched;
            out.burnt += hurt.gone;
            for (d, k) in [
                (IVec3::X, 1.0), (IVec3::NEG_X, 1.0), (IVec3::Z, 1.0), (IVec3::NEG_Z, 1.0), (IVec3::Y, cfg.up_k), (IVec3::NEG_Y, cfg.down_k),
            ] {
                let n = v + d;
                let b = self.burn[world.get(n.x, n.y, n.z).0 as usize];
                if b > 0.0 && self.rng.next() < cfg.fire_spread * b * k && self.burn_voxel(world, cfg, n) {
                    out.lit += 1;
                }
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::materials::{id, MaterialTable};

    fn setup() -> (FireCfg, MaterialTable, Props, f32) {
        let cfg = crate::load_config_from(&std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/spike.toml")));
        let mats = MaterialTable::from_list(&cfg.material).unwrap();
        let p = damage::props(&mats);
        (cfg.fire.expect("[fire]"), mats, p, cfg.world.voxel_m)
    }

    /// A block of material m on bedrock, lit in the middle and left to burn for `secs`: (world, fires, burnt, lit).
    fn burn_block(m: u8, secs: f32) -> (VoxelWorld, Fires, usize, usize) {
        let (fc, mats, p, vm) = setup();
        let mut w = VoxelWorld::new([32, 32, 32], 512, 64);
        w.fill_box([0, 0, 0], [32, 4, 32], id::BED);
        w.fill_box([8, 4, 8], [24, 12, 24], m);
        w.commit();
        let mut f = Fires::new(&fc, &mats);
        let mut lit = 0;
        for x in 14..18 {
            lit += usize::from(f.burn_voxel(&w, &fc, IVec3::new(x, 11, 16)));
        }
        let mut burnt = 0;
        for _ in 0..(secs / 0.05) as usize {
            burnt += f.update(&mut w, &p, &fc, 0.05, vm).burnt;
        }
        w.commit();
        (w, f, burnt, lit)
    }

    #[test]
    fn a_plank_burns_through_in_about_eight_seconds() {
        let (fc, mats, p, vm) = setup();
        let mut w = VoxelWorld::new([16, 16, 16], 64, 64);
        w.set(5, 5, 5, id::WOOD, 0);
        let mut f = Fires::new(&fc, &mats);
        assert!(f.burn_voxel(&w, &fc, IVec3::new(5, 5, 5)));
        let mut t = 0.0;
        while w.get(5, 5, 5).0 != 0 && t < 20.0 {
            f.update(&mut w, &p, &fc, 0.05, vm);
            t += 0.05;
        }
        eprintln!("one wood voxel burnt through in {t:.1} s");
        assert!((7.0..=10.0).contains(&t), "fire.js: a plank lasts about 8 s; here {t}");
    }

    #[test]
    fn wood_burns_and_spreads_concrete_does_not() {
        let (_, f, burnt, lit) = burn_block(id::WOOD, 30.0);
        eprintln!("wood block: {burnt} voxels burnt in 30 s, {} fires burning", f.list.len());
        assert_eq!(lit, 4);
        assert!(burnt > 4, "the fire spread past the four voxels lit");
        let (_, f, burnt, lit) = burn_block(id::CONC, 30.0);
        assert_eq!((lit, burnt), (0, 0), "concrete does not catch, nothing burns");
        assert!(f.list.is_empty());
    }

    #[test]
    fn ground_fire_creeps_a_little_on_dirt_and_dies_out() {
        let (fc, mats, p, vm) = setup();
        let mut w = VoxelWorld::new([128, 16, 128], 512, 64);
        w.fill_box([0, 0, 0], [128, 6, 128], id::DIRT);
        w.commit();
        let mut f = Fires::new(&fc, &mats);
        f.ignite_area(&w, &fc, Vec3::new(64.0, 6.0, 64.0), 8.0, vm);
        let mut most = 0;
        for _ in 0..(40.0 / 0.05) as usize {
            f.update(&mut w, &p, &fc, 0.05, vm);
            most = most.max(f.ground_count());
        }
        eprintln!("ground fire on dirt: at most {most} patches, {} left after 40 s", f.ground_count());
        assert!(most <= fc.fire_ground_max);
        assert_eq!(f.ground_count(), 0, "a creeping fire dies out (fire_ground_gens)");
        assert_eq!(w.get(64, 5, 64).0, id::DIRT, "it does not hurt the ground");
    }

    #[test]
    fn the_same_seed_burns_the_same_way() {
        let (a, _, na, _) = burn_block(id::WOOD, 20.0);
        let (b, _, nb, _) = burn_block(id::WOOD, 20.0);
        assert_eq!(na, nb);
        assert_eq!(a.content_hash(), b.content_hash());
    }
}
