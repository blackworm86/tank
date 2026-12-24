//! The Rats' pulse shield drawn (design/ratti-nuove-unita.md §3, [`crate::systems::shield`]): while its dome stands, a
//! thin pale-blue lattice over the tank, a ring on the ground at its foot and its rings and meridians above, lines only,
//! so the men under it stay seen, and read from above with the pixel filter on (the field's marks are drawn over the
//! blocks, as the aim's rings). In its last two seconds it blinks. Where a round stopped on its skin it flashes: a
//! bright burst of lines for a quarter second and the fight's flash ([`Fx::flash`], drawn in blocks).

use bevy::prelude::*;

use crate::{
    config::GameConfig,
    systems::{active::Actives, combat::Battle, fx::Fx},
};

/// The lattice's colour.
const SKIN: (f32, f32, f32) = (0.55, 0.88, 1.0);
/// How long a stop's burst of lines lasts, seconds.
const STOP_S: f32 = 0.25;

/// Each frame: the dome's lattice, and a flash where each round stopped on it since the last frame.
pub fn draw_dome(time: Res<Time>, cfg: Res<GameConfig>, actives: Option<Res<Actives>>, battle: Option<ResMut<Battle>>, mut fx: Option<ResMut<Fx>>, mut gizmos: Gizmos, mut stops: Local<Vec<(Vec3, f32)>>) {
    let now = time.elapsed_secs();
    let Some(mut b) = battle else {
        stops.clear();
        return;
    };
    for p in std::mem::take(&mut b.dome_stops) {
        if let Some(f) = fx.as_deref_mut() {
            f.flash(&cfg.fx, p, 0.3, 1.1, 0x9fe8ff);
        }
        stops.push((p, now));
    }
    stops.retain(|s| now - s.1 < STOP_S);
    for &(p, t) in stops.iter() {
        let k = 1.0 - (now - t) / STOP_S;
        let r = 0.4 + (1.0 - k) * 1.4;
        for i in 0..8 {
            let an = i as f32 * std::f32::consts::TAU / 8.0;
            let d = Vec3::new(an.cos(), 0.6 * (i % 2) as f32 - 0.3, an.sin());
            gizmos.line(p + d * r * 0.3, p + d * r, Color::srgba(0.9, 0.98, 1.0, k));
        }
    }
    // the Rats hulls' domes (crate::horde::rats::modules), the same lattice
    for &(d, left) in &b.domes {
        lattice(&mut gizmos, d, left, now);
    }
    let Some(d) = b.dome else { return };
    lattice(&mut gizmos, d, actives.as_deref().map_or(9.0, |a| a.shield_until - a.t), now);
}

/// A dome's lattice with `left` seconds to stand, at the clock `now`.
fn lattice(gizmos: &mut Gizmos, d: crate::systems::shield::Dome, left: f32, now: f32) {
    let col = |a: f32| Color::srgba(SKIN.0, SKIN.1, SKIN.2, a);
    // the last two seconds: it blinks, four times a second
    if left < 2.0 && (left * 8.0) as i32 % 2 == 1 {
        return;
    }
    let pulse = 0.32 + 0.08 * (now * 4.0).sin();
    let flat = |h: f32| Isometry3d::new(d.at + Vec3::Y * h, Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2));
    // the foot on the ground, brighter, then two rings above
    gizmos.circle(flat(0.15), d.r, col(pulse + 0.25)).resolution(72);
    for lat in [0.45_f32, 0.95] {
        gizmos.circle(flat(d.r * lat.sin()), d.r * lat.cos(), col(pulse)).resolution(56);
    }
    // eight meridians from the foot to the top
    for m in 0..8 {
        let an = m as f32 * std::f32::consts::TAU / 8.0;
        let pts = (0..=10).map(|k| {
            let lat = k as f32 / 10.0 * std::f32::consts::FRAC_PI_2;
            d.at + Vec3::new(an.cos() * lat.cos() * d.r, lat.sin() * d.r + 0.15, an.sin() * lat.cos() * d.r)
        });
        gizmos.linestrip(pts, col(pulse * 0.8));
    }
}
