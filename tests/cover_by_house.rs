//! The cover by the brick house on the world of seed 2763430435, where the squad run failed before it was pinned:
//! (a) a cover order never sends a man to a spot he cannot walk to, as a cell of the roof 8 m over the ground beside
//! it; (b) the brick wall covers heavy, as brick does by the rules (design/regolamento.md: a soft material, hardness
//! 0.5 or less, is light cover), though the cells along it are topped by the roof's tiles.

use std::path::PathBuf;

use bevy::prelude::*;
use rustline::{
    config::GameConfig,
    systems::{
        infantry::{OrderKind, order_spots},
        pathing::NavGrid,
    },
    world::{VoxelMap, generate_map},
};

/// The world where the house stands on a slope and its north eaves are tiles (a run seed under 2^32 is its map seed).
const SEED: u32 = 2763430435;

fn shipped_config() -> GameConfig {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("config/game.toml");
    GameConfig::load(&path).expect("config/game.toml loads")
}

/// The map, its grid, and the squad run's order point: `off_wall_m` off the middle of the house's north wall.
fn by_the_house() -> (GameConfig, VoxelMap, NavGrid, Vec2) {
    let cfg = shipped_config();
    let map = generate_map(&cfg, SEED).expect("the map generates");
    let nav = NavGrid::from_map(&map, &cfg.pathing);
    let r = &cfg.squad_run;
    let z = map.zones.iter().find(|z| z.name == r.focus_zone).expect("the brick house stands on the map");
    let at = Vec2::new((z.lo[0] + z.hi[0]) as f32 * 0.5 * map.voxel_m, z.lo[2] as f32 * map.voxel_m - r.off_wall_m);
    (cfg, map, nav, at)
}

#[test]
fn every_spot_of_a_cover_order_by_the_house_is_one_a_man_walks_to() {
    let (cfg, _map, nav, at) = by_the_house();

    let spots = order_spots(&nav, OrderKind::Cover, at, None, 3, &cfg.infantry, &cfg.pathing);

    assert_eq!(spots.len(), 3);
    for (spot, _) in &spots {
        let (way, reached) = nav.search(at, *spot, &cfg.pathing).expect("a search from the order point");
        let end = way.last().copied().and_then(|p| nav.cell_at(p));
        assert!(reached && end == nav.cell_at(*spot), "spot {spot:?} (top {:.2} m) is not walked to from {at:?}", nav.top_at(nav.cell_at(*spot).unwrap()));
    }
}

#[test]
fn the_brick_wall_covers_the_men_at_its_foot_heavy() {
    let (cfg, map, nav, at) = by_the_house();
    let r = &cfg.squad_run;
    let z = map.zones.iter().find(|z| z.name == r.focus_zone).unwrap();
    let wall = nav.cell_at(Vec2::new(at.x, z.lo[2] as f32 * map.voxel_m + 0.1)).unwrap();

    // the three cells at the foot of the wall's middle, on the ground beside it
    let covers: Vec<u8> = (-1..=1).map(|dx| nav.cover_at(wall + IVec2::new(dx, -1), None, &cfg.pathing)).collect();
    let spots = order_spots(&nav, OrderKind::Cover, at, None, 3, &cfg.infantry, &cfg.pathing);

    assert_eq!(covers, vec![2, 2, 2], "the brick wall's foot");
    assert!(spots.iter().all(|s| s.1 == 2), "the cover order's spots: {spots:?}");
}
