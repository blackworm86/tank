//! The big maps' roads and fords (porting phase 9d; js/world.js `wgRoads`, `roadAStar`, `straightCrossings`,
//! `carveRoad` and `relaxRoads` at commit 35266ce).
//!
//! A chain of roads runs from the start to the fortress (or the exit) by a point `road_camp_gap` metres off each camp
//! and outpost, on its side toward the straight way, and the search keeps off every pad. Each leg is carved into the
//! relief: smoothed, no steeper than a ramp (M1), its shoulders ramping 1 m a metre into the land; over water it runs
//! straight along the grid and crosses by a ford, its bed `ford_depth` under the surface. The bridges (rule B8 v2,
//! src/world/bridges.rs) stand beside the fords, and `branch` joins each one's road back to the chain. The pads keep
//! their flat ground after the roads, and along the roads no step is higher than 1 m within 2 cells (M4b).
//!
//! The JS works on whole metres; here the relief keeps its metres in floats, so a road climbs its ramp smoothly.

use std::{cmp::Ordering, collections::BinaryHeap};

use super::{
    plot::{BuildCfg, Site, SiteKind},
    relief::Relief,
};

/// The roads of a map.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Roads {
    /// 1 on a road cell (js `world.road`), per 1 m cell.
    pub mask: Vec<u8>,
    /// Each leg's cells, start to end.
    pub paths: Vec<Vec<[i32; 2]>>,
    /// The whole chain, start to exit (js `sites.roadMain`).
    pub main: Vec<[i32; 2]>,
    /// Road cells under water: the fords.
    pub ford_cells: u32,
    /// The roads laid after the chain, each one's cells from its start: a bridge's road back to the chain (B8 v2).
    pub branches: Vec<Vec<[i32; 2]>>,
}

#[derive(Clone, Copy, PartialEq)]
struct Open {
    f: f32,
    i: usize,
}

impl Eq for Open {}

impl Ord for Open {
    fn cmp(&self, o: &Self) -> Ordering {
        o.f.total_cmp(&self.f).then_with(|| o.i.cmp(&self.i))
    }
}

impl PartialOrd for Open {
    fn partial_cmp(&self, o: &Self) -> Option<Ordering> {
        Some(self.cmp(o))
    }
}

/// A circle the search keeps off: a camp's pad and 5 m round it.
#[derive(Clone, Copy)]
struct Avoid {
    x: i32,
    z: i32,
    r: i32,
}

