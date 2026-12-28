//! The hovertank seen flying (the director, 2026-12-24: «Aggiungo polvere e luce sotto l'hovertank, per far vedere che
//! vola?» «Si»). Its half metre of air (suspension.rs) is three pixels at the usual zoom; what tells it flies:
//!
//! - the air pushed out from under it: a low, thin veil of dust all round the hull, front and sides too, running out
//!   and fading (wide, see-through puffs laid evenly round the ring, fx.rs `Kind::Veil`, drawn in the pixel filter's
//!   blocks), of the colour of the ground under it (sand much, earth less, asphalt almost none, though every ground
//!   gives some as it sets off or brakes), light but there when it stands, more as it sets off, brakes, turns or kicks
//!   back at a shot, and a trail behind it at speed;
//! - over water, low spray and foam round it instead, and a wake;
//! - a blue glow under it (the director, 2026-12-24: «Metti un flow più forte sotto all'hovertank», «Si il bagliore»):
//!   light of its jets' colour on the ground round it, out past the hull's edges, strongest near it and fading, one of
//!   the voxels' four lamps (the ones the blasts and fires light, glow.rs; no polygon, no outline), up high enough to
//!   reach past the hull; it pulses lightly standing and grows as it sets off, speeds and fires; the dust, spray and
//!   foam born near it take some of its colour; and two lights for the models, one out of each side at the ground (the
//!   glow thrown back up onto the hull's sides and the men near).
//!
//! The player's hovertank (its rig flies, vehicle_model.rs) and the Rats' (the field's hulls that hover, VehDef::hover),
//! the Rats' only where the fog lets it be seen. Nothing when it is destroyed. The height is not touched. The numbers
//! are `[tank_model] hover_fx` (config/game.toml); the quality level scales the dust; the glow on the ground stays at
//! every level from `lamp_level`, the models' lights from `light_level`.

use std::collections::HashMap;

use bevy::prelude::*;
use serde::Deserialize;

use super::{vehicle_model::TankRig, voxel_render::VoxelMaterial};
use crate::{
    config::GameConfig,
    horde::Fleet,
    systems::{
        combat::Battle,
        fx::{self, Fx, Kind, Puff},
        gunnery::Gun,
        tank::{Ground, Tank, ang_diff, turn},
    },
    world::VoxelMap,
};

/// `[tank_model] hover_fx`: the hovertank's dust, spray and lights. All off by default.
#[derive(Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(deny_unknown_fields, default)]
pub struct HoverFxCfg {
    /// On.
    pub on: bool,
    /// The ring the dust leaves from: half the hull's width and length, metres (an ellipse round the belly).
    pub half_m: [f32; 2],
    /// The strength standing still, moving at `speed_ref_mps`, and from a change of speed or of heading or a shot,
    /// added; never over `k_max`.
    pub k_still: f32,
    /// See `k_still`.
    pub k_move: f32,
    /// See `k_still`.
    pub k_kick: f32,
    /// See `k_still`.
    pub k_max: f32,
    /// The speed that gives all of `k_move`, m/s; the speed change (m/s²) and turn (rad/s) that give all of `k_kick`;
    /// how long a shot's kick lasts, seconds.
    pub speed_ref_mps: f32,
    /// See `speed_ref_mps`.
    pub accel_ref: f32,
    /// See `speed_ref_mps`.
    pub turn_ref: f32,
    /// See `speed_ref_mps`.
    pub kick_s: f32,
    /// Puffs a second at strength 1; their size, life, rise (metres, seconds) and how fast they go out, m/s.
    pub dust_rate: f32,
    /// See `dust_rate`.
    pub dust_m: f32,
    /// See `dust_rate`.
    pub dust_life_s: f32,
    /// See `dust_rate`.
    pub dust_rise_m: f32,
    /// See `dust_rate`.
    pub dust_out_mps: f32,
    /// The veil's opacity at strength 0 and 1 (each puff's; they overlap).
    pub dust_alpha: [f32; 2],
    /// While it sets off, brakes, turns or fires, every ground gives at least this share of its dust (asphalt's own is
    /// almost none).
    pub kick_ground: f32,
    /// The share of the puffs left behind it at `speed_ref_mps` (its trail).
    pub trail: f32,
    /// How much dust each ground gives, by material (`SAND`, `ASPHALT` ...), 0-1; `dust_other` for the rest.
    pub dust_k: HashMap<String, f32>,
    /// See `dust_k`.
    pub dust_other: f32,
    /// The haze the ground's colour is lightened toward (sRGB hex) and by how much, 0-1.
    pub haze: String,
    /// See `haze`.
    pub haze_k: f32,
    /// Over water: drops a second at strength 1, their speed up and out (m/s), size (m); foam puffs per drop.
    pub spray_rate: f32,
    /// See `spray_rate`.
    pub spray_up_mps: f32,
    /// See `spray_rate`.
    pub spray_out_mps: f32,
    /// See `spray_rate`.
    pub spray_m: f32,
    /// See `spray_rate`.
    pub foam: f32,
    /// The jets' colour (sRGB hex): the lights'.
    pub col: String,
    /// The light on the ground (a voxel lamp): its strength (times the colour, linear), height over the ground and
    /// reach, metres; how many hovertanks at most take one.
    pub lamp_k: f32,
    /// See `lamp_k`.
    pub lamp_y_m: f32,
    /// See `lamp_k`.
    pub lamp_range_m: f32,
    /// See `lamp_k`.
    pub lamp_max: usize,
    /// The glow's reach standing still, metres, growing to `lamp_range_m` as it moves (0: `lamp_range_m` always). A
    /// strong glow standing reads as a pool of water (the coordinator, 2026-12-25).
    pub lamp_range_still_m: f32,
    /// The glow's strength over water (the tint does not reach the water's face: its light must).
    pub lamp_k_wet: f32,
    /// How far the glow turns the ground it lights toward its colour, at the ground's own brightness (the voxels'
    /// shader): blue on sand by day, where light alone only whitens it.
    pub lamp_tint: f32,
    /// The light for the models: its strength (lumens), reach and height over the ground, metres.
    pub light_lm: f32,
    /// See `light_lm`.
    pub light_range_m: f32,
    /// See `light_lm`.
    pub light_y_m: f32,
    /// The dust's share at each quality level (minima, bassa, media, alta), and the lowest level with the models'
    /// lights.
    pub level_k: [f32; 4],
    /// See `level_k`.
    pub light_level: usize,
    /// The lowest quality level with the glow on the ground (0: all).
    pub lamp_level: usize,
    /// The glow's share standing still (strength `k_still`), growing to all of it at `k_max`; a slow pulse of `pulse`
    /// either way, `pulse_hz` a second.
    pub glow_still: f32,
    /// See `glow_still`.
    pub pulse: f32,
    /// See `glow_still`.
    pub pulse_hz: f32,
    /// How much of the jets' colour the dust, the spray and the foam born near the hull take, 0-1.
    pub tint: f32,
    /// The models' lights stand this far out of each side of the hull, at `light_y_m` over the ground.
    pub light_out_m: f32,
}

