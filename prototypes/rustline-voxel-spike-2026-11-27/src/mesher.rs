// PROTOTYPE - NOT FOR PRODUCTION
// S2.5, the fallback measured (DESIGN.md section 3, "Come si misura l'altro (b)"): a greedy mesher on the CPU only.
// It counts the quads of the whole map in chunks of 32^3 voxels and times the remeshing of the chunks an explosion
// touches. Nothing is drawn: the meshes would only be rendered if the ray marching failed, and it did not (S2.4).
// A face is emitted where a solid voxel meets air; equal materials merge into one quad. Damage is ignored (the ray
// marcher darkens damaged voxels; meshes would need a vertex attribute for that, not more quads).

use serde::Deserialize;

use crate::voxel::VoxelWorld;

/// spike.toml `[mesh]`.
#[derive(Deserialize, Clone, Debug)]
pub struct MeshCfg {
    /// Chunk side in voxels (32 in DESIGN.md).
    pub chunk: usize,
    /// Bytes per vertex of a packed mesh (position, normal, material), for the memory estimate.
    pub vertex_bytes: usize,
    /// Explosion sites (x, z in metres); each is centred half a radius below the top of its column.
    pub blast_xz_m: Vec<[f32; 2]>,
    pub blast_radius_m: f32,
    /// Times each touched chunk is remeshed; the median is kept.
    pub repeats: usize,
}

/// One merged face: on axis `axis` (0 x, 1 y, 2 z), facing + (`pos`) or -, in slice `k` of the chunk, from (u, v) on
/// the other two axes (in order) with size w x h, of one material.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Quad {
    pub axis: u8,
    pub pos: bool,
    pub k: u8,
    pub u: u8,
    pub v: u8,
    pub w: u8,
    pub h: u8,
    pub mat: u8,
}

/// Materials of a chunk with one voxel of border on every side: side n + 2, index x + P * (y + P * z).
pub struct Padded {
    pub n: usize,
    pub m: Vec<u8>,
}

impl Padded {
    pub fn new(n: usize) -> Self {
        Self { n, m: vec![0; (n + 2).pow(3)] }
    }
    #[inline]
    fn at(&self, x: usize, y: usize, z: usize) -> u8 {
        let p = self.n + 2;
        self.m[x + p * (y + p * z)]
    }
}

/// Is a voxel solid for meshing: below the world counts as solid (no faces under the map), elsewhere outside is air.
#[inline]
fn solid_mat(world: &VoxelWorld, x: i32, y: i32, z: i32) -> u8 {
    if y < 0 {
        return 1;
    }
    world.get(x, y, z).0
}

/// Copies chunk (cx, cy, cz) and its border out of the world. Returns false when nothing inside it can make a face:
/// every cell round it is air, or every cell round it is one solid material, wholly inside the world.
pub fn extract(world: &VoxelWorld, n: usize, cx: usize, cy: usize, cz: usize, out: &mut Padded) -> bool {
    let o = [(cx * n) as i32, (cy * n) as i32, (cz * n) as i32];
    let b = 8i32;
    let (mut all_air, mut all_solid) = (true, true);
    let c_lo = |a: usize| (o[a] - 1).div_euclid(b);
    let c_hi = |a: usize| (o[a] + n as i32).div_euclid(b);
    for kz in c_lo(2)..=c_hi(2) {
        for ky in c_lo(1)..=c_hi(1) {
            for kx in c_lo(0)..=c_hi(0) {
                let inside = kx >= 0 && ky >= 0 && kz >= 0
                    && (kx as usize) < world.cdims[0] && (ky as usize) < world.cdims[1] && (kz as usize) < world.cdims[2];
                if !inside {
                    // Below the world is solid, the sides and the top are air.
                    if ky < 0 { all_air = false } else { all_solid = false }
                    continue;
                }
                match world.cell(world.cell_index(kx as usize, ky as usize, kz as usize)) {
                    crate::voxel::Cell::Empty(_) => all_solid = false,
                    crate::voxel::Cell::Uniform(_) => all_air = false,
                    crate::voxel::Cell::Brick(_) => {
                        all_air = false;
                        all_solid = false;
                    }
                }
            }
        }
    }
    if all_air || all_solid {
        return false;
    }
    let p = n + 2;
    for z in 0..p {
        for y in 0..p {
            for x in 0..p {
                out.m[x + p * (y + p * z)] = solid_mat(world, o[0] + x as i32 - 1, o[1] + y as i32 - 1, o[2] + z as i32 - 1);
            }
        }
    }
    true
}

