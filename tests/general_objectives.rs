//! Step G5b of design/ia-generale.md (§4.2): the stage's unlockable objectives. They are picked among what the stage
//! has, the rarest kinds first and no two too near each other; each is hidden, a rumour or found, and done once it
//! is over; what the player does unlocks them. The rules called alone, on the shipped `campaign.obj_*` values.

use std::path::PathBuf;

use bevy::prelude::*;
use rustline::{
    campaign::{
        catalog::Catalog,
        dice::Dice,
        hidden::{Hid, HiddenObjs, Kind, State, count},
    },
    content::data::load,
};

/// The spots of the tests' stage.
const BASE: Vec2 = Vec2::new(150.0, 150.0);
const DEPOT: Vec2 = Vec2::new(60.0, 40.0);
const CACHE: Vec2 = Vec2::new(40.0, 160.0);
const CAMP: Vec2 = Vec2::new(100.0, 90.0);

fn catalog() -> Catalog {
    let content = load(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("data")).expect("data/ loads").0;
    Catalog::from_content(&content)
}

/// A base with its prison, radio post and depot all in its yard, a depot of its own, a cache, a camp: in the order
/// the sector lists them (the camps first).
fn candidates() -> Vec<Hid> {
    vec![
        Hid::new(Kind::Camp, CAMP, "Il campo Lupo", "rottami e colpi", 1),
        Hid::new(Kind::Base, BASE, "La base Corvo", "60 rottami", 0),
        Hid::new(Kind::Prison, BASE + Vec2::new(0.0, -7.0), "Prigionieri dell'Orda", "due reclute e uno specialista", 0),
        Hid::new(Kind::Depot, BASE + Vec2::new(8.0, -3.0), "Deposito dell'Orda", "rottami e colpi", 3),
        Hid::new(Kind::Depot, DEPOT, "Deposito dell'Orda", "rottami e colpi", 4),
        Hid::new(Kind::Radio, BASE, "Posto radio dell'Orda", "il generale zittito", 0),
        Hid::new(Kind::Cache, CACHE, "Deposito nascosto", "colpi per il carro", 0),
    ]
}

/// The stage's objectives picked with the shipped values: `n` of them.
fn picked(n: usize) -> HiddenObjs {
    let cat = catalog();
    HiddenObjs::pick(candidates(), n, cat.r("campaign.obj_apart_m") as f32, cat.r("campaign.obj_zone_m") as f32, &mut Dice::new(7))
}

fn kinds(h: &HiddenObjs) -> Vec<Kind> {
    h.list.iter().map(|x| x.kind).collect()
}

fn index(h: &HiddenObjs, kind: Kind) -> usize {
    h.list.iter().position(|x| x.kind == kind).unwrap_or_else(|| panic!("no {kind:?} among {:?}", kinds(h)))
}

#[test]
fn a_sector_has_more_unlockable_objectives_the_higher_its_tier() {
    let cat = catalog();
    assert_eq!([count(&cat, 1), count(&cat, 2), count(&cat, 3)], [2, 3, 4]);
    assert_eq!(count(&cat, 9), count(&cat, 3), "a tier past the third counts as the third");
}

#[test]
fn the_objectives_are_the_rarest_kinds_first_and_no_two_in_one_spot() {
    // Act: four of seven candidates, four of which stand in the base's yard
    let h = picked(4);

    // Assert: the base stands for its yard (its prison, depot and radio post are within `obj_apart_m` of it); then
    // the other depot, the cache, and the camp last
    assert_eq!(kinds(&h), [Kind::Base, Kind::Depot, Kind::Cache, Kind::Camp]);
    assert_eq!(h.list[1].at, DEPOT, "the depot away from the base, not the one in its yard");
    assert!(h.ready && h.list.iter().all(|x| x.state == State::Hidden));
    // fewer asked for: the first of that order
    assert_eq!(kinds(&picked(2)), [Kind::Base, Kind::Depot]);
    // more asked for than the stage has apart: no filling with what stands in one spot
    assert_eq!(picked(7).list.len(), 4);
}

#[test]
fn a_rumours_zone_holds_the_objective_but_is_not_centred_on_it() {
    let cat = catalog();
    let zone = cat.r("campaign.obj_zone_m") as f32;
    let h = picked(4);

    for x in &h.list {
        let off = x.zone.distance(x.at);
        assert!(off <= zone * 0.5, "{:?}: the spot {off:.1} m from the zone's middle, outside a zone {zone} m wide", x.kind);
    }
    assert!(h.list.iter().any(|x| x.zone.distance(x.at) > 1.0), "every zone on its spot: the «?» points at them");
}

