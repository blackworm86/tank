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
    content::data::load,
    systems::{
        combat::{Battle, Rules, sees},
        garrison::{self, Buildings},
        infantry::{Infantry, Side, Soldier, Squad, ground_y},
        jobs::JobRules,
        infantry::FireOnly,
        orders::{self, Command, Field, Solo, Task},
        pathing::NavGrid,
    },
    presentation::squad_view::{Under, on_building, primary},
    world::{MapLand, VoxelMap, damage::ray_hit, generate_map_with, geography::MapPick},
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
    assert_eq!(inf.squads[0].task, Task::Garrisoned { b, focus: None }, "the squad holds the house");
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
    inf.squads[0].task = Task::Garrisoned { b, focus: None };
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
    battle.bands[0].contact = Some(rustline::systems::ai::Contact { at: foe, err_m: 0.0, t: 0.0, seen: true, why: rustline::systems::ai::Why::Order });
    // Act: up to 20 s
    run(&cfg, &map, &mut inf, &mut bl, &mut battle, 20.0, |inf| inf.squads[s].soldiers[0].held.is_some());
    // Assert: he went in at its door
    let m = &inf.squads[s].soldiers[0];
    assert_eq!(m.held.map(|h| h.b), Some(b), "in the house: at {} (door {})", m.pos, door);
    assert_eq!(bl.list[b].occ, vec![(s, 0)]);
    // Act: the target far off (past 1.4 x his reach), then a check
    let range = cfg.role.iter().find(|r| r.id == "rifle").expect("rifle").range_m;
    battle.bands[0].contact = Some(rustline::systems::ai::Contact { at: door + away * (range * 1.4 + 20.0), err_m: 0.0, t: battle.t, seen: true, why: rustline::systems::ai::Why::Order });
    run(&cfg, &map, &mut inf, &mut bl, &mut battle, 1.5, |_| false);
    // Assert: he came out
    assert!(inf.squads[s].soldiers[0].held.is_none() && bl.list[b].occ.is_empty(), "out of the house");
}

#[test]
fn a_band_lodged_in_wait_comes_out_of_its_house_when_the_general_sends_it_on_a_round() {
    // Arrange: a band of two lying in wait at a house, lodged in it before the fight (U-S1)
    let (cfg, map, land) = setup();
    let mut bl = Buildings::new(&map, &land.buildings, &cfg.infantry.garrison);
    let b = house(&cfg, &map, &bl);
    let mut inf = squad_by(&cfg, &map, &bl, b);
    let (out, centre) = (bl.list[b].out, bl.list[b].centre());
    let away = (out - centre).normalize_or(Vec2::Y);
    let s = inf.spawn_band(&map, &cfg.infantry, &cfg.role, &cfg.pathing, out + away * 2.0, "rifle", 2, cfg.infantry.hp, Side::Raider).expect("two raiders");
    let mut battle = Battle::new(&cfg.combat, 7);
    battle.add_band(&cfg.ai, s, 2, 1, vec![centre]);
    battle.bands[0].post = rustline::systems::ai::Post::Ambush;
    garrison::house_ambushes(&mut inf, &mut bl, &map, &cfg, &mut battle);
    assert!(inf.squads[s].soldiers.iter().all(|m| m.held.map(|h| h.b) == Some(b)), "both lodged in the house");
    // Act: the general gives the band a round far from the house (design/ia-generale.md §2.1), then a check
    let round = vec![out + away * 60.0, out + away * 60.0 + away.perp() * 40.0];
    (battle.bands[0].post, battle.bands[0].wps) = (rustline::systems::ai::Post::Patrol, round);
    run(&cfg, &map, &mut inf, &mut bl, &mut battle, 1.5, |_| false);
    // Assert: nobody stays behind in the house
    assert!(inf.squads[s].soldiers.iter().all(|m| m.held.is_none()) && bl.list[b].occ.is_empty(), "out of the house");
}

