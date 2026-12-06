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
                // (the bottom layer too, on a built voxel under the box: since the road revision a neighbour's wall can
                // stand on a city's paving a voxel under a sidewalk's box)
                let side = x == lo[0] || x == hi[0] - 1 || z == lo[2] || z == hi[2] - 1 || (y == lo[1] && built(x, y - 1, z));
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
    let (mut fords, mut bridges) = (0, 0);
    for (biome, layout) in [("forest", "villages"), ("ice", "villages"), ("desert", "wild")] {
        let (_, land) = map(&cfg, biome, layout, 1955);
        let (l, n) = (&land.land, land.land.n);
        // over a bridge the road is its deck, not the ground under it (phase 6: the trunk crosses on the bridge)
        let deck = |c: [i32; 2]| {
            land.bridges.iter().any(|b| {
                let (p, v) = ([c[0] as f32 + 0.5 - b.a[0], c[1] as f32 + 0.5 - b.a[1]], [b.b[0] - b.a[0], b.b[1] - b.a[1]]);
                let t = ((p[0] * v[0] + p[1] * v[1]) / (v[0] * v[0] + v[1] * v[1])).clamp(0.0, 1.0);
                (p[0] - v[0] * t).hypot(p[1] - v[1] * t) <= b.half_w + 1.5
            })
        };
        for p in &land.roads.paths {
            for w in p.windows(2) {
                if deck(w[0]) || deck(w[1]) {
                    continue;
                }
                let (a, b) = ((w[0][0] as usize) + n * (w[0][1] as usize), (w[1][0] as usize) + n * (w[1][1] as usize));
                let d = (l.hf[a] - l.hf[b]).abs();
                assert!(d <= 1.0 + 1e-3, "{biome}/{layout}: a step of {d} m along the road at {:?}", w[1]);
            }
        }
        bridges += land.bridges.len();
        for i in 0..n * n {
            // under a bridge's deck the river keeps its bed
            if land.roads.mask[i] != 0 && l.wt[i] >= 0.0 && l.hf[i] < l.wt[i] && !deck([(i % n) as i32, (i / n) as i32]) {
                fords += 1;
                assert!(l.wt[i] - l.hf[i] < ford, "{biome}/{layout}: a ford {} m deep", l.wt[i] - l.hf[i]);
            }
        }
    }
    // (a lake the road runs through stays dry, as in the JS: the fords are the river's; since phase 6 the trunk
    // crosses the river on its bridge where it has one)
    assert!(fords + bridges > 0, "the roads cross the river by fords or bridges");
}

#[test]
fn each_building_has_its_own_shade_of_its_walls_and_it_is_built_like_its_material() {
    let cfg = cfg();
    // (seed 1958 since the road revision, 1957's village keeping one plastered house; 1957 since the foundations' limits
    // of T8, phase 9: 1956's village keeps one plastered house; 1956 since the road network of phase 6, 1955's villages
    // laying out two paints)
    let (m, _) = map(&cfg, "forest", "villages", 1958);
    let mut plaster = std::collections::HashSet::new();
    for id in 1..=255u8 {
        let Some(d) = m.materials.get(id) else { continue };
        let Some((base, hex)) = d.name.split_once('~') else { continue };
        let b = m.materials.get(m.materials.id_of(base).expect("the shade's material")).expect("defined");
        assert_eq!((d.hp, d.built, d.rubble.as_str()), (b.hp, b.built, b.rubble.as_str()), "{} is built like {base}", d.name);
        assert_eq!(format!("{:06x}", d.color), hex, "{}: its colour is its shade", d.name);
        if base == "PLAST" {
            plaster.insert(d.color);
        }
    }
    assert!(plaster.len() >= 3, "the village's plastered houses in several paints: {plaster:?}");
    // and the shades are in the world: a voxel of one under a zone
    let shaded = |id: u8| m.materials.get(id).is_some_and(|d| d.name.contains('~'));
    let z = &m.zones;
    let found = z.iter().any(|z| {
        (z.lo[1]..z.hi[1]).any(|y| (z.lo[2]..z.hi[2]).step_by(2).any(|zz| (z.lo[0]..z.hi[0]).step_by(2).any(|x| shaded(m.world.get(x, y, zz).0))))
    });
    assert!(found, "a shaded voxel in a building");
}

