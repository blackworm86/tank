//! Buildings held and stormed on a real map (src/systems/garrison.rs; js/systems/garrison.js, squads.js
//! `orderGarrison`, `enterBuilding`, `exitBuilding`, `checkBuildings` at 35266ce): a squad sent into a house goes in
//! by its door and takes places inside; from inside it sees through the walls as from the windows, while the same
//! walls hide what is behind them from outside; "Esci" brings it out by the door; a house that loses its walls throws
//! its men out, hurt, and takes nobody again; a house a raider holds is stormed: a flashbang stuns him, and the squad
//! clears it at close quarters.

use std::path::PathBuf;

use bevy::math::{Vec2, Vec3};
use rustline::{
    config::GameConfig,
    systems::{
        combat::{Battle, sees},
        garrison::{self, Buildings},
        infantry::{Infantry, Side, Soldier, Squad, ground_y},
        orders::Task,
        pathing::NavGrid,
    },
    world::{MapLand, VoxelMap, generate_map_with, geography::MapPick},
};

const DT: f32 = 1.0 / 60.0;

fn setup() -> (GameConfig, VoxelMap, MapLand) {
    let cfg = GameConfig::load(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("config/game.toml")).expect("config");
    let pick = MapPick::from_ids(Some("forest"), Some("villages"), Some("river"), Some("open"), None).expect("pick");
    let (map, land) = generate_map_with(&cfg, 1955, &pick).expect("the map generates");
    (cfg, map, land)
}

/// The first house that takes three men or more and whose door spot is walkable ground.
fn house(cfg: &GameConfig, map: &VoxelMap, bl: &Buildings) -> usize {
    let nav = NavGrid::from_map(map, &cfg.pathing);
    (0..bl.list.len()).find(|&b| bl.list[b].cap >= 3 && nav.cell_at(bl.list[b].out).is_some_and(|c| nav.standable(c, &cfg.pathing))).expect("a house to go into")
}

/// The tank's squad set down a few metres out of house `b`'s door, the grid told where the houses are.
fn squad_by(cfg: &GameConfig, map: &VoxelMap, bl: &Buildings, b: usize) -> Infantry {
    let out = bl.list[b].out;
    let away = (out - bl.list[b].centre()).normalize_or(Vec2::Y);
    // the squad spawns `spawn_behind_m` behind the tank: the tank put so the squad stands 6 m out of the door
    let tank = out + away * (6.0 + cfg.infantry.spawn_behind_m);
    let mut inf = Infantry::spawn(map, &cfg.infantry, &cfg.role, &cfg.pathing, tank, away.x.atan2(away.y)).expect("the squad");
    bl.mark(&mut inf.nav);
    inf
}

/// Up to `secs` seconds of the infantry and the buildings, stopping early when `done` says so.
fn run(cfg: &GameConfig, map: &VoxelMap, inf: &mut Infantry, bl: &mut Buildings, battle: &mut Battle, secs: f32, done: impl Fn(&Infantry) -> bool) {
    let mut t = 0.0;
    while t < secs && !done(inf) {
        inf.step(map, &cfg.infantry, &cfg.role, &cfg.pathing, DT);
        battle.t += DT;
        garrison::tick(inf, bl, map, None, cfg, battle, DT);
        t += DT;
    }
}

fn said(battle: &Battle, text: &str) -> bool {
    battle.radio.iter().any(|r| r.text == text)
}

