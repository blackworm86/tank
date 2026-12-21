//! Step G6c of design/ia-generale.md (§3.1), its first part: the Horde's radio relay. A relay in force makes the
//! sectors round it act together (the hunters come sooner on its sector and on the ones beside it); the stage of its
//! sector has the relay itself, a radio post under a high antenna; brought down or taken, the relay is over and the
//! hunters come late for the next stages. The rats' deal silences it for a while. The rules called alone, on the
//! shipped `campaign.ops_relay_*` values.

use std::path::PathBuf;

use bevy::prelude::*;
use rustline::{
    campaign::{
        catalog::Catalog,
        factobj::hooks::JAM_KEY,
        ops::{self, Op, OpKind},
        region::Camp,
        sector::keep_manned,
    },
    config::GameConfig,
    content::data::load,
    horde::command::{RADIO_TITLE, RELAY_TITLE, is_radio, radio_title, take_command_at, take_command_sited},
    systems::{
        combat::Battle,
        command::{Place, PlaceKind},
        infantry::{Infantry, Side, Soldier, Squad},
        pathing::NavGrid,
    },
    world::{
        kit::Made,
        modular::{self, ModCfg},
        plot::{Site, SiteKind},
    },
};

/// The tests' campaign.
const SEED: u32 = 20_261_221;
/// What a radio post destroyed earns on the next stage, seconds (the tests' own number: `carry_delay` is given it).
const RADIO_S: f64 = 90.0;
/// A last stand's time to prepare well over the clock's floor (the tests' own number).
const LONG_PREP_S: f64 = 300.0;

fn catalog() -> Catalog {
    let content = load(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("data")).expect("data/ loads").0;
    Catalog::from_content(&content)
}

fn rule(cat: &Catalog, key: &str) -> f64 {
    cat.r(&format!("campaign.{key}"))
}

/// A relay on sector `node`: in force, or `left` moves from it.
fn relay(node: usize, left: u32) -> Op {
    Op { kind: OpKind::Relay, node, left, known: false, up: left == 0 }
}

/// A campaign, a sector one move ahead of the tank, one beside that, and one neither it nor beside it.
fn region(cat: &Catalog) -> (Camp, usize, usize, usize) {
    let c = Camp::new(cat, SEED);
    let here = c.reachable()[0];
    let beside = c.nodes[here].next.iter().copied().find(|&m| m != c.cur && !c.nodes[m].fin).expect("a sector beside it");
    let far = c.nodes.iter().find(|n| !n.fin && n.id != here && n.id != c.cur && !c.nodes[here].next.contains(&n.id) && !n.next.contains(&here)).expect("a sector away from it").id;
    (c, here, beside, far)
}

#[test]
fn a_relay_in_force_brings_the_hunters_sooner_on_its_sector_and_on_the_ones_beside_it() {
    // Arrange
    let cat = catalog();
    let sooner = rule(&cat, "ops_relay_s");
    assert!(sooner > 0.0, "the shipped rule takes seconds off");
    let (mut c, here, beside, far) = region(&cat);
    let plain = [here, beside, far].map(|n| ops::stage_clock(&cat, &c, n));

    // Act
    c.ops.push(relay(here, 0));

    // Assert
    assert_eq!(ops::stage_clock(&cat, &c, here), plain[0] - sooner);
    assert_eq!(ops::stage_clock(&cat, &c, beside), plain[1] - sooner, "the sectors beside it act with it");
    assert_eq!(ops::stage_clock(&cat, &c, far), plain[2], "farther, nothing changes");
}

#[test]
fn a_relay_still_being_set_up_coordinates_nobody() {
    let cat = catalog();
    let (mut c, here, beside, _) = region(&cat);
    let plain = [here, beside].map(|n| ops::stage_clock(&cat, &c, n));
    c.ops.push(relay(here, 1));
    assert_eq!([here, beside].map(|n| ops::stage_clock(&cat, &c, n)), plain);
}

#[test]
fn two_relays_round_a_sector_count_once() {
    let cat = catalog();
    let (mut c, here, beside, _) = region(&cat);
    let plain = ops::stage_clock(&cat, &c, here);
    c.ops.push(relay(here, 0));
    c.ops.push(relay(beside, 0));
    assert_eq!(ops::stage_clock(&cat, &c, here), plain - rule(&cat, "ops_relay_s"));
}

