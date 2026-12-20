//! Step G4a of design/ia-generale.md (§2.5, §2.6, §2.7): the levels along the campaign's eight columns, the fights
//! the general attacks at once, and the waves of the clock under his command: a wave has its task from him as it
//! comes in (a structure attacked to reinforce, the hunt while there is room under the cap, else the way out to bar
//! or the reserve behind us), and beaten with no structure of the Horde to fall back on it goes back to the edge it came in by
//! and leaves the map. The shipped `[ai]` values; the rules called alone, then a band on a flat grid.

use std::path::PathBuf;

use bevy::prelude::*;
use rustline::{
    config::GameConfig,
    systems::{
        ai::{BandState, Contact, Why},
        combat::{Battle, Rules},
        command::{BandRole, BandView, Command, Group, Place, PlaceKind, Task, decide, level_for, wave_base, wave_task},
        infantry::{Infantry, Side, Soldier, Squad},
        pathing::NavGrid,
        tank::{Ground, Tank},
    },
};

const DT: f32 = 1.0 / 60.0;
const START: Vec2 = Vec2::new(5.0, 100.0);
const EXIT: Vec2 = Vec2::new(195.0, 100.0);
/// The fight time of the tests' thought, and the time of a report it calls fresh.
const NOW: f32 = 100.0;
const JUST: f32 = 99.0;
const BAND: usize = 4;
/// Where the squad of ours is reported, where the wave comes in, the Horde's camp far from both.
const FIGHT: Vec2 = Vec2::new(60.0, 100.0);
const ENTRY: Vec2 = Vec2::new(100.0, 2.0);
const CAMP: Vec2 = Vec2::new(150.0, 150.0);
/// Another fight, farther than `fight_m` from [`FIGHT`].
const ELSEWHERE: Vec2 = Vec2::new(60.0, 180.0);
const AWAY: Vec2 = Vec2::new(195.0, 195.0);

fn shipped_config() -> GameConfig {
    GameConfig::load(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("config/game.toml")).expect("config/game.toml loads")
}

fn place(kind: PlaceKind, at: Vec2) -> Place {
    Place { kind, at, face: 0.0, value: 0.5 }
}

/// A band of `alive` riflemen at ease at `at`, free to be sent.
fn band(at: Vec2, alive: usize) -> BandView {
    BandView { at, alive, anti_tank: false, engaged: None, broken: false, waiting: false, role: BandRole::Rifles, bound: false }
}

fn seen(at: Vec2, t: f32) -> Contact {
    Contact { at, err_m: 5.0, t, seen: true, why: Why::Seen }
}

/// A general of `level` over a camp at [`CAMP`]; band 0 is the wave that comes in, the others have `tasks`.
fn general(level: u8, tasks: &[Option<Task>]) -> Command {
    let mut all = vec![None];
    all.extend_from_slice(tasks);
    Command { level, places: vec![place(PlaceKind::Camp, CAMP)], base: all.clone(), tasks: all, start: START, exit: EXIT, ..Default::default() }
}

/// A group named «Corvo» of `bands` at the fight at `at`.
fn group(at: Vec2, bands: &[usize]) -> Group {
    Group { name: "Corvo", at, bands: bands.to_vec(), men0: BAND * bands.len(), alive: BAND * bands.len(), changed_t: NOW }
}

#[test]
fn the_generals_level_follows_the_eight_columns_and_the_last_battle_is_five() {
    // Arrange
    let cfg = shipped_config();
    let k = &cfg.ai.command;

    // Act
    let by_col: Vec<u8> = (0..8).map(|c| level_for(k, c, false)).collect();

    // Assert: design/ia-generale.md §2.7
    assert_eq!(by_col, vec![1, 1, 2, 2, 3, 3, 4, 5]);
    assert_eq!(level_for(k, 3, true), 5, "the last battle");
    assert_eq!(level_for(k, 200, false), 5, "past the last column: the last column's");
    assert_eq!(k.think_s, [10.0, 8.0, 6.0, 4.0, 3.0]);
    assert_eq!(k.attacks, [1, 1, 1, 2, 2]);
}

