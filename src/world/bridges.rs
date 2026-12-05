//! The bridges over the river: rule B8 reopened by the director (2026-12-05), in its second version,
//! `design/bridge-rules.md` (P1-P5). "Qualche ponte sui fiumi principali, accanto ai guadi. I ponti si possono
//! distruggere."
//!
//! A bridge stands on the river `bridge_ford_min`..`bridge_ford_max` metres from one of its fords, so a blown bridge
//! leaves a way across. It is one of three kinds, picked by its span (the water and 1 m of bearing on each bank, P1):
//! - wood up to `bridge_wood_len` (never for a main road, so never in the city), spans of `bridge_mod_wood` on trestles of five posts with crossed braces, planks
//!   across, an edge log each side, crib abutments;
//! - concrete up to `bridge_steel_len`, spans of `bridge_mod_conc` on two-column piers with a cap beam, asphalt with
//!   a yellow line, a dark joint at each pier, parapets;
//! - steel beyond, panels of `bridge_mod_steel` between two trusses `bridge_truss_h` high, sloped on their first and
//!   last panel, braced across the top; over `bridge_steel_max` two trusses on a masonry pier in the river.
//!
//! The module is never stretched (P2): the bridge is `ceil(span / module)` modules and the rest rests on the banks.
//! Its axis is one of four directions, 0, 45, 90 or 135 degrees, and the river passes under it square within
//! `bridge_angle` (P4); its carriageway is the road's (P3, the class "strada"), with `bridge_edge` each side. Its deck
//! stands `bridge_clear_*` over the water and at least at the higher bank, at most `bridge_high` over the lower (P5).
//! A straight approach of a module at least runs on from each end along the axis, ramped at the roads' grade, and a
//! road joins it back to the chain on each bank: the main road fords the river, this road bridges it.
//!
//! Each module over the water is a structure of its own ("ponte"), so a broken module falls alone (P6); the parts on
//! the banks are the abutments ("spalla"). Every hull crosses every bridge (P8); the kinds stand hits differently, their
//! materials `bridge_tough_*` times their own integrity, and the wooden bridge's wood burns as any wood does
//! (src/systems/fire.rs): the fire goes plank to plank from span to span, and a span burnt through falls. A span down
//! (`bridge_down`) leaves its rubble in the river `bridge_rubble` under the water: a ford of wreckage ([`rubble_ford`]).
//! The carriageway is the road's class's (P3, `road_class` of the layout). Faction wear (P7) comes with the factions'
//! phase.

use super::{
    fine::fm,
    hydro::Crossing,
    plot::Plot,
    relief::Line,
    roads,
};

/// A bridge's kind (P1).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Spans on wooden trestles.
    Wood,
    /// Concrete spans on piers.
    Conc,
    /// A steel truss.
    Steel,
}

/// A bridge: its two ends on the banks, its deck's height and width, its kind and modules.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bridge {
    /// One end of its deck, map metres.
    pub a: [f32; 2],
    /// The other end.
    pub b: [f32; 2],
    /// The top of its deck, metres.
    pub deck_m: f32,
    /// Half the deck's width, edges included, metres.
    pub half_w: f32,
    /// Half the carriageway between the edges, metres.
    pub half_road: f32,
    /// Its kind.
    pub kind: Kind,
    /// Its modules.
    pub modules: u32,
    /// The module, metres.
    pub module_m: f32,
    /// The span it covers, the water and a metre each side, metres.
    pub span_m: f32,
    /// Its axis, degrees: 0, 45, 90 or 135.
    pub axis_deg: u32,
    /// The class of the road it carries (P3): 0 a track, 1 a road, 2 a main road.
    pub class: u32,
}

impl Bridge {
    /// The length of its deck, metres: its modules end to end.
    #[must_use]
    pub fn len_m(&self) -> f32 {
        self.modules as f32 * self.module_m
    }

    /// Its middle, map metres.
    #[must_use]
    pub fn mid(&self) -> [f32; 2] {
        [(self.a[0] + self.b[0]) / 2.0, (self.a[1] + self.b[1]) / 2.0]
    }
}

