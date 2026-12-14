//! Step P7 of design/percezione-informazione.md (§6.2, §12): the Horde's board gets only the reports that arrive. A
//! band with a radio man transmits for `report_s`, off by `report_err_m`; a pinned radio man does not transmit; a dead
//! one loses the report. A band without one sends its last man running to the nearest radio, off by `runner_err_m`;
//! a dead runner reports nothing. At its first contact a band shouts, and the bands within `hear_voice_m` grow
//! suspicious, no farther. A report is stale after `report_keep_s`. On a flat grid with the men set by hand.

use std::path::PathBuf;

use bevy::prelude::*;
use rustline::{
    config::GameConfig,
    systems::{
        ai::{BandState, Post, Why},
        combat::{Battle, Rules},
        infantry::{Infantry, Side, Soldier, Squad},
        pathing::NavGrid,
        tank::{Ground, Tank},
    },
};

const DT: f32 = 1.0 / 60.0;
/// The watching band's three men, side by side, facing +z.
const BAND: [Vec2; 3] = [Vec2::new(100.0, 100.0), Vec2::new(101.0, 100.0), Vec2::new(99.0, 100.0)];
/// Our man, within touch of the band: seen at once whatever the cone (§2.1).
const OURS: Vec2 = Vec2::new(100.0, 97.0);
/// Far from everything.
const AWAY: Vec2 = Vec2::new(195.0, 5.0);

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

fn man(cfg: &GameConfig, p: Vec2) -> Soldier {
    let mut m = Soldier::new(0, p, 1.0, 0.0, cfg.infantry.hp);
    m.cool = 1e9;
    m
}

/// Our man at `ours`, then one raider band per entry of `bands` (its men, whether it has a radio), the tank far off;
/// nobody fires.
fn setup(cfg: &GameConfig, ours: Vec2, bands: &[(&[Vec2], bool)]) -> (Infantry, Battle, Tank) {
    let mut squads = vec![Squad::new(Side::Player, vec![man(cfg, ours)])];
    squads.extend(bands.iter().map(|(men, _)| Squad::new(Side::Raider, men.iter().map(|&p| man(cfg, p)).collect())));
    let inf = Infantry { squads, nav: NavGrid::flat(200, 1.0), selected: None, links: Default::default() };
    let mut b = Battle::new(&cfg.combat, 7);
    for (k, (men, radio)) in bands.iter().enumerate() {
        b.add_band(&cfg.ai, k + 1, men.len(), 2, vec![men[0]]);
        b.bands[k].radio = radio.then_some(1);
    }
    let mut tank = Tank::spawn(&cfg.tank, &Flat, 200.0).expect("the tank on flat ground");
    tank.pos = AWAY;
    (inf, b, tank)
}

/// One step of the fight with the men walking.
fn step(cfg: &GameConfig, inf: &mut Infantry, b: &mut Battle, tank: &Tank) {
    let r = rules(cfg);
    inf.walk_all(&cfg.infantry, &cfg.role, &cfg.pathing, |_| 1.0, DT);
    b.step(&r, inf, tank, None, DT);
}

/// Steps until `done` or `secs` more seconds; the fight's clock at the end.
fn until(cfg: &GameConfig, inf: &mut Infantry, b: &mut Battle, tank: &Tank, secs: f32, mut done: impl FnMut(&Infantry, &Battle) -> bool) -> f32 {
    let end = b.t + secs;
    while b.t < end && !done(inf, b) {
        step(cfg, inf, b, tank);
    }
    b.t
}

#[test]
fn a_radio_band_reports_after_8_s_with_an_error_of_at_most_10_m() {
    // Arrange
    let cfg = shipped_config();
    let p = &cfg.ai.perception;
    let (mut inf, mut b, tank) = setup(&cfg, OURS, &[(&BAND, true)]);
    // Act: it sees our man
    let seen = until(&cfg, &mut inf, &mut b, &tank, 2.0, |_, b| b.bands[0].state == BandState::Engaged);
    assert_eq!(b.bands[0].state, BandState::Engaged, "our man within touch: seen at once");
    // Assert: nothing on the board while the radio man speaks, the report on it after `report_s`
    let got = until(&cfg, &mut inf, &mut b, &tank, p.report_s + 1.0, |_, b| !b.board.is_empty());
    assert!(!b.board.is_empty(), "the report arrived");
    assert!((got - seen - p.report_s).abs() < 0.25, "after {:.2} s, not {}", got - seen, p.report_s);
    let c = b.board[0];
    assert!(c.at.distance(OURS) <= p.report_err_m + 0.5, "off by at most {} m: {c:?}", p.report_err_m);
    assert!(c.err_m >= p.report_err_m, "the board knows how far off: {c:?}");
}

