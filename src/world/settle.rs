//! What happens to a piece after it falls (P3; the voxel spike's S4.6-S4.8, S4-SOLVER.md sections 8 and 9): the break
//! near an impact, the rubble heap, and the set-down of a piece back into the world in slices. Plain functions over
//! volumes and the world, so the tests run them without Bevy or Rapier; the destruction systems drive them under the
//! step's one cap of edits.
//!
//! A volume is (material, damage) a voxel, x fastest, then y, then z.
//!
//! **The break** (section 8): blocks of side `L = collapse_chunk × √(7 / v)` voxels (twice for a material that bends)
//! on a grid with a random origin; only the blocks whose grid cell has its centre within `break_r_s × v` (at least
//! `break_r_min_m`) of the impact come off, at most `break_blocks`, nearest first. Along their cracks (a voxel with a
//! solid neighbour in another block or in the rest) `collapse_frac` of the voxels turn to rubble, and so does a block
//! under `collapse_block` voxels. The rest stays one piece.
//!
//! **The set-down** (section 9): every world voxel in the box the oriented piece covers samples the piece's volume
//! through the inverse transform, at the centre of the voxel's lower face (a hair above it): a tilted piece resting on
//! an edge still reaches the voxel it rests on. A solid sample is written where the world has air or water, and is
//! crushed where it is solid; the crushed voxels are poured as rubble. Before writing, the box is scanned for the lowest
//! voxel of each column, and the whole piece is written as many voxels lower as every column hangs over air (up to
//! [`DROP_MAX`]): a piece asleep on its box colliders, or on another piece, never hangs once written.
//!
//! **The heap** (section 9, the JS landPiece): each rubble voxel drops on the column it is poured on and slides to the
//! lowest of the four beside it while that is more than one voxel lower.

use std::collections::HashMap;

use bevy::math::{IVec3, Quat, Vec3};

use super::{brickmap::VoxelWorld, collapse::Zones, collapse::splitmix};

/// A block of a volume: its box in the parent's volume (voxels), its own volume, its solid voxels, their weight and
/// the most common material.
#[derive(Clone, Debug, PartialEq)]
pub struct Block {
    /// Its corner in the parent's volume and its size, voxels.
    pub lo: IVec3,
    /// See `lo`.
    pub size: IVec3,
    /// Its volume.
    pub bytes: Vec<u8>,
    /// Solid voxels.
    pub count: u32,
    /// Their weight.
    pub weight: f32,
    /// The most common material.
    pub mat: u8,
}

/// The rules of one break.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BreakCfg {
    /// Block side, voxels.
    pub side: i32,
    /// Blocks whose cell centre is within this of the point come off, voxels.
    pub radius: f32,
    /// Blocks at most.
    pub max_blocks: usize,
    /// Share of the crack voxels that turn to rubble.
    pub frac: f32,
    /// A block under this many voxels turns to rubble.
    pub min_block: u32,
    /// Seed of the grid's origin and of the cracks.
    pub seed: u64,
}

/// What a break gives: the blocks that came off (nearest first), what is left of the piece, and the materials of the
/// voxels turned to rubble.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Broken {
    /// The blocks.
    pub blocks: Vec<Block>,
    /// What is left whole.
    pub rest: Option<Block>,
    /// Materials of the rubble.
    pub rubble: Vec<u8>,
}

/// The block side of section 8 for an impact at `v` m/s: `chunk × √(7 / v)`, within [lo, hi].
///
/// ```
/// use rustline::world::settle::block_side;
/// assert_eq!(block_side(10.0, 7.0, 2, 16), 10);
/// assert_eq!(block_side(10.0, 28.0, 2, 16), 5);
/// assert_eq!(block_side(10.0, 1000.0, 2, 16), 2);
/// ```
pub fn block_side(chunk: f32, v: f32, lo: i32, hi: i32) -> i32 {
    ((chunk * (7.0 / v.max(0.1)).sqrt()).round() as i32).clamp(lo, hi)
}

