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

use bevy::math::{Vec2, Vec3};
use serde::{Deserialize, Serialize};

use super::{
    fine::fm,
    house::{self, House, Lived, Roof},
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
    /// M1: the impianti's weights, «Altura fortificata», «Salita al passo» and «Gola e diga» ...
    pub layouts: Vec<f64>,
    /// ... or the one every seed takes ([`ALTURA`], [`PASS`], [`DAM`]; for the tests and `--layout`).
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
    /// «Gola e diga» (M7): the gorge's floor under the valley's level, metres ...
    pub gorge_d_m: [f32; 2],
    /// ... its half width ...
    pub gorge_half_m: [f32; 2],
    /// ... its floor's length ...
    pub gorge_len_m: [f32; 2],
    /// ... and its ends' grade (the road's ramps down into it and out).
    pub gorge_ramp: f32,
    /// The lake's floor over the gorge's, metres (M7: 15-25).
    pub dam_drop_m: [f32; 2],
    /// The lake's radius ...
    pub lake_r_m: [f32; 2],
    /// ... and its depth at the dam, metres.
    pub lake_d_m: f32,
    /// The dam's thickness, whole metres (the water's 1 m cells: a thinner wall lets it through).
    pub dam_w_m: f32,
    /// The sluice gate at the dam's foot: its width and height, metres, in a niche 1 m deep in the dam's face.
    pub gate_w_m: f32,
    /// See `gate_w_m`.
    pub gate_h_m: f32,
    /// The ledge at the dam's foot, metres wide (where the engineers set their charge).
    pub ledge_m: f32,
    /// The flood must leave the camp under this much water, metres, or the stage is built again (M7).
    pub flood_camp_m: f32,
    /// The gate gives way when this share of its steel is gone (S4: the lake's push does the rest).
    pub gate_breach: f32,
    /// «Altopiano a gradoni» (M1): how many terraces over the valley ...
    #[serde(default = "steps_default")]
    pub steps: [usize; 2],
    /// ... each this much over the one below, metres ...
    #[serde(default = "step_h_default")]
    pub step_h_m: [f32; 2],
    /// ... their rims from this share of the stage's depth to this one ...
    #[serde(default = "steps_at_default")]
    pub steps_at: [f32; 2],
    /// ... and no less and no more than this rise in all, metres.
    #[serde(default = "step_rise_default")]
    pub step_rise_m: [f32; 2],
    /// The road's ramp up each face starts and ends this far inside its region, metres.
    #[serde(default = "ramp_default")]
    pub ramp_m: f32,
    /// Stone herders' houses on the middle terraces (M8).
    #[serde(default = "malghe_default")]
    pub malghe: u32,
    /// S6: rockslides marked on a stage at most ...
    #[serde(default)]
    pub slides: usize,
    /// ... the road's one where the slope stands this much over the road within 18 m, metres ...
    #[serde(default = "slide_drop_default")]
    pub slide_drop_m: f32,
    /// ... this wide, metres.
    #[serde(default = "slide_w_default")]
    pub slide_w_m: f32,
}

fn slide_drop_default() -> f32 {
    4.0
}
fn slide_w_default() -> f32 {
    9.0
}

/// A rockslide's mark (S6): the slope it tears from (`top`), where it comes to rest (`foot`), its width, metres, and
/// whether it falls on a road (else on a shoulder's scree, on whoever climbs it).
#[derive(Clone, Debug, PartialEq)]
pub struct SlideMark {
    pub top: Vec2,
    pub foot: Vec2,
    pub w: f32,
    pub road: bool,
}

/// The rockslides of a mountain stage (S6), from its plan and its ground `hf` (`n` metres a side): over each road's
/// climb, the first point about its middle with the slope `slide_drop_m` over it within 18 m off the road (the slide
/// falls on the road), then on the shoulder's scree, from near its rim to past its foot; `slides` at most.
pub fn slide_marks(lay: &Layout, m: &Mount, hf: &[f32], n: usize, mc: &MountCfg) -> Vec<SlideMark> {
    let mut out = Vec::new();
    if mc.slides == 0 {
        return out;
    }
    let h = |p: Vec2| hf[(p.x.max(0.0) as usize).min(n - 1) + n * (p.y.max(0.0) as usize).min(n - 1)];
    let inside = |p: Vec2| p.x > 4.0 && p.y > 4.0 && p.x < n as f32 - 4.0 && p.y < n as f32 - 4.0;
    if let Some(w) = lay.ways.first() {
        let off_road = |q: Vec2| w.pts.iter().all(|r| r.distance(q) > 6.0);
        let climbs: Vec<(usize, usize)> = if m.benches.is_empty() { vec![m.climb] } else { m.benches.iter().map(|b| b.climb).collect() };
        'climbs: for (c0, c1) in climbs {
            if c1 <= c0 + 8 || c1 >= w.pts.len() {
                continue;
            }
            for f in [0.5f32, 0.4, 0.6, 0.3, 0.7] {
                let k = c0 + ((c1 - c0) as f32 * f) as usize;
                let (p, d) = (w.pts[k], (w.pts[k + 1] - w.pts[k.saturating_sub(1)]).normalize_or(Vec2::X));
                for side in [1.0f32, -1.0] {
                    for dist in 8..=18 {
                        let q = p + d.perp() * side * dist as f32;
                        if inside(q) && off_road(q) && h(q) - h(p) >= mc.slide_drop_m {
                            out.push(SlideMark { top: q, foot: p, w: mc.slide_w_m, road: true });
                            break 'climbs;
                        }
                    }
                }
            }
        }
    }
    // the shoulder's scree: its middle column
    let cols: Vec<usize> = (0..n).filter(|&x| m.sector.get(x) == Some(&SHOULDER)).collect();
    if out.len() < mc.slides && !cols.is_empty() {
        let x = cols[cols.len() / 2];
        let top = Vec2::new(x as f32 + 0.5, m.rim[x] - m.run[x] * 0.2);
        let foot = Vec2::new(x as f32 + 0.5, m.rim[x] - m.run[x] - 5.0);
        if inside(top) && inside(foot) && h(top) - h(foot) >= mc.slide_drop_m {
            out.push(SlideMark { top, foot, w: mc.slide_w_m, road: false });
        }
    }
    out.truncate(mc.slides);
    out
}

/// The world's top solid voxel over column (x, z), or -1 (water is not solid).
pub fn col_top(world: &super::brickmap::VoxelWorld, x: i32, z: i32, water: u8) -> i32 {
    let [nx, ny, nz] = world.dims().map(|v| v as i32);
    if x < 0 || z < 0 || x >= nx || z >= nz {
        return -1;
    }
    (0..ny).rev().find(|&y| {
        let m = world.get(x, y, z).0;
        m != 0 && m != water
    }).unwrap_or(-1)
}

/// The rockslide of `mark` comes down (S6): a scar `scar_l` metres long and `depth` deep in its middle torn out of
/// the slope at its top, a heap `heap_l` long and `heap_h` tall in its middle of earth (an HE digs through it) at its
/// foot, wider than the slide by 3 m each side (over a road's width), `blocks` rock blocks of 1-1.5 m on it. Returns
/// the points of its way down, on the ground every 2.5 m, for the harm it does. The caller commits.
#[allow(clippy::too_many_arguments)]
pub fn bring_down(world: &mut super::brickmap::VoxelWorld, vm: f32, ids: &super::materials::GroundIds, mark: &SlideMark, scar_l: f32, depth: f32, heap_l: f32, heap_h: f32, blocks: u32, seed: u32) -> Vec<Vec3> {
    let mut gone = Vec::new();
    tear_scar(world, vm, ids, mark, scar_l, depth, &mut gone);
    lay_heap(world, vm, ids, mark, heap_l, heap_h, blocks, seed)
}

/// The ellipse round `c` (half `a` along `u`, `b` across) on the voxels' columns, each with its share of the middle's
/// depth.
fn ellipse_cols(vm: f32, c: Vec2, u: Vec2, a: f32, b: f32) -> Vec<(i32, i32, f32)> {
    let vox = |m: f32| (m / vm).round() as i32;
    let v = u.perp();
    let r = a.max(b) + 1.0;
    let (x0, x1, z0, z1) = (vox(c.x - r), vox(c.x + r), vox(c.y - r), vox(c.y + r));
    let mut out = Vec::new();
    for z in z0..=z1 {
        for x in x0..=x1 {
            let q = Vec2::new((x as f32 + 0.5) * vm, (z as f32 + 0.5) * vm) - c;
            let e = (q.dot(u) / a).powi(2) + (q.dot(v) / b).powi(2);
            if e < 1.0 {
                out.push((x, z, 1.0 - e));
            }
        }
    }
    out
}

