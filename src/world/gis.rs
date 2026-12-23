//! A real place as a map (`--gis <pack>`): the map pack the converter writes (tools/gis-import/convert.py) turned into
//! the same land, roads, water, trees and buildings the generator makes for the big maps, then the same voxels.
//!
//! What comes from the pack: the ground per 1 m cell (`heights.f32`, rescaled into the world's height by
//! [`rescale_heights`]), the water (its cells keep the surface, the bed is carved [`apply_water`]), the roads (their
//! lines and their mask), the woods (the trees are planted in them by [`tree_cells`]) and the footprints (each
//! building is a box of the footprint's bounding box, built by the existing house rules [`house::build`]). The
//! game's sites (start, outposts, camps, the fortress) are placed and built by the existing site logic on top.
//! Everything after that (columns, stamping, settling) is the generator's own, shared with [`super::generate_map_staged`].
//!
//! Values that are tuning come from `[gis]` in config/game.toml ([`GisCfg`]).

use std::{path::Path, time::Instant};

use bevy::prelude::Resource;
use serde::Deserialize;

use super::{
    brickmap::VoxelWorld,
    columns,
    damage::DamageProps,
    fine::{self, fm},
    geography::MapPick,
    house::{self, House, Lived, Roof},
    kit::Made,
    layout::{self, Plan},
    materials::{GroundIds, MaterialTable},
    noise::hash2,
    plot::{BuildCfg, Plot, Site, SiteKind},
    relief::{self, Relief},
    roads::Roads,
    sites, MapLand, VoxelMap, basins,
};
use crate::config::GameConfig;

/// The format name the converter writes in `pack.json`.
pub const PACK_FORMAT: &str = "rustline-gis-pack/1";

/// `[gis]` of config/game.toml: how a pack becomes a map.
#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct GisCfg {
    /// The height of the lowest ground cell, metres (the land stays above the water's bed).
    pub base_m: f64,
    /// The most relief the map keeps, metres: a taller real relief is compressed to this (the world is 64 m tall and
    /// the 12-storey tower needs room over its ground).
    pub max_relief_m: f64,
    /// How deep a water cell's bed is carved under its surface, metres.
    pub water_depth_m: f64,
    /// The share of a wood's cells that hold a tree, 0 to 1.
    pub tree_density: f64,
    /// Storeys of a footprint with neither levels nor a height.
    pub default_floors: i32,
    /// A footprint narrower or shorter than this (cells) is not built.
    pub min_house_m: i32,
    /// The most of a footprint's box that may lie on a road (0 to 1): a box is a rectangle round an L or a yard, so a
    /// little road in its corners is allowed; more and the building is not built.
    pub road_share_max: f64,
}

/// `pack.json`: what the pack is (the fields the game reads; the rest is for people).
#[derive(Deserialize, Clone, Debug, PartialEq)]
pub struct PackMeta {
    /// The format name, [`PACK_FORMAT`].
    pub format: String,
    /// The pack's name.
    pub name: String,
    /// The square's side, metres (a multiple of 16, 192 to 992).
    pub side_m: usize,
    /// A cell's side, metres (1).
    pub cell_m: f64,
    /// The attributions (OSM ODbL, the terrain sources), kept with the pack.
    #[serde(default)]
    pub attributions: Vec<serde_json::Value>,
    /// Whether the game places its own sites (start, outposts, camps) on it: a real place yes, the sandbox's drawn
    /// map (tools/sandbox-map/make_pack.py) no.
    #[serde(default = "yes")]
    pub sites: bool,
    /// The biome whose ground it wears (`[biome.<id>]` of data/base/lands.toml): its grass patches over the soil and
    /// its mud under the water. `None`: bare soil, sand and rock.
    #[serde(default)]
    pub biome: Option<String>,
}

fn yes() -> bool {
    true
}

