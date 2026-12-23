//! Phase 6, slice 4: the transports (src/systems/transport.rs), from the JS at commit 35266ce (js/systems/ride.js,
//! squads.js orderBoard, unloadSquad, quickOut): the command tank's bay, the squads' jeeps and half-tracks, the
//! riders. On a flat grid with the men set by hand; the shipped values and the kinds' numbers from data/.

use std::path::PathBuf;

use bevy::prelude::*;
use rustline::{
    config::GameConfig,
    content::data::Content,
    systems::{
        combat::{Battle, HullMark, Rules, seen_by_player},
        formation::TankAt,
        infantry::{Aboard, Infantry, OrderKind, Side, Soldier, Squad},
        orders::Task,
        pathing::NavGrid,
        tank::{Ground, Tank},
        transport::{self, Transports},
    },
};

const DT: f32 = 1.0 / 60.0;
/// The raider band, side by side.
const BAND: [Vec2; 2] = [Vec2::new(150.0, 100.0), Vec2::new(151.0, 100.0)];

fn shipped_config() -> GameConfig {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("config/game.toml");
    GameConfig::load(&path).expect("config/game.toml loads")
}

fn content() -> Content {
    rustline::content::data::load(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("data")).expect("data/").0
}

struct Flat;
impl Ground for Flat {
    fn sample(&self, x: f32, z: f32) -> Option<(f32, f32)> {
        ((0.0..200.0).contains(&x) && (0.0..200.0).contains(&z)).then_some((1.0, 0.0))
    }
}

fn rules(cfg: &GameConfig) -> Rules<'_> {
    Rules { combat: &cfg.combat, enemy: &cfg.enemy, ai: &cfg.ai, inf: &cfg.infantry, roles: &cfg.role, pc: &cfg.pathing, tank: &cfg.tank }
}

/// Squad 0 ours at `ours`, squad 1 the raiders at [`BAND`] (`raider_cool` seconds before they fire), squad 2 ours at
/// `others`; the tank at `tank_at` facing +z; the kinds read.
fn setup(cfg: &GameConfig, ours: &[Vec2], others: &[Vec2], tank_at: Vec2, raider_cool: f32) -> (Infantry, Battle, Tank, Transports) {
    let man = |p: Vec2, cool: f32, hp: f32| {
        let mut m = Soldier::new(0, p, 1.0, 0.0, hp);
        m.cool = cool;
        m
    };
    let mut a = Squad::new(Side::Player, ours.iter().map(|&p| man(p, 0.0, 1e6)).collect());
    a.name = "Squadra 1".into();
    let mut c = Squad::new(Side::Player, others.iter().map(|&p| man(p, 0.0, 1e6)).collect());
    c.name = "Squadra 3".into();
    let inf = Infantry {
        squads: vec![a, Squad::new(Side::Raider, BAND.iter().map(|&p| man(p, raider_cool, 1e6)).collect()), c],
        nav: NavGrid::flat(200, 1.0),
        selected: None,
        links: Default::default(),
    };
    let mut b = Battle::new(&cfg.combat, 7);
    b.add_band(&cfg.ai, 1, BAND.len(), 2, vec![BAND[0]]);
    let mut tank = Tank::spawn(&cfg.tank, &Flat, 200.0).expect("the tank on flat ground");
    (tank.pos, tank.heading) = (tank_at, 0.0);
    let mut tr = Transports::default();
    tr.read(&content(), &cfg.infantry.ride);
    (inf, b, tank, tr)
}

fn at(cfg: &GameConfig, t: &Tank) -> TankAt {
    TankAt { pos: t.pos, heading: t.heading, half: cfg.tank.half_length_m, gun: t.turret_yaw }
}

