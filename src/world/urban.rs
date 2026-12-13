//! The city's grammar (design/citta.md): «Quartiere in rovina». A grid of blocks, each closed by its palazzi (two to
//! five storeys, some in ruins, some fallen to heaps of rubble) round a courtyard the men reach through its androni
//! and the hulls do not; streets between them edge to edge, the avenue among them from the start to the exit; a
//! square by the avenue; the raiders' strongpoint, a block whose palazzi face its courtyard, in the far row; barricades
//! closing stretches of the streets to the hulls (never all their ways: two ways from the start to the exit stay open);
//! the raiders' posts inside the palazzi along the avenue and the square (U-S1).

use bevy::math::Vec2;
use serde::{Deserialize, Serialize};

use super::{
    fine::fm,
    house::{self, House, Lived, Roof},
    kit,
    modular::{self, Layout, Lot, ModCfg, Way, free, sandbags},
    noise::{LandRng, hash2},
    plot::{Pave, Plot, Prop, PropKind},
    roads,
};

/// config/modules.toml `[citta]`: the blocks, the streets, the palazzi, the barricades and the posts.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct UrbanCfg {
    /// The impianti's weights (one so far: «Quartiere in rovina») ...
    pub layouts: Vec<f64>,
    /// ... or the one every seed takes (for the tests and `--layout`).
    #[serde(default)]
    pub force_layout: Option<usize>,
    /// Blocks a side.
    pub blocks: usize,
    /// A street's width, metres, and how far its line strays from the even grid.
    pub street_w_m: f32,
    /// See `street_w_m`.
    pub street_jitter_m: f32,
    /// A palazzo's depth and its front, metres (least, most).
    pub wing_m: [i32; 2],
    /// See `wing_m`.
    pub front_m: [i32; 2],
    /// Its storeys (least, most: five at most, the director's rule).
    pub floors: [i32; 2],
    /// An androne's width, metres, and how many a block has (each on a side of its own).
    pub androne_w_m: i32,
    /// See `androne_w_m`.
    pub androni: usize,
    /// The chance a palazzo stands in ruins, and that it fell to a heap of rubble.
    pub ruin_p: f32,
    /// See `ruin_p`.
    pub collapse_p: f32,
    /// The chance an inner stretch of a street is barricaded, the barricade's height and that of its low end the men
    /// step over, metres.
    pub barricade_p: f32,
    /// See `barricade_p`.
    pub barricade_h_m: f32,
    /// See `barricade_p`.
    pub barricade_low_m: f32,
    /// The raiders' posts inside the palazzi along the avenue and the square (U-S1), at most this many, this far apart
    /// and from the start at least, metres.
    pub posts: usize,
    /// See `posts`.
    pub post_gap_m: f32,
}

/// «Quartiere in rovina».
pub const QUARTIERE: usize = 0;

/// What a block is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BlockKind {
    /// Palazzi round a courtyard, their doors to the street.
    Court,
    /// The square: paved, a fountain, a kiosk, wrecks.
    Square,
    /// The raiders' strongpoint: palazzi round a courtyard, their doors to it, the camp in it.
    Strongpoint,
}

/// A block, between its streets.
#[derive(Clone, Copy, Debug)]
pub struct Block {
    /// Its corners, metres.
    pub lo: Vec2,
    /// See `lo`.
    pub hi: Vec2,
    /// What it is.
    pub kind: BlockKind,
}

/// A palazzo of a block's ring (or the heap of rubble where it fell).
#[derive(Clone, Copy, Debug)]
pub struct Palazzo {
    /// Its footprint: corner and sides, metres.
    pub x0: i32,
    /// See `x0`.
    pub z0: i32,
    /// See `x0`.
    pub w: i32,
    /// See `x0`.
    pub d: i32,
    /// Where its door faces.
    pub face: [f64; 2],
    /// Storeys.
    pub floors: i32,
    /// In ruins this much, if at all.
    pub ruin: Option<f64>,
    /// Fallen to a heap of rubble.
    pub fallen: bool,
    /// The raiders hold it (the strongpoint's).
    pub raid: bool,
}

