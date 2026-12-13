//! The hollows and the drainage (design/terrain-rules.md T1, phase 3): right after the relief, before any place or
//! road, every closed hollow of the natural land either drains or is declared water.
//!
//! The land is flooded from its outlets, lowest first (Priority-Flood, Barnes et al. 2014): the map's edge, the river,
//! the streams and the lakes. A cell the flood reaches lower than the water already standing round it lies in a
//! closed hollow. Then, hollow by hollow:
//! - the widest few, when the map type keeps ponds (T2), become ponds: declared lakes, never deeper than `pond_depth_m`;
//! - a hollow no deeper than `drain_fill_max_m` fills with earth to its lip, with a fall of `drain_eps_m` a metre
//!   toward the lip so the rain runs off it (Priority-Flood+ε);
//! - a deeper one fills to `drain_breach_m` under its lip and a notch is cut through the lip along the flood's way out,
//!   curved as a stream's course and its sides within the banks' roof (`drain_notch_side`, T3): a gap a stream has
//!   worn, not a lake of earth and not a trench. Where the drop is more than the notch takes, the hollow fills higher.
//!
//! The roads, sites, pads and bridges come after and leave their own hollows to `basins` and their own phases (T8).

use std::{cmp::Reverse, collections::BinaryHeap};

use super::{geography::MapCfg, relief::Relief};

/// What the drainage did.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DrainStats {
    /// Hollows filled with earth.
    pub filled: u32,
    /// Hollows opened by a notch.
    pub breached: u32,
    /// Hollows declared ponds.
    pub ponds: u32,
    /// Cells raised or lowered.
    pub cells: u32,
}

/// A height that orders (heights are never NaN).
#[derive(Clone, Copy, PartialEq)]
struct H(f32);
impl Eq for H {}
impl Ord for H {
    fn cmp(&self, o: &Self) -> std::cmp::Ordering {
        self.0.total_cmp(&o.0)
    }
}
impl PartialOrd for H {
    fn partial_cmp(&self, o: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(o))
    }
}

const NB8: [(i32, i32); 8] = [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)];

/// Whether a cell is an outlet: declared water (river, stream, lake) or the map's edge.
fn outlet(l: &Relief, i: usize) -> bool {
    let n = l.n;
    let (x, z) = (i % n, i / n);
    l.wriv[i] != 0 || l.wlake[i] != 0 || x == 0 || z == 0 || x == n - 1 || z == n - 1
}

/// Priority-Flood from the outlets: each cell's spill level (the lowest it can stand and still drain, `eps` a metre
/// above the cell it drains into when it is raised) and the cell it drains into (`usize::MAX` for an outlet).
pub fn flood(l: &Relief, eps: f32) -> (Vec<f32>, Vec<usize>) {
    let n = l.n;
    let mut fill = vec![f32::NAN; n * n];
    let mut from = vec![usize::MAX; n * n];
    let mut heap: BinaryHeap<Reverse<(H, usize)>> = BinaryHeap::new();
    for i in 0..n * n {
        if outlet(l, i) {
            fill[i] = l.hf[i];
            heap.push(Reverse((H(fill[i]), i)));
        }
    }
    while let Some(Reverse((H(h), i))) = heap.pop() {
        let (x, z) = ((i % n) as i32, (i / n) as i32);
        for (dx, dz) in NB8 {
            let (xx, zz) = (x + dx, z + dz);
            if xx < 0 || zz < 0 || xx >= n as i32 || zz >= n as i32 {
                continue;
            }
            let j = xx as usize + n * zz as usize;
            if fill[j].is_nan() {
                let step = if dx != 0 && dz != 0 { eps * std::f32::consts::SQRT_2 } else { eps };
                fill[j] = l.hf[j].max(h + step);
                from[j] = i;
                heap.push(Reverse((H(fill[j]), j)));
            }
        }
    }
    (fill, from)
}

