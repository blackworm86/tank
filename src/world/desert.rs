//! The desert's stages (design/deserto.md): a grammar of its own, not a look over the countryside's plan. The first
//! impianto is «Mare di dune» (D1):
//!
//! - 4-5 ridges of dunes across the way from the start to the exit, 2-4.5 m tall, a gentle windward side toward the
//!   start and a steeper lee side, their crests wandering (nature curved), each with a low saddle;
//! - gravel corridors between them: open ground, fields of fire;
//! - a dry wadi winding from the start's edge to the exit's, cutting through the ridges: 2.5-4 m deep, banks a man
//!   climbs and a hull does not, a ramp for the hulls near the start and one near the raiders' camp (the covered way);
//! - a track from the start over the saddles to the exit (the hulls' fast way, firm ground);
//! - the raiders' camp on the wadi's bank near the far end, the exit beyond it.
//!
//! The third, «Uadi» ([`plan_wadi`]), is an elongated valley between rock escarpments: a flat gravel plain where
//! everyone is seen, a dry bed 3-5 m deep down its length with its side branches, the covered ways; the hulls go in and
//! out by its ramps, and its mouths toward the camp are watched from sandbag nests on its banks.
//!
//! The fourth, «Oasi» ([`plan_oasis`]), is a village of mud brick with flat roofs round its square in the middle of
//! the open plain, its palm grove round it with irrigation ditches and a spring's pool, the track through its square;
//! the raiders' camp on its far flank behind a marked minefield (D5, [`MineField`]).
//!
//! The dunes' sand is soft (D1, [`soft_mask`]): hulls and men cross it slowly; the track, the corridors and the wadi
//! are firm. The plan is a [`Layout`] like the countryside's, so the rest of the stage's building is the same;
//! [`ground`] lays the dunes and the wadi instead of the terraces.

use bevy::math::Vec2;
use serde::{Deserialize, Serialize};

use super::{
    fine::fm,
    kit,
    modular::{self, Layout, Lot, ModCfg, Way},
    noise::{LandRng, fbm},
    plot::{BuildCfg, Plot},
    roads,
};

/// config/modules.toml `[desert]`: the dune sea's ridges, wadi, track and cover.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct DesertCfg {
    /// How many ridges of dunes cross the stage.
    pub ridges: [u32; 2],
    /// The first and the last ridge's mean line, shares of the stage's depth from the start's edge.
    pub ridges_at: [f32; 2],
    /// A ridge's height, metres.
    pub ridge_h_m: [f32; 2],
    /// The windward side's run, `k0 · h + k1` metres (toward the start: the gentle side).
    pub windward_k: [f32; 2],
    /// The lee side's run, `k0 · h + k1` metres (its steepest grade 1.5 h / run, under the hull's 60 %).
    pub lee_k: [f32; 2],
    /// How far a crest wanders off its mean line, metres.
    pub crest_wander_m: f32,
    /// How much a ridge swells and thins along its length (a share of its height a unit of the noise's swing; past
    /// about 3 it breaks here and there).
    pub ridge_roll: f32,
    /// What share of a ridge's height is left at its saddles ...
    pub saddle_h: f32,
    /// ... and their half width, metres.
    pub saddle_w_m: f32,
    /// The corridors' roll, metres.
    pub corridor_roll_m: f32,
    /// The wadi's depth under the corridors, metres.
    pub wadi_depth_m: [f32; 2],
    /// Half its floor's width, metres.
    pub wadi_half_m: [f32; 2],
    /// Its banks' grade (past the hull's, a man's steps).
    pub wadi_bank_grade: f32,
    /// How far it wanders off its mean line, metres.
    pub wadi_wander_m: f32,
    /// The hulls' ramps out of it: their grade ...
    pub ramp_grade: f32,
    /// ... and half their width, metres.
    pub ramp_half_m: f32,
    /// The sand is soft where a dune stands more than this over the corridors, metres.
    pub soft_above_m: f32,
    /// The cover scattered over the stage: one in each cell of a grid this many metres wide.
    pub cover_grid_m: f32,
    /// A rock on each ridge's crest every this many metres along it.
    pub crest_cover_m: [f32; 2],
    /// A wreck or a rock beside the track every this many metres along it ...
    pub track_cover_m: [f32; 2],
    /// ... this far off its middle, metres.
    pub track_cover_off_m: f32,
    /// Boulders on the wadi's floor.
    pub wadi_rocks: u32,
    /// Patches of dry scrub on the dunes: the noise's threshold (higher: fewer).
    pub scrub_above: f64,
    /// The impianti's weights, «Mare di dune» and «Piana e mese» ...
    pub layouts: Vec<f64>,
    /// ... or the one every seed takes ([`DUNES`], [`MESAS`]; for the tests and `--layout`).
    #[serde(default)]
    pub force_layout: Option<usize>,
    /// «Piana e mese»: how many mesas stand on the plain ...
    pub mesas: [u32; 2],
    /// ... their mean radius, metres ...
    pub mesa_r_m: [f32; 2],
    /// ... their height over the plain, metres ...
    pub mesa_h_m: [f32; 2],
    /// ... how much their outline swells and draws in (a share of the radius for each of three lobes) ...
    pub mesa_lobes: f32,
    /// ... their walls' rock benches, metres tall (past a man's 1 m step and a hull's 1.5 m) ...
    pub mesa_bench_m: f32,
    /// ... the walls' mean grade, benches and ledges together ...
    pub mesa_grade: f32,
    /// ... and the open ground kept between two of them, metres (room to manoeuvre).
    pub mesa_gap_m: f32,
    /// A mesa's gully: half its floor's width (under a hull's) ...
    pub gully_half_m: f32,
    /// ... and its grade up into the mesa (past a hull's 60 %: men only).
    pub gully_grade: f32,
    /// The plain's low dunes (soft sand): how many lines of them ...
    pub hummocks: [u32; 2],
    /// ... and their height, metres.
    pub hummock_h_m: [f32; 2],
    /// Boulders at each mesa's foot.
    pub scree: u32,
    /// «Uadi»: the bed's depth under the plain, metres ...
    pub wadi_deep_m: [f32; 2],
    /// ... half its floor's width, metres (room for a hull) ...
    pub wadi_wide_half_m: [f32; 2],
    /// ... its side branches, how many ...
    pub branches: [u32; 2],
    /// ... half a branch's floor, metres ...
    pub branch_half_m: [f32; 2],
    /// ... and its depth at its head on the plain, metres (at its mouth, the bed's) ...
    pub branch_head_m: f32,
    /// ... the escarpments walling the valley, metres tall ...
    pub scarp_h_m: [f32; 2],
    /// ... in rock benches this tall, metres (the voxels round a step over its metre: a lower bench met at a slant
    /// rises under a man's step, seed 2) ...
    pub scarp_bench_m: f32,
    /// ... how far the valley's sides wander, metres ...
    pub valley_wander_m: f32,
    /// ... the plain's scattered cover, one in each cell of a grid this wide, metres (sparse: up there all are seen) ...
    pub wadi_cover_grid_m: f32,
    /// ... and the sandbag nests watching the bed's mouths toward the camp.
    pub wadi_nests: u32,
    /// The wadis' floors, every impianto's: a shade of the soil, so the covered way reads from above (sRGB).
    pub bed_col: u32,
    /// «Oasi»: the village's houses, their storeys ...
    pub oasis_floors: [i32; 2],
    /// ... the village's reach from its square's middle, metres (no palm inside it) ...
    pub oasis_core_m: f32,
    /// ... the palm grove's outer radius from the same middle, metres ...
    pub grove_r_m: [f32; 2],
    /// ... its outline swelling and drawing in (nature curved) ...
    pub grove_lobes: f32,
    /// ... the share of its cells a palm stands on ...
    pub palm_density: f64,
    /// ... the irrigation ditches out of the village through the grove (geometric: men dug them): how many ...
    pub canals: [u32; 2],
    /// ... their depth, metres ...
    pub canal_depth_m: f32,
    /// ... half their width, metres ...
    pub canal_half_m: f32,
    /// ... the spring's pool in the grove: its radius ...
    pub pool_r_m: f32,
    /// ... and its depth, metres.
    pub pool_depth_m: f32,
    /// D5, the minefield before the camp: its length and its depth, metres ...
    pub minefield_m: [f32; 2],
    /// ... how far out from the camp toward the open flank, metres ...
    pub minefield_off_m: f32,
    /// ... its anti-tank mines (a hull sets one off) ...
    pub mines_at: u32,
    /// ... and its anti-personnel mines (a man sets one off).
    pub mines_ap: u32,
}

/// The impianti: «Mare di dune».
pub const DUNES: usize = 0;
/// «Piana e mese».
pub const MESAS: usize = 1;
/// «Uadi».
pub const WADI: usize = 2;

/// «Oasi».
pub const OASIS: usize = 3;

/// A mine of a marked minefield (D5).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MineMark {
    /// Where it lies, metres.
    pub at: Vec2,
    /// An anti-tank mine (only a hull sets it off), else an anti-personnel one (a man sets it off too).
    pub anti_tank: bool,
}

/// A marked minefield (D5): a rectangle along the axes, signs round it, its mines hidden in it.
#[derive(Clone, Debug, PartialEq)]
pub struct MineField {
    /// Its middle, metres.
    pub at: Vec2,
    /// Half its size along x and along z, metres.
    pub half: Vec2,
    /// Its mines.
    pub mines: Vec<MineMark>,
}

impl MineField {
    /// Whether `q` is in it, or within `pad` metres of it.
    pub fn holds(&self, q: Vec2, pad: f32) -> bool {
        let d = (q - self.at).abs();
        d.x <= self.half.x + pad && d.y <= self.half.y + pad
    }
}

/// «Oasi»: the village, its palm grove, its ditches and pool, and the minefield before the camp.
#[derive(Clone, Debug)]
pub struct Oasis {
    /// The village's square's middle, metres.
    pub at: Vec2,
    /// The grove's mean outer radius, metres ...
    pub grove_r: f32,
    /// ... its outline's three lobes: their share of the radius and their phase.
    pub lobes: [(f32, f32); 3],
    /// The irrigation ditches: each from the village's edge out through the grove.
    pub canals: Vec<(Vec2, Vec2)>,
    /// The spring's pool's middle.
    pub pool: Vec2,
    /// The minefield before the camp.
    pub field: MineField,
}

