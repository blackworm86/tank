//! The game boots without a window: the layers come up, read the values file and keep running; a smoke run ends
//! by itself.

use std::path::PathBuf;

use bevy::{app::AppExit, prelude::*};
use rustline::{
    config::GameConfig,
    core::{FrameStats, GameSeed, RunMode},
    headless_app,
};

/// The shipped values file, the one `cargo run` reads.
fn shipped_config() -> GameConfig {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("config/game.toml");
    GameConfig::load(&path).expect("config/game.toml loads")
}

#[test]
fn the_layers_boot_and_insert_the_values_clock_and_seed() {
    let cfg = shipped_config();
    let hz = cfg.sim.fixed_hz;
    let mut app = headless_app(cfg.clone(), RunMode::Play, GameSeed(1955));
    for _ in 0..5 {
        app.update();
    }
    let world = app.world();
    assert_eq!(world.resource::<GameConfig>(), &cfg);
    assert_eq!(*world.resource::<GameSeed>(), GameSeed(1955));
    let step = world.resource::<Time<Fixed>>().timestep().as_secs_f64();
    assert!((step - 1.0 / hz).abs() < 1e-9, "fixed step {step} s for {hz} Hz");
}

#[test]
fn every_frame_after_the_warm_up_is_measured() {
    let mut cfg = shipped_config();
    cfg.measure.warmup_frames = 2;
    let mut app = headless_app(cfg, RunMode::Play, GameSeed(1));
    for _ in 0..7 {
        app.update();
    }
    assert_eq!(app.world().resource::<FrameStats>().summary().frames, 5);
}

#[test]
fn a_smoke_run_exits_cleanly_on_its_last_frame() {
    let mut cfg = shipped_config();
    cfg.run.smoke_frames = 4;
    let mut app = headless_app(cfg, RunMode::Smoke { frames: 4 }, GameSeed(1));
    assert_eq!(app.run(), AppExit::Success);
}
