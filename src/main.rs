//! Starts Rustline Commander: reads the command line and config/game.toml, then runs the game.
//!
//! `cargo run --release` plays; `-- --smoke` draws a few frames and exits; `-- --shot <file.png>` takes one
//! screenshot and exits. Both automatic runs print one line with the frame numbers.

use std::{
    process::ExitCode,
    time::{SystemTime, UNIX_EPOCH},
};

use bevy::app::AppExit;
use rustline::{
    build_app,
    config::GameConfig,
    core::{Cli, GameSeed, RunMode},
};

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let cli = match Cli::parse(&args) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("{e}\n{}", Cli::USAGE);
            return ExitCode::from(2);
        }
    };
    let config = match GameConfig::load(&cli.config_path) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::from(2);
        }
    };
    let mode = RunMode::from_cli(&cli, &config.run);
    let seed = GameSeed::resolve(config.sim.seed, clock_seed());
    match build_app(config, mode, seed).run() {
        AppExit::Success => ExitCode::SUCCESS,
        AppExit::Error(code) => ExitCode::from(code.get()),
    }
}

/// A fresh seed from the clock, for a values file that asks for a new seed each run.
fn clock_seed() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(0)
}
