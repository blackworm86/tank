//! Rv4 (second revision): a river's course grown, not drawn. A nearly straight channel down its valley's axis migrates
//! for a few hundred steps by the Howard–Knutson rule (Howard & Knutson 1984, as in meanderpy): each bank erodes at a
//! rate set by the channel's curvature here and, more, by the curvature upstream, fading with distance. That lag is what
//! gives real meanders their look: bends of uneven size, skewed downstream, growing, tightening, and cut off at their
//! necks, each cut leaving an oxbow. The erodibility varies across the plain, so some reaches wander and others stay
//! straight; the bends never leave the meander belt. Pure: the same axis, width and seed give the same course.

use bevy::math::Vec2;
use serde::Deserialize;

/// How a course grows (`[water.meander]` in a biome file).
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MeanderCfg {
    /// The channel's length over its valley's, one drawn per river.
    pub sinuosity: [f32; 2],
    /// The meander belt's half width, in channel widths.
    pub belt_w: [f32; 2],
    /// Howard–Knutson's local weight (negative: the outer bank of a bend erodes) ...
    pub omega: f32,
    /// ... and the upstream one ...
    pub gamma: f32,
    /// ... the upstream curvature's decay per channel width ...
    pub decay_w: f32,
    /// ... and the step: how far a bank moves per iteration at unit rate, in channel widths.
    pub step_w: f32,
    /// At most this many iterations.
    pub iters: u32,
    /// A bend whose neck narrows below this many widths is cut off.
    pub cutoff_w: f32,
    /// The plain's erodibility: patches this many widths across ...
    pub patch_w: f32,
    /// ... varying by this share either way.
    pub patch_var: f32,
    /// The chance a course is mature: it grows on past its sinuosity until a bend in sight has been cut off.
    pub mature_p: f32,
}

/// A grown course: its line from upstream to downstream, and the bends cut off on the way (most recent last).
#[derive(Clone, Debug, Default)]
pub struct Course {
    pub pts: Vec<Vec2>,
    pub oxbows: Vec<Vec<Vec2>>,
}

