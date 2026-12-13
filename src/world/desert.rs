//! The desert's stages (design/deserto.md): a grammar of its own, not a look over the countryside's plan. The first
//! impianto is «Mare di dune» (D1):
//!
//! - 4-5 ridges of dunes across the way from the start to the exit, 2-4.5 m tall, a gentle windward side toward the
//!   start and a steeper lee side, their crests wandering (nature curved), each with a low saddle;
//! - gravel corridors between them: open ground, fields of fire;
//! - a dry wadi winding from the start's edge to the exit's, cutting through the ridges: 2.5-4 m deep, banks a man
//!   climbs and a hull does not, a ramp for the hulls near the start and one near the raiders' camp (the covered way);
//! - a track from the start over the saddles to the exit (the hulls' fast way, firm ground);
//! - the raiders' camp on the wadi's bank near the far end, the exit beyond it.
//!
//! The dunes' sand is soft (D1, [`soft_mask`]): hulls and men cross it slowly; the track, the corridors and the wadi
//! are firm. The plan is a [`Layout`] like the countryside's, so the rest of the stage's building is the same;
//! [`ground`] lays the dunes and the wadi instead of the terraces.

use bevy::math::Vec2;
use serde::{Deserialize, Serialize};

use super::{
    fine::fm,
    kit,
    modular::{self, Layout, Lot, ModCfg, Way},
    noise::{LandRng, fbm},
    plot::{BuildCfg, Plot},
    roads,
};

/// config/modules.toml `[desert]`: the dune sea's ridges, wadi, track and cover.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct DesertCfg {
    /// How many ridges of dunes cross the stage.
    pub ridges: [u32; 2],
    /// The first and the last ridge's mean line, shares of the stage's depth from the start's edge.
    pub ridges_at: [f32; 2],
    /// A ridge's height, metres.
    pub ridge_h_m: [f32; 2],
    /// The windward side's run, `k0 · h + k1` metres (toward the start: the gentle side).
    pub windward_k: [f32; 2],
    /// The lee side's run, `k0 · h + k1` metres (its steepest grade 1.5 h / run, under the hull's 60 %).
    pub lee_k: [f32; 2],
    /// How far a crest wanders off its mean line, metres.
    pub crest_wander_m: f32,
    /// How much a ridge swells and thins along its length (a share of its height a unit of the noise's swing; past
    /// about 3 it breaks here and there).
    pub ridge_roll: f32,
    /// What share of a ridge's height is left at its saddles ...
    pub saddle_h: f32,
    /// ... and their half width, metres.
    pub saddle_w_m: f32,
    /// The corridors' roll, metres.
    pub corridor_roll_m: f32,
    /// The wadi's depth under the corridors, metres.
    pub wadi_depth_m: [f32; 2],
    /// Half its floor's width, metres.
    pub wadi_half_m: [f32; 2],
    /// Its banks' grade (past the hull's, a man's steps).
    pub wadi_bank_grade: f32,
    /// How far it wanders off its mean line, metres.
    pub wadi_wander_m: f32,
    /// The hulls' ramps out of it: their grade ...
    pub ramp_grade: f32,
    /// ... and half their width, metres.
    pub ramp_half_m: f32,
    /// The sand is soft where a dune stands more than this over the corridors, metres.
    pub soft_above_m: f32,
    /// The cover scattered over the stage: one in each cell of a grid this many metres wide.
    pub cover_grid_m: f32,
    /// A rock on each ridge's crest every this many metres along it.
    pub crest_cover_m: [f32; 2],
    /// A wreck or a rock beside the track every this many metres along it ...
    pub track_cover_m: [f32; 2],
    /// ... this far off its middle, metres.
    pub track_cover_off_m: f32,
    /// Boulders on the wadi's floor.
    pub wadi_rocks: u32,
    /// Patches of dry scrub on the dunes: the noise's threshold (higher: fewer).
    pub scrub_above: f64,
}

/// The dune sea's plan, beside the [`Layout`].
#[derive(Clone, Debug)]
pub struct Sand {
    /// Per ridge, per column: its crest's line (metres from the start's edge) ...
    pub crest: Vec<Vec<f32>>,
    /// ... and its height there, the saddles in it.
    pub height: Vec<Vec<f32>>,
    /// The wadi's line, a point a metre.
    pub wadi: Vec<Vec2>,
    /// Half its floor's width, metres.
    pub wadi_half: f32,
    /// Its depth, metres.
    pub wadi_depth: f32,
    /// The hulls' ramps: a point on the wadi's line, both its banks.
    pub ramps: Vec<Vec2>,
    /// The raiders' camp.
    pub camp: Vec2,
    /// The start and the exit (the dunes flattened round them).
    pub start: Vec2,
    /// See `start`.
    pub exit: Vec2,
}

