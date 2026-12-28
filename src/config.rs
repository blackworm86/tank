//! The game values, read from `config/game.toml` and `data/` at startup (ADR-0001, Decision 2; ADR-0002).
//!
//! Nothing tunable is written in the code. `config/game.toml` holds the engine, the graphics, the measurements and
//! the automatic runs, and the sections not moved yet; the rules the port moved to `data/` (`[combat]`, `[enemy]`,
//! `[ai]`, `[[role]]`, `[[shell]]`) are filled in from there before the sections are read
//! ([`crate::content::rules_map`]). [`GameConfig::load`] refuses a missing, unknown or out-of-range value, naming the
//! field.

use std::{
    error::Error,
    fmt, fs, io,
    path::{Path, PathBuf},
};

use bevy::prelude::Resource;
use serde::Deserialize;

pub use crate::{
    content::shells::ShellDef,
    presentation::{
        camera::CameraCfg,
        hud::{HudCfg, MissionRunCfg},
        squad_view::{CommandCfg, SquadRunCfg},
        tank_view::TankModelCfg,
        voxel_render::RenderCfg,
    },
    systems::{
        combat::{CombatCfg, EnemyCfg},
        debris::DebrisCfg,
        destruction::CollapseRunCfg,
        gunnery::GunCfg,
        infantry::{InfantryCfg, RoleDef},
        mission::MissionCfg,
        pathing::PathCfg,
        physics::PhysCfg,
        tank::TankCfg,
    },
    world::{
        WorldCfg,
        collapse::CollapseCfg,
        columns::ColumnsCfg,
        damage::DamageCfg,
        structures::{BuiltIds, StructuresCfg},
        materials::{MaterialDef, MaterialTable, GroundIds},
        relief::ReliefCfg,
        storeys::StoreysCfg,
        flood::WaterCfg,
    },
};

