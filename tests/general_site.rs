//! Step G6c of design/ia-generale.md (§3.1), its second part: the outpost being built. While the Horde builds it,
//! the stage of its sector has the building site by the outpost's camp, its engineers at work; their deaths or the
//! camp's fall stop it: no base, and the Horde's front a move behind. Built, the outpost is a base on its sector, and
//! its sector and the ones beside it have a camp more and the general a level higher. The rules called alone, on the
//! shipped `campaign.ops_fob_*` values.

use std::path::PathBuf;

use rustline::{
    campaign::{
        base_on,
        catalog::Catalog,
        ops::{self, Op, OpKind},
        region::Camp,
    },
    config::GameConfig,
    content::data::load,
    world::modular::{self, ModCfg},
};

/// The tests' campaign.
const SEED: u32 = 20_261_221;
/// A roll of the sector's dice that never gives a base by itself.
const NO_ROLL: f64 = 0.999;

fn catalog() -> Catalog {
    let content = load(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("data")).expect("data/ loads").0;
    Catalog::from_content(&content)
}

fn rule(cat: &Catalog, key: &str) -> f64 {
    cat.r(&format!("campaign.{key}"))
}

/// The outpost on sector `node`: built, or `left` moves from it.
fn fob(node: usize, left: u32) -> Op {
    Op { kind: OpKind::Fob, node, left, known: false, up: left == 0 }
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
fn the_outpost_built_is_a_base_on_its_sector_and_the_one_being_built_is_not() {
    // Arrange
    let cat = catalog();
    let (mut c, here, beside, _) = region(&cat);
    assert!(!base_on(&cat, &c, here, NO_ROLL), "no base by the roll");

    // Act, assert: being built, no base; built, a base on its sector only
    c.ops.push(fob(here, 1));
    assert!(!base_on(&cat, &c, here, NO_ROLL), "the outpost being built is no base yet");
    assert!(ops::site_here(&c, here).is_some(), "its stage has the building site");
    c.ops[0] = fob(here, 0);
    assert!(base_on(&cat, &c, here, NO_ROLL), "the outpost built is a base");
    assert!(!base_on(&cat, &c, beside, NO_ROLL), "on its own sector only");
    assert!(ops::site_here(&c, here).is_none(), "built, no building site any more");
}

#[test]
fn the_outpost_built_raises_the_generals_level_and_its_camps_on_its_sector_and_beside_it() {
    // Arrange
    let cat = catalog();
    let (up, more) = (rule(&cat, "ops_fob_level") as u8, rule(&cat, "ops_fob_camps") as usize);
    assert!(up >= 1 && more >= 1, "the shipped rules give something");
    let (mut c, here, beside, far) = region(&cat);
    c.ops.push(fob(here, 0));

    // Act, assert
    for n in [here, beside] {
        assert_eq!(ops::stage_level(&cat, &c, n, 1), 1 + up, "sector {n}: the general a level higher");
        assert_eq!(ops::fob_camps(&cat, &c, n), more, "sector {n}: a camp more");
    }
    assert_eq!(ops::stage_level(&cat, &c, far, 1), 1, "not farther");
    assert_eq!(ops::fob_camps(&cat, &c, far), 0);
}

#[test]
fn the_outpost_being_built_raises_nothing() {
    let cat = catalog();
    let (mut c, here, beside, _) = region(&cat);
    c.ops.push(fob(here, 2));
    assert_eq!((ops::stage_level(&cat, &c, beside, 2), ops::fob_camps(&cat, &c, beside)), (2, 0));
}

#[test]
fn two_outposts_round_a_sector_count_once_and_the_level_stays_under_its_top() {
    // Arrange: two outposts built round a sector, a general already at the top of the outposts' raise
    let cat = catalog();
    let top = rule(&cat, "ops_fob_level_max") as u8;
    let (mut c, here, beside, _) = region(&cat);
    c.ops.push(fob(here, 0));
    c.ops.push(fob(beside, 0));

    // Act, assert
    assert_eq!(ops::stage_level(&cat, &c, here, 1), 1 + rule(&cat, "ops_fob_level") as u8, "once");
    assert_eq!(ops::fob_camps(&cat, &c, here), rule(&cat, "ops_fob_camps") as usize, "once");
    assert_eq!(ops::stage_level(&cat, &c, here, top), top, "never over the top");
}

#[test]
fn the_last_stand_keeps_its_level_beside_an_outpost() {
    let cat = catalog();
    let mut c = Camp::new(&cat, SEED);
    let fin = c.nodes.iter().position(|n| n.fin).expect("the army's camp");
    let beside = c.nodes.iter().find(|n| n.next.contains(&fin)).expect("a sector beside the army's camp").id;
    c.ops.push(fob(beside, 0));
    assert_eq!((ops::stage_level(&cat, &c, fin, 5), ops::fob_camps(&cat, &c, fin)), (5, 0));
}

#[test]
fn the_building_site_stopped_leaves_no_base_eases_the_horde_and_puts_its_front_a_move_behind() {
    // Arrange
    let cat = catalog();
    let (mut c, here, _, _) = region(&cat);
    c.ops.push(fob(here, 1));
    c.pressure = 2;
    let front = c.front;

    // Act
    let down = ops::site_down(&mut c, here);

    // Assert
    assert!(down);
    assert!(c.ops.is_empty(), "off the list");
    assert_eq!(c.pressure, 1, "an operation stopped");
    assert_eq!(c.front, front - c.front_step, "the front a move behind");
    assert!(!base_on(&cat, &c, here, NO_ROLL), "no base");
}

#[test]
fn only_an_outpost_still_being_built_is_stopped_so() {
    let cat = catalog();
    let (mut c, here, beside, _) = region(&cat);
    c.ops.push(fob(here, 0));
    c.ops.push(Op { kind: OpKind::Relay, node: beside, left: 1, known: false, up: false });
    c.pressure = 2;
    let front = c.front;
    assert!(!ops::site_down(&mut c, here), "the outpost built falls with its base");
    assert!(!ops::site_down(&mut c, beside), "a relay is no building site");
    assert_eq!((c.ops.len(), c.pressure, c.front), (2, 2, front));
}

#[test]
fn the_stages_mission_that_stops_an_outpost_puts_the_front_a_move_behind_too() {
    // Arrange: the provisional rule, the mission done on the stage of an outpost being built
    let cat = catalog();
    let (mut c, here, beside, _) = region(&cat);
    c.ops.push(fob(here, 1));
    c.ops.push(Op { kind: OpKind::Supply, node: beside, left: 1, known: false, up: false });
    let front = c.front;

    // Act, assert
    assert_eq!(ops::stop(&mut c, here), Some(OpKind::Fob));
    assert_eq!(c.front, front - c.front_step, "an outpost stopped, the front a move behind");
    assert_eq!(ops::stop(&mut c, beside), Some(OpKind::Supply));
    assert_eq!(c.front, front - c.front_step, "another operation stopped moves no front");
}

#[test]
fn on_the_stage_the_building_site_falls_once_when_its_engineers_die_or_its_camp_falls() {
    let cat = catalog();
    let (mut c, here, _, _) = region(&cat);
    c.ops.push(fob(here, 1));
    assert!(!ops::site_field(&mut c, here, false), "at work, nothing");
    assert_eq!(c.ops.len(), 1);
    assert!(ops::site_field(&mut c, here, true), "stopped");
    assert!(!ops::site_field(&mut c, here, true), "once");
}

#[test]
fn the_base_of_an_outpost_built_fallen_takes_the_outpost_with_it() {
    // Arrange
    let cat = catalog();
    let (mut c, here, beside, _) = region(&cat);
    c.ops.push(fob(here, 0));

    // Act
    let gone = ops::fob_fallen(&mut c, here);

    // Assert
    assert!(gone);
    assert!(c.ops.is_empty());
    assert_eq!(ops::stage_level(&cat, &c, beside, 1), 1, "nothing raised any more");
    assert!(!ops::fob_fallen(&mut c, here), "once");
}

#[test]
fn a_known_outpost_built_is_told_on_the_sectors_it_raises() {
    let cat = catalog();
    let (mut c, here, beside, far) = region(&cat);
    c.ops.push(fob(here, 0));
    assert_eq!(ops::fob_sign(&cat, &c, beside), None, "unknown, no sign");
    c.ops[0].known = true;
    assert_eq!(ops::fob_sign(&cat, &c, beside).as_deref(), Some("avamposto vicino: comandante più forte"));
    assert_eq!(ops::fob_sign(&cat, &c, far), None);
}

#[test]
fn the_stage_of_an_outpost_being_built_has_its_site_by_a_raiders_camp_and_no_other_stage_has() {
    // Arrange: the looks whose stages have an outpost
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let cfg = GameConfig::load(&root.join("config/game.toml")).expect("config/game.toml loads");
    let shipped: ModCfg = toml::from_str(&std::fs::read_to_string(root.join("config/modules.toml")).expect("modules.toml")).expect("parses");

    for look in ["verde", "deserto", "montagna"] {
        let plain = ModCfg { force_look: Some(look.into()), ..shipped.clone() };
        let with_site = ModCfg { site: true, ..plain.clone() };
        let with_base = ModCfg { site: true, horde_base: true, ..plain.clone() };
        let mut sites = 0;
        for seed in 1..=4u32 {
            // Act
            let (_, none) = modular::build(&cfg, &plain, seed, &mut |_| {}).expect("the stage generates");
            let (_, land) = modular::build(&cfg, &with_site, seed, &mut |_| {}).expect("the stage generates");
            let (_, base) = modular::build(&cfg, &with_base, seed, &mut |_| {}).expect("the stage generates");

            // Assert
            assert_eq!(none.made.site, None, "{look}, seed {seed}: a building site on a stage that has none");
            assert_eq!(base.made.site, None, "{look}, seed {seed}: a base is built already");
            let Some(at) = land.made.site else { continue };
            sites += 1;
            let near = |s: &rustline::world::plot::Site| (s.x - at[0]).abs() <= 1 && (s.z - at[1]).abs() <= 1;
            let camps: Vec<[i32; 2]> = land.sites.iter().filter(|s| s.kind == rustline::world::plot::SiteKind::Camp).map(|s| [s.x, s.z]).collect();
            assert!(land.sites.iter().any(|s| s.kind == rustline::world::plot::SiteKind::Camp && near(s)), "{look}, seed {seed}: the site at {at:?} is by no camp: {camps:?}");
            assert_eq!(land.made.base, None, "{look}, seed {seed}: a site builds no base");
        }
        assert!(sites > 0, "{look}: no stage with a building site in four seeds");
    }
}
