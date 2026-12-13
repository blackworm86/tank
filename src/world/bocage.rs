//! The countryside's grammar (design/campagna.md): «Bocage», closed fields. A lattice of fields 35-50 m across, each a
//! room; their borders straight and broken (man-made): hedgerows on earth banks no hull and no man climbs (gates for
//! all, foot gaps for the men), dry stone walls the men step over and the hulls pass at gates, low hedges of bushes
//! everyone goes through. A sunken lane runs from the start to the exit between two banks, gated on its flanks. Two
//! farms, a copse or two, the raiders' camp in a far field. «Campi e fiume» is the countryside's older plan, laid by
//! [`super::modular::plan`] when this grammar's pick is [`FIELDS`].

use bevy::math::Vec2;
use serde::{Deserialize, Serialize};

use super::{
    modular::{self, Layout, Lot, ModCfg, Way},
    noise::{LandRng, fbm, hash2},
    plot::{BuildCfg, Plot},
    roads,
};

/// config/modules.toml `[campagna]`: the closed fields' lattice, borders, lane and fields.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct BocageCfg {
    /// The impianti's weights, «Bocage» and «Campi e fiume» ...
    pub layouts: Vec<f64>,
    /// ... or the one every seed takes ([`BOCAGE`], [`FIELDS`]; for the tests and `--layout`).
    #[serde(default)]
    pub force_layout: Option<usize>,
    /// Fields a side of the lattice.
    pub lattice: usize,
    /// How far a field's corner strays from the lattice, metres.
    pub jitter_m: f32,
    /// A hedgerow's bank: its height, metres (over what the tank and the men climb) ...
    pub bank_h_m: [f32; 2],
    /// ... and its width, metres.
    pub bank_w_m: f32,
    /// A dry stone wall's height, metres (the men step over it and crouch behind it).
    pub wall_h_m: f32,
    /// The borders' weights: bank, wall, low hedge.
    pub borders: [f32; 3],
    /// A gate's width, metres, and the chance a bank or a wall not needed for the hulls' way has one anyway.
    pub gate_w_m: f32,
    /// See `gate_w_m`.
    pub extra_gate_p: f32,
    /// A foot gap in a bank every this many metres, this wide, the bank left this high in it.
    pub foot_every_m: f32,
    /// See `foot_every_m`.
    pub foot_w_m: f32,
    /// See `foot_every_m`.
    pub foot_h_m: f32,
    /// The sunken lane: its half width, how far it lies under the fields, metres, and the chance of a gate on each
    /// flank of each of its stretches.
    pub lane_half_m: f32,
    /// See `lane_half_m`.
    pub lane_sink_m: f32,
    /// See `lane_half_m`.
    pub lane_gate_p: f32,
    /// The fields' roll, metres.
    pub roll_m: f32,
    /// The chance of a tree a metre on a bank's crown.
    pub bank_tree_p: f32,
    /// How many copses.
    pub copses: [u32; 2],
    /// The fields' weights: ploughed, wheat, pasture.
    pub fields: [f32; 3],
    /// A ploughed field's soil, its furrows' and a wheat field's colours, sRGB.
    pub plough_col: u32,
    /// See `plough_col`.
    pub furrow_col: u32,
    /// See `plough_col`.
    pub wheat_col: u32,
    /// Lone trees a pasture.
    pub pasture_trees: u32,
    /// A dry stone wall's grey, sRGB.
    pub wall_col: u32,
    /// C-S4: the raiders' ambush posts, at most this many, at a bank's foot beside its gate on the side away from the
    /// start, this far along from the gate's middle and this far from the bank's line, metres, this far apart and
    /// from the start at least.
    pub ambushes: usize,
    /// See `ambushes`.
    pub ambush_along_m: f32,
    /// See `ambushes`.
    pub ambush_off_m: f32,
    /// See `ambushes`.
    pub ambush_gap_m: f32,
}

/// «Bocage».
pub const BOCAGE: usize = 0;
/// «Campi e fiume»: the countryside's older plan ([`super::modular::plan`]).
pub const FIELDS: usize = 1;