/// `secs` of the rides' upkeep and the men's walk; the radio's lines.
fn ride_for(cfg: &GameConfig, inf: &mut Infantry, tr: &Transports, tank: &Tank, secs: f32) -> Vec<String> {
    let mut said = Vec::new();
    for _ in 0..(secs / DT) as usize {
        said.extend(transport::upkeep(inf, tr, Some(at(cfg, tank)), &cfg.infantry, &cfg.pathing, DT).into_iter().map(|(_, l)| l));
        inf.walk_all(&cfg.infantry, &cfg.role, &cfg.pathing, |_| 1.0, DT);
        transport::seat_all(inf, tr, Some((at(cfg, tank), 1.0)), &cfg.infantry, &cfg.pathing);
    }
    said
}

fn aboard(inf: &Infantry, s: usize) -> Vec<Aboard> {
    inf.squads[s].soldiers.iter().map(|m| m.aboard).collect()
}

#[test]
fn the_kinds_are_the_js_jeep_and_half_track() {
    let cfg = shipped_config();
    let (.., tr) = setup(&cfg, &[], &[], Vec2::splat(50.0), 1e9);
    let jeep = &tr.defs[0];
    assert_eq!((jeep.id.as_str(), jeep.name.as_str(), jeep.seats_at.len(), jeep.rad, jeep.hp), ("jeep", "Jeep", 4, 1.75, 250.0));
    assert!((jeep.floor - 0.53).abs() < 1e-6 && jeep.range > 20.0 && jeep.rate > 0.0, "{jeep:?}");
    let ht = &tr.defs[1];
    assert_eq!((ht.name.as_str(), ht.seats_at.len(), ht.rad, ht.hp), ("Half Track", 6, 2.4, 600.0));
    assert!(ht.damage > jeep.damage, "the heavy machine gun hits harder: {} vs {}", ht.damage, jeep.damage);
    assert!((tr.board_r - 3.0).abs() < 1e-6 && (tr.walk_max - 40.0).abs() < 1e-6, "board_radius, order_walk_max");
}

/// The half-track's bay as its model draws it (tools/asset-pipeline/modelli/mano_src/alleato_semicingolato.py: the cab
/// ends at BAY_S0 3.95 m, the back wall at 6.07 m of the sheet, 0.82 m and 2.92 m behind the middle in the model),
/// metres forward of the middle: its back and its front.
const HTRACK_BAY: (f32, f32) = (-2.92, -0.82);

#[test]
fn the_half_track_s_riders_sit_in_its_bay_never_in_its_cab() {
    let cfg = shipped_config();
    let (.., tr) = setup(&cfg, &[], &[], Vec2::splat(50.0), 1e9);
    let ht = tr.defs.iter().find(|d| d.id == "htrack").expect("the half-track's kind");
    assert!(!ht.seats_at.is_empty(), "the half-track carries riders");
    for s in &ht.seats_at {
        // a rider's body is about 0.4 m deep: half of it on each side of his seat stays in the bay
        assert!(s.y < HTRACK_BAY.1 - 0.2 && s.y > HTRACK_BAY.0 + 0.2, "a seat at {s} is out of the bay {HTRACK_BAY:?}");
    }
}

#[test]
fn a_squad_told_to_board_walks_to_the_tail_and_climbs_in_while_there_are_seats() {
    // Arrange: three men 15 m behind the tank, two seats in its bay.
    let cfg = shipped_config();
    let men = [Vec2::new(100.0, 85.0), Vec2::new(101.0, 85.0), Vec2::new(99.0, 85.0)];
    let (mut inf, _, tank, mut tr) = setup(&cfg, &men, &[], Vec2::new(100.0, 100.0), 1e9);
    tr.bay = 2;
    // Act
    let said = transport::board(&mut inf, 0, tr.bay).expect("an answer");
    let lines = ride_for(&cfg, &mut inf, &tr, &tank, 20.0);
    // Assert: two in, the third left outside, the squad says so.
    assert_eq!(said.1, "Arriviamo, teneteci un posto!");
    assert_eq!(aboard(&inf, 0).iter().filter(|a| **a == Aboard::Tank).count(), 2, "{:?}", aboard(&inf, 0));
    assert!(lines.contains(&"Il mezzo è pieno!".to_string()), "{lines:?}");
    assert_eq!(inf.squads[0].task, Task::Free);
    for m in inf.squads[0].soldiers.iter().filter(|m| m.inside()) {
        assert_eq!(m.pos, tank.pos, "inside, where the tank is");
    }
}

