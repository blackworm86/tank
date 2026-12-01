//! Rustline Commander: real-time tactics with a tank and its squads, in a world of real voxels.
//!
//! Engine and layout: ADR-0001 (docs/architecture/adr-0001-engine-rust-bevy.md). Port plan:
//! production/porting-plan.md. The layers of the JS prototype's modular plan are Bevy plugins, one module each:
//! [`core`] (nucleo), [`world`] (mondo), [`systems`] (sistemi), [`content`] (contenuti) and [`presentation`]
//! (presentazione). The game values live in config/game.toml ([`config`]).

pub mod config;
pub mod content;
pub mod core;
pub mod presentation;
pub mod systems;
pub mod world;

use bevy::{asset::AssetPlugin, prelude::*};

use crate::{
    config::GameConfig,
    core::{CorePlugin, GameSeed, RunMode},
};

/// The game with its window: every layer on top of Bevy's default plugins.
///
/// ```no_run
/// use rustline::{build_app, config::GameConfig, core::{GameSeed, RunMode}};
/// let cfg = GameConfig::load("config/game.toml".as_ref()).unwrap();
/// build_app(cfg, RunMode::Play, GameSeed(1955)).run();
/// ```
pub fn build_app(config: GameConfig, mode: RunMode, seed: GameSeed) -> App {
    let mut app = App::new();
    app.add_plugins(
        DefaultPlugins
            .set(presentation::window_plugin(&config.window))
            // Assets sit in assets/ next to config/, under the working directory, as `cargo run` starts it.
            .set(AssetPlugin { file_path: "assets".into(), ..default() }),
    );
    add_simulation(&mut app, config, mode, seed);
    app.add_plugins(presentation::PresentationPlugin);
    app
}

/// The game without window or renderer: the layers that run the simulation, for tests and tools.
///
/// ```
/// use rustline::{headless_app, config::GameConfig, core::{GameSeed, RunMode}};
/// let cfg = GameConfig::from_toml_str(include_str!("../config/game.toml"), "game.toml").unwrap();
/// let mut app = headless_app(cfg, RunMode::Play, GameSeed(1955));
/// app.update();
/// ```
pub fn headless_app(config: GameConfig, mode: RunMode, seed: GameSeed) -> App {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins);
    add_simulation(&mut app, config, mode, seed);
    app
}

/// The layers below the presentation, in their order of dependency.
fn add_simulation(app: &mut App, config: GameConfig, mode: RunMode, seed: GameSeed) {
    app.add_plugins((
        CorePlugin { config, mode, seed },
        world::WorldPlugin,
        systems::SystemsPlugin,
        content::ContentPlugin,
    ));
}