#[test]
fn a_general_of_a_low_level_attacks_one_fight_at_a_time() {
    let cfg = shipped_config();
    let k = &cfg.ai.command;
    for (level, second_fight) in [(1, false), (3, false), (4, true)] {
        // Arrange: band 0 fights at FIGHT in its group; band 1 in reserve near a second report, far from the first
        let tasks = vec![Some(Task::Hunt(FIGHT)), Some(Task::Reserve(0))];
        let mut cmd = Command { level, places: vec![place(PlaceKind::Camp, CAMP)], base: vec![Some(Task::Reserve(0)); 2], tasks, start: START, exit: EXIT, groups: vec![group(FIGHT, &[0])], ..Default::default() };
        let mut bands = vec![band(FIGHT + Vec2::new(20.0, 0.0), BAND), band(ELSEWHERE + Vec2::new(40.0, 0.0), BAND)];
        bands[0].engaged = Some(NOW - 5.0);

        // Act
        let orders = decide(k, &mut cmd, &[seen(FIGHT, JUST), seen(ELSEWHERE, JUST)], &[], &bands, BAND * 2, NOW);

        // Assert
        let opened = orders.iter().any(|o| matches!(o.1, Task::Hunt(p) if p == ELSEWHERE));
        assert_eq!(opened, second_fight, "level {level}: {orders:?}");
    }
}

#[test]
fn a_general_bars_the_way_out_only_from_level_three() {
    let cfg = shipped_config();
    let k = &cfg.ai.command;
    for (level, bars) in [(2, false), (3, true)] {
        // Arrange: two reports in turn give our way east; a narrow ahead of us toward the exit; a band in reserve near
        // us to look, and one by the narrow
        let narrow = Vec2::new(140.0, 100.0);
        let mut cmd = Command { level, places: vec![place(PlaceKind::Camp, CAMP), place(PlaceKind::Choke, narrow)], base: vec![Some(Task::Reserve(0)); 2], tasks: vec![Some(Task::Reserve(0)); 2], start: START, exit: EXIT, ..Default::default() };
        let bands = vec![band(FIGHT + Vec2::new(30.0, 0.0), BAND), band(narrow + Vec2::new(20.0, 20.0), BAND)];
        let first = FIGHT - Vec2::new(k.trail_m + 5.0, 0.0);
        decide(k, &mut cmd, &[seen(first, JUST - 20.0)], &[], &bands, BAND * 2, NOW - 19.0);
        cmd.tasks = vec![Some(Task::Reserve(0)); 2];
        cmd.groups.clear();

        // Act
        let orders = decide(k, &mut cmd, &[seen(first, JUST - 20.0), seen(FIGHT, JUST)], &[], &bands, BAND * 2, NOW);

        // Assert
        assert_eq!(orders.iter().any(|o| o.1 == Task::Block(1)), bars, "level {level}: {orders:?}");
    }
}

#[test]
fn a_wave_that_comes_in_reinforces_a_structure_of_the_horde_under_attack() {
    // Arrange: our squad reported at the camp
    let cfg = shipped_config();
    let cmd = general(1, &[]);
    let bands = vec![band(ENTRY, BAND)];

    // Act
    let task = wave_task(&cfg.ai.command, &cmd, &[seen(CAMP + Vec2::new(10.0, 0.0), JUST)], &[], &bands, 0, FIGHT, NOW);

    // Assert
    assert_eq!(task, Task::Reinforce(0));
}

#[test]
fn a_wave_that_comes_in_hunts_while_the_fight_has_room_under_the_cap() {
    // Arrange: our squad reported at FIGHT, nobody on it
    let cfg = shipped_config();
    let cmd = general(1, &[]);
    let bands = vec![band(ENTRY, BAND)];

    // Act
    let task = wave_task(&cfg.ai.command, &cmd, &[seen(FIGHT, JUST)], &[], &bands, 0, FIGHT, NOW);

    // Assert
    assert_eq!(task, Task::Hunt(FIGHT));
}

#[test]
fn a_wave_that_comes_in_with_the_fight_at_its_cap_waits_in_reserve_or_bars_the_way_out() {
    let cfg = shipped_config();
    let k = &cfg.ai.command;
    for (level, narrow, want) in [(1, false, Task::Reserve(0)), (3, false, Task::Reserve(0)), (3, true, Task::Block(1))] {
        // Arrange: the fight at FIGHT has all the raiders the cap of the moment allows, sent there in one group
        let mut cmd = general(level, &[Some(Task::Hunt(FIGHT)); 12]);
        cmd.groups = vec![group(FIGHT, &(1..13).collect::<Vec<_>>())];
        if narrow {
            cmd.places.push(place(PlaceKind::Choke, Vec2::new(170.0, 100.0)));
        }
        let mut bands = vec![band(ENTRY, BAND)];
        bands.extend((0..12).map(|i| band(FIGHT + Vec2::new(10.0 + i as f32, 15.0), BAND)));

        // Act
        let task = wave_task(k, &cmd, &[seen(FIGHT, JUST)], &[], &bands, 0, FIGHT, NOW);

        // Assert
        assert_eq!(task, want, "level {level}, a narrow {narrow}");
    }
}

