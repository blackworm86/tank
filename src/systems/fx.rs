//! Smoke, flames and sparks (P6, the director's playtest; js/particles.js, js/systems/combat.js blastFx and
//! js/fire.js @1f3bb8a). A puff is born where a shell bursts, a fire ticks or a building's dust rises, and lives a
//! second or a few: a flash flares and fades, smoke swells, rises with an easing and drifts with the wind, a tongue
//! of flame licks up and dies, a spark wanders up and goes out red. Visual only: nothing here touches the rules.
//!
//! The puffs are simulated here and turned into sprites (place, size, colour, alpha, blend) by the formulas of
//! js/particles.js drawParticles; the presentation only draws the sprites.

use bevy::math::{Vec2, Vec3};
use serde::Deserialize;

use super::fire::Fire;

/// The effects' numbers, `[fx]` in config/game.toml (config.js fx_* @1f3bb8a).
#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct FxCfg {
    /// Puffs alive at most (js/particles.js: 3 000 smoke and 4 000 fire sprites).
    pub max: usize,
    /// The wind that carries smoke and flames, metres a second (x, z).
    pub wind: [f32; 2],
    /// How thick a puff of smoke is, and a fire's black smoke.
    pub smoke_alpha: f32,
    /// See `smoke_alpha`.
    pub black_smoke: f32,
    /// Sparks from fires and blasts, times.
    pub embers: f32,
    /// Flames' size, times; the glow round them.
    pub flame_size: f32,
    /// See `flame_size`.
    pub glow: f32,
    /// Fires closer than this, metres, are drawn as one blaze.
    pub fire_cluster_m: f32,
    /// With more fires than this, each fire's tick sends fewer puffs (js/fire.js: 40).
    pub fire_puffs: f32,
    /// A round's burst is drawn at least this share of the gun's blast (an AP or incendiary round digs little but
    /// still flares).
    pub blast_min_k: f32,
}

/// What a puff is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// A fireball: a hot core and a wide glow.
    Flash,
    /// A billow of smoke or dust.
    Smoke,
    /// A tongue of flame.
    Flame,
    /// A spark.
    Ember,
}

/// One puff.
#[derive(Clone, Debug, PartialEq)]
pub struct Puff {
    /// What it is.
    pub kind: Kind,
    /// Where it was born, metres.
    pub at: Vec3,
    /// Its age (below 0: not born yet) and its life, seconds.
    pub t: f32,
    /// See `t`.
    pub life: f32,
    /// Its size, metres, and how far it rises over its life.
    pub s: f32,
    /// See `s`.
    pub rise: f32,
    /// Its colour, sRGB 0xRRGGBB (a flash's own glow when not 0).
    pub col: u32,
    /// Smoke lit orange from below while it is low (a fire's), 0-1.
    pub heat: f32,
    /// A spark's sideways speed, m/s.
    pub v: Vec2,
}

/// A sprite to draw: a square facing the camera.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sprite {
    /// Its middle, metres, and its side.
    pub at: Vec3,
    /// See `at`.
    pub size: f32,
    /// Linear colour and alpha.
    pub rgba: [f32; 4],
    /// Added to what is behind (flames, sparks) rather than laid over it (smoke).
    pub add: bool,
}

/// js/particles.js FLAME_RAMP: white-yellow, orange, deep red, gone.
const FLAME_RAMP: [[f32; 3]; 5] = [[1.0, 0.96, 0.78], [1.0, 0.72, 0.28], [1.0, 0.42, 0.08], [0.62, 0.12, 0.03], [0.2, 0.04, 0.02]];

