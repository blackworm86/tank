//! Fire and smoke as volumes (reports/Fuoco e fumo realistici.md): each burning thing is a plume, a column or a
//! ball of density and heat ray-marched over the finished picture (post_fx_plumes.wesl, drawn by plumes_pass.rs after
//! the units): the heat glows with a blackbody colour, the smoke is black or white by its albedo, lit by the sun on
//! one side and dark on the other, and shades the ground under it (voxel_env_world.wesl `plumes_shadow`).
//!
//! [`gather`] makes the plumes each frame from what burns in the game: the map's fires (wood, grass, napalm, the
//! flamethrower's pools, clustered), the Horde's vehicles and the transports burning or lying as wrecks, the blasts
//! ([`Fx::blasts`]), the flamethrower's stream ([`Fx::jets`]) and the fire drums; the nearest to the camera's focus
//! are kept up to [`MAX_PLUMES`]. The sparks, flashes and dust stay particles (fx_view.rs).
//!
//! `RUSTLINE_PLUME_LAB=fusto|napalm|getto|mezzo|gas|fumo|fienile|esplosioni|peggiore` lays the plumes of one case where the
//! camera looks instead, to see and measure them alone. `RUSTLINE_PLUME_VIDEO=<folder>` films the run (the lab or
//! the game) frame by frame; `RUSTLINE_PLUME_VIDEO_WARM` and `RUSTLINE_PLUME_VIDEO_FRAMES` set the frames skipped
//! before and the frames filmed, `RUSTLINE_PLUME_VIDEO_STEP` the game's seconds a frame (1/30 by default; more makes a
//! time-lapse). `RUSTLINE_SLIDE_DEMO=<s>` frames a mountain's first rockslide over a road and sets a charge on its top
//! (S6). `RUSTLINE_DAM_DEMO=<s>` on a stage of «Gola e diga» frames the dam and the camp under it and sets a
//! charge in the gate's niche with that fuse (design/montagna.md M7: the flood, filmed).

use bevy::prelude::*;

use crate::{
    config::GameConfig,
    horde::Fleet,
    presentation::{props_view::FireDrum, vehicle_model::{PilotFlame, pilot_flicker}},
    systems::{
        fire::Fires,
        fx::{BLAST_FIRE_S, Fx, blast_k, blast_life},
        transport::Transports,
    },
};

use super::{
    aids::{SmokeXrayMat, SmokeXrayMaterial},
    camera::RtsCamera,
    plumes_pass::PlumeView,
    voxel_render::VoxelMaterial,
};
use crate::world::VoxelMap;

/// The flamethrower's stream: its billows of burning fuel (two fewer at the «bassa» quality and under, for the iGPU) and
/// how many times a second each rolls from nozzle to end.
const JET_BILLOWS: usize = 6;
/// See [`JET_BILLOWS`].
const JET_BILLOW_HZ: f32 = 1.4;
/// A plume's albedo from 2 up is gas: the shader tints it the sheet's yellow-green, its whiteness the rest (m52).
const GAS_ALBEDO: f32 = 2.55;
/// The gas cannon's cloud: the billows round its middle (fewer at the «bassa» quality and under).
const GAS_BILLOWS: usize = 6;
/// Seconds of the wind's drift a smoke column's top shows (`[fx] wind` is metres a second).
const WIND_DRIFT_S: f32 = 6.0;
/// A ground fire's or napalm's smoke, and a burning building's or wood's (0 black, 1 white).
const FIRE_SMOKE_DARK: f32 = 0.12;
const FIRE_SMOKE_GREY: f32 = 0.55;
/// The least a wreck's flames keep of their heat while it smokes.
const WRECK_EMBERS: f32 = 0.15;

/// The most plumes the shader takes (three rows each in `VoxelParams::plumes`).
pub const MAX_PLUMES: usize = 64;

/// A column (rising from `base`) or a ball (around `base`) of smoke and heat.
#[derive(Clone, Copy, Debug)]
pub struct Plume {
    /// Its foot (a column) or its middle (a ball), metres.
    pub base: Vec3,
    /// Its radius at the foot (a column; it widens upward) or its radius (a ball), metres.
    pub r: f32,
    /// A column's height, metres.
    pub h: f32,
    /// A ball, not a column.
    pub ball: bool,
    /// A stroke instead: a tube of radius `r` from `base` to `base + seg` (zero: not a stroke).
    pub seg: Vec3,
    /// How hot, 0 (smoke only) to about 1.5 (white-hot).
    pub heat: f32,
    /// How white its smoke, 0 (oily black) to 1 (steam white).
    pub albedo: f32,
    /// How dense its smoke.
    pub density: f32,
    /// Where the wind takes its top, metres sideways.
    pub wind: Vec2,
    /// Its noise's seed.
    pub seed: f32,
}

impl Plume {
    fn rows(&self) -> [Vec4; 3] {
        if self.seg != Vec3::ZERO {
            return [
                self.base.extend(self.r),
                Vec4::new(self.seg.y, 2.0, self.heat, self.albedo),
                Vec4::new(self.seg.x, self.seg.z, self.density, self.seed),
            ];
        }
        [
            self.base.extend(self.r),
            Vec4::new(self.h, if self.ball { 1.0 } else { 0.0 }, self.heat, self.albedo),
            Vec4::new(self.wind.x, self.wind.y, self.density, self.seed),
        ]
    }
}

/// The plumes drawn this frame.
#[derive(Resource, Default, Debug)]
pub struct Plumes(pub Vec<Plume>);

/// Plumes another drawing asks for this frame (the redrawn mech's Jump Jets, src/presentation/mech_walk.rs): each
/// group with the place it is sorted by. The frame's gathering takes them; whoever fills it runs before
/// [`GatherPlumes`].
#[derive(Resource, Default, Debug)]
pub struct Asked(pub Vec<(Vec3, Vec<Plume>)>);

/// The frame's gathering of the plumes.
#[derive(SystemSet, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct GatherPlumes;

/// The lab's case and where it stands.
#[derive(Resource, Debug)]
struct Lab {
    case: String,
    at: Option<Vec3>,
    frames: Vec<f32>,
}