#[test]
fn a_wave_that_comes_in_respects_the_pause_and_the_fights_at_once() {
    // Arrange: an attack repulsed at FIGHT a moment ago
    let cfg = shipped_config();
    let k = &cfg.ai.command;
    let mut cmd = general(1, &[]);
    cmd.lulls = vec![(FIGHT, NOW - 1.0)];
    let bands = vec![band(ENTRY, BAND)];

    // Act
    let lulled = wave_task(k, &cmd, &[seen(FIGHT, JUST)], &[], &bands, 0, FIGHT, NOW);

    // Assert: the general lets that fight breathe
    assert_eq!(lulled, Task::Reserve(0));

    for (level, want) in [(1, Task::Reserve(0)), (4, Task::Hunt(FIGHT))] {
        // Arrange: a group of his fights elsewhere already
        let mut cmd = general(level, &[Some(Task::Hunt(ELSEWHERE))]);
        cmd.groups = vec![group(ELSEWHERE, &[1])];
        let bands = vec![band(ENTRY, BAND), band(ELSEWHERE + Vec2::new(15.0, 0.0), BAND)];

        // Act
        let task = wave_task(k, &cmd, &[seen(FIGHT, JUST), seen(ELSEWHERE, JUST)], &[], &bands, 0, FIGHT, NOW);

        // Assert: a second fight only from the level that attacks two at once
        assert_eq!(task, want, "level {level}");
    }
}

#[test]
fn the_calm_brings_a_wave_back_in_reserve_at_the_structure_nearest_where_it_came_in() {
    // Arrange: a depot nearer the wave's entry than the camp
    let mut cmd = general(1, &[]);
    cmd.places.push(place(PlaceKind::Depot, Vec2::new(110.0, 40.0)));

    // Act / Assert
    assert_eq!(wave_base(&cmd, ENTRY), Task::Reserve(1));
    cmd.structure_down(Vec2::new(110.0, 40.0), 5.0);
    assert_eq!(wave_base(&cmd, ENTRY), Task::Reserve(0));
    cmd.structure_down(CAMP, 5.0);
    assert_eq!(wave_base(&cmd, ENTRY), Task::Hunt(EXIT), "nothing standing: the exit itself");
}

#[test]
fn a_band_that_arrived_and_finds_nobody_goes_back_on_its_own_though_the_report_is_not_old() {
    // Arrange: band 0 was sent to FIGHT and stands there, unengaged; the report that sent it is a second old
    let cfg = shipped_config();
    let k = &cfg.ai.command;
    let mut cmd = Command { level: 1, places: vec![place(PlaceKind::Camp, CAMP)], base: vec![Some(Task::Reserve(0))], tasks: vec![Some(Task::Hunt(FIGHT))], start: START, exit: EXIT, ..Default::default() };
    let bands = vec![band(FIGHT + Vec2::new(3.0, 0.0), BAND)];

    // Act: a thought as it arrives, one just short of search_s, one past it; the report still within known_s
    let first = decide(k, &mut cmd, &[seen(FIGHT, JUST)], &[], &bands, BAND, NOW);
    let early = decide(k, &mut cmd, &[seen(FIGHT, JUST)], &[], &bands, BAND, NOW + k.search_s - 1.0);
    let after = decide(k, &mut cmd, &[seen(FIGHT, JUST)], &[], &bands, BAND, NOW + k.search_s + 1.0);

    // Assert: back to its deployment's task, and with no order to wait for
    assert!(k.known_s > k.search_s + 2.0, "the report is not old yet");
    assert!(first.is_empty() && early.is_empty(), "{first:?} {early:?}");
    assert_eq!(after, vec![(0, Task::Reserve(0))]);
    assert_eq!(cmd.own, vec![0], "its leader knows where he came from");
}

