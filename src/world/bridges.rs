//! The bridges over the river (rule B8 reopened by the director, 2026-12-05; map redesign, phase 1): "qualche ponte
//! sui fiumi principali, accanto ai guadi. I ponti si possono distruggere."
//!
//! A bridge stands where the river is narrow enough, `bridge_ford_gap` metres or more from each ford and from where a
//! road crosses the water (the road keeps its ford, the bridge is the other way over), the nearest such place to a ford
//! first. It is a concrete structure on the fine grid: a deck as wide as a road, asphalt on a slab, at least
//! `bridge_clear` over the water and level with the higher bank, a parapet each side, piers every `bridge_pier_gap`
//! metres down to the river bed, an abutment of concrete on each bank, an earth ramp up to it from the lower bank. Its
//! voxels are built voxels in a collapse zone of their own: shells break it, and what loses its piers falls into the
//! river.
//!
//! Not the JS's bridges.js (its wooden, concrete and truss kits, their wear): one concrete kind for now, the rest when
//! the art asks for it.

use super::{
    fine::fm,
    hydro::Crossing,
    plot::Plot,
    relief::Line,
};

/// A bridge: its two ends on the banks and its deck's height, metres.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bridge {
    /// One end of its deck, map metres.
    pub a: [f32; 2],
    /// The other end.
    pub b: [f32; 2],
    /// The top of its deck, metres.
    pub deck_m: f32,
    /// Half the deck's width, metres.
    pub half_w: f32,
}

/// A place a bridge may stand: its middle over the river, the way across (unit), the distance to each bank, the
/// height of each bank, the water's surface, and how good a place it is (lower is better).
struct Spot {
    c: [f32; 2],
    v: [f32; 2],
    da: f32,
    db: f32,
    ha: f32,
    hb: f32,
    level: f32,
    score: f32,
}

/// The river's middle line on the map: its canonical points in map metres, every third one.
fn river_points(p: &Plot, river: &Line) -> Vec<[f32; 2]> {
    river
        .iter()
        .step_by(3)
        .map(|q| {
            let (x, z) = p.land.frame.real(q[0], q[1]);
            [x as f32 + 0.5, z as f32 + 0.5]
        })
        .collect()
}

/// Builds the map's bridges into the plan (before the layout's buildings, which keep off them) and records each as a
/// crossing on the land. Returns them.
pub fn build(p: &mut Plot) -> Vec<Bridge> {
    let max = p.cfg.bridges_max as usize;
    if max == 0 || p.land.river.is_empty() {
        return Vec::new();
    }
    let river = p.land.river.clone();
    let pts = river_points(p, &river);
    let n = p.n;
    let gap = p.cfg.bridge_ford_gap as f32;
    let clear = p.cfg.bridge_clear as f32;
    let fords: Vec<[f32; 2]> = p.land.crossings.iter().filter(|c| c.stream.is_none() && !c.bridge).map(|c| c.at).collect();
    // where a road runs in water: the road's own fords
    let mut road_wet: Vec<[f32; 2]> = Vec::new();
    for z in (0..n).step_by(2) {
        for x in (0..n).step_by(2) {
            let i = p.idx(x, z);
            if p.road[i] != 0 && p.land.wt[i] >= 0.0 && p.land.hf[i] < p.land.wt[i] {
                road_wet.push([x as f32 + 0.5, z as f32 + 0.5]);
            }
        }
    }
    let dist = |a: [f32; 2], b: [f32; 2]| (a[0] - b[0]).hypot(a[1] - b[1]);
    let wet_at = |p: &Plot, q: [f32; 2]| {
        let (x, z) = (q[0].floor() as i32, q[1].floor() as i32);
        if !p.in_map(x, z) {
            return None;
        }
        let i = p.idx(x, z);
        Some((p.land.wt[i] >= 0.0 && p.land.hf[i] < p.land.wt[i] + 0.3, p.land.hf[i]))
    };
    let mut out: Vec<Bridge> = Vec::new();
    while out.len() < max {
        let mut best: Option<Spot> = None;
        for k in 3..pts.len().saturating_sub(3) {
            let c = pts[k];
            if c[0] < 16.0 || c[1] < 16.0 || c[0] > n as f32 - 16.0 || c[1] > n as f32 - 16.0 {
                continue;
            }
            let nf = fords.iter().map(|f| dist(*f, c)).fold(f32::INFINITY, f32::min);
            if nf < gap || road_wet.iter().any(|r| dist(*r, c) < gap) || out.iter().any(|b| dist([(b.a[0] + b.b[0]) / 2.0, (b.a[1] + b.b[1]) / 2.0], c) < 2.0 * gap) {
                continue;
            }
            if p.sites.iter().any(|s| dist([s.x as f32, s.z as f32], c) < s.pad_r() as f32 + 14.0) {
                continue;
            }
            let (Some((true, _)), level) = (wet_at(p, c), p.land.wt[p.idx(c[0] as i32, c[1] as i32)]) else { continue };
            let u = [pts[k + 3][0] - pts[k - 3][0], pts[k + 3][1] - pts[k - 3][1]];
            let l = u[0].hypot(u[1]).max(1e-3);
            let v = [-u[1] / l, u[0] / l];
            // the banks: the first dry cell each way across
            let bank = |s: f32| -> Option<(f32, f32)> {
                let mut d = 1.0;
                while d < 30.0 {
                    let q = [c[0] + v[0] * d * s, c[1] + v[1] * d * s];
                    match wet_at(p, q)? {
                        (false, h) => return Some((d, h)),
                        _ => d += 0.5,
                    }
                }
                None
            };
            let (Some((da, ha)), Some((db, hb))) = (bank(-1.0), bank(1.0)) else { continue };
            if da + db > 28.0 {
                continue;
            }
            let deck = (level + clear).max(ha.max(hb));
            if deck - ha.min(hb) > 3.0 {
                continue;
            }
            let score = (nf - gap * 1.3).abs() + (da + db) * 0.5;
            if best.as_ref().is_none_or(|b| score < b.score) {
                best = Some(Spot { c, v, da, db, ha, hb, level, score });
            }
        }
        let Some(s) = best else { break };
        out.push(raise(p, &s));
    }
    for b in &out {
        let at = [(b.a[0] + b.b[0]) / 2.0, (b.a[1] + b.b[1]) / 2.0];
        p.land.crossings.push(Crossing { at, depth_m: 0.0, stream: None, bridge: true });
    }
    out
}

