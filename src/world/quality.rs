//! The map's tactical quality, measured (phase 0 of the map redesign, design/map-quality.md): what a generated map
//! offers the player, as numbers, so a change to the generator can be told better or worse.
//!
//! The metrics, by the report's numbers:
//! 1. **reach**: a way on foot and a way for the hull from the start to the exit (flood fill on the paths' grid);
//! 2. **clean water**: no building stands in water; the rivers, their fords and the lakes counted;
//! 3. **cover on the way**: the share of the way on foot with a cell of cover within one move;
//! 4. **disjoint routes**: how many routes for the hull share no ground (maximum flow on a coarse grid);
//! 5. **chokepoints**: the narrowest the widest way for the hull gets, and the tactical map's chokepoints;
//! 6. **dead ground**: the share of the way on foot the defender at the exit does not see;
//! 7. **high ground**: the tactical map's overlooks, and those that see a share of the way;
//! 8. **hull down**: per hull, the cells where its hull is hidden from the defender and its gun is not;
//! 9. **stronghold**: the ways into the exit's site, the ground round it cut into arcs;
//! 10. **upper floors**: the buildings with more than one storey, and how many of their upper floors are reached;
//! 11. **variety**: the occupancy of the map on a coarse grid, compared between seeds ([`variety`]);
//! 12. **time**: the generation's milliseconds;
//! 13. **squad coverage**: not measured here (it needs the jobs' points on the next maps);
//! 14. **valid layout**: built voxels hanging in the air ([`floating`]), props standing in water;
//! 15. **nature curved**: the natural slopes facing the grid's axes ([`straightness`]).
//!
//! The terrain rules' checks (design/terrain-rules.md T11) are [`super::checks`]: their rows close the report.
//!
//! The thresholds are not here: phase 0 measures, phase 8 sets them from playtests. The rules of the measure (how far
//! a move is, the defender's eye, the coarse grid) are `[quality]` in config/game.toml. A pure function of the map,
//! its land and the rules: nothing here changes the game.
//!
//! The hull's ground is an approximation of the drive (src/systems/tank.rs `fits`): a cell stops it when its water is
//! as deep as the hull's limit or a neighbour's top steps more than its step; its centre keeps half its width from
//! those cells.

use std::collections::VecDeque;

use bevy::math::{IVec2, Vec2};
use serde::Deserialize;

use super::{
    MapLand, VoxelMap,
    brickmap::VoxelKind,
    plot::{Building, PropKind, SiteKind},
    tacmap::{self, TacInput, TacRules},
};
use crate::systems::pathing::{NavGrid, PathCfg};

/// How the quality is measured, `[quality]` in config/game.toml.
#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct QualityCfg {
    /// One move of a squad, metres: a cell of the way has cover when a covered cell lies this near.
    pub move_m: f32,
    /// The side of the coarse grid's cells for the occupancy, metres.
    pub coarse_m: usize,
    /// The side of the cells of the grid the disjoint routes are counted on, metres (a route is that wide at least).
    pub routes_m: usize,
    /// A coarse cell is open to the hull when this share of its cells is.
    pub coarse_open: f32,
    /// The routes start and end in the coarse cells this near the start and the exit, metres.
    pub ends_m: f32,
    /// The defender's eye over his ground, metres.
    pub eye_m: f32,
    /// A man on the way is seen when this much of him over the ground is (dead ground hides lower), metres.
    pub target_m: f32,
    /// The farthest the defender and the overlooks see, metres.
    pub view_m: f32,
    /// An overlook "sees the way" when it sees this share of the way on foot.
    pub high_see: f32,
    /// Hull down: the hull's lowest part the defender must not see, metres over the ground.
    pub hull_low_m: f32,
    /// Hull down: the band of distances from the defender where the cells are counted, metres.
    pub hull_d_min_m: f32,
    /// See `hull_d_min_m`.
    pub hull_d_max_m: f32,
    /// The ring round the exit's site where its ways in are counted: this far past the site's pad, metres.
    pub ring_m: f32,
    /// An arc of the ring narrower than this is no way in, metres.
    pub ring_min_m: f32,
    /// A coarse cell is high ground when its mean height is above this share of the dry land's heights.
    pub high_q: f32,
    /// 15. A natural slope counts from this steepness, metres a metre ...
    pub slope_min: f32,
    /// ... and faces an axis within this many degrees ...
    pub axis_tol_deg: f32,
    /// ... the heights blurred this many metres each side first.
    pub blur_m: f32,
    /// T11 (src/world/checks.rs): a declared crossing within this many metres of a stretch of road under water stands
    /// on its axis (design/terrain-rules.md T5).
    pub axis_m: f32,
    /// A through road carries a bridge when it crosses within this many degrees of its axis (P4).
    pub axis_deg: f32,
    /// A place is on the road network when a road comes within its pad and this many metres.
    pub reach_m: f32,
    /// A road end this near a bridgehead or a ford touches it from the side, metres past the deck's half width.
    pub touch_m: f32,
    /// T5: a junction this near the water, metres, stands in it (a crossing's straight run past the banks).
    pub junction_water_m: f32,
    /// T7: a strip between two lots narrower than this, metres, is too narrow (the strips are 4-6 m).
    pub strip_min_m: f64,
    /// T9 (phase 10): a tree within this many metres of a building's walls stands before its windows or loopholes ...
    pub tree_wall_m: i32,
    /// ... and within this many of its door, in its way (world.toml `tree_wall_m`, `tree_door_m`).
    pub tree_door_m: i32,
    /// T4 (road revision): the tightest bend of a track, a secondary road and a main road, metres: a bend tighter is an
    /// arc under its class's radius (world.toml `road_arc_*`, less a margin for the 1 m stations).
    pub road_arc_min_m: [f32; 3],
    /// T4: a main road bending tighter than this radius, metres, is turning (its turns a kilometre) ...
    pub turn_radius_m: f32,
    /// ... and one running within this many degrees of 0 or 90 runs on the map's axes.
    pub road_axis_tol_deg: f32,
    /// T4: a junction whose roads meet at less than this many degrees is no T and no cross.
    pub junction_min_deg: f32,
    /// The roads' grades are measured over this many metres of road.
    pub grade_base_m: f32,
    /// Above this the stretches are to be short (T4).
    pub grade_short: f32,
    /// T4: two roads closer than this, metres ...
    pub parallel_m: f32,
    /// ... for longer than this are a parallel pair.
    pub parallel_len_m: f32,
    /// A bank: the natural dry cells this near the declared water, metres ...
    pub bank_m: f32,
    /// ... and their steepest grade (T3, 10-20 % to try).
    pub bank_max: f32,
    /// A closed hollow counts where the flood fills it deeper than this, metres ...
    pub pit_m: f32,
    /// ... over at least this many cells.
    pub pit_cells: usize,
    /// T1.2: a scarp is natural dry ground off the banks climbing at least this grade, measured over 4 m ...
    pub scarp_grade: f32,
    /// ... its edge lies along an axis of the grid when it faces within this many degrees of one ...
    pub edge_axis_deg: f32,
    /// ... and runs straight when the scarps within this many metres face the same way ...
    pub edge_window_m: i32,
    /// ... within this many degrees.
    pub edge_straight_deg: f32,
    /// T1.2: a scarp is a plumb wall where it drops more than this to a neighbour a metre off, metres.
    pub plumb_m: f32,
}

/// A hull the map is measured for: its name, how tall its hull is, and how it drives (the tank's `[tank]` rules).
#[derive(Clone, Debug, PartialEq)]
pub struct Hull {
    /// Its id (apc, light, mbt).
    pub id: String,
    /// The top of its hull over the ground, metres (`armour.<id>.hull_height_m`).
    pub height_m: f32,
    /// The highest step its footprint takes from one cell to the next, metres.
    pub step_m: f32,
    /// Water this deep or deeper stops it, metres (`hull.<id>.deep_water_m`).
    pub deep_m: f32,
    /// It swims in water deeper than its ford, slowly (`hull.<id>.swims`): deep water does not stop it.
    pub swims: bool,
    /// Half its width: a hull's centre keeps this far from anything that stops it, metres.
    pub half_width_m: f32,
    /// S1 (design/montagna.md): the steepest natural ground it climbs in some heading, a grade (its nose-up and side
    /// limits together, `hypot(pitch_max, roll_max)`); 0 for no limit.
    pub grade_max: f32,
}

/// What a map offers, by the metrics of the module's header.
#[derive(Clone, Debug, PartialEq)]
pub struct Quality {
    /// The map's seed.
    pub seed: u32,
    /// What the map is (biome, layout, geographies, shape).
    pub spec: String,
    /// The biome's id (`-` on the test map): the variety is measured within a biome.
    pub biome: String,
    /// The map's side, metres.
    pub side_m: usize,
    /// 1. The exit is reached on foot from the start.
    pub reach_foot: bool,
    /// 1. The exit is reached by the hull (the first of the hulls measured) from the start.
    pub reach_hull: bool,
    /// 1. The way on foot, metres (0 when there is none).
    pub route_m: f32,
    /// 2. Cells of buildings with water over their ground.
    pub built_wet: usize,
    /// 2. Rivers on the map.
    pub rivers: usize,
    /// 2. Fords: the river's points.
    pub fords: usize,
    /// 2. The road's cells under water.
    pub ford_cells: u32,
    /// 2. Lakes.
    pub lakes: usize,
    /// 2. Streams (phase 1).
    pub streams: usize,
    /// 2. Bridges (rule B8 reopened).
    pub bridges: usize,
    /// 2. The share of the streams' cells with water over their bed (1 with no stream).
    pub stream_wet: f32,
    /// 2. Crossings: the river's fords and the streams' shallow stretches.
    pub crossings: usize,
    /// 2. Per hull, its id and the crossings it takes (shallower than its ford; all of them for a swimmer).
    pub hull_fords: Vec<(String, usize)>,
    /// 1. Per hull, its id and whether it reaches the exit from the start.
    pub hull_reach: Vec<(String, bool)>,
    /// 2. Ponds the hollows filled.
    pub ponds: usize,
    /// 3. The share of the way on foot with cover within one move.
    pub cover_way: f32,
    /// 3. The share of the dry cells with cover beside them.
    pub cover_all: f32,
    /// 4. Routes for the hull from the start to the exit that share no coarse cell.
    pub disjoint: u32,
    /// 5. The narrowest the widest way for the hull gets, metres across (0 when there is none).
    pub bottleneck_m: f32,
    /// 5. The tactical map's chokepoints on the roads.
    pub chokes: usize,
    /// 5. The narrowest of them, metres (0 with none).
    pub choke_min_m: f32,
    /// 6. The share of the way on foot the defender at the exit does not see.
    pub dead_ground: f32,
    /// 7. The tactical map's overlooks.
    pub overlooks: usize,
    /// 7. Those that see `high_see` of the way on foot.
    pub overlooks_seeing: usize,
    /// 8. Per hull, its id and the cells (2 m apart) where it is hull down to the defender.
    pub hull_down: Vec<(String, usize)>,
    /// 9. The ways into the exit's site: the arcs of the ring round it a man reaches from the start (1 all round).
    pub site_ways: usize,
    /// 9. The share of that ring a man reaches.
    pub site_open: f32,
    /// 10. The buildings soldiers enter.
    pub buildings: usize,
    /// T6: the zone layout's id (wild, rural, villages, city): the buildings are told by layout and map type.
    pub layout: String,
    /// T6 (director, 6 December 2026): over a city's districts (none: 0), their ground's mean slope (%) and the worst
    /// district's rise (metres, the 2nd to the 98th percentile of its height, past the water and its banks), and how
    /// many districts.
    pub city_flat: [f32; 3],
    /// 10. Those with more than one storey.
    pub upper_buildings: usize,
    /// 10. Their upper floors a soldier reaches (none yet: no stairs, phase 5).
    pub upper_reached: usize,
    /// 11. The occupancy on the coarse grid: [`OCC_PLAIN`] and the others, `x + side z`.
    pub occ: Vec<u8>,
    /// 11. See `occ`.
    pub occ_side: usize,
    /// 12. Milliseconds the generation took.
    pub gen_ms: f64,
    /// 14. Built voxels no path of built voxels holds to the ground.
    pub floating: usize,
    /// 14. Props standing in water deeper than a ford.
    pub props_wet: usize,
    /// T5: the things standing on a carriageway off the bridges (rocks, rubble, a ruin's walls, props): each patch of
    /// road cells with something solid between a quarter metre and a metre and a half over the road in any of its
    /// columns, and each prop on a road cell.
    pub props_road: usize,
    /// T4 (road revision): the main roads' retaining walls, metres (the cells by a carriageway with a wall).
    pub road_walls: usize,
    /// T7 (phase 8): the one-voxel steps running straight along the grid for more than `GRID_STEP_M` metres on the
    /// natural ground within [`STEP_WORKS_M`] of a work, the ground flat on both sides: a line incised in the terrain
    /// by a work's edge ...
    pub grid_steps: usize,
    /// ... and those farther off, on the open land: the land's own contours running along the grid (T1.2).
    pub grid_steps_land: usize,
    /// T8 (phase 9): the levelled footprints whose cut passes `found_cut_m` or whose base passes `found_base_m`, the
    /// sites' own buildings apart ...
    pub founds_over: usize,
    /// ... and the sites' own (their places chosen by the sites' T8 veto, at the pad's level).
    pub founds_over_sites: usize,
    /// T8 (phase 9): the closed hollows the foundations left that the fill could not close.
    pub found_hollows: u32,
    /// ... and those it found and filled, or tried to ...
    pub found_hollows_seen: u32,
    /// ... and those left under works: a floor or a road set a few centimetres into the land round it.
    pub found_hollows_under: u32,
    /// T8 (phase 9): the straight edges of a pad's or a footprint's flat longer than [`PAD_EDGE_M`] (see
    /// [`pad_edge_runs`]).
    pub pad_edges: usize,
    /// T9 (phase 10): the trees on a road or beside one (1 m), before a building's windows or loopholes, or in front
    /// of its door ([`trees_in_the_way`]).
    pub trees_in_way: usize,
    /// T9 (phase 10): of the woods' edges, the share facing 0, 45 or 90 degrees within `axis_tol_deg`, and what a
    /// ground drawn with no grid gives (`4 tol / 90`) ([`wood_edges`]).
    pub wood_axis: [f32; 2],
    /// T9 (phase 10), an observation: trees per thousand dry cells by quarter of the map's height (low to high), by
    /// slope (under 10 %, 10-30 %, 30-60 %, over 60 %) and within 12 m of water or farther ([`tree_bands`]).
    pub tree_bands: [f32; 10],
    /// T9 (phase 10), an observation: the ruined houses by event (shelled, burnt out, fallen in, abandoned).
    pub ruin_events: [u32; 4],
    /// Metric 15, the director's rule (nature curved, works geometric): of the natural ground's slopes, the share facing an
    /// axis within `axis_tol_deg` (a ground drawn with no grid gives `2 tol / 90`) ...
    pub axis_slope: f32,
    /// ... and the share facing an axis or a diagonal (with no grid: `4 tol / 90`).
    pub axis_diag: f32,
    /// The terrain rules' checks (T11, src/world/checks.rs).
    pub checks: super::checks::Checks,
}

