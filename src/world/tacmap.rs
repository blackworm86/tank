//! The tactical map (js/systems/tacmap.js @35266ce, iteration 149, design "Mappe e IA"): built once with the map, read
//! by the intelligence (src/campaign/intel.rs) instead of scanning cells.
//!
//! What it holds:
//! - **zones** of 4 m cells (open plain, rough, forest, town, high ground, water);
//! - the **overlooks**: natural heights that see far;
//! - the **chokepoints** on the road, and the **ambush posts** over them (the Horde's groups lie in wait there from
//!   sector 2, crate::campaign::sector);
//! - the **hidden trail** on foot from the start to the exit;
//! - the **hidden caches**;
//! - the **mine** spots.
//!
//! A pure builder over plain inputs ([`TacInput`]). Each camp's fallback is for the Horde's tactics (js/tactics.js),
//! which the port does not read yet: it is left out until it does.
//!
//! Porting: mappe grandi agreed that the campaign writes this file in src/world. The inputs come from `MapLand`
//! (heights, water, buildings; roads and trees when they are on `MapLand`).

use std::{cmp::Ordering, collections::BinaryHeap};

/// The zones of the tactical map, one per 4 m cell (`ZONE`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Zone {
    /// Open plain.
    Plain = 0,
    /// Broken ground.
    Rough = 1,
    /// Woods.
    Forest = 2,
    /// Houses.
    Urban = 3,
    /// High ground.
    High = 4,
    /// Water.
    Water = 5,
}

/// The rules the builder reads (`tune.tac_*`, `map_cliff`; `[pathing]` for water).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TacRules {
    /// `tac_high_q`.
    pub high_q: f32,
    /// `tac_overlook_prom`.
    pub overlook_prom: f32,
    /// `tac_overlooks`.
    pub overlooks: usize,
    /// `tac_overlook_gap`.
    pub overlook_gap: f32,
    /// `tac_choke_w`.
    pub choke_w: f32,
    /// `tac_cache_road`.
    pub cache_road: f32,
    /// `tac_caches`.
    pub caches: usize,
    /// `map_cliff`.
    pub cliff: f32,
    /// Water shallower than this is waded (`shallow`), metres; this deep or deeper is not walked.
    pub ford_m: f32,
    /// See `ford_m`.
    pub deep_m: f32,
}

/// What the builder reads of the map.
pub struct TacInput<'a> {
    /// Cells a side (1 m each).
    pub n: usize,
    /// The ground's height, metres, `x + n z`.
    pub hf: &'a [f32],
    /// The water's level, metres; under 0: no water.
    pub wt: &'a [f32],
    /// 1 where a building stands.
    pub bld: &'a [u8],
    /// 1 where a tree stands.
    pub trees: &'a [u8],
    /// The road (1, 2 a bridge), empty when the map has none yet.
    pub road: &'a [u8],
    /// The road's paths (cells).
    pub road_paths: &'a [Vec<[i32; 2]>],
    /// Where the tank starts, and the exit, metres.
    pub start: [f32; 2],
    /// See `start`.
    pub exit: [f32; 2],
    /// The camps: centre and pad radius, metres.
    pub camps: &'a [([f32; 2], f32)],
    /// The sector's tier (more mines).
    pub tier: u8,
}

/// An overlook (`T.overlooks`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Overlook {
    /// Where, metres.
    pub x: f32,
    /// See `x`.
    pub z: f32,
    /// The ground's height there.
    pub h: f32,
    /// How far it stands over the land round it.
    pub prom: f32,
}

/// A mine spot: an anti-tank mine (`at`) or a roadside bomb.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MineSpot {
    /// Where, metres.
    pub x: f32,
    /// See `x`.
    pub z: f32,
    /// An anti-tank mine (else a roadside bomb, `ied`).
    pub at: bool,
}

/// An ambush post over a chokepoint (`T.ambush`): 9-15 m off the road, on ground as high, with cover and a line to it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AmbushPost {
    /// Where, metres.
    pub x: f32,
    /// See `x`.
    pub z: f32,
    /// How good a post it is: cover, height, woods (the best first).
    pub s: f32,
    /// The bearing to the chokepoint, radians (0 toward +z).
    pub face: f32,
    /// The chokepoint it watches, metres.
    pub choke: [f32; 2],
}