/// A hash of voxel i and the seed in [0, 1).
fn hash01(i: u32, seed: u64) -> f32 {
    let mut s = seed ^ u64::from(i).wrapping_mul(0xD6E8_FEB8_6659_FD93);
    (splitmix(&mut s) >> 40) as f32 / (1u64 << 24) as f32
}

const AIR: u32 = u32::MAX;
const REST: u32 = u32::MAX - 1;

/// Breaks a volume of `size` hit at `at` (volume voxels, may be outside it) as section 8 says. `solid` tells which
/// materials are solid. Every solid voxel ends in exactly one block, the rest or the rubble.
pub fn break_at(vol: &[u8], size: IVec3, at: Vec3, c: &BreakCfg, weights: &[f32], solid: &[bool; 256]) -> Broken {
    let len = (size.x * size.y * size.z) as usize;
    let l = c.side.max(1);
    let mut s = c.seed;
    let mut draw = || (splitmix(&mut s) % l as u64) as i32;
    let off = IVec3::new(draw(), draw(), draw());
    let mut tag = vec![AIR; len];
    // The cells near the point, with the distance of their centre and their voxels.
    let mut near: HashMap<IVec3, (f32, Vec<u32>)> = HashMap::new();
    for z in 0..size.z {
        for y in 0..size.y {
            for x in 0..size.x {
                let i = (x + size.x * (y + size.y * z)) as u32;
                if !solid[vol[2 * i as usize] as usize] {
                    continue;
                }
                let g = (IVec3::new(x, y, z) + off).div_euclid(IVec3::splat(l));
                let centre = (g * l - off).as_vec3() + Vec3::splat(l as f32 * 0.5);
                let d = centre.distance(at);
                if d <= c.radius {
                    near.entry(g).or_insert_with(|| (d, Vec::new())).1.push(i);
                } else {
                    tag[i as usize] = REST;
                }
            }
        }
    }
    let mut list: Vec<(IVec3, f32, Vec<u32>)> = near.into_iter().map(|(g, (d, v))| (g, d, v)).collect();
    list.sort_by(|a, b| a.1.total_cmp(&b.1).then(a.0.to_array().cmp(&b.0.to_array())));
    for (k, (_, _, v)) in list.iter().enumerate() {
        let t = if k < c.max_blocks { k as u32 } else { REST };
        for &i in v {
            tag[i as usize] = t;
        }
    }
    list.truncate(c.max_blocks);
    // The cracks: a voxel of a block with a solid neighbour in another block or in the rest.
    let mut out = Broken::default();
    let mut crack = Vec::new();
    for (_, _, v) in &list {
        for &i in v {
            let p = IVec3::new((i as i32) % size.x, (i as i32 / size.x) % size.y, i as i32 / (size.x * size.y));
            let t = tag[i as usize];
            let on = [IVec3::X, IVec3::NEG_X, IVec3::Y, IVec3::NEG_Y, IVec3::Z, IVec3::NEG_Z].into_iter().any(|d| {
                let n = p + d;
                if n.cmplt(IVec3::ZERO).any() || n.cmpge(size).any() {
                    return false;
                }
                let j = (n.x + size.x * (n.y + size.y * n.z)) as usize;
                tag[j] != AIR && tag[j] != t
            });
            if on && hash01(i, c.seed) < c.frac {
                crack.push(i);
            }
        }
    }
    for i in crack {
        out.rubble.push(vol[2 * i as usize]);
        tag[i as usize] = AIR;
    }
    for (k, (_, _, v)) in list.iter().enumerate() {
        let kept: Vec<u32> = v.iter().copied().filter(|&i| tag[i as usize] == k as u32).collect();
        if (kept.len() as u32) < c.min_block.max(1) {
            out.rubble.extend(kept.iter().map(|&i| vol[2 * i as usize]));
            continue;
        }
        out.blocks.push(make_block(vol, size, &kept, weights));
    }
    let rest: Vec<u32> = (0..len as u32).filter(|&i| tag[i as usize] == REST).collect();
    if !rest.is_empty() {
        out.rest = Some(make_block(vol, size, &rest, weights));
    }
    out
}