/// A place a bridge may stand: the middle of the water under it, the axis (unit), the water's half width, the banks'
/// heights, the water's surface, the kind, and how good a place it is (lower is better).
struct Spot {
    c: [f32; 2],
    v: [f32; 2],
    half_wet: f32,
    ha: f32,
    hb: f32,
    level: f32,
    kind: Kind,
    class: u32,
    score: f32,
}

/// The numbers of one kind for a road of class `class` (P3: 0 a track, 1 a road, 2 a main road): module, carriageway,
/// deck over the water.
fn kit(p: &Plot, k: Kind, class: u32) -> (f32, f32, f32) {
    let c = &p.cfg;
    match k {
        Kind::Wood => (c.bridge_mod_wood as f32, if class == 0 { c.bridge_w_track_wood } else { c.bridge_w_wood } as f32, c.bridge_clear_wood as f32),
        Kind::Conc => (c.bridge_mod_conc as f32, if class >= 2 { c.bridge_w_main_conc } else { c.bridge_w_conc } as f32, c.bridge_clear_conc as f32),
        Kind::Steel => (c.bridge_mod_steel as f32, if class >= 2 { c.bridge_w_main_steel } else { c.bridge_w_steel } as f32, c.bridge_clear_steel as f32),
    }
}

/// The kind for a span (P1) and a road of class `class`: a main road never crosses on wood (P3, and P7's city: the
/// city's roads are main roads), a track over a span past wood takes a road's bridge.
#[must_use]
pub fn kind_for(span: f32, class: u32, wood_len: f32, steel_len: f32) -> Kind {
    if span <= wood_len && class < 2 {
        Kind::Wood
    } else if span <= steel_len {
        Kind::Conc
    } else {
        Kind::Steel
    }
}

