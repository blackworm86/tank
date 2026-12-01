// PROTOTYPE - NOT FOR PRODUCTION
// S4.1, the collapse solver's first step (S4-SOLVER.md sections 3, 4 and 12): zones, the marks a change leaves on
// them, the dense copy of a zone, the flood fill from the anchors on a worker thread and the detached components it
// finds. In S4.1 a detached component turns to dust (it is taken out of the world, with a puff of smoke); statics
// come in S4.2 and rigid pieces from S4.3 on.
//
// S4.5 (S4-SOLVER.md section 6): a detached component of at least collapse_min voxels is not dust any more. The worker
// that analysed it also writes its recipe: cut on a grid of max_side voxels (random origin) when a side is longer,
// each part with its voxels, its greedy boxes (at most max_boxes, at half and quarter resolution when there are more)
// and its weight. The main thread then gives birth to the parts from the bottom up (`take_piece`): the voxels that
// still exist go into the piece's volume and out of the world.
//
// Zones: every map column belongs to one zone at most. The building zones come from worldgen, in order; rubble
// zones (8 x 8 m tiles) are added later, so a higher index is a younger zone. A built voxel (id >= 16) is anchored
// when natural ground (id 1-6) is under it or beside it; in the one-voxel border of the copy a built voxel of an
// older zone anchors as well (rubble leans on the building, never the other way round). Water counts as air.

use std::time::Instant;

use bevy::math::{IVec3, Vec3};
use bevy::prelude::Resource;
use bevy::tasks::{AsyncComputeTaskPool, Task, futures::check_ready};
use serde::Deserialize;

use crate::statics::{self, StaticsParams, Util};
use crate::voxel::{B, BUILT_MIN, Cell, EDIT_ADDED, EDIT_COL, EDIT_DAMAGED, EDIT_REMOVED, EDIT_SHIFT, VoxelWorld, solid};
use crate::worldgen::Zone;

/// spike.toml `[collapse]` (S4-SOLVER.md section 15).
#[derive(Deserialize, Clone, Debug)]
pub struct CollapseCfg {
    pub enabled: bool,
    /// Under this many voxels a detached component is dust (`collapse_min`).
    pub collapse_min: u32,
    /// Seconds between two statics ticks; a damage-only or addition mark waits for the next one (`struct_settle`).
    pub struct_settle: f32,
    /// Least seconds between two analyses of the same zone after a removal.
    pub min_gap_s: f32,
    /// Zones in analysis at once (DESIGN.md section 6).
    pub max_jobs: usize,
    /// Zone copies a frame on the main thread (S4-SOLVER.md section 3).
    pub max_copies: usize,
    /// Side of a rubble zone, metres.
    pub rubble_tile_m: f32,
    /// Smoke puffs a component turned to dust gives, at most, and the density of each.
    pub dust_puffs: u32,
    pub dust_amount: f32,
    /// S4.2, the statics (js/structs.js staticsFail @fc9b0d0, DESIGN.md section 9).
    pub statics_span: f32,
    pub statics_load: f32,
    pub statics_moment: f32,
    /// In voxels (the JS 0.3 m x 4).
    pub statics_tip: f32,
    pub statics_iter: u32,
    pub struct_weak: f32,
    /// Seconds a zone creaks before what fails gives way, times 0.5-1.5 at random (collapse_delay).
    pub collapse_delay: f32,
    /// Seed of that random factor.
    pub creak_seed: u64,
    /// S4.5: a piece is cut on a grid of this many voxels when a side is longer (DESIGN.md section 4), and has at most
    /// this many boxes (S4-SOLVER.md section 6).
    pub max_side: u32,
    pub max_boxes: usize,
    /// S4.8 (S4-SOLVER.md section 13): a component of more than `big_voxels` voxels is cut on a grid of `big_side`
    /// instead (the 12-storey tower's top was born as two pieces of 48,000 voxels: 120 pieces awake at the peak, steps
    /// of 5 ms, set-downs of 40,000 voxels). The water tower (2,500) and the house's corner (2,200) stay whole.
    #[serde(default = "big_side")]
    pub big_side: u32,
    #[serde(default = "big_voxels")]
    pub big_voxels: u32,
    /// S4.5: the one cap of the world's edits on the main thread a frame, ms (S4-SOLVER.md section 10); births stop
    /// `commit_reserve_ms` short of it (the frame's one commit comes after), except one that waited `birth_late_s`.
    pub edit_cap_ms: f32,
    pub commit_reserve_ms: f32,
    pub birth_late_s: f32,
    /// Frames a birth waits at most for the physics tiles under its box.
    pub birth_wait_frames: u32,
    /// S4.6, the impact and the break (S4-SOLVER.md section 8): the least jump of velocity that is an impact (m/s);
    /// the block side collapse_chunk x sqrt(7 / v) voxels between break_side_min and break_side_max (twice for a
    /// material that bends); blocks come off within break_r_s x v metres of the point (at least break_r_min_m), at most
    /// break_blocks an impact; collapse_frac of the crack voxels and a block under collapse_block voxels turn to rubble.
    pub break_v: f32,
    pub collapse_chunk: f32,
    pub break_side_min: i32,
    pub break_side_max: i32,
    pub break_r_s: f32,
    pub break_r_min_m: f32,
    pub break_blocks: usize,
    pub collapse_frac: f32,
    pub collapse_block: u32,
    /// Steps a piece waits after its birth or its last impact before another; steps the blocks of one break ignore
    /// each other.
    pub impact_cooldown: u64,
    pub kin_steps: u64,
    /// The impact crater: a piece of at least crater_min voxels faster than crater_v digs a sphere of radius
    /// collapse_impact x cbrt(volume m^3) x v / 7, at most crater_max_m.
    pub crater_min: u32,
    pub crater_v: f32,
    pub collapse_impact: f32,
    pub crater_max_m: f32,
    /// S4.6, the set-down (section 9): a piece awake longer than max_life_s is set down anyway; samples a frame; seconds
    /// a set-down piece waits at most for the tiles that hold what it wrote; columns a rubble heap spreads.
    pub max_life_s: f32,
    pub set_down_samples: u64,
    pub hold_wait_s: f32,
    pub heap_r: i32,
    /// S4.6, the regulator and the caps (section 10): over regulator_ms of physics a frame on average (30 frames), the
    /// rubble threshold doubles and regulator_set_downs of the oldest awake pieces are set down a frame; awake pieces
    /// at most (the atlas's slots are the other cap).
    pub regulator_ms: f64,
    pub regulator_set_downs: usize,
    pub awake_cap: usize,
    /// S4.6: a piece of fewer voxels than this is poured as rubble when it comes to rest, not set down whole (the tiny
    /// blocks of section 9).
    pub pour_below: u32,
}

/// What the worker needs for the recipes (S4.5).
#[derive(Clone, Copy, Debug)]
pub struct RecipeCfg {
    pub min: u32,
    pub side: u32,
    pub big_side: u32,
    pub big_voxels: u32,
    pub boxes: usize,
    pub seed: u64,
}

fn big_side() -> u32 {
    32
}

fn big_voxels() -> u32 {
    8192
}

impl CollapseCfg {
    pub fn recipe(&self) -> RecipeCfg {
        RecipeCfg {
            min: self.collapse_min,
            side: self.max_side.max(1),
            big_side: self.big_side.max(1),
            big_voxels: self.big_voxels,
            boxes: self.max_boxes.max(1),
            seed: self.creak_seed,
        }
    }
}

/// The statics tables of the materials and the rules of `[collapse]`.
pub fn statics_params(c: &CollapseCfg, mats: &crate::materials::MaterialTable, vm: f32) -> StaticsParams {
    StaticsParams::new(mats, c.statics_span, c.statics_load, c.statics_moment, c.statics_tip, c.struct_weak, c.statics_iter, vm)
}

/// A scripted cut (S4.1 evidence): every voxel of the zone's footprint between band_m[0] and band_m[1] metres above
/// its base is taken out, at `frame` frames after the warm-up. S4.5: `xz_m` [x0, z0, x1, z1] metres from the zone's
/// corner limits it to a box (one leg of the water tower).
#[derive(Deserialize, Clone, Debug)]
pub struct CutCfg {
    pub zone: String,
    pub band_m: [f32; 2],
    #[serde(default)]
    pub frame: u32,
    #[serde(default)]
    pub xz_m: Option<[f32; 4]>,
}

/// When a zone is due for analysis.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Due {
    No,
    /// Damage or an addition: at the next statics tick.
    Settle,
    /// A removal (or a settle tick passed): as soon as `min_gap_s` since the last start allows.
    Now,
}

pub struct ZoneState {
    pub zone: Zone,
    /// Voxel removals and additions seen in the zone (S4-SOLVER.md section 4: the result stays valid while
    /// `added` does not change).
    pub removed: u32,
    pub added: u32,
    pub due: Due,
    /// When the pending mark was first made (older marks go first).
    pub marked_at: f32,
    pub last_start: f32,
    pub busy: bool,
    /// S4.2: while the zone creaks, until when, and the result waiting for it.
    pub creak_until: Option<f32>,
    pub pending: Option<Analysis>,
    /// S4.6: a rubble zone (made where a piece is set down or rubble is poured outside the buildings): its analysis is
    /// the flood alone, no statics. A piece set down came to rest under the physics already; the statics of the JS
    /// never saw a landed piece (it became a heap), and on a lying wooden frame they failed a third of it.
    pub rubble: bool,
}

