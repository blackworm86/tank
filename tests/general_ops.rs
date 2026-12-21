//! Step G6 of design/ia-generale.md (§3): the skeleton of the Horde's operations. At each move on the region the Horde
//! starts operations on the sectors ahead of the tank and counts the ones under way down; one that ends raises the
//! Horde's pressure, one stopped lowers it; the pressure brings the hunters sooner, makes their waves bigger and
//! raises the general's cap; an operation shows on the region only once it is known. The rules called alone, on the
//! shipped `campaign.ops_*` values.
//!
//! Step G6b, the two operations that put no new objective on the stage: the front's reinforcement (more patrols on
//! its sector, till the sector is played or left behind) and the hunt for the tank (once on our track it brings the
//! hunters sooner on every stage, and its leader, a raider with a name, comes in with the first wave: dead, the hunt
//! is over).
//!
//! The factions' threads in the general's rules (design/fazioni.md §4.5, step F3): a siege starts only where a
//! settlement can be taken and its faction calls; done, the Horde holds the settlement and has its base there; the
//! friends tell of the operations at each move; the Free Peoples' hiding gives the next stage more time; the mission
//! done on a besieged sector breaks the siege.

use std::path::PathBuf;

use bevy::prelude::*;
use rustline::{
    campaign::{
        base_on,
        catalog::Catalog,
        factobj::hooks::{HIDE_KEY, SIEGE_FACS, besiegeable, friends_tell, siege_spots},
        horde_time,
        ops::{self, HuntTurn, Op, OpKind},
        region::Camp,
        sector::hunt_leader,
    },
    config::GameConfig,
    content::data::load,
    horde::{Fleet, command::take_command_at},
    systems::{
        combat::Battle,
        command::{Place, PlaceKind},
        infantry::{Infantry, Side, Soldier, Squad},
        pathing::NavGrid,
    },
};

/// The tests' campaigns.
const SEED: u32 = 20_261_221;
const SEEDS: std::ops::Range<u32> = 1..41;
/// Moves played on each of them.
const MOVES: usize = 6;

fn catalog() -> Catalog {
    let content = load(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("data")).expect("data/ loads").0;
    Catalog::from_content(&content)
}

fn rule(cat: &Catalog, key: &str) -> f64 {
    cat.r(&format!("campaign.{key}"))
}

/// One move of the tank on the region, by the first road open; `false` when none is.
fn step(c: &mut Camp, cat: &Catalog) -> bool {
    let Some(&n) = c.reachable().first() else { return false };
    c.travel_to(cat, n);
    c.enter(n);
    true
}

/// An operation under way on sector `node`, `left` moves from its end.
fn op(kind: OpKind, node: usize, left: u32) -> Op {
    Op { kind, node, left, known: false, up: false }
}

/// The same, at its end and in force.
fn up(kind: OpKind, node: usize) -> Op {
    Op { up: true, ..op(kind, node, 0) }
}

/// A sector of `c` that is neither the tank's nor the army's camp, the `k`-th by id.
fn far(c: &Camp, k: usize) -> usize {
    c.nodes.iter().filter(|n| !n.fin && n.id != c.cur).nth(k).expect("a sector").id
}

#[test]
fn a_move_starts_an_operation_on_a_sector_ahead_within_reach() {
    // Arrange
    let cat = catalog();
    let (reach, per_move) = (rule(&cat, "ops_reach") as u32, rule(&cat, "ops_per_move") as usize);
    let mut c = Camp::new(&cat, SEED);
    assert!(c.ops.is_empty(), "a new campaign has none");

    // Act
    assert!(step(&mut c, &cat));

    // Assert
    assert_eq!(c.ops.len(), per_move, "{:?}", c.ops);
    for o in &c.ops {
        let node = &c.nodes[o.node];
        let d = ops::steps(&c, c.cur, o.node).expect("a road there");
        assert!((1..=reach).contains(&d), "{d} moves ahead: {o:?}");
        assert!(!node.fin && !c.visited.contains(&o.node), "not the army's camp, not a sector played: {o:?}");
        assert!(node.col >= c.nodes[c.cur].col, "ahead of the tank, not behind: {o:?}");
        assert_eq!((o.left, o.known, o.up), (ops::moves(&cat, o.kind), false, false), "under way, its moves whole, unknown");
    }
}

#[test]
fn an_operation_can_start_only_ahead_within_reach_and_never_on_a_sector_played() {
    let cat = catalog();
    let reach = rule(&cat, "ops_reach") as u32;
    let mut spots = 0;
    for seed in SEEDS {
        let mut c = Camp::new(&cat, seed);
        for _ in 0..MOVES {
            if !step(&mut c, &cat) {
                break;
            }
            for n in ops::ahead(&c, c.cur, reach) {
                spots += 1;
                assert!(ops::steps(&c, c.cur, n).is_some_and(|d| (1..=reach).contains(&d)), "seed {seed}: sector {n} is within {reach} moves");
                assert!(c.nodes[n].col >= c.nodes[c.cur].col, "seed {seed}: sector {n} is not behind the tank");
                assert!(!c.visited.contains(&n), "seed {seed}: sector {n} was not played");
                assert!(!c.nodes[n].fin, "seed {seed}: not the army's camp");
            }
        }
    }
    assert!(spots > 0, "the fixture has sectors ahead");
}

