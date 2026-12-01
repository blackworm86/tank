//! The world layer (mondo): the voxel world, the map generator, the ground heights.
//!
//! P1 (production/porting-plan.md): at startup the map is generated from the seed by the JS prototype's rules
//! ([`relief`] and [`columns`], ported at commit 2d9cd4d) into a brickmap ([`brickmap`]), rewritten from the voxel
//! spike's design (ADR-0001, Decision 4). The presentation layer draws it; the systems of later phases read it.

pub mod brickmap;
pub mod columns;
pub mod materials;
pub mod noise;
pub mod relief;

use std::time::Instant;

use bevy::prelude::*;
use serde::Deserialize;

use crate::{config::GameConfig, core::GameSeed};
use brickmap::{BrickmapStats, VoxelWorld};
use materials::{GroundIds, MaterialTable};

/// The world's size and budget, from `[world]` in config/game.toml (the map's side is `[relief] map_size_m`).
#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct WorldCfg {
    /// Voxel side, metres.
    pub voxel_m: f32,
    /// Height of the world, metres.
    pub height_m: f32,
    /// The most bricks the store and the GPU atlas hold.
    pub brick_capacity: u32,
}

impl WorldCfg {
    /// The world's size in voxels for a map `side_m` metres square.
    ///
    /// ```
    /// use rustline::world::WorldCfg;
    /// let w = WorldCfg { voxel_m: 0.25, height_m: 48.0, brick_capacity: 1 };
    /// assert_eq!(w.dims(192), [768, 192, 768]);
    /// ```
    pub fn dims(&self, side_m: u32) -> [usize; 3] {
        let side = (side_m as f32 / self.voxel_m).round() as usize;
        [side, (self.height_m / self.voxel_m).round() as usize, side]
    }
}

/// The generated world and what it is made of: the resource every layer reads.
#[derive(Resource, Clone, Debug)]
pub struct VoxelMap {
    /// The voxels.
    pub world: VoxelWorld,
    /// Voxel side, metres.
    pub voxel_m: f32,
    /// The materials.
    pub materials: MaterialTable,
    /// The generator's materials.
    pub ids: GroundIds,
    /// The seed the map was made from.
    pub seed: u32,
    /// Milliseconds the generation took.
    pub gen_ms: f64,
}

impl VoxelMap {
    /// Ground height in metres under (x, z) metres: the top of the voxel column there, clamped to the map.
    ///
    /// Water counts as ground here (the camera rides over it); the systems that care tell them apart in P2.
    pub fn height_at(&self, x: f32, z: f32) -> f32 {
        let [nx, _, nz] = self.world.dims();
        let ix = ((x / self.voxel_m) as isize).clamp(0, nx as isize - 1) as usize;
        let iz = ((z / self.voxel_m) as isize).clamp(0, nz as isize - 1) as usize;
        f32::from(self.world.heights()[ix + nx * iz]) * self.voxel_m
    }

    /// The map's side in metres.
    pub fn side_m(&self) -> f32 {
        self.world.dims()[0] as f32 * self.voxel_m
    }

    /// One line with what was generated, for the console.
    pub fn summary_line(&self) -> String {
        let s: BrickmapStats = self.world.stats();
        format!(
            "rustline mondo: seme {}, {:?} voxel, {} celle ({} vuote, {} uniformi, {} mattoni), {:.1} MiB, generato in {:.0} ms",
            self.seed,
            self.world.dims(),
            s.cells,
            s.empty,
            s.uniform,
            s.bricks,
            s.bytes as f64 / (1024.0 * 1024.0),
            self.gen_ms
        )
    }
}

/// Generates the map of a seed: relief, then columns. Errors name what failed.
///
/// ```no_run
/// let cfg = rustline::config::GameConfig::load("config/game.toml".as_ref()).unwrap();
/// let map = rustline::world::generate_map(&cfg, 1955).unwrap();
/// println!("{}", map.summary_line());
/// ```
pub fn generate_map(cfg: &GameConfig, seed: u32) -> Result<VoxelMap, String> {
    let t0 = Instant::now();
    let materials = MaterialTable::new(&cfg.material)?;
    let ids = GroundIds::resolve(&materials)?;
    let land = relief::generate(&cfg.relief, seed);
    let dims = cfg.world.dims(cfg.relief.map_size_m);
    let world = columns::build(&land, &cfg.columns, ids, dims, cfg.world.voxel_m, cfg.world.brick_capacity)
        .map_err(|e| e.to_string())?;
    Ok(VoxelMap { world, voxel_m: cfg.world.voxel_m, materials, ids, seed, gen_ms: t0.elapsed().as_secs_f64() * 1000.0 })
}

/// The map's seed from the run's seed (the generator draws from 32 bits, as the JS does).
///
/// ```
/// assert_eq!(rustline::world::map_seed(1955), 1955);
/// ```
pub fn map_seed(run_seed: u64) -> u32 {
    (run_seed ^ (run_seed >> 32)) as u32
}

/// Ordering for the systems that need the world: they run after [`WorldSet::Generate`].
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub enum WorldSet {
    /// The map is generated (Startup).
    Generate,
}

/// The world layer: generates the map at startup and inserts [`VoxelMap`].
///
/// ```
/// let mut app = bevy::prelude::App::new();
/// app.add_plugins(rustline::world::WorldPlugin);
/// ```
pub struct WorldPlugin;

impl Plugin for WorldPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, generate_at_startup.in_set(WorldSet::Generate));
    }
}

/// Startup: the map of this run's seed. A failure ends the app with its reason (the values file was checked at load,
/// so this is a full brick store or a bug).
fn generate_at_startup(
    mut commands: Commands,
    cfg: Res<GameConfig>,
    seed: Res<GameSeed>,
    mut exit: MessageWriter<AppExit>,
) {
    match generate_map(&cfg, map_seed(seed.0)) {
        Ok(map) => {
            println!("{}", map.summary_line());
            commands.insert_resource(map);
        }
        Err(e) => {
            eprintln!("Rustline Commander non genera la mappa: {e}");
            exit.write(AppExit::error());
        }
    }
}
