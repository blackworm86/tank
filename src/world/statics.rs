//! The statics of a building (P3; the voxel spike's S4.2, S4-SOLVER.md section 5): the idea of `staticsFail`
//! (js/structs.js:226 @fc9b0d0) on a dense copy of a zone, layer by layer, with the per-material tables of the values
//! file (weight, load, moment, overhang; the JS fine cell is already 25 cm, so the values are copied 1:1).
//!
//! 1. From the bottom up, what is held: a voxel on an anchor or on a held voxel, or one that reaches sideways, within
//!    its layer, a voxel standing on something within its material's overhang (8 directions, diagonals √2).
//! 2. From the top down, the loads: every held voxel weighs its weight and passes it down; one that reaches out weighs
//!    on the nearest bearing voxel with a moment `load × distance` (m). A **section** (bearing voxels of a layer joined
//!    side by side) is crushed when its load passes the sum of its capacities; a **plate** (all held voxels of a layer
//!    joined side by side) snaps when the moments of its sections pass the sum of their moment capacities. A cracked
//!    voxel bears `1 − weak × damage / 255` of its capacity. A layer **tips** when the centre of what stands on it lies
//!    outside the outline of its bearing voxels by more than `tip` voxels: every section of it fails.
//!
//! What fails: crushed sections, snapped plates, tipping layers, and voxels not held with nothing over them (a voxel
//! not held with one over it hangs, like the cut leg under its deck in the JS).
//!
//! Pure functions over slices: the worker threads run them, the tests call them directly.

use super::materials::MaterialTable;

/// The flood's state of an anchor voxel in a copy (natural ground, or an older zone's built voxel).
pub const ST_ANCHOR: u8 = 1;
/// The flood's state of a zone voxel reached from an anchor: the only voxels the statics look at.
pub const ST_HELD: u8 = 3;

/// The statics tables and rules, built once and shared with the worker threads.
#[derive(Clone, Debug, PartialEq)]
pub struct StaticsParams {
    /// Weight of a voxel, per material id.
    pub weight: Vec<f32>,
    /// Load a voxel bears, per material id.
    pub load: Vec<f32>,
    /// Moment a voxel bears, per material id.
    pub moment: Vec<f32>,
    /// How far a voxel reaches past its support, in voxels, per material id.
    pub span: Vec<f32>,
    /// Multipliers of the tables (`statics_span`, `statics_load`, `statics_moment`: the JS tuning values).
    pub span_k: f32,
    /// See `span_k`.
    pub load_k: f32,
    /// See `span_k`.
    pub moment_k: f32,
    /// How far, in voxels, the centre of a layer's load may lie outside its bearing outline (`statics_tip`).
    pub tip: f32,
    /// How much a fully cracked voxel loses of its capacities (`struct_weak`).
    pub weak: f32,
    /// Rounds of a check: fail, take out, flood again (`statics_iter`). 0: connectivity only.
    pub rounds: u32,
    /// Voxel side in metres (moments are load × metres).
    pub voxel_m: f32,
    /// The storey check's rounds of the lever rule (`storey_iter`; 0: no storey check) and the dynamic factor of a
    /// sudden loss (`dif_sudden`), from `[storeys]` (design/collapse-progressive.md section 3).
    pub storey_iter: u32,
    /// See `storey_iter`.
    pub dif_sudden: f32,
    /// Zones with storeys fall storey by storey (`storey_cut`, design/collapse-progressive.md section 6): their layers
    /// do not tip here (the storey check decides), their plates snap at the root.
    pub storey_mode: bool,
    /// A snapped plate gives way at its root only (section 6): the voxels reaching out within 1.5 of the section with
    /// the highest moment ratio fail, the sections stand. Set for a zone with storeys by the analysis.
    pub root_snap: bool,
    /// The rules of a house's elements (production/piano-correzioni-collaudo.md A2-A3), from `[storeys]`.
    pub elem: crate::world::elements::ElemRules,
}

