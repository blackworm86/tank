//! Men in holes (the director, 2026-12-23, after the test game on db769e99: «i soldati spesso si incastrano in buchi del
//! terreno e non riescono a uscire. è capitato con un geniere che ho fatto rientrare in un cratere creato da una sua
//! carica satchel; ha piazzato un'altra carica, e non è riuscito a scappare»). The rules: a man on foot always gets out
//! of a hole in the ground, climbing slower with his hands, but no wall, building or rock face becomes a way up; one
//! setting a charge always has a way out of its reach before it goes off; one whose way fell short searches again once
//! the ground changed. One test a case: the director's engineer, the craters of the shells and of the charges, craters
//! one in another, a trench, a ditch with a ramp, a squad, the Horde's men, the bank and the courtyard nobody climbs,
//! the fuse that waits for the way out, the charge not set where there is none, the breach.
//!
//! The cost of the paths with the holes on the map is the ignored test, by hand:
//! `cargo test --profile fast --test pits -- --ignored --nocapture --test-threads=1`.

use std::{path::PathBuf, time::Instant};

use bevy::{ecs::system::RunSystemOnce, prelude::*};
use rustline::{
    config::GameConfig,
    systems::{
        charges::{Charges, set_charges},
        combat::Rules,
        gunnery::blast_crater,
        infantry::{Infantry, OrderKind, Side, Soldier, Squad, ground_y},
        orders::{self, Command, Field, Solo},
        pathing::NavGrid,
    },
    world::{
        VoxelMap,
        brickmap::VoxelWorld,
        damage::{DamageProps, men_reach_m},
        generate_map,
        materials::{GroundIds, MaterialTable},
    },
};

const DT: f32 = 1.0 / 60.0;
/// The field's side, metres.
const SIDE_M: f32 = 64.0;
/// The ground's depth, metres: room under it for a pit two faces deep.
const GROUND_M: f32 = 8.0;

fn cfg() -> GameConfig {
    GameConfig::load(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("config/game.toml")).expect("config")
}

fn rules(cfg: &GameConfig) -> Rules<'_> {
    Rules { combat: &cfg.combat, enemy: &cfg.enemy, ai: &cfg.ai, inf: &cfg.infantry, roles: &cfg.role, pc: &cfg.pathing, tank: &cfg.tank }
}

fn role(cfg: &GameConfig, id: &str) -> usize {
    cfg.role.iter().position(|d| d.id == id).expect("a role of the game")
}

/// A field `SIDE_M` square of dirt `GROUND_M` deep.
fn field(cfg: &GameConfig) -> VoxelMap {
    let materials = MaterialTable::new(&cfg.material).unwrap();
    let ids = GroundIds::resolve(&materials).unwrap();
    let vm = cfg.world.voxel_m;
    let n = (SIDE_M / vm) as i32;
    let mut world = VoxelWorld::new([n as usize, 64, n as usize], 40_000).unwrap();
    // the built materials known as built (a wall, a house), the water as water, as the generator does
    world.set_kinds(materials.kinds(ids.water));
    for z in 0..n {
        for x in 0..n {
            for y in 0..(GROUND_M / vm) as i32 {
                world.set(x, y, z, if y == 0 { ids.bed } else { ids.dirt }, 0).unwrap();
            }
        }
    }
    world.commit(0);
    world.flush_skip();
    world.take_changed();
    let props = DamageProps::new(&materials);
    VoxelMap { world, voxel_m: vm, materials, ids, props, zones: Vec::new(), missing: Vec::new(), seed: 0, gen_ms: 0.0 }
}

/// The crater of `kg` going off half a metre over the ground at `at`, as a charge set there.
fn dig(cfg: &GameConfig, map: &mut VoxelMap, at: Vec2, kg: f32) {
    let y = ground_y(map, at);
    blast_crater(map, &cfg.damage, Vec3::new(at.x, y + 0.5, at.y), kg, &mut Vec::new());
    map.world.commit(0);
}

/// The voxels from `lo` to `hi` (metres, x and z; y from the ground's top down `depth_m`) dug away.
fn carve(map: &mut VoxelMap, lo: Vec2, hi: Vec2, top_m: f32, depth_m: f32) {
    let vm = map.voxel_m;
    let v = |m: f32| (m / vm).round() as i32;
    for z in v(lo.y)..v(hi.y) {
        for x in v(lo.x)..v(hi.x) {
            for y in v(top_m - depth_m)..v(top_m) {
                map.world.set(x, y, z, 0, 0).unwrap();
            }
        }
    }
    map.world.commit(0);
}