/// The operations of each of the tests' campaigns after each of its moves, given to `check` with the seed.
fn each_move(check: impl Fn(u32, &[Op])) {
    let cat = catalog();
    let mut started = 0;
    for seed in SEEDS {
        let mut c = Camp::new(&cat, seed);
        for _ in 0..MOVES {
            if !step(&mut c, &cat) {
                break;
            }
            check(seed, &c.ops);
        }
        started += c.ops.len() + usize::from(c.pressure);
    }
    assert!(started > 0, "the fixture starts operations");
}

#[test]
fn no_sector_has_two_operations() {
    each_move(|seed, ops| {
        let mut nodes: Vec<usize> = ops.iter().map(|o| o.node).collect();
        nodes.sort_unstable();
        nodes.dedup();
        assert_eq!(nodes.len(), ops.len(), "seed {seed}: one operation a sector: {ops:?}");
    });
}

/// The sieges the tests' campaigns start in their moves, each given to `check` with the campaign as the siege
/// started. Returns how many started.
fn each_siege(check: impl Fn(&Camp, &Op)) -> usize {
    let cat = catalog();
    let (reach, whole) = (rule(&cat, "ops_reach") as u32, rule(&cat, "ops_moves_siege") as u32);
    let mut sieges = 0;
    for seed in SEEDS {
        let mut c = Camp::new(&cat, seed);
        for _ in 0..MOVES {
            let Some(&to) = c.reachable().first() else { break };
            c.travel_to(&cat, to);
            if let Some(o) = c.ops.iter().find(|o| o.kind == OpKind::Siege && o.left == whole && !o.up) {
                let mut before = c.clone();
                before.ops.retain(|x| x != o);
                assert_eq!(siege_spots(&before, to, reach).first(), Some(&o.node), "seed {seed}: the first of the settlements it could take");
                check(&c, o);
                sieges += 1;
            }
            c.enter(to);
        }
    }
    sieges
}

#[test]
fn a_siege_starts_only_on_a_settlement_the_horde_can_take_those_in_crisis_first() {
    let sieges = each_siege(|c, o| {
        assert!(besiegeable(c, o.node), "sector {} has a settlement to take", o.node);
        assert!(c.nodes[o.node].faction.as_deref().is_some_and(|f| SIEGE_FACS.contains(&f)));
    });
    assert!(sieges > 0, "the tests' campaigns start sieges");
}

#[test]
fn with_no_settlement_ahead_no_siege_starts() {
    let cat = catalog();
    let mut started = 0;
    for seed in SEEDS {
        // Arrange: a campaign whose sectors hold nobody
        let mut c = Camp::new(&cat, seed);
        for n in &mut c.nodes {
            (n.faction, n.st) = (None, None);
        }
        // Act: the Horde starts its operations move after move, the tank standing
        for m in 0..MOVES as u32 * 4 {
            c.moves = m;
            ops::start(&mut c, &cat);
        }
        // Assert
        started += c.ops.len();
        assert!(c.ops.iter().all(|o| o.kind != OpKind::Siege), "seed {seed}: {:?}", c.ops);
    }
    assert!(started > 0, "the fixture starts operations");
}

#[test]
fn a_faction_besieged_lets_it_be_heard_as_the_siege_starts() {
    // every faction is neutral at a campaign's start: a rumour in the move's news, the siege not marked
    let sieges = each_siege(|c, o| {
        assert!(!o.known, "a neutral faction does not mark it on the region");
        assert!(c.news.iter().any(|x| x.turn == c.moves && x.t.starts_with("Si dice")), "the rumour is in the news of the move: {:?}", c.news);
    });
    assert!(sieges > 0, "the tests' campaigns start sieges");
}

#[test]
fn one_hunt_for_the_tank_runs_at_a_time() {
    each_move(|seed, ops| assert!(ops.iter().filter(|o| o.kind == OpKind::Hunt).count() <= 1, "seed {seed}: {ops:?}"));
}

#[test]
fn the_same_campaign_and_moves_give_the_same_operations() {
    let cat = catalog();
    let run = || {
        let mut c = Camp::new(&cat, SEED);
        for _ in 0..MOVES {
            step(&mut c, &cat);
        }
        (c.ops, c.pressure)
    };
    assert_eq!(run(), run());
}

#[test]
fn an_operation_counts_its_moves_down_and_ended_raises_the_pressure() {
    // Arrange: a supply convoy two moves from its end
    let cat = catalog();
    let mut c = Camp::new(&cat, SEED);
    let node = far(&c, 0);
    c.ops.push(op(OpKind::Supply, node, 2));

    // Act, assert: a move, still under way
    ops::advance(&mut c, &cat);
    assert_eq!((c.ops[0].left, c.pressure), (1, 0));

    // Act, assert: the second move ends it
    ops::advance(&mut c, &cat);
    assert_eq!(c.pressure, 1, "an operation that ends raises the pressure by one");
    assert!(c.ops.is_empty(), "a convoy gone leaves the list: {:?}", c.ops);
}

