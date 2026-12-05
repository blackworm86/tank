//! The water network (map redesign, phase 1; design/map-quality.md): the streams that drain the land into the river,
//! the lakes or off the map, found from where the rain runs rather than drawn.
//!
//! 1. **Flow** ([`flow`]): the land is flooded from its outlets (the map's edge, the river's cells, the lakes' bowls),
//!    lowest first (Priority-Flood, Barnes et al. 2014): each cell drains into the cell that flooded it, so every cell
//!    has one way down to an outlet and the hollows drain over their lowest rim.
//! 2. **Accumulation** ([`accumulate`]): the square metres that drain through each cell.
//! 3. **Streams** ([`streams`]): the cells draining at least `stream_area_m2` are channels; the longest courses are
//!    traced first, from their sources down to an outlet or to a stream already traced (a tributary). A stream keeps
//!    off the start and the exit, and too short a course is left dry.
//! 4. **Carving** ([`carve`]): each stream's surface falls along its course and never lies under the water it joins;
//!    its bed is cut under it, wider and deeper as more land drains through it, with stretches shallower and deeper
//!    along the way. Its banks rise gently into the land.
//!
//! The streams' shallow stretches are the natural fords: [`Stream::crossings`] lists them with their depth, so each
//! hull knows which it can take (its own limit, `hull.<id>.deep_water_m` in data/base/upgrades.toml).
//!
//! Same seed, same streams: the flood breaks ties by the cell's index.

use std::{cmp::Ordering, collections::BinaryHeap};

use serde::Deserialize;

use super::noise::vnoise;

/// The streams' rules, `[map.hydro]` (from `world.stream_*` in data/base/rules/world.toml).
#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct HydroCfg {
    /// A cell draining this many square metres or more is a channel.
    pub stream_area_m2: f64,
    /// The most streams a map has.
    pub streams_max: u32,
    /// A course shorter than this is left dry, metres.
    pub stream_min_m: f64,
    /// A stream's half width, at its source and where the most land drains through it, metres.
    pub stream_w_min_m: f64,
    /// See `stream_w_min_m`.
    pub stream_w_max_m: f64,
    /// A stream's depth under its surface, at its source and at its widest, metres (shallower and deeper stretches
    /// along the way, by `stream_depth_vary`).
    pub stream_depth_min_m: f64,
    /// See `stream_depth_min_m`.
    pub stream_depth_max_m: f64,
    /// How much the depth varies along the course: 0 none, 1 from nothing to twice the depth.
    pub stream_depth_vary: f64,
    /// A stream's surface lies this far under the land it runs through, metres.
    pub stream_bank_m: f64,
    /// The banks rise this many metres a metre from the water's edge into the land.
    pub stream_bank_slope: f64,
    /// A stream keeps this far from the start and the exit, metres.
    pub stream_site_clear_m: f64,
    /// A natural ford: a stretch of the course at least this long, metres, all shallower than `stream_ford_max_m`,
    /// recorded with its depth.
    pub stream_ford_len_m: f64,
    /// See `stream_ford_len_m`: water deeper than this is no ford for any hull, metres.
    pub stream_ford_max_m: f64,
    /// The director's rule (nature curved): the course traced from cell to cell is smoothed over this many cells each
    /// side, so it never runs as the grid's straight and diagonal steps ...
    pub stream_smooth: f64,
    /// ... and swings to each side by up to this many metres ...
    pub stream_meander_m: f64,
    /// ... once every this many metres along its course.
    pub stream_meander_len_m: f64,
    /// The river swings to each side of its line by up to this many metres (src/world/relief.rs `water_lines`) ...
    pub river_bend_m: f64,
    /// ... once every this many metres along its course; 0 keeps the JS's bends (P1 test map).
    pub river_bend_len_m: f64,
}

