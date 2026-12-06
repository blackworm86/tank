//! The map's checks (design/terrain-rules.md T11, phase 0 of the terrain rules v3): observations on a generated map,
//! counts and lists of cells, never verdicts. The thresholds that turn them into a map rejected are fixed after phase
//! 0 has measured them on 50 seeds; the rules the observations read (the grades of the road classes, how far a ford
//! is on a road's axis, the banks' roof) are `[quality]` in config/game.toml.
//!
//! What is observed, by the rule:
//! - **roads (T4, T5):** each stretch of road under water, and whether a bridge or a declared crossing stands on it
//!   (the river's fords and the streams' shallow stretches, `Relief::crossings`) or only the road's own carved ford;
//!   the trunk's stretches under water with no bridge (the main road always has one); the road cells in water under no
//!   deck; the nodes of degree one that are no destination (a road's end on no place, no junction, no edge); the places
//!   off the start's network; the stretches and metres steeper than their road's class; the pairs of roads running
//!   side by side (phase 6); the trunk that failed and the branches left out;
//! - **bridges (T5, P4):** a bridge no through road carries, or carries off its axis, and the road ends that touch a
//!   bridge or a ford from the side;
//! - **banks (T3):** the natural cells beside the water steeper than the banks' roof;
//! - **hollows (T1, T8):** the closed hollows no declared water explains (Priority-Flood, Barnes 2014), with what
//!   stands beside each one;
//! - **map type (T2):** what water the map has, for the variety over the seeds.
//!
//! A pure function of the map's land: nothing here changes the game.

use std::{
    cmp::{Ordering, Reverse},
    collections::{BinaryHeap, VecDeque},
};

use super::{MapLand, plot::SiteKind, quality::QualityCfg};

/// What stands beside a closed hollow ([`Checks::pits_by`]): the first that applies, in this order.
pub const PIT_BY: [&str; 5] = ["ponte", "sito", "edificio", "strada", "natura"];

/// The checks' observations on one map.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Checks {
    /// Stretches of road under water (8-connected road cells with water over them).
    pub wet_stretches: usize,
    /// ... of them under a bridge's deck.
    pub wet_bridged: usize,
    /// ... with a declared crossing (a river's ford, a stream's shallow stretch) within `axis_m` of the stretch.
    pub wet_declared: usize,
    /// ... with neither: only the road's own carved ford (T5: water under a road needs a bridge or a ford on its axis).
    pub wet_bare: usize,
    /// The road cells of those bare stretches.
    pub wet_bare_cells: usize,
    /// A cell of each bare stretch.
    pub wet_bare_at: Vec<[i32; 2]>,
    /// The trunk's stretches under water with no bridge (T5: the main road always has its bridge).
    pub trunk_unbridged: usize,
    /// T4: the nodes of degree one that are no destination: a road's end on no place, no other road and no map edge.
    pub dead_ends: usize,
    /// Where they are.
    pub dead_end_at: Vec<[i32; 2]>,
    /// The places a road should reach: every site but the start.
    pub dests: usize,
    /// ... of them with no road of the start's network within their pad and `reach_m` (T4: the stops beside the camps
    /// become ways into them).
    pub dests_off: usize,
    /// Metres of the trunk steeper than its class's grade, measured over `grade_base_m`.
    pub steep_trunk_m: f32,
    /// Metres of the other roads steeper than their class's grade.
    pub steep_branch_m: f32,
    /// T4: the stretches of road steeper than their class's grade.
    pub steep_runs: usize,
    /// T4 (road revision): the main roads' turns a kilometre (bends tighter than `turn_radius_m`) ...
    pub main_turns_km: f32,
    /// ... and the share of their length within `axis_tol_deg` of 0 or 90 degrees.
    pub main_axis_share: f32,
    /// T4: the other roads' abrupt changes of curvature a kilometre: from straight to their class's tightest bend (or
    /// back, or one way to the other) within 6 m.
    pub bends_abrupt_km: f32,
    /// T4: the bends under their class's tightest radius (`road_arc_min_m`): the main roads', the others'.
    pub arcs_tight: [usize; 2],
    /// T4: the junctions whose roads meet at less than `junction_min_deg` (no T, no cross), and where.
    pub junctions_acute: usize,
    /// See `junctions_acute`.
    pub junction_acute_at: Vec<[i32; 2]>,
    /// T4: the pairs of roads closer than `parallel_m` for more than `parallel_len_m` (a road with itself where it
    /// comes back, `parallel_len_m` off their junction), and where each starts.
    pub parallel_pairs: usize,
    /// See `parallel_pairs`.
    pub parallel_at: Vec<[i32; 2]>,
    /// T5: the road cells under water, under no bridge's deck and off every ford's band on a road's axis (none, since
    /// phase 7).
    pub road_wet_cells: usize,
    /// T4, T5: the trunk found no way within the rules and was laid unbounded, or a main road's crossing no bridge
    /// fitted stayed a ford: the phase failed.
    pub trunk_failed: u32,
    /// T4: the branches that found no way, left out whole.
    pub branches_failed: u32,
    /// The steepest grade on the trunk and on the other roads.
    pub grade_max: [f32; 2],
    /// The longest run steeper than `grade_short`, metres (T4: short).
    pub over_short_m: f32,
    /// Bridges.
    pub bridges: usize,
    /// The water's cells standing higher than the ground beside them, the whole map (none: the water never stands
    /// over its lowest bank).
    pub water_standing: usize,
    /// T5: the roads' fords (each a road's run over the water no bridge carries).
    pub road_fords: usize,
    /// ... no through road carries within `axis_deg` of its axis (T5: never a structure apart).
    pub bridges_off_axis: usize,
    /// Road ends within `touch_m` of a bridgehead, the through road's apart (T5: no side road touches a bridge).
    pub bridge_side_ends: usize,
    /// P4, T5: the roads other than a bridge's own that come within one of its modules of either end of its deck (each
    /// road once a bridge): a junction on a bridge's head, where the straight run of a module each side belongs to the
    /// bridge's road alone.
    pub head_junctions: usize,
    /// P4: the bridges' ends past which their road does not run straight along the axis for one module (each end
    /// once).
    pub head_bent: usize,
    /// T5: the roads' junctions and crossings within `junction_water_m` of the water, a ford's bed included (none:
    /// a crossing runs straight a module past each bank, its road's alone).
    pub water_junctions: usize,
    /// Where they are.
    pub water_junction_at: Vec<[i32; 2]>,
    /// T5: the roads' fords lying more than 22.5 degrees off square to their water ([`super::roads::skew`]).
    pub fords_skew: usize,
    /// Each ford's angle off square to its water, degrees (NaN where its water could not be read beside it).
    pub ford_skew_deg: Vec<f32>,
    /// T7 (phase 8): the buildings standing outside the built zones, off every block's lots (a site's own buildings on
    /// its pad apart; none counted in the city, which keeps its own grid), and where each stands.
    pub buildings_off_lots: usize,
    /// See `buildings_off_lots`.
    pub buildings_off_at: Vec<[i32; 2]>,
    /// T7: the blocks' lots a road comes within a metre of, and the pairs of lots touching or overlapping.
    pub lots_touching: usize,
    /// See `lots_touching`.
    pub lots_touching_at: Vec<[i32; 2]>,
    /// T7: the pairs of blocks' lots facing each other across a strip narrower than `strip_min_m`.
    pub strips_narrow: usize,
    /// The narrowest strip between two facing lots, metres (None without two facing lots).
    pub strip_min: Option<i32>,
    /// Road ends within `touch_m` of a ford (a declared crossing that is no bridge).
    pub ford_side_ends: usize,
    /// Natural cells within `bank_m` of the declared water, on dry ground.
    pub bank_cells: usize,
    /// ... of them steeper than `bank_max` (T3: the banks' roof).
    pub bank_steep: usize,
    /// The 95th percentile of their grade.
    pub bank_p95: f32,
    /// Closed hollows no declared water explains, at least `pit_cells` cells deeper than `pit_m`.
    pub pits: usize,
    /// Their cells.
    pub pit_cells: usize,
    /// The deepest, metres.
    pub pit_max_m: f32,
    /// By what stands beside them ([`PIT_BY`]).
    pub pits_by: [usize; 5],
    /// The deepest cell of each hollow.
    pub pit_at: Vec<[i32; 2]>,
    /// The map's water (T2): "fiume", "laghi", "ruscelli" or "nessuna".
    pub water: &'static str,
    /// The map type's id (T2; "-" when the map has none).
    pub kind: String,
    /// T1.2: the inner edge of the shape's rock walls, as distances from the middle (a basin, ray by ray) or from the
    /// way (a valley, both sides, step by step); empty on an open map.
    pub rim_d: Vec<f32>,
    /// T1.2: the natural dry cells climbing at least `scarp_grade` (the faces of terraces, walls, banks).
    pub scarp_cells: usize,
    /// T1.2: the share of them facing along an axis of the grid (`edge_axis_deg`).
    pub scarp_axis: f32,
    /// T1.2: the share of them on a straight edge (`edge_window_m`, `edge_straight_deg`).
    pub scarp_straight: f32,
    /// T1.2: the share of them dropping more than `plumb_m` to a neighbour a metre off: a plumb wall, not a slope.
    pub scarp_plumb: f32,
    /// T1 phase 3: what the drainage did to the natural land (filled, opened by a notch, declared ponds).
    pub drained: [u32; 3],
    /// T6 (phase 5): what the choice of the sites' places did.
    pub places: super::sites::PlaceStats,
    /// T1.2: the map's shape id ("open", "valley", "basin").
    pub rim_shape: &'static str,
    /// T1.2: how far the rim strays from the circle or the straight lines that best fit it ([`rim_stray`]).
    pub rim_stray: f32,
    /// T1.2: the share of rays or steps that leave the map before they meet the wall (the rim beyond the map's edge).
    pub rim_open: f32,
}