pub const NO_ZONE: u16 = u16::MAX;

/// The zones and the column map.
pub struct Zones {
    pub nx: usize,
    pub nz: usize,
    /// Zone index of each column (x + nx * z), NO_ZONE for none.
    pub col: Vec<u16>,
    pub list: Vec<ZoneState>,
}

impl Zones {
    pub fn new(nx: usize, nz: usize) -> Self {
        Self { nx, nz, col: vec![NO_ZONE; nx * nz], list: Vec::new() }
    }

    /// The building zones of the generator, in order.
    pub fn from_gen(nx: usize, nz: usize, zones: &[Zone]) -> Self {
        let mut z = Self::new(nx, nz);
        for q in zones {
            z.add(q.clone());
        }
        z
    }

    /// Adds a zone, claiming the free columns of its footprint. Returns its index and how many columns it got.
    pub fn add(&mut self, zone: Zone) -> (usize, usize) {
        let i = self.list.len();
        assert!(i < NO_ZONE as usize, "too many zones");
        let mut got = 0;
        for z in zone.lo[2].max(0)..zone.hi[2].min(self.nz as i32) {
            for x in zone.lo[0].max(0)..zone.hi[0].min(self.nx as i32) {
                let c = &mut self.col[x as usize + self.nx * z as usize];
                if *c == NO_ZONE {
                    *c = i as u16;
                    got += 1;
                }
            }
        }
        self.list.push(ZoneState {
            zone,
            removed: 0,
            added: 0,
            due: Due::No,
            marked_at: 0.0,
            last_start: f32::NEG_INFINITY,
            busy: false,
            creak_until: None,
            pending: None,
            rubble: false,
        });
        (i, got)
    }

    /// The zone of the rubble tile holding column (x, z): the column's zone if it has one, else a new tile zone
    /// (`tile` voxels a side) claiming the tile's free columns, its copy starting at height `lo_y`.
    pub fn rubble_zone(&mut self, x: i32, z: i32, tile: i32, lo_y: i32) -> Option<usize> {
        if let Some(i) = self.at(x, z) {
            return Some(i);
        }
        if x < 0 || z < 0 || x >= self.nx as i32 || z >= self.nz as i32 {
            return None;
        }
        let (tx, tz) = (x / tile * tile, z / tile * tile);
        let zone = Zone {
            name: format!("macerie {},{}", tx / tile, tz / tile),
            lo: [tx, lo_y, tz],
            hi: [(tx + tile).min(self.nx as i32), lo_y + 1, (tz + tile).min(self.nz as i32)],
            base: lo_y,
        };
        let i = self.add(zone).0;
        self.list[i].rubble = true;
        Some(i)
    }

    pub fn at(&self, x: i32, z: i32) -> Option<usize> {
        if x < 0 || z < 0 || x >= self.nx as i32 || z >= self.nz as i32 {
            return None;
        }
        let c = self.col[x as usize + self.nx * z as usize];
        (c != NO_ZONE).then_some(c as usize)
    }

    /// Marks the zones the logged changes fall in: each change also marks the zones of the four columns beside it,
    /// since taking out ground next to a building takes away an anchor.
    pub fn mark(&mut self, edits: &[u32], now: f32) {
        for &e in edits {
            let kind = e >> EDIT_SHIFT;
            let c = (e & EDIT_COL) as usize;
            let (x, z) = ((c % self.nx) as i32, (c / self.nx) as i32);
            let mut seen = [usize::MAX; 5];
            for (k, (dx, dz)) in [(0, 0), (1, 0), (-1, 0), (0, 1), (0, -1)].into_iter().enumerate() {
                let Some(i) = self.at(x + dx, z + dz) else { continue };
                if seen[..k].contains(&i) {
                    continue;
                }
                seen[k] = i;
                let s = &mut self.list[i];
                if s.due == Due::No {
                    s.marked_at = now;
                }
                match kind {
                    EDIT_REMOVED => {
                        s.removed += 1;
                        s.due = Due::Now;
                    }
                    EDIT_ADDED | EDIT_DAMAGED => {
                        if kind == EDIT_ADDED {
                            s.added += 1;
                        }
                        if s.due == Due::No {
                            s.due = Due::Settle;
                        }
                    }
                    _ => {}
                }
            }
        }
    }
}

// ---- The copy ----------------------------------------------------------------------------------------------------

/// Column classes of a copy.
const COL_FOREIGN: u8 = 0;
const COL_MEMBER: u8 = 1;
const COL_OLDER: u8 = 2;

/// A zone copied out of the world: its footprint plus one voxel all round, from one under its lowest ground to one
/// over its highest voxel (the height is read again from the height map each time).
pub struct ZoneCopy {
    pub zone: usize,
    pub org: [i32; 3],
    pub n: [usize; 3],
    /// (material, damage) per voxel, index i at 2i and 2i + 1: the bricks' own layout, so a brick row is one copy.
    pub vox: Vec<u8>,
    /// COL_* per column of the copy (x + n[0] * z).
    pub col_class: Vec<u8>,
    /// The zone's `added` counter when copied.
    pub added: u32,
    /// S4.6: a rubble zone: the flood alone, no statics.
    pub rubble: bool,
    pub copy_ms: f64,
}

pub fn copy_zone(world: &VoxelWorld, zones: &Zones, zi: usize) -> ZoneCopy {
    let t0 = Instant::now();
    let zs = &zones.list[zi];
    let z = &zs.zone;
    let d = world.dims.map(|v| v as i32);
    let (x0, x1) = ((z.lo[0] - 1).max(0), (z.hi[0] + 1).min(d[0]));
    let (z0, z1) = ((z.lo[2] - 1).max(0), (z.hi[2] + 1).min(d[2]));
    let mut top = 0;
    for zz in z0..z1 {
        for xx in x0..x1 {
            top = top.max(world.heights[xx as usize + world.dims[0] * zz as usize] as i32);
        }
    }
    let y0 = (z.lo[1] - 1).max(0);
    let y1 = (top + 1).min(d[1]).max(y0 + 1);
    let org = [x0, y0, z0];
    let n = [(x1 - x0) as usize, (y1 - y0) as usize, (z1 - z0) as usize];
    let len = n[0] * n[1] * n[2];
    let mut vox = vec![0u8; 2 * len];
    let bi = B as i32;
    for cz in z0 / bi..=(z1 - 1) / bi {
        for cy in y0 / bi..=(y1 - 1) / bi {
            for cx in x0 / bi..=(x1 - 1) / bi {
                let cell = world.cell(world.cell_index(cx as usize, cy as usize, cz as usize));
                let (ax, bx) = (x0.max(cx * bi), x1.min(cx * bi + bi));
                let (ay, by) = (y0.max(cy * bi), y1.min(cy * bi + bi));
                let (az, bz) = (z0.max(cz * bi), z1.min(cz * bi + bi));
                match cell {
                    Cell::Empty(_) => {}
                    Cell::Uniform(m) => {
                        for zz in az..bz {
                            for yy in ay..by {
                                let row = n[0] * ((yy - y0) as usize + n[1] * (zz - z0) as usize);
                                for p in vox[2 * (row + (ax - x0) as usize)..2 * (row + (bx - x0) as usize)].chunks_exact_mut(2) {
                                    p[0] = m;
                                }
                            }
                        }
                    }
                    Cell::Brick(b) => {
                        let br = world.brick(b);
                        for zz in az..bz {
                            for yy in ay..by {
                                let row = n[0] * ((yy - y0) as usize + n[1] * (zz - z0) as usize);
                                let lrow = B * ((yy - cy * bi) as usize + B * (zz - cz * bi) as usize);
                                let (l0, l1) = (2 * (lrow + (ax - cx * bi) as usize), 2 * (lrow + (bx - cx * bi) as usize));
                                let i0 = 2 * (row + (ax - x0) as usize);
                                vox[i0..i0 + (l1 - l0)].copy_from_slice(&br[l0..l1]);
                            }
                        }
                    }
                }
            }
        }
    }
    let mut col_class = vec![COL_FOREIGN; n[0] * n[2]];
    for zz in 0..n[2] {
        for xx in 0..n[0] {
            col_class[xx + n[0] * zz] = match zones.at(x0 + xx as i32, z0 + zz as i32) {
                Some(i) if i == zi => COL_MEMBER,
                Some(i) if i < zi => COL_OLDER,
                _ => COL_FOREIGN,
            };
        }
    }
    ZoneCopy { zone: zi, org, n, vox, col_class, added: zs.added, rubble: zs.rubble, copy_ms: t0.elapsed().as_secs_f64() * 1000.0 }
}

// ---- The analysis (worker thread) -----------------------------------------------------------------------------------

/// A detached component: its voxels (indices into the copy), how many, and its box (world voxels, hi exclusive).
/// S4.5: the recipe of its pieces (empty for dust), and the voxels of parts too small to be pieces (dust).
pub struct Component {
    pub count: u32,
    pub lo: [i32; 3],
    pub hi: [i32; 3],
    pub voxels: Vec<u32>,
    pub parts: Vec<Recipe>,
    pub crumbs: Vec<u32>,
}

/// S4.5, one piece to be born (S4-SOLVER.md section 6): its volume's corner in the world and size (voxels), the
/// voxels it takes (indices into the volume, x + sx * (y + sy * z)), its boxes (volume voxels, [lo, hi)) at
/// resolution `res`, and its weight at analysis time (sum of the materials' P).
#[derive(Clone, Debug)]
pub struct Recipe {
    pub zone: usize,
    pub lo: IVec3,
    pub size: IVec3,
    pub cells: Vec<u32>,
    pub boxes: Vec<(IVec3, IVec3)>,
    pub res: i32,
    #[allow(dead_code)] // the birth weighs what still exists (`take_piece`); the tests read this one
    pub weight: f32,
}