/// The hovertanks' dust, spray and lights.
pub struct HoverFxPlugin;

impl Plugin for HoverFxPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Hovers>()
            .add_systems(Update, (hover_fx.after(super::vehicle_model::rig_tank), hover_lamps.after(super::glow::light_lamps)).chain().run_if(resource_exists::<VoxelMap>));
        if std::env::var_os("RUSTLINE_HOVER_SUOLI").is_some() {
            app.add_systems(Update, ground_probe.run_if(resource_exists::<VoxelMap>));
        }
        if ["RUSTLINE_HOVER_FUOCO", "RUSTLINE_HOVER_RATTO", "RUSTLINE_HOVER_VIA"].iter().any(|k| std::env::var_os(k).is_some()) {
            app.add_systems(
                RunFixedMainLoop,
                hover_demo.after(super::tank_view::read_controls).in_set(bevy::app::RunFixedMainLoopSystems::BeforeFixedMainLoop),
            );
        }
    }
}

/// One hovertank's state between frames: where it was, its speed, its change of speed and turn, its kick, the puffs
/// owed, its light for the models.
#[derive(Clone, Debug, Default)]
struct Source {
    prev: Option<(Vec2, f32)>,
    vel: Vec2,
    accel: f32,
    turn: f32,
    kick: f32,
    cool: f32,
    owed: f32,
    /// Where round the ring the last puff left (radians): each next one a golden angle on, so the veil goes evenly
    /// all round.
    phase: f32,
    lights: Vec<Entity>,
}

/// The hovertanks in play by key (0 the player's, 1 + id a Rats' vehicle), their ground lights this frame (where, its
/// light), the lamp slots written last frame and with what, the dice; for the proof's log, the system's time summed
/// (microseconds) over so many frames.
#[derive(Resource, Default)]
struct Hovers {
    by: HashMap<u32, Source>,
    lamps: Vec<(Vec4, Vec4)>,
    held: Vec<(usize, Vec4)>,
    dice: u32,
    cpu: (f64, u32),
}

impl Hovers {
    /// A die in [0, 1).
    fn roll(&mut self) -> f32 {
        let mut x = self.dice.max(1);
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.dice = x;
        (x >> 8) as f32 / (1u32 << 24) as f32
    }
}

/// How strongly a hovertank stirs the ground: `k_still` standing, more with its speed (m/s), its change of speed
/// (m/s²), its turn (rad/s) and a shot's kick (0-1), never over `k_max`.
pub fn strength(c: &HoverFxCfg, speed: f32, accel: f32, turn: f32, kick: f32) -> f32 {
    let moving = (speed / c.speed_ref_mps.max(1e-3)).min(1.0);
    (c.k_still + c.k_move * moving + c.k_kick * change(c, accel, turn, kick)).clamp(0.0, c.k_max)
}

/// How strong its glow is, 0-1 and a little over: `glow_still` at strength `k_still`, all of it at `k_max`, with a slow
/// pulse of `pulse` at `t` seconds (`seed` sets it apart from another hovertank's).
pub fn glow(c: &HoverFxCfg, k: f32, t: f32, seed: f32) -> f32 {
    let up = ((k - c.k_still) / (c.k_max - c.k_still).max(1e-3)).clamp(0.0, 1.0);
    (c.glow_still + (1.0 - c.glow_still) * up) * (1.0 + c.pulse * (std::f32::consts::TAU * c.pulse_hz * t + seed).sin())
}

