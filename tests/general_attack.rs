//! Step G3b of design/ia-generale.md (§2.4): the attack in parts. With a general, in a fight one band of the rabble
//! charges at a time, the one sent to flank before the one engaged longest, and the others fix from farther off; a
//! camp's band holds its camp; without a general each band charges on its own, as before. A group that has fixed for
//! `gen_stall_s` with nothing changed gets a flank. The shipped `[ai]` values; the rules called alone, then two bands
//! on a flat grid.

use std::path::PathBuf;

use bevy::prelude::*;
use rustline::{
    config::GameConfig,
    systems::{
        ai::{Contact, Part, Post, Why},
        combat::{Battle, Notice, Rules, TargetId},
        command::{BandRole, BandView, Command, Place, PlaceKind, Task, decide},
        infantry::{Infantry, Side, Soldier, Squad},
        pathing::NavGrid,
        tank::{Ground, Tank},
    },
};

const DT: f32 = 1.0 / 60.0;
const START: Vec2 = Vec2::new(5.0, 100.0);
const EXIT: Vec2 = Vec2::new(195.0, 100.0);
/// The fight time of the tests' first thought, and the time of a report it calls fresh.
const NOW: f32 = 100.0;
const JUST: f32 = 99.0;
/// The men of a band, and of one too small to flank.
const BAND: usize = 4;
const SMALL: usize = 3;
/// Where the squad of ours is reported.
const FIGHT: Vec2 = Vec2::new(50.0, 100.0);
/// Far from everything: where the tank stands when it must not count.
const AWAY: Vec2 = Vec2::new(195.0, 5.0);

fn shipped_config() -> GameConfig {
    GameConfig::load(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("config/game.toml")).expect("config/game.toml loads")
}

fn place(kind: PlaceKind, x: f32, z: f32) -> Place {
    Place { kind, at: Vec2::new(x, z), face: 0.0, value: 0.5 }
}

/// A band of `alive` riflemen at ease at (x, z), free to be sent.
fn band(x: f32, z: f32, alive: usize) -> BandView {
    BandView { at: Vec2::new(x, z), alive, anti_tank: false, engaged: None, broken: false, waiting: false, role: BandRole::Rifles, bound: false }
}

/// A report of something seen at `at` at fight time `t`.
fn seen(at: Vec2, t: f32) -> Contact {
    Contact { at, err_m: 5.0, t, seen: true, why: Why::Seen }
}

fn men(bands: &[BandView]) -> usize {
    bands.iter().map(|b| b.alive).sum()
}

/// A general of level 1 (who orders no flank of his own) with a camp behind; the first of `bands`, in reserve like the
/// others, is sent to look at [`FIGHT`] and fights there since [`NOW`].
fn a_band_fixing(cfg: &GameConfig, mut bands: Vec<BandView>) -> (Command, Vec<BandView>) {
    let tasks: Vec<Option<Task>> = bands.iter().map(|_| Some(Task::Reserve(0))).collect();
    let mut cmd = Command { level: 1, places: vec![place(PlaceKind::Camp, 180.0, 100.0)], base: tasks.clone(), tasks, start: START, exit: EXIT, ..Default::default() };
    let orders = decide(&cfg.ai.command, &mut cmd, &[seen(FIGHT, JUST)], &[], &bands, men(&bands), NOW);
    assert_eq!(orders, vec![(0, Task::Hunt(FIGHT))], "the nearest band goes to look");
    cmd.tasks[0] = Some(Task::Hunt(FIGHT));
    bands[0].at = FIGHT + Vec2::new(20.0, 0.0);
    bands[0].engaged = Some(NOW);
    (cmd, bands)
}

#[test]
fn a_group_that_fixes_for_the_stall_time_with_nothing_changed_gets_a_fresh_band_round_the_foe() {
    // Arrange
    let cfg = shipped_config();
    let k = &cfg.ai.command;
    let (mut cmd, bands) = a_band_fixing(&cfg, vec![band(70.0, 100.0, BAND), band(120.0, 100.0, BAND)]);

    // Act: just short of the stall, then past it; our squad reported all along
    let early = decide(k, &mut cmd, &[seen(FIGHT, NOW + k.stall_s - 2.0)], &[], &bands, men(&bands), NOW + k.stall_s - 1.0);
    let stalled = decide(k, &mut cmd, &[seen(FIGHT, NOW + k.stall_s)], &[], &bands, men(&bands), NOW + k.stall_s + 1.0);

    // Assert: the reserve goes round, though a level-1 general orders no flank of his own
    assert!(early.is_empty(), "not before stall_s: {early:?}");
    assert!(matches!(stalled[..], [(1, Task::Flank(c, _))] if c == FIGHT), "{stalled:?}");

    // Act: the flank on its way, the next thought
    cmd.tasks[1] = Some(Task::Flank(FIGHT, 1.0));
    let after = decide(k, &mut cmd, &[seen(FIGHT, NOW + k.stall_s + 5.0)], &[], &bands, men(&bands), NOW + k.stall_s + 6.0);

    // Assert
    assert!(after.is_empty(), "one flank at a time: {after:?}");
}

