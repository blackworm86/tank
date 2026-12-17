//! Gentle ground drawn as slopes (the director, 17 December 2026: smooth the ground one can drive over, keep the high
//! and steep steps stepped; evidence in production/qa/evidence/rampe-dolci/).
//!
//! Only the drawing changes: the simulation, the paths and the lines of fire keep the voxels as cubes
//! ([`crate::systems::infantry::ground_y`] is a column's top). What is drawn on the ground follows the drawn surface:
//! the men, the vehicles, the props, trees and bushes ([`RampField::drop_m`]) and the painted sight
//! ([`RampField::cell_quads`]). Where columns of natural ground step by one voxel, the top of the upper columns is drawn
//! as a slope down to the lower ones; a step of two voxels or more (a bank, a cliff, a terrace) stays a wall, and so do
//! the columns that touch water or anything built. The drawn surface never rises above a column's top voxel: it only
//! cuts into it, by at most one voxel, so a ray always meets a solid voxel first and the shader refines inside it.
//!
//! Each corner of the voxel grid gets one height, shared by the four columns round it (no cracks):
//! - a corner whose four columns step by exactly one voxel sits at the lower top;
//! - a corner on level ground sits on a line between the nearest one-voxel step up (`d_up`) and the nearest one-voxel
//!   step down (`d_down`), Euclidean distances in columns: `h - d_up / (d_up + d_down)`, faded to nothing over the last
//!   quarter of `reach`. A staircase of runs then becomes one even slope. With no step up nearby (a plateau's edge) it
//!   falls `1 - d_down / reach`. No step down within `reach`: the corner stays at the top.
//! - any other corner (a column not natural, or steps over one voxel) leaves each column's top as it is.
//!
//! The shader reads one texel a column (`Rg32Uint`): the top (r, low 16 bits; bit 16 set when the column ramps) and the
//! four corners' drops below it in 1/255 voxel (g: corner -x-z, +x-z, -x+z, +x+z, a byte each).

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

/// The top of column (x, z) + 1 when its top voxel is natural ground, else `None` (built, water, nothing, outside).
fn natural_top(world: &VoxelWorld, x: i32, z: i32) -> Option<i32> {
    let [nx, _, nz] = world.dims();
    if x < 0 || z < 0 || x >= nx as i32 || z >= nz as i32 {
        return None;
    }
    let h = world.heights()[x as usize + nx * z as usize] as i32;
    if h == 0 {
        return None;
    }
    let (m, _) = world.get(x, h - 1, z);
    (world.kind(m) == VoxelKind::Natural).then_some(h)
}

/// The tops of a box of columns, `None` where a column does not ramp.
struct Tops {
    x0: i32,
    z0: i32,
    w: i32,
    d: i32,
    v: Vec<Option<i32>>,
}

impl Tops {
    fn read(world: &VoxelWorld, x0: i32, z0: i32, x1: i32, z1: i32) -> Self {
        let (w, d) = (x1 - x0, z1 - z0);
        let mut v = Vec::with_capacity((w * d).max(0) as usize);
        for z in z0..z1 {
            for x in x0..x1 {
                v.push(natural_top(world, x, z));
            }
        }
        Self { x0, z0, w, d, v }
    }

    fn at(&self, x: i32, z: i32) -> Option<i32> {
        let (i, j) = (x - self.x0, z - self.z0);
        if i < 0 || j < 0 || i >= self.w || j >= self.d {
            return None;
        }
        self.v[(i + self.w * j) as usize]
    }
}