#[test]
fn a_patrol_killed_within_8_s_leaves_the_board_empty() {
    // Arrange
    let cfg = shipped_config();
    let (mut inf, mut b, tank) = setup(&cfg, OURS, &[(&BAND, true)]);
    let seen = until(&cfg, &mut inf, &mut b, &tank, 2.0, |_, b| b.bands[0].state == BandState::Engaged);
    // Act: dead at the sixth second
    let left = seen + 6.0 - b.t;
    until(&cfg, &mut inf, &mut b, &tank, left, |_, _| false);
    for m in &mut inf.squads[1].soldiers {
        m.hp = 0.0;
    }
    until(&cfg, &mut inf, &mut b, &tank, 20.0, |_, _| false);
    // Assert
    assert!(b.board.is_empty() && b.reports.is_empty(), "nobody told: board {:?}, reports {:?}", b.board, b.reports);
}

#[test]
fn a_pinned_radio_man_does_not_transmit() {
    // Arrange
    let cfg = shipped_config();
    let p = &cfg.ai.perception;
    let (mut inf, mut b, tank) = setup(&cfg, OURS, &[(&BAND, true)]);
    until(&cfg, &mut inf, &mut b, &tank, 2.0, |_, b| b.bands[0].state == BandState::Engaged);
    // Act: the radio man pinned for 20 s
    let end = b.t + 20.0;
    while b.t < end {
        inf.squads[1].soldiers[1].sup = 100.0;
        step(&cfg, &mut inf, &mut b, &tank);
    }
    // Assert: nothing sent; once he is free, the report goes in `report_s` at the most
    assert!(b.board.is_empty(), "pinned, he does not transmit: {:?}", b.board);
    assert_eq!(b.reports.len(), 1, "the report waits for him");
    let free = b.t;
    for m in &mut inf.squads[1].soldiers {
        m.sup = 0.0;
    }
    let got = until(&cfg, &mut inf, &mut b, &tank, p.report_s + 1.0, |_, b| !b.board.is_empty());
    assert!(!b.board.is_empty() && got - free <= p.report_s + 0.25, "sent {:.2} s after he was free", got - free);
}

#[test]
fn a_band_without_a_radio_sends_a_runner_and_a_dead_runner_reports_nothing() {
    // Arrange: a band of three with no radio by our man, one with a radio 60 m off (beyond its voice)
    let cfg = shipped_config();
    let p = &cfg.ai.perception;
    let far: [Vec2; 3] = [Vec2::new(100.0, 160.0), Vec2::new(101.0, 160.0), Vec2::new(99.0, 160.0)];
    for kill in [true, false] {
        let (mut inf, mut b, tank) = setup(&cfg, OURS, &[(&BAND, false), (&far, true)]);
        until(&cfg, &mut inf, &mut b, &tank, 2.0, |_, b| b.bands[0].runner.is_some());
        // Assert: its last man runs, the leader stays; nothing on the board
        let e = b.bands[0].runner.clone().expect("a runner");
        assert_eq!(e.man, 2, "the band's last man, never its leader: {e:?}");
        assert_eq!(e.to, 1, "to the band with the radio");
        until(&cfg, &mut inf, &mut b, &tank, 2.0, |_, _| false);
        // toward where the radio man stood at the runner's last turn to think (he walks to his slot meanwhile)
        let (runner, radio) = (&inf.squads[1].soldiers[2], inf.squads[2].soldiers[1].pos);
        assert!(runner.dest.is_some_and(|d| d.distance(radio) < 6.0), "he runs to the radio man at {radio}: {:?}", runner.dest);
        assert!(b.board.is_empty(), "not yet");
        if kill {
            // Act: the runner shot on his way
            inf.squads[1].soldiers[2].hp = 0.0;
            until(&cfg, &mut inf, &mut b, &tank, 60.0, |_, b| !b.board.is_empty());
            // Assert
            assert!(b.board.is_empty(), "a dead runner reports nothing: {:?}", b.board);
            assert!(b.bands[0].runner.is_none(), "his errand ends with him");
        } else {
            // Act: he gets there, the radio sends
            until(&cfg, &mut inf, &mut b, &tank, 60.0, |_, b| !b.board.is_empty());
            // Assert
            let c = *b.board.first().expect("the runner's report arrived");
            assert!(c.at.distance(OURS) <= p.runner_err_m + 0.5, "off by at most {} m: {c:?}", p.runner_err_m);
            assert!(b.bands[0].runner.is_none(), "his errand done");
        }
    }
}

