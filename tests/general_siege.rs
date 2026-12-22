//! Step G6d of design/ia-generale.md (§3.1): the siege of a settlement played on its stage. Two bands of the Horde's
//! and a vehicle attack it; its militia defends it. The militia down, the settlement is the Horde's at once; the
//! attack broken or the settlement held, the siege is over, with the faction's thanks only if the tank was there.
//! The merchants' toll (design/fazioni.md §4.3) comes with it: paid, the next stage of the great road has no patrols in
//! more. The rules called alone, on the shipped values.

use std::path::PathBuf;

use rustline::{
    campaign::{
        catalog::Catalog,
        factobj::{FKind, Stage, hooks::TOLL_KEY, offers},
        factions::rep,
        ops::{Op, OpKind, TOLL_ROAD_KEY, TOLL_USED_KEY, carry_delay, toll_here, toll_stage},
        region::Camp,
        siege::{End, close, force, judge, won},
        territory::fac_str,
    },
    content::data::load,
};

/// The tests' campaign.
const SEED: u32 = 20_261_222;

fn catalog() -> Catalog {
    let content = load(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("data")).expect("data/ loads").0;
    Catalog::from_content(&content)
}

/// A campaign with a settlement of `f` one move ahead of the tank, besieged, the Horde's pressure at 3 and no
/// standing with anyone yet. Returns the sector too.
fn besieged(cat: &Catalog, f: &str) -> (Camp, usize) {
    let mut c = Camp::new(cat, SEED);
    let n = c.reachable()[0];
    (c.nodes[n].faction, c.nodes[n].st, c.nodes[n].orig) = (Some(f.into()), Some("crisi".into()), Some(f.into()));
    c.ops = vec![Op { kind: OpKind::Siege, node: n, left: 2, known: true, up: false }];
    (c.pressure, c.rep) = (3, Default::default());
    (c, n)
}

/// The shipped `campaign.<k>`.
fn r(cat: &Catalog, k: &str) -> f32 {
    cat.r(&format!("campaign.{k}")) as f32
}

#[test]
fn the_militia_down_the_settlement_falls_whatever_else_has_happened() {
    // Arrange
    let cat = catalog();
    let (brk, hold) = (r(&cat, "ops_siege_break"), r(&cat, "ops_siege_hold_s"));

    // Act / Assert
    for (lost, routed, held_s, came) in [(0.0, false, 0.0, false), (1.0, true, hold, true), (brk, false, hold + 1.0, true)] {
        assert_eq!(judge(lost, brk, routed, held_s, hold, false, came), Some(End::Fallen), "lost {lost}, routed {routed}, {held_s} s, came {came}");
    }
}

#[test]
fn the_attack_broken_or_the_settlement_held_ends_the_siege_with_thanks_only_if_the_tank_came() {
    // Arrange
    let cat = catalog();
    let (brk, hold) = (r(&cat, "ops_siege_break"), r(&cat, "ops_siege_hold_s"));
    assert_eq!((brk, hold), (0.6, 150.0), "the shipped rules: 60% of the attackers down, 150 s held");

    // Act / Assert
    // its men down to the break
    assert_eq!(judge(brk, brk, false, 10.0, hold, true, true), Some(End::Broken));
    assert_eq!(judge(brk, brk, false, 10.0, hold, true, false), Some(End::Held));
    // all its bands routed
    assert_eq!(judge(0.2, brk, true, 10.0, hold, true, true), Some(End::Broken));
    // the settlement held long enough
    assert_eq!(judge(0.0, brk, false, hold, hold, true, false), Some(End::Held));
    // none of these yet: it goes on
    assert_eq!(judge(brk - 0.01, brk, false, hold - 0.1, hold, true, true), None);
}

