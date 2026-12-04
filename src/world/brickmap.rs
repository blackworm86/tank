//! The voxel world as a two-level brickmap (the voxel spike's DESIGN.md section 2, ADR-0001 Decision 4): a coarse
//! grid of 8³-voxel cells, each one empty (with a skip distance the renderer leaps by), uniform (one material, whole) or
//! a brick of 512 voxels holding (material, damage).
//!
//! Coordinates are voxels: x east, y up, z south. The grid and each brick are laid out `x + X * (y + Y * z)`, the
//! order of a 3D texture, so both go to the GPU as they are.
//!
//! Edits after generation (P2, the shots): [`VoxelWorld::set`] writes voxels and marks their cells; [`VoxelWorld::commit`]
//! then compacts those cells, frees the bricks they no longer need, updates the heights and the skip distances, and
//! lists the cells the GPU must receive ([`VoxelWorld::take_changed`]). This is the voxel spike's S3.1 and S4.5 code
//! (`voxel.rs`), rewritten.
//!
//! P3, the collapses: every material has a [`VoxelKind`] (air-like, natural ground, built). While tracking is on,
//! [`VoxelWorld::set`] logs what each change did to its column ([`Edit`]): the collapse solver reads the log to mark
//! the zones a change touches (the spike's S4.1, S4-SOLVER.md section 4).

use std::{collections::VecDeque, fmt};

/// Brick side in voxels: part of the architecture (the renderer's shader shares it), not a tuning value.
pub const B: usize = 8;
const B3: usize = B * B * B;
/// Bytes of one brick: (material, damage) per voxel.
pub const BRICK_BYTES: usize = B3 * 2;
/// The largest skip distance an empty cell stores, in cells.
pub const SKIP_MAX: u8 = 7;

const TAG_SHIFT: u32 = 30;
const LOW: u32 = (1 << TAG_SHIFT) - 1;
const TAG_EMPTY: u32 = 0;
const TAG_UNIFORM: u32 = 1;
const TAG_BRICK: u32 = 2;

/// One grid cell, decoded. Encoded in a `u32`: the tag in the top 2 bits, the value in the low 30.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Cell {
    /// Air; the distance (1..=7 cells, Chebyshev) to the nearest cell that is not air.
    Empty(u8),
    /// The whole cell is one material, undamaged.
    Uniform(u8),
    /// The cell's voxels live in this brick.
    Brick(u32),
}

impl Cell {
    /// The cell as the grid and the GPU store it.
    ///
    /// ```
    /// use rustline::world::brickmap::Cell;
    /// for c in [Cell::Empty(3), Cell::Uniform(7), Cell::Brick(123_456)] {
    ///     assert_eq!(Cell::decode(c.encode()), c);
    /// }
    /// ```
    pub fn encode(self) -> u32 {
        match self {
            Cell::Empty(s) => (TAG_EMPTY << TAG_SHIFT) | u32::from(s),
            Cell::Uniform(m) => (TAG_UNIFORM << TAG_SHIFT) | u32::from(m),
            Cell::Brick(b) => (TAG_BRICK << TAG_SHIFT) | (b & LOW),
        }
    }

    /// A stored cell back to its kind.
    pub fn decode(v: u32) -> Cell {
        match v >> TAG_SHIFT {
            TAG_EMPTY => Cell::Empty((v & LOW) as u8),
            TAG_UNIFORM => Cell::Uniform((v & LOW) as u8),
            _ => Cell::Brick(v & LOW),
        }
    }

    /// True for air.
    pub fn is_empty(self) -> bool {
        matches!(self, Cell::Empty(_))
    }
}

/// What a material is to the collapses (S4-SOLVER.md section 3).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum VoxelKind {
    /// Air, and water: nothing rests on it and it holds nothing up.
    #[default]
    Empty,
    /// Natural ground: it never falls and it anchors what is built on it or beside it.
    Natural,
    /// Built: it stands only while the statics hold it.
    Built,
}

/// What a logged change did to a voxel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EditKind {
    /// A solid voxel was taken out (or became water).
    Removed,
    /// A solid voxel only took damage.
    Damaged,
    /// A built voxel appeared where there was none, or a voxel changed material.
    Added,
}

/// One logged change: the column (`x + X * z`) and what happened there, packed in 32 bits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Edit(u32);

const EDIT_SHIFT: u32 = 30;
const EDIT_COL: u32 = (1 << EDIT_SHIFT) - 1;

impl Edit {
    /// A change of `kind` in column `col`.
    ///
    /// ```
    /// use rustline::world::brickmap::{Edit, EditKind};
    /// let e = Edit::new(12_345, EditKind::Damaged);
    /// assert_eq!((e.column(), e.kind()), (12_345, EditKind::Damaged));
    /// ```
    pub fn new(col: usize, kind: EditKind) -> Self {
        let k = match kind {
            EditKind::Removed => 1,
            EditKind::Damaged => 2,
            EditKind::Added => 3,
        };
        Self((col as u32 & EDIT_COL) | (k << EDIT_SHIFT))
    }

    /// The column, `x + X * z`.
    pub fn column(self) -> usize {
        (self.0 & EDIT_COL) as usize
    }

    /// What happened.
    pub fn kind(self) -> EditKind {
        match self.0 >> EDIT_SHIFT {
            1 => EditKind::Removed,
            2 => EditKind::Damaged,
            _ => EditKind::Added,
        }
    }
}