/// The tactical map (`world.tac`).
#[derive(bevy::prelude::Resource, Clone, Debug, Default, PartialEq)]
pub struct TacMap {
    /// Metres a cell (4), cells a side.
    pub c: usize,
    /// See `c`.
    pub m: usize,
    /// Each cell's zone ([`Zone`] as u8) and mean height.
    pub zone: Vec<u8>,
    /// See `zone`.
    pub h: Vec<f32>,
    /// See the type.
    pub overlooks: Vec<Overlook>,
    /// The chokepoints: where and how wide, metres.
    pub chokes: Vec<[f32; 3]>,
    /// The ambush posts, one over each chokepoint that has one.
    pub ambush: Vec<AmbushPost>,
    /// The hidden trail, metres.
    pub trail: Vec<[f32; 2]>,
    /// The hidden caches, metres.
    pub caches: Vec<[f32; 2]>,
    /// The mine spots.
    pub mines: Vec<MineSpot>,
}

impl TacMap {
    /// The zone at (x, z) metres, `None` off the map (`zoneAt`).
    pub fn zone_at(&self, x: f32, z: f32) -> Option<u8> {
        if self.c == 0 || x < 0.0 || z < 0.0 {
            return None;
        }
        let (cx, cz) = ((x / self.c as f32) as usize, (z / self.c as f32) as usize);
        (cx < self.m && cz < self.m).then(|| self.zone[cx + self.m * cz])
    }
}

/// The builder's dice (the JS's `rng`, here its own xorshift).
struct Rng(u32);

impl Rng {
    fn next(&mut self) -> f32 {
        let mut x = self.0.max(1);
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.0 = x;
        (x >> 8) as f32 / (1u32 << 24) as f32
    }
}

/// A heap entry: the lowest score first.
#[derive(PartialEq)]
struct Open(f32, usize);

impl Eq for Open {}

impl PartialOrd for Open {
    fn partial_cmp(&self, o: &Self) -> Option<Ordering> {
        Some(self.cmp(o))
    }
}

impl Ord for Open {
    fn cmp(&self, o: &Self) -> Ordering {
        o.0.total_cmp(&self.0)
    }
}

fn far_from(x: f32, z: f32, l: &[(f32, f32, f32)]) -> bool {
    l.iter().all(|&(px, pz, r)| (x - px).hypot(z - pz) >= r)
}

