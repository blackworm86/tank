//! Being seen, made readable (design/percezione-informazione.md §7, step P5): the pure parts of
//! src/presentation/notice_view.rs. The eye shows the highest counter, its arc points at the watcher seen or not,
//! nothing of an unseen band is drawn, a raider lost from sight leaves a ghost for `ghost_s`, T hides the cones and
//! keeps the symbols, an unseen shot within hearing leaves a "?". Step P7: a radio man seen shows his antenna, and the
//! wave of the report he sends filling with its time; a runner seen, his mark toward the radio he runs to.

use std::path::PathBuf;

use bevy::prelude::*;
use rustline::{
    config::GameConfig,
    presentation::{
        interface::{SeenMen, UiState},
        notice_view::{Ghosts, Heard, RadioMark, ShowCones, band_draw, band_seen, mark, noticed, radio_marks, toggle_cones},
    },
    systems::{
        ai::{Contact, Errand, NoiseKind, Report, Via, Why},
        combat::{Battle, Notice, Rules, TargetId},
        infantry::{Infantry, Posture, Side, Soldier, Squad},
        pathing::NavGrid,
        tank::{Ground, Tank},
    },
};

fn shipped_config() -> GameConfig {
    GameConfig::load(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("config/game.toml")).expect("config/game.toml loads")
}

/// Our squad 0, one man at (100, 100); raider squads 1 and 2, two men each, 20 m north and 30 m east; a band on each.
fn world(cfg: &GameConfig) -> (Infantry, Battle) {
    let role = cfg.role.iter().position(|r| r.id == "r_rifle").expect("r_rifle");
    let man = |x: f32, z: f32| Soldier::new(role, Vec2::new(x, z), 1.0, std::f32::consts::PI, cfg.enemy.hp);
    let inf = Infantry {
        squads: vec![
            Squad::new(Side::Player, vec![man(100.0, 100.0)]),
            Squad::new(Side::Raider, vec![man(100.0, 120.0), man(102.0, 120.0)]),
            Squad::new(Side::Raider, vec![man(130.0, 100.0), man(130.0, 102.0)]),
        ],
        nav: NavGrid::flat(200, 1.0),
        selected: None,
        links: Default::default(),
    };
    let mut b = Battle::new(&cfg.combat, 7);
    b.add_band(&cfg.ai, 1, 2, 1, vec![Vec2::new(100.0, 120.0)]);
    b.add_band(&cfg.ai, 2, 2, 1, vec![Vec2::new(130.0, 100.0)]);
    (inf, b)
}

/// Band `k`'s counter `m` on `t`, from its man `from`.
fn notice(b: &mut Battle, k: usize, t: TargetId, m: f32, from: usize) {
    b.bands[k].notice.push(Notice { target: t, m, rate: 0.0, rate_t: 0.0, from: Some(from), at: Vec2::ZERO });
}

/// Who our eyes see: the raider squads all unseen, or all seen.
fn seen(all: bool) -> SeenMen {
    SeenMen(vec![vec![true], vec![all, all], vec![all, all]])
}

#[test]
fn the_eye_shows_the_highest_meter() {
    // Arrange
    let cfg = shipped_config();
    let (_, mut b) = world(&cfg);
    assert_eq!(noticed(&b, TargetId::Squad(0)), None, "nobody notices: no eye");
    // Act
    notice(&mut b, 0, TargetId::Squad(0), 20.0, 0);
    notice(&mut b, 1, TargetId::Squad(0), 70.0, 1);
    notice(&mut b, 0, TargetId::Tank, 90.0, 0);
    // Assert: the higher band's, on that squad only
    let n = noticed(&b, TargetId::Squad(0)).expect("noticed");
    assert_eq!((n.m, n.band, n.from), (70.0, 1, Some(1)));
}

#[test]
fn the_arc_points_at_the_watcher_even_unseen() {
    // Arrange: band 0's man 1 at (102, 120) notices our squad at (100, 100)
    let cfg = shipped_config();
    let (inf, mut b) = world(&cfg);
    notice(&mut b, 0, TargetId::Squad(0), 40.0, 1);
    let at = Vec2::new(100.0, 100.0);
    // Act
    let unseen = mark(&b, &inf, &seen(false), TargetId::Squad(0), at).expect("a mark");
    let shown = mark(&b, &inf, &seen(true), TargetId::Squad(0), at).expect("a mark");
    // Assert: the arc toward him either way, the line only when he is seen
    let toward = Vec2::new(2.0, 20.0);
    let bearing = toward.x.atan2(toward.y);
    assert!((unseen.arc.expect("an arc") - bearing).abs() < 1e-4, "{:?}", unseen.arc);
    assert_eq!(unseen.watcher, Some((1, 1)));
    assert!(!unseen.line, "unseen: no line");
    assert!(shown.line, "seen: the line");
}