fn lerp(a: [f32; 2], v: f32) -> f32 {
    a[0] + (a[1] - a[0]) * v
}

fn smooth(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// «Mare di dune»: the ridges, the saddles, the wadi, the track, the camp and the lots.
pub fn plan(c: &ModCfg, dc: &DesertCfg, seed: u64, look: usize) -> Layout {
    let g = c.tiles.max(7);
    let t = c.tile_m;
    let n = g * t;
    let (nf, tf) = (n as f32, t as f32);
    let mut rng = LandRng::new((seed as u32) ^ 0x0de5_e27a);
    let mut r = move || rng.next_f64() as f32;
    // the track's side: west, or mirrored east (everything is laid west, then mirrored)
    let flip = r() < 0.5;
    let span = dc.ridges[1] - dc.ridges[0];
    let k = (dc.ridges[0] + ((r() * (span + 1) as f32) as u32).min(span)) as usize;
    let s = seed as i32;
    // the wadi: its mean line on the far half, wandering, from edge to edge
    let wx0 = nf * (0.62 + 0.12 * r());
    let wadi_corners: Vec<Vec2> = (0..=8)
        .map(|j| {
            let z = -4.0 + (nf + 8.0) * j as f32 / 8.0;
            let wob = (fbm(f64::from(z) / 70.0, 1.3, s ^ 0x3ad1, 3) as f32 - 0.5) * 2.0 * dc.wadi_wander_m;
            Vec2::new((wx0 + wob).clamp(nf * 0.52, nf - 26.0), z)
        })
        .collect();
    let wadi = modular::resample(&modular::chaikin(&wadi_corners, 3), 1.0);
    let wadi_x = |z: f32| wadi.iter().min_by(|a, b| (a.y - z).abs().total_cmp(&(b.y - z).abs())).map_or(wx0, |p| p.x);
    // the camp on the wadi's near bank (toward the track), in the last row but one; the exit beyond, by the track
    let camp_row = g - 2;
    let cz = camp_row as f32 * tf + tf / 2.0;
    let camp_col = (((wadi_x(cz) - 30.0) / tf).floor().max(1.0) as usize).min(g - 2);
    let camp = Vec2::new(camp_col as f32 * tf + tf / 2.0, cz);
    let start_col = ((nf * (0.18 + 0.12 * r())) / tf) as usize;
    let start = Vec2::new(start_col as f32 * tf + tf / 2.0, tf / 2.0);
    let exit_col = ((nf * (0.2 + 0.15 * r())) / tf) as usize;
    let exit = Vec2::new(exit_col as f32 * tf + tf / 2.0, nf - tf / 2.0);
    // the ridges: their mean lines evenly between the first and the last, wandering crests, heights rolling along
    // them, a saddle on the track's side (its crossing) and now and then a second one
    let (z0, z1) = (dc.ridges_at[0] * nf, dc.ridges_at[1] * nf);
    let mut crest = Vec::with_capacity(k);
    let mut height = Vec::with_capacity(k);
    let mut saddle_x = Vec::with_capacity(k);
    for j in 0..k {
        let zm = z0 + (z1 - z0) * j as f32 / (k - 1).max(1) as f32 + (r() - 0.5) * 8.0;
        let h = lerp(dc.ridge_h_m, r());
        let xs = nf * (0.12 + 0.3 * r());
        let second = (r() < 0.5).then(|| nf * (0.5 + 0.4 * r()));
        let jf = f64::from(j as u32);
        let line: Vec<f32> = (0..n).map(|x| zm + (fbm(x as f64 / 84.0, jf * 3.1, s ^ 0x7e57, 3) as f32 - 0.5) * 2.0 * dc.crest_wander_m).collect();
        let hs: Vec<f32> = (0..n)
            .map(|x| {
                let xf = x as f32 + 0.5;
                // (the ridge swelling and thinning along its length, now and then broken: a gap where the roll runs out)
                let roll = (0.85 + (fbm(f64::from(xf) / 46.0, jf * 5.7, s ^ 0x4e19, 2) as f32 - 0.5) * dc.ridge_roll).clamp(0.0, 1.25);
                let dip = |at: f32| 1.0 - (1.0 - dc.saddle_h) * (-((xf - at) / dc.saddle_w_m).powi(2)).exp();
                (h * roll * dip(xs) * second.map_or(1.0, dip)).min(dc.ridge_h_m[1])
            })
            .collect();
        crest.push(line);
        height.push(hs);
        saddle_x.push(xs);
    }
    // the hulls' ramps: near the start and before the camp
    let ramp_at = |z: f32| Vec2::new(wadi_x(z), z);
    let ramps = vec![ramp_at(nf * 0.1), ramp_at(camp.y - 34.0)];
    // the track: from the start over each ridge's saddle to the exit
    let mut corners = vec![start, Vec2::new(start.x, start.y + 14.0)];
    for j in 0..k {
        let xs = saddle_x[j];
        let zc = crest[j][(xs as usize).min(n - 1)];
        corners.push(Vec2::new(xs, zc - 16.0));
        corners.push(Vec2::new(xs, zc + 14.0));
    }
    corners.push(Vec2::new(exit.x, exit.y - 18.0));
    corners.push(exit);
    let pts = modular::resample(&modular::chaikin(&corners, 2), 2.0);
    // mirrored east when the track's side is the east
    let mx = |v: Vec2| if flip { Vec2::new(nf - v.x, v.y) } else { v };
    let rev = |v: Vec<f32>| if flip { v.into_iter().rev().collect() } else { v };
    let pts: Vec<Vec2> = pts.into_iter().map(mx).collect();
    let crest: Vec<Vec<f32>> = crest.into_iter().map(rev).collect();
    let height: Vec<Vec<f32>> = height.into_iter().map(rev).collect();
    let wadi: Vec<Vec2> = wadi.into_iter().map(mx).collect();
    let ramps: Vec<Vec2> = ramps.into_iter().map(mx).collect();
    let (camp, start, exit) = (mx(camp), mx(start), mx(exit));
    let wadi_half = lerp(dc.wadi_half_m, r());
    let wadi_depth = lerp(dc.wadi_depth_m, r());
    // the lots: open (the dunes and the corridors), the camp an outpost, a battle's wrecks in a middle row
    let tile_of = |p: Vec2| ((p.x.max(0.0) as usize) / t).min(g - 1) + g * ((p.y.max(0.0) as usize) / t).min(g - 1);
    let mid = |i: usize| Vec2::new((i % g) as f32 * tf + tf / 2.0, (i / g) as f32 * tf + tf / 2.0);
    let mut road_tile = vec![false; g * g];
    for p in &pts {
        road_tile[tile_of(*p)] = true;
    }
    let mut lot = vec![Lot::Open; g * g];
    lot[tile_of(camp)] = Lot::Outpost;
    lot[tile_of(start)] = Lot::Start;
    lot[tile_of(exit)] = Lot::Exit;
    let wadi_d = |p: Vec2| wadi.iter().map(|w| w.distance(p)).fold(f32::INFINITY, f32::min);
    let mut cands: Vec<usize> = (g / 2 - 1..=g / 2 + 1)
        .flat_map(|row| (1..g - 1).map(move |col| col + g * row))
        .filter(|&i| lot[i] == Lot::Open && !road_tile[i] && wadi_d(mid(i)) > 26.0)
        .collect();
    let mut wreck = None;
    if !cands.is_empty() {
        let pick = cands.swap_remove(((r() * cands.len() as f32) as usize).min(cands.len() - 1));
        lot[pick] = Lot::Wreck;
        wreck = Some(mid(pick));
    }
    let mut lay = Layout::bare(g, t, look, lot, road_tile, vec![Way::bare(pts, roads::TRACK)], start, exit, Some(camp));
    lay.wreck = wreck;
    lay.sand = Some(Sand { crest, height, wadi, wadi_half, wadi_depth, ramps, camp, start, exit });
    lay
}

/// The dunes' height over the corridors at a cell's middle: the tallest ridge's there, flattened round the start, the
/// camp and the exit.
pub fn dune_at(dc: &DesertCfg, sd: &Sand, n: usize, x: usize, z: usize) -> f32 {
    let q = Vec2::new(x as f32 + 0.5, z as f32 + 0.5);
    let xc = x.min(n - 1);
    let mut h = 0.0f32;
    for (line, hs) in sd.crest.iter().zip(&sd.height) {
        let hj = hs[xc];
        if hj < 0.05 {
            continue;
        }
        let d = q.y - line[xc];
        let k = if d < 0.0 { dc.windward_k } else { dc.lee_k };
        let w = k[0] * hj + k[1];
        let tt = 1.0 - d.abs() / w;
        if tt > 0.0 {
            h = h.max(hj * tt * tt * (3.0 - 2.0 * tt));
        }
    }
    let calm = smooth(14.0, 30.0, q.distance(sd.camp)).min(smooth(10.0, 24.0, q.distance(sd.start))).min(smooth(10.0, 24.0, q.distance(sd.exit)));
    h * calm
}

/// The corridors' level over the world's bed: the wadi sunk under them, its floor a metre over the bed.
fn corridor_m(g0: f32, sd: &Sand) -> f32 {
    g0 + sd.wadi_depth + 1.0
}

/// The stage's ground: the corridors, the ridges, the wadi with its ramps and the track laid over it all. Returns the
/// heights, the water (none) and the track's profile, as [`modular::ground`] does.
pub fn ground(c: &ModCfg, lay: &Layout, sd: &Sand, b: &BuildCfg, base_m: f32, seed: u64) -> (Vec<f32>, Vec<f32>, Vec<Vec<f32>>) {
    let n = lay.side;
    let (g0, _) = modular::heights(c, base_m);
    let no_water = vec![-1.0f32; n * n];
    let Some(dc) = c.desert.as_ref() else {
        return (vec![g0; n * n], no_water, lay.ways.iter().map(|w| vec![g0; w.pts.len()]).collect());
    };
    let q = |h: f32| (h * 4.0).round() / 4.0;
    let s = seed as i32;
    let level = corridor_m(g0, sd);
    // the corridors a little rolling, the dunes on them
    let mut hf = vec![0.0f32; n * n];
    for z in 0..n {
        for x in 0..n {
            let roll = (fbm(x as f64 / 36.0, z as f64 / 36.0, s ^ 0x9a7d, 3) as f32 - 0.5) * dc.corridor_roll_m;
            hf[x + n * z] = level + roll + dune_at(dc, sd, n, x, z);
        }
    }
    // the wadi: its floor, banks a man climbs, cut through the dunes
    let floor = level - sd.wadi_depth;
    let reach = sd.wadi_half + (sd.wadi_depth + 6.0) / dc.wadi_bank_grade;
    let (d, _) = modular::near_line(n, &sd.wadi, reach);
    for i in 0..n * n {
        if d[i].is_finite() {
            hf[i] = hf[i].min(floor + (d[i] - sd.wadi_half).max(0.0) * dc.wadi_bank_grade);
        }
    }
    // the hulls' ramps: a cut at their grade from the floor up out of each bank
    for &rp in &sd.ramps {
        let j = (0..sd.wadi.len()).min_by(|&a, &b| sd.wadi[a].distance(rp).total_cmp(&sd.wadi[b].distance(rp))).unwrap_or(0);
        let (a, bb) = (sd.wadi[j.saturating_sub(3)], sd.wadi[(j + 3).min(sd.wadi.len() - 1)]);
        let along = (bb - a).normalize_or(Vec2::Y);
        let out = along.perp();
        let len = sd.wadi_half + (sd.wadi_depth + 7.0) / dc.ramp_grade;
        let (lo_x, hi_x) = ((rp.x - len - 2.0).max(0.0) as usize, ((rp.x + len + 2.0) as usize).min(n - 1));
        let (lo_z, hi_z) = ((rp.y - len - 2.0).max(0.0) as usize, ((rp.y + len + 2.0) as usize).min(n - 1));
        for z in lo_z..=hi_z {
            for x in lo_x..=hi_x {
                let v = Vec2::new(x as f32 + 0.5, z as f32 + 0.5) - rp;
                if v.dot(along).abs() > dc.ramp_half_m {
                    continue;
                }
                let o = v.dot(out).abs();
                if o <= len {
                    let i = x + n * z;
                    hf[i] = hf[i].min(floor + (o - sd.wadi_half).max(0.0) * dc.ramp_grade);
                }
            }
        }
    }
    for h in &mut hf {
        *h = q(*h);
    }
    // the track: its profile from the ground at its grade, then laid, each cell to its nearest point's height
    let at = |p: Vec2| (p.x.max(0.0) as usize).min(n - 1) + n * (p.y.max(0.0) as usize).min(n - 1);
    let mut profiles = Vec::new();
    for w in &lay.ways {
        let mm = w.pts.len();
        let raw: Vec<f32> = w.pts.iter().map(|p| hf[at(*p)]).collect();
        let (_, grade) = modular::width_grade(b, w.class);
        let gs = grade * 2.0;
        let (mut cut, mut fill) = (raw.clone(), raw.clone());
        for k in 1..mm {
            cut[k] = cut[k].min(cut[k - 1] + gs);
            fill[k] = fill[k].max(fill[k - 1] - gs);
        }
        for k in (0..mm.saturating_sub(1)).rev() {
            cut[k] = cut[k].min(cut[k + 1] + gs);
            fill[k] = fill[k].max(fill[k + 1] - gs);
        }
        profiles.push((0..mm).map(|k| q((cut[k] + fill[k]) / 2.0)).collect::<Vec<f32>>());
    }
    for (wi, w) in lay.ways.iter().enumerate() {
        let (wd, _) = modular::width_grade(b, w.class);
        let hw = wd / 2.0;
        let (d, k) = modular::near_line(n, &w.pts, hw + 8.0);
        let prof = &profiles[wi];
        for i in 0..n * n {
            if !d[i].is_finite() {
                continue;
            }
            let h = prof[k[i] as usize];
            let e = d[i] - (hw + 1.0);
            hf[i] = if e <= 0.0 { h } else { hf[i].clamp(h - e, h + e) };
        }
    }
    (hf, no_water, profiles)
}

/// D1: the cells of soft sand: the dunes standing over the corridors, off the track and out of the wadi.
pub fn soft_mask(c: &ModCfg, lay: &Layout, sd: &Sand, hf: &[f32], b: &BuildCfg, base_m: f32) -> Vec<bool> {
    let n = lay.side;
    let Some(dc) = c.desert.as_ref() else { return Vec::new() };
    let (g0, _) = modular::heights(c, base_m);
    let low = corridor_m(g0, sd) - dc.corridor_roll_m;
    let mut road = vec![false; n * n];
    for w in &lay.ways {
        let (wd, _) = modular::width_grade(b, w.class);
        let (d, _) = modular::near_line(n, &w.pts, wd / 2.0 + 1.5);
        for (r, dv) in road.iter_mut().zip(&d) {
            *r |= dv.is_finite();
        }
    }
    (0..n * n).map(|i| !road[i] && hf[i] >= low && dune_at(dc, sd, n, i % n, i / n) > dc.soft_above_m).collect()
}

/// The dune sea's dressing: cover scattered thin (a rock or a burnt wreck in each cell of a wide grid, none on the
/// track or by the wadi), boulders on the wadi's floor, patches of dry scrub on the dunes (`wood` mask 4: bushes that
/// hide a man and that a hull crushes).
pub fn dress(p: &mut Plot, lay: &Layout, sd: &Sand, c: &ModCfg, seed: u64, wood: &mut [u8]) {
    let Some(dc) = c.desert.as_ref() else { return };
    let n = lay.side;
    let ni = n as i32;
    let nf = n as f32;
    let mut rng = LandRng::new((seed as u32) ^ 0x0de5_d4e5);
    let mut r = move || rng.next_f64() as f32;
    let (dw, _) = modular::near_line(n, &sd.wadi, sd.wadi_half + 6.0);
    let near_wadi = |x: i32, z: i32| dw[(x.clamp(0, ni - 1) as usize) + n * (z.clamp(0, ni - 1) as usize)].is_finite();
    let away = |q: Vec2| q.distance(sd.camp) > 20.0 && q.distance(sd.start) > 18.0 && q.distance(sd.exit) > 16.0;
    // the scattered cover: one in each grid cell, jittered, a rock or (one in three) a burnt wreck
    let step = dc.cover_grid_m;
    let cells = (nf / step).ceil() as i32;
    for gz in 0..cells {
        for gx in 0..cells {
            let q = Vec2::new((gx as f32 + 0.2 + 0.6 * r()) * step, (gz as f32 + 0.2 + 0.6 * r()) * step);
            let wreck = r() < 0.33;
            let big = 1.4 + r();
            let ax = r() < 0.5;
            let (xi, zi) = (q.x as i32, q.y as i32);
            if !p.in_map(xi, zi) || near_wadi(xi, zi) || !away(q) {
                continue;
            }
            if wreck {
                if modular::free(p, xi - 3, zi - 3, 7, 7, 1) {
                    let g = p.ground(xi, zi);
                    kit::fine_car(p, xi - 2, zi - 1, g, ax, fm::METAL);
                    p.wrecks.push([xi as f32, zi as f32]);
                    p.cover.push([xi, zi]);
                }
            } else if modular::free(p, xi - 2, zi - 2, 5, 5, 1) {
                kit::rock_outcrop(p, xi, zi, f64::from(big), f64::from(big * 0.9));
                p.cover.push([xi, zi]);
            }
        }
    }
    // the crests: rocks along each ridge's top every 20-36 m (the dune's crest is the position to take: a man lies
    // behind its rock, a hull stops hull-down below it), none on the track or by the wadi
    for (line, hs) in sd.crest.iter().zip(&sd.height) {
        let mut x = 6.0 + r() * 14.0;
        while x < nf - 6.0 {
            let xi = x as usize;
            let q = Vec2::new(x, line[xi.min(n - 1)] + (r() - 0.5) * 3.0);
            let big = 1.2 + r() * 0.7;
            let (bx, bz) = (q.x as i32, q.y as i32);
            if hs[xi.min(n - 1)] > 0.4 && p.in_map(bx, bz) && !near_wadi(bx, bz) && away(q) && modular::free(p, bx - 2, bz - 2, 5, 5, 1) {
                kit::rock_outcrop(p, bx, bz, f64::from(big), f64::from(big * 0.8));
                p.cover.push([bx, bz]);
            }
            x += dc.crest_cover_m[0] + r() * (dc.crest_cover_m[1] - dc.crest_cover_m[0]);
        }
    }
    // along the track: a burnt-out convoy, a wreck or a rock beside it every 30-45 m, the sides in turn
    for w in &lay.ways {
        let (mut run, mut next, mut side) = (0.0f32, 20.0f32, 1.0f32);
        for j in 1..w.pts.len().saturating_sub(1) {
            run += w.pts[j].distance(w.pts[j - 1]);
            if run < next {
                continue;
            }
            let dir = (w.pts[j + 1] - w.pts[j - 1]).normalize_or(Vec2::Y);
            let q = w.pts[j] + dir.perp() * side * dc.track_cover_off_m;
            let (xi, zi) = (q.x as i32, q.y as i32);
            if p.in_map(xi, zi) && away(q) {
                if r() < 0.5 && modular::free(p, xi - 3, zi - 3, 7, 7, 1) {
                    let g = p.ground(xi, zi);
                    kit::fine_car(p, xi - 2, zi - 1, g, dir.x.abs() > dir.y.abs(), fm::METAL);
                    p.wrecks.push([xi as f32, zi as f32]);
                    p.cover.push([xi, zi]);
                } else if modular::free(p, xi - 2, zi - 2, 5, 5, 1) {
                    kit::rock_outcrop(p, xi, zi, 1.5, 1.3);
                    p.cover.push([xi, zi]);
                }
            }
            side = -side;
            next = run + dc.track_cover_m[0] + r() * (dc.track_cover_m[1] - dc.track_cover_m[0]);
        }
    }
    // the wadi's floor: boulders in it, its cover
    let len = sd.wadi.len();
    for k in 0..dc.wadi_rocks {
        let j = (((k as f32 + 0.3 + 0.4 * r()) / dc.wadi_rocks as f32) * len as f32) as usize;
        let j = j.min(len.saturating_sub(1));
        let Some(&w) = sd.wadi.get(j) else { continue };
        let side = if k % 2 == 0 { 1.0 } else { -1.0 };
        let dir = (sd.wadi[(j + 2).min(len - 1)] - sd.wadi[j.saturating_sub(2)]).normalize_or(Vec2::Y);
        let q = w + dir.perp() * side * (sd.wadi_half * 0.5);
        let (xi, zi) = (q.x as i32, q.y as i32);
        if p.in_map(xi, zi) && sd.ramps.iter().all(|rp| rp.distance(q) > 10.0) && modular::free(p, xi - 1, zi - 1, 3, 3, 0) {
            kit::rock_outcrop(p, xi, zi, 1.2, 1.1);
            p.cover.push([xi, zi]);
        }
    }
    // dry scrub on the dunes, in patches
    let s = seed as i32;
    for z in 0..n {
        for x in 0..n {
            let i = x + n * z;
            if wood[i] != 0 || p.road[i] != 0 {
                continue;
            }
            let h = dune_at(dc, sd, n, x, z);
            if h > 0.4 && h < 2.6 && fbm(x as f64 / 6.0, z as f64 / 6.0, s ^ 0x5c2b, 2) > dc.scrub_above {
                wood[i] = 4;
            }
        }
    }
}
