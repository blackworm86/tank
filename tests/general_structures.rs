//! Step G5a of design/ia-generale.md (§4, §4.1, Q15): the Horde's structures other than the camp. A depot and the
//! radio post stand until they are destroyed or taken: taken when none of their defenders is left within the guard's
//! ring and one of our men stands inside for the take's time. A depot taken pays and one blown up leaves the later
//! waves fewer vehicles, never both; the radio post destroyed silences the general, taken intact it marks the Horde's
//! structures and the general keeps talking, never both. A structure taken or destroyed is no place to fall back on.
//! The shipped `[ai]` values; a flat grid.

use std::path::PathBuf;

use bevy::prelude::*;
use rustline::{
    config::GameConfig,
    horde::command::watch_depots,
    systems::{
        combat::{Battle, Rules, StructEvent},
        command::{Command, Place, PlaceKind, take_step, wave_vehicles_kept},
        infantry::{Infantry, Side, Soldier, Squad},
        pathing::NavGrid,
        tank::{Ground, Tank},
    },
    world::modular::{self, ModCfg},
};

const DT: f32 = 1.0 / 60.0;
const START: Vec2 = Vec2::new(5.0, 100.0);
const EXIT: Vec2 = Vec2::new(195.0, 100.0);
/// The camp the radio post stands on, a second camp, the depot; far from everything.
const RADIO: Vec2 = Vec2::new(150.0, 150.0);
const CAMP: Vec2 = Vec2::new(60.0, 150.0);
const DEPOT: Vec2 = Vec2::new(100.0, 50.0);
const AWAY: Vec2 = Vec2::new(195.0, 5.0);
/// The places' indices in [`field`].
const P_RADIO: usize = 0;
const P_DEPOT: usize = 2;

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

/// One man of ours at `ours` and two raiders at `theirs`, all holding their fire; the tank parked at [`AWAY`]; a
/// general over the radio post's camp, a second camp and a depot.
fn field(cfg: &GameConfig, ours: Vec2, theirs: Vec2) -> (Infantry, Battle, Tank) {
    let hp = cfg.infantry.hp;
    let quiet = |p: Vec2| {
        let mut m = Soldier::new(0, p, 1.0, 0.0, hp);
        m.cool = 1e9;
        m
    };
    let inf = Infantry {
        squads: vec![Squad::new(Side::Player, vec![quiet(ours)]), Squad::new(Side::Raider, (0..2).map(|i| quiet(theirs + Vec2::new(i as f32 * 0.4, 0.0))).collect())],
        nav: NavGrid::flat(200, 1.0),
        selected: None,
        links: Default::default(),
    };
    let mut b = Battle::new(&cfg.combat, 7);
    b.add_band(&cfg.ai, 1, 2, 2, vec![theirs]);
    let place = |kind, at| Place { kind, at, face: 0.0, value: 0.5 };
    b.command = Some(Command {
        level: 1,
        places: vec![place(PlaceKind::Camp, RADIO), place(PlaceKind::Camp, CAMP), place(PlaceKind::Depot, DEPOT)],
        radio_post: Some(P_RADIO),
        start: START,
        exit: EXIT,
        ..Default::default()
    });
    let mut tank = Tank::spawn(&cfg.tank, &Flat, 200.0).expect("the tank on flat ground");
    tank.pos = AWAY;
    (inf, b, tank)
}

/// `secs` seconds of the fight, nobody walking.
fn run(cfg: &GameConfig, inf: &mut Infantry, b: &mut Battle, tank: &Tank, secs: f32) {
    let r = rules(cfg);
    let mut t = 0.0;
    while t < secs {
        b.step(&r, inf, tank, None, DT);
        t += DT;
    }
}

fn cmd(b: &Battle) -> &Command {
    b.command.as_ref().expect("a commander")
}

fn said(b: &Battle, part: &str) -> bool {
    b.radio.iter().any(|l| l.text.to_lowercase().contains(part))
}

#[test]
fn the_take_runs_only_with_one_of_ours_inside_and_no_defender_left() {
    let cfg = shipped_config();
    let k = &cfg.ai.command;
    assert_eq!(take_step(k, 1.0, 1, 0, 0.5), 1.5, "ours inside, nobody to defend: it runs");
    assert_eq!(take_step(k, 1.0, 1, 1, 0.5), 0.0, "a defender left: it starts again");
    assert_eq!(take_step(k, 1.0, 0, 0, 0.5), 0.0, "nobody of ours inside: it starts again");
}

