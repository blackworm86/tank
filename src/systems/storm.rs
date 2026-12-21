//! The sandstorm (D4, design/deserto.md): on a desert stage, now and then, a storm shortens everyone's sight for about
//! a minute, ours and the raiders' alike: the moment to cross the open ground. The radio warns a few seconds before, a
//! wall of dust comes in from one side, the storm blows, then it passes.
//!
//! [`Storm::k`] is the storm's strength, 0 calm to 1 at its height. From it: the sight of every eye
//! ([`Storm::sight_k`], read by the raiders' minds through [`Battle::sight_k`], by their crews and by our fog of war),
//! the aim of a shot beyond `aim_near_m` ([`Battle::aim_k`]), and the look (the haze, the sky, the sun, the dust
//! streaming on the wind, in [`crate::presentation::voxel_render::follow_fog`] and [`storm_dust`]).

use bevy::prelude::*;
use serde::Deserialize;

use super::{combat::Battle, fx::Fx};
use crate::{
    config::GameConfig,
    world::{MapLand, VoxelMap},
};

/// `[storm]` in config/game.toml.
#[derive(Deserialize, Clone, Debug, PartialEq)]
pub struct StormCfg {
    /// The biomes it blows in (data/base/lands.toml ids): the campaign sector's own biome, not its look's.
    pub biomes: Vec<String>,
    /// The share of those stages that have storms at all (the director, 2026-12-21: «non accadere sempre»), drawn
    /// from the stage's seed.
    pub chance: f32,
    /// The first storm's warning comes this many seconds into the fight (low, high) ...
    pub first_s: [f32; 2],
    /// ... the next this many seconds after the last one ended (low, high).
    pub every_s: [f32; 2],
    /// The radio's warning comes this many seconds before the dust ...
    pub warn_s: f32,
    /// ... which thickens in this many seconds ...
    pub ramp_s: f32,
    /// ... blows full this many ...
    pub blow_s: f32,
    /// ... and thins out in this many.
    pub fade_s: f32,
    /// At its height an eye sees this share of its sight (34 m × 0.32 ≈ 11 m).
    pub sight_k: f32,
    /// At its height a shot beyond `aim_near_m` hits this share as often.
    pub aim_k: f32,
    /// See `aim_k`, metres.
    pub aim_near_m: f32,
    /// The haze at its height: it starts this many metres from the camera past its focus (negative: before it) ...
    pub haze_near_m: f32,
    /// ... and is whole this many past it.
    pub haze_far_m: f32,
    /// The dust's colour, sRGB 0-1.
    pub dust_col: [f32; 3],
    /// The sun at its height, as a share of its light.
    pub sun_k: f32,
    /// The wind, m/s, and the dust puffs a second round the camera at its height.
    pub wind_ms: f32,
    /// See `wind_ms`.
    pub puffs_s: f32,
    /// The puffs keep this far off the camera's focus, metres (the haze alone veils our own).
    pub clear_m: f32,
}

/// The storm of a stage.
#[derive(Resource, Clone, Debug)]
pub struct Storm {
    /// The fight's seconds it counts by.
    pub t: f32,
    /// When the next (or this) storm's warning comes, fight seconds.
    pub at: f32,
    /// Its strength now, 0 calm to 1 full.
    pub k: f32,
    /// Where the wind blows to (a unit vector, xz).
    pub wind: Vec2,
    said: u8,
    rng: u32,
}

impl Storm {
    /// A stage's storm, its first warning drawn from `seed`; `first` overrides it (the demo's few seconds).
    pub fn new(c: &StormCfg, seed: u32, first: Option<f32>) -> Self {
        let mut s = Self { t: 0.0, at: 0.0, k: 0.0, wind: Vec2::X, said: 0, rng: seed | 1 };
        s.at = first.unwrap_or_else(|| s.between(c.first_s));
        s.wind = s.blow_way();
        s
    }

    fn roll(&mut self) -> f32 {
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 17;
        self.rng ^= self.rng << 5;
        (self.rng >> 8) as f32 / (1u32 << 24) as f32
    }

