//! The big maps' buildings (porting phase 9c, src/world/layout.rs): a layout's map has its sites, its buildings and
//! their zones; the same seed makes the same plan; every built voxel of a zone stands on the ground through built
//! voxels; the slabs sit inside their zone.

use std::{collections::VecDeque, path::PathBuf};

use rustline::{
    config::GameConfig,
    world::{
        MapLand, VoxelMap,
        brickmap::VoxelKind,
        generate_map_with,
        geography::MapPick,
        plot::SiteKind,
    },
};

fn cfg() -> GameConfig {
    GameConfig::load(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("config/game.toml")).expect("config")
}

fn map(cfg: &GameConfig, biome: &str, layout: &str, seed: u32) -> (VoxelMap, MapLand) {
    let pick = MapPick::from_ids(Some(biome), Some(layout), Some("river"), Some("open"), None).expect("pick");
    generate_map_with(cfg, seed, &pick).expect("the map generates")
}

/// Built voxels of the zone's box (one voxel wider) that no path of built voxels links to a natural voxel.
fn floating(m: &VoxelMap, lo: [i32; 3], hi: [i32; 3]) -> usize {
    let w = &m.world;
    let [nx, ny, nz] = w.dims();
    let lo = [(lo[0] - 1).max(0), (lo[1] - 1).max(0), (lo[2] - 1).max(0)];
    let hi = [(hi[0] + 1).min(nx as i32), (hi[1] + 1).min(ny as i32), (hi[2] + 1).min(nz as i32)];
    let s = [(hi[0] - lo[0]) as usize, (hi[1] - lo[1]) as usize, (hi[2] - lo[2]) as usize];
    let idx = |x: i32, y: i32, z: i32| (x - lo[0]) as usize + s[0] * ((z - lo[2]) as usize + s[2] * (y - lo[1]) as usize);
    let built = |x: i32, y: i32, z: i32| w.kind(w.get(x, y, z).0) == VoxelKind::Built;
    let mut seen = vec![false; s[0] * s[1] * s[2]];
    let mut q = VecDeque::new();
    // Seeds: built voxels touching a natural voxel, or on the box's sides (they may lean on a neighbour outside).
    for y in lo[1]..hi[1] {
        for z in lo[2]..hi[2] {
            for x in lo[0]..hi[0] {
                if !built(x, y, z) {
                    continue;
                }
                let side = x == lo[0] || x == hi[0] - 1 || z == lo[2] || z == hi[2] - 1;
                let ground = [(0, -1, 0), (1, 0, 0), (-1, 0, 0), (0, 0, 1), (0, 0, -1), (0, 1, 0)]
                    .iter()
                    .any(|&(dx, dy, dz)| w.kind(w.get(x + dx, y + dy, z + dz).0) == VoxelKind::Natural);
                if side || ground || y == 0 {
                    seen[idx(x, y, z)] = true;
                    q.push_back((x, y, z));
                }
            }
        }
    }
    while let Some((x, y, z)) = q.pop_front() {
        for (dx, dy, dz) in [(1, 0, 0), (-1, 0, 0), (0, 1, 0), (0, -1, 0), (0, 0, 1), (0, 0, -1)] {
            let (a, b, c) = (x + dx, y + dy, z + dz);
            if a < lo[0] || b < lo[1] || c < lo[2] || a >= hi[0] || b >= hi[1] || c >= hi[2] {
                continue;
            }
            let i = idx(a, b, c);
            if !seen[i] && built(a, b, c) {
                seen[i] = true;
                q.push_back((a, b, c));
            }
        }
    }
    let mut n = 0;
    for y in lo[1]..hi[1] {
        for z in lo[2]..hi[2] {
            for x in lo[0]..hi[0] {
                if built(x, y, z) && !seen[idx(x, y, z)] {
                    n += 1;
                }
            }
        }
    }
    n
}

#[test]
fn a_villages_map_has_its_sites_buildings_and_zones() {
    let cfg = cfg();
    let (m, land) = map(&cfg, "forest", "villages", 1955);
    assert!(land.sites.len() >= 3, "start, fortress and outposts: {}", land.sites.len());
    assert!(land.made.places > 0, "the layout's villages");
    assert!(!land.buildings.is_empty(), "buildings soldiers can enter");
    assert!(m.zones.len() >= land.buildings.len(), "{} zones for {} buildings", m.zones.len(), land.buildings.len());
}