#[test]
fn men_born_inside_a_house_whose_band_was_sent_on_before_its_first_step_come_out_by_its_door() {
    // Arrange: a band of two born in wait inside a house; the general gives it a round before the houses' first step
    let (cfg, map, land) = setup();
    let mut bl = Buildings::new(&map, &land.buildings, &cfg.infantry.garrison);
    let b = house(&cfg, &map, &bl);
    let mut inf = squad_by(&cfg, &map, &bl, b);
    let (out, centre) = (bl.list[b].out, bl.list[b].centre());
    let away = (out - centre).normalize_or(Vec2::Y);
    let s = inf.spawn_band(&map, &cfg.infantry, &cfg.role, &cfg.pathing, out + away * 2.0, "rifle", 2, cfg.infantry.hp, Side::Raider).expect("two raiders");
    for m in &mut inf.squads[s].soldiers {
        (m.pos, m.prev) = (centre, centre);
    }
    let mut battle = Battle::new(&cfg.combat, 7);
    battle.add_band(&cfg.ai, s, 2, 1, vec![out + away * 60.0, out + away * 60.0 + away.perp() * 40.0]);
    assert_eq!(battle.bands[0].post, rustline::systems::ai::Post::Patrol, "on a round, not in wait");
    // Act: a check of the houses
    run(&cfg, &map, &mut inf, &mut bl, &mut battle, 1.5, |_| false);
    // Assert: nobody is left walled in: each stands outside the house, free to walk
    for m in &inf.squads[s].soldiers {
        assert!(m.held.is_none() && bl.at(m.pos) != Some(b), "out of the house: at {} (centre {centre})", m.pos);
    }
}

/// A raider rifleman put at `at` as squad `inf.squads.len()`.
fn raider_at(cfg: &GameConfig, map: &VoxelMap, inf: &mut Infantry, at: Vec2) -> usize {
    let role = cfg.role.iter().position(|r| r.id == "r_rifle").expect("r_rifle");
    inf.squads.push(Squad::new(Side::Raider, vec![Soldier::new(role, at, ground_y(map, at), 0.0, cfg.enemy.hp)]));
    inf.squads.len() - 1
}

/// The squad inside house `b`, holding it.
fn inside(cfg: &GameConfig, map: &VoxelMap, inf: &mut Infantry, bl: &mut Buildings, battle: &Battle, b: usize) {
    for i in 0..inf.squads[0].soldiers.len() {
        garrison::enter(inf, bl, map, cfg, battle, b, (0, i));
    }
    inf.squads[0].task = Task::Garrisoned { b, focus: None };
}

#[test]
fn an_attack_clicked_on_a_raider_one_of_them_can_hit_from_a_window_keeps_them_in_and_turned_to_him() {
    // Arrange: the squad inside, a raider 12 m out of the door one of them sees
    let (cfg, map, land) = setup();
    let mut bl = Buildings::new(&map, &land.buildings, &cfg.infantry.garrison);
    let b = house(&cfg, &map, &bl);
    let mut inf = squad_by(&cfg, &map, &bl, b);
    let battle = Battle::new(&cfg.combat, 7);
    inside(&cfg, &map, &mut inf, &mut bl, &battle, b);
    let away = (bl.list[b].out - bl.list[b].centre()).normalize_or(Vec2::Y);
    let at = bl.list[b].out + away * 12.0;
    let r = raider_at(&cfg, &map, &mut inf, at);
    // Act
    let line = garrison::fire_from_building(&mut inf, &mut bl, &cfg, 0, (r, 0));
    // Assert: they stay in, the raider their focus (the fight fires on him first: Task::foe)
    assert_eq!(line.as_deref(), Some("Bersaglio ricevuto: lo colpiamo da qui."));
    assert_eq!(inf.squads[0].task, Task::Garrisoned { b, focus: Some((r, 0)) });
    assert_eq!(inf.squads[0].task.foe(), Some((r, 0)));
    assert!(inf.squads[0].soldiers.iter().all(|m| m.held.is_some()), "nobody came out");
    // Act: the same raider far out of every weapon's reach
    let far = bl.list[b].out + away * 400.0;
    inf.squads[r].soldiers[0].pos = far;
    inf.squads[0].task = Task::Garrisoned { b, focus: None };
    // Assert: none can, so the order goes on as an attack (out they go, orders.rs)
    assert_eq!(garrison::fire_from_building(&mut inf, &mut bl, &cfg, 0, (r, 0)), None);
    assert_eq!(inf.squads[0].task, Task::Garrisoned { b, focus: None });
}

