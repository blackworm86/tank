//! Step G6c of design/ia-generale.md (§3.1), its third part: the convoy of prisoners. While it is under way, the
//! stage of its sector has an armoured truck of the Horde's with its escort, driving the main road from the exit's end
//! to the other; stopped without being destroyed it frees its prisoners (two recruits, or a specialist if its escort
//! was taken by surprise), destroyed it is stopped all the same but nobody is freed, and once at the far end it is
//! gone. A sector a move on the region it goes behind the front. The rules called alone, on the shipped
//! `campaign.ops_convoy_*` values.

use std::path::PathBuf;

use bevy::math::Vec2;
use rustline::{
    campaign::{
        catalog::Catalog,
        convoy::{self, End, Look},
        factions::rep,
        factobj::hooks,
        ops::{self, Op, OpKind},
        region::Camp,
    },
    content::data::load,
};

/// The tests' campaign.
const SEED: u32 = 20_261_221;

fn catalog() -> Catalog {
    let content = load(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("data")).expect("data/ loads").0;
    Catalog::from_content(&content)
}

fn rule(cat: &Catalog, key: &str) -> f64 {
    cat.r(&format!("campaign.{key}"))
}

/// An operation `kind` on sector `node`, `left` moves from its end.
fn op(kind: OpKind, node: usize, left: u32) -> Op {
    Op { kind, node, left, known: false, up: left == 0 }
}

/// A campaign and a sector one move ahead of the tank.
fn region(cat: &Catalog) -> (Camp, usize) {
    let c = Camp::new(cat, SEED);
    let here = c.reachable()[0];
    (c, here)
}

/// The truck as the stage sees it: alive, at `at`, its escort taken by surprise, nobody of the Horde's near it, the
/// nearest of ours `ours_d` metres away.
fn look(at: Vec2, ours_d: f32) -> Look {
    Look { alive: true, at, surprised: true, guards: 0, ours_d }
}

#[test]
fn a_convoy_under_way_is_on_the_stage_of_its_sector_and_one_at_its_end_is_not() {
    // Arrange
    let cat = catalog();
    let (mut c, here) = region(&cat);

    // Act, assert: both convoys under way have their truck on the stage; the other kinds have none
    for kind in [OpKind::Prisoners, OpKind::Supply] {
        c.ops = vec![op(kind, here, 2)];
        assert_eq!(ops::convoy_here(&c, here), Some(kind), "{kind:?} under way");
        assert_eq!(ops::convoy_here(&c, c.cur), None, "{kind:?}: on its own sector only");
    }
    for kind in [OpKind::Fob, OpKind::Reinforce, OpKind::Hunt, OpKind::Relay, OpKind::Siege] {
        c.ops = vec![op(kind, here, 2)];
        assert_eq!(ops::convoy_here(&c, here), None, "{kind:?} is no convoy");
    }
}

#[test]
fn the_convoys_way_runs_the_main_road_from_the_exits_end_to_the_other_whichever_way_the_road_is_listed() {
    // Arrange: a road 200 m long along x, the exit by its far end
    let cat = catalog();
    let step = rule(&cat, "ops_convoy_step_m") as f32;
    let road: Vec<Vec2> = (0..=200).map(|x| Vec2::new(x as f32, 50.0)).collect();
    let exit = Vec2::new(205.0, 50.0);
    let back: Vec<Vec2> = road.iter().rev().copied().collect();

    // Act
    let way = convoy::route(&road, exit, step);
    let way_back = convoy::route(&back, exit, step);

    // Assert
    assert_eq!(way, way_back, "the same way whichever end the road is listed from");
    assert_eq!(way.first(), Some(&Vec2::new(200.0, 50.0)), "it sets off from the exit's end");
    assert_eq!(way.last(), Some(&Vec2::new(0.0, 50.0)), "and goes to the other end");
    assert!(way.windows(2).all(|w| w[0].distance(w[1]) <= step + 0.01), "a point every {step} m at most");
    assert!(convoy::route(&[], exit, step).is_empty(), "no road, no way");
}