#[test]
fn the_same_seed_makes_the_same_buildings() {
    let cfg = cfg();
    let (a, la) = map(&cfg, "desert", "rural", 7);
    let (b, lb) = map(&cfg, "desert", "rural", 7);
    assert_eq!(la.sites, lb.sites);
    assert_eq!(la.buildings, lb.buildings);
    assert_eq!(la.made, lb.made);
    let za: Vec<_> = a.zones.iter().map(|z| (z.lo, z.hi, z.base, z.slabs.clone())).collect();
    let zb: Vec<_> = b.zones.iter().map(|z| (z.lo, z.hi, z.base, z.slabs.clone())).collect();
    assert_eq!(za, zb);
    assert_eq!(a.world.stats(), b.world.stats());
}

#[test]
fn every_built_voxel_stands_and_the_slabs_sit_in_their_zone() {
    let cfg = cfg();
    for (biome, layout) in [("ash", "city"), ("forest", "rural")] {
        let (m, _) = map(&cfg, biome, layout, 1955);
        assert!(!m.zones.is_empty(), "{layout}: zones");
        for z in &m.zones {
            assert!(z.lo[1] <= z.base && z.base <= z.hi[1], "{layout} {}: base {} in {:?}..{:?}", z.name, z.base, z.lo, z.hi);
            for w in z.slabs.windows(2) {
                assert!(w[0][0] <= w[1][0], "{layout} {}: slabs bottom to top {:?}", z.name, z.slabs);
            }
            for s in &z.slabs {
                assert!(s[0] < s[1] && s[0] >= z.lo[1] - 4 && s[1] <= z.hi[1] + 4, "{layout} {}: slab {s:?} in {:?}..{:?}", z.name, z.lo, z.hi);
            }
            let n = floating(&m, z.lo, z.hi);
            assert_eq!(n, 0, "{layout} {}: {n} built voxels hang in the air", z.name);
        }
    }
}

#[test]
fn the_road_runs_unbroken_from_the_start_to_the_fortress() {
    // Arrange, act
    let cfg = cfg();
    let (_, land) = map(&cfg, "forest", "villages", 1955);
    let main = &land.roads.main;
    let site = |k: SiteKind| land.sites.iter().find(|s| s.kind == k).expect("the site");
    // Assert: it starts at the start, ends at the fortress, and each cell touches the next
    assert!(main.len() > 40, "a road: {} cells", main.len());
    let (s, f) = (site(SiteKind::Start), site(SiteKind::Fortress));
    assert_eq!(main[0], [s.x, s.z]);
    assert_eq!(*main.last().unwrap(), [f.x, f.z]);
    for w in main.windows(2) {
        assert!((w[0][0] - w[1][0]).abs() <= 1 && (w[0][1] - w[1][1]).abs() <= 1, "a gap between {:?} and {:?}", w[0], w[1]);
    }
}

#[test]
fn a_road_climbs_no_more_than_a_metre_a_cell_and_its_fords_can_be_waded() {
    let cfg = cfg();
    // a ford lies level at its deepest crossing's bed (js carveRoad): where the river runs a little higher across it
    // the water is a little deeper than ford_depth, never as deep as the water nobody walks through
    let ford = cfg.pathing.deep_water_m;
    let mut fords = 0;
    for (biome, layout) in [("forest", "villages"), ("ice", "villages"), ("desert", "wild")] {
        let (_, land) = map(&cfg, biome, layout, 1955);
        let (l, n) = (&land.land, land.land.n);
        for p in &land.roads.paths {
            for w in p.windows(2) {
                let (a, b) = ((w[0][0] as usize) + n * (w[0][1] as usize), (w[1][0] as usize) + n * (w[1][1] as usize));
                let d = (l.hf[a] - l.hf[b]).abs();
                assert!(d <= 1.0 + 1e-3, "{biome}/{layout}: a step of {d} m along the road at {:?}", w[1]);
            }
        }
        for i in 0..n * n {
            if land.roads.mask[i] != 0 && l.wt[i] >= 0.0 && l.hf[i] < l.wt[i] {
                fords += 1;
                assert!(l.wt[i] - l.hf[i] < ford, "{biome}/{layout}: a ford {} m deep", l.wt[i] - l.hf[i]);
            }
        }
    }
    // (a lake the road runs through stays dry, as in the JS: the fords are the river's)
    assert!(fords > 0, "the roads cross the river by fords");
}
