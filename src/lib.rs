//! Rustline Commander: real-time tactics with a tank and its squads, in a world of real voxels.
//!
//! Engine and layout: ADR-0001 (docs/architecture/adr-0001-engine-rust-bevy.md). Port plan:
//! production/porting-plan.md. The layers of the JS prototype's modular plan are Bevy plugins, one module each:
//! [`core`] (nucleo), [`world`] (mondo), [`systems`] (sistemi), [`content`] (contenuti) and [`presentation`]
//! (presentazione). The game values live in config/game.toml ([`config`]).

pub mod bench;
pub mod campaign;
pub mod config;
pub mod content;
pub mod core;
pub mod horde;
pub mod presentation;
pub mod systems;
pub mod world;

use std::path::Path;

use bevy::{asset::AssetPlugin, prelude::*};

use crate::{
    config::GameConfig,
    core::{CorePlugin, GameSeed, RunMode},
};

/// The game with its window: every layer on top of Bevy's default plugins. `root` is the game's folder, the one
/// holding `config/` and `assets/` ([`config::game_root`]).
///
/// ```no_run
/// use rustline::{build_app, config::GameConfig, core::{GameSeed, RunMode}};
/// let cfg = GameConfig::load("config/game.toml".as_ref()).unwrap();
/// build_app(cfg, RunMode::Play, GameSeed(1955), ".".as_ref()).run();
/// ```
pub fn build_app(config: GameConfig, mode: RunMode, seed: GameSeed, root: &Path) -> App {
    let mut app = App::new();
    let mut plugins = DefaultPlugins
        .set(presentation::window_plugin(&config.window))
        // Assets sit in assets/ next to config/, wherever the game was started from.
        .set(AssetPlugin { file_path: root.join("assets").to_string_lossy().into_owned(), ..default() });
    // RUSTLINE_GPU_TIME: the GPU's time of each render pass (timestamp queries; the adapter must offer them), for
    // measuring what the drawing costs while other programs load the processor (production/qa/evidence/rampe-raccordo)
    let gpu_time = std::env::var("RUSTLINE_GPU_TIME").is_ok();
    if gpu_time {
        use bevy::render::settings::{WgpuFeatures, WgpuSettings};
        let features = WgpuFeatures::TEXTURE_ADAPTER_SPECIFIC_FORMAT_FEATURES
            | WgpuFeatures::TIMESTAMP_QUERY
            | WgpuFeatures::TIMESTAMP_QUERY_INSIDE_ENCODERS
            | WgpuFeatures::TIMESTAMP_QUERY_INSIDE_PASSES;
        plugins = plugins.set(bevy::render::RenderPlugin { render_creation: WgpuSettings { features, ..default() }.into(), ..default() });
    }
    app.add_plugins(plugins);
    if gpu_time {
        app.add_plugins(bevy::render::diagnostic::RenderDiagnosticsPlugin);
    }
    add_simulation(&mut app, config, mode, seed);
    // The FTL-like panel's layout, read again when the visual editor saves it (tools/ui-editor).
    app.insert_resource(presentation::ui_layout::UiLayout::watch(&root.join("config/interfaccia.json")));
    app.add_plugins(presentation::PresentationPlugin);
    app.add_plugins(campaign::CampaignPlugin);
    app
}

/// The game without window or renderer: the layers that run the simulation, for tests and tools.
///
/// ```
/// use rustline::{headless_app, config::GameConfig, core::{GameSeed, RunMode}};
/// let cfg = GameConfig::load("config/game.toml".as_ref()).unwrap();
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
