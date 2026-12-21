//! Step G5d of design/ia-generale.md (§4): the Horde's prison. The prisoners are a squad of ours held in a cage by a
//! camp or in the base: a ward, unarmed, no target to anybody. The cage opens as a depot is taken (no defender left
//! by it, one of ours at it for the take's time); with the stage's alarm on for `prison_move_s`, the general in touch
//! and a defender by the cage, the Horde takes them away. The shipped `[ai]` values; the fight stepped with nobody
//! walking.

use std::path::PathBuf;

use bevy::prelude::*;
use rustline::{
    campaign::{
        catalog::Catalog,
        sector::{base_fall_scrap, base_kinds, base_prisoners, freed_ranks},
    },
    config::GameConfig,
    content::data::load,
    presentation::interface::{fog_cfg, fog_eyes},
    systems::{
        ai::{Contact, Why},
        combat::{Battle, PrisonEnd, Rules, field_eyes},
        command::{Alert, Command, Place, PlaceKind, prison_clock},
        infantry::{Infantry, Side, Soldier, Squad},
        pathing::NavGrid,
        tank::{Ground, Tank},
    },
    world::{
        modular::{self, ModCfg},
        plot::SiteKind,
    },
};

const DT: f32 = 1.0 / 60.0;
const START: Vec2 = Vec2::new(5.0, 100.0);
const EXIT: Vec2 = Vec2::new(195.0, 100.0);
/// The camp with the radio post, the cage beside it, and a corner far from everything.
const CAMP: Vec2 = Vec2::new(150.0, 150.0);
const CAGE: Vec2 = Vec2::new(156.0, 150.0);
const AWAY: Vec2 = Vec2::new(10.0, 10.0);
/// The squads of [`field`]: ours, the raiders, the prisoners.
const PRISONERS: usize = 2;

fn shipped_config() -> GameConfig {
    GameConfig::load(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("config/game.toml")).expect("config/game.toml loads")
}

/// Flat ground 200 m square.
struct Flat;
impl Ground for Flat {
    fn sample(&self, x: f32, z: f32) -> Option<(f32, f32)> {
        ((0.0..200.0).contains(&x) && (0.0..200.0).contains(&z)).then_some((1.0, 0.0))
    }
}

fn rules(cfg: &GameConfig) -> Rules<'_> {
    Rules { combat: &cfg.combat, enemy: &cfg.enemy, ai: &cfg.ai, inf: &cfg.infantry, roles: &cfg.role, pc: &cfg.pathing, tank: &cfg.tank }
}

/// One man of ours at `ours` and two raiders at `theirs`, all holding their fire; two prisoners in the cage; the tank
/// parked at [`AWAY`]; a general over the camp, its radio post there.
fn field(cfg: &GameConfig, ours: Vec2, theirs: Vec2) -> (Infantry, Battle, Tank) {
    let hp = cfg.infantry.hp;
    let quiet = |p: Vec2| {
        let mut m = Soldier::new(0, p, 1.0, 0.0, hp);
        m.cool = 1e9;
        m
    };
    let mut inf = Infantry {
        squads: vec![
            Squad::new(Side::Player, vec![quiet(ours)]),
            Squad::new(Side::Raider, (0..2).map(|i| quiet(theirs + Vec2::new(i as f32 * 0.4, 0.0))).collect()),
            Squad::new(Side::Player, (0..2).map(|i| quiet(CAGE + Vec2::new(i as f32 * 0.8 - 0.4, 0.0))).collect()),
        ],
        nav: NavGrid::flat(200, 1.0),
        selected: None,
        links: Default::default(),
    };
    let mut b = Battle::new(&cfg.combat, 7);
    b.add_band(&cfg.ai, 1, 2, 2, vec![theirs]);
    b.command = Some(Command { level: 1, places: vec![Place { kind: PlaceKind::Camp, at: CAMP, face: 0.0, value: 0.5 }], radio_post: Some(0), start: START, exit: EXIT, ..Default::default() });
    b.set_prison(&mut inf, CAGE, PRISONERS, false);
    let mut tank = Tank::spawn(&cfg.tank, &Flat, 200.0).expect("the tank on flat ground");
    tank.pos = AWAY;
    (inf, b, tank)
}

/// `secs` seconds of the fight, nobody walking; with `alarm`, a report of ours on the general's board every second
/// (far from the cage), so the stage's alarm stays on.
fn run(cfg: &GameConfig, inf: &mut Infantry, b: &mut Battle, tank: &Tank, secs: f32, alarm: bool) {
    let r = rules(cfg);
    let (mut t, mut next) = (0.0, 0.0);
    while t < secs {
        if alarm && t >= next {
            let now = b.t;
            b.board.push(Contact { at: Vec2::new(60.0, 60.0), err_m: 0.0, t: now, seen: true, why: Why::Seen });
            next += 1.0;
        }
        b.step(&r, inf, tank, None, DT);
        t += DT;
    }
}

