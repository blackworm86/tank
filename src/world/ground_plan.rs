//! The ground under a tactical scheme (design/regole-mappe.md R3-R4, step G2 of design/piano-generatore-mappe.md):
//! a nearly flat relief that follows the scheme. Soft undulations; the hills only where the scheme asks, oval, their
//! flanks within the tank's grade; the watercourse's valley with soft banks (a canal walled); the hamlets levelled;
//! each road laid on the ground along its own profile within its grade, over its bridge or down to its ford, blended
//! into the land over its shoulders. [`measure`] checks R3 and R4 on the result.
//!
//! Pure, on a grid of `cell_m` (1 m); the voxel world is built from it in G3. Coordinates as the scheme's: x across,
//! y along the travel.

use bevy::math::Vec2;
use serde::Deserialize;

use super::scheme::{Check, Crossing, RouteKind, Scheme, WaterKind, ZoneKind};

/// The ground's rules, `[relief]` of the biome's file.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReliefCfg {
    pub cell_m: f32,
    pub tries: u32,
    /// A scheme whose ground fails every draw is itself drawn again from the next sub-seed, at most this often.
    pub redraws: u32,
    pub wave_m: [f32; 2],
    pub wave_amp_m: [f32; 2],
    pub hill_top: f32,
    pub hill_slope: f32,
    /// Rv3: the tallest hills' flanks this steep (a hill's slope runs from `hill_slope` at 4 m to this at 12 m), but
    /// for one gentle side.
    pub hill_slope_steep: f32,
    /// Rv3: an escarpment's face this steep on average, and its gaps' ramps this gentle.
    pub scarp_steep: f32,
    pub gap_grade: f32,
    pub hill_aspect: [f32; 2],
    pub fiume_depth_m: [f32; 2],
    pub ruscello_depth_m: [f32; 2],
    pub canale_depth_m: f32,
    pub bank_slope: [f32; 2],
    /// Rv4 (second revision): the flood plain's bluffs, up to the land round it, this steep.
    pub bluff_slope: f32,
    /// Rv4: two bridges of a road closer than this (metres between the crossings) are one long steel span.
    pub bridge_merge_m: f32,
    pub fiume_water_m: [f32; 2],
    pub ruscello_water_m: [f32; 2],
    pub canale_water_m: f32,
    pub ford_depth_m: f32,
    pub deck_clear_m: f32,
    pub grade_strada: f32,
    pub grade: f32,
    pub half_strada_m: f32,
    pub half_borgo_m: f32,
    pub half_bosco_m: f32,
    pub half_traverse_m: f32,
    pub shoulder_m: f32,
    pub smooth_m: f32,
    pub borgo_margin_m: f32,
    pub limits: ReliefLimits,
}

/// R9 on the ground, `[relief.limits]`.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReliefLimits {
    pub relief_m: f32,
    pub grade: f32,
    pub grade_strada: f32,
    pub borgo_flat_m: f32,
    pub bank_max: f32,
    pub hill_tol_m: f32,
    pub axis_share: f32,
    pub axis_deg: f32,
    pub slope_min: f32,
}

/// A bridge's deck: its two ends and its height.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Deck {
    pub a: Vec2,
    pub b: Vec2,
    pub z: f32,
    /// The water under it.
    pub water: f32,
    /// Half the roadway's width.
    pub half: f32,
}

/// A ford: where, the road's height in it and the water's.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ford {
    pub at: Vec2,
    pub road: f32,
    pub water: f32,
}

/// The ground on its grid.
#[derive(Clone, Debug, PartialEq)]
pub struct Ground {
    pub cell: f32,
    pub nx: usize,
    pub ny: usize,
    /// The ground's height at each node, metres.
    pub z: Vec<f32>,
    /// The water's surface where there is water, else `NEG_INFINITY`.
    pub water: Vec<f32>,
    /// What each node is: 0 land, 1 roadway, 2 hamlet, 3 the water's bed or bank, 4 a road's shoulder, 5 a hamlet's
    /// margin, 6 an escarpment's face (only 0 is natural ground for the curves' measure).
    pub kind: Vec<u8>,
    /// How deep the valley is cut here (0 off it), for the banks' measure.
    pub cut: Vec<f32>,
    pub decks: Vec<Deck>,
    pub fords: Vec<Ford>,
    /// The hills as built: centre, the flat top's radius, the height asked.
    pub hills: Vec<(Vec2, f32, f32)>,
    /// The spans of the routes over the bridges: (route, from, to metres along it), left out of the grade's measure.
    pub spans: Vec<(usize, f32, f32)>,
}

impl Ground {
    fn i(&self, x: usize, y: usize) -> usize {
        y * self.nx + x
    }

    /// The ground's height at `p`, bilinear.
    pub fn at(&self, p: Vec2) -> f32 {
        let fx = (p.x / self.cell).clamp(0.0, (self.nx - 1) as f32 - 1e-3);
        let fy = (p.y / self.cell).clamp(0.0, (self.ny - 1) as f32 - 1e-3);
        let (x, y) = (fx.floor() as usize, fy.floor() as usize);
        let (tx, ty) = (fx - x as f32, fy - y as f32);
        let a = self.z[self.i(x, y)] * (1.0 - tx) + self.z[self.i(x + 1, y)] * tx;
        let b = self.z[self.i(x, y + 1)] * (1.0 - tx) + self.z[self.i(x + 1, y + 1)] * tx;
        a * (1.0 - ty) + b * ty
    }

    fn pos(&self, i: usize) -> Vec2 {
        Vec2::new((i % self.nx) as f32 * self.cell, (i / self.nx) as f32 * self.cell)
    }

    /// Whether a work of man (a road, its shoulder, a hamlet) lies within `r` nodes of node `i`.
    pub fn near_works(&self, i: usize, r: usize) -> bool {
        let (x, y) = (i % self.nx, i / self.nx);
        (y.saturating_sub(r)..=(y + r).min(self.ny - 1)).any(|yy| (x.saturating_sub(r)..=(x + r).min(self.nx - 1)).any(|xx| matches!(self.kind[self.i(xx, yy)], 1 | 2 | 4 | 5)))
    }