/// What a field's border is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BorderKind {
    /// A hedgerow on an earth bank: no one climbs it; gates and foot gaps.
    Bank,
    /// A dry stone wall: the men step over, the hulls pass at gates.
    Wall,
    /// Bushes alone: everyone through, the tank crushes them.
    Hedge,
}

/// One border between two fields.
#[derive(Clone, Debug)]
pub struct Border {
    /// Its ends, metres.
    pub a: Vec2,
    /// See `a`.
    pub b: Vec2,
    /// What it is.
    pub kind: BorderKind,
    /// A bank's or a wall's height, metres.
    pub h: f32,
    /// Its gates' middles, metres along it from `a`.
    pub gates: Vec<f32>,
}

/// What a field holds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum FieldKind {
    /// Ploughed, its furrows along this direction.
    Ploughed(Vec2),
    /// Wheat.
    Wheat,
    /// Pasture with a few lone trees.
    Pasture,
    /// A copse.
    Copse,
}

/// The closed fields of a stage of the countryside's grammar.
#[derive(Clone, Debug)]
pub struct Farmland {
    /// Fields a side.
    pub k: usize,
    /// The fields' corners, `(k + 1)²`, row by row.
    pub corners: Vec<Vec2>,
    /// The borders but the lane's.
    pub borders: Vec<Border>,
    /// The sunken lane's corners, the start to the exit.
    pub lane: Vec<Vec2>,
    /// Its banks' height over the fields, metres.
    pub lane_bank_h: f32,
    /// Each stretch of the lane's gates' middles along it, metres, on its left and on its right.
    pub lane_gates: Vec<[Vec<f32>; 2]>,
    /// Each field's kind, `k²`, row by row.
    pub fields: Vec<FieldKind>,
    /// Ground no border crosses (the farms', the camp's, the start's and the exit's tiles), min and max corners.
    pub yards: Vec<(Vec2, Vec2)>,
    /// C-S4: the raiders' ambush posts, each where it lies (x, z) and its bearing to the gate it watches (radians, 0
    /// toward +z).
    pub ambushes: Vec<[f32; 3]>,
    /// The camp, the start and the exit.
    pub camp: Vec2,
    /// See `camp`.
    pub start: Vec2,
    /// See `camp`.
    pub exit: Vec2,
}

impl Farmland {
    fn corner(&self, i: usize, j: usize) -> Vec2 {
        self.corners[i + (self.k + 1) * j]
    }

    /// The field holding `q`, if any.
    pub fn field_of(&self, q: Vec2) -> Option<usize> {
        let sp = self.corners[1].x.max(1.0);
        let (ci, cj) = ((q.x / sp) as i32, (q.y / sp) as i32);
        for j in (cj - 1).max(0)..=(cj + 1).min(self.k as i32 - 1) {
            for i in (ci - 1).max(0)..=(ci + 1).min(self.k as i32 - 1) {
                let (i, j) = (i as usize, j as usize);
                let quad = [self.corner(i, j), self.corner(i + 1, j), self.corner(i + 1, j + 1), self.corner(i, j + 1)];
                if (0..4).all(|e| {
                    let (a, b) = (quad[e], quad[(e + 1) % 4]);
                    (b - a).perp_dot(q - a) >= 0.0
                }) {
                    return Some(i + self.k * j);
                }
            }
        }
        None
    }

    /// The field's middle.
    pub fn mid(&self, f: usize) -> Vec2 {
        let (i, j) = (f % self.k, f / self.k);
        (self.corner(i, j) + self.corner(i + 1, j) + self.corner(i + 1, j + 1) + self.corner(i, j + 1)) / 4.0
    }

    fn in_yard(&self, q: Vec2) -> bool {
        self.yards.iter().any(|(lo, hi)| q.x >= lo.x && q.y >= lo.y && q.x <= hi.x && q.y <= hi.y)
    }

    /// The nearest stretch of the lane to `q`: its distance, the stretch, how far along it, and the side (0 left, 1
    /// right).
    pub fn lane_near(&self, q: Vec2) -> (f32, usize, f32, usize) {
        let mut best = (f32::INFINITY, 0, 0.0, 0);
        for s in 0..self.lane.len().saturating_sub(1) {
            let (a, b) = (self.lane[s], self.lane[s + 1]);
            let len = a.distance(b).max(1e-3);
            let u = (b - a) / len;
            let v = q - a;
            let along = v.dot(u).clamp(0.0, len);
            let d = (v - u * along).length();
            if d < best.0 {
                best = (d, s, along, usize::from(u.perp_dot(v) < 0.0));
            }
        }
        best
    }

