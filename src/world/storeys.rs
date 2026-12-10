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
//! - The **falling block** (step 3, section 4): the storeys above the one that gave way fall as one body. At every
//!   contact the storey with the lesser capacity crushes, the one below on a tie: downwards a crushed storey joins the
//!   block, upwards it stops. A crush runs over its stroke `s = h − t` (the free height less the rubble left under the
//!   slab) and takes the energy `crush_energy_k × F × s`; the block stops when that is more than it has. It leans by
//!   `ω_0 = tip_spin × a` and every crushed storey keeps `tilt_keep` of ω; a hinge turns it over its edge first; past
//!   `tilt_max_deg` it topples.
//!
//! Pure functions over the voxels and the statics tables: the tests call them directly, the worker threads through
//! `collapse::analyse`, the game (step 4) through [`Block::step`].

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
    /// Mean resistance of crushing columns over their peak (Bažant and Verdure 2007; section 4.3).
    pub crush_energy_k: f32,
    /// How much crushed concrete swells (section 4.3).
    pub bulking: f32,
    /// Shares of the crushed columns thrown out as the heap's skirt and left as dust; the rest stays under the slab.
    pub eject_frac: f32,
    /// See `eject_frac`.
    pub dust_frac: f32,
    /// Angular push at the start towards the lost side, rad/s per unit of asymmetry (S4-SOLVER.md section 8; 4.4).
    pub tip_spin: f32,
    /// Share of ω left after each crushed storey (section 4.4).
    pub tilt_keep: f32,
    /// Past this lean, degrees, the building topples as one body (section 4.4).
    pub tilt_max_deg: f32,
    /// Share of the skirt that flies off as Rapier chips, the most chips a crushed storey throws, and their speed
    /// outwards, m/s (section 4.3).
    pub spall_frac: f32,
    /// See `spall_frac`.
    pub spall_max: u32,
    /// See `spall_frac`.
    pub spall_v: f32,
    /// Storeys of the block born at most a step (section 9.1).
    pub block_births: u32,
    /// Columns the block's heap spreads at most (section 4.5).
    pub block_heap_r: i32,
    /// Rubble voxels the block pours at most a step (section 9.1).
    pub pour_per_step: usize,
    /// How long an impact's contact lasts, seconds, for its load `F = m (g + Δv / t_c)` (section 5).
    pub impact_tc_s: f32,
    /// How long an impact load stays in its zone's analysis, seconds (section 5).
    pub impact_load_s: f32,
    /// A house's bearing element is built for this many times the load it carries (production/piano-correzioni-
    /// collaudo.md A2).
    pub elem_margin: f32,
    /// An infill wall crumbles with less than this part of its weakest row left (A3).
    pub elem_keep: f32,
    /// An element with less than this part of its voxels left is gone, it carries nothing (A3).
    pub elem_gone: f32,
}

/// The load of an impact (section 5), in weight units: a body of `kg` whose speed jumped by `dv` m/s in a contact of
/// `tc` s, under gravity `g`, `kg` a weight unit being `kg_unit`: `m (g + Δv / t_c) / (kg_unit g)`.
///
/// ```
/// use rustline::world::storeys::impact_weight;
/// // A slab of 3 200 voxels (120 t) falling 2 m (7 m/s) in 0.05 s: about 12.7 times its weight (section 5).
/// let w = impact_weight(3200.0 * 37.5, 7.0, 0.05, 12.0, 37.5);
/// assert!((w / 3200.0 - 12.67).abs() < 0.01);
/// ```
pub fn impact_weight(kg: f32, dv: f32, tc: f32, g: f32, kg_unit: f32) -> f32 {
    kg * (g + dv / tc.max(1e-3)) / (kg_unit * g).max(1e-6)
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
    /// The capacity the storey had left (C), the load's weight units.
    pub cap: f32,
    /// For a hinge, how far the load's centre lies outside the outline left, voxels; 0 otherwise.
    pub off: f32,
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
    /// The weight of the storey's own voxels (its slab, its columns and walls), and the built voxels of its columns
    /// (from the top of its slab to the bottom of the next).
    pub own: f32,
    /// See `own`.
    pub col_vox: f32,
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
/// let z = Zone { name: "casa".into(), lo: [0, 0, 0], hi: [10, 30, 10], base: 2, slabs: vec![[2, 3], [14, 15], [26, 27]], plan: None };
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
    read_with(zone, p, |x, y, z| world.get(x, y, z), &[])
}

