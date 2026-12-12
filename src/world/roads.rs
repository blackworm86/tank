//! The road network (design/terrain-rules.md T4, terrain rules v3 phase 6): a graph of classed roads, laid into the
//! relief after the places (T6) and before the hollows fill.
//!
//! - **The graph.** The trunk runs first, from the start to the fortress (or the exit): the map's main road. Then each
//!   other place (outposts, camps), nearest the trunk first, gets a branch searched from its pad's edge to any road
//!   already laid: it ends on that road, a junction, so two places on the same side share the way toward the network.
//!   A branch keeps `road_near` metres off the roads laid (no parallel roads, they meet instead) and off every pad but
//!   its own. The start's pad has the trunk alone: one road leaves it, in one direction. A branch that finds no way is
//!   left out whole, no stub, and counted; a trunk that finds none is searched again unbounded (wading, any grade), the
//!   phase's failure counted for T11.
//! - **The classes** (Galin 2011): the trunk a main road, the branches secondary roads; on a wild map (its layout's
//!   `road_class` 0) every road is a track. Each class climbs at most its grade along its axis (`road_grade_main`,
//!   `road_grade_road`, `road_grade_track`).
//! - **The search** (Galin 2010): A* over nodes `road_node` metres apart in 16 directions, its state the node and the
//!   way in, so a turn costs its angle squared (`road_turn_k`) and none passes 50 degrees: a road bends, it never
//!   zigzags. The ground's grade (smoothed over 5 m) costs as the class's grade squared (`road_slope_k`) and, past it,
//!   the height the axis must cut or fill (`road_earth_k`); past `road_grade_hard` the cost is infinite.
//! - **The crossings** (T5, phase 7). Water is never waded off a crossing: a road crosses it straight along one of the
//!   four axes, the water square to it within 22.5 degrees (the shortest way over it through its middle within 20, a
//!   step of the scan to spare), the channel straight (the crossings 1, 5 and, where it runs on, 8 m past the road's
//!   edges as long, their middles on a line square to the axis within 20 degrees: a bend at the crossing leaves one side
//!   slantwise), the banks stable (`road_span_straight`
//!   metres of dry approach on each side, no steeper than `road_span_bank` end to end nor 2.5 times it over 2 m). By
//!   the road's class a crossing is a bridge or a ford: the main road always crosses on a bridge, and only where one
//!   fits (src/world/bridges.rs: [`bridge_fits`]); a secondary road on a bridge over water longer than
//!   `road_ford_span_max`, on a ford otherwise; a track always fords. A ford is laid low and wide: its bed
//!   `ford_depth` under the water, `road_ford_wide` metres past the carriageway each side, its ramps down along the
//!   axis at the class's grade, declared on its axis ([`Ford`], a crossing of the land). A bridge gives the river its
//!   bed back under its deck and lays its ramps again up to the deck ([`relay`]); a main road's crossing no bridge fits
//!   stays a ford, the phase's failure ([`Roads::unbridged`], T11). Where the carriageway's edge runs into the water off
//!   a crossing it is a little embankment over it. A crossing's straight run, a bridge's or a ford's, is its road's
//!   alone: no branch passes over it, beside it or over the road in the water (phase 7b), nor meets a road within
//!   `road_junction_water` metres of the water, unless no other junction is left (a place on the network rather than
//!   none).
//! - **No hairpins** (T4): a road whose way comes back within `road_double_gap` metres of itself for more than
//!   `road_double_len` is searched again, paying `road_double_k` a metre near where it doubled back, up to
//!   `road_double_tries` times; the way that doubles back least is laid.
//! - **The laying** (T4). First the profile along the axis: the terrain (smoothed over 7 m) between its upper and
//!   lower envelopes at the class's grade, the middle of the two (as much cut as fill), held at the pads' levels, the
//!   fords' beds and the junctions' heights; a pad gives up its edge where the next height held along the road lies too
//!   near for the grade, and the road ramps into it. A branch whose profile still overshoots its grade is searched
//!   again, its junction barred `RETRY_M` round, up to `RETRY` times (phase 7b). A branch runs into its place's pad to
//!   the yard before its house. Then the section: the carriageway `2 road_half_width + 1` metres wide at
//!   the profile's height, its shoulders blending into the ground over `road_feather_min`..`road_feather_max` metres
//!   (wider where the axis cuts or fills more): never column by column.

use std::{cmp::Ordering, collections::BinaryHeap};

use super::{
    hydro::Crossing,
    plot::{BuildCfg, Site, SiteKind},
    relief::Relief,
};

/// A road's class (P3 of design/bridge-rules.md): a track (pista).
pub const TRACK: u32 = 0;
/// A secondary road (strada).
pub const ROAD: u32 = 1;
/// The main road (strada principale, statale).
pub const MAIN: u32 = 2;

/// One road of the network: its axis, station by station 1 m apart (map metres), and its profile.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Line {
    /// The axis's stations, map metres, from its start (a place) to its end (a place or a junction).
    pub pts: Vec<[f32; 2]>,
    /// The profile: the carriageway's height at each station, metres.
    pub h: Vec<f32>,
    /// The heights the profile is held at (pads, fords, the junction), NaN where it is free.
    pub fixed: Vec<f32>,
    /// Its class ([`TRACK`], [`ROAD`], [`MAIN`]).
    pub class: u32,
    /// T4 (road revision): its carriageway's half width less half a cell, metres (`2 hw + 1` wide), by its class
    /// (`road_w_main`, `road_w_road`, `road_w_track`); 0 takes `road_half_width`.
    pub hw: f32,
    /// The steepest it climbs along its axis (its class's).
    pub grade: f32,
    /// The trunk.
    pub trunk: bool,
    /// Where it ends on another road: that road and its station.
    pub join: Option<(usize, usize)>,
    /// Its axis's runs over the water, first and last station: each a crossing, a bridge's or a ford's (T5).
    pub runs: Vec<(usize, usize)>,
}

impl Line {
    /// Its cells, station by station, each touching the next (8 neighbours).
    #[must_use]
    pub fn cells(&self) -> Vec<[i32; 2]> {
        let mut out: Vec<[i32; 2]> = Vec::with_capacity(self.pts.len());
        for p in &self.pts {
            let c = [p[0].floor() as i32, p[1].floor() as i32];
            if out.last() != Some(&c) {
                out.push(c);
            }
        }
        out
    }
}

/// A crossing of water (T5): the stations of its straight run on a line, the stations over the water, its axis.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Span {
    /// The line it is on.
    pub line: usize,
    /// The straight run's first and last stations (the approaches and the water).
    pub s0: usize,
    /// See `s0`.
    pub s1: usize,
    /// The first and last stations over the water.
    pub w0: usize,
    /// See `w0`.
    pub w1: usize,
    /// The axis, a unit vector along the line.
    pub dir: [f32; 2],
    /// Over the river's water (not a stream's, a canal's or a lake's).
    pub river: bool,
    /// A bridge carries it (T5, by the road's class): the main road always, a secondary road over water wider than
    /// `road_ford_span_max`; otherwise it is a ford.
    pub bridge: bool,
    /// The water's length along it, metres.
    pub water_m: f32,
    /// Rv4: one bridge over two channels close together (a river round an island): its banks are the line's first and
    /// last stations over the water, not the first dry ground, and it is a steel truss.
    pub long: bool,
}

/// A road's ford (T5): a run of a road's axis over the water, its bed `ford_depth` under the surface and
/// `road_ford_wide` metres wider than the carriageway each side, its ramps down along the axis at the class's grade.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Ford {
    /// The line it is on.
    pub line: usize,
    /// Its first and last stations over the water.
    pub w0: usize,
    /// See `w0`.
    pub w1: usize,
    /// Its axis over the water, from end to end, map metres.
    pub a: [f32; 2],
    /// See `a`.
    pub b: [f32; 2],
    /// Half its width across the axis, metres.
    pub half_w: f32,
    /// The water over its bed, metres.
    pub depth_m: f32,
}

/// What laying the network did (T11).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct NetStats {
    /// The trunk found no way within the rules and was laid unbounded (the phase failed).
    pub trunk_failed: u32,
    /// Branches laid.
    pub branches: u32,
    /// Branches that found no way, left out whole.
    pub branches_failed: u32,
    /// The main road's crossings no bridge fitted, left fords (T5: the phase failed).
    pub trunk_unbridged: u32,
}

/// The roads of a map.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Roads {
    /// 1 on a road cell (js `world.road`), per 1 m cell.
    pub mask: Vec<u8>,
    /// The trunk's cells, start to end (one path; none when no trunk was laid).
    pub paths: Vec<Vec<[i32; 2]>>,
    /// The trunk, start to exit (js `sites.roadMain`).
    pub main: Vec<[i32; 2]>,
    /// Road cells under water: the fords.
    pub ford_cells: u32,
    /// The branches' cells, each from its place to its junction.
    pub branches: Vec<Vec<[i32; 2]>>,
    /// Every road's axis and profile, the trunk first.
    pub lines: Vec<Line>,
    /// The crossings of water the search took.
    pub spans: Vec<Span>,
    /// M2 (stages of modules): the lines whose crossing is an old stone bridge ...
    pub stone_lines: Vec<usize>,
    /// ... a footbridge (men only) ...
    pub foot_lines: Vec<usize>,
    /// ... a bridge fallen long ago, its middle gone (no way over).
    pub fallen_lines: Vec<usize>,
    /// M2: the lines all of whose crossings are bridges, whatever the map's count (a stage of modules' roads: a road
    /// over the second river or a stream never ends in the water).
    pub always_lines: Vec<usize>,
    /// The fords (T5): the runs over the water no bridge carries.
    pub fords: Vec<Ford>,
    /// The beds the fords changed: each cell under water the carriageway laid, and its height before (a bridge's deck
    /// gives the river its bed back, [`relay`]).
    pub beds: Vec<(usize, f32)>,
    /// What laying them did.
    pub stats: NetStats,
}

/// The search's 16 directions, in node steps, counter-clockwise from +x; the even ones are the 8 axes and diagonals.
const DIRS: [(i32, i32); 16] = [
    (1, 0),
    (2, 1),
    (1, 1),
    (1, 2),
    (0, 1),
    (-1, 2),
    (-1, 1),
    (-2, 1),
    (-1, 0),
    (-2, -1),
    (-1, -1),
    (-1, -2),
    (0, -1),
    (1, -2),
    (1, -1),
    (2, -1),
];
/// The way in of a search's first node: none.
const NO_DIR: usize = 16;
/// A crossing's straight run along an axis: its first and last station and the crossing.
type Run = (usize, usize, usize);
/// The sharpest turn from one step to the next, degrees: two of the 16 directions at most.
const MAX_TURN_DEG: f32 = 50.0;
/// The stations past a crossing's straight run a side road keeps off too: a bridge's ramps climb there.
const APPROACH_ST: usize = 15;
/// How far past a crossing's straight run the road may stay on its axis and still be the crossing's head, stations (no
/// side road touches it, T5).
const AXIS_ST: usize = 25;
/// The profile is laid at this share of its class's grade: on the 1 m cells, off the axis's stations, it reads a little
/// steeper.
const PROFILE_K: f32 = 0.9;

/// T8 (phase 9): the share of its class's grade a road may spread between a pad and the next height it holds before
/// the pad gives up its edge (a little short of the class, for the metres the cells add).
const PAD_HOLD_K: f32 = 0.95;

/// T4 (road revision): a class's carriageway half width less half a cell, metres (`road_w_main`, `road_w_road`,
/// `road_w_track` are the whole widths).
fn class_half(b: &BuildCfg, class: u32) -> f32 {
    let w = match class {
        MAIN => b.road_w_main,
        ROAD => b.road_w_road,
        _ => b.road_w_track,
    } as f32;
    (w / 2.0 - 0.5).max(0.5)
}

/// A line's carriageway half width ([`Line::hw`], or `road_half_width` where it has none).
fn line_half(b: &BuildCfg, l: &Line) -> f32 {
    if l.hw > 0.0 { l.hw } else { b.road_half_width as f32 }
}

/// The angle between two of the 16 directions, degrees (0 from [`NO_DIR`]).
fn turn_deg(a: usize, b: usize) -> f32 {
    if a == NO_DIR {
        return 0.0;
    }
    let ang = |k: usize| (DIRS[k].1 as f32).atan2(DIRS[k].0 as f32);
    let d = (ang(a) - ang(b)).abs().rem_euclid(std::f32::consts::TAU);
    d.min(std::f32::consts::TAU - d).to_degrees()
}

/// The land as the search reads it: heights smoothed over 5 m, the raw heights, the water.
struct Grid {
    n: i32,
    st: f32,
    nn: i32,
    hs: Vec<f32>,
    hr: Vec<f32>,
    wet: Vec<bool>,
    riv: Vec<bool>,
}

impl Grid {
    /// From the cells' heights, their water and the river's water, nodes `st` metres apart.
    fn from_parts(n: usize, hr: Vec<f32>, wet: Vec<bool>, riv: Vec<bool>, st: f32) -> Self {
        let ni = n as i32;
        // a box blur 5 m wide, along x then along z
        let blur = |src: &[f32], along_x: bool| -> Vec<f32> {
            let mut out = vec![0.0; n * n];
            for a in 0..ni {
                for b in 0..ni {
                    let mut s = 0.0;
                    for d in -2..=2 {
                        let c = (b + d).clamp(0, ni - 1);
                        let i = if along_x { (c + ni * a) as usize } else { (a + ni * c) as usize };
                        s += src[i];
                    }
                    let i = if along_x { (b + ni * a) as usize } else { (a + ni * b) as usize };
                    out[i] = s / 5.0;
                }
            }
            out
        };
        let hs = blur(&blur(&hr, true), false);
        let nn = (n as f32 / st).floor() as i32;
        Self { n: ni, st, nn, hs, hr, wet, riv }
    }

    fn new(land: &Relief, st: f32) -> Self {
        let n = land.n;
        let wet: Vec<bool> = (0..n * n).map(|i| wet(land, i)).collect();
        let riv: Vec<bool> = (0..n * n).map(|i| wet[i] && land.wriv[i] != 0).collect();
        Self::from_parts(n, land.hf.clone(), wet, riv, st)
    }

    /// A node's centre, map metres.
    fn c(&self, u: usize) -> [f32; 2] {
        let (ix, iz) = (u as i32 % self.nn, u as i32 / self.nn);
        [(ix as f32 + 0.5) * self.st, (iz as f32 + 0.5) * self.st]
    }

    /// The node holding a point.
    fn node_of(&self, p: [f32; 2]) -> usize {
        let ix = ((p[0] / self.st).floor() as i32).clamp(0, self.nn - 1);
        let iz = ((p[1] / self.st).floor() as i32).clamp(0, self.nn - 1);
        (ix + self.nn * iz) as usize
    }

    /// The cell holding a point, None off the map.
    fn cell(&self, p: [f32; 2]) -> Option<usize> {
        let (x, z) = (p[0].floor() as i32, p[1].floor() as i32);
        (x >= 0 && z >= 0 && x < self.n && z < self.n).then(|| (x + self.n * z) as usize)
    }

    /// The smoothed height at a point.
    fn h(&self, p: [f32; 2]) -> f32 {
        self.cell(p).map_or(0.0, |i| self.hs[i])
    }

    /// The raw height at a point.
    fn hraw(&self, p: [f32; 2]) -> f32 {
        self.cell(p).map_or(0.0, |i| self.hr[i])
    }

    /// Water at a point (off the map counts as water: nothing crosses there).
    fn wet_at(&self, p: [f32; 2]) -> bool {
        self.cell(p).is_none_or(|i| self.wet[i])
    }

    /// A node the roads may use: its centre 2 cells off the map's edge.
    fn inside(&self, u: usize) -> bool {
        let c = self.c(u);
        c[0] >= 2.0 && c[1] >= 2.0 && c[0] < (self.n - 2) as f32 && c[1] < (self.n - 2) as f32
    }

