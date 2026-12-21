//! Step G5c of design/ia-generale.md (§4, §2.7): the Horde's base. On a stage that has one the outpost's tile is built
//! as a walled yard round the raiders' camp, with the depot's spot in it; the camp there is the place worth most to
//! the general, so its radio post stands in it and its reserve waits by it; fallen, the stage's next hunters come
//! later. From level 4 the general answers a structure taken or fallen with a counterattack, once a structure. The
//! shipped `[ai]` values; the rules called alone.

use std::path::PathBuf;

use bevy::prelude::*;
use rustline::{
    campaign::sector::base_delay,
    config::GameConfig,
    horde::command::{CAMP_SAME_M, base_place, take_command_at},
    systems::{
        ai::Post,
        combat::{Battle, Rules},
        command::{BandRole, BandView, Command, Place, PlaceKind, Task, decide, deploy},
        infantry::{Infantry, Side, Soldier, Squad},
        pathing::NavGrid,
    },
    world::{
        modular::{self, ModCfg},
        plot::SiteKind,
    },
};

const START: Vec2 = Vec2::new(5.0, 100.0);
const EXIT: Vec2 = Vec2::new(195.0, 100.0);
/// The fight time of the tests' thought.
const NOW: f32 = 100.0;
/// The men of a band: two bands of them fit under the general's lowest cap for one of our squads.
const BAND: usize = 3;
/// The Horde's base, the camp that falls, and where the free bands wait.
const BASE: Vec2 = Vec2::new(150.0, 150.0);
const CAMP: Vec2 = Vec2::new(60.0, 60.0);
const P_BASE: usize = 0;
const P_CAMP: usize = 1;

fn shipped_config() -> GameConfig {
    GameConfig::load(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("config/game.toml")).expect("config/game.toml loads")
}

fn place(kind: PlaceKind, at: Vec2, value: f32) -> Place {
    Place { kind, at, face: 0.0, value }
}

/// A band of [`BAND`] riflemen at ease at `at`, free to be sent.
fn band(at: Vec2) -> BandView {
    BandView { at, alive: BAND, anti_tank: false, engaged: None, broken: false, waiting: false, role: BandRole::Rifles, bound: false }
}

/// A general of `level` over the base and a camp, with three bands in reserve by the base.
fn general(level: u8) -> (Command, Vec<BandView>) {
    let tasks = vec![Some(Task::Reserve(P_BASE)); 3];
    let cmd = Command {
        level,
        places: vec![place(PlaceKind::Camp, BASE, 0.9), place(PlaceKind::Camp, CAMP, 0.5)],
        fob: Some(P_BASE),
        base: tasks.clone(),
        tasks,
        start: START,
        exit: EXIT,
        ..Default::default()
    };
    let bands = (0..3).map(|k| band(BASE + Vec2::new(k as f32 * 6.0, 8.0))).collect();
    (cmd, bands)
}

/// The bands the thought sends to hunt at `at`.
fn sent_to(out: &[(usize, Task)], at: Vec2) -> Vec<usize> {
    out.iter().filter(|o| o.1 == Task::Hunt(at)).map(|o| o.0).collect()
}

#[test]
fn from_level_four_the_general_answers_a_structure_lost_with_a_counterattack_once() {
    // Arrange: the camp falls
    let cfg = shipped_config();
    let k = &cfg.ai.command;
    let (mut cmd, bands) = general(4);
    cmd.structure_down(CAMP, 1.0);

    // Act
    let first = decide(k, &mut cmd, &[], &[], &bands, BAND * 3, NOW);
    let again = decide(k, &mut cmd, &[], &[], &bands, BAND * 3, NOW + k.think_s[3]);

    // Assert: `counter_bands` of the free bands go back for it, and only once
    assert_eq!(sent_to(&first, CAMP).len(), k.counter_bands as usize, "the counterattack: {first:?}");
    assert!(cmd.answered[P_CAMP], "the camp is answered");
    assert!(sent_to(&again, CAMP).is_empty(), "once a structure: {again:?}");
}

#[test]
fn a_general_below_level_four_sends_no_counterattack() {
    let cfg = shipped_config();
    let (mut cmd, bands) = general(3);
    cmd.structure_down(CAMP, 1.0);

    let out = decide(&cfg.ai.command, &mut cmd, &[], &[], &bands, BAND * 3, NOW);

    assert!(sent_to(&out, CAMP).is_empty(), "no counterattack at level 3: {out:?}");
}

#[test]
fn with_every_structure_standing_there_is_nothing_to_answer() {
    let cfg = shipped_config();
    let (mut cmd, bands) = general(4);

    let out = decide(&cfg.ai.command, &mut cmd, &[], &[], &bands, BAND * 3, NOW);

    assert!(out.is_empty(), "nobody is sent: {out:?}");
}