    /// The slope at node `i` (central differences): its size and its downhill direction.
    pub fn slope(&self, i: usize) -> (f32, Vec2) {
        let (x, y) = (i % self.nx, i / self.nx);
        let (x0, x1) = (x.saturating_sub(1), (x + 1).min(self.nx - 1));
        let (y0, y1) = (y.saturating_sub(1), (y + 1).min(self.ny - 1));
        let gx = (self.z[self.i(x1, y)] - self.z[self.i(x0, y)]) / ((x1 - x0).max(1) as f32 * self.cell);
        let gy = (self.z[self.i(x, y1)] - self.z[self.i(x, y0)]) / ((y1 - y0).max(1) as f32 * self.cell);
        let g = Vec2::new(gx, gy);
        (g.length(), g)
    }
}

/// The ground of `s` (R0.2): drawn until every measure passes, at most `tries` times; the failing one and its card
/// when none passes.
pub fn generate(c: &ReliefCfg, s: &Scheme) -> Result<Ground, (Ground, Vec<Check>)> {
    let mut last = None;
    for t in 0..c.tries.max(1) {
        let g = build(c, s, s.seed.wrapping_mul(0xA24B_AED4_963E_E407) ^ u64::from(t));
        let card = measure(c, s, &g);
        if card.iter().all(|k| k.ok) {
            return Ok(g);
        }
        last = Some((g, card));
    }
    Err(last.expect("at least one try"))
}

/// A stage's scheme and its ground, both passing every measure (R0.2): a scheme whose ground fails all its draws is
/// drawn again from the next sub-seed (the stage's own seed first), at most `relief.redraws` times. On failure, the
/// last pair and the ground's failed card.
pub fn stage_pair(c: &super::scheme::SchemeCfg, seed: u64) -> Result<(Scheme, Ground), (Scheme, Ground, Vec<Check>)> {
    let mut last = None;
    for t in 0..=u64::from(c.relief.redraws) {
        let sub = if t == 0 { seed } else { seed ^ (t << 40) };
        let (s, scheme_ok) = match super::scheme::generate(c, sub) {
            Ok(s) => (s, true),
            Err((s, _)) => (s, false),
        };
        match generate(&c.relief, &s) {
            Ok(g) if scheme_ok => return Ok((s, g)),
            Ok(g) => last = Some((s, g, Vec::new())),
            Err((g, card)) => last = Some((s, g, card)),
        }
    }
    Err(last.expect("at least one draw"))
}

