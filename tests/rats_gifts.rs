//! The Desert Rats' two super specialists in the campaign (design/ratti-nuove-unita.md §2, design/fazioni.md §4.1;
//! `campaign::gifts`): which mission gives which, what the region says, the prototype delivered and the siege broken,
//! the man picked on the stage and at the field workshop, the save. The rules called alone, on the shipped values.

use std::{collections::BTreeMap, path::PathBuf};

use bevy::prelude::*;
use rustline::{
    campaign::{
        catalog::Catalog,
        gifts::{At, Field, Gift, KINDS, RATS, Spot, ask_window, at, choose, delivered, field_spots, forget_dead, give, kinds, offers, siege_broken, signs, spots, waiting},
        new_save,
        ops::{Op, OpKind},
        region::Camp,
        run::{Carry, CarryMan, CarrySquad},
        runsave::{SaveAt, load_save, write_save},
        squads::SquadLink,
    },
    config::GameConfig,
    content::data::load,
    systems::{
        infantry::{Infantry, Side, Soldier, Squad},
        pathing::NavGrid,
    },
    world::{VoxelMap, generate_map},
};

/// The tests' campaign.
const SEED: u32 = 20_261_224;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn catalog() -> Catalog {
    Catalog::from_content(&load(&root().join("data")).expect("data/ loads").0)
}

fn config() -> GameConfig {
    GameConfig::load(&root().join("config/game.toml")).expect("config/game.toml loads")
}

/// The road that goes farthest ahead (some go back).
fn ahead(c: &Camp) -> usize {
    c.reachable().into_iter().filter(|&n| !c.nodes[n].fin).max_by_key(|&n| c.nodes[n].col).expect("a road")
}

/// A campaign whose only enclaves of the Rats' are the one the tank is at, in the first column that gives anything, and
/// one a move ahead of it. Returns both sectors.
fn region(cat: &Catalog) -> (Camp, usize, usize) {
    let mut c = Camp::new(cat, SEED);
    for n in &mut c.nodes {
        (n.faction, n.orig, n.st) = (None, None, None);
    }
    while f64::from(c.nodes[c.cur].col) < cat.r("factions.gift_col_min") {
        c.cur = ahead(&c);
        c.visited.push(c.cur);
    }
    let (here, next) = (c.cur, ahead(&c));
    for n in [here, next] {
        (c.nodes[n].faction, c.nodes[n].orig, c.nodes[n].st) = (Some(RATS.into()), Some(RATS.into()), Some("tranquillo".into()));
    }
    (c.ops, c.rep) = (Vec::new(), BTreeMap::new());
    (c, here, next)
}

fn siege(node: usize, known: bool) -> Op {
    Op { kind: OpKind::Siege, node, left: 2, known, up: false }
}

/// A standing of friends with the Rats.
fn friends(cat: &Catalog, c: &mut Camp) {
    c.rep.insert(RATS.into(), cat.r("factions.rep_friend") as i32);
}

fn man(kind: &str, name: &str) -> CarryMan {
    CarryMan { kind: kind.into(), rank: 2, xp: 90.0, hp: 1.0, name: name.into(), face: 77, stay: false }
}

/// The tank's men: a squad of `n` riflemen for each of `sizes`.
fn carry(cat: &Catalog, sizes: &[usize]) -> Carry {
    let squads = sizes.iter().map(|&n| CarrySquad { name: "Fucilieri".into(), slots: vec!["rifle".into(); n], mem: (0..n).map(|k| man("rifle", &format!("Uomo {k}"))).collect(), ..CarrySquad::default() });
    Carry { squads: squads.collect(), ..Carry::fresh(cat) }
}

