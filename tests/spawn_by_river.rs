//! Men called up at a point in a river stand on its bank, never in its deep water. On the world of seed 2763430435 a
//! river runs 4-8 m behind the tank; the squad run's four pace squads were called up there and some of their men put
//! in 1.5-2.8 m of water, where no man walks: the squads stood blocked behind the tank.

use std::path::PathBuf;

use bevy::prelude::*;
use rustline::{
    config::GameConfig,
    systems::{
        infantry::{Infantry, Side},
        start_pose,
        tank::Tank,
    },
    world::{generate_map_with, geography::MapPick},
};

/// The world with the river behind the tank (a run seed under 2^32 is its map seed).
const SEED: u32 = 2763430435;

fn shipped_config() -> GameConfig {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("config/game.toml");
    GameConfig::load(&path).expect("config/game.toml loads")
}

#[test]
fn bands_called_up_behind_the_tank_stand_on_dry_ground_beside_the_river() {
    let cfg = shipped_config();
    let (map, land) = generate_map_with(&cfg, SEED, &MapPick::test()).expect("the map generates");
    let (centre, heading) = start_pose(&cfg.tank, Some(&land), map.side_m());
    let tank = Tank::spawn_near(&cfg.tank, &map, centre, heading).expect("the tank on the map");
    let mut inf = Infantry::spawn(&map, &cfg.infantry, &cfg.role, &cfg.pathing, tank.pos, tank.heading).expect("our squad");
    // the squad run's pace lanes: 14 m behind the tank, 5 m apart, the river's bed under some of them
    let back = -Vec2::new(tank.heading.sin(), tank.heading.cos());
    let across = Vec2::new(back.y, -back.x);
    let points: Vec<Vec2> = (0..4).map(|k| tank.pos + back * 14.0 + across * (k as f32 - 1.5) * 5.0).collect();
    let wet = |p: Vec2| inf.nav.cell_at(p).map(|c| inf.nav.water[inf.nav.idx_of(c)]);
    assert!(points.iter().any(|&p| wet(p).is_some_and(|w| w > cfg.pathing.deep_water_m)), "a lane in the river's deep water: {:?}", points.iter().map(|&p| wet(p)).collect::<Vec<_>>());

    let bands: Vec<usize> = points.iter().map(|&p| inf.spawn_band(&map, &cfg.infantry, &cfg.role, &cfg.pathing, p, "rifle", 2, cfg.infantry.hp, Side::Player).expect("a band")).collect();

    for (&s, p) in bands.iter().zip(&points) {
        for m in &inf.squads[s].soldiers {
            let c = inf.nav.cell_at(m.pos).expect("on the map");
            let w = inf.nav.water[inf.nav.idx_of(c)];
            assert!(w <= cfg.pathing.ford_m, "a man of the band called up at {p:?} stands in {w:.2} m of water at {:?}", m.pos);
        }
    }
}