#[test]
fn a_shout_makes_the_bands_within_25_m_suspicious_and_no_farther() {
    // Arrange: a band 20 m behind the one that sees, another 30 m behind it, our man before the first
    let cfg = shipped_config();
    assert_eq!(cfg.ai.perception.hear_voice_m, 25.0, "design §6.2");
    let near: [Vec2; 2] = [Vec2::new(100.0, 120.0), Vec2::new(101.0, 120.0)];
    let far: [Vec2; 2] = [Vec2::new(100.0, 130.0), Vec2::new(101.0, 130.0)];
    let (mut inf, mut b, tank) = setup(&cfg, OURS, &[(&BAND, false), (&near, false), (&far, false)]);
    // Act: the first sees; a moment for the shout
    until(&cfg, &mut inf, &mut b, &tank, 2.0, |_, b| b.bands[0].state == BandState::Engaged);
    until(&cfg, &mut inf, &mut b, &tank, 0.2, |_, _| false);
    // Assert
    assert_eq!(b.bands[1].state, BandState::Suspicious, "20 m off: it heard the shout");
    assert_eq!(b.bands[1].contact.map(|c| c.why), Some(Why::Shout));
    assert!(b.bands[1].contact.is_some_and(|c| !c.seen), "a shout is not a sighting");
    assert_eq!(b.bands[2].state, BandState::Calm, "30 m off: it heard nothing");
}

#[test]
fn a_report_is_stale_after_30_s() {
    // Arrange
    let cfg = shipped_config();
    let p = &cfg.ai.perception;
    let (mut inf, mut b, tank) = setup(&cfg, OURS, &[(&BAND, true)]);
    until(&cfg, &mut inf, &mut b, &tank, 2.0, |_, b| b.bands[0].state == BandState::Engaged);
    // our man gone at once: one report, no more
    inf.squads[0].soldiers[0].pos = AWAY;
    let got = until(&cfg, &mut inf, &mut b, &tank, p.report_s + 1.0, |_, b| !b.board.is_empty());
    assert!(!b.board.is_empty());
    // Act and assert: on the board for `report_keep_s`, gone after it
    let left = p.report_keep_s - 1.0 - (b.t - got);
    until(&cfg, &mut inf, &mut b, &tank, left, |_, _| false);
    assert_eq!(b.board.len(), 1, "good for {} s", p.report_keep_s);
    until(&cfg, &mut inf, &mut b, &tank, 2.0, |_, _| false);
    assert!(b.board.is_empty(), "stale after {} s: {:?}", p.report_keep_s, b.board);
}

#[test]
fn the_share_of_bands_with_a_radio_follows_the_commanders_level_and_a_camp_always_has_one() {
    // Arrange
    let cfg = shipped_config();
    let share = cfg.ai.command.radio_share;
    for level in [1u8, 5] {
        let mut b = Battle::new(&cfg.combat, 7);
        b.cmd_level = level;
        // Act
        for k in 0..200 {
            b.add_band(&cfg.ai, k, 4, 2, vec![Vec2::ZERO]);
        }
        // Assert
        let got = b.bands.iter().filter(|x| x.radio.is_some()).count() as f32 / 200.0;
        let want = share[level as usize - 1];
        assert!((got - want).abs() < 0.1, "level {level}: {got:.2} of the bands with a radio, the design {want}");
        assert!(b.bands.iter().filter_map(|x| x.radio).all(|r| r != 0), "never the leader when he has men");
    }
    // a camp's band: always
    let (mut inf, mut b, tank) = setup(&cfg, AWAY, &[(&BAND, false)]);
    b.bands[0].post = Post::Camp;
    step(&cfg, &mut inf, &mut b, &tank);
    assert!(b.bands[0].radio.is_some(), "a camp has its radio");
}
