// PROTOTYPE - NOT FOR PRODUCTION
// The voxel world as a two-level brickmap (DESIGN.md section 2): a coarse grid of 8^3 cells, each one empty
// (with a skip distance), uniform (one material, whole) or a brick of 512 voxels holding (material, damage).
// Coordinates: x and z horizontal, y up, all in voxels of 25 cm. Layout of the grid and of a brick:
// index = x + X * (y + Y * z), the same order a 3D texture uses (width x, height y, depth z) for S2.2.
// `commit` and the GPU queue are used from S2.2 and S3 on (tested here).
#![allow(dead_code)]

use serde::Deserialize;

/// Brick side in voxels. Part of the architecture (DESIGN.md section 2), not a tuning value.
pub const B: usize = 8;
const B3: usize = B * B * B;
/// Bytes per brick: (material, damage) per voxel.
pub const BRICK_BYTES: usize = B3 * 2;
/// S4.5: more filled cells than this in one commit, sitting together, get one exact box instead of a lowering each.
const FILLED_ONE_BOX: usize = 8;

/// Largest skip distance an empty cell stores (cells of 8 voxels, Chebyshev).
pub const SKIP_MAX: u8 = 7;

const TAG_SHIFT: u32 = 30;
const LOW: u32 = (1 << TAG_SHIFT) - 1;
const TAG_EMPTY: u32 = 0;
const TAG_UNIFORM: u32 = 1;
const TAG_BRICK: u32 = 2;

/// The world's size and the brick budget, from spike.toml `[world]`.
#[derive(Deserialize, Clone, Debug)]
pub struct WorldCfg {
    /// Map size in metres: x (east), y (up), z (south).
    pub size_m: [f32; 3],
    /// Voxel side in metres (0.25 in DESIGN.md).
    pub voxel_m: f32,
    /// Bricks the store may hold at most (131072 = 128 MiB in DESIGN.md section 2).
    pub brick_capacity: u32,
    /// Cells of one commit above which the skip distances are rebuilt whole instead of box by box.
    pub skip_rebuild_cells: u32,
}

/// One grid cell, decoded.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Cell {
    /// Air; the skip distance (1..=7 cells) to the nearest cell that is not air.
    Empty(u8),
    /// The whole cell is one material, undamaged.
    Uniform(u8),
    /// The cell's voxels live in this brick.
    Brick(u32),
}

impl Cell {
    pub fn encode(self) -> u32 {
        match self {
            Cell::Empty(s) => (TAG_EMPTY << TAG_SHIFT) | s as u32,
            Cell::Uniform(m) => (TAG_UNIFORM << TAG_SHIFT) | m as u32,
            Cell::Brick(b) => (TAG_BRICK << TAG_SHIFT) | (b & LOW),
        }
    }
    pub fn decode(v: u32) -> Cell {
        match v >> TAG_SHIFT {
            TAG_EMPTY => Cell::Empty((v & LOW) as u8),
            TAG_UNIFORM => Cell::Uniform((v & LOW) as u8),
            _ => Cell::Brick(v & LOW),
        }
    }
    pub fn is_empty(self) -> bool {
        matches!(self, Cell::Empty(_))
    }
}

/// Counts for the measurement row.
#[derive(Clone, Copy, Debug, Default)]
pub struct Stats {
    pub cells: usize,
    pub empty: usize,
    pub uniform: usize,
    pub bricks_live: usize,
    pub bricks_slots: usize,
    /// Bytes of grid + bricks + height map actually held.
    pub bytes: usize,
}

pub struct VoxelWorld {
    /// Size in voxels.
    pub dims: [usize; 3],
    /// Size in cells.
    pub cdims: [usize; 3],
    pub grid: Vec<u32>,
    /// Brick store: brick b at bytes [b * 1024, b * 1024 + 1024), voxel i at 2i (material) and 2i + 1 (damage).
    pub bricks: Vec<u8>,
    free: Vec<u32>,
    capacity: u32,
    /// Height of the top solid voxel + 1 per voxel column (0: no voxel), index x + X * z.
    pub heights: Vec<u16>,
    /// Cells touched since the last commit, and whether each was empty then (1 = no, 2 = yes, 0 = clean).
    dirty_flag: Vec<u8>,
    dirty: Vec<u32>,
    /// Cells changed by commits, for the GPU upload of S2.2 (drained there).
    pub changed: Vec<u32>,
    #[allow(dead_code)] // S4.5: commit no longer rebuilds every distance when many cells changed (S4-SOLVER.md section 10)
    skip_rebuild_cells: usize,
    /// S4.5: boxes of cells whose skip distances wait for their real recompute (inclusive cell boxes), oldest first,
    /// and how many a commit does.
    skip_queue: std::collections::VecDeque<([i32; 3], [i32; 3])>,
    pub skip_boxes_per_commit: usize,
    /// S4.1: when on, `set` and `set_cell` log what each change did to a column (`edits`), so the collapse
    /// solver can mark the zone it falls in (S4-SOLVER.md section 4). Off while the map is generated.
    pub track: bool,
    /// Logged changes: column index (x + X * z) in the low 30 bits, the kind (EDIT_*) in the top 2.
    pub edits: Vec<u32>,
}

