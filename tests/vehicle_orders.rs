//! Our support vehicles picked and ordered as the squads are (design/orders.md section 6, schema step f): the five
//! orders the table's `vehicles` column admits (move, move and watch, attack, follow the tank, hold) and none of the
//! infantry's; the riders going with the vehicle; following vehicles in a row behind the tank; a vehicle told to
//! attack closing to its reach and firing on him first; one watching a sector firing only into it; the right click on
//! a vehicle of ours with a squad picked getting them on.

use std::path::PathBuf;

use bevy::{ecs::system::RunSystemOnce, prelude::*};
use rustline::{
    config::GameConfig,
    content::data::Content,
    presentation::squad_view::{Under, primary, vehicle_command, vehicle_key},
    systems::{
        combat::{Battle, Target},
        formation::TankAt,
        infantry::{Aboard, Infantry, OrderKind, Side, Soldier, Squad},
        orders::Command,
        pathing::NavGrid,
        transport::{self, Transports, VehOrder},
    },
};

fn cfg() -> GameConfig {
    GameConfig::load(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("config/game.toml")).expect("config")
}

fn content() -> Content {
    rustline::content::data::load(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("data")).expect("data/").0
}

/// Squad 0 ours at `ours`, squad 1 the raiders at `foes` holding fire, squad 2 ours at `others`; the kinds read and a
/// jeep of squad 0 at (60, 50) facing +z.
fn field(cfg: &GameConfig, ours: &[Vec2], foes: &[Vec2], others: &[Vec2]) -> (Infantry, Transports, u32) {
    let man = |p: Vec2| Soldier::new(0, p, 1.0, 0.0, 1e6);
    let mut a = Squad::new(Side::Player, ours.iter().map(|&p| man(p)).collect());
    a.name = "Squadra 1".into();
    let mut c = Squad::new(Side::Player, others.iter().map(|&p| man(p)).collect());
    c.name = "Squadra 3".into();
    let raider = |p: Vec2| {
        let mut m = man(p);
        m.cool = 1e9;
        m
    };
    let inf = Infantry { squads: vec![a, Squad::new(Side::Raider, foes.iter().map(|&p| raider(p)).collect()), c], nav: NavGrid::flat(200, 1.0), selected: None, links: Default::default() };
    let mut tr = Transports::default();
    tr.read(&content(), &cfg.infantry.ride);
    let id = tr.place(0, 0, Vec2::new(60.0, 50.0), 0.0, 1.0);
    (inf, tr, id)
}

fn order(tr: &Transports, id: u32) -> Option<VehOrder> {
    tr.by_id(id).and_then(|t| t.order)
}

#[test]
fn a_vehicle_takes_the_five_orders_of_its_column_and_none_of_the_infantrys() {
    // Arrange
    let cfg = cfg();
    let (inf, mut tr, id) = field(&cfg, &[Vec2::new(40.0, 40.0)], &[Vec2::new(60.0, 120.0)], &[]);
    let t = &cfg.infantry.orders;
    let at = Vec2::new(80.0, 90.0);
    let go = |face| Command::Ground { kind: OrderKind::Cover, at, face, quiet: false, append: false };
    // Act / Assert: move
    assert_eq!(transport::give(&mut tr, &inf, id, go(None), t).as_deref(), Some("Ricevuto, ci spostiamo."));
    assert_eq!(order(&tr, id), Some(VehOrder::Move { at, sector: None }));
    assert_eq!(transport::goal_of(&inf, &tr, 0, &[], &cfg.infantry.ride), Some(at), "to the point itself, its squad's order or not");
    // move and watch: the sector as wide and deep as the table's row
    assert!(transport::give(&mut tr, &inf, id, go(Some(0.5)), t).is_some());
    let row = t.row("move_watch");
    let Some(VehOrder::Move { sector: Some(sec), .. }) = order(&tr, id) else { panic!("no sector") };
    assert_eq!((sec.at, sec.face, sec.arc, sec.depth), (at, 0.5, row.arc_deg.to_radians(), row.depth_m));
    // attack, follow, hold
    assert!(transport::give(&mut tr, &inf, id, Command::Attack((1, 0)), t).is_some());
    assert_eq!(order(&tr, id), Some(VehOrder::Attack((1, 0))));
    assert!(transport::give(&mut tr, &inf, id, Command::Follow, t).is_some());
    assert_eq!(order(&tr, id), Some(VehOrder::Follow { at: None }));
    assert!(transport::give(&mut tr, &inf, id, Command::Hold, t).is_some());
    assert_eq!(order(&tr, id), Some(VehOrder::Hold { at: Vec2::new(60.0, 50.0) }));
    // none of the infantry's: into a building, an ambush, the tank's bay, a quiet leg
    for cmd in [Command::Garrison(0, None), Command::Ambush { at, face: None }, Command::Board, Command::Ground { kind: OrderKind::Move, at, face: None, quiet: true, append: false }] {
        assert_eq!(transport::give(&mut tr, &inf, id, cmd, t), None, "{cmd:?}");
    }
    assert_eq!(order(&tr, id), Some(VehOrder::Hold { at: Vec2::new(60.0, 50.0) }), "a refused order leaves the last");
}