/// Why the world could not be built.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BrickmapError {
    /// A size that is not a whole, positive number of cells.
    BadSize([usize; 3]),
    /// More bricks than the store may hold (`[world] brick_capacity`).
    Full(u32),
}

impl fmt::Display for BrickmapError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::BadSize(d) => write!(f, "world size {d:?} voxels is not a whole number of {B}-voxel cells"),
            Self::Full(c) => write!(f, "the brick store is full: {c} bricks ([world] brick_capacity)"),
        }
    }
}

impl std::error::Error for BrickmapError {}

/// Counts for the measurement line.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BrickmapStats {
    /// Grid cells.
    pub cells: usize,
    /// Cells of air.
    pub empty: usize,
    /// Cells of one whole material.
    pub uniform: usize,
    /// Cells held in bricks.
    pub bricks: usize,
    /// Bytes of grid, bricks and heights.
    pub bytes: usize,
}

/// The voxel world.
#[derive(Clone, Debug)]
pub struct VoxelWorld {
    dims: [usize; 3],
    cdims: [usize; 3],
    grid: Vec<u32>,
    bricks: Vec<u8>,
    /// Brick slots given back, reused before the store grows.
    free: Vec<u32>,
    capacity: u32,
    heights: Vec<u16>,
    /// Per column of cells (x + cdims[0] * z): how many commits touched it, for readers that cache what is under it.
    col_gen: Vec<u32>,
    /// Cells touched since the last commit and what each was then (`DIRTY_*`), with their list.
    dirty_flag: Vec<u8>,
    dirty: Vec<u32>,
    /// Cells whose stored value changed since the GPU last took them.
    changed: Vec<u32>,
    /// Inclusive cell boxes whose skip distances wait for their exact recompute, oldest first.
    skip_queue: VecDeque<([i32; 3], [i32; 3])>,
    /// What each material id is to the collapses.
    kinds: [VoxelKind; 256],
    /// Whether [`VoxelWorld::set`] logs its changes, and the log.
    track: bool,
    edits: Vec<Edit>,
    /// km-1: voxels that could not be set because the store was full (a brick was needed and none was left).
    lost: u64,
}

/// `dirty_flag`: the cell is clean, was solid, or was air when first touched.
const DIRTY_NONE: u8 = 0;
const DIRTY_WAS_SOLID: u8 = 1;
const DIRTY_WAS_AIR: u8 = 2;

impl VoxelWorld {
    /// An empty world of `dims` voxels holding at most `capacity` bricks.
    ///
    /// ```
    /// use rustline::world::brickmap::VoxelWorld;
    /// let w = VoxelWorld::new([64, 32, 64], 100).unwrap();
    /// assert_eq!(w.get(3, 4, 5), (0, 0));
    /// assert!(VoxelWorld::new([60, 32, 64], 100).is_err());
    /// ```
    pub fn new(dims: [usize; 3], capacity: u32) -> Result<Self, BrickmapError> {
        if dims.iter().any(|&d| d == 0 || d % B != 0) {
            return Err(BrickmapError::BadSize(dims));
        }
        let cdims = dims.map(|d| d / B);
        let cells = cdims[0] * cdims[1] * cdims[2];
        Ok(Self {
            dims,
            cdims,
            grid: vec![Cell::Empty(SKIP_MAX).encode(); cells],
            bricks: Vec::new(),
            free: Vec::new(),
            capacity: capacity.min(LOW),
            heights: vec![0; dims[0] * dims[2]],
            col_gen: vec![0; dims[0].div_ceil(B) * dims[2].div_ceil(B)],
            dirty_flag: vec![DIRTY_NONE; cells],
            dirty: Vec::new(),
            changed: Vec::new(),
            skip_queue: VecDeque::new(),
            kinds: std::array::from_fn(|i| if i == 0 { VoxelKind::Empty } else { VoxelKind::Natural }),
            track: false,
            edits: Vec::new(),
            lost: 0,
        })
    }

    /// Sets what each material id is to the collapses (id 0 stays air). Until called, every id but 0 is natural.
    pub fn set_kinds(&mut self, kinds: [VoxelKind; 256]) {
        self.kinds = kinds;
        self.kinds[0] = VoxelKind::Empty;
    }

    /// What material `m` is to the collapses.
    pub fn kind(&self, m: u8) -> VoxelKind {
        self.kinds[m as usize]
    }

    /// Solid for the collapses: neither air nor water.
    pub fn is_solid(&self, m: u8) -> bool {
        self.kinds[m as usize] != VoxelKind::Empty
    }

    /// Built for the collapses.
    pub fn is_built(&self, m: u8) -> bool {
        self.kinds[m as usize] == VoxelKind::Built
    }

    /// Turns the log of changes on or off; returns whether it was on.
    pub fn set_tracking(&mut self, on: bool) -> bool {
        std::mem::replace(&mut self.track, on)
    }

    /// The changes logged since the last [`VoxelWorld::take_edits`].
    pub fn edits(&self) -> &[Edit] {
        &self.edits
    }

    /// Moves the logged changes into `out` (cleared first) and empties the log; the two vectors swap, so neither
    /// allocates once warm.
    pub fn take_edits(&mut self, out: &mut Vec<Edit>) {
        out.clear();
        std::mem::swap(out, &mut self.edits);
    }

