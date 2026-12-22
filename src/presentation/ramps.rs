//! Gentle ground drawn as slopes (the director, 17 December 2026: smooth the ground one can drive over, keep the high
//! and steep steps stepped; evidence in production/qa/evidence/rampe-dolci/; joined precisely, 22 December 2026:
//! production/qa/evidence/rampe-raccordo/).
//!
//! Only the drawing changes: the simulation, the paths and the lines of fire keep the voxels as cubes
//! ([`crate::systems::infantry::ground_y`] is a column's top). What is drawn on the ground follows the drawn surface:
//! the men, the vehicles, the props, trees and bushes ([`RampField::drop_m`]) and the painted sight
//! ([`RampField::cell_quads`]). Where columns of natural ground step by one voxel, the top of the upper columns is drawn
//! as a slope down to the lower ones; a step of two voxels or more (a bank, a cliff, a terrace) stays a wall, and so
//! does what is built. The drawn surface never rises above a column's top: it only cuts into it, by at most
//! [`MAX_DROP`] voxels, so a ray always meets a solid voxel first and the shader refines inside it.
//!
//! Each corner of the voxel grid is shared by four columns. The natural ones joined by gentle sides (two columns side
//! by side whose tops differ by a voxel or less) make a group, and the group has one height there, so the surface is
//! one across every gentle side (no crack, no wall's piece); a side of two voxels or more parts the groups, and stays a
//! wall. A group's height:
//! - its columns' tops differ (a step, a slope across both axes): the lowest top, so the higher ones cut down to it,
//!   [`MAX_DROP`] voxels at most (joined round three gentle sides, three voxels apart at most);
//! - all level at `h`: on a line between the nearest one-voxel step up (`d_up`) and the nearest one-voxel step down
//!   (`d_down`), Euclidean distances in columns: `h - d_up / (d_up + d_down)`, faded to nothing over the last quarter
//!   of `reach`. A staircase of runs then becomes one even slope. With no step up nearby (a plateau's edge) it falls
//!   `1 - d_down / reach`. No step down within `reach`, or something built or water at the corner (the ground meets it
//!   flush): `h`.
//! - one of its columns is on a wall's rim (it has a side two voxels or more down, to any column): every column of the
//!   group keeps its top. A column on a rim is so drawn flat like a voxel, and the wall's top edge stays straight (the
//!   director, 2026-12-22: «Bordo dritto»); the gentle ground behind it starts its slope from the next column, and
//!   where it steps it meets the rim with a step of a voxel at most.
//!
//! Each column is drawn as two flat triangles over its four corners, cut along the diagonal whose two corners lie
//! closer in height (a diagonal slope stays one plane; a corner that sticks up is no pyramid). Its light uses the
//! normal of the slope's gradient at each corner, the same for the whole group there, blended across the triangle, so
//! the light runs on from one column to the next.
//!
//! A column's texel holds the top (r, low 16 bits; [`RAMPS_BIT`] set when the column ramps, [`DIAG_BC_BIT`] when it
//! is cut along the -x+z / +x-z diagonal), the four corners' drops below it in 1/[`DROP_UNIT`] voxel (g: corner -x-z,
//! +x-z, -x+z, +x+z, a byte each), and the four corners' gradients in 1/[`GRAD_UNIT`] voxel a column (b: corners
//! -x-z, +x-z; a: corners -x+z, +x+z; x then z, a signed byte each). The shader reads r, g from one `Rg32Uint`
//! texture as its rays walk the columns, and b, a from another only where a ray meets the ground ([`bytes`]).

use bevy::prelude::*;

use crate::{
    config::GameConfig,
    world::{
        VoxelMap,
        brickmap::{VoxelKind, VoxelWorld},
    },
};

/// Bit of the texel's r: the column ramps.
pub const RAMPS_BIT: u32 = 1 << 16;
/// Bit of the texel's r: the column is cut along its -x+z / +x-z diagonal (else along -x-z / +x+z).
pub const DIAG_BC_BIT: u32 = 1 << 17;
/// How deep the drawn ground may cut under a column's top, voxels: a slope across both axes needs two, a group that
/// joins round three gentle sides of a corner beside a bank three (no more: three sides of a voxel each).
pub const MAX_DROP: i32 = 3;
/// A drop's byte counts this many to the voxel ([`MAX_DROP`] voxels fit a byte).
pub const DROP_UNIT: f32 = 85.0;
/// A gradient's signed byte counts this many to a voxel a column (-2 .. 2).
pub const GRAD_UNIT: f32 = 63.0;
/// How far over its column's top a point still sits on the drawn ground ([`RampField::sit_m`]), metres: a puff, a
/// flash or a tracer's end born on the ground follows it down, smoke and fire higher up stay where they are.
pub const SIT_FADE_M: f32 = 1.0;

/// What a column is to the ramps.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Col {
    /// Past the world's edge: it takes no part.
    Out,
    /// Built, water or nothing, its top + 1: the ground beside it meets it flush.
    Fixed(i32),
    /// Natural ground, its top + 1.
    Nat(i32),
}

