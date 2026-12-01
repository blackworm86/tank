//! The voxel world as a two-level brickmap (the voxel spike's DESIGN.md section 2, ADR-0001 Decision 4): a coarse
//! grid of 8³-voxel cells, each one empty (with a skip distance the renderer leaps by), uniform (one material, whole) or
//! a brick of 512 voxels holding (material, damage).
//!
//! Coordinates are voxels: x east, y up, z south. The grid and each brick are laid out `x + X * (y + Y * z)`, the
//! order of a 3D texture, so both go to the GPU as they are. Edits after generation (and their GPU uploads) come with
//! destruction in P3; P1 builds the world once and reads it.

use std::fmt;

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
    capacity: u32,
    heights: Vec<u16>,
}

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
        Ok(Self {
            dims,
            cdims,
            grid: vec![Cell::Empty(SKIP_MAX).encode(); cdims[0] * cdims[1] * cdims[2]],
            bricks: Vec::new(),
            capacity: capacity.min(LOW),
            heights: vec![0; dims[0] * dims[2]],
        })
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

    /// Bricks held.
    pub fn bricks_in_use(&self) -> usize {
        self.bricks.len() / BRICK_BYTES
    }

    /// The most bricks the store may hold.
    pub fn capacity(&self) -> u32 {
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
    /// as a uniform cell (or air), anything else takes a brick.
    pub fn put_cell(&mut self, cx: usize, cy: usize, cz: usize, mats: &[u8; B3]) -> Result<(), BrickmapError> {
        let c = self.cell_index(cx, cy, cz);
        let first = mats[0];
        if mats.iter().all(|&m| m == first) {
            self.grid[c] = if first == 0 { Cell::Empty(1) } else { Cell::Uniform(first) }.encode();
            return Ok(());
        }
        let b = match self.cell(c) {
            Cell::Brick(b) => b,
            _ => {
                let n = self.bricks_in_use() as u32;
                if n >= self.capacity {
                    return Err(BrickmapError::Full(self.capacity));
                }
                self.bricks.resize(self.bricks.len() + BRICK_BYTES, 0);
                n
            }
        };
        let o = b as usize * BRICK_BYTES;
        for (i, &m) in mats.iter().enumerate() {
            self.bricks[o + 2 * i] = m;
            self.bricks[o + 2 * i + 1] = 0;
        }
        self.grid[c] = Cell::Brick(b).encode();
        Ok(())
    }

    /// Heights and skip distances from scratch, after the world is written.
    pub fn rebuild(&mut self) {
        for z in 0..self.dims[2] {
            for x in 0..self.dims[0] {
                self.heights[x + self.dims[0] * z] = self.column_top(x, z);
            }
        }
        self.rebuild_skip();
    }

    /// The top solid voxel + 1 of every column (0: none), index `x + X * z`. Valid after [`VoxelWorld::rebuild`].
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

    /// The skip distance of every empty cell: the exact Chebyshev distance to the nearest cell that is not air,
    /// capped at [`SKIP_MAX`], by a two-pass chamfer over the 26 neighbours. Outside the world counts as air.
    fn rebuild_skip(&mut self) {
        let n = self.cdims;
        let idx = |x: usize, y: usize, z: usize| x + n[0] * (y + n[1] * z);
        let mut d: Vec<u8> = self.grid.iter().map(|&v| if Cell::decode(v).is_empty() { SKIP_MAX } else { 0 }).collect();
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
        for (g, &dist) in self.grid.iter_mut().zip(&d) {
            if Cell::decode(*g).is_empty() {
                *g = Cell::Empty(dist.clamp(1, SKIP_MAX)).encode();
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

    #[test]
    fn stats_count_every_kind() {
        let mut w = VoxelWorld::new([16, 8, 8], 2).unwrap();
        w.put_cell(0, 0, 0, &cell_of(1)).unwrap();
        let s = w.stats();
        assert_eq!((s.cells, s.uniform, s.empty, s.bricks), (2, 1, 1, 0));
    }
}
