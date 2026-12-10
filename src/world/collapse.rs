//! The collapse solver (P3; the voxel spike's S4.1-S4.8, S4-SOLVER.md sections 3-6 and 10): zones, the marks a change
//! leaves on them, the dense copy of a zone, the flood fill from the anchors and the statics on a worker thread, and
//! the recipes of the pieces that fall.
//!
//! **Zones.** Every map column belongs to one zone at most. The buildings' zones come from the generator, in order;
//! rubble zones (tiles of `rubble_tile_m`) are added later, so a higher index is a younger zone. A built voxel is
//! anchored when natural ground is under it or beside it; in the one-voxel border of a copy a built voxel of an older
//! zone anchors as well (rubble leans on a building, never the other way round). Water counts as air.
//!
//! **Marks.** The world logs what each change did to its column ([`super::brickmap::Edit`]); a removal makes the zone
//! (and the zones of the four columns beside it) due at once, damage or an addition at the next statics tick
//! (`struct_settle`). A result is thrown away when the zone saw an addition while it was being worked out.
//!
//! **Analysis.** The flood fill from the anchors through the zone's built voxels (6 neighbours); what it does not reach
//! is a detached component. Then up to `statics_iter` rounds of [`super::statics::fail`]: what fails is taken out of
//! the copy, the flood runs again, and what it no longer reaches falls with it. A zone that fails creaks for
//! `collapse_delay × (0.5-1.5)` before it gives way (js/structs.js structCheck).
//!
//! **Recipes.** A component of at least `collapse_min` voxels becomes pieces: cut on a grid of `max_side` voxels
//! (`big_side` over `big_voxels`) with a random origin, each part with its greedy boxes (at most `max_boxes`, at half
//! or quarter resolution when there are more) and its weight. Smaller parts are dust.

use std::{
    collections::{BTreeMap, VecDeque},
    sync::Arc,
    time::Instant,
};

use bevy::{
    math::{IVec3, Vec3},
    tasks::{AsyncComputeTaskPool, Task, futures::check_ready},
};
use serde::Deserialize;

use super::{
    brickmap::{B, Cell, Edit, EditKind, VoxelWorld},
    statics::{self, StaticsParams, StaticsRules, Util},
    storeys::{self, StoreyFail},
};

/// `[collapse]` of config/game.toml (S4-SOLVER.md section 15). Every key names its source there.
#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct CollapseCfg {
    /// Under this many voxels a detached part is dust (`collapse_min`).
    pub collapse_min: u32,
    /// Seconds between two statics ticks; a damage-only or addition mark waits for the next one (`struct_settle`).
    pub struct_settle: f32,
    /// Least seconds between two analyses of the same zone after a removal.
    pub min_gap_s: f32,
    /// Zones in analysis at once.
    pub max_jobs: usize,
    /// Zone copies a step on the main thread.
    pub max_copies: usize,
    /// Side of a rubble zone, metres.
    pub rubble_tile_m: f32,
    /// Dust puffs a fall gives at most (for the presentation).
    pub dust_puffs: u32,
    /// The statics' rules (the JS tuning values).
    pub statics_span: f32,
    /// See `statics_span`.
    pub statics_load: f32,
    /// See `statics_span`.
    pub statics_moment: f32,
    /// In voxels.
    pub statics_tip: f32,
    /// See `statics_span`.
    pub statics_iter: u32,
    /// See `statics_span`.
    pub struct_weak: f32,
    /// Seconds a zone creaks before what fails gives way, times 0.5-1.5 at random.
    pub collapse_delay: f32,
    /// Seed of the solver's random draws (creaks, grids, breaks).
    pub creak_seed: u64,
    /// A piece is cut on a grid of `max_side` voxels when a side is longer; of `big_side` when it has more than
    /// `big_voxels` voxels.
    pub max_side: u32,
    /// See `max_side`.
    pub big_side: u32,
    /// See `max_side`.
    pub big_voxels: u32,
    /// Boxes of a piece at most.
    pub max_boxes: usize,
    /// The one cap of the world's edits a step on the main thread, ms; births stop `commit_reserve_ms` short of it,
    /// except one that waited `birth_late_s`.
    pub edit_cap_ms: f32,
    /// See `edit_cap_ms`.
    pub commit_reserve_ms: f32,
    /// See `edit_cap_ms`.
    pub birth_late_s: f32,
    /// Steps a birth waits at most for the physics tiles under its box.
    pub birth_wait_steps: u32,
    /// The impact and the break (S4-SOLVER.md section 8): the least jump of velocity that is an impact, m/s.
    pub break_v: f32,
    /// Block side `collapse_chunk × √(7 / v)` voxels, between `break_side_min` and `break_side_max`.
    pub collapse_chunk: f32,
    /// See `collapse_chunk`.
    pub break_side_min: i32,
    /// See `collapse_chunk`.
    pub break_side_max: i32,
    /// Blocks come off within `break_r_s × v` metres of the point, at least `break_r_min_m`, at most `break_blocks`.
    pub break_r_s: f32,
    /// See `break_r_s`.
    pub break_r_min_m: f32,
    /// See `break_r_s`.
    pub break_blocks: usize,
    /// Share of the crack voxels that turn to rubble.
    pub collapse_frac: f32,
    /// A block under this many voxels turns to rubble.
    pub collapse_block: u32,
    /// Steps a piece waits after its birth or its last impact before another.
    pub impact_cooldown: u64,
    /// Steps the blocks of one break ignore each other.
    pub kin_steps: u64,
    /// The impact crater: a piece of at least `crater_min` voxels faster than `crater_v` digs a sphere of radius
    /// `collapse_impact × ∛(volume m³) × v / 7`, at most `crater_max_m`.
    pub crater_min: u32,
    /// See `crater_min`.
    pub crater_v: f32,
    /// See `crater_min`.
    pub collapse_impact: f32,
    /// See `crater_min`.
    pub crater_max_m: f32,
    /// A piece awake longer than this is set down anyway, seconds.
    pub max_life_s: f32,
    /// Samples of the set-down a step.
    pub set_down_samples: u64,
    /// Seconds a set-down piece waits at most for the tiles that hold what it wrote.
    pub hold_wait_s: f32,
    /// Columns a rubble heap spreads at most.
    pub heap_r: i32,
    /// The regulator: over `regulator_ms` a physics step on average (the last 10), the rubble threshold doubles and
    /// `regulator_set_downs` of the oldest awake pieces are set down a step.
    pub regulator_ms: f64,
    /// See `regulator_ms`.
    pub regulator_set_downs: usize,
    /// Awake pieces at most; beyond, new blocks are rubble.
    pub awake_cap: usize,
    /// A piece of fewer voxels than this is poured as rubble when it comes to rest.
    pub pour_below: u32,
    /// Zones with storeys fall storey by storey (design/collapse-progressive.md sections 4 and 6): a storey that gives
    /// way starts a falling block, and the pieces are cut on the slabs.
    pub storey_cut: bool,
    /// A give-way under an impact load creaks first (section 5: false, it gives way at once).
    pub impact_creak: bool,
}

impl CollapseCfg {
    /// The statics' rules, for [`StaticsParams::new`].
    pub fn statics_rules(&self) -> StaticsRules {
        StaticsRules {
            statics_span: self.statics_span,
            statics_load: self.statics_load,
            statics_moment: self.statics_moment,
            statics_tip: self.statics_tip,
            statics_iter: self.statics_iter,
            struct_weak: self.struct_weak,
        }
    }

    /// What the workers need for the recipes.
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

/// What the workers need for the recipes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RecipeCfg {
    /// Least voxels of a piece.
    pub min: u32,
    /// Grid side of the cut, voxels; and for big components.
    pub side: u32,
    /// See `side`.
    pub big_side: u32,
    /// Over this many voxels a component is cut on `big_side`.
    pub big_voxels: u32,
    /// Boxes of a piece at most.
    pub boxes: usize,
    /// Seed of the grids' origins.
    pub seed: u64,
}

/// A building's zone as the generator made it: a name, its box in voxels (`hi` exclusive) and its base (the top of
/// its foundation, voxels).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Zone {
    /// Shown in the log.
    pub name: String,
    /// The box, voxels.
    pub lo: [i32; 3],
    /// See `lo`.
    pub hi: [i32; 3],
    /// The top of its foundation, voxels.
    pub base: i32,
    /// Its slabs, bottom to top, as `[lo, hi)` bands of voxel heights (the roof slab last); empty for a zone without
    /// storeys (the water tower, rubble). Storey k runs from the bottom of slab k to the bottom of slab k + 1, the last
    /// one up to the roof (design/collapse-progressive.md section 3.1).
    pub slabs: Vec<[i32; 2]>,
    /// A house's plan, its elements (production/piano-correzioni-collaudo.md A1): with one the analysis checks the
    /// elements instead of the storeys.
    pub plan: Option<std::sync::Arc<crate::world::elements::Plan>>,
}