/// A wall of material `name` `h_m` high on the ground round the square from `lo` to `hi` (metres), a voxel thick.
fn ring(cfg: &GameConfig, map: &mut VoxelMap, name: &str, lo: Vec2, hi: Vec2, h_m: f32) {
    let m = map.materials.id_of(name).unwrap_or_else(|| panic!("no material {name}"));
    let vm = cfg.world.voxel_m;
    let v = |m: f32| (m / vm).round() as i32;
    let (x0, x1, z0, z1) = (v(lo.x), v(hi.x), v(lo.y), v(hi.y));
    for z in z0..=z1 {
        for x in x0..=x1 {
            if x == x0 || x == x1 || z == z0 || z == z1 {
                for y in v(GROUND_M)..v(GROUND_M + h_m) {
                    map.world.set(x, y, z, m, 0).unwrap();
                }
            }
        }
    }
    map.world.commit(0);
}

/// One squad of side `side` on `map`, its men of roles `men` (id, where), tough, holding their fire.
fn squad(cfg: &GameConfig, map: &VoxelMap, side: Side, men: &[(&str, Vec2)]) -> Infantry {
    let soldiers = men
        .iter()
        .map(|&(id, p)| {
            let mut m = Soldier::new(role(cfg, id), p, ground_y(map, p), 0.0, 1e6);
            m.cool = 1e9;
            m
        })
        .collect();
    let mut q = Squad::new(side, soldiers);
    (q.name, q.num) = ("Squadra 1".into(), 1);
    Infantry { squads: vec![q], nav: NavGrid::from_map(map, &cfg.pathing), selected: None, links: Default::default() }
}

/// One step of the orders and the walk, the grid following the world.
fn step(cfg: &GameConfig, map: &VoxelMap, inf: &mut Infantry) {
    let r = rules(cfg);
    orders::upkeep(inf, &r, DT);
    orders::solo_upkeep(inf, &r, &[]);
    inf.step(map, &cfg.infantry, &cfg.role, &cfg.pathing, DT);
}

/// Steps till `done`, at most `secs`; whether it came.
fn until(cfg: &GameConfig, map: &VoxelMap, inf: &mut Infantry, secs: f32, mut done: impl FnMut(&Infantry) -> bool) -> bool {
    for _ in 0..(secs / DT) as usize {
        step(cfg, map, inf);
        if done(inf) {
            return true;
        }
    }
    false
}

/// The charges' step once: what squad 0 set.
fn set(cfg: &GameConfig, inf: Infantry) -> (Infantry, Charges) {
    let mut w = World::new();
    w.insert_resource(cfg.clone());
    w.insert_resource(inf);
    w.insert_resource(Charges::default());
    w.run_system_once(set_charges).expect("the charges' step");
    let charges = w.remove_resource::<Charges>().expect("the charges");
    (w.remove_resource::<Infantry>().expect("the men"), charges)
}

/// The deepest a hole at `at` sinks under the ground round it, and the tallest step of its sides on the grid.
fn hole(cfg: &GameConfig, map: &VoxelMap, at: Vec2) -> (f32, f32) {
    let nav = NavGrid::from_map(map, &cfg.pathing);
    let c = nav.cell_at(at).unwrap();
    let mut wall = 0.0f32;
    for r in 0..8 {
        for d in [IVec2::X, IVec2::NEG_X, IVec2::Y, IVec2::NEG_Y] {
            wall = wall.max(nav.top_at(c + d * (r + 1)) - nav.top_at(c + d * r));
        }
    }
    (GROUND_M - nav.top_at(c), wall)
}