#[test]
fn no_symbol_cone_or_fan_is_drawn_for_an_unseen_band() {
    // Arrange
    let cfg = shipped_config();
    let (inf, b) = world(&cfg);
    // Act
    let unseen = band_draw(band_seen(&b, &inf, &seen(false), 0), true, false);
    let shown = band_draw(band_seen(&b, &inf, &seen(true), 0), true, false);
    let debug = band_draw(band_seen(&b, &inf, &seen(false), 0), true, true);
    // Assert
    assert!(!unseen.symbol && !unseen.fan && !unseen.cones, "unseen: nothing, {unseen:?}");
    assert!(shown.symbol && shown.fan && shown.cones, "seen: all, {shown:?}");
    assert!(debug.symbol && debug.fan, "F3 shows the symbol and the fan of every band");
    // one man of the two seen is enough
    let one = SeenMen(vec![vec![true], vec![false, true], vec![false, false]]);
    assert!(band_seen(&b, &inf, &one, 0) && !band_seen(&b, &inf, &one, 1));
}

#[test]
fn a_raider_lost_from_sight_leaves_a_ghost_for_ghost_s() {
    // Arrange: band 0's man 0 seen at (100, 120)
    let cfg = shipped_config();
    let ghost_s = cfg.ai_view.ghost_s;
    let (mut inf, _) = world(&cfg);
    let mut g = Ghosts::default();
    let only = |a: bool| SeenMen(vec![vec![true], vec![a, false], vec![false, false]]);
    g.update(&inf, &only(true), 0.0, ghost_s);
    assert!(g.list.is_empty(), "seen: no ghost");
    // Act: he walks on and is lost from sight
    inf.squads[1].soldiers[0].pos = Vec2::new(110.0, 130.0);
    g.update(&inf, &only(false), 1.0, ghost_s);
    // Assert: a ghost where he was last seen, fading
    assert_eq!(g.list.len(), 1, "one ghost: {:?}", g.list);
    assert_eq!(g.list[0].at, Vec2::new(100.0, 120.0), "where he was last seen, not where he is");
    assert!((Ghosts::alpha(&g.list[0], 1.0 + ghost_s * 0.5, ghost_s) - 0.5).abs() < 1e-4, "half faded at half the time");
    g.update(&inf, &only(false), 1.0 + ghost_s * 0.9, ghost_s);
    assert_eq!(g.list.len(), 1, "still there before ghost_s");
    g.update(&inf, &only(false), 1.0 + ghost_s + 0.1, ghost_s);
    assert!(g.list.is_empty(), "gone after ghost_s");
    // seen again and lost again: a new ghost; seen again: it goes at once
    g.update(&inf, &only(true), 50.0, ghost_s);
    g.update(&inf, &only(false), 51.0, ghost_s);
    assert_eq!(g.list[0].at, Vec2::new(110.0, 130.0));
    g.update(&inf, &only(true), 52.0, ghost_s);
    assert!(g.list.is_empty(), "seen again: no ghost");
}

#[test]
fn the_cones_key_hides_the_cones_and_keeps_the_symbols() {
    // Arrange
    let mut app = App::new();
    app.add_plugins(MinimalPlugins).init_resource::<ButtonInput<KeyCode>>().init_resource::<UiState>().init_resource::<ShowCones>().add_systems(Update, toggle_cones);
    app.update();
    assert!(app.world().resource::<ShowCones>().0, "on at the start");
    // Act: T (interface v03)
    app.world_mut().resource_mut::<ButtonInput<KeyCode>>().press(KeyCode::KeyT);
    app.update();
    // Assert: the cones off, the symbols of a seen band still drawn
    let show = app.world().resource::<ShowCones>().0;
    assert!(!show, "T: off");
    let d = band_draw(true, show, false);
    assert!(d.symbol && d.fan && !d.cones, "{d:?}");
    // the button: on again
    {
        let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        keys.release(KeyCode::KeyT);
        keys.clear();
    }
    app.world_mut().resource_mut::<UiState>().want_cones = true;
    app.update();
    assert!(app.world().resource::<ShowCones>().0, "the button: on");
    assert!(!app.world().resource::<UiState>().want_cones, "the click taken");
}

struct Flat;
impl Ground for Flat {
    fn sample(&self, x: f32, z: f32) -> Option<(f32, f32)> {
        ((0.0..200.0).contains(&x) && (0.0..200.0).contains(&z)).then_some((1.0, 0.0))
    }
}