#[test]
fn a_siege_broken_with_the_tank_frees_the_settlement_thanks_the_tank_and_eases_the_horde() {
    // Arrange
    let cat = catalog();
    let (mut c, n) = besieged(&cat, "coloni");
    let mut lines = Vec::new();

    // Act
    let f = close(&cat, &mut c, n, End::Broken, &mut lines);

    // Assert
    assert_eq!(f.as_deref(), Some("coloni"));
    assert!(c.ops.is_empty() && c.pressure == 2, "off the list, pressure a point down");
    assert_eq!(c.nodes[n].st.as_deref(), Some("tranquillo"));
    assert_eq!(rep(&c, "coloni"), cat.r("factions.siege_rep") as i32, "the faction's thanks");
}

#[test]
fn a_siege_the_militia_holds_alone_is_over_without_thanks() {
    // Arrange
    let cat = catalog();
    let (mut c, n) = besieged(&cat, "ratti");
    let mut lines = Vec::new();

    // Act
    let f = close(&cat, &mut c, n, End::Held, &mut lines);

    // Assert
    assert_eq!(f.as_deref(), Some("ratti"));
    assert!(c.ops.is_empty() && c.pressure == 2, "off the list, pressure a point down");
    assert_eq!(c.nodes[n].st.as_deref(), Some("tranquillo"));
    assert_eq!(rep(&c, "ratti"), 0, "no thanks: the tank was not there");
    assert!(lines.is_empty(), "nothing for the radio of the standing");
}

#[test]
fn a_settlement_fallen_on_its_stage_is_the_hordes_at_once_as_at_the_sieges_end_on_the_map() {
    // Arrange
    let cat = catalog();
    let (mut c, n) = besieged(&cat, "disertori");
    let str0 = fac_str(&c, "disertori");
    let mut lines = Vec::new();

    // Act
    let f = close(&cat, &mut c, n, End::Fallen, &mut lines);

    // Assert
    assert_eq!(f.as_deref(), Some("disertori"));
    assert!(c.ops.is_empty(), "the siege is done");
    assert_eq!(c.pressure, 4, "the pressure a point up, as for an operation at its end");
    assert_eq!(c.nodes[n].st.as_deref(), Some("occupato"));
    assert_eq!(fac_str(&c, "disertori"), str0 - 1, "the faction a point weaker");
}

#[test]
fn the_pressure_stays_under_its_cap_and_nothing_is_closed_where_there_is_no_siege() {
    // Arrange
    let cat = catalog();
    let top = cat.r("campaign.ops_pressure_max").round() as u8;
    let (mut c, n) = besieged(&cat, "coloni");
    c.pressure = top;
    let (mut none, m) = besieged(&cat, "coloni");
    none.ops.clear();
    let mut lines = Vec::new();

    // Act
    won(&cat, &mut c, n);
    let nothing = close(&cat, &mut none, m, End::Fallen, &mut lines);
    let nothing_held = close(&cat, &mut none, m, End::Held, &mut lines);

    // Assert
    assert_eq!(c.pressure, top, "never past ops_pressure_max");
    assert_eq!((nothing, nothing_held), (None, None), "no siege there");
    assert_eq!((none.pressure, none.nodes[m].st.as_deref()), (3, Some("crisi")), "nothing changed");
}

#[test]
fn the_attack_grows_with_the_column_and_brings_a_heavier_vehicle_further_on() {
    // Arrange
    let cat = catalog();

    // Act
    let first = force(&cat, 0);
    let mid = force(&cat, 2);
    let late = force(&cat, 4);

    // Assert
    assert_eq!(first, (4, 1, "buggy"), "two bands of 4 and a buggy at the start");
    assert_eq!(mid, (5, 2, "buggy"));
    assert_eq!(late, (6, 3, "r_tank"), "a scrap tank from tier 3");
}