#[test]
fn with_room_for_all_they_are_aboard_and_without_a_bay_the_radio_says_to_fit_one() {
    let cfg = shipped_config();
    let men = [Vec2::new(100.0, 90.0), Vec2::new(101.0, 90.0)];
    let (mut inf, _, tank, mut tr) = setup(&cfg, &men, &[], Vec2::new(100.0, 100.0), 1e9);
    assert_eq!(transport::board(&mut inf, 0, 0).map(|l| l.1).as_deref(), Some("Il mezzo non ha posti: montali all'officina (Vano truppe)."));
    tr.bay = 4;
    transport::board(&mut inf, 0, tr.bay);
    let lines = ride_for(&cfg, &mut inf, &tr, &tank, 15.0);
    assert!(lines.contains(&"A bordo!".to_string()), "{lines:?}");
    assert_eq!(inf.squads[0].task, Task::Inside);
    assert_eq!(transport::bay_free(&inf, tr.bay), 2);
    assert_eq!(transport::board(&mut inf, 0, tr.bay).map(|l| l.1).as_deref(), Some("Siamo già a bordo."));
}

#[test]
fn the_men_in_the_bay_are_not_seen_do_not_fire_and_get_out_behind_the_tank() {
    // Arrange: two men in the bay of a tank 10 m from a raider (who never fires).
    let cfg = shipped_config();
    let tank_at = Vec2::new(140.0, 100.0);
    let (mut inf, mut b, tank, tr) = setup(&cfg, &[tank_at, tank_at], &[], tank_at, 1e9);
    for m in &mut inf.squads[0].soldiers {
        m.aboard = Aboard::Tank;
    }
    let r = rules(&cfg);
    // Act: a few seconds of the fight with the tank dead (its own eyes and coax out of it).
    b.tank_hp = 0.0;
    for _ in 0..120 {
        b.step(&r, &mut inf, &tank, None, DT);
    }
    // Assert: no round of ours, the raider unseen by them.
    assert!(inf.squads[1].soldiers.iter().all(|m| m.hp == 1e6), "nobody fires from the bay");
    assert!(!seen_by_player(&r, &inf, &tank, false, &[], BAND[0], 1.0, false), "nobody looks out of the bay");
    // Act: out.
    let lines = transport::unload_tank(&mut inf, 0, at(&cfg, &tank), &cfg.infantry, &cfg.pathing);
    // Assert: on their feet behind the tank's tail, facing away from it.
    assert_eq!(lines[0].1, "Fuori! Scesi in 2.");
    for m in &inf.squads[0].soldiers {
        assert!(m.afoot());
        let back = (m.pos - tank.pos).dot(Vec2::new(tank.heading.sin(), tank.heading.cos()));
        assert!(back < -cfg.tank.half_length_m, "behind the tail: {back}");
        assert!((m.heading - std::f32::consts::PI).abs() < 1e-4);
    }
    let _ = tr;
    assert!(seen_by_player(&r, &inf, &tank, false, &[], BAND[0], 1.0, false), "out, they see him");
}

#[test]
fn the_men_in_the_bay_do_not_fire_even_at_a_raider_the_men_outside_see() {
    // Arrange: two men in the bay 10 m from the band (the tank's own guns far off); beside them a man of squad 2 who
    // sees the raider but whose rifle is never ready.
    let cfg = shipped_config();
    let bay_at = Vec2::new(140.0, 100.0);
    let (mut inf, mut b, tank, _) = setup(&cfg, &[bay_at, bay_at], &[bay_at + Vec2::new(3.0, 0.0)], Vec2::new(20.0, 20.0), 1e9);
    for m in &mut inf.squads[0].soldiers {
        m.aboard = Aboard::Tank;
    }
    inf.squads[2].soldiers[0].cool = 1e9;
    let r = rules(&cfg);
    // Act
    for _ in 0..120 {
        b.step(&r, &mut inf, &tank, None, DT);
    }
    // Assert
    assert!(seen_by_player(&r, &inf, &tank, false, &[], BAND[0], 1.0, false), "the man outside sees him");
    assert!(inf.squads[1].soldiers.iter().all(|m| m.hp == 1e6), "nobody fires from the bay: the raiders are untouched");
}