#[test]
fn whoever_rides_it_goes_with_it_and_its_squad_riding_it_takes_it_back() {
    // Arrange: a man of squad 3 on squad 1's jeep; squad 1 on foot with an order of its own
    let cfg = cfg();
    let rc = &cfg.infantry.ride;
    let (mut inf, mut tr, id) = field(&cfg, &[Vec2::new(40.0, 40.0)], &[], &[Vec2::new(60.0, 50.0)]);
    inf.squads[2].soldiers[0].aboard = Aboard::Seat { veh: id, seat: 0 };
    inf.squads[0].order = Some((OrderKind::Cover, Vec2::new(10.0, 10.0)));
    let at = Vec2::new(90.0, 140.0);
    transport::give(&mut tr, &inf, id, Command::Ground { kind: OrderKind::Cover, at, face: None, quiet: false, append: false }, &cfg.infantry.orders).expect("taken");
    // Act: it drove there
    assert_eq!(transport::goal_of(&inf, &tr, 0, &[], rc), Some(at), "its own order, not its squad's");
    tr.list[0].d.pos = at;
    transport::seat_all(&mut inf, &tr, None, &cfg.infantry, &cfg.pathing);
    // Assert: the rider with it
    assert!(inf.squads[2].soldiers[0].pos.distance(at) < 3.0, "{}", inf.squads[2].soldiers[0].pos);
    // its squad on foot ordered: it keeps its own order
    transport::squad_ordered(&mut tr, &inf, 0);
    assert!(order(&tr, id).is_some());
    // its squad riding it ordered: it carries them again
    inf.squads[0].soldiers[0].aboard = Aboard::Seat { veh: id, seat: 1 };
    transport::squad_ordered(&mut tr, &inf, 0);
    assert_eq!(order(&tr, id), None);
    assert_eq!(transport::goal_of(&inf, &tr, 0, &[], rc), Some(Vec2::new(10.0, 10.0)));
}

#[test]
fn vehicles_following_the_tank_keep_a_row_behind_it() {
    // Arrange: two jeeps told to follow; the tank at (100, 100) facing +z
    let cfg = cfg();
    let rc = &cfg.infantry.ride;
    let (inf, mut tr, a) = field(&cfg, &[Vec2::new(40.0, 40.0)], &[], &[Vec2::new(70.0, 40.0)]);
    let b = tr.place(0, 2, Vec2::new(70.0, 50.0), 0.0, 1.0);
    for id in [a, b] {
        transport::give(&mut tr, &inf, id, Command::Follow, &cfg.infantry.orders).expect("taken");
    }
    let tank = TankAt { pos: Vec2::new(100.0, 100.0), heading: 0.0, half: cfg.tank.half_length_m, gun: 0.0 };
    // Act
    transport::follow_posts(&mut tr, tank, rc);
    // Assert: behind the tail, apart side to side
    let ga = transport::goal_of(&inf, &tr, 0, &[], rc).expect("a post");
    let gb = transport::goal_of(&inf, &tr, 1, &[], rc).expect("a post");
    let back = 100.0 - (tank.half + tr.list[0].d.rad + rc.follow_back_m);
    assert!((ga.y - back).abs() < 1e-3 && (ga.x - 100.0).abs() < 1e-3, "{ga}");
    assert!((gb.y - back).abs() < 1e-3 && (gb.x - ga.x).abs() >= rc.follow_side_m - 1e-3, "{gb}");
}