/// A flame's colour `k` of the way through its life.
///
/// ```
/// use rustline::systems::fx::flame_col;
/// assert_eq!(flame_col(0.0), [1.0, 0.96, 0.78]);
/// assert!(flame_col(0.9)[1] < 0.2, "deep red at the end");
/// ```
pub fn flame_col(k: f32) -> [f32; 3] {
    let x = k.clamp(0.0, 0.999) * (FLAME_RAMP.len() - 1) as f32;
    let (i, f) = (x as usize, x.fract());
    let (a, b) = (FLAME_RAMP[i], FLAME_RAMP[i + 1]);
    [a[0] + (b[0] - a[0]) * f, a[1] + (b[1] - a[1]) * f, a[2] + (b[2] - a[2]) * f]
}

/// An sRGB colour as linear rgb.
fn rgb(c: u32) -> [f32; 3] {
    let l = |v: u32| {
        let s = (v & 255) as f32 / 255.0;
        if s <= 0.04045 { s / 12.92 } else { ((s + 0.055) / 1.055).powf(2.4) }
    };
    [l(c >> 16), l(c >> 8), l(c)]
}

/// A hash of a place, 0-1 (js/particles.js pfxHash): each puff and fire its own phase.
fn hash(x: f32, z: f32) -> f32 {
    let s = (x * 12.9898 + z * 78.233).sin() * 43_758.547;
    s - s.floor()
}

/// The puffs alive and their dice.
#[derive(bevy::prelude::Resource, Clone, Debug, Default)]
pub struct Fx {
    /// The puffs.
    pub puffs: Vec<Puff>,
    rng: u32,
    /// The effects' clock, seconds.
    pub t: f32,
}

impl Fx {
    /// No puffs; the dice from `seed`.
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

    /// A die in [-0.5, 0.5).
    fn half(&mut self) -> f32 {
        self.roll() - 0.5
    }

    /// Adds a puff, while there are fewer than `max`.
    fn push(&mut self, cfg: &FxCfg, p: Puff) {
        if self.puffs.len() < cfg.max {
            self.puffs.push(p);
        }
    }

    /// A smoke puff (js state.fx kind 'smoke').
    #[allow(clippy::too_many_arguments)]
    fn smoke(&mut self, cfg: &FxCfg, at: Vec3, t: f32, life: f32, s: f32, rise: f32, col: u32, heat: f32) {
        self.push(cfg, Puff { kind: Kind::Smoke, at, t, life, s, rise, col, heat, v: Vec2::ZERO });
    }

    /// A shell bursts at `at` with a blast of `r` metres (js/systems/combat.js blastFx): a fireball, a brown billow,
    /// a dark column that lingers, a hot core of flame and a spray of sparks.
    pub fn blast(&mut self, cfg: &FxCfg, at: Vec3, r: f32) {
        self.push(cfg, Puff { kind: Kind::Flash, at, t: 0.0, life: 0.28, s: r * 1.3, rise: 0.0, col: 0, heat: 0.0, v: Vec2::ZERO });
        for i in 0..5 {
            let p = at + Vec3::new(self.half() * r, self.roll(), self.half() * r);
            let (life, rise) = (1.6 + self.roll(), 3.0 + self.roll() * 2.0);
            self.smoke(cfg, p, -(i as f32) * 0.05, life, 0.8 + r * 0.4, rise, if i % 2 == 1 { 0x6f6259 } else { 0x8a7b6c }, 0.0);
        }
        for i in 0..3 {
            let p = at + Vec3::new(self.half() * r * 0.5, 0.5, self.half() * r * 0.5);
            let life = 3.2 + self.roll();
            self.smoke(cfg, p, -0.1 - i as f32 * 0.12, life, 0.7 + r * 0.4, 4.5 + r, 0x221d1a, 0.7);
        }
        for i in 0..4 {
            let p = at + Vec3::new(self.half() * r * 0.6, 0.2, self.half() * r * 0.6);
            let life = 0.45 + self.roll() * 0.2;
            self.push(cfg, Puff { kind: Kind::Flame, at: p, t: -(i as f32) * 0.03, life, s: 0.4 + r * 0.3, rise: 1.5 + r * 0.6, col: 0xffa030, heat: 0.0, v: Vec2::ZERO });
        }
        let n = ((4.0 + r * 4.0).min(18.0) * cfg.embers).round() as usize;
        for _ in 0..n {
            let a = self.roll() * std::f32::consts::TAU;
            let v = 2.0 + self.roll() * 4.0 * r.min(2.0);
            let (life, s, rise) = (0.5 + self.roll() * 0.7, 0.1 + self.roll() * 0.07, 1.5 + self.roll() * 3.0);
            self.push(cfg, Puff { kind: Kind::Ember, at: at + Vec3::Y * 0.3, t: 0.0, life, s, rise, col: 0, heat: 0.0, v: Vec2::new(a.cos(), a.sin()) * v });
        }
    }