/// Occupancy classes of a coarse cell ([`Quality::occ`]).
pub const OCC_PLAIN: u8 = 0;
/// See [`OCC_PLAIN`].
pub const OCC_WATER: u8 = 1;
/// See [`OCC_PLAIN`].
pub const OCC_BUILT: u8 = 2;
/// See [`OCC_PLAIN`].
pub const OCC_TREES: u8 = 3;
/// See [`OCC_PLAIN`].
pub const OCC_ROAD: u8 = 4;
/// See [`OCC_PLAIN`].
pub const OCC_HIGH: u8 = 5;

const N8: [IVec2; 8] = [
    IVec2::new(1, 0),
    IVec2::new(-1, 0),
    IVec2::new(0, 1),
    IVec2::new(0, -1),
    IVec2::new(1, 1),
    IVec2::new(1, -1),
    IVec2::new(-1, 1),
    IVec2::new(-1, -1),
];

/// The grid the measure walks: the paths' grid and what each cell is to a man.
struct Ground<'a> {
    g: &'a NavGrid,
    p: &'a PathCfg,
    n: usize,
    /// Whether the hull's grade limit is measured (S1): the stages' gates, not the old maps' metrics.
    slopes: bool,
}

impl Ground<'_> {
    fn inside(&self, c: IVec2) -> bool {
        c.x >= 0 && c.y >= 0 && (c.x as usize) < self.n && (c.y as usize) < self.n
    }
    fn i(&self, c: IVec2) -> usize {
        c.x as usize + self.n * c.y as usize
    }
    fn c(&self, i: usize) -> IVec2 {
        IVec2::new((i % self.n) as i32, (i / self.n) as i32)
    }
    /// A man steps from `a` to its neighbour `b` (the pather's rule, corners not cut).
    fn foot_step(&self, a: IVec2, b: IVec2) -> bool {
        let ok = |a: IVec2, b: IVec2| {
            self.inside(b) && self.g.standable(b, self.p) && {
                let dh = self.g.top[self.i(b)] - self.g.top[self.i(a)];
                dh <= self.p.max_step_m && -dh <= self.p.max_drop_m
            }
        };
        let d = b - a;
        ok(a, b) && (d.x == 0 || d.y == 0 || (ok(a, a + IVec2::new(d.x, 0)) && ok(a, a + IVec2::new(0, d.y))))
    }
    /// Breadth-first from `from` over the cells `step` links: each cell's steps from it (`u32::MAX` not reached).
    fn flood(&self, from: IVec2, step: impl Fn(IVec2, IVec2) -> bool) -> Vec<u32> {
        let mut d = vec![u32::MAX; self.n * self.n];
        let mut q = VecDeque::new();
        if self.inside(from) {
            d[self.i(from)] = 0;
            q.push_back(from);
        }
        while let Some(a) = q.pop_front() {
            let da = d[self.i(a)];
            for o in N8 {
                let b = a + o;
                if self.inside(b) && d[self.i(b)] == u32::MAX && step(a, b) {
                    d[self.i(b)] = da + 1;
                    q.push_back(b);
                }
            }
        }
        d
    }
    /// Whether an eye `ha` metres over the top of cell `a` sees the point `hb` metres over the top of cell `b`: the
    /// tops between them stay under the line.
    fn sees(&self, a: IVec2, ha: f32, b: IVec2, hb: f32) -> bool {
        let ya = self.g.top[self.i(a)] + ha;
        let yb = self.g.top[self.i(b)] + hb;
        let d = (b - a).as_vec2();
        let steps = (d.length() * 2.0).ceil() as i32;
        for s in 1..steps {
            let t = s as f32 / steps as f32;
            let c = (a.as_vec2() + Vec2::splat(0.5) + d * t).floor().as_ivec2();
            if c == a || c == b {
                continue;
            }
            if self.g.top[self.i(c)] > ya + (yb - ya) * t {
                return false;
            }
        }
        true
    }
}

/// The cells of a shortest way down the steps of `d` to `to` (from where `d` is 0), `to` first; empty if not reached.
fn way_back(gr: &Ground, d: &[u32], to: IVec2) -> Vec<IVec2> {
    if !gr.inside(to) || d[gr.i(to)] == u32::MAX {
        return Vec::new();
    }
    let mut out = vec![to];
    let mut c = to;
    while d[gr.i(c)] > 0 {
        let here = d[gr.i(c)];
        let Some(next) = N8.iter().map(|o| c + *o).find(|q| gr.inside(*q) && d[gr.i(*q)] == here - 1) else { break };
        c = next;
        out.push(c);
    }
    out
}

/// Each cell's distance in cells to the nearest cell `blocked` marks (two-pass chamfer, 1 and the square root of 2).
fn clearance(n: usize, blocked: &[bool]) -> Vec<f32> {
    let big = (2 * n) as f32;
    let mut d: Vec<f32> = blocked.iter().map(|&b| if b { 0.0 } else { big }).collect();
    let r2 = std::f32::consts::SQRT_2;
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
                    v = v.min(d[i - n - 1] + r2);
                }
                if x + 1 < n {
                    v = v.min(d[i - n + 1] + r2);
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
                    v = v.min(d[i + n + 1] + r2);
                }
                if x > 0 {
                    v = v.min(d[i + n - 1] + r2);
                }
            }
            d[i] = v;
        }
    }
    d
}

/// The cells where a hull's centre stands (see the module's header), and each cell's clearance, metres.
fn hull_cells(gr: &Ground, h: &Hull) -> (Vec<bool>, Vec<f32>) {
    let n = gr.n;
    let blocked: Vec<bool> = (0..n * n)
        .map(|i| {
            let c = gr.c(i);
            let top = gr.g.top[i];
            (gr.g.water[i] >= h.deep_m && !h.swims)
                || N8[..4].iter().any(|o| {
                    let q = c + *o;
                    gr.inside(q) && (gr.g.top[gr.i(q)] - top).abs() > h.step_m
                })
        })
        .collect();
    // S1: where the ground it drives on (decks and roads included) climbs past the steepest the hull takes in some
    // heading (`grade_max`: its nose-up and side limits together), measured over 2 m each way, it does not go. A
    // neighbour past a step (a wall, a cliff) is left out: the step stops the hull there already. The step is taken
    // cell by cell: on a slope of 90 % the ground 2 m off stands 1.8 m away, past the 1.5 m step, and a window that
    // left it out read the slope as flat (the mountain's hillside, seed 4).
    let mut blocked = blocked;
    if h.grade_max > 0.0 && gr.slopes {
        let top = &gr.g.top;
        let at = |x: i32, z: i32| (x >= 0 && z >= 0 && (x as usize) < n && (z as usize) < n).then(|| top[x as usize + n * z as usize]);
        // the ground 2 cells off along one way, if it is within a step, or past one but reached by two steps the same
        // way, each within the hull's (a slope; a step and then a wall, as by a quarry's haul ramp, is left out)
        let reach = |c: f32, one: Option<f32>, two: Option<f32>| -> Option<(f32, f32)> {
            let two = two?;
            if (two - c).abs() <= h.step_m {
                return Some((two, 2.0));
            }
            let one = one?;
            let (d1, d2) = (one - c, two - one);
            (d1.abs() <= h.step_m && d2.abs() <= h.step_m && d1 * d2 > 0.0).then_some((two, 2.0))
        };
        let grade = |c: f32, lo: Option<(f32, f32)>, hi: Option<(f32, f32)>| match (lo, hi) {
            (Some((a, da)), Some((b, db))) => (b - a) / (da + db),
            (None, Some((b, db))) => (b - c) / db,
            (Some((a, da)), None) => (c - a) / da,
            (None, None) => 0.0,
        };
        for z in 0..n as i32 {
            for x in 0..n as i32 {
                let i = x as usize + n * z as usize;
                let c = top[i];
                let gx = grade(c, reach(c, at(x - 1, z), at(x - 2, z)), reach(c, at(x + 1, z), at(x + 2, z)));
                let gz = grade(c, reach(c, at(x, z - 1), at(x, z - 2)), reach(c, at(x, z + 1), at(x, z + 2)));
                if gx.hypot(gz) > h.grade_max {
                    blocked[i] = true;
                }
            }
        }
    }
    let cl: Vec<f32> = clearance(n, &blocked).into_iter().map(|d| d * gr.g.cell_m).collect();
    let ok = cl.iter().map(|&d| d >= h.half_width_m).collect();
    (ok, cl)
}

/// The widest way from `a` to `b` over the cells `ok`: the clearance of its narrowest cell, metres (a maximin path,
/// the widest cells taken first). 0 when `b` is not reached.
fn widest_way(gr: &Ground, ok: &[bool], cl: &[f32], a: IVec2, b: IVec2) -> f32 {
    use std::{cmp::Ordering, collections::BinaryHeap};
    #[derive(PartialEq)]
    struct W(f32, usize);
    impl Eq for W {}
    impl PartialOrd for W {
        fn partial_cmp(&self, o: &Self) -> Option<Ordering> {
            Some(self.cmp(o))
        }
    }
    impl Ord for W {
        fn cmp(&self, o: &Self) -> Ordering {
            self.0.total_cmp(&o.0)
        }
    }
    if !gr.inside(a) || !gr.inside(b) || !ok[gr.i(a)] || !ok[gr.i(b)] {
        return 0.0;
    }
    let mut best = vec![-1.0f32; gr.n * gr.n];
    let mut heap = BinaryHeap::new();
    best[gr.i(a)] = cl[gr.i(a)];
    heap.push(W(cl[gr.i(a)], gr.i(a)));
    while let Some(W(w, i)) = heap.pop() {
        if i == gr.i(b) {
            return w;
        }
        if w < best[i] {
            continue;
        }
        let c = gr.c(i);
        for o in N8 {
            let q = c + o;
            if !gr.inside(q) || !ok[gr.i(q)] {
                continue;
            }
            let nw = w.min(cl[gr.i(q)]);
            if nw > best[gr.i(q)] {
                best[gr.i(q)] = nw;
                heap.push(W(nw, gr.i(q)));
            }
        }
    }
    0.0
}

/// Routes from the coarse cells `src` to `dst` that share no other coarse cell (node-disjoint, unit capacities), at
/// most `cap`, on an `m` x `m` grid. `open[k]` says a coarse cell is open, `link(a, b)` that two 4-way neighbours are
/// linked.
fn disjoint_routes(m: usize, open: &[bool], link: impl Fn(usize, usize) -> bool, src: &[usize], dst: &[usize], cap: u32) -> u32 {
    // node k: in 2k, out 2k + 1; the source 2 m², the sink 2 m² + 1
    let nn = 2 * m * m + 2;
    let (s, t) = (2 * m * m, 2 * m * m + 1);
    let mut adj: Vec<Vec<usize>> = vec![Vec::new(); nn];
    let mut to: Vec<usize> = Vec::new();
    let mut capv: Vec<i32> = Vec::new();
    let mut add = |a: usize, b: usize, c: i32| {
        adj[a].push(to.len());
        to.push(b);
        capv.push(c);
        adj[b].push(to.len());
        to.push(a);
        capv.push(0);
    };
    let inf = 1 << 20;
    let is_end = |k: usize| src.contains(&k) || dst.contains(&k);
    for k in 0..m * m {
        if !open[k] {
            continue;
        }
        add(2 * k, 2 * k + 1, if is_end(k) { inf } else { 1 });
        let (x, z) = (k % m, k / m);
        let mut nb = Vec::new();
        if x + 1 < m {
            nb.push(k + 1);
        }
        if z + 1 < m {
            nb.push(k + m);
        }
        for q in nb {
            if open[q] && link(k, q) {
                add(2 * k + 1, 2 * q, inf);
                add(2 * q + 1, 2 * k, inf);
            }
        }
    }
    for &k in src.iter().filter(|k| open[**k]) {
        add(s, 2 * k, inf);
    }
    for &k in dst.iter().filter(|k| open[**k]) {
        add(2 * k + 1, t, inf);
    }
    let mut flow = 0;
    while flow < cap {
        let mut prev = vec![usize::MAX; nn];
        prev[s] = usize::MAX - 1;
        let mut q = VecDeque::from([s]);
        while let Some(a) = q.pop_front() {
            if a == t {
                break;
            }
            for &e in &adj[a] {
                if capv[e] > 0 && prev[to[e]] == usize::MAX {
                    prev[to[e]] = e;
                    q.push_back(to[e]);
                }
            }
        }
        if prev[t] == usize::MAX {
            break;
        }
        let mut v = t;
        while v != s {
            let e = prev[v];
            capv[e] -= 1;
            capv[e ^ 1] += 1;
            v = to[e ^ 1];
        }
        flow += 1;
    }
    flow
}

/// Built voxels of the box `lo`-`hi` (one voxel wider) that no path of built voxels links to a natural voxel or to
/// the box's sides (where they may lean on a neighbour outside).
/// 15. The natural ground: the cells off the works, 1 m cells. Off a road and its shoulders, a building, a block's
/// yard (its lots less 3 m), a site's pad, a bridge and its approaches; the earth slopes round the pads and yards are
/// natural ground and count.
#[must_use]
pub fn natural(land: &MapLand) -> Vec<bool> {
    natural_with(land, true)
}