    fn between(&mut self, r: [f32; 2]) -> f32 {
        r[0] + (r[1] - r[0]) * self.roll()
    }

    fn blow_way(&mut self) -> Vec2 {
        Vec2::from_angle(self.roll() * std::f32::consts::TAU)
    }

    /// Its strength `e` seconds after its warning: nothing through the warning, rising over `ramp_s`, full for
    /// `blow_s`, thinning over `fade_s`, then nothing.
    pub fn strength(c: &StormCfg, e: f32) -> f32 {
        let e = e - c.warn_s;
        if e <= 0.0 {
            0.0
        } else if e < c.ramp_s {
            e / c.ramp_s.max(1e-3)
        } else if e < c.ramp_s + c.blow_s {
            1.0
        } else if e < c.ramp_s + c.blow_s + c.fade_s {
            1.0 - (e - c.ramp_s - c.blow_s) / c.fade_s.max(1e-3)
        } else {
            0.0
        }
    }

    /// How far an eye sees, as a share of its sight, at strength `k`.
    pub fn sight_k(c: &StormCfg, k: f32) -> f32 {
        1.0 - k * (1.0 - c.sight_k)
    }

    /// How often a far shot hits, as a share, at strength `k`.
    pub fn aim_k(c: &StormCfg, k: f32) -> f32 {
        1.0 - k * (1.0 - c.aim_k)
    }

    /// How far into this storm's front the dust is, 0 at the warning to 1 once it is full.
    pub fn front(&self, c: &StormCfg) -> f32 {
        ((self.t - self.at) / (c.warn_s + c.ramp_s).max(1e-3)).clamp(0.0, 1.0)
    }

    /// The storm `dt` seconds on: its strength, and the radio's words when it is near and when it passes. The next
    /// one is drawn once this one is over.
    pub fn step(&mut self, c: &StormCfg, dt: f32) -> Option<&'static str> {
        self.t += dt;
        let e = self.t - self.at;
        self.k = Self::strength(c, e);
        if e >= 0.0 && self.said == 0 {
            self.said = 1;
            return Some("Tempesta di sabbia in arrivo! Tra poco non si vedrà a dieci metri");
        }
        if e >= c.warn_s + c.ramp_s + c.blow_s && self.said == 1 {
            self.said = 2;
            return Some("La tempesta si placa, la vista torna");
        }
        if e >= c.warn_s + c.ramp_s + c.blow_s + c.fade_s {
            self.at = self.t + self.between(c.every_s);
            self.wind = self.blow_way();
            self.said = 0;
        }
        None
    }
}

/// The biome a stage's storm goes by: a campaign sector's own (`sector`, [`crate::world::modular::ModCfg::sector_biome`]),
/// else the land's. The campaign dresses the burnt lands in the desert's look (config/modules.toml `[campaign]`), whose
/// land is «desert»: by the look alone every ash sector had storms (the director, 2026-12-21).
pub fn stage_biome<'a>(land: Option<&'a str>, sector: Option<&'a str>) -> Option<&'a str> {
    sector.or(land)
}

/// The stage's draw for its storm, 0-1, from its seed.
pub fn stage_roll(seed: u32) -> f32 {
    let mut x = seed ^ 0x7f4a_7c15;
    x = (x ^ (x >> 16)).wrapping_mul(0x7feb_352d);
    x = (x ^ (x >> 15)).wrapping_mul(0x846c_a68b);
    x ^= x >> 16;
    (x >> 8) as f32 / (1u32 << 24) as f32
}

/// Whether a stage of biome `biome` and seed `seed` has storms: only in [`StormCfg::biomes`], and there on
/// [`StormCfg::chance`] of the stages.
pub fn blows_in(c: &StormCfg, biome: Option<&str>, seed: u32) -> bool {
    biome.is_some_and(|b| c.biomes.iter().any(|id| id == b)) && stage_roll(seed) < c.chance
}