#[test]
fn the_last_stand_keeps_its_time_beside_a_relay() {
    // Arrange: a last stand with longer to prepare than the clock's floor, so that a cut would show
    let mut cat = catalog();
    cat.rules.insert("campaign.final_prep".into(), LONG_PREP_S);
    let mut c = Camp::new(&cat, SEED);
    let fin = c.nodes.iter().position(|n| n.fin).expect("the army's camp");
    let plain = ops::stage_clock(&cat, &c, fin);
    let beside = c.nodes.iter().find(|n| n.next.contains(&fin)).expect("a sector beside the army's camp").id;
    c.ops.push(relay(beside, 0));
    assert_eq!(ops::stage_clock(&cat, &c, fin), plain);
}

#[test]
fn the_rats_jamming_silences_the_relay_for_its_stages_and_no_longer() {
    // Arrange: a relay in force on the next sector, silenced for one stage by the rats' deal
    let cat = catalog();
    let (mut c, here, _, _) = region(&cat);
    let plain = ops::stage_clock(&cat, &c, here);
    c.ops.push(relay(here, 0));
    c.q.insert(JAM_KEY.into(), 1);

    // Act, assert: silent while the mark stands
    assert_eq!(ops::stage_clock(&cat, &c, here), plain);

    // Act, assert: the stage left, the mark is spent and the relay is heard again
    ops::carry_delay(&cat, &mut c, 0.0);
    assert!(!c.q.contains_key(JAM_KEY));
    assert_eq!(ops::stage_clock(&cat, &c, here), plain - rule(&cat, "ops_relay_s"));
}

#[test]
fn the_relay_brought_down_is_over_and_the_hunters_come_late_for_the_next_stages() {
    // Arrange
    let cat = catalog();
    let (late, stages) = (rule(&cat, "ops_relay_late_s"), rule(&cat, "ops_relay_late_stages") as usize);
    assert!(late > 0.0 && stages >= 1, "the shipped rules pay for it");
    let (mut c, here, beside, _) = region(&cat);
    // the clock with no relay, at the pressure the relay's fall leaves
    c.pressure = 2;
    let plain = ops::stage_clock(&cat, &c, beside);
    c.ops.push(relay(here, 0));
    c.pressure = 3;

    // Act
    let down = ops::relay_down(&cat, &mut c, here);

    // Assert: over at once
    assert!(down);
    assert!(c.ops.is_empty(), "off the list");
    assert_eq!(c.pressure, 2, "an operation stopped");
    assert_eq!(ops::stage_clock(&cat, &c, beside), plain, "nobody is coordinated any more");

    // Act, assert: stage after stage left, the hunters late for `stages` of them, then on time
    for k in 0..stages {
        ops::carry_delay(&cat, &mut c, 0.0);
        assert_eq!(ops::stage_clock(&cat, &c, beside), plain + late, "late on stage {} after it", k + 1);
    }
    ops::carry_delay(&cat, &mut c, 0.0);
    assert_eq!(ops::stage_clock(&cat, &c, beside), plain, "then on time again");
}

#[test]
fn a_relay_still_being_set_up_can_be_brought_down_too() {
    let cat = catalog();
    let (mut c, here, _, _) = region(&cat);
    c.ops.push(relay(here, 1));
    c.pressure = 1;
    assert!(ops::relay_down(&cat, &mut c, here));
    assert!(c.ops.is_empty() && c.pressure == 0);
}

#[test]
fn with_no_relay_on_the_sector_nothing_is_brought_down() {
    let cat = catalog();
    let (mut c, here, beside, _) = region(&cat);
    c.pressure = 2;
    let plain = ops::stage_clock(&cat, &c, beside);
    c.ops.push(relay(beside, 0));
    c.ops.push(Op { kind: OpKind::Fob, node: here, left: 2, known: false, up: false });

    assert!(!ops::relay_down(&cat, &mut c, here), "the relay is on the sector beside, an outpost on this one");
    assert_eq!((c.ops.len(), c.pressure), (2, 2));
    ops::carry_delay(&cat, &mut c, 0.0);
    assert_eq!(ops::stage_clock(&cat, &c, here), plain - rule(&cat, "ops_relay_s"), "no lateness earned, the relay still heard");
}

#[test]
fn the_relays_lateness_and_the_radio_posts_do_not_add_up() {
    // Arrange: the relay is the stage's radio post; destroyed, it would earn the radio post's lateness too
    let cat = catalog();
    let late = rule(&cat, "ops_relay_late_s");
    assert!(late > RADIO_S, "the relay is worth more than a radio post");
    let (mut c, here, beside, _) = region(&cat);
    let plain = ops::stage_clock(&cat, &c, beside);
    c.ops.push(relay(here, 0));
    ops::relay_down(&cat, &mut c, here);

    // Act
    ops::carry_delay(&cat, &mut c, RADIO_S);

    // Assert
    assert_eq!(ops::stage_clock(&cat, &c, beside), plain + late, "the longer of the two, not their sum");
}