/// A building of `vectors.json`: its footprint, its bounding box `[x0, z0, x1, z1]` in metres and its height.
#[derive(Deserialize, Clone, Debug, PartialEq)]
pub struct PackBuilding {
    /// The OSM way's id.
    pub id: i64,
    /// The footprint's corners, metres (x, z).
    #[serde(default)]
    pub poly: Vec<[f64; 2]>,
    /// Its bounding box, metres: west, north, east, south.
    pub bbox: [f64; 4],
    /// `building:levels`, when tagged.
    pub levels: Option<i32>,
    /// `height` (or levels times 3 m) in metres, when tagged.
    pub height_m: Option<f64>,
    /// The building's kind (`building=*`: yes, house, commercial, ...).
    pub kind: String,
}

/// A road or waterway line of `vectors.json`.
#[derive(Deserialize, Clone, Debug, PartialEq)]
pub struct PackLine {
    /// The OSM way's id.
    pub id: i64,
    /// The highway or waterway class.
    pub kind: String,
    /// The width the mask was drawn with, metres.
    pub width_m: f64,
    /// The line's points, metres (x, z).
    pub pts: Vec<[f64; 2]>,
}

/// `vectors.json`: the buildings and the roads and waterways as lines (the masks hold the rest).
#[derive(Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Vectors {
    /// The buildings.
    #[serde(default)]
    pub buildings: Vec<PackBuilding>,
    /// The roads.
    #[serde(default)]
    pub roads: Vec<PackLine>,
    /// The waterways.
    #[serde(default)]
    pub waterways: Vec<PackLine>,
}

/// A map pack read into memory: the ground, the four masks (1 byte per cell, index `x + side * z`) and the vectors.
#[derive(Resource, Clone, Debug, PartialEq)]
pub struct GisPack {
    /// The pack's meta.
    pub meta: PackMeta,
    /// The square's side, cells.
    pub side: usize,
    /// Ground height per cell, metres above the lowest cell.
    pub heights: Vec<f32>,
    /// Water (1).
    pub water: Vec<u8>,
    /// Woods (1).
    pub wood: Vec<u8>,
    /// Roads (1).
    pub road: Vec<u8>,
    /// Buildings (1).
    pub building: Vec<u8>,
    /// The lines and the buildings.
    pub vectors: Vectors,
}

/// The game's view of a pack, passed to the app as a resource (`--gis`).
#[derive(Resource, Clone, Debug)]
pub struct GisMap(pub std::sync::Arc<GisPack>);

impl GisPack {
    /// Reads the pack in `dir`. Errors name the file and what is wrong with it.
    pub fn load(dir: &Path) -> Result<Self, String> {
        let read = |name: &str| std::fs::read(dir.join(name)).map_err(|e| format!("{}: {e}", dir.join(name).display()));
        let meta = std::fs::read_to_string(dir.join("pack.json")).map_err(|e| format!("{}/pack.json: {e}", dir.display()))?;
        let vectors = std::fs::read_to_string(dir.join("vectors.json")).map_err(|e| format!("{}/vectors.json: {e}", dir.display()))?;
        Self::parse(&meta, &read("heights.f32")?, &read("water.u8")?, &read("wood.u8")?, &read("road.u8")?, &read("building.u8")?, &vectors)
    }

    /// The pack from its parts: `pack.json`, the heights' bytes (float32 little endian), the four masks' bytes and
    /// `vectors.json`. Errors name what does not fit.
    pub fn parse(meta: &str, heights: &[u8], water: &[u8], wood: &[u8], road: &[u8], building: &[u8], vectors: &str) -> Result<Self, String> {
        let meta: PackMeta = serde_json::from_str(meta).map_err(|e| format!("pack.json: {e}"))?;
        if meta.format != PACK_FORMAT {
            return Err(format!("pack.json: il formato è «{}», il gioco legge «{PACK_FORMAT}»", meta.format));
        }
        if (meta.cell_m - 1.0).abs() > 1e-9 {
            return Err(format!("pack.json: la cella è {} m, il gioco vuole 1 m", meta.cell_m));
        }
        let side = meta.side_m;
        if !(192..=992).contains(&side) || side % 16 != 0 {
            return Err(format!("pack.json: il lato {side} m non è un lato di mappa (da 192 a 992, multipli di 16)"));
        }
        let cells = side * side;
        if heights.len() != cells * 4 {
            return Err(format!("heights.f32: {} byte, servono {}", heights.len(), cells * 4));
        }
        for (name, m) in [("water.u8", water), ("wood.u8", wood), ("road.u8", road), ("building.u8", building)] {
            if m.len() != cells {
                return Err(format!("{name}: {} byte, servono {cells}", m.len()));
            }
        }
        let heights = heights.chunks_exact(4).map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]])).collect();
        let vectors: Vectors = serde_json::from_str(vectors).map_err(|e| format!("vectors.json: {e}"))?;
        Ok(GisPack { meta, side, heights, water: water.to_vec(), wood: wood.to_vec(), road: road.to_vec(), building: building.to_vec(), vectors })
    }
}