/// Builds the tactical map (`buildTacMap`), the dice from `seed`.
pub fn build(inp: &TacInput, r: &TacRules, seed: u32) -> TacMap {
    let n = inp.n;
    let c = 4;
    let m = n.div_ceil(c);
    let mut t = TacMap { c, m, zone: vec![0; m * m], h: vec![0.0; m * m], ..TacMap::default() };
    if n == 0 || inp.hf.len() < n * n {
        return t;
    }
    let mut rng = Rng(seed | 1);
    let at = |v: &[u8], i: usize| v.get(i).copied().unwrap_or(0);
    let depth = |i: usize| {
        let w = inp.wt.get(i).copied().unwrap_or(-1.0);
        if w >= 0.0 && inp.hf[i] < w { w - inp.hf[i] } else { 0.0 }
    };
    let wet = |i: usize| depth(i) > 0.0;
    let in_map = |x: i32, z: i32| x >= 0 && z >= 0 && (x as usize) < n && (z as usize) < n;
    let walkable = |x: i32, z: i32| in_map(x, z) && depth(x as usize + n * z as usize) < r.deep_m;
    let shallow = |x: i32, z: i32| in_map(x, z) && {
        let d = depth(x as usize + n * z as usize);
        d > 0.0 && d < r.deep_m.max(r.ford_m)
    };
    // 1. each cell: its height, water, trees, buildings, roughness
    let mut dry = Vec::new();
    for cz in 0..m {
        for cx in 0..m {
            let (mut k, mut sh, mut w, mut tr, mut b, mut lo, mut hi) = (0usize, 0.0f32, 0, 0, 0, f32::MAX, f32::MIN);
            for z in cz * c..(cz * c + c).min(n) {
                for x in cx * c..(cx * c + c).min(n) {
                    let i = x + n * z;
                    let g = inp.hf[i];
                    k += 1;
                    sh += g;
                    w += usize::from(wet(i));
                    tr += usize::from(at(inp.trees, i) != 0);
                    b += usize::from(at(inp.bld, i) != 0);
                    lo = lo.min(g);
                    hi = hi.max(g);
                }
            }
            let kk = cx + m * cz;
            t.h[kk] = sh / k as f32;
            let kf = k as f32;
            t.zone[kk] = if w as f32 >= kf * 0.5 {
                Zone::Water
            } else if b as f32 >= kf * 0.12 {
                Zone::Urban
            } else if tr as f32 >= kf * 0.1 {
                Zone::Forest
            } else if hi - lo > 2.0 {
                Zone::Rough
            } else {
                Zone::Plain
            } as u8;
            if t.zone[kk] != Zone::Water as u8 {
                dry.push(t.h[kk]);
            }
        }
    }
    dry.sort_by(f32::total_cmp);
    let hq = |q: f32| dry.get(((dry.len() as f32 * q) as usize).min(dry.len().saturating_sub(1))).copied().unwrap_or(0.0);
    let around = |h: &[f32], k: usize, rr: usize| {
        let (cx, cz) = (k % m, k / m);
        let (mut s, mut cnt) = (0.0, 0);
        for z in cz.saturating_sub(rr)..=(cz + rr).min(m - 1) {
            for x in cx.saturating_sub(rr)..=(cx + rr).min(m - 1) {
                s += h[x + m * z];
                cnt += 1;
            }
        }
        s / cnt as f32
    };
    let high = hq(r.high_q);
    for k in 0..m * m {
        if t.zone[k] != Zone::Water as u8 && t.zone[k] != Zone::Urban as u8 && t.h[k] >= high && t.h[k] - around(&t.h, k, 3) >= 1.2 {
            t.zone[k] = Zone::High as u8;
        }
    }
    let (st, ex) = (inp.start, inp.exit);
    let stand_on = |x: i32, z: i32| in_map(x, z) && walkable(x, z) && !shallow(x, z) && at(inp.bld, x as usize + n * z as usize) == 0 && at(inp.trees, x as usize + n * z as usize) == 0;
    // 2. the overlooks: the cells that stand well over the land round them, spread out, off the start
    let mut cand: Vec<(usize, f32)> = (0..m * m)
        .filter(|&k| t.zone[k] != Zone::Water as u8 && t.zone[k] != Zone::Urban as u8)
        .map(|k| (k, t.h[k] - around(&t.h, k, 6)))
        .filter(|c| c.1 >= r.overlook_prom)
        .collect();
    cand.sort_by(|a, b| b.1.total_cmp(&a.1));
    for (k, prom) in cand {
        if t.overlooks.len() >= r.overlooks {
            break;
        }
        let (cx, cz) = (k % m, k / m);
        let mut best: Option<Overlook> = None;
        for z in cz * c..(cz * c + c).min(n) {
            for x in cx * c..(cx * c + c).min(n) {
                let g = inp.hf[x + n * z];
                if stand_on(x as i32, z as i32) && best.is_none_or(|b| g > b.h) {
                    best = Some(Overlook { x: x as f32 + 0.5, z: z as f32 + 0.5, h: g, prom });
                }
            }
        }
        let Some(b) = best else { continue };
        let mut l = vec![(st[0], st[1], 30.0)];
        l.extend(t.overlooks.iter().map(|o| (o.x, o.z, r.overlook_gap)));
        if far_from(b.x, b.z, &l) {
            t.overlooks.push(b);
        }
    }
    // 3. the chokepoints on the road: where the way across is narrow (water, rock walls, houses, trees on both sides)
    let blocked = |i: usize, h0: f32| !walkable((i % n) as i32, (i / n) as i32) || at(inp.bld, i) != 0 || at(inp.trees, i) != 0 || (inp.hf[i] - h0).abs() >= r.cliff;
    let mut width = Vec::new();
    for p in inp.road_paths {
        let mut j = 4;
        while j + 4 < p.len() {
            let ([x, z], [ax, az], [bx, bz]) = (p[j], p[j - 3], p[j + 3]);
            let l = ((bx - ax) as f32).hypot((bz - az) as f32).max(1.0);
            let (px, pz) = (-(bz - az) as f32 / l, (bx - ax) as f32 / l);
            if in_map(x, z) {
                let h0 = inp.hf[x as usize + n * z as usize];
                let mut w = 1.0;
                for s in [1.0, -1.0] {
                    for rr in 1..=14 {
                        let (xx, zz) = ((x as f32 + px * rr as f32 * s).round() as i32, (z as f32 + pz * rr as f32 * s).round() as i32);
                        if !in_map(xx, zz) || blocked(xx as usize + n * zz as usize, h0) {
                            break;
                        }
                        w += 1.0;
                    }
                }
                width.push([x as f32 + 0.5, z as f32 + 0.5, w]);
            }
            j += 3;
        }
    }
    width.sort_by(|a, b| a[2].total_cmp(&b[2]));
    for w in width {
        if t.chokes.len() >= 4 || w[2] > if t.chokes.len() < 2 { r.choke_w * 1.8 } else { r.choke_w } {
            continue;
        }
        let mut l = vec![(st[0], st[1], 35.0), (ex[0], ex[1], 20.0)];
        l.extend(inp.camps.iter().map(|cp| (cp.0[0], cp.0[1], cp.1 + 14.0)));
        l.extend(t.chokes.iter().map(|o| (o[0], o[1], 40.0)));
        if far_from(w[0], w[1], &l) {
            t.chokes.push(w);
        }
    }
    // 4. the hidden trail: from the start to the exit on foot, through the woods and the low ground, away from the road
    // and the camps (a 2 m grid; the road's eyes cost, open ground costs a little, trees are cheap)
    let g2 = n.div_ceil(2);
    let mut rd = vec![99.0f32; g2 * g2];
    let mut q = Vec::new();
    for z in 0..g2 {
        for x in 0..g2 {
            let i = x * 2 + n * z * 2;
            if x * 2 < n && z * 2 < n && at(inp.road, i) != 0 {
                rd[x + g2 * z] = 0.0;
                q.push(x + g2 * z);
            }
        }
    }
    let mut qi = 0;
    while qi < q.len() {
        let cc = q[qi];
        qi += 1;
        let (cx, cz) = ((cc % g2) as i32, (cc / g2) as i32);
        for (a, b) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            let (x, z) = (cx + a, cz + b);
            if x < 0 || z < 0 || x >= g2 as i32 || z >= g2 as i32 {
                continue;
            }
            let nn = x as usize + g2 * z as usize;
            if rd[nn] <= rd[cc] + 2.0 {
                continue;
            }
            rd[nn] = rd[cc] + 2.0;
            if rd[nn] < 30.0 {
                q.push(nn);
            }
        }
    }
    let cell = |cc: usize| (((cc % g2) * 2) as i32, ((cc / g2) * 2) as i32);
    let zone_of = |x: i32, z: i32| t.zone[(x as usize / c).min(m - 1) + m * (z as usize / c).min(m - 1)];
    let s0 = ((st[0] / 2.0) as usize).min(g2 - 1) + g2 * ((st[1] / 2.0) as usize).min(g2 - 1);
    let s1 = ((ex[0] / 2.0) as usize).min(g2 - 1) + g2 * ((ex[1] / 2.0) as usize).min(g2 - 1);
    let (tx, tz) = cell(s1);
    for loose in [false, true] {
        let hh = |i: usize| inp.hf[i];
        let cost = |from: usize, to: usize| -> f32 {
            let ((x, z), (px, pz)) = (cell(to), cell(from));
            if !in_map(x, z) {
                return -1.0;
            }
            let i = x as usize + n * z as usize;
            if at(inp.bld, i) != 0 {
                return -1.0;
            }
            let on_road = at(inp.road, i) != 0;
            let wade = shallow(x, z) && at(inp.road, i) != 2;
            if !(walkable(x, z) || (loose && on_road)) || (wade && !loose) {
                return -1.0;
            }
            let dh = (hh(i) - hh(px as usize + n * pz as usize)).abs();
            if dh > if loose { 3.0 } else { 2.0 } {
                return -1.0;
            }
            let mut k = if wade { 4.0 } else if dh > 2.0 { 3.0 } else { 1.0 };
            if rd[to] < 14.0 {
                k += (14.0 - rd[to]) * 0.6; // seen from the road
            }
            for cp in inp.camps {
                let d = (x as f32 - cp.0[0]).hypot(z as f32 - cp.0[1]) - cp.1;
                if d < 28.0 {
                    k += (28.0 - d) * 0.5;
                }
            }
            let zn = zone_of(x, z);
            if zn == Zone::Forest as u8 {
                k *= 0.55;
            } else if zn == Zone::Plain as u8 {
                k *= 1.6;
            } else if zn == Zone::High as u8 {
                k *= 1.2;
            }
            k
        };
        let mut g = vec![f32::MAX; g2 * g2];
        let mut from = vec![usize::MAX; g2 * g2];
        let mut closed = vec![false; g2 * g2];
        let mut heap = BinaryHeap::new();
        g[s0] = 0.0;
        heap.push(Open(0.0, s0));
        let (mut it, mut end) = (0, None);
        while let Some(Open(_, cc)) = heap.pop() {
            it += 1;
            if it > 400_000 {
                break;
            }
            if closed[cc] {
                continue;
            }
            closed[cc] = true;
            let (qx, qz) = cell(cc);
            if ((qx - tx) as f32).hypot((qz - tz) as f32) < 8.0 {
                end = Some(cc);
                break;
            }
            let (cx, cz) = ((cc % g2) as i32, (cc / g2) as i32);
            for dz in -1..=1 {
                for dx in -1..=1 {
                    if dx == 0 && dz == 0 {
                        continue;
                    }
                    let (x, z) = (cx + dx, cz + dz);
                    if x < 1 || z < 1 || x >= g2 as i32 - 1 || z >= g2 as i32 - 1 {
                        continue;
                    }
                    let nn = x as usize + g2 * z as usize;
                    if closed[nn] {
                        continue;
                    }
                    let k = cost(cc, nn);
                    if k < 0.0 {
                        continue;
                    }
                    let ng = g[cc] + k * if dx != 0 && dz != 0 { 1.414 } else { 1.0 };
                    if ng < g[nn] {
                        g[nn] = ng;
                        from[nn] = cc;
                        heap.push(Open(ng + ((tx - x * 2) as f32).hypot((tz - z * 2) as f32) * 0.35, nn));
                    }
                }
            }
        }
        if let Some(e) = end {
            let mut path = Vec::new();
            let mut cc = e;
            while cc != usize::MAX {
                let (x, z) = cell(cc);
                path.push([x as f32 + 1.0, z as f32 + 1.0]);
                cc = from[cc];
            }
            path.reverse();
            t.trail = path;
            break;
        }
    }
    // 4b. the ambush posts: over each chokepoint, 9-15 m off the road, on ground as high, with cover and a line to the
    // road (js tacmap.js step 5)
    let hf_at = |x: i32, z: i32| if in_map(x, z) { inp.hf[x as usize + n * z as usize] } else { f32::MAX };
    // the cover a cell gives a man standing at height h beside it (js world.js coverQuality, from the land): a house
    // or a trunk is heavy, a bank of earth heavy when a cliff over him
    let cover_q = |x: i32, z: i32, h: f32| -> f32 {
        if !in_map(x, z) {
            return 0.0;
        }
        let i = x as usize + n * z as usize;
        if at(inp.bld, i) != 0 || at(inp.trees, i) != 0 {
            return 2.0;
        }
        let up = inp.hf[i] - h;
        if (1.0..=8.0).contains(&up) && up >= r.cliff { 2.0 } else { 0.0 }
    };
    // nothing solid on the line, every 0.45 m (js world.js lineClear): the ground, a house, a trunk
    let line_clear = |a: [f32; 3], b: [f32; 3]| {
        let d = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
        let k = ((d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt() / 0.45).ceil() as i32;
        (1..k).all(|j| {
            let t = j as f32 / k as f32;
            let (x, y, z) = (a[0] + d[0] * t, a[1] + d[1] * t, a[2] + d[2] * t);
            let (ix, iz) = (x.floor() as i32, z.floor() as i32);
            if !in_map(ix, iz) {
                return false;
            }
            let i = ix as usize + n * iz as usize;
            let g = inp.hf[i];
            !(y < g || at(inp.bld, i) != 0 || (at(inp.trees, i) != 0 && y < g + 2.0))
        })
    };
    for ch in t.chokes.clone() {
        let g0 = hf_at(ch[0].floor() as i32, ch[1].floor() as i32);
        let mut best: Option<AmbushPost> = None;
        for a in 0..16 {
            for rr in [9.0f32, 12.0, 15.0] {
                let ang = a as f32 / 16.0 * std::f32::consts::TAU;
                let (x, z) = ((ch[0] + ang.cos() * rr).floor() as i32, (ch[1] + ang.sin() * rr).floor() as i32);
                if !stand_on(x, z) || at(inp.road, x as usize + n * z as usize) != 0 {
                    continue;
                }
                let h = hf_at(x, z);
                let up = h - g0;
                if up < -0.5 {
                    continue;
                }
                let cov: f32 = [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().map(|&(ox, oz)| cover_q(x + ox, z + oz, h)).sum();
                if !line_clear([x as f32 + 0.5, h + 1.5, z as f32 + 0.5], [ch[0], g0 + 1.2, ch[1]]) {
                    continue;
                }
                let woods = t.zone_at(x as f32, z as f32) == Some(Zone::Forest as u8);
                let s = cov * 2.0 + up.min(4.0) + if woods { 2.0 } else { 0.0 } - rr * 0.05;
                if best.is_none_or(|b| s > b.s) {
                    let (px, pz) = (x as f32 + 0.5, z as f32 + 0.5);
                    best = Some(AmbushPost { x: px, z: pz, s, face: (ch[0] - px).atan2(ch[1] - pz), choke: [ch[0], ch[1]] });
                }
            }
        }
        t.ambush.extend(best);
    }
    // 5. hidden caches: off the road, away from the camps and the start, in the woods or up high, near the trail if
    // it can
    let tp: Vec<[f32; 2]> = t.trail.iter().step_by(3).copied().collect();
    let mut cc = Vec::new();
    for k in 0..m * m {
        let zn = t.zone[k];
        if zn != Zone::Forest as u8 && zn != Zone::High as u8 && zn != Zone::Rough as u8 {
            continue;
        }
        let (x, z) = (((k % m) * c + 2) as i32, ((k / m) * c + 2) as i32);
        if !stand_on(x, z) {
            continue;
        }
        if rd[((x / 2) as usize).min(g2 - 1) + g2 * ((z / 2) as usize).min(g2 - 1)] < r.cache_road {
            continue;
        }
        let (fx, fz) = (x as f32, z as f32);
        let mut l = vec![(st[0], st[1], 45.0), (ex[0], ex[1], 30.0)];
        l.extend(inp.camps.iter().map(|cp| (cp.0[0], cp.0[1], cp.1 + 30.0)));
        if !far_from(fx, fz, &l) {
            continue;
        }
        let dt = tp.iter().map(|p| (p[0] - fx).hypot(p[1] - fz)).fold(99.0f32, f32::min);
        let s = if dt < 12.0 { 3.0 } else { 0.0 } + if zn == Zone::High as u8 { 1.0 } else { 0.0 } + rng.next() * 2.0;
        cc.push((fx + 0.5, fz + 0.5, s));
    }
    cc.sort_by(|a, b| b.2.total_cmp(&a.2));
    for (x, z, _) in cc {
        if t.caches.len() >= r.caches {
            break;
        }
        let l: Vec<(f32, f32, f32)> = t.caches.iter().map(|o| (o[0], o[1], 50.0)).collect();
        if far_from(x, z, &l) {
            t.caches.push([x, z]);
        }
    }
    // 6. the mine spots: on the road at the chokepoints, and where the road passes a camp (more with the sector's tier)
    let cap = if inp.tier <= 1 { 1 } else { usize::from(inp.tier) * 2 };
    for ch in t.chokes.clone() {
        if t.mines.len() < cap && rng.next() < 0.75 {
            t.mines.push(MineSpot { x: ch[0], z: ch[1], at: true });
        }
    }
    for cp in inp.camps {
        if t.mines.len() >= cap || rng.next() > 0.55 {
            continue;
        }
        let mut best: Option<(f32, f32, f32)> = None;
        for p in inp.road_paths {
            for &[x, z] in p {
                let d = (x as f32 - cp.0[0]).hypot(z as f32 - cp.0[1]);
                if d > cp.1 + 6.0 && best.is_none_or(|b| d < b.2) {
                    best = Some((x as f32 + 0.5, z as f32 + 0.5, d));
                }
            }
        }
        if let Some((x, z, _)) = best {
            let mut l = vec![(st[0], st[1], 40.0)];
            l.extend(t.mines.iter().map(|o| (o.x, o.z, 12.0)));
            if far_from(x, z, &l) {
                t.mines.push(MineSpot { x, z, at: false });
            }
        }
    }
    t
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rules() -> TacRules {
        TacRules { high_q: 0.75, overlook_prom: 2.5, overlooks: 5, overlook_gap: 40.0, choke_w: 12.0, cache_road: 26.0, caches: 2, cliff: 3.0, ford_m: 0.4, deep_m: 1.0 }
    }

    /// A 160 m square: a hill at (120, 120), woods at the top left, a road along z = 80 squeezed by deep water.
    fn land() -> (usize, Vec<f32>, Vec<f32>, Vec<u8>, Vec<u8>, Vec<Vec<[i32; 2]>>) {
        let n = 160;
        let mut hf = vec![0.0f32; n * n];
        let mut wt = vec![-1.0f32; n * n];
        let mut trees = vec![0u8; n * n];
        let mut road = vec![0u8; n * n];
        for z in 0..n {
            for x in 0..n {
                let d = ((x as f32 - 120.0).powi(2) + (z as f32 - 120.0).powi(2)).sqrt();
                hf[x + n * z] = (8.0 - d * 0.5).max(0.0);
                if x < 50 && z > 110 && (x + z) % 3 == 0 {
                    trees[x + n * z] = 1;
                }
                if (60..100).contains(&x) && (z == 74 || z == 75 || z == 85 || z == 86) {
                    wt[x + n * z] = 2.0; // deep water both sides of the road
                }
            }
        }
        let path: Vec<[i32; 2]> = (5..155).map(|x| [x, 80]).collect();
        for p in &path {
            road[p[0] as usize + n * p[1] as usize] = 1;
        }
        (n, hf, wt, trees, road, vec![path])
    }

    #[test]
    fn a_map_has_its_zones_its_overlook_its_choke_its_trail_and_its_mines() {
        let (n, hf, wt, trees, road, paths) = land();
        let bld = vec![0u8; n * n];
        let camps = [([20.0, 40.0], 8.0)];
        let inp = TacInput { n, hf: &hf, wt: &wt, bld: &bld, trees: &trees, road: &road, road_paths: &paths, start: [10.0, 10.0], exit: [150.0, 20.0], camps: &camps, tier: 2 };
        let t = build(&inp, &rules(), 7);
        assert_eq!(t.m, 40);
        assert_eq!(t.zone_at(120.0, 120.0), Some(Zone::High as u8), "the hilltop");
        assert_eq!(t.zone_at(10.0, 150.0), Some(Zone::Forest as u8));
        assert_eq!(t.zone_at(200.0, 0.0), None);
        assert!(!t.overlooks.is_empty() && (t.overlooks[0].x - 120.0).abs() < 6.0, "{:?}", t.overlooks);
        assert!(t.chokes.iter().any(|c| (60.0..100.0).contains(&c[0]) && c[2] <= 21.6), "the road between the waters: {:?}", t.chokes);
        // over each chokepoint an ambush post 9-15 m off, not on the road, facing it (js tacmap.js step 5)
        assert_eq!(t.ambush.len(), t.chokes.len(), "a post over each: {:?}", t.ambush);
        for a in &t.ambush {
            let d = (a.x - a.choke[0]).hypot(a.z - a.choke[1]);
            assert!((8.0..16.5).contains(&d), "9-15 m off its chokepoint: {d:.1}");
            assert_eq!(road[a.x as usize + n * a.z as usize], 0, "off the road");
            let to = (a.choke[0] - a.x).atan2(a.choke[1] - a.z);
            assert!((to - a.face).abs() < 1e-3, "facing it");
        }
        assert!(t.trail.len() > 10, "a way on foot");
        let last = t.trail.last().unwrap();
        assert!((last[0] - 150.0).hypot(last[1] - 20.0) < 12.0, "to the exit: {last:?}");
        assert!(t.mines.len() <= 4);
        assert_eq!(t, build(&inp, &rules(), 7), "the same map, the same dice");
    }

    #[test]
    fn a_map_with_no_road_still_has_its_trail_and_no_choke() {
        let (n, hf, wt, trees, _, _) = land();
        let bld = vec![0u8; n * n];
        let inp = TacInput { n, hf: &hf, wt: &wt, bld: &bld, trees: &trees, road: &[], road_paths: &[], start: [10.0, 10.0], exit: [150.0, 20.0], camps: &[], tier: 1 };
        let t = build(&inp, &rules(), 3);
        assert!(t.chokes.is_empty() && t.mines.is_empty());
        assert!(!t.trail.is_empty());
        assert!(t.caches.len() <= 2);
    }
}