    /// A fire ticked at `at`, one of `n` burning (js/fire.js updateFires): a tongue of flame, thick black smoke rising
    /// high and lit orange from below, now and then a spark; fewer of each when many fires burn.
    pub fn fire_tick(&mut self, cfg: &FxCfg, at: Vec3, n: usize) {
        let p = (cfg.fire_puffs / n.max(1) as f32).min(1.0);
        if self.roll() < p {
            let q = at + Vec3::new(self.half() * 0.4, 0.2, self.half() * 0.4);
            let col = if self.roll() < 0.5 { 0xff7a1a } else { 0xffb030 };
            self.push(cfg, Puff { kind: Kind::Flame, at: q, t: 0.0, life: 0.7, s: 0.45, rise: 2.2, col, heat: 0.0, v: Vec2::ZERO });
        }
        if self.roll() < p * 0.8 {
            let q = at + Vec3::new(self.half() * 0.8, 1.2, self.half() * 0.8);
            let (life, s, rise) = (4.5 + self.roll() * 2.5, 1.0 + self.roll() * 0.7, 7.0 + self.roll() * 4.0);
            let col = if self.roll() < 0.5 { 0x141110 } else { 0x1e1916 };
            self.smoke(cfg, q, 0.0, life, s, rise, col, 1.0);
        }
        if self.roll() < p * 0.35 * cfg.embers {
            let q = at + Vec3::new(self.half() * 0.6, 0.3, self.half() * 0.6);
            let (life, s, rise) = (1.0 + self.roll() * 1.2, 0.09 + self.roll() * 0.06, 2.5 + self.roll() * 2.5);
            let v = Vec2::new(self.half() * 0.8, self.half() * 0.8);
            self.push(cfg, Puff { kind: Kind::Ember, at: q, t: 0.0, life, s, rise, col: 0, heat: 0.0, v });
        }
    }

    /// Dust rises where a building gives way (js/structs.js: a grey-brown billow that swells and settles).
    pub fn dust(&mut self, cfg: &FxCfg, at: Vec3) {
        let (life, s) = (1.4 + self.roll(), 0.9 + self.roll() * 0.8);
        let t = -self.roll() * 0.2;
        self.smoke(cfg, at, t, life, s, 1.2, 0x9a8e80, 0.0);
    }

    /// Ages every puff by `dt`; the ones past their life go.
    pub fn step(&mut self, dt: f32) {
        self.t += dt;
        for p in &mut self.puffs {
            p.t += dt;
        }
        self.puffs.retain(|p| p.t < p.life);
    }