/// [`natural`], with the blocks' yards and the sites' pads counted as works or (`yards` false) as ground: a pad or a
/// yard is flat, and what [`grid_steps`] looks for is the step along its edge.
fn natural_with(land: &MapLand, yards: bool) -> Vec<bool> {
    let l = &land.land;
    let n = l.n as i32;
    let mut nat = vec![true; l.n * l.n];
    let mut off = |x0: i32, z0: i32, x1: i32, z1: i32| {
        for z in z0.max(0)..z1.min(n) {
            for x in x0.max(0)..x1.min(n) {
                nat[(x + n * z) as usize] = false;
            }
        }
    };
    for (i, &r) in land.roads.mask.iter().enumerate() {
        if r != 0 {
            let (x, z) = (i as i32 % n, i as i32 / n);
            off(x - 4, z - 4, x + 5, z + 5);
        }
    }
    for b in &land.buildings {
        off(b.x0 - 3, b.z0 - 3, b.x0 + b.w + 3, b.z0 + b.d + 3);
    }
    if let Some(lots) = land.lots.as_ref().filter(|_| yards) {
        for r in &lots.taken {
            off(r[0] + 3, r[1] + 3, r[2] - 3, r[3] - 3);
        }
    }
    for s in land.sites.iter().filter(|_| yards) {
        let r = s.pad_r() + 1;
        off(s.x - r, s.z - r, s.x + r + 1, s.z + r + 1);
    }
    for b in &land.bridges {
        let (cx, cz) = (b.mid()[0] as i32, b.mid()[1] as i32);
        let r = (b.len_m() / 2.0 + 20.0) as i32;
        off(cx - r, cz - r, cx + r + 1, cz + r + 1);
    }
    // a road's ford is a work as a bridge is (phase 7): its band and the ramps down to it along the axis
    for f in &land.roads.fords {
        let (cx, cz) = (((f.a[0] + f.b[0]) / 2.0) as i32, ((f.a[1] + f.b[1]) / 2.0) as i32);
        let r = ((f.b[0] - f.a[0]).hypot(f.b[1] - f.a[1]) / 2.0 + 20.0) as i32;
        off(cx - r, cz - r, cx + r + 1, cz + r + 1);
    }
    // the canals are works (T3): straight, with their towpaths and the cut down to them
    if !l.canals.is_empty() {
        for (i, v) in nat.iter_mut().enumerate() {
            let [cx, cz] = l.frame.canon(i % l.n, i / l.n);
            if l.canals.iter().any(|c| c.dist(cx, cz) <= c.half_m + CANAL_WORKS_M) {
                *v = false;
            }
        }
    }
    nat
}

/// How far past a canal's water its works reach, metres: the towpath and the cut down to it.
const CANAL_WORKS_M: f64 = 12.0;

/// A step this long, metres, running straight along the grid is a line incised in the terrain (T7: never one).
pub const GRID_STEP_M: f32 = 4.0;

/// T7 ([`Quality::grid_steps`]): where the one-voxel steps incised along the grid start, metres: a boundary between
/// two voxel columns where the ground drops one voxel with the ground flat [`STEP_FLAT_M`] each side, repeated along the
/// boundary for more than [`GRID_STEP_M`], every column off the works ([`natural`], the yards and the pads, flat
/// themselves, counted as ground: their edges are where such steps were seen).
#[must_use]
pub fn grid_steps(map: &VoxelMap, land: &MapLand) -> Vec<[i32; 2]> {
    grid_step_runs(map, land).iter().filter(|r| r[5] == 1).map(|r| [r[0] / r[4], r[1] / r[4]]).collect()
}

/// How near a work, metres, a step on the ground is the work's own edge ([`grid_steps`]): the blocks' lots, the sites'
/// pads and the buildings (the city's apart, its grid geometric by the rule); farther, a step is the land's (T1.2,
/// [`Quality::grid_steps_land`]).
pub const STEP_WORKS_M: i32 = 12;

/// A step counted by [`grid_steps`] has flat ground this many metres on each side: a line between two flats, as a
/// work's edge leaves it; a slope's contours, a step every few metres, are the land's.
pub const STEP_FLAT_M: f32 = 2.0;

/// [`grid_steps`]' runs in voxel columns: the first column's x and z, the run's length, its axis (0: the step
/// faces x, the run goes along z), the voxel columns a metre, and 1 where the run lies within [`STEP_WORKS_M`] of a
/// work (0 on the open land).
#[must_use]
pub fn grid_step_runs(map: &VoxelMap, land: &MapLand) -> Vec<[i32; 6]> {
    let [nx, _, nz] = map.world.dims();
    let h = map.world.heights();
    let n = land.land.n;
    if nx != nz || n == 0 || nx % n != 0 {
        return Vec::new();
    }
    let f = nx / n;
    let nat = natural_with(land, false);
    // the works' reach, metre cells
    let ni = n as i32;
    let mut near = vec![false; n * n];
    let mut by = |x0: i32, z0: i32, x1: i32, z1: i32| {
        for z in (z0 - STEP_WORKS_M).max(0)..(z1 + STEP_WORKS_M).min(ni) {
            for x in (x0 - STEP_WORKS_M).max(0)..(x1 + STEP_WORKS_M).min(ni) {
                near[(x + ni * z) as usize] = true;
            }
        }
    };
    for r in land.lots.iter().flat_map(|l| l.taken.iter()) {
        by(r[0], r[1], r[2], r[3]);
    }
    for s in &land.sites {
        let r = s.pad_r();
        by(s.x - r, s.z - r, s.x + r + 1, s.z + r + 1);
    }
    // (the city's blocks and streets are its own grid, geometric works by the rule: only its pads count there)
    for b in land.buildings.iter().filter(|_| land.lots.is_some()) {
        by(b.x0, b.z0, b.x0 + b.w, b.z0 + b.d);
    }
    let on_nat = |x: usize, z: usize| nat[x / f + n * (z / f)];
    let run_min = (GRID_STEP_M * f as f32).ceil() as usize + 1;
    // the ground flat this many columns each side (`STEP_FLAT_M`): a step between two flats, not one of a slope's
    let flat = ((STEP_FLAT_M * f as f32).round() as usize).max(2);
    let mut out = Vec::new();
    // `at(u, v)`: the height at column u across the boundaries, v along them; both ways of the grid
    for axis in 0..2 {
        let at = |u: usize, v: usize| if axis == 0 { h[u + nx * v] } else { h[v + nx * u] };
        let natural_at = |u: usize, v: usize| if axis == 0 { on_nat(u, v) } else { on_nat(v, u) };
        for u in flat..nx - flat - 1 {
            let mut run = 0;
            for v in 0..=nx {
                let step = v < nx && {
                    let (b, c) = (at(u, v), at(u + 1, v));
                    b.abs_diff(c) == 1 && (1..flat).all(|k| at(u - k, v) == b && at(u + 1 + k, v) == c) && natural_at(u, v) && natural_at(u + 1, v)
                };
                if step {
                    run += 1;
                } else {
                    if run >= run_min {
                        let (x, z) = if axis == 0 { (u, v - run) } else { (v - run, u) };
                        out.push([x as i32, z as i32, run as i32, axis, f as i32, i32::from(near[x / f + n * (z / f)])]);
                    }
                    run = 0;
                }
            }
        }
    }
    out
}

/// T5: the things on the roads' carriageways off the bridges ([`Quality::props_road`]).
/// T9 (phase 10): the trees in the way: on a road or beside one (1 m), within `tree_wall_m` of a building's walls
/// (before its windows and loopholes), within `tree_door_m` of its door.
#[must_use]
pub fn trees_in_the_way(land: &MapLand, q: &QualityCfg) -> Vec<[i32; 2]> {
    let n = land.land.n as i32;
    let road = |x: i32, z: i32| x >= 0 && z >= 0 && x < n && z < n && land.roads.mask.get((x + n * z) as usize).is_some_and(|&r| r != 0);
    land.trees
        .iter()
        .filter(|t| {
            let (x, z) = (t[0], t[1]);
            let on_road = (-1..=1).any(|dz| (-1..=1).any(|dx| road(x + dx, z + dz)));
            let by = |x0: i32, z0: i32, x1: i32, z1: i32| x >= x0 && z >= z0 && x < x1 && z < z1;
            let (w, d) = (q.tree_wall_m, q.tree_door_m);
            on_road
                || land.buildings.iter().any(|b| by(b.x0 - w, b.z0 - w, b.x0 + b.w + w, b.z0 + b.d + w) || by(b.door[0] - d, b.door[1] - d, b.door[0] + d + 1, b.door[1] + d + 1))
        })
        .copied()
        .collect()
}

/// T9 (phase 10): the woods' edges and which way they face. The trees' cells are blurred into a density (three
/// passes of 4 m, round); where it changes fastest is the woods' edge, and its gradient faces across it. Returns the
/// share of those edge cells facing 0, 45 or 90 degrees within `axis_tol_deg`, and the share a ground drawn with no
/// grid gives (`4 tol / 90`).
#[must_use]
pub fn wood_edges(land: &MapLand, q: &QualityCfg) -> [f32; 2] {
    let n = land.land.n;
    let tol = q.axis_tol_deg;
    let chance = (4.0 * tol / 90.0).min(1.0);
    if n < 3 || land.trees.is_empty() {
        return [0.0, chance];
    }
    let mut mask = vec![0.0f32; n * n];
    for t in &land.trees {
        if let Some(m) = mask.get_mut(t[0] as usize + n * t[1] as usize) {
            *m = 1.0;
        }
    }
    let d = super::trees::box_blur(&mask, n, 4, 3);
    let g: Vec<f32> = (0..n * n)
        .map(|i| {
            let (x, z) = (i % n, i / n);
            if x == 0 || z == 0 || x == n - 1 || z == n - 1 {
                return 0.0;
            }
            ((d[i + 1] - d[i - 1]) / 2.0).hypot((d[i + n] - d[i - n]) / 2.0)
        })
        .collect();
    let top = g.iter().copied().fold(0.0f32, f32::max);
    if top <= 0.0 {
        return [0.0, chance];
    }
    let (mut all, mut lined) = (0u32, 0u32);
    for z in 1..n - 1 {
        for x in 1..n - 1 {
            let i = x + n * z;
            // an edge: the density changing at a third of its fastest or more
            if g[i] < top / 3.0 {
                continue;
            }
            let a = ((d[i + n] - d[i - n]).atan2(d[i + 1] - d[i - 1])).to_degrees().rem_euclid(90.0);
            all += 1;
            let to_axis = a.min(90.0 - a);
            lined += u32::from(to_axis <= tol || (a - 45.0).abs() <= tol);
        }
    }
    [if all == 0 { 0.0 } else { lined as f32 / all as f32 }, chance]
}

/// T9 (phase 10), an observation: trees per thousand dry cells by quarter of the map's height, by slope band and by
/// nearness to water (within 12 m of it, the water's mask blurred, or farther); see [`Quality::tree_bands`].
#[must_use]
pub fn tree_bands(land: &MapLand) -> [f32; 10] {
    let l = &land.land;
    let n = l.n;
    let mut out = [0.0f32; 10];
    if n < 3 {
        return out;
    }
    let wet = |i: usize| l.wt[i] >= 0.0 && l.wt[i] > l.hf[i];
    let water: Vec<f32> = (0..n * n).map(|i| f32::from(wet(i))).collect();
    let near = super::trees::box_blur(&water, n, 4, 3);
    let mut tree = vec![false; n * n];
    for t in &land.trees {
        if let Some(c) = tree.get_mut(t[0] as usize + n * t[1] as usize) {
            *c = true;
        }
    }
    let (lo, hi) = (0..n * n).filter(|&i| !wet(i)).fold((f32::MAX, f32::MIN), |(a, b), i| (a.min(l.hf[i]), b.max(l.hf[i])));
    let mut cells = [0u32; 10];
    let mut trees = [0u32; 10];
    for z in 1..n - 1 {
        for x in 1..n - 1 {
            let i = x + n * z;
            if wet(i) || land.roads.mask.get(i).is_some_and(|&r| r != 0) {
                continue;
            }
            let hq = if hi > lo { (((l.hf[i] - lo) / (hi - lo)) * 4.0).min(3.0) as usize } else { 0 };
            let s = ((l.hf[i + 1] - l.hf[i - 1]) / 2.0).hypot((l.hf[i + n] - l.hf[i - n]) / 2.0);
            let sq = if s < 0.1 { 0 } else if s < 0.3 { 1 } else if s < 0.6 { 2 } else { 3 };
            let wq = if near[i] > 0.01 { 8 } else { 9 };
            for b in [hq, 4 + sq, wq] {
                cells[b] += 1;
                trees[b] += u32::from(tree[i]);
            }
        }
    }
    for b in 0..10 {
        out[b] = if cells[b] == 0 { 0.0 } else { trees[b] as f32 * 1000.0 / cells[b] as f32 };
    }
    out
}

/// T8 (phase 9): a straight pad edge longer than this (m) is a square plate's side.
pub const PAD_EDGE_M: i32 = 4;