/// A fire with its smoke over it: the flames (`r`, `h`) and a column of smoke `smoke_h` tall.
#[allow(clippy::too_many_arguments)]
fn fire(out: &mut Vec<Plume>, at: Vec3, r: f32, h: f32, heat: f32, smoke_h: f32, albedo: f32, density: f32, wind: Vec2, seed: f32) {
    out.push(Plume { base: at, r, h, ball: false, seg: Vec3::ZERO, heat, albedo, density: density * 0.35, wind: wind * 0.1, seed });
    out.push(Plume { base: at + Vec3::Y * h * 0.6, r: r * 1.1, h: smoke_h, ball: false, seg: Vec3::ZERO, heat: heat * 0.08, albedo, density, wind, seed: seed + 7.0 });
}

/// A flamethrower's pilot flame at `at`, the nozzle looking along `fwd` (director, 2026-12-18): a small tongue of
/// fire always lit, made like the jet's stream: three strokes from the nozzle that reach ahead and curl gently up as
/// the heat rises, white-hot at the nozzle and cooler at the tip, flickering in length and width ([`pilot_flicker`]).
fn pilot(out: &mut Vec<Plume>, at: Vec3, fwd: Vec3, t: f32, seed: f32, c: &crate::presentation::tank_view::PilotFlameCfg) {
    let (len, wide) = pilot_flicker(t + seed, c.flicker_hz, c.flicker_k);
    let (l, r) = (c.length_m * len, c.radius_m * wide);
    // (ahead, up) of each stroke as shares of the length; its radius and heat as shares of the nozzle's
    let mut p = at;
    for (k, (ahead, up, rk, hk)) in [(0.45, 0.03, 1.0, 1.0), (0.33, 0.12, 0.85, 0.85), (0.22, 0.2, 0.65, 0.7)].into_iter().enumerate() {
        let seg = fwd * l * ahead + Vec3::Y * l * up;
        out.push(Plume { base: p, r: r * rk, h: 0.0, ball: false, seg, heat: c.heat * hk, albedo: 0.1, density: 0.25, wind: Vec2::ZERO, seed: seed + k as f32 });
        p += seg;
    }
}

/// The flamethrower's jet from `from` toward `to`: a stream of burning fuel along its ballistic arc, strokes from knot
/// to knot, thin and white-hot at the nozzle, wider, cooler and smokier as it flies; a pool burning where it lands.
/// The fuel's flow is the noise running along each stroke (post_fx_plumes.wesl). The further it is thrown the longer
/// it flies and so the higher it arcs and the wider it spreads (the director 2026-12-18: at 26 m it read as a beam).
fn jet(out: &mut Vec<Plume>, from: Vec3, to: Vec3, t: f32, seed: f32, billows: usize) {
    let d = (to - from).xz().length();
    let flight = 0.55 + d * 0.025;
    let spread = 1.0 + d / 30.0;
    let g = Vec3::new(0.0, -9.8, 0.0);
    let v = (to - from - 0.5 * g * flight * flight) / flight;
    // the stream sways as the nozzle is swung and the fuel breaks up: more toward its end
    let side = (to - from).cross(Vec3::Y).normalize_or_zero();
    let at = |f: f32| {
        let s = f * flight;
        let sway = side * (t * 7.0 + f * 6.0).sin() * 0.35 * f + Vec3::Y * (t * 5.0 + f * 9.0).cos() * 0.2 * f;
        from + v * s + 0.5 * g * s * s + sway
    };
    let n = 7;
    for k in 0..n {
        let (f0, f1) = (k as f32 / n as f32, (k + 1) as f32 / n as f32);
        let age = (f0 + f1) * 0.5;
        let a = at(f0);
        out.push(Plume {
            base: a,
            r: 0.2 + 1.05 * age * spread,
            h: 0.0,
            ball: false,
            seg: at(f1) - a,
            heat: 1.5 - 0.6 * age,
            albedo: 0.08,
            density: 0.25 + 0.6 * age,
            wind: Vec2::ZERO,
            seed: seed + k as f32,
        });
    }
    // the billows of the Studio's sheet (m51): balls of burning fuel rolling out along the stream, small and white-hot
    // at the nozzle, swelling, cooling and darkening as they fly, so the stream reads as fire and not as a beam
    for k in 0..billows {
        let f = (t * JET_BILLOW_HZ + k as f32 / billows.max(1) as f32 + seed * 0.13).fract();
        let p = at(f) + Vec3::Y * 0.35 * f * spread;
        out.push(Plume {
            base: p,
            r: (0.35 + 1.4 * f) * spread,
            h: 0.0,
            ball: true,
            seg: Vec3::ZERO,
            heat: 1.5 - 0.6 * f,
            albedo: 0.08,
            density: 0.35 + 0.6 * f,
            wind: Vec2::ZERO,
            seed: seed + 40.0 + k as f32,
        });
    }
    // and the oily black smoke the burning fuel throws up over the last third of its flight
    for k in 0..2 {
        let f = 0.7 + 0.15 * k as f32;
        let p = at(f) + Vec3::Y * (1.6 + 1.2 * k as f32) * spread;
        out.push(Plume { base: p, r: (1.1 + 0.4 * k as f32) * spread, h: 0.0, ball: true, seg: Vec3::ZERO, heat: 0.05, albedo: 0.05, density: 0.9, wind: Vec2::ZERO, seed: seed + 60.0 + k as f32 });
    }
    fire(out, to, 1.6, 1.4, 1.1, 12.0, 0.08, 1.0, Vec2::new(2.0, 1.0), seed + 20.0);
}

