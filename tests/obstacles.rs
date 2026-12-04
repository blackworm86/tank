//! The map's obstacles out of the voxels (the director, 2026-12-04): a car wreck from the data stands on the soldiers'
//! grid and stops the tank; a HE round destroys it, its stamp comes off and it stays as a burnt wreck; the tank drives
//! over a hay bale and crushes it, and a barrel shot to pieces goes. On flat ground set by hand; the shipped values.

use std::path::PathBuf;

use bevy::{
    ecs::{message::Messages, system::RunSystemOnce},
    prelude::*,
};
use rustline::{
    config::GameConfig,
    content::data::{Content, load},
    systems::{
        combat::{Battle, HullHit},
        hittable::{Burst, Destroyed, Hittable, Hulls, PROP_BASE, SmallHit, props_take_hits, relay},
        infantry::Infantry,
        obstacles::{Blockers, Dies, Obstacle, Over, crush_obstacles, obstacle_for, obstacles_destroyed, stamp_obstacles, track_blockers},
        pathing::NavGrid,
        tank::{Ground, Tank},
    },
    world::plot::{Prop, PropKind},
};

fn shipped() -> (GameConfig, Content) {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    (GameConfig::load(&root.join("config/game.toml")).expect("config/game.toml loads"), load(&root.join("data")).expect("data/ loads").0)
}

struct Flat;
impl Ground for Flat {
    fn sample(&self, x: f32, z: f32) -> Option<(f32, f32)> {
        ((0.0..60.0).contains(&x) && (0.0..60.0).contains(&z)).then_some((1.0, 0.0))
    }
}

fn world(cfg: &GameConfig, c: &Content) -> World {
    let mut w = World::new();
    w.insert_resource(Hulls::default());
    w.insert_resource(Battle::new(&cfg.combat, 3));
    w.insert_resource(Blockers::default());
    w.insert_resource(Infantry { squads: Vec::new(), nav: NavGrid::flat(60, 1.0), selected: None });
    w.insert_resource(cfg.clone());
    w.insert_resource(c.clone());
    w.insert_resource(Time::<()>::default());
    w.init_resource::<Messages<Burst>>();
    w.init_resource::<Messages<SmallHit>>();
    w.init_resource::<Messages<Destroyed>>();
    w
}

/// The `index`-th prop of a map, an obstacle, spawned as the presentation does.
fn spawn(w: &mut World, c: &Content, p: &Prop, index: usize) -> Entity {
    let (h, o) = obstacle_for(c, p, index, p.yaw as f32).expect("an obstacle with its data");
    let at = o.at;
    w.spawn((h, o, Transform::from_translation(at).with_rotation(Quat::from_rotation_y(p.yaw as f32)))).id()
}

fn frame(w: &mut World) {
    w.run_system_once(relay).unwrap();
    w.run_system_once(crush_obstacles).unwrap();
    w.run_system_once(props_take_hits).unwrap();
    w.run_system_once(obstacles_destroyed).unwrap();
    w.run_system_once(stamp_obstacles).unwrap();
    w.run_system_once(track_blockers).unwrap();
}

