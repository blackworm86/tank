//! How the Desert Rats' two hulls that neither track nor walk carry themselves (the director, 2026-12-24: «il carro
//! robotizzato dei ratti, le ruote non seguono il terreno con le sospensioni, va cambiato. anche l'hovertank non va
//! bene, è troppo attaccato al terreno, dovrebbe fluttuare leggermente a circa 50cm dal terreno»;
//! design/ratti-nuove-unita.md 1.2, 1.3).
//!
//! - The modular tank ([`Sprung`]): each of its eight wheels (`WHEEL.<side>.<n>`, moving parts) rides up and down on
//!   its own and stays on the ground, its centre where a round wheel rolling there touches it (over a voxel step it
//!   climbs the edge, never jumps). The hull rides on the springs at `ride_m` over its built place and settles on the
//!   wheels' mean with a damped spring: it pitches as it speeds up and brakes and rolls in the turns. Whatever the
//!   springs cannot take (a wheel against its fender) lifts the hull. The wheels turn by the road covered, backwards
//!   too, and the front two axles steer as it turns.
//! - The hovertank ([`Hover`]): its belly floats `gap_m` over the ground under it, water included, following it softly
//!   (a damped spring over a plane through the ground under its footprint), never closer than `floor_m`; a slow bob of
//!   two unrelated waves, a little tilt in the turns, braking and at each shot.
//!
//! Both are pure steps ([`Sprung::step`], [`Hover::step`]) the tank's rig calls each frame (vehicle_model.rs
//! `rig_tank`), on the ground function it is given: the tests drive them on flat ground, slopes, steps and craters.
//! Lengths are in the model's units (the hull's frame) unless they say metres; `s` is the model's scale.

use bevy::prelude::*;
use serde::Deserialize;

/// `[tank_model] sprung` of config/game.toml: the springs of a hull on wheels of its own.
#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields, default)]
pub struct SprungCfg {
    /// How far a wheel rides up or down from where the springs hold it, metres (a heavy off-road truck's: 0.25).
    pub travel_m: f32,
    /// How far over its built place the springs hold the hull on flat ground, metres: the wheels hang this much below
    /// their built place, so they have room to ride up under the fenders.
    pub ride_m: f32,
    /// How far a wheel can ride up over its built place before it meets its fender, metres (measured on the model).
    pub fender_m: f32,
    /// The hull's springs: their frequency (Hz) and damping ratio.
    pub hz: f32,
    pub damping: f32,
    /// How much the hull pitches per m/s² of speeding up or braking, and rolls per m/s² of turning (radians).
    pub pitch_k: f32,
    pub roll_k: f32,
    /// The most the speeding, braking and turning tilt it, degrees.
    pub tilt_max_deg: f32,
    /// The front axles' steering: the most they turn (degrees) and how fast they follow (per second).
    pub steer_max_deg: f32,
    pub steer_rate: f32,
    /// Ground more than this over the root's tilted plane (metres) is a wall the wheels stand against, not ground they climb.
    pub climb_m: f32,
}

impl Default for SprungCfg {
    fn default() -> Self {
        Self { travel_m: 0.25, ride_m: 0.22, fender_m: 0.03, hz: 1.5, damping: 0.55, pitch_k: 0.012, roll_k: 0.015, tilt_max_deg: 4.0, steer_max_deg: 28.0, steer_rate: 8.0, climb_m: 1.5 }
    }
}

/// `[tank_model] hover` of config/game.toml: the hovertank's flight.
#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields, default)]
pub struct HoverCfg {
    /// Air between the ground (or the water) and the hull's lowest point, metres.
    pub gap_m: f32,
    /// The least air it ever leaves, metres, over a sudden rise.
    pub floor_m: f32,
    /// The bob: its height (metres) and its two waves' frequencies (Hz), unrelated so it never beats in time.
    pub bob_m: f32,
    pub bob_hz: [f32; 2],
    /// The flight's springs: their frequency (Hz) and damping ratio.
    pub hz: f32,
    pub damping: f32,
    /// How much it pitches per m/s² of speeding up or braking, rolls per m/s² of turning (radians), the most these
    /// tilt it (degrees), and the nose's kick at each shot (degrees).
    pub pitch_k: f32,
    pub roll_k: f32,
    pub tilt_max_deg: f32,
    pub kick_deg: f32,
    /// Ground more than this over the root's tilted plane (metres) is a wall it flies beside, not ground it rises over.
    pub climb_m: f32,
}