impl Oasis {
    /// The grove's outer edge's radius toward `q`.
    pub fn rim(&self, q: Vec2) -> f32 {
        let d = q - self.at;
        let a = d.y.atan2(d.x);
        self.grove_r * (1.0 + self.lobes.iter().enumerate().map(|(i, &(k, ph))| k * (a * (i + 2) as f32 + ph).sin()).sum::<f32>())
    }
    /// The distance from `q` to the nearest ditch's middle line, metres.
    pub fn canal_d(&self, q: Vec2) -> f32 {
        self.canals
            .iter()
            .map(|&(a, b)| {
                let u = (b - a).normalize_or(Vec2::X);
                let v = q - a;
                (v - u * v.dot(u).clamp(0.0, a.distance(b))).length()
            })
            .fold(f32::INFINITY, f32::min)
    }
}

/// A side branch of «Uadi»'s bed: from its head on the plain to its mouth on the bed.
#[derive(Clone, Debug)]
pub struct Branch {
    /// Its line, a point a metre, the head first.
    pub line: Vec<Vec2>,
    /// Half its floor's width, metres.
    pub half: f32,
    /// Its depth at the head, metres (it deepens to the bed's at its mouth).
    pub head: f32,
}

/// «Uadi»'s valley: its sides, metres from the west edge, per row of metres, and the escarpments' height past them.
#[derive(Clone, Debug)]
pub struct Valley {
    /// The west side, per row.
    pub left: Vec<f32>,
    /// The east side, per row.
    pub right: Vec<f32>,
    /// The escarpments' height over the plain, metres.
    pub h: f32,
}

/// A mesa of «Piana e mese»: an island of rock with sheer benched walls and a flat top, and its gully.
#[derive(Clone, Debug)]
pub struct Mesa {
    /// Its middle.
    pub at: Vec2,
    /// Its mean radius at the top's rim, metres.
    pub r: f32,
    /// Its height over the plain, metres.
    pub h: f32,
    /// Its outline's three lobes: their share of the radius and their phase.
    pub lobes: [(f32, f32); 3],
    /// The gully: from the plain past the wall's foot (floor at the plain) up into the top (floor over it).
    pub gully: (Vec2, Vec2),
}

impl Mesa {
    /// The top's rim's radius toward `q`.
    pub fn rim(&self, q: Vec2) -> f32 {
        let d = q - self.at;
        let a = d.y.atan2(d.x);
        self.r * (1.0 + self.lobes.iter().enumerate().map(|(i, &(k, ph))| k * (a * (i + 2) as f32 + ph).sin()).sum::<f32>())
    }
    /// The farthest the rim reaches, metres.
    pub fn reach(&self) -> f32 {
        self.r * (1.0 + self.lobes.iter().map(|l| l.0.abs()).sum::<f32>())
    }
}

/// The dune sea's plan, beside the [`Layout`].
#[derive(Clone, Debug)]
pub struct Sand {
    /// Per ridge, per column: its crest's line (metres from the start's edge) ...
    pub crest: Vec<Vec<f32>>,
    /// ... and its height there, the saddles in it.
    pub height: Vec<Vec<f32>>,
    /// The wadi's line, a point a metre.
    pub wadi: Vec<Vec2>,
    /// Half its floor's width, metres.
    pub wadi_half: f32,
    /// Its depth, metres.
    pub wadi_depth: f32,
    /// The hulls' ramps: a point on the wadi's line, both its banks.
    pub ramps: Vec<Vec2>,
    /// The raiders' camp.
    pub camp: Vec2,
    /// The start and the exit (the dunes flattened round them).
    pub start: Vec2,
    /// See `start`.
    pub exit: Vec2,
    /// «Piana e mese»: the mesas.
    pub mesas: Vec<Mesa>,
    /// «Uadi»: the bed's side branches ...
    pub branches: Vec<Branch>,
    /// ... and the valley between its escarpments.
    pub valley: Option<Valley>,
    /// «Oasi»: the village, its grove and the minefield.
    pub oasis: Option<Oasis>,
}

fn lerp(a: [f32; 2], v: f32) -> f32 {
    a[0] + (a[1] - a[0]) * v
}