/// Six seconds of a raider 15 m from our tank, facing it, our man behind the tank holding his fire (the raider's shots
/// within his hearing); the raider seen by our eyes or not: the "?" left.
fn heard_after(cfg: &GameConfig, raider_seen: bool) -> Heard {
    let role = cfg.role.iter().position(|r| r.id == "r_rifle").expect("r_rifle");
    let mut inf = Infantry {
        squads: vec![
            Squad::new(Side::Player, vec![Soldier::new(role, Vec2::new(100.0, 95.0), 1.0, 0.0, cfg.enemy.hp)]),
            Squad::new(Side::Raider, vec![Soldier::new(role, Vec2::new(100.0, 115.0), 1.0, std::f32::consts::PI, cfg.enemy.hp)]),
        ],
        nav: NavGrid::flat(200, 1.0),
        selected: None,
        links: Default::default(),
    };
    inf.squads[0].posture = Posture::Hold;
    let mut b = Battle::new(&cfg.combat, 7);
    b.add_band(&cfg.ai, 1, 1, 1, vec![Vec2::new(100.0, 115.0)]);
    let mut tank = Tank::spawn(&cfg.tank, &Flat, 200.0).expect("the tank on flat ground");
    tank.pos = Vec2::new(100.0, 100.0);
    let r = Rules { combat: &cfg.combat, enemy: &cfg.enemy, ai: &cfg.ai, inf: &cfg.infantry, roles: &cfg.role, pc: &cfg.pathing, tank: &cfg.tank };
    let (hear_m, err_m) = cfg.ai.hearing(NoiseKind::Rifle);
    let mut heard = Heard::default();
    let seen = SeenMen(vec![vec![true], vec![raider_seen]]);
    for _ in 0..360 {
        b.step(&r, &mut inf, &tank, None, 1.0 / 60.0);
        heard.update(&b, &inf, &seen, hear_m, err_m, cfg.ai_view.heard_s);
    }
    assert!(b.shots > 0, "he fired");
    heard
}

#[test]
fn an_unseen_raiders_shot_within_hearing_leaves_a_question_mark_and_a_seen_ones_none() {
    // Arrange
    let cfg = shipped_config();
    let (_, err_m) = cfg.ai.hearing(NoiseKind::Rifle);
    // Act
    let unseen = heard_after(&cfg, false);
    let shown = heard_after(&cfg, true);
    // Assert
    assert_eq!(unseen.list.len(), 1, "unseen: one \"?\" for him, {:?}", unseen.list);
    assert!(unseen.list[0].at.distance(Vec2::new(100.0, 115.0)) <= err_m * 0.5 * 1.5 + 1e-3, "within its error: {:?}", unseen.list[0]);
    assert!(shown.list.is_empty(), "seen: no \"?\"");
}

#[test]
fn a_seen_radio_man_shows_his_antenna_and_his_reports_wave_and_a_seen_runner_his_mark() {
    // Arrange: band 0's second man has the radio, band 1's second man runs to him
    let cfg = shipped_config();
    let report_s = cfg.ai.perception.report_s;
    let (inf, mut b) = world(&cfg);
    b.bands[0].radio = Some(1);
    b.bands[1].radio = None;
    let c = Contact { at: Vec2::new(100.0, 100.0), err_m: 0.0, t: 0.0, seen: true, why: Why::Seen };
    // Act and assert: unseen, nothing; seen, his antenna and no wave
    assert!(radio_marks(&b, &inf, &seen(false), report_s).is_empty(), "nothing of an unseen band");
    let got = radio_marks(&b, &inf, &seen(true), report_s);
    assert_eq!(got.len(), 1, "{got:?}");
    let RadioMark::Antenna { at, progress } = got[0] else { panic!("an antenna: {got:?}") };
    assert!(at.xz().distance(Vec2::new(102.0, 120.0)) < 1e-3 && progress.is_none(), "over the radio man, silent: {got:?}");
    // a report a quarter through, a runner on his way
    b.reports.push(Report { band: 0, from: 0, contact: c, due_t: b.t + report_s * 0.75, via: Via::Radio, err_m: 10.0, hull: false });
    b.bands[1].runner = Some(Errand { man: 1, to: 0, contact: c, pinned_s: 0.0, hull: false });
    let got = radio_marks(&b, &inf, &seen(true), report_s);
    let wave = got.iter().find_map(|m| if let RadioMark::Antenna { progress, .. } = m { *progress } else { None });
    assert!(wave.is_some_and(|w| (w - 0.25).abs() < 1e-3), "the wave a quarter full: {got:?}");
    let run = got.iter().find_map(|m| if let RadioMark::Runner { at, to } = m { Some((*at, *to)) } else { None });
    let (at, to) = run.expect("the runner's mark");
    assert!(at.xz().distance(Vec2::new(130.0, 102.0)) < 1e-3 && to.distance(Vec2::new(102.0, 120.0)) < 1e-3, "over him, toward the radio: {got:?}");
}