/// How far its glow reaches at strength `k`, metres: `lamp_range_still_m` at `k_still`, `lamp_range_m` at `k_max`
/// (`lamp_range_m` always with no reach standing still).
pub fn reach(c: &HoverFxCfg, k: f32) -> f32 {
    if c.lamp_range_still_m <= 0.0 {
        return c.lamp_range_m;
    }
    let up = ((k - c.k_still) / (c.k_max - c.k_still).max(1e-3)).clamp(0.0, 1.0);
    c.lamp_range_still_m + (c.lamp_range_m - c.lamp_range_still_m) * up
}

/// How much a hovertank changes its motion, 0-1: its change of speed (m/s²), its turn (rad/s), a shot's kick.
pub fn change(c: &HoverFxCfg, accel: f32, turn: f32, kick: f32) -> f32 {
    (accel / c.accel_ref.max(1e-3) + turn.abs() / c.turn_ref.max(1e-3) + kick).min(1.0)
}

/// Dust puffs a second at strength `k` changing its motion by `change` over ground giving `ground_k`, at the quality
/// level's share `level_k`: every ground gives at least `kick_ground` of `change`.
pub fn dust_rate(c: &HoverFxCfg, k: f32, change: f32, ground_k: f32, level_k: f32) -> f32 {
    c.dust_rate * k * ground_k.max(c.kick_ground * change) * level_k
}

/// The golden angle, radians: a puff each this far round the ring from the last leaves no side bare for long.
const GOLDEN: f32 = 2.399_963;

/// The next place round the ring after `phase` (radians, 0 the right side, π/2 the nose).
pub fn next_round(phase: f32) -> f32 {
    (phase + GOLDEN).rem_euclid(std::f32::consts::TAU)
}

/// How much dust ground of material `name` gives.
pub fn dust_k(c: &HoverFxCfg, name: &str) -> f32 {
    c.dust_k.get(name).copied().unwrap_or(c.dust_other)
}

/// A point of the ring round a hull at `pos` heading `heading` (forward (sin, cos)), at `ang` round it (0 its right
/// side, π/2 its nose), and the way out from it there.
pub fn ring_point(half: Vec2, pos: Vec2, heading: f32, ang: f32) -> (Vec2, Vec2) {
    let local = Vec2::new(half.x * ang.cos(), half.y * ang.sin());
    let out = Vec2::new(ang.cos() / half.x.max(1e-3), ang.sin() / half.y.max(1e-3)).normalize_or_zero();
    (pos + turn(local, heading), turn(out, heading))
}

/// `col` (sRGB hex) moved `k` of the way toward `to`.
fn mix(col: u32, to: u32, k: f32) -> u32 {
    let ch = |c: u32, s: u32| (((c >> s) & 255) as f32 * (1.0 - k) + ((to >> s) & 255) as f32 * k).round().clamp(0.0, 255.0) as u32;
    ch(col, 16) << 16 | ch(col, 8) << 8 | ch(col, 0)
}

/// A hex colour, `#rrggbb` or `rrggbb`.
fn hex(s: &str) -> u32 {
    u32::from_str_radix(s.trim_start_matches('#'), 16).unwrap_or(0xffffff)
}

/// The ground under `p` (its top at `top`, the water's included): its material's name and colour, the first solid
/// voxel from the top down to 3 m under it; and the water's surface when there is water there.
fn under(map: &VoxelMap, p: Vec2, top: f32) -> (Option<(String, u32)>, Option<f32>) {
    let water = fx::water_at(map, Vec3::new(p.x, top - 0.1, p.y));
    let vm = map.voxel_m;
    let (x, z) = ((p.x / vm).floor() as i32, (p.y / vm).floor() as i32);
    let (hi, lo) = (((top + 0.2) / vm).floor() as i32, ((top - 3.0) / vm).floor() as i32);
    let mat = (lo..=hi).rev().map(|y| map.world.get(x, y, z).0).find(|&m| m != 0 && m != map.ids.water).and_then(|m| map.materials.get(m)).map(|d| (d.name.clone(), d.color));
    (mat, water)
}

/// A hovertank this frame: its key, where, heading, the ground's (or the water's) height under it, its gun's recoil
/// (the player's) and its reload (a Rats').
struct Seen {
    key: u32,
    pos: Vec2,
    heading: f32,
    y: f32,
    recoil: f32,
    cool: f32,
}