/// What column (x, z) is to the ramps.
fn column(world: &VoxelWorld, x: i32, z: i32) -> Col {
    let [nx, _, nz] = world.dims();
    if x < 0 || z < 0 || x >= nx as i32 || z >= nz as i32 {
        return Col::Out;
    }
    let h = world.heights()[x as usize + nx * z as usize] as i32;
    if h == 0 {
        return Col::Fixed(0);
    }
    let (m, _) = world.get(x, h - 1, z);
    if world.kind(m) == VoxelKind::Natural { Col::Nat(h) } else { Col::Fixed(h) }
}

/// The top of column (x, z) + 1 when its top voxel is natural ground, else `None` (built, water, nothing, outside).
fn natural_top(world: &VoxelWorld, x: i32, z: i32) -> Option<i32> {
    match column(world, x, z) {
        Col::Nat(h) => Some(h),
        _ => None,
    }
}

/// The columns of a box, read once.
struct Tops {
    x0: i32,
    z0: i32,
    w: i32,
    d: i32,
    v: Vec<Col>,
}

impl Tops {
    fn read(world: &VoxelWorld, x0: i32, z0: i32, x1: i32, z1: i32) -> Self {
        let (w, d) = (x1 - x0, z1 - z0);
        let mut v = Vec::with_capacity((w * d).max(0) as usize);
        for z in z0..z1 {
            for x in x0..x1 {
                v.push(column(world, x, z));
            }
        }
        Self { x0, z0, w, d, v }
    }

    fn at(&self, x: i32, z: i32) -> Col {
        let (i, j) = (x - self.x0, z - self.z0);
        if i < 0 || j < 0 || i >= self.w || j >= self.d {
            return Col::Out;
        }
        self.v[(i + self.w * j) as usize]
    }

    fn nat(&self, x: i32, z: i32) -> Option<i32> {
        match self.at(x, z) {
            Col::Nat(h) => Some(h),
            _ => None,
        }
    }
}

/// The four columns round a corner, from it: -x-z, +x-z, -x+z, +x+z. Column `k` there touches it with its own corner
/// `3 - k`.
const AROUND: [(i32, i32); 4] = [(-1, -1), (0, -1), (-1, 0), (0, 0)];
/// The sides between the four columns round a corner, by their places in [`AROUND`].
const SIDES: [(usize, usize); 4] = [(0, 1), (2, 3), (0, 2), (1, 3)];

/// Corner (cx, cz) as its four columns draw it: each one's height there (voxels; `None` where it is not natural
/// ground), and its group (the place in [`AROUND`] of the group's first column).
type Corner = ([Option<f32>; 4], [u8; 4]);

/// Whether column (x, z) is on a wall's rim: natural ground with a side two voxels or more down, to a column of any
/// kind but past the world's edge. `at` gives a column.
fn on_wall(at: impl Fn(i32, i32) -> Col, x: i32, z: i32) -> bool {
    let Col::Nat(h) = at(x, z) else { return false };
    [(1, 0), (-1, 0), (0, 1), (0, -1)].into_iter().any(|(dx, dz)| matches!(at(x + dx, z + dz), Col::Nat(q) | Col::Fixed(q) if h - q >= 2))
}

/// Corner (cx, cz): its columns' groups and the groups' heights (see the module).
fn corner(t: &Tops, cx: i32, cz: i32, reach: f32) -> Corner {
    let cols = AROUND.map(|(i, j)| t.at(cx + i, cz + j));
    let tops = cols.map(|c| if let Col::Nat(h) = c { Some(h) } else { None });
    let flush = cols.iter().any(|c| matches!(c, Col::Fixed(_)));
    let rim = AROUND.map(|(i, j)| on_wall(|x, z| t.at(x, z), cx + i, cz + j));
    // the groups: joined by gentle sides
    let mut group = [0u8, 1, 2, 3];
    for _ in 0..2 {
        for (a, b) in SIDES {
            if let (Some(p), Some(q)) = (tops[a], tops[b])
                && (p - q).abs() <= 1
            {
                let (ga, gb) = (group[a], group[b]);
                let g = ga.min(gb);
                for x in &mut group {
                    if *x == ga || *x == gb {
                        *x = g;
                    }
                }
            }
        }
    }
    // a group with a column on a rim: each keeps its top, and stands alone for its slope's light
    let on_rim = (0..4).map(|k| (0..4).any(|j| rim[j] && group[j] == group[k])).collect::<Vec<_>>();
    let mut out = [None; 4];
    for k in 0..4 {
        let Some(h) = tops[k] else { continue };
        if on_rim[k] {
            out[k] = Some(h as f32);
            continue;
        }
        let (mut lo, mut hi) = (h, h);
        for j in 0..4 {
            if let Some(q) = tops[j]
                && group[j] == group[k]
            {
                (lo, hi) = (lo.min(q), hi.max(q));
            }
        }
        out[k] = Some(if hi > lo {
            lo as f32
        } else if flush {
            h as f32
        } else {
            level(t, cx, cz, h, reach)
        });
    }
    for k in 0..4 {
        if on_rim[k] {
            group[k] = k as u8;
        }
    }
    (out, group)
}