/// A stretch of a street between two crossings (or a crossing and the map's edge).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stretch {
    /// Its ends, metres.
    pub a: Vec2,
    /// See `a`.
    pub b: Vec2,
    /// The avenue's.
    pub avenue: bool,
    /// Barricaded.
    pub barred: bool,
}

/// The plan of a stage of the city's grammar.
#[derive(Clone, Debug)]
pub struct Town {
    /// The blocks.
    pub blocks: Vec<Block>,
    /// The palazzi of every block's ring.
    pub palazzi: Vec<Palazzo>,
    /// The androni: each one's corner and sides, metres.
    pub androni: Vec<[i32; 4]>,
    /// The streets' stretches.
    pub stretches: Vec<Stretch>,
    /// Ground nothing is built on (the start's and the exit's), min and max corners.
    pub yards: Vec<(Vec2, Vec2)>,
    /// U-S1: the raiders' posts inside the palazzi, each where it lies (x, z) and its bearing to the street it watches.
    pub posts: Vec<[f32; 3]>,
    /// The camp (in the strongpoint's courtyard), the start and the exit.
    pub camp: Vec2,
    /// See `camp`.
    pub start: Vec2,
    /// See `camp`.
    pub exit: Vec2,
}

impl Town {
    /// Whether `q` lies in a yard.
    pub fn in_yard(&self, q: Vec2) -> bool {
        self.yards.iter().any(|(lo, hi)| q.x >= lo.x && q.y >= lo.y && q.x <= hi.x && q.y <= hi.y)
    }
}

