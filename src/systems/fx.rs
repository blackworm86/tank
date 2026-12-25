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
use crate::world::VoxelMap;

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
    /// The glow round flashes, times.
    pub glow: f32,
    /// Fires closer than this, metres, are drawn as one blaze.
    pub fire_cluster_m: f32,
    /// With more fires than this, each fire's tick sends fewer puffs (js/fire.js: 40).
    pub fire_puffs: f32,
    /// A round's burst is drawn at least this share of the gun's blast (an AP or incendiary round digs little but
    /// still flares).
    pub blast_min_k: f32,
    /// The glow of what is brighter than white (fx_bloom, js/post.js): the bloom's gain; 0 draws straight to the
    /// screen, without the bloom and its soft shoulder.
    pub bloom: f32,
    /// How bright a pixel must be to glow (fx_bloom_threshold).
    pub bloom_threshold: f32,
    /// Seconds a tracer is on screen; its head flies the path in the first 1/2.2 of them, then it fades
    /// (fx_tracer_life).
    pub tracer_life: f32,
    /// The streak's length, share of the path (fx_tracer_len), and its shortest, metres (fx_tracer_min_m).
    pub tracer_len: f32,
    /// See `tracer_len`.
    pub tracer_min_m: f32,
    /// The glow's width in pixels at any zoom; the white-hot core is 35 % of it (fx_tracer_px).
    pub tracer_px: f32,
    /// How much brighter than white a tracer burns, so it blooms (fx_tracer_hdr).
    pub tracer_hdr: f32,
    /// The coax's tracers (the director, 2026-12-19: «i suoi proiettili sono difficili da vedere»): how fast they fly
    /// on screen, metres a second (fx_coax_speed; the hit is the battle's, at once: only the picture is slower).
    #[serde(default = "coax_speed")]
    pub coax_speed: f32,
    /// Seconds a coax tracer takes to fade where it struck (fx_coax_fade_s).
    #[serde(default = "coax_fade_s")]
    pub coax_fade_s: f32,
    /// A coax tracer's shortest streak, metres (fx_coax_len_m).
    #[serde(default = "coax_len_m")]
    pub coax_len_m: f32,
    /// A coax tracer's glow, pixels wide (fx_coax_px).
    #[serde(default = "coax_px")]
    pub coax_px: f32,
    /// A coax round that is not a tracer round, its brightness against one that is (fx_coax_ball).
    #[serde(default = "coax_ball")]
    pub coax_ball: f32,
    /// The spark where a coax round strikes a man or a hull: its size, metres, and its life, seconds
    /// (fx_coax_spark_m, fx_coax_spark_s).
    #[serde(default = "coax_spark_m")]
    pub coax_spark_m: f32,
    /// See `coax_spark_m`.
    #[serde(default = "coax_spark_s")]
    pub coax_spark_s: f32,
    /// The coax's drawn bullets a second (fx_coax_bullets_s): each round the battle fires is drawn as about this
    /// many times its interval, one at least (a streak a round left the screen almost empty at a round every
    /// 0.23 s; the rate grows with the coax's level since 2026-12-23). The hit and the damage stay the battle's, one
    /// a round.
    #[serde(default = "coax_bullets_s")]
    pub coax_bullets_s: f32,
    /// How far round the round's end the drawn bullets land, metres (fx_coax_jitter_m).
    #[serde(default = "coax_jitter_m")]
    pub coax_jitter_m: f32,
    /// The weapon a dead man drops (data/base/rules/effects.toml `drop_*`; src/presentation/dropped_weapon.rs).
    #[serde(default)]
    pub drop: crate::presentation::dropped_weapon::DropCfg,
    /// The flickering light a fire or a blast throws on the ground and the models (fire_light).
    pub fire_light: f32,
    /// How much a flame dims what is behind it, so it still reads on pale sand (fx_fire_occlude; 0: pure glow).
    pub fire_occlude: f32,
    /// The chance a bullet that strikes the ground or a wall throws a puff of what it struck (fx_bullet_puff).
    pub bullet_puff: f32,
    /// The dust ring a high-explosive burst throws along the ground, times its blast radius; 0 none (fx_he_ring).
    pub he_ring: f32,
    /// Seconds a rocket's smoke trail lingers (fx_rocket_smoke).
    pub rocket_smoke: f32,
    /// The materials a bullet strikes sparks and grey grit from (js bulletPuff `hard`: stone and metal), by name.
    pub puff_hard: Vec<String>,
    /// The ones it splinters with a small puff of their colour (js bulletPuff `soft`: wood, sandbags, grass).
    pub puff_soft: Vec<String>,
    /// The spray of a round in the water, times (js fx_water: 0 still throws the JS's six drops).
    pub water: f32,
}

// The coax tracers' defaults, the same as data/base/rules/fire.toml (a config without them keeps this look).
fn coax_speed() -> f32 {
    120.0
}
fn coax_fade_s() -> f32 {
    0.1
}
fn coax_len_m() -> f32 {
    2.6
}
fn coax_px() -> f32 {
    6.0
}
fn coax_ball() -> f32 {
    0.85
}
fn coax_spark_m() -> f32 {
    0.4
}
fn coax_spark_s() -> f32 {
    0.1
}
fn coax_bullets_s() -> f32 {
    13.0
}
fn coax_jitter_m() -> f32 {
    0.35
}

/// What a bullet struck, for its puff (js/systems/combat.js bulletPuff).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Struck {
    /// Stone or metal: a spark or two and a grey puff of grit.
    Hard,
    /// Wood, sandbags, grass: a small puff of its colour, sRGB 0xRRGGBB.
    Soft(u32),
    /// Earth, sand and the rest: a puff of its own colour.
    Ground(u32),
}

/// What a round is, for its burst (js/systems/combat.js impactFx; the colours of `ROUND_COL`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Round {
    /// High explosive: a dust ring off the ground and a hotter, wider flash.
    He,
    /// Armour piercing: a white flash and metal sparks, almost no fire.
    Ap,
    /// Splinters: a wide flat ring of sparks and grey dust.
    Frag,
    /// A shaped charge: a narrow jet of fire forward.
    Heat,
    /// An incendiary: nothing more than the blast's own fire (it lights what burns).
    Fire,
}