/// A stream: its course, cells from the source down, and along it the water's surface, half width and depth.
#[derive(Clone, Debug, PartialEq)]
pub struct Stream {
    /// The course, map cells, source first: the cells under `line`.
    pub cells: Vec<[i32; 2]>,
    /// The course's middle line, map metres: the cells' steps smoothed and swinging in meanders.
    pub line: Vec<[f32; 2]>,
    /// The water's surface at each cell, metres.
    pub level: Vec<f32>,
    /// The half width at each cell, metres.
    pub half_w: Vec<f32>,
    /// The depth under the surface at each cell's middle, metres.
    pub depth: Vec<f32>,
    /// Where it ends: a stream it joins (its index), or none (the river, a lake, the map's edge).
    pub joins: Option<usize>,
}

/// A place a hull may cross water: where, and how deep the water is there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Crossing {
    /// The middle of the shallow stretch, map metres.
    pub at: [f32; 2],
    /// The deepest water along it, metres.
    pub depth_m: f32,
    /// The stream it is on (`None`: the river).
    pub stream: Option<usize>,
    /// A bridge ([`super::bridges`]): dry, until it is blown.
    pub bridge: bool,
}

impl Stream {
    /// The stream's natural fords: each stretch at least `len` cells long whose water is nowhere deeper than `max_m`,
    /// its middle and its deepest water (`k` is the stream's index, written into the crossings).
    pub fn crossings(&self, k: usize, len: usize, max_m: f32) -> Vec<Crossing> {
        let mut out = Vec::new();
        let mut run: Vec<usize> = Vec::new();
        let flush = |run: &mut Vec<usize>, out: &mut Vec<Crossing>| {
            if run.len() >= len.max(1) {
                let mid = run[run.len() / 2];
                let d = run.iter().map(|&i| self.depth[i]).fold(0.0, f32::max);
                let [x, z] = self.cells[mid];
                out.push(Crossing { at: [x as f32 + 0.5, z as f32 + 0.5], depth_m: d, stream: Some(k), bridge: false });
            }
            run.clear();
        };
        for i in 0..self.cells.len() {
            if self.depth[i] <= max_m {
                run.push(i);
            } else {
                flush(&mut run, &mut out);
            }
        }
        flush(&mut run, &mut out);
        out
    }
}

/// No cell downstream: an outlet.
pub const NONE: u32 = u32::MAX;

#[derive(PartialEq)]
struct Low(f32, u32);

impl Eq for Low {}

impl PartialOrd for Low {
    fn partial_cmp(&self, o: &Self) -> Option<Ordering> {
        Some(self.cmp(o))
    }
}

impl Ord for Low {
    // the lowest first, then the lowest index: a min-heap with a fixed order for ties
    fn cmp(&self, o: &Self) -> Ordering {
        o.0.total_cmp(&self.0).then(o.1.cmp(&self.1))
    }
}

/// The land flooded from its outlets (`outlet`, and the map's edge), lowest first: the filled height of each cell,
/// the cell it drains into ([`NONE`] for an outlet), and the order the cells were reached (outlets first).
pub fn flow(hf: &[f32], n: usize, outlet: &[bool]) -> (Vec<f32>, Vec<u32>, Vec<u32>) {
    let mut fill = hf.to_vec();
    let mut down = vec![NONE; n * n];
    let mut seen = vec![false; n * n];
    let mut order = Vec::with_capacity(n * n);
    let mut heap = BinaryHeap::new();
    for i in 0..n * n {
        let (x, z) = (i % n, i / n);
        if outlet[i] || x == 0 || z == 0 || x == n - 1 || z == n - 1 {
            seen[i] = true;
            heap.push(Low(hf[i], i as u32));
        }
    }
    while let Some(Low(h, c)) = heap.pop() {
        order.push(c);
        let (x, z) = ((c as usize % n) as i32, (c as usize / n) as i32);
        for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)] {
            let (a, b) = (x + dx, z + dz);
            if a < 0 || b < 0 || a >= n as i32 || b >= n as i32 {
                continue;
            }
            let q = a as usize + n * b as usize;
            if seen[q] {
                continue;
            }
            seen[q] = true;
            // a hollow fills to its rim, a hair over it so the flats drain
            fill[q] = hf[q].max(h + 1e-4);
            down[q] = c;
            heap.push(Low(fill[q], q as u32));
        }
    }
    (fill, down, order)
}

