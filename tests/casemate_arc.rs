//! The tank destroyer's gun in its casemate (director 2026-12-21: "come un vero cacciacarri", design/soldati.md §6):
//! it turns only `gun_arc_deg` either side of the hull's front, so a foe on its side is brought round by the hull; a
//! moving one does not fire off its arc; a foe past `gun_elev_deg` above it is not fired at. The fleet's own aim
//! (`horde::fire::aim_fire`) on flat ground, the shipped values.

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
        fire::{Volley, aim_fire},
    },
    systems::{
        combat::Battle,
        hittable::{Burst, Destroyed, Hittable, Hulls, SmallHit},
        infantry::{Infantry, Side, Soldier, Squad},
        pathing::NavGrid,
        tank::{Ground, Tank, ang_diff},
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

/// The fleet holding one `kind` at (100, 100) heading +z, our tank at `tank_at`, one man of ours far off.
fn world(cfg: &GameConfig, c: &Content, kind: &str, tank_at: Vec2) -> World {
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
        cool: 0.0,
        foe: None,
        unloaded: false,
        hd_t: -99.0,
        hd_go: false,
        crest_at: None,
        title: None,
        last_foe: None,
        alert_t: 0.0,
        notice: 0.0,
        notice_rate: 0.0,
        notice_t: f32::NEG_INFINITY,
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
    w.insert_resource(Infantry {
        squads: vec![
            Squad::new(Side::Player, vec![Soldier::new(0, Vec2::new(5.0, 5.0), 1.0, 0.0, cfg.infantry.hp)]),
            Squad::new(Side::Raider, Vec::new()),
        ],
        nav: NavGrid::flat(200, 1.0),
        selected: None,
        links: Default::default(),
    });
    w.insert_resource(Volley::default());
    let mut tank = Tank::spawn(&cfg.tank, &Flat, 200.0).expect("the tank on flat ground");
    tank.pos = tank_at;
    w.spawn(tank);
    w
}

/// One step of the fleet's aim; the vehicle after it and the rounds in the air.
fn step(w: &mut World) -> (Veh, usize) {
    w.resource_mut::<Time>().advance_by(std::time::Duration::from_secs_f32(DT));
    w.run_system_once(aim_fire).unwrap();
    (w.resource::<Fleet>().vehs[0].clone(), w.resource::<Volley>().rounds.len())
}

fn arc(c: &Content) -> f32 {
    VehDef::from_content(c, "td").and_then(|d| d.gun_arc).expect("the td's gun_arc_deg in data/base/units.toml")
}

#[test]
fn the_td_turns_its_hull_to_a_foe_on_its_side_and_its_gun_never_leaves_the_casemate() {
    let (cfg, c) = shipped();
    let arc = arc(&c);
    assert!(arc >= 10f32.to_radians(), "the director's minimum, +/-10 degrees: {}", arc.to_degrees());
    // our tank 30 m off its right side (bearing +90 degrees), inside the gun's 55 m
    let mut w = world(&cfg, &c, "td", Vec2::new(130.0, 100.0));
    let want = std::f32::consts::FRAC_PI_2;
    let mut first_shot = None;
    let mut widest = 0f32;
    for i in 0..(6.0 / DT) as usize {
        let (v, rounds) = step(&mut w);
        widest = widest.max(ang_diff(v.d.heading, v.turret_yaw).abs());
        if rounds > 0 && first_shot.is_none() {
            first_shot = Some((i, ang_diff(v.d.heading, want).abs(), ang_diff(v.turret_yaw, want).abs()));
        }
    }
    assert!(widest <= arc + 1e-3, "the gun turned {:.1} degrees off the hull's front, its arc is {:.1}", widest.to_degrees(), arc.to_degrees());
    let v = &w.resource::<Fleet>().vehs[0];
    assert!(ang_diff(v.d.heading, want).abs() < 2f32.to_radians(), "the hull faces the tank: heading {:.1} degrees", v.d.heading.to_degrees());
    let (i, hull_off, gun_off) = first_shot.expect("it fires once its hull has brought the gun round");
    assert!(i as f32 * DT > 1.0, "not before the hull turned: {:.2} s", i as f32 * DT);
    assert!(hull_off <= arc + 3f32.to_radians() && gun_off < 3f32.to_radians(), "its first round on the tank: hull {:.1}, gun {:.1} degrees off", hull_off.to_degrees(), gun_off.to_degrees());
}

#[test]
fn a_moving_td_does_not_fire_off_its_arc_and_its_gun_stays_in_the_casemate() {
    let (cfg, c) = shipped();
    let arc = arc(&c);
    let mut w = world(&cfg, &c, "td", Vec2::new(130.0, 100.0));
    w.resource_mut::<Fleet>().vehs[0].d.moving = true; // driving on: its hull keeps its way
    for _ in 0..(4.0 / DT) as usize {
        let (v, rounds) = step(&mut w);
        assert!(ang_diff(v.d.heading, v.turret_yaw).abs() <= arc + 1e-3, "the gun off the casemate");
        assert_eq!(rounds, 0, "no round at a foe 90 degrees off its front");
    }
}

#[test]
fn the_td_does_not_fire_at_a_foe_past_its_gun_s_rise_and_does_once_it_is_within() {
    let (cfg, c) = shipped();
    let up = VehDef::from_content(&c, "td").and_then(|d| d.gun_elev).expect("the td's gun_elev_deg");
    // our tank 15 m ahead, high above it (a ledge): more than its gun rises
    let mut w = world(&cfg, &c, "td", Vec2::new(100.0, 115.0));
    let high = 1.75 + 15.0 * (up + 0.2).tan();
    w.query::<&mut Tank>().single_mut(&mut w).unwrap().y = high;
    for _ in 0..(3.0 / DT) as usize {
        assert_eq!(step(&mut w).1, 0, "no round at a foe {:.0} m up, 15 m off", high);
    }
    w.query::<&mut Tank>().single_mut(&mut w).unwrap().y = 1.0;
    let fired = (0..(3.0 / DT) as usize).any(|_| step(&mut w).1 > 0);
    assert!(fired, "on level ground ahead it fires");
}

#[test]
fn a_turreted_vehicle_keeps_its_all_round_turret() {
    let (_, c) = shipped();
    let lt = VehDef::from_content(&c, "ltank").expect("ltank in data/");
    assert!(lt.gun_arc.is_none() && lt.gun_elev.is_none(), "the light tank's turret turns all round");
    let yaw = rustline::horde::fire::aim_within(0.0, 3.0, 0.0, None, 10.0);
    assert!((yaw - 3.0).abs() < 1e-6);
    let held = rustline::horde::fire::aim_within(0.0, 3.0, 0.0, Some(0.2), 10.0);
    assert!((held - 0.2).abs() < 1e-6, "a casemate's gun held at its arc: {held}");
}
