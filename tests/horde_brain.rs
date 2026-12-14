//! P15 (d), the Horde's vehicles' brain (js/content/base/enemies.js enemyThink, js/tactics.js circleTarget,
//! js/systems/hulldown.js @35266ce): a buggy circles its foe at `circle_radius`, an armoured truck stops at
//! `truck_unload` and lets a band of six down already fighting, the self-propelled gun backs off a foe under half its
//! standoff, a scrap tank at its standoff drives to the spot behind a crest, where a shell from beyond meets its
//! turret and a turretless truck takes `hd_taken` of it; our tank standing behind the crest takes `hd_taken` of a
//! direct hit from that side, and the radio says so once. On a small voxel map, flat dirt with a rock bank 1.5 m high
//! across z = 60..62; the shipped values. P15 (e): a warlord is set down in his scrap tank with `warlord_hp` times
//! its hit points and his name, and two bikes beside him.

use std::path::PathBuf;

use bevy::{ecs::system::RunSystemOnce, prelude::*};
use rustline::{
    config::GameConfig,
    content::data::{Content, load},
    horde::{
        Fleet, Veh, VehDef, drive::Drive, drive_rules,
        fire::{Round, Volley, WKind, burst_inert, fly_rounds},
        spawn_asked, tank_crest, think, tier_hp, unload_trucks,
    },
    campaign::{catalog::Catalog, sector::warlord},
    systems::{
        ai::BandState,
        armour::{ArmRules, Body, Plates},
        combat::Battle,
        hittable::{Burst, HitCtx, HitIn, Hittable, hit_body},
        hulldown::{Crest, HdRules, TankCrest, crest_toward},
        infantry::{Infantry, Side, Soldier, Squad},
        mission::{Mission, Outcome},
        pathing::NavGrid,
        tank::Tank,
    },
    world::{
        VoxelMap,
        brickmap::VoxelWorld,
        damage::DamageProps,
        materials::{GroundIds, MaterialTable},
    },
};

const DT: f32 = 1.0 / 60.0;
const GROUND: f32 = 4.0;

fn shipped() -> (GameConfig, Content) {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    (GameConfig::load(&root.join("config/game.toml")).expect("config/game.toml loads"), load(&root.join("data")).expect("data/ loads").0)
}

/// 96 m square of flat dirt 4 m deep, a bank of rock 1.5 m higher across z = 60..62.
fn map(cfg: &GameConfig) -> VoxelMap {
    let materials = MaterialTable::new(&cfg.material).unwrap();
    let ids = GroundIds::resolve(&materials).unwrap();
    let vm = cfg.world.voxel_m;
    let n = (96.0 / vm) as i32;
    let mut world = VoxelWorld::new([n as usize, 64, n as usize], 40_000).unwrap();
    for z in 0..n {
        for x in 0..n {
            let bank = (60.0..62.0).contains(&(z as f32 * vm));
            let top = if bank { ((GROUND + 1.5) / vm) as i32 } else { (GROUND / vm) as i32 };
            for y in 0..top {
                world.set(x, y, z, if bank { ids.rock } else { ids.dirt }, 0).unwrap();
            }
        }
    }
    world.commit(0);
    world.flush_skip();
    world.take_changed();
    let props = DamageProps::new(&materials);
    VoxelMap { world, voxel_m: vm, materials, ids, props, zones: Vec::new(), missing: Vec::new(), seed: 0, gen_ms: 0.0 }
}