/// The drawn height of corner (cx, cz) (between columns cx-1..cx and cz-1..cz), voxels; `None`: each column keeps its
/// top there.
fn corner(t: &Tops, cx: i32, cz: i32, reach: f32) -> Option<f32> {
    let around = [t.at(cx - 1, cz - 1)?, t.at(cx, cz - 1)?, t.at(cx - 1, cz)?, t.at(cx, cz)?];
    let (lo, hi) = (*around.iter().min()?, *around.iter().max()?);
    match hi - lo {
        0 => {}
        1 => return Some(lo as f32),
        _ => return None,
    }
    let h = lo;
    let r = reach.ceil() as i32;
    let (mut d_up, mut d_down) = (f32::INFINITY, f32::INFINITY);
    for j in cz - r - 1..cz + r + 1 {
        for i in cx - r - 1..cx + r + 1 {
            let Some(top) = t.at(i, j) else { continue };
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
        return Some(h as f32);
    }
    // no step up nearby: a plateau's edge, rounded down over `reach` to nothing at `reach`
    if !d_up.is_finite() {
        return Some(h as f32 - (1.0 - d_down / reach).max(0.0));
    }
    // between a step up and a step down: on the line between them, fading out over the last quarter of the reach so
    // a corner just inside it meets the level ground just outside it
    let fade = ((reach - d_down) / (0.25 * reach)).clamp(0.0, 1.0);
    Some(h as f32 - d_up / (d_up + d_down).max(1e-3) * fade)
}

/// The texels of the columns x0..x1, z0..z1 (clipped to the world), row by row, for a ramp `reach` in columns.
pub fn texels(world: &VoxelWorld, x0: i32, z0: i32, x1: i32, z1: i32, reach: f32) -> Vec<[u32; 2]> {
    let r = reach.ceil() as i32 + 2;
    let tops = Tops::read(world, x0 - r, z0 - r, x1 + r, z1 + r);
    let (w, d) = (x1 - x0, z1 - z0);
    // the corners of the box once: (w + 1) x (d + 1)
    let mut corners = Vec::with_capacity(((w + 1) * (d + 1)) as usize);
    for cz in z0..=z1 {
        for cx in x0..=x1 {
            corners.push(corner(&tops, cx, cz, reach));
        }
    }
    let ci = |cx: i32, cz: i32| corners[((cx - x0) + (w + 1) * (cz - z0)) as usize];
    let mut out = Vec::with_capacity((w * d) as usize);
    for z in z0..z1 {
        for x in x0..x1 {
            let Some(h) = tops.at(x, z) else {
                out.push([0, 0]);
                continue;
            };
            let drop = |c: Option<f32>| c.map_or(0, |s| ((h as f32 - s).clamp(0.0, 1.0) * 255.0).round() as u32);
            let (a, b, c, dd) = (drop(ci(x, z)), drop(ci(x + 1, z)), drop(ci(x, z + 1)), drop(ci(x + 1, z + 1)));
            out.push([h as u32 | RAMPS_BIT, a | b << 8 | c << 16 | dd << 24]);
        }
    }
    out
}

/// The whole world's texels, rows shared out among the cores.
pub fn all_texels(world: &VoxelWorld, reach: f32) -> Vec<[u32; 2]> {
    let [nx, _, nz] = world.dims();
    let threads = std::thread::available_parallelism().map_or(1, std::num::NonZero::get);
    let rows = nz.div_ceil(threads).max(1);
    let mut out = vec![[0u32; 2]; nx * nz];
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

/// The bytes of texels for an `Rg32Uint` texture.
pub fn bytes(t: &[[u32; 2]]) -> Vec<u8> {
    t.iter().flat_map(|[a, b]| a.to_le_bytes().into_iter().chain(b.to_le_bytes())).collect()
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
    pub texels: Vec<[u32; 2]>,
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
    pub fn write_box(&mut self, at: UVec2, size: UVec2, t: &[[u32; 2]]) {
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

    /// The column under `p` (metres), when its top is natural ground that may ramp: its top (voxels), its corners'
    /// drops (voxels) and where `p` lies in it.
    fn ramp_at(&self, p: Vec2) -> Option<(f32, [f32; 4], Vec2)> {
        if !self.on() {
            return None;
        }
        let c = p / self.voxel_m;
        let (ix, iz) = (c.x.floor() as i64, c.y.floor() as i64);
        if ix < 0 || iz < 0 || ix >= self.n[0] as i64 || iz >= self.n[1] as i64 {
            return None;
        }
        let [r, g] = self.texels[ix as usize + self.n[0] * iz as usize];
        if r & RAMPS_BIT == 0 {
            return None;
        }
        let d = [g & 255, (g >> 8) & 255, (g >> 16) & 255, g >> 24].map(|b| b as f32 / 255.0);
        Some(((r & 0xffff) as f32, d, c - Vec2::new(ix as f32, iz as f32)))
    }

    /// How far the drawn ground at `p` (metres) lies under its column's top, metres: 0 where the column does not ramp.
    /// What stands on a column's top ([`crate::systems::infantry::ground_y`]) is drawn this much lower.
    pub fn drop_m(&self, p: Vec2) -> f32 {
        self.ramp_at(p).map_or(0.0, |(_, d, f)| bilinear(d, f) * self.voxel_m)
    }

    /// How far the drawn ground at `p` (metres) lies over the blend between the columns' centres that a hull, the
    /// trees and the bushes stand on ([`VoxelMap::ground_at`]), metres: 0 where the column does not ramp.
    pub fn over_blend_m(&self, map: &VoxelMap, p: Vec2) -> f32 {
        match (self.surface_m(p), map.ground_at(p.x, p.y)) {
            (Some(s), Some(g)) => s - g.ground_m,
            _ => 0.0,
        }
    }

    /// The drawn ground's height at `p` (metres) where its column ramps, else `None`.
    pub fn surface_m(&self, p: Vec2) -> Option<f32> {
        self.ramp_at(p).map(|(top, d, f)| (top - bilinear(d, f)) * self.voxel_m)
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
}

impl RampField {
    /// Whether a painted wall's face from `lo` to `hi` (metres) at `mid` is a step the ramps draw as a slope (one voxel
    /// or less, on natural ground that ramps): its paint would hang in the air, the squares beside it already lie on
    /// the slope.
    pub fn step_drawn_as_slope(&self, lo: f32, hi: f32, mid: Vec2) -> bool {
        self.on() && hi - lo <= self.voxel_m * 1.01 && self.ramp_at(mid).is_some_and(|(_, d, _)| d.iter().any(|&x| x > 0.0))
    }
}

/// How far from a painted square's top its drawn ground may lie and still be painted on the slope, metres.
const CELL_BAND_M: f32 = 1.0;

/// The bilinear drop over a column's four corner drops (-x-z, +x-z, -x+z, +x+z) at `f` in [0, 1]^2.
fn bilinear(d: [f32; 4], f: Vec2) -> f32 {
    let (u, w) = (f.x.clamp(0.0, 1.0), f.y.clamp(0.0, 1.0));
    (d[0] * (1.0 - u) + d[1] * u) * (1.0 - w) + (d[2] * (1.0 - u) + d[3] * u) * w
}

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
        Tops { x0: 0, z0: 0, w, d, v: rows.iter().flat_map(|r| r.iter().map(|&h| Some(h))).collect() }
    }

    #[test]
    fn a_one_voxel_step_sits_on_the_lower_top_and_a_cliff_keeps_its_wall() {
        let t = tops(&[&[5, 5, 4, 4], &[5, 5, 4, 4]]);
        assert_eq!(corner(&t, 2, 1, 4.0), Some(4.0));
        let c = tops(&[&[6, 6, 4, 4], &[6, 6, 4, 4]]);
        assert_eq!(corner(&c, 2, 1, 4.0), None);
    }

    #[test]
    fn a_staircase_becomes_an_even_slope() {
        // runs of four columns, each one voxel lower: the corners fall a quarter voxel a column
        let row: &[i32] = &[9, 9, 9, 9, 8, 8, 8, 8, 7, 7, 7, 7, 6, 6, 6, 6];
        let t = tops(&[row, row, row]);
        let s: Vec<f32> = (5..=8).map(|cx| corner(&t, cx, 1, 4.0).unwrap()).collect();
        assert_eq!(s, vec![7.75, 7.5, 7.25, 7.0]);
    }

    #[test]
    fn level_ground_far_from_any_step_stays_at_its_top() {
        let row: &[i32] = &[3; 12];
        let t = tops(&[row, row, row]);
        assert_eq!(corner(&t, 6, 1, 4.0), Some(3.0));
    }

    #[test]
    fn the_drop_is_bilinear_over_the_corners_and_nothing_off_the_ramps() {
        let mut f = RampField { reach: 4.0, n: [2, 1], voxel_m: 0.25, texels: vec![[8 | RAMPS_BIT, 255 << 8 | 255 << 24], [8, 0]] };
        // corners -x: no drop, +x: one voxel: half way across the column, half a voxel
        assert!((f.drop_m(Vec2::new(0.125, 0.1)) - 0.125).abs() < 1e-4);
        assert!((f.surface_m(Vec2::new(0.125, 0.1)).unwrap() - 1.875).abs() < 1e-4);
        assert_eq!(f.drop_m(Vec2::new(0.3, 0.1)), 0.0);
        f.reach = 0.0;
        assert_eq!(f.drop_m(Vec2::new(0.125, 0.1)), 0.0);
    }

    #[test]
    fn a_painted_square_lies_on_the_slope_where_it_ramps_and_flat_elsewhere() {
        // four columns of 0.25 m, one metre square: the two on +x fall a voxel along x
        let t = [8 | RAMPS_BIT, 0];
        let mut texels = vec![t; 16];
        for z in 0..4 {
            texels[2 + 4 * z] = [8 | RAMPS_BIT, 128 << 8 | 128 << 24];
            texels[3 + 4 * z] = [8 | RAMPS_BIT, 128 | 255 << 8 | 128 << 16 | 255 << 24];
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