/// What a round leaves behind it in flight (js/systems/combat.js projFamily, projTrail).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trail {
    /// A shell or a small round: nothing of its own.
    Shell,
    /// A rocket: a thick lasting trail and sparks off the motor.
    Rocket,
    /// A rocket of the salvo: a pale trail.
    Salvo,
    /// A smoke canister.
    Canister,
    /// A launched or thrown grenade.
    Grenade,
    /// A howitzer's or a mortar's shell.
    Howitzer,
    /// The gas cannon's gas round (sheet m50): a thin glowing green wisp and green sparks.
    Gas,
}

/// The gun's muzzle (sheets m32-m44): its forward tongues' spacing, times the muzzle's size, metres, and colour; the
/// smoke ring's puffs and radius, times the muzzle's size.
const MUZZLE_TONGUE_M: f32 = 0.45;
/// See [`MUZZLE_TONGUE_M`].
const COL_MUZZLE: u32 = 0xff_d070;
/// See [`MUZZLE_TONGUE_M`].
const MUZZLE_RING_PUFFS: usize = 8;
/// See [`MUZZLE_TONGUE_M`].
const MUZZLE_RING_R: f32 = 0.35;
/// A big high-explosive burst's black column, puffs; then its crater's smoke, puffs one every so many seconds.
pub const HE_BLACK_PUFFS: usize = 4;
/// See [`HE_BLACK_PUFFS`].
pub const HE_CRATER_PUFFS: usize = 5;
/// See [`HE_BLACK_PUFFS`].
pub const HE_CRATER_EVERY_S: f32 = 0.9;
/// See [`HE_BLACK_PUFFS`]: the column's colour and the crater smoke's.
pub const HE_BLACK_COL: u32 = 0x2a_2622;
/// See [`HE_BLACK_PUFFS`].
pub const HE_CRATER_COL: u32 = 0x6a_645c;

/// ROUND_COL of js/systems/combat.js: each type's burst.
const COL_HE: u32 = 0xffa040;
/// See [`COL_HE`].
const COL_AP: u32 = 0xcfe8ff;
/// See [`COL_HE`].
const COL_HEAT: u32 = 0xffc070;
/// js impactFx: the ground's colour when the burst finds none under it.
pub const GROUND_COL: u32 = 0x8a7b6c;
/// js waterSplash: the drops' white.
pub const SPRAY_COL: u32 = 0xe6eef0;

/// The lights the blasts and fires throw at most (js/particles.js: four pooled point lights).
pub const LAMPS: usize = 4;

/// A light a blast or a fire throws this frame (js/particles.js PFX.lights).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lamp {
    /// Where it is, metres.
    pub at: Vec3,
    /// Its strength, times `fire_light`.
    pub k: f32,
    /// How far it reaches, metres.
    pub range: f32,
}

/// What a puff is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// A fireball: a hot core and a wide glow.
    Flash,
    /// A billow of smoke or dust.
    Smoke,
    /// A spark.
    Ember,
    /// A drop of water thrown up (js fxplus.js `spray`): `rise` is its speed up, m/s, `v` sideways; it falls as the
    /// JS draws it (4.9 t²) and thins to mist.
    Spray,
    /// A low veil of dust blown out over the ground (the hovertank's air, src/presentation/hover_fx.rs): it runs out at
    /// `v`, slowing to a stop over its life, widens and thins without rising more than `rise`; `heat` is its opacity.
    Veil,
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
    /// Its spin, radians (a puff of smoke turns slowly as it rises).
    pub rot: f32,
    /// The glow of a fire under a puff of smoke, lighting its belly, 0-1 (drawn by the smoke's shader).
    pub heat: f32,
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

/// A hash of a place, 0-1 (js/particles.js pfxHash): each puff and fire its own phase.
fn hash(x: f32, z: f32) -> f32 {
    let s = (x * 12.9898 + z * 78.233).sin() * 43_758.547;
    s - s.floor()
}

/// A blast of this radius, metres, has the full fireball and smoke (a bigger one more, a smaller one less).
pub const BLAST_R_FULL: f32 = 2.2;
/// How long a blast's fireball burns and swells, seconds; its smoke lives on after it (see [`blast_life`]).
pub const BLAST_FIRE_S: f32 = 3.0;
/// The seconds a full blast's smoke goes on rising and thinning after its fireball.
pub const BLAST_SMOKE_S: f32 = 7.0;

/// How big a blast of radius `r` is against a full one ([`BLAST_R_FULL`]), within 0.35-1.6.
///
/// ```
/// use rustline::systems::fx::blast_k;
/// assert_eq!(blast_k(2.2), 1.0);
/// assert_eq!(blast_k(0.1), 0.35);
/// ```
pub fn blast_k(r: f32) -> f32 {
    (r / BLAST_R_FULL).clamp(0.35, 1.6)
}

/// How long a blast of radius `r` is drawn, seconds: its fireball, then its smoke rising and thinning for longer the
/// bigger it was (the director, 2026-12-17: the smoke must «dissolversi col tempo, in base a quanto fumo viene
/// generato», not vanish at once). presentation/plumes.rs draws it from the mark.
///
/// ```
/// use rustline::systems::fx::blast_life;
/// assert!(blast_life(2.2) > 9.0 && blast_life(0.5) < blast_life(2.2));
/// ```
pub fn blast_life(r: f32) -> f32 {
    BLAST_FIRE_S + BLAST_SMOKE_S * blast_k(r)
}
/// How long a blast lights its surroundings, seconds (its old fireball's flash half-life, 0.28 / 2 s doubled).
const BLAST_FLASH_S: f32 = 0.3;
/// A flamethrower's stream is drawn while it was fed within this many seconds.
pub const JET_HOLD: f32 = 0.15;

/// A shell's burst, for its fireball and smoke (presentation/plumes.rs `blast`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BlastMark {
    /// Where, metres.
    pub at: Vec3,
    /// Its blast's radius, metres.
    pub r: f32,
    /// When, on the effects' clock.
    pub t: f32,
}