#[test]
fn a_wreck_stops_the_tank_and_the_men_until_a_shell_burns_it_out() {
    let (cfg, c) = shipped();
    let mut w = world(&cfg, &c);
    let mut p = Prop::new(PropKind::Wreck, 30.0, 1.0, 30.0);
    p.size = [4.0, 1.5, 2.0]; // no taller than the step a hull climbs
    let car = spawn(&mut w, &c, &p, 0);
    frame(&mut w);
    // on the men's grid: raised and hard
    let flat = NavGrid::flat(60, 1.0);
    let nav = &w.resource::<Infantry>().nav;
    assert_ne!(nav.top, flat.top, "the wreck raised its cells");
    assert!(w.get::<Obstacle>(car).unwrap().stamp.as_ref().is_some_and(|s| nav.stamp_holds(s)));
    // a second frame stamps nothing twice
    frame(&mut w);
    let raised: f32 = w.resource::<Infantry>().nav.top.iter().zip(&flat.top).map(|(a, b)| a - b).sum();
    assert!((raised - 8.0 * 1.5).abs() < 1e-3, "8 cells raised 1.5 m once: {raised}");
    // the tank's ground: a wall where the wreck stands, a metre over the step a hull climbs
    let b = w.resource::<Blockers>();
    let wall = 1.0 + cfg.tank.step_max_m + 1.0;
    assert_eq!(Over(&Flat, Some(b)).sample(30.0, 30.0), Some((wall, 0.0)));
    // the tank cannot drive onto it from beside it
    let t = Tank::new(&cfg.tank, &Flat, Vec2::new(30.0, 24.0), 0.0);
    let mut moved = t.clone();
    for _ in 0..240 {
        moved.drive(&cfg.tank, &Over(&Flat, Some(b)), rustline::systems::tank::DriveInput { fwd: 1.0, turn: 0.0, fast: true }, 1.0 / 60.0);
    }
    assert!(moved.pos.y < 30.0 - 1.0, "stopped short of the wreck: {}", moved.pos);
    assert_eq!(Over(&Flat, Some(b)).sample(34.0, 30.0), Some((1.0, 0.0)));
    // HE rounds on it, as the gun's flight queues them
    for _ in 0..8 {
        w.resource_mut::<Hulls>().bursts.push(Burst { at: Vec3::new(28.0, 1.8, 30.0), on: Some(PROP_BASE), vel: Vec3::new(300.0, 0.0, 0.0), range: 50.0, pierce: false, dmg: None, blast: None, horde: false, own: None });
        frame(&mut w);
    }
    let h = w.get::<Hittable>(car).expect("a wreck stays");
    assert!(!h.alive(), "{} hp left", h.hp);
    assert_eq!(w.resource::<Infantry>().nav, flat, "its stamp is off the grid");
    assert!(w.resource::<Blockers>().list.is_empty(), "a burnt wreck no longer stops the tank");
    assert_eq!(w.get::<Obstacle>(car).unwrap().def.dies, Dies::Wreck);
}

#[test]
fn the_tank_crushes_a_hay_bale_it_drives_over_and_a_barrel_shot_to_pieces_goes() {
    let (cfg, c) = shipped();
    let mut w = world(&cfg, &c);
    let mut hay = Prop::new(PropKind::Hay, 20.0, 1.0, 20.0);
    hay.size = [1.0, 1.0, 1.0];
    let bale = spawn(&mut w, &c, &hay, 0);
    let barrel = spawn(&mut w, &c, &Prop::new(PropKind::Barrel, 40.0, 1.0, 40.0), 1);
    frame(&mut w);
    assert!(w.resource::<Blockers>().list.is_empty(), "a bale is crushed, a barrel blocks nothing: no wall for the tank");
    let tank = w.spawn(Tank::new(&cfg.tank, &Flat, Vec2::new(10.0, 20.0), 0.0)).id();
    frame(&mut w);
    assert!(w.get::<Hittable>(bale).unwrap().alive(), "10 m off: standing");
    w.get_mut::<Tank>(tank).unwrap().pos = Vec2::new(20.5, 20.0);
    frame(&mut w);
    frame(&mut w);
    assert!(w.get_entity(bale).is_err(), "crushed flat: nothing left");
    // rifle rounds on the barrel, again and again
    for _ in 0..60 {
        w.resource_mut::<Battle>().hull_hits.push(HullHit { id: PROP_BASE + 1, from: Vec3::new(30.0, 1.5, 40.0), to: Vec3::new(40.0, 0.5, 40.0), damage: 20.0 });
        frame(&mut w);
    }
    assert!(w.get_entity(barrel).is_err(), "a barrel destroyed goes: {:?}", w.get::<Hittable>(barrel).map(|h| h.hp));
}
