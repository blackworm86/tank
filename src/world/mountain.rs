//! The mountain's stages (design/montagna.md; M0-M3 approved by the director on 2026-12-12): a grammar of its own, not
//! a look over the countryside's plan. The first impianto is «Altura fortificata» (M1):
//!
//! - a valley on the start's side, a plateau 20-26 m over it on the exit's side;
//! - between them an escarpment whose face is of three kinds along its length (M2's edges):
//!   - the **cliff**: rock benches 3.5 m tall with a ledge between each; no hull and no man goes up it, the climbers
//!     (snipers, scouts) bench by bench;
//!   - the road's **hillside**: a slope past what a hull climbs (S1), crossed by the road in switchbacks cut into it;
//!   - the **shoulder**: a scree slope at the stage's far side, open, that men climb slowly (S1) and hulls do not;
//! - a **spur** standing out of the cliff over the valley, the raiders' fort on its tip;
//! - a **gully** winding up the spur's flank, too narrow for a hull, in steps a man climbs, its walls his cover (S3);
//!   it comes out about 25 m from the fort.
//!
//! So the three ways up of M3: the road (the hulls; long, under the fort's eyes), the gully (men, covered), the
//! shoulder (men, long and open). The plan is a [`Layout`] like the countryside's, so the rest of the stage's building
//! (lots, sites, trees, the gates) is the same; [`ground`] lays the escarpment instead of the terraces.

use bevy::math::Vec2;
use serde::{Deserialize, Serialize};

use super::{
    kit,
    modular::{self, Layout, Lot, ModCfg, Way},
    noise::{LandRng, fbm},
    plot::{BuildCfg, Plot},
    roads,
};

/// config/modules.toml `[mountain]`: the mountain's escarpment, spur, gully and switchbacks.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct MountCfg {
    /// The plateau's height over the valley's floor, metres.
    pub plateau_h_m: [f32; 2],
    /// The rim's mean line, a share of the stage's depth from the start's edge.
    pub rim_at: [f32; 2],
    /// How far the rim wanders off its mean line, metres (nature curved).
    pub rim_wander_m: f32,
    /// How far the spur stands out of the rim, metres ...
    pub spur_out_m: [f32; 2],
    /// ... and half its width.
    pub spur_half_m: [f32; 2],
    /// The cliff's mean grade, its benches and ledges together (metres up a metre across).
    pub cliff_grade: f32,
    /// The road's hillside's grade (past the hull's 72 %: S1).
    pub slope_grade: f32,
    /// The shoulder's grade: past the hull's, a man's steps (under 1 m a metre).
    pub shoulder_grade: f32,
    /// The cliff's benches, metres tall (past a man's 1 m step and a hull's 1.5 m).
    pub bench_m: f32,
    /// The shoulder's width at the stage's far side, metres.
    pub shoulder_w_m: f32,
    /// The switchbacks' grade along the road (the secondary road's 10 % at most).
    pub road_grade: f32,
    /// A switchback's leg at most this long, metres (more legs when the plateau is higher).
    pub leg_max_m: f32,
    /// The legs' spacing up the slope, metres (twice the hairpins' radius).
    pub leg_gap_m: f32,
    /// The gully's floor's width (under a hull's) ...
    pub gully_w_m: f32,
    /// ... its steps (two of them under a man's 1 m) ...
    pub gully_step_m: f32,
    /// ... and its walls over its floor where the slope does not make them, metres (past a hull's step).
    pub gully_wall_m: f32,
    /// How much the valley and the plateau roll, metres.
    pub valley_roll_m: f32,
    /// See `valley_roll_m`.
    pub plateau_roll_m: f32,
    /// Boulders (heavy cover): in the valley, at the cliff's foot, on the shoulder.
    pub boulders: [u32; 3],
    /// M1: the impianti's weights, «Altura fortificata» and «Salita al passo» ...
    pub layouts: [f64; 2],
    /// ... or the one every seed takes ([`ALTURA`], [`PASS`]; for the tests and `--impianto`).
    #[serde(default)]
    pub force_layout: Option<usize>,
    /// «Salita al passo»: the saddle's height over the valley's mouth ...
    pub pass_h_m: [f32; 2],
    /// ... the valley's floor's rise to the head wall's foot ...
    pub floor_rise_m: f32,
    /// ... the head wall's rim, a share of the stage's length from the start ...
    pub head_at: [f32; 2],
    /// ... the massifs on either side over the saddle ...
    pub massif_m: [f32; 2],
    /// ... and how far the valley's sides wander, metres.
    pub side_wander_m: f32,
}

/// The escarpment the plan lays, for [`ground`] and [`dress`].
#[derive(Clone, Debug)]
pub struct Mount {
    /// The plateau's height over the valley's floor, metres.
    pub h: f32,
    /// For each metre's column x: the rim's z (the plateau is north of it, the spur's top included) ...
    pub rim: Vec<f32>,
    /// ... the face's run, metres (how far its foot is from the rim) ...
    pub run: Vec<f32>,
    /// ... and its kind: [`CLIFF`], [`HILLSIDE`] or [`SHOULDER`].
    pub sector: Vec<u8>,
    /// The fort's middle (the raiders' camp), on the spur's top.
    pub fort: Vec2,
    /// The spur's middle x, half width and tip z, metres.
    pub spur: (f32, f32, f32),
    /// The gullies' lines every metre, each from its foot in the valley to its top on the plateau.
    pub gullies: Vec<Vec<Vec2>>,
    /// The switchbacks on the road: the indices of the way's points from the first leg's start to the last's end.
    pub climb: (usize, usize),
    /// How much the valley's floor rises from the start to the face's foot, metres.
    pub floor_rise: f32,
    /// The massifs walling the valley in («Salita al passo»).
    pub walls: Option<Walls>,
}

