//! The lots (map redesign, phase 2; src/world/lots.rs): outside the city every block takes a lot of 24 m or four in a
//! square (phase 8: two side by side no more, a lot a road cuts shortened), with a strip between lots where nothing is
//! built; no building touches another anywhere, the city's row houses included.

use std::path::PathBuf;

use rustline::{
    config::GameConfig,
    world::{generate_map_with, lots::within, plot::Building, quality},
};

/// The gap between two footprints, metres: 0 when they touch, negative when they overlap.
fn gap(a: &Building, b: &Building) -> i32 {
    let gx = (b.x0 - (a.x0 + a.w)).max(a.x0 - (b.x0 + b.w));
    let gz = (b.z0 - (a.z0 + a.d)).max(a.z0 - (b.z0 + b.d));
    gx.max(gz)
}

#[test]
fn every_block_outside_the_city_stands_in_its_lots_and_no_building_touches_another() {
    // Arrange: the quality report's sample, every layout
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let cfg = GameConfig::load(&root.join("config/game.toml")).expect("config");
    let content = rustline::content::data::load(&root.join("data")).expect("data/ loads").0;
    let factions: Vec<String> = content.of_kind("faction").map(|(id, _)| id.clone()).collect();
    let (pitch, strip) = (cfg.build.lot_m.round() as i32, cfg.build.lot_gap.round() as i32);
    let mut with_lots = 0;
    for k in 0..16 {
        // Act
        let (seed, pick) = quality::sample(&cfg.map, &factions, k);
        let (_, land) = generate_map_with(&cfg, seed, &pick).expect("the map generates");
        let b = &land.buildings;
        // Assert: no two buildings touch
        for i in 0..b.len() {
            for j in i + 1..b.len() {
                assert!(gap(&b[i], &b[j]) >= 1, "seed {seed}: {:?} touches {:?}", b[i], b[j]);
            }
        }
        let city = land.land.spec.layout.as_ref().is_some_and(|l| l.id == "city");
        let Some(lots) = &land.lots else {
            assert!(city, "seed {seed}: lots outside the city");
            continue;
        };
        with_lots += 1;
        // each block is one lot or four, 19 or 43 m inside, or a lot a road cuts, shortened to `lot_cut_min_m` a side at
        // least (phase 8)
        let cut_min = cfg.build.lot_cut_min_m.round() as i32;
        for r in &lots.taken {
            let sides = [r[2] - r[0], r[3] - r[1]];
            let whole = sides.iter().all(|&s| s == pitch - strip) || sides.iter().all(|&s| s == 2 * pitch - strip);
            let cut = sides.iter().all(|&s| s >= cut_min && s <= pitch - strip);
            assert!(whole || cut, "seed {seed}: a block {sides:?} m");
        }
        // every building off the sites' pads stands inside its block's lots or one lot, never on a strip
        let on_site = |h: &Building| {
            land.sites.iter().any(|s| {
                let (cx, cz) = (s.x.clamp(h.x0, h.x0 + h.w), s.z.clamp(h.z0, h.z0 + h.d));
                f64::from(cx - s.x).hypot(f64::from(cz - s.z)) < f64::from(s.pad_r() + 6)
            })
        };
        // a lone ruin stands in the open, off the lots (js `scatterRuins`)
        let lone = |h: &Building| land.lone_ruins.iter().any(|r| within(r, h.x0, h.z0, h.w, h.d));
        for h in b.iter().filter(|h| !on_site(h) && !lone(h)) {
            let inside = lots.taken.iter().any(|r| within(r, h.x0, h.z0, h.w, h.d)) || lots.inside_one(h.x0, h.z0, h.w, h.d);
            assert!(inside, "seed {seed}: {h:?} stands on a strip");
        }
    }
    assert!(with_lots >= 8, "maps with lots: {with_lots}");
}

#[test]
fn every_footprint_keeps_its_cut_and_its_base_within_the_limits_and_leaves_no_new_hollow_on_open_ground() {
    // Arrange: the quality report's sample, every layout (T8, phase 9)
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let cfg = GameConfig::load(&root.join("config/game.toml")).expect("config");
    let content = rustline::content::data::load(&root.join("data")).expect("data/ loads").0;
    let factions: Vec<String> = content.of_kind("faction").map(|(id, _)| id.clone()).collect();
    let (cut, base) = (cfg.build.found_cut_m as f32, cfg.build.found_base_m as f32);
    let mut founds = 0;
    for k in 0..16 {
        // Act
        let (seed, pick) = quality::sample(&cfg.map, &factions, k);
        let (_, land) = generate_map_with(&cfg, seed, &pick).expect("the map generates");
        // Assert: each footprint off the sites' pads within the limits, and the foundations' hollows filled
        for f in land.founds.iter().filter(|f| !f.site) {
            founds += 1;
            assert!(f.cut_m <= cut + 0.01 && f.base_m <= base + 0.01, "seed {seed}: {f:?} past the limits");
        }
        assert_eq!(land.found_hollows[1], 0, "seed {seed}: a closed hollow the foundations left on open ground");
    }
    assert!(founds > 100, "the sample levels footprints: {founds}");
}