#[test]
fn a_bearing_dragged_onto_a_house_holds_the_side_it_points_to_from_outside_that_wall() {
    // Arrange: the squad out of the house
    let (cfg, map, land) = setup();
    let mut bl = Buildings::new(&map, &land.buildings, &cfg.infantry.garrison);
    let b = house(&cfg, &map, &bl);
    let mut inf = squad_by(&cfg, &map, &bl, b);
    let battle = Battle::new(&cfg.combat, 7);
    let h = bl.list[b].clone();
    let c = h.centre();
    let out = cfg.infantry.garrison.facade_out_m;
    // Act: sent in with a bearing toward +x
    let line = garrison::order_garrison_facing(&mut inf, &mut bl, &map, &cfg, 0, b, Some(std::f32::consts::FRAC_PI_2));
    // Assert: in they go, the sector from the middle of the east wall, just outside it
    assert_eq!(line.as_deref(), Some("Entriamo nell'edificio!"));
    assert!(matches!(inf.squads[0].task, Task::Garrison { b: tb, .. } if tb == b));
    let w = inf.squads[0].sector.expect("a sector");
    assert!(w.at.distance(Vec2::new(c.x + h.w as f32 / 2.0 + out, c.y)) < 1e-4, "from the east wall: {}", w.at);
    // Act: inside, a bearing toward -z dragged onto the same house
    inside(&cfg, &map, &mut inf, &mut bl, &battle, b);
    let line = garrison::order_garrison_facing(&mut inf, &mut bl, &map, &cfg, 0, b, Some(std::f32::consts::PI));
    // Assert: they stay at their windows and take the south side
    assert_eq!(line.as_deref(), Some("Ricevuto, teniamo quel lato."));
    assert_eq!(inf.squads[0].task, Task::Garrisoned { b, focus: None });
    let w = inf.squads[0].sector.expect("a sector");
    assert!(w.at.distance(Vec2::new(c.x, c.y - h.d as f32 / 2.0 - out)) < 1e-4, "from the south wall: {}", w.at);
    assert!(inf.squads[0].soldiers.iter().all(|m| m.held.is_some_and(|x| x.b == b)), "nobody came out");
    // Act: sent in without a bearing: no sector
    garrison::order_garrison_facing(&mut inf, &mut bl, &map, &cfg, 0, b, None);
    assert_eq!(inf.squads[0].sector, None);
}

#[test]
fn a_trained_squad_fighting_on_its_own_takes_a_free_house_near_it_and_a_green_one_does_not() {
    // Arrange: the squad of riflemen 6 m out of a house's door, a raider 20 m past it, the squad under fire
    let (cfg, map, land) = setup();
    let jobs = JobRules::from_content(&load(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("data")).expect("data/ loads").0);
    let rifle = cfg.role.iter().position(|r| r.id == "rifle").expect("rifle");
    for rank in [0, 1] {
        let mut bl = Buildings::new(&map, &land.buildings, &cfg.infantry.garrison);
        let b = house(&cfg, &map, &bl);
        let mut inf = squad_by(&cfg, &map, &bl, b);
        let mut battle = Battle::new(&cfg.combat, 7);
        let away = (bl.list[b].out - bl.list[b].centre()).normalize_or(Vec2::Y);
        raider_at(&cfg, &map, &mut inf, bl.list[b].out + away * 26.0);
        let q = &mut inf.squads[0];
        (q.follows, q.sector, q.task) = (false, None, Task::Free);
        for m in &mut q.soldiers {
            (m.role, m.job.rank) = (rifle, rank);
            m.path.clear();
        }
        let (p0, y0) = (inf.squads[0].soldiers[0].pos, inf.squads[0].soldiers[0].y);
        battle.blast_side(&cfg.ai, &mut inf, Side::Player, Vec3::new(p0.x, y0 + 0.9, p0.y), 0.5, 0.0, p0);
        // Act
        garrison::sense(&mut inf, &mut bl, &map, &cfg, &mut battle, &jobs, None);
        // Assert: a rifleman of rank 1 is at level 4 (ai_bld_level): in; of rank 0, level 3: not
        let took = matches!(inf.squads[0].task, Task::Garrison { .. });
        assert_eq!(took, rank == 1, "rank {rank}: {:?}", inf.squads[0].task);
        assert_eq!(said(&battle, "Prendiamo quell'edificio!"), rank == 1);
        if took {
            // Act: again at once: nothing new before ai_sense_cd
            inf.squads[0].task = Task::Free;
            garrison::sense(&mut inf, &mut bl, &map, &cfg, &mut battle, &jobs, None);
            assert_eq!(inf.squads[0].task, Task::Free, "not again within {} s", cfg.infantry.garrison.ai_sense_s);
        }
    }
}