/// T8 (phase 9): the straight edges of the levelled flats, `[x, z, len, side]` in metres (side 0..4: +x, -x, +z, -z),
/// read on the voxels' columns as the land is drawn (bilinear between the metre cells, [`super::columns`]). A flat is
/// the columns within half a voxel of a site's level joined to its pad's middle, or of a footprint's level joined to
/// the footprint (land at the same height beyond a slope is not the plate); the city's blocks are its own geometric
/// work, as for the grid steps, so there only the pads count. Its edge runs
/// where a flat column meets one that is not flat, nor on a road, under a building (a wall hides it) or water; a run
/// of such columns in one row of the grid, facing the same side, longer than [`PAD_EDGE_M`] is a square plate's side.
#[must_use]
pub fn pad_edge_runs(land: &MapLand, voxel_m: f32) -> Vec<[i32; 4]> {
    let l = &land.land;
    let n = l.n as i32;
    if n < 2 {
        return Vec::new();
    }
    let f = (1.0 / voxel_m).round().max(1.0) as i32;
    let nf = n * f;
    let tol = voxel_m * 0.5;
    let mut hidden = vec![false; (n * n) as usize];
    for (x0, z0, w, d) in land.buildings.iter().map(|b| (b.x0, b.z0, b.w, b.d)).chain(land.founds.iter().map(|f| (f.x0, f.z0, f.w, f.d))) {
        for z in z0.max(0)..(z0 + d).min(n) {
            for x in x0.max(0)..(x0 + w).min(n) {
                hidden[(x + n * z) as usize] = true;
            }
        }
    }
    // a column's metre cell is one an edge may face
    let open = |u: i32, v: i32| {
        let i = (u / f + n * (v / f)) as usize;
        !hidden[i] && land.roads.mask.get(i).is_none_or(|&r| r == 0) && !(l.wt[i] >= 0.0 && l.wt[i] > l.hf[i])
    };
    let height = |u: i32, v: i32| super::columns::ground_at(l, (u as f32 + 0.5) / f as f32, (v as f32 + 0.5) / f as f32);
    // each flat: its box and its level
    let mut flats: Vec<([i32; 4], f32)> = land
        .sites
        .iter()
        .map(|s| {
            let r = s.core_r() + 14;
            ([s.x - r, s.z - r, s.x + r + 1, s.z + r + 1], s.g as f32)
        })
        .collect();
    let seeds: Vec<[i32; 4]> = land.sites.iter().map(|s| [s.x - 1, s.z - 1, s.x + 2, s.z + 2]).collect();
    let mut seeds = seeds;
    if land.lots.is_some() {
        flats.extend(land.founds.iter().map(|q| ([q.x0 - 5, q.z0 - 5, q.x0 + q.w + 5, q.z0 + q.d + 5], q.g as f32)));
        seeds.extend(land.founds.iter().map(|q| [q.x0, q.z0, q.x0 + q.w, q.z0 + q.d]));
    }
    const SIDES: [(i32, i32); 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];
    let mut edge = vec![0u8; (nf * nf) as usize];
    for ((b, g), sd) in flats.iter().zip(&seeds) {
        let (u0, v0, u1, v1) = (b[0].max(0) * f, b[1].max(0) * f, b[2].min(n) * f, b[3].min(n) * f);
        if u0 >= u1 || v0 >= v1 {
            continue;
        }
        let w = (u1 - u0) as usize;
        let level: Vec<bool> = (v0..v1).flat_map(|v| (u0..u1).map(move |u| (u, v))).map(|(u, v)| (height(u, v) - g).abs() < tol).collect();
        // the plate: the level columns joined to the seed (the pad's middle, the footprint)
        let mut flat = vec![false; level.len()];
        let mut q = Vec::new();
        for v in (sd[1] * f).max(v0)..(sd[3] * f).min(v1) {
            for u in (sd[0] * f).max(u0)..(sd[2] * f).min(u1) {
                let k = (u - u0) as usize + w * (v - v0) as usize;
                if level[k] && !flat[k] {
                    flat[k] = true;
                    q.push((u, v));
                }
            }
        }
        while let Some((u, v)) = q.pop() {
            for (du, dv) in SIDES {
                let (uu, vv) = (u + du, v + dv);
                if uu < u0 || vv < v0 || uu >= u1 || vv >= v1 {
                    continue;
                }
                let k = (uu - u0) as usize + w * (vv - v0) as usize;
                if level[k] && !flat[k] {
                    flat[k] = true;
                    q.push((uu, vv));
                }
            }
        }
        let at = |u: i32, v: i32| u >= u0 && v >= v0 && u < u1 && v < v1 && flat[(u - u0) as usize + w * (v - v0) as usize];
        for v in v0..v1 {
            for u in u0..u1 {
                if !at(u, v) || !open(u, v) {
                    continue;
                }
                for (k, (du, dv)) in SIDES.into_iter().enumerate() {
                    let (uu, vv) = (u + du, v + dv);
                    if uu < u0 || vv < v0 || uu >= u1 || vv >= v1 || at(uu, vv) || !open(uu, vv) {
                        continue;
                    }
                    edge[(u + nf * v) as usize] |= 1 << k;
                }
            }
        }
    }
    let mut out = Vec::new();
    let run_min = PAD_EDGE_M * f;
    for (k, (du, _)) in SIDES.into_iter().enumerate() {
        // a side facing x runs along z, one facing z along x
        let along_v = du != 0;
        for a in 0..nf {
            let mut run = 0;
            for b in 0..=nf {
                let on = b < nf && {
                    let (u, v) = if along_v { (a, b) } else { (b, a) };
                    edge[(u + nf * v) as usize] & (1 << k) != 0
                };
                if on {
                    run += 1;
                } else {
                    if run > run_min {
                        let (u, v) = if along_v { (a, b - run) } else { (b - run, a) };
                        out.push([u / f, v / f, run / f, k as i32]);
                    }
                    run = 0;
                }
            }
        }
    }
    out
}

fn on_road(map: &VoxelMap, land: &MapLand) -> usize {
    road_things(map, land).len()
}

/// T5: where the things on the roads' carriageways off the bridges stand: a cell of each patch of road cells with
/// something solid between 0.25 and 1.5 m over the road in any of its columns (a ruin's rubble or a broken wall as
/// well as a wreck: T5, road revision), then each prop on a road cell. A place's pad, the raiders' wall
/// and a toll's barrier pole are not counted: the place's own ground and two obstacles laid there on purpose.
pub fn road_things(map: &VoxelMap, land: &MapLand) -> Vec<[i32; 2]> {
    let n = land.land.n;
    let mask = &land.roads.mask;
    if mask.len() != n * n {
        return Vec::new();
    }
    let on_bridge = |p: [f32; 2]| {
        land.bridges.iter().any(|b| {
            let ab = [b.b[0] - b.a[0], b.b[1] - b.a[1]];
            let t = (((p[0] - b.a[0]) * ab[0] + (p[1] - b.a[1]) * ab[1]) / (ab[0] * ab[0] + ab[1] * ab[1]).max(1e-6)).clamp(0.0, 1.0);
            (p[0] - b.a[0] - ab[0] * t).hypot(p[1] - b.a[1] - ab[1] * t) <= b.half_w + 1.0
        })
    };
    // a place's pad is its own ground, the raiders' wall across the road a declared obstacle
    let aside = |x: i32, z: i32| {
        land.sites.iter().any(|s| (x - s.x).abs() <= s.pad_r() && (z - s.z).abs() <= s.pad_r()) || land.first_wall.as_ref().is_some_and(|w| (x - w.at[0]).abs() <= 5 && (z - w.at[1]).abs() <= 5)
    };
    let per = (1.0 / map.voxel_m).round() as i32;
    let water = map.ids.water;
    // M2: a footbridge and a fallen bridge carry their path and track as a bridge carries its road
    let spans: Vec<([i32; 3], [i32; 3])> = map.zones.iter().filter(|z| z.name == "passerella" || z.name == "ponte crollato").map(|z| (z.lo, z.hi)).collect();
    let on_span = |x: i32, z: i32| spans.iter().any(|(lo, hi)| x * per + per > lo[0] && x * per < hi[0] && z * per + per > lo[2] && z * per < hi[2]);
    let hit: Vec<bool> = (0..n * n)
        .map(|i| {
            let (x, z) = ((i % n) as i32, (i / n) as i32);
            if mask[i] == 0 || on_bridge([x as f32 + 0.5, z as f32 + 0.5]) || on_span(x, z) {
                return false;
            }
            if aside(x, z) {
                return false;
            }
            // the foot of a step in the ground is no thing on the road
            let h = land.land.hf[i];
            let step = (-1..=1).any(|dz| (-1..=1).any(|dx| {
                let (a, b) = (x + dx, z + dz);
                a >= 0 && b >= 0 && (a as usize) < n && (b as usize) < n && land.land.hf[a as usize + n * b as usize] > h + 1.0
            }));
            if step {
                return false;
            }
            // each column from its own ground (the cell's slope lifts a column's road surface over the cell's mean)
            (0..per * per).any(|c| {
                let (vx, vz) = (x * per + c % per, z * per + c / per);
                let g = super::columns::ground_at(&land.land, (vx as f32 + 0.5) * map.voxel_m, (vz as f32 + 0.5) * map.voxel_m);
                let (y0, y1) = (((g + 0.25) / map.voxel_m).ceil() as i32, ((g + 1.5) / map.voxel_m) as i32);
                (y0..y1).any(|y| {
                    let m = map.world.get(vx, y, vz).0;
                    m != 0 && m != water
                })
            })
        })
        .collect();
    // the toll's sign beside its barrier pole is the checkpoint's, as the pole is (phase 8)
    let poles: Vec<[f64; 3]> = land.props.iter().filter(|p| p.kind == PropKind::Barrier).map(|p| p.at).collect();
    let toll_sign = |p: &&super::plot::Prop| p.kind == PropKind::Sign && poles.iter().any(|b| (b[0] - p.at[0]).hypot(b[2] - p.at[2]) <= 12.0);
    let props = land.props.iter().filter(|p| {
        let (x, z) = (p.at[0].floor() as i64, p.at[2].floor() as i64);
        p.kind != PropKind::Barrier && !toll_sign(p) && x >= 0 && z >= 0 && (x as usize) < n && (z as usize) < n && mask[x as usize + n * z as usize] != 0 && !on_bridge([p.at[0] as f32, p.at[2] as f32]) && !aside(x as i32, z as i32)
    });
    let mut out: Vec<[i32; 2]> = super::checks::patch_cells(n, &hit).iter().map(|&i| [(i % n) as i32, (i / n) as i32]).collect();
    out.extend(props.map(|p| [p.at[0].floor() as i32, p.at[2].floor() as i32]));
    out
}

/// Metric 15: of the natural cells sloping more than `slope_min` (metres a metre), the share whose slope faces an axis within
/// `axis_tol_deg`, and the share facing an axis or a diagonal. Ground made with no grid gives about `2 tol / 90` and
/// `4 tol / 90`; terraces, square skirts and straight scarps give more.
#[must_use]
pub fn straightness(land: &MapLand, q: &QualityCfg, nat: &[bool]) -> (f32, f32) {
    let l = &land.land;
    let n = l.n;
    let tol = q.axis_tol_deg;
    // the heights blurred over a few metres first: a curved cliff drawn in 1 m steps faces the axes cell by cell, the
    // shape the eye reads is the blurred one's
    let r = q.blur_m.max(0.0) as i32;
    let mut hb = l.hf.clone();
    for _ in 0..2 {
        let src = hb.clone();
        for z in 0..n as i32 {
            for x in 0..n as i32 {
                let (mut s, mut c) = (0.0, 0.0);
                for dz in -r..=r {
                    for dx in -r..=r {
                        let (xx, zz) = (x + dx, z + dz);
                        if xx >= 0 && zz >= 0 && xx < n as i32 && zz < n as i32 {
                            s += src[(xx + n as i32 * zz) as usize];
                            c += 1.0;
                        }
                    }
                }
                hb[(x + n as i32 * z) as usize] = s / c;
            }
        }
    }
    let (mut all, mut ax, mut dg) = (0u32, 0u32, 0u32);
    for z in 1..n - 1 {
        for x in 1..n - 1 {
            let i = x + n * z;
            if !nat[i] || (l.wt[i] >= 0.0 && l.hf[i] < l.wt[i]) {
                continue;
            }
            let gx = (hb[i + 1] - hb[i - 1]) / 2.0;
            let gz = (hb[i + n] - hb[i - n]) / 2.0;
            if gx.hypot(gz) < q.slope_min {
                continue;
            }
            let a = gz.atan2(gx).to_degrees().rem_euclid(90.0);
            all += 1;
            let to_axis = a.min(90.0 - a);
            ax += u32::from(to_axis <= tol);
            dg += u32::from(to_axis <= tol || (a - 45.0).abs() <= tol);
        }
    }
    if all == 0 {
        return (0.0, 0.0);
    }
    (ax as f32 / all as f32, dg as f32 / all as f32)
}

pub fn floating(m: &VoxelMap, lo: [i32; 3], hi: [i32; 3]) -> usize {
    let w = &m.world;
    let [nx, ny, nz] = w.dims();
    let lo = [(lo[0] - 1).max(0), (lo[1] - 1).max(0), (lo[2] - 1).max(0)];
    let hi = [(hi[0] + 1).min(nx as i32), (hi[1] + 1).min(ny as i32), (hi[2] + 1).min(nz as i32)];
    if (0..3).any(|k| hi[k] <= lo[k]) {
        return 0;
    }
    let s = [(hi[0] - lo[0]) as usize, (hi[1] - lo[1]) as usize, (hi[2] - lo[2]) as usize];
    let idx = |x: i32, y: i32, z: i32| (x - lo[0]) as usize + s[0] * ((z - lo[2]) as usize + s[2] * (y - lo[1]) as usize);
    let built = |x: i32, y: i32, z: i32| w.kind(w.get(x, y, z).0) == VoxelKind::Built;
    let mut seen = vec![false; s[0] * s[1] * s[2]];
    let mut q = VecDeque::new();
    for y in lo[1]..hi[1] {
        for z in lo[2]..hi[2] {
            for x in lo[0]..hi[0] {
                if !built(x, y, z) {
                    continue;
                }
                let side = x == lo[0] || x == hi[0] - 1 || z == lo[2] || z == hi[2] - 1;
                let ground = [(0, -1, 0), (1, 0, 0), (-1, 0, 0), (0, 0, 1), (0, 0, -1), (0, 1, 0)]
                    .iter()
                    .any(|&(dx, dy, dz)| w.kind(w.get(x + dx, y + dy, z + dz).0) == VoxelKind::Natural);
                if side || ground || y == 0 {
                    seen[idx(x, y, z)] = true;
                    q.push_back((x, y, z));
                }
            }
        }
    }
    while let Some((x, y, z)) = q.pop_front() {
        for (dx, dy, dz) in [(1, 0, 0), (-1, 0, 0), (0, 1, 0), (0, -1, 0), (0, 0, 1), (0, 0, -1)] {
            let (a, b, c) = (x + dx, y + dy, z + dz);
            if a < lo[0] || b < lo[1] || c < lo[2] || a >= hi[0] || b >= hi[1] || c >= hi[2] {
                continue;
            }
            let i = idx(a, b, c);
            if !seen[i] && built(a, b, c) {
                seen[i] = true;
                q.push_back((a, b, c));
            }
        }
    }
    let mut n = 0;
    for y in lo[1]..hi[1] {
        for z in lo[2]..hi[2] {
            for x in lo[0]..hi[0] {
                if built(x, y, z) && !seen[idx(x, y, z)] {
                    n += 1;
                }
            }
        }
    }
    n
}

/// 1 on the cells of the 1 m grid (`n` a side) the buildings stand on.
pub fn building_mask(n: usize, bld: &[Building]) -> Vec<u8> {
    let mut m = vec![0u8; n * n];
    for b in bld {
        for z in b.z0.max(0)..(b.z0 + b.d).min(n as i32) {
            for x in b.x0.max(0)..(b.x0 + b.w).min(n as i32) {
                m[x as usize + n * z as usize] = 1;
            }
        }
    }
    m
}

/// 1 on the given cells of the 1 m grid (`n` a side), the ones off it left out.
pub fn cell_mask(n: usize, cells: &[[i32; 2]]) -> Vec<u8> {
    let mut m = vec![0u8; n * n];
    for &[x, z] in cells {
        if (0..n as i32).contains(&x) && (0..n as i32).contains(&z) {
            m[x as usize + n * z as usize] = 1;
        }
    }
    m
}