/// The closed hollows: 8-connected cells the flood stands over by more than `min_m`.
pub fn hollows(l: &Relief, fill: &[f32], min_m: f32) -> Vec<Vec<usize>> {
    let n = l.n;
    let deep: Vec<bool> = (0..n * n).map(|i| fill[i] - l.hf[i] > min_m).collect();
    let mut seen = vec![false; n * n];
    let mut out = Vec::new();
    for s in 0..n * n {
        if !deep[s] || seen[s] {
            continue;
        }
        let mut comp = vec![s];
        seen[s] = true;
        let mut k = 0;
        while k < comp.len() {
            let c = comp[k];
            k += 1;
            let (x, z) = ((c % n) as i32, (c / n) as i32);
            for (dx, dz) in NB8 {
                let (xx, zz) = (x + dx, z + dz);
                if xx < 0 || zz < 0 || xx >= n as i32 || zz >= n as i32 {
                    continue;
                }
                let j = xx as usize + n * zz as usize;
                if deep[j] && !seen[j] {
                    seen[j] = true;
                    comp.push(j);
                }
            }
        }
        out.push(comp);
    }
    out
}

/// T8 (phase 9): the cells standing in a closed hollow more than `min_m` deep, for [`refill_new`]'s `before`.
#[must_use]
pub fn deep(l: &Relief, min_m: f32) -> Vec<bool> {
    let (fill, _) = flood(l, 0.0);
    (0..l.n * l.n).map(|i| fill[i] - l.hf[i] > min_m).collect()
}

/// T8 (phase 9): after the foundations, every closed hollow with a cell that was not in one `before` (a levelled
/// footprint or its skirt damming the land's run-off) fills with earth to its lip on the cells `fillable` allows (never
/// under what stands, a road or water). Returns the new hollows found, those still closed after the fill on open
/// ground, and those left under works (a building's floor or a road set a few centimetres into the land round it,
/// whose cells the fill may not raise).
pub fn refill_new(l: &mut Relief, before: &[bool], fillable: impl Fn(usize) -> bool, min_m: f32) -> [u32; 3] {
    if l.n < 5 || before.len() != l.n * l.n {
        return [0, 0, 0];
    }
    let new_ones = |l: &Relief| {
        let (fill, _) = flood(l, 0.0);
        let found = hollows(l, &fill, min_m);
        (found.into_iter().filter(|c| c.iter().any(|&i| !before[i])).collect::<Vec<_>>(), fill)
    };
    let (found, fill) = new_ones(l);
    let n0 = found.len() as u32;
    for comp in &found {
        for &i in comp {
            if fillable(i) && !(l.wt[i] >= 0.0 && l.wt[i] > l.hf[i]) {
                l.hf[i] = fill[i];
            }
        }
    }
    if n0 == 0 {
        return [0, 0, 0];
    }
    let (left, _) = new_ones(l);
    let under = left.iter().filter(|c| c.iter().all(|&i| !fillable(i))).count() as u32;
    [n0, left.len() as u32 - under, under]
}

/// Drains the closed hollows of `land` (its `hf`, `wt` and `wlake`): see the module.
pub fn drain(land: &mut Relief, m: &MapCfg) -> DrainStats {
    let mut st = DrainStats::default();
    if land.n < 5 {
        return st;
    }
    let n = land.n;
    let eps = m.drain_eps_m as f32;
    let (fill, from) = flood(land, 0.0);
    let mut found = hollows(land, &fill, 0.01);
    // the ponds: the widest hollows a metre deep or more, when the map type keeps them
    let keeps = land.spec.kind.as_ref().is_none_or(|k| k.ponds);
    found.sort_by_key(|c| Reverse(c.len()));
    let mut ponds = 0u32;
    for comp in &found {
        let d = comp.iter().map(|&i| fill[i] - land.hf[i]).fold(0f32, f32::max);
        let level = fill[comp[0]];
        if keeps && ponds < m.pond_max && comp.len() >= 16 && comp.len() <= m.pond_max_cells as usize && d >= 1.0 {
            // a pond: no deeper than pond_depth_m (its bottom filled up to that), declared water
            let bottom = level - m.pond_depth_m as f32;
            for &i in comp {
                if land.hf[i] < bottom {
                    land.hf[i] = bottom;
                    st.cells += 1;
                }
                land.wlake[i] = 1;
                land.wt[i] = level - 0.25;
            }
            ponds += 1;
            continue;
        }
        if d <= m.drain_fill_max_m as f32 {
            st.filled += 1;
        } else {
            // deeper: filled to drain_breach_m under its lip, then a notch cut down to that through the lip
            let target = level - (m.drain_breach_m as f32).min(d);
            let start = *comp.iter().min_by(|a, b| land.hf[**a].total_cmp(&land.hf[**b])).unwrap_or(&comp[0]);
            for &i in comp {
                if land.hf[i] < target {
                    land.hf[i] = target;
                    st.cells += 1;
                }
            }
            cut(land, &from, start, target, eps, m, &mut st);
            st.breached += 1;
        }
    }
    st.ponds = ponds;
    // whatever is left closed (the shallow hollows, a notch's floor) fills with earth to its spill, falling eps a
    // metre toward the way out
    let (fill, _) = flood(land, eps);
    for i in 0..n * n {
        if fill[i] > land.hf[i] && land.wlake[i] == 0 {
            land.hf[i] = fill[i];
            st.cells += 1;
        }
    }
    st
}