/// A world with one vehicle of `kind` (id 4) at `at`, on its own (it sees the tank itself, its crew's counter on it
/// already full: design/percezione-informazione.md §3, F8), and the tank standing at `tank_at`; one man of ours far off.
fn world(cfg: &GameConfig, c: &Content, kind: &str, at: Vec2, tank_at: Vec2) -> World {
    let m = map(cfg);
    let nav = NavGrid::from_map(&m, &cfg.pathing);
    let def = VehDef::from_content(c, kind).expect("the kind in data/");
    let v = Veh {
        kind: 0,
        d: Drive { id: 4, pos: at, heading: 0.0, rad: def.rad, ..Default::default() },
        y: GROUND,
        vy: GROUND,
        pitch: 0.0,
        roll: 0.0,
        turret_yaw: 0.0,
        hit: Hittable::new(4, &def.id, def.tracked(), def.hp, def.rad, 2.8),
        tier: 2,
        band: None,
        wps: vec![at],
        wp_i: 0,
        alert: None,
        dest: None,
        path_t: -9.0,
        think: 0.0,
        cool: 9.0,
        foe: None,
        unloaded: false,
        hd_t: -99.0,
        hd_go: false,
        crest_at: None,
        title: None,
        last_foe: None,
        alert_t: 0.0,
        notice: 100.0,
        notice_rate: 0.0,
        notice_t: 0.0,
    };
    let mut fleet = Fleet::default();
    (fleet.defs, fleet.vehs, fleet.rules) = (vec![def], vec![v], Some(drive_rules(c)));
    let mut tank = Tank::spawn(&cfg.tank, &m, m.side_m()).expect("the tank on the map");
    (tank.pos, tank.y, tank.speed, tank.heading) = (tank_at, GROUND, 0.0, 0.0);
    let inf = Infantry { squads: vec![Squad::new(Side::Player, vec![Soldier::new(0, Vec2::new(5.0, 5.0), GROUND, 0.0, cfg.infantry.hp)])], nav, selected: None, links: Default::default() };
    let mut w = World::new();
    w.insert_resource(fleet);
    w.insert_resource(inf);
    w.insert_resource(m);
    w.insert_resource(Battle::new(&cfg.combat, 3));
    w.insert_resource(Mission { exit: Vec2::ZERO, exit_r: 1.0, patrol: Vec2::ZERO, outcome: Outcome::Playing, t: 0.0, vehicles: Vec::new() });
    w.insert_resource(cfg.clone());
    w.insert_resource(c.clone());
    w.insert_resource(Time::<()>::default());
    w.insert_resource(Volley::default());
    w.init_resource::<TankCrest>();
    w.spawn(tank);
    w
}

fn thought(w: &mut World) -> Veh {
    w.resource_mut::<Time>().advance_by(std::time::Duration::from_secs_f32(DT));
    w.run_system_once(think).unwrap();
    w.resource::<Fleet>().vehs[0].clone()
}

#[test]
fn a_vehicle_on_its_own_makes_the_tank_out_through_its_counter_not_at_once() {
    // Arrange: a buggy 24 m from the tank standing still, its crew's counter empty (design/percezione-informazione.md
    // §3, F8).
    let (cfg, c) = shipped();
    let (at, tank) = (Vec2::new(48.0, 8.0), Vec2::new(48.0, 32.0));
    let mut w = world(&cfg, &c, "buggy", at, tank);
    w.resource_mut::<Fleet>().vehs[0].notice = 0.0;
    // Act: its first thought.
    let v = thought(&mut w);
    // Assert: it has not made the tank out yet.
    assert!(v.dest.is_none() && v.alert.is_none(), "not at once: {:?} {:?}", v.dest, v.alert);
    assert!(v.notice_rate > 0.0, "but its crew looks at it");
    // Act: three seconds of thoughts.
    let mut v = v;
    for _ in 0..(3.0 / DT) as usize {
        v = thought(&mut w);
    }
    // Assert: seen through the counter, it goes for the tank.
    assert_eq!(v.notice, 100.0);
    assert_eq!(v.alert, Some(tank), "seen: {:?}", v.alert);
}

#[test]
fn a_buggy_circles_its_foe_at_the_circle_radius_off_to_its_side() {
    let (cfg, c) = shipped();
    let (at, tank) = (Vec2::new(48.0, 8.0), Vec2::new(48.0, 32.0));
    let mut w = world(&cfg, &c, "buggy", at, tank);
    let v = thought(&mut w);
    let to = v.dest.expect("it drives somewhere");
    let r = c.rule("tactics", "circle_radius").and_then(|x| x.as_integer()).unwrap() as f32;
    assert!((to.distance(tank) - r).abs() < 0.5, "on the circle round the tank: {to}, {:.1} m off", to.distance(tank));
    let off = (to - tank).angle_to(at - tank).abs();
    assert!((off - 0.8).abs() < 0.05, "0.8 rad round from where it came in: {off}");
    assert!(!v.d.path.is_empty(), "with a way there");
}