    /// What changing voxel `old` into `new` did, for the log (`None`: nothing the collapses care about).
    fn edit_kind(&self, old: (u8, u8), new: (u8, u8)) -> Option<EditKind> {
        match (self.is_solid(old.0), self.is_solid(new.0)) {
            (true, false) => Some(EditKind::Removed),
            (false, true) => self.is_built(new.0).then_some(EditKind::Added),
            (true, true) if old.0 != new.0 => Some(EditKind::Added),
            (true, true) if old.1 != new.1 => Some(EditKind::Damaged),
            _ => None,
        }
    }

    /// Fills the box [lo, hi) with material `m`, undamaged (air with 0), through [`VoxelWorld::set`].
    ///
    /// ```
    /// use rustline::world::brickmap::VoxelWorld;
    /// let mut w = VoxelWorld::new([16, 16, 16], 8).unwrap();
    /// w.fill_box([1, 2, 3], [4, 5, 6], 9).unwrap();
    /// assert_eq!((w.get(1, 2, 3), w.get(3, 4, 5), w.get(4, 4, 5)), ((9, 0), (9, 0), (0, 0)));
    /// ```
    pub fn fill_box(&mut self, lo: [i32; 3], hi: [i32; 3], m: u8) -> Result<(), BrickmapError> {
        for z in lo[2]..hi[2] {
            for y in lo[1]..hi[1] {
                for x in lo[0]..hi[0] {
                    self.set(x, y, z, m, 0)?;
                }
            }
        }
        Ok(())
    }

    /// The materials of the box of `n` voxels from `lo` (air outside the world), laid out `x + nx * (y + ny * z)`.
    pub fn copy_mats(&self, lo: [i32; 3], n: [usize; 3]) -> Vec<u8> {
        let mut out = Vec::with_capacity(n[0] * n[1] * n[2]);
        for z in 0..n[2] as i32 {
            for y in 0..n[1] as i32 {
                for x in 0..n[0] as i32 {
                    out.push(self.get(lo[0] + x, lo[1] + y, lo[2] + z).0);
                }
            }
        }
        out
    }

    /// Size in voxels.
    pub fn dims(&self) -> [usize; 3] {
        self.dims
    }

    /// Size in cells.
    pub fn cdims(&self) -> [usize; 3] {
        self.cdims
    }

    /// The grid, one encoded [`Cell`] per cell, index `cx + CX * (cy + CY * cz)`.
    pub fn grid(&self) -> &[u32] {
        &self.grid
    }

    /// The bytes of brick `b`: (material, damage) per voxel, index `lx + 8 * (ly + 8 * lz)`.
    pub fn brick(&self, b: u32) -> &[u8] {
        let o = b as usize * BRICK_BYTES;
        &self.bricks[o..o + BRICK_BYTES]
    }

    /// Bricks held (slots taken less the slots given back).
    pub fn bricks_in_use(&self) -> usize {
        self.bricks.len() / BRICK_BYTES - self.free.len()
    }

    /// Brick slots the store has grown to.
    pub fn brick_slots(&self) -> usize {
        self.bricks.len() / BRICK_BYTES
    }

    /// True when voxel (x, y, z) is inside the world.
    pub fn in_bounds(&self, x: i32, y: i32, z: i32) -> bool {
        x >= 0 && y >= 0 && z >= 0 && (x as usize) < self.dims[0] && (y as usize) < self.dims[1] && (z as usize) < self.dims[2]
    }

    /// The most bricks the store may hold.
    pub fn capacity(&self) -> u32 {
        self.capacity
    }

    /// km-1: how many voxels could not be set because the store was full (each a change that did not happen).
    pub fn lost_to_full(&self) -> u64 {
        self.lost
    }

    /// km-1: the capacity narrowed to the bricks the store uses plus `margin` of them (at least `min`), never past the
    /// capacity it had: the GPU atlas is sized from it. Returns the new capacity.
    ///
    /// ```
    /// use rustline::world::brickmap::VoxelWorld;
    /// let mut w = VoxelWorld::new([64, 32, 64], 1000).unwrap();
    /// w.set(3, 4, 5, 7, 0).unwrap();
    /// assert_eq!(w.fit_capacity(0.25, 16), 17);
    /// assert_eq!(w.fit_capacity(10.0, 5000), 17, "never wider than before");
    /// ```
    pub fn fit_capacity(&mut self, margin: f64, min: u32) -> u32 {
        let used = self.brick_slots() as u32;
        let room = ((f64::from(used) * margin.max(0.0)).ceil() as u32).max(min);
        self.capacity = self.capacity.min(used.saturating_add(room));
        self.capacity
    }

    /// The grid index of cell (cx, cy, cz).
    pub fn cell_index(&self, cx: usize, cy: usize, cz: usize) -> usize {
        cx + self.cdims[0] * (cy + self.cdims[1] * cz)
    }

    /// The cell at a grid index.
    pub fn cell(&self, c: usize) -> Cell {
        Cell::decode(self.grid[c])
    }

    /// (material, damage) of a voxel; air outside the world.
    pub fn get(&self, x: i32, y: i32, z: i32) -> (u8, u8) {
        if x < 0 || y < 0 || z < 0 {
            return (0, 0);
        }
        let (x, y, z) = (x as usize, y as usize, z as usize);
        if x >= self.dims[0] || y >= self.dims[1] || z >= self.dims[2] {
            return (0, 0);
        }
        match self.cell(self.cell_index(x / B, y / B, z / B)) {
            Cell::Empty(_) => (0, 0),
            Cell::Uniform(m) => (m, 0),
            Cell::Brick(b) => {
                let o = b as usize * BRICK_BYTES + 2 * ((x % B) + B * ((y % B) + B * (z % B)));
                (self.bricks[o], self.bricks[o + 1])
            }
        }
    }