/// Measures a generated map. The first of `hulls` is the one whose reach and routes are measured; all of them for
/// hull down. `tac` is the tactical map's rules (`[world] tac_*`). A map with no start or no exit site (the test map)
/// measures as not reached.
pub fn measure(map: &VoxelMap, land: &MapLand, path: &PathCfg, q: &QualityCfg, hulls: &[Hull], tac: &TacRules) -> Quality {
    let g = NavGrid::from_map(map, path);
    let n = g.n[0].min(g.n[1]);
    let gr = Ground { g: &g, p: path, n, slopes: false };
    let cell = g.cell_m;
    let site = |k: &[SiteKind]| land.sites.iter().find(|s| k.contains(&s.kind)).copied();
    let start = site(&[SiteKind::Start]);
    let exit = site(&[SiteKind::Exit, SiteKind::Fortress]);
    let to_cell = |x: i32, z: i32| IVec2::new(((x as f32 + 0.5) / cell) as i32, ((z as f32 + 0.5) / cell) as i32);
    let near_standable = |c: IVec2| g.nearest_standable(c, 6, path).unwrap_or(c);
    let (sc, ec) = match (start, exit) {
        (Some(s), Some(e)) => (Some(near_standable(to_cell(s.x, s.z))), Some(near_standable(to_cell(e.x, e.z)))),
        _ => (None, None),
    };
    let none = || vec![u32::MAX; n * n];
    // 1. on foot
    let foot = sc.map_or_else(none, |s| gr.flood(s, |a, b| gr.foot_step(a, b)));
    let way = ec.map(|e| way_back(&gr, &foot, e)).unwrap_or_default();
    let reach_foot = !way.is_empty();
    let route_m = way.windows(2).map(|w| (w[1] - w[0]).as_vec2().length() * cell).sum();
    // 1. by the hull
    let first = hulls.first();
    let (hok, hcl) = first.map_or_else(|| (vec![false; n * n], vec![0.0; n * n]), |h| hull_cells(&gr, h));
    let hull_at = |c: IVec2| {
        // the hull's centre nearest the site (a pad's middle may hold a building or a ring of posts)
        let mut best: Option<(i32, IVec2)> = None;
        for dz in -12..=12 {
            for dx in -12..=12 {
                let p = c + IVec2::new(dx, dz);
                if gr.inside(p) && hok[gr.i(p)] && best.is_none_or(|(d, _)| dx * dx + dz * dz < d) {
                    best = Some((dx * dx + dz * dz, p));
                }
            }
        }
        best.map(|b| b.1)
    };
    let (hs, he) = (sc.and_then(hull_at), ec.and_then(hull_at));
    let hull_d = match (first, hs) {
        (Some(h), Some(s)) => gr.flood(s, |a, b| hok[gr.i(b)] && (g.top[gr.i(b)] - g.top[gr.i(a)]).abs() <= h.step_m),
        _ => none(),
    };
    let reach_hull = he.is_some_and(|e| hull_d[gr.i(e)] != u32::MAX);
    // 1. each hull by its own ford
    let hull_reach: Vec<(String, bool)> = hulls
        .iter()
        .map(|h| {
            let (ok, _) = hull_cells(&gr, h);
            let near = |c: IVec2| {
                let mut best: Option<(i32, IVec2)> = None;
                for dz in -12..=12 {
                    for dx in -12..=12 {
                        let p = c + IVec2::new(dx, dz);
                        if gr.inside(p) && ok[gr.i(p)] && best.is_none_or(|(d, _)| dx * dx + dz * dz < d) {
                            best = Some((dx * dx + dz * dz, p));
                        }
                    }
                }
                best.map(|b| b.1)
            };
            let got = match (sc.and_then(near), ec.and_then(near)) {
                (Some(a), Some(b)) => gr.flood(a, |p, q| ok[gr.i(q)] && (g.top[gr.i(q)] - g.top[gr.i(p)]).abs() <= h.step_m)[gr.i(b)] != u32::MAX,
                _ => false,
            };
            (h.id.clone(), got)
        })
        .collect();
    // 2. water
    let ln = land.land.n;
    let bld = building_mask(ln, &land.buildings);
    let wet = |i: usize| land.land.wt[i] > land.land.hf[i] + 0.05;
    let built_wet = (0..ln * ln).filter(|&i| bld[i] != 0 && wet(i)).count();
    // 3. cover
    let covered: Vec<bool> = (0..n * n).map(|i| g.standable(gr.c(i), path) && g.cover_at(gr.c(i), None, path) > 0).collect();
    let dry = (0..n * n).filter(|&i| g.standable(gr.c(i), path)).count().max(1);
    let cover_all = covered.iter().filter(|c| **c).count() as f32 / dry as f32;
    let to_cover = clearance(n, &covered);
    let cover_way = if way.is_empty() { 0.0 } else { way.iter().filter(|c| to_cover[gr.i(**c)] * cell <= q.move_m).count() as f32 / way.len() as f32 };
    // 4. disjoint routes for the hull, on the coarse grid
    let k = (q.routes_m as f32 / cell).round().max(1.0) as usize;
    let m = n.div_ceil(k);
    let coarse = |c: IVec2| (c.x as usize / k) + m * (c.y as usize / k);
    let (mut open_n, mut all_n) = (vec![0usize; m * m], vec![0usize; m * m]);
    for i in 0..n * n {
        let kk = coarse(gr.c(i));
        all_n[kk] += 1;
        open_n[kk] += usize::from(hok[i] && hull_d[i] != u32::MAX);
    }
    let open: Vec<bool> = (0..m * m).map(|kk| open_n[kk] > 0 && open_n[kk] as f32 >= all_n[kk] as f32 * q.coarse_open).collect();
    let link = |a: usize, b: usize| {
        // a hull cell of one beside a hull cell of the other, across their shared side
        let (ax, az, bx, bz) = (a % m, a / m, b % m, b / m);
        if ax != bx {
            let x0 = ax.max(bx) * k;
            x0 < n && (az * k..((az + 1) * k).min(n)).any(|z| hok[x0 - 1 + n * z] && hok[x0 + n * z])
        } else {
            let z0 = az.max(bz) * k;
            z0 < n && (ax * k..((ax + 1) * k).min(n)).any(|x| hok[x + n * (z0 - 1)] && hok[x + n * z0])
        }
    };
    let ends = |c: Option<IVec2>| -> Vec<usize> {
        let Some(c) = c else { return Vec::new() };
        let r = (q.ends_m / (k as f32 * cell)).ceil() as i32;
        let cc = c / k as i32;
        let mut v = Vec::new();
        for dz in -r..=r {
            for dx in -r..=r {
                let p = cc + IVec2::new(dx, dz);
                if p.x >= 0 && p.y >= 0 && (p.x as usize) < m && (p.y as usize) < m {
                    v.push(p.x as usize + m * p.y as usize);
                }
            }
        }
        v
    };
    let disjoint = if reach_hull { disjoint_routes(m, &open, link, &ends(hs), &ends(he), 8) } else { 0 };
    // 5. chokepoints
    let bottleneck_m = match (hs, he) {
        (Some(a), Some(b)) if reach_hull => 2.0 * widest_way(&gr, &hok, &hcl, a, b),
        _ => 0.0,
    };
    let trees = cell_mask(ln, &land.trees);
    let camps: Vec<([f32; 2], f32)> = land.sites.iter().filter(|s| s.kind == SiteKind::Camp).map(|s| ([s.x as f32, s.z as f32], 10.0)).collect();
    let pt = |s: Option<super::plot::Site>| s.map_or([0.0, 0.0], |s| [s.x as f32 + 0.5, s.z as f32 + 0.5]);
    let tinp = TacInput { n: ln, hf: &land.land.hf, wt: &land.land.wt, bld: &bld, trees: &trees, road: &land.roads.mask, road_paths: &land.roads.paths, start: pt(start), exit: pt(exit), camps: &camps, tier: 1 };
    let tmap = tacmap::build(&tinp, tac, map.seed);
    let choke_min_m = tmap.chokes.iter().map(|c| c[2]).fold(f32::INFINITY, f32::min);
    // 6. dead ground
    let view_c = q.view_m / cell;
    let dead_ground = match ec {
        Some(e) if !way.is_empty() => {
            way.iter().filter(|c| (**c - e).as_vec2().length() > view_c || !gr.sees(e, q.eye_m, **c, q.target_m)).count() as f32 / way.len() as f32
        }
        _ => 0.0,
    };
    // 7. high ground
    let overlooks_seeing = tmap
        .overlooks
        .iter()
        .filter(|o| {
            let c = IVec2::new((o.x / cell) as i32, (o.z / cell) as i32);
            !way.is_empty()
                && gr.inside(c)
                && way.iter().filter(|w| (**w - c).as_vec2().length() <= view_c && gr.sees(c, q.eye_m, **w, q.target_m)).count() as f32
                    >= q.high_see * way.len() as f32
        })
        .count();
    // 8. hull down to the defender at the exit
    let hull_down = hulls
        .iter()
        .map(|h| {
            let Some(e) = ec else { return (h.id.clone(), 0) };
            let (ok, _) = hull_cells(&gr, h);
            let (dmin, dmax) = (q.hull_d_min_m / cell, q.hull_d_max_m / cell);
            let mut cnt = 0;
            for z in (0..n).step_by(2) {
                for x in (0..n).step_by(2) {
                    let c = IVec2::new(x as i32, z as i32);
                    let d = (c - e).as_vec2().length();
                    if d >= dmin && d <= dmax && ok[gr.i(c)] && !gr.sees(e, q.eye_m, c, q.hull_low_m) && gr.sees(e, q.eye_m, c, h.height_m) {
                        cnt += 1;
                    }
                }
            }
            (h.id.clone(), cnt)
        })
        .collect();
    // 9. the ways into the exit's site: arcs of the ring round it reached on foot
    let (site_ways, site_open) = match (exit, ec) {
        (Some(s), Some(e)) => {
            let r = (s.pad_r() as f32 + q.ring_m) / cell;
            let steps = (std::f32::consts::TAU * r).ceil().max(8.0) as usize;
            let on: Vec<bool> = (0..steps)
                .map(|j| {
                    let a = j as f32 / steps as f32 * std::f32::consts::TAU;
                    let c = (e.as_vec2() + Vec2::splat(0.5) + Vec2::from_angle(a) * r).floor().as_ivec2();
                    gr.inside(c) && foot[gr.i(c)] != u32::MAX
                })
                .collect();
            let min_len = (q.ring_min_m / cell).ceil() as usize;
            let open = on.iter().filter(|o| **o).count() as f32 / steps as f32;
            let ways = match on.iter().position(|o| !*o) {
                None => 1,
                Some(gap) => {
                    // the arcs, counted from a gap so none is cut in two
                    let (mut arcs, mut run) = (0, 0);
                    for j in 1..=steps {
                        if on[(gap + j) % steps] {
                            run += 1;
                        } else {
                            arcs += usize::from(run >= min_len);
                            run = 0;
                        }
                    }
                    arcs
                }
            };
            (ways, open)
        }
        _ => (0, 0.0),
    };
    // 11. occupancy
    let cm = q.coarse_m.max(1);
    let om = ln.div_ceil(cm);
    let mut dryh: Vec<f32> = (0..ln * ln).filter(|&i| !wet(i)).map(|i| land.land.hf[i]).collect();
    dryh.sort_by(f32::total_cmp);
    let high = dryh.get(((dryh.len() as f32 * q.high_q) as usize).min(dryh.len().saturating_sub(1))).copied().unwrap_or(f32::MAX);
    let mut occ = vec![OCC_PLAIN; om * om];
    for cz in 0..om {
        for cx in 0..om {
            let (mut c, mut w, mut b, mut t, mut r, mut h) = (0.0f32, 0.0, 0.0, 0.0, 0.0, 0.0);
            for z in cz * cm..((cz + 1) * cm).min(ln) {
                for x in cx * cm..((cx + 1) * cm).min(ln) {
                    let i = x + ln * z;
                    c += 1.0;
                    w += f32::from(u8::from(wet(i)));
                    b += f32::from(bld[i]);
                    t += f32::from(trees[i]);
                    r += f32::from(u8::from(land.roads.mask[i] != 0));
                    h += land.land.hf[i];
                }
            }
            occ[cx + om * cz] = if w >= 0.5 * c {
                OCC_WATER
            } else if b >= 0.12 * c {
                OCC_BUILT
            } else if r >= 0.15 * c {
                OCC_ROAD
            } else if t >= 2.0 {
                OCC_TREES
            } else if h / c >= high {
                OCC_HIGH
            } else {
                OCC_PLAIN
            };
        }
    }
    // 14. valid layout
    let floating_n = map.zones.iter().map(|z| floating(map, z.lo, z.hi)).sum();
    let straight = straightness(land, q, &natural(land));
    let checks = super::checks::run(land, q);
    let props_wet = land.props.iter().filter(|p| map.ground_at(p.at[0] as f32, p.at[2] as f32).is_some_and(|s| s.water_m > path.ford_m)).count();
    let steps = grid_step_runs(map, land);
    Quality {
        seed: map.seed,
        spec: land.land.spec.line(),
        biome: land.land.spec.biome.as_ref().map_or_else(|| "-".to_owned(), |b| b.id.clone()),
        side_m: ln,
        reach_foot,
        reach_hull,
        route_m,
        built_wet,
        rivers: usize::from(!land.land.river.is_empty()),
        fords: land.land.fords.len(),
        ford_cells: land.roads.ford_cells,
        lakes: land.land.lakes.len(),
        streams: land.land.streams.len(),
        bridges: land.bridges.len(),
        stream_wet: {
            let all: Vec<usize> = land.land.streams.iter().flat_map(|s| s.cells.iter().map(|c| c[0] as usize + ln * c[1] as usize)).collect();
            if all.is_empty() { 1.0 } else { all.iter().filter(|&&i| wet(i)).count() as f32 / all.len() as f32 }
        },
        crossings: land.land.crossings.len(),
        hull_fords: hulls.iter().map(|h| (h.id.clone(), land.land.crossings.iter().filter(|c| c.bridge || h.swims || c.depth_m < h.deep_m).count())).collect(),
        hull_reach,
        ponds: land.basins.ponds as usize,
        cover_way,
        cover_all,
        disjoint,
        bottleneck_m,
        chokes: tmap.chokes.len(),
        choke_min_m: if choke_min_m.is_finite() { choke_min_m } else { 0.0 },
        dead_ground,
        overlooks: tmap.overlooks.len(),
        overlooks_seeing,
        hull_down,
        site_ways,
        site_open,
        buildings: land.buildings.len(),
        layout: land.land.spec.layout.as_ref().map_or("wild", |l| l.id.as_str()).to_owned(),
        city_flat: city_flat(&land.land),
        upper_buildings: land.buildings.iter().filter(|b| b.floors > 1).count(),
        upper_reached: 0,
        occ,
        occ_side: om,
        gen_ms: map.gen_ms,
        floating: floating_n,
        props_wet,
        props_road: on_road(map, land),
        road_walls: {
            let cells: std::collections::HashSet<usize> = land.land.road_walls.iter().map(|w| w.0).filter(|&i| land.roads.mask.get(i).is_some_and(|m| *m == 0)).collect();
            cells.len()
        },
        grid_steps: steps.iter().filter(|r| r[5] == 1).count(),
        grid_steps_land: steps.iter().filter(|r| r[5] == 0).count(),
        founds_over: land.founds.iter().filter(|f| f.over && !f.site).count(),
        founds_over_sites: land.founds.iter().filter(|f| f.over && f.site).count(),
        found_hollows: land.found_hollows[1],
        found_hollows_seen: land.found_hollows[0],
        found_hollows_under: land.found_hollows[2],
        pad_edges: pad_edge_runs(land, map.voxel_m).len(),
        trees_in_way: trees_in_the_way(land, q).len(),
        wood_axis: wood_edges(land, q),
        tree_bands: tree_bands(land),
        ruin_events: land.ruin_events,
        axis_slope: straight.0,
        axis_diag: straight.1,
        checks,
    }
}