#[test]
fn an_outpost_a_hunt_and_a_radio_relay_stay_once_they_are_up() {
    let cat = catalog();
    for kind in [OpKind::Fob, OpKind::Hunt, OpKind::Relay] {
        let mut c = Camp::new(&cat, SEED);
        c.ops.push(op(kind, c.reachable()[0], 1));

        ops::advance(&mut c, &cat);
        ops::advance(&mut c, &cat);

        assert_eq!(c.ops.len(), 1, "{kind:?} stays");
        assert!(c.ops[0].up, "{kind:?} is up");
        assert_eq!(c.pressure, 1, "{kind:?} counts once, not at every move");
    }
}

#[test]
fn the_pressure_never_passes_its_top_nor_goes_below_nothing() {
    // Arrange
    let cat = catalog();
    let top = rule(&cat, "ops_pressure_max") as u8;
    let mut c = Camp::new(&cat, SEED);
    c.pressure = top;
    c.ops.push(op(OpKind::Supply, far(&c, 0), 1));

    // Act, assert
    ops::advance(&mut c, &cat);
    assert_eq!(c.pressure, top, "never past the top");
    c.pressure = 0;
    ops::ease(&mut c);
    assert_eq!(c.pressure, 0, "never below nothing");
    c.pressure = 3;
    ops::ease(&mut c);
    assert_eq!(c.pressure, 2, "a base destroyed takes one point off");
}

#[test]
fn an_operation_stopped_leaves_the_list_and_lowers_the_pressure() {
    // Arrange
    let cat = catalog();
    let mut c = Camp::new(&cat, SEED);
    let (here, there) = (far(&c, 0), far(&c, 1));
    c.ops.push(op(OpKind::Fob, here, 1));
    c.pressure = 2;

    // Act, assert: nothing there
    assert_eq!(ops::stop(&mut c, there), None);
    assert_eq!((c.ops.len(), c.pressure), (1, 2), "no operation on that sector: nothing changes");

    // Act, assert
    assert_eq!(ops::stop(&mut c, here), Some(OpKind::Fob));
    assert!(c.ops.is_empty());
    assert_eq!(c.pressure, 1);
}

#[test]
fn only_an_operation_under_way_is_stopped_by_the_stages_mission() {
    let cat = catalog();
    let mut c = Camp::new(&cat, SEED);
    let node = far(&c, 0);
    c.ops.push(Op { up: true, ..op(OpKind::Relay, node, 0) });
    assert_eq!(ops::running_at(&c, node), None, "one that is up is not stopped by winning the stage");
    c.pressure = 2;
    assert_eq!(ops::stop(&mut c, node), None, "nor taken off the list in the place of one under way");
    assert_eq!((c.ops.len(), c.pressure), (1, 2));
    c.ops[0].up = false;
    c.ops[0].left = 1;
    assert_eq!(ops::running_at(&c, node), Some(OpKind::Relay));
}

#[test]
fn the_pressure_brings_the_hunters_sooner() {
    // Arrange
    let cat = catalog();
    let (plain, caught_k) = (rule(&cat, "horde_time"), rule(&cat, "front_caught_k"));
    let cut = rule(&cat, "ops_pressure_s");
    assert!(cut > 0.0, "the shipped rule takes seconds off");
    const P: u8 = 3;

    // Act, assert
    assert_eq!(horde_time(&cat, false, false, 0.0, 0), plain);
    assert_eq!(horde_time(&cat, false, false, 0.0, P), plain - cut * f64::from(P));
    assert_eq!(horde_time(&cat, false, true, 0.0, P), (plain - cut * f64::from(P)) * caught_k, "the front's catch halves what the pressure left");
    assert_eq!(horde_time(&cat, true, false, 0.0, P), horde_time(&cat, true, false, 0.0, 0), "the last stand keeps its own time");
    assert!(horde_time(&cat, false, false, 0.0, u8::MAX) >= 0.0, "never before the stage starts");
}

#[test]
fn the_pressure_makes_the_hunters_waves_bigger() {
    let cat = catalog();
    let men = rule(&cat, "ops_pressure_men");
    assert!(men > 0.0, "the shipped rule gives men");
    assert_eq!(ops::wave_more(&cat, 0), 0.0);
    assert_eq!(ops::wave_more(&cat, 3), men * 3.0);
}

#[test]
fn an_operation_shows_on_the_region_only_once_it_is_known_the_nearest_first() {
    // Arrange: two operations, one a move from the tank and one farther
    let cat = catalog();
    let mut c = Camp::new(&cat, SEED);
    let near = c.nodes[c.cur].next[0];
    let far_n = c.nodes.iter().filter(|n| !n.fin && ops::steps(&c, c.cur, n.id).is_some_and(|d| d >= 2)).map(|n| n.id).next().expect("a sector two moves away");
    c.ops.push(op(OpKind::Supply, far_n, 2));
    c.ops.push(op(OpKind::Fob, near, 2));
    assert!(ops::known_at(&c, near).is_none() && ops::known_at(&c, far_n).is_none(), "unknown: no sign at all");

    // Act, assert: the nearest first
    let from = c.cur;
    assert_eq!(ops::reveal(&mut c, from).map(|i| c.ops[i].node), Some(near));
    assert_eq!(ops::known_at(&c, near).map(|o| o.kind), Some(OpKind::Fob));
    assert!(ops::known_at(&c, far_n).is_none());

    // Act, assert: then the other, then nothing is left to tell
    assert_eq!(ops::reveal(&mut c, from).map(|i| c.ops[i].node), Some(far_n));
    assert_eq!(ops::reveal(&mut c, from), None);
}

