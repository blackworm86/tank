// PROTOTYPE - NOT FOR PRODUCTION
// S4.2, the statics of a zone (S4-SOLVER.md section 5): the idea of staticsFail (js/structs.js:226 @fc9b0d0) on the
// dense copy of S4.1, layer by layer, with the tables of DESIGN.md section 9 (values per cell copied 1:1: the JS
// fine cell is already 25 cm).
// 1. From the bottom up, what is held: a voxel on an anchor or on a held voxel, or one that reaches sideways, within
//    its layer, a voxel standing on something within its material's overhang (8 directions, diagonals sqrt 2).
// 2. From the top down, the loads: every held voxel weighs P and passes it down; one that reaches out weighs on the
//    nearest bearing voxel with a moment load x distance (m). A section (bearing voxels of a layer joined side by
//    side) is crushed when its load passes the sum of its C; a plate (all held voxels of a layer joined side by
//    side) snaps when the moments of its sections pass the sum of their M; a cracked voxel bears 1 - weak x dmg/255.
//    A layer tips when the centre of what stands on it lies outside the outline of its bearing voxels by more than
//    `tip` voxels: every section of it fails.
// What fails: crushed sections, snapped plates, tipping layers, and voxels not held with nothing over them (a
// voxel not held with one over it hangs, like the cut leg under its deck in the JS).

use crate::materials::MaterialTable;

/// States shared with collapse.rs: what the flood fill left in the copy.
pub const ST_ANCHOR: u8 = 1;
/// A zone voxel the flood reached from an anchor: the only ones the statics look at.
pub const ST_HELD: u8 = 3;

/// The statics tables and rules, built once and shared with the worker threads.
pub struct StaticsParams {
    /// Per material id: weight, load, moment, overhang in voxels.
    pub w: Vec<f32>,
    pub c: Vec<f32>,
    pub m: Vec<f32>,
    pub s: Vec<f32>,
    /// statics_span, statics_load, statics_moment (JS tune values), statics_tip in voxels, struct_weak.
    pub span: f32,
    pub load: f32,
    pub moment: f32,
    pub tip: f32,
    pub weak: f32,
    /// Rounds a check: fail, take out, flood again (statics_iter). 0 = connectivity only (S4.1).
    pub iter: u32,
    /// Voxel side in metres (moments are load x metres).
    pub vm: f32,
}

impl StaticsParams {
    #[allow(clippy::too_many_arguments)]
    pub fn new(mats: &MaterialTable, span: f32, load: f32, moment: f32, tip: f32, weak: f32, iter: u32, vm: f32) -> Self {
        let mut p = Self::off();
        for i in 0..256 {
            if let Some(d) = mats.get(i as u8) {
                p.w[i] = d.weight;
                p.c[i] = d.load;
                p.m[i] = d.moment;
                p.s[i] = d.span_m / vm;
            }
        }
        Self { span, load, moment, tip, weak, iter, vm, ..p }
    }

    /// No statics: the flood fill alone (S4.1, and the connectivity tests).
    pub fn off() -> Self {
        Self {
            w: vec![0.0; 256],
            c: vec![0.0; 256],
            m: vec![0.0; 256],
            s: vec![0.0; 256],
            span: 1.0,
            load: 1.0,
            moment: 1.0,
            tip: 1.2,
            weak: 0.8,
            iter: 0,
            vm: 0.25,
        }
    }
}

/// How hard a zone works, from one check: the worst ratio of each rule (1 = at the limit) and how many voxels fail.
#[derive(Clone, Copy, Debug, Default)]
pub struct Util {
    /// Load over capacity of the worst section.
    pub crush: f32,
    /// Moment over capacity of the worst plate.
    pub moment: f32,
    /// Overhang over the material's reach, worst voxel.
    pub span: f32,
    /// How far the centre of what stands on a layer lies outside its bearing outline, over `tip` (negative: inside).
    pub tip: f32,
    /// Layer (copy y) of the worst section and of the worst plate.
    pub crush_y: usize,
    pub moment_y: usize,
    pub tip_layers: u32,
    pub failed: usize,
}

impl Util {
    /// The highest of the ratios: under 1 the zone stands.
    pub fn worst(&self) -> f32 {
        self.crush.max(self.moment).max(self.span).max(self.tip)
    }
}

const INF: f32 = 1e9;
const D2: f32 = std::f32::consts::SQRT_2;