/// The square metres draining through each cell (each cell its own, and all it gets from upstream).
pub fn accumulate(down: &[u32], order: &[u32]) -> Vec<f32> {
    let mut acc = vec![1.0f32; down.len()];
    for &c in order.iter().rev() {
        let d = down[c as usize];
        if d != NONE {
            acc[d as usize] += acc[c as usize];
        }
    }
    acc
}

/// The streams (see the module's header). `keep_off` lists the points (map cells) and radii the streams keep from;
/// `outlet_level` gives the water's surface at an outlet cell (the river's, a lake's), or `None` (the map's edge).
pub fn streams(hf: &[f32], n: usize, outlet: &[bool], outlet_level: &dyn Fn(usize) -> Option<f32>, keep_off: &[([f64; 2], f64)], c: &HydroCfg, ns: i32) -> Vec<Stream> {
    let (fill, down, order) = flow(hf, n, outlet);
    let acc = accumulate(&down, &order);
    let a_min = c.stream_area_m2 as f32;
    let channel = |i: usize| acc[i] >= a_min && !outlet[i];
    // the length of each cell's way down to its outlet
    let mut way = vec![0u32; n * n];
    for &cc in &order {
        let d = down[cc as usize];
        if d != NONE {
            way[cc as usize] = way[d as usize] + 1;
        }
    }
    let mut fed = vec![false; n * n];
    for i in 0..n * n {
        if channel(i) && down[i] != NONE {
            fed[down[i] as usize] = true;
        }
    }
    let mut sources: Vec<usize> = (0..n * n).filter(|&i| channel(i) && !fed[i]).collect();
    sources.sort_by(|a, b| way[*b].cmp(&way[*a]).then(a.cmp(b)));
    let acc_max = (0..n * n).filter(|&i| channel(i)).map(|i| acc[i]).fold(a_min, f32::max);
    let near_site = |i: usize| {
        let (x, z) = ((i % n) as f64 + 0.5, (i / n) as f64 + 0.5);
        keep_off.iter().any(|(p, r)| (x - p[0]).hypot(z - p[1]) < *r)
    };
    let mut owner = vec![u32::MAX; n * n];
    let mut out: Vec<Stream> = Vec::new();
    for s in sources {
        if out.len() >= c.streams_max as usize {
            break;
        }
        // the course down to an outlet or to a stream already traced
        let mut cells = Vec::new();
        let mut i = s;
        let mut joins = None;
        let mut ok = true;
        loop {
            if owner[i] != u32::MAX {
                joins = Some(owner[i] as usize);
                break;
            }
            if outlet[i] || down[i] == NONE {
                break;
            }
            if near_site(i) {
                ok = false;
                break;
            }
            cells.push(i);
            i = down[i] as usize;
        }
        if !ok || (cells.len() as f64) < c.stream_min_m {
            continue;
        }
        let end = i;
        // the surface: under the land by the bank, falling along the course, never under the water it joins
        let mut level: Vec<f32> = Vec::with_capacity(cells.len());
        let mut l = f32::MAX;
        for &ci in &cells {
            l = l.min(fill[ci] - c.stream_bank_m as f32);
            level.push(l);
        }
        let floor = match joins {
            Some(k) => {
                let st: &Stream = &out[k];
                let (ex, ez) = ((end % n) as i32, (end / n) as i32);
                st.cells.iter().enumerate().map(|(j, p)| ((p[0] - ex).pow(2) + (p[1] - ez).pow(2), j)).min().filter(|m| m.0 <= 9).map(|(_, j)| st.level[j])
            }
            None => outlet_level(end),
        };
        if let Some(f) = floor {
            for v in &mut level {
                *v = v.max(f);
            }
        }
        // width and depth by the land drained, the depth breathing along the course
        let k = out.len();
        let span = (acc_max / a_min).ln().max(1e-3);
        let mut half_w = Vec::with_capacity(cells.len());
        let mut depth = Vec::with_capacity(cells.len());
        for (j, &ci) in cells.iter().enumerate() {
            let r = f64::from((acc[ci] / a_min).ln() / span).clamp(0.0, 1.0);
            half_w.push((c.stream_w_min_m + (c.stream_w_max_m - c.stream_w_min_m) * r) as f32);
            let base = c.stream_depth_min_m + (c.stream_depth_max_m - c.stream_depth_min_m) * r;
            let vary = 1.0 + (vnoise(j as f64 / 14.0, k as f64 * 3.7, ns + 211) * 2.0 - 1.0) * c.stream_depth_vary;
            depth.push((base * vary).max(0.15) as f32);
        }
        for &ci in &cells {
            owner[ci] = k as u32;
        }
        let raw: Vec<[f32; 2]> = cells.iter().map(|&ci| [(ci % n) as f32 + 0.5, (ci / n) as f32 + 0.5]).collect();
        let line = meander(&raw, c, ns + 313 + k as i32 * 17);
        let cells = line.iter().map(|q| [(q[0].floor() as i32).clamp(0, n as i32 - 1), (q[1].floor() as i32).clamp(0, n as i32 - 1)]).collect();
        out.push(Stream { cells, line, level, half_w, depth, joins });
    }
    out
}