/// A solid voxel was taken out (or became water).
pub const EDIT_REMOVED: u32 = 1;
/// A solid voxel only took damage.
pub const EDIT_DAMAGED: u32 = 2;
/// A built voxel appeared where there was none, or a voxel changed material.
pub const EDIT_ADDED: u32 = 3;
pub const EDIT_SHIFT: u32 = 30;
pub const EDIT_COL: u32 = (1 << EDIT_SHIFT) - 1;
/// Ids from here up are built materials (DESIGN.md section 9: 16 + FM index); 1-6 are natural ground, 7 water.
pub const BUILT_MIN: u8 = 16;

/// Solid for the collapse solver: anything but air and water.
#[inline]
pub fn solid(m: u8) -> bool {
    m != 0 && m != crate::materials::id::WATER
}

/// What changing voxel `old` into `new` did, as an EDIT_* kind (0: nothing the solver cares about).
#[inline]
pub fn edit_kind(old: (u8, u8), new: (u8, u8)) -> u32 {
    match (solid(old.0), solid(new.0)) {
        (true, false) => EDIT_REMOVED,
        (false, true) => if new.0 >= BUILT_MIN { EDIT_ADDED } else { 0 },
        (true, true) if old.0 != new.0 => EDIT_ADDED,
        (true, true) if old.1 != new.1 => EDIT_DAMAGED,
        _ => 0,
    }
}

impl VoxelWorld {
    /// An empty world. Every size must be a whole number of cells.
    pub fn new(dims: [usize; 3], capacity: u32, skip_rebuild_cells: u32) -> Self {
        assert!(dims.iter().all(|&d| d > 0 && d % B == 0), "world size {dims:?} must be a multiple of {B}");
        let cdims = [dims[0] / B, dims[1] / B, dims[2] / B];
        let n = cdims[0] * cdims[1] * cdims[2];
        assert!((capacity as u64) <= LOW as u64, "brick capacity too large for the cell encoding");
        Self {
            dims,
            cdims,
            grid: vec![Cell::Empty(SKIP_MAX).encode(); n],
            bricks: Vec::new(),
            free: Vec::new(),
            capacity,
            heights: vec![0; dims[0] * dims[2]],
            dirty_flag: vec![0; n],
            dirty: Vec::new(),
            changed: Vec::new(),
            skip_rebuild_cells: skip_rebuild_cells as usize,
            skip_queue: std::collections::VecDeque::new(),
            skip_boxes_per_commit: 1,
            track: false,
            edits: Vec::new(),
        }
    }

    #[inline]
    fn log_edit(&mut self, x: usize, z: usize, kind: u32) {
        if kind != 0 {
            self.edits.push((x + self.dims[0] * z) as u32 | (kind << EDIT_SHIFT));
        }
    }

    /// A world sized from spike.toml `[world]`.
    pub fn from_cfg(w: &WorldCfg) -> Self {
        let v = |m: f32| (m / w.voxel_m).round() as usize;
        Self::new([v(w.size_m[0]), v(w.size_m[1]), v(w.size_m[2])], w.brick_capacity, w.skip_rebuild_cells)
    }

    #[inline]
    pub fn cell_index(&self, cx: usize, cy: usize, cz: usize) -> usize {
        cx + self.cdims[0] * (cy + self.cdims[1] * cz)
    }

    #[inline]
    pub fn in_bounds(&self, x: i32, y: i32, z: i32) -> bool {
        x >= 0 && y >= 0 && z >= 0 && (x as usize) < self.dims[0] && (y as usize) < self.dims[1] && (z as usize) < self.dims[2]
    }

    #[inline]
    fn local(x: usize, y: usize, z: usize) -> usize {
        (x % B) + B * ((y % B) + B * (z % B))
    }

    pub fn cell(&self, c: usize) -> Cell {
        Cell::decode(self.grid[c])
    }

    /// The 1024 bytes of brick b.
    pub fn brick(&self, b: u32) -> &[u8] {
        let o = b as usize * BRICK_BYTES;
        &self.bricks[o..o + BRICK_BYTES]
    }

    /// (material, damage) of a voxel; air outside the world.
    pub fn get(&self, x: i32, y: i32, z: i32) -> (u8, u8) {
        if !self.in_bounds(x, y, z) {
            return (0, 0);
        }
        let (x, y, z) = (x as usize, y as usize, z as usize);
        match self.cell(self.cell_index(x / B, y / B, z / B)) {
            Cell::Empty(_) => (0, 0),
            Cell::Uniform(m) => (m, 0),
            Cell::Brick(b) => {
                let o = b as usize * BRICK_BYTES + 2 * Self::local(x, y, z);
                (self.bricks[o], self.bricks[o + 1])
            }
        }
    }

    fn mark_dirty(&mut self, c: usize, was_empty: bool) {
        if self.dirty_flag[c] == 0 {
            self.dirty_flag[c] = if was_empty { 2 } else { 1 };
            self.dirty.push(c as u32);
        }
    }

