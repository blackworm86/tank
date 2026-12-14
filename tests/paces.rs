//! Step P2 of design/percezione-informazione.md (§4, §12): a squad of ours has a pace (run, walk, slow, crawl) apart from
//! its fire rule (free, return fire, hold); each pace moves at its share of the run and is heard at its own distance; a
//! plain right click keeps the squad's pace and the menu sets it. On a flat grid with the men set by hand; the shipped
//! values.

use std::path::PathBuf;

use bevy::prelude::*;
use rustline::{
    config::GameConfig,
    presentation::ordermenu::set_pace,
    systems::{
        ai::{BandState, NoiseKind},
        combat::{Battle, Rules},
        infantry::{Infantry, OrderKind, Pace, Posture, Side, Soldier, Squad},
        orders::{self, Command},
        pathing::NavGrid,
        tank::{Ground, Tank},
    },
};

const DT: f32 = 1.0 / 60.0;
/// The raider band's three men, side by side, facing +z.
const BAND: [Vec2; 3] = [Vec2::new(100.0, 100.0), Vec2::new(101.0, 100.0), Vec2::new(99.0, 100.0)];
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

/// One man of ours at `ours` (weapon ready or cold), the band at [`BAND`] holding its fire, the tank parked at [`AWAY`].
fn setup(cfg: &GameConfig, ours: Vec2, ready: bool) -> (Infantry, Battle, Tank) {
    let man = |p: Vec2, cool: f32| {
        let mut m = Soldier::new(0, p, 1.0, 0.0, 1e6);
        m.cool = cool;
        m
    };
    let inf = Infantry {
        squads: vec![
            Squad::new(Side::Player, vec![man(ours, if ready { 0.0 } else { 1e9 })]),
            Squad::new(Side::Raider, BAND.iter().map(|&p| man(p, 1e9)).collect()),
        ],
        nav: NavGrid::flat(200, 1.0),
        selected: None,
        links: Default::default(),
    };
    let mut b = Battle::new(&cfg.combat, 7);
    b.add_band(&cfg.ai, 1, BAND.len(), 2, vec![BAND[0]]);
    let mut tank = Tank::spawn(&cfg.tank, &Flat, 200.0).expect("the tank on flat ground");
    tank.pos = AWAY;
    (inf, b, tank)
}

#[test]
fn the_four_paces_move_at_their_share_of_the_run() {
    // Arrange: four men, each in his own squad at his own pace, sent along x from a column of starts.
    let cfg = shipped_config();
    let paces = [Pace::Run, Pace::Walk, Pace::Slow, Pace::Crawl];
    let mut inf = Infantry {
        squads: paces.iter().enumerate().map(|(i, _)| Squad::new(Side::Player, vec![Soldier::new(0, Vec2::new(2.5, 2.5 + 5.0 * i as f32), 1.0, 0.0, 30.0)])).collect(),
        nav: NavGrid::flat(60, 1.0),
        selected: None,
        links: Default::default(),
    };
    for (i, &p) in paces.iter().enumerate() {
        inf.squads[i].pace = p;
        let Infantry { squads, nav, .. } = &mut inf;
        squads[i].soldiers[0].go_to(nav, &cfg.pathing, Vec2::new(40.5, 2.5 + 5.0 * i as f32));
    }
    // Act: one second.
    for _ in 0..60 {
        inf.walk_all(&cfg.infantry, &cfg.role, &cfg.pathing, |_| 1.0, DT);
    }
    // Assert: each went its pace_k of the run (the walking speed × run_k), the run first.
    for (i, &k) in cfg.infantry.pace_k.iter().enumerate() {
        let went = inf.squads[i].soldiers[0].pos.x - 2.5;
        let want = cfg.infantry.speed * cfg.infantry.run_k * k;
        assert!((went - want).abs() < 0.2, "{:?}: {went} m, wanted {want}", paces[i]);
    }
    assert!(cfg.infantry.pace_k.windows(2).all(|w| w[0] > w[1]), "each pace slower than the one before");
}

/// The state of the band after a second with one man of ours of `pace`, on the move, `d` metres behind it: out of its
/// cone, so only what it hears can stir it.
fn state_when_heard(pace: Pace, d: f32) -> BandState {
    let cfg = shipped_config();
    let (mut inf, mut b, tank) = setup(&cfg, BAND[0] - Vec2::new(0.0, d), false);
    inf.squads[0].pace = pace;
    {
        let Infantry { squads, nav, .. } = &mut inf;
        squads[0].soldiers[0].go_to(nav, &cfg.pathing, Vec2::new(150.0, 100.0 - d));
    }
    assert!(inf.squads[0].soldiers[0].moving(), "he is on the move");
    let r = rules(&cfg);
    for _ in 0..(1.0 / DT) as usize {
        b.step(&r, &mut inf, &tank, None, DT);
    }
    b.bands[0].state
}

