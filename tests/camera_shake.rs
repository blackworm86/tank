//! The camera's shake (js/systems/play.js `cam.shake`, view.js, combat.js:45 and :102, tank.js:265 @35266ce): the gun,
//! a burst near the tank and the tank hit jolt it; it moves by a new random offset each 60th of a second and fades
//! to a tenth less each.

use std::path::PathBuf;

use bevy::prelude::*;
use rustline::{
    config::GameConfig,
    presentation::camera::{CamShake, blast_shake, shake_offset},
    systems::Blast,
};

fn shipped_config() -> GameConfig {
    GameConfig::load(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("config/game.toml")).expect("config/game.toml loads")
}

#[test]
fn the_shake_moves_the_camera_within_half_its_size_a_new_way_each_sixtieth() {
    // Arrange
    let amount = 0.6;
    // Act: two seconds of frames.
    let offs: Vec<Vec2> = (0..120).map(|f| shake_offset(amount, f as f32 / 60.0 + 0.001)).collect();
    // Assert: within ±0.3 m, not the same twice in a row, the same at the same time, none without a shake.
    assert!(offs.iter().all(|o| o.x.abs() <= 0.3 && o.y.abs() <= 0.3));
    assert!(offs.windows(2).all(|w| w[0] != w[1]));
    assert!(offs.iter().any(|o| o.length() > 0.15), "it does move");
    assert_eq!(shake_offset(amount, 0.5), shake_offset(amount, 0.5));
    assert_eq!(shake_offset(0.0, 0.5), Vec2::ZERO);
}

#[test]
fn a_jolt_keeps_the_bigger_shake_and_it_fades_a_tenth_each_sixtieth() {
    // Arrange
    let cfg = shipped_config();
    let mut s = CamShake::default();
    // Act and assert
    s.kick(0.6);
    s.kick(0.2);
    assert_eq!(s.amount, 0.6, "the bigger one stays");
    s.fade(&cfg.camera_shake, 1.0 / 60.0);
    assert!((s.amount - 0.54).abs() < 1e-5, "{}", s.amount);
    s.fade(&cfg.camera_shake, 1.0);
    assert!((s.amount - 0.54 * 0.9f32.powi(60)).abs() < 1e-5, "after a second: {}", s.amount);
}

#[test]
fn a_shell_bursting_by_the_tank_shakes_it_in_full_less_far_off_and_a_rocket_less() {
    // Arrange
    let cfg = shipped_config();
    let tank = Vec2::new(100.0, 100.0);
    let full = cfg.camera_shake.shake_m;
    assert_eq!(full, 0.6, "data effects.shake, js tune.shake");
    let at = |d: f32, radius_m: f32| Blast { at: Vec3::new(tank.x + d, 4.0, tank.y), radius_m, pierce: false };
    let of = |b: Blast| blast_shake(&cfg.camera_shake, &cfg.sound, &b, tank);
    // Act and assert: a shell at the tank, at 30 m, past 60 m; a rocket at the tank; a laser's cut.
    assert!((of(at(0.0, cfg.gun.blast_m)) - full).abs() < 1e-5);
    assert!((of(at(30.0, cfg.gun.blast_m)) - full * 0.5).abs() < 1e-5);
    assert_eq!(of(at(70.0, cfg.gun.blast_m)), 0.0);
    assert!((of(at(0.0, 1.2)) - full * 0.6).abs() < 1e-5);
    assert_eq!(of(at(0.0, 0.6)), 0.0);
}