/// Cuts the streams into the land: the bed under each, the banks rising from the water's edge; the water's surface on
/// the stream's cells (`wt`), which are marked as running water (`wriv`, which holds its level). The cells already
/// running water (the river's) keep their surface.
/// The director's rule (nature curved, design/map-quality.md): a course traced cell to cell, smoothed over
/// `stream_smooth` cells each side and swung into meanders `stream_meander_m` wide every `stream_meander_len_m`, its two
/// ends kept where they were (the source, the water it joins).
#[must_use]
pub fn meander(raw: &[[f32; 2]], c: &HydroCfg, seed: i32) -> Vec<[f32; 2]> {
    let len = raw.len();
    if len < 3 {
        return raw.to_vec();
    }
    let w = c.stream_smooth.max(0.0) as usize;
    let smooth: Vec<[f32; 2]> = (0..len)
        .map(|j| {
            let k = w.min(j).min(len - 1 - j);
            let (lo, hi) = (j - k, j + k);
            let m = (hi - lo + 1) as f32;
            let s = raw[lo..=hi].iter().fold([0.0, 0.0], |a, p| [a[0] + p[0], a[1] + p[1]]);
            [s[0] / m, s[1] / m]
        })
        .collect();
    let wave = c.stream_meander_len_m.max(1.0);
    (0..len)
        .map(|j| {
            let (a, b) = (smooth[j.saturating_sub(2)], smooth[(j + 2).min(len - 1)]);
            let (tx, tz) = (b[0] - a[0], b[1] - a[1]);
            let tl = tx.hypot(tz).max(1e-3);
            let taper = (std::f32::consts::PI * j as f32 / (len - 1) as f32).sin();
            let off = (vnoise(j as f64 / wave, 0.5, seed) * 2.0 - 1.0) as f32 * c.stream_meander_m as f32 * taper;
            [smooth[j][0] - tz / tl * off, smooth[j][1] + tx / tl * off]
        })
        .collect()
}

