//! The command vehicles' own abilities and the systems they start with (the director, 2026-12-18;
//! design/regolamento.md §2.1, §4.10; src/systems/hull_ability.rs): the shipped data.

use std::path::PathBuf;

use bevy::prelude::*;
use rustline::{
    config::GameConfig,
    content::data::{self, Content},
    systems::{
        combat::Battle,
        hull,
        hull_ability::HullAbility,
        infantry::{Infantry, Side, Soldier, Squad},
        loadout::{Catalog, Loadout},
        pathing::NavGrid,
    },
};

fn shipped() -> (GameConfig, Content) {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let cfg = GameConfig::load(&root.join("config/game.toml")).expect("config/game.toml loads");
    let content = data::load(&root.join("data")).expect("data/ loads").0;
    (cfg, content)
}

#[test]
fn each_hull_starts_its_run_with_the_directors_systems_mounted_free() {
    let (_, content) = shipped();
    for (id, want) in [("apc", vec!["medbay", "smoke"]), ("light", vec!["turbo"]), ("mbt", vec!["blade"])] {
        let cat = Catalog::from_content(&content, id, hull::CONFIG_WEAPON).unwrap();
        let weapon = content.entry("hull", id).and_then(|e| e.text("weapon")).unwrap().to_string();
        let l = Loadout::factory(&cat, &weapon);
        assert_eq!(l.systems, want, "{id}: mounted");
        assert_eq!(l.owned, want, "{id}: owned, so they cost nothing");
        assert!((l.systems.len() as u32) < cat.slots || id != "apc", "the APC keeps two slots free");
        assert!(l.systems.iter().all(|s| cat.system(s).is_some_and(|d| d.active)), "{id}: all are worked by a key");
    }
}

#[test]
fn the_light_tank_aims_a_quarter_faster_and_is_spotted_a_quarter_slower_the_others_as_before() {
    let (cfg, content) = shipped();
    let tank_k = |c: &GameConfig| *c.ai.perception.notice_target_k.last().unwrap();
    let mut light = cfg.clone();
    hull::apply(&mut light, &content, "light").unwrap();
    assert!((light.gun.aim_time_s - cfg.gun.aim_time_s * 0.75).abs() < 1e-5);
    assert!((tank_k(&light) - tank_k(&cfg) * 0.75).abs() < 1e-5);
    for id in ["apc", "mbt"] {
        let mut c = cfg.clone();
        hull::apply(&mut c, &content, id).unwrap();
        assert_eq!((c.gun.aim_time_s, tank_k(&c)), (cfg.gun.aim_time_s, tank_k(&cfg)), "{id}");
    }
}

#[test]
fn the_mbt_still_two_seconds_takes_a_quarter_less_damage() {
    let (cfg, content) = shipped();
    let mbt = HullAbility::from_content(&content, "mbt");
    let mut b = Battle::new(&cfg.combat, 1);
    let hp = b.tank_hp;
    b.hull_aid = mbt.aid(Vec2::ZERO, 1.0);
    assert_eq!(b.hurt_tank(100.0), 100.0, "moving, or still under 2 s: all of it");
    b.hull_aid = mbt.aid(Vec2::ZERO, 2.5);
    assert_eq!(b.hurt_tank(100.0), 75.0);
    assert!((b.tank_hp - (hp - 175.0)).abs() < 1e-3);
    assert!(mbt.aid(Vec2::ZERO, 2.5).turret_k > 1.29, "and its turret turns 30% faster");
}