    /// The metres of water along a segment, sampled every half metre.
    fn seg_wet(&self, a: [f32; 2], b: [f32; 2]) -> f32 {
        let l = (b[0] - a[0]).hypot(b[1] - a[1]);
        let k = (l * 2.0).ceil().max(1.0) as i32;
        (1..=k).filter(|&j| self.wet_at(lerp2(a, b, j as f32 / k as f32))).count() as f32 * l / k as f32
    }
}

fn lerp2(a: [f32; 2], b: [f32; 2], t: f32) -> [f32; 2] {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]
}

fn dist(a: [f32; 2], b: [f32; 2]) -> f32 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

/// A crossing the search may take (T5): from one node straight along an axis over the water to another.
#[derive(Clone, Copy, Debug)]
struct Portal {
    from: usize,
    to: usize,
    dir: usize,
    len: f32,
    cost: f32,
    river: bool,
    w: f32,
    /// The middle of the water on its axis.
    mid: [f32; 2],
    /// The dry banks' heights just past the water, before and after it.
    banks: [f32; 2],
}

/// The metres from each cell to the nearest water, by two chamfer passes.
fn water_dist(n: usize, wet: &[bool]) -> Vec<f32> {
    let mut dw: Vec<f32> = wet.iter().map(|w| if *w { 0.0 } else { f32::INFINITY }).collect();
    let r2 = std::f32::consts::SQRT_2;
    for z in 0..n {
        for x in 0..n {
            let i = x + n * z;
            let mut d = dw[i];
            if x > 0 {
                d = d.min(dw[i - 1] + 1.0);
            }
            if z > 0 {
                d = d.min(dw[i - n] + 1.0);
                if x > 0 {
                    d = d.min(dw[i - n - 1] + r2);
                }
                if x + 1 < n {
                    d = d.min(dw[i - n + 1] + r2);
                }
            }
            dw[i] = d;
        }
    }
    for z in (0..n).rev() {
        for x in (0..n).rev() {
            let i = x + n * z;
            let mut d = dw[i];
            if x + 1 < n {
                d = d.min(dw[i + 1] + 1.0);
            }
            if z + 1 < n {
                d = d.min(dw[i + n] + 1.0);
                if x + 1 < n {
                    d = d.min(dw[i + n + 1] + r2);
                }
                if x > 0 {
                    d = d.min(dw[i + n - 1] + r2);
                }
            }
            dw[i] = d;
        }
    }
    dw
}

/// A branch's end in its place's pad, metres from its middle: a camp's before its 5 m hut, the larger places' this far in
/// from the pad's edge, before their buildings.
const YARD_CAMP_M: f32 = 3.5;
const YARD_IN_M: f32 = 8.0;
/// Phase 8: a larger place's branch comes in at the middle of the pad's side, within this many metres of it, between
/// the buildings at its corners (an outpost's stand at the pad's corners, the one a road reached left out): one that
/// came in at a corner ended in an empty corner, 13 m from the nearest house.
const YARD_SIDE_M: f32 = 1.0;

/// T5: how much higher than a crossing's own water another water must stand to hold an unbridged ford's road over it.
const OTHER_WATER_M: f32 = 0.5;

/// T5: the stations either side of a crossing's water whose own water under the carriageway is the crossing's.
const CROSS_EDGE_ST: usize = 4;

/// T4: the searches of a branch whose profile overshoots its grade, and how far round its junction the next one keeps off.
const RETRY: usize = 3;
const RETRY_M: f32 = 20.0;

/// The steepest grade of a line's profile over 4 m of it.
fn steepest(l: &Line) -> f32 {
    let mut cum = vec![0.0f32; l.pts.len()];
    for j in 1..l.pts.len() {
        cum[j] = cum[j - 1] + dist(l.pts[j], l.pts[j - 1]);
    }
    let mut most = 0.0f32;
    let mut j = 0;
    for q in 0..l.pts.len() {
        while j < l.pts.len() && cum[j] - cum[q] < 4.0 {
            j += 1;
        }
        if j >= l.pts.len() {
            break;
        }
        most = most.max((l.h[j] - l.h[q]).abs() / (cum[j] - cum[q]));
    }
    most
}

/// The most a crossing may lie off square to its water (T5).
pub const SQUARE_DEG: f32 = 22.5;

/// How far `e` lies off square to the water, degrees: the angle to the direction of the shortest way over it of those
/// within 60 degrees either way, every 2.5 degrees (`len`: the water's length along a direction, None where it has no
/// end), read as the middle of the angles within 0.3 m of the shortest (the bottom of the curve is flat, and the water
/// is read every half metre); 90 if `e` has none.
pub fn skew(len: &dyn Fn([f32; 2]) -> Option<f32>, e: [f32; 2]) -> f32 {
    let rot = |deg: f32| {
        let (s, c) = deg.to_radians().sin_cos();
        [e[0] * c - e[1] * s, e[0] * s + e[1] * c]
    };
    let ls: Vec<(f32, f32)> = (-24..=24).filter_map(|k| {
        let deg = k as f32 * 2.5;
        len(rot(deg)).map(|l| (deg, l))
    }).collect();
    let Some(min) = ls.iter().map(|x| x.1).reduce(f32::min) else { return 90.0 };
    let near = ls.iter().filter(|x| x.1 <= min + 0.3).map(|x| x.0);
    let (lo, hi) = near.fold((f32::INFINITY, f32::NEG_INFINITY), |(a, b), d| (a.min(d), b.max(d)));
    ((lo + hi) / 2.0).abs()
}

/// The crossings a road may take (T5): straight, square within 22.5 degrees, the channel straight, the banks stable.
fn portals(g: &Grid, b: &BuildCfg, hw: f32) -> Vec<Portal> {
    let a = b.road_span_straight as f32;
    let span_max = 2.0 * b.bridge_steel_max as f32;
    let bank = b.road_span_bank as f32;
    let dw = water_dist(g.n as usize, &g.wet);
    // the water's length through `p` along `e` and the offset of its middle from `p`; None if `p` is dry or it
    // reaches past the map
    let cross = |p: [f32; 2], e: [f32; 2]| -> Option<(f32, f32)> {
        if !g.wet_at(p) {
            return None;
        }
        let run = |s: f32| -> Option<f32> {
            let mut t = 0.0;
            while t < 3.0 * span_max {
                t += 0.5;
                let q = [p[0] + e[0] * t * s, p[1] + e[1] * t * s];
                g.cell(q)?;
                if !g.wet_at(q) {
                    return Some(t);
                }
            }
            None
        };
        let (f, r) = (run(1.0)?, run(-1.0)?);
        Some((f + r, (f - r) / 2.0))
    };
    let mut out = Vec::new();
    for u in 0..(g.nn * g.nn) as usize {
        if !g.inside(u) {
            continue;
        }
        let c = g.c(u);
        let Some(ci) = g.cell(c) else { continue };
        if g.wet[ci] || dw[ci] < a - 1.0 || dw[ci] > a + 1.5 * g.st + 2.0 {
            continue;
        }
        'dirs: for k8 in 0..8 {
            let k = k8 * 2;
            let (dx, dz) = DIRS[k];
            let el = ((dx * dx + dz * dz) as f32).sqrt();
            let e = [dx as f32 / el, dz as f32 / el];
            let at = |t: f32| [c[0] + e[0] * t, c[1] + e[1] * t];
            // the dry approach, then the water within a node's step past `a`
            let mut t = 0.0;
            let mut t0 = None;
            while t < a + 1.5 * g.st + 0.5 {
                t += 0.5;
                if g.wet_at(at(t)) {
                    t0 = Some(t);
                    break;
                }
            }
            let Some(t0) = t0 else { continue };
            if t0 < a {
                continue;
            }
            let mut t1 = t0;
            while g.wet_at(at(t1)) {
                t1 += 0.5;
                if g.cell(at(t1)).is_none() || t1 - t0 > span_max {
                    continue 'dirs;
                }
            }
            let w = t1 - t0;
            // the far node, `a` past the water, the ground dry all the way
            let kn = ((t1 + a) / (el * g.st)).ceil() as i32;
            let (ix, iz) = (u as i32 % g.nn + dx * kn, u as i32 / g.nn + dz * kn);
            if ix < 0 || iz < 0 || ix >= g.nn || iz >= g.nn {
                continue;
            }
            let v = (ix + g.nn * iz) as usize;
            if !g.inside(v) {
                continue;
            }
            let tv = kn as f32 * el * g.st;
            let mut tt = t1;
            while tt <= tv {
                if g.wet_at(at(tt)) {
                    continue 'dirs;
                }
                tt += 0.5;
            }
            // square within `SQUARE_DEG`: the shortest way over the water through its middle (T5), with a step of the
            // scan to spare (the water beside the road may bend it a little)
            let m = at(t0 + w / 2.0 - 0.25);
            let Some((lw, _)) = cross(m, e) else { continue };
            if skew(&|e| cross(m, e).map(|x| x.0), e) > SQUARE_DEG - 2.5 {
                continue;
            }
            // straight: the crossings 1 and 5 m past the road's edges on each side as long, and the water's middle
            // there, and 8 m past them where the channel runs on as long (a canal's junction may lie there), on a line
            // square to the axis within `SQUARE_DEG` (a bend at the crossing leaves one side slantwise)
            let pe = [-e[1], e[0]];
            let mut mids: Vec<(f32, f32)> = Vec::with_capacity(6);
            for k in [-8.0f32, -5.0, -1.0, 1.0, 5.0, 8.0] {
                let o = (hw + k.abs()) * k.signum();
                match cross([m[0] + pe[0] * o, m[1] + pe[1] * o], e) {
                    Some((l, off)) if (l - lw).abs() <= 0.35 * lw + 2.0 => mids.push((o, off)),
                    _ if k.abs() > 6.0 => {}
                    _ => continue 'dirs,
                }
            }
            let nm = mids.len() as f32;
            let (mo, mt) = (mids.iter().map(|x| x.0).sum::<f32>() / nm, mids.iter().map(|x| x.1).sum::<f32>() / nm);
            let (sxy, sxx) = mids.iter().fold((0.0, 0.0), |(a, b), x| (a + (x.0 - mo) * (x.1 - mt), b + (x.0 - mo).powi(2)));
            let slope = sxy / sxx;
            if slope.abs() > (SQUARE_DEG - 2.5).to_radians().tan() || mids.iter().any(|x| (x.1 - mt - slope * (x.0 - mo)).abs() > 0.15 * lw + 1.0) {
                continue;
            }
            // stable banks: the approaches gentle (no steeper than `bank` end to end, nowhere more than 2.5 times it over
            // 2 m: a canal's towpath steps down to its wall), and dry to the road's edge and a metre past it
            for (s0, s1) in [(t0 - a, t0 - 1.5), (t1 + 1.0, t1 + a)] {
                if (g.hraw(at(s1)) - g.hraw(at(s0))).abs() / (s1 - s0) > bank {
                    continue 'dirs;
                }
                let mut s = s0;
                while s + 2.0 <= s1 + 0.01 {
                    if (g.hraw(at(s + 2.0)) - g.hraw(at(s))).abs() / 2.0 > 2.5 * bank {
                        continue 'dirs;
                    }
                    for side in [-1.0f32, 1.0] {
                        let q = at(s);
                        if g.wet_at([q[0] + pe[0] * side * (hw + 1.0), q[1] + pe[1] * side * (hw + 1.0)]) {
                            continue 'dirs;
                        }
                    }
                    s += 1.0;
                }
            }
            let mut river = false;
            let mut s = t0;
            while s < t1 {
                river |= g.cell(at(s)).is_some_and(|i| g.riv[i]);
                s += 0.5;
            }
            out.push(Portal { from: u, to: v, dir: k, len: tv, cost: tv + b.road_span_k as f32 * w, river, w, mid: m, banks: [g.hraw(at(t0 - 0.5)), g.hraw(at(t1 + 0.5))] });
        }
    }
    out
}

/// The deck of a bridge of a road of class `class` on the crossing, if one fits (src/world/bridges.rs: its kind by the
/// span (P1), its deck over the water and the higher bank, at most `bridge_high` over the lower (P5); its ends clear of
/// the map's edge and the places' pads). The span is the bridge's as it measures it, with a margin.
fn bridge_deck(land: &Relief, sites: &[Site], b: &BuildCfg, p: &Portal, class: u32) -> Option<f32> {
    let n = land.n as f32;
    let span = p.w + 4.0;
    let (m, w, clear) = if span <= b.bridge_wood_len as f32 && class < MAIN {
        (b.bridge_mod_wood, if class == TRACK { b.bridge_w_track_wood } else { b.bridge_w_wood }, b.bridge_clear_wood)
    } else if span <= b.bridge_steel_len as f32 {
        (b.bridge_mod_conc, if class >= MAIN { b.bridge_w_main_conc } else { b.bridge_w_conc }, b.bridge_clear_conc)
    } else {
        (b.bridge_mod_steel, if class >= MAIN { b.bridge_w_main_steel } else { b.bridge_w_steel }, b.bridge_clear_steel)
    };
    let (m, w, clear) = (m as f32, w as f32, clear as f32);
    let mi = (p.mid[0].floor().clamp(0.0, n - 1.0) + n * p.mid[1].floor().clamp(0.0, n - 1.0)) as usize;
    let deck = (land.wt[mi] + clear).max(p.banks[0].max(p.banks[1]));
    if span > 2.0 * b.bridge_steel_max as f32 || deck - p.banks[0].min(p.banks[1]) > b.bridge_high as f32 {
        return None;
    }
    let (dx, dz) = DIRS[p.dir];
    let el = ((dx * dx + dz * dz) as f32).sqrt();
    let v = [dx as f32 / el, dz as f32 / el];
    let half = (span / m).ceil() * m / 2.0;
    let edge = 8.0 + w;
    let ends = [p.mid, [p.mid[0] - v[0] * half, p.mid[1] - v[1] * half], [p.mid[0] + v[0] * half, p.mid[1] + v[1] * half]];
    let clear_of = ends.iter().all(|e| e[0] >= edge && e[1] >= edge && e[0] <= n - edge && e[1] <= n - edge)
        && !sites.iter().any(|s| ends.iter().any(|e| dist([s.x as f32, s.z as f32], *e) < s.pad_r() as f32 + 8.0));
    clear_of.then_some(deck)
}

/// One step of a found way: a node reached by a step of the search, or by a crossing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Step {
    Node(usize),
    Portal(usize),
}

/// What one search looks for and how it weighs the ground.
struct Ask<'a> {
    /// Nodes it never enters.
    blocked: &'a [bool],
    /// Nodes it ends on.
    goal: &'a [bool],
    /// Its estimate of the cost left from a node (never above the true cost, or nearly).
    heur: &'a dyn Fn(usize) -> f32,
    /// Fields of metres from each node to what a road keeps off, each with its reach and its cost a metre at its
    /// nearest: the roads laid, for a branch (no parallel roads); where the last ways came back alongside themselves.
    near: Vec<(&'a [f32], f32, f32)>,
    /// The class's grade.
    gmax: f32,
    /// The steepest ground it takes (infinite: any).
    hard: f32,
    /// It may wade (the trunk's search unbounded).
    wade: bool,
    /// The crossings it may take (none: all): the main road's, where its bridge fits.
    ports_ok: Option<&'a [bool]>,
    /// T4 (road revision): a main road's search, geometric: the 8 axes and diagonals only, and `road_turn_main` metres
    /// for every turn, so its way is a few long straights.
    main: bool,
}

#[derive(Clone, Copy, PartialEq)]
struct Open {
    f: f32,
    s: usize,
}

impl Eq for Open {}

impl Ord for Open {
    fn cmp(&self, o: &Self) -> Ordering {
        o.f.total_cmp(&self.f).then_with(|| o.s.cmp(&self.s))
    }
}