/// Distances through a layer's voxels (dist >= 0) from those at 0, and the nearest one (root): two passes each way.
fn sweep(nx: usize, nz: usize, dist: &mut [f32], root: &mut [u32]) {
    for _ in 0..2 {
        for z in 0..nz {
            for x in 0..nx {
                let i = x + nx * z;
                if dist[i] <= 0.0 {
                    continue;
                }
                let (mut d, mut r) = (dist[i], root[i]);
                let mut try_ = |j: usize, k: f32| {
                    if dist[j] >= 0.0 && dist[j] + k < d {
                        d = dist[j] + k;
                        r = root[j];
                    }
                };
                if x > 0 {
                    try_(i - 1, 1.0);
                }
                if z > 0 {
                    let j = i - nx;
                    try_(j, 1.0);
                    if x > 0 {
                        try_(j - 1, D2);
                    }
                    if x + 1 < nx {
                        try_(j + 1, D2);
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
                let mut try_ = |j: usize, k: f32| {
                    if dist[j] >= 0.0 && dist[j] + k < d {
                        d = dist[j] + k;
                        r = root[j];
                    }
                };
                if x + 1 < nx {
                    try_(i + 1, 1.0);
                }
                if z + 1 < nz {
                    let j = i + nx;
                    try_(j, 1.0);
                    if x + 1 < nx {
                        try_(j + 1, D2);
                    }
                    if x > 0 {
                        try_(j - 1, D2);
                    }
                }
                dist[i] = d;
                root[i] = r;
            }
        }
    }
}

/// How far (px, pz) lies outside the convex outline of pts, the largest distance past an edge (negative: inside);
/// None when the outline has under 3 corners.
fn outside_hull(pts: &mut [(f32, f32)], px: f32, pz: f32) -> Option<f32> {
    pts.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
    let cr = |o: (f32, f32), a: (f32, f32), b: (f32, f32)| (a.0 - o.0) * (b.1 - o.1) - (a.1 - o.1) * (b.0 - o.0);
    let (mut lo, mut hi): (Vec<(f32, f32)>, Vec<(f32, f32)>) = (Vec::new(), Vec::new());
    for &p in pts.iter() {
        while lo.len() >= 2 && cr(lo[lo.len() - 2], lo[lo.len() - 1], p) <= 0.0 {
            lo.pop();
        }
        lo.push(p);
    }
    for &p in pts.iter().rev() {
        while hi.len() >= 2 && cr(hi[hi.len() - 2], hi[hi.len() - 1], p) <= 0.0 {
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
        out = out.max(-cr(a, b, (px, pz)) / len);
    }
    Some(out)
}

/// One check of the statics over a copy (layout x + nx * (y + ny * z)): `st` holds the flood's states, `vox` the
/// (material, damage) pairs. Returns the copy indices of the voxels that fail; `u` gets the ratios.
pub fn fail(n: [usize; 3], st: &[u8], vox: &[u8], p: &StaticsParams, u: &mut Util) -> Vec<u32> {
    let [nx, ny, nz] = n;
    let a = nx * nz;
    let sz = nx * ny;
    let member = |i: usize| st[i] == ST_HELD;
    let anchor = |i: usize| st[i] == ST_ANCHOR;
    // On an anchor: under it or beside it (S4-SOLVER.md section 3).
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
        // S4-SOLVER.md section 13 lever: a layer where every voxel stands on something (posts, walls: most of a
        // tower) has no distances to work out.
        if far {
            sweep(nx, nz, &mut dist, &mut root);
        }
        for z in 0..nz {
            for x in 0..nx {
                let li = x + nx * z;
                let i = gi(x, y, z);
                if dist[li] >= 0.0 && dist[li] <= p.s[vox[2 * i] as usize] * p.span {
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
                let w = p.w[vox[2 * i] as usize];
                l[li] = w + down[li];
                root[li] = li as u32;
                dist[li] = if (y > 0 && held[i - nx]) || grounded(i, x, y, z) { 0.0 } else { INF };
                far |= dist[li] > 0.0;
                wt += w as f64;
                wx += w as f64 * (x as f64 + 0.5);
                wz += w as f64 * (z as f64 + 0.5);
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
        let (mut c_load, mut c_mom, mut c_cap, mut c_mc, mut c_n, mut c_at) = (vec![], vec![], vec![], vec![], vec![], vec![]);
        for s in 0..a {
            if dist[s] != 0.0 || comp[s] >= 0 {
                continue;
            }
            let id = c_load.len() as i32;
            c_at.push(s);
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
                let (m, dmg) = (vox[2 * i] as usize, vox[2 * i + 1] as f32);
                let sound = 1.0 - dmg * wk;
                cap += p.c[m] * sound;
                mc += p.m[m] * sound;
                ld += l[j];
                let mut push = |k: usize| {
                    if dist[k] == 0.0 && comp[k] < 0 {
                        comp[k] = id;
                        q.push(k);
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
            c_load.push(ld);
            c_mom.push(0f32);
            c_cap.push(cap);
            c_mc.push(mc);
            c_n.push(q.len() as f32);
        }
        // What reaches out weighs on its section.
        for li in (0..a).filter(|_| far) {
            let d = dist[li];
            if d <= 0.0 {
                continue;
            }
            let (x, z) = (li % nx, li / nx);
            let i = gi(x, y, z);
            let reach = p.s[vox[2 * i] as usize] * p.span;
            if d < INF && reach > 0.0 {
                u.span = u.span.max(d / reach);
            }
            let c = comp[root[li] as usize];
            if c < 0 || d > reach + 0.01 {
                bad.push(i as u32);
                continue;
            }
            c_load[c as usize] += l[li];
            c_mom[c as usize] += l[li] * d * p.vm;
        }
        // Tipping: the centre of what stands on this layer against the outline of its bearing voxels.
        let mut tip = false;
        if wt > 0.0 && !c_load.is_empty() {
            let mut pts = Vec::new();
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
        // Plates: the layer's held voxels joined side by side share the moments over all their sections. With no
        // moment in the layer there is nothing to share (and nothing to snap): skipped.
        let moments = c_mom.iter().any(|&m| m > 0.0);
        lc.fill(-1);
        let (mut p_mom, mut p_mc) = (Vec::new(), Vec::new());
        for s in (0..a).filter(|_| moments) {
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
                let (x, z) = (j % nx, j / nx);
                let mut push = |k: usize| {
                    if dist[k] >= 0.0 && lc[k] < 0 {
                        lc[k] = id;
                        q.push(k);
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
            p_mom.push(0f32);
            p_mc.push(0f32);
        }
        if moments {
            for c in 0..c_load.len() {
                let pl = lc[c_at[c]] as usize;
                p_mom[pl] += c_mom[c];
                p_mc[pl] += c_mc[c];
            }
        }
        // Each section holds or fails; what holds passes its load down, shared evenly.
        for c in 0..c_load.len() {
            let crush = if c_cap[c] > 0.0 { c_load[c] / (c_cap[c] * p.load) } else { INF };
            let mom = if moments {
                let pl = lc[c_at[c]] as usize;
                if p_mom[pl] > 0.0 { p_mom[pl] / (p_mc[pl] * p.moment).max(1e-6) } else { 0.0 }
            } else {
                0.0
            };
            if crush > u.crush {
                u.crush = crush;
                u.crush_y = y;
            }
            if mom > u.moment {
                u.moment = mom;
                u.moment_y = y;
            }
            let fails = tip || crush > 1.0 || mom > 1.0;
            c_load[c] = if fails { -1.0 } else { c_load[c] / c_n[c] };
        }
        for li in 0..a {
            if dist[li] != 0.0 {
                continue;
            }
            let (x, z) = (li % nx, li / nx);
            let i = gi(x, y, z);
            let per = c_load[comp[li] as usize];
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

// ---- Tests (S4-SOLVER.md section 11, the statics ones) ------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    /// A tiny world for the rules: dims, states and (material, damage), with a helper to fill boxes.
    struct Box3 {
        n: [usize; 3],
        st: Vec<u8>,
        vox: Vec<u8>,
    }

    const GROUND: u8 = 1; // any natural id: an anchor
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

    /// CONC: weight 1, load 400, moment 150, overhang 6 m = 24 voxels; WOOD: 0.35, 80, 130, 3 m = 12 voxels.
    fn params() -> StaticsParams {
        let mut p = StaticsParams::off();
        for (id, w, c, m, s) in [(CONC, 1.0, 400.0, 150.0, 24.0), (WOOD, 0.35, 80.0, 130.0, 12.0)] {
            p.w[id as usize] = w;
            p.c[id as usize] = c;
            p.m[id as usize] = m;
            p.s[id as usize] = s;
        }
        p.iter = 3;
        p
    }

    #[test]
    fn beam_on_two_supports_holds() {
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
    fn slab_past_its_overhang_gives_way() {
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
    fn overloaded_post_is_crushed() {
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
    fn cracked_voxel_bears_less() {
        // A wooden post 1 x 1 holding a concrete slab of 7 x 10 = 70 (bears 80): whole it holds, one voxel cracked to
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
    fn centre_outside_the_support_tips() {
        // A post 2 x 2 holding up a slab that reaches 10 voxels out on one side only (within the reach): the
        // centre of the slab lies far outside the post's outline.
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
        // A deck on two posts; under its middle a short leg that stands on nothing: not held, but the deck over it
        // holds it (the cut leg under its deck in the JS).
        let mut b = Box3::new([20, 10, 3]);
        b.fill([1, 1, 1], [2, 8, 2], CONC);
        b.fill([15, 1, 1], [16, 8, 2], CONC);
        b.fill([1, 8, 1], [16, 9, 2], CONC);
        b.fill([8, 5, 1], [9, 8, 2], CONC);
        let (bad, _) = b.run(&params());
        assert!(bad.is_empty(), "the leg hangs: {bad:?}");
    }

    #[test]
    fn hull_distance() {
        let mut sq = vec![(0.0, 0.0), (4.0, 0.0), (0.0, 4.0), (4.0, 4.0)];
        assert!(outside_hull(&mut sq.clone(), 2.0, 2.0).unwrap() < 0.0);
        assert!((outside_hull(&mut sq, 7.0, 2.0).unwrap() - 3.0).abs() < 1e-4);
        assert!(outside_hull(&mut [(0.0, 0.0), (1.0, 0.0)], 5.0, 5.0).is_none());
    }
}