impl Checks {
    /// Whether each check observed anything on this map, in the order of [`FLAGS`].
    #[must_use]
    pub fn flags(&self) -> [bool; 19] {
        [
            self.wet_bare > 0,
            self.trunk_unbridged > 0,
            self.road_wet_cells > 0,
            self.dead_ends > 0,
            self.dests_off > 0,
            self.steep_runs > 0,
            self.parallel_pairs > 0,
            self.trunk_failed > 0,
            self.bridges_off_axis > 0,
            self.bridge_side_ends > 0,
            self.pits > 0,
            self.water_standing > 0,
            self.head_junctions > 0,
            self.head_bent > 0,
            self.water_junctions > 0,
            self.fords_skew > 0,
            self.buildings_off_lots > 0,
            self.lots_touching > 0,
            self.strips_narrow > 0,
        ]
    }
}

/// The names of [`Checks::flags`], in order.
pub const FLAGS: [&str; 19] = [
    "strada in acqua senza ponte né guado dichiarato",
    "tronco in acqua senza ponte",
    "celle di strada in acqua senza ponte né guado sull'asse",
    "nodo di grado uno che non è una destinazione",
    "luogo fuori dalla rete",
    "tratto sopra la pendenza della sua classe",
    "coppia di strade parallele",
    "tronco fallito",
    "ponte fuori dall'asse di una strada",
    "strada laterale che tocca un ponte",
    "conca chiusa non dichiarata",
    "acqua più alta del terreno vicino",
    "incrocio entro un modulo dalla testa di un ponte",
    "ponte senza un modulo diritto oltre una spalla",
    "incrocio in acqua o entro un modulo dalle sponde",
    "guado obliquo oltre 22,5°",
    "edificio fuori dalle zone costruite",
    "lotto che tocca una strada o un altro lotto",
    "fascia fra due lotti sotto i 4 m",
];

/// A checkpoint's bunker stands within this many metres of its barrier pole: a work of the road, as the barrier is
/// (the coordinator's decision on phase 7b: the checkpoints stay on the road).
const CHECKPOINT_M: f64 = 16.0;

/// T7 (phase 8): the lots. Each building inside a block's lots (or on a site's pad, or a checkpoint's bunker by its
/// barrier), no road within a metre of a
/// block's lots and no two blocks' lots touching, the strips between facing lots at least `strip_min_m` wide.
fn lots(land: &MapLand, q: &QualityCfg, c: &mut Checks) {
    let Some(lots) = &land.lots else { return };
    let n = land.land.n as i32;
    let on_pad = |b: &super::plot::Building| {
        land.sites.iter().any(|s| {
            let (cx, cz) = (s.x.clamp(b.x0, b.x0 + b.w), s.z.clamp(b.z0, b.z0 + b.d));
            f64::from(cx - s.x).hypot(f64::from(cz - s.z)) <= f64::from(s.pad_r() + 4)
        })
    };
    let post = land.made.settle.and_then(|s| s.barrier).map(|t| (f64::from(t[0]) / 10.0, f64::from(t[1]) / 10.0));
    let by_post = |b: &super::plot::Building| post.is_some_and(|(x, z)| (f64::from(b.x0) + f64::from(b.w) / 2.0 - x).hypot(f64::from(b.z0) + f64::from(b.d) / 2.0 - z) <= CHECKPOINT_M);
    for b in &land.buildings {
        if !lots.taken.iter().any(|r| super::lots::within(r, b.x0, b.z0, b.w, b.d)) && !on_pad(b) && !by_post(b) {
            c.buildings_off_at.push([b.x0 + b.w / 2, b.z0 + b.d / 2]);
        }
    }
    c.buildings_off_lots = c.buildings_off_at.len();
    let mask = &land.roads.mask;
    for (k, r) in lots.taken.iter().enumerate() {
        let road = mask.len() == (n * n) as usize
            && ((r[1] - 1).max(0)..(r[3] + 1).min(n)).any(|z| ((r[0] - 1).max(0)..(r[2] + 1).min(n)).any(|x| mask[(x + n * z) as usize] != 0));
        let other = lots.taken.iter().enumerate().any(|(j, o)| j != k && super::lots::facing_gap(r, o) == Some(0));
        if road || other {
            c.lots_touching_at.push([(r[0] + r[2]) / 2, (r[1] + r[3]) / 2]);
        }
        for o in &lots.taken[k + 1..] {
            if let Some(g) = super::lots::facing_gap(r, o).filter(|g| *g > 0) {
                c.strip_min = Some(c.strip_min.map_or(g, |m| m.min(g)));
                if f64::from(g) < q.strip_min_m {
                    c.strips_narrow += 1;
                }
            }
        }
    }
    c.lots_touching = c.lots_touching_at.len();
}