impl PartialOrd for Open {
    fn partial_cmp(&self, o: &Self) -> Option<Ordering> {
        Some(self.cmp(o))
    }
}

/// The road search (Galin 2010): A* over (node, way in), from any of `sources` to a goal node. Returns the steps,
/// the first a source.
fn search(g: &Grid, ports: &[Portal], by_from: &[Vec<usize>], sources: &[usize], ask: &Ask, b: &BuildCfg) -> Option<Vec<Step>> {
    let nodes = (g.nn * g.nn) as usize;
    let states = nodes * 17;
    let mut cost = vec![f32::INFINITY; states];
    let mut prev = vec![u32::MAX; states];
    let mut via = vec![u32::MAX; states];
    let mut closed = vec![false; states];
    let mut heap = BinaryHeap::new();
    for &s in sources {
        let id = s * 17 + NO_DIR;
        cost[id] = 0.0;
        heap.push(Open { f: (ask.heur)(s), s: id });
    }
    let turns: Vec<f32> = (0..17 * 16).map(|k| turn_deg(k / 16, k % 16)).collect();
    let (turn_k, slope_k, earth_k) = (b.road_turn_k as f32, b.road_slope_k as f32, b.road_earth_k as f32);
    let span_k = b.road_span_k as f32;
    let near_cost = |v: usize, l: f32| ask.near.iter().map(|&(f, r, k)| if r > 0.0 { k * l * (1.0 - f[v] / r).max(0.0) } else { 0.0 }).sum::<f32>();
    let turn_each = if ask.main { b.road_turn_main as f32 } else { 0.0 };
    // T4 (road revision): a main road keeps straight and the land gives way to it, in cuttings and on embankments: it
    // pays the ground's grade at this share of a lesser road's
    let slope_k = if ask.main { slope_k * b.road_slope_main_k as f32 } else { slope_k };
    let turn_cost = |tdeg: f32| turn_k * (tdeg / 45.0).powi(2) + if tdeg > 1.0 { turn_each } else { 0.0 };
    let mut found = None;
    let mut it = 0;
    while let Some(Open { s, .. }) = heap.pop() {
        it += 1;
        if it > states {
            break;
        }
        if closed[s] {
            continue;
        }
        closed[s] = true;
        let (u, d) = (s / 17, s % 17);
        if ask.goal[u] {
            found = Some(s);
            break;
        }
        let cu = g.c(u);
        let hu = g.h(cu);
        let base = cost[s];
        let mut moves: Vec<(usize, usize, f32, u32)> = Vec::with_capacity(20);
        for (k, &(dx, dz)) in DIRS.iter().enumerate() {
            let tdeg = turns[d * 16 + k];
            if tdeg > MAX_TURN_DEG || (ask.main && k % 2 == 1) {
                continue;
            }
            let (ix, iz) = (u as i32 % g.nn + dx, u as i32 / g.nn + dz);
            if ix < 0 || iz < 0 || ix >= g.nn || iz >= g.nn {
                continue;
            }
            let v = (ix + g.nn * iz) as usize;
            if !g.inside(v) || ask.blocked[v] {
                continue;
            }
            let cv = g.c(v);
            let l = dist(cu, cv);
            let wl = g.seg_wet(cu, cv);
            if wl > 0.0 && !ask.wade {
                continue;
            }
            let gr = (g.h(cv) - hu).abs() / l;
            if gr > ask.hard {
                continue;
            }
            let q = gr / ask.gmax;
            // T4 (road revision): a main road runs on the map's axes, on the diagonals only where it must cross the map
            let diag = if ask.main && k % 4 == 2 { 1.0 + b.road_diag_main as f32 } else { 1.0 };
            let c = l * (diag + slope_k * q * q) + earth_k * (gr - ask.gmax).max(0.0) * l + turn_cost(tdeg) + span_k * 4.0 * wl + near_cost(v, l);
            moves.push((v, k, c, u32::MAX));
        }
        for &pi in &by_from[u] {
            let p = &ports[pi];
            let tdeg = turns[d * 16 + p.dir];
            if tdeg > MAX_TURN_DEG || ask.blocked[p.to] || ask.ports_ok.is_some_and(|ok| !ok[pi]) {
                continue;
            }
            let c = p.cost + turn_cost(tdeg) + near_cost(p.to, p.len);
            moves.push((p.to, p.dir, c, pi as u32));
        }
        for (v, k, c, port) in moves {
            let t = v * 17 + k;
            if closed[t] {
                continue;
            }
            let ng = base + c;
            if ng < cost[t] {
                cost[t] = ng;
                prev[t] = s as u32;
                via[t] = port;
                heap.push(Open { f: ng + (ask.heur)(v), s: t });
            }
        }
    }
    let mut s = found?;
    let mut steps = Vec::new();
    loop {
        if prev[s] == u32::MAX {
            steps.push(Step::Node(s / 17));
            break;
        }
        steps.push(if via[s] == u32::MAX { Step::Node(s / 17) } else { Step::Portal(via[s] as usize) });
        s = prev[s] as usize;
    }
    steps.reverse();
    Some(steps)
}

/// How far a found way comes back alongside itself (T4): the metres of it within `gap` of a part of it at least `2 gap`
/// metres farther along, and `TOUCH_COST` for each node within `TOUCH_M` of a part of it more than `TOUCH_ALONG`
/// metres farther along (a road brushing past itself, whose two carriageways would share their cells); and, given
/// `others` (each node's distance to the roads already laid, and the reach that counts), the metres of its runs longer
/// than `ALONG_M` within that reach of them, and `TOUCH_COST` for each node on them, but for the last `ALONG_END`
/// metres where it comes to its junction (T4: two roads parallel, or one crossing another short of its junction); and
/// the nodes of all those parts.
fn doubled(g: &Grid, ports: &[Portal], steps: &[Step], gap: f32, others: Option<(&[f32], f32)>) -> (f32, Vec<usize>) {
    let us: Vec<usize> = steps
        .iter()
        .map(|s| match *s {
            Step::Node(u) => u,
            Step::Portal(pi) => ports[pi].to,
        })
        .collect();
    let cs: Vec<[f32; 2]> = us.iter().map(|&u| g.c(u)).collect();
    let m = cs.len();
    let mut cum = vec![0.0f32; m];
    for i in 1..m {
        cum[i] = cum[i - 1] + dist(cs[i], cs[i - 1]);
    }
    let mut hit = vec![false; m];
    let mut touch = vec![false; m];
    for i in 0..m {
        for j in i + 1..m {
            if cum[j] - cum[i] > 2.0 * gap && dist(cs[i], cs[j]) < gap {
                hit[i] = true;
                hit[j] = true;
            }
            if cum[j] - cum[i] > TOUCH_ALONG && dist(cs[i], cs[j]) < TOUCH_M {
                touch[i] = true;
                touch[j] = true;
            }
        }
    }
    let mut metres = (1..m).filter(|&i| hit[i] && hit[i - 1]).map(|i| cum[i] - cum[i - 1]).sum::<f32>();
    metres += touch.iter().filter(|t| **t).count() as f32 * TOUCH_COST;
    let mut alongside = vec![false; m];
    if let Some((d, reach)) = others {
        let total = cum.last().copied().unwrap_or(0.0);
        let end = |i: usize| total - cum[i] <= ALONG_END;
        let near: Vec<bool> = (0..m).map(|i| d.get(us[i]).is_some_and(|x| *x < reach) && !end(i)).collect();
        for i in 0..m {
            if !end(i) && d.get(us[i]).is_some_and(|x| *x < 1.0) {
                metres += TOUCH_COST;
                alongside[i] = true;
            }
        }
        let mut i = 0;
        while i < m {
            if !near[i] {
                i += 1;
                continue;
            }
            let s = i;
            while i + 1 < m && near[i + 1] {
                i += 1;
            }
            if cum[i] - cum[s] > ALONG_M {
                metres += cum[i] - cum[s];
                alongside[s..=i].iter_mut().for_each(|x| *x = true);
            }
            i += 1;
        }
    }
    (metres, (0..m).filter(|&i| hit[i] || touch[i] || alongside[i]).map(|i| us[i]).collect())
}

/// A road brushing past itself (`doubled`): two of its nodes closer than this, metres ...
const TOUCH_M: f32 = 10.0;
/// ... with more than this of the road between them ...
const TOUCH_ALONG: f32 = 25.0;
/// ... counts as this many metres doubled back, a node.
const TOUCH_COST: f32 = 15.0;
/// Two fords of one road at most this many stations apart are one (`Roads::refit_fords`).
const FORD_JOIN_ST: usize = 3;

/// Stations of one road farther apart than this are two stretches of it (`lay_section`: a cell on both carriageways
/// is the higher one's).
const SHARED_ST: usize = 15;

/// A branch running beside the roads laid (`doubled`) for more than this, metres ...
const ALONG_M: f32 = 20.0;
/// ... away from the last this many metres before its junction.
const ALONG_END: f32 = 10.0;

/// The road search ([`search`]) again while the way it finds comes back alongside itself (T4: a road doubling back
/// within `road_double_gap` metres for more than `road_double_len`, a hairpin that reads as two roads): up to
/// `road_double_tries` times, each paying `road_double_k` a metre near where the ways found so far doubled back. Returns
/// the way that doubles back least.
fn spread(g: &Grid, ports: &[Portal], by_from: &[Vec<usize>], sources: &[usize], ask: &Ask, b: &BuildCfg, others: Option<(&[f32], f32)>) -> Option<Vec<Step>> {
    let (gap, len, k) = (b.road_double_gap as f32, b.road_double_len as f32, b.road_double_k as f32);
    let mut avoid = vec![false; (g.nn * g.nn) as usize];
    let mut best: Option<(f32, Vec<Step>)> = None;
    for t in 0..=b.road_double_tries {
        let field = (t > 0).then(|| node_dist(g, &avoid, 1.0));
        let mut near = ask.near.clone();
        if let Some(f) = &field {
            near.push((f.as_slice(), gap, k));
        }
        let a = Ask { blocked: ask.blocked, goal: ask.goal, heur: ask.heur, near, gmax: ask.gmax, hard: ask.hard, wade: ask.wade, ports_ok: ask.ports_ok, main: ask.main };
        let Some(steps) = search(g, ports, by_from, sources, &a, b) else { break };
        let (m, hit) = doubled(g, ports, &steps, gap, others);
        if best.as_ref().is_none_or(|x| m < x.0) {
            best = Some((m, steps));
        }
        if m <= len {
            break;
        }
        for u in hit {
            avoid[u] = true;
        }
    }
    best.map(|x| x.1)
}

/// The metres from each node to the nearest of `src` (8 neighbours over all the nodes), times `k`.
fn node_dist(g: &Grid, src: &[bool], k: f32) -> Vec<f32> {
    let nodes = (g.nn * g.nn) as usize;
    let mut d = vec![f32::INFINITY; nodes];
    let mut heap = BinaryHeap::new();
    for (u, s) in src.iter().enumerate() {
        if *s {
            d[u] = 0.0;
            heap.push(Open { f: 0.0, s: u });
        }
    }
    while let Some(Open { f, s: u }) = heap.pop() {
        if f > d[u] {
            continue;
        }
        let (x, z) = (u as i32 % g.nn, u as i32 / g.nn);
        for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)] {
            let (a, b) = (x + dx, z + dz);
            if a < 0 || b < 0 || a >= g.nn || b >= g.nn {
                continue;
            }
            let v = (a + g.nn * b) as usize;
            let nd = f + if dx != 0 && dz != 0 { std::f32::consts::SQRT_2 } else { 1.0 } * g.st;
            if nd < d[v] {
                d[v] = nd;
                heap.push(Open { f: nd, s: v });
            }
        }
    }
    d.iter_mut().for_each(|x| *x *= k);
    d
}

/// A found way's axis: its points smoothed (Chaikin, twice) between the crossings, which stay straight, then cut into
/// stations 1 m apart. Returns the stations and each crossing's straight run: its first and last station and the
/// crossing.
fn axis(g: &Grid, ports: &[Portal], steps: &[Step], head: Option<[f32; 2]>, tail: Option<[f32; 2]>, bend: Bend) -> (Vec<[f32; 2]>, Vec<Run>) {
    // the points, each with whether it is held (an end, a crossing's end), and the crossings by their first point
    let mut v: Vec<([f32; 2], bool)> = Vec::new();
    let mut straight: Vec<(usize, usize)> = Vec::new();
    if let Some(h) = head {
        v.push((h, true));
    }
    for st in steps {
        match *st {
            Step::Node(u) => v.push((g.c(u), false)),
            Step::Portal(pi) => {
                if let Some(last) = v.last_mut() {
                    last.1 = true;
                }
                straight.push((v.len().saturating_sub(1), pi));
                v.push((g.c(ports[pi].to), true));
            }
        }
    }
    if let Some(t) = tail {
        v.push((t, true));
    }
    if let Some(f) = v.first_mut() {
        f.1 = true;
    }
    if let Some(l) = v.last_mut() {
        l.1 = true;
    }
    // smoothed between the held points; a crossing's two points stay as they are
    let mut pts: Vec<[f32; 2]> = vec![v[0].0];
    let mut runs_at: Vec<(usize, usize)> = Vec::new(); // the index in `pts` where a crossing's run starts, the crossing
    let mut i = 0;
    while i + 1 < v.len() {
        let mut j = i + 1;
        while j + 1 < v.len() && !v[j].1 {
            j += 1;
        }
        if let Some(&(_, pi)) = straight.iter().find(|s| s.0 == i) {
            runs_at.push((pts.len() - 1, pi));
            pts.push(v[j].0);
        } else {
            let piece: Vec<[f32; 2]> = v[i..=j].iter().map(|p| p.0).collect();
            let piece = match bend {
                Bend::Arcs(r, jog, gmax) => straights_and_arcs(&piece, r, jog, gmax, g),
                Bend::Smooth(r) => smooth_curve(&piece, r),
            };
            pts.extend_from_slice(&piece[1..]);
        }
        i = j;
    }
    // stations 1 m apart, the last one at the end
    let mut cum = vec![0.0f32; pts.len()];
    for k in 1..pts.len() {
        cum[k] = cum[k - 1] + dist(pts[k], pts[k - 1]);
    }
    let total = *cum.last().unwrap_or(&0.0);
    let mut stations = Vec::new();
    let mut s = 0.0;
    let mut seg = 0;
    while pts.len() > 1 && s <= total - 0.4 {
        while seg + 2 < pts.len() && cum[seg + 1] < s {
            seg += 1;
        }
        let l = (cum[seg + 1] - cum[seg]).max(1e-6);
        stations.push(lerp2(pts[seg], pts[seg + 1], ((s - cum[seg]) / l).clamp(0.0, 1.0)));
        s += 1.0;
    }
    stations.push(pts[pts.len() - 1]);
    let last = stations.len() - 1;
    let runs = runs_at.iter().map(|&(k, pi)| ((cum[k].ceil() as usize).min(last), (cum[k + 1].floor() as usize).min(last), pi)).collect();
    (stations, runs)
}

/// How a road's axis bends between its held points (T4, road revision).
#[derive(Clone, Copy, Debug)]
enum Bend {
    /// A main road: straights between its turns, each turn an arc of this radius (metres) or the largest its straights
    /// leave room for; its corners merged into one straight where its way strays from it by no more than the second
    /// (metres), the straight within the third (the class's grade) and dry.
    Arcs(f32, f32, f32),
    /// A secondary road or a track: a smooth curve, its curvature changing continuously, no bend tighter than about this
    /// radius (metres) where its way lets it.
    Smooth(f32),
}