    /// Writes a whole cell from its 512 materials (index `lx + 8 * (ly + 8 * lz)`, undamaged): one material fills it
    /// as a uniform cell (or air), anything else takes a brick. For building the world: [`VoxelWorld::rebuild`]
    /// follows, not [`VoxelWorld::commit`].
    pub fn put_cell(&mut self, cx: usize, cy: usize, cz: usize, mats: &[u8; B3]) -> Result<(), BrickmapError> {
        let c = self.cell_index(cx, cy, cz);
        let first = mats[0];
        if mats.iter().all(|&m| m == first) {
            if let Cell::Brick(b) = self.cell(c) {
                self.free.push(b);
            }
            self.grid[c] = if first == 0 { Cell::Empty(1) } else { Cell::Uniform(first) }.encode();
            return Ok(());
        }
        let b = match self.cell(c) {
            Cell::Brick(b) => b,
            _ => self.alloc(0)?,
        };
        let o = b as usize * BRICK_BYTES;
        for (i, &m) in mats.iter().enumerate() {
            self.bricks[o + 2 * i] = m;
            self.bricks[o + 2 * i + 1] = 0;
        }
        self.grid[c] = Cell::Brick(b).encode();
        Ok(())
    }

    /// A brick filled with (m, 0): a slot given back, or a new one while the store has room.
    fn alloc(&mut self, m: u8) -> Result<u32, BrickmapError> {
        let b = match self.free.pop() {
            Some(b) => b,
            None => {
                let n = self.brick_slots() as u32;
                if n >= self.capacity {
                    self.lost += 1;
                    return Err(BrickmapError::Full(self.capacity));
                }
                self.bricks.resize(self.bricks.len() + BRICK_BYTES, 0);
                n
            }
        };
        let o = b as usize * BRICK_BYTES;
        for v in self.bricks[o..o + BRICK_BYTES].chunks_exact_mut(2) {
            v[0] = m;
            v[1] = 0;
        }
        Ok(b)
    }

    /// Sets one voxel to material `m` with damage `dmg` (air carries no damage). The cell becomes a brick if it was
    /// not one; [`VoxelWorld::commit`] then compacts it and brings the heights, skip distances and GPU list up to
    /// date. Outside the world nothing happens. Fails only when a brick is needed and the store is full.
    ///
    /// ```
    /// use rustline::world::brickmap::VoxelWorld;
    /// let mut w = VoxelWorld::new([16, 16, 16], 8).unwrap();
    /// w.set(3, 4, 5, 2, 100).unwrap();
    /// assert_eq!(w.get(3, 4, 5), (2, 100));
    /// w.set(3, 4, 5, 0, 0).unwrap();
    /// w.commit(1);
    /// assert_eq!(w.bricks_in_use(), 0, "the brick of an all-air cell goes back");
    /// ```
    pub fn set(&mut self, x: i32, y: i32, z: i32, m: u8, dmg: u8) -> Result<(), BrickmapError> {
        if !self.in_bounds(x, y, z) {
            return Ok(());
        }
        let (x, y, z) = (x as usize, y as usize, z as usize);
        let c = self.cell_index(x / B, y / B, z / B);
        let dmg = if m == 0 { 0 } else { dmg };
        let cell = self.cell(c);
        let li = 2 * ((x % B) + B * ((y % B) + B * (z % B)));
        if self.track {
            let old = match cell {
                Cell::Empty(_) => (0, 0),
                Cell::Uniform(u) => (u, 0),
                Cell::Brick(b) => (self.bricks[b as usize * BRICK_BYTES + li], self.bricks[b as usize * BRICK_BYTES + li + 1]),
            };
            if let Some(k) = self.edit_kind(old, (m, dmg)) {
                self.edits.push(Edit::new(x + self.dims[0] * z, k));
            }
        }
        let b = match cell {
            Cell::Empty(_) if m == 0 => return Ok(()),
            Cell::Uniform(u) if u == m && dmg == 0 => return Ok(()),
            Cell::Brick(b) => b,
            Cell::Empty(_) => self.alloc(0)?,
            Cell::Uniform(u) => self.alloc(u)?,
        };
        if self.dirty_flag[c] == DIRTY_NONE {
            self.dirty_flag[c] = if cell.is_empty() { DIRTY_WAS_AIR } else { DIRTY_WAS_SOLID };
            self.dirty.push(c as u32);
        }
        self.grid[c] = Cell::Brick(b).encode();
        let o = b as usize * BRICK_BYTES + li;
        self.bricks[o] = m;
        self.bricks[o + 1] = dmg;
        Ok(())
    }

    /// A brick whose voxels are all one material and undamaged goes back to Empty or Uniform; returns the new cell.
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