/// Whether a man at `at` is shut in: walking with no climb (a step up of `max_step_m` at most, a drop of `max_drop_m`)
/// he never gets back up to the field's ground.
fn shut(cfg: &GameConfig, map: &VoxelMap, at: Vec2) -> bool {
    let nav = NavGrid::from_map(map, &cfg.pathing);
    let start = nav.cell_at(at).unwrap();
    let (mut seen, mut open) = (vec![start], vec![start]);
    while let Some(c) = open.pop() {
        if nav.top_at(c) >= GROUND_M - 0.3 {
            return false;
        }
        for d in [IVec2::X, IVec2::NEG_X, IVec2::Y, IVec2::NEG_Y] {
            let q = c + d;
            let dh = nav.top_at(q) - nav.top_at(c);
            if !seen.contains(&q) && dh <= cfg.pathing.max_step_m && -dh <= cfg.pathing.max_drop_m {
                seen.push(q);
                open.push(q);
            }
        }
    }
    true
}

/// Whether every man of squad 0 is within `r` metres of `at`.
fn all_near(inf: &Infantry, at: Vec2, r: f32) -> bool {
    inf.squads[0].soldiers.iter().all(|m| m.pos.distance(at) < r)
}

#[test]
fn the_engineer_back_in_the_crater_of_his_own_charge_sets_another_and_runs_out_of_its_reach() {
    // Arrange: the director's game: our engineer (of level 3: his charges are shaped) and two mates; his first
    // charge, its crater, one he cannot walk out of
    let cfg = cfg();
    let mut map = field(&cfg);
    let point = Vec2::new(40.0, 32.0);
    let mut inf = squad(&cfg, &map, Side::Player, &[("eng", Vec2::new(18.0, 32.0)), ("rifle", Vec2::new(16.0, 32.0)), ("rifle", Vec2::new(16.0, 34.0))]);
    let press = |inf: &mut Infantry| orders::give_man(inf, (0, 0), Command::Charge { at: point }, &rules(&cfg), &mut Field::tank(None));
    press(&mut inf).expect("taken");
    assert!(until(&cfg, &map, &mut inf, 30.0, |i| !i.squads[0].soldiers[0].moving()), "never got there");
    let (mut inf, first) = set(&cfg, inf);
    assert!(until(&cfg, &map, &mut inf, 30.0, |i| i.squads[0].soldiers[0].solo.is_none()), "never back");
    dig(&cfg, &mut map, first.0[0].at.xz(), cfg.charge.kg * cfg.charge.shaped_kg_k);
    let (depth, wall) = hole(&cfg, &map, point);
    assert!(shut(&cfg, &map, point), "a crater {depth:.2} m deep whose sides rise {wall:.2} m a cell: walked out of");
    // Act: back into the crater, the second charge at its bottom, the run
    press(&mut inf).expect("taken again");
    assert!(until(&cfg, &map, &mut inf, 30.0, |i| !i.squads[0].soldiers[0].moving()), "never got down there");
    let down = GROUND_M - inf.squads[0].soldiers[0].y;
    let (mut inf, second) = set(&cfg, inf);
    let ch = second.0.first().expect("the second charge").clone();
    let reach = men_reach_m(&cfg.damage, cfg.charge.kg, 0.0);
    for _ in 0..((ch.left_s - DT) / DT) as usize {
        step(&cfg, &map, &mut inf);
    }
    // Assert: he went down into it, and when it goes off he is out of its reach
    assert!(down > cfg.pathing.max_step_m, "he set it {down:.2} m down");
    let m = &inf.squads[0].soldiers[0];
    assert!(m.pos.distance(ch.at.xz()) > reach, "at {} he is {:.1} m from it, its reach {reach:.1} m", m.pos, m.pos.distance(ch.at.xz()));
}

#[test]
fn a_man_in_the_crater_of_a_shell_or_of_a_charge_climbs_out_to_his_order() {
    // Arrange: two 105 mm FRAG in the same spot, two charges, a shaped charge: each a crater nobody walks out of
    let cfg = cfg();
    let frag = cfg.shell.iter().find(|s| s.id == "frag").expect("the FRAG").kg(105.0, cfg.damage.charge_shell_k);
    let mid = Vec2::new(32.0, 32.0);
    let goal = Vec2::new(32.0, 54.0);
    for (what, kg, times) in [("due granate da 105", frag, 2), ("due cariche", cfg.charge.kg, 2), ("carica cava", cfg.charge.kg * cfg.charge.shaped_kg_k, 1)] {
        let mut map = field(&cfg);
        for _ in 0..times {
            dig(&cfg, &mut map, mid, kg);
        }
        let (depth, wall) = hole(&cfg, &map, mid);
        assert!(shut(&cfg, &map, mid), "{what}: walked out of");
        let mut inf = squad(&cfg, &map, Side::Player, &[("rifle", mid)]);
        // Act
        inf.order(&map, 0, OrderKind::Move, goal, None, &cfg.infantry, &cfg.pathing);
        let out = until(&cfg, &map, &mut inf, 30.0, |i| all_near(i, goal, 2.0));
        // Assert
        assert!(out, "{what}: a crater {depth:.2} m deep, sides {wall:.2} m a cell: still at {}", inf.squads[0].soldiers[0].pos);
    }
}