fn smooth(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The plan of a desert stage from `seed`: one of the impianti by the weights `layouts` (or `force_layout`).
pub fn plan(c: &ModCfg, dc: &DesertCfg, seed: u64, look: usize) -> Layout {
    let pick = dc.force_layout.unwrap_or_else(|| {
        let total: f64 = dc.layouts.iter().sum();
        let mut v = LandRng::new((seed as u32) ^ 0x0de5_1a70).next_f64() * total;
        let mut k = 0;
        while k + 1 < dc.layouts.len() && v >= dc.layouts[k] {
            v -= dc.layouts[k];
            k += 1;
        }
        k
    });
    match pick {
        MESAS => plan_mesas(c, dc, seed, look),
        OASIS => plan_oasis(c, dc, seed, look),
        WADI => plan_wadi(c, dc, seed, look),
        _ => plan_dunes(c, dc, seed, look),
    }
}

/// «Mare di dune»: the ridges, the saddles, the wadi, the track, the camp and the lots.
fn plan_dunes(c: &ModCfg, dc: &DesertCfg, seed: u64, look: usize) -> Layout {
    let g = c.tiles.max(7);
    let t = c.tile_m;
    let n = g * t;
    let (nf, tf) = (n as f32, t as f32);
    let mut rng = LandRng::new((seed as u32) ^ 0x0de5_e27a);
    let mut r = move || rng.next_f64() as f32;
    // the track's side: west, or mirrored east (everything is laid west, then mirrored)
    let flip = r() < 0.5;
    let span = dc.ridges[1] - dc.ridges[0];
    let k = (dc.ridges[0] + ((r() * (span + 1) as f32) as u32).min(span)) as usize;
    let s = seed as i32;
    // the wadi: its mean line on the far half, wandering, from edge to edge
    let wx0 = nf * (0.62 + 0.12 * r());
    let wadi_corners: Vec<Vec2> = (0..=8)
        .map(|j| {
            let z = -4.0 + (nf + 8.0) * j as f32 / 8.0;
            let wob = (fbm(f64::from(z) / 70.0, 1.3, s ^ 0x3ad1, 3) as f32 - 0.5) * 2.0 * dc.wadi_wander_m;
            Vec2::new((wx0 + wob).clamp(nf * 0.52, nf - 26.0), z)
        })
        .collect();
    let wadi = modular::resample(&modular::chaikin(&wadi_corners, 3), 1.0);
    let wadi_x = |z: f32| wadi.iter().min_by(|a, b| (a.y - z).abs().total_cmp(&(b.y - z).abs())).map_or(wx0, |p| p.x);
    // the camp on the wadi's near bank (toward the track), in the last row but one; the exit beyond, by the track
    let camp_row = g - 2;
    let cz = camp_row as f32 * tf + tf / 2.0;
    let camp_col = (((wadi_x(cz) - 30.0) / tf).floor().max(1.0) as usize).min(g - 2);
    let camp = Vec2::new(camp_col as f32 * tf + tf / 2.0, cz);
    let start_col = ((nf * (0.18 + 0.12 * r())) / tf) as usize;
    let start = Vec2::new(start_col as f32 * tf + tf / 2.0, tf / 2.0);
    let exit_col = ((nf * (0.2 + 0.15 * r())) / tf) as usize;
    let exit = Vec2::new(exit_col as f32 * tf + tf / 2.0, nf - tf / 2.0);
    // the ridges: their mean lines evenly between the first and the last, wandering crests, heights rolling along
    // them, a saddle on the track's side (its crossing) and now and then a second one
    let (z0, z1) = (dc.ridges_at[0] * nf, dc.ridges_at[1] * nf);
    let mut crest = Vec::with_capacity(k);
    let mut height = Vec::with_capacity(k);
    let mut saddle_x = Vec::with_capacity(k);
    for j in 0..k {
        let zm = z0 + (z1 - z0) * j as f32 / (k - 1).max(1) as f32 + (r() - 0.5) * 8.0;
        let h = lerp(dc.ridge_h_m, r());
        let xs = nf * (0.12 + 0.3 * r());
        let second = (r() < 0.5).then(|| nf * (0.5 + 0.4 * r()));
        let jf = f64::from(j as u32);
        let line: Vec<f32> = (0..n).map(|x| zm + (fbm(x as f64 / 84.0, jf * 3.1, s ^ 0x7e57, 3) as f32 - 0.5) * 2.0 * dc.crest_wander_m).collect();
        let hs: Vec<f32> = (0..n)
            .map(|x| {
                let xf = x as f32 + 0.5;
                // (the ridge swelling and thinning along its length, now and then broken: a gap where the roll runs out)
                let roll = (0.85 + (fbm(f64::from(xf) / 46.0, jf * 5.7, s ^ 0x4e19, 2) as f32 - 0.5) * dc.ridge_roll).clamp(0.0, 1.25);
                let dip = |at: f32| 1.0 - (1.0 - dc.saddle_h) * (-((xf - at) / dc.saddle_w_m).powi(2)).exp();
                (h * roll * dip(xs) * second.map_or(1.0, dip)).min(dc.ridge_h_m[1])
            })
            .collect();
        crest.push(line);
        height.push(hs);
        saddle_x.push(xs);
    }
    // the hulls' ramps: near the start and before the camp
    let ramp_at = |z: f32| Vec2::new(wadi_x(z), z);
    let ramps = vec![ramp_at(nf * 0.1), ramp_at(camp.y - 34.0)];
    // the track: from the start over each ridge's saddle to the exit
    let mut corners = vec![start, Vec2::new(start.x, start.y + 14.0)];
    for j in 0..k {
        let xs = saddle_x[j];
        let zc = crest[j][(xs as usize).min(n - 1)];
        corners.push(Vec2::new(xs, zc - 16.0));
        corners.push(Vec2::new(xs, zc + 14.0));
    }
    corners.push(Vec2::new(exit.x, exit.y - 18.0));
    corners.push(exit);
    let pts = modular::resample(&modular::chaikin(&corners, 2), 2.0);
    // mirrored east when the track's side is the east
    let mx = |v: Vec2| if flip { Vec2::new(nf - v.x, v.y) } else { v };
    let rev = |v: Vec<f32>| if flip { v.into_iter().rev().collect() } else { v };
    let pts: Vec<Vec2> = pts.into_iter().map(mx).collect();
    let crest: Vec<Vec<f32>> = crest.into_iter().map(rev).collect();
    let height: Vec<Vec<f32>> = height.into_iter().map(rev).collect();
    let wadi: Vec<Vec2> = wadi.into_iter().map(mx).collect();
    let ramps: Vec<Vec2> = ramps.into_iter().map(mx).collect();
    let (camp, start, exit) = (mx(camp), mx(start), mx(exit));
    let wadi_half = lerp(dc.wadi_half_m, r());
    let wadi_depth = lerp(dc.wadi_depth_m, r());
    // the lots: open (the dunes and the corridors), the camp an outpost, a battle's wrecks in a middle row
    let tile_of = |p: Vec2| ((p.x.max(0.0) as usize) / t).min(g - 1) + g * ((p.y.max(0.0) as usize) / t).min(g - 1);
    let mid = |i: usize| Vec2::new((i % g) as f32 * tf + tf / 2.0, (i / g) as f32 * tf + tf / 2.0);
    let mut road_tile = vec![false; g * g];
    for p in &pts {
        road_tile[tile_of(*p)] = true;
    }
    let mut lot = vec![Lot::Open; g * g];
    lot[tile_of(camp)] = Lot::Outpost;
    lot[tile_of(start)] = Lot::Start;
    lot[tile_of(exit)] = Lot::Exit;
    let wadi_d = |p: Vec2| wadi.iter().map(|w| w.distance(p)).fold(f32::INFINITY, f32::min);
    let mut cands: Vec<usize> = (g / 2 - 1..=g / 2 + 1)
        .flat_map(|row| (1..g - 1).map(move |col| col + g * row))
        .filter(|&i| lot[i] == Lot::Open && !road_tile[i] && wadi_d(mid(i)) > 26.0)
        .collect();
    let mut wreck = None;
    if !cands.is_empty() {
        let pick = cands.swap_remove(((r() * cands.len() as f32) as usize).min(cands.len() - 1));
        lot[pick] = Lot::Wreck;
        wreck = Some(mid(pick));
    }
    let mut lay = Layout::bare(g, t, look, lot, road_tile, vec![Way::bare(pts, roads::TRACK)], start, exit, Some(camp));
    lay.wreck = wreck;
    lay.sand = Some(Sand { crest, height, wadi, wadi_half, wadi_depth, ramps, camp, start, exit, mesas: Vec::new(), branches: Vec::new(), valley: None, oasis: None });
    lay
}

/// The dunes' height over the corridors at a cell's middle: the tallest ridge's there, flattened round the start, the
/// camp and the exit.
pub fn dune_at(dc: &DesertCfg, sd: &Sand, n: usize, x: usize, z: usize) -> f32 {
    let q = Vec2::new(x as f32 + 0.5, z as f32 + 0.5);
    let xc = x.min(n - 1);
    let mut h = 0.0f32;
    for (line, hs) in sd.crest.iter().zip(&sd.height) {
        let hj = hs[xc];
        if hj < 0.05 {
            continue;
        }
        let d = q.y - line[xc];
        let k = if d < 0.0 { dc.windward_k } else { dc.lee_k };
        let w = k[0] * hj + k[1];
        let tt = 1.0 - d.abs() / w;
        if tt > 0.0 {
            h = h.max(hj * tt * tt * (3.0 - 2.0 * tt));
        }
    }
    let calm = smooth(14.0, 30.0, q.distance(sd.camp)).min(smooth(10.0, 24.0, q.distance(sd.start))).min(smooth(10.0, 24.0, q.distance(sd.exit)));
    let oasis = sd.oasis.as_ref().map_or(1.0, |o| smooth(o.grove_r * 1.3 + 4.0, o.grove_r * 1.3 + 30.0, q.distance(o.at)));
    h * calm.min(oasis)
}

/// The corridors' level over the world's bed: the wadi sunk under them, its floor a metre over the bed.
fn corridor_m(g0: f32, sd: &Sand) -> f32 {
    g0 + sd.wadi_depth + 1.0
}

/// The stage's ground: the corridors, the ridges, the wadi with its ramps and the track laid over it all. Returns the
/// heights, the water (none) and the track's profile, as [`modular::ground`] does.
pub fn ground(c: &ModCfg, lay: &Layout, sd: &Sand, b: &BuildCfg, base_m: f32, seed: u64) -> (Vec<f32>, Vec<f32>, Vec<Vec<f32>>) {
    let n = lay.side;
    let (g0, _) = modular::heights(c, base_m);
    let no_water = vec![-1.0f32; n * n];
    let Some(dc) = c.desert.as_ref() else {
        return (vec![g0; n * n], no_water, lay.ways.iter().map(|w| vec![g0; w.pts.len()]).collect());
    };
    let q = |h: f32| (h * 4.0).round() / 4.0;
    let s = seed as i32;
    let level = corridor_m(g0, sd);
    let mut water = no_water;
    // the corridors a little rolling, the dunes on them
    let mut hf = vec![0.0f32; n * n];
    for z in 0..n {
        for x in 0..n {
            let roll = (fbm(x as f64 / 36.0, z as f64 / 36.0, s ^ 0x9a7d, 3) as f32 - 0.5) * dc.corridor_roll_m;
            let q = Vec2::new(x as f32 + 0.5, z as f32 + 0.5);
            hf[x + n * z] = level + roll + dune_at(dc, sd, n, x, z).max(mesa_at(dc, sd, q, s)).max(scarp_at(dc, sd, q, s));
        }
    }
    // the mesas' gullies: a slot cut at their grade from the plain up into the top, its walls sheer
    for m in &sd.mesas {
        let (f, i) = m.gully;
        let u = (i - f).normalize_or(Vec2::Y);
        // (its climb from the wall's real foot on its line: from a fixed 3 m the outline's swell left a 1.25 m step at
        // the foot, seed 2) and on 4 m past its planned end, so it comes out on the top whatever its roll
        let foot = (0..80).map(|k| k as f32 * 0.5).find(|&a| mesa_at(dc, sd, f + u * a, s) > 0.2).map_or(3.0, |a| (a - 0.5).max(0.0));
        let len = f.distance(i) + 4.0;
        let i = f + u * len;
        let (lo, hi) = (f.min(i) - Vec2::splat(3.0), f.max(i) + Vec2::splat(3.0));
        for z in (lo.y.max(0.0) as usize)..=((hi.y as usize).min(n - 1)) {
            for x in (lo.x.max(0.0) as usize)..=((hi.x as usize).min(n - 1)) {
                let v = Vec2::new(x as f32 + 0.5, z as f32 + 0.5) - f;
                let along = v.dot(u).clamp(0.0, len);
                if (v - u * along).length() <= dc.gully_half_m {
                    let k = x + n * z;
                    hf[k] = hf[k].min(level + (along - foot).max(0.0) * dc.gully_grade);
                }
            }
        }
    }
    // «Uadi»'s branches: from a shallow head on the plain deepening to the bed's floor at their mouth, banks a man climbs
    for br in &sd.branches {
        let reach = br.half + (sd.wadi_depth + 2.0) / dc.wadi_bank_grade;
        let (d, k) = modular::near_line(n, &br.line, reach);
        let last = br.line.len().saturating_sub(1).max(1) as f32;
        for i in 0..n * n {
            if d[i].is_finite() {
                let depth = br.head + (sd.wadi_depth - br.head) * (k[i] as f32 / last);
                hf[i] = hf[i].min(level - depth + (d[i] - br.half).max(0.0) * dc.wadi_bank_grade);
            }
        }
    }
    // the wadi: its floor, banks a man climbs, cut through the dunes
    let floor = level - sd.wadi_depth;
    let reach = sd.wadi_half + (sd.wadi_depth + 6.0) / dc.wadi_bank_grade;
    let (d, _) = modular::near_line(n, &sd.wadi, reach);
    for i in 0..n * n {
        if d[i].is_finite() {
            hf[i] = hf[i].min(floor + (d[i] - sd.wadi_half).max(0.0) * dc.wadi_bank_grade);
        }
    }
    // the hulls' ramps: a cut at their grade from the floor up out of each bank
    for &rp in &sd.ramps {
        let j = (0..sd.wadi.len()).min_by(|&a, &b| sd.wadi[a].distance(rp).total_cmp(&sd.wadi[b].distance(rp))).unwrap_or(0);
        let (a, bb) = (sd.wadi[j.saturating_sub(3)], sd.wadi[(j + 3).min(sd.wadi.len() - 1)]);
        let along = (bb - a).normalize_or(Vec2::Y);
        let out = along.perp();
        let len = sd.wadi_half + (sd.wadi_depth + 7.0) / dc.ramp_grade;
        let (lo_x, hi_x) = ((rp.x - len - 2.0).max(0.0) as usize, ((rp.x + len + 2.0) as usize).min(n - 1));
        let (lo_z, hi_z) = ((rp.y - len - 2.0).max(0.0) as usize, ((rp.y + len + 2.0) as usize).min(n - 1));
        for z in lo_z..=hi_z {
            for x in lo_x..=hi_x {
                let v = Vec2::new(x as f32 + 0.5, z as f32 + 0.5) - rp;
                if v.dot(along).abs() > dc.ramp_half_m {
                    continue;
                }
                let o = v.dot(out).abs();
                if o <= len {
                    let i = x + n * z;
                    hf[i] = hf[i].min(floor + (o - sd.wadi_half).max(0.0) * dc.ramp_grade);
                }
            }
        }
    }
    // «Oasi»: the irrigation ditches (straight, sheer: men dug them) and the spring's pool, its water a little under
    // the plain
    if let Some(o) = &sd.oasis {
        for z in 0..n {
            for x in 0..n {
                let p = Vec2::new(x as f32 + 0.5, z as f32 + 0.5);
                let i = x + n * z;
                if o.canal_d(p) <= dc.canal_half_m {
                    hf[i] = hf[i].min(level - dc.canal_depth_m);
                }
                let d = p.distance(o.pool);
                if d <= dc.pool_r_m + 1.5 {
                    let bowl = 1.0 - smooth(dc.pool_r_m * 0.55, dc.pool_r_m + 1.5, d);
                    hf[i] = hf[i].min(level - dc.pool_depth_m * bowl);
                    if d <= dc.pool_r_m * 0.9 {
                        water[i] = level - 0.35;
                    }
                }
            }
        }
    }
    for h in &mut hf {
        *h = q(*h);
    }
    // the track: its profile from the ground at its grade, then laid, each cell to its nearest point's height
    let at = |p: Vec2| (p.x.max(0.0) as usize).min(n - 1) + n * (p.y.max(0.0) as usize).min(n - 1);
    let mut profiles = Vec::new();
    for w in &lay.ways {
        let mm = w.pts.len();
        let raw: Vec<f32> = w.pts.iter().map(|p| hf[at(*p)]).collect();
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
        let hw = wd / 2.0;
        let (d, k) = modular::near_line(n, &w.pts, hw + 8.0);
        let prof = &profiles[wi];
        for i in 0..n * n {
            if !d[i].is_finite() {
                continue;
            }
            let h = prof[k[i] as usize];
            let e = d[i] - (hw + 1.0);
            hf[i] = if e <= 0.0 { h } else { hf[i].clamp(h - e, h + e) };
        }
    }
    (hf, water, profiles)
}

/// The cells of the wadi's floor and its branches' (painted in beaten earth: the covered way read from above), a metre
/// a cell, `n` a side.
pub fn bed_mask(n: usize, sd: &Sand) -> Vec<bool> {
    let mut m = vec![false; n * n];
    if sd.wadi.len() > 1 {
        let (d, _) = modular::near_line(n, &sd.wadi, sd.wadi_half);
        for (a, b) in m.iter_mut().zip(&d) {
            *a |= b.is_finite();
        }
    }
    for br in &sd.branches {
        let (d, _) = modular::near_line(n, &br.line, br.half);
        for (a, b) in m.iter_mut().zip(&d) {
            *a |= b.is_finite();
        }
    }
    m
}

/// D1: the cells of soft sand: the dunes standing over the corridors, off the track and out of the wadi.
pub fn soft_mask(c: &ModCfg, lay: &Layout, sd: &Sand, hf: &[f32], b: &BuildCfg, base_m: f32) -> Vec<bool> {
    let n = lay.side;
    let Some(dc) = c.desert.as_ref() else { return Vec::new() };
    let (g0, _) = modular::heights(c, base_m);
    let low = corridor_m(g0, sd) - dc.corridor_roll_m;
    let mut road = vec![false; n * n];
    for w in &lay.ways {
        let (wd, _) = modular::width_grade(b, w.class);
        let (d, _) = modular::near_line(n, &w.pts, wd / 2.0 + 1.5);
        for (r, dv) in road.iter_mut().zip(&d) {
            *r |= dv.is_finite();
        }
    }
    let s = 0;
    (0..n * n)
        .map(|i| {
            let q = Vec2::new((i % n) as f32 + 0.5, (i / n) as f32 + 0.5);
            !road[i] && hf[i] >= low && dune_at(dc, sd, n, i % n, i / n) > dc.soft_above_m && mesa_at(dc, sd, q, s) < 0.1
        })
        .collect()
}

/// The dune sea's dressing: cover scattered thin (a rock or a burnt wreck in each cell of a wide grid, none on the
/// track or by the wadi), boulders on the wadi's floor, patches of dry scrub on the dunes (`wood` mask 4: bushes that
/// hide a man and that a hull crushes).
pub fn dress(p: &mut Plot, lay: &Layout, sd: &Sand, c: &ModCfg, seed: u64, wood: &mut [u8]) {
    let Some(dc) = c.desert.as_ref() else { return };
    let n = lay.side;
    let ni = n as i32;
    let nf = n as f32;
    let mut rng = LandRng::new((seed as u32) ^ 0x0de5_d4e5);
    let mut r = move || rng.next_f64() as f32;
    let (mut dw, _) = modular::near_line(n, &sd.wadi, sd.wadi_half + sd.wadi_depth / dc.wadi_bank_grade + 4.0);
    for br in &sd.branches {
        let (db, _) = modular::near_line(n, &br.line, br.half + sd.wadi_depth / dc.wadi_bank_grade + 3.0);
        for (a, b) in dw.iter_mut().zip(db) {
            *a = a.min(b);
        }
    }
    let near_wadi = |x: i32, z: i32| dw[(x.clamp(0, ni - 1) as usize) + n * (z.clamp(0, ni - 1) as usize)].is_finite();
    let on_mesa = |q: Vec2| sd.mesas.iter().any(|m| q.distance(m.at) < m.rim(q) + m.h / dc.mesa_grade + 2.0);
    let s = seed as i32;
    let on_scarp = |q: Vec2| scarp_at(dc, sd, q - Vec2::X * 3.0, s) > 0.0 || scarp_at(dc, sd, q + Vec2::X * 3.0, s) > 0.0;
    let in_oasis = |q: Vec2| sd.oasis.as_ref().is_some_and(|o| q.distance(o.at) < o.rim(q) + 8.0 || o.field.holds(q, 4.0));
    let away = |q: Vec2| q.distance(sd.camp) > 20.0 && q.distance(sd.start) > 18.0 && q.distance(sd.exit) > 16.0 && !on_mesa(q) && !on_scarp(q) && !in_oasis(q);
    // «Piana e mese»: boulders fallen at each mesa's foot (not across its gully), a sandbag nest on its rim toward the
    // start (the sniper's and the anti-tank gun's post)
    for m in &sd.mesas {
        for k in 0..dc.scree {
            let a = (k as f32 + r()) / dc.scree as f32 * std::f32::consts::TAU;
            let dir = Vec2::new(a.cos(), a.sin());
            let probe = m.at + dir * m.r;
            let q = m.at + dir * (m.rim(probe) + m.h / dc.mesa_grade + 2.0 + r() * 4.0);
            let (xi, zi) = (q.x as i32, q.y as i32);
            let off_gully = {
                let (f, i) = m.gully;
                let u = (i - f).normalize_or(Vec2::Y);
                let v = q - f;
                (v - u * v.dot(u).clamp(0.0, f.distance(i))).length() > 5.0
            };
            if off_gully && p.in_map(xi, zi) && modular::free(p, xi - 2, zi - 2, 5, 5, 1) {
                let big = 1.3 + r() * 0.9;
                kit::rock_outcrop(p, xi, zi, f64::from(big), f64::from(big * 0.85));
                p.cover.push([xi, zi]);
            }
        }
        // (two nests, off the gully's way out onto the top: one sat on it and shut it, seed 2)
        let toward = (sd.start - m.at).normalize_or(Vec2::NEG_Y);
        let (gf, gi) = m.gully;
        let gu = (gi - gf).normalize_or(Vec2::Y);
        let off_gully = |q: Vec2| {
            let v = q - gf;
            (v - gu * v.dot(gu).clamp(0.0, gf.distance(gi) + 6.0)).length() > 6.0
        };
        let mut nests = 0;
        for side in [-0.5f32, 0.5, -1.0, 1.0, -0.2, 0.2] {
            if nests == 2 {
                break;
            }
            let dir = (toward + toward.perp() * side).normalize_or(toward);
            let q = m.at + dir * (m.rim(m.at + dir * m.r) - 3.0);
            let (xi, zi) = (q.x as i32, q.y as i32);
            if off_gully(q) && p.in_map(xi, zi) && modular::free(p, xi - 2, zi, 4, 1, 0) {
                nests += 1;
                let g = p.ground(xi, zi);
                modular::sandbags(p, xi - 2, zi, 4, dir.x.abs() < dir.y.abs(), g);
                p.cover.push([xi, zi]);
            }
        }
    }
    // «Uadi»: the bed's mouths toward the camp watched from sandbag nests on its banks (its far ramps and where the
    // branches come in past the middle), a nest facing the bed; boulders down each branch
    if sd.valley.is_some() {
        let len = sd.wadi.len();
        let mut mouths: Vec<Vec2> = sd.ramps.iter().copied().filter(|rp| rp.y > nf * 0.4).collect();
        mouths.extend(sd.branches.iter().filter_map(|b| b.line.last().copied()).filter(|m| m.y > nf * 0.4));
        mouths.sort_by(|a, b| b.y.total_cmp(&a.y));
        let mut nests = 0;
        for m in mouths {
            if nests >= dc.wadi_nests {
                break;
            }
            let j = (0..len).min_by(|&a, &b| sd.wadi[a].distance(m).total_cmp(&sd.wadi[b].distance(m))).unwrap_or(0);
            let along = (sd.wadi[(j + 3).min(len - 1)] - sd.wadi[j.saturating_sub(3)]).normalize_or(Vec2::Y);
            // on the camp's bank, a little downstream of the mouth, back from the bank's lip
            let toward = if (sd.camp - sd.wadi[j]).dot(along.perp()) > 0.0 { along.perp() } else { -along.perp() };
            for shift in [6.0f32, 12.0, 0.0, 18.0] {
                let q = sd.wadi[j] + along * shift + toward * (sd.wadi_half + sd.wadi_depth / dc.wadi_bank_grade + 5.0);
                let (xi, zi) = (q.x as i32, q.y as i32);
                let ax = toward.x.abs() < toward.y.abs();
                let (x0, z0) = if ax { (xi - 2, zi) } else { (xi, zi - 2) };
                if p.in_map(xi, zi) && modular::free(p, x0, z0, if ax { 4 } else { 1 }, if ax { 1 } else { 4 }, 0) {
                    let g = p.ground(xi, zi);
                    modular::sandbags(p, x0, z0, 4, ax, g);
                    p.cover.push([xi, zi]);
                    nests += 1;
                    break;
                }
            }
        }
        for br in &sd.branches {
            let bl = br.line.len();
            for k in 0..3 {
                let j = ((k as f32 + 0.3 + 0.4 * r()) / 3.0 * bl as f32) as usize;
                let Some(&w) = br.line.get(j.min(bl.saturating_sub(1))) else { continue };
                let (xi, zi) = (w.x as i32, w.y as i32);
                if p.in_map(xi, zi) && w.distance(sd.start) > 14.0 && modular::free(p, xi - 1, zi - 1, 2, 2, 0) {
                    kit::rock_outcrop(p, xi, zi, 0.9, 0.9);
                    p.cover.push([xi, zi]);
                }
            }
        }
    }
    // the scattered cover: one in each grid cell, jittered, a rock or (one in three) a burnt wreck
    let step = if sd.valley.is_some() { dc.wadi_cover_grid_m } else { dc.cover_grid_m };
    let cells = (nf / step).ceil() as i32;
    for gz in 0..cells {
        for gx in 0..cells {
            let q = Vec2::new((gx as f32 + 0.2 + 0.6 * r()) * step, (gz as f32 + 0.2 + 0.6 * r()) * step);
            let wreck = r() < 0.33;
            let big = 1.4 + r();
            let ax = r() < 0.5;
            let (xi, zi) = (q.x as i32, q.y as i32);
            if !p.in_map(xi, zi) || near_wadi(xi, zi) || !away(q) {
                continue;
            }
            if wreck {
                if modular::free(p, xi - 3, zi - 3, 7, 7, 1) {
                    let g = p.ground(xi, zi);
                    kit::fine_car(p, xi - 2, zi - 1, g, ax, fm::METAL);
                    p.wrecks.push([xi as f32, zi as f32]);
                    p.cover.push([xi, zi]);
                }
            } else if modular::free(p, xi - 2, zi - 2, 5, 5, 1) {
                kit::rock_outcrop(p, xi, zi, f64::from(big), f64::from(big * 0.9));
                p.cover.push([xi, zi]);
            }
        }
    }
    // the crests: rocks along each ridge's top every 20-36 m (the dune's crest is the position to take: a man lies
    // behind its rock, a hull stops hull-down below it), none on the track or by the wadi
    for (line, hs) in sd.crest.iter().zip(&sd.height) {
        let mut x = 6.0 + r() * 14.0;
        while x < nf - 6.0 {
            let xi = x as usize;
            let q = Vec2::new(x, line[xi.min(n - 1)] + (r() - 0.5) * 3.0);
            let big = 1.2 + r() * 0.7;
            let (bx, bz) = (q.x as i32, q.y as i32);
            if hs[xi.min(n - 1)] > 0.4 && p.in_map(bx, bz) && !near_wadi(bx, bz) && away(q) && modular::free(p, bx - 2, bz - 2, 5, 5, 1) {
                kit::rock_outcrop(p, bx, bz, f64::from(big), f64::from(big * 0.8));
                p.cover.push([bx, bz]);
            }
            x += dc.crest_cover_m[0] + r() * (dc.crest_cover_m[1] - dc.crest_cover_m[0]);
        }
    }
    // along the track: a burnt-out convoy, a wreck or a rock beside it every 30-45 m, the sides in turn
    for w in &lay.ways {
        let (mut run, mut next, mut side) = (0.0f32, 20.0f32, 1.0f32);
        for j in 1..w.pts.len().saturating_sub(1) {
            run += w.pts[j].distance(w.pts[j - 1]);
            if run < next {
                continue;
            }
            let dir = (w.pts[j + 1] - w.pts[j - 1]).normalize_or(Vec2::Y);
            let q = w.pts[j] + dir.perp() * side * dc.track_cover_off_m;
            let (xi, zi) = (q.x as i32, q.y as i32);
            if p.in_map(xi, zi) && away(q) {
                if r() < 0.5 && modular::free(p, xi - 3, zi - 3, 7, 7, 1) {
                    let g = p.ground(xi, zi);
                    kit::fine_car(p, xi - 2, zi - 1, g, dir.x.abs() > dir.y.abs(), fm::METAL);
                    p.wrecks.push([xi as f32, zi as f32]);
                    p.cover.push([xi, zi]);
                } else if modular::free(p, xi - 2, zi - 2, 5, 5, 1) {
                    kit::rock_outcrop(p, xi, zi, 1.5, 1.3);
                    p.cover.push([xi, zi]);
                }
            }
            side = -side;
            next = run + dc.track_cover_m[0] + r() * (dc.track_cover_m[1] - dc.track_cover_m[0]);
        }
    }
    // the wadi's floor: boulders in it, its cover
    let len = sd.wadi.len();
    for k in 0..dc.wadi_rocks {
        let j = (((k as f32 + 0.3 + 0.4 * r()) / dc.wadi_rocks as f32) * len as f32) as usize;
        let j = j.min(len.saturating_sub(1));
        let Some(&w) = sd.wadi.get(j) else { continue };
        let side = if k % 2 == 0 { 1.0 } else { -1.0 };
        let dir = (sd.wadi[(j + 2).min(len - 1)] - sd.wadi[j.saturating_sub(2)]).normalize_or(Vec2::Y);
        let q = w + dir.perp() * side * (sd.wadi_half * 0.5);
        let (xi, zi) = (q.x as i32, q.y as i32);
        if p.in_map(xi, zi) && sd.ramps.iter().all(|rp| rp.distance(q) > 10.0) && modular::free(p, xi - 1, zi - 1, 3, 3, 0) {
            kit::rock_outcrop(p, xi, zi, 1.2, 1.1);
            p.cover.push([xi, zi]);
        }
    }
    // «Oasi»: the palms between the village and the grove's edge (`wood` mask 5), off the ditches and the pool, low
    // scrub under them in patches; reeds round the pool; two wells by the ditches' heads; the minefield's signs
    if let Some(o) = sd.oasis.as_ref() {
        for z in 0..n {
            for x in 0..n {
                let i = x + n * z;
                if wood[i] != 0 || p.road[i] != 0 {
                    continue;
                }
                let q = Vec2::new(x as f32 + 0.5, z as f32 + 0.5);
                let d = q.distance(o.at);
                let dp = q.distance(o.pool);
                if dp > dc.pool_r_m + 0.5 && dp < dc.pool_r_m + 2.5 {
                    if kit_hash(x, z) < 0.7 {
                        wood[i] = 4;
                    }
                    continue;
                }
                if d > dc.oasis_core_m && d < o.rim(q) && o.canal_d(q) > dc.canal_half_m + 1.0 && dp > dc.pool_r_m + 2.5 && !o.field.holds(q, 3.0) {
                    wood[i] = if fbm(x as f64 / 7.0, z as f64 / 7.0, s ^ 0x0a5e, 2) > 0.64 { 4 } else { 5 };
                }
            }
        }
        for &(a, b) in o.canals.iter().take(2) {
            let u = (b - a).normalize_or(Vec2::X);
            let q = a + u * 3.0 + u.perp() * 2.5;
            let (xi, zi) = (q.x as i32, q.y as i32);
            if p.in_map(xi, zi) && modular::free(p, xi - 1, zi - 1, 3, 3, 0) {
                let g = p.ground(xi, zi);
                kit::fine_cylinder(p, f64::from(xi), f64::from(zi), 1.2, f64::from(g), 1.0, fm::ADOBE, None, None, None);
                let mut well = super::plot::Prop::new(super::plot::PropKind::Well, f64::from(xi) + 0.5, f64::from(g) + 1.0, f64::from(zi) + 0.5);
                well.anchor[1] = g;
                p.props.push(well);
                p.cover.push([xi, zi]);
            }
        }
        // the minefield's signs: a stake every 7-8 m round its edges, a metre and a half out, facing out
        let f = &o.field;
        let (hx, hz) = (f.half.x + 1.5, f.half.y + 1.5);
        let mut signs: Vec<(Vec2, f64)> = Vec::new();
        let across = (f.half.x * 2.0 / 7.5).ceil().max(1.0) as i32;
        let along = (f.half.y * 2.0 / 7.5).ceil().max(1.0) as i32;
        for k in 0..across {
            let x = -f.half.x + f.half.x * 2.0 * (k as f32 + 0.5) / across as f32;
            signs.push((f.at + Vec2::new(x, -hz), 0.0));
            signs.push((f.at + Vec2::new(x, hz), 0.0));
        }
        for k in 0..along {
            let z = -f.half.y + f.half.y * 2.0 * (k as f32 + 0.5) / along as f32;
            signs.push((f.at + Vec2::new(-hx, z), std::f64::consts::FRAC_PI_2));
            signs.push((f.at + Vec2::new(hx, z), std::f64::consts::FRAC_PI_2));
        }
        for (q, yaw) in signs {
            let (xi, zi) = (q.x as i32, q.y as i32);
            if p.in_map(xi, zi) && modular::free(p, xi, zi, 1, 1, 0) {
                let g = p.ground(xi, zi);
                kit::mine_sign(p, xi, zi, g, yaw);
            }
        }
    }
    // dry scrub on the dunes, in patches
    for z in 0..n {
        for x in 0..n {
            let i = x + n * z;
            if wood[i] != 0 || p.road[i] != 0 {
                continue;
            }
            let h = dune_at(dc, sd, n, x, z);
            if h > 0.4 && h < 2.6 && fbm(x as f64 / 6.0, z as f64 / 6.0, s ^ 0x5c2b, 2) > dc.scrub_above {
                wood[i] = 4;
            }
        }
    }
}

/// A mesa's height over the plain at `q`: its top (a little rolling), its benched walls, nothing past their foot.
pub fn mesa_at(dc: &DesertCfg, sd: &Sand, q: Vec2, seed: i32) -> f32 {
    let mut h = 0.0f32;
    for (k, m) in sd.mesas.iter().enumerate() {
        let d = q.distance(m.at);
        let run = m.h / dc.mesa_grade;
        if d > m.reach() + run {
            continue;
        }
        let rim = m.rim(q);
        let here = if d <= rim {
            m.h + (fbm(f64::from(q.x) / 14.0, f64::from(q.y) / 14.0, seed ^ (0x3e5a + k as i32), 2) as f32 - 0.5) * 0.6
        } else if d < rim + run {
            // benches: a ledge, then a sheer rise; their lines wander a little
            let tt = 1.0 - (d - rim) / run;
            let nb = (m.h / dc.mesa_bench_m).ceil().max(1.0);
            let wob = (fbm(f64::from(q.x) / 7.0, f64::from(q.y) / 7.0, seed ^ (0x3e6b + k as i32), 2) as f32 - 0.5) * 0.12;
            let u = (tt + wob).clamp(0.0, 0.999) * nb;
            m.h * ((u.floor() + if u.fract() > 0.72 { 1.0 } else { 0.0 }) / nb).min(1.0)
        } else {
            0.0
        };
        h = h.max(here);
    }
    h
}

/// «Uadi»'s escarpments' height over the plain at `q`: nothing in the valley, rock benches rising past its sides to
/// their top (no hull and no man climbs them), the benches' lines wandering a little.
pub fn scarp_at(dc: &DesertCfg, sd: &Sand, q: Vec2, seed: i32) -> f32 {
    let Some(v) = sd.valley.as_ref() else { return 0.0 };
    let z = (q.y.max(0.0) as usize).min(v.left.len().saturating_sub(1));
    let out = (v.left[z] - q.x).max(q.x - v.right[z]);
    if out <= 0.0 {
        return 0.0;
    }
    let run = v.h / dc.mesa_grade;
    let nb = (v.h / dc.scarp_bench_m).ceil().max(1.0);
    let wob = (fbm(f64::from(q.x) / 7.0, f64::from(q.y) / 7.0, seed ^ 0x5ca7, 2) as f32 - 0.5) * 0.12;
    let u = ((out / run).min(1.0) + wob).clamp(0.0, 1.0) * nb;
    if out >= run {
        return v.h + (fbm(f64::from(q.x) / 14.0, f64::from(q.y) / 14.0, seed ^ 0x5ca8, 2) as f32 - 0.5) * 0.6;
    }
    v.h * ((u.floor() + if u.fract() > 0.72 { 1.0 } else { 0.0 }) / nb).min(1.0)
}

/// «Uadi»: an elongated valley 7-8 tiles wide between rock escarpments, a flat gravel plain where everyone is seen; a
/// dry bed 3-5 m deep winding down its length from edge to edge, room for a hull on its floor; 2-3 side branches from
/// heads on the plain deepening to its floor (the men's covered ways); ramps for the hulls near the start, at the
/// middle and before the camp; a track on the plain from the start to the exit, dipping through the branches on its
/// side; the raiders' camp on the bed's bank at the far end, its mouths watched from nests ([`dress`]).
fn plan_wadi(c: &ModCfg, dc: &DesertCfg, seed: u64, look: usize) -> Layout {
    let t = c.tile_m;
    let mut rng = LandRng::new((seed as u32) ^ 0x0add_1e55);
    let mut r = move || rng.next_f64() as f32;
    let pick_in = |a: [usize; 2], v: f32| a[0] + ((a[1] - a[0] + 1) as f32 * v).floor().min((a[1] - a[0]) as f32) as usize;
    let g = pick_in(c.long_tiles, r()).max(9);
    let wide = pick_in(c.long_wide, r()).min(g - 2);
    let n = g * t;
    let (nf, tf) = (n as f32, t as f32);
    let s = seed as i32;
    let cx = nf / 2.0;
    let half = wide as f32 * tf / 2.0;
    // the valley's sides, wandering (nature curved)
    let side = |z: usize, k: i32, sign: f32| {
        let wander = (fbm(f64::from(z as u32) / 60.0, 2.1, s ^ k, 3) as f32 - 0.5) * 2.0 * dc.valley_wander_m;
        cx + sign * (half - dc.valley_wander_m) + wander
    };
    let left: Vec<f32> = (0..n).map(|z| side(z, 0x1ef7, -1.0)).collect();
    let right: Vec<f32> = (0..n).map(|z| side(z, 0x5167, 1.0)).collect();
    let (lm, rm) = (left.iter().fold(f32::MIN, |a, &b| a.max(b)), right.iter().fold(f32::MAX, |a, &b| a.min(b)));
    // the bed: down the valley, off its middle toward one side, wandering, from edge to edge
    let flip = r() < 0.5;
    let sign = if flip { 1.0 } else { -1.0 };
    let bx = cx + sign * half * (0.12 + 0.14 * r());
    let wadi_half = lerp(dc.wadi_wide_half_m, r());
    let wadi_depth = lerp(dc.wadi_deep_m, r());
    let scarp_h = lerp(dc.scarp_h_m, r());
    // (every cut's banks kept off the escarpments' benches: where a bank's 1:1 met them, it carved a stair the men
    // climbed onto the top, seed 2)
    let scarp_run = scarp_h / dc.mesa_grade;
    let keep = wadi_half + (wadi_depth + 6.0) / dc.wadi_bank_grade + scarp_run + 8.0;
    let corners: Vec<Vec2> = (0..=10)
        .map(|j| {
            let z = -4.0 + (nf + 8.0) * j as f32 / 10.0;
            let wob = (fbm(f64::from(z) / 64.0, 4.7, s ^ 0x3ad2, 3) as f32 - 0.5) * 2.0 * dc.wadi_wander_m;
            Vec2::new((bx + wob).clamp(lm + keep, rm - keep), z)
        })
        .collect();
    let wadi = modular::resample(&modular::chaikin(&corners, 3), 1.0);
    let wadi_x = |z: f32| wadi.iter().min_by(|a, b| (a.y - z).abs().total_cmp(&(b.y - z).abs())).map_or(bx, |p| p.x);
    // the track on the bed's wider side (the other side of the valley's middle from the bed)
    let track_x = |z: f32| {
        let (l, rr) = (left[(z.max(0.0) as usize).min(n - 1)], right[(z.max(0.0) as usize).min(n - 1)]);
        let w = wadi_x(z);
        if flip { (l + w) / 2.0 } else { (w + rr) / 2.0 }
    };
    let start = Vec2::new(track_x(tf / 2.0), tf / 2.0);
    let exit = Vec2::new(track_x(nf - tf / 2.0), nf - tf / 2.0);
    // the camp on the bed's bank on the track's side, in the last row but one
    let cz = (g - 2) as f32 * tf + tf / 2.0;
    let off = wadi_half + wadi_depth / dc.wadi_bank_grade + 14.0;
    let camp = Vec2::new(wadi_x(cz) - sign * off, cz);
    // the hulls' ramps: near the start, at the middle, before the camp
    let ramps: Vec<Vec2> = [nf * 0.08, nf * (0.45 + 0.1 * r()), cz - 34.0].iter().map(|&z| Vec2::new(wadi_x(z), z)).collect();
    // the branches: heads on the plain by the valley's sides, the two sides in turn, winding down to the bed
    let k = (dc.branches[0] + ((r() * (dc.branches[1] - dc.branches[0] + 1) as f32) as u32).min(dc.branches[1] - dc.branches[0])) as usize;
    let mut branches = Vec::with_capacity(k);
    for j in 0..k {
        let zh = nf * (0.18 + 0.62 * (j as f32 + 0.2 + 0.6 * r()) / k as f32);
        let west = (j % 2 == 0) != flip;
        let zi = (zh as usize).min(n - 1);
        let bh = lerp(dc.branch_half_m, r());
        let inset = bh + (wadi_depth + 2.0) / dc.wadi_bank_grade + scarp_run + 8.0 + 10.0 * r();
        let hx = if west { left[zi] + inset } else { right[zi] - inset };
        let zm = (zh + 40.0 + 40.0 * r()).min(nf - 30.0);
        let mouth = Vec2::new(wadi_x(zm), zm);
        let head = Vec2::new(hx, zh);
        let mid = (head + mouth) / 2.0 + Vec2::new(0.0, (r() - 0.5) * 16.0) + (mouth - head).perp().normalize_or_zero() * (r() - 0.5) * 22.0;
        let line = modular::resample(&modular::chaikin(&[head, mid, mouth], 3), 1.0);
        branches.push(Branch { line, half: bh, head: dc.branch_head_m });
    }
    // the track: from the start down the plain to the exit, wandering a little
    let mut tc = vec![start];
    for j in 1..8 {
        let z = nf * j as f32 / 8.0 + (r() - 0.5) * 12.0;
        tc.push(Vec2::new(track_x(z) + (r() - 0.5) * 14.0, z));
    }
    tc.push(exit);
    let pts = modular::resample(&modular::chaikin(&tc, 3), 2.0);
    // the plain's few low dunes (soft sand): a line of them, broken into hummocks
    let mut crest = Vec::new();
    let mut height = Vec::new();
    if r() < 0.6 {
        let zm = nf * (0.3 + 0.4 * r());
        let h = lerp(dc.hummock_h_m, r());
        crest.push((0..n).map(|x| zm + (fbm(x as f64 / 84.0, 9.3, s ^ 0x7e59, 3) as f32 - 0.5) * 2.0 * dc.crest_wander_m).collect::<Vec<f32>>());
        // (inside the valley: on the escarpments' tops it ran on as a band of scrub)
        let inside = |x: usize| (x as f32) > lm + 8.0 && (x as f32) < rm - 8.0;
        height.push((0..n).map(|x| if inside(x) { h * (0.6 + (fbm(f64::from(x as u32) / 30.0, 4.4, s ^ 0x4e1b, 2) as f32 - 0.5) * dc.ridge_roll * 1.4).clamp(0.0, 1.2) } else { 0.0 }).collect::<Vec<f32>>());
    }
    // the lots: open, the camp an outpost, a battle's wrecks in a middle row on the plain off the bed
    let tile_of = |p: Vec2| ((p.x.max(0.0) as usize) / t).min(g - 1) + g * ((p.y.max(0.0) as usize) / t).min(g - 1);
    let mid = |i: usize| Vec2::new((i % g) as f32 * tf + tf / 2.0, (i / g) as f32 * tf + tf / 2.0);
    let mut road_tile = vec![false; g * g];
    for p in &pts {
        road_tile[tile_of(*p)] = true;
    }
    let c0 = (g - wide) / 2;
    let mut lot = vec![Lot::Open; g * g];
    lot[tile_of(camp)] = Lot::Outpost;
    lot[tile_of(start)] = Lot::Start;
    lot[tile_of(exit)] = Lot::Exit;
    let wadi_d = |q: Vec2| wadi.iter().map(|w| w.distance(q)).fold(f32::INFINITY, f32::min);
    let mut cands: Vec<usize> = (g / 2 - 1..=g / 2 + 1)
        .flat_map(|row| (c0 + 1..c0 + wide - 1).map(move |col| col + g * row))
        .filter(|&i| lot[i] == Lot::Open && !road_tile[i] && wadi_d(mid(i)) > 30.0)
        .collect();
    let mut wreck = None;
    if !cands.is_empty() {
        let pick = cands.swap_remove(((r() * cands.len() as f32) as usize).min(cands.len() - 1));
        lot[pick] = Lot::Wreck;
        wreck = Some(mid(pick));
    }
    let mut lay = Layout::bare(g, t, look, lot, road_tile, vec![Way::bare(pts, roads::TRACK)], start, exit, Some(camp));
    lay.c0 = c0;
    lay.c1 = c0 + wide;
    lay.wreck = wreck;
    let valley = Valley { left, right, h: scarp_h };
    lay.sand = Some(Sand { crest, height, wadi, wadi_half, wadi_depth, ramps, camp, start, exit, mesas: Vec::new(), branches, valley: Some(valley), oasis: None });
    lay
}

/// «Piana e mese»: an open plain of gravel with 3-5 mesas standing on it (islands of cover, the snipers' and the
/// anti-tank guns' posts, a gully up each for the men), a few low dunes of soft sand, a track winding between the
/// mesas from the start to the exit, the raiders' camp at the far end by the last mesa.
fn plan_mesas(c: &ModCfg, dc: &DesertCfg, seed: u64, look: usize) -> Layout {
    let g = c.tiles.max(7);
    let t = c.tile_m;
    let n = g * t;
    let (nf, tf) = (n as f32, t as f32);
    let mut rng = LandRng::new((seed as u32) ^ 0x3e5a_77a1);
    let mut r = move || rng.next_f64() as f32;
    let s = seed as i32;
    let start = Vec2::new((((nf * (0.25 + 0.5 * r())) / tf) as usize) as f32 * tf + tf / 2.0, tf / 2.0);
    let exit = Vec2::new((((nf * (0.25 + 0.5 * r())) / tf) as usize) as f32 * tf + tf / 2.0, nf - tf / 2.0);
    // the mesas: placed by trial, clear of the start, the exit and one another by the gap
    let want = dc.mesas[0] + ((r() * (dc.mesas[1] - dc.mesas[0] + 1) as f32) as u32).min(dc.mesas[1] - dc.mesas[0]);
    let mut mesas: Vec<Mesa> = Vec::new();
    for _ in 0..400 {
        if mesas.len() as u32 >= want {
            break;
        }
        let rad = lerp(dc.mesa_r_m, r());
        let h = lerp(dc.mesa_h_m, r());
        let lobes = [(dc.mesa_lobes * (0.5 + r()), r() * 6.28), (dc.mesa_lobes * (0.3 + 0.7 * r()), r() * 6.28), (dc.mesa_lobes * 0.6 * r(), r() * 6.28)];
        let at = Vec2::new(nf * (0.12 + 0.76 * r()), nf * (0.22 + 0.62 * r()));
        let m = Mesa { at, r: rad, h, lobes, gully: (at, at) };
        let out = m.reach() + h / dc.mesa_grade;
        if at.x - out < 6.0 || at.x + out > nf - 6.0 || at.distance(start) < out + 40.0 || at.distance(exit) < out + 36.0 {
            continue;
        }
        if mesas.iter().any(|o| o.at.distance(at) < out + o.reach() + o.h / dc.mesa_grade + dc.mesa_gap_m) {
            continue;
        }
        mesas.push(m);
    }
    // each mesa's gully: on a side toward the start, from 3 m past the wall's foot up into the top at its grade
    for m in &mut mesas {
        let toward = (start - m.at).normalize_or(Vec2::NEG_Y);
        // (along an axis: a diagonal slot broke on the 1 m cells into single cells a man could not chain, seed 2)
        let a = toward.y.atan2(toward.x) + (r() - 0.5) * 1.7;
        let a = (a / std::f32::consts::FRAC_PI_2).round() * std::f32::consts::FRAC_PI_2;
        let dir = Vec2::new(a.cos().round(), a.sin().round());
        let foot = m.rim(m.at + dir * m.r) + m.h / dc.mesa_grade;
        let f = m.at + dir * (foot + 3.0);
        let len = 3.0 + (m.h + 1.0) / dc.gully_grade;
        m.gully = (f, f - dir * len);
    }
    // the camp: at the far end on the plain, by the mesa nearest it, off the mesas
    let clear = |q: Vec2, pad: f32| mesas.iter().all(|m| q.distance(m.at) > m.reach() + m.h / dc.mesa_grade + pad);
    let mid = |i: usize| Vec2::new((i % g) as f32 * tf + tf / 2.0, (i / g) as f32 * tf + tf / 2.0);
    let far: Vec<usize> = (g - 3..g - 1).flat_map(|row| (1..g - 1).map(move |col| col + g * row)).filter(|&i| clear(mid(i), 14.0) && mid(i).distance(exit) > 40.0).collect();
    let last = mesas.iter().max_by(|a, b| a.at.y.total_cmp(&b.at.y)).map_or(Vec2::new(nf / 2.0, nf * 0.7), |m| m.at);
    let camp = far.iter().copied().min_by(|&a, &b| mid(a).distance(last).total_cmp(&mid(b).distance(last))).map_or(Vec2::new(nf / 2.0, nf - 1.5 * tf), mid);
    // the track: the cheapest way on a 4 m grid from the start to the exit round the mesas, smoothed
    let cell = 4.0f32;
    let m4 = (nf / cell) as usize;
    let blocked: Vec<bool> = (0..m4 * m4).map(|i| !clear(Vec2::new((i % m4) as f32 + 0.5, (i / m4) as f32 + 0.5) * cell, 9.0)).collect();
    let to = |p: Vec2| ((p.x / cell) as usize).min(m4 - 1) + m4 * ((p.y / cell) as usize).min(m4 - 1);
    let (a, b) = (to(start), to(exit));
    let mut cost = vec![f32::INFINITY; m4 * m4];
    let mut prev = vec![usize::MAX; m4 * m4];
    let mut heap = std::collections::BinaryHeap::new();
    cost[a] = 0.0;
    heap.push((std::cmp::Reverse(0u32), a));
    while let Some((std::cmp::Reverse(cq), i)) = heap.pop() {
        let c0 = cq as f32 / 100.0;
        if c0 > cost[i] || i == b {
            if i == b {
                break;
            }
            continue;
        }
        let (x, z) = ((i % m4) as i32, (i / m4) as i32);
        for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)] {
            let (nx, nz) = (x + dx, z + dz);
            if nx < 0 || nz < 0 || nx >= m4 as i32 || nz >= m4 as i32 {
                continue;
            }
            let j = nx as usize + m4 * nz as usize;
            if blocked[j] && j != b {
                continue;
            }
            // a little wander (no straight edge in nature), a little more against going sideways
            let wob = 0.3 * fbm(f64::from(nx) / 5.0, f64::from(nz) / 5.0, s ^ 0x7a2c, 2) as f32;
            let nc = c0 + if dx != 0 && dz != 0 { 1.414 } else { 1.0 } * (1.0 + wob + if dz == 0 { 0.2 } else { 0.0 });
            if nc < cost[j] {
                cost[j] = nc;
                prev[j] = i;
                heap.push((std::cmp::Reverse((nc * 100.0) as u32), j));
            }
        }
    }
    let mut path = vec![exit];
    let mut i = b;
    while prev[i] != usize::MAX {
        i = prev[i];
        if i != a {
            path.push(Vec2::new((i % m4) as f32 + 0.5, (i / m4) as f32 + 0.5) * cell);
        }
    }
    path.push(start);
    path.reverse();
    let corners: Vec<Vec2> = path.iter().step_by(4).copied().chain(std::iter::once(exit)).collect();
    let pts = modular::resample(&modular::chaikin(&corners, 3), 2.0);
    // the plain's low dunes: a line or two of them, broken into hummocks
    let k = (dc.hummocks[0] + ((r() * (dc.hummocks[1] - dc.hummocks[0] + 1) as f32) as u32).min(dc.hummocks[1] - dc.hummocks[0])) as usize;
    let mut crest = Vec::with_capacity(k);
    let mut height = Vec::with_capacity(k);
    for j in 0..k {
        let zm = nf * (0.3 + 0.45 * r());
        let h = lerp(dc.hummock_h_m, r());
        let jf = f64::from(j as u32) + 11.0;
        crest.push((0..n).map(|x| zm + (fbm(x as f64 / 84.0, jf * 3.1, s ^ 0x7e58, 3) as f32 - 0.5) * 2.0 * dc.crest_wander_m).collect::<Vec<f32>>());
        height.push(
            (0..n)
                .map(|x| {
                    let roll = (0.6 + (fbm(f64::from(x as u32) / 30.0, jf * 5.7, s ^ 0x4e1a, 2) as f32 - 0.5) * dc.ridge_roll * 1.4).clamp(0.0, 1.2);
                    h * roll
                })
                .collect::<Vec<f32>>(),
        );
    }
    // the lots: open, the camp an outpost, a battle's wrecks in a middle row off the mesas
    let tile_of = |p: Vec2| ((p.x.max(0.0) as usize) / t).min(g - 1) + g * ((p.y.max(0.0) as usize) / t).min(g - 1);
    let mut road_tile = vec![false; g * g];
    for p in &pts {
        road_tile[tile_of(*p)] = true;
    }
    let mut lot = vec![Lot::Open; g * g];
    lot[tile_of(camp)] = Lot::Outpost;
    lot[tile_of(start)] = Lot::Start;
    lot[tile_of(exit)] = Lot::Exit;
    let mut cands: Vec<usize> = (g / 2 - 1..=g / 2 + 1).flat_map(|row| (1..g - 1).map(move |col| col + g * row)).filter(|&i| lot[i] == Lot::Open && !road_tile[i] && clear(mid(i), 16.0)).collect();
    let mut wreck = None;
    if !cands.is_empty() {
        let pick = cands.swap_remove(((r() * cands.len() as f32) as usize).min(cands.len() - 1));
        lot[pick] = Lot::Wreck;
        wreck = Some(mid(pick));
    }
    let mut lay = Layout::bare(g, t, look, lot, road_tile, vec![Way::bare(pts, roads::TRACK)], start, exit, Some(camp));
    lay.wreck = wreck;
    lay.sand = Some(Sand { crest, height, wadi: Vec::new(), wadi_half: 0.0, wadi_depth: 2.5, ramps: Vec::new(), camp, start, exit, mesas, branches: Vec::new(), valley: None, oasis: None });
    lay
}