/// Builds the ground of `s` from the draw `seed`.
pub fn build(c: &ReliefCfg, s: &Scheme, seed: u64) -> Ground {
    let cell = c.cell_m;
    let (nx, ny) = ((s.w / cell).ceil() as usize + 1, (s.l / cell).ceil() as usize + 1);
    let n = nx * ny;
    let mut r = Rng(seed ^ 0x2545_F491_4F6C_DD1D);
    let mut g = Ground { cell, nx, ny, z: vec![0.0; n], water: vec![f32::NEG_INFINITY; n], kind: vec![0; n], cut: vec![0.0; n], decks: Vec::new(), fords: Vec::new(), hills: Vec::new(), spans: Vec::new() };
    // the soft undulations: two octaves of value noise on lattices turned off the map's axes (R0.3)
    for (k, amp) in c.wave_m.iter().zip(c.wave_amp_m) {
        let (lam, turn, salt) = (*k, r.range([0.3, 1.2]), r.next());
        let (sn, cs) = turn.sin_cos();
        for i in 0..n {
            let p = g.pos(i);
            let q = Vec2::new(p.x * cs - p.y * sn, p.x * sn + p.y * cs) / lam;
            g.z[i] += amp * value_noise(q, salt);
        }
    }
    // the escarpments and the ridge: a steep natural step, its face `h / scarp_steep` wide, the side left of its line
    // raised; in a gap the face widens to a gentle ramp
    // how far each node lies from the flood plain (up to 60 m): a corridor's flank sinks to nothing by the water
    let mut wet_d = vec![f32::INFINITY; n];
    if let Some(w) = &s.water {
        for (p, pl) in w.axis.iter().zip(&w.plain) {
            stamp(&g, *p, pl + 60.0, |i, d| wet_d[i] = wet_d[i].min((d - pl).max(0.0)));
        }
    }
    for sc in &s.scarps {
        let f = scarp_field(sc, g.nx, g.ny, cell);
        let face = sc.h / c.scarp_steep;
        for i in 0..n {
            let (d, along) = f[i];
            if !d.is_finite() {
                continue;
            }
            let open = if sc.flank { 40.0 } else { 6.0 };
            let gap = sc.gaps.iter().map(|q| 1.0 - smoothstep(((along - q).abs() - open) / 12.0)).fold(0.0, f32::max);
            let tw = face + (sc.h / c.gap_grade - face) * gap;
            let up = match sc.band {
                None => smoothstep((d + tw * 0.5) / tw),
                Some(b) => smoothstep((d + b * 0.5 + tw * 0.5) / tw) * smoothstep((b * 0.5 - d + tw * 0.5) / tw),
            };
            let by_water = if sc.flank { smoothstep((wet_d[i] - 12.0) / 36.0) } else { 1.0 };
            g.z[i] += sc.h * up * by_water;
            // the face of a step (not a gap's ramp): rough ground by design, not a bank and not undulation
            if up > 0.02 && up < 0.98 && gap < 0.5 && by_water > 0.5 {
                g.kind[i] = 6;
            }
        }
    }
    // the hills: an oval flat top and flanks that fall as a cosine; the taller the hill the steeper its flanks, but
    // for one gentle side the tank can climb
    for h in &s.hills {
        let aspect = r.range(c.hill_aspect);
        let turn = r.range([0.0, std::f32::consts::PI]);
        let gentle = Vec2::from_angle(r.range([0.0, std::f32::consts::TAU]));
        let (sn, cs) = turn.sin_cos();
        let top = h.r * c.hill_top;
        let k = ((h.h - 4.0) / 8.0).clamp(0.0, 1.0);
        let slope = c.hill_slope + (c.hill_slope_steep - c.hill_slope) * k;
        let skirt = (h.h * std::f32::consts::PI / (2.0 * slope)).max(h.r - top);
        let soft = h.h * std::f32::consts::PI / (2.0 * c.hill_slope);
        for i in 0..n {
            let v = g.pos(i) - h.at;
            let q = Vec2::new((v.x * cs + v.y * sn) / aspect, -v.x * sn + v.y * cs);
            let d = q.length();
            let face = v.normalize_or(Vec2::X).dot(gentle).max(0.0).powi(2);
            let sk = skirt + (soft.max(skirt) - skirt) * face;
            if d < top + sk {
                let t = ((d - top) / sk).clamp(0.0, 1.0);
                g.z[i] += h.h * 0.5 * (1.0 + (std::f32::consts::PI * t).cos());
            }
        }
        g.hills.push((h.at, top, h.h));
    }
    // the watercourse: a valley with soft banks (as steep as bank_slope at most) or a walled canal
    let mut water_level: Option<(f32, f32, f32, f32)> = None; // half width, depth, water depth, bank width
    let mut fill: Option<(f32, Vec<f32>)> = None; // the surface, each node's distance from a channel
    if let Some(w) = &s.water {
        let (depth, wdepth) = match w.kind {
            WaterKind::Fiume => (r.range(c.fiume_depth_m), r.range(c.fiume_water_m)),
            WaterKind::Ruscello => (r.range(c.ruscello_depth_m), r.range(c.ruscello_water_m)),
            WaterKind::Canale => (c.canale_depth_m, c.canale_water_m),
        };
        let half = w.wid.iter().copied().fold(w.width, f32::max) * 0.5;
        // the banks rise from the bed at one slope (within bank_max): the land is cut only where it stands above
        // that line, softly; a canal has walls
        let slope = r.range(c.bank_slope);
        let bank = if w.kind == WaterKind::Canale { 0.0 } else { (c.limits.relief_m.min(8.0) + depth) / slope };
        water_level = Some((half, depth, wdepth, bank.min(12.0)));
        // the water's level along its course: the ground averaged over 40 m, never rising downstream (a river flows)
        let raw: Vec<f32> = w.pts.iter().map(|p| g.at(*p)).collect();
        let m = raw.len();
        let mut lev: Vec<f32> = (0..m)
            .map(|k| {
                let (a, b) = (k.saturating_sub(10), (k + 10).min(m - 1));
                raw[a..=b].iter().sum::<f32>() / (b - a + 1) as f32
            })
            .collect();
        let down = m > 1 && lev[0] < lev[m - 1];
        if down {
            lev.reverse();
        }
        for k in 1..m {
            lev[k] = lev[k].min(lev[k - 1]);
        }
        if down {
            lev.reverse();
        }
        // one level for the whole stretch: a lowland river falls a few centimetres over a few hundred metres, and a
        // surface stepping down a voxel at a time reads as terraces, not water (the playtest of 2026-12-11)
        let flat = lev.iter().copied().fold(f32::INFINITY, f32::min);
        lev.iter_mut().for_each(|l| *l = flat);
        // every channel: the main one, then the branch and the oxbows at the level of the main one's nearest point;
        // each (where, half width, the floor within it, whether it holds water)
        let level_near = |p: Vec2| {
            let (_, sp) = super::scheme::poly_nearest(&w.pts, p, 2.0);
            lev[((sp / 2.0).round() as usize).min(m - 1)]
        };
        let mut lines: Vec<(Vec2, f32, f32, bool, f32)> = w.pts.iter().zip(&w.wid).zip(&lev).map(|((p, wd), l)| (*p, *wd * 0.5, *l - depth, true, slope)).collect();
        for (pts, wid) in w.branch.iter().chain(w.lakes.iter()) {
            for (p, wd) in pts.iter().zip(wid) {
                lines.push((*p, *wd * 0.5, level_near(*p) - depth, true, slope));
            }
        }
        // Rv4 (second revision): the flood plain, flat a little over the water across the meanders' belt
        if w.kind != WaterKind::Canale {
            for (p, pl) in w.axis.iter().zip(&w.plain) {
                lines.push((*p, *pl, level_near(*p) - depth + wdepth + w.plain_h, false, c.bluff_slope));
            }
        }
        // the lowest the land may stand at each node: the floor, then the bank's line
        let mut cap = vec![f32::INFINITY; n];
        let mut surf = vec![f32::NEG_INFINITY; n];
        let mut near = vec![f32::INFINITY; n];
        let mut near_ch = vec![f32::INFINITY; n];
        // the plain's own line: where the water's lies well under it, the slope is a bank; elsewhere a bluff
        let mut cap_plain = vec![f32::INFINITY; n];
        // the valley reaches at most 40 m past the water or the plain, its cut fading over the last 15 m: a hill or an
        // escarpment farther off keeps its height
        let reach_past = bank.min(40.0) + cell;
        for &(p, half, floor, wet, rise) in &lines {
            stamp(&g, p, half + reach_past, |i, d| {
                let line = floor + rise * (d - half).max(0.0);
                if w.kind == WaterKind::Canale && d > half {
                    return;
                }
                cap[i] = cap[i].min(line);
                if !wet {
                    cap_plain[i] = cap_plain[i].min(line);
                }
                near[i] = near[i].min(d - half);
                if wet {
                    near_ch[i] = near_ch[i].min(d - half);
                    if d <= half {
                        surf[i] = surf[i].max(floor + wdepth);
                    }
                }
            });
        }
        for i in 0..n {
            if !cap[i].is_finite() {
                continue;
            }
            // a soft minimum: no crease where the bank meets the land
            let (z, k) = (g.z[i], 0.6);
            let h = (0.5 + 0.5 * (cap[i] - z) / k).clamp(0.0, 1.0);
            let fade = 1.0 - smoothstep((near[i] - (reach_past - cell - 15.0)) / 15.0);
            let nz = z + (cap[i] + (z - cap[i]) * h - k * h * (1.0 - h) - z) * fade;
            if nz < z - 0.01 {
                g.cut[i] = z - nz;
                g.z[i] = nz;
                // the bank proper: the band by the water (farther off, a cut into a rise is a bluff, not a bank)
                if near_ch[i] <= 25.0 && cap[i] < cap_plain[i] - 0.5 && g.kind[i] != 6 {
                    g.kind[i] = 3;
                }
            }
            if surf[i].is_finite() {
                g.water[i] = surf[i];
                g.kind[i] = 3;
            }
        }
        // the water fills its bed to the shore (done once the roads are laid, which keep their own ground)
        fill = Some((flat - depth + wdepth, near_ch));
    }
    // the hamlets levelled (R3: within 1 m), blended into the land over borgo_margin
    let mut flats: Vec<(Vec2, Vec2, f32, f32, f32)> = Vec::new(); // middle, axis, half length, half width, level
    for ro in &s.routes {
        for z in ro.zones.iter().filter(|z| z.kind == ZoneKind::Borgo) {
            let (a, b) = (ro.at(z.s.0), ro.at(z.s.1));
            let (mid, d) = (ro.at((z.s.0 + z.s.1) * 0.5), (b - a).normalize_or(Vec2::Y));
            let (hl, hw) = ((z.s.1 - z.s.0) * 0.5, z.half);
            let inside = |p: Vec2| {
                let v = p - mid;
                (v.dot(d).abs() - hl).max(v.dot(d.perp()).abs() - hw)
            };
            let (mut sum, mut cnt) = (0.0, 0.0);
            for i in 0..n {
                if inside(g.pos(i)) <= 0.0 && !g.water[i].is_finite() {
                    sum += g.z[i];
                    cnt += 1.0;
                }
            }
            let flat = if cnt > 0.0 { sum / cnt } else { g.at(mid) };
            flats.push((mid, d, hl, hw, flat));
            for i in 0..n {
                let e = inside(g.pos(i));
                if e <= c.borgo_margin_m && !g.water[i].is_finite() {
                    let w = 1.0 - smoothstep((e / c.borgo_margin_m).clamp(0.0, 1.0));
                    g.z[i] += (flat - g.z[i]) * w;
                    g.kind[i] = if e <= 0.0 { 2 } else { 5 };
                }
            }
        }
    }
    // the roads: each route, then each link, on its own profile
    let lines: Vec<(Option<usize>, Vec<Vec2>, f32, f32, f32)> = s
        .routes
        .iter()
        .enumerate()
        .map(|(i, ro)| {
            let (half, grade) = match ro.kind {
                RouteKind::Strada => (c.half_strada_m, c.grade_strada),
                RouteKind::Borgo => (c.half_borgo_m, c.grade),
                RouteKind::Bosco => (c.half_bosco_m, c.grade),
            };
            (Some(i), ro.pts.clone(), ro.step, half, grade)
        })
        .chain(s.traverses.iter().map(|t| (None, t.pts.clone(), 2.0, c.half_traverse_m, c.grade)))
        .chain(s.spurs.iter().map(|p| (None, p.clone(), 2.0, c.half_traverse_m, c.grade)))
        .collect();
    for (route, pts, step, half, grade) in lines {
        lay_road(c, s, &mut g, route, &pts, step, half, grade, water_level, &flats);
    }
    // every node by a channel lower than the water's surface holds water too, but a road's and its shoulders'
    if let Some((level, near_ch)) = fill {
        for i in 0..n {
            if !g.water[i].is_finite() && near_ch[i] <= 14.0 && g.z[i] < level - 0.05 && g.kind[i] != 1 && g.kind[i] != 4 {
                g.water[i] = level;
                g.kind[i] = 3;
            }
        }
    }
    g
}