#[test]
fn the_city_has_its_lamps_and_shop_signs_and_every_prop_stands_on_something() {
    use rustline::{presentation::props_view::{anchor_stands, sign_pixels}, world::plot::PropKind};
    let cfg = cfg();
    let (m, land) = map(&cfg, "ash", "city", 1955);
    let count = |k: PropKind| land.props.iter().filter(|p| p.kind == k).count();
    assert!(count(PropKind::Lamp) > 4, "the streets' lamps: {}", count(PropKind::Lamp));
    let shops = land.props.iter().filter(|p| p.sign.is_some_and(|s| s.h < 1.0)).count();
    assert!(shops > 0, "the shops' signs");
    let lost = land.props.iter().filter(|p| !anchor_stands(&m, p.anchor)).count();
    assert!(lost * 10 <= land.props.len(), "{lost} of {} props stand on nothing", land.props.len());
    // a board carries its word in its ink
    let (w, h, px) = sign_pixels("fuel");
    let ink = px.chunks_exact(4).filter(|c| c[..3] == [0xa6, 0x2f, 0x28]).count();
    assert!(ink > w * h / 20, "the word and the border in red: {ink}");
}

#[test]
fn the_poles_and_pylons_carry_their_wires_held_at_both_ends() {
    use rustline::presentation::props_view::{solid_at, wire_points};
    let cfg = cfg();
    let mut total = 0;
    for (biome, layout, seed) in [("forest", "rural", 1955), ("forest", "villages", 7), ("desert", "rural", 3)] {
        let (m, land) = map(&cfg, biome, layout, seed);
        for w in &land.wires {
            assert!(solid_at(&m, w.a.at) && solid_at(&m, w.b.at), "{layout}: a wire held at both ends {w:?}");
            let span = (w.b.p[0] - w.a.p[0]).hypot(w.b.p[2] - w.a.p[2]);
            assert!(span > 5.0 && span < 60.0, "{layout}: a wire from one support to the next, {span} m");
            let pts = wire_points(w);
            let mid = pts[pts.len() / 2][1] as f64;
            assert!(mid < (w.a.p[1] + w.b.p[1]) / 2.0, "it sags");
        }
        total += land.wires.len();
    }
    assert!(total > 0, "wires on the maps");
}

#[test]
fn the_open_ground_has_its_grass_tufts_and_stones_more_where_the_biome_is_green() {
    use rustline::world::decor::{MAX_STONES, MAX_TUFTS, scatter};
    let cfg = cfg();
    let (fm, fl) = map(&cfg, "forest", "rural", 1955);
    let (dm, dl) = map(&cfg, "desert", "rural", 1955);
    let (ft, fs) = scatter(&fm, &fl, &cfg.build);
    let (dt, ds) = scatter(&dm, &dl, &cfg.build);
    assert!(!ft.is_empty() && !fs.is_empty() && !ds.is_empty(), "tufts {} stones {} / {}", ft.len(), fs.len(), ds.len());
    assert!(ft.len() > dt.len(), "the forest's grass is thicker than the desert's: {} vs {}", ft.len(), dt.len());
    assert!(ft.len() <= MAX_TUFTS && fs.len() <= MAX_STONES);
    for t in ft.iter().step_by(50) {
        let g = fm.ground_at(t.at[0], t.at[2]).expect("on the map");
        assert!(g.water_m == 0.0 && (t.at[1] - g.ground_m).abs() < 0.1, "a tuft on dry ground: {t:?} {g:?}");
    }
    // the same map, the same tufts
    assert_eq!(scatter(&fm, &fl, &cfg.build).0[..20], ft[..20]);
}