/// T4 (road revision): a main road's way through its nodes as straights and arcs: the nodes along one direction merged
/// into one straight, each corner rounded by an arc of radius `r` (smaller where the straights either side are too short
/// for it: its tangents take at most half of each), the arc never over the water where a smaller one keeps it dry.
fn straights_and_arcs(piece: &[[f32; 2]], r: f32, jog: f32, gmax: f32, g: &Grid) -> Vec<[f32; 2]> {
    // the corners: the points where the direction changes
    let mut c: Vec<[f32; 2]> = vec![piece[0]];
    for k in 1..piece.len().saturating_sub(1) {
        let (a, b, z) = (c[c.len() - 1], piece[k], piece[k + 1]);
        let (u, v) = ([b[0] - a[0], b[1] - a[1]], [z[0] - b[0], z[1] - b[1]]);
        let cross = u[0] * v[1] - u[1] * v[0];
        let dot = u[0] * v[0] + u[1] * v[1];
        if cross.abs() > 1e-3 * (dist(a, b) * dist(b, z)).max(1e-6) || dot < 0.0 {
            c.push(b);
        }
    }
    if piece.len() > 1 {
        c.push(piece[piece.len() - 1]);
    }
    let c = straighten(&c, jog, gmax, g);
    if c.len() < 3 {
        return c;
    }
    let mut out = vec![c[0]];
    for k in 1..c.len() - 1 {
        let (a, b, z) = (c[k - 1], c[k], c[k + 1]);
        let (la, lz) = (dist(a, b), dist(b, z));
        let (u, v) = ([(b[0] - a[0]) / la, (b[1] - a[1]) / la], [(z[0] - b[0]) / lz, (z[1] - b[1]) / lz]);
        let th = (u[0] * v[0] + u[1] * v[1]).clamp(-1.0, 1.0).acos();
        if th < 0.01 {
            out.push(b);
            continue;
        }
        let half = (th / 2.0).tan();
        let mut rr = r.min(0.5 * la / half).min(0.5 * lz / half);
        // the arc's points from the tangent point on the way in to the one on the way out
        let arc = |rr: f32| -> Vec<[f32; 2]> {
            let t = rr * half;
            let (p0, p1) = ([b[0] - u[0] * t, b[1] - u[1] * t], [b[0] + v[0] * t, b[1] + v[1] * t]);
            let side = if u[0] * v[1] - u[1] * v[0] > 0.0 { 1.0 } else { -1.0 };
            let nrm = [-u[1] * side, u[0] * side];
            let o = [p0[0] + nrm[0] * rr, p0[1] + nrm[1] * rr];
            let (a0, a1) = ((p0[1] - o[1]).atan2(p0[0] - o[0]), (p1[1] - o[1]).atan2(p1[0] - o[0]));
            let mut da = a1 - a0;
            while da > std::f32::consts::PI {
                da -= std::f32::consts::TAU;
            }
            while da < -std::f32::consts::PI {
                da += std::f32::consts::TAU;
            }
            let steps = ((rr * da.abs()).ceil() as usize).max(2);
            (0..=steps).map(|s| {
                let a = a0 + da * s as f32 / steps as f32;
                [o[0] + rr * a.cos(), o[1] + rr * a.sin()]
            }).collect()
        };
        let mut pts = arc(rr);
        while rr > 2.0 && pts.iter().any(|p| g.wet_at(*p)) {
            rr *= 0.7;
            pts = arc(rr);
        }
        out.extend(pts);
    }
    out.push(c[c.len() - 1]);
    out
}

/// T4 (road revision, the coordinator's photos of s1): a main road's corners `c` merged, from each one to the farthest
/// one after it whose straight keeps every corner between within `jog` metres of it, stays dry across its width, climbs within `gmax`
/// end to end and leaves the land within `JOG_CUT_M` of its line: an S of short turns becomes one straight, a hairpin
/// (its arms far apart) stays.
fn straighten(c: &[[f32; 2]], jog: f32, gmax: f32, g: &Grid) -> Vec<[f32; 2]> {
    if jog <= 0.0 || c.len() < 3 {
        return c.to_vec();
    }
    let fits = |a: [f32; 2], z: [f32; 2], mid: &[[f32; 2]]| {
        let len = dist(a, z).max(1e-3);
        let u = [(z[0] - a[0]) / len, (z[1] - a[1]) / len];
        let off = |p: [f32; 2]| ((p[0] - a[0]) * u[1] - (p[1] - a[1]) * u[0]).abs();
        if mid.iter().any(|&p| off(p) > jog) {
            return false;
        }
        let (ha, hz) = (g.h(a), g.h(z));
        if (hz - ha).abs() / len > gmax {
            return false;
        }
        let steps = len.ceil() as usize;
        (0..=steps).all(|s| {
            let t = s as f32 / steps.max(1) as f32;
            let p = lerp2(a, z, t);
            let side = |k: f32| [p[0] - u[1] * k, p[1] + u[0] * k];
            [0.0, -JOG_DRY_M, JOG_DRY_M].iter().all(|&k| !g.wet_at(side(k))) && (g.h(p) - (ha + (hz - ha) * t)).abs() <= JOG_CUT_M
        })
    };
    let mut out = vec![c[0]];
    let mut i = 0;
    while i + 1 < c.len() {
        let mut j = c.len() - 1;
        while j > i + 1 && !fits(c[i], c[j], &c[i + 1..j]) {
            j -= 1;
        }
        out.push(c[j]);
        i = j;
    }
    out
}

/// How deep a straight [`straighten`] lays may cut or how high it may fill, metres.
const JOG_CUT_M: f32 = 6.0;

/// How far either side of its axis a straight [`straighten`] lays keeps dry, metres (a main road's half width and its
/// shoulder).
const JOG_DRY_M: f32 = 5.0;

/// T4 (road revision): a secondary road's or a track's way through its nodes as a smooth curve: cut into points a metre
/// or so apart (Chaikin, three times), then eased toward the mean of its neighbours a radius `r` along (a few passes),
/// its ends held, so its bends follow the land without zigzags and its curvature changes continuously.
fn smooth_curve(piece: &[[f32; 2]], r: f32) -> Vec<[f32; 2]> {
    let mut p = piece.to_vec();
    for _ in 0..3 {
        let mut out = vec![p[0]];
        for w in p.windows(2) {
            out.push(lerp2(w[0], w[1], 0.25));
            out.push(lerp2(w[0], w[1], 0.75));
        }
        out.push(p[p.len() - 1]);
        p = out;
    }
    if p.len() < 5 {
        return p;
    }
    // the points' mean spacing, and the window that spans about `r` along the curve
    let total: f32 = p.windows(2).map(|w| dist(w[0], w[1])).sum();
    let gap = (total / (p.len() - 1) as f32).max(0.1);
    let h = ((r * 0.5 / gap).round() as usize).clamp(1, (p.len() - 1) / 2);
    for _ in 0..SMOOTH_PASSES {
        let src = p.clone();
        for k in 1..p.len() - 1 {
            let (a, z) = (k.saturating_sub(h), (k + h).min(p.len() - 1));
            // the window shrinks near the ends, which stay held
            let w = (k - a).min(z - k);
            if w == 0 {
                continue;
            }
            let (a, z) = (k - w, k + w);
            let n = (z - a + 1) as f32;
            let m = src[a..=z].iter().fold([0.0, 0.0], |s, q| [s[0] + q[0], s[1] + q[1]]);
            p[k] = [m[0] / n, m[1] / n];
        }
    }
    p
}

/// How high a main road's retaining wall stands over an embankment's carriageway, metres (its parapet).
pub const ROAD_PARAPET_M: f32 = 0.75;

/// How far past its carriageway a main road's scarp may reach, metres (deeper cuts end there in a step).
const SCARP_REACH_M: f32 = 10.0;

/// How many times [`smooth_curve`] eases a curve.
const SMOOTH_PASSES: usize = 3;

/// The profile along an axis (T4): the terrain `t` between its upper and lower envelopes at `grade` a station, the
/// middle of the two (as much cut as fill), then held within reach of the `fixed` heights (NaN: free) and at them, and
/// over the `floor` heights (NEG_INFINITY: none) wherever the fixed ones leave room, never steeper for it.
#[must_use]
pub fn profile(t: &[f32], grade: f32, fixed: &[f32], floor: &[f32]) -> Vec<f32> {
    let n = t.len();
    if n == 0 {
        return Vec::new();
    }
    // the grade of each step (from station i - 1 to i): the given one, or between two fixed heights farther apart in
    // height than it allows the least grade that joins them, spread evenly (T11 counts it)
    let mut gs = vec![grade; n];
    let held: Vec<usize> = (0..n).filter(|&i| !fixed[i].is_nan()).collect();
    for w in held.windows(2) {
        let (a, z) = (w[0], w[1]);
        let s = (fixed[z] - fixed[a]).abs() / (z - a) as f32;
        if s > grade {
            gs[a + 1..=z].iter_mut().for_each(|x| *x = s * 1.0001);
        }
    }
    let envelope = |init: Vec<f32>, up: bool| {
        let mut e = init;
        for i in 1..n {
            e[i] = if up { e[i].min(e[i - 1] + gs[i]) } else { e[i].max(e[i - 1] - gs[i]) };
        }
        for i in (0..n - 1).rev() {
            e[i] = if up { e[i].min(e[i + 1] + gs[i + 1]) } else { e[i].max(e[i + 1] - gs[i + 1]) };
        }
        e
    };
    let hi = envelope(t.to_vec(), true);
    let lo = envelope(t.to_vec(), false);
    let fh = envelope(fixed.iter().map(|f| if f.is_nan() { f32::INFINITY } else { *f }).collect(), true);
    let fl = envelope(fixed.iter().map(|f| if f.is_nan() { f32::NEG_INFINITY } else { *f }).collect(), false);
    // the floors, each as high as the fixed heights let it, and falling off at the grade
    let fo = envelope((0..n).map(|i| floor[i].min(fh[i])).collect(), false);
    (0..n)
        .map(|i| {
            if !fixed[i].is_nan() {
                return fixed[i];
            }
            let p = (hi[i] + lo[i]) / 2.0;
            let p = if fl[i] <= fh[i] { p.clamp(fl[i], fh[i]) } else { (fl[i] + fh[i]) / 2.0 };
            p.max(fo[i])
        })
        .collect()
}

/// Water planned over the cell (js `world.wgen`): a river's, a lake's.
fn wet(land: &Relief, i: usize) -> bool {
    land.wt[i] >= 0.0 && land.hf[i] < land.wt[i]
}

/// The pads' cells: each site's square.
fn pad_cells(n: usize, sites: &[Site]) -> Vec<bool> {
    let ni = n as i32;
    let mut pad = vec![false; n * n];
    for s in sites {
        let r = s.pad_r();
        for dz in -r..=r {
            for dx in -r..=r {
                let (x, z) = (s.x + dx, s.z + dz);
                if x >= 0 && z >= 0 && x < ni && z < ni {
                    pad[(x + ni * z) as usize] = true;
                }
            }
        }
    }
    pad
}

/// The sites' pads at their levels (M9, T8 phase 9): each pad is a round flat core, `Site::core_r` out and its edge
/// wandering out by up to `PAD_WOBBLE_M` on a noise, what stands on the pad inside it; past that edge the land gives
/// up the pad's level over 3-6 m, its width wandering by a slower noise and stretched where the land stands far from
/// the pad so the slope stays walkable. No square plate, no straight edge (the square pads of phase 8 left a flat
/// square with a cross of roads at s2's start).
fn lay_pads(land: &mut Relief, sites: &[Site]) {
    const PAD_BLEND_M: f32 = 3.0;
    const PAD_SPREAD_M: f32 = 3.0;
    const PAD_REACH_M: f32 = 12.0;
    let ni = land.n as i32;
    for s in sites {
        let core = s.core_r() as f32;
        let r = s.core_r() + super::plot::PAD_WOBBLE_M.ceil() as i32 + PAD_REACH_M as i32;
        let g = s.g as f32;
        for dz in -r..=r {
            for dx in -r..=r {
                let (x, z) = (s.x + dx, s.z + dz);
                if x < 0 || z < 0 || x >= ni || z >= ni {
                    continue;
                }
                let i = (x + ni * z) as usize;
                let rc = core + super::plot::PAD_WOBBLE_M * super::plot::wobble(x, z, 2.0, 733);
                let e = ((dx as f32).hypot(dz as f32) - rc).max(0.0);
                let h = &mut land.hf[i];
                if e <= 0.0 {
                    *h = g;
                    continue;
                }
                if *h < g && land.wt[i] >= 0.0 {
                    // a river's or a lake's bed beside a pad stays under its water
                    continue;
                }
                let w = (PAD_BLEND_M + PAD_SPREAD_M * super::noise::vnoise(f64::from(x) / 6.0, f64::from(z) / 6.0, 401) as f32).max(1.5 * (*h - g).abs()).min(PAD_REACH_M);
                *h = g + (*h - g) * blend(e / w);
            }
        }
    }
}