impl Default for HoverCfg {
    fn default() -> Self {
        Self { gap_m: 0.5, floor_m: 0.3, bob_m: 0.03, bob_hz: [0.23, 0.37], hz: 1.0, damping: 0.6, pitch_k: 0.008, roll_k: 0.01, tilt_max_deg: 3.0, kick_deg: 2.0, climb_m: 1.5 }
    }
}

/// A body on springs: its lift, pitch and roll (`x`: the lift in the hull's units, the pitch and roll as the slopes
/// along z and x, so a hull point at (x, z) rises by `lift + pitch * z + roll * x`) and their speeds.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Body {
    pub x: Vec3,
    pub v: Vec3,
}

impl Body {
    /// One step of the damped spring towards `target`, frequency `hz`, damping ratio `zeta`.
    fn spring(&mut self, target: Vec3, hz: f32, zeta: f32, dt: f32) {
        let w = std::f32::consts::TAU * hz;
        let a = (target - self.x) * (w * w) - self.v * (2.0 * zeta * w);
        self.v += a * dt;
        self.x += self.v * dt;
    }
}

/// The turn of the hull's frame for lift, pitch and roll `x` (nose up for a positive pitch, the left side up for a
/// positive roll), as `rig_tank` turns its tracked hulls.
pub fn settle(x: Vec3) -> Quat {
    Quat::from_rotation_x(-x.y.atan()) * Quat::from_rotation_z(x.z.atan())
}

/// A point of the hull's frame (`local`, model units) in the world: the hull lifted and settled by `x` on the root
/// `base`, at scale `s`.
pub fn hull_point(base: &Transform, x: Vec3, s: f32, local: Vec3) -> Vec3 {
    let hull = Transform { translation: Vec3::Y * x.x * s, rotation: settle(x), scale: Vec3::splat(s) };
    base.transform_point(hull.transform_point(local))
}

/// The plane (lift at z = x = 0, slope along z, slope along x) closest to `need` at the points `at` (x, z), least
/// squares; the slopes kept within `max`.
fn plane(at: &[Vec2], need: &[f32], max: f32) -> Vec3 {
    let n = at.len().max(1) as f32;
    let m = at.iter().fold(Vec2::ZERO, |a, p| a + *p) / n;
    let nm = need.iter().sum::<f32>() / n;
    let (mut sb, mut sbz, mut sc, mut scx) = (0.0, 0.0, 0.0, 0.0);
    for (p, nd) in at.iter().zip(need) {
        let d = *p - m;
        sb += (nd - nm) * d.y;
        sbz += d.y * d.y;
        sc += (nd - nm) * d.x;
        scx += d.x * d.x;
    }
    let b = if sbz > 0.0 { sb / sbz } else { 0.0 }.clamp(-max, max);
    let c = if scx > 0.0 { sc / scx } else { 0.0 }.clamp(-max, max);
    Vec3::new(nm - b * m.y - c * m.x, b, c)
}

/// How the hull is driven this frame, read off its root: the root as placed (no scale), the model's scale, the road
/// covered forward (the hull's units, backwards negative) and the turn (radians, left positive) since last frame.
#[derive(Clone, Copy, Debug)]
pub struct Drive {
    pub base: Transform,
    pub s: f32,
    pub df: f32,
    pub dh: f32,
    pub dt: f32,
}

impl Drive {
    /// `ground`, where what stands more than `climb` metres over the root's plane is no ground at all (read at the
    /// plane): a wall's top is not ground to climb, while a long slope, a stair or a crater's rim under the tilted root
    /// still is.
    pub fn capped<'a>(&self, climb: f32, ground: &'a dyn Fn(Vec2) -> f32) -> impl Fn(Vec2) -> f32 + 'a {
        let (o, up) = (self.base.translation, self.base.rotation * Vec3::Y);
        move |p: Vec2| {
            let plane = o.y - (up.x * (p.x - o.x) + up.z * (p.y - o.z)) / up.y.max(0.2);
            let g = ground(p);
            if g > plane + climb { plane } else { g }
        }
    }
}

