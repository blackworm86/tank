//! The campaign's camps on the map (js/world.js wgSites `P.camps`, js/biomes.js buildCamp, js/systems/camps.js
//! campHouse and campStep @35266ce): a sector's map holds as many camp sites as its SITREP says, each with its concrete
//! house; that house is the camp's bunker, and with fewer than `camp_destroy_frac` of its walls standing the camp is
//! destroyed. The shipped values.

use std::path::PathBuf;

use rustline::{
    campaign::sector::Bunker,
    config::GameConfig,
    content::data::load,
    world::{generate_map_with, geography::MapPick, plot::SiteKind},
};

fn cfg() -> GameConfig {
    GameConfig::load(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("config/game.toml")).expect("config")
}

#[test]
fn a_sectors_map_has_its_camps_each_with_a_bunker_that_falls_under_camp_destroy_frac_of_its_walls() {
    // Arrange: a sector's map asking for two camps.
    let cfg = cfg();
    let mut pick = MapPick::from_ids(Some("desert"), Some("wild"), Some("river"), Some("open"), Some(224)).expect("pick");
    pick.camps = Some(2);
    let (mut map, land) = generate_map_with(&cfg, 11, &pick).expect("the map generates");
    let frac = load(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("data")).expect("data/ loads").0.rule("horde", "camp_destroy_frac").and_then(|v| v.as_float()).expect("camp_destroy_frac");
    // Assert: two camp sites, each with its house standing.
    let camps: Vec<_> = land.sites.iter().filter(|s| s.kind == SiteKind::Camp).copied().collect();
    assert_eq!(camps.len(), 2, "the SITREP's two camps");
    let b = Bunker::of(&map, &camps[0]).expect("the camp's concrete house");
    assert!(b.walls0 > 100, "a house's worth of walls: {}", b.walls0);
    assert!(!b.fallen(&map, frac), "whole, it stands");

    // Act: knock down the box's walls, layer by layer from the bottom, till just over 1 - frac of them are gone.
    let mut gone = 0;
    'out: for y in b.lo[1]..b.hi[1] {
        for z in b.lo[2]..b.hi[2] {
            for x in b.lo[0]..b.hi[0] {
                if map.world.is_solid(map.world.get(x, y, z).0) {
                    map.world.set(x, y, z, 0, 0).expect("in the world");
                    gone += 1;
                    if f64::from(gone) > f64::from(b.walls0) * (1.0 - frac) + 1.0 {
                        break 'out;
                    }
                }
            }
        }
    }
    // Assert: under camp_destroy_frac of its walls, the bunker has fallen (js camps.js campStep).
    assert!(b.fallen(&map, frac), "{gone} of {} gone", b.walls0);
}

#[test]
fn a_map_with_no_sector_keeps_its_camp_count() {
    // Arrange: no campaign sector's camps.
    let cfg = cfg();
    let pick = MapPick::from_ids(Some("desert"), Some("wild"), Some("river"), Some("open"), Some(224)).expect("pick");
    // Act
    let (_, land) = generate_map_with(&cfg, 11, &pick).expect("the map generates");
    // Assert: `world.camp_count` camps, as many as fit (a small map may hold fewer).
    let n = land.sites.iter().filter(|s| s.kind == SiteKind::Camp).count();
    assert!(n >= 2, "the default count: {n}");
}
