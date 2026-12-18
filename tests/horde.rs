//! P15 (b), the Horde's vehicles hit: the player's men fire at a vehicle they see and their hits come back for its
//! plates; the coax picks a vehicle on its line; a shell bursting on a vehicle goes through its plates (a bike's 4 mm
//! side does not stop the tank's HE), a destroyed vehicle is a wreck and a kill, and the Chief's tank's end is on the
//! radio. P15 (b2): an obstacle of the map (an entity with a `Hittable`) is hit the same way and its end sent as
//! `Destroyed`. P15 (c): an armed vehicle turns its turret to the nearest foe it sees and fires: a buggy's machine gun
//! hurts our man through the fight's rounds, a scrap tank's gun puts a round in the air at our tank, a burst of the
//! Horde's hurts our men round it and counts a loss. On flat ground with the men and the vehicles set by hand; the shipped values.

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
        fire::{Foe, Volley, WKind, aim_fire},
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
            Squad::new(Side::Player, vec![Soldier::new(0, Vec2::new(50.0, 50.0), 1.0, 0.0, cfg.infantry.hp)]),
            Squad::new(Side::Raider, Vec::new()),
        ],
        nav: NavGrid::flat(200, 1.0),
        selected: None,
        links: Default::default(),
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
    // a HE round flying +x into the bike's side, heavy enough to wreck it (the 75 mm of the sheet, 180, takes two:
    // production/piano-armi.md D; this is the wreck, the kill and the radio, not the gun's numbers)
    burst(&mut w, Burst { at: Vec3::new(99.0, 0.9, 100.0), on: Some(4), vel: Vec3::new(300.0, -5.0, 0.0), range: 60.0, pierce: false, dmg: Some(400.0), blast: None, horde: false, shot: None, shock: None, own: None });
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
    burst(&mut w, Burst { at: Vec3::new(100.0, 1.0, 104.0), on: Some(4), vel: Vec3::new(0.0, -2.0, -300.0), range: 60.0, pierce: false, dmg: None, blast: None, horde: false, shot: None, shock: None, own: None });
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
    w.resource_mut::<Hulls>().bursts.push(Burst { at: Vec3::new(129.6, 0.5, 100.0), on: Some(PROP_BASE), vel: Vec3::new(300.0, 0.0, 0.0), range: 50.0, pierce: false, dmg: None, blast: None, horde: false, shot: None, shock: None, own: None });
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

/// One of our men at `man` and the tank at `tank_at` on a flat 200 m field, with the fleet of [`world_with`].
fn field_world(cfg: &GameConfig, c: &Content, kind: &str, man: Vec2, tank_at: Vec2) -> World {
    let mut w = world_with(cfg, c, kind);
    let (inf, _, tank) = field(cfg, tank_at, Vec2::new(-50.0, -50.0));
    let mut inf = inf;
    inf.squads[0].soldiers[0].pos = man;
    w.insert_resource(inf);
    w.insert_resource(Volley::default());
    w.spawn(tank);
    w
}

#[test]
fn a_buggy_turns_its_gun_on_our_man_and_its_rounds_hurt_him_as_the_raiders_do() {
    let (cfg, c) = shipped();
    let mut w = field_world(&cfg, &c, "buggy", Vec2::new(100.0, 115.0), Vec2::new(190.0, 10.0));
    w.resource_mut::<Fleet>().vehs[0].turret_yaw = 2.5; // looking away: it must turn first
    let r = rules(&cfg);
    let hp0 = w.resource::<Infantry>().squads[0].soldiers[0].hp;
    let (mut shots, mut on_him) = (0, false);
    for _ in 0..(6.0 / DT) as usize {
        w.resource_mut::<Time>().advance_by(std::time::Duration::from_secs_f32(DT));
        w.run_system_once(aim_fire).unwrap();
        shots += w.resource::<Battle>().foreign.len();
        let v = &w.resource::<Fleet>().vehs[0];
        on_him |= v.foe == Some(Foe::Man(0, 0)) && rustline::systems::tank::ang_diff(v.turret_yaw, 0.0).abs() < 0.2;
        w.resource_scope(|w, mut b: Mut<Battle>| {
            let tank = w.query::<&Tank>().single(w).unwrap().clone();
            w.resource_scope(|_, mut inf: Mut<Infantry>| b.step(&r, &mut inf, &tank, None, DT));
        });
    }
    assert!(on_him, "its turret on the man 15 m off, not on the tank 100 m off");
    assert!(shots >= 10, "a round every ~0.2 s while he lives: {shots}");
    let man = &w.resource::<Infantry>().squads[0].soldiers[0];
    assert!(man.hp < hp0, "some rounds hit him ({hp0} -> {})", man.hp);
    assert!(man.sup > 0.0 || !man.alive(), "and they pin him");
}