#[test]
fn on_the_stage_the_relay_falls_once_when_its_post_is_destroyed_or_taken() {
    // Arrange
    let cat = catalog();
    let (mut c, here, _, _) = region(&cat);
    c.ops.push(relay(here, 0));
    c.pressure = 2;

    // Act, assert: the post standing, nothing; down, the relay with it; then nothing more
    assert!(!ops::relay_field(&cat, &mut c, here, false));
    assert_eq!(c.ops.len(), 1);
    assert!(ops::relay_field(&cat, &mut c, here, true));
    assert!(c.ops.is_empty() && c.pressure == 1);
    assert!(!ops::relay_field(&cat, &mut c, here, true), "said once");
    assert_eq!(c.pressure, 1);
}

#[test]
fn a_known_relay_is_told_on_its_stage_and_on_the_ones_beside_it() {
    let cat = catalog();
    let (mut c, here, beside, far) = region(&cat);
    c.ops.push(relay(here, 0));
    assert!([here, beside, far].iter().all(|&n| ops::relay_sign(&cat, &c, n).is_none()), "not known, no sign");
    c.ops[0].known = true;
    assert!(ops::relay_sign(&cat, &c, here).is_some() && ops::relay_sign(&cat, &c, beside).is_some());
    assert!(ops::relay_sign(&cat, &c, far).is_none());
    c.q.insert(JAM_KEY.into(), 1);
    assert!(ops::relay_sign(&cat, &c, beside).is_none(), "silenced, it weighs on nobody");
}

#[test]
fn the_stage_of_a_relay_has_its_antenna_by_a_raiders_camp_and_no_other_stage_has() {
    // Arrange: the looks whose stages have an outpost
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let cfg = GameConfig::load(&root.join("config/game.toml")).expect("config/game.toml loads");
    let shipped: ModCfg = toml::from_str(&std::fs::read_to_string(root.join("config/modules.toml")).expect("modules.toml")).expect("parses");

    for look in ["verde", "deserto", "montagna"] {
        let plain = ModCfg { force_look: Some(look.into()), ..shipped.clone() };
        let with_relay = ModCfg { relay: true, ..plain.clone() };
        let with_both = ModCfg { relay: true, horde_base: true, ..plain.clone() };
        let mut relays = 0;
        for seed in 1..=4u32 {
            // Act
            let (_, none) = modular::build(&cfg, &plain, seed, &mut |_| {}).expect("the stage generates");
            let (_, land) = modular::build(&cfg, &with_relay, seed, &mut |_| {}).expect("the stage generates");
            let (_, both) = modular::build(&cfg, &with_both, seed, &mut |_| {}).expect("the stage generates");

            // Assert
            assert_eq!(none.made.relay, None, "{look}, seed {seed}: a relay on a stage that has none");
            let Some(at) = land.made.relay.map(|c| Vec2::new(c[0] as f32, c[1] as f32)) else { continue };
            relays += 1;
            let camps: Vec<Vec2> = land.sites.iter().filter(|s| s.kind == SiteKind::Camp).map(|s| Vec2::new(s.x as f32, s.z as f32)).collect();
            assert!(camps.iter().any(|c| c.distance(at) <= 1.0), "{look}, seed {seed}: the relay at {at} is by no camp: {camps:?}");
            assert_eq!(land.made.base, None, "{look}, seed {seed}: a relay alone builds no base");
            // with a base on the stage too, the relay is the base's own mast
            assert_eq!(both.made.relay, both.made.base, "{look}, seed {seed}: the relay stands in the base");
        }
        assert!(relays > 0, "{look}: no stage with a relay in four seeds");
    }
}

/// Four bands of two raiders in a row on a flat field of 200 m, and the fight that has them.
fn four_bands(cfg: &GameConfig) -> (Infantry, Battle) {
    let hp = cfg.infantry.hp;
    let at = |i: usize| Vec2::new(40.0 + i as f32 * 30.0, 120.0);
    let inf = Infantry {
        squads: (0..4).map(|i| Squad::new(Side::Raider, (0..2).map(|k| Soldier::new(0, at(i) + Vec2::new(k as f32 * 0.4, 0.0), 1.0, 0.0, hp)).collect())).collect(),
        nav: NavGrid::flat(200, 1.0),
        selected: None,
        links: Default::default(),
    };
    let mut b = Battle::new(&cfg.combat, 7);
    for i in 0..4 {
        b.add_band(&cfg.ai, i, 2, 2, vec![at(i)]);
    }
    b.cmd_level = 4;
    (inf, b)
}