/// Metric 11, how different two maps are: the share of the coarse cells whose class differs (0 the same, 1 all different),
/// on the part both maps cover.
pub fn variety(a: &Quality, b: &Quality) -> f32 {
    let s = a.occ_side.min(b.occ_side);
    if s == 0 {
        return 0.0;
    }
    let diff = (0..s * s).filter(|&i| a.occ[i % s + a.occ_side * (i / s)] != b.occ[i % s + b.occ_side * (i / s)]).count();
    diff as f32 / (s * s) as f32
}

/// The hulls to measure, light first (the command tank's own): their height from `armour.<id>.hull_height_m`, their
/// ford and whether they swim from `hull.<id>` (`deep_water_m`, `swims`: the director's decision 6, crate::systems::hull),
/// the rest from the drive's `[tank]` rules.
pub fn hulls(cfg: &crate::config::GameConfig, content: &crate::content::data::Content) -> Vec<Hull> {
    ["light", "apc", "mbt"]
        .iter()
        .filter_map(|id| {
            let h = content.entry("armour", id)?.num("hull_height_m")? as f32;
            let def = crate::systems::hull::HullDef::from_content(content, id).ok()?;
            Some(Hull { id: (*id).to_owned(), height_m: h, step_m: cfg.tank.step_max_m, deep_m: def.deep_water_m, swims: def.swims, half_width_m: cfg.tank.half_width_m, grade_max: 0.0 })
        })
        .collect()
}

/// T6 (director, 6 December 2026): how level a city's districts are (see [`Quality::city_flat`]): the districts each
/// a connected set of the cells [`super::relief::city_district`] marks, at least a city lot's worth (240 cells), the
/// cells under water or within `CITY_WATER_M` of it left out.
#[must_use]
pub fn city_flat(l: &super::relief::Relief) -> [f32; 3] {
    const CITY_WATER_M: i32 = 6;
    const LOT_CELLS: usize = 240;
    if l.spec.layout.as_ref().is_none_or(|x| x.id != "city") {
        return [0.0; 3];
    }
    let n = l.n;
    let ni = n as i32;
    let wet = |i: usize| l.wt[i] >= 0.0 && l.wt[i] > l.hf[i];
    let near_water: Vec<bool> = (0..n * n)
        .map(|i| {
            let (x, z) = ((i % n) as i32, (i / n) as i32);
            (-CITY_WATER_M..=CITY_WATER_M).any(|dz| (-CITY_WATER_M..=CITY_WATER_M).any(|dx| {
                let (xx, zz) = (x + dx, z + dz);
                xx >= 0 && zz >= 0 && xx < ni && zz < ni && wet(xx as usize + n * zz as usize)
            }))
        })
        .collect();
    let core: Vec<bool> = (0..n * n).map(|i| super::relief::city_district((i % n) as i32, (i / n) as i32, l.ns)).collect();
    let mut seen = vec![false; n * n];
    let (mut slope_sum, mut cells, mut worst, mut districts) = (0.0f64, 0usize, 0.0f32, 0.0f32);
    for s in 0..n * n {
        if !core[s] || seen[s] {
            continue;
        }
        seen[s] = true;
        let (mut stack, mut part) = (vec![s], Vec::new());
        while let Some(i) = stack.pop() {
            part.push(i);
            let (x, z) = ((i % n) as i32, (i / n) as i32);
            for (dx, dz) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
                let (xx, zz) = (x + dx, z + dz);
                if xx >= 0 && zz >= 0 && xx < ni && zz < ni {
                    let j = xx as usize + n * zz as usize;
                    if core[j] && !seen[j] {
                        seen[j] = true;
                        stack.push(j);
                    }
                }
            }
        }
        if part.len() < LOT_CELLS {
            continue;
        }
        let mut hs: Vec<f32> = Vec::new();
        for &i in &part {
            let (x, z) = (i % n, i / n);
            if near_water[i] || x == 0 || z == 0 || x + 1 >= n || z + 1 >= n {
                continue;
            }
            hs.push(l.hf[i]);
            let g = (l.hf[i + 1] - l.hf[i - 1]).hypot(l.hf[i + n] - l.hf[i - n]) / 2.0;
            slope_sum += f64::from(g);
            cells += 1;
        }
        if hs.len() < LOT_CELLS {
            continue;
        }
        hs.sort_by(f32::total_cmp);
        let at = |p: f32| hs[((hs.len() - 1) as f32 * p) as usize];
        worst = worst.max(at(0.98) - at(0.02));
        districts += 1.0;
    }
    let slope = if cells == 0 { 0.0 } else { (slope_sum / cells as f64 * 100.0) as f32 };
    [slope, worst, districts]
}

/// The map of the `k`-th sample of a report: biomes, layouts and shapes in turn, a campaign sector's sites (1-3 camps,
/// 0-3 wrecks, the factions in turn and one sector in six with none), so a few dozen samples cover every kind of map.
/// The map type is drawn first and the geography after it (design/terrain-rules.md T1, T2). Its seed is `1000 + k`.
pub fn sample(m: &super::geography::MapCfg, factions: &[String], k: u32) -> (u32, super::geography::MapPick) {
    use super::geography::{MapPick, SectorSites};
    let ku = k as usize;
    let biome = &m.biome[ku % m.biome.len().max(1)].id;
    let layout = &m.layout[(ku / m.biome.len().max(1)) % m.layout.len().max(1)].id;
    let shape = ["open", "open", "valley", "basin"][(ku / 2) % 4];
    let mut pick = MapPick::from_ids(Some(biome), Some(layout), None, Some(shape), None).expect("the sample's ids are the data's");
    pick.camps = Some(1 + k % 3);
    let faction = (ku % 6 != 5 && !factions.is_empty()).then(|| factions[ku % factions.len()].clone());
    pick.sector = Some(SectorSites { outposts: 0, wrecks: k % 4, patrol_k: 0.7, fin: false, faction, ruins: false });
    (1000 + k, pick)
}