#[test]
fn a_man_at_the_bottom_of_craters_one_in_another_climbs_out() {
    // Arrange: three charges' craters overlapping, the man between their middles
    let cfg = cfg();
    let mut map = field(&cfg);
    for at in [Vec2::new(31.0, 32.0), Vec2::new(33.0, 32.0), Vec2::new(32.0, 33.5)] {
        dig(&cfg, &mut map, at, cfg.charge.kg);
    }
    let low = Vec2::new(32.0, 32.5);
    assert!(shut(&cfg, &map, low), "walked out of");
    let goal = Vec2::new(32.0, 56.0);
    let mut inf = squad(&cfg, &map, Side::Player, &[("rifle", low)]);
    // Act
    inf.order(&map, 0, OrderKind::Move, goal, None, &cfg.infantry, &cfg.pathing);
    // Assert
    assert!(until(&cfg, &map, &mut inf, 40.0, |i| all_near(i, goal, 2.0)), "still at {}", inf.squads[0].soldiers[0].pos);
}

#[test]
fn a_man_in_a_closed_trench_climbs_out_one_in_a_ditch_with_a_ramp_walks_out_up_it() {
    // Arrange: a trench 2 m deep closed at both ends; a ditch as deep, its end a ramp up to the field
    let cfg = cfg();
    let goal = Vec2::new(32.0, 50.0);
    let mut trench = field(&cfg);
    carve(&mut trench, Vec2::new(20.0, 31.0), Vec2::new(44.0, 33.0), GROUND_M, 2.0);
    assert!(shut(&cfg, &trench, Vec2::new(32.0, 32.0)), "the trench walked out of");
    let mut ditch = field(&cfg);
    carve(&mut ditch, Vec2::new(20.0, 31.0), Vec2::new(44.0, 33.0), GROUND_M, 2.0);
    for k in 0..8 {
        // the ramp: each metre past x = 44 a quarter of a metre higher
        let x = 44.0 + k as f32;
        carve(&mut ditch, Vec2::new(x, 31.0), Vec2::new(x + 1.0, 33.0), GROUND_M, 2.0 - 0.25 * (k + 1) as f32);
    }
    // Act
    let mut a = squad(&cfg, &trench, Side::Player, &[("rifle", Vec2::new(32.0, 32.0))]);
    a.order(&trench, 0, OrderKind::Move, goal, None, &cfg.infantry, &cfg.pathing);
    let mut hands_s = 0.0;
    let trench_out = until(&cfg, &trench, &mut a, 30.0, |i| {
        hands_s += if i.squads[0].soldiers[0].climbing.is_some() { DT } else { 0.0 };
        all_near(i, goal, 2.0)
    });
    let mut b = squad(&cfg, &ditch, Side::Player, &[("rifle", Vec2::new(32.0, 32.0))]);
    b.order(&ditch, 0, OrderKind::Move, goal, None, &cfg.infantry, &cfg.pathing);
    let mut climbed = false;
    let ditch_out = until(&cfg, &ditch, &mut b, 40.0, |i| {
        climbed |= i.squads[0].soldiers[0].climbing.is_some();
        all_near(i, goal, 2.0)
    });
    // Assert
    assert!(!shut(&cfg, &ditch, Vec2::new(32.0, 32.0)), "the ditch's ramp");
    assert!(trench_out, "the trench: still at {}", a.squads[0].soldiers[0].pos);
    // its 2 m side climbed with his hands, slower than a climber goes up a rock face
    assert!((hands_s - 2.0 / cfg.infantry.scramble_rate).abs() < 0.3 && cfg.infantry.scramble_rate < cfg.infantry.climb_rate, "2 m climbed in {hands_s:.2} s");
    assert!(ditch_out, "the ditch: still at {}", b.squads[0].soldiers[0].pos);
    assert!(!climbed, "with a way out on foot he climbed the ditch's side");
}