pub struct Analysis {
    pub zone: usize,
    pub org: [i32; 3],
    pub n: [usize; 3],
    pub added: u32,
    /// Built voxels of the zone in the copy.
    pub members: u32,
    /// Detached before any statics (cut off by the damage itself): they go at once.
    pub components: Vec<Component>,
    /// S4.2: the voxels the statics failed, over all rounds (copy indices), and what the later floods found cut off
    /// once they were gone. Both wait for the creak (collapse_delay).
    pub failed: Vec<u32>,
    pub fallen: Vec<Component>,
    /// The ratios of the first round: how hard the zone works as it stands.
    pub util: Util,
    /// ms of each round of statics, and of the first flood fill.
    pub round_ms: Vec<f64>,
    pub flood_ms: f64,
    pub copy_ms: f64,
    pub analysis_ms: f64,
}

impl Analysis {
    /// Whether the statics left anything to fail.
    pub fn gives_way(&self) -> bool {
        !self.failed.is_empty() || !self.fallen.is_empty()
    }

    /// World voxel of copy index i.
    pub fn world_of(&self, i: u32) -> IVec3 {
        let [nx, ny, _] = self.n;
        let i = i as usize;
        IVec3::new(self.org[0] + (i % nx) as i32, self.org[1] + ((i / nx) % ny) as i32, self.org[2] + (i / (nx * ny)) as i32)
    }
}

const ST_EMPTY: u8 = 0;
const ST_ANCHOR: u8 = statics::ST_ANCHOR;
const ST_LOOSE: u8 = 2;
const ST_HELD: u8 = statics::ST_HELD;
const ST_FREE: u8 = 4;

/// The analysis of a zone copy: the flood fill of S4-SOLVER.md section 4 (from every anchor through the zone's built
/// voxels, 6 neighbours, then a second fill over the built voxels it did not reach, one component each), then the
/// rounds of statics of section 5.
pub fn analyse(c: &ZoneCopy, p: &StaticsParams) -> Analysis {
    let t0 = Instant::now();
    let (mut st, members) = states(c);
    let t1 = Instant::now();
    let components = flood(&mut st, c.n, c.org);
    let flood_ms = t1.elapsed().as_secs_f64() * 1000.0;
    // S4.2: up to `iter` rounds of statics: what fails is taken out of the copy, the flood runs again over what is
    // left, and what it no longer reaches falls with it (S4-SOLVER.md section 5, "Giri").
    let (mut failed, mut fallen, mut util, mut round_ms) = (Vec::new(), Vec::new(), Util::default(), Vec::new());
    for r in 0..if c.rubble { 0 } else { p.iter } {
        let t = Instant::now();
        let mut u = Util::default();
        let bad = statics::fail(c.n, &st, &c.vox, p, &mut u);
        round_ms.push(t.elapsed().as_secs_f64() * 1000.0);
        if r == 0 {
            util = u;
        }
        if bad.is_empty() {
            break;
        }
        for &i in &bad {
            st[i as usize] = ST_EMPTY;
        }
        failed.extend(bad);
        for s in st.iter_mut() {
            if *s == ST_HELD {
                *s = ST_LOOSE;
            }
        }
        fallen.extend(flood(&mut st, c.n, c.org));
    }
    Analysis {
        zone: c.zone,
        org: c.org,
        n: c.n,
        added: c.added,
        members,
        components,
        failed,
        fallen,
        util,
        round_ms,
        flood_ms,
        copy_ms: c.copy_ms,
        analysis_ms: t0.elapsed().as_secs_f64() * 1000.0,
    }
}

/// S4.6, the check at the end of a test (S4-SOLVER.md section 11): the voxels of zone zi that a flood from its anchors
/// does not reach (floating), counted over a fresh copy of the world.
pub fn floating(world: &VoxelWorld, zones: &Zones, zi: usize) -> u32 {
    let c = copy_zone(world, zones, zi);
    let (mut st, _) = states(&c);
    flood(&mut st, c.n, c.org).iter().map(|k| k.count).sum()
}

/// The states of a copy before the flood: natural ground and older zones' built voxels anchor, the zone's own built
/// voxels are loose; and how many of those.
fn states(c: &ZoneCopy) -> (Vec<u8>, u32) {
    let [nx, ny, nz] = c.n;
    let len = nx * ny * nz;
    let mut st = vec![ST_EMPTY; len];
    let mut members = 0u32;
    for z in 0..nz {
        for y in 0..ny {
            let row = nx * (y + ny * z);
            for x in 0..nx {
                let i = row + x;
                let m = c.vox[2 * i];
                if !solid(m) {
                    continue;
                }
                st[i] = if m < BUILT_MIN {
                    ST_ANCHOR
                } else {
                    match c.col_class[x + nx * z] {
                        COL_MEMBER => {
                            members += 1;
                            ST_LOOSE
                        }
                        COL_OLDER => ST_ANCHOR,
                        // S4.6/S4.7: rubble leans on any built voxel beside it, a younger zone's too. Debris set down
                        // later beside it is as solid as debris set down before; with the building rule the two halves
                        // of a heap in two rubble zones cut each other off and were born again and again.
                        _ if c.rubble => ST_ANCHOR,
                        _ => ST_EMPTY,
                    }
                };
            }
        }
    }
    (st, members)
}

/// The fill from the anchors over `st` (ST_LOOSE zone voxels become ST_HELD), then one component for each group of
/// zone voxels it did not reach (they become ST_FREE).
fn flood(st: &mut [u8], n: [usize; 3], org: [i32; 3]) -> Vec<Component> {
    let [nx, ny, nz] = n;
    let (sy, sz) = (nx, nx * ny);
    let len = nx * ny * nz;
    // Seeds: zone voxels with an anchor under them or beside them (not over them).
    let mut stack: Vec<u32> = Vec::new();
    for z in 0..nz {
        for y in 0..ny {
            let row = nx * (y + ny * z);
            for x in 0..nx {
                let i = row + x;
                if st[i] != ST_LOOSE {
                    continue;
                }
                let held = (y > 0 && st[i - sy] == ST_ANCHOR)
                    || (x > 0 && st[i - 1] == ST_ANCHOR)
                    || (x + 1 < nx && st[i + 1] == ST_ANCHOR)
                    || (z > 0 && st[i - sz] == ST_ANCHOR)
                    || (z + 1 < nz && st[i + sz] == ST_ANCHOR);
                if held {
                    st[i] = ST_HELD;
                    stack.push(i as u32);
                }
            }
        }
    }
    let neighbours = |i: usize, out: &mut [usize; 6]| -> usize {
        let (x, y, z) = (i % nx, (i / nx) % ny, i / sz);
        let mut k = 0;
        if x > 0 {
            out[k] = i - 1;
            k += 1;
        }
        if x + 1 < nx {
            out[k] = i + 1;
            k += 1;
        }
        if y > 0 {
            out[k] = i - sy;
            k += 1;
        }
        if y + 1 < ny {
            out[k] = i + sy;
            k += 1;
        }
        if z > 0 {
            out[k] = i - sz;
            k += 1;
        }
        if z + 1 < nz {
            out[k] = i + sz;
            k += 1;
        }
        k
    };
    let mut nb = [0usize; 6];
    while let Some(i) = stack.pop() {
        let k = neighbours(i as usize, &mut nb);
        for &j in &nb[..k] {
            if st[j] == ST_LOOSE {
                st[j] = ST_HELD;
                stack.push(j as u32);
            }
        }
    }
    let mut components = Vec::new();
    for start in 0..len {
        if st[start] != ST_LOOSE {
            continue;
        }
        st[start] = ST_FREE;
        stack.push(start as u32);
        let mut voxels = Vec::new();
        let (mut lo, mut hi) = ([i32::MAX; 3], [i32::MIN; 3]);
        while let Some(i) = stack.pop() {
            let iu = i as usize;
            voxels.push(i);
            let p = [(iu % nx) as i32, ((iu / nx) % ny) as i32, (iu / sz) as i32];
            for k in 0..3 {
                lo[k] = lo[k].min(p[k] + org[k]);
                hi[k] = hi[k].max(p[k] + org[k] + 1);
            }
            let k = neighbours(iu, &mut nb);
            for &j in &nb[..k] {
                if st[j] == ST_LOOSE {
                    st[j] = ST_FREE;
                    stack.push(j as u32);
                }
            }
        }
        components.push(Component { count: voxels.len() as u32, lo, hi, voxels, parts: Vec::new(), crumbs: Vec::new() });
    }
    components
}

// ---- S4.5: the recipes (worker thread) --------------------------------------------------------------------------------