#[test]
fn a_structure_taken_whole_is_answered_as_one_fallen() {
    let cfg = shipped_config();
    let (mut cmd, bands) = general(4);
    cmd.places.push(place(PlaceKind::Depot, CAMP + Vec2::new(60.0, 0.0), 0.3));
    let depot = cmd.places.len() - 1;
    cmd.take(depot);

    let out = decide(&cfg.ai.command, &mut cmd, &[], &[], &bands, BAND * 3, NOW);

    assert!(!sent_to(&out, cmd.places[depot].at).is_empty(), "the depot taken is answered: {out:?}");
}

#[test]
fn the_base_is_the_place_worth_most_with_the_radio_post_in_it_and_the_reserve_by_it() {
    // Arrange: a camp worth more than the one the base stands on, and four bands to deal out
    let cfg = shipped_config();
    let k = &cfg.ai.command;
    let mut places = vec![place(PlaceKind::Camp, CAMP, 0.9), place(PlaceKind::Camp, BASE, 0.2), place(PlaceKind::Rise, Vec2::new(100.0, 100.0), 0.4)];
    let bands: Vec<BandView> = (0..4).map(|i| band(Vec2::new(40.0 + i as f32 * 30.0, 120.0))).collect();

    // Act: the base's place found (a little off its middle), the bands dealt out with the radio post in it
    let p = base_place(&mut places, BASE + Vec2::new(CAMP_SAME_M - 1.0, 0.0)).expect("the camp at the base");
    let tasks = deploy(k, 4, &places, Some(p), &bands);

    // Assert
    assert_eq!(places[p].at, BASE);
    assert!(places.iter().enumerate().all(|(i, x)| i == p || x.value < places[p].value), "worth most: {places:?}");
    assert!(tasks.contains(&Some(Task::Guard(p))), "the radio post's guard in the base: {tasks:?}");
    assert!(tasks.contains(&Some(Task::Reserve(p))), "the reserve by the base: {tasks:?}");
    assert_eq!(base_place(&mut places, Vec2::new(100.0, 20.0)), None, "no camp there, no base");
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
fn the_general_of_a_stage_with_a_base_has_its_radio_post_there() {
    // Arrange: two camps, and the base on the one the general would not pick for its radio post by itself
    let cfg = shipped_config();
    let (mut inf, mut b) = four_bands(&cfg);
    let places = vec![place(PlaceKind::Camp, CAMP, 0.9), place(PlaceKind::Camp, BASE, 0.2), place(PlaceKind::Rise, Vec2::new(100.0, 100.0), 0.4)];
    let alone = take_command_at(&cfg, &mut b, &mut inf, places.clone(), START, EXIT, None).expect("a radio post");
    let base = if alone == BASE { CAMP } else { BASE };

    // Act
    let post = take_command_at(&cfg, &mut b, &mut inf, places, START, EXIT, Some(base));

    // Assert
    let cmd = b.command.as_ref().expect("the commander");
    assert_eq!(post, Some(base), "the radio post stands in the base");
    assert_eq!(cmd.fob.map(|p| cmd.places[p].at), Some(base));
    assert_eq!(cmd.radio_post, cmd.fob);
}

#[test]
fn the_general_takes_no_place_nearer_a_factions_place_than_its_clearance_but_camps_and_depots() {
    // Arrange: a shrine with a rise, a camp and a depot inside its clearance, and a rise outside
    let cfg = shipped_config();
    let (mut inf, mut b) = four_bands(&cfg);
    let (shrine, clear) = (Vec2::new(100.0, 60.0), 40.0);
    b.keep_off = Some((shrine, clear));
    let (near, far) = (shrine + Vec2::new(clear - 5.0, 0.0), shrine + Vec2::new(clear + 5.0, 0.0));
    let places = vec![
        place(PlaceKind::Camp, BASE, 0.9),
        place(PlaceKind::Rise, near, 0.8),
        place(PlaceKind::Rise, far, 0.4),
        place(PlaceKind::Camp, shrine + Vec2::new(0.0, 10.0), 0.3),
        place(PlaceKind::Depot, shrine - Vec2::new(0.0, 10.0), 0.3),
    ];

    // Act
    take_command_at(&cfg, &mut b, &mut inf, places, START, EXIT, None);

    // Assert
    let kept: Vec<(PlaceKind, Vec2)> = b.command.as_ref().expect("the commander").places.iter().map(|p| (p.kind, p.at)).collect();
    assert!(!kept.iter().any(|k| k.1 == near), "the rise by the shrine is no place of the general's: {kept:?}");
    assert!(kept.iter().any(|k| k.1 == far), "the rise outside stays: {kept:?}");
    assert_eq!(kept.iter().filter(|k| matches!(k.0, PlaceKind::Camp | PlaceKind::Depot)).count(), 3, "camps and depots stay: {kept:?}");
}

#[test]
fn a_bands_post_of_rest_keeps_off_a_factions_place_by_its_clearance() {
    // Arrange: a camp at the clearance's edge, a band of its own on the camp: the next one rests on the rings round it
    let cfg = shipped_config();
    let r = Rules { combat: &cfg.combat, enemy: &cfg.enemy, ai: &cfg.ai, inf: &cfg.infantry, roles: &cfg.role, pc: &cfg.pathing, tank: &cfg.tank };
    let gap = cfg.ai.command.rest_gap_m;
    let (shrine, clear) = (Vec2::new(100.0, 100.0), 70.0);
    let camp = shrine + Vec2::new(clear, 0.0);
    let (inf, mut b) = four_bands(&cfg);
    (b.bands[0].wps, b.bands[0].post) = (vec![camp], Post::Camp);

    // Act: with the shrine kept off, and without
    b.keep_off = Some((shrine, clear));
    let off = b.rest_post(&r, &inf, 1, camp);
    b.keep_off = None;
    let free = b.rest_post(&r, &inf, 1, camp);

    // Assert: a ring's point either way, and off the shrine only when it is kept off (the first ring's first free
    // point is the one toward the shrine's side of the ring otherwise)
    assert!(off.distance(camp) >= gap && off.distance(camp) <= gap * 3.0 + 0.01, "on the rings: {off}");
    assert!(off.distance(shrine) >= clear, "off the shrine: {:.1} m", off.distance(shrine));
    assert!(free.distance(camp) >= gap, "on the rings: {free}");
    // inside the clearance itself: no ring's point is free of it, the place itself
    b.keep_off = Some((shrine, clear));
    let deep = shrine + Vec2::new(5.0, 0.0);
    b.bands[0].wps = vec![deep];
    assert_eq!(b.rest_post(&r, &inf, 1, deep), deep, "nowhere to go: the place itself");
}

#[test]
fn the_base_fallen_delays_the_next_hunters_on_the_clock_or_on_the_wave() {
    let cfg = shipped_config();
    let late = cfg.ai.command.base_wave_delay_s;

    // the Horde has not found us yet: its clock
    let (mut clock, mut wave) = (200.0f64, 0.0f32);
    base_delay(&mut clock, &mut wave, late);
    assert_eq!((clock, wave), (200.0 + f64::from(late), 0.0));

    // the hunters come already: the wait for the next wave
    let (mut clock, mut wave) = (0.0f64, 30.0f32);
    base_delay(&mut clock, &mut wave, late);
    assert_eq!((clock, wave), (0.0, 30.0 + late));
}

#[test]
fn a_stage_with_a_base_builds_it_round_the_raiders_camp_with_its_depot_in_the_yard() {
    // Arrange: the looks whose stages have an outpost (the plain's camp is at its tile's middle, the desert's and the
    // mountain's anywhere in it)
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let cfg = shipped_config();
    let shipped: ModCfg = toml::from_str(&std::fs::read_to_string(root.join("config/modules.toml")).expect("modules.toml")).expect("parses");

    for look in ["verde", "deserto", "montagna"] {
        let plain = ModCfg { force_look: Some(look.into()), ..shipped.clone() };
        let with_base = ModCfg { horde_base: true, ..plain.clone() };
        let mut bases = 0;
        for seed in 1..=4u32 {
            // Act
            let (_, land) = modular::build(&cfg, &with_base, seed, &mut |_| {}).expect("the stage generates");
            let (_, none) = modular::build(&cfg, &plain, seed, &mut |_| {}).expect("the stage generates");

            // Assert: no base when the stage has none; the base on a camp site, its depot within the yard, and its
            // wall and mast standing
            assert_eq!(none.made.base, None, "{look}, seed {seed}: a base on a stage that has none");
            let Some(base) = land.made.base.map(|c| Vec2::new(c[0] as f32, c[1] as f32)) else { continue };
            bases += 1;
            println!("{look}, seed {seed}: the base at {base}");
            let camps: Vec<Vec2> = land.sites.iter().filter(|s| s.kind == SiteKind::Camp).map(|s| Vec2::new(s.x as f32, s.z as f32)).collect();
            assert!(camps.iter().any(|c| c.distance(base) <= 1.0), "{look}, seed {seed}: the base at {base} is on no camp site: {camps:?}");
            let yard = shipped.tile_m as f32 * 0.5;
            assert!(land.depots.iter().any(|d| Vec2::from(*d).distance(base) <= yard), "{look}, seed {seed}: no depot in the yard, {:?}", land.depots);
            assert_eq!(land.depots.len(), none.depots.len() + 1, "{look}, seed {seed}: one depot more than the stage without the base");
        }
        assert!(bases > 0, "{look}: no stage with a base in four seeds");
    }
}