#[test]
fn a_squad_climbs_on_its_jeep_up_to_its_seats_and_rides_where_it_drives() {
    // Arrange: six men beside their jeep (four seats).
    let cfg = shipped_config();
    let men: Vec<Vec2> = (0..6).map(|i| Vec2::new(60.0 + i as f32, 60.0)).collect();
    let (mut inf, _, tank, mut tr) = setup(&cfg, &men, &[], Vec2::new(20.0, 20.0), 1e9);
    let id = tr.place(0, 0, Vec2::new(63.0, 70.0), 0.0, 1.0);
    inf.squads[0].transport = Some(id);
    inf.squads[0].order = Some((OrderKind::Cover, Vec2::new(10.0, 10.0)));
    // Act
    let said = transport::order_ride(&mut inf, &tr, 0, id, Some(at(&cfg, &tank)), &cfg.infantry, &cfg.pathing);
    assert_eq!(transport::goal_of(&inf, &tr, 0, &[], &cfg.infantry.ride), None, "the old order is over: the jeep waits for a new one");
    let lines = ride_for(&cfg, &mut inf, &tr, &tank, 15.0);
    // Assert: four on, two left on the ground; each on his own seat.
    assert_eq!(said.last().map(|l| l.1.as_str()), Some("A bordo!"));
    assert!(lines.contains(&"A bordo. Posti finiti: 2 a terra.".to_string()), "{lines:?}");
    let mut seats: Vec<usize> = inf.squads[0].soldiers.iter().filter_map(|m| if let Aboard::Seat { seat, .. } = m.aboard { Some(seat) } else { None }).collect();
    seats.sort();
    assert_eq!(seats, vec![0, 1, 2, 3]);
    assert_eq!(tr.free(&inf, id), 0);
    // Act: the jeep drives 20 m on and turns.
    tr.list[0].d.pos += Vec2::new(0.0, 20.0);
    tr.list[0].d.heading = 0.5;
    (tr.list[0].d.moving, tr.list[0].d.vs) = (true, 5.0);
    transport::seat_all(&mut inf, &tr, None, &cfg.infantry, &cfg.pathing);
    // Assert: on their seats, low, in the open, rolling.
    for m in inf.squads[0].soldiers.iter().filter(|m| m.riding().is_some()) {
        let Aboard::Seat { seat, .. } = m.aboard else { unreachable!() };
        let want = tr.seat_at(&tr.list[0], seat);
        assert!(m.pos.distance(want.xz()) < 1e-4 && (m.y - want.y).abs() < 1e-4, "seat {seat}");
        assert!(m.crouch && m.cover == 0 && m.rolling);
    }
}

#[test]
fn getting_off_sets_each_rider_down_on_his_seats_side_and_empties_the_squads_own_jeep() {
    // Arrange: squad 0's jeep carries two of its men and one of squad 2.
    let cfg = shipped_config();
    let (mut inf, _, tank, mut tr) = setup(&cfg, &[Vec2::splat(60.0), Vec2::splat(61.0)], &[Vec2::splat(62.0)], Vec2::new(20.0, 20.0), 1e9);
    let id = tr.place(0, 0, Vec2::new(80.0, 80.0), 0.0, 1.0);
    inf.squads[0].transport = Some(id);
    inf.squads[0].soldiers[0].aboard = Aboard::Seat { veh: id, seat: 1 }; // left rear
    inf.squads[0].soldiers[1].aboard = Aboard::Seat { veh: id, seat: 2 }; // right rear
    inf.squads[2].soldiers[0].aboard = Aboard::Seat { veh: id, seat: 3 };
    transport::seat_all(&mut inf, &tr, None, &cfg.infantry, &cfg.pathing);
    // Act
    let lines = transport::get_off(&mut inf, &tr, 0, Some(at(&cfg, &tank)), &cfg.infantry, &cfg.pathing);
    // Assert: all down, the left seat's man on the left (-x with heading 0), the right's on the right.
    assert_eq!(lines.iter().filter(|l| l.1 == "Giù dal mezzo!").count(), 2, "{lines:?}");
    assert!(inf.squads.iter().flat_map(|q| q.soldiers.iter()).all(|m| m.afoot()));
    assert!(inf.squads[0].soldiers[0].pos.x < 80.0 - 1.75, "{}", inf.squads[0].soldiers[0].pos);
    assert!(inf.squads[0].soldiers[1].pos.x > 80.0 + 1.75, "{}", inf.squads[0].soldiers[1].pos);
    assert_eq!(transport::riders(&inf, id), 0);
}