/// One road on the ground: its profile from the ground averaged along it, held within `grade`, level over its
/// bridges, down to its fords; then pressed into the ground with soft shoulders.
#[allow(clippy::too_many_arguments)]
fn lay_road(c: &ReliefCfg, s: &Scheme, g: &mut Ground, route: Option<usize>, pts: &[Vec2], step: f32, half: f32, grade: f32, water: Option<(f32, f32, f32, f32)>, flats: &[(Vec2, Vec2, f32, f32, f32)]) {
    let m = pts.len();
    if m < 2 {
        return;
    }
    let raw: Vec<f32> = pts.iter().map(|p| g.at(*p)).collect();
    let win = ((c.smooth_m / step) as usize / 2).max(1);
    let mut p: Vec<f32> = (0..m)
        .map(|k| {
            let (a, b) = (k.saturating_sub(win), (k + win).min(m - 1));
            raw[a..=b].iter().sum::<f32>() / (b - a + 1) as f32
        })
        .collect();
    // through a hamlet the road keeps the hamlet's level
    let mut pinned = vec![false; m];
    for (k, pt) in pts.iter().enumerate() {
        for &(mid, d, hl, hw, flat) in flats {
            let v = *pt - mid;
            if v.dot(d).abs() <= hl && v.dot(d.perp()).abs() <= hw {
                p[k] = flat;
                pinned[k] = true;
            }
        }
    }
    // the crossings of this route: a bridge's span level between its ends, over the water; two bridges closer than
    // bridge_merge_m (a river round an island) are one long span, the island left as it is under it
    let mut spans: Vec<(usize, usize)> = Vec::new();
    let mut opens: Vec<(usize, usize)> = Vec::new();
    let mut fords: Vec<(usize, f32, f32)> = Vec::new();
    if let (Some(ri), Some(w), Some((wh, depth, wdepth, bank))) = (route, &s.water, water) {
        let mut bridges: Vec<(usize, f32)> = Vec::new();
        for (_, at, sp, how) in w.crossings.iter().filter(|x| x.0 == ri) {
            let surface = g.at(*at).min(raw[((sp / step) as usize).min(m - 1)]) + 0.0;
            let surface = g.water[g.i(((at.x / g.cell).round() as usize).min(g.nx - 1), ((at.y / g.cell).round() as usize).min(g.ny - 1))].max(surface - depth + wdepth);
            let k = ((sp / step).round() as usize).min(m - 1);
            match how {
                Crossing::Ponte => bridges.push((k, surface)),
                Crossing::Guado => fords.push((k, surface - c.ford_depth_m, surface)),
            }
        }
        bridges.sort_by_key(|b| b.0);
        let merge = (c.bridge_merge_m / step).round() as usize;
        let mut groups: Vec<(usize, usize, f32)> = Vec::new();
        for (k, sfc) in bridges {
            match groups.last_mut() {
                Some(gp) if k - gp.1 <= merge => {
                    gp.1 = k;
                    gp.2 = gp.2.max(sfc);
                }
                _ => groups.push((k, k, sfc)),
            }
        }
        let reach = ((wh + bank + 2.0) / step).ceil() as usize;
        for (k0, k1, surface) in groups {
            let (a, b) = (k0.saturating_sub(reach), (k1 + reach).min(m - 1));
            let deck = ((p[a] + p[b]) * 0.5).max(surface + c.deck_clear_m);
            for q in p.iter_mut().take(b + 1).skip(a) {
                *q = deck;
            }
            spans.push((a, b));
            opens.push((k0, k1));
            g.decks.push(Deck { a: pts[a], b: pts[b], z: deck, water: surface, half });
            g.spans.push((ri, a as f32 * step, b as f32 * step));
        }
    }
    // within the grade: forward and back, the bridges' decks held
    for _ in 0..2 {
        for k in 1..m {
            if !pinned[k] && !spans.iter().any(|&(a, b)| k > a && k <= b) {
                p[k] = p[k].clamp(p[k - 1] - grade * step, p[k - 1] + grade * step);
            }
        }
        for k in (0..m - 1).rev() {
            if !pinned[k] && !spans.iter().any(|&(a, b)| k >= a && k < b) {
                p[k] = p[k].clamp(p[k + 1] - grade * step, p[k + 1] + grade * step);
            }
        }
    }
    // down to the fords: ramps at the grade, the ford level across the water
    if let Some((wh, ..)) = water {
        for &(k, level, surface) in &fords {
            let flat = ((wh + 2.0) / step).ceil() as usize;
            for (j, q) in p.iter_mut().enumerate() {
                let d = (j as f32 - k as f32).abs() * step;
                let off = (d - flat as f32 * step).max(0.0);
                *q = q.min(level + grade * off);
                if off == 0.0 {
                    *q = level;
                }
            }
            g.fords.push(Ford { at: pts[k], road: level, water: surface });
        }
    }
    // pressed into the ground: the roadway at its profile, the shoulders blended; nothing under a bridge
    let reach = half + c.shoulder_m;
    let mut best = vec![(f32::INFINITY, 0usize); g.z.len()];
    for (k, pt) in pts.iter().enumerate() {
        stamp(g, *pt, reach, |i, d| {
            if d < best[i].0 {
                best[i] = (d, k);
            }
        });
    }
    for i in 0..g.z.len() {
        let (d, k) = best[i];
        // under a bridge only the water stays open: up to its edge the road runs on an embankment at the deck's level,
        // where the bridge's abutments stand
        if !d.is_finite() || (g.water[i].is_finite() && spans.iter().any(|&(a, b)| k >= a && k <= b)) || opens.iter().any(|&(a, b)| k > a && k < b) || (route.is_none() && g.kind[i] == 1) {
            continue;
        }
        let w = if d <= half { 1.0 } else { 1.0 - smoothstep(((d - half) / c.shoulder_m).clamp(0.0, 1.0)) };
        g.z[i] += (p[k] - g.z[i]) * w;
        if (g.kind[i] == 3 || g.kind[i] == 0) && w > 0.0 {
            g.kind[i] = 4;
        }
        if d <= half {
            g.kind[i] = 1;
            if !fords.iter().any(|f| (f.0 as f32 - k as f32).abs() * step < 12.0) {
                g.water[i] = f32::NEG_INFINITY;
            }
        }
    }
}