#[test]
fn a_whole_squad_in_a_crater_climbs_out_and_so_do_the_hordes_men() {
    // Arrange: our four men, and three raiders, at the bottom of a shaped charge's crater
    let cfg = cfg();
    let mid = Vec2::new(32.0, 32.0);
    let goal = Vec2::new(32.0, 54.0);
    let spots = [Vec2::new(31.0, 31.0), Vec2::new(33.0, 31.0), Vec2::new(31.0, 33.0), Vec2::new(33.0, 33.0)];
    for (side, ids) in [(Side::Player, ["rifle", "rifle", "mg", "eng"].as_slice()), (Side::Raider, ["r_rifle", "r_rifle", "r_rifle"].as_slice())] {
        let mut map = field(&cfg);
        dig(&cfg, &mut map, mid, cfg.charge.kg * cfg.charge.shaped_kg_k);
        assert!(spots.iter().all(|&p| shut(&cfg, &map, p)), "walked out of");
        let men: Vec<(&str, Vec2)> = ids.iter().zip(spots).map(|(&id, p)| (id, p)).collect();
        let mut inf = squad(&cfg, &map, side, &men);
        // Act
        inf.order(&map, 0, OrderKind::Move, goal, None, &cfg.infantry, &cfg.pathing);
        // Assert
        let out = until(&cfg, &map, &mut inf, 40.0, |i| all_near(i, goal, 4.0));
        assert!(out, "{side:?}: {:?}", inf.squads[0].soldiers.iter().map(|m| m.pos).collect::<Vec<_>>());
    }
}

#[test]
fn a_bank_on_open_ground_and_a_courtyards_walls_are_climbed_by_nobody() {
    // Arrange: a block of dirt 2 m over the field, open all round; a courtyard of brick walls 2 m high
    let cfg = cfg();
    let mut bank = field(&cfg);
    carve(&mut bank, Vec2::ZERO, Vec2::splat(SIDE_M), GROUND_M, 2.0);
    let vm = cfg.world.voxel_m;
    let dirt = bank.ids.dirt;
    for z in (24.0 / vm) as i32..(40.0 / vm) as i32 {
        for x in (40.0 / vm) as i32..(56.0 / vm) as i32 {
            for y in ((GROUND_M - 2.0) / vm) as i32..(GROUND_M / vm) as i32 {
                bank.world.set(x, y, z, dirt, 0).unwrap();
            }
        }
    }
    bank.world.commit(0);
    let mut yard = field(&cfg);
    ring(&cfg, &mut yard, "BRICK", Vec2::new(28.0, 28.0), Vec2::new(36.0, 36.0), 2.0);
    // Act: a man at the bank's foot sent onto it; one in the courtyard sent out
    let mut a = squad(&cfg, &bank, Side::Player, &[("rifle", Vec2::new(36.0, 32.0))]);
    a.order(&bank, 0, OrderKind::Move, Vec2::new(48.0, 32.0), None, &cfg.infantry, &cfg.pathing);
    let mut b = squad(&cfg, &yard, Side::Player, &[("rifle", Vec2::new(32.0, 32.0))]);
    b.order(&yard, 0, OrderKind::Move, Vec2::new(32.0, 50.0), None, &cfg.infantry, &cfg.pathing);
    let mut climbed = [false; 2];
    for _ in 0..(20.0 / DT) as usize {
        step(&cfg, &bank, &mut a);
        step(&cfg, &yard, &mut b);
        climbed[0] |= a.squads[0].soldiers[0].climbing.is_some();
        climbed[1] |= b.squads[0].soldiers[0].climbing.is_some();
    }
    // Assert: neither climbs; the first stays off the bank, the second inside the walls
    assert_eq!(climbed, [false, false], "[the bank, the courtyard]");
    assert!(a.squads[0].soldiers[0].y < GROUND_M - 1.0, "up the bank: {} at {:.2} m", a.squads[0].soldiers[0].pos, a.squads[0].soldiers[0].y);
    assert!(b.squads[0].soldiers[0].pos.distance(Vec2::new(32.0, 32.0)) < 5.0, "out of the courtyard: {}", b.squads[0].soldiers[0].pos);
}