#[test]
fn a_scrap_tank_fires_a_round_at_our_tank_and_a_burst_of_the_horde_hurts_our_men() {
    let (cfg, c) = shipped();
    let mut w = field_world(&cfg, &c, "r_tank", Vec2::new(5.0, 195.0), Vec2::new(100.0, 130.0));
    w.resource_mut::<Time>().advance_by(std::time::Duration::from_secs_f32(DT));
    w.run_system_once(aim_fire).unwrap();
    let v = &w.resource::<Volley>();
    assert_eq!(v.rounds.len(), 1, "its gun fires");
    let r = v.rounds[0];
    assert_eq!(r.kind, WKind::Shell);
    assert!(r.vel.z > 50.0 && r.vel.x.abs() < 5.0, "toward the tank, at 60 m/s: {}", r.vel);
    assert!(w.resource::<Fleet>().vehs[0].cool > 4.0, "then it reloads");
    // a burst of the Horde's next to two of our men
    let mut inf = w.remove_resource::<Infantry>().unwrap();
    inf.squads[0].soldiers.push(Soldier::new(0, Vec2::new(51.0, 50.0), 1.0, 0.0, cfg.infantry.hp));
    inf.squads[0].soldiers[0].pos = Vec2::new(50.0, 50.0);
    let mut b = w.remove_resource::<Battle>().unwrap();
    b.blast_side(&cfg.ai, &mut inf, Side::Player, Vec3::new(50.0, 1.5, 50.0), 2.7, 500.0, Vec2::new(80.0, 50.0));
    assert!(inf.squads[0].soldiers.iter().all(|m| !m.alive()), "both killed");
    assert_eq!((b.losses, b.kills), (2, 0), "two of ours lost, no kill");
}

/// An obstacle of kind `id` lying across (x, 100), 4 m by 2 m, `height` high.
fn obstacle(c: &Content, id: &str, kind: rustline::world::plot::PropKind, x: f32, height: f32) -> rustline::systems::obstacles::Obstacle {
    let def = rustline::systems::obstacles::ObstacleDef::of(c, id).expect("the obstacle in data/");
    rustline::systems::obstacles::Obstacle { kind, def, at: Vec3::new(x, 1.0, 100.0), size: Vec2::new(2.0, 4.0), height, yaw: 0.0, fm: 0, stamp: None }
}

#[test]
fn a_raider_vehicle_stops_at_a_car_wreck_and_crushes_a_hay_bale() {
    use rustline::{
        horde::{drive::{Hull, drive_along}, drive_rules, hit::crush_props},
        systems::obstacles::{Blockers, Over},
        world::plot::PropKind,
    };
    let (cfg, c) = shipped();
    // a buggy driving east along z = 100 into a wreck at x = 112, 1.5 m high: no taller than the hull's step
    // (tank_step_max), a wall all the same (Blockers::wall_m a metre over it)
    let wreck = obstacle(&c, "wreck", PropKind::Wreck, 112.0, 1.5);
    assert!(wreck.def.blocks && !wreck.def.crush, "a wreck blocks");
    let bl = Blockers { list: vec![wreck], wall_m: cfg.tank.step_max_m + 1.0, trees: Default::default() };
    let r = drive_rules(&c);
    let mut d = Drive { id: 4, pos: Vec2::new(100.0, 100.0), heading: std::f32::consts::FRAC_PI_2, rad: 1.6, path: vec![Vec2::new(125.0, 100.0)], moving: true, ..Default::default() };
    let hull = Hull { top: 8.0, turn: 1.5, tracked: false };
    for _ in 0..(6.0 / DT) as usize {
        drive_along(&Over(&Flat, Some(&bl)), &r, &mut d, hull, &[], DT);
        assert!(!bl.list[0].covers(d.pos), "never on the wreck: {}", d.pos);
    }
    assert!(d.pos.x < 112.0, "it stopped short of the wreck or went round it, not through: {}", d.pos);
    // a bike sitting on a hay bale crushes it
    let mut w = world_with(&cfg, &c, "bike");
    let hay = obstacle(&c, "hay", PropKind::Hay, 100.0, 1.5);
    assert!(hay.def.crush, "a vehicle crushes a bale");
    let e = w.spawn((Hittable::new(PROP_BASE + 7, "hay", false, 30.0, 1.5, 1.5), hay)).id();
    w.run_system_once(crush_props).unwrap();
    assert!(!w.get::<Hittable>(e).unwrap().alive(), "crushed");
    assert_eq!(destroyed(&w).iter().map(|d| d.id).collect::<Vec<_>>(), vec![PROP_BASE + 7]);
}