/// Our squads of `sizes` riflemen on a stage's ground.
fn field(cfg: &GameConfig, sizes: &[usize]) -> (VoxelMap, Infantry) {
    let map = generate_map(cfg, 7).expect("the map generates");
    let rifle = cfg.role.iter().position(|r| r.id == "rifle").expect("rifle");
    let one = |s: usize, k: usize| {
        let mut m = Soldier::new(rifle, Vec2::new(50.0 + 6.0 * s as f32, 50.0 + k as f32), 1.0, 0.0, cfg.infantry.hp);
        m.name = format!("Uomo {s}{k}");
        m
    };
    let squads = sizes.iter().enumerate().map(|(s, &n)| Squad::new(Side::Player, (0..n).map(|k| one(s, k)).collect())).collect();
    let mut inf = Infantry { squads, nav: NavGrid::flat(200, 1.0), selected: None, links: Default::default() };
    inf.number_squads();
    (map, inf)
}

fn role<'a>(cfg: &'a GameConfig, m: &Soldier) -> &'a str {
    &cfg.role[m.role].id
}

#[test]
fn a_campaign_gives_one_of_each_and_which_mission_gives_which_changes_with_the_campaign() {
    let all: Vec<_> = (0..64).map(kinds).collect();
    assert!(all.iter().all(|(t, m)| t != m && KINDS.contains(t) && KINDS.contains(m)));
    let exo = all.iter().filter(|k| k.0 == "exo").count();
    assert!((16..=48).contains(&exo), "{exo} campaigns of 64 train the powered armour");
}

#[test]
fn the_region_tells_the_prototype_and_a_known_siege_and_nothing_where_there_is_nothing() {
    // Arrange
    let cat = catalog();
    let (mut c, here, next) = region(&cat);

    // Act, assert: the prototype alone
    assert_eq!(offers(&cat, &c, next), [Gift::Training]);
    let line = signs(&cat, &c, next);
    assert!(line.len() == 1 && line[0].contains("relitto conteso") && line[0].contains(Gift::Training.prize(Gift::Training.kind(&c))), "{line:?}");
    // a siege: offered on its stage, told only once known, and that it asks for friends
    c.ops = vec![siege(next, false)];
    assert_eq!(offers(&cat, &c, next), [Gift::Training, Gift::Man]);
    assert_eq!(signs(&cat, &c, next).len(), 1, "not known yet");
    c.ops[0].known = true;
    assert!(signs(&cat, &c, next)[1].contains("solo se amici"));
    friends(&cat, &mut c);
    assert!(!signs(&cat, &c, next)[1].contains("solo se amici"));
    // hostile, or the Horde's, or another's, or too near the start: nothing
    let nothing = |c: &Camp, why: &str| assert!(offers(&cat, c, next).is_empty(), "{why}");
    let mut d = c.clone();
    d.rep.insert(RATS.into(), -(cat.r("factions.rep_friend") as i32));
    nothing(&d, "hostile");
    let mut d = c.clone();
    d.nodes[next].st = Some("occupato".into());
    nothing(&d, "taken by the Horde");
    let mut d = c.clone();
    d.nodes[next].faction = Some("coloni".into());
    nothing(&d, "the Free Peoples'");
    let mut d = c.clone();
    d.nodes[next].col = 0;
    nothing(&d, "the first column");
    // earned, neither is offered again anywhere
    c.q.insert(Gift::Training.key().into(), 1);
    c.q.insert(Gift::Man.key().into(), 2);
    assert!(offers(&cat, &c, next).is_empty() && offers(&cat, &c, here).is_empty());
}

#[test]
fn the_prototype_delivered_earns_the_training_once_and_draws_the_horde_on_the_next_enclave() {
    // Arrange
    let cat = catalog();
    let (mut c, here, next) = region(&cat);

    // Act
    let first = delivered(&cat, &mut c, here);

    // Assert: waiting, and a siege known ahead, a move later than the Horde's own
    assert_eq!(first, (true, Some(next)));
    assert_eq!((at(&c, Gift::Training), waiting(&c)), (At::Waiting, Some(Gift::Training)));
    let op = c.ops.iter().find(|o| o.kind == OpKind::Siege).expect("a siege");
    let own = rustline::campaign::ops::moves(&cat, OpKind::Siege);
    assert_eq!((op.node, op.known, op.up, op.left), (next, true, false, own + cat.r("factions.gift_siege_late") as u32));
    // once a campaign
    assert_eq!(delivered(&cat, &mut c, here), (false, None));
    assert_eq!(c.ops.len(), 1);
}

