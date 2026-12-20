//! Step G2 of design/ia-generale.md (§2.1-2.3): the general's picture and alert, the commitment's cap that keeps it
//! from attacking in mass, the choice of a band by its role, the groups, the support task of the mortar, and the leash
//! of a band under orders. The shipped `[ai]` values; bands and reports set by hand, the rules called alone.

use std::path::PathBuf;

use bevy::prelude::*;
use rustline::{
    config::GameConfig,
    systems::{
        ai::{BandState, CommandCfg, Contact, Post, Why},
        combat::{Battle, Rules},
        command::{Alert, BandRole, BandView, Command, Job, Place, PlaceKind, Task, commit_cap, commit_men, decide, deploy, picture, role_rank},
        infantry::{Infantry, Side, Soldier, Squad},
        pathing::NavGrid,
    },
};

/// The player comes in on the west, the exit is on the east.
const START: Vec2 = Vec2::new(5.0, 100.0);
const EXIT: Vec2 = Vec2::new(195.0, 100.0);
/// The fight time of the tests' thought, and the time of a report it calls fresh.
const NOW: f32 = 100.0;
const JUST: f32 = 99.0;
/// The men of a whole band and of a small one.
const BAND: usize = 4;
const BIG: usize = 6;

fn shipped_config() -> GameConfig {
    GameConfig::load(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("config/game.toml")).expect("config/game.toml loads")
}

fn place(kind: PlaceKind, x: f32, z: f32, value: f32) -> Place {
    Place { kind, at: Vec2::new(x, z), face: 0.0, value }
}

/// A band of `alive` men of `role` at ease at (x, z), free to be sent.
fn band(x: f32, z: f32, alive: usize, role: BandRole) -> BandView {
    BandView { at: Vec2::new(x, z), alive, anti_tank: role == BandRole::AntiTank, engaged: None, broken: false, waiting: false, role, bound: false }
}