#[test]
fn a_squad_sent_in_takes_places_inside_sees_from_the_windows_and_comes_out_by_the_door() {
    // Arrange
    let (cfg, map, land) = setup();
    let mut bl = Buildings::new(&map, &land.buildings, &cfg.infantry.garrison);
    assert!(bl.list.len() >= 10, "the villages have houses: {}", bl.list.len());
    let b = house(&cfg, &map, &bl);
    let mut inf = squad_by(&cfg, &map, &bl, b);
    let mut battle = Battle::new(&cfg.combat, 7);
    let n = inf.squads[0].soldiers.len();
    // Act: the order, then up to 30 s
    let line = garrison::order_garrison(&mut inf, &mut bl, &map, &cfg, 0, b);
    run(&cfg, &map, &mut inf, &mut bl, &mut battle, 30.0, |inf| matches!(inf.squads[0].task, Task::Garrisoned { .. }));
    // Assert: all in, each at his own place in the footprint, standing on a floor of the house
    assert_eq!(line.as_deref(), Some("Entriamo nell'edificio!"));
    assert_eq!(inf.squads[0].task, Task::Garrisoned { b }, "the squad holds the house");
    assert!(said(&battle, "Dentro! Teniamo l'edificio."));
    let h = &bl.list[b];
    assert_eq!(h.occ.len(), n);
    let mut spots = Vec::new();
    for m in &inf.squads[0].soldiers {
        let held = m.held.expect("inside");
        assert_eq!(held.b, b);
        assert_eq!(bl.at(m.pos), Some(b), "inside its footprint: {}", m.pos);
        assert!(m.y >= h.g && m.y <= h.g + h.h, "on a floor of the house: {} (ground floor {})", m.y, h.g);
        assert!(!spots.contains(&(held.spot, held.y)), "a place each");
        spots.push((held.spot, held.y));
    }
    // from inside he sees out through the walls as from the windows; across the house from outside, they hide it
    let c = h.centre();
    let (west, east) = (Vec2::new(h.x0 as f32 - 4.0, c.y), Vec2::new((h.x0 + h.w) as f32 + 4.0, c.y));
    let low = |p: Vec2| Vec3::new(p.x, ground_y(&map, p) + 1.15, p.y);
    let m = &inf.squads[0].soldiers[0];
    let eye = Vec3::new(m.pos.x, m.y + 1.5, m.pos.y);
    assert!(sees(&inf.nav, eye, low(west)) && sees(&inf.nav, eye, low(east)), "from inside, out of both sides");
    assert!(!sees(&inf.nav, low(west), low(east)), "from outside, the house hides the far side");
    // Act: out
    let k = garrison::leave(&mut inf, &mut bl, &cfg.pathing, &cfg.infantry, 0);
    // Assert: all out near the door, the house empty
    assert_eq!(k, n);
    assert!(bl.list[b].occ.is_empty());
    assert_eq!(inf.squads[0].task, Task::Free);
    for m in &inf.squads[0].soldiers {
        assert!(m.held.is_none());
        assert!(m.pos.distance(bl.list[b].out) < 3.0, "by the door: {} (out {})", m.pos, bl.list[b].out);
        assert_eq!(bl.at(m.pos), None, "out of the footprint");
    }
}

#[test]
fn a_house_that_loses_its_walls_throws_its_men_out_hurt_and_takes_nobody_again() {
    // Arrange: the squad inside a house
    let (cfg, mut map, land) = setup();
    let mut bl = Buildings::new(&map, &land.buildings, &cfg.infantry.garrison);
    let b = house(&cfg, &map, &bl);
    let mut inf = squad_by(&cfg, &map, &bl, b);
    let mut battle = Battle::new(&cfg.combat, 7);
    for i in 0..inf.squads[0].soldiers.len() {
        garrison::enter(&mut inf, &mut bl, &map, &cfg, &battle, b, (0, i));
    }
    inf.squads[0].task = Task::Garrisoned { b };
    let hp0: Vec<f32> = inf.squads[0].soldiers.iter().map(|m| m.hp).collect();
    // Act: its walls blown away (the whole footprint, from its ground floor up), then a check
    let (h, v) = (&bl.list[b], map.voxel_m);
    let k = (1.0 / v).round() as i32;
    let y0 = (h.g / v).round() as i32;
    map.world.fill_box([h.x0 * k, y0, h.z0 * k], [(h.x0 + h.w) * k, y0 + (h.h / v) as i32 + 8, (h.z0 + h.d) * k], 0).expect("blown");
    run(&cfg, &map, &mut inf, &mut bl, &mut battle, 1.5, |_| false);
    // Assert: out, each hurt by garrison_hurt, the house ruined and refusing the squad
    assert!(bl.list[b].ruined && bl.list[b].occ.is_empty());
    assert!(said(&battle, "L'edificio crolla! Fuori!"));
    for (m, h0) in inf.squads[0].soldiers.iter().zip(hp0) {
        assert!(m.held.is_none());
        assert!((h0 - m.hp - cfg.infantry.garrison.hurt).abs() < 1e-3, "hurt by {}: {h0} -> {}", cfg.infantry.garrison.hurt, m.hp);
    }
    assert_eq!(garrison::order_garrison(&mut inf, &mut bl, &map, &cfg, 0, b).as_deref(), Some("È crollato, lì dentro non si entra."));
}