#[test]
fn an_armoured_truck_near_the_fight_stops_and_six_men_jump_down_already_fighting() {
    let (cfg, c) = shipped();
    let (at, tank) = (Vec2::new(48.0, 12.0), Vec2::new(48.0, 32.0));
    let mut w = world(&cfg, &c, "truck", at, tank);
    let v = thought(&mut w);
    assert!(v.unloaded && v.d.path.is_empty(), "it stops 20 m off, under truck_unload");
    w.run_system_once(unload_trucks).unwrap();
    let inf = w.resource::<Infantry>();
    let q = inf.squads.last().unwrap();
    assert_eq!((q.side, q.soldiers.len()), (Side::Raider, 6), "a band of six raiders");
    assert!(q.soldiers.iter().all(|m| m.pos.distance(at) < 9.0), "down by the truck");
    let b = w.resource::<Battle>();
    let band = b.bands.last().unwrap();
    assert_eq!(band.state, BandState::Engaged);
    assert_eq!(band.contact.map(|c| c.at), Some(tank), "they go for what the truck went for");
    assert!(b.radio.iter().any(|r| r.text.contains("camion blindato")), "the tank 20 m off hears it");
    // it does not let them down twice
    let v = thought(&mut w);
    assert!(v.unloaded && w.resource::<Fleet>().unload.is_empty());
}

#[test]
fn a_truck_far_off_drives_at_the_fight_and_the_gun_backs_off_a_foe_close_in() {
    let (cfg, c) = shipped();
    let mut w = world(&cfg, &c, "truck", Vec2::new(48.0, 20.0), Vec2::new(48.0, 50.0));
    let v = thought(&mut w);
    assert!(!v.unloaded && v.dest == Some(Vec2::new(48.0, 50.0)), "30 m off, past truck_unload, it drives at the foe: {:?}", v.dest);
    let mut w = world(&cfg, &c, "r_spg", Vec2::new(48.0, 30.0), Vec2::new(48.0, 20.0));
    let v = thought(&mut w);
    let to = v.dest.expect("it drives");
    assert!((to - Vec2::new(48.0, 50.0)).length() < 0.1, "20 m back, away from the foe 10 m off: {to}");
}

#[test]
fn a_scrap_tank_at_its_standoff_drives_behind_the_crest_where_a_shell_from_beyond_meets_its_turret() {
    let (cfg, c) = shipped();
    let tank = Vec2::new(48.0, 76.0);
    let mut w = world(&cfg, &c, "r_tank", Vec2::new(48.0, 50.0), tank);
    let v = thought(&mut w);
    let to = v.dest.expect("it drives to a spot");
    let hd = HdRules::from_content(&c);
    assert!(v.hd_go, "to a hull-down spot");
    assert!(to.y > 54.0 && to.y < 58.0 && (to.x - 48.0).abs() < 8.0, "under the bank, on its side: {to}");
    assert!(crest_toward(&w.resource::<Infantry>().nav, to, GROUND, tank - to, &hd));
    // standing there it reads its crest
    {
        let mut f = w.resource_mut::<Fleet>();
        let v = &mut f.vehs[0];
        (v.d.pos, v.d.moving, v.d.path) = (to, false, Vec::new());
    }
    let v = thought(&mut w);
    assert!(v.hit.crest.covers(tank - to), "hull-down toward the tank: {:016b}", v.hit.crest.0);
    assert!(!v.hit.crest.covers(Vec2::new(-1.0, 0.0)), "not from the side");
    // a shell from beyond the crest on its hull's front meets the turret; with no crest, the hull
    let ar = ArmRules::from_content(&c);
    let pl = Plates::of(&c, "r_tank", true);
    let cx = HitCtx { r: &ar, gun: &cfg.gun, combat: &cfg.combat };
    let body = Body { at: Vec3::new(to.x, GROUND, to.y), heading: 0.0, turret_yaw: 0.0, rad: v.d.rad, plates: &pl };
    let b0 = Burst { at: Vec3::new(to.x, GROUND + 1.0, to.y + 2.0), on: Some(4), vel: Vec3::new(0.0, 0.0, -60.0), range: 20.0, pierce: true, dmg: None, blast: None, horde: false, shot: None, shock: None, own: None };
    let mut covered = v.hit.clone();
    let o = hit_body(&cx, &mut covered, &body, &HitIn::Burst(b0), 1.0, &mut || 0.5).unwrap();
    assert!(o.turret, "the turret takes it");
    let mut open = v.hit.clone();
    open.crest = Crest(0);
    let o = hit_body(&cx, &mut open, &body, &HitIn::Burst(b0), 1.0, &mut || 0.5).unwrap();
    assert!(!o.turret, "standing in the open the hull takes it");
    // a truck has no turret: it takes hd_taken of the hit
    let pl = Plates::of(&c, "truck", false);
    let body = Body { plates: &pl, ..body };
    let he = HitIn::Burst(Burst { pierce: false, ..b0 });
    let mut covered = Hittable::new(4, "truck", false, 900.0, 2.2, 2.8);
    covered.crest = v.hit.crest;
    let mut open = Hittable::new(4, "truck", false, 900.0, 2.2, 2.8);
    let a = hit_body(&cx, &mut covered, &body, &he, 1.0, &mut || 0.5).unwrap().amt;
    let b = hit_body(&cx, &mut open, &body, &he, 1.0, &mut || 0.5).unwrap().amt;
    assert!(b > 0.0 && (a / b - hd.taken).abs() < 1e-3, "hd_taken of it: {a} of {b}");
}