/// Calls `f(node, distance)` for every node within `r` of `c`.
fn stamp(g: &Ground, c: Vec2, r: f32, mut f: impl FnMut(usize, f32)) {
    let (x0, x1) = (((c.x - r) / g.cell).floor().max(0.0) as usize, (((c.x + r) / g.cell).ceil() as usize).min(g.nx - 1));
    let (y0, y1) = (((c.y - r) / g.cell).floor().max(0.0) as usize, (((c.y + r) / g.cell).ceil() as usize).min(g.ny - 1));
    for y in y0..=y1 {
        for x in x0..=x1 {
            let i = y * g.nx + x;
            let d = g.pos(i).distance(c);
            if d <= r {
                f(i, d);
            }
        }
    }
}

// ---------------------------------------------------------------------------------------------------------------
// The measures

/// The ground's card: R3 and R4 against `[relief.limits]`.
pub fn measure(c: &ReliefCfg, s: &Scheme, g: &Ground) -> Vec<Check> {
    let lim = &c.limits;
    let mut card = Vec::new();
    let mut add = |name: &'static str, value: String, limit: String, ok: bool| card.push(Check { name, value, limit, ok });
    // R3: the dry ground's relief
    let dry: Vec<f32> = (0..g.z.len()).filter(|&i| g.water[i] == f32::NEG_INFINITY).map(|i| g.z[i]).collect();
    let (lo, hi) = dry.iter().fold((f32::INFINITY, f32::NEG_INFINITY), |a, &z| (a.0.min(z), a.1.max(z)));
    add("dislivello", format!("{:.1} m", hi - lo), format!("≤ {:.0} m", lim.relief_m), hi - lo <= lim.relief_m);
    // R3: the grade along each route (over 6 m, the bridges left out)
    let mut worst = (0.0_f32, true, Vec2::ZERO);
    for (ri, ro) in s.routes.iter().enumerate() {
        let max = if ro.kind == RouteKind::Strada { lim.grade_strada } else { lim.grade };
        let base = 6.0;
        let mut sp = 0.0;
        while sp + base <= ro.len() {
            let on_span = g.spans.iter().any(|&(r, a, b)| r == ri && sp + base >= a - 2.0 && sp <= b + 2.0);
            if !on_span {
                let gr = (g.at(ro.at(sp + base)) - g.at(ro.at(sp))).abs() / base;
                if gr > worst.0 {
                    worst.0 = gr;
                    worst.2 = ro.at(sp + base * 0.5);
                }
                worst.1 &= gr <= max;
            }
            sp += 2.0;
        }
    }
    add("pendenza lungo le vie", format!("{:.1}% (a x {:.0}, y {:.0})", worst.0 * 100.0, worst.2.x, worst.2.y), format!("≤ {:.0}% (strada principale ≤ {:.1}%)", lim.grade * 100.0, lim.grade_strada * 100.0), worst.1);
    // R3: the hamlets levelled
    let mut flat = 0.0_f32;
    for ro in &s.routes {
        for z in ro.zones.iter().filter(|z| z.kind == ZoneKind::Borgo) {
            let (a, b) = (ro.at(z.s.0), ro.at(z.s.1));
            let (mid, d) = (ro.at((z.s.0 + z.s.1) * 0.5), (b - a).normalize_or(Vec2::Y));
            let (hl, hw) = ((z.s.1 - z.s.0) * 0.5, z.half);
            let zs: Vec<f32> = (0..g.z.len())
                .filter(|&i| {
                    let v = g.pos(i) - mid;
                    v.dot(d).abs() <= hl && v.dot(d.perp()).abs() <= hw && g.kind[i] == 2
                })
                .map(|i| g.z[i])
                .collect();
            if let (Some(a), Some(b)) = (zs.iter().copied().reduce(f32::min), zs.iter().copied().reduce(f32::max)) {
                flat = flat.max(b - a);
            }
        }
    }
    add("borghi spianati", format!("{flat:.2} m"), format!("≤ {:.0} m", lim.borgo_flat_m), flat <= lim.borgo_flat_m);
    // R3: the natural banks
    let natural = s.water.as_ref().is_some_and(|w| w.kind != WaterKind::Canale);
    let (bank, bat) = if natural { (0..g.z.len()).filter(|&i| g.cut[i] > 0.0 && g.water[i] == f32::NEG_INFINITY && g.kind[i] == 3 && !g.near_works(i, 2)).map(|i| (g.slope(i).0, g.pos(i))).fold((0.0, Vec2::ZERO), |a, b| if b.0 > a.0 { b } else { a }) } else { (0.0, Vec2::ZERO) };
    add("sponde naturali", if natural { format!("{:.0}% (a x {:.0}, y {:.0})", bank * 100.0, bat.x, bat.y) } else { "—".into() }, format!("≤ {:.0}%", lim.bank_max * 100.0), bank <= lim.bank_max + 0.01);
    // R2.5 on the ground: each hill's height over the land about it
    let mut hills_ok = true;
    let mut hv = Vec::new();
    for &(at, top, h) in &g.hills {
        let peak = (0..g.z.len()).filter(|&i| g.pos(i).distance(at) <= top).map(|i| g.z[i]).fold(f32::NEG_INFINITY, f32::max);
        let k = ((h - 4.0) / 8.0).clamp(0.0, 1.0);
        let skirt = (h * std::f32::consts::PI / (2.0 * (c.hill_slope + (c.hill_slope_steep - c.hill_slope) * k))).max(0.0);
        let mut ring: Vec<f32> = (0..64).map(|k| at + Vec2::from_angle(k as f32 * std::f32::consts::TAU / 64.0) * (top + skirt * c.hill_aspect[1] + 6.0)).filter(|p| p.x >= 0.0 && p.y >= 0.0 && p.x <= (g.nx - 1) as f32 * g.cell && p.y <= (g.ny - 1) as f32 * g.cell).map(|p| g.at(p)).collect();
        // the median of the ring: the gentle side's longer slope, a road or a valley on one side do not move it
        ring.sort_by(f32::total_cmp);
        let base = if ring.is_empty() { 0.0 } else { ring[ring.len() / 2] };
        let got = peak - base;
        hills_ok &= (got - h).abs() <= lim.hill_tol_m;
        hv.push(format!("{got:.1} m su {h:.1}"));
    }
    add("alture sul terreno", if hv.is_empty() { "nessuna".into() } else { hv.join(", ") }, format!("l'altezza chiesta ± {:.1} m sul terreno intorno", lim.hill_tol_m), hills_ok);
    // R4: the crossings
    let mut cross_ok = true;
    let mut cv = Vec::new();
    for d in &g.decks {
        cross_ok &= d.z - d.water >= c.deck_clear_m - 0.05;
        cv.push(format!("ponte {:.1} m sull'acqua", d.z - d.water));
    }
    for f in &g.fords {
        cross_ok &= f.water - f.road <= c.ford_depth_m + 0.05;
        cv.push(format!("guado {:.1} m d'acqua", f.water - f.road));
    }
    // every crossing under a deck (one long deck may carry two, Rv4) or at a ford
    if let Some(w) = &s.water {
        for (_, at, _, how) in &w.crossings {
            cross_ok &= match how {
                Crossing::Ponte => g.decks.iter().any(|d| {
                    let (ab, ap) = (d.b - d.a, *at - d.a);
                    let t = (ap.dot(ab) / ab.length_squared().max(1e-6)).clamp(0.0, 1.0);
                    (d.a + ab * t).distance(*at) < 3.0
                }),
                Crossing::Guado => g.fords.iter().any(|f| f.at.distance(*at) < 3.0),
            };
        }
    }
    add("ponti e guadi", if cv.is_empty() { "nessuna acqua".into() } else { cv.join(", ") }, format!("ponte ≥ {:.1} m sull'acqua, guado ≤ {:.1} m", c.deck_clear_m, c.ford_depth_m), cross_ok);
    // R0.3: natural ground has no slopes facing the map's axes more than chance would
    let (mut axis, mut all) = (0u32, 0u32);
    for i in 0..g.z.len() {
        if g.kind[i] != 0 {
            continue;
        }
        let (m, dir) = g.slope(i);
        if m < lim.slope_min {
            continue;
        }
        all += 1;
        let a = dir.y.atan2(dir.x).to_degrees().rem_euclid(90.0);
        if a <= lim.axis_deg || a >= 90.0 - lim.axis_deg {
            axis += 1;
        }
    }
    let share = if all > 0 { axis as f32 / all as f32 } else { 0.0 };
    add("natura curva", format!("{:.1}% dei pendii verso gli assi", share * 100.0), format!("≤ {:.0}% (a caso: {:.1}%)", lim.axis_share * 100.0, lim.axis_deg * 4.0 / 360.0 * 100.0 * 2.0), share <= lim.axis_share);
    card
}