    /// The sprites of the puffs born (js/particles.js drawParticles), into `out`.
    pub fn sprites(&self, cfg: &FxCfg, out: &mut Vec<Sprite>) {
        let w = Vec3::new(cfg.wind[0], 0.0, cfg.wind[1]);
        for f in self.puffs.iter().filter(|f| f.t >= 0.0) {
            let k = (f.t / f.life).clamp(0.0, 1.0);
            let h = hash(f.at.x, f.at.z);
            match f.kind {
                Kind::Flash => {
                    let c = flame_col(k * 0.9);
                    let e = (1.0 - k).powf(1.4);
                    let sz = f.s * (0.9 + k * 1.1) * 1.6;
                    let at = f.at + Vec3::Y * k * f.s * 0.3;
                    let g = cfg.glow;
                    out.push(Sprite { at, size: sz * 2.2, rgba: [c[0] * 0.55 * g, c[1] * 0.4 * g, c[2] * 0.3 * g, e * 0.6], add: true });
                    out.push(Sprite { at, size: sz, rgba: [c[0], c[1], c[2], e], add: true });
                    out.push(Sprite { at: f.at, size: sz * 0.45, rgba: [1.0, 0.98, 0.9, e * e], add: true });
                }
                Kind::Ember => {
                    let c = flame_col(0.2 + k * 0.7);
                    let t = f.t;
                    let wob = Vec3::new((t * 7.0 + h * 6.28).sin(), 0.0, (t * 6.0 + h * 6.28).cos()) * 0.25;
                    let y = f.rise * (1.0 - (1.0 - k) * (1.0 - k));
                    let at = f.at + Vec3::new(f.v.x, 0.0, f.v.y) * t + wob + w * t * 0.6 + Vec3::Y * y;
                    let tw = 0.7 + 0.3 * (t * 30.0 + h * 31.4).sin();
                    out.push(Sprite { at, size: f.s * (1.0 - k * 0.5), rgba: [c[0] * 1.2, c[1] * 1.1, c[2], (1.0 - k) * tw], add: true });
                }
                Kind::Flame => {
                    let up = f.rise * (k * 0.6 + k * k * 0.2);
                    let wd = f.s * cfg.flame_size * 1.7 * (1.1 - k * 0.5);
                    let c = flame_col(k * 0.8);
                    let at = f.at + w * f.t * 0.3 + Vec3::Y * (up + wd * 0.3);
                    out.push(Sprite { at, size: wd * 1.4, rgba: [c[0], c[1], c[2], (k * 8.0).min(1.0) * (1.0 - k * k)], add: true });
                }
                Kind::Smoke => {
                    let c = rgb(f.col);
                    let ease = 1.0 - (1.0 - k) * (1.0 - k);
                    let sz = f.s * (0.8 + ease * 1.6) * 1.5;
                    let thick = if f.heat > 0.0 { cfg.black_smoke } else { cfg.smoke_alpha };
                    let a = (k / 0.1).min(1.0) * (1.0 - k).powf(1.3) * thick;
                    let dr = f.t * (0.4 + k * 1.6);
                    let churn = Vec3::new((f.t * 0.9 + h * 18.8).sin(), 0.0, (f.t * 0.8 + h * 12.6).cos()) * 0.3 * k;
                    let at = f.at + w * dr + churn + Vec3::Y * f.rise * ease;
                    let lit = f.heat * (1.0 - k * 2.2).max(0.0).powi(2);
                    let rgba = [c[0] + lit * 0.6, c[1] + lit * 0.27, c[2] + lit * 0.06, a];
                    out.push(Sprite { at, size: sz, rgba, add: false });
                }
            }
        }
    }

