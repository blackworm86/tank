//! Step G6c of design/ia-generale.md (§3.1), its fourth part: the convoy of supplies. On its stage it is the same
//! truck and escort as the convoy of prisoners (tests/general_convoy.rs). At its end the Horde's waves carry
//! `ops_supply_rpg` more rockets on the next `ops_supply_stages` stages; taken, its cargo is the merchants'
//! (design/fazioni.md §4.1 «Il carico rubato»): their friends give it back for the ransom, the others keep it, its
//! scrap and its rounds, and the merchants think the worse of them. The rules called alone, on the shipped values.

use std::path::PathBuf;

use rustline::{
    campaign::{
        catalog::Catalog,
        convoy::{self, End},
        factions::rep,
        ops::{self, Op, OpKind},
        region::Camp,
    },
    content::data::load,
};

/// The tests' campaign.
const SEED: u32 = 20_261_222;
/// The merchants.
const MERCHANTS: &str = "mercanti";

fn catalog() -> Catalog {
    let content = load(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("data")).expect("data/ loads").0;
    Catalog::from_content(&content)
}

/// A campaign and a sector one move ahead of the tank.
fn region(cat: &Catalog) -> (Camp, usize) {
    let c = Camp::new(cat, SEED);
    let here = c.reachable()[0];
    (c, here)
}

/// An operation `kind` on sector `node`, `left` moves from its end.
fn op(kind: OpKind, node: usize, left: u32) -> Op {
    Op { kind, node, left, known: false, up: left == 0 }
}

#[test]
fn the_supplies_arrived_give_the_waves_more_rockets_on_the_next_stages_and_the_prisoners_do_not() {
    // Arrange
    let cat = catalog();
    let stages = cat.r("campaign.ops_supply_stages").round() as i32;
    assert_eq!(stages, 2, "the shipped rule: two stages");
    let (mut c, here) = region(&cat);
    let (mut p, _) = region(&cat);
    c.ops = vec![op(OpKind::Supply, here, 1)];
    p.ops = vec![op(OpKind::Prisoners, here, 1)];

    // Act
    ops::advance(&mut c, &cat);
    ops::advance(&mut p, &cat);

    // Assert
    assert_eq!(c.q.get(ops::SUPPLY_KEY).copied(), Some(stages), "the supplies arrived: marked for {stages} stages");
    assert_eq!(p.q.get(ops::SUPPLY_KEY), None, "the prisoners gone bring no rockets");
}

#[test]
fn the_waves_carry_a_fifth_more_rockets_while_the_supplies_last() {
    // Arrange
    let cat = catalog();
    let base = cat.r("horde.hunter_rpg") as f32;
    let more = cat.r("campaign.ops_supply_rpg") as f32;
    assert!((more - 0.2).abs() < 1e-6, "the shipped rule: 20% more");
    let (mut c, _) = region(&cat);

    // Act, assert
    assert!((ops::rocket_share(&cat, &c) - base).abs() < 1e-6, "no supplies: the hunters' own share");
    c.q.insert(ops::SUPPLY_KEY.into(), 2);
    assert!((ops::rocket_share(&cat, &c) - base * (1.0 + more)).abs() < 1e-6, "the supplies: a fifth more");
}

#[test]
fn each_stage_left_spends_a_stage_of_the_supplies() {
    // Arrange
    let cat = catalog();
    let (mut c, _) = region(&cat);
    c.q.insert(ops::SUPPLY_KEY.into(), 2);

    // Act, assert
    ops::carry_delay(&cat, &mut c, 0.0);
    assert_eq!(c.q.get(ops::SUPPLY_KEY).copied(), Some(1), "one stage left");
    ops::carry_delay(&cat, &mut c, 0.0);
    assert_eq!(c.q.get(ops::SUPPLY_KEY), None, "spent");
}

#[test]
fn the_convoy_of_supplies_taken_or_destroyed_is_stopped_and_eases_the_horde() {
    // Arrange
    let cat = catalog();
    for (end, stopped) in [(End::Taken { surprised: true }, true), (End::Destroyed, true), (End::Escaped, false)] {
        let (mut c, here) = region(&cat);
        c.ops = vec![op(OpKind::Supply, here, 2)];
        c.pressure = 2;

        // Act
        let got = convoy::convoy_end(&cat, &mut c, here, end, &mut Vec::new());

        // Assert
        assert_eq!(got, stopped.then_some(OpKind::Supply), "{end:?}");
        assert_eq!(c.pressure, if stopped { 1 } else { 2 }, "{end:?}: the pressure");
        assert!(c.q.get(ops::SUPPLY_KEY).is_none(), "{end:?}: no rockets for the Horde");
    }
}

#[test]
fn the_merchants_friends_give_their_cargo_back_for_the_ransom() {
    // Arrange
    let cat = catalog();
    let (mut c, _) = region(&cat);
    let friend = cat.r("factions.rep_friend").round() as i32;
    c.rep.insert(MERCHANTS.into(), friend);
    let ransom = cat.r("factions.cargo_ransom").round() as i64;
    let up = cat.r("factions.cargo_rep").round() as i32;

    // Act
    let got = convoy::supply_taken(&cat, &mut c, &mut Vec::new());

    // Assert
    assert_eq!(got, convoy::Cargo { scrap: ransom, rounds: false, back: true }, "given back: the ransom, no rounds");
    assert_eq!(rep(&c, MERCHANTS), friend + up, "the merchants the more grateful");
}

#[test]
fn the_others_keep_the_cargo_its_scrap_and_rounds_and_the_merchants_think_the_worse_of_them() {
    // Arrange
    let cat = catalog();
    let (mut c, _) = region(&cat);
    c.rep.insert(MERCHANTS.into(), 0);
    let keep = cat.r("factions.cargo_keep_scrap").round() as i64;
    let down = cat.r("factions.cargo_keep_rep").round() as i32;
    assert!(down < 0, "the shipped rule costs standing");

    // Act
    let got = convoy::supply_taken(&cat, &mut c, &mut Vec::new());

    // Assert
    assert_eq!(got, convoy::Cargo { scrap: keep, rounds: true, back: false }, "kept: its scrap and its rounds");
    assert_eq!(rep(&c, MERCHANTS), down, "the merchants think the worse of us");
}