/// A smoothstep from 0 at `t` = 0 to 1 at `t` = 1 and past: how much of the land's own height is kept as it leaves a
/// levelled flat.
#[must_use]
pub fn blend(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Marks the cells of a line's carriageway.
fn mark(laid: &mut [bool], n: i32, l: &Line, hw: f32) {
    let r = hw.ceil() as i32;
    for p in &l.pts {
        for dz in -r..=r {
            for dx in -r..=r {
                let (x, z) = (p[0].floor() as i32 + dx, p[1].floor() as i32 + dz);
                if x >= 0 && z >= 0 && x < n && z < n && dist([x as f32 + 0.5, z as f32 + 0.5], *p) <= hw + 0.5 {
                    laid[(x + n * z) as usize] = true;
                }
            }
        }
    }
}

/// Lays the network into `land` (its `hf`): the sites are placed, the hollows not yet filled. `vh` is the world's
/// height, metres.
pub fn lay(land: &mut Relief, sites: &[Site], b: &BuildCfg, vh: f32) -> Roads {
    let n = land.n;
    let ni = n as i32;
    let mut roads = Roads { mask: vec![0; n * n], ..Default::default() };
    let start = sites.iter().position(|s| s.kind == SiteKind::Start);
    let end = sites.iter().position(|s| s.kind == SiteKind::Fortress).or_else(|| sites.iter().position(|s| s.kind == SiteKind::Exit));
    let (Some(si), Some(ei)) = (start, end) else { return roads };
    let (s0, e0) = (sites[si], sites[ei]);
    for h in &mut land.hf {
        *h = h.clamp(1.0, vh - 12.0);
    }
    lay_pads(land, sites);
    let pad = pad_cells(n, sites);
    let hw = b.road_half_width as f32;
    let g = Grid::new(land, b.road_node.max(1.0) as f32);
    let nodes = (g.nn * g.nn) as usize;
    let ports = portals(&g, b, hw);
    let dw = water_dist(n, &g.wet);
    let module = b.road_junction_water as f32;
    let mut by_from = vec![Vec::new(); nodes];
    for (k, p) in ports.iter().enumerate() {
        by_from[p.from].push(k);
    }
    let wild = land.spec.layout.as_ref().is_some_and(|l| l.road_class == 0);
    // the bridges' class (P3): a main road's crossing carries the layout's roads' class (a rural main road crosses a
    // narrow river on wood, the city's on concrete), any other road its own
    let layout_class = land.spec.layout.as_ref().map_or(MAIN, |l| l.road_class);
    let grade = |c: u32| match c {
        MAIN => b.road_grade_main,
        ROAD => b.road_grade_road,
        _ => b.road_grade_track,
    } as f32;
    let half = |c: u32| class_half(b, c);
    let centre = |s: &Site| [s.x as f32 + 0.5, s.z as f32 + 0.5];
    // a node on a site's pad and `clear` metres round it
    let near_pad = |s: &Site, clear: f32, u: usize| {
        let (c, sc) = (g.c(u), centre(s));
        let r = s.pad_r() as f32 + 0.5 + clear;
        (c[0] - sc[0]).abs() <= r && (c[1] - sc[1]).abs() <= r
    };
    let clear = b.road_pad_clear as f32;
    // the trunk: the start to the end, every other pad kept off
    let trunk_class = if wild { TRACK } else { MAIN };
    let mut blocked = vec![false; nodes];
    for (k, s) in sites.iter().enumerate() {
        if k != si && k != ei {
            for (u, bl) in blocked.iter_mut().enumerate() {
                *bl |= near_pad(s, clear, u);
            }
        }
    }
    let goal: Vec<bool> = (0..nodes).map(|u| near_pad(&e0, -1.5, u)).collect();
    let target = centre(&e0);
    let heur = |u: usize| (dist(g.c(u), target) - e0.pad_r() as f32).max(0.0);
    let src = [g.node_of(centre(&s0))];
    // the main road crosses only where its bridge fits (T5; the checks of src/world/bridges.rs, for a main road's kinds)
    // ... and `bridge_ford_min` off the river's own fords (B8 v2: a blown bridge leaves a ford across, not under it)
    let natural: Vec<[f32; 2]> = land.crossings.iter().filter(|c| c.stream.is_none() && !c.bridge).map(|c| c.at).collect();
    let off_fords = |p: &Portal| natural.iter().all(|f| dist(*f, p.mid) >= b.bridge_ford_min as f32);
    let decks: Vec<Option<f32>> = ports.iter().map(|p| bridge_deck(land, sites, b, p, MAIN).filter(|_| off_fords(p))).collect();
    let fits: Vec<bool> = decks.iter().map(Option::is_some).collect();
    let ok = (trunk_class == MAIN).then_some(fits.as_slice());
    let mut ask = Ask { blocked: &blocked, goal: &goal, heur: &heur, near: Vec::new(), gmax: grade(trunk_class), hard: b.road_grade_hard as f32, wade: false, ports_ok: ok, main: trunk_class == MAIN };
    let mut found = spread(&g, &ports, &by_from, &src, &ask, b, None);
    if found.is_none() {
        // T4: a trunk that fails fails the phase (T11 counts it); it is laid all the same, unbounded, so the map plays
        roads.stats.trunk_failed = 1;
        ask.hard = f32::INFINITY;
        ask.wade = true;
        ask.ports_ok = None;
        found = spread(&g, &ports, &by_from, &src, &ask, b, None);
    }
    let Some(steps) = found else { return roads };
    // each crossing a bridge or a ford by the road's class (T5): the main road's always a bridge (the search took only
    // crossings where one fits), a secondary road's over water longer than `road_ford_span_max` where one fits, within
    // `bridges_max` and `2 bridge_ford_min` off the others; a bridge's crossing is held at its deck from the first
    let ford_span = b.road_ford_span_max as f32;
    let fmin = b.bridge_ford_min as f32;
    let mut planned: Vec<([f32; 2], bool)> = Vec::new();
    // T6, T4 (road revision): in a city every road crosses its river on a bridge, between the quays
    let city = land.spec.layout.as_ref().is_some_and(|l| l.id == "city");
    let mut plan_runs = |class: u32, runs: &[Run]| -> Vec<(usize, usize, usize, f32)> {
        runs.iter()
            .map(|&(r0, r1, pi)| {
                let p = &ports[pi];
                let deck = match class {
                    MAIN => decks[pi].and_then(|_| bridge_deck(land, sites, b, p, layout_class)),
                    ROAD if city && off_fords(p) && planned.iter().all(|x| dist(x.0, p.mid) >= 2.0 * fmin) => bridge_deck(land, sites, b, p, ROAD),
                    ROAD if p.w > ford_span && off_fords(p) && planned.iter().filter(|x| !x.1).count() < b.bridges_max as usize && planned.iter().all(|x| dist(x.0, p.mid) >= 2.0 * fmin) => bridge_deck(land, sites, b, p, ROAD),
                    _ => None,
                };
                if deck.is_some() {
                    planned.push((p.mid, class == MAIN));
                }
                (r0, r1, pi, deck.unwrap_or(f32::NAN))
            })
            .collect()
    };
    let mut lines: Vec<Line> = Vec::new();
    let mut spans: Vec<(usize, usize, usize, usize, f32)> = Vec::new(); // line, first station, last station, crossing, deck (NaN: a ford)
    let bend = |c: u32| match c {
        MAIN => Bend::Arcs(b.road_arc_main as f32, b.road_jog_m as f32, grade(MAIN)),
        ROAD => Bend::Smooth(b.road_arc_road as f32),
        _ => Bend::Smooth(b.road_arc_track as f32),
    };
    let (pts, runs) = axis(&g, &ports, &steps, Some(centre(&s0)), Some(target), bend(trunk_class));
    let runs = plan_runs(trunk_class, &runs);
    spans.extend(runs.iter().map(|r| (0, r.0, r.1, r.2, r.3)));
    lines.push(Line { pts, class: trunk_class, grade: grade(trunk_class), trunk: true, hw: half(trunk_class), ..Default::default() });
    let mut laid = vec![false; n * n];
    let fd = b.ford_depth as f32;
    // T8 (phase 9): a road holds a pad's level within its round core only
    let squares: Vec<([f32; 2], f32, f32)> = sites.iter().map(|s| (centre(s), s.core_r() as f32, s.g as f32)).collect();
    shape(land, &g, &mut lines, 0, &squares, &runs, half(trunk_class), fd);
    mark(&mut laid, ni, &lines[0], half(trunk_class));
    // the branches, to the places nearest the trunk first
    let branch_class = if wild { TRACK } else { ROAD };
    let mut dests: Vec<usize> = (0..sites.len()).filter(|&k| k != si && k != ei).collect();
    let to_trunk = |s: &Site| lines[0].pts.iter().map(|p| dist(*p, centre(s))).fold(f32::INFINITY, f32::min);
    dests.sort_by(|&a, &c| to_trunk(&sites[a]).total_cmp(&to_trunk(&sites[c])));
    for di in dests {
        let s = sites[di];
        // the goal: a node on a road laid, off every pad and off the crossings' heads (T5: no side road touches a
        // crossing); failing that, off their straight runs only (a place on the network rather than none)
        let road_node: Vec<bool> = (0..nodes).map(|u| g.cell(g.c(u)).is_some_and(|i| laid[i])).collect();
        let goal_for = |head: bool, banks: bool| -> Vec<bool> {
            let mut off = vec![false; n * n];
            let r = (hw + 6.0).ceil() as i32;
            for &(li, a, z, pi, _) in &spans {
                // the straight run, the road on its axis past it (up to `AXIS_ST` stations: the crossing's head), and
                // the ramps beyond, where a bridge's approaches climb (P4, P5)
                let l = &lines[li];
                let last = l.pts.len() - 1;
                let (dx, dz) = DIRS[ports[pi].dir];
                let el = ((dx * dx + dz * dz) as f32).sqrt();
                let (v, o) = ([dx as f32 / el, dz as f32 / el], l.pts[a]);
                let on_axis = |q: usize| ((l.pts[q][0] - o[0]) * -v[1] + (l.pts[q][1] - o[1]) * v[0]).abs() <= hw + 0.5;
                let (mut a2, mut z2) = (a, z);
                if head {
                    while a2 > 0 && a - a2 < AXIS_ST && on_axis(a2 - 1) {
                        a2 -= 1;
                    }
                    while z2 < last && z2 - z < AXIS_ST && on_axis(z2 + 1) {
                        z2 += 1;
                    }
                    (a2, z2) = (a2.saturating_sub(APPROACH_ST), (z2 + APPROACH_ST).min(last));
                }
                for p in &l.pts[a2..=z2.max(a2)] {
                    for dz in -r..=r {
                        for dx in -r..=r {
                            let (x, zz) = (p[0].floor() as i32 + dx, p[1].floor() as i32 + dz);
                            if x >= 0 && zz >= 0 && x < ni && zz < ni {
                                off[(x + ni * zz) as usize] = true;
                            }
                        }
                    }
                }
            }
            // ... and a module off the water, unless `banks` is false (T5: no junction in the water nor by its banks)
            let goal: Vec<bool> = (0..nodes).map(|u| road_node[u] && g.cell(g.c(u)).is_some_and(|i| !off[i] && !pad[i] && (!banks || dw[i] >= module + g.st)) && !sites.iter().any(|o| near_pad(o, 0.0, u))).collect();
            // ... and one the branch can climb to from the pad at its grade, as the crow flies at least
            let (sc, sr) = (centre(&s), s.core_r() as f32);
            let reach: Vec<bool> = (0..nodes)
                .map(|u| {
                    if !goal[u] {
                        return false;
                    }
                    let c = g.c(u);
                    let d = (dist(c, sc) - sr).max(0.0);
                    let hh = lines.iter().flat_map(|l| l.pts.iter().zip(&l.h)).min_by(|a, z| dist(*a.0, c).total_cmp(&dist(*z.0, c))).map_or(s.g as f32, |x| *x.1);
                    (hh - s.g as f32).abs() <= grade(branch_class) * PROFILE_K * d
                })
                .collect();
            if reach.iter().any(|x| *x) { reach } else { goal }
        };
        let mut blocked = vec![false; nodes];
        for (k, o) in sites.iter().enumerate() {
            let cl = if k == di { -0.5 } else { clear };
            for (u, bl) in blocked.iter_mut().enumerate() {
                *bl |= near_pad(o, cl, u);
            }
        }
        // P4, T5: a crossing's straight run, a bridge's or a ford's, its approaches on the axis included, is its road's
        // alone: no branch passes over it or beside it (it may join the road past it)
        let rb = hw + 3.0;
        for &(li, a, z, _, _) in &spans {
            for p in &lines[li].pts[a..=z.max(a)] {
                for (u, bl) in blocked.iter_mut().enumerate() {
                    if !*bl && dist(g.c(u), *p) <= rb {
                        *bl = true;
                    }
                }
            }
        }
        // from the pad's edge: the nodes 1 to 4 m off its square
        let near = node_dist(&g, &road_node, 1.0);
        let all: Vec<usize> = (0..nodes).filter(|&u| near_pad(&s, 2.5, u) && !near_pad(&s, 0.5, u) && g.inside(u) && g.cell(g.c(u)).is_some_and(|i| !g.wet[i]) && !blocked[u]).collect();
        // off the carriageways laid: a branch that starts on another road's edge runs over it (T4), so it leaves its
        // pad by a side clear of them, if it has one
        let clear_of: Vec<usize> = all.iter().copied().filter(|&u| near[u] > 2.0 * hw + 2.0).collect();
        let sources = if clear_of.is_empty() { all } else { clear_of };
        // no crossing beside another: `bridge_ford_min` metres off every crossing laid (T5: never two parallel roads
        // over the water, one of them beside a bridge)
        // ... and none over a road laid (a crossing jumps its nodes: it would cross that road in the water, T5)
        let over_road = |p: &Portal| {
            let (a, z) = (g.c(p.from), g.c(p.to));
            let k = (dist(a, z) * 2.0).ceil().max(1.0) as i32;
            (0..=k).any(|j| g.cell(lerp2(a, z, j as f32 / k as f32)).is_some_and(|i| laid[i]))
        };
        // ... and in a city only where a bridge fits (T6: no ford down through the quays)
        // (failing a way within the grade, as anywhere else: the gentlest of the two searches is laid)
        let loose: Vec<bool> = ports.iter().map(|p| spans.iter().all(|&(_, _, _, q, _)| dist(ports[q].mid, p.mid) >= fmin) && !over_road(p)).collect();
        let strict: Vec<bool> = ports.iter().zip(&loose).map(|(p, ok)| *ok && (!city || (off_fords(p) && bridge_deck(land, sites, b, p, branch_class).is_some()))).collect();
        let passes: Vec<&Vec<bool>> = if city { vec![&strict, &loose] } else { vec![&loose] };
        // T4: a way whose profile cannot keep the class's grade (a ford's bed and the road met held too near, a pad's
        // level and the road met) is searched again, the junctions within `RETRY_M` of its own barred, up to `RETRY`
        // times; the gentlest found is laid
        let li = lines.len();
        let mut banned = vec![false; nodes];
        // failing all, a junction by the water rather than a place off the network (T11 counts it)
        let goals = [goal_for(true, true), goal_for(false, true), goal_for(false, false)];
        let mut best: Option<(f32, Vec<[f32; 2]>, Vec<Run>, usize, usize)> = None;
        for apart in passes {
        if best.as_ref().is_some_and(|x| x.0 <= 0.005) {
            break;
        }
        banned.iter_mut().for_each(|x| *x = false);
        for _ in 0..RETRY {
            let mut found = None;
            for gl in &goals {
                let goal: Vec<bool> = gl.iter().zip(&banned).map(|(g, x)| *g && !x).collect();
                if !goal.iter().any(|x| *x) || sources.is_empty() {
                    continue;
                }
                let to_goal = node_dist(&g, &goal, 0.92);
                let heur = |u: usize| to_goal[u];
                // a road laid is crossed nowhere but at the junction: there is no bridge of one road over another, so
                // a branch passing over a road at another height would leave a step in it (T4)
                let blocked: Vec<bool> = (0..nodes).map(|u| blocked[u] || (road_node[u] && !goal[u])).collect();
                let ask = Ask { blocked: &blocked, goal: &goal, heur: &heur, near: vec![(&near, b.road_near as f32, b.road_near_k as f32)], gmax: grade(branch_class), hard: b.road_grade_hard as f32, wade: false, ports_ok: Some(apart), main: false };
                found = spread(&g, &ports, &by_from, &sources, &ask, b, Some((&near, b.road_near as f32)));
                if found.is_some() {
                    break;
                }
            }
            let Some(steps) = found else { break };
            // its end: the nearest station of the road it meets
            let Some(&Step::Node(last)) = steps.last() else { break };
            let lc = g.c(last);
            let (host, hk) = lines
                .iter()
                .enumerate()
                .flat_map(|(li, l)| l.pts.iter().enumerate().map(move |(k, p)| (li, k, dist(*p, lc))))
                .min_by(|a, c| a.2.total_cmp(&c.2))
                .map_or((0, 0), |(li, k, _)| (li, k));
            let tail = lines[host].pts[hk];
            // its start: into the pad square to the side nearest its first node, to the place's yard before its house
            // (a camp's 5 m hut in the middle, the larger places' buildings round theirs: `YARD_CAMP_M`, `YARD_IN_M`): a road that stops at the
            // pad's edge reads from afar as a road to nowhere
            let head = steps.first().map(|st| {
                let c = match *st {
                    Step::Node(u) | Step::Portal(u) => g.c(u),
                };
                let sc = centre(&s);
                let camp = s.kind == SiteKind::Camp;
                let yard = if camp { YARD_CAMP_M } else { s.pad_r() as f32 - YARD_IN_M };
                let side = if camp { yard } else { YARD_SIDE_M };
                let d = [c[0] - sc[0], c[1] - sc[1]];
                if d[0].abs() >= d[1].abs() {
                    [sc[0] + yard * d[0].signum(), sc[1] + d[1].clamp(-side, side)]
                } else {
                    [sc[0] + d[0].clamp(-side, side), sc[1] + yard * d[1].signum()]
                }
            });
            let (pts, runs) = axis(&g, &ports, &steps, head, Some(tail), bend(branch_class));
            // its profile as fords: how far past the grade
            let trial: Vec<(usize, usize, usize, f32)> = runs.iter().map(|&(a, z, pi)| (a, z, pi, f32::NAN)).collect();
            lines.push(Line { pts: pts.clone(), class: branch_class, grade: grade(branch_class), join: Some((host, hk)), hw: half(branch_class), ..Default::default() });
            shape(land, &g, &mut lines, li, &squares, &trial, half(branch_class), fd);
            let over = steepest(&lines[li]) - grade(branch_class);
            lines.pop();
            if best.as_ref().is_none_or(|x| over < x.0) {
                best = Some((over, pts, runs, host, hk));
            }
            if over <= 0.005 {
                break;
            }
            for (u, x) in banned.iter_mut().enumerate() {
                *x |= dist(g.c(u), lc) <= RETRY_M;
            }
        }
        }
        let Some((_, pts, runs, host, hk)) = best else {
            roads.stats.branches_failed += 1;
            continue;
        };
        let runs = plan_runs(branch_class, &runs);
        spans.extend(runs.iter().map(|r| (li, r.0, r.1, r.2, r.3)));
        lines.push(Line { pts, class: branch_class, grade: grade(branch_class), join: Some((host, hk)), hw: half(branch_class), ..Default::default() });
        shape(land, &g, &mut lines, li, &squares, &runs, half(branch_class), fd);
        mark(&mut laid, ni, &lines[li], half(branch_class));
        roads.stats.branches += 1;
    }
    // the crossings the search took, each a bridge's or a ford's (T5)
    roads.spans = spans
        .iter()
        .filter_map(|&(li, a, z, pi, deck)| {
            let l = &lines[li];
            let wets: Vec<usize> = (a..=z.max(a)).filter(|&k| g.cell(l.pts[k]).is_some_and(|i| g.wet[i])).collect();
            let (&w0, &w1) = (wets.first()?, wets.last()?);
            let (dx, dz) = DIRS[ports[pi].dir];
            let el = ((dx * dx + dz * dz) as f32).sqrt();
            let bridge = !deck.is_nan();
            Some(Span { line: li, s0: a, s1: z, w0, w1, dir: [dx as f32 / el, dz as f32 / el], river: ports[pi].river, bridge, water_m: ports[pi].w, long: false })
        })
        .collect();
    // every other run over the water a ford: low and wide, its ramps along the axis, declared where it lies
    let wide = b.road_ford_wide as f32;
    let taper = b.road_span_straight as f32 + 5.0;
    let mut lays: Vec<Lay> = lines.iter().map(|l| Lay { l, skip: vec![false; l.pts.len()], extra: vec![0.0; l.pts.len()], cross: vec![false; l.pts.len()] }).collect();
    for (li, l) in lines.iter().enumerate() {
        for &(k, z) in &l.runs {
            // the water under the carriageway a few stations either side of the axis's is the crossing's too: a bank
            // slanting across the road meets its edge before its axis (no embankment in the river there)
            let last = l.pts.len() - 1;
            lays[li].cross[k.saturating_sub(CROSS_EDGE_ST)..=(z + CROSS_EDGE_ST).min(last)].iter_mut().for_each(|x| *x = true);
            // a bridge's whole straight run is its own: a puddle on its approach is no ford beside it
            if roads.spans.iter().any(|s| s.bridge && s.line == li && s.s0 <= z && s.s1 >= k) {
                continue;
            }
            roads.fords.push(Ford { line: li, w0: k, w1: z, a: l.pts[k], b: l.pts[z], half_w: line_half(b, l) + 0.5 + wide, depth_m: fd });
            land.crossings.push(Crossing { at: lerp2(l.pts[k], l.pts[z], 0.5), depth_m: fd, stream: None, bridge: false });
            for (q, x) in lays[li].extra.iter_mut().enumerate() {
                let dk = if q < k { k - q } else { q.saturating_sub(z) } as f32;
                *x = x.max(wide * (1.0 - dk / taper).max(0.0));
            }
        }
    }
    roads.beds = lay_section(land, &mut roads.mask, &lays, &pad, b, &|_| false, None);
    relax(land, &roads.mask, sites);
    // the water over a road stands at most ford_depth deep, a weir across a stream: a stream falls more along its
    // course than the river, and a road cut into its bank or across it lies under its level (map redesign, phase 1)
    for i in 0..n * n {
        if roads.mask[i] != 0 && wet(land, i) && land.wt[i] > land.hf[i] + fd {
            land.wt[i] = land.hf[i] + fd;
        }
    }
    roads.ford_cells = (0..n * n).filter(|&i| roads.mask[i] != 0 && wet(land, i)).count() as u32;
    roads.main = lines[0].cells();
    roads.paths = vec![roads.main.clone()];
    roads.branches = lines[1..].iter().map(Line::cells).collect();
    roads.lines = lines;
    roads
}

/// The profile of the line `li` (T4): held at the pads' levels it crosses, at its fords' beds, at its bridges' decks
/// (`runs_planned`: each crossing's straight run, its crossing and its deck, NaN for a ford) and, for a branch, at the
/// road it meets over its last metres; a dry bank by the water stays over it where the grade lets it.
#[allow(clippy::too_many_arguments)]
fn shape(land: &Relief, g: &Grid, lines: &mut [Line], li: usize, squares: &[([f32; 2], f32, f32)], runs_planned: &[(usize, usize, usize, f32)], hw: f32, fd: f32) {
    let cells: Vec<usize> = lines[li].pts.iter().map(|p| g.cell(*p).unwrap_or(0)).collect();
    let m = cells.len();
    let raw: Vec<f32> = cells.iter().map(|&i| land.hf[i]).collect();
    let t: Vec<f32> = (0..m)
        .map(|i| {
            let (a, z) = (i.saturating_sub(3), (i + 3).min(m - 1));
            raw[a..=z].iter().sum::<f32>() / (z - a + 1) as f32
        })
        .collect();
    let mut fixed = vec![f32::NAN; m];
    let mut held_pad = vec![false; m];
    for (k, p) in lines[li].pts.iter().enumerate() {
        if let Some(sq) = squares.iter().find(|q| dist(*p, q.0) <= q.1) {
            fixed[k] = sq.2;
            held_pad[k] = true;
        }
    }
    // each run over the water a ford at its deepest crossing's bed (never a dam); a bridge's deck replaces it later
    let mut runs = Vec::new();
    let mut k = 0;
    while k < m {
        if !wet(land, cells[k]) {
            k += 1;
            continue;
        }
        let mut z = k;
        while z + 1 < m && wet(land, cells[z + 1]) {
            z += 1;
        }
        // over a bridge's water its deck, from the first: the ramps climb to it at the class's grade
        let deck = runs_planned.iter().find(|r| r.0 <= z && r.1 >= k && !r.3.is_nan()).map(|r| r.3);
        let f = deck.unwrap_or_else(|| (k..=z).map(|q| (land.wt[cells[q]] - fd).max(1.0)).fold(f32::INFINITY, f32::min));
        fixed[k..=z].iter_mut().for_each(|x| *x = f);
        held_pad[k..=z].iter_mut().for_each(|x| *x = false);
        runs.push((k, z));
        k = z + 1;
    }
    // a branch's last metres on the road it meets: that road's height
    if let Some((host, _)) = lines[li].join {
        for k in (0..m).rev() {
            let p = lines[li].pts[k];
            let Some((hk, d)) = lines[host].pts.iter().enumerate().map(|(q, hp)| (q, dist(*hp, p))).min_by(|a, c| a.1.total_cmp(&c.1)) else { break };
            if d > hw + 1.0 {
                break;
            }
            fixed[k] = lines[host].h[hk];
            held_pad[k] = false;
        }
    }
    // T4: a pad gives up its edge where the next height held along the road (a ford's bed, a deck, the road met) lies
    // nearer than the class's grade allows: the road ramps into the place's yard instead of a step out of it. T8 (phase
    // 9): measured at `PAD_HOLD_K` of the class's grade, not the planning margin (`PROFILE_K`): between the two the
    // profile spreads the least grade that joins them, within the class, and the pad stays flat with the road at its
    // level (s2's trunk gave up its start's pad for 0.3 m over 170 m and crossed it 3 m under its level)
    let gk = lines[li].grade * PAD_HOLD_K;
    let cum: Vec<f32> = std::iter::once(0.0).chain(lines[li].pts.windows(2).scan(0.0, |s, w| {
        *s += dist(w[0], w[1]);
        Some(*s)
    })).collect();
    for _ in 0..m {
        let mut changed = false;
        for k in 0..m {
            if !held_pad[k] {
                continue;
            }
            for dir in [-1i32, 1] {
                let nk = k as i32 + dir;
                if nk < 0 || nk >= m as i32 || held_pad[nk as usize] {
                    continue;
                }
                // the pad's edge facing out: the next height held beyond
                let mut j = nk;
                while j >= 0 && j < m as i32 && fixed[j as usize].is_nan() {
                    j += dir;
                }
                if j < 0 || j >= m as i32 {
                    continue;
                }
                let j = j as usize;
                if (fixed[k] - fixed[j]).abs() > gk * (cum[j] - cum[k]).abs() + 0.05 {
                    fixed[k] = f32::NAN;
                    held_pad[k] = false;
                    changed = true;
                }
            }
        }
        if !changed {
            break;
        }
    }
    // a dry bank by the water stays over it where the grade lets it (a road cut lower lets the river in: by a ford it
    // is the ford's ramp)
    let floor: Vec<f32> = cells.iter().map(|&i| if !wet(land, i) && land.wt[i] >= 0.0 { land.wt[i] + 0.05 } else { f32::NEG_INFINITY }).collect();
    lines[li].h = profile(&t, lines[li].grade * PROFILE_K, &fixed, &floor);
    lines[li].fixed = fixed;
    lines[li].runs = runs;
}

/// One line as the section lays it: the stations left out (a bridge's deck), how much wider than the carriageway each
/// station's ground is laid (a ford's band and ramps), and the stations over a crossing's water.
struct Lay<'a> {
    l: &'a Line,
    skip: Vec<bool>,
    extra: Vec<f32>,
    cross: Vec<bool>,
}