/// The height of a corner on level ground at `h` (see the module), voxels.
fn level(t: &Tops, cx: i32, cz: i32, h: i32, reach: f32) -> f32 {
    let r = reach.ceil() as i32;
    let (mut d_up, mut d_down) = (f32::INFINITY, f32::INFINITY);
    for j in cz - r - 1..cz + r + 1 {
        for i in cx - r - 1..cx + r + 1 {
            let Some(top) = t.nat(i, j) else { continue };
            if top != h - 1 && top != h + 1 {
                continue;
            }
            // from the corner point to the column's square [i, i+1] x [j, j+1]
            let dx = (i - cx).max(cx - i - 1).max(0) as f32;
            let dz = (j - cz).max(cz - j - 1).max(0) as f32;
            let dist = (dx * dx + dz * dz).sqrt();
            if dist > reach {
                continue;
            }
            if top == h - 1 {
                d_down = d_down.min(dist);
            } else {
                d_up = d_up.min(dist);
            }
        }
    }
    if !d_down.is_finite() {
        return h as f32;
    }
    // no step up nearby: a plateau's edge, rounded down over `reach` to nothing at `reach`
    if !d_up.is_finite() {
        return h as f32 - (1.0 - d_down / reach).max(0.0);
    }
    // between a step up and a step down: on the line between them, fading out over the last quarter of the reach so
    // a corner just inside it meets the level ground just outside it
    let fade = ((reach - d_down) / (0.25 * reach)).clamp(0.0, 1.0);
    h as f32 - d_up / (d_up + d_down).max(1e-3) * fade
}

/// The gradient of the drawn ground at corner (cx, cz) for each of its four columns, voxels a column (x, z): the same
/// for a whole group, from the group's columns' heights at the corners next along x and z. `at` gives a corner.
fn gradients(at: &impl Fn(i32, i32) -> Corner, cx: i32, cz: i32) -> [Vec2; 4] {
    let (here, group) = at(cx, cz);
    // the place a column round this corner has round the corner next to it by (dx, dz)
    let place = |k: usize, dx: i32, dz: i32| AROUND.iter().position(|&(i, j)| (i, j) == (AROUND[k].0 - dx, AROUND[k].1 - dz));
    let mut out = [Vec2::ZERO; 4];
    for k in 0..4 {
        let Some(s) = here[k] else { continue };
        let mut g = [0.0f32; 2];
        for (axis, (fwd, bwd)) in [([1usize, 3], [0usize, 2]), ([2, 3], [0, 1])].into_iter().enumerate() {
            let step = if axis == 0 { (1, 0) } else { (0, 1) };
            let mean = |side: [usize; 2], dir: i32| {
                let next = at(cx + step.0 * dir, cz + step.1 * dir).0;
                let v: Vec<f32> = side
                    .iter()
                    .filter(|&&j| group[j] == group[k] && here[j].is_some())
                    .filter_map(|&j| place(j, step.0 * dir, step.1 * dir).and_then(|p| next[p]))
                    .collect();
                (!v.is_empty()).then(|| v.iter().sum::<f32>() / v.len() as f32)
            };
            g[axis] = match (mean(fwd, 1), mean(bwd, -1)) {
                (Some(f), Some(b)) => 0.5 * (f - b),
                (Some(f), None) => f - s,
                (None, Some(b)) => s - b,
                (None, None) => 0.0,
            };
        }
        out[k] = Vec2::new(g[0], g[1]);
    }
    out
}

/// A signed byte of a gradient's component.
fn grad_byte(g: f32) -> u32 {
    ((g * GRAD_UNIT).round().clamp(-127.0, 127.0) as i32 as u8) as u32
}

