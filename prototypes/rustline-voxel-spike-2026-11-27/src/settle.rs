// PROTOTYPE - NOT FOR PRODUCTION
// S4.6, what happens to a piece after it falls (S4-SOLVER.md sections 8 and 9): the break near the impact, the rubble
// heap, and the set-down of a piece back into the world in slices. Plain functions over volumes and the world, so the
// tests can run them without Bevy or Rapier; `settle_update` in main.rs drives them under the frame's one cap.
//
// A volume is the pieces' layout of S4.4/S4.5: (material, damage) a voxel, x fastest, then y, then z.
//
// The break (section 8): blocks of side L = collapse_chunk x sqrt(7 / v) voxels (2-16, twice for a material that bends)
// on a grid with a random origin; only the blocks whose grid cell has its centre within break_r_s x v (at least
// break_r_min_m) of the impact point come off, at most break_blocks, nearest first. Along their cracks (a voxel with a
// solid neighbour in another block or in the rest) collapse_frac of the voxels turn to rubble, and so does a block
// under collapse_block voxels. The rest stays one piece.
//
// The set-down (section 9): every world voxel in the box the oriented piece covers samples the piece's volume through
// the inverse transform, at the centre of the voxel's lower face (a hair above it): a tilted piece resting on an edge
// then still reaches the voxel it rests on, where sampling at the centre left a voxel of air under it and the solver
// found it floating. A solid sample is written where the world has air or water, and is crushed where it is solid.
// The crushed voxels are poured as rubble.
//
// The heap (section 9, the JS landPiece): each rubble voxel drops on the column it is poured on and slides to the
// lowest of the four beside it while that is more than one voxel lower.

use bevy::math::{IVec3, Quat, Vec3};
use bevy_rapier3d::rapier::prelude::RigidBodyHandle;
use std::collections::HashMap;

use crate::collapse::Zones;
use crate::voxel::{VoxelWorld, solid};

/// A block of a volume: its box in the parent's volume (voxels), its own volume, its solid voxels, their weight and
/// the most common material.
#[derive(Clone, Debug)]
pub struct Block {
    pub lo: IVec3,
    pub size: IVec3,
    pub bytes: Vec<u8>,
    #[allow(dead_code)] // the tests count with it
    pub count: u32,
    pub weight: f32,
    pub mat: u8,
}

/// The rules of one break.
#[derive(Clone, Copy, Debug)]
pub struct BreakCfg {
    /// Block side, voxels.
    pub side: i32,
    /// Blocks whose cell centre is within this of the point come off, voxels.
    pub radius: f32,
    pub max_blocks: usize,
    /// Share of the crack voxels that turn to rubble.
    pub frac: f32,
    /// A block under this many voxels turns to rubble.
    pub min_block: u32,
    pub seed: u64,
}

/// What a break gives: the blocks that came off (nearest first), what is left of the piece, and the materials of the
/// voxels turned to rubble.
#[derive(Debug, Default)]
pub struct Broken {
    pub blocks: Vec<Block>,
    pub rest: Option<Block>,
    pub rubble: Vec<u8>,
}

/// The block side of section 8 for an impact at v m/s: chunk x sqrt(7 / v), within [lo, hi].
pub fn block_side(chunk: f32, v: f32, lo: i32, hi: i32) -> i32 {
    ((chunk * (7.0 / v.max(0.1)).sqrt()).round() as i32).clamp(lo, hi)
}