/// The section of the roads (T4): each cell takes the nearest axis's height there; on the carriageway it is that
/// height, on the shoulder it blends into the ground over 2 to 4 m (`road_feather_*`, wider where the axis cuts or
/// fills more). The pads keep their ground. A ford's band and ramps are laid at the axis's height as wide as the line
/// asks (T5: low and wide, no funnel cut into the bank); the carriageway's edge where it runs into the water off a
/// crossing is a little embankment over it. Each line comes with the stations left out (a bridge's deck); `guard`
/// marks the cells left as they are, and the carriageway's cells are kept (`keep`) when given.
fn lay_section(land: &mut Relief, mask: &mut [u8], lines: &[Lay], pad: &[bool], b: &BuildCfg, guard: &dyn Fn(usize) -> bool, mut keep: Option<&mut [bool]>) -> Vec<(usize, f32)> {
    let n = land.n as i32;
    // T4 (road revision): each line's own carriageway, by its class
    let widest = lines.iter().map(|z| line_half(b, z.l)).fold(0.0f32, f32::max) + 0.5;
    let (fmin, fmax) = (b.road_feather_min as f32, b.road_feather_max.max(b.road_feather_min) as f32);
    let most = lines.iter().flat_map(|z| z.extra.iter()).fold(0.0f32, |a, x| a.max(*x));
    // T4 (road revision): a main road's scarps are planes at `road_scarp` (rise a metre), as far as `SCARP_REACH_M`
    let scarp = b.road_scarp.max(0.1) as f32;
    let wall_m = b.road_wall_m as f32;
    let has_main = lines.iter().any(|z| z.l.class == MAIN && z.l.hw > 0.0);
    let reach = widest + if has_main { fmax.max(SCARP_REACH_M) } else { fmax } + most;
    let fd = b.ford_depth as f32;
    let mut bd = vec![f32::INFINITY; (n * n) as usize];
    let mut bp = vec![0.0f32; (n * n) as usize];
    let mut bx = vec![0.0f32; (n * n) as usize];
    let mut bc = vec![false; (n * n) as usize];
    // the cells nearest a station left out stay as they are
    let mut bs = vec![false; (n * n) as usize];
    // which road and station each cell has, to tell a far stretch of the same road from the next segment
    let mut bw = vec![(usize::MAX, 0usize); (n * n) as usize];
    // the half width of the nearest line's carriageway, and the highest class whose carriageway holds the cell (T4:
    // the major road stays whole where the minor one meets it)
    let mut bh = vec![0.0f32; (n * n) as usize];
    // the nearest line is a main road (its scarps straight)
    let mut bm = vec![false; (n * n) as usize];
    let mut cls = vec![0u8; (n * n) as usize];
    let mut touched = Vec::new();
    for (li, Lay { l, skip, extra, cross }) in lines.iter().enumerate() {
        let hw = line_half(b, l) + 0.5;
        for k in 0..l.pts.len().saturating_sub(1) {
            let (a, c) = (l.pts[k], l.pts[k + 1]);
            let ab = [c[0] - a[0], c[1] - a[1]];
            let l2 = (ab[0] * ab[0] + ab[1] * ab[1]).max(1e-6);
            let x0 = (a[0].min(c[0]) - reach).floor() as i32;
            let x1 = (a[0].max(c[0]) + reach).ceil() as i32;
            let z0 = (a[1].min(c[1]) - reach).floor() as i32;
            let z1 = (a[1].max(c[1]) + reach).ceil() as i32;
            for z in z0.max(0)..=z1.min(n - 1) {
                for x in x0.max(0)..=x1.min(n - 1) {
                    let q = [x as f32 + 0.5, z as f32 + 0.5];
                    let t = (((q[0] - a[0]) * ab[0] + (q[1] - a[1]) * ab[1]) / l2).clamp(0.0, 1.0);
                    let d = dist(q, lerp2(a, c, t));
                    let i = (x + n * z) as usize;
                    let p = l.h[k] + (l.h[k + 1] - l.h[k]) * t;
                    // a cell on the carriageways of two stretches of one road (brushing past itself) is the higher
                    // stretch's: that one keeps its whole width, the lower meets it at its edge; at a junction of two
                    // roads the nearer axis's, as everywhere
                    let apart = bw[i].0 == li && bw[i].1.abs_diff(k) > SHARED_ST;
                    let better = if d <= hw && bd[i] <= bh[i] && apart { p > bp[i] } else { d < bd[i] };
                    if d <= hw && !skip[k] {
                        cls[i] = cls[i].max(l.class as u8 + 1);
                    }
                    if d <= reach && better {
                        if bd[i].is_infinite() {
                            touched.push(i);
                        }
                        bd[i] = d;
                        bp[i] = p;
                        bw[i] = (li, k);
                        bh[i] = hw;
                        bm[i] = l.class == MAIN && l.hw > 0.0;
                        bx[i] = extra[k] + (extra[k + 1] - extra[k]) * t;
                        bc[i] = cross[k] || cross[k + 1];
                        bs[i] = skip[k] || skip[k + 1];
                    }
                }
            }
        }
    }
    // the carriageway first, then the shoulders round it
    touched.sort_by(|&a, &c| bd[a].total_cmp(&bd[c]));
    let mut beds = Vec::new();
    for i in touched {
        if guard(i) || bs[i] {
            continue;
        }
        let (d, p, x, hw) = (bd[i], bp[i], bx[i], bh[i]);
        if d <= hw {
            mask[i] = mask[i].max(cls[i].max(1));
            if let Some(k) = keep.as_deref_mut() {
                k[i] = true;
            }
            // a pad keeps its ground but where its road ramps into it (`shape` gave up the pad's edge)
            if pad[i] && (p - land.hf[i]).abs() <= 0.05 {
                continue;
            }
            if wet(land, i) {
                beds.push((i, land.hf[i]));
            }
            // under the water the road's bed is the profile's, never deeper than a ford, over a crossing; where the
            // carriageway's edge runs into the water off one, a little embankment over it
            land.hf[i] = if !wet(land, i) {
                p
            } else if bc[i] {
                p.max((land.wt[i] - fd).max(1.0))
            } else {
                p.max(land.wt[i] + 0.05)
            };
            continue;
        }
        if (pad[i] && (p - land.hf[i]).abs() <= 0.05) || mask[i] != 0 {
            continue;
        }
        if d <= hw + x {
            // a ford's band and its ramps, as low as the axis
            if wet(land, i) {
                beds.push((i, land.hf[i]));
                land.hf[i] = p.max(1.0);
            } else {
                land.hf[i] = p;
            }
            if let Some(k) = keep.as_deref_mut() {
                k[i] = true;
            }
            continue;
        }
        let orig = land.hf[i];
        let mut nh = if bm[i] {
            // a main road's scarp: a plane from the carriageway's edge at `road_scarp`, cut down or built up to the land,
            // straight along a straight road (T4: the land gives way to the road)
            let e = d - hw - x;
            let lim = e * scarp;
            // where the land lies more than `road_wall_m` above or below the road, a retaining wall in its first metre
            // (its foot the lower of the two, its top the higher, a parapet over a fill: `kit::road_walls`), the land
            // past it as it was
            if wall_m > 0.0 && (orig - p).abs() > wall_m && !wet(land, i) {
                if e < 1.0 {
                    let top = if orig > p { orig } else { p + ROAD_PARAPET_M };
                    land.road_walls.push((i, orig.min(p), top));
                    land.hf[i] = orig.min(p);
                }
                continue;
            }
            if (orig - p).abs() <= lim || e >= SCARP_REACH_M {
                continue;
            }
            if orig > p { p + lim } else { p - lim }
        } else {
            let fw = (fmin + (orig - p).abs() * 0.5).min(fmax);
            let xs = (d - hw - x) / fw;
            if xs >= 1.0 {
                continue;
            }
            let w = xs * xs * (3.0 - 2.0 * xs);
            p + (orig - p) * w
        };
        if wet(land, i) && x <= 0.0 {
            nh = nh.min(orig);
        } else if land.wt[i] >= 0.0 && orig >= land.wt[i] + 0.05 {
            nh = nh.max(land.wt[i] + 0.05);
        }
        land.hf[i] = nh;
    }
    beds
}