#[test]
fn the_truck_reached_by_ours_with_its_escort_gone_is_stopped_and_says_whether_its_escort_was_taken_by_surprise() {
    // Arrange
    let cat = catalog();
    let (take, gone) = (rule(&cat, "ops_convoy_take_m") as f32, rule(&cat, "ops_convoy_gone_m") as f32);
    let end = Vec2::new(0.0, 0.0);
    let at = Vec2::new(100.0, 0.0);

    // Act, assert
    assert_eq!(convoy::judge(&look(at, take - 1.0), end, take, gone), Some(End::Taken { surprised: true }), "taken by surprise");
    let ready = Look { surprised: false, ..look(at, take - 1.0) };
    assert_eq!(convoy::judge(&ready, end, take, gone), Some(End::Taken { surprised: false }), "it knew of us: no surprise");
    assert_eq!(convoy::judge(&look(at, take + 1.0), end, take, gone), None, "none of ours near enough");
    let guarded = Look { guards: 1, ..look(at, take - 1.0) };
    assert_eq!(convoy::judge(&guarded, end, take, gone), None, "a man of its escort still by it");
}

#[test]
fn the_escort_is_taken_by_surprise_when_the_first_blow_comes_while_the_truck_knows_nothing_of_us() {
    // Act, assert: no blow yet, nothing settled; the first blow settles it, and it holds
    assert_eq!(convoy::surprise(None, true, false), None, "no blow yet");
    assert_eq!(convoy::surprise(None, true, true), Some(true), "the first blow while it knew nothing: a surprise");
    assert_eq!(convoy::surprise(None, false, true), Some(false), "the first blow once it knew of us: no surprise");
    assert_eq!(convoy::surprise(Some(true), false, true), Some(true), "settled: it holds once the truck is alert");
    assert_eq!(convoy::surprise(Some(false), true, true), Some(false), "settled: no surprise holds too");
}

#[test]
fn the_truck_destroyed_is_stopped_and_one_at_the_end_of_its_way_is_gone() {
    // Arrange
    let cat = catalog();
    let (take, gone) = (rule(&cat, "ops_convoy_take_m") as f32, rule(&cat, "ops_convoy_gone_m") as f32);
    let end = Vec2::new(0.0, 0.0);

    // Act, assert
    let dead = Look { alive: false, ..look(Vec2::new(100.0, 0.0), take - 1.0) };
    assert_eq!(convoy::judge(&dead, end, take, gone), Some(End::Destroyed), "destroyed, even with ours by it");
    assert_eq!(convoy::judge(&look(Vec2::new(gone - 1.0, 0.0), 200.0), end, take, gone), Some(End::Escaped), "at the far end: gone");
    assert_eq!(convoy::judge(&look(Vec2::new(gone + 5.0, 0.0), 200.0), end, take, gone), None, "still on its way");
}

#[test]
fn a_convoy_stopped_or_destroyed_is_off_the_list_and_eases_the_horde_and_one_gone_is_not() {
    // Arrange
    let cat = catalog();
    for (end, stopped) in [(End::Taken { surprised: false }, true), (End::Destroyed, true), (End::Escaped, false)] {
        let (mut c, here) = region(&cat);
        c.ops = vec![op(OpKind::Prisoners, here, 2)];
        c.pressure = 3;

        // Act
        let mut lines = Vec::new();
        let got = convoy::convoy_end(&cat, &mut c, here, end, &mut lines);

        // Assert
        assert_eq!(got, stopped.then_some(OpKind::Prisoners), "{end:?}");
        assert_eq!(c.ops.is_empty(), stopped, "{end:?}: the operation off the list");
        assert_eq!(c.pressure, if stopped { 2 } else { 3 }, "{end:?}: the pressure");
    }
}

#[test]
fn the_prisoners_freed_bring_their_faction_standing_and_the_destroyed_truck_brings_none() {
    // Arrange
    let cat = catalog();
    let (mut c, here) = region(&cat);
    let people = hooks::convoy_people(&c, here);
    let before = rep(&c, &people);
    let freed = cat.r("factions.freed_rep").round() as i32;
    assert!(freed > 0, "the shipped rule gives something");

    // Act: one destroyed, then one taken
    c.ops = vec![op(OpKind::Prisoners, here, 2)];
    convoy::convoy_end(&cat, &mut c, here, End::Destroyed, &mut Vec::new());
    let after_dead = rep(&c, &people);
    c.ops = vec![op(OpKind::Prisoners, here, 2)];
    convoy::convoy_end(&cat, &mut c, here, End::Taken { surprised: false }, &mut Vec::new());

    // Assert
    assert_eq!(after_dead, before, "nobody freed from the wreck");
    assert_eq!(rep(&c, &people), before + freed, "the prisoners freed: their faction's standing");
}

