// PROTOTYPE - NOT FOR PRODUCTION
// S4.1, the collapse solver's first step (S4-SOLVER.md sections 3, 4 and 12): zones, the marks a change leaves on
// them, the dense copy of a zone, the flood fill from the anchors on a worker thread and the detached components it
// finds. In S4.1 a detached component turns to dust (it is taken out of the world, with a puff of smoke); statics
// come in S4.2 and rigid pieces from S4.3 on.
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
    #[allow(dead_code)] // read when pieces land (S4.6)
    pub rubble_tile_m: f32,
    /// Smoke puffs a component turned to dust gives, at most, and the density of each.
    pub dust_puffs: u32,
    pub dust_amount: f32,
}

/// A scripted cut (S4.1 evidence): every voxel of the zone's footprint between band_m[0] and band_m[1] metres above
/// its base is taken out, at `frame` frames after the warm-up.
#[derive(Deserialize, Clone, Debug)]
pub struct CutCfg {
    pub zone: String,
    pub band_m: [f32; 2],
    #[serde(default)]
    pub frame: u32,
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
        self.list.push(ZoneState { zone, removed: 0, added: 0, due: Due::No, marked_at: 0.0, last_start: f32::NEG_INFINITY, busy: false });
        (i, got)
    }

    /// The zone of the rubble tile holding column (x, z): the column's zone if it has one, else a new tile zone
    /// (`tile` voxels a side) claiming the tile's free columns, its copy starting at height `lo_y`.
    #[allow(dead_code)] // S4.6 makes rubble zones when pieces land; only the tests use it in S4.1.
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
        Some(self.add(zone).0)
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
    ZoneCopy { zone: zi, org, n, vox, col_class, added: zs.added, copy_ms: t0.elapsed().as_secs_f64() * 1000.0 }
}

// ---- The analysis (worker thread) -----------------------------------------------------------------------------------

/// A detached component: its voxels (indices into the copy), how many, and its box (world voxels, hi exclusive).
#[allow(dead_code)] // the box feeds the recipe of S4.5; the tests read it
pub struct Component {
    pub count: u32,
    pub lo: [i32; 3],
    pub hi: [i32; 3],
    pub voxels: Vec<u32>,
}

pub struct Analysis {
    pub zone: usize,
    pub org: [i32; 3],
    pub n: [usize; 3],
    pub added: u32,
    /// Built voxels of the zone in the copy.
    pub members: u32,
    pub components: Vec<Component>,
    pub copy_ms: f64,
    pub analysis_ms: f64,
}

const ST_EMPTY: u8 = 0;
const ST_ANCHOR: u8 = 1;
const ST_LOOSE: u8 = 2;
const ST_HELD: u8 = 3;
const ST_FREE: u8 = 4;

/// The flood fill of S4-SOLVER.md section 4: from every anchor through the zone's built voxels (6 neighbours), then a
/// second fill over the built voxels it did not reach, one component each.
pub fn analyse(c: &ZoneCopy) -> Analysis {
    let t0 = Instant::now();
    let [nx, ny, nz] = c.n;
    let (sy, sz) = (nx, nx * ny);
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
                        _ => ST_EMPTY,
                    }
                };
            }
        }
    }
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
                lo[k] = lo[k].min(p[k] + c.org[k]);
                hi[k] = hi[k].max(p[k] + c.org[k] + 1);
            }
            let k = neighbours(iu, &mut nb);
            for &j in &nb[..k] {
                if st[j] == ST_LOOSE {
                    st[j] = ST_FREE;
                    stack.push(j as u32);
                }
            }
        }
        components.push(Component { count: voxels.len() as u32, lo, hi, voxels });
    }
    Analysis {
        zone: c.zone,
        org: c.org,
        n: c.n,
        added: c.added,
        members,
        components,
        copy_ms: c.copy_ms,
        analysis_ms: t0.elapsed().as_secs_f64() * 1000.0,
    }
}

// ---- Applying a result (main thread) ----------------------------------------------------------------------------------

#[derive(Default, Debug)]
pub struct Applied {
    pub removed: usize,
    /// Components of at least collapse_min voxels (pieces from S4.3 on) and smaller ones (dust).
    pub pieces: usize,
    pub dust: usize,
    /// Box of everything taken out, world voxels (hi exclusive).
    pub lo: IVec3,
    pub hi: IVec3,
    /// Where the dust puffs go, in voxels.
    pub puffs: Vec<Vec3>,
}