/// Lays the roads into `land` (its `hf`): the sites are placed, the hollows not yet filled. `vh` is the world's height,
/// metres.
pub fn lay(land: &mut Relief, sites: &[Site], b: &BuildCfg, vh: f32) -> Roads {
    let n = land.n;
    let ni = n as i32;
    let mut roads = Roads { mask: vec![0; n * n], ..Default::default() };
    let start = sites.iter().find(|s| s.kind == SiteKind::Start);
    let end = sites.iter().find(|s| s.kind == SiteKind::Fortress).or_else(|| sites.iter().find(|s| s.kind == SiteKind::Exit));
    let (Some(s0), Some(e0)) = (start, end) else { return roads };
    for h in land.hf.iter_mut() {
        *h = h.clamp(1.0, vh - 12.0);
    }
    let (ex, ez) = (f64::from(e0.x - s0.x), f64::from(e0.z - s0.z));
    let el2 = (ex * ex + ez * ez).max(1.0);
    let camps: Vec<&Site> = sites.iter().filter(|s| matches!(s.kind, SiteKind::Camp)).chain(sites.iter().filter(|s| s.kind == SiteKind::Outpost)).collect();
    let avoid: Vec<Avoid> = camps.iter().map(|c| Avoid { x: c.x, z: c.z, r: c.pad_r() + 5 }).collect();
    let free = |x: i32, z: i32| avoid.iter().all(|v| (x - v.x).pow(2) + (z - v.z).pow(2) >= v.r * v.r);
    let mut wps: Vec<(i32, i32, f64)> = camps
        .iter()
        .map(|c| {
            let t = ((f64::from(c.x - s0.x) * ex + f64::from(c.z - s0.z) * ez) / el2).clamp(0.0, 1.0);
            let (px, pz) = (f64::from(s0.x) + ex * t, f64::from(s0.z) + ez * t);
            let (mut dx, mut dz) = (px - f64::from(c.x), pz - f64::from(c.z));
            if dx.hypot(dz) < 2.0 {
                let l = el2.sqrt();
                dx = -ez / l;
                dz = ex / l;
            }
            let g = f64::from(c.pad_r()) + b.road_camp_gap;
            let a0 = dx.atan2(dz);
            let at = |a: f64| {
                (
                    (f64::from(c.x) + a.sin() * g).round().clamp(3.0, f64::from(ni - 4)) as i32,
                    (f64::from(c.z) + a.cos() * g).round().clamp(3.0, f64::from(ni - 4)) as i32,
                )
            };
            let mut p = at(a0);
            for k in 1..=6 {
                if free(p.0, p.1) {
                    break;
                }
                let q = at(a0 + f64::from(k) * 0.45);
                if free(q.0, q.1) {
                    p = q;
                    break;
                }
                let r = at(a0 - f64::from(k) * 0.45);
                if free(r.0, r.1) {
                    p = r;
                    break;
                }
            }
            (p.0, p.1, t)
        })
        .collect();
    wps.sort_by(|a, b| a.2.total_cmp(&b.2));
    let mut chain = vec![(s0.x, s0.z)];
    chain.extend(wps.iter().map(|w| (w.0, w.1)));
    chain.push((e0.x, e0.z));
    for k in 0..chain.len() - 1 {
        if let Some(p) = a_star(land, &roads.mask, chain[k], chain[k + 1], &avoid) {
            let q = straight_crossings(land, &p);
            carve(land, &mut roads.mask, b, &q);
            roads.paths.push(q);
        }
    }
    for p in &roads.paths {
        let skip = usize::from(!roads.main.is_empty());
        roads.main.extend_from_slice(&p[skip.min(p.len())..]);
    }
    // the sites keep their flat ground after the roads ran through; a pad's skirt ramps 1 a cell into the land (M9)
    for s in sites {
        // the director's rule (nature curved): the skirt's slope has rounded corners and a width that wanders, the pad
        // itself (a work) keeps its square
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
    relax(land, &roads.mask, sites);
    // the water over a road stands at most ford_depth deep, a weir across a stream: a stream falls more along its
    // course than the river, and a road cut into its bank or across it lies under its level (map redesign, phase 1)
    let fd = b.ford_depth as f32;
    for i in 0..n * n {
        if roads.mask[i] != 0 && wet(land, i) && land.wt[i] > land.hf[i] + fd {
            land.wt[i] = land.hf[i] + fd;
        }
    }
    roads.ford_cells = (0..n * n).filter(|&i| roads.mask[i] != 0 && wet(land, i)).count() as u32;
    roads
}

/// A road from `from` to the nearest road cell `ok` accepts (rule B8 v2, P4: a bridge's road back to the chain):
/// searched as the chain's legs are, off the sites' pads, and carved the same way. Returns its cells, start first;
/// None when no road cell is accepted or none is reached.
pub fn branch(land: &mut Relief, road: &mut [u8], sites: &[Site], b: &BuildCfg, from: (i32, i32), ok: impl Fn(i32, i32) -> bool) -> Option<Vec<[i32; 2]>> {
    let n = land.n as i32;
    let mut goal: Option<(i32, i32, i32)> = None;
    for z in 2..n - 2 {
        for x in 2..n - 2 {
            let i = (x + n * z) as usize;
            if road[i] == 0 || wet(land, i) || !ok(x, z) {
                continue;
            }
            let d = (x - from.0).pow(2) + (z - from.1).pow(2);
            if goal.is_none_or(|g| d < g.2) {
                goal = Some((x, z, d));
            }
        }
    }
    let (gx, gz, _) = goal?;
    let avoid: Vec<Avoid> = sites.iter().map(|s| Avoid { x: s.x, z: s.z, r: s.pad_r() + 5 }).collect();
    let path = a_star(land, road, from, (gx, gz), &avoid)?;
    carve(land, road, b, &path);
    Some(path)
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

/// Water planned over the cell (js `world.wgen`): a river's, a lake's.
fn wet(land: &Relief, i: usize) -> bool {
    land.wt[i] >= 0.0 && land.hf[i] < land.wt[i]
}

/// The road's search (js `roadAStar`): 8 neighbours, the climb squared, water dear (the narrowest crossing), roads
/// already laid cheap, a camp's pad dearer still.
fn a_star(land: &Relief, road: &[u8], a: (i32, i32), b: (i32, i32), avoid: &[Avoid]) -> Option<Vec<[i32; 2]>> {
    let n = land.n as i32;
    let idx = |x: i32, z: i32| (x + n * z) as usize;
    let mut g = vec![f32::INFINITY; (n * n) as usize];
    let mut from = vec![usize::MAX; (n * n) as usize];
    let mut closed = vec![false; (n * n) as usize];
    let mut heap = BinaryHeap::new();
    let (s, goal) = (idx(a.0, a.1), idx(b.0, b.1));
    g[s] = 0.0;
    heap.push(Open { f: 0.0, i: s });
    let mut found = false;
    let mut it = 0;
    while let Some(Open { i: c, .. }) = heap.pop() {
        it += 1;
        if it > 80_000 {
            break;
        }
        if closed[c] {
            continue;
        }
        closed[c] = true;
        if c == goal {
            found = true;
            break;
        }
        let (cx, cz) = (c as i32 % n, c as i32 / n);
        for dz in -1..=1 {
            for dx in -1..=1 {
                if dx == 0 && dz == 0 {
                    continue;
                }
                let (nx, nz) = (cx + dx, cz + dz);
                if nx < 2 || nz < 2 || nx >= n - 2 || nz >= n - 2 {
                    continue;
                }
                let j = idx(nx, nz);
                if closed[j] {
                    continue;
                }
                let dh = (land.hf[j] - land.hf[c]).abs();
                let mut cost = if dx != 0 && dz != 0 { 1.414 } else { 1.0 } + dh * dh * 2.5;
                if wet(land, j) {
                    cost += 9.0;
                }
                if road[j] != 0 {
                    cost *= 0.5;
                }
                if avoid.iter().any(|v| (nx - v.x).pow(2) + (nz - v.z).pow(2) < v.r * v.r) {
                    cost += 40.0;
                }
                let ng = g[c] + cost;
                if ng < g[j] {
                    g[j] = ng;
                    from[j] = c;
                    let h = ((b.0 - nx) as f32).hypot((b.1 - nz) as f32) * 1.1;
                    heap.push(Open { f: ng + h, i: j });
                }
            }
        }
    }
    if !found {
        return None;
    }
    let mut path = Vec::new();
    let mut c = goal;
    while c != usize::MAX {
        path.push([c as i32 % n, c as i32 / n]);
        c = from[c];
    }
    path.reverse();
    Some(path)
}

/// A straight crossing found: the line over the water, the join back to the path, the path's index it joins.
type Crossing = (Vec<[i32; 2]>, Vec<[i32; 2]>, usize);

/// A road's crossings made straight (js `straightCrossings`, B8): each run over water redrawn from the last dry cell
/// before it along the grid axis nearer the way across, until three dry cells past the far bank, then joined back to
/// the path on the land. A crossing much longer than the path's own, or with no dry land, stays as it was.
fn straight_crossings(land: &Relief, path: &[[i32; 2]]) -> Vec<[i32; 2]> {
    let n = land.n as i32;
    let wetc = |x: i32, z: i32| x < 1 || z < 1 || x >= n - 1 || z >= n - 1 || wet(land, (x + n * z) as usize);
    let mut out = Vec::with_capacity(path.len());
    let mut i = 0;
    while i < path.len() {
        if i == 0 || !wetc(path[i][0], path[i][1]) {
            out.push(path[i]);
            i += 1;
            continue;
        }
        let mut k = i;
        while k + 1 < path.len() && wetc(path[k + 1][0], path[k + 1][1]) {
            k += 1;
        }
        if k + 1 >= path.len() {
            out.extend_from_slice(&path[i..=k]);
            i = k + 1;
            continue;
        }
        let a = path[i - 1];
        let p = path[i.saturating_sub(3)];
        let q = path[(k + 3).min(path.len() - 1)];
        let run = k - i + 1;
        let ax = (q[0] - p[0]).abs() >= (q[1] - p[1]).abs();
        let mut best: Option<Crossing> = None;
        for use_x in [ax, !ax] {
            let sg = |v: i32| if v == 0 { 1 } else { v.signum() };
            let (dx, dz) = if use_x { (sg(q[0] - p[0]), 0) } else { (0, sg(q[1] - p[1])) };
            let mut l = Vec::new();
            let (mut x, mut z, mut dry, mut seen) = (a[0], a[1], 0, false);
            let mut steps = 0;
            while steps < run * 2 + 12 && dry < 3 {
                steps += 1;
                x += dx;
                z += dz;
                l.push([x, z]);
                if wetc(x, z) {
                    seen = true;
                    dry = 0;
                } else if seen {
                    dry += 1;
                }
            }
            if dry < 3 || !seen || l.len() as f64 > run as f64 * 1.6 + 8.0 {
                continue;
            }
            let bl = l[l.len() - 1];
            for (qi, &c) in path.iter().enumerate().take(path.len().min(k + 18)).skip(k + 1) {
                let mut j = Vec::new();
                let (mut jx, mut jz, mut ok) = (bl[0], bl[1], true);
                while jx != c[0] || jz != c[1] {
                    jx += (c[0] - jx).signum();
                    jz += (c[1] - jz).signum();
                    j.push([jx, jz]);
                    if wetc(jx, jz) {
                        ok = false;
                        break;
                    }
                }
                if ok {
                    if best.as_ref().is_none_or(|bb| l.len() + j.len() < bb.0.len() + bb.1.len()) {
                        best = Some((l.clone(), j, qi));
                    }
                    break;
                }
            }
            if best.is_some() && use_x == ax {
                break;
            }
        }
        match best {
            None => {
                out.extend_from_slice(&path[i..=k]);
                i = k + 1;
            }
            Some((l, j, qi)) => {
                out.extend(l);
                out.extend(j);
                i = qi + 1;
            }
        }
    }
    out
}

/// Carves a road into the heights (js `carveRoad` with `bridges_on` 0): smoothed over 7 cells, graded to the ramp by
/// the metres between its points, each run over water a ford at its deepest crossing's bed; then its width laid at
/// that height and its shoulders ramped 1 m a metre into the land.
fn carve(land: &mut Relief, road: &mut [u8], b: &BuildCfg, path: &[[i32; 2]]) {
    let n = land.n as i32;
    let len = path.len();
    let ix = |p: [i32; 2]| (p[0] + n * p[1]) as usize;
    let fd = b.ford_depth as f32;
    let low = |land: &Relief, q: usize| {
        let j = ix(path[q]);
        // a dry bank by the water stays over it: a road cut lower would let the river in
        if wet(land, j) { (land.wt[j] - fd).max(1.0) } else if land.wt[j] >= 0.0 { land.wt[j] + 0.05 } else { 1.0 }
    };
    let th: Vec<f32> = path.iter().map(|&p| land.hf[ix(p)]).collect();
    let mut sm: Vec<f32> = (0..len)
        .map(|i| {
            let (lo, hi) = (i.saturating_sub(3), (i + 3).min(len - 1));
            let avg = th[lo..=hi].iter().sum::<f32>() / (hi - lo + 1) as f32;
            avg.max(low(land, i))
        })
        .collect();
    let gr = 1.0 / b.ramp_run.max(1.0) as f32;
    let dist = |a: [i32; 2], c: [i32; 2]| ((a[0] - c[0]) as f32).hypot((a[1] - c[1]) as f32);
    let grade = |sm: &mut [f32], lock: Option<&[bool]>| {
        for i in 1..len {
            if lock.is_some_and(|l| l[i]) {
                continue;
            }
            for k in 1..=4.min(i) {
                let d = gr * dist(path[i], path[i - k]);
                sm[i] = (sm[i - k] - d).max(sm[i].min(sm[i - k] + d));
            }
        }
        for i in (0..len.saturating_sub(1)).rev() {
            if lock.is_some_and(|l| l[i]) {
                continue;
            }
            for k in 1..=4.min(len - 1 - i) {
                let d = gr * dist(path[i], path[i + k]);
                sm[i] = (sm[i + k] - d).max(sm[i].min(sm[i + k] + d));
            }
        }
    };
    grade(&mut sm, None);
    // a ford: the road down to the bed the whole way across, at its deepest crossing's level (never a dam)
    let mut lock = vec![false; len];
    let mut i = 0;
    while i < len {
        if !wet(land, ix(path[i])) {
            i += 1;
            continue;
        }
        let mut k = i;
        while k + 1 < len && wet(land, ix(path[k + 1])) {
            k += 1;
        }
        let f = (i..=k).map(|q| low(land, q)).fold(f32::INFINITY, f32::min);
        for q in i..=k {
            sm[q] = f;
            lock[q] = true;
        }
        i = k + 1;
    }
    for _ in 0..2 {
        grade(&mut sm, Some(&lock));
    }
    let rw = b.road_half_width.round() as i32;
    let sw = rw + b.road_shoulder.round() as i32;
    for (i, &[x, z]) in path.iter().enumerate() {
        let h = low(land, i).max(sm[i]);
        for dz in -rw..=rw {
            for dx in -rw..=rw {
                let (xx, zz) = (x + dx, z + dz);
                if xx < 0 || zz < 0 || xx >= n || zz >= n {
                    continue;
                }
                let j = (xx + n * zz) as usize;
                let under = wet(land, j);
                land.hf[j] = if under {
                    h.min((land.wt[j] - fd).max(1.0))
                } else if land.wt[j] >= 0.0 {
                    h.max(land.wt[j] + 0.05)
                } else {
                    h
                };
                road[j] = 1;
            }
        }
        if lock[i] {
            continue;
        }
        for dz in -sw..=sw {
            for dx in -sw..=sw {
                let d = dx.abs().max(dz.abs());
                if d <= rw {
                    continue;
                }
                let (xx, zz) = (x + dx, z + dz);
                if xx < 0 || zz < 0 || xx >= n || zz >= n {
                    continue;
                }
                let j = (xx + n * zz) as usize;
                if road[j] != 0 {
                    continue;
                }
                let lim = (d - rw) as f32;
                if land.hf[j] > h + lim {
                    land.hf[j] = h + lim;
                }
                if land.hf[j] < h - lim && !wet(land, j) {
                    land.hf[j] = h - lim;
                }
            }
        }
    }
}

/// Map rule M4b (js `relaxRoads`, without bridges): along the roads no step is higher than 1 m within 2 cells. A
/// site's pad is never cut: its height reaches along the road as a floor dropping 1 m every 2 cells; road steps are
/// then only cut down, and the 3 cells of shoulder either side are fitted ring by ring within 1 m of the cells nearer
/// the road.
fn relax(land: &mut Relief, road: &[u8], sites: &[Site]) {
    let n = land.n;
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
    // 1. a pad's height reaches along the road as a floor that drops 1 every 2 cells
    let mut lb = vec![0.0f32; n * n];
    for &i in &cells {
        // a ford's bed is its own floor: the cuts below never take it deeper
        lb[i] = if pad[i] || water[i] { hi[i] } else { 0.0 };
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
    // 2. every road step above 1 within 2 cells is cut down (never below that floor)
    for _ in 0..200 {
        let mut ch = false;
        for (ci, &i) in cells.iter().enumerate() {
            for &j in &nb2[ci] {
                if pad[j] || hi[j] - hi[i] <= 1.0 {
                    continue;
                }
                let v = (hi[i] + 1.0).max(lb[j]);
                if v < hi[j] - 1e-4 {
                    hi[j] = v;
                    ch = true;
                }
            }
        }
        if !ch {
            break;
        }
    }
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
