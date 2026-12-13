//! The countryside's grammar (design/campagna.md): «Bocage», closed fields. A lattice of fields 35-50 m across, each a
//! room; their borders straight and broken (man-made): hedgerows on earth banks no hull and no man climbs (gates for
//! all, foot gaps for the men), dry stone walls the men step over and the hulls pass at gates, low hedges of bushes
//! everyone goes through. A sunken lane runs from the start to the exit between two banks, gated on its flanks. Two
//! farms, a copse or two, the raiders' camp in a far field. «Campi e fiume» is the countryside's older plan, laid by
//! [`super::modular::plan`] when this grammar's pick is [`FIELDS`].

use bevy::math::Vec2;
use serde::{Deserialize, Serialize};

use super::{
    fine::fm,
    house::{self, House, Lived, Roof},
    kit,
    modular::{self, Layout, Lot, ModCfg, Way, free, sandbags},
    noise::{LandRng, fbm, hash2},
    plot::{BuildCfg, Pave, Plot, Prop, PropKind},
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
    /// «Cascina a corte»: fields a side of its lattice (the irrigated plain's fields are larger).
    pub court_lattice: usize,
    /// Its irrigation ditches: their width, how deep under the field (over what the tank and the men climb), the
    /// water in them, metres ...
    pub ditch_w_m: f32,
    /// See `ditch_w_m`.
    pub ditch_d_m: f32,
    /// See `ditch_w_m`.
    pub ditch_water_m: f32,
    /// ... and the chance a field's border is a low hedge instead.
    pub ditch_hedge_p: f32,
    /// A poplar every this many metres along a ditch (on one side) and along the drive (on both).
    pub poplar_every_m: f32,
    /// The walled court: its half sizes across and along the drive, metres, its wings' depth, metres, and how far up
    /// the stage it stands (a fraction of its length).
    pub court_half_m: [f32; 2],
    /// See `court_half_m`.
    pub court_wing_m: i32,
    /// See `court_half_m`.
    pub court_at: f32,
}

/// «Bocage».
pub const BOCAGE: usize = 0;
/// «Campi e fiume»: the countryside's older plan ([`super::modular::plan`]).
pub const FIELDS: usize = 1;
/// «Cascina a corte»: a walled farmstead in the middle of an irrigated plain, a poplar-lined drive to its gate,
/// ditches the men crawl along.
pub const CASCINA: usize = 2;