/// For each node, its signed distance across an escarpment's line (positive on the raised side, left of the line's
/// direction) and how far along the line it lies. The line runs mostly along one axis (across the travel, or along it
/// for a corridor's flank): it is read as a function of that axis.
fn scarp_field(sc: &super::scheme::Scarp, nx: usize, ny: usize, cell: f32) -> Vec<(f32, f32)> {
    let (a, b) = (sc.pts[0], sc.pts[sc.pts.len() - 1]);
    let along_x = (b.x - a.x).abs() >= (b.y - a.y).abs();
    let dir = if along_x { (b.x - a.x).signum() } else { (b.y - a.y).signum() };
    // the line as v(u): across coordinate and arc length at each metre of the main axis
    let (u0, u1) = if along_x { (a.x.min(b.x), a.x.max(b.x)) } else { (a.y.min(b.y), a.y.max(b.y)) };
    let steps = (u1 - u0).ceil().max(1.0) as usize + 1;
    let mut v = vec![0.0f32; steps];
    let mut arc = vec![0.0f32; steps];
    let (mut k, mut acc) = (0usize, 0.0f32);
    let pts: Vec<Vec2> = if dir > 0.0 { sc.pts.clone() } else { sc.pts.iter().rev().copied().collect() };
    let uv = |p: Vec2| if along_x { (p.x, p.y) } else { (p.y, p.x) };
    for (j, vj) in v.iter_mut().enumerate() {
        let u = u0 + j as f32;
        while k + 2 < pts.len() && uv(pts[k + 1]).0 < u {
            acc += pts[k].distance(pts[k + 1]);
            k += 1;
        }
        let (p0, p1) = (uv(pts[k]), uv(pts[(k + 1).min(pts.len() - 1)]));
        let t = if (p1.0 - p0.0).abs() > 1e-4 { ((u - p0.0) / (p1.0 - p0.0)).clamp(0.0, 1.0) } else { 0.0 };
        *vj = p0.1 + (p1.1 - p0.1) * t;
        arc[j] = acc + pts[k].distance(pts[(k + 1).min(pts.len() - 1)]) * t;
    }
    let total = arc[steps - 1];
    let mut out = vec![(f32::NAN, 0.0); nx * ny];
    for y in 0..ny {
        for x in 0..nx {
            let p = Vec2::new(x as f32 * cell, y as f32 * cell);
            let (u, w) = uv(p);
            let j = ((u - u0).round().max(0.0) as usize).min(steps - 1);
            let slope = (v[(j + 1).min(steps - 1)] - v[j.saturating_sub(1)]) / 2.0;
            let d = (w - v[j]) / (1.0 + slope * slope).sqrt();
            // left of the line's direction: +y for a line drawn along +x, -x for one drawn along +y
            let d = if along_x { d * dir } else { -d * dir };
            let s = if dir > 0.0 { arc[j] } else { total - arc[j] };
            out[x + nx * y] = (d, s);
        }
    }
    out
}