/// The block of the given voxels (indices into a volume of `size`): its box, volume, count, weight, main material.
pub fn make_block(vol: &[u8], size: IVec3, idx: &[u32], weights: &[f32]) -> Block {
    let at = |i: u32| IVec3::new((i as i32) % size.x, (i as i32 / size.x) % size.y, i as i32 / (size.x * size.y));
    let (mut lo, mut hi) = (IVec3::MAX, IVec3::MIN);
    for &i in idx {
        let p = at(i);
        lo = lo.min(p);
        hi = hi.max(p + IVec3::ONE);
    }
    let bs = hi - lo;
    let mut bytes = vec![0u8; 2 * (bs.x * bs.y * bs.z) as usize];
    let (mut weight, mut seen) = (0.0, [0u32; 256]);
    for &i in idx {
        let p = at(i) - lo;
        let j = 2 * (p.x + bs.x * (p.y + bs.y * p.z)) as usize;
        let (m, d) = (vol[2 * i as usize], vol[2 * i as usize + 1]);
        bytes[j] = m;
        bytes[j + 1] = d;
        weight += weights[m as usize];
        seen[m as usize] += 1;
    }
    let mat = (0..256).max_by_key(|&m| seen[m]).unwrap_or(0) as u8;
    Block { lo, size: bs, bytes, count: idx.len() as u32, weight, mat }
}

/// What a pour or a set-down wrote: the box (world voxels, `hi` exclusive) and the voxels placed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Written {
    /// The box written.
    pub lo: IVec3,
    /// See `lo`.
    pub hi: IVec3,
    /// Voxels placed.
    pub placed: usize,
}

impl Written {
    fn none() -> Self {
        Self { lo: IVec3::MAX, hi: IVec3::MIN, placed: 0 }
    }

    fn add(&mut self, p: IVec3) {
        self.lo = self.lo.min(p);
        self.hi = self.hi.max(p + IVec3::ONE);
        self.placed += 1;
    }
}