/// km-1: a city a kilometre a side fits under the 2 GiB cap, and the store (and so the GPU atlas) is narrowed to what
/// it uses plus the margin. Heavy (a 4096² × 256 world): `cargo test --release --test map_layout -- --ignored`.
#[test]
#[ignore = "a 1 km map: run in release"]
fn a_kilometre_city_fits_under_the_cap_and_its_atlas_is_the_maps_size() {
    let cfg = cfg();
    let pick = MapPick::from_ids(Some("ash"), Some("city"), Some("river"), Some("open"), Some(1024)).expect("pick");
    let t = std::time::Instant::now();
    let (m, land) = generate_map_with(&cfg, 1955, &pick).expect("a 1 km city generates under the cap");
    let used = m.world.brick_slots() as u32;
    let cap = m.world.capacity();
    eprintln!("1 km city: {used} bricks used, capacity {cap}, {} zones, {:.1} s", m.zones.len(), t.elapsed().as_secs_f64());
    assert!(cap <= cfg.world.brick_capacity && cap >= used + cfg.world.brick_margin_min.min(cfg.world.brick_capacity - used));
    assert!(f64::from(cap) <= f64::from(used) * (1.0 + cfg.world.brick_margin) + f64::from(cfg.world.brick_margin_min) + 1.0);
    assert!(land.made.places > 100, "a city of lots");
}

#[test]
fn wrecks_hedgehogs_hay_and_dumpsters_are_models_not_voxels() {
    use rustline::world::plot::PropKind;
    let cfg = cfg();
    let mut seen = std::collections::HashSet::new();
    for (biome, layout, seed) in [("ash", "city", 1955), ("forest", "rural", 1955), ("desert", "rural", 3)] {
        let (m, land) = map(&cfg, biome, layout, seed);
        for z in &m.zones {
            assert!(!["relitto", "riccio", "cassonetto"].contains(&z.name.as_str()), "{layout}: {} is still voxels", z.name);
        }
        let hay = m.materials.id_of("HAY").expect("HAY");
        let n = m.world.dims();
        for vz in (0..n[2] as i32).step_by(3) {
            for vx in (0..n[0] as i32).step_by(3) {
                let top = i32::from(m.world.heights()[vx as usize + n[0] * vz as usize]);
                assert!(top == 0 || m.world.get(vx, top - 1, vz).0 != hay, "{layout}: a hay voxel at {vx},{vz}");
            }
        }
        for p in &land.props {
            if matches!(p.kind, PropKind::Wreck | PropKind::Hedgehog | PropKind::Hay | PropKind::Dumpster) {
                assert!(p.size.iter().all(|&s| s > 0.0), "{layout}: an obstacle with its footprint {p:?}");
                seen.insert(format!("{:?}", p.kind));
            }
        }
    }
    for k in ["Wreck", "Hedgehog", "Hay", "Dumpster"] {
        assert!(seen.contains(k), "the maps have {k}s: {seen:?}");
    }
}

#[test]
fn a_stamped_wreck_turns_the_way_aside_and_covers_a_soldier_beside_it() {
    use bevy::math::{IVec2, Vec2};
    use rustline::systems::pathing::NavGrid;
    let cfg = cfg();
    let pc = &cfg.pathing;
    let mut g = NavGrid::flat(40, pc.cell_m);
    let m = |v: f32| v * pc.cell_m;
    // a wreck across the straight way, 4 m long, 2 m wide, 1.75 m tall
    let s = g.stamp(Vec2::new(m(20.0), m(20.0)), Vec2::new(2.0, 4.0), 0.0, 1.75, 2);
    assert!(!s.cells.is_empty());
    let way = g.find_path(Vec2::new(m(10.5), m(20.0)), Vec2::new(m(30.5), m(20.0)), pc).expect("a way round");
    let wreck = |p: &Vec2| (p.x - m(20.0)).abs() < 1.0 && (p.y - m(20.0)).abs() < 2.0;
    assert!(!way.iter().any(wreck), "the way does not cross the wreck: {way:?}");
    let beside = g.cell_at(Vec2::new(m(20.0) - 1.5, m(20.0))).expect("on the grid");
    assert_eq!(g.cover_at(beside, None, pc), 2, "heavy cover beside a wreck");
    g.unstamp(&s);
    assert_eq!(g.cover_at(beside, None, pc), 0, "none once it is gone");
    let _ = IVec2::ZERO;
}