    /// What the lane makes of cell `q`'s ground, over the field's level, and whether it is a bank's crown: the floor
    /// (`-sink`), a bank's top, a gate's ramp, a foot gap; `None` off the lane's band.
    pub fn lane_cell(&self, bc: &BocageCfg, q: Vec2) -> Option<(f32, bool)> {
        let (d, s, along, side) = self.lane_near(q);
        let (lh, bw) = (bc.lane_half_m, bc.bank_w_m);
        if d <= lh {
            return Some((-bc.lane_sink_m, false));
        }
        if d > lh + bw + 1.0 {
            return None;
        }
        let len = self.lane[s].distance(self.lane[s + 1]);
        let inside = along > 0.01 && along < len - 0.01;
        let gate = inside && self.lane_gates[s][side].iter().any(|&g| (along - g).abs() <= bc.gate_w_m / 2.0);
        if gate {
            // the floor rises to the field across the bank's band
            return Some((-bc.lane_sink_m * (1.0 - (d - lh) / (bw + 1.0)).max(0.0), false));
        }
        if d > lh + bw || self.in_yard(q) {
            return None;
        }
        Some(if foot_gap(bc, along, len) { (bc.foot_h_m, false) } else { (self.lane_bank_h, true) })
    }

    /// What a border makes of cell `q`'s ground over the field's level, what it is, and whether it bears bushes (a
    /// bank's crown, a low hedge); `None` where no border stands. The lane's band and the yards are left alone.
    pub fn border_cell(&self, bc: &BocageCfg, q: Vec2) -> Option<(f32, BorderKind, bool)> {
        let mut best: Option<(f32, BorderKind, bool)> = None;
        for br in &self.borders {
            let reach = match br.kind {
                BorderKind::Bank => bc.bank_w_m / 2.0,
                BorderKind::Wall => 0.71,
                BorderKind::Hedge => 1.0,
            };
            let (lo, hi) = (br.a.min(br.b) - Vec2::splat(reach + 1.0), br.a.max(br.b) + Vec2::splat(reach + 1.0));
            if q.x < lo.x || q.y < lo.y || q.x > hi.x || q.y > hi.y {
                continue;
            }
            let len = br.a.distance(br.b).max(1e-3);
            let u = (br.b - br.a) / len;
            let v = q - br.a;
            let along = v.dot(u).clamp(0.0, len);
            if (v - u * along).length() > reach {
                continue;
            }
            if br.gates.iter().any(|&g| (along - g).abs() <= bc.gate_w_m / 2.0) {
                continue;
            }
            let cell = match br.kind {
                BorderKind::Bank if foot_gap(bc, along, len) => (bc.foot_h_m, br.kind, false),
                BorderKind::Bank => (br.h, br.kind, true),
                BorderKind::Wall => (br.h, br.kind, false),
                BorderKind::Hedge => (0.0, br.kind, true),
            };
            if best.is_none_or(|b| cell.0 > b.0) {
                best = Some(cell);
            }
        }
        best.filter(|_| !self.in_yard(q) && self.lane_near(q).0 > bc.lane_half_m + bc.bank_w_m + 0.5)
    }
}

/// Whether `along` metres down a bank `len` long falls in a foot gap (every `foot_every_m`, clear of its ends).
fn foot_gap(bc: &BocageCfg, along: f32, len: f32) -> bool {
    let n = (len / bc.foot_every_m).floor();
    if n < 1.0 {
        return false;
    }
    let step = len / n;
    let off = (along - step / 2.0).rem_euclid(step);
    off.min(step - off) <= bc.foot_w_m / 2.0 && along > 3.0 && along < len - 3.0
}

fn lerp(a: [f32; 2], v: f32) -> f32 {
    a[0] + (a[1] - a[0]) * v
}