#[test]
fn a_known_operations_sign_says_what_it_is_and_the_moves_left() {
    let fob = op(OpKind::Fob, 0, 2);
    assert_eq!(ops::label(&fob), "avamposto in costruzione, 2 mosse");
    assert_eq!(ops::label(&Op { left: 1, ..fob.clone() }), "avamposto in costruzione, 1 mossa");
    assert_eq!(ops::label(&Op { left: 0, up: true, ..fob.clone() }), "avamposto in costruzione, in atto");
    assert_eq!(ops::tag(&fob), "avamposto 2", "over its sector: a word and the moves left");
    assert_eq!(ops::tag(&Op { left: 0, up: true, ..fob }), "avamposto", "in force: the word alone");
}

#[test]
fn the_operations_and_the_pressure_are_saved_and_an_old_save_has_none() {
    // Arrange
    let cat = catalog();
    let mut c = Camp::new(&cat, SEED);
    let old = toml::to_string(&c).expect("the campaign is written");
    c.ops.push(Op { known: true, ..op(OpKind::Prisoners, far(&c, 0), 2) });
    c.ops.push(Op { up: true, ..op(OpKind::Relay, far(&c, 1), 0) });
    c.pressure = 4;

    // Act
    let back: Camp = toml::from_str(&toml::to_string(&c).expect("written")).expect("read back");
    let mut plain: toml::Table = toml::from_str(&old).expect("a table");
    plain.remove("ops");
    plain.remove("pressure");
    let before: Camp = toml::from_str(&toml::to_string(&plain).expect("written")).expect("a save made before the operations reads");

    // Assert
    assert_eq!((&back.ops, back.pressure), (&c.ops, 4));
    assert!(before.ops.is_empty() && before.pressure == 0);
}

#[test]
fn the_general_of_a_stage_takes_the_campaigns_pressure() {
    // Arrange: two bands and a camp, the campaign's pressure given to the fight
    let cfg = GameConfig::load(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("config/game.toml")).expect("config/game.toml loads");
    const P: u8 = 3;
    let at = |i: usize| Vec2::new(60.0 + i as f32 * 30.0, 120.0);
    let mut inf = Infantry {
        squads: (0..2).map(|i| Squad::new(Side::Raider, (0..2).map(|k| Soldier::new(0, at(i) + Vec2::new(k as f32 * 0.4, 0.0), 1.0, 0.0, cfg.infantry.hp)).collect())).collect(),
        nav: NavGrid::flat(200, 1.0),
        selected: None,
        links: Default::default(),
    };
    let mut b = Battle::new(&cfg.combat, 7);
    for i in 0..2 {
        b.add_band(&cfg.ai, i, 2, 2, vec![at(i)]);
    }
    b.cmd_pressure = P;
    let places = vec![Place { kind: PlaceKind::Camp, at: at(0), face: 0.0, value: 0.9 }];

    // Act
    take_command_at(&cfg, &mut b, &mut inf, places, Vec2::new(5.0, 100.0), Vec2::new(195.0, 100.0), None);

    // Assert
    assert_eq!(b.command.as_ref().map(|c| c.pressure), Some(P));
}

// ---- G6b: the front's reinforcement

#[test]
fn a_reinforced_sector_has_half_as_many_patrols_again_and_one_at_least() {
    // Arrange
    let cat = catalog();
    let (more, floor) = (rule(&cat, "ops_reinforce_patrols"), rule(&cat, "ops_reinforce_floor"));
    assert!(more > 0.0 && floor > 0.0, "the shipped rules reinforce");
    let mut c = Camp::new(&cat, SEED);
    let (here, there) = (far(&c, 0), far(&c, 1));
    const SHARE: f64 = 0.7;
    c.ops.push(up(OpKind::Reinforce, here));

    // Act, assert
    assert_eq!(ops::patrols(&cat, &c, here, SHARE), SHARE * (1.0 + more));
    assert_eq!(ops::patrols(&cat, &c, here, 0.0), floor, "a quiet sector reinforced has its patrol");
    assert_eq!(ops::patrols(&cat, &c, there, SHARE), SHARE, "the sector beside it is as it was");
    c.ops[0] = op(OpKind::Reinforce, here, 1);
    assert_eq!(ops::patrols(&cat, &c, here, SHARE), SHARE, "one still on its way reinforces nothing yet");
    c.ops[0] = up(OpKind::Relay, here);
    assert_eq!(ops::patrols(&cat, &c, here, SHARE), SHARE, "another operation in force is no reinforcement");
}