#[test]
fn a_charge_set_where_the_way_out_is_long_waits_for_it_and_none_is_set_where_there_is_none() {
    // Arrange: a shaft two faces deep (a ledge 2.75 m down, its bottom 2.75 m under the ledge); a courtyard of walls
    let cfg = cfg();
    let mut map = field(&cfg);
    let mid = Vec2::new(32.0, 32.0);
    carve(&mut map, Vec2::new(29.0, 29.0), Vec2::new(35.0, 35.0), GROUND_M, 2.75);
    carve(&mut map, Vec2::new(31.0, 31.0), Vec2::new(33.0, 33.0), GROUND_M - 2.75, 2.75);
    assert!(shut(&cfg, &map, mid), "the shaft walked out of");
    let mut inf = squad(&cfg, &map, Side::Player, &[("eng", mid), ("rifle", Vec2::new(12.0, 32.0)), ("rifle", Vec2::new(12.0, 34.0))]);
    let mut yard = field(&cfg);
    ring(&cfg, &mut yard, "BRICK", Vec2::new(28.0, 28.0), Vec2::new(36.0, 36.0), 2.0);
    let mut shut = squad(&cfg, &yard, Side::Player, &[("eng", mid), ("rifle", Vec2::new(12.0, 32.0)), ("rifle", Vec2::new(12.0, 34.0))]);
    // Act: each sets his charge where he stands
    for (i, m) in [(&mut inf, &map), (&mut shut, &yard)] {
        orders::give_man(i, (0, 0), Command::Charge { at: mid }, &rules(&cfg), &mut Field::tank(None)).expect("taken");
        step(&cfg, m, i);
    }
    let (mut inf, deep) = set(&cfg, inf);
    let (shut, none) = set(&cfg, shut);
    let ch = deep.0.first().expect("the charge in the shaft").clone();
    let reach = men_reach_m(&cfg.damage, cfg.charge.kg, 0.0);
    for _ in 0..((ch.left_s - DT) / DT) as usize {
        step(&cfg, &map, &mut inf);
    }
    // Assert: in the shaft the fuse is longer than the plain one and he is out of reach when it goes; in the
    // courtyard no charge, and he is no longer on his own order
    assert!(ch.left_s > cfg.charge.fuse_s, "the fuse {:.1} s", ch.left_s);
    assert!(inf.squads[0].soldiers[0].pos.distance(mid) > reach, "at {} when it goes off", inf.squads[0].soldiers[0].pos);
    assert!(none.0.is_empty(), "a charge set where there is no way out: {:?}", none.0);
    assert!(!matches!(shut.squads[0].soldiers[0].solo, Some(Solo::Charge { .. })), "still on it: {:?}", shut.squads[0].soldiers[0].solo);
}

#[test]
fn a_squad_whose_way_back_ends_inside_the_charges_reach_runs_past_it() {
    // Arrange: a squad 5 m from the point it is sent to blow: back where it set out from is inside the blast
    let cfg = cfg();
    let map = field(&cfg);
    let point = Vec2::new(37.0, 32.0);
    let mut inf = squad(&cfg, &map, Side::Player, &[("eng", Vec2::new(32.0, 32.0)), ("rifle", Vec2::new(32.0, 30.5)), ("rifle", Vec2::new(32.0, 33.5))]);
    orders::give(&mut inf, 0, Command::Charge { at: point }, &rules(&cfg), &mut Field::tank(None)).expect("taken");
    let reach = men_reach_m(&cfg.damage, cfg.charge.kg, 0.0);
    assert!(Vec2::new(32.0, 32.0).distance(point) < reach, "the start out of the reach");
    // Act: there, the charge set, the run
    let mut charges = Charges::default();
    for _ in 0..(30.0 / DT) as usize {
        step(&cfg, &map, &mut inf);
        let (i, c) = set(&cfg, inf);
        inf = i;
        if !c.0.is_empty() {
            charges = c;
            break;
        }
    }
    let ch = charges.0.first().expect("the charge set").clone();
    for _ in 0..((ch.left_s - DT) / DT) as usize {
        step(&cfg, &map, &mut inf);
    }
    // Assert: every man out of its reach when it goes off
    let far: Vec<f32> = inf.squads[0].soldiers.iter().map(|m| m.pos.distance(ch.at.xz())).collect();
    assert!(far.iter().all(|&d| d > reach), "{far:?} m from it, its reach {reach:.1} m");
}

