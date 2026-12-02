//! The debris a blast throws (P6, the user's playtest of the vertical slice): chips of the surface a round strikes,
//! flung out of the crater, bouncing and coming to rest, then gone.
//!
//! The JS at commit 2d9cd4d (js/systems/combat.js:209-218 `spawnDebris`, 250-260 `updateEffects`): up to 40 cubes a
//! blast, picked evenly among the voxels it removed and in their material's colour; each flies away from the blast's
//! middle at 3-9 m/s (± 1.5 m/s), up at 3-10 m/s plus 3 m/s × how much it lies above the middle, spins, falls at
//! 24 m/s², bounces off the ground keeping 0.3 of its fall and 0.55 of its glide, rests under 1 m/s, and lives
//! 5 s × 0.7-1.3; at most 500 in the world, the oldest go first. A chip that meets a face higher than 1.2 m over it
//! bounces back off it.
//!
//! The debris is for the eye: it does not hurt, and it does not come back into the world as voxels.

use bevy::prelude::*;
use serde::Deserialize;

/// The debris' values, `[debris]` in config/game.toml.
#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct DebrisCfg {
    /// Chips a blast throws at most, and in the world at most.
    pub per_blast: usize,
    /// See `per_blast`.
    pub max: usize,
    /// A chip's life, seconds, times `1 ± life_jitter`.
    pub life_s: f32,
    /// See `life_s`.
    pub life_jitter: f32,
    /// Speed away from the blast's middle, m/s (least, most), plus up to `jitter_v / 2` either way on each axis.
    pub out_v: [f32; 2],
    /// See `out_v`.
    pub jitter_v: f32,
    /// Speed up, m/s (least, most), plus `up_bonus` × how much the chip lies above the blast's middle (0 to 1).
    pub up_v: [f32; 2],
    /// See `up_v`.
    pub up_bonus: f32,
    /// Fall, m/s².
    pub gravity: f32,
    /// A chip's side, metres (least, most).
    pub size_m: [f32; 2],
    /// Spin, radians a second, either way at most.
    pub spin: f32,
    /// On the ground: the share of its fall it bounces back with, the share of its glide it keeps; under `rest_v` m/s
    /// of bounce it stays.
    pub bounce: f32,
    /// See `bounce`.
    pub friction: f32,
    /// See `bounce`.
    pub rest_v: f32,
    /// A face higher than this over a chip (metres) is a wall: the chip bounces back off it, keeping `wall_k` of its
    /// glide.
    pub wall_m: f32,
    /// See `wall_m`.
    pub wall_k: f32,
}

/// One chip in the air or at rest.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Chip {
    /// Where its middle is and how fast it goes, metres and m/s.
    pub pos: Vec3,
    /// See `pos`.
    pub vel: Vec3,
    /// Its turn about x and y, radians, and how fast it turns.
    pub rot: Vec2,
    /// See `rot`.
    pub spin: f32,
    /// Seconds it has left.
    pub life: f32,
    /// Its side, metres.
    pub size: f32,
    /// The material it came from (its colour).
    pub mat: u8,
    /// It lies still.
    pub rest: bool,
}

/// The debris in the world.
///
/// ```
/// use bevy::prelude::*;
/// use rustline::systems::debris::{Debris, DebrisCfg};
/// let cfg = DebrisCfg {
///     per_blast: 40, max: 500, life_s: 5.0, life_jitter: 0.3, out_v: [3.0, 9.0], jitter_v: 3.0, up_v: [3.0, 10.0],
///     up_bonus: 3.0, gravity: 24.0, size_m: [0.12, 0.35], spin: 6.0, bounce: 0.3, friction: 0.55, rest_v: 1.0,
///     wall_m: 1.2, wall_k: 0.4,
/// };
/// let mut d = Debris::new(1);
/// let gone: Vec<(IVec3, u8)> = (0..100).map(|i| (IVec3::new(i, 10, 0), 3)).collect();
/// d.spawn(&cfg, &gone, Vec3::new(12.0, 2.0, 0.0), 0.25);
/// assert_eq!(d.chips.len(), 34);
/// ```
#[derive(Resource, Clone, Debug, Default)]
pub struct Debris {
    /// The chips, oldest first.
    pub chips: Vec<Chip>,
    rng: u64,
}