/// The texels of the columns x0..x1, z0..z1 (clipped to the world), row by row, for a ramp `reach` in columns.
pub fn texels(world: &VoxelWorld, x0: i32, z0: i32, x1: i32, z1: i32, reach: f32) -> Vec<[u32; 4]> {
    let r = reach.ceil() as i32 + 3;
    let tops = Tops::read(world, x0 - r, z0 - r, x1 + r, z1 + r);
    let (w, d) = (x1 - x0, z1 - z0);
    // the corners once, one more all round for the gradients: (w + 3) x (d + 3)
    let (cw, cd) = (w + 3, d + 3);
    let mut corners = Vec::with_capacity((cw * cd) as usize);
    for cz in z0 - 1..=z1 + 1 {
        for cx in x0 - 1..=x1 + 1 {
            corners.push(corner(&tops, cx, cz, reach));
        }
    }
    let at = |cx: i32, cz: i32| -> Corner {
        let (i, j) = (cx - (x0 - 1), cz - (z0 - 1));
        if i < 0 || j < 0 || i >= cw || j >= cd {
            return ([None; 4], [0, 1, 2, 3]);
        }
        corners[(i + cw * j) as usize]
    };
    // the gradients of the box's own corners: (w + 1) x (d + 1)
    let mut grads = Vec::with_capacity(((w + 1) * (d + 1)) as usize);
    for cz in z0..=z1 {
        for cx in x0..=x1 {
            grads.push(gradients(&at, cx, cz));
        }
    }
    let gi = |cx: i32, cz: i32| grads[((cx - x0) + (w + 1) * (cz - z0)) as usize];
    let mut out = Vec::with_capacity((w * d) as usize);
    for z in z0..z1 {
        for x in x0..x1 {
            let Col::Nat(h) = tops.at(x, z) else {
                out.push([0, 0, 0, 0]);
                continue;
            };
            // the column's corners -x-z, +x-z, -x+z, +x+z: the corner and the column's place round it
            let own = [(x, z, 3), (x + 1, z, 2), (x, z + 1, 1), (x + 1, z + 1, 0)];
            let s = own.map(|(cx, cz, k)| at(cx, cz).0[k].unwrap_or(h as f32));
            let g = own.map(|(cx, cz, k)| gi(cx, cz)[k]);
            let drop = s.map(|s| ((h as f32 - s).clamp(0.0, MAX_DROP as f32) * DROP_UNIT).round() as u32);
            // the diagonal whose two corners lie closer in height
            let bc = (s[1] - s[2]).abs() < (s[0] - s[3]).abs() - 1e-4;
            let gb = |k: usize| grad_byte(g[k].x) | grad_byte(g[k].y) << 8;
            out.push([
                h as u32 | RAMPS_BIT | if bc { DIAG_BC_BIT } else { 0 },
                drop[0] | drop[1] << 8 | drop[2] << 16 | drop[3] << 24,
                gb(0) | gb(1) << 16,
                gb(2) | gb(3) << 16,
            ]);
        }
    }
    out
}

/// How many columns round a changed one have their texels redone: a column's texel reads the columns this far off
/// (its corners' groups and heights, and their neighbours' for the gradients; a rim three columns off).
pub fn redo_margin(reach: f32) -> i32 {
    (reach.ceil() as i32 + 2).max(4)
}

/// Why the drawn ground opens between two columns that step by a voxel or less: at one of their two shared corners
/// the two surfaces stand at different heights, so the higher column's side shows as a wall's piece (a triangle).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SeamCause {
    /// The corner's four columns are natural ground, each next to the other by a voxel or less, but they span two
    /// voxels across the diagonal (a slope across both axes).
    Steep,
    /// The corner's four columns are natural ground, and two side by side step by two voxels or more (a bank or a
    /// cliff's wall beside a gentle step).
    BesideWall,
    /// One of the corner's columns is not natural ground: built, water, empty or past the world's edge.
    NotNatural,
    /// One of the corner's columns is on a wall's rim, drawn flat so the wall's top edge stays straight (the director,
    /// 2026-12-22: «Bordo dritto»): the gentle ground that meets it there keeps its tops, a step of a voxel at most.
    RimStep,
}

/// A seam: the edge between column (`x`, `z`) and the next one along x (`along_x`) or along z, and why.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Seam {
    /// The column on the edge's lower side.
    pub x: i32,
    /// See `x`.
    pub z: i32,
    /// The edge is between (x, z) and (x + 1, z); else between (x, z) and (x, z + 1).
    pub along_x: bool,
    /// The cause at the corner where the surfaces part most.
    pub cause: SeamCause,
    /// How far apart the two surfaces stand at that corner, voxels.
    pub gap: f32,
    /// How far apart they stand at the edge's other corner, voxels: 0, the wall's piece between them is a triangle;
    /// as much as `gap`, a whole step.
    pub low: f32,
}

/// The drawn height of corner `k` (0 -x-z, 1 +x-z, 2 -x+z, 3 +x+z) of a texel, voxels.
fn texel_corner(t: [u32; 4], k: u32) -> f32 {
    (t[0] & 0xffff) as f32 - ((t[1] >> (8 * k)) & 255) as f32 / DROP_UNIT
}

/// The seams of the columns x0..x1, z0..z1: every edge between two ramping columns that step by a voxel or less where
/// the drawn surfaces part ([`Seam`]).
pub fn seams(world: &VoxelWorld, x0: i32, z0: i32, x1: i32, z1: i32, reach: f32) -> Vec<Seam> {
    let t = texels(world, x0, z0, x1, z1, reach);
    let w = x1 - x0;
    let at = |x: i32, z: i32| t[((x - x0) + w * (z - z0)) as usize];
    let cause = |cx: i32, cz: i32| {
        if AROUND.iter().any(|&(i, j)| on_wall(|x, z| column(world, x, z), cx + i, cz + j)) {
            return SeamCause::RimStep;
        }
        let around = [natural_top(world, cx - 1, cz - 1), natural_top(world, cx, cz - 1), natural_top(world, cx - 1, cz), natural_top(world, cx, cz)];
        let [a, b, c, d] = around;
        let (Some(a), Some(b), Some(c), Some(d)) = (a, b, c, d) else { return SeamCause::NotNatural };
        // the sides: a-b, c-d along x; a-c, b-d along z
        if [(a, b), (c, d), (a, c), (b, d)].iter().any(|(p, q)| (p - q).abs() >= 2) { SeamCause::BesideWall } else { SeamCause::Steep }
    };
    let mut out = Vec::new();
    for z in z0..z1 {
        for x in x0..x1 {
            let a = at(x, z);
            if a[0] & RAMPS_BIT == 0 {
                continue;
            }
            // (neighbour, a's corners on the edge, the neighbour's same corners, the corners' grid points)
            for (along_x, nx, nz, ka, kb, pts) in [(true, x + 1, z, [1, 3], [0, 2], [(x + 1, z), (x + 1, z + 1)]), (false, x, z + 1, [2, 3], [0, 1], [(x, z + 1), (x + 1, z + 1)])] {
                if nx >= x1 || nz >= z1 {
                    continue;
                }
                let b = at(nx, nz);
                if b[0] & RAMPS_BIT == 0 || ((a[0] & 0xffff) as i32 - (b[0] & 0xffff) as i32).abs() > 1 {
                    continue;
                }
                let gaps = [0, 1].map(|i| (texel_corner(a, ka[i]) - texel_corner(b, kb[i])).abs());
                let i = if gaps[0] >= gaps[1] { 0 } else { 1 };
                if gaps[i] > 1e-3 {
                    out.push(Seam { x, z, along_x, cause: cause(pts[i].0, pts[i].1), gap: gaps[i], low: gaps[1 - i] });
                }
            }
        }
    }
    out
}