#[test]
fn an_objective_goes_from_hidden_to_rumour_to_found_and_never_back() {
    let mut h = picked(4);

    assert!(h.rumour(0) && h.list[0].state == State::Rumour);
    assert!(!h.rumour(0), "a rumour already");
    assert!(h.find(0) && h.list[0].state == State::Found);
    assert!(!h.rumour(0) && h.list[0].state == State::Found, "found stays found");
    assert!(h.find(1) && h.list[1].state == State::Found, "found straight from hidden");
    h.done(0);
    assert!(!h.find(0) && !h.rumour(0) && h.list[0].state == State::Done, "done stays done");
}

#[test]
fn what_one_of_ours_sees_is_found() {
    let mut h = picked(4);

    let new = h.see(|p| p.distance(DEPOT) < 1.0);

    assert_eq!(new, vec![index(&h, Kind::Depot)]);
    assert_eq!(h.list.iter().filter(|x| x.state == State::Found).count(), 1);
    assert!(h.see(|p| p.distance(DEPOT) < 1.0).is_empty(), "found once");
}

#[test]
fn a_report_heard_near_an_objective_is_a_rumour_and_an_exact_one_finds_it() {
    let cat = catalog();
    let hear = cat.r("campaign.obj_hear_m") as f32;
    let (mut h, depot, cache) = (picked(4), 1, 2);

    // a report 30 m wide whose circle holds the depot: a rumour with the first radio
    assert_eq!(h.heard(DEPOT + Vec2::new(25.0, 0.0), 30.0, hear, false), Some((depot, false)));
    assert_eq!(h.list[depot].state, State::Rumour);
    // the same heard again changes nothing
    assert_eq!(h.heard(DEPOT + Vec2::new(25.0, 0.0), 30.0, hear, false), None);
    // the better radio finds what it hears of
    assert_eq!(h.heard(DEPOT + Vec2::new(25.0, 0.0), 30.0, hear, true), Some((depot, true)));
    // an exact report (a prisoner's word) finds it, within `obj_hear_m` of the place named
    assert_eq!(h.heard(CACHE + Vec2::new(hear - 1.0, 0.0), 0.0, hear, false), Some((cache, true)));
    // a report about nowhere near any of them
    assert_eq!(h.heard(Vec2::new(190.0, 10.0), 10.0, hear, false), None);
    assert_eq!(h.list.iter().filter(|x| x.state == State::Hidden).count(), 2);
}

#[test]
fn who_tells_of_one_names_the_kinds_asked_first_then_the_nearest() {
    let mut h = picked(4);
    let near_base = BASE + Vec2::new(5.0, 0.0);

    // the prisoners freed by the base tell of a depot or a cache first, though the base is nearer
    let first = h.tell(near_base, &[Kind::Depot, Kind::Cache, Kind::Wreck], |_| true).expect("one told of");
    assert!(matches!(h.list[first].kind, Kind::Depot | Kind::Cache), "{:?}", h.list[first].kind);
    assert_eq!(h.list[first].state, State::Found);
    // a band taken tells of a structure of the Horde's only: never the cache
    let mut seen = Vec::new();
    while let Some(i) = h.tell(near_base, &[], Kind::horde) {
        seen.push(h.list[i].kind);
    }
    assert!(!seen.contains(&Kind::Cache) && seen.first() == Some(&Kind::Base), "the Horde's, the nearest first: {seen:?}");
    assert_eq!(h.tell(near_base, &[], Kind::horde), None, "nothing of the Horde's left to tell");
}

#[test]
fn the_radio_post_fallen_finds_every_structure_of_the_hordes_and_no_find() {
    let mut h = picked(4);

    let new = h.find_horde();

    assert_eq!(new.len(), 3, "the base, the depot and the camp: {:?}", kinds(&h));
    assert_eq!(h.list[index(&h, Kind::Cache)].state, State::Hidden, "the cache is nobody's structure");
    assert!(h.find_horde().is_empty(), "once");
}

