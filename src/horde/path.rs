//! A hull's way (js/world.js `findPath` as `setDest` calls it for a vehicle @35266ce): A* over the 1 m cells, a step up
//! or down of at most 1 m (no jumping down a wall), no deep water, round the corners where the hull could not turn
//! (`avoidPts`, `veh_corner_r`) and the hulls standing still. The cells are returned one by one, not pulled straight:
//! the driver takes the shortcuts its whole hull fits along (`vehLine`).
//!
//! One thing more than the JS: a cell is open to a hull only when the ground within `rad x 0.6` of it stands within
//! `tank_step_max + 0.5` of the cell and nothing there is a built hard top (a wall, a roof). The JS hull found the gaps
//! too narrow for it only by wedging in them; the port's straight line through a gap a man fits wedged it for good.

use std::{cmp::Ordering, collections::BinaryHeap};

use bevy::prelude::*;

use crate::systems::pathing::{NavGrid, TOP_HARD};

/// What a hull's search needs.
#[derive(Clone, Debug, PartialEq)]
pub struct HullSearch {
    /// The hull's radius, metres.
    pub rad: f32,
    /// `tank_step_max`, metres.
    pub step_max: f32,
    /// `water_deep`, metres.
    pub deep: f32,
    /// Cells searched at most.
    pub max_nodes: usize,
    /// Points to keep off, and how far (`avoidPts`, `veh_corner_r`; standing hulls with their own reach).
    pub avoid: Vec<(Vec2, f32)>,
}

#[derive(PartialEq)]
struct Open {
    f: f32,
    c: usize,
}

impl Eq for Open {}

impl Ord for Open {
    fn cmp(&self, o: &Self) -> Ordering {
        o.f.total_cmp(&self.f).then_with(|| o.c.cmp(&self.c))
    }
}

impl PartialOrd for Open {
    fn partial_cmp(&self, o: &Self) -> Option<Ordering> {
        Some(self.cmp(o))
    }
}

const NEIGH: [(i32, i32); 8] = [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)];