/// Writes the recipe of every component of the analysis with at least `rc.min` voxels (S4-SOLVER.md section 6): cut
/// on a grid of `rc.side` voxels with a random origin when a side is longer, parts sorted from the bottom up, each with
/// its greedy boxes and weight. A part under `rc.min` voxels is dust (`crumbs`).
pub fn recipes(a: &mut Analysis, c: &ZoneCopy, p: &StaticsParams, rc: &RecipeCfg) {
    let (zone, org, n) = (a.zone, a.org, a.n);
    let world_of = |i: u32| {
        let i = i as usize;
        IVec3::new(org[0] + (i % n[0]) as i32, org[1] + ((i / n[0]) % n[1]) as i32, org[2] + (i / (n[0] * n[1])) as i32)
    };
    let mut seq = 0u64;
    for comp in a.components.iter_mut().chain(a.fallen.iter_mut()) {
        if comp.count < rc.min {
            continue;
        }
        seq += 1;
        let lo = IVec3::from(comp.lo);
        let ext = IVec3::from(comp.hi) - lo;
        let side = if comp.count > rc.big_voxels { rc.big_side } else { rc.side } as i32;
        // The grid's origin: random in [0, side) on each axis that needs cutting (splitmix of seed, zone, box).
        let mut h = rc.seed ^ (zone as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ (seq << 32) ^ (comp.lo[0] as u64) << 40 ^ (comp.lo[2] as u64) << 20 ^ comp.lo[1] as u64;
        let mut next = || {
            h = h.wrapping_add(0x9E37_79B9_7F4A_7C15);
            let mut z = h;
            z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            z ^ (z >> 31)
        };
        let off = IVec3::new(
            if ext.x > side { (next() % side as u64) as i32 } else { 0 },
            if ext.y > side { (next() % side as u64) as i32 } else { 0 },
            if ext.z > side { (next() % side as u64) as i32 } else { 0 },
        );
        let key = |w: IVec3| -> IVec3 {
            let d = w - lo;
            IVec3::new(
                if ext.x > side { (d.x + side - off.x).div_euclid(side) } else { 0 },
                if ext.y > side { (d.y + side - off.y).div_euclid(side) } else { 0 },
                if ext.z > side { (d.z + side - off.z).div_euclid(side) } else { 0 },
            )
        };
        let mut groups: std::collections::BTreeMap<(i32, i32, i32), Vec<(IVec3, u32)>> = std::collections::BTreeMap::new();
        for &i in &comp.voxels {
            let w = world_of(i);
            let k = key(w);
            groups.entry((k.y, k.z, k.x)).or_default().push((w, i));
        }
        for (_, vox) in groups {
            if (vox.len() as u32) < rc.min {
                comp.crumbs.extend(vox.iter().map(|v| v.1));
                continue;
            }
            let (mut plo, mut phi) = (IVec3::MAX, IVec3::MIN);
            for &(w, _) in &vox {
                plo = plo.min(w);
                phi = phi.max(w + IVec3::ONE);
            }
            let size = phi - plo;
            let su = size.as_uvec3();
            let mut occ = vec![false; (su.x * su.y * su.z) as usize];
            let mut cells = Vec::with_capacity(vox.len());
            let mut weight = 0.0;
            for &(w, i) in &vox {
                let l = (w - plo).as_uvec3();
                let li = l.x + su.x * (l.y + su.y * l.z);
                occ[li as usize] = true;
                cells.push(li);
                weight += p.w[c.vox[2 * i as usize] as usize];
            }
            let (boxes, res) = part_boxes(&occ, size, rc.boxes);
            comp.parts.push(Recipe { zone, lo: plo, size, cells, boxes, res, weight });
        }
        comp.parts.sort_by_key(|r| (r.lo.y, r.lo.z, r.lo.x));
    }
}

/// The greedy boxes of a part's occupancy, at resolution 1, then 2, then 4 while there are more than `max` (a coarse
/// cell is solid when any voxel in it is): the boxes then cover a little more than the part. At a quarter the count
/// stands, whatever it is (S4-SOLVER.md section 6: coarser would fill a hollow frame whole). In volume voxels, [lo, hi).
pub fn part_boxes(occ: &[bool], size: IVec3, max: usize) -> (Vec<(IVec3, IVec3)>, i32) {
    let mut res = 1;
    loop {
        let n = (size + IVec3::splat(res - 1)) / res;
        let nu = n.as_uvec3();
        let mut g = vec![false; (nu.x * nu.y * nu.z) as usize];
        for z in 0..size.z {
            for y in 0..size.y {
                for x in 0..size.x {
                    if occ[(x + size.x * (y + size.y * z)) as usize] {
                        let q = IVec3::new(x, y, z) / res;
                        g[(q.x + n.x * (q.y + n.y * q.z)) as usize] = true;
                    }
                }
            }
        }
        let boxes = greedy(&g, n);
        if boxes.len() <= max || res >= 4 || n.max_element() <= 1 {
            let out = boxes.into_iter().map(|(a, b)| (a * res, (b * res).min(size))).collect();
            return (out, res);
        }
        res *= 2;
    }
}

/// Greedy boxes over a grid of n cells (x runs, grown along z, then along y), [lo, hi) in cells.
pub fn greedy(g: &[bool], n: IVec3) -> Vec<(IVec3, IVec3)> {
    let (nx, ny, nz) = (n.x as usize, n.y as usize, n.z as usize);
    let idx = |x: usize, y: usize, z: usize| x + nx * (y + ny * z);
    let mut used = vec![false; g.len()];
    let mut out = Vec::new();
    for y in 0..ny {
        for z in 0..nz {
            for x in 0..nx {
                if used[idx(x, y, z)] || !g[idx(x, y, z)] {
                    continue;
                }
                let free = |x: usize, y: usize, z: usize, used: &Vec<bool>| g[idx(x, y, z)] && !used[idx(x, y, z)];
                let mut x1 = x + 1;
                while x1 < nx && free(x1, y, z, &used) {
                    x1 += 1;
                }
                let mut z1 = z + 1;
                while z1 < nz && (x..x1).all(|xx| free(xx, y, z1, &used)) {
                    z1 += 1;
                }
                let mut y1 = y + 1;
                while y1 < ny && (z..z1).all(|zz| (x..x1).all(|xx| free(xx, y1, zz, &used))) {
                    y1 += 1;
                }
                for yy in y..y1 {
                    for zz in z..z1 {
                        for xx in x..x1 {
                            used[idx(xx, yy, zz)] = true;
                        }
                    }
                }
                out.push((IVec3::new(x as i32, y as i32, z as i32), IVec3::new(x1 as i32, y1 as i32, z1 as i32)));
            }
        }
    }
    out
}

/// S4.5, a piece born: its volume ((material, damage) a voxel, the atlas's layout), the voxels taken, their weight,
/// the most common material, and the box they came from (world voxels, hi exclusive).
pub struct Born {
    pub bytes: Vec<u8>,
    pub count: u32,
    pub weight: f32,
    pub mat: u8,
    pub lo: IVec3,
    pub hi: IVec3,
}

/// The birth of S4-SOLVER.md section 6, on the main thread: the recipe's voxels that still exist and are still built
/// go into the piece's volume and out of the world (tracking off: a whole part going cannot detach anything the
/// solver does not already know about). The caller counts them as removals of the zone.
pub fn take_piece(world: &mut VoxelWorld, r: &Recipe, weights: &[f32]) -> Born {
    let su = r.size.as_uvec3();
    let mut bytes = vec![0u8; 2 * (su.x * su.y * su.z) as usize];
    let track = world.track;
    world.track = false;
    let mut out = Born { bytes: Vec::new(), count: 0, weight: 0.0, mat: 0, lo: IVec3::MAX, hi: IVec3::MIN };
    let mut seen = [0u32; 256];
    for &li in &r.cells {
        let l = IVec3::new((li % su.x) as i32, ((li / su.x) % su.y) as i32, (li / (su.x * su.y)) as i32);
        let w = r.lo + l;
        let (m, d) = world.get(w.x, w.y, w.z);
        if m < BUILT_MIN {
            continue;
        }
        bytes[2 * li as usize] = m;
        bytes[2 * li as usize + 1] = d;
        world.set(w.x, w.y, w.z, 0, 0);
        out.count += 1;
        out.weight += weights[m as usize];
        seen[m as usize] += 1;
        out.lo = out.lo.min(w);
        out.hi = out.hi.max(w + IVec3::ONE);
    }
    world.track = track;
    out.mat = (0..256).max_by_key(|&m| seen[m]).unwrap_or(0) as u8;
    out.bytes = bytes;
    out
}

// ---- Applying a result (main thread) ----------------------------------------------------------------------------------

#[derive(Default, Debug)]
pub struct Applied {
    pub removed: usize,
    /// Components of at least collapse_min voxels (pieces from S4.3 on) and smaller ones (dust).
    pub pieces: usize,
    pub dust: usize,
    /// Voxels the statics failed (Part::Statics).
    pub failed: usize,
    /// Box of everything taken out, world voxels (hi exclusive).
    pub lo: IVec3,
    pub hi: IVec3,
    /// Where the dust puffs go, in voxels.
    pub puffs: Vec<Vec3>,
    /// S4.5: the pieces to be born, from the bottom up (when `apply` makes pieces).
    pub births: Vec<Recipe>,
    /// S4.6: half the voxels the statics failed (when `apply` makes pieces), as (where, material): poured as rubble
    /// under where they were (S4-SOLVER.md section 5, the other half is dust).
    pub crushed: Vec<(IVec3, u8)>,
}

/// S4.1: every detached component turns to dust. Only voxels that still exist and are still built go (the world may
/// have lost some since the copy). Tracking is off meanwhile: taking out a whole component cannot detach anything
/// else, so it is counted as a removal without a new mark. S4.5: with `pieces`, a component with a recipe stays in the
/// world and its parts come back in `births` (only its crumbs turn to dust).
pub fn apply(world: &mut VoxelWorld, zones: &mut Zones, a: &Analysis, cfg: &CollapseCfg, part: Part, pieces: bool) -> Applied {
    let mut out = Applied { lo: IVec3::MAX, hi: IVec3::MIN, ..Default::default() };
    let track = world.track;
    world.track = false;
    // Takes one voxel out if it is still there and still built; a puff every `step`.
    let take = |world: &mut VoxelWorld, out: &mut Applied, i: u32, puff: bool| {
        let p = a.world_of(i);
        if world.get(p.x, p.y, p.z).0 < BUILT_MIN {
            return;
        }
        world.set(p.x, p.y, p.z, 0, 0);
        out.removed += 1;
        out.lo = out.lo.min(p);
        out.hi = out.hi.max(p + IVec3::ONE);
        if puff {
            out.puffs.push(p.as_vec3() + Vec3::splat(0.5));
        }
    };
    let comps: &[Component] = match part {
        Part::Loose => &a.components,
        Part::Statics => {
            let step = (a.failed.len() / cfg.dust_puffs.max(1) as usize).max(1);
            for (k, &i) in a.failed.iter().enumerate() {
                let p = a.world_of(i);
                let m = world.get(p.x, p.y, p.z).0;
                let n = out.removed;
                take(world, &mut out, i, k % step == 0);
                if pieces && out.removed > n && k % 2 == 0 {
                    out.crushed.push((p, m));
                }
            }
            out.failed = a.failed.len();
            &a.fallen
        }
    };
    for comp in comps {
        let piece = comp.count >= cfg.collapse_min;
        if piece {
            out.pieces += 1
        } else {
            out.dust += 1
        }
        if pieces && !comp.parts.is_empty() {
            for &i in &comp.crumbs {
                take(world, &mut out, i, false);
            }
            out.births.extend(comp.parts.iter().cloned());
            continue;
        }
        let step = (comp.count / cfg.dust_puffs.max(1)).max(1) as usize;
        for (k, &i) in comp.voxels.iter().enumerate() {
            take(world, &mut out, i, piece && k % step == 0);
        }
    }
    world.track = track;
    zones.list[a.zone].removed += out.removed as u32;
    out
}

/// Which part of an analysis `apply` takes out: what the damage cut off (at once), or what the statics failed and
/// what that left cut off (after the creak).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Part {
    Loose,
    Statics,
}