    /// A new brick filled with (m, 0). Panics when the store is full: the spike reports that as a failed budget.
    fn alloc(&mut self, m: u8) -> u32 {
        let b = match self.free.pop() {
            Some(b) => b,
            None => {
                let n = (self.bricks.len() / BRICK_BYTES) as u32;
                assert!(n < self.capacity, "brick store full: {} bricks (world.brick_capacity)", self.capacity);
                self.bricks.resize(self.bricks.len() + BRICK_BYTES, 0);
                n
            }
        };
        let o = b as usize * BRICK_BYTES;
        for v in self.bricks[o..o + BRICK_BYTES].chunks_exact_mut(2) {
            v[0] = m;
            v[1] = 0;
        }
        b
    }

    /// Makes cell c a brick (if it is not one) and returns it.
    fn ensure_brick(&mut self, c: usize) -> u32 {
        match self.cell(c) {
            Cell::Brick(b) => b,
            Cell::Empty(_) => {
                let b = self.alloc(0);
                self.grid[c] = Cell::Brick(b).encode();
                b
            }
            Cell::Uniform(m) => {
                let b = self.alloc(m);
                self.grid[c] = Cell::Brick(b).encode();
                b
            }
        }
    }

    /// Sets one voxel (air carries no damage). The cell is compacted, the heights and skip distances follow at
    /// `commit`.
    pub fn set(&mut self, x: i32, y: i32, z: i32, m: u8, dmg: u8) {
        if !self.in_bounds(x, y, z) {
            return;
        }
        let (x, y, z) = (x as usize, y as usize, z as usize);
        let c = self.cell_index(x / B, y / B, z / B);
        let cell = self.cell(c);
        match cell {
            Cell::Empty(_) if m == 0 => return,
            Cell::Uniform(u) if u == m && dmg == 0 => return,
            _ => {}
        }
        self.mark_dirty(c, cell.is_empty());
        let b = self.ensure_brick(c);
        let o = b as usize * BRICK_BYTES + 2 * Self::local(x, y, z);
        let old = (self.bricks[o], self.bricks[o + 1]);
        let new = (m, if m == 0 { 0 } else { dmg });
        self.bricks[o] = new.0;
        self.bricks[o + 1] = new.1;
        if self.track {
            self.log_edit(x, z, edit_kind(old, new));
        }
    }

    /// Sets a whole cell to one material (0 = air), freeing its brick.
    pub fn set_cell(&mut self, c: usize, m: u8) {
        let cell = self.cell(c);
        let same = match cell {
            Cell::Empty(_) => m == 0,
            Cell::Uniform(u) => u == m,
            Cell::Brick(_) => false,
        };
        if same {
            return;
        }
        self.mark_dirty(c, cell.is_empty());
        if self.track {
            // The whole cell: its four corner columns stand for it (a zone is never narrower than a cell).
            let kind = match cell {
                Cell::Empty(_) => edit_kind((0, 0), (m, 0)),
                Cell::Uniform(u) => edit_kind((u, 0), (m, 0)),
                Cell::Brick(_) => if solid(m) { EDIT_ADDED } else { EDIT_REMOVED },
            };
            let (cx, cz) = (c % self.cdims[0], c / (self.cdims[0] * self.cdims[1]));
            for (dx, dz) in [(0, 0), (B - 1, 0), (0, B - 1), (B - 1, B - 1)] {
                self.log_edit(cx * B + dx, cz * B + dz, kind);
            }
        }
        if let Cell::Brick(b) = cell {
            self.free.push(b);
        }
        self.grid[c] = if m == 0 { Cell::Empty(1) } else { Cell::Uniform(m) }.encode();
    }

    /// Writes every voxel of cell (cx, cy, cz) from f(lx, ly, lz) -> material (undamaged).
    pub fn write_cell(&mut self, cx: usize, cy: usize, cz: usize, mut f: impl FnMut(usize, usize, usize) -> u8) {
        let c = self.cell_index(cx, cy, cz);
        let cell = self.cell(c);
        self.mark_dirty(c, cell.is_empty());
        let b = self.ensure_brick(c);
        let o = b as usize * BRICK_BYTES;
        for lz in 0..B {
            for ly in 0..B {
                for lx in 0..B {
                    let i = o + 2 * (lx + B * (ly + B * lz));
                    self.bricks[i] = f(lx, ly, lz);
                    self.bricks[i + 1] = 0;
                }
            }
        }
    }

    /// Fills the voxel box [lo, hi) with material m (0 = air): whole cells at once, the edges voxel by voxel.
    pub fn fill_box(&mut self, lo: [i32; 3], hi: [i32; 3], m: u8) {
        let lo = [0, 1, 2].map(|k| lo[k].max(0));
        let hi = [0, 1, 2].map(|k| hi[k].min(self.dims[k] as i32));
        if (0..3).any(|k| lo[k] >= hi[k]) {
            return;
        }
        let bi = B as i32;
        for cz in lo[2] / bi..=(hi[2] - 1) / bi {
            for cy in lo[1] / bi..=(hi[1] - 1) / bi {
                for cx in lo[0] / bi..=(hi[0] - 1) / bi {
                    let c0 = [cx * bi, cy * bi, cz * bi];
                    let whole = (0..3).all(|k| lo[k] <= c0[k] && c0[k] + bi <= hi[k]);
                    if whole {
                        let c = self.cell_index(cx as usize, cy as usize, cz as usize);
                        self.set_cell(c, m);
                        continue;
                    }
                    for z in lo[2].max(c0[2])..hi[2].min(c0[2] + bi) {
                        for y in lo[1].max(c0[1])..hi[1].min(c0[1] + bi) {
                            for x in lo[0].max(c0[0])..hi[0].min(c0[0] + bi) {
                                self.set(x, y, z, m, 0);
                            }
                        }
                    }
                }
            }
        }
    }