/// A flamethrower's stream, for its look (presentation/plumes.rs `jet`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct JetMark {
    /// The nozzle, and where the stream comes down, metres.
    pub from: Vec3,
    /// See `from`.
    pub to: Vec3,
    /// When it was last fed, on the effects' clock.
    pub t: f32,
}

/// The puffs alive and their dice.
#[derive(bevy::prelude::Resource, Clone, Debug, Default)]
pub struct Fx {
    /// The puffs.
    pub puffs: Vec<Puff>,
    rng: u32,
    /// The effects' clock, seconds.
    pub t: f32,
    /// The bursts still drawn ([`blast_life`] seconds each).
    pub blasts: Vec<BlastMark>,
    /// The flamethrowers' streams fed in the last [`JET_HOLD`] seconds.
    pub jets: Vec<JetMark>,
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

    /// A flash of `s` metres living `life` seconds, tinted by `col` when not 0 (js state.fx kind 'flash').
    pub fn flash(&mut self, cfg: &FxCfg, at: Vec3, life: f32, s: f32, col: u32) {
        self.push(cfg, Puff { kind: Kind::Flash, at, t: 0.0, life, s, rise: 0.0, col, heat: 0.0, v: Vec2::ZERO });
    }

    /// A gun fires at `at`, a muzzle of size `s` (js/systems/combat.js muzzle: the tank's gun 1.3): a short flash and
    /// a pale puff of smoke.
    pub fn muzzle(&mut self, cfg: &FxCfg, at: Vec3, s: f32) {
        self.flash(cfg, at, 0.09, s * 0.6, 0);
        self.smoke(cfg, at, 0.0, 0.9, s * 0.7, 1.2, 0xb8ab9c, 0.0);
    }

    /// The gun's shot along `dir` (flat, unit) at `at`, a muzzle of size `s` (sheets m32-m44, on top of
    /// [`Self::muzzle`]): the flash thrown forward in two smaller tongues, and a ring of smoke round the muzzle,
    /// across the barrel, that spreads as it fades.
    pub fn muzzle_ring(&mut self, cfg: &FxCfg, at: Vec3, dir: Vec2, s: f32) {
        let fwd = Vec3::new(dir.x, 0.0, dir.y);
        for k in 1..=2 {
            let p = at + fwd * s * MUZZLE_TONGUE_M * k as f32;
            self.push(cfg, Puff { kind: Kind::Flash, at: p, t: 0.0, life: 0.07, s: s * (0.5 - 0.15 * k as f32), rise: 0.0, col: COL_MUZZLE, heat: 0.0, v: Vec2::ZERO });
        }
        let side = Vec3::new(dir.y, 0.0, -dir.x);
        for i in 0..MUZZLE_RING_PUFFS {
            let a = i as f32 / MUZZLE_RING_PUFFS as f32 * std::f32::consts::TAU;
            let off = (side * a.cos() + Vec3::Y * a.sin()) * s * MUZZLE_RING_R;
            let (life, size) = (0.8 + self.roll() * 0.4, s * 0.32);
            self.push(cfg, Puff { kind: Kind::Smoke, at: at + fwd * s * 0.4 + off, t: 0.0, life, s: size, rise: 0.4, col: 0xc8_bfb2, heat: 0.0, v: Vec2::new(off.x, off.z) * 2.0 });
        }
    }

    /// A shell bursts at `at` with a blast of `r` metres (js/systems/combat.js blastFx): its fireball and its smoke
    /// are a mark the plumes draw (presentation/plumes.rs); here only its spray of sparks.
    pub fn blast(&mut self, cfg: &FxCfg, at: Vec3, r: f32) {
        self.blasts.push(BlastMark { at, r, t: self.t });
        let n = ((4.0 + r * 4.0).min(18.0) * cfg.embers).round() as usize;
        for _ in 0..n {
            let a = self.roll() * std::f32::consts::TAU;
            let v = 2.0 + self.roll() * 4.0 * r.min(2.0);
            let (life, s, rise) = (0.5 + self.roll() * 0.7, 0.1 + self.roll() * 0.07, 1.5 + self.roll() * 3.0);
            self.push(cfg, Puff { kind: Kind::Ember, at: at + Vec3::Y * 0.3, t: 0.0, life, s, rise, col: 0, heat: 0.0, v: Vec2::new(a.cos(), a.sin()) * v });
        }
    }

    /// A fire ticked at `at`, one of `n` burning (js/fire.js updateFires): now and then a spark; fewer when many fires
    /// burn. Its flames and smoke are the plumes' (presentation/plumes.rs).
    pub fn fire_tick(&mut self, cfg: &FxCfg, at: Vec3, n: usize) {
        let p = (cfg.fire_puffs / n.max(1) as f32).min(1.0);
        if self.roll() < p * 0.35 * cfg.embers {
            let q = at + Vec3::new(self.half() * 0.6, 0.3, self.half() * 0.6);
            let (life, s, rise) = (1.0 + self.roll() * 1.2, 0.09 + self.roll() * 0.06, 2.5 + self.roll() * 2.5);
            let v = Vec2::new(self.half() * 0.8, self.half() * 0.8);
            self.push(cfg, Puff { kind: Kind::Ember, at: q, t: 0.0, life, s, rise, col: 0, heat: 0.0, v });
        }
    }

    /// `n` sparks thrown from `at` (js impactFx `spark`): each a random way at `v.0`-`v.1` m/s, plus `fwd` m/s along
    /// `dir`, rising `rise.0`-`rise.1` m, in `col`.
    #[allow(clippy::too_many_arguments)]
    fn sparks(&mut self, cfg: &FxCfg, at: Vec3, n: usize, v: (f32, f32), rise: (f32, f32), col: u32, dir: Vec2, fwd: f32) {
        for _ in 0..n {
            let a = self.roll() * std::f32::consts::TAU;
            let sp = v.0 + self.roll() * (v.1 - v.0);
            let (life, s, r) = (0.25 + self.roll() * 0.35, 0.07 + self.roll() * 0.05, rise.0 + self.roll() * (rise.1 - rise.0));
            let vel = Vec2::new(a.cos(), a.sin()) * sp + dir * fwd;
            self.push(cfg, Puff { kind: Kind::Ember, at: at + Vec3::Y * 0.2, t: 0.0, life, s, rise: r, col, heat: 0.0, v: vel });
        }
    }