fn end(b: &Battle) -> Option<PrisonEnd> {
    b.prison.as_ref().expect("a prison").end
}

fn said(b: &Battle, part: &str) -> bool {
    b.radio.iter().any(|l| l.text.to_lowercase().contains(part))
}

fn prisoners_alive(inf: &Infantry) -> usize {
    inf.squads[PRISONERS].soldiers.iter().filter(|m| m.alive()).count()
}

#[test]
fn the_moves_clock_runs_with_the_alarm_on_the_general_in_touch_and_a_defender_by_the_cage() {
    let cfg = shipped_config();
    let k = &cfg.ai.command;
    assert_eq!(prison_clock(k, 10.0, Alert::Alarm, true, 1, 0.5), 10.5, "alarm, in touch, a defender: it runs");
    assert_eq!(prison_clock(k, 10.0, Alert::Battle, true, 2, 0.5), 10.5, "a battle is an alarm too");
    assert_eq!(prison_clock(k, 10.0, Alert::Quiet, true, 1, 0.5), 0.0, "the stage quiet again: back to zero");
    assert_eq!(prison_clock(k, 10.0, Alert::Alarm, false, 1, 0.5), 10.0, "the radio post cut: nobody orders the move");
    assert_eq!(prison_clock(k, 10.0, Alert::Alarm, true, 0, 0.5), 10.0, "no defender by the cage: nobody to move them");
}

#[test]
fn the_prisoners_are_wards_unarmed_and_still_in_the_cage() {
    let cfg = shipped_config();
    let (inf, b, _) = field(&cfg, AWAY, CAMP);

    let q = &inf.squads[PRISONERS];
    assert!(q.ward && q.side == Side::Player, "ours, not ours to command");
    assert!(q.soldiers.iter().all(|m| m.yielded && m.hold), "no target, and still");
    assert_eq!(end(&b), None);
}

#[test]
fn the_prisoners_in_the_cage_are_no_eyes_of_ours_until_they_are_free() {
    // Arrange: the tank by the cage, so its radio hears every man of ours there
    let cfg = shipped_config();
    let content = load(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("data")).expect("data/ loads").0;
    let fc = fog_cfg(&content, None, None);
    let (mut inf, mut b, mut tank) = field(&cfg, AWAY, CAMP);
    tank.pos = CAGE + Vec2::new(10.0, 0.0);
    let theirs = |inf: &Infantry| fog_eyes(&cfg, &fc, inf, Some(&tank), &[]).iter().filter(|e| e.by.map(|(s, _)| s) == Some(PRISONERS)).count();
    // (and the fight's own list of our eyes, used where the fog gives none)
    let in_fight = |inf: &Infantry| field_eyes(&rules(&cfg), inf, &tank, true).iter().filter(|e| e.by.map(|(s, _)| s) == Some(PRISONERS)).count();

    // Act, assert: held, they show us nothing of the camp round them
    assert_eq!(theirs(&inf), 0, "a prisoner in the cage is not a lookout of ours");
    assert_eq!(in_fight(&inf), 0, "nor in the fight's own list");

    // Act, assert: free, they see for us as any man of ours
    b.prison_open(&mut inf);
    assert_eq!((theirs(&inf), in_fight(&inf)), (PRISONERS, PRISONERS));
}

#[test]
fn the_cage_opens_with_no_defender_left_and_one_of_ours_at_it_for_the_take_time() {
    // Arrange: our man by the cage, the raiders far
    let cfg = shipped_config();
    let k = &cfg.ai.command;
    let (mut inf, mut b, tank) = field(&cfg, CAGE + Vec2::new(k.struct_take_m - 1.0, 0.0), AWAY + Vec2::new(40.0, 0.0));

    // Act, assert: not before the take's time, then free men of ours
    run(&cfg, &mut inf, &mut b, &tank, k.struct_take_s - 0.5, false);
    assert_eq!(end(&b), None, "not before the take's time");
    run(&cfg, &mut inf, &mut b, &tank, 1.0, false);

    assert_eq!(end(&b), Some(PrisonEnd::Freed));
    let q = &inf.squads[PRISONERS];
    assert!(!q.ward && q.soldiers.iter().all(|m| m.alive() && !m.yielded && !m.hold), "a squad of ours to command");
    assert!(said(&b, "gabbia aperta"), "said on the radio: {:?}", b.radio.last());
}

#[test]
fn a_defender_by_the_cage_keeps_it_shut() {
    let cfg = shipped_config();
    let k = &cfg.ai.command;
    let (mut inf, mut b, tank) = field(&cfg, CAGE + Vec2::new(k.struct_take_m - 1.0, 0.0), CAGE - Vec2::new(k.struct_guard_m - 1.0, 0.0));

    run(&cfg, &mut inf, &mut b, &tank, k.struct_take_s * 2.0, false);

    assert_eq!(end(&b), None);
    assert!(inf.squads[PRISONERS].ward);
}