    /// A brick whose voxels are all one material and whole goes back to Empty or Uniform; returns the new cell.
    fn compact(&mut self, c: usize) -> Cell {
        let Cell::Brick(b) = self.cell(c) else { return self.cell(c) };
        let d = self.brick(b);
        let m = d[0];
        if d.chunks_exact(2).all(|v| v[0] == m && v[1] == 0) {
            self.free.push(b);
            let new = if m == 0 { Cell::Empty(1) } else { Cell::Uniform(m) };
            self.grid[c] = new.encode();
            return new;
        }
        Cell::Brick(b)
    }

    /// Applies the changes since the last commit: compacts the touched cells, updates the height map and the skip
    /// distances, and queues the cells for the GPU (`changed`). Returns how many cells it handled.
    ///
    /// S4.5, the fix of S4-SOLVER.md section 10: a cell that became solid lowers the skip distance of the empty cells
    /// within SKIP_MAX to their distance from it (exact, no recompute); a cell that is air now gets distance 1 (always
    /// safe) and the box round it is queued for the real recompute, `skip_boxes_per_commit` boxes a commit. Every
    /// empty cell whose distance drops goes to the GPU too; one that rises does not (the GPU's lower value is safe).
    pub fn commit(&mut self) -> usize {
        let t0 = std::time::Instant::now();
        let list = std::mem::take(&mut self.dirty);
        let mut emptied: Vec<usize> = Vec::new();
        let mut filled: Vec<usize> = Vec::new();
        let mut cols: Vec<(usize, usize)> = Vec::new();
        let mut col_seen = std::collections::HashSet::new();
        for &c in &list {
            let c = c as usize;
            let was_empty = self.dirty_flag[c] == 2;
            self.dirty_flag[c] = 0;
            let now = self.compact(c);
            if now.is_empty() {
                // Air now (emptied, or touched and back to air): 1 at once, the real value from the queue.
                self.grid[c] = Cell::Empty(1).encode();
                emptied.push(c);
            } else if was_empty {
                filled.push(c);
            }
            let cx = c % self.cdims[0];
            let cz = c / (self.cdims[0] * self.cdims[1]);
            if col_seen.insert((cx, cz)) {
                cols.push((cx, cz));
            }
            self.changed.push(c as u32);
        }
        for (cx, cz) in cols {
            self.update_heights_cell_column(cx, cz);
        }
        let r = SKIP_MAX as i32;
        let cd = self.cdims;
        let coords = move |c: usize| [(c % cd[0]) as i32, ((c / cd[0]) % cd[1]) as i32, (c / (cd[0] * cd[1])) as i32];
        // Many filled cells together (water filling a crater, a heap): one exact box now is cheaper than lowering
        // round each; a few: each lowers its neighbours.
        let (mut flo, mut fhi) = ([i32::MAX; 3], [i32::MIN; 3]);
        for &c in &filled {
            let p = coords(c);
            for k in 0..3 {
                flo[k] = flo[k].min(p[k]);
                fhi[k] = fhi[k].max(p[k]);
            }
        }
        if filled.len() > FILLED_ONE_BOX && (0..3).all(|k| fhi[k] - flo[k] <= 2 * r) {
            self.rebuild_skip_box(flo.map(|v| v - r), fhi.map(|v| v + r));
        } else {
            for c in filled {
                self.lower_skip_around(c);
            }
        }
        // One box round the emptied cells when they sit together (one blast, one piece), else one box each.
        let (mut lo, mut hi) = ([i32::MAX; 3], [i32::MIN; 3]);
        for &c in &emptied {
            let p = coords(c);
            for k in 0..3 {
                lo[k] = lo[k].min(p[k]);
                hi[k] = hi[k].max(p[k]);
            }
        }
        if !emptied.is_empty() && (0..3).all(|k| hi[k] - lo[k] <= 2 * r) {
            self.skip_queue.push_back((lo.map(|v| v - r), hi.map(|v| v + r)));
        } else {
            for c in emptied {
                let p = coords(c);
                self.skip_queue.push_back((p.map(|v| v - r), p.map(|v| v + r)));
            }
        }
        // S4.8: a queued box costs about 1.5 ms (29^3 cells, two passes); two a commit put the tower's commits at 3-4.7 ms
        // with one cell touched. One a commit, and none when the commit has already taken 1 ms: the emptied cells are
        // safe at 1 meanwhile, only the rays step shorter there.
        for _ in 0..self.skip_boxes_per_commit {
            if t0.elapsed().as_secs_f64() > 1e-3 {
                break;
            }
            let Some((a, b)) = self.skip_queue.pop_front() else { break };
            self.rebuild_skip_box(a, b);
        }
        list.len()
    }

    /// Boxes of skip distances still waiting for their recompute.
    pub fn skip_pending(&self) -> usize {
        self.skip_queue.len()
    }

    /// Recomputes every queued box now (headless runs and tests).
    pub fn flush_skip(&mut self) {
        while let Some((a, b)) = self.skip_queue.pop_front() {
            self.rebuild_skip_box(a, b);
        }
    }