// ---------------------------------------------------------------------------------------------------------------
// The picture of the ground for the atlas

/// The ground as an RGB picture, a pixel every `px_m` metres, the y axis up (the entry at the bottom): the land
/// tinted by height and shaded from the north-west, a contour every metre, the roads grey, the water blue, the
/// bridges dark over it.
pub fn picture(g: &Ground, px_m: f32) -> (u32, u32, Vec<u8>) {
    let (w, h) = (((g.nx - 1) as f32 * g.cell / px_m) as u32, ((g.ny - 1) as f32 * g.cell / px_m) as u32);
    let (lo, hi) = g.z.iter().fold((f32::INFINITY, f32::NEG_INFINITY), |a, &z| (a.0.min(z), a.1.max(z)));
    let mut rgb = Vec::with_capacity((w * h * 3) as usize);
    let light = Vec2::new(-0.7, 0.7).normalize();
    for row in 0..h {
        for col in 0..w {
            let p = Vec2::new((col as f32 + 0.5) * px_m, (h - 1 - row) as f32 * px_m + 0.5 * px_m);
            let (x, y) = ((p.x / g.cell).round() as usize, (p.y / g.cell).round() as usize);
            let i = y.min(g.ny - 1) * g.nx + x.min(g.nx - 1);
            let z = g.at(p);
            let (_, grad) = g.slope(i);
            let shade = (0.82 - 3.0 * grad.dot(light)).clamp(0.45, 1.15);
            let t = ((z - lo) / (hi - lo).max(0.5)).clamp(0.0, 1.0);
            let mut c = lerp3([150.0, 178.0, 104.0], [186.0, 160.0, 112.0], t);
            if g.kind[i] == 1 {
                c = [150.0, 148.0, 140.0];
            } else if g.kind[i] == 2 {
                c = [176.0, 164.0, 146.0];
            }
            c = c.map(|v| v * shade);
            // a contour every metre
            let near = [Vec2::X, Vec2::Y].iter().any(|d| (g.at(p + *d * px_m)).floor() != z.floor());
            if near && g.kind[i] != 1 {
                c = c.map(|v| v * 0.72);
            }
            if g.water[i] > z {
                let dep = (g.water[i] - z).clamp(0.0, 2.0) / 2.0;
                c = lerp3([120.0, 170.0, 214.0], [52.0, 104.0, 160.0], dep);
            }
            // the bridges' decks over all
            for d in &g.decks {
                let (ab, ap) = (d.b - d.a, p - d.a);
                let t = (ap.dot(ab) / ab.length_squared().max(1e-6)).clamp(0.0, 1.0);
                let off = (ap - ab * t).length();
                if off <= d.half + 1.0 {
                    c = if off <= d.half - 0.5 { [96.0, 92.0, 86.0] } else { [40.0, 38.0, 36.0] };
                }
            }
            rgb.extend(c.map(|v| v.clamp(0.0, 255.0) as u8));
        }
    }
    (w, h, rgb)
}

fn lerp3(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}

/// An RGB picture as a PNG file's bytes (stored, not compressed: the atlas's pictures are small).
pub fn png(w: u32, h: u32, rgb: &[u8]) -> Vec<u8> {
    let mut raw = Vec::with_capacity((h * (w * 3 + 1)) as usize);
    for row in rgb.chunks((w * 3) as usize) {
        raw.push(0);
        raw.extend_from_slice(row);
    }
    let mut z = vec![0x78, 0x01];
    let mut rest: &[u8] = &raw;
    loop {
        let take = rest.len().min(65_535);
        let last = take == rest.len();
        z.push(u8::from(last));
        z.extend_from_slice(&(take as u16).to_le_bytes());
        z.extend_from_slice(&(!(take as u16)).to_le_bytes());
        z.extend_from_slice(&rest[..take]);
        rest = &rest[take..];
        if last {
            break;
        }
    }
    z.extend_from_slice(&adler32(&raw).to_be_bytes());
    let mut out = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
    let mut ihdr = Vec::new();
    ihdr.extend_from_slice(&w.to_be_bytes());
    ihdr.extend_from_slice(&h.to_be_bytes());
    ihdr.extend_from_slice(&[8, 2, 0, 0, 0]);
    for (tag, data) in [(b"IHDR", &ihdr[..]), (b"IDAT", &z[..]), (b"IEND", &[][..])] {
        out.extend_from_slice(&(data.len() as u32).to_be_bytes());
        let mut chunk = tag.to_vec();
        chunk.extend_from_slice(data);
        out.extend_from_slice(&chunk);
        out.extend_from_slice(&crc32(&chunk).to_be_bytes());
    }
    out
}

fn adler32(d: &[u8]) -> u32 {
    let (mut a, mut b) = (1u32, 0u32);
    for &x in d {
        a = (a + u32::from(x)) % 65_521;
        b = (b + a) % 65_521;
    }
    (b << 16) | a
}

fn crc32(d: &[u8]) -> u32 {
    let mut c = 0xFFFF_FFFFu32;
    for &x in d {
        c ^= u32::from(x);
        for _ in 0..8 {
            c = if c & 1 != 0 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 };
        }
    }
    !c
}