/// Our tank standing at `at` hit by a shell from the bank's far side: what it lost, and the radio.
fn our_tank_hit(cfg: &GameConfig, c: &Content, at: Vec2, crest: bool) -> (f32, Vec<String>) {
    let mut w = world(cfg, c, "buggy", Vec2::new(10.0, 10.0), at);
    if crest {
        w.run_system_once(tank_crest).unwrap();
    }
    let hp0 = w.resource::<Battle>().tank_hp;
    w.resource_mut::<Volley>().rounds.push(Round { id: 1, pos: Vec3::new(at.x, GROUND + 1.3, at.y + 1.5), vel: Vec3::new(0.0, 0.0, -60.0), g: 0.0, kind: WKind::Shell, damage: 60.0, blast: 1.0, origin: Vec3::new(at.x, GROUND + 2.0, at.y + 20.0), life: 2.0 });
    for _ in 0..3 {
        w.resource_mut::<Time>().advance_by(std::time::Duration::from_secs_f32(DT));
        w.run_system_once(fly_rounds).unwrap();
    }
    let b = w.resource::<Battle>();
    (hp0 - b.tank_hp, b.radio.iter().map(|r| r.text.clone()).collect())
}

#[test]
fn our_tank_standing_behind_the_crest_takes_hd_taken_of_a_hit_from_beyond_and_the_radio_tells_once() {
    let (cfg, c) = shipped();
    let at = Vec2::new(48.0, 56.5);
    let mut w = world(&cfg, &c, "buggy", Vec2::new(10.0, 10.0), at);
    w.run_system_once(tank_crest).unwrap();
    assert!(w.resource::<TankCrest>().crest.covers(Vec2::new(0.0, 1.0)), "the bank 3.5 m ahead");
    w.query::<&mut Tank>().single_mut(&mut w).unwrap().speed = 3.0;
    w.run_system_once(tank_crest).unwrap();
    assert_eq!(w.resource::<TankCrest>().crest, Crest(0), "moving it has none");
    let (open, said0) = our_tank_hit(&cfg, &c, at, false);
    let (covered, said) = our_tank_hit(&cfg, &c, at, true);
    let hd = HdRules::from_content(&c);
    assert!(open > 0.0 && (covered / open - hd.taken).abs() < 1e-3, "hd_taken of it: {covered} of {open}");
    assert!(!said0.iter().any(|t| t.contains("Scafo coperto")));
    assert_eq!(said.iter().filter(|t| t.contains("Scafo coperto")).count(), 1, "{said:?}");
}

