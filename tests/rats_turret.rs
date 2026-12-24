//! The Rats' automatic turret for the tank (design/ratti-nuove-unita.md §3): set down with a click on free ground
//! within `turret_reach_m` (30 m) of the tank, it stands `turret_s` (30 s) and fires on every foe it sees in its reach;
//! the raiders see it and can destroy it; back in 2 minutes. The numbers are the shipped ones.

use std::path::PathBuf;

use bevy::prelude::*;
use rustline::{
    config::GameConfig,
    content::data::{Content, load},
    systems::{
        active::ActiveRules,
        auto_turret::{TURRET_BASE, TurretRules, Turrets, free_spot},
        combat::{HullMark, Target},
        infantry::{Infantry, Side, Soldier, Squad},
        loadout::Catalog,
        pathing::NavGrid,
    },
};

const DT: f32 = 1.0 / 60.0;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn shipped() -> (GameConfig, Content) {
    (GameConfig::load(&root().join("config/game.toml")).expect("config/game.toml loads"), load(&root().join("data")).expect("data/ loads").0)
}

/// Raiders at `foes`, one of ours at (50, 45), on flat ground 100 m square.
fn field(foes: &[Vec2]) -> Infantry {
    let man = |p: Vec2| Soldier::new(0, p, 1.0, 0.0, 100.0);
    Infantry {
        squads: vec![Squad::new(Side::Player, vec![man(Vec2::new(50.0, 45.0))]), Squad::new(Side::Raider, foes.iter().map(|&p| man(p)).collect())],
        nav: NavGrid::flat(100, 1.0),
        selected: None,
        links: Default::default(),
    }
}

#[test]
fn the_turret_is_found_and_bought_as_the_other_systems_and_set_down_with_a_click_within_30_m() {
    // Arrange
    let (_, c) = shipped();

    // Act
    let cat = Catalog::from_content(&c, "light", "c75").expect("the catalog");
    let r = ActiveRules::from_content(&c);
    let t = TurretRules::from_content(&c);

    // Assert: decided by the director, 2026-12-23: 30 s, 2 minutes; within 30 m (approved proposal)
    let s = cat.system("auto_turret").expect("the automatic turret in the catalog");
    assert!(s.active && s.aim_click && s.aim_n == 1 && s.cost > 0, "{s:?}");
    assert_eq!(s.cd, 120.0);
    assert_eq!(s.name, "Torretta automatica");
    assert_eq!(r.reach("auto_turret"), 30.0);
    assert_eq!(t.life_s, 30.0);
    assert!(t.range_m > 0.0 && t.damage > 0.0 && t.rate_s > 0.0 && t.hp > 0.0, "{t:?}");
}

#[test]
fn it_goes_down_on_free_ground_only_the_nearest_free_spot_to_the_click() {
    // Arrange: a house 4 m square at the click
    let (cfg, _) = shipped();
    let mut nav = NavGrid::flat(100, 1.0);
    for x in 48..52 {
        for z in 48..52 {
            nav.top[x + 100 * z] = 6.0;
        }
    }

    // Act
    let open = free_spot(&nav, &cfg.pathing, Vec2::new(30.5, 30.5), 3.0);
    let near_house = free_spot(&nav, &cfg.pathing, Vec2::new(50.0, 50.0), 3.0);
    let deep_in = free_spot(&nav, &cfg.pathing, Vec2::new(50.0, 50.0), 1.0);

    // Assert
    assert!(open.is_some_and(|p| p.distance(Vec2::new(30.5, 30.5)) < 0.8), "{open:?}");
    let p = near_house.expect("a free spot beside the house");
    assert!(!(48.0..52.0).contains(&p.x) || !(48.0..52.0).contains(&p.y), "not on the roof: {p}");
    assert_eq!(deep_in, None, "no free ground near enough: refused");
}

#[test]
fn it_fires_on_the_nearest_foe_it_sees_in_reach_never_on_ours_nor_through_a_wall() {
    // Arrange
    let (cfg, c) = shipped();
    let r = TurretRules::from_content(&c);
    let mut tr = Turrets::default();
    let id = tr.deploy(Vec2::new(50.0, 50.0), 1.0, 0.0, &r);
    let far = Vec2::new(50.0, 50.0 + r.range_m + 5.0);
    let mut inf = field(&[Vec2::new(60.0, 50.0), Vec2::new(50.0, 58.0), far]);

    // Act: a few seconds of it, then a wall between it and the two in reach
    let mut rounds = Vec::new();
    let mut dice = 7;
    for _ in 0..240 {
        rounds.extend(tr.step(&r, &cfg.combat, &inf, &[], 0.0, DT, &mut dice));
    }
    for z in 0..100 {
        inf.nav.top[53 + 100 * z] = 4.0;
    }
    for x in 0..100 {
        inf.nav.top[x + 100 * 53] = 4.0;
    }
    let mut blocked = Vec::new();
    for _ in 0..240 {
        blocked.extend(tr.step(&r, &cfg.combat, &inf, &[], 4.0, DT, &mut dice));
    }

    // Assert
    assert!(id >= TURRET_BASE);
    assert!(!rounds.is_empty(), "it fires on its own");
    assert!(rounds.iter().all(|f| f.target == Target::Man(1, 1)), "the nearest raider, 8 m off; never ours nor the one past its reach");
    assert!(rounds.iter().all(|f| !f.faction), "its rounds are ours");
    assert!(blocked.is_empty(), "it does not fire through a wall");
}