#[test]
fn the_alarm_on_for_the_moves_time_with_a_defender_by_the_cage_takes_the_prisoners_away() {
    // Arrange: the raiders by the cage, our man far; reports of ours keep the alarm on
    let cfg = shipped_config();
    let k = &cfg.ai.command;
    let (mut inf, mut b, tank) = field(&cfg, AWAY, CAGE - Vec2::new(4.0, 0.0));
    let think = k.think_s.iter().copied().fold(0.0, f32::max);

    // Act, assert: warned at half the time, held until the time is up, then gone with no body
    run(&cfg, &mut inf, &mut b, &tank, k.prison_move_s - 5.0, true);
    assert_eq!(end(&b), None, "not before the move's time");
    assert!(said(&b, "portare via"), "warned at half the time: {:?}", b.radio.last());
    assert_eq!(prisoners_alive(&inf), 2);
    run(&cfg, &mut inf, &mut b, &tank, think + 10.0, true);

    assert_eq!(end(&b), Some(PrisonEnd::Moved));
    assert_eq!(prisoners_alive(&inf), 0, "gone from the map");
    assert!(inf.squads[PRISONERS].soldiers.iter().all(|m| m.dead_s == f32::MAX), "and no body left behind");
    assert!(said(&b, "portato via"), "said on the radio: {:?}", b.radio.last());
}

#[test]
fn with_the_radio_post_cut_nobody_orders_the_prisoners_away() {
    // Arrange: the alarm on and the clock of the move running
    let cfg = shipped_config();
    let k = &cfg.ai.command;
    let (mut inf, mut b, tank) = field(&cfg, AWAY, CAGE - Vec2::new(4.0, 0.0));
    run(&cfg, &mut inf, &mut b, &tank, k.prison_move_s * 0.4, true);
    let before = b.prison.as_ref().expect("a prison").alarm_s;
    assert!(before > 0.0, "the clock runs with the alarm on");

    // Act: the radio post cut, and the alarm goes on well past the move's time
    assert!(b.radio_down(), "the radio post cut");
    run(&cfg, &mut inf, &mut b, &tank, k.prison_move_s * 1.5, true);

    // Assert: the clock waits where it was
    assert_eq!(end(&b), None);
    assert_eq!(b.prison.as_ref().expect("a prison").alarm_s, before);
    assert_eq!(prisoners_alive(&inf), 2);
}

#[test]
fn on_a_quiet_stage_the_prisoners_stay_in_the_cage() {
    let cfg = shipped_config();
    let k = &cfg.ai.command;
    let (mut inf, mut b, tank) = field(&cfg, AWAY, CAGE - Vec2::new(4.0, 0.0));

    run(&cfg, &mut inf, &mut b, &tank, k.prison_move_s * 1.5, false);

    assert_eq!(end(&b), None);
    assert_eq!(b.prison.as_ref().map(|p| p.alarm_s), Some(0.0), "the clock never ran");
}

#[test]
fn the_prisoners_all_dead_end_the_prison() {
    let cfg = shipped_config();
    let (mut inf, mut b, tank) = field(&cfg, AWAY, CAMP);
    inf.squads[PRISONERS].soldiers.iter_mut().for_each(|m| m.hp = 0.0);

    run(&cfg, &mut inf, &mut b, &tank, 0.1, false);

    assert_eq!(end(&b), Some(PrisonEnd::Dead));
}

#[test]
fn a_cage_opened_by_hand_frees_them_once_and_not_after_they_are_gone() {
    // the campaign opens the cage when its camp falls
    let cfg = shipped_config();
    let (mut inf, mut b, _) = field(&cfg, AWAY, CAMP);

    b.prison_open(&mut inf);
    let lines = b.radio.len();
    b.prison_open(&mut inf);

    assert_eq!(end(&b), Some(PrisonEnd::Freed));
    assert_eq!(b.radio.len(), lines, "said once");

    // taken away first: there is nobody to free
    let (mut inf, mut b, _) = field(&cfg, AWAY, CAMP);
    b.prison.as_mut().expect("a prison").end = Some(PrisonEnd::Moved);
    b.prison_open(&mut inf);
    assert_eq!(end(&b), Some(PrisonEnd::Moved));
    assert!(inf.squads[PRISONERS].ward, "still the Horde's");
}

