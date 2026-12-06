//! The water network (map redesign, phase 1; src/world/hydro.rs, src/world/bridges.rs): the streams drain the land,
//! their surface falling along their course with their bed under it; each hull takes the crossings no deeper than its
//! own ford (the director's decision 6); the river has a bridge beside its ford, dry on top, a structure the shells
//! break (rule B8 reopened).

use std::path::PathBuf;

use bevy::math::Vec2;
use rustline::{
    config::GameConfig,
    systems::pathing::NavGrid,
    world::{MapLand, VoxelMap, bridges::Kind as BridgeKind, generate_map_with, geography::MapPick},
};

fn cfg() -> GameConfig {
    GameConfig::load(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("config/game.toml")).expect("config")
}

fn map(cfg: &GameConfig, biome: &str, geo: &str, seed: u32) -> (VoxelMap, MapLand) {
    let pick = MapPick::from_ids(Some(biome), Some("rural"), Some(geo), Some("open"), None).expect("pick");
    generate_map_with(cfg, seed, &pick).expect("the map generates")
}

#[test]
fn the_streams_run_downhill_in_their_beds_and_their_shallow_stretches_are_fords() {
    // Arrange, act: a few hilly maps
    let cfg = cfg();
    let mut streams = 0;
    for seed in [3, 11, 1955] {
        let (_, land) = map(&cfg, "forest", "hills", seed);
        let l = &land.land;
        for s in &l.streams {
            streams += 1;
            // Assert: the surface never rises downstream, the water stands over the bed along the course
            assert!(s.level.windows(2).all(|w| w[1] <= w[0] + 1e-4), "seed {seed}: a stream's surface rises");
            let wet = s.cells.iter().filter(|c| {
                let i = c[0] as usize + l.n * c[1] as usize;
                l.wt[i] > l.hf[i]
            });
            assert!(wet.count() * 2 >= s.cells.len(), "seed {seed}: a stream mostly dry");
        }
        // each stream's fords are no deeper than the rule's deepest
        for c in l.crossings.iter().filter(|c| c.stream.is_some()) {
            assert!(c.depth_m <= cfg.map.hydro.stream_ford_max_m as f32 + 1e-4, "seed {seed}: a ford {} m deep", c.depth_m);
        }
    }
    assert!(streams > 0, "the hills drain into streams");
}

#[test]
fn the_rivers_bends_keep_their_bed_under_the_water_and_no_lakes_rim_fills_one() {
    // Arrange: the game's river, bending once every river_bend_len metres (the director's rule: nature is curved), on
    // maps whose lakes lie by it
    let cfg = cfg();
    assert!(cfg.map.hydro.river_bend_len_m > 0.0 && cfg.map.hydro.river_bend_m > 11.0, "the game's river bends more than the JS's");
    let mut beds = 0;
    for (biome, geo, seed) in [("forest", "hills", 4), ("forest", "hills", 5), ("forest", "river", 3), ("desert", "river", 6), ("forest", "plateau", 7)] {
        // Act
        let (_, land) = map(&cfg, biome, geo, seed);
        let l = &land.land;
        // Assert: every cell of the river's bed lies under its water (the river's channel, along its course: a
        // stream's bed may run dry in stretches, where a road crosses it on a weir)
        let n = l.n;
        let half = cfg.map.hydro.river_half_m - 0.5;
        let in_channel = |i: usize| {
            let [cx, cz] = l.frame.canon(i % n, i / n);
            l.river.iter().any(|p| (p[0] - cx).hypot(p[1] - cz) <= half)
        };
        for i in (0..l.hf.len()).filter(|&i| l.wriv[i] != 0 && in_channel(i)) {
            beds += 1;
            assert!(l.hf[i] < l.wt[i], "{biome} {geo} {seed}: cell {i}, the bed {} not under the water {}", l.hf[i], l.wt[i]);
        }
    }
    assert!(beds > 1000, "river beds seen: {beds}");
}