#[test]
fn the_players_order_to_a_man_comes_before_the_house_his_squad_would_take_by_itself() {
    // Arrange: the same trained squad under fire 6 m out of a house's door
    let (cfg, map, land) = setup();
    let jobs = JobRules::from_content(&load(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("data")).expect("data/ loads").0);
    let rifle = cfg.role.iter().position(|r| r.id == "rifle").expect("rifle");
    let at = Vec2::new(10.0, 10.0);
    // what the man is on, whose power waits, whether the squad takes the house
    for (solo, waits, takes) in [
        (None, None, true),
        (None, Some(0), false),
        (None, Some(1), true),
        (Some(Solo::Charge { at }), None, false),
        (Some(Solo::Mines { at }), None, false),
        (Some(Solo::Rejoin { quiet: false }), None, true),
    ] {
        let what = format!("{solo:?}, waiting {waits:?}");
        let mut bl = Buildings::new(&map, &land.buildings, &cfg.infantry.garrison);
        let b = house(&cfg, &map, &bl);
        let mut inf = squad_by(&cfg, &map, &bl, b);
        let mut battle = Battle::new(&cfg.combat, 7);
        let away = (bl.list[b].out - bl.list[b].centre()).normalize_or(Vec2::Y);
        raider_at(&cfg, &map, &mut inf, bl.list[b].out + away * 26.0);
        let q = &mut inf.squads[0];
        (q.follows, q.sector, q.task) = (false, None, Task::Free);
        for m in &mut q.soldiers {
            (m.role, m.job.rank) = (rifle, 1);
            m.path.clear();
        }
        q.soldiers[0].solo = solo;
        let (p0, y0) = (q.soldiers[0].pos, q.soldiers[0].y);
        battle.blast_side(&cfg.ai, &mut inf, Side::Player, Vec3::new(p0.x, y0 + 0.9, p0.y), 0.5, 0.0, p0);
        // Act
        garrison::sense(&mut inf, &mut bl, &map, &cfg, &mut battle, &jobs, waits);
        // Assert
        assert_eq!(matches!(inf.squads[0].task, Task::Garrison { .. }), takes, "{what}");
        assert_eq!(garrison::going_alone(&inf, &bl, 0), takes, "{what}");
        if !takes {
            assert_eq!(inf.squads[0].soldiers[0].solo, solo, "{what}: he keeps it");
            continue;
        }
        // it gives the house up for an order to one of its men, and only a house of its own choice
        assert!(garrison::give_way(&mut inf, &mut bl, &cfg, 0), "{what}");
        assert_eq!(inf.squads[0].task, Task::Free);
        assert!(inf.squads[0].soldiers.iter().all(|m| !m.moving() && m.held.is_none()), "it holds where it is");
        garrison::order_garrison(&mut inf, &mut bl, &map, &cfg, 0, b);
        assert!(!garrison::give_way(&mut inf, &mut bl, &cfg, 0), "ordered in, it goes in");
        assert!(matches!(inf.squads[0].task, Task::Garrison { .. }));
    }
}

