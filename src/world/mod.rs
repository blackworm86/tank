//! The world layer (mondo): the voxel world, the map generator, the ground heights.
//!
//! P1 (production/porting-plan.md): at startup the map is generated from the seed by the JS prototype's rules
//! ([`relief`] and [`columns`], ported at commit 2d9cd4d) into a brickmap ([`brickmap`]), rewritten from the voxel
//! spike's design (ADR-0001, Decision 4). The presentation layer draws it; the systems of later phases read it.

pub mod basins;
pub mod biome;
pub mod bocage;
pub mod urban;
pub mod brickmap;
pub mod bridges;
pub mod checks;
pub mod drain;
pub mod elements;
pub mod collapse;
pub mod columns;
pub mod damage;
pub mod decor;
pub mod fine;
pub mod flood;
pub mod geography;
pub mod gis;
pub mod hydro;
pub mod house;
pub mod kit;
pub mod lots;
pub mod layout;
pub mod materials;
pub mod plot;
pub mod noise;
pub mod quality;
pub mod relief;
pub mod roads;
pub mod scorch;
pub mod settle;
pub mod settlements;
pub mod modular;
pub mod desert;
pub mod mountain;
pub mod sites;
pub mod statics;
pub mod storeys;
pub mod structures;
pub mod tacmap;
pub mod trees;

use std::{
    sync::{Arc, Mutex, mpsc},
    time::Instant,
};

use bevy::{
    ecs::{
        error::{FallbackErrorHandler, ignore},
        schedule::ScheduleLabel,
    },
    prelude::*,
};
use serde::Deserialize;

use crate::{config::GameConfig, core::GameSeed};
use brickmap::{BrickmapStats, VoxelWorld};
use collapse::Zone;
use damage::DamageProps;
use geography::MapPick;
use materials::{GroundIds, MaterialTable};

/// The world's size and budget, from `[world]` in config/game.toml (the map's side is `[relief] map_size_m`).
#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct WorldCfg {
    /// Voxel side, metres.
    pub voxel_m: f32,
    /// Height of the world, metres.
    pub height_m: f32,
    /// The most bricks the store may ever hold (km-1: 2 GiB, the director's cap for maps up to 1 km a side).
    pub brick_capacity: u32,
    /// km-1: once the map is made, the store holds at most the bricks it uses plus this share of them (at least
    /// `brick_margin_min`) for those the shots and collapses break open; the GPU atlas is that size, not the cap's.
    pub brick_margin: f64,
    /// See `brick_margin`.
    pub brick_margin_min: u32,
    /// Queued boxes of skip distances recomputed per simulation step after the shots (the spike's S4.5).
    pub skip_boxes_per_commit: usize,
    /// km-2: a map at least this many metres a side is made in the background, with the loading screen, while the
    /// window keeps drawing (the director: "c"); a smaller one in the first frame, as before.
    pub background_from_m: u32,
}

impl WorldCfg {
    /// The world's size in voxels for a map `side_m` metres square.
    ///
    /// ```
    /// use rustline::world::WorldCfg;
    /// let w = WorldCfg { voxel_m: 0.25, height_m: 48.0, brick_capacity: 1, brick_margin: 0.25, brick_margin_min: 1, skip_boxes_per_commit: 1, background_from_m: 400 };
    /// assert_eq!(w.dims(192), [768, 192, 768]);
    /// ```
    pub fn dims(&self, side_m: u32) -> [usize; 3] {
        let side = (side_m as f32 / self.voxel_m).round() as usize;
        [side, (self.height_m / self.voxel_m).round() as usize, side]
    }
}

/// The ground at a point: its height under any water and the water's depth, metres.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GroundSample {
    /// Height of the ground (under the water), metres.
    pub ground_m: f32,
    /// Depth of the water over it, metres (0 on dry ground).
    pub water_m: f32,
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
    /// Integrity and armour of the materials, for the shots.
    pub props: DamageProps,
    /// The buildings' zones, test row first (P3): the collapse solver's areas.
    pub zones: Vec<Zone>,
    /// The test structures that found no place (should stay empty).
    pub missing: Vec<&'static str>,
    /// The seed the map was made from.
    pub seed: u32,
    /// Milliseconds the generation took.
    pub gen_ms: f64,
}