    /// Cell c became solid: every empty cell within SKIP_MAX gets min(its distance, its distance from c).
    fn lower_skip_around(&mut self, c: usize) {
        let r = SKIP_MAX as i32;
        let cd = [self.cdims[0] as i32, self.cdims[1] as i32, self.cdims[2] as i32];
        let p = [(c % self.cdims[0]) as i32, ((c / self.cdims[0]) % self.cdims[1]) as i32, (c / (self.cdims[0] * self.cdims[1])) as i32];
        for z in (p[2] - r).max(0)..=(p[2] + r).min(cd[2] - 1) {
            for y in (p[1] - r).max(0)..=(p[1] + r).min(cd[1] - 1) {
                for x in (p[0] - r).max(0)..=(p[0] + r).min(cd[0] - 1) {
                    let e = self.cell_index(x as usize, y as usize, z as usize);
                    let Cell::Empty(s) = self.cell(e) else { continue };
                    let d = (x - p[0]).abs().max((y - p[1]).abs()).max((z - p[2]).abs()) as u8;
                    if d < s {
                        self.grid[e] = Cell::Empty(d.max(1)).encode();
                        self.changed.push(e as u32);
                    }
                }
            }
        }
    }

    /// Compacts every cell and rebuilds heights and skip distances from scratch (after generation).
    pub fn rebuild(&mut self) {
        for c in std::mem::take(&mut self.dirty) {
            self.dirty_flag[c as usize] = 0;
        }
        self.skip_queue.clear();
        for c in 0..self.grid.len() {
            self.compact(c);
        }
        for cz in 0..self.cdims[2] {
            for cx in 0..self.cdims[0] {
                self.update_heights_cell_column(cx, cz);
            }
        }
        self.rebuild_skip_all();
        self.changed = (0..self.grid.len() as u32).collect();
    }

    /// Top solid voxel + 1 of the voxel column (x, z), from the cells down.
    pub fn column_top(&self, x: usize, z: usize) -> u16 {
        for cy in (0..self.cdims[1]).rev() {
            match self.cell(self.cell_index(x / B, cy, z / B)) {
                Cell::Empty(_) => continue,
                Cell::Uniform(_) => return ((cy + 1) * B) as u16,
                Cell::Brick(b) => {
                    let d = self.brick(b);
                    for ly in (0..B).rev() {
                        if d[2 * ((x % B) + B * (ly + B * (z % B)))] != 0 {
                            return (cy * B + ly + 1) as u16;
                        }
                    }
                }
            }
        }
        0
    }

    fn update_heights_cell_column(&mut self, cx: usize, cz: usize) {
        for z in cz * B..(cz + 1) * B {
            for x in cx * B..(cx + 1) * B {
                self.heights[x + self.dims[0] * z] = self.column_top(x, z);
            }
        }
    }

    fn rebuild_skip_all(&mut self) {
        let c = self.cdims;
        self.rebuild_skip_box([0, 0, 0], [c[0] as i32 - 1, c[1] as i32 - 1, c[2] as i32 - 1]);
    }

    /// Recomputes the skip distance of the empty cells in the cell box [lo, hi] (inclusive). It works on the box
    /// grown by SKIP_MAX, so every value written back is exact: a two-pass chamfer over the 26 neighbours gives
    /// the exact Chebyshev distance, capped at SKIP_MAX. Outside the world counts as air.
    pub fn rebuild_skip_box(&mut self, lo: [i32; 3], hi: [i32; 3]) {
        let r = SKIP_MAX as i32;
        let cd = [self.cdims[0] as i32, self.cdims[1] as i32, self.cdims[2] as i32];
        let lo = [0, 1, 2].map(|k| lo[k].max(0));
        let hi = [0, 1, 2].map(|k| hi[k].min(cd[k] - 1));
        if (0..3).any(|k| lo[k] > hi[k]) {
            return;
        }
        let glo = [0, 1, 2].map(|k| (lo[k] - r).max(0));
        let ghi = [0, 1, 2].map(|k| (hi[k] + r).min(cd[k] - 1));
        let n = [0, 1, 2].map(|k| (ghi[k] - glo[k] + 1) as usize);
        let idx = |x: usize, y: usize, z: usize| x + n[0] * (y + n[1] * z);
        let mut d = vec![SKIP_MAX; n[0] * n[1] * n[2]];
        for z in 0..n[2] {
            for y in 0..n[1] {
                for x in 0..n[0] {
                    let c = self.cell_index(x + glo[0] as usize, y + glo[1] as usize, z + glo[2] as usize);
                    if !self.cell(c).is_empty() {
                        d[idx(x, y, z)] = 0;
                    }
                }
            }
        }
        // Forward pass: the 13 neighbours already visited in (z, y, x) order; backward: the other 13.
        for pass in 0..2 {
            let fwd = pass == 0;
            for zi in 0..n[2] {
                let z = if fwd { zi } else { n[2] - 1 - zi };
                for yi in 0..n[1] {
                    let y = if fwd { yi } else { n[1] - 1 - yi };
                    for xi in 0..n[0] {
                        let x = if fwd { xi } else { n[0] - 1 - xi };
                        let i = idx(x, y, z);
                        let mut v = d[i];
                        if v == 0 {
                            continue;
                        }
                        for dz in -1i32..=1 {
                            for dy in -1i32..=1 {
                                for dx in -1i32..=1 {
                                    let before = (dz, dy, dx) < (0, 0, 0);
                                    if (dz, dy, dx) == (0, 0, 0) || before != fwd {
                                        continue;
                                    }
                                    let (nx, ny, nz) = (x as i32 + dx, y as i32 + dy, z as i32 + dz);
                                    if nx < 0 || ny < 0 || nz < 0 || nx >= n[0] as i32 || ny >= n[1] as i32 || nz >= n[2] as i32 {
                                        continue;
                                    }
                                    let w = d[idx(nx as usize, ny as usize, nz as usize)].saturating_add(1);
                                    if w < v {
                                        v = w;
                                    }
                                }
                            }
                        }
                        d[i] = v;
                    }
                }
            }
        }
        for cz in lo[2]..=hi[2] {
            for cy in lo[1]..=hi[1] {
                for cx in lo[0]..=hi[0] {
                    let c = self.cell_index(cx as usize, cy as usize, cz as usize);
                    if self.cell(c).is_empty() {
                        let v = d[idx((cx - glo[0]) as usize, (cy - glo[1]) as usize, (cz - glo[2]) as usize)];
                        let v = v.clamp(1, SKIP_MAX);
                        // S4.5: a distance that drops goes to the GPU too (before, only the touched cells went, and a
                        // cell beside a new solid one could leap over it). One that rises stays lower on the GPU: still
                        // safe, and a blast raises thousands.
                        if let Cell::Empty(old) = self.cell(c)
                            && v < old
                        {
                            self.changed.push(c as u32);
                        }
                        self.grid[c] = Cell::Empty(v).encode();
                    }
                }
            }
        }
    }