/// The plan of a stage of the countryside's grammar from `seed`: «Bocage», or `None` for «Campi e fiume» (the older
/// plan, laid by the caller).
pub fn plan(c: &ModCfg, bc: &BocageCfg, seed: u64, look: usize) -> Option<Layout> {
    let pick = bc.force_layout.unwrap_or_else(|| {
        let total: f64 = bc.layouts.iter().sum();
        let mut v = LandRng::new((seed as u32) ^ 0xb0ca_1a70).next_f64() * total;
        let mut k = 0;
        while k + 1 < bc.layouts.len() && v >= bc.layouts[k] {
            v -= bc.layouts[k];
            k += 1;
        }
        k
    });
    (pick == BOCAGE).then(|| plan_bocage(c, bc, seed, look))
}

/// A tiny union-find over the fields.
fn root(p: &mut [usize], mut i: usize) -> usize {
    while p[i] != i {
        p[i] = p[p[i]];
        i = p[i];
    }
    i
}

/// «Bocage»: the lattice, the lane along its lines, the borders and their gates (every field reached by the hulls),
/// the farms, the copses and the camp.
fn plan_bocage(c: &ModCfg, bc: &BocageCfg, seed: u64, look: usize) -> Layout {
    let g = c.tiles.max(7);
    let t = c.tile_m;
    let n = g * t;
    let (nf, tf) = (n as f32, t as f32);
    let mut rng = LandRng::new((seed as u32) ^ 0xb0ca_6e01);
    let mut r = move || rng.next_f64() as f32;
    let k = bc.lattice.max(4);
    let sp = nf / k as f32;
    // the corners, the inner ones strayed (the border ones along the border only)
    let mut corners = vec![Vec2::ZERO; (k + 1) * (k + 1)];
    for j in 0..=k {
        for i in 0..=k {
            let mut p = Vec2::new(i as f32 * sp, j as f32 * sp);
            if i > 0 && i < k {
                p.x += (r() - 0.5) * 2.0 * bc.jitter_m;
            }
            if j > 0 && j < k {
                p.y += (r() - 0.5) * 2.0 * bc.jitter_m;
            }
            corners[i + (k + 1) * j] = p;
        }
    }
    let cn = |i: usize, j: usize| corners[i + (k + 1) * j];
    // the lane up the lattice's lines, now and then a field aside
    let mut col = 1 + ((r() * (k - 1) as f32) as usize).min(k - 2);
    let mut path = vec![(col, 0usize)];
    for j in 1..k {
        path.push((col, j));
        if j + 1 < k && r() < 0.4 {
            col = if (r() < 0.5 && col > 1) || col + 1 >= k { col - 1 } else { col + 1 };
            path.push((col, j));
        }
    }
    path.push((col, k));
    let start = Vec2::new(cn(path[0].0, 0).x, tf / 2.0);
    let exit = Vec2::new(cn(col, k).x, nf - tf / 2.0);
    let mut lane = vec![start];
    lane.extend(path[1..path.len() - 1].iter().map(|&(i, j)| cn(i, j)));
    lane.push(exit);
    let lane_edge = |a: (usize, usize), b: (usize, usize)| path.windows(2).any(|w| (w[0] == a && w[1] == b) || (w[0] == b && w[1] == a));
    // the borders: every inner line of the lattice but the lane's, each between two fields
    let pick_kind = |v: f32| {
        let w = bc.borders;
        let v = v * (w[0] + w[1] + w[2]);
        if v < w[0] {
            BorderKind::Bank
        } else if v < w[0] + w[1] {
            BorderKind::Wall
        } else {
            BorderKind::Hedge
        }
    };
    let mut borders = Vec::new();
    let mut sides: Vec<(usize, usize)> = Vec::new();
    for j in 1..k {
        for i in 0..k {
            if !lane_edge((i, j), (i + 1, j)) {
                let kind = pick_kind(r());
                let h = if kind == BorderKind::Wall { bc.wall_h_m } else { lerp(bc.bank_h_m, r()) };
                borders.push(Border { a: cn(i, j), b: cn(i + 1, j), kind, h, gates: Vec::new() });
                sides.push((i + k * (j - 1), i + k * j));
            }
        }
    }
    for j in 0..k {
        for i in 1..k {
            if !lane_edge((i, j), (i, j + 1)) {
                let kind = pick_kind(r());
                let h = if kind == BorderKind::Wall { bc.wall_h_m } else { lerp(bc.bank_h_m, r()) };
                borders.push(Border { a: cn(i, j), b: cn(i, j + 1), kind, h, gates: Vec::new() });
                sides.push((i - 1 + k * j, i + k * j));
            }
        }
    }
    // the hulls' way through every field: the low hedges join their fields, then gates where a bank or a wall must
    // join two still apart (in a shuffled order), then a few more
    let mut parent: Vec<usize> = (0..k * k).collect();
    for (bi, br) in borders.iter().enumerate() {
        if br.kind == BorderKind::Hedge {
            let (a, b) = sides[bi];
            let (ra, rb) = (root(&mut parent, a), root(&mut parent, b));
            parent[ra] = rb;
        }
    }
    let mut order: Vec<usize> = (0..borders.len()).collect();
    for i in (1..order.len()).rev() {
        let j = ((r() * (i + 1) as f32) as usize).min(i);
        order.swap(i, j);
    }
    for &bi in &order {
        let (a, b) = sides[bi];
        let (ra, rb) = (root(&mut parent, a), root(&mut parent, b));
        if ra != rb && borders[bi].kind != BorderKind::Hedge {
            let at = borders[bi].a.distance(borders[bi].b) * (0.3 + 0.4 * r());
            borders[bi].gates.push(at);
            parent[ra] = rb;
        }
    }
    for br in &mut borders {
        if br.kind != BorderKind::Hedge && br.gates.is_empty() && r() < bc.extra_gate_p {
            let at = br.a.distance(br.b) * (0.3 + 0.4 * r());
            br.gates.push(at);
        }
    }
    // the lane's gates on its flanks, at least one on each side
    let mut lane_gates: Vec<[Vec<f32>; 2]> = Vec::new();
    for s in 0..lane.len() - 1 {
        let len = lane[s].distance(lane[s + 1]);
        let mut sg = [Vec::new(), Vec::new()];
        for side in &mut sg {
            if len > bc.gate_w_m + 10.0 && r() < bc.lane_gate_p {
                side.push(len * (0.3 + 0.4 * r()));
            }
        }
        lane_gates.push(sg);
    }
    for side in 0..2 {
        if lane_gates.iter().all(|g| g[side].is_empty()) {
            let longest = (0..lane.len() - 1).max_by(|&a, &b| lane[a].distance(lane[a + 1]).total_cmp(&lane[b].distance(lane[b + 1]))).unwrap_or(0);
            let len = lane[longest].distance(lane[longest + 1]);
            lane_gates[longest][side].push(len * 0.5);
        }
    }
    // the fields
    let fw = bc.fields;
    let mut fields: Vec<FieldKind> = (0..k * k)
        .map(|f| {
            let v = r() * (fw[0] + fw[1] + fw[2]);
            if v < fw[0] {
                let (i, j) = (f % k, f / k);
                let (e0, e1) = (cn(i + 1, j) - cn(i, j), cn(i, j + 1) - cn(i, j));
                FieldKind::Ploughed(if e0.length() >= e1.length() { e0.normalize_or(Vec2::X) } else { e1.normalize_or(Vec2::Y) })
            } else if v < fw[0] + fw[1] {
                FieldKind::Wheat
            } else {
                FieldKind::Pasture
            }
        })
        .collect();
    // the tiles: the lane's, the start's and the exit's; the camp in a far field off the lane, two farms in the middle
    let tile_of = |p: Vec2| ((p.x.max(0.0) as usize) / t).min(g - 1) + g * ((p.y.max(0.0) as usize) / t).min(g - 1);
    let mid_t = |i: usize| Vec2::new((i % g) as f32 * tf + tf / 2.0, (i / g) as f32 * tf + tf / 2.0);
    let pts = modular::resample(&lane, 2.0);
    let mut road_tile = vec![false; g * g];
    for p in &pts {
        road_tile[tile_of(*p)] = true;
    }
    let mut lot = vec![Lot::Open; g * g];
    lot[tile_of(start)] = Lot::Start;
    lot[tile_of(exit)] = Lot::Exit;
    let field_mid = |f: usize| (cn(f % k, f / k) + cn(f % k + 1, f / k) + cn(f % k + 1, f / k + 1) + cn(f % k, f / k + 1)) / 4.0;
    let free = |lot: &[Lot], f: usize| {
        let ti = tile_of(field_mid(f));
        lot[ti] == Lot::Open && !road_tile[ti] && (ti % g) > 0 && (ti % g) < g - 1
    };
    let lane_d = |q: Vec2| pts.iter().map(|p| p.distance(q)).fold(f32::INFINITY, f32::min);
    let mut cands: Vec<usize> = (0..k).map(|i| i + k * (k - 2)).filter(|&f| free(&lot, f) && lane_d(field_mid(f)) > 30.0).collect();
    if cands.is_empty() {
        cands = (0..k).map(|i| i + k * (k - 2)).filter(|&f| free(&lot, f)).collect();
    }
    let camp_f = cands[((r() * cands.len() as f32) as usize).min(cands.len().saturating_sub(1))];
    let camp = mid_t(tile_of(field_mid(camp_f)));
    lot[tile_of(camp)] = Lot::Outpost;
    let yard = |ti: usize| {
        let m = mid_t(ti);
        (m - Vec2::splat(tf / 2.0 + 3.0), m + Vec2::splat(tf / 2.0 + 3.0))
    };
    let mut yards = vec![yard(tile_of(start)), yard(tile_of(exit)), yard(tile_of(camp))];
    let mut farm_c: Vec<usize> = (k * 2..k * (k - 2)).filter(|&f| free(&lot, f)).collect();
    for _ in 0..2 {
        if farm_c.is_empty() {
            break;
        }
        let f = farm_c.swap_remove(((r() * farm_c.len() as f32) as usize).min(farm_c.len() - 1));
        let ti = tile_of(field_mid(f));
        if lot[ti] != Lot::Open {
            continue;
        }
        lot[ti] = Lot::Farm;
        yards.push(yard(ti));
        fields[f] = FieldKind::Pasture;
        farm_c.retain(|&o| {
            let to = tile_of(field_mid(o));
            (to % g).abs_diff(ti % g) > 1 || (to / g).abs_diff(ti / g) > 1
        });
    }
    // the copses, in fields of no lot of their own
    let span = bc.copses[1].saturating_sub(bc.copses[0]);
    let nc = bc.copses[0] + ((r() * (span + 1) as f32) as u32).min(span);
    let mut copse_c: Vec<usize> = (k..k * (k - 1)).filter(|&f| free(&lot, f) && lane_d(field_mid(f)) > 12.0).collect();
    for _ in 0..nc {
        if copse_c.is_empty() {
            break;
        }
        let f = copse_c.swap_remove(((r() * copse_c.len() as f32) as usize).min(copse_c.len() - 1));
        fields[f] = FieldKind::Copse;
    }
    // C-S4: the ambush posts: beside a gate in a bank (a field's or the lane's), at the bank's foot on the side away
    // from the start, watching the gate the hulls must come through; the farther gates first, kept apart
    let mut gates: Vec<(Vec2, Vec2, Vec2)> = Vec::new();
    for br in borders.iter().filter(|b| b.kind == BorderKind::Bank) {
        let u = (br.b - br.a).normalize_or(Vec2::X);
        for &gd in &br.gates {
            let gp = br.a + u * gd;
            let side = Vec2::new(-u.y, u.x);
            let far = if side.dot(gp - start) >= 0.0 { side } else { -side };
            gates.push((gp, u, far));
        }
    }
    for (s, sg) in lane_gates.iter().enumerate() {
        let u = (lane[s + 1] - lane[s]).normalize_or(Vec2::Y);
        for (side, list) in sg.iter().enumerate() {
            let out = if side == 0 { Vec2::new(-u.y, u.x) } else { Vec2::new(u.y, -u.x) };
            for &gd in list {
                gates.push((lane[s] + u * gd + out * (bc.lane_half_m + bc.bank_w_m / 2.0), u, out));
            }
        }
    }
    gates.sort_by(|a, b| b.0.distance(start).total_cmp(&a.0.distance(start)));
    let mut ambushes: Vec<[f32; 3]> = Vec::new();
    for (gp, u, far) in gates {
        if ambushes.len() >= bc.ambushes || gp.distance(start) < bc.ambush_gap_m {
            continue;
        }
        let along = if r() < 0.5 { bc.ambush_along_m } else { -bc.ambush_along_m };
        let at = gp + far * bc.ambush_off_m + u * along;
        let inside = at.x > 4.0 && at.y > 4.0 && at.x < nf - 4.0 && at.y < nf - 4.0;
        if !inside || yards.iter().any(|(lo, hi)| at.x >= lo.x && at.y >= lo.y && at.x <= hi.x && at.y <= hi.y) || ambushes.iter().any(|a| Vec2::new(a[0], a[1]).distance(at) < bc.ambush_gap_m) {
            continue;
        }
        let face = (gp.x - at.x).atan2(gp.y - at.y);
        ambushes.push([at.x, at.y, face]);
    }
    let lane_bank_h = lerp(bc.bank_h_m, r());
    let mut lay = Layout::bare(g, t, look, lot, road_tile, vec![Way::bare(pts, roads::TRACK)], start, exit, Some(camp));
    lay.farm = Some(Farmland { k, corners, borders, lane, lane_bank_h, lane_gates, fields, yards, ambushes, camp, start, exit });
    lay
}