/// Pours one voxel of each material in `mats` as a heap from column (x, z), starting the search for the columns' tops
/// at height y (S4-SOLVER.md section 9). A voxel goes only into air or water; the heap spreads at most `r` columns
/// from where it is poured; a column outside every zone gets a rubble zone (`tile` voxels a side) first.
#[allow(clippy::too_many_arguments)]
pub fn pour(world: &mut VoxelWorld, zones: &mut Zones, tile: i32, x: i32, y: i32, z: i32, mats: &[u8], r: i32) -> Written {
    let mut out = Written::none();
    if mats.is_empty() {
        return out;
    }
    let n = 2 * r + 1;
    // The top solid voxel of each column of the window, found from y + 2 down (at most 64 voxels).
    let mut top: Vec<Option<i32>> = vec![None; (n * n) as usize];
    let top_of = |world: &VoxelWorld, top: &mut Vec<Option<i32>>, dx: i32, dz: i32| -> i32 {
        let k = ((dx + r) + n * (dz + r)) as usize;
        if let Some(t) = top[k] {
            return t;
        }
        let (cx, cz) = (x + dx, z + dz);
        let mut t = (y - 64).max(-1);
        for yy in (t.max(0)..=y + 2).rev() {
            if world.is_solid(world.get(cx, yy, cz).0) {
                t = yy;
                break;
            }
        }
        top[k] = Some(t);
        t
    };
    // production/piano-correzioni-collaudo.md A4: the rubble finds its angle of repose, not a stepped pyramid. It
    // slides to the lowest of its eight neighbours (a diagonal one lower is a 35° slope), ties picked at random, and
    // onto a side neighbour as high as itself now and then (`POUR_SPREAD`): heaps of 35-40°, uneven.
    let mut seed = (x as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ (z as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F) ^ (y as u64);
    for &m in mats {
        let (mut dx, mut dz) = (0, 0);
        for _ in 0..4 * r {
            let h = top_of(world, &mut top, dx, dz);
            // the lowest neighbour it may slide to, among equals the one with the highest roll
            let mut best: Option<(i32, u64, i32, i32)> = None;
            for (ax, az) in [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)] {
                let (nx, nz) = (dx + ax, dz + az);
                if nx.abs() > r || nz.abs() > r {
                    continue;
                }
                let nh = top_of(world, &mut top, nx, nz);
                let roll = crate::world::collapse::splitmix(&mut seed);
                let level = nh == h && ax * az == 0 && (roll % 1000) as f32 / 1000.0 < POUR_SPREAD;
                if (nh < h || level) && best.is_none_or(|b| nh < b.0 || (nh == b.0 && roll > b.1)) {
                    best = Some((nh, roll, nx, nz));
                }
            }
            match best {
                Some((_, _, nx, nz)) => (dx, dz) = (nx, nz),
                None => break,
            }
        }
        let k = ((dx + r) + n * (dz + r)) as usize;
        let (cx, cz) = (x + dx, z + dz);
        let mut t = top_of(world, &mut top, dx, dz) + 1;
        // Something solid over the top found (a ceiling under y + 2 that grew): climb over it.
        while world.is_solid(world.get(cx, t, cz).0) && t < y + 66 {
            t += 1;
        }
        if !world.in_bounds(cx, t, cz) {
            continue;
        }
        if zones.at(cx, cz).is_none() {
            zones.rubble_zone(cx, cz, tile, (t - 8).max(0));
        }
        zones.lower_floor(cx, t, cz);
        if world.set(cx, t, cz, m, 0).is_err() {
            continue;
        }
        top[k] = Some(t);
        out.add(IVec3::new(cx, t, cz));
    }
    out
}

/// How often a poured voxel slides on onto a side neighbour as high as the column it is on (A4): 0 gives 45°
/// heaps, more gives lower ones.
pub const POUR_SPREAD: f32 = 0.3;

/// The most voxels a set-down is moved down onto what is under it (16 m at 25 cm).
pub const DROP_MAX: i32 = 64;

/// A piece being set down: its pose and volume, the box of world voxels it covers, how far the sampling got, and what
/// it did.
#[derive(Clone, Debug)]
pub struct SetDown {
    /// The piece's id, for the caller.
    pub piece: u64,
    /// Its pose (centre of its volume), metres.
    pub pos: Vec3,
    /// See `pos`.
    pub rot: Quat,
    /// Its volume's size, voxels, and the volume.
    pub size: IVec3,
    /// See `size`.
    pub vol: Vec<u8>,
    /// The box of world voxels it covers.
    pub lo: IVec3,
    /// See `lo`.
    pub hi: IVec3,
    /// Samples written so far.
    pub cursor: u64,
    /// Voxels written, and the materials of those crushed.
    pub written: u32,
    /// See `written`.
    pub crushed: Vec<u8>,
    /// Slices it took.
    pub slices: u32,
    /// When it started (seconds), and whether it was forced (awake too long, or the regulator).
    pub t0: f32,
    /// See `t0`.
    pub forced: bool,
    /// Once written whole: the tile copy serial then (the second hand-over rule) and the time.
    pub mark: Option<(u64, f32)>,
    /// How many voxels lower the piece is written.
    pub drop: i32,
    scan: u64,
    low: HashMap<(i32, i32), i32>,
    scanned: bool,
}

