//! P4 on a real map (production/porting-plan.md): the tank's squad starts behind it, goes where it is sent and takes
//! cover beside the brick house of the test row. Fixed seed, fixed step.

use std::path::PathBuf;

use bevy::prelude::*;
use rustline::{
    config::GameConfig,
    systems::{
        infantry::{Infantry, OrderKind, Side},
        tank::Tank,
    },
    world::{VoxelMap, generate_map},
};

const DT: f32 = 1.0 / 60.0;
const SEED: u32 = 1955;

fn shipped_config() -> GameConfig {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("config/game.toml");
    GameConfig::load(&path).expect("config/game.toml loads")
}

fn setup(cfg: &GameConfig) -> (VoxelMap, Tank, Infantry) {
    let map = generate_map(cfg, SEED).expect("the map generates");
    let tank = Tank::spawn(&cfg.tank, &map, map.side_m()).expect("the tank spawns");
    let inf = Infantry::spawn(&map, &cfg.infantry, &cfg.role, &cfg.pathing, tank.pos, tank.heading).expect("the squad");
    (map, tank, inf)
}

/// Steps until every man is at rest (at most `max_s`); returns the seconds it took.
fn run(cfg: &GameConfig, map: &VoxelMap, inf: &mut Infantry, max_s: f32) -> f32 {
    let mut t = 0.0;
    while t < max_s && inf.squads[0].soldiers.iter().any(|m| !m.path.is_empty()) {
        inf.step(map, &cfg.infantry, &cfg.role, &cfg.pathing, DT);
        t += DT;
    }
    t
}

#[test]
fn the_squad_starts_behind_the_tank_within_radio() {
    let cfg = shipped_config();
    let (_, tank, inf) = setup(&cfg);
    let back = tank.pos - Vec2::new(tank.heading.sin(), tank.heading.cos()) * cfg.infantry.spawn_behind_m;
    let men = &inf.squads[0].soldiers;
    assert_eq!(men.len(), cfg.infantry.squad.len());
    for m in men {
        assert!(m.alive());
        assert!(m.pos.distance(back) < 6.0, "behind the tank: {} vs {back}", m.pos);
    }
    assert!(inf.in_radio(0, tank.pos, &cfg.infantry), "the squad hears the radio");
    assert!(!inf.in_radio(0, tank.pos + Vec2::new(60.0, 0.0), &cfg.infantry), "60 m away it does not");
}

#[test]
fn sent_twenty_metres_away_every_man_gets_there() {
    let cfg = shipped_config();
    let (map, tank, mut inf) = setup(&cfg);
    // 20 m to the tank's left, on ground a man can stand on (the nearest free spot to it).
    let want = tank.pos + Vec2::new(tank.heading.cos(), -tank.heading.sin()) * 20.0;
    let at = rustline::systems::infantry::claim_spot(&inf.nav, &cfg.pathing, want, &[], &cfg.infantry).expect("a spot");
    inf.order(&map, 0, OrderKind::Move, at, None, &cfg.infantry, &cfg.pathing);
    let t = run(&cfg, &map, &mut inf, 30.0);
    for m in &inf.squads[0].soldiers {
        let dest = m.dest.expect("each man has a spot");
        assert!(m.path.is_empty(), "at rest after {t:.1} s");
        assert!(m.pos.distance(dest) < cfg.infantry.near_end_m + 0.1, "at his spot: {} vs {dest}", m.pos);
        assert!(dest.distance(at) < 4.0, "his spot is round the click: {dest}");
    }
    assert!(t < 15.0, "20 m at about 5 m/s, with the detours: {t:.1} s");
}

