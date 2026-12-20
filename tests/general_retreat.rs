//! Step G3a of design/ia-generale.md (§2.4, §4.1): how an attack ends. A group that has lost `gen_break_loss` of its
//! men breaks contact; who falls back goes to the Horde's nearest structure standing, to the next one if that falls,
//! and joins its defenders; the general leaves the fight alone for `gen_lull_s` and its cap rises; a band sent to a
//! point where nobody is goes back to its task. The shipped `[ai]` values; the rules called alone, then a band on a
//! flat grid.

use std::path::PathBuf;

use bevy::prelude::*;
use rustline::{
    config::GameConfig,
    systems::{
        ai::{BandState, Contact, Post, Why},
        combat::{Battle, Rules},
        command::{BandRole, BandView, Command, Place, PlaceKind, Task, commit_cap, decide},
        infantry::{Infantry, Side, Soldier, Squad},
        pathing::NavGrid,
        tank::{Ground, Tank},
    },
};

const DT: f32 = 1.0 / 60.0;
/// The player comes in on the west, the exit is on the east.
const START: Vec2 = Vec2::new(5.0, 100.0);
const EXIT: Vec2 = Vec2::new(195.0, 100.0);
/// The fight time of the tests' first thought, and the time of a report it calls fresh.
const NOW: f32 = 100.0;
const JUST: f32 = 99.0;
/// The men of a band.
const BAND: usize = 4;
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

/// A commander of `level` over `places`, its bands on `tasks`, which is also their deployment.
fn command(level: u8, places: Vec<Place>, tasks: &[Task]) -> Command {
    let tasks: Vec<Option<Task>> = tasks.iter().copied().map(Some).collect();
    Command { level, places, base: tasks.clone(), tasks, start: START, exit: EXIT, ..Default::default() }
}

fn men(bands: &[BandView]) -> usize {
    bands.iter().map(|b| b.alive).sum()
}

#[test]
fn camps_depots_and_the_radio_post_are_structures_until_they_are_taken_or_cut() {
    // Arrange
    let mut cmd = command(1, vec![place(PlaceKind::Camp, 100.0, 100.0), place(PlaceKind::Choke, 60.0, 100.0), place(PlaceKind::Depot, 150.0, 60.0), place(PlaceKind::Town, 150.0, 150.0)], &[]);
    cmd.radio_post = Some(3);

    // Act / Assert: a narrow is no structure; the town is one as the radio post
    assert_eq!((0..4).map(|p| cmd.standing(p)).collect::<Vec<_>>(), [true, false, true, true]);

    // Act: the camp falls, the radio post is cut
    cmd.structure_down(Vec2::new(104.0, 100.0), 12.0);
    cmd.cut = true;

    // Assert
    assert_eq!((0..4).map(|p| cmd.standing(p)).collect::<Vec<_>>(), [false, false, true, false]);
    assert!(cmd.lost(0) && cmd.lost(3) && !cmd.lost(2));
}

#[test]
fn who_falls_back_takes_the_nearest_structure_standing_first_one_with_none_of_ours_by_it() {
    // Arrange: two camps east of the band, the nearer 20 m off
    let cfg = shipped_config();
    let k = &cfg.ai.command;
    let mut cmd = command(1, vec![place(PlaceKind::Camp, 120.0, 100.0), place(PlaceKind::Camp, 170.0, 100.0), place(PlaceKind::Choke, 101.0, 100.0)], &[]);
    let from = Vec2::new(100.0, 100.0);
    let by_first = Vec2::new(120.0 - k.rally_clear_m + 1.0, 100.0);
    let by_second = Vec2::new(170.0, 100.0 + k.rally_clear_m - 1.0);

    // Act / Assert
    assert_eq!(cmd.rally_place(k, from, &[], None), Some(0), "the nearest, never the narrow at its feet");
    assert_eq!(cmd.rally_place(k, from, &[by_first], None), Some(1), "ours within rally_clear_m of the nearest: the next");
    assert_eq!(cmd.rally_place(k, from, &[by_first, by_second], None), Some(0), "ours by each: the nearest all the same");
    // the foe the band runs from stands by the nearest camp: that one is no refuge, whatever else is known
    assert_eq!(cmd.rally_place(k, from, &[], Some(by_first)), Some(1));
    assert_eq!(cmd.rally_place(k, from, &[by_second], Some(by_first)), Some(1), "never the one it runs from");
    cmd.structure_down(Vec2::new(170.0, 100.0), 12.0);
    assert_eq!(cmd.rally_place(k, from, &[], Some(by_first)), None, "the only one left is where the foe is: none for it");
    assert_eq!(cmd.rally_place(k, from, &[], None), Some(0));
    cmd.structure_down(Vec2::new(120.0, 100.0), 12.0);
    assert_eq!(cmd.rally_place(k, from, &[], None), None, "none left");
}