/// A bridge's deck on the span `k` (src/world/bridges.rs; T5, phase 7 will own it): the road's profile laid again with
/// its stations under the deck (`half` metres either side of `mid` along the span's axis) held at `deck`, and its
/// section laid again off the deck, so the approaches climb to the deck at the road's grade. The carriageway's cells
/// are kept (`keep`); `guard` marks the cells left as they are.
#[allow(clippy::too_many_arguments)]
pub fn relay(land: &mut Relief, mask: &mut [u8], roads: &Roads, k: usize, mid: [f32; 2], half: f32, deck: f32, b: &BuildCfg, guard: &dyn Fn(usize) -> bool, keep: &mut [bool]) {
    let sp = roads.spans[k];
    let l = &roads.lines[sp.line];
    let along = |q: usize| (l.pts[q][0] - mid[0]) * sp.dir[0] + (l.pts[q][1] - mid[1]) * sp.dir[1];
    let m = l.pts.len();
    let on_deck: Vec<bool> = (0..m).map(|q| q >= sp.s0 && q <= sp.s1 && along(q).abs() <= half + 0.5).collect();
    // the ramps climb to the deck at the class's grade; the rest of the profile stays as it was, never lower (a road
    // laid again lower would sink under the water it kept clear of)
    let decks: Vec<usize> = (0..m).filter(|&q| on_deck[q]).collect();
    let g = l.grade * PROFILE_K;
    // the road as it lies now: its profile, or higher where another bridge's ramps already raised it (two bridges on
    // one road: the second's ramps never lay the first's lower again)
    let n = land.n;
    let now: Vec<f32> = (0..m)
        .map(|q| {
            let (x, z) = (l.pts[q][0].floor(), l.pts[q][1].floor());
            let i = (x >= 0.0 && z >= 0.0 && (x as usize) < n && (z as usize) < n).then(|| x as usize + n * z as usize);
            i.filter(|&i| mask[i] != 0).map_or(l.h[q], |i| l.h[q].max(land.hf[i]))
        })
        .collect();
    let h: Vec<f32> = (0..m)
        .map(|q| {
            if on_deck[q] {
                return deck;
            }
            let d = decks.iter().map(|&e| e.abs_diff(q)).min().unwrap_or(usize::MAX) as f32;
            now[q].max(deck - g * d)
        })
        .collect();
    // only the stations it raised are laid again (the rest of the section stays as `lay` left it: its embankments by the
    // water among them)
    let up: Vec<bool> = (0..m).map(|q| h[q] > now[q] + 1e-4).collect();
    let skip: Vec<bool> = (0..m).map(|q| on_deck[q] || !(up[q] || (q > 0 && up[q - 1]) || (q + 1 < m && up[q + 1]))).collect();
    let line = Line { h, ..l.clone() };
    let pad = vec![false; land.n * land.n];
    let hw = b.road_half_width as f32 + 2.0;
    // the cells under the deck stay as the bridge leaves them
    let under = |i: usize| {
        let (dx, dz) = ((i % n) as f32 + 0.5 - mid[0], (i / n) as f32 + 0.5 - mid[1]);
        (dx * sp.dir[0] + dz * sp.dir[1]).abs() <= half && (-dx * sp.dir[1] + dz * sp.dir[0]).abs() <= hw
    };
    let g2 = |i: usize| under(i) || guard(i);
    let _ = lay_section(land, mask, &[Lay { l: &line, skip, extra: vec![0.0; m], cross: vec![false; m] }], &pad, b, &g2, Some(keep));
}

impl Roads {
    /// The road cells that are a ford's way down into the water: within its band of the ford's axis and `b_feather`
    /// metres more (its shoulders), from `reach` metres before the water to as far after (`basins::hold` lets them go
    /// under the water's surface).
    #[must_use]
    pub fn ford_ways(&self, n: usize, reach: f32, b_feather: f32) -> Vec<bool> {
        let mut out = vec![false; n * n];
        for f in &self.fords {
            let d = [f.b[0] - f.a[0], f.b[1] - f.a[1]];
            let l = d[0].hypot(d[1]).max(1e-3);
            let u = [d[0] / l, d[1] / l];
            let (a, b) = ([f.a[0] - u[0] * reach, f.a[1] - u[1] * reach], [f.b[0] + u[0] * reach, f.b[1] + u[1] * reach]);
            // the band and its shoulders, feathered down to it
            let r = f.half_w + 1.5 + b_feather;
            let (x0, x1) = ((a[0].min(b[0]) - r).floor().max(0.0) as usize, ((a[0].max(b[0]) + r).ceil() as usize).min(n));
            let (z0, z1) = ((a[1].min(b[1]) - r).floor().max(0.0) as usize, ((a[1].max(b[1]) + r).ceil() as usize).min(n));
            for z in z0..z1 {
                for x in x0..x1 {
                    let q = [x as f32 + 0.5, z as f32 + 0.5];
                    let ab = [b[0] - a[0], b[1] - a[1]];
                    let t = (((q[0] - a[0]) * ab[0] + (q[1] - a[1]) * ab[1]) / (ab[0] * ab[0] + ab[1] * ab[1]).max(1e-6)).clamp(0.0, 1.0);
                    if (q[0] - a[0] - ab[0] * t).hypot(q[1] - a[1] - ab[1] * t) <= r && self.mask.get(x + n * z).is_some_and(|m| *m != 0) {
                        out[x + n * z] = true;
                    }
                }
            }
        }
        out
    }

    /// Each ford stretched along its line over the stations under water next to it: its ramp, where it runs under the
    /// water's surface (after `basins::hold`); then the fords of one line that touch merged into one, and a ford of no
    /// length left out (a canal's lip beside its crossing).
    pub fn refit_fords(&mut self, land: &Relief) {
        let n = land.n;
        let wet = |p: [f32; 2]| {
            let (x, z) = (p[0].floor(), p[1].floor());
            x >= 0.0 && z >= 0.0 && (x as usize) < n && (z as usize) < n && {
                let i = x as usize + n * z as usize;
                land.wt[i] >= 0.0 && land.hf[i] < land.wt[i]
            }
        };
        for f in &mut self.fords {
            let l = &self.lines[f.line];
            while f.w0 > 0 && wet(l.pts[f.w0 - 1]) {
                f.w0 -= 1;
            }
            while f.w1 + 1 < l.pts.len() && wet(l.pts[f.w1 + 1]) {
                f.w1 += 1;
            }
            (f.a, f.b) = (l.pts[f.w0], l.pts[f.w1]);
        }
        self.fords.sort_by_key(|f| (f.line, f.w0));
        let mut kept: Vec<Ford> = Vec::new();
        for f in self.fords.drain(..) {
            match kept.last_mut() {
                Some(k) if k.line == f.line && f.w0 <= k.w1 + FORD_JOIN_ST => {
                    k.w1 = k.w1.max(f.w1);
                    k.b = self.lines[k.line].pts[k.w1];
                    k.half_w = k.half_w.max(f.half_w);
                }
                _ => kept.push(f),
            }
        }
        kept.retain(|f| f.w1 > f.w0);
        self.fords = kept;
    }

    /// The crossings `spans` (their indices) wanted a bridge that did not fit (src/world/bridges.rs): each becomes a
    /// ford, declared on its axis, its line's profile laid again down to the ford's bed at the class's grade where it
    /// was held at the deck it did not get (`guard` marks the cells left as they are: the bridges'); the main road's
    /// count as the phase's failure (T5, T11).
    pub fn unbridged(&mut self, land: &mut Relief, spans: &[usize], b: &BuildCfg, guard: &dyn Fn(usize) -> bool) {
        let fd = b.ford_depth as f32;
        let n = land.n;
        for &k in spans {
            let Some(sp) = self.spans.get(k).copied() else { continue };
            // the run over the water: the ford's bed, its deepest crossing's
            let l = &self.lines[sp.line];
            let m = l.pts.len();
            let cell = |q: usize| (l.pts[q][0].floor().clamp(0.0, (n - 1) as f32) as usize) + n * (l.pts[q][1].floor().clamp(0.0, (n - 1) as f32) as usize);
            let (r0, r1) = l.runs.iter().copied().find(|r| r.0 <= sp.s1 && r.1 >= sp.s0).unwrap_or((sp.w0, sp.w1));
            // the water's own level about the run (a dry cell has none: the road held at the deck kept its own cells dry)
            let near = |q: usize| {
                let (cx, cz) = (cell(q) % n, cell(q) / n);
                let r = 6usize;
                (cz.saturating_sub(r)..=(cz + r).min(n - 1)).flat_map(move |z| (cx.saturating_sub(r)..=(cx + r).min(n - 1)).map(move |x| x + n * z))
            };
            let bed = (r0..=r1).flat_map(near).map(|i| land.wt[i]).filter(|&w| w >= 0.0).map(|w| (w - fd).max(1.0)).fold(f32::INFINITY, f32::min);
            if !bed.is_finite() {
                continue;
            }
            // off the ford the road stays above any other water it passed over (a pond on its embankment): water half a
            // metre over the crossing's own at least, never the crossing's river a little upstream (phase 7b: its bed
            // lifted over that left the ford a dry dam across the river)
            let floor: Vec<f32> = (0..m)
                .map(|q| {
                    if (r0..=r1).contains(&q) {
                        return f32::NEG_INFINITY;
                    }
                    let (cx, cz) = (cell(q) % n, cell(q) / n);
                    let r = 7usize;
                    let w = (cz.saturating_sub(r)..=(cz + r).min(n - 1)).flat_map(|z| (cx.saturating_sub(r)..=(cx + r).min(n - 1)).map(move |x| x + n * z)).map(|i| land.wt[i]).fold(f32::NEG_INFINITY, f32::max);
                    if w >= 0.0 && w > bed + fd + OTHER_WATER_M { w + 0.05 } else { f32::NEG_INFINITY }
                })
                .collect();
            // the bed as low as the water asks, raised a quarter metre at a time while the grade from it would take the
            // road under that other water (never above where the run was held)
            let top = (r0..=r1).map(|q| l.h[q]).fold(bed, f32::max);
            let mut lift = bed;
            let (h, fixed) = loop {
                let mut fixed = l.fixed.clone();
                fixed.resize(m, f32::NAN);
                fixed[r0..=r1].iter_mut().for_each(|x| *x = lift);
                let h = profile(&l.h, l.grade * PROFILE_K, &fixed, &floor);
                if lift >= top || (0..m).all(|q| h[q] >= floor[q] - 1e-3) {
                    break (h, fixed);
                }
                lift = (lift + 0.25).min(top);
            };
            let moved: Vec<bool> = (0..m).map(|q| (h[q] - l.h[q]).abs() > 1e-4).collect();
            let skip: Vec<bool> = (0..m).map(|q| !(moved[q] || (q > 0 && moved[q - 1]) || (q + 1 < m && moved[q + 1]))).collect();
            let cross: Vec<bool> = (0..m).map(|q| q >= r0 && q <= r1).collect();
            let line = Line { h, fixed, ..l.clone() };
            let pad = vec![false; n * n];
            let beds = lay_section(land, &mut self.mask, &[Lay { l: &line, skip, extra: vec![0.0; m], cross }], &pad, b, guard, None);
            self.beds.extend(beds);
            self.lines[sp.line] = line;
            let l = &self.lines[sp.line];
            let (a, z) = (l.pts[r0], l.pts[r1]);
            self.fords.push(Ford { line: sp.line, w0: r0, w1: r1, a, b: z, half_w: line_half(b, l) + 0.5, depth_m: fd });
            land.crossings.push(Crossing { at: lerp2(a, z, 0.5), depth_m: fd, stream: None, bridge: false });
            if l.class == MAIN {
                self.stats.trunk_unbridged += 1;
            }
        }
    }
}

/// The river's bed back under a bridge's deck, `half` metres either side of `mid` along `dir` and `hw` across: what the
/// road laid over the water there is the bridge's now (src/world/bridges.rs, before it measures its span and raises
/// its piers).
pub fn give_bed(land: &mut Relief, roads: &Roads, mid: [f32; 2], dir: [f32; 2], half: f32, hw: f32) {
    let n = land.n;
    for &(i, h) in &roads.beds {
        let (dx, dz) = ((i % n) as f32 + 0.5 - mid[0], (i / n) as f32 + 0.5 - mid[1]);
        // every cell the road laid over the water there, a ford's bed or a bridge's road held at its deck
        if (dx * dir[0] + dz * dir[1]).abs() <= half && (-dx * dir[1] + dz * dir[0]).abs() <= hw {
            land.hf[i] = h;
        }
    }
}

/// The cells of the streams' beds and banks (map redesign, phase 1): each point of a stream's course with its half
/// width and 2 m of bank.
fn stream_cells(land: &Relief) -> Vec<bool> {
    let n = land.n as i32;
    let mut m = vec![false; land.n * land.n];
    for s in &land.streams {
        for (j, p) in s.line.iter().enumerate() {
            let r = s.half_w.get(j).copied().unwrap_or(1.0) + 2.0;
            let ri = r.ceil() as i32;
            let (cx, cz) = (p[0].floor() as i32, p[1].floor() as i32);
            for z in (cz - ri).max(0)..=(cz + ri).min(n - 1) {
                for x in (cx - ri).max(0)..=(cx + ri).min(n - 1) {
                    if (x as f32 + 0.5 - p[0]).hypot(z as f32 + 0.5 - p[1]) <= r {
                        m[(x + n * z) as usize] = true;
                    }
                }
            }
        }
    }
    m
}