#[test]
fn our_men_near_the_apc_walk_a_quarter_faster_and_the_far_ones_as_before() {
    let (cfg, content) = shipped();
    let apc = HullAbility::from_content(&content, "apc");
    let aid = apc.aid(Vec2::new(2.5, 10.0), 0.0);
    let mut inf = Infantry {
        squads: [2.5, 40.0].iter().map(|&z| Squad::new(Side::Player, vec![Soldier::new(0, Vec2::new(2.5, z), 1.0, 0.0, 30.0)])).collect(),
        nav: NavGrid::flat(80, 1.0),
        selected: None,
        links: Default::default(),
    };
    for (i, z) in [2.5, 40.0].into_iter().enumerate() {
        let Infantry { squads, nav, .. } = &mut inf;
        let m = &mut squads[i].soldiers[0];
        m.hull_k = rustline::systems::hull_ability::within_k(aid.march, m.pos);
        m.go_to(nav, &cfg.pathing, Vec2::new(60.5, z));
    }
    for _ in 0..60 {
        inf.walk_all(&cfg.infantry, &cfg.role, &cfg.pathing, |_| 1.0, 1.0 / 60.0);
    }
    let went = |i: usize| inf.squads[i].soldiers[0].pos.x - 2.5;
    assert!((went(0) / went(1) - 1.25).abs() < 0.02, "near {} m, far {} m", went(0), went(1));
}

#[test]
fn the_blade_cuts_the_wall_ahead_of_the_nose_and_leaves_the_ground_and_the_wall_behind() {
    use rustline::{
        systems::blade::{cut_built, front_band},
        world::{
            VoxelMap,
            brickmap::VoxelWorld,
            damage::DamageProps,
            materials::{GroundIds, MaterialTable},
        },
    };
    // Arrange: 32 m of dirt 2 m deep; a brick wall 4 m high across z = 10..11 m, another across z = 20..21 m
    let (cfg, _) = shipped();
    let materials = MaterialTable::new(&cfg.material).unwrap();
    let ids = GroundIds::resolve(&materials).unwrap();
    let brick = materials.id_of("BRICK").unwrap();
    let vm = cfg.world.voxel_m;
    let n = (32.0 / vm) as i32;
    let mut world = VoxelWorld::new([n as usize, 64, n as usize], 20_000).unwrap();
    world.set_kinds(materials.kinds(ids.water));
    let (ground, top) = ((2.0 / vm) as i32, (6.0 / vm) as i32);
    for z in 0..n {
        for x in 0..n {
            let zm = z as f32 * vm;
            let wall = (10.0..11.0).contains(&zm) || (20.0..21.0).contains(&zm);
            for y in 0..if wall { top } else { ground } {
                world.set(x, y, z, if y < ground { ids.dirt } else { brick }, 0).unwrap();
            }
        }
    }
    world.commit(0);
    let props = DamageProps::new(&materials);
    let mut map = VoxelMap { world, voxel_m: vm, materials, ids, props, zones: Vec::new(), missing: Vec::new(), seed: 0, gen_ms: 0.0 };
    // Act: a hull at z = 7 facing +z, its nose at 9.5 m, cutting a band 1.2 m deep from 2.6 to 5.5 m
    let band = front_band(Vec2::new(16.0, 7.0), 0.0, 2.5, 1.5, 1.2, vm);
    let mut gone = Vec::new();
    let cut = cut_built(&mut map, &band, 2.6, 5.5, &mut gone);
    // Assert: brick went from the first wall only, over the band's width, between the two heights; dirt stayed
    let b = |x: f32, y: f32, z: f32| map.world.get((x / vm) as i32, (y / vm) as i32, (z / vm) as i32).0;
    assert!(cut > 0 && gone.iter().all(|(_, m)| *m == brick), "{cut} voxels");
    assert_eq!(b(16.0, 3.5, 10.2), 0, "the first wall is open before the nose");
    assert_eq!(b(16.0, 2.2, 10.2), brick, "under the cut, a step over the tracks, it stands");
    assert_eq!(b(16.0, 5.8, 10.2), brick, "over the blade's height it stands");
    assert_eq!(b(24.0, 3.5, 10.2), brick, "past the hull's side it stands");
    assert_eq!(b(16.0, 3.5, 20.2), brick, "the wall far ahead stands");
    assert_eq!(b(16.0, 1.0, 9.0), ids.dirt, "the ground stays");
}