/// A general of level 2 with a camp behind and three bands of four in reserve, the first of them sent to look at
/// [`FIGHT`] and on it: the commander, the bands, and the band sent.
fn an_attack_under_way(cfg: &GameConfig) -> (Command, [BandView; 3], usize) {
    let k = &cfg.ai.command;
    let bands = [band(70.0, 100.0, BAND), band(120.0, 100.0, BAND), band(125.0, 110.0, BAND)];
    let mut cmd = command(2, vec![place(PlaceKind::Camp, 180.0, 100.0)], &[Task::Reserve(0), Task::Reserve(0), Task::Reserve(0)]);
    let orders = decide(k, &mut cmd, &[seen(FIGHT, JUST)], &[], &bands, men(&bands), NOW);
    assert_eq!(orders, vec![(0, Task::Hunt(FIGHT))], "the nearest band goes to look");
    cmd.tasks[0] = Some(Task::Hunt(FIGHT));
    (cmd, bands, 0)
}

#[test]
fn a_group_that_has_lost_two_men_in_five_breaks_contact_and_falls_back_on_a_structure() {
    // Arrange: the band sent, fighting at the point
    let cfg = shipped_config();
    let k = &cfg.ai.command;
    let (mut cmd, mut bands, sent) = an_attack_under_way(&cfg);
    assert_eq!(cmd.groups.len(), 1, "it is a group of its own");
    bands[sent].at = FIGHT + Vec2::new(15.0, 0.0);
    bands[sent].engaged = Some(NOW);

    // Act: one man of four lost, under gen_break_loss
    bands[sent].alive = BAND - 1;
    let holds = decide(k, &mut cmd, &[seen(FIGHT, NOW + 4.0)], &[], &bands, men(&bands), NOW + 5.0);

    // Assert
    assert!(holds.is_empty(), "a quarter lost: it fights on, and nobody is added on one squad: {holds:?}");
    assert_eq!(cmd.repulsed, 0);

    // Act: two of four lost
    bands[sent].alive = BAND - 2;
    let breaks = decide(k, &mut cmd, &[seen(FIGHT, NOW + 9.0)], &[], &bands, men(&bands), NOW + 10.0);

    // Assert: back to the camp, though it is engaged; the group is no more; the general counts a repulse
    assert_eq!(breaks, vec![(sent, Task::FallBack(0))]);
    assert!(cmd.groups.is_empty(), "{:?}", cmd.groups);
    assert_eq!(cmd.repulsed, 1);

    // Act: the next thought
    cmd.tasks[sent] = Some(Task::FallBack(0));
    bands[sent].engaged = None;
    bands[sent].broken = true;
    decide(k, &mut cmd, &[], &[], &bands, men(&bands), NOW + 15.0);

    // Assert: its cap is higher by a repulse (§2.3)
    assert_eq!(cmd.picture.cap, commit_cap(k, 2, 0, false, 1));
    assert!(cmd.picture.cap > commit_cap(k, 2, 0, false, 0));
}