/// The whole world's texels, rows shared out among the cores.
pub fn all_texels(world: &VoxelWorld, reach: f32) -> Vec<[u32; 4]> {
    let [nx, _, nz] = world.dims();
    let threads = std::thread::available_parallelism().map_or(1, std::num::NonZero::get);
    let rows = nz.div_ceil(threads).max(1);
    let mut out = vec![[0u32; 4]; nx * nz];
    std::thread::scope(|sc| {
        for (k, chunk) in out.chunks_mut(nx * rows).enumerate() {
            sc.spawn(move || {
                let z0 = (k * rows) as i32;
                let z1 = z0 + (chunk.len() / nx) as i32;
                chunk.copy_from_slice(&texels(world, 0, z0, nx as i32, z1, reach));
            });
        }
    });
    out
}

/// The bytes of texels for the shader's two `Rg32Uint` textures: the cut's (r, g), read wherever a ray walks the
/// ramps, and the light's (b, a), read only where a ray meets the ground.
pub fn bytes(t: &[[u32; 4]]) -> (Vec<u8>, Vec<u8>) {
    let half = |k: usize| t.iter().flat_map(|c| c[k..k + 2].iter().flat_map(|v| v.to_le_bytes())).collect();
    (half(0), half(2))
}

/// A column's drawn ground as a texel holds it: its four corners' heights under its top (voxels, ≤ 0) and gradients,
/// and which diagonal it is cut along.
#[derive(Clone, Copy, Debug)]
pub struct Patch {
    /// The corners -x-z, +x-z, -x+z, +x+z: height under the top, voxels.
    pub e: [f32; 4],
    /// Their gradients, voxels a column.
    pub g: [Vec2; 4],
    /// Cut along -x+z / +x-z.
    pub bc: bool,
}

impl Patch {
    /// The patch of a texel.
    pub fn of(t: [u32; 4]) -> Self {
        let e = [0, 1, 2, 3].map(|k| -(((t[1] >> (8 * k)) & 255) as f32) / DROP_UNIT);
        let sb = |v: u32| (v as u8 as i8) as f32 / GRAD_UNIT;
        let g = [t[2], t[2] >> 16, t[3], t[3] >> 16].map(|v| Vec2::new(sb(v & 255), sb((v >> 8) & 255)));
        Self { e, g, bc: t[0] & DIAG_BC_BIT != 0 }
    }

    /// The weights of the four corners at `f` in [0, 1]^2: the triangle `f` lies in, its corners' barycentric weights.
    pub fn weights(&self, f: Vec2) -> [f32; 4] {
        let (u, w) = (f.x.clamp(0.0, 1.0), f.y.clamp(0.0, 1.0));
        match (self.bc, self.bc && u + w <= 1.0, !self.bc && u >= w) {
            (true, true, _) => [1.0 - u - w, u, w, 0.0],
            (true, false, _) => [0.0, 1.0 - w, 1.0 - u, u + w - 1.0],
            (false, _, true) => [1.0 - u, u - w, 0.0, w],
            (false, _, false) => [1.0 - w, 0.0, w - u, u],
        }
    }

    /// The height under the top at `f`, voxels (≤ 0).
    pub fn height(&self, f: Vec2) -> f32 {
        let l = self.weights(f);
        (0..4).map(|k| l[k] * self.e[k]).sum()
    }

    /// The normal the light uses at `f`: the corners' gradients blended.
    pub fn normal(&self, f: Vec2) -> Vec3 {
        let l = self.weights(f);
        let g: Vec2 = (0..4).map(|k| self.g[k] * l[k]).sum();
        Vec3::new(-g.x, 1.0, -g.y).normalize()
    }
}