#[test]
fn the_reinforcement_holds_its_sector_till_the_tank_has_played_it() {
    // Arrange: the front reinforced on the sector the tank goes to next
    let cat = catalog();
    let mut c = Camp::new(&cat, SEED);
    let node = c.reachable()[0];
    c.ops.push(op(OpKind::Reinforce, node, 1));
    let held = |c: &Camp| c.ops.iter().any(|o| o.kind == OpKind::Reinforce && o.node == node && o.up);

    // Act, assert: the move there ends it, and it is in force on the stage
    c.travel_to(&cat, node);
    assert!(held(&c), "in force when the tank comes in");
    c.enter(node);

    // Act, assert: the move after, the sector is played
    assert!(step(&mut c, &cat));
    assert!(!held(&c), "off the list once its sector is played");
}

#[test]
fn the_reinforcement_is_avoided_by_taking_the_other_road() {
    // Arrange: the front reinforced on a sector, the tank going to another of the same column
    let cat = catalog();
    let mut c = Camp::new(&cat, SEED);
    let avoided = c.reachable()[0];
    let col = c.nodes[avoided].col;
    let beside = c.nodes.iter().find(|n| n.col == col && n.id != avoided && !n.fin).expect("a sector beside it").id;
    let past = c.nodes.iter().find(|n| n.col == col + 1 && !n.fin).expect("a sector past it").id;
    c.ops.push(up(OpKind::Reinforce, avoided));
    c.pressure = 3;

    // Act, assert: beside it, the road there may still be taken
    c.dest = Some(beside);
    ops::advance(&mut c, &cat);
    assert!(ops::reinforced(&c, avoided), "still held while the tank is level with it");

    // Act, assert: past it
    c.dest = Some(past);
    ops::advance(&mut c, &cat);
    assert!(!ops::reinforced(&c, avoided) && c.ops.is_empty(), "left behind, it is off the list");
    assert_eq!(c.pressure, 3, "avoiding it is not stopping it: the pressure stays");
}

// ---- G6b: the hunt for the tank

#[test]
fn a_hunt_on_our_track_brings_the_hunters_sooner_on_every_stage_but_the_last() {
    // Arrange
    let cat = catalog();
    let sooner = rule(&cat, "ops_hunt_s");
    assert!(sooner > 0.0, "the shipped rule takes seconds off");
    let mut c = Camp::new(&cat, SEED);
    let (node, fin) = (c.reachable()[0], c.nodes.iter().position(|n| n.fin).expect("the army's camp"));
    let plain = horde_time(&cat, false, c.nodes[node].caught, c.wave_delay_s, c.pressure);
    assert_eq!(ops::stage_clock(&cat, &c, node), plain, "no hunt: the stage's own time");

    // Act, assert: a hunt still setting off changes nothing
    c.ops.push(op(OpKind::Hunt, far(&c, 3), 1));
    assert_eq!((ops::hunt_cut(&cat, &c), ops::stage_clock(&cat, &c, node)), (0.0, plain));

    // Act, assert: on our track
    c.ops[0].up = true;
    assert_eq!(ops::hunt_cut(&cat, &c), sooner);
    assert_eq!(ops::stage_clock(&cat, &c, node), plain - sooner, "wherever it began, it follows the tank");
    assert_eq!(ops::stage_clock(&cat, &c, fin), horde_time(&cat, true, false, 0.0, 0), "the last stand keeps its own time");
}

#[test]
fn the_hunters_never_come_sooner_than_the_shortest_clock() {
    // Arrange: the pressure at its top, the front on the sector already and a hunt on our track
    let cat = catalog();
    let least = rule(&cat, "ops_clock_min_s");
    let mut c = Camp::new(&cat, SEED);
    let node = c.reachable()[0];
    c.pressure = rule(&cat, "ops_pressure_max") as u8;
    c.nodes[node].caught = true;
    c.ops.push(up(OpKind::Hunt, node));
    assert!(horde_time(&cat, false, true, 0.0, c.pressure) - ops::hunt_cut(&cat, &c) < least, "the cuts together would pass it");

    // Act, assert
    assert_eq!(ops::stage_clock(&cat, &c, node), least);
}

#[test]
fn the_hunts_leader_keeps_his_name_and_the_next_hunts_has_another() {
    // Arrange: a campaign, and the same after each of its hunts is over
    let cat = catalog();
    let mut c = Camp::new(&cat, SEED);
    let first = ops::hunt_name(&c);
    assert!(!first.is_empty());
    assert_eq!(ops::hunt_name(&Camp::new(&cat, SEED)), first, "the same campaign, the same leader");

    // Act: hunt after hunt, each leader killed
    let mut names = vec![first];
    for _ in 0..MOVES {
        c.ops.push(up(OpKind::Hunt, far(&c, 0)));
        assert_eq!(ops::hunt_over(&mut c), names.last().copied());
        names.push(ops::hunt_name(&c));
    }

    // Assert
    let mut seen = names.clone();
    seen.sort_unstable();
    seen.dedup();
    assert_eq!(seen.len(), names.len(), "no two hunts of a campaign under the same leader: {names:?}");
    assert!(SEEDS.into_iter().any(|seed| ops::hunt_name(&Camp::new(&cat, seed)) != first), "other campaigns, other leaders");
}