#[test]
fn a_rocket_man_inside_takes_a_window_his_rocket_goes_out_of() {
    // Arrange: the first house and threat 12 m off it (one of 8 bearings) where the place a rocket man would take for
    // the height and the line of sight alone has a wall in his rocket's way, while another of its places has none
    let (cfg, map, land) = setup();
    let mut bl = Buildings::new(&map, &land.buildings, &cfg.infantry.garrison);
    let b0 = house(&cfg, &map, &bl);
    let inf = squad_by(&cfg, &map, &bl, b0);
    let c = &cfg.infantry.garrison;
    let mut no_bonus = c.clone();
    no_bonus.rocket_window = 0.0;
    let m = &inf.squads[0].soldiers[0];
    let clear = |b: &garrison::Bld, (s, y): (Vec2, f32), t: Vec3| garrison::rocket_clear(&map, garrison::rocket_muzzle(s, b.g + y, 1.5, Vec2::new(t.x, t.z)), t, c.rocket_clear_end);
    let mut case = None;
    let houses: Vec<usize> = (0..bl.list.len()).filter(|&b| bl.list[b].cap >= 3 && !bl.list[b].ruined).collect();
    'find: for b in houses {
        for k in 0..8 {
            let h = bl.list[b].clone();
            let a = k as f32 * std::f32::consts::TAU / 8.0;
            let tp = h.centre() + Vec2::new(a.sin(), a.cos()) * (h.w.max(h.d) as f32 / 2.0 + 12.0);
            let t = Vec3::new(tp.x, ground_y(&map, tp) + 1.15, tp.y);
            let without = garrison::slot_for(&mut bl, &map, &inf.nav, &no_bonus, b, m, "at", 0, Some(t), &[], 0.0);
            let levels = bl.levels(&map, b, 0.0);
            let some = h.slots.iter().any(|&sl| levels.iter().any(|&y| garrison::stand(&map, &h, sl, y) && clear(&h, (sl, y), t)));
            if !clear(&h, without, t) && some {
                case = Some((b, t, without));
                break 'find;
            }
        }
    }
    let (b, t, without) = case.expect("a house and a bearing where the rocket's window matters");
    // Act
    let with = garrison::slot_for(&mut bl, &map, &inf.nav, c, b, m, "at", 0, Some(t), &[], 0.0);
    // Assert: with rocket_window he takes a place his rocket goes out of
    assert!(clear(&bl.list[b], with, t), "his rocket goes out of his window: {with:?} (without the bonus {without:?})");
}

#[test]
fn on_a_generated_map_a_click_on_any_wall_of_a_house_sends_the_squad_in_and_up() {
    // Arrange: the map of seed 1001 (design/map-quality.md: desert, city, hills, open), a house of two storeys or more
    // that holds the squad, the squad set down out of its door
    let cfg = GameConfig::load(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("config/game.toml")).expect("config");
    let pick = MapPick::from_ids(Some("desert"), Some("city"), Some("hills"), Some("open"), None).expect("pick");
    let (map, land) = generate_map_with(&cfg, 1001, &pick).expect("the map generates");
    let mut bl = Buildings::new(&map, &land.buildings, &cfg.infantry.garrison);
    let nav = NavGrid::from_map(&map, &cfg.pathing);
    let b = (0..bl.list.len())
        .find(|&b| bl.list[b].h > 3.5 && bl.list[b].cap >= 3 && nav.cell_at(bl.list[b].out).is_some_and(|c| nav.standable(c, &cfg.pathing)))
        .expect("a house of two storeys to go into");
    let mut inf = squad_by(&cfg, &map, &bl, b);
    let mut battle = Battle::new(&cfg.combat, 7);
    let n = inf.squads[0].soldiers.len();
    // Act: the right button on the middle of its wall facing +x, as the pointer's ray meets it from 40 m off and 30 m up
    let h = &bl.list[b];
    let aim = Vec3::new((h.x0 + h.w) as f32, h.g + 1.5, h.centre().y);
    let eye = aim + Vec3::new(40.0, 30.0, 0.0);
    let vm = map.voxel_m;
    let (_, hit) = ray_hit(&map.world, eye / vm, aim - eye, 80.0 / vm, |_| true).expect("the ray meets the wall");
    let at = Vec2::new(hit.x, hit.z) * vm;
    inf.pick(Some(0), false);
    let what = on_building(&inf, &bl, &cfg.infantry.garrison, Under::Ground, at, &[0]);
    let cmd = primary(&cfg.infantry.orders, &inf, what, at, None, &[0]);
    // the order as the orders' system gives it (orders.rs: Command::Garrison)
    let Some(Command::Garrison(got, face)) = cmd else { panic!("a click on the wall at {at} is not an order to go in: {what:?}, {cmd:?}") };
    // through the one `give` every order goes through (orders.rs), as the game gives it
    let r = Rules { combat: &cfg.combat, enemy: &cfg.enemy, ai: &cfg.ai, inf: &cfg.infantry, roles: &cfg.role, pc: &cfg.pathing, tank: &cfg.tank };
    let mut f = Field { bl: Some(&mut bl), map: Some(&map), cfg: Some(&cfg), ..Field::tank(None) };
    let line = orders::give(&mut inf, 0, Command::Garrison(got, face), &r, &mut f);
    run(&cfg, &map, &mut inf, &mut bl, &mut battle, 40.0, |inf| matches!(inf.squads[0].task, Task::Garrisoned { .. }));
    // Assert: the point lies just outside the footprint, yet the house is picked; all in, up off the ground floor
    assert_eq!(bl.at(at), None, "the ray stops on the wall's outer face: {at}");
    assert_eq!(got, b, "the house clicked");
    assert_eq!(line.as_deref(), Some("Entriamo nell'edificio!"));
    assert_eq!(inf.squads[0].task, Task::Garrisoned { b, focus: None }, "the squad holds the house");
    assert_eq!(bl.list[b].occ.len(), n);
    let h = &bl.list[b];
    for m in &inf.squads[0].soldiers {
        let held = m.held.expect("inside");
        assert_eq!(held.b, b);
        assert_eq!(bl.at(m.pos), Some(b), "inside its footprint: {}", m.pos);
        assert!(m.y >= h.g && m.y <= h.g + h.h, "on a floor of the house: {} (ground floor {})", m.y, h.g);
    }
    assert!(inf.squads[0].soldiers.iter().any(|m| m.y > h.g + 1.0), "some of them up on a storey: {:?}", inf.squads[0].soldiers.iter().map(|m| m.y - h.g).collect::<Vec<_>>());
}