impl VoxelMap {
    /// Surface height in metres under (x, z) metres: the top of the voxel column there, water included, clamped to
    /// the map (js/world.js hAt with waterLevelAt: where a round lands, where the camera rides).
    pub fn height_at(&self, x: f32, z: f32) -> f32 {
        let [nx, _, nz] = self.world.dims();
        let ix = ((x / self.voxel_m) as isize).clamp(0, nx as isize - 1) as usize;
        let iz = ((z / self.voxel_m) as isize).clamp(0, nz as isize - 1) as usize;
        f32::from(self.world.heights()[ix + nx * iz]) * self.voxel_m
    }

    /// Column (ix, iz) in voxels: the top of its ground under any water, and the top of the column (both voxel
    /// counts, top + 1). The two differ by the water's depth.
    pub fn column(&self, ix: usize, iz: usize) -> (u16, u16) {
        let [nx, _, _] = self.world.dims();
        let top = self.world.heights()[ix + nx * iz];
        let mut ground = top;
        while ground > 0 && self.world.get(ix as i32, i32::from(ground) - 1, iz as i32).0 == self.ids.water {
            ground -= 1;
        }
        (ground, top)
    }

    /// The ground under (x, z) metres, bilinear between the columns' centres: the height of the ground under any
    /// water and the water's depth, in metres. `None` off the map.
    ///
    /// The JS rides a 1 m height map smoothed at its corners (js/world.js smoothH); at 25 cm the columns already
    /// follow the land, and the blend between their centres turns their steps into the slope a hull rides.
    pub fn ground_at(&self, x: f32, z: f32) -> Option<GroundSample> {
        let side = self.side_m();
        if !(0.0..=side).contains(&x) || !(0.0..=side).contains(&z) {
            return None;
        }
        let [nx, _, nz] = self.world.dims();
        let fx = (x / self.voxel_m - 0.5).clamp(0.0, (nx - 1) as f32);
        let fz = (z / self.voxel_m - 0.5).clamp(0.0, (nz - 1) as f32);
        let (x0, z0) = (fx.floor() as usize, fz.floor() as usize);
        let (x1, z1) = ((x0 + 1).min(nx - 1), (z0 + 1).min(nz - 1));
        let (tx, tz) = (fx - x0 as f32, fz - z0 as f32);
        let mut ground = 0.0;
        let mut water = 0.0;
        for (ix, iz, w) in [(x0, z0, (1.0 - tx) * (1.0 - tz)), (x1, z0, tx * (1.0 - tz)), (x0, z1, (1.0 - tx) * tz), (x1, z1, tx * tz)] {
            let (g, top) = self.column(ix, iz);
            ground += w * f32::from(g);
            water += w * f32::from(top - g);
        }
        Some(GroundSample { ground_m: ground * self.voxel_m, water_m: water * self.voxel_m })
    }

    /// The map's side in metres.
    pub fn side_m(&self) -> f32 {
        self.world.dims()[0] as f32 * self.voxel_m
    }