/// A gas cannon's cloud (the Studio's sheet m52) `age` seconds into its `life`, `r` metres wide on the ground at `at`:
/// low wide billows, yellow-green for gas ([`GAS_ALBEDO`], tinted in post_fx_plumes.wesl) with grey ones round its
/// edge, or all grey for smoke; it swells in its first second and a half, drifts a little with the wind and thins
/// away over its last four. `n` billows round the middle.
#[allow(clippy::too_many_arguments)]
fn gas_cloud(out: &mut Vec<Plume>, at: Vec3, r: f32, age: f32, life: f32, gas: bool, wind: Vec2, n: usize, seed: f32) {
    let grow = (age / 1.5).clamp(0.15, 1.0);
    let fade = ((life - age) / 4.0).clamp(0.0, 1.0);
    if fade <= 0.0 {
        return;
    }
    let drift = wind * (age * 0.04).min(1.0);
    let mid = at + Vec3::new(drift.x, 0.0, drift.y);
    let (core, edge) = if gas { (GAS_ALBEDO, 0.6) } else { (0.78, 0.7) };
    let ball = |base: Vec3, rr: f32, albedo: f32, density: f32, sd: f32| Plume { base, r: rr, h: 0.0, ball: true, seg: Vec3::ZERO, heat: 0.0, albedo, density, wind: Vec2::ZERO, seed: sd };
    out.push(ball(mid + Vec3::Y * (0.9 + 0.3 * grow), r * 0.5 * grow, core, 0.75 * fade, seed));
    for k in 0..n {
        let a = seed * 1.9 + k as f32 / n as f32 * std::f32::consts::TAU;
        let q = mid + Vec3::new(a.cos(), 0.0, a.sin()) * r * 0.55 * grow + Vec3::Y * (0.7 + 0.25 * ((k % 2) as f32));
        let albedo = if k % 3 == 2 { edge } else { core };
        out.push(ball(q, r * 0.42 * grow, albedo, 0.6 * fade, seed + 1.0 + k as f32));
    }
}

/// A pool of napalm burning on the ground (the Studio's sheet m51): a low carpet of flame `r` metres wide, glowing
/// orange over the scorched ground, under the fire's own column.
fn pool(out: &mut Vec<Plume>, at: Vec3, r: f32, heat: f32, seed: f32) {
    out.push(Plume { base: at - Vec3::Y * 0.1, r, h: 0.35, ball: false, seg: Vec3::ZERO, heat, albedo: 0.1, density: 0.55, wind: Vec2::ZERO, seed });
}

/// An explosion `age` seconds old of size `k` (`fx::blast_k`), living `life` seconds: a fireball swelling, rising and
/// cooling into black smoke, four puffs bursting out of it so it is not a sphere, three of dust rolling out along the
/// ground and settling; after its fire ([`BLAST_FIRE_S`]) the smoke goes on rising, widening and drifting with the
/// wind (`wind`, metres a second), thinning to nothing by the end of its life, two of its puffs merged into it.
fn blast(out: &mut Vec<Plume>, at: Vec3, age: f32, seed: f32, k: f32, life: f32, wind: Vec2) {
    let late = (age - BLAST_FIRE_S).max(0.0);
    let fade = smooth_out(late / (life - BLAST_FIRE_S).max(0.1));
    if fade <= 0.0 {
        return;
    }
    let r = (4.5 * (1.0 - (-age * 3.5).exp()) + 0.3) * k * (1.0 + 0.16 * late);
    let heat = (1.6 - age * 1.3).max(0.0);
    let drift = wind * age * 0.5;
    let mid = at + Vec3::new(drift.x, (1.0 + age.min(BLAST_FIRE_S) * 2.5 + late * 1.1) * k.sqrt(), drift.y);
    let ball = |base: Vec3, r: f32, heat: f32, albedo: f32, density: f32, seed: f32| Plume {
        base,
        r,
        h: 0.0,
        ball: true,
        seg: Vec3::ZERO,
        heat,
        albedo,
        density,
        wind: Vec2::ZERO,
        seed,
    };
    let dense = (0.5 + age.min(BLAST_FIRE_S) * 0.3) * fade;
    out.push(ball(mid, r, heat, 0.12, dense, seed));
    let puffs = if late > 0.0 { 2 } else { 4 };
    for i in 0..puffs {
        let a = seed * 2.4 + i as f32 * 1.57 + (seed * 7.1 + i as f32).sin() * 0.5;
        let dir = Vec3::new(a.cos(), 0.45 + 0.35 * (seed + i as f32 * 1.3).sin(), a.sin()).normalize();
        out.push(ball(mid + dir * r * 0.45, r * 0.7, heat * 0.5, 0.12, dense * 1.1, seed + 1.0 + i as f32));
    }
    let settle = (1.0 - age / BLAST_FIRE_S).max(0.0);
    if settle > 0.0 {
        for i in 0..3 {
            let b = seed * 1.7 + i as f32 * 2.09;
            let reach = r * (0.9 + 0.5 * age.min(1.0));
            let q = at + Vec3::new(b.cos() * reach, 0.6, b.sin() * reach);
            out.push(ball(q, (0.8 + 2.5 * (1.0 - (-age * 2.0).exp())) * k, 0.0, 0.55, 0.22 * settle, seed + 10.0 + i as f32));
        }
    }
}

/// 1 down to 0 as `t` goes 0 to 1, flat at both ends (one minus a smoothstep).
fn smooth_out(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    1.0 - t * t * (3.0 - 2.0 * t)
}

/// Smoke left behind when a fire goes out or a wreck stops smoking: its last column, rising, widening, drifting with
/// the wind and thinning away over `life` seconds, longer the more smoke the fire made ([`wisp_life`]).
#[derive(Clone, Copy, Debug)]
struct Wisp {
    plume: Plume,
    age: f32,
    life: f32,
}

impl Wisp {
    /// Its column `age` seconds after the fire went out, or `None` once it has thinned away.
    fn plume(&self, wind: Vec2) -> Option<Plume> {
        let f = smooth_out(self.age / self.life.max(0.1));
        if f <= 0.0 {
            return None;
        }
        let a = self.age;
        let mut p = self.plume;
        let d = wind * a * 0.6;
        p.base += Vec3::new(d.x, 1.4 * a, d.y);
        p.r *= 1.0 + 0.22 * a;
        p.heat = 0.0;
        p.density *= f;
        Some(p)
    }
}

/// How long the smoke of a fire that made `amount` of it (its density times its width, summed over the seconds it
/// burned) lingers once it is out, seconds: a quick blaze a few seconds, a wreck that burned a minute some twenty.
fn wisp_life(amount: f32) -> f32 {
    (WISP_MIN_S + WISP_K * amount.max(0.0).sqrt()).min(WISP_MAX_S)
}
/// See [`wisp_life`].
const WISP_MIN_S: f32 = 2.5;
/// See [`wisp_life`].
const WISP_K: f32 = 1.6;
/// See [`wisp_life`].
const WISP_MAX_S: f32 = 24.0;

