//! The storeys of a building (design/collapse-progressive.md, step 1 of section 10): where its slabs are, the weakest
//! layer of each storey's columns with its bearing sections, the starting capacity C0, and the lever rule that shares
//! the load above among the sections like a rigid slab on a group of piles (section 3.2).
//!
//! - Storey k runs from the bottom of slab k to the bottom of slab k + 1; the roof and whatever stands on the last slab
//!   belong to the last storey (section 3.1). A zone with fewer than two slabs has no storeys.
//! - A layer's **bearing** voxels are the built ones that stand on a built voxel (or on the foundation), as in
//!   `statics::fail`; they join side by side into **sections**. A section's capacity is `load × (1 − weak × damage /
//!   255) × load_k`, as in `statics::fail`.
//! - The **weakest layer** of a storey is the layer of its columns (from the top of its slab to the bottom of the next)
//!   with the least capacity; its capacity on the intact building is C0 (section 3.1).
//! - The **lever rule**: `P_i = W × (A_i / ΣA + e_x × x_i × A_i / I_z + e_z × z_i × A_i / I_x)`, with x_i, z_i the
//!   section's centre from the sections' centre, `I_z = Σ A_i x_i²`, `I_x = Σ A_i z_i²`, and e the offset of the load's
//!   centre from the sections' centre (section 3.2).
//!
//! Pure functions over the world and the statics tables: the tests call them directly, the worker threads will (step
//! 2).

use bevy::math::IVec3;

use super::{brickmap::VoxelWorld, collapse::Zone, statics::StaticsParams};

/// Bearing voxels of a layer joined side by side.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Section {
    /// Voxels it has.
    pub area: f32,
    /// Its centre, voxels (world x and z).
    pub cx: f32,
    /// See `cx`.
    pub cz: f32,
    /// Load it bears (`load × soundness × load_k`, summed).
    pub cap: f32,
}

/// A storey as read from the world.
#[derive(Clone, Debug, PartialEq)]
pub struct Storey {
    /// Its index, 0 at the bottom.
    pub k: usize,
    /// Its heights, `[y0, y1)` voxels: from the bottom of its slab to the bottom of the next (the zone's top for the
    /// last).
    pub y0: i32,
    /// See `y0`.
    pub y1: i32,
    /// The layer of its columns with the least capacity, and that capacity (C0 on the intact building).
    pub weak_y: i32,
    /// See `weak_y`.
    pub c0: f32,
    /// The bearing sections of that layer.
    pub sections: Vec<Section>,
    /// The weight on that layer (the layer's own and everything of the zone above it), and its centre (voxels).
    pub w: f32,
    /// See `w`.
    pub gx: f32,
    /// See `w`.
    pub gz: f32,
}

impl Storey {
    /// The highest load over capacity of its sections under the lever rule with the weight `w` (1 = at the limit).
    pub fn lever_util(&self) -> f32 {
        let mut p = Vec::with_capacity(self.sections.len());
        lever(&self.sections, self.w, self.gx, self.gz, &mut p);
        self.sections.iter().zip(&p).map(|(s, &pi)| if s.cap > 0.0 { pi / s.cap } else { f32::INFINITY }).fold(0.0, f32::max)
    }
}

/// The storeys' bands of a zone, `[y0, y1)` voxels, bottom to top (section 3.1).
///
/// ```
/// use rustline::world::{collapse::Zone, storeys::bands};
/// let z = Zone { name: "casa".into(), lo: [0, 0, 0], hi: [10, 30, 10], base: 2, slabs: vec![[2, 3], [14, 15], [26, 27]] };
/// assert_eq!(bands(&z), vec![[2, 14], [14, 30]]);
/// ```
pub fn bands(zone: &Zone) -> Vec<[i32; 2]> {
    let s = &zone.slabs;
    if s.len() < 2 {
        return Vec::new();
    }
    (0..s.len() - 1).map(|k| [s[k][0], if k + 2 < s.len() { s[k + 1][0] } else { zone.hi[1] }]).collect()
}

/// The lever rule: the share `out[i]` of the load `w`, its centre at (`gx`, `gz`), on each of `sections` under a rigid
/// slab. Negative shares are tension (the section bears nothing); the caller takes them out and shares again.
///
/// ```
/// use rustline::world::storeys::{Section, lever};
/// let s = [Section { area: 4.0, cx: 0.0, cz: 0.0, cap: 1.0 }, Section { area: 4.0, cx: 10.0, cz: 0.0, cap: 1.0 }];
/// let mut p = Vec::new();
/// lever(&s, 100.0, 7.5, 0.0, &mut p);
/// assert!((p[0] - 25.0).abs() < 1e-4 && (p[1] - 75.0).abs() < 1e-4);
/// ```
pub fn lever(sections: &[Section], w: f32, gx: f32, gz: f32, out: &mut Vec<f32>) {
    out.clear();
    let sa: f32 = sections.iter().map(|s| s.area).sum();
    if sa <= 0.0 {
        out.extend(sections.iter().map(|_| 0.0));
        return;
    }
    let sx = sections.iter().map(|s| s.area * s.cx).sum::<f32>() / sa;
    let sz = sections.iter().map(|s| s.area * s.cz).sum::<f32>() / sa;
    let iz: f32 = sections.iter().map(|s| s.area * (s.cx - sx).powi(2)).sum();
    let ix: f32 = sections.iter().map(|s| s.area * (s.cz - sz).powi(2)).sum();
    let (ex, ez) = (gx - sx, gz - sz);
    for s in sections {
        let mut k = s.area / sa;
        if iz > 1e-6 {
            k += ex * (s.cx - sx) * s.area / iz;
        }
        if ix > 1e-6 {
            k += ez * (s.cz - sz) * s.area / ix;
        }
        out.push(w * k);
    }
}