#[test]
fn a_man_getting_off_beside_a_step_is_set_down_on_the_ground_by_the_vehicle_not_up_on_the_step() {
    // Arrange: a 4 m step starting a cell to the east of the jeep, where the spiral looks first.
    let cfg = shipped_config();
    let (mut inf, _, _, mut tr) = setup(&cfg, &[Vec2::splat(60.0)], &[], Vec2::new(20.0, 20.0), 1e9);
    let n = inf.nav.n[0];
    for z in 0..n {
        for x in 82..n {
            inf.nav.top[x + n * z] = 5.0;
        }
    }
    let id = tr.place(0, 0, Vec2::new(80.5, 80.5), 0.0, 1.0);
    inf.squads[0].soldiers[0].aboard = Aboard::Seat { veh: id, seat: 0 };
    // Act
    transport::put_down(&mut inf, 0, 0, Vec2::new(80.5, 80.5), 0, 0.0, &cfg.infantry, &cfg.pathing);
    // Assert: on his feet at the jeep's ground height, beside it.
    let m = &inf.squads[0].soldiers[0];
    assert!(m.afoot());
    assert!((m.y - 1.0).abs() <= cfg.infantry.spawn_max_dh_m, "set down at y {} ({})", m.y, m.pos);
    assert!(m.pos.x < 82.0 && m.pos.distance(Vec2::new(80.5, 80.5)) < 5.0, "{}", m.pos);
}

#[test]
fn an_order_takes_riders_off_another_squads_vehicle_but_its_own_carries_them() {
    let cfg = shipped_config();
    let (mut inf, _, tank, mut tr) = setup(&cfg, &[Vec2::splat(60.0)], &[Vec2::splat(62.0)], Vec2::new(20.0, 20.0), 1e9);
    let id = tr.place(0, 0, Vec2::new(80.0, 80.0), 0.0, 1.0);
    inf.squads[0].transport = Some(id);
    inf.squads[0].soldiers[0].aboard = Aboard::Seat { veh: id, seat: 0 };
    inf.squads[2].soldiers[0].aboard = Aboard::Seat { veh: id, seat: 1 };
    let t = Some(at(&cfg, &tank));
    assert!(transport::before_order(&mut inf, &tr, 0, t, &cfg.infantry, &cfg.pathing).is_empty(), "on its own jeep it stays");
    assert_eq!(inf.squads[0].soldiers[0].riding(), Some(id));
    let lines = transport::before_order(&mut inf, &tr, 2, t, &cfg.infantry, &cfg.pathing);
    assert_eq!(lines[0].1, "Giù dal mezzo, ci andiamo a piedi.");
    assert!(inf.squads[2].soldiers[0].afoot());
}

