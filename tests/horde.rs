//! P15 (b), the Horde's vehicles hit: the player's men fire at a vehicle they see and their hits come back for its
//! plates; the coax picks a vehicle on its line; a shell bursting on a vehicle goes through its plates (a bike's 4 mm
//! side does not stop the tank's HE), a destroyed vehicle is a wreck and a kill, and the Chief's tank's end is on the
//! radio. P15 (b2): an obstacle of the map (an entity with a `Hittable`) is hit the same way and its end sent as
//! `Destroyed`. On flat ground with the men and the vehicles set by hand; the shipped values.

use std::path::PathBuf;

use bevy::{
    ecs::{message::Messages, system::RunSystemOnce},
    prelude::*,
};
use rustline::{
    config::GameConfig,
    content::data::{Content, load},
    horde::{
        Fleet, Veh, VehDef,
        drive::Drive,
        hit::take_hits,
    },
    systems::{
        combat::{Battle, HullMark, Rules},
        hittable::{Burst, Destroyed, Hittable, Hulls, PROP_BASE, SmallHit, props_take_hits, relay},
        infantry::{Infantry, Side, Soldier, Squad},
        pathing::NavGrid,
        tank::{Ground, Tank},
    },
};

const DT: f32 = 1.0 / 60.0;

fn shipped() -> (GameConfig, Content) {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    (GameConfig::load(&root.join("config/game.toml")).expect("config/game.toml loads"), load(&root.join("data")).expect("data/ loads").0)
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

/// One man of ours at (50, 50), no raiders, the tank at `tank_at`, a vehicle marked at `hull` (its middle 1 m up).
fn field(cfg: &GameConfig, tank_at: Vec2, hull: Vec2) -> (Infantry, Battle, Tank) {
    let inf = Infantry {
        squads: vec![
            Squad { side: Side::Player, soldiers: vec![Soldier::new(0, Vec2::new(50.0, 50.0), 1.0, 0.0, cfg.infantry.hp)], order: None },
            Squad { side: Side::Raider, soldiers: Vec::new(), order: None },
        ],
        nav: NavGrid::flat(200, 1.0),
        selected: None,
    };
    let mut b = Battle::new(&cfg.combat, 7);
    b.hulls = vec![HullMark { id: 4, at: Vec3::new(hull.x, 2.0, hull.y), moving: false }];
    let mut tank = Tank::spawn(&cfg.tank, &Flat, 200.0).expect("the tank on flat ground");
    tank.pos = tank_at;
    (inf, b, tank)
}

#[test]
fn our_rifleman_fires_at_the_vehicle_he_sees_and_his_hits_come_back_for_its_plates() {
    let (cfg, _) = shipped();
    let (mut inf, mut b, tank) = field(&cfg, Vec2::new(190.0, 10.0), Vec2::new(50.0, 62.0));
    let r = rules(&cfg);
    for _ in 0..(4.0 / DT) as usize {
        b.step(&r, &mut inf, &tank, None, DT);
    }
    assert!(!b.hull_hits.is_empty(), "4 s at 12 m: some of his rounds hit");
    assert!(b.hull_hits.iter().all(|h| h.id == 4 && h.damage > 0.0));
    assert!(b.hull_hits[0].from.xz().distance(Vec2::new(50.0, 50.0)) < 0.01, "from his eye");
}

#[test]
fn the_coax_picks_a_vehicle_on_its_line() {
    let (cfg, _) = shipped();
    // our man far off, the vehicle 20 m ahead of the tank
    let (mut inf, mut b, tank) = field(&cfg, Vec2::new(100.0, 100.0), Vec2::new(100.0, 120.0));
    inf.squads[0].soldiers[0].pos = Vec2::new(5.0, 195.0);
    let r = rules(&cfg);
    for _ in 0..(2.0 / DT) as usize {
        b.step(&r, &mut inf, &tank, Some(Vec3::new(100.0, 2.0, 130.0)), DT);
    }
    assert!(!b.hull_hits.is_empty(), "the coax's rounds on the vehicle");
    assert!(b.hull_hits.iter().all(|h| h.id == 4 && h.from.xz().distance(tank.pos) < 0.01));
}

/// A world with the fleet holding one vehicle of `kind` at (100, 100), heading +z, on ground 0.
fn world_with(cfg: &GameConfig, c: &Content, kind: &str) -> World {
    let def = VehDef::from_content(c, kind).expect("the kind in data/");
    let v = Veh {
        kind: 0,
        d: Drive { id: 4, pos: Vec2::new(100.0, 100.0), heading: 0.0, rad: def.rad, ..Default::default() },
        y: 0.0,
        vy: 0.0,
        pitch: 0.0,
        roll: 0.0,
        turret_yaw: 0.0,
        hit: Hittable::new(4, &def.id, def.tracked(), def.hp, def.rad, 2.8),
        tier: 1,
        band: None,
        wps: vec![Vec2::new(100.0, 100.0)],
        wp_i: 0,
        alert: None,
        dest: None,
        path_t: 0.0,
        think: 1.0,
    };
    let mut w = World::new();
    let mut fleet = Fleet::default();
    (fleet.defs, fleet.vehs) = (vec![def], vec![v]);
    w.insert_resource(fleet);
    w.insert_resource(Hulls::default());
    w.insert_resource(Battle::new(&cfg.combat, 3));
    w.insert_resource(cfg.clone());
    w.insert_resource(c.clone());
    w.insert_resource(Time::<()>::default());
    w.init_resource::<Messages<Burst>>();
    w.init_resource::<Messages<SmallHit>>();
    w.init_resource::<Messages<Destroyed>>();
    w
}

/// A burst queued by the gun's flight, passed on and taken by the vehicles.
fn burst(w: &mut World, b: Burst) {
    w.resource_mut::<Hulls>().bursts.push(b);
    w.run_system_once(relay).unwrap();
    w.run_system_once(take_hits).unwrap();
}

fn destroyed(w: &World) -> Vec<Destroyed> {
    let m = w.resource::<Messages<Destroyed>>();
    m.get_cursor().read(m).cloned().collect()
}

#[test]
fn a_shell_on_a_bike_destroys_it_a_wreck_and_a_kill_and_the_chiefs_tank_is_on_the_radio() {
    let (cfg, c) = shipped();
    let mut w = world_with(&cfg, &c, "bike");
    // a HE round flying +x into the bike's side
    burst(&mut w, Burst { at: Vec3::new(99.0, 0.9, 100.0), on: Some(4), vel: Vec3::new(300.0, -5.0, 0.0), range: 60.0, pierce: false });
    let f = w.resource::<Fleet>();
    let h = &f.vehs[0].hit;
    assert!(!h.alive() && h.dead_t.is_some(), "{} hp left", h.hp);
    assert!(h.wreck(1.0, f.wreck_s) && !h.wreck(f.wreck_s + 1.0, f.wreck_s), "a wreck for wreck_s");
    assert_eq!(w.resource::<Battle>().kills, 1);
    assert_eq!(destroyed(&w).iter().map(|d| (d.id, d.kind.as_str())).collect::<Vec<_>>(), vec![(4, "bike")]);
    assert!(w.resource::<Hulls>().marks.is_empty(), "no longer a target");

    // the Chief's tank: its front shrugs a HE round off
    let mut w = world_with(&cfg, &c, "boss");
    let hp0 = w.resource::<Fleet>().vehs[0].hit.hp;
    burst(&mut w, Burst { at: Vec3::new(100.0, 1.0, 104.0), on: Some(4), vel: Vec3::new(0.0, -2.0, -300.0), range: 60.0, pierce: false });
    let left = w.resource::<Fleet>().vehs[0].hit.hp;
    assert!(left > hp0 * 0.9, "a HE round on 100 mm sloped: a scratch ({hp0} -> {left})");
    w.run_system_once(relay).unwrap();
    assert_eq!(w.resource::<Battle>().hulls.len(), 1, "marked for the men's fire");
    // and when it dies the radio says so
    w.resource_mut::<Fleet>().vehs[0].hit.hp = 0.0;
    w.run_system_once(take_hits).unwrap();
    assert!(w.resource::<Battle>().radio.iter().any(|r| r.text == "Il Carro del Capo è in fiamme!"));
}

#[test]
fn an_obstacle_of_the_map_is_hit_the_same_way_and_its_end_is_sent() {
    let (cfg, c) = shipped();
    let mut w = world_with(&cfg, &c, "bike");
    // a barrel (no armour entry: the light class) 30 m off the bike, and a car wreck behind it
    let barrel = w.spawn((Hittable::new(PROP_BASE, "barrel", false, 30.0, 0.5, 1.0), Transform::from_xyz(130.0, 0.0, 100.0))).id();
    let car = w.spawn((Hittable::new(PROP_BASE + 1, "car_wreck", false, 400.0, 2.0, 1.5), Transform::from_xyz(160.0, 0.0, 100.0))).id();
    w.run_system_once(props_take_hits).unwrap();
    let ids: Vec<u32> = w.resource::<Hulls>().marks.iter().map(|m| m.id).collect();
    assert!(ids.contains(&PROP_BASE) && ids.contains(&(PROP_BASE + 1)), "both marked for the gun: {ids:?}");
    // a HE round on the barrel
    w.resource_mut::<Hulls>().bursts.push(Burst { at: Vec3::new(129.6, 0.5, 100.0), on: Some(PROP_BASE), vel: Vec3::new(300.0, 0.0, 0.0), range: 50.0, pierce: false });
    w.run_system_once(relay).unwrap();
    w.run_system_once(props_take_hits).unwrap();
    assert!(!w.get::<Hittable>(barrel).unwrap().alive(), "the barrel is gone");
    assert!(w.get::<Hittable>(car).unwrap().alive() && w.get::<Hittable>(car).unwrap().hp == 400.0, "the car 30 m off: out of the splash");
    assert_eq!(destroyed(&w).iter().map(|d| d.id).collect::<Vec<_>>(), vec![PROP_BASE]);
    assert!(!w.resource::<Hulls>().marks.iter().any(|m| m.id == PROP_BASE), "no longer marked");
    // the men's rounds on the car come back to it, not to the vehicles
    w.resource_mut::<Battle>().hull_hits.push(rustline::systems::combat::HullHit { id: PROP_BASE + 1, from: Vec3::new(150.0, 1.5, 100.0), to: Vec3::new(160.0, 1.0, 100.0), damage: 20.0 });
    w.run_system_once(relay).unwrap();
    w.run_system_once(props_take_hits).unwrap();
    w.run_system_once(take_hits).unwrap();
    assert!(w.get::<Hittable>(car).unwrap().hp < 400.0, "a rifle round scratches the wreck");
    assert_eq!(w.resource::<Fleet>().vehs[0].hit.hp, w.resource::<Fleet>().vehs[0].hit.max_hp, "the bike untouched");
}
