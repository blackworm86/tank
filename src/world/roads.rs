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
//! - **The crossings** (T5). Water is never waded: a road crosses it on a span, straight along one of the four axes,
//!   the water square to it within 22.5 degrees (the shortest of the crossings 45 degrees either way), the channel
//!   straight (the crossings 4 and 8 m to each side as long and in line), the banks stable (`road_span_straight` metres
//!   of dry approach on each side, no steeper than `road_span_bank`). The trunk's crossing of the river pays
//!   `road_span_ford_k` unless a river ford lies `bridge_ford_min`..`max` off it (B8 v2: a blown bridge leaves a way
//!   across). Until phase 7 a span is a ford at its deepest crossing's bed, `ford_depth` under the water; the river's
//!   bridge stands on the trunk's span (src/world/bridges.rs), gives the river its bed back under its deck and lays the
//!   approaches again at the deck ([`relay`]).
//! - **The laying** (T4). First the profile along the axis: the terrain (smoothed over 7 m) between its upper and
//!   lower envelopes at the class's grade, the middle of the two (as much cut as fill), held at the pads' levels, the
//!   fords' beds and the junctions' heights. Then the section: the carriageway `2 road_half_width + 1` metres wide at
//!   the profile's height, its shoulders blending into the ground over `road_feather_min`..`road_feather_max` metres
//!   (wider where the axis cuts or fills more): never column by column.

use std::{cmp::Ordering, collections::BinaryHeap};