/// What a burning thing is, to know it again next frame: a fire's cell, a Horde vehicle's or a transport's place in its
/// list.
type FireKey = (u8, i32, i32);

/// The smoke of the fires burning last frame (their tallest column and the smoke they have made), and the wisps of
/// those that went out.
#[derive(Default)]
struct Lingering {
    last: std::collections::HashMap<FireKey, (Plume, f32)>,
    wisps: Vec<Wisp>,
}

/// The lab's plumes for its case at `at` (the ground's height `g` at each place), at time `t`.
fn lab_plumes(case: &str, at: Vec3, t: f32, g: &dyn Fn(Vec2) -> f32) -> Vec<Plume> {
    let mut out = Vec::new();
    let p = |dx: f32, dz: f32| {
        let q = at.xz() + Vec2::new(dx, dz);
        Vec3::new(q.x, g(q), q.y)
    };
    let barrel = |out: &mut Vec<Plume>, q: Vec3, s: f32| fire(out, q + Vec3::Y * 0.9, 0.35, 1.6, 1.0, 10.0, 0.12, 0.6, Vec2::new(1.5, 0.8), s);
    let napalm = |out: &mut Vec<Plume>, q: Vec3, s: f32| {
        fire(out, q, 2.2, 1.8, 1.15, 20.0, 0.06, 1.1, Vec2::new(3.0, 1.5), s);
        pool(out, q, 2.6, 1.0, s + 3.0);
    };
    let vehicle = |out: &mut Vec<Plume>, q: Vec3, s: f32| fire(out, q + Vec3::Y * 1.2, 1.3, 2.8, 0.95, 26.0, 0.05, 1.3, Vec2::new(5.0, 2.0), s);
    let barn = |out: &mut Vec<Plume>, q: Vec3, s: f32| fire(out, q, 2.4, 3.5, 0.85, 22.0, 0.85, 0.8, Vec2::new(4.0, 2.0), s);
    match case {
        "fusto" => barrel(&mut out, p(4.0, 0.0), 1.0),
        "napalm" => napalm(&mut out, p(4.0, 2.0), 2.0),
        "getto" => jet(&mut out, p(-7.0, -3.0) + Vec3::Y * 1.4, p(6.0, 3.0), t, 3.0, JET_BILLOWS),
        "mezzo" => vehicle(&mut out, p(4.0, -2.0), 4.0),
        "gas" => gas_cloud(&mut out, p(4.0, 0.0), 8.0, 6.0, 20.0, true, Vec2::new(2.0, 1.0), GAS_BILLOWS, 6.0),
        "fumo" => gas_cloud(&mut out, p(4.0, 0.0), 8.0, 6.0, 20.0, false, Vec2::new(2.0, 1.0), GAS_BILLOWS, 7.0),
        "fienile" => barn(&mut out, p(5.0, 3.0), 5.0),
        "nessuno" => {}
        "esplosioni" => {
            for (k, (dx, dz)) in [(6.0, 0.0), (-6.0, 7.0), (9.0, -8.0)].into_iter().enumerate() {
                blast(&mut out, p(dx, dz), (t + k as f32) % 3.0, 50.0 + k as f32, 1.0, crate::systems::fx::blast_life(2.2), Vec2::ZERO);
            }
        }
        _ => {
            // the worst case: eight fires of every kind, three blasts one after another, the jet
            barrel(&mut out, p(-10.0, -8.0), 11.0);
            barrel(&mut out, p(-12.0, 6.0), 12.0);
            napalm(&mut out, p(9.0, -9.0), 13.0);
            vehicle(&mut out, p(12.0, 4.0), 14.0);
            vehicle(&mut out, p(-4.0, 12.0), 15.0);
            barn(&mut out, p(2.0, -14.0), 16.0);
            barn(&mut out, p(-15.0, -2.0), 17.0);
            napalm(&mut out, p(15.0, 12.0), 18.0);
            for k in 0..3 {
                let age = (t + k as f32) % 3.0;
                blast(&mut out, p(-3.0 + k as f32 * 5.0, -4.0 + k as f32 * 2.0), age, 30.0 + k as f32, 1.0, crate::systems::fx::blast_life(2.2), Vec2::ZERO);
            }
            let mut j = Vec::new();
            jet(&mut j, p(-6.0, 2.0) + Vec3::Y * 1.4, p(4.0, 7.0), t, 40.0, JET_BILLOWS);
            let room = MAX_PLUMES.saturating_sub(out.len());
            out.extend(j.into_iter().take(room));
        }
    }
    out.truncate(MAX_PLUMES);
    out
}

/// A stable seed for a place, so a fire keeps its look from frame to frame.
fn seed_at(at: Vec3) -> f32 {
    ((at.x * 0.371 + at.z * 0.713).sin() * 437.58).fract().abs() * 97.0
}

/// One source's plumes and how far it is from where the camera looks (the nearest are kept when there are too many).
struct Source {
    d2: f32,
    plumes: Vec<Plume>,
}