/// T1.2: the neighbours each way a rim's edge is smoothed over before it is measured ([`rim_stray`]).
pub const RIM_SMOOTH: usize = 6;

/// T1.2: the inner edge of the shape's rock walls: from the middle out along 180 rays for a basin (`(angle, distance,
/// 0)`), across the way on both sides every 4 m for a valley (`(along, distance, side)`), the first point where the wall
/// stands at least half; and how many rays and steps were cast (those that leave the map before the wall have none).
pub(crate) fn rim(l: &super::relief::Relief) -> (Vec<(f64, f64, u8)>, usize) {
    use super::geography::Shape;
    let n = l.n as f64;
    let c = n / 2.0;
    let walled = |cx: f64, cz: f64| {
        let (x, z) = l.frame.real(cx, cz);
        l.wall[x + l.n * z] >= 0.5
    };
    let first = |ox: f64, oz: f64, dx: f64, dz: f64| (1..(n as usize * 3 / 2)).map(|k| k as f64 * 0.5).find(|&t| walled(ox + dx * t, oz + dz * t));
    match l.spec.shape {
        Shape::Open => (Vec::new(), 0),
        Shape::Basin => (
            (0..180)
                .filter_map(|k| {
                    let a = f64::from(k) * std::f64::consts::TAU / 180.0;
                    first(c, c, a.cos(), a.sin()).map(|d| (a, d, 0))
                })
                .collect(),
            180,
        ),
        Shape::Valley => {
            let h = std::f64::consts::FRAC_1_SQRT_2;
            let (mut e, mut cast) = (Vec::new(), 0);
            let mut u = -0.4 * n;
            while u <= 0.4 * n {
                let (ox, oz) = (c + u * h, c + u * h);
                e.extend(first(ox, oz, h, -h).map(|d| (u, d, 0)));
                e.extend(first(ox, oz, -h, h).map(|d| (u, d, 1)));
                cast += 2;
                u += 4.0;
            }
            (e, cast)
        }
    }
}

