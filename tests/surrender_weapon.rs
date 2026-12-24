//! A man who surrenders drops his weapon (the director, 2026-12-24, asked whether one who surrenders drops it too:
//! «Sì, la lascia cadere»): it leaves his hands as they go up, not before, and falls by the dead's rules (one bounce,
//! at rest within 1.5 s, never in the ground, aside and not under his feet). A prisoner held from the stage's start
//! never had it; one who surrendered and then dies drops no second weapon; one back to fighting has his again.

use std::path::PathBuf;

use bevy::prelude::*;
use rustline::{
    config::GameConfig,
    presentation::dropped_weapon::{Drop, DropCfg, EDGES, Floor, Hands, Shape, carried, hands, side_push},
    presentation::squad_view::corpse_sink,
    systems::infantry::Fell,
};

const DT: f32 = 1.0 / 60.0;
/// Shot after, a man lies down along his facing (death_1, death_2) or back from it (death_3): a weapon he let go with
/// his hands up lies nearer his feet than this along that line, metres, off where his body comes down.
const ALONG_M: f32 = 0.6;

/// Flat ground at 0 m.
struct Flat;

impl Floor for Flat {
    fn max_on(&self, _a: Vec2, _b: Vec2, _near_y: f32) -> f32 {
        0.0
    }
}

#[test]
fn a_man_who_surrenders_lets_go_of_his_weapon_as_his_hands_go_up_not_before() {
    // Arrange
    let c = DropCfg::default();
    // Act: alive, hands up, no prisoner, just up and a moment past the clip's fade
    let early = hands(true, true, false, Fell::Shot, 0.0, Some(c.yield_after_s * 0.5), false, &c);
    let now = hands(true, true, false, Fell::Shot, 0.0, Some(c.yield_after_s), false, &c);
    let fighting = hands(true, false, false, Fell::Shot, 0.0, None, false, &c);
    // Assert
    assert_eq!(early, Hands::Hold, "his hands still on it");
    assert_eq!(now, Hands::LetGo, "his hands up: it drops");
    assert_eq!(fighting, Hands::Hold, "a man fighting holds his weapon");
}

#[test]
fn a_prisoner_held_from_the_start_never_drops_a_weapon() {
    // Arrange
    let c = DropCfg::default();
    // Act: a ward (the Horde's cage), his hands up for a long while
    let held = hands(true, true, true, Fell::Shot, 0.0, Some(60.0), false, &c);
    // Assert
    assert_eq!(held, Hands::Hold, "he never had it: nothing drops (his hands up keep it out of sight)");
}

#[test]
fn one_who_surrendered_and_then_dies_drops_no_second_weapon_and_one_back_to_fighting_has_his_again() {
    // Arrange
    let c = DropCfg::default();
    // Act: his weapon dropped when he surrendered, then shot dead; dead before it left his hands; back to fighting
    let died = hands(false, false, false, Fell::Shot, 5.0, None, true, &c);
    let died_first = hands(false, true, false, Fell::Shot, c.after_s * 0.5, Some(0.1), false, &c);
    let died_first_later = hands(false, true, false, Fell::Shot, c.after_s, Some(0.1), false, &c);
    let back = hands(true, false, false, Fell::Shot, 0.0, None, true, &c);
    // Assert
    assert_eq!(died, Hands::Dropped, "it lies where it fell: no second one");
    assert_eq!(died_first, Hands::Hold, "dead before his hands let go: the dead's rule");
    assert_eq!(died_first_later, Hands::LetGo, "then it drops, once");
    assert_eq!(back, Hands::Hold, "back to fighting: his hands have it again (the one lying about goes)");
}

/// The lowest point of the weapon's box edges over flat ground, every 5 mm (negative: in it).
fn clearance(s: &Shape, d: &Drop) -> f32 {
    let c = s.corners().map(|p| d.pos + d.rot * p);
    let mut low = f32::INFINITY;
    for (a, b) in EDGES {
        let n = ((c[a].distance(c[b]) / 0.005).ceil() as usize).max(1);
        for k in 0..=n {
            low = low.min(c[a].lerp(c[b], k as f32 / n as f32).y);
        }
    }
    low
}