#[test]
fn the_prototype_draws_no_second_siege_nor_one_with_no_enclave_ahead() {
    let cat = catalog();
    let (base, here, next) = region(&cat);
    let mut c = base.clone();
    c.ops = vec![siege(next, true)];
    assert_eq!(delivered(&cat, &mut c, here), (true, None), "one is under way already");
    assert_eq!(c.ops.len(), 1);
    let mut c = base;
    c.nodes[next].faction = None;
    assert_eq!(delivered(&cat, &mut c, here), (true, None), "no enclave ahead");
    assert!(c.ops.is_empty());
}

#[test]
fn the_siege_broken_gives_a_man_only_to_friends() {
    let cat = catalog();
    let (mut c, here, _) = region(&cat);
    c.ops = vec![siege(here, true)];
    assert!(!siege_broken(&cat, &mut c, here), "not friends");
    assert_eq!(at(&c, Gift::Man), At::Open);
    friends(&cat, &mut c);
    assert!(siege_broken(&cat, &mut c, here));
    assert_eq!(at(&c, Gift::Man), At::Waiting);
    assert!(!siege_broken(&cat, &mut c, here), "once a campaign");
    c.q.clear();
    c.ops.clear();
    assert!(!siege_broken(&cat, &mut c, here), "no siege there");
}

#[test]
fn what_waits_and_what_is_given_come_back_from_the_save() {
    // Arrange
    let cat = catalog();
    let (mut c, _, _) = region(&cat);
    c.q.insert(Gift::Training.key().into(), 2);
    c.q.insert(Gift::Man.key().into(), 1);
    let mut men = carry(&cat, &[2]);
    give(&cat, &mut men, Gift::Training, Gift::Training.kind(&c), Spot::Man(0, 1));
    let path = std::env::temp_dir().join(format!("rustline_rats_gifts_{}.toml", std::process::id()));

    // Act
    let node = c.cur;
    write_save(&path, &new_save(&cat, c.clone(), Some(men.clone()), SaveAt::Map, node, "medium")).expect("the save is written");
    let back = load_save(&path).expect("the save loads");
    let _ = std::fs::remove_file(&path);

    // Assert
    assert_eq!((at(&back.camp, Gift::Training), at(&back.camp, Gift::Man)), (At::Given, At::Waiting));
    assert_eq!(kinds(back.camp.seed), kinds(c.seed));
    assert_eq!(back.carry.expect("a carry").squads, men.squads);
}

#[test]
fn a_super_specialist_dead_is_lost_unless_the_rule_reopens_his_mission() {
    // Arrange: the training given, its man gone
    let mut cat = catalog();
    let (mut c, _, _) = region(&cat);
    c.q.insert(Gift::Training.key().into(), 2);
    let kind = Gift::Training.kind(&c);
    let gone = carry(&cat, &[2]);

    // Act, assert: as shipped, for good
    assert!(forget_dead(&cat, &mut c, &gone).is_empty());
    assert_eq!(at(&c, Gift::Training), At::Given);
    // the rule off: open again, but not while he lives
    cat.rules.insert("factions.gift_dead_for_good".into(), 0.0);
    let mut alive = gone.clone();
    give(&cat, &mut alive, Gift::Training, kind, Spot::Man(0, 0));
    assert!(forget_dead(&cat, &mut c, &alive).is_empty());
    assert_eq!(forget_dead(&cat, &mut c, &gone), [Gift::Training]);
    assert_eq!(at(&c, Gift::Training), At::Open);
}