    /// The flames of the fires burning at time `now` (js/fxfire.js fxfDraw): fires closer than `fire_cluster_m` burn
    /// as one blaze, a few flickering tongues of different phases and sizes round their middle; a patch of ground
    /// grows in its first seconds and dies down in its last.
    pub fn fire_sprites(cfg: &FxCfg, fires: &[Fire], now: f32, out: &mut Vec<Sprite>) {
        let cs = cfg.fire_cluster_m.max(0.5);
        let mut clusters: Vec<(i64, Vec3, f32, usize)> = Vec::new();
        for f in fires {
            let life = if f.voxel.is_none() { ((f.until - now) / 2.0).min(1.0).min(0.25 + (now - f.t0).max(0.0) / 1.8).max(0.0) } else { 1.0 };
            if life <= 0.05 {
                continue;
            }
            let key = ((f.at.x / cs).floor() as i64) << 32 | (((f.at.z / cs).floor() as i64) & 0xFFFF_FFFF);
            match clusters.iter_mut().find(|c| c.0 == key) {
                Some(c) => {
                    c.1 += f.at * life;
                    c.2 += life;
                    c.3 += 1;
                }
                None => clusters.push((key, f.at * life, life, 1)),
            }
        }
        for (_, sum, w, n) in clusters {
            let at = sum / w;
            let h = hash(at.x, at.z);
            let big = (0.75 + 0.6 * h) * cfg.flame_size * w.sqrt().min(2.0);
            let wob = 0.85 + 0.15 * (now * 11.0 + h * 40.0).sin();
            out.push(Sprite { at: at + Vec3::Y * 0.6 * big, size: 3.0 * big * cfg.glow, rgba: [0.55 * wob, 0.2 * wob, 0.04, 0.5], add: true });
            for j in 0..n.clamp(2, 4) {
                let ph = (h + j as f32 * 0.37).fract();
                let lick = (now * (2.3 + ph) + ph * 6.28).fract();
                let c = flame_col(lick * 0.7);
                let r = 0.35 * big;
                let side = Vec3::new((ph * 6.28).cos() * r, 0.0, (ph * 6.28).sin() * r);
                let at = at + side + Vec3::new(cfg.wind[0], 0.0, cfg.wind[1]) * lick * 0.3 + Vec3::Y * (0.3 + lick * 1.6) * big;
                let a = (lick * 6.0).min(1.0) * (1.0 - lick * lick);
                out.push(Sprite { at, size: (1.2 - lick * 0.5) * big, rgba: [c[0], c[1], c[2], a], add: true });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cfg() -> FxCfg {
        FxCfg { max: 100, wind: [0.7, 0.35], smoke_alpha: 0.62, black_smoke: 0.85, embers: 1.0, flame_size: 1.0, glow: 1.0, fire_cluster_m: 3.0, fire_puffs: 40.0, blast_min_k: 0.35 }
    }

    #[test]
    fn a_blast_flares_billows_and_sparks_then_everything_goes() {
        // Arrange
        let c = cfg();
        let mut fx = Fx::new(5);
        // Act
        fx.blast(&c, Vec3::new(10.0, 2.0, 10.0), 2.1);
        let born = fx.puffs.len();
        let kinds = [Kind::Flash, Kind::Smoke, Kind::Flame, Kind::Ember].map(|k| fx.puffs.iter().filter(|p| p.kind == k).count());
        for _ in 0..600 {
            fx.step(1.0 / 60.0);
        }
        // Assert: 1 flash, 8 smoke, 4 flames, 12 sparks (4 + 2.1 x 4, rounded), all gone within 10 s.
        assert_eq!(kinds, [1, 8, 4, 12]);
        assert_eq!(born, 25);
        assert!(fx.puffs.is_empty());
    }

    #[test]
    fn smoke_fades_in_swells_rises_with_the_wind_and_fades_out() {
        let c = cfg();
        let mut fx = Fx::new(1);
        fx.smoke(&c, Vec3::ZERO, 0.0, 4.0, 1.0, 6.0, 0x141110, 0.0);
        let at = |fx: &Fx| {
            let mut s = Vec::new();
            fx.sprites(&c, &mut s);
            s[0]
        };
        let a = at(&fx);
        for _ in 0..120 {
            fx.step(1.0 / 60.0);
        }
        let b = at(&fx);
        assert_eq!(a.rgba[3], 0.0, "born clear");
        assert!(b.rgba[3] > 0.2 && b.size > a.size && b.at.y > 2.0 && b.at.x > 0.5, "{b:?}");
        assert!(!b.add, "smoke lies over what is behind it");
    }

    #[test]
    fn puffs_stop_at_the_cap() {
        let c = FxCfg { max: 10, ..cfg() };
        let mut fx = Fx::new(9);
        for _ in 0..5 {
            fx.blast(&c, Vec3::ZERO, 2.0);
        }
        assert_eq!(fx.puffs.len(), 10);
    }
}