#[test]
fn the_generals_radio_post_stands_in_the_relays_camp_which_is_no_base() {
    // Arrange: two camps and a rise; the relay by the camp the general would not pick for its radio post by itself
    let cfg = GameConfig::load(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("config/game.toml")).expect("config/game.toml loads");
    let (start, exit) = (Vec2::new(5.0, 100.0), Vec2::new(195.0, 100.0));
    let (a, z) = (Vec2::new(150.0, 150.0), Vec2::new(60.0, 60.0));
    let place = |kind, at, value| Place { kind, at, face: 0.0, value };
    let places = vec![place(PlaceKind::Camp, z, 0.9), place(PlaceKind::Camp, a, 0.2), place(PlaceKind::Rise, Vec2::new(100.0, 100.0), 0.4)];
    let (mut inf, mut b) = four_bands(&cfg);
    let alone = take_command_at(&cfg, &mut b, &mut inf, places.clone(), start, exit, None).expect("a radio post");
    let relay = if alone == a { z } else { a };
    let worth = places.iter().find(|p| p.at == relay).expect("the camp").value;

    // Act
    let post = take_command_sited(&cfg, &mut b, &mut inf, places.clone(), start, exit, None, Some(relay));

    // Assert: the post is the relay's camp, worth what it was, and no base
    let cmd = b.command.as_ref().expect("the commander");
    assert_eq!(post, Some(relay), "the radio post stands by the relay's antenna");
    assert_eq!(cmd.radio_post.map(|p| cmd.places[p].at), Some(relay));
    assert_eq!(cmd.fob, None, "a relay is no base");
    assert_eq!(cmd.places.iter().find(|p| p.at == relay).map(|p| p.value), Some(worth), "the camp is worth what it was");

    // and on a stage with a base too the post is the base's, as without a relay
    let post = take_command_sited(&cfg, &mut b, &mut inf, places, start, exit, Some(alone), Some(relay));
    let cmd = b.command.as_ref().expect("the commander");
    assert_eq!(post, Some(alone), "with a base the radio post is in it");
    assert_eq!(cmd.radio_post, cmd.fob);
}

#[test]
fn the_radio_post_of_a_stage_with_a_relay_is_called_a_relay_and_is_a_radio_post_all_the_same() {
    // Arrange
    let plain = Made::default();
    let relay = Made { relay: Some([60, 60]), ..Made::default() };
    let fort = Made { base: Some([150, 150]), ..Made::default() };
    let both = Made { base: Some([150, 150]), relay: Some([150, 150]), ..Made::default() };

    // Act
    let titles = [radio_title(&plain), radio_title(&relay), radio_title(&fort), radio_title(&both)];

    // Assert
    assert_eq!(titles, [RADIO_TITLE, RELAY_TITLE, RADIO_TITLE, RELAY_TITLE]);
    assert!(is_radio(Some(RADIO_TITLE)) && is_radio(Some(RELAY_TITLE)), "the relay is the stage's radio post");
    assert!(!is_radio(Some("DEPOSITO")) && !is_radio(None));
}

#[test]
fn the_relays_camp_is_among_the_manned_ones_however_far_from_the_start() {
    // Arrange: three camp sites in the order the stage mans them, nearest the start first
    let site = |x: i32| Site { kind: SiteKind::Camp, x, z: 50, cx: 0.0, cz: 0.0, g: 0 };
    let at = |x: i32| Vec2::new(x as f32 + 0.5, 50.5);
    let camps = vec![site(40), site(120), site(200)];

    // Act: one camp manned and the relay by the farthest; none manned; the relay by a manned one; by no camp
    let (mut far, mut none, mut near, mut off) = (camps.clone(), camps.clone(), camps.clone(), camps.clone());
    let n_far = keep_manned(&mut far, 1, at(200));
    let n_none = keep_manned(&mut none, 0, at(120));
    let n_near = keep_manned(&mut near, 2, at(40));
    let n_off = keep_manned(&mut off, 0, Vec2::new(300.0, 300.0));

    // Assert: the manned ones are the first `n`
    assert_eq!((n_far, far[0].x), (1, 200), "the relay's camp takes the last manned place: {far:?}");
    assert_eq!((n_none, none[0].x), (1, 120), "with no camp manned the relay's is the one: {none:?}");
    assert_eq!((n_near, near), (2, camps.clone()), "a manned camp stays where it is");
    assert_eq!((n_off, off), (0, camps), "no camp at the relay, nothing changes");
}