/// [`read`] over any voxels: `get(x, y, z)` gives (material, damage) at a world voxel (a zone copy on the workers);
/// `extra` are point loads (a voxel, weight units) on top of the voxels' own weight: the impact loads (section 5).
pub fn read_with(zone: &Zone, p: &StaticsParams, get: impl Fn(i32, i32, i32) -> (u8, u8), extra: &[(IVec3, f32)]) -> Vec<Storey> {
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
    let mut lc = vec![0u32; ny];
    for (j, slot) in lw.iter_mut().enumerate() {
        let y = base + j as i32;
        for z in z0..z1 {
            for x in x0..x1 {
                let m = get(x, y, z).0;
                lc[j] += u32::from(built(m));
                let w = f64::from(p.weight[m as usize]);
                if w > 0.0 {
                    slot.0 += w;
                    slot.1 += w * (f64::from(x) + 0.5);
                    slot.2 += w * (f64::from(z) + 0.5);
                }
            }
        }
    }
    for &(at, w) in extra {
        let j = at.y - base;
        if j >= 0 && (j as usize) < ny {
            let s = &mut lw[j as usize];
            let w = f64::from(w);
            s.0 += w;
            s.1 += w * (f64::from(at.x) + 0.5);
            s.2 += w * (f64::from(at.z) + 0.5);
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
        let at = |y: i32| above[(y - base).clamp(0, ny as i32) as usize].0;
        let own = (at(y0) - at(y1)) as f32;
        let col_vox = (c0..c1).map(|y| lc.get((y - base) as usize).copied().unwrap_or(0) as f32).sum();
        out.push(Storey { k, y0, y1, weak_y: wy, c0: weak.1, sections, w, gx, gz, own, col_vox });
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
    let fail = |kind, off| Some(StoreyFail { k: st.k, kind, a, dir, util, cap: c, off });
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
            return fail(StoreyKind::Full, 0.0);
        }
        if live.iter().zip(&share).all(|(s, &v)| v <= s.cap) {
            break;
        }
        rounds += 1;
        if rounds > p.storey_iter {
            return fail(StoreyKind::Full, 0.0);
        }
        let mut i = 0;
        live.retain(|s| {
            i += 1;
            share[i - 1] <= s.cap
        });
        if live.is_empty() {
            return fail(StoreyKind::Full, 0.0);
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
    if d > p.tip { fail(StoreyKind::Hinge { axis, sign }, d) } else { None }
}

// ---- The falling block (section 4) -------------------------------------------------------------------------------------

/// A storey as the falling block sees it (section 4.3).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BlockStorey {
    /// The storey, 0 at the bottom.
    pub k: usize,
    /// Its mass, kg.
    pub m: f32,
    /// Its columns' capacity, weight units (C0, or what is left for the storey that gave way).
    pub cap: f32,
    /// Its height and the free height of its columns, metres.
    pub hs: f32,
    /// See `hs`.
    pub h: f32,
    /// The rubble left under the slab once its columns are crushed, metres (section 4.3: `t_j`).
    pub t: f32,
}

/// The storeys of a zone as the block sees them, from its intact storeys `st` (bottom first): masses from `kg` a weight
/// unit, rubble from the shares of `c` (section 4.3).
pub fn block_storeys(st: &[Storey], zone: &Zone, voxel_m: f32, kg: f32, c: &StoreysCfg) -> Vec<BlockStorey> {
    let area = ((zone.hi[0] - zone.lo[0]) * (zone.hi[2] - zone.lo[2])).max(1) as f32 * voxel_m * voxel_m;
    let keep = (1.0 - c.eject_frac - c.dust_frac).max(0.0);
    st.iter()
        .map(|s| {
            let h = zone.slabs.get(s.k + 1).map_or(s.y1, |n| n[0]) - zone.slabs[s.k][1];
            let h = h.max(0) as f32 * voxel_m;
            let t = (s.col_vox * voxel_m.powi(3) * keep * c.bulking / area).min(h);
            BlockStorey { k: s.k, m: s.own * kg, cap: s.c0, hs: (s.y1 - s.y0) as f32 * voxel_m, h, t }
        })
        .collect()
}

/// The rules of the block: `[storeys]` and the physics' gravity and mass of a weight unit.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BlockRules {
    /// Gravity, m/s², and kg a weight unit.
    pub g: f32,
    /// See `g`.
    pub kg: f32,
    /// See [`StoreysCfg`].
    pub crush_energy_k: f32,
    /// See [`StoreysCfg`].
    pub tip_spin: f32,
    /// See [`StoreysCfg`].
    pub tilt_keep: f32,
    /// `tilt_max_deg` in radians.
    pub tilt_max: f32,
}