/// A wheel of a hull on wheels of its own: its frame, side (1 left, -1 right), place as built, radius, how far it
/// rides over its built place (along the hull's up; `shift`, the whole move in the hull's frame: it rides straight up
/// and down in the world, so on a slope a little forward or back too), how far it has turned and how far it steers
/// (radians), and whether it steers.
#[derive(Clone, Debug)]
pub struct SprungWheel {
    pub e: Entity,
    pub side: f32,
    pub rest: Transform,
    pub r: f32,
    pub off: f32,
    pub shift: Vec3,
    pub spin: f32,
    pub steer: f32,
    pub steers: bool,
}

impl SprungWheel {
    /// The wheel's frame: its built place raised by its spring, steered, turned.
    pub fn transform(&self) -> Transform {
        Transform {
            translation: self.rest.translation + self.shift,
            rotation: self.rest.rotation * Quat::from_rotation_y(self.steer) * Quat::from_rotation_x(self.spin),
            scale: self.rest.scale,
        }
    }
}

/// The springs of a hull on wheels of its own (the modular tank).
#[derive(Clone, Debug, Default)]
pub struct Sprung {
    pub wheels: Vec<SprungWheel>,
    pub body: Option<Body>,
    /// The rear axles' middle (z), round which the front ones steer; last frame's forward speed (m/s, eased).
    pub rear_z: f32,
    pub vl: f32,
}

/// Where the centre of a round wheel of radius `r` (metres) rolling along `fwd` touches the ground at `at` (metres):
/// the highest of the ground under its rim, so it climbs a step's edge instead of jumping onto it.
pub fn wheel_centre(ground: &dyn Fn(Vec2) -> f32, at: Vec2, fwd: Vec2, r: f32) -> f32 {
    const N: i32 = 40;
    (-N..=N)
        .map(|k| {
            let dx = r * 0.98 * k as f32 / N as f32;
            ground(at + fwd * dx) + (r * r - dx * dx).max(0.0).sqrt()
        })
        .fold(f32::MIN, f32::max)
}

impl Sprung {
    /// The wheels from the model: each `(frame, name, built place, radius)` of its WHEEL.<side>.<n>; the axles in front
    /// of the middle steer.
    pub fn of(wheels: Vec<(Entity, String, Transform, f32)>) -> Option<Self> {
        if wheels.is_empty() {
            return None;
        }
        let rear: Vec<f32> = wheels.iter().map(|w| w.2.translation.z).filter(|z| *z < 0.0).collect();
        let rear_z = if rear.is_empty() { 0.0 } else { rear.iter().sum::<f32>() / rear.len() as f32 };
        let wheels = wheels
            .into_iter()
            .map(|(e, n, rest, r)| SprungWheel { e, side: if n.contains(".L") { 1.0 } else { -1.0 }, rest, r, off: 0.0, shift: Vec3::ZERO, spin: 0.0, steer: 0.0, steers: rest.translation.z > 0.0 })
            .collect();
        Some(Self { wheels, body: None, rear_z, vl: 0.0 })
    }