/// The game's fires as plumes, each frame: the fires burning on the map (gathered as `fire_cluster_m` says; ground
/// fires and napalm black, buildings and wood grey), the Horde's and our transports' vehicles burning and their wrecks
/// smoking, the bursts of the last seconds, the flamethrowers' streams and the fire drums. With more than the shader
/// takes, the nearest to where the camera looks win.
#[allow(clippy::too_many_arguments)]
fn gather(
    cfg: Res<GameConfig>,
    time: Res<Time>,
    fires: Option<Res<Fires>>,
    fx: Option<Res<Fx>>,
    fleet: Option<Res<Fleet>>,
    transports: Option<Res<Transports>>,
    drums: Query<&GlobalTransform, With<FireDrum>>,
    pilots: Query<&GlobalTransform, With<PilotFlame>>,
    rigs: Query<&RtsCamera>,
    mut plumes: ResMut<Plumes>,
    mut linger: Local<Lingering>,
    quality: Option<Res<super::quality::Quality>>,
    heavy: Option<Res<crate::systems::heavy::Heavy>>,
    inf: Option<Res<crate::systems::infantry::Infantry>>,
    asked: Option<ResMut<Asked>>,
) {
    let look = rigs.single().map_or(Vec2::ZERO, |r| r.focus);
    // the «bassa» quality and under (the director's UHD 770): fewer billows
    let light = quality.as_deref().and_then(|q| q.applied).is_some_and(|l| l <= 1);
    let billows = if light { JET_BILLOWS - 2 } else { JET_BILLOWS };
    let wind = Vec2::from(cfg.fx.wind) * WIND_DRIFT_S;
    let dt = time.delta_secs();
    let mut sources: Vec<Source> = Vec::new();
    let mut now: std::collections::HashMap<FireKey, (Plume, f32)> = std::collections::HashMap::new();
    let last = std::mem::take(&mut linger.last);
    // a fire known by `key` burns this frame: its tallest column is kept, and the smoke it has made grows
    let mut keep = |key: FireKey, out: &[Plume]| {
        if let Some(col) = out.iter().filter(|p| !p.ball && p.seg == Vec3::ZERO).max_by(|a, b| a.h.total_cmp(&b.h)) {
            let made = last.get(&key).map_or(0.0, |l| l.1) + col.density * col.r * dt;
            now.insert(key, (*col, made));
        }
    };
    let mut add = |at: Vec3, plumes: Vec<Plume>| {
        if !plumes.is_empty() {
            sources.push(Source { d2: at.xz().distance_squared(look), plumes });
        }
    };
    // the fires on the map, gathered
    if let Some(f) = fires.as_deref() {
        let cs = cfg.fx.fire_cluster_m.max(0.5);
        // (cell, sum of places by weight, weight, how many, how many on a voxel, napalm's sum)
        let mut groups: Vec<((i32, i32), Vec3, f32, f32, f32, f32)> = Vec::new();
        for (fire, (at, life)) in f.list.iter().zip(Fx::fire_lives(&f.list, f.t)) {
            if life <= 0.05 {
                continue;
            }
            let key = ((at.x / cs).floor() as i32, (at.z / cs).floor() as i32);
            let wood = if fire.voxel.is_some() { 1.0 } else { 0.0 };
            // a pool of the flamethrower's fuel burns bigger than a plain fire (fire.rs `napalm`)
            let life = life * (1.0 + fire.fuel);
            match groups.iter_mut().find(|g| g.0 == key) {
                Some(g) => {
                    g.1 += at * life;
                    g.2 += life;
                    g.3 += 1.0;
                    g.4 += wood;
                    g.5 += fire.fuel;
                }
                None => groups.push((key, at * life, life, 1.0, wood, fire.fuel)),
            }
        }
        for (key, sum, w, n, wood, fuel) in groups {
            let at = sum / w;
            let s = w.sqrt();
            let mut out = Vec::new();
            let albedo = FIRE_SMOKE_DARK + (FIRE_SMOKE_GREY - FIRE_SMOKE_DARK) * (wood / n);
            fire(&mut out, at - Vec3::Y * 0.2, (0.45 + 0.4 * s).min(2.6), (1.2 + 0.7 * s).min(4.0), (w / n).min(1.3), (8.0 + 5.0 * s).min(26.0), albedo, 0.7 + 0.15 * s.min(3.0), wind, seed_at(at));
            if fuel > 0.0 {
                pool(&mut out, at, (0.9 + 0.55 * s).min(3.2), (0.7 + 0.15 * fuel / n).min(1.2), seed_at(at) + 3.0);
            }
            keep((0, key.0, key.1), &out);
            add(at, out);
        }
    }
    // vehicles burning, wrecks smoking: the Horde's and our transports'
    let mut vehicle = |key: FireKey, pos: Vec2, y: f32, hit: &crate::systems::hittable::Hittable, now: f32, wreck_s: f32| {
        let at = Vec3::new(pos.x, y + 1.2, pos.y);
        let heat = if hit.alive() {
            if !hit.comps.burning(now) {
                return;
            }
            0.95
        } else if hit.wreck(now, wreck_s) {
            let age = now - hit.dead_t.unwrap_or(now);
            0.9 * (1.0 - age / wreck_s.max(1.0)).max(WRECK_EMBERS)
        } else {
            return;
        };
        let mut out = Vec::new();
        fire(&mut out, at, 1.3, 2.8, heat, 26.0, 0.05, 1.3, wind * 1.5, seed_at(at));
        keep(key, &out);
        add(at, out);
    };
    if let Some(fl) = fleet.as_deref() {
        for (i, v) in fl.vehs.iter().enumerate() {
            vehicle((1, i as i32, 0), v.d.pos, v.y, &v.hit, fl.now, fl.wreck_s);
        }
    }
    if let Some(tr) = transports.as_deref() {
        for (i, v) in tr.list.iter().enumerate() {
            vehicle((2, i as i32, 0), v.d.pos, v.y, &v.hit, tr.now, tr.wreck_s);
        }
    }
    // the burnt dead smoking a while (the director, 2026-12-20; soldier_model::death_looks): a thin dark column over
    // each body, its embers dying and its smoke thinning over `smolder_s`
    if let Some(inf) = inf.as_deref() {
        let sm = &cfg.soldier_model;
        for m in inf.squads.iter().flat_map(|q| q.soldiers.iter()) {
            if m.alive() || m.dead_s >= sm.smolder_s || super::soldier_model::DeathLook::of(m.fell, sm.blown_share) != super::soldier_model::DeathLook::Burnt {
                continue;
            }
            let k = 1.0 - m.dead_s / sm.smolder_s.max(1.0);
            let at = Vec3::new(m.pos.x, m.y + 0.2, m.pos.y);
            let mut out = Vec::new();
            fire(&mut out, at, 0.35, 0.5, 0.5 * k, 3.0 + 4.0 * k, 0.08, 0.2 + 0.6 * k, wind, seed_at(at));
            add(at, out);
        }
    }
    if let Some(fx) = fx.as_deref() {
        // the bursts: their fireball and smoke, as big as their blast
        for b in &fx.blasts {
            let mut out = Vec::new();
            blast(&mut out, b.at, fx.t - b.t, seed_at(b.at), blast_k(b.r), blast_life(b.r), Vec2::from(cfg.fx.wind));
            add(b.at, out);
        }
        // the gas cannon's clouds, of gas and of smoke
        if let Some(h) = heavy.as_deref() {
            let n = if light { GAS_BILLOWS / 2 } else { GAS_BILLOWS };
            for c in &h.gas {
                let at = Vec3::new(c.at.x, c.y, c.at.y);
                let mut out = Vec::new();
                gas_cloud(&mut out, at, c.r, h.t - c.born, c.until - c.born, c.gas, wind, n, seed_at(at));
                add(at, out);
            }
        }
        // the flamethrowers' streams
        for j in &fx.jets {
            let mut out = Vec::new();
            jet(&mut out, j.from, j.to, time.elapsed_secs(), seed_at(j.from), billows);
            add(j.from, out);
        }
    }
    for at in &drums {
        let q = at.translation();
        let mut out = Vec::new();
        fire(&mut out, q + Vec3::Y * 0.9, 0.35, 1.6, 1.0, 10.0, 0.12, 0.6, wind * 0.5, seed_at(q));
        add(q, out);
    }
    // the flamethrowers' pilot flames, always lit at the nozzle
    if let Some(c) = &cfg.tank_model.pilot_flame {
        for at in &pilots {
            let q = at.translation();
            let fwd = at.affine().transform_vector3(Vec3::Z).normalize_or(Vec3::Z);
            let mut out = Vec::new();
            pilot(&mut out, q, fwd, time.elapsed_secs(), 3.0, c); // a fixed seed: the noise must not jump as the tank moves
            add(q, out);
        }
    }
    // what other drawings asked for this frame (the mech's Jump Jets)
    if let Some(mut asked) = asked {
        for (at, out) in asked.0.drain(..) {
            add(at, out);
        }
    }
    // the fires that went out since last frame leave their smoke to thin away; the wisps age
    let gone: Vec<Wisp> = last
        .iter()
        .filter(|(k, _)| !now.contains_key(*k))
        .map(|(_, &(plume, made))| Wisp { plume, age: 0.0, life: wisp_life(made) })
        .collect();
    linger.wisps.extend(gone);
    linger.last = now;
    let w = Vec2::from(cfg.fx.wind);
    linger.wisps.retain_mut(|x| {
        x.age += dt;
        x.age < x.life
    });
    for x in &linger.wisps {
        if let Some(p) = x.plume(w) {
            sources.push(Source { d2: p.base.xz().distance_squared(look), plumes: vec![p] });
        }
    }
    sources.sort_by(|a, b| a.d2.total_cmp(&b.d2));
    plumes.0.clear();
    for s in sources {
        if plumes.0.len() + s.plumes.len() > MAX_PLUMES {
            continue;
        }
        plumes.0.extend(s.plumes);
    }
}