impl StaticsParams {
    /// The tables of every material in `mats` and the rules of `[collapse]`.
    pub fn new(mats: &MaterialTable, rules: &StaticsRules, voxel_m: f32) -> Self {
        let mut p = Self::off(voxel_m);
        for i in 0..=255u8 {
            if let Some(d) = mats.get(i) {
                let i = i as usize;
                p.weight[i] = d.weight;
                p.load[i] = d.load;
                p.moment[i] = d.moment;
                p.span[i] = d.span_m / voxel_m;
            }
        }
        Self {
            span_k: rules.statics_span,
            load_k: rules.statics_load,
            moment_k: rules.statics_moment,
            tip: rules.statics_tip,
            weak: rules.struct_weak,
            rounds: rules.statics_iter,
            ..p
        }
    }

    /// No statics: every table 0, no rounds (the flood fill alone; tests start from here).
    pub fn off(voxel_m: f32) -> Self {
        Self {
            weight: vec![0.0; 256],
            load: vec![0.0; 256],
            moment: vec![0.0; 256],
            span: vec![0.0; 256],
            span_k: 1.0,
            load_k: 1.0,
            moment_k: 1.0,
            tip: 1.0,
            weak: 0.0,
            rounds: 0,
            voxel_m,
            storey_iter: 0,
            dif_sudden: 1.0,
            storey_mode: false,
            root_snap: false,
            elem: crate::world::elements::ElemRules { margin: 2.0, keep: 0.34, gone: 0.25 },
        }
    }

    /// These tables with the storey check of `[storeys]`.
    pub fn with_storeys(self, c: &super::storeys::StoreysCfg) -> Self {
        let elem = crate::world::elements::ElemRules { margin: c.elem_margin, keep: c.elem_keep, gone: c.elem_gone };
        Self { storey_iter: c.storey_iter, dif_sudden: c.dif_sudden, elem, ..self }
    }
}

/// The statics' rules of `[collapse]` (the JS tuning values), as [`StaticsParams::new`] takes them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StaticsRules {
    /// `statics_span`.
    pub statics_span: f32,
    /// `statics_load`.
    pub statics_load: f32,
    /// `statics_moment`.
    pub statics_moment: f32,
    /// `statics_tip`, voxels.
    pub statics_tip: f32,
    /// `statics_iter`.
    pub statics_iter: u32,
    /// `struct_weak`.
    pub struct_weak: f32,
}

/// How hard a zone works, from one check: the worst ratio of each rule (1 = at the limit) and how many voxels fail.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Util {
    /// Load over capacity of the worst section.
    pub crush: f32,
    /// Moment over capacity of the worst plate.
    pub moment: f32,
    /// Overhang over the material's reach, worst voxel.
    pub span: f32,
    /// How far the centre of what stands on a layer lies outside its bearing outline, over `tip` (negative: inside).
    pub tip: f32,
    /// Layers that tip.
    pub tip_layers: u32,
    /// Voxels that fail.
    pub failed: usize,
}

impl Util {
    /// The highest of the ratios: under 1 the zone stands.
    ///
    /// ```
    /// use rustline::world::statics::Util;
    /// let u = Util { crush: 0.4, moment: 0.9, span: 0.2, tip: -1.0, ..Default::default() };
    /// assert_eq!(u.worst(), 0.9);
    /// ```
    pub fn worst(&self) -> f32 {
        self.crush.max(self.moment).max(self.span).max(self.tip)
    }
}

const INF: f32 = 1e9;
const D2: f32 = std::f32::consts::SQRT_2;