/// The report of a set of measures, in Markdown (Italian, as the project's reports): the summary of each metric over
/// the maps, the variety within each biome, then one row per map.
pub fn report(qs: &[Quality]) -> String {
    use std::fmt::Write;
    let n = qs.len().max(1) as f64;
    let stat = |f: &dyn Fn(&Quality) -> f64| {
        let v: Vec<f64> = qs.iter().map(f).collect();
        let mean = v.iter().sum::<f64>() / n;
        let lo = v.iter().copied().fold(f64::INFINITY, f64::min);
        let hi = v.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        let mut s = v.clone();
        s.sort_by(f64::total_cmp);
        let med = s.get(s.len() / 2).copied().unwrap_or(0.0);
        (mean, med, lo, hi)
    };
    let mut o = String::new();
    let _ = writeln!(o, "| N. | Metrica | Media | Mediana | Min | Max |");
    let _ = writeln!(o, "|---|---|---|---|---|---|");
    let ids: Vec<String> = qs.first().map(|q| q.hull_down.iter().map(|h| h.0.clone()).collect()).unwrap_or_default();
    let mut row = |num: &str, name: &str, f: &dyn Fn(&Quality) -> f64| {
        let (a, b, c, d) = stat(f);
        let _ = writeln!(o, "| {num} | {name} | {a:.2} | {b:.2} | {c:.2} | {d:.2} |");
    };
    row("1", "raggiunta a piedi (quota)", &|q| f64::from(u8::from(q.reach_foot)));
    row("1", "raggiunta dallo scafo leggero (quota)", &|q| f64::from(u8::from(q.reach_hull)));
    row("1", "via a piedi (m)", &|q| f64::from(q.route_m));
    row("2", "celle di edifici in acqua", &|q| q.built_wet as f64);
    row("2", "fiumi", &|q| q.rivers as f64);
    row("2", "guadi (punti sul fiume)", &|q| q.fords as f64);
    row("2", "celle di strada sotto l'acqua", &|q| f64::from(q.ford_cells));
    row("2", "laghi", &|q| q.lakes as f64);
    row("2", "stagni", &|q| q.ponds as f64);
    row("2", "affluenti", &|q| q.streams as f64);
    row("2", "ponti", &|q| q.bridges as f64);
    row("2", "letto degli affluenti con acqua (quota)", &|q| f64::from(q.stream_wet));
    row("2", "attraversamenti (guadi del fiume e tratti bassi)", &|q| q.crossings as f64);
    for (j, id) in ids.iter().enumerate() {
        row("2", &format!("attraversamenti utili, {id}"), &|q| q.hull_fords.get(j).map_or(0.0, |h| h.1 as f64));
    }
    for (j, id) in ids.iter().enumerate() {
        row("1", &format!("raggiunta, {id} (quota)"), &|q| q.hull_reach.get(j).map_or(0.0, |h| f64::from(u8::from(h.1))));
    }
    row("3", "via con copertura a una mossa (quota)", &|q| f64::from(q.cover_way));
    row("3", "celle asciutte con copertura (quota)", &|q| f64::from(q.cover_all));
    row("4", "percorsi disgiunti per lo scafo", &|q| f64::from(q.disjoint));
    row("5", "strozzatura della via più larga (m)", &|q| f64::from(q.bottleneck_m));
    row("5", "strozzature sulle strade (tacmap)", &|q| q.chokes as f64);
    row("5", "strozzatura più stretta sulle strade (m)", &|q| f64::from(q.choke_min_m));
    row("6", "terreno morto sulla via (quota)", &|q| f64::from(q.dead_ground));
    row("7", "posti alti (tacmap)", &|q| q.overlooks as f64);
    row("7", "posti alti che vedono la via", &|q| q.overlooks_seeing as f64);
    for (j, id) in ids.iter().enumerate() {
        row("8", &format!("celle scafo nascosto, {id}"), &|q| q.hull_down.get(j).map_or(0.0, |h| h.1 as f64));
    }
    row("9", "accessi al sito d'uscita (archi)", &|q| q.site_ways as f64);
    row("9", "anello del sito raggiunto (quota)", &|q| f64::from(q.site_open));
    row("10", "edifici abitabili", &|q| q.buildings as f64);
    row("10", "edifici a più piani", &|q| q.upper_buildings as f64);
    row("10", "piani alti raggiunti", &|q| q.upper_reached as f64);
    row("12", "tempo di generazione (ms)", &|q| q.gen_ms);
    row("14", "voxel costruiti sospesi", &|q| q.floating as f64);
    row("14", "oggetti in acqua", &|q| q.props_wet as f64);
    row("T5", "oggetti sulla carreggiata (anche rovine e macerie)", &|q| q.props_road as f64);
    row("T4", "muri di sostegno delle strade principali (m)", &|q| q.road_walls as f64);
    row("15", "pendii naturali in asse (quota; senza griglia 0,17)", &|q| f64::from(q.axis_slope));
    row("15", "pendii naturali in asse o a 45° (quota; senza griglia 0,33)", &|q| f64::from(q.axis_diag));
    row("T5", "tratti di strada in acqua", &|q| q.checks.wet_stretches as f64);
    row("T5", "... sotto un ponte", &|q| q.checks.wet_bridged as f64);
    row("T5", "... con un guado dichiarato sull'asse", &|q| q.checks.wet_declared as f64);
    row("T5", "... con il solo guado scavato dalla strada", &|q| q.checks.wet_bare as f64);
    row("T5", "celle di quei tratti", &|q| q.checks.wet_bare_cells as f64);
    row("T5", "tratti del tronco in acqua senza ponte", &|q| q.checks.trunk_unbridged as f64);
    row("T5", "celle di strada in acqua senza ponte né guado sull'asse", &|q| q.checks.road_wet_cells as f64);
    row("T4", "nodi di grado uno che non sono destinazioni", &|q| q.checks.dead_ends as f64);
    row("T4", "luoghi da raggiungere", &|q| q.checks.dests as f64);
    row("T4", "... fuori dalla rete della partenza", &|q| q.checks.dests_off as f64);
    row("T4", "tratti sopra la pendenza della loro classe", &|q| q.checks.steep_runs as f64);
    row("T4", "coppie di strade parallele (meno di 15 m per più di 30 m)", &|q| q.checks.parallel_pairs as f64);
    row("T4", "tronco fallito o senza ponte (fase fallita)", &|q| f64::from(q.checks.trunk_failed));
    row("T4", "strade principali: svolte per km", &|q| f64::from(q.checks.main_turns_km));
    row("T4", "strade principali: quota di lunghezza a 0° o 90°", &|q| f64::from(q.checks.main_axis_share));
    row("T4", "altre strade: cambi di curvatura bruschi per km", &|q| f64::from(q.checks.bends_abrupt_km));
    row("T4", "archi sotto il raggio minimo, strade principali", &|q| q.checks.arcs_tight[0] as f64);
    row("T4", "... altre strade", &|q| q.checks.arcs_tight[1] as f64);
    row("T4", "incroci non a T o a croce (sotto 60°)", &|q| q.checks.junctions_acute as f64);
    row("T4", "rami scartati (nessuna via)", &|q| f64::from(q.checks.branches_failed));
    row("T4", "metri del tronco sopra la sua pendenza", &|q| f64::from(q.checks.steep_trunk_m));
    row("T4", "metri delle altre strade sopra la loro", &|q| f64::from(q.checks.steep_branch_m));
    row("T4", "pendenza massima del tronco", &|q| f64::from(q.checks.grade_max[0]));
    row("T4", "pendenza massima delle altre strade", &|q| f64::from(q.checks.grade_max[1]));
    row("T4", "tratto più lungo sopra il 6 % (m)", &|q| f64::from(q.checks.over_short_m));
    row("T5", "ponti", &|q| q.checks.bridges as f64);
    row("T5", "guadi delle strade", &|q| q.checks.road_fords as f64);
    row("T3", "celle d'acqua più alte del terreno vicino", &|q| q.checks.water_standing as f64);
    row("T5", "... fuori dall'asse di una strada", &|q| q.checks.bridges_off_axis as f64);
    row("T5", "capi di strada laterali a un ponte", &|q| q.checks.bridge_side_ends as f64);
    row("T5", "incroci entro un modulo dalla testa di un ponte", &|q| q.checks.head_junctions as f64);
    row("T5", "incroci in acqua o entro un modulo dalle sponde", &|q| q.checks.water_junctions as f64);
    row("T5", "guadi obliqui oltre 22,5°", &|q| q.checks.fords_skew as f64);
    row("T7", "edifici fuori dalle zone costruite", &|q| q.checks.buildings_off_lots as f64);
    row("T7", "lotti che toccano una strada o un altro lotto", &|q| q.checks.lots_touching as f64);
    row("T7", "fasce sotto i 4 m", &|q| q.checks.strips_narrow as f64);
    row("T7", "gradini di un voxel allineati alla griglia per più di 4 m fuori dalle opere, entro 12 m da esse", &|q| q.grid_steps as f64);
    row("T1", "... gli stessi sul terreno aperto, oltre 12 m dalle opere (curve di livello in asse)", &|q| q.grid_steps_land as f64);
    row("T8", "impronte oltre i limiti di scavo o di basamento (fuori dai luoghi)", &|q| q.founds_over as f64);
    row("T8", "... quelle degli edifici dei luoghi, sulla piazzola", &|q| q.founds_over_sites as f64);
    row("T8", "conche chiuse nuove dopo le fondazioni, rimaste sul terreno aperto", &|q| f64::from(q.found_hollows));
    row("T8", "... trovate e colmate", &|q| f64::from(q.found_hollows_seen));
    row("T8", "... rimaste sotto un edificio o una strada (pavimento pochi cm sotto il terreno)", &|q| f64::from(q.found_hollows_under));
    row("T8", "bordi di piazzola dritti più lunghi di 4 m", &|q| q.pad_edges as f64);
    for (k, name) in ["rovine per evento: bombardate", "... bruciate", "... crollate", "... abbandonate"].into_iter().enumerate() {
        row("T9", name, &move |q| f64::from(q.ruin_events[k]));
    }
    row("T9", "alberi su strade, davanti a porte o feritoie", &|q| q.trees_in_way as f64);
    row("T9", "contorni del bosco allineati a 0°, 45° o 90° (quota)", &|q| f64::from(q.wood_axis[0]));
    row("T9", "... la quota di un terreno senza griglia", &|q| f64::from(q.wood_axis[1]));
    for (k, name) in ["alberi per mille celle, quota nel primo quarto (bassa)", "... secondo quarto", "... terzo quarto", "... ultimo quarto (alta)", "... pendenza sotto il 10 %", "... pendenza 10-30 %", "... pendenza 30-60 %", "... pendenza oltre il 60 %", "... entro circa 12 m dall'acqua", "... più lontano dall'acqua"].into_iter().enumerate() {
        row("T9", name, &move |q| f64::from(q.tree_bands[k]));
    }
    row("P4", "spalle di ponte senza un modulo diritto oltre", &|q| q.checks.head_bent as f64);
    row("T5", "capi di strada laterali a un guado", &|q| q.checks.ford_side_ends as f64);
    row("T3", "celle di riva naturale", &|q| q.checks.bank_cells as f64);
    row("T3", "... sopra il tetto di pendenza (quota)", &|q| if q.checks.bank_cells == 0 { 0.0 } else { q.checks.bank_steep as f64 / q.checks.bank_cells as f64 });
    row("T3", "pendenza delle rive, 95° percentile", &|q| f64::from(q.checks.bank_p95));
    row("T1", "conche chiuse non dichiarate", &|q| q.checks.pits as f64);
    row("T1", "celle delle conche", &|q| q.checks.pit_cells as f64);
    row("T1", "conca più profonda (m)", &|q| f64::from(q.checks.pit_max_m));
    row("T1", "fase 3: conche della natura riempite", &|q| f64::from(q.checks.drained[0]));
    row("T1", "fase 3: ... aperte da una gola", &|q| f64::from(q.checks.drained[1]));
    row("T1", "fase 3: ... dichiarate stagni", &|q| f64::from(q.checks.drained[2]));
    row("T6", "luoghi esclusi per veto: posti candidati, pendenza oltre T8", &|q| f64::from(q.checks.places.vetoed_slope));
    row("T6", "... posti candidati, altro (acqua, pareti, bordo, distanze)", &|q| f64::from(q.checks.places.vetoed_other));
    row("T6", "... luoghi lasciati fuori (ogni posto escluso)", &|q| f64::from(q.checks.places.left_out));
    row("T6", "luoghi su pendenza oltre i limiti di T8", &|q| f64::from(q.checks.places.steep));
    row("T1", "celle di scarpata naturale", &|q| q.checks.scarp_cells as f64);
    row("T1", "... col bordo in asse con la griglia (quota; a caso 0,13)", &|q| f64::from(q.checks.scarp_axis));
    row("T1", "... col bordo rettilineo (quota)", &|q| f64::from(q.checks.scarp_straight));
    row("T1", "... a piombo, oltre 2 m in un metro (quota)", &|q| f64::from(q.checks.scarp_plumb));
    for (j, by) in super::checks::PIT_BY.iter().enumerate() {
        row("T1", &format!("conche vicino a: {by}"), &|q| q.checks.pits_by[j] as f64);
    }
    // T1.2: the rock walls' inner edge, over the maps that have them
    for (shape, name) in [(super::geography::Shape::Basin, "conca"), (super::geography::Shape::Valley, "valle")] {
        let of: Vec<&Quality> = qs.iter().filter(|q| q.checks.rim_d.len() > 1 && q.checks.rim_shape == shape.id()).collect();
        if !of.is_empty() {
            let m = of.len() as f64;
            let stray = of.iter().map(|q| f64::from(q.checks.rim_stray)).sum::<f64>() / m;
            let low = of.iter().map(|q| q.checks.rim_stray).fold(f32::INFINITY, f32::min);
            let open = of.iter().map(|q| f64::from(q.checks.rim_open)).sum::<f64>() / m;
            let fig = if shape == super::geography::Shape::Basin { "dal cerchio che meglio lo segue" } else { "dalle rette che meglio lo seguono" };
            let _ = writeln!(o, "\nT1.2, pareti della {name} ({} mappe): il bordo interno, smussato, si scosta {fig} di {:.3} in media (minimo {:.3}), quota del bordo oltre la mappa {:.2}.", of.len(), stray, low, open);
        }
    }
    let _ = writeln!(o, "\n**T11. Mappe con almeno un'osservazione** (il tasso di scarto se la soglia fosse zero):\n");
    let _ = writeln!(o, "| Verifica | Mappe | Quota |");
    let _ = writeln!(o, "|---|---|---|");
    for (j, name) in super::checks::FLAGS.iter().enumerate() {
        let k = qs.iter().filter(|q| q.checks.flags()[j]).count();
        let _ = writeln!(o, "| {name} | {k} | {:.2} |", k as f64 / n);
    }
    let any = qs.iter().filter(|q| q.checks.flags().iter().any(|f| *f)).count();
    let _ = writeln!(o, "| **almeno una** | {any} | {:.2} |", any as f64 / n);
    // T6 (director, 6 December 2026): the cities on level ground, and the buildings by layout and map type
    let cities: Vec<&Quality> = qs.iter().filter(|q| q.city_flat[2] > 0.0).collect();
    if !cities.is_empty() {
        let m = cities.len() as f64;
        let mean = |k: usize| cities.iter().map(|q| f64::from(q.city_flat[k])).sum::<f64>() / m;
        let max = |k: usize| cities.iter().map(|q| q.city_flat[k]).fold(0.0f32, f32::max);
        let _ = writeln!(o, "\n**T6. Le città** ({} mappe, {:.1} quartieri in media): pendenza media del terreno dei quartieri {:.2} % (la peggiore {:.2} %), dislivello del quartiere peggiore {:.2} m in media (il massimo {:.2} m), fuori dall'acqua e dalle sue rive.", cities.len(), mean(2), mean(0), max(0), mean(1), max(1));
    }
    let _ = writeln!(o, "\n**T6. Edifici abitabili per disposizione e tipo di mappa** (osservazione):\n");
    let _ = writeln!(o, "| Disposizione | Tipo | Mappe | Media | Mediana | Min | Max |");
    let _ = writeln!(o, "|---|---|---|---|---|---|---|");
    let mut groups: Vec<(&str, &str)> = qs.iter().map(|q| (q.layout.as_str(), q.checks.kind.as_str())).collect();
    groups.sort_unstable();
    groups.dedup();
    for (lay, kind) in groups {
        let mut b: Vec<usize> = qs.iter().filter(|q| q.layout == lay && q.checks.kind == kind).map(|q| q.buildings).collect();
        b.sort_unstable();
        let mean = b.iter().sum::<usize>() as f64 / b.len().max(1) as f64;
        let _ = writeln!(o, "| {lay} | {kind} | {} | {mean:.1} | {} | {} | {} |", b.len(), b[b.len() / 2], b[0], b[b.len() - 1]);
    }
    let _ = writeln!(o, "\n**T2. I tipi di mappa e la loro acqua** (fiume / laghi / ruscelli / nessuna):\n");
    let _ = writeln!(o, "| Tipo | Mappe | Fiume | Laghi | Ruscelli | Nessuna |");
    let _ = writeln!(o, "|---|---|---|---|---|---|");
    let mut kinds: Vec<&str> = qs.iter().map(|q| q.checks.kind.as_str()).collect();
    kinds.sort_unstable();
    kinds.dedup();
    for k in &kinds {
        let of: Vec<&Quality> = qs.iter().filter(|q| q.checks.kind == *k).collect();
        let w = |x: &str| of.iter().filter(|q| q.checks.water == x).count();
        let _ = writeln!(o, "| {k} | {} | {} | {} | {} | {} |", of.len(), w("fiume"), w("laghi"), w("ruscelli"), w("nessuna"));
    }
    let _ = writeln!(o, "\nTipi usciti: {} ({}).", kinds.iter().filter(|k| **k != "-").count(), kinds.join(", "));
    let _ = writeln!(o, "\n**11. Varietà** (quota di celle da {} m di classe diversa, media sulle coppie dello stesso bioma):\n", qs.first().map_or(0, |q| q.side_m / q.occ_side.max(1)));
    let _ = writeln!(o, "| Bioma | Mappe | Varietà media | Min | Max |");
    let _ = writeln!(o, "|---|---|---|---|---|");
    let mut biomes: Vec<&str> = qs.iter().map(|q| q.biome.as_str()).collect();
    biomes.sort_unstable();
    biomes.dedup();
    for b in biomes {
        let of: Vec<&Quality> = qs.iter().filter(|q| q.biome == b).collect();
        let mut v = Vec::new();
        for i in 0..of.len() {
            for j in i + 1..of.len() {
                v.push(variety(of[i], of[j]));
            }
        }
        if v.is_empty() {
            let _ = writeln!(o, "| {b} | {} | - | - | - |", of.len());
            continue;
        }
        let mean = v.iter().sum::<f32>() / v.len() as f32;
        let lo = v.iter().copied().fold(f32::INFINITY, f32::min);
        let hi = v.iter().copied().fold(f32::NEG_INFINITY, f32::max);
        let _ = writeln!(o, "| {b} | {} | {mean:.2} | {lo:.2} | {hi:.2} |", of.len());
    }
    let _ = writeln!(o, "\n**T11 per mappa** (dove: la prima cella di ogni osservazione, x,z in metri)\n");
    let _ = writeln!(o, "| Seme | Mappa | Tipo, acqua | In acqua nudi | Tronco senza ponte | Celle in acqua | Grado uno | Luoghi fuori | Ripido tratti, tronco/altre m | Parallele | Ponti fuori asse | Laterali ai ponti | Rive ripide | Conche | Dove |");
    let _ = writeln!(o, "|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|");
    for q in qs {
        let c = &q.checks;
        let at = |v: &[[i32; 2]]| v.iter().take(4).map(|p| format!("{},{}", p[0], p[1])).collect::<Vec<_>>().join(" ");
        let mut dove = Vec::new();
        if !c.wet_bare_at.is_empty() {
            dove.push(format!("acqua {}", at(&c.wet_bare_at)));
        }
        if !c.dead_end_at.is_empty() {
            dove.push(format!("grado uno {}", at(&c.dead_end_at)));
        }
        if !c.parallel_at.is_empty() {
            dove.push(format!("parallele {}", at(&c.parallel_at)));
        }
        if !c.pit_at.is_empty() {
            dove.push(format!("conche {}", at(&c.pit_at)));
        }
        let _ = writeln!(
            o,
            "| {} | {} | {}, {} | {} | {} | {} | {} | {}/{} | {}, {:.0}/{:.0} | {} | {}/{} | {} | {:.2} | {} | {} |",
            q.seed,
            q.spec,
            c.kind,
            c.water,
            c.wet_bare,
            c.trunk_unbridged,
            c.road_wet_cells,
            c.dead_ends,
            c.dests_off,
            c.dests,
            c.steep_runs,
            c.steep_trunk_m,
            c.steep_branch_m,
            c.parallel_pairs,
            c.bridges_off_axis,
            c.bridges,
            c.bridge_side_ends,
            if c.bank_cells == 0 { 0.0 } else { c.bank_steep as f32 / c.bank_cells as f32 },
            c.pits,
            dove.join("; ")
        );
    }
    let _ = writeln!(o, "\n**Per mappa**\n");
    let _ = writeln!(o, "| Seme | Mappa | Lato | Piedi | Scafo | Via m | Cop. via | Disg. | Strozz. m | Morto | Alti/vedono | Scafo nasc. | Accessi | Edifici | In acqua | Affl./attrav. | ms | Sospesi |");
    let _ = writeln!(o, "|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|");
    for q in qs {
        let hd: Vec<String> = q.hull_down.iter().map(|h| h.1.to_string()).collect();
        let _ = writeln!(
            o,
            "| {} | {} | {} | {} | {} | {:.0} | {:.2} | {} | {:.1} | {:.2} | {}/{} | {} | {} | {} | {} | {}/{} | {:.0} | {} |",
            q.seed,
            q.spec,
            q.side_m,
            if q.reach_foot { "sì" } else { "**no**" },
            if q.reach_hull { "sì" } else { "**no**" },
            q.route_m,
            q.cover_way,
            q.disjoint,
            q.bottleneck_m,
            q.dead_ground,
            q.overlooks,
            q.overlooks_seeing,
            hd.join("/"),
            q.site_ways,
            q.buildings,
            q.built_wet,
            q.streams,
            q.crossings,
            q.gen_ms,
            q.floating
        );
    }
    o
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clearance_counts_cells_to_the_nearest_blocked_one() {
        // a 5x5 grid blocked in its middle
        let mut b = vec![false; 25];
        b[12] = true;
        let d = clearance(5, &b);
        assert_eq!(d[12], 0.0);
        assert_eq!(d[13], 1.0);
        assert!((d[18] - std::f32::consts::SQRT_2).abs() < 1e-5);
        assert_eq!(d[14], 2.0);
    }

    #[test]
    fn two_corridors_make_two_disjoint_routes_and_one_makes_one() {
        // a 5x5 coarse grid: from the left column to the right one, two rows open (1 and 3), then one (2)
        let m = 5;
        let src: Vec<usize> = (0..m).map(|z| m * z).collect();
        let dst: Vec<usize> = (0..m).map(|z| m - 1 + m * z).collect();
        let two: Vec<bool> = (0..m * m).map(|k| k % m == 0 || k % m == m - 1 || k / m == 1 || k / m == 3).collect();
        assert_eq!(disjoint_routes(m, &two, |_, _| true, &src, &dst, 8), 2);
        let one: Vec<bool> = (0..m * m).map(|k| k % m == 0 || k % m == m - 1 || k / m == 2).collect();
        assert_eq!(disjoint_routes(m, &one, |_, _| true, &src, &dst, 8), 1);
    }
}