/// S4.1: every detached component turns to dust. Only voxels that still exist and are still built go (the world may
/// have lost some since the copy). Tracking is off meanwhile: taking out a whole component cannot detach anything
/// else, so it is counted as a removal without a new mark.
pub fn apply(world: &mut VoxelWorld, zones: &mut Zones, a: &Analysis, cfg: &CollapseCfg) -> Applied {
    let mut out = Applied { lo: IVec3::MAX, hi: IVec3::MIN, ..Default::default() };
    let [nx, ny, _] = a.n;
    let track = world.track;
    world.track = false;
    for comp in &a.components {
        let piece = comp.count >= cfg.collapse_min;
        if piece {
            out.pieces += 1
        } else {
            out.dust += 1
        }
        let step = (comp.count / cfg.dust_puffs.max(1)).max(1) as usize;
        for (k, &i) in comp.voxels.iter().enumerate() {
            let i = i as usize;
            let p = IVec3::new(a.org[0] + (i % nx) as i32, a.org[1] + ((i / nx) % ny) as i32, a.org[2] + (i / (nx * ny)) as i32);
            if world.get(p.x, p.y, p.z).0 < BUILT_MIN {
                continue;
            }
            world.set(p.x, p.y, p.z, 0, 0);
            out.removed += 1;
            out.lo = out.lo.min(p);
            out.hi = out.hi.max(p + IVec3::ONE);
            if piece && k % step == 0 {
                out.puffs.push(p.as_vec3() + Vec3::splat(0.5));
            }
        }
    }
    world.track = track;
    zones.list[a.zone].removed += out.removed as u32;
    out
}

/// A scripted cut: takes out the band of the named zone's footprint. Returns the box cut (world voxels, hi
/// exclusive), None when no zone has that name.
pub fn cut(world: &mut VoxelWorld, zones: &Zones, c: &CutCfg, vm: f32) -> Option<(IVec3, IVec3)> {
    let z = &zones.list.iter().find(|s| s.zone.name == c.zone)?.zone;
    let (y0, y1) = (z.base + (c.band_m[0] / vm).round() as i32, z.base + (c.band_m[1] / vm).round() as i32);
    let (lo, hi) = (IVec3::new(z.lo[0], y0, z.lo[2]), IVec3::new(z.hi[0], y1, z.hi[2]));
    world.fill_box(lo.to_array(), hi.to_array(), 0);
    Some((lo, hi))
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
}

#[derive(Resource)]
pub struct Collapse {
    pub cfg: CollapseCfg,
    pub zones: Zones,
    pub jobs: Vec<Task<Analysis>>,
    pub settle_acc: f32,
    pub t: f32,
    pub log: Vec<JobRec>,
}

impl Collapse {
    pub fn new(cfg: CollapseCfg, zones: Zones) -> Self {
        Self { cfg, zones, jobs: Vec::new(), settle_acc: 0.0, t: 0.0, log: Vec::new() }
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
                    self.log.push(JobRec {
                        t: self.t,
                        zone: a.zone,
                        cells: a.n.iter().product(),
                        members: a.members,
                        components: a.components.len(),
                        removed: 0,
                        copy_ms: a.copy_ms,
                        analysis_ms: a.analysis_ms,
                        apply_ms: 0.0,
                        valid: false,
                    });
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
            self.jobs.push(AsyncComputeTaskPool::get().spawn(async move { analyse(&copy) }));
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
        analyse(&copy_zone(w, zones, zi))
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
        let out = apply(&mut w, &mut zones, &a, &cfg());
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
        let out = apply(&mut w, &mut zones, &a, &cfg());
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
        for (i, s) in zones.list.iter().enumerate() {
            let a = analyse(&copy_zone(&w, &zones, i));
            assert!(a.members > 0, "{} has no voxels", s.zone.name);
            let loose: u32 = a.components.iter().map(|c| c.count).sum();
            assert_eq!(a.components.len(), 0, "{}: {loose} voxels detached at rest", s.zone.name);
        }
    }
}