#[test]
fn the_weapon_let_go_with_hands_up_falls_by_the_dead_rules_aside_and_not_under_his_feet() {
    let c = DropCfg::default();
    // the shortest and the longest weapon drawn, metres
    let shapes = [Shape { centre: Vec3::new(0.0, 0.03, 0.12), half: Vec3::new(0.025, 0.07, 0.24) }, Shape { centre: Vec3::new(0.0, 0.04, 0.55), half: Vec3::new(0.035, 0.09, 1.0) }];
    for (k, s) in shapes.iter().enumerate() {
        for (i, (yaw, pitch)) in [(0.0f32, 70.0f32), (90.0, 40.0), (200.0, 80.0), (300.0, 20.0)].into_iter().enumerate() {
            // Arrange: he stands at the origin facing +z, his hands up by his head (1.6 m), the weapon at his right
            // or left hand by turns, pointing up and every way
            let side = if i % 2 == 0 { 1.0 } else { -1.0 };
            let hand = Vec3::new(0.25 * side, 1.6, 0.1);
            let rot = Quat::from_euler(EulerRot::YXZ, yaw.to_radians(), pitch.to_radians(), 0.0);
            // his hands going up and out as he lets go, as the clip swings them
            let keeps = carried(Vec3::new(0.3 * side, 1.5, 1.2), false, true, &c);
            let aside = side_push(Vec3::ZERO, Vec2::new(0.0, 1.0), hand.xz(), 0.0, hand + rot * s.centre, keeps, &c);
            let mut d = Drop::new(hand, rot, keeps + aside);
            // Act
            let (mut low, mut rest_t, mut t) = (f32::INFINITY, None, 0.0);
            while t < 3.0 {
                d.step(&c, s, &Flat, DT);
                t += DT;
                low = low.min(clearance(s, &d));
                if d.rest && rest_t.is_none() {
                    rest_t = Some(t);
                }
            }
            // Assert
            let what = format!("arma {k}, partenza {i}");
            let mid = d.pos + d.rot * s.centre;
            assert!(low >= -0.001, "{what}: in the ground by {:.1} mm", -low * 1000.0);
            assert!(d.bounces <= 1, "{what}: {} bounces", d.bounces);
            assert!(rest_t.is_some_and(|t| t <= 1.5), "{what}: at rest after {rest_t:?} s");
            assert!(mid.x * side > 0.35, "{what}: its middle {:.2} m aside, by his feet", mid.x * side);
            assert!(mid.z.abs() < ALONG_M, "{what}: its middle {:.2} m along the line his body falls along", mid.z);
        }
    }
}

#[test]
fn the_weapon_of_a_man_who_surrendered_lies_as_long_as_a_body_and_then_goes() {
    // Arrange
    let cfg = GameConfig::load(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("config/game.toml")).expect("config");
    let c = &cfg.infantry;
    // Act: its own clock, whatever became of him
    let lies = corpse_sink(c, c.corpse_stay_s * 0.5);
    let sinks = corpse_sink(c, c.corpse_stay_s + c.corpse_sink_s * 0.5);
    let gone = corpse_sink(c, c.corpse_stay_s + c.corpse_sink_s + 0.1);
    // Assert: no heaps left for the whole stage
    assert_eq!(lies, Some(0.0));
    assert!(sinks.is_some_and(|s| s > 0.0));
    assert_eq!(gone, None);
}

#[test]
fn the_shipped_data_let_the_weapon_go_only_once_the_clip_has_faded_into_hands_up() {
    // Arrange
    let cfg = GameConfig::load(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("config/game.toml")).expect("config");
    // Act
    let (after, fade) = (cfg.fx.drop.yield_after_s, cfg.soldier_model.fade_s);
    // Assert: his hands up and open first, then it leaves them, while they are still up there
    assert!(after >= fade, "it leaves his hands {after} s after they went up, the clip fades into hands up in {fade} s");
    assert!(after <= fade + 0.5, "it leaves his hands {after} s after they went up: long after");
}
