//! Fire (P6, the director's playtest; the rules of js/fire.js). An incendiary round sets a patch of ground alight
//! where it bursts, and a few of the burnable voxels within its reach (wood, beams: `burn` of `[[material]]`). Every
//! `tick_s` a burning voxel loses `burn_rate` of its integrity a second (a plank lasts about 8 s) and may pass the fire
//! to a burnable neighbour (twice as readily upward, half downward); a burning patch of ground lasts `ground_s` and
//! creeps to the ground beside it as readily as that ground carries fire (`fuel` of `[[material]]`: dry dirt a
//! little, sand less, rock and water never), at most `ground_hops` spreads from where it was lit. Whoever stands
//! within `r_m` of a fire is burnt once a tick, and a soldier runs from it.
//!
//! A burnt-out voxel goes from the world through the change log, so the statics see it: a burning beam that goes can
//! bring the rest down.

use std::collections::{HashMap, HashSet};

use bevy::math::{IVec3, Vec2, Vec3, Vec3Swizzles};
use serde::Deserialize;

use super::{
    combat::Battle,
    infantry::{Infantry, Side},
    pathing::PathCfg,
};
use crate::world::VoxelMap;

/// The fire's numbers, `[fire]` in config/game.toml (config.js fire_*, fuel_*, dk_fire_* @1f3bb8a).
#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct FireCfg {
    /// Seconds between two ticks of a fire (js/fire.js: half a second).
    pub tick_s: f32,
    /// Share of a burning voxel's integrity gone a second.
    pub burn_rate: f32,
    /// Chance a tick a burning voxel lights a burnable neighbour, times how readily that burns; upward and downward
    /// times `up_k` and `down_k`.
    pub spread: f32,
    /// See `spread`.
    pub up_k: f32,
    /// See `spread`.
    pub down_k: f32,
    /// Fires burning at once at most.
    pub max: usize,
    /// Damage a second to whoever stands within `r_m` of a fire; a vehicle takes `veh_k` of it, within `r_m` plus
    /// `tank_r_m`; a soldier runs `flee_m` away from it.
    pub dps: f32,
    /// See `dps`.
    pub r_m: f32,
    /// See `dps`.
    pub veh_k: f32,
    /// See `dps`.
    pub tank_r_m: f32,
    /// See `dps`.
    pub flee_m: f32,
    /// A burning patch of ground: its side (one fire a patch), how long it lasts, the chance a tick it lights a
    /// patch beside it (times that ground's fuel, `ground_tries` tries), how many spreads from where it was lit, how
    /// many patches a creeping fire grows to, and how long a new patch waits before it creeps.
    pub ground_patch_m: f32,
    /// See `ground_patch_m`.
    pub ground_s: f32,
    /// See `ground_patch_m`.
    pub ground_spread: f32,
    /// See `ground_patch_m`.
    pub ground_tries: u32,
    /// See `ground_patch_m`.
    pub ground_hops: u8,
    /// See `ground_patch_m`.
    pub ground_max: usize,
    /// See `ground_patch_m`.
    pub ground_wait_s: f32,
    /// An incendiary: the chance a burnable voxel in its reach catches (times how readily it burns), and the most it
    /// lights.
    pub ignite: f32,
    /// See `ignite`.
    pub ignite_max: usize,
}

/// One fire: a burning voxel, or a burning patch of ground.
#[derive(Clone, Debug, PartialEq)]
pub struct Fire {
    /// Where it burns, metres (a voxel's middle, or the ground's surface).
    pub at: Vec3,
    /// The voxel that burns; `None` for a patch of ground.
    pub voxel: Option<IVec3>,
    /// A patch of ground: when it goes out, and how many spreads from where the fire was lit.
    pub until: f32,
    /// See `until`.
    pub hops: u8,
    /// When it was lit.
    pub t0: f32,
    /// A patch of ground soaked in the flamethrower's fuel: how much bigger it burns than a plain fire (0: plain).
    pub fuel: f32,
    tick: f32,
}

