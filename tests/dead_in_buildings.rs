//! A man killed inside a building (the director's request of 2026-12-23 on the weapon a dead man drops; the coordinator:
//! «un uomo morto mentre occupa un edificio non lascia mai l'arma, il corpo non sparisce mai e non scende se il
//! solaio crolla»): he lies on the floor he fell on, a storey or a roof, never on the roof above him nor on the ground
//! under it; his time dead runs as anyone's, so his weapon leaves his hand and his body goes when the others' do; his
//! place in the house is free for the living; the slab under him blown away, he goes down to the floor below.

use std::path::PathBuf;

use bevy::math::Vec2;
use rustline::{
    config::GameConfig,
    systems::{
        combat::Battle,
        garrison::{self, Buildings},
        infantry::{Infantry, floor_under},
        orders::Task,
        pathing::NavGrid,
    },
    world::{VoxelMap, generate_map_with, geography::MapPick},
};

const DT: f32 = 1.0 / 60.0;

/// The map of seed 1001 (desert, city, hills, open) and its first house of two storeys or more that holds three men and
/// whose door spot is walkable, with the squad inside it.
fn squad_inside() -> (GameConfig, VoxelMap, Buildings, Infantry, Battle, usize) {
    let cfg = GameConfig::load(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("config/game.toml")).expect("config");
    let pick = MapPick::from_ids(Some("desert"), Some("city"), Some("hills"), Some("open"), None).expect("pick");
    let (map, land) = generate_map_with(&cfg, 1001, &pick).expect("the map generates");
    let mut bl = Buildings::new(&map, &land.buildings, &cfg.infantry.garrison);
    let nav = NavGrid::from_map(&map, &cfg.pathing);
    let b = (0..bl.list.len())
        .find(|&b| bl.list[b].h > 3.5 && bl.list[b].cap >= 3 && nav.cell_at(bl.list[b].out).is_some_and(|c| nav.standable(c, &cfg.pathing)))
        .expect("a house of two storeys");
    let out = bl.list[b].out;
    let away = (out - bl.list[b].centre()).normalize_or(Vec2::Y);
    let tank = out + away * (6.0 + cfg.infantry.spawn_behind_m);
    let mut inf = Infantry::spawn(&map, &cfg.infantry, &cfg.role, &cfg.pathing, tank, away.x.atan2(away.y)).expect("the squad");
    bl.mark(&mut inf.nav);
    let battle = Battle::new(&cfg.combat, 7);
    for i in 0..inf.squads[0].soldiers.len() {
        garrison::enter(&mut inf, &mut bl, &map, &cfg, &battle, b, (0, i));
    }
    inf.squads[0].task = Task::Garrisoned { b, focus: None };
    (cfg, map, bl, inf, battle, b)
}

/// `secs` seconds of the infantry and the buildings, as the battle runs them.
fn run(cfg: &GameConfig, map: &VoxelMap, inf: &mut Infantry, bl: &mut Buildings, battle: &mut Battle, secs: f32) {
    let mut t = 0.0;
    while t < secs {
        inf.step(map, &cfg.infantry, &cfg.role, &cfg.pathing, DT);
        battle.t += DT;
        garrison::tick(inf, bl, map, None, cfg, battle, DT);
        t += DT;
    }
}

#[test]
fn a_man_killed_upstairs_lies_on_his_floor_his_time_dead_runs_and_his_place_is_free() {
    // Arrange: the squad in the house, one of them up on a storey
    let (cfg, map, mut bl, mut inf, mut battle, b) = squad_inside();
    let g = bl.list[b].g;
    let i = (0..inf.squads[0].soldiers.len()).find(|&i| inf.squads[0].soldiers[i].y > g + 1.0).expect("a man up on a storey");
    let (y0, n) = (inf.squads[0].soldiers[i].y, inf.squads[0].soldiers.len());
    let roof = rustline::systems::infantry::ground_y(&map, inf.squads[0].soldiers[i].pos);
    // Act: he is killed, then 3 s go by
    inf.squads[0].soldiers[i].hp = 0.0;
    run(&cfg, &map, &mut inf, &mut bl, &mut battle, 3.0);
    // Assert: his time dead ran the 3 s; he lies on his floor (not the roof over it, not the ground under it); the house
    // counts only the living, the others still in it
    let m = &inf.squads[0].soldiers[i];
    assert!((m.dead_s - 3.0).abs() < 2.0 * DT, "his time dead runs: {} s after 3 s", m.dead_s);
    assert!((m.y - y0).abs() < 0.01, "he lies on his floor at {y0:.2} m, not at {:.2} (the roof over him at {roof:.2}, the ground floor {g:.2})", m.y);
    assert!(!bl.list[b].occ.contains(&(0, i)), "his place in the house is free");
    assert_eq!(bl.list[b].occ.len(), n - 1, "the living are still inside");
    assert_eq!(garrison::foes_in(&inf, &bl, b, rustline::systems::infantry::Side::Raider), n - 1, "the house's defenders are the living");
}

#[test]
fn the_slab_under_a_man_killed_upstairs_blown_away_he_goes_down_to_the_floor_below() {
    // Arrange: the squad in the house, one of them up on a storey, killed and lying there a second
    let (cfg, mut map, mut bl, mut inf, mut battle, b) = squad_inside();
    let g = bl.list[b].g;
    let i = (0..inf.squads[0].soldiers.len()).find(|&i| inf.squads[0].soldiers[i].y > g + 1.0).expect("a man up on a storey");
    inf.squads[0].soldiers[i].hp = 0.0;
    run(&cfg, &map, &mut inf, &mut bl, &mut battle, 1.0);
    let (p, y0) = (inf.squads[0].soldiers[i].pos, inf.squads[0].soldiers[i].y);
    // Act: the slab under him, a metre deep and two wide, blown away; 3 s more
    let v = map.voxel_m;
    let (cx, cz, k) = ((p.x / v) as i32, (p.y / v) as i32, (y0 / v).round() as i32);
    map.world.fill_box([cx - 4, k - 4, cz - 4], [cx + 4, k, cz + 4], 0).expect("blown");
    run(&cfg, &map, &mut inf, &mut bl, &mut battle, 3.0);
    // Assert: he went down, onto what is solid under him, not under the ground floor
    let m = &inf.squads[0].soldiers[i];
    assert!(m.y < y0 - 0.5, "he goes down with the slab: {:.2} -> {:.2}", y0, m.y);
    assert!(m.y >= g - 0.01, "not under the ground floor {g:.2}: {:.2}", m.y);
    assert!((floor_under(&map, m.pos, m.y) - m.y).abs() < 1e-3, "he lies on what is solid under him: {:.2}", m.y);
    assert!(m.dead_s > 3.9, "his time dead still runs: {}", m.dead_s);
}