#[test]
fn a_depot_with_no_defender_and_one_of_ours_inside_is_taken_after_the_take_time() {
    let cfg = shipped_config();
    let k = &cfg.ai.command;
    let (mut inf, mut b, tank) = field(&cfg, DEPOT + Vec2::new(k.struct_take_m - 1.0, 0.0), AWAY);

    run(&cfg, &mut inf, &mut b, &tank, k.struct_take_s - 0.5);
    assert!(cmd(&b).standing(P_DEPOT), "not before the take's time");
    run(&cfg, &mut inf, &mut b, &tank, 1.0);

    assert!(!cmd(&b).standing(P_DEPOT) && cmd(&b).taken(P_DEPOT), "the depot is ours");
    assert_eq!(b.struct_events, vec![StructEvent { place: P_DEPOT, at: DEPOT, radio: false, taken: true }]);
    assert!(said(&b, "deposito"), "said on the radio: {:?}", b.radio.last());
}

#[test]
fn a_defender_within_the_guards_ring_keeps_the_depot() {
    let cfg = shipped_config();
    let k = &cfg.ai.command;
    let (mut inf, mut b, tank) = field(&cfg, DEPOT + Vec2::new(1.0, 0.0), DEPOT + Vec2::new(0.0, k.struct_guard_m - 2.0));

    run(&cfg, &mut inf, &mut b, &tank, k.struct_take_s * 2.0);

    assert!(cmd(&b).standing(P_DEPOT), "a defender is left by it");
    assert!(b.struct_events.is_empty());
}

#[test]
fn nobody_of_ours_inside_leaves_the_depot_standing() {
    let cfg = shipped_config();
    let k = &cfg.ai.command;
    let (mut inf, mut b, tank) = field(&cfg, DEPOT + Vec2::new(k.struct_take_m + 2.0, 0.0), AWAY);

    run(&cfg, &mut inf, &mut b, &tank, k.struct_take_s * 2.0);

    assert!(cmd(&b).standing(P_DEPOT));
}

#[test]
fn a_depot_taken_is_no_place_to_fall_back_on() {
    let cfg = shipped_config();
    let k = &cfg.ai.command;
    let (mut inf, mut b, tank) = field(&cfg, DEPOT, AWAY);
    let by = DEPOT + Vec2::new(0.0, 30.0);
    assert_eq!(cmd(&b).rally_place(k, by, &[], None), Some(P_DEPOT), "the nearest structure standing, before");

    run(&cfg, &mut inf, &mut b, &tank, k.struct_take_s + 0.5);

    assert_ne!(cmd(&b).rally_place(k, by, &[], None), Some(P_DEPOT), "not once it is ours");
}

#[test]
fn the_radio_post_taken_intact_marks_the_structures_and_the_general_keeps_talking() {
    let cfg = shipped_config();
    let k = &cfg.ai.command;
    let (mut inf, mut b, tank) = field(&cfg, RADIO + Vec2::new(2.0, 0.0), AWAY);

    run(&cfg, &mut inf, &mut b, &tank, k.struct_take_s + 0.5);

    let c = cmd(&b);
    assert!(c.radio_taken() && !c.cut, "taken, and the general is not cut off");
    let marked = |at: Vec2| b.intercepts.iter().any(|i| i.at == at && i.err_m == 0.0);
    assert!(marked(CAMP) && marked(DEPOT), "the structures standing are marked: {:?}", b.intercepts);
    assert!(b.struct_events.contains(&StructEvent { place: P_RADIO, at: RADIO, radio: true, taken: true }));
    // its set blown up afterwards changes nothing: the general has gone over to another
    assert!(!b.radio_down(), "no cut once it is ours");
    assert!(!cmd(&b).cut);
}

#[test]
fn the_radio_post_destroyed_silences_the_general_and_cannot_be_taken() {
    let cfg = shipped_config();
    let k = &cfg.ai.command;
    let (mut inf, mut b, tank) = field(&cfg, RADIO + Vec2::new(2.0, 0.0), AWAY);

    assert!(b.radio_down(), "the cut, once");
    assert!(!b.radio_down(), "said once only");
    run(&cfg, &mut inf, &mut b, &tank, k.struct_take_s * 2.0);

    let c = cmd(&b);
    assert!(c.cut && !c.radio_taken(), "cut off, and nothing left to take");
    assert_eq!(b.struct_events, vec![StructEvent { place: P_RADIO, at: RADIO, radio: true, taken: false }]);
    assert!(b.intercepts.is_empty(), "nothing is marked");
}