/// Rescales the ground into the world (pure): the lowest cell goes to `base_m`, and a relief taller than
/// `max_relief_m` is compressed to fit (every height by the same factor, so the shape stays). Returns the factor
/// applied (1 when nothing was compressed).
///
/// ```
/// let mut h = vec![0.0, 100.0];
/// let k = rustline::world::gis::rescale_heights(&mut h, 1.0, 40.0);
/// assert!((k - 0.4).abs() < 1e-6 && (h[1] - 41.0).abs() < 1e-4);
/// ```
pub fn rescale_heights(h: &mut [f32], base_m: f32, max_relief_m: f32) -> f32 {
    let lo = h.iter().copied().fold(f32::INFINITY, f32::min);
    if !lo.is_finite() {
        return 1.0;
    }
    let top = h.iter().copied().fold(f32::NEG_INFINITY, f32::max) - lo;
    let k = if top > max_relief_m && top > 0.0 { max_relief_m / top } else { 1.0 };
    for v in h.iter_mut() {
        *v = (*v - lo) * k + base_m;
    }
    k
}

/// Carves the water (pure): a water cell keeps its surface (its ground height) as the water's level and its bed sinks
/// `depth_m` under it; the dry cells have no water (`-1`). The land is `hf` and the water's levels `wt`, as the
/// generator's relief has them.
pub fn apply_water(hf: &mut [f32], wt: &mut [f32], water: &[u8], depth_m: f32) {
    for (i, w) in water.iter().enumerate() {
        if *w != 0 {
            wt[i] = hf[i];
            hf[i] -= depth_m;
        } else {
            wt[i] = -1.0;
        }
    }
}

/// Lays a polyline on the cells (pure): the cells it crosses, from its first point to its last, each once in a row.
/// Points are metres (x, z) with cells at their floor.
///
/// ```
/// let c = rustline::world::gis::raster_line(&[[0.2, 0.2], [3.7, 0.2]]);
/// assert_eq!(c, vec![[0, 0], [1, 0], [2, 0], [3, 0]]);
/// ```
pub fn raster_line(pts: &[[f64; 2]]) -> Vec<[i32; 2]> {
    let mut out: Vec<[i32; 2]> = Vec::new();
    let push = |c: [i32; 2], out: &mut Vec<[i32; 2]>| {
        if out.last() != Some(&c) {
            out.push(c);
        }
    };
    for seg in pts.windows(2) {
        let (mut x, mut z) = (seg[0][0].floor() as i32, seg[0][1].floor() as i32);
        let (x1, z1) = (seg[1][0].floor() as i32, seg[1][1].floor() as i32);
        let (dx, dz) = ((x1 - x).abs(), -(z1 - z).abs());
        let (sx, sz) = (if x < x1 { 1 } else { -1 }, if z < z1 { 1 } else { -1 });
        let mut err = dx + dz;
        loop {
            push([x, z], &mut out);
            if x == x1 && z == z1 {
                break;
            }
            let e2 = 2 * err;
            if e2 >= dz {
                err += dz;
                x += sx;
            }
            if e2 <= dx {
                err += dx;
                z += sz;
            }
        }
    }
    if let Some(p) = pts.first().filter(|_| out.is_empty()) {
        out.push([p[0].floor() as i32, p[1].floor() as i32]);
    }
    out
}

/// A footprint as the house rules build it (pure): its box on the cells, its storeys and its kind.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rect {
    /// The corner, cells.
    pub x0: i32,
    /// See `x0`.
    pub z0: i32,
    /// The sides, cells.
    pub w: i32,
    /// See `w`.
    pub d: i32,
    /// Storeys.
    pub floors: i32,
    /// The building's kind.
    pub kind: String,
}