/// When a zone is due for analysis.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Due {
    /// Not due.
    No,
    /// Damage or an addition: at the next statics tick.
    Settle,
    /// A removal (or a settle tick passed): as soon as `min_gap_s` since the last start allows.
    Now,
}

/// A zone and where its analysis stands.
#[derive(Debug)]
pub struct ZoneState {
    /// The zone.
    pub zone: Zone,
    /// Voxel removals and additions seen in the zone: a result stays valid while `added` does not change.
    pub removed: u32,
    /// See `removed`.
    pub added: u32,
    /// Whether it is due.
    pub due: Due,
    /// When the pending mark was first made (older marks go first), seconds.
    pub marked_at: f32,
    /// When its last analysis started, seconds.
    pub last_start: f32,
    /// An analysis is running.
    pub busy: bool,
    /// While it creaks: until when, and the result waiting for it.
    pub creak_until: Option<f32>,
    /// See `creak_until`.
    pub pending: Option<Analysis>,
    /// A rubble zone: its analysis is the flood alone, no statics (a piece set down came to rest under the physics
    /// already; the JS statics never saw a landed piece).
    pub rubble: bool,
    /// The capacity of each storey's weakest column layer on the intact building, C0 (design/collapse-progressive.md
    /// section 3.1): set by [`Zones::record_c0`], empty before (the check then takes the capacity it finds).
    pub c0: Vec<f32>,
    /// A falling block owns the zone (design/collapse-progressive.md section 4): no analysis starts for it.
    pub held: bool,
    /// Impact loads on it (section 5): the voxel hit, the load in weight units, until when (the solver's clock).
    pub impact: Vec<(IVec3, f32, f32)>,
    /// A house's bill of elements as measured on the intact map ([`Zones::record_c0`]; A2).
    pub bill: Option<std::sync::Arc<crate::world::elements::Bill>>,
    /// Its elements' use after the last analysis (1 at the limit), for the debug view (F11).
    pub elem_util: Vec<f32>,
    /// A3: the elements that gave way, by id: they never bear again.
    pub elem_failed: Vec<bool>,
}

/// A column that belongs to no zone.
pub const NO_ZONE: u16 = u16::MAX;

/// The zones and the column map.
#[derive(Debug)]
pub struct Zones {
    /// The map's size in columns.
    pub nx: usize,
    /// See `nx`.
    pub nz: usize,
    /// Zone index of each column (`x + nx * z`), [`NO_ZONE`] for none.
    pub col: Vec<u16>,
    /// The zones, oldest first.
    pub list: Vec<ZoneState>,
}

impl Zones {
    /// No zones on a map of nx × nz columns.
    pub fn new(nx: usize, nz: usize) -> Self {
        Self { nx, nz, col: vec![NO_ZONE; nx * nz], list: Vec::new() }
    }

    /// Adds a zone, claiming the free columns of its footprint. Returns its index and how many columns it got; `None`
    /// when there are already [`NO_ZONE`] zones.
    pub fn add(&mut self, zone: Zone) -> Option<(usize, usize)> {
        let i = self.list.len();
        if i >= NO_ZONE as usize {
            return None;
        }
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
            c0: Vec::new(),
            held: false,
            impact: Vec::new(),
            bill: None,
            elem_util: Vec::new(),
            elem_failed: Vec::new(),
        });
        Some((i, got))
    }

    /// Records C0 of every zone with storeys from `world` as it stands (the intact map; section 3.1).
    pub fn record_c0(&mut self, world: &VoxelWorld, p: &StaticsParams) {
        for s in &mut self.list {
            // a house: its bill of elements, measured as it stands (A2)
            if let Some(plan) = s.zone.plan.clone() {
                let r = crate::world::elements::Reader::new(&plan);
                let get = |x: i32, y: i32, z: i32| {
                    let m = world.get(x, y, z).0;
                    world.is_built(m).then_some(m)
                };
                let t = r.tally(s.zone.lo, s.zone.hi, get, &p.weight, None);
                let bill = crate::world::elements::Bill::measure(&r, t, &p.elem);
                s.elem_util = bill.l0.iter().zip(&bill.cap).map(|(l, c)| if *c > 0.0 { l / c } else { 0.0 }).collect();
                s.bill = Some(std::sync::Arc::new(bill));
                continue;
            }
            s.c0 = storeys::read(world, &s.zone, p).iter().map(|st| st.c0).collect();
        }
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
            slabs: Vec::new(),
            plan: None,
        };
        let i = self.add(zone)?.0;
        self.list[i].rubble = true;
        Some(i)
    }

    /// One rubble zone for the columns of [lo, hi) (world voxels) that no zone holds yet, its copy starting 8 voxels
    /// under lo.y: a piece set down or a heap is one zone, so none of it is cut off from the rest by a zone border (a
    /// younger zone's voxels are air to an older one's flood). `None` when every column has a zone.
    pub fn claim(&mut self, lo: IVec3, hi: IVec3) -> Option<usize> {
        let (x0, x1) = (lo.x.max(0), hi.x.min(self.nx as i32));
        let (z0, z1) = (lo.z.max(0), hi.z.min(self.nz as i32));
        let free = (z0..z1).any(|z| (x0..x1).any(|x| self.at(x, z).is_none()));
        if !free {
            return None;
        }
        let y = (lo.y - 8).max(0);
        let name = format!("macerie {}", self.list.len());
        let i = self.add(Zone { name, lo: [x0, y, z0], hi: [x1, y + 1, z1], base: y, slabs: Vec::new(), plan: None })?.0;
        self.list[i].rubble = true;
        Some(i)
    }

    /// A voxel written in a rubble zone lowers the zone's floor to a voxel under it (the spike's S4.8: a piece written
    /// lower than the zone's copy started had nothing under it in the copy and was born again without end).
    pub fn lower_floor(&mut self, x: i32, y: i32, z: i32) {
        if let Some(i) = self.at(x, z) {
            let zs = &mut self.list[i];
            if zs.rubble && y - 1 < zs.zone.lo[1] {
                zs.zone.lo[1] = (y - 1).max(0);
            }
        }
    }

    /// The zone of column (x, z).
    pub fn at(&self, x: i32, z: i32) -> Option<usize> {
        if x < 0 || z < 0 || x >= self.nx as i32 || z >= self.nz as i32 {
            return None;
        }
        let c = self.col[x as usize + self.nx * z as usize];
        (c != NO_ZONE).then_some(c as usize)
    }

    /// Marks as a removal every other zone whose columns are in [lo, hi) grown by one column: what the solver takes
    /// out with the change log off (a part as dust or as a piece) may be what a neighbour leaned on, rubble above all.
    pub fn mark_beside(&mut self, lo: IVec3, hi: IVec3, own: usize, now: f32) {
        if lo.x >= hi.x || lo.z >= hi.z {
            return;
        }
        let mut seen: Vec<usize> = Vec::new();
        for z in lo.z - 1..=hi.z {
            for x in lo.x - 1..=hi.x {
                if let Some(i) = self.at(x, z)
                    && i != own
                    && !seen.contains(&i)
                {
                    seen.push(i);
                }
            }
        }
        for i in seen {
            let s = &mut self.list[i];
            if s.due == Due::No {
                s.marked_at = now;
            }
            s.due = Due::Now;
        }
    }

    /// Marks the zones the logged changes fall in: each change also marks the zones of the four columns beside it,
    /// since taking out ground next to a building takes away an anchor.
    pub fn mark(&mut self, edits: &[Edit], now: f32) {
        for &e in edits {
            let c = e.column();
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
                match e.kind() {
                    EditKind::Removed => {
                        s.removed += 1;
                        s.due = Due::Now;
                    }
                    kind => {
                        if kind == EditKind::Added {
                            s.added += 1;
                        }
                        if s.due == Due::No {
                            s.due = Due::Settle;
                        }
                    }
                }
            }
        }
    }
}

// ---- The copy ---------------------------------------------------------------------------------------------------------

/// Column classes of a copy.
const COL_FOREIGN: u8 = 0;
const COL_MEMBER: u8 = 1;
const COL_OLDER: u8 = 2;

