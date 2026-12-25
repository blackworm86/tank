//! The Desert Rats' super specialists on a stage (design/ratti-nuove-unita.md §2; `campaign::rats_men`): how often they
//! come and never beside a hull, where the hostile operative waits, how they stand toward us and an ally keeps by our
//! tank. The rules called alone, on the shipped values.

use std::path::PathBuf;

use bevy::prelude::*;
use rustline::{
    campaign::{
        catalog::Catalog,
        encounters::{Stance, take_stance},
        gifts::KINDS,
        rats_men::{Fields, fields, follow, perch, put},
    },
    config::GameConfig,
    content::data::{Content, load},
    horde::rats::RatsRules,
    systems::{
        ai::Post,
        combat::Battle,
        infantry::{Infantry, Side},
        pathing::NavGrid,
    },
    world::generate_map,
};

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn content() -> Content {
    load(&root().join("data")).expect("data/ loads").0
}

fn config() -> GameConfig {
    GameConfig::load(&root().join("config/game.toml")).expect("config/game.toml loads")
}

#[test]
fn a_specialist_comes_in_a_hulls_place_as_often_as_his_share_says() {
    // Arrange
    let c = content();
    let (cat, r) = (Catalog::from_content(&c), RatsRules::from_content(&c));
    let share = cat.r("factions.specialist_share");
    let n = 4000u32;
    let count = |stage: u32, rats: bool| (0..n).map(|s| fields(&r, share, stage, rats, s.wrapping_mul(0x9e37_79b9))).fold((0u32, 0u32, [0u32; 2]), |mut a, f| {
        match f {
            Fields::Hull => a.0 += 1,
            Fields::Nobody => a.1 += 1,
            Fields::Man(k) => a.2[usize::from(k == KINDS[1])] += 1,
        }
        a
    });

    // Act: a sector of theirs, one of anybody's late and early
    let (hull, _, men) = count(3, true);
    let (_, _, late) = count(r.stage_min, false);
    let (_, _, early) = count(r.stage_min - 1, false);

    // Assert
    let k = |x: u32| f64::from(x) / f64::from(n);
    assert!((k(hull) - (1.0 - share)).abs() < 0.03, "{} of the stages left to the hulls' rule", k(hull));
    let want = share * f64::from(r.chance_rats);
    assert!((k(men[0] + men[1]) - want).abs() < 0.02, "{} specialists, {want} wanted", k(men[0] + men[1]));
    assert!(men[0] > 0 && men[1] > 0 && (k(men[0]) - k(men[1])).abs() < 0.03, "{men:?}: both kinds alike");
    assert!((k(late[0] + late[1]) - share * f64::from(r.chance)).abs() < 0.02, "{late:?}");
    assert_eq!(early, [0, 0], "too early out of their sectors");
}

#[test]
fn the_operative_waits_on_the_high_ground_that_sees_the_road() {
    // Arrange: a road up flat ground, a rise of 6 m to its right about its middle, a higher one out of reach
    let cfg = config();
    let mut nav = NavGrid::flat(200, 1.0);
    let y0 = nav.top[0];
    let rise = |nav: &mut NavGrid, (cx, cz): (f32, f32), r: f32, h: f32| {
        for z in 0..200 {
            for x in 0..200 {
                let far = Vec2::new(x as f32 + 0.5 - cx, z as f32 + 0.5 - cz).length();
                let i = nav.idx_of(IVec2::new(x, z));
                nav.top[i] = nav.top[i].max(y0 + (h * (1.0 - far / r) * 2.0).clamp(0.0, h));
            }
        }
    };
    let road: Vec<Vec2> = (0..160).map(|k| Vec2::new(100.5, 20.5 + k as f32)).collect();
    let flat = perch(&nav, &cfg.pathing, &road, cfg.combat.eye_m, 40.0).expect("a place on flat ground");
    rise(&mut nav, (122.0, 115.0), 16.0, 6.0);
    rise(&mut nav, (180.0, 115.0), 16.0, 12.0);

    // Act
    let (at, y) = perch(&nav, &cfg.pathing, &road, cfg.combat.eye_m, 40.0).expect("a place");

    // Assert
    assert!((flat.0.x - 100.5).abs() > 30.0, "on flat ground far off the road: {}", flat.0);
    assert!(at.distance(Vec2::new(122.0, 115.0)) < 16.0 && y - y0 > 4.0, "on the rise: {at}, {} m up", y - y0);
}

#[test]
fn hostile_they_are_a_band_against_us_and_friendly_a_ward_of_ours() {
    // Arrange
    let (cfg, cat) = (config(), Catalog::from_content(&content()));
    let map = generate_map(&cfg, 7).expect("the map generates");
    let nav = NavGrid::from_map(&map, &cfg.pathing);
    let mid = Vec2::splat(map.side_m() * 0.5);
    let mates = cat.r("factions.armour_mates") as usize;
    for (kind, men) in [(KINDS[0], 1 + mates), (KINDS[1], 1)] {
        let mut inf = Infantry { squads: Vec::new(), nav: nav.clone(), selected: None, links: Default::default() };
        let mut b = Battle::new(&cfg.combat, 7);

        // Act
        let foe = put(&cfg, &cat, &map, &mut inf, &mut b, kind, Stance::Hostile, mid, mates).expect("a foe");
        let ally = put(&cfg, &cat, &map, &mut inf, &mut b, kind, Stance::Friend, mid, mates).expect("an ally");

        // Assert
        let (f, a) = (&inf.squads[foe], &inf.squads[ally]);
        assert_eq!((f.side, f.ward, f.soldiers.len()), (Side::Raider, false, men), "{kind}");
        assert_eq!((a.side, a.ward, a.ally, a.num, a.soldiers.len()), (Side::Player, true, true, 0, men), "{kind}: with us, not ours to command");
        for q in [f, a] {
            let m = &q.soldiers[0];
            assert_eq!((cfg.role[m.role].id.as_str(), m.job.rank, q.faction.as_deref()), (kind, 1, Some("ratti")));
            assert!(q.soldiers[1..].iter().all(|m| cfg.role[m.role].id == "scout"));
        }
        assert_eq!(b.bands.len(), 1, "a band for the foe alone");
        assert_eq!(b.bands[0].post, Post::Camp, "a post of its own, none of the Horde's general's");
        assert_eq!(b.bands[0].homes, f.soldiers.iter().map(|m| m.pos).collect::<Vec<_>>());
        assert_eq!(b.bands[0].ordered, kind == KINDS[1], "the operative does not leave it for a chase");
        // turned hostile in the stage, the ally turns
        assert!(take_stance(&cfg.ai, &mut inf, &mut b, ally, Stance::Hostile).is_some());
        assert_eq!(inf.squads[ally].side, Side::Raider);
    }
}

#[test]
fn an_ally_comes_back_to_the_tank_once_it_is_far() {
    let tank = Vec2::new(50.0, 50.0);
    assert_eq!(follow(Vec2::new(60.0, 50.0), tank, 0.0, 14.0, 26.0), None);
    let to = follow(Vec2::new(90.0, 50.0), tank, 0.0, 14.0, 26.0).expect("far");
    assert!(to.y < tank.y && to.distance(tank) < 14.0, "behind the tank, near it: {to}");
}