    /// A round of type `round` bursts at `at` flying along `dir` (flat, unit), with a blast of `r` metres, over
    /// ground of colour `ground` (js/systems/combat.js impactFx, on top of [`Self::blast`]): an AP round's white flash
    /// and sparks, the splinters' ring, a shaped charge's jet; high explosive of 0.8 m or more throws a ring of dust
    /// of the ground's colour (`he_ring`) and a hotter, wider flash.
    pub fn impact(&mut self, cfg: &FxCfg, at: Vec3, dir: Vec2, round: Round, r: f32, ground: u32) {
        match round {
            Round::Ap => {
                self.flash(cfg, at, 0.08, 0.55, COL_AP);
                self.sparks(cfg, at, 9, (4.0, 9.0), (0.3, 1.2), 0xe8f4ff, dir, 2.0);
            }
            Round::Frag => {
                self.sparks(cfg, at, 16, (6.0, 12.0), (0.1, 0.5), 0xffe070, dir, 0.0);
                let rr = if r > 0.0 { r } else { 1.0 } * 0.9;
                for i in 0..7 {
                    let a = i as f32 / 7.0 * std::f32::consts::TAU;
                    self.smoke(cfg, at + Vec3::new(a.cos() * rr, 0.3, a.sin() * rr), 0.0, 1.1, 0.5, 0.8, 0x8f8a80, 0.0);
                }
            }
            Round::Heat => {
                for k in 0..4 {
                    let p = at + Vec3::new(dir.x * k as f32 * 0.6, 0.2, dir.y * k as f32 * 0.6);
                    self.push(cfg, Puff { kind: Kind::Flash, at: p, t: -(k as f32) * 0.01, life: 0.1, s: 0.55 - k as f32 * 0.1, rise: 0.0, col: COL_HEAT, heat: 0.0, v: Vec2::ZERO });
                }
                self.sparks(cfg, at, 6, (3.0, 6.0), (0.2, 0.8), 0xffd080, dir, 6.0);
            }
            Round::He | Round::Fire => {}
        }
        if round == Round::He && r >= 0.8 && cfg.he_ring > 0.0 {
            let n = (10.0 * cfg.he_ring).round() as usize;
            for i in 0..n {
                let a = i as f32 / n as f32 * std::f32::consts::TAU + self.roll() * 0.4;
                let d = r * (0.9 + self.roll() * 0.6) * cfg.he_ring;
                let (t, life, rise) = (-self.roll() * 0.08, 1.4 + self.roll() * 0.8, 0.5 + self.roll() * 0.5);
                self.smoke(cfg, at + Vec3::new(a.cos() * d, 0.2, a.sin() * d), t, life, 0.45 + r * 0.2, rise, ground, 0.0);
            }
            self.flash(cfg, at + Vec3::Y * 0.4, 0.1, r * 1.1, COL_HE);
            // sheets m32-m44: a black column out of the burst, then the crater smokes a while
            for i in 0..HE_BLACK_PUFFS {
                let p = at + Vec3::new(self.half() * r * 0.5, 0.4 + i as f32 * 0.5, self.half() * r * 0.5);
                let life = 2.0 + self.roll() * 0.8;
                self.smoke(cfg, p, -(i as f32) * 0.06, life, 0.5 + r * 0.3, 3.0 + r * 1.5, HE_BLACK_COL, 0.0);
            }
            for i in 0..HE_CRATER_PUFFS {
                let p = at + Vec3::new(self.half() * r * 0.6, 0.1, self.half() * r * 0.6);
                self.smoke(cfg, p, -(1.0 + i as f32 * HE_CRATER_EVERY_S), 2.2, 0.3 + r * 0.15, 1.6, HE_CRATER_COL, 0.0);
            }
        }
    }

    /// A shell from above bursts at `at` (js impactFx: the howitzer's, a mortar's of 2 m or more): a tall column of
    /// dust.
    pub fn column(&mut self, cfg: &FxCfg, at: Vec3) {
        for i in 0..8 {
            let p = at + Vec3::new(self.half() * 2.0, 0.5, self.half() * 2.0);
            let (life, s, rise) = (3.5 + self.roll(), 1.3 + self.roll() * 0.6, 6.0 + self.roll() * 4.0);
            self.smoke(cfg, p, -(i as f32) * 0.05, life, s, rise, 0x7a6a58, 0.0);
        }
    }

    /// A bullet strikes `at` (js bulletPuff), `cfg.bullet_puff` of the times: stone and metal throw a spark or two and
    /// grey grit, wood and grass a small puff, earth and sand a puff of their own colour.
    pub fn bullet_puff(&mut self, cfg: &FxCfg, at: Vec3, struck: Struck) {
        if self.roll() >= cfg.bullet_puff {
            return;
        }
        match struck {
            Struck::Hard => {
                for _ in 0..2 {
                    let a = self.roll() * std::f32::consts::TAU;
                    let v = 2.0 + self.roll() * 3.0;
                    let (life, rise) = (0.18 + self.roll() * 0.15, 0.4 + self.roll() * 0.6);
                    self.push(cfg, Puff { kind: Kind::Ember, at: at + Vec3::Y * 0.05, t: 0.0, life, s: 0.05, rise, col: 0xffe8b0, heat: 0.0, v: Vec2::new(a.cos(), a.sin()) * v });
                }
                self.smoke(cfg, at, 0.0, 0.6, 0.16, 0.4, 0x9a948a, 0.0);
            }
            Struck::Soft(col) => self.smoke(cfg, at, 0.0, 0.45, 0.13, 0.3, col, 0.0),
            Struck::Ground(col) => self.smoke(cfg, at, 0.0, 0.8, 0.2, 0.5, col, 0.0),
        }
    }