/// Brick side in voxels: the world's size must be a whole number of cells.
const BRICK: usize = crate::world::brickmap::B;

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
    /// Which entries of `data/` the port uses.
    pub content: ContentCfg,
    /// Where the game's data are (ADR-0002) and how often they are looked at in development.
    pub data: DataCfg,
    /// The world's size and budget.
    pub world: WorldCfg,
    /// The map generator's land (the JS's tuning values).
    pub relief: ReliefCfg,
    /// The voxel columns' rules.
    pub columns: ColumnsCfg,
    /// The big maps' geographies, shapes, hollows, biomes and layouts, all from `data/` (porting phase 9).
    pub map: crate::world::geography::MapCfg,
    /// The big maps' buildings, sites and scatter, all from `data/` (porting phase 9c).
    pub build: crate::world::plot::BuildCfg,
    /// The voxel renderer.
    pub render: RenderCfg,
    /// The RTS camera.
    pub camera: CameraCfg,
    /// The pixel-art filter on the units (prototype, F12; src/presentation/pixel_units.rs).
    pub pixel_units: crate::presentation::pixel_units::PixelUnitsCfg,
    /// The gunner's periscope round the cursor (src/presentation/lens.rs).
    pub lens: crate::presentation::lens::LensCfg,
    /// The damage the shots do to the voxels.
    pub damage: DamageCfg,
    /// The player's tank.
    pub tank: TankCfg,
    /// Its gun.
    pub gun: GunCfg,
    /// The drawn tank and the sight.
    pub tank_model: TankModelCfg,
    /// The gun's rounds, `[[shell]]`, in the order Tab cycles them.
    pub shell: Vec<ShellDef>,
    /// The buildings the map generator writes (P3).
    pub structures: StructuresCfg,
    /// The collapse solver: statics, pieces, breaks, set-downs (P3).
    pub collapse: CollapseCfg,
    /// The collapses' physics (P3).
    pub physics: PhysCfg,
    /// A real place's map from `--gis` (tools/gis-import): the pack's ground, water, roads and buildings.
    pub gis: crate::world::gis::GisCfg,
    /// The automatic collapse run, `--collapse` (P3).
    pub collapse_run: CollapseRunCfg,
    /// The infantry's paths and cover (P4).
    pub pathing: PathCfg,
    /// How the map's tactical quality is measured (map redesign, phase 0).
    pub quality: crate::world::quality::QualityCfg,
    /// The infantry (P4).
    pub infantry: InfantryCfg,
    /// The soldiers' roles, `[[role]]` (P4).
    pub role: Vec<RoleDef>,
    /// The command mode on screen (P4).
    pub command: CommandCfg,
    /// The automatic squad run, `--squad` (P4).
    pub squad_run: SquadRunCfg,
    /// The command aids the port first left out: x-ray, radio hold, order previews (production/porting-gaps/ui-comandi.md).
    pub aids: crate::presentation::aids::AidsCfg,
    /// Fire and damage (P5).
    pub combat: CombatCfg,
    /// The raiders (P5).
    pub enemy: EnemyCfg,
    /// What the raiders see and hear, their states and leashes (design/enemy-ai.md A1).
    pub ai: crate::systems::ai::AiCfg,
    /// The mission: the exit and the patrol (P5).
    pub mission: MissionCfg,
    /// The automatic mission run, `--mission` (P5).
    pub mission_run: MissionRunCfg,
    /// The HUD of the fight and the mission (P5).
    pub hud: HudCfg,
    /// The chips a blast throws (P6).
    pub debris: DebrisCfg,
    /// The storey check of the progressive collapse (design/collapse-progressive.md).
    pub storeys: StoreysCfg,
    /// The water that runs into holes (P6).
    pub water: WaterCfg,
    /// Fire (P6).
    pub fire: crate::systems::fire::FireCfg,
    /// The engineers' demolition charge (S5, design/montagna.md).
    pub charge: crate::systems::charges::ChargeCfg,
    /// What the water of a flood does to the men in it (S4, design/montagna.md M7).
    pub flood_men: crate::systems::dam::FloodMenCfg,
    /// `[slides]`: the rockslides an HE brings down (S6).
    pub slides: crate::systems::slides::SlideCfg,
    /// `[minefield]`: the stages' marked minefields (design/deserto.md D5).
    pub minefield: crate::systems::minefield::MineCfg,
    /// `[storm]`: the desert's sandstorm (design/deserto.md D4).
    pub storm: crate::systems::storm::StormCfg,
    /// `[treads]`: the hulls' tread marks on the ground and their dust (design/deserto.md D3).
    pub treads: crate::systems::treads::TreadCfg,
    /// Smoke, flames and sparks (P6).
    pub fx: crate::systems::fx::FxCfg,
    /// The automatic effects run (`--fx`, P6).
    pub fx_run: crate::systems::destruction::FxRunCfg,
    /// The Horde's symbols and the F3 spheres (design/enemy-ai.md A1).
    pub ai_view: crate::presentation::ai_view::AiViewCfg,
    /// The automatic run of A1 (`--ai`).
    pub ai_run: crate::presentation::ai_view::AiRunCfg,
    /// The sandbox's procedural map (`--sandbox`).
    pub sandbox: crate::systems::sandbox::SandboxCfg,
    /// The bushes: how tall, how far they hide, how wide a hull crushes them (src/systems/bushes.rs).
    #[serde(default)]
    pub bushes: crate::systems::bushes::BushCfg,
    /// The soldiers from their Blender models (visual parity V3b, src/presentation/soldier_model.rs).
    pub soldier_model: crate::presentation::soldier_model::SoldierModelCfg,
    /// The sound (js/systems/sound.js, src/presentation/sound.rs).
    pub sound: crate::presentation::sound::SoundCfg,
    /// The camera's shake (js play.js `cam.shake`).
    pub camera_shake: crate::presentation::camera::ShakeCfg,
    /// The voxel materials, `[[material]]`.
    pub material: Vec<MaterialDef>,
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
    /// The automatic runs aim this far ahead of the tank (m), this many degrees off its heading, and hold the trigger
    /// from this many seconds in (src/presentation/tank_view.rs script_controls).
    pub script_aim_m: f32,
    pub script_aim_deg: f32,
    pub script_fire_after_s: f32,
}