/// The first half of [`bring_down`]: the scar torn out of the slope at the mark's top; the voxels gone (for the chips
/// that fly down the slope) in `gone`.
pub fn tear_scar(world: &mut super::brickmap::VoxelWorld, vm: f32, ids: &super::materials::GroundIds, mark: &SlideMark, scar_l: f32, depth: f32, gone: &mut Vec<(bevy::math::IVec3, u8)>) {
    let u = (mark.top - mark.foot).normalize_or(Vec2::Y);
    let vox = |m: f32| (m / vm).round() as i32;
    for (x, z, k) in ellipse_cols(vm, mark.top, u, scar_l / 2.0, mark.w / 2.0) {
        let top = col_top(world, x, z, ids.water);
        let cut = vox(depth * k.sqrt());
        for y in (top - cut + 1).max(1)..=top {
            let m = world.get(x, y, z).0;
            if world.set(x, y, z, 0, 0).is_ok() && m != 0 {
                gone.push((bevy::math::IVec3::new(x, y, z), m));
            }
        }
    }
}

/// The second half of [`bring_down`]: the heap at the mark's foot and its blocks; the points of the slide's way.
#[allow(clippy::too_many_arguments)]
pub fn lay_heap(world: &mut super::brickmap::VoxelWorld, vm: f32, ids: &super::materials::GroundIds, mark: &SlideMark, heap_l: f32, heap_h: f32, blocks: u32, seed: u32) -> Vec<Vec3> {
    let u = (mark.top - mark.foot).normalize_or(Vec2::Y);
    let v = u.perp();
    let vox = |m: f32| (m / vm).round() as i32;
    let mut rng = LandRng::new(seed ^ 0x51de);
    for (x, z, k) in ellipse_cols(vm, mark.foot, u, heap_l / 2.0, mark.w / 2.0 + 3.0) {
        let top = col_top(world, x, z, ids.water);
        if top < 0 {
            continue;
        }
        let rough = 0.8 + 0.4 * rng.next_f64() as f32;
        let add = vox(heap_h * k.sqrt() * rough);
        for y in top + 1..=top + add {
            let _ = world.set(x, y, z, ids.dirt, 0);
        }
    }
    for _ in 0..blocks {
        let (a, b) = (rng.next_f64() as f32 - 0.5, rng.next_f64() as f32 - 0.5);
        let c = mark.foot + u * a * heap_l * 0.7 + v * b * (mark.w + 2.0);
        let side = vox(1.0 + 0.5 * rng.next_f64() as f32);
        let (cx, cz) = (vox(c.x), vox(c.y));
        let base = col_top(world, cx, cz, ids.water);
        if base < 0 {
            continue;
        }
        let _ = world.fill_box([cx - side / 2, base - 1, cz - side / 2], [cx + side / 2, base - 1 + side, cz + side / 2], ids.rock);
    }
    let len = mark.top.distance(mark.foot).max(1.0);
    let steps = (len / 2.5).ceil() as usize;
    (0..=steps)
        .map(|i| {
            let p = mark.top.lerp(mark.foot, i as f32 / steps as f32);
            let y = col_top(world, vox(p.x), vox(p.y), ids.water).max(0) as f32 * vm + vm;
            Vec3::new(p.x, y, p.y)
        })
        .collect()
}

fn steps_default() -> [usize; 2] {
    [3, 4]
}
fn step_h_default() -> [f32; 2] {
    [6.0, 10.0]
}
fn steps_at_default() -> [f32; 2] {
    [0.24, 0.74]
}
fn step_rise_default() -> [f32; 2] {
    [20.0, 30.0]
}
fn ramp_default() -> f32 {
    8.0
}
fn malghe_default() -> u32 {
    2
}

/// One terrace's face («Altopiano a gradoni»): like the escarpment's ([`Mount`]'s `rim`, `run`, `sector`), from the
/// height `h0` below it to `h1` over it (over the valley's level 0), and the road's ramp up it: the indices of the
/// way's points from its foot to its top.
#[derive(Clone, Debug)]
pub struct Bench {
    pub rim: Vec<f32>,
    pub run: Vec<f32>,
    pub sector: Vec<u8>,
    pub h0: f32,
    pub h1: f32,
    pub climb: (usize, usize),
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
    /// The massifs walling the valley in («Salita al passo», «Gola e diga»).
    pub walls: Option<Walls>,
    /// «Gola e diga»: the gorge along the valley, `[ramp's top, floor's start, floor's end, ramp's top, depth]`, metres.
    pub gorge: Option<[f32; 5]>,
    /// «Gola e diga»: the lake and its dam.
    pub dam: Option<Dam>,
    /// «Altopiano a gradoni»: the terraces' faces, lowest first (none for the other impianti; then `rim`, `run` and
    /// `sector` are the top one's).
    pub benches: Vec<Bench>,
    /// «Altopiano a gradoni»: where the stone houses go (M8), each a middle and whether it is a village's quarter in
    /// steps across a terrace's rim (else a herders' malga).
    pub homes: Vec<(Vec2, bool)>,
}

/// The lake up on a massif and the concrete dam holding it over the gorge (M7), metres; heights over the valley's
/// level 0. Across the dam `u = (x - x) * side`: under 0 the ledge at its foot, `[0, w)` the dam, past `w` the lake.
#[derive(Clone, Debug)]
pub struct Dam {
    /// The lake's middle and radius.
    pub lake: Vec2,
    /// See `lake`.
    pub r: f32,
    /// The lake's floor (the dam's foot and the ledge too), its water's level and the dam's crest.
    pub floor: f32,
    /// See `floor`.
    pub level: f32,
    /// See `floor`.
    pub crest: f32,
    /// The dam's downstream face's x, on a whole metre ...
    pub x: f32,
    /// ... the side the lake lies on (+1: toward +x) ...
    pub side: f32,
    /// ... its thickness ...
    pub w: f32,
    /// ... and its length along z, from and to.
    pub z: [f32; 2],
    /// The sluice gate: its z from and to, and its height over the dam's foot.
    pub gate_z: [f32; 2],
    /// See `gate_z`.
    pub gate_h: f32,
    /// The ledge's width, and the point on it the gully comes out at (the engineers' way up).
    pub ledge_w: f32,
    /// See `ledge_w`.
    pub ledge: Vec2,
}

impl Dam {
    /// Where a cell's middle `p` lies across the dam (see [`Dam`]).
    pub fn across(&self, p: Vec2) -> f32 {
        (p.x - self.x) * self.side
    }
    /// The gate's middle on the dam's face, metres (y over the dam's foot).
    pub fn gate_mid(&self) -> Vec2 {
        Vec2::new(self.x + self.side * 1.0, (self.gate_z[0] + self.gate_z[1]) / 2.0)
    }
}

/// What the game keeps of a stage's dam (S4: it tells the dam has given way when water stands on the ledge),
/// metres.
#[derive(Clone, Debug, PartialEq)]
pub struct DamMark {
    /// A point on the ledge at the dam's foot, the gate's middle (x, y, z) and the camp under it.
    pub ledge: [f32; 2],
    /// See `ledge`.
    pub gate: [f32; 3],
    /// See `ledge`.
    pub camp: [f32; 2],
    /// Where a charge against the gate goes: in its niche, half a metre over the floor (x, y, z).
    pub niche: [f32; 3],
    /// The gate's slot through the dam, foot to crest: `[x0, y0, z0, x1, y1, z1]`, metres.
    pub slot: [f32; 6],
    /// The share of the gate's steel gone past which it gives way ([`MountCfg::gate_breach`]).
    pub breach: f32,
}

impl DamMark {
    /// Whether a gate of `full` voxels with `now` left has given way.
    pub fn gives_way(&self, full: u32, now: u32) -> bool {
        full > 0 && (full - now.min(full)) as f32 > full as f32 * self.breach
    }
}

/// The steel in the gate's slot: its voxels (the gate and its frame; the niche is empty).
pub fn gate_voxels(world: &super::brickmap::VoxelWorld, vm: f32, mark: &DamMark) -> u32 {
    let [x0, y0, z0, x1, y1, z1] = mark.slot.map(|v| (v / vm).round() as i32);
    let mut k = 0;
    for y in y0..y1 {
        for z in z0..z1 {
            for x in x0..x1 {
                k += u32::from(world.get(x, y, z).0 != 0);
            }
        }
    }
    k
}