/// The box of a building (pure), or `None` when it is too small or lies off the map. The box is the footprint's
/// bounding box, cut to the map: the house rules build rectangles, so an L-shaped footprint is built as its box.
///
/// ```
/// use rustline::world::gis::{GisCfg, PackBuilding, footprint_rect};
/// let cfg = GisCfg { base_m: 1.0, max_relief_m: 36.0, water_depth_m: 1.5, tree_density: 0.4, default_floors: 2, min_house_m: 3, road_share_max: 0.15 };
/// let b = PackBuilding { id: 1, poly: vec![], bbox: [10.2, 20.0, 18.9, 26.0], levels: Some(3), height_m: None, kind: "house".into() };
/// let r = footprint_rect(&b, 100, &cfg).unwrap();
/// assert_eq!((r.x0, r.z0, r.w, r.d, r.floors), (10, 20, 9, 6, 3));
/// ```
pub fn footprint_rect(b: &PackBuilding, side: i32, cfg: &GisCfg) -> Option<Rect> {
    let [x_w, z_n, x_e, z_s] = b.bbox;
    let x0 = (x_w.floor() as i32).clamp(0, side);
    let z0 = (z_n.floor() as i32).clamp(0, side);
    let x1 = (x_e.ceil() as i32).clamp(0, side);
    let z1 = (z_s.ceil() as i32).clamp(0, side);
    let (w, d) = (x1 - x0, z1 - z0);
    if w < cfg.min_house_m || d < cfg.min_house_m {
        return None;
    }
    let floors = match (b.levels, b.height_m) {
        (Some(l), _) if l > 0 => l,
        (_, Some(h)) if h > 0.0 => ((h / 3.0).round() as i32).max(1),
        _ => cfg.default_floors,
    };
    Some(Rect { x0, z0, w, d, floors: floors.max(1), kind: b.kind.clone() })
}

/// The material a building's walls are made of, by its kind (pure).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wall {
    /// Masonry.
    Brick,
    /// Concrete (shops, offices, public buildings).
    Concrete,
    /// Plaster (the plain residential).
    Plaster,
    /// Steel (sheds, warehouses, industry).
    Metal,
    /// A5: planks and posts (shacks, cabins, huts): it breaks in a few rounds and burns.
    Wood,
}

/// The wall of a kind (pure).
///
/// ```
/// use rustline::world::gis::{Wall, wall_of};
/// assert_eq!(wall_of("warehouse"), Wall::Metal);
/// assert_eq!(wall_of("house"), Wall::Plaster);
/// assert_eq!(wall_of("shack"), Wall::Wood);
/// ```
pub fn wall_of(kind: &str) -> Wall {
    match kind {
        "shack" | "cabin" | "hut" | "shelter" => Wall::Wood,
        "warehouse" | "industrial" | "hangar" | "shed" | "barn" | "garage" => Wall::Metal,
        "commercial" | "retail" | "office" | "hospital" | "school" | "public" | "civic" => Wall::Concrete,
        "house" | "residential" | "detached" | "terrace" | "apartments" | "semidetached_house" => Wall::Plaster,
        _ => Wall::Brick,
    }
}

/// The trees (pure): a wood's cell holds a tree when its hash under `seed` is under `density`, and the cell is not kept
/// (a road, a building, water, a site). Same cells for the same inputs; the map's edge is left bare.
///
/// ```
/// let wood = vec![1u8; 16 * 16];
/// let keep = vec![0u8; 16 * 16];
/// assert!(rustline::world::gis::tree_cells(&wood, &keep, 16, 0.0, 7).is_empty());
/// ```
pub fn tree_cells(wood: &[u8], keep: &[u8], n: usize, density: f64, seed: i32) -> Vec<[i32; 2]> {
    let mut out = Vec::new();
    let ni = n as i32;
    for z in 2..ni - 2 {
        for x in 2..ni - 2 {
            let i = x as usize + n * z as usize;
            if wood[i] == 0 || keep[i] != 0 {
                continue;
            }
            if hash2(x, z, seed) < density {
                out.push([x, z]);
            }
        }
    }
    out
}