    /// Applies the edits since the last commit: compacts the touched cells, updates the heights under them and the
    /// skip distances round them, and lists every cell whose stored value changed for the GPU. Returns the cells
    /// touched.
    ///
    /// Skip distances (the spike's S4.5): a cell that became solid lowers the distance of the air cells near it at
    /// once (exact and cheap). A cell that became air takes distance 1, always safe, and the box round it is queued
    /// for the exact recompute; `skip_boxes` queued boxes are recomputed per commit (meanwhile the rays only step
    /// shorter there).
    pub fn commit(&mut self, skip_boxes: usize) -> usize {
        let list = std::mem::take(&mut self.dirty);
        let r = i32::from(SKIP_MAX);
        let (mut lo, mut hi) = ([i32::MAX; 3], [i32::MIN; 3]);
        let mut emptied = 0;
        for &c in &list {
            let c = c as usize;
            let was_air = self.dirty_flag[c] == DIRTY_WAS_AIR;
            self.dirty_flag[c] = DIRTY_NONE;
            let p = self.cell_coords(c);
            if self.compact(c).is_empty() {
                self.grid[c] = Cell::Empty(1).encode();
                emptied += 1;
                for k in 0..3 {
                    lo[k] = lo[k].min(p[k]);
                    hi[k] = hi[k].max(p[k]);
                }
            } else if was_air {
                self.lower_skip_around(p);
            }
            self.changed.push(c as u32);
        }
        // The heights of every voxel column under a touched cell, each cell column once.
        let mut cols: Vec<(usize, usize)> = list
            .iter()
            .map(|&c| {
                let p = self.cell_coords(c as usize);
                (p[0] as usize, p[2] as usize)
            })
            .collect();
        cols.sort_unstable();
        cols.dedup();
        for (cx, cz) in cols {
            self.col_gen[cx + self.cdims[0] * cz] = self.col_gen[cx + self.cdims[0] * cz].wrapping_add(1);
            for z in cz * B..(cz + 1) * B {
                for x in cx * B..(cx + 1) * B {
                    self.heights[x + self.dims[0] * z] = self.column_top(x, z);
                }
            }
        }
        // One box round the emptied cells when they sit together (one blast), else one box each.
        if emptied > 0 {
            if (0..3).all(|k| hi[k] - lo[k] <= 2 * r) {
                self.skip_queue.push_back((lo, hi));
            } else {
                for &c in &list {
                    if self.cell(c as usize).is_empty() {
                        let p = self.cell_coords(c as usize);
                        self.skip_queue.push_back((p, p));
                    }
                }
            }
        }
        for _ in 0..skip_boxes {
            let Some((a, b)) = self.skip_queue.pop_front() else { break };
            self.rebuild_skip_box(a, b);
        }
        list.len()
    }

    /// Whether edits wait for [`Self::commit`].
    pub fn has_dirty(&self) -> bool {
        !self.dirty.is_empty()
    }

    /// Boxes of skip distances still waiting for their exact recompute.
    pub fn skip_pending(&self) -> usize {
        self.skip_queue.len()
    }

    /// Recomputes every queued box now.
    pub fn flush_skip(&mut self) {
        while let Some((a, b)) = self.skip_queue.pop_front() {
            self.rebuild_skip_box(a, b);
        }
    }

    /// The cells whose stored value changed since the last call, for the GPU; the list starts empty again.
    pub fn take_changed(&mut self) -> Vec<u32> {
        std::mem::take(&mut self.changed)
    }

    /// (cx, cy, cz) of a grid index.
    fn cell_coords(&self, c: usize) -> [i32; 3] {
        let n = self.cdims;
        [(c % n[0]) as i32, ((c / n[0]) % n[1]) as i32, (c / (n[0] * n[1])) as i32]
    }