#[test]
fn a_sector_suppressed_or_covered_from_inside_a_house_keeps_the_squad_in_at_the_windows() {
    // Arrange: the squad inside the house, a sector dragged from it out of its door, 20 m long
    let (cfg, map, land) = setup();
    let mut bl = Buildings::new(&map, &land.buildings, &cfg.infantry.garrison);
    let b = house(&cfg, &map, &bl);
    let mut inf = squad_by(&cfg, &map, &bl, b);
    let battle = Battle::new(&cfg.combat, 7);
    inside(&cfg, &map, &mut inf, &mut bl, &battle, b);
    let away = (bl.list[b].out - bl.list[b].centre()).normalize_or(Vec2::Y);
    let at = bl.list[b].centre();
    let tip = bl.list[b].out + away * 20.0;
    let face = away.x.atan2(away.y);
    let r = Rules { combat: &cfg.combat, enemy: &cfg.enemy, ai: &cfg.ai, inf: &cfg.infantry, roles: &cfg.role, pc: &cfg.pathing, tank: &cfg.tank };
    // Act: suppress the sector
    let mut f = Field { bl: Some(&mut bl), map: Some(&map), cfg: Some(&cfg), ..Field::tank(None) };
    let line = orders::give(&mut inf, 0, Command::SuppArea { at, tip, face }, &r, &mut f);
    // Assert: they stay in, holding that side, the tip theirs to suppress
    assert_eq!(line.as_deref(), Some("Ricevuto: fuoco di soppressione sul settore dalle finestre."));
    assert_eq!(inf.squads[0].task, Task::Garrisoned { b, focus: None });
    assert!(inf.squads[0].soldiers.iter().all(|m| m.held.is_some_and(|h| h.b == b)), "nobody came out");
    assert_eq!(inf.squads[0].area, Some(tip));
    assert!(inf.squads[0].sector.is_some_and(|w| (w.face - face).abs() < 1e-4), "the side dragged");
    // Act: cover the sector instead (the sniper's special: one of them a sniper)
    inf.squads[0].soldiers[0].role = cfg.role.iter().position(|d| d.id == "sniper").expect("sniper");
    let mut f = Field { bl: Some(&mut bl), map: Some(&map), cfg: Some(&cfg), ..Field::tank(None) };
    let line = orders::give(&mut inf, 0, Command::Overwatch { at, face }, &r, &mut f);
    // Assert: still in, firing only into the sector, the suppression over
    assert_eq!(line.as_deref(), Some("Copriamo il settore dalle finestre: tiriamo solo lì."));
    assert!(inf.squads[0].soldiers.iter().all(|m| m.held.is_some_and(|h| h.b == b)), "nobody came out");
    assert_eq!((inf.squads[0].only, inf.squads[0].area), (FireOnly::Sector, None));
}