/// The massifs on either side of a valley: per row z, its sides' x; their tops over the stage's level 0 and their
/// faces' run, metres.
#[derive(Clone, Debug)]
pub struct Walls {
    pub left: Vec<f32>,
    pub right: Vec<f32>,
    pub top: f32,
    pub run: f32,
}

/// The cliff's kind of face.
pub const CLIFF: u8 = 0;
/// The road's hillside.
pub const HILLSIDE: u8 = 1;
/// The shoulder's scree.
pub const SHOULDER: u8 = 2;

fn lerp(a: [f32; 2], v: f32) -> f32 {
    a[0] + (a[1] - a[0]) * v
}

fn smooth(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The plan of a mountain stage from `seed`, under look `look` (its lots' weights), on the stage's values `c`: one of
/// the impianti of M1 by the weights `layouts` (or `force_layout`).
pub fn plan(c: &ModCfg, mc: &MountCfg, seed: u64, look: usize) -> Layout {
    let pick = mc.force_layout.unwrap_or_else(|| {
        let total: f64 = mc.layouts.iter().sum();
        let v = LandRng::new((seed as u32) ^ 0x1a70_7e5d).next_f64() * total;
        usize::from(v >= mc.layouts[0])
    });
    if pick == PASS { plan_pass(c, mc, seed, look) } else { plan_altura(c, mc, seed, look) }
}

/// «Altura fortificata».
pub const ALTURA: usize = 0;
/// «Salita al passo».
pub const PASS: usize = 1;

/// Where a tile's middle stands, for its lot.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Ground {
    Valley,
    Face,
    Plateau,
    Massif,
}

/// The tiles' lots and which tiles a road crosses: the fort's tile its outpost, the faces bare, the plateau firs and
/// pastures (a field of fire round the fort), the massifs' tops firs, the valley by the look's weights.
#[allow(clippy::too_many_arguments)]
fn lots_of(c: &ModCfg, look: usize, seed: u64, g: usize, t: usize, pts: &[Vec2], fort: Vec2, start: Vec2, exit: Vec2, at: &dyn Fn(Vec2) -> Ground) -> (Vec<Lot>, Vec<bool>) {
    let tf = t as f32;
    let tile_of = |p: Vec2| ((p.x.max(0.0) as usize) / t).min(g - 1) + g * ((p.y.max(0.0) as usize) / t).min(g - 1);
    let mut road_tile = vec![false; g * g];
    for p in pts {
        road_tile[tile_of(*p)] = true;
    }
    let w = c.looks.get(look).and_then(|l| l.lots.clone()).unwrap_or_else(|| c.lots.clone());
    let mut lr = LandRng::new((seed as u32) ^ 0x3a0b_1075);
    let mut lot = vec![Lot::Open; g * g];
    for row in 0..g {
        for col in 0..g {
            let i = col + g * row;
            let m = Vec2::new(col as f32 * tf + tf / 2.0, row as f32 * tf + tf / 2.0);
            let v = lr.next_f64();
            let near = [m, m + Vec2::new(0.0, 10.0), m - Vec2::new(0.0, 10.0), m + Vec2::new(10.0, 0.0), m - Vec2::new(10.0, 0.0)];
            lot[i] = if i == tile_of(fort) {
                Lot::Outpost
            } else if near.iter().any(|&p| at(p) == Ground::Face) {
                Lot::Open
            } else if at(m) == Ground::Massif {
                if v < 0.55 { Lot::Wood } else { Lot::Open }
            } else if at(m) == Ground::Plateau {
                if m.distance(fort) < 48.0 || road_tile[i] || v >= 0.45 { Lot::Meadow } else { Lot::Wood }
            } else if road_tile[i] {
                Lot::Meadow
            } else {
                let total = w.ruins + w.farm + w.wood + w.field + w.meadow;
                let mut x = v * total;
                let mut pick = Lot::Meadow;
                for (k, l) in [(w.ruins, Lot::Ruins), (w.farm, Lot::Farm), (w.wood, Lot::Wood), (w.field, Lot::Field), (w.meadow, Lot::Meadow)] {
                    if x < k {
                        pick = l;
                        break;
                    }
                    x -= k;
                }
                pick
            };
        }
    }
    lot[tile_of(start)] = Lot::Start;
    lot[tile_of(exit)] = Lot::Exit;
    (lot, road_tile)
}

/// The switchbacks from `xa` to `xb` and back, `legs` of them, `gap` metres apart up the slope, the last at `z_top`,
/// joined by hairpins out past their ends; `east`: the first leg runs toward `xb`.
fn switchbacks(xa: f32, xb: f32, z_top: f32, legs: usize, gap: f32) -> Vec<Vec2> {
    let mut climb: Vec<Vec2> = Vec::new();
    for k in 0..legs {
        let z = z_top - (legs - 1 - k) as f32 * gap;
        let east = k % 2 == 0;
        let (from, to) = if east { (xa, xb) } else { (xb, xa) };
        climb.push(Vec2::new(from, z));
        climb.push(Vec2::new(to, z));
        if k + 1 < legs {
            let rr = gap / 2.0;
            let out = if east { 1.0 } else { -1.0 };
            for s in 1..12 {
                let a = std::f32::consts::PI * s as f32 / 12.0;
                climb.push(Vec2::new(to + out * rr * a.sin(), z + rr * (1.0 - a.cos())));
            }
        }
    }
    climb
}

/// The face's run per column from its kinds, blended over 12 m where the kinds meet.
fn runs(sector: &[u8], cliff_run: f32, climb_h: f32, mc: &MountCfg) -> Vec<f32> {
    let n = sector.len();
    let raw: Vec<f32> = sector
        .iter()
        .map(|&s| match s {
            CLIFF => cliff_run,
            HILLSIDE => climb_h / mc.slope_grade,
            _ => climb_h / mc.shoulder_grade,
        })
        .collect();
    (0..n)
        .map(|x| {
            let (a, b) = (x.saturating_sub(6), (x + 6).min(n - 1));
            raw[a..=b].iter().sum::<f32>() / (b - a + 1) as f32
        })
        .collect()
}

/// «Salita al passo» (M1): an elongated stage, a valley between massifs rising from the start to the foot of its head
/// wall, the head wall climbed by the road in switchbacks across its middle (the hulls' one way) and by two gullies
/// near its sides (the men's, covered), the saddle on top held by the raiders' fort over the switchbacks, the exit
/// beyond it. The massifs stand over the saddle; their faces are rock benches nobody climbs but the climbers.
pub fn plan_pass(c: &ModCfg, mc: &MountCfg, seed: u64, look: usize) -> Layout {
    let t = c.tile_m;
    let mut rng = LandRng::new((seed as u32) ^ 0x9a55_0b1e);
    let mut r = move || rng.next_f64() as f32;
    let pick_in = |a: [usize; 2], v: f32| a[0] + ((a[1] - a[0] + 1) as f32 * v).floor().min((a[1] - a[0]) as f32) as usize;
    let g = pick_in(c.long_tiles, r()).max(9);
    let wide = pick_in(c.long_wide, r()).min(g - 2);
    let n = g * t;
    let (nf, tf) = (n as f32, t as f32);
    let h = lerp(mc.pass_h_m, r());
    let flip = r() < 0.5;
    let rise = mc.floor_rise_m;
    let massif = lerp(mc.massif_m, r());
    let head = lerp(mc.head_at, r()) * nf;
    let cx = nf / 2.0;
    let half = wide as f32 * tf / 2.0;
    // the valley's sides: wandering, closing in toward the saddle
    let (sl, sr) = ((seed as i32) ^ 0x51de, (seed as i32) ^ 0x51df);
    let side = |z: usize, s: i32, sign: f32| {
        let zf = z as f32 + 0.5;
        let narrow = half * (1.0 - 0.4 * smooth(head - 50.0, head + 40.0, zf));
        let wander = (fbm(f64::from(zf) / 55.0, 1.3, s, 3) as f32 - 0.5) * 2.0 * mc.side_wander_m;
        cx + sign * narrow + wander
    };
    let left: Vec<f32> = (0..n).map(|z| side(z, sl, -1.0)).collect();
    let right: Vec<f32> = (0..n).map(|z| side(z, sr, 1.0)).collect();
    // the head wall: the road's hillside across its middle, rock benches toward the sides
    let climb_h = (h - rise - 1.5).max(1.0);
    let head_half = half * 0.75;
    let leg_max = mc.leg_max_m.min(head_half * 2.0 - 70.0).max(40.0);
    let legs = (climb_h / mc.road_grade / leg_max).ceil().clamp(2.0, 5.0) as usize;
    let leg_len = climb_h / legs as f32 / mc.road_grade;
    let (xa, xb) = (cx - leg_len / 2.0, cx + leg_len / 2.0);
    let sector: Vec<u8> = (0..n).map(|x| if (xa - 12.0..=xb + 12.0).contains(&(x as f32 + 0.5)) { HILLSIDE } else { CLIFF }).collect();
    let cliff_run = climb_h / mc.cliff_grade;
    let run = runs(&sector, cliff_run, climb_h, mc);
    let ws = (seed as i32) ^ 0x3a0c;
    let rim: Vec<f32> = (0..n)
        .map(|x| {
            let xf = x as f32 + 0.5;
            let calm = if sector[x] == HILLSIDE { 0.2 } else { 1.0 };
            head + (fbm(f64::from(xf) / 50.0, 2.9, ws, 3) as f32 - 0.5) * 2.0 * mc.rim_wander_m * calm
        })
        .collect();
    // the switchbacks, their last leg just under the rim
    let z_top = (xa as usize..xb as usize).map(|x| rim[x.min(n - 1)]).sum::<f32>() / (xb - xa).max(1.0) - 4.0;
    let climb = switchbacks(xa, xb, z_top, legs, mc.leg_gap_m);
    let first = climb[0];
    let last = *climb.last().expect("the climb");
    // the fort on the saddle, beside the road over the switchbacks; the exit beyond it
    let fort_x = cx + if last.x > cx { -1.0 } else { 1.0 } * 36.0;
    let fort = Vec2::new((fort_x / tf).floor() * tf + tf / 2.0, ((head + 24.0) / tf).floor() * tf + tf / 2.0);
    let start = Vec2::new((cx / tf).floor() * tf + tf / 2.0, tf / 2.0);
    let exit = Vec2::new((cx / tf).floor() * tf + tf / 2.0, nf - tf / 2.0);
    // two gullies up the head wall between the switchbacks and the massifs, zigzagging
    let gully = |gx: f32, s: f32| {
        let foot = rim[(gx.max(0.0) as usize).min(n - 1)] - cliff_run;
        // (bends of 3 m: at bends of 6 m a wall beside the floor met the floor of the next reach, 1 m higher, seed 4)
        let corners = [
            Vec2::new(gx, foot - 20.0),
            Vec2::new(gx + s * 3.0, foot + cliff_run * 0.25),
            Vec2::new(gx - s * 3.0, foot + cliff_run * 0.6),
            Vec2::new(gx + s * 3.0, foot + cliff_run * 0.95),
            Vec2::new(gx, foot + cliff_run + 14.0),
        ];
        modular::resample(&modular::chaikin(&corners, 2), 1.0)
    };
    // (each halfway between the road's hillside and the massif's foot at the rim: by the massif its top on the massif's
    // face made a gully of steps of 1.5 m, seed 4)
    let hr = (head.max(0.0) as usize).min(n - 1);
    let gullies = vec![gully((left[hr] + 8.0 + xa - 14.0) / 2.0, 1.0), gully((right[hr] - 8.0 + xb + 14.0) / 2.0, -1.0)];
    // the road: up the valley, the switchbacks, past the fort over the saddle to the exit
    let valley = modular::resample(&[start, Vec2::new(start.x, first.y * 0.5), Vec2::new(first.x, first.y - 24.0), first], 2.0);
    let up = modular::resample(&climb, 2.0);
    let top = modular::resample(&[last, Vec2::new(last.x, z_top + 20.0), Vec2::new(exit.x, (z_top + exit.y) * 0.5 + 10.0), exit], 2.0);
    let mut pts: Vec<Vec2> = valley;
    let c0 = pts.len() - 1;
    pts.extend(up.into_iter().skip(1));
    let c1 = pts.len() - 1;
    pts.extend(top.into_iter().skip(1));
    // mirrored: the first leg's way and the fort's side
    let mx = |v: Vec2| if flip { Vec2::new(nf - v.x, v.y) } else { v };
    let pts: Vec<Vec2> = pts.into_iter().map(mx).collect();
    let rev = |v: Vec<f32>| if flip { v.into_iter().rev().collect() } else { v };
    let (rim, run) = (rev(rim), rev(run));
    let sector: Vec<u8> = if flip { sector.into_iter().rev().collect() } else { sector };
    let (left, right) = if flip { (right.iter().map(|x| nf - x).collect(), left.iter().map(|x| nf - x).collect()) } else { (left, right) };
    let (fort, start, exit) = (mx(fort), mx(start), mx(exit));
    let gullies: Vec<Vec<Vec2>> = gullies.into_iter().map(|gl| gl.into_iter().map(mx).collect()).collect();
    let walls = Walls { left, right, top: h + massif, run: (h + massif) / mc.cliff_grade };
    let col_of = |p: Vec2| (p.x.max(0.0) as usize).min(n - 1);
    let row_of = |p: Vec2| (p.y.max(0.0) as usize).min(n - 1);
    let at = |p: Vec2| {
        let (x, z) = (col_of(p), row_of(p));
        let out = (walls.left[z] - p.x).max(p.x - walls.right[z]);
        if out > walls.run + 4.0 {
            Ground::Massif
        } else if out > -4.0 {
            Ground::Face
        } else if p.y >= rim[x] {
            Ground::Plateau
        } else if p.y >= rim[x] - run[x] {
            Ground::Face
        } else {
            Ground::Valley
        }
    };
    let (lot, road_tile) = lots_of(c, look, seed, g, t, &pts, fort, start, exit, &at);
    let mut lay = Layout::bare(g, t, look, lot, road_tile, vec![Way::bare(pts, roads::ROAD)], start, exit, Some(fort));
    lay.mount = Some(Mount { h, floor_rise: rise, rim, run, sector, fort, spur: (fort.x, 30.0, head), gullies, climb: (c0, c1), walls: Some(walls) });
    lay
}

/// «Altura fortificata» (M1): a square stage, the valley at the start's side, the plateau with the spur and its fort.
pub fn plan_altura(c: &ModCfg, mc: &MountCfg, seed: u64, look: usize) -> Layout {
    let g = c.tiles.max(7);
    let t = c.tile_m;
    let n = g * t;
    let (nf, tf) = (n as f32, t as f32);
    let mut rng = LandRng::new((seed as u32) ^ 0x3a0b_7a1e);
    let mut r = move || rng.next_f64() as f32;
    let h = lerp(mc.plateau_h_m, r());
    // the road's side: east, or mirrored west (everything below is laid east, then mirrored)
    let flip = r() < 0.5;
    let legs = (h / mc.road_grade / mc.leg_max_m).ceil().clamp(2.0, 5.0) as usize;
    let leg_len = h / legs as f32 / mc.road_grade;
    let road_b = nf - 12.0;
    let road_a = road_b - leg_len - 10.0;
    let sw = mc.shoulder_w_m;
    let spur_half = lerp(mc.spur_half_m, r());
    let spur_out = lerp(mc.spur_out_m, r());
    let cliff_run = h / mc.cliff_grade;
    // the spur's tile: its middle the fort, its cliffs clear of the hillside, and room for the gully between it and
    // the shoulder
    let (lo, hi) = (sw + spur_half + cliff_run + 22.0, road_a - 6.0 - spur_half - cliff_run - 12.0);
    let cols: Vec<usize> = (0..g).filter(|&k| (lo..=hi).contains(&(k as f32 * tf + tf / 2.0))).collect();
    let fc = if cols.is_empty() {
        (((lo + hi) / 2.0 / tf).max(0.0) as usize).min(g - 1)
    } else {
        cols[((r() * cols.len() as f32) as usize).min(cols.len() - 1)]
    };
    let rim_mean = lerp(mc.rim_at, r()) * nf;
    let fr = (((rim_mean - spur_out + 20.0) / tf).max(0.0) as usize).clamp(2, g - 3);
    let fort = Vec2::new(fc as f32 * tf + tf / 2.0, fr as f32 * tf + tf / 2.0);
    let tip = fort.y - 20.0;
    let rim_base = tip + spur_out;
    let sx = fort.x;
    // the face's kind, column by column, and its run blended over 12 m where the kinds meet
    let sector: Vec<u8> = (0..n)
        .map(|x| {
            let xf = x as f32 + 0.5;
            if xf < sw {
                SHOULDER
            } else if xf >= road_a - 6.0 {
                HILLSIDE
            } else {
                CLIFF
            }
        })
        .collect();
    // (the slopes' runs on what they climb: the valley's floor stands about 3 m over its level 0 at their foot, and
    // a shoulder laid on the plateau's whole height came out at 69 %, under the hull's 72 %, seed 4)
    let climb_h = (h - 3.0).max(1.0);
    let run = runs(&sector, cliff_run, climb_h, mc);
    // the rim: wandering, straighter along the hillside (its switchbacks follow it), the spur a lobe out of it
    let ws = (seed as i32) ^ 0x3a0b;
    let rim: Vec<f32> = (0..n)
        .map(|x| {
            let xf = x as f32 + 0.5;
            let calm = 1.0 - 0.8 * smooth(road_a - 24.0, road_a - 4.0, xf);
            let wander = (fbm(f64::from(xf) / 60.0, 3.7, ws, 3) as f32 - 0.5) * 2.0 * mc.rim_wander_m * calm;
            let u = ((xf - sx) / spur_half).abs();
            let lobe = if u < 1.0 { spur_out * (1.0 - u.powi(4)).sqrt() } else { 0.0 };
            (rim_base + wander - lobe).max(tip)
        })
        .collect();
    // the gully: from the valley beside the spur, winding up its flank on the shoulder's side (away from the road: by
    // the road its walls were cut down by the road's banks, seed 9), to its top on the spur's back about 25 m from the
    // fort
    let gx = |k: f32| sx - spur_half - k;
    let corners = [
        Vec2::new(gx(cliff_run + 10.0), tip - 4.0),
        Vec2::new(gx(cliff_run * 0.8), tip + 8.0),
        Vec2::new(gx(cliff_run * 0.45), tip + 18.0),
        Vec2::new(gx(cliff_run * 0.1), tip + 28.0),
        Vec2::new(sx - spur_half * 0.6, tip + 36.0),
    ];
    let gully = modular::resample(&modular::chaikin(&corners, 2), 1.0);
    // the road: from the start up the valley to the first leg, the switchbacks (legs along the slope, `leg_gap_m`
    // apart, joined by hairpins), over the plateau to the exit
    let (xa, xb) = (road_a + 4.0, road_b - 6.0);
    let z_top = (xa as usize..xb as usize).map(|x| rim[x.min(n - 1)]).sum::<f32>() / (xb - xa).max(1.0) - 4.0;
    let climb = switchbacks(xa, xb, z_top, legs, mc.leg_gap_m);
    let first = climb[0];
    let last = *climb.last().expect("the climb");
    let start = Vec2::new((((road_a - 40.0).max(nf * 0.3)) / tf).floor() * tf + tf / 2.0, tf / 2.0);
    let exit = Vec2::new((((last.x + fort.x) / 2.0) / tf).floor() * tf + tf / 2.0, nf - tf / 2.0);
    let valley = modular::resample(&[start, Vec2::new(start.x, (first.y * 0.45).max(start.y + 12.0)), Vec2::new(first.x - 18.0, first.y - 4.0), first], 2.0);
    let up = modular::resample(&climb, 2.0);
    let top = modular::resample(&[last, Vec2::new(last.x, z_top + 18.0), Vec2::new(exit.x, (z_top + exit.y) * 0.5 + 8.0), exit], 2.0);
    let mut pts: Vec<Vec2> = valley;
    let c0 = pts.len() - 1;
    pts.extend(up.into_iter().skip(1));
    let c1 = pts.len() - 1;
    pts.extend(top.into_iter().skip(1));
    // mirrored west when the road's side is the west
    let mx = |v: Vec2| if flip { Vec2::new(nf - v.x, v.y) } else { v };
    let pts: Vec<Vec2> = pts.into_iter().map(mx).collect();
    let rev = |v: Vec<f32>| if flip { v.into_iter().rev().collect() } else { v };
    let (rim, run) = (rev(rim), rev(run));
    let sector: Vec<u8> = if flip { sector.into_iter().rev().collect() } else { sector };
    let (fort, start, exit) = (mx(fort), mx(start), mx(exit));
    let gully: Vec<Vec2> = gully.into_iter().map(mx).collect();
    let sxm = if flip { nf - sx } else { sx };
    let col_of = |p: Vec2| (p.x.max(0.0) as usize).min(n - 1);
    let at = |p: Vec2| {
        let x = col_of(p);
        if p.y >= rim[x] {
            Ground::Plateau
        } else if p.y >= rim[x] - run[x] {
            Ground::Face
        } else {
            Ground::Valley
        }
    };
    let (lot, road_tile) = lots_of(c, look, seed, g, t, &pts, fort, start, exit, &at);
    let mut lay = Layout::bare(g, t, look, lot, road_tile, vec![Way::bare(pts, roads::ROAD)], start, exit, Some(fort));
    lay.mount = Some(Mount { h, floor_rise: 1.5, rim, run, sector, fort, spur: (sxm, spur_half, tip), gullies: vec![gully], climb: (c0, c1), walls: None });
    lay
}

/// The stage's ground: the valley, the escarpment (its cliff, hillside and shoulder), the spur, the plateau, the gully
/// cut into the spur's flank and the road laid over it all. Returns the heights, the water (none) and the road's
/// profile, as [`modular::ground`] does.
pub fn ground(c: &ModCfg, lay: &Layout, m: &Mount, b: &BuildCfg, base_m: f32, seed: u64) -> (Vec<f32>, Vec<f32>, Vec<Vec<f32>>) {
    let n = lay.side;
    let (g0, _) = modular::heights(c, base_m);
    let no_water = vec![-1.0f32; n * n];
    let Some(mc) = c.mountain.as_ref() else {
        return (vec![g0; n * n], no_water, lay.ways.iter().map(|w| vec![g0; w.pts.len()]).collect());
    };
    let q = |h: f32| (h * 4.0).round() / 4.0;
    let s = seed as i32;
    // each cell outside the plateau: its distance to it (the face's run measured along the rim's normal)
    let inside: Vec<bool> = (0..n * n).map(|i| (i / n) as f32 + 0.5 >= m.rim[i % n]).collect();
    let dist = chamfer(n, &inside);
    let top = g0 + m.h;
    let mut hf = vec![0.0f32; n * n];
    for z in 0..n {
        for x in 0..n {
            let i = x + n * z;
            let (xf, zf) = (x as f64, z as f64);
            if inside[i] {
                let flat = 1.0 - smooth(18.0, 34.0, Vec2::new(x as f32 + 0.5, z as f32 + 0.5).distance(m.fort));
                let roll = (fbm(xf / 38.0, zf / 38.0, s ^ 0x9a7e, 3) as f32 - 0.5) * mc.plateau_roll_m * (1.0 - 0.85 * flat);
                hf[i] = q(top + roll);
                continue;
            }
            let valley = g0 + mc.valley_roll_m * fbm(xf / 46.0, zf / 46.0, s ^ 0x7a11, 3) as f32 + m.floor_rise * smooth(0.0, m.rim[x], z as f32);
            let run = m.run[x];
            let d = dist[i];
            if d >= run {
                hf[i] = q(valley);
                continue;
            }
            let tt = 1.0 - d / run;
            let h = match m.sector[x] {
                CLIFF => {
                    // benches: a ledge, then a sheer rise; their lines wander (no straight edge in nature)
                    let nb = (m.h / mc.bench_m).ceil().max(1.0);
                    let wob = (fbm(xf / 9.0, zf / 9.0, s ^ 0xbe0c, 2) as f32 - 0.5) * 0.12;
                    let u = (tt + wob).clamp(0.0, 0.999) * nb;
                    let k = u.floor() + if u.fract() > 0.72 { 1.0 } else { 0.0 };
                    valley + (top - valley) * (k / nb).min(1.0)
                }
                _ => valley + (top - valley) * tt,
            };
            hf[i] = q(h);
        }
    }
    // the massifs walling the valley in: rock benches from its sides up to their tops, rolling a little up there
    if let Some(w) = &m.walls {
        let nb = (w.top / mc.bench_m).ceil().max(1.0);
        for z in 0..n {
            for x in 0..n {
                let xf = x as f32 + 0.5;
                let out = (w.left[z] - xf).max(xf - w.right[z]);
                if out <= 0.0 {
                    continue;
                }
                let (xd, zd) = (x as f64, z as f64);
                let wob = (fbm(xd / 9.0, zd / 9.0, s ^ 0xbe0d, 2) as f32 - 0.5) * 0.12;
                let u = ((out / w.run) + wob).clamp(0.0, 0.999) * nb;
                let k = u.floor() + if u.fract() > 0.72 { 1.0 } else { 0.0 };
                let roll = if out > w.run { (fbm(xd / 30.0, zd / 30.0, s ^ 0x3a55, 3) as f32 - 0.5) * 4.0 } else { 0.0 };
                let i = x + n * z;
                hf[i] = hf[i].max(q(g0 + w.top * (k / nb).min(1.0) + roll));
            }
        }
    }
    // the gullies: channels up the face, their floors in steps from the valley to the plateau, their walls the
    // slope's or raised over their floors (open at both ends)
    let half_w = mc.gully_w_m * 0.5;
    let at = |p: Vec2| (p.x.floor().clamp(0.0, (n - 1) as f32) as usize) + n * (p.y.floor().clamp(0.0, (n - 1) as f32) as usize);
    for gully in m.gullies.iter().filter(|gl| gl.len() > 8) {
        let (gd, gk) = modular::near_line(n, gully, half_w + 1.6);
        let len = (gully.len() - 1) as f32;
        let (ha, he) = (hf[at(gully[0])], hf[at(*gully.last().expect("a gully"))]);
        let last = (gully.len() - 1) as u32;
        for i in 0..n * n {
            if !gd[i].is_finite() {
                continue;
            }
            let f = gk[i] as f32 / len;
            let floor = ha + ((he - ha) * f / mc.gully_step_m).floor() * mc.gully_step_m;
            if gd[i] <= half_w {
                hf[i] = q(floor);
            } else if gk[i] > 2 && gk[i] + 3 < last {
                // over the floor a few metres on (at a bend a wall's nearest point lies a little back, its floor lower:
                // the wall stood 1 m over the floor beside it, seed 4)
                let f3 = (gk[i] + 3) as f32 / len;
                let ahead = ha + ((he - ha) * f3 / mc.gully_step_m).floor() * mc.gully_step_m;
                hf[i] = hf[i].max(q(ahead + mc.gully_wall_m));
            }
        }
    }
    // the road: its profile from the ground, the switchbacks a steady climb from the first leg to the rim; then laid,
    // each cell to its nearest point's height (the legs' shelves cut into the slope, a wall between each and the next)
    let mut profiles = Vec::new();
    for w in &lay.ways {
        let mm = w.pts.len();
        let raw: Vec<f32> = w.pts.iter().map(|p| hf[at(*p)]).collect();
        let (_, grade) = modular::width_grade(b, w.class);
        let gs = grade * 2.0;
        let (c0, c1) = m.climb;
        let (mut cut, mut fill) = (raw.clone(), raw.clone());
        for k in 1..mm {
            cut[k] = cut[k].min(cut[k - 1] + gs);
            fill[k] = fill[k].max(fill[k - 1] - gs);
        }
        for k in (0..mm.saturating_sub(1)).rev() {
            cut[k] = cut[k].min(cut[k + 1] + gs);
            fill[k] = fill[k].max(fill[k + 1] - gs);
        }
        let mut out: Vec<f32> = (0..mm).map(|k| q((cut[k] + fill[k]) / 2.0)).collect();
        if c1 > c0 && c1 < mm {
            let y0 = out[c0];
            let total: f32 = w.pts[c0..=c1].windows(2).map(|p| p[0].distance(p[1])).sum::<f32>().max(1.0);
            let mut run_m = 0.0;
            for k in c0..=c1 {
                if k > c0 {
                    run_m += w.pts[k - 1].distance(w.pts[k]);
                }
                out[k] = q(y0 + (top - y0) * run_m / total);
            }
            // past the rim: on over the plateau, graded from the climb's end
            for k in c1 + 1..mm {
                out[k] = out[k].clamp(out[k - 1] - gs / 2.0, out[k - 1] + gs / 2.0);
            }
        }
        profiles.push(out);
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
    (hf, no_water, profiles)
}

/// The distance of each cell to the nearest cell of `inside`, metres (a chamfer of 1 and √2: within 8 % of the true one).
fn chamfer(n: usize, inside: &[bool]) -> Vec<f32> {
    let mut d: Vec<f32> = inside.iter().map(|&b| if b { 0.0 } else { 1.0e9 }).collect();
    let dg = std::f32::consts::SQRT_2;
    for z in 0..n {
        for x in 0..n {
            let i = x + n * z;
            let mut v = d[i];
            if x > 0 {
                v = v.min(d[i - 1] + 1.0);
            }
            if z > 0 {
                v = v.min(d[i - n] + 1.0);
                if x > 0 {
                    v = v.min(d[i - n - 1] + dg);
                }
                if x + 1 < n {
                    v = v.min(d[i - n + 1] + dg);
                }
            }
            d[i] = v;
        }
    }
    for z in (0..n).rev() {
        for x in (0..n).rev() {
            let i = x + n * z;
            let mut v = d[i];
            if x + 1 < n {
                v = v.min(d[i + 1] + 1.0);
            }
            if z + 1 < n {
                v = v.min(d[i + n] + 1.0);
                if x + 1 < n {
                    v = v.min(d[i + n + 1] + dg);
                }
                if x > 0 {
                    v = v.min(d[i + n - 1] + dg);
                }
            }
            d[i] = v;
        }
    }
    d
}

/// What the mountain's lots do not lay: a line of sandbags along the spur's rim over the valley, boulders (heavy
/// cover) in the valley, at the cliff's foot and on the shoulder, two at the gully's mouth and two between its top and
/// the fort.
pub fn dress(p: &mut Plot, lay: &Layout, m: &Mount, c: &ModCfg, seed: u64) {
    let Some(mc) = c.mountain.as_ref() else { return };
    let n = lay.side;
    let mut rng = LandRng::new((seed as u32) ^ 0x3a0b_d4e5);
    let mut r = move || rng.next_f64() as f32;
    let (sx, half, _) = m.spur;
    // the fort's line over the valley: lengths of sandbags 3 m inside the spur's rim, gaps between them
    let mut x = sx - half * 0.7;
    while x < sx + half * 0.7 {
        let xi = (x.max(0.0) as usize).min(n - 1);
        let (bx, bz) = (x as i32, (m.rim[xi] + 3.0) as i32);
        if modular::free(p, bx, bz, 4, 1, 0) {
            let g = p.ground(bx, bz);
            modular::sandbags(p, bx, bz, 4, true, g);
            p.cover.push([bx + 2, bz]);
        }
        x += 7.0;
    }
    let boulder = |p: &mut Plot, x: f32, z: f32, big: f32| {
        let (xi, zi) = (x as i32, z as i32);
        if p.in_map(xi, zi) && modular::free(p, xi - 2, zi - 2, 5, 5, 1) {
            kit::rock_outcrop(p, xi, zi, f64::from(big), f64::from(big * 0.9));
            p.cover.push([xi, zi]);
        }
    };
    let col = |x: f32| (x.max(0.0) as usize).min(n - 1);
    let foot_z = |x: f32| m.rim[col(x)] - m.run[col(x)];
    let nf = n as f32;
    // inside the valley (between the massifs, if any)
    let in_valley = |x: f32, z: f32| m.walls.as_ref().is_none_or(|w| {
        let zi = (z.max(0.0) as usize).min(n - 1);
        x > w.left[zi] + 6.0 && x < w.right[zi] - 6.0
    });
    // the valley's boulders (free() keeps them off the roads)
    for _ in 0..mc.boulders[0] {
        let x = 8.0 + r() * (nf - 16.0);
        let z = 36.0 + r() * (foot_z(x) - 42.0).max(1.0);
        let big = 1.6 + r() * 0.9;
        if in_valley(x, z) {
            boulder(p, x, z, big);
        }
    }
    // the scree at the cliff's foot
    for _ in 0..mc.boulders[1] {
        let x = 8.0 + r() * (nf - 16.0);
        let (dz, big) = (2.0 + r() * 6.0, 1.5 + r() * 1.0);
        if m.sector[col(x)] == CLIFF && in_valley(x, foot_z(x) - dz) {
            boulder(p, x, foot_z(x) - dz, big);
        }
    }
    // the shoulder's boulders: few, it is the open way
    for _ in 0..mc.boulders[2] {
        let x = r() * nf;
        let (f, big) = (r(), 1.4 + r() * 0.6);
        if m.sector[col(x)] == SHOULDER {
            boulder(p, x, foot_z(x) + f * m.run[col(x)], big);
        }
    }
    // the covered way (M3): from the start to the gully's mouth, and from its top past the fort to the exit, a boulder
    // every 14-20 m, the sides in turn, so the men go from cover to cover (seed 4: 49 m bare on the way to the gully;
    // seeds 11, 33, 35: 41-55 m over the plateau)
    let way = |p: &mut Plot, from: Vec2, to: Vec2, r: &mut dyn FnMut() -> f32| {
        let (dir, len) = ((to - from).normalize_or(Vec2::Y), from.distance(to));
        let (mut d, mut side) = (14.0f32, 1.0f32);
        while d < len - 10.0 {
            let at = from + dir * d;
            for (shift, sd) in [(0.0, side), (0.0, -side), (3.0, side), (-3.0, -side), (6.0, side), (6.0, -side)] {
                let q = at + dir * shift + dir.perp() * sd * 4.0;
                let (xi, zi) = (q.x as i32, q.y as i32);
                if q.distance(m.fort) > 16.0 && p.in_map(xi, zi) && modular::free(p, xi - 2, zi - 2, 5, 5, 1) {
                    boulder(p, q.x, q.y, 1.5 + r() * 0.5);
                    break;
                }
            }
            side = -side;
            d += 14.0 + 6.0 * r();
        }
    };
    for gully in &m.gullies {
        if let (Some(&a), Some(&e)) = (gully.first(), gully.last()) {
            way(p, lay.start, a, &mut r);
            way(p, e, m.fort, &mut r);
            // (and on to the exit: from the pass's gullies the men's way runs straight over the saddle, 54-71 m bare,
            // seeds 30 and 40)
            way(p, e, lay.exit, &mut r);
        }
    }
    way(p, m.fort, lay.exit, &mut r);
    // and along the road over the plateau, past the switchbacks (seed 33: 55 m bare on it to the exit)
    if let Some(w) = lay.ways.first() {
        let pts = &w.pts[m.climb.1.min(w.pts.len() - 1)..];
        let mut k = 6usize;
        let mut side = 1.0f32;
        while k + 1 < pts.len() {
            let dir = (pts[k + 1] - pts[k]).normalize_or(Vec2::Y);
            for sd in [side, -side] {
                let q = pts[k] + dir.perp() * sd * 8.0;
                let (xi, zi) = (q.x as i32, q.y as i32);
                if q.distance(m.fort) > 16.0 && p.in_map(xi, zi) && modular::free(p, xi - 2, zi - 2, 5, 5, 1) {
                    boulder(p, q.x, q.y, 1.5 + r() * 0.5);
                    break;
                }
            }
            side = -side;
            k += 8;
        }
    }
    // two at the gully's mouth (cover for the men gathering to go up it), two between its top and the fort
    for (&a, &e) in m.gullies.iter().filter_map(|gl| gl.first().zip(gl.last())) {
        boulder(p, a.x - 5.0, a.y - 5.0, 1.7);
        boulder(p, a.x + 5.0, a.y - 6.0, 1.6);
        for f in [0.35f32, 0.65] {
            let at = e + (m.fort - e) * f + (m.fort - e).perp().normalize_or_zero() * 3.0;
            boulder(p, at.x, at.y, 1.5);
        }
    }
}