#[test]
fn a_transport_takes_its_riders_to_their_point_and_parks_short_of_its_men_on_foot() {
    let cfg = shipped_config();
    let (mut inf, _, _, mut tr) = setup(&cfg, &[Vec2::splat(60.0)], &[], Vec2::new(20.0, 20.0), 1e9);
    let id = tr.place(0, 0, Vec2::new(60.0, 50.0), 0.0, 1.0);
    let point = Vec2::new(60.0, 100.0);
    inf.squads[0].order = Some((OrderKind::Cover, point));
    let rc = &cfg.infantry.ride;
    // on foot: it stops short, on its own side of the point
    let g = transport::goal_of(&inf, &tr, 0, &[], rc).expect("a goal");
    assert!((g.distance(point) - (1.75 + rc.park_m)).abs() < 1e-3 && g.y < point.y, "{g}");
    // with a rider: to the point itself
    inf.squads[0].soldiers[0].aboard = Aboard::Seat { veh: id, seat: 0 };
    assert_eq!(transport::goal_of(&inf, &tr, 0, &[], rc), Some(point));
    // following the tank: its post
    inf.squads[0].follows = true;
    assert_eq!(transport::goal_of(&inf, &tr, 0, &[(0, Vec2::new(5.0, 6.0))], rc), Some(Vec2::new(5.0, 6.0)));
    // in the tank: it stays
    inf.squads[0].follows = false;
    inf.squads[0].task = Task::Inside;
    assert_eq!(transport::goal_of(&inf, &tr, 0, &[], rc), None);
}

#[test]
fn a_rider_fires_from_his_seat() {
    // Arrange: one rider on a jeep 12 m from the band.
    let cfg = shipped_config();
    let (mut inf, mut b, tank, mut tr) = setup(&cfg, &[Vec2::new(138.0, 100.0)], &[], Vec2::new(20.0, 20.0), 1e9);
    let id = tr.place(0, 0, Vec2::new(138.0, 100.0), 0.0, 1.0);
    inf.squads[0].soldiers[0].aboard = Aboard::Seat { veh: id, seat: 0 };
    transport::seat_all(&mut inf, &tr, None, &cfg.infantry, &cfg.pathing);
    let r = rules(&cfg);
    let mut fired_from_seat = false;
    // Act: two seconds of the fight.
    for _ in 0..120 {
        let before = b.tracers.len();
        b.step(&r, &mut inf, &tank, None, DT);
        let seat = inf.squads[0].soldiers[0].pos;
        fired_from_seat |= b.tracers[before.min(b.tracers.len())..].iter().any(|t| t.side == Side::Player && t.from.xz().distance(seat) < 0.01);
    }
    // Assert
    assert!(fired_from_seat, "he fires his own weapon from the seat");
}

#[test]
fn the_raiders_fire_at_a_transport_they_see() {
    // Arrange: our man far off, an empty jeep 12 m from the band, whose men fire at once.
    let cfg = shipped_config();
    let (mut inf, mut b, tank, _) = setup(&cfg, &[Vec2::new(10.0, 190.0)], &[], Vec2::new(20.0, 20.0), 0.0);
    let id = transport::TRANSPORT_BASE + 1;
    let r = rules(&cfg);
    let mut at_hull = 0;
    // Act: the jeep marked for the raiders, five seconds of the fight.
    for _ in 0..300 {
        b.carriers = vec![HullMark { id, at: Vec3::new(138.0, 2.0, 100.0), moving: false }];
        b.step(&r, &mut inf, &tank, None, DT);
        at_hull += b.hull_hits.drain(..).filter(|h| h.id == id).count();
    }
    // Assert
    assert!(at_hull > 0, "the raiders' rounds strike the jeep");
}

#[test]
fn with_no_transport_the_tank_bay_s_rules_are_read_so_a_squad_can_board() {
    // Arrange: the game's systems as they run in play, no jeep or half-track ever set down (the director's playtest,
    // 2026-12-07: the squad gave up at once, "Non riusciamo a salire")
    let cfg = shipped_config();
    let mut app = App::new();
    app.insert_resource(cfg).insert_resource(content()).init_resource::<Transports>().add_systems(Update, transport::read_bay);
    // Act
    app.update();
    // Assert: board_radius and order_walk_max, as data/ gives them
    let tr = app.world().resource::<Transports>();
    assert!((tr.board_r - 3.0).abs() < 1e-6 && (tr.walk_max - 40.0).abs() < 1e-6, "board_r {}, walk_max {}", tr.board_r, tr.walk_max);
}