#[test]
fn the_river_has_a_bridge_beside_its_ford_dry_on_top_and_breakable() {
    // Arrange, act: the river geography's maps
    let cfg = cfg();
    let (mut seen, mut rivers) = (0, 0);
    for seed in [1, 2, 3, 4, 5, 6, 7, 1955] {
        let (m, land) = map(&cfg, "desert", "river", seed);
        if land.land.river.is_empty() {
            continue;
        }
        rivers += 1;
        if land.bridges.is_empty() {
            // no place beside a ford clear of the roads, the sites and the map's edge: the river keeps its fords
            continue;
        }
        let grid = NavGrid::from_map(&m, &cfg.pathing);
        for b in &land.bridges {
            seen += 1;
            let mid = Vec2::new((b.a[0] + b.b[0]) / 2.0, (b.a[1] + b.b[1]) / 2.0);
            let c = grid.cell_at(mid).expect("on the map");
            let i = grid.idx_of(c);
            // Assert: over the river the deck is dry and stands at its height
            assert_eq!(grid.water[i], 0.0, "seed {seed}: water on the deck");
            assert!((grid.top[i] - b.deck_m).abs() <= 0.5, "seed {seed}: the deck's top {} for {}", grid.top[i], b.deck_m);
            // a man walks from one end to the other
            let (path, reached) = grid.search(Vec2::from(b.a), Vec2::from(b.b), &cfg.pathing).expect("a search");
            assert!(reached && !path.is_empty(), "seed {seed}: the deck is no way across");
            // no ford under it (P: decision 5; since phase 7 the main road crosses on its bridge wherever one fits, T5,
            // so the river's fords lie anywhere past `bridge_ford_min`), the module never stretched (P2), the axis one
            // of four (P4)
            let nf = land.land.crossings.iter().filter(|c| c.stream.is_none() && !c.bridge).map(|f| Vec2::from(f.at).distance(mid)).fold(f32::INFINITY, f32::min);
            assert!(nf >= cfg.build.bridge_ford_min as f32 - 1.0, "seed {seed}: the ford {nf} m from the bridge");
            assert!((Vec2::from(b.a).distance(Vec2::from(b.b)) - b.len_m()).abs() < 0.1, "seed {seed}: the deck is not its modules end to end");
            assert!(b.len_m() >= b.span_m && b.len_m() < b.span_m + b.module_m, "seed {seed}: {} modules for {} m", b.modules, b.span_m);
            assert!([0, 45, 90, 135].contains(&b.axis_deg), "seed {seed}: axis {}", b.axis_deg);
            // the kind by the span (P1)
            let kind = if b.span_m <= cfg.build.bridge_wood_len as f32 {
                BridgeKind::Wood
            } else if b.span_m <= cfg.build.bridge_steel_len as f32 {
                BridgeKind::Conc
            } else {
                BridgeKind::Steel
            };
            assert_eq!(b.kind, kind, "seed {seed}: a {} m span", b.span_m);
            // a road runs on from each end (the bridge carries a road)
            for e in [b.a, b.b] {
                let dir = (Vec2::from(e) - mid).normalize();
                let q = Vec2::from(e) + dir * 2.0;
                let i = q.x as usize + land.land.n * q.y as usize;
                assert!(land.roads.mask[i] != 0, "seed {seed}: no road at the bridge's end");
            }
        }
        // the bridge is a zone the collapses and the shells work on
        assert!(m.zones.iter().any(|z| z.name.contains("ponte")), "seed {seed}: the bridge's zone");
    }
    // a bridge stands only beside a ford, clear of the roads, the sites and the edge: on a 192 m map about one river
    // in three or more has such a place
    assert!(seen * 3 >= rivers, "{seen} bridges on {rivers} rivers");
}