#[test]
fn a_group_whose_men_changed_is_not_stalled_until_the_stall_time_has_passed_again() {
    // Arrange: a man of the fixing band falls 10 s before the stall time
    let cfg = shipped_config();
    let k = &cfg.ai.command;
    let (mut cmd, mut bands) = a_band_fixing(&cfg, vec![band(70.0, 100.0, BAND + 1), band(120.0, 100.0, BAND)]);
    let fell = NOW + k.stall_s - 10.0;
    bands[0].alive = BAND;
    decide(k, &mut cmd, &[seen(FIGHT, fell - 1.0)], &[], &bands, men(&bands), fell);

    // Act
    let soon = decide(k, &mut cmd, &[seen(FIGHT, NOW + k.stall_s)], &[], &bands, men(&bands), NOW + k.stall_s + 1.0);
    let later = decide(k, &mut cmd, &[seen(FIGHT, fell + k.stall_s)], &[], &bands, men(&bands), fell + k.stall_s + 1.0);

    // Assert
    assert!(soon.is_empty(), "something changed 11 s ago: {soon:?}");
    assert!(matches!(later[..], [(1, Task::Flank(..))]), "{later:?}");
}

#[test]
fn with_no_fresh_band_to_send_the_stalled_groups_own_band_goes_round_if_it_has_the_men() {
    // Arrange: the only other band is too small to flank
    let cfg = shipped_config();
    let k = &cfg.ai.command;
    let (mut cmd, bands) = a_band_fixing(&cfg, vec![band(70.0, 100.0, BAND), band(120.0, 100.0, SMALL)]);

    // Act
    let orders = decide(k, &mut cmd, &[seen(FIGHT, NOW + k.stall_s)], &[], &bands, men(&bands), NOW + k.stall_s + 1.0);

    // Assert: it moves itself, engaged as it is
    assert!(matches!(orders[..], [(0, Task::Flank(c, _))] if c == FIGHT), "{orders:?}");

    // Arrange: the fixing band too small as well
    let (mut cmd, bands) = a_band_fixing(&cfg, vec![band(70.0, 100.0, SMALL), band(120.0, 100.0, SMALL)]);

    // Act
    let none = decide(k, &mut cmd, &[seen(FIGHT, NOW + k.stall_s)], &[], &bands, men(&bands), NOW + k.stall_s + 1.0);

    // Assert
    assert!(none.is_empty(), "nobody has the men to go round: {none:?}");
}

// ---- whose turn it is to charge, in the fight ---------------------------------------------------------------------------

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

/// Where our three men stand, and the two bands 20 m south of them, 16 m apart.
const OURS: Vec2 = Vec2::new(100.0, 120.0);
const WEST: Vec2 = Vec2::new(92.0, 100.0);
const EAST: Vec2 = Vec2::new(108.0, 100.0);