/// A scripted cut: takes out the band of the named zone's footprint (or of its `xz_m` box). Returns the box cut
/// (world voxels, hi exclusive) and the solid voxels it held, None when no zone has that name.
pub fn cut(world: &mut VoxelWorld, zones: &Zones, c: &CutCfg, vm: f32) -> Option<(IVec3, IVec3, usize)> {
    let z = &zones.list.iter().find(|s| s.zone.name == c.zone)?.zone;
    let (y0, y1) = (z.base + (c.band_m[0] / vm).round() as i32, z.base + (c.band_m[1] / vm).round() as i32);
    let (mut lo, mut hi) = (IVec3::new(z.lo[0], y0, z.lo[2]), IVec3::new(z.hi[0], y1, z.hi[2]));
    if let Some([x0, z0, x1, z1]) = c.xz_m {
        let v = |m: f32| (m / vm).round() as i32;
        lo = IVec3::new(z.lo[0] + v(x0), y0, z.lo[2] + v(z0));
        hi = IVec3::new(z.lo[0] + v(x1), y1, z.lo[2] + v(z1));
    }
    let mut n = 0;
    for zz in lo.z..hi.z {
        for yy in lo.y..hi.y {
            for xx in lo.x..hi.x {
                n += solid(world.get(xx, yy, zz).0) as usize;
            }
        }
    }
    world.fill_box(lo.to_array(), hi.to_array(), 0);
    Some((lo, hi, n))
}

// ---- The resource the voxel mode keeps ----------------------------------------------------------------------------------

/// One analysis, for the log and the measurement row.
#[derive(Clone, Debug)]
pub struct JobRec {
    pub t: f32,
    pub zone: usize,
    pub cells: usize,
    pub members: u32,
    pub components: usize,
    pub removed: usize,
    pub copy_ms: f64,
    pub analysis_ms: f64,
    pub apply_ms: f64,
    /// False when an addition came in meanwhile and the result was thrown away.
    pub valid: bool,
    /// S4.2: ms of each round of statics, voxels failed, the zone's worst ratio in the first round.
    pub round_ms: Vec<f64>,
    pub failed: usize,
    pub worst: f32,
    /// What happened to the statics part: "" none, "creak" held for the creak, "fell" applied.
    pub what: &'static str,
}

impl JobRec {
    pub fn of(a: &Analysis, t: f32, valid: bool) -> Self {
        Self {
            t,
            zone: a.zone,
            cells: a.n.iter().product(),
            members: a.members,
            components: a.components.len(),
            removed: 0,
            copy_ms: a.copy_ms,
            analysis_ms: a.analysis_ms,
            apply_ms: 0.0,
            valid,
            round_ms: a.round_ms.clone(),
            failed: a.failed.len(),
            worst: a.util.worst(),
            what: "",
        }
    }
}

/// What to do with the statics part of an analysis (S4-SOLVER.md section 5, "Giri e scricchiolio").
pub enum Next {
    /// Nothing fails.
    Stands,
    /// The zone starts to creak: dust at these voxels (world), the result waits.
    Creak(Vec<IVec3>),
    /// Still creaking: the result waits (it replaces the one before).
    Wait,
    /// The creak is over: apply it now.
    Fall(Analysis),
}

#[derive(Resource)]
pub struct Collapse {
    pub cfg: CollapseCfg,
    pub zones: Zones,
    pub params: std::sync::Arc<StaticsParams>,
    pub jobs: Vec<Task<Analysis>>,
    pub settle_acc: f32,
    pub t: f32,
    pub log: Vec<JobRec>,
    rng: u64,
    /// S4.5: the parts waiting to be born, oldest first (with the time they were queued and frames waited for tiles).
    pub births: std::collections::VecDeque<(Recipe, f32, u32)>,
}

impl Collapse {
    pub fn new(cfg: CollapseCfg, zones: Zones, params: StaticsParams) -> Self {
        let rng = cfg.creak_seed | 1;
        Self { cfg, zones, params: std::sync::Arc::new(params), jobs: Vec::new(), settle_acc: 0.0, t: 0.0, log: Vec::new(), rng, births: Default::default() }
    }

    /// xorshift64*, in [0, 1).
    fn rand(&mut self) -> f32 {
        let mut x = self.rng;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.rng = x;
        ((x.wrapping_mul(0x2545_f491_4f6c_dd1d) >> 40) as f32) / (1u64 << 24) as f32
    }

    /// The statics part of a fresh analysis, the creak of the JS structCheck: the first time a zone has something
    /// that fails it creaks for collapse_delay x (0.5-1.5) with dust, and the result waits; once the creak is over
    /// the next result falls.
    pub fn statics_step(&mut self, a: Analysis) -> Next {
        if !a.gives_way() {
            let s = &mut self.zones.list[a.zone];
            s.creak_until = None;
            s.pending = None;
            return Next::Stands;
        }
        let creak = self.zones.list[a.zone].creak_until;
        match creak {
            None => {
                let until = self.t + self.cfg.collapse_delay * (0.5 + self.rand());
                let step = (a.failed.len() / self.cfg.dust_puffs.max(1) as usize).max(1);
                let puffs = a.failed.iter().step_by(step).map(|&i| a.world_of(i)).collect();
                let zi = a.zone;
                let s = &mut self.zones.list[zi];
                s.creak_until = Some(until);
                s.pending = Some(a);
                Next::Creak(puffs)
            }
            Some(u) if self.t < u => {
                let zi = a.zone;
                self.zones.list[zi].pending = Some(a);
                Next::Wait
            }
            Some(_) => {
                let s = &mut self.zones.list[a.zone];
                s.creak_until = None;
                s.pending = None;
                Next::Fall(a)
            }
        }
    }

    /// The results whose creak is over: still valid (no addition since) they fall; else the zone is checked again.
    /// After a fall the zone is checked again at once, so the collapse goes on storey by storey.
    pub fn ripe(&mut self) -> Vec<Analysis> {
        let t = self.t;
        let mut out = Vec::new();
        for s in &mut self.zones.list {
            if s.busy || s.pending.is_none() || s.creak_until.is_some_and(|u| t < u) {
                continue;
            }
            let a = s.pending.take().unwrap();
            s.creak_until = None;
            if s.added == a.added {
                out.push(a);
            }
            s.due = Due::Now;
            s.marked_at = t;
        }
        out
    }

    /// The finished analyses; a result whose zone saw an addition meanwhile is thrown away and the zone marked
    /// again (S4-SOLVER.md section 4).
    pub fn collect(&mut self) -> Vec<Analysis> {
        let mut done = Vec::new();
        let mut i = 0;
        while i < self.jobs.len() {
            if let Some(a) = check_ready(&mut self.jobs[i]) {
                drop(self.jobs.swap_remove(i));
                let s = &mut self.zones.list[a.zone];
                s.busy = false;
                if s.added != a.added {
                    s.due = Due::Now;
                    self.log.push(JobRec::of(&a, self.t, false));
                    continue;
                }
                done.push(a);
            } else {
                i += 1;
            }
        }
        done
    }