/// The ground of a «Bocage» stage on its 1 m cells: the fields gently rolling, the lane sunk between its banks, the
/// banks and the walls on the fields' borders; no water; the lane's profile.
pub fn ground(c: &ModCfg, lay: &Layout, fl: &Farmland, b: &BuildCfg, base_m: f32, seed: u64) -> (Vec<f32>, Vec<f32>, Vec<Vec<f32>>) {
    let n = lay.side;
    let (g0, _) = modular::heights(c, base_m);
    let water = vec![-1.0f32; n * n];
    let Some(bc) = c.campagna.as_ref() else {
        return (vec![g0; n * n], water, lay.ways.iter().map(|w| vec![g0; w.pts.len()]).collect());
    };
    let q = |h: f32| (h * 4.0).round() / 4.0;
    let s = seed as i32;
    let mut field = vec![0.0f32; n * n];
    for z in 0..n {
        for x in 0..n {
            field[x + n * z] = q(g0 + (fbm(x as f64 / 60.0, z as f64 / 60.0, s ^ 0xb0c4, 3) as f32 - 0.5) * 2.0 * bc.roll_m);
        }
    }
    let mut hf = field.clone();
    for z in 0..n {
        for x in 0..n {
            let i = x + n * z;
            let p = Vec2::new(x as f32 + 0.5, z as f32 + 0.5);
            if let Some((dh, _)) = fl.lane_cell(bc, p) {
                hf[i] = q(field[i] + dh);
            } else if let Some((dh, _, _)) = fl.border_cell(bc, p) {
                // a bank or a wall stands on the higher of its two sides: its full height from either
                let (x0, x1, z0, z1) = (x.saturating_sub(3), (x + 3).min(n - 1), z.saturating_sub(3), (z + 3).min(n - 1));
                let base = (z0..=z1).flat_map(|zz| (x0..=x1).map(move |xx| xx + n * zz)).map(|j| field[j]).fold(field[i], f32::max);
                hf[i] = q(base + dh);
            }
        }
    }
    // the lane's profile: its floor's heights along it, at its grade, laid on its carriageway only (its banks stay)
    let at = |p: Vec2| (p.x.max(0.0) as usize).min(n - 1) + n * (p.y.max(0.0) as usize).min(n - 1);
    let mut profiles = Vec::new();
    for w in &lay.ways {
        let mm = w.pts.len();
        let raw: Vec<f32> = w.pts.iter().map(|p| field[at(*p)] - bc.lane_sink_m).collect();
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
        let (d, k) = modular::near_line(n, &w.pts, wd / 2.0 + 1.0);
        for i in 0..n * n {
            if d[i] <= bc.lane_half_m {
                hf[i] = profiles[wi][k[i] as usize];
            }
        }
    }
    (hf, water, profiles)
}