/// How many times their own integrity a bridge's materials stand (P8), by kind.
fn tough(p: &Plot, k: Kind) -> f32 {
    let t = match k {
        Kind::Wood => p.cfg.bridge_tough_wood,
        Kind::Conc => p.cfg.bridge_tough_conc,
        Kind::Steel => p.cfg.bridge_tough_steel,
    };
    t as f32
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

fn dist(a: [f32; 2], b: [f32; 2]) -> f32 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

/// Water over the cell at `q` (with 0.3 m of bank), and the ground's height there; None off the map.
fn wet_at(p: &Plot, q: [f32; 2]) -> Option<(bool, f32)> {
    let (x, z) = (q[0].floor() as i32, q[1].floor() as i32);
    if x < 2 || z < 2 || x >= p.n - 2 || z >= p.n - 2 {
        return None;
    }
    let i = p.idx(x, z);
    Some((p.land.wt[i] >= 0.0 && p.land.hf[i] < p.land.wt[i] + 0.3, p.land.hf[i]))
}

/// The axis snapped to the nearest of the four directions (P4): the unit vector and its degrees (0..180).
fn snap(v: [f32; 2]) -> ([f32; 2], u32) {
    let step = std::f32::consts::FRAC_PI_4;
    let a = (v[1].atan2(v[0]) / step).round() * step;
    let deg = ((a.to_degrees().round() as i32).rem_euclid(180)) as u32;
    ([a.cos(), a.sin()], deg)
}

/// Builds the map's bridges into the plan (before the layout's buildings, which keep off them), lays each one's road
/// back to the chain and records each as a crossing on the land. Returns them and the cells of the roads laid back to
/// the chain, each from its bridgehead (the map's checks read them, src/world/checks.rs).
pub fn build(p: &mut Plot) -> (Vec<Bridge>, Vec<Vec<[i32; 2]>>) {
    let max = p.cfg.bridges_max as usize;
    if max == 0 || p.land.river.is_empty() {
        return (Vec::new(), Vec::new());
    }
    let river = p.land.river.clone();
    let pts = river_points(p, &river);
    let n = p.n;
    let (fmin, fmax) = (p.cfg.bridge_ford_min as f32, p.cfg.bridge_ford_max as f32);
    let tol = (p.cfg.bridge_angle as f32).to_radians();
    let high = p.cfg.bridge_high as f32;
    let (wood_len, steel_len, steel_max) = (p.cfg.bridge_wood_len as f32, p.cfg.bridge_steel_len as f32, p.cfg.bridge_steel_max as f32);
    let ramp = p.cfg.ramp_run.max(1.0) as f32;
    let class = p.land.spec.layout.as_ref().map_or(1, |l| l.road_class);
    // where a road runs in the river's water: the road's own fords; the river's fords
    let mut fords: Vec<[f32; 2]> = p.land.crossings.iter().filter(|c| c.stream.is_none() && !c.bridge).map(|c| c.at).collect();
    let mut road_wet: Vec<[f32; 2]> = Vec::new();
    for z in (0..n).step_by(2) {
        for x in (0..n).step_by(2) {
            let i = p.idx(x, z);
            let q = [x as f32 + 0.5, z as f32 + 0.5];
            if p.road[i] != 0 && p.land.wt[i] >= 0.0 && p.land.hf[i] < p.land.wt[i] && pts.iter().any(|r| dist(*r, q) < 30.0) {
                road_wet.push(q);
            }
        }
    }
    if fords.is_empty() {
        fords.clone_from(&road_wet);
    }
    let mut out: Vec<Bridge> = Vec::new();
    let mut ways = Vec::new();
    while out.len() < max {
        let mut best: Option<Spot> = None;
        for k in 3..pts.len().saturating_sub(3) {
            let c0 = pts[k];
            let nf = fords.iter().map(|f| dist(*f, c0)).fold(f32::INFINITY, f32::min);
            if !(fmin..=fmax).contains(&nf) || road_wet.iter().any(|r| dist(*r, c0) < fmin) || out.iter().any(|b| dist(b.mid(), c0) < 2.0 * fmin) {
                continue;
            }
            let u = [pts[k + 3][0] - pts[k - 3][0], pts[k + 3][1] - pts[k - 3][1]];
            let l = u[0].hypot(u[1]).max(1e-3);
            let normal = [-u[1] / l, u[0] / l];
            // the river's line drawn on the map is not always its water: the nearest water across it, within 8 m
            let Some(c0) = (0..=32).map(|i| if i % 2 == 0 { i as f32 * 0.25 } else { -(i as f32 + 1.0) * 0.25 }).map(|o| [c0[0] + normal[0] * o, c0[1] + normal[1] * o]).find(|q| wet_at(p, *q).is_some_and(|(w, _)| w)) else {
                continue;
            };
            let (v, _) = snap(normal);
            // the river square under the axis, within the tolerance
            if (normal[0] * v[0] + normal[1] * v[1]).abs().acos() > tol {
                continue;
            }
            // the banks: the first dry cell each way along the axis
            let bank = |s: f32| -> Option<(f32, f32)> {
                let mut d = 0.5;
                while d < 2.0 * steel_max {
                    match wet_at(p, [c0[0] + v[0] * d * s, c0[1] + v[1] * d * s])? {
                        (false, h) => return Some((d, h)),
                        _ => d += 0.5,
                    }
                }
                None
            };
            let (Some((da, ha)), Some((db, hb))) = (bank(-1.0), bank(1.0)) else { continue };
            let span = da + db + 2.0;
            if span > 2.0 * steel_max {
                continue;
            }
            let kind = kind_for(span, class, wood_len, steel_len);
            let (m, w, clear) = kit(p, kind, class);
            let c = [c0[0] + v[0] * (db - da) / 2.0, c0[1] + v[1] * (db - da) / 2.0];
            let level = p.land.wt[p.idx(c0[0] as i32, c0[1] as i32)];
            let deck = (level + clear).max(ha.max(hb));
            if deck - ha.min(hb) > high {
                continue;
            }
            // the deck, its approaches and its road clear of the map's edge, the sites and dry under the approaches
            let half = (span / m).ceil() * m / 2.0;
            let reach = half + m.max((deck - ha.min(hb)) * ramp) + 4.0;
            let edge = 6.0 + w;
            if c[0] < 2.0 * edge || c[1] < 2.0 * edge || c[0] > n as f32 - 2.0 * edge || c[1] > n as f32 - 2.0 * edge {
                continue;
            }
            let ends = [[c[0] - v[0] * reach, c[1] - v[1] * reach], [c[0] + v[0] * reach, c[1] + v[1] * reach]];
            if ends.iter().any(|e| e[0] < edge || e[1] < edge || e[0] > n as f32 - edge || e[1] > n as f32 - edge) {
                continue;
            }
            if p.sites.iter().any(|s| ends.iter().chain([&c]).any(|e| dist([s.x as f32, s.z as f32], *e) < s.pad_r() as f32 + 8.0)) {
                continue;
            }
            let dry_run = |s: f32| (0..=((reach - half) * 2.0) as i32).all(|k| wet_at(p, [c[0] + v[0] * s * (half + k as f32 * 0.5), c[1] + v[1] * s * (half + k as f32 * 0.5)]).is_some_and(|(w, _)| !w));
            if !dry_run(-1.0) || !dry_run(1.0) {
                continue;
            }
            // the deck clear of the roads laid, and its ramps where they would lift or cut a road by more than a metre
            let u = [-v[1], v[0]];
            let clear = (0..=(reach * 4.0) as i32).all(|a| {
                let sv = -reach + a as f32 * 0.5;
                (0..=((w / 2.0 + 2.0) * 4.0) as i32).all(|b| {
                    let t = -(w / 2.0 + 2.0) + b as f32 * 0.5;
                    let (x, z) = ((c[0] + v[0] * sv + u[0] * t).floor() as i32, (c[1] + v[1] * sv + u[1] * t).floor() as i32);
                    if !p.in_map(x, z) || p.road[p.idx(x, z)] == 0 {
                        return true;
                    }
                    let (target, h) = (deck - (sv.abs() - half).max(0.0) / ramp, p.land.hf[p.idx(x, z)]);
                    sv.abs() > half + 1.0 && (target - h).abs() <= 1.0
                })
            });
            if !clear {
                continue;
            }
            let score = (nf - (fmin + fmax) / 2.0).abs() * 0.5 + span * 0.3;
            if best.as_ref().is_none_or(|b| score < b.score) {
                best = Some(Spot { c, v, half_wet: (da + db) / 2.0, ha, hb, level, kind, class, score });
            }
        }
        let Some(s) = best else { break };
        let (b, w) = raise(p, &s);
        out.push(b);
        ways.extend(w);
    }
    for b in &out {
        p.land.crossings.push(Crossing { at: b.mid(), depth_m: 0.0, stream: None, bridge: true });
    }
    (out, ways)
}

/// What one fine column of a bridge holds: the spans of material up from the ground, by the kind's kit.
struct Col {
    /// Along the deck from its first end, metres.
    u: f32,
    /// Across from the axis, metres.
    t: f32,
    /// Over a bank (an abutment) rather than the water.
    land: bool,
    /// The ground under it.
    ground: f32,
}

/// The kit's pieces, local coordinates: drawn once, laid at any of the four directions (P4: no piece under 0.5 m).
struct Kit {
    kind: Kind,
    deck: f32,
    len: f32,
    m: f32,
    n: u32,
    half_road: f32,
    hw: f32,
    edge: f32,
    truss: f32,
    pier: Option<f32>,
    /// Half the thinnest piece, metres: a quarter metre square to the grid, more at 45 degrees, so no piece breaks into
    /// voxels touching only at their corners (P4).
    thin: f32,
}

impl Kit {
    /// The distance to the nearest joint between two modules (infinite past the ends).
    fn joint(&self, u: f32) -> f32 {
        let k = (u / self.m).round();
        if k >= 1.0 && k <= (self.n - 1) as f32 { (u - k * self.m).abs() } else { f32::INFINITY }
    }

    /// The material at height `y` in the column, if any.
    fn at(&self, c: &Col, y: f32) -> Option<u8> {
        let (d, u, t) = (self.deck, c.u, c.t.abs());
        let rim = t >= self.hw - self.edge;
        let j = self.joint(u);
        let low = c.ground - 1.0;
        match self.kind {
            Kind::Wood => {
                if (d - 0.25..d).contains(&y) {
                    return Some(if rim || (u * 2.0).floor() as i32 % 2 == 0 { fm::WOOD } else { fm::BEAM });
                }
                if rim && (d..d + 0.5).contains(&y) {
                    return Some(fm::WOOD);
                }
                if c.land {
                    // the crib abutment: logs laid in courses
                    return (low..d - 0.25).contains(&y).then_some(if (y * 2.0).floor() as i32 % 2 == 0 { fm::WOOD } else { fm::BEAM });
                }
                if (d - 0.75..d - 0.25).contains(&y) && (c.t + self.hw).rem_euclid(1.5) < 2.0 * self.thin {
                    return Some(fm::BEAM);
                }
                if j < self.thin && t <= self.half_road && y < d - 0.75 && y >= low {
                    // a trestle: five posts and their crossed braces
                    let w = self.half_road - 0.25;
                    if (0..5).any(|i| (c.t - (-w + i as f32 * w / 2.0)).abs() < self.thin) {
                        return Some(fm::BEAM);
                    }
                    let r = (c.t + self.half_road) / (2.0 * self.half_road);
                    let h = d - 0.75 - c.ground;
                    let (y1, y2) = (c.ground + r * h, c.ground + (1.0 - r) * h);
                    if (y - y1).abs() < 1.4 * self.thin || (y - y2).abs() < 1.4 * self.thin {
                        return Some(fm::WOOD);
                    }
                }
                None
            }
            Kind::Conc => {
                if rim && (d - 0.75..d + 1.0).contains(&y) {
                    return Some(fm::CONC);
                }
                if (d - 0.25..d).contains(&y) {
                    if j < self.thin {
                        return Some(fm::STEEL);
                    }
                    return Some(if t < self.thin && u.rem_euclid(6.0) < 3.0 { fm::STRIPE } else { fm::ASPH });
                }
                if (d - 0.75..d - 0.25).contains(&y) {
                    return Some(fm::CONC);
                }
                if c.land {
                    return (low..d - 0.75).contains(&y).then_some(fm::CONC);
                }
                let col = (t - self.half_road / 2.0).abs() < 0.5;
                if col && (d - 1.5..d - 0.75).contains(&y) {
                    return Some(fm::CONC);
                }
                if j < 0.5 {
                    if t <= self.half_road + 0.25 && (d - 2.0..d - 1.5).contains(&y) {
                        return Some(fm::CONC);
                    }
                    if col && (low..d - 2.0).contains(&y) {
                        return Some(fm::CONC);
                    }
                }
                None
            }
            Kind::Steel => {
                let h = self.truss;
                let top = if u < self.m {
                    h * u / self.m
                } else if u > self.len - self.m {
                    h * (self.len - u) / self.m
                } else {
                    h
                };
                let inner = u >= self.m && u <= self.len - self.m;
                if rim {
                    // a truss: its bottom chord, its top chord (sloped at the ends), verticals, diagonals
                    if (d - 0.75..d + 0.5).contains(&y) {
                        return Some(fm::STEEL);
                    }
                    let thick = if inner { 0.5 } else { 0.75 };
                    if top >= 1.0 && (d + top - thick..d + top).contains(&y) {
                        return Some(fm::STEEL);
                    }
                    if y >= d && y < d + top {
                        if j < self.thin {
                            return Some(fm::STEEL);
                        }
                        if inner {
                            let p = (u / self.m).floor();
                            let f = u / self.m - p;
                            let line = d + h * if p as i32 % 2 == 0 { f } else { 1.0 - f };
                            if (y - line).abs() < 1.8 * self.thin {
                                return Some(fm::STEEL);
                            }
                        }
                    }
                }
                if inner && (d + h - 0.5..d + h).contains(&y) {
                    // the bracing over the road: a cross beam at each joint, an X in each panel
                    if j < self.thin {
                        return Some(fm::STEEL);
                    }
                    let f = u / self.m - (u / self.m).floor();
                    let span = 2.0 * (self.hw - self.edge);
                    let (t1, t2) = (-span / 2.0 + f * span, span / 2.0 - f * span);
                    if (c.t - t1).abs() < 1.8 * self.thin || (c.t - t2).abs() < 1.8 * self.thin {
                        return Some(fm::STEEL);
                    }
                }
                if (d - 0.25..d).contains(&y) {
                    return Some(fm::ASPH);
                }
                if (d - 0.75..d - 0.25).contains(&y) {
                    return Some(fm::CONC);
                }
                if c.land {
                    return (low..d - 0.75).contains(&y).then_some(fm::CONC);
                }
                if self.pier.is_some_and(|pu| (u - pu).abs() < 1.0) && (low..d - 0.75).contains(&y) {
                    return Some(fm::BRICK);
                }
                None
            }
        }
    }
}

/// Raises one bridge at the spot: its modules and abutments, its approaches, its road back to the chain.
fn raise(p: &mut Plot, s: &Spot) -> (Bridge, Vec<Vec<[i32; 2]>>) {
    let (m, w, clear) = kit(p, s.kind, s.class);
    let edge = p.cfg.bridge_edge as f32;
    let (half_road, hw) = (w / 2.0, w / 2.0 + edge);
    let deck = ((s.level + clear).max(s.ha.max(s.hb)) * 4.0).ceil() / 4.0;
    let span = 2.0 * s.half_wet + 2.0;
    let nmod = (span / m).ceil() as u32;
    let len = nmod as f32 * m;
    let (sa, sb) = (-len / 2.0, len / 2.0);
    let v = s.v;
    let u = [-v[1], v[0]];
    let at = |sv: f32, t: f32| [s.c[0] + v[0] * sv + u[0] * t, s.c[1] + v[1] * sv + u[1] * t];
    let local = |x: f32, z: f32| {
        let (dx, dz) = (x - s.c[0], z - s.c[1]);
        (dx * v[0] + dz * v[1], dx * u[0] + dz * u[1])
    };
    let truss = if s.kind == Kind::Steel { p.cfg.bridge_truss_h as f32 } else { 1.0 };
    let pier = (s.kind == Kind::Steel && len > p.cfg.bridge_steel_max as f32).then_some((nmod / 2) as f32 * m);
    let thin = if snap(v).1.is_multiple_of(90) { 0.25 } else { 0.36 };
    let kit = Kit { kind: s.kind, deck, len, m, n: nmod, half_road, hw, edge, truss, pier, thin };
    // the box it stands in, and which part holds each column: an abutment on a bank, else its module
    let corners = [at(sa, -hw), at(sa, hw), at(sb, -hw), at(sb, hw)];
    let x0 = corners.iter().map(|q| q[0]).fold(f32::INFINITY, f32::min).floor() as i32 - 1;
    let z0 = corners.iter().map(|q| q[1]).fold(f32::INFINITY, f32::min).floor() as i32 - 1;
    let x1 = corners.iter().map(|q| q[0]).fold(f32::NEG_INFINITY, f32::max).ceil() as i32 + 1;
    let z1 = corners.iter().map(|q| q[1]).fold(f32::NEG_INFINITY, f32::max).ceil() as i32 + 1;
    let inside = |sv: f32, t: f32| sv >= sa - 0.75 && sv <= sb + 0.75 && t.abs() <= hw + 0.75;
    let bank_a = -s.half_wet;
    let bank_b = s.half_wet;
    let parts = nmod as usize + 2;
    let mut cols: Vec<Vec<usize>> = vec![Vec::new(); parts];
    let mut bed = deck;
    for z in z0..z1 {
        for x in x0..x1 {
            if !p.in_map(x, z) {
                continue;
            }
            let (sv, t) = local(x as f32 + 0.5, z as f32 + 0.5);
            if !inside(sv, t) {
                continue;
            }
            let i = p.idx(x, z);
            // a bank rising past the deck is cut down to the abutment's top
            let dry = p.land.wt[i] < 0.0 || p.land.hf[i] >= p.land.wt[i];
            if dry && p.land.hf[i] > deck - 0.75 {
                p.land.hf[i] = deck - 0.75;
            }
            bed = bed.min(p.land.hf[i]);
            let part = if sv < bank_a {
                0
            } else if sv > bank_b {
                1
            } else {
                2 + (((sv - sa) / m).floor().max(0.0) as usize).min(nmod as usize - 1)
            };
            cols[part].push(i);
        }
    }
    let g = bed.floor() as i32 - 1;
    let h = (deck + truss).ceil() as i32 + 2 - g;
    // each part in a box of its own, so a span's collapse zone holds that span alone; its materials as tough as its kind
    let k_tough = tough(p, s.kind);
    for (k, c) in cols.iter().enumerate() {
        if c.is_empty() {
            continue;
        }
        let xs = c.iter().map(|&i| i as i32 % p.n);
        let zs = c.iter().map(|&i| i as i32 / p.n);
        let (bx0, bx1) = (xs.clone().min().unwrap_or(x0), xs.max().unwrap_or(x0) + 1);
        let (bz0, bz1) = (zs.clone().min().unwrap_or(z0), zs.max().unwrap_or(z0) + 1);
        let id = p.new_struct(if k < 2 { "spalla" } else { "ponte" }, bx0, bz0, bx1 - bx0, bz1 - bz0, g, h, 1, Some(c));
        p.structs[id].tough = Some(k_tough);
    }
    let step = 1.0 / p.f as f32;
    let mut z = z0 as f32 + step / 2.0;
    while z < z1 as f32 {
        let mut x = x0 as f32 + step / 2.0;
        while x < x1 as f32 {
            let (sv, t) = local(x, z);
            if sv >= sa && sv <= sb && t.abs() <= hw && p.in_map(x.floor() as i32, z.floor() as i32) {
                let ground = p.land.hf[p.idx(x.floor() as i32, z.floor() as i32)];
                let col = Col { u: sv - sa, t, land: sv < bank_a || sv > bank_b, ground };
                let mut y = (ground - 1.0).min(deck - 2.5) + step / 2.0;
                while y < deck + truss + 0.5 {
                    if let Some(mat) = kit.at(&col, y) {
                        p.fput(f64::from(x), f64::from(y), f64::from(z), mat);
                    }
                    y += step;
                }
            }
            x += step;
        }
        z += step;
    }
    // the approaches: straight on along the axis, the roads already laid left as they are, a module at least, ramped down at the roads' grade (P4, P5)
    let ramp = p.cfg.ramp_run.max(1.0) as f32;
    let laid = p.road.clone();
    let mut ends = Vec::new();
    for (end, dir) in [(sa, -1.0f32), (sb, 1.0)] {
        let ground0 = if dir < 0.0 { s.ha } else { s.hb };
        let run = m.max((deck - ground0) * ramp) + 2.0;
        let mut d = 0.0;
        while d <= run {
            let mut k = -(half_road + 1.5);
            while k <= half_road + 1.5 {
                let q = at(end + dir * d, k);
                let (x, z) = (q[0].floor() as i32, q[1].floor() as i32);
                if p.in_map(x, z) {
                    let i = p.idx(x, z);
                    if p.sown[i] == 0 && laid[i] == 0 {
                        let target = deck - d / ramp;
                        let side = (k.abs() - half_road).max(0.0);
                        let dry = p.land.wt[i] < 0.0 || p.land.hf[i] >= p.land.wt[i];
                        if dry && p.land.hf[i] < target - side {
                            p.land.hf[i] = target - side;
                        } else if p.land.hf[i] > target + side {
                            // a cutting through a bank higher than the ramp, never under the river's level where the
                            // bank is dry: a cutting there would let the river in, deeper than any ford
                            let floor = if dry && p.land.wt[i] >= 0.0 { p.land.wt[i] + 0.05 } else { f32::NEG_INFINITY };
                            p.land.hf[i] = (target + side).max(floor).min(p.land.hf[i]);
                        }
                        if k.abs() <= half_road {
                            p.road[i] = 1;
                        }
                    }
                    p.keep[i] = true;
                }
                k += 0.5;
            }
            d += 0.5;
        }
        let q = at(end + dir * run, 0.0);
        ends.push(((q[0].floor() as i32), (q[1].floor() as i32), dir));
    }
    for z in z0..z1 {
        for x in x0..x1 {
            if p.in_map(x, z) {
                let i = p.idx(x, z);
                p.keep[i] = true;
            }
        }
    }
    // the road back to the chain on each bank
    let (c, v2) = (s.c, v);
    let mut ways = Vec::new();
    for (x, z, dir) in ends {
        let side = move |qx: i32, qz: i32| ((qx as f32 + 0.5 - c[0]) * v2[0] + (qz as f32 + 0.5 - c[1]) * v2[1]) * dir > len / 2.0 + 2.0;
        let sites = p.sites.clone();
        let cfg = p.cfg.clone();
        ways.extend(roads::branch(p.land, &mut p.road, &sites, &cfg, (x, z), side));
    }
    let (_, axis_deg) = snap(v);
    (Bridge { a: at(sa, 0.0), b: at(sb, 0.0), deck_m: deck, half_w: hw, half_road, kind: s.kind, modules: nmod, module_m: m, span_m: span, axis_deg, class: s.class }, ways)
}

/// P6: a fallen span's rubble in the river under its box `lo`..`hi` (voxels): in each column holding water, the bed
/// raised with `rubble` up to `depth_vox` under the surface, so the span's place becomes a ford of wreckage and never a
/// gap. Returns the voxels laid. The edits go through the world's change log.
pub fn rubble_ford(w: &mut super::brickmap::VoxelWorld, water: u8, rubble: u8, lo: [i32; 3], hi: [i32; 3], depth_vox: i32) -> usize {
    let mut laid = 0;
    for z in lo[2]..hi[2] {
        for x in lo[0]..hi[0] {
            let Some(top) = (lo[1].max(1)..hi[1]).rev().find(|&y| w.get(x, y, z).0 == water) else { continue };
            let mut bed = top;
            // down through the water and what a fallen pier left empty under it, to the bed
            while bed > 0 && matches!(w.get(x, bed, z).0, m if m == water || m == 0) {
                bed -= 1;
            }
            for y in bed + 1..=top - depth_vox {
                if w.set(x, y, z, rubble, 0).is_ok() {
                    laid += 1;
                }
            }
        }
    }
    laid
}

/// The bridges' spans while the fight goes on (P6): each span's built voxels when the map was made, and whether its
/// rubble already lies in the river.
#[derive(Clone, Debug, Default)]
pub struct Spans {
    /// The map they were counted on: its seed and generation time.
    pub map: (u32, u64),
    /// Each span's zone index, its voxels at the start, and whether it is down.
    pub spans: Vec<(usize, usize, bool)>,
}

impl Spans {
    /// Counts the spans of `map` afresh when it is a new map; then lays the rubble of each span left with less than
    /// `down` of its voxels (`depth_m` under the water). Returns how many spans came down this call.
    pub fn check(&mut self, map: &mut super::VoxelMap, down: f32, depth_m: f32) -> usize {
        let key = (map.seed, map.gen_ms.to_bits());
        let count = |m: &super::VoxelMap, z: &super::collapse::Zone| {
            let w = &m.world;
            let mut n = 0;
            for zz in z.lo[2]..z.hi[2] {
                for y in z.lo[1]..z.hi[1] {
                    for x in z.lo[0]..z.hi[0] {
                        n += usize::from(w.is_built(w.get(x, y, zz).0));
                    }
                }
            }
            n
        };
        if self.map != key {
            self.map = key;
            self.spans = map.zones.iter().enumerate().filter(|(_, z)| z.name == "ponte").map(|(i, z)| (i, count(map, z), false)).collect();
        }
        let (water, Some(rubble)) = (map.ids.water, map.materials.id_of("RUBC")) else { return 0 };
        let depth = (depth_m / map.voxel_m).round() as i32;
        let mut fell = 0;
        for k in 0..self.spans.len() {
            let (i, n0, done) = self.spans[k];
            if done || n0 == 0 {
                continue;
            }
            let z = map.zones[i].clone();
            if (count(map, &z) as f32) < down * n0 as f32 {
                rubble_ford(&mut map.world, water, rubble, z.lo, z.hi, depth);
                self.spans[k].2 = true;
                fell += 1;
            }
        }
        fell
    }
}