impl Debris {
    /// No debris, its dice seeded with `seed`.
    pub fn new(seed: u64) -> Self {
        Self { chips: Vec::new(), rng: seed | 1 }
    }

    /// A number in [0, 1) (xorshift64*).
    fn roll(&mut self) -> f32 {
        let mut x = self.rng;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.rng = x;
        (x.wrapping_mul(0x2545_f491_4f6c_dd1d) >> 40) as f32 / (1u64 << 24) as f32
    }

    /// The chips of a blast at `centre` (metres) that removed `gone` (voxel coordinates and material, `voxel_m`
    /// metres a voxel): up to `per_blast`, picked evenly; the oldest go past `max`.
    pub fn spawn(&mut self, cfg: &DebrisCfg, gone: &[(IVec3, u8)], centre: Vec3, voxel_m: f32) {
        if gone.is_empty() || cfg.per_blast == 0 {
            return;
        }
        let step = gone.len().div_ceil(cfg.per_blast).max(1);
        for &(v, mat) in gone.iter().step_by(step) {
            let pos = (v.as_vec3() + Vec3::splat(0.5)) * voxel_m;
            let off = pos - centre;
            let len = off.length().max(1e-3);
            let dir = off / len;
            let r = [self.roll(), self.roll(), self.roll(), self.roll(), self.roll(), self.roll(), self.roll(), self.roll()];
            let f = cfg.out_v[0] + (cfg.out_v[1] - cfg.out_v[0]) * r[0];
            let vel = Vec3::new(
                dir.x * f + (r[1] - 0.5) * cfg.jitter_v,
                cfg.up_v[0] + (cfg.up_v[1] - cfg.up_v[0]) * r[2] + dir.y.max(0.0) * cfg.up_bonus,
                dir.z * f + (r[3] - 0.5) * cfg.jitter_v,
            );
            self.chips.push(Chip {
                pos,
                vel,
                rot: Vec2::new(r[4] * 3.0, r[5] * 3.0),
                spin: (r[6] - 0.5) * 2.0 * cfg.spin,
                life: cfg.life_s * (1.0 + cfg.life_jitter * (2.0 * r[7] - 1.0)),
                size: cfg.size_m[0] + (cfg.size_m[1] - cfg.size_m[0]) * r[0],
                mat,
                rest: false,
            });
        }
        if self.chips.len() > cfg.max {
            let over = self.chips.len() - cfg.max;
            self.chips.drain(..over);
        }
    }