#[test]
fn an_overlook_gives_a_rumour_of_each_hidden_objective_within_reach() {
    let cat = catalog();
    let r = cat.r("campaign.obj_rumour_m") as f32;
    let mut h = picked(4);
    let top = DEPOT + Vec2::new(r - 5.0, 0.0);
    assert!(CAMP.distance(top) <= r && BASE.distance(top) > r && CACHE.distance(top) > r, "the test's spots");
    h.find(index(&h, Kind::Camp));

    let n = h.rumours_within(top, r);

    assert_eq!(n, 1, "the depot; the camp is found already");
    assert_eq!(h.list[index(&h, Kind::Depot)].state, State::Rumour);
    assert_eq!(h.list[index(&h, Kind::Base)].state, State::Hidden, "out of reach");
}

#[test]
fn the_list_names_what_is_found_marks_a_rumour_and_hides_the_rest() {
    let mut h = picked(4);
    let tank = Vec2::new(60.0, 100.0);
    assert_eq!(h.lines(tank), vec!["Obiettivi: scoperti 0 su 4, fatti 0"], "all hidden: the count alone");

    h.find(index(&h, Kind::Depot));
    h.rumour(index(&h, Kind::Cache));
    h.find(index(&h, Kind::Camp));
    h.done(index(&h, Kind::Camp));
    let lines = h.lines(tank);

    assert_eq!(lines[0], "Obiettivi: scoperti 2 su 4, fatti 1");
    assert_eq!(lines[1], "Deposito dell'Orda - rottami e colpi - 60 m", "found: its name, its prize, how far");
    assert!(lines[2].starts_with("? una voce - ") && !lines[2].contains("nascosto"), "a rumour does not say what it is: {}", lines[2]);
    assert_eq!(lines.len(), 3, "the hidden and the done have no line: {lines:?}");
    assert!(HiddenObjs::default().lines(tank).is_empty(), "a stage with none has no list");
}

/// The camp the stage's mission is about, far from everything else.
const MISSION_CAMP: Vec2 = Vec2::new(180.0, 20.0);
/// How many of [`candidates`] can be picked, far enough from each other: the base, a depot, the cache, the camp.
const OTHERS: usize = 4;

/// The stage's candidates with the mission's own camp among them, the first of the camps.
fn with_the_missions_camp(n: usize) -> HiddenObjs {
    let cat = catalog();
    let mut cands = candidates();
    cands.insert(0, Hid::new(Kind::Camp, MISSION_CAMP, "Il campo Teschio", "rottami e colpi", 2).of_mission());
    HiddenObjs::pick(cands, n, cat.r("campaign.obj_apart_m") as f32, cat.r("campaign.obj_zone_m") as f32, &mut Dice::new(7))
}

#[test]
fn the_missions_own_camp_is_an_objective_only_when_the_stage_has_nothing_else_for_the_count() {
    // Act, assert: enough others, it is left out
    let h = with_the_missions_camp(OTHERS);
    assert_eq!(h.list.len(), OTHERS);
    assert!(h.list.iter().all(|x| !x.mission), "the others fill the count: {:?}", kinds(&h));

    // Act, assert: one short, it is the last
    let h = with_the_missions_camp(OTHERS + 1);
    assert_eq!(h.list.len(), OTHERS + 1, "the director: it can be one of them");
    assert!(h.list.last().is_some_and(|x| x.mission && x.at == MISSION_CAMP), "picked last: {:?}", h.list);
}

#[test]
fn the_missions_own_objective_is_known_from_the_start_and_has_no_mark_of_its_own() {
    // Arrange
    let mut h = with_the_missions_camp(OTHERS + 1);
    let own = OTHERS;

    // Assert: found, the others hidden; in the list, not among the marks
    assert_eq!(h.list[own].state, State::Found);
    assert!(h.list[..own].iter().all(|x| x.state == State::Hidden));
    assert!(h.lines(Vec2::ZERO).iter().any(|l| l.starts_with("Il campo Teschio")), "its prize is in the list: {:?}", h.lines(Vec2::ZERO));
    assert_eq!(h.marked().count(), 0, "the mission marks its place already");

    // Act, assert: another one found has its mark
    h.find(0);
    assert_eq!(h.marked().map(|x| x.at).collect::<Vec<_>>(), [h.list[0].at]);
}

#[test]
fn the_missions_own_objective_is_done_when_the_mission_is() {
    let mut h = with_the_missions_camp(OTHERS + 1);
    h.mission_done();
    assert_eq!(h.list[OTHERS].state, State::Done);
    assert!(h.list[..OTHERS].iter().all(|x| x.state == State::Hidden), "the others are not touched");
}