/// The lab, from `RUSTLINE_PLUME_LAB`: its plumes laid where the camera looks once the map stands.
fn run_lab(time: Res<Time>, lab: Option<ResMut<Lab>>, map: Option<Res<VoxelMap>>, rigs: Query<&RtsCamera>, mut plumes: ResMut<Plumes>) {
    let (Some(mut lab), Some(map)) = (lab, map) else { return };
    // the measure: every 300 frames, their mean and their 99th percentile on stderr
    lab.frames.push(time.delta_secs() * 1000.0);
    if lab.frames.len() == 300 {
        let mut v = std::mem::take(&mut lab.frames);
        v.sort_by(f32::total_cmp);
        let mean = v.iter().sum::<f32>() / v.len() as f32;
        eprintln!("plume lab {}: {mean:.2} ms mean, {:.2} ms p99", lab.case, v[296]);
    }
    // where the camera looks now: the shot runs move the camera after the map stands
    let Ok(rig) = rigs.single() else { return };
    let f = rig.focus;
    lab.at = Some(Vec3::new(f.x, map.height_at(f.x, f.y), f.y));
    let at = lab.at.expect("set above");
    let g = |q: Vec2| map.height_at(q.x, q.y);
    plumes.0 = lab_plumes(&lab.case, at, time.elapsed_secs(), &g);
}

/// Each frame: the plumes into the voxel material, and their flames' light into the lamps the fires leave free.
#[allow(clippy::type_complexity)]
fn feed(
    mut commands: Commands,
    time: Res<Time>,
    plumes: Res<Plumes>,
    boxes: Query<&MeshMaterial3d<VoxelMaterial>>,
    mut materials: ResMut<Assets<VoxelMaterial>>,
    mut cams: Query<(Entity, &Camera, &GlobalTransform, Option<&mut PlumeView>, Option<&super::pixel_units::PixelView>), With<RtsCamera>>,
    smoke: Option<Res<SmokeXrayMat>>,
    mut smoke_mats: ResMut<Assets<SmokeXrayMaterial>>,
    mut was: Local<usize>,
) {
    let n = plumes.0.len().min(MAX_PLUMES);
    if n == 0 && *was == 0 {
        return;
    }
    *was = n;
    let Ok(handle) = boxes.single() else { return };
    let Some(mut m) = materials.get_mut(&handle.0) else { return };
    for (i, p) in plumes.0.iter().take(n).enumerate() {
        m.params.plumes[i * 3..i * 3 + 3].copy_from_slice(&p.rows());
    }
    m.params.plume_n = Vec4::new(n as f32, 0.0, 0.0, 0.0);
    // our units' green twins where the smoke hides them (aids.rs SmokeXrayMaterial)
    if let Some(sm) = smoke.as_ref().and_then(|h| smoke_mats.get_mut(&h.0)) {
        let mut sm = sm;
        sm.p.count.x = n as f32;
        sm.p.plumes = m.params.plumes;
    }
    // the fullscreen pass's view of them (plumes_pass.rs): drawn over the units too
    for (e, cam, at, view, pixel) in &mut cams {
        let clip_from_world = cam.clip_from_view() * at.to_matrix().inverse();
        let v = PlumeView {
            world_from_clip: clip_from_world.inverse(),
            cam: at.translation().extend(time.elapsed_secs_wrapped()),
            sun: m.params.sun.truncate().extend(0.0),
            sun_light: m.params.sun_light,
            hemi_sky: m.params.hemi_sky,
            // with the pixel filter on, the smoke, the fire and the blasts go in its blocks too (y: the side, pixels)
            // (zw: the grid's shift, so its blocks are the units')
            count: Vec4::new(n as f32, pixel.and_then(|v| v.blocks()).unwrap_or(0.0), 0.0, 0.0)
                .with_zw(pixel.map_or(Vec2::ZERO, |v| v.shift())),
            plumes: m.params.plumes,
        };
        match view {
            Some(mut old) => *old = v,
            None => {
                commands.entity(e).insert(v);
            }
        }
    }
    let mut hot: Vec<&Plume> = plumes.0.iter().filter(|p| p.heat > 0.5 && !p.ball).collect();
    hot.sort_by(|a, b| (b.heat * b.r).total_cmp(&(a.heat * a.r)));
    let free: Vec<usize> = (0..4).filter(|i| m.params.lamps[i * 2 + 1].truncate() == Vec3::ZERO).collect();
    for (i, p) in free.into_iter().zip(hot) {
        let flicker = 0.85 + 0.15 * (p.seed * 13.0 + p.base.x).sin();
        m.params.lamps[i * 2] = (p.base + Vec3::Y * (p.h * 0.4 + 0.5)).extend(8.0 + p.r * 4.0);
        m.params.lamps[i * 2 + 1] = (Vec3::new(1.0, 0.45, 0.12) * 2.2 * p.heat * flicker).extend(0.0);
    }
}