    /// Cell `p` became solid: every air cell within SKIP_MAX takes min(its distance, its distance from p).
    fn lower_skip_around(&mut self, p: [i32; 3]) {
        let r = i32::from(SKIP_MAX);
        let n = self.cdims.map(|v| v as i32);
        for z in (p[2] - r).max(0)..=(p[2] + r).min(n[2] - 1) {
            for y in (p[1] - r).max(0)..=(p[1] + r).min(n[1] - 1) {
                for x in (p[0] - r).max(0)..=(p[0] + r).min(n[0] - 1) {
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

    /// Heights and skip distances from scratch, after the world is written with [`VoxelWorld::put_cell`]. The GPU
    /// takes the whole world after this, so nothing is listed as changed.
    pub fn rebuild(&mut self) {
        self.rebuild_heights();
        self.rebuild_skip_all();
        for c in std::mem::take(&mut self.dirty) {
            self.dirty_flag[c as usize] = DIRTY_NONE;
        }
        self.skip_queue.clear();
        self.changed.clear();
    }

    /// The heights of every column from scratch ([`Self::heights`]), rows of columns shared out among the cores (each
    /// row read alone: the same result on any machine). The skip distances are left as they are.
    pub fn rebuild_heights(&mut self) {
        let nx = self.dims[0];
        let mut heights = std::mem::take(&mut self.heights);
        let threads = std::thread::available_parallelism().map_or(1, std::num::NonZero::get);
        let rows = self.dims[2].div_ceil(threads).max(1);
        let me = &*self;
        std::thread::scope(|sc| {
            for (k, chunk) in heights.chunks_mut(nx * rows).enumerate() {
                sc.spawn(move || {
                    for (i, h) in chunk.iter_mut().enumerate() {
                        let (x, z) = (i % nx, k * rows + i / nx);
                        *h = me.column_top(x, z);
                    }
                });
            }
        });
        self.heights = heights;
    }

    /// The skip distance of every air cell from scratch: what [`Self::rebuild_skip_box`] gives over the whole grid,
    /// worked out as the chessboard distance is, one axis at a time (x, then y, then z: each value the least over the
    /// line of max(offset, value)), the slabs of each pass shared out among the cores.
    fn rebuild_skip_all(&mut self) {
        let [nx, ny, nz] = self.cdims;
        let r = SKIP_MAX as usize;
        let threads = std::thread::available_parallelism().map_or(1, std::num::NonZero::get);
        let plane = nx * ny;
        let mut d: Vec<u8> = self.grid.iter().map(|&v| if Cell::decode(v).is_empty() { SKIP_MAX } else { 0 }).collect();
        let mut t = vec![SKIP_MAX; d.len()];
        // one line: out[i] = min over |k| <= r of max(|k|, inp[i + k]) (outside the world: air, which changes nothing)
        let line = |inp: &dyn Fn(usize) -> u8, n: usize, out: &mut dyn FnMut(usize, u8)| {
            for i in 0..n {
                let mut v = inp(i);
                for k in 1..=r.min(n) {
                    if v as usize <= k {
                        break;
                    }
                    if i >= k {
                        v = v.min(inp(i - k).max(k as u8));
                    }
                    if i + k < n {
                        v = v.min(inp(i + k).max(k as u8));
                    }
                }
                out(i, v);
            }
        };
        let zs = nz.div_ceil(threads).max(1);
        // x and y: within each z plane
        for axis in [0, 1] {
            std::thread::scope(|sc| {
                for (src, dst) in d.chunks(plane * zs).zip(t.chunks_mut(plane * zs)) {
                    sc.spawn(move || {
                        for (sp, dp) in src.chunks(plane).zip(dst.chunks_mut(plane)) {
                            if axis == 0 {
                                for y in 0..ny {
                                    let o = nx * y;
                                    line(&|i| sp[o + i], nx, &mut |i, v| dp[o + i] = v);
                                }
                            } else {
                                for x in 0..nx {
                                    line(&|i| sp[x + nx * i], ny, &mut |i, v| dp[x + nx * i] = v);
                                }
                            }
                        }
                    });
                }
            });
            std::mem::swap(&mut d, &mut t);
        }
        // z: each output plane from the planes within r of it
        std::thread::scope(|sc| {
            let src = &d;
            for (k, dst) in t.chunks_mut(plane * zs).enumerate() {
                sc.spawn(move || {
                    for (pi, dp) in dst.chunks_mut(plane).enumerate() {
                        let z = k * zs + pi;
                        dp.copy_from_slice(&src[plane * z..plane * (z + 1)]);
                        for o in 1..=r {
                            let o8 = o as u8;
                            for zz in [z.checked_sub(o), (z + o < nz).then_some(z + o)].into_iter().flatten() {
                                let sp = &src[plane * zz..plane * (zz + 1)];
                                for (v, &s) in dp.iter_mut().zip(sp) {
                                    *v = (*v).min(s.max(o8));
                                }
                            }
                        }
                    }
                });
            }
        });
        for (c, &v) in t.iter().enumerate() {
            if Cell::decode(self.grid[c]).is_empty() {
                self.grid[c] = Cell::Empty(v.clamp(1, SKIP_MAX)).encode();
            }
        }
    }

    /// After a whole world is written ([`Self::set`] and [`Self::fill_box`] at generation): the touched cells
    /// compacted (a brick of one material becomes a uniform cell), the edits forgotten. Nothing else: the heights and
    /// the skip distances come from [`Self::rebuild`], which must follow.
    pub fn settle(&mut self) {
        for c in std::mem::take(&mut self.dirty) {
            let c = c as usize;
            self.dirty_flag[c] = DIRTY_NONE;
            if self.compact(c).is_empty() {
                self.grid[c] = Cell::Empty(1).encode();
            }
        }
        self.changed.clear();
    }

    /// For each column of cells (`x + cdims[0] * z`, cells of [`B`] voxels): how many commits changed it. A reader
    /// that caches what stands on the map (the infantry's grid) redoes only the columns whose count moved.
    pub fn col_gen(&self) -> &[u32] {
        &self.col_gen
    }

    /// The top solid voxel + 1 of every column (0: none), index `x + X * z`. Valid after [`VoxelWorld::rebuild`] and
    /// after each [`VoxelWorld::commit`].
    pub fn heights(&self) -> &[u16] {
        &self.heights
    }

    /// The top voxel + 1 of column (x, z), read from the cells down.
    fn column_top(&self, x: usize, z: usize) -> u16 {
        for cy in (0..self.cdims[1]).rev() {
            match self.cell(self.cell_index(x / B, cy, z / B)) {
                Cell::Empty(_) => {}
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

    /// The skip distance of the air cells in the inclusive cell box [lo, hi]: the exact Chebyshev distance to the
    /// nearest cell that is not air, capped at [`SKIP_MAX`], by a two-pass chamfer over the 26 neighbours on the box
    /// grown by SKIP_MAX (so every value written back is exact). Outside the world counts as air. A distance that
    /// drops is listed for the GPU; one that rises is not (the GPU's lower value is still safe).
    fn rebuild_skip_box(&mut self, lo: [i32; 3], hi: [i32; 3]) {
        let r = i32::from(SKIP_MAX);
        let cd = self.cdims.map(|v| v as i32);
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
        for fwd in [true, false] {
            for zi in 0..n[2] {
                let z = if fwd { zi } else { n[2] - 1 - zi };
                for yi in 0..n[1] {
                    let y = if fwd { yi } else { n[1] - 1 - yi };
                    for xi in 0..n[0] {
                        let x = if fwd { xi } else { n[0] - 1 - xi };
                        let i = idx(x, y, z);
                        if d[i] == 0 {
                            continue;
                        }
                        let mut v = d[i];
                        // Forward: the 13 neighbours already visited in (z, y, x) order; backward: the other 13.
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
                                    v = v.min(d[idx(nx as usize, ny as usize, nz as usize)].saturating_add(1));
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
                    let Cell::Empty(old) = self.cell(c) else { continue };
                    let v = d[idx((cx - glo[0]) as usize, (cy - glo[1]) as usize, (cz - glo[2]) as usize)].clamp(1, SKIP_MAX);
                    if v < old {
                        self.changed.push(c as u32);
                    }
                    self.grid[c] = Cell::Empty(v).encode();
                }
            }
        }
    }

    /// Counts of cells and bytes.
    pub fn stats(&self) -> BrickmapStats {
        let mut s = BrickmapStats { cells: self.grid.len(), ..Default::default() };
        for &v in &self.grid {
            match Cell::decode(v) {
                Cell::Empty(_) => s.empty += 1,
                Cell::Uniform(_) => s.uniform += 1,
                Cell::Brick(_) => s.bricks += 1,
            }
        }
        s.bytes = self.grid.len() * 4 + self.bricks.len() + self.heights.len() * 2;
        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cell_of(m: u8) -> [u8; B3] {
        [m; B3]
    }

    #[test]
    fn a_cell_of_one_material_takes_no_brick() {
        let mut w = VoxelWorld::new([16, 16, 16], 4).unwrap();
        w.put_cell(1, 0, 1, &cell_of(5)).unwrap();
        assert_eq!(w.cell(w.cell_index(1, 0, 1)), Cell::Uniform(5));
        assert_eq!(w.bricks_in_use(), 0);
        assert_eq!(w.get(12, 3, 9), (5, 0));
    }

    #[test]
    fn a_mixed_cell_keeps_every_voxel() {
        let mut w = VoxelWorld::new([16, 16, 16], 4).unwrap();
        let mut m = cell_of(0);
        m[3 + B * (4 + B * 5)] = 9;
        w.put_cell(0, 1, 0, &m).unwrap();
        assert_eq!(w.get(3, 12, 5), (9, 0));
        assert_eq!(w.get(4, 12, 5), (0, 0));
        assert_eq!(w.bricks_in_use(), 1);
    }

    #[test]
    fn rewriting_a_brick_cell_reuses_its_brick() {
        let mut w = VoxelWorld::new([8, 8, 8], 1).unwrap();
        let mut m = cell_of(0);
        m[0] = 1;
        w.put_cell(0, 0, 0, &m).unwrap();
        m[1] = 2;
        w.put_cell(0, 0, 0, &m).unwrap();
        assert_eq!(w.bricks_in_use(), 1);
    }

    #[test]
    fn a_full_store_is_an_error_not_a_crash() {
        let mut w = VoxelWorld::new([16, 8, 8], 1).unwrap();
        let mut m = cell_of(0);
        m[0] = 1;
        w.put_cell(0, 0, 0, &m).unwrap();
        assert_eq!(w.put_cell(1, 0, 0, &m), Err(BrickmapError::Full(1)));
    }

    #[test]
    fn skip_distances_are_the_chebyshev_distance_to_the_nearest_solid_cell() {
        let mut w = VoxelWorld::new([B * 12, B, B], 1).unwrap();
        w.put_cell(0, 0, 0, &cell_of(1)).unwrap();
        w.rebuild();
        for cx in 1..12 {
            let want = (cx as u8).min(SKIP_MAX);
            assert_eq!(w.cell(w.cell_index(cx, 0, 0)), Cell::Empty(want), "cell {cx}");
        }
    }

    #[test]
    fn heights_are_the_top_solid_voxel_plus_one() {
        let mut w = VoxelWorld::new([8, 16, 8], 2).unwrap();
        w.put_cell(0, 0, 0, &cell_of(1)).unwrap();
        let mut m = cell_of(0);
        m[2 + B * (3 + B * 4)] = 1;
        w.put_cell(0, 1, 0, &m).unwrap();
        w.rebuild();
        assert_eq!(w.heights()[2 + 8 * 4], 8 + 3 + 1);
        assert_eq!(w.heights()[0], 8);
    }

    /// A world 4 x 2 x 4 cells whose bottom layer of cells is all dirt (3).
    fn ground() -> VoxelWorld {
        let mut w = VoxelWorld::new([4 * B, 2 * B, 4 * B], 64).unwrap();
        for cz in 0..4 {
            for cx in 0..4 {
                w.put_cell(cx, 0, cz, &cell_of(3)).unwrap();
            }
        }
        w.rebuild();
        w
    }

    #[test]
    fn digging_a_uniform_cell_splits_it_into_a_brick_and_lowers_the_height() {
        let mut w = ground();
        w.set(10, 7, 10, 0, 0).unwrap();
        w.set(10, 6, 10, 3, 200).unwrap();
        assert_eq!(w.commit(1), 1);
        assert!(matches!(w.cell(w.cell_index(1, 0, 1)), Cell::Brick(_)));
        assert_eq!(w.get(10, 6, 10), (3, 200), "the damage is kept");
        assert_eq!(w.heights()[10 + 4 * B * 10], 7);
        assert_eq!(w.heights()[11 + 4 * B * 10], 8, "the next column is untouched");
        assert!(w.take_changed().contains(&(w.cell_index(1, 0, 1) as u32)));
        assert!(w.take_changed().is_empty(), "taken once");
    }

    #[test]
    fn a_cell_dug_out_becomes_air_and_its_brick_is_reused() {
        let mut w = ground();
        for z in 0..B as i32 {
            for y in 0..B as i32 {
                for x in 0..B as i32 {
                    w.set(x, y, z, 0, 0).unwrap();
                }
            }
        }
        w.commit(1);
        assert!(w.cell(0).is_empty());
        assert_eq!(w.bricks_in_use(), 0);
        assert_eq!(w.heights()[0], 0);
        w.set(B as i32, 0, 0, 0, 0).unwrap();
        w.commit(1);
        assert_eq!(w.brick_slots(), 1, "the freed slot was used again");
    }

    #[test]
    fn the_whole_worlds_skip_distances_are_the_box_chamfers() {
        // solid cells scattered by a hash over a world 20 × 6 × 17 cells, its edges included
        let mut w = VoxelWorld::new([20 * B, 6 * B, 17 * B], 1 << 12).unwrap();
        let cd = w.cdims();
        for c in 0..cd[0] * cd[1] * cd[2] {
            if (c as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15) >> 58 == 0 {
                let p = w.cell_coords(c);
                w.put_cell(p[0] as usize, p[1] as usize, p[2] as usize, &cell_of(3)).unwrap();
            }
        }
        let mut a = w.clone();
        a.rebuild_skip_all();
        let last = w.cdims.map(|v| v as i32 - 1);
        w.rebuild_skip_box([0, 0, 0], last);
        assert_eq!(a.grid, w.grid);
        assert!(w.grid.iter().any(|&v| matches!(Cell::decode(v), Cell::Empty(s) if s > 3)), "some distances past 3");
    }

    #[test]
    fn skip_distances_are_exact_once_the_queue_drains() {
        let mut w = ground();
        for x in 0..(4 * B) as i32 {
            for z in 0..B as i32 {
                for y in 0..B as i32 {
                    w.set(x, y, z, 0, 0).unwrap();
                }
            }
        }
        w.set(5, 12, 20, 4, 0).unwrap();
        w.commit(0);
        assert!(w.skip_pending() > 0);
        w.flush_skip();
        let mut fresh = w.clone();
        fresh.rebuild();
        assert_eq!(w.grid(), fresh.grid());
    }

    #[test]
    fn writes_outside_the_world_are_ignored() {
        let mut w = ground();
        w.set(-1, 0, 0, 0, 0).unwrap();
        w.set(0, 99, 0, 3, 0).unwrap();
        assert_eq!(w.commit(1), 0);
    }

    #[test]
    fn a_full_store_refuses_the_edit() {
        let mut w = VoxelWorld::new([16, 8, 8], 1).unwrap();
        w.put_cell(0, 0, 0, &cell_of(3)).unwrap();
        w.put_cell(1, 0, 0, &cell_of(3)).unwrap();
        w.rebuild();
        w.set(0, 0, 0, 0, 0).unwrap();
        assert_eq!(w.set(8, 0, 0, 0, 0), Err(BrickmapError::Full(1)));
        assert_eq!(w.get(8, 0, 0), (3, 0));
    }

    #[test]
    fn stats_count_every_kind() {
        let mut w = VoxelWorld::new([16, 8, 8], 2).unwrap();
        w.put_cell(0, 0, 0, &cell_of(1)).unwrap();
        let s = w.stats();
        assert_eq!((s.cells, s.uniform, s.empty, s.bricks), (2, 1, 1, 0));
    }

    #[test]
    fn tracking_logs_what_each_change_did_to_its_column() {
        let mut w = ground();
        let mut kinds = [VoxelKind::Natural; 256];
        let (water, conc) = (7usize, 17usize);
        kinds[water] = VoxelKind::Empty;
        kinds[conc] = VoxelKind::Built;
        w.set_kinds(kinds);
        w.set(1, 1, 1, conc as u8, 0).unwrap();
        assert!(w.edits().is_empty(), "nothing is logged while tracking is off");
        w.set_tracking(true);
        w.set(1, 1, 1, conc as u8, 90).unwrap();
        w.set(2, 1, 2, 0, 0).unwrap();
        w.set(3, 10, 3, conc as u8, 0).unwrap();
        w.set(4, 10, 4, 3, 0).unwrap();
        w.set(5, 1, 5, water as u8, 0).unwrap();
        let mut log = Vec::new();
        w.take_edits(&mut log);
        let got: Vec<(usize, EditKind)> = log.iter().map(|e| (e.column(), e.kind())).collect();
        let nx = w.dims()[0];
        assert_eq!(
            got,
            vec![
                (1 + nx, EditKind::Damaged),
                (2 + 2 * nx, EditKind::Removed),
                (3 + 3 * nx, EditKind::Added),
                (5 + 5 * nx, EditKind::Removed),
            ],
            "natural ground appearing is not an addition; water counts as air"
        );
        assert!(w.edits().is_empty(), "the log starts again");
    }
}
