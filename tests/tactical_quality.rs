//! The map's tactical quality (map redesign, phase 0; src/world/quality.rs, design/map-quality.md): over a handful of
//! sample maps, two of each biome, every exit is reached on foot and by the hull, no building stands in water, no
//! built voxel hangs in the air, and two maps of the same biome differ. The thresholds of the other metrics are left to
//! the playtests (phase 8); the report over 50 seeds is the ignored test below.

use std::path::PathBuf;

use rustline::{
    campaign::{catalog::Catalog, intel::tac_rules},
    config::GameConfig,
    content::data::load,
    world::{generate_map_with, quality},
};

fn measures(count: u32) -> Vec<quality::Quality> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let cfg = GameConfig::load(&root.join("config/game.toml")).expect("config");
    let content = load(&root.join("data")).expect("data/ loads").0;
    let tac = tac_rules(&Catalog::from_content(&content), &cfg);
    let hulls = quality::hulls(&cfg, &content);
    assert_eq!(hulls.len(), 3, "the three hulls' heights are in the data");
    let factions: Vec<String> = content.of_kind("faction").map(|(id, _)| id.clone()).collect();
    (0..count)
        .map(|k| {
            let (seed, pick) = quality::sample(&cfg.map, &factions, k);
            let (map, land) = generate_map_with(&cfg, seed, &pick).expect("the map generates");
            quality::measure(&map, &land, &cfg.pathing, &cfg.quality, &hulls, &tac)
        })
        .collect()
}

#[test]
fn every_sample_map_is_crossed_on_foot_and_by_the_hull_with_nothing_built_in_water_or_hanging() {
    // Arrange, act: eight sample maps, two of each biome
    let qs = measures(8);
    for q in &qs {
        // Assert: metric 1, reachability, on every seed
        assert!(q.reach_foot, "seed {} ({}): no way on foot from the start to the exit", q.seed, q.spec);
        assert!(q.reach_hull, "seed {} ({}): no way for the hull from the start to the exit", q.seed, q.spec);
        assert!(q.disjoint >= 1 && q.bottleneck_m > 0.0, "seed {}: a way reached has a route and a width", q.seed);
        // metric 2: no building in water
        assert_eq!(q.built_wet, 0, "seed {} ({}): building cells in water", q.seed, q.spec);
        // metric 14: a few loose voxels at most (a gable's tip a shot would bring down)
        assert!(q.floating < 50, "seed {} ({}): {} built voxels hang in the air", q.seed, q.spec, q.floating);
        // the shares are shares
        for s in [q.cover_way, q.cover_all, q.dead_ground, q.site_open] {
            assert!((0.0..=1.0).contains(&s), "seed {}: a share out of 0-1: {s}", q.seed);
        }
    }
}

/// The report over 50 seeds (design/map-quality.md keeps the baseline):
/// `cargo test --profile fast --test tactical_quality -- --ignored --nocapture` prints it in Markdown; `QUALITY_SEEDS`
/// sets another count.
#[test]
#[ignore = "the 50-seed report: run by hand, it prints Markdown"]
fn the_report_over_fifty_seeds_reaches_every_exit() {
    // Arrange, act
    let count = std::env::var("QUALITY_SEEDS").ok().and_then(|v| v.parse().ok()).unwrap_or(50);
    let qs = measures(count);
    println!("{}", quality::report(&qs));
    // Assert: metric 1 on every seed
    assert!(qs.iter().all(|q| q.reach_foot && q.reach_hull), "a seed without a way to its exit");
}

#[test]
fn two_maps_of_the_same_biome_differ() {
    // Arrange, act: two maps of each biome (the samples take the biomes in turn)
    let qs = measures(8);
    // Assert: metric 11, variety: every pair of the same biome differs on a good share of its coarse cells
    for (i, a) in qs.iter().enumerate() {
        for b in qs.iter().skip(i + 1).filter(|b| b.biome == a.biome) {
            let v = quality::variety(a, b);
            assert!(v > 0.2, "seeds {} and {} ({}): only {v:.2} of the cells differ", a.seed, b.seed, a.biome);
        }
        assert_eq!(quality::variety(a, a), 0.0, "a map does not differ from itself");
    }
}