/// The ramps of the map in play, as the shader has them: a texel a column ([`texels`]), kept here for what is drawn on
/// the ground. Empty (reach 0) when the ramps are off.
#[derive(Resource, Clone, Debug, Default)]
pub struct RampField {
    /// How far a plateau's edge rounds and a staircase is read as one slope, columns (`[render] ramp_reach_cols`).
    pub reach: f32,
    /// Columns along x and z.
    pub n: [usize; 2],
    /// A voxel's side, metres.
    pub voxel_m: f32,
    /// A texel a column, row by row (empty when off).
    pub texels: Vec<[u32; 4]>,
}

impl RampField {
    /// The ramps of `world` with `reach` columns (0: off, nothing computed).
    pub fn of(world: &VoxelWorld, voxel_m: f32, reach: f32) -> Self {
        let [nx, _, nz] = world.dims();
        let texels = if reach > 0.0 { all_texels(world, reach) } else { Vec::new() };
        Self { reach, n: [nx, nz], voxel_m, texels }
    }

    /// Whether the ramps are on.
    pub fn on(&self) -> bool {
        self.reach > 0.0 && !self.texels.is_empty()
    }

    /// The texels of the columns from `at`, `size` of them, written over ([`texels`] of a box after a change).
    pub fn write_box(&mut self, at: UVec2, size: UVec2, t: &[[u32; 4]]) {
        if !self.on() {
            return;
        }
        for j in 0..size.y as usize {
            for i in 0..size.x as usize {
                let (x, z) = (at.x as usize + i, at.y as usize + j);
                if x < self.n[0] && z < self.n[1] {
                    self.texels[x + self.n[0] * z] = t[i + size.x as usize * j];
                }
            }
        }
    }

    /// The column under `p` (metres), when its top is natural ground that may ramp: its top (voxels), its patch and
    /// where `p` lies in it.
    fn ramp_at(&self, p: Vec2) -> Option<(f32, Patch, Vec2)> {
        if !self.on() {
            return None;
        }
        let c = p / self.voxel_m;
        let (ix, iz) = (c.x.floor() as i64, c.y.floor() as i64);
        if ix < 0 || iz < 0 || ix >= self.n[0] as i64 || iz >= self.n[1] as i64 {
            return None;
        }
        let t = self.texels[ix as usize + self.n[0] * iz as usize];
        if t[0] & RAMPS_BIT == 0 {
            return None;
        }
        Some(((t[0] & 0xffff) as f32, Patch::of(t), c - Vec2::new(ix as f32, iz as f32)))
    }

    /// How far the drawn ground at `p` (metres) lies under its column's top, metres: 0 where the column does not ramp.
    /// What stands on a column's top ([`crate::systems::infantry::ground_y`]) is drawn this much lower.
    pub fn drop_m(&self, p: Vec2) -> f32 {
        self.ramp_at(p).map_or(0.0, |(_, d, f)| -d.height(f) * self.voxel_m)
    }

    /// How far the drawn ground at `p` (metres) lies over the blend between the columns' centres that a hull, the
    /// trees and the bushes stand on ([`VoxelMap::ground_at`]), metres: 0 where the column does not ramp.
    pub fn over_blend_m(&self, map: &VoxelMap, p: Vec2) -> f32 {
        match (self.surface_m(p), map.ground_at(p.x, p.y)) {
            (Some(s), Some(g)) => s - g.ground_m,
            _ => 0.0,
        }
    }

    /// How far to lower point `p` (metres) so what the simulation puts on a column's top (`top_m`, metres:
    /// [`crate::systems::infantry::ground_y`]) sits on the drawn ground: the drop at its foot when it is at the top,
    /// fading out over [`SIT_FADE_M`] above it; 0 where the column does not ramp.
    pub fn sit_m(&self, p: Vec3, top_m: f32) -> f32 {
        let d = self.drop_m(Vec2::new(p.x, p.z));
        if d <= 0.0 {
            return 0.0;
        }
        d * (1.0 - (p.y - top_m) / SIT_FADE_M).clamp(0.0, 1.0)
    }

    /// The normal the light uses on the drawn ground at `p` (metres): up where the column does not ramp.
    pub fn normal_at(&self, p: Vec2) -> Vec3 {
        self.ramp_at(p).map_or(Vec3::Y, |(_, d, f)| d.normal(f))
    }

    /// The drawn ground's height at `p` (metres) where its column ramps, else `None`.
    pub fn surface_m(&self, p: Vec2) -> Option<f32> {
        self.ramp_at(p).map(|(top, d, f)| (top + d.height(f)) * self.voxel_m)
    }