#[test]
fn a_running_squad_is_heard_at_25_m_and_a_crawling_one_at_2() {
    // Arrange: the shipped ranges, one by pace.
    let cfg = shipped_config();
    assert_eq!(cfg.ai.perception.hear_steps_m, [25.0, 12.0, 6.0, 2.0]);
    // Act, assert: at the edge of its range a band stirs, a metre past it does not; never nearer than just outside
    // touch_m, where a man is seen whatever the cone (design/percezione-informazione.md §2.1: the Crawl's 3 m would be).
    for (pace, reach) in [(Pace::Run, 25.0), (Pace::Walk, 12.0), (Pace::Slow, 6.0), (Pace::Crawl, 2.0)] {
        assert_ne!(state_when_heard(pace, reach - 0.5), BandState::Calm, "{pace:?} heard within {reach} m");
        let past = (reach + 1.0).max(cfg.ai.perception.touch_m + 0.5);
        assert_eq!(state_when_heard(pace, past), BandState::Calm, "{pace:?} not heard at {past} m");
    }
}

#[test]
fn a_rifle_shot_of_ours_is_a_noise_heard_at_40_m() {
    // Arrange: our man 15 m from the band, his rifle ready.
    let cfg = shipped_config();
    assert_eq!(cfg.ai.hearing(NoiseKind::Rifle), (40.0, 8.0));
    let (mut inf, mut b, tank) = setup(&cfg, BAND[0] + Vec2::new(0.0, 15.0), true);
    let r = rules(&cfg);
    // Act
    let mut shot = false;
    for _ in 0..(3.0 / DT) as usize {
        b.step(&r, &mut inf, &tank, None, DT);
        shot |= b.tracers.iter().any(|t| t.side == Side::Player);
    }
    // Assert: he fired, and the shot was a noise at his place.
    assert!(shot, "he fires");
    assert!(b.heard.iter().any(|(n, _)| n.kind == NoiseKind::Rifle), "the shot is a rifle noise: {:?}", b.heard);
}

#[test]
fn the_pace_and_the_fire_rule_change_apart() {
    // Arrange: a new squad walks and fires freely.
    let mut q = Squad::new(Side::Player, vec![]);
    assert_eq!((q.pace, q.posture), (Pace::Walk, Posture::Free));
    // Act, assert: N turns the pace round and leaves the rule; X turns the rule round and leaves the pace.
    let mut seen = Vec::new();
    for _ in 0..4 {
        q.pace = q.pace.next();
        seen.push(q.pace);
        assert_eq!(q.posture, Posture::Free);
    }
    assert_eq!(seen, [Pace::Slow, Pace::Crawl, Pace::Run, Pace::Walk], "round again");
    let mut rules_seen = Vec::new();
    for _ in 0..3 {
        q.posture = q.posture.next();
        rules_seen.push(q.posture);
        assert_eq!(q.pace, Pace::Walk);
    }
    assert_eq!(rules_seen, [Posture::Return, Posture::Hold, Posture::Free]);

    // Arrange, act: a squad running but told to hold never fires; one crawling and free does, 15 m from the band.
    let cfg = shipped_config();
    for (pace, posture, fires) in [(Pace::Run, Posture::Hold, false), (Pace::Crawl, Posture::Free, true), (Pace::Walk, Posture::Free, true)] {
        let (mut inf, mut b, tank) = setup(&cfg, BAND[0] + Vec2::new(0.0, 15.0), true);
        (inf.squads[0].pace, inf.squads[0].posture) = (pace, posture);
        let r = rules(&cfg);
        let shot = (0..(3.0 / DT) as usize).any(|_| {
            b.step(&r, &mut inf, &tank, None, DT);
            b.tracers.iter().any(|t| t.side == Side::Player)
        });
        // Assert
        assert_eq!(shot, fires, "{pace:?} with {posture:?}");
    }
}

#[test]
fn a_plain_right_click_keeps_the_squads_pace_and_the_menu_sets_it() {
    // Arrange: two squads of ours, the first picked; the second not.
    let cfg = shipped_config();
    let man = |p: Vec2| Soldier::new(0, p, 1.0, 0.0, 30.0);
    let mut inf = Infantry {
        squads: vec![Squad::new(Side::Player, vec![man(Vec2::new(20.0, 20.0))]), Squad::new(Side::Player, vec![man(Vec2::new(30.0, 20.0))])],
        nav: NavGrid::flat(60, 1.0),
        selected: None,
        links: Default::default(),
    };
    inf.pick(Some(0), false);
    // Act: the menu's row sets the picked squad's pace.
    set_pace(&mut inf, 0, Pace::Slow);
    // Assert: the picked squad, not the other.
    assert_eq!((inf.squads[0].pace, inf.squads[1].pace), (Pace::Slow, Pace::Walk));
    // Act: a plain right click on the ground, as any order of the menu.
    let r = rules(&cfg);
    let tank = Tank::spawn(&cfg.tank, &Flat, 200.0).expect("the tank");
    let cmd = Command::Ground { kind: OrderKind::Move, at: Vec2::new(45.0, 45.0), face: None, quiet: false, append: false };
    orders::give(&mut inf, 0, cmd, &r, &mut orders::Field::tank(Some((tank.pos, tank.heading, cfg.tank.half_length_m))));
    // Assert: it still goes at its pace.
    assert_eq!(inf.squads[0].pace, Pace::Slow, "an order does not change the pace");
}