/// «Oasi»: a village of mud brick round its square on four tiles in the middle band, its palm grove round it (a lobed
/// outline: nature curved) crossed by straight irrigation ditches (men dug them) with a spring's pool in it; the track
/// from the start through the square to the exit; the raiders' camp on the village's far flank and, before it toward
/// the open, a marked minefield (D5); low dunes on the plain far off, a battle's wrecks on it.
fn plan_oasis(c: &ModCfg, dc: &DesertCfg, seed: u64, look: usize) -> Layout {
    use std::f32::consts::{FRAC_PI_2, FRAC_PI_4, PI};
    let g = c.tiles.max(7);
    let t = c.tile_m;
    let n = g * t;
    let (nf, tf) = (n as f32, t as f32);
    let mut rng = LandRng::new((seed as u32) ^ 0x0a51_5a11);
    let mut r = move || rng.next_f64() as f32;
    let s = seed as i32;
    // the village: four tiles round a shared corner, its square there; the camp's tile diagonal past it, a side of it
    let c0 = 2 + ((r() * (g - 5) as f32) as usize).min(g - 6);
    let r0 = (g / 2 - 1 + usize::from(r() < 0.5)).min(g - 5);
    let at = Vec2::new((c0 + 1) as f32 * tf, (r0 + 1) as f32 * tf);
    let side = if r() < 0.5 { 1.0f32 } else { -1.0 };
    let camp_col = if side > 0.0 { c0 + 2 } else { c0 - 1 };
    let mid = |i: usize| Vec2::new((i % g) as f32 * tf + tf / 2.0, (i / g) as f32 * tf + tf / 2.0);
    let camp = mid(camp_col + g * (r0 + 2));
    let start = Vec2::new((c0 + usize::from(r() < 0.5)) as f32 * tf + tf / 2.0, tf / 2.0);
    let exit = Vec2::new((c0 + usize::from(r() < 0.5)) as f32 * tf + tf / 2.0, nf - tf / 2.0);
    // the track: from the start up to the village's south alley, through its square along the alleys, on to the exit
    let corners = vec![start, Vec2::new(start.x, start.y + 12.0), Vec2::new(at.x, at.y - 52.0), Vec2::new(at.x, at.y + 52.0), Vec2::new(exit.x, exit.y - 12.0), exit];
    let pts = modular::resample(&modular::chaikin(&corners, 2), 2.0);
    // the grove: its outline round the village
    let grove_r = lerp(dc.grove_r_m, r());
    let lobes = [(dc.grove_lobes * (0.5 + r()), r() * 6.28), (dc.grove_lobes * (0.3 + 0.7 * r()), r() * 6.28), (dc.grove_lobes * 0.6 * r(), r() * 6.28)];
    // the ditches and the pool on the axes and diagonals off the track's (north and south) and off the camp's side
    let camp_a = (camp - at).y.atan2((camp - at).x);
    let mut dirs: Vec<f32> = [0.0, PI, FRAC_PI_4, 3.0 * FRAC_PI_4, -FRAC_PI_4, -3.0 * FRAC_PI_4]
        .into_iter()
        .filter(|&a| (a - FRAC_PI_2).abs() > 0.5 && (a + FRAC_PI_2).abs() > 0.5 && ang_gap(a, camp_a) > 0.5)
        .collect();
    for k in (1..dirs.len()).rev() {
        let j = ((r() * (k + 1) as f32) as usize).min(k);
        dirs.swap(k, j);
    }
    let want = (dc.canals[0] + ((r() * (dc.canals[1] - dc.canals[0] + 1) as f32) as u32).min(dc.canals[1] - dc.canals[0])) as usize;
    let pool_a = dirs.pop().unwrap_or(-FRAC_PI_4);
    let pool = at + Vec2::new(pool_a.cos(), pool_a.sin()) * (dc.oasis_core_m + dc.pool_r_m + 4.0);
    let probe = Oasis { at, grove_r, lobes, canals: Vec::new(), pool, field: MineField { at, half: Vec2::ZERO, mines: Vec::new() } };
    let canals: Vec<(Vec2, Vec2)> = dirs
        .iter()
        .take(want)
        .map(|&a| {
            let u = Vec2::new(a.cos(), a.sin());
            (at + u * (dc.oasis_core_m + 1.0), at + u * (probe.rim(at + u * grove_r) + 4.0))
        })
        .collect();
    // the minefield: on the camp's open flank, a little toward the start, its long side along z
    let half = Vec2::new(dc.minefield_m[1] / 2.0, dc.minefield_m[0] / 2.0);
    let fx = (camp.x + side * dc.minefield_off_m).clamp(half.x + 8.0, nf - half.x - 8.0);
    let fat = Vec2::new(fx, camp.y - 10.0);
    let mut mines: Vec<MineMark> = Vec::new();
    let total = dc.mines_at + dc.mines_ap;
    for k in 0..400 {
        if mines.len() as u32 >= total {
            break;
        }
        let q = fat + Vec2::new((r() * 2.0 - 1.0) * (half.x - 1.0), (r() * 2.0 - 1.0) * (half.y - 1.0));
        if mines.iter().all(|m| m.at.distance(q) > 2.6) && k < 399 {
            mines.push(MineMark { at: q, anti_tank: (mines.len() as u32) < dc.mines_at });
        }
    }
    let field = MineField { at: fat, half, mines };
    // the plain's low dunes, far off the oasis (flattened round it in [`dune_at`])
    let k = (dc.hummocks[0] + ((r() * (dc.hummocks[1] - dc.hummocks[0] + 1) as f32) as u32).min(dc.hummocks[1] - dc.hummocks[0])) as usize;
    let mut crest = Vec::with_capacity(k);
    let mut height = Vec::with_capacity(k);
    for j in 0..k {
        let zm = if j % 2 == 0 { nf * (0.14 + 0.08 * r()) } else { nf * (0.8 + 0.08 * r()) };
        let h = lerp(dc.hummock_h_m, r());
        let jf = f64::from(j as u32) + 23.0;
        crest.push((0..n).map(|x| zm + (fbm(x as f64 / 84.0, jf * 3.1, s ^ 0x7e59, 3) as f32 - 0.5) * 2.0 * dc.crest_wander_m).collect::<Vec<f32>>());
        height.push(
            (0..n)
                .map(|x| {
                    let roll = (0.6 + (fbm(f64::from(x as u32) / 30.0, jf * 5.7, s ^ 0x4e1b, 2) as f32 - 0.5) * dc.ridge_roll * 1.4).clamp(0.0, 1.2);
                    h * roll
                })
                .collect::<Vec<f32>>(),
        );
    }
    // the lots: the village's four tiles, the camp an outpost, a battle's wrecks on the open plain off the oasis
    let tile_of = |p: Vec2| ((p.x.max(0.0) as usize) / t).min(g - 1) + g * ((p.y.max(0.0) as usize) / t).min(g - 1);
    let mut road_tile = vec![false; g * g];
    for p in &pts {
        road_tile[tile_of(*p)] = true;
    }
    let mut lot = vec![Lot::Open; g * g];
    for (dc_, dr) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
        lot[c0 + dc_ + g * (r0 + dr)] = Lot::Borgo;
    }
    lot[tile_of(camp)] = Lot::Outpost;
    lot[tile_of(start)] = Lot::Start;
    lot[tile_of(exit)] = Lot::Exit;
    let mut cands: Vec<usize> = (1..g - 1)
        .flat_map(|row| (1..g - 1).map(move |col| col + g * row))
        .filter(|&i| lot[i] == Lot::Open && !road_tile[i] && mid(i).distance(at) > grove_r + 40.0 && !field.holds(mid(i), 20.0))
        .collect();
    let mut wreck = None;
    if !cands.is_empty() {
        let pick = cands.swap_remove(((r() * cands.len() as f32) as usize).min(cands.len() - 1));
        lot[pick] = Lot::Wreck;
        wreck = Some(mid(pick));
    }
    let mut lay = Layout::bare(g, t, look, lot, road_tile, vec![Way::bare(pts, roads::TRACK)], start, exit, Some(camp));
    lay.wreck = wreck;
    lay.borgo = Some(at);
    let oasis = Oasis { at, grove_r, lobes, canals, pool, field };
    lay.sand = Some(Sand { crest, height, wadi: Vec::new(), wadi_half: 0.0, wadi_depth: 2.5, ramps: Vec::new(), camp, start, exit, mesas: Vec::new(), branches: Vec::new(), valley: None, oasis: Some(oasis) });
    lay
}

/// The angle between two bearings, radians (0..π).
fn ang_gap(a: f32, b: f32) -> f32 {
    let d = (a - b).rem_euclid(std::f32::consts::TAU);
    d.min(std::f32::consts::TAU - d)
}

/// A cell's hash in 0..1 (the reeds round the pool).
fn kit_hash(x: usize, z: usize) -> f64 {
    super::noise::hash2(x as i32, z as i32, 0x0a5f)
}