impl SetDown {
    /// A set-down of the piece `piece` at its pose, `vm` metres a voxel, started at `t0`.
    #[allow(clippy::too_many_arguments)]
    pub fn new(piece: u64, pos: Vec3, rot: Quat, size: IVec3, vol: Vec<u8>, vm: f32, t0: f32, forced: bool) -> Self {
        let half = size.as_vec3() * 0.5 * vm;
        let (mut lo, mut hi) = (Vec3::MAX, Vec3::MIN);
        for k in 0..8 {
            let s = Vec3::new(if k & 1 == 0 { -1.0 } else { 1.0 }, if k & 2 == 0 { -1.0 } else { 1.0 }, if k & 4 == 0 { -1.0 } else { 1.0 });
            let p = pos + rot * (half * s);
            lo = lo.min(p);
            hi = hi.max(p);
        }
        // A hair inside, so an upright piece on the grid covers exactly its own voxels.
        let e = Vec3::splat(1e-3);
        let (lo, hi) = (((lo + e) / vm).floor().as_ivec3(), ((hi - e) / vm).ceil().as_ivec3());
        Self {
            piece,
            pos,
            rot,
            size,
            vol,
            lo,
            hi,
            cursor: 0,
            written: 0,
            crushed: Vec::new(),
            slices: 0,
            t0,
            forced,
            mark: None,
            drop: 0,
            scan: 0,
            low: HashMap::new(),
            scanned: false,
        }
    }

    /// World voxels in its box: the samples it takes, twice (the scan, then the writing).
    pub fn samples(&self) -> u64 {
        let d = (self.hi - self.lo).max(IVec3::ZERO).as_u64vec3();
        d.x * d.y * d.z
    }

    /// Whether every voxel is written.
    pub fn written_whole(&self) -> bool {
        self.scanned && self.cursor >= self.samples()
    }

    /// The piece's voxel for world voxel `w` (sampled at the centre of its lower face), if solid.
    fn sample(&self, w: IVec3, vm: f32, solid: &[bool; 256]) -> Option<(u8, u8)> {
        let l = self.rot.inverse() * ((w.as_vec3() + Vec3::new(0.5, 0.05, 0.5)) * vm - self.pos) / vm + self.size.as_vec3() * 0.5;
        let li = l.floor().as_ivec3();
        if li.cmplt(IVec3::ZERO).any() || li.cmpge(self.size).any() {
            return None;
        }
        let j = 2 * (li.x + self.size.x * (li.y + self.size.y * li.z)) as usize;
        solid[self.vol[j] as usize].then(|| (self.vol[j], self.vol[j + 1]))
    }
}