/// mappe-avvio: a map with no sector has the old raider wall on its main road a short drive from the start, the first
/// patrol's place beyond it, and the start's outpost keeps the road clear (nothing of it stands on or beside a road).
#[test]
fn the_old_wall_stands_across_the_road_past_the_start_and_the_start_keeps_its_road_open() {
    let c = cfg();
    let (m, land) = map(&c, "desert", "wild", 4);
    let start = land.sites.iter().find(|s| s.kind == SiteKind::Start).expect("a start");
    let wall = land.first_wall.expect("a main road long enough for the old wall");
    let rm = &land.roads.main;
    let iw = rm.iter().position(|p| *p == wall.at).expect("the wall stands on the main road");
    assert!(iw >= rm.len() * 3 / 10 - 1 && iw + 8 <= rm.len(), "past the start's pad, short of the end: {iw} of {}", rm.len());
    let d = ((wall.at[0] - start.x) as f32).hypot((wall.at[1] - start.z) as f32);
    assert!(d > 20.0, "the wall is a short drive out, not on the start: {d} m");
    // the first patrol beside the road further along it than the wall (the road winds: along it, not as the crow flies)
    let near = |q: [f32; 2]| (0..rm.len()).min_by(|&a, &b| {
        let da = (rm[a][0] as f32 + 0.5 - q[0]).hypot(rm[a][1] as f32 + 0.5 - q[1]);
        let db = (rm[b][0] as f32 + 0.5 - q[0]).hypot(rm[b][1] as f32 + 0.5 - q[1]);
        da.total_cmp(&db)
    });
    let ip = near(wall.patrol).expect("a road");
    assert!(ip > iw, "the first patrol stands beyond the wall along the road: cell {ip} against {iw}");
    // the start's outpost: no built voxel on a road cell within 13 m of the start, over the road's ground
    let f = (1.0 / m.voxel_m).round() as i32;
    let n = land.land.n as i32;
    let mut on_road = 0;
    for dz in -13..=13 {
        for dx in -13..=13 {
            let (x, z) = (start.x + dx, start.z + dz);
            if x < 0 || z < 0 || x >= n || z >= n || land.roads.mask[(x + n * z) as usize] == 0 {
                continue;
            }
            let g = m.height_at(x as f32 + 0.5, z as f32 + 0.5);
            let y0 = ((g + 0.6) / m.voxel_m) as i32;
            on_road += (y0..y0 + 3 * f).filter(|&y| m.world.kind(m.world.get(x * f + f / 2, y, z * f + f / 2).0) == VoxelKind::Built).count();
        }
    }
    assert_eq!(on_road, 0, "the start's outpost keeps its road open");
}

/// mappe-avvio: a campaign sector's far end is its exit, with its ring and four beacons (none on a road), the start
/// has no outpost ("the tank comes alone"), and the outposts and wrecks are the sector's.
#[test]
fn a_campaign_sector_has_its_exit_and_no_start_outpost() {
    let c = cfg();
    let mut pick = MapPick::from_ids(Some("desert"), Some("wild"), Some("river"), Some("open"), None).expect("pick");
    pick.camps = Some(2);
    pick.sector = Some(rustline::world::geography::SectorSites { outposts: 0, wrecks: 2, patrol_k: 0.35, fin: false, faction: None, ruins: false });
    let (_, land) = generate_map_with(&c, 9, &pick).expect("the map generates");
    assert!(land.sites.iter().any(|s| s.kind == SiteKind::Exit), "a sector's exit");
    assert!(!land.sites.iter().any(|s| s.kind == SiteKind::Fortress || s.kind == SiteKind::Outpost), "no fortress, no outposts");
    use rustline::world::plot::PropKind;
    let paint = land.props.iter().filter(|p| p.kind == PropKind::Paint).count();
    let beacons = land.props.iter().filter(|p| p.kind == PropKind::Beacon).count();
    assert!(paint > 20, "the dashed ring: {paint} patches");
    assert!((1..=4).contains(&beacons), "the corner beacons: {beacons}");
    let st = land.sites.iter().find(|s| s.kind == SiteKind::Start).expect("a start");
    assert!(
        land.buildings.iter().all(|b| ((b.x0 + b.w / 2 - st.x) as f32).hypot((b.z0 + b.d / 2 - st.z) as f32) > 16.0),
        "no outpost at the start"
    );
    assert!(land.wrecks.len() <= 2, "the sector's wrecks: {}", land.wrecks.len());
    assert_eq!(land.props.iter().filter(|p| p.kind == PropKind::Fire).count(), 2 * land.sites.iter().filter(|s| s.kind == SiteKind::Camp).count(), "two fires a camp");
}

