//! The game values, read from `config/game.toml` at startup (ADR-0001, Decision 2).
//!
//! Nothing tunable is written in the code: every number the game plays with comes from this file, and
//! [`GameConfig::load`] refuses a file with a missing, unknown or out-of-range value, naming the field.

use std::{
    error::Error,
    fmt, fs, io,
    path::{Path, PathBuf},
};

use bevy::prelude::Resource;
use serde::Deserialize;

/// Where the values file sits inside the game's folder.
pub const DEFAULT_CONFIG_PATH: &str = "config/game.toml";

/// Finds the values file when no `--config` is given: first under the working directory (`cargo run` from the repo
/// root), then next to the executable (a packaged folder, started with a double click), then in each folder above the
/// executable (`target\release\rustline.exe` started from the repo). `exists` is the file check, injected for tests.
///
/// ```
/// use std::path::{Path, PathBuf};
/// use rustline::config::find_config;
/// let found = find_config(Path::new("C:/elsewhere"), Some(Path::new("C:/repo/target/release")),
///     |p| p == Path::new("C:/repo/config/game.toml"));
/// assert_eq!(found, Some(PathBuf::from("C:/repo/config/game.toml")));
/// ```
pub fn find_config(cwd: &Path, exe_dir: Option<&Path>, exists: impl Fn(&Path) -> bool) -> Option<PathBuf> {
    std::iter::once(cwd)
        .chain(exe_dir.into_iter().flat_map(Path::ancestors))
        .map(|dir| dir.join(DEFAULT_CONFIG_PATH))
        .find(|p| exists(p))
}

/// The game's folder for a values file at `<root>/config/<file>`: the folder that also holds `assets/`.
///
/// ```
/// use std::path::Path;
/// assert_eq!(rustline::config::game_root(Path::new("C:/game/config/game.toml")), Path::new("C:/game"));
/// ```
pub fn game_root(config_path: &Path) -> PathBuf {
    config_path.parent().and_then(Path::parent).map(Path::to_path_buf).unwrap_or_default()
}

/// All the game values, one section per table of `config/game.toml`.
#[derive(Resource, Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct GameConfig {
    /// The game window.
    pub window: WindowCfg,
    /// The simulation clock and seed.
    pub sim: SimCfg,
    /// How the frame times are measured.
    pub measure: MeasureCfg,
    /// The automatic runs (`--smoke`, `--shot`).
    pub run: RunCfg,
    /// The measurement overlay.
    pub overlay: OverlayCfg,
    /// The placeholder scene of P0, replaced by the voxel world in P1.
    pub test_scene: TestSceneCfg,
}

/// The game window.
#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct WindowCfg {
    /// Window title.
    pub title: String,
    /// Width in physical pixels.
    pub width: u32,
    /// Height in physical pixels.
    pub height: u32,
    /// Wait for the screen's refresh before presenting a frame.
    pub vsync: bool,
}

/// The simulation clock and seed.
#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct SimCfg {
    /// Steps a second of the fixed simulation clock.
    pub fixed_hz: f64,
    /// The world seed; 0 picks a new one each run.
    pub seed: u64,
}

/// How the frame times are measured.
#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct MeasureCfg {
    /// Frames left out of every number at the start of a run.
    pub warmup_frames: u32,
    /// Frames in the moving window of the overlay's worst and p99.
    pub window_frames: u32,
    /// The frame budget in milliseconds; a frame over it is counted.
    pub budget_ms: f32,
}

/// The automatic runs.
#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct RunCfg {
    /// `--smoke`: frames drawn before a clean exit.
    pub smoke_frames: u32,
    /// `--shot`: the frame on which the screenshot is taken.
    pub shot_after_frames: u32,
    /// `--shot`: frames waited after the screenshot before exiting.
    pub shot_exit_frames: u32,
}

/// The measurement overlay.
#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct OverlayCfg {
    /// Text size in logical pixels.
    pub font_size: f32,
    /// Text colour, sRGB components in 0..=1.
    pub color: [f32; 3],
}

/// The placeholder scene of P0.
#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct TestSceneCfg {
    /// Side of the square ground, metres.
    pub ground_size_m: f32,
    /// Ground colour, sRGB 0..=1.
    pub ground_color: [f32; 3],
    /// Sky (clear) colour, sRGB 0..=1.
    pub sky_color: [f32; 3],
    /// Sun illuminance, lux.
    pub sun_lux: f32,
    /// The direction the sunlight travels (need not be unit length).
    pub sun_direction: [f32; 3],
    /// Side of the reference cube in the middle, metres.
    pub marker_size_m: f32,
    /// Reference cube colour, sRGB 0..=1.
    pub marker_color: [f32; 3],
    /// Camera position, metres.
    pub camera_position: [f32; 3],
    /// The point the camera looks at, metres.
    pub camera_look_at: [f32; 3],
}