/// The storeys of `zone` read from `world` with the statics tables `p`: for each, its weakest column layer, its
/// sections and C0, and the weight on that layer. Empty for a zone without storeys.
pub fn read(world: &VoxelWorld, zone: &Zone, p: &StaticsParams) -> Vec<Storey> {
    let bands = bands(zone);
    if bands.is_empty() {
        return Vec::new();
    }
    let [x0, _, z0] = zone.lo;
    let [x1, y_top, z1] = zone.hi;
    let (nx, nz) = ((x1 - x0) as usize, (z1 - z0) as usize);
    let built = |m: u8| p.weight[m as usize] > 0.0 || p.load[m as usize] > 0.0;
    let base = zone.base;
    // The weight of each layer from the foundation up, and its moments, for the weight on a layer.
    let ny = (y_top - base).max(0) as usize;
    let mut lw = vec![(0f64, 0f64, 0f64); ny];
    for (j, slot) in lw.iter_mut().enumerate() {
        let y = base + j as i32;
        for z in z0..z1 {
            for x in x0..x1 {
                let m = world.get(x, y, z).0;
                let w = f64::from(p.weight[m as usize]);
                if w > 0.0 {
                    slot.0 += w;
                    slot.1 += w * (f64::from(x) + 0.5);
                    slot.2 += w * (f64::from(z) + 0.5);
                }
            }
        }
    }
    let mut above = vec![(0f64, 0f64, 0f64); ny + 1];
    for j in (0..ny).rev() {
        above[j] = (above[j + 1].0 + lw[j].0, above[j + 1].1 + lw[j].1, above[j + 1].2 + lw[j].2);
    }
    let wk = p.weak / 255.0;
    let mut out = Vec::with_capacity(bands.len());
    let mut mask = vec![false; nx * nz];
    let mut seen = vec![false; nx * nz];
    let mut q: Vec<usize> = Vec::new();
    for (k, &[y0, y1]) in bands.iter().enumerate() {
        // The columns: from the top of the storey's slab to the bottom of the next.
        let c0 = zone.slabs[k][1];
        let c1 = zone.slabs.get(k + 1).map_or(y1, |s| s[0]);
        let cap_of = |x: i32, y: i32, z: i32| {
            let (m, dmg) = world.get(x, y, z);
            if !built(m) || !(y == base || built(world.get(x, y - 1, z).0)) {
                return None;
            }
            Some(p.load[m as usize] * (1.0 - f32::from(dmg) * wk) * p.load_k)
        };
        let mut weak = (c0, f32::INFINITY);
        for y in c0..c1.max(c0 + 1) {
            let mut cap = 0.0;
            for z in z0..z1 {
                for x in x0..x1 {
                    cap += cap_of(x, y, z).unwrap_or(0.0);
                }
            }
            if cap < weak.1 {
                weak = (y, cap);
            }
        }
        let wy = weak.0;
        // Its sections.
        for z in 0..nz {
            for x in 0..nx {
                mask[x + nx * z] = cap_of(x0 + x as i32, wy, z0 + z as i32).is_some();
            }
        }
        seen.fill(false);
        let mut sections = Vec::new();
        for s in 0..nx * nz {
            if !mask[s] || seen[s] {
                continue;
            }
            seen[s] = true;
            q.clear();
            q.push(s);
            let (mut area, mut sx, mut sz, mut cap) = (0f32, 0f32, 0f32, 0f32);
            let mut h = 0;
            while h < q.len() {
                let j = q[h];
                h += 1;
                let (x, z) = (j % nx, j / nx);
                let at = IVec3::new(x0 + x as i32, wy, z0 + z as i32);
                area += 1.0;
                sx += at.x as f32 + 0.5;
                sz += at.z as f32 + 0.5;
                cap += cap_of(at.x, at.y, at.z).unwrap_or(0.0);
                let mut push = |n: usize| {
                    if mask[n] && !seen[n] {
                        seen[n] = true;
                        q.push(n);
                    }
                };
                if x > 0 {
                    push(j - 1);
                }
                if x + 1 < nx {
                    push(j + 1);
                }
                if z > 0 {
                    push(j - nx);
                }
                if z + 1 < nz {
                    push(j + nx);
                }
            }
            sections.push(Section { area, cx: sx / area, cz: sz / area, cap });
        }
        let a = above[(wy - base).clamp(0, ny as i32) as usize];
        let (w, gx, gz) = if a.0 > 0.0 { (a.0 as f32, (a.1 / a.0) as f32, (a.2 / a.0) as f32) } else { (0.0, 0.0, 0.0) };
        out.push(Storey { k, y0, y1, weak_y: wy, c0: weak.1, sections, w, gx, gz });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const CONC: u8 = 17;

    fn params() -> StaticsParams {
        let mut p = StaticsParams::off(0.25);
        p.weight[CONC as usize] = 1.0;
        p.load[CONC as usize] = 400.0;
        p
    }

    /// A frame 20 × 20 voxels: a foundation, then `storeys` storeys of a slab 1 voxel thick and four posts 2 × 2 at
    /// the corners, 11 voxels high; a roof slab on top.
    fn frame(storeys: i32) -> (VoxelWorld, Zone) {
        let mut w = VoxelWorld::new([24, 64, 24], 4_000).unwrap();
        let fill = |w: &mut VoxelWorld, lo: [i32; 3], hi: [i32; 3]| {
            for z in lo[2]..hi[2] {
                for y in lo[1]..hi[1] {
                    for x in lo[0]..hi[0] {
                        w.set(x, y, z, CONC, 0).unwrap();
                    }
                }
            }
        };
        fill(&mut w, [2, 0, 2], [22, 2, 22]);
        let mut slabs = Vec::new();
        for k in 0..storeys {
            let y = 2 + 12 * k;
            fill(&mut w, [2, y, 2], [22, y + 1, 22]);
            slabs.push([y, y + 1]);
            for (px, pz) in [(2, 2), (20, 2), (2, 20), (20, 20)] {
                fill(&mut w, [px, y + 1, pz], [px + 2, y + 12, pz + 2]);
            }
        }
        let top = 2 + 12 * storeys;
        fill(&mut w, [2, top, 2], [22, top + 1, 22]);
        slabs.push([top, top + 1]);
        w.commit(0);
        (w, Zone { name: "telaio".into(), lo: [2, 0, 2], hi: [22, top + 1, 22], base: 2, slabs })
    }

    #[test]
    fn a_frame_has_its_storeys_and_their_posts_bear_it() {
        let (w, z) = frame(3);
        let s = read(&w, &z, &params());
        assert_eq!(s.len(), 3);
        for st in &s {
            assert_eq!(st.sections.len(), 4, "four posts");
            assert!((st.c0 - 4.0 * 4.0 * 400.0).abs() < 1e-3, "C0 = 16 post voxels x 400: {}", st.c0);
            assert!(st.weak_y > z.slabs[st.k][1] - 1 && st.weak_y < z.slabs[st.k + 1][0]);
            assert!(st.lever_util() < 1.0, "it stands: {}", st.lever_util());
        }
        // The ground storey bears the most, every post a quarter of it.
        assert!(s[0].w > s[1].w && s[1].w > s[2].w);
        let mut p = Vec::new();
        lever(&s[0].sections, s[0].w, s[0].gx, s[0].gz, &mut p);
        for pi in &p {
            assert!((pi - s[0].w / 4.0).abs() < 1e-2 * s[0].w, "a quarter each: {pi}");
        }
    }

    #[test]
    fn a_zone_without_slabs_has_no_storeys() {
        let (w, mut z) = frame(1);
        z.slabs.truncate(1);
        assert!(read(&w, &z, &params()).is_empty());
    }

    #[test]
    fn the_lever_loads_the_row_nearest_the_centre_of_the_weight() {
        // Three rows of posts at x = 0, 4, 8; the weight over the middle row (the south row cut, as section 3.2).
        let row = |x: f32| Section { area: 3.0, cx: x, cz: 0.0, cap: 1.0 };
        let mut p = Vec::new();
        lever(&[row(0.0), row(4.0), row(8.0)], 90.0, 4.0, 0.0, &mut p);
        assert!(p.iter().all(|&v| (v - 30.0).abs() < 1e-4), "centred: equal shares {p:?}");
        // Two rows left, the weight 2 voxels beyond the nearer one: the near row takes more than all of it, the far
        // one is in tension.
        lever(&[row(0.0), row(4.0)], 90.0, 6.0, 0.0, &mut p);
        assert!(p[1] > 90.0 && p[0] < 0.0, "{p:?}");
        assert!((p[0] + p[1] - 90.0).abs() < 1e-3, "the shares add up to the weight");
    }

    #[test]
    fn a_single_section_takes_the_whole_weight() {
        let mut p = Vec::new();
        lever(&[Section { area: 9.0, cx: 3.0, cz: 3.0, cap: 1.0 }], 50.0, 7.0, 1.0, &mut p);
        assert_eq!(p, vec![50.0]);
    }
}