/// What a field's border is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BorderKind {
    /// A hedgerow on an earth bank: no one climbs it; gates and foot gaps.
    Bank,
    /// A dry stone wall: the men step over, the hulls pass at gates.
    Wall,
    /// Bushes alone: everyone through, the tank crushes them.
    Hedge,
    /// An irrigation ditch («Cascina a corte»): sunk deeper than the men climb, water in its bottom; the men down and
    /// up it at its steps (the foot gaps) and across it dry at its culverts (the gates); the hulls cross it anywhere,
    /// slowly, down and up its sides (a real tank crosses a ditch 3 m wide).
    Ditch,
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
    /// A bank's or a wall's height, a ditch's depth, metres.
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
    /// «Cascina a corte»: the lane is a drive at the fields' level between two ditches (their culverts its gates) ...
    pub drive: bool,
    /// ... and the walled court across it: its middle and its half sizes, metres.
    pub court: Option<(Vec2, Vec2)>,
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

    /// How far beyond its carriageway the lane's band reaches: its banks, or the drive's ditches.
    fn band(&self, bc: &BocageCfg) -> f32 {
        if self.drive { bc.ditch_w_m } else { bc.bank_w_m }
    }

    /// Whether `q` lies in a yard (the farms', the camp's, the court's, the start's and the exit's).
    pub fn in_yard(&self, q: Vec2) -> bool {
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
        if self.drive {
            // the drive at the fields' level, a ditch on each side, filled at its culverts
            if d <= lh {
                return Some((0.0, false));
            }
            if d > lh + bc.ditch_w_m {
                return None;
            }
            let len = self.lane[s].distance(self.lane[s + 1]);
            let inside = along > 0.01 && along < len - 0.01;
            if (inside && self.lane_gates[s][side].iter().any(|&g| (along - g).abs() <= bc.gate_w_m / 2.0)) || self.in_yard(q) {
                return None;
            }
            return Some((if foot_gap(bc, along, len) { -bc.ditch_d_m / 2.0 } else { -bc.ditch_d_m }, false));
        }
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
                BorderKind::Ditch => bc.ditch_w_m / 2.0,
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
                BorderKind::Ditch if foot_gap(bc, along, len) => (-br.h / 2.0, br.kind, false),
                BorderKind::Ditch => (-br.h, br.kind, false),
            };
            if best.is_none_or(|b| cell.0 > b.0) {
                best = Some(cell);
            }
        }
        best.filter(|_| !self.in_yard(q) && self.lane_near(q).0 > bc.lane_half_m + self.band(bc) + 0.5)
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
    match pick {
        BOCAGE => Some(plan_bocage(c, bc, seed, look, false)),
        CASCINA => Some(plan_bocage(c, bc, seed, look, true)),
        _ => None,
    }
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
/// the farms, the copses and the camp. With `court`, «Cascina a corte»: larger fields bordered by ditches (low hedges
/// now and then), the lane a straight drive at the fields' level between two ditches, up the middle line from the
/// start to the exit through the walled court that stands across it, the camp in the court, one farm.
fn plan_bocage(c: &ModCfg, bc: &BocageCfg, seed: u64, look: usize, court: bool) -> Layout {
    let g = c.tiles.max(7);
    let t = c.tile_m;
    let n = g * t;
    let (nf, tf) = (n as f32, t as f32);
    let mut rng = LandRng::new((seed as u32) ^ 0xb0ca_6e01);
    let mut r = move || rng.next_f64() as f32;
    let k = if court { bc.court_lattice.max(4) } else { bc.lattice.max(4) };
    let sp = nf / k as f32;
    let ic = k / 2;
    // the corners, the inner ones strayed (the border ones along the border only)
    let mut corners = vec![Vec2::ZERO; (k + 1) * (k + 1)];
    for j in 0..=k {
        for i in 0..=k {
            let mut p = Vec2::new(i as f32 * sp, j as f32 * sp);
            if i > 0 && i < k && !(court && i == ic) {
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
    let mut col = if court { ic } else { 1 + ((r() * (k - 1) as f32) as usize).min(k - 2) };
    let mut path = vec![(col, 0usize)];
    for j in 1..k {
        path.push((col, j));
        if !court && j + 1 < k && r() < 0.4 {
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
        if court {
            return if v < bc.ditch_hedge_p { BorderKind::Hedge } else { BorderKind::Ditch };
        }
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
                let h = match kind {
                    BorderKind::Wall => bc.wall_h_m,
                    BorderKind::Ditch => bc.ditch_d_m,
                    _ => lerp(bc.bank_h_m, r()),
                };
                borders.push(Border { a: cn(i, j), b: cn(i + 1, j), kind, h, gates: Vec::new() });
                sides.push((i + k * (j - 1), i + k * j));
            }
        }
    }
    for j in 0..k {
        for i in 1..k {
            if !lane_edge((i, j), (i, j + 1)) {
                let kind = pick_kind(r());
                let h = match kind {
                    BorderKind::Wall => bc.wall_h_m,
                    BorderKind::Ditch => bc.ditch_d_m,
                    _ => lerp(bc.bank_h_m, r()),
                };
                borders.push(Border { a: cn(i, j), b: cn(i, j + 1), kind, h, gates: Vec::new() });
                sides.push((i - 1 + k * j, i + k * j));
            }
        }
    }
    // the court across the drive, on the lattice's line `court_at` of the way up
    let jc = ((k as f32 * bc.court_at).round() as usize).clamp(2, k - 1);
    let court_at = court.then(|| (cn(ic, jc), Vec2::from(bc.court_half_m)));
    let in_court = |q: Vec2, m: f32| court_at.is_some_and(|(cc, h)| (q - cc).abs().cmple(h + Vec2::splat(m)).all());
    // a gate's place along a border, clear of the court (tried a few times)
    let gate_at = |br: &Border, r: &mut dyn FnMut() -> f32| {
        let (len, u) = (br.a.distance(br.b), (br.b - br.a).normalize_or(Vec2::X));
        let mut at = len * (0.3 + 0.4 * r());
        for _ in 0..8 {
            if !in_court(br.a + u * at, 8.0) {
                break;
            }
            at = len * (0.1 + 0.8 * r());
        }
        at
    };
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
            let at = gate_at(&borders[bi], &mut r);
            borders[bi].gates.push(at);
            parent[ra] = rb;
        }
    }
    for br in &mut borders {
        if br.kind != BorderKind::Hedge && br.gates.is_empty() && r() < bc.extra_gate_p {
            let at = gate_at(br, &mut r);
            br.gates.push(at);
        }
    }
    // the lane's gates on its flanks, at least one on each side
    let mut lane_gates: Vec<[Vec<f32>; 2]> = Vec::new();
    for s in 0..lane.len() - 1 {
        let len = lane[s].distance(lane[s + 1]);
        let mut sg = [Vec::new(), Vec::new()];
        for side in &mut sg {
            let at = len * (0.3 + 0.4 * r());
            if len > bc.gate_w_m + 10.0 && r() < bc.lane_gate_p && !in_court(lane[s] + (lane[s + 1] - lane[s]) * (at / len.max(1e-3)), 8.0) {
                side.push(at);
            }
        }
        lane_gates.push(sg);
    }
    for side in 0..2 {
        if lane_gates.iter().all(|g| g[side].is_empty()) {
            // (the drive's: on its first stretch, short of the court)
            let longest = if court { 0 } else { (0..lane.len() - 1).max_by(|&a, &b| lane[a].distance(lane[a + 1]).total_cmp(&lane[b].distance(lane[b + 1]))).unwrap_or(0) };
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
    let yard = |ti: usize| {
        let m = mid_t(ti);
        (m - Vec2::splat(tf / 2.0 + 3.0), m + Vec2::splat(tf / 2.0 + 3.0))
    };
    let mut yards = vec![yard(tile_of(start)), yard(tile_of(exit))];
    let camp = if let Some((cc, h)) = court_at {
        // the camp in the court, aside from the drive; the court a yard no border crosses
        // (tight to its walls: the ditches run up to them, no strip round it)
        yards.push((cc - h - Vec2::splat(0.5), cc + h + Vec2::splat(0.5)));
        cc + Vec2::new(h.x * 0.4, h.y * 0.2)
    } else {
        let mut cands: Vec<usize> = (0..k).map(|i| i + k * (k - 2)).filter(|&f| free(&lot, f) && lane_d(field_mid(f)) > 30.0).collect();
        if cands.is_empty() {
            cands = (0..k).map(|i| i + k * (k - 2)).filter(|&f| free(&lot, f)).collect();
        }
        let camp_f = cands[((r() * cands.len() as f32) as usize).min(cands.len().saturating_sub(1))];
        let camp = mid_t(tile_of(field_mid(camp_f)));
        lot[tile_of(camp)] = Lot::Outpost;
        yards.push(yard(tile_of(camp)));
        camp
    };
    let clear_of_court = |f: usize| !in_court(field_mid(f), tf);
    let mut farm_c: Vec<usize> = (k * 2..k * (k - 2)).filter(|&f| free(&lot, f) && clear_of_court(f)).collect();
    for _ in 0..if court { 1 } else { 2 } {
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
    let mut copse_c: Vec<usize> = (k..k * (k - 1)).filter(|&f| free(&lot, f) && lane_d(field_mid(f)) > 12.0 && clear_of_court(f)).collect();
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
    // (in the cascina's plain: down in a ditch beside its culvert)
    let (guarded, band, off) = if court { (BorderKind::Ditch, bc.ditch_w_m, 0.0) } else { (BorderKind::Bank, bc.bank_w_m, bc.ambush_off_m) };
    for br in borders.iter().filter(|b| b.kind == guarded) {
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
                gates.push((lane[s] + u * gd + out * (bc.lane_half_m + band / 2.0), u, out));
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
        let at = gp + far * off + u * along;
        let inside = at.x > 4.0 && at.y > 4.0 && at.x < nf - 4.0 && at.y < nf - 4.0;
        if !inside || yards.iter().any(|(lo, hi)| at.x >= lo.x && at.y >= lo.y && at.x <= hi.x && at.y <= hi.y) || ambushes.iter().any(|a| Vec2::new(a[0], a[1]).distance(at) < bc.ambush_gap_m) {
            continue;
        }
        let face = (gp.x - at.x).atan2(gp.y - at.y);
        ambushes.push([at.x, at.y, face]);
    }
    let lane_bank_h = if court { 0.0 } else { lerp(bc.bank_h_m, r()) };
    let mut lay = Layout::bare(g, t, look, lot, road_tile, vec![Way::bare(pts, roads::TRACK)], start, exit, Some(camp));
    lay.farm = Some(Farmland { k, corners, borders, lane, lane_bank_h, lane_gates, fields, yards, ambushes, drive: court, court: court_at, camp, start, exit });
    lay
}

/// The ground of a «Bocage» stage on its 1 m cells: the fields gently rolling, the lane sunk between its banks, the
/// banks and the walls on the fields' borders; no water; the lane's profile.
pub fn ground(c: &ModCfg, lay: &Layout, fl: &Farmland, b: &BuildCfg, base_m: f32, seed: u64) -> (Vec<f32>, Vec<f32>, Vec<Vec<f32>>) {
    let n = lay.side;
    let (g0, _) = modular::heights(c, base_m);
    let mut water = vec![-1.0f32; n * n];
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
    // the court's ground flat at its middle's level, a little beyond its walls
    if let Some((cc, h)) = fl.court {
        let level = field[(cc.x as usize).min(n - 1) + n * (cc.y as usize).min(n - 1)];
        for z in 0..n {
            for x in 0..n {
                if (Vec2::new(x as f32 + 0.5, z as f32 + 0.5) - cc).abs().cmple(h + Vec2::splat(3.0)).all() {
                    field[x + n * z] = level;
                }
            }
        }
    }
    let mut hf = field.clone();
    for z in 0..n {
        for x in 0..n {
            let i = x + n * z;
            let p = Vec2::new(x as f32 + 0.5, z as f32 + 0.5);
            if let Some((dh, _)) = fl.lane_cell(bc, p) {
                hf[i] = q(field[i] + dh);
                if fl.drive && dh <= -bc.ditch_d_m + 0.01 {
                    water[i] = hf[i] + bc.ditch_water_m;
                }
            } else if let Some((dh, kind, _)) = fl.border_cell(bc, p) {
                // a bank or a wall stands on the higher of its two sides, a ditch sinks from the lower: its full
                // height or depth from either
                let (x0, x1, z0, z1) = (x.saturating_sub(3), (x + 3).min(n - 1), z.saturating_sub(3), (z + 3).min(n - 1));
                let pick = if kind == BorderKind::Ditch { f32::min } else { f32::max };
                let base = (z0..=z1).flat_map(|zz| (x0..=x1).map(move |xx| xx + n * zz)).map(|j| field[j]).fold(field[i], pick);
                hf[i] = q(base + dh);
                if kind == BorderKind::Ditch && dh <= -bc.ditch_d_m + 0.01 {
                    water[i] = hf[i] + bc.ditch_water_m;
                }
            }
        }
    }
    // the lane's profile: its floor's heights along it, at its grade, laid on its carriageway only (its banks stay)
    let at = |p: Vec2| (p.x.max(0.0) as usize).min(n - 1) + n * (p.y.max(0.0) as usize).min(n - 1);
    let mut profiles = Vec::new();
    for w in &lay.ways {
        let mm = w.pts.len();
        let sink = if fl.drive { 0.0 } else { bc.lane_sink_m };
        let raw: Vec<f32> = w.pts.iter().map(|p| field[at(*p)] - sink).collect();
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

/// Dresses a stage of the countryside's grammar: bushes and trees on the banks' crowns and in the low hedges, the
/// copses, the pastures' lone trees; in «Cascina a corte» the court and the poplars along the ditches and the drive.
pub fn dress(p: &mut Plot, lay: &Layout, fl: &Farmland, c: &ModCfg, seed: u64, wood: &mut [u8]) {
    let Some(bc) = c.campagna.as_ref() else { return };
    let n = lay.side;
    if fl.drive {
        court(p, fl, bc);
        poplars(p, fl, bc, wood);
    }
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
                    if dx * dx + dz * dz <= 4 && p.in_map(x, z) && fl.lane_near(q).0 > bc.lane_half_m + fl.band(bc) + 2.0 && !fl.in_yard(q) && fl.border_cell(bc, q).is_none() {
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

/// A poplar at `q` (a lone tree's cell), off the ditches, the drive, the yards and the hedges.
fn plant(p: &Plot, fl: &Farmland, bc: &BocageCfg, wood: &mut [u8], q: Vec2) {
    let (x, z) = (q.x as i32, q.y as i32);
    let c = Vec2::new(x as f32 + 0.5, z as f32 + 0.5);
    if !p.in_map(x, z) || fl.in_yard(c) || fl.border_cell(bc, c).is_some() || fl.lane_near(c).0 <= bc.lane_half_m + bc.ditch_w_m + 0.5 {
        return;
    }
    let i = p.idx(x, z);
    if wood[i] == 0 {
        wood[i] = 2;
    }
}

/// «Cascina a corte»'s poplars: a row along one side of each ditch, a row each side of the drive, every
/// `poplar_every_m`, none before a culvert.
fn poplars(p: &Plot, fl: &Farmland, bc: &BocageCfg, wood: &mut [u8]) {
    let every = bc.poplar_every_m.max(3.0);
    let clear = bc.gate_w_m / 2.0 + 2.0;
    for (bi, br) in fl.borders.iter().enumerate().filter(|(_, b)| b.kind == BorderKind::Ditch) {
        let len = br.a.distance(br.b);
        let u = (br.b - br.a) / len.max(1e-3);
        let side = Vec2::new(-u.y, u.x) * if bi % 2 == 0 { 1.0 } else { -1.0 };
        let mut a = every / 2.0;
        while a < len {
            if br.gates.iter().all(|&g| (a - g).abs() > clear) {
                plant(p, fl, bc, wood, br.a + u * a + side * (bc.ditch_w_m / 2.0 + 1.5));
            }
            a += every;
        }
    }
    for s in 0..fl.lane.len().saturating_sub(1) {
        let (a0, b0) = (fl.lane[s], fl.lane[s + 1]);
        let len = a0.distance(b0);
        let u = (b0 - a0) / len.max(1e-3);
        for (side, out) in [(0, Vec2::new(-u.y, u.x)), (1, Vec2::new(u.y, -u.x))] {
            let mut a = every / 2.0;
            while a < len {
                if fl.lane_gates[s][side].iter().all(|&g| (a - g).abs() > clear) {
                    plant(p, fl, bc, wood, a0 + u * a + out * (bc.lane_half_m + bc.ditch_w_m + 1.5));
                }
                a += every;
            }
        }
    }
}

/// «Cascina a corte»'s court: four wings of buildings round a yard, their backs its walls, a gate on the drive at each
/// end; the master's house and the hayloft on the far side, stables and porticoes on the others, the gaps between two
/// buildings walled; in the yard the threshing floor paved, a well, a wreck, hay, sandbags inside each gate, and the
/// dovecote's tower in a corner.
fn court(p: &mut Plot, fl: &Farmland, bc: &BocageCfg) {
    let Some((cc, h)) = fl.court else { return };
    let (cx, cz) = (cc.x as i32, cc.y as i32);
    let (hw, hd, wd, gw) = (h.x as i32, h.y as i32, bc.court_wing_m, 4);
    let g = p.ground(cx, cz);
    // (x0, z0, length, along x, the yard's way, what)
    let wings: [(i32, i32, i32, bool, [f64; 2], u8); 6] = [
        (cx - hw, cz - hd, hw - gw, true, [0.0, 1.0], 0),
        (cx + gw, cz - hd, hw - gw, true, [0.0, 1.0], 0),
        (cx - hw, cz + hd - wd, hw - gw, true, [0.0, -1.0], 1),
        (cx + gw, cz + hd - wd, hw - gw, true, [0.0, -1.0], 2),
        (cx - hw, cz - hd + wd, 2 * hd - 2 * wd, false, [1.0, 0.0], 3),
        (cx + hw - wd, cz - hd + wd, 2 * hd - 2 * wd, false, [-1.0, 0.0], 0),
    ];
    for (x0, z0, len, ax, face, what) in wings {
        let mut a = 0;
        while a < len {
            let rest = len - a;
            let w = if rest <= 15 {
                rest
            } else if rest <= 24 {
                (rest - 2) / 2
            } else {
                10 + (p.r() * 4.0) as i32
            };
            let (bx, bz, bw, bd) = if ax { (x0 + a, z0, w, wd) } else { (x0, z0 + a, wd, w) };
            let ruin = (p.r() < 0.25).then(|| 0.3 + p.r() * 0.3);
            let o = match what {
                1 => House { name: "casa padronale", lived: Some(Lived::Raid), wall: if p.r() < 0.5 { fm::PLAST } else { fm::BRICK }, corner: Some(fm::BRICK), roof: Roof::Gable, roof_t: Some(fm::TILE), chimney: true, floors: 2 + i32::from(p.r() < 0.5), face, ruin, ..Default::default() },
                2 => House { name: "fienile", lived: Some(Lived::Folk), wall: fm::WOOD, corner: Some(fm::BRICK), roof: Roof::Gable, roof_t: Some(fm::TILE), win: false, door_w: 3, door_h: 3.0, floors: 2, face, ruin, ..Default::default() },
                3 => House { name: "stalla", lived: Some(Lived::Folk), wall: fm::BRICK, corner: Some(fm::BRICK), roof: Roof::Gable, roof_t: Some(fm::TILE), door_w: 2, floors: 1, face, ruin, ..Default::default() },
                _ => House { name: "barchessa", lived: Some(Lived::Folk), wall: if p.r() < 0.5 { fm::PLAST } else { fm::BRICK }, corner: Some(fm::BRICK), roof: Roof::Gable, roof_t: Some(fm::TILE), door_w: 2, floors: 1 + i32::from(p.r() < 0.4), face, ruin, ..Default::default() },
            };
            house::build(p, bx, bz, bw, bd, g, &o);
            a += w;
            if a < len {
                // the gap to the next building walled along the court's outer face
                let (ox, oz) = match (ax, face[1] > 0.0, face[0] > 0.0) {
                    (true, true, _) => (x0 + a, z0),
                    (true, false, _) => (x0 + a, z0 + wd - 1),
                    (false, _, true) => (x0, z0 + a),
                    (false, _, false) => (x0 + wd - 1, z0 + a),
                };
                kit::perim_wall(p, ox, oz, 2, ax, g, fm::BRICK);
                a += 2;
            }
        }
    }
    // the yard: the threshing floor paved about the middle, the drive across it
    let (iw, id) = (hw - wd - 2, hd - wd - 2);
    for dz in -id..=id {
        for dx in -iw..=iw {
            if dx.abs() <= iw - 4 && dz.abs() <= id - 3 {
                p.pave_col(cx + dx, cz + dz, Pave::Worn);
            }
        }
    }
    let (wx, wz) = (cx - iw + 4, cz + id - 4);
    if free(p, wx - 2, wz - 2, 4, 4, 0) {
        kit::fine_cylinder(p, f64::from(wx), f64::from(wz), 1.6, f64::from(g), 1.0, fm::BRICK, None, None, None);
        let mut well = Prop::new(PropKind::Well, f64::from(wx) + 0.5, f64::from(g) + 1.0, f64::from(wz) + 0.5);
        well.anchor[1] = g;
        p.props.push(well);
    }
    let (tx, tz) = (cx - iw + 3, cz - id + 3);
    if free(p, tx, tz, 4, 2, 0) {
        kit::fine_car(p, tx, tz, g, true, fm::RUST);
        p.wrecks.push([tx as f32, tz as f32]);
    }
    for k in 0..5 {
        let (x, z) = (cx + 6 + k, cz + id - 2);
        if free(p, x, z, 1, 1, 0) {
            p.props.push(Prop::new(PropKind::Hay, f64::from(x) + 0.5, f64::from(g), f64::from(z) + 0.5));
        }
    }
    for (x, z) in [(cx + gw + 1, cz - hd + wd + 2), (cx - gw - 5, cz + hd - wd - 3)] {
        if free(p, x, z, 4, 1, 0) {
            sandbags(p, x, z, 4, true, g);
        }
    }
    let (bx, bz) = (cx + iw - 3, cz + id - 3);
    if free(p, bx, bz, 3, 3, 0) {
        kit::belltower(p, bx, bz, g);
    }
    p.cover.push([cx, cz]);
}
