//! The director's rule (design/map-quality.md, "Natura curva, opere geometriche"): nature is curved and soft, so the
//! natural ground's slopes face every way and no more of them line up with the voxel grid than chance gives. The
//! quality report's metric 15 (src/world/quality.rs `straightness`) measures the share of slopes within a few degrees
//! of an axis on the ground nothing was built on: about 0.17 with no grid in it at all.

use std::path::PathBuf;

use rustline::{
    config::GameConfig,
    world::{generate_map_with, quality},
};

#[test]
fn the_natural_ground_lines_up_with_the_grid_no_more_than_chance_on_every_layout() {
    // Arrange: the quality report's sample, every layout and biome
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let cfg = GameConfig::load(&root.join("config/game.toml")).expect("config");
    let content = rustline::content::data::load(&root.join("data")).expect("data/ loads").0;
    let factions: Vec<String> = content.of_kind("faction").map(|(id, _)| id.clone()).collect();
    let mut sum = 0.0;
    let k_all = 12;
    for k in 0..k_all {
        // Act
        let (seed, pick) = quality::sample(&cfg.map, &factions, k);
        let (_, land) = generate_map_with(&cfg, seed, &pick).expect("the map generates");
        let nat = quality::natural(&land);
        let (axis, axis_diag) = quality::straightness(&land, &cfg.quality, &nat);
        // Assert: no map's natural ground runs along the grid much more than chance (0.17 axis, 0.33 axis or 45°)
        assert!(axis <= 0.30, "seed {seed}: {axis:.2} of the natural slopes face an axis");
        assert!(axis_diag <= 0.42, "seed {seed}: {axis_diag:.2} of the natural slopes face an axis or a diagonal");
        sum += axis;
    }
    let mean = sum / k_all as f32;
    assert!(mean <= 0.22, "on average {mean:.2} of the natural slopes face an axis");
}