/// The fires burning, their clock and their dice.
#[derive(bevy::prelude::Resource, Clone, Debug, Default)]
pub struct Fires {
    /// The fires.
    pub list: Vec<Fire>,
    keys: HashSet<i64>,
    /// When each soldier (squad, man) and the tank (`usize::MAX`) may be burnt again.
    burnt: HashMap<(usize, usize), f32>,
    /// The fires' clock, seconds.
    pub t: f32,
    rng: u32,
    /// Voxels burnt out since the start.
    pub burnt_out: usize,
}

/// A fire's key: a voxel, or a patch of ground.
fn key(v: Option<IVec3>, at: Vec3, patch_m: f32) -> i64 {
    match v {
        Some(p) => (i64::from(p.x) << 40) | (i64::from(p.y) << 20) | i64::from(p.z),
        None => (1 << 62) | ((((at.x / patch_m).round() as i64) & 0xFFFFF) << 20) | (((at.z / patch_m).round() as i64) & 0xFFFFF),
    }
}

impl Fires {
    /// No fires; the dice from `seed`.
    pub fn new(seed: u32) -> Self {
        Self { rng: seed.max(1), ..Default::default() }
    }

    /// A die in [0, 1).
    fn roll(&mut self) -> f32 {
        let mut x = self.rng;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.rng = x;
        (x >> 8) as f32 / (1u32 << 24) as f32
    }

    /// How readily the ground at (x, z) metres carries fire: the `fuel` of its top voxel.
    fn fuel(map: &VoxelMap, fuel: &[f32; 256], x: f32, z: f32) -> f32 {
        let [nx, _, nz] = map.world.dims();
        let (ix, iz) = ((x / map.voxel_m).floor() as i32, (z / map.voxel_m).floor() as i32);
        if ix < 0 || iz < 0 || ix as usize >= nx || iz as usize >= nz {
            return 0.0;
        }
        let h = i32::from(map.world.heights()[ix as usize + nx * iz as usize]);
        fuel[map.world.get(ix, h - 1, iz).0 as usize]
    }

    /// A burning patch of ground at (x, z) metres, `hops` spreads from where the fire was lit; false when that patch
    /// burns already, or there are too many fires (or, creeping, too many patches).
    pub fn ground(&mut self, map: &VoxelMap, cfg: &FireCfg, x: f32, z: f32, hops: u8) -> bool {
        let at = Vec3::new(x, map.height_at(x, z), z);
        let k = key(None, at, cfg.ground_patch_m);
        if self.keys.contains(&k) || self.list.len() >= cfg.max {
            return false;
        }
        if hops > 0 && self.list.iter().filter(|f| f.voxel.is_none()).count() >= cfg.ground_max {
            return false;
        }
        let life = if hops > 0 { 0.7 + self.roll() * 0.6 } else { 1.0 };
        let tick = self.roll() * cfg.tick_s * 0.6;
        self.keys.insert(k);
        self.list.push(Fire { at, voxel: None, until: self.t + cfg.ground_s * life, hops, t0: self.t, fuel: 0.0, tick });
        true
    }

    /// The flamethrower's fuel splashes on the ground at `x`, `z` (the director 2026-12-18: «le fiamme generate dal
    /// lanciafiamme sono moderatissime, anche concentrando il flusso in un unico punto»): the patch there catches, or,
    /// burning already, burns `add_s` seconds longer (never past `max_s` ahead) and `grow` bigger (never past `top`).
    /// False when there was no room for a new patch.
    #[allow(clippy::too_many_arguments)]
    pub fn napalm(&mut self, map: &VoxelMap, cfg: &FireCfg, x: f32, z: f32, add_s: f32, max_s: f32, grow: f32, top: f32) -> bool {
        let k = key(None, Vec3::new(x, 0.0, z), cfg.ground_patch_m);
        let now = self.t;
        if let Some(f) = self.list.iter_mut().find(|f| f.voxel.is_none() && key(None, f.at, cfg.ground_patch_m) == k) {
            f.until = (f.until.max(now) + add_s).min(now + max_s);
            f.fuel = (f.fuel + grow).min(top);
            return true;
        }
        if !self.ground(map, cfg, x, z, 0) {
            return false;
        }
        if let Some(f) = self.list.last_mut() {
            f.fuel = grow.min(top);
        }
        true
    }

