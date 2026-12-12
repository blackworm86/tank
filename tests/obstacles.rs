//! The map's obstacles out of the voxels (the director, 2026-12-04): a car wreck from the data stands on the soldiers'
//! grid and stops the tank; a HE round destroys it, its stamp comes off and it stays as a burnt wreck; the tank drives
//! over a hay bale and crushes it, and a barrel shot to pieces goes; an incendiary beside a wreck sets it alight. On
//! flat ground set by hand (the fire on a real map); the shipped values.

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
        fire::Fires,
        obstacles::{Blockers, Dies, DrumBlasts, Obstacle, Over, blow_drums, crush_obstacles, obstacle_for, obstacles_catch_fire, obstacles_destroyed, stamp_obstacles, track_blockers},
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
    w.insert_resource(Infantry { squads: Vec::new(), nav: NavGrid::flat(60, 1.0), selected: None, links: Default::default() });
    w.insert_resource(cfg.clone());
    w.insert_resource(c.clone());
    w.insert_resource(Time::<()>::default());
    w.init_resource::<Messages<Burst>>();
    w.init_resource::<Messages<SmallHit>>();
    w.init_resource::<Messages<Destroyed>>();
    w.init_resource::<DrumBlasts>();
    w.init_resource::<Messages<rustline::systems::Blast>>();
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
        w.resource_mut::<Hulls>().bursts.push(Burst { at: Vec3::new(28.0, 1.8, 30.0), on: Some(PROP_BASE), vel: Vec3::new(300.0, 0.0, 0.0), range: 50.0, pierce: false, dmg: None, blast: None, horde: false, shot: None, shock: None, own: None });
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

#[test]
fn an_incendiary_beside_a_wreck_sets_it_alight_on_its_four_sides_and_a_barrel_does_not_catch() {
    // Arrange: a real map (its materials say what burns), a wreck and a barrel side by side, a wreck far off
    let (cfg, c) = shipped();
    let map = rustline::world::generate_map(&cfg, 1955).expect("the map generates");
    let mut w = world(&cfg, &c);
    let y = |x: f32, z: f32| map.height_at(x, z);
    let mut car = Prop::new(PropKind::Wreck, 96.0, y(96.0, 96.0) as f64, 96.0);
    car.size = [4.0, 1.5, 2.0];
    let near = spawn(&mut w, &c, &car, 0);
    let barrel = spawn(&mut w, &c, &Prop::new(PropKind::Barrel, 99.0, y(99.0, 96.0) as f64, 96.0), 1);
    let mut other = Prop::new(PropKind::Wreck, 40.0, y(40.0, 40.0) as f64, 40.0);
    other.size = [4.0, 1.5, 2.0];
    let far = spawn(&mut w, &c, &other, 2);
    w.insert_resource(Fires::new(3));
    w.resource_mut::<Fires>().ground(&map, &cfg.fire, 97.0, 96.5, 0);
    w.insert_resource(map);
    // Act
    w.run_system_once(obstacles_catch_fire).unwrap();
    let after_one = w.resource::<Fires>().list.len();
    w.run_system_once(obstacles_catch_fire).unwrap();
    // Assert: the incendiary's patch and one on each side of the wreck, once; the wreck burns, the barrel and the far
    // wreck do not
    assert_eq!(after_one, 1 + 4, "the patch lit and four round the wreck");
    assert_eq!(w.resource::<Fires>().list.len(), after_one, "caught once");
    assert!(w.get::<Hittable>(near).unwrap().comps.burn_t > 0.0, "the wreck burns");
    assert_eq!(w.get::<Hittable>(barrel).unwrap().comps.burn_t, 0.0, "an oil drum's steel does not catch");
    assert_eq!(w.get::<Hittable>(far).unwrap().comps.burn_t, 0.0, "56 m off: untouched");
}

#[test]
fn a_fuel_drum_shot_to_pieces_bursts_and_its_fireball_strikes_round_it_where_an_oil_drum_only_goes() {
    // Arrange: a real map (the burst digs and lights the ground), a fuel drum and an oil drum far apart
    let (cfg, c) = shipped();
    let map = rustline::world::generate_map(&cfg, 1955).expect("the map generates");
    let mut w = world(&cfg, &c);
    let y = |x: f32, z: f32| map.height_at(x, z) as f64;
    let drum = spawn(&mut w, &c, &Prop::new(PropKind::FuelDrum, 96.0, y(96.0, 96.0), 96.0), 0);
    let oil = spawn(&mut w, &c, &Prop::new(PropKind::Barrel, 40.0, y(40.0, 40.0), 40.0), 1);
    w.insert_resource(Fires::new(3));
    w.insert_resource(map);
    let shoot = |w: &mut World, id: u32, at: Vec3| {
        for _ in 0..60 {
            w.resource_mut::<Battle>().hull_hits.push(HullHit { id, from: at + Vec3::new(-10.0, 1.0, 0.0), to: at, damage: 20.0 });
            frame(w);
        }
    };
    // Act: the oil drum first
    shoot(&mut w, PROP_BASE + 1, Vec3::new(40.0, 1.0, 40.0));
    w.run_system_once(blow_drums).unwrap();
    // Assert: it goes, quietly
    assert!(w.get_entity(oil).is_err(), "the oil drum destroyed goes");
    assert!(w.resource::<Messages<rustline::systems::Blast>>().is_empty(), "an oil drum does not burst");
    // Act: then the fuel drum
    shoot(&mut w, PROP_BASE, Vec3::new(96.0, 1.0, 96.0));
    let bursts_before = w.resource::<Hulls>().bursts.len();
    let fires_before = w.resource::<Fires>().list.len();
    w.run_system_once(blow_drums).unwrap();
    // Assert: a fireball's blast where it stood, a burst on the bodies round it, the spilt fuel alight
    assert!(w.get_entity(drum).is_err(), "the fuel drum destroyed goes");
    assert!(!w.resource::<Messages<rustline::systems::Blast>>().is_empty(), "the fuel drum bursts");
    let hulls = w.resource::<Hulls>();
    assert!(hulls.bursts.len() > bursts_before && hulls.bursts.iter().any(|b| b.at.xz().distance(Vec2::new(96.0, 96.0)) < 1.0 && b.blast.is_some_and(|r| r > 2.0)), "its blast strikes round it");
    assert!(w.resource::<Fires>().list.len() > fires_before, "the spilt fuel burns");
    assert!(w.resource::<DrumBlasts>().0.is_empty(), "each drum bursts once");
}
