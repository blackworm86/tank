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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::{
        geography::{MapSpec, tests::map_cfg},
        relief::Frame,
    };

    const N: usize = 40;
    const MID: usize = 20 + N * 20;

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