/// The storm's step: made for a stage that has storms ([`blows_in`]; `RUSTLINE_STORM_AT=s` sets its first warning and
/// skips the draw, for the demo, still only in a stormy biome), it tells the fight how far everyone sees and how well a
/// far shot aims, and the radio when it comes and goes.
#[allow(clippy::too_many_arguments)]
fn storm_step(
    mut commands: Commands,
    cfg: Res<GameConfig>,
    time: Res<Time>,
    world: (Option<Res<MapLand>>, Option<Res<VoxelMap>>),
    stage: Option<Res<crate::world::modular::ModuleMap>>,
    mut decided: Local<bool>,
    storm: Option<ResMut<Storm>>,
    battle: Option<ResMut<Battle>>,
) {
    let ((Some(land), Some(map)), Some(mut b)) = (world, battle) else { return };
    let c = &cfg.storm;
    let Some(mut s) = storm else {
        if *decided {
            return;
        }
        *decided = true;
        let biome = stage_biome(land.land.spec.biome.as_ref().map(|b| b.id.as_str()), stage.as_deref().and_then(|m| m.0.sector_biome.as_deref()));
        let first: Option<f32> = std::env::var("RUSTLINE_STORM_AT").ok().and_then(|v| v.parse().ok());
        let forced = first.is_some() && biome.is_some_and(|b| c.biomes.iter().any(|id| id == b));
        if forced || blows_in(c, biome, map.seed) {
            let s = Storm::new(c, map.seed ^ 0x5a2d_5707, first);
            println!("rustline tempesta: la tappa (bioma {}) ha la tempesta, la prima tra {:.0} s", biome.unwrap_or("nessuno"), s.at);
            commands.insert_resource(s);
        } else {
            println!("rustline tempesta: la tappa (bioma {}) non ha tempeste", biome.unwrap_or("nessuno"));
        }
        return;
    };
    if let Some(words) = s.step(c, time.delta_secs()) {
        b.say("Radio", words);
    }
    b.sight_k = Storm::sight_k(c, s.k);
    b.aim_k = Storm::aim_k(c, s.k);
    b.aim_near_m = c.aim_near_m;
}

/// The dust on the wind round the camera's focus: the wall that comes in from upwind through the warning, then puffs
/// everywhere about while it blows.
#[allow(clippy::too_many_arguments)]
pub fn storm_dust(
    cfg: Res<GameConfig>,
    time: Res<Time>,
    storm: Option<Res<Storm>>,
    cams: Query<&crate::presentation::camera::RtsCamera>,
    mut fx: ResMut<Fx>,
    mut owed: Local<f32>,
    mut rng: Local<u32>,
) {
    let (Some(s), Ok(rig)) = (storm, cams.single()) else { return };
    let c = &cfg.storm;
    let e = s.t - s.at;
    let wall = (0.0..c.warn_s + c.ramp_s).contains(&e);
    let front = s.front(c);
    let k = if wall { front.max(0.3) } else { s.k };
    if k <= 0.01 {
        return;
    }
    *owed += c.puffs_s * k * time.delta_secs();
    if *rng == 0 {
        *rng = 0x9e37_79b9;
    }
    let mut roll = || {
        *rng ^= *rng << 13;
        *rng ^= *rng >> 17;
        *rng ^= *rng << 5;
        (*rng >> 8) as f32 / (1u32 << 24) as f32
    };
    let across = Vec2::new(-s.wind.y, s.wind.x);
    while *owed >= 1.0 {
        *owed -= 1.0;
        // the wall: upwind of the focus, coming nearer as the front comes in; then anywhere about
        let along = if wall { -50.0 * (1.0 - front) + (roll() - 0.5) * 16.0 } else { (roll() - 0.7) * 80.0 };
        let p = rig.focus + s.wind * along + across * (roll() - 0.5) * 80.0;
        // never over our own: the puffs keep `clear_m` off the camera's focus, the haze veils it
        if p.distance(rig.focus) < c.clear_m {
            continue;
        }
        let at = Vec3::new(p.x, rig.focus_y + roll() * 2.5, p.y);
        let v = s.wind * c.wind_ms * (0.7 + roll() * 0.6);
        fx.gust(&cfg.fx, at, v, c.dust_col, 2.5 + roll() * 2.5);
    }
}

/// The sandstorm (D4).
pub struct StormPlugin;