#[test]
fn told_to_attack_it_closes_within_its_reach() {
    // Arrange: a raider 150 m ahead
    let cfg = cfg();
    let rc = &cfg.infantry.ride;
    let foe = Vec2::new(60.0, 200.0);
    let (inf, mut tr, id) = field(&cfg, &[Vec2::new(40.0, 40.0)], &[foe], &[]);
    // Act
    transport::give(&mut tr, &inf, id, Command::Attack((1, 0)), &cfg.infantry.orders).expect("taken");
    let g = transport::goal_of(&inf, &tr, 0, &[], rc).expect("a goal");
    // Assert
    let reach = tr.def(&tr.list[0]).range;
    assert!(g.distance(foe) <= reach * rc.attack_close && g.y < foe.y, "{g} reach {reach}");
}

/// One frame of the vehicles' guns; the rounds fired and the point the first one's gun aims at.
fn guns(cfg: &GameConfig, inf: Infantry, tr: Transports) -> (Vec<Target>, Option<Vec3>) {
    let mut w = World::new();
    w.insert_resource(cfg.clone());
    w.insert_resource(Time::<()>::default());
    w.insert_resource(inf);
    w.insert_resource(tr);
    w.insert_resource(Battle::new(&cfg.combat, 7));
    w.run_system_once(transport::fire_all).expect("the guns");
    let aim = w.resource::<Transports>().list[0].aim;
    (w.resource::<Battle>().carried.iter().map(|r| r.target).collect(), aim)
}

#[test]
fn watching_a_sector_its_gun_fires_only_into_it_and_told_to_attack_on_him_first() {
    // Arrange: two raiders ahead of the jeep's gun, 15 m and 25 m
    let cfg = cfg();
    let (near, far) = (Vec2::new(60.0, 65.0), Vec2::new(60.0, 75.0));
    let free = |order: Option<VehOrder>| {
        let (inf, mut tr, _) = field(&cfg, &[Vec2::new(40.0, 40.0)], &[near, far], &[]);
        tr.list[0].order = order;
        guns(&cfg, inf, tr)
    };
    let sector = |face: f32| rustline::systems::orders::Sector { at: Vec2::new(60.0, 50.0), face, arc: 1.5, depth: 60.0 };
    // Act
    let (any, _) = free(None);
    let (behind, _) = free(Some(VehOrder::Move { at: Vec2::new(60.0, 50.0), sector: Some(sector(std::f32::consts::PI)) }));
    let (ahead, _) = free(Some(VehOrder::Move { at: Vec2::new(60.0, 50.0), sector: Some(sector(0.0)) }));
    let (_, told) = free(Some(VehOrder::Attack((1, 1))));
    // Assert
    assert_eq!(any, [Target::Man(1, 0)], "the nearest");
    assert!(behind.is_empty(), "fired out of its sector: {behind:?}");
    assert_eq!(ahead, [Target::Man(1, 0)]);
    assert!(told.is_some_and(|a| (a.z - far.y).abs() < 1e-3), "its gun on the raider it was told to attack: {told:?}");
}

#[test]
fn the_right_click_gives_the_vehicles_their_order_and_a_squad_picked_gets_on_one_of_ours() {
    // Arrange
    let cfg = cfg();
    let t = &cfg.infantry.orders;
    let (inf, _, id) = field(&cfg, &[Vec2::new(40.0, 40.0)], &[Vec2::new(60.0, 120.0)], &[]);
    let at = Vec2::new(5.0, 6.0);
    // Act / Assert: the vehicles picked
    assert_eq!(vehicle_command(t, Under::Foe((1, 0)), at, None), Some(Command::Attack((1, 0))));
    assert_eq!(vehicle_command(t, Under::Tank, at, None), Some(Command::Follow));
    assert_eq!(vehicle_command(t, Under::Transport(id), at, None), None);
    let watch = vehicle_command(t, Under::Ground, at, Some(1.0)).expect("move and watch");
    assert_eq!(watch.id(), "move_watch");
    assert_eq!(vehicle_command(t, Under::Ground, at, None).map(|c| c.id()), Some("move_cover"));
    assert_eq!(t.row("move_cover").short_for(true), "Vai qui", "the cursor says it as the vehicles'");
    assert_eq!(t.row("move_cover").short_for(false), "Al riparo");
    assert_eq!(vehicle_key(t, "hold"), Some(Command::Hold));
    assert_eq!(vehicle_key(t, "follow"), Some(Command::Follow));
    assert_eq!(vehicle_key(t, "ambush"), None);
    // a squad picked, the right click on our jeep: on it
    assert_eq!(primary(t, &inf, Under::Transport(id), Vec2::new(60.0, 50.0), None, &[0]), Some(Command::Ride(id)));
}