#[test]
fn sent_to_cover_by_the_brick_house_the_men_crouch_behind_it() {
    let cfg = shipped_config();
    let (map, _, mut inf) = setup(&cfg);
    let house = map.zones.iter().find(|z| z.name == "casa di mattoni").expect("the house is on the map");
    let vm = map.voxel_m;
    // Two metres off the middle of its north wall (the side toward the tank).
    let at = Vec2::new((house.lo[0] + house.hi[0]) as f32 * 0.5 * vm, house.lo[2] as f32 * vm - 2.0);
    let covered = inf.order(&map, 0, OrderKind::Cover, at, None, &cfg.infantry, &cfg.pathing);
    assert_eq!(covered, 3, "three spots with cover by the wall");
    let t = run(&cfg, &map, &mut inf, 40.0);
    let men = &inf.squads[0].soldiers;
    let crouched = men.iter().filter(|m| m.crouch && m.cover > 0).count();
    assert!(crouched >= 2, "at least two crouch in cover after {t:.1} s: {:?}", men.iter().map(|m| (m.pos, m.cover)).collect::<Vec<_>>());
    for m in men {
        assert!(m.pos.distance(at) < 8.0, "by the house: {}", m.pos);
    }
}

#[test]
fn sent_to_cover_by_a_brick_house_that_stands_tall_over_low_ground_the_men_still_crouch() {
    // Phase 6: on this map the ground before the house's north wall lies low, its roof 8.5 m over it, past
    // cover_max_m; the squad run's order 2 m off the wall found no cover and the men stood.
    let cfg = shipped_config();
    let map = generate_map(&cfg, 3).expect("the map generates");
    let tank = Tank::spawn(&cfg.tank, &map, map.side_m()).expect("the tank spawns");
    let mut inf = Infantry::spawn(&map, &cfg.infantry, &cfg.role, &cfg.pathing, tank.pos, tank.heading).expect("the squad");
    let house = map.zones.iter().find(|z| z.name == "casa di mattoni").expect("the house is on the map");
    let vm = map.voxel_m;
    let at = Vec2::new((house.lo[0] + house.hi[0]) as f32 * 0.5 * vm, house.lo[2] as f32 * vm - cfg.squad_run.off_wall_m);
    inf.order(&map, 0, OrderKind::Cover, at, None, &cfg.infantry, &cfg.pathing);
    let t = run(&cfg, &map, &mut inf, 40.0);
    let men = &inf.squads[0].soldiers;
    let crouched = men.iter().filter(|m| m.crouch && m.cover > 0).count();
    assert!(crouched >= 2, "at least two crouch in cover after {t:.1} s: {:?}", men.iter().map(|m| (m.pos, m.cover)).collect::<Vec<_>>());
}

#[test]
fn a_squad_called_up_with_its_centre_on_a_roof_stands_on_the_ground_round_it() {
    // Phase 6: the squad run called a squad up 4 m along the brick house's wall, its centre on the roof; one man was
    // put on the roof (js spotNear: "a centre on a roof measures from the ground, not the roof").
    let cfg = shipped_config();
    let (map, _, mut inf) = setup(&cfg);
    let house = map.zones.iter().find(|z| z.name == "casa di mattoni").expect("the house is on the map");
    let vm = map.voxel_m;
    let roof = Vec2::new((house.lo[0] + house.hi[0]) as f32 * 0.5 * vm, (house.lo[2] + house.hi[2]) as f32 * 0.5 * vm);
    let ground = |p: Vec2| inf.nav.cell_at(p).map(|c| inf.nav.made[c.x as usize + inf.nav.n[0] * c.y as usize]);
    assert_ne!(ground(roof), Some(rustline::systems::pathing::TOP_GROUND), "the centre is on the roof");
    let s = inf.spawn_band(&map, &cfg.infantry, &cfg.role, &cfg.pathing, roof, "rifle", 3, cfg.infantry.hp, Side::Player).expect("the squad");
    for m in &inf.squads[s].soldiers {
        let c = inf.nav.cell_at(m.pos).expect("on the map");
        assert_eq!(inf.nav.made[c.x as usize + inf.nav.n[0] * c.y as usize], rustline::systems::pathing::TOP_GROUND, "on the ground, not the roof: {}", m.pos);
    }
}
