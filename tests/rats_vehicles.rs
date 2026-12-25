//! The Rats' hulls on the field (design/ratti-nuove-unita.md §4, src/horde/rats.rs; the coordinator, 2026-12-24):
//! the Horde's vehicles in all but the side, against us when the Rats are hostile, beside us when they are allies.
//! The hovertank rides over deep water where the Horde's hulls stop, goes round its foe to a flank by the water, and
//! backs at each shot by its hull's own recoil table. The modular tank keeps its distance and its robot arm swaps its
//! three weapons by its foe, by the player's arm's rules. Rare: one at a time, in the late stages or the Rats' sectors.
//! The shipped values; a small voxel map with a deep river across it.

use std::path::PathBuf;

use bevy::{ecs::system::RunSystemOnce, prelude::*};
use rustline::{
    config::GameConfig,
    content::data::{Content, load},
    horde::{
        Fleet, Veh, VehDef, drive::Drive, drive_all, drive_rules,
        fire::{Foe, Volley, WKind, Weapon, aim_fire},
        rats::{FoeKind, Rack, RatsRules, flank_spot, mark_allies, pick, rack_slot},
        think,
    },
    systems::{
        combat::Battle,
        hittable::Hittable,
        hulldown::TankCrest,
        infantry::{Infantry, Side, Soldier, Squad},
        mission::{Mission, Outcome},
        pathing::NavGrid,
        arsenal::SwapRules,
        recoil::RecoilTable,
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
/// The river across the map, z from .. to, metres; its bed and its water's top.
const RIVER: (f32, f32) = (40.0, 56.0);
const BED: f32 = 1.0;
const WATER_TOP: f32 = 3.8;

fn shipped() -> (GameConfig, Content) {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    (GameConfig::load(&root.join("config/game.toml")).expect("config/game.toml loads"), load(&root.join("data")).expect("data/ loads").0)
}

/// 96 m square of flat dirt 4 m deep; with `river`, a river 2.8 m deep across the whole width at z = 40..56.
fn map(cfg: &GameConfig, river: bool) -> VoxelMap {
    let materials = MaterialTable::new(&cfg.material).unwrap();
    let ids = GroundIds::resolve(&materials).unwrap();
    let vm = cfg.world.voxel_m;
    let n = (96.0 / vm) as i32;
    let mut world = VoxelWorld::new([n as usize, 64, n as usize], 60_000).unwrap();
    world.set_kinds(materials.kinds(ids.water));
    for z in 0..n {
        for x in 0..n {
            let wet = river && (RIVER.0..RIVER.1).contains(&(z as f32 * vm));
            let (ground, water) = if wet { ((BED / vm) as i32, (WATER_TOP / vm) as i32) } else { ((GROUND / vm) as i32, 0) };
            for y in 0..ground.max(water) {
                world.set(x, y, z, if y < ground { ids.dirt } else { ids.water }, 0).unwrap();
            }
        }
    }
    world.commit(0);
    world.flush_skip();
    world.take_changed();
    let props = DamageProps::new(&materials);
    VoxelMap { world, voxel_m: vm, materials, ids, props, zones: Vec::new(), missing: Vec::new(), seed: 0, gen_ms: 0.0 }
}

fn veh(def: &VehDef, at: Vec2, heading: f32) -> Veh {
    Veh {
        kind: 0,
        d: Drive { id: 4, pos: at, heading, rad: def.rad, ..Default::default() },
        y: GROUND,
        vy: GROUND,
        pitch: 0.0,
        roll: 0.0,
        turret_yaw: heading,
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
    }
}

/// A world with one vehicle of `kind` (id 4) at `at` facing `heading`, on its own, its crew's counter on the tank
/// already full and the tank's place known; the tank standing at `tank_at`; one man of ours far off and, with `raider`, a raider there.
#[allow(clippy::too_many_arguments)]
fn world(cfg: &GameConfig, c: &Content, kind: &str, at: Vec2, heading: f32, tank_at: Vec2, river: bool, raider: Option<Vec2>) -> World {
    let m = map(cfg, river);
    let nav = NavGrid::from_map(&m, &cfg.pathing);
    let def = VehDef::from_content(c, kind).expect("the kind in data/");
    let mut v = veh(&def, at, heading);
    // it knows where our tank is (its sighting fresh)
    v.alert = Some(tank_at);
    let mut fleet = Fleet::default();
    (fleet.defs, fleet.vehs, fleet.rules) = (vec![def], vec![v], Some(drive_rules(c)));
    let mut tank = Tank::spawn(&cfg.tank, &m, m.side_m()).expect("the tank on the map");
    (tank.pos, tank.y, tank.speed, tank.heading) = (tank_at, GROUND, 0.0, 0.0);
    let man = |p: Vec2| Soldier::new(0, p, GROUND, 0.0, cfg.infantry.hp);
    let mut squads = vec![Squad::new(Side::Player, vec![man(Vec2::new(5.0, 5.0))])];
    if let Some(p) = raider {
        squads.push(Squad::new(Side::Raider, vec![man(p)]));
    }
    let inf = Infantry { squads, nav, selected: None, links: Default::default() };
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

/// `s` seconds of thought and drive.
fn drive_for(w: &mut World, s: f32) {
    for _ in 0..(s / DT) as usize {
        w.resource_mut::<Time>().advance_by(std::time::Duration::from_secs_f32(DT));
        w.resource_mut::<Battle>().t += DT;
        w.run_system_once(think).unwrap();
        w.run_system_once(drive_all).unwrap();
    }
}

fn the_veh(w: &World) -> Veh {
    w.resource::<Fleet>().vehs[0].clone()
}

#[test]
fn the_rats_hovertank_is_the_players_hovering_hull_with_its_gun_and_its_recoil() {
    // Arrange
    let (_, c) = shipped();

    // Act
    let def = VehDef::from_content(&c, "ratti_hovertank").expect("unit.ratti_hovertank");
    let gun = Weapon::of(&c, &def.weapon).expect("its gun");
    let table = RecoilTable::from_content(&c, def.hull.as_deref().unwrap_or("")).expect("its hull's recoil table");

    // Assert
    assert_eq!(def.team, "ratti");
    assert!(def.hover && def.has("flank_water"), "{def:?}");
    assert_eq!((def.hull.as_deref(), def.gun.as_deref()), (Some("hovertank"), Some("c75")));
    assert_eq!(gun.kind, WKind::Shell);
    assert!(table.per.get("c75").is_some_and(|m| *m > 0.0), "the c75's row: {:?}", table.per.get("c75"));
}

#[test]
fn they_are_rare_none_early_outside_their_sectors_some_later_more_in_their_own() {
    // Arrange
    let (_, c) = shipped();
    let r = RatsRules::from_content(&c);
    let mut x = 12345u32;
    let mut roll = || {
        x = x.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (x >> 8) as f32 / (1u32 << 24) as f32
    };
    let n = 4000;

    // Act
    let mut count = |stage: u32, rats: bool| (0..n).filter(|_| pick(&r, stage, rats, &mut roll).is_some()).count() as f32 / n as f32;
    let early = count(0, false);
    let late = count(r.stage_min, false);
    let theirs = count(0, true);

    // Assert
    assert!(r.kinds.contains(&"ratti_hovertank".to_string()), "{:?}", r.kinds);
    assert_eq!(early, 0.0, "none early outside their sectors");
    assert!((late - r.chance).abs() < 0.03 && late > 0.0 && late < 0.25, "rare later: {late}");
    assert!((theirs - r.chance_rats).abs() < 0.03 && theirs > late, "more in their own sectors: {theirs}");
}

#[test]
fn the_hovertank_crosses_a_deep_river_to_its_foe_where_the_hordes_scrap_tank_stops() {
    // Arrange: the river spans the whole map; the tank beyond it
    let (cfg, c) = shipped();
    let (at, tank) = (Vec2::new(48.0, 22.0), Vec2::new(48.0, 82.0));
    let mut hover = world(&cfg, &c, "ratti_hovertank", at, 0.0, tank, true, None);
    let mut scrap = world(&cfg, &c, "r_tank", at, 0.0, tank, true, None);

    // Act
    drive_for(&mut hover, 25.0);
    drive_for(&mut scrap, 25.0);

    // Assert
    let (h, s) = (the_veh(&hover), the_veh(&scrap));
    assert!(h.d.pos.y > RIVER.1, "the hovertank is over the river: {}", h.d.pos);
    assert!(s.d.pos.y < RIVER.0, "the scrap tank stays on its bank: {}", s.d.pos);
}

#[test]
fn the_hovertank_rides_on_the_water_not_on_the_riverbed() {
    // Arrange: standing in the middle of the river
    let (cfg, c) = shipped();
    let mut w = world(&cfg, &c, "ratti_hovertank", Vec2::new(48.0, 48.0), 0.0, Vec2::new(10.0, 90.0), true, None);

    // Act
    drive_for(&mut w, 0.5);

    // Assert
    let y = the_veh(&w).y;
    assert!((y - WATER_TOP).abs() < 0.6, "on the water's top {WATER_TOP}, not the bed {BED}: {y}");
}

#[test]
fn its_flank_spot_is_off_the_line_to_its_foe_and_by_the_water_when_there_is_some() {
    // Arrange: flat ground, the foe 60 m ahead; water on one side of it, then on the other
    let (_, c) = shipped();
    let r = RatsRules::from_content(&c);
    let def = VehDef::from_content(&c, "ratti_hovertank").unwrap();
    let (from, foe) = (Vec2::new(50.0, 20.0), Vec2::new(50.0, 80.0));
    let wet_side = |east: bool| {
        let mut nav = NavGrid::flat(100, 1.0);
        for z in 0..100 {
            for x in 0..100 {
                if (x > 55 && east) || (x < 45 && !east) {
                    nav.water[x + 100 * z] = 1.5;
                }
            }
        }
        nav
    };

    // Act
    let east = flank_spot(&wet_side(true), from, foe, def.standoff, r.flank, r.flank_water_m, |_| true).expect("a spot");
    let west = flank_spot(&wet_side(false), from, foe, def.standoff, r.flank, r.flank_water_m, |_| true).expect("a spot");

    // Assert: at its standoff from the foe, well off the line from the foe to it, on the wet side
    for p in [east, west] {
        assert!((p.distance(foe) - def.standoff).abs() < 0.5, "at its standoff: {p}");
        let off = (p - foe).angle_to(from - foe).abs().to_degrees();
        assert!(off > 45.0, "a flank, {off:.0} degrees off the line");
    }
    assert!(east.x > 55.0 && west.x < 45.0, "by the water: {east} {west}");
}

#[test]
fn it_backs_at_each_shot_as_far_as_its_hulls_recoil_table_says() {
    // Arrange: the tank 30 m ahead in its gun's reach, its turret on it, its gun ready
    let (cfg, c) = shipped();
    let (at, tank) = (Vec2::new(48.0, 30.0), Vec2::new(48.0, 60.0));
    let mut w = world(&cfg, &c, "ratti_hovertank", at, 0.0, tank, false, None);
    w.resource_mut::<Fleet>().vehs[0].cool = 0.0;
    let row = RecoilTable::from_content(&c, "hovertank").unwrap().per["c75"];

    // Act: one step of fire, then half a second of its drive (no thought: it holds where it is)
    w.resource_mut::<Time>().advance_by(std::time::Duration::from_secs_f32(DT));
    w.run_system_once(aim_fire).unwrap();
    let fired = w.resource::<Volley>().rounds.len();
    for _ in 0..30 {
        w.resource_mut::<Time>().advance_by(std::time::Duration::from_secs_f32(DT));
        w.run_system_once(drive_all).unwrap();
    }

    // Assert
    let v = the_veh(&w);
    assert_eq!(fired, 1, "it fired");
    let back = at.y - v.d.pos.y;
    assert!((back - row).abs() < 0.15, "back {back:.2} m against its shot, its row {row} m");
}

#[test]
fn as_our_ally_it_fires_at_the_raiders_not_at_us_and_the_raiders_may_fire_at_it() {
    // Arrange: the Rats our allies; our tank 20 m behind it, a raider 25 m ahead
    let (cfg, c) = shipped();
    let at = Vec2::new(48.0, 40.0);
    let mut w = world(&cfg, &c, "ratti_hovertank", at, 0.0, Vec2::new(48.0, 20.0), false, Some(Vec2::new(48.0, 65.0)));
    w.resource_mut::<Fleet>().rats_ally = true;

    // Act
    w.resource_mut::<Time>().advance_by(std::time::Duration::from_secs_f32(DT));
    w.run_system_once(mark_allies).unwrap();
    w.run_system_once(aim_fire).unwrap();

    // Assert
    let v = the_veh(&w);
    assert_eq!(v.foe, Some(Foe::Man(1, 0)), "the raider, not our tank");
    assert!(w.resource::<Battle>().carriers.iter().any(|h| h.id == v.d.id), "among the raiders' targets, as our transports");
}

#[test]
fn as_our_ally_it_neither_fires_at_nor_goes_for_a_raider_nobody_sees_in_his_camouflage() {
    // Arrange: as above, the raider in an optical camouflage no eye of ours sees (the Rats' covert operative)
    let (cfg, c) = shipped();
    let run = |veiled: bool| {
        let mut w = world(&cfg, &c, "ratti_hovertank", Vec2::new(48.0, 40.0), 0.0, Vec2::new(48.0, 20.0), false, Some(Vec2::new(48.0, 65.0)));
        w.resource_mut::<Fleet>().rats_ally = true;
        if veiled {
            w.resource_mut::<Battle>().veiled.insert((1, 0));
        }
        w.resource_mut::<Time>().advance_by(std::time::Duration::from_secs_f32(DT));
        w.run_system_once(aim_fire).unwrap();
        let foe = the_veh(&w).foe;
        drive_for(&mut w, 2.0);
        (foe, the_veh(&w).d.pos)
    };

    // Act
    let ((seen, went), (unseen, stayed)) = (run(false), run(true));

    // Assert
    assert_eq!((seen, unseen), (Some(Foe::Man(1, 0)), None));
    assert!(went.distance(Vec2::new(48.0, 40.0)) > 1.0, "it goes for the one it sees: {went}");
    assert!(stayed.distance(Vec2::new(48.0, 40.0)) < 0.5, "and keeps by our tank with nobody seen: {stayed}");
}

#[test]
fn as_a_foe_it_goes_for_our_tank_and_is_no_target_of_the_raiders() {
    // Arrange: the Rats hostile; our tank 25 m ahead
    let (cfg, c) = shipped();
    let mut w = world(&cfg, &c, "ratti_hovertank", Vec2::new(48.0, 40.0), 0.0, Vec2::new(48.0, 65.0), false, Some(Vec2::new(30.0, 40.0)));

    // Act
    w.resource_mut::<Time>().advance_by(std::time::Duration::from_secs_f32(DT));
    w.run_system_once(mark_allies).unwrap();
    w.run_system_once(aim_fire).unwrap();

    // Assert
    let v = the_veh(&w);
    assert_eq!(v.foe, Some(Foe::Tank));
    assert!(w.resource::<Battle>().carriers.is_empty(), "no target of the raiders");
}

#[test]
fn the_rats_modular_tank_carries_three_weapons_each_for_its_foe_and_the_players_robot_arm() {
    // Arrange
    let (_, c) = shipped();

    // Act
    let def = VehDef::from_content(&c, "ratti_carro_modulare").expect("unit.ratti_carro_modulare");
    let arm = SwapRules::from_content(&c, def.hull.as_deref().unwrap_or(""));

    // Assert
    assert_eq!(def.team, "ratti");
    assert_eq!(def.rack.len(), 3, "{:?}", def.rack);
    assert_eq!((def.rack_guns.len(), def.rack_for.len()), (3, 3));
    assert!(def.rack.iter().all(|w| Weapon::of(&c, w).is_some()), "every weapon of the rack in data/: {:?}", def.rack);
    assert!(def.standoff > 24.0, "it keeps past a rocket's reach: {}", def.standoff);
    assert!(arm.as_ref().is_some_and(|a| a.swap_s > 0.0 && a.cd > 0.0), "the robot arm's swap: {arm:?}");
    assert_eq!(rack_slot(&def.rack_for, FoeKind::Hull).map(|i| def.rack_guns[i].as_str()), Some("c75"));
    assert_eq!(rack_slot(&def.rack_for, FoeKind::Men).map(|i| def.rack_guns[i].as_str()), Some("ac25"));
    assert_eq!(rack_slot(&def.rack_for, FoeKind::Cover).map(|i| def.rack_guns[i].as_str()), Some("gl"));
    assert_eq!(rack_slot(&["hull".into(), "men".into()], FoeKind::Cover), Some(1), "no weapon for cover: the one for men");
}

#[test]
fn its_arm_swaps_to_the_weapon_wanted_silent_for_the_swap_and_not_again_before_its_cooldown() {
    // Arrange
    let r = SwapRules { swap_s: 3.0, cd: 10.0 };
    let mut rack = Rack::default();
    let mut t = 0.0;
    let mut step = |rack: &mut Rack, want: Option<usize>, s: f32| {
        let mut fired = 0;
        for _ in 0..(s / DT).round() as usize {
            t += DT;
            fired += usize::from(rack.step(want, &r, t, DT));
        }
        fired
    };

    // Act: frame by frame till the weapon wanted is in use
    let (mut during, mut took) = (0, 0.0);
    while rack.cur != 1 && took < 10.0 {
        during += step(&mut rack, Some(1), DT);
        took += DT;
    }
    let swapped = rack.cur;
    let after = step(&mut rack, Some(1), 1.0);
    let early = step(&mut rack, Some(2), 5.0);
    let kept = rack.cur;
    step(&mut rack, Some(2), 9.0);

    // Assert
    assert_eq!(during, 0, "silent while the arm swaps");
    assert_eq!(swapped, 1, "the weapon wanted in use");
    assert!((took - r.swap_s).abs() < 0.05, "after the swap's {} s: {took:.2}", r.swap_s);
    assert!(after > 50, "then it fires");
    assert_eq!((early, kept), ((5.0 / DT).round() as usize, 1), "no new swap before the arm's cooldown: it fires what it has");
    assert_eq!(rack.cur, 2, "after it, the next swap");
}

#[test]
fn the_modular_tank_swaps_to_its_autocannon_on_a_man_in_the_open_and_fires_it() {
    // Arrange: one of our men in the open 25 m ahead, our tank far off; the Rats hostile
    let (cfg, c) = shipped();
    let at = Vec2::new(48.0, 30.0);
    let mut w = world(&cfg, &c, "ratti_carro_modulare", at, 0.0, Vec2::new(90.0, 90.0), false, None);
    w.resource_mut::<Infantry>().squads[0].soldiers[0].pos = Vec2::new(48.0, 55.0);
    w.resource_mut::<Fleet>().vehs[0].cool = 0.0;

    // Act: four seconds of aim and fire
    for _ in 0..(4.0 / DT) as usize {
        w.resource_mut::<Time>().advance_by(std::time::Duration::from_secs_f32(DT));
        w.resource_mut::<Battle>().t += DT;
        w.run_system_once(aim_fire).unwrap();
    }

    // Assert
    let f = w.resource::<Fleet>();
    let def = &f.defs[0];
    let cur = f.racks.get(&4).map_or(0, |r| r.cur);
    assert_eq!(def.rack_guns[cur], "ac25", "its autocannon in use");
    assert_eq!(f.gun_of(&f.vehs[0]), Some("ac25"), "on its mount, for the drawing");
    assert!(!w.resource::<Battle>().foreign.is_empty(), "it fired its rounds at him");
}

#[test]
fn an_allied_rats_hull_takes_our_allies_marks_and_a_hostile_one_or_a_horde_hull_the_foes() {
    use rustline::presentation::unit_marks::{BAR_FOES, BAR_OURS, bar_colour, fleet_foe};
    use rustline::presentation::paint::hex;
    // Arrange: a Rats hovertank and a Horde bike in one fleet
    let (cfg, c) = shipped();
    let mut w = world(&cfg, &c, "ratti_hovertank", Vec2::new(40.0, 40.0), 0.0, Vec2::new(48.0, 20.0), false, None);
    let bike = VehDef::from_content(&c, "bike").unwrap();
    let mut b = veh(&bike, Vec2::new(60.0, 60.0), 0.0);
    (b.kind, b.d.id) = (1, 5);
    {
        let mut f = w.resource_mut::<Fleet>();
        f.defs.push(bike);
        f.vehs.push(b);
    }

    // Act
    let marks = |w: &mut World, ally: bool| {
        let mut f = w.resource_mut::<Fleet>();
        f.rats_ally = ally;
        let f = w.resource::<Fleet>();
        f.vehs.iter().map(|v| (fleet_foe(f, v), bar_colour(fleet_foe(f, v)))).collect::<Vec<_>>()
    };
    let allies = marks(&mut w, true);
    let foes = marks(&mut w, false);

    // Assert: beside us, the green of our transports and men and no foe's marks; else, as the Horde's, red
    assert_eq!(allies[0], (false, hex(BAR_OURS)), "the allied hovertank");
    assert_eq!(allies[1], (true, hex(BAR_FOES)), "the Horde's bike stays a foe");
    assert_eq!(foes[0], (true, hex(BAR_FOES)), "the hostile hovertank");
    assert_eq!(bar_colour(false), hex(BAR_OURS));
}

/// A rule's number from `data/base/rules/<file>.toml`.
fn rule_n(c: &Content, file: &str, key: &str) -> f32 {
    c.rule(file, key).and_then(|v| v.as_float().or_else(|| v.as_integer().map(|i| i as f64))).expect("the rule in data/") as f32
}

/// One step of the Rats hulls' modules at the fight's clock plus `s` seconds.
fn kit_after(w: &mut World, s: f32) {
    w.resource_mut::<Time>().advance_by(std::time::Duration::from_secs_f32(s));
    w.resource_mut::<Battle>().t += s;
    w.run_system_once(rustline::horde::rats::modules).unwrap();
}

#[test]
fn the_rats_hovertank_raises_its_hulls_pulse_shield_when_hit_and_a_round_from_outside_stops_on_it() {
    // Arrange: a hostile hovertank, not yet hit; the shield's numbers the player's
    let (cfg, c) = shipped();
    let at = Vec2::new(48.0, 40.0);
    let mut w = world(&cfg, &c, "ratti_hovertank", at, 0.0, Vec2::new(48.0, 65.0), false, None);
    let (stand, r) = (rule_n(&c, "upgrades", "shield_s"), rule_n(&c, "upgrades", "shield_r_m"));
    let cool = c.entry("system", "pulse_shield").and_then(|e| e.num("cooldown_s")).expect("the shield's cooldown") as f32;
    assert!(the_veh(&w).kind == 0 && w.resource::<Fleet>().defs[0].systems.iter().any(|s| s == "pulse_shield"), "its hull's own system");
    kit_after(&mut w, DT);
    assert!(w.resource::<Battle>().domes.is_empty(), "no dome before a hit");

    // Act: a hit
    w.resource_mut::<Fleet>().vehs[0].hit.hp -= 100.0;
    kit_after(&mut w, DT);

    // Assert: the dome over it, the player's size; a round from outside stops on its skin, its own fire goes out
    let domes = w.resource::<Battle>().domes.clone();
    assert_eq!(domes.len(), 1);
    assert!((domes[0].0.r - r).abs() < 1e-3 && domes[0].0.at.xz().distance(at) < 0.01, "{:?}", domes[0]);
    let mut b = w.resource_mut::<Battle>();
    assert!(b.dome_cut(Vec3::new(48.0, 5.0, 70.0), Vec3::new(48.0, 5.0, 41.0)), "our round from outside");
    assert!(!b.dome_cut(Vec3::new(48.0, 5.0, 41.0), Vec3::new(48.0, 5.0, 70.0)), "its own, from inside");
    // its time over it is gone; hit again in its cooldown, none; past it, again
    kit_after(&mut w, stand + 0.1);
    assert!(w.resource::<Battle>().domes.is_empty(), "gone after {stand} s");
    w.resource_mut::<Fleet>().vehs[0].hit.hp -= 100.0;
    kit_after(&mut w, DT);
    assert!(w.resource::<Battle>().domes.is_empty(), "not again in its cooldown");
    kit_after(&mut w, cool - stand);
    w.resource_mut::<Fleet>().vehs[0].hit.hp -= 100.0;
    kit_after(&mut w, DT);
    assert_eq!(w.resource::<Battle>().domes.len(), 1, "again past its {cool} s");
}

#[test]
fn under_a_rats_hulls_dome_a_burst_outside_hurts_no_raider_beside_it() {
    // Arrange: a hostile hovertank with its dome up, a raider 4 m from it
    let (cfg, c) = shipped();
    let at = Vec2::new(48.0, 40.0);
    let mut w = world(&cfg, &c, "ratti_hovertank", at, 0.0, Vec2::new(48.0, 80.0), false, Some(Vec2::new(52.0, 40.0)));
    kit_after(&mut w, DT);
    w.resource_mut::<Fleet>().vehs[0].hit.hp -= 100.0;
    kit_after(&mut w, DT);
    assert_eq!(w.resource::<Battle>().domes.len(), 1, "its dome up");
    let burst = Vec3::new(70.0, GROUND + 0.5, 40.0);
    let hp = |w: &World| w.resource::<Infantry>().squads[1].soldiers[0].hp;
    let hp0 = hp(&w);

    // Act: our shell bursts 22 m from the hull, 18 m from the raider, its blast 20 m
    w.resource_scope(|w, mut b: Mut<Battle>| {
        let mut inf = w.resource_mut::<Infantry>();
        b.blast(&cfg.ai, &mut inf, burst, 20.0, 300.0, Vec2::new(48.0, 80.0));
    });
    let under = hp(&w);
    w.resource_mut::<Battle>().domes.clear();
    w.resource_scope(|w, mut b: Mut<Battle>| {
        let mut inf = w.resource_mut::<Infantry>();
        b.blast(&cfg.ai, &mut inf, burst, 20.0, 300.0, Vec2::new(48.0, 80.0));
    });

    // Assert: under the dome unhurt; the same burst with no dome hurts him
    assert_eq!(under, hp0, "spared under the dome");
    assert!(hp(&w) < hp0, "hurt with no dome");
}

#[test]
fn the_rats_turret_is_the_players_automatic_turret_standing_still() {
    // Arrange
    let (_, c) = shipped();

    // Act
    let def = VehDef::from_content(&c, "ratti_torretta").expect("the Rats' turret in data/");
    let w = Weapon::of(&c, &def.weapon).or_else(|| rustline::horde::rats::module_weapon(&c, &def)).expect("its gun");

    // Assert: the player's turret's numbers (rules.upgrades.turret_*), a Rats hull that does not move
    assert_eq!((def.team.as_str(), def.speed), ("ratti", 0.0));
    assert_eq!(def.hp, rule_n(&c, "upgrades", "turret_hp"));
    assert_eq!(w.kind, WKind::Bullet);
    assert_eq!((w.damage, w.interval, w.range, w.acc), (rule_n(&c, "upgrades", "turret_damage"), rule_n(&c, "upgrades", "turret_rate_s"), rule_n(&c, "upgrades", "turret_range_m"), rule_n(&c, "upgrades", "turret_acc")));
}

#[test]
fn the_rats_hovertank_sets_its_turret_down_toward_its_foe_once_in_its_cooldown_and_it_goes_after_its_time() {
    // Arrange: a hostile hovertank on our tank 30 m ahead
    let (cfg, c) = shipped();
    let at = Vec2::new(48.0, 40.0);
    let tank = Vec2::new(48.0, 70.0);
    let mut w = world(&cfg, &c, "ratti_hovertank", at, 0.0, tank, false, None);
    let (life, reach) = (rule_n(&c, "upgrades", "turret_s"), rule_n(&c, "upgrades", "turret_reach_m"));
    assert!(w.resource::<Fleet>().defs[0].systems.iter().any(|s| s == "auto_turret"), "it carries the player's turret");
    w.resource_mut::<Fleet>().vehs[0].foe = Some(Foe::Tank);

    // Act
    kit_after(&mut w, DT);
    let asked: Vec<_> = std::mem::take(&mut w.resource_mut::<Fleet>().asked);
    kit_after(&mut w, DT);

    // Assert: one turret asked for, between it and our tank within its reach; none again in its cooldown
    assert_eq!(asked.len(), 1, "{asked:?}");
    assert_eq!(asked[0].kind, "ratti_torretta");
    assert!(asked[0].at.distance(at) <= reach + 0.01 && asked[0].at.distance(tank) < at.distance(tank), "{:?}", asked[0].at);
    assert!(w.resource::<Fleet>().asked.is_empty(), "not again in its cooldown");

    // a turret set down stands its time, then goes
    let def = VehDef::from_content(&c, "ratti_torretta").unwrap();
    let mut t = veh(&def, asked[0].at, 0.0);
    (t.kind, t.d.id) = (1, 9);
    {
        let mut f = w.resource_mut::<Fleet>();
        f.defs.push(def);
        f.vehs.push(t);
    }
    kit_after(&mut w, DT);
    kit_after(&mut w, life - 1.0);
    assert!(w.resource::<Fleet>().vehs.iter().any(|v| v.d.id == 9), "still standing before {life} s");
    kit_after(&mut w, 1.1);
    assert!(!w.resource::<Fleet>().vehs.iter().any(|v| v.d.id == 9), "gone after {life} s");
}

#[test]
fn the_rats_hovertank_flies_the_players_scout_drone_to_its_foe_and_as_a_foe_tells_the_hordes_hulls_where_we_are() {
    // Arrange: a hostile hovertank that sees no foe but knows where our tank was, 60 m off; a Horde bike that does not
    // know of us
    let (cfg, c) = shipped();
    let at = Vec2::new(48.0, 20.0);
    let tank = Vec2::new(48.0, 80.0);
    let mut w = world(&cfg, &c, "ratti_hovertank", at, 0.0, tank, false, None);
    let bike = VehDef::from_content(&c, "bike").unwrap();
    let mut b = veh(&bike, Vec2::new(20.0, 20.0), 0.0);
    (b.kind, b.d.id, b.alert) = (1, 5, None);
    {
        let mut f = w.resource_mut::<Fleet>();
        f.defs.push(bike);
        f.vehs.push(b);
    }
    let (life, wreck) = (rule_n(&c, "upgrades", "drone_s"), rule_n(&c, "upgrades", "drone_wreck_s"));
    assert!(w.resource::<Fleet>().defs[0].systems.iter().any(|s| s == "scout_drone"), "it carries the player's drone");

    // Act: 5 s
    kit_after(&mut w, DT);
    for _ in 0..(5.0 / DT) as usize {
        kit_after(&mut w, DT);
    }

    // Assert: its drone up and gone toward our tank; it saw it, and the Horde's bike knows where we are
    let f = w.resource::<Fleet>();
    let d = f.kit.drone_of(4).expect("its drone in the air");
    assert!(d.at.distance(tank) < at.distance(tank) - 30.0, "toward where it knew our tank: {}", d.at);
    assert_eq!(f.vehs[1].alert, Some(tank), "the bike told");
    assert!((f.vehs[1].alert_t - w.resource::<Battle>().t).abs() < 0.1, "a fresh sighting, that ages as theirs do");
    let line = c.text("system.scout_drone.rats_found_say").expect("its warning in it.toml").to_owned();
    assert_eq!(w.resource::<Battle>().radio.iter().filter(|r| r.text == line).count(), 1, "the radio warns us once");
    // its time up it is gone; not again in its cooldown
    kit_after(&mut w, life + wreck);
    kit_after(&mut w, DT);
    assert!(w.resource::<Fleet>().kit.drone_of(4).is_none(), "not again in its cooldown");
}

#[test]
fn as_our_ally_its_drone_flies_to_the_nearest_raider_and_its_eye_opens_our_fog() {
    use rustline::systems::drone::Drones;
    // Arrange: the Rats our allies, a raider 60 m off; the player's drones' eyes for the fog
    let (cfg, c) = shipped();
    let at = Vec2::new(48.0, 20.0);
    let raider = Vec2::new(48.0, 80.0);
    let mut w = world(&cfg, &c, "ratti_hovertank", at, 0.0, Vec2::new(40.0, 10.0), false, Some(raider));
    w.resource_mut::<Fleet>().rats_ally = true;
    w.init_resource::<Drones>();
    let sight = rule_n(&c, "upgrades", "drone_sight_m");

    // Act: 2 s
    kit_after(&mut w, DT);
    for _ in 0..(2.0 / DT) as usize {
        kit_after(&mut w, DT);
    }

    // Assert: its drone flies to the raider, and its eye is among the fog's
    let d = w.resource::<Fleet>().kit.drone_of(4).cloned().expect("its drone in the air");
    assert!(d.at.distance(raider) < at.distance(raider) - 10.0, "toward the raider: {}", d.at);
    let eyes = &w.resource::<Drones>().others;
    assert_eq!(eyes.len(), 1);
    assert!(eyes[0].pos.distance(d.at) < 0.01 && (eyes[0].r - sight).abs() < 1e-3, "{:?}", eyes[0]);
}

#[test]
fn a_hostile_rats_hull_that_never_knew_of_us_sends_no_drone() {
    // Arrange: a hostile hovertank at the fight's start, no foe, no place where we were
    let (cfg, c) = shipped();
    let mut w = world(&cfg, &c, "ratti_hovertank", Vec2::new(48.0, 20.0), 0.0, Vec2::new(48.0, 80.0), false, None);
    w.resource_mut::<Fleet>().vehs[0].alert = None;

    // Act: 2 s
    for _ in 0..(2.0 / DT) as usize {
        kit_after(&mut w, DT);
    }

    // Assert
    assert!(w.resource::<Fleet>().kit.drone_of(4).is_none(), "no drone till it searches for us");
}

/// A wall 4 m high and 1 m thick across the whole map at z = 60..61 (no way round it).
fn wall_across(w: &mut World, cfg: &GameConfig) {
    let mut m = w.remove_resource::<VoxelMap>().unwrap();
    let vm = m.voxel_m;
    let n = (96.0 / vm) as i32;
    let stone = m.ids.dirt;
    for z in (60.0 / vm) as i32..(61.0 / vm) as i32 {
        for x in 0..n {
            for y in (GROUND / vm) as i32..((GROUND + 4.0) / vm) as i32 {
                m.world.set(x, y, z, stone, 0).unwrap();
            }
        }
    }
    m.world.commit(0);
    m.world.flush_skip();
    m.world.take_changed();
    w.resource_mut::<Infantry>().nav = NavGrid::from_map(&m, &cfg.pathing);
    w.insert_resource(m);
}

/// `s` seconds of thought, drive, modules and fire.
fn fight_for(w: &mut World, s: f32) {
    for _ in 0..(s / DT) as usize {
        w.resource_mut::<Time>().advance_by(std::time::Duration::from_secs_f32(DT));
        w.resource_mut::<Battle>().t += DT;
        w.run_system_once(think).unwrap();
        w.run_system_once(drive_all).unwrap();
        w.run_system_once(rustline::horde::rats::modules).unwrap();
    }
}

#[test]
fn the_rats_mech_is_the_players_mech_with_two_different_arms_and_its_jump_jets() {
    // Arrange
    let (_, c) = shipped();

    // Act
    let def = VehDef::from_content(&c, "ratti_mech").expect("the Rats' mech in data/");

    // Assert: the player's hull, its Jump Jets (its hull's own), a weapon on each arm, not the same, each for its foe
    assert_eq!((def.team.as_str(), def.hull.as_deref()), ("ratti", Some("mech")));
    assert!(def.systems.iter().any(|s| s == "jump_jets"), "{:?}", def.systems);
    let right = def.arm_weapon.as_deref().expect("its right arm's weapon");
    assert_ne!(def.weapon, right, "two different weapons");
    assert_eq!(def.arm_for, vec!["hull".to_string(), "men".to_string()]);
}

#[test]
fn its_left_arm_fires_on_our_tank_and_its_right_on_a_man_each_from_its_own_side() {
    // Arrange: a hostile mech facing our tank 30 m ahead
    let (cfg, c) = shipped();
    let at = Vec2::new(48.0, 30.0);
    let mut w = world(&cfg, &c, "ratti_mech", at, 0.0, Vec2::new(48.0, 60.0), false, None);
    w.resource_mut::<Fleet>().vehs[0].cool = 0.0;
    let arm_x = c.entry("hull", "mech").and_then(|e| e.num("arm_x_m")).expect("hull.mech arm_x_m") as f32;
    let aim = |w: &mut World, s: f32| {
        for _ in 0..(s / DT) as usize {
            w.resource_mut::<Time>().advance_by(std::time::Duration::from_secs_f32(DT));
            w.resource_mut::<Battle>().t += DT;
            w.run_system_once(aim_fire).unwrap();
        }
    };

    // Act: on our tank
    aim(&mut w, 1.0);
    let shells = w.resource::<Volley>().rounds.len();
    let bullets_on_tank = w.resource::<Battle>().foreign.len();
    // then our tank far off and one of our men in the open 25 m ahead
    for mut t in w.query::<&mut Tank>().iter_mut(&mut w) {
        t.pos = Vec2::new(90.0, 90.0);
    }
    w.resource_mut::<Infantry>().squads[0].soldiers[0].pos = Vec2::new(48.0, 55.0);
    aim(&mut w, 2.0);

    // Assert: the left arm's cannon on the tank, the right arm silent; on the man the right arm's rounds, from the
    // right arm's side (hull.mech arm_x_m off the torso's line; facing +z the right is -x)
    assert!(shells > 0, "the left arm's cannon fired on our tank");
    assert_eq!(bullets_on_tank, 0, "the right arm holds its fire on a hull");
    let b = w.resource::<Battle>();
    let on_man: Vec<_> = b.foreign.iter().filter(|r| matches!(r.target, rustline::systems::combat::Target::Man(0, 0))).collect();
    assert!(!on_man.is_empty(), "the right arm fired on the man");
    assert!((on_man[0].from.x - (at.x - arm_x)).abs() < 0.5, "from its right arm: {}", on_man[0].from);
}

#[test]
fn the_rats_mech_jumps_a_wall_on_its_way_to_its_foe_with_the_players_jump_jets() {
    // Arrange: a hostile mech that knows our tank behind a wall with no way round
    let (cfg, c) = shipped();
    let at = Vec2::new(48.0, 40.0);
    let tank = Vec2::new(48.0, 90.0);
    let mut w = world(&cfg, &c, "ratti_mech", at, 0.0, tank, false, None);
    wall_across(&mut w, &cfg);
    let reach = c.entry("system", "jump_jets").and_then(|e| e.num("range_m")).unwrap() as f32;

    // Act: 6 s
    let mut jumped = None;
    for _ in 0..12 {
        fight_for(&mut w, 0.5);
        let f = w.resource::<Fleet>();
        if jumped.is_none() && f.kit.jump_of(4).is_some() {
            jumped = Some(f.kit.jump_of(4).unwrap());
        }
    }

    // Assert: it jumped, within the Jump Jets' reach, and stands past the wall
    let j = jumped.expect("it jumped");
    assert!(j.from.distance(j.to) <= reach + 0.01, "{j:?}");
    assert!(the_veh(&w).d.pos.y > 61.0, "past the wall: {}", the_veh(&w).d.pos);
}

#[test]
fn a_rats_mech_landing_crushes_the_men_of_its_foe_under_it_and_takes_its_share() {
    use rustline::systems::mech::{Jump, MechRules};
    // Arrange: a hostile mech about to land on one of our men
    let (cfg, c) = shipped();
    let at = Vec2::new(48.0, 40.0);
    let mut w = world(&cfg, &c, "ratti_mech", at, 0.0, Vec2::new(48.0, 90.0), false, None);
    let to = Vec2::new(48.0, 60.0);
    w.resource_mut::<Infantry>().squads[0].soldiers[0].pos = to;
    let r = MechRules::from_content(&c, "mech").unwrap();
    let j = Jump::start(&r, &*w.resource::<VoxelMap>(), at, GROUND, to, 0.0);
    w.resource_mut::<Fleet>().kit.start_jump(4, j);
    let hp = w.resource::<Infantry>().squads[0].soldiers[0].hp;

    // Act: past its crouch and flight
    for _ in 0..((r.crouch_s + r.flight_s + 0.2) / DT) as usize {
        w.resource_mut::<Time>().advance_by(std::time::Duration::from_secs_f32(DT));
        w.resource_mut::<Battle>().t += DT;
        w.run_system_once(rustline::horde::rats::modules).unwrap();
    }

    // Assert: there, our man crushed; it is where it landed
    assert!(w.resource::<Infantry>().squads[0].soldiers[0].hp < hp - r.crush_damage * 0.5, "crushed");
    assert!(the_veh(&w).d.pos.distance(to) < 0.1, "landed: {}", the_veh(&w).d.pos);
}

/// A bank of rock `h` metres over the ground across x `x0..x1`, z `z0..z1`, the grid read again.
#[allow(clippy::too_many_arguments)]
fn bank(w: &mut World, cfg: &GameConfig, (x0, x1): (f32, f32), (z0, z1): (f32, f32), h: f32) {
    let mut m = w.remove_resource::<VoxelMap>().unwrap();
    let vm = m.voxel_m;
    let rock = m.ids.rock;
    for z in (z0 / vm) as i32..(z1 / vm) as i32 {
        for x in (x0 / vm) as i32..(x1 / vm) as i32 {
            for y in (GROUND / vm) as i32..((GROUND + h) / vm) as i32 {
                m.world.set(x, y, z, rock, 0).unwrap();
            }
        }
    }
    m.world.commit(0);
    m.world.flush_skip();
    m.world.take_changed();
    w.resource_mut::<Infantry>().nav = NavGrid::from_map(&m, &cfg.pathing);
    w.insert_resource(m);
}

/// `s` seconds of the Horde's aim and fire, and with `fly` its rounds' flight.
fn shoot_for(w: &mut World, s: f32, fly: bool) {
    for _ in 0..(s / DT) as usize {
        w.resource_mut::<Time>().advance_by(std::time::Duration::from_secs_f32(DT));
        w.resource_mut::<Battle>().t += DT;
        w.run_system_once(aim_fire).unwrap();
        if fly {
            w.run_system_once(rustline::horde::fire::fly_rounds).unwrap();
        }
    }
}

fn gun_h(c: &Content) -> f32 {
    c.entry("hull", "mech").and_then(|e| e.num("gun_h_m")).expect("hull.mech gun_h_m") as f32
}

#[test]
fn the_rats_mechs_rounds_leave_its_arms_at_the_height_the_data_gives_the_players_mechs_guns() {
    // Arrange: a hostile mech facing our tank 30 m ahead
    let (cfg, c) = shipped();
    let at = Vec2::new(48.0, 30.0);
    let mut w = world(&cfg, &c, "ratti_mech", at, 0.0, Vec2::new(48.0, 60.0), false, None);
    w.resource_mut::<Fleet>().vehs[0].cool = 0.0;
    let h = GROUND + gun_h(&c);

    // Act: on our tank (the left arm's cannon), then on one of our men in the open 25 m ahead (the right arm's)
    shoot_for(&mut w, 1.0, false);
    let shell = w.resource::<Volley>().rounds.first().map(|r| r.origin).expect("the left arm fired on our tank");
    for mut t in w.query::<&mut Tank>().iter_mut(&mut w) {
        t.pos = Vec2::new(90.0, 90.0);
    }
    w.resource_mut::<Infantry>().squads[0].soldiers[0].pos = Vec2::new(48.0, 55.0);
    shoot_for(&mut w, 2.0, false);

    // Assert: both from hull.mech gun_h_m over its feet
    let b = w.resource::<Battle>();
    let bullet = b.foreign.first().map(|r| r.from).expect("the right arm fired on the man");
    assert!((shell.y - h).abs() < 0.05, "the cannon's round from {} m, the data's muzzle at {h}", shell.y);
    assert!((bullet.y - h).abs() < 0.05, "the autocannon's round from {} m, the data's muzzle at {h}", bullet.y);
}

#[test]
fn from_its_guns_height_the_rats_mech_still_hits_a_man_in_the_open_5_to_15_m_off_and_one_behind_low_cover() {
    let (cfg, c) = shipped();
    let at = Vec2::new(48.0, 30.0);
    for d in [5.0f32, 10.0, 15.0] {
        // Arrange: a hostile mech facing one of our men in the open `d` m ahead, our tank far off
        let mut w = world(&cfg, &c, "ratti_mech", at, 0.0, Vec2::new(90.0, 90.0), false, None);
        for mut t in w.query::<&mut Tank>().iter_mut(&mut w) {
            t.pos = Vec2::new(90.0, 90.0);
        }
        w.resource_mut::<Infantry>().squads[0].soldiers[0].pos = at + Vec2::new(0.0, d);

        // Act: 4 s
        shoot_for(&mut w, 4.0, false);

        // Assert: its right arm's rounds on him, some of them hitting
        let b = w.resource::<Battle>();
        let on_man: Vec<_> = b.foreign.iter().filter(|r| matches!(r.target, rustline::systems::combat::Target::Man(0, 0))).collect();
        assert!(on_man.iter().any(|r| r.hit), "at {d} m: {} rounds on him, none hit", on_man.len());
    }

    // Arrange: one of our men 10 m ahead behind a bank of rock 1.2 m high in the cell before his
    let mut w = world(&cfg, &c, "ratti_mech", at, 0.0, Vec2::new(90.0, 90.0), false, None);
    for mut t in w.query::<&mut Tank>().iter_mut(&mut w) {
        t.pos = Vec2::new(90.0, 90.0);
    }
    let man = at + Vec2::new(0.0, 10.5);
    bank(&mut w, &cfg, (44.0, 52.0), (39.0, 40.0), 1.2);
    w.resource_mut::<Infantry>().squads[0].soldiers[0].pos = man;
    w.resource_mut::<Fleet>().vehs[0].cool = 0.0;
    let hp = w.resource::<Infantry>().squads[0].soldiers[0].hp;
    {
        let inf = w.resource::<Infantry>();
        let cell = inf.nav.cell_at(man).unwrap();
        assert!(inf.nav.cover_at(cell, Some((at - man).normalize()), &cfg.pathing) > 0, "the bank covers him");
    }

    // Act: 6 s of its fire and its rounds' flight
    shoot_for(&mut w, 6.0, true);

    // Assert: the left arm's cannon on him, its rounds hurting him over the bank
    let after = w.resource::<Infantry>().squads[0].soldiers[0].hp;
    assert!(after < hp, "behind the bank: {hp} -> {after} hp");
}

/// A Rats hull taken off the field as the sandbox's J takes it (gone from the Fleet).
fn take_off(w: &mut World, id: u32) {
    w.resource_mut::<Fleet>().vehs.retain(|v| v.d.id != id);
}

/// A hostile hovertank 60 m from our tank, 5 s on: its drone up.
fn droned(cfg: &GameConfig, c: &Content) -> World {
    let mut w = world(cfg, c, "ratti_hovertank", Vec2::new(48.0, 20.0), 0.0, Vec2::new(48.0, 80.0), false, None);
    for _ in 0..(5.0 / DT) as usize + 1 {
        kit_after(&mut w, DT);
    }
    assert!(w.resource::<Fleet>().kit.drone_of(4).is_some(), "its drone is up");
    w
}

#[test]
fn a_rats_hull_taken_off_the_field_leaves_nothing_in_its_kit_its_drone_gone_and_a_destroyed_one_keeps_its_own() {
    use rustline::systems::mech::{Jump, MechRules};
    let (cfg, c) = shipped();

    // Arrange: a hovertank with its drone up; a mech in the air
    let mut flier = droned(&cfg, &c);
    let at = Vec2::new(48.0, 40.0);
    let mut jumper = world(&cfg, &c, "ratti_mech", at, 0.0, Vec2::new(48.0, 90.0), false, None);
    let r = MechRules::from_content(&c, "mech").unwrap();
    let j = Jump::start(&r, &*jumper.resource::<VoxelMap>(), at, GROUND, at + Vec2::new(0.0, 20.0), 0.0);
    jumper.resource_mut::<Fleet>().kit.start_jump(4, j);
    kit_after(&mut jumper, DT);
    assert!(jumper.resource::<Fleet>().kit.jump_of(4).is_some(), "it is jumping");

    // Act: both taken off the field, a step of the modules
    take_off(&mut flier, 4);
    take_off(&mut jumper, 4);
    kit_after(&mut flier, DT);
    kit_after(&mut jumper, DT);

    // Assert: nothing of theirs is left: no drone to draw, no jump
    let k = &flier.resource::<Fleet>().kit;
    assert!(k.drone_of(4).is_none() && k.drones().all(|(id, _)| id != 4), "the drone of a hull gone is gone");
    assert!(!k.holds(4), "nothing kept for a hull gone");
    let k = &jumper.resource::<Fleet>().kit;
    assert!(k.jump_of(4).is_none() && !k.holds(4), "the jump of a hull gone is gone");

    // Arrange: a hovertank with its drone up, destroyed (its wreck still on the field)
    let mut wreck = droned(&cfg, &c);
    w_hp(&mut wreck, 0.0);

    // Act: a step of the modules
    kit_after(&mut wreck, DT);

    // Assert: as before: its kit is still its own
    let k = &wreck.resource::<Fleet>().kit;
    assert!(k.drones().any(|(id, _)| id == 4) && k.holds(4), "a destroyed hull keeps what it had");
}

fn w_hp(w: &mut World, hp: f32) {
    w.resource_mut::<Fleet>().vehs[0].hit.hp = hp;
}