#[test]
fn each_hull_takes_the_crossings_no_deeper_than_its_own_ford() {
    // Arrange: the data's fords per hull
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let cfg = cfg();
    let content = rustline::content::data::load(&root.join("data")).expect("data/ loads").0;
    let hulls = rustline::world::quality::hulls(&cfg, &content);
    let deep = |id: &str| hulls.iter().find(|h| h.id == id).expect("the hull").deep_m;
    // Assert: the MBT wades shallower than the light tank (it needs shallow fords or bridges), the APC swims
    assert!(deep("mbt") < deep("light"));
    assert!(hulls.iter().find(|h| h.id == "apc").is_some_and(|h| h.swims));
    assert_eq!(deep("light"), cfg.tank.deep_water_m, "the light tank's ford is the drive's today");
    // Act: the crossings each hull takes on a hilly map
    let (_, land) = map(&cfg, "forest", "hills", 1955);
    let takes = |id: &str| {
        let h = hulls.iter().find(|h| h.id == id).expect("the hull");
        land.land.crossings.iter().filter(|c| c.bridge || h.swims || c.depth_m < h.deep_m).count()
    };
    // Assert: a deeper ford takes as many crossings or more
    assert!(takes("light") >= takes("mbt"));
    assert_eq!(takes("apc"), land.land.crossings.len(), "the APC swims across anywhere");
}

#[test]
#[ignore = "prints the bridges of the river maps: cargo test --profile fast --test water_network -- --ignored --nocapture"]
fn print_the_river_maps_bridges() {
    // Arrange, act, assert: a listing to pick the screenshots' seeds from
    let cfg = cfg();
    for (biome, geo) in [("desert", "river"), ("forest", "river"), ("forest", "hills"), ("desert", "ridges"), ("forest", "plateaus")] {
        for seed in 1..=12 {
            let pick = MapPick::from_ids(Some(biome), Some("rural"), Some(geo), Some("open"), None);
            let Ok(pick) = pick else { continue };
            let Ok((_, land)) = generate_map_with(&cfg, seed, &pick) else { continue };
            for b in &land.bridges {
                println!("{biome} {geo} {seed}: {:?} {} x {} m (span {:.1}), axis {}, deck {:.2}, mid {:?}", b.kind, b.modules, b.module_m, b.span_m, b.axis_deg, b.deck_m, b.mid());
            }
            if land.bridges.is_empty() {
                println!("{biome} {geo} {seed}: none (river {})", !land.land.river.is_empty());
            }
        }
    }
}

#[test]
fn no_bridge_piece_breaks_into_loose_voxels_at_any_of_the_four_directions() {
    // Arrange: wooden and concrete bridges square to the grid and at 45 degrees (rule B8 v2, P4), the quality sample's
    // map 28, whose wooden bridge at 135 degrees once left 34 voxels touching only at their corners, and its map 24,
    // with a wooden bridge at 45 degrees since crossings run 16 m straight onto each bank (phase 7b)
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let cfg = cfg();
    let content = rustline::content::data::load(&root.join("data")).expect("data/ loads").0;
    let factions: Vec<String> = content.of_kind("faction").map(|(id, _)| id.clone()).collect();
    let mut maps = vec![map(&cfg, "forest", "hills", 4), map(&cfg, "forest", "hills", 5), map(&cfg, "desert", "river", 4), map(&cfg, "forest", "river", 2)];
    for k in [28, 24] {
        let (seed, pick) = rustline::world::quality::sample(&cfg.map, &factions, k);
        maps.push(generate_map_with(&cfg, seed, &pick).expect("the map generates"));
    }
    let mut axes = std::collections::BTreeSet::new();
    for (m, land) in &maps {
        axes.extend(land.bridges.iter().map(|b| b.axis_deg % 90));
        // Act, assert: every bridge part's voxels hold to the ground or to each other by a face
        for z in m.zones.iter().filter(|z| z.name == "ponte" || z.name == "spalla") {
            assert_eq!(rustline::world::quality::floating(m, z.lo, z.hi), 0, "seed {}: loose voxels in a {}", m.seed, z.name);
        }
    }
    assert_eq!(axes.len(), 2, "bridges square and diagonal were seen");
}