/// The gate gives way (S4): the lake's push tears out what a charge or a shell left of it, the whole slot from the
/// dam's foot to its crest, so the water runs out through it (the water's cells are columns: a hole under steel still
/// standing over it would hold the lake).
pub fn open_gate(world: &mut super::brickmap::VoxelWorld, vm: f32, mark: &DamMark) {
    let [x0, y0, z0, x1, y1, z1] = mark.slot.map(|v| (v / vm).round() as i32);
    let _ = world.fill_box([x0, y0, z0], [x1, y1, z1], 0);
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
        let mut v = LandRng::new((seed as u32) ^ 0x1a70_7e5d).next_f64() * total;
        let mut k = 0;
        while k + 1 < mc.layouts.len() && v >= mc.layouts[k] {
            v -= mc.layouts[k];
            k += 1;
        }
        k
    });
    match pick {
        PASS => plan_pass(c, mc, seed, look),
        DAM => plan_dam(c, mc, seed, look),
        STEPS => plan_steps(c, mc, seed, look),
        _ => plan_altura(c, mc, seed, look),
    }
}

/// «Altura fortificata».
pub const ALTURA: usize = 0;
/// «Salita al passo».
pub const PASS: usize = 1;
/// «Gola e diga».
pub const DAM: usize = 2;
/// «Altopiano a gradoni».
pub const STEPS: usize = 3;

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
    lay.mount = Some(Mount { h, floor_rise: rise, rim, run, sector, fort, spur: (fort.x, 30.0, head), gullies, climb: (c0, c1), walls: Some(walls), gorge: None, dam: None, benches: Vec::new(), homes: Vec::new() });
    lay
}

/// «Gola e diga» (M7): an elongated stage, a valley between massifs narrowing into a gorge sunk under it, the raiders'
/// camp on the gorge's floor; up on the massif beside the camp a lake held by a concrete dam over the gorge, its sluice
/// gate in a niche at the dam's foot, on a ledge a gully climbs to from the valley. The gate blown (an engineer's charge,
/// S5, or a well-placed HE shell), the lake runs down the face into the gorge and over the camp. The road runs down
/// into the gorge and out of it, the hulls' one way; the valley's floor rises toward the start and the exit, so the
/// flood stays in the gorge.
pub fn plan_dam(c: &ModCfg, mc: &MountCfg, seed: u64, look: usize) -> Layout {
    let t = c.tile_m;
    let mut rng = LandRng::new((seed as u32) ^ 0xd4a3_9e11);
    let mut r = move || rng.next_f64() as f32;
    let pick_in = |a: [usize; 2], v: f32| a[0] + ((a[1] - a[0] + 1) as f32 * v).floor().min((a[1] - a[0]) as f32) as usize;
    let g = pick_in(c.long_tiles, r()).max(9);
    let wide = pick_in(c.long_wide, r()).min(g - 2);
    let n = g * t;
    let (nf, tf) = (n as f32, t as f32);
    let flip = r() < 0.5;
    // the gorge's middle on a tile's edge: the camp's tile on the lake's side of it, the road's on the other
    let gx = (nf / 2.0 / tf).round() * tf;
    let half = wide as f32 * tf / 2.0;
    let depth = lerp(mc.gorge_d_m, r());
    let gw = lerp(mc.gorge_half_m, r());
    let glen = lerp(mc.gorge_len_m, r());
    let ramp = depth / mc.gorge_ramp;
    let zm = (nf * 0.52 / tf).floor() * tf + tf / 2.0;
    let (zg0, zg1) = (zm - glen / 2.0, zm + glen / 2.0);
    let (zr0, zr1) = (zg0 - ramp, zg1 + ramp);
    // the valley's sides: wandering, closing in to the gorge's walls over its ramps
    let pinch = |zf: f32| smooth(zr0 - 30.0, zr0 + 10.0, zf) * (1.0 - smooth(zr1 - 10.0, zr1 + 30.0, zf));
    let (sl, sr) = ((seed as i32) ^ 0x6a1d, (seed as i32) ^ 0x6a1e);
    let side = |z: usize, s: i32, sign: f32| {
        let zf = z as f32 + 0.5;
        let p = pinch(zf);
        let wander = (fbm(f64::from(zf) / 55.0, 1.7, s, 3) as f32 - 0.5) * 2.0 * mc.side_wander_m * (1.0 - 0.8 * p);
        gx + sign * (half + (gw - half) * p) + wander
    };
    let left: Vec<f32> = (0..n).map(|z| side(z, sl, -1.0)).collect();
    let right: Vec<f32> = (0..n).map(|z| side(z, sr, 1.0)).collect();
    // the heights over the valley's level 0: the lake's floor 15-25 m over the gorge's, the crest over its water, the
    // massif over the crest
    let floor = lerp(mc.dam_drop_m, r()) - depth;
    let level = floor + mc.lake_d_m;
    let crest = level + 1.5;
    let top = crest + lerp(mc.massif_m, r());
    let run = top / mc.cliff_grade;
    // the dam on the face of the massif on the lake's side (east, then mirrored), where the face stands at the lake's
    // floor plus the ledge; the lake behind it, a disc whose chord it closes
    let zi = (zm as usize).min(n - 1);
    let ledge_x0 = right[zi] + floor / top * run;
    let xd = (ledge_x0 + mc.ledge_m).round();
    let dw = mc.dam_w_m.round().max(1.0);
    let rad = lerp(mc.lake_r_m, r());
    let lake = Vec2::new(xd + dw + rad * 0.5, zm);
    let half_z = rad * 0.87 + 3.0;
    let gh = mc.gate_w_m / 2.0;
    let ledge = Vec2::new(xd - mc.ledge_m + 2.5, zm - half_z * 0.6);
    // the gully: from the top of the gorge's ramp by its wall, cut up the massif to the ledge, zigzagging (from the
    // valley short of the ramp the flood ran down it to a hollow there, seed 1)
    let za = zr0 + 5.0;
    let a = Vec2::new(right[(za as usize).min(n - 1)] - 8.0, za);
    let d = ledge - a;
    let s = d.perp().normalize_or_zero() * 4.0;
    let corners = [a, a + d * 0.3 + s, a + d * 0.6 - s, a + d * 0.85 + s * 0.5, ledge];
    let gully = modular::resample(&modular::chaikin(&corners, 2), 1.0);
    // the road: up the valley, down the ramp, through the gorge beside the camp, up and out
    let rx = gx - tf / 2.0;
    let start = Vec2::new(rx, tf / 2.0);
    let exit = Vec2::new(rx, nf - tf / 2.0);
    let corners = [
        start,
        Vec2::new(rx + 8.0, (zr0 * 0.5).max(start.y + 12.0)),
        Vec2::new(rx, zr0 - 4.0),
        Vec2::new(rx, zr1 + 4.0),
        Vec2::new(rx - 8.0, (zr1 + nf) * 0.5),
        exit,
    ];
    let pts = modular::resample(&corners, 2.0);
    let fort = Vec2::new(gx + tf / 2.0, zm);
    // mirrored: the lake's side
    let mx = |v: Vec2| if flip { Vec2::new(nf - v.x, v.y) } else { v };
    let pts: Vec<Vec2> = pts.into_iter().map(mx).collect();
    let (left, right) = if flip { (right.iter().map(|x| nf - x).collect(), left.iter().map(|x| nf - x).collect()) } else { (left, right) };
    let (fort, start, exit, ledge, lake) = (mx(fort), mx(start), mx(exit), mx(ledge), mx(lake));
    let gully: Vec<Vec2> = gully.into_iter().map(mx).collect();
    let dam = Dam {
        lake,
        r: rad,
        floor,
        level,
        crest,
        x: if flip { nf - xd } else { xd },
        side: if flip { -1.0 } else { 1.0 },
        w: dw,
        z: [(zm - half_z).floor(), (zm + half_z).ceil()],
        gate_z: [(zm - gh).floor(), (zm + gh).ceil()],
        gate_h: mc.gate_h_m,
        ledge_w: mc.ledge_m,
        ledge,
    };
    let walls = Walls { left, right, top, run };
    let row_of = |p: Vec2| (p.y.max(0.0) as usize).min(n - 1);
    let at = |p: Vec2| {
        let z = row_of(p);
        let out = (walls.left[z] - p.x).max(p.x - walls.right[z]);
        if out > walls.run + 4.0 {
            Ground::Massif
        } else if out > -4.0 {
            Ground::Face
        } else {
            Ground::Valley
        }
    };
    let (mut lot, road_tile) = lots_of(c, look, seed, g, t, &pts, fort, start, exit, &at);
    // nothing built or planted on the lake, the dam or its ledge
    for row in 0..g {
        for col in 0..g {
            let (x0, z0) = ((col * t) as f32, (row * t) as f32);
            let mut hit = false;
            let mut z = z0;
            while z <= z0 + tf {
                let mut x = x0;
                while x <= x0 + tf {
                    let q = Vec2::new(x, z);
                    let u = dam.across(q);
                    let lake_side = q.distance(dam.lake) < dam.r + 6.0 && u > -2.0;
                    let by_dam = u >= -dam.ledge_w - 2.0 && u < dam.w + 2.0 && q.y >= dam.z[0] - 2.0 && q.y < dam.z[1] + 2.0;
                    hit |= lake_side || by_dam;
                    x += 4.0;
                }
                z += 4.0;
            }
            // (and none in the gully: trees on the massif's woods stood in it, the ledge out of reach)
            hit |= gully.iter().any(|q| q.x >= x0 - 3.0 && q.x < x0 + tf + 3.0 && q.y >= z0 - 3.0 && q.y < z0 + tf + 3.0);
            if hit {
                lot[col + g * row] = Lot::Open;
            }
        }
    }
    let mut lay = Layout::bare(g, t, look, lot, road_tile, vec![Way::bare(pts, roads::ROAD)], start, exit, Some(fort));
    lay.mount = Some(Mount {
        h: top,
        floor_rise: 0.0,
        rim: vec![nf + 40.0; n],
        run: vec![1.0; n],
        sector: vec![CLIFF; n],
        fort,
        spur: (fort.x, 0.0, zm),
        gullies: vec![gully],
        climb: (0, 0),
        walls: Some(walls),
        gorge: Some([zr0, zg0, zg1, zr1, depth]),
        dam: Some(dam),
        benches: Vec::new(),
        homes: Vec::new(),
    });
    lay
}

