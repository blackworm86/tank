//! Where the big maps' trees grow (porting phase 9d; js/world.js `plantTrees` at commit 35266ce; terrain rules v3 T9,
//! phase 10): thick where the forest noise is high, a few lone trees elsewhere; never on a road or beside one, in water,
//! on a slope, inside anything built or kept, beside another tree, or near a site. Each tree is a 1 m cell; its look
//! (conifer, broadleaf or dead, its size and bearing) comes from the same hashes of its cell as the JS's drawing.
//!
//! T9 (phase 10): the woods follow the land. The forest noise is read through a turned and warped frame (value noise
//! on its own lattice leaves edges along the axes) and its threshold moves with the ground: down by the water (the
//! water's mask blurred, round, not the 4-neighbour distance whose contours are diamonds at 45 degrees) and in the
//! valleys (the ground under the mean of its surroundings), up on the ridges, and the trees thin on steep slopes. In
//! front of a door and beside a building's walls, where its windows and loopholes look out, nothing grows.

use super::{
    noise::{fbm, hash2, smooth},
    plot::{Plot, SiteKind},
};

/// A box blur of `src` (`n` × `n`), `r` cells each side, `passes` times (three come near a Gaussian of
/// `r` × 1.4 cells): round contours from a mask, a mean of the ground round each cell.
#[must_use]
pub fn box_blur(src: &[f32], n: usize, r: usize, passes: u32) -> Vec<f32> {
    let mut a = src.to_vec();
    let mut b = vec![0.0f32; a.len()];
    if n == 0 || a.len() != n * n {
        return a;
    }
    let r = r as i64;
    for _ in 0..passes {
        for axis in 0..2 {
            for row in 0..n {
                let at = |k: i64| -> usize {
                    let k = k.clamp(0, n as i64 - 1) as usize;
                    if axis == 0 { k + n * row } else { row + n * k }
                };
                let mut s: f32 = (-r..=r).map(|k| a[at(k)]).sum();
                for k in 0..n as i64 {
                    b[at(k)] = s / (2 * r + 1) as f32;
                    s += a[at(k + r + 1)] - a[at(k - r)];
                }
            }
            std::mem::swap(&mut a, &mut b);
        }
    }
    a
}

/// T9 (phase 10): the ground's pull on the woods at each cell, as a shift of the forest noise's threshold: up by the
/// water and in the valleys, down on the ridges. Shared with the quality report's density bands.
#[must_use]
pub fn ground_shift(p: &Plot) -> Vec<f32> {
    let n = p.n as usize;
    let c = &p.cfg;
    let l = &*p.land;
    let water: Vec<f32> = (0..n * n).map(|i| f32::from(l.wt[i] >= 0.0 && l.wt[i] > l.hf[i])).collect();
    let wet = box_blur(&water, n, (c.tree_water_m / 2.0).round().max(1.0) as usize, 3);
    let mean = box_blur(&l.hf, n, (c.tree_valley_m / 2.0).round().max(1.0) as usize, 3);
    (0..n * n)
        .map(|i| {
            let near_water = (wet[i] * 4.0).min(1.0);
            let valley = (mean[i] - l.hf[i]).clamp(-4.0, 4.0);
            c.tree_water_k as f32 * near_water + c.tree_valley_k as f32 * valley
        })
        .collect()
}

/// T9 (phase 10): a building's clearance round its walls (its windows, its loopholes) and in front of its door.
#[must_use]
pub fn kept_clear(p: &Plot) -> Vec<bool> {
    let n = p.n;
    let mut clear = vec![false; (n * n) as usize];
    let (wall, door) = (p.cfg.tree_wall_m.round() as i32, p.cfg.tree_door_m.round() as i32);
    let mut mark = |x0: i32, z0: i32, x1: i32, z1: i32| {
        for z in z0.max(0)..z1.min(n) {
            for x in x0.max(0)..x1.min(n) {
                clear[(x + n * z) as usize] = true;
            }
        }
    };
    for b in &p.buildings {
        mark(b.x0 - wall, b.z0 - wall, b.x0 + b.w + wall, b.z0 + b.d + wall);
        mark(b.door[0] - door, b.door[1] - door, b.door[0] + door + 1, b.door[1] + door + 1);
    }
    clear
}

