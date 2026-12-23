//! The core layer (nucleo): the fixed simulation clock, the seed, the run mode and the frame numbers.
//!
//! It knows nothing of the world, the systems or the contents (docs/architecture/rustline-modular-plan.md, carried
//! over by ADR-0001, Decision 3); the other layers read what it inserts.

mod cli;
pub mod crash;
mod frame_stats;

use bevy::{diagnostic::FrameCount, prelude::*};

pub use cli::{Cli, MapArgs, RunMode};
pub use frame_stats::{FrameStats, RunSummary};

use crate::config::GameConfig;

/// The world seed of this run. Every random call of the game derives from it.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq)]
pub struct GameSeed(pub u64);

/// The seed a run asks for before the clock is read: the pinned world of a run whose checks were set on one (`[ai_run]`,
/// `[fx_run]`, `[squad_run]` seed), else `[sim] seed` (0: a fresh one, see [`GameSeed::resolve`]).
pub fn wanted_seed(mode: &RunMode, cfg: &GameConfig) -> u64 {
    let pinned = match mode {
        RunMode::Ai { .. } => cfg.ai_run.seed,
        RunMode::Fx { .. } => cfg.fx_run.seed,
        RunMode::Squad { .. } => cfg.squad_run.seed,
        _ => 0,
    };
    if pinned != 0 { pinned } else { cfg.sim.seed }
}

impl GameSeed {
    /// The seed from the values file, or `fresh` when the file says 0 (a new seed each run, as `seed` in the JS
    /// prototype's config.js). Never 0.
    ///
    /// ```
    /// use rustline::core::GameSeed;
    /// assert_eq!(GameSeed::resolve(1955, 42), GameSeed(1955));
    /// assert_eq!(GameSeed::resolve(0, 42), GameSeed(42));
    /// ```
    pub fn resolve(configured: u64, fresh: u64) -> Self {
        match (configured, fresh) {
            (0, 0) => GameSeed(1),
            (0, f) => GameSeed(f),
            (c, _) => GameSeed(c),
        }
    }
}

/// Where the game is, as the JS's scenes (index.html `state.scene`): the battle advances only in `Play`; every other
/// state is a menu over a still field. The presentation sets it each frame from its screens
/// (`presentation::interface::sync_game_state`); a run without screens never sets it and always plays.
#[derive(States, Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum GameState {
    /// The field, the battle running.
    #[default]
    Play,
    /// The title and the hull picker.
    Title,
    /// The campaign's map between sectors: the roads, the barracks, the repairs.
    Travel,
    /// The workshop.
    Workshop,
    /// The game stopped over the field: the tank screen, the sector's and the region's maps.
    Pause,
}

/// Run condition: the battle's simulation and its sounds run only in [`GameState::Play`] (no state at all: a run
/// without the game's screens, always playing).
///
/// ```
/// use bevy::prelude::*;
/// use rustline::core::{GameState, battle_runs};
/// let mut w = World::new();
/// assert!(w.run_system_cached(battle_runs).unwrap(), "no state: playing");
/// w.insert_resource(State::new(GameState::Travel));
/// assert!(!w.run_system_cached(battle_runs).unwrap());
/// ```
pub fn battle_runs(state: Option<Res<State<GameState>>>) -> bool {
    state.is_none_or(|s| *s.get() == GameState::Play)
}

/// Run condition: the field's keys (fire, the tactical pause, the tank screen, the maps, the workshop) are off on the
/// title and on the campaign's map, where the field is not the game's.
pub fn field_keys(state: Option<Res<State<GameState>>>) -> bool {
    state.is_none_or(|s| !matches!(s.get(), GameState::Title | GameState::Travel))
}

/// Inserts the values, the clock, the seed and the run mode, measures every frame and ends a smoke run.
///
/// Everything comes in from outside (dependency injection): a test builds it with its own values and mode.
///
/// ```no_run
/// use rustline::{config::GameConfig, core::{CorePlugin, GameSeed, RunMode}};
/// let cfg = GameConfig::load("config/game.toml".as_ref()).unwrap();
/// let mut app = bevy::prelude::App::new();
/// app.add_plugins(CorePlugin { config: cfg, mode: RunMode::Play, seed: GameSeed(1) });
/// ```
pub struct CorePlugin {
    /// The game values.
    pub config: GameConfig,
    /// How the run ends.
    pub mode: RunMode,
    /// The world seed.
    pub seed: GameSeed,
}

impl Plugin for CorePlugin {
    fn build(&self, app: &mut App) {
        let m = &self.config.measure;
        app.insert_resource(self.config.clone())
            .insert_resource(Time::<Fixed>::from_hz(self.config.sim.fixed_hz))
            .insert_resource(self.seed)
            .insert_resource(self.mode.clone())
            .insert_resource(FrameStats::new(m.warmup_frames, m.window_frames, m.budget_ms))
            .add_systems(Last, (record_frame, end_smoke_run).chain());
    }
}

/// One line with the numbers of a run, for the console and the evidence (`label` names the run).
///
/// ```
/// use rustline::core::{summary_line, RunSummary};
/// let s = RunSummary { frames: 10, mean_ms: 2.0, p99_ms: 3.0, worst_ms: 4.0, over_budget: 0 };
/// assert!(summary_line("smoke", &s, 16.6).contains("peggiore 4.00 ms"));
/// ```
pub fn summary_line(label: &str, s: &RunSummary, budget_ms: f32) -> String {
    format!(
        "rustline {label}: {} frame misurati, media {:.3} ms ({:.0} fps), p99 {:.2} ms, peggiore {:.2} ms, sopra {budget_ms} ms: {}",
        s.frames,
        s.mean_ms,
        if s.mean_ms > 0.0 { 1000.0 / s.mean_ms } else { 0.0 },
        s.p99_ms,
        s.worst_ms,
        s.over_budget
    )
}

/// Adds the last frame's real duration to the numbers.
fn record_frame(time: Res<Time<Real>>, mut stats: ResMut<FrameStats>) {
    stats.push(time.delta_secs() * 1000.0);
}

/// Ends a smoke run on its last frame, printing its numbers.
fn end_smoke_run(
    mode: Res<RunMode>,
    frames: Res<FrameCount>,
    stats: Res<FrameStats>,
    cfg: Res<GameConfig>,
    mut exit: MessageWriter<AppExit>,
) {
    if let RunMode::Smoke { frames: last } = *mode
        && frames.0 >= last
    {
        println!("{}", summary_line("smoke", &stats.summary(), cfg.measure.budget_ms));
        exit.write(AppExit::Success);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_configured_seed_wins_over_a_fresh_one() {
        assert_eq!(GameSeed::resolve(1955, 7), GameSeed(1955));
    }

    #[test]
    fn seed_zero_takes_the_fresh_one_and_is_never_zero() {
        assert_eq!(GameSeed::resolve(0, 7), GameSeed(7));
        assert_eq!(GameSeed::resolve(0, 0), GameSeed(1));
    }

    #[test]
    fn the_summary_line_names_every_number() {
        let s = RunSummary { frames: 600, mean_ms: 2.5, p99_ms: 3.25, worst_ms: 8.5, over_budget: 1 };
        let line = summary_line("shot", &s, 16.6);
        for part in ["shot", "600 frame", "media 2.500 ms", "400 fps", "p99 3.25", "peggiore 8.50", "16.6 ms: 1"] {
            assert!(line.contains(part), "{part} missing in {line}");
        }
    }
}