    /// The quads that paint a square of the ground, corner (`x`, `z`), side `cell_m`, whose top is `h` (metres),
    /// `lift_m` over it: one flat quad, or, where all of it is natural ground within a metre of `h` and some of it
    /// ramps, 2 x 2 quads lying on the drawn slope. Each quad's corners go round as the flat one's.
    pub fn cell_quads(&self, x: f32, z: f32, cell_m: f32, h: f32, lift_m: f32, mut out: impl FnMut([Vec3; 4])) {
        let flat = |out: &mut dyn FnMut([Vec3; 4])| {
            let y = h + lift_m;
            out([Vec3::new(x, y, z), Vec3::new(x + cell_m, y, z), Vec3::new(x + cell_m, y, z + cell_m), Vec3::new(x, y, z + cell_m)]);
        };
        if !self.on() {
            flat(&mut out);
            return;
        }
        // the drawn height on a 3 x 3 grid of points, a hair inside the square so each reads its own column
        let half = cell_m * 0.5;
        let inset = self.voxel_m * 0.01;
        let mut ys = [[0.0f32; 3]; 3];
        let mut ramped = false;
        for (j, row) in ys.iter_mut().enumerate() {
            for (i, y) in row.iter_mut().enumerate() {
                let px = (x + i as f32 * half).clamp(x + inset, x + cell_m - inset);
                let pz = (z + j as f32 * half).clamp(z + inset, z + cell_m - inset);
                match self.surface_m(Vec2::new(px, pz)) {
                    Some(s) if (s - h).abs() <= CELL_BAND_M => {
                        *y = s;
                        ramped |= (s - h).abs() > 1e-3;
                    }
                    _ => {
                        flat(&mut out);
                        return;
                    }
                }
            }
        }
        if !ramped {
            flat(&mut out);
            return;
        }
        for j in 0..2 {
            for i in 0..2 {
                let (x0, z0) = (x + i as f32 * half, z + j as f32 * half);
                let v = |a: usize, b: usize, px: f32, pz: f32| Vec3::new(px, ys[b][a] + lift_m, pz);
                out([v(i, j, x0, z0), v(i + 1, j, x0 + half, z0), v(i + 1, j + 1, x0 + half, z0 + half), v(i, j + 1, x0, z0 + half)]);
            }
        }
    }

    /// Whether a painted wall's face from `lo` to `hi` (metres) at `mid` is a step the ramps draw as a slope (one voxel
    /// or less, on natural ground that ramps): its paint would hang in the air, the squares beside it already lie on
    /// the slope.
    pub fn step_drawn_as_slope(&self, lo: f32, hi: f32, mid: Vec2) -> bool {
        self.on() && hi - lo <= self.voxel_m * 1.01 && self.ramp_at(mid).is_some_and(|(_, d, _)| d.e.iter().any(|&x| x < 0.0))
    }
}

/// How far from a painted square's top its drawn ground may lie and still be painted on the slope, metres.
const CELL_BAND_M: f32 = 1.0;

/// The reach in columns this run uses: `[render] ramp_reach_cols`, or `RUSTLINE_RAMPS` when set (for measuring the
/// ramps on and off on one build).
pub fn reach_of(cfg: &GameConfig) -> f32 {
    std::env::var("RUSTLINE_RAMPS").ok().and_then(|v| v.parse::<f32>().ok()).unwrap_or(cfg.render.ramp_reach_cols).max(0.0)
}

/// Props, trees and bushes as they appear, drawn on the ramps: a prop stands on its column's top
/// ([`RampField::drop_m`]), a tree's or a bush's parts on the blend of the columns' tops ([`RampField::over_blend_m`]).
#[allow(clippy::type_complexity)]
pub fn sink_new(
    ramps: Option<Res<RampField>>,
    map: Option<Res<VoxelMap>>,
    mut props: Query<&mut Transform, (With<super::props_view::PropPart>, Added<super::props_view::PropPart>, Without<ChildOf>)>,
    mut grown: Query<
        &mut Transform,
        (Without<super::props_view::PropPart>, Without<ChildOf>, Or<(Added<super::trees_view::TreePart>, Added<super::bushes_view::BushPart>)>),
    >,
) {
    let (Some(f), Some(map)) = (ramps.as_deref(), map.as_deref()) else { return };
    if !f.on() {
        return;
    }
    for mut t in &mut props {
        let p = t.translation.xz();
        t.translation.y -= f.drop_m(p);
    }
    for mut t in &mut grown {
        let p = t.translation.xz();
        t.translation.y += f.over_blend_m(map, p);
    }
}