use super::{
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
    /// The steepest it climbs along its axis (its class's).
    pub grade: f32,
    /// The trunk.
    pub trunk: bool,
    /// Where it ends on another road: that road and its station.
    pub join: Option<(usize, usize)>,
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
    /// The crossings of water.
    pub spans: Vec<Span>,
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
/// The profile is laid at this share of its class's grade: on the 1 m cells, off the axis's stations, it reads a little
/// steeper.
const PROFILE_K: f32 = 0.9;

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
    mid: [f32; 2],
    river: bool,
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
    let rot = |e: [f32; 2], deg: f32| {
        let (s, c) = deg.to_radians().sin_cos();
        [e[0] * c - e[1] * s, e[0] * s + e[1] * c]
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
            // square: the crossing along the axis no longer than those 45 degrees either way
            let m = at(t0 + w / 2.0 - 0.25);
            let Some((lw, _)) = cross(m, e) else { continue };
            let lp = cross(m, rot(e, 45.0)).map_or(f32::INFINITY, |x| x.0);
            let lm = cross(m, rot(e, -45.0)).map_or(f32::INFINITY, |x| x.0);
            if lw > lp.min(lm) + 0.75 {
                continue;
            }
            // straight: the crossings 4 and 8 m to each side as long and in line
            let pe = [-e[1], e[0]];
            for o in [-8.0f32, -4.0, 4.0, 8.0] {
                match cross([m[0] + pe[0] * o, m[1] + pe[1] * o], e) {
                    Some((l, off)) if (l - lw).abs() <= 0.35 * lw + 2.0 && off.abs() <= 0.3 * lw + 2.0 => {}
                    _ => continue 'dirs,
                }
            }
            // stable banks: the approaches gentle, and dry to the road's edge and a metre past it
            for (s0, s1) in [(t0 - a, t0 - 1.5), (t1 + 1.0, t1 + a)] {
                let mut s = s0;
                while s + 2.0 <= s1 + 0.01 {
                    if (g.hraw(at(s + 2.0)) - g.hraw(at(s))).abs() / 2.0 > bank {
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
            out.push(Portal { from: u, to: v, dir: k, len: tv, cost: tv + b.road_span_k as f32 * w, mid: m, river });
        }
    }
    out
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
    /// The metres from each node to the roads laid, for a branch (no parallel roads).
    near: Option<&'a [f32]>,
    /// The class's grade.
    gmax: f32,
    /// The steepest ground it takes (infinite: any).
    hard: f32,
    /// It may wade (the trunk's search unbounded).
    wade: bool,
    /// Each crossing's extra cost (the trunk's river crossing far from a ford).
    extra: &'a [f32],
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
    let (near_m, near_k, span_k) = (b.road_near as f32, b.road_near_k as f32, b.road_span_k as f32);
    let near_cost = |v: usize, l: f32| ask.near.map_or(0.0, |nr| if near_m > 0.0 { near_k * l * (1.0 - nr[v] / near_m).max(0.0) } else { 0.0 });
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
            if tdeg > MAX_TURN_DEG {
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
            let c = l * (1.0 + slope_k * q * q) + earth_k * (gr - ask.gmax).max(0.0) * l + turn_k * (tdeg / 45.0).powi(2) + span_k * 4.0 * wl + near_cost(v, l);
            moves.push((v, k, c, u32::MAX));
        }
        for &pi in &by_from[u] {
            let p = &ports[pi];
            let tdeg = turns[d * 16 + p.dir];
            if tdeg > MAX_TURN_DEG || ask.blocked[p.to] {
                continue;
            }
            let c = p.cost + ask.extra[pi] + turn_k * (tdeg / 45.0).powi(2) + near_cost(p.to, p.len);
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
fn axis(g: &Grid, ports: &[Portal], steps: &[Step], head: Option<[f32; 2]>, tail: Option<[f32; 2]>) -> (Vec<[f32; 2]>, Vec<Run>) {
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
            let mut piece: Vec<[f32; 2]> = v[i..=j].iter().map(|p| p.0).collect();
            for _ in 0..2 {
                let mut out = vec![piece[0]];
                for w in piece.windows(2) {
                    out.push(lerp2(w[0], w[1], 0.25));
                    out.push(lerp2(w[0], w[1], 0.75));
                }
                out.push(piece[piece.len() - 1]);
                piece = out;
            }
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

/// The sites' pads at their levels, each with a skirt ramping 1 a cell into the land (M9): its slope's corners round,
/// its width wandering (nature curved); the pad itself, a work, keeps its square (phase 9 feathers it).
fn lay_pads(land: &mut Relief, sites: &[Site]) {
    let ni = land.n as i32;
    for s in sites {
        let (r, kk) = (s.pad_r(), 9);
        let g = s.g as f32;
        for dz in -r - kk..=r + kk {
            for dx in -r - kk..=r + kk {
                let (x, z) = (s.x + dx, s.z + dz);
                if x < 0 || z < 0 || x >= ni || z >= ni {
                    continue;
                }
                let i = (x + ni * z) as usize;
                let (ex, ez) = ((dx.abs() - r).max(0) as f32, (dz.abs() - r).max(0) as f32);
                let k = 0.6 + 0.9 * super::noise::vnoise(f64::from(x) / 6.0, f64::from(z) / 6.0, 401) as f32;
                let d = if ex == 0.0 && ez == 0.0 { 0.0 } else { ex.hypot(ez) * k };
                let h = &mut land.hf[i];
                if d <= 0.0 {
                    *h = g;
                } else if *h > g + d {
                    *h = g + d;
                } else if *h < g - d && land.wt[i] < 0.0 {
                    // the skirt fills dry ground only: a river's or a lake's bed beside a pad stays under its water
                    *h = g - d;
                }
            }
        }
    }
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
    let mut by_from = vec![Vec::new(); nodes];
    for (k, p) in ports.iter().enumerate() {
        by_from[p.from].push(k);
    }
    let wild = land.spec.layout.as_ref().is_some_and(|l| l.road_class == 0);
    let grade = |c: u32| match c {
        MAIN => b.road_grade_main,
        ROAD => b.road_grade_road,
        _ => b.road_grade_track,
    } as f32;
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
    // the trunk's crossing of the river far from the river's fords pays (B8 v2)
    let fords: Vec<[f32; 2]> = land.crossings.iter().filter(|c| c.stream.is_none() && !c.bridge).map(|c| c.at).collect();
    let (fmin, fmax) = (b.bridge_ford_min as f32, b.bridge_ford_max as f32);
    let extra_trunk: Vec<f32> = ports
        .iter()
        .map(|p| {
            let nf = fords.iter().map(|f| dist(*f, p.mid)).fold(f32::INFINITY, f32::min);
            if p.river && !fords.is_empty() && !(fmin..=fmax).contains(&nf) { b.road_span_ford_k as f32 } else { 0.0 }
        })
        .collect();
    let src = [g.node_of(centre(&s0))];
    let mut ask = Ask { blocked: &blocked, goal: &goal, heur: &heur, near: None, gmax: grade(trunk_class), hard: b.road_grade_hard as f32, wade: false, extra: &extra_trunk };
    let mut found = search(&g, &ports, &by_from, &src, &ask, b);
    if found.is_none() {
        // T4: a trunk that fails fails the phase (T11 counts it); it is laid all the same, unbounded, so the map plays
        roads.stats.trunk_failed = 1;
        ask.hard = f32::INFINITY;
        ask.wade = true;
        found = search(&g, &ports, &by_from, &src, &ask, b);
    }
    let Some(steps) = found else { return roads };
    let mut lines: Vec<Line> = Vec::new();
    let mut spans: Vec<(usize, usize, usize, usize)> = Vec::new(); // line, first station, last station, crossing
    let (pts, runs) = axis(&g, &ports, &steps, Some(centre(&s0)), Some(target));
    spans.extend(runs.iter().map(|r| (0, r.0, r.1, r.2)));
    lines.push(Line { pts, class: trunk_class, grade: grade(trunk_class), trunk: true, ..Default::default() });
    let mut laid = vec![false; n * n];
    let fd = b.ford_depth as f32;
    let squares: Vec<([f32; 2], f32, f32)> = sites.iter().map(|s| (centre(s), s.pad_r() as f32 + 0.5, s.g as f32)).collect();
    shape(land, &g, &mut lines, 0, &squares, hw, fd);
    mark(&mut laid, ni, &lines[0], hw);
    // the branches, to the places nearest the trunk first
    let branch_class = if wild { TRACK } else { ROAD };
    let mut dests: Vec<usize> = (0..sites.len()).filter(|&k| k != si && k != ei).collect();
    let to_trunk = |s: &Site| lines[0].pts.iter().map(|p| dist(*p, centre(s))).fold(f32::INFINITY, f32::min);
    dests.sort_by(|&a, &c| to_trunk(&sites[a]).total_cmp(&to_trunk(&sites[c])));
    let no_extra = vec![0.0; ports.len()];
    for di in dests {
        let s = sites[di];
        // the goal: a node on a road laid, off every pad and off the crossings' straight runs (T5: no side road)
        let mut off = vec![false; n * n];
        let r = (hw + 6.0).ceil() as i32;
        for &(li, a, z, _) in &spans {
            // the straight run and the ramps beyond it, where a bridge's approaches climb (P4, P5)
            let (a, z) = (a.saturating_sub(APPROACH_ST), (z + APPROACH_ST).min(lines[li].pts.len() - 1));
            for p in &lines[li].pts[a..=z.max(a)] {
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
        let road_node: Vec<bool> = (0..nodes).map(|u| g.cell(g.c(u)).is_some_and(|i| laid[i])).collect();
        let mut goal: Vec<bool> = (0..nodes).map(|u| road_node[u] && g.cell(g.c(u)).is_some_and(|i| !off[i] && !pad[i]) && !sites.iter().any(|o| near_pad(o, 0.0, u))).collect();
        // ... and one the branch can climb to from the pad at its grade, as the crow flies at least
        let (sc, sr) = (centre(&s), s.pad_r() as f32 + 0.5);
        let reach: Vec<bool> = (0..nodes)
            .map(|u| {
                if !goal[u] {
                    return false;
                }
                let c = g.c(u);
                let d = ((c[0] - sc[0]).abs() - sr).max(0.0).hypot(((c[1] - sc[1]).abs() - sr).max(0.0));
                let hh = lines.iter().flat_map(|l| l.pts.iter().zip(&l.h)).min_by(|a, z| dist(*a.0, c).total_cmp(&dist(*z.0, c))).map_or(s.g as f32, |x| *x.1);
                (hh - s.g as f32).abs() <= grade(branch_class) * PROFILE_K * d
            })
            .collect();
        if reach.iter().any(|x| *x) {
            goal = reach;
        }
        let mut blocked = vec![false; nodes];
        for (k, o) in sites.iter().enumerate() {
            let cl = if k == di { -0.5 } else { clear };
            for (u, bl) in blocked.iter_mut().enumerate() {
                *bl |= near_pad(o, cl, u);
            }
        }
        // from the pad's edge: the nodes 1 to 4 m off its square
        let sources: Vec<usize> = (0..nodes).filter(|&u| near_pad(&s, 2.5, u) && !near_pad(&s, 0.5, u) && g.inside(u) && g.cell(g.c(u)).is_some_and(|i| !g.wet[i]) && !blocked[u]).collect();
        if !goal.iter().any(|x| *x) || sources.is_empty() {
            roads.stats.branches_failed += 1;
            continue;
        }
        let to_goal = node_dist(&g, &goal, 0.92);
        let near = node_dist(&g, &road_node, 1.0);
        let heur = |u: usize| to_goal[u];
        let ask = Ask { blocked: &blocked, goal: &goal, heur: &heur, near: Some(&near), gmax: grade(branch_class), hard: b.road_grade_hard as f32, wade: false, extra: &no_extra };
        let Some(steps) = search(&g, &ports, &by_from, &sources, &ask, b) else {
            roads.stats.branches_failed += 1;
            continue;
        };
        // its end: the nearest station of the road it meets
        let Some(&Step::Node(last)) = steps.last() else { continue };
        let lc = g.c(last);
        let (host, hk) = lines
            .iter()
            .enumerate()
            .flat_map(|(li, l)| l.pts.iter().enumerate().map(move |(k, p)| (li, k, dist(*p, lc))))
            .min_by(|a, c| a.2.total_cmp(&c.2))
            .map_or((0, 0), |(li, k, _)| (li, k));
        let tail = lines[host].pts[hk];
        let li = lines.len();
        // its start: the pad's edge nearest its first node, the way into the place
        let head = steps.first().map(|st| {
            let c = match *st {
                Step::Node(u) | Step::Portal(u) => g.c(u),
            };
            let (sc, r) = (centre(&s), s.pad_r() as f32 + 0.5);
            [c[0].clamp(sc[0] - r, sc[0] + r), c[1].clamp(sc[1] - r, sc[1] + r)]
        });
        let (pts, runs) = axis(&g, &ports, &steps, head, Some(tail));
        spans.extend(runs.iter().map(|r| (li, r.0, r.1, r.2)));
        lines.push(Line { pts, class: branch_class, grade: grade(branch_class), join: Some((host, hk)), ..Default::default() });
        shape(land, &g, &mut lines, li, &squares, hw, fd);
        mark(&mut laid, ni, &lines[li], hw);
        roads.stats.branches += 1;
    }
    let all: Vec<(&Line, Vec<bool>)> = lines.iter().map(|l| (l, vec![false; l.pts.len()])).collect();
    roads.beds = lay_section(land, &mut roads.mask, &all, &pad, b, &|_| false, None);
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
    roads.spans = spans
        .iter()
        .filter_map(|&(li, a, z, pi)| {
            let l = &lines[li];
            let wets: Vec<usize> = (a..=z.max(a)).filter(|&k| g.cell(l.pts[k]).is_some_and(|i| g.wet[i])).collect();
            let (&w0, &w1) = (wets.first()?, wets.last()?);
            let (dx, dz) = DIRS[ports[pi].dir];
            let el = ((dx * dx + dz * dz) as f32).sqrt();
            Some(Span { line: li, s0: a, s1: z, w0, w1, dir: [dx as f32 / el, dz as f32 / el], river: ports[pi].river })
        })
        .collect();
    roads.lines = lines;
    roads
}

/// The profile of the line `li` (T4): held at the pads' levels it crosses, at its fords' beds and, for a branch, at
/// the road it meets over its last metres; a dry bank by the water stays over it where the grade lets it.
fn shape(land: &Relief, g: &Grid, lines: &mut [Line], li: usize, squares: &[([f32; 2], f32, f32)], hw: f32, fd: f32) {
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
    for (k, p) in lines[li].pts.iter().enumerate() {
        if let Some(sq) = squares.iter().find(|q| (p[0] - q.0[0]).abs() <= q.1 && (p[1] - q.0[1]).abs() <= q.1) {
            fixed[k] = sq.2;
        }
    }
    // each run over the water a ford at its deepest crossing's bed (never a dam)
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
        let f = (k..=z).map(|q| (land.wt[cells[q]] - fd).max(1.0)).fold(f32::INFINITY, f32::min);
        fixed[k..=z].iter_mut().for_each(|x| *x = f);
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
        }
    }
    // a dry bank by the water stays over it where the grade lets it (a road cut lower lets the river in: by a ford it
    // is the ford's ramp)
    let floor: Vec<f32> = cells.iter().map(|&i| if !wet(land, i) && land.wt[i] >= 0.0 { land.wt[i] + 0.05 } else { f32::NEG_INFINITY }).collect();
    lines[li].h = profile(&t, lines[li].grade * PROFILE_K, &fixed, &floor);
    lines[li].fixed = fixed;
}

/// The section of the roads (T4): each cell takes the nearest axis's height there; on the carriageway it is that
/// height, on the shoulder it blends into the ground over 2 to 4 m (`road_feather_*`, wider where the axis cuts or
/// fills more). The pads keep their ground. Each line comes with the stations left out (a bridge's deck); `guard`
/// marks the cells left as they are, and the carriageway's cells are kept (`keep`) when given.
fn lay_section(land: &mut Relief, mask: &mut [u8], lines: &[(&Line, Vec<bool>)], pad: &[bool], b: &BuildCfg, guard: &dyn Fn(usize) -> bool, mut keep: Option<&mut [bool]>) -> Vec<(usize, f32)> {
    let n = land.n as i32;
    let hw = b.road_half_width as f32 + 0.5;
    let (fmin, fmax) = (b.road_feather_min as f32, b.road_feather_max.max(b.road_feather_min) as f32);
    let reach = hw + fmax;
    let fd = b.ford_depth as f32;
    let mut bd = vec![f32::INFINITY; (n * n) as usize];
    let mut bp = vec![0.0f32; (n * n) as usize];
    let mut touched = Vec::new();
    for (l, skip) in lines {
        for k in 0..l.pts.len().saturating_sub(1) {
            if skip[k] || skip[k + 1] {
                continue;
            }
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
                    if d <= reach && d < bd[i] {
                        if bd[i].is_infinite() {
                            touched.push(i);
                        }
                        bd[i] = d;
                        bp[i] = l.h[k] + (l.h[k + 1] - l.h[k]) * t;
                    }
                }
            }
        }
    }
    // the carriageway first, then the shoulders round it
    touched.sort_by(|&a, &c| bd[a].total_cmp(&bd[c]));
    let mut beds = Vec::new();
    for i in touched {
        if guard(i) {
            continue;
        }
        let (d, p) = (bd[i], bp[i]);
        if d <= hw {
            mask[i] = 1;
            if let Some(k) = keep.as_deref_mut() {
                k[i] = true;
            }
            if pad[i] {
                continue;
            }
            if wet(land, i) {
                beds.push((i, land.hf[i]));
            }
            // under the water the road's bed is the profile's (a ford's bed where it is one; where the carriageway's
            // edge runs into the water beside the road, a little embankment), never deeper than a ford
            land.hf[i] = if wet(land, i) { p.max((land.wt[i] - fd).max(1.0)) } else { p };
            continue;
        }
        if pad[i] || mask[i] != 0 {
            continue;
        }
        let orig = land.hf[i];
        let fw = (fmin + (orig - p).abs() * 0.5).min(fmax);
        let x = (d - hw) / fw;
        if x >= 1.0 {
            continue;
        }
        let w = x * x * (3.0 - 2.0 * x);
        let mut nh = p + (orig - p) * w;
        if wet(land, i) {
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
    let on_deck: Vec<bool> = (0..l.pts.len()).map(|q| q >= sp.s0 && q <= sp.s1 && along(q).abs() <= half + 0.5).collect();
    let fixed: Vec<f32> = (0..l.pts.len()).map(|q| if on_deck[q] { deck } else if q >= sp.w0 && q <= sp.w1 { f32::NAN } else { l.fixed.get(q).copied().unwrap_or(f32::NAN) }).collect();
    let h = profile(&l.h, l.grade * PROFILE_K, &fixed, &vec![f32::NEG_INFINITY; l.pts.len()]);
    let line = Line { h, ..l.clone() };
    let pad = vec![false; land.n * land.n];
    let n = land.n;
    let hw = b.road_half_width as f32 + 2.0;
    // the cells under the deck stay as the bridge leaves them
    let under = |i: usize| {
        let (dx, dz) = ((i % n) as f32 + 0.5 - mid[0], (i / n) as f32 + 0.5 - mid[1]);
        (dx * sp.dir[0] + dz * sp.dir[1]).abs() <= half && (-dx * sp.dir[1] + dz * sp.dir[0]).abs() <= hw
    };
    let g2 = |i: usize| under(i) || guard(i);
    let _ = lay_section(land, mask, &[(&line, on_deck)], &pad, b, &g2, Some(keep));
}

/// The river's bed back under a bridge's deck, `half` metres either side of `mid` along `dir` and `hw` across: the ford
/// the road laid there is the bridge's now (src/world/bridges.rs, before it raises its piers).
pub fn give_bed(land: &mut Relief, roads: &Roads, mid: [f32; 2], dir: [f32; 2], half: f32, hw: f32) {
    let n = land.n;
    for &(i, h) in &roads.beds {
        let (dx, dz) = ((i % n) as f32 + 0.5 - mid[0], (i / n) as f32 + 0.5 - mid[1]);
        if (dx * dir[0] + dz * dir[1]).abs() <= half && (-dx * dir[1] + dz * dir[0]).abs() <= hw && wet(land, i) {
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
}