/// Samples up to `budget` world voxels of the set-down's box from where it stopped. A column written outside every
/// zone gets a rubble zone (`tile` voxels a side) first, so the solver sees the addition. Returns the samples done and
/// what was written.
pub fn set_down_slice(world: &mut VoxelWorld, s: &mut SetDown, vm: f32, budget: u64, zones: &mut Zones, tile: i32) -> (u64, Written) {
    let solid: [bool; 256] = std::array::from_fn(|m| world.is_solid(m as u8));
    let d = (s.hi - s.lo).max(IVec3::ZERO);
    let total = s.samples();
    let (dx, dy) = (d.x as u64, d.y as u64);
    let lo = s.lo;
    let at = |k: u64| lo + IVec3::new((k % dx) as i32, ((k / dx) % dy) as i32, (k / (dx * dy)) as i32);
    let mut out = Written::none();
    if !s.scanned {
        let (start, end) = (s.scan, s.scan.saturating_add(budget).min(total));
        for k in start..end {
            let w = at(k);
            if s.sample(w, vm, &solid).is_some() {
                let e = s.low.entry((w.x, w.z)).or_insert(w.y);
                *e = (*e).min(w.y);
            }
        }
        s.scan = end;
        if end < total {
            return (end - start, out);
        }
        // The drop: the least air under the columns' lowest voxels (up to DROP_MAX). Written on the first voxels under
        // it, a set-down never hangs; where a piece under it is set down later, what overlaps is crushed and poured.
        let gap = s
            .low
            .iter()
            .map(|(&(x, z), &y)| (1..=DROP_MAX).take_while(|&g| world.in_bounds(x, y - g, z) && !solid[world.get(x, y - g, z).0 as usize]).count() as i32)
            .min()
            .unwrap_or(0);
        s.drop = if gap < DROP_MAX { gap } else { 0 };
        s.scanned = true;
        s.low = HashMap::new();
        return (end - start, out);
    }
    let end = s.cursor.saturating_add(budget).min(total);
    let start = s.cursor;
    for k in start..end {
        let w = at(k);
        let Some((m, dmg)) = s.sample(w, vm, &solid) else { continue };
        let w = w - IVec3::Y * s.drop;
        if !world.in_bounds(w.x, w.y, w.z) || solid[world.get(w.x, w.y, w.z).0 as usize] {
            s.crushed.push(m);
            continue;
        }
        if zones.at(w.x, w.z).is_none() {
            zones.rubble_zone(w.x, w.z, tile, (w.y - 8).max(0));
        }
        zones.lower_floor(w.x, w.y, w.z);
        if world.set(w.x, w.y, w.z, m, dmg).is_err() {
            s.crushed.push(m);
            continue;
        }
        s.written += 1;
        out.add(w);
    }
    s.cursor = end;
    s.slices += 1;
    (end - start, out)
}