/// Our three men (squad 0), unhurt by anything and holding their fire, and two bands of four of the rabble (squads 1
/// and 2, bands 0 and 1) that have seen them and fire; no general.
fn two_bands(cfg: &GameConfig) -> (Infantry, Battle, Tank) {
    let hp = cfg.infantry.hp;
    let ours = (0..3)
        .map(|k| {
            let mut m = Soldier::new(0, OURS + Vec2::new(k as f32 * 1.5 - 1.5, 0.0), 1.0, std::f32::consts::PI, hp * 100.0);
            m.cool = 1e9;
            m
        })
        .collect();
    let raiders = |at: Vec2| (0..BAND).map(|i| Soldier::new(0, at + Vec2::new(i as f32 * 0.2, 0.0), 1.0, 0.0, hp)).collect();
    let inf = Infantry {
        squads: vec![Squad::new(Side::Player, ours), Squad::new(Side::Raider, raiders(WEST)), Squad::new(Side::Raider, raiders(EAST))],
        nav: NavGrid::flat(200, 1.0),
        selected: None,
        links: Default::default(),
    };
    let mut b = Battle::new(&cfg.combat, 7);
    for (k, at) in [WEST, EAST].into_iter().enumerate() {
        b.add_band(&cfg.ai, k + 1, BAND, 1, vec![at]);
        b.bands[k].leader = 0;
        let t = b.t;
        b.bands[k].notice.push(Notice { target: TargetId::Squad(0), m: 100.0, rate: 0.0, rate_t: t, from: None, at: Vec2::ZERO });
    }
    let mut tank = Tank::spawn(&cfg.tank, &Flat, 200.0).expect("the tank on flat ground");
    tank.pos = AWAY;
    (inf, b, tank)
}

/// A general of level 1 over a camp far behind, who deployed the two bands in reserve there and has given no task
/// since.
fn general() -> Command {
    let tasks = vec![Some(Task::Reserve(0)); 2];
    Command { level: 1, places: vec![place(PlaceKind::Camp, 100.0, 20.0)], base: tasks.clone(), tasks, start: START, exit: EXIT, ..Default::default() }
}

/// The fight for `secs` seconds, the men walking: for each band, whether one of its men ever charged; and the most
/// bands that had men charging at the same instant.
fn fight(cfg: &GameConfig, inf: &mut Infantry, b: &mut Battle, tank: &Tank, secs: f32) -> ([bool; 2], usize) {
    let r = rules(cfg);
    let (mut ever, mut together) = ([false; 2], 0);
    let mut t = 0.0;
    while t < secs {
        inf.walk_all(&cfg.infantry, &cfg.role, &cfg.pathing, |_| 1.0, DT);
        b.step(&r, inf, tank, None, DT);
        t += DT;
        let charging: Vec<bool> = (0..2).map(|k| b.bands[k].parts.iter().enumerate().any(|(i, p)| *p == Part::Charge && inf.squads[k + 1].soldiers[i].alive())).collect();
        (ever[0], ever[1]) = (ever[0] | charging[0], ever[1] | charging[1]);
        together = together.max(charging.iter().filter(|c| **c).count());
    }
    (ever, together)
}

fn middle(inf: &Infantry, s: usize) -> Vec2 {
    let alive: Vec<Vec2> = inf.squads[s].soldiers.iter().filter(|m| m.alive()).map(|m| m.pos).collect();
    alive.iter().sum::<Vec2>() / alive.len().max(1) as f32
}

#[test]
fn without_a_general_both_bands_of_the_rabble_charge_together() {
    // Arrange
    let cfg = shipped_config();
    let (mut inf, mut b, tank) = two_bands(&cfg);

    // Act
    let (ever, together) = fight(&cfg, &mut inf, &mut b, &tank, 30.0);

    // Assert: the rule of before the general (the duels' bench, the sandbox)
    assert_eq!((ever, together), ([true, true], 2));
}

#[test]
fn with_a_general_one_band_charges_and_the_other_fixes_from_where_it_stands() {
    // Arrange
    let cfg = shipped_config();
    let (mut inf, mut b, tank) = two_bands(&cfg);
    b.command = Some(general());

    // Act
    let (ever, together) = fight(&cfg, &mut inf, &mut b, &tank, 40.0);

    // Assert: the band engaged first (the first of two engaged together) goes in, the other holds its fire line
    assert_eq!((ever, together), ([true, false], 1), "one at a time");
    assert!(b.bands[1].fix && b.bands[1].task == "fissa", "the other fixes: {} {}", b.bands[1].fix, b.bands[1].task);
    assert!(middle(&inf, 1).distance(OURS) < 8.0, "the charge reaches us: {:.1} m", middle(&inf, 1).distance(OURS));
    assert!(middle(&inf, 2).distance(OURS) > 14.0, "the fire base stays off: {:.1} m", middle(&inf, 2).distance(OURS));
}

#[test]
fn the_band_sent_to_flank_charges_before_the_one_engaged_longest() {
    // Arrange: the general has sent the second band round
    let cfg = shipped_config();
    let (mut inf, mut b, tank) = two_bands(&cfg);
    let mut cmd = general();
    cmd.tasks[1] = Some(Task::Flank(OURS, 1.0));
    b.command = Some(cmd);

    // Act
    let (ever, together) = fight(&cfg, &mut inf, &mut b, &tank, 40.0);

    // Assert
    assert_eq!((ever, together), ([false, true], 1), "the flanker assaults, the fire base stays where it is");
}