    /// Advances the clock, marks the zones the world's logged changes fall in, and starts the analyses that are due:
    /// oldest mark first, at most max_jobs running and max_copies copies this frame. Returns the copies made.
    pub fn dispatch(&mut self, world: &mut VoxelWorld, dt: f32) -> usize {
        self.t += dt;
        let mut edits = std::mem::take(&mut world.edits);
        self.zones.mark(&edits, self.t);
        edits.clear();
        world.edits = edits;
        self.settle_acc += dt;
        if self.settle_acc >= self.cfg.struct_settle {
            self.settle_acc = (self.settle_acc - self.cfg.struct_settle).min(self.cfg.struct_settle);
            for s in &mut self.zones.list {
                if s.due == Due::Settle {
                    s.due = Due::Now;
                }
            }
        }
        let mut ready: Vec<usize> = (0..self.zones.list.len())
            .filter(|&i| {
                let s = &self.zones.list[i];
                s.due == Due::Now && !s.busy && self.t - s.last_start >= self.cfg.min_gap_s
            })
            .collect();
        ready.sort_by(|&a, &b| self.zones.list[a].marked_at.total_cmp(&self.zones.list[b].marked_at));
        let mut copies = 0;
        for zi in ready {
            if self.jobs.len() >= self.cfg.max_jobs || copies >= self.cfg.max_copies {
                break;
            }
            let copy = copy_zone(world, &self.zones, zi);
            let s = &mut self.zones.list[zi];
            s.busy = true;
            s.due = Due::No;
            s.last_start = self.t;
            let p = self.params.clone();
            let rc = self.cfg.recipe();
            self.jobs.push(AsyncComputeTaskPool::get().spawn(async move {
                let mut a = analyse(&copy, &p);
                recipes(&mut a, &copy, &p, &rc);
                a
            }));
            copies += 1;
        }
        copies
    }
}