/// The plan of a stage of the city's grammar from `seed`.
pub fn plan(c: &ModCfg, uc: &UrbanCfg, seed: u64, look: usize) -> Layout {
    let g = c.tiles.max(7);
    let t = c.tile_m;
    let n = g * t;
    let (nf, tf) = (n as f32, t as f32);
    let mut rng = LandRng::new((seed as u32) ^ 0xc177_a001);
    let mut r = move || rng.next_f64() as f32;
    let k = uc.blocks.max(3);
    let sp = nf / k as f32;
    let hw = uc.street_w_m / 2.0;
    let line = |i: usize, r: &mut dyn FnMut() -> f32| ((i + 1) as f32 * sp + (r() - 0.5) * 2.0 * uc.street_jitter_m).round();
    let xs: Vec<f32> = (0..k - 1).map(|i| line(i, &mut r)).collect();
    let zs: Vec<f32> = (0..k - 1).map(|i| line(i, &mut r)).collect();
    let av = ((r() * (k - 1) as f32) as usize).min(k - 2);
    let start = Vec2::new(xs[av], tf / 2.0);
    let exit = Vec2::new(xs[av], nf - tf / 2.0);
    let yards = vec![(Vec2::new(xs[av] - 22.0, -3.0), Vec2::new(xs[av] + 22.0, tf + 3.0)), (Vec2::new(xs[av] - 22.0, nf - tf - 3.0), Vec2::new(xs[av] + 22.0, nf + 3.0))];
    // the blocks: the square by the avenue in a middle row, the strongpoint by it in the far row
    let edge = |v: &[f32], i: usize, hi: bool| {
        if hi {
            if i == k - 1 { nf } else { v[i] - hw }
        } else if i == 0 {
            0.0
        } else {
            v[i - 1] + hw
        }
    };
    let side = |r: &mut dyn FnMut() -> f32| if r() < 0.5 { av } else { av + 1 };
    let square = (side(&mut r), 1 + ((r() * (k - 2) as f32) as usize).min(k - 3));
    let strong = (side(&mut r), k - 1);
    let mut blocks = Vec::new();
    for j in 0..k {
        for i in 0..k {
            let kind = if (i, j) == square {
                BlockKind::Square
            } else if (i, j) == strong {
                BlockKind::Strongpoint
            } else {
                BlockKind::Court
            };
            blocks.push(Block { lo: Vec2::new(edge(&xs, i, false), edge(&zs, j, false)), hi: Vec2::new(edge(&xs, i, true), edge(&zs, j, true)), kind });
        }
    }
    // the palazzi of every ring, the androni in it (each on a side of its own, clear of the corners)
    let mut palazzi = Vec::new();
    let mut androni = Vec::new();
    let in_yards = |x0: i32, z0: i32, w: i32, d: i32| yards.iter().any(|(lo, hi)| (x0 as f32) < hi.x && ((x0 + w) as f32) > lo.x && (z0 as f32) < hi.y && ((z0 + d) as f32) > lo.y);
    let pick = |a: [i32; 2], r: &mut dyn FnMut() -> f32| a[0] + ((r() * (a[1] - a[0] + 1) as f32) as i32).min(a[1] - a[0]);
    for b in &blocks {
        if b.kind == BlockKind::Square {
            continue;
        }
        let (x0, z0, x1, z1) = (b.lo.x as i32, b.lo.y as i32, b.hi.x as i32, b.hi.y as i32);
        let d = pick(uc.wing_m, &mut r);
        let raid = b.kind == BlockKind::Strongpoint;
        // the four sides: (corner, along x, length, the street's way out)
        let sides: [(i32, i32, bool, i32, [f64; 2]); 4] = [
            (x0, z0, true, x1 - x0, [0.0, -1.0]),
            (x0, z1 - d, true, x1 - x0, [0.0, 1.0]),
            (x0, z0 + d, false, z1 - z0 - 2 * d, [-1.0, 0.0]),
            (x1 - d, z0 + d, false, z1 - z0 - 2 * d, [1.0, 0.0]),
        ];
        let mut with: Vec<usize> = (0..4).collect();
        for i in (1..4).rev() {
            let j = ((r() * (i + 1) as f32) as usize).min(i);
            with.swap(i, j);
        }
        with.truncate(uc.androni.min(4));
        for (si, &(sx, sz, ax, len, out)) in sides.iter().enumerate() {
            let aw = uc.androne_w_m;
            // the androne's offset: off the corners (the sides along x hold them)
            let margin = if ax { d + 3 } else { 3 };
            let androne = (with.contains(&si) && len > 2 * margin + aw).then(|| margin + ((r() * (len - 2 * margin - aw) as f32) as i32).min(len - 2 * margin - aw));
            let mut a = 0;
            while a < len {
                if androne == Some(a) {
                    androni.push(if ax { [sx + a, sz, aw, d] } else { [sx, sz + a, d, aw] });
                    a += aw;
                    continue;
                }
                let room = androne.filter(|&o| o > a).unwrap_or(len) - a;
                let mut w = pick(uc.front_m, &mut r).min(room);
                if room - w < uc.front_m[0] {
                    w = room;
                }
                let (px, pz, pw, pd) = if ax { (sx + a, sz, w, d) } else { (sx, sz + a, d, w) };
                a += w;
                if w < 4 || in_yards(px, pz, pw, pd) {
                    continue;
                }
                let face = if raid { [-out[0], -out[1]] } else { out };
                let floors = pick(uc.floors, &mut r).min(5);
                let fallen = !raid && r() < uc.collapse_p;
                let ruin = (r() < uc.ruin_p).then(|| 0.3 + f64::from(r()) * 0.3);
                palazzi.push(Palazzo { x0: px, z0: pz, w: pw, d: pd, face, floors, ruin, fallen, raid });
            }
        }
    }
    // the stretches: every street between its crossings and out to the edges
    let mut stretches = Vec::new();
    let mut zcuts = vec![0.0];
    zcuts.extend(zs.iter().copied());
    zcuts.push(nf);
    let mut xcuts = vec![0.0];
    xcuts.extend(xs.iter().copied());
    xcuts.push(nf);
    for (i, &x) in xs.iter().enumerate() {
        for w in zcuts.windows(2) {
            stretches.push(Stretch { a: Vec2::new(x, w[0]), b: Vec2::new(x, w[1]), avenue: i == av, barred: false });
        }
    }
    for &z in &zs {
        for w in xcuts.windows(2) {
            stretches.push(Stretch { a: Vec2::new(w[0], z), b: Vec2::new(w[1], z), avenue: false, barred: false });
        }
    }
    // barricades on inner stretches, each kept only if two ways from the start to the exit stay open
    let inner = |s: &Stretch| s.a.x > 0.5 && s.a.y > 0.5 && s.b.x < nf - 0.5 && s.b.y < nf - 0.5;
    let mut order: Vec<usize> = (0..stretches.len()).filter(|&s| inner(&stretches[s])).collect();
    for i in (1..order.len()).rev() {
        let j = ((r() * (i + 1) as f32) as usize).min(i);
        order.swap(i, j);
    }
    for s in order {
        if r() >= uc.barricade_p {
            continue;
        }
        stretches[s].barred = true;
        if !two_ways(&stretches, start, exit) {
            stretches[s].barred = false;
        }
    }
    // U-S1: posts inside the palazzi along the avenue and the square, the far ones first
    let fronts = |p: &Palazzo| {
        let mid = Vec2::new(p.x0 as f32 + p.w as f32 / 2.0, p.z0 as f32 + p.d as f32 / 2.0);
        let out = Vec2::new(p.face[0] as f32, p.face[1] as f32);
        let ahead = mid + out * (p.w.min(p.d) as f32 / 2.0 + hw + 1.0);
        let on_avenue = (ahead.x - xs[av]).abs() <= hw + 1.0;
        let on_square = blocks.iter().any(|b| b.kind == BlockKind::Square && ahead.x >= b.lo.x - hw - 1.0 && ahead.y >= b.lo.y - hw - 1.0 && ahead.x <= b.hi.x + hw + 1.0 && ahead.y <= b.hi.y + hw + 1.0);
        (mid, out, on_avenue || on_square)
    };
    let mut cands: Vec<(Vec2, Vec2)> = palazzi.iter().filter(|p| !p.fallen && !p.raid).map(fronts).filter(|f| f.2).map(|f| (f.0, f.1)).collect();
    cands.sort_by(|a, b| b.0.distance(start).total_cmp(&a.0.distance(start)));
    let mut posts: Vec<[f32; 3]> = Vec::new();
    for (mid, out) in cands {
        if posts.len() >= uc.posts || mid.distance(start) < uc.post_gap_m || posts.iter().any(|p| Vec2::new(p[0], p[1]).distance(mid) < uc.post_gap_m) {
            continue;
        }
        posts.push([mid.x, mid.y, out.x.atan2(out.y)]);
    }
    // the layout: the roads are the stretches no barricade closes
    let sb = blocks.iter().find(|b| b.kind == BlockKind::Strongpoint).expect("a strongpoint");
    let camp = (sb.lo + sb.hi) / 2.0;
    let tile_of = |p: Vec2| ((p.x.max(0.0) as usize) / t).min(g - 1) + g * ((p.y.max(0.0) as usize) / t).min(g - 1);
    let mut road_tile = vec![false; g * g];
    let mut ways = Vec::new();
    for s in stretches.iter().filter(|s| !s.barred) {
        let pts = modular::resample(&[s.a, s.b], 2.0);
        for p in &pts {
            road_tile[tile_of(*p)] = true;
        }
        ways.push(Way::bare(pts, if s.avenue { roads::MAIN } else { roads::ROAD }));
    }
    let mut lot = vec![Lot::Open; g * g];
    lot[tile_of(start)] = Lot::Start;
    lot[tile_of(exit)] = Lot::Exit;
    let mut lay = Layout::bare(g, t, look, lot, road_tile, ways, start, exit, Some(camp));
    lay.town = Some(Town { blocks, palazzi, androni, stretches, yards, posts, camp, start, exit });
    lay
}