#[test]
fn the_raiders_see_it_hurt_it_and_destroy_it_and_it_is_gone_when_its_time_ends() {
    // Arrange
    let (cfg, c) = shipped();
    let r = TurretRules::from_content(&c);
    let mut tr = Turrets::default();
    let a = tr.deploy(Vec2::new(20.0, 20.0), 1.0, 0.0, &r);
    let b = tr.deploy(Vec2::new(70.0, 70.0), 1.0, 0.0, &r);
    let inf = field(&[]);

    // Act
    let marks: Vec<u32> = tr.marks(&r).iter().map(|m: &HullMark| m.id).collect();
    tr.hit(a, r.hp * 2.0);
    let after: Vec<u32> = tr.marks(&r).iter().map(|m| m.id).collect();
    let wreck = tr.list.iter().any(|t| t.id == a && !t.alive());
    let _ = tr.step(&r, &cfg.combat, &inf, &[], r.life_s + 0.1, DT, &mut 1);
    let gone = tr.list.iter().find(|t| t.id == b).map(|t| t.alive());

    // Assert
    assert!(marks.contains(&a) && marks.contains(&b), "both are targets for the raiders");
    assert!(!after.contains(&a) && after.contains(&b), "the destroyed one is no target, its wreck stays a while");
    assert!(wreck, "a wreck");
    assert!(gone.is_none_or(|alive| !alive), "past its 30 s it is gone");
}

#[test]
fn the_jump_jets_click_reaches_their_own_range_not_the_rockets() {
    // Arrange
    let (_, c) = shipped();

    // Act
    let r = ActiveRules::from_content(&c);

    // Assert: the mech's landing point within system.jump_jets.range_m (50 m), the «clicca il punto entro N m» line too
    assert_eq!(r.reach("jump_jets"), 50.0);
    assert_ne!(r.reach("jump_jets"), r.reach("salvo"));
}

/// A weapon's number from data/base/weapons.toml.
fn weapon(c: &Content, id: &str, field: &str) -> f32 {
    c.entry("weapon", id).and_then(|e| e.num(field)).unwrap_or_else(|| panic!("weapon.{id}.{field}")) as f32
}

/// Seconds the turret stands under a band of three riflemen, a machine gunner and a rocketeer, all on it: the
/// bullets at their weapons' own accuracy and through its plates (`turret_bullet_k`), the rockets a direct hit each at
/// their own damage, the first at once and one every rocket interval after, a share `rocket_hits` of them hitting
/// (expected damage); `bands` such bands together.
fn stands_s(c: &Content, r: &TurretRules, bands: f32, rocket_hits: f32) -> f32 {
    let dps = |id: &str| weapon(c, id, "damage") / weapon(c, id, "interval_s") * weapon(c, id, "accuracy");
    let bullets = bands * (3.0 * dps("horde_r_rifle") + dps("horde_r_mg")) * r.bullet_k;
    let (rocket, every) = (weapon(c, "horde_rpg", "damage"), weapon(c, "horde_rpg", "interval_s"));
    let mut tr = Turrets::default();
    let id = tr.deploy(Vec2::ZERO, 0.0, 0.0, &r);
    let (mut t, mut next, mut owed) = (0.0, 0.0, 0.0);
    while t < 120.0 && tr.list.iter().any(|x| x.id == id && x.alive()) {
        if t >= next {
            owed += bands * rocket_hits;
            next += every;
        }
        // whole rockets only: a rocket hits or it does not
        while owed >= 1.0 - 1e-4 {
            tr.hit(id, rocket);
            owed -= 1.0;
        }
        tr.hit(id, bullets * DT);
        t += DT;
    }
    t
}

#[test]
fn it_takes_a_rocket_and_holds_most_of_its_30_s_against_one_band_but_four_bands_bring_it_down_sooner() {
    // Arrange
    let (_, c) = shipped();
    let r = TurretRules::from_content(&c);
    let rocket = weapon(&c, "horde_rpg", "damage");

    // Act
    let mut tr = Turrets::default();
    let id = tr.deploy(Vec2::ZERO, 0.0, 0.0, &r);
    tr.hit(id, rocket);
    let after_one = tr.list.iter().find(|x| x.id == id).map(|x| (x.alive(), x.hp));
    let one_band = stands_s(&c, &r, 1.0, 1.0);
    let one_band_half = stands_s(&c, &r, 1.0, 0.5);
    let four_bands = stands_s(&c, &r, 4.0, 0.5);

    // Assert (the coordinator, 2026-12-24: at least a rocket, most of its 30 s against one band, four bands sooner)
    assert!(after_one.is_some_and(|(alive, hp)| alive && hp >= rocket), "a direct rocket leaves it standing, a second too: {after_one:?}");
    assert!(one_band >= 10.0, "one band, every rocket on it: {one_band:.1} s");
    assert!(one_band_half >= 20.0, "one band, half its rockets on it: {one_band_half:.1} s");
    assert!(four_bands < 10.0 && four_bands < one_band_half / 2.0, "four bands bring it down far sooner: {four_bands:.1} s");
}
