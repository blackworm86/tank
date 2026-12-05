//! The water network (map redesign, phase 1; src/world/hydro.rs, src/world/bridges.rs): the streams drain the land,
//! their surface falling along their course with their bed under it; each hull takes the crossings no deeper than its
//! own ford (the director's decision 6); the river has a bridge beside its ford, dry on top, a structure the shells
//! break (rule B8 reopened).

use std::path::PathBuf;

use bevy::math::Vec2;
use rustline::{
    config::GameConfig,
    systems::pathing::NavGrid,
    world::{MapLand, VoxelMap, generate_map_with, geography::MapPick},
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
fn the_river_has_a_bridge_beside_its_ford_dry_on_top_and_breakable() {
    // Arrange, act: the river geography's maps
    let cfg = cfg();
    let mut seen = 0;
    for seed in [5, 1955] {
        let (m, land) = map(&cfg, "desert", "river", seed);
        if land.land.river.is_empty() {
            continue;
        }
        assert!(!land.bridges.is_empty(), "seed {seed}: the river has a bridge");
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
            // the ford is at least bridge_ford_gap away
            for f in land.land.crossings.iter().filter(|c| c.stream.is_none() && !c.bridge) {
                assert!(Vec2::from(f.at).distance(mid) >= cfg.build.bridge_ford_gap as f32 - 1.0, "seed {seed}: the bridge on the ford");
            }
        }
        // the bridge is a zone the collapses and the shells work on
        assert!(m.zones.iter().any(|z| z.name.contains("ponte")), "seed {seed}: the bridge's zone");
    }
    assert!(seen > 0, "a bridge was seen");
}

#[test]
fn each_hull_takes_the_crossings_no_deeper_than_its_own_ford() {
    // Arrange: the data's fords per hull
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let cfg = cfg();
    let content = rustline::content::data::load(&root.join("data")).expect("data/ loads").0;
    let hulls = rustline::world::quality::hulls(&cfg, &content);
    let deep = |id: &str| hulls.iter().find(|h| h.id == id).expect("the hull").deep_m;
    // Assert: the MBT wades deeper than the light tank, the APC shallower but swims
    assert!(deep("mbt") > deep("light") && deep("light") > deep("apc"));
    assert!(hulls.iter().find(|h| h.id == "apc").is_some_and(|h| h.swims));
    assert_eq!(deep("light"), cfg.tank.deep_water_m, "the light tank's ford is the drive's today");
    // Act: the crossings each hull takes on a hilly map
    let (_, land) = map(&cfg, "forest", "hills", 1955);
    let takes = |id: &str| {
        let h = hulls.iter().find(|h| h.id == id).expect("the hull");
        land.land.crossings.iter().filter(|c| c.bridge || h.swims || c.depth_m < h.deep_m).count()
    };
    // Assert: a deeper ford takes as many crossings or more
    assert!(takes("mbt") >= takes("light"));
    assert_eq!(takes("apc"), land.land.crossings.len(), "the APC swims across anywhere");
}