/// Why the game values could not be used.
#[derive(Debug)]
pub enum ConfigError {
    /// The file could not be read.
    Read {
        /// The file.
        path: PathBuf,
        /// The reason from the system.
        source: io::Error,
    },
    /// The file is not valid TOML, or a field is missing, unknown or of the wrong type.
    Parse {
        /// Where the text came from.
        origin: String,
        /// The parser's message, which names the field.
        message: String,
    },
    /// A field holds a value the game cannot use.
    Invalid {
        /// The field, as `table.key`.
        field: &'static str,
        /// What is wrong with it.
        reason: String,
    },
}

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Read { path, source } => write!(f, "cannot read {}: {source}", path.display()),
            Self::Parse { origin, message } => write!(f, "bad values in {origin}: {message}"),
            Self::Invalid { field, reason } => write!(f, "bad value of {field}: {reason}"),
        }
    }
}

impl Error for ConfigError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Read { source, .. } => Some(source),
            _ => None,
        }
    }
}

impl GameConfig {
    /// Reads, parses and checks the file at `path`.
    pub fn load(path: &Path) -> Result<Self, ConfigError> {
        let text = fs::read_to_string(path).map_err(|source| ConfigError::Read { path: path.to_path_buf(), source })?;
        Self::from_toml_str(&text, &path.display().to_string())
    }

    /// Parses and checks TOML text; `origin` names it in the errors.
    pub fn from_toml_str(text: &str, origin: &str) -> Result<Self, ConfigError> {
        let cfg: Self =
            toml::from_str(text).map_err(|e| ConfigError::Parse { origin: origin.to_owned(), message: e.to_string() })?;
        cfg.validate()?;
        Ok(cfg)
    }

    /// Checks that every value is one the game can use.
    pub fn validate(&self) -> Result<(), ConfigError> {
        positive_u32("window.width", self.window.width)?;
        positive_u32("window.height", self.window.height)?;
        if !(self.sim.fixed_hz.is_finite() && self.sim.fixed_hz > 0.0 && self.sim.fixed_hz <= 1000.0) {
            return Err(invalid("sim.fixed_hz", format!("{} is not in (0, 1000]", self.sim.fixed_hz)));
        }
        positive_u32("measure.window_frames", self.measure.window_frames)?;
        positive_f32("measure.budget_ms", self.measure.budget_ms)?;
        positive_u32("run.smoke_frames", self.run.smoke_frames)?;
        positive_u32("run.shot_after_frames", self.run.shot_after_frames)?;
        positive_u32("run.shot_exit_frames", self.run.shot_exit_frames)?;
        // An automatic run that ends inside the warm-up prints a line with no frame measured.
        let warmup = self.measure.warmup_frames;
        if self.run.smoke_frames <= warmup {
            return Err(invalid("run.smoke_frames", format!("must be more than measure.warmup_frames ({warmup})")));
        }
        if self.run.shot_after_frames <= warmup {
            return Err(invalid("run.shot_after_frames", format!("must be more than measure.warmup_frames ({warmup})")));
        }
        positive_f32("overlay.font_size", self.overlay.font_size)?;
        unit_rgb("overlay.color", self.overlay.color)?;
        positive_f32("test_scene.ground_size_m", self.test_scene.ground_size_m)?;
        unit_rgb("test_scene.ground_color", self.test_scene.ground_color)?;
        unit_rgb("test_scene.sky_color", self.test_scene.sky_color)?;
        positive_f32("test_scene.sun_lux", self.test_scene.sun_lux)?;
        let d = self.test_scene.sun_direction;
        if !(d.iter().all(|v| v.is_finite()) && d.iter().any(|v| *v != 0.0)) {
            return Err(invalid("test_scene.sun_direction", format!("{d:?} is not a direction")));
        }
        positive_f32("test_scene.marker_size_m", self.test_scene.marker_size_m)?;
        unit_rgb("test_scene.marker_color", self.test_scene.marker_color)?;
        if self.test_scene.camera_position == self.test_scene.camera_look_at {
            return Err(invalid("test_scene.camera_look_at", "the camera cannot look at its own position".into()));
        }
        Ok(())
    }
}

fn invalid(field: &'static str, reason: String) -> ConfigError {
    ConfigError::Invalid { field, reason }
}

fn positive_u32(field: &'static str, v: u32) -> Result<(), ConfigError> {
    if v == 0 { Err(invalid(field, "must be more than 0".into())) } else { Ok(()) }
}

fn positive_f32(field: &'static str, v: f32) -> Result<(), ConfigError> {
    if v.is_finite() && v > 0.0 { Ok(()) } else { Err(invalid(field, format!("{v} must be a number more than 0"))) }
}