/// The side of the footprint [`gates`] stamps for a prop, metres (the obstacles' own sizes are in data/: a stand-in).
const GATE_PROP_M: f32 = 1.5;

/// The hard gates of a stage (step M1 of reports/Mappe tattiche modulari procedurali.md), what [`gates`] finds.
#[derive(Clone, Debug, PartialEq)]
pub struct Gates {
    /// The hull reaches the exit from the start.
    pub hull_reach: bool,
    /// For each cut given, whether the hull still reaches the exit with that stretch closed (a bridge fallen, a ford
    /// held): two crossings that stand for each other.
    pub hull_without: Vec<bool>,
    /// Whether the hull still reaches the exit with every cut closed at once (M2: a footbridge or a fallen bridge
    /// carries no hull, so with the road's bridges and the ford closed it stays on its bank).
    pub hull_without_all: bool,
    /// For each goal given, whether a man reaches it on foot from the start.
    pub foot_goals: Vec<bool>,
    /// The longest stretch of the way on foot from the start to the exit with no cover within `move_m`, metres.
    pub open_run_m: f32,
    /// Where that stretch begins and ends, metres.
    pub open_run_at: [f32; 4],
    /// The things standing on a carriageway ([`road_things`]), the retaining walls of a road cut down a terrace apart.
    pub on_road: usize,
}

impl Gates {
    /// What fails, in words (empty: the stage passes): the hull's way, each crossing that does not stand for the
    /// other, each goal not reached on foot, an open stretch longer than `open_max_m`, a thing on a road.
    pub fn failures(&self, open_max_m: f32) -> Vec<String> {
        let mut v = Vec::new();
        if !self.hull_reach {
            v.push("il carro non arriva all'uscita".to_string());
        }
        for (k, ok) in self.hull_without.iter().enumerate() {
            if !ok {
                v.push(format!("senza l'attraversamento {k} il carro non arriva all'uscita"));
            }
        }
        for (k, ok) in self.foot_goals.iter().enumerate() {
            if !ok {
                v.push(format!("l'obiettivo {k} non si raggiunge a piedi"));
            }
        }
        if self.open_run_m > open_max_m {
            v.push(format!("{:.0} m allo scoperto sul cammino", self.open_run_m));
        }
        if self.on_road > 0 {
            v.push(format!("{} cose sulla carreggiata", self.on_road));
        }
        v
    }
}

/// The soldiers' grid the gates measure: the map's, with what the game stamps on it (src/systems/trees.rs,
/// obstacles.rs, bushes.rs).
fn gate_grid(map: &VoxelMap, land: &MapLand, path: &PathCfg) -> NavGrid {
    let mut g = NavGrid::from_map(map, path);
    // what the game stamps on the soldiers' grid (src/systems/trees.rs, obstacles.rs): the trunks hard cover, the
    // props drawn as models (wrecks, hay, hedgehogs, sandbags) as a light cover a metre and a half wide
    for t in &land.trees {
        g.stamp(Vec2::new(t[0] as f32 + 0.5, t[1] as f32 + 0.5), Vec2::splat(0.9), 0.0, crate::systems::trees::TRUNK_M, 2);
    }
    for p in &land.props {
        g.stamp(Vec2::new(p.at[0] as f32, p.at[2] as f32), Vec2::splat(GATE_PROP_M), p.yaw as f32, 1.0, 1);
    }
    // the bushes hide a man (src/systems/bushes.rs) but stop no bullet: stamped no higher than the ground, so the open
    // stretch does not count them as cover (a cover must rise `cover_min_m` over the feet)
    for b in &land.bushes {
        g.stamp(Vec2::new(b[0] as f32 + 0.5, b[1] as f32 + 0.5), Vec2::splat(0.9), 0.0, 0.0, 1);
    }
    g
}

/// Step M2, group 4: whether a man and the hull each reach every point of `to` (metres) from the start, on the gates'
/// grid ([`gates`]): a point is reached when its ground within `r_m` is (a hill's top, a ridge's crest, a quarry's
/// floor), so the slopes round it do not count. `[on foot, the hull]` for each point.
pub fn tops(map: &VoxelMap, land: &MapLand, path: &PathCfg, hull: &Hull, to: &[[f32; 2]], r_m: f32) -> Vec<[bool; 2]> {
    let g = gate_grid(map, land, path);
    let n = g.n[0].min(g.n[1]);
    let gr = Ground { g: &g, p: path, n, slopes: true };
    let cell = g.cell_m;
    let to_cell = |x: f32, z: f32| IVec2::new((x / cell) as i32, (z / cell) as i32);
    let Some(sc) = land.sites.iter().find(|s| s.kind == SiteKind::Start).and_then(|s| g.nearest_standable(to_cell(s.x as f32 + 0.5, s.z as f32 + 0.5), 8, path)) else {
        return vec![[false, false]; to.len()];
    };
    let foot = gr.flood(sc, |a, b| gr.foot_step(a, b));
    let (hok, _) = hull_cells(&gr, hull);
    let mut hs = None;
    'find: for k in 0..=12i32 {
        for dz in -k..=k {
            for dx in -k..=k {
                let p = sc + IVec2::new(dx, dz);
                if (dx.abs() == k || dz.abs() == k) && gr.inside(p) && hok[gr.i(p)] {
                    hs = Some(p);
                    break 'find;
                }
            }
        }
    }
    let hullf = hs.map_or_else(|| vec![u32::MAX; n * n], |h| gr.flood(h, |p, r| hok[gr.i(r)] && (g.top[gr.i(r)] - g.top[gr.i(p)]).abs() <= hull.step_m));
    let r = (r_m / cell).ceil() as i32;
    to.iter()
        .map(|p| {
            let c = to_cell(p[0], p[1]);
            let near = |f: &[u32]| (-r..=r).any(|dz| (-r..=r).any(|dx| dx * dx + dz * dz <= r * r && gr.inside(c + IVec2::new(dx, dz)) && f[gr.i(c + IVec2::new(dx, dz))] != u32::MAX));
            [near(&foot), near(&hullf)]
        })
        .collect()
}

/// The hard gates of a stage: the hull's way from the start to the exit, and again with each of `cuts` closed (a
/// segment `[ax, az, bx, bz, r]`, metres: the cells within `r` of it stop the hull); each of `goals` (metres) reached
/// on foot from the start (the ground within `q.move_m` of it); the longest open stretch of the way on foot (no covered cell within `q.move_m`); the things
/// on the roads.
pub fn gates(map: &VoxelMap, land: &MapLand, path: &PathCfg, q: &QualityCfg, hull: &Hull, cuts: &[[f32; 5]], goals: &[[f32; 2]]) -> Gates {
    let g = gate_grid(map, land, path);
    let n = g.n[0].min(g.n[1]);
    let gr = Ground { g: &g, p: path, n, slopes: true };
    let cell = g.cell_m;
    let to_cell = |x: f32, z: f32| IVec2::new((x / cell) as i32, (z / cell) as i32);
    let site = |k: SiteKind| land.sites.iter().find(|s| s.kind == k).map(|s| to_cell(s.x as f32 + 0.5, s.z as f32 + 0.5));
    let stand = |c: IVec2| g.nearest_standable(c, 8, path);
    let (sc, ec) = (site(SiteKind::Start).and_then(stand), site(SiteKind::Exit).and_then(stand));
    // the hull, whole and with each cut closed
    let (hok, _) = hull_cells(&gr, hull);
    let near_hull = |ok: &[bool], c: IVec2| {
        let mut best: Option<(i32, IVec2)> = None;
        for dz in -12..=12 {
            for dx in -12..=12 {
                let p = c + IVec2::new(dx, dz);
                if gr.inside(p) && ok[gr.i(p)] && best.is_none_or(|(d, _)| dx * dx + dz * dz < d) {
                    best = Some((dx * dx + dz * dz, p));
                }
            }
        }
        best.map(|b| b.1)
    };
    let reach = |ok: &[bool]| match (sc.and_then(|c| near_hull(ok, c)), ec.and_then(|c| near_hull(ok, c))) {
        (Some(a), Some(b)) => gr.flood(a, |p, r| ok[gr.i(r)] && (g.top[gr.i(r)] - g.top[gr.i(p)]).abs() <= hull.step_m)[gr.i(b)] != u32::MAX,
        _ => false,
    };
    let hull_reach = reach(&hok);
    let hull_without = cuts
        .iter()
        .map(|s| {
            let (a, b) = (Vec2::new(s[0], s[1]), Vec2::new(s[2], s[3]));
            let ok: Vec<bool> = (0..n * n)
                .map(|i| {
                    let p = (gr.c(i).as_vec2() + Vec2::splat(0.5)) * cell;
                    let ab = b - a;
                    let t = ((p - a).dot(ab) / ab.length_squared().max(1e-6)).clamp(0.0, 1.0);
                    hok[i] && p.distance(a + ab * t) > s[4]
                })
                .collect();
            reach(&ok)
        })
        .collect();
    let hull_without_all = {
        let ok: Vec<bool> = (0..n * n)
            .map(|i| {
                let p = (gr.c(i).as_vec2() + Vec2::splat(0.5)) * cell;
                hok[i]
                    && cuts.iter().all(|s| {
                        let (a, b) = (Vec2::new(s[0], s[1]), Vec2::new(s[2], s[3]));
                        let ab = b - a;
                        let t = ((p - a).dot(ab) / ab.length_squared().max(1e-6)).clamp(0.0, 1.0);
                        p.distance(a + ab * t) > s[4]
                    })
            })
            .collect();
        reach(&ok)
    };
    // on foot: the goals, and the open stretches of the way to the exit
    let foot = sc.map_or_else(|| vec![u32::MAX; n * n], |s| gr.flood(s, |a, b| gr.foot_step(a, b)));
    // a goal is reached when a man reaches the ground within `move_m` of it (its middle may be a roof or a yard)
    let r = (q.move_m / cell).ceil() as i32;
    let foot_goals = goals
        .iter()
        .map(|p| {
            let c = to_cell(p[0], p[1]);
            (-r..=r).any(|dz| (-r..=r).any(|dx| dx * dx + dz * dz <= r * r && gr.inside(c + IVec2::new(dx, dz)) && foot[gr.i(c + IVec2::new(dx, dz))] != u32::MAX))
        })
        .collect();
    let way = ec.map(|e| way_back(&gr, &foot, e)).unwrap_or_default();
    let covered: Vec<bool> = (0..n * n).map(|i| g.standable(gr.c(i), path) && g.cover_at(gr.c(i), None, path) > 0).collect();
    let to_cover = clearance(n, &covered);
    let (mut run, mut open_run_m, mut from, mut open_run_at) = (0.0_f32, 0.0_f32, IVec2::ZERO, [0.0_f32; 4]);
    for w in way.windows(2) {
        if to_cover[gr.i(w[1])] * cell <= q.move_m {
            run = 0.0;
        } else {
            if run == 0.0 {
                from = w[0];
            }
            run += (w[1] - w[0]).as_vec2().length() * cell;
            if run > open_run_m {
                open_run_m = run;
                open_run_at = [from.x as f32 * cell, from.y as f32 * cell, w[1].x as f32 * cell, w[1].y as f32 * cell];
            }
        }
    }
    if way.is_empty() && ec.is_some() {
        open_run_m = f32::INFINITY;
    }
    // a road cut down a terrace keeps its retaining wall by its edge: no thing on it
    let ln = land.land.n;
    let by_step = |c: &[i32; 2]| {
        let h = land.land.hf[c[0] as usize + ln * c[1] as usize];
        (-2..=2).any(|dz: i32| {
            (-2..=2).any(|dx: i32| {
                let (x, z) = (c[0] + dx, c[1] + dz);
                x >= 0 && z >= 0 && (x as usize) < ln && (z as usize) < ln && (land.land.hf[x as usize + ln * z as usize] - h).abs() > 0.9
            })
        })
    };
    let on_road = road_things(map, land).iter().filter(|c| !by_step(c)).count();
    Gates { hull_reach, hull_without, hull_without_all, foot_goals, open_run_m, open_run_at, on_road }
}