#[test]
fn a_house_a_raider_holds_is_stormed_a_flashbang_stuns_him_and_the_squad_clears_it() {
    // Arrange: a raider inside a house, the squad out of its door
    let (cfg, map, land) = setup();
    let mut bl = Buildings::new(&map, &land.buildings, &cfg.infantry.garrison);
    let b = house(&cfg, &map, &bl);
    let mut inf = squad_by(&cfg, &map, &bl, b);
    let mut battle = Battle::new(&cfg.combat, 7);
    let role = cfg.role.iter().position(|r| r.id == "rifle").expect("rifle");
    let at = bl.list[b].centre();
    inf.squads.push(Squad::new(Side::Raider, vec![Soldier::new(role, at, ground_y(&map, at), 0.0, cfg.infantry.hp)]));
    garrison::enter(&mut inf, &mut bl, &map, &cfg, &battle, b, (1, 0));
    // Act: the storm, watching for the stun
    let line = garrison::order_storm(&mut inf, &mut bl, &cfg, 0, b, battle.t);
    let mut stunned = false;
    let mut t = 0.0;
    while t < cfg.infantry.garrison.storm_s && inf.squads[1].soldiers[0].alive() {
        inf.step(&map, &cfg.infantry, &cfg.role, &cfg.pathing, DT);
        battle.t += DT;
        garrison::tick(&mut inf, &mut bl, &map, None, &cfg, &mut battle, DT);
        stunned |= inf.squads[1].soldiers[0].stun_t > battle.t;
        t += DT;
    }
    run(&cfg, &map, &mut inf, &mut bl, &mut battle, 3.0, |inf| !matches!(inf.squads[0].task, Task::Storm { .. }));
    // Assert: a flashbang, the raider stunned and down, the house taken
    assert_eq!(line.as_deref(), Some("Assaltiamo l'edificio! Flashbang pronto."));
    assert!(said(&battle, "Flashbang!") && stunned, "the flashbang stunned him");
    assert!(bl.bangs.iter().any(|b| !b.1) && bl.bangs.iter().any(|b| b.1), "thrown and gone off, for the sound: {:?}", bl.bangs);
    assert!(!inf.squads[1].soldiers[0].alive(), "the raider is down");
    assert_eq!(battle.kills, 1);
    assert!(said(&battle, "Edificio preso!"), "{:?}", battle.radio.iter().map(|r| &r.text).collect::<Vec<_>>());
    assert!(inf.squads[0].soldiers.iter().any(|m| m.held.is_some_and(|h| h.b == b)), "the squad is in");
    assert_eq!(garrison::flashes_left(&bl, &cfg.infantry.garrison, 0), cfg.infantry.garrison.flashes - 1);
}

#[test]
fn a_trained_raider_pinning_takes_a_free_house_near_him_and_leaves_it_when_his_target_is_far() {
    // Arrange: a raider of a trained band 10 m out of a house's door, fighting a foe 15 m to the door's side
    let (cfg, map, land) = setup();
    let mut bl = Buildings::new(&map, &land.buildings, &cfg.infantry.garrison);
    let b = house(&cfg, &map, &bl);
    let mut inf = squad_by(&cfg, &map, &bl, b);
    let (door, out) = (bl.list[b].door, bl.list[b].out);
    let away = (out - bl.list[b].centre()).normalize_or(Vec2::Y);
    let s = inf.spawn_band(&map, &cfg.infantry, &cfg.role, &cfg.pathing, door + away * 10.0, "rifle", 1, cfg.infantry.hp, Side::Raider).expect("a raider");
    let mut battle = Battle::new(&cfg.combat, 7);
    battle.add_band(&cfg.ai, s, 1, 3, vec![door + away * 10.0]);
    let foe = door + away.perp() * 15.0;
    battle.bands[0].state = rustline::systems::ai::BandState::Engaged;
    battle.bands[0].contact = Some(rustline::systems::ai::Contact { at: foe, err_m: 0.0, t: 0.0, seen: true });
    // Act: up to 20 s
    run(&cfg, &map, &mut inf, &mut bl, &mut battle, 20.0, |inf| inf.squads[s].soldiers[0].held.is_some());
    // Assert: he went in at its door
    let m = &inf.squads[s].soldiers[0];
    assert_eq!(m.held.map(|h| h.b), Some(b), "in the house: at {} (door {})", m.pos, door);
    assert_eq!(bl.list[b].occ, vec![(s, 0)]);
    // Act: the target far off (past 1.4 x his reach), then a check
    let range = cfg.role.iter().find(|r| r.id == "rifle").expect("rifle").range_m;
    battle.bands[0].contact = Some(rustline::systems::ai::Contact { at: door + away * (range * 1.4 + 20.0), err_m: 0.0, t: battle.t, seen: true });
    run(&cfg, &map, &mut inf, &mut bl, &mut battle, 1.5, |_| false);
    // Assert: he came out
    assert!(inf.squads[s].soldiers[0].held.is_none() && bl.list[b].occ.is_empty(), "out of the house");
}