/// The roads of a pack (their mask and lines): the longest line is the main road (`Roads::main`).
fn roads_of(pack: &GisPack, hf: &[f32], wt: &[f32]) -> Roads {
    let paths: Vec<Vec<[i32; 2]>> = pack.vectors.roads.iter().map(|r| raster_line(&r.pts)).filter(|p| !p.is_empty()).collect();
    let main = paths.iter().max_by_key(|p| p.len()).cloned().unwrap_or_default();
    let n = pack.side;
    let ford_cells = (0..n * n).filter(|&i| pack.road[i] != 0 && wt[i] >= 0.0 && wt[i] > hf[i]).count() as u32;
    Roads { mask: pack.road.clone(), paths, main, ford_cells, ..Default::default() }
}

/// Makes the map of a pack (the big maps' pipeline with the pack's land): `stage(k)` as stage `k` of
/// [`super::GEN_STAGES`] begins. The voxels and their checks are the generator's own.
pub fn generate(cfg: &GameConfig, pack: &GisPack, seed: u32, stage: &mut dyn FnMut(usize)) -> Result<(VoxelMap, MapLand), String> {
    let t0 = Instant::now();
    stage(0);
    let n = pack.side;
    let g = &cfg.gis;
    let mut materials = MaterialTable::new(&cfg.material)?;
    let ids = GroundIds::resolve(&materials)?;
    // the land's frame and noise come from the generator with the pack's size; the land itself is the pack's
    let mut rc = cfg.relief.clone();
    rc.map_size_m = n as u32;
    let pick = MapPick { size_m: Some(n as u32), ..MapPick::test() };
    let mut land: Relief = relief::generate_with(&rc, seed, &pick, &cfg.map);
    if land.n != n {
        return Err(format!("il rilievo ha {} celle, il pacco {n}", land.n));
    }
    land.hf = pack.heights.clone();
    rescale_heights(&mut land.hf, g.base_m as f32, g.max_relief_m as f32);
    land.wt = vec![-1.0; n * n];
    land.wriv = vec![0; n * n];
    land.wlake = vec![0; n * n];
    land.lakes.clear();
    land.river.clear();
    land.fords.clear();
    land.streams.clear();
    land.crossings.clear();
    land.terrace_th.clear();
    land.wall = vec![0.0; n * n];
    land.canals.clear();
    apply_water(&mut land.hf, &mut land.wt, &pack.water, g.water_depth_m as f32);
    // a pack's water is its own (its rivers and lakes, carved above): no sea at the generator's level. With that level
    // (4 m) every building on land lower than 5 m stood on a levelled mound up to it, an artificial hill.
    let wl = (g.base_m - 1.0).min(cfg.relief.water_level_m);
    // phase 9c: the game's own sites, placed and built on the real ground
    stage(1);
    let (placed_sites, places) = if pack.meta.sites { layout::place_sites(&mut land, &cfg.build, &cfg.map, seed, wl, None, None) } else { (Vec::new(), Default::default()) };
    let roads = roads_of(pack, &land.hf, &land.wt);
    stage(2);
    // the real water is the water: no hollows are filled, the lakes are the pack's
    let basins = basins::BasinStats::default();
    stage(3);
    let dims = cfg.world.dims(n as u32);
    let fine_f = (1.0 / cfg.world.voxel_m).round() as i32;
    let vh = dims[1] as i32 / fine_f;
    let plan = plan_gis(&mut land, &cfg.build, seed, placed_sites, &roads, pack, vh, fine_f, wl.round() as i32, g)?;
    let fine_ids = fine::FineIds::resolve(&materials)?;
    let shades = layout::shades(&mut materials, &plan, &fine_ids)?;
    stage(4);
    // the pack's biome, if it names one: grass in patches, mud under the water
    let bground = match &pack.meta.biome {
        Some(id) => {
            let b = cfg.map.biome.iter().find(|b| b.id == *id).ok_or_else(|| format!("pack.json: il bioma «{id}» non c'è"))?;
            Some(super::biome::tint(&mut materials, ids, b)?)
        }
        None => None,
    };
    let mut world: VoxelWorld = columns::build(&land, &cfg.columns, ids, dims, cfg.world.voxel_m, cfg.world.brick_capacity, bground).map_err(|e| e.to_string())?;
    world.set_kinds(materials.kinds(ids.water));
    stage(5);
    let look = layout::RoadLook::resolve(&materials, &roads.lines, cfg.build.road_wear)?;
    let zones = layout::stamp(&mut world, &plan, ids, &look, &fine_ids, &shades, fine_f).map_err(|e| e.to_string())?;
    stage(6);
    world.settle();
    world.rebuild();
    world.fit_capacity(cfg.world.brick_margin, cfg.world.brick_margin_min);
    world.set_tracking(true);
    let props_model = DamageProps::new(&materials);
    let map = VoxelMap {
        world,
        voxel_m: cfg.world.voxel_m,
        materials,
        ids,
        props: props_model,
        zones,
        missing: Vec::new(),
        seed,
        gen_ms: t0.elapsed().as_secs_f64() * 1000.0,
    };
    let out = MapLand {
        land,
        drain: super::drain::DrainStats::default(),
        places,
        basins,
        sites: plan.sites.clone(),
        buildings: plan.buildings.clone(),
        made: Made::default(),
        roads,
        trees: plan.trees,
        bushes: plan.bushes,
        props: plan.props,
        wires: plan.wires,
        first_wall: plan.first_wall,
        wrecks: plan.wrecks,
        depots: plan.depots,
        dam: None,
        slides: Vec::new(),
        palms: Vec::new(),
        minefields: Vec::new(),
        ambushes: Vec::new(),
        bridges: plan.bridges,
        lots: plan.lots,
        founds: plan.founds,
        found_hollows: plan.hollows,
        ruin_events: plan.ruin_events,
        village_lots: plan.village_lots,
        lone_ruins: plan.lone_ruins,
        cover: plan.cover,
        wheat: Vec::new(),
    };
    Ok((map, out))
}