/// Distances through a layer's voxels (`dist >= 0`) from those at 0, and the nearest one (`root`): two passes each
/// way of a chamfer sweep, 8 neighbours.
fn sweep(nx: usize, nz: usize, dist: &mut [f32], root: &mut [u32]) {
    for _ in 0..2 {
        for z in 0..nz {
            for x in 0..nx {
                let i = x + nx * z;
                if dist[i] <= 0.0 {
                    continue;
                }
                let (mut d, mut r) = (dist[i], root[i]);
                let mut relax = |j: usize, k: f32| {
                    if dist[j] >= 0.0 && dist[j] + k < d {
                        d = dist[j] + k;
                        r = root[j];
                    }
                };
                if x > 0 {
                    relax(i - 1, 1.0);
                }
                if z > 0 {
                    relax(i - nx, 1.0);
                    if x > 0 {
                        relax(i - nx - 1, D2);
                    }
                    if x + 1 < nx {
                        relax(i - nx + 1, D2);
                    }
                }
                dist[i] = d;
                root[i] = r;
            }
        }
        for z in (0..nz).rev() {
            for x in (0..nx).rev() {
                let i = x + nx * z;
                if dist[i] <= 0.0 {
                    continue;
                }
                let (mut d, mut r) = (dist[i], root[i]);
                let mut relax = |j: usize, k: f32| {
                    if dist[j] >= 0.0 && dist[j] + k < d {
                        d = dist[j] + k;
                        r = root[j];
                    }
                };
                if x + 1 < nx {
                    relax(i + 1, 1.0);
                }
                if z + 1 < nz {
                    relax(i + nx, 1.0);
                    if x + 1 < nx {
                        relax(i + nx + 1, D2);
                    }
                    if x > 0 {
                        relax(i + nx - 1, D2);
                    }
                }
                dist[i] = d;
                root[i] = r;
            }
        }
    }
}

/// How far `(px, pz)` lies outside the convex outline of `pts`: the largest distance past an edge (negative: inside).
/// `None` when the outline has fewer than 3 corners.
pub fn outside_hull(pts: &mut [(f32, f32)], px: f32, pz: f32) -> Option<f32> {
    pts.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
    let cross = |o: (f32, f32), a: (f32, f32), b: (f32, f32)| (a.0 - o.0) * (b.1 - o.1) - (a.1 - o.1) * (b.0 - o.0);
    let (mut lo, mut hi): (Vec<(f32, f32)>, Vec<(f32, f32)>) = (Vec::new(), Vec::new());
    for &p in pts.iter() {
        while lo.len() >= 2 && cross(lo[lo.len() - 2], lo[lo.len() - 1], p) <= 0.0 {
            lo.pop();
        }
        lo.push(p);
    }
    for &p in pts.iter().rev() {
        while hi.len() >= 2 && cross(hi[hi.len() - 2], hi[hi.len() - 1], p) <= 0.0 {
            hi.pop();
        }
        hi.push(p);
    }
    lo.pop();
    hi.pop();
    lo.extend(hi);
    if lo.len() < 3 {
        return None;
    }
    let mut out = f32::NEG_INFINITY;
    for k in 0..lo.len() {
        let (a, b) = (lo[k], lo[(k + 1) % lo.len()]);
        let len = ((b.0 - a.0).powi(2) + (b.1 - a.1).powi(2)).sqrt().max(1e-6);
        out = out.max(-cross(a, b, (px, pz)) / len);
    }
    Some(out)
}