/// The film (`RUSTLINE_PLUME_VIDEO=<folder>`): time steps a fixed 1/30 s a frame (in the lab the camera comes
/// close), and after `warm` frames each of the next `frames` goes to `<folder>/f0000.png`...; the run ends when the
/// last is written.
#[derive(Resource, Debug)]
struct Film {
    dir: std::path::PathBuf,
    frame: u32,
    warm: u32,
    frames: u32,
    /// Frames written so far, and frames gone by since the last.
    shot: u32,
    tail: u32,
}

/// Whether the film rolls (`RUSTLINE_PLUME_VIDEO` on): a script running the game (the sandbox's automatic player)
/// turns it on for what it wants filmed; absent, the film rolls once its warm-up is past.
#[derive(Resource, Debug, Default)]
pub struct FilmGate(pub bool);

/// Frames of warm-up by default (the map stands, the fires catch), frames filmed by default (30 a second), then frames
/// to let the last screenshots reach the disk.
const FILM_WARM: u32 = 90;
const FILM_FRAMES: u32 = 240;
const FILM_TAIL: u32 = 40;

fn film(
    mut commands: Commands,
    film: Option<ResMut<Film>>,
    (lab, gate): (Option<Res<Lab>>, Option<Res<FilmGate>>),
    mut rigs: Query<&mut RtsCamera>,
    mut exit: MessageWriter<AppExit>,
) {
    use bevy::render::view::screenshot::{Screenshot, save_to_disk};
    let Some(mut film) = film else { return };
    film.frame += 1;
    if lab.is_some()
        && let Ok(mut rig) = rigs.single_mut()
    {
        rig.dist = 34.0;
    }
    let rolling = film.frame > film.warm && gate.is_none_or(|g| g.0);
    if rolling && film.shot < film.frames {
        let path = film.dir.join(format!("f{:04}.png", film.shot));
        commands.spawn(Screenshot::primary_window()).observe(save_to_disk(path));
        film.shot += 1;
    } else if film.shot >= film.frames {
        film.tail += 1;
        if film.tail > FILM_TAIL {
            exit.write(AppExit::Success);
        }
    }
}

/// `RUSTLINE_DAM_DEMO`: the charge's fuse, and whether it is set.
#[derive(Resource, Debug)]
struct DamDemo {
    fuse: f32,
    set: bool,
}

/// The dam's demo: the camera on the dam and the camp under it (from the gorge's far side, the dam's face to the
/// camera), and once a charge in the gate's niche.
fn dam_demo(mut demo: ResMut<DamDemo>, land: Option<Res<crate::world::MapLand>>, charges: Option<ResMut<crate::systems::charges::Charges>>, mut rigs: Query<&mut RtsCamera>) {
    let Some(mark) = land.as_ref().and_then(|l| l.dam.as_ref()) else { return };
    let (niche, camp) = (Vec2::new(mark.niche[0], mark.niche[2]), Vec2::from(mark.camp));
    let toward = (niche - camp).normalize_or(Vec2::X);
    for mut rig in &mut rigs {
        rig.focus = camp.lerp(niche, 0.45);
        rig.dist = 105.0;
        // 0 looks north (-z): the camera on the camp's side, looking toward the dam
        let yaw = toward.x.atan2(-toward.y);
        (rig.yaw, rig.yaw_target) = (yaw, yaw);
    }
    if !demo.set
        && let Some(mut c) = charges
    {
        c.0.push(crate::systems::charges::Charge { at: Vec3::from(mark.niche), left_s: demo.fuse, kg: None });
        demo.set = true;
    }
}

/// `RUSTLINE_SLIDE_DEMO`: the charge's fuse, and whether it is set.
#[derive(Resource, Debug)]
struct SlideDemo {
    fuse: f32,
    set: bool,
}

/// The rockslide's demo (S6): the camera on the first slide over a road, from below it (the slope facing the camera),
/// and once a charge on its top.
fn slide_demo(mut demo: ResMut<SlideDemo>, land: Option<Res<crate::world::MapLand>>, charges: Option<ResMut<crate::systems::charges::Charges>>, mut rigs: Query<&mut RtsCamera>) {
    let Some(land) = land else { return };
    let Some(mark) = land.slides.iter().find(|m| m.road).or(land.slides.first()) else { return };
    let toward = (mark.top - mark.foot).normalize_or(Vec2::Y);
    for mut rig in &mut rigs {
        rig.focus = mark.foot.lerp(mark.top, 0.4);
        rig.dist = 85.0;
        let yaw = toward.x.atan2(-toward.y);
        (rig.yaw, rig.yaw_target) = (yaw, yaw);
    }
    if !demo.set
        && let Some(mut c) = charges
    {
        let n = land.land.n;
        let h = land.land.hf[(mark.top.x.max(0.0) as usize).min(n - 1) + n * (mark.top.y.max(0.0) as usize).min(n - 1)];
        c.0.push(crate::systems::charges::Charge { at: Vec3::new(mark.top.x, h + 0.5, mark.top.y), left_s: demo.fuse, kg: None });
        demo.set = true;
    }
}