#[test]
fn the_leader_dead_ends_the_hunt_and_takes_a_point_off_the_pressure() {
    // Arrange
    let cat = catalog();
    let mut c = Camp::new(&cat, SEED);
    c.ops.push(up(OpKind::Relay, far(&c, 0)));
    c.ops.push(up(OpKind::Hunt, far(&c, 1)));
    c.pressure = 2;
    let name = ops::hunt_name(&c);

    // Act
    let dead = ops::hunt_over(&mut c);

    // Assert
    assert_eq!(dead, Some(name));
    assert_eq!(c.ops.iter().map(|o| o.kind).collect::<Vec<_>>(), [OpKind::Relay], "the hunt alone is off the list");
    assert_eq!(c.pressure, 1);
    assert_eq!(ops::hunt_cut(&cat, &c), 0.0, "the next stage's hunters keep their time");
    assert_eq!(ops::hunt_over(&mut c), None);
    assert_eq!(c.pressure, 1, "no hunt, nothing to end");
}

#[test]
fn a_hunt_still_setting_off_has_no_leader_to_kill() {
    let cat = catalog();
    let mut c = Camp::new(&cat, SEED);
    c.ops.push(op(OpKind::Hunt, far(&c, 0), 1));
    c.pressure = 2;
    assert!(ops::hunt(&c).is_none());
    assert_eq!(ops::hunt_over(&mut c), None);
    assert_eq!((c.ops.len(), c.pressure), (1, 2));
}

#[test]
fn a_hunt_on_our_track_is_the_first_operation_told_and_shows_on_the_tanks_sector() {
    // Arrange: an outpost one move ahead, and a hunt on our track that began far away
    let cat = catalog();
    let mut c = Camp::new(&cat, SEED);
    let near = c.reachable()[0];
    let began = c.nodes.iter().rev().find(|n| !n.fin && n.id != near).expect("a far sector").id;
    c.ops.push(op(OpKind::Fob, near, 2));
    c.ops.push(up(OpKind::Hunt, began));
    assert!(ops::hunt_sign(&c).is_none(), "not known, no sign");

    // Act
    let here = c.cur;
    let told = ops::reveal(&mut c, here);

    // Assert
    assert_eq!(told, Some(1), "the hunt is on us: nearer than any sector");
    assert!(ops::known_at(&c, began).is_none(), "no sign over the sector it began on");
    let sign = ops::hunt_sign(&c).expect("its sign, for the tank's sector");
    assert!(sign.contains(ops::hunt_name(&c)), "{sign}");
}

#[test]
fn the_hunts_leader_comes_in_with_the_first_wave_in_a_vehicle_with_his_name() {
    // Arrange
    let cat = catalog();
    let mut c = Camp::new(&cat, SEED);
    c.ops.push(up(OpKind::Hunt, far(&c, 0)));
    let name = ops::hunt_name(&c);
    let (at, wps) = (Vec2::new(20.0, 20.0), vec![Vec2::new(20.0, 20.0), Vec2::new(90.0, 90.0)]);
    const BAND: usize = 4;

    // Act, assert: the second wave brings nobody
    let mut fleet = Fleet::default();
    assert_eq!(hunt_leader(&mut fleet, &cat, &c, 2, at, 2, BAND, wps.clone()), None);
    assert!(fleet.asked.is_empty());

    // Act: the first
    let came = hunt_leader(&mut fleet, &cat, &c, 1, at, 2, BAND, wps.clone());

    // Assert
    assert_eq!(came.as_deref(), Some(name));
    let his: Vec<_> = fleet.asked.iter().filter(|s| s.title.as_deref() == Some(name)).collect();
    assert_eq!(his.len(), 1, "one vehicle carries his name");
    assert_eq!(his[0].band, Some(BAND), "with the wave's first band");
    assert!(his[0].hp_k > 1.0, "tougher than a vehicle of the line");
    assert!(!fleet.fallen(name), "alive as he comes in");
}

#[test]
fn no_leader_comes_in_without_a_hunt_on_our_track() {
    let cat = catalog();
    let mut c = Camp::new(&cat, SEED);
    let mut fleet = Fleet::default();
    let wps = vec![Vec2::new(20.0, 20.0), Vec2::new(90.0, 90.0)];
    assert_eq!(hunt_leader(&mut fleet, &cat, &c, 1, wps[0], 2, 0, wps.clone()), None, "no hunt");
    c.ops.push(op(OpKind::Hunt, far(&c, 0), 1));
    assert_eq!(hunt_leader(&mut fleet, &cat, &c, 1, wps[0], 2, 0, wps.clone()), None, "a hunt still setting off");
    assert!(fleet.asked.is_empty());
}

#[test]
fn the_leader_seen_on_the_stage_makes_the_hunt_known_once() {
    // Arrange: a hunt on our track nobody has told us of, its leader come in with the wave
    let cat = catalog();
    let mut c = Camp::new(&cat, SEED);
    c.ops.push(up(OpKind::Hunt, far(&c, 0)));
    let mut boss = Some(ops::hunt_name(&c).to_owned());

    // Act, assert: out of sight nothing; seen, the hunt is known; then nothing new
    assert_eq!(ops::hunt_field(&mut c, &mut boss, false, false), None);
    assert!(ops::hunt_sign(&c).is_none());
    assert_eq!(ops::hunt_field(&mut c, &mut boss, false, true), Some(HuntTurn::Seen));
    assert!(ops::hunt_sign(&c).is_some(), "it shows on the region from now on");
    assert_eq!(ops::hunt_field(&mut c, &mut boss, false, true), None, "said once");
    assert!(boss.is_some() && ops::hunt(&c).is_some(), "seeing him ends nothing");
}