/// «Altopiano a gradoni» (M1): a square stage climbing from the valley at the start to the top terrace with the
/// raiders' fort, by 3-4 terraces 6-10 m each, 20-30 m in all. Each terrace's face is a rock cliff of benches but for
/// the road's hillside, where the road climbs it in one ramp (the ramps on alternate sides, so the road crosses every
/// terrace under the eyes of the one above), a scree shoulder on the other side (the men's long way) and a gully
/// between them (the men's covered way, the gullies alternating too). Sandbags hold each rim; stone houses stand on
/// the terraces, a malga or two and a village in steps across one rim, its lane of steps a gully (M8).
pub fn plan_steps(c: &ModCfg, mc: &MountCfg, seed: u64, look: usize) -> Layout {
    let g = c.tiles.max(7);
    let t = c.tile_m;
    let n = g * t;
    let (nf, tf) = (n as f32, t as f32);
    let mut rng = LandRng::new((seed as u32) ^ 0x57e9_5a11);
    let mut r = move || rng.next_f64() as f32;
    let span = (mc.steps[1].max(mc.steps[0]) - mc.steps[0]) as f32;
    let k = (mc.steps[0] + ((span + 1.0) * r()).floor().min(span) as usize).max(2);
    // the rises, their sum within 20-30 m (each kept a whole quarter metre: the voxels' steps)
    let mut hs: Vec<f32> = (0..k).map(|_| lerp(mc.step_h_m, r())).collect();
    let sum: f32 = hs.iter().sum();
    let want = sum.clamp(mc.step_rise_m[0], mc.step_rise_m[1]);
    for h in &mut hs {
        *h = (*h * want / sum * 4.0).round() / 4.0;
    }
    let flip = r() < 0.5;
    let sw = (mc.shoulder_w_m * 0.75).max(20.0);
    // each face's road region (the ramp's leg and a margin): east for the even faces, west for the odd (before the
    // mirror), the shoulder on the other side, the gully in the cliff between
    let mut region = Vec::new();
    let mut shoulder = Vec::new();
    let mut gx = Vec::new();
    for (j, &h) in hs.iter().enumerate() {
        let leg = h / mc.road_grade;
        let w = leg + 2.0 * mc.ramp_m;
        let (a, b) = if j % 2 == 0 { (nf - 14.0 - w, nf - 14.0) } else { (14.0, 14.0 + w) };
        let (s0, s1) = if j % 2 == 0 { (10.0, 10.0 + sw) } else { (nf - 10.0 - sw, nf - 10.0) };
        // the cliff between the shoulder and the hillside, the gully in its middle
        let (c0, c1) = if j % 2 == 0 { (s1 + 6.0, a - 12.0) } else { (b + 12.0, s0 - 6.0) };
        region.push((a, b));
        shoulder.push((s0, s1));
        gx.push((c0 + c1) / 2.0 + (r() - 0.5) * (c1 - c0).max(0.0) * 0.4);
    }
    let ws = (seed as i32) ^ 0x57e9;
    let mut benches: Vec<Bench> = Vec::new();
    let mut h0 = 0.0f32;
    for (j, &h) in hs.iter().enumerate() {
        let z0 = if k > 1 { lerp(mc.steps_at, j as f32 / (k - 1) as f32) } else { lerp(mc.steps_at, 0.5) } * nf;
        let (a, b) = region[j];
        let (s0, s1) = shoulder[j];
        let sector: Vec<u8> = (0..n)
            .map(|x| {
                let xf = x as f32 + 0.5;
                if xf >= a - 6.0 && xf <= b + 6.0 {
                    HILLSIDE
                } else if xf >= s0 && xf <= s1 {
                    SHOULDER
                } else {
                    CLIFF
                }
            })
            .collect();
        let run = runs(&sector, h / mc.cliff_grade, h, mc);
        // the rim wanders, calmly along the ramp (its leg follows it)
        let rim: Vec<f32> = (0..n)
            .map(|x| {
                let xf = x as f32 + 0.5;
                let ramp = smooth(a - 24.0, a, xf) * (1.0 - smooth(b, b + 24.0, xf));
                let wander = (fbm(f64::from(xf) / 55.0, 1.3 + 2.1 * j as f64, ws ^ (j as i32 * 7919), 3) as f32 - 0.5) * 2.0 * mc.rim_wander_m;
                z0 + wander * (1.0 - 0.85 * ramp)
            })
            .collect();
        benches.push(Bench { rim, run, sector, h0, h1: h0 + h, climb: (0, 0) });
        h0 += h;
    }
    let total = h0;
    let mean = |v: &[f32], a: f32, b: f32| {
        let (ia, ib) = ((a.max(0.0) as usize).min(n - 1), (b.max(1.0) as usize).min(n));
        v[ia..ib.max(ia + 1)].iter().sum::<f32>() / (ib.max(ia + 1) - ia) as f32
    };
    // the fort on the top terrace, in the middle third; the exit beyond it
    let top = benches.last().expect("a terrace");
    let rim_top = mean(&top.rim, 0.0, nf);
    let fr = (((rim_top + 34.0) / tf) as usize).clamp(1, g - 2);
    let fc = (g / 2).saturating_sub(1) + (r() * 3.0) as usize;
    let fort = Vec2::new(fc.min(g - 2) as f32 * tf + tf / 2.0, fr as f32 * tf + tf / 2.0);
    // the road: from the start to the first ramp's foot, each ramp from its foot (at its face's foot) to its top (over
    // its rim), across each terrace to the next ramp's foot, from the last ramp's top to the exit
    let a0 = region[0].0;
    let start = Vec2::new(((a0 - 30.0).max(nf * 0.25) / tf).floor() * tf + tf / 2.0, tf / 2.0);
    let mut pts: Vec<Vec2> = vec![start];
    let mut climbs = Vec::new();
    let mut last = start;
    for (j, bn) in benches.iter().enumerate() {
        let (a, b) = region[j];
        let dir = if j % 2 == 0 { 1.0 } else { -1.0 };
        let (xl, xh) = if dir > 0.0 { (a + mc.ramp_m, b - mc.ramp_m) } else { (b - mc.ramp_m, a + mc.ramp_m) };
        let rim = mean(&bn.rim, a, b);
        let run = mean(&bn.run, a, b);
        let low = Vec2::new(xl, rim - run - 2.0);
        let high = Vec2::new(xh, rim + 3.0);
        let before = Vec2::new(xl - 16.0 * dir, low.y - 1.0);
        let approach: Vec<Vec2> = if j == 0 {
            vec![last, Vec2::new(last.x, (before.y * 0.5).max(last.y + 12.0)), before, low]
        } else {
            vec![last, Vec2::new(last.x - 8.0 * dir, last.y + 9.0), before, low]
        };
        let seg = modular::resample(&approach, 2.0);
        pts.extend(seg.into_iter().skip(1));
        let c0 = pts.len() - 1;
        let leg = modular::resample(&[low, high], 2.0);
        pts.extend(leg.into_iter().skip(1));
        climbs.push((c0, pts.len() - 1));
        last = high;
    }
    let exit = Vec2::new(((last.x + fort.x) / 2.0 / tf).floor() * tf + tf / 2.0, nf - tf / 2.0);
    let dir = if k % 2 == 1 { 1.0 } else { -1.0 };
    let tail = modular::resample(&[last, Vec2::new(last.x - 8.0 * dir, last.y + 10.0), Vec2::new(exit.x, (last.y + exit.y) * 0.5 + 6.0), exit], 2.0);
    pts.extend(tail.into_iter().skip(1));
    // the gullies: one up each face, from 6 m before its foot to 6 m over its rim, a bend in the middle
    let gully_at = |bn: &Bench, x: f32, bend: f32| {
        let xi = (x.max(0.0) as usize).min(n - 1);
        let (rim, run) = (bn.rim[xi], bn.run[xi]);
        let corners = [Vec2::new(x, rim - run - 7.0), Vec2::new(x + bend, rim - run * 0.5), Vec2::new(x, rim + 7.0)];
        modular::resample(&modular::chaikin(&corners, 2), 1.0)
    };
    let mut gullies: Vec<Vec<Vec2>> = benches.iter().zip(&gx).map(|(bn, &x)| gully_at(bn, x, (r() - 0.5) * 6.0)).collect();
    // the homes (M8): a village in steps across a middle face's rim, its lane of steps a gully; malghe on terraces
    let mut homes: Vec<(Vec2, bool)> = Vec::new();
    if k >= 3 {
        let j = 1 + (r() * (k - 2) as f32) as usize;
        let (a, b) = region[j];
        let (s0, s1) = shoulder[j];
        // in the cliff, clear of the gully by 40 m
        let (lo, hi) = if j % 2 == 0 { (s1 + 30.0, a - 34.0) } else { (b + 34.0, s0 - 30.0) };
        let cands: Vec<f32> = (0..20).map(|q| lo + (hi - lo) * q as f32 / 19.0).filter(|x| (x - gx[j]).abs() > 40.0).collect();
        if hi > lo && !cands.is_empty() {
            let x = cands[((r() * cands.len() as f32) as usize).min(cands.len() - 1)];
            let xi = (x as usize).min(n - 1);
            homes.push((Vec2::new(x, benches[j].rim[xi]), true));
            gullies.push(gully_at(&benches[j], x, 0.0));
        }
    }
    let terrace_of = |p: Vec2| benches.iter().filter(|bn| p.y >= bn.rim[(p.x.max(0.0) as usize).min(n - 1)]).count();
    let on_face = |p: Vec2| {
        benches.iter().any(|bn| {
            let xi = (p.x.max(0.0) as usize).min(n - 1);
            p.y < bn.rim[xi] + 2.0 && p.y >= bn.rim[xi] - bn.run[xi] - 2.0
        })
    };
    // mirrored west when the first ramp's side is the west
    let mx = |v: Vec2| if flip { Vec2::new(nf - v.x, v.y) } else { v };
    let rev = |v: &Vec<f32>| if flip { v.iter().rev().copied().collect() } else { v.clone() };
    let near_way = |q: Vec2, pts: &[Vec2], d: f32| pts.iter().any(|p| p.distance(q) < d);
    let mut tries = 0;
    let mut placed = 0;
    while placed < mc.malghe && tries < 60 {
        tries += 1;
        let q = Vec2::new(16.0 + r() * (nf - 32.0), 16.0 + r() * (nf - 32.0));
        let tr = terrace_of(q);
        if tr == 0 || tr >= k || on_face(q) || on_face(q + Vec2::new(0.0, 12.0)) || on_face(q - Vec2::new(0.0, 12.0)) || near_way(q, &pts, 16.0) || q.distance(fort) < 50.0 {
            continue;
        }
        if homes.iter().any(|(h, _)| h.distance(q) < 60.0) || gullies.iter().any(|gl| near_way(q, gl, 18.0)) {
            continue;
        }
        homes.push((q, false));
        placed += 1;
    }
    let pts: Vec<Vec2> = pts.into_iter().map(mx).collect();
    let (fort, start, exit) = (mx(fort), mx(start), mx(exit));
    let gullies: Vec<Vec<Vec2>> = gullies.into_iter().map(|gl| gl.into_iter().map(mx).collect()).collect();
    let homes: Vec<(Vec2, bool)> = homes.into_iter().map(|(h, v)| (mx(h), v)).collect();
    let mut benches: Vec<Bench> = benches
        .iter()
        .map(|bn| Bench { rim: rev(&bn.rim), run: rev(&bn.run), sector: if flip { bn.sector.iter().rev().copied().collect() } else { bn.sector.clone() }, ..bn.clone() })
        .collect();
    for (bn, cl) in benches.iter_mut().zip(&climbs) {
        bn.climb = *cl;
    }
    // the lots: the fort's tile its outpost, faces bare, the homes' tiles clear, the terraces firs and pastures, the
    // valley by the look's weights
    let col_of = |p: Vec2| (p.x.max(0.0) as usize).min(n - 1);
    let face_m = |p: Vec2| {
        benches.iter().any(|bn| {
            let x = col_of(p);
            p.y < bn.rim[x] && p.y >= bn.rim[x] - bn.run[x]
        })
    };
    let at = |p: Vec2| {
        if face_m(p) {
            Ground::Face
        } else if benches.iter().any(|bn| p.y >= bn.rim[col_of(p)]) {
            Ground::Plateau
        } else {
            Ground::Valley
        }
    };
    let (mut lot, road_tile) = lots_of(c, look, seed, g, t, &pts, fort, start, exit, &at);
    for (h, village) in &homes {
        let (hw, hd) = if *village { (26.0, 30.0) } else { (14.0, 14.0) };
        for q in [Vec2::new(-hw, -hd), Vec2::new(hw, -hd), Vec2::new(-hw, hd), Vec2::new(hw, hd), Vec2::ZERO, Vec2::new(0.0, -hd), Vec2::new(0.0, hd)] {
            let p = *h + q;
            let i = ((p.x.max(0.0) as usize) / t).min(g - 1) + g * ((p.y.max(0.0) as usize) / t).min(g - 1);
            if !matches!(lot[i], Lot::Outpost | Lot::Start | Lot::Exit) {
                lot[i] = Lot::Open;
            }
        }
    }
    let top = benches.last().expect("a terrace").clone();
    let mut lay = Layout::bare(g, t, look, lot, road_tile, vec![Way::bare(pts, roads::ROAD)], start, exit, Some(fort));
    let climb = top.climb;
    lay.mount = Some(Mount {
        h: total,
        floor_rise: 0.0,
        rim: top.rim,
        run: top.run,
        sector: top.sector,
        fort,
        spur: (fort.x, 0.0, fort.y - 20.0),
        gullies,
        climb,
        walls: None,
        gorge: None,
        dam: None,
        benches,
        homes,
    });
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
    lay.mount = Some(Mount { h, floor_rise: 1.5, rim, run, sector, fort, spur: (sxm, spur_half, tip), gullies: vec![gully], climb: (c0, c1), walls: None, gorge: None, dam: None, benches: Vec::new(), homes: Vec::new() });
    lay
}