/// Grows a course of a channel `width` metres wide in a valley whose axis is `y = axis(x)` (sampled as `axis`, x
/// rising downstream), within `belt` metres of it, until its sinuosity reaches `target` (or `c.iters` run out). The
/// first and last few points stay put: give an axis that runs well past the ground that will be seen.
pub fn grow(axis: &[Vec2], width: f32, belt: f32, target: f32, c: &MeanderCfg, seed: u64) -> Course {
    let ds = (width * 0.5).max(1.0);
    if axis.len() < 2 {
        return Course { pts: axis.to_vec(), oxbows: Vec::new() };
    }
    let (x0, x1) = (axis[0].x, axis[axis.len() - 1].x);
    let axis_len: f32 = axis.windows(2).map(|w| w[0].distance(w[1])).sum();
    // the bends are carried downstream as they grow: the course starts LEAD widths upstream, so that it already
    // meanders where it is seen, and runs on TAIL widths past the end, so that the pinned end does not kink it
    const LEAD: f32 = 70.0;
    const TAIL: f32 = 12.0;
    let d0 = (axis[1] - axis[0]).normalize_or(Vec2::X);
    let d1 = (axis[axis.len() - 1] - axis[axis.len() - 2]).normalize_or(Vec2::X);
    let mut full = vec![axis[0] - d0 * LEAD * width];
    full.extend_from_slice(axis);
    full.push(axis[axis.len() - 1] + d1 * TAIL * width);
    let axis = &full[..];
    let mut pts = super::scheme::resample(axis, ds);
    if pts.len() < 8 || axis_len <= 0.0 {
        return Course { pts, oxbows: Vec::new() };
    }
    // the sinuosity of the stretch that is seen
    let seen = |pts: &[Vec2]| -> f32 { pts.windows(2).filter(|w| w[0].x >= x0 && w[0].x <= x1).map(|w| w[0].distance(w[1])).sum::<f32>() / axis_len };
    let axis_y = |x: f32| -> f32 {
        let k = axis.partition_point(|p| p.x < x).clamp(1, axis.len() - 1);
        let (a, b) = (axis[k - 1], axis[k]);
        let t = ((x - a.x) / (b.x - a.x).max(1e-4)).clamp(0.0, 1.0);
        a.y + (b.y - a.y) * t
    };
    // a faint wobble to grow from: smooth noise a fifth of a width across, some five widths long
    for (i, p) in pts.iter_mut().enumerate() {
        let s = i as f32 * ds / width;
        p.y += width * (0.2 * noise1(s / 5.0, seed) + 0.05 * noise1(s / 1.5, seed ^ 0xF00D));
    }
    let alpha = c.decay_w / width;
    let fade = (-alpha * ds).exp();
    let step = c.step_w * width;
    let patch = c.patch_w * width;
    let pin = 4;
    let mature = (hash(7, 7, seed) + 1.0) * 0.5 < c.mature_p;
    let mut oxbows = Vec::new();
    let mut curv: Vec<f32> = Vec::new();
    let mut rate: Vec<f32> = Vec::new();
    for it in 0..c.iters {
        let n = pts.len();
        // the signed curvature (left turns positive), smoothed over five points
        curv.clear();
        curv.push(0.0);
        for i in 1..n - 1 {
            let (a, b) = (pts[i] - pts[i - 1], pts[i + 1] - pts[i]);
            curv.push(a.perp_dot(b).atan2(a.dot(b)) / ds);
        }
        curv.push(0.0);
        let raw = curv.clone();
        for i in 2..n.saturating_sub(2) {
            curv[i] = (raw[i - 2] + 4.0 * raw[i - 1] + 6.0 * raw[i] + 4.0 * raw[i + 1] + raw[i + 2]) / 16.0;
        }
        // the migration rate: the local curvature against the upstream one, weighted by distance
        rate.clear();
        let (mut acc, mut wsum) = (0.0f32, 0.0f32);
        for i in 0..n {
            let r0 = curv[i] * width;
            let up = if wsum > 0.0 { acc / wsum } else { 0.0 };
            rate.push(c.omega * r0 + c.gamma * up);
            acc = (acc + r0 * ds) * fade;
            wsum = (wsum + ds) * fade;
        }
        // each bank moves along the right-hand normal (a positive rate carries a left bend outward), as fast as the
        // plain lets it, never out of the belt
        let before = pts.clone();
        for i in pin..n - pin {
            let d = (pts[i + 1] - pts[i - 1]).normalize_or(Vec2::X);
            let mut v = -d.perp() * rate[i] * step;
            let erode = 1.0 + c.patch_var * noise2(pts[i] / patch, seed ^ 0x5EED);
            v *= erode.max(0.1);
            let off = pts[i].y - axis_y(pts[i].x);
            if v.y * off > 0.0 {
                let past = (off.abs() - belt * 0.7) / (belt * 0.3 + width);
                v.y *= (1.0 - past).clamp(0.0, 1.0);
            }
            pts[i] += v;
        }
        if pts.iter().any(|p| !p.is_finite()) {
            pts = before;
            break;
        }
        pts = respace(&pts, ds);
        // a neck narrower than cutoff_w widths: the bend is cut off and left as an oxbow
        if it % 4 == 0 {
            let min_arc = ((6.0 * width) / ds) as usize;
            let neck = c.cutoff_w * width;
            let mut i = 0;
            while i + min_arc < pts.len() {
                let hit = (i + min_arc..pts.len()).find(|&j| pts[i].distance_squared(pts[j]) < neck * neck);
                if let Some(j) = hit {
                    oxbows.push(pts[i..=j].to_vec());
                    let mut cut = pts[..=i].to_vec();
                    cut.extend_from_slice(&pts[j..]);
                    pts = respace(&cut, ds);
                }
                i += 1;
            }
        }
        if seen(&pts) >= target && (!mature || oxbows.iter().any(|o: &Vec<Vec2>| o.iter().all(|p| p.x >= x0 && p.x <= x1))) {
            break;
        }
    }
    // the stretch from where it last enters the seen span to where it first leaves it for good
    let a = pts.iter().rposition(|p| p.x < x0).map_or(0, |i| i + 1).saturating_sub(1);
    let b = pts.iter().position(|p| p.x > x1).unwrap_or(pts.len() - 1).max(a + 1).min(pts.len() - 1);
    let pts = pts[a..=b].to_vec();
    let oxbows = oxbows.into_iter().filter(|o| o.iter().all(|p| p.x >= x0 && p.x <= x1)).collect();
    Course { pts, oxbows }
}

/// The line again with a point every `ds`, both ends kept exactly (the plain resample may drop the last point by a
/// fraction of a step, and over hundreds of iterations the course would shrink from its mouth).
fn respace(pts: &[Vec2], ds: f32) -> Vec<Vec2> {
    let mut out = super::scheme::resample(pts, ds);
    if let (Some(o), Some(&e)) = (out.last_mut(), pts.last()) {
        if o.distance(e) < ds * 0.5 {
            *o = e;
        } else {
            out.push(e);
        }
    }
    out
}

/// Smooth noise in [-1, 1] along a line, one lattice step per unit.
pub fn noise1(x: f32, salt: u64) -> f32 {
    let x0 = x.floor();
    let t = x - x0;
    let t = t * t * (3.0 - 2.0 * t);
    let (a, b) = (hash(x0 as i64, 0, salt), hash(x0 as i64 + 1, 0, salt));
    a + (b - a) * t
}

/// Smooth noise in [-1, 1] over the plane, one lattice step per unit.
pub fn noise2(p: Vec2, salt: u64) -> f32 {
    let (x0, y0) = (p.x.floor(), p.y.floor());
    let s = |t: f32| t * t * (3.0 - 2.0 * t);
    let (tx, ty) = (s(p.x - x0), s(p.y - y0));
    let (xi, yi) = (x0 as i64, y0 as i64);
    let a = hash(xi, yi, salt) + (hash(xi + 1, yi, salt) - hash(xi, yi, salt)) * tx;
    let b = hash(xi, yi + 1, salt) + (hash(xi + 1, yi + 1, salt) - hash(xi, yi + 1, salt)) * tx;
    a + (b - a) * ty
}