/// A zone copied out of the world: its footprint plus one voxel all round, from one under its floor to one over its
/// highest voxel (read again from the heights each time).
#[derive(Clone, Debug)]
pub struct ZoneCopy {
    /// The zone's index.
    pub zone: usize,
    /// The copy's corner in the world and its size, voxels.
    pub org: [i32; 3],
    /// See `org`.
    pub n: [usize; 3],
    /// (material, damage) per voxel, index i at 2i and 2i + 1: the bricks' own layout, so a brick row is one copy.
    pub vox: Vec<u8>,
    /// What each material is (solid, built), from the world.
    pub solid: [bool; 256],
    /// See `solid`.
    pub built: [bool; 256],
    /// `COL_*` per column of the copy (`x + n[0] * z`).
    col_class: Vec<u8>,
    /// The zone's `added` counter when copied.
    pub added: u32,
    /// A rubble zone: the flood alone, no statics.
    pub rubble: bool,
    /// The zone itself (its footprint and slabs) and C0 of its storeys, for the storey check.
    pub shape: Zone,
    /// See `shape`.
    pub c0: Vec<f32>,
    /// The impact loads on the zone when copied (section 5): the voxel hit, the load in weight units.
    pub impact: Vec<(IVec3, f32)>,
    /// A house's bill of elements (A2).
    pub bill: Option<std::sync::Arc<crate::world::elements::Bill>>,
    /// A3: the elements that gave way before (see [`ZoneState::elem_failed`]).
    pub elem_failed: Vec<bool>,
    /// ms the copy took.
    pub copy_ms: f64,
}

/// Copies zone `zi` out of the world, a cell at a time.
pub fn copy_zone(world: &VoxelWorld, zones: &Zones, zi: usize) -> ZoneCopy {
    let t0 = Instant::now();
    let zs = &zones.list[zi];
    let z = &zs.zone;
    let dims = world.dims();
    let d = dims.map(|v| v as i32);
    let (x0, x1) = ((z.lo[0] - 1).max(0), (z.hi[0] + 1).min(d[0]));
    let (z0, z1) = ((z.lo[2] - 1).max(0), (z.hi[2] + 1).min(d[2]));
    let heights = world.heights();
    let mut top = 0;
    for zz in z0..z1 {
        for xx in x0..x1 {
            top = top.max(i32::from(heights[xx as usize + dims[0] * zz as usize]));
        }
    }
    let y0 = (z.lo[1] - 1).max(0);
    let y1 = (top + 1).min(d[1]).max(y0 + 1);
    let org = [x0, y0, z0];
    let n = [(x1 - x0) as usize, (y1 - y0) as usize, (z1 - z0) as usize];
    let mut vox = vec![0u8; 2 * n[0] * n[1] * n[2]];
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
    let solid = std::array::from_fn(|m| world.is_solid(m as u8));
    let built = std::array::from_fn(|m| world.is_built(m as u8));
    ZoneCopy {
        zone: zi,
        org,
        n,
        vox,
        solid,
        built,
        col_class,
        added: zs.added,
        rubble: zs.rubble,
        shape: z.clone(),
        c0: zs.c0.clone(),
        impact: zs.impact.iter().map(|&(at, w, _)| (at, w)).collect(),
        bill: zs.bill.clone(),
        elem_failed: zs.elem_failed.clone(),
        copy_ms: t0.elapsed().as_secs_f64() * 1000.0,
    }
}

// ---- The analysis (worker thread) -------------------------------------------------------------------------------------

/// A detached component: its voxels (indices into the copy), how many, its box (world voxels, `hi` exclusive), the
/// recipes of its pieces (empty for dust) and the voxels of parts too small to be pieces.
#[derive(Clone, Debug, Default)]
pub struct Component {
    /// Voxels in it.
    pub count: u32,
    /// Its box, world voxels.
    pub lo: [i32; 3],
    /// See `lo`.
    pub hi: [i32; 3],
    /// Its voxels, copy indices.
    pub voxels: Vec<u32>,
    /// Its pieces.
    pub parts: Vec<Recipe>,
    /// Voxels of parts too small to be pieces (dust).
    pub crumbs: Vec<u32>,
}

/// One piece to be born (S4-SOLVER.md section 6): its volume's corner in the world and size (voxels), the voxels it
/// takes (indices into the volume, `x + sx * (y + sy * z)`), its boxes (volume voxels, [lo, hi)) at resolution `res`,
/// and its weight at analysis time.
#[derive(Clone, Debug, PartialEq)]
pub struct Recipe {
    /// The zone it comes from.
    pub zone: usize,
    /// Volume corner and size, voxels.
    pub lo: IVec3,
    /// See `lo`.
    pub size: IVec3,
    /// Its voxels, volume indices.
    pub cells: Vec<u32>,
    /// Its boxes, volume voxels.
    pub boxes: Vec<(IVec3, IVec3)>,
    /// 1, 2 or 4.
    pub res: i32,
    /// Sum of its materials' weights.
    pub weight: f32,
}

/// What an analysis found in a zone.
#[derive(Clone, Debug)]
pub struct Analysis {
    /// The zone, the copy's corner and size.
    pub zone: usize,
    /// See `zone`.
    pub org: [i32; 3],
    /// See `zone`.
    pub n: [usize; 3],
    /// The zone's `added` counter when copied.
    pub added: u32,
    /// Built voxels of the zone in the copy.
    pub members: u32,
    /// Detached before any statics (cut off by the damage itself): they go at once.
    pub components: Vec<Component>,
    /// The voxels the statics failed over all rounds (copy indices), and what the later floods found cut off once
    /// they were gone. Both wait for the creak.
    pub failed: Vec<u32>,
    /// See `failed`.
    pub fallen: Vec<Component>,
    /// The ratios of the first round: how hard the zone works as it stands.
    pub util: Util,
    /// The storeys that give way, bottom first (design/collapse-progressive.md section 3.4): the storey check over the
    /// zone as the damage left it, before the statics' rounds; the falling block starts from it (section 4).
    pub storeys: Vec<StoreyFail>,
    /// Impact loads were on the zone (section 5): a storey that gives way under them does not creak.
    pub impact: bool,
    /// ms of each round of statics, of the copy, and of the whole analysis.
    pub round_ms: Vec<f64>,
    /// See `round_ms`.
    pub copy_ms: f64,
    /// See `round_ms`.
    pub analysis_ms: f64,
    /// A house's elements that gave way (A3), and every element's use (1 at its limit).
    pub elem_fail: Vec<u32>,
    /// See `elem_fail`.
    pub elem_util: Vec<f32>,
}

impl Analysis {
    /// Whether the statics left anything to fail.
    pub fn gives_way(&self) -> bool {
        !self.failed.is_empty() || !self.fallen.is_empty()
    }

    /// World voxel of copy index `i`.
    pub fn world_of(&self, i: u32) -> IVec3 {
        world_of(self.org, self.n, i)
    }
}

fn world_of(org: [i32; 3], n: [usize; 3], i: u32) -> IVec3 {
    let i = i as usize;
    IVec3::new(org[0] + (i % n[0]) as i32, org[1] + ((i / n[0]) % n[1]) as i32, org[2] + (i / (n[0] * n[1])) as i32)
}

const ST_EMPTY: u8 = 0;
const ST_ANCHOR: u8 = statics::ST_ANCHOR;
const ST_LOOSE: u8 = 2;
const ST_HELD: u8 = statics::ST_HELD;
const ST_FREE: u8 = 4;
/// A voxel of a house's element that gave way (A3): the flood does not pass through it.
const ST_CUT: u8 = 5;