    /// A round goes off in the water, `at` on its surface, of strength `p` (js fxplus.js waterSplash: a shell
    /// `blast / 1.8` within 0.4-2.5, a bullet 0.1): a column of drops, fast and thick in the middle, a crown thrown
    /// wider and lower; white mist at its foot, and a taller one for a big round.
    pub fn water_splash(&mut self, cfg: &FxCfg, at: Vec3, p: f32) {
        let n = (6.0 + p * 60.0 * cfg.water).round() as usize;
        let sp = p.sqrt();
        for _ in 0..n {
            #[allow(clippy::approx_constant)] // the JS's own 6.28, not TAU
            let a = self.roll() * 6.28;
            let out = self.roll() * self.roll();
            let up = (5.0 + 11.0 * (1.0 - out) * (0.7 + self.roll() * 0.5)) * sp;
            let side = (0.3 + out * 4.0) * sp;
            let d = Vec2::new(a.cos(), a.sin());
            let s = (0.35 + self.roll() * 0.45) * sp * (1.3 - out) + 0.08;
            let at = at + Vec3::new(d.x, 0.0, d.y) * 0.15 * p;
            self.push(cfg, Puff { kind: Kind::Spray, at, t: 0.0, life: 0.3 + up / 9.8 * 1.8, s, rise: up, col: SPRAY_COL, heat: 0.0, v: d * side });
        }
        for _ in 0..(4.0 + p * 4.0).ceil() as usize {
            let o = Vec3::new(self.roll() - 0.5, 0.2, self.roll() - 0.5) * Vec3::new(p, 1.0, p);
            let life = 1.4 + self.roll();
            self.smoke(cfg, at + o, 0.0, life, 0.7 * p + 0.3, 0.8, 0xe2eaec, 0.0);
        }
        if p >= 0.5 {
            for _ in 0..(3.0 + p * 3.0).ceil() as usize {
                let o = Vec3::new((self.roll() - 0.5) * p, 0.5 + self.roll() * p * 2.0, (self.roll() - 0.5) * p);
                let (t, life) = (-self.roll() * 0.3, 2.0 + self.roll() * 1.5);
                self.smoke(cfg, at + o, t, life, 0.8 * p + 0.3, 1.2, 0xd9e3e6, 0.0);
            }
        }
    }

    /// A man torn by a hull or a blast, `at` his chest (the director, 2026-12-20: «un'animazione cruenta, con
    /// un'esplosione di sangue»): `drops` drops of blood of colour `col` thrown out and up, falling as the water's
    /// spray falls, and a puff of red mist; `p` its strength (1 a man run over, 2 one torn apart), wider and higher.
    pub fn blood(&mut self, cfg: &FxCfg, at: Vec3, p: f32, col: u32, drops: f32) {
        let sp = p.max(0.1).sqrt();
        for _ in 0..(drops * p).round().max(1.0) as usize {
            let a = self.roll() * std::f32::consts::TAU;
            let out = self.roll();
            let up = (1.5 + 4.5 * self.roll()) * sp;
            let side = (0.6 + out * 3.4) * sp;
            let d = Vec2::new(a.cos(), a.sin());
            // (a drop a block or two across under the pixel filter at the usual zoom: smaller ones vanish)
            let s = 0.15 + self.roll() * 0.25;
            self.push(cfg, Puff { kind: Kind::Spray, at, t: 0.0, life: 0.3 + up / 9.8 * 1.8, s, rise: up, col, heat: 0.0, v: d * side });
        }
        for _ in 0..(2.0 * p).ceil() as usize {
            let o = Vec3::new(self.roll() - 0.5, 0.1, self.roll() - 0.5) * 0.6;
            let life = 0.5 + self.roll() * 0.4;
            self.smoke(cfg, at + o, 0.0, life, 0.6 * p, 0.2, col, 0.0);
        }
    }

    /// A bullet ends in the water at `at` on its surface: a small splash, six times in ten (js combat.js:238,
    /// tank.js:297).
    pub fn bullet_splash(&mut self, cfg: &FxCfg, at: Vec3) {
        if self.roll() < 0.6 {
            self.water_splash(cfg, at, 0.1);
        }
    }

    /// What a round of `trail` leaves at `at` this step (js projTrail): a rocket's thick trail and motor sparks, the
    /// salvo's and the canister's pale ones, a grenade's and a mortar's thin grey wisps; splinters (`frag`) a grey
    /// wisp, an incendiary (`fire`) sparks.
    pub fn trail(&mut self, cfg: &FxCfg, at: Vec3, trail: Trail, frag: bool, fire: bool) {
        let puff = |fx: &mut Self, ch: f32, s: f32, life: f32, rise: f32, col: u32| {
            if fx.roll() < ch {
                fx.smoke(cfg, at, 0.0, life, s, rise, col, 0.0);
            }
        };
        match trail {
            Trail::Rocket => {
                puff(self, 1.0, 0.38, cfg.rocket_smoke, 0.5, 0xbdb3a6);
                if self.roll() < 0.4 {
                    self.push(cfg, Puff { kind: Kind::Ember, at, t: 0.0, life: 0.2, s: 0.08, rise: 0.1, col: 0xffb050, heat: 0.0, v: Vec2::ZERO });
                }
            }
            Trail::Salvo => puff(self, 0.8, 0.42, 1.6, 0.3, 0xeeece6),
            Trail::Canister => puff(self, 0.6, 0.32, 1.2, 0.5, 0xe8e6e0),
            Trail::Grenade => puff(self, 0.3, 0.16, 0.6, 0.2, 0x8a8478),
            Trail::Howitzer => puff(self, 0.12, 0.22, 0.5, 0.2, 0x9a948a),
            Trail::Gas => {
                puff(self, 0.6, 0.2, 0.8, 0.25, 0x9a_d050);
                if self.roll() < 0.35 {
                    self.push(cfg, Puff { kind: Kind::Ember, at, t: 0.0, life: 0.3, s: 0.07, rise: 0.2, col: 0xa8_ff4a, heat: 0.0, v: Vec2::ZERO });
                }
            }
            Trail::Shell => {}
        }
        if frag && trail != Trail::Grenade {
            puff(self, 0.25, 0.2, 0.6, 0.3, 0x8f8a80);
        }
        if fire && self.roll() < 0.5 {
            let life = 0.4 + self.roll() * 0.3;
            self.push(cfg, Puff { kind: Kind::Ember, at, t: 0.0, life, s: 0.09, rise: 0.4, col: 0, heat: 0.0, v: Vec2::ZERO });
        }
    }

