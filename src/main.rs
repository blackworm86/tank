//! Starts Rustline Commander: reads the command line and the values file, then runs the game.
//!
//! `cargo run --release` plays; `-- --smoke` draws a few frames and exits; `-- --shot <file.png>` takes one
//! screenshot and exits. Both automatic runs print one line with the frame numbers. Without `--config` the values
//! file is looked for under the working directory, next to the executable, then above it
//! ([`rustline::config::find_config`]), so a double click on the executable works too.

use std::{
    io::{self, BufRead as _},
    path::{Path, PathBuf},
    process::ExitCode,
    time::{SystemTime, UNIX_EPOCH},
};

use bevy::app::AppExit;
use rustline::{
    build_app,
    config::{DEFAULT_CONFIG_PATH, GameConfig, find_config, game_root},
    core::{Cli, GameSeed, RunMode},
};

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let interactive = args.is_empty();
    let cli = match Cli::parse(&args) {
        Ok(c) => c,
        Err(e) => return fail(&format!("{e}\n{}", Cli::USAGE), interactive),
    };
    let Some(config_path) = cli.config_path.clone().or_else(locate_config) else {
        return fail(
            &format!("non trovo {DEFAULT_CONFIG_PATH} né qui, né accanto all'eseguibile, né sopra; indicalo con --config"),
            interactive,
        );
    };
    let config = match GameConfig::load(&config_path) {
        Ok(c) => c,
        Err(e) => return fail(&e.to_string(), interactive),
    };
    if let (Some(dir), None) = (&cli.collapse, &cli.case) {
        let names: Vec<String> = config.collapse_run.case.iter().map(|c| c.name.clone()).collect();
        return collapse_cases(&config_path, dir, &names);
    }
    if let Some(c) = &cli.case
        && !config.collapse_run.case.iter().any(|k| &k.name == c)
    {
        return fail(&format!("in [collapse_run] non c'è il caso «{c}»"), interactive);
    }
    let mode = RunMode::from_cli(&cli, &config.run);
    let seed = GameSeed::resolve(config.sim.seed, clock_seed());
    match build_app(config, mode, seed, &game_root(&config_path)).run() {
        AppExit::Success => ExitCode::SUCCESS,
        AppExit::Error(code) => ExitCode::from(code.get()),
    }
}

/// `--collapse <folder>` without `--case`: each case of `[collapse_run]` in a process of its own, so each starts on a
/// fresh map (design/collapse-progressive.md section 8.1); fails when one does.
fn collapse_cases(config: &Path, dir: &Path, cases: &[String]) -> ExitCode {
    let Ok(exe) = std::env::current_exe() else { return fail("non trovo l'eseguibile per i casi del crollo", false) };
    let mut failed = Vec::new();
    for c in cases {
        println!("rustline crolli: caso «{c}»");
        let ok = std::process::Command::new(&exe)
            .arg("--config")
            .arg(config)
            .arg("--collapse")
            .arg(dir)
            .arg("--case")
            .arg(c)
            .status()
            .is_ok_and(|s| s.success());
        if !ok {
            failed.push(c.as_str());
        }
    }
    println!("rustline crolli: {} casi, falliti {:?}", cases.len(), failed);
    if failed.is_empty() { ExitCode::SUCCESS } else { ExitCode::FAILURE }
}

/// The values file under the working directory, next to the executable or above it.
fn locate_config() -> Option<PathBuf> {
    let cwd = std::env::current_dir().unwrap_or_default();
    let exe = std::env::current_exe().ok();
    find_config(&cwd, exe.as_deref().and_then(Path::parent), Path::is_file)
}

/// Prints why the game cannot start. Started with a double click (no arguments), the console would close at once:
/// it waits for Enter so the reason can be read.
fn fail(message: &str, interactive: bool) -> ExitCode {
    eprintln!("Rustline Commander non parte: {message}");
    if interactive {
        eprintln!("Premi Invio per chiudere.");
        let _ = io::stdin().lock().lines().next();
    }
    ExitCode::from(2)
}

/// A fresh seed from the clock, for a values file that asks for a new seed each run.
fn clock_seed() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(0)
}