/// The analysis of a zone copy: the flood fill of S4-SOLVER.md section 4, then the rounds of statics of section 5,
/// then the recipes of what falls.
pub fn analyse(c: &ZoneCopy, p: &StaticsParams, rc: &RecipeCfg) -> Analysis {
    let t0 = Instant::now();
    let (mut st, members) = states(c);
    // a house's elements first (A3): the voxels of those that give way are cut off the flood, then fall as pieces
    let (elem_fail, elem_util, cut) = if c.rubble { (Vec::new(), Vec::new(), Vec::new()) } else { elem_check(c, p) };
    for &i in &cut {
        if st[i as usize] == ST_LOOSE {
            st[i as usize] = ST_CUT;
        }
    }
    let mut components = flood(&mut st, c.n, c.org);
    if !cut.is_empty() {
        for &i in &cut {
            if st[i as usize] == ST_CUT {
                st[i as usize] = ST_LOOSE;
            }
        }
        components.extend(free_parts(&mut st, c.n, c.org));
    }
    let storeys = if c.rubble || p.storey_iter == 0 || c.shape.plan.is_some() { Vec::new() } else { storey_check(c, p) };
    // A zone with storeys (section 6): no tipping layer here, the storey check decides; plates snap at the root.
    let storeyed = p.storey_mode && !c.rubble && c.shape.slabs.len() >= 3;
    let ps = storeyed.then(|| StaticsParams { tip: f32::INFINITY, root_snap: true, ..p.clone() });
    let pf = ps.as_ref().unwrap_or(p);
    let (mut failed, mut fallen, mut util, mut round_ms) = (Vec::new(), Vec::new(), Util::default(), Vec::new());
    for r in 0..if c.rubble { 0 } else { p.rounds } {
        let t = Instant::now();
        let mut u = Util::default();
        let bad = statics::fail(c.n, &st, &c.vox, pf, &mut u);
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
    let mut a = Analysis {
        zone: c.zone,
        org: c.org,
        n: c.n,
        added: c.added,
        members,
        components,
        failed,
        fallen,
        util,
        storeys,
        impact: !c.impact.is_empty(),
        round_ms,
        copy_ms: c.copy_ms,
        analysis_ms: 0.0,
        elem_fail,
        elem_util,
    };
    recipes(&mut a, c, p, rc);
    a.analysis_ms = t0.elapsed().as_secs_f64() * 1000.0;
    a
}

/// A house's elements over the copy (A3): those that give way, every element's use, and the copy's voxels of those
/// that give way.
fn elem_check(c: &ZoneCopy, p: &StaticsParams) -> (Vec<u32>, Vec<f32>, Vec<u32>) {
    let (Some(plan), Some(bill)) = (c.shape.plan.as_deref(), c.bill.as_deref()) else { return (Vec::new(), Vec::new(), Vec::new()) };
    let r = crate::world::elements::Reader::new(plan);
    let [nx, ny, nz] = c.n;
    let idx = |x: i32, y: i32, z: i32| (x - c.org[0]) as usize + nx * ((y - c.org[1]) as usize + ny * (z - c.org[2]) as usize);
    let get = |x: i32, y: i32, z: i32| {
        let m = c.vox[2 * idx(x, y, z)];
        c.built[m as usize].then_some(m)
    };
    let hi = [c.org[0] + nx as i32, c.org[1] + ny as i32, c.org[2] + nz as i32];
    let now = r.tally(c.org, hi, get, &p.weight, Some(&bill.at0));
    let mut extra = vec![0.0f32; r.count()];
    for &(at, w) in &c.impact {
        let id = [0, 1, 2].iter().map(|&k| r.id_of(at.x, at.y - k, at.z)).find(|&id| id != crate::world::elements::NONE);
        if let Some(id) = id {
            extra[id as usize] += w;
        }
    }
    let v = crate::world::elements::check_after(&r, bill, &now, &extra, &p.elem, &c.elem_failed);
    if v.fail.is_empty() {
        return (v.fail, v.util, Vec::new());
    }
    let mut failed = vec![false; r.count()];
    for &e in &v.fail {
        failed[e as usize] = true;
    }
    let mut cut = Vec::new();
    for z in 0..nz {
        for y in 0..ny {
            for x in 0..nx {
                let i = x + nx * (y + ny * z);
                if !c.built[c.vox[2 * i] as usize] {
                    continue;
                }
                let id = r.id_of(c.org[0] + x as i32, c.org[1] + y as i32, c.org[2] + z as i32);
                if id != crate::world::elements::NONE && failed[id as usize] {
                    cut.push(i as u32);
                }
            }
        }
    }
    (v.fail, v.util, cut)
}

/// The storey check of every storey of the copy's zone (design/collapse-progressive.md sections 3.2-3.3), over the
/// copy's voxels as the damage left them: the storeys that give way, bottom first.
fn storey_check(c: &ZoneCopy, p: &StaticsParams) -> Vec<StoreyFail> {
    let z = &c.shape;
    if z.slabs.len() < 2 {
        return Vec::new();
    }
    let [nx, ny, nz] = c.n.map(|v| v as i32);
    let get = |x: i32, y: i32, zz: i32| {
        let (i, j, k) = (x - c.org[0], y - c.org[1], zz - c.org[2]);
        if i < 0 || j < 0 || k < 0 || i >= nx || j >= ny || k >= nz {
            return (0, 0);
        }
        let v = 2 * (i + nx * (j + ny * k)) as usize;
        (c.vox[v], c.vox[v + 1])
    };
    let half = [(z.hi[0] - z.lo[0]) as f32 / 2.0, (z.hi[2] - z.lo[2]) as f32 / 2.0];
    storeys::read_with(z, p, get, &c.impact)
        .iter()
        .filter_map(|st| storeys::check(st, c.c0.get(st.k).copied().unwrap_or(st.c0), half, p))
        .collect()
}

/// The voxels of zone `zi` that a flood from its anchors does not reach (floating), over a fresh copy of the world:
/// the check at the end of a collapse (S4-SOLVER.md section 11).
pub fn floating(world: &VoxelWorld, zones: &Zones, zi: usize) -> u32 {
    let c = copy_zone(world, zones, zi);
    let (mut st, _) = states(&c);
    flood(&mut st, c.n, c.org).iter().map(|k| k.count).sum()
}

/// The states of a copy before the flood: natural ground and older zones' built voxels anchor, the zone's own built
/// voxels are loose; and how many of those.
fn states(c: &ZoneCopy) -> (Vec<u8>, u32) {
    let [nx, ny, nz] = c.n;
    let mut st = vec![ST_EMPTY; nx * ny * nz];
    let mut members = 0u32;
    for z in 0..nz {
        for y in 0..ny {
            let row = nx * (y + ny * z);
            for x in 0..nx {
                let i = row + x;
                let m = c.vox[2 * i] as usize;
                if !c.solid[m] {
                    continue;
                }
                st[i] = if !c.built[m] {
                    ST_ANCHOR
                } else {
                    match c.col_class[x + nx * z] {
                        COL_MEMBER => {
                            members += 1;
                            ST_LOOSE
                        }
                        COL_OLDER => ST_ANCHOR,
                        // Rubble leans on any built voxel beside it, a younger zone's too (the spike's S4.6-S4.7: with
                        // the building rule the two halves of a heap in two rubble zones cut each other off).
                        _ if c.rubble => ST_ANCHOR,
                        _ => ST_EMPTY,
                    }
                };
            }
        }
    }
    (st, members)
}

/// The fill from the anchors over `st` (loose zone voxels become held), then one component for each group of zone
/// voxels it did not reach (they become free).
fn flood(st: &mut [u8], n: [usize; 3], org: [i32; 3]) -> Vec<Component> {
    let [nx, ny, nz] = n;
    let (sy, sz) = (nx, nx * ny);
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
        for (ok, j) in [
            (x > 0, i.wrapping_sub(1)),
            (x + 1 < nx, i + 1),
            (y > 0, i.wrapping_sub(sy)),
            (y + 1 < ny, i + sy),
            (z > 0, i.wrapping_sub(sz)),
            (z + 1 < nz, i + sz),
        ] {
            if ok {
                out[k] = j;
                k += 1;
            }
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
    free_parts(st, n, org)
}

/// One component for each group of loose zone voxels left in `st` (they become free).
fn free_parts(st: &mut [u8], n: [usize; 3], org: [i32; 3]) -> Vec<Component> {
    let [nx, ny, nz] = n;
    let sz = nx * ny;
    let len = nx * ny * nz;
    let neighbours = |i: usize, out: &mut [usize; 6]| -> usize {
        let (x, y, z) = (i % nx, (i / nx) % ny, i / sz);
        let mut k = 0;
        for (ok, j) in [
            (x > 0, i.wrapping_sub(1)),
            (x + 1 < nx, i + 1),
            (y > 0, i.wrapping_sub(nx)),
            (y + 1 < ny, i + nx),
            (z > 0, i.wrapping_sub(sz)),
            (z + 1 < nz, i + sz),
        ] {
            if ok {
                out[k] = j;
                k += 1;
            }
        }
        k
    };
    let mut nb = [0usize; 6];
    let mut stack: Vec<u32> = Vec::new();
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
        components.push(Component { count: voxels.len() as u32, lo, hi, voxels, ..Default::default() });
    }
    components
}

/// splitmix64: the solver's hash of seeds into draws.
pub(crate) fn splitmix(s: &mut u64) -> u64 {
    *s = s.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = *s;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// Writes the recipe of every component of the analysis with at least `rc.min` voxels (S4-SOLVER.md section 6): cut
/// on a grid with a random origin when a side is longer than the grid, parts sorted from the bottom up, each with its
/// greedy boxes and weight. A part under `rc.min` voxels is dust (`crumbs`).
fn recipes(a: &mut Analysis, c: &ZoneCopy, p: &StaticsParams, rc: &RecipeCfg) {
    let (zone, org, n) = (a.zone, a.org, a.n);
    let mut seq = 0u64;
    for comp in a.components.iter_mut().chain(a.fallen.iter_mut()) {
        if comp.count < rc.min {
            continue;
        }
        seq += 1;
        let lo = IVec3::from(comp.lo);
        let ext = IVec3::from(comp.hi) - lo;
        // A zone with storeys is cut on its slabs (section 6): a piece is a storey, the sides on the grid of max_side.
        let slabs = &c.shape.slabs;
        let storeyed = p.storey_mode && !c.rubble && slabs.len() >= 3;
        let side = if comp.count > rc.big_voxels && !storeyed { rc.big_side } else { rc.side } as i32;
        let storey_of = |y: i32| slabs.iter().rposition(|s| y >= s[0]).map_or(-1, |k| k as i32);
        // The grid's origin: random in [0, side) on each axis that needs cutting (seed, zone, sequence, box).
        let mut h = rc.seed
            ^ (zone as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
            ^ (seq << 32)
            ^ ((comp.lo[0] as u64) << 40)
            ^ ((comp.lo[2] as u64) << 20)
            ^ comp.lo[1] as u64;
        let mut draw = |cut: bool| if cut { (splitmix(&mut h) % side as u64) as i32 } else { 0 };
        let off = IVec3::new(draw(ext.x > side), draw(ext.y > side), draw(ext.z > side));
        let key = |w: IVec3| -> (i32, i32, i32) {
            let d = w - lo;
            let k = |d: i32, e: i32, o: i32| if e > side { (d + side - o).div_euclid(side) } else { 0 };
            let ky = if storeyed { storey_of(w.y) } else { k(d.y, ext.y, off.y) };
            (ky, k(d.z, ext.z, off.z), k(d.x, ext.x, off.x))
        };
        let mut groups: BTreeMap<(i32, i32, i32), Vec<(IVec3, u32)>> = BTreeMap::new();
        for &i in &comp.voxels {
            let w = world_of(org, n, i);
            groups.entry(key(w)).or_default().push((w, i));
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
                weight += p.weight[c.vox[2 * i as usize] as usize];
            }
            let (boxes, res) = part_boxes(&occ, size, rc.boxes);
            comp.parts.push(Recipe { zone, lo: plo, size, cells, boxes, res, weight });
        }
        comp.parts.sort_by_key(|r| (r.lo.y, r.lo.z, r.lo.x));
    }
}

/// The greedy boxes of a part's occupancy, at resolution 1, then 2, then 4 while there are more than `max` (a coarse
/// cell is solid when any voxel in it is): the boxes then cover a little more than the part. At a quarter the count
/// stands, whatever it is (coarser would fill a hollow frame whole). In volume voxels, [lo, hi).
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

/// Greedy boxes over a grid of `n` cells (x runs, grown along z, then along y), [lo, hi) in cells.
///
/// ```
/// use bevy::math::IVec3;
/// // A 2 x 1 x 2 slab is one box.
/// let boxes = rustline::world::collapse::greedy(&[true; 4], IVec3::new(2, 1, 2));
/// assert_eq!(boxes, vec![(IVec3::ZERO, IVec3::new(2, 1, 2))]);
/// ```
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
                let free = |x: usize, y: usize, z: usize, used: &[bool]| g[idx(x, y, z)] && !used[idx(x, y, z)];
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

/// A piece born: its volume ((material, damage) a voxel), the voxels taken, their weight, the most common material,
/// and the box they came from (world voxels, `hi` exclusive).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Born {
    /// Its volume, the recipe's size.
    pub bytes: Vec<u8>,
    /// Voxels taken.
    pub count: u32,
    /// Their weight.
    pub weight: f32,
    /// The most common material.
    pub mat: u8,
    /// The box they came from.
    pub lo: IVec3,
    /// See `lo`.
    pub hi: IVec3,
}

/// The birth of S4-SOLVER.md section 6: the recipe's voxels that still exist and are still built go into the piece's
/// volume and out of the world, counted as removals of its zone (tracking off: a whole part going detaches nothing of
/// its own zone the solver does not already know about); the other zones beside it are marked, since what leaned on
/// the part, rubble above all, may now hang ([`Zones::mark_beside`]). `now` is the solver's clock.
pub fn take_piece(world: &mut VoxelWorld, zones: &mut Zones, r: &Recipe, weights: &[f32], now: f32) -> Born {
    let su = r.size.as_uvec3();
    let mut out = Born { bytes: vec![0u8; 2 * (su.x * su.y * su.z) as usize], lo: IVec3::MAX, hi: IVec3::MIN, ..Default::default() };
    let track = world.set_tracking(false);
    let mut seen = [0u32; 256];
    for &li in &r.cells {
        let l = IVec3::new((li % su.x) as i32, ((li / su.x) % su.y) as i32, (li / (su.x * su.y)) as i32);
        let w = r.lo + l;
        let (m, d) = world.get(w.x, w.y, w.z);
        if !world.is_built(m) || world.set(w.x, w.y, w.z, 0, 0).is_err() {
            continue;
        }
        out.bytes[2 * li as usize] = m;
        out.bytes[2 * li as usize + 1] = d;
        out.count += 1;
        out.weight += weights[m as usize];
        seen[m as usize] += 1;
        out.lo = out.lo.min(w);
        out.hi = out.hi.max(w + IVec3::ONE);
    }
    world.set_tracking(track);
    out.mat = (0..256).max_by_key(|&m| seen[m]).unwrap_or(0) as u8;
    if out.count > 0 {
        zones.list[r.zone].removed += out.count;
        zones.mark_beside(out.lo, out.hi, r.zone, now);
    }
    out
}

// ---- Applying a result (main thread) ----------------------------------------------------------------------------------

/// What applying a result did.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Applied {
    /// Voxels taken out of the world (dust and failed voxels).
    pub removed: usize,
    /// Components big enough for pieces, and those that turned to dust.
    pub pieces: usize,
    /// See `pieces`.
    pub dust: usize,
    /// Voxels the statics failed.
    pub failed: usize,
    /// Box of everything taken out, world voxels (`hi` exclusive).
    pub lo: IVec3,
    /// See `lo`.
    pub hi: IVec3,
    /// Where the dust puffs go, world voxels.
    pub puffs: Vec<Vec3>,
    /// The pieces to be born, from the bottom up.
    pub births: Vec<Recipe>,
    /// Half the voxels the statics failed, as (where, material): poured as rubble under where they were (the other
    /// half is dust).
    pub crushed: Vec<(IVec3, u8)>,
}