/// The ground painted from above: the ploughed fields' soil and furrows, the wheat, the walls' stone; a metre a cell,
/// `n` a side.
pub fn paint_masks(c: &ModCfg, fl: &Farmland, n: usize) -> [Vec<bool>; 4] {
    let mut out = [vec![false; n * n], vec![false; n * n], vec![false; n * n], vec![false; n * n]];
    let Some(bc) = c.campagna.as_ref() else { return out };
    for z in 0..n {
        for x in 0..n {
            let i = x + n * z;
            let p = Vec2::new(x as f32 + 0.5, z as f32 + 0.5);
            if fl.lane_cell(bc, p).is_some() || fl.in_yard(p) {
                continue;
            }
            match fl.border_cell(bc, p) {
                Some((_, BorderKind::Wall, _)) => {
                    out[3][i] = true;
                    continue;
                }
                Some(_) => continue,
                None => {}
            }
            match fl.field_of(p).map(|f| fl.fields[f]) {
                Some(FieldKind::Ploughed(axis)) => {
                    let across = Vec2::new(-axis.y, axis.x).dot(p);
                    if across.rem_euclid(2.0) < 1.0 {
                        out[1][i] = true;
                    } else {
                        out[0][i] = true;
                    }
                }
                Some(FieldKind::Wheat) => out[2][i] = true,
                _ => {}
            }
        }
    }
    out
}