    /// One frame: the hull's lift, pitch and roll on its wheels (a [`Body`]'s `x`), each wheel's ride, turn and
    /// steering. `ground`: the drawn ground the wheels roll on (metres, under any water); `track_x`: the wheels' middle
    /// off the centre line (hull units), for the road each side covers in a turn.
    pub fn step(&mut self, cfg: &SprungCfg, d: &Drive, ground: &dyn Fn(Vec2) -> f32, track_x: f32) -> Vec3 {
        let s = d.s.max(1e-3);
        let capped = d.capped(cfg.climb_m, ground);
        let ground = &capped;
        let fwd3 = d.base.rotation * Vec3::Z;
        let fwd = Vec2::new(fwd3.x, fwd3.z).normalize_or(Vec2::Y);
        // what each wheel needs to touch the ground: its centre's rise over its built place (hull units)
        let need: Vec<f32> = self
            .wheels
            .iter()
            .map(|w| {
                let p = d.base.transform_point(w.rest.translation * s);
                (wheel_centre(ground, Vec2::new(p.x, p.z), fwd, w.r * s) - p.y) / s
            })
            .collect();
        let at: Vec<Vec2> = self.wheels.iter().map(|w| Vec2::new(w.rest.translation.x, w.rest.translation.z)).collect();
        let (ride, travel, fender) = (cfg.ride_m / s, cfg.travel_m / s, cfg.fender_m / s);
        let (lo, hi) = (-ride - travel, (-ride + travel).min(fender));
        // the springs at rest: each wheel `ride` under its built place, the hull on the plane of the needs
        let mut target = plane(&at, &need, 0.6);
        target.x += ride;
        // the speeding up, the braking and the turning tilt it
        let dt = d.dt.max(1e-4);
        let vl = d.df * s / dt;
        let accel = if d.dt > 0.0 { (vl - self.vl) / dt } else { 0.0 };
        self.vl += (vl - self.vl) * (d.dt * 10.0).min(1.0);
        let tilt = cfg.tilt_max_deg.to_radians().tan();
        target.y += (accel * cfg.pitch_k).clamp(-tilt, tilt);
        target.z += (vl * d.dh / dt * cfg.roll_k).clamp(-tilt, tilt);
        let jumped = d.df.abs() * s > 3.0;
        let body = match self.body.as_mut() {
            Some(b) if !jumped => b,
            _ => self.body.insert(Body { x: target, v: Vec3::ZERO }),
        };
        body.spring(target, cfg.hz, cfg.damping, d.dt);
        // a wheel against its fender lifts the hull
        let floor = self.wheels.iter().zip(&need).map(|(w, nd)| nd - body.x.y * w.rest.translation.z - body.x.z * w.rest.translation.x - hi).fold(f32::MIN, f32::max);
        if body.x.x < floor {
            body.x.x = floor;
            body.v.x = body.v.x.max(0.0);
        }
        // each wheel's ride on the hull as it is really turned: straight up or down in the world onto where it touches
        // the ground; a wheel that would ride past its fender lifts the hull by as much, and the wheels are found again
        let mut shifts: Vec<Vec3> = vec![Vec3::ZERO; self.wheels.len()];
        for pass in 0..4 {
            let turn = (d.base.rotation * settle(body.x)).inverse();
            for (w, sh) in self.wheels.iter().zip(shifts.iter_mut()) {
                let c = hull_point(&d.base, body.x, s, w.rest.translation);
                let rise = wheel_centre(ground, Vec2::new(c.x, c.z), fwd, w.r * s) - c.y;
                *sh = turn * Vec3::Y * (rise / s);
            }
            let over = shifts.iter().map(|v| v.y - hi).fold(0.0f32, f32::max);
            if over <= 1e-5 || pass == 3 {
                break;
            }
            body.x.x += over / (turn.inverse() * Vec3::Y).y.max(0.2);
            body.v.x = body.v.x.max(0.0);
        }
        let x = body.x;
        // the wheels: on the ground within their travel; turned by the road; the front ones steered round the rear
        let dist = [d.df - d.dh * track_x, d.df + d.dh * track_x];
        let speed = d.df * s / dt;
        let turn = d.dh / dt;
        let max = cfg.steer_max_deg.to_radians();
        for (w, sh) in self.wheels.iter_mut().zip(shifts) {
            // past its travel it hangs in the air (or, at the last pass, rests on its fender)
            let k = if sh.y.abs() > 1e-6 { sh.y.clamp(lo, hi) / sh.y } else { 1.0 };
            w.shift = sh * k;
            w.off = w.shift.y;
            w.spin += dist[if w.side > 0.0 { 0 } else { 1 }] / w.r.max(1e-3);
            if w.steers {
                let arm = (w.rest.translation.z - self.rear_z) * s;
                let want = if turn.abs() < 1e-3 { 0.0 } else { (arm * turn / speed.abs().max(0.5)).atan() * if speed < 0.0 { -1.0 } else { 1.0 } };
                w.steer += (want.clamp(-max, max) - w.steer) * (d.dt * cfg.steer_rate).min(1.0);
            }
        }
        x
    }
}

/// The hovertank's flight.
#[derive(Clone, Debug, Default)]
pub struct Hover {
    /// Points of its belly (the hull's units: x, its lowest y, z) where it looks at the ground under it.
    pub foot: Vec<Vec3>,
    pub body: Option<Body>,
    /// Seconds flown (the bob), last frame's forward speed (m/s, eased) and the gun's recoil.
    pub t: f32,
    pub vl: f32,
    pub recoil: f32,
}

