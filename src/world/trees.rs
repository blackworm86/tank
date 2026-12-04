//! Where the big maps' trees grow (porting phase 9d; js/world.js `plantTrees` at commit 35266ce): thick where the
//! forest noise is high, a few lone trees elsewhere; never on a road or beside one, in water, on a slope, inside
//! anything built or kept, beside another tree, or near a site. Each tree is a 1 m cell; its look (conifer,
//! broadleaf or dead, its size and bearing) comes from the same hashes of its cell as the JS's drawing.

use super::{
    noise::{fbm, hash2, smooth},
    plot::{Plot, SiteKind},
};

/// Plants the trees of a planned map: `forest` is the map's share under woods (the biome's, by the layout).
pub fn plant(p: &Plot, forest: f64, ns: i32) -> Vec<[i32; 2]> {
    let n = p.n;
    let mut tree = vec![false; (n * n) as usize];
    let mut out = Vec::new();
    let (lo, hi) = (0.62 - forest * 0.22, 0.66 - forest * 0.22);
    for z in 2..n - 2 {
        for x in 2..n - 2 {
            let i = p.idx(x, z);
            let h = p.ground(x, z);
            if p.wet(i, h, 1.0) || p.bld[i] || p.keep[i] || p.stand[i] || p.sown[i] != 0 {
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
            let f = fbm(f64::from(x) / 26.0, f64::from(z) / 26.0, ns + 21, 3);
            let pr = smooth(lo, hi, f) * p.cfg.forest_density + p.cfg.tree_scatter;
            if hash2(x, z, ns + 23) >= pr {
                continue;
            }
            tree[i] = true;
            out.push([x, z]);
        }
    }
    out
}