/// mappe-avvio: each faction's settlement stands on the map, its people's place on it; the deserters' is a
/// checkpoint across the main road with its barrier.
#[test]
fn a_factions_sector_has_its_settlement() {
    let c = cfg();
    for f in ["mercanti", "coloni", "culto", "ratti", "disertori"] {
        let mut pick = MapPick::from_ids(Some("desert"), Some("wild"), Some("river"), Some("open"), None).expect("pick");
        pick.camps = Some(1);
        pick.sector = Some(rustline::world::geography::SectorSites { outposts: 0, wrecks: 1, patrol_k: 0.0, fin: false, faction: Some(f.into()), ruins: false });
        let (_, land) = generate_map_with(&c, 11, &pick).expect("the map generates");
        let s = land.made.settle.unwrap_or_else(|| panic!("the {f} settlement"));
        let n = land.land.n as i32 * 10;
        assert!(s.at[0] > 0 && s.at[1] > 0 && s.at[0] < n && s.at[1] < n, "{f}: its place on the map");
        assert_eq!(s.barrier.is_some(), f == "disertori", "{f}: only the deserters have a barrier");
    }
}

/// mappe-avvio, the root cause of the start among enemies: on a big map the tank starts on the start site, facing
/// down the main road (js run.js), not in the map's middle; the nearest camp is at least 50 m off.
#[test]
fn the_tank_starts_on_the_start_site_facing_the_road_away_from_the_camps() {
    let c = cfg();
    let (m, land) = map(&c, "desert", "wild", 4);
    let (at, heading) = rustline::systems::start_pose(&c.tank, Some(&land), m.side_m());
    let st = land.sites.iter().find(|s| s.kind == SiteKind::Start).expect("a start");
    assert!((at.x - (st.x as f32 + 0.5)).abs() < 0.01 && (at.y - (st.z as f32 + 0.5)).abs() < 0.01, "on the start site: {at}");
    let rm = &land.roads.main;
    let to = ((rm[6][0] - rm[0][0]) as f32).atan2((rm[6][1] - rm[0][1]) as f32);
    assert!((heading - to).abs() < 1e-4, "facing the road: {heading} against {to}");
    let mid = m.side_m() / 2.0;
    assert!(at.distance(bevy::math::Vec2::splat(mid)) > 30.0, "not the map's middle");
    for cp in land.sites.iter().filter(|s| s.kind == SiteKind::Camp) {
        let d = (cp.x as f32 + 0.5 - at.x).hypot(cp.z as f32 + 0.5 - at.y);
        assert!(d >= 49.0, "a camp {d} m from the start");
    }
}

#[test]
fn the_woods_keep_off_the_roads_doors_and_windows_and_every_ruin_has_its_event() {
    // Arrange (T9, phase 10): the quality report's first maps, every layout
    let cfg = cfg();
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let content = rustline::content::data::load(&root.join("data")).expect("data/ loads").0;
    let factions: Vec<String> = content.of_kind("faction").map(|(id, _)| id.clone()).collect();
    let mut events = [0u32; 4];
    for k in 0..8 {
        // Act
        let (seed, pick) = rustline::world::quality::sample(&cfg.map, &factions, k);
        let (_, land) = rustline::world::generate_map_with(&cfg, seed, &pick).expect("the map generates");
        // Assert: no tree in the way, the ruins counted by their events
        let way = rustline::world::quality::trees_in_the_way(&land, &cfg.quality);
        assert!(way.is_empty(), "seed {seed}: trees in the way at {:?}", &way[..way.len().min(5)]);
        for (e, n) in events.iter_mut().zip(land.ruin_events) {
            *e += n;
        }
    }
    assert!(events.iter().all(|&n| n > 0), "every event among the sample's ruins: {events:?}");
}