#[test]
fn after_a_repulse_the_general_sends_nobody_to_that_fight_for_the_lull_and_then_again() {
    // Arrange: an attack repulsed at NOW + 10
    let cfg = shipped_config();
    let k = &cfg.ai.command;
    let (mut cmd, mut bands, sent) = an_attack_under_way(&cfg);
    bands[sent].alive = BAND - 2;
    bands[sent].engaged = Some(NOW);
    let repulsed_t = NOW + 10.0;
    decide(k, &mut cmd, &[seen(FIGHT, repulsed_t - 1.0)], &[], &bands, men(&bands), repulsed_t);
    cmd.tasks[sent] = Some(Task::FallBack(0));
    bands[sent].engaged = None;
    bands[sent].broken = true;

    // Act: our squad reported again, within the lull
    let within = repulsed_t + k.lull_s - 2.0;
    let quiet = decide(k, &mut cmd, &[seen(FIGHT + Vec2::new(5.0, 0.0), within - 1.0)], &[], &bands, men(&bands), within);

    // Assert
    assert!(quiet.is_empty(), "the player's breath: {quiet:?}");

    // Act: reported once more, the lull over
    let after = repulsed_t + k.lull_s + 2.0;
    let again = decide(k, &mut cmd, &[seen(FIGHT + Vec2::new(5.0, 0.0), after - 1.0)], &[], &bands, men(&bands), after);

    // Assert: a fresh band goes to look
    assert_eq!(again, vec![(1, Task::Hunt(FIGHT + Vec2::new(5.0, 0.0)))]);
}

#[test]
fn the_lull_does_not_keep_the_reserve_from_a_place_of_the_horde_that_is_attacked() {
    // Arrange: a narrow held by a band fighting on it, a reserve behind, and a lull on that very fight
    let cfg = shipped_config();
    let k = &cfg.ai.command;
    let mut bands = [band(60.0, 100.0, BAND), band(90.0, 110.0, BAND)];
    bands[0].engaged = Some(NOW - 5.0);
    let mut cmd = command(2, vec![place(PlaceKind::Choke, 60.0, 100.0), place(PlaceKind::Camp, 180.0, 100.0)], &[Task::Block(0), Task::Reserve(1)]);
    cmd.lulls.push((FIGHT, NOW + k.lull_s));
    // the tank and two squads known: room under the cap for a second band
    let board = [seen(FIGHT, JUST), seen(FIGHT + Vec2::new(0.0, 30.0), JUST)];

    // Act
    let orders = decide(k, &mut cmd, &board, &[seen(FIGHT + Vec2::new(-10.0, 0.0), JUST)], &bands, men(&bands), NOW);

    // Assert
    assert!(orders.contains(&(1, Task::Reinforce(0))), "the defenders of a place the player attacks are reinforced: {orders:?}");
}

#[test]
fn a_band_sent_to_a_point_where_nobody_is_goes_back_to_its_task_after_the_search() {
    // Arrange: a band of the reserve sent to look, arrived at the point, nobody there
    let cfg = shipped_config();
    let k = &cfg.ai.command;
    let (mut cmd, mut bands, sent) = an_attack_under_way(&cfg);
    bands[sent].at = FIGHT + Vec2::new(k.arrive_m - 1.0, 0.0);

    // Act: it arrives; then just short of the search; then past it
    let arrived = decide(k, &mut cmd, &[], &[], &bands, men(&bands), NOW + 30.0);
    let searching = decide(k, &mut cmd, &[], &[], &bands, men(&bands), NOW + 30.0 + k.search_s - 1.0);
    let done = decide(k, &mut cmd, &[], &[], &bands, men(&bands), NOW + 30.0 + k.search_s);

    // Assert
    assert!(arrived.is_empty() && searching.is_empty(), "it looks for search_s: {arrived:?} {searching:?}");
    assert_eq!(done, vec![(sent, Task::Reserve(0))], "nobody found: back to the reserve");
    assert!(cmd.groups.is_empty(), "and its group is no more");
}

