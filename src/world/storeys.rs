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
//! - The **storey check** (step 2, sections 3.2-3.3): the load above, raised by the dynamic factor of a sudden loss
//!   `W_d = W × (1 + (dif_sudden − 1) × (1 − C / C0))`, is shared by the lever rule; sections in tension leave the
//!   sharing, crushed ones (share over capacity) leave it too and the rest share again, at most `storey_iter` times.
//!   The storey **holds**, gives way **in full** (nothing left bears it, or what is left crushes under it), or turns on
//!   a **hinge** (what is left bears it, but the load's centre lies outside its outline by more than `statics_tip`).
//!
//! Pure functions over the voxels and the statics tables: the tests call them directly, the worker threads through
//! `collapse::analyse`.

use bevy::math::IVec3;
use serde::Deserialize;

use super::{brickmap::VoxelWorld, collapse::Zone, statics::StaticsParams};

/// `[storeys]` of config/game.toml (design/collapse-progressive.md section 7): the storey check.
#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct StoreysCfg {
    /// Rounds of the lever rule, each taking out the crushed sections (section 3.2).
    pub storey_iter: u32,
    /// Dynamic factor of a column's sudden loss, on the share of the load that passes to the others (GSA 2003, UFC
    /// 4-023-03; section 3.3).
    pub dif_sudden: f32,
}

/// How a storey gives way (section 3.2).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum StoreyKind {
    /// Nothing left bears the load: everything above comes down on the storey below.
    Full,
    /// What is left bears the load, but its centre lies outside their outline: the block turns on the outline's edge
    /// along `axis` (0 x, 2 z) on the `sign` side (+1 towards higher coordinates).
    Hinge {
        /// See `Hinge`.
        axis: u8,
        /// See `Hinge`.
        sign: i8,
    },
}

/// A storey that gives way, as the analysis finds it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StoreyFail {
    /// The storey, 0 at the bottom.
    pub k: usize,
    /// How it gives way.
    pub kind: StoreyKind,
    /// The asymmetry `a = |e| / (half the footprint's side along e)`, 0 to 1, with e the offset of the load's centre
    /// from the centre of the sections there were (section 4.4), and the unit direction of e (x, z).
    pub a: f32,
    /// See `a`.
    pub dir: [f32; 2],
    /// The load with the dynamic factor over the capacity there was: how hard the loss hit it.
    pub util: f32,
}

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
    /// Its box, world voxels (x, z), `hi` exclusive: the outline of a set of sections is the box of theirs.
    pub lo: [i32; 2],
    /// See `lo`.
    pub hi: [i32; 2],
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
/// let post = |x: f32| Section { area: 4.0, cx: x, cz: 0.0, cap: 1.0, lo: [0, 0], hi: [1, 1] };
/// let s = [post(0.0), post(10.0)];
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
    read_with(zone, p, |x, y, z| world.get(x, y, z))
}

/// [`read`] over any voxels: `get(x, y, z)` gives (material, damage) at a world voxel (a zone copy on the workers).
pub fn read_with(zone: &Zone, p: &StaticsParams, get: impl Fn(i32, i32, i32) -> (u8, u8)) -> Vec<Storey> {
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
                let m = get(x, y, z).0;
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
            let (m, dmg) = get(x, y, z);
            if !built(m) || !(y == base || built(get(x, y - 1, z).0)) {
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
            let (mut lo, mut hi) = ([i32::MAX; 2], [i32::MIN; 2]);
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
                lo = [lo[0].min(at.x), lo[1].min(at.z)];
                hi = [hi[0].max(at.x + 1), hi[1].max(at.z + 1)];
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
            sections.push(Section { area, cx: sx / area, cz: sz / area, cap, lo, hi });
        }
        let a = above[(wy - base).clamp(0, ny as i32) as usize];
        let (w, gx, gz) = if a.0 > 0.0 { (a.0 as f32, (a.1 / a.0) as f32, (a.2 / a.0) as f32) } else { (0.0, 0.0, 0.0) };
        out.push(Storey { k, y0, y1, weak_y: wy, c0: weak.1, sections, w, gx, gz });
    }
    out
}

/// The load with the dynamic factor of a sudden loss: `W × (1 + (dif − 1) × (1 − C / C0))`, the loss clamped to 0-1
/// (section 3.3). An intact storey (C = C0) bears W.
///
/// ```
/// use rustline::world::storeys::dynamic;
/// assert_eq!(dynamic(100.0, 9.0, 9.0, 2.0), 100.0);
/// assert!((dynamic(100.0, 6.0, 9.0, 2.0) - 133.333).abs() < 1e-2);
/// assert_eq!(dynamic(100.0, 0.0, 9.0, 2.0), 200.0);
/// ```
pub fn dynamic(w: f32, c: f32, c0: f32, dif: f32) -> f32 {
    let lost = if c0 > 0.0 { (1.0 - c / c0).clamp(0.0, 1.0) } else { 0.0 };
    w * (1.0 + (dif - 1.0) * lost)
}