    /// One line with what was generated, for the console.
    pub fn summary_line(&self) -> String {
        let s: BrickmapStats = self.world.stats();
        format!(
            "rustline mondo: seme {}, {:?} voxel, {} edifici, {} celle ({} vuote, {} uniformi, {} mattoni), {:.1} MiB, generato in {:.0} ms",
            self.seed,
            self.world.dims(),
            self.zones.len(),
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
    generate_map_with(cfg, seed, &MapPick::test()).map(|(map, _)| map)
}

/// What the generator made besides the voxels (porting phase 9): what the map is and its land on the 1 m grid, for
/// the steps and the systems that read the map's plan (the sites, the roads, the trees, the SITREP).
#[derive(Resource, Clone, Debug)]
pub struct MapLand {
    /// The land on its 1 m grid, with the map's spec and frame.
    pub land: relief::Relief,
    /// What the drainage did (T1 phase 3; zero on the P1 test map).
    pub drain: drain::DrainStats,
    /// What the choice of the sites' places did (T1 phase 5, T6; zero on the P1 test map).
    pub places: sites::PlaceStats,
    /// What the hollows step did (zero on the P1 test map).
    pub basins: basins::BasinStats,
    /// The map's sites (phase 9c; none on the P1 test map).
    pub sites: Vec<plot::Site>,
    /// The buildings soldiers can enter (phase 9c).
    pub buildings: Vec<plot::Building>,
    /// What the layout made (phase 9c).
    pub made: kit::Made,
    /// The roads and their fords (phase 9d).
    pub roads: roads::Roads,
    /// The trees' cells (phase 9d).
    pub trees: Vec<[i32; 2]>,
    /// The bushes' cells ([`crate::systems::bushes`]): they hide men, a hull crushes them.
    pub bushes: Vec<[i32; 2]>,
    /// The props (phase 9e): barrels, pumps, lamps, signs, wells.
    pub props: Vec<plot::Prop>,
    /// The wires between the power poles and the pylons (phase 9e).
    pub wires: Vec<plot::Wire>,
    /// The old raider wall on the main road and the first patrol's place beyond it (js `sites.firstWall`); none on
    /// the test map, a short road or the last sector.
    pub first_wall: Option<sites::FirstWall>,
    /// The wrecks to strip for scrap, metres (js `sites.wrecks`).
    pub wrecks: Vec<[f32; 2]>,
    /// The yards of the Horde's depots, metres: where its stores stand, to take or to blow up
    /// (design/ia-generale.md §4).
    pub depots: Vec<[f32; 2]>,
    /// «Gola e diga» (design/montagna.md M7): the dam's ledge, gate and the camp under it; none elsewhere.
    pub dam: Option<mountain::DamMark>,
    /// S6: the rockslides marked on a mountain's slopes (none elsewhere).
    pub slides: Vec<mountain::SlideMark>,
    /// «Oasi» (design/deserto.md): the trees that are date palms, a part of `trees` (none elsewhere).
    pub palms: Vec<[i32; 2]>,
    /// D5: the marked minefields (none but in the oasis).
    pub minefields: Vec<desert::MineField>,
    /// The raiders' ambush posts the stage marks (C-S4, design/campagna.md): where (x, z) and the bearing to what
    /// each watches (radians, 0 toward +z).
    pub ambushes: Vec<[f32; 3]>,
    /// The bridges over the river (rule B8 reopened, map redesign phase 1).
    pub bridges: Vec<bridges::Bridge>,
    /// Phase 2: the lot grid and the blocks' lots (src/world/lots.rs); None in the city.
    pub lots: Option<lots::Lots>,
    /// T8 (phase 9): each levelled footprint, with how far it cut into the land and stood over it.
    pub founds: Vec<plot::Found>,
    /// T8 (phase 9): the closed hollows the foundations left, those still closed after the fill on open ground,
    /// and those left under works (a floor or a road a few centimetres into the land).
    pub found_hollows: [u32; 3],
    /// T9 (phase 10): the ruined houses by the event behind their damage: shelled, burnt out, fallen in, abandoned.
    pub ruin_events: [u32; 4],
    /// T4 (road revision): the villages' lots, their streets round them.
    pub village_lots: Vec<lots::Rect>,
    /// The lone ruins' footprints (corner and far corner, metres): in the open, off the lots (js `scatterRuins`).
    pub lone_ruins: Vec<lots::Rect>,
    /// The groups of cover in the open ground, each its middle, metres ([`crate::world::kit::cover_clusters`]).
    pub cover: Vec<[i32; 2]>,
    /// The wheat fields' 1 m cells, `n` × `n` row by row (the countryside's «Bocage» stages; empty elsewhere): the
    /// decor grows standing wheat on them (decor.rs [`decor::wheat`]).
    pub wheat: Vec<bool>,
}

impl MapLand {
    /// One line with what the map is, for the console.
    pub fn summary_line(&self) -> String {
        format!(
            "rustline mappa: {}, {} m, {} laghi, fiume {}, {} stagni e laghi pieni, {} buche colmate, {} siti, {} luoghi, {} rovine, {} zone industriali, {} tralicci, {} edifici abitabili, {} tratti di strada ({} m, {} celle di guado), {} distributori, {} ricci, {} gruppi di ripari, {} pali, {} alberi",
            self.land.spec.line(),
            self.land.n,
            self.land.lakes.len(),
            if self.land.river.is_empty() { "no" } else { "sì" },
            self.basins.ponds,
            self.basins.pits,
            self.sites.len(),
            self.made.places,
            self.made.ruins,
            self.made.industry,
            self.made.pylons,
            self.buildings.len(),
            self.roads.paths.len(),
            self.roads.main.len(),
            self.roads.ford_cells,
            self.made.stations,
            self.made.traps,
            self.made.cover,
            self.made.poles,
            self.trees.len()
        )
    }
}

/// Generates the map of a seed and a pick ([`geography::MapPick`]): the P1 test map as [`generate_map`] makes it, or
/// a map by the JS's rules with its biome, geographies and shape (porting phase 9). Errors name what failed.
pub fn generate_map_with(cfg: &GameConfig, seed: u32, pick: &MapPick) -> Result<(VoxelMap, MapLand), String> {
    generate_map_staged(cfg, seed, pick, &mut |_| {})
}

/// The map of a run: the pack's when `--gis` gave one ([`gis::generate`]), else the generator's for the pick.
pub fn make_map(cfg: &GameConfig, seed: u32, pick: &MapPick, pack: Option<&gis::GisPack>, stage: &mut dyn FnMut(usize)) -> Result<(VoxelMap, MapLand), String> {
    match pack {
        Some(p) => gis::generate(cfg, p, seed, stage),
        None => generate_map_staged(cfg, seed, pick, stage),
    }
}

/// The stages of making a map, in order, as the loading screen names them, and each one's share of the time (a
/// 1 km city's, km-2's measures). The last one is [`MapReady`]: what stands on the map spawned, in the main thread.
pub const GEN_STAGES: [(&str, f32); 8] = [
    ("Rilievo ed erosione", 0.08),
    ("Siti e strade", 0.005),
    ("Conche e laghi", 0.015),
    ("Pianta degli edifici", 0.13),
    ("Colonne di terreno", 0.12),
    ("Edifici", 0.18),
    ("Rifinitura", 0.03),
    ("Preparazione del campo", 0.44),
];

/// [`generate_map_with`], telling `stage(k)` as stage `k` of [`GEN_STAGES`] begins.
pub fn generate_map_staged(cfg: &GameConfig, seed: u32, pick: &MapPick, stage: &mut dyn FnMut(usize)) -> Result<(VoxelMap, MapLand), String> {
    let t0 = Instant::now();
    stage(0);
    let mut materials = MaterialTable::new(&cfg.material)?;
    let ids = GroundIds::resolve(&materials)?;
    pick.check(&cfg.map)?;
    let mut land = relief::generate_with(&cfg.relief, seed, pick, &cfg.map);
    // T1 phase 3: the natural land's closed hollows drain or become declared ponds, before any place or road
    let drained = if pick.is_test() { drain::DrainStats::default() } else { drain::drain(&mut land, &cfg.map) };
    // phase 9b: the biome tints the ground and the water, and adds its grass patches and muddy beds
    let bground = match &land.spec.biome {
        Some(b) => Some(biome::tint(&mut materials, ids, b)?),
        None => None,
    };
    // phase 9c: the sites and their pads before the hollows fill, the buildings' plan after (it levels their ground)
    let wl = cfg.relief.water_level_m;
    stage(1);
    // T1 phase 5: the places, by their score and their veto (T6, T8)
    let (sites, places) = if pick.is_test() { (Vec::new(), sites::PlaceStats::default()) } else { layout::place_sites(&mut land, &cfg.build, &cfg.map, seed, wl, pick.camps, pick.sector.as_ref()) };
    let dims = cfg.world.dims(land.n as u32);
    let fine_f = (1.0 / cfg.world.voxel_m).round() as i32;
    // phase 9d: the roads and their fords after the sites, before the hollows (which leave roads and pads dry)
    let mut roads = if pick.is_test() { roads::Roads::default() } else { roads::lay(&mut land, &sites, &cfg.build, dims[1] as f32 / fine_f as f32) };
    stage(2);
    let basins = if pick.is_test() {
        basins::BasinStats::default()
    } else {
        let dry = roads::keep_dry(land.n, &roads, &sites);
        basins::fill(&mut land, &cfg.map, &dry)
    };
    stage(3);
    let plan = if pick.is_test() {
        layout::Plan::default()
    } else {
        layout::plan(&mut land, &cfg.build, seed, sites, &roads, dims[1] as i32 / fine_f, fine_f, wl, pick.sector.as_ref())
    };
    // the bridges laid their roads again up to their decks in the plan: the map's road mask is the plan's; the
    // crossings no bridge fitted stay fords, declared (T5)
    if plan.road.len() == roads.mask.len() {
        roads.mask.clone_from(&plan.road);
    }
    let ln = land.n;
    let on_bridge = |i: usize| {
        let q = [(i % ln) as f32 + 0.5, (i / ln) as f32 + 0.5];
        plan.bridges.iter().any(|br| {
            let ab = [br.b[0] - br.a[0], br.b[1] - br.a[1]];
            let t = (((q[0] - br.a[0]) * ab[0] + (q[1] - br.a[1]) * ab[1]) / (ab[0] * ab[0] + ab[1] * ab[1]).max(1e-6)).clamp(0.0, 1.0);
            (q[0] - br.a[0] - ab[0] * t).hypot(q[1] - br.a[1] - ab[1] * t) <= br.half_w + 1.0
        })
    };
    roads.unbridged(&mut land, &plan.unbridged, &cfg.build, &on_bridge);
    // after every cut and fill: no water stands over its lowest bank (a still pond sinks whole to it; beside running
    // water a cut bank is raised, a ford's ramp under the surface goes under water)
    if !pick.is_test() {
        let n = land.n;
        let ford = roads.ford_ways(n, cfg.build.road_span_straight as f32, cfg.build.road_feather_max as f32);
        let walled = land.walled();
        basins::hold(&mut land.wt, &mut land.hf, &land.wriv, n, &ford, &walled);
        roads.refit_fords(&land);
    }
    // phase 9e (B6): each building's shade of its material, a material of its own before the kinds are read
    let fine_ids = fine::FineIds::resolve(&materials)?;
    let shades = layout::shades(&mut materials, &plan, &fine_ids)?;
    stage(4);
    let mut world = columns::build(&land, &cfg.columns, ids, dims, cfg.world.voxel_m, cfg.world.brick_capacity, bground)
        .map_err(|e| e.to_string())?;
    // P3: the buildings, then the world is committed whole and every change after is logged for the collapses.
    world.set_kinds(materials.kinds(ids.water));
    let built_ids = structures::BuiltIds::resolve(&materials)?;
    stage(5);
    // The P3 test row and box buildings stand on the test map; the big maps' buildings are their layouts' (phase 9c).
    let built = if pick.is_test() {
        structures::build(&mut world, ids, built_ids, &cfg.structures, cfg.world.voxel_m, cfg.relief.water_level_m as f32, seed)
            .map_err(|e| e.to_string())?
    } else {
        let look = layout::RoadLook::resolve(&materials, &roads.lines, cfg.build.road_wear)?;
        let zones = layout::stamp(&mut world, &plan, ids, &look, &fine_ids, &shades, fine_f).map_err(|e| e.to_string())?;
        structures::Built { zones, ..Default::default() }
    };
    stage(6);
    // the cells written compacted; heights and skip distances from scratch below
    world.settle();
    world.rebuild();
    // km-1: the store and the atlas as large as the map, with room for what the fight breaks open
    world.fit_capacity(cfg.world.brick_margin, cfg.world.brick_margin_min);
    world.set_tracking(true);
    let props = DamageProps::new(&materials);
    let map = VoxelMap {
        world,
        voxel_m: cfg.world.voxel_m,
        materials,
        ids,
        props,
        zones: built.zones,
        missing: built.missing,
        seed,
        gen_ms: t0.elapsed().as_secs_f64() * 1000.0,
    };
    Ok((map, MapLand { land, drain: drained, places, basins, sites: plan.sites, buildings: plan.buildings, made: plan.made, roads, trees: plan.trees, bushes: plan.bushes, props: plan.props, wires: plan.wires, first_wall: plan.first_wall, wrecks: plan.wrecks, depots: plan.depots, dam: None, slides: Vec::new(), palms: Vec::new(), minefields: Vec::new(), ambushes: Vec::new(), bridges: plan.bridges, lots: plan.lots, founds: plan.founds, found_hollows: plan.hollows, ruin_events: plan.ruin_events, village_lots: plan.village_lots, lone_ruins: plan.lone_ruins, cover: plan.cover, wheat: Vec::new() }))
}

/// Fills `out`, `width` cells a row, the rows shared out among the cores (km-2): `f(z, row)` writes row `z`. Each row
/// is worked out alone, so the result is the same on any machine.
pub(crate) fn par_rows<T: Send>(out: &mut [T], width: usize, f: impl Fn(usize, &mut [T]) + Sync) {
    let rows = out.len() / width.max(1);
    let threads = std::thread::available_parallelism().map_or(1, std::num::NonZero::get);
    // a few chunks a core, so the costly rows (a river's) do not hold one core up
    let per = rows.div_ceil(threads * 4).max(1);
    let f = &f;
    std::thread::scope(|sc| {
        for (k, chunk) in out.chunks_mut(per * width).enumerate() {
            sc.spawn(move || {
                for (j, row) in chunk.chunks_mut(width).enumerate() {
                    f(k * per + j, row);
                }
            });
        }
    });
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
    /// The voxel edits of the step are committed (FixedUpdate, after the systems that dig).
    Commit,
}

/// The world layer: generates the map at startup and inserts [`VoxelMap`]; each fixed step it commits the voxel edits
/// and heals the queued skip distances.
///
/// ```
/// let mut app = bevy::prelude::App::new();
/// app.add_plugins(rustline::world::WorldPlugin);
/// ```
pub struct WorldPlugin;

impl Plugin for WorldPlugin {
    fn build(&self, app: &mut App) {
        app.init_schedule(MapReady)
            .add_systems(Startup, generate_at_startup.in_set(WorldSet::Generate))
            .add_systems(First, poll_generation.run_if(resource_exists::<Generating>))
            .add_systems(FixedUpdate, commit_edits.in_set(WorldSet::Commit).run_if(resource_exists::<VoxelMap>))
            .add_systems(Update, warn_full_store.run_if(resource_exists::<VoxelMap>));
    }
}

/// km-1: a warning the first time the brick store is full (the fight broke open more than the margin), with the
/// voxels that did not change; the dev overlay keeps the count.
fn warn_full_store(map: Res<VoxelMap>, mut told: Local<bool>) {
    let lost = map.world.lost_to_full();
    if lost > 0 && !*told {
        *told = true;
        warn!(
            "brick store full ({} bricks, [world] brick_margin): {lost} voxels did not change",
            map.world.capacity()
        );
    }
}

/// The map this run plays on (porting phase 9): inserted from the command line's picks; without it the P1 test map.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct MapChoice(pub MapPick);

/// What runs once the map is made (km-2): the systems that spawn what stands on it (its view, its props, the tank).
/// In the first frame for a small map; for a big one in the frame its background generation ends.
#[derive(ScheduleLabel, Clone, Debug, PartialEq, Eq, Hash)]
pub struct MapReady;

/// How far a background generation is: the stage under way ([`GEN_STAGES`]) and when it began.
#[derive(Clone, Debug)]
pub struct GenProgress {
    /// The stage under way.
    pub stage: usize,
    /// When the generation began.
    pub started: Instant,
}

impl GenProgress {
    /// The share done, 0-1: the stages before this one, by their share of the time.
    pub fn done(&self) -> f32 {
        GEN_STAGES[..self.stage.min(GEN_STAGES.len())].iter().map(|s| s.1).sum::<f32>().min(1.0)
    }
}

/// A map being made in the background (km-2): its progress, and where the map comes when it is done. While it
/// lasts the systems that need the map skip their frames ([`FallbackErrorHandler`] set to ignore), and the loading
/// screen shows the stages.
#[derive(Resource)]
pub struct Generating {
    /// The progress, written by the generating thread.
    pub progress: Arc<Mutex<GenProgress>>,
    done: Mutex<mpsc::Receiver<Result<(VoxelMap, MapLand), String>>>,
    handler: Option<FallbackErrorHandler>,
    /// The map made, held one frame so the screen shows the last stage before [`MapReady`] takes the main thread.
    made: Option<Result<(VoxelMap, MapLand), String>>,
}

impl Generating {
    /// The progress as it is now.
    pub fn now(&self) -> GenProgress {
        self.progress.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone()
    }
}

/// Startup: the map of this run's seed (and of its pick, [`MapChoice`]). A map smaller than `[world]
/// background_from_m` is made here and [`MapReady`] runs at once; a bigger one is made on a thread of its own while
/// the window draws the loading screen ([`poll_generation`] takes it when done).
fn generate_at_startup(world: &mut World) {
    let cfg = world.resource::<GameConfig>().clone();
    let seed = map_seed(world.resource::<GameSeed>().0);
    let pick = world.get_resource::<MapChoice>().map(|c| c.0.clone()).unwrap_or_default();
    let gis = world.get_resource::<gis::GisMap>().map(|g| g.0.clone());
    if let Some(mc) = world.get_resource::<modular::ModuleMap>().map(|m| m.0.clone()) {
        // a stage of modules (--moduli): made here, it is small enough
        let made = modular::generate(&cfg, &mc, seed, &mut |_| {});
        map_made(world, made);
        return;
    }
    let side = pick.size_m.unwrap_or(cfg.relief.map_size_m);
    if side < cfg.world.background_from_m {
        let made = make_map(&cfg, seed, &pick, gis.as_deref(), &mut |_| {});
        map_made(world, made);
        return;
    }
    let progress = Arc::new(Mutex::new(GenProgress { stage: 0, started: Instant::now() }));
    let (tx, rx) = mpsc::channel();
    let p = progress.clone();
    std::thread::spawn(move || {
        let made = make_map(&cfg, seed, &pick, gis.as_deref(), &mut |k| {
            p.lock().unwrap_or_else(std::sync::PoisonError::into_inner).stage = k;
        });
        let _ = tx.send(made);
    });
    let handler = world.remove_resource::<FallbackErrorHandler>();
    world.insert_resource(FallbackErrorHandler(ignore));
    world.insert_resource(Generating { progress, done: Mutex::new(rx), handler, made: None });
}

/// Each frame while a map is made in the background: when it is done, it goes in as at startup and the systems
/// that need it run again as usual.
fn poll_generation(world: &mut World) {
    let mut g = world.resource_mut::<Generating>();
    if g.made.is_none() {
        let got = {
            let rx = g.done.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            match rx.try_recv() {
                Ok(made) => made,
                Err(mpsc::TryRecvError::Empty) => return,
                Err(mpsc::TryRecvError::Disconnected) => Err("the generating thread stopped".to_owned()),
            }
        };
        // the last stage on the screen this frame; the next one spawns what stands on the map
        g.progress.lock().unwrap_or_else(std::sync::PoisonError::into_inner).stage = GEN_STAGES.len() - 1;
        g.made = Some(got);
        return;
    }
    let mut g = world.remove_resource::<Generating>().expect("polled while generating");
    let made = g.made.take().expect("held a frame");
    world.remove_resource::<FallbackErrorHandler>();
    if let Some(h) = g.handler {
        world.insert_resource(h);
    }
    map_made(world, made);
}

/// The map is made: it goes in (a biome map sets the sky's colour in `[render]` first), then [`MapReady`] runs. A
/// failure ends the process at once with its reason (the values file was checked at load, so this is a full brick
/// store or a bug).
fn map_made(world: &mut World, made: Result<(VoxelMap, MapLand), String>) {
    match made {
        Ok((map, land)) => {
            println!("{}", map.summary_line());
            println!("{}", land.summary_line());
            // phase 9b: the biome's sky is the clear colour and the fog (js/biomes.js applyBiomeView), read when the
            // world's view is spawned right after
            if let Some(b) = &land.land.spec.biome {
                let mut cfg = world.resource_mut::<GameConfig>();
                cfg.render.sky_color = b.sky;
                cfg.render.fog_color = b.sky;
            }
            world.insert_resource(map);
            world.insert_resource(land);
            world.run_schedule(MapReady);
        }
        Err(e) => {
            // The process ends here, not at the frame's end: every layer's systems read the map, and in the same
            // frame they would panic on its absence and hide the reason.
            eprintln!("Rustline Commander non genera la mappa: {e}");
            std::process::exit(2);
        }
    }
}

/// Each fixed step: the edits not yet committed (the collapses', P3) and `skip_boxes_per_commit` queued boxes of skip
/// distances. A step with neither touches nothing, so the map is not flagged as changed.
fn commit_edits(cfg: Res<GameConfig>, mut map: ResMut<VoxelMap>) {
    if map.world.skip_pending() > 0 || map.world.has_dirty() {
        map.world.commit(cfg.world.skip_boxes_per_commit);
    }
}