/// Which entries of `data/` the port uses (D3): their numbers are in `data/`.
#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct ContentCfg {
    /// The soldiers' roles: `unit.<id>` with its weapon, `[[role]]` in this order.
    pub roles: Vec<String>,
    /// The gun's rounds: `round.<id>`, `[[shell]]` in the order Tab cycles them.
    pub shells: Vec<String>,
}

/// The game's data (ADR-0002, src/content/data.rs).
#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct DataCfg {
    /// The data folder, from the game's folder (the one holding `config/`).
    pub dir: String,
    /// In development (the `dev` feature): real seconds between two looks for changed files.
    pub reload_s: f32,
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
    /// The data in `data/` are wrong or lack a value the config needs; each line names file, entry and field.
    Data {
        /// The errors, one a line.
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
            Self::Data { message } => write!(f, "bad data:
{message}"),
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

/// Keys the game no longer has (section, key), left alone in a config from before, which would not load otherwise: the
/// large men, the coax's lift over its point and the crouched boxes' own height (the director, 2026-12-28).
const RETIRED: [(&str, &str); 5] = [("aids", "fig_big"), ("aids", "fig_big_scale"), ("gun", "bullet_lift_m"), ("soldier_model", "real_size"), ("command", "crouch_k")];

impl GameConfig {
    /// Reads, parses and checks the file at `path`, with the rules of the `data/` beside it (`[data] dir`, from the
    /// game's folder).
    pub fn load(path: &Path) -> Result<Self, ConfigError> {
        let text = fs::read_to_string(path).map_err(|source| ConfigError::Read { path: path.to_path_buf(), source })?;
        let dir = Self::data_dir(&text, path)?;
        let content = crate::content::data::load(&dir).map_err(|r| ConfigError::Data { message: r.to_string() })?.0;
        Self::from_toml_str(&text, &path.display().to_string(), &content)?.with_orders(path)
    }

    /// The orders' table read from config/orders.toml beside the values file at `path` (design/orders.md): its roles
    /// checked against `[[role]]`. With no such file, the shipped table.
    pub fn with_orders(mut self, path: &Path) -> Result<Self, ConfigError> {
        let file = path.with_file_name("orders.toml");
        if !file.exists() {
            return Ok(self);
        }
        let text = fs::read_to_string(&file).map_err(|source| ConfigError::Read { path: file.clone(), source })?;
        let roles: Vec<&str> = self.role.iter().map(|r| r.id.as_str()).collect();
        self.infantry.orders = crate::systems::order_table::OrderTable::parse(&text, &roles)
            .map_err(|message| ConfigError::Parse { origin: file.display().to_string(), message })?;
        Ok(self)
    }

    /// The data folder the values file at `path` names (`[data] dir`, from the game's folder).
    pub fn data_dir(text: &str, path: &Path) -> Result<PathBuf, ConfigError> {
        let parse = |message: String| ConfigError::Parse { origin: path.display().to_string(), message };
        let t: toml::Table = toml::from_str(text).map_err(|e| parse(e.to_string()))?;
        let dir = t.get("data").and_then(|d| d.get("dir")).and_then(toml::Value::as_str).ok_or_else(|| parse("missing data.dir".into()))?;
        Ok(game_root(path).join(dir))
    }

    /// Parses and checks TOML text with the rules of `content` filled in; `origin` names it in the errors.
    pub fn from_toml_str(text: &str, origin: &str, content: &crate::content::data::Content) -> Result<Self, ConfigError> {
        let parse = |message: String| ConfigError::Parse { origin: origin.to_owned(), message };
        let mut table: toml::Table = toml::from_str(text).map_err(|e| parse(e.to_string()))?;
        for (section, key) in RETIRED {
            table.get_mut(section).and_then(toml::Value::as_table_mut).and_then(|t| t.remove(key));
        }
        crate::content::rules_map::fill(&mut table, content).map_err(|e| ConfigError::Data { message: e.join("
") })?;
        let mut cfg: Self = toml::Value::Table(table).try_into().map_err(|e: toml::de::Error| parse(e.to_string()))?;
        // the men's own heights, for the cursor and the player's rounds
        cfg.infantry.role_h_m = cfg.role.iter().map(|r| cfg.soldier_model.real_h_m.get(&r.id).copied().unwrap_or(0.0)).collect();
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
        positive_f32("data.reload_s", self.data.reload_s)?;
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
        self.validate_world()?;
        self.validate_view()?;
        self.validate_tank()?;
        self.validate_collapse()?;
        self.validate_infantry()?;
        self.validate_mission()
    }

    /// The fight, the raiders and the mission.
    fn validate_mission(&self) -> Result<(), ConfigError> {
        let c = &self.combat;
        for (field, v) in [
            ("combat.range_k", c.range_k),
            ("combat.tank_hp", c.tank_hp),
            ("combat.coax_rate_s", c.coax_rate_s),
            ("combat.coax_range_m", c.coax_range_m),
            ("combat.blast_k", c.blast_k),
            ("combat.tracer_s", c.tracer_s),
        ] {
            positive_f32(field, v)?;
        }
        let e = &self.enemy;
        if !self.role.iter().any(|r| r.id == e.role) {
            return Err(invalid("enemy.role", format!("the role {} is not among the [[role]]", e.role)));
        }
        for (field, v) in [("enemy.hp", e.hp), ("enemy.think_s", e.think_s[0])] {
            positive_f32(field, v)?;
        }
        if e.think_s[1] < e.think_s[0] {
            return Err(invalid("enemy.think_s", "the second must not be less than the first".into()));
        }
        let m = &self.mission;
        positive_f32("mission.exit_radius_m", m.exit_radius_m)?;
        if m.exit_at.iter().any(|v| !(0.0..=1.0).contains(v)) {
            return Err(invalid("mission.exit_at", "shares of the map's side, 0 to 1".into()));
        }
        if m.patrol_n == 0 || m.patrol_wps == 0 {
            return Err(invalid("mission.patrol_n", "a patrol needs men and waypoints".into()));
        }
        positive_u32("storeys.storey_iter", self.storeys.storey_iter)?;
        if !(self.storeys.dif_sudden >= 1.0) {
            return Err(invalid("storeys.dif_sudden", "a sudden loss never lightens the load: 1 or more".into()));
        }
        let st = &self.storeys;
        positive_f32("water.write_m3_s", self.water.write_m3_s)?;
        positive_f32("water.hz", self.water.hz)?;
        let f = &self.fire;
        for (field, v) in [("fire.tick_s", f.tick_s), ("fire.burn_rate", f.burn_rate), ("fire.ground_patch_m", f.ground_patch_m), ("fire.ground_s", f.ground_s)] {
            positive_f32(field, v)?;
        }
        for (field, v) in [("storeys.crush_energy_k", st.crush_energy_k), ("storeys.tilt_max_deg", st.tilt_max_deg), ("storeys.impact_tc_s", st.impact_tc_s), ("storeys.impact_load_s", st.impact_load_s)] {
            positive_f32(field, v)?;
        }
        if !(st.bulking >= 1.0) || !(st.eject_frac >= 0.0 && st.dust_frac >= 0.0 && st.eject_frac + st.dust_frac <= 1.0) {
            return Err(invalid("storeys.bulking", "rubble swells (1 or more) and the skirt and the dust are shares of it".into()));
        }
        if !(0.0..=1.0).contains(&st.tilt_keep) || !(st.tip_spin >= 0.0) || st.tilt_max_deg >= 90.0 {
            return Err(invalid("storeys.tilt_keep", "tilt_keep 0 to 1, tip_spin 0 or more, tilt_max_deg under 90".into()));
        }
        let d = &self.debris;
        for (field, v) in [("debris.life_s", d.life_s), ("debris.gravity", d.gravity), ("debris.size_m", d.size_m[0])] {
            positive_f32(field, v)?;
        }
        if d.size_m[1] < d.size_m[0] || d.out_v[1] < d.out_v[0] || d.up_v[1] < d.up_v[0] {
            return Err(invalid("debris", "each [least, most] pair must not shrink".into()));
        }
        Ok(())
    }

    /// The paths, the infantry and the roles.
    fn validate_infantry(&self) -> Result<(), ConfigError> {
        let p = &self.pathing;
        for (field, v) in [
            ("pathing.cell_m", p.cell_m),
            ("pathing.max_step_m", p.max_step_m),
            ("pathing.deep_water_m", p.deep_water_m),
            ("pathing.cover_max_m", p.cover_max_m),
        ] {
            positive_f32(field, v)?;
        }
        if p.max_nodes == 0 {
            return Err(invalid("pathing.max_nodes", "must be 1 or more".into()));
        }
        let c = &self.infantry;
        for (field, v) in [
            ("infantry.hp", c.hp),
            ("infantry.speed", c.speed),
            ("infantry.run_k", c.run_k),
            ("infantry.stealth_k", c.stealth_k),
            ("infantry.run_acc", c.run_acc),
            ("infantry.posture_memory_s", c.posture_memory_s),
            ("infantry.arrive_m", c.arrive_m),
            ("infantry.turn_rate", c.turn_rate),
            ("infantry.claim_step_m", c.claim_step_m),
            ("infantry.radio_range_m", c.radio_range_m),
        ] {
            positive_f32(field, v)?;
        }
        for id in &c.squad {
            if !self.role.iter().any(|r| &r.id == id) {
                return Err(invalid("infantry.squad", format!("the role {id} is not among the [[role]]")));
            }
        }
        for r in &self.role {
            // a trade's own weapon may reach nothing: the refugee carries none (unit.civ, weapon horde_none)
            let range = if r.special { 1.0 } else { r.range_m };
            for (field, v) in [("role.speed_k", r.speed_k), ("role.range_m", range), ("role.rate_s", r.rate_s)] {
                positive_f32(field, v)?;
            }
        }
        Ok(())
    }

    /// The buildings, the collapse solver and its physics.
    fn validate_collapse(&self) -> Result<(), ConfigError> {
        let table = MaterialTable::new(&self.material).map_err(|e| invalid("material", e))?;
        BuiltIds::resolve(&table).map_err(|e| invalid("material", e))?;
        table.rubble_ids().map_err(|e| invalid("material", e))?;
        let s = &self.structures;
        for (field, v) in [
            ("structures.storey_m", s.storey_m),
            ("structures.wall_m", s.wall_m),
            ("structures.slab_m", s.slab_m),
            ("structures.building_min_m", s.building_min_m),
            ("structures.tower_size_m", s.tower_size_m),
            ("structures.pillar_step_m", s.pillar_step_m),
            ("structures.house_w_m", s.house_w_m),
            ("structures.wt_span_m", s.wt_span_m),
        ] {
            positive_f32(field, v)?;
        }
        if s.floors_max < s.floors_min || s.building_max_m < s.building_min_m {
            return Err(invalid("structures.floors_max", "the maximum storeys and side must not be under the minimum".into()));
        }
        if s.test_row.iter().any(|v| !(0.0..=1.0).contains(v)) {
            return Err(invalid("structures.test_row", "is a share of the map: both in 0..=1".into()));
        }
        let c = &self.collapse;
        for (field, v) in [
            ("collapse.struct_settle", c.struct_settle),
            ("collapse.rubble_tile_m", c.rubble_tile_m),
            ("collapse.statics_tip", c.statics_tip),
            ("collapse.edit_cap_ms", c.edit_cap_ms),
            ("collapse.break_v", c.break_v),
            ("collapse.collapse_chunk", c.collapse_chunk),
            ("collapse.max_life_s", c.max_life_s),
            ("collapse.hold_wait_s", c.hold_wait_s),
        ] {
            positive_f32(field, v)?;
        }
        if c.max_jobs == 0 || c.max_copies == 0 || c.max_boxes == 0 || c.set_down_samples == 0 {
            return Err(invalid("collapse.max_jobs", "max_jobs, max_copies, max_boxes and set_down_samples must be 1 or more".into()));
        }
        if !(1..=c.break_side_max).contains(&c.break_side_min) {
            return Err(invalid("collapse.break_side_min", "must be 1 or more and not over break_side_max".into()));
        }
        let p = &self.physics;
        for (field, v) in [("physics.gravity", p.gravity), ("physics.kg_per_weight", p.kg_per_weight), ("physics.wild_v", p.wild_v)] {
            positive_f32(field, v)?;
        }
        if p.tile_vox <= 0 || p.tile_vox % BRICK as i32 != 0 {
            return Err(invalid("physics.tile_vox", format!("must be a positive multiple of {BRICK} (whole cells)")));
        }
        if p.max_steps == 0 || p.tile_per_frame == 0 || p.tile_max_live == 0 {
            return Err(invalid("physics.max_steps", "max_steps, tile_per_frame and tile_max_live must be 1 or more".into()));
        }
        Ok(())
    }

    /// The world, the generator and the materials.
    fn validate_world(&self) -> Result<(), ConfigError> {
        positive_f32("world.voxel_m", self.world.voxel_m)?;
        positive_f32("world.height_m", self.world.height_m)?;
        positive_u32("world.brick_capacity", self.world.brick_capacity)?;
        if self.world.skip_boxes_per_commit == 0 {
            return Err(invalid("world.skip_boxes_per_commit", "must be 1 or more, or the skip distances never heal".into()));
        }
        if self.relief.map_size_m < 32 {
            return Err(invalid("relief.map_size_m", format!("{} m is smaller than 32", self.relief.map_size_m)));
        }
        let dims = self.world.dims(self.relief.map_size_m);
        let whole = |m: f32, d: usize| ((m / self.world.voxel_m) - d as f32).abs() < 1e-3 && d % BRICK == 0;
        if !whole(self.relief.map_size_m as f32, dims[0]) {
            return Err(invalid("relief.map_size_m", format!("must be a whole number of {BRICK}-voxel cells")));
        }
        if !whole(self.world.height_m, dims[1]) {
            return Err(invalid("world.height_m", format!("must be a whole number of {BRICK}-voxel cells")));
        }
        if self.relief.terrace_on && self.relief.terrace_step <= 0.0 {
            return Err(invalid("relief.terrace_step", "must be more than 0 with terraces on".into()));
        }
        if !(0.0..=1.0).contains(&self.relief.river_chance) {
            return Err(invalid("relief.river_chance", format!("{} is not a chance in 0..=1", self.relief.river_chance)));
        }
        if self.columns.strata_band_m <= 0 || !(0..=self.columns.strata_band_m).contains(&self.columns.strata_red_m) {
            return Err(invalid("columns.strata_red_m", "must be within a strata band of more than 0 m".into()));
        }
        let table = MaterialTable::new(&self.material).map_err(|e| invalid("material", e))?;
        GroundIds::resolve(&table).map_err(|e| invalid("material", e))?;
        Ok(())
    }

    /// The renderer and the camera.
    fn validate_view(&self) -> Result<(), ConfigError> {
        let r = &self.render;
        if r.atlas_bricks_xy.contains(&0) {
            return Err(invalid("render.atlas_bricks_xy", "must be more than 0 on both axes".into()));
        }
        positive_u32("render.max_cell_steps", r.max_cell_steps)?;
        if !(r.sun_dir.iter().all(|v| v.is_finite()) && r.sun_dir[1] > 0.0) {
            return Err(invalid("render.sun_dir", format!("{:?} must point up, towards the sun", r.sun_dir)));
        }
        for (field, v) in [("render.ambient", r.ambient), ("render.water_clear", r.water_clear)] {
            if !(0.0..=1.0).contains(&v) {
                return Err(invalid(field, format!("{v} is not a share in 0..=1")));
            }
        }
        let follow = r.fog_start_m == 0.0 && r.fog_end_m == 0.0;
        if !(follow || (r.fog_start_m >= 0.0 && r.fog_end_m > r.fog_start_m)) {
            return Err(invalid("render.fog_end_m", "must be beyond render.fog_start_m (or both 0: the fog follows the camera)".into()));
        }
        if !(r.shadow_map_px >= 256 && r.shadow_first_m > 0.0 && r.shadow_max_m > r.shadow_first_m) {
            return Err(invalid("render.shadow_max_m", "the shadow map needs 256 px or more and shadow_max_m beyond shadow_first_m > 0".into()));
        }
        if !(r.fog_near_k > 0.0 && r.fog_far_k > r.fog_near_k) {
            return Err(invalid("render.fog_far_k", "must be beyond render.fog_near_k, both above 0".into()));
        }
        let c = &self.camera;
        if !(c.fov_deg > 0.0 && c.fov_deg < 180.0) {
            return Err(invalid("camera.fov_deg", format!("{} is not in (0, 180)", c.fov_deg)));
        }
        if !(c.dist_min_m > 0.0 && c.dist_max_m > c.dist_min_m) {
            return Err(invalid("camera.dist_max_m", "must be beyond camera.dist_min_m, both more than 0".into()));
        }
        if c.start_focus.iter().any(|v| !(0.0..=1.0).contains(v)) {
            return Err(invalid("camera.start_focus", "is a share of the map: both in 0..=1".into()));
        }
        positive_f32("camera.follow_rate", c.follow_rate)?;
        positive_f32("camera.turn_ease", c.turn_ease)?;
        self.pixel_units.check().map_err(|e| invalid("pixel_units", e))?;
        self.lens.check().map_err(|e| invalid("lens", e))?;
        Ok(())
    }

    /// The tank, its gun and its rounds.
    fn validate_tank(&self) -> Result<(), ConfigError> {
        let t = &self.tank;
        for (field, v) in [
            ("tank.speed_m_s", t.speed_m_s),
            ("tank.march_m_s", t.march_m_s),
            ("tank.reverse_m_s", t.reverse_m_s),
            ("tank.accel_m_s2", t.accel_m_s2),
            ("tank.turn_deg_s", t.turn_deg_s),
            ("tank.half_width_m", t.half_width_m),
            ("tank.half_length_m", t.half_length_m),
            ("tank.step_max_m", t.step_max_m),
            ("tank.slope_span_m", t.slope_span_m),
            ("tank.deep_water_m", t.deep_water_m),
            ("tank.turret_deg_s", t.turret_deg_s),
            ("tank.spawn_ring_m", t.spawn_ring_m),
        ] {
            positive_f32(field, v)?;
        }
        let most = crate::systems::tank::MAX_FOOT_POINTS;
        if t.points_across < 2 || t.points_along < 2 || t.points_across * t.points_along > most {
            return Err(invalid("tank.points_across", format!("the footprint needs 2 points or more each way, {most} at most in all")));
        }
        if t.ford_depth_m >= t.deep_water_m {
            return Err(invalid("tank.ford_depth_m", "must be shallower than tank.deep_water_m".into()));
        }
        if t.spawn_at.iter().any(|v| !(0.0..=1.0).contains(v)) {
            return Err(invalid("tank.spawn_at", "is a share of the map: both in 0..=1".into()));
        }
        let g = &self.gun;
        for (field, v) in [
            ("gun.reload_s", g.reload_s),
            ("gun.damage", g.damage),
            ("gun.blast_m", g.blast_m),
            ("gun.range_m", g.range_m),
            ("gun.shell_speed", g.shell_speed),
            ("gun.substep_m", g.substep_m),
            ("gun.aim_time_s", g.aim_time_s),
            ("gun.spread_long", g.spread_long),
            ("gun.ap_falloff_m", g.ap_falloff_m),
        ] {
            positive_f32(field, v)?;
        }
        if !(g.min_range_m >= 0.0 && g.min_range_m < g.range_m) {
            return Err(invalid("gun.min_range_m", "must be 0 or more and short of gun.range_m".into()));
        }
        if g.line_points < 2 {
            return Err(invalid("gun.line_points", "the line of fire needs at least 2 points".into()));
        }
        if self.shell.is_empty() {
            return Err(invalid("shell", "the gun needs at least one kind of round".into()));
        }
        let share: f32 = self.shell.iter().map(|s| s.rack_share).sum();
        if self.shell.iter().any(|s| s.rack_share < 0.0) || share > 1.0 + 1e-4 {
            return Err(invalid("shell", format!("the rack shares add up to {share}, more than 1 or one under 0")));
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

    /// The shipped data/, the rules the config fills in.
    fn data() -> crate::content::data::Content {
        crate::content::data::load(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("data")).expect("data/ loads").0
    }

    fn shipped() -> GameConfig {
        GameConfig::from_toml_str(SHIPPED, "config/game.toml", &data()).expect("the shipped config is valid")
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
        cfg.overlay.color[2] = 1.5;
        assert_eq!(field_of(cfg.validate().unwrap_err()), "overlay.color");
    }

    #[test]
    fn a_map_that_is_not_whole_cells_is_refused() {
        let mut cfg = shipped();
        cfg.relief.map_size_m = 193; // 772 voxels: not a whole number of 8-voxel cells
        assert_eq!(field_of(cfg.validate().unwrap_err()), "relief.map_size_m");
    }

    #[test]
    fn a_missing_ground_material_is_refused_naming_it() {
        let mut cfg = shipped();
        cfg.material.retain(|m| m.name != "WATER");
        match cfg.validate().unwrap_err() {
            ConfigError::Invalid { field, reason } => {
                assert_eq!(field, "material");
                assert!(reason.contains("WATER"), "{reason}");
            }
            other => panic!("expected an invalid field, got {other}"),
        }
    }

    #[test]
    fn a_camera_whose_far_limit_is_not_beyond_the_near_is_refused() {
        let mut cfg = shipped();
        cfg.camera.dist_max_m = cfg.camera.dist_min_m;
        assert_eq!(field_of(cfg.validate().unwrap_err()), "camera.dist_max_m");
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
    fn a_sun_under_the_horizon_is_refused() {
        let mut cfg = shipped();
        cfg.render.sun_dir = [0.3, -0.8, 0.2];
        assert_eq!(field_of(cfg.validate().unwrap_err()), "render.sun_dir");
    }

    #[test]
    fn a_shadow_map_too_small_or_cascades_out_of_order_are_refused() {
        let mut cfg = shipped();
        cfg.render.shadow_map_px = 128;
        assert_eq!(field_of(cfg.validate().unwrap_err()), "render.shadow_max_m");
        let mut cfg = shipped();
        cfg.render.shadow_max_m = cfg.render.shadow_first_m;
        assert_eq!(field_of(cfg.validate().unwrap_err()), "render.shadow_max_m");
        let mut cfg = shipped();
        cfg.render.shadow_first_m = 0.0;
        assert_eq!(field_of(cfg.validate().unwrap_err()), "render.shadow_max_m");
    }

    #[test]
    fn an_unknown_key_is_a_parse_error_that_names_it() {
        let text = SHIPPED.replace("vsync = false", "vsync = false\nvsinc = true");
        match GameConfig::from_toml_str(&text, "test", &data()).unwrap_err() {
            ConfigError::Parse { message, .. } => assert!(message.contains("vsinc"), "{message}"),
            other => panic!("expected a parse error, got {other}"),
        }
    }

    #[test]
    fn a_missing_key_is_a_parse_error_that_names_it() {
        let text = SHIPPED.replace("fixed_hz", "# fixed_hz");
        match GameConfig::from_toml_str(&text, "test", &data()).unwrap_err() {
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