#[test]
fn a_band_that_fights_where_it_was_sent_is_not_called_back() {
    // Arrange: arrived and engaged
    let cfg = shipped_config();
    let k = &cfg.ai.command;
    let (mut cmd, mut bands, sent) = an_attack_under_way(&cfg);
    bands[sent].at = FIGHT + Vec2::new(10.0, 0.0);
    bands[sent].engaged = Some(NOW + 20.0);

    // Act
    decide(k, &mut cmd, &[], &[], &bands, men(&bands), NOW + 30.0);
    let later = decide(k, &mut cmd, &[], &[], &bands, men(&bands), NOW + 30.0 + k.search_s + 5.0);

    // Assert
    assert!(later.is_empty(), "{later:?}");
}

// ---- the band that falls back, in the fight ---------------------------------------------------------------------------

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

/// A band of four raiders at `at` with a round to `at` + 30 m west, who hold their fire; the tank parked at `tank`,
/// which the band has seen; a commander of level 1 over `places`.
fn field(cfg: &GameConfig, at: Vec2, tank_at: Vec2, places: Vec<Place>) -> (Infantry, Battle, Tank) {
    let men = (0..BAND)
        .map(|i| {
            let mut m = Soldier::new(0, at + Vec2::new(i as f32 * 0.2, 0.0), 1.0, 0.0, cfg.infantry.hp);
            m.cool = 1e9;
            m
        })
        .collect();
    let inf = Infantry { squads: vec![Squad::new(Side::Raider, men)], nav: NavGrid::flat(200, 1.0), selected: None, links: Default::default() };
    let mut b = Battle::new(&cfg.combat, 7);
    b.add_band(&cfg.ai, 0, BAND, 2, vec![at, at - Vec2::new(30.0, 0.0)]);
    b.bands[0].contact = Some(Contact { at: tank_at, err_m: 0.0, t: 0.0, seen: true, why: Why::Seen });
    b.command = Some(Command { level: 1, places, start: START, exit: EXIT, ..Default::default() });
    let mut tank = Tank::spawn(&cfg.tank, &Flat, 200.0).expect("the tank on flat ground");
    tank.pos = tank_at;
    (inf, b, tank)
}

/// `secs` seconds of the fight with the men walking.
fn walk(cfg: &GameConfig, inf: &mut Infantry, b: &mut Battle, tank: &Tank, secs: f32) {
    let r = rules(cfg);
    let mut t = 0.0;
    while t < secs {
        inf.walk_all(&cfg.infantry, &cfg.role, &cfg.pathing, |_| 1.0, DT);
        b.step(&r, inf, tank, None, DT);
        t += DT;
    }
}

/// The band loses heart, under the retreat's morale and over the rout's.
fn lose_heart(cfg: &GameConfig, inf: &mut Infantry) {
    for m in &mut inf.squads[0].soldiers {
        m.morale = cfg.ai.morale.band_retreat - 5.0;
    }
}

#[test]
fn a_band_that_loses_heart_falls_back_on_the_nearest_camp_standing_and_on_the_next_if_that_falls() {
    // Arrange: a patrol with the tank east of it; a camp 40 m north, one 70 m west, a narrow on its round
    let cfg = shipped_config();
    let k = &cfg.ai.command;
    let (here, north, west) = (Vec2::new(130.0, 100.0), Vec2::new(130.0, 60.0), Vec2::new(60.0, 100.0));
    let places = vec![place(PlaceKind::Camp, north.x, north.y), place(PlaceKind::Camp, west.x, west.y), place(PlaceKind::Choke, 100.0, 100.0)];
    let (mut inf, mut b, tank) = field(&cfg, here, AWAY, places);
    b.bands[0].contact = Some(Contact { at: Vec2::new(175.0, 100.0), err_m: 0.0, t: 0.0, seen: true, why: Why::Seen });
    walk(&cfg, &mut inf, &mut b, &tank, 0.2);
    let ring = k.rest_gap_m * 3.0 + 0.1;

    // Act
    lose_heart(&cfg, &mut inf);
    walk(&cfg, &mut inf, &mut b, &tank, 0.5);

    // Assert: to the camp, not to its round's far end
    assert_eq!(b.bands[0].state, BandState::Retreating, "band morale {:.0}", b.bands[0].morale);
    let rally = b.bands[0].rally.expect("a rally point");
    assert!(rally.distance(north) <= ring, "the nearest camp standing: {rally}");

    // Act: that camp falls while it is on its way
    b.structure_down(north, 12.0);
    walk(&cfg, &mut inf, &mut b, &tank, 0.2);

    // Assert
    let rally = b.bands[0].rally.expect("a rally point");
    assert!(rally.distance(west) <= ring, "the next one standing: {rally}");
}