    /// A puff of a sandstorm's dust ([`crate::systems::storm`]) at `at`, carried by the wind at `v` m/s, `s` metres
    /// wide, of colour `col` (sRGB 0-1).
    pub fn gust(&mut self, cfg: &FxCfg, at: Vec3, v: Vec2, col: [f32; 3], s: f32) {
        let c = |x: f32| (x.clamp(0.0, 1.0) * 255.0).round() as u32;
        let col = c(col[0]) << 16 | c(col[1]) << 8 | c(col[2]);
        let life = 2.6 + self.roll() * 1.6;
        self.push(cfg, Puff { kind: Kind::Smoke, at, t: 0.0, life, s, rise: 0.6, col, heat: 0.0, v });
    }

    /// Dust rises where a building gives way (js/structs.js: a grey-brown billow that swells and settles).
    pub fn dust(&mut self, cfg: &FxCfg, at: Vec3) {
        let (life, s) = (1.4 + self.roll(), 0.9 + self.roll() * 0.8);
        let t = -self.roll() * 0.2;
        self.smoke(cfg, at, t, life, s, 1.2, 0x9a8e80, 0.0);
    }

    /// A flamethrower's stream from the nozzle `from` to where it comes down, `to`, fed this step: the stream of the
    /// same nozzle is moved, not doubled.
    pub fn jet(&mut self, from: Vec3, to: Vec3) {
        let t = self.t;
        match self.jets.iter_mut().find(|j| j.from.distance_squared(from) < 4.0) {
            Some(j) => *j = JetMark { from, to, t },
            None => self.jets.push(JetMark { from, to, t }),
        }
    }

    /// Ages every puff by `dt`; the ones past their life go, and the blasts and streams past theirs.
    pub fn step(&mut self, dt: f32) {
        self.t += dt;
        for p in &mut self.puffs {
            p.t += dt;
        }
        self.puffs.retain(|p| p.t < p.life);
        let now = self.t;
        self.blasts.retain(|b| now - b.t < blast_life(b.r));
        self.jets.retain(|j| now - j.t < JET_HOLD);
    }

    /// The sprites of the puffs born (js/particles.js drawParticles), into `out`.
    pub fn sprites(&self, cfg: &FxCfg, out: &mut Vec<Sprite>) {
        let w = Vec3::new(cfg.wind[0], 0.0, cfg.wind[1]);
        for f in self.puffs.iter().filter(|f| f.t >= 0.0) {
            let k = (f.t / f.life).clamp(0.0, 1.0);
            let h = hash(f.at.x, f.at.z);
            match f.kind {
                Kind::Flash => {
                    let mut c = flame_col(k * 0.9);
                    if f.col != 0 {
                        // Tinted by its own colour, half and half (js/particles.js: an AP spark is blue-white).
                        let t = [(f.col >> 16 & 255) as f32 / 255.0, (f.col >> 8 & 255) as f32 / 255.0, (f.col & 255) as f32 / 255.0];
                        c = [(c[0] + t[0]) / 2.0, (c[1] + t[1]) / 2.0, (c[2] + t[2]) / 2.0];
                    }
                    let e = (1.0 - k).powf(1.4);
                    let sz = f.s * (0.9 + k * 1.1) * 1.6;
                    let at = f.at + Vec3::Y * k * f.s * 0.3;
                    let g = cfg.glow;
                    out.push(Sprite { at, size: sz * 2.2, rgba: [c[0] * 0.55 * g, c[1] * 0.4 * g, c[2] * 0.3 * g, e * 0.6], add: true, rot: 0.0, heat: 0.0 });
                    out.push(Sprite { at, size: sz, rgba: [c[0], c[1], c[2], e], add: true, rot: 0.0, heat: 0.0 });
                    out.push(Sprite { at: f.at, size: sz * 0.45, rgba: [1.0, 0.98, 0.9, e * e], add: true, rot: 0.0, heat: 0.0 });
                }
                Kind::Ember => {
                    // a coloured spark (metal, splinters, js particles.js iteration 110) keeps its colour
                    let c = if f.col != 0 { [(f.col >> 16 & 255) as f32 / 255.0, (f.col >> 8 & 255) as f32 / 255.0, (f.col & 255) as f32 / 255.0] } else { flame_col(0.2 + k * 0.7) };
                    let t = f.t;
                    #[allow(clippy::approx_constant)] // the JS's own 6.28, not TAU: the flames' phases stay the JS's
                    let wob = Vec3::new((t * 7.0 + h * 6.28).sin(), 0.0, (t * 6.0 + h * 6.28).cos()) * 0.25;
                    let y = f.rise * (1.0 - (1.0 - k) * (1.0 - k));
                    let at = f.at + Vec3::new(f.v.x, 0.0, f.v.y) * t + wob + w * t * 0.6 + Vec3::Y * y;
                    let tw = 0.7 + 0.3 * (t * 30.0 + h * 31.4).sin();
                    out.push(Sprite { at, size: f.s * (1.0 - k * 0.5), rgba: [c[0] * 1.2, c[1] * 1.1, c[2], (1.0 - k) * tw], add: true, rot: 0.0, heat: 0.0 });
                }
                Kind::Spray => {
                    let t = f.t;
                    let y = f.rise * t - 4.9 * t * t;
                    if y < -0.3 {
                        continue;
                    }
                    let c = [(f.col >> 16 & 255) as f32 / 255.0, (f.col >> 8 & 255) as f32 / 255.0, (f.col & 255) as f32 / 255.0];
                    let at = f.at + Vec3::new(f.v.x * t, y, f.v.y * t);
                    let a = (k * 10.0).min(1.0) * (1.0 - k) * 0.85;
                    out.push(Sprite { at, size: f.s * (0.7 + k * 1.4), rgba: [c[0], c[1], c[2], a], add: false, rot: h * std::f32::consts::TAU + t, heat: 0.0 });
                }
                Kind::Veil => {
                    let c = [(f.col >> 16 & 255) as f32 / 255.0, (f.col >> 8 & 255) as f32 / 255.0, (f.col & 255) as f32 / 255.0];
                    let ease = 1.0 - (1.0 - k) * (1.0 - k);
                    // out at v slowing evenly to a stop: the way gone is v life (k - k²/2); a little of the wind
                    let at = f.at + Vec3::new(f.v.x, 0.0, f.v.y) * f.life * (k - 0.5 * k * k) + w * f.t * 0.3 + Vec3::Y * f.rise * ease;
                    let a = (k / 0.12).min(1.0) * (1.0 - k).powf(1.6) * f.heat;
                    out.push(Sprite { at, size: f.s * (1.0 + ease * 2.2), rgba: [c[0], c[1], c[2], a], add: false, rot: h * std::f32::consts::TAU, heat: 0.0 });
                }
                Kind::Smoke => {
                    // The colour as the JS gives it to its shader: the sRGB numbers taken as they are.
                    let c = [(f.col >> 16 & 255) as f32 / 255.0, (f.col >> 8 & 255) as f32 / 255.0, (f.col & 255) as f32 / 255.0];
                    let ease = 1.0 - (1.0 - k) * (1.0 - k);
                    let sz = f.s * (0.8 + ease * 1.6) * 1.5;
                    let thick = if f.heat > 0.0 { cfg.black_smoke } else { cfg.smoke_alpha };
                    let a = (k / 0.1).min(1.0) * (1.0 - k).powf(1.3) * thick;
                    let dr = f.t * (0.4 + k * 1.6);
                    let churn = Vec3::new((f.t * 0.9 + h * 18.8).sin(), 0.0, (f.t * 0.8 + h * 12.6).cos()) * 0.3 * k;
                    let at = f.at + w * dr + churn + Vec3::Y * f.rise * ease + Vec3::new(f.v.x, 0.0, f.v.y) * f.t;
                    let heat = f.heat * (1.0 - k * 2.2).max(0.0).powi(2);
                    let rot = h * std::f32::consts::TAU + f.t * (h - 0.5) * 0.6;
                    out.push(Sprite { at, size: sz, rgba: [c[0], c[1], c[2], a], add: false, rot, heat });
                }
            }
        }
    }