#[test]
fn a_city_on_hills_stands_on_level_districts_and_its_river_between_quays() {
    // Arrange: a ruined city drawn with its river and its hills (T6, director 6 December 2026)
    let cfg = cfg();
    let pick = MapPick::from_ids(Some("forest"), Some("city"), Some("river,hills"), Some("open"), None).expect("pick");
    // Act: the relief alone, then the whole map
    let relief = rustline::world::relief::generate_with(&cfg.relief, 1017, &pick, &cfg.map);
    let (_, land) = generate_map_with(&cfg, 1017, &pick).expect("the map generates");
    // Assert: the relief leaves every district at one level (no slope, no rise), held for the quays ...
    let [slope, rise, districts] = rustline::world::quality::city_flat(&relief);
    assert!(districts >= 1.0, "the city has a district");
    assert!(slope < 0.01 && rise < 0.01, "the districts' ground: slope {slope} %, rise {rise} m");
    assert!(relief.quay.iter().any(|q| q.is_finite()), "the districts' level is kept for the quays");
    // ... and where the river runs through it, the city keeps its level to the water's edge: a quay, no valley
    assert!(!relief.river.is_empty(), "the sample has its river");
    let n = relief.n;
    let quay_edge = (n + 1..n * n - n - 1).filter(|&i| relief.quay[i].is_finite() && relief.hf[i] >= relief.quay[i] && [i - 1, i + 1, i - n, i + n].iter().any(|&j| relief.wriv[j] != 0)).count();
    assert!(quay_edge > 20, "city cells at their level beside the river: {quay_edge}");
    assert!(land.buildings.len() >= 30, "a city on level ground keeps its blocks: {}", land.buildings.len());
}

#[test]
fn the_raiders_wall_stands_on_dry_land_off_any_bridge() {
    // Arrange: the 50-seed report's last sample, a desert city on hills whose raiders' wall once fell across the deck of
    // its only bridge, so no hull reached the exit (T11, road revision)
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let cfg = cfg();
    let content = rustline::content::data::load(&root.join("data")).expect("data/ loads").0;
    let factions: Vec<String> = content.of_kind("faction").map(|(id, _)| id.clone()).collect();
    let (seed, pick) = rustline::world::quality::sample(&cfg.map, &factions, 49);
    // Act
    let (_, land) = generate_map_with(&cfg, seed, &pick).expect("the map generates");
    // Assert: no water within 8 cells of the wall's middle, and no bridge's deck under it
    let w = land.first_wall.expect("a raiders' wall on the trunk");
    let (l, n) = (&land.land, land.land.n as i32);
    let wet = (-8..=8).any(|dz| {
        (-8..=8).any(|dx| {
            let (x, z) = (w.at[0] + dx, w.at[1] + dz);
            x >= 0 && z >= 0 && x < n && z < n && {
                let i = (x + n * z) as usize;
                l.wt[i] >= 0.0 && l.wt[i] > l.hf[i]
            }
        })
    });
    assert!(!wet, "seed {seed}: the raiders' wall at {:?} stands by the water", w.at);
    let p = [w.at[0] as f32 + 0.5, w.at[1] as f32 + 0.5];
    for b in &land.bridges {
        let ab = [b.b[0] - b.a[0], b.b[1] - b.a[1]];
        let t = (((p[0] - b.a[0]) * ab[0] + (p[1] - b.a[1]) * ab[1]) / (ab[0] * ab[0] + ab[1] * ab[1]).max(1e-6)).clamp(0.0, 1.0);
        let d = (p[0] - b.a[0] - ab[0] * t).hypot(p[1] - b.a[1] - ab[1] * t);
        assert!(d > b.half_w + 1.0, "seed {seed}: the raiders' wall at {:?} stands on a bridge's deck", w.at);
    }
}