/// Raises one bridge at the spot: its structure, its ramps, the ground kept clear round its ends.
fn raise(p: &mut Plot, s: &Spot) -> Bridge {
    let hw = p.cfg.road_half_width as f32 + 0.5;
    let deck = (s.level + p.cfg.bridge_clear as f32).max(s.ha.max(s.hb)).ceil();
    // the deck runs 2 m onto each bank
    let (sa, sb) = (-(s.da + 2.0), s.db + 2.0);
    let u = [s.v[1], -s.v[0]];
    let at = |sv: f32, t: f32| [s.c[0] + s.v[0] * sv + u[0] * t, s.c[1] + s.v[1] * sv + u[1] * t];
    let corners = [at(sa, -hw), at(sa, hw), at(sb, -hw), at(sb, hw)];
    let x0 = corners.iter().map(|q| q[0]).fold(f32::INFINITY, f32::min).floor() as i32;
    let z0 = corners.iter().map(|q| q[1]).fold(f32::INFINITY, f32::min).floor() as i32;
    let x1 = corners.iter().map(|q| q[0]).fold(f32::NEG_INFINITY, f32::max).ceil() as i32;
    let z1 = corners.iter().map(|q| q[1]).fold(f32::NEG_INFINITY, f32::max).ceil() as i32;
    let local = |x: f32, z: f32| {
        let (dx, dz) = (x - s.c[0], z - s.c[1]);
        (dx * s.v[0] + dz * s.v[1], dx * u[0] + dz * u[1])
    };
    let inside = |sv: f32, t: f32| sv >= sa && sv <= sb && t.abs() <= hw;
    // the columns the bridge holds, and the lowest ground under it
    let mut cols = Vec::new();
    let mut bed = deck;
    for z in z0..z1 {
        for x in x0..x1 {
            if !p.in_map(x, z) {
                continue;
            }
            let (sv, t) = local(x as f32 + 0.5, z as f32 + 0.5);
            if inside(sv, t) {
                let i = p.idx(x, z);
                cols.push(i);
                bed = bed.min(p.land.hf[i]);
            }
        }
    }
    let g = bed.floor() as i32 - 1;
    let h = (deck.ceil() as i32 + 2) - g;
    p.new_struct("ponte", x0, z0, x1 - x0, z1 - z0, g, h, 1, Some(&cols));
    let f = p.f as f32;
    let step = 1.0 / f;
    let gap = p.cfg.bridge_pier_gap as f32;
    let (bank_a, bank_b) = (-s.da, s.db);
    let mut z = z0 as f32 + step / 2.0;
    while z < z1 as f32 {
        let mut x = x0 as f32 + step / 2.0;
        while x < x1 as f32 {
            let (sv, t) = local(x, z);
            if inside(sv, t) {
                let ground = p.land.hf[p.idx(x.floor() as i32, z.floor() as i32)];
                let mut put = |y0: f32, y1: f32, m: u8| {
                    let mut y = y0 + step / 2.0;
                    while y < y1 {
                        p.fput(f64::from(x), f64::from(y), f64::from(z), m);
                        y += step;
                    }
                };
                // the slab and its asphalt
                put(deck - 0.75, deck - 0.25, fm::CONC);
                put(deck - 0.25, deck, fm::ASPH);
                // the parapets
                if t.abs() > hw - 0.5 {
                    put(deck, deck + 1.0, fm::CONC);
                }
                if sv <= bank_a || sv >= bank_b {
                    // the abutments: solid from the bank's ground up to the slab
                    put(ground - 1.0, deck - 0.75, fm::CONC);
                } else {
                    // the piers, every `gap` metres across the water
                    let k = (sv / gap).round();
                    if (sv - k * gap).abs() < 0.75 && t.abs() <= hw - 0.75 {
                        put(ground - 1.0, deck - 0.75, fm::CONC);
                    }
                }
            }
            x += step;
        }
        z += step;
    }
    // the ramps from the banks up to the deck, half a metre a metre, and the ends kept clear
    for (end, dir) in [(sa, -1.0f32), (sb, 1.0)] {
        let run = 8.0f32.max((deck - s.ha.min(s.hb)) * 2.0 + 2.0);
        let mut d = 0.0;
        while d <= run {
            for k in -((hw + 1.0) as i32)..=((hw + 1.0) as i32) {
                let q = at(end + dir * d, k as f32);
                let (x, z) = (q[0].floor() as i32, q[1].floor() as i32);
                if !p.in_map(x, z) {
                    continue;
                }
                let i = p.idx(x, z);
                let target = deck - d * 0.5;
                let dry = p.land.wt[i] < 0.0 || p.land.hf[i] >= p.land.wt[i];
                if dry && p.land.hf[i] < target && p.sown[i] == 0 {
                    p.land.hf[i] = target;
                }
                p.keep[i] = true;
            }
            d += 0.5;
        }
    }
    Bridge { a: at(sa, 0.0), b: at(sb, 0.0), deck_m: deck, half_w: hw }
}