/// A report of something seen at (x, z) at fight time `t`.
fn seen(x: f32, z: f32, t: f32) -> Contact {
    Contact { at: Vec2::new(x, z), err_m: 5.0, t, seen: true, why: Why::Seen }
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
fn the_cap_starts_at_two_and_rises_with_level_pressure_defence_and_repulses_never_past_four() {
    // Arrange
    let cfg = shipped_config();
    let k = &cfg.ai.command;
    let near = |a: f32, b: f32| (a - b).abs() < 1e-4;

    // Act / Assert: the document's examples (§2.3)
    assert!(near(commit_cap(k, 1, 0, false, 0), 2.0), "level 1, no pressure");
    assert!(near(commit_cap(k, 3, 2, false, 0), 2.9), "level 3, pressure 2");
    assert!(near(commit_cap(k, 3, 2, true, 0), 3.4), "the same by an objective of the Horde");
    assert!(near(commit_cap(k, 5, 5, false, 0), 4.0), "level 5, pressure 5: the top");
    assert!(near(commit_cap(k, 1, 0, false, 2), 3.0), "two attacks repulsed on this stage");
    assert!(near(commit_cap(k, 5, 5, true, 9), 4.0), "never past the top");
    // the raiders it gives against the tank and two squads known (12 men), and against one squad
    assert_eq!(commit_men(k, 2.0, 12), 24);
    assert_eq!(commit_men(k, 2.9, 12), 35);
    assert_eq!(commit_men(k, 3.4, 12), 40, "41, held at the most a fight may hold");
    assert_eq!(commit_men(k, 2.0, 4), 8);
}

#[test]
fn the_picture_counts_our_squads_and_the_tank_reported_in_the_last_minute() {
    // Arrange: two squads and the tank reported a moment ago, a third squad reported long before
    let cfg = shipped_config();
    let k = &cfg.ai.command;
    let cmd = command(1, vec![place(PlaceKind::Camp, 180.0, 180.0, 0.5)], &[]);
    let board = [seen(40.0, 100.0, JUST), seen(60.0, 140.0, JUST), seen(30.0, 30.0, NOW - k.known_s - 1.0)];
    let hulls = [seen(50.0, 100.0, JUST)];

    // Act
    let now = picture(k, &cmd, &board, &hulls, 0, NOW);
    let later = picture(k, &cmd, &board, &hulls, 0, NOW + k.known_s + 1.0);

    // Assert
    assert_eq!((now.squads, now.tank, now.known_men), (2, true, 12), "four men a squad, four the tank");
    assert_eq!((now.cap, now.cap_men), (2.0, 24));
    assert_eq!((later.squads, later.tank, later.known_men, later.alert), (0, false, 0, Alert::Quiet), "old reports no longer count");
}

#[test]
fn the_alert_rises_from_quiet_to_alarm_to_battle_to_crisis() {
    // Arrange: a narrow held, the radio post on a camp far from it
    let cfg = shipped_config();
    let k = &cfg.ai.command;
    let places = vec![place(PlaceKind::Choke, 100.0, 100.0, 0.9), place(PlaceKind::Camp, 180.0, 180.0, 0.5)];
    let mut cmd = command(2, places, &[Task::Block(0), Task::Guard(1)]);
    (cmd.radio_post, cmd.men0) = (Some(1), 20);
    let alert = |cmd: &Command, board: &[Contact], hulls: &[Contact], men: usize| picture(k, cmd, board, hulls, men, NOW).alert;

    // Act / Assert
    assert_eq!(alert(&cmd, &[], &[], 20), Alert::Quiet, "no report");
    assert_eq!(alert(&cmd, &[seen(30.0, 30.0, JUST)], &[], 20), Alert::Alarm, "a report away from every place held");
    assert_eq!(alert(&cmd, &[seen(90.0, 100.0, JUST)], &[], 20), Alert::Battle, "a contact by a place held");
    assert_eq!(alert(&cmd, &[], &[seen(30.0, 30.0, JUST)], 20), Alert::Battle, "the tank reported");
    assert_eq!(alert(&cmd, &[seen(175.0, 180.0, JUST)], &[], 20), Alert::Crisis, "the radio post threatened");
    let left = (20.0 * (1.0 - k.fallback_loss)) as usize;
    assert_eq!(alert(&cmd, &[], &[], left), Alert::Crisis, "past the share of its men lost");
}

#[test]
fn each_job_has_its_roles_in_order_and_the_roles_never_sent_to_it() {
    // Arrange / Act / Assert: the table «Chi riceve quale compito» (§2.1)
    let rank = |job, role| role_rank(job, role, role == BandRole::AntiTank);
    assert_eq!((rank(Job::HuntTank, BandRole::AntiTank), rank(Job::HuntTank, BandRole::Pack)), (Some(0), Some(1)));
    assert_eq!(rank(Job::HuntTank, BandRole::FireBase), None, "never a band without a weapon for the tank");
    assert_eq!(role_rank(Job::HuntTank, BandRole::Rifles, true), Some(2), "riflemen who carry a rocket, last");
    assert!(rank(Job::Look, BandRole::FireBase) < rank(Job::Look, BandRole::Marksmen) && rank(Job::Look, BandRole::Marksmen) < rank(Job::Look, BandRole::Rifles));
    assert_eq!(rank(Job::Look, BandRole::AntiTank), None, "the rockets never chase infantry");
    assert!(rank(Job::Flank, BandRole::Assault) < rank(Job::Flank, BandRole::Pack) && rank(Job::Flank, BandRole::Pack) < rank(Job::Flank, BandRole::Rifles));
    assert_eq!((rank(Job::Flank, BandRole::FireBase), rank(Job::Flank, BandRole::Marksmen)), (None, None));
    assert!(rank(Job::Watch, BandRole::Marksmen) < rank(Job::Watch, BandRole::Rifles));
    assert_eq!((rank(Job::Support, BandRole::Mortar), rank(Job::Support, BandRole::FireBase)), (Some(0), None));
    assert!(rank(Job::Block, BandRole::Engineers) < rank(Job::Block, BandRole::AntiTank) && rank(Job::Block, BandRole::AntiTank) < rank(Job::Block, BandRole::FireBase));
    assert!(rank(Job::Hold, BandRole::FireBase) < rank(Job::Hold, BandRole::Rifles));
    assert_eq!((rank(Job::Hold, BandRole::Pack), rank(Job::Hold, BandRole::Mortar)), (None, None), "anyone but the pack and the mortar");
    for job in [Job::Hold, Job::Ambush, Job::Watch, Job::Patrol, Job::Block, Job::HuntTank, Job::Fix, Job::Look, Job::Flank] {
        assert_eq!(rank(job, BandRole::Mortar), None, "the mortar never closes in: {job:?}");
    }
}

#[test]
fn a_report_nobody_is_on_sends_one_band_to_look_the_fire_base_before_the_nearer_riflemen() {
    // Arrange: riflemen and a fire base in reserve, the riflemen nearer the report; a level that gives two orders
    let cfg = shipped_config();
    let k = &cfg.ai.command;
    let home = place(PlaceKind::Camp, 180.0, 180.0, 0.5);
    let bands = [band(70.0, 100.0, BAND, BandRole::Rifles), band(120.0, 100.0, BAND, BandRole::FireBase), band(125.0, 100.0, BAND, BandRole::Rifles)];
    let mut cmd = command(2, vec![home], &[Task::Reserve(0), Task::Reserve(0), Task::Reserve(0)]);
    let report = seen(50.0, 100.0, JUST);

    // Act
    let orders = decide(k, &mut cmd, &[report], &[], &bands, men(&bands), NOW);

    // Assert: one band, of the role the job prefers
    assert_eq!(orders, vec![(1, Task::Hunt(report.at))], "one group goes to look, the others hold");
    assert_eq!(cmd.picture.alert, Alert::Alarm);

    // Act: the fire base on its way, the same squad reported again
    cmd.tasks[1] = Some(Task::Hunt(report.at));
    let again = decide(k, &mut cmd, &[seen(52.0, 100.0, NOW + 5.0)], &[], &bands, men(&bands), NOW + 6.0);

    // Assert
    assert!(again.is_empty(), "somebody is on it already: {again:?}");
}

#[test]
fn the_general_adds_whole_bands_only_within_the_cap_and_one_always_goes() {
    // Arrange: a narrow held by a band of six fighting on it, two reserves of six by it; a level-1 general
    let cfg = shipped_config();
    let k = &cfg.ai.command;
    let places = vec![place(PlaceKind::Choke, 100.0, 100.0, 0.9), place(PlaceKind::Camp, 110.0, 160.0, 0.5)];
    let tasks = [Task::Block(0), Task::Reserve(1), Task::Reserve(1)];
    let mut bands = [band(100.0, 100.0, BIG, BandRole::FireBase), band(110.0, 125.0, BIG, BandRole::Rifles), band(110.0, 135.0, BIG, BandRole::Rifles)];
    bands[0].engaged = Some(90.0);
    let breach = seen(85.0, 100.0, JUST);

    // Act: one squad known, 8 raiders at the cap of 2, six in the fight already
    let mut cmd = command(1, places.clone(), &tasks);
    let one_squad = decide(k, &mut cmd, &[breach], &[], &bands, men(&bands), NOW);

    // Assert
    assert_eq!(cmd.picture.cap_men, 8);
    assert!(one_squad.is_empty(), "a second band of six would pass the cap: {one_squad:?}");

    // Act: the tank and two squads known, 24 raiders at the cap
    let mut cmd = command(1, places.clone(), &tasks);
    let three = decide(k, &mut cmd, &[breach, seen(70.0, 60.0, JUST)], &[seen(80.0, 105.0, JUST)], &bands, men(&bands), NOW);

    // Assert
    assert_eq!(cmd.picture.cap_men, 24);
    assert!(three.contains(&(1, Task::Reinforce(0))), "within the cap the nearest reserve goes: {three:?}");

    // Act: nobody fighting there yet
    bands[0].engaged = None;
    let mut cmd = command(5, places, &tasks);
    let nobody = decide(k, &mut cmd, &[breach], &[], &bands, men(&bands), NOW);

    // Assert: one band goes whatever the cap, and only one, though a level-5 general gives five orders at once
    assert_eq!(nobody, vec![(1, Task::Reinforce(0))], "one always goes");
}

#[test]
fn the_tank_is_hunted_by_the_anti_tank_band_with_a_fire_base_and_never_by_riflemen() {
    // Arrange: riflemen nearest the tank, then the pack, the rockets and a fire base farther off
    let cfg = shipped_config();
    let k = &cfg.ai.command;
    let places = vec![place(PlaceKind::Camp, 180.0, 180.0, 0.5), place(PlaceKind::Choke, 150.0, 100.0, 0.5)];
    let tasks = [Task::Patrol(0, 1), Task::Reserve(0), Task::Reserve(0), Task::Reserve(0)];
    let bands = [band(60.0, 100.0, BAND, BandRole::Rifles), band(80.0, 100.0, BAND, BandRole::Pack), band(130.0, 100.0, BAND, BandRole::AntiTank), band(140.0, 100.0, BAND, BandRole::FireBase)];
    let tank = seen(40.0, 100.0, JUST);

    // Act
    let mut cmd = command(2, places.clone(), &tasks);
    let orders = decide(k, &mut cmd, &[], &[tank], &bands, men(&bands), NOW);

    // Assert: the rockets and the fire base, eight raiders for the tank's four men
    assert_eq!(orders, vec![(2, Task::Hunt(tank.at)), (3, Task::Hunt(tank.at))]);
    let group = cmd.group_of(2).expect("the hunters make a group");
    assert_eq!((group.name, group.bands.clone()), ("Corvo", vec![2, 3]), "one group, one name");

    // Act: no band with rockets
    let mut cmd = command(2, places.clone(), &tasks);
    let no_rockets = decide(k, &mut cmd, &[], &[tank], &[bands[0], bands[1], bands[3]], men(&bands), NOW);

    // Assert: the pack runs at it
    assert_eq!(no_rockets.first(), Some(&(1, Task::Hunt(tank.at))), "{no_rockets:?}");

    // Act: riflemen and a fire base alone
    let mut cmd = command(2, places, &tasks);
    let unarmed = decide(k, &mut cmd, &[], &[tank], &[bands[0], bands[3]], men(&bands), NOW);

    // Assert
    assert!(unarmed.is_empty(), "never a band without a weapon for the tank: {unarmed:?}");
}

#[test]
fn a_band_that_holds_is_taken_only_when_no_free_one_suits_and_a_camps_band_and_the_radio_guard_never() {
    // Arrange: three bands with rockets, one bound to its camp, one guarding the radio post, one in wait on the road
    let cfg = shipped_config();
    let k = &cfg.ai.command;
    let places = vec![place(PlaceKind::Camp, 60.0, 80.0, 0.5), place(PlaceKind::Depot, 60.0, 120.0, 0.5), place(PlaceKind::Ambush, 150.0, 100.0, 0.8)];
    let tasks = [Task::Hold(0), Task::Guard(1), Task::Ambush(2)];
    let mut bands = [band(60.0, 80.0, BAND, BandRole::AntiTank), band(60.0, 120.0, BAND, BandRole::AntiTank), band(150.0, 100.0, BAND, BandRole::AntiTank)];
    bands[0].bound = true;
    let tank = seen(40.0, 100.0, JUST);
    let mut cmd = command(3, places, &tasks);
    cmd.radio_post = Some(1);

    // Act
    let orders = decide(k, &mut cmd, &[], &[tank], &bands, men(&bands), NOW);

    // Assert: the band in wait leaves its post, the farthest of the three
    assert_eq!(orders, vec![(2, Task::Hunt(tank.at))], "the general can change every task but those two");

    // Act: a band with rockets in reserve too, farther still
    let more = [bands[0], bands[1], bands[2], band(190.0, 100.0, BAND, BandRole::AntiTank)];
    let mut cmd = command(3, cmd.places.clone(), &[tasks[0], tasks[1], tasks[2], Task::Reserve(0)]);
    cmd.radio_post = Some(1);
    let orders = decide(k, &mut cmd, &[], &[tank], &more, men(&more), NOW);

    // Assert: the free one goes before the one that holds
    assert_eq!(orders.first(), Some(&(3, Task::Hunt(tank.at))), "{orders:?}");
}

#[test]
fn a_flank_goes_to_a_band_of_four_or_more_never_to_a_fire_base() {
    // Arrange: a band of three engaged for half a minute on a squad it sees; in reserve a band of three riflemen
    // nearest, a fire base, and five riflemen farthest
    let cfg = shipped_config();
    let k = &cfg.ai.command;
    let home = place(PlaceKind::Camp, 180.0, 180.0, 0.5);
    let mut bands = [band(100.0, 100.0, 3, BandRole::Rifles), band(105.0, 110.0, 3, BandRole::Rifles), band(110.0, 110.0, 5, BandRole::FireBase), band(130.0, 110.0, 5, BandRole::Rifles)];
    bands[0].engaged = Some(NOW - k.flank_after_s - 10.0);
    let mut cmd = command(3, vec![home], &[Task::Reserve(0); 4]);
    // an old report on the board: nothing fresh but the fight that goes on
    cmd.seen_t = JUST;
    let foe = seen(85.0, 100.0, JUST);

    // Act
    let orders = decide(k, &mut cmd, &[foe], &[], &bands, men(&bands), NOW);

    // Assert
    assert_eq!(orders.len(), 1, "{orders:?}");
    assert!(matches!(orders[0], (3, Task::Flank(p, _)) if p == foe.at), "the five riflemen go round: {orders:?}");
}

#[test]
fn a_mortar_band_in_reach_supports_on_a_contact_seen_from_where_it_stands() {
    // Arrange: a camp's mortar band 30 m from the report, another out of its reach
    let cfg = shipped_config();
    let k = &cfg.ai.command;
    let home = place(PlaceKind::Camp, 80.0, 100.0, 0.5);
    let mut bands = [band(80.0, 100.0, BAND, BandRole::Mortar), band(50.0 + k.support_max_m + 20.0, 100.0, BAND, BandRole::Mortar)];
    bands[0].bound = true;
    let foe = seen(50.0, 100.0, JUST);

    // Act
    let mut cmd = command(1, vec![home], &[Task::Hold(0), Task::Reserve(0)]);
    let orders = decide(k, &mut cmd, &[foe], &[], &bands, men(&bands), NOW);

    // Assert: the camp's band supports and stays the camp's; nobody is sent to look, the mortar never closes in
    assert_eq!(orders, vec![(0, Task::Support(foe.at))]);

    // Act: the same heard, not seen
    let mut cmd = command(1, vec![home], &[Task::Hold(0), Task::Reserve(0)]);
    let heard = decide(k, &mut cmd, &[Contact { seen: false, ..foe }], &[], &bands, men(&bands), NOW);

    // Assert
    assert!(heard.is_empty(), "no bomb on a noise: {heard:?}");
}

#[test]
fn at_the_deployment_one_band_stays_in_reserve_from_level_1_and_each_place_goes_to_the_role_that_suits_it() {
    // Arrange: a camp, a height, a narrow on the road; riflemen right by the height, marksmen 30 m from it, a pack
    // by the narrow, a fire base 20 m from it, a mortar band
    let cfg = shipped_config();
    let k: &CommandCfg = &cfg.ai.command;
    let places = vec![place(PlaceKind::Camp, 150.0, 120.0, 0.5), place(PlaceKind::Rise, 90.0, 60.0, 0.7), place(PlaceKind::Choke, 120.0, 100.0, 0.8)];
    let bands = [
        band(150.0, 125.0, BAND, BandRole::Rifles),
        band(92.0, 62.0, BAND, BandRole::Rifles),
        band(90.0, 90.0, BAND, BandRole::Marksmen),
        band(122.0, 100.0, BAND, BandRole::Pack),
        band(100.0, 100.0, BAND, BandRole::FireBase),
        band(100.0, 140.0, BAND, BandRole::Mortar),
    ];

    // Act
    let tasks = deploy(k, 1, &places, Some(0), &bands);

    // Assert
    assert_eq!(tasks[0], Some(Task::Guard(0)), "the radio post to the band on it");
    assert_eq!(tasks[2], Some(Task::Watch(1)), "the height to the marksmen, a short walk farther than the riflemen");
    assert_eq!(tasks[4], Some(Task::Block(2)), "the narrow to the fire base: a pack never holds");
    assert_eq!(tasks[5], Some(Task::Reserve(0)), "the mortar waits at the camp");
    assert!(matches!(tasks[3], Some(Task::Patrol(..))), "the pack patrols: {:?}", tasks[3]);
    assert_eq!(tasks[1], Some(Task::Reserve(0)), "one band that can fight in line stays in reserve at level 1: {tasks:?}");
}

// ---- the band under orders, in the fight -------------------------------------------------------------------------------

fn rules(cfg: &GameConfig) -> Rules<'_> {
    Rules { combat: &cfg.combat, enemy: &cfg.enemy, ai: &cfg.ai, inf: &cfg.infantry, roles: &cfg.role, pc: &cfg.pathing, tank: &cfg.tank }
}