/// Which part of an analysis [`apply`] takes out.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Part {
    /// What the damage cut off: at once.
    Loose,
    /// What the statics failed and what that left cut off: after the creak.
    Statics,
}

/// Applies a result: a component with a recipe stays in the world and its parts come back in `births` (its crumbs
/// turn to dust); a smaller one turns to dust. Only voxels that still exist and are still built go (the world may have
/// lost some since the copy). Tracking is off meanwhile: taking out a whole component detaches nothing else of its
/// zone, so it is counted as a removal of the zone without a new mark; the other zones beside what went are marked
/// ([`Zones::mark_beside`]). `now` is the solver's clock.
pub fn apply(world: &mut VoxelWorld, zones: &mut Zones, a: &Analysis, cfg: &CollapseCfg, part: Part, now: f32) -> Applied {
    let mut out = Applied { lo: IVec3::MAX, hi: IVec3::MIN, ..Default::default() };
    let track = world.set_tracking(false);
    let take = |world: &mut VoxelWorld, out: &mut Applied, i: u32, puff: bool| -> bool {
        let p = a.world_of(i);
        if !world.is_built(world.get(p.x, p.y, p.z).0) || world.set(p.x, p.y, p.z, 0, 0).is_err() {
            return false;
        }
        out.removed += 1;
        out.lo = out.lo.min(p);
        out.hi = out.hi.max(p + IVec3::ONE);
        if puff {
            out.puffs.push(p.as_vec3() + Vec3::splat(0.5));
        }
        true
    };
    let comps: &[Component] = match part {
        Part::Loose => &a.components,
        Part::Statics => {
            let step = (a.failed.len() / cfg.dust_puffs.max(1) as usize).max(1);
            for (k, &i) in a.failed.iter().enumerate() {
                let p = a.world_of(i);
                let m = world.get(p.x, p.y, p.z).0;
                // Every other one from the second: half rounded down, so a fall always leaves less than it found (one
                // voxel failing alone goes as dust; poured back where it failed it would fail again without end).
                if take(world, &mut out, i, k % step == 0) && k % 2 == 1 {
                    out.crushed.push((p, m));
                }
            }
            out.failed = a.failed.len();
            &a.fallen
        }
    };
    for comp in comps {
        if !comp.parts.is_empty() {
            out.pieces += 1;
            for &i in &comp.crumbs {
                take(world, &mut out, i, false);
            }
            out.births.extend(comp.parts.iter().cloned());
            continue;
        }
        out.dust += 1;
        let step = (comp.count / cfg.dust_puffs.max(1)).max(1) as usize;
        for (k, &i) in comp.voxels.iter().enumerate() {
            take(world, &mut out, i, k % step == 0);
        }
    }
    world.set_tracking(track);
    zones.list[a.zone].removed += out.removed as u32;
    if out.removed > 0 {
        zones.mark_beside(out.lo, out.hi, a.zone, now);
    }
    out
}