    /// Voxel `p` catches fire (once; never past `max` fires).
    pub fn voxel(&mut self, cfg: &FireCfg, vm: f32, p: IVec3) -> bool {
        let at = (p.as_vec3() + 0.5) * vm;
        let k = key(Some(p), at, cfg.ground_patch_m);
        if self.keys.contains(&k) || self.list.len() >= cfg.max {
            return false;
        }
        self.keys.insert(k);
        let tick = self.roll() * cfg.tick_s;
        self.list.push(Fire { at, voxel: Some(p), until: f32::INFINITY, hops: 0, t0: self.t, fuel: 0.0, tick });
        true
    }

    /// An incendiary bursts at `at` (metres) with flames reaching `r_m`: the ground there burns, and a few of the
    /// burnable voxels within reach catch (`ignite` times how readily each burns, `ignite_max` at most).
    pub fn ignite(&mut self, map: &VoxelMap, burn: &[f32; 256], cfg: &FireCfg, at: Vec3, r_m: f32) {
        self.ground(map, cfg, at.x, at.z, 0);
        let vm = map.voxel_m;
        let (c, r) = (at / vm, r_m / vm);
        let (lo, hi) = ((c - r).floor().as_ivec3(), (c + r).ceil().as_ivec3());
        let mut n = 0;
        for y in lo.y..=hi.y {
            for z in lo.z..=hi.z {
                for x in lo.x..=hi.x {
                    let p = IVec3::new(x, y, z);
                    let b = burn[map.world.get(x, y, z).0 as usize];
                    if b <= 0.0 || (p.as_vec3() + 0.5).distance_squared(c) > r * r {
                        continue;
                    }
                    if n < cfg.ignite_max && self.roll() < b * cfg.ignite && self.voxel(cfg, vm, p) {
                        n += 1;
                    }
                }
            }
        }
    }

    /// One step of `dt` seconds: patches go out and creep, burning voxels burn (through the change log) and pass the
    /// fire on. Returns the fires that ticked this step (their places), for the burns and the flames' smoke.
    pub fn step(&mut self, map: &mut VoxelMap, burn: &[f32; 256], fuel: &[f32; 256], cfg: &FireCfg, dt: f32) -> Vec<Vec3> {
        self.t += dt;
        let vm = map.voxel_m;
        let mut ticked = Vec::new();
        let mut lit_ground: Vec<(f32, f32, u8)> = Vec::new();
        let mut lit_voxel: Vec<IVec3> = Vec::new();
        let mut i = self.list.len();
        while i > 0 {
            i -= 1;
            let f = self.list[i].clone();
            let gone = match f.voxel {
                None => self.t > f.until,
                Some(p) => burn[map.world.get(p.x, p.y, p.z).0 as usize] <= 0.0,
            };
            if gone {
                self.keys.remove(&key(f.voxel, f.at, cfg.ground_patch_m));
                self.list.swap_remove(i);
                continue;
            }
            if f.voxel.is_none() && f.tick - dt <= 0.0 && f.hops < cfg.ground_hops && self.t - f.t0 > cfg.ground_wait_s {
                for _ in 0..cfg.ground_tries {
                    let a = self.roll() * std::f32::consts::TAU;
                    let (x, z) = (f.at.x + a.cos() * cfg.ground_patch_m * 1.04, f.at.z + a.sin() * cfg.ground_patch_m * 1.04);
                    if self.roll() < cfg.ground_spread * Self::fuel(map, fuel, x, z) {
                        lit_ground.push((x, z, f.hops + 1));
                    }
                }
            }
            let tick = f.tick - dt;
            if tick > 0.0 {
                self.list[i].tick = tick;
                continue;
            }
            self.list[i].tick = cfg.tick_s;
            ticked.push(f.at);
            let Some(p) = f.voxel else { continue };
            // The voxel burns: its share of integrity for a tick, as the damage byte (255 is gone).
            let (m, d) = map.world.get(p.x, p.y, p.z);
            let dmg = f32::from(d) + 255.0 * cfg.burn_rate * cfg.tick_s;
            if dmg >= 255.0 {
                let _ = map.world.set(p.x, p.y, p.z, 0, 0);
                self.burnt_out += 1;
            } else {
                let _ = map.world.set(p.x, p.y, p.z, m, dmg as u8);
            }
            for (d, k) in [(IVec3::X, 1.0), (IVec3::NEG_X, 1.0), (IVec3::Z, 1.0), (IVec3::NEG_Z, 1.0), (IVec3::Y, cfg.up_k), (IVec3::NEG_Y, cfg.down_k)] {
                let q = p + d;
                let b = burn[map.world.get(q.x, q.y, q.z).0 as usize];
                if b > 0.0 && self.roll() < cfg.spread * b * k {
                    lit_voxel.push(q);
                }
            }
        }
        for (x, z, g) in lit_ground {
            self.ground(map, cfg, x, z, g);
        }
        for q in lit_voxel {
            self.voxel(cfg, vm, q);
        }
        ticked
    }