// ---- Tests (S4-SOLVER.md section 11, the connectivity ones) ------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use crate::materials::id;

    fn cfg() -> CollapseCfg {
        CollapseCfg {
            enabled: true,
            collapse_min: 4,
            struct_settle: 0.3,
            min_gap_s: 0.1,
            max_jobs: 2,
            max_copies: 2,
            rubble_tile_m: 8.0,
            dust_puffs: 32,
            dust_amount: 0.6,
            statics_span: 1.0,
            statics_load: 1.0,
            statics_moment: 1.0,
            statics_tip: 1.2,
            statics_iter: 3,
            struct_weak: 0.8,
            collapse_delay: 0.7,
            creak_seed: 7,
            max_side: 64,
            max_boxes: 12,
            big_side: 32,
            big_voxels: 8192,
            edit_cap_ms: 4.0,
            commit_reserve_ms: 1.0,
            birth_late_s: 0.25,
            birth_wait_frames: 6,
            break_v: 3.0,
            collapse_chunk: 10.0,
            break_side_min: 2,
            break_side_max: 16,
            break_r_s: 0.5,
            break_r_min_m: 2.0,
            break_blocks: 32,
            collapse_frac: 0.15,
            collapse_block: 5,
            impact_cooldown: 15,
            kin_steps: 20,
            crater_min: 32,
            crater_v: 4.0,
            collapse_impact: 0.5,
            crater_max_m: 2.5,
            max_life_s: 8.0,
            set_down_samples: 100_000,
            hold_wait_s: 2.0,
            heap_r: 16,
            regulator_ms: 2.5,
            regulator_set_downs: 4,
            awake_cap: 256,
            pour_below: 32,
        }
    }

    /// 64^3 voxels, dirt up to y = 8.
    fn ground() -> VoxelWorld {
        let mut w = VoxelWorld::new([64, 64, 64], 4096, 64);
        w.fill_box([0, 0, 0], [64, 8, 64], id::DIRT);
        w
    }

    fn zone(name: &str, lo: [i32; 3], hi: [i32; 3]) -> Zone {
        Zone { name: name.into(), lo, hi, base: lo[1] }
    }

    fn run(w: &mut VoxelWorld, zones: &Zones, zi: usize) -> Analysis {
        w.commit();
        analyse(&copy_zone(w, zones, zi), &StaticsParams::off())
    }

    /// Two pillars and a slab on them: an arch.
    fn arch(w: &mut VoxelWorld) {
        w.fill_box([10, 8, 10], [12, 30, 12], id::CONC);
        w.fill_box([30, 8, 10], [32, 30, 12], id::CONC);
        w.fill_box([10, 30, 10], [32, 32, 12], id::CONC);
    }

    #[test]
    fn whole_arch_has_nothing_detached() {
        let mut w = ground();
        arch(&mut w);
        let zones = Zones::from_gen(64, 64, &[zone("arco", [8, 7, 8], [34, 32, 14])]);
        let a = run(&mut w, &zones, 0);
        assert!(a.components.is_empty());
        assert_eq!(a.members, 2 * 2 * 22 * 2 + 22 * 2 * 2);
    }

    #[test]
    fn cut_pillar_detaches_what_it_held() {
        let mut w = ground();
        w.fill_box([10, 8, 10], [12, 30, 12], id::CONC);
        w.fill_box([4, 30, 4], [20, 32, 20], id::CONC);
        let zones = Zones::from_gen(64, 64, &[zone("pilastro", [4, 7, 4], [20, 32, 20])]);
        w.fill_box([10, 15, 10], [12, 16, 12], id::AIR);
        let a = run(&mut w, &zones, 0);
        assert_eq!(a.components.len(), 1);
        let c = &a.components[0];
        assert_eq!(c.count, 2 * 2 * 14 + 16 * 16 * 2, "the pillar above the cut and the slab");
        assert_eq!((c.lo, c.hi), ([4, 16, 4], [20, 32, 20]));
    }

    #[test]
    fn cut_arch_leg_still_stands_on_the_other() {
        let mut w = ground();
        arch(&mut w);
        let zones = Zones::from_gen(64, 64, &[zone("arco", [8, 7, 8], [34, 32, 14])]);
        w.fill_box([10, 15, 10], [12, 16, 12], id::AIR);
        let a = run(&mut w, &zones, 0);
        assert!(a.components.is_empty(), "the cut leg hangs from the slab: connected");
    }

    #[test]
    fn crumbs_are_dust_and_apply_takes_everything_out() {
        let mut w = ground();
        w.fill_box([20, 20, 20], [22, 21, 21], id::BRICK); // 2 voxels in the air
        w.fill_box([30, 20, 30], [33, 23, 33], id::BRICK); // 27 voxels in the air
        let mut zones = Zones::from_gen(64, 64, &[zone("aria", [16, 7, 16], [40, 30, 40])]);
        let a = run(&mut w, &zones, 0);
        assert_eq!(a.components.len(), 2);
        w.track = true;
        let out = apply(&mut w, &mut zones, &a, &cfg(), Part::Loose, false);
        assert_eq!((out.removed, out.pieces, out.dust), (29, 1, 1));
        assert!(!out.puffs.is_empty() && out.puffs.len() <= 32);
        assert_eq!(w.get(31, 21, 31).0, 0);
        assert!(w.edits.is_empty(), "apply leaves no mark");
        assert!(w.track, "and puts tracking back");
        assert_eq!(zones.list[0].removed, 29);
        let again = run(&mut w, &zones, 0);
        assert!(again.components.is_empty(), "nothing hangs after it");
    }

    #[test]
    fn apply_skips_voxels_already_gone() {
        let mut w = ground();
        w.fill_box([30, 20, 30], [33, 23, 33], id::BRICK);
        let mut zones = Zones::from_gen(64, 64, &[zone("aria", [16, 7, 16], [40, 30, 40])]);
        let a = run(&mut w, &zones, 0);
        w.set(31, 21, 31, 0, 0);
        w.set(32, 22, 32, id::DIRT, 0);
        let out = apply(&mut w, &mut zones, &a, &cfg(), Part::Loose, false);
        assert_eq!(out.removed, 25, "one gone, one no longer built");
        assert_eq!(w.get(32, 22, 32).0, id::DIRT);
    }

    #[test]
    fn older_zone_anchors_younger_not_the_reverse() {
        let mut w = ground();
        // A wall standing on the ground, and beside it a block touching the wall but not the ground.
        w.fill_box([10, 8, 10], [12, 30, 20], id::CONC);
        w.fill_box([12, 20, 12], [15, 23, 15], id::BRICK);
        let zones = Zones::from_gen(64, 64, &[zone("muro", [10, 7, 10], [12, 30, 20]), zone("macerie", [12, 7, 10], [20, 30, 20])]);
        assert!(run(&mut w, &zones, 1).components.is_empty(), "the block leans on the older wall");
        let zones = Zones::from_gen(64, 64, &[zone("macerie", [12, 7, 10], [20, 30, 20]), zone("muro", [10, 7, 10], [12, 30, 20])]);
        assert_eq!(run(&mut w, &zones, 0).components.len(), 1, "nothing leans on a younger zone");
    }

    #[test]
    fn water_is_air() {
        let mut w = ground();
        w.fill_box([20, 8, 20], [24, 12, 24], id::WATER);
        w.fill_box([20, 12, 20], [24, 13, 24], id::WOOD);
        let zones = Zones::from_gen(64, 64, &[zone("zattera", [20, 7, 20], [24, 13, 24])]);
        assert_eq!(run(&mut w, &zones, 0).components.len(), 1, "a raft on water is not anchored");
    }

    #[test]
    fn ground_beside_anchors_ground_over_does_not() {
        let mut w = ground();
        // A built voxel in a hole, with dirt only over it.
        w.fill_box([29, 0, 29], [32, 8, 32], id::AIR);
        w.set(30, 7, 30, id::DIRT, 0);
        w.set(30, 6, 30, id::CONC, 0);
        let zones = Zones::from_gen(64, 64, &[zone("sotto", [30, 0, 30], [31, 8, 31])]);
        assert_eq!(run(&mut w, &zones, 0).components.len(), 1, "hanging under ground is not anchored");
        w.set(31, 6, 30, id::DIRT, 0);
        assert!(run(&mut w, &zones, 0).components.is_empty(), "ground beside it holds it");
    }

    #[test]
    fn only_additions_invalidate_a_result() {
        let mut w = ground();
        w.track = true;
        let mut zones = Zones::from_gen(64, 64, &[zone("z", [8, 7, 8], [40, 40, 40])]);
        w.fill_box([10, 8, 10], [12, 20, 12], id::CONC);
        zones.mark(&std::mem::take(&mut w.edits), 0.0);
        let (r0, a0) = (zones.list[0].removed, zones.list[0].added);
        assert_eq!(a0, 2 * 12 * 2);
        assert_eq!(zones.list[0].due, Due::Settle, "an addition waits for the settle tick");
        w.set(10, 19, 10, 0, 0);
        zones.mark(&std::mem::take(&mut w.edits), 0.1);
        assert_eq!(zones.list[0].added, a0, "a removal leaves the result valid");
        assert_eq!(zones.list[0].removed, r0 + 1);
        assert_eq!(zones.list[0].due, Due::Now, "a removal is analysed at once");
        w.set(10, 18, 10, id::CONC, 200);
        zones.mark(&std::mem::take(&mut w.edits), 0.2);
        assert_eq!(zones.list[0].added, a0, "damage is not an addition");
        w.set(10, 30, 10, id::BRICK, 0);
        zones.mark(&std::mem::take(&mut w.edits), 0.3);
        assert_eq!(zones.list[0].added, a0 + 1);
    }

    #[test]
    fn a_change_beside_a_zone_marks_it() {
        let mut w = ground();
        w.track = true;
        let mut zones = Zones::from_gen(64, 64, &[zone("z", [10, 7, 10], [20, 30, 20])]);
        w.set(20, 7, 15, 0, 0); // ground just outside the footprint
        zones.mark(&std::mem::take(&mut w.edits), 0.0);
        assert_eq!(zones.list[0].due, Due::Now);
        w.set(25, 7, 15, 0, 0);
        zones.list[0].due = Due::No;
        zones.mark(&std::mem::take(&mut w.edits), 0.0);
        assert_eq!(zones.list[0].due, Due::No, "far away: not marked");
    }

    #[test]
    fn every_column_in_one_zone_at_most() {
        let mut zones = Zones::new(64, 64);
        let (_, a) = zones.add(zone("a", [0, 0, 0], [20, 10, 20]));
        let (_, b) = zones.add(zone("b", [10, 0, 10], [30, 10, 30]));
        assert_eq!(a, 400);
        assert_eq!(b, 400 - 100, "the overlap stays with the first");
        assert_eq!(zones.at(15, 15), Some(0));
        assert_eq!(zones.at(25, 25), Some(1));
        assert_eq!(zones.rubble_zone(5, 5, 32, 8), Some(0), "a column already in a zone keeps it");
        let r = zones.rubble_zone(5, 25, 32, 8).unwrap();
        assert_eq!(r, 2, "a free column gets a new rubble tile");
        assert_eq!(zones.at(5, 25), Some(2));
        assert_eq!(zones.at(31, 31), Some(2), "the whole tile 0-32 where it is free");
        assert_eq!((zones.at(15, 15), zones.at(25, 25)), (Some(0), Some(1)), "taken columns stay where they were");
        assert_eq!(zones.at(40, 40), None);
    }

    #[test]
    fn copy_matches_the_world() {
        let mut w = ground();
        arch(&mut w);
        w.set(11, 20, 11, id::CONC, 99);
        w.commit();
        let zones = Zones::from_gen(64, 64, &[zone("arco", [9, 7, 9], [33, 32, 13])]);
        let c = copy_zone(&w, &zones, 0);
        assert_eq!(c.org, [8, 6, 8]);
        assert_eq!(c.n, [26, 27, 6], "one voxel of border, top from the height map + 1");
        for z in 0..c.n[2] {
            for y in 0..c.n[1] {
                for x in 0..c.n[0] {
                    let i = x + c.n[0] * (y + c.n[1] * z);
                    let p = [c.org[0] + x as i32, c.org[1] + y as i32, c.org[2] + z as i32];
                    assert_eq!((c.vox[2 * i], c.vox[2 * i + 1]), w.get(p[0], p[1], p[2]), "at {p:?}");
                }
            }
        }
    }

    /// Every structure the generator builds is connected to the ground at rest.
    #[test]
    fn generated_structures_have_nothing_detached() {
        let cfg = crate::load_config_from(&std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/spike.toml")));
        let mats = crate::materials::MaterialTable::from_list(&cfg.material).unwrap();
        let mut w = VoxelWorld::from_cfg(&cfg.world);
        let out = crate::worldgen::generate(&mut w, &cfg.map, cfg.world.voxel_m, &mats);
        w.rebuild();
        let zones = Zones::from_gen(w.dims[0], w.dims[2], &out.zones);
        let params = statics_params(cfg.collapse.as_ref().unwrap(), &mats, cfg.world.voxel_m);
        for (i, s) in zones.list.iter().enumerate() {
            let a = analyse(&copy_zone(&w, &zones, i), &params);
            assert!(a.members > 0, "{} has no voxels", s.zone.name);
            let loose: u32 = a.components.iter().map(|c| c.count).sum();
            assert_eq!(a.components.len(), 0, "{}: {loose} voxels detached at rest", s.zone.name);
            // S4.2: and it stands at rest under the statics (S4-SOLVER.md sections 11 and 14, point 1).
            let at: Vec<(IVec3, u8)> = a.failed.iter().take(40).map(|&i| {
                let p = a.world_of(i);
                (p - IVec3::new(s.zone.lo[0], s.zone.base, s.zone.lo[2]), w.get(p.x, p.y, p.z).0)
            }).collect();
            assert!(!a.gives_way(), "{}: {} voxels fail at rest, {:?}; (from the corner at the base, material) {at:?}", s.zone.name, a.failed.len(), a.util);
            assert!(a.util.worst() < 1.0, "{}: {:?}", s.zone.name, a.util);
        }
    }

    /// CONC as in DESIGN.md section 9, statics on, 3 rounds.
    fn conc_params() -> StaticsParams {
        let mut p = StaticsParams::off();
        let c = id::CONC as usize;
        (p.w[c], p.c[c], p.m[c], p.s[c]) = (1.0, 400.0, 150.0, 24.0);
        p.iter = 3;
        p
    }

    #[test]
    fn rounds_take_the_cascade() {
        // A post with a slab reaching out on one side only: the post tips and fails in the first round; the slab and
        // the block on it, no longer reached from the ground, fall with it in the second flood.
        let mut w = ground();
        w.fill_box([10, 8, 10], [12, 20, 12], id::CONC);
        w.fill_box([10, 20, 10], [24, 21, 12], id::CONC);
        w.fill_box([21, 21, 10], [24, 23, 12], id::CONC);
        let zones = Zones::from_gen(64, 64, &[zone("mensola", [8, 7, 8], [26, 30, 14])]);
        w.commit();
        let a = analyse(&copy_zone(&w, &zones, 0), &conc_params());
        assert!(a.components.is_empty(), "nothing cut off by damage");
        assert!(a.util.tip > 1.0, "{:?}", a.util);
        assert!(!a.failed.is_empty() && !a.fallen.is_empty(), "failed {}, fallen {}", a.failed.len(), a.fallen.len());
        let fallen: u32 = a.fallen.iter().map(|c| c.count).sum();
        assert_eq!(a.failed.len() as u32 + fallen, a.members, "everything goes, between the rounds");
        assert!(a.round_ms.len() >= 2);
    }

    #[test]
    fn a_rubble_zone_has_the_flood_but_no_statics() {
        // The tipping post of `rounds_take_the_cascade`, set down as rubble: it came to rest under the physics, so it
        // stays; a block floating over it still comes off.
        let mut w = ground();
        w.fill_box([10, 8, 10], [12, 20, 12], id::CONC);
        w.fill_box([10, 20, 10], [24, 21, 12], id::CONC);
        w.fill_box([21, 21, 10], [24, 23, 12], id::CONC);
        w.fill_box([30, 12, 30], [32, 14, 32], id::CONC);
        let mut zones = Zones::new(64, 64);
        let zi = zones.rubble_zone(10, 10, 32, 7).unwrap();
        assert!(zones.list[zi].rubble);
        w.commit();
        let a = analyse(&copy_zone(&w, &zones, zi), &conc_params());
        assert!(a.failed.is_empty() && a.fallen.is_empty() && a.round_ms.is_empty(), "no statics in a rubble zone");
        assert_eq!(a.components.len(), 1, "the floating block still comes off");
    }

    #[test]
    fn rubble_leans_on_a_younger_zone_a_building_does_not() {
        // A slab lying over two zones' columns, on the ground only in the younger zone's.
        let mut w = ground();
        w.fill_box([10, 8, 10], [30, 9, 12], id::CONC);
        w.fill_box([25, 8, 10], [30, 9, 12], id::AIR);
        w.fill_box([25, 9, 10], [30, 10, 12], id::CONC);
        w.fill_box([10, 9, 10], [25, 10, 12], id::CONC);
        w.fill_box([10, 8, 10], [25, 9, 12], id::AIR);
        w.fill_box([25, 8, 10], [30, 9, 12], id::CONC);
        let mut zones = Zones::new(64, 64);
        let old = zones.rubble_zone(10, 10, 15, 7).unwrap();
        zones.add(zone("giovane", [15, 7, 8], [32, 10, 14]));
        w.commit();
        assert!(analyse(&copy_zone(&w, &zones, old), &conc_params()).components.is_empty(), "rubble leans on the younger zone");
        zones.list[old].rubble = false;
        assert_eq!(analyse(&copy_zone(&w, &zones, old), &StaticsParams::off()).components.len(), 1, "a building does not");
    }

    #[test]
    fn creak_holds_then_falls() {
        let mut w = ground();
        w.fill_box([10, 8, 10], [12, 20, 12], id::CONC);
        w.fill_box([10, 20, 10], [24, 21, 12], id::CONC);
        let zones = Zones::from_gen(64, 64, &[zone("mensola", [8, 7, 8], [26, 30, 14])]);
        w.commit();
        let mut col = Collapse::new(cfg(), zones, conc_params());
        let a = analyse(&copy_zone(&w, &col.zones, 0), &col.params);
        assert!(matches!(col.statics_step(a), Next::Creak(ref p) if !p.is_empty()), "first it creaks");
        let until = col.zones.list[0].creak_until.unwrap();
        assert!((0.35..=1.05).contains(&until), "0.7 x 0.5-1.5, got {until}");
        assert!(col.ripe().is_empty(), "not yet");
        let a = analyse(&copy_zone(&w, &col.zones, 0), &col.params);
        assert!(matches!(col.statics_step(a), Next::Wait), "a new result while it creaks waits");
        col.t = until + 0.01;
        let ripe = col.ripe();
        assert_eq!(ripe.len(), 1, "after the creak it falls");
        assert_eq!(col.zones.list[0].due, Due::Now, "and the zone is checked again");
        let out = apply(&mut w, &mut col.zones, &ripe[0], &col.cfg, Part::Statics, false);
        assert!(out.removed > 0 && out.failed > 0);
        // Once it has all gone, the next check finds nothing.
        let a = analyse(&copy_zone(&w, &col.zones, 0), &col.params);
        assert!(!a.gives_way(), "nothing left: it stands");
        assert!(matches!(col.statics_step(a), Next::Stands));
    }

    /// S4.5: a beam 150 voxels long cut off its pillar is cut on the 64 grid; every part fits a 64^3 slot, the parts
    /// hold every voxel (or crumbs), come from the bottom up, and their boxes cover every voxel.
    #[test]
    fn a_long_component_is_cut_into_parts_of_64_at_most() {
        let mut w = VoxelWorld::new([160, 64, 64], 8192, 64);
        w.fill_box([0, 0, 0], [160, 8, 64], id::DIRT);
        w.fill_box([10, 8, 10], [12, 30, 12], id::CONC);
        w.fill_box([4, 30, 10], [154, 32, 13], id::CONC);
        let zones = Zones::from_gen(160, 64, &[zone("trave", [4, 7, 10], [154, 32, 13])]);
        w.fill_box([10, 12, 10], [12, 13, 12], id::AIR);
        w.commit();
        let c = copy_zone(&w, &zones, 0);
        let mut a = analyse(&c, &StaticsParams::off());
        recipes(&mut a, &c, &StaticsParams::off(), &cfg().recipe());
        assert_eq!(a.components.len(), 1);
        let comp = &a.components[0];
        assert!(comp.parts.len() >= 3, "150 voxels on a 64 grid: {} parts", comp.parts.len());
        let held: usize = comp.parts.iter().map(|r| r.cells.len()).sum::<usize>() + comp.crumbs.len();
        assert_eq!(held, comp.count as usize, "every voxel is in a part or a crumb");
        for r in &comp.parts {
            assert!(r.size.max_element() <= 64, "part of {} fits a 64^3 slot", r.size);
            assert!(r.boxes.len() <= 12, "{} boxes", r.boxes.len());
            for &li in &r.cells {
                let s = r.size;
                let l = IVec3::new(li as i32 % s.x, (li as i32 / s.x) % s.y, li as i32 / (s.x * s.y));
                assert!(r.boxes.iter().any(|(a, b)| l.cmpge(*a).all() && l.cmplt(*b).all()), "voxel {l} is in a box");
            }
        }
        assert!(comp.parts.windows(2).all(|p| p[0].lo.y <= p[1].lo.y), "from the bottom up");
    }

    /// S4.8: a slab of 10,240 voxels (over big_voxels) cut off its pillar is cut on the grid of big_side, 32; a beam of
    /// 900 is not (the test above: 64).
    #[test]
    fn a_big_component_is_cut_into_parts_of_32_at_most() {
        let mut w = VoxelWorld::new([96, 64, 64], 8192, 64);
        w.fill_box([0, 0, 0], [96, 8, 64], id::DIRT);
        w.fill_box([30, 8, 20], [32, 30, 22], id::CONC);
        w.fill_box([4, 30, 4], [68, 34, 44], id::CONC);
        let zones = Zones::from_gen(96, 64, &[zone("solaio", [4, 7, 4], [68, 34, 44])]);
        w.fill_box([30, 12, 20], [32, 13, 22], id::AIR);
        w.commit();
        let c = copy_zone(&w, &zones, 0);
        let mut a = analyse(&c, &StaticsParams::off());
        recipes(&mut a, &c, &StaticsParams::off(), &cfg().recipe());
        let comp = a.components.iter().max_by_key(|k| k.count).unwrap();
        assert!(comp.count > 8192, "{} voxels", comp.count);
        assert!(comp.parts.len() >= 4, "64 x 40 on a 32 grid: {} parts", comp.parts.len());
        for r in &comp.parts {
            assert!(r.size.max_element() <= 32, "part of {} on the 32 grid", r.size);
        }
    }

    /// S4.5: a shape with more than 12 boxes goes to half resolution; the boxes still cover it.
    #[test]
    fn too_many_boxes_halve_the_resolution() {
        let size = IVec3::new(16, 16, 16);
        let mut occ = vec![false; 16 * 16 * 16];
        // A checker of 1-voxel posts: 64 boxes at full resolution.
        for z in 0..16 {
            for y in 0..16 {
                for x in 0..16 {
                    occ[x + 16 * (y + 16 * z)] = x % 2 == 0 && z % 2 == 0;
                }
            }
        }
        let (boxes, res) = part_boxes(&occ, size, 12);
        assert!(res >= 2 && boxes.len() <= 12, "{} boxes at resolution {res}", boxes.len());
        for (i, &o) in occ.iter().enumerate() {
            if o {
                let l = IVec3::new(i as i32 % 16, (i as i32 / 16) % 16, i as i32 / 256);
                assert!(boxes.iter().any(|(a, b)| l.cmpge(*a).all() && l.cmplt(*b).all()));
            }
        }
    }

    /// S4.5: a birth takes the recipe's voxels that still exist into the volume and out of the world; one that went
    /// meanwhile is not taken, the rest is conserved.
    #[test]
    fn a_birth_takes_the_voxels_that_still_exist() {
        let mut w = ground();
        w.fill_box([10, 8, 10], [12, 30, 12], id::CONC);
        w.fill_box([4, 30, 4], [20, 32, 20], id::BRICK);
        w.set(5, 31, 5, id::BRICK, 90);
        let zones = Zones::from_gen(64, 64, &[zone("pilastro", [4, 7, 4], [20, 32, 20])]);
        w.fill_box([10, 15, 10], [12, 16, 12], id::AIR);
        w.commit();
        let c = copy_zone(&w, &zones, 0);
        let mut a = analyse(&c, &StaticsParams::off());
        let mut weights = vec![0.0; 256];
        weights[id::CONC as usize] = 1.0;
        weights[id::BRICK as usize] = 0.5;
        let p = StaticsParams { w: weights.clone(), ..StaticsParams::off() };
        recipes(&mut a, &c, &p, &cfg().recipe());
        let r = &a.components[0].parts[0];
        assert_eq!(r.cells.len(), 2 * 2 * 14 + 16 * 16 * 2);
        assert!((r.weight - (56.0 + 256.0)).abs() < 1e-3, "weight {}", r.weight);
        // One voxel goes before the birth.
        w.set(19, 31, 19, 0, 0);
        let b = take_piece(&mut w, r, &weights);
        assert_eq!(b.count as usize, r.cells.len() - 1, "all but the one gone");
        assert_eq!(b.mat, id::BRICK);
        let mut left = 0;
        for z in 4..20 {
            for y in 16..32 {
                for x in 4..20 {
                    left += solid(w.get(x, y, z).0) as usize;
                }
            }
        }
        assert_eq!(left, 0, "the world is empty where the piece was");
        let l = IVec3::new(5, 31, 5) - r.lo;
        let li = (l.x + r.size.x * (l.y + r.size.y * l.z)) as usize;
        assert_eq!((b.bytes[2 * li], b.bytes[2 * li + 1]), (id::BRICK, 90), "material and damage carried over");
        let in_vol = b.bytes.chunks_exact(2).filter(|v| v[0] != 0).count();
        assert_eq!(in_vol, b.count as usize, "voxels conserved");
    }
}