/// Each frame, after the rigs: the dust, spray and lights of every hovertank seen; the light of one gone
/// removed.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn hover_fx(
    mut commands: Commands,
    cfg: Res<GameConfig>,
    time: Res<Time>,
    map: Res<VoxelMap>,
    (battle, fleet, fog, quality): (Option<Res<Battle>>, Option<Res<Fleet>>, Option<Res<crate::systems::fog::Fog>>, Option<Res<super::quality::Quality>>),
    mut fx: ResMut<Fx>,
    mut hv: ResMut<Hovers>,
    (tanks, rigs): (Query<(&Tank, Option<&Gun>)>, Query<&TankRig>),
    mut places: Query<&mut Transform, Without<TankRig>>,
    mut lights: Query<&mut PointLight>,
) {
    let t0 = std::time::Instant::now();
    let c = &cfg.tank_model.hover_fx;
    let dt = time.delta_secs();
    let mut now: Vec<Seen> = Vec::new();
    if c.on {
        // the player's, while its drawn model flies (its rig, on the model's root) and the tank is whole
        if battle.as_ref().is_none_or(|b| b.tank_hp > 0.0)
            && rigs.iter().any(|r| r.hover.is_some())
            && let Ok((t, gun)) = tanks.single()
        {
            now.push(Seen { key: 0, pos: t.pos, heading: t.heading, y: map.height_at(t.pos.x, t.pos.y), recoil: gun.map_or(0.0, |g| g.recoil), cool: 0.0 });
        }
        // the Rats', alive and seen
        if let Some(f) = fleet.as_deref() {
            for v in f.vehs.iter().filter(|v| f.defs.get(v.kind).is_some_and(|d| d.hover) && v.hit.alive()) {
                if fog.as_deref().is_some_and(|g| !g.seen_at(v.d.pos)) {
                    continue;
                }
                now.push(Seen { key: 1 + v.d.id, pos: v.d.pos, heading: v.d.heading, y: v.y, recoil: 0.0, cool: v.cool });
            }
        }
    }
    // the ones gone: their light out
    let gone: Vec<u32> = hv.by.keys().copied().filter(|k| !now.iter().any(|s| s.key == *k)).collect();
    for k in gone {
        for e in hv.by.remove(&k).map_or(Vec::new(), |s| s.lights) {
            commands.entity(e).despawn();
        }
    }
    hv.lamps.truncate(0);
    if now.is_empty() {
        return;
    }
    let level = quality.as_deref().map_or(3, |q| q.pick.level.min(3));
    let lit = level >= c.light_level;
    let lamp_on = level >= c.lamp_level;
    let jet = hex(&c.col);
    let jet_col = Color::srgb_u8((jet >> 16) as u8, (jet >> 8) as u8, jet as u8);
    let lin = jet_col.to_linear();
    let half = Vec2::from(c.half_m);
    let haze = hex(&c.haze);
    for s in now {
        let mut src = hv.by.remove(&s.key).unwrap_or_default();
        // its motion since the last frame: speed, change of speed, turn (a jump of a new map is not driving)
        if let Some((p, h)) = src.prev
            && dt > 0.0
            && (s.pos - p).length() < 5.0
        {
            let v = (s.pos - p) / dt;
            let a = (v - src.vel).length() / dt;
            let ease = (dt * 6.0).min(1.0);
            src.accel += (a - src.accel) * ease;
            src.turn += (ang_diff(h, s.heading) / dt - src.turn) * ease;
            src.vel = v;
        }
        src.prev = Some((s.pos, s.heading));
        // a shot's kick: the player's gun's recoil, a Rats' reload starting
        if s.cool > src.cool + 0.05 {
            src.kick = c.kick_s;
        }
        src.cool = s.cool;
        src.kick = (src.kick - dt).max(0.0);
        let kick = s.recoil.max(if c.kick_s > 0.0 { src.kick / c.kick_s } else { 0.0 });
        let speed = src.vel.length();
        let k = strength(c, speed, src.accel, src.turn, kick);
        let moved = change(c, src.accel, src.turn, kick);
        // the ground under its middle: water, or which ground
        let (mid_mat, mid_water) = under(&map, s.pos, s.y);
        let wet = mid_water.is_some();
        let ground_k = if wet { 1.0 } else { mid_mat.as_ref().map_or(c.dust_other, |(n, _)| dust_k(c, n)) };
        let rate = if wet { c.spray_rate * k * c.level_k[level] } else { dust_rate(c, k, moved, ground_k, c.level_k[level]) };
        src.owed = (src.owed + rate * dt).min(8.0);
        // the proof's line (`RUSTLINE_HOVER_LOG`): twice a second, what it stirs and on what
        if std::env::var_os("RUSTLINE_HOVER_LOG").is_some() && (time.elapsed_secs() * 2.0).floor() != ((time.elapsed_secs() - dt) * 2.0).floor() {
            let on = if wet { "acqua".to_string() } else { mid_mat.as_ref().map_or_else(|| "?".into(), |(n, _)| n.clone()) };
            println!("rustline hover {}: forza {k:.2}, {rate:.0} sbuffi/s su {on}, velocità {speed:.1} m/s, sbuffi in campo {}", s.key, fx.puffs.len());
        }
        let base_col = mid_mat.as_ref().map_or(fx::GROUND_COL, |(_, col)| *col);
        let trail = c.trail * (speed / c.speed_ref_mps.max(1e-3)).min(1.0);
        while src.owed >= 1.0 {
            src.owed -= 1.0;
            if fx.puffs.len() >= cfg.fx.max {
                break;
            }
            // evenly round the ring, or behind it for the trail
            let ang = if hv.roll() < trail {
                let back = turn(-src.vel.normalize_or_zero(), -s.heading);
                back.y.atan2(back.x) + (hv.roll() - 0.5) * 1.2
            } else {
                src.phase = next_round(src.phase);
                src.phase + (hv.roll() - 0.5) * 0.3
            };
            let (p, out) = ring_point(half, s.pos, s.heading, ang);
            let jitter = 0.6 + hv.roll() * 0.8;
            if let Some(top) = mid_water {
                let up = c.spray_up_mps * (0.5 + 0.5 * k) * jitter;
                let v = out * c.spray_out_mps * jitter;
                fx.puffs.push(Puff { kind: Kind::Spray, at: Vec3::new(p.x, top, p.y), t: 0.0, life: 0.3 + up / 9.8 * 1.8, s: c.spray_m * jitter, rise: up, col: mix(fx::SPRAY_COL, jet, c.tint), heat: 0.0, v });
                if hv.roll() < c.foam {
                    let life = c.dust_life_s * 0.6 * jitter;
                    fx.puffs.push(Puff { kind: Kind::Smoke, at: Vec3::new(p.x, top + 0.05, p.y), t: 0.0, life, s: c.dust_m * 0.7, rise: c.dust_rise_m * 0.3, col: mix(0xe2eaec, jet, c.tint), heat: 0.0, v: out * c.dust_out_mps * 0.5 });
                }
            } else {
                let h = map.height_at(p.x, p.y);
                let (mat, _) = under(&map, p, h);
                let col = mix(mix(mat.as_ref().map_or(base_col, |(_, c)| *c), haze, c.haze_k), jet, c.tint);
                let v = out * c.dust_out_mps * (0.6 + 0.4 * k) * jitter;
                let t = -hv.roll() * 0.05;
                let alpha = c.dust_alpha[0] + (c.dust_alpha[1] - c.dust_alpha[0]) * k;
                fx.puffs.push(Puff { kind: Kind::Veil, at: Vec3::new(p.x, h + 0.05, p.y), t, life: c.dust_life_s * jitter, s: c.dust_m * (0.8 + 0.4 * k) * jitter, rise: c.dust_rise_m, col, heat: alpha, v });
            }
        }
        // the glow on the ground under its belly, and the models' lights out of its sides
        let ground = mid_water.unwrap_or(s.y);
        let g = glow(c, k, time.elapsed_secs(), s.key as f32 * 1.7);
        if lamp_on && hv.lamps.len() < c.lamp_max {
            hv.lamps.push((Vec4::new(s.pos.x, ground + c.lamp_y_m, s.pos.y, reach(c, k)), (Vec3::new(lin.red, lin.green, lin.blue) * if mid_water.is_some() { c.lamp_k_wet } else { c.lamp_k } * g).extend(c.lamp_tint * g)));
        }
        if lit {
            let side = turn(Vec2::new(half.x + c.light_out_m, 0.0), s.heading);
            while src.lights.len() < 2 {
                src.lights.push(commands.spawn((PointLight { color: jet_col, intensity: c.light_lm * g, range: c.light_range_m, shadow_maps_enabled: false, ..default() }, Transform::default())).id());
            }
            for (e, p) in src.lights.iter().zip([s.pos + side, s.pos - side]) {
                if let Ok(mut t) = places.get_mut(*e) {
                    *t = Transform::from_xyz(p.x, ground + c.light_y_m, p.y);
                }
                if let Ok(mut l) = lights.get_mut(*e) {
                    l.intensity = c.light_lm * g;
                }
            }
        } else {
            for e in src.lights.drain(..) {
                commands.entity(e).despawn();
            }
        }
        hv.by.insert(s.key, src);
    }
    if std::env::var_os("RUSTLINE_HOVER_LOG").is_some() {
        hv.cpu.0 += t0.elapsed().as_secs_f64() * 1e6;
        hv.cpu.1 += 1;
        if hv.cpu.1 >= 300 {
            println!("rustline hover cpu: {:.1} µs a fotogramma su {} fotogrammi, {} sbuffi in campo", hv.cpu.0 / hv.cpu.1 as f64, hv.cpu.1, fx.puffs.len());
            hv.cpu = (0.0, 0);
        }
    }
}