#[test]
fn the_prisoners_freed_are_two_recruits_or_one_specialist_when_the_escort_was_taken_by_surprise() {
    // Arrange
    let cat = catalog();
    let n = rule(&cat, "ops_convoy_recruits") as usize;
    assert_eq!(n, 2, "the shipped rule: two recruits");

    // Act
    let plain = convoy::prisoners(&cat, false, "sniper");
    let surprise = convoy::prisoners(&cat, true, "sniper");

    // Assert
    assert_eq!(plain, vec!["recruit".to_string(); n], "two recruits");
    assert_eq!(surprise, vec!["sniper".to_string()], "one specialist");
}

#[test]
fn the_convoy_of_prisoners_goes_a_sector_a_move_behind_the_front_and_the_supplies_stay() {
    // Arrange: a convoy on a sector two columns ahead, with a sector behind it not played
    let cat = catalog();
    let c0 = Camp::new(&cat, SEED);
    let (n, back) = c0
        .nodes
        .iter()
        .filter(|x| x.col == 2 && !x.fin)
        .find_map(|x| ops::convoy_next(&c0, x.id).map(|b| (x.id, b)))
        .expect("a sector of the third column with one behind it");
    assert!(c0.nodes[back].col <= c0.nodes[n].col, "behind it, or beside");

    // Act
    let mut c = c0.clone();
    c.ops = vec![op(OpKind::Prisoners, n, 2)];
    ops::advance(&mut c, &cat);
    let mut s = c0.clone();
    s.ops = vec![op(OpKind::Supply, n, 2)];
    ops::advance(&mut s, &cat);

    // Assert
    assert_eq!(c.ops[0].node, back, "the prisoners a sector on");
    assert_eq!(c.ops[0].left, 1, "and a move fewer");
    assert_eq!(s.ops[0].node, n, "the supplies stay where they are");
}

#[test]
fn the_convoy_never_goes_to_a_sector_played_or_with_an_operation_and_stays_with_nowhere_to_go() {
    // Arrange
    let cat = catalog();
    let c0 = Camp::new(&cat, SEED);
    let (n, back) = c0.nodes.iter().filter(|x| x.col == 2 && !x.fin).find_map(|x| ops::convoy_next(&c0, x.id).map(|b| (x.id, b))).expect("a sector with one behind it");

    // Act, assert: the first way it had played, it takes another or none
    let mut played = c0.clone();
    played.visited.push(back);
    assert_ne!(ops::convoy_next(&played, n), Some(back), "never a sector played");

    // Act, assert: each way it could go taken, it stays
    let mut c = c0.clone();
    while let Some(b) = ops::convoy_next(&c, n) {
        assert!(!c.visited.contains(&b), "never a sector played");
        c.ops.push(op(OpKind::Reinforce, b, 1));
    }
    assert!(c.ops.iter().any(|o| o.node == back), "the first way it had is taken now");
    c.ops.push(op(OpKind::Prisoners, n, 2));
    ops::advance(&mut c, &cat);
    assert_eq!(c.ops.iter().find(|o| o.kind == OpKind::Prisoners).map(|o| o.node), Some(n), "nowhere to go: it stays");
}

#[test]
fn the_stages_mission_done_no_longer_stops_a_convoy_which_has_its_own_objective() {
    // Arrange
    let cat = catalog();
    for kind in [OpKind::Prisoners, OpKind::Supply] {
        let (mut c, here) = region(&cat);
        c.ops = vec![op(kind, here, 2)];

        // Act
        let got = ops::stop_here(&cat, &mut c, here, &mut Vec::new());

        // Assert
        assert_eq!(got, None, "{kind:?}: the mission does not stop it");
        assert_eq!(c.ops.len(), 1, "{kind:?}: still under way");
    }
}

#[test]
fn the_convoys_truck_shows_its_kinds_icon_not_a_warlords_crown() {
    // Arrange
    use rustline::presentation::unit_marks::{TypeIcon, veh_icon, warlord};

    // Act
    let truck = veh_icon("truck", warlord(Some(convoy::TRUCK_TITLE)), false);
    let chief = veh_icon("technical", warlord(Some("SCORTICATORE")), false);

    // Assert
    assert_eq!(truck, Some(TypeIcon::Icon("camion_corazzato")), "the convoy's title has no warlord behind it");
    assert_eq!(chief, Some(TypeIcon::Icon("capo")), "a warlord's title keeps the crown");
    assert!(!warlord(None), "no title, no warlord");
}