#[test]
fn a_warlord_rides_his_scrap_tank_with_warlord_hp_times_its_life_and_two_bikes_beside_him() {
    let (cfg, c) = shipped();
    let mut w = world(&cfg, &c, "buggy", Vec2::new(10.0, 10.0), Vec2::new(80.0, 80.0));
    let cat = Catalog::from_content(&c);
    { let mut f = w.resource_mut::<Fleet>(); f.vehs.clear(); f.defs.clear(); }
    let at = Vec2::new(40.0, 30.0);
    warlord(&mut w.resource_mut::<Fleet>(), &cat, at, 2, 0, vec![at, at + Vec2::new(14.0, 0.0)], "Il Rasoio");
    assert!(!w.resource::<Fleet>().fallen("Il Rasoio"));
    w.run_system_once(spawn_asked).unwrap();
    let f = w.resource::<Fleet>();
    let kinds: Vec<&str> = f.vehs.iter().map(|v| f.defs[v.kind].id.as_str()).collect();
    assert_eq!(kinds, ["r_tank", "bike", "bike"]);
    let boss = &f.vehs[0];
    assert_eq!(boss.title.as_deref(), Some("Il Rasoio"));
    let def = &f.defs[boss.kind];
    let want = tier_hp(def.hp, 2, cat.r("horde.tier_scale") as f32) * cat.r("campaign.warlord_hp") as f32;
    assert!((boss.hit.max_hp - want).abs() < 0.01 && cat.r("campaign.warlord_hp") > 1.0, "{} of {want}", boss.hit.max_hp);
    assert!(f.vehs.iter().all(|v| v.band == Some(0) && v.d.pos.distance(at) < 8.0), "his escort's band, by him");
    assert!(!f.fallen("Il Rasoio"));
}

#[test]
fn a_hull_near_the_point_its_band_knows_whose_gunner_sees_nobody_drives_on_to_it() {
    // the Chief 14 m from our tank, its gunner holding nobody yet: it does not stop at 16 m and wait (P15, the Chief
    // stuck among the trees), it drives on to the tank's spot, to a place of its own by its id round it (js
    // unitstep.js:526, id 4: 2.8 m along x)
    let (cfg, c) = shipped();
    let (at, tank) = (Vec2::new(48.0, 20.0), Vec2::new(48.0, 34.0));
    let mut w = world(&cfg, &c, "boss", at, tank);
    let v = thought(&mut w);
    assert!(v.foe.is_none());
    assert_eq!(v.dest, Some(tank + Vec2::new(2.8, 0.0)), "on to the point: {:?}", v.dest);
    assert!(!v.d.path.is_empty());
    // with the foe held at that distance it holds instead (its gun's range)
    let mut w = world(&cfg, &c, "boss", at, tank);
    w.resource_mut::<Fleet>().vehs[0].foe = Some(rustline::horde::fire::Foe::Tank);
    let v = thought(&mut w);
    assert!(v.dest.is_none_or(|d| d != tank), "it holds: {:?}", v.dest);
}

#[test]
fn a_fuel_depot_stands_still_and_destroyed_goes_up_in_four_blasts_once() {
    // the sabotage's target (js enemies.js enemyOnKill `depot`): it does not drive, and when it falls four blasts of
    // depot_burst_damage go off 2.5 m round it, and the radio says so, once
    let (cfg, c) = shipped();
    let at = Vec2::new(48.0, 20.0);
    let mut w = world(&cfg, &c, "depot", at, Vec2::new(48.0, 40.0));
    for _ in 0..30 {
        thought(&mut w);
    }
    assert!(w.resource::<Fleet>().vehs[0].d.pos.distance(at) < 0.01, "it never moves");
    w.run_system_once(burst_inert).unwrap();
    assert!(w.resource::<Volley>().rounds.is_empty(), "standing, nothing");
    w.resource_mut::<Fleet>().vehs[0].hit.hp = 0.0;
    w.run_system_once(burst_inert).unwrap();
    w.run_system_once(burst_inert).unwrap();
    let v = w.resource::<Volley>();
    assert_eq!(v.rounds.len(), 4, "four blasts, once");
    let dmg = c.rule("horde", "depot_burst_damage").and_then(|x| x.as_integer()).unwrap() as f32;
    assert!(v.rounds.iter().all(|r| r.damage == dmg && (r.pos.xz().distance(at) - 2.5).abs() < 0.01));
    assert!(w.resource::<Battle>().radio.iter().any(|r| r.text.contains("deposito di carburante")));
}