/// Each frame, after the blasts' and fires' lamps (glow.rs): the hovertanks' ground lights in the voxels' lamp slots
/// left free, from the last one down; with none free, in the slot of the blast or fire farthest from the camera when it
/// is farther than the hovertank (the fires burning across the map hold all four slots for long, glow.rs picks them
/// with no regard to the view: the near ones keep theirs). The slots written last frame and no longer wanted are put out
/// (when glow.rs left them as they were).
fn hover_lamps(
    mut hv: ResMut<Hovers>,
    boxes: Query<&MeshMaterial3d<VoxelMaterial>>,
    cams: Query<&GlobalTransform, With<super::camera::RtsCamera>>,
    mut materials: ResMut<Assets<VoxelMaterial>>,
) {
    if hv.lamps.is_empty() && hv.held.is_empty() {
        return;
    }
    let Ok(handle) = boxes.single() else { return };
    let Some(m) = materials.get(&handle.0) else { return };
    let lamps = m.params.lamps;
    // a slot is ours when it holds what we wrote there last; free when it is dark or ours
    let ours = |i: usize| hv.held.iter().any(|(j, v)| *j == i && lamps[i * 2 + 1] == *v);
    let free: Vec<usize> = (0..fx::LAMPS).rev().filter(|&i| dark(&lamps, i) || ours(i)).collect();
    let want: Vec<Vec3> = hv.lamps.iter().map(|l| l.0.truncate()).collect();
    let slots = slots_for(&lamps, &free, &want, cams.iter().next().map(GlobalTransform::translation));
    let writes: Vec<(usize, Vec4, Vec4)> = hv.lamps.iter().zip(&slots).map(|((at, col), &i)| (i, *at, *col)).collect();
    let out: Vec<usize> = hv.held.iter().map(|(i, _)| *i).filter(|&i| ours(i) && !writes.iter().any(|w| w.0 == i)).collect();
    hv.held.truncate(0);
    if writes.is_empty() && out.is_empty() {
        return;
    }
    let Some(mut m) = materials.get_mut(&handle.0) else { return };
    for i in out {
        m.params.lamps[i * 2] = Vec4::ZERO;
        m.params.lamps[i * 2 + 1] = Vec4::ZERO;
    }
    for (i, a, b) in writes {
        m.params.lamps[i * 2] = a;
        m.params.lamps[i * 2 + 1] = b;
        hv.held.push((i, b));
    }
}