/// Plants the trees of a planned map: `forest` is the map's share under woods (the biome's, by the layout).
pub fn plant(p: &Plot, forest: f64, ns: i32) -> Vec<[i32; 2]> {
    let n = p.n;
    let nu = n as usize;
    let mut tree = vec![false; (n * n) as usize];
    let mut out = Vec::new();
    let (lo, hi) = (0.62 - forest * 0.22, 0.66 - forest * 0.22);
    let shift = ground_shift(p);
    let clear = kept_clear(p);
    let hf = &p.land.hf;
    // the forest noise's frame: turned off the lattice's axes and warped
    let (ca, sa) = (TURN.cos(), TURN.sin());
    for z in 2..n - 2 {
        for x in 2..n - 2 {
            let i = p.idx(x, z);
            let h = p.ground(x, z);
            if p.wet(i, h, 1.0) || p.bld[i] || p.keep[i] || p.stand[i] || p.sown[i] != 0 || clear[i] {
                continue;
            }
            let mut bad = false;
            'near: for dz in -2..=2 {
                for dx in -2..=2 {
                    let j = p.idx(x + dx, z + dz);
                    let close = dx.abs() <= 1 && dz.abs() <= 1;
                    if p.road[j] != 0 || (close && (p.col_top(x + dx, z + dz) - h).abs() > 1) || (close && (dx != 0 || dz != 0) && tree[j]) {
                        bad = true;
                        break 'near;
                    }
                }
            }
            if bad {
                continue;
            }
            if p.sites.iter().any(|s| {
                let r = if s.kind == SiteKind::Fortress { 24 } else { 16 };
                (s.x - x).pow(2) + (s.z - z).pow(2) < r * r
            }) {
                continue;
            }
            let (fx, fz) = (f64::from(x), f64::from(z));
            let (u, v) = (fx * ca - fz * sa, fx * sa + fz * ca);
            let (wu, wv) = (fbm(fx / 41.0, fz / 41.0, ns + 31, 2) - 0.5, fbm(fx / 41.0, fz / 41.0, ns + 37, 2) - 0.5);
            let f = fbm((u + WARP_M * wu) / 26.0, (v + WARP_M * wv) / 26.0, ns + 21, 3);
            // the slope over a metre each way: the trees thin past `tree_steep`
            let iu = i as usize;
            let slope = f64::from((hf[iu + 1] - hf[iu - 1]).hypot(hf[iu + nu] - hf[iu - nu]) / 2.0);
            let thin = 1.0 - smooth(p.cfg.tree_steep * 0.5, p.cfg.tree_steep, slope) * 0.85;
            let pr = (smooth(lo, hi, f + f64::from(shift[iu])) * p.cfg.forest_density + p.cfg.tree_scatter) * thin;
            if hash2(x, z, ns + 23) >= pr {
                continue;
            }
            tree[iu] = true;
            out.push([x, z]);
        }
    }
    out
}

/// P4 (design/percezione-informazione.md §2.3): the bushes of a planned map, where a still man hides: the woods'
/// undergrowth round the `trees` (`bush_ring` a cell within `bush_ring_m` of a trunk) and patches of scrub in the
/// open (`bush_patches` of the ground, `bush_patch_density` a cell in them). Never on a road, in water, on a trunk,
/// inside anything built or kept, before a door or beside a wall, nor near a site, as the trees.
pub fn undergrowth(p: &Plot, trees: &[[i32; 2]], ns: i32) -> Vec<[i32; 2]> {
    let n = p.n;
    let nu = n as usize;
    let c = &p.cfg;
    // the cells within the ring's reach of a trunk, and the trunks
    let ring = c.bush_ring_m.round().max(0.0) as i32;
    let mut near = vec![false; nu * nu];
    let mut trunk = vec![false; nu * nu];
    for t in trees {
        trunk[p.idx(t[0], t[1])] = true;
        for dz in -ring..=ring {
            for dx in -ring..=ring {
                let (x, z) = (t[0] + dx, t[1] + dz);
                if (0..n).contains(&x) && (0..n).contains(&z) {
                    near[p.idx(x, z)] = true;
                }
            }
        }
    }
    let clear = kept_clear(p);
    // the scrub noise rarely tops 0.7: a patch where it tops 0.7 less `bush_patches`
    let lo = 0.7 - c.bush_patches;
    let mut out = Vec::new();
    for z in 2..n - 2 {
        for x in 2..n - 2 {
            let i = p.idx(x, z);
            let h = p.ground(x, z);
            if trunk[i] || p.road[i] != 0 || p.wet(i, h, 1.0) || p.bld[i] || p.keep[i] || p.stand[i] || p.sown[i] != 0 || clear[i] {
                continue;
            }
            if p.sites.iter().any(|s| {
                let r = if s.kind == SiteKind::Fortress { 24 } else { 16 };
                (s.x - x).pow(2) + (s.z - z).pow(2) < r * r
            }) {
                continue;
            }
            let patch = c.bush_patches > 0.0 && fbm(f64::from(x) / 17.0, f64::from(z) / 17.0, ns + 41, 3) > lo;
            let pr = (if near[i] { c.bush_ring } else { 0.0 }).max(if patch { c.bush_patch_density } else { 0.0 });
            if pr > 0.0 && hash2(x, z, ns + 43) < pr {
                out.push([x, z]);
            }
        }
    }
    out
}

/// T9 (phase 10): how far the forest noise's frame is turned off the lattice (radians, an angle far from 0 and 45°).
const TURN: f64 = 0.6435;

/// T9 (phase 10): how far a slow noise pushes the forest noise's frame, metres.
const WARP_M: f64 = 14.0;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_blurred_point_spreads_round_not_into_a_diamond() {
        // Arrange: one cell in the middle of 41 x 41
        let n = 41;
        let mut m = vec![0.0f32; n * n];
        m[20 + n * 20] = 1.0;
        // Act
        let b = box_blur(&m, n, 3, 3);
        // Assert: as much at 8 cells along an axis as at the same distance along the diagonal (a 4-neighbour
        // distance would give the diagonal far less), and the whole kept
        let axis = b[28 + n * 20];
        let diag = b[(20 + 6) + n * (20 + 6)]; // 8.5 cells off
        assert!(axis > 0.0 && diag > 0.0);
        assert!((axis / diag - 1.0).abs() < 0.6, "axis {axis} diagonal {diag}");
        let sum: f32 = b.iter().sum();
        assert!((sum - 1.0).abs() < 1e-3, "mass kept: {sum}");
    }
}