#[test]
fn the_merchants_toll_waits_for_the_next_stage_of_the_great_road_and_is_spent_there() {
    // Arrange
    let cat = catalog();
    let mut c = Camp::new(&cat, SEED);
    let road = c.nodes.iter().position(|n| n.road && n.id != 0 && !n.fin).expect("the great road");
    let off = c.nodes.iter().position(|n| !n.road && !n.fin).expect("a sector off the road");
    c.q.insert(TOLL_KEY.into(), 1);

    // Act / Assert
    // the stage of the deal is left: the toll waits
    carry_delay(&cat, &mut c, 0.0);
    assert_eq!((c.q.get(TOLL_KEY), c.q.get(TOLL_ROAD_KEY).copied()), (None, Some(1)), "the deal's mark is armed for the road");
    // a stage off the great road: the patrols in more stay, and so does the toll
    assert!(!toll_here(&mut c, off));
    assert_eq!(c.q.get(TOLL_ROAD_KEY).copied(), Some(1), "still waiting");
    carry_delay(&cat, &mut c, 0.0);
    assert_eq!(c.q.get(TOLL_ROAD_KEY).copied(), Some(1), "a stage left off the road does not spend it");
    // the next stage of the great road: no patrols in more, once
    assert!(toll_here(&mut c, road));
    assert!(!toll_here(&mut c, road), "spent");
}

#[test]
fn with_no_toll_paid_the_great_road_keeps_its_patrols_in_more() {
    // Arrange
    let cat = catalog();
    let mut c = Camp::new(&cat, SEED);
    let road = c.nodes.iter().position(|n| n.road && n.id != 0 && !n.fin).expect("the great road");

    // Act
    carry_delay(&cat, &mut c, 0.0);

    // Assert
    assert!(!toll_here(&mut c, road), "no toll, no change");
}

#[test]
fn a_settlement_under_siege_offers_no_raid_on_it_the_siege_is_that_attack() {
    // Arrange
    let cat = catalog();
    let home = Stage { holder: Some("coloni".into()), settled: true, roll: 1.0, ..Stage::default() };
    let besieged = Stage { siege: true, ..home.clone() };
    let raid = |s: &Stage| offers(&cat, s).iter().any(|(k, _)| *k == FKind::Raid);

    // Act / Assert
    assert!(raid(&home), "the Free Peoples' village offers its raid");
    assert!(!raid(&besieged), "under siege the Horde attacks it already: no raid on top");
}

#[test]
fn the_merchants_toll_waits_for_a_stage_of_the_great_road_with_patrols_in_more_and_is_spent_as_it_is_left() {
    // Arrange: two stages of the great road ahead, the Horde's front reinforced on the second, the toll waiting
    let cat = catalog();
    let mut c = Camp::new(&cat, SEED);
    let road: Vec<usize> = (0..c.nodes.len()).filter(|&i| c.nodes[i].road && c.nodes[i].id != 0 && !c.nodes[i].fin).collect();
    let (calm, held) = (road[0], road[1]);
    c.ops = vec![Op { kind: OpKind::Reinforce, node: held, left: 0, known: true, up: true }];
    c.q.insert(TOLL_ROAD_KEY.into(), 1);
    let k = 0.4;

    // Act / Assert
    // a stage of the great road with no patrols in more: nothing to take off, the toll is not wasted on it
    assert!(!toll_stage(&cat, &mut c, calm, k));
    carry_delay(&cat, &mut c, 0.0);
    assert_eq!(c.q.get(TOLL_ROAD_KEY).copied(), Some(1), "it waits for one with patrols in more");
    // the reinforced stage: its patrols in more are off
    assert!(toll_stage(&cat, &mut c, held, k));
    // the same stage resumed from the save: still off, the toll not spent while it is played
    assert!(toll_stage(&cat, &mut c, held, k), "a stage resumed keeps it");
    assert_eq!(c.q.get(TOLL_ROAD_KEY).copied(), Some(1));
    // the stage left: spent
    carry_delay(&cat, &mut c, 0.0);
    assert_eq!((c.q.get(TOLL_ROAD_KEY), c.q.get(TOLL_USED_KEY)), (None, None), "spent as the stage is left");
    assert!(!toll_stage(&cat, &mut c, held, k), "once");
}