    /// S4.3: the materials of the box [lo, lo + n), air outside the world; index x + nx * (y + ny * z). Copied cell
    /// by cell (a uniform cell fills its rows, a brick copies its bytes), for the physics tiles.
    pub fn copy_mats(&self, lo: [i32; 3], n: [usize; 3]) -> Vec<u8> {
        let mut out = vec![0u8; n[0] * n[1] * n[2]];
        let d = self.dims.map(|v| v as i32);
        let a = [lo[0].max(0), lo[1].max(0), lo[2].max(0)];
        let b = [(lo[0] + n[0] as i32).min(d[0]), (lo[1] + n[1] as i32).min(d[1]), (lo[2] + n[2] as i32).min(d[2])];
        if a[0] >= b[0] || a[1] >= b[1] || a[2] >= b[2] {
            return out;
        }
        let bi = B as i32;
        for cz in a[2] / bi..=(b[2] - 1) / bi {
            for cy in a[1] / bi..=(b[1] - 1) / bi {
                for cx in a[0] / bi..=(b[0] - 1) / bi {
                    let cell = self.cell(self.cell_index(cx as usize, cy as usize, cz as usize));
                    let (ax, bx) = (a[0].max(cx * bi), b[0].min(cx * bi + bi));
                    let (ay, by) = (a[1].max(cy * bi), b[1].min(cy * bi + bi));
                    let (az, bz) = (a[2].max(cz * bi), b[2].min(cz * bi + bi));
                    match cell {
                        Cell::Empty(_) => {}
                        Cell::Uniform(m) => {
                            for zz in az..bz {
                                for yy in ay..by {
                                    let row = (ax - lo[0]) as usize + n[0] * ((yy - lo[1]) as usize + n[1] * (zz - lo[2]) as usize);
                                    out[row..row + (bx - ax) as usize].fill(m);
                                }
                            }
                        }
                        Cell::Brick(br) => {
                            let o = br as usize * BRICK_BYTES;
                            for zz in az..bz {
                                for yy in ay..by {
                                    let row = (ax - lo[0]) as usize + n[0] * ((yy - lo[1]) as usize + n[1] * (zz - lo[2]) as usize);
                                    for xx in ax..bx {
                                        out[row + (xx - ax) as usize] =
                                            self.bricks[o + 2 * Self::local(xx as usize, yy as usize, zz as usize)];
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        out
    }

    /// Bricks in use (slots taken less the free ones), without walking the grid.
    pub fn bricks_in_use(&self) -> usize {
        self.bricks.len() / BRICK_BYTES - self.free.len()
    }

    pub fn stats(&self) -> Stats {
        let mut s = Stats { cells: self.grid.len(), ..Default::default() };
        for &v in &self.grid {
            match Cell::decode(v) {
                Cell::Empty(_) => s.empty += 1,
                Cell::Uniform(_) => s.uniform += 1,
                Cell::Brick(_) => s.bricks_live += 1,
            }
        }
        s.bricks_slots = self.bricks.len() / BRICK_BYTES;
        s.bytes = self.grid.len() * 4 + self.bricks.len() + self.heights.len() * 2;
        s
    }

    /// A hash of every voxel's (material, damage), for the determinism test and the measurement row.
    pub fn content_hash(&self) -> u64 {
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        let mut eat = |b: u8| {
            h ^= b as u64;
            h = h.wrapping_mul(0x0000_0100_0000_01b3);
        };
        for &v in &self.grid {
            match Cell::decode(v) {
                Cell::Empty(_) => eat(0),
                Cell::Uniform(m) => {
                    eat(1);
                    eat(m);
                }
                Cell::Brick(b) => {
                    eat(2);
                    for &x in self.brick(b) {
                        eat(x);
                    }
                }
            }
        }
        h
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn small() -> VoxelWorld {
        VoxelWorld::new([64, 64, 64], 4096, 64)
    }

    /// Every empty cell's skip s: no cell within Chebyshev distance s - 1 is solid.
    fn check_skip(w: &VoxelWorld) {
        let cd = w.cdims.map(|v| v as i32);
        for cz in 0..cd[2] {
            for cy in 0..cd[1] {
                for cx in 0..cd[0] {
                    let Cell::Empty(s) = w.cell(w.cell_index(cx as usize, cy as usize, cz as usize)) else { continue };
                    assert!((1..=SKIP_MAX).contains(&s));
                    let r = s as i32 - 1;
                    for z in (cz - r).max(0)..=(cz + r).min(cd[2] - 1) {
                        for y in (cy - r).max(0)..=(cy + r).min(cd[1] - 1) {
                            for x in (cx - r).max(0)..=(cx + r).min(cd[0] - 1) {
                                let c = w.cell_index(x as usize, y as usize, z as usize);
                                assert!(w.cell(c).is_empty(), "cell ({cx},{cy},{cz}) skip {s} but ({x},{y},{z}) is solid");
                            }
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn cell_encoding_round_trips() {
        for c in [Cell::Empty(1), Cell::Empty(7), Cell::Uniform(17), Cell::Uniform(255), Cell::Brick(0), Cell::Brick(131_071)] {
            assert_eq!(Cell::decode(c.encode()), c);
        }
    }

    #[test]
    fn set_and_get_a_voxel() {
        let mut w = small();
        assert_eq!(w.get(10, 20, 30), (0, 0));
        w.set(10, 20, 30, 17, 40);
        assert_eq!(w.get(10, 20, 30), (17, 40));
        assert_eq!(w.get(11, 20, 30), (0, 0));
        assert_eq!(w.get(-1, 0, 0), (0, 0), "outside is air");
        w.commit();
        assert_eq!(w.get(10, 20, 30), (17, 40));
        assert_eq!(w.stats().bricks_live, 1);
    }

    #[test]
    fn uniform_cell_turns_into_brick_and_back() {
        let mut w = small();
        w.fill_box([8, 8, 8], [16, 16, 16], 4);
        w.commit();
        let c = w.cell_index(1, 1, 1);
        assert_eq!(w.cell(c), Cell::Uniform(4), "a whole cell stays uniform");
        assert_eq!(w.stats().bricks_live, 0);
        w.set(9, 9, 9, 0, 0);
        assert!(matches!(w.cell(c), Cell::Brick(_)), "one voxel taken out makes a brick");
        assert_eq!(w.get(9, 9, 9), (0, 0));
        assert_eq!(w.get(10, 9, 9), (4, 0));
        w.commit();
        assert!(matches!(w.cell(c), Cell::Brick(_)));
        w.set(9, 9, 9, 4, 0);
        w.commit();
        assert_eq!(w.cell(c), Cell::Uniform(4), "filled back whole: brick freed");
        assert_eq!(w.stats().bricks_live, 0);
        assert_eq!(w.stats().bricks_slots, 1, "the slot stays for reuse");
        w.set(20, 20, 20, 3, 0);
        w.commit();
        assert_eq!(w.stats().bricks_slots, 1, "a new brick reuses the freed slot");
    }

    #[test]
    fn damaged_voxel_keeps_the_brick() {
        let mut w = small();
        w.fill_box([0, 0, 0], [8, 8, 8], 17);
        w.set(3, 3, 3, 17, 100);
        w.commit();
        assert!(matches!(w.cell(0), Cell::Brick(_)));
        assert_eq!(w.get(3, 3, 3), (17, 100));
    }

    #[test]
    fn emptied_brick_is_freed() {
        let mut w = small();
        w.set(5, 5, 5, 18, 0);
        w.commit();
        assert_eq!(w.stats().bricks_live, 1);
        w.set(5, 5, 5, 0, 0);
        w.commit();
        assert_eq!(w.stats().bricks_live, 0);
        assert!(w.cell(0).is_empty());
    }

    #[test]
    fn height_map_follows_changes() {
        let mut w = small();
        w.fill_box([0, 0, 0], [64, 12, 64], 3);
        w.commit();
        assert_eq!(w.heights[5 + 64 * 7], 12);
        w.set(5, 30, 7, 17, 0);
        w.commit();
        assert_eq!(w.heights[5 + 64 * 7], 31);
        w.set(5, 30, 7, 0, 0);
        w.fill_box([4, 8, 6], [7, 12, 9], 0);
        w.commit();
        assert_eq!(w.heights[5 + 64 * 7], 8, "a hole lowers the column");
        assert_eq!(w.heights[0], 12);
    }

    #[test]
    fn skip_distances_are_safe() {
        let mut w = small();
        w.fill_box([0, 0, 0], [64, 9, 64], 3);
        w.set(40, 50, 40, 17, 0);
        w.rebuild();
        check_skip(&w);
        assert_eq!(w.cell(w.cell_index(5, 3, 5)), Cell::Empty(2), "two cells above solid ground");
        // Incremental: a new solid cell lowers the distances round it, a removed one raises nothing unsafe.
        w.set(8, 40, 8, 18, 0);
        w.commit();
        check_skip(&w);
        w.set(40, 50, 40, 0, 0);
        w.commit();
        check_skip(&w);
        w.fill_box([16, 0, 16], [40, 9, 40], 0);
        w.commit();
        check_skip(&w);
    }

    /// S4.5: after the queue is done, the distances are the ones a full rebuild gives.
    #[test]
    fn commit_then_the_queue_gives_the_exact_distances() {
        let mut w = small();
        w.fill_box([0, 0, 0], [64, 9, 64], 3);
        w.fill_box([20, 9, 20], [28, 40, 28], 17);
        w.rebuild();
        // A blast, a scattered fill, a whole cell emptied, and the tower cut: emptied and filled cells together.
        w.fill_box([0, 0, 0], [12, 9, 12], 0);
        w.set(60, 60, 60, 18, 0);
        w.set(2, 50, 60, 18, 0);
        w.fill_box([20, 16, 20], [28, 24, 28], 0);
        // A heap: 27 cells filled together take the one-box path.
        w.fill_box([36, 24, 36], [60, 48, 60], 18);
        w.skip_boxes_per_commit = 0;
        w.commit();
        check_skip(&w);
        assert!(w.skip_pending() > 0, "the emptied cells wait for their recompute");
        w.flush_skip();
        check_skip(&w);
        let g = w.grid.clone();
        w.rebuild_skip_all();
        assert_eq!(g, w.grid, "incremental distances = full rebuild");
    }

    /// S4.5: a filled cell lowers the empty cells round it at once, and they go to the GPU; an emptied cell is 1 at
    /// once.
    #[test]
    fn a_fill_lowers_its_neighbours_and_an_emptied_cell_is_one() {
        let mut w = small();
        w.fill_box([0, 0, 0], [64, 9, 64], 3);
        w.rebuild();
        w.changed.clear();
        w.set(36, 44, 36, 18, 0);
        w.commit();
        check_skip(&w);
        let n = w.cell_index(5, 5, 4);
        assert_eq!(w.cell(n), Cell::Empty(1), "beside the new cell (4, 5, 4)");
        assert!(w.changed.contains(&(n as u32)), "the lowered neighbour is uploaded");
        assert_eq!(w.cell(w.cell_index(4, 5, 7)), Cell::Empty(3));
        w.changed.clear();
        w.skip_boxes_per_commit = 0;
        w.set(36, 44, 36, 0, 0);
        w.commit();
        assert_eq!(w.cell(w.cell_index(4, 5, 4)), Cell::Empty(1), "emptied: 1 at once");
        check_skip(&w);
        w.flush_skip();
        assert_eq!(w.cell(n), Cell::Empty(4), "the queue raises it back (the ground's top cell is y 1)");
        assert!(!w.changed.contains(&(n as u32)), "a rise is not uploaded: the GPU's 1 stays, safe");
    }

    #[test]
    fn tracked_changes_log_their_kind() {
        let mut w = small();
        w.fill_box([0, 0, 0], [64, 8, 64], 3);
        w.fill_box([8, 8, 8], [16, 16, 16], 17);
        assert!(w.edits.is_empty(), "nothing logged while tracking is off");
        w.track = true;
        let kind = |w: &VoxelWorld, i: usize| (w.edits[i] >> EDIT_SHIFT, (w.edits[i] & EDIT_COL) as usize);
        w.set(9, 9, 9, 17, 80);
        assert_eq!(kind(&w, 0), (EDIT_DAMAGED, 9 + 64 * 9));
        w.set(9, 9, 9, 0, 0);
        assert_eq!(kind(&w, 1).0, EDIT_REMOVED);
        w.set(30, 30, 30, 18, 0);
        assert_eq!(kind(&w, 2).0, EDIT_ADDED);
        w.set(30, 31, 30, id_dirt(), 0);
        assert_eq!(w.edits.len(), 3, "natural ground appearing is not an addition");
        w.set(30, 31, 30, crate::materials::id::WATER, 0);
        assert_eq!(kind(&w, 3).0, EDIT_REMOVED, "water counts as air: dirt turned to water is a removal");
        w.set(5, 5, 5, 0, 0);
        assert_eq!(kind(&w, 4).0, EDIT_REMOVED, "ground taken out is a removal: it may hold a building up");
        w.edits.clear();
        w.fill_box([8, 8, 8], [16, 16, 16], 0);
        assert!(w.edits.len() >= 4 && w.edits.iter().all(|e| e >> EDIT_SHIFT == EDIT_REMOVED), "a whole cell emptied");
    }

    fn id_dirt() -> u8 {
        crate::materials::id::DIRT
    }

    #[test]
    #[should_panic(expected = "brick store full")]
    fn full_store_is_reported() {
        let mut w = VoxelWorld::new([64, 64, 64], 2, 64);
        w.set(1, 1, 1, 3, 0);
        w.set(9, 1, 1, 3, 0);
        w.set(17, 1, 1, 3, 0);
    }
}