/// The solid voxels of a volume.
pub fn count(vol: &[u8], solid: &[bool; 256]) -> u32 {
    vol.chunks_exact(2).filter(|p| solid[p[0] as usize]).count() as u32
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::brickmap::VoxelKind;

    const CONC: u8 = 17;
    const RUBB: u8 = 25;

    fn solid() -> [bool; 256] {
        std::array::from_fn(|m| m != 0)
    }

    fn weights() -> Vec<f32> {
        let mut w = vec![0.0; 256];
        w[CONC as usize] = 1.0;
        w
    }

    fn slab(size: IVec3) -> Vec<u8> {
        let mut v = vec![0u8; 2 * (size.x * size.y * size.z) as usize];
        for p in v.chunks_exact_mut(2) {
            p[0] = CONC;
        }
        v
    }

    fn cfg(side: i32, radius: f32, frac: f32) -> BreakCfg {
        BreakCfg { side, radius, max_blocks: 32, frac, min_block: 5, seed: 7 }
    }

    #[test]
    fn a_break_takes_only_the_blocks_near_the_point_and_keeps_every_voxel() {
        let size = IVec3::new(64, 8, 8);
        let b = break_at(&slab(size), size, Vec3::new(0.0, 4.0, 4.0), &cfg(4, 10.0, 0.15), &weights(), &solid());
        assert!(!b.blocks.is_empty(), "blocks come off");
        let rest = b.rest.as_ref().expect("the far end stays one piece");
        for k in &b.blocks {
            assert!(k.lo.x < 16, "block at {} is too far", k.lo);
            assert!(k.count >= 5);
        }
        assert!(rest.lo.x <= 16 && rest.lo.x + rest.size.x == 64);
        let total: u32 = b.blocks.iter().map(|k| k.count).sum::<u32>() + rest.count + b.rubble.len() as u32;
        assert_eq!(total, 64 * 8 * 8, "every voxel is in a block, the rest or the rubble");
        assert!(!b.rubble.is_empty() && b.rubble.len() < 64 * 8 * 8 / 10, "the cracks leave a little rubble");
    }

    #[test]
    fn a_piece_smaller_than_the_radius_breaks_whole() {
        let size = IVec3::new(8, 8, 8);
        let b = break_at(&slab(size), size, Vec3::splat(4.0), &cfg(4, 40.0, 0.0), &weights(), &solid());
        assert!(b.rest.is_none());
        assert!(b.blocks.len() >= 8);
        assert_eq!(b.blocks.iter().map(|k| k.count).sum::<u32>() + b.rubble.len() as u32, 512);
    }

    #[test]
    fn small_blocks_turn_to_rubble() {
        let size = IVec3::new(8, 8, 8);
        // Blocks of 2 voxels a side hold 8 voxels at most: with min_block 9, all of them are rubble.
        let mut c = cfg(2, 40.0, 0.0);
        c.min_block = 9;
        c.max_blocks = 1000;
        let b = break_at(&slab(size), size, Vec3::splat(4.0), &c, &weights(), &solid());
        assert!(b.blocks.is_empty());
        assert_eq!(b.rubble.len(), 512);
    }

    fn floor() -> VoxelWorld {
        let mut w = VoxelWorld::new([64, 32, 64], 4096).unwrap();
        let mut kinds = [VoxelKind::Natural; 256];
        kinds[CONC as usize] = VoxelKind::Built;
        kinds[RUBB as usize] = VoxelKind::Built;
        w.set_kinds(kinds);
        w.fill_box([0, 0, 0], [64, 4, 64], 1).unwrap();
        w.commit(1);
        w
    }

    #[test]
    fn a_heap_is_never_steeper_than_one_voxel() {
        let mut w = floor();
        let mut zones = Zones::new(64, 64);
        let out = pour(&mut w, &mut zones, 32, 32, 10, 32, &[RUBB; 300], 12);
        assert_eq!(out.placed, 300);
        assert!(out.lo.y >= 4 && out.hi.y > 5);
        let top = |x: i32, z: i32| (0..32).rev().find(|&y| w.get(x, y, z).0 != 0).unwrap_or(-1);
        for z in 21..44 {
            for x in 21..44 {
                for (dx, dz) in [(1, 0), (0, 1)] {
                    let (a, b) = (top(x, z), top(x + dx, z + dz));
                    assert!((a - b).abs() <= 1, "columns ({x},{z}) {a} and ({},{}) {b}", x + dx, z + dz);
                }
            }
        }
        assert!(zones.at(32, 32).is_some(), "a rubble zone holds the heap");
    }

    #[test]
    fn a_poured_heap_lies_under_45_degrees_and_round_not_a_stepped_diamond() {
        // Arrange: 600 voxels of rubble poured on a flat floor (its top at y 3)
        let mut w = floor();
        let mut zones = Zones::new(64, 64);
        // Act
        pour(&mut w, &mut zones, 32, 32, 10, 32, &[RUBB; 600], 14);
        // Assert: its height over the floor against how far it reaches, along an axis and a diagonal
        let top = |x: i32, z: i32| (0..32).rev().find(|&y| w.get(x, y, z).0 != 0).unwrap_or(-1) - 3;
        let h = top(32, 32);
        let reach = |dx: i32, dz: i32| (1..20).take_while(|&k| top(32 + dx * k, 32 + dz * k) > 0).count() as f32;
        let (axis, diag) = (reach(1, 0), reach(1, 1) * std::f32::consts::SQRT_2);
        let slope = (h as f32 / axis.max(diag)).atan().to_degrees();
        println!("heap: height {h}, reach {axis} along x, {diag:.1} along the diagonal, slope {slope:.0}°");
        assert!((25.0..42.0).contains(&slope), "slope {slope:.0}°");
        assert!(diag > axis * 0.85, "round, not a diamond: {diag:.1} on the diagonal vs {axis} on the axis");
    }

    #[test]
    fn setting_down_a_straight_piece_writes_its_voxels_in_place() {
        let mut w = floor();
        let mut zones = Zones::new(64, 64);
        let size = IVec3::new(4, 6, 2);
        let vm = 0.25;
        // The piece's box from (10, 4, 20) to (14, 10, 22) voxels, upright, resting on the ground's top (y 4).
        let pos = (IVec3::new(10, 4, 20).as_vec3() + size.as_vec3() * 0.5) * vm;
        let mut s = SetDown::new(1, pos, Quat::IDENTITY, size, slab(size), vm, 0.0, false);
        assert_eq!(s.samples(), 48);
        while !s.written_whole() {
            set_down_slice(&mut w, &mut s, vm, 7, &mut zones, 32);
        }
        assert_eq!((s.written, s.crushed.len()), (48, 0));
        for z in 20..22 {
            for y in 4..10 {
                for x in 10..14 {
                    assert_eq!(w.get(x, y, z).0, CONC);
                }
            }
        }
        assert!(zones.at(10, 20).is_some(), "a rubble zone holds the columns written");
    }

    #[test]
    fn a_piece_set_down_into_the_ground_is_crushed_there() {
        let mut w = floor();
        let mut zones = Zones::new(64, 64);
        let size = IVec3::new(4, 4, 4);
        let vm = 0.25;
        // From y 2 to 6, the ground's top at 3: two layers of sixteen are in the ground.
        let pos = (IVec3::new(10, 2, 10).as_vec3() + size.as_vec3() * 0.5) * vm;
        let mut s = SetDown::new(1, pos, Quat::IDENTITY, size, slab(size), vm, 0.0, false);
        while !s.written_whole() {
            set_down_slice(&mut w, &mut s, vm, u64::MAX / 2, &mut zones, 32);
        }
        assert_eq!((s.written, s.crushed.len()), (32, 32));
    }

    #[test]
    fn a_piece_asleep_over_air_is_written_on_what_is_under_it() {
        let mut w = floor();
        let mut zones = Zones::new(64, 64);
        let size = IVec3::new(4, 4, 4);
        let vm = 0.25;
        // From y 5 to 9, the ground's top at 3: one voxel of air under it, as its box colliders leave it.
        let pos = (IVec3::new(10, 5, 10).as_vec3() + size.as_vec3() * 0.5) * vm;
        let mut s = SetDown::new(1, pos, Quat::IDENTITY, size, slab(size), vm, 0.0, false);
        while !s.written_whole() {
            set_down_slice(&mut w, &mut s, vm, 10, &mut zones, 32);
        }
        assert_eq!((s.drop, s.written), (1, 64));
        assert_eq!(w.get(11, 4, 11).0, CONC, "written on the ground");
        assert_eq!(w.get(11, 8, 11).0, 0, "not where it hung");
        // Twelve voxels over the ground (asleep on another piece, a body): written on the ground all the same.
        let pos = (IVec3::new(30, 16, 30).as_vec3() + size.as_vec3() * 0.5) * vm;
        let mut s = SetDown::new(2, pos, Quat::IDENTITY, size, slab(size), vm, 0.0, false);
        while !s.written_whole() {
            set_down_slice(&mut w, &mut s, vm, 10, &mut zones, 32);
        }
        assert_eq!(s.drop, 12);
        assert_eq!((w.get(31, 4, 31).0, w.get(31, 16, 31).0), (CONC, 0));
    }

    #[test]
    fn a_turned_piece_keeps_most_of_its_voxels() {
        let mut w = floor();
        let mut zones = Zones::new(64, 64);
        let size = IVec3::new(16, 4, 4);
        let vm = 0.25;
        let mut s = SetDown::new(1, Vec3::new(8.0, 3.0, 8.0), Quat::from_rotation_y(0.6), size, slab(size), vm, 0.0, false);
        while !s.written_whole() {
            set_down_slice(&mut w, &mut s, vm, u64::MAX / 2, &mut zones, 32);
        }
        // Sampling a turned box on the grid keeps its volume within a few voxels a face.
        assert!(s.written as f32 > 256.0 * 0.85 && (s.written as f32) < 256.0 * 1.15, "{} of 256", s.written);
    }
}