// ---- The scheduler (main thread) --------------------------------------------------------------------------------------

/// What to do with the statics part of an analysis (S4-SOLVER.md section 5, the rounds and the creak).
#[derive(Debug)]
pub enum Next {
    /// Nothing fails.
    Stands,
    /// The zone starts to creak: dust at these voxels (world), the result waits.
    Creak(Vec<IVec3>),
    /// Still creaking: the result waits (it replaces the one before).
    Wait,
    /// The creak is over: apply it now.
    Fall(Box<Analysis>),
}

/// Where the analyses run: on the worker threads (the game), or at once on the calling thread (the tests, so their
/// results do not depend on timing).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Exec {
    /// [`AsyncComputeTaskPool`].
    Pool,
    /// The calling thread, inside [`Collapse::dispatch`].
    Inline,
}

/// A piece waiting to be born: its recipe, when it was queued (seconds), and steps it waited for its tiles.
#[derive(Clone, Debug, PartialEq)]
pub struct Queued {
    /// The recipe.
    pub recipe: Recipe,
    /// When it was queued, seconds.
    pub since: f32,
    /// Steps it waited for the physics tiles under it.
    pub waited: u32,
}

/// The solver: its zones, the analyses running, its clock and the births waiting.
pub struct Collapse {
    /// Its rules.
    pub cfg: CollapseCfg,
    /// The zones.
    pub zones: Zones,
    /// The statics' tables, shared with the workers.
    pub params: Arc<StaticsParams>,
    exec: Exec,
    jobs: Vec<Task<Analysis>>,
    done: Vec<Analysis>,
    settle_acc: f32,
    /// The solver's clock, seconds.
    pub t: f32,
    rng: u64,
    /// The parts waiting to be born, oldest first.
    pub births: VecDeque<Queued>,
    edits: Vec<Edit>,
    /// The storeys found giving way since the start, once each (zone, storey, how): the solver's clock, the zone, the
    /// result. For the `--collapse` report until the block acts on them (design/collapse-progressive.md step 4).
    pub storey_fails: Vec<(f32, usize, StoreyFail)>,
    /// Analyses finished and results thrown away for an addition, since the start.
    pub analyses: u32,
    /// See `analyses`.
    pub thrown: u32,
}

impl Collapse {
    /// A solver over `zones` with the statics of `params`.
    pub fn new(cfg: CollapseCfg, zones: Zones, params: StaticsParams, exec: Exec) -> Self {
        let rng = cfg.creak_seed | 1;
        Self {
            cfg,
            zones,
            params: Arc::new(params),
            exec,
            jobs: Vec::new(),
            done: Vec::new(),
            settle_acc: 0.0,
            t: 0.0,
            rng,
            births: VecDeque::new(),
            edits: Vec::new(),
            storey_fails: Vec::new(),
            analyses: 0,
            thrown: 0,
        }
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

    /// Whether anything is still in motion in the solver: analyses running, results waiting or creaking, births.
    pub fn busy(&self) -> bool {
        !self.jobs.is_empty()
            || !self.done.is_empty()
            || !self.births.is_empty()
            || self.zones.list.iter().any(|z| z.busy || z.pending.is_some() || z.due != Due::No)
    }

    /// The statics part of a fresh analysis, the creak of the JS structCheck: the first time a zone has something that
    /// fails it creaks for `collapse_delay × (0.5-1.5)` and the result waits; once the creak is over the next result
    /// falls.
    pub fn statics_step(&mut self, a: Analysis) -> Next {
        for f in &a.storeys {
            if !self.storey_fails.iter().any(|(_, z, g)| *z == a.zone && g.k == f.k && g.kind == f.kind) {
                self.storey_fails.push((self.t, a.zone, *f));
            }
        }
        if !a.gives_way() {
            let s = &mut self.zones.list[a.zone];
            s.creak_until = None;
            s.pending = None;
            return Next::Stands;
        }
        let zi = a.zone;
        match self.zones.list[zi].creak_until {
            None => {
                let until = self.t + self.cfg.collapse_delay * (0.5 + self.rand());
                let step = (a.failed.len() / self.cfg.dust_puffs.max(1) as usize).max(1);
                let puffs = a.failed.iter().step_by(step).map(|&i| a.world_of(i)).collect();
                let s = &mut self.zones.list[zi];
                s.creak_until = Some(until);
                s.pending = Some(a);
                Next::Creak(puffs)
            }
            Some(u) if self.t < u => {
                self.zones.list[zi].pending = Some(a);
                Next::Wait
            }
            Some(_) => {
                let s = &mut self.zones.list[zi];
                s.creak_until = None;
                s.pending = None;
                Next::Fall(Box::new(a))
            }
        }
    }

    /// The results whose creak is over: still valid (no addition since) they fall; else the zone is checked again.
    /// After a fall the zone is checked again at once, so the collapse goes on storey by storey.
    pub fn ripe(&mut self) -> Vec<Analysis> {
        let t = self.t;
        let mut out = Vec::new();
        for s in &mut self.zones.list {
            if s.busy || s.creak_until.is_some_and(|u| t < u) {
                continue;
            }
            let Some(a) = s.pending.take() else { continue };
            s.creak_until = None;
            if s.added == a.added {
                out.push(a);
            }
            s.due = Due::Now;
            s.marked_at = t;
        }
        out
    }

    /// The finished analyses; a result whose zone saw an addition meanwhile is thrown away and the zone marked again.
    pub fn collect(&mut self) -> Vec<Analysis> {
        let mut finished = std::mem::take(&mut self.done);
        let mut i = 0;
        while i < self.jobs.len() {
            if let Some(a) = check_ready(&mut self.jobs[i]) {
                drop(self.jobs.swap_remove(i));
                finished.push(a);
            } else {
                i += 1;
            }
        }
        let mut out = Vec::with_capacity(finished.len());
        for a in finished {
            let s = &mut self.zones.list[a.zone];
            s.busy = false;
            self.analyses += 1;
            if s.added != a.added {
                s.due = Due::Now;
                self.thrown += 1;
                continue;
            }
            if !a.elem_util.is_empty() {
                s.elem_util.clone_from(&a.elem_util);
            }
            for &e in &a.elem_fail {
                if s.elem_failed.len() <= e as usize {
                    s.elem_failed.resize(e as usize + 1, false);
                }
                s.elem_failed[e as usize] = true;
            }
            out.push(a);
        }
        out
    }

    /// Advances the clock, marks the zones the world's logged changes fall in, and starts the analyses that are due:
    /// oldest mark first, at most `max_jobs` running and `max_copies` copies this call. Returns the copies made.
    pub fn dispatch(&mut self, world: &mut VoxelWorld, dt: f32) -> usize {
        self.t += dt;
        world.take_edits(&mut self.edits);
        self.zones.mark(&self.edits, self.t);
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
                s.due == Due::Now && !s.busy && !s.held && self.t - s.last_start >= self.cfg.min_gap_s
            })
            .collect();
        ready.sort_by(|&a, &b| self.zones.list[a].marked_at.total_cmp(&self.zones.list[b].marked_at));
        let mut copies = 0;
        for zi in ready {
            if self.jobs.len() + self.done.len() >= self.cfg.max_jobs || copies >= self.cfg.max_copies {
                break;
            }
            let copy = copy_zone(world, &self.zones, zi);
            let s = &mut self.zones.list[zi];
            s.busy = true;
            s.due = Due::No;
            s.last_start = self.t;
            let (p, rc) = (self.params.clone(), self.cfg.recipe());
            match self.exec {
                Exec::Inline => self.done.push(analyse(&copy, &p, &rc)),
                Exec::Pool => self.jobs.push(AsyncComputeTaskPool::get_or_init(Default::default).spawn(async move { analyse(&copy, &p, &rc) })),
            }
            copies += 1;
        }
        copies
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::brickmap::VoxelKind;

    const DIRT: u8 = 3;
    const CONC: u8 = 17;
    const WATER: u8 = 7;

    /// A world of 64 x 32 x 64 voxels with 8 of dirt, concrete built and water air-like.
    fn ground() -> VoxelWorld {
        let mut w = VoxelWorld::new([64, 32, 64], 4096).unwrap();
        let mut kinds = [VoxelKind::Natural; 256];
        kinds[CONC as usize] = VoxelKind::Built;
        kinds[WATER as usize] = VoxelKind::Empty;
        w.set_kinds(kinds);
        w.fill_box([0, 0, 0], [64, 8, 64], DIRT).unwrap();
        w.commit(1);
        w
    }