#[test]
fn the_leaders_vehicle_destroyed_on_the_stage_ends_the_hunt() {
    // Arrange
    let cat = catalog();
    let mut c = Camp::new(&cat, SEED);
    c.ops.push(up(OpKind::Hunt, far(&c, 0)));
    c.pressure = 3;
    let mut boss = Some(ops::hunt_name(&c).to_owned());

    // Act
    let turn = ops::hunt_field(&mut c, &mut boss, true, true);

    // Assert
    assert_eq!(turn, Some(HuntTurn::Dead));
    assert!(boss.is_none() && ops::hunt(&c).is_none());
    assert_eq!(c.pressure, 2);
    assert_eq!(ops::hunt_field(&mut c, &mut boss, true, true), None, "nobody left on the stage to fall");
}

#[test]
fn with_no_leader_on_the_stage_nothing_ends_the_hunt() {
    // Arrange: a hunt on our track, but the first wave has not come yet (no vehicle carries the name: "fallen")
    let cat = catalog();
    let mut c = Camp::new(&cat, SEED);
    c.ops.push(up(OpKind::Hunt, far(&c, 0)));
    c.pressure = 3;
    let mut boss = None;

    // Act, assert
    assert_eq!(ops::hunt_field(&mut c, &mut boss, true, true), None);
    assert!(ops::hunt(&c).is_some_and(|o| !o.known));
    assert_eq!(c.pressure, 3);
}

#[test]
fn the_hunts_over_are_saved_and_an_old_save_has_none() {
    // Arrange: a campaign whose first hunt is over
    let cat = catalog();
    let mut c = Camp::new(&cat, SEED);
    c.ops.push(up(OpKind::Hunt, far(&c, 0)));
    ops::hunt_over(&mut c);
    let mut table: toml::Table = toml::from_str(&toml::to_string(&c).expect("written")).expect("a table");

    // Act
    let back: Camp = toml::from_str(&toml::to_string(&table).expect("written")).expect("read back");
    table.remove("hunts").expect("the hunts over are saved");
    let old: Camp = toml::from_str(&toml::to_string(&table).expect("written")).expect("a save made before reads");

    // Assert
    assert_eq!(ops::hunt_name(&back), ops::hunt_name(&c), "the next leader is the same after a save");
    assert_eq!(ops::hunt_name(&old), ops::hunt_name(&Camp::new(&cat, SEED)), "an old save starts from the first leader");
}

// ---- The factions' threads (design/fazioni.md §4.5)

/// Sector `n` held by `f`, its settlement in state `st`.
fn settle(c: &mut Camp, n: usize, f: &str, st: &str) {
    (c.nodes[n].faction, c.nodes[n].st, c.nodes[n].orig) = (Some(f.into()), Some(st.into()), Some(f.into()));
}

/// A campaign whose sectors hold nobody, and a sector one move ahead of the tank.
fn bare(cat: &Catalog) -> (Camp, usize) {
    let mut c = Camp::new(cat, SEED);
    for n in &mut c.nodes {
        (n.faction, n.st) = (None, None);
    }
    let near = c.reachable()[0];
    (c, near)
}

#[test]
fn a_siege_at_its_end_takes_the_settlement_for_the_horde_and_leaves_the_list() {
    // Arrange
    let cat = catalog();
    let (mut c, n) = bare(&cat);
    settle(&mut c, n, "ratti", "crisi");
    c.ops.push(op(OpKind::Siege, n, 1));
    assert!(!ops::horde_holds(&c, n));

    // Act
    ops::advance(&mut c, &cat);

    // Assert
    assert_eq!(c.nodes[n].st.as_deref(), Some("occupato"));
    assert!(ops::horde_holds(&c, n), "the Horde holds it, no other faction");
    assert!(c.ops.is_empty(), "the siege is over");
    assert_eq!(c.pressure, 1, "and counts as any operation done");
}

#[test]
fn a_settlement_another_faction_took_is_not_the_hordes() {
    let cat = catalog();
    let (mut c, n) = bare(&cat);
    settle(&mut c, n, "ratti", "occupato");
    c.nodes[n].orig = Some("coloni".into());
    assert!(!ops::horde_holds(&c, n), "the rats hold what was the Free Peoples'");
    settle(&mut c, n, "ratti", "crisi");
    assert!(!ops::horde_holds(&c, n), "in crisis is not taken");
}