#[test]
fn at_the_field_workshop_the_man_trained_keeps_his_name_and_starts_from_level_1() {
    // Arrange
    let cat = catalog();
    let mut c = carry(&cat, &[2, 1]);

    // Act
    assert_eq!(spots(&cat, &c, Gift::Training), [Spot::Man(0, 0), Spot::Man(0, 1), Spot::Man(1, 0)]);
    let line = give(&cat, &mut c, Gift::Training, "exo", Spot::Man(0, 1));

    // Assert
    assert!(line.contains("Squadra 1") && line.contains("armatura potenziata"), "{line}");
    let m = &c.squads[0].mem[1];
    assert_eq!((m.kind.as_str(), m.rank, m.name.as_str(), m.face), ("exo", 1, "Uomo 1", 77));
    assert_eq!(c.squads[0].slots, ["rifle", "exo"]);
    // he is trained once: he is no longer among the men to train
    assert_eq!(spots(&cat, &c, Gift::Training), [Spot::Man(0, 0), Spot::Man(1, 0)]);
}

#[test]
fn the_formed_man_takes_a_free_place_and_anothers_only_when_there_is_none() {
    let cat = catalog();
    let size = cat.r("economy.squad_max_size") as usize;
    let most = rustline::campaign::barracks::max_squads(&cat, false);
    // room in a squad, and for a new one
    let mut c = carry(&cat, &[size, size - 1]);
    assert_eq!(spots(&cat, &c, Gift::Man), [Spot::Squad(1), Spot::New]);
    assert!(give(&cat, &mut c, Gift::Man, "cloak", Spot::Man(0, 0)).is_empty(), "nobody leaves while there is room");
    assert!(!give(&cat, &mut c, Gift::Man, "cloak", Spot::Squad(1)).is_empty());
    assert_eq!((c.squads[1].mem.len(), c.squads[1].mem[size - 1].kind.as_str()), (size, "cloak"));
    let mut c = carry(&cat, &[size]);
    give(&cat, &mut c, Gift::Man, "cloak", Spot::New);
    assert_eq!((c.squads.len(), c.squads[1].name.as_str(), c.squads[1].mem.len()), (2, "Operativo mimetico", 1));
    // all full: in the place of a man
    let mut c = carry(&cat, &vec![size; most]);
    let v = spots(&cat, &c, Gift::Man);
    assert!(v.len() == size * most && v.iter().all(|s| matches!(s, Spot::Man(..))), "{v:?}");
    give(&cat, &mut c, Gift::Man, "cloak", Spot::Man(1, 2));
    let q = &c.squads[1];
    assert_eq!((q.mem.len(), q.mem[2].kind.as_str(), q.slots[2].as_str()), (size, "cloak", "cloak"));
    assert_ne!(q.mem[2].name, "Uomo 2", "another man");
    assert!(c.squads.iter().all(|q| q.mem.len() <= size));
}

#[test]
fn on_the_stage_the_man_picked_is_trained_where_he_stands_and_a_joined_squad_goes_out_with_him_so() {
    // Arrange: a squad carried in and one that joined, a veteran one
    let (cat, cfg) = (catalog(), config());
    let (mut c, _, _) = region(&cat);
    c.q.insert(Gift::Training.key().into(), 1);
    let kind = Gift::Training.kind(&c);
    let (map, mut inf) = field(&cfg, &[2, 3]);
    let mut link = SquadLink { joined: vec![(1, "Volontari".into(), vec!["rifle".into(); 3])], ranks: vec![(1, 2)], ..SquadLink::default() };
    let (win, spots) = ask_window(&cat, &cfg, &c, &inf, Gift::Training);
    assert_eq!((win.choices.len(), spots.len(), spots.last()), (6, 6, Some(&Spot::Later)), "five men and not now");
    let was = inf.squads[1].soldiers[2].pos;

    // Act
    let mut f = Field { cfg: &cfg, map: &map, inf: &mut inf, bl: None, link: &mut link };
    let said = choose(&cat, &mut c, &mut f, Gift::Training, Spot::Man(1, 2), Vec2::splat(60.0)).expect("trained");

    // Assert
    assert!(said.contains("Uomo 12"), "{said}");
    let m = &inf.squads[1].soldiers[2];
    assert_eq!((role(&cfg, m), m.job.rank, m.pos, m.name.as_str()), (kind, 1, was, "Uomo 12"));
    assert_eq!(link.joined[0].2, ["rifle", "rifle", kind]);
    assert_eq!(link.man_ranks, [(1, vec![2, 2, 1])]);
    assert_eq!(at(&c, Gift::Training), At::Given);
    assert!(!field_spots(&cat, &cfg, &inf, Gift::Training).contains(&Spot::Man(1, 2)), "not trained twice");
    let mut f = Field { cfg: &cfg, map: &map, inf: &mut inf, bl: None, link: &mut link };
    assert_eq!(choose(&cat, &mut c, &mut f, Gift::Training, Spot::Man(0, 0), Vec2::splat(60.0)), None, "given already");
}