    fn zone(name: &str, lo: [i32; 3], hi: [i32; 3]) -> Zone {
        Zone { name: name.into(), lo, hi, base: lo[1], slabs: Vec::new(), plan: None }
    }

    fn rc(min: u32) -> RecipeCfg {
        RecipeCfg { min, side: 64, big_side: 32, big_voxels: 8192, boxes: 12, seed: 7 }
    }

    fn run(w: &mut VoxelWorld, zones: &Zones, zi: usize) -> Analysis {
        w.commit(1);
        analyse(&copy_zone(w, zones, zi), &StaticsParams::off(0.25), &rc(4))
    }

    /// An arch: two legs 2 x 8 x 2 at x 10 and x 20, a lintel joining them at y 16-18.
    fn arch(w: &mut VoxelWorld) {
        w.fill_box([10, 8, 10], [12, 16, 12], CONC).unwrap();
        w.fill_box([20, 8, 10], [22, 16, 12], CONC).unwrap();
        w.fill_box([10, 16, 10], [22, 18, 12], CONC).unwrap();
    }

    fn arch_zones() -> Zones {
        let mut z = Zones::new(64, 64);
        z.add(zone("arco", [8, 8, 8], [24, 20, 14])).unwrap();
        z
    }

    #[test]
    fn a_falling_part_of_a_zone_with_storeys_is_cut_on_its_slabs() {
        // Arrange: a frame of 3 storeys (slab 1 voxel, posts 2 x 2 at the corners, 6 high) and a roof slab, one voxel
        // over the ground (it floats: one component); with storey_mode its pieces are storeys
        // (design/collapse-progressive.md section 6).
        let mut w = ground();
        let mut slabs = Vec::new();
        for k in 0..3 {
            let y = 9 + 7 * k;
            w.fill_box([10, y, 10], [30, y + 1, 30], CONC).unwrap();
            slabs.push([y, y + 1]);
            for (px, pz) in [(10, 10), (28, 10), (10, 28), (28, 28)] {
                w.fill_box([px, y + 1, pz], [px + 2, y + 7, pz + 2], CONC).unwrap();
            }
        }
        w.fill_box([10, 30, 10], [30, 31, 30], CONC).unwrap();
        slabs.push([30, 31]);
        let mut zs = Zones::new(64, 64);
        zs.add(Zone { name: "telaio".into(), lo: [10, 8, 10], hi: [30, 31, 30], base: 9, slabs: slabs.clone(), plan: None }).unwrap();
        w.commit(1);
        let mut p = StaticsParams::off(0.25);
        p.storey_mode = true;
        // Act
        let a = analyse(&copy_zone(&w, &zs, 0), &p, &rc(4));
        // Assert: a piece a storey, each within the band from its slab to the next one's bottom.
        let pieces: Vec<&Recipe> = a.components.iter().flat_map(|c| c.parts.iter()).collect();
        assert_eq!(pieces.len(), 4, "three storeys and the roof: {}", pieces.len());
        for r in &pieces {
            let (y0, y1) = (r.lo.y, r.lo.y + r.size.y);
            let fits = slabs.iter().enumerate().any(|(k, s)| y0 >= s[0] && y1 <= slabs.get(k + 1).map_or(31, |n| n[0]));
            assert!(fits, "a piece within one storey: {y0}..{y1}");
        }
        // Without storey_mode the frame (20 x 22 x 20, under the grid of 64) is one piece.
        let a = analyse(&copy_zone(&w, &zs, 0), &StaticsParams::off(0.25), &rc(4));
        assert_eq!(a.components.iter().map(|c| c.parts.len()).sum::<usize>(), 1);
    }

    #[test]
    fn a_whole_arch_has_nothing_detached() {
        let mut w = ground();
        arch(&mut w);
        let a = run(&mut w, &arch_zones(), 0);
        assert_eq!(a.members, 2 * 16 * 2 + 12 * 2 * 2);
        assert!(a.components.is_empty());
    }

    #[test]
    fn cutting_both_legs_detaches_the_lintel_and_what_hangs_from_it() {
        let mut w = ground();
        arch(&mut w);
        w.fill_box([10, 9, 10], [12, 10, 12], 0).unwrap();
        w.fill_box([20, 9, 10], [22, 10, 12], 0).unwrap();
        let a = run(&mut w, &arch_zones(), 0);
        assert_eq!(a.components.len(), 1, "one piece: lintel and both upper legs");
        let c = &a.components[0];
        assert_eq!(c.count, 2 * 2 * 2 * 6 + 12 * 2 * 2);
        assert_eq!((c.lo, c.hi), ([10, 10, 10], [22, 18, 12]));
        assert_eq!(c.parts.len(), 1, "it is a piece, with its recipe");
    }

    #[test]
    fn a_cut_leg_still_stands_on_the_other() {
        let mut w = ground();
        arch(&mut w);
        w.fill_box([10, 9, 10], [12, 10, 12], 0).unwrap();
        let a = run(&mut w, &arch_zones(), 0);
        assert!(a.components.is_empty(), "the flood reaches round through the lintel");
    }

    #[test]
    fn water_is_air_and_ground_beside_anchors() {
        let mut w = ground();
        // A concrete block resting on water, with dirt over it.
        w.fill_box([30, 8, 30], [34, 9, 34], WATER).unwrap();
        w.fill_box([30, 9, 30], [34, 11, 34], CONC).unwrap();
        w.fill_box([30, 11, 30], [34, 12, 34], DIRT).unwrap();
        let mut z = Zones::new(64, 64);
        z.add(zone("su acqua", [29, 8, 29], [35, 13, 35])).unwrap();
        let a = run(&mut w, &z, 0);
        assert_eq!(a.components.len(), 1, "on water with ground only over it: detached");
        // Dirt beside it anchors.
        w.fill_box([34, 9, 30], [35, 10, 34], DIRT).unwrap();
        let a = run(&mut w, &z, 0);
        assert!(a.components.is_empty(), "ground beside anchors");
    }

    #[test]
    fn an_older_zone_anchors_a_younger_one_not_the_reverse() {
        let mut w = ground();
        // A post standing in one zone, and a beam reaching from it over another zone's columns, resting on nothing else.
        w.fill_box([10, 8, 10], [12, 14, 12], CONC).unwrap();
        w.fill_box([12, 13, 10], [16, 14, 12], CONC).unwrap();
        let mut z = Zones::new(64, 64);
        z.add(zone("vecchia", [10, 8, 10], [12, 16, 12])).unwrap();
        z.add(zone("giovane", [12, 8, 10], [16, 16, 12])).unwrap();
        assert!(run(&mut w, &z, 1).components.is_empty(), "the younger beam leans on the older post");
        // The other way round: the beam in the older zone, the post in the younger.
        let mut z = Zones::new(64, 64);
        z.add(zone("trave", [12, 8, 10], [16, 16, 12])).unwrap();
        z.add(zone("palo", [10, 8, 10], [12, 16, 12])).unwrap();
        assert_eq!(run(&mut w, &z, 0).components.len(), 1, "an older zone never leans on a younger one");
    }

    #[test]
    fn only_a_removal_is_due_at_once_and_an_addition_invalidates_a_result() {
        let mut w = ground();
        arch(&mut w);
        w.commit(1);
        let mut col = Collapse::new(test_cfg(), arch_zones(), StaticsParams::off(0.25), Exec::Inline);
        w.set_tracking(true);
        w.set(11, 12, 11, CONC, 50).unwrap();
        assert_eq!(col.dispatch(&mut w, 0.01), 0, "damage waits for the statics tick");
        w.set(11, 12, 11, 0, 0).unwrap();
        assert_eq!(col.dispatch(&mut w, 0.01), 1, "a removal starts an analysis");
        // An addition while it runs: the result is thrown away and the zone is due again.
        w.set(11, 12, 11, CONC, 0).unwrap();
        let edits = w.edits().to_vec();
        col.zones.mark(&edits, col.t);
        assert!(col.collect().is_empty());
        assert_eq!((col.thrown, col.zones.list[0].due), (1, Due::Now));
    }

    #[test]
    fn a_change_beside_a_zone_marks_it() {
        let mut z = arch_zones();
        z.mark(&[Edit::new(7 + 64 * 10, EditKind::Removed)], 1.0);
        assert_eq!(z.list[0].due, Due::Now, "column x 7 is beside the zone's first column, x 8");
    }