fn unit_rgb(field: &'static str, c: [f32; 3]) -> Result<(), ConfigError> {
    if c.iter().all(|v| (0.0..=1.0).contains(v)) {
        Ok(())
    } else {
        Err(invalid(field, format!("{c:?} has a component outside 0..=1")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The shipped file is the fixture: every test starts from the values the game really reads.
    const SHIPPED: &str = include_str!("../config/game.toml");

    fn shipped() -> GameConfig {
        GameConfig::from_toml_str(SHIPPED, "config/game.toml").expect("the shipped config is valid")
    }

    fn field_of(err: ConfigError) -> &'static str {
        match err {
            ConfigError::Invalid { field, .. } => field,
            other => panic!("expected an invalid field, got {other}"),
        }
    }

    #[test]
    fn the_shipped_config_parses_and_validates() {
        let cfg = shipped();
        assert!(cfg.window.width > 0 && cfg.sim.fixed_hz > 0.0);
    }

    #[test]
    fn a_zero_width_window_is_refused_naming_the_field() {
        let mut cfg = shipped();
        cfg.window.width = 0;
        assert_eq!(field_of(cfg.validate().unwrap_err()), "window.width");
    }

    #[test]
    fn a_fixed_step_outside_its_range_is_refused() {
        for hz in [0.0, -60.0, 1000.5, f64::NAN] {
            let mut cfg = shipped();
            cfg.sim.fixed_hz = hz;
            assert_eq!(field_of(cfg.validate().unwrap_err()), "sim.fixed_hz", "hz {hz}");
        }
    }

    #[test]
    fn a_colour_component_above_one_is_refused() {
        let mut cfg = shipped();
        cfg.test_scene.sky_color[2] = 1.5;
        assert_eq!(field_of(cfg.validate().unwrap_err()), "test_scene.sky_color");
    }

    #[test]
    fn an_automatic_run_inside_the_warm_up_is_refused() {
        let mut cfg = shipped();
        cfg.run.smoke_frames = cfg.measure.warmup_frames;
        assert_eq!(field_of(cfg.validate().unwrap_err()), "run.smoke_frames");
        let mut cfg = shipped();
        cfg.run.shot_after_frames = cfg.measure.warmup_frames;
        assert_eq!(field_of(cfg.validate().unwrap_err()), "run.shot_after_frames");
    }

    #[test]
    fn a_zero_sun_direction_is_refused() {
        let mut cfg = shipped();
        cfg.test_scene.sun_direction = [0.0; 3];
        assert_eq!(field_of(cfg.validate().unwrap_err()), "test_scene.sun_direction");
    }

    #[test]
    fn a_camera_looking_at_itself_is_refused() {
        let mut cfg = shipped();
        cfg.test_scene.camera_look_at = cfg.test_scene.camera_position;
        assert_eq!(field_of(cfg.validate().unwrap_err()), "test_scene.camera_look_at");
    }

    #[test]
    fn an_unknown_key_is_a_parse_error_that_names_it() {
        let text = SHIPPED.replace("vsync = false", "vsync = false\nvsinc = true");
        match GameConfig::from_toml_str(&text, "test").unwrap_err() {
            ConfigError::Parse { message, .. } => assert!(message.contains("vsinc"), "{message}"),
            other => panic!("expected a parse error, got {other}"),
        }
    }

    #[test]
    fn a_missing_key_is_a_parse_error_that_names_it() {
        let text = SHIPPED.replace("fixed_hz", "# fixed_hz");
        match GameConfig::from_toml_str(&text, "test").unwrap_err() {
            ConfigError::Parse { message, .. } => assert!(message.contains("fixed_hz"), "{message}"),
            other => panic!("expected a parse error, got {other}"),
        }
    }

    #[test]
    fn the_working_directory_wins_over_the_executable_folder() {
        let found = find_config(Path::new("/repo"), Some(Path::new("/pack")), |_| true);
        assert_eq!(found, Some(Path::new("/repo").join(DEFAULT_CONFIG_PATH)));
    }

    #[test]
    fn a_packaged_folder_is_found_next_to_the_executable() {
        let want = Path::new("/pack").join(DEFAULT_CONFIG_PATH);
        let found = find_config(Path::new("/desktop"), Some(Path::new("/pack")), |p| p == want);
        assert_eq!(found, Some(want));
    }

    #[test]
    fn the_repo_is_found_above_the_build_folder() {
        let want = Path::new("/repo").join(DEFAULT_CONFIG_PATH);
        let found = find_config(Path::new("/desktop"), Some(Path::new("/repo/target/release")), |p| p == want);
        assert_eq!(found, Some(want));
    }

    #[test]
    fn no_values_file_anywhere_is_none() {
        assert_eq!(find_config(Path::new("/a"), Some(Path::new("/b/c")), |_| false), None);
    }

    #[test]
    fn a_missing_file_is_a_read_error_that_names_the_path() {
        let err = GameConfig::load(Path::new("no/such/game.toml")).unwrap_err();
        assert!(matches!(err, ConfigError::Read { .. }));
        assert!(err.to_string().contains("game.toml"));
    }
}