    /// The lights of this frame (js/particles.js drawParticles): the two biggest flashes still in their first half
    /// (bigger than 0.6 m), then one light a fire, none within 8 m of another, at most [`LAMPS`] in all. A flash
    /// throws three times its weight and reaches 10 m and 4 m a unit of it; a fire flickers and reaches 12 m.
    pub fn lamps(&self, fires: &[Fire], now: f32) -> Vec<Lamp> {
        // a burst lights its surroundings for its first 0.3 s, as its old fireball's flash did
        let mut flashes: Vec<(Vec3, f32)> = self
            .blasts
            .iter()
            .filter(|b| self.t - b.t < BLAST_FLASH_S)
            .map(|b| (b.at, b.r * 1.3 * (1.0 - (self.t - b.t) / BLAST_FLASH_S)))
            .collect();
        flashes.sort_by(|a, b| b.1.total_cmp(&a.1));
        let mut out: Vec<Lamp> = flashes.iter().take(2).map(|&(at, w)| {
            let w = w.min(3.0);
            Lamp { at: at + Vec3::Y, k: w * 3.0, range: 10.0 + w * 4.0 }
        }).collect();
        let mut lit: Vec<Vec3> = Vec::new();
        for f in fires {
            if lit.len() >= LAMPS {
                break;
            }
            let ground = f.voxel.is_none();
            let life = if ground { ((f.until - now) / 2.0).min(1.0).min(0.25 + (now - f.t0).max(0.0) / 1.8) } else { 1.0 };
            if life <= 0.0 || lit.iter().any(|q| (q.x - f.at.x).powi(2) + (q.z - f.at.z).powi(2) < 64.0) {
                continue;
            }
            let h = hash(f.at.x, f.at.z);
            let wob = 0.8 + 0.2 * (now * 11.0 + h * 40.0).sin() * (now * 7.3 + h * 13.0).sin();
            let base = if ground { f.at.y + 0.15 } else { f.at.y - 0.05 };
            let at = Vec3::new(f.at.x, base + 1.2, f.at.z);
            lit.push(at);
            out.push(Lamp { at, k: wob * life, range: 12.0 });
        }
        out.truncate(LAMPS);
        out
    }

    /// Where each fire burns and how strongly at `now`, 0-1: a patch of ground grows in its first seconds and dies down
    /// in its last; a burning voxel burns whole (js/fxfire.js fxfDraw).
    pub fn fire_lives(fires: &[Fire], now: f32) -> Vec<(Vec3, f32)> {
        fires
            .iter()
            .map(|f| {
                let life = if f.voxel.is_none() { ((f.until - now) / 2.0).min(1.0).min(0.25 + (now - f.t0).max(0.0) / 1.8).clamp(0.0, 1.0) } else { 1.0 };
                (f.at, life)
            })
            .collect()
    }

}

/// What a bullet ending at `to` along `dir` struck (js bulletPuff: the voxel there, else half a metre below, else
/// above; here first a step further along its way, since the fine voxels' faces lie between): `None` in the air, on a
/// man or in the water. Stone and metal are `puff_hard`, wood and grass `puff_soft`, by name.
pub fn struck_at(map: &VoxelMap, cfg: &FxCfg, to: Vec3, dir: Vec3) -> Option<Struck> {
    let vm = map.voxel_m;
    let id = [dir * vm, Vec3::ZERO, -Vec3::Y * 0.5, Vec3::Y * 0.5].into_iter().find_map(|d| {
        let p = (to + d) / vm;
        let m = map.world.get(p.x.floor() as i32, p.y.floor() as i32, p.z.floor() as i32).0;
        (m != 0).then_some(m)
    })?;
    if id == map.ids.water {
        return None;
    }
    let def = map.materials.get(id)?;
    Some(if cfg.puff_hard.contains(&def.name) {
        Struck::Hard
    } else if cfg.puff_soft.contains(&def.name) {
        Struck::Soft(def.color)
    } else {
        Struck::Ground(def.color)
    })
}