/// splitmix64.
fn next(s: &mut u64) -> u64 {
    *s = s.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = *s;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// A hash of voxel i and the seed in [0, 1).
fn hash01(i: u32, seed: u64) -> f32 {
    let mut s = seed ^ (i as u64).wrapping_mul(0xD6E8_FEB8_6659_FD93);
    (next(&mut s) >> 40) as f32 / (1u64 << 24) as f32
}

const AIR: u32 = u32::MAX;
const REST: u32 = u32::MAX - 1;

/// Breaks a volume of `size` hit at `at` (volume voxels, may be outside it) as section 8 says. Every solid voxel ends
/// in exactly one block, the rest or the rubble.
pub fn break_at(vol: &[u8], size: IVec3, at: Vec3, c: &BreakCfg, weights: &[f32]) -> Broken {
    let len = (size.x * size.y * size.z) as usize;
    let l = c.side.max(1);
    let mut s = c.seed;
    let off = IVec3::new((next(&mut s) % l as u64) as i32, (next(&mut s) % l as u64) as i32, (next(&mut s) % l as u64) as i32);
    let mut tag = vec![AIR; len];
    // The cells near the point, with the distance of their centre and their voxels.
    let mut near: HashMap<IVec3, (f32, Vec<u32>)> = HashMap::new();
    for z in 0..size.z {
        for y in 0..size.y {
            for x in 0..size.x {
                let i = (x + size.x * (y + size.y * z)) as u32;
                if !solid(vol[2 * i as usize]) {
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
            let mut on = false;
            for d in [IVec3::X, IVec3::NEG_X, IVec3::Y, IVec3::NEG_Y, IVec3::Z, IVec3::NEG_Z] {
                let n = p + d;
                if n.cmplt(IVec3::ZERO).any() || n.cmpge(size).any() {
                    continue;
                }
                let j = (n.x + size.x * (n.y + size.y * n.z)) as usize;
                if tag[j] != AIR && tag[j] != t {
                    on = true;
                    break;
                }
            }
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

/// Pours one voxel of each material in `mats` as a heap from column (x, z), starting the search for the columns' tops
/// at height y (S4-SOLVER.md section 9). A voxel goes only into air or water; the heap spreads at most `r` columns
/// from where it is poured; a column outside every zone gets a rubble zone (`tile` voxels a side) first. Returns the
/// box written (world voxels, hi exclusive) and the voxels placed.
#[allow(clippy::too_many_arguments)]
pub fn pour(world: &mut VoxelWorld, zones: &mut Zones, tile: i32, x: i32, y: i32, z: i32, mats: &[u8], r: i32) -> (IVec3, IVec3, usize) {
    let (mut lo, mut hi, mut placed) = (IVec3::MAX, IVec3::MIN, 0);
    if mats.is_empty() {
        return (lo, hi, 0);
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
            if solid(world.get(cx, yy, cz).0) {
                t = yy;
                break;
            }
        }
        top[k] = Some(t);
        t
    };
    for &m in mats {
        let (mut dx, mut dz) = (0, 0);
        for _ in 0..4 * r {
            let h = top_of(world, &mut top, dx, dz);
            let mut best = (h, dx, dz);
            for (ax, az) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                let (nx, nz) = (dx + ax, dz + az);
                if nx.abs() > r || nz.abs() > r {
                    continue;
                }
                let nh = top_of(world, &mut top, nx, nz);
                if nh < best.0 {
                    best = (nh, nx, nz);
                }
            }
            // Placed here it would stand h + 1: it slides on while a neighbour would then be more than one lower.
            if best.0 < h {
                (dx, dz) = (best.1, best.2);
            } else {
                break;
            }
        }
        let k = ((dx + r) + n * (dz + r)) as usize;
        let (cx, cz) = (x + dx, z + dz);
        let mut t = top_of(world, &mut top, dx, dz) + 1;
        // Something solid over the top found (a ceiling under y + 2 that grew): climb over it.
        while solid(world.get(cx, t, cz).0) && t < y + 66 {
            t += 1;
        }
        if !world.in_bounds(cx, t, cz) {
            continue;
        }
        if zones.at(cx, cz).is_none() {
            zones.rubble_zone(cx, cz, tile, (t - 8).max(0));
        }
        lower_floor(zones, cx, t, cz);
        world.set(cx, t, cz, m, 0);
        top[k] = Some(t);
        placed += 1;
        let p = IVec3::new(cx, t, cz);
        lo = lo.min(p);
        hi = hi.max(p + IVec3::ONE);
    }
    (lo, hi, placed)
}

/// A piece being set down: its pose and volume, the box of world voxels it covers, how far the sampling got, and
/// what it did.
pub struct SetDown {
    pub h: RigidBodyHandle,
    pub pos: Vec3,
    pub rot: Quat,
    pub size: IVec3,
    pub vol: Vec<u8>,
    pub lo: IVec3,
    pub hi: IVec3,
    pub cursor: u64,
    pub written: u32,
    pub crushed: Vec<u8>,
    /// Main-thread ms spent on it, slices, app seconds it started, forced (8 s awake or the regulator).
    pub ms: f64,
    pub slices: u32,
    pub t0: f32,
    pub forced: bool,
    /// Once written whole: the tile copy serial then (the second hand-over rule) and the app seconds.
    pub mark: Option<(u64, f32)>,
    /// S4.7: the box is scanned once before writing, for the lowest voxel of each column; then the whole piece is
    /// written `drop` voxels lower when every column hangs over air by at least that much (S4.8: up to DROP_MAX). The piece's
    /// colliders are boxes over 2 voxels and its tiles' too, so a piece asleep can stop a voxel over what holds it: written
    /// there it hung, the flood cut it off, it was born again where it was and set down again, without end.
    pub drop: i32,
    pub scan: u64,
    pub low: std::collections::HashMap<(i32, i32), i32>,
    pub scanned: bool,
}

impl SetDown {
    #[allow(clippy::too_many_arguments)]
    pub fn new(h: RigidBodyHandle, pos: Vec3, rot: Quat, size: IVec3, vol: Vec<u8>, vm: f32, t0: f32, forced: bool) -> Self {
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
        Self { h, pos, rot, size, vol, lo, hi, cursor: 0, written: 0, crushed: Vec::new(), ms: 0.0, slices: 0, t0, forced, mark: None, drop: 0, scan: 0, low: Default::default(), scanned: false }
    }

    pub fn samples(&self) -> u64 {
        let d = (self.hi - self.lo).max(IVec3::ZERO).as_u64vec3();
        d.x * d.y * d.z
    }

    pub fn written_whole(&self) -> bool {
        self.scanned && self.cursor >= self.samples()
    }

    /// The piece's voxel for world voxel `w` (sampled at the centre of its lower face), if solid.
    fn sample(&self, w: IVec3, vm: f32) -> Option<(u8, u8)> {
        let l = self.rot.inverse() * ((w.as_vec3() + Vec3::new(0.5, 0.05, 0.5)) * vm - self.pos) / vm + self.size.as_vec3() * 0.5;
        let li = l.floor().as_ivec3();
        if li.cmplt(IVec3::ZERO).any() || li.cmpge(self.size).any() {
            return None;
        }
        let j = 2 * (li.x + self.size.x * (li.y + self.size.y * li.z)) as usize;
        solid(self.vol[j]).then(|| (self.vol[j], self.vol[j + 1]))
    }
}

/// S4.8: a rubble zone's copy starts a voxel under its `lo.y`, fixed when the zone was made for a set-down higher up; a
/// piece written lower in its columns had nothing under it in the copy, was cut off and born again, without end. A
/// voxel written in a rubble zone lowers the zone's floor to a voxel under it.
fn lower_floor(zones: &mut Zones, x: i32, y: i32, z: i32) {
    if let Some(i) = zones.at(x, z) {
        let zs = &mut zones.list[i];
        if zs.rubble && y - 1 < zs.zone.lo[1] {
            zs.zone.lo[1] = (y - 1).max(0);
        }
    }
}

/// The most voxels a set-down is moved down onto what is under it (16 m).
pub const DROP_MAX: i32 = 64;

/// Samples up to `budget` world voxels of the set-down's box from where it stopped. A column written outside every
/// zone gets a rubble zone (`tile` voxels a side) first, so the solver sees the addition. Returns the samples done.
pub fn set_down_slice(world: &mut VoxelWorld, s: &mut SetDown, vm: f32, budget: u64, zones: &mut Zones, tile: i32) -> u64 {
    let d = (s.hi - s.lo).max(IVec3::ZERO);
    let total = s.samples();
    let (dx, dy) = (d.x as u64, d.y as u64);
    let lo = s.lo;
    let at = |k: u64| lo + IVec3::new((k % dx) as i32, ((k / dx) % dy) as i32, (k / (dx * dy)) as i32);
    if !s.scanned {
        let (start, end) = (s.scan, s.scan.saturating_add(budget).min(total));
        for k in start..end {
            let w = at(k);
            if s.sample(w, vm).is_some() {
                let e = s.low.entry((w.x, w.z)).or_insert(w.y);
                *e = (*e).min(w.y);
            }
        }
        s.scan = end;
        if end < total {
            return end - start;
        }
        // The drop: the least air under the columns' lowest voxels (up to DROP_MAX). S4.8: not only the 1-2 voxels the
        // boxes leave; a piece asleep on another piece (a body, not voxels) was written with air under it, cut off,
        // born again and set down again on the same body, without end. Written on the first voxels under it, a
        // set-down never hangs; where the piece under it is set down later, what overlaps is crushed and poured.
        let gap = s
            .low
            .iter()
            .map(|(&(x, z), &y)| (1..=DROP_MAX).take_while(|&g| world.in_bounds(x, y - g, z) && !solid(world.get(x, y - g, z).0)).count() as i32)
            .min()
            .unwrap_or(0);
        s.drop = if gap < DROP_MAX { gap } else { 0 };
        s.scanned = true;
        s.low = Default::default();
        return end - start;
    }
    let end = s.cursor.saturating_add(budget).min(total);
    let start = s.cursor;
    for k in start..end {
        let w = at(k);
        let Some((m, dmg)) = s.sample(w, vm) else { continue };
        let w = w - IVec3::Y * s.drop;
        if !world.in_bounds(w.x, w.y, w.z) || solid(world.get(w.x, w.y, w.z).0) {
            s.crushed.push(m);
            continue;
        }
        if zones.at(w.x, w.z).is_none() {
            zones.rubble_zone(w.x, w.z, tile, (w.y - 8).max(0));
        }
        lower_floor(zones, w.x, w.y, w.z);
        world.set(w.x, w.y, w.z, m, dmg);
        s.written += 1;
    }
    s.cursor = end;
    s.slices += 1;
    end - start
}

/// One rubble zone for the columns of [lo, hi) (world voxels) that no zone holds yet, its copy starting 8 voxels under
/// lo.y: a piece set down or a heap is one zone, so none of it is cut off from the rest by a zone border (a younger
/// zone's voxels are air to an older one's flood, S4-SOLVER.md section 3). None when every column has a zone.
pub fn claim(zones: &mut Zones, lo: IVec3, hi: IVec3) -> Option<usize> {
    let (x0, x1) = (lo.x.max(0), hi.x.min(zones.nx as i32));
    let (z0, z1) = (lo.z.max(0), hi.z.min(zones.nz as i32));
    let free = (z0..z1).any(|z| (x0..x1).any(|x| zones.at(x, z).is_none()));
    if !free {
        return None;
    }
    let y = (lo.y - 8).max(0);
    let name = format!("macerie {}", zones.list.len());
    let i = zones.add(crate::worldgen::Zone { name, lo: [x0, y, z0], hi: [x1, y + 1, z1], base: y }).0;
    zones.list[i].rubble = true;
    Some(i)
}

/// The solid voxels of a volume.
pub fn count(vol: &[u8]) -> u32 {
    vol.chunks_exact(2).filter(|p| solid(p[0])).count() as u32
}

#[cfg(test)]
mod tests {
    use super::*;

    const CONC: u8 = 17;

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
    fn the_block_side_follows_the_speed() {
        assert_eq!(block_side(10.0, 7.0, 2, 16), 10);
        assert_eq!(block_side(10.0, 28.0, 2, 16), 5);
        assert_eq!(block_side(10.0, 1.0, 2, 16), 16);
        assert_eq!(block_side(10.0, 1000.0, 2, 16), 2);
    }

    #[test]
    fn a_break_takes_only_the_blocks_near_the_point_and_keeps_every_voxel() {
        let size = IVec3::new(64, 8, 8);
        let v = slab(size);
        let b = break_at(&v, size, Vec3::new(0.0, 4.0, 4.0), &cfg(4, 10.0, 0.15), &weights());
        assert!(!b.blocks.is_empty(), "blocks come off");
        let rest = b.rest.as_ref().expect("the far end stays one piece");
        for k in &b.blocks {
            assert!(k.lo.x < 16, "block at {} is too far", k.lo);
            assert!(k.count >= 5);
        }
        assert!(rest.lo.x <= 16 && rest.lo.x + rest.size.x == 64);
        let total: u32 = b.blocks.iter().map(|k| k.count).sum::<u32>() + rest.count + b.rubble.len() as u32;
        assert_eq!(total, 64 * 8 * 8, "every voxel is in a block, the rest or the rubble");
        assert!(!b.rubble.is_empty(), "the cracks leave rubble");
        assert!(b.rubble.len() < 64 * 8 * 8 / 10);
    }

    #[test]
    fn a_piece_smaller_than_the_radius_breaks_whole() {
        let size = IVec3::new(8, 8, 8);
        let v = slab(size);
        let b = break_at(&v, size, Vec3::splat(4.0), &cfg(4, 40.0, 0.0), &weights());
        assert!(b.rest.is_none());
        assert!(b.blocks.len() >= 8);
        assert_eq!(b.blocks.iter().map(|k| k.count).sum::<u32>() + b.rubble.len() as u32, 512);
    }

    #[test]
    fn small_blocks_turn_to_rubble() {
        let size = IVec3::new(8, 8, 8);
        let v = slab(size);
        // Blocks of 2 voxels a side hold 8 voxels at most: with min_block 9, all of them are rubble.
        let mut c = cfg(2, 40.0, 0.0);
        c.min_block = 9;
        c.max_blocks = 1000; // with a random origin the grid cuts 8 voxels into up to 5 cells a side
        let b = break_at(&v, size, Vec3::splat(4.0), &c, &weights());
        assert!(b.blocks.is_empty());
        assert_eq!(b.rubble.len(), 512);
    }

    fn floor() -> VoxelWorld {
        let mut w = VoxelWorld::new([64, 32, 64], 4096, 0);
        w.fill_box([0, 0, 0], [64, 4, 64], 1);
        w
    }

    #[test]
    fn a_heap_is_never_steeper_than_one_voxel() {
        let mut w = floor();
        let mut zones = Zones::new(64, 64);
        let mats = vec![25u8; 300];
        let (lo, hi, n) = pour(&mut w, &mut zones, 32, 32, 10, 32, &mats, 12);
        assert_eq!(n, 300);
        assert!(lo.y >= 4 && hi.y > 5);
        let top = |x: i32, z: i32| (0..32).rev().find(|&y| solid(w.get(x, y, z).0)).unwrap_or(-1);
        for z in 21..44 {
            for x in 21..44 {
                for (dx, dz) in [(1, 0), (0, 1)] {
                    let (a, b) = (top(x, z), top(x + dx, z + dz));
                    assert!((a - b).abs() <= 1, "columns ({x},{z}) {a} and ({},{}) {b}", x + dx, z + dz);
                }
            }
        }
        let placed = (0..64).flat_map(|z| (0..64).map(move |x| (x, z))).flat_map(|(x, z)| (4..32).map(move |y| (x, y, z))).filter(|&(x, y, z)| w.get(x, y, z).0 == 25).count();
        assert_eq!(placed, 300);
    }

    #[test]
    fn setting_down_a_straight_piece_writes_its_voxels_in_place() {
        let mut w = floor();
        let mut zones = Zones::new(64, 64);
        let size = IVec3::new(4, 6, 2);
        let vm = 0.25;
        // The piece's box from (10, 4, 20) to (14, 10, 22) voxels, upright.
        let pos = (IVec3::new(10, 4, 20).as_vec3() + size.as_vec3() * 0.5) * vm;
        let mut s = SetDown::new(RigidBodyHandle::invalid(), pos, Quat::IDENTITY, size, slab(size), vm, 0.0, false);
        assert_eq!(s.samples(), 48);
        // In slices of 7 samples.
        while !s.written_whole() {
            set_down_slice(&mut w, &mut s, vm, 7, &mut zones, 32);
        }
        assert_eq!(s.written, 48);
        assert!(s.crushed.is_empty());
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
        // From y 2 to 6, the ground's top at 3: two layers of four are in the ground.
        let pos = (IVec3::new(10, 2, 10).as_vec3() + size.as_vec3() * 0.5) * vm;
        let mut s = SetDown::new(RigidBodyHandle::invalid(), pos, Quat::IDENTITY, size, slab(size), vm, 0.0, false);
        while !s.written_whole() {
            set_down_slice(&mut w, &mut s, vm, u64::MAX / 2, &mut zones, 32);
        }
        assert_eq!(s.written, 32);
        assert_eq!(s.crushed.len(), 32);
    }

    #[test]
    fn a_piece_asleep_over_air_is_written_on_what_is_under_it() {
        let mut w = floor();
        let mut zones = Zones::new(64, 64);
        let size = IVec3::new(4, 4, 4);
        let vm = 0.25;
        // From y 5 to 9, the ground's top at 3: one voxel of air under it, as its box colliders leave it.
        let pos = (IVec3::new(10, 5, 10).as_vec3() + size.as_vec3() * 0.5) * vm;
        let mut s = SetDown::new(RigidBodyHandle::invalid(), pos, Quat::IDENTITY, size, slab(size), vm, 0.0, false);
        while !s.written_whole() {
            set_down_slice(&mut w, &mut s, vm, 10, &mut zones, 32);
        }
        assert_eq!((s.drop, s.written), (1, 64));
        assert_eq!(w.get(11, 4, 11).0, CONC, "written on the ground");
        assert_eq!(w.get(11, 8, 11).0, 0, "not where it hung");
        // S4.8: twelve voxels over it (asleep on another piece, a body): written on the ground all the same.
        let pos = (IVec3::new(30, 16, 30).as_vec3() + size.as_vec3() * 0.5) * vm;
        let mut s = SetDown::new(RigidBodyHandle::invalid(), pos, Quat::IDENTITY, size, slab(size), vm, 0.0, false);
        while !s.written_whole() {
            set_down_slice(&mut w, &mut s, vm, 10, &mut zones, 32);
        }
        assert_eq!(s.drop, 12);
        assert_eq!(w.get(31, 4, 31).0, CONC);
        assert_eq!(w.get(31, 16, 31).0, 0);
    }

    #[test]
    fn a_turned_piece_keeps_most_of_its_voxels() {
        let mut w = floor();
        let mut zones = Zones::new(64, 64);
        let size = IVec3::new(16, 4, 4);
        let vm = 0.25;
        let pos = Vec3::new(8.0, 3.0, 8.0);
        let mut s = SetDown::new(RigidBodyHandle::invalid(), pos, Quat::from_rotation_y(0.6), size, slab(size), vm, 0.0, false);
        while !s.written_whole() {
            set_down_slice(&mut w, &mut s, vm, u64::MAX / 2, &mut zones, 32);
        }
        // Sampling a turned box on the grid keeps its volume within a few voxels a face.
        assert!(s.written as f32 > 256.0 * 0.85 && (s.written as f32) < 256.0 * 1.15, "{} of 256", s.written);
    }
}
