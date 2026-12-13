//! The hollows (js/land.js `wgBasins` at commit 35266ce, porting phase 9): water gathers in every closed hollow up to
//! where it would spill. Each low point is filled outward, lowest ground first, until the water finds a way out or
//! reaches its deepest: a lake's bowl fills to `land_pond_depth`, another hollow to `pond_depth`. The lakes always hold
//! water, the widest few other hollows become ponds, a small hollow fills with earth, the rest stay dry. A hollow
//! under a road or a site's pad stays dry.
//!
//! The JS works on its 1 m heights rounded to whole metres; here the same 1 m grid keeps its metres in floats, so a
//! hollow is as deep as the land made it.

use std::{cmp::Reverse, collections::BinaryHeap};

use super::{geography::MapCfg, relief::Relief};

/// What the hollows step did.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BasinStats {
    /// Hollows that hold water (lakes and ponds).
    pub ponds: u32,
    /// Pits filled with earth.
    pub pits: u32,
}

/// One hollow: its cells under the water, its level, its depth, whether it is a lake's bowl, whether it must stay dry.
struct Hollow {
    under: Vec<usize>,
    level: f32,
    depth: f32,
    lake: bool,
    dry: bool,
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

/// Fills the hollows of `land` (its `hf` and `wt`): `keep_dry` marks the cells of roads and pads (empty: none).
pub fn fill(land: &mut Relief, m: &MapCfg, keep_dry: &[u8]) -> BasinStats {
    let n = land.n;
    if n < 5 {
        return BasinStats::default();
    }
    let ni = n as isize;
    let (hi, wt, wriv, wlake) = (&mut land.hf, &mut land.wt, &land.wriv, &land.wlake);
    for i in 0..n * n {
        if wlake[i] != 0 && wriv[i] == 0 {
            wt[i] = -1.0; // a lake's level is where its bowl spills, found here
        }
    }
    let nb8 = [-1, 1, -ni, ni, -ni - 1, -ni + 1, ni - 1, ni + 1];
    let at = |i: usize, o: isize| (i as isize + o) as usize;
    let mut seen = vec![false; n * n];
    let mut in_q = vec![false; n * n];
    let mut found: Vec<Hollow> = Vec::new();
    let mut heap: BinaryHeap<Reverse<(H, usize)>> = BinaryHeap::new();
    for z in 2..n - 2 {
        for x in 2..n - 2 {
            let i0 = x + n * z;
            if seen[i0] || wriv[i0] != 0 || hi[i0] < wt[i0] {
                continue;
            }
            if nb8.iter().any(|&o| hi[at(i0, o)] < hi[i0]) {
                continue; // not a low point
            }
            let lake = wlake[i0] != 0;
            let max_cells = if lake { 3000 } else { m.pond_max_cells as usize };
            let max_d = if lake { m.land_pond_depth_m } else { m.pond_depth_m } as f32;
            // fill outward from the low point, lowest ground first
            let mut popped = Vec::new();
            let mut touched = vec![i0];
            heap.clear();
            heap.push(Reverse((H(hi[i0]), i0)));
            in_q[i0] = true;
            let (mut level, mut spill, mut big) = (hi[i0], false, false);
            let cap = hi[i0] + max_d;
            while let Some(Reverse((_, c))) = heap.pop() {
                let h = hi[c];
                if h < level || wriv[c] != 0 || hi[c] < wt[c] {
                    // a way out: lower ground, the river, other water; the water stands at the lip it spills over
                    spill = true;
                    level = level.min(h);
                    break;
                }
                if h >= cap {
                    continue; // past the deepest this water gets: it stays a wall
                }
                level = h;
                popped.push(c);
                seen[c] = true;
                if popped.len() > max_cells {
                    big = true;
                    break;
                }
                let (cx, cz) = (c % n, c / n);
                if cx < 1 || cz < 1 || cx > n - 2 || cz > n - 2 {
                    spill = true; // the map's edge drains it
                    break;
                }
                for &o in &nb8[..4] {
                    let j = at(c, o);
                    if !in_q[j] {
                        in_q[j] = true;
                        touched.push(j);
                        heap.push(Reverse((H(hi[j]), j)));
                    }
                }
            }
            for t in touched {
                in_q[t] = false;
            }
            if big {
                continue; // a wide dry hollow, left as it is
            }
            if !spill {
                level = cap; // walled in all round below the deepest
            }
            let under: Vec<usize> = popped.into_iter().filter(|&c| hi[c] < level).collect();
            if under.is_empty() {
                continue;
            }
            let lo = under.iter().map(|&c| hi[c]).fold(f32::INFINITY, f32::min);
            let dry = !keep_dry.is_empty() && under.iter().any(|&c| keep_dry[c] != 0);
            found.push(Hollow { under, level, depth: level - lo, lake, dry });
        }
    }
    // the lakes always; the widest few other hollows as ponds; small or shallow ones fill with earth; the rest stay dry
    let mut ponds: Vec<usize> = (0..found.len())
        .filter(|&k| {
            let b = &found[k];
            !b.dry && !b.lake && b.under.len() >= 16 && b.depth >= 1.0
        })
        .collect();
    ponds.sort_by_key(|&k| Reverse(found[k].under.len())); // stable, as the JS's sort
    // the map type (T2) may keep its hollows dry
    let pond_max = if land.spec.kind.as_ref().is_some_and(|k| !k.ponds) { 0 } else { m.pond_max as usize };
    ponds.truncate(pond_max);
    let mut stats = BasinStats::default();
    for (k, b) in found.iter().enumerate() {
        if b.dry {
            continue; // a road or a pad in it: it stays dry
        }
        if b.lake || ponds.contains(&k) {
            let w = b.level - 0.25;
            for &c in &b.under {
                wt[c] = w;
            }
            for &c in &b.under {
                for &o in &nb8 {
                    let j = at(c, o);
                    if wt[j] < 0.0 {
                        wt[j] = w; // the shore knows its water's level
                    }
                }
            }
            stats.ponds += 1;
        } else if b.under.len() <= 150 {
            for &c in &b.under {
                hi[c] = b.level; // a pit: earth fills it
            }
            stats.pits += 1;
        }
    }
    stats
}

/// How much higher than a dry neighbour a cell's water may stand before it counts as standing over the land, metres.
const STAND_M: f32 = 0.05;

/// The deepest cut into running water's bank that is built up again, metres; water over a lower bank comes down to it
/// (a stream's; a river's, which no cut may drain, keeps its level and its banks are built up however deep the cut).
const BANK_RAISE_M: f32 = 0.5;

/// Running water higher than the water beside it by more than this is left perched there and comes down, metres (a
/// cascade of a stream's fall is less).
const PERCHED_M: f32 = 2.0;

/// A body of running water this many cells or more is a river's (`BANK_RAISE_M`); fewer, a stream's or a stretch of one.
const RIVER_CELLS: usize = 1000;

/// Whether the cell holds water over its ground.
fn wet_at(wt: &[f32], hf: &[f32], i: usize) -> bool {
    wt[i] >= 0.0 && hf[i] < wt[i]
}

/// The lowest ground of the cell's dry neighbours (four ways), if it has any.
fn low_bank(wt: &[f32], hf: &[f32], n: usize, i: usize) -> Option<f32> {
    let (x, z) = (i % n, i / n);
    let mut low: Option<f32> = None;
    for (ok, j) in [(x > 0, i.wrapping_sub(1)), (x + 1 < n, i + 1), (z > 0, i.wrapping_sub(n)), (z + 1 < n, i + n)] {
        if ok && !wet_at(wt, hf, j) {
            low = Some(low.map_or(hf[j], |l: f32| l.min(hf[j])));
        }
    }
    low
}

/// The water's cells standing higher than the ground of a dry cell beside them (four ways, by more than
/// `STAND_M`): water held up by nothing, a wall of water over the land (T11). The `walled` cells (a canal's, held by its
/// walls) are none.
#[must_use]
pub fn standing(wt: &[f32], hf: &[f32], n: usize, walled: &[bool]) -> usize {
    (0..n * n).filter(|&i| !walled.get(i).copied().unwrap_or(false) && wet_at(wt, hf, i) && low_bank(wt, hf, n, i).is_some_and(|b| wt[i] > b + STAND_M)).count()
}

/// The water never stands over its lowest bank (the director's rule, after every cut and fill of the roads, the
/// sites and the bridges): a still body of water (a pond, a lake: one level) sinks whole to the lowest ground round
/// it, and the cells that come out of it dry; running water (a river, a stream, whose level falls along it) keeps its
/// level, and the dry ground beside it lower than its surface by at most `BANK_RAISE_M` (a cut into its bank, a road
/// beside it) is raised to a bank just over it, unless it is a cell of `ford` (the way down into a road's ford), which
/// keeps its ground and goes under the water instead; beside ground lower than that a stream's water comes down to it,
/// cell by cell (a stream left perched over the land), and a river's banks are built up all the same. A body is running water
/// where any of its cells is marked in `wriv` (a river's, a stream's), however flat its stretch; a body with a cell of
/// `walled` (a canal's, held up by its walls) is left as it is. Repeated until none stands. Returns the cells changed.
pub fn hold(wt: &mut [f32], hf: &mut [f32], wriv: &[u8], n: usize, ford: &[bool], walled: &[bool]) -> u32 {
    let mut moved = 0;
    // a ford's way down floods a cell a pass: as many passes as its ramp is long, at most
    for _ in 0..128 {
        let mut seen = vec![false; n * n];
        let mut changed = false;
        for s in 0..n * n {
            if seen[s] || !wet_at(wt, hf, s) {
                continue;
            }
            // the body of water the cell is part of (four ways)
            let mut body = vec![s];
            seen[s] = true;
            let mut k = 0;
            while k < body.len() {
                let i = body[k];
                k += 1;
                let (x, z) = (i % n, i / n);
                for (ok, j) in [(x > 0, i.wrapping_sub(1)), (x + 1 < n, i + 1), (z > 0, i.wrapping_sub(n)), (z + 1 < n, i + n)] {
                    if ok && !seen[j] && wet_at(wt, hf, j) {
                        seen[j] = true;
                        body.push(j);
                    }
                }
            }
            if body.iter().any(|&i| walled.get(i).copied().unwrap_or(false)) {
                continue;
            }
            let hi = body.iter().fold(f32::NEG_INFINITY, |b, &i| b.max(wt[i]));
            let running = body.iter().any(|&i| wriv.get(i).is_some_and(|r| *r != 0));
            if !running {
                // still water: one level, the lowest bank's
                let Some(bank) = body.iter().filter_map(|&i| low_bank(wt, hf, n, i)).reduce(f32::min) else { continue };
                if hi > bank + STAND_M {
                    for &i in &body {
                        wt[i] = if hf[i] < bank { bank } else { -1.0 };
                        moved += 1;
                    }
                    changed = true;
                }
            } else {
                for &i in &body {
                    let (x, z) = (i % n, i / n);
                    for (ok, j) in [(x > 0, i.wrapping_sub(1)), (x + 1 < n, i + 1), (z > 0, i.wrapping_sub(n)), (z + 1 < n, i + n)] {
                        if !ok || wt[i] < 0.0 {
                            continue;
                        }
                        if wet_at(wt, hf, j) {
                            // water left perched over the water beside it (a stream's stretch whose next cells came
                            // down): it comes down too; a cascade within a stream's fall stays
                            if wt[i] > wt[j] + PERCHED_M {
                                wt[i] = if hf[i] < wt[j] { wt[j] } else { -1.0 };
                                moved += 1;
                                changed = true;
                            }
                            continue;
                        }
                        if wt[i] <= hf[j] + STAND_M {
                            continue;
                        }
                        if ford.get(j).copied().unwrap_or(false) {
                            // a road's cell under the water's surface is the way into its ford: under water too (and
                            // part of this body, not a still one of its own, for the rest of the pass)
                            wt[j] = wt[i];
                            seen[j] = true;
                        } else if wt[i] - hf[j] <= BANK_RAISE_M || body.len() >= RIVER_CELLS {
                            // a shallow cut into the bank: the bank built up again
                            hf[j] = wt[i] + STAND_M;
                        } else {
                            // water perched over the land beside it: it comes down to that ground (and dries if that
                            // is its bed's)
                            wt[i] = if hf[i] < hf[j] { hf[j] } else { -1.0 };
                        }
                        moved += 1;
                        changed = true;
                    }
                }
            }
        }
        if !changed {
            break;
        }
    }
    // a dry cell's water level (the beach's) no higher than the surface round it, ground or water: the voxels fill
    // water from the ground up to a cell's level, and between cells the ground slopes down to a lower neighbour
    let surface = |wt: &[f32], j: usize| if wet_at(wt, hf, j) { wt[j] } else { hf[j] };
    for i in 0..n * n {
        if wt[i] < 0.0 || wet_at(wt, hf, i) {
            continue;
        }
        let (x, z) = ((i % n) as i32, (i / n) as i32);
        let mut low = f32::INFINITY;
        for dz in -1..=1 {
            for dx in -1..=1 {
                let (xx, zz) = (x + dx, z + dz);
                if (dx, dz) != (0, 0) && xx >= 0 && zz >= 0 && xx < n as i32 && zz < n as i32 {
                    low = low.min(surface(wt, xx as usize + n * zz as usize));
                }
            }
        }
        if wt[i] > low + STAND_M {
            wt[i] = low;
            moved += 1;
        }
    }
    moved
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::{
        geography::{MapSpec, tests::map_cfg},
        relief::Frame,
    };

    const N: usize = 40;
    const MID: usize = 20 + N * 20;

    /// A 12 m square of flat ground at 5 m holding a pond 2 m deep in its middle 4 x 4 m, its level at 5 m; and the
    /// bank on one side cut down to `cut` metres.
    fn pond_cut(cut: f32) -> (Vec<f32>, Vec<f32>) {
        let n = 12;
        let mut hf = vec![5.0f32; n * n];
        let mut wt = vec![-1.0f32; n * n];
        for z in 4..8 {
            for x in 4..8 {
                hf[x + n * z] = 3.0;
                wt[x + n * z] = 5.0;
            }
        }
        for z in 4..8 {
            hf[8 + n * z] = cut;
        }
        (wt, hf)
    }

    #[test]
    fn a_pond_whose_bank_was_cut_sinks_to_the_cut_and_stands_over_no_land() {
        // Arrange: the bank on the east cut a metre and a half below the water
        let (mut wt, hf) = pond_cut(3.5);
        assert!(standing(&wt, &hf, 12, &[]) > 0, "the cut leaves the water standing as a wall");
        // Act
        hold(&mut wt, &mut hf.clone(), &[], 12, &[], &[]);
        // Assert: one level, the cut's, and nothing over the land
        assert_eq!(standing(&wt, &hf, 12, &[]), 0);
        assert!((wt[5 + 12 * 5] - 3.5).abs() < 1e-4, "the pond's level is the cut's: {}", wt[5 + 12 * 5]);
    }

    #[test]
    fn a_dry_cell_keeps_no_water_level_over_the_lower_ground_beside_it() {
        // Arrange: a dry cell at 5.2 m holding a level of 5 m (a stream's, left dry), the ground beside it at 3 m
        let n = 5;
        let mut hf = vec![3.0f32; n * n];
        let mut wt = vec![-1.0f32; n * n];
        hf[2 + n * 2] = 5.2;
        wt[2 + n * 2] = 5.0;
        // Act
        hold(&mut wt, &mut hf, &[], n, &[], &[]);
        // Assert: its level no higher than the ground round it, so no water stands over that ground between them
        assert!(wt[2 + n * 2] <= 3.0 + STAND_M, "{}", wt[2 + n * 2]);
    }

    #[test]
    fn a_pond_below_its_banks_is_left_as_it_is() {
        // Arrange: the cut stays above the water
        let (mut wt, hf) = pond_cut(5.2);
        let before = wt.clone();
        // Act
        hold(&mut wt, &mut hf.clone(), &[], 12, &[], &[]);
        // Assert
        assert_eq!(wt, before);
    }

    #[test]
    fn running_water_keeps_its_level_and_a_bank_cut_under_it_is_built_up() {
        // Arrange: a channel 1 m wide falling 1 m along x, its banks 0.5 m over it, one bank cell cut under it
        let n = 10;
        let mut hf = vec![0.0f32; n * n];
        let mut wt = vec![-1.0f32; n * n];
        for x in 0..n {
            let level = 5.0 - x as f32 * 0.1;
            for z in 0..n {
                hf[x + n * z] = level + 0.5;
            }
            hf[x + n * 5] = level - 1.0;
            wt[x + n * 5] = level;
        }
        hf[3 + n * 4] = 4.4; // 0.3 m under the 4.7 m water beside it
        let level = wt.clone();
        assert!(standing(&wt, &hf, n, &[]) > 0, "the cut leaves the water standing over it");
        // Act
        hold(&mut wt, &mut hf, &vec![1; n * n], n, &vec![false; n * n], &[]);
        // Assert: the water keeps its fall, the cut is a bank just over it
        assert_eq!(standing(&wt, &hf, n, &[]), 0);
        assert_eq!(wt, level);
        assert!(hf[3 + n * 4] > wt[3 + n * 5]);
    }

    #[test]
    fn a_fords_ramp_under_the_water_floods_down_its_length_and_stays_under_water() {
        // Arrange: a channel along z = 5 at 5 m, a road running off it along x = 5 toward z = 9, its ground 4.6 m,
        // 4.7 m, 4.8 m and 5.2 m, banks 5.5 m
        let n = 12;
        let mut hf = vec![5.5f32; n * n];
        let mut wt = vec![-1.0f32; n * n];
        for x in 0..n {
            hf[x + n * 5] = 4.0;
            wt[x + n * 5] = 5.0;
        }
        let mut ford = vec![false; n * n];
        for (z, h) in [(6, 4.6), (7, 4.7), (8, 4.8), (9, 5.2)] {
            hf[5 + n * z] = h;
            ford[5 + n * z] = true;
        }
        let mut wriv = vec![0u8; n * n];
        wriv[n * 5..n * 6].fill(1);
        // Act
        hold(&mut wt, &mut hf, &wriv, n, &ford, &[]);
        let again = hold(&mut wt, &mut hf, &wriv, n, &ford, &[]);
        // Assert: the ramp under the surface is water at the channel's level, the channel keeps it, nothing moves again
        assert_eq!(standing(&wt, &hf, n, &[]), 0);
        assert_eq!(again, 0, "the water came to rest");
        for z in 6..9 {
            assert!((wt[5 + n * z] - 5.0).abs() < 1e-6, "the ramp at z {z}: {}", wt[5 + n * z]);
        }
        assert!(wt[5 + n * 9] < 0.0, "the ramp over the water stays dry");
        assert!((wt[5 + n * 5] - 5.0).abs() < 1e-6);
    }

    #[test]
    fn a_fords_way_down_under_running_water_beside_it_goes_under_water_and_keeps_its_ground() {
        // Arrange: the same channel, the cut a road's
        let n = 10;
        let mut hf = vec![0.0f32; n * n];
        let mut wt = vec![-1.0f32; n * n];
        for x in 0..n {
            let level = 5.0 - x as f32 * 0.1;
            for z in 0..n {
                hf[x + n * z] = level + 0.5;
            }
            hf[x + n * 5] = level - 1.0;
            wt[x + n * 5] = level;
        }
        hf[3 + n * 4] = 4.0;
        let mut ford = vec![false; n * n];
        ford[3 + n * 4] = true;
        // Act
        hold(&mut wt, &mut hf, &vec![1; n * n], n, &ford, &[]);
        // Assert: the road keeps its ground under the water's level, the water keeps its fall
        assert_eq!(standing(&wt, &hf, n, &[]), 0);
        assert!((hf[3 + n * 4] - 4.0).abs() < 1e-6);
        assert!((wt[3 + n * 4] - wt[3 + n * 5]).abs() < 1e-6);
        assert!((wt[3 + n * 5] - 4.7).abs() < 1e-4);
    }

    /// A 40 m land tilted down toward x = 0 (5 m at its middle, 5 cm a metre) with a bowl `r` metres across and
    /// `depth` metres deep at its middle: the water spills over the bowl's low side.
    fn bowl(r: f32, depth: f32) -> Relief {
        let mut hf = vec![0f32; N * N];
        for z in 0..N {
            for x in 0..N {
                let d = ((x as f32 - 20.0).powi(2) + (z as f32 - 20.0).powi(2)).sqrt();
                let outer = 5.0 + 0.05 * (x as f32 - 20.0);
                hf[x + N * z] = if d < r { outer.min(5.0 - depth * (1.0 - d / r)) } else { outer };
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

    #[test]
    fn a_wide_deep_hollow_becomes_a_pond_under_its_rim() {
        let mut land = bowl(6.0, 1.5);
        let s = fill(&mut land, &map_cfg(), &[]);
        assert_eq!(s, BasinStats { ponds: 1, pits: 0 });
        assert!(land.wt[MID] > land.hf[MID], "water over the bottom");
        assert!(land.wt[MID] > 4.2 && land.wt[MID] < 4.6, "a quarter metre under the lip: {}", land.wt[MID]);
    }

    #[test]
    fn a_shallow_pit_fills_with_earth() {
        let mut land = bowl(3.0, 0.6);
        let s = fill(&mut land, &map_cfg(), &[]);
        assert_eq!(s, BasinStats { ponds: 0, pits: 1 });
        assert!(land.wt.iter().all(|&w| w < 0.0));
        assert!(land.hf[MID] > 4.7, "filled: {}", land.hf[MID]);
    }

    #[test]
    fn a_hollow_under_a_road_stays_dry() {
        let mut land = bowl(6.0, 1.5);
        let before = land.hf.clone();
        let mut road = vec![0u8; N * N];
        road[MID] = 1;
        let s = fill(&mut land, &map_cfg(), &road);
        assert_eq!(s, BasinStats::default());
        assert_eq!(land.hf, before);
        assert!(land.wt.iter().all(|&w| w < 0.0));
    }

    #[test]
    fn a_lake_bowl_finds_its_own_level() {
        let mut land = bowl(8.0, 2.5);
        land.wlake = vec![1; N * N];
        land.wt = vec![1.0; N * N]; // the relief's guess, forgotten
        let s = fill(&mut land, &map_cfg(), &[]);
        assert_eq!(s.ponds, 1);
        assert!(land.wt[MID] > 4.1 && land.wt[MID] < 4.5, "spills at its rim: {}", land.wt[MID]);
        assert!(land.wt[0] < 0.0, "the flat land round it is dry");
    }
}