/// T1.2: how far a rim strays from the plainest figure that fits it, over that figure's size: from the circle that
/// best fits a basin's edge (least squares, Kåsa), over its radius; from the straight line that best fits each side of
/// a valley, over the mean half width. 0 is a figure the eye reads from above. The edge is first smoothed over
/// `RIM_SMOOTH` of its neighbours each way (a basin's rays are 2° apart, a valley's steps 4 m), so small bumps on a
/// circle, which the eye passes over, still read as the circle.
#[must_use]
pub fn rim_stray(edge: &[(f64, f64, u8)], basin: bool) -> f64 {
    if edge.len() < 3 {
        return 0.0;
    }
    let k = edge.len();
    let edge: Vec<(f64, f64, u8)> = (0..k)
        .map(|i| {
            let (u, _, side) = edge[i];
            let near: Vec<f64> = (0..=2 * RIM_SMOOTH)
                .filter_map(|j| {
                    let t = i + j;
                    // a basin's rays close on themselves; a valley's sides end
                    let t = if basin { Some((t + k - RIM_SMOOTH) % k) } else { t.checked_sub(RIM_SMOOTH).filter(|t| *t < k) };
                    t.map(|t| edge[t]).filter(|e| e.2 == side).map(|e| e.1)
                })
                .collect();
            (u, near.iter().sum::<f64>() / near.len() as f64, side)
        })
        .collect();
    let edge = edge.as_slice();
    if basin {
        let pts: Vec<[f64; 2]> = edge.iter().map(|(a, d, _)| [d * a.cos(), d * a.sin()]).collect();
        // x² + z² = 2ax + 2bz + k: the normal equations, solved by Cramer
        let k = pts.len() as f64;
        let (mut sx, mut sz, mut sxx, mut szz, mut sxz, mut sw, mut swx, mut swz) = (0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
        for [x, z] in &pts {
            let w = x * x + z * z;
            (sx, sz, sxx, szz, sxz, sw, swx, swz) = (sx + x, sz + z, sxx + x * x, szz + z * z, sxz + x * z, sw + w, swx + w * x, swz + w * z);
        }
        let m = [[2.0 * sxx, 2.0 * sxz, sx], [2.0 * sxz, 2.0 * szz, sz], [2.0 * sx, 2.0 * sz, k]];
        let r = [swx, swz, sw];
        let det = |m: [[f64; 3]; 3]| {
            m[0][0] * (m[1][1] * m[2][2] - m[1][2] * m[2][1]) - m[0][1] * (m[1][0] * m[2][2] - m[1][2] * m[2][0]) + m[0][2] * (m[1][0] * m[2][1] - m[1][1] * m[2][0])
        };
        let d0 = det(m);
        if d0.abs() < 1e-9 {
            return 0.0;
        }
        let col = |j: usize| {
            let mut t = m;
            for i in 0..3 {
                t[i][j] = r[i];
            }
            det(t) / d0
        };
        let (a, b, kk) = (col(0), col(1), col(2));
        let rad = (kk + a * a + b * b).max(1e-6).sqrt();
        (pts.iter().map(|[x, z]| ((x - a).hypot(z - b) - rad).powi(2)).sum::<f64>() / k).sqrt() / rad
    } else {
        let mut sq = 0.0;
        let mut all = 0.0;
        for side in 0..2u8 {
            let p: Vec<(f64, f64)> = edge.iter().filter(|e| e.2 == side).map(|e| (e.0, e.1)).collect();
            if p.len() < 2 {
                continue;
            }
            let k = p.len() as f64;
            let (mu, md) = (p.iter().map(|q| q.0).sum::<f64>() / k, p.iter().map(|q| q.1).sum::<f64>() / k);
            let suu = p.iter().map(|q| (q.0 - mu).powi(2)).sum::<f64>();
            let slope = if suu > 0.0 { p.iter().map(|q| (q.0 - mu) * (q.1 - md)).sum::<f64>() / suu } else { 0.0 };
            sq += p.iter().map(|q| (q.1 - md - slope * (q.0 - mu)).powi(2)).sum::<f64>();
            all += md * k;
        }
        let k = edge.len() as f64;
        (sq / k).sqrt() / (all / k).max(1e-6)
    }
}

/// T1.2: the natural scarps ([`Checks::scarp_cells`]) and how many face along the grid or run straight. The slope is
/// measured over 4 m and three rows, so a voxel's stair does not count; the works and their surroundings (roads,
/// sites, buildings, bridges) are left to their own phases, and so are the banks (T3).
fn scarps(land: &MapLand, q: &QualityCfg, c: &mut Checks) {
    let l = &land.land;
    let n = l.n as i32;
    let at = |x: i32, z: i32| l.hf[(x.clamp(0, n - 1) + n * z.clamp(0, n - 1)) as usize];
    let dry = |x: i32, z: i32| {
        let i = (x + n * z) as usize;
        !(l.wt[i] >= 0.0 && l.wt[i] > l.hf[i] - 0.05)
    };
    let mask = &land.roads.mask;
    let near_works = |x: i32, z: i32| {
        let p = [x as f32 + 0.5, z as f32 + 0.5];
        (-3..=3).any(|dz: i32| (-3..=3).any(|dx: i32| {
            let (xx, zz) = (x + dx, z + dz);
            xx >= 0 && zz >= 0 && xx < n && zz < n && mask.get((xx + n * zz) as usize).is_some_and(|m| *m != 0)
        })) || land.sites.iter().any(|s| dist2([s.x as f32 + 0.5, s.z as f32 + 0.5], p).sqrt() <= s.pad_r() as f32 + 6.0)
            || land.buildings.iter().any(|b| x >= b.x0 - 3 && x < b.x0 + b.w + 3 && z >= b.z0 - 3 && z < b.z0 + b.d + 3)
            || land.bridges.iter().any(|b| dist2(b.mid(), p).sqrt() <= b.len_m() / 2.0 + 10.0)
    };
    // the banks are T3's (phase 4): the cells within bank_m + 4 m of the water are left out
    let bw = (q.bank_m + 4.0).ceil() as i32;
    let near_water = |x: i32, z: i32| {
        (-bw..=bw).any(|dz| (-bw..=bw).any(|dx| dx * dx + dz * dz <= bw * bw && x + dx >= 0 && z + dz >= 0 && x + dx < n && z + dz < n && !dry(x + dx, z + dz)))
    };
    let mut dir: Vec<Option<[f32; 2]>> = vec![None; (n * n) as usize];
    for z in 2..n - 2 {
        for x in 2..n - 2 {
            if !dry(x, z) {
                continue;
            }
            let gx = (-1..=1).map(|d| at(x + 2, z + d) - at(x - 2, z + d)).sum::<f32>() / 12.0;
            let gz = (-1..=1).map(|d| at(x + d, z + 2) - at(x + d, z - 2)).sum::<f32>() / 12.0;
            let g = gx.hypot(gz);
            if g >= q.scarp_grade && !near_works(x, z) && !near_water(x, z) {
                dir[(x + n * z) as usize] = Some([gx / g, gz / g]);
            }
        }
    }
    let (mut cells, mut axis, mut straight, mut plumb) = (0usize, 0usize, 0usize, 0usize);
    let w = q.edge_window_m;
    let axis_cos = q.edge_axis_deg.to_radians().cos();
    let spread = q.edge_straight_deg.to_radians();
    for z in 0..n {
        for x in 0..n {
            let Some(d) = dir[(x + n * z) as usize] else { continue };
            cells += 1;
            let h = at(x, z);
            if [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().any(|(dx, dz)| (h - at(x + dx, z + dz)).abs() > q.plumb_m) {
                plumb += 1;
            }
            if d[0].abs().max(d[1].abs()) >= axis_cos {
                axis += 1;
            }
            let (mut sx, mut sz, mut k) = (0.0f32, 0.0f32, 0usize);
            for dz in -w..=w {
                for dx in -w..=w {
                    let (xx, zz) = (x + dx, z + dz);
                    if dx * dx + dz * dz <= w * w
                        && xx >= 0
                        && zz >= 0
                        && xx < n
                        && zz < n
                        && let Some(e) = dir[(xx + n * zz) as usize]
                    {
                        (sx, sz, k) = (sx + e[0], sz + e[1], k + 1);
                    }
                }
            }
            // the mean of unit vectors: its length r gives the spread of their angles, about sqrt(2 (1 - r))
            let r = sx.hypot(sz) / k as f32;
            if k as i32 >= 2 * w && (2.0 * (1.0 - r).max(0.0)).sqrt() < spread {
                straight += 1;
            }
        }
    }
    c.scarp_cells = cells;
    if cells > 0 {
        c.scarp_axis = axis as f32 / cells as f32;
        c.scarp_straight = straight as f32 / cells as f32;
        c.scarp_plumb = plumb as f32 / cells as f32;
    }
}

/// T4 (road revision): the roads' shapes along their 1 m stations: each station's heading (over 4 m) and curvature
/// (over 2 m, eased over 5); the main roads' turns and their share on the map's axes, the others' abrupt changes of
/// curvature, the bends under each class's radius, and the junctions at less than `junction_min_deg`.
fn road_shapes(land: &MapLand, q: &QualityCfg, c: &mut Checks) {
    use std::f32::consts::{FRAC_PI_2, PI, TAU};
    let wrap = |a: f32| (a + PI).rem_euclid(TAU) - PI;
    let lines = &land.roads.lines;
    let (mut main_len, mut main_turns, mut main_axis, mut other_len, mut abrupt) = (0.0f32, 0usize, 0.0f32, 0.0f32, 0usize);
    // the runs of `on` (at least `min` stations long), counted
    let runs = |on: &[bool], min: usize| {
        let (mut k, mut n) = (0, 0);
        while k < on.len() {
            if !on[k] {
                k += 1;
                continue;
            }
            let s = k;
            while k < on.len() && on[k] {
                k += 1;
            }
            n += usize::from(k - s >= min);
        }
        n
    };
    for l in lines {
        let p = &l.pts;
        let m = p.len();
        if m < 12 {
            continue;
        }
        let head: Vec<f32> = (0..m).map(|k| {
            let (a, z) = (k.saturating_sub(2), (k + 2).min(m - 1));
            (p[z][1] - p[a][1]).atan2(p[z][0] - p[a][0])
        }).collect();
        let raw: Vec<f32> = (0..m).map(|k| if k == 0 || k + 1 >= m { 0.0 } else { wrap(head[k + 1] - head[k - 1]) / 2.0 }).collect();
        let kap: Vec<f32> = (0..m).map(|k| {
            let (a, z) = (k.saturating_sub(2), (k + 2).min(m - 1));
            raw[a..=z].iter().sum::<f32>() / (z - a + 1) as f32
        }).collect();
        let inner = 3..m - 3;
        let len = (m - 1) as f32;
        let class = (l.class as usize).min(2);
        let tight: Vec<bool> = (0..m).map(|k| inner.contains(&k) && kap[k].abs() > 1.0 / q.road_arc_min_m[class]).collect();
        let slot = usize::from(l.class != super::roads::MAIN);
        c.arcs_tight[slot] += runs(&tight, 3);
        if l.class == super::roads::MAIN {
            main_len += len;
            let turning: Vec<bool> = (0..m).map(|k| inner.contains(&k) && kap[k].abs() > 1.0 / q.turn_radius_m).collect();
            main_turns += runs(&turning, 3);
            let tol = q.road_axis_tol_deg.to_radians();
            main_axis += (0..m).filter(|&k| {
                let r = head[k].rem_euclid(FRAC_PI_2);
                r.min(FRAC_PI_2 - r) <= tol
            }).count() as f32;
        } else {
            other_len += len;
            let jerk = 1.0 / q.road_arc_min_m[class];
            let sharp: Vec<bool> = (0..m).map(|k| k >= 6 && k + 6 < m && (kap[k + 3] - kap[k - 3]).abs() > jerk).collect();
            abrupt += runs(&sharp, 1);
        }
        // its junction with the road it meets: the angle between their axes there
        if let Some((h, hk)) = l.join
            && let Some(host) = lines.get(h)
            && host.pts.len() > 2
        {
            let e = p[m - 1];
            let b = p[m.saturating_sub(9)];
            let (ha, hz) = (hk.saturating_sub(5), (hk + 5).min(host.pts.len() - 1));
            let u = [e[0] - b[0], e[1] - b[1]];
            let v = [host.pts[hz][0] - host.pts[ha][0], host.pts[hz][1] - host.pts[ha][1]];
            let cos = (u[0] * v[0] + u[1] * v[1]).abs() / (u[0].hypot(u[1]) * v[0].hypot(v[1])).max(1e-6);
            if cos.clamp(0.0, 1.0).acos().to_degrees() < q.junction_min_deg {
                c.junctions_acute += 1;
                c.junction_acute_at.push([e[0] as i32, e[1] as i32]);
            }
        }
    }
    c.main_turns_km = if main_len > 0.0 { main_turns as f32 * 1000.0 / main_len } else { 0.0 };
    c.main_axis_share = if main_len > 0.0 { main_axis / (main_len + 1.0) } else { 0.0 };
    c.bends_abrupt_km = if other_len > 0.0 { abrupt as f32 * 1000.0 / other_len } else { 0.0 };
}

fn dist2(a: [f32; 2], b: [f32; 2]) -> f32 {
    (a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)
}

fn centre(c: [i32; 2]) -> [f32; 2] {
    [c[0] as f32 + 0.5, c[1] as f32 + 0.5]
}

/// Distance from `p` to the segment `a`-`b`.
fn to_segment(p: [f32; 2], a: [f32; 2], b: [f32; 2]) -> f32 {
    let (vx, vz) = (b[0] - a[0], b[1] - a[1]);
    let l2 = (vx * vx + vz * vz).max(1e-6);
    let t = (((p[0] - a[0]) * vx + (p[1] - a[1]) * vz) / l2).clamp(0.0, 1.0);
    dist2(p, [a[0] + vx * t, a[1] + vz * t]).sqrt()
}

/// A height that orders (heights are never NaN).
#[derive(Clone, Copy, PartialEq)]
struct H(f32);
impl Eq for H {}
impl Ord for H {
    fn cmp(&self, o: &Self) -> Ordering {
        self.0.total_cmp(&o.0)
    }
}
impl PartialOrd for H {
    fn partial_cmp(&self, o: &Self) -> Option<Ordering> {
        Some(self.cmp(o))
    }
}

/// A cell of each patch of `on` cells, 8-connected.
pub fn patch_cells(n: usize, on: &[bool]) -> Vec<usize> {
    components(n, on).1.iter().map(|c| c[0]).collect()
}

/// The 8-connected components of the cells `on` marks: each cell's label (`u32::MAX` off), and the cells of each.
fn components(n: usize, on: &[bool]) -> (Vec<u32>, Vec<Vec<usize>>) {
    let mut lab = vec![u32::MAX; n * n];
    let mut out: Vec<Vec<usize>> = Vec::new();
    let mut q = VecDeque::new();
    for i0 in 0..n * n {
        if !on[i0] || lab[i0] != u32::MAX {
            continue;
        }
        let k = out.len() as u32;
        let mut cells = vec![i0];
        lab[i0] = k;
        q.push_back(i0);
        while let Some(c) = q.pop_front() {
            let (x, z) = ((c % n) as i32, (c / n) as i32);
            for dz in -1..=1 {
                for dx in -1..=1 {
                    let (xx, zz) = (x + dx, z + dz);
                    if xx < 0 || zz < 0 || xx >= n as i32 || zz >= n as i32 {
                        continue;
                    }
                    let j = xx as usize + n * zz as usize;
                    if on[j] && lab[j] == u32::MAX {
                        lab[j] = k;
                        cells.push(j);
                        q.push_back(j);
                    }
                }
            }
        }
        out.push(cells);
    }
    (lab, out)
}

/// Runs the checks on a generated map's land.
#[must_use]
pub fn run(land: &MapLand, q: &QualityCfg) -> Checks {
    let l = &land.land;
    let n = l.n;
    let ni = n as i32;
    let idx = |c: [i32; 2]| c[0] as usize + n * c[1] as usize;
    let inside = |c: [i32; 2]| c[0] >= 0 && c[1] >= 0 && c[0] < ni && c[1] < ni;
    let wet = |i: usize| l.wt[i] >= 0.0 && l.wt[i] > l.hf[i] + 0.05;
    let declared = |i: usize| l.wriv[i] != 0 || l.wlake[i] != 0;
    let mut c = Checks { bridges: land.bridges.len(), kind: l.spec.kind.as_ref().map_or_else(|| "-".to_owned(), |k| k.id.clone()), ..Default::default() };
    let (edge, cast) = rim(l);
    c.rim_d = edge.iter().map(|e| e.1 as f32).collect();
    c.rim_open = if cast == 0 { 0.0 } else { 1.0 - edge.len() as f32 / cast as f32 };
    c.rim_shape = l.spec.shape.id();
    c.rim_stray = rim_stray(&edge, l.spec.shape == super::geography::Shape::Basin) as f32;
    scarps(land, q, &mut c);
    c.drained = [land.drain.filled, land.drain.breached, land.drain.ponds];
    c.places = land.places;
    c.water = if !l.river.is_empty() {
        "fiume"
    } else if !l.canals.is_empty() {
        "canali"
    } else if !l.lakes.is_empty() {
        "laghi"
    } else if !l.streams.is_empty() {
        "ruscelli"
    } else {
        "nessuna"
    };
    let on_bridge = |p: [f32; 2]| land.bridges.iter().any(|b| to_segment(p, b.a, b.b) <= b.half_w + 1.0);
    let mask = &land.roads.mask;
    // each bridge's two heads: where the road on its axis leaves it, at most `APPROACH_MAX` metres past the deck
    const APPROACH_MAX: f32 = 60.0;
    let heads: Vec<[[f32; 2]; 2]> = land
        .bridges
        .iter()
        .map(|b| {
            let v = [b.b[0] - b.a[0], b.b[1] - b.a[1]];
            let l = v[0].hypot(v[1]).max(1e-3);
            let v = [v[0] / l, v[1] / l];
            let walk = |e: [f32; 2], s: f32| {
                let mut d = 0.0;
                while d < APPROACH_MAX {
                    let p = [e[0] + v[0] * s * (d + 0.5), e[1] + v[1] * s * (d + 0.5)];
                    let cc = [p[0].floor() as i32, p[1].floor() as i32];
                    if !inside(cc) || mask.get(idx(cc)).is_none_or(|m| *m == 0) {
                        break;
                    }
                    d += 0.5;
                }
                [e[0] + v[0] * s * d, e[1] + v[1] * s * d]
            };
            [walk(b.a, -1.0), walk(b.b, 1.0)]
        })
        .collect();
    // the network's roads (T4), the trunk first; a road of one cell is none
    let lines: Vec<&super::roads::Line> = land.roads.lines.iter().filter(|l| l.pts.len() >= 2).collect();
    let cells: Vec<Vec<[i32; 2]>> = lines.iter().map(|l| l.cells()).collect();
    let mut on_trunk = vec![false; n * n];
    for (l, w) in lines.iter().zip(&cells) {
        // the main road's (a wild map's trunk is a track, and tracks ford: T5)
        if l.trunk && l.class == super::roads::MAIN {
            for &cc in w {
                if inside(cc) {
                    on_trunk[idx(cc)] = true;
                }
            }
        }
    }
    c.trunk_failed = land.roads.stats.trunk_failed + land.roads.stats.trunk_unbridged;
    c.road_fords = land.roads.fords.len();
    c.water_standing = super::basins::standing(&l.wt, &l.hf, n, &l.walled());
    // a road's ford: its band across its axis
    let in_ford = |q: [f32; 2]| {
        land.roads.fords.iter().any(|f| {
            let ab = [f.b[0] - f.a[0], f.b[1] - f.a[1]];
            let t = (((q[0] - f.a[0]) * ab[0] + (q[1] - f.a[1]) * ab[1]) / (ab[0] * ab[0] + ab[1] * ab[1]).max(1e-6)).clamp(0.0, 1.0);
            dist2(q, [f.a[0] + ab[0] * t, f.a[1] + ab[1] * t]) <= (f.half_w + 1.5).powi(2)
        })
    };
    c.branches_failed = land.roads.stats.branches_failed;
    let fords: Vec<[f32; 2]> = l.crossings.iter().filter(|x| !x.bridge).map(|x| x.at).collect();
    // roads under water (T5)
    if mask.len() == n * n {
        let road_wet: Vec<bool> = (0..n * n).map(|i| mask[i] != 0 && wet(i)).collect();
        let at = |i: usize| [(i % n) as f32 + 0.5, (i / n) as f32 + 0.5];
        c.road_wet_cells = (0..n * n).filter(|&i| road_wet[i] && !on_bridge(at(i)) && !in_ford(at(i))).count();
        let (_, stretches) = components(n, &road_wet);
        for s in &stretches {
            c.wet_stretches += 1;
            let bridged = s.iter().any(|&i| on_bridge(at(i)));
            let near = s.iter().any(|&i| fords.iter().any(|f| dist2(*f, at(i)) <= q.axis_m * q.axis_m));
            if bridged {
                c.wet_bridged += 1;
            } else if near {
                c.wet_declared += 1;
            } else {
                c.wet_bare += 1;
                c.wet_bare_cells += s.len();
                c.wet_bare_at.push([(s[0] % n) as i32, (s[0] / n) as i32]);
            }
            if !bridged && s.iter().any(|&i| on_trunk[i]) {
                c.trunk_unbridged += 1;
            }
        }
    }
    // the nodes of degree one (T4): each road's end on a place, another road or the map's edge
    let sites: Vec<([f32; 2], f32, SiteKind)> = land.sites.iter().map(|s| ([s.x as f32 + 0.5, s.z as f32 + 0.5], s.pad_r() as f32, s.kind)).collect();
    let ways: Vec<&Vec<[i32; 2]>> = cells.iter().collect();
    let touch2 = 2.5f32 * 2.5;
    for (k, l) in lines.iter().enumerate() {
        for p in [l.pts[0], l.pts[l.pts.len() - 1]] {
            let at_place = sites.iter().any(|s| (s.0[0] - p[0]).abs() <= s.1 + 0.5 + q.reach_m && (s.0[1] - p[1]).abs() <= s.1 + 0.5 + q.reach_m);
            let e = [p[0].floor() as i32, p[1].floor() as i32];
            let at_edge = e[0] < 3 || e[1] < 3 || e[0] >= ni - 3 || e[1] >= ni - 3;
            let at_road = lines.iter().enumerate().any(|(j, o)| j != k && o.pts.iter().any(|cc| dist2(*cc, p) <= touch2));
            if !(at_place || at_edge || at_road) {
                c.dead_ends += 1;
                c.dead_end_at.push(e);
            }
        }
    }
    // the places on the start's network (T4)
    if mask.len() == n * n {
        let on: Vec<bool> = mask.iter().map(|m| *m != 0).collect();
        let (lab, _) = components(n, &on);
        let label_near = |s: &([f32; 2], f32, SiteKind)| -> Vec<u32> {
            let r = s.1 + q.reach_m;
            let ri = r.ceil() as i32;
            let (cx, cz) = (s.0[0] as i32, s.0[1] as i32);
            let mut v = Vec::new();
            for z in (cz - ri).max(0)..=(cz + ri).min(ni - 1) {
                for x in (cx - ri).max(0)..=(cx + ri).min(ni - 1) {
                    let i = idx([x, z]);
                    if lab[i] != u32::MAX && dist2(centre([x, z]), s.0) <= r * r && !v.contains(&lab[i]) {
                        v.push(lab[i]);
                    }
                }
            }
            v
        };
        let start: Vec<u32> = sites.iter().filter(|s| s.2 == SiteKind::Start).flat_map(&label_near).collect();
        for s in sites.iter().filter(|s| s.2 != SiteKind::Start) {
            c.dests += 1;
            if !label_near(s).iter().any(|k| start.contains(k)) {
                c.dests_off += 1;
            }
        }
    }
    // the grades (T4), along each road's cells over `grade_base_m`, each road against its class's; a stretch over a
    // bridge's deck is the deck's
    let mut grades = |w: &[[i32; 2]], limit: f32, slot: usize| -> f32 {
        let mut cum = vec![0.0f32; w.len()];
        for j in 1..w.len() {
            cum[j] = cum[j - 1] + dist2(centre(w[j]), centre(w[j - 1])).sqrt();
        }
        let (mut over, mut run, mut j2, mut steep) = (0.0, 0.0, 0, false);
        for j in 0..w.len() {
            while j2 < w.len() && cum[j2] - cum[j] < q.grade_base_m {
                j2 += 1;
            }
            if j2 >= w.len() {
                break;
            }
            let step = if j + 1 < w.len() { cum[j + 1] - cum[j] } else { 0.0 };
            if w[j..=j2].iter().any(|cc| !inside(*cc) || on_bridge(centre(*cc))) {
                run = 0.0;
                steep = false;
                continue;
            }
            let g = (l.hf[idx(w[j2])] - l.hf[idx(w[j])]).abs() / (cum[j2] - cum[j]).max(1e-3);
            c.grade_max[slot] = c.grade_max[slot].max(g);
            if g > limit + 1e-3 {
                over += step;
                if !steep {
                    c.steep_runs += 1;
                }
                steep = true;
            } else {
                steep = false;
            }
            if g > q.grade_short {
                run += step;
                c.over_short_m = c.over_short_m.max(run);
            } else {
                run = 0.0;
            }
        }
        over
    };
    // + 0.0: an empty sum of floats is -0.0
    c.steep_trunk_m = lines.iter().zip(&cells).filter(|(l, _)| l.trunk).map(|(l, w)| grades(w, l.grade, 0)).sum::<f32>() + 0.0;
    c.steep_branch_m = lines.iter().zip(&cells).filter(|(l, _)| !l.trunk).map(|(l, w)| grades(w, l.grade, 1)).sum::<f32>() + 0.0;
    road_shapes(land, q, &mut c);
    // the parallel roads (T4): two roads, or one with itself where it comes back, closer than `parallel_m` for more
    // than `parallel_len_m`, past `parallel_len_m` of their junction
    let (pm2, pl) = (q.parallel_m * q.parallel_m, q.parallel_len_m);
    for a in 0..lines.len() {
        for b in a..lines.len() {
            let (la, lb) = (lines[a], lines[b]);
            let mut joins: Vec<[f32; 2]> = Vec::new();
            for (x, y) in [(la, lb), (lb, la)] {
                if let Some((h, k)) = x.join
                    && std::ptr::eq(&land.roads.lines[h], y)
                {
                    joins.push(y.pts[k]);
                }
            }
            let mut run = 0.0;
            for (i, p) in la.pts.iter().enumerate() {
                if joins.iter().any(|e| dist2(*e, *p) <= pl * pl) {
                    run = 0.0;
                    continue;
                }
                let close = lb.pts.iter().enumerate().any(|(j, o)| (a != b || i.abs_diff(j) as f32 > 3.0 * q.parallel_m) && dist2(*o, *p) <= pm2);
                if !close {
                    run = 0.0;
                    continue;
                }
                run += 1.0;
                if run > pl {
                    c.parallel_pairs += 1;
                    c.parallel_at.push([p[0] as i32, p[1] as i32]);
                    break;
                }
            }
        }
    }
    // the bridges (T5, P4): carried by a through road on its axis, and no road end beside it
    for (b, hh) in land.bridges.iter().zip(&heads) {
        let ax = [b.b[0] - b.a[0], b.b[1] - b.a[1]];
        let al = ax[0].hypot(ax[1]).max(1e-3);
        let r2 = (b.half_w + 3.0).powi(2);
        // a through road runs over the deck: its cells come near both deck ends
        let through: Vec<usize> = ways
            .iter()
            .enumerate()
            .filter(|(_, w)| {
                let ia = w.iter().position(|cc| dist2(centre(*cc), b.a) <= r2);
                let ib = w.iter().position(|cc| dist2(centre(*cc), b.b) <= r2);
                let (Some(ia), Some(ib)) = (ia, ib) else { return false };
                let (pa, pb) = (centre(w[ia]), centre(w[ib]));
                let d = [pb[0] - pa[0], pb[1] - pa[1]];
                let cos = ((d[0] * ax[0] + d[1] * ax[1]) / (d[0].hypot(d[1]).max(1e-3) * al)).abs();
                cos >= q.axis_deg.to_radians().cos()
            })
            .map(|(k, _)| k)
            .collect();
        if through.is_empty() {
            c.bridges_off_axis += 1;
        }
        // P4: past each end of the deck the bridge's road keeps to its axis for a module
        let u = [ax[0] / al, ax[1] / al];
        for (end, s) in [(b.a, -1.0f32), (b.b, 1.0)] {
            let carried = lines.iter().any(|l| {
                let Some(k) = (0..l.pts.len()).min_by(|&x, &y| dist2(l.pts[x], end).total_cmp(&dist2(l.pts[y], end))) else { return false };
                if dist2(l.pts[k], end) > (b.half_w + 1.0).powi(2) {
                    return false;
                }
                // the stations past the end, outward, within a module of it along the axis
                let outward = |p: [f32; 2]| ((p[0] - end[0]) * u[0] + (p[1] - end[1]) * u[1]) * s;
                let off = |p: [f32; 2]| ((p[0] - end[0]) * -u[1] + (p[1] - end[1]) * u[0]).abs();
                let span: Vec<[f32; 2]> = l.pts.iter().copied().filter(|p| outward(*p) > 0.0 && outward(*p) <= b.module_m && dist2(*p, end) <= (b.module_m + 2.0).powi(2)).collect();
                !span.is_empty() && span.iter().all(|p| off(*p) <= 1.0) && span.iter().any(|p| outward(*p) >= b.module_m - 1.5)
            });
            if !carried {
                c.head_bent += 1;
            }
        }
        let t2 = (b.half_w + q.touch_m).powi(2);
        let m2 = (b.half_w + b.module_m).powi(2);
        for (k, w) in ways.iter().enumerate() {
            if through.contains(&k) {
                continue;
            }
            if w.iter().any(|cc| dist2(centre(*cc), b.a) <= m2 || dist2(centre(*cc), b.b) <= m2) {
                c.head_junctions += 1;
            }
            for e in [w[0], w[w.len() - 1]] {
                if hh.iter().chain([&b.a, &b.b]).any(|h| dist2(centre(e), *h) <= t2) {
                    c.bridge_side_ends += 1;
                }
            }
        }
    }
    // T5: the junctions and crossings by the water, a ford's bed included
    let water_at = |p: [f32; 2]| {
        let (x, z) = (p[0].floor() as i32, p[1].floor() as i32);
        inside([x, z]) && {
            let i = idx([x, z]);
            wet(i) || in_ford([x as f32 + 0.5, z as f32 + 0.5])
        }
    };
    let near_water = |p: [f32; 2]| {
        let r = q.junction_water_m.ceil() as i32;
        (-r..=r).any(|dz| (-r..=r).any(|dx| ((dx * dx + dz * dz) as f32) < q.junction_water_m * q.junction_water_m && water_at([p[0] + dx as f32, p[1] + dz as f32])))
    };
    let all = &land.roads.lines;
    let mut meets: Vec<[f32; 2]> = all.iter().filter_map(|x| x.join.and_then(|(h, k)| all.get(h).and_then(|y| y.pts.get(k)).copied())).collect();
    for a in 0..all.len() {
        for b in a..all.len() {
            let joined = all[a].join.is_some_and(|j| j.0 == b) || all[b].join.is_some_and(|j| j.0 == a);
            let hit = all[a].pts.iter().enumerate().find_map(|(i, p)| {
                all[b].pts.iter().enumerate().any(|(j, o)| (a != b || i.abs_diff(j) > 30) && dist2(*o, *p) <= 4.0).then_some(*p)
            });
            if let Some(p) = hit
                && !(joined && meets.iter().any(|m| dist2(*m, p) <= 64.0))
            {
                meets.push(p);
            }
        }
    }
    c.water_junction_at = meets.iter().filter(|p| near_water(**p)).map(|p| [p[0] as i32, p[1] as i32]).collect();
    c.water_junctions = c.water_junction_at.len();
    lots(land, q, &mut c);
    // T5: each ford square to its water: the water's middle along the ford's axis, beside the road on both sides (off
    // its flooded bed and ramps), drifts along the axis no more than tan 22.5 degrees of the distance across it
    let open_water = |p: [f32; 2]| {
        let (x, z) = (p[0].floor() as i32, p[1].floor() as i32);
        inside([x, z]) && wet(idx([x, z])) && mask.get(idx([x, z])).is_none_or(|m| *m == 0)
    };
    for f in &land.roads.fords {
        let v = [f.b[0] - f.a[0], f.b[1] - f.a[1]];
        let vl = v[0].hypot(v[1]);
        if vl < 1e-3 {
            continue;
        }
        let (e, m) = ([v[0] / vl, v[1] / vl], [(f.a[0] + f.b[0]) / 2.0, (f.a[1] + f.b[1]) / 2.0]);
        let pe = [-e[1], e[0]];
        let reach = vl / 2.0 + 10.0;
        let mids: Vec<(f32, f32)> = [-8.0f32, -3.0, 3.0, 8.0]
            .iter()
            .filter_map(|&k| {
                let o = (f.half_w + k.abs()) * k.signum();
                let at: Vec<f32> = (0..=(4.0 * reach) as i32).map(|j| j as f32 * 0.5 - reach).filter(|&t| open_water([m[0] + pe[0] * o + e[0] * t, m[1] + pe[1] * o + e[1] * t])).collect();
                (at.len() >= 2).then(|| (o, (at[0] + at[at.len() - 1]) / 2.0))
            })
            .collect();
        // read on both sides of the road (a ford by the map's edge has water on one side only: too short a base)
        if !(mids.iter().any(|x| x.0 < 0.0) && mids.iter().any(|x| x.0 > 0.0)) {
            c.ford_skew_deg.push(f32::NAN);
            continue;
        }
        let (mo, mt) = (mids.iter().map(|x| x.0).sum::<f32>() / mids.len() as f32, mids.iter().map(|x| x.1).sum::<f32>() / mids.len() as f32);
        let (sxy, sxx) = mids.iter().fold((0.0, 0.0), |(a, b), x| (a + (x.0 - mo) * (x.1 - mt), b + (x.0 - mo).powi(2)));
        let deg = if sxx > 0.0 { (sxy / sxx).abs().atan().to_degrees() } else { 0.0 };
        c.ford_skew_deg.push(deg);
        if deg > super::roads::SQUARE_DEG + 0.01 {
            c.fords_skew += 1;
        }
    }
    for f in &fords {
        for w in &ways {
            for e in [w[0], w[w.len() - 1]] {
                if dist2(centre(e), *f) <= q.touch_m * q.touch_m {
                    c.ford_side_ends += 1;
                }
            }
        }
    }
    // the banks (T3): the natural dry cells near the declared water, their grade over 2 m
    let nat = super::quality::natural(land);
    let water: Vec<bool> = (0..n * n).map(|i| wet(i) && declared(i)).collect();
    let mut dw = vec![f32::INFINITY; n * n];
    let mut dq = VecDeque::new();
    for (i, w) in water.iter().enumerate() {
        if *w {
            dw[i] = 0.0;
            dq.push_back(i);
        }
    }
    while let Some(i) = dq.pop_front() {
        let (x, z) = ((i % n) as i32, (i / n) as i32);
        for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            let o = [x + dx, z + dz];
            if inside(o) && dw[idx(o)] > dw[i] + 1.0 && dw[i] + 1.0 <= q.bank_m {
                dw[idx(o)] = dw[i] + 1.0;
                dq.push_back(idx(o));
            }
        }
    }
    let mut bank_g = Vec::new();
    for z in 1..n - 1 {
        for x in 1..n - 1 {
            let i = x + n * z;
            if !nat[i] || wet(i) || dw[i] > q.bank_m {
                continue;
            }
            let gx = (l.hf[i + 1] - l.hf[i - 1]) / 2.0;
            let gz = (l.hf[i + n] - l.hf[i - n]) / 2.0;
            bank_g.push(gx.hypot(gz));
        }
    }
    c.bank_cells = bank_g.len();
    c.bank_steep = bank_g.iter().filter(|g| **g > q.bank_max).count();
    bank_g.sort_by(f32::total_cmp);
    c.bank_p95 = bank_g.get((bank_g.len() as f32 * 0.95) as usize).copied().unwrap_or(0.0);
    // the closed hollows (T1, T8): Priority-Flood from the map's edge and the declared water, lowest first
    let surf: Vec<f32> = (0..n * n).map(|i| if water[i] { l.hf[i].max(l.wt[i]) } else { l.hf[i] }).collect();
    let mut fill = vec![f32::NAN; n * n];
    let mut heap: BinaryHeap<Reverse<(H, usize)>> = BinaryHeap::new();
    for i in 0..n * n {
        let (x, z) = (i % n, i / n);
        if water[i] || x == 0 || z == 0 || x == n - 1 || z == n - 1 {
            fill[i] = surf[i];
            heap.push(Reverse((H(surf[i]), i)));
        }
    }
    while let Some(Reverse((H(h), i))) = heap.pop() {
        let (x, z) = ((i % n) as i32, (i / n) as i32);
        for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)] {
            let o = [x + dx, z + dz];
            if !inside(o) {
                continue;
            }
            let j = idx(o);
            if fill[j].is_nan() {
                fill[j] = surf[j].max(h);
                heap.push(Reverse((H(fill[j]), j)));
            }
        }
    }
    let deep: Vec<bool> = (0..n * n).map(|i| !water[i] && fill[i] - surf[i] > q.pit_m).collect();
    let (_, pits) = components(n, &deep);
    for p in pits.iter().filter(|p| p.len() >= q.pit_cells) {
        let lo = *p.iter().max_by(|a, b| (fill[**a] - surf[**a]).total_cmp(&(fill[**b] - surf[**b]))).unwrap_or(&p[0]);
        let d = fill[lo] - surf[lo];
        c.pits += 1;
        c.pit_cells += p.len();
        c.pit_max_m = c.pit_max_m.max(d);
        let at = [(lo % n) as i32, (lo / n) as i32];
        c.pit_at.push(at);
        let pt = centre(at);
        let near_road = || {
            (-3..=3).any(|dz: i32| (-3..=3).any(|dx: i32| inside([at[0] + dx, at[1] + dz]) && mask.get(idx([at[0] + dx, at[1] + dz])).is_some_and(|m| *m != 0)))
        };
        let by = if land.bridges.iter().any(|b| dist2(b.mid(), pt).sqrt() <= b.len_m() / 2.0 + 25.0) {
            0
        } else if sites.iter().any(|s| dist2(s.0, pt).sqrt() <= s.1 + 12.0) {
            1
        } else if land.buildings.iter().any(|b| at[0] >= b.x0 - 4 && at[0] < b.x0 + b.w + 4 && at[1] >= b.z0 - 4 && at[1] < b.z0 + b.d + 4) {
            2
        } else if near_road() {
            3
        } else {
            4
        };
        c.pits_by[by] += 1;
    }
    c
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn components_split_two_islands_and_join_a_diagonal() {
        // a 4x4 grid: an island in the corner, two cells touching only at a corner
        let n = 4;
        let mut on = vec![false; n * n];
        on[0] = true;
        on[2 + n * 2] = true;
        on[3 + n * 3] = true;
        let (lab, comps) = components(n, &on);
        assert_eq!(comps.len(), 2);
        assert_eq!(lab[2 + n * 2], lab[3 + n * 3], "a diagonal neighbour is the same component");
        assert_eq!(lab[1], u32::MAX);
    }

    #[test]
    fn the_distance_to_a_segment_is_to_its_nearest_point() {
        assert!((to_segment([5.0, 3.0], [0.0, 0.0], [10.0, 0.0]) - 3.0).abs() < 1e-5);
        assert!((to_segment([13.0, 4.0], [0.0, 0.0], [10.0, 0.0]) - 5.0).abs() < 1e-5);
    }
}