impl BlockRules {
    /// The rules of `c` with gravity `g` and `kg` a weight unit.
    pub fn new(c: &StoreysCfg, g: f32, kg: f32) -> Self {
        Self { g, kg, crush_energy_k: c.crush_energy_k, tip_spin: c.tip_spin, tilt_keep: c.tilt_keep, tilt_max: c.tilt_max_deg.to_radians() }
    }
}

/// Which way a storey crushed: the one under the front (it joins the block) or the block's lowest (it stops).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Crush {
    /// See `Crush`.
    Down,
    /// See `Crush`.
    Up,
}

/// How the block's fall ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BlockEnd {
    /// It ran out of energy on a storey it could not crush.
    Rest,
    /// Nothing was left to crush.
    Ground,
    /// It leant past `tilt_max_deg`: it topples as one body.
    Topple,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Stroke {
    k: usize,
    way: Crush,
    s: f32,
    a: f32,
    done: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Hinge {
    d0: f32,
    hc: f32,
    k: f32,
    strike: f32,
}

/// The falling block (section 4.2): its descent, speed, lean, the storeys it holds, those under it and those it left.
#[derive(Clone, Debug, PartialEq)]
pub struct Block {
    /// Intact storeys under the front, bottom first (the last is at the front).
    pub below: Vec<BlockStorey>,
    /// The block's own storeys, bottom first (the first is at the front).
    pub above: Vec<BlockStorey>,
    /// Storeys crushed downwards, packed under the block and moving with it.
    pub joined: Vec<BlockStorey>,
    /// Storeys crushed upwards and the packed ones the ground stopped: left behind.
    pub stopped: Vec<BlockStorey>,
    /// The moving mass, kg.
    pub m: f32,
    /// Descent, metres, and its speed downwards, m/s.
    pub y: f32,
    /// See `y`.
    pub v: f32,
    /// The lean, radians, its rate, rad/s, its most, and the horizontal unit direction it leans to (x, z).
    pub theta: f32,
    /// See `theta`.
    pub omega: f32,
    /// See `theta`.
    pub theta_max: f32,
    /// See `theta`.
    pub dir: [f32; 2],
    /// Seconds since it started.
    pub t: f32,
    /// The crushed storeys in order: when each stroke ended, the storey, which way.
    pub crushed: Vec<(f32, usize, Crush)>,
    /// How it ended; `None` while it falls.
    pub end: Option<BlockEnd>,
    stroke: Option<Stroke>,
    hinge: Option<Hinge>,
    rules: BlockRules,
}

impl Block {
    /// The block of a zone whose storey `fail.k` gave way: `storeys` all of the zone's (bottom first, intact), `foot`
    /// the footprint's sides (x, z metres), `voxel_m` the voxel side (for a hinge's offset).
    pub fn new(storeys: &[BlockStorey], fail: &StoreyFail, foot: [f32; 2], voxel_m: f32, rules: BlockRules) -> Self {
        let k = fail.k.min(storeys.len().saturating_sub(1));
        let mut below = storeys[..=k].to_vec();
        below[k].cap = fail.cap;
        let above = storeys[k + 1..].to_vec();
        let mut b = Self {
            m: above.iter().map(|s| s.m).sum(),
            below,
            above,
            joined: Vec::new(),
            stopped: Vec::new(),
            y: 0.0,
            v: 0.0,
            theta: 0.0,
            omega: 0.0,
            theta_max: 0.0,
            dir: fail.dir,
            t: 0.0,
            crushed: Vec::new(),
            end: None,
            stroke: None,
            hinge: None,
            rules,
        };
        match fail.kind {
            StoreyKind::Full => b.omega = rules.tip_spin * fail.a,
            StoreyKind::Hinge { axis, sign } => {
                let s = f32::from(sign);
                b.dir = if axis == 0 { [s, 0.0] } else { [0.0, s] };
                let w = if axis == 0 { foot[0] } else { foot[1] };
                let hh: f32 = b.above.iter().map(|s| s.hs).sum();
                let h_free = b.below[k].h;
                b.hinge = Some(Hinge {
                    d0: fail.off * voxel_m,
                    hc: hh / 2.0,
                    k: 3.0 * rules.g / (w * w + hh * hh).max(1e-6),
                    strike: (h_free / w.max(1e-6)).atan(),
                });
            }
        }
        if b.hinge.is_none() {
            b.next();
        }
        b
    }

    /// Every storey's mass, moving or not: it does not change.
    pub fn mass(&self) -> f32 {
        [&self.below, &self.above, &self.joined, &self.stopped].iter().flat_map(|v| v.iter()).map(|s| s.m).sum()
    }

    /// The storey being crushed and how far its stroke has gone (0 to 1), if one is.
    pub fn front(&self) -> Option<(usize, Crush, f32)> {
        self.stroke.map(|s| (s.k, s.way, if s.s > 0.0 { s.done / s.s } else { 1.0 }))
    }

    /// Picks the next storey to crush and starts its stroke, or ends the fall (section 4.3).
    fn next(&mut self) {
        let r = self.rules;
        let way = match (self.below.last(), self.above.first()) {
            (_, None) => return self.end = Some(BlockEnd::Ground),
            (Some(d), Some(u)) => {
                if d.cap <= u.cap {
                    Crush::Down
                } else {
                    Crush::Up
                }
            }
            (None, Some(_)) => {
                // On the ground: what was packed under the block stops there.
                for s in self.joined.drain(..) {
                    self.m -= s.m;
                    self.stopped.push(s);
                }
                Crush::Up
            }
        };
        if way == Crush::Up && self.above.len() < 2 {
            return self.end = Some(BlockEnd::Ground);
        }
        let j = if way == Crush::Down { *self.below.last().expect("a storey below") } else { self.above[0] };
        let s = (j.h - j.t).max(0.0);
        let (m1, v0) = match way {
            Crush::Down => {
                let m1 = self.m + j.m;
                (m1, self.v * self.m / m1.max(1e-6))
            }
            Crush::Up => (self.m - j.m, self.v),
        };
        let e = r.crush_energy_k * j.cap * r.kg * r.g * s;
        let rhs = 0.5 * m1 * v0 * v0 + m1 * r.g * s - e;
        if rhs <= 0.0 || m1 <= 0.0 {
            self.v = 0.0;
            return self.end = Some(BlockEnd::Rest);
        }
        let v1 = (2.0 * rhs / m1).sqrt();
        match way {
            Crush::Down => {
                self.below.pop();
                self.joined.push(j);
            }
            Crush::Up => {
                self.stopped.push(self.above.remove(0));
            }
        }
        self.m = m1;
        self.v = v0;
        let a = if s > 1e-6 { (v1 * v1 - v0 * v0) / (2.0 * s) } else { 0.0 };
        self.stroke = Some(Stroke { k: j.k, way, s, a, done: 0.0 });
    }

    /// One step of `dt` seconds (section 4.2): the hinge turns, the stroke runs, the block leans.
    pub fn step(&mut self, dt: f32) {
        let mut left = dt;
        while left > 0.0 && self.end.is_none() {
            if let Some(h) = self.hinge {
                let d = h.d0 * self.theta.cos() + h.hc * self.theta.sin();
                self.omega += h.k * d * left;
                self.lean(left);
                if self.theta >= h.strike {
                    // The far edge strikes the storey below: the turn stops there, and the hinge crushes.
                    self.theta = h.strike;
                    self.omega = 0.0;
                    self.hinge = None;
                    self.next();
                }
                return;
            }
            let Some(mut st) = self.stroke else {
                return;
            };
            let r = st.s - st.done;
            let ds = self.v * left + 0.5 * st.a * left * left;
            if ds < r {
                st.done += ds;
                self.y += ds;
                self.v += st.a * left;
                self.stroke = Some(st);
                self.lean(left);
                return;
            }
            // The stroke ends within the step.
            let v1 = (self.v * self.v + 2.0 * st.a * r).max(0.0).sqrt();
            let tf = if st.a.abs() > 1e-6 { (v1 - self.v) / st.a } else if self.v > 1e-6 { r / self.v } else { 0.0 };
            let tf = tf.clamp(0.0, left);
            self.y += r;
            self.v = v1;
            self.lean(tf);
            self.omega *= self.rules.tilt_keep;
            self.crushed.push((self.t, st.k, st.way));
            self.stroke = None;
            left -= tf;
            if self.end.is_none() {
                self.next();
            }
        }
    }

    fn lean(&mut self, dt: f32) {
        self.t += dt;
        self.theta += self.omega * dt;
        self.theta_max = self.theta_max.max(self.theta);
        if self.theta > self.rules.tilt_max {
            self.end = Some(BlockEnd::Topple);
        }
    }

    /// Steps of `dt` until the fall ends or `max_s` seconds go by.
    pub fn run(&mut self, dt: f32, max_s: f32) {
        while self.end.is_none() && self.t < max_s {
            let t0 = self.t;
            self.step(dt);
            if self.t <= t0 && self.end.is_none() {
                self.t += dt;
            }
        }
    }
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
        (w, Zone { name: "blocco".into(), lo: [2, 0, 2], hi: [22, 15, 22], base: 2, slabs: vec![[2, 3], [14, 15]], plan: None })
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
        (w, Zone { name: "telaio".into(), lo: [2, 0, 2], hi: [22, top + 1, 22], base: 2, slabs, plan: None })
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
    fn a_slab_dropped_on_a_storey_makes_it_give_way_one_laid_on_it_does_not() {
        // Arrange: a frame of 2 storeys whose posts bear it at about a fifth (load 200: C0 3 200), and a slab of 400
        // (20 x 20) on its roof, laid (its weight) or dropped at 7 m/s in 0.05 s (about 12.7 times it; section 5).
        let (w, z) = frame(2);
        let mut p = params();
        p.load[CONC as usize] = 200.0;
        let get = |x, y, zz| w.get(x, y, zz);
        let roof = IVec3::new(12, z.hi[1] - 1, 12);
        let slab = 400.0;
        let c0 = read(&w, &z, &p)[1].c0;
        let check_top = |load: f32| {
            let st = &read_with(&z, &p, get, &[(roof, load)])[1];
            check(st, c0, half(&z), &p)
        };
        // Act, assert
        assert_eq!(check_top(slab), None, "a slab laid on the roof: the top storey holds");
        let dropped = impact_weight(slab * 37.5, 7.0, 0.05, 12.0, 37.5);
        let f = check_top(dropped).expect("a slab dropped on the roof: the top storey gives way");
        assert_eq!(f.kind, StoreyKind::Full);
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

    // ---- The block ----

    fn rules() -> BlockRules {
        BlockRules { g: 12.0, kg: 37.5, crush_energy_k: 0.2, tip_spin: 0.15, tilt_keep: 0.5, tilt_max: 20f32.to_radians() }
    }

    /// `n` storeys like the tower's (section 4.5): 346.8 t, C0 230 400, 3 m with 2.5 m of columns, 0.53 m of rubble.
    fn tower_like(n: usize) -> Vec<BlockStorey> {
        (0..n).map(|k| BlockStorey { k, m: 346_800.0, cap: 230_400.0, hs: 3.0, h: 2.5, t: 0.53 }).collect()
    }

    fn full(k: usize, cap: f32, a: f32) -> StoreyFail {
        StoreyFail { k, kind: StoreyKind::Full, a, dir: [0.0, -1.0], util: 1.0, cap, off: 0.0 }
    }

    #[test]
    fn a_block_cut_at_mid_height_crushes_down_to_the_ground_then_up_and_keeps_its_mass() {
        // Arrange: the 6th storey of 12 cut (section 8.1, "mezzo").
        let s = tower_like(12);
        let mut b = Block::new(&s, &full(6, 0.0, 0.0), [10.0, 10.0], 0.25, rules());
        let m0 = b.mass();
        // Act
        b.run(1.0 / 60.0, 30.0);
        // Assert: down from 6 to 0 in order, then up from 7, none skipped.
        let ks: Vec<(usize, Crush)> = b.crushed.iter().map(|c| (c.1, c.2)).collect();
        for (i, k) in (0..=6).rev().enumerate() {
            assert_eq!(ks[i], (k, Crush::Down), "{ks:?}");
        }
        for (i, c) in ks[7..].iter().enumerate() {
            assert_eq!(*c, (7 + i, Crush::Up), "{ks:?}");
        }
        assert!((b.mass() - m0).abs() < 1e-3 * m0, "every storey somewhere: {} vs {m0}", b.mass());
        assert!(b.end.is_some() && b.t > 0.0 && b.y > 0.0);
        assert!(b.crushed.windows(2).all(|w| w[0].0 <= w[1].0), "in time order");
    }

    #[test]
    fn a_storey_crushed_downwards_joins_the_block_and_slows_it() {
        // Arrange: 8 storeys, the 3rd cut; the block is the 5 above it, the cut storey joins it at once.
        let s = tower_like(8);
        let mut b = Block::new(&s, &full(2, 0.0, 0.0), [10.0, 10.0], 0.25, rules());
        assert_eq!(b.joined.len(), 1);
        assert!((b.m - 6.0 * 346_800.0).abs() < 1.0, "{}", b.m);
        // Act: run the first stroke out.
        let mut v_end = 0.0;
        while b.crushed.is_empty() {
            v_end = b.v;
            b.step(1.0 / 6000.0);
        }
        // Assert: storey 1 joins, the speed drops by m / m' (6 / 7) in the inelastic hit.
        assert_eq!(b.front().map(|f| (f.0, f.1)), Some((1, Crush::Down)));
        assert!((b.m - 7.0 * 346_800.0).abs() < 1.0, "{}", b.m);
        assert!((b.v - v_end * 6.0 / 7.0).abs() < 0.02 * v_end, "{} vs {v_end}", b.v);
    }

    #[test]
    fn a_block_stops_on_a_storey_whose_crushing_takes_more_than_it_has() {
        // Columns ten times as strong: the cut storey (no capacity left) is crushed, the next one is not.
        let mut s = tower_like(4);
        for st in &mut s {
            st.cap *= 10.0;
        }
        let mut b = Block::new(&s, &full(1, 0.0, 0.0), [10.0, 10.0], 0.25, rules());
        b.run(1.0 / 60.0, 30.0);
        assert_eq!(b.end, Some(BlockEnd::Rest));
        assert_eq!(b.crushed.iter().map(|c| c.1).collect::<Vec<_>>(), vec![1]);
        assert_eq!(b.v, 0.0);
    }

    #[test]
    fn a_hinge_turns_the_block_to_its_strike_angle_then_it_comes_down() {
        // A box house of 8 m with one wall gone (section 4.4): it turns till the far edge strikes, atan(2.5 / 8).
        let s: Vec<BlockStorey> = (0..2).map(|k| BlockStorey { k, m: 100_000.0, cap: 5_000.0, hs: 3.0, h: 2.5, t: 0.2 }).collect();
        let f = StoreyFail { k: 0, kind: StoreyKind::Hinge { axis: 2, sign: 1 }, a: 0.4, dir: [0.0, 1.0], util: 0.5, cap: 2_500.0, off: 12.0 };
        let mut b = Block::new(&s, &f, [10.0, 8.0], 0.25, rules());
        b.run(1.0 / 60.0, 30.0);
        let strike = (2.5f32 / 8.0).atan();
        assert!(b.theta_max >= strike && b.theta_max < 20f32.to_radians(), "{} vs {strike}", b.theta_max.to_degrees());
        assert_eq!(b.dir, [0.0, 1.0]);
        assert_eq!(b.crushed.first().map(|c| c.1), Some(0), "the hinge storey crushes after the strike");
        assert_ne!(b.end, Some(BlockEnd::Topple));
    }

    #[test]
    fn a_narrow_block_on_a_hinge_topples() {
        // 2 m deep: the far edge strikes at atan(2.5 / 2) = 51 degrees, past tilt_max_deg.
        let s: Vec<BlockStorey> = (0..4).map(|k| BlockStorey { k, m: 50_000.0, cap: 5_000.0, hs: 3.0, h: 2.5, t: 0.2 }).collect();
        let f = StoreyFail { k: 0, kind: StoreyKind::Hinge { axis: 0, sign: -1 }, a: 0.5, dir: [-1.0, 0.0], util: 0.5, cap: 2_500.0, off: 4.0 };
        let mut b = Block::new(&s, &f, [2.0, 10.0], 0.25, rules());
        b.run(1.0 / 60.0, 30.0);
        assert_eq!(b.end, Some(BlockEnd::Topple));
        assert!(b.crushed.is_empty());
    }

    #[test]
    fn the_lean_fades_by_tilt_keep_with_every_crushed_storey() {
        let s = tower_like(6);
        let mut b = Block::new(&s, &full(0, 0.0, 0.4), [10.0, 10.0], 0.25, rules());
        assert!((b.omega - 0.06).abs() < 1e-6, "tip_spin x a");
        b.run(1.0 / 60.0, 30.0);
        let n = b.crushed.len() as i32;
        assert!((b.omega - 0.06 * 0.5f32.powi(n)).abs() < 1e-6, "{} after {n}", b.omega);
    }
}