/// The plan of the pack: the sites' houses and pads, the footprints (each its box, where free of roads, water and
/// other buildings), the trees of the woods away from the sites.
#[allow(clippy::too_many_arguments)]
fn plan_gis(
    land: &mut Relief,
    b: &BuildCfg,
    seed: u32,
    sites_in: Vec<Site>,
    roads: &Roads,
    pack: &GisPack,
    vh: i32,
    f: i32,
    wl: i32,
    g: &GisCfg,
) -> Result<Plan, String> {
    let n = pack.side;
    let ni = n as i32;
    let mut p = Plot::new(land, vh, f, wl, b.clone(), seed ^ 0x0009_cb1d);
    p.sites = sites_in;
    p.road = roads.mask.clone();
    p.settle_maps();
    sites::build_all(&mut p, false);
    sites::camp_tents(&mut p, None);
    for pb in &pack.vectors.buildings {
        let Some(r) = footprint_rect(pb, ni, g) else { continue };
        let (mut on_road, mut cells, mut free) = (0usize, 0usize, true);
        for z in r.z0..r.z0 + r.d {
            for x in r.x0..r.x0 + r.w {
                let i = x as usize + n * z as usize;
                cells += 1;
                on_road += usize::from(p.road[i] != 0);
                free &= !p.bld[i] && pack.water[i] == 0;
            }
        }
        if !free || on_road as f64 > g.road_share_max * cells as f64 {
            continue;
        }
        let gh = p.area_g(r.x0, r.z0, r.w, r.d);
        p.level_ground(r.x0, r.z0, r.w, r.d, gh, 1);
        let wall = match wall_of(&r.kind) {
            Wall::Brick => fm::BRICK,
            Wall::Concrete => fm::CONC,
            Wall::Plaster => fm::PLAST,
            Wall::Metal => fm::METAL,
            Wall::Wood => fm::WOOD,
        };
        let residential = wall_of(&r.kind) == Wall::Plaster;
        let o = House {
            name: "edificio",
            wall,
            roof: if residential || wall == fm::WOOD { Roof::Gable } else { Roof::Flat },
            // the typologies (A.2): flats, offices, hospitals, schools and shops are concrete frames
            frame: matches!(r.kind.as_str(), "apartments" | "office" | "hospital" | "school" | "commercial" | "retail"),
            floors: r.floors,
            chimney: residential,
            lived: if residential { Some(Lived::Folk) } else { None },
            face: [0.0, -1.0],
            ..Default::default()
        };
        house::build(&mut p, r.x0, r.z0, r.w, r.d, gh, &o);
    }
    // the trees: in the woods, off the roads, the buildings, the water and the sites
    let mut keep = vec![0u8; n * n];
    for z in 0..ni {
        for x in 0..ni {
            let i = p.idx(x, z);
            if p.bld[i] || p.road[i] != 0 || pack.water[i] != 0 {
                keep[i] = 1;
            }
        }
    }
    for s in &p.sites {
        let r = if s.kind == SiteKind::Fortress { 24 } else { 16 };
        for z in (s.z - r).max(0)..(s.z + r).min(ni) {
            for x in (s.x - r).max(0)..(s.x + r).min(ni) {
                if (s.x - x).pow(2) + (s.z - z).pow(2) < r * r {
                    keep[x as usize + n * z as usize] = 1;
                }
            }
        }
    }
    let trees = tree_cells(&pack.wood, &keep, n, g.tree_density, seed as i32 ^ 0x5a5a);
    Ok(Plan {
        sites: p.sites.clone(),
        buildings: p.buildings.clone(),
        made: Made::default(),
        structs: std::mem::take(&mut p.structs),
        marks: std::mem::take(&mut p.marks),
        road: p.road.clone(),
        trees,
        bushes: Vec::new(),
        props: std::mem::take(&mut p.props),
        wires: std::mem::take(&mut p.wires),
        // a real place has no old raider wall across its roads
        first_wall: None,
        wrecks: Vec::new(),
        depots: Vec::new(),
        bridges: Vec::new(),
        unbridged: Vec::new(),
        lots: None,
        founds: std::mem::take(&mut p.founds),
        hollows: [0, 0, 0],
        ruin_events: [0; 4],
        village_lots: Vec::new(),
        lone_ruins: Vec::new(),
        cover: Vec::new(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cfg() -> GisCfg {
        GisCfg { base_m: 1.0, max_relief_m: 36.0, water_depth_m: 1.5, tree_density: 0.4, default_floors: 2, min_house_m: 3, road_share_max: 0.15 }
    }

    fn building(bbox: [f64; 4], levels: Option<i32>, height_m: Option<f64>, kind: &str) -> PackBuilding {
        PackBuilding { id: 1, poly: vec![], bbox, levels, height_m, kind: kind.into() }
    }

    #[test]
    fn a_relief_taller_than_the_limit_is_compressed_and_keeps_its_shape() {
        let mut h = vec![10.0, 60.0, 110.0];
        let k = rescale_heights(&mut h, 1.0, 50.0);
        assert!((k - 0.5).abs() < 1e-6, "factor {k}");
        assert_eq!(h, vec![1.0, 26.0, 51.0]);
    }

    #[test]
    fn a_relief_within_the_limit_only_moves_to_the_base() {
        let mut h = vec![5.0, 20.0];
        let k = rescale_heights(&mut h, 1.0, 36.0);
        assert_eq!(k, 1.0);
        assert_eq!(h, vec![1.0, 16.0]);
    }

    #[test]
    fn water_keeps_its_surface_and_sinks_its_bed() {
        let mut hf = vec![7.0, 9.0];
        let mut wt = vec![-1.0, -1.0];
        apply_water(&mut hf, &mut wt, &[1, 0], 1.5);
        assert_eq!(wt, vec![7.0, -1.0]);
        assert_eq!(hf, vec![5.5, 9.0]);
    }

    #[test]
    fn a_line_covers_its_cells_in_order_and_once() {
        assert_eq!(raster_line(&[[0.5, 0.5], [2.5, 0.5]]), vec![[0, 0], [1, 0], [2, 0]]);
        assert_eq!(raster_line(&[[0.5, 0.5], [2.5, 2.5]]), vec![[0, 0], [1, 1], [2, 2]]);
        assert_eq!(raster_line(&[[3.2, 3.2]]), vec![[3, 3]]);
    }

    #[test]
    fn a_footprint_becomes_its_box_with_its_storeys() {
        let r = footprint_rect(&building([10.2, 20.0, 18.9, 26.0], Some(3), None, "house"), 100, &cfg()).unwrap();
        assert_eq!((r.x0, r.z0, r.w, r.d, r.floors), (10, 20, 9, 6, 3));
        assert_eq!(footprint_rect(&building([0.0, 0.0, 10.0, 10.0], None, Some(9.0), "yes"), 100, &cfg()).unwrap().floors, 3);
        assert_eq!(footprint_rect(&building([0.0, 0.0, 10.0, 10.0], None, None, "yes"), 100, &cfg()).unwrap().floors, 2);
    }

    #[test]
    fn a_footprint_too_small_or_off_the_map_is_not_built() {
        assert!(footprint_rect(&building([1.0, 1.0, 2.0, 9.0], None, None, "yes"), 100, &cfg()).is_none());
        let r = footprint_rect(&building([95.0, 95.0, 120.0, 120.0], None, None, "yes"), 100, &cfg()).unwrap();
        assert_eq!((r.x0 + r.w, r.z0 + r.d), (100, 100), "cut to the map");
        assert!(footprint_rect(&building([120.0, 120.0, 130.0, 130.0], None, None, "yes"), 100, &cfg()).is_none());
    }

    #[test]
    fn trees_grow_only_in_woods_and_off_kept_cells() {
        let n = 20;
        let mut wood = vec![0u8; n * n];
        for i in 0..n * n {
            wood[i] = 1;
        }
        let mut keep = vec![0u8; n * n];
        keep[5 + n * 5] = 1;
        let all = tree_cells(&wood, &keep, n, 1.0, 3);
        assert!(!all.contains(&[5, 5]));
        assert!(all.iter().all(|c| c[0] >= 2 && c[0] < 18 && c[1] >= 2 && c[1] < 18));
        assert_eq!(tree_cells(&wood, &keep, n, 1.0, 3), all, "deterministic");
        let none_wood = vec![0u8; n * n];
        assert!(tree_cells(&none_wood, &keep, n, 1.0, 3).is_empty());
    }

    #[test]
    fn a_warehouse_is_metal_and_a_house_is_plaster() {
        assert_eq!(wall_of("warehouse"), Wall::Metal);
        assert_eq!(wall_of("house"), Wall::Plaster);
        assert_eq!(wall_of("yes"), Wall::Brick);
    }

    #[test]
    fn a_pack_of_the_wrong_size_is_refused_naming_the_file() {
        let meta = r#"{"format":"rustline-gis-pack/1","name":"t","side_m":192,"cell_m":1.0}"#;
        let short = vec![0u8; 8];
        let err = GisPack::parse(meta, &short, &[], &[], &[], &[], "{}").unwrap_err();
        assert!(err.contains("heights.f32"), "{err}");
        let bad_format = r#"{"format":"other","name":"t","side_m":192,"cell_m":1.0}"#;
        assert!(GisPack::parse(bad_format, &[], &[], &[], &[], &[], "{}").unwrap_err().contains("formato"));
        let bad_side = r#"{"format":"rustline-gis-pack/1","name":"t","side_m":200,"cell_m":1.0}"#;
        assert!(GisPack::parse(bad_side, &[], &[], &[], &[], &[], "{}").unwrap_err().contains("200"));
    }

    #[test]
    fn a_small_pack_parses_and_its_heights_are_read_back() {
        let meta = r#"{"format":"rustline-gis-pack/1","name":"t","side_m":192,"cell_m":1.0}"#;
        let cells = 192 * 192;
        let heights: Vec<u8> = (0..cells).flat_map(|_| 2.5f32.to_le_bytes()).collect();
        let zeros = vec![0u8; cells];
        let p = GisPack::parse(meta, &heights, &zeros, &zeros, &zeros, &zeros, r#"{"buildings":[]}"#).unwrap();
        assert_eq!(p.side, 192);
        assert_eq!(p.heights[0], 2.5);
        assert!(p.vectors.buildings.is_empty());
    }
}