/// Greedy meshing of a padded chunk: appends its quads to `out`. `mask` is scratch of n * n.
pub fn mesh_chunk(c: &Padded, mask: &mut Vec<u8>, out: &mut Vec<Quad>) {
    let n = c.n;
    mask.clear();
    mask.resize(n * n, 0);
    for axis in 0..3usize {
        // u and v are the other two axes, in order.
        let (ua, va) = ((axis + 1) % 3, (axis + 2) % 3);
        let (ua, va) = (ua.min(va), ua.max(va));
        for pos in [false, true] {
            for k in 0..n {
                // The mask of faces of slice k on this side: the material of each solid voxel whose neighbour is air.
                for v in 0..n {
                    for u in 0..n {
                        let mut p = [0usize; 3];
                        p[axis] = k + 1;
                        p[ua] = u + 1;
                        p[va] = v + 1;
                        let m = c.at(p[0], p[1], p[2]);
                        let mut q = p;
                        if pos { q[axis] += 1 } else { q[axis] -= 1 }
                        let face = m != 0 && c.at(q[0], q[1], q[2]) == 0;
                        mask[u + n * v] = if face { m } else { 0 };
                    }
                }
                // Greedy: widest run along u, then as many rows along v as match it.
                for v in 0..n {
                    let mut u = 0;
                    while u < n {
                        let m = mask[u + n * v];
                        if m == 0 {
                            u += 1;
                            continue;
                        }
                        let mut w = 1;
                        while u + w < n && mask[u + w + n * v] == m {
                            w += 1;
                        }
                        let mut h = 1;
                        'rows: while v + h < n {
                            for i in 0..w {
                                if mask[u + i + n * (v + h)] != m {
                                    break 'rows;
                                }
                            }
                            h += 1;
                        }
                        for j in 0..h {
                            for i in 0..w {
                                mask[u + i + n * (v + j)] = 0;
                            }
                        }
                        out.push(Quad { axis: axis as u8, pos, k: k as u8, u: u as u8, v: v as u8, w: w as u8, h: h as u8, mat: m });
                        u += w;
                    }
                }
            }
        }
    }
}

/// Chunks of the world along each axis.
pub fn chunk_dims(world: &VoxelWorld, n: usize) -> [usize; 3] {
    [world.dims[0].div_ceil(n), world.dims[1].div_ceil(n), world.dims[2].div_ceil(n)]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn padded(n: usize, solid: impl Fn(usize, usize, usize) -> u8) -> Padded {
        let mut c = Padded::new(n);
        let p = n + 2;
        for z in 1..=n {
            for y in 1..=n {
                for x in 1..=n {
                    c.m[x + p * (y + p * z)] = solid(x - 1, y - 1, z - 1);
                }
            }
        }
        c
    }

    fn quads(c: &Padded) -> Vec<Quad> {
        let (mut mask, mut out) = (Vec::new(), Vec::new());
        mesh_chunk(c, &mut mask, &mut out);
        out
    }

    #[test]
    fn one_voxel_six_quads() {
        let q = quads(&padded(8, |x, y, z| u8::from((x, y, z) == (3, 4, 5))));
        assert_eq!(q.len(), 6);
        assert!(q.iter().all(|q| q.w == 1 && q.h == 1 && q.mat == 1));
    }

    #[test]
    fn a_box_of_one_material_is_six_quads() {
        let q = quads(&padded(8, |x, y, z| if x < 2 && y < 3 && z < 4 { 7 } else { 0 }));
        assert_eq!(q.len(), 6);
        let area: usize = q.iter().map(|q| q.w as usize * q.h as usize).sum();
        assert_eq!(area, 2 * (2 * 3 + 3 * 4 + 2 * 4));
    }

    #[test]
    fn different_materials_do_not_merge() {
        // Two voxels side by side along x: the shared face is hidden, the other 10 faces cannot merge.
        let q = quads(&padded(8, |x, y, z| match (x, y, z) { (0, 0, 0) => 1, (1, 0, 0) => 2, _ => 0 }));
        assert_eq!(q.len(), 10);
    }

    #[test]
    fn quads_cover_every_exposed_face_once() {
        let n = 16;
        let s = |x: usize, y: usize, z: usize| -> u8 {
            let h = (x * 73 ^ y * 151 ^ z * 283).wrapping_mul(2654435761) >> 7;
            if h % 3 == 0 { 0 } else { 1 + (h % 2) as u8 }
        };
        let c = padded(n, s);
        let q = quads(&c);
        let area: usize = q.iter().map(|q| q.w as usize * q.h as usize).sum();
        let mut faces = 0;
        for z in 1..=n {
            for y in 1..=n {
                for x in 1..=n {
                    if c.at(x, y, z) == 0 { continue; }
                    for (dx, dy, dz) in [(1, 0, 0), (0, 1, 0), (0, 0, 1)] {
                        if c.at(x + dx, y + dy, z + dz) == 0 { faces += 1; }
                        if c.at(x - dx, y - dy, z - dz) == 0 { faces += 1; }
                    }
                }
            }
        }
        assert_eq!(area, faces);
        assert!(q.len() < faces, "greedy merging must save quads");
    }

    #[test]
    fn neighbour_chunks_hide_the_face_they_share() {
        let mut w = VoxelWorld::new([64, 32, 32], 64, 64);
        w.set(31, 5, 5, 4, 0);
        w.set(32, 5, 5, 4, 0);
        let (mut c, mut mask, mut out) = (Padded::new(32), Vec::new(), Vec::new());
        for cx in 0..2 {
            assert!(extract(&w, 32, cx, 0, 0, &mut c));
            mesh_chunk(&c, &mut mask, &mut out);
        }
        assert_eq!(out.len(), 10, "5 faces in each chunk, none on the shared side");
    }

    #[test]
    fn air_chunks_and_buried_chunks_are_skipped() {
        let mut w = VoxelWorld::new([32, 64, 32], 64, 64);
        let mut c = Padded::new(32);
        assert!(!extract(&w, 32, 0, 1, 0, &mut c), "all air");
        w.fill_box([0, 0, 0], [32, 64, 32], 4);
        // The world's sides are air, so even a full world has faces there; the bottom does not.
        assert!(extract(&w, 32, 0, 0, 0, &mut c));
        let mut out = Vec::new();
        mesh_chunk(&c, &mut Vec::new(), &mut out);
        assert!(out.iter().all(|q| !(q.axis == 1 && !q.pos)), "no faces under the map");
    }
}