pub fn carve(hf: &mut [f32], wt: &mut [f32], wriv: &mut [u8], n: usize, streams: &[Stream], c: &HydroCfg) {
    let river = wriv.to_vec();
    let mut target = vec![f32::MAX; n * n];
    let mut surf = vec![f32::MIN; n * n];
    let slope = (c.stream_bank_slope as f32).max(0.05);
    for s in streams {
        for (j, q) in s.line.iter().enumerate() {
            let (l, w, d) = (s.level[j], s.half_w[j], s.depth[j]);
            let reach = (w + 2.0 / slope).ceil() as i32 + 1;
            let p = [q[0].floor() as i32, q[1].floor() as i32];
            for dz in -reach..=reach {
                for dx in -reach..=reach {
                    let (x, z) = (p[0] + dx, p[1] + dz);
                    if x < 0 || z < 0 || x >= n as i32 || z >= n as i32 {
                        continue;
                    }
                    let i = x as usize + n * z as usize;
                    // the distance from the course's smooth line, not from its cell: banks without the grid's steps
                    let r = (x as f32 + 0.5 - q[0]).hypot(z as f32 + 0.5 - q[1]);
                    let h = if r <= w { l - d * (1.0 - 0.6 * (r / w.max(0.1)).powi(2)) } else { l + 0.25 + (r - w) * slope };
                    target[i] = target[i].min(h);
                    if r <= w {
                        surf[i] = surf[i].max(l);
                    }
                }
            }
        }
    }
    for i in 0..n * n {
        if target[i] < hf[i] {
            hf[i] = target[i];
        }
        if surf[i] > f32::MIN && river[i] == 0 && hf[i] < surf[i] {
            wt[i] = wt[i].max(surf[i]);
            wriv[i] = 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tilted_plane_drains_downhill_and_gathers_at_its_low_edge() {
        // Arrange: a 16 x 16 plane rising with x; the low edge (x = 0) is an outlet like any edge
        let n = 16;
        let hf: Vec<f32> = (0..n * n).map(|i| (i % n) as f32).collect();
        // Act
        let (fill, down, order) = flow(&hf, n, &vec![false; n * n]);
        let acc = accumulate(&down, &order);
        // Assert: no hollow to fill, an inner cell drains to a lower one, and the cells by the low edge gather more
        assert_eq!(fill, hf);
        let i = 8 + n * 8;
        assert!(hf[down[i] as usize] < hf[i]);
        assert!(acc[1 + n * 8] > acc[12 + n * 8]);
    }

    #[test]
    fn a_hollow_fills_to_its_rim_and_drains_over_it() {
        // Arrange: a flat 9 x 9 at 2 m with a pit at 0 m in the middle
        let n = 9;
        let mut hf = vec![2.0f32; n * n];
        hf[4 + n * 4] = 0.0;
        // Act
        let (fill, down, _) = flow(&hf, n, &vec![false; n * n]);
        // Assert: the pit is filled to the rim and has a way out
        assert!(fill[4 + n * 4] >= 2.0);
        assert_ne!(down[4 + n * 4], NONE);
    }

    #[test]
    fn a_stream_runs_down_a_valley_its_surface_falling_and_its_bed_under_it() {
        // Arrange: a valley along z, sloping down toward z = 0 (an edge, so an outlet)
        let n = 64;
        let hf: Vec<f32> = (0..n * n).map(|i| ((i % n) as f32 - 32.0).abs() * 0.3 + (i / n) as f32 * 0.1 + 5.0).collect();
        let c = HydroCfg {
            stream_area_m2: 200.0,
            streams_max: 4,
            stream_min_m: 20.0,
            stream_w_min_m: 1.0,
            stream_w_max_m: 2.5,
            stream_depth_min_m: 0.5,
            stream_depth_max_m: 1.6,
            stream_depth_vary: 0.5,
            stream_bank_m: 0.6,
            stream_bank_slope: 0.5,
            stream_site_clear_m: 0.0,
            stream_ford_len_m: 3.0,
            stream_ford_max_m: 1.6,
            stream_smooth: 4.0,
            stream_meander_m: 2.0,
            stream_meander_len_m: 22.0,
            river_bend_m: 14.0,
            river_bend_len_m: 220.0,
        };
        // Act
        let st = streams(&hf, n, &vec![false; n * n], &|_| None, &[], &c, 7);
        let (mut h, mut wt, mut wriv) = (hf.clone(), vec![-1.0; n * n], vec![0u8; n * n]);
        carve(&mut h, &mut wt, &mut wriv, n, &st, &c);
        // Assert: a stream down the valley floor, its surface never rising, its bed under the water
        assert!(!st.is_empty(), "a stream in the valley");
        let s = &st[0];
        assert!(s.cells.iter().all(|p| (p[0] - 32).abs() <= 2), "on the valley floor");
        assert!(s.level.windows(2).all(|w| w[1] <= w[0]), "the surface falls along the course");
        let mid = s.cells[s.cells.len() / 2];
        let i = mid[0] as usize + n * mid[1] as usize;
        assert!(h[i] < wt[i] && wriv[i] == 1, "the bed under the water");
    }
}