impl Hover {
    /// The belly's points from the hull's box (its lowest y, its x and z extent), five along and three across.
    pub fn of(min: Vec3, max: Vec3) -> Self {
        let mut foot = Vec::new();
        for i in 0..5 {
            for j in 0..3 {
                let z = min.z + (max.z - min.z) * i as f32 / 4.0;
                let x = min.x + (max.x - min.x) * j as f32 / 2.0;
                foot.push(Vec3::new(x, min.y, z));
            }
        }
        Self { foot, ..default() }
    }

    /// One frame: the hull's lift, pitch and roll over the ground (a [`Body`]'s `x`, the bob in it). `ground`: the
    /// drawn ground or the water's surface (metres); `recoil`: the main gun's recoil (0-1), a new shot kicks the nose.
    pub fn step(&mut self, cfg: &HoverCfg, d: &Drive, ground: &dyn Fn(Vec2) -> f32, recoil: f32) -> Vec3 {
        let s = d.s.max(1e-3);
        let capped = d.capped(cfg.climb_m, ground);
        let ground = &capped;
        // how far each belly point must rise to fly `gap_m` over the ground under it (hull units)
        let need: Vec<f32> = self
            .foot
            .iter()
            .map(|f| {
                let p = d.base.transform_point(*f * s);
                (ground(Vec2::new(p.x, p.z)) + cfg.gap_m - p.y) / s
            })
            .collect();
        let at: Vec<Vec2> = self.foot.iter().map(|f| Vec2::new(f.x, f.z)).collect();
        let mut target = plane(&at, &need, 0.3);
        let dt = d.dt.max(1e-4);
        let vl = d.df * s / dt;
        let accel = if d.dt > 0.0 { (vl - self.vl) / dt } else { 0.0 };
        self.vl += (vl - self.vl) * (d.dt * 10.0).min(1.0);
        let tilt = cfg.tilt_max_deg.to_radians().tan();
        target.y += (accel * cfg.pitch_k).clamp(-tilt, tilt);
        target.z += (vl * d.dh / dt * cfg.roll_k).clamp(-tilt, tilt);
        let jumped = d.df.abs() * s > 3.0;
        let w = std::f32::consts::TAU * cfg.hz;
        let body = match self.body.as_mut() {
            Some(b) if !jumped => b,
            _ => self.body.insert(Body { x: target, v: Vec3::ZERO }),
        };
        // a new shot kicks the nose up
        if recoil > self.recoil + 0.2 {
            body.v.y += cfg.kick_deg.to_radians().tan() * w;
        }
        self.recoil = recoil;
        body.spring(target, cfg.hz, cfg.damping, d.dt);
        // never closer than `floor_m` to the ground under any belly point
        let floor = self
            .foot
            .iter()
            .zip(&need)
            .map(|(f, nd)| nd - (cfg.gap_m - cfg.floor_m) / s - body.x.y * f.z - body.x.z * f.x)
            .fold(f32::MIN, f32::max);
        if body.x.x < floor {
            body.x.x = floor;
            body.v.x = body.v.x.max(0.0);
        }
        // the bob: two slow waves that never fall in step, a breath of pitch and roll with them
        self.t += d.dt;
        let [f1, f2] = cfg.bob_hz;
        let t = self.t * std::f32::consts::TAU;
        let bob = cfg.bob_m / s * (0.6 * (t * f1).sin() + 0.4 * (t * f2 + 1.3).sin());
        let sway = 0.004 * Vec2::new((t * f2 * 0.8 + 0.4).sin(), (t * f1 * 1.1 + 2.1).sin());
        let mut out = body.x + Vec3::new(bob, sway.x, sway.y);
        // and as the hull is really turned: never less air than `floor_m` under any belly point
        for _ in 0..2 {
            let up = (d.base.rotation * settle(out) * Vec3::Y).y.max(0.2);
            let least = self
                .foot
                .iter()
                .map(|f| {
                    let c = hull_point(&d.base, out, s, *f);
                    c.y - ground(Vec2::new(c.x, c.z))
                })
                .fold(f32::MAX, f32::min);
            if least >= cfg.floor_m {
                break;
            }
            let lift = (cfg.floor_m - least) / s / up;
            out.x += lift;
            body.x.x += lift;
            body.v.x = body.v.x.max(0.0);
        }
        out
    }
}
