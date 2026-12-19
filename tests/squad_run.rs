//! The squad run (`--squad`) plays on a pinned world, `[squad_run] seed`: on a fresh world each run the house, the
//! patrols and the pace lanes moved, its distances changed from run to run and it failed by chance (the men found no
//! hard cover by the house, the four pace squads stood blocked behind the tank).

use std::path::PathBuf;

use rustline::{
    config::GameConfig,
    core::{GameSeed, RunMode, wanted_seed},
};

fn shipped_config() -> GameConfig {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("config/game.toml");
    GameConfig::load(&path).expect("config/game.toml loads")
}

fn squad_mode() -> RunMode {
    RunMode::Squad { dir: "out".into(), exit_after: 1 }
}

#[test]
fn the_squad_run_takes_the_same_world_whatever_the_clock_says() {
    let cfg = shipped_config();

    let wanted = wanted_seed(&squad_mode(), &cfg);

    assert_ne!(cfg.squad_run.seed, 0, "[squad_run] seed pins the run's world");
    assert_eq!(wanted, cfg.squad_run.seed);
    assert_eq!(GameSeed::resolve(wanted, 7), GameSeed::resolve(wanted, 8), "two clocks, one world");
}

#[test]
fn the_squad_runs_pin_leaves_the_game_and_the_other_runs_alone() {
    let mut cfg = shipped_config();
    cfg.sim.seed = 0;

    let play = wanted_seed(&RunMode::Play, &cfg);
    let fx = wanted_seed(&RunMode::Fx { dir: "out".into(), exit_after: 1 }, &cfg);
    cfg.squad_run.seed = 0;
    let unpinned = wanted_seed(&squad_mode(), &cfg);

    assert_eq!(play, 0, "the game still takes a fresh world");
    assert_eq!(fx, cfg.fx_run.seed, "the effects run keeps its own world");
    assert_eq!(unpinned, 0, "a squad run without a seed takes a fresh world, as [sim] seed");
}