#[test]
fn a_settlement_the_horde_took_has_its_base_whatever_the_dice() {
    // Arrange: a sector before the column of the bases, and a roll over their chance
    let cat = catalog();
    let (mut c, n) = bare(&cat);
    const OVER: f64 = 0.999;
    assert!(f64::from(c.nodes[n].col) < rule(&cat, "base_col_min") && OVER >= rule(&cat, "base_chance"));
    assert!(!base_on(&cat, &c, n, OVER), "by the dice alone, no base");

    // Act
    settle(&mut c, n, "culto", "tranquillo");
    c.ops.push(op(OpKind::Siege, n, 1));
    ops::advance(&mut c, &cat);

    // Assert
    assert!(base_on(&cat, &c, n, OVER));
}

#[test]
fn the_friends_tell_of_the_operations_at_each_move() {
    // Arrange: a radio relay being set up one move ahead, the merchants, friends of ours, on the sector beside it
    let cat = catalog();
    let (mut c, n) = bare(&cat);
    c.ops.push(op(OpKind::Relay, n, 5));
    let beside = c.nodes[n].next.iter().copied().find(|&m| m != c.cur && !c.nodes[m].fin).expect("a sector beside it");
    settle(&mut c, beside, "mercanti", "tranquillo");
    c.rep.insert("mercanti".into(), cat.r("factions.rep_friend") as i32);

    // Act
    ops::turn(&mut c, &cat);

    // Assert
    assert!(c.ops[0].known, "told with the move, not only when the stage is played");
}

#[test]
fn a_friend_where_the_tank_is_tells_of_the_hunt_on_its_track() {
    // Arrange: a hunt on our track that began far away, the merchants, friends of ours, holding the tank's sector
    let cat = catalog();
    let (mut c, _) = bare(&cat);
    let began = c.nodes.iter().rev().find(|x| !x.fin && x.id != c.cur && !c.nodes[c.cur].next.contains(&x.id) && !x.next.iter().any(|m| c.nodes[c.cur].next.contains(m))).expect("a sector far from the tank").id;
    c.ops.push(up(OpKind::Hunt, began));
    c.rep.insert("mercanti".into(), cat.r("factions.rep_friend") as i32);

    // Act, assert: friends where the hunt began have nothing to tell any more
    let far_friend = c.nodes[began].next[0];
    settle(&mut c, far_friend, "mercanti", "tranquillo");
    assert!(friends_tell(&cat, &mut c).is_empty(), "the hunt is not there any more");

    // Act, assert: friends where the tank is do
    let here = c.cur;
    settle(&mut c, here, "mercanti", "tranquillo");
    assert_eq!(friends_tell(&cat, &mut c), vec![0]);
    assert!(ops::hunt_sign(&c).is_some());
}

#[test]
fn the_free_peoples_hiding_gives_the_next_stage_more_time_and_only_that_one() {
    // Arrange: the deal made on this stage, whose radio post was not destroyed
    let cat = catalog();
    let mut c = Camp::new(&cat, SEED);
    let next = c.reachable()[0];
    let plain = ops::stage_clock(&cat, &c, next);
    const HIDE_S: i32 = 120;
    c.q.insert(HIDE_KEY.into(), HIDE_S);

    // Act: the stage is left
    ops::carry_delay(&cat, &mut c, 0.0);

    // Assert
    assert_eq!(ops::stage_clock(&cat, &c, next), plain + f64::from(HIDE_S));
    assert!(!c.q.contains_key(HIDE_KEY), "the deal is spent");

    // Act, assert: the stage after, with its radio post destroyed
    const RADIO_S: f64 = 90.0;
    ops::carry_delay(&cat, &mut c, RADIO_S);
    assert_eq!(ops::stage_clock(&cat, &c, next), plain + RADIO_S, "the hiding does not come twice");
}

#[test]
fn the_mission_done_on_a_besieged_sector_breaks_the_siege_and_its_faction_thanks_the_tank() {
    // Arrange
    let cat = catalog();
    let (mut c, n) = bare(&cat);
    settle(&mut c, n, "disertori", "crisi");
    c.ops.push(op(OpKind::Siege, n, 1));
    c.pressure = 2;
    c.rep.clear();
    let mut lines = Vec::new();

    // Act
    let stopped = ops::stop_here(&cat, &mut c, n, &mut lines);

    // Assert
    assert_eq!(stopped, Some(OpKind::Siege));
    assert!(c.ops.is_empty());
    assert_eq!(c.pressure, 1);
    assert_eq!(c.nodes[n].st.as_deref(), Some("tranquillo"), "the settlement breathes again");
    assert_eq!(c.rep.get("disertori").copied(), Some(cat.r("factions.siege_rep") as i32));
    assert!(!lines.is_empty(), "the radio says the standing");
}

#[test]
fn the_mission_done_stops_any_other_operation_as_before() {
    let cat = catalog();
    let (mut c, n) = bare(&cat);
    settle(&mut c, n, "disertori", "tranquillo");
    c.ops.push(op(OpKind::Fob, n, 1));
    c.pressure = 2;
    c.rep.clear();
    let mut lines = Vec::new();
    assert_eq!(ops::stop_here(&cat, &mut c, n, &mut lines), Some(OpKind::Fob));
    assert_eq!((c.ops.len(), c.pressure), (0, 1));
    assert!(lines.is_empty() && c.rep.get("disertori").is_none(), "no settlement was saved");
    assert_eq!(ops::stop_here(&cat, &mut c, n, &mut lines), None, "nothing left to stop");
}