/// The asymmetry of a load whose centre lies `e` (x, z voxels) from the centre of its sections, in a footprint of
/// half sides `half`: `|e|` over the half side along e, 0 to 1, and e's unit direction (section 4.4).
///
/// ```
/// use rustline::world::storeys::asymmetry;
/// let (a, d) = asymmetry([0.0, 8.0], [20.0, 20.0]);
/// assert!((a - 0.4).abs() < 1e-6 && d == [0.0, 1.0]);
/// assert_eq!(asymmetry([0.0, 0.0], [20.0, 20.0]).0, 0.0);
/// ```
pub fn asymmetry(e: [f32; 2], half: [f32; 2]) -> (f32, [f32; 2]) {
    let len = e[0].hypot(e[1]);
    if len < 1e-6 {
        return (0.0, [0.0, 0.0]);
    }
    let u = [e[0] / len, e[1] / len];
    let reach = |h: f32, c: f32| if c.abs() > 1e-6 { h / c.abs() } else { f32::INFINITY };
    let r = reach(half[0], u[0]).min(reach(half[1], u[1]));
    ((len / r.max(1e-6)).min(1.0), u)
}

/// The storey check of `st` (sections 3.2-3.3): `c0` its capacity on the intact building, `half` the half sides of
/// the zone's footprint (voxels), `p` the statics tables with `storey_iter`, `dif_sudden` and `tip`. `None` when it
/// holds.
pub fn check(st: &Storey, c0: f32, half: [f32; 2], p: &StaticsParams) -> Option<StoreyFail> {
    if st.w <= 0.0 {
        return None;
    }
    let c: f32 = st.sections.iter().map(|s| s.cap).sum();
    let wd = dynamic(st.w, c, c0, p.dif_sudden);
    let util = if c0 > 0.0 { wd / c0 } else { f32::INFINITY };
    let (a, dir) = if st.sections.is_empty() {
        (0.0, [0.0, 0.0])
    } else {
        let sa: f32 = st.sections.iter().map(|s| s.area).sum();
        let sx = st.sections.iter().map(|s| s.area * s.cx).sum::<f32>() / sa;
        let sz = st.sections.iter().map(|s| s.area * s.cz).sum::<f32>() / sa;
        asymmetry([st.gx - sx, st.gz - sz], half)
    };
    let fail = |kind| Some(StoreyFail { k: st.k, kind, a, dir, util });
    let mut live: Vec<Section> = st.sections.iter().copied().filter(|s| s.cap > 0.0).collect();
    let mut share = Vec::with_capacity(live.len());
    let mut rounds = 0;
    loop {
        // Sections in tension bear nothing: out, and share again.
        loop {
            lever(&live, wd, st.gx, st.gz, &mut share);
            if share.iter().all(|&v| v >= 0.0) {
                break;
            }
            let mut i = 0;
            live.retain(|_| {
                i += 1;
                share[i - 1] >= 0.0
            });
        }
        if live.is_empty() {
            return fail(StoreyKind::Full);
        }
        if live.iter().zip(&share).all(|(s, &v)| v <= s.cap) {
            break;
        }
        rounds += 1;
        if rounds > p.storey_iter {
            return fail(StoreyKind::Full);
        }
        let mut i = 0;
        live.retain(|s| {
            i += 1;
            share[i - 1] <= s.cap
        });
        if live.is_empty() {
            return fail(StoreyKind::Full);
        }
    }
    // What is left bears it: does the load's centre lie inside their outline?
    let lo = live.iter().fold([i32::MAX; 2], |m, s| [m[0].min(s.lo[0]), m[1].min(s.lo[1])]);
    let hi = live.iter().fold([i32::MIN; 2], |m, s| [m[0].max(s.hi[0]), m[1].max(s.hi[1])]);
    let out = |g: f32, l: i32, h: i32| {
        if g < l as f32 {
            (l as f32 - g, -1i8)
        } else if g > h as f32 {
            (g - h as f32, 1)
        } else {
            (0.0, 0)
        }
    };
    let (ox, oz) = (out(st.gx, lo[0], hi[0]), out(st.gz, lo[1], hi[1]));
    let (d, axis, sign) = if ox.0 >= oz.0 { (ox.0, 0, ox.1) } else { (oz.0, 2, oz.1) };
    if d > p.tip { fail(StoreyKind::Hinge { axis, sign }) } else { None }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CONC: u8 = 17;

    fn params() -> StaticsParams {
        let mut p = StaticsParams::off(0.25);
        p.weight[CONC as usize] = 1.0;
        p.load[CONC as usize] = 400.0;
        p.storey_iter = 4;
        p.dif_sudden = 2.0;
        p
    }

    fn fill(w: &mut VoxelWorld, lo: [i32; 3], hi: [i32; 3], m: u8) {
        for z in lo[2]..hi[2] {
            for y in lo[1]..hi[1] {
                for x in lo[0]..hi[0] {
                    w.set(x, y, z, m, 0).unwrap();
                }
            }
        }
    }

    /// A block 20 × 20 voxels of one storey on a foundation: a slab, two walls 2 voxels thick along x at its north and
    /// south edges, 11 voxels high, and a roof slab.
    fn two_walls() -> (VoxelWorld, Zone) {
        let mut w = VoxelWorld::new([24, 32, 24], 4_000).unwrap();
        fill(&mut w, [2, 0, 2], [22, 3, 22], CONC);
        fill(&mut w, [2, 3, 2], [22, 14, 4], CONC);
        fill(&mut w, [2, 3, 20], [22, 14, 22], CONC);
        fill(&mut w, [2, 14, 2], [22, 15, 22], CONC);
        w.commit(0);
        (w, Zone { name: "blocco".into(), lo: [2, 0, 2], hi: [22, 15, 22], base: 2, slabs: vec![[2, 3], [14, 15]] })
    }

    fn half(z: &Zone) -> [f32; 2] {
        [(z.hi[0] - z.lo[0]) as f32 / 2.0, (z.hi[2] - z.lo[2]) as f32 / 2.0]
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
        let row = |x: f32| Section { area: 3.0, cx: x, cz: 0.0, cap: 1.0, lo: [0, 0], hi: [1, 1] };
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
        lever(&[Section { area: 9.0, cx: 3.0, cz: 3.0, cap: 1.0, lo: [2, 2], hi: [5, 5] }], 50.0, 7.0, 1.0, &mut p);
        assert_eq!(p, vec![50.0]);
    }

    #[test]
    fn an_intact_frame_holds_every_storey() {
        let (w, z) = frame(3);
        for st in read(&w, &z, &params()) {
            assert_eq!(check(&st, st.c0, half(&z), &params()), None, "storey {}", st.k);
        }
    }

    #[test]
    fn a_block_with_one_wall_taken_out_turns_on_a_hinge_at_the_wall_left() {
        // Arrange: the south wall (z 20-22) gone over its whole height.
        let (mut w, z) = two_walls();
        let p = params();
        let c0 = read(&w, &z, &p)[0].c0;
        fill(&mut w, [2, 3, 20], [22, 14, 22], 0);
        w.commit(1);
        // Act
        let st = &read(&w, &z, &p)[0];
        let f = check(st, c0, half(&z), &p).expect("it gives way");
        // Assert: the north wall bears it (no crushing), but the load's centre (the roof and the wall, about z 7.3)
        // lies south of the wall's outline (z 2-4) by more than the tip: a hinge on its south edge, a about 0.43.
        assert_eq!(f.kind, StoreyKind::Hinge { axis: 2, sign: 1 });
        assert!(f.a > 0.3 && f.dir[1] > 0.99, "{f:?}");
    }

    #[test]
    fn a_frame_with_two_posts_on_one_side_gone_gives_way_in_full() {
        // Arrange: posts that bear the frame at about half their load (W / C0 = 1728 / 3200); the east posts of the
        // ground storey gone, the west ones take the whole load on their edge with the dynamic factor: 3 W / C0.
        let (mut w, z) = frame(3);
        let mut p = params();
        p.load[CONC as usize] = 200.0;
        let c0 = read(&w, &z, &p)[0].c0;
        assert_eq!(check(&read(&w, &z, &p)[0], c0, half(&z), &p), None, "intact it holds");
        for pz in [2, 20] {
            fill(&mut w, [20, 3, pz], [22, 14, pz + 2], 0);
        }
        w.commit(1);
        // Act
        let st = &read(&w, &z, &p)[0];
        let f = check(st, c0, half(&z), &p).expect("it gives way");
        // Assert
        assert_eq!(f.kind, StoreyKind::Full);
        assert!(f.dir[0] > 0.99, "towards the lost side: {f:?}");
    }

    #[test]
    fn a_storey_with_nothing_left_gives_way_in_full_with_no_asymmetry() {
        let (mut w, z) = frame(2);
        let p = params();
        let c0 = read(&w, &z, &p)[0].c0;
        fill(&mut w, [2, 3, 2], [22, 14, 22], 0);
        w.commit(1);
        let st = &read(&w, &z, &p)[0];
        assert!(st.sections.is_empty());
        let f = check(st, c0, half(&z), &p).expect("it gives way");
        assert_eq!((f.kind, f.a), (StoreyKind::Full, 0.0));
    }
}