#[test]
fn a_man_whose_way_fell_short_goes_once_the_ground_opens() {
    // Arrange: a man in a courtyard of brick walls sent out: his way ends inside
    let cfg = cfg();
    let mut yard = field(&cfg);
    ring(&cfg, &mut yard, "BRICK", Vec2::new(28.0, 28.0), Vec2::new(36.0, 36.0), 2.0);
    let goal = Vec2::new(32.0, 50.0);
    let mut inf = squad(&cfg, &yard, Side::Player, &[("rifle", Vec2::new(32.0, 32.0))]);
    inf.order(&yard, 0, OrderKind::Move, goal, None, &cfg.infantry, &cfg.pathing);
    until(&cfg, &yard, &mut inf, 6.0, |_| false);
    // Act: a breach in the wall facing the goal, 2 m wide; nobody gives him a new order
    carve(&mut yard, Vec2::new(31.0, 35.5), Vec2::new(33.0, 36.5), GROUND_M + 2.0, 2.0);
    let out = until(&cfg, &yard, &mut inf, 20.0, |i| all_near(i, goal, 2.0));
    // Assert
    assert!(out, "still at {}", inf.squads[0].soldiers[0].pos);
}

/// Deterministic points in [0, 1).
fn hash01(i: u32) -> f32 {
    let mut x = i.wrapping_mul(0x9E37_79B9) ^ 0x85EB_CA6B;
    x ^= x >> 15;
    x = x.wrapping_mul(0x2C1B_3C6D);
    x ^= x >> 12;
    (x & 0xFFFF) as f32 / 65536.0
}

#[test]
#[ignore = "a timing: run by hand, on its own"]
fn the_paths_cost_no_more_with_holes_on_the_map() {
    // Arrange: the load run's map (tests/ai_load.rs), 600 searches of 30-90 m as the men's
    let cfg = cfg();
    let mut map = generate_map(&cfg, 1).expect("the map generates");
    let side = map.side_m();
    let mut nav = NavGrid::from_map(&map, &cfg.pathing);
    let pairs: Vec<(Vec2, Vec2)> = (0..600u32)
        .map(|i| {
            let a = Vec2::new(hash01(i * 4), hash01(i * 4 + 1)) * (side - 100.0) + Vec2::splat(50.0);
            let ang = hash01(i * 4 + 2) * std::f32::consts::TAU;
            (a, a + Vec2::new(ang.cos(), ang.sin()) * (30.0 + 60.0 * hash01(i * 4 + 3)))
        })
        .collect();
    let time = |nav: &NavGrid, pairs: &[(Vec2, Vec2)]| {
        let t = Instant::now();
        let mut ends = Vec::new();
        for &(a, b) in pairs {
            ends.push(nav.search_climbing(a, b, &cfg.pathing, false).and_then(|(p, _)| p.last().copied()).unwrap_or(a));
        }
        (t.elapsed().as_secs_f64() * 1e3, ends)
    };
    // Act: the open map; then 60 charges' craters, searched out of from their bottoms
    let (open_ms, _) = time(&nav, &pairs);
    let holes: Vec<Vec2> = pairs.iter().take(60).map(|p| p.0).collect();
    for &h in &holes {
        dig(&cfg, &mut map, h, cfg.charge.kg);
    }
    nav.refresh(&map, &cfg.pathing);
    let (pitted_ms, _) = time(&nav, &pairs);
    let outs: Vec<(Vec2, Vec2)> = holes.iter().map(|&h| (h, h + Vec2::new(40.0, 0.0))).collect();
    let (out_ms, ends) = time(&nav, &outs);
    let left = holes.iter().zip(&ends).filter(|(h, e)| h.distance(**e) > 6.0).count();
    // Assert: printed for the record
    println!("ricerche: 600 su mappa aperta {open_ms:.1} ms ({:.3} ms l'una); con 60 crateri {pitted_ms:.1} ms; 60 dal fondo dei crateri {out_ms:.1} ms, fuori {left}", open_ms / 600.0);
}
