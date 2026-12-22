//! Step G2b of design/ia-generale.md (§2.9), its first part: the Horde's engineers lay mines and bar the road. At
//! quiet only mines; from the alarm on the barrier first. Their spot is on the main road, ahead of where the player
//! was last reported, never near one of ours known nor near another of their works. The rules called alone, on the
//! shipped values.

use std::path::Path;

use bevy::math::Vec2;
use rustline::{
    config::GameConfig,
    horde::sapper::{Work, barrier_props, next_work, road_spot},
    systems::{
        command::Alert,
        minefield::{Mine, trips},
    },
    world::plot::PropKind,
};

fn cfg() -> GameConfig {
    GameConfig::load(Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/config/game.toml"))).expect("config loads")
}

/// A straight main road up the y axis, a point a metre, from y = 0 to y = 199.
fn road() -> Vec<Vec2> {
    (0..200).map(|k| Vec2::new(50.0, k as f32)).collect()
}

#[test]
fn the_shipped_numbers_are_the_designs() {
    // Arrange
    let c = cfg().ai.command;

    // Act / Assert
    assert_eq!((c.eng_mine_s, c.eng_barrier_s), (12.0, 20.0), "a mine in 12 s, a barrier in 20 s");
    assert_eq!((c.eng_mines_carried, c.eng_mines_max), (2, 4), "2 mines carried, 4 a stage");
    assert_eq!(c.eng_mine_clear_m, 40.0, "never within 40 m of one of ours known");
}

#[test]
fn at_quiet_the_engineers_lay_mines_and_from_the_alarm_on_they_bar_the_road_first() {
    // Arrange / Act / Assert
    assert_eq!(next_work(Alert::Quiet, 2, 0, 4, false), Some(Work::Mine), "quiet: a mine, no barrier");
    assert_eq!(next_work(Alert::Quiet, 0, 0, 4, false), None, "no mine left on them: nothing to do at quiet");
    assert_eq!(next_work(Alert::Quiet, 2, 4, 4, false), None, "the stage has its mines");
    for alert in [Alert::Alarm, Alert::Battle, Alert::Crisis] {
        assert_eq!(next_work(alert, 2, 0, 4, false), Some(Work::Barrier), "{alert:?}: the barrier first");
        assert_eq!(next_work(alert, 2, 0, 4, true), Some(Work::Mine), "{alert:?}: then the mines");
        assert_eq!(next_work(alert, 0, 0, 4, true), None, "{alert:?}: nothing left");
    }
}

#[test]
fn the_work_goes_up_the_main_road_ahead_of_the_report_toward_the_exit() {
    // Arrange
    let road = road();
    let report = Vec2::new(52.0, 40.0);
    let exit = Vec2::new(50.0, 199.0);

    // Act
    let at = road_spot(&road, report, exit, 60.0, &[], 40.0, &[], 8.0).expect("a spot on the road");
    let back = road_spot(&road, Vec2::new(50.0, 150.0), Vec2::new(50.0, 0.0), 60.0, &[], 40.0, &[], 8.0).expect("a spot");

    // Assert
    assert_eq!(at, Vec2::new(50.0, 100.0), "60 m up the road from the report, toward the exit");
    assert_eq!(back, Vec2::new(50.0, 90.0), "the other way when the exit lies at the road's other end");
}

#[test]
fn never_near_one_of_ours_known_nor_another_of_their_works_and_none_past_the_road() {
    // Arrange
    let road = road();
    let ours = [Vec2::new(55.0, 100.0)];
    let taken = [Vec2::new(50.0, 141.0)];

    // Act
    let at = road_spot(&road, Vec2::new(50.0, 40.0), Vec2::new(50.0, 199.0), 60.0, &ours, 40.0, &taken, 8.0).expect("a spot");
    let none = road_spot(&road, Vec2::new(50.0, 150.0), Vec2::new(50.0, 199.0), 60.0, &[], 40.0, &[], 8.0);

    // Assert
    assert!(at.distance(ours[0]) >= 40.0 && at.distance(taken[0]) >= 8.0, "clear of ours and of their other work: {at}");
    assert_eq!(at, Vec2::new(50.0, 149.0), "the first point past both");
    assert_eq!(none, None, "60 m on runs past the road's end");
}

#[test]
fn a_barrier_is_two_hedgehogs_across_the_road() {
    // Arrange
    let at = Vec2::new(50.0, 100.0);

    // Act
    let [a, b] = barrier_props(at, Vec2::new(0.0, 1.0), 3.0);

    // Assert
    assert_eq!((a.kind, b.kind), (PropKind::Hedgehog, PropKind::Hedgehog));
    let (pa, pb) = (Vec2::new(a.at[0] as f32, a.at[2] as f32), Vec2::new(b.at[0] as f32, b.at[2] as f32));
    assert!((pa - pb).y.abs() < 1e-4 && (pa - pb).x.abs() > 3.0, "side by side across a road running along y: {pa} {pb}");
    assert!(((pa + pb) * 0.5).distance(at) < 1e-4, "centred on the spot");
    assert_eq!((a.at[1], b.at[1]), (3.0, 3.0), "on the ground");
}

#[test]
fn the_hordes_mine_is_anti_tank_unseen_and_only_our_hull_sets_it_off() {
    // Arrange
    let m = Mine::laid(Vec2::new(10.0, 20.0));
    let c = cfg().minefield;

    // Act / Assert
    assert!(m.anti_tank && !m.seen && !m.ours && !m.dead);
    assert!(trips(&c, m.anti_tank, true, 1.0), "our hull on it goes off");
    assert!(!trips(&c, m.anti_tank, false, 0.1), "a man on it does not");
    assert_eq!((c.tank_spot_m, c.tank_slow_m_s), (6.0, 1.5), "the tank at a walk sees it at 6 m");
}