/// [`crate::world::MapReady`], first: the ramps of the map just made, for the world's view and what stands on it.
pub fn build_field(mut commands: Commands, cfg: Res<GameConfig>, map: Res<VoxelMap>) {
    commands.insert_resource(RampField::of(&map.world, map.voxel_m, reach_of(&cfg)));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tops(rows: &[&[i32]]) -> Tops {
        let d = rows.len() as i32;
        let w = rows[0].len() as i32;
        Tops { x0: 0, z0: 0, w, d, v: rows.iter().flat_map(|r| r.iter().map(|&h| Col::Nat(h))).collect() }
    }

    #[test]
    fn a_one_voxel_step_sits_on_the_lower_top_and_a_cliff_keeps_its_wall() {
        let t = tops(&[&[5, 5, 4, 4], &[5, 5, 4, 4]]);
        assert_eq!(corner(&t, 2, 1, 4.0).0, [Some(4.0); 4]);
        let c = tops(&[&[6, 6, 4, 4], &[6, 6, 4, 4]]);
        assert_eq!(corner(&c, 2, 1, 4.0).0, [Some(6.0), Some(4.0), Some(6.0), Some(4.0)]);
    }

    #[test]
    fn a_staircase_becomes_an_even_slope() {
        // runs of four columns, each one voxel lower: the corners fall a quarter voxel a column
        let row: &[i32] = &[9, 9, 9, 9, 8, 8, 8, 8, 7, 7, 7, 7, 6, 6, 6, 6];
        let t = tops(&[row, row, row]);
        let s: Vec<f32> = (5..=8).map(|cx| corner(&t, cx, 1, 4.0).0[0].unwrap()).collect();
        assert_eq!(s, vec![7.75, 7.5, 7.25, 7.0]);
    }

    #[test]
    fn level_ground_far_from_any_step_stays_at_its_top() {
        let row: &[i32] = &[3; 12];
        let t = tops(&[row, row, row]);
        assert_eq!(corner(&t, 6, 1, 4.0).0, [Some(3.0); 4]);
    }

    #[test]
    fn a_slope_across_both_axes_sits_on_its_lowest_top() {
        // the four columns of a corner on a diagonal slope: two voxels across the diagonal, one along each side
        let t = tops(&[&[9, 8], &[8, 7]]);
        assert_eq!(corner(&t, 1, 1, 4.0).0, [Some(7.0); 4]);
    }

    #[test]
    fn the_drop_lies_on_two_triangles_and_nothing_off_the_ramps() {
        // corners -x: no drop, +x: one voxel: half way across the column, half a voxel
        let mut f = RampField { reach: 4.0, n: [2, 1], voxel_m: 0.25, texels: vec![[8 | RAMPS_BIT, 85 << 8 | 85 << 24, 0, 0], [8, 0, 0, 0]] };
        assert!((f.drop_m(Vec2::new(0.125, 0.1)) - 0.125).abs() < 1e-4);
        assert!((f.surface_m(Vec2::new(0.125, 0.1)).unwrap() - 1.875).abs() < 1e-4);
        assert_eq!(f.drop_m(Vec2::new(0.3, 0.1)), 0.0);
        f.reach = 0.0;
        assert_eq!(f.drop_m(Vec2::new(0.125, 0.1)), 0.0);
    }

    #[test]
    fn a_point_on_a_ramping_top_sits_on_the_drawn_ground_and_one_high_up_stays() {
        // a column of top 8 (2 m) whose +x corners fall a voxel: half way across, the ground is drawn 0.125 m lower
        let f = RampField { reach: 4.0, n: [2, 1], voxel_m: 0.25, texels: vec![[8 | RAMPS_BIT, 85 << 8 | 85 << 24, 0, 0], [8, 0, 0, 0]] };
        let at = |y: f32| Vec3::new(0.125, y, 0.1);
        assert!((f.sit_m(at(2.0), 2.0) - 0.125).abs() < 1e-4, "on the top: the whole drop");
        assert!((f.sit_m(at(2.0 + SIT_FADE_M * 0.5), 2.0) - 0.0625).abs() < 1e-4, "half way up the fade: half");
        assert_eq!(f.sit_m(at(2.0 + SIT_FADE_M), 2.0), 0.0, "high up: stays");
        assert_eq!(f.sit_m(Vec3::new(0.3, 2.0, 0.1), 2.0), 0.0, "off the ramps");
    }

    #[test]
    fn a_corner_that_sticks_up_is_cut_along_the_other_diagonal() {
        // three corners a voxel down, the fourth at the top: cut along the three's diagonal, one flat triangle
        let p = Patch { e: [-1.0, -1.0, -1.0, 0.0], g: [Vec2::ZERO; 4], bc: true };
        assert!((p.height(Vec2::new(0.3, 0.3)) + 1.0).abs() < 1e-6);
        assert!((p.height(Vec2::new(0.9, 0.9)) + 0.2).abs() < 1e-5);
    }

    #[test]
    fn a_painted_square_lies_on_the_slope_where_it_ramps_and_flat_elsewhere() {
        // four columns of 0.25 m, one metre square: the two on +x fall a voxel along x
        let t = [8 | RAMPS_BIT, 0, 0, 0];
        let mut texels = vec![t; 16];
        for z in 0..4 {
            texels[2 + 4 * z] = [8 | RAMPS_BIT, 43 << 8 | 43 << 24, 0, 0];
            texels[3 + 4 * z] = [8 | RAMPS_BIT, 43 | 85 << 8 | 43 << 16 | 85 << 24, 0, 0];
        }
        let f = RampField { reach: 4.0, n: [4, 4], voxel_m: 0.25, texels };
        let mut quads = Vec::new();
        f.cell_quads(0.0, 0.0, 1.0, 2.0, 0.06, |q| quads.push(q));
        assert_eq!(quads.len(), 4);
        assert!(quads.iter().flatten().all(|v| v.y <= 2.06 + 1e-4 && v.y >= 2.06 - 0.25 - 1e-3));
        assert!(quads.iter().flatten().any(|v| v.y < 2.0));
        let flat = RampField { reach: 0.0, ..f.clone() };
        let mut one = Vec::new();
        flat.cell_quads(0.0, 0.0, 1.0, 2.0, 0.06, |q| one.push(q));
        assert_eq!(one.len(), 1);
        assert!(one[0].iter().all(|v| (v.y - 2.06).abs() < 1e-5));
    }
}