#[test]
fn on_the_stage_the_formed_man_comes_down_in_a_squad_a_new_one_or_in_a_mans_place_and_put_off_he_waits() {
    let (cat, cfg) = (catalog(), config());
    let size = cat.r("economy.squad_max_size") as usize;
    let most = rustline::campaign::barracks::max_squads(&cat, false);
    let (mut base, _, _) = region(&cat);
    base.q.insert(Gift::Man.key().into(), 1);
    let kind = Gift::Man.kind(&base);
    let by = Vec2::splat(60.0);
    let pick = |sizes: &[usize], spot: Spot| {
        let (map, mut inf) = field(&cfg, sizes);
        let (mut c, mut link) = (base.clone(), SquadLink::default());
        let mut f = Field { cfg: &cfg, map: &map, inf: &mut inf, bl: None, link: &mut link };
        let said = choose(&cat, &mut c, &mut f, Gift::Man, spot, by);
        (said, inf, at(&c, Gift::Man))
    };
    // put off: nothing changes
    let (said, inf, state) = pick(&[2], Spot::Later);
    assert!(said.is_some() && inf.squads[0].soldiers.len() == 2 && state == At::Waiting);
    // in a squad with room
    let (_, inf, state) = pick(&[2], Spot::Squad(0));
    let m = inf.squads[0].soldiers.last().expect("a man");
    assert_eq!((inf.squads[0].soldiers.len(), role(&cfg, m), m.job.rank, state), (3, kind, 1, At::Given));
    assert!(m.pos.distance(by) < 6.0 && m.face != 0, "beside the tank, his own face");
    // a new squad, with a number of its own
    let (_, inf, _) = pick(&[size], Spot::New);
    assert_eq!((inf.squads.len(), inf.squads[1].soldiers.len(), inf.squads[1].num), (2, 1, 2));
    // nobody's place while there is room; with none, the man's, where he stood
    let (said, _, state) = pick(&[2], Spot::Man(0, 0));
    assert_eq!((said, state), (None, At::Waiting));
    let full = vec![size; most];
    let (said, inf, state) = pick(&full, Spot::Man(1, 0));
    assert!(said.expect("done").contains("Uomo 10"));
    let q = &inf.squads[1];
    assert_eq!((q.soldiers.len(), role(&cfg, &q.soldiers[0]), q.soldiers[0].pos, state), (size, kind, Vec2::new(56.0, 50.0), At::Given));
}

#[test]
fn every_stage_of_the_rats_has_a_wreck_for_the_prototype() {
    // Arrange: enclaves of the Rats' in the first campaigns, two for each (sixty looked at on 2026-12-24 had eight
    // wrecks or more each)
    let (cat, cfg) = (catalog(), config());
    let mut seen = 0;
    for seed in 1..=4u32 {
        let mut c = Camp::new(&cat, seed);
        let nodes: Vec<usize> = (0..c.nodes.len()).filter(|&n| !c.nodes[n].fin && c.nodes[n].col >= 2).step_by(5).take(2).collect();
        for n in nodes {
            c.nodes[n].faction = Some(RATS.into());
            let Some(m) = rustline::campaign::sector_stage(&root(), &cat, &c, n).expect("the stage's settings") else { continue };
            // Act
            let (_, land) = rustline::world::modular::build(&cfg, &m, rustline::campaign::runsave::sector_seed(seed, n) as u32, &mut |_| {}).expect("the stage generates");
            // Assert
            assert!(!land.wrecks.is_empty(), "campaign {seed}, sector {n}: no wreck");
            seen += 1;
        }
    }
    assert!(seen >= 6, "{seen} stages looked at");
}