/// Lamp slot `i` of `l` gives no light.
fn dark(l: &[Vec4; 8], i: usize) -> bool {
    l[i * 2 + 1].truncate().length_squared() <= 0.0
}

/// The lamp slots for the hovertanks' ground lights at `want`: the `free` ones first, in their order; then, seen from
/// `cam`, the lit slots farthest from it, each only for a light nearer the camera than the blast or fire it puts out.
fn slots_for(lamps: &[Vec4; 8], free: &[usize], want: &[Vec3], cam: Option<Vec3>) -> Vec<usize> {
    let mut out: Vec<usize> = free.iter().take(want.len()).copied().collect();
    let Some(cam) = cam else { return out };
    let far = |i: usize| lamps[i * 2].truncate().distance(cam);
    let mut lit: Vec<usize> = (0..fx::LAMPS).filter(|i| !free.contains(i)).collect();
    lit.sort_by(|a, b| far(*b).total_cmp(&far(*a)));
    for w in &want[out.len()..] {
        match lit.first() {
            Some(&i) if far(i) > w.distance(cam) => {
                out.push(i);
                lit.remove(0);
            }
            _ => break,
        }
    }
    out
}

/// The proof's map reading (`RUSTLINE_HOVER_SUOLI=1`): once the map is in, for each ground the films want (sand, grass,
/// asphalt, a dirt road, water) the first place, on a 4 m grid, where a 3 m square round it is all that ground and
/// level within a metre: a heading-0 `RUSTLINE_STRISCE_VIA` for drive_strips.rs.
fn ground_probe(map: Res<VoxelMap>, mut done: Local<(bool, u32)>) {
    done.1 += 1;
    if done.0 || done.1 < 120 {
        return;
    }
    done.0 = true;
    let side = map.side_m();
    let mut seen: HashMap<String, u32> = HashMap::new();
    for i in 0..40 {
        for j in 0..40 {
            let p = Vec2::new((i as f32 + 0.5) * side / 40.0, (j as f32 + 0.5) * side / 40.0);
            let h = map.height_at(p.x, p.y);
            let (mat, water) = under(&map, p, h);
            *seen.entry(if water.is_some() { "WATER".into() } else { mat.map_or_else(|| "-".into(), |(n, _)| n) }).or_default() += 1;
        }
    }
    println!("rustline suoli: {seen:?}");
    for want in ["SAND", "DUNE", "DIRT", "GRASS", "ASPHALT", "WATER"] {
        let kind = |p: Vec2| {
            let h = map.height_at(p.x, p.y);
            let (mat, water) = under(&map, p, h);
            (if water.is_some() { "WATER".to_string() } else { mat.map_or_else(String::new, |(n, _)| n) }, h)
        };
        // open squares 18 m across of that ground, flat within a metre, nothing built on them; for the water a dry
        // flat square 22 m off it too, the tank to start there heading onto the water (forward = (sin h, cos h))
        let same = |c: Vec2, r: i32, step: f32| {
            let h0 = kind(c).1;
            let (mut hit, mut all) = (0, 0);
            for i in -r..=r {
                for j in -r..=r {
                    let p = c + Vec2::new(i as f32, j as f32) * step;
                    let (k2, h2) = kind(p);
                    if map.built_top(p.x, p.y) || (want != "WATER" && ((h2 - h0).abs() > 1.5 || k2 == "WATER")) {
                        return false;
                    }
                    all += 1;
                    hit += k2.starts_with(want) as i32;
                }
            }
            hit * 10 >= all * 7
        };
        let mut found: Vec<(Vec2, f32)> = Vec::new();
        let mut z = 20.0;
        while z < side - 20.0 && found.len() < 4 {
            let mut x = 20.0;
            while x < side - 20.0 && found.len() < 4 {
                let c = Vec2::new(x, z);
                if found.iter().all(|f| f.0.distance(c) > 40.0) && same(c, 3, 3.0) {
                    if want != "WATER" {
                        found.push((c, 0.0));
                    } else {
                        for k in 0..8 {
                            let a = k as f32 / 8.0 * std::f32::consts::TAU;
                            let shore = c + Vec2::new(a.sin(), a.cos()) * 22.0;
                            let h0 = kind(shore).1;
                            let dry = (-1..=1).all(|i| (-1..=1).all(|j| {
                                let p = shore + Vec2::new(i as f32, j as f32) * 3.0;
                                let (k2, h2) = kind(p);
                                k2 != "WATER" && !k2.is_empty() && (h2 - h0).abs() < 1.0 && !map.built_top(p.x, p.y)
                            }));
                            if dry {
                                let to = c - shore;
                                found.push((shore, to.x.atan2(to.y).to_degrees()));
                                break;
                            }
                        }
                    }
                }
                x += 4.0;
            }
            z += 4.0;
        }
        if found.is_empty() {
            println!("rustline suolo {want}: nessuno");
        }
        for (p, deg) in found {
            println!("rustline suolo {want}: {:.0},{:.0},{deg:.0}", p.x, p.y);
        }
    }
}