fn hash(x: i64, y: i64, salt: u64) -> f32 {
    let mut z = (x as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ (y as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F) ^ salt;
    z = (z ^ (z >> 31)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z ^= z >> 29;
    (z >> 40) as f32 / (1u64 << 23) as f32 - 1.0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cfg() -> MeanderCfg {
        let c: super::super::scheme::SchemeCfg = toml::from_str(include_str!("../../config/biomes/campagna.toml")).expect("the countryside's file reads");
        c.water.meander
    }

    fn axis(len: f32) -> Vec<Vec2> {
        (0..=(len / 8.0) as usize).map(|k| Vec2::new(-100.0 + k as f32 * 8.0, 0.0)).collect()
    }

    /// The same seed grows the same course; it bends (sinuosity well above 1) and stays in its belt.
    #[test]
    fn a_course_meanders_within_its_belt() {
        let c = cfg();
        let ax = axis(600.0);
        let a = grow(&ax, 10.0, 50.0, 1.6, &c, 7);
        let b = grow(&ax, 10.0, 50.0, 1.6, &c, 7);
        assert_eq!(a.pts, b.pts);
        let len: f32 = a.pts.windows(2).map(|w| w[0].distance(w[1])).sum();
        assert!(len / 600.0 > 1.3, "sinuosity {:.2}", len / 600.0);
        let far = a.pts.iter().map(|p| p.y.abs()).fold(0.0, f32::max);
        assert!(far < 50.0 + 12.0, "a bend {far:.0} m off the axis");
    }

    /// The bends are not a sine: their lengths between inflections vary by more than a third.
    #[test]
    fn the_bends_differ() {
        let c = cfg();
        for seed in 1..6 {
            let a = grow(&axis(600.0), 10.0, 50.0, 1.7, &c, seed);
            let mut turn = Vec::new();
            let mut last = 0usize;
            let mut sign = 0.0f32;
            for i in 2..a.pts.len() - 1 {
                let (u, v) = (a.pts[i] - a.pts[i - 1], a.pts[i + 1] - a.pts[i]);
                let s = u.perp_dot(v).signum();
                if s != 0.0 && s != sign {
                    if sign != 0.0 {
                        turn.push((i - last) as f32);
                    }
                    sign = s;
                    last = i;
                }
            }
            let big: Vec<f32> = turn.into_iter().filter(|&t| t > 6.0).collect();
            assert!(big.len() >= 3, "seed {seed}: {} bends", big.len());
            let (lo, hi) = big.iter().fold((f32::MAX, 0.0f32), |a, &t| (a.0.min(t), a.1.max(t)));
            assert!(hi / lo > 1.33, "seed {seed}: bends from {lo} to {hi} points");
        }
    }

    /// For the eye: twelve courses drawn into a PNG (run by hand, `--ignored`).
    #[test]
    #[ignore = "draws a picture for the eye"]
    fn draw_courses() {
        let c = cfg();
        let (w, h) = (1200u32, 1200u32);
        let mut rgb = vec![235u8; (w * h * 3) as usize];
        let seed0: u64 = std::env::var("MEANDER_SEED").ok().and_then(|v| v.parse().ok()).unwrap_or(1);
        for k in 0..6u64 {
            let width: f32 = [3.0, 5.0, 8.0, 10.0, 12.0, 14.0][k as usize];
            let belt = (width * 5.0).min(70.0);
            let a = grow(&axis(600.0), width, belt, 1.4 + 0.1 * k as f32, &c, seed0 + k);
            let oy = 100.0 + 200.0 * k as f32;
            let mut dot = |p: Vec2, col: [u8; 3], r: i32| {
                let (px, py) = (((p.x + 100.0) * 1.9) as i32, (oy + p.y * 1.4) as i32);
                for dy in -r..=r {
                    for dx in -r..=r {
                        let (x, y) = (px + dx, py + dy);
                        if x >= 0 && y >= 0 && (x as u32) < w && (y as u32) < h {
                            let i = ((y as u32 * w + x as u32) * 3) as usize;
                            rgb[i..i + 3].copy_from_slice(&col);
                        }
                    }
                }
            };
            for o in &a.oxbows {
                for p in super::super::scheme::resample(o, 1.0) {
                    dot(p, [150, 190, 220], 1);
                }
            }
            for p in super::super::scheme::resample(&a.pts, 1.0) {
                dot(p, [40, 90, 160], (width * 0.12) as i32);
            }
        }
        let out = std::env::var("MEANDER_PNG").unwrap_or_else(|_| "meanders.png".into());
        std::fs::write(out, super::super::ground_plan::png(w, h, &rgb)).expect("the picture writes");
    }
}