#[test]
fn a_depot_blown_up_is_down_and_the_later_waves_have_fewer_vehicles() {
    let cfg = shipped_config();
    let k = &cfg.ai.command;
    let (_, mut b, _) = field(&cfg, AWAY, AWAY);

    b.depot_down(P_DEPOT);

    assert!(!cmd(&b).standing(P_DEPOT) && !cmd(&b).taken(P_DEPOT));
    assert_eq!(b.fuel_lost, 1);
    assert_eq!(b.struct_events, vec![StructEvent { place: P_DEPOT, at: DEPOT, radio: false, taken: false }]);
    let fewer = k.depot_wave_veh as usize;
    assert_eq!(wave_vehicles_kept(k, 2, b.fuel_lost), 2usize.saturating_sub(fewer));
    assert_eq!(wave_vehicles_kept(k, 0, b.fuel_lost), 0);
    assert_eq!(wave_vehicles_kept(k, 2, 0), 2, "with every depot standing, all of them");
}

#[test]
fn a_depot_taken_and_then_blown_up_costs_the_horde_no_vehicle() {
    let cfg = shipped_config();
    let k = &cfg.ai.command;
    let (mut inf, mut b, tank) = field(&cfg, DEPOT, AWAY);
    run(&cfg, &mut inf, &mut b, &tank, k.struct_take_s + 0.5);
    assert!(cmd(&b).taken(P_DEPOT));

    b.depot_down(P_DEPOT);

    assert_eq!(b.fuel_lost, 0, "its stores were ours already");
    assert_eq!(b.struct_events.len(), 1, "nothing more to tell");
}

#[test]
fn a_depot_on_the_field_is_a_place_of_the_generals_and_falls_with_it() {
    let cfg = shipped_config();
    let (_, mut b, _) = field(&cfg, AWAY, AWAY);
    let new = Vec2::new(40.0, 40.0);

    // the one the general knows of and a new one stand: the new one becomes a place, once
    watch_depots(&cfg, &mut b, &[DEPOT, new]);
    watch_depots(&cfg, &mut b, &[DEPOT, new]);
    let c = cmd(&b);
    assert_eq!(c.places.iter().filter(|p| p.kind == PlaceKind::Depot).count(), 2, "one place a depot");
    let p_new = c.places.iter().position(|p| p.at == new).expect("the new depot's place");
    assert!(c.standing(p_new) && c.standing(P_DEPOT));

    // the new one is blown up
    watch_depots(&cfg, &mut b, &[DEPOT]);
    let c = cmd(&b);
    assert!(!c.standing(p_new) && c.standing(P_DEPOT), "only the one gone is down");
    assert_eq!(b.fuel_lost, 1);
}

#[test]
fn a_depot_yard_of_the_map_gives_the_spot_its_depot_stands_on() {
    // Arrange: the first stages of modules that have a depot yard
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let cfg = shipped_config();
    let mc: ModCfg = toml::from_str(&std::fs::read_to_string(root.join("config/modules.toml")).expect("modules.toml")).expect("parses");
    let with_yard: Vec<u32> = (1..=40).filter(|&s| modular::plan(&mc, u64::from(s)).depot.is_some()).take(2).collect();
    assert!(!with_yard.is_empty(), "no stage with a depot yard in forty seeds");

    for seed in with_yard {
        // Act
        let yard = modular::plan(&mc, u64::from(seed)).depot.expect("a depot yard");
        let (map, land) = modular::build(&cfg, &mc, seed, &mut |_| {}).expect("the stage generates");

        // Assert: one spot, in the yard, on dry open ground clear of every building
        assert_eq!(land.depots.len(), 1, "seed {seed}: {:?}", land.depots);
        let at = Vec2::from(land.depots[0]);
        assert!(at.distance(yard) <= mc.tile_m as f32 * 0.5, "seed {seed}: {at} is not in the yard at {yard}");
        let g = map.ground_at(at.x, at.y).expect("ground under it");
        assert_eq!(g.water_m, 0.0, "seed {seed}: under water");
        let inside = |b: &rustline::world::plot::Building| (b.x0 as f32..(b.x0 + b.w) as f32).contains(&at.x) && (b.z0 as f32..(b.z0 + b.d) as f32).contains(&at.y);
        assert!(!land.buildings.iter().any(inside), "seed {seed}: inside a building");
    }
}