#[test]
fn a_camps_own_band_never_charges_out_of_its_camp_under_a_general() {
    // Arrange: the first band is its camp's garrison
    let cfg = shipped_config();
    let (mut inf, mut b, tank) = two_bands(&cfg);
    b.bands[0].post = Post::Camp;
    b.command = Some(general());

    // Act
    let (ever, together) = fight(&cfg, &mut inf, &mut b, &tank, 40.0);

    // Assert: the turn passes to the other band
    assert_eq!((ever, together), ([false, true], 1));
}

#[test]
fn a_band_the_general_did_not_deploy_charges_on_its_own_as_before() {
    // Arrange: the second band is a wave of the clock, come in after the deployment
    let cfg = shipped_config();
    let (mut inf, mut b, tank) = two_bands(&cfg);
    let mut cmd = general();
    cmd.base[1] = None;
    cmd.tasks[1] = Some(Task::Hunt(OURS));
    b.command = Some(cmd);

    // Act
    let (ever, together) = fight(&cfg, &mut inf, &mut b, &tank, 30.0);

    // Assert: the stage's band takes its turn, the wave does not wait for one (until the general commands the waves)
    assert_eq!((ever, together), ([true, true], 2));
    assert!(!b.bands[1].fix);
}

/// The two bands that fight, and a third (squad 3, band 2) far off that the general has just told to go round our
/// men; all three deployed.
fn two_bands_and_a_flank_on_its_way(cfg: &GameConfig) -> (Infantry, Battle, Tank, Vec2) {
    let (mut inf, mut b, tank) = two_bands(cfg);
    let far = Vec2::new(170.0, 30.0);
    inf.squads.push(Squad::new(Side::Raider, (0..BAND).map(|i| Soldier::new(0, far + Vec2::new(i as f32 * 0.2, 0.0), 1.0, 0.0, cfg.infantry.hp)).collect()));
    b.add_band(&cfg.ai, 3, BAND, 1, vec![far]);
    let mut cmd = general();
    cmd.base.push(Some(Task::Reserve(0)));
    cmd.tasks.push(Some(Task::Reserve(0)));
    b.command = Some(cmd);
    b.apply_task(&rules(cfg), &mut inf, 2, Task::Flank(OURS, 1.0));
    (inf, b, tank, far)
}

#[test]
fn while_a_band_sent_round_is_on_its_way_the_bands_that_fight_fix_and_wait_for_it() {
    // Arrange
    let cfg = shipped_config();
    let (mut inf, mut b, tank, _) = two_bands_and_a_flank_on_its_way(&cfg);

    // Act: well past the time the rabble charges on its own, short of the flank's arrival
    let (ever, together) = fight(&cfg, &mut inf, &mut b, &tank, 20.0);

    // Assert
    assert_eq!((ever, together), ([false, false], 0), "the fire bases hold while the flank comes round");
    assert!(b.bands[0].fix && b.bands[1].fix);
}

#[test]
fn a_flank_that_does_not_come_is_waited_for_no_longer_than_the_assault_and_the_stall() {
    // Arrange: the band sent round walks about far off and never gets there (one that stood still would be called
    // back after `search_s`, design/ia-generale.md §2.4)
    let cfg = shipped_config();
    let k = &cfg.ai.command;
    let (mut inf, mut b, tank, far) = two_bands_and_a_flank_on_its_way(&cfg);
    let wait = k.assault_s + k.stall_s;
    let mut charged_at = None;
    let mut t = 0.0;

    // Act
    while t < wait + 15.0 {
        let (ever, _) = fight(&cfg, &mut inf, &mut b, &tank, 0.5);
        t += 0.5;
        for m in &mut inf.squads[3].soldiers {
            m.pos = far + Vec2::from_angle(t * 0.1) * 10.0;
        }
        if charged_at.is_none() && ever[0] {
            charged_at = Some(t);
        }
    }

    // Assert: then the band engaged longest takes the turn
    let at = charged_at.expect("the first band charges in the end");
    assert!(at >= wait - 1.0 && at <= wait + 6.0, "after assault_s + stall_s = {wait:.0} s: {at:.1} s");
}