    /// One step: every chip flies, turns, bounces and comes to rest on `ground(x, z)` (the top's height, metres);
    /// the spent ones go.
    pub fn step(&mut self, cfg: &DebrisCfg, ground: impl Fn(f32, f32) -> f32, dt: f32) {
        for c in &mut self.chips {
            c.life -= dt;
            if c.rest {
                continue;
            }
            c.vel.y -= cfg.gravity * dt;
            let next = c.pos + c.vel * dt;
            c.rot += Vec2::new(c.spin, c.spin * 0.7) * dt;
            let half = c.size * 0.5;
            let g = ground(next.x, next.z);
            if next.y - half < g {
                if g - (c.pos.y - half) > cfg.wall_m {
                    // A wall in the way: back off it, on its own side.
                    c.vel.x *= -cfg.wall_k;
                    c.vel.z *= -cfg.wall_k;
                    c.pos.y = next.y;
                    continue;
                }
                c.pos = Vec3::new(next.x, g + half, next.z);
                if c.vel.y < 0.0 {
                    c.vel.y *= -cfg.bounce;
                    c.vel.x *= cfg.friction;
                    c.vel.z *= cfg.friction;
                    c.spin *= 0.5;
                    if c.vel.y.abs() < cfg.rest_v {
                        c.rest = true;
                        c.vel = Vec3::ZERO;
                    }
                }
            } else {
                c.pos = next;
            }
        }
        self.chips.retain(|c| c.life > 0.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cfg() -> DebrisCfg {
        DebrisCfg {
            per_blast: 40,
            max: 500,
            life_s: 5.0,
            life_jitter: 0.3,
            out_v: [3.0, 9.0],
            jitter_v: 3.0,
            up_v: [3.0, 10.0],
            up_bonus: 3.0,
            gravity: 24.0,
            size_m: [0.12, 0.35],
            spin: 6.0,
            bounce: 0.3,
            friction: 0.55,
            rest_v: 1.0,
            wall_m: 1.2,
            wall_k: 0.4,
        }
    }

    /// A crater's worth of removed voxels round (40, 8, 40), 25 cm each: a half ball of radius 6.
    fn crater() -> Vec<(IVec3, u8)> {
        let mut v = Vec::new();
        for z in 34..=46 {
            for y in 2..=8 {
                for x in 34..=46 {
                    if IVec3::new(x - 40, y - 8, z - 40).length_squared() <= 36 {
                        v.push((IVec3::new(x, y, z), 7));
                    }
                }
            }
        }
        v
    }

    #[test]
    fn a_blast_throws_its_chips_up_and_away_from_its_middle() {
        let c = cfg();
        let mut d = Debris::new(3);
        let centre = Vec3::new(40.5, 8.5, 40.5) * 0.25;
        d.spawn(&c, &crater(), centre, 0.25);
        assert!(d.chips.len() <= c.per_blast && d.chips.len() >= c.per_blast / 2, "{}", d.chips.len());
        for ch in &d.chips {
            assert!(ch.vel.y >= c.up_v[0], "up: {}", ch.vel.y);
            let out = (ch.pos - centre).xz().normalize_or_zero().dot(ch.vel.xz());
            assert!(out > -c.jitter_v, "away from the middle: {out}");
            assert_eq!(ch.mat, 7, "the material it came from");
            assert!((c.size_m[0]..=c.size_m[1]).contains(&ch.size));
        }
    }

    #[test]
    fn chips_land_on_the_ground_rest_and_are_gone_after_their_life() {
        let c = cfg();
        let mut d = Debris::new(5);
        d.spawn(&c, &crater(), Vec3::new(10.1, 2.1, 10.1), 0.25);
        let ground = |_: f32, _: f32| 1.0;
        let mut t = 0.0;
        while t < 3.0 {
            d.step(&c, ground, 1.0 / 60.0);
            t += 1.0 / 60.0;
        }
        assert!(!d.chips.is_empty());
        for ch in &d.chips {
            assert!(ch.rest, "at rest after 3 s");
            assert!((ch.pos.y - (1.0 + ch.size * 0.5)).abs() < 1e-4, "on the ground: {}", ch.pos.y);
        }
        while t < c.life_s * (1.0 + c.life_jitter) + 0.1 {
            d.step(&c, ground, 1.0 / 60.0);
            t += 1.0 / 60.0;
        }
        assert!(d.chips.is_empty(), "gone after their life");
    }

    #[test]
    fn the_world_keeps_the_newest_chips_up_to_its_cap() {
        let mut c = cfg();
        c.max = 50;
        let mut d = Debris::new(9);
        for _ in 0..3 {
            d.spawn(&c, &crater(), Vec3::new(10.0, 2.0, 10.0), 0.25);
        }
        assert_eq!(d.chips.len(), 50);
    }

    #[test]
    fn a_chip_bounces_back_off_a_wall() {
        let c = cfg();
        let mut d = Debris::new(1);
        d.chips.push(Chip { pos: Vec3::new(4.9, 1.2, 0.0), vel: Vec3::new(6.0, 0.0, 0.0), rot: Vec2::ZERO, spin: 0.0, life: 5.0, size: 0.2, mat: 1, rest: false });
        // A wall 4 m high from x = 5.
        let ground = |x: f32, _: f32| if x >= 5.0 { 5.0 } else { 1.0 };
        d.step(&c, ground, 1.0 / 30.0);
        assert!(d.chips[0].vel.x < 0.0, "back off the wall: {}", d.chips[0].vel.x);
        assert!(d.chips[0].pos.x < 5.0, "on its own side");
    }
}