/// The proof's helpers (production/qa/evidence): `RUSTLINE_HOVER_FUOCO=<s>` presses the trigger for a tenth of a second
/// every `s` seconds (the shot's kick in the film); `RUSTLINE_HOVER_RATTO=<m>` sets a Rats' hovertank down `m` metres
/// ahead of our tank once (two in the field, for the cost); `RUSTLINE_HOVER_VIA=<x>,<z>,<degrees>,<s>` puts our tank
/// there once at `s` seconds of the game's clock (a film's first pass starts at 4 s, after the start's own placing).
#[allow(clippy::too_many_arguments)]
fn hover_demo(
    time: Res<Time>,
    mut c: ResMut<crate::systems::PlayerControls>,
    fleet: Option<ResMut<Fleet>>,
    mut tanks: Query<(&mut Tank, &mut crate::systems::TankPrev)>,
    map: Option<Res<VoxelMap>>,
    cfg: Res<GameConfig>,
    mut asked: Local<bool>,
    mut put: Local<bool>,
) {
    let t = time.elapsed_secs();
    if !*put
        && let Some(v) = std::env::var("RUSTLINE_HOVER_VIA").ok().map(|s| s.split(',').filter_map(|x| x.trim().parse::<f32>().ok()).collect::<Vec<_>>())
        && v.len() == 4
        && t >= v[3]
        && let (Ok((mut tk, mut prev)), Some(map)) = (tanks.single_mut(), map.as_deref())
    {
        *put = true;
        if let Some(p) = Tank::spawn_near(&cfg.tank, map, Vec2::new(v[0], v[1]), v[2].to_radians()) {
            *tk = p.clone();
            prev.0 = p;
        }
        println!("rustline hover: il carro messo a ({:.1}, {:.1})", tk.pos.x, tk.pos.y);
    }
    if let Some(every) = std::env::var("RUSTLINE_HOVER_FUOCO").ok().and_then(|v| v.parse::<f32>().ok()).filter(|s| *s > 0.0) {
        c.trigger = t > 1.0 && t % every < 0.1;
    }
    if !*asked
        && t > 1.0
        && let Some(m) = std::env::var("RUSTLINE_HOVER_RATTO").ok().and_then(|v| v.parse::<f32>().ok())
        && let (Some(mut f), Ok((tk, _))) = (fleet, tanks.single())
    {
        *asked = true;
        let at = tk.pos + turn(Vec2::new(0.0, m), tk.heading);
        f.ask(crate::horde::Spawn { kind: "ratti_hovertank".into(), at, spread: 1.0, tier: 1, band: None, wps: vec![at], alert: None, hp_k: 1.0, title: None });
        println!("rustline hovertank dei Ratti chiesto a ({:.1}, {:.1})", at.x, at.y);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cfg() -> HoverFxCfg {
        HoverFxCfg {
            on: true,
            glow_still: 0.6,
            pulse: 0.1,
            pulse_hz: 0.8,
            dust_rate: 50.0,
            kick_ground: 0.3,
            half_m: [1.8, 3.6],
            k_still: 0.2,
            k_move: 0.5,
            k_kick: 0.6,
            k_max: 1.0,
            speed_ref_mps: 8.0,
            accel_ref: 4.0,
            turn_ref: 0.8,
            kick_s: 0.4,
            dust_k: HashMap::from([("SAND".to_string(), 1.0), ("ASPHALT".to_string(), 0.05)]),
            dust_other: 0.5,
            ..default()
        }
    }

    #[test]
    fn with_every_lamp_slot_lit_by_fires_the_hover_light_takes_the_farthest_from_the_camera_only() {
        // four fires: two far from the camera, one near, one middling
        let fire = |x: f32| [Vec4::new(x, 0.0, 0.0, 9.0), Vec4::new(2.0, 1.0, 0.2, 0.0)];
        let mut lamps = [Vec4::ZERO; 8];
        for (i, x) in [200.0, 5.0, 300.0, 60.0].into_iter().enumerate() {
            [lamps[i * 2], lamps[i * 2 + 1]] = fire(x);
        }
        let cam = Some(Vec3::ZERO);
        let near = Vec3::new(10.0, 0.0, 0.0);
        assert_eq!(slots_for(&lamps, &[], &[near], cam), vec![2], "the fire 300 m off gives its slot");
        assert_eq!(slots_for(&lamps, &[], &[near, near], cam), vec![2, 0], "then the one 200 m off");
        assert!(slots_for(&lamps, &[], &[Vec3::new(400.0, 0.0, 0.0)], cam).is_empty(), "a hovertank farther than every fire takes none");
        assert_eq!(slots_for(&lamps, &[3], &[near], cam), vec![3], "a free slot first");
        assert_eq!(slots_for(&lamps, &[], &[near], None), Vec::<usize>::new(), "no camera, no taking");
    }

    #[test]
    fn standing_it_stirs_a_little_more_moving_most_setting_off_turning_or_firing() {
        let c = cfg();
        let still = strength(&c, 0.0, 0.0, 0.0, 0.0);
        let cruise = strength(&c, 8.0, 0.0, 0.0, 0.0);
        assert!((still - 0.2).abs() < 1e-6, "light standing");
        assert!(cruise > still, "more at speed");
        for (accel, turn, kick) in [(4.0, 0.0, 0.0), (0.0, 0.8, 0.0), (0.0, 0.0, 1.0)] {
            assert!(strength(&c, 8.0, accel, turn, kick) > cruise, "setting off, braking, turning or a shot stir more");
        }
        assert_eq!(strength(&c, 30.0, 40.0, 9.0, 1.0), 1.0, "never over k_max");
    }

    #[test]
    fn sand_gives_dust_asphalt_almost_none_the_rest_its_share() {
        let c = cfg();
        assert_eq!(dust_k(&c, "SAND"), 1.0);
        assert!(dust_k(&c, "ASPHALT") < 0.1);
        assert_eq!(dust_k(&c, "GRASS"), 0.5);
    }

    #[test]
    fn the_ring_goes_round_the_hull_and_out_from_it() {
        let half = Vec2::new(1.8, 3.6);
        // facing +z: its nose (π/2) 3.6 m ahead, its right (0) 1.8 m to its side, each pushed out from the middle
        let (nose, out) = ring_point(half, Vec2::ZERO, 0.0, std::f32::consts::FRAC_PI_2);
        assert!((nose - Vec2::new(0.0, 3.6)).length() < 1e-4 && out.dot(nose) > 0.0);
        let mid = Vec2::new(10.0, 10.0);
        let (side, out) = ring_point(half, mid, 0.0, 0.0);
        assert!(((side - mid).length() - 1.8).abs() < 1e-4 && out.dot(side - mid) > 0.0);
    }

    #[test]
    fn the_dust_is_the_grounds_colour_lightened() {
        assert_eq!(mix(0x000000, 0xffffff, 0.0), 0x000000);
        assert_eq!(mix(0x000000, 0xffffff, 1.0), 0xffffff);
        assert_eq!(mix(0xd8a560, 0xd8a560, 0.4), 0xd8a560);
    }

    /// The veil goes all round the hull: of the first sixteen puffs standing still, some leave its nose, its tail and
    /// each of its sides (a quarter round each), none of the four left bare.
    #[test]
    fn the_veil_leaves_from_all_round_the_hull_nose_tail_and_both_sides() {
        // Arrange
        let mut phase = 0.0;
        let mut quarters = [0; 4];
        // Act
        for _ in 0..16 {
            phase = next_round(phase);
            // the quarters centred on the right side (0), the nose (π/2), the left (π), the tail (3π/2)
            let q = ((phase + std::f32::consts::FRAC_PI_4) / std::f32::consts::FRAC_PI_2).floor() as usize % 4;
            quarters[q] += 1;
        }
        // Assert
        assert!(quarters.iter().all(|&n| n >= 3), "puffs by quarter (right, nose, left, tail): {quarters:?}");
    }

    /// Standing on asphalt it stirs almost nothing; setting off or braking there it gives a share of the sand's.
    #[test]
    fn on_asphalt_almost_no_dust_standing_some_as_it_sets_off_or_brakes() {
        // Arrange
        let c = cfg();
        let asphalt = dust_k(&c, "ASPHALT");
        let k = strength(&c, 0.0, 4.0, 0.0, 0.0);
        // Act
        let standing = dust_rate(&c, c.k_still, 0.0, asphalt, 1.0);
        let setting_off = dust_rate(&c, k, change(&c, 4.0, 0.0, 0.0), asphalt, 1.0);
        let sand = dust_rate(&c, k, change(&c, 4.0, 0.0, 0.0), dust_k(&c, "SAND"), 1.0);
        // Assert
        assert!(standing < 1.0, "standing on asphalt: {standing} puffs a second");
        assert!(setting_off >= 0.25 * sand, "setting off on asphalt {setting_off}, on sand {sand}");
    }

    /// Standing, the glow is its standing share, pulsing a little either way over a second or two; at full strength
    /// (setting off, at speed, firing) it is all of it.
    #[test]
    fn the_glow_pulses_lightly_standing_and_grows_to_full_as_it_moves_or_fires() {
        // Arrange
        let c = cfg();
        // Act
        let standing: Vec<f32> = (0..40).map(|i| glow(&c, c.k_still, i as f32 * 0.05, 0.0)).collect();
        let full = glow(&c, c.k_max, 0.0, 0.0);
        // Assert
        let (lo, hi) = standing.iter().fold((f32::MAX, f32::MIN), |(a, b), &g| (a.min(g), b.max(g)));
        assert!(hi - lo > 0.05 && hi - lo <= 0.25 * c.glow_still, "standing it pulses lightly: {lo}..{hi}");
        assert!((lo + hi) * 0.5 > 0.5 * c.glow_still && hi < full, "standing {lo}..{hi}, full {full}");
        assert!((full - 1.0).abs() < 1e-4, "at full strength all of it: {full}");
    }

    /// The reach standing still grows to the full reach as it moves; with none set it is the full reach always.
    #[test]
    fn the_glow_reaches_less_standing_and_its_full_reach_as_it_moves() {
        // Arrange
        let mut c = cfg();
        c.lamp_range_m = 11.0;
        // Act / Assert
        assert_eq!(reach(&c, c.k_still), 11.0, "no reach standing set: the full reach");
        c.lamp_range_still_m = 8.0;
        assert_eq!(reach(&c, c.k_still), 8.0);
        let half = reach(&c, (c.k_still + c.k_max) * 0.5);
        assert!(half > 8.0 && half < 11.0, "halfway {half}");
        assert_eq!(reach(&c, c.k_max), 11.0);
    }
}