/// The plumes, and the lab when `RUSTLINE_PLUME_LAB` names a case.
pub struct PlumesPlugin;

impl Plugin for PlumesPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Plumes>().init_resource::<Asked>();
        if let Ok(case) = std::env::var("RUSTLINE_PLUME_LAB") {
            app.insert_resource(Lab { case, at: None, frames: Vec::new() });
        }
        if let Some(dir) = std::env::var_os("RUSTLINE_PLUME_VIDEO") {
            let dir = std::path::PathBuf::from(dir);
            let _ = std::fs::create_dir_all(&dir);
            let n = |k: &str, d: u32| std::env::var(k).ok().and_then(|v| v.parse().ok()).unwrap_or(d);
            let (warm, frames) = (n("RUSTLINE_PLUME_VIDEO_WARM", FILM_WARM), n("RUSTLINE_PLUME_VIDEO_FRAMES", FILM_FRAMES));
            // the sandbox's automatic player says when to roll
            if std::env::var_os("RUSTLINE_SANDBOX_QA").is_some() {
                app.insert_resource(FilmGate(false));
            }
            let step = std::env::var("RUSTLINE_PLUME_VIDEO_STEP").ok().and_then(|v| v.parse::<f64>().ok()).unwrap_or(1.0 / 30.0);
            app.insert_resource(Film { dir, frame: 0, warm, frames, shot: 0, tail: 0 })
                .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(std::time::Duration::from_secs_f64(step)))
                .add_systems(Update, film);
        }
        if let Some(fuse) = std::env::var("RUSTLINE_DAM_DEMO").ok().and_then(|v| v.parse::<f32>().ok()) {
            app.insert_resource(DamDemo { fuse, set: false })
                .add_systems(Update, dam_demo.after(super::camera::follow_tank).before(super::camera::rts_apply));
        }
        if let Some(fuse) = std::env::var("RUSTLINE_SLIDE_DEMO").ok().and_then(|v| v.parse::<f32>().ok()) {
            app.insert_resource(SlideDemo { fuse, set: false })
                .add_systems(Update, slide_demo.after(super::camera::follow_tank).before(super::camera::rts_apply));
        }
        app.add_systems(Update, (gather.run_if(not(resource_exists::<Lab>)).in_set(GatherPlumes), run_lab, feed).chain().after(super::glow::light_lamps));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_case_fits_the_shader() {
        for case in ["fusto", "napalm", "getto", "mezzo", "gas", "fumo", "fienile", "esplosioni", "peggiore"] {
            for t in [0.0, 1.3, 2.9] {
                let v = lab_plumes(case, Vec3::ZERO, t, &|_| 0.0);
                assert!(!v.is_empty() && v.len() <= MAX_PLUMES, "{case}: {}", v.len());
                assert!(v.iter().all(|p| p.r > 0.0 && p.density > 0.0), "{case}");
            }
        }
    }

    #[test]
    fn a_blast_swells_and_cools() {
        let (mut a, mut b) = (Vec::new(), Vec::new());
        let life = crate::systems::fx::blast_life(2.2);
        blast(&mut a, Vec3::ZERO, 0.1, 0.0, 1.0, life, Vec2::ZERO);
        blast(&mut b, Vec3::ZERO, 1.5, 0.0, 1.0, life, Vec2::ZERO);
        assert!(b[0].r > a[0].r && b[0].heat < a[0].heat);
    }

    #[test]
    fn a_blasts_smoke_rises_and_thins_away_instead_of_vanishing() {
        // Arrange: a full blast's life and its smoke at the fireball's end, half way through its smoke, near its end
        let life = crate::systems::fx::blast_life(2.2);
        let at = |age: f32| {
            let mut v = Vec::new();
            blast(&mut v, Vec3::ZERO, age, 0.0, 1.0, life, Vec2::new(1.0, 0.0));
            v
        };
        let (fire_end, mid, late) = (at(BLAST_FIRE_S), at((BLAST_FIRE_S + life) / 2.0), at(life - 0.3));
        // Assert: still there long after the fireball, higher, wider, drifting downwind and thinner; gone at its end
        assert!(life > 8.0, "a full blast smokes for {life} s");
        assert!(!mid.is_empty() && mid[0].base.y > fire_end[0].base.y && mid[0].r > fire_end[0].r && mid[0].base.x > fire_end[0].base.x);
        assert!(mid[0].density < fire_end[0].density && late[0].density < mid[0].density * 0.3, "{} {} {}", fire_end[0].density, mid[0].density, late[0].density);
        assert!(at(life + 0.1).is_empty());
    }

    #[test]
    fn a_fire_gone_out_leaves_its_smoke_longer_the_more_it_made() {
        let col = Plume { base: Vec3::ZERO, r: 1.0, h: 10.0, ball: false, seg: Vec3::ZERO, heat: 0.5, albedo: 0.1, density: 1.0, wind: Vec2::ZERO, seed: 0.0 };
        assert!(wisp_life(1.0) < 5.0 && wisp_life(100.0) > 15.0 && wisp_life(1.0e6) <= WISP_MAX_S);
        let w = Wisp { plume: col, age: 0.0, life: wisp_life(40.0) };
        let later = Wisp { age: w.life * 0.6, ..w };
        let (p0, p1) = (w.plume(Vec2::X).expect("smoking"), later.plume(Vec2::X).expect("thinning"));
        assert!(p1.density < p0.density && p1.base.y > p0.base.y && p1.r > p0.r && p1.heat == 0.0);
        assert!(Wisp { age: w.life, ..w }.plume(Vec2::X).is_none());
    }
}