#[test]
fn a_band_sent_to_a_fight_that_does_not_move_is_called_back_and_one_that_walks_is_not() {
    let cfg = shipped_config();
    let k = &cfg.ai.command;
    for (walks, back) in [(false, true), (true, false)] {
        // Arrange: band 0 sent to FIGHT from 100 m away
        let mut cmd = Command { level: 1, places: vec![place(PlaceKind::Camp, CAMP)], base: vec![Some(Task::Reserve(0))], tasks: vec![Some(Task::Hunt(FIGHT))], start: START, exit: EXIT, ..Default::default() };
        let mut bands = vec![band(FIGHT + Vec2::new(100.0, 0.0), BAND)];

        // Act: three thoughts over search_s and more; it walks `stuck_m` and more between them, or stands
        decide(k, &mut cmd, &[seen(FIGHT, JUST)], &[], &bands, BAND, NOW);
        if walks {
            bands[0].at.x -= k.stuck_m + 5.0;
        }
        decide(k, &mut cmd, &[seen(FIGHT, JUST)], &[], &bands, BAND, NOW + k.search_s * 0.5);
        if walks {
            bands[0].at.x -= k.stuck_m + 5.0;
        }
        let orders = decide(k, &mut cmd, &[seen(FIGHT, JUST)], &[], &bands, BAND, NOW + k.search_s + 1.0);

        // Assert
        assert_eq!(orders == vec![(0, Task::Reserve(0))], back, "walks {walks}: {orders:?}");
    }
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

/// One man of ours at `ours` who holds his fire (squad 0), a band of four that holds its fire at `wave_at` and came in
/// by [`ENTRY`] with a wave (squad 1, band 0), the tank parked at [`AWAY`], and a general of level 1 over the camp at
/// [`CAMP`], taken already unless `camp_stands`.
fn field(cfg: &GameConfig, ours: Vec2, wave_at: Vec2, camp_stands: bool) -> (Infantry, Battle, Tank) {
    let hp = cfg.infantry.hp;
    let quiet = |p: Vec2| {
        let mut m = Soldier::new(0, p, 1.0, 0.0, hp);
        m.cool = 1e9;
        m
    };
    let inf = Infantry {
        squads: vec![Squad::new(Side::Player, vec![quiet(ours)]), Squad::new(Side::Raider, (0..BAND).map(|i| quiet(ENTRY + Vec2::new(i as f32 * 0.4, 0.0))).collect())],
        nav: NavGrid::flat(200, 1.0),
        selected: None,
        links: Default::default(),
    };
    let mut inf = inf;
    let mut b = Battle::new(&cfg.combat, 7);
    b.add_band(&cfg.ai, 1, BAND, 2, vec![ENTRY]);
    b.command = Some(Command { level: 1, places: vec![place(PlaceKind::Camp, CAMP)], start: START, exit: EXIT, ..Default::default() });
    if !camp_stands {
        b.structure_down(CAMP, 12.0);
    }
    b.wave_enters(&rules(cfg), &mut inf, 0, wave_at);
    // it has walked to where it fights
    for (i, m) in inf.squads[1].soldiers.iter_mut().enumerate() {
        m.pos = wave_at + Vec2::new(i as f32 * 0.4, 0.0);
        m.dest = None;
        m.path.clear();
    }
    b.bands[0].contact = Some(Contact { at: wave_at + Vec2::new(0.0, 30.0), err_m: 0.0, t: 0.0, seen: true, why: Why::Seen });
    let mut tank = Tank::spawn(&cfg.tank, &Flat, 200.0).expect("the tank on flat ground");
    tank.pos = AWAY;
    (inf, b, tank)
}

fn walk(cfg: &GameConfig, inf: &mut Infantry, b: &mut Battle, tank: &Tank, secs: f32) {
    let r = rules(cfg);
    let mut t = 0.0;
    while t < secs {
        inf.walk_all(&cfg.infantry, &cfg.role, &cfg.pathing, |_| 1.0, DT);
        b.step(&r, inf, tank, None, DT);
        t += DT;
    }
}

fn lose_heart(cfg: &GameConfig, inf: &mut Infantry) {
    for m in &mut inf.squads[1].soldiers {
        m.morale = cfg.ai.morale.band_retreat - 5.0;
    }
}

#[test]
fn a_wave_that_comes_in_is_the_generals_from_its_first_step() {
    // Arrange / Act: nothing reported; its hunt would take it up the road
    let cfg = shipped_config();
    let (_, b, _) = field(&cfg, AWAY, Vec2::new(100.0, 40.0), true);
    let cmd = b.command.as_ref().expect("the general");

    // Assert: marked, its way out remembered, a task and a deployment's task from the general
    assert!(b.bands[0].wave);
    assert!(b.bands[0].entry.is_some_and(|e| e.distance(ENTRY) < 2.0));
    assert_eq!(cmd.tasks[0], Some(Task::Hunt(Vec2::new(100.0, 40.0))));
    assert_eq!(cmd.base[0], Some(Task::Reserve(0)));
    assert_eq!(b.bands[0].task, "caccia");
}

#[test]
fn a_wave_beaten_with_no_structure_standing_goes_back_to_its_edge_and_leaves_the_map() {
    // Arrange: the wave 40 m into the map, the Horde's camp taken, our man far
    let cfg = shipped_config();
    let at = Vec2::new(100.0, 40.0);
    let (mut inf, mut b, tank) = field(&cfg, AWAY, at, false);
    walk(&cfg, &mut inf, &mut b, &tank, 0.2);

    // Act
    lose_heart(&cfg, &mut inf);
    walk(&cfg, &mut inf, &mut b, &tank, 0.5);

    // Assert: it does not surrender; it makes for the edge it came in by
    assert_eq!(b.bands[0].state, BandState::Retreating);
    assert!(b.bands[0].yielded.is_none(), "a wave never surrenders");
    assert!(b.bands[0].leaving.is_some_and(|l| l.0.distance(ENTRY) < 2.0), "{:?}", b.bands[0].leaving);
    assert_eq!(b.command.as_ref().and_then(|c| c.tasks[0]), None, "out of the general's hands");

    // Act: the 40 m back
    walk(&cfg, &mut inf, &mut b, &tank, 40.0);

    // Assert: gone, and no kills
    assert!(inf.squads[1].soldiers.iter().all(|m| !m.alive()), "off the map");
    assert_eq!(b.kills, 0, "who leaves is not a kill");
}

#[test]
fn a_wave_that_leaves_avoids_the_way_with_one_of_ours_on_it() {
    // Arrange: our man stands between the wave and the edge it came in by
    let cfg = shipped_config();
    let at = Vec2::new(100.0, 40.0);
    let (mut inf, mut b, tank) = field(&cfg, Vec2::new(100.0, 20.0), at, false);
    walk(&cfg, &mut inf, &mut b, &tank, 0.2);

    // Act
    lose_heart(&cfg, &mut inf);
    walk(&cfg, &mut inf, &mut b, &tank, 0.5);

    // Assert: not by its entry; by an edge whose way is clear of him
    let out = b.bands[0].leaving.expect("it leaves").0;
    let ours = Vec2::new(100.0, 20.0);
    assert!(out.distance(ENTRY) > 20.0, "{out:?}");
    assert!(out.distance(ours) > cfg.ai.command.wave_exit_clear_m, "{out:?}");
    assert!(out.x < 3.0 || out.x > 197.0 || out.y > 197.0, "on an edge: {out:?}");
}

#[test]
fn a_wave_beaten_with_a_structure_standing_falls_back_on_it_and_stays_on_the_map() {
    // Arrange
    let cfg = shipped_config();
    let at = Vec2::new(100.0, 40.0);
    let (mut inf, mut b, tank) = field(&cfg, AWAY, at, true);
    walk(&cfg, &mut inf, &mut b, &tank, 0.2);

    // Act
    lose_heart(&cfg, &mut inf);
    walk(&cfg, &mut inf, &mut b, &tank, 2.0);

    // Assert
    assert_eq!(b.bands[0].state, BandState::Retreating);
    assert!(b.bands[0].leaving.is_none(), "it stays on the map");

    // Act / Assert: it walks toward the camp
    let far = |inf: &Infantry| inf.squads[1].soldiers.iter().map(|m| m.pos.distance(CAMP)).fold(f32::INFINITY, f32::min);
    let before = far(&inf);
    walk(&cfg, &mut inf, &mut b, &tank, 10.0);
    assert!(inf.squads[1].soldiers.iter().all(|m| m.alive()) && far(&inf) < before - 5.0, "{} m from the camp, from {before}", far(&inf));
}