#[test]
fn a_stage_with_prisoners_has_the_cage_by_the_raiders_camp_and_in_the_base() {
    // Arrange: the looks whose stages have an outpost
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let cfg = shipped_config();
    let shipped: ModCfg = toml::from_str(&std::fs::read_to_string(root.join("config/modules.toml")).expect("modules.toml")).expect("parses");

    for look in ["verde", "deserto", "montagna"] {
        let plain = ModCfg { force_look: Some(look.into()), ..shipped.clone() };
        let (mut by_camp, mut in_base) = (0, 0);
        for seed in 1..=3u32 {
            // Act: the stage alone, with prisoners, and with a base and its prisoners
            let (_, none) = modular::build(&cfg, &plain, seed, &mut |_| {}).expect("the stage generates");
            let (_, held) = modular::build(&cfg, &ModCfg { prison: true, ..plain.clone() }, seed, &mut |_| {}).expect("the stage generates");
            let (_, base) = modular::build(&cfg, &ModCfg { prison: true, horde_base: true, ..plain.clone() }, seed, &mut |_| {}).expect("the stage generates");

            // Assert: no cage on a stage with no prisoners; the cage beside a camp site, clear of its house
            assert_eq!(none.made.prison, None, "{look}, seed {seed}: a cage on a stage with no prisoners");
            for (land, n) in [(&held, &mut by_camp), (&base, &mut in_base)] {
                let Some(cage) = land.made.prison.map(|c| Vec2::new(c[0] as f32, c[1] as f32)) else { continue };
                *n += 1;
                let d = land.sites.iter().filter(|s| s.kind == SiteKind::Camp).map(|s| Vec2::new(s.x as f32, s.z as f32).distance(cage)).fold(f32::INFINITY, f32::min);
                assert!((5.0..=9.0).contains(&d), "{look}, seed {seed}: the cage {d:.1} m from the camp");
            }
            if let Some(b) = base.made.base {
                assert!(base.made.prison.is_none_or(|c| Vec2::new((c[0] - b[0]) as f32, (c[1] - b[1]) as f32).length() <= 9.0), "{look}, seed {seed}: the base's cage is in its yard");
            }
        }
        assert!(by_camp > 0 && in_base > 0, "{look}: cages by a camp {by_camp}, in a base {in_base}, in three seeds");
    }
}

/// The sectors' seeds of the tests on what a base holds.
const SECTORS: std::ops::RangeInclusive<u64> = 1..=400;

fn catalog() -> Catalog {
    Catalog::from_content(&load(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("data")).expect("data/ loads").0)
}

#[test]
fn a_base_holds_one_to_three_prisoners_or_a_hoard_of_scrap_by_the_sectors_dice() {
    // Arrange
    let cat = catalog();
    let rule = |k: &str| cat.r(&format!("campaign.{k}"));
    let (lo, hi, chance) = (rule("base_prison_min") as usize, rule("base_prison_max") as usize, rule("base_prison_chance"));

    // Act
    let held: Vec<Option<usize>> = SECTORS.map(|s| base_prisoners(&cat, s)).collect();

    // Assert
    assert!(held.contains(&None), "some bases hold a hoard of scrap, not prisoners");
    assert!(held.iter().flatten().all(|n| (lo..=hi).contains(n)), "from {lo} to {hi} prisoners: {held:?}");
    for n in lo..=hi {
        assert!(held.contains(&Some(n)), "some base holds {n}");
    }
    let share = held.iter().flatten().count() as f64 / held.len() as f64;
    assert!((share - chance).abs() < 0.1, "prisoners in {share:.2} of the bases, the rule says {chance}");
    assert_eq!(base_prisoners(&cat, 7), base_prisoners(&cat, 7), "the same sector, the same base");
}

#[test]
fn the_specialist_is_always_among_a_bases_prisoners() {
    assert_eq!(base_kinds(1, "sniper"), ["sniper"], "one prisoner: the specialist");
    assert_eq!(base_kinds(3, "medic"), ["recruit", "recruit", "medic"]);
}

#[test]
fn a_base_with_no_prisoners_pays_its_hoard_when_it_falls() {
    let cat = catalog();
    let (fall, hoard) = (cat.r("economy.scrap_base") as i32, cat.r("economy.scrap_base_hoard") as i32);
    assert!(hoard > 0, "the shipped hoard is worth something");
    assert_eq!(base_fall_scrap(&cat, false), fall, "prisoners in the cage: the fall's scrap alone");
    assert_eq!(base_fall_scrap(&cat, true), fall + hoard);
}

#[test]
fn only_the_specialist_freed_from_a_base_joins_with_a_level() {
    const RANK: u32 = 1;
    let kinds: Vec<String> = ["recruit", "recruit", "sniper"].map(String::from).to_vec();
    assert_eq!(freed_ranks(&kinds, true, RANK), [0, 0, RANK], "from a base: the specialist alone");
    assert_eq!(freed_ranks(&kinds, false, RANK), [0, 0, 0], "from a camp: nobody");
}
