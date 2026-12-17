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
        notice_view::{Ghosts, Heard, RadioMark, ShowCones, band_draw, band_seen, man_cone, mark, noticed, radio_marks, toggle_cones},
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
fn with_the_cones_off_only_the_man_noticing_us_shows_his_cone() {
    // Arrange: a seen band, the cones off (the start), F3 off
    let (seen_band, all, debug) = (true, false, false);
    // Act
    let noticing = man_cone(seen_band, all, true, debug);
    let other = man_cone(seen_band, all, false, debug);
    // Assert: the watcher's cone only; every cone with T; none for an unseen band or under F3
    assert!(noticing && !other, "off: the watcher's cone alone");
    assert!(man_cone(seen_band, true, false, debug), "T: every seen man's cone");
    assert!(!man_cone(false, true, true, debug), "an unseen band: no cone");
    assert!(!man_cone(seen_band, true, true, true), "F3 draws its own");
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
    assert!(!app.world().resource::<ShowCones>().0, "off at the start: only the cones of the men noticing us");
    // Act: T (interface v03)
    app.world_mut().resource_mut::<ButtonInput<KeyCode>>().press(KeyCode::KeyT);
    app.update();
    // Assert: every cone on
    assert!(app.world().resource::<ShowCones>().0, "T: on");
    // the button: off again, the symbols of a seen band still drawn
    {
        let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        keys.release(KeyCode::KeyT);
        keys.clear();
    }
    app.world_mut().resource_mut::<UiState>().want_cones = true;
    app.update();
    let show = app.world().resource::<ShowCones>().0;
    assert!(!show, "the button: off");
    let d = band_draw(true, show, false);
    assert!(d.symbol && d.fan && !d.cones, "{d:?}");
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

// The fight's screen thinned out (the director, 2026-12-17; production/qa/revisione-giocabilita-2026-12-17.md §3, item
// 7): one sign a squad with its morale and suppression, one band card, the sector's lines wrapped under the minimap,
// a wedge toward the shooter.

#[test]
fn a_squad_sign_shows_mean_morale_and_its_most_suppressed_man() {
    // Arrange: two men, one at half morale and pinned, one whole and calm; a third dead
    let cfg = shipped_config();
    let (sup, shaken) = (&cfg.ai.sup, cfg.ai.morale.shaken);
    let man = |morale: f32, s: f32| {
        let mut m = Soldier::new(0, Vec2::ZERO, 1.0, 0.0, 30.0);
        (m.morale, m.morale_max, m.sup) = (morale, 100.0, s);
        m
    };
    let mut dead = man(100.0, 0.0);
    dead.hp = 0.0;
    let q = Squad::new(Side::Player, vec![man(50.0, sup.pinned + 1.0), man(100.0, 0.0), dead]);
    // Act
    let st = rustline::presentation::hud::sign_state(&q, shaken, sup).expect("two alive");
    // Assert
    assert!((st.morale - 0.75).abs() < 1e-4, "the living men's mean: {st:?}");
    assert!(st.pinned && st.suppressed, "the worst man decides: {st:?}");
    assert!((st.sup - ((sup.pinned + 1.0) / 100.0).min(1.0)).abs() < 1e-4);
    assert_eq!(st.shaken, 50.0 < shaken, "shaken below the threshold only");
    // nobody alive: no sign
    let mut gone = q.clone();
    gone.soldiers.iter_mut().for_each(|m| m.hp = 0.0);
    assert!(rustline::presentation::hud::sign_state(&gone, shaken, sup).is_none());
}

#[test]
fn a_man_whose_morale_is_not_set_yet_counts_whole_and_never_shaken() {
    // Arrange: the fight has not set his morale (its most still 0)
    let cfg = shipped_config();
    let q = Squad::new(Side::Player, vec![Soldier::new(0, Vec2::ZERO, 1.0, 0.0, 30.0)]);
    // Act
    let st = rustline::presentation::hud::sign_state(&q, cfg.ai.morale.shaken, &cfg.ai.sup).expect("alive");
    // Assert
    assert_eq!((st.morale, st.shaken, st.suppressed), (1.0, false, false));
}

#[test]
fn the_sign_stands_on_the_leaders_head_and_rises_over_the_mens_icons() {
    // Arrange: the shipped sign's sizes
    let lay = rustline::presentation::ui_layout::UiLayout::default();
    let b = lay.l.sign;
    // Act
    let low = rustline::presentation::hud::sign_box(Vec2::new(100.2, 200.4), &b, false);
    let high = rustline::presentation::hud::sign_box(Vec2::new(100.2, 200.4), &b, true);
    // Assert: whole pixels, its foot on the point, centred; lifted by `pad`
    assert_eq!((low.min.x, low.max.y, low.width(), low.height()), (92.0, 200.0, b.w, b.h));
    assert_eq!(high.max.y, 200.0 - b.pad);
    assert!(b.pad >= 16.0 + 3.0, "clear of the 16 px icon and its rank pips");
}

#[test]
fn the_hit_wedge_points_out_from_the_field_edge_toward_the_shooter() {
    // Arrange: a 1000 x 400 field from (0, 0)
    let field = Rect::new(0.0, 0.0, 1000.0, 400.0);
    // Act: a shooter to the right, one above-left
    let right = rustline::presentation::hud::hit_wedge(Vec2::X, field, 40.0).expect("a bearing");
    let up_left = rustline::presentation::hud::hit_wedge(Vec2::new(-1.0, -1.0), field, 40.0).expect("a bearing");
    // Assert: the tip on the edge the ray leaves by, the base inside
    assert_eq!(right[0], Vec2::new(1000.0, 200.0));
    assert!(right[1].x < 1000.0 && right[2].x < 1000.0);
    assert!((up_left[0].y - 0.0).abs() < 1e-3, "the top edge comes first: {up_left:?}");
    assert!(rustline::presentation::hud::hit_wedge(Vec2::ZERO, field, 40.0).is_none(), "no bearing, no wedge");
}

#[test]
fn only_the_band_card_nearest_the_pointer_opens() {
    // Arrange: three cards' places
    let pts = [Vec2::new(100.0, 100.0), Vec2::new(400.0, 300.0), Vec2::new(700.0, 100.0)];
    // Act / Assert
    assert_eq!(rustline::presentation::cards::nearest_to(&pts, Vec2::new(380.0, 280.0)), Some(1));
    assert_eq!(rustline::presentation::cards::nearest_to(&pts, Vec2::new(690.0, 90.0)), Some(2));
    assert_eq!(rustline::presentation::cards::nearest_to(&[], Vec2::ZERO), None);
}

#[test]
fn the_sector_lines_wrap_at_the_spaces_within_their_width() {
    // Arrange
    let line = "Pista 1/3: Sbaraglia gli esploratori del Macellaio - 109 m";
    let (size, w) = (14.0, 300.0);
    // Act
    let rows = rustline::presentation::minimap::wrap_px(line, size, w);
    // Assert: more than one row, none wider than w, the words all kept in order
    assert!(rows.len() > 1, "{rows:?}");
    assert!(rows.iter().all(|r| rustline::presentation::paint::Paint::measure_px(r, size) <= w), "{rows:?}");
    assert_eq!(rows.join(" "), line);
    assert!(rustline::presentation::minimap::wrap_px("", size, w).is_empty());
}

/// A flat field 80 m wide with a wall 3 m high across x in [10, 11), |z| < 5, for the painted sight.
fn walled_field(p: bevy::math::Vec2) -> Option<f32> {
    if p.x.abs() > 40.0 || p.y.abs() > 40.0 {
        None
    } else if (10.0..11.0).contains(&p.x) && p.y.abs() < 5.0 {
        Some(3.0)
    } else {
        Some(0.0)
    }
}

/// An eye at the origin 1.5 m up looking down +x, 40 degrees wide, seeing 30 m with a 15 m weapon.
fn eye_down_x() -> rustline::presentation::view_paint::PaintEye {
    rustline::presentation::view_paint::PaintEye { at: bevy::math::Vec3::new(0.0, 1.5, 0.0), face: std::f32::consts::FRAC_PI_2, arc: 40f32.to_radians(), reach: 30.0, weapon: 15.0 }
}

#[test]
fn the_painted_sight_leaves_the_ground_behind_a_wall_bare_and_paints_the_walls_face() {
    use rustline::presentation::view_paint::sight_of;
    let s = sight_of(&[eye_down_x()], 1.0, 0.5, 160, walled_field, |_| true);
    let at = |x: i32, z: i32| s.cells.iter().find(|c| c.0 == bevy::math::IVec2::new(x, z));
    assert!(at(5, 0).is_some_and(|c| c.3), "in front of the wall, within the weapon's reach: painted strong");
    for x in 12..30 {
        assert!(at(x, 0).is_none(), "behind the wall at {x} m: a blind spot");
    }
    assert!(s.walls.iter().any(|w| w.x_side && (w.at - 10.0).abs() < 1e-3 && w.near && w.cell.x == 10), "the wall's face turned to the eye is painted, on the voxels' own line x = 10");
    assert!(s.walls.iter().all(|w| !(w.x_side && w.at > 10.5)), "the far side of the wall is not");
    let fogged = sight_of(&[eye_down_x()], 1.0, 0.5, 160, walled_field, |p| p.x < 5.0);
    assert!(fogged.cells.iter().all(|c| c.0.x < 5) && fogged.walls.is_empty(), "nothing painted where the fog was never explored");
    // past the wall's end the ground is seen on: within the weapon strong, past it faint
    let open = sight_of(&[rustline::presentation::view_paint::PaintEye { face: std::f32::consts::FRAC_PI_2 + 0.5, ..eye_down_x() }], 1.0, 0.5, 160, walled_field, |_| true);
    let far: Vec<_> = open.cells.iter().filter(|c| c.2 > 15.5).collect();
    let near: Vec<_> = open.cells.iter().filter(|c| c.2 < 14.5).collect();
    assert!(!far.is_empty() && far.iter().all(|c| !c.3), "past the weapon's reach: faint");
    assert!(!near.is_empty() && near.iter().all(|c| c.3), "within it: strong");
}

#[test]
fn two_eyes_seeing_one_square_paint_it_once_strong_if_either_reaches_it() {
    use rustline::presentation::view_paint::{PaintEye, sight_of};
    let short = PaintEye { weapon: 2.0, ..eye_down_x() };
    let s1 = sight_of(&[short], 1.0, 0.5, 160, walled_field, |_| true);
    let s2 = sight_of(&[short, eye_down_x()], 1.0, 0.5, 160, walled_field, |_| true);
    assert_eq!(s1.cells.len(), s2.cells.len(), "the same squares, each once");
    let c = bevy::math::IVec2::new(6, 0);
    assert!(!s1.cells.iter().find(|x| x.0 == c).unwrap().3);
    assert!(s2.cells.iter().find(|x| x.0 == c).unwrap().3, "the longer weapon reaches it");
}

#[test]
fn the_paint_fades_to_half_at_the_reach_and_is_fainter_past_the_weapon() {
    use rustline::presentation::view_paint::paint_alpha;
    assert!((paint_alpha(true, 0.0, 30.0, 0.4, 0.1) - 0.4).abs() < 1e-6);
    assert!((paint_alpha(true, 30.0, 30.0, 0.4, 0.1) - 0.2).abs() < 1e-6);
    assert!(paint_alpha(false, 20.0, 30.0, 0.4, 0.1) < paint_alpha(true, 20.0, 30.0, 0.4, 0.1));
}