/// One check of the statics over a copy of `n` voxels (layout `x + nx * (y + ny * z)`): `st` holds the flood's states,
/// `vox` the (material, damage) pairs. Returns the copy indices of the voxels that fail, sorted; `u` gets the ratios.
pub fn fail(n: [usize; 3], st: &[u8], vox: &[u8], p: &StaticsParams, u: &mut Util) -> Vec<u32> {
    let [nx, ny, nz] = n;
    let a = nx * nz;
    let sz = nx * ny;
    let member = |i: usize| st[i] == ST_HELD;
    let anchor = |i: usize| st[i] == ST_ANCHOR;
    // On an anchor: under it or beside it (S4-SOLVER.md section 3), never over it.
    let grounded = |i: usize, x: usize, y: usize, z: usize| {
        (y > 0 && anchor(i - nx))
            || (x > 0 && anchor(i - 1))
            || (x + 1 < nx && anchor(i + 1))
            || (z > 0 && anchor(i - sz))
            || (z + 1 < nz && anchor(i + sz))
    };
    let gi = |x: usize, y: usize, z: usize| x + nx * (y + ny * z);
    let mut held = vec![false; nx * ny * nz];
    let mut dist = vec![0f32; a];
    let mut root = vec![0u32; a];
    // 1. From the bottom up: what is held.
    for y in 0..ny {
        let (mut any, mut far) = (false, false);
        for z in 0..nz {
            for x in 0..nx {
                let (li, i) = (x + nx * z, gi(x, y, z));
                if !member(i) {
                    dist[li] = -1.0;
                    continue;
                }
                any = true;
                root[li] = li as u32;
                dist[li] = if (y > 0 && held[i - nx]) || grounded(i, x, y, z) { 0.0 } else { INF };
                far |= dist[li] > 0.0;
            }
        }
        if !any {
            continue;
        }
        // A layer where every voxel stands on something (posts, walls: most of a tower) has no distances to work out
        // (S4-SOLVER.md section 13).
        if far {
            sweep(nx, nz, &mut dist, &mut root);
        }
        for z in 0..nz {
            for x in 0..nx {
                let li = x + nx * z;
                let i = gi(x, y, z);
                if dist[li] >= 0.0 && dist[li] <= p.span[vox[2 * i] as usize] * p.span_k {
                    held[i] = true;
                }
            }
        }
    }
    // 2. From the top down: loads, sections, plates, tipping.
    let mut bad: Vec<u32> = Vec::new();
    let mut down = vec![0f32; a];
    let mut l = vec![0f32; a];
    let mut comp = vec![-1i32; a];
    let mut lc = vec![-1i32; a];
    let mut q: Vec<usize> = Vec::with_capacity(a);
    let (mut wt, mut wx, mut wz) = (0f64, 0f64, 0f64);
    let wk = p.weak / 255.0;
    let mut sections = Sections::default();
    let mut pts = Vec::new();
    for y in (0..ny).rev() {
        let (mut any, mut far) = (false, false);
        for z in 0..nz {
            for x in 0..nx {
                let (li, i) = (x + nx * z, gi(x, y, z));
                comp[li] = -1;
                if !member(i) || !held[i] {
                    dist[li] = -1.0;
                    if member(i) && !(y + 1 < ny && member(i + nx)) {
                        bad.push(i as u32);
                    }
                    continue;
                }
                any = true;
                let w = p.weight[vox[2 * i] as usize];
                l[li] = w + down[li];
                root[li] = li as u32;
                dist[li] = if (y > 0 && held[i - nx]) || grounded(i, x, y, z) { 0.0 } else { INF };
                far |= dist[li] > 0.0;
                wt += f64::from(w);
                wx += f64::from(w) * (x as f64 + 0.5);
                wz += f64::from(w) * (z as f64 + 0.5);
            }
        }
        down.fill(0.0);
        if !any {
            continue;
        }
        if far {
            sweep(nx, nz, &mut dist, &mut root);
        }
        // Sections: bearing voxels joined side by side.
        sections.clear();
        for s in 0..a {
            if dist[s] != 0.0 || comp[s] >= 0 {
                continue;
            }
            let id = sections.load.len() as i32;
            sections.at.push(s);
            q.clear();
            q.push(s);
            comp[s] = id;
            let (mut cap, mut mc, mut ld) = (0f32, 0f32, 0f32);
            let mut h = 0;
            while h < q.len() {
                let j = q[h];
                h += 1;
                let (x, z) = (j % nx, j / nx);
                let i = gi(x, y, z);
                let (m, dmg) = (vox[2 * i] as usize, f32::from(vox[2 * i + 1]));
                let sound = 1.0 - dmg * wk;
                cap += p.load[m] * sound;
                mc += p.moment[m] * sound;
                ld += l[j];
                for k in side_neighbours(j, x, z, nx, nz) {
                    if dist[k] == 0.0 && comp[k] < 0 {
                        comp[k] = id;
                        q.push(k);
                    }
                }
            }
            sections.load.push(ld);
            sections.mom.push(0.0);
            sections.cap.push(cap);
            sections.mcap.push(mc);
            sections.n.push(q.len() as f32);
        }
        // What reaches out weighs on its section.
        if far {
            for li in 0..a {
                let d = dist[li];
                if d <= 0.0 {
                    continue;
                }
                let (x, z) = (li % nx, li / nx);
                let i = gi(x, y, z);
                let reach = p.span[vox[2 * i] as usize] * p.span_k;
                if d < INF && reach > 0.0 {
                    u.span = u.span.max(d / reach);
                }
                let c = comp[root[li] as usize];
                if c < 0 || d > reach + 0.01 {
                    bad.push(i as u32);
                    continue;
                }
                sections.load[c as usize] += l[li];
                sections.mom[c as usize] += l[li] * d * p.voxel_m;
            }
        }
        // Tipping: the centre of what stands on this layer against the outline of its bearing voxels.
        let mut tip = false;
        if wt > 0.0 && !sections.load.is_empty() {
            pts.clear();
            for z in 0..nz {
                let (mut a0, mut b0) = (usize::MAX, 0);
                for x in 0..nx {
                    if dist[x + nx * z] == 0.0 {
                        a0 = a0.min(x);
                        b0 = x;
                    }
                }
                if a0 != usize::MAX {
                    let (fa, fb, fz) = (a0 as f32, (b0 + 1) as f32, z as f32);
                    pts.extend([(fa, fz), (fb, fz), (fa, fz + 1.0), (fb, fz + 1.0)]);
                }
            }
            if let Some(out) = outside_hull(&mut pts, (wx / wt) as f32, (wz / wt) as f32) {
                u.tip = u.tip.max(out / p.tip);
                if out > p.tip {
                    tip = true;
                    u.tip_layers += 1;
                }
            }
        }
        // Plates: the layer's held voxels joined side by side share the moments of all their sections. With no moment
        // in the layer there is nothing to share (and nothing to snap).
        let moments = sections.mom.iter().any(|&m| m > 0.0);
        let (mut p_mom, mut p_mc) = (Vec::new(), Vec::new());
        if moments {
            lc.fill(-1);
            for s in 0..a {
                if dist[s] < 0.0 || lc[s] >= 0 {
                    continue;
                }
                let id = p_mom.len() as i32;
                q.clear();
                q.push(s);
                lc[s] = id;
                let mut h = 0;
                while h < q.len() {
                    let j = q[h];
                    h += 1;
                    for k in side_neighbours(j, j % nx, j / nx, nx, nz) {
                        if dist[k] >= 0.0 && lc[k] < 0 {
                            lc[k] = id;
                            q.push(k);
                        }
                    }
                }
                p_mom.push(0f32);
                p_mc.push(0f32);
            }
            for c in 0..sections.load.len() {
                let pl = lc[sections.at[c]] as usize;
                p_mom[pl] += sections.mom[c];
                p_mc[pl] += sections.mcap[c];
            }
        }
        // A snapped plate at its root (section 6): the voxels reaching out next to its worst section fail, it stands.
        if moments && p.root_snap {
            let mut snapped_at = vec![-1i32; p_mom.len()];
            let mut best = vec![0f32; p_mom.len()];
            for c in 0..sections.load.len() {
                let pl = lc[sections.at[c]] as usize;
                if p_mom[pl] <= p_mc[pl] * p.moment_k {
                    continue;
                }
                let r = sections.mom[c] / (sections.mcap[c] * p.moment_k).max(1e-6);
                if sections.mom[c] > 0.0 && r > best[pl] {
                    best[pl] = r;
                    snapped_at[pl] = c as i32;
                }
            }
            for li in 0..a {
                let d = dist[li];
                if d <= 0.0 || d > 1.5 {
                    continue;
                }
                let c = comp[root[li] as usize];
                if c >= 0 && lc[li] >= 0 && snapped_at[lc[li] as usize] == c {
                    let (x, z) = (li % nx, li / nx);
                    bad.push(gi(x, y, z) as u32);
                }
            }
        }
        // Each section holds or fails; what holds passes its load down, shared evenly.
        for c in 0..sections.load.len() {
            let crush = if sections.cap[c] > 0.0 { sections.load[c] / (sections.cap[c] * p.load_k) } else { INF };
            let mom = if moments {
                let pl = lc[sections.at[c]] as usize;
                if p_mom[pl] > 0.0 { p_mom[pl] / (p_mc[pl] * p.moment_k).max(1e-6) } else { 0.0 }
            } else {
                0.0
            };
            u.crush = u.crush.max(crush);
            u.moment = u.moment.max(mom);
            let fails = tip || crush > 1.0 || (mom > 1.0 && !p.root_snap);
            sections.load[c] = if fails { -1.0 } else { sections.load[c] / sections.n[c] };
        }
        for li in 0..a {
            if dist[li] != 0.0 {
                continue;
            }
            let (x, z) = (li % nx, li / nx);
            let i = gi(x, y, z);
            let per = sections.load[comp[li] as usize];
            if per < 0.0 {
                bad.push(i as u32);
                continue;
            }
            if y > 0 && held[i - nx] {
                down[li] += per;
            }
        }
    }
    bad.sort_unstable();
    bad.dedup();
    u.failed = bad.len();
    bad
}