/// The notch (T3, as a stream's course): from `start` along the flood's way out until the ground falls away by itself,
/// the course smoothed and swung into meanders as the streams' are ([`super::hydro::meander`]); its floor falls `eps` a
/// metre from `target`, a metre wide each side, and its sides climb softly at `drain_notch_side` metres a metre, the
/// banks' roof.
fn cut(land: &mut Relief, from: &[usize], start: usize, target: f32, eps: f32, m: &MapCfg, st: &mut DrainStats) {
    let (side, hc) = (m.drain_notch_side as f32, &m.hydro);
    let n = land.n as i32;
    // the way out, and the floor along it
    let mut raw: Vec<[f32; 2]> = Vec::new();
    let mut floor: Vec<f32> = Vec::new();
    let mut cur = target;
    let mut i = start;
    while i != usize::MAX && raw.len() < 4 * land.n {
        let (x, z) = ((i % land.n) as f32 + 0.5, (i / land.n) as f32 + 0.5);
        let past = land.hf[i] < cur - 0.5 && !raw.is_empty();
        cur = cur.min(land.hf[i].max(cur - eps * 1.5));
        raw.push([x, z]);
        floor.push(cur);
        if past || land.wriv[i] != 0 || land.wlake[i] != 0 {
            break; // the ground falls away by itself, or the water takes it
        }
        cur -= eps;
        i = from[i];
    }
    if raw.len() < 2 {
        return;
    }
    let line = super::hydro::meander(&raw, hc, land.ns + start as i32);
    let side = side.max(0.05);
    let soft = |x: f32| if x <= 0.0 { 0.0 } else if x < 2.0 { x * x / 4.0 } else { x - 1.0 };
    for (q, f) in line.iter().zip(&floor) {
        let rise = (target + 4.0 - f).max(0.0);
        let r = (1.0 + 2.0 + rise / side).ceil() as i32;
        let (px, pz) = (q[0].floor() as i32, q[1].floor() as i32);
        for dz in -r..=r {
            for dx in -r..=r {
                let (xx, zz) = (px + dx, pz + dz);
                if xx < 0 || zz < 0 || xx >= n || zz >= n {
                    continue;
                }
                let j = (xx + n * zz) as usize;
                if land.wriv[j] != 0 || land.wlake[j] != 0 {
                    continue;
                }
                let d = (xx as f32 + 0.5 - q[0]).hypot(zz as f32 + 0.5 - q[1]);
                let top = f + side * soft(d - 1.0);
                if land.hf[j] > top {
                    land.hf[j] = top;
                    st.cells += 1;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::{
        geography::{MapSpec, tests::map_cfg},
        relief::Frame,
    };

    const N: usize = 48;

    /// A 48 m land tilted down toward x = 0 (5 cm a metre) with a bowl `r` metres across, `depth` metres deep at its
    /// middle, ringed by a rim `rim` metres over the land.
    fn bowl(r: f32, depth: f32, rim: f32) -> Relief {
        let mut hf = vec![0f32; N * N];
        for z in 0..N {
            for x in 0..N {
                let d = ((x as f32 - 24.0).powi(2) + (z as f32 - 24.0).powi(2)).sqrt();
                let outer = 5.0 + 0.05 * (x as f32 - 24.0);
                let ring = rim * (1.0 - ((d - r - 2.0).abs() / 3.0).min(1.0));
                hf[x + N * z] = if d < r { 5.0 - depth * (1.0 - d / r) } else { outer + ring };
            }
        }
        Relief {
            n: N,
            hf,
            wt: vec![-1.0; N * N],
            wriv: vec![0; N * N],
            river: Vec::new(),
            fords: Vec::new(),
            streams: Vec::new(),
            crossings: Vec::new(),
            lakes: Vec::new(),
            mesa: Vec::new(),
            terrace_th: Vec::new(),
            ns: 1,
            wlake: vec![0; N * N],
            wall: vec![0.0; N * N],
            canals: Vec::new(),
            quay: Vec::new(),
            road_walls: Vec::new(),
            soft: Vec::new(),
            spec: MapSpec::test(),
            frame: Frame::new(N, 0.0),
        }
    }

    /// The rules with no pond kept.
    fn no_ponds() -> MapCfg {
        MapCfg { pond_max: 0, ..map_cfg() }
    }

    fn closed(l: &Relief) -> usize {
        let (fill, _) = flood(l, 0.0);
        hollows(l, &fill, 0.01).iter().filter(|c| c.iter().all(|&i| l.wlake[i] == 0)).count()
    }

    #[test]
    fn a_hollow_the_foundations_dam_fills_and_an_old_one_is_left_to_its_phase() {
        // Arrange: an old hollow, and a dam of footprints round a patch of level land beside it
        let mut land = bowl(4.0, 1.2, 0.0);
        let before = deep(&land, 0.05);
        let n = land.n;
        let ring = |x: usize, z: usize| (2..=8).contains(&x) && (2..=8).contains(&z) && (x == 2 || x == 8 || z == 2 || z == 8);
        for z in 0..n {
            for x in 0..n {
                if ring(x, z) {
                    land.hf[x + n * z] += 1.0;
                }
            }
        }
        let old = closed(&land);
        // Act
        let s = refill_new(&mut land, &before, |i| !ring(i % n, i / n), 0.05);
        // Assert
        assert_eq!(s, [1, 0, 0], "the dammed patch is found and filled to the dam's lip");
        assert_eq!(closed(&land), old - 1, "the old hollow stays for its own phase");
    }

    #[test]
    fn a_shallow_hollow_fills_and_drains() {
        // Arrange
        let mut land = bowl(5.0, 1.2, 0.0);
        assert_eq!(closed(&land), 1);
        // Act
        let s = drain(&mut land, &no_ponds());
        // Assert
        assert_eq!((s.filled, s.breached, s.ponds), (1, 0, 0));
        assert_eq!(closed(&land), 0, "nothing closed is left");
        assert!(land.wt.iter().all(|&w| w < 0.0), "no water");
    }

    #[test]
    fn a_deep_hollow_is_opened_by_a_notch_not_filled_to_its_lip() {
        // Arrange: 2 m deep under a rim 3 m over the land
        let mut land = bowl(6.0, 2.0, 3.0);
        let m = no_ponds();
        let (fill, _) = flood(&land, 0.0);
        let lip = fill[24 + N * 24];
        let before = land.hf.clone();
        // Act
        let s = drain(&mut land, &m);
        // Assert: opened, its middle no higher than drain_breach_m under the old lip, and everything drains
        assert_eq!(s.breached, 1);
        assert!(land.hf[24 + N * 24] <= lip - m.drain_breach_m as f32 + 0.1, "the middle {} under the lip {lip}", land.hf[24 + N * 24]);
        assert_eq!(closed(&land), 0);
        // the notch's sides climb within the banks' roof (T3): between two cells it lowered, no steeper step
        let cut: Vec<usize> = (0..N * N).filter(|&i| land.hf[i] < before[i] - 0.01).collect();
        assert!(!cut.is_empty(), "a notch was cut");
        for &i in &cut {
            for j in [i + 1, i + N] {
                if j < N * N && land.hf[j] < before[j] - 0.01 {
                    let g = (land.hf[i] - land.hf[j]).abs();
                    assert!(g <= m.drain_notch_side as f32 + 0.05, "a step of {g} m in the notch's side");
                }
            }
        }
    }

    #[test]
    fn the_widest_hollow_becomes_a_declared_pond_when_the_type_keeps_ponds() {
        // Arrange
        let mut land = bowl(6.0, 2.5, 0.0);
        // Act
        let s = drain(&mut land, &map_cfg());
        // Assert: one pond, declared, its water over its bottom, no deeper than pond_depth_m
        assert_eq!(s.ponds, 1);
        let mid = 24 + N * 24;
        assert!(land.wlake[mid] != 0 && land.wt[mid] > land.hf[mid]);
        assert!(land.wt[mid] - land.hf[mid] <= map_cfg().pond_depth_m as f32, "{} deep", land.wt[mid] - land.hf[mid]);
        assert_eq!(closed(&land), 0);
    }
}