/// Dresses a «Bocage» stage: bushes and trees on the banks' crowns and in the low hedges, the copses, the pastures'
/// lone trees.
pub fn dress(p: &mut Plot, lay: &Layout, fl: &Farmland, c: &ModCfg, seed: u64, wood: &mut [u8]) {
    let Some(bc) = c.campagna.as_ref() else { return };
    let n = lay.side;
    let s = seed as i32;
    for z in 0..n {
        for x in 0..n {
            let i = x + n * z;
            let q = Vec2::new(x as f32 + 0.5, z as f32 + 0.5);
            let crown = match fl.lane_cell(bc, q) {
                Some((_, crown)) => crown,
                None => fl.border_cell(bc, q).is_some_and(|(_, _, crown)| crown),
            };
            if crown {
                let tree = hash2(x as i32, z as i32, 0xb0c) < f64::from(bc.bank_tree_p);
                wood[i] = if tree { 2 } else { 3 };
                continue;
            }
            if let Some(f) = fl.field_of(q).filter(|&f| fl.fields[f] == FieldKind::Copse) {
                // a frayed copse, thinner toward its field's borders
                let e = (fl.mid(f).distance(q) / (fl.corners[1].x * 0.5)).min(1.2);
                let v = fbm(f64::from(x as u32) / 9.0, f64::from(z as u32) / 9.0, s ^ 0x0c0b, 2) * 0.8 + f64::from(1.0 - e) * 0.6;
                if v > 0.55 && fl.border_cell(bc, q).is_none() {
                    wood[i] = 1;
                }
            }
        }
    }
    // the pastures' lone trees, each a trunk in a ring of bushes, off the borders and the lane
    let mut rng = LandRng::new((seed as u32) ^ 0xb0ca_d4e5);
    for f in 0..fl.fields.len() {
        if fl.fields[f] != FieldKind::Pasture {
            continue;
        }
        let m = fl.mid(f);
        for _ in 0..bc.pasture_trees {
            let a = rng.next_f64() as f32 * std::f32::consts::TAU;
            let rr = 5.0 + rng.next_f64() as f32 * 12.0;
            let at = m + Vec2::new(a.cos(), a.sin()) * rr;
            let (cx, cz) = (at.x as i32, at.y as i32);
            for dz in -2..=2i32 {
                for dx in -2..=2i32 {
                    let (x, z) = (cx + dx, cz + dz);
                    let q = Vec2::new(x as f32 + 0.5, z as f32 + 0.5);
                    if dx * dx + dz * dz <= 4 && p.in_map(x, z) && fl.lane_near(q).0 > bc.lane_half_m + bc.bank_w_m + 2.0 && !fl.in_yard(q) {
                        let i = x as usize + n * z as usize;
                        if wood[i] == 0 {
                            wood[i] = if dx * dx + dz * dz <= 1 { 2 } else { 3 };
                        }
                    }
                }
            }
        }
    }
}
