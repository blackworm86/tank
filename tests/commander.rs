//! Step P10 of design/percezione-informazione.md (§8, §12): the Horde's commander. It deploys its bands on the places
//! marked on the stage in order (the radio post, the camps, as many ambushes as its level gives, the heights, the
//! narrows on the road, patrols, a reserve); at each thought it reads only the reports on its board and applies the
//! first rule that holds, at most as many orders as its level gives; the orders travel by radio, by voice or by a
//! runner; with its radio post destroyed it gives none. On a flat grid with the bands set by hand, nobody fires; the
//! shipped `[ai]` values.

use std::path::PathBuf;

use bevy::prelude::*;
use rustline::{
    config::GameConfig,
    systems::{
        ai::{Contact, Why},
        combat::{Battle, Rules},
        command::{Command, OrderVia, Place, PlaceKind, Task},
        infantry::{Infantry, Side, Soldier, Squad},
        pathing::NavGrid,
        tank::{Ground, Tank},
    },
};

const DT: f32 = 1.0 / 60.0;
/// Far from everything: where our one man and the tank stand, out of every band's sight.
const AWAY: Vec2 = Vec2::new(195.0, 195.0);
/// The player comes in on the west, the exit is on the east.
const START: Vec2 = Vec2::new(5.0, 100.0);
const EXIT: Vec2 = Vec2::new(195.0, 100.0);
/// The commander's first thought, fight seconds: after the test has put its reports on the board.
const FIRST_THOUGHT: f32 = 0.5;

fn shipped_config() -> GameConfig {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("config/game.toml");
    GameConfig::load(&path).expect("config/game.toml loads")
}

struct Flat;
impl Ground for Flat {
    fn sample(&self, x: f32, z: f32) -> Option<(f32, f32)> {
        ((0.0..200.0).contains(&x) && (0.0..200.0).contains(&z)).then_some((1.0, 0.0))
    }
}

fn rules(cfg: &GameConfig) -> Rules<'_> {
    Rules { combat: &cfg.combat, enemy: &cfg.enemy, ai: &cfg.ai, inf: &cfg.infantry, roles: &cfg.role, pc: &cfg.pathing, tank: &cfg.tank }
}

fn role(cfg: &GameConfig, id: &str) -> usize {
    cfg.role.iter().position(|r| r.id == id).unwrap_or_else(|| panic!("the role {id} is shipped"))
}

/// Our one man and the tank at [`AWAY`]; a band of `n` riflemen (with a rocket man first when `rockets`) round each
/// of `bands`, with a radio man (its second man) when `radio`; a commander of `level` over `places`, its first thought
/// at [`FIRST_THOUGHT`].
fn world(cfg: &GameConfig, bands: &[(Vec2, usize, bool, bool)], level: u8, places: Vec<Place>) -> (Infantry, Battle, Tank) {
    let hp = cfg.infantry.hp;
    let man = |p: Vec2, role: usize| {
        let mut m = Soldier::new(role, p, 1.0, 0.0, hp);
        m.cool = 1e9;
        m
    };
    let rifle = role(cfg, &cfg.enemy.role);
    let rpg = role(cfg, "r_rpg");
    let mut squads = vec![Squad::new(Side::Player, vec![man(AWAY, 0)])];
    for &(at, n, rockets, _) in bands {
        squads.push(Squad::new(Side::Raider, (0..n).map(|i| man(at + Vec2::new(i as f32, 0.0), if rockets && i == 0 { rpg } else { rifle })).collect()));
    }
    let inf = Infantry { squads, nav: NavGrid::flat(200, 1.0), selected: None, links: Default::default() };
    let mut b = Battle::new(&cfg.combat, 7);
    for (k, &(at, n, _, radio)) in bands.iter().enumerate() {
        b.add_band(&cfg.ai, k + 1, n, 3, vec![at]);
        b.bands[k].radio = radio.then_some(1);
    }
    b.cmd_level = level;
    b.command = Some(Command { level, places, start: START, exit: EXIT, think_t: FIRST_THOUGHT, ..Default::default() });
    let mut tank = Tank::spawn(&cfg.tank, &Flat, 200.0).expect("the tank on flat ground");
    tank.pos = AWAY;
    (inf, b, tank)
}