/// Whether the start and the exit stay joined over the open stretches with any one of them closed too (two ways at
/// least): the crossings are the nodes, the stretches the edges (the avenue's two ends to the map's edge are its only
/// ways in and out and do not count).
fn two_ways(st: &[Stretch], start: Vec2, exit: Vec2) -> bool {
    let key = |p: Vec2| ((p.x * 2.0).round() as i64, (p.y * 2.0).round() as i64);
    let ends = |p: Vec2| st.iter().position(|s| s.avenue && (s.a.distance(p) < 20.0 || s.b.distance(p) < 20.0));
    let (Some(si), Some(ei)) = (ends(start), ends(exit)) else { return false };
    let far = |s: &Stretch, p: Vec2| if s.a.distance(p) > s.b.distance(p) { key(s.a) } else { key(s.b) };
    let (sn, en) = (far(&st[si], start), far(&st[ei], exit));
    let joined = |skip: Option<usize>| {
        let mut seen = vec![sn];
        let mut todo = vec![sn];
        while let Some(u) = todo.pop() {
            for (i, s) in st.iter().enumerate() {
                if s.barred || Some(i) == skip || i == si || i == ei {
                    continue;
                }
                let (a, b) = (key(s.a), key(s.b));
                let v = if a == u {
                    b
                } else if b == u {
                    a
                } else {
                    continue;
                };
                if !seen.contains(&v) {
                    seen.push(v);
                    todo.push(v);
                }
            }
        }
        seen.contains(&en)
    };
    joined(None) && (0..st.len()).filter(|&i| !st[i].barred && i != si && i != ei).all(|i| joined(Some(i)))
}