/// The sections of one layer, column by column (reused from layer to layer).
#[derive(Default)]
struct Sections {
    /// Load on it; then, once checked, the load each voxel passes down (−1: it fails).
    load: Vec<f32>,
    /// Moment from what reaches out to it.
    mom: Vec<f32>,
    /// Load and moment it bears.
    cap: Vec<f32>,
    mcap: Vec<f32>,
    /// Voxels in it, and its first voxel (layer index).
    n: Vec<f32>,
    at: Vec<usize>,
}

impl Sections {
    fn clear(&mut self) {
        self.load.clear();
        self.mom.clear();
        self.cap.clear();
        self.mcap.clear();
        self.n.clear();
        self.at.clear();
    }
}

/// The up-to-four side neighbours of layer index `j` = (x, z).
fn side_neighbours(j: usize, x: usize, z: usize, nx: usize, nz: usize) -> impl Iterator<Item = usize> {
    [
        (x > 0).then(|| j - 1),
        (x + 1 < nx).then(|| j + 1),
        (z > 0).then(|| j - nx),
        (z + 1 < nz).then(|| j + nx),
    ]
    .into_iter()
    .flatten()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A tiny world for the rules: its size, states and (material, damage), with a helper to fill boxes.
    struct Box3 {
        n: [usize; 3],
        st: Vec<u8>,
        vox: Vec<u8>,
    }

    /// Any natural id is an anchor; two built ones with the values file's tables.
    const GROUND: u8 = 1;
    const CONC: u8 = 17;
    const WOOD: u8 = 21;

    impl Box3 {
        /// Ground (anchors) in the bottom layer only.
        fn new(n: [usize; 3]) -> Self {
            let len = n[0] * n[1] * n[2];
            let mut b = Self { n, st: vec![0; len], vox: vec![0; 2 * len] };
            b.fill([0, 0, 0], [n[0], 1, n[2]], GROUND);
            b
        }
        fn i(&self, x: usize, y: usize, z: usize) -> usize {
            x + self.n[0] * (y + self.n[1] * z)
        }
        fn fill(&mut self, lo: [usize; 3], hi: [usize; 3], m: u8) {
            for z in lo[2]..hi[2] {
                for y in lo[1]..hi[1] {
                    for x in lo[0]..hi[0] {
                        let i = self.i(x, y, z);
                        self.vox[2 * i] = m;
                        self.vox[2 * i + 1] = 0;
                        self.st[i] = if m == 0 { 0 } else if m < 16 { ST_ANCHOR } else { ST_HELD };
                    }
                }
            }
        }
        fn run(&self, p: &StaticsParams) -> (Vec<u32>, Util) {
            let mut u = Util::default();
            (fail(self.n, &self.st, &self.vox, p, &mut u), u)
        }
    }

    /// CONC: weight 1, load 400, moment 150, overhang 6 m = 24 voxels; WOOD: 0.35, 80, 130, 3 m = 12 voxels
    /// (config/game.toml, from js/structs.js @fc9b0d0); the JS rules (tip 1.2 voxels, weak 0.8).
    fn params() -> StaticsParams {
        let mut p = StaticsParams::off(0.25);
        for (id, w, c, m, s) in [(CONC, 1.0, 400.0, 150.0, 24.0), (WOOD, 0.35, 80.0, 130.0, 12.0)] {
            p.weight[id as usize] = w;
            p.load[id as usize] = c;
            p.moment[id as usize] = m;
            p.span[id as usize] = s;
        }
        (p.tip, p.weak, p.rounds) = (1.2, 0.8, 3);
        p
    }

    #[test]
    fn a_beam_on_two_supports_holds() {
        // Two concrete posts 2 x 2, 8 high, 30 apart, and a beam 2 x 2 from one to the other: each half within 24.
        let mut b = Box3::new([40, 12, 4]);
        b.fill([2, 1, 1], [4, 9, 3], CONC);
        b.fill([34, 1, 1], [36, 9, 3], CONC);
        b.fill([2, 9, 1], [36, 11, 3], CONC);
        let (bad, u) = b.run(&params());
        assert!(bad.is_empty(), "{} voxels fail, {u:?}", bad.len());
        assert!(u.worst() < 1.0, "{u:?}");
    }

    #[test]
    fn a_slab_past_its_overhang_gives_way() {
        // A post and a wooden deck reaching 14 voxels out on both sides: wood reaches 12, so 2 a side go.
        let mut b = Box3::new([31, 10, 3]);
        b.fill([14, 1, 1], [16, 6, 2], CONC);
        b.fill([0, 6, 1], [30, 7, 2], WOOD);
        let (bad, u) = b.run(&params());
        let xs: Vec<usize> = bad.iter().map(|&i| i as usize % 31).collect();
        assert_eq!(xs, vec![0, 1, 28, 29], "only the voxels past the reach go");
        assert!((u.span - 1.0).abs() < 1e-6, "the farthest held voxel is at the reach: {u:?}");
    }

    #[test]
    fn an_overloaded_post_is_crushed() {
        // A wooden post 1 x 1 (bears 80) under a concrete slab of 10 x 10 x 1 = 100 of weight.
        let mut b = Box3::new([12, 8, 12]);
        b.fill([5, 1, 5], [6, 5, 6], WOOD);
        b.fill([1, 5, 1], [11, 6, 11], CONC);
        let (bad, u) = b.run(&params());
        assert!(u.crush > 1.0, "{u:?}");
        assert!(bad.contains(&(b.i(5, 4, 5) as u32)), "the post's top gives way");
        // A concrete post of 2 x 2 bears it.
        let mut b = Box3::new([12, 8, 12]);
        b.fill([5, 1, 5], [7, 5, 7], CONC);
        b.fill([1, 5, 1], [11, 6, 11], CONC);
        let (bad, u) = b.run(&params());
        assert!(bad.is_empty() && u.crush < 1.0, "{u:?}");
    }

    #[test]
    fn a_cracked_voxel_bears_less() {
        // A wooden post 1 x 1 holding a concrete slab of 7 x 10 = 70 (bears 80): whole it holds; one voxel cracked to
        // 200/255 bears 80 x (1 - 0.8 x 200/255) = 30 and gives way.
        let mut b = Box3::new([12, 8, 14]);
        b.fill([5, 1, 5], [6, 5, 6], WOOD);
        b.fill([2, 5, 1], [9, 6, 11], CONC);
        let (bad, u) = b.run(&params());
        assert!(bad.is_empty() && u.crush < 1.0, "70 of 80: holds, {u:?}");
        let i = b.i(5, 3, 5);
        b.vox[2 * i + 1] = 200;
        let (bad, u) = b.run(&params());
        assert!(u.crush > 1.0 && bad.contains(&(i as u32)), "cracked, {u:?}");
    }

    #[test]
    fn a_snapped_plate_gives_way_at_its_root_with_root_snap_and_whole_without() {
        // Arrange: a post 2 x 2 and a concrete deck 20 wide reaching 20 voxels out on one side, within the reach:
        // the moment, 20 x 0.25 x (1 + ... + 20) = 1050, passes the post's 4 x 150 = 600.
        let mut b = Box3::new([26, 10, 22]);
        b.fill([1, 1, 1], [3, 6, 3], CONC);
        b.fill([1, 6, 1], [23, 7, 21], CONC);
        let mut p = params();
        p.tip = f32::INFINITY;
        // Act, assert: without the root rule the post's top section fails with the plate.
        let (bad, u) = b.run(&p);
        assert!(u.moment > 1.0, "{u:?}");
        assert!(bad.contains(&(b.i(1, 6, 1) as u32)), "the section over the post fails with the plate");
        // With it the post stands and the deck breaks off next to it (design/collapse-progressive.md section 6).
        p.root_snap = true;
        let (bad, _) = b.run(&p);
        assert!(!bad.is_empty(), "the deck snaps");
        assert!(!bad.contains(&(b.i(1, 6, 1) as u32)), "the section over the post stands");
        assert!(bad.contains(&(b.i(3, 6, 1) as u32)), "the deck next to the post snaps");
        // The rest of the deck within its reach does not fail: it is cut off, and falls whole at the next flood. (The
        // far corner, past the reach of 24, fails by the overhang rule as before.)
        for (x, z) in [(12, 1), (12, 10), (20, 5)] {
            assert!(!bad.contains(&(b.i(x, 6, z) as u32)), "({x}, 6, {z}) is cut off, not failed");
        }
    }

    #[test]
    fn a_centre_outside_the_support_tips() {
        // A post 2 x 2 holding up a slab that reaches 10 voxels out on one side only (within the reach): the centre of
        // the slab lies far outside the post's outline.
        let mut b = Box3::new([20, 10, 4]);
        b.fill([2, 1, 1], [4, 6, 3], CONC);
        b.fill([2, 6, 1], [14, 7, 3], CONC);
        let (bad, u) = b.run(&params());
        assert!(u.tip > 1.0 && u.tip_layers > 0, "{u:?}");
        assert!(bad.contains(&(b.i(2, 5, 1) as u32)), "the post's top layer fails");
        // Centred on its post it stands.
        let mut b = Box3::new([20, 10, 4]);
        b.fill([8, 1, 1], [10, 6, 3], CONC);
        b.fill([6, 6, 1], [12, 7, 3], CONC);
        let (bad, u) = b.run(&params());
        assert!(bad.is_empty() && u.tip < 1.0, "{u:?}");
    }

    #[test]
    fn a_voxel_not_held_hangs_under_one_that_is() {
        // A deck on two posts; under its middle a short leg that stands on nothing: not held, but the deck over it holds
        // it (the cut leg under its deck in the JS).
        let mut b = Box3::new([20, 10, 3]);
        b.fill([1, 1, 1], [2, 8, 2], CONC);
        b.fill([15, 1, 1], [16, 8, 2], CONC);
        b.fill([1, 8, 1], [16, 9, 2], CONC);
        b.fill([8, 5, 1], [9, 8, 2], CONC);
        let (bad, _) = b.run(&params());
        assert!(bad.is_empty(), "the leg hangs: {bad:?}");
    }

    #[test]
    fn the_hull_distance_is_signed_and_needs_three_corners() {
        let mut sq = vec![(0.0, 0.0), (4.0, 0.0), (0.0, 4.0), (4.0, 4.0)];
        assert!(outside_hull(&mut sq.clone(), 2.0, 2.0).unwrap() < 0.0);
        assert!((outside_hull(&mut sq, 7.0, 2.0).unwrap() - 3.0).abs() < 1e-4);
        assert!(outside_hull(&mut [(0.0, 0.0), (1.0, 0.0)], 5.0, 5.0).is_none());
    }
}