fn place(kind: PlaceKind, x: f32, z: f32, value: f32) -> Place {
    Place { kind, at: Vec2::new(x, z), face: 0.0, value }
}

/// `secs` seconds of the fight; nobody walks.
fn run(cfg: &GameConfig, inf: &mut Infantry, b: &mut Battle, tank: &Tank, secs: f32) {
    let r = rules(cfg);
    let mut t = 0.0;
    while t < secs {
        b.step(&r, inf, tank, None, DT);
        t += DT;
    }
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

/// A report on the board, as if a radio had just sent it.
fn report(b: &mut Battle, at: Vec2) {
    let t = b.t;
    b.board.push(Contact { at, err_m: 5.0, t, seen: true, why: Why::Seen });
}

fn task(b: &Battle, k: usize) -> Option<Task> {
    b.command.as_ref().and_then(|c| c.tasks.get(k).copied().flatten())
}

fn set_tasks(cfg: &GameConfig, inf: &mut Infantry, b: &mut Battle, tasks: &[Task]) {
    let r = rules(cfg);
    for (k, &t) in tasks.iter().enumerate() {
        b.apply_task(&r, inf, k, t);
    }
}

/// From the start to the first thought and the radio's `order_s` after it.
fn first_order(cfg: &GameConfig) -> f32 {
    FIRST_THOUGHT + cfg.ai.perception.order_s + 0.5
}

#[test]
fn the_bands_are_deployed_on_the_marked_places_in_order_of_value() {
    let cfg = shipped_config();
    let places = vec![
        place(PlaceKind::Camp, 150.0, 120.0, 0.5),
        place(PlaceKind::Ambush, 60.0, 100.0, 0.9),
        place(PlaceKind::Ambush, 100.0, 140.0, 0.6),
        place(PlaceKind::Rise, 90.0, 60.0, 0.7),
        place(PlaceKind::Choke, 120.0, 100.0, 0.8),
    ];
    let bands: Vec<(Vec2, usize, bool, bool)> = [(150.0, 125.0), (55.0, 95.0), (95.0, 55.0), (125.0, 95.0), (100.0, 100.0)].iter().map(|&(x, z)| (Vec2::new(x, z), 2, false, true)).collect();
    let (mut inf, mut b, _) = world(&cfg, &bands, 1, places.clone());
    let cmd = b.command.take().expect("a commander");
    b.deploy_command(&rules(&cfg), &mut inf, cmd);
    let c = b.command.as_ref().expect("a commander");
    assert_eq!(c.radio_post, Some(0), "the radio post on the camp");
    let tasks: Vec<Task> = (0..5).map(|k| task(&b, k).expect("every band has a task")).collect();
    assert_eq!(tasks[0], Task::Guard(0), "the radio post first, to the band nearest it");
    assert_eq!(tasks[1], Task::Ambush(1), "the ambush worth most");
    assert!(!tasks.contains(&Task::Ambush(2)), "a level 1 lays one ambush: {tasks:?}");
    assert_eq!(tasks[2], Task::Watch(3), "the height");
    assert_eq!(tasks[3], Task::Block(4), "the narrow on the road");
    assert_eq!(tasks[4], Task::Reserve(0), "one band stays in reserve at the camp, from level 1 (design/ia-generale.md §2.6)");
    assert_eq!(c.base, c.tasks, "the deployment is what calm sends them back to");
    assert_eq!(b.bands[1].wps.first(), Some(&places[1].at), "the ambush band's post is the ambush");
    assert_eq!(b.bands[2].wps.first(), Some(&places[3].at), "the lookout on the height");
}

#[test]
fn a_report_near_a_held_place_sends_the_nearest_reserve() {
    let cfg = shipped_config();
    let places = vec![place(PlaceKind::Choke, 100.0, 100.0, 0.8), place(PlaceKind::Camp, 120.0, 100.0, 0.5), place(PlaceKind::Camp, 180.0, 180.0, 0.2)];
    let bands = [(Vec2::new(100.0, 100.0), 2, false, true), (Vec2::new(120.0, 100.0), 2, false, true), (Vec2::new(180.0, 180.0), 2, false, true)];
    let (mut inf, mut b, tank) = world(&cfg, &bands, 2, places.clone());
    set_tasks(&cfg, &mut inf, &mut b, &[Task::Hold(0), Task::Reserve(1), Task::Reserve(2)]);
    run(&cfg, &mut inf, &mut b, &tank, 0.1);
    report(&mut b, Vec2::new(80.0, 100.0));
    run(&cfg, &mut inf, &mut b, &tank, first_order(&cfg));
    assert_eq!(task(&b, 1), Some(Task::Reinforce(0)), "the nearest reserve goes to help");
    assert_eq!(task(&b, 2), Some(Task::Reserve(2)), "the farther one stays");
    // to a post of its own by the place held, clear of the band that holds it (design/ia-generale.md §2.1)
    let (gap, post) = (cfg.ai.command.rest_gap_m, b.bands[1].wps[0]);
    assert!(post.distance(places[0].at) <= gap * 3.0, "on its way to the place held: {post}");
    assert!(post.distance(b.bands[0].wps[0]) >= gap - 0.01, "never two bands on one spot: {post}");
}

#[test]
fn a_tank_report_sends_the_band_with_rockets() {
    let cfg = shipped_config();
    let places = vec![place(PlaceKind::Camp, 100.0, 100.0, 0.5), place(PlaceKind::Choke, 150.0, 100.0, 0.5)];
    // the rifles nearer the tank, the rockets farther
    let bands = [(Vec2::new(60.0, 100.0), 2, false, true), (Vec2::new(120.0, 100.0), 2, true, true)];
    let (mut inf, mut b, tank) = world(&cfg, &bands, 2, places);
    set_tasks(&cfg, &mut inf, &mut b, &[Task::Patrol(0, 1), Task::Patrol(1, 0)]);
    run(&cfg, &mut inf, &mut b, &tank, 0.1);
    let t = b.t;
    let at = Vec2::new(40.0, 100.0);
    b.hull_board.push(Contact { at, err_m: 5.0, t, seen: true, why: Why::Seen });
    run(&cfg, &mut inf, &mut b, &tank, first_order(&cfg));
    assert_eq!(task(&b, 1), Some(Task::Hunt(at)), "the band with rockets hunts the tank");
    assert!(matches!(task(&b, 0), Some(Task::Patrol(..))), "the riflemen go on: {:?}", task(&b, 0));
}

#[test]
fn two_reports_send_a_band_to_block_the_next_chokepoint_toward_the_exit() {
    let cfg = shipped_config();
    let places = vec![
        place(PlaceKind::Choke, 40.0, 100.0, 0.9),
        place(PlaceKind::Choke, 120.0, 100.0, 0.9),
        place(PlaceKind::Choke, 160.0, 100.0, 0.9),
        place(PlaceKind::Camp, 100.0, 180.0, 0.2),
    ];
    // two reserves: the one nearer the first report goes to look at it (design/ia-generale.md §2.2, the alarm)
    let bands = [(Vec2::new(100.0, 180.0), 2, false, true), (Vec2::new(60.0, 140.0), 2, false, true)];
    // from level 3 (design/ia-generale.md §2.7)
    let (mut inf, mut b, tank) = world(&cfg, &bands, 3, places);
    set_tasks(&cfg, &mut inf, &mut b, &[Task::Reserve(3), Task::Reserve(3)]);
    run(&cfg, &mut inf, &mut b, &tank, 0.1);
    report(&mut b, Vec2::new(60.0, 100.0));
    run(&cfg, &mut inf, &mut b, &tank, cfg.ai.perception.order_s + 1.0);
    assert_eq!(task(&b, 1), Some(Task::Hunt(Vec2::new(60.0, 100.0))), "one band goes to look");
    assert_eq!(task(&b, 0), Some(Task::Reserve(3)), "one report gives no way");
    report(&mut b, Vec2::new(80.0, 100.0));
    run(&cfg, &mut inf, &mut b, &tank, cfg.ai.command.think_s[2] + cfg.ai.perception.order_s + 0.5);
    assert_eq!(task(&b, 0), Some(Task::Block(1)), "the next narrow ahead of the player, not the one behind nor the farther");
}

#[test]
fn past_the_loss_threshold_the_bands_fall_back_to_the_second_line_once() {
    let cfg = shipped_config();
    // the second line: the two places nearest the exit
    let places = vec![
        place(PlaceKind::Choke, 40.0, 100.0, 0.9),
        place(PlaceKind::Camp, 60.0, 140.0, 0.5),
        place(PlaceKind::Camp, 175.0, 100.0, 0.5),
        place(PlaceKind::Rise, 185.0, 120.0, 0.5),
    ];
    let bands = [(Vec2::new(40.0, 100.0), 2, false, true), (Vec2::new(60.0, 140.0), 2, false, true), (Vec2::new(175.0, 100.0), 2, false, true)];
    let (mut inf, mut b, tank) = world(&cfg, &bands, 3, places);
    set_tasks(&cfg, &mut inf, &mut b, &[Task::Block(0), Task::Hold(1), Task::Hold(2)]);
    b.command.as_mut().expect("a commander").men0 = 6;
    // three of six dead: past `fallback_loss`
    for s in [1, 2, 3] {
        inf.squads[s].soldiers[0].hp = 0.0;
    }
    run(&cfg, &mut inf, &mut b, &tank, first_order(&cfg));
    assert_eq!(task(&b, 0), Some(Task::FallBack(2)), "the band before the line falls back to its nearest place");
    assert_eq!(task(&b, 1), Some(Task::FallBack(2)), "so does the other");
    assert_eq!(task(&b, 2), Some(Task::Hold(2)), "the band on the line stays");
    assert!(b.command.as_ref().is_some_and(|c| c.fell_back), "once a stage");
    // the bands put back on their places: no second retreat however many more die
    set_tasks(&cfg, &mut inf, &mut b, &[Task::Block(0), Task::Hold(1), Task::Hold(2)]);
    inf.squads[2].soldiers[1].hp = 0.0;
    run(&cfg, &mut inf, &mut b, &tank, cfg.ai.command.think_s[2] * 2.0 + cfg.ai.perception.order_s + 0.5);
    assert_eq!(task(&b, 0), Some(Task::Block(0)), "no second order to fall back");
}

#[test]
fn with_the_radio_post_destroyed_no_order_is_given() {
    let cfg = shipped_config();
    let places = vec![place(PlaceKind::Choke, 100.0, 100.0, 0.8), place(PlaceKind::Camp, 120.0, 100.0, 0.5)];
    let bands = [(Vec2::new(100.0, 100.0), 2, false, true), (Vec2::new(120.0, 100.0), 2, false, true)];
    let (mut inf, mut b, tank) = world(&cfg, &bands, 2, places);
    set_tasks(&cfg, &mut inf, &mut b, &[Task::Hold(0), Task::Reserve(1)]);
    b.command.as_mut().expect("a commander").cut = true;
    run(&cfg, &mut inf, &mut b, &tank, 0.1);
    report(&mut b, Vec2::new(85.0, 100.0));
    run(&cfg, &mut inf, &mut b, &tank, cfg.ai.command.think_s[1] * 2.0 + first_order(&cfg));
    assert_eq!(task(&b, 1), Some(Task::Reserve(1)), "the reserve keeps its last task");
    assert!(b.command.as_ref().is_some_and(|c| c.orders.is_empty()), "no order on its way");
}

#[test]
fn a_band_without_a_radio_gets_its_order_only_by_runner() {
    let cfg = shipped_config();
    let places = vec![place(PlaceKind::Choke, 100.0, 100.0, 0.8), place(PlaceKind::Camp, 100.0, 160.0, 0.5)];
    // the reserve has no radio and stands 60 m from the band that has one
    let bands = [(Vec2::new(100.0, 100.0), 3, false, true), (Vec2::new(100.0, 160.0), 3, false, false)];
    let (mut inf, mut b, tank) = world(&cfg, &bands, 2, places);
    set_tasks(&cfg, &mut inf, &mut b, &[Task::Hold(0), Task::Reserve(1)]);
    run(&cfg, &mut inf, &mut b, &tank, 0.1);
    report(&mut b, Vec2::new(85.0, 100.0));
    run(&cfg, &mut inf, &mut b, &tank, first_order(&cfg));
    assert_eq!(task(&b, 1), Some(Task::Reserve(1)), "no radio: not by the air");
    let via = b.command.as_ref().and_then(|c| c.orders.iter().find(|o| o.band == 1).map(|o| o.via));
    assert!(matches!(via, Some(OrderVia::Runner(0, _))), "a runner of the radio band carries it: {via:?}");
    walk(&cfg, &mut inf, &mut b, &tank, 60.0);
    assert_eq!(task(&b, 1), Some(Task::Reinforce(0)), "the runner arrived with the order");
}

#[test]
fn a_level_1_commander_gives_one_order_at_a_time_and_a_level_5_five() {
    let cfg = shipped_config();
    for (level, want) in [(1u8, 1usize), (5, 5)] {
        // five places held along the road, a reserve beside each, a breach at each
        let mut places = Vec::new();
        let mut bands = Vec::new();
        let mut tasks = Vec::new();
        for k in 0..5 {
            let x = 30.0 + k as f32 * 35.0;
            places.push(place(PlaceKind::Choke, x, 100.0, 0.8));
            places.push(place(PlaceKind::Camp, x, 115.0, 0.5));
            bands.push((Vec2::new(x, 100.0), 2, false, true));
            bands.push((Vec2::new(x, 115.0), 2, false, true));
            tasks.push(Task::Hold(2 * k));
            tasks.push(Task::Reserve(2 * k + 1));
        }
        let (mut inf, mut b, tank) = world(&cfg, &bands, level, places);
        set_tasks(&cfg, &mut inf, &mut b, &tasks);
        run(&cfg, &mut inf, &mut b, &tank, 0.1);
        for k in 0..5 {
            report(&mut b, Vec2::new(30.0 + k as f32 * 35.0, 90.0));
        }
        run(&cfg, &mut inf, &mut b, &tank, first_order(&cfg));
        let sent = (0..10).filter(|&k| matches!(task(&b, k), Some(Task::Reinforce(_)))).count();
        assert_eq!(sent, want, "level {level}: {want} orders at once");
    }
}

#[test]
fn with_no_report_the_commander_does_nothing() {
    let cfg = shipped_config();
    let places = vec![place(PlaceKind::Choke, 100.0, 100.0, 0.8), place(PlaceKind::Camp, 120.0, 100.0, 0.5), place(PlaceKind::Rise, 60.0, 60.0, 0.6)];
    let bands = [(Vec2::new(100.0, 100.0), 2, false, true), (Vec2::new(120.0, 100.0), 2, false, true), (Vec2::new(60.0, 60.0), 2, false, true)];
    let (mut inf, mut b, tank) = world(&cfg, &bands, 5, places);
    let cmd = b.command.take().expect("a commander");
    b.deploy_command(&rules(&cfg), &mut inf, cmd);
    let before = b.command.as_ref().map(|c| c.tasks.clone());
    run(&cfg, &mut inf, &mut b, &tank, 30.0);
    assert_eq!(b.command.as_ref().map(|c| c.tasks.clone()), before, "no task changed");
    assert!(b.command.as_ref().is_some_and(|c| c.orders.is_empty()), "no order sent");
}