/// The stage's ground: the valley, the escarpment (its cliff, hillside and shoulder), the spur, the plateau, the gully
/// cut into the spur's flank and the road laid over it all. Returns the heights, the water (none) and the road's
/// profile, as [`modular::ground`] does.
pub fn ground(c: &ModCfg, lay: &Layout, m: &Mount, b: &BuildCfg, base_m: f32, seed: u64) -> (Vec<f32>, Vec<f32>, Vec<Vec<f32>>) {
    let n = lay.side;
    let (g0, _) = modular::heights(c, base_m);
    // (the gorge sunk under the valley: the whole stage lifted by its depth, its floor a metre over the world's bed;
    // under it the floor stood on the bed, seed 1)
    let g0 = g0 + m.gorge.map_or(0.0, |gz| gz[4] + 1.0);
    let no_water = vec![-1.0f32; n * n];
    let Some(mc) = c.mountain.as_ref() else {
        return (vec![g0; n * n], no_water, lay.ways.iter().map(|w| vec![g0; w.pts.len()]).collect());
    };
    let q = |h: f32| (h * 4.0).round() / 4.0;
    let s = seed as i32;
    // each cell outside the plateau: its distance to it (the face's run measured along the rim's normal)
    let inside: Vec<bool> = (0..n * n).map(|i| (i / n) as f32 + 0.5 >= m.rim[i % n]).collect();
    let dist = if m.benches.is_empty() { chamfer(n, &inside) } else { Vec::new() };
    let top = g0 + m.h;
    let mut hf = vec![0.0f32; n * n];
    // «Altopiano a gradoni»: each terrace's face over the one below, the valley and the terraces rolling a little
    if !m.benches.is_empty() {
        for z in 0..n {
            for x in 0..n {
                let (xf, zf) = (x as f64, z as f64);
                let zc = z as f32 + 0.5;
                let mut h = g0;
                for bn in &m.benches {
                    let (rise, d, run) = (bn.h1 - bn.h0, bn.rim[x] - zc, bn.run[x]);
                    let k = if d <= 0.0 {
                        1.0
                    } else if d >= run {
                        0.0
                    } else {
                        let tt = 1.0 - d / run;
                        if bn.sector[x] == CLIFF {
                            let nb = (rise / mc.bench_m).ceil().max(1.0);
                            let wob = (fbm(xf / 9.0, zf / 9.0, s ^ 0xbe0e, 2) as f32 - 0.5) * 0.12;
                            let u = (tt + wob).clamp(0.0, 0.999) * nb;
                            ((u.floor() + if u.fract() > 0.72 { 1.0 } else { 0.0 }) / nb).min(1.0)
                        } else {
                            tt
                        }
                    };
                    h += rise * k;
                }
                // the roll fades by the faces (their benches stay sharp)
                let near = m.benches.iter().map(|bn| (bn.rim[x] - zc).abs() - bn.run[x]).fold(f32::INFINITY, f32::min);
                let roll = (fbm(xf / 40.0, zf / 40.0, s ^ 0x57e1, 3) as f32 - 0.5) * mc.plateau_roll_m * smooth(2.0, 14.0, near);
                hf[x + n * z] = q(h + roll);
            }
        }
    }
    for z in (0..n).filter(|_| m.benches.is_empty()) {
        for x in 0..n {
            let i = x + n * z;
            let (xf, zf) = (x as f64, z as f64);
            if inside[i] {
                let flat = 1.0 - smooth(18.0, 34.0, Vec2::new(x as f32 + 0.5, z as f32 + 0.5).distance(m.fort));
                let roll = (fbm(xf / 38.0, zf / 38.0, s ^ 0x9a7e, 3) as f32 - 0.5) * mc.plateau_roll_m * (1.0 - 0.85 * flat);
                hf[i] = q(top + roll);
                continue;
            }
            // («Gola e diga»: the gorge sunk under the valley, its floor calm; the valley rising 3 m from the gorge's
            // ramps to the start and to the exit, so the flood keeps to the gorge)
            let (dip, calm, tilt) = m.gorge.map_or((0.0, 1.0, 0.0), |[r0, f0, f1, r1, d]| {
                let zf = z as f32 + 0.5;
                let k = ((zf - r0) / (f0 - r0)).clamp(0.0, 1.0).min(((r1 - zf) / (r1 - f1)).clamp(0.0, 1.0));
                let tilt = 3.0 * ((r0 - zf) / r0.max(1.0)).clamp(0.0, 1.0) + 3.0 * ((zf - r1) / (n as f32 - r1).max(1.0)).clamp(0.0, 1.0);
                (d * k, 1.0 - 0.9 * k, tilt)
            });
            let valley = g0 + mc.valley_roll_m * calm * fbm(xf / 46.0, zf / 46.0, s ^ 0x7a11, 3) as f32 + m.floor_rise * smooth(0.0, m.rim[x], z as f32) - dip + tilt;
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
    // «Gola e diga»: the lake, the dam and its ledge (again after the gullies: the gully's walls by its end stood on
    // the ledge, seed 3)
    let mut wt = no_water;
    if let Some(dm) = &m.dam {
        carve_dam(&mut hf, &mut wt, n, dm, g0, mc.cliff_grade, g0 - m.gorge.map_or(0.0, |gz| gz[4]));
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
    if let Some(dm) = &m.dam {
        carve_dam(&mut hf, &mut wt, n, dm, g0, mc.cliff_grade, g0 - m.gorge.map_or(0.0, |gz| gz[4]));
    }
    // the road: its profile from the ground, the switchbacks a steady climb from the first leg to the rim; then laid,
    // each cell to its nearest point's height (the legs' shelves cut into the slope, a wall between each and the next)
    let mut profiles = Vec::new();
    for w in &lay.ways {
        let mm = w.pts.len();
        let raw: Vec<f32> = w.pts.iter().map(|p| hf[at(*p)]).collect();
        let (_, grade) = modular::width_grade(b, w.class);
        let gs = grade * 2.0;
        let climbs: Vec<((usize, usize), f32)> = if m.benches.is_empty() { vec![(m.climb, top)] } else { m.benches.iter().map(|bn| (bn.climb, g0 + bn.h1)).collect() };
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
        for (ci, &((c0, c1), to)) in climbs.iter().enumerate() {
            if c1 <= c0 || c1 >= mm {
                continue;
            }
            // (the way to a climb's foot graded down or up from the last climb's top: the terrace's road)
            let y0 = out[c0];
            let total: f32 = w.pts[c0..=c1].windows(2).map(|p| p[0].distance(p[1])).sum::<f32>().max(1.0);
            let mut run_m = 0.0;
            for k in c0..=c1 {
                if k > c0 {
                    run_m += w.pts[k - 1].distance(w.pts[k]);
                }
                out[k] = q(y0 + (to - y0) * run_m / total);
            }
            // past the rim: on over the plateau (or the terrace, to the next climb's foot), graded from the climb's end
            let end = climbs.get(ci + 1).map_or(mm, |&((n0, _), _)| n0.min(mm));
            for k in c1 + 1..end {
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
    (hf, wt, profiles)
}

/// «Gola e diga»: the lake's bed cut into the massif (banks of 4 m), its rim at the crest, the dam's footing and its
/// abutments, the ledge at its foot and under it a chute at `grade` down the face to the gorge (so the flood leaves the
/// ledge for the gorge, not for the gully: seed 1) in front of the gate, down to the gorge's floor `low`, and the lake's
/// water in `wt`.
#[allow(clippy::too_many_arguments)]
fn carve_dam(hf: &mut [f32], wt: &mut [f32], n: usize, dm: &Dam, g0: f32, grade: f32, low: f32) {
    let q = |h: f32| (h * 4.0).round() / 4.0;
    let (fl, cr, lv) = (q(g0 + dm.floor), q(g0 + dm.crest), g0 + dm.level);
    for z in 0..n {
        for x in 0..n {
            let p = Vec2::new(x as f32 + 0.5, z as f32 + 0.5);
            let (u, dl) = (dm.across(p), p.distance(dm.lake));
            let along = p.y >= dm.z[0] && p.y < dm.z[1];
            let i = x + n * z;
            if u >= dm.w && dl < dm.r {
                let bank = ((dl - (dm.r - 4.0)) / 4.0).clamp(0.0, 1.0);
                hf[i] = q(fl + bank * (cr - fl));
                if hf[i] < lv {
                    wt[i] = lv;
                }
            } else if u >= dm.w && dl < dm.r + 5.0 {
                hf[i] = hf[i].max(cr);
            } else if (0.0..dm.w).contains(&u) {
                if along {
                    hf[i] = fl;
                } else if dl < dm.r + 5.0 {
                    hf[i] = hf[i].max(cr);
                }
            } else if along && (-dm.ledge_w..0.0).contains(&u) {
                hf[i] = fl;
            } else if u < 0.0 && u > -dm.ledge_w - (fl - low) / grade - 2.0 && p.y >= dm.gate_z[0] - 5.0 && p.y < dm.gate_z[1] + 5.0 {
                hf[i] = hf[i].min(q((fl - grade * (-u - dm.ledge_w)).max(low)));
            }
        }
    }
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
    // S6: the slides' marks, loose blocks perched over their tops (the slope that will come down reads from above)
    for sl in slide_marks(lay, m, &p.land.hf, n, mc) {
        let u = (sl.top - sl.foot).normalize_or(Vec2::Y);
        for (k, off) in [-0.3f32, 0.0, 0.3].into_iter().enumerate() {
            let q = sl.top + u.perp() * off * sl.w + u * (1.5 * k as f32 - 1.5);
            let (xi, zi) = (q.x as i32, q.y as i32);
            if p.in_map(xi, zi) && modular::free(p, xi - 1, zi - 1, 3, 3, 0) {
                kit::rock_outcrop(p, xi, zi, 1.3, 1.1);
            }
        }
    }
    if let Some(dm) = &m.dam {
        build_dam(p, dm);
    }
    let mut rng = LandRng::new((seed as u32) ^ 0x3a0b_d4e5);
    let mut r = move || rng.next_f64() as f32;
    if !m.benches.is_empty() {
        dress_steps(p, lay, m, mc, &mut r);
        return;
    }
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
            // (the dam's gully ends on the ledge over the gorge: no way on from it but back down)
            if m.dam.is_some() {
                continue;
            }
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
        if m.dam.is_some() {
            continue;
        }
        for f in [0.35f32, 0.65] {
            let at = e + (m.fort - e) * f + (m.fort - e).perp().normalize_or_zero() * 3.0;
            boulder(p, at.x, at.y, 1.5);
        }
    }
}

/// «Altopiano a gradoni»: sandbags along each terrace's rim (every rim a line to take and hold), boulders at the
/// cliffs' feet and on the shoulders, the covered way from cover to cover (the start to the first gully, each gully's
/// top to the next one's foot, the last to the fort and on to the exit) and the stone houses (M8).
fn dress_steps(p: &mut Plot, lay: &Layout, m: &Mount, mc: &MountCfg, r: &mut dyn FnMut() -> f32) {
    let n = lay.side;
    let nf = n as f32;
    let col = |x: f32| (x.max(0.0) as usize).min(n - 1);
    let boulder = |p: &mut Plot, x: f32, z: f32, big: f32| {
        let (xi, zi) = (x as i32, z as i32);
        if p.in_map(xi, zi) && modular::free(p, xi - 2, zi - 2, 5, 5, 1) {
            kit::rock_outcrop(p, xi, zi, f64::from(big), f64::from(big * 0.9));
            p.cover.push([xi, zi]);
        }
    };
    let k = m.benches.len().max(1);
    for bn in &m.benches {
        // the rim's line: 4 m of sandbags every 10 m, 3 m back from the edge, but on the road's hillside
        let mut x = 8.0;
        while x < nf - 12.0 {
            let xi = col(x);
            if bn.sector[xi] != HILLSIDE && bn.sector[col(x + 4.0)] != HILLSIDE {
                let (bx, bz) = (x as i32, (bn.rim[xi] + 3.0) as i32);
                if modular::free(p, bx, bz, 4, 1, 0) {
                    let g = p.ground(bx, bz);
                    modular::sandbags(p, bx, bz, 4, true, g);
                    p.cover.push([bx + 2, bz]);
                }
            }
            x += 10.0;
        }
        // the scree at the cliff's foot, the shoulder's few boulders
        for _ in 0..(mc.boulders[1] as usize).div_ceil(k) + 2 {
            let x = 8.0 + r() * (nf - 16.0);
            let xi = col(x);
            let (dz, big) = (2.0 + r() * 5.0, 1.5 + r() * 1.0);
            if bn.sector[xi] == CLIFF {
                boulder(p, x, bn.rim[xi] - bn.run[xi] - dz, big);
            }
        }
        for _ in 0..(mc.boulders[2] as usize).max(2) {
            let x = r() * nf;
            let xi = col(x);
            if bn.sector[xi] == SHOULDER {
                boulder(p, x, bn.rim[xi] - r() * bn.run[xi], 1.4 + r() * 0.6);
            }
        }
    }
    // a few on each terrace, cover between its rim and the next face's foot
    for (j, bn) in m.benches.iter().enumerate() {
        for _ in 0..8 {
            let x = 10.0 + r() * (nf - 20.0);
            let xi = col(x);
            let up = m.benches.get(j + 1).map_or(nf - 10.0, |nx| nx.rim[xi] - nx.run[xi] - 4.0);
            let z = bn.rim[xi] + 8.0 + r() * (up - bn.rim[xi] - 8.0).max(1.0);
            boulder(p, x, z, 1.5 + r() * 0.6);
        }
    }
    // the valley's boulders, below the first face
    let first = &m.benches[0];
    for _ in 0..mc.boulders[0] {
        let x = 8.0 + r() * (nf - 16.0);
        let xi = col(x);
        let z = 30.0 + r() * (first.rim[xi] - first.run[xi] - 36.0).max(1.0);
        boulder(p, x, z, 1.6 + r() * 0.9);
    }
    // the covered way, a boulder every 14-20 m, the sides in turn
    let way = |p: &mut Plot, from: Vec2, to: Vec2, r: &mut dyn FnMut() -> f32| {
        let (dir, len) = ((to - from).normalize_or(Vec2::Y), from.distance(to));
        let (mut d, mut side) = (12.0f32, 1.0f32);
        while d < len - 8.0 {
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
    let ups: Vec<(Vec2, Vec2)> = m.gullies.iter().take(k).filter_map(|gl| gl.first().copied().zip(gl.last().copied())).collect();
    let mut from = lay.start;
    for &(a, e) in &ups {
        way(p, from, a, r);
        boulder(p, a.x - 5.0, a.y - 4.0, 1.7);
        boulder(p, a.x + 5.0, a.y - 5.0, 1.6);
        from = e;
    }
    way(p, from, m.fort, r);
    way(p, m.fort, lay.exit, r);
    // beside the road across every terrace, not on its ramps (seeds 1, 3: 44-54 m bare across a terrace)
    if let Some(w) = lay.ways.first() {
        let pts = &w.pts;
        let on_ramp = |j: usize| m.benches.iter().any(|bn| (bn.climb.0.saturating_sub(3)..=bn.climb.1 + 3).contains(&j));
        let mut j = 6usize;
        let mut side = 1.0f32;
        while j + 1 < pts.len() {
            if on_ramp(j) {
                j += 1;
                continue;
            }
            let dir = (pts[j + 1] - pts[j]).normalize_or(Vec2::Y);
            for sd in [side, -side] {
                let q = pts[j] + dir.perp() * sd * 8.0;
                let (xi, zi) = (q.x as i32, q.y as i32);
                if q.distance(m.fort) > 16.0 && p.in_map(xi, zi) && modular::free(p, xi - 2, zi - 2, 5, 5, 1) {
                    boulder(p, q.x, q.y, 1.5 + r() * 0.5);
                    break;
                }
            }
            side = -side;
            j += 8;
        }
    }
    for &(h, village) in &m.homes {
        if village {
            stone_village(p, m, h, r);
        } else {
            malga(p, h, r);
        }
    }
}

/// A footprint `w` × `d` near `at` (within `reach` metres) on ground that varies 1 m at most under it and is free; its
/// corner and ground.
fn flat_spot(p: &Plot, at: Vec2, w: i32, d: i32, reach: i32, r: &mut dyn FnMut() -> f32) -> Option<(i32, i32, i32)> {
    for k in 0..30 {
        let s = if k == 0 { 0 } else { reach };
        let x0 = at.x as i32 - w / 2 + ((r() - 0.5) * 2.0 * s as f32) as i32;
        let z0 = at.y as i32 - d / 2 + ((r() - 0.5) * 2.0 * s as f32) as i32;
        let hs = [p.ground(x0, z0), p.ground(x0 + w - 1, z0), p.ground(x0, z0 + d - 1), p.ground(x0 + w - 1, z0 + d - 1), p.ground(x0 + w / 2, z0 + d / 2)];
        let (lo, hi) = (hs.iter().min().copied().unwrap_or(0), hs.iter().max().copied().unwrap_or(0));
        if p.in_map(x0, z0) && p.in_map(x0 + w, z0 + d) && hi - lo <= 1 && modular::free(p, x0 - 1, z0 - 1, w + 2, d + 2, 1) {
            return Some((x0, z0, p.area_g(x0, z0, w, d)));
        }
    }
    None
}

/// A stone house: walls of grey stone (concrete's), a wooden or tiled gable roof (M8).
fn stone_house(p: &mut Plot, x0: i32, z0: i32, w: i32, d: i32, g: i32, floors: i32, face: [f64; 2], name: &'static str, ruin: Option<f64>, wood_roof: bool) {
    p.level_ground(x0 - 1, z0 - 1, w + 2, d + 2, g, 1);
    let h = House {
        name,
        wall: fm::CONC,
        corner: Some(fm::CONC),
        roof: Roof::Gable,
        roof_t: Some(if wood_roof { fm::WOOD } else { fm::TILE }),
        floors,
        lived: Some(Lived::Folk),
        ruin,
        face,
        ..Default::default()
    };
    house::build(p, x0, z0, w, d, g, &h);
}

/// A malga (M8): the herders' stone house, its stable beside it and a dry-stone wall before them.
fn malga(p: &mut Plot, at: Vec2, r: &mut dyn FnMut() -> f32) {
    let Some((x0, z0, g)) = flat_spot(p, at, 20, 9, 8, r) else { return };
    let floors = 1 + i32::from(r() < 0.4);
    stone_house(p, x0, z0, 9, 7, g, floors, [0.0, -1.0], "malga", None, true);
    let ruin = if r() < 0.5 { Some(0.3 + f64::from(r()) * 0.3) } else { None };
    stone_house(p, x0 + 11, z0, 9, 6, g, 1, [0.0, -1.0], "stalla", ruin, true);
    if modular::free(p, x0, z0 - 4, 14, 1, 0) {
        kit::perim_wall(p, x0, z0 - 4, 14, true, g, fm::CONC);
        p.cover.push([x0 + 7, z0 - 4]);
    }
}

/// A village in steps (M8): stone houses on both sides of its lane of steps (a gully up the face), a row under the
/// face's foot and two over its rim, so the upper houses look over the lower roofs.
fn stone_village(p: &mut Plot, m: &Mount, at: Vec2, r: &mut dyn FnMut() -> f32) {
    let n = p.n as usize;
    let Some(bn) = m.benches.iter().min_by(|a, b| {
        let xi = (at.x.max(0.0) as usize).min(n - 1);
        (a.rim[xi] - at.y).abs().total_cmp(&(b.rim[xi] - at.y).abs())
    }) else {
        return;
    };
    let xi = (at.x.max(0.0) as usize).min(n - 1);
    let (rim, run) = (bn.rim[xi], bn.run[xi]);
    let rows = [rim - run - 4.0 - 7.0, rim + 4.0, rim + 4.0 + 10.0];
    for (row, &z) in rows.iter().enumerate() {
        for side in [-1.0f32, 1.0] {
            for slot in 0..2 {
                let (w, d) = (7 + (r() * 3.0) as i32, 7);
                let off = 4.5 + slot as f32 * 10.0 + w as f32 / 2.0;
                let c = Vec2::new(at.x + side * off, z + d as f32 / 2.0);
                if let Some((x0, z0, g)) = flat_spot(p, c, w, d, 2, r) {
                    let floors = if row == 0 { 1 + (r() * 2.0) as i32 } else { 2 + (r() * 2.0) as i32 };
                    let ruin = if r() < 0.3 { Some(0.35 + f64::from(r()) * 0.3) } else { None };
                    stone_house(p, x0, z0, w, d, g, floors.min(3), [f64::from(-side), 0.0], "casa di pietra", ruin, false);
                }
            }
        }
    }
}

/// The dam (M7): concrete from a metre under its foot to its crest; its sluice gate a slot of rusty steel through it
/// from foot to crest, a niche 1 m deep at its foot in the downstream face (where a charge goes), hazard stripes over
/// the niche (the weak point reads from above).
/// One structure, so the blast that opens the gate lets the lake through (src/world/flood.rs wakes on the edits) and
/// what the gate held up may fall.
fn build_dam(p: &mut Plot, dm: &Dam) {
    let li = p.idx(dm.ledge.x as i32, dm.ledge.y as i32);
    let foot = f64::from(p.land.hf[li]);
    let crest = foot + f64::from(dm.crest - dm.floor);
    let gate_top = foot + f64::from(dm.gate_h);
    let x0 = (if dm.side > 0.0 { dm.x } else { dm.x - dm.w }).round() as i32;
    let (z0, z1) = (dm.z[0] as i32, dm.z[1] as i32);
    let w = dm.w.round() as i32;
    let g = foot.floor() as i32;
    let s = p.new_struct("diga", x0, z0, w, z1 - z0, g, (crest.ceil() as i32 - g).max(1) + 1, 1, None);
    p.structs[s].obj = true;
    let f = f64::from(p.f);
    let step = 1.0 / f;
    let mut y = foot - 1.0 + step / 2.0;
    while y < crest {
        let mut z = f64::from(z0) + step / 2.0;
        while z < f64::from(z1) {
            let mut x = f64::from(x0) + step / 2.0;
            while x < f64::from(x0 + w) {
                let u = (x - f64::from(dm.x)) * f64::from(dm.side);
                let on_gate = z >= f64::from(dm.gate_z[0]) && z < f64::from(dm.gate_z[1]);
                let m = if on_gate && y >= foot {
                    if u < 1.0 && y < gate_top {
                        0
                    } else if u < 0.5 && y < gate_top + 0.5 {
                        fm::STRIPE
                    } else {
                        fm::RUST
                    }
                } else {
                    fm::CONC
                };
                if m != 0 {
                    p.fput(x, y, z, m);
                }
                x += step;
            }
            z += step;
        }
        y += step;
    }
    for z in z0..z1 {
        for x in x0..x0 + w {
            if p.in_map(x, z) {
                let i = p.idx(x, z);
                p.bld[i] = true;
            }
        }
    }
    p.keep_area(x0, z0, w, z1 - z0, 1);
}

/// What the lake does when its gate gives way, on the stage's 1 m ground `hf` and water `wt` (M7's test in the
/// generator): its water, poured at `from` (the ledge), runs down to the lowest ground it reaches and fills up from
/// there. Returns the level it settles at and the cells under it; `None` if it spills over somewhere lower before the
/// lake is spent (the flood would run off, not stand). `held` marks the cells it cannot go into (the lake, the dam).
pub fn flood_pour(hf: &[f32], wt: &[f32], n: usize, from: Vec2, held: &dyn Fn(usize) -> bool) -> Option<(f32, Vec<bool>)> {
    use std::cmp::Reverse;
    use std::collections::BinaryHeap;
    let volume: f32 = (0..n * n).filter(|&i| wt[i] >= 0.0).map(|i| (wt[i] - hf[i]).max(0.0)).sum();
    let at = |p: Vec2| (p.x.max(0.0) as usize).min(n - 1) + n * (p.y.max(0.0) as usize).min(n - 1);
    let next = |i: usize| {
        let (x, z) = (i % n, i / n);
        [(x > 0).then(|| i - 1), (x + 1 < n).then(|| i + 1), (z > 0).then(|| i - n), (z + 1 < n).then(|| i + n)]
    };
    // down: every cell it reaches going no higher, and the lowest of them
    let mut seen = vec![false; n * n];
    let first = at(from);
    let mut stack = vec![first];
    seen[first] = true;
    let mut low = first;
    while let Some(i) = stack.pop() {
        if hf[i] < hf[low] {
            low = i;
        }
        for j in next(i).into_iter().flatten() {
            if !seen[j] && !held(j) && hf[j] <= hf[i] + 0.05 {
                seen[j] = true;
                stack.push(j);
            }
        }
    }
    // up: from the lowest cell, the cells it covers in the order of their height, the level rising with the volume
    let key = |h: f32| (h * 1000.0) as i64;
    let mut under = vec![false; n * n];
    let mut queued = vec![false; n * n];
    let mut heap = BinaryHeap::new();
    heap.push(Reverse((key(hf[low]), low)));
    queued[low] = true;
    let (mut level, mut count, mut left) = (hf[low], 0usize, volume);
    while let Some(Reverse((_, i))) = heap.pop() {
        let h = hf[i];
        // (a hollow under the level past a low lip is the same pool, the floor's roll: seed 3; a drop past 0.6 m is
        // the water running off somewhere lower)
        if h < level - 0.6 {
            return None;
        }
        if h < level {
            left -= level - h;
            if left <= 0.0 {
                return Some((level, under));
            }
        }
        if count > 0 && h > level {
            let need = (h - level) * count as f32;
            if need >= left {
                return Some((level + left / count as f32, under));
            }
            left -= need;
        }
        level = level.max(h);
        under[i] = true;
        count += 1;
        let (x, z) = (i % n, i / n);
        if x == 0 || z == 0 || x + 1 == n || z + 1 == n {
            return None;
        }
        for j in next(i).into_iter().flatten() {
            if !queued[j] && !held(j) {
                queued[j] = true;
                heap.push(Reverse((key(hf[j]), j)));
            }
        }
    }
    Some((level + left / count.max(1) as f32, under))
}