/// The water's surface over `at`, metres, when `at` is in the water (js inWater): a water voxel there or a voxel
/// either side of it, and the top of the water above.
pub fn water_at(map: &VoxelMap, at: Vec3) -> Option<f32> {
    let vm = map.voxel_m;
    let (x, y0, z) = ((at.x / vm).floor() as i32, (at.y / vm).floor() as i32, (at.z / vm).floor() as i32);
    let water = |y: i32| map.world.get(x, y, z).0 == map.ids.water;
    let mut y = (y0 - 1..=y0 + 1).find(|&y| water(y))?;
    while water(y + 1) {
        y += 1;
    }
    Some((y + 1) as f32 * vm)
}

/// The ground's colour under a burst at `at` (js impactFx: the first voxel from half a metre over it down to three
/// metres under, water left out), [`GROUND_COL`] when there is none.
pub fn ground_col(map: &VoxelMap, at: Vec3) -> u32 {
    let vm = map.voxel_m;
    let (x, z) = ((at.x / vm).floor() as i32, (at.z / vm).floor() as i32);
    let (top, bottom) = (((at.y + 0.5) / vm).floor() as i32, ((at.y - 3.0) / vm).floor() as i32);
    (bottom..=top)
        .rev()
        .map(|y| map.world.get(x, y, z).0)
        .find(|&m| m != 0 && m != map.ids.water)
        .and_then(|m| map.materials.get(m))
        .map_or(GROUND_COL, |d| d.color)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cfg() -> FxCfg {
        FxCfg {
            max: 100,
            wind: [0.7, 0.35],
            smoke_alpha: 0.62,
            black_smoke: 0.85,
            embers: 1.0,
            glow: 1.0,
            fire_cluster_m: 3.0,
            fire_puffs: 40.0,
            blast_min_k: 0.35,
            bloom: 1.0,
            bloom_threshold: 1.0,
            tracer_life: 0.24,
            tracer_len: 0.22,
            tracer_min_m: 1.4,
            tracer_px: 3.5,
            tracer_hdr: 2.6,
            coax_speed: coax_speed(),
            coax_fade_s: coax_fade_s(),
            coax_len_m: coax_len_m(),
            coax_px: coax_px(),
            coax_ball: coax_ball(),
            coax_spark_m: coax_spark_m(),
            coax_spark_s: coax_spark_s(),
            coax_bullets_s: coax_bullets_s(),
            coax_jitter_m: coax_jitter_m(),
            drop: Default::default(),
            fire_light: 30.0,
            fire_occlude: 0.35,
            bullet_puff: 1.0,
            he_ring: 1.0,
            rocket_smoke: 1.8,
            puff_hard: vec!["ROCK".into()],
            puff_soft: vec!["WOOD".into()],
            water: 1.0,
        }
    }

    #[test]
    fn a_muzzle_flashes_briefly_and_leaves_a_pale_puff() {
        let c = cfg();
        let mut fx = Fx::new(3);
        fx.muzzle(&c, Vec3::new(1.0, 2.0, 3.0), 1.3);
        assert_eq!(fx.puffs.len(), 2);
        assert_eq!((fx.puffs[0].kind, fx.puffs[0].life), (Kind::Flash, 0.09));
        assert!((fx.puffs[0].s - 0.78).abs() < 1e-6);
        assert_eq!((fx.puffs[1].kind, fx.puffs[1].col), (Kind::Smoke, 0xb8ab9c));
    }

    #[test]
    fn the_two_biggest_young_blasts_light_the_ground_before_the_fires() {
        let c = cfg();
        let mut fx = Fx::new(3);
        fx.blast(&c, Vec3::ZERO, 1.5);
        fx.blast(&c, Vec3::X * 20.0, 3.0);
        fx.blast(&c, Vec3::X * 40.0, 1.0);
        let lamps = fx.lamps(&[], 0.0);
        assert_eq!(lamps.len(), 2, "two blasts at most");
        assert_eq!(lamps[0].at, Vec3::new(20.0, 1.0, 0.0), "the biggest first");
        assert_eq!(lamps[0].k, 9.0, "weight 3.9 capped at 3");
        for _ in 0..20 {
            fx.step(1.0 / 60.0);
        }
        assert!(fx.lamps(&[], 0.0).is_empty(), "past 0.3 s a blast throws no light");
    }

    #[test]
    fn a_blast_leaves_a_mark_for_its_fireball_and_sparks_then_goes() {
        // Arrange
        let c = cfg();
        let mut fx = Fx::new(5);
        // Act
        fx.blast(&c, Vec3::new(10.0, 2.0, 10.0), 2.1);
        let (marks, sparks) = (fx.blasts.len(), fx.puffs.iter().filter(|p| p.kind == Kind::Ember).count());
        let others = fx.puffs.len() - sparks;
        for _ in 0..600 {
            fx.step(1.0 / 60.0);
        }
        // Assert: one mark, 12 sparks (4 + 2.1 x 4, rounded) and nothing else; all gone within 10 s.
        assert_eq!((marks, sparks, others, fx.blasts.len()), (1, 12, 0, 0));
        assert!(fx.puffs.is_empty());
    }

    #[test]
    fn a_stream_fed_again_moves_and_goes_out_when_no_longer_fed() {
        let mut fx = Fx::new(1);
        fx.jet(Vec3::ZERO, Vec3::X * 10.0);
        fx.step(0.05);
        fx.jet(Vec3::X * 0.5, Vec3::X * 12.0);
        assert_eq!(fx.jets.len(), 1, "the same nozzle");
        assert_eq!(fx.jets[0].to, Vec3::X * 12.0);
        fx.step(JET_HOLD + 0.01);
        assert!(fx.jets.is_empty());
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