/// A band of four riflemen at `at` on flat ground, on patrol, and a commander over `places`.
fn field(cfg: &GameConfig, at: Vec2, places: Vec<Place>) -> (Infantry, Battle) {
    let rifle = cfg.role.iter().position(|r| r.id == cfg.enemy.role).expect("the raider's role");
    let men = (0..BAND).map(|i| Soldier::new(rifle, at + Vec2::new(i as f32, 0.0), 1.0, 0.0, cfg.infantry.hp)).collect();
    let inf = Infantry { squads: vec![Squad::new(Side::Raider, men)], nav: NavGrid::flat(200, 1.0), selected: None, links: Default::default() };
    let mut b = Battle::new(&cfg.combat, 7);
    b.add_band(&cfg.ai, 0, BAND, 3, vec![at, at + Vec2::new(40.0, 0.0)]);
    b.command = Some(Command { level: 1, places, start: START, exit: EXIT, ..Default::default() });
    (inf, b)
}

#[test]
fn a_band_under_orders_keeps_to_its_posts_leash_and_one_without_a_general_chases_three_times_as_far() {
    // Arrange: a patrol engaged
    let cfg = shipped_config();
    let l = &cfg.ai.leash_m;
    let at = Vec2::new(100.0, 100.0);
    let (mut inf, mut b) = field(&cfg, at, vec![place(PlaceKind::Choke, 100.0, 100.0, 0.9), place(PlaceKind::Rise, 140.0, 100.0, 0.5)]);
    b.bands[0].state = BandState::Engaged;

    // Act / Assert: on its own it follows `hunt_k` times its leash (C3)
    assert_eq!(b.bands[0].leash(&cfg.ai), Some(l.patrol * l.hunt_k));

    // Act: the general gives it its round
    b.apply_task(&rules(&cfg), &mut inf, 0, Task::Patrol(0, 1));
    b.bands[0].state = BandState::Engaged;

    // Assert: it reports and waits for the order; the long chase is the hunters' (§2.3)
    assert_eq!(b.bands[0].post, Post::Patrol);
    assert_eq!(b.bands[0].leash(&cfg.ai), Some(l.patrol));
}

#[test]
fn the_support_task_leaves_the_band_on_its_post_with_a_point_to_fire_on_until_its_time_is_up() {
    // Arrange: a band holding a place
    let cfg = shipped_config();
    let at = Vec2::new(100.0, 100.0);
    let (mut inf, mut b) = field(&cfg, at, vec![place(PlaceKind::Camp, 100.0, 100.0, 0.5)]);
    let r = rules(&cfg);
    b.apply_task(&r, &mut inf, 0, Task::Hold(0));
    let (post, wps) = (b.bands[0].post, b.bands[0].wps.clone());
    let point = Vec2::new(70.0, 100.0);

    // Act
    b.apply_task(&r, &mut inf, 0, Task::Support(point));

    // Assert: where it was, with the point and the time
    assert_eq!((b.bands[0].post, b.bands[0].wps.clone()), (post, wps), "it does not move");
    assert_eq!(b.bands[0].support, Some((point, b.t + cfg.ai.command.support_s)));
    assert_eq!(b.bands[0].task, "appoggia");

    // Act: another task
    b.apply_task(&r, &mut inf, 0, Task::Hold(0));

    // Assert
    assert_eq!(b.bands[0].support, None, "the point is dropped with the task");
}