/// The ground of a stage of the city's grammar: flat, at the land's level; no water; the roads' profiles.
pub fn ground(c: &ModCfg, lay: &Layout, base_m: f32) -> (Vec<f32>, Vec<f32>, Vec<Vec<f32>>) {
    let n = lay.side;
    let (g0, _) = modular::heights(c, base_m);
    let g0 = (g0 * 4.0).round() / 4.0;
    (vec![g0; n * n], vec![-1.0f32; n * n], lay.ways.iter().map(|w| vec![g0; w.pts.len()]).collect())
}

/// Builds a stage of the city's grammar: the barricaded stretches paved and closed, the blocks' palazzi and heaps of
/// rubble, the square, the strongpoint's sandbags, the sidewalks.
pub fn dress(p: &mut Plot, tn: &Town, c: &ModCfg) {
    let Some(uc) = c.citta.as_ref() else { return };
    let hw = uc.street_w_m / 2.0;
    // the barricaded stretches: paved, a barricade across the middle (its low end on one side for the men), a wreck
    // and sandbags before it
    for s in tn.stretches.iter().filter(|s| s.barred) {
        let along_z = (s.a.x - s.b.x).abs() < 0.5;
        let (lo, hi) = (s.a.min(s.b), s.a.max(s.b));
        let (x0, z0, x1, z1) = if along_z { ((lo.x - hw) as i32, lo.y as i32, (lo.x + hw) as i32, hi.y as i32) } else { (lo.x as i32, (lo.y - hw) as i32, hi.x as i32, (lo.y + hw) as i32) };
        for z in z0..z1 {
            for x in x0..x1 {
                p.pave_col(x, z, Pave::Worn);
            }
        }
        let m = (s.a + s.b) / 2.0;
        let g = p.ground(m.x as i32, m.y as i32);
        let gf = f64::from(g);
        let sw = uc.street_w_m as i32;
        let (bx0, bz0, bw, bd) = if along_z { ((m.x - hw) as i32, m.y as i32, sw, 1) } else { (m.x as i32, (m.y - hw) as i32, 1, sw) };
        let st = p.obj_struct("barricata", bx0, bz0, bw, bd, g, 3);
        let (h, low) = (f64::from(uc.barricade_h_m), f64::from(uc.barricade_low_m));
        let (xf, zf) = (f64::from(bx0), f64::from(bz0));
        if along_z {
            p.structs[st].fbox(xf, gf, zf, xf + f64::from(bw) - 1.5, gf + h, zf + 1.0, fm::RUBB);
            p.structs[st].fbox(xf + f64::from(bw) - 1.5, gf, zf, xf + f64::from(bw), gf + low, zf + 1.0, fm::RUBC);
        } else {
            p.structs[st].fbox(xf, gf, zf, xf + 1.0, gf + h, zf + f64::from(bd) - 1.5, fm::RUBB);
            p.structs[st].fbox(xf, gf, zf + f64::from(bd) - 1.5, xf + 1.0, gf + low, zf + f64::from(bd), fm::RUBC);
        }
        p.cover.push([m.x as i32, m.y as i32]);
        let (wx, wz) = if along_z { ((m.x - 3.0) as i32, (m.y + 3.0) as i32) } else { ((m.x + 3.0) as i32, (m.y - 3.0) as i32) };
        if free(p, wx, wz, if along_z { 4 } else { 2 }, if along_z { 2 } else { 4 }, 0) {
            kit::fine_car(p, wx, wz, g, along_z, fm::RUST);
            p.wrecks.push([wx as f32, wz as f32]);
        }
        let (sx, sz) = if along_z { ((m.x - 2.0) as i32, (m.y - 3.0) as i32) } else { ((m.x - 3.0) as i32, (m.y - 2.0) as i32) };
        if free(p, sx, sz, if along_z { 4 } else { 1 }, if along_z { 1 } else { 4 }, 0) {
            sandbags(p, sx, sz, 4, along_z, g);
        }
    }
    // the palazzi and the heaps where they fell
    for pz in &tn.palazzi {
        let g = p.ground(pz.x0 + pz.w / 2, pz.z0 + pz.d / 2);
        if pz.fallen {
            rubble(p, pz.x0, pz.z0, pz.w, pz.d, g);
            continue;
        }
        let wall = match (pz.x0 * 7 + pz.z0 * 13).rem_euclid(3) {
            0 => fm::BRICK,
            1 => fm::PLAST,
            _ => fm::CONC,
        };
        let o = House {
            name: if pz.raid { "caposaldo" } else { "palazzo" },
            lived: Some(if pz.raid { Lived::Raid } else { Lived::Folk }),
            wall,
            corner: Some(if wall == fm::CONC { fm::CONC } else { fm::BRICK }),
            roof: Roof::Flat,
            roof_t: Some(fm::CONC),
            floors: pz.floors,
            face: pz.face,
            ruin: pz.ruin,
            ..Default::default()
        };
        house::build(p, pz.x0, pz.z0, pz.w, pz.d, g, &o);
    }
    for b in &tn.blocks {
        let (x0, z0, w, d) = (b.lo.x as i32, b.lo.y as i32, (b.hi.x - b.lo.x) as i32, (b.hi.y - b.lo.y) as i32);
        match b.kind {
            BlockKind::Square => square(p, x0, z0, w, d),
            BlockKind::Strongpoint => {
                // sandbags across each androne, a little inside, the courtyard kept for the camp
                for a in tn.androni.iter().filter(|a| a[0] >= x0 && a[1] >= z0 && a[0] + a[2] <= x0 + w && a[1] + a[3] <= z0 + d) {
                    let g = p.ground(a[0], a[1]);
                    // (an androne across a side along x is narrow in x: its sandbags run along x)
                    let ax = a[2] < a[3];
                    let (sx, sz, len) = if ax { (a[0], a[1] + a[3] / 2, a[2]) } else { (a[0] + a[2] / 2, a[1], a[3]) };
                    if free(p, sx, sz, if ax { len } else { 1 }, if ax { 1 } else { len }, 0) {
                        sandbags(p, sx, sz, len, ax, g);
                    }
                }
            }
            BlockKind::Court => {}
        }
        // the sidewalk round the block where it meets a street, but where a yard takes it
        if !tn.in_yard(b.lo) && !tn.in_yard(b.hi) {
            kit::sidewalk(p, x0 - 1, z0 - 1, w + 2, d + 2);
        }
    }
}

