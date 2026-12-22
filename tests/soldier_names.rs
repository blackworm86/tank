//! Our soldiers' names (the expanded card, design/interfaccia-v01.md; src/systems/names.rs): an old save's men, with
//! no name, get one on the field by their portrait; the name crosses in the save and is the same in the next sector.

use std::path::PathBuf;

use bevy::prelude::*;
use rustline::{
    campaign::{
        catalog::Catalog,
        run::{Carry, CarryMan, CarrySquad, SectorResult, carry_out},
        squads::face_of,
    },
    content::data::{Content, load},
    systems::{
        infantry::{Infantry, Side, Soldier, Squad},
        names::{NameLists, TakenNames, female, name_our_men},
        pathing::NavGrid,
    },
};

fn content() -> Content {
    load(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("data")).expect("data/ loads").0
}

/// The field of a sector: carry `c`'s men come down with their faces and their names, as place_squads gives them.
fn field(c: &Carry, sector: u32) -> Infantry {
    let squads = c
        .squads
        .iter()
        .enumerate()
        .map(|(s, q)| {
            let men = q
                .mem
                .iter()
                .enumerate()
                .map(|(k, m)| {
                    let mut x = Soldier::new(0, Vec2::new(2.0 + k as f32, 2.0 + s as f32), 0.0, 0.0, 30.0);
                    x.face = face_of(m, sector, s, k);
                    x.name = m.name.clone();
                    x
                })
                .collect();
            Squad::new(Side::Player, men)
        })
        .collect();
    Infantry { squads, nav: NavGrid::flat(12, 1.0), selected: None, links: Default::default() }
}

/// A few frames of the naming on field `inf`, the campaign's names `taken` apart.
fn play(inf: Infantry, content: &Content, taken: Vec<String>) -> Infantry {
    let mut w = World::new();
    w.insert_resource(content.clone());
    w.insert_resource(TakenNames(taken));
    w.insert_resource(inf);
    let mut frame = Schedule::default();
    frame.add_systems(name_our_men);
    for _ in 0..3 {
        frame.run(&mut w);
    }
    w.remove_resource::<Infantry>().expect("the field")
}

#[test]
fn an_old_saves_men_are_named_by_their_portraits_and_keep_the_name_in_the_save() {
    // Arrange: an old save, written before the names: three squads, every man's name empty
    let content = content();
    let cat = Catalog::from_content(&content);
    let man = |kind: &str| CarryMan { kind: kind.into(), rank: 1, xp: 5.0, hp: 1.0, name: String::new(), face: 0, stay: false };
    let old = Carry {
        squads: (0..3).map(|_| CarrySquad { name: "Squadra".into(), slots: vec!["rifle".into(); 4], mem: (0..4).map(|_| man("rifle")).collect(), ..CarrySquad::default() }).collect(),
        ..Carry::fresh(&cat)
    };
    let old: Carry = toml::from_str(&toml::to_string(&old).expect("written")).expect("an old save loads");

    // Act: the sector names them; at its end every man comes along and the carry crosses in the save
    let inf = play(field(&old, 2), &content, vec![]);
    let names: Vec<String> = inf.squads.iter().flat_map(|q| &q.soldiers).map(|x| x.name.clone()).collect();
    let out = inf.squads.iter().map(|q| ("Squadra".to_owned(), false, q.soldiers.iter().map(|x| (true, true, CarryMan::of_soldier("rifle".into(), x))).collect(), 0)).collect();
    let carry = carry_out(&cat, &old, &SectorResult { tank_max: 300.0, tank_hp: 300.0, squads: out, ..SectorResult::default() });
    let carry: Carry = toml::from_str(&toml::to_string(&carry).expect("the carry is written")).expect("and read back");
    let taken: Vec<String> = carry.squads.iter().flat_map(|q| &q.mem).map(|m| m.name.clone()).collect();
    let next = play(field(&carry, 3), &content, taken.clone());

    // Assert: twelve names, no first name and no surname twice, each by the sex of the portrait; the same in the save
    // and in the next sector
    assert_eq!(names.len(), 12);
    let lists = NameLists::from_content(&content);
    for (x, n) in inf.squads.iter().flat_map(|q| &q.soldiers).zip(&names) {
        let (first, _) = n.split_once(' ').expect("a first name and a surname");
        let pool = if female(x.face) { &lists.female } else { &lists.male };
        assert!(pool.iter().any(|p| p == first), "{n}: the first name is not of the portrait's sex");
    }
    for (i, a) in names.iter().enumerate() {
        for b in &names[i + 1..] {
            let (af, al) = a.split_once(' ').unwrap();
            let (bf, bl) = b.split_once(' ').unwrap();
            assert!(af != bf && al != bl, "{a} and {b} share a name");
        }
    }
    assert_eq!(taken, names, "the save holds the names");
    let again: Vec<String> = next.squads.iter().flat_map(|q| &q.soldiers).map(|x| x.name.clone()).collect();
    assert_eq!(again, names, "the next sector, the same names");
}

#[test]
fn a_new_man_beside_named_ones_takes_a_name_of_his_own_and_the_raiders_none() {
    // Arrange: a squad of ours, three named and a new man, and a band of raiders
    let content = content();
    let mut ours: Vec<Soldier> = (0..4)
        .map(|k| {
            let mut x = Soldier::new(0, Vec2::new(k as f32, 0.0), 0.0, 0.0, 30.0);
            x.face = 1000 + k;
            x
        })
        .collect();
    for (x, n) in ours.iter_mut().zip(["Mira Okafor", "Ivo Brandt", "Teo Ferri"]) {
        x.name = n.into();
    }
    let raiders = (0..3).map(|k| Soldier::new(0, Vec2::new(k as f32, 5.0), 0.0, 0.0, 30.0)).collect();
    let inf = Infantry { squads: vec![Squad::new(Side::Player, ours), Squad::new(Side::Raider, raiders)], nav: NavGrid::flat(12, 1.0), selected: None, links: Default::default() };

    // Act
    let inf = play(inf, &content, vec!["Nadia Novak".into()]);

    // Assert
    let new = &inf.squads[0].soldiers[3].name;
    let (f, l) = new.split_once(' ').expect("named");
    for t in ["Mira Okafor", "Ivo Brandt", "Teo Ferri", "Nadia Novak"] {
        let (tf, tl) = t.split_once(' ').unwrap();
        assert!(f != tf && l != tl, "{new} repeats {t}");
    }
    assert_eq!(inf.squads[0].soldiers[0].name, "Mira Okafor", "a name once given stays");
    assert!(inf.squads[1].soldiers.iter().all(|x| x.name.is_empty()), "the raiders have no names");
}