    #[test]
    fn rounds_take_the_cascade_after_the_creak() {
        let mut w = ground();
        // A slab 18 x 1 x 6 (108 of weight) on a post 1 x 1 that bears 50: the post's top is crushed, the slab falls.
        w.fill_box([20, 8, 20], [21, 12, 21], CONC).unwrap();
        w.fill_box([12, 12, 18], [30, 13, 24], CONC).unwrap();
        let mut z = Zones::new(64, 64);
        z.add(zone("fungo", [12, 8, 18], [30, 14, 24])).unwrap();
        let mut p = StaticsParams::off(0.25);
        (p.weight[CONC as usize], p.load[CONC as usize], p.moment[CONC as usize], p.span[CONC as usize]) = (1.0, 50.0, 1e6, 24.0);
        (p.tip, p.rounds) = (100.0, 3);
        w.commit(1);
        let a = analyse(&copy_zone(&w, &z, 0), &p, &rc(4));
        assert!(a.util.crush > 1.0 && !a.failed.is_empty(), "{:?}", a.util);
        assert_eq!(a.fallen.len(), 1, "the slab falls once the post's top fails");
        let mut col = Collapse::new(test_cfg(), z, p, Exec::Inline);
        match col.statics_step(a.clone()) {
            Next::Creak(puffs) => assert!(!puffs.is_empty()),
            other => panic!("first it creaks, got {other:?}"),
        }
        col.t += 2.0;
        let ripe = col.ripe();
        assert_eq!(ripe.len(), 1, "after the creak it falls");
        let out = apply(&mut w, &mut col.zones, &ripe[0], &col.cfg, Part::Statics, 0.0);
        assert_eq!(out.births.len(), 1, "the slab is born as a piece");
        assert!(out.removed > 0 && out.failed > 0);
    }

    /// Regression (P3's automatic run): a single voxel failing was crushed and poured back as rubble where it failed,
    /// failed again, and the zone creaked without end. Half the crushed voxels, rounded down, go back as rubble.
    #[test]
    fn a_fall_pours_back_half_of_what_it_crushed_rounded_down() {
        let mut w = ground();
        arch(&mut w);
        let mut zones = arch_zones();
        let mut a = run(&mut w, &zones, 0);
        let idx = |a: &Analysis, p: [i32; 3]| {
            let l = [p[0] - a.org[0], p[1] - a.org[1], p[2] - a.org[2]].map(|v| v as usize);
            (l[0] + a.n[0] * (l[1] + a.n[1] * l[2])) as u32
        };
        (a.failed, a.fallen) = (vec![idx(&a, [10, 8, 10])], Vec::new());
        let one = apply(&mut w, &mut zones, &a, &test_cfg(), Part::Statics, 0.0);
        assert_eq!((one.removed, one.crushed.len()), (1, 0), "one voxel failing alone goes as dust");
        a.failed = vec![idx(&a, [11, 8, 10]), idx(&a, [10, 8, 11]), idx(&a, [11, 8, 11])];
        let three = apply(&mut w, &mut zones, &a, &test_cfg(), Part::Statics, 0.0);
        assert_eq!((three.removed, three.crushed.len()), (3, 1), "three failing: one comes back as rubble");
    }

    /// Regression (P3's automatic run): rubble leaning on a building's voxels was left floating once they went, as a
    /// piece or as dust, since they are taken out with the change log off and nothing marked the rubble's zone.
    #[test]
    fn rubble_leaning_on_what_is_taken_out_is_checked_again() {
        let mut w = ground();
        // A post 2 x 4 x 2 of the building; a rubble voxel hanging beside its top, in a rubble zone of its own.
        w.fill_box([10, 8, 10], [12, 12, 12], CONC).unwrap();
        let mut z = Zones::new(64, 64);
        z.add(zone("casa", [10, 8, 10], [12, 13, 12])).unwrap();
        let r = z.claim(IVec3::new(12, 8, 10), IVec3::new(14, 13, 12)).unwrap();
        w.set(12, 11, 10, CONC, 0).unwrap();
        w.commit(1);
        assert_eq!(floating(&w, &z, r), 0, "the rubble leans on the post");
        let mut col = Collapse::new(test_cfg(), z, StaticsParams::off(0.25), Exec::Inline);
        // The post's foot is cut: its top (8 voxels) is born as a piece, then whatever leaned on it is checked.
        w.set_tracking(true);
        w.fill_box([10, 8, 10], [12, 10, 12], 0).unwrap();
        w.commit(1);
        for _ in 0..10 {
            for a in col.collect() {
                let out = apply(&mut w, &mut col.zones, &a, &col.cfg, Part::Loose, col.t);
                for rec in &out.births {
                    take_piece(&mut w, &mut col.zones, rec, &[1.0; 256], col.t);
                }
            }
            w.commit(1);
            col.dispatch(&mut w, 0.1);
        }
        assert_eq!(w.get(11, 11, 11).0, 0, "the post's top went");
        assert_eq!(floating(&w, &col.zones, r), 0, "the rubble that leaned on it was checked again and went too");
    }

    #[test]
    fn a_long_component_is_cut_into_parts_of_the_grid_at_most() {
        let mut w = ground();
        // A free beam 64 x 2 x 2 floating over the ground.
        w.fill_box([0, 20, 30], [64, 22, 32], CONC).unwrap();
        let mut z = Zones::new(64, 64);
        z.add(zone("trave", [0, 8, 29], [64, 24, 33])).unwrap();
        w.commit(1);
        let mut r = rc(4);
        r.side = 16;
        let a = analyse(&copy_zone(&w, &z, 0), &StaticsParams::off(0.25), &r);
        let parts = &a.components[0].parts;
        assert!((4..=5).contains(&parts.len()), "64 voxels on a grid of 16: {}", parts.len());
        assert!(parts.iter().all(|p| p.size.x <= 16), "no part longer than the grid");
        let total: usize = parts.iter().map(|p| p.cells.len()).sum::<usize>() + a.components[0].crumbs.len();
        assert_eq!(total, 64 * 2 * 2, "every voxel is in a part or a crumb");
    }

    #[test]
    fn too_many_boxes_halve_the_resolution() {
        // A checkerboard of 8 x 1 x 8: 32 boxes at full resolution, few at a quarter.
        let size = IVec3::new(8, 1, 8);
        let occ: Vec<bool> = (0..64).map(|i| (i % 8 + i / 8) % 2 == 0).collect();
        let (boxes, res) = part_boxes(&occ, size, 12);
        assert!(res > 1 && boxes.len() <= 12, "{res} {}", boxes.len());
    }

    #[test]
    fn a_birth_takes_only_the_voxels_that_still_exist() {
        let mut w = ground();
        w.fill_box([10, 20, 10], [12, 22, 12], CONC).unwrap();
        let mut z = Zones::new(64, 64);
        z.add(zone("cubo", [9, 8, 9], [13, 24, 13])).unwrap();
        let a = run(&mut w, &z, 0);
        let r = a.components[0].parts[0].clone();
        w.set(10, 20, 10, 0, 0).unwrap();
        let mut z = z;
        let b = take_piece(&mut w, &mut z, &r, &[1.0; 256], 0.0);
        assert_eq!(z.list[0].removed, 7, "counted as removals of its zone");
        assert_eq!(b.count, 7);
        assert_eq!(w.get(11, 21, 11).0, 0, "the voxels left the world");
    }

    #[test]
    fn floating_counts_what_no_anchor_reaches() {
        let mut w = ground();
        w.fill_box([40, 20, 40], [42, 21, 42], CONC).unwrap();
        let mut z = Zones::new(64, 64);
        z.add(zone("sospeso", [39, 8, 39], [43, 22, 43])).unwrap();
        w.commit(1);
        assert_eq!(floating(&w, &z, 0), 4);
    }

    /// The shipped `[collapse]` values (config/game.toml), with no gap between analyses.
    fn test_cfg() -> CollapseCfg {
        CollapseCfg {
            collapse_min: 4,
            struct_settle: 0.3,
            min_gap_s: 0.0,
            max_jobs: 2,
            max_copies: 2,
            rubble_tile_m: 8.0,
            dust_puffs: 48,
            statics_span: 1.0,
            statics_load: 1.0,
            statics_moment: 1.0,
            statics_tip: 1.2,
            statics_iter: 3,
            struct_weak: 0.8,
            collapse_delay: 0.7,
            creak_seed: 1955,
            max_side: 64,
            big_side: 32,
            big_voxels: 8192,
            max_boxes: 12,
            edit_cap_ms: 4.0,
            commit_reserve_ms: 1.0,
            birth_late_s: 0.25,
            birth_wait_steps: 6,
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
            set_down_samples: 40_000,
            hold_wait_s: 2.0,
            heap_r: 16,
            regulator_ms: 2.5,
            regulator_set_downs: 4,
            awake_cap: 256,
            pour_below: 32,
            storey_cut: false,
            impact_creak: false,
        }
    }
}