/// A palazzo fallen to a heap of rubble on its footprint: highest in its middle, steeper than a hull climbs, stepped
/// for the men.
fn rubble(p: &mut Plot, x0: i32, z0: i32, w: i32, d: i32, g: i32) {
    let s = p.obj_struct("macerie", x0, z0, w, d, g, 4);
    let gf = f64::from(g);
    for dz in 0..d {
        for dx in 0..w {
            let edge = dx.min(dz).min(w - 1 - dx).min(d - 1 - dz);
            let wob = hash2(x0 + dx, z0 + dz, 0x3ac1) * 0.5;
            let h = ((f64::from(edge) * 0.9 + 0.25 + wob).min(3.5) * 4.0).round() / 4.0;
            let m = if hash2(x0 + dx, z0 + dz, 0x3ac2) < 0.5 { fm::RUBB } else { fm::RUBC };
            let (xf, zf) = (f64::from(x0 + dx), f64::from(z0 + dz));
            p.structs[s].fbox(xf, gf, zf, xf + 1.0, gf + h, zf + 1.0, m);
        }
    }
    p.cover.push([x0 + w / 2, z0 + d / 2]);
}

/// The square on a block: paved, a fountain in its middle, a kiosk, two wrecks, sandbags.
fn square(p: &mut Plot, x0: i32, z0: i32, w: i32, d: i32) {
    let (cx, cz) = (x0 + w / 2, z0 + d / 2);
    let g = p.ground(cx, cz);
    for z in z0..z0 + d {
        for x in x0..x0 + w {
            p.pave_col(x, z, Pave::Worn);
        }
    }
    kit::fine_cylinder(p, f64::from(cx), f64::from(cz), 3.0, f64::from(g), 0.75, fm::CONC, None, None, None);
    let mut well = Prop::new(PropKind::Well, f64::from(cx) + 0.5, f64::from(g) + 0.75, f64::from(cz) + 0.5);
    well.anchor[1] = g;
    p.props.push(well);
    let (kx, kz) = (x0 + 6, z0 + 6);
    if free(p, kx, kz, 4, 4, 0) {
        let o = House { name: "chiosco", lived: Some(Lived::Folk), wall: fm::PLAST, corner: Some(fm::CONC), roof: Roof::Flat, roof_t: Some(fm::METAL), floors: 1, face: [0.0, 1.0], ..Default::default() };
        house::build(p, kx, kz, 4, 4, g, &o);
    }
    for (k, (dx, dz)) in [(w - 10, 8), (10, d - 10)].into_iter().enumerate() {
        let (wx, wz) = (x0 + dx, z0 + dz);
        if free(p, wx, wz, if k == 0 { 4 } else { 2 }, if k == 0 { 2 } else { 4 }, 0) {
            kit::fine_car(p, wx, wz, g, k == 0, fm::RUST);
            p.wrecks.push([wx as f32, wz as f32]);
        }
    }
    for (sx, sz, ax) in [(cx - 2, cz - 7, true), (cx + 6, cz - 2, false)] {
        if free(p, sx, sz, if ax { 4 } else { 1 }, if ax { 1 } else { 4 }, 0) {
            sandbags(p, sx, sz, 4, ax, g);
        }
    }
    p.cover.push([cx, cz]);
}