    /// Whoever stands by a fire that ticked (`ticked`) is burnt, once a tick each: the soldiers of both sides within
    /// `r_m` (and a soldier runs `flee_m` from it), the tank within `r_m + tank_r_m` (`veh_k` of it). `tank` is the
    /// tank's place (x, z) and the height of its tracks.
    pub fn burn_units(&mut self, cfg: &FireCfg, pc: &PathCfg, ticked: &[Vec3], inf: &mut Infantry, battle: &mut Battle, tank: (Vec2, f32)) {
        if ticked.is_empty() {
            return;
        }
        let hurt = cfg.dps * cfg.tick_s;
        let t = self.t;
        for s in 0..inf.squads.len() {
            let side = inf.squads[s].side;
            for i in 0..inf.squads[s].soldiers.len() {
                let m = &inf.squads[s].soldiers[i];
                if !m.alive() || self.burnt.get(&(s, i)).is_some_and(|&u| u > t) {
                    continue;
                }
                let feet = Vec3::new(m.pos.x, m.y, m.pos.y);
                let Some(p) = ticked.iter().find(|p| p.xz().distance(m.pos) < cfg.r_m && (feet.y + 0.8 - p.y).abs() < 2.0) else { continue };
                let away = (m.pos - p.xz()).normalize_or(Vec2::X);
                self.burnt.insert((s, i), t + cfg.tick_s);
                let nav = &inf.nav;
                let m = &mut inf.squads[s].soldiers[i];
                m.hp -= hurt;
                if m.alive() {
                    let spot = m.pos + away * cfg.flee_m;
                    m.go_to(nav, pc, spot);
                } else {
                    m.fell = super::infantry::Fell::Burnt;
                    m.path.clear();
                    if side == Side::Raider {
                        battle.kills += 1;
                    } else {
                        battle.losses += 1;
                    }
                }
            }
        }
        let tank_key = (usize::MAX, 0);
        if battle.tank_hp > 0.0 && !self.burnt.get(&tank_key).is_some_and(|&u| u > t) {
            let (pos, y) = tank;
            if ticked.iter().any(|p| p.xz().distance(pos) < cfg.r_m + cfg.tank_r_m && (y + 0.8 - p.y).abs() < 2.5) {
                battle.tank_hp = (battle.tank_hp - hurt * cfg.veh_k).max(0.0);
                self.burnt.insert(tank_key, t + cfg.tick_s);
            }
        }
    }
}

/// How readily each material burns as a voxel, and carries fire as the ground's top, by id.
pub fn burn_tables(map: &VoxelMap) -> ([f32; 256], [f32; 256]) {
    let mut burn = [0.0; 256];
    let mut fuel = [0.0; 256];
    for id in 0..=255u8 {
        if let Some(d) = map.materials.get(id) {
            burn[id as usize] = d.burn;
            fuel[id as usize] = d.fuel;
        }
    }
    (burn, fuel)
}
