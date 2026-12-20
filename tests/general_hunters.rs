//! Step G4b of design/ia-generale.md (§4.3): nothing is had from the waves of the Horde's clock. A wave's men carry
//! the hunters' mark from the moment they come in; killed, they are no kill for a reward or a job and give no
//! experience; a vehicle that rides with a wave is counted the same way; the first wave is told of on the radio,
//! once. The stage's own bands pay as before. The shipped values; bands on a flat grid.

use std::path::PathBuf;

use bevy::prelude::*;
use rustline::{
    config::GameConfig,
    systems::{
        combat::{Battle, Rules},
        infantry::{Infantry, Side, Soldier, Squad},
        pathing::NavGrid,
        tank::{Ground, Tank},
    },
};

const DT: f32 = 1.0 / 60.0;
const BAND: usize = 4;
/// Where our man stands, the band he fires on 15 m north of him, a second band far from both.
const OURS: Vec2 = Vec2::new(100.0, 100.0);
const NEAR: Vec2 = Vec2::new(100.0, 115.0);
const FAR: Vec2 = Vec2::new(20.0, 20.0);
const AWAY: Vec2 = Vec2::new(195.0, 195.0);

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

/// One man of ours at [`OURS`] with a round ready (squad 0), two bands of four that hold their fire, at [`NEAR`]
/// (squad 1, band 0) and at [`FAR`] (squad 2, band 1); the tank parked at [`AWAY`]. No general on the stage.
fn field(cfg: &GameConfig) -> (Infantry, Battle, Tank) {
    let hp = cfg.infantry.hp;
    let man = |p: Vec2, cool: f32| {
        let mut m = Soldier::new(0, p, 1.0, 0.0, hp);
        m.cool = cool;
        m
    };
    let band = |at: Vec2| Squad::new(Side::Raider, (0..BAND).map(|i| man(at + Vec2::new(i as f32 * 1.5, 0.0), 1e9)).collect());
    let inf = Infantry { squads: vec![Squad::new(Side::Player, vec![man(OURS, 0.0)]), band(NEAR), band(FAR)], nav: NavGrid::flat(200, 1.0), selected: None, links: Default::default() };
    let mut b = Battle::new(&cfg.combat, 7);
    b.add_band(&cfg.ai, 1, BAND, 2, vec![NEAR]);
    b.add_band(&cfg.ai, 2, BAND, 2, vec![FAR]);
    let mut tank = Tank::spawn(&cfg.tank, &Flat, 200.0).expect("the tank on flat ground");
    tank.pos = AWAY;
    (inf, b, tank)
}

/// Our man fires on the band at [`NEAR`] until one of its men has fallen, 60 s at most; the men of it who fell.
fn fire_until_one_falls(cfg: &GameConfig, inf: &mut Infantry, b: &mut Battle, tank: &Tank) -> usize {
    let r = rules(cfg);
    let fallen = |inf: &Infantry| inf.squads[1].soldiers.iter().filter(|m| !m.alive()).count();
    let mut t = 0.0;
    while t < 60.0 && fallen(inf) == 0 {
        // he stays alive and keeps his nerve: only his fire is tried here
        let me = &mut inf.squads[0].soldiers[0];
        (me.hp, me.sup) = (me.max_hp, 0.0);
        inf.walk_all(&cfg.infantry, &cfg.role, &cfg.pathing, |_| 1.0, DT);
        b.step(&r, inf, tank, None, DT);
        t += DT;
    }
    fallen(inf)
}

#[test]
fn a_wave_that_comes_in_marks_its_men_hunters_and_the_radio_tells_of_the_first_wave_once() {
    // Arrange
    let cfg = shipped_config();
    let (mut inf, mut b, _) = field(&cfg);

    // Act: two bands come in with waves, one after the other
    b.wave_enters(&rules(&cfg), &mut inf, 0, NEAR);
    b.wave_enters(&rules(&cfg), &mut inf, 1, FAR);

    // Assert
    assert!(inf.squads[1].soldiers.iter().chain(&inf.squads[2].soldiers).all(|m| m.hunter), "every man of a wave");
    assert!(inf.squads[0].soldiers.iter().all(|m| !m.hunter), "never ours");
    assert_eq!(b.radio.iter().filter(|l| l.text.contains("Cacciatori dell'Orda: da loro non si ricava niente")).count(), 1, "{:?}", b.radio);
}

#[test]
fn a_man_of_the_stage_killed_is_a_kill_that_counts_and_gives_experience() {
    // Arrange
    let cfg = shipped_config();
    let (mut inf, mut b, tank) = field(&cfg);

    // Act
    let fallen = fire_until_one_falls(&cfg, &mut inf, &mut b, &tank);

    // Assert
    assert_eq!(fallen, 1, "our man brings one down");
    assert_eq!((b.kills, b.kills_counted(&inf)), (1, 1));
    assert!(b.xp.iter().any(|h| h.kill && h.by == (0, 0)), "his kill is his experience: {:?}", b.xp);
}

#[test]
fn a_man_of_a_wave_killed_is_no_kill_for_a_reward_and_gives_no_experience() {
    // Arrange: the same fight, the band a wave's
    let cfg = shipped_config();
    let (mut inf, mut b, tank) = field(&cfg);
    b.wave_enters(&rules(&cfg), &mut inf, 0, NEAR);

    // Act
    let fallen = fire_until_one_falls(&cfg, &mut inf, &mut b, &tank);

    // Assert: he fell and is in the run's tally, but pays nothing and teaches nothing
    assert_eq!(fallen, 1, "our man brings one down");
    assert_eq!((b.kills, b.kills_counted(&inf)), (1, 0));
    assert!(b.xp.is_empty(), "nothing is learnt from the hunters: {:?}", b.xp);
}

#[test]
fn a_hunter_who_left_the_map_takes_nothing_from_the_kills_that_count() {
    // Arrange: a kill of the stage counted, and a wave
    let cfg = shipped_config();
    let (mut inf, mut b, tank) = field(&cfg);
    b.wave_enters(&rules(&cfg), &mut inf, 1, FAR);
    assert_eq!(fire_until_one_falls(&cfg, &mut inf, &mut b, &tank), 1);

    // Act: a hunter gone from the map (no body: he left, he did not fall)
    let m = &mut inf.squads[2].soldiers[0];
    (m.hp, m.dead_s) = (0.0, f32::MAX);

    // Assert
    assert_eq!((b.kills, b.kills_counted(&inf)), (1, 1));
}

#[test]
fn a_vehicle_that_rides_with_a_wave_is_a_hunters_and_its_kill_does_not_count() {
    // Arrange: band 1 a wave's
    let cfg = shipped_config();
    let (mut inf, mut b, _) = field(&cfg);
    b.wave_enters(&rules(&cfg), &mut inf, 1, FAR);

    // Act / Assert: whose vehicle it is
    assert!(b.hunter_vehicle(Some(1)), "it came in with the wave");
    assert!(!b.hunter_vehicle(Some(0)) && !b.hunter_vehicle(None) && !b.hunter_vehicle(Some(9)), "the stage's, or nobody's");

    // Act: one of each destroyed, as the Horde's vehicles count them
    b.kills += 2;
    b.veh_free += 1;

    // Assert
    assert_eq!(b.kills_counted(&inf), 1);
}