impl Plugin for StormPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(FixedUpdate, storm_step.run_if(crate::core::battle_runs))
            .add_systems(Update, storm_dust.run_if(resource_exists::<Fx>));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cfg() -> StormCfg {
        StormCfg {
            biomes: vec!["desert".into()],
            chance: 0.5,
            first_s: [60.0, 90.0],
            every_s: [150.0, 200.0],
            warn_s: 6.0,
            ramp_s: 8.0,
            blow_s: 60.0,
            fade_s: 10.0,
            sight_k: 0.32,
            aim_k: 0.6,
            aim_near_m: 8.0,
            haze_near_m: -12.0,
            haze_far_m: 26.0,
            dust_col: [0.78, 0.62, 0.42],
            sun_k: 0.45,
            wind_ms: 9.0,
            puffs_s: 40.0,
            clear_m: 16.0,
        }
    }

    #[test]
    fn a_burnt_land_wearing_the_deserts_look_has_no_storm() {
        // the campaign dresses the ash sectors in the desert's look (biome «desert»): the sector's biome decides
        let c = cfg();
        let biome = stage_biome(Some("desert"), Some("ash"));
        assert!((0..200).all(|seed| !blows_in(&c, biome, seed)), "a sector of ash has storms: {biome:?}");
        assert!((0..200).all(|seed| !blows_in(&c, stage_biome(Some("forest"), Some("forest")), seed)));
        assert!((0..200).all(|seed| !blows_in(&c, stage_biome(Some("forest"), None), seed)), "outside a campaign: the land's");
    }

    #[test]
    fn about_half_the_desert_stages_have_storms_not_all() {
        let c = cfg();
        let n = (0..400u32).filter(|&seed| blows_in(&c, stage_biome(Some("desert"), Some("desert")), seed.wrapping_mul(2_654_435_761))).count();
        assert!((160..=240).contains(&n), "{n} of 400 desert stages have storms, wanted about half");
        let every = StormCfg { chance: 1.0, ..cfg() };
        assert!((0..50).all(|seed| blows_in(&every, Some("desert"), seed)), "chance 1: all");
        let none = StormCfg { chance: 0.0, ..cfg() };
        assert!((0..50).all(|seed| !blows_in(&none, Some("desert"), seed)), "chance 0: none");
    }

    #[test]
    fn a_storm_warns_then_blows_a_minute_and_passes_shortening_everyones_sight() {
        let c = cfg();
        let mut s = Storm::new(&c, 7, Some(5.0));
        let (mut warned, mut passed, mut full_s) = (None, None, 0.0);
        let dt = 0.1;
        for _ in 0..1200 {
            if let Some(w) = s.step(&c, dt) {
                if warned.is_none() {
                    warned = Some((s.t, s.k, w));
                } else if passed.is_none() {
                    passed = Some(s.t);
                }
            }
            if s.k >= 0.999 {
                full_s += dt;
            }
        }
        let (t, k, w) = warned.expect("la radio non avvisa");
        assert!((t - 5.0).abs() < 0.11 && k == 0.0, "l'avviso deve venire prima della polvere: t {t}, forza {k}");
        assert!(w.contains("Tempesta"), "{w}");
        assert!((full_s - c.blow_s).abs() < 0.5, "piena per {full_s:.1} s invece di {}", c.blow_s);
        assert!(passed.is_some_and(|p| p > t + c.warn_s + c.ramp_s + c.blow_s - 0.2), "la radio non dice che passa");
        // at its height sight is a third, about 11 m of 34; calm it is whole
        assert!((Storm::sight_k(&c, 1.0) * 34.0 - 10.9).abs() < 0.2 && Storm::sight_k(&c, 0.0) == 1.0);
        assert!(Storm::aim_k(&c, 1.0) < 0.61 && Storm::aim_k(&c, 0.0) == 1.0);
        // the next storm is drawn after this one, no sooner than every_s
        assert!(s.at >= t + c.warn_s + c.ramp_s + c.blow_s + c.fade_s + c.every_s[0] - 0.2, "la prossima a {}", s.at);
    }
}