/// The way from `from` to `to`, cell by cell, and whether it reaches the goal (else it ends at the cell nearest it).
/// `None` when `from` is off the grid.
pub fn hull_path(nav: &NavGrid, from: Vec2, to: Vec2, s: &HullSearch) -> Option<(Vec<Vec2>, bool)> {
    let [nx, nz] = nav.n;
    let cell = |p: Vec2| -> Option<(i32, i32)> {
        let c = (p / nav.cell_m).floor();
        (c.x >= 0.0 && c.y >= 0.0 && (c.x as usize) < nx && (c.y as usize) < nz).then_some((c.x as i32, c.y as i32))
    };
    let start = cell(from)?;
    let idx = |c: (i32, i32)| c.0 as usize + nx * c.1 as usize;
    let inside = |c: (i32, i32)| c.0 >= 0 && c.1 >= 0 && (c.0 as usize) < nx && (c.1 as usize) < nz;
    let centre = |c: (i32, i32)| Vec2::new((c.0 as f32 + 0.5) * nav.cell_m, (c.1 as f32 + 0.5) * nav.cell_m);
    let reach = ((s.rad * 0.6) / nav.cell_m).floor() as i32;
    let mut cache: Vec<u8> = vec![0; nx * nz]; // 0 unknown, 1 open, 2 shut
    let mut room = |c: (i32, i32)| -> bool {
        let i = idx(c);
        if cache[i] == 0 {
            let h0 = nav.top[i];
            let mut ok = nav.water[i] < s.deep;
            'r: for dz in -reach..=reach {
                for dx in -reach..=reach {
                    let q = (c.0 + dx, c.1 + dz);
                    if !ok || !inside(q) {
                        ok = false;
                        break 'r;
                    }
                    let j = idx(q);
                    if nav.made[j] == TOP_HARD || nav.water[j] >= s.deep || (nav.top[j] - h0).abs() > s.step_max + 0.5 {
                        ok = false;
                        break 'r;
                    }
                }
            }
            cache[i] = if ok { 1 } else { 2 };
        }
        cache[i] == 1
    };
    // a goal no hull stands on: the nearest open cell within 4
    let goal0 = cell(to.clamp(Vec2::ZERO, Vec2::new(nx as f32, nz as f32) * nav.cell_m - 0.01))?;
    let mut goal = None;
    'g: for r in 0..=4 {
        for dz in -r..=r {
            for dx in -r..=r {
                let q = (goal0.0 + dx, goal0.1 + dz);
                if dx.abs().max(dz.abs()) == r && inside(q) && room(q) {
                    goal = Some(q);
                    break 'g;
                }
            }
        }
    }
    let goal = goal.unwrap_or(goal0);
    let shun = |p: Vec2| s.avoid.iter().any(|(a, r)| a.distance_squared(p) < r * r && a.distance_squared(from) >= r * r);
    let h = |c: (i32, i32)| ((c.0 - goal.0) as f32).hypot((c.1 - goal.1) as f32) * nav.cell_m;
    let mut g = vec![f32::INFINITY; nx * nz];
    let mut back = vec![u32::MAX; nx * nz];
    let mut heap = BinaryHeap::new();
    g[idx(start)] = 0.0;
    heap.push(Open { f: h(start), c: idx(start) });
    let (mut best, mut best_h) = (start, h(start));
    let mut found = false;
    let mut opened = 0;
    while let Some(Open { c, .. }) = heap.pop() {
        let cc = ((c % nx) as i32, (c / nx) as i32);
        if cc == goal {
            found = true;
            break;
        }
        let hc = h(cc);
        if hc < best_h {
            (best, best_h) = (cc, hc);
        }
        opened += 1;
        if opened > s.max_nodes {
            break;
        }
        for (dx, dz) in NEIGH {
            let q = (cc.0 + dx, cc.1 + dz);
            if !inside(q) || !room(q) || shun(centre(q)) {
                continue;
            }
            // a diagonal does not cut a corner
            if dx != 0 && dz != 0 && !(room((cc.0 + dx, cc.1)) && room((cc.0, cc.1 + dz))) {
                continue;
            }
            let j = idx(q);
            if (nav.top[j] - nav.top[c]).abs() > 1.0 {
                continue;
            }
            let cost = if dx != 0 && dz != 0 { std::f32::consts::SQRT_2 } else { 1.0 } * nav.cell_m;
            if g[c] + cost < g[j] {
                g[j] = g[c] + cost;
                back[j] = c as u32;
                heap.push(Open { f: g[j] + h(q), c: j });
            }
        }
    }
    let end = if found { goal } else { best };
    let mut cells = vec![end];
    let mut i = idx(end);
    while back[i] != u32::MAX {
        i = back[i] as usize;
        cells.push(((i % nx) as i32, (i / nx) as i32));
    }
    cells.reverse();
    let mut out: Vec<Vec2> = cells.into_iter().skip(1).map(centre).collect();
    if found && let Some(l) = out.last_mut() {
        *l = to;
    }
    if out.is_empty() {
        out.push(centre(end));
    }
    Some((out, found))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn search(rad: f32) -> HullSearch {
        HullSearch { rad, step_max: 1.5, deep: 1.3, max_nodes: 20_000, avoid: Vec::new() }
    }

    /// 60 m square; a wall (hard, 4 m) along x = 30 for z < 50 with a 2 m gap at z 20..22, open past z = 50.
    fn grid() -> NavGrid {
        let mut nav = NavGrid::flat(60, 1.0);
        for z in 0..50 {
            if (20..22).contains(&z) {
                continue;
            }
            let i = 30 + 60 * z;
            nav.top[i] = 5.0;
            nav.made[i] = TOP_HARD;
        }
        nav
    }

    #[test]
    fn a_man_sized_gap_is_no_way_for_a_hull_which_drives_round_the_wall() {
        let nav = grid();
        let (way, ok) = hull_path(&nav, Vec2::new(20.0, 21.0), Vec2::new(40.0, 21.0), &search(2.5)).unwrap();
        assert!(ok);
        assert!(way.iter().any(|p| p.y > 50.0), "round the end of the wall, not through the 2 m gap");
        assert!(way.windows(2).all(|w| w[0].distance(w[1]) < 1.6), "cell by cell (the last the goal itself): {:?}", way.windows(2).find(|w| w[0].distance(w[1]) >= 1.6));
        let (narrow, ok) = hull_path(&nav, Vec2::new(20.0, 21.0), Vec2::new(40.0, 21.0), &search(1.2)).unwrap();
        assert!(ok && narrow.iter().all(|p| p.y < 30.0), "a bike's hull (0.72 m reach) takes the gap");
    }

    #[test]
    fn a_corner_to_avoid_sends_it_another_way_and_no_way_ends_nearest() {
        let nav = grid();
        let mut s = search(1.2);
        s.avoid = vec![(Vec2::new(30.5, 21.0), 3.0)];
        let (way, ok) = hull_path(&nav, Vec2::new(20.0, 21.0), Vec2::new(40.0, 21.0), &s).unwrap();
        assert!(ok && way.iter().any(|p| p.y > 50.0), "the gap is shunned");
        let mut boxed = NavGrid::flat(20, 1.0);
        for k in 0..20 {
            for i in [10 + 20 * k, k + 20 * 10] {
                boxed.top[i] = 6.0;
                boxed.made[i] = TOP_HARD;
            }
        }
        let (way, ok) = hull_path(&boxed, Vec2::new(4.0, 4.0), Vec2::new(16.0, 16.0), &search(1.0)).unwrap();
        assert!(!ok);
        assert!(way.last().unwrap().distance(Vec2::new(9.0, 9.0)) < 2.5, "the corner nearest the goal: {:?}", way.last());
    }
}