/// Map rule M4b (js `relaxRoads`, without bridges), what is left of it under the profiles (T4): a ford's bed holds
/// the road beside it as a floor dropping 1 m every 2 cells, and the 3 cells of shoulder either side are fitted ring
/// by ring within 1 m of the cells nearer the road. A site's pad is never touched. The steps along the roads are the
/// profiles' own: the old cut of every step above 1 m ran across the roads beside it into stairs.
fn relax(land: &mut Relief, road: &[u8], sites: &[Site]) {
    let n = land.n;
    let ni = n as i32;
    let pad = pad_cells(n, sites);
    let mut near = vec![255u8; n * n];
    let mut q: Vec<usize> = Vec::new();
    for i in 0..n * n {
        if road[i] != 0 {
            near[i] = 0;
            q.push(i);
        }
    }
    let mut k = 0;
    while k < q.len() {
        let i = q[k];
        k += 1;
        if near[i] >= 3 {
            continue;
        }
        let (x, z) = ((i % n) as i32, (i / n) as i32);
        for (a, b) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            let (xx, zz) = (x + a, z + b);
            if xx < 0 || zz < 0 || xx >= ni || zz >= ni {
                continue;
            }
            let j = (xx + ni * zz) as usize;
            if near[j] == 255 {
                near[j] = near[i] + 1;
                q.push(j);
            }
        }
    }
    let cells: Vec<usize> = (0..n * n).filter(|&i| near[i] == 0).collect();
    let nb2: Vec<Vec<usize>> = cells
        .iter()
        .map(|&i| {
            let (x, z) = ((i % n) as i32, (i / n) as i32);
            let mut o = Vec::new();
            for b in -2..=2 {
                for a in -2..=2 {
                    if a == 0 && b == 0 {
                        continue;
                    }
                    let (xx, zz) = (x + a, z + b);
                    if xx >= 0 && zz >= 0 && xx < ni && zz < ni && near[(xx + ni * zz) as usize] == 0 {
                        o.push((xx + ni * zz) as usize);
                    }
                }
            }
            o
        })
        .collect();
    // the cells under a river's or a lake's water: the floor below reaches into a ford only as high as 0.1 m under its
    // surface, so a road down to a ford never dams the water (a stream gives way to the road instead, a weir over its
    // ford: lay's last step)
    let brook = stream_cells(land);
    let water: Vec<bool> = (0..n * n).map(|i| wet(land, i) && !brook[i]).collect();
    let cap: Vec<f32> = (0..n * n).map(|i| if water[i] { land.wt[i] - 0.1 } else { f32::INFINITY }).collect();
    let hi = &mut land.hf;
    // 1. a ford's bed is a floor that drops 1 every 2 cells along the road (a pad holds none any more: the profiles
    // meet it at its height, and a pad beside another road would raise that road into a ramp)
    let mut lb = vec![0.0f32; n * n];
    for &i in &cells {
        lb[i] = if water[i] { hi[i] } else { 0.0 };
    }
    for _ in 0..200 {
        let mut ch = false;
        for (ci, &i) in cells.iter().enumerate() {
            for &j in &nb2[ci] {
                let v = (lb[i] - 1.0).min(cap[j]);
                if !pad[j] && v > lb[j] {
                    lb[j] = v;
                    ch = true;
                }
            }
        }
        if !ch {
            break;
        }
    }
    // ... and gives way near a ford: no road cell is held higher than the ford's highest bed and 1 a step of 2 cells
    // from it, the grade the steps below keep, so a pad near the water never holds the road up into a cliff over it
    let mut top = cap.clone();
    for _ in 0..200 {
        let mut ch = false;
        for (ci, &i) in cells.iter().enumerate() {
            for &j in &nb2[ci] {
                if top[i] + 1.0 < top[j] {
                    top[j] = top[i] + 1.0;
                    ch = true;
                }
            }
        }
        if !ch {
            break;
        }
    }
    for &i in &cells {
        if !pad[i] {
            lb[i] = lb[i].min(top[i]);
        }
    }
    for &i in &cells {
        if !pad[i] && hi[i] < lb[i] {
            hi[i] = lb[i];
        }
    }
    // 2. (the road's steps are its profiles' since phase 6: the old cut of every step above 1 within 2 cells ran on
    // across the roads beside it, a pad or a lower road beside the trunk cutting the trunk into stairs)
    // 3. the shoulders, ring by ring outward, keep within 1 of every cell nearer the road
    for r in 1..=3u8 {
        for i in 0..n * n {
            if near[i] != r || pad[i] {
                continue;
            }
            let (x, z) = ((i % n) as i32, (i / n) as i32);
            let (mut mn, mut mx) = (f32::INFINITY, f32::NEG_INFINITY);
            for (a, b) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                let (xx, zz) = (x + a, z + b);
                if xx < 0 || zz < 0 || xx >= ni || zz >= ni {
                    continue;
                }
                let j = (xx + ni * zz) as usize;
                if near[j] == r - 1 {
                    mn = mn.min(hi[j]);
                    mx = mx.max(hi[j]);
                }
            }
            let mut v = hi[i];
            if v > mn + 1.0 {
                v = mn + 1.0;
            }
            if v < mx - 1.0 && !water[i] {
                v = mx - 1.0;
            }
            hi[i] = v;
        }
    }
}

/// The cells the hollows leave dry: the roads and the sites' pads with 2 m round them (js `wgBasins` reads both); a
/// lake the road runs through stays dry, as in the JS.
pub fn keep_dry(n: usize, roads: &Roads, sites: &[Site]) -> Vec<u8> {
    let mut m = roads.mask.clone();
    if m.len() != n * n {
        m = vec![0; n * n];
    }
    let ni = n as i32;
    for s in sites {
        let r = s.pad_r() + 2;
        for dz in -r..=r {
            for dx in -r..=r {
                let (x, z) = (s.x + dx, s.z + dz);
                if x >= 0 && z >= 0 && x < ni && z < ni {
                    m[(x + ni * z) as usize] = 1;
                }
            }
        }
    }
    m
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_profile_keeps_its_grade_and_its_fixed_heights() {
        // Arrange: a 6 m step in the ground over 40 stations, the first one held at 0
        let t: Vec<f32> = (0..40).map(|i| if i < 20 { 0.0 } else { 6.0 }).collect();
        let mut fixed = vec![f32::NAN; 40];
        fixed[0] = 0.0;
        // Act
        let p = profile(&t, 0.1, &fixed, &[f32::NEG_INFINITY; 40]);
        // Assert: within the grade from station to station, held where fixed, the step cut and filled
        assert!(p.windows(2).all(|w| (w[1] - w[0]).abs() <= 0.1 + 1e-4), "{p:?}");
        assert!(p[0].abs() < 1e-6);
        assert!(p[19] > 0.5 && p[20] < 5.5, "the step's middle is cut and filled: {} {}", p[19], p[20]);
    }

    #[test]
    fn two_fixed_heights_too_far_apart_share_the_least_grade_evenly() {
        // Arrange: held at 10 at station 0 and at 0 at station 50, 20 % between them where 10 % is the grade
        let t = vec![5.0f32; 61];
        let mut fixed = vec![f32::NAN; 61];
        fixed[0] = 10.0;
        fixed[50] = 0.0;
        // Act
        let p = profile(&t, 0.1, &fixed, &[f32::NEG_INFINITY; 61]);
        // Assert: no step steeper than 20 % between them, none steeper than 10 % past them
        assert!(p[..=50].windows(2).all(|w| (w[1] - w[0]).abs() <= 0.2 + 1e-3), "{p:?}");
        assert!(p[50..].windows(2).all(|w| (w[1] - w[0]).abs() <= 0.1 + 1e-4), "{p:?}");
    }

    #[test]
    fn a_floor_by_a_ford_gives_way_to_the_grade() {
        // Arrange: flat ground at 1, a ford held at 0 at station 10, a floor of 1 on every other station
        let t = vec![1.0f32; 21];
        let mut fixed = vec![f32::NAN; 21];
        fixed[10] = 0.0;
        let floor: Vec<f32> = (0..21).map(|i| if i == 10 { f32::NEG_INFINITY } else { 1.0 }).collect();
        // Act
        let p = profile(&t, 0.1, &fixed, &floor);
        // Assert: no step anywhere, the ford held, the floor reached as soon as the grade allows
        assert!(p.windows(2).all(|w| (w[1] - w[0]).abs() <= 0.1 + 1e-4), "{p:?}");
        assert!(p[10].abs() < 1e-6 && (p[0] - 1.0).abs() < 1e-4 && (p[20] - 1.0).abs() < 1e-4, "{p:?}");
    }

    #[test]
    fn a_turn_between_two_of_the_sixteen_directions_is_their_angle() {
        // Arrange, act, assert: east to north-east 45, east to the knight's step 26.6, back 180, none from the start
        assert!((turn_deg(0, 2) - 45.0).abs() < 1e-3);
        assert!((turn_deg(0, 1) - 26.565).abs() < 1e-2);
        assert!((turn_deg(0, 8) - 180.0).abs() < 1e-3);
        assert!(turn_deg(NO_DIR, 5).abs() < 1e-6);
    }

    /// A 64 m flat land at 5 m with a river 8 m wide along z through x = 32, slanting `skew` metres of x a metre of z.
    fn river_grid(skew: f32) -> Grid {
        let n = 64usize;
        let mut wet = vec![false; n * n];
        for z in 0..n {
            for x in 0..n {
                let mid = 32.0 + (z as f32 + 0.5 - 32.0) * skew;
                wet[x + n * z] = (x as f32 + 0.5 - mid).abs() < 4.0;
            }
        }
        let riv = wet.clone();
        let h: Vec<f32> = wet.iter().map(|w| if *w { 3.0 } else { 5.0 }).collect();
        Grid::from_parts(n, h, wet, riv, 2.0)
    }

    fn cfg() -> BuildCfg {
        BuildCfg { road_span_straight: 6.0, road_span_bank: 0.25, road_span_k: 4.0, bridge_steel_max: 30.0, ..Default::default() }
    }

    #[test]
    fn a_crossing_runs_square_across_a_straight_river_and_never_slantwise() {
        // Arrange
        let g = river_grid(0.0);
        // Act
        let p = portals(&g, &cfg(), 3.0);
        // Assert: crossings, all along x (direction 0 or 8), none along the river or at 45 degrees
        assert!(!p.is_empty(), "a crossing over a straight river");
        assert!(p.iter().all(|q| q.dir == 0 || q.dir == 8), "{:?}", p.iter().map(|q| q.dir).collect::<Vec<_>>());
        assert!(p.iter().all(|q| q.river));
    }

    #[test]
    fn a_river_slanting_past_the_tolerance_is_never_crossed_along_x() {
        // Arrange: the river turned about 39 degrees off z, so a crossing along x would be 39 degrees off square
        let g = river_grid(0.8);
        // Act
        let p = portals(&g, &cfg(), 3.0);
        // Assert
        assert!(p.iter().all(|q| q.dir != 0 && q.dir != 8), "{:?}", p.iter().map(|q| q.dir).collect::<Vec<_>>());
    }

    #[test]
    fn a_canals_towpath_stepping_down_to_its_wall_is_a_stable_bank() {
        // Arrange: a straight channel 8 m wide, a towpath 3 m wide 0.8 m under the plain on each side (2 m of it 0.4
        // a metre: past the old 0.25, within 2.5 times it), the plain flat beyond
        let n = 64usize;
        let mut wet = vec![false; n * n];
        let mut h = vec![6.0f32; n * n];
        for z in 0..n {
            for x in 0..n {
                let d = (x as f32 + 0.5 - 32.0).abs();
                let i = x + n * z;
                wet[i] = d < 4.0;
                h[i] = if d < 4.0 { 3.0 } else if d < 7.0 { 5.2 } else { 6.0 };
            }
        }
        let g = Grid::from_parts(n, h, wet, vec![false; n * n], 2.0);
        // Act
        let p = portals(&g, &cfg(), 3.0);
        // Assert: crossings over it, square to it
        assert!(!p.is_empty(), "a crossing over a canal");
        assert!(p.iter().all(|q| q.dir == 0 || q.dir == 8));
    }

    #[test]
    fn a_crossing_s_skew_is_its_angle_to_the_shortest_way_over_a_straight_channel() {
        // Arrange: a channel 8 m wide running along z (its square way along x): the water along `e` is 8 / |e.x| long
        let len = |e: [f32; 2]| (e[0].abs() > 0.05).then(|| 8.0 / e[0].abs());
        let at = |deg: f32| {
            let (s, c) = deg.to_radians().sin_cos();
            [c, s]
        };
        // Act, Assert: square, 15 and 30 degrees off, each within a step of the scan
        assert!(skew(&len, at(0.0)) <= 2.5);
        assert!((skew(&len, at(15.0)) - 15.0).abs() <= 2.5);
        assert!((skew(&len, at(-30.0)) - 30.0).abs() <= 2.5);
        assert!(skew(&len, at(30.0)) > SQUARE_DEG - 2.5, "30 degrees off is never taken");
    }

    #[test]
    fn the_steepest_stretch_of_a_profile_is_read_over_four_metres() {
        // Arrange: 20 stations a metre apart, flat but for a rise of 1.2 m over two of them
        let pts: Vec<[f32; 2]> = (0..20).map(|k| [k as f32, 0.0]).collect();
        let h: Vec<f32> = (0..20).map(|k| if k < 10 { 0.0 } else if k < 12 { 0.6 * (k - 9) as f32 } else { 1.2 }).collect();
        let l = Line { pts, h, ..Default::default() };
        // Act
        let s = steepest(&l);
        // Assert: the 1.2 m read over 4 m, not over the 2 it took
        assert!((s - 0.3).abs() < 1e-4, "{s}");
    }

    #[test]
    fn a_way_brushing_past_itself_or_running_beside_another_road_counts_as_doubled() {
        // Arrange: on flat dry ground (2 m nodes) a loop out 16 m, across 8 m and back past its start 6 m off it; and a
        // straight way 40 m long, 8 m beside a road laid along it
        let g = Grid::from_parts(64, vec![5.0; 64 * 64], vec![false; 64 * 64], vec![false; 64 * 64], 2.0);
        let node = |x: usize, z: usize| Step::Node(x + 32 * z);
        let mut lp: Vec<Step> = (2..=10).map(|x| node(x, 5)).collect();
        lp.extend((6..=9).map(|z| node(10, z)));
        lp.extend((3..10).rev().map(|x| node(x, 8)));
        let beside: Vec<Step> = (2..=22).map(|x| node(x, 9)).collect();
        let mut road = vec![false; 32 * 32];
        (0..32).for_each(|x| road[x + 32 * 5] = true);
        let d = node_dist(&g, &road, 1.0);
        // Act
        let (m_loop, hit) = doubled(&g, &[], &lp, 15.0, None);
        let (m_beside, _) = doubled(&g, &[], &beside, 15.0, Some((&d, 15.0)));
        let (m_alone, _) = doubled(&g, &[], &beside, 15.0, None);
        // Assert
        assert!(m_loop >= TOUCH_COST, "the loop brushes past itself: {m_loop}");
        assert!(!hit.is_empty());
        assert!(m_beside > ALONG_M, "the way beside the road: {m_beside}");
        assert!(m_alone.abs() < 1e-6, "the same way with no road beside it: {m_alone}");
    }

    #[test]
    fn a_way_coming_back_alongside_itself_is_doubled_and_a_straight_one_is_not() {
        // Arrange: on flat dry ground, a way out along x and back 10 m beside itself, and a straight one
        let g = Grid::from_parts(64, vec![5.0; 64 * 64], vec![false; 64 * 64], vec![false; 64 * 64], 2.0);
        let node = |x: usize, z: usize| Step::Node(x + 32 * z);
        let mut back: Vec<Step> = (1..=24).map(|x| node(x, 5)).collect();
        back.extend((6..=10).map(|z| node(24, z)));
        back.extend((1..24).rev().map(|x| node(x, 10)));
        let straight: Vec<Step> = (1..=30).map(|x| node(x, 5)).collect();
        // Act
        let (m_back, hit) = doubled(&g, &[], &back, 15.0, None);
        let (m_straight, _) = doubled(&g, &[], &straight, 15.0, None);
        // Assert: its two legs doubled, from the turn on
        assert!(m_back > 30.0, "{m_back}");
        assert!(!hit.is_empty());
        assert!(m_straight.abs() < 1e-6, "{m_straight}");
    }
}