/// Bytes as base64, for a picture inside the atlas's page.
pub fn base64(d: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut s = String::with_capacity(d.len().div_ceil(3) * 4);
    for ch in d.chunks(3) {
        let n = (u32::from(ch[0]) << 16) | (u32::from(*ch.get(1).unwrap_or(&0)) << 8) | u32::from(*ch.get(2).unwrap_or(&0));
        for k in 0..4 {
            if k <= ch.len() {
                s.push(T[((n >> (18 - 6 * k)) & 63) as usize] as char);
            } else {
                s.push('=');
            }
        }
    }
    s
}

// ---------------------------------------------------------------------------------------------------------------
// Noise and the draw

fn smoothstep(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Value noise in [-1, 1] on a unit lattice, smoothly interpolated.
fn value_noise(p: Vec2, salt: u64) -> f32 {
    let (x0, y0) = (p.x.floor(), p.y.floor());
    let (tx, ty) = (smoothstep(p.x - x0), smoothstep(p.y - y0));
    let h = |x: f32, y: f32| {
        let mut z = (x as i64 as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ (y as i64 as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F) ^ salt;
        z = (z ^ (z >> 31)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z ^= z >> 29;
        (z >> 40) as f32 / (1u64 << 23) as f32 - 1.0
    };
    let a = h(x0, y0) + (h(x0 + 1.0, y0) - h(x0, y0)) * tx;
    let b = h(x0, y0 + 1.0) + (h(x0 + 1.0, y0 + 1.0) - h(x0, y0 + 1.0)) * tx;
    a + (b - a) * ty
}

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn range(&mut self, r: [f32; 2]) -> f32 {
        r[0] + (r[1] - r[0]) * ((self.next() >> 40) as f32 / (1u64 << 24) as f32)
    }
}

#[cfg(test)]
mod tests {
    use super::super::scheme::{SchemeCfg, generate as scheme};
    use super::*;

    fn cfg() -> SchemeCfg {
        toml::from_str(include_str!("../../config/biomes/campagna.toml")).expect("the countryside's file reads")
    }

    #[test]
    fn the_ground_of_thirty_schemes_passes_every_measure_of_r3_and_r4() {
        let c = cfg();
        for seed in 1..=30 {
            if let Err((_, _, card)) = stage_pair(&c, seed) {
                panic!("seed {seed}: {:?}", card.iter().filter(|k| !k.ok).collect::<Vec<_>>());
            }
        }
    }

    #[test]
    fn a_bridge_stands_over_the_water_and_a_ford_keeps_the_road_half_a_metre_under_it() {
        let c = cfg();
        let (mut decks, mut fords) = (0, 0);
        for seed in 1..=40 {
            let (_, g) = stage_pair(&c, seed).expect("the stage passes");
            for d in &g.decks {
                assert!(d.z - d.water >= c.relief.deck_clear_m - 0.05, "seed {seed}: a deck {:.2} m over the water", d.z - d.water);
                decks += 1;
            }
            for f in &g.fords {
                assert!((f.water - f.road - c.relief.ford_depth_m).abs() < 0.05, "seed {seed}: a ford {:.2} m deep", f.water - f.road);
                fords += 1;
            }
        }
        assert!(decks > 0 && fords > 0, "bridges {decks}, fords {fords}");
    }

    #[test]
    fn ground_stepped_along_the_maps_axes_fails_the_curves_measure() {
        let c = cfg();
        let (s, mut g) = stage_pair(&c, 1).expect("the stage passes");
        // terraces with straight edges along x: what R0.3 forbids in natural ground
        for i in 0..g.z.len() {
            g.z[i] = ((i / g.nx) as f32 / 12.0).floor() * 0.8 + (i / g.nx) as f32 * 0.002;
        }
        let card = measure(&c.relief, &s, &g);
        assert!(!card.iter().find(|k| k.name == "natura curva").unwrap().ok);
    }

    #[test]
    #[ignore = "a survey, run by hand"]
    fn which_ground_measures_fail() {
        let c = cfg();
        for seed in 1..=100 {
            let s = scheme(&c, seed).expect("the scheme passes");
            let Err((g, _)) = generate(&c.relief, &s) else { continue };
            for k in measure(&c.relief, &s, &g).iter().filter(|k| !k.ok) {
                println!("seed {seed} {:?} {} | {}", s.water.as_ref().map(|w| w.kind), k.name, k.value);
                if k.name == "pendenza lungo le vie" {
                    for (ri, ro) in s.routes.iter().enumerate() {
                        let mut sp = 0.0;
                        while sp + 6.0 <= ro.len() {
                            let gr = (g.at(ro.at(sp + 6.0)) - g.at(ro.at(sp))).abs() / 6.0;
                            if gr > 0.105 {
                                let p = ro.at(sp + 3.0);
                                let i = (p.y.round() as usize) * g.nx + p.x.round() as usize;
                                println!("   via {ri} {:?} a {sp:.0} m su {:.0}: {:.1}% tipo {} ponti {:?}", ro.kind, ro.len(), gr * 100.0, g.kind[i], g.spans);
                            }
                            sp += 2.0;
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn a_png_has_its_signature_and_its_size() {
        let b = png(3, 2, &[0; 18]);
        assert_eq!(&b[..8], &[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]);
        assert_eq!(u32::from_be_bytes([b[16], b[17], b[18], b[19]]), 3);
        assert_eq!(base64(b"Man"), "TWFu");
        assert_eq!(base64(b"Ma"), "TWE=");
    }
}
#[cfg(test)]
mod survey_pairs {
    #[test]
    #[ignore = "a survey, run by hand"]
    fn survey_pairs() {
        let c: super::super::scheme::SchemeCfg = toml::from_str(include_str!("../../config/biomes/campagna.toml")).unwrap();
        for seed in 1..=300 {
            if let Ok((s, g)) = super::stage_pair(&c, seed) {
                let bridges = s.water.as_ref().map_or(0, |w| w.crossings.iter().filter(|x| x.3 == super::Crossing::Ponte).count());
                if bridges > g.decks.len() {
                    println!("seed {seed}: {bridges} bridges under {} decks", g.decks.len());
                }
                if let Some(w) = &s.water {
                    println!("seed {seed}: {} {:.0} m, lakes {}, island {}", w.kind.name(), w.width, w.lakes.len(), w.branch.is_some());
                }
            }
        }
    }
}