#[test]
fn a_band_regrouped_at_a_camp_joins_its_defenders_and_is_not_sent_out_for_the_rally_time() {
    // Arrange: a patrol that loses heart 30 m from a camp
    let cfg = shipped_config();
    let k = &cfg.ai.command;
    let r = rules(&cfg);
    let (here, camp) = (Vec2::new(130.0, 100.0), Vec2::new(130.0, 70.0));
    let (mut inf, mut b, tank) = field(&cfg, here, AWAY, vec![place(PlaceKind::Choke, 100.0, 100.0), place(PlaceKind::Camp, camp.x, camp.y)]);
    b.bands[0].contact = Some(Contact { at: Vec2::new(175.0, 100.0), err_m: 0.0, t: 0.0, seen: true, why: Why::Seen });
    walk(&cfg, &mut inf, &mut b, &tank, 0.2);
    lose_heart(&cfg, &mut inf);

    // Act: until the retreat ends
    let mut t = 0.0;
    walk(&cfg, &mut inf, &mut b, &tank, 0.5);
    assert_eq!(b.bands[0].state, BandState::Retreating);
    while t < 90.0 && b.bands[0].state == BandState::Retreating {
        walk(&cfg, &mut inf, &mut b, &tank, 0.25);
        t += 0.25;
    }

    // Assert: on a fort's post by the camp, holding it, and that is where the calm brings it back
    assert_ne!(b.bands[0].state, BandState::Retreating, "the retreat ends");
    assert_eq!(b.bands[0].post, Post::Fort);
    assert!(b.bands[0].wps[0].distance(camp) <= k.rest_gap_m * 3.0 + 0.1, "{:?}", b.bands[0].wps);
    let cmd = b.command.clone().expect("the commander");
    assert_eq!((cmd.tasks[0], cmd.base[0]), (Some(Task::Hold(1)), Some(Task::Hold(1))));
    assert!(b.band_view(&r, &inf, 0, &cmd).broken, "just regrouped: not to be sent anywhere");

    // Act: the rally time on
    walk(&cfg, &mut inf, &mut b, &tank, k.rally_s + 0.5);

    // Assert
    let cmd = b.command.clone().expect("the commander");
    assert!(!b.band_view(&r, &inf, 0, &cmd).broken, "after rally_s the general may send it out again");
}

#[test]
fn a_camps_own_band_falls_back_into_its_camp_while_the_camp_stands() {
    // Arrange: a camp's band on its camp, another camp far from the threat
    let cfg = shipped_config();
    let (camp, other) = (Vec2::new(130.0, 100.0), Vec2::new(60.0, 100.0));
    let (mut inf, mut b, tank) = field(&cfg, camp, AWAY, vec![place(PlaceKind::Camp, camp.x, camp.y), place(PlaceKind::Camp, other.x, other.y)]);
    b.bands[0].wps = vec![camp];
    b.bands[0].post = Post::Camp;
    b.bands[0].contact = Some(Contact { at: camp + Vec2::new(20.0, 0.0), err_m: 0.0, t: 0.0, seen: true, why: Why::Seen });
    walk(&cfg, &mut inf, &mut b, &tank, 0.2);

    // Act
    lose_heart(&cfg, &mut inf);
    walk(&cfg, &mut inf, &mut b, &tank, 0.5);

    // Assert
    assert_eq!(b.bands[0].state, BandState::Retreating);
    assert_eq!(b.bands[0].rally, Some(camp), "its own camp, not the one clear of the foe");
}
