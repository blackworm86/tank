//! Maps of modules (step M0 of reports/Mappe tattiche modulari procedurali.md): a stage is a square of tiles, each
//! tile one lot, and the stage is laid in the order the research gives, each layer bound by the one before. An
//! elongated stage (M2 group 6, the director's D2) is a valley 7-8 tiles wide down the middle of a square of its
//! length, walled by bluffs (the river's gorge and the secondary road's cutting through them): the game's maps stay
//! square, and everything the stage holds stands in the valley. The layers:
//!
//! 1. the river, tile by tile from one side to the other (at most one bend in a row), its line straying inside the
//!    tiles and smoothed, its width varying;
//! 2. the roads on the tiles' grid, at 0, 45 or 90 degrees: the main road from the start's side to the exit's,
//!    crossing the river once on a straight reach (a bridge on its own axis); a secondary road along the river two
//!    tiles off it, edge to edge; a track from it across the river at a ford, on another straight reach;
//! 3. the terraces: each tile a level (hills of one or two terraces off the river and the roads), the steps' edges
//!    wandering off the grid; a flight of steps up each terrace now and then; the roads cut and filled to their grade;
//! 4. the lots: ruins round the crossroads, an outpost (the raiders' camp) over the bridge on the far bank, a trench
//!    over the ford, the rest woods, fields, meadows and farms by weight;
//! 5. what stands on them, off the roads: no tree, cover or wreck nearer the roadway than `road_clear_m`.
//!
//! The values are in config/modules.toml. What is checked (the hard gates of the report): the river deeper than any
//! hull wades except at its ford, no tree or building on a road, the main road crossing the river once.
//!
//! Step M1: a stage built is measured ([`crate::world::quality::gates`]) and, if it fails, built again from another
//! seed, `gate_tries` times at most: the tank reaches the exit, and again with the bridge fallen and with the ford
//! closed; every goal (the raiders' camp, the trench, the ruins, the farms) is reached on foot; the way on foot has
//! no open stretch longer than `open_max_m` without cover; nothing stands on a carriageway.

use std::time::Instant;

use bevy::math::Vec2;
use serde::Deserialize;

use super::{
    MapLand, VoxelMap,
    brickmap::VoxelWorld,
    bridges, columns,
    damage::DamageProps,
    fine::{self, fm},
    geography::MapPick,
    gis::tree_cells,
    house::{self, House, Lived, Roof},
    kit::{self, Made},
    layout::{self, Plan},
    materials::{GroundIds, MaterialTable},
    noise::{LandRng, fbm, hash2},
    plot::{Plot, Prop, PropKind, Site, SiteKind},
    relief::{self, Relief},
    roads::{self, Line, Roads, Span},
};
use crate::config::GameConfig;

/// The weights of the lots the rules leave free.
#[derive(Clone, Debug, Deserialize, serde::Serialize)]
pub struct LotWeights {
    pub ruins: f64,
    pub farm: f64,
    pub wood: f64,
    pub field: f64,
    pub meadow: f64,
}

/// A stage's look (M2 group 7, the director's references: green, desert, flooded): the game's biome it borrows its sky,
/// light and trees from, its ground's and water's colours, how often it falls, and what it changes in the stage's
/// waters and lots (each `None` keeps the stage's own value).
#[derive(Clone, Debug, Deserialize, serde::Serialize)]
pub struct Look {
    /// Its id, for `--biome` (verde, deserto, allagato).
    pub id: String,
    /// Its name, for the log.
    pub name: String,
    /// The biome of data/base/lands.toml it borrows the sky, the light and the trees from.
    pub biome: String,
    /// Its weight among the looks a seed picks from.
    pub weight: f64,
    /// The water's colour, sRGB.
    pub water_col: u32,
    /// The grass's colour ...
    pub grass_col: u32,
    /// ... where it is thin ...
    pub grass_thin_col: u32,
    /// ... and the ground's between its patches.
    pub soil_col: u32,
    /// The bed under the water, if not the biome's mud (the flooded look's pools read as water over a dark bed).
    #[serde(default)]
    pub mud_col: Option<u32>,
    /// The chance of a river, if not the stage's.
    #[serde(default)]
    pub river_p: Option<f64>,
    /// The river's width, if not the stage's.
    #[serde(default)]
    pub river_w_m: Option<[f32; 2]>,
    /// The chance of a branch, if not the stage's.
    #[serde(default)]
    pub branch_p: Option<f64>,
    /// The chance of a pond, if not the stage's.
    #[serde(default)]
    pub pond_p: Option<f64>,
    /// The chance of a canal, if not the stage's.
    #[serde(default)]
    pub canal_p: Option<f64>,
    /// The share of the meadows flooded into a marsh: shallow water in pools, reeds.
    #[serde(default)]
    pub marsh_p: f64,
    /// The lots' weights, if not the stage's.
    #[serde(default)]
    pub lots: Option<LotWeights>,
    /// Woods on the bluffs' tops (bare in the desert).
    #[serde(default = "yes")]
    pub bluff_wood: bool,
    /// The mountain look: snow over the ground this many metres over the stage's level 0 (its line wandering a metre
    /// and a half), in `snow_col` (white when left out).
    #[serde(default)]
    pub snow_above_m: Option<f32>,
    /// See `snow_above_m`.
    #[serde(default)]
    pub snow_col: Option<u32>,
    /// The rock's colour and its strata's, if not the biome's (the mountain's walls grey rock, not red bands).
    #[serde(default)]
    pub rock_col: Option<u32>,
    /// See `rock_col`.
    #[serde(default)]
    pub strata_col: Option<u32>,
    /// Any other value of the stage the look changes, by its name in config/modules.toml (the mountain's taller
    /// terraces, hills and ridges); checked by `check_looks`.
    #[serde(default)]
    pub set: toml::Table,
    /// The stage's grammar, if not the countryside's terraces: "montagna" lays the mountain's escarpment, spur and
    /// gully (src/world/mountain.rs, design/montagna.md) with `[mountain]`'s values.
    #[serde(default)]
    pub grammar: Option<String>,
}

fn yes() -> bool {
    true
}

fn two() -> i32 {
    2
}

/// config/modules.toml: the values of the maps of modules.
#[derive(Clone, Debug, Deserialize, serde::Serialize)]
pub struct ModCfg {
    pub name: String,
    pub tile_m: usize,
    pub tiles: usize,
    pub level_m: f32,
    pub hills: [u32; 2],
    pub hill_r: [f32; 2],
    /// The terraces' highest level: 2 (a hill of terraces is two at most), 3 in the mountain (its widest hills one
    /// more terrace in their middle).
    #[serde(default = "two")]
    pub terrace_max: i32,
    pub warp_m: f32,
    pub warp_scale_m: f32,
    pub stairs_every_m: f32,
    pub river_p: f64,
    pub bend_p: f64,
    pub sway_m: f32,
    pub river_w_m: [f32; 2],
    pub river_depth_m: f32,
    pub lip_m: f32,
    pub bank_m: f32,
    pub bank_steps: u32,
    pub beach_m: f32,
    pub ford_depth_m: f32,
    pub ford_half_m: f32,
    pub wear: f64,
    pub wood_density: f64,
    pub hedge_density: f64,
    /// Bushes a cell in a hedgerow, a clump's rim, the reeds and a wood's edge.
    pub bush_density: f64,
    /// Trees a cell among those bushes.
    pub bush_tree_density: f64,
    pub road_clear_m: i32,
    pub roadside_every_m: [f32; 2],
    pub gate_tries: u32,
    pub open_max_m: f32,
    /// M2: chances of an old stone bridge on the ford's track, of a fallen bridge, of a footbridge.
    pub stone_chance: f64,
    /// See `stone_chance`.
    pub fallen_chance: f64,
    /// See `stone_chance`.
    pub foot_chance: f64,
    /// M2 group 3: the branch's chances, widths and the stream's water.
    pub branch_p: f64,
    /// See `branch_p`.
    pub branch_deep_p: f64,
    /// See `branch_p`.
    pub branch_w_m: [f32; 2],
    /// See `branch_p`.
    pub stream_w_m: [f32; 2],
    /// See `branch_p`.
    pub stream_depth_m: f32,
    /// See `branch_p`: how far the branch wanders from its column's middle, metres.
    pub branch_wander_m: f32,
    /// M2 group 4: the tall hill's chance, its height's range, its gentle and its steep side's reach, the height of its
    /// rock steps.
    pub hill_p: f64,
    /// See `hill_p`.
    pub hill_h_m: [f32; 2],
    /// See `hill_p`.
    pub hill_r_m: [f32; 2],
    /// See `hill_p`.
    pub hill_step_m: f32,
    /// M2 group 4: the ridge's chance, its height's range, its crest's half width, its ramp's length, how far its
    /// crest stops short of its tiles' ends, its sides' fall (metres a metre), its flights of steps' spacing.
    pub ridge_p: f64,
    /// See `ridge_p`.
    pub ridge_h_m: [f32; 2],
    /// See `ridge_p`.
    pub ridge_half_m: f32,
    /// See `ridge_p`: how far its axis bends aside at most.
    pub ridge_bend_m: f32,
    /// See `ridge_p`.
    pub ridge_ramp_m: f32,
    /// See `ridge_p`.
    pub ridge_end_m: f32,
    /// See `ridge_p`.
    pub ridge_fall: f32,
    /// See `ridge_p`.
    pub ridge_stairs_m: f32,
    /// M2 group 4: the quarry's chance, its depth's range, its half side, its rim's fall, its benches' height and width,
    /// its ramp's width.
    pub quarry_p: f64,
    /// See `quarry_p`.
    pub quarry_depth_m: [f32; 2],
    /// See `quarry_p`.
    pub quarry_half_m: f32,
    /// See `quarry_p`.
    pub quarry_rim_m: f32,
    /// See `quarry_p`.
    pub quarry_bench_m: f32,
    /// See `quarry_p`.
    pub quarry_bench_w_m: f32,
    /// See `quarry_p`.
    pub quarry_ramp_w_m: f32,
    /// M2 group 5: a village round a square's chance, its square's half side and its houses' storeys.
    pub borgo_p: f64,
    /// See `borgo_p`.
    pub borgo_square_m: i32,
    /// See `borgo_p`.
    pub borgo_floors: [i32; 2],
    /// See `borgo_p`: the share of its houses left in ruins.
    pub borgo_ruin_p: f64,
    /// M2 group 5: a petrol station by the crossroads' chance and its fuel drums.
    pub fuel_p: f64,
    /// See `fuel_p`.
    pub fuel_drums: u32,
    /// M2 group 3: the pond's chance, radius and waters.
    pub pond_p: f64,
    /// See `pond_p`.
    pub pond_r_m: f32,
    /// See `pond_p`.
    pub pond_depth_m: f32,
    /// See `pond_p`.
    pub marsh_depth_m: f32,
    /// M2 group 3: the canal's chance, water and half width.
    pub canal_p: f64,
    /// See `canal_p`.
    pub canal_depth_m: f32,
    /// See `canal_p`.
    pub canal_half_m: f32,
    /// M2 group 6 (the director's D2): an elongated stage's chance, its length and its width in tiles; the map stays a
    /// square of its length and the valley runs down its middle, walled on both sides by bluffs this many terraces high
    /// (with the river's gorge and the secondary road's cutting through them).
    pub long_p: f64,
    /// See `long_p`.
    pub long_tiles: [usize; 2],
    /// See `long_p`.
    pub long_wide: [usize; 2],
    /// See `long_p`.
    pub bluff_levels: i32,
    pub lots: LotWeights,
    /// M2 group 7: the stages' looks; a seed picks one by weight unless `force_look` names one (`--biome`).
    pub looks: Vec<Look>,
    /// See `looks`.
    #[serde(default)]
    pub force_look: Option<String>,
    /// The campaign sector's own biome (set by the campaign, never by the file): the look may be another biome's (the
    /// burnt lands wear the desert's), and the sandstorm goes by this one ([`crate::systems::storm::stage_biome`]).
    #[serde(default)]
    pub sector_biome: Option<String>,
    /// The faction whose settlement stands on the stage (design/fazioni.md 3.1, step F0; set by the campaign, never by
    /// the file): "coloni" builds the village round the well always, with the Free Peoples' blue water tower, their
    /// sign and, by `settle_fort`, a palisade; its people stand in its square ([`Made::settle`]).
    #[serde(default)]
    pub settle: Option<String>,
    /// See `settle`: the settlement's fortification, 0 open, 1 the palisade, 2 the palisade and the tower manned.
    #[serde(default)]
    pub settle_fort: u8,
    /// See `settle`: the faction's colour, 0xRRGGBB (its water tower's tank, its sign's board).
    #[serde(default)]
    pub settle_col: u32,
    /// The Horde has a base on this stage (set by the campaign, not by the file; `RUSTLINE_BASE=1` for a look at
    /// it): the outpost's tile is built as one ([`Made::base`], design/ia-generale.md §4).
    #[serde(default)]
    pub horde_base: bool,
    /// The Horde holds prisoners on this stage (set by the campaign, as `horde_base` is; `RUSTLINE_BASE=1` too): a
    /// cage by the outpost's camp, in the base if it is one ([`Made::prison`], design/ia-generale.md §4, step G5d).
    #[serde(default)]
    pub prison: bool,
    /// The Horde has a radio relay on this stage (set by the campaign, as `horde_base` is; `--relay` or
    /// `RUSTLINE_RELAY=1` for a look at it): a high antenna by the first outpost's camp, the base's own mast grown
    /// if the stage has a base ([`Made::relay`], design/ia-generale.md §3.1, step G6c).
    #[serde(default)]
    pub relay: bool,
    /// The Horde is building an outpost on this stage (set by the campaign; `--cantiere` or `RUSTLINE_SITE=1` for a
    /// look at it): its building site by the first outpost's camp, on a stage with no base ([`Made::site`],
    /// design/ia-generale.md §3.1, step G6c).
    #[serde(default)]
    pub site: bool,
    /// See `settle`: how far the cult's shrine and the rats' enclave stand from every Horde camp, metres (when the road
    /// leaves room; else the farthest place found).
    #[serde(default)]
    pub settle_clear_m: f32,
    /// The mountain's grammar's values (design/montagna.md), for the looks whose `grammar` is "montagna".
    #[serde(default)]
    pub mountain: Option<super::mountain::MountCfg>,
    /// The desert's grammar's values (design/deserto.md), for the looks whose `grammar` is "deserto".
    #[serde(default)]
    pub desert: Option<super::desert::DesertCfg>,
    /// The countryside's grammar's values (design/campagna.md), for the looks whose `grammar` is "campagna".
    #[serde(default)]
    pub campagna: Option<super::bocage::BocageCfg>,
    /// The city's grammar's values (design/citta.md), for the looks whose `grammar` is "citta".
    #[serde(default)]
    pub citta: Option<super::urban::UrbanCfg>,
    /// The campaign's sectors on these stages: the look of each campaign biome; without it the campaign keeps its old
    /// maps.
    #[serde(default)]
    pub campaign: Option<CampaignLooks>,
}

/// config/modules.toml `[campaign]`: which look a campaign sector's stage takes.
#[derive(Clone, Debug, Deserialize, serde::Serialize)]
pub struct CampaignLooks {
    /// A campaign biome's id (data/base/lands.toml `biome.<id>`) to a look's id.
    pub looks: std::collections::BTreeMap<String, String>,
    /// The look of a sector whose zone layout is the city, whatever its biome.
    pub city: String,
}

/// The look a campaign sector of `biome` laid out as `layout` takes on a stage of modules, or `None` when `c` has no
/// `[campaign]` table or no look for that biome.
pub fn campaign_look<'a>(c: &'a ModCfg, biome: &str, layout: &str) -> Option<&'a str> {
    let k = c.campaign.as_ref()?;
    if layout == "city" {
        return Some(k.city.as_str());
    }
    k.looks.get(biome).map(String::as_str)
}

/// `RUSTLINE_BASE=1`: a look at the Horde's base ([`ModCfg::horde_base`]) and at its cage ([`ModCfg::prison`]) on any stage that has an outpost, in a
/// campaign and in a run of `--moduli`.
pub fn base_asked() -> bool {
    std::env::var("RUSTLINE_BASE").is_ok_and(|v| v == "1")
}

/// `RUSTLINE_RELAY=1`: a look at the Horde's radio relay ([`ModCfg::relay`]) on any stage that has an outpost, in a
/// campaign and in a run of `--moduli`.
pub fn relay_asked() -> bool {
    std::env::var("RUSTLINE_RELAY").is_ok_and(|v| v == "1")
}

/// `RUSTLINE_SITE=1`: a look at the building site of the Horde's outpost ([`ModCfg::site`]) on any stage that has an
/// outpost, in a campaign and in a run of `--moduli`.
pub fn site_asked() -> bool {
    std::env::var("RUSTLINE_SITE").is_ok_and(|v| v == "1")
}

/// config/modules.toml read and checked: its looks' values, and the campaign's looks naming looks it has.
pub fn load_cfg(path: &std::path::Path) -> Result<ModCfg, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut c: ModCfg = toml::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?;
    c.horde_base |= base_asked();
    c.prison |= base_asked();
    c.relay |= relay_asked();
    c.site |= site_asked();
    check_looks(&c).map_err(|e| format!("{}: {e}", path.display()))?;
    if let Some(k) = &c.campaign {
        for id in k.looks.values().chain(std::iter::once(&k.city)) {
            if !c.looks.iter().any(|l| &l.id == id) {
                return Err(format!("{}: [campaign] nomina l'aspetto «{id}», che non c'è tra i [[looks]]", path.display()));
            }
        }
    }
    Ok(c)
}

/// The look a stage of `seed` takes: the one `force_look` names, or one by weight on a roll of its own (so a stage's
/// plan under its look is the same whatever the others' weights).
pub fn look_of(c: &ModCfg, seed: u64) -> usize {
    if let Some(i) = c.force_look.as_ref().and_then(|id| c.looks.iter().position(|l| &l.id == id)) {
        return i;
    }
    let total: f64 = c.looks.iter().map(|l| l.weight).sum();
    let mut v = LandRng::new((seed as u32) ^ 0x100c_5eed).next_f64() * total;
    for (i, l) in c.looks.iter().enumerate() {
        if v < l.weight {
            return i;
        }
        v -= l.weight;
    }
    0
}

/// The stage's values under look `i`: its waters and lots as the look changes them.
pub fn with_look(c: &ModCfg, i: usize) -> ModCfg {
    let mut o = c.clone();
    let Some(l) = c.looks.get(i) else { return o };
    o.river_p = l.river_p.unwrap_or(c.river_p);
    o.river_w_m = l.river_w_m.unwrap_or(c.river_w_m);
    o.branch_p = l.branch_p.unwrap_or(c.branch_p);
    o.pond_p = l.pond_p.unwrap_or(c.pond_p);
    o.canal_p = l.canal_p.unwrap_or(c.canal_p);
    if let Some(w) = &l.lots {
        o.lots = w.clone();
    }
    if !l.set.is_empty() {
        if let Ok(v) = set_values(&o, &l.set) {
            o = v;
        }
    }
    o
}

/// `c` with the values `set` names put in.
fn set_values(c: &ModCfg, set: &toml::Table) -> Result<ModCfg, String> {
    let mut v = serde_json::to_value(c).map_err(|e| e.to_string())?;
    let m = v.as_object_mut().ok_or("i valori della tappa non sono una tabella")?;
    for (k, x) in set {
        if !m.contains_key(k) || k == "looks" || k == "force_look" {
            return Err(format!("«{k}» non è un valore della tappa"));
        }
        m.insert(k.clone(), serde_json::to_value(x).map_err(|e| e.to_string())?);
    }
    serde_json::from_value(v).map_err(|e| e.to_string())
}

/// One impianto of a grammar (design/montagna.md, design/deserto.md): the look's grammar it belongs to, its id for
/// `--layout`, its name for the development menu, its index in that grammar's plan, and whether it is new (the menu
/// marks it). The one list both `--layout` and the title's development menu read: an impianto added here shows in
/// both.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LayoutChoice {
    /// The look's grammar ("montagna", "deserto").
    pub grammar: &'static str,
    /// Its id for `--layout`.
    pub id: &'static str,
    /// Its name.
    pub name: &'static str,
    /// Its index among its grammar's impianti.
    pub index: usize,
    /// Added in the last steps: the development menu marks it.
    pub new: bool,
}

/// Every impianto, by grammar ([`LayoutChoice`]).
pub const LAYOUTS: &[LayoutChoice] = &[
    LayoutChoice { grammar: "montagna", id: "altura", name: "Altura fortificata", index: super::mountain::ALTURA, new: false },
    LayoutChoice { grammar: "montagna", id: "passo", name: "Salita al passo", index: super::mountain::PASS, new: false },
    LayoutChoice { grammar: "montagna", id: "diga", name: "Gola e diga", index: super::mountain::DAM, new: false },
    LayoutChoice { grammar: "montagna", id: "gradoni", name: "Altopiano a gradoni", index: super::mountain::STEPS, new: false },
    LayoutChoice { grammar: "deserto", id: "dune", name: "Mare di dune", index: super::desert::DUNES, new: false },
    LayoutChoice { grammar: "deserto", id: "mese", name: "Piana e mese", index: super::desert::MESAS, new: false },
    LayoutChoice { grammar: "deserto", id: "uadi", name: "Uadi", index: super::desert::WADI, new: false },
    LayoutChoice { grammar: "deserto", id: "oasi", name: "Oasi", index: super::desert::OASIS, new: false },
    LayoutChoice { grammar: "campagna", id: "bocage", name: "Bocage", index: super::bocage::BOCAGE, new: false },
    LayoutChoice { grammar: "campagna", id: "fiume", name: "Campi e fiume", index: super::bocage::FIELDS, new: false },
    LayoutChoice { grammar: "campagna", id: "cascina", name: "Cascina a corte", index: super::bocage::CASCINA, new: false },
    LayoutChoice { grammar: "citta", id: "quartiere", name: "Quartiere in rovina", index: super::urban::QUARTIERE, new: true },
];

/// The impianti of look `look`'s grammar (none for a look without one: the countryside's plan).
pub fn layouts_of(c: &ModCfg, look: usize) -> Vec<LayoutChoice> {
    let g = c.looks.get(look).and_then(|l| l.grammar.as_deref());
    LAYOUTS.iter().copied().filter(|l| Some(l.grammar) == g).collect()
}

/// Every stage takes impianto `id` ([`LAYOUTS`]) of its grammar; an error names the ids when there is no such one, or
/// when `config/modules.toml` lacks its grammar's values.
pub fn force_layout(c: &mut ModCfg, id: &str) -> Result<(), String> {
    let Some(l) = LAYOUTS.iter().find(|l| l.id == id) else {
        return Err(format!("--layout {id}: impianti {}", LAYOUTS.iter().map(|l| format!("{} ({})", l.id, l.grammar)).collect::<Vec<_>>().join(", ")));
    };
    match l.grammar {
        "montagna" => c.mountain.as_mut().ok_or("--layout: config/modules.toml non ha la montagna ([mountain])")?.force_layout = Some(l.index),
        "deserto" => c.desert.as_mut().ok_or("--layout: config/modules.toml non ha il deserto ([desert])")?.force_layout = Some(l.index),
        "campagna" => c.campagna.as_mut().ok_or("--layout: config/modules.toml non ha la campagna ([campagna])")?.force_layout = Some(l.index),
        "citta" => c.citta.as_mut().ok_or("--layout: config/modules.toml non ha la città ([citta])")?.force_layout = Some(l.index),
        g => return Err(format!("--layout {id}: grammatica {g} sconosciuta")),
    }
    Ok(())
}

/// Every look's `set` names values the stage has, of the right kind: a wrong one stops the game at its start.
///
/// ```
/// let mut c: rustline::world::modular::ModCfg = toml::from_str(&std::fs::read_to_string("config/modules.toml").unwrap()).unwrap();
/// assert!(rustline::world::modular::check_looks(&c).is_ok());
/// c.looks[0].set.insert("livello".into(), toml::Value::Float(4.0));
/// assert!(rustline::world::modular::check_looks(&c).is_err());
/// ```
pub fn check_looks(c: &ModCfg) -> Result<(), String> {
    for l in &c.looks {
        set_values(c, &l.set).map_err(|e| format!("aspetto {}: {e}", l.id))?;
    }
    Ok(())
}

/// The stage's values under the look a stage of `seed` takes.
fn looked(c: &ModCfg, seed: u64) -> ModCfg {
    with_look(c, look_of(c, seed))
}

/// What a tile holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lot {
    Open,
    River,
    Start,
    Exit,
    Ruins,
    Farm,
    Outpost,
    Trench,
    Wood,
    Field,
    Meadow,
    /// A depot of stores behind a wall with two gates (R7, the director's D3).
    Depot,
    /// A convoy's wreck in the open, off a road (R7, D3).
    Wreck,
    /// A checkpoint across the main road (M2).
    Checkpoint,
    /// A pond with a marsh round it (M2 group 3).
    Pond,
    /// A tall hill's ground (M2 group 4): a gentle side the tank climbs, a stepped rock face it does not.
    Hill,
    /// A ridge's ground (M2 group 4): sheer sides with flights of steps for the infantry, one ramp for the hulls.
    Ridge,
    /// A quarry (M2 group 4): a pit in benches, a haul ramp down to its floor.
    Quarry,
    /// A village's quarter round its square (M2 group 5): four tiles, the square at their shared corner.
    Borgo,
    /// A meadow flooded into a marsh (M2 group 7, the flooded look): shallow pools a hull wades, reeds.
    Marsh,
    /// A bluff walling an elongated stage's valley (M2 group 6): high ground no hull and no man climbs, wooded in patches.
    Bluff,
    /// A ruined petrol station by the crossroads (M2 group 5): its canopy, its shop, wrecks and fuel drums.
    Fuel,
}

/// What a rise of the ground is (M2 group 4).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RiseKind {
    /// A tall hill on a block of two by two tiles.
    Hill,
    /// A ridge along three tiles in a line.
    Ridge,
    /// A quarry in one tile.
    Quarry,
}

/// A rise or a pit of the ground (M2 group 4, rules R2 and R3 as the director revised them: "scarpate e crinali, ma
/// anche colline più alte", the heights in a range).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rise {
    /// What it is.
    pub kind: RiseKind,
    /// Its middle, metres: the hill's top, the ridge's crest midway, the quarry's floor.
    pub at: Vec2,
    /// Its height over the ground round it (a quarry: its depth), metres.
    pub h: f32,
    /// The hill's steep side, the ridge's axis toward its ramp's end, the quarry's ramp from its rim down.
    pub dir: Vec2,
    /// The ridge's crest from end to end, metres (the hill and the quarry: 0).
    pub len: f32,
}

/// A road of the stage: its points every 2 m, its class, whether it crosses the river at a ford.
#[derive(Clone, Debug)]
pub struct Way {
    pub pts: Vec<Vec2>,
    pub class: u32,
    pub ford: bool,
    /// M2: it crosses the river on an old stone bridge ...
    pub stone: bool,
    /// ... on a footbridge (a path for men) ...
    pub foot: bool,
    /// ... or up to a bridge fallen long ago from both banks.
    pub fallen: bool,
}

impl Way {
    fn new(pts: Vec<Vec2>, class: u32) -> Self {
        Self { pts, class, ford: false, stone: false, foot: false, fallen: false }
    }
    /// A road with no crossing of its own.
    pub(super) fn bare(pts: Vec<Vec2>, class: u32) -> Self {
        Self::new(pts, class)
    }
}

/// A stage's plan on its tiles, before anything is built.
#[derive(Clone, Debug)]
pub struct Layout {
    /// Tiles a side, a tile's side in metres, the stage's side in metres.
    pub g: usize,
    pub t: usize,
    pub side: usize,
    /// The look the stage takes (an index into `ModCfg::looks`).
    pub look: usize,
    /// The valley's columns, `c0..c1` (the whole grid on a square stage; bluffs outside them on an elongated one).
    pub c0: usize,
    /// See `c0`.
    pub c1: usize,
    /// Each tile's terrace level and lot, row by row (index `col + g * row`; row 0 the start's side).
    pub level: Vec<i32>,
    pub lot: Vec<Lot>,
    pub road_tile: Vec<bool>,
    /// The river's line every metre, its half width and its bend (signed curvature) at each point; empty: no river.
    pub river: Vec<Vec2>,
    pub half: Vec<f32>,
    pub bend: Vec<f32>,
    pub ways: Vec<Way>,
    pub start: Vec2,
    pub exit: Vec2,
    pub camp: Option<Vec2>,
    /// The ford's middle, if the stage has one.
    pub ford_at: Option<Vec2>,
    /// The depot's tile middle, the wreck's, and the checkpoint's place on the main road with the road's way there.
    pub depot: Option<Vec2>,
    /// See `depot`.
    pub wreck: Option<Vec2>,
    /// See `depot`; and the class of the road it stands on.
    pub checkpoint: Option<(Vec2, Vec2, u32)>,
    /// M2: the ford's track crosses on an old stone bridge (and `ford_at` is none).
    pub stone: bool,
    /// M2: where a fallen bridge's track meets the river, and a footbridge's path.
    pub fallen_at: Option<Vec2>,
    /// See `fallen_at`.
    pub foot_at: Option<Vec2>,
    /// M2 group 3: the branch's line (a second river or a stream), its half width, whether it is deep, and where its
    /// stepping stones cross a stream.
    pub branch: Vec<Vec2>,
    /// See `branch`.
    pub branch_half: f32,
    /// See `branch`.
    pub branch_deep: bool,
    /// See `branch`.
    pub stones_at: Option<Vec2>,
    /// M2 group 3: the canal along a tile edge, `[x, z from, z to]`, metres.
    pub canal: Option<[f32; 3]>,
    /// M2 group 3: the pond's tile.
    pub pond: Option<usize>,
    /// M2 group 4: the tall hill, the ridge and the quarry the stage has.
    pub rises: Vec<Rise>,
    /// M2 group 5: the village's square's middle, metres, if the stage has a village.
    pub borgo: Option<Vec2>,
    /// M2 group 5: the petrol station's tile, if the stage has one.
    pub fuel: Option<usize>,
    /// The mountain's escarpment, spur and gully, on a stage of its grammar.
    pub mount: Option<super::mountain::Mount>,
    /// The desert's dunes and wadi, on a stage of its grammar.
    pub sand: Option<super::desert::Sand>,
    /// The countryside's closed fields, on a «Bocage» stage of its grammar.
    pub farm: Option<super::bocage::Farmland>,
    /// The city's grammar's plan (design/citta.md), `None` under the others.
    pub town: Option<super::urban::Town>,
}

impl Layout {
    /// A plan with its lots and roads and nothing else: no terraces, water, rises or sites but the camp.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn bare(g: usize, t: usize, look: usize, lot: Vec<Lot>, road_tile: Vec<bool>, ways: Vec<Way>, start: Vec2, exit: Vec2, camp: Option<Vec2>) -> Self {
        Layout {
            g,
            t,
            side: g * t,
            look,
            c0: 0,
            c1: g,
            level: vec![0; g * g],
            lot,
            road_tile,
            river: Vec::new(),
            half: Vec::new(),
            bend: Vec::new(),
            ways,
            start,
            exit,
            camp,
            ford_at: None,
            depot: None,
            wreck: None,
            checkpoint: None,
            stone: false,
            fallen_at: None,
            foot_at: None,
            branch: Vec::new(),
            branch_half: 0.0,
            branch_deep: false,
            stones_at: None,
            canal: None,
            pond: None,
            rises: Vec::new(),
            borgo: None,
            fuel: None,
            mount: None,
            sand: None,
            farm: None,
            town: None,
        }
    }
    fn tile(&self, col: usize, row: usize) -> usize {
        col + self.g * row
    }
    /// A tile's middle, metres.
    pub fn mid(&self, col: usize, row: usize) -> Vec2 {
        Vec2::new((col * self.t) as f32 + self.t as f32 / 2.0, (row * self.t) as f32 + self.t as f32 / 2.0)
    }
}

/// Points every `step` metres along a polyline through `corners`.
pub(super) fn resample(corners: &[Vec2], step: f32) -> Vec<Vec2> {
    let mut out = vec![corners[0]];
    let mut carry = 0.0;
    for w in corners.windows(2) {
        let (a, b) = (w[0], w[1]);
        let len = a.distance(b);
        let mut s = step - carry;
        while s <= len {
            out.push(a + (b - a) * (s / len));
            s += step;
        }
        carry = len - (s - step);
    }
    if out.last().is_some_and(|l| l.distance(*corners.last().expect("corners")) > 0.2) {
        out.push(*corners.last().expect("corners"));
    }
    out
}

/// Chaikin's corner cutting, `k` times, the ends kept.
pub(super) fn chaikin(pts: &[Vec2], k: u32) -> Vec<Vec2> {
    let mut p = pts.to_vec();
    for _ in 0..k {
        let mut q = vec![p[0]];
        for w in p.windows(2) {
            q.push(w[0] * 0.75 + w[1] * 0.25);
            q.push(w[0] * 0.25 + w[1] * 0.75);
        }
        q.push(*p.last().expect("points"));
        p = q;
    }
    p
}

/// The stage of `seed`: its river, its roads, its terraces and its lots on the tiles.
pub fn plan(c: &ModCfg, seed: u64) -> Layout {
    let look = look_of(c, seed);
    let looked = with_look(c, look);
    let c = &looked;
    // the mountain's grammar: its own plan (design/montagna.md)
    if let (Some(mc), Some("montagna")) = (c.mountain.as_ref(), c.looks.get(look).and_then(|l| l.grammar.as_deref())) {
        return super::mountain::plan(c, mc, seed, look);
    }
    // the desert's grammar: its own plan (design/deserto.md)
    if let (Some(dc), Some("deserto")) = (c.desert.as_ref(), c.looks.get(look).and_then(|l| l.grammar.as_deref())) {
        return super::desert::plan(c, dc, seed, look);
    }
    // the countryside's grammar: «Bocage» (design/campagna.md), or the older plan below («Campi e fiume»)
    if let (Some(bc), Some("campagna")) = (c.campagna.as_ref(), c.looks.get(look).and_then(|l| l.grammar.as_deref()))
        && let Some(l) = super::bocage::plan(c, bc, seed, look)
    {
        return l;
    }
    // the city's grammar: its own plan (design/citta.md)
    if let (Some(uc), Some("citta")) = (c.citta.as_ref(), c.looks.get(look).and_then(|l| l.grammar.as_deref())) {
        return super::urban::plan(c, uc, seed, look);
    }
    // the stage's shape (its own roll, so a square stage's plan is the same as before): square, or elongated as a
    // valley down the middle of a square of its length
    let (g, c0, c1) = {
        let mut sr = LandRng::new((seed as u32) ^ 0x10a6_7a11);
        if sr.next_f64() < c.long_p {
            let g = c.long_tiles[0] + (sr.next_f64() * (c.long_tiles[1] - c.long_tiles[0] + 1) as f64) as usize;
            let w = (c.long_wide[0] + (sr.next_f64() * (c.long_wide[1] - c.long_wide[0] + 1) as f64) as usize).min(g);
            let c0 = (g - w) / 2 + usize::from((g - w) % 2 == 1 && sr.next_f64() < 0.5);
            (g, c0, c0 + w)
        } else {
            let g = c.tiles.max(5);
            (g, 0, g)
        }
    };
    let t = c.tile_m;
    let side = g * t;
    let mut rng = LandRng::new((seed as u32) ^ 0x6d0d_1e55);
    let mut r = move || rng.next_f64();
    let zc = |row: usize| (row * t) as f32 + t as f32 / 2.0;
    let xc = zc;
    // 1. the river: west to east, one tile a column, a bend now and then (never two in a row)
    let mut path: Vec<(usize, usize)> = Vec::new();
    if r() < c.river_p {
        let mut row = g / 2 - 1 + (r() * 3.0) as usize;
        let mut bent = false;
        for col in 0..g {
            path.push((col, row));
            if col >= c0 + 1 && col + 2 < c1 && !bent && r() < c.bend_p {
                let nr = if r() < 0.5 { row + 1 } else { row - 1 };
                if nr >= 2 && nr + 3 <= g {
                    row = nr;
                    path.push((col, row));
                    bent = true;
                    continue;
                }
            }
            bent = false;
        }
    }
    let straight = |k: usize| {
        let (c0, r0) = path[k];
        (k == 0 || path[k - 1] == (c0.wrapping_sub(1), r0)) && (k + 1 == path.len() || path[k + 1] == (c0 + 1, r0))
    };
    // the columns the river crosses on one straight tile: where a road may bridge or ford it
    let reaches: Vec<(usize, usize)> = (0..path.len()).filter(|&k| straight(k) && path.iter().filter(|q| q.0 == path[k].0).count() == 1).map(|k| path[k]).collect();
    let (rmin, rmax) = (path.iter().map(|q| q.1).min().unwrap_or(g / 2), path.iter().map(|q| q.1).max().unwrap_or(g / 2));
    // 2. the roads: the main road's column on a straight reach near the middle
    let mut cands: Vec<(usize, usize)> = reaches.iter().copied().filter(|q| q.0 >= c0 + 2 && q.0 + 3 <= c1).collect();
    cands.sort_by_key(|q| (q.0 as i32 - (c0 + c1) as i32 / 2).abs());
    let main_reach = cands.first().copied();
    let cm = main_reach.map_or((c0 + c1) / 2, |q| q.0);
    let fords: Vec<(usize, usize)> = reaches.iter().copied().filter(|q| q.0.abs_diff(cm) >= 2 && q.0 >= c0 + 1 && q.0 + 2 <= c1).collect();
    let ford_reach = if fords.is_empty() { None } else { Some(fords[(r() * fords.len() as f64) as usize % fords.len()]) };
    // M2 group 2: the ford's track on an old stone bridge on some stages; on two more reaches, two tiles from the
    // others, a bridge fallen long ago (its track runs to the water from both banks) and a footbridge for the men
    let stone = ford_reach.is_some() && r() < c.stone_chance;
    let mut taken: Vec<usize> = vec![cm];
    taken.extend(ford_reach.map(|f| f.0));
    let spare = |taken: &[usize], roll: f64, pick: f64| -> Option<(usize, usize)> {
        let ok: Vec<(usize, usize)> = reaches.iter().copied().filter(|q| q.0 >= c0 + 1 && q.0 + 2 <= c1 && taken.iter().all(|&t| t.abs_diff(q.0) >= 2)).collect();
        (roll < 1.0 && !ok.is_empty()).then(|| ok[(pick * ok.len() as f64) as usize % ok.len()])
    };
    let (roll, pick) = (r(), r());
    let fallen_reach = spare(&taken, if roll < c.fallen_chance { 0.0 } else { 1.0 }, pick);
    taken.extend(fallen_reach.map(|f| f.0));
    let (roll, pick) = (r(), r());
    let foot_reach = spare(&taken, if roll < c.foot_chance { 0.0 } else { 1.0 }, pick);
    // the secondary road two tiles off the river, on the side with room (the start's side first)
    let rs = if path.is_empty() {
        g / 2 - 1
    } else if rmin >= 3 && (rmax + 2 > g - 2 || r() < 0.6) {
        rmin - 2
    } else {
        rmax + 2
    };
    let south = rs < rmin;
    let mut ways = Vec::new();
    // the main road, a 45-degree jog in the half the secondary road leaves free
    let mut main_c = vec![Vec2::new(xc(cm), 0.0), Vec2::new(xc(cm), side as f32)];
    let mut start_col = cm;
    let mut exit_col = cm;
    if !path.is_empty() && r() < 0.6 {
        let d: i32 = if r() < 0.5 { 1 } else { -1 };
        let cj = (cm as i32 + d) as usize;
        let ok_col = cj >= c0 + 1 && cj + 2 <= c1 && ford_reach.is_none_or(|f| f.0 != cj);
        if ok_col && south && rmax + 4 <= g - 1 {
            // north half: from the bridge's column up to a jog, then on in the next column
            let jr = rmax + 2;
            main_c = vec![Vec2::new(xc(cm), 0.0), Vec2::new(xc(cm), zc(jr)), Vec2::new(xc(cj), zc(jr + 1)), Vec2::new(xc(cj), side as f32)];
            exit_col = cj;
        } else if ok_col && !south && rmin >= 4 {
            let jr = rmin - 3;
            main_c = vec![Vec2::new(xc(cj), 0.0), Vec2::new(xc(cj), zc(jr)), Vec2::new(xc(cm), zc(jr + 1)), Vec2::new(xc(cm), side as f32)];
            start_col = cj;
        }
    }
    ways.push(Way::new(resample(&main_c, 2.0), roads::MAIN));
    ways.push(Way::new(resample(&[Vec2::new(0.0, zc(rs)), Vec2::new(side as f32, zc(rs))], 2.0), roads::ROAD));
    let mut ford_at = None;
    let end = if south { side as f32 } else { 0.0 };
    if let Some((cf, rf)) = ford_reach {
        let mut w = Way::new(resample(&[Vec2::new(xc(cf), zc(rs)), Vec2::new(xc(cf), end)], 2.0), roads::TRACK);
        w.ford = !stone;
        w.stone = stone;
        ways.push(w);
        if !stone {
            ford_at = Some(Vec2::new(xc(cf), zc(rf)));
        }
    }
    let fallen_at = fallen_reach.map(|(cx, rx)| {
        let mut w = Way::new(resample(&[Vec2::new(xc(cx), zc(rs)), Vec2::new(xc(cx), end)], 2.0), roads::TRACK);
        w.fallen = true;
        ways.push(w);
        Vec2::new(xc(cx), zc(rx))
    });
    let foot_at = foot_reach.map(|(cx, rx)| {
        // the path from the road over the footbridge into the tile past the river
        let far = if south { zc((rx + 1).min(g - 1)) } else { zc(rx.saturating_sub(1)) };
        let mut w = Way::new(resample(&[Vec2::new(xc(cx), zc(rs)), Vec2::new(xc(cx), far)], 2.0), roads::TRACK);
        w.foot = true;
        ways.push(w);
        Vec2::new(xc(cx), zc(rx))
    });
    let mut road_tile = vec![false; g * g];
    for w in &ways {
        for p in &w.pts {
            let (col, row) = ((p.x / t as f32) as usize, (p.y / t as f32) as usize);
            road_tile[col.min(g - 1) + g * row.min(g - 1)] = true;
        }
    }
    // the tiles a road crosses askew (the main road's 45-degree jog): no village round a square on them
    let mut askew = vec![false; g * g];
    for w in &ways {
        for pq in w.pts.windows(2) {
            let d = pq[1] - pq[0];
            if d.x.abs() > 0.1 && d.y.abs() > 0.1 {
                let (col, row) = ((pq[0].x / t as f32) as usize, (pq[0].y / t as f32) as usize);
                askew[col.min(g - 1) + g * row.min(g - 1)] = true;
            }
        }
    }
    // the river's line: tile middles strayed (not on the reaches the roads cross), the edges between tiles, smoothed
    let mut river = Vec::new();
    let (mut half, mut bend) = (Vec::new(), Vec::new());
    if !path.is_empty() {
        let crossed = |q: (usize, usize)| main_reach == Some(q) || ford_reach == Some(q) || fallen_reach == Some(q) || foot_reach == Some(q);
        // a bend's two tiles give no middle of their own: the line cuts across them at 45 degrees, from edge to edge
        let in_bend = |k: usize| (k + 1 < path.len() && path[k + 1].0 == path[k].0) || (k > 0 && path[k - 1].0 == path[k].0);
        let mut corners = vec![Vec2::new(0.0, zc(path[0].1))];
        for (k, &q) in path.iter().enumerate() {
            let m = Vec2::new(xc(q.0), zc(q.1));
            let mut stray = || if crossed(q) { Vec2::ZERO } else { Vec2::new((r() as f32 - 0.5) * 2.0 * c.sway_m, (r() as f32 - 0.5) * 2.0 * c.sway_m) };
            if !in_bend(k) {
                corners.push(m + stray());
            }
            if k + 1 < path.len() {
                let nx = path[k + 1];
                let edge = (m + Vec2::new(xc(nx.0), zc(nx.1))) / 2.0;
                let quiet = crossed(q) || crossed(nx);
                corners.push(edge + if quiet { Vec2::ZERO } else { stray() * 0.5 });
            }
        }
        corners.push(Vec2::new(side as f32, zc(path.last().expect("a river").1)));
        river = resample(&chaikin(&corners, 4), 1.0);
        let ns = (seed as i32) ^ 0x51;
        let (w0, w1) = (c.river_w_m[0], c.river_w_m[1]);
        for (k, p) in river.iter().enumerate() {
            let v = fbm(f64::from(p.x) / 34.0, f64::from(p.y) / 34.0, ns, 2) as f32;
            half.push((w0 + (w1 - w0) * v.clamp(0.0, 1.0)) / 2.0);
            let a = river[k.saturating_sub(3)];
            let b = river[(k + 3).min(river.len() - 1)];
            let d0 = (*p - a).normalize_or_zero();
            let d1 = (b - *p).normalize_or_zero();
            bend.push(d0.perp_dot(d1));
        }
    }
    // M2 group 3: a branch from the river to the near edge in a column of its own, across the secondary road (which
    // bridges it): a second river or a stream, its stepping stones a tile off the road
    let (mut branch, mut branch_tiles, mut branch_half, mut branch_deep, mut stones_at) = (Vec::new(), Vec::new(), 0.0f32, false, None);
    if !path.is_empty() && r() < c.branch_p {
        let mut busy = vec![cm, start_col, exit_col];
        busy.extend(ford_reach.map(|f| f.0));
        busy.extend(fallen_reach.map(|f| f.0));
        busy.extend(foot_reach.map(|f| f.0));
        let cols: Vec<usize> = (c0 + 1..c1 - 1).filter(|&cx| !busy.contains(&cx)).collect();
        let pick = r();
        if let Some(&bc) = cols.get((pick * cols.len() as f64) as usize % cols.len().max(1)) {
            let rows: Vec<usize> = path.iter().filter(|q| q.0 == bc).map(|q| q.1).collect();
            let rr = if south { *rows.iter().min().expect("the river crosses every column") } else { *rows.iter().max().expect("the river crosses every column") };
            let span: Vec<usize> = if south { (0..rr).rev().collect() } else { (rr + 1..g).collect() };
            branch_deep = r() < c.branch_deep_p;
            let w = if branch_deep { c.branch_w_m } else { c.stream_w_m };
            branch_half = (w[0] + (w[1] - w[0]) * r() as f32) / 2.0;
            // it springs from the river's own line, then winds to the edge: a smooth sideways wander (two scales of
            // noise, up to `branch_wander_m`) that dies away at the road so the bridge takes it square (the director,
            // 2026-12-12: a stream that does not leave the river and runs straight along the grid is a canal)
            let from = Vec2::new(xc(bc), zc(rr));
            let spring = river.iter().copied().min_by(|a, b| a.distance(from).total_cmp(&b.distance(from))).unwrap_or(from);
            for &row in &span {
                branch_tiles.push(bc + g * row);
            }
            let end_z = if south { 0.0 } else { side as f32 };
            let road_z = zc(rs);
            let (n1, n2) = ((seed as i32) ^ 0x3b1, (seed as i32) ^ 0x3b2);
            let mut corners = vec![spring];
            let steps = ((end_z - spring.y).abs() / 4.0).ceil() as usize;
            for k in 1..=steps {
                let z = spring.y + (end_z - spring.y) * k as f32 / steps as f32;
                let wander = (fbm(f64::from(z) / 46.0, 3.7, n1, 2) as f32 - 0.5) * 2.0 + 0.45 * (fbm(f64::from(z) / 17.0, 9.1, n2, 2) as f32 - 0.5) * 2.0;
                let calm = ((z - road_z).abs() / 14.0).clamp(0.0, 1.0);
                let calm = calm * calm * (3.0 - 2.0 * calm);
                // from the spring the line eases out of the river's own place into its column
                let leave = ((z - spring.y).abs() / 24.0).clamp(0.0, 1.0);
                let x = spring.x + (xc(bc) + wander * c.branch_wander_m * calm - spring.x) * leave;
                corners.push(Vec2::new(x, z));
            }
            branch = resample(&chaikin(&corners, 4), 1.0);
            if !branch_deep {
                // a tile off the road and two off the river (its wide water must not reach the stones' line)
                let row = span.iter().copied().find(|&row| row.abs_diff(rs) == 1 && row.abs_diff(rr) >= 2).or_else(|| span.iter().copied().find(|&row| row != rs && row.abs_diff(rr) >= 2));
                stones_at = row.and_then(|row| branch.iter().copied().min_by(|a, b| a.distance(Vec2::new(xc(bc), zc(row))).total_cmp(&b.distance(Vec2::new(xc(bc), zc(row))))));
            }
        }
    }
    // 3. the terraces: level 0 along the river and its neighbours, hills elsewhere, never two levels at once
    let mut level = vec![0i32; g * g];
    let mut flat = vec![false; g * g];
    for &(col, row) in path.iter().chain(branch_tiles.iter().map(|&i| (i % g, i / g)).collect::<Vec<_>>().iter()) {
        for dz in -1i32..=1 {
            for dx in -1i32..=1 {
                let (x, z) = (col as i32 + dx, row as i32 + dz);
                if x >= 0 && z >= 0 && (x as usize) < g && (z as usize) < g {
                    flat[x as usize + g * z as usize] = true;
                }
            }
        }
    }
    let hills = c.hills[0] + (r() * f64::from(c.hills[1] - c.hills[0] + 1)) as u32;
    for _ in 0..hills {
        for _try in 0..30 {
            let (hx, hz) = (c0 + (r() * (c1 - c0) as f64) as usize, 1 + (r() * (g - 2) as f64) as usize);
            let i = hx.min(g - 1) + g * hz.min(g - 2);
            if flat[i] || road_tile[i] {
                continue;
            }
            let rad = c.hill_r[0] + (c.hill_r[1] - c.hill_r[0]) * r() as f32;
            for z in 0..g {
                for x in 0..g {
                    let d = ((x as f32 - hx as f32).powi(2) + (z as f32 - hz as f32).powi(2)).sqrt();
                    let j = x + g * z;
                    if flat[j] || d > rad {
                        continue;
                    }
                    // the mountain's hills in rings, a terrace a tile in from their rim; elsewhere a second terrace
                    // only in a wide hill's middle tile
                    let top = if road_tile[j] {
                        1
                    } else if c.terrace_max >= 3 {
                        (1 + i32::from(d < rad - 0.9) + i32::from(d < rad - 1.9)).min(c.terrace_max)
                    } else if d < 0.75 && rad >= 1.6 {
                        2
                    } else {
                        1
                    };
                    level[j] = level[j].max(top);
                }
            }
            break;
        }
    }
    for i in 0..g * g {
        if road_tile[i] {
            level[i] = level[i].min(1);
        }
    }
    for _ in 0..4 {
        for z in 0..g {
            for x in 0..g {
                let i = x + g * z;
                let mut lo = level[i];
                for (dx, dz) in [(1i32, 0i32), (-1, 0), (0, 1), (0, -1)] {
                    let (a, b) = (x as i32 + dx, z as i32 + dz);
                    if a >= 0 && b >= 0 && (a as usize) < g && (b as usize) < g {
                        lo = lo.min(level[a as usize + g * b as usize] + 1);
                    }
                }
                level[i] = lo;
            }
        }
    }
    // 4. the lots
    let mut lot = vec![Lot::Open; g * g];
    for &(col, row) in &path {
        lot[col + g * row] = Lot::River;
    }
    for &i in &branch_tiles {
        lot[i] = Lot::River;
    }
    // M2 group 6: an elongated stage's bluffs on both sides of the valley, but where the river's gorge and the roads'
    // cuttings go through them
    for row in 0..g {
        for col in (0..c0).chain(c1..g) {
            let i = col + g * row;
            if lot[i] == Lot::Open && !road_tile[i] {
                lot[i] = Lot::Bluff;
                level[i] = c.bluff_levels;
            }
        }
    }
    // M2 group 3: a canal from the river on the far bank, along a tile edge between two columns no road takes, on the
    // river's terrace (level 0) as far as it goes, two tiles at most
    let mut canal = None;
    if !path.is_empty() && r() < c.canal_p {
        let mut busy = vec![cm, start_col, exit_col];
        busy.extend(ford_reach.map(|f| f.0));
        busy.extend(fallen_reach.map(|f| f.0));
        busy.extend(foot_reach.map(|f| f.0));
        let edges: Vec<usize> = (c0 + 2..c1 - 1).filter(|&e| !busy.contains(&(e - 1)) && !busy.contains(&e)).collect();
        let pick = r();
        if let Some(&e) = edges.get((pick * edges.len() as f64) as usize % edges.len().max(1)) {
            let rows: Vec<usize> = path.iter().filter(|q| q.0 == e - 1 || q.0 == e).map(|q| q.1).collect();
            let (rlo, rhi) = (*rows.iter().min().expect("rows"), *rows.iter().max().expect("rows"));
            let mut len = 0usize;
            for k in 1..=2usize {
                let row = if south { rhi + k } else { rlo.wrapping_sub(k) };
                if row >= g || level[e - 1 + g * row] != 0 || level[e + g * row] != 0 || lot[e - 1 + g * row] != Lot::Open || lot[e + g * row] != Lot::Open {
                    break;
                }
                len = k;
            }
            if len > 0 {
                let x = (e * t) as f32;
                let (z0, z1) = if south { (zc(rhi), zc(rhi + len) + t as f32 * 0.3) } else { (zc(rlo - len) - t as f32 * 0.3, zc(rlo)) };
                canal = Some([x, z0, z1]);
            }
        }
    }
    lot[start_col] = Lot::Start;
    lot[exit_col + g * (g - 1)] = Lot::Exit;
    let free = |lot: &[Lot], i: usize| lot[i] == Lot::Open;
    // M2 group 6: a tile not against an elongated stage's bluffs (a square stage has none: every tile is)
    let off_bluff = |i: usize| (c0 == 0 || i % g > c0) && (c1 == g || i % g + 1 < c1);
    // the raiders' outpost over the bridge on the far bank, on a tile beside the main road
    let far_row = |col: usize| -> Option<usize> {
        let rows = path.iter().filter(|q| q.0 == col).map(|q| q.1);
        let v = if south { rows.max()? + 1 } else { rows.min()?.checked_sub(1)? };
        (v < g).then_some(v)
    };
    let mut camp = None;
    if let Some(row) = far_row(cm) {
        for dc in [1i32, -1] {
            let col = cm as i32 + dc;
            if col < 0 || col as usize >= g {
                continue;
            }
            let i = col as usize + g * row;
            if free(&lot, i) && !road_tile[i] {
                lot[i] = Lot::Outpost;
                camp = Some(Vec2::new(xc(col as usize), zc(row)));
                break;
            }
        }
    }
    if let (Some((cf, _)), Some(row)) = (ford_reach, ford_reach.and_then(|f| far_row(f.0))) {
        for dc in [1i32, -1] {
            let col = cf as i32 + dc;
            if col >= 0 && (col as usize) < g && free(&lot, col as usize + g * row) {
                lot[col as usize + g * row] = Lot::Trench;
                break;
            }
        }
    }
    // ruins round the crossroads of the main and the secondary road
    for (dc, dr) in [(1i32, 0i32), (-1, 0), (0, 1), (0, -1), (1, 1), (-1, -1), (1, -1), (-1, 1)] {
        let (col, row) = (cm as i32 + dc, rs as i32 + dr);
        if col < 0 || row < 0 || col as usize >= g || row as usize >= g {
            continue;
        }
        let i = col as usize + g * row as usize;
        if free(&lot, i) && r() < if dc == 0 || dr == 0 { 0.85 } else { 0.4 } {
            lot[i] = Lot::Ruins;
        }
    }
    // the points of interest (R7, the director's D3): a depot beside a road, a wreck in the open off one, apart from
    // each other and from the camp, never by the start or the exit
    let beside_road = |i: usize| {
        let (x, z) = ((i % g) as i32, (i / g) as i32);
        !road_tile[i]
            && [(1i32, 0i32), (-1, 0), (0, 1), (0, -1)].iter().any(|(dx, dz)| {
                let (a, b) = (x + dx, z + dz);
                a >= 0 && b >= 0 && (a as usize) < g && (b as usize) < g && road_tile[a as usize + g * b as usize]
            })
    };
    let apart = |i: usize, j: usize| ((i % g) as i32 - (j % g) as i32).abs().max(((i / g) as i32 - (j / g) as i32).abs()) >= 2;
    let camp_tile = camp.map(|v| (v.x as usize / t).min(g - 1) + g * (v.y as usize / t).min(g - 1));
    let mut pois: Vec<usize> = camp_tile.into_iter().collect();
    let mut depot = None;
    let mut wreck = None;
    for which in [Lot::Depot, Lot::Wreck] {
        // off the map's edge columns too: a yard on the edge once had no room for its warehouse (seed 12)
        let cands: Vec<usize> = (0..g * g).filter(|&i| free(&lot, i) && beside_road(i) && i / g >= 2 && i / g + 2 < g && i % g >= c0 + 1 && i % g + 1 < c1 && pois.iter().all(|&j| apart(i, j))).collect();
        if let Some(&i) = cands.get((r() * cands.len() as f64) as usize) {
            lot[i] = which;
            pois.push(i);
            let m = Vec2::new(xc(i % g), zc(i / g));
            if which == Lot::Depot {
                depot = Some(m);
            } else {
                wreck = Some(m);
            }
        }
    }
    // the checkpoint: on a straight of the main road, a row off the water, off the start's and the exit's rows, apart
    // from the camp and the other points
    // (the secondary road when the main one has no such straight)
    let mut checkpoint = None;
    for wi in 0..ways.len().min(2) {
        let pts = &ways[wi].pts;
        let ok: Vec<usize> = (2..pts.len().saturating_sub(2))
            .filter(|&k| {
                let q = pts[k];
                let (col, row) = ((q.x as usize / t).min(g - 1), (q.y as usize / t).min(g - 1));
                let along = (pts[k + 2] - pts[k - 2]).normalize_or_zero();
                let straight = along.x.abs() < 0.01 || along.y.abs() < 0.01;
                let mid = if along.x.abs() < 0.01 { (q.y - zc(row)).abs() < 6.0 } else { (q.x - xc(col)).abs() < 6.0 };
                straight && mid && row >= 1 && row + 2 <= g && col >= c0 + 1 && col + 2 <= c1 && path.iter().all(|pq| pq.1.abs_diff(row) >= 2 || pq.0.abs_diff(col) >= 2) && pois.iter().all(|&j| apart(col + g * row, j))
            })
            .collect();
        if let Some(&k) = ok.get((r() * ok.len() as f64) as usize) {
            let q = pts[k];
            let i = (q.x as usize / t).min(g - 1) + g * (q.y as usize / t).min(g - 1);
            lot[i] = Lot::Checkpoint;
            checkpoint = Some((q, (pts[k + 2] - pts[k - 2]).normalize_or(Vec2::Y), ways[wi].class));
            break;
        }
    }
    // M2 group 4: a tall hill on two by two tiles, a ridge on three in a line, a quarry in one: off the water's flat,
    // the roads, the start's and the exit's rows, the points of interest, each on tiles of one level (their own dice,
    // so the stages before them keep their draws)
    let mut rises = Vec::new();
    // the tiles a hull reaches: from the roads (which ramp from terrace to terrace) over tiles of one level, never
    // across the water or up a bluff; a rise stands only where a hull gets to its foot (the mountain's 4 m terraces left
    // hills on plateaus no hull reaches, seeds 4, 28, 31, 33, 39)
    let mut reach = road_tile.clone();
    let mut todo: Vec<usize> = (0..g * g).filter(|&i| reach[i]).collect();
    while let Some(i) = todo.pop() {
        let (x, z) = ((i % g) as i32, (i / g) as i32);
        for (dx, dz) in [(1i32, 0i32), (-1, 0), (0, 1), (0, -1)] {
            let (a, b) = (x + dx, z + dz);
            if a < 0 || b < 0 || a as usize >= g || b as usize >= g {
                continue;
            }
            let j = a as usize + g * b as usize;
            if !reach[j] && level[j] == level[i] && !matches!(lot[j], Lot::River | Lot::Bluff) {
                reach[j] = true;
                todo.push(j);
            }
        }
    }
    {
        let mut rr = LandRng::new((seed as u32) ^ 0x4155_0e5e);
        let mut r2 = move || rr.next_f64();
        let block_tile = checkpoint.map(|(q, _, _)| (q.x as usize / t).min(g - 1) + g * (q.y as usize / t).min(g - 1));
        let ok = |lot: &[Lot], i: usize| free(lot, i) && off_bluff(i) && !road_tile[i] && !flat[i] && i / g >= 1 && i / g + 1 < g && pois.iter().chain(block_tile.iter()).all(|&j| apart(i, j));
        let pick = |cands: Vec<Vec<usize>>, v: f64| -> Option<Vec<usize>> { (!cands.is_empty()).then(|| cands[(v * cands.len() as f64) as usize % cands.len()].clone()) };
        let even = |tiles: &[usize]| tiles.iter().all(|&i| level[i] == level[tiles[0]]);
        // the hill
        if r2() < c.hill_p {
            let cands: Vec<Vec<usize>> = (0..g - 1).flat_map(|z| (0..g - 1).map(move |x| vec![x + g * z, x + 1 + g * z, x + g * (z + 1), x + 1 + g * (z + 1)])).filter(|b| b.iter().all(|&i| ok(&lot, i)) && even(b) && b.iter().all(|&i| reach[i])).collect();
            if let Some(b) = pick(cands, r2()) {
                for &i in &b {
                    lot[i] = Lot::Hill;
                }
                let at = Vec2::new(((b[0] % g + 1) * t) as f32, ((b[0] / g + 1) * t) as f32);
                let h = c.hill_h_m[0] + (c.hill_h_m[1] - c.hill_h_m[0]) * r2() as f32;
                let a = (r2() * 8.0).floor() as f32 * std::f32::consts::FRAC_PI_4;
                rises.push(Rise { kind: RiseKind::Hill, at, h, dir: Vec2::new(a.sin(), a.cos()), len: 0.0 });
            }
        }
        // the ridge
        if r2() < c.ridge_p {
            let mut cands: Vec<Vec<usize>> = Vec::new();
            for z in 0..g {
                for x in 0..g {
                    if x + 2 < g {
                        cands.push(vec![x + g * z, x + 1 + g * z, x + 2 + g * z]);
                    }
                    if z + 2 < g {
                        cands.push(vec![x + g * z, x + g * (z + 1), x + g * (z + 2)]);
                    }
                }
            }
            // the ramp comes down past one end onto the tile beyond it: that tile on the ridge's own terrace (a terrace's
            // step at the ramp's foot leaves the hulls no way up), not the river's, not a bluff's
            let foot_ok = |lot: &[Lot], end: usize, prev: usize| {
                let (x, z) = (2 * (end % g) as i32 - (prev % g) as i32, 2 * (end / g) as i32 - (prev / g) as i32);
                x >= 0 && z >= 0 && (x as usize) < g && (z as usize) < g && {
                    let j = x as usize + g * z as usize;
                    level[j] == level[end] && reach[j] && !matches!(lot[j], Lot::River | Lot::Bluff | Lot::Hill | Lot::Quarry)
                }
            };
            cands.retain(|b| b.iter().all(|&i| ok(&lot, i)) && even(b) && (foot_ok(&lot, b[2], b[1]) || foot_ok(&lot, b[0], b[1])) && rises.iter().all(|rz: &Rise| b.iter().all(|&i| Vec2::new(xc(i % g), zc(i / g)).distance(rz.at) > 1.5 * t as f32)));
            if let Some(b) = pick(cands, r2()) {
                let (to_e, to_a) = (foot_ok(&lot, b[2], b[1]), foot_ok(&lot, b[0], b[1]));
                for &i in &b {
                    lot[i] = Lot::Ridge;
                }
                let (a, e) = (Vec2::new(xc(b[0] % g), zc(b[0] / g)), Vec2::new(xc(b[2] % g), zc(b[2] / g)));
                let h = c.ridge_h_m[0] + (c.ridge_h_m[1] - c.ridge_h_m[0]) * r2() as f32;
                let toward_e = if to_e && to_a { r2() < 0.5 } else { to_e };
                let axis = if toward_e { (e - a).normalize() } else { (a - e).normalize() };
                rises.push(Rise { kind: RiseKind::Ridge, at: (a + e) / 2.0, h, dir: axis, len: 3.0 * t as f32 - 2.0 * c.ridge_end_m });
            }
        }
        // the quarry
        if r2() < c.quarry_p {
            // its tile's neighbours on its own terrace: a lower one beside it once left its floor 1.2 m under the
            // ground round it, a step out for a hull (seed 13)
            let level_round = |i: usize| (-1i32..=1).all(|dz| (-1i32..=1).all(|dx| {
                let (x, z) = ((i % g) as i32 + dx, (i / g) as i32 + dz);
                x < 0 || z < 0 || x as usize >= g || z as usize >= g || level[x as usize + g * z as usize] == level[i]
            }));
            let cands: Vec<Vec<usize>> = (0..g * g).filter(|&i| ok(&lot, i) && level_round(i) && i % g >= c0 + 1 && i % g + 1 < c1 && rises.iter().all(|rz: &Rise| Vec2::new(xc(i % g), zc(i / g)).distance(rz.at) > 1.5 * t as f32)).map(|i| vec![i]).collect();
            if let Some(b) = pick(cands, r2()) {
                lot[b[0]] = Lot::Quarry;
                let h = c.quarry_depth_m[0] + (c.quarry_depth_m[1] - c.quarry_depth_m[0]) * r2() as f32;
                let a = (r2() * 4.0).floor() as f32 * std::f32::consts::FRAC_PI_2;
                rises.push(Rise { kind: RiseKind::Quarry, at: Vec2::new(xc(b[0] % g), zc(b[0] / g)), h, dir: Vec2::new(a.sin(), a.cos()).round(), len: 0.0 });
            }
        }
    }
    // M2 group 5 (its own dice, so the stages before it keep their draws): a petrol station on a corner of the
    // crossroads; a village of four tiles round a square, beside a road, on one terrace
    let (mut borgo, mut fuel) = (None, None);
    {
        let mut rr = LandRng::new((seed as u32) ^ 0x8040_6070);
        let mut r3 = move || rr.next_f64();
        if r3() < c.fuel_p {
            // a corner of the crossroads, between its two roads: the tiles beside it have a road down their middle
            // and no room for the forecourt (seed 1)
            let by: Vec<usize> = [(1i32, 1i32), (-1, -1), (1, -1), (-1, 1)]
                .iter()
                .filter_map(|&(dc, dr)| {
                    let (col, row) = (cm as i32 + dc, rs as i32 + dr);
                    (col >= 0 && row >= 0 && (col as usize) < g && (row as usize) < g).then(|| col as usize + g * row as usize)
                })
                .filter(|&i| lot[i] == Lot::Ruins || (free(&lot, i) && !road_tile[i]))
                .collect();
            if let Some(&i) = by.get((r3() * by.len() as f64) as usize) {
                lot[i] = Lot::Fuel;
                fuel = Some(i);
            }
        }
        // a settlement of the faction holding the sector (design/fazioni.md 3.1): the village always (the roll still
        // drawn, so the stages after it keep their draws)
        if r3() < if c.settle.as_deref() == Some("coloni") { 1.0 } else { c.borgo_p } {
            let block_tile = checkpoint.map(|(q, _, _)| (q.x as usize / t).min(g - 1) + g * (q.y as usize / t).min(g - 1));
            // a road may cross its quarters (a village stands on its road): its houses keep off the carriageway
            let ok = |i: usize| free(&lot, i) && off_bluff(i) && !askew[i] && !flat[i] && i / g >= 1 && i / g + 1 < g && pois.iter().chain(block_tile.iter()).all(|&j| apart(i, j)) && rises.iter().all(|rz: &Rise| Vec2::new(xc(i % g), zc(i / g)).distance(rz.at) > 1.5 * t as f32);
            // one road through the village at most (two crossing in it left it five houses, seed 3 flooded)
            let blocks = |ok: &dyn Fn(usize) -> bool| -> Vec<[usize; 4]> {
                (0..g - 1)
                    .flat_map(|z| (0..g - 1).map(move |x| [x + g * z, x + 1 + g * z, x + g * (z + 1), x + 1 + g * (z + 1)]))
                    .filter(|b| b.iter().all(|&i| ok(i) && level[i] == level[b[0]]) && b.iter().any(|&i| road_tile[i] || beside_road(i)) && b.iter().filter(|&&i| road_tile[i]).count() <= 2)
                    .collect()
            };
            let mut cands = blocks(&ok);
            // a faction's settlement must stand (design/fazioni.md 3.1): with no such place, one nearer the other places
            // of interest and on askew ground will do
            if cands.is_empty() && c.settle.as_deref() == Some("coloni") {
                cands = blocks(&|i: usize| free(&lot, i) && off_bluff(i) && !flat[i] && i / g >= 1 && i / g + 1 < g);
            }
            if let Some(b) = cands.get((r3() * cands.len() as f64) as usize) {
                for &i in b {
                    lot[i] = Lot::Borgo;
                }
                borgo = Some(Vec2::new(((b[0] % g + 1) * t) as f32, ((b[0] / g + 1) * t) as f32));
            }
        }
    }
    // an outpost on the highest terrace if none stands yet (two tiles from the depot, the wreck and the checkpoint),
    // woods on the other tops
    let block = checkpoint.map(|(q, _, _)| (q.x as usize / t).min(g - 1) + g * (q.y as usize / t).min(g - 1));
    for i in 0..g * g {
        if level[i] == 2 && free(&lot, i) {
            lot[i] = if camp.is_none() && pois.iter().chain(block.iter()).all(|&j| apart(i, j)) {
                camp = Some(Vec2::new(xc(i % g), zc(i / g)));
                Lot::Outpost
            } else {
                Lot::Wood
            };
        }
    }
    // M2 group 3: a pond on a lot off the roads and the water, off the map's edge
    let mut pond = None;
    if r() < c.pond_p {
        let near_water = |i: usize| {
            let (x, z) = ((i % g) as i32, (i / g) as i32);
            (-1..=1).any(|dz| (-1..=1).any(|dx| {
                let (a, b) = (x + dx, z + dz);
                a >= 0 && b >= 0 && (a as usize) < g && (b as usize) < g && lot[a as usize + g * b as usize] == Lot::River
            }))
        };
        let cands: Vec<usize> = (0..g * g).filter(|&i| free(&lot, i) && !road_tile[i] && !near_water(i) && i % g >= c0 + 1 && i % g + 1 < c1 && i / g >= 1 && i / g + 1 < g).collect();
        let pick = r();
        if let Some(&i) = cands.get((pick * cands.len() as f64) as usize % cands.len().max(1)) {
            lot[i] = Lot::Pond;
            pond = Some(i);
        }
    }
    let w = &c.lots;
    let total = w.ruins + w.farm + w.wood + w.field + w.meadow;
    for i in 0..g * g {
        if !free(&lot, i) {
            continue;
        }
        let mut v = r() * total;
        let mut pick = Lot::Meadow;
        for (k, l) in [(w.ruins, Lot::Ruins), (w.farm, Lot::Farm), (w.wood, Lot::Wood), (w.field, Lot::Field), (w.meadow, Lot::Meadow)] {
            if v < k {
                pick = l;
                break;
            }
            v -= k;
        }
        if pick == Lot::Meadow && !road_tile[i] && c.looks.get(look).is_some_and(|l| l.marsh_p > 0.0) && r() < c.looks[look].marsh_p {
            pick = Lot::Marsh;
        }
        lot[i] = pick;
    }
    let start = Vec2::new(xc(start_col) + 12.0, 16.0);
    let exit = Vec2::new(xc(exit_col) + 12.0, side as f32 - 16.0);
    Layout { g, t, side, look, c0, c1, level, lot, road_tile, river, half, bend, ways, start, exit, camp, ford_at, depot, wreck, checkpoint, stone, fallen_at, foot_at, branch, branch_half, branch_deep, stones_at, canal, pond, rises, borgo, fuel, mount: None, sand: None, farm: None, town: None }
}

/// How high the ground of rise `rz` stands over its tiles' terraces at `p` (a quarry: negative, its depth), metres,
/// and whether `p` is on it at all.
pub fn rise_height(c: &ModCfg, rz: &Rise, p: Vec2, seed: u64) -> Option<f32> {
    let v = p - rz.at;
    match rz.kind {
        RiseKind::Hill => {
            // a dome, gentle on one side (the tank climbs it), stepped rock on the side `dir` (nobody climbs a step)
            let d = v.length();
            let s = if d > 1e-3 { v.dot(rz.dir) / d } else { 0.0 };
            let k = ((s + 0.2) / 0.8).clamp(0.0, 1.0);
            let k = k * k * (3.0 - 2.0 * k);
            let wob = 1.0 + 0.16 * (fbm(f64::from(p.x) / 13.0, f64::from(p.y) / 13.0, (seed as i32) ^ 0x4161, 2) as f32 - 0.5) * 2.0;
            let r = (c.hill_r_m[0] + (c.hill_r_m[1] - c.hill_r_m[0]) * k) * wob;
            if d >= r {
                return None;
            }
            // a steady ramp to a flat top (S1: a dome's middle reached 75 %, past the 72 % a hull climbs, seed 37)
            let mut h = (rz.h * (r - d) / (0.8 * r)).clamp(0.0, rz.h);
            if k > 0.5 {
                // the steps counted down from the top, so its plateau stays whole and its first fall is a full step
                h = (rz.h - ((rz.h - h) / c.hill_step_m).ceil() * c.hill_step_m).max(0.0);
            }
            Some(h)
        }
        RiseKind::Ridge => {
            // a crest of `h` along `dir`, winding (nature curved: its axis bends, its width swells and narrows), its
            // sides and its rounded far end falling sheer, a ramp down its `dir` end
            let side = rz.dir.perp();
            let s = (seed as i32) ^ 0x4162;
            let half = rz.len / 2.0;
            let (u, w) = (v.dot(rz.dir), v.dot(side) - ridge_bend(c, u_of(v, rz), half, s));
            let wide = ridge_wide(c, u, s);
            let crest = if u > half - c.ridge_ramp_m { rz.h * ((half - u) / c.ridge_ramp_m).clamp(0.0, 1.0) } else { rz.h };
            let h = crest - (w.abs() - wide).max(0.0).hypot((-half - u).max(0.0)) * c.ridge_fall;
            // a flight of steps for the infantry down each side now and then, two metres wide, landings under a metre
            let landings = ((rz.h / 0.95).ceil() - 1.0).max(1.0);
            let mut uk = -half + 10.0;
            while uk + 2.0 < half - c.ridge_ramp_m - 4.0 {
                let wk = ridge_wide(c, uk, s);
                let j = (w.abs() - wk).floor();
                if u >= uk && u < uk + 2.0 && j >= 0.0 && j < landings {
                    return Some(rz.h * (landings - j) / (landings + 1.0));
                }
                uk += c.ridge_stairs_m;
            }
            (h > 0.0).then_some(h)
        }
        RiseKind::Quarry => {
            // a square pit in benches, its floor at `h`; a haul ramp down along one side, from its rim at `-dir`
            let side = rz.dir.perp();
            let (a, b) = (v.dot(rz.dir), v.dot(side));
            let (pp, rw, bw) = (c.quarry_half_m, c.quarry_ramp_w_m, c.quarry_bench_w_m);
            if a.abs() > pp || b.abs() > pp {
                return None;
            }
            // the rim falls `quarry_rim_m` (sheer to a hull and to a man climbing out, the ground's cells blended), the
            // benches below it lower, down to the floor
            let benches = ((rz.h - c.quarry_rim_m) / c.quarry_bench_m).ceil().max(1.0);
            let inner = benches * bw;
            let bench = |inset: f32| (c.quarry_rim_m + c.quarry_bench_m * (inset / bw).floor()).min(rz.h);
            let depth = if b < -pp + rw {
                let a_floor = pp - inner - rw;
                if a <= a_floor { rz.h * ((a + pp) / (a_floor + pp)).clamp(0.0, 1.0) } else { bench(pp - a.abs()) }
            } else {
                bench((pp - a.abs()).min(pp - b).min(b + pp - rw + inner))
            };
            Some(-depth)
        }
    }
}

/// Repaints quarry `rz`'s ground in `world`: the top voxel of each column inside its pit, if `soft` (soil, sand,
/// grass), turns `rock`, and `track` on its haul ramp's strip, so the one way down for a hull shows from above.
fn paint_quarry(world: &mut VoxelWorld, c: &ModCfg, rz: &Rise, voxel_m: f32, soft: &[Option<u8>], rock: u8, track: u8) -> Result<(), super::brickmap::BrickmapError> {
    let side = rz.dir.perp();
    let pp = c.quarry_half_m;
    let [dx, dy, dz] = world.dims();
    let (lo, hi) = (rz.at - Vec2::splat(pp * 1.5), rz.at + Vec2::splat(pp * 1.5));
    let (x0, x1) = (((lo.x / voxel_m) as i32).max(0), ((hi.x / voxel_m) as i32).min(dx as i32 - 1));
    let (z0, z1) = (((lo.y / voxel_m) as i32).max(0), ((hi.y / voxel_m) as i32).min(dz as i32 - 1));
    for z in z0..=z1 {
        for x in x0..=x1 {
            let v = Vec2::new((x as f32 + 0.5) * voxel_m, (z as f32 + 0.5) * voxel_m) - rz.at;
            let (a, b) = (v.dot(rz.dir), v.dot(side));
            if a.abs() > pp - 0.1 || b.abs() > pp - 0.1 {
                continue;
            }
            let ramp = b < -pp + c.quarry_ramp_w_m;
            for y in (0..dy as i32).rev() {
                let (m, _) = world.get(x, y, z);
                if m == 0 {
                    continue;
                }
                if soft.contains(&Some(m)) {
                    world.set(x, y, z, if ramp { track } else { rock }, 0)?;
                }
                break;
            }
        }
    }
    Ok(())
}

/// Repaints the top voxel of every column in the cells of `mask` (a metre a cell, `n` a side, `hf` their ground), if
/// it is one of `lands`, as `to` (the desert's wadi floors in beaten earth: the covered way read from above).
fn paint_mask(world: &mut VoxelWorld, hf: &[f32], mask: &[bool], n: usize, voxel_m: f32, lands: &[Option<u8>], to: u8) -> Result<(), super::brickmap::BrickmapError> {
    let per = (1.0 / voxel_m).round().max(1.0) as i32;
    let [dx, dy, dz] = world.dims();
    for (i, _) in mask.iter().enumerate().filter(|(_, m)| **m) {
        let (cx, cz) = ((i % n) as i32, (i / n) as i32);
        let top = (((hf[i] + 3.0) / voxel_m) as i32).min(dy as i32 - 1);
        for vz in cz * per..(cz + 1) * per {
            for vx in cx * per..(cx + 1) * per {
                if vx >= dx as i32 || vz >= dz as i32 {
                    continue;
                }
                for y in (0..=top).rev() {
                    let (m, _) = world.get(vx, y, vz);
                    if m == 0 {
                        continue;
                    }
                    if lands.contains(&Some(m)) {
                        world.set(vx, y, vz, to, 0)?;
                    }
                    break;
                }
            }
        }
    }
    Ok(())
}

/// How far over the snow line each metre cell's ground stands, metres: its height less the line, wandering a metre and
/// a half on a noise (`hf` the stage's ground, a metre a cell, `n` cells a side). Snow where it is 0 or more.
fn snow_field(hf: &[f32], n: usize, line: f32, seed: u64) -> Vec<f32> {
    (0..n * n).map(|i| hf[i] - line - (fbm((i % n) as f64 / 17.0, (i / n) as f64 / 17.0, (seed as i32) ^ 0x5e0e, 3) as f32 - 0.5) * 3.0).collect()
}

/// Whether voxel column (vx, vz) lies under the snow, `per` columns a metre: [`snow_field`] read between the cells'
/// middles, so the snow's edge runs on the column's own place and bends as the ground does. Decided by whole metre
/// cells it stepped a metre at a time, and seen across the grid the steps made a saw's teeth between snow and earth
/// (the director, 2026-12-22: no teeth; natural edges curved).
fn snowy(f: &[f32], n: usize, per: i32, vx: i32, vz: i32) -> bool {
    let at = |v: i32| (v as f32 + 0.5) / per as f32 - 0.5;
    let (u, w) = (at(vx), at(vz));
    let (i0, j0) = (u.floor().clamp(0.0, (n - 1) as f32) as usize, w.floor().clamp(0.0, (n - 1) as f32) as usize);
    let (i1, j1) = ((i0 + 1).min(n - 1), (j0 + 1).min(n - 1));
    let (a, b) = ((u - i0 as f32).clamp(0.0, 1.0), (w - j0 as f32).clamp(0.0, 1.0));
    let row = |j: usize| f[i0 + n * j] * (1.0 - a) + f[i1 + n * j] * a;
    row(j0) * (1.0 - b) + row(j1) * b >= 0.0
}

/// The snow over `line` metres (wandering a metre and a half on a noise): the top voxel of every column of ground over
/// it ([`snowy`]), if it is one of `lands`, turns `snow`. `hf` is the stage's ground, a metre a cell, `n` cells a side.
#[allow(clippy::too_many_arguments)]
fn paint_snow(world: &mut VoxelWorld, hf: &[f32], n: usize, line: f32, voxel_m: f32, lands: &[Option<u8>], snow: u8, seed: u64) -> Result<(), super::brickmap::BrickmapError> {
    let per = (1.0 / voxel_m).round().max(1.0) as i32;
    let [dx, dy, dz] = world.dims();
    let f = snow_field(hf, n, line, seed);
    for cz in 0..n {
        for cx in 0..n {
            let h = hf[cx + n * cz];
            // a cell more than the wander and a metre under the line holds no snow in any of its columns
            if f[cx + n * cz] < -3.0 {
                continue;
            }
            for vz in cz as i32 * per..(cz as i32 + 1) * per {
                for vx in cx as i32 * per..(cx as i32 + 1) * per {
                    if vx >= dx as i32 || vz >= dz as i32 || !snowy(&f, n, per, vx, vz) {
                        continue;
                    }
                    let top = (((h + 3.0) / voxel_m) as i32).min(dy as i32 - 1);
                    for y in (0..=top).rev() {
                        let (m, _) = world.get(vx, y, vz);
                        if m == 0 {
                            continue;
                        }
                        if lands.contains(&Some(m)) {
                            world.set(vx, y, vz, snow, 0)?;
                        }
                        break;
                    }
                }
            }
        }
    }
    Ok(())
}

/// A point's distance along a rise's `dir` from its middle, metres.
/// A rise's top where a man or a hull stands on it: the hill's and the quarry's middle, the point on the ridge's winding
/// crest `u` metres along its axis from its middle.
pub fn rise_top(c: &ModCfg, rz: &Rise, u: f32, seed: u64) -> Vec2 {
    if rz.kind == RiseKind::Ridge {
        let at = rz.at + rz.dir * u;
        at + rz.dir.perp() * ridge_bend(c, u, rz.len / 2.0, (seed as i32) ^ 0x4162)
    } else {
        rz.at
    }
}

fn u_of(v: Vec2, rz: &Rise) -> f32 {
    v.dot(rz.dir)
}

/// How far a ridge's axis bends aside at `u` metres along it: a slow wander of `ridge_bend_m` at most, none at its
/// middle's ends so it stays inside its tiles.
fn ridge_bend(c: &ModCfg, u: f32, half: f32, s: i32) -> f32 {
    let taper = (1.0 - (u / half.max(1.0)).powi(2)).max(0.0);
    (fbm(f64::from(u) / 34.0, 1.5, s, 2) as f32 - 0.5) * 2.0 * c.ridge_bend_m * taper
}

/// A ridge's crest's half width at `u` metres along it: `ridge_half_m`, swelling and narrowing by a third.
fn ridge_wide(c: &ModCfg, u: f32, s: i32) -> f32 {
    c.ridge_half_m * (1.0 + 0.33 * (fbm(f64::from(u) / 11.0, 0.5, s, 2) as f32 - 0.5) * 2.0)
}

/// Raises (or digs) rise `rz` from `base_m`, its tiles' terrace: on its ground the terraces' wandering edges give way
/// (a neighbour's terrace reaching into a quarry once left a 1.2 m step out of it, seed 13).
fn shape_rise(c: &ModCfg, rz: &Rise, hf: &mut [f32], n: usize, base_m: f32, seed: u64) {
    let reach = match rz.kind {
        RiseKind::Hill => c.hill_r_m[0].max(c.hill_r_m[1]) * 1.2,
        RiseKind::Ridge => rz.len / 2.0 + c.ridge_half_m * 2.0 + rz.h,
        RiseKind::Quarry => c.quarry_half_m * 1.5,
    };
    let lo = |v: f32| (v - reach).max(0.0) as usize;
    let hi = |v: f32| ((v + reach).ceil() as usize).min(n);
    for z in lo(rz.at.y)..hi(rz.at.y) {
        for x in lo(rz.at.x)..hi(rz.at.x) {
            if let Some(h) = rise_height(c, rz, Vec2::new(x as f32 + 0.5, z as f32 + 0.5), seed) {
                hf[x + n * z] = base_m + (h * 4.0).round() / 4.0;
            }
        }
    }
}

/// The heights the stage's level 0 and its water stand at, metres.
pub fn heights(c: &ModCfg, base_m: f32) -> (f32, f32) {
    let g0 = (base_m + c.river_depth_m + c.lip_m + 0.25).ceil();
    (g0, g0 - c.lip_m)
}

/// The class's whole road width and grade.
pub(super) fn width_grade(b: &super::plot::BuildCfg, class: u32) -> (f32, f32) {
    match class {
        roads::MAIN => (b.road_w_main as f32, b.road_grade_main as f32),
        roads::ROAD => (b.road_w_road as f32, b.road_grade_road as f32),
        _ => (b.road_w_track as f32, b.road_grade_track as f32),
    }
}

/// For each cell near a polyline: the distance to it and the nearest point's index (within `reach`).
pub(super) fn near_line(n: usize, pts: &[Vec2], reach: f32) -> (Vec<f32>, Vec<u32>) {
    let mut d = vec![f32::INFINITY; n * n];
    let mut k = vec![0u32; n * n];
    for (j, p) in pts.iter().enumerate() {
        let (x0, x1) = ((p.x - reach).floor().max(0.0) as usize, ((p.x + reach).ceil().max(0.0) as usize).min(n - 1));
        let (z0, z1) = ((p.y - reach).floor().max(0.0) as usize, ((p.y + reach).ceil().max(0.0) as usize).min(n - 1));
        for z in z0..=z1 {
            for x in x0..=x1 {
                let i = x + n * z;
                let e = Vec2::new(x as f32 + 0.5, z as f32 + 0.5).distance(*p);
                if e < d[i] {
                    d[i] = e;
                    k[i] = j as u32;
                }
            }
        }
    }
    (d, k)
}

/// A marsh's pools where its noise passes this (M2 group 7): about half its lot under water.
const MARSH_POOL: f64 = 0.5;

/// A marsh's noise at (x, z) metres on its tile at (tx, tz), `t` metres a side: lowered toward the tile's rim, so the
/// pools round off inside it (nature curved) and the next lot's ground stays dry.
fn marsh_v(x: i32, z: i32, tx: i32, tz: i32, t: i32, seed: u64) -> f64 {
    let rim = f64::from((x - tx).min(tx + t - 1 - x).min(z - tz).min(tz + t - 1 - z));
    fbm(f64::from(x) / 8.0, f64::from(z) / 8.0, (seed as i32) ^ 0x91, 2) - ((8.0 - rim) / 8.0).clamp(0.0, 1.0) * 0.35
}

/// The ground and the water of a stage on its 1 m cells (`hf`, `wt`), and each way's profile.
pub fn ground(c: &ModCfg, lay: &Layout, b: &super::plot::BuildCfg, base_m: f32, seed: u64) -> (Vec<f32>, Vec<f32>, Vec<Vec<f32>>) {
    // under the look the plan was laid with (the mountain's 4 m terraces)
    let looked = with_look(c, lay.look);
    let c = &looked;
    if let Some(m) = &lay.mount {
        return super::mountain::ground(c, lay, m, b, base_m, seed);
    }
    if let Some(sd) = &lay.sand {
        return super::desert::ground(c, lay, sd, b, base_m, seed);
    }
    if let Some(fl) = &lay.farm {
        return super::bocage::ground(c, lay, fl, b, base_m, seed);
    }
    if lay.town.is_some() {
        return super::urban::ground(c, lay, base_m);
    }
    let n = lay.side;
    let (g0, wl) = heights(c, base_m);
    let q = |h: f32| (h * 4.0).round() / 4.0;
    let mut hf = vec![g0; n * n];
    let mut wt = vec![-1.0f32; n * n];
    // the terraces, their edges wandering
    let (s1, s2) = ((seed as i32) ^ 0x71, (seed as i32) ^ 0x72);
    let ws = f64::from(c.warp_scale_m);
    for z in 0..n {
        for x in 0..n {
            let (xf, zf) = (x as f64 + 0.5, z as f64 + 0.5);
            let wx = (fbm(xf / ws, zf / ws, s1, 2) as f32 - 0.5) * 2.0 * c.warp_m;
            let wz = (fbm(xf / ws, zf / ws, s2, 2) as f32 - 0.5) * 2.0 * c.warp_m;
            let col = ((x as f32 + 0.5 + wx) / lay.t as f32).floor().clamp(0.0, (lay.g - 1) as f32) as usize;
            let row = ((z as f32 + 0.5 + wz) / lay.t as f32).floor().clamp(0.0, (lay.g - 1) as f32) as usize;
            hf[x + n * z] = g0 + lay.level[lay.tile(col, row)] as f32 * c.level_m;
        }
    }
    // a flight of steps up a terrace now and then: landings a metre apart down from the cliff, two cells wide
    let landings = ((c.level_m / 0.95).ceil() as i32 - 1).max(1);
    let mut flights: Vec<Vec2> = Vec::new();
    let mut order: Vec<usize> = (0..n * n).collect();
    order.sort_by(|&a, &bb| hash2((a % n) as i32, (a / n) as i32, 401).total_cmp(&hash2((bb % n) as i32, (bb / n) as i32, 401)));
    let lim = n as i32 - 4 - landings;
    for i in order {
        let (x, z) = ((i % n) as i32, (i / n) as i32);
        if x < 4 + landings || z < 4 + landings || x >= lim || z >= lim {
            continue;
        }
        for (dx, dz) in [(1i32, 0i32), (-1, 0), (0, 1), (0, -1)] {
            let j = (x + dx) as usize + n * (z + dz) as usize;
            if (hf[j] - hf[i] - c.level_m).abs() > 0.01 {
                continue;
            }
            let at = Vec2::new(x as f32, z as f32);
            if flights.iter().any(|f| f.distance(at) < c.stairs_every_m) {
                continue;
            }
            // the cells of the flight: `landings` deep on the low side, two wide, all on the low terrace
            let (px, pz) = (dz.abs(), dx.abs());
            let low = hf[i];
            let cells: Vec<(usize, i32)> = (0..landings).flat_map(|s| [(x - s * dx, z - s * dz, s), (x - s * dx + px, z - s * dz + pz, s)]).map(|(a, b2, s)| (a as usize + n * b2 as usize, s)).collect();
            let k = (x + px) as usize + n * (z + pz) as usize;
            let kj = (x + px + dx) as usize + n * (z + pz + dz) as usize;
            if cells.iter().any(|&(ci, _)| (hf[ci] - low).abs() > 0.01) || (hf[kj] - hf[k] - c.level_m).abs() > 0.01 {
                continue;
            }
            for (ci, s) in cells {
                hf[ci] = low + c.level_m * (landings - s) as f32 / (landings + 1) as f32;
            }
            flights.push(at);
            break;
        }
    }
    // M2 group 4: the tall hill, the ridge and the quarry over (or into) the terraces
    for rz in &lay.rises {
        let tile = lay.tile((rz.at.x as usize / lay.t).min(lay.g - 1), (rz.at.y as usize / lay.t).min(lay.g - 1));
        shape_rise(c, rz, &mut hf, n, g0 + lay.level[tile] as f32 * c.level_m, seed);
    }
    // the river: terraced banks under the water, a lip over it, sand on the inside of its bends
    if !lay.river.is_empty() {
        let wmax = lay.half.iter().copied().fold(0.0, f32::max);
        let (d, k) = near_line(n, &lay.river, wmax + c.beach_m + 2.0);
        let depth = c.river_depth_m;
        for i in 0..n * n {
            if !d[i].is_finite() {
                continue;
            }
            let j = k[i] as usize;
            let hw = lay.half[j];
            let p = Vec2::new((i % n) as f32 + 0.5, (i / n) as f32 + 0.5);
            let dir = (lay.river[(j + 1).min(lay.river.len() - 1)] - lay.river[j.saturating_sub(1)]).normalize_or_zero();
            let side = dir.perp_dot(p - lay.river[j]);
            let inner = lay.bend[j] * side > 0.0 && lay.bend[j].abs() > 0.02;
            let e = d[i];
            if e < hw {
                wt[i] = wl;
                // a channel of full depth 3 m wide down the middle however narrow the river (a desert river 6 m wide
                // shelved to 1.25 m on a bend's inside, seed 4: a hull waded it)
                let bank = (if inner { c.bank_m * 1.8 } else { c.bank_m }).min((hw - 1.5).max(0.5));
                let edge = hw - bank;
                let h = if e <= edge {
                    wl - depth
                } else if inner {
                    // a shelving bed toward the beach
                    wl - depth + (depth - 0.25) * ((e - edge) / bank)
                } else {
                    let steps = c.bank_steps.max(1) as f32;
                    let s = (((e - edge) / bank) * steps).floor().min(steps - 1.0);
                    wl - depth + (depth - 0.25) * (s + 1.0) / steps
                };
                hf[i] = q(h).min(wl - 0.25);
            } else if inner && e < hw + c.beach_m {
                wt[i] = wl;
                hf[i] = q(wl + 0.25 + (g0 - wl - 0.25) * (e - hw) / c.beach_m);
            } else if e < hw + 1.0 {
                hf[i] = q(wl + c.lip_m / 2.0);
            }
        }
    }
    // M2 group 3: the branch, its banks shelving to its bed (a stream's gentle enough for the tank to wade out of)
    if !lay.branch.is_empty() {
        let hw = lay.branch_half;
        let depth = if lay.branch_deep { c.river_depth_m } else { c.stream_depth_m };
        let bank = (hw * 0.6).min(c.bank_m);
        let (d, _) = near_line(n, &lay.branch, hw + 2.0);
        for i in 0..n * n {
            let e = d[i];
            if !e.is_finite() {
                continue;
            }
            if e < hw {
                wt[i] = wl;
                let edge = hw - bank;
                let h = if e <= edge { wl - depth } else { wl - depth + (depth - 0.25) * ((e - edge) / bank) };
                hf[i] = hf[i].min(q(h).min(wl - 0.25));
            } else if e < hw + 1.0 && wt[i] < 0.0 {
                hf[i] = hf[i].min(q(wl + c.lip_m / 2.0));
            }
        }
        // the stepping stones across a stream: a line of stones a cell wide, all over the water, uneven
        if let Some(at) = lay.stones_at {
            let j = lay.branch.iter().enumerate().min_by(|a, b| a.1.distance(at).total_cmp(&b.1.distance(at))).map_or(0, |(j, _)| j);
            let dir = (lay.branch[(j + 2).min(lay.branch.len() - 1)] - lay.branch[j.saturating_sub(2)]).normalize_or(Vec2::Y);
            let across = dir.perp();
            let mut s = -hw - 1.0;
            while s <= hw + 1.0 {
                // the cells round each point, so a line askew to the grid has no gap a man would step into
                let p = at + across * s;
                for (ox, oz) in [(-0.35f32, -0.35f32), (0.35, -0.35), (-0.35, 0.35), (0.35, 0.35)] {
                    let (x, z) = ((p.x + ox).floor() as usize, (p.y + oz).floor() as usize);
                    if x < n && z < n {
                        let i = x + n * z;
                        if wt[i] >= 0.0 && hf[i] < wt[i] {
                            hf[i] = wt[i] + if (x + z) % 2 == 0 { 0.25 } else { 0.5 };
                        }
                    }
                }
                s += 0.5;
            }
        }
    }
    // the canal: a walled channel along a tile edge from the river, its floor deep under the bank
    if let Some([cx, z0, z1]) = lay.canal {
        for z in (z0.max(0.0) as usize)..(z1.min(n as f32) as usize) {
            for x in ((cx - c.canal_half_m - 1.0).max(0.0) as usize)..((cx + c.canal_half_m + 1.0).min(n as f32) as usize) {
                if (x as f32 + 0.5 - cx).abs() < c.canal_half_m {
                    let i = x + n * z;
                    wt[i] = wl;
                    hf[i] = hf[i].min(wl - c.canal_depth_m);
                }
            }
        }
    }
    // the pond: a deep middle, a marsh round it, its water a little under its lot's ground; its edge wandering
    if let Some(pi) = lay.pond {
        let m = lay.mid(pi % lay.g, pi / lay.g);
        let top = g0 + lay.level[pi] as f32 * c.level_m;
        let wp = top - 0.4;
        let r0 = c.pond_r_m;
        let ns = (seed as i32) ^ 0x90;
        for z in ((m.y - r0 * 1.5).max(0.0) as usize)..((m.y + r0 * 1.5).min(n as f32) as usize) {
            for x in ((m.x - r0 * 1.5).max(0.0) as usize)..((m.x + r0 * 1.5).min(n as f32) as usize) {
                let p = Vec2::new(x as f32 + 0.5, z as f32 + 0.5);
                let wob = 0.75 + 0.5 * fbm(f64::from(p.x) / 9.0, f64::from(p.y) / 9.0, ns, 2) as f32;
                let e = p.distance(m) / (r0 * wob);
                let i = x + n * z;
                if e < 0.55 {
                    wt[i] = wp;
                    hf[i] = q(wp - c.pond_depth_m);
                } else if e < 1.0 {
                    wt[i] = wp;
                    hf[i] = q(wp - c.marsh_depth_m);
                }
            }
        }
    }
    // M2 group 7: a marsh's pools, shallow (a hull wades them, a man walks), their water a hand under the ground,
    // their edges wandering, none within a few metres of the tile's rim (the next lot's ground stays dry)
    for (i, l) in lay.lot.iter().enumerate() {
        if *l != Lot::Marsh {
            continue;
        }
        let (tx, tz) = ((i % lay.g) * lay.t, (i / lay.g) * lay.t);
        let wp = g0 + lay.level[i] as f32 * c.level_m - 0.15;
        for z in tz..tz + lay.t {
            for x in tx..tx + lay.t {
                if x < n && z < n && marsh_v(x as i32, z as i32, tx as i32, tz as i32, lay.t as i32, seed) > MARSH_POOL {
                    let k = x + n * z;
                    // only on the lot's own flat ground: never over another water (a canal along the tile's edge kept
                    // its bed, seed 10), never into a bank already lower (a river's, 2.85 m deep, seed 2)
                    if wt[k] < 0.0 && (hf[k] - (wp + 0.15)).abs() < 0.5 {
                        wt[k] = wp;
                        hf[k] = q(wp - c.marsh_depth_m);
                    }
                }
            }
        }
    }
    // the roads: each a profile cut and filled to its grade, the land under it laid to it, its sides 1:1
    let mut profiles = Vec::new();
    for w in &lay.ways {
        let m = w.pts.len();
        let at = |p: Vec2| (p.x.floor().clamp(0.0, (n - 1) as f32) as usize) + n * (p.y.floor().clamp(0.0, (n - 1) as f32) as usize);
        let wet: Vec<bool> = w.pts.iter().map(|p| wt[at(*p)] >= 0.0 && hf[at(*p)] < wl).collect();
        let mut raw: Vec<f32> = w.pts.iter().map(|p| hf[at(*p)]).collect();
        if w.ford {
            for k in 0..m {
                if wet[k] {
                    raw[k] = wl - c.ford_depth_m;
                }
            }
        } else {
            // over the water the road keeps its banks' height (the bridge's deck)
            let mut k = 0;
            while k < m {
                if !wet[k] {
                    k += 1;
                    continue;
                }
                let k0 = k;
                while k < m && wet[k] {
                    k += 1;
                }
                let a = if k0 > 0 { raw[k0 - 1] } else { g0 };
                let bb = if k < m { raw[k] } else { g0 };
                for v in raw.iter_mut().take(k).skip(k0) {
                    *v = a.max(bb).max(g0);
                }
            }
        }
        let (_, grade) = width_grade(b, w.class);
        let gs = grade * 2.0;
        let (mut cut, mut fill) = (raw.clone(), raw.clone());
        for k in 1..m {
            cut[k] = cut[k].min(cut[k - 1] + gs);
            fill[k] = fill[k].max(fill[k - 1] - gs);
        }
        for k in (0..m - 1).rev() {
            cut[k] = cut[k].min(cut[k + 1] + gs);
            fill[k] = fill[k].max(fill[k + 1] - gs);
        }
        let mut prof: Vec<f32> = (0..m).map(|k| q((cut[k] + fill[k]) / 2.0)).collect();
        if !w.ford {
            // a bridge's deck stands at the banks' lip: the road held at it five points past each end, then to its own
            // profile no steeper than its grade (a terrace near the bank pulled it 0.4-0.5 m off the deck, seed 2)
            let mut pin = vec![false; m];
            let mut k = 0;
            while k < m {
                if !wet[k] {
                    k += 1;
                    continue;
                }
                let k0 = k;
                while k < m && wet[k] {
                    k += 1;
                }
                for j in k0.saturating_sub(5)..(k + 5).min(m) {
                    pin[j] = true;
                    prof[j] = g0;
                }
            }
            if pin.contains(&true) {
                for k in 1..m {
                    if !pin[k] {
                        prof[k] = q(prof[k].clamp(prof[k - 1] - gs, prof[k - 1] + gs));
                    }
                }
                for k in (0..m - 1).rev() {
                    if !pin[k] {
                        prof[k] = q(prof[k].clamp(prof[k + 1] - gs, prof[k + 1] + gs));
                    }
                }
            }
        }
        if w.ford {
            for k in 0..m {
                if wet[k] {
                    prof[k] = wl - c.ford_depth_m;
                }
            }
        }
        profiles.push(prof);
    }
    // laid in order, the main road last: it wins where roads meet
    for (wi, w) in lay.ways.iter().enumerate().rev() {
        let (wd, _) = width_grade(b, w.class);
        let hw = wd / 2.0;
        let (d, k) = near_line(n, &w.pts, hw + 6.0);
        let prof = &profiles[wi];
        for i in 0..n * n {
            if !d[i].is_finite() {
                continue;
            }
            let channel = wt[i] >= 0.0 && hf[i] < wl;
            if channel && !w.ford {
                continue; // the bridge spans it
            }
            let h = prof[k[i] as usize];
            let e = d[i] - (hw + 1.0);
            if e <= 0.0 {
                hf[i] = h;
                if !channel && h >= wl {
                    wt[i] = -1.0;
                }
            } else if !channel {
                hf[i] = hf[i].clamp(h - e, h + e);
            }
        }
        if w.ford {
            // the ford: a shelf across the bed on the track's axis, stepping stones beside it
            let (fd, _) = near_line(n, &w.pts, c.ford_half_m + 3.0);
            for i in 0..n * n {
                if !fd[i].is_finite() || wt[i] < 0.0 || hf[i] >= wl {
                    continue;
                }
                if fd[i] <= c.ford_half_m {
                    hf[i] = hf[i].max(wl - c.ford_depth_m);
                } else if fd[i] > c.ford_half_m + 1.0 && fd[i] <= c.ford_half_m + 2.0 && ((i % n) + (i / n)) % 2 == 0 {
                    hf[i] = wl + 0.25;
                }
            }
        }
    }
    (hf, wt, profiles)
}

/// The stage's roads as the game's: the mask, a line per way with its profile, a span for each bridge.
fn roads_of(lay: &Layout, hf: &[f32], wt: &[f32], wl: f32, profiles: &[Vec<f32>], b: &super::plot::BuildCfg) -> Roads {
    let n = lay.side;
    let mut mask = vec![0u8; n * n];
    let mut lines = Vec::new();
    let mut spans = Vec::new();
    let wet = |p: Vec2| {
        let i = (p.x.floor().clamp(0.0, (n - 1) as f32) as usize) + n * (p.y.floor().clamp(0.0, (n - 1) as f32) as usize);
        wt[i] >= 0.0 && hf[i] < wl
    };
    for (li, w) in lay.ways.iter().enumerate() {
        let (wd, grade) = width_grade(b, w.class);
        let hw = (wd / 2.0 - 0.5).max(0.5);
        let m = w.pts.len();
        let mut runs = Vec::new();
        if !w.ford {
            let mut k = 0;
            while k < m {
                if !wet(w.pts[k]) {
                    k += 1;
                    continue;
                }
                let w0 = k;
                while k + 1 < m && wet(w.pts[k + 1]) {
                    k += 1;
                }
                let w1 = k;
                // the stations the deck may cover past the water: 16 m each side (a stone bridge's whole arches reach
                // up to 6 m past its span, and the road is laid up to the deck only on these)
                let reach = 8;
                let (s0, s1) = (w0.saturating_sub(reach), (w1 + reach).min(m - 1));
                let dir = (w.pts[s1] - w.pts[s0]).normalize_or(Vec2::Y);
                runs.push((w0, w1));
                spans.push(Span { line: li, s0, s1, w0, w1, dir: dir.into(), river: true, bridge: true, water_m: (w1 - w0 + 1) as f32 * 2.0, long: false });
                k += 1;
            }
        }
        lines.push(Line { pts: w.pts.iter().map(|p| [p.x, p.y]).collect(), h: profiles[li].clone(), fixed: vec![f32::NAN; m], class: w.class, hw, grade, trunk: w.class == roads::MAIN, join: None, runs });
    }
    for l in &lines {
        let r = l.hw + 1.0;
        for p in &l.pts {
            let (x0, x1) = ((p[0] - r).floor().max(0.0) as usize, ((p[0] + r).ceil() as usize).min(n - 1));
            let (z0, z1) = ((p[1] - r).floor().max(0.0) as usize, ((p[1] + r).ceil() as usize).min(n - 1));
            for z in z0..=z1 {
                for x in x0..=x1 {
                    let i = x + n * z;
                    if (x as f32 + 0.5 - p[0]).hypot(z as f32 + 0.5 - p[1]) <= r {
                        mask[i] = mask[i].max(l.class as u8 + 1);
                    }
                }
            }
        }
    }
    let paths: Vec<Vec<[i32; 2]>> = lines.iter().map(Line::cells).collect();
    let main = paths.first().cloned().unwrap_or_default();
    let ford_cells = (0..n * n).filter(|&i| mask[i] != 0 && wt[i] > hf[i]).count() as u32;
    let named = |f: fn(&Way) -> bool| -> Vec<usize> { lay.ways.iter().enumerate().filter(|(_, w)| f(w)).map(|(i, _)| i).collect() };
    Roads { mask, paths, main, ford_cells, lines, spans, stone_lines: named(|w| w.stone), foot_lines: named(|w| w.foot), fallen_lines: named(|w| w.fallen), always_lines: named(|w| !w.ford), ..Default::default() }
}

/// Whether the rectangle is on the map, off the roads (with `clear` cells to spare), the water, the buildings and the
/// Horde's structures (with a cell to spare: [`Plot::flats`], so what is built after keeps off them), and on one
/// terrace.
pub(super) fn free(p: &Plot, x0: i32, z0: i32, w: i32, d: i32, clear: i32) -> bool {
    let (ax, az, bx, bz) = (x0 - clear, z0 - clear, x0 + w + clear, z0 + d + clear);
    if p.flats.iter().any(|&[fx, fz, fw, fd, _]| ax < fx + fw + 1 && fx - 1 < bx && az < fz + fd + 1 && fz - 1 < bz) {
        return false;
    }
    let mut lo = i32::MAX;
    let mut hi = i32::MIN;
    for z in z0 - clear..z0 + d + clear {
        for x in x0 - clear..x0 + w + clear {
            if !p.in_map(x, z) || x < 2 || z < 2 || x >= p.n - 2 || z >= p.n - 2 {
                return false;
            }
            let i = p.idx(x, z);
            if p.road[i] != 0 || p.bld[i] || p.land.wt[i] >= 0.0 {
                return false;
            }
            if x >= x0 && x < x0 + w && z >= z0 && z < z0 + d {
                let g = p.ground(x, z);
                lo = lo.min(g);
                hi = hi.max(g);
            }
        }
    }
    hi - lo <= 1
}

/// The way toward the nearest road from a rectangle, one of the four axes.
fn face_road(p: &Plot, x0: i32, z0: i32, w: i32, d: i32) -> [f64; 2] {
    let at = |x: i32, z: i32| if p.in_map(x, z) { p.sdr[p.idx(x, z)] } else { 99 };
    let sides = [([0.0, -1.0], at(x0 + w / 2, z0 - 2)), ([0.0, 1.0], at(x0 + w / 2, z0 + d + 1)), ([-1.0, 0.0], at(x0 - 2, z0 + d / 2)), ([1.0, 0.0], at(x0 + w + 1, z0 + d / 2))];
    sides.iter().min_by_key(|s| s.1).map_or([0.0, -1.0], |s| s.0)
}

/// A row of sandbags, `len` metres from (x, z) along x (`ax`) or z, 1 m tall, two bags thick.
pub(super) fn sandbags(p: &mut Plot, x: i32, z: i32, len: i32, ax: bool, g: i32) {
    let (w, d) = if ax { (len, 1) } else { (1, len) };
    let s = p.obj_struct("sacchi di sabbia", x, z, w, d, g, 2);
    let (xf, zf, gf) = (f64::from(x), f64::from(z), f64::from(g));
    let (bx, bz) = if ax { (xf + f64::from(len), zf + 0.75) } else { (xf + 0.75, zf + f64::from(len)) };
    p.structs[s].fbox(xf, gf, zf, bx, gf + 0.75, bz, fm::BAG);
    // the top course a little in from the ends
    let (ax0, az0, ax1, az1) = if ax { (xf + 0.25, zf, bx - 0.25, bz) } else { (xf, zf + 0.25, bx, bz - 0.25) };
    p.structs[s].fbox(ax0, gf + 0.75, az0, ax1, gf + 1.0, az1, fm::BAG);
    p.cover.push([x, z]);
}

/// A watchtower: four wooden legs, a platform at 4.5 m with a sandbag parapet, a sheet roof.
fn watchtower(p: &mut Plot, x: i32, z: i32, g: i32) {
    let s = p.obj_struct("torre di guardia", x, z, 4, 4, g, 9);
    let (xf, zf, gf) = (f64::from(x), f64::from(z), f64::from(g));
    let top = gf + 4.5;
    for (a, b) in [(0.25, 0.25), (3.5, 0.25), (0.25, 3.5), (3.5, 3.5)] {
        p.structs[s].fbox(xf + a, gf, zf + b, xf + a + 0.25, top + 2.5, zf + b + 0.25, fm::WOOD);
    }
    for ry in [gf + 1.5, gf + 3.0] {
        p.structs[s].fbeam(xf + 0.375, ry, zf + 0.375, xf + 3.625, ry + 1.25, zf + 3.625, 0.25, fm::WOOD);
        p.structs[s].fbeam(xf + 3.625, ry, zf + 0.375, xf + 0.375, ry + 1.25, zf + 3.625, 0.25, fm::WOOD);
    }
    p.structs[s].fbox(xf, top, zf, xf + 4.0, top + 0.25, zf + 4.0, fm::DECK);
    for (a0, b0, a1, b1) in [(0.0, 0.0, 4.0, 0.5), (0.0, 3.5, 4.0, 4.0), (0.0, 0.5, 0.5, 3.5), (3.5, 0.5, 4.0, 3.5)] {
        p.structs[s].fbox(xf + a0, top + 0.25, zf + b0, xf + a1, top + 1.0, zf + b1, fm::BAG);
    }
    p.structs[s].fbox(xf - 0.25, top + 2.5, zf - 0.25, xf + 4.25, top + 2.75, zf + 4.25, fm::RUST);
    // a ladder up one side
    let mut y = gf + 0.5;
    while y < top {
        p.structs[s].fbox(xf + 1.5, y, zf - 0.25, xf + 2.5, y + 0.25, zf, fm::WOOD);
        y += 0.5;
    }
}

/// The height of the base's radio mast, metres.
const BASE_MAST_M: i32 = 12;
/// The height of a radio relay's antenna, metres: over every roof and tree of the stage, seen from far.
const RELAY_MAST_M: i32 = 20;

/// The cells a side a mast `h` metres tall stands on: 3 the base's (its model 2.4 m wide), 4 a relay's antenna (4 m).
fn mast_cells(h: i32) -> i32 {
    if h > BASE_MAST_M { 4 } else { 3 }
}

/// How far from a depot's point of the map ([`Plot::depots`]) a structure of the Horde's keeps, metres: the depot
/// comes in play as a vehicle 3.2 m round, set down within 2 m of its point (src/campaign/sector.rs), and a metre
/// more.
const DEPOT_CLEAR_M: f32 = 6.2;

/// A [`Plot::flats`] entry's ground for cells only kept off (a radio post's way out): never levelled.
pub(super) const KEEP_OFF: i32 = i32::MIN;

/// Whether no depot's point of the map lies within [`DEPOT_CLEAR_M`] of the `w` by `d` cells at (`x0`, `z0`).
pub(super) fn off_depots(p: &Plot, x0: i32, z0: i32, w: i32, d: i32) -> bool {
    !p.depots.iter().any(|q| {
        let (nx, nz) = (q[0].clamp(x0 as f32, (x0 + w) as f32), q[1].clamp(z0 as f32, (z0 + d) as f32));
        (q[0] - nx).hypot(q[1] - nz) < DEPOT_CLEAR_M
    })
}

/// Whether the `w` by `d` cells at (`x0`, `z0`) are a spot for a structure of the Horde's: [`free`], neither they nor
/// a cell round them taken by another structure, a building, a kept area (another structure of the Horde's, a house's
/// yard) or a prop, whatever was built first, and no depot's point within [`DEPOT_CLEAR_M`].
pub(super) fn clear_spot(p: &Plot, x0: i32, z0: i32, w: i32, d: i32) -> bool {
    if !free(p, x0, z0, w, d, 0) {
        return false;
    }
    if !off_depots(p, x0, z0, w, d) {
        return false;
    }
    for z in z0 - 1..z0 + d + 1 {
        for x in x0 - 1..x0 + w + 1 {
            if !p.in_map(x, z) {
                return false;
            }
            let i = p.idx(x, z);
            if p.sown[i] != 0 || p.keep[i] || p.bld[i] || p.stand[i] || p.road[i] != 0 {
                return false;
            }
        }
    }
    let (lo_x, hi_x, lo_z, hi_z) = (f64::from(x0 - 1), f64::from(x0 + w + 1), f64::from(z0 - 1), f64::from(z0 + d + 1));
    !p.props.iter().any(|q| (lo_x..hi_x).contains(&q.at[0]) && (lo_z..hi_z).contains(&q.at[2]))
}

/// A radio mast on the [`mast_cells`] square at (`ax`, `az`): the base's, a steel pole `h` metres tall on its block,
/// or a relay's lattice antenna, taller ([`RELAY_MAST_M`]); a model by hand each
/// (crate::presentation::horde_structures_view), not voxels.
fn mast(p: &mut Plot, ax: i32, az: i32, h: i32) {
    let w = mast_cells(h);
    let (kind, foot) = if h > BASE_MAST_M { (PropKind::HordeRelay, 4.0) } else { (PropKind::HordeMast, 2.4) };
    structure(p, kind, ax, az, w, w, 0.0, 0.0, [foot, f64::from(h), foot]);
}

/// A structure of the Horde's as a prop of the map in the middle of the `w` by `d` cells at (`x0`, `z0`), `lift` over
/// their ground, turned `yaw` (its front, the model's +Z, toward +Z at 0), its body `size` (along its x, its height,
/// along its z); the ground under them and two cells round them levelled to their middle's, so the model stands on it
/// to its edges;
/// its cells kept and stood on: no tree grows there, nothing else is built, and what is levelled after leaves their
/// ground as it is.
#[allow(clippy::too_many_arguments)]
pub(super) fn structure(p: &mut Plot, kind: PropKind, x0: i32, z0: i32, w: i32, d: i32, lift: f64, yaw: f64, size: [f64; 3]) {
    let g = p.ground(x0 + w / 2, z0 + d / 2);
    p.level_ground(x0 - 1, z0 - 1, w + 2, d + 2, g, 1);
    p.flats.push([x0 - 1, z0 - 1, w + 2, d + 2, g]);
    let mut s = Prop::new(kind, f64::from(x0) + f64::from(w) / 2.0, f64::from(g) + lift, f64::from(z0) + f64::from(d) / 2.0);
    s.anchor[1] = g - 1;
    s.yaw = yaw;
    s.size = size;
    p.props.push(s);
    for z in z0..z0 + d {
        for x in x0..x0 + w {
            if p.in_map(x, z) {
                let i = p.idx(x, z);
                p.keep[i] = true;
                p.stand[i] = true;
            }
        }
    }
}

/// The Horde's radio relay (design/ia-generale.md §3.1, step G6c) by the raiders' camp at (`cx`, `cz`) of an outpost
/// with no base: its high antenna on the first free and level spot round the camp; with none, the stage has no
/// relay. The camp is [`Made::relay`].
fn relay_mast(p: &mut Plot, cx: i32, cz: i32, made: &mut Made) {
    let spots = [(cx - 10, cz + 1), (cx + 8, cz + 1), (cx - 1, cz - 10), (cx - 1, cz + 8), (cx - 7, cz - 7), (cx + 6, cz + 6), (cx + 9, cz - 6), (cx - 12, cz - 6), (cx + 9, cz + 8), (cx - 12, cz + 8), (cx - 1, cz - 13), (cx - 1, cz + 11), (cx + 12, cz + 1), (cx - 14, cz + 1)];
    let Some((x, z)) = spots.into_iter().find(|&(x, z)| clear_spot(p, x, z, mast_cells(RELAY_MAST_M), mast_cells(RELAY_MAST_M))) else { return };
    mast(p, x, z, RELAY_MAST_M);
    made.relay = Some([cx, cz]);
}

/// The building site of the Horde's outpost (design/ia-generale.md §3.1, step G6c) by the raiders' camp at (`cx`,
/// `cz`): on the first free and level 8 by 6 spot round the camp, a concrete slab, two walls half raised and a pile of
/// blocks, voxels (they are cover), and on the slab the scaffold along the long wall with the engineers' gear, a model
/// by hand (crate::presentation::horde_structures_view); with no spot, the stage has no site. The camp is
/// [`Made::site`].
fn building_site(p: &mut Plot, cx: i32, cz: i32, made: &mut Made) {
    // east, west, north and south of the camp, then a side's half along either way and up to 9 m further out
    let mut spots = vec![(cx + 6, cz - 4), (cx - 14, cz - 4), (cx - 4, cz + 7), (cx - 4, cz - 13)];
    for r in [0, 3, 6, 9] {
        for along in [-6, 6, 0] {
            spots.extend([(cx + 6 + r, cz - 4 + along), (cx - 14 - r, cz - 4 + along), (cx - 4 + along, cz + 7 + r), (cx - 4 + along, cz - 13 - r)]);
        }
    }
    let Some((x, z)) = spots.into_iter().find(|&(x, z)| clear_spot(p, x, z, 8, 6)) else { return };
    // the ground levelled first, so the slab rests on it whole (one a voxel over the ground is loose, and goes)
    let g = p.ground(x + 4, z + 3);
    p.level_ground(x, z, 8, 6, g, 1);
    let s = p.obj_struct("cantiere", x, z, 8, 6, g, 4);
    let (xf, zf, gf) = (f64::from(x), f64::from(z), f64::from(g));
    let st = &mut p.structs[s];
    // the slab, and on it two walls half raised: the long one stepped, the short one lower
    st.fbox(xf, gf, zf, xf + 8.0, gf + 0.25, zf + 6.0, fm::CONC);
    st.fbox(xf, gf + 0.25, zf, xf + 5.0, gf + 1.75, zf + 0.5, fm::CONC);
    st.fbox(xf + 5.0, gf + 0.25, zf, xf + 6.5, gf + 1.0, zf + 0.5, fm::CONC);
    st.fbox(xf, gf + 0.25, zf + 0.5, xf + 0.5, gf + 1.25, zf + 4.0, fm::CONC);
    // the blocks waiting, stacked in two steps where the scaffold's model leaves them room (cover, so voxels)
    st.fbox(xf + 6.25, gf + 0.25, zf + 1.5, xf + 7.75, gf + 0.75, zf + 3.5, fm::CONC);
    st.fbox(xf + 6.25, gf + 0.75, zf + 2.0, xf + 7.75, gf + 1.25, zf + 3.5, fm::CONC);
    // the scaffold and the mixer: the model's back (its -Z) along the long wall
    // (on the slab, 25 cm over the levelled ground)
    structure(p, PropKind::HordeScaffold, x, z, 8, 6, 0.25, 0.0, [8.0, 3.0, 6.0]);
    made.site = Some([cx, cz]);
}

/// The Horde's base (design/ia-generale.md §4, step G5c), round the raiders' camp at (`cx`, `cz`) on an outpost's tile
/// of side `t` (the camp stands anywhere in its tile, by the stage's grammar): a wall round a yard as wide as a
/// depot's with one gate, toward the nearest road (the wall gives way to a road that crosses it); a watchtower in two
/// opposite corners; two containers for quarters; the radio mast; the depot's spot ([`Plot::depots`]) on the side the
/// gate's lane leaves free, the rest of the yard open for the vehicles. Each piece only where the ground is free and
/// level. Stand-ins of the kit's pieces until the base has its own models. With `relay`, the stage's radio relay is
/// here: the mast is a relay's, taller ([`Made::relay`]).
fn horde_base(p: &mut Plot, cx: i32, cz: i32, t: i32, made: &mut Made, relay: bool, prison: bool) {
    let (w, d) = (t - 6, t - 6);
    let (x0, z0) = (cx - w / 2, cz - d / 2);
    let face = face_road(p, x0, z0, w, d);
    let (gx, gz) = ((w / 2 - 3, w / 2 + 2), (d / 2 - 4, d / 2 + 1));
    let gate = |on: [f64; 2], gap: (i32, i32)| if face == on { gap } else { (-1, -1) };
    kit::plot_fence(p, x0, z0, w, true, true, gate([0.0, -1.0], gx));
    kit::plot_fence(p, x0, z0 + d - 1, w, true, true, gate([0.0, 1.0], gx));
    kit::plot_fence(p, x0, z0 + 1, d - 2, false, true, gate([-1.0, 0.0], gz));
    kit::plot_fence(p, x0 + w - 1, z0 + 1, d - 2, false, true, gate([1.0, 0.0], gz));
    // the depot away from the gate's lane: west of the camp when the gate looks east, else east of it; then the cage on
    // a stage with prisoners and the radio post's spot, before the rest of the yard (all of it keeps off them)
    let ux = if face == [1.0, 0.0] { cx - 8 } else { cx + 8 };
    p.depots.push([ux as f32 + 0.5, (cz - 3) as f32 + 0.5]);
    if prison {
        cage(p, cx, cz, made);
    }
    super::sites::post_pads(p, &mut made.posts, |s| (s.x - cx).abs() <= 1 && (s.z - cz).abs() <= 1);
    for (x, z) in [(cx - 11, cz - 11), (cx + 7, cz + 7)] {
        if free(p, x, z, 4, 4, 0) {
            let g = p.ground(x, z);
            watchtower(p, x, z, g);
        }
    }
    for (x, z) in [(cx - 11, cz + 7), (cx + 5, cz - 11)] {
        if free(p, x, z, 6, 3, 0) {
            let g = p.ground(x, z);
            kit::container(p, x, z, g, true, false);
        }
    }
    // the radio mast: a steel pole 12 m tall with two cross arms, seen from far; a relay's taller one if the stage's
    // relay is here
    // (west of the camp, else east, north or south, in the yard)
    let h = if relay { RELAY_MAST_M } else { BASE_MAST_M };
    if let Some((ax, az)) = [(cx - 10, cz + 1), (cx + 7, cz + 1), (cx - 1, cz + 8), (cx - 1, cz - 10)].into_iter().find(|&(x, z)| clear_spot(p, x, z, mast_cells(h), mast_cells(h))) {
        mast(p, ax, az, h);
    }
    if relay {
        made.relay = Some([cx, cz]);
    }
    made.base = Some([cx, cz]);
    made.places += 1;
}

/// The Horde's cage (design/ia-generale.md §4, step G5d) by the raiders' camp at (`cx`, `cz`): a cage of steel bars 5 m
/// by 5 m and 2.5 m high, a model by hand (crate::presentation::horde_structures_view), its door toward the camp's
/// house, its middle 7 m from the camp's: north of the house, else south of it, east, west, and with none free and
/// level the stage has no cage. Its middle cell is [`Made::prison`].
fn cage(p: &mut Plot, cx: i32, cz: i32, made: &mut Made) {
    use std::f64::consts::{FRAC_PI_2, PI};
    // (the model's door is on its +Z, toward +Z as it stands: north of the house it is turned so, south of it half
    // round, east and west a quarter)
    let spots = [(cx - 2, cz - 9, 0.0), (cx - 2, cz + 5, PI), (cx + 5, cz - 2, -FRAC_PI_2), (cx - 9, cz - 2, FRAC_PI_2)];
    let Some((x, z, yaw)) = spots.into_iter().find(|&(x, z, _)| clear_spot(p, x, z, 5, 5)) else { return };
    structure(p, PropKind::HordeCage, x, z, 5, 5, 0.0, yaw, [5.0, 2.75, 5.0]);
    made.prison = Some([x + 2, z + 2]);
}

/// A crate or a drum on the ground at (x, z) metres.
fn stores(p: &mut Plot, kind: PropKind, x: f64, z: f64) {
    let g = p.ground(x as i32, z as i32);
    p.props.push(Prop::new(kind, x, f64::from(g), z));
}

/// The depot (R7): a yard walled round with a gate toward the road and one opposite (the tank drives through), a
/// warehouse along one side, a container in a corner, crates and drums by the warehouse's door; its stores are taken
/// as a wreck's are (a point of [`Plot::wrecks`]), its guards' camp stands in the yard (a site).
/// M2 group 5: a village round its square at `at`: the square paved, a well in its middle; four alleys out of it; in
/// each quarter a house facing the square across each of its sides and one walled in its yard at the corner, of one to
/// three storeys, some in ruins; in one quarter the church and its bell tower in place of a house, half the time; a
/// wreck and a barricade of sandbags in the square.
/// `adobe`: the oasis's village (design/deserto.md «Oasi»): its houses of mud brick with flat roofs this many storeys,
/// each behind its courtyard's wall, no church; else the countryside's of brick and plaster under tiled roofs.
fn borgo(p: &mut Plot, c: &ModCfg, at: Vec2, made: &mut Made, adobe: Option<[i32; 2]>) {
    use super::plot::Pave;
    let (cx, cz) = (at.x as i32, at.y as i32);
    let s = c.borgo_square_m;
    let g = p.area_g(cx - s, cz - s, 2 * s, 2 * s);
    p.level_ground(cx - s - 1, cz - s - 1, 2 * s + 2, 2 * s + 2, g, 1);
    for dz in -s..s {
        for dx in -s..s {
            p.pave_col(cx + dx, cz + dz, Pave::Worn);
        }
    }
    // the alleys: 4 m wide, out of the square's sides to the quarters' far edges
    for (ax, az) in [(1i32, 0i32), (-1, 0), (0, 1), (0, -1)] {
        for k in s..s + 20 {
            for w in -2..2 {
                let (x, z) = if ax != 0 { (cx + ax * k, cz + w) } else { (cx + w, cz + az * k) };
                p.pave_col(x, z, Pave::Worn);
            }
        }
    }
    p.keep_area(cx - s, cz - s, 2 * s, 2 * s, 1);
    // the well in the square's middle, or in a corner of it when a road crosses the square (the oasis's track)
    let road_in = p.in_map(cx, cz) && p.road[p.idx(cx, cz)] != 0;
    let (wx, wz) = if road_in { (cx + s - 3, cz + s - 3) } else { (cx, cz) };
    kit::fine_cylinder(p, f64::from(wx), f64::from(wz), 1.6, f64::from(g), 1.0, if adobe.is_some() { fm::ADOBE } else { fm::CONC }, None, None, None);
    let mut well = Prop::new(PropKind::Well, f64::from(wx) + 0.5, f64::from(g) + 1.0, f64::from(wz) + 0.5);
    well.anchor[1] = g;
    p.props.push(well);
    let church = adobe.is_none() && p.r() < 0.5;
    let mut church_built = false;
    let fl = adobe.unwrap_or(c.borgo_floors);
    let floors = |p: &mut Plot| fl[0] + (p.r() * f64::from(fl[1] - fl[0] + 1)) as i32;
    let mut house_at = |p: &mut Plot, x0: i32, z0: i32, w: i32, d: i32, face: [f64; 2], yard: bool| {
        // a metre clear round it (its eaves and parapet stand out over its footprint), moved a metre off the square
        // if a road along an alley takes that metre
        let (ox, oz) = ((x0 + w / 2 - cx).signum(), (z0 + d / 2 - cz).signum());
        let Some((x0, z0)) = [(x0, z0), (x0 + ox, z0), (x0, z0 + oz), (x0 + ox, z0 + oz)].into_iter().find(|&(x, z)| free(p, x - 1, z - 1, w + 2, d + 2, 0)) else {
            return;
        };
        p.level_ground(x0 - 1, z0 - 1, w + 2, d + 2, g, 1);
        let ruin = (p.r() < c.borgo_ruin_p).then(|| 0.4 + p.r() * 0.4);
        let brick = p.r() < 0.6;
        let mud = adobe.is_some();
        let h = House {
            name: if mud { "casa di mattoni crudi" } else { "casa del borgo" },
            wall: if mud { fm::ADOBE } else if brick { fm::BRICK } else { fm::PLAST },
            corner: Some(if mud { fm::ADOBE } else { fm::BRICK }),
            roof: if mud { Roof::Flat } else { Roof::Gable },
            roof_t: Some(if mud { fm::ADOBE } else { fm::TILE }),
            floors: floors(p).min(if ruin.is_some() { 2 } else { 3 }),
            lived: Some(Lived::Folk),
            ruin,
            face,
            ..Default::default()
        };
        house::build(p, x0, z0, w, d, g, &h);
        if (yard || adobe.is_some()) && p.r() < if adobe.is_some() { 0.8 } else { 0.7 } && (adobe.is_none() || free(p, x0 - 2, z0 - 2, w + 4, d + 4, 0)) {
            kit::plot_ring(p, x0 - 2, z0 - 2, w + 4, d + 4, face, true);
        }
        made.places += 1;
    };
    for (sx, sz) in [(1i32, 1i32), (-1, 1), (1, -1), (-1, -1)] {
        // across the square's side along x, then along z, then walled at the corner
        let (wa, da) = (7, 7 + (p.r() * 2.5) as i32);
        let (xa, za) = (if sx > 0 { cx + 2 } else { cx - 2 - wa }, if sz > 0 { cz + s + 1 } else { cz - s - 1 - da });
        if church && (sx, sz) == (-1, -1) {
            if free(p, cx - 8, cz - s - 11, 6, 10, 0) {
                p.level_ground(cx - 9, cz - s - 12, 8, 12, g, 1);
                kit::church(p, cx - 8, cz - s - 11, g);
                church_built = true;
            }
            if free(p, cx - s - 6, cz - s - 6, 3, 3, 0) {
                p.level_ground(cx - s - 7, cz - s - 7, 5, 5, g, 1);
                kit::belltower(p, cx - s - 6, cz - s - 6, g);
            }
        } else {
            house_at(p, xa, za, wa, da, [0.0, -f64::from(sz)], false);
        }
        let (wb, db) = (7 + (p.r() * 2.5) as i32, 7);
        let (xb, zb) = (if sx > 0 { cx + s + 1 } else { cx - s - 1 - wb }, if sz > 0 { cz + 2 } else { cz - 2 - db });
        house_at(p, xb, zb, wb, db, [-f64::from(sx), 0.0], false);
        if !(church && (sx, sz) == (-1, -1)) {
            let (xc, zc) = (if sx > 0 { cx + s + 4 } else { cx - s - 4 - 7 }, if sz > 0 { cz + s + 4 } else { cz - s - 4 - 7 });
            house_at(p, xc, zc, 7, 7, [-f64::from(sx), 0.0], true);
        }
    }
    // a wreck in a corner of the square, a barricade of sandbags across one alley's mouth
    let (wx, wz) = (cx + s - 5, cz - s + 2);
    if free(p, wx, wz, 4, 2, 0) {
        kit::fine_car(p, wx, wz, g, true, fm::METAL);
        p.wrecks.push([wx as f32, wz as f32]);
    }
    let side = (p.r() * 4.0) as i32;
    let (bx, bz, ax) = match side {
        0 => (cx + s + 1, cz - 2, false),
        1 => (cx - s - 2, cz - 2, false),
        2 => (cx - 2, cz + s + 1, true),
        _ => (cx - 2, cz - s - 2, true),
    };
    if free(p, bx, bz, if ax { 4 } else { 1 }, if ax { 1 } else { 4 }, 0) {
        sandbags(p, bx, bz, 4, ax, g);
    }
    p.cover.push([cx, cz]);
    made.places += u32::from(church_built);
    if c.settle.as_deref() == Some("coloni") {
        well_village(p, c, (cx, cz), g, made);
    }
}

/// F0 (design/fazioni.md 3.1): the village a faction holds, the Free Peoples' «borgo del pozzo»: its water tower,
/// its tank in the faction's colour, in a corner of the square; its sign by the well; with `settle_fort` 1 or more a
/// palisade round its quarters, a gate on each alley (roads and buildings left open); its people stand in the square
/// ([`Made::settle`]).
fn well_village(p: &mut Plot, c: &ModCfg, (cx, cz): (i32, i32), g: i32, made: &mut Made) {
    let s = c.borgo_square_m;
    // the tower in the first corner of the square with room, the wreck's corner last
    let corners = [(-1i32, 1i32), (1, 1), (-1, -1), (1, -1)].map(|(dx, dz)| (if dx < 0 { cx - s + 1 } else { cx + s - 5 }, if dz < 0 { cz - s + 1 } else { cz + s - 5 }));
    let tower = blue_tower(p, c, &corners, g, made);
    folk_sign(p, c, (cx, cz), g);
    // two vegetable gardens past the houses (design/fazioni.md 3.1)
    let mut orti = 0;
    'rings: for r in [s + 15, s + 20, s + 26] {
        for k in 0..12 {
            let a = k as f32 / 12.0 * std::f32::consts::TAU;
            let (x, z) = (cx + (a.cos() * r as f32) as i32 - 5, cz + (a.sin() * r as f32) as i32 - 4);
            if free(p, x - 1, z - 1, 12, 10, 0) {
                orto(p, x, z);
                orti += 1;
                if orti == 2 {
                    break 'rings;
                }
            }
        }
    }
    // the palisade: a ring two metres past the houses, its gates on the alleys
    if c.settle_fort >= 1 {
        let r = s + 13;
        let gate = (r - 3, r + 3);
        kit::plot_fence(p, cx - r, cz - r, 2 * r + 1, true, false, gate);
        kit::plot_fence(p, cx - r, cz + r, 2 * r + 1, true, false, gate);
        kit::plot_fence(p, cx - r, cz - r + 1, 2 * r - 1, false, false, (gate.0 - 1, gate.1 - 1));
        kit::plot_fence(p, cx + r, cz - r + 1, 2 * r - 1, false, false, (gate.0 - 1, gate.1 - 1));
    }
    // walled and manned: the lookout's place on the tower's deck, at a corner clear of the tank
    let perch = tower.filter(|_| c.settle_fort >= 2).map(|(x0, z0)| [x0 * 10 + 36, ((f64::from(g) + p.cfg.wtower_h + 0.5) * 10.0).round() as i32, z0 * 10 + 36]);
    made.settle = Some(super::settlements::SettlePlace { at: [cx * 10, (cz + 3) * 10], barrier: None, perch });
}

/// F0: the Free Peoples' water tower, its tank in their colour, at the first of `spots` (its corner) with room;
/// returns that corner.
fn blue_tower(p: &mut Plot, c: &ModCfg, spots: &[(i32, i32)], g: i32, made: &mut Made) -> Option<(i32, i32)> {
    let &(x0, z0) = spots.iter().find(|&&(x, z)| free(p, x - 1, z - 1, 6, 6, 0))?;
    let g = if g == i32::MIN { p.ground(x0 + 2, z0 + 2) } else { g };
    let k = p.structs.len();
    kit::water_tower(p, x0, z0, g, false);
    if c.settle_col != 0
        && let Some(st) = p.structs.get_mut(k)
    {
        st.tint = Some((fm::METAL, c.settle_col));
    }
    made.places += 1;
    Some((x0, z0))
}

/// F0: the faction's board by (`at`), its plain board in its colour (design/fazioni.md 5 row 5).
fn folk_sign(p: &mut Plot, c: &ModCfg, (cx, cz): (i32, i32), g: i32) {
    let mut sign = Prop::new(PropKind::Sign, f64::from(cx) + 2.5, f64::from(g) + 1.6, f64::from(cz) - 2.5);
    sign.anchor[1] = g - 1;
    sign.col = (c.settle_col != 0).then_some(c.settle_col);
    sign.sign = Some(super::plot::Sign { tex: "borgo", w: 1.4, h: 0.9 });
    p.props.push(sign);
}

/// A vegetable garden, 10 x 8 m from (x, z): a fence with its gate and four rows of crops (straw-coloured ridges a
/// hand high: the fine grid has no green).
fn orto(p: &mut Plot, x: i32, z: i32) {
    kit::plot_ring(p, x, z, 10, 8, [0.0, -1.0], false);
    let g = p.ground(x + 5, z + 4);
    let st = p.obj_struct("orto", x + 1, z + 1, 8, 6, g, 1);
    let gf = f64::from(g);
    for k in 0..4 {
        let rz = f64::from(z) + 1.75 + f64::from(k) * 1.5;
        p.structs[st].fbox(f64::from(x) + 1.5, gf, rz, f64::from(x) + 8.5, gf + 0.25, rz + 0.5, fm::HAY);
    }
    p.keep_area(x, z, 10, 8, 1);
}

/// M2 group 5: a ruined petrol station on tile (`col`, `row`) by the crossroads: its canopy, pumps and shop, two
/// wrecks by its forecourt and `fuel_drums` drums of fuel about it, which burst when they are hit.
fn fuel_station(p: &mut Plot, lay: &Layout, c: &ModCfg, col: usize, row: usize, made: &mut Made) {
    let Some((x0, z0, g)) = spot(p, lay, col, row, 12, 12, 2, 30) else { return };
    p.level_ground(x0 - 1, z0 - 1, 14, 14, g, 1);
    kit::petrol_station(p, x0, z0, g);
    made.places += 1;
    for (k, (dx, dz)) in [(-3, 1), (8, 9)].into_iter().enumerate() {
        let (wx, wz) = (x0 + dx, z0 + dz);
        if free(p, wx, wz, if k == 0 { 2 } else { 4 }, if k == 0 { 4 } else { 2 }, 0) {
            kit::fine_car(p, wx, wz, g, k == 1, fm::METAL);
            p.wrecks.push([wx as f32, wz as f32]);
        }
    }
    for k in 0..c.fuel_drums {
        let a = k as f64 * 1.1 + p.r() * 0.5;
        let (x, z) = (f64::from(x0) + 6.0 + a.cos() * (5.0 + p.r() * 2.0), f64::from(z0) + 5.0 + a.sin() * (5.0 + p.r() * 2.0));
        if !free(p, x as i32, z as i32, 1, 1, 0) {
            continue;
        }
        let mut d = Prop::new(PropKind::FuelDrum, x + 0.5, f64::from(g), z + 0.5);
        d.anchor[1] = g - 1;
        d.crush = true;
        d.col = Some(0x9a2a1e);
        p.props.push(d);
    }
    let mut fire = Prop::new(PropKind::Fire, f64::from(x0) + 11.5, f64::from(g), f64::from(z0) + 1.5);
    fire.anchor[1] = g - 1;
    p.props.push(fire);
    p.cover.push([x0 + 6, z0 + 5]);
}

fn depot(p: &mut Plot, tx: i32, tz: i32, t: i32, made: &mut Made) {
    let (x0, z0, w, d) = (tx + 3, tz + 3, t - 6, t - 6);
    let g = p.area_g(x0, z0, w, d);
    p.level_ground(x0, z0, w, d, g, 1);
    let face = face_road(p, x0, z0, w, d);
    let ns = face[1].abs() > face[0].abs();
    let (gx, gz) = ((w / 2 - 3, w / 2 + 2), (d / 2 - 4, d / 2 + 1));
    let none = (-1, -1);
    kit::plot_fence(p, x0, z0, w, true, true, if ns { gx } else { none });
    kit::plot_fence(p, x0, z0 + d - 1, w, true, true, if ns { gx } else { none });
    kit::plot_fence(p, x0, z0 + 1, d - 2, false, true, if ns { none } else { gz });
    kit::plot_fence(p, x0 + w - 1, z0 + 1, d - 2, false, true, if ns { none } else { gz });
    // the warehouse along the side the drive leaves free, its door toward the yard
    let (hx, hz, hw, hd, door) = if ns { (x0 + 2, z0 + 5, 8, 14, [1.0, 0.0]) } else { (x0 + 5, z0 + 2, 14, 8, [0.0, 1.0]) };
    if free(p, hx, hz, hw, hd, 0) {
        let o = House {
            name: "magazzino",
            lived: Some(Lived::Raid),
            wall: fm::CONC,
            corner: Some(fm::CONC),
            roof: Roof::Gable,
            roof_t: Some(fm::METAL),
            win: false,
            door_w: 3,
            door_h: 3.0,
            face: door,
            ..Default::default()
        };
        house::build(p, hx, hz, hw, hd, g, &o);
    }
    // the stores before its door, the container in the far corner
    let (sx, sz) = if ns { (f64::from(hx + hw) + 1.5, f64::from(hz + 3)) } else { (f64::from(hx + 3), f64::from(hz + hd) + 1.5) };
    for k in 0..4 {
        let o = f64::from(k) * 1.5;
        let (x, z) = if ns { (sx, sz + o) } else { (sx + o, sz) };
        stores(p, if k % 2 == 0 { PropKind::Crate } else { PropKind::Barrel }, x + 0.5, z + 0.5);
    }
    p.wrecks.push([sx as f32, sz as f32]);
    p.cover.push([sx as i32, sz as i32]);
    // the depot itself, what the Horde keeps and we take or blow up (design/ia-generale.md §4): in the yard's open
    // half, across the drive from the warehouse
    let (ux, uz) = if ns { (x0 + w - 6, z0 + d / 2 + 3) } else { (x0 + w / 2 + 3, z0 + d - 6) };
    p.depots.push([ux as f32 + 0.5, uz as f32 + 0.5]);
    let (cx, cz, ax) = if ns { (x0 + w - 5, z0 + 2, false) } else { (x0 + 2, z0 + d - 5, true) };
    if free(p, cx, cz, if ax { 6 } else { 3 }, if ax { 3 } else { 6 }, 0) {
        kit::container(p, cx, cz, g, ax, true);
    }
    made.places += 1;
}

/// The wreck (R7): a convoy caught in the open, a container thrown off its truck, two cars burnt, crates and tyres
/// strewn round; a sandbag row and a stretch of broken wall the only cover near. Each car is a wreck to strip.
fn convoy_wreck(p: &mut Plot, tx: i32, tz: i32, t: i32, made: &mut Made) {
    let (cx, cz) = (tx + t / 2, tz + t / 2);
    let g = p.ground(cx, cz);
    if free(p, cx - 3, cz - 2, 7, 4, 0) {
        kit::container(p, cx - 3, cz - 1, g, true, false);
    }
    for (x, z, ax) in [(cx - 9, cz + 3, false), (cx + 5, cz - 6, true)] {
        if free(p, x - 2, z - 2, 6, 6, 0) {
            let gz = p.ground(x, z);
            kit::fine_car(p, x - 1, z - 1, gz, ax, fm::METAL);
            p.wrecks.push([x as f32, z as f32]);
            p.cover.push([x, z]);
        }
    }
    for k in 0..6 {
        let a = f64::from(k) * 1.1 + 0.4;
        let r = 4.5 + f64::from(k % 3);
        let (x, z) = (f64::from(cx) + a.cos() * r, f64::from(cz) + a.sin() * r);
        if p.in_map(x as i32, z as i32) && p.road[p.idx(x as i32, z as i32)] == 0 {
            stores(p, if k % 2 == 0 { PropKind::Crate } else { PropKind::Tyres }, x, z);
        }
    }
    if free(p, cx - 13, cz - 9, 5, 1, 0) {
        let gs = p.ground(cx - 13, cz - 9);
        sandbags(p, cx - 13, cz - 9, 5, true, gs);
    }
    if free(p, cx + 9, cz + 6, 1, 6, 0) {
        let gw = p.ground(cx + 9, cz + 6);
        kit::perim_wall(p, cx + 9, cz + 6, 6, false, gw, fm::BRICK);
        p.cover.push([cx + 9, cz + 8]);
    }
    made.places += 1;
}

/// The checkpoint (M2) at `at` on a road of class `class`, the road running along `dir`: a striped pole across it
/// (the road stays open), a sandbag nest on each verge, a container behind each, hedgehogs funnelling in to the pole,
/// a guard hut and a watchtower off the verges.
fn checkpoint(p: &mut Plot, at: Vec2, dir: Vec2, class: u32, made: &mut Made) {
    let half = if class == roads::MAIN { p.cfg.road_w_main } else { p.cfg.road_w_road } as f32 / 2.0;
    let perp = dir.perp();
    let (ax, az) = (at.x.floor() as i32, at.y.floor() as i32);
    let along_x = dir.x.abs() > dir.y.abs();
    let top = p.col_top(ax, az);
    let mut bar = Prop::new(PropKind::Barrier, f64::from(ax) + 0.5, f64::from(top), f64::from(az) + 0.5);
    bar.yaw = f64::from(-perp.y).atan2(f64::from(perp.x));
    bar.anchor = [ax, -1, az];
    p.props.push(bar);
    let cell = |v: Vec2| (v.x.floor() as i32, v.y.floor() as i32);
    for side in [1.0f32, -1.0] {
        // the nest: a row along the verge and a short return, facing up the road
        let (x, z) = cell(at + perp * side * (half + 1.5) - dir * 4.0);
        let (rx, rz) = cell(at + perp * side * (half + 2.5) - dir * 4.0);
        let (w, d) = if along_x { (4, 1) } else { (1, 4) };
        let (rw, rd) = if along_x { (1, 2) } else { (2, 1) };
        if free(p, x, z, w, d, 1) && free(p, rx, rz, rw, rd, 1) {
            let g = p.ground(x, z);
            sandbags(p, x, z, 4, along_x, g);
            sandbags(p, rx, rz, 2, !along_x, g);
        }
        // the container behind it
        let (x, z) = cell(at + perp * side * (half + 4.5) + dir * 3.0);
        let (w, d) = if along_x { (6, 3) } else { (3, 6) };
        if free(p, x, z, w, d, 1) {
            let gc = p.ground(x, z);
            kit::container(p, x, z, gc, along_x, false);
        }
        // hedgehogs on the verge, before and after
        for k in [-12.0f32, -8.0, 8.0] {
            let (x, z) = cell(at + perp * side * (half + 1.0) + dir * k);
            if free(p, x - 1, z - 1, 3, 3, 0) {
                let gh = p.ground(x, z);
                kit::hedgehog(p, x, z, gh);
            }
        }
    }
    // the guard hut on one side, the watchtower on the other: the first spots free of the road, the hedges and
    // what stands, across the road and along it
    let mut hut_side = 0.0f32;
    for (side, k) in [(1.0f32, 2.0f32), (-1.0, 2.0), (1.0, -6.0), (-1.0, -6.0), (1.0, 10.0), (-1.0, 10.0)] {
        let (hx, hz) = cell(at + perp * side * (half + 7.0) + dir * k);
        if free(p, hx - 2, hz - 2, 4, 4, 2) {
            let g = p.area_g(hx - 2, hz - 2, 4, 4);
            p.level_ground(hx - 2, hz - 2, 4, 4, g, 0);
            let face = -perp * side;
            let o = House { name: "posto di blocco", wall: fm::CONC, roof: Roof::Flat, roof_t: Some(fm::CONC), face: [f64::from(face.x), f64::from(face.y)], ..Default::default() };
            house::build(p, hx - 2, hz - 2, 4, 4, g, &o);
            hut_side = side;
            break;
        }
    }
    let other = if hut_side == 0.0 { 1.0 } else { -hut_side };
    for k in [-2.0f32, 6.0, -10.0] {
        let (wx, wz) = cell(at + perp * other * (half + 7.0) + dir * k);
        if free(p, wx - 2, wz - 2, 4, 4, 2) {
            let gw = p.ground(wx, wz);
            watchtower(p, wx - 2, wz - 2, gw);
            break;
        }
    }
    made.places += 1;
}

/// Tries `n` times to place a `w` × `d` footprint at random in a tile, off the roads; its corner and ground.
#[allow(clippy::too_many_arguments)]
fn spot(p: &mut Plot, lay: &Layout, col: usize, row: usize, w: i32, d: i32, clear: i32, n: u32) -> Option<(i32, i32, i32)> {
    let t = lay.t as i32;
    let (tx, tz) = (col as i32 * t, row as i32 * t);
    for _ in 0..n {
        let x0 = tx + 2 + (p.r() * f64::from((t - w - 4).max(1))) as i32;
        let z0 = tz + 2 + (p.r() * f64::from((t - d - 4).max(1))) as i32;
        if free(p, x0, z0, w, d, clear) {
            let g = p.area_g(x0, z0, w, d);
            return Some((x0, z0, g));
        }
    }
    None
}

/// What stands on each tile, by its lot; the trees' masks (1 a wood, 2 a hedge, 3 bushes with a few trees, 4 bushes
/// alone).
fn fill_lots(p: &mut Plot, lay: &Layout, c: &ModCfg, seed: u64, wood: &mut [u8], made: &mut Made) {
    let n = lay.side;
    let t = lay.t as i32;
    for row in 0..lay.g {
        for col in 0..lay.g {
            let (tx, tz) = (col as i32 * t, row as i32 * t);
            // the raiders' camp, where its site stands (see the sites below), if it is on this tile
            let camp_here = lay
                .camp
                .filter(|cp| (cp.x as i32).div_euclid(t) == col as i32 && (cp.y as i32).div_euclid(t) == row as i32)
                .map(|cp| ((cp.x as i32).clamp(20, p.n - 21), (cp.y as i32).clamp(20, p.n - 21)));
            match lay.lot[lay.tile(col, row)] {
                Lot::Ruins => {
                    let k = 2 + (p.r() * 2.5) as u32;
                    for _ in 0..k {
                        let (w, d) = (6 + (p.r() * 4.0) as i32, 6 + (p.r() * 3.0) as i32);
                        if let Some((x0, z0, g)) = spot(p, lay, col, row, w, d, 3, 25) {
                            p.level_ground(x0 - 1, z0 - 1, w + 2, d + 2, g, 1);
                            let face = face_road(p, x0, z0, w, d);
                            let brick = p.r() < 0.7;
                            let floors = 1 + (p.r() * 1.7) as i32;
                            let ruin = 0.45 + p.r() * 0.4;
                            let h = House {
                                name: "rudere",
                                wall: if brick { fm::BRICK } else { fm::PLAST },
                                corner: Some(fm::BRICK),
                                roof: Roof::Gable,
                                roof_t: Some(fm::TILE),
                                floors,
                                lived: Some(Lived::Folk),
                                ruin: Some(ruin),
                                face,
                                ..Default::default()
                            };
                            house::build(p, x0, z0, w, d, g, &h);
                            made.places += 1;
                        }
                    }
                    if let Some((x0, z0, _)) = spot(p, lay, col, row, 5, 5, 2, 15) {
                        kit::build_ruin(p, x0 + 2, z0 + 2, 4);
                        p.cover.push([x0 + 2, z0 + 2]);
                    }
                }
                Lot::Farm => {
                    if let Some((x0, z0, g)) = spot(p, lay, col, row, 22, 16, 2, 25) {
                        p.level_ground(x0, z0, 22, 16, g, 1);
                        let face = face_road(p, x0, z0, 22, 16);
                        kit::farmhouse(p, x0, z0, g, face);
                        kit::barn(p, x0 + 11, z0 + 1, g, face);
                        kit::silo(p, x0 + 2, z0 + 11, g);
                        for k in 0..4 {
                            p.props.push(Prop::new(PropKind::Hay, f64::from(x0 + 8 + k) + 0.5, f64::from(g), f64::from(z0 + 13) + 0.5));
                        }
                        made.places += 1;
                    }
                }
                // the Horde's base instead, on a stage that has one: round the camp, on the outpost's tile it stands in
                Lot::Outpost if c.horde_base && made.base.is_none() && camp_here.is_some() => {
                    let (cx, cz) = camp_here.unwrap_or_default();
                    horde_base(p, cx, cz, t, made, c.relay && made.relay.is_none(), c.prison);
                }
                Lot::Outpost => {
                    // the raiders' camp (a site) in the middle; containers and sandbags round it, a watchtower
                    let (cx, cz) = (tx + t / 2, tz + t / 2);
                    let g = p.ground(cx, cz);
                    let ring = [(cx - 12, cz - 12, true), (cx + 6, cz - 12, true), (cx - 12, cz + 10, true), (cx + 9, cz + 8, false)];
                    for (k, (x, z, ax)) in ring.into_iter().enumerate() {
                        if free(p, x, z, if ax { 6 } else { 3 }, if ax { 3 } else { 6 }, 0) {
                            kit::container(p, x, z, g, ax, k == 1);
                        }
                    }
                    for (x, z, len, ax) in [(cx - 4, cz - 13, 5, true), (cx - 13, cz - 3, 5, false), (cx + 12, cz - 3, 5, false)] {
                        if free(p, x, z, if ax { len } else { 1 }, if ax { 1 } else { len }, 0) {
                            sandbags(p, x, z, len, ax, g);
                        }
                    }
                    if free(p, cx + 3, cz + 9, 4, 4, 0) {
                        watchtower(p, cx + 3, cz + 9, g);
                    }
                    // the Horde's prisoners, on a stage that has them: the cage by the camp
                    if let (true, None, Some((kx, kz))) = (c.prison, made.prison, camp_here) {
                        cage(p, kx, kz, made);
                    }
                    // the Horde's radio relay, on a stage that has one and no base: its antenna by the camp
                    if let (true, false, None, Some((kx, kz))) = (c.relay, c.horde_base, made.relay, camp_here) {
                        relay_mast(p, kx, kz, made);
                    }
                    // the radio post's spot by the camp, after the Horde's structures round it
                    if let Some((kx, kz)) = camp_here {
                        super::sites::post_pads(p, &mut made.posts, |s| (s.x - kx).abs() <= 1 && (s.z - kz).abs() <= 1);
                    }
                    // the outpost the Horde is building, on a stage that has one and no base: its site by the camp
                    if let (true, false, None, Some((kx, kz))) = (c.site, c.horde_base, made.site, camp_here) {
                        building_site(p, kx, kz, made);
                    }
                }
                Lot::Depot => depot(p, tx, tz, t, made),
                Lot::Borgo => {
                    // the village once, from the tile at its square's lower corner
                    if let Some(at) = lay.borgo
                        && (at.x as i32, at.y as i32) == (tx + t, tz + t)
                    {
                        borgo(p, c, at, made, lay.sand.as_ref().and(c.desert.as_ref()).map(|d| d.oasis_floors));
                    }
                }
                Lot::Fuel => fuel_station(p, lay, c, col, row, made),
                Lot::Wreck => convoy_wreck(p, tx, tz, t, made),
                Lot::Checkpoint => {
                    if let Some((at, dir, class)) = lay.checkpoint {
                        checkpoint(p, at, dir, class, made);
                    }
                }
                Lot::Trench => {
                    // a trench facing the river, sandbags on its lip, hedgehogs before it
                    let toward = lay.ford_at.map_or(Vec2::Y, |f| (f - lay.mid(col, row)).normalize_or(Vec2::Y));
                    let along_x = toward.y.abs() >= toward.x.abs();
                    let (cx, cz) = (tx + t / 2, tz + t / 2);
                    let sgn = if along_x { toward.y.signum() as i32 } else { toward.x.signum() as i32 };
                    let front = sgn * 6;
                    let g = p.ground(cx, cz);
                    for k in -9..=9 {
                        // zigzag every 6 m
                        let jog = if (k + 9) / 6 % 2 == 0 { 0 } else { 1 };
                        for wdt in 0..2 {
                            let (x, z) = if along_x { (cx + k, cz + front + jog + wdt) } else { (cx + front + jog + wdt, cz + k) };
                            if p.in_map(x, z) {
                                let i = p.idx(x, z);
                                if p.road[i] == 0 && p.land.wt[i] < 0.0 {
                                    p.land.hf[i] = g as f32 - 1.25;
                                    p.keep[i] = true;
                                }
                            }
                        }
                    }
                    let lip = front + sgn * 3;
                    for k in [-9, -3, 3] {
                        let (x, z) = if along_x { (cx + k, cz + lip) } else { (cx + lip, cz + k) };
                        if free(p, x, z, if along_x { 5 } else { 1 }, if along_x { 1 } else { 5 }, 0) {
                            sandbags(p, x, z, 5, along_x, g);
                        }
                    }
                    for k in [-8, -4, 0, 4, 8] {
                        let (x, z) = if along_x { (cx + k, cz + lip + sgn * 4) } else { (cx + lip + sgn * 4, cz + k) };
                        if free(p, x - 1, z - 1, 3, 3, 0) {
                            let gz = p.ground(x, z);
                            kit::hedgehog(p, x, z, gz);
                        }
                    }
                }
                Lot::Marsh => {
                    // reeds along the pools' edges (bushes: they hide a man, a hull crushes them), gaps to the water
                    for z in tz..tz + t {
                        for x in tx..tx + t {
                            let v = marsh_v(x, z, tx, tz, t, seed);
                            if v > MARSH_POOL - 0.06 && v <= MARSH_POOL && hash2(x, z, 79) < 0.55 && p.in_map(x, z) && wood[x as usize + n * z as usize] == 0 {
                                wood[x as usize + n * z as usize] = 4;
                            }
                        }
                    }
                }
                Lot::Bluff if !c.looks.get(lay.look).is_none_or(|l| l.bluff_wood) => {}
                Lot::Bluff => {
                    // the bluffs' tops wooded in patches, their rims left bare so the wall reads from the valley
                    let s = (seed as i32) ^ 0x3e;
                    for z in tz..tz + t {
                        for x in tx..tx + t {
                            if p.in_map(x, z) && fbm(f64::from(x) / 17.0, f64::from(z) / 17.0, s, 2) > 0.56 {
                                wood[x as usize + n * z as usize] = 1;
                            }
                        }
                    }
                }
                Lot::Wood => {
                    let s = (seed as i32) ^ 0x3d;
                    for z in tz..tz + t {
                        for x in tx..tx + t {
                            // frayed edges: the wood thins toward its tile's rim, by a noise
                            let e = f64::from((x - tx).min(tx + t - 1 - x).min(z - tz).min(tz + t - 1 - z)) / 8.0;
                            if p.in_map(x, z) && fbm(f64::from(x) / 11.0, f64::from(z) / 11.0, s, 2) * 0.8 + e.min(1.0) * 0.5 > 0.62 {
                                wood[x as usize + n * z as usize] = 1;
                            }
                        }
                    }
                }
                Lot::Field => {
                    // hedgerows on two sides, two metres thick: bushes with a few trees, bales in a row
                    for k in 0..t {
                        for (x, z) in [(tx + k, tz + 1), (tx + k, tz + 2), (tx + 1, tz + k), (tx + 2, tz + k)] {
                            if p.in_map(x, z) {
                                wood[x as usize + n * z as usize] = 3;
                            }
                        }
                    }
                    let k = 3 + (p.r() * 4.0) as i32;
                    if let Some((x0, z0, g)) = spot(p, lay, col, row, 2 * k, 2, c.road_clear_m, 10) {
                        for j in 0..k {
                            p.props.push(Prop::new(PropKind::Hay, f64::from(x0 + j * 2) + 0.5, f64::from(g), f64::from(z0) + 0.5));
                        }
                    }
                }
                Lot::Pond => {
                    // reeds round the marsh, on the dry ground, with gaps a hull drives through to the water (R6:
                    // cover for men by the water; the director, 2026-12-12: the pond must not be walled by trees)
                    let m = lay.mid(col, row);
                    let turn = hash2(col as i32, row as i32, 78) as f32 * std::f32::consts::TAU;
                    let r0 = c.pond_r_m;
                    let (tx, tz) = (col as i32 * t, row as i32 * t);
                    for z in tz..tz + t {
                        for x in tx..tx + t {
                            let d = Vec2::new(x as f32 + 0.5, z as f32 + 0.5).distance(m);
                            let a = (z as f32 + 0.5 - m.y).atan2(x as f32 + 0.5 - m.x);
                            let gap = (a * 3.0 + turn).sin() > 0.45;
                            if d > r0 * 0.9 && d < r0 * 1.45 && !gap && hash2(x, z, 77) < 0.8 && p.in_map(x, z) && wood[x as usize + n * z as usize] == 0 {
                                wood[x as usize + n * z as usize] = 3;
                            }
                        }
                    }
                }
                Lot::Meadow => {
                    // one lone cover: a wreck, a rock or a broken wall
                    let what = p.r();
                    if let Some((x0, z0, g)) = spot(p, lay, col, row, 6, 6, 2, 10) {
                        if what < 0.4 {
                            let ax = p.r() < 0.5;
                            kit::fine_car(p, x0 + 1, z0 + 2, g, ax, fm::METAL);
                            p.wrecks.push([x0 as f32 + 1.0, z0 as f32 + 2.0]);
                        } else if what < 0.7 {
                            kit::rock_outcrop(p, x0 + 3, z0 + 3, 2.5, 1.5);
                        } else {
                            kit::perim_wall(p, x0, z0 + 3, 5, true, g, fm::BRICK);
                        }
                        p.cover.push([x0 + 3, z0 + 3]);
                    }
                    // R6: lone trees, three small clumps in the grass (a meadow's way once ran 47 m bare, seed 8)
                    let (tx, tz) = (col as i32 * t, row as i32 * t);
                    for _ in 0..3 {
                        let cx = tx + 5 + (p.r() * f64::from(t - 10)) as i32;
                        let cz = tz + 5 + (p.r() * f64::from(t - 10)) as i32;
                        for dz in -2..=2i32 {
                            for dx in -2..=2i32 {
                                let (x, z) = (cx + dx, cz + dz);
                                if dx * dx + dz * dz <= 4 && p.in_map(x, z) && wood[x as usize + n * z as usize] == 0 {
                                    wood[x as usize + n * z as usize] = if dx * dx + dz * dz <= 1 { 2 } else { 3 };
                                }
                            }
                        }
                    }
                }
                _ => {}
            }
        }
    }
    // along the roads: a wreck on the verge, a pair of hedgehogs, a sandbag nest, never on the roadway; the sides
    // taken in turn, and when the spot is not free the other side, then a few metres on (R6: cover every 40 m at most);
    // the tracks too, never in the water (the ford's way on foot once ran 102 m bare, seed 4)
    let clear = c.road_clear_m;
    for (wi, w) in lay.ways.iter().enumerate() {
        if w.pts.len() < 3 {
            continue;
        }
        let mut s = c.roadside_every_m[0] * 0.5;
        let len = (w.pts.len() as f32 - 1.0) * 2.0;
        let mut k = 0u32;
        while s < len - 10.0 {
            let first = if (k + wi as u32) % 2 == 0 { 1.0 } else { -1.0 };
            'tries: for (shift, side) in [(0.0, first), (0.0, -first), (4.0, first), (4.0, -first), (-4.0, first), (-4.0, -first)] {
                let i = (((s + shift).max(0.0) / 2.0) as usize).min(w.pts.len() - 2);
                let (a, bb) = (w.pts[i], w.pts[i + 1]);
                let dir = (bb - a).normalize_or(Vec2::Y);
                let off = a + dir.perp() * side * (5.5 + clear as f32);
                let (x, z) = (off.x as i32, off.y as i32);
                let ax = dir.x.abs() > dir.y.abs();
                match k % 3 {
                    0 if free(p, x - 2, z - 2, 5, 5, 0) => {
                        let g = p.ground(x, z);
                        kit::fine_car(p, x - 1, z - 1, g, ax, fm::METAL);
                        p.wrecks.push([x as f32, z as f32]);
                        p.cover.push([x, z]);
                    }
                    1 if free(p, x - 1, z - 1, 6, 6, 0) => {
                        let g = p.ground(x, z);
                        kit::hedgehog(p, x, z, g);
                        let (x2, z2) = if ax { (x + 3, z) } else { (x, z + 3) };
                        let g2 = p.ground(x2, z2);
                        kit::hedgehog(p, x2, z2, g2);
                    }
                    2 if free(p, x - 1, z - 1, 5, 5, 0) => {
                        let g = p.ground(x, z);
                        sandbags(p, x - 1, z - 1, 4, true, g);
                        sandbags(p, x - 1, z, 3, false, g);
                    }
                    _ => continue 'tries,
                }
                break;
            }
            k += 1;
            let span = c.roadside_every_m[1] - c.roadside_every_m[0];
            s += c.roadside_every_m[0] + span * hash2(wi as i32, k as i32, 78) as f32;
        }
    }
}

/// Makes the map of a stage of modules: `stage(k)` as stage `k` of [`super::GEN_STAGES`] begins.
/// The seed of the `k`th try of a stage (the first is the stage's own).
pub fn try_seed(seed: u32, k: u32) -> u32 {
    if k == 0 { seed } else { seed.wrapping_mul(2_654_435_761).wrapping_add(k.wrapping_mul(40_503)) | 1 }
}

/// What the gates of step M1 close and look for on a stage built from `seed`: the crossings, each a segment and a
/// reach (each bridge along its deck; the ford across the river's width), and the goals on foot, metres.
pub fn gate_marks(c: &ModCfg, seed: u32, land: &MapLand) -> (Vec<[f32; 5]>, Vec<[f32; 2]>) {
    let looked = looked(c, u64::from(seed));
    let c = &looked;
    let lay = plan(c, u64::from(seed));
    let mut cuts: Vec<[f32; 5]> = land.bridges.iter().map(|b| [b.a[0], b.a[1], b.b[0], b.b[1], b.half_w + 2.0]).collect();
    if let Some(f) = lay.ford_at {
        cuts.push([f.x, f.y, f.x, f.y, c.river_w_m[1] * 0.5 + c.ford_half_m + 2.0]);
    }
    let mut goals = Vec::new();
    for row in 0..lay.g {
        for col in 0..lay.g {
            if matches!(lay.lot[lay.tile(col, row)], Lot::Outpost | Lot::Trench | Lot::Ruins | Lot::Farm | Lot::Depot | Lot::Wreck | Lot::Checkpoint | Lot::Fuel) {
                let m = lay.mid(col, row);
                goals.push([m.x, m.y]);
            }
        }
    }
    if let Some(b) = lay.borgo {
        goals.push([b.x + 3.0, b.y + 3.0]);
    }
    (cuts, goals)
}

/// The hull the gates drive: the tank's footprint and limits (`[tank]` in config/game.toml), no swimming.
pub fn gate_hull(cfg: &GameConfig) -> super::quality::Hull {
    super::quality::Hull { id: "carro".into(), height_m: 2.0, step_m: cfg.tank.step_max_m, deep_m: cfg.tank.deep_water_m, swims: false, half_width_m: cfg.tank.half_width_m, grade_max: cfg.tank.pitch_max.hypot(cfg.tank.roll_max) }
}

/// The gates of step M1 on a stage built from `seed`: what it fails, in words (empty: it passes).
pub fn gate_failures(cfg: &GameConfig, c: &ModCfg, seed: u32, map: &VoxelMap, land: &MapLand) -> Vec<String> {
    let looked = looked(c, u64::from(seed));
    let c = &looked;
    let (cuts, goals) = gate_marks(c, seed, land);
    let mut out = super::quality::gates(map, land, &cfg.pathing, &cfg.quality, &gate_hull(cfg), &cuts, &goals).failures(c.open_max_m);
    // F0 (design/fazioni.md 3.1): the faction holding the sector has its village on the stage
    if let Some(f) = &c.settle
        && land.made.settle.is_none()
    {
        out.push(format!("nessun borgo per l'insediamento dei {f}"));
    }
    // M2 group 4: the hill's top, the ridge's crest and the quarry's floor reached on foot and by the hull
    let lay = plan(c, u64::from(seed));
    if !lay.rises.is_empty() {
        let tops: Vec<[f32; 2]> = lay.rises.iter().map(|rz| rise_top(c, rz, 0.0, u64::from(seed)).to_array()).collect();
        let got = super::quality::tops(map, land, &cfg.pathing, &gate_hull(cfg), &tops, TOP_REACH_M);
        for (rz, [foot, hull]) in lay.rises.iter().zip(got) {
            let what = match rz.kind {
                RiseKind::Hill => "la cima della collina",
                RiseKind::Ridge => "il crinale",
                RiseKind::Quarry => "il fondo della cava",
            };
            if !foot {
                out.push(format!("{what} non si raggiunge a piedi"));
            }
            if !hull {
                out.push(format!("{what} non si raggiunge col carro"));
            }
        }
    }
    // M7: the dam's ledge reached on foot (the engineers' way to the gate), and the lake let down over the camp and not
    // over the start
    if let Some(dm) = lay.mount.as_ref().and_then(|m| m.dam.as_ref()) {
        let got = super::quality::tops(map, land, &cfg.pathing, &gate_hull(cfg), &[dm.ledge.to_array()], TOP_REACH_M);
        if !got.first().is_some_and(|g| g[0]) {
            out.push("la cengia della diga non si raggiunge a piedi".into());
        }
        let n = lay.side;
        let (hf, wt) = (&land.land.hf, &land.land.wt);
        let held = |i: usize| {
            let p = Vec2::new((i % n) as f32 + 0.5, (i / n) as f32 + 0.5);
            wt[i] >= 0.0 || dm.across(p) >= 0.0 && p.distance(dm.lake) < dm.r + 6.0 || (0.0..dm.w).contains(&dm.across(p))
        };
        let need = c.mountain.as_ref().map_or(0.6, |mc| mc.flood_camp_m);
        let cell = |p: Vec2| (p.x.max(0.0) as usize).min(n - 1) + n * (p.y.max(0.0) as usize).min(n - 1);
        match super::mountain::flood_pour(hf, wt, n, dm.ledge, &held) {
            None => out.push("la piena della diga scorre via e non allaga la gola".into()),
            Some((level, under)) => {
                let camp = cell(lay.camp.unwrap_or(dm.ledge));
                if !under[camp] || level - hf[camp] < need {
                    out.push(format!("la piena lascia il campo sotto {:.2} m d'acqua", (level - hf[camp]).max(0.0)));
                }
                if under[cell(lay.start)] {
                    out.push("la piena arriva alla partenza".into());
                }
            }
        }
    }
    out
}

/// A rise's top (or floor) is reached when the ground this near its middle is, metres.
pub const TOP_REACH_M: f32 = 2.5;

/// A stage of modules and the seed it was built from at last: built from `seed` and measured; if a gate fails, built
/// again from [`try_seed`], `gate_tries` times at most (the last built is kept, with what it failed written out).
pub fn generate_tried(cfg: &GameConfig, c: &ModCfg, seed: u32, stage: &mut dyn FnMut(usize)) -> Result<(VoxelMap, MapLand, u32), String> {
    let mut last = None;
    for k in 0..c.gate_tries.max(1) {
        let s = try_seed(seed, k);
        let (map, land) = build(cfg, c, s, stage)?;
        let fail = gate_failures(cfg, c, s, &map, &land);
        if fail.is_empty() {
            if k > 0 {
                println!("rustline moduli: tappa {seed} costruita al tentativo {} (seme {s})", k + 1);
            }
            return Ok((map, land, s));
        }
        println!("rustline moduli: tappa {seed}, tentativo {} (seme {s}) scartato: {}", k + 1, fail.join("; "));
        last = Some((map, land, s));
    }
    last.ok_or_else(|| "nessuna tappa costruita".to_string())
}

/// A stage of modules, past the gates of step M1 ([`generate_tried`]).
pub fn generate(cfg: &GameConfig, c: &ModCfg, seed: u32, stage: &mut dyn FnMut(usize)) -> Result<(VoxelMap, MapLand), String> {
    generate_tried(cfg, c, seed, stage).map(|(m, l, _)| (m, l))
}

/// A stage of modules built from `seed`, without the gates.
pub fn build(cfg: &GameConfig, c: &ModCfg, seed: u32, stage: &mut dyn FnMut(usize)) -> Result<(VoxelMap, MapLand), String> {
    let t0 = Instant::now();
    stage(0);
    // the values the stage's look changes (the mountain's terraces, hills and ridges) hold in the building too
    let looked = looked(c, u64::from(seed));
    let c = &looked;
    let lay = plan(c, u64::from(seed));
    let n = lay.side;
    let mut materials = MaterialTable::new(&cfg.material)?;
    let ids = GroundIds::resolve(&materials)?;
    let mut rc = cfg.relief.clone();
    rc.map_size_m = n as u32;
    let pick = MapPick { size_m: Some(n as u32), ..MapPick::test() };
    let mut land: Relief = relief::generate_with(&rc, seed, &pick, &cfg.map);
    if land.n != n {
        return Err(format!("il rilievo ha {} celle, la tappa {n}", land.n));
    }
    let base = cfg.gis.base_m as f32;
    let (_, wl) = heights(c, base);
    let (hf, wt, profiles) = ground(c, &lay, &cfg.build, base, u64::from(seed));
    land.hf = hf;
    land.wt = wt;
    // D1: the dunes' soft sand
    if let Some(sd) = &lay.sand {
        land.soft = super::desert::soft_mask(c, &lay, sd, &land.hf, &cfg.build, base);
    }
    land.wriv = land.wt.iter().map(|&w| u8::from(w >= 0.0)).collect();
    land.wlake = vec![0; n * n];
    land.lakes.clear();
    land.river.clear();
    land.fords.clear();
    land.streams.clear();
    land.crossings.clear();
    land.terrace_th.clear();
    land.wall = vec![0.0; n * n];
    land.canals.clear();
    stage(1);
    let mut roads = roads_of(&lay, &land.hf, &land.wt, wl, &profiles, &cfg.build);
    stage(2);
    stage(3);
    let dims = cfg.world.dims(n as u32);
    let fine_f = (1.0 / cfg.world.voxel_m).round() as i32;
    let vh = dims[1] as i32 / fine_f;
    // a bridge's carriageway is its road's
    let mut build = cfg.build.clone();
    (build.bridge_w_main_conc, build.bridge_w_main_steel) = (build.road_w_main, build.road_w_main);
    (build.bridge_w_conc, build.bridge_w_steel, build.bridge_w_wood) = (build.road_w_road, build.road_w_road, build.road_w_road);
    build.bridge_w_track_wood = build.road_w_track;
    // the deck at the banks' height, the road's: a bridge of these maps stands its lip over the water, no higher, so
    // the road goes on over it with no ramp and no step (the director's playtests, 2026-12-11)
    let lip = f64::from(c.lip_m);
    // (the old stone bridge's too: over the banks it left the road a step of 1.1 m past its ends, seed 4)
    (build.bridge_clear_wood, build.bridge_clear_conc, build.bridge_clear_steel, build.bridge_clear_stone) = (lip, lip, lip, lip);
    let palms: Vec<[i32; 2]>;
    let plan = {
        let mut p = Plot::new(&mut land, vh, fine_f, wl.floor() as i32, build, seed ^ 0x57a6_e000);
        p.road = roads.mask.clone();
        p.settle_maps();
        let (bridges, _) = bridges::build(&mut p, &roads);
        // M2 group 3: the canal's walls, concrete from its floor to a lip over the bank; nothing is built on them
        if let Some([cx, z0, z1]) = lay.canal {
            let (g0, wl) = heights(c, base);
            let step = 1.0 / f64::from(p.f);
            for side in [-1.0f64, 1.0] {
                let mut x = f64::from(cx) + side * f64::from(c.canal_half_m) + if side < 0.0 { -0.5 } else { 0.0 } + step / 2.0;
                let x_end = x + 0.5;
                while x < x_end {
                    let mut z = f64::from(z0.max(0.0)) + step / 2.0;
                    while z < f64::from(z1.min(n as f32)) {
                        let (ix, iz) = (x.floor() as i32, z.floor() as i32);
                        // (none in the river at its mouth)
                        if p.in_map(ix, iz) && p.land.wt[p.idx(ix, iz)] < 0.0 {
                            let mut y = f64::from(wl - c.canal_depth_m) + step / 2.0;
                            while y < f64::from(g0) + 0.25 {
                                p.fput(x, y, z, fm::CONC);
                                y += step;
                            }
                            let i = p.idx(ix, iz);
                            p.bld[i] = true;
                        }
                        z += step;
                    }
                    x += step;
                }
            }
        }
        let ni = n as i32;
        let site = |p: &Plot, kind: SiteKind, at: Vec2| {
            let (x, z) = ((at.x as i32).clamp(20, ni - 21), (at.y as i32).clamp(20, ni - 21));
            Site { kind, x, z, cx: f64::from(x), cz: f64::from(z), g: p.ground(x, z) }
        };
        let mut sites = vec![site(&p, SiteKind::Start, lay.start), site(&p, SiteKind::Exit, lay.exit)];
        if let Some(cp) = lay.camp {
            sites.push(site(&p, SiteKind::Camp, cp));
        }
        // the depot's guards: a camp site in its yard (the sector mans the camps it wants, nearest the start first)
        if let Some(d) = lay.depot {
            sites.push(site(&p, SiteKind::Camp, d + Vec2::new(4.0, 4.0)));
        }
        p.sites = sites;
        super::sites::build_all(&mut p, false);
        let mut made = Made::default();
        let mut wood = vec![0u8; n * n];
        fill_lots(&mut p, &lay, c, u64::from(seed), &mut wood, &mut made);
        // the radio post's spot by the depot yard's camp, once its yard is built (the base's and the outposts' are kept
        // as their lots are built, after their cages and antennas)
        super::sites::post_pads(&mut p, &mut made.posts, |_| true);
        if let Some(m) = &lay.mount {
            super::mountain::dress(&mut p, &lay, m, c, u64::from(seed));
        }
        if let Some(sd) = &lay.sand {
            super::desert::dress(&mut p, &lay, sd, c, u64::from(seed), &mut wood);
        }
        if let Some(fl) = &lay.farm {
            super::bocage::dress(&mut p, &lay, fl, c, u64::from(seed), &mut wood);
        }
        if let Some(tn) = &lay.town {
            super::urban::dress(&mut p, tn, c);
        }
        // F1 (design/fazioni.md 3.2-3.5): the place of a faction with no lot of its own, the old generator's by the
        // main road: the merchants' market, the cult's shrine, the rats' camp (their enclave's stand-in), the Free
        // Peoples' hamlet with their tower where the grammar lays no village; the deserters on the stage's checkpoint
        if let Some(f) = c.settle.as_deref()
            && made.settle.is_none()
        {
            made.settle = match (f, lay.checkpoint) {
                ("disertori", Some((at, dir, _))) => {
                    let side = dir.perp() * 6.0;
                    let t = |v: Vec2| [(v.x * 10.0) as i32, (v.y * 10.0) as i32];
                    Some(super::settlements::SettlePlace { at: t(at + side), barrier: Some(t(at)), perch: None })
                }
                // the cult and the rats off the Horde's camps (the coordinator's note, 2026-12-20)
                ("culto" | "ratti", _) => {
                    // (the depots too: their guards stand by them, design/ia-generale.md §4)
                    let camps: Vec<[f64; 2]> = p.sites.iter().filter(|s| s.kind == SiteKind::Camp).map(|s| [s.cx, s.cz]).chain(p.depots.iter().map(|d| [f64::from(d[0]), f64::from(d[1])])).collect();
                    super::settlements::build_away(&mut p, &roads.main, f, &camps, f64::from(c.settle_clear_m))
                }
                _ => super::settlements::build(&mut p, &roads.main, Some(f), false),
            };
            if f == "coloni"
                && let Some(sp) = made.settle
            {
                let (ax, az) = (sp.at[0] / 10, sp.at[1] / 10);
                let spots: Vec<(i32, i32)> = (0..16).map(|k| k as f32 / 16.0 * std::f32::consts::TAU).flat_map(|a| [9.0f32, 13.0].map(|r| (ax + (a.cos() * r) as i32 - 2, az + (a.sin() * r) as i32 - 2))).collect();
                blue_tower(&mut p, c, &spots, i32::MIN, &mut made);
                let g = p.ground(ax, az);
                folk_sign(&mut p, c, (ax, az - 3), g);
            }
        }
        // a sandbag nest at each head of every bridge, beside its road: the deck is the way's longest bare stretch
        // (seed 3: 45 m from the ramp over the deck)
        for (k, br) in bridges.iter().enumerate() {
            let u = (Vec2::from(br.b) - Vec2::from(br.a)).normalize_or(Vec2::Y);
            let ax = u.x.abs() < u.y.abs();
            for (e, (end, out)) in [(Vec2::from(br.a), -u), (Vec2::from(br.b), u)].into_iter().enumerate() {
                let first = if (k + e) % 2 == 0 { 1.0 } else { -1.0 };
                'spots: for (side, ahead) in [(first, 4.0f32), (-first, 4.0), (first, 8.0), (-first, 8.0)] {
                    let at = end + out * ahead + u.perp() * side * (br.half_w + 3.5);
                    let (x, z) = (at.x as i32, at.y as i32);
                    if free(&p, x - 1, z - 1, 4, 4, 0) {
                        let g = p.ground(x, z);
                        sandbags(&mut p, x - 1, z - 1, 4, ax, g);
                        p.cover.push([x, z]);
                        break 'spots;
                    }
                }
            }
        }
        // willows on the banks: a clump every 18-26 m, the sides in turn, past the water's edge (R6: the way on foot
        // along and over the river once ran 81 m bare, seed 4)
        let mut s = 0.0f32;
        let mut next = 9.0f32;
        let mut side = 1.0f32;
        for j in 1..lay.river.len().saturating_sub(1) {
            s += lay.river[j].distance(lay.river[j - 1]);
            if s < next {
                continue;
            }
            let dir = (lay.river[j + 1] - lay.river[j - 1]).normalize_or_zero();
            let at = lay.river[j] + dir.perp() * side * (lay.half[j] + 4.0);
            let (cx, cz) = (at.x as i32, at.y as i32);
            for dz in -3..=3i32 {
                for dx in -3..=3i32 {
                    let (x, z) = (cx + dx, cz + dz);
                    if dx * dx + dz * dz <= 9 && p.in_map(x, z) && wood[x as usize + n * z as usize] == 0 {
                        wood[x as usize + n * z as usize] = if dx * dx + dz * dz <= 2 { 2 } else { 3 };
                    }
                }
            }
            side = -side;
            next = s + 18.0 + 8.0 * hash2(j as i32, seed as i32, 91) as f32;
        }
        // M2 group 4: the rises dressed: a sandbag nest on the hill's top over its steep side and on the ridge's crest
        // toward its sheer end, bushes in patches on their ground (no tree: the hulls climb through them), a wreck and
        // a rock on the quarry's floor
        for (k, rz) in lay.rises.iter().enumerate() {
            match rz.kind {
                RiseKind::Hill | RiseKind::Ridge => {
                    let nest = if rz.kind == RiseKind::Hill { rz.at + rz.dir * 4.0 } else { rise_top(c, rz, -10.0, u64::from(seed)) };
                    let (nx, nz) = (nest.x as i32, nest.y as i32);
                    let g = p.ground(nx, nz);
                    let ax = rz.dir.x.abs() < rz.dir.y.abs();
                    sandbags(&mut p, nx - 2, nz, 4, ax, g);
                    let reach = if rz.kind == RiseKind::Hill { c.hill_r_m[0] } else { rz.len / 2.0 + c.ridge_half_m };
                    let (cx, cz) = (rz.at.x as i32, rz.at.y as i32);
                    for z in (cz - reach as i32)..=(cz + reach as i32) {
                        for x in (cx - reach as i32)..=(cx + reach as i32) {
                            if !p.in_map(x, z) || wood[x as usize + n * z as usize] != 0 {
                                continue;
                            }
                            let q = Vec2::new(x as f32 + 0.5, z as f32 + 0.5);
                            let Some(h) = rise_height(c, rz, q, u64::from(seed)) else { continue };
                            let patch = fbm(f64::from(x) / 7.0, f64::from(z) / 7.0, (seed as i32) ^ (0x4170 + k as i32), 2);
                            let gentle = rz.kind == RiseKind::Ridge || (q - rz.at).dot(rz.dir) < 0.0;
                            if h > 0.5 && gentle && patch > 0.58 && q.distance(rz.at) > 5.0 && q.distance(nest) > 4.0 {
                                // 4: bushes alone (3 would bring the hedgerows' few trees, whose trunks stop the hull on a
                                // narrow crest, seed 14)
                                wood[x as usize + n * z as usize] = 4;
                            }
                        }
                    }
                }
                RiseKind::Quarry => {
                    let (cx, cz) = (rz.at.x as i32, rz.at.y as i32);
                    let g = p.ground(cx, cz);
                    let off = rz.dir.perp() * 4.5;
                    let (wx, wz) = ((rz.at.x + off.x) as i32, (rz.at.y + off.y) as i32);
                    kit::fine_car(&mut p, wx, wz, g, rz.dir.x.abs() > rz.dir.y.abs(), fm::METAL);
                    p.wrecks.push([wx as f32, wz as f32]);
                    let (rx, rzz) = ((rz.at.x + rz.dir.x * 4.5) as i32, (rz.at.y + rz.dir.y * 4.5) as i32);
                    kit::rock_outcrop(&mut p, rx, rzz, 1.6, 1.2);
                    p.cover.push([cx, cz]);
                }
            }
        }
        // the raiders' tents last, on what everything else built left free round their camps
        super::sites::camp_tents(&mut p, Some(&made.posts));
        // the Horde's structures' ground as they were set on it, whatever the stage's dressing did to it after
        for [x0, z0, w, d, g] in p.flats.clone().into_iter().filter(|f| f[4] != KEEP_OFF) {
            for z in z0..z0 + d {
                for x in x0..x0 + w {
                    if p.in_map(x, z) && p.road[p.idx(x, z)] == 0 {
                        let i = p.idx(x, z);
                        p.land.hf[i] = g as f32;
                    }
                }
            }
        }
        // the trees: off the roads by `road_clear_m`, the buildings, the water and the sites' pads
        let mut keep = vec![0u8; n * n];
        // («Bocage»: the lane's banks stand off its carriageway and bear their hedgerows right to its edge)
        let clear = if lay.farm.is_some() { 0 } else { c.road_clear_m };
        for z in 0..ni {
            for x in 0..ni {
                let i = p.idx(x, z);
                if p.bld[i] || p.land.wt[i] >= 0.0 || p.keep[i] || p.stand[i] {
                    keep[i] = 1;
                }
                if p.road[i] != 0 {
                    for dz in -clear..=clear {
                        for dx in -clear..=clear {
                            if p.in_map(x + dx, z + dz) {
                                let j = p.idx(x + dx, z + dz);
                                keep[j] = 1;
                            }
                        }
                    }
                }
            }
        }
        for st in &p.sites {
            let r = st.pad_r() + 2;
            for z in (st.z - r).max(0)..(st.z + r).min(ni) {
                for x in (st.x - r).max(0)..(st.x + r).min(ni) {
                    keep[x as usize + n * z as usize] = 1;
                }
            }
        }
        let woods: Vec<u8> = wood.iter().map(|&w| u8::from(w == 1)).collect();
        let hedges: Vec<u8> = wood.iter().map(|&w| u8::from(w == 2)).collect();
        let mut trees = tree_cells(&woods, &keep, n, c.wood_density, seed as i32 ^ 0x5a5a);
        trees.extend(tree_cells(&hedges, &keep, n, c.hedge_density, seed as i32 ^ 0x5a5b));
        // the bushes: the hedgerows, the clumps' rims and the reeds (mask 3, with a few trees), and the undergrowth
        // along a wood's edge (its cells within two metres of open ground)
        let shrubs: Vec<u8> = wood.iter().map(|&w| u8::from(w == 3)).collect();
        trees.extend(tree_cells(&shrubs, &keep, n, c.bush_tree_density, seed as i32 ^ 0x5a5c));
        // «Oasi»: the palm grove (mask 5), its palms drawn as such
        let grove: Vec<u8> = wood.iter().map(|&w| u8::from(w == 5)).collect();
        palms = tree_cells(&grove, &keep, n, c.desert.as_ref().map_or(0.0, |d| d.palm_density), seed as i32 ^ 0x5a5e);
        trees.extend(palms.iter().copied());
        let at = |x: i32, z: i32| if x >= 0 && z >= 0 && x < ni && z < ni { wood[x as usize + n * z as usize] } else { 0 };
        let mut low = shrubs;
        for (l, &w) in low.iter_mut().zip(wood.iter()) {
            if w == 4 {
                *l = 1;
            }
        }
        for z in 0..ni {
            for x in 0..ni {
                if at(x, z) == 1 && (-2..=2).any(|dz| (-2..=2).any(|dx| at(x + dx, z + dz) == 0)) {
                    low[x as usize + n * z as usize] = 1;
                }
            }
        }
        let tree_at: std::collections::HashSet<[i32; 2]> = trees.iter().copied().collect();
        let bushes: Vec<[i32; 2]> = tree_cells(&low, &keep, n, c.bush_density, seed as i32 ^ 0x5a5d).into_iter().filter(|b| !tree_at.contains(b)).collect();
        Plan {
            sites: p.sites.clone(),
            buildings: p.buildings.clone(),
            made,
            structs: std::mem::take(&mut p.structs),
            marks: std::mem::take(&mut p.marks),
            road: p.road.clone(),
            trees,
            bushes,
            props: std::mem::take(&mut p.props),
            wires: std::mem::take(&mut p.wires),
            first_wall: None,
            wrecks: std::mem::take(&mut p.wrecks),
            depots: std::mem::take(&mut p.depots),
            bridges,
            unbridged: Vec::new(),
            lots: None,
            founds: std::mem::take(&mut p.founds),
            hollows: [0, 0, 0],
            ruin_events: [0; 4],
            village_lots: Vec::new(),
            lone_ruins: Vec::new(),
            cover: std::mem::take(&mut p.cover),
        }
    };
    if plan.road.len() == roads.mask.len() {
        roads.mask.clone_from(&plan.road);
    }
    let fine_ids = fine::FineIds::resolve(&materials)?;
    let shades = layout::shades(&mut materials, &plan, &fine_ids)?;
    stage(4);
    let look = c.looks.get(lay.look).ok_or_else(|| format!("nessun aspetto {}", lay.look))?;
    let green = cfg.map.biome.iter().find(|b| b.id == look.biome).cloned();
    let bground = match &green {
        Some(b) => {
            let bg = super::biome::tint(&mut materials, ids, b)?;
            materials.set_color(bg.grass, look.grass_col);
            materials.set_color(bg.grass_thin, look.grass_thin_col);
            materials.set_color(ids.dirt, look.soil_col);
            if let Some(m) = look.mud_col {
                materials.set_color(bg.mud, m);
            }
            if let Some(m) = look.rock_col {
                materials.set_color(ids.rock, m);
            }
            if let Some(m) = look.strata_col {
                materials.set_color(ids.red, m);
            }
            Some(bg)
        }
        None => None,
    };
    materials.set_color(ids.water, look.water_col);
    land.spec.biome = green;
    let mut cols = cfg.columns.clone();
    cols.rock_above_m = f32::INFINITY;
    // sand only on the beaches, not in patches over the fields
    cols.sandy_below = -1.0;
    let mut world: VoxelWorld = columns::build(&land, &cols, ids, dims, cfg.world.voxel_m, cfg.world.brick_capacity, bground).map_err(|e| e.to_string())?;
    world.set_kinds(materials.kinds(ids.water));
    stage(5);
    let look = layout::RoadLook::resolve(&materials, &roads.lines, c.wear)?;
    let zones = layout::stamp(&mut world, &plan, ids, &look, &fine_ids, &shades, fine_f).map_err(|e| e.to_string())?;
    // the quarries read as quarries from above: their benches bare rock, their haul ramp a dirt track
    let soft = [Some(ids.dirt), Some(ids.sand), bground.as_ref().map(|b| b.grass), bground.as_ref().map(|b| b.grass_thin)];
    for rz in lay.rises.iter().filter(|r| r.kind == RiseKind::Quarry) {
        paint_quarry(&mut world, c, rz, cfg.world.voxel_m, &soft, ids.rock, look.track).map_err(|e| e.to_string())?;
    }
    // the desert's wadi floors in beaten earth, so the covered way reads from above
    if let Some(sd) = &lay.sand {
        let bed = super::desert::bed_mask(n, sd);
        // (the desert's ground is its biome's grass in two shades of sand, not the sand itself)
        let lands = [Some(ids.sand), Some(ids.dune), bground.as_ref().map(|b| b.grass), bground.as_ref().map(|b| b.grass_thin)];
        // (a shade of its own: the desert's look turns the soil itself to the sand's colour)
        let floor = match c.desert.as_ref() {
            Some(dc) => materials.shade(ids.dirt, dc.bed_col)?,
            None => ids.dirt,
        };
        paint_mask(&mut world, &land.hf, &bed, n, cfg.world.voxel_m, &lands, floor).map_err(|e| e.to_string())?;
    }
    // «Bocage»: the ploughed fields' soil and furrows, the wheat, the dry stone walls' grey stone
    let mut wheat_cells = Vec::new();
    if let (Some(fl), Some(bc), Some(bg)) = (&lay.farm, c.campagna.as_ref(), bground.as_ref()) {
        let [plough, furrow, wheat, wall] = super::bocage::paint_masks(c, fl, n);
        wheat_cells.clone_from(&wheat);
        let lands = [Some(ids.dirt), Some(bg.grass), Some(bg.grass_thin)];
        let soil = materials.shade(ids.dirt, bc.plough_col)?;
        let furrows = materials.shade(ids.dirt, bc.furrow_col)?;
        let grain = materials.shade(bg.grass, bc.wheat_col)?;
        let stone = materials.shade(ids.rock, bc.wall_col)?;
        for (mask, to) in [(&plough, soil), (&furrow, furrows), (&wheat, grain), (&wall, stone)] {
            paint_mask(&mut world, &land.hf, mask, n, cfg.world.voxel_m, &lands, to).map_err(|e| e.to_string())?;
        }
    }
    // the mountain's snow over its line: the ground's tops, grass, soil and the rock's steps alike
    let lk = &c.looks[lay.look];
    if let (Some(above), Some(bg)) = (lk.snow_above_m, bground.as_ref()) {
        let snow = materials.shade(bg.grass, lk.snow_col.unwrap_or(0xe9edf1))?;
        let (g0, _) = heights(c, base);
        let lands = [Some(ids.dirt), Some(ids.rock), Some(ids.sand), Some(bg.grass), Some(bg.grass_thin)];
        paint_snow(&mut world, &land.hf, n, g0 + above, cfg.world.voxel_m, &lands, snow, u64::from(seed)).map_err(|e| e.to_string())?;
    }
    // the kinds again: the beds, the fields and the snow were shaded after the world first took them, and were empty to
    // it (the ramps never drew them as slopes; tests/ramp_seams.rs)
    world.set_kinds(materials.kinds(ids.water));
    stage(6);
    world.settle();
    world.rebuild();
    world.fit_capacity(cfg.world.brick_margin, cfg.world.brick_margin_min);
    world.set_tracking(true);
    let props_model = DamageProps::new(&materials);
    let map = VoxelMap { world, voxel_m: cfg.world.voxel_m, materials, ids, props: props_model, zones, missing: Vec::new(), seed, gen_ms: t0.elapsed().as_secs_f64() * 1000.0 };
    // M7: the dam's ledge, gate and camp, for the flood's warning (S4)
    let dam = lay.mount.as_ref().and_then(|m| m.dam.as_ref()).map(|dm| {
        let li = dm.ledge.x as usize + n * dm.ledge.y as usize;
        let foot = land.hf.get(li).copied().unwrap_or(0.0);
        let gm = dm.gate_mid();
        super::mountain::DamMark {
            ledge: dm.ledge.to_array(),
            gate: [gm.x, foot + dm.gate_h / 2.0, gm.y],
            camp: lay.camp.unwrap_or(dm.ledge).to_array(),
            niche: [dm.x + dm.side * 0.5, foot + 0.5, gm.y],
            slot: {
                let (xa, xb) = (dm.x, dm.x + dm.side * dm.w);
                let crest = foot + (dm.crest - dm.floor);
                [xa.min(xb), foot, dm.gate_z[0], xa.max(xb), crest.ceil() + 1.0, dm.gate_z[1]]
            },
            breach: c.mountain.as_ref().map_or(0.08, |mc| mc.gate_breach),
        }
    });
    // S6: the rockslides marked on the slopes
    let slides = match (lay.mount.as_ref(), c.mountain.as_ref()) {
        (Some(m), Some(mc)) => super::mountain::slide_marks(&lay, m, &land.hf, n, mc),
        _ => Vec::new(),
    };
    let out = MapLand {
        land,
        drain: super::drain::DrainStats::default(),
        places: Default::default(),
        basins: super::basins::BasinStats::default(),
        sites: plan.sites.clone(),
        buildings: plan.buildings.clone(),
        made: plan.made,
        roads,
        trees: plan.trees,
        bushes: plan.bushes,
        props: plan.props,
        wires: plan.wires,
        first_wall: None,
        wrecks: plan.wrecks,
        depots: plan.depots,
        dam,
        slides,
        palms,
        minefields: lay.sand.as_ref().and_then(|sd| sd.oasis.as_ref()).map(|o| vec![o.field.clone()]).unwrap_or_default(),
        ambushes: lay.farm.as_ref().map(|fl| fl.ambushes.clone()).or_else(|| lay.town.as_ref().map(|tn| tn.posts.clone())).unwrap_or_default(),
        bridges: plan.bridges,
        lots: None,
        founds: plan.founds,
        found_hollows: plan.hollows,
        ruin_events: plan.ruin_events,
        village_lots: Vec::new(),
        lone_ruins: Vec::new(),
        cover: plan.cover,
        wheat: wheat_cells,
    };
    Ok((map, out))
}

/// The world's resource for a run on a stage of modules (`--moduli`).
#[derive(bevy::prelude::Resource, Clone, Debug)]
pub struct ModuleMap(pub std::sync::Arc<ModCfg>);

#[cfg(test)]
mod tests {
    /// The snow's edge across a slope that rises along the grid's diagonal: from one row of columns to the next it moves
    /// a column or so, as the ground does, not a whole metre (four columns) at a time (the director, 2026-12-22: no
    /// teeth between snow and earth; natural edges curved).
    #[test]
    fn the_snows_edge_follows_the_slope_column_by_column() {
        // Arrange: a slope rising a metre a metre along x and along z, the line half way, the wander's noise held off by
        // a field read straight from the ground
        let (n, per) = (16usize, 4i32);
        let f: Vec<f32> = (0..n * n).map(|i| (i % n) as f32 + (i / n) as f32 - 15.0).collect();
        // Act: on each row of columns, the first column under the snow
        let edge: Vec<i32> = (0..n as i32 * per).map(|vz| (0..n as i32 * per).find(|&vx| super::snowy(&f, n, per, vx, vz)).unwrap_or(-1)).collect();
        // Assert: rows a voxel apart move their edge a column or two, never a metre's four
        let rows = &edge[per as usize..(n as usize - 1) * per as usize];
        let jump = rows.windows(2).map(|w| (w[0] - w[1]).abs()).max().unwrap_or(0);
        assert!(rows.iter().all(|&e| e >= 0), "a row without snow: {edge:?}");
        assert!(jump <= 2, "the edge jumps {jump} columns between rows: {edge:?}");
    }

    use super::*;

    #[test]
    fn every_campaign_biome_has_a_stage_look_and_a_city_the_city_look() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let c = load_cfg(&root.join("config/modules.toml")).expect("modules.toml loads");
        let lands = std::fs::read_to_string(root.join("data/base/lands.toml")).expect("lands.toml");
        let biomes: Vec<&str> = lands.lines().filter_map(|l| l.strip_prefix("[biome.")?.strip_suffix(']')).collect();
        assert!(biomes.len() >= 4, "{biomes:?}");
        for b in biomes {
            let look = campaign_look(&c, b, "rural").unwrap_or_else(|| panic!("the biome {b} has no look"));
            assert!(c.looks.iter().any(|l| l.id == look), "{b} -> {look}");
            assert_eq!(campaign_look(&c, b, "city"), Some(c.campaign.as_ref().expect("[campaign]").city.as_str()));
        }
    }

    fn cfg() -> ModCfg {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/config/modules.toml");
        toml::from_str(&std::fs::read_to_string(path).expect("config/modules.toml")).expect("modules.toml parses")
    }

    fn game() -> GameConfig {
        GameConfig::load(std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/config/game.toml"))).expect("game.toml")
    }

    /// Hard gates of the report on seeds 1-12: the river deeper than a hull wades away from its ford, the main road
    /// entering and leaving the river once (one bridge, on its axis).
    #[test]
    fn the_hard_gates_hold() {
        let c = cfg();
        let gc = game();
        let base = gc.gis.base_m as f32;
        let (_, wl) = heights(&c, base);
        for seed in 1..=12u64 {
            let lay = plan(&c, seed);
            let (hf, wt, _) = ground(&c, &lay, &gc.build, base, seed);
            let n = lay.side;
            if lay.river.is_empty() {
                continue;
            }
            for p in &lay.river {
                if lay.ford_at.is_some_and(|f| f.distance(*p) < 12.0) || p.x < 2.0 || p.y < 2.0 || p.x > n as f32 - 2.0 || p.y > n as f32 - 2.0 {
                    continue;
                }
                let i = p.x as usize + n * p.y as usize;
                let depth = wt[i] - hf[i];
                assert!(depth > gc.tank.deep_water_m as f32, "seme {seed}: acqua di {depth} m a {p:?}");
            }
            let main = &lay.ways[0];
            let cell = |p: Vec2| (p.x as usize).min(n - 1) + n * (p.y as usize).min(n - 1);
            let crossings = main.pts.windows(2).filter(|w| {
                let (a, b) = (cell(w[0]), cell(w[1]));
                (wt[a] >= 0.0 && hf[a] < wl) != (wt[b] >= 0.0 && hf[b] < wl)
            });
            assert_eq!(crossings.count(), 2, "seme {seed}: la strada principale entra ed esce dal fiume una volta");
        }
    }

    /// Step M1 on the stages as built, before any retry (seeds 1-12): nothing on a carriageway (the bales of a field
    /// once rolled onto the main road) and no stretch of the way on foot longer than `open_max_m` without cover (the
    /// roadside cover once left 60-90 m of the main road bare).
    #[test]
    fn stages_as_built_keep_the_roads_clear_and_cover_on_the_way() {
        // Arrange
        let (c, gc) = (cfg(), game());
        for seed in 1..=12u32 {
            // (the mountain's grammar has its own test and the gates' report: its stages are retried like any)
            if { let l = plan(&c, u64::from(seed)); l.mount.is_some() || l.sand.is_some() || l.farm.is_some() || l.town.is_some() } {
                continue;
            }
            // Act
            let (map, land) = build(&gc, &c, seed, &mut |_| {}).expect("the stage builds");
            let (cuts, goals) = gate_marks(&c, seed, &land);
            let g = super::super::quality::gates(&map, &land, &gc.pathing, &gc.quality, &gate_hull(&gc), &cuts, &goals);
            // Assert
            assert_eq!(g.on_road, 0, "seme {seed}: cose sulla carreggiata");
            assert!(g.open_run_m <= c.open_max_m, "seme {seed}: {:.0} m allo scoperto a {:?}", g.open_run_m, g.open_run_at);
        }
    }

    /// Prints where a stage's pond, stream and first field are, for the close-up photos (`punto:x,z,r`).
    #[test]
    #[ignore]
    fn where_the_waters_are() {
        let c = cfg();
        for seed in [4u32, 13] {
            let lay = plan(&c, u64::from(seed));
            let pond = lay.pond.map(|i| lay.mid(i % lay.g, i / lay.g));
            let field = lay.lot.iter().position(|l| *l == Lot::Field).map(|i| lay.mid(i % lay.g, i / lay.g));
            let stream = lay.branch.get(lay.branch.len() / 2).copied();
            println!("seme {seed}: stagno {pond:?} campo {field:?} ruscello {stream:?} profondo {}", lay.branch_deep);
        }
    }

    /// Step M2, group 4: among seeds 1-20 a tall hill, a ridge and a quarry each stand as tall (deep) as their range
    /// says over their terraces, and a man and the hull reach the hill's top, the ridge's crest and the quarry's floor.
    /// The ridge's ramp is the hulls' only way up (without it a man still climbs its steps, the hull does not), the
    /// quarry's ramp the hulls' only way down to its floor (a man drops in), and the hill's steep side holds a step
    /// no hull and no man climbs.
    #[test]
    fn the_rises_stand_as_tall_as_they_should_and_their_ramps_are_the_way_up() {
        // Arrange: under the green look (the mountain's own values, its ramps among them, are its own test's)
        let (mut c, gc) = (cfg(), game());
        c.force_look = Some("verde".into());
        c.campagna.as_mut().expect("the countryside's values").force_layout = Some(super::super::bocage::FIELDS);
        let base = gc.gis.base_m as f32;
        let (g0, _) = heights(&c, base);
        let mut no_ramps = c.clone();
        no_ramps.ridge_ramp_m = 0.0;
        no_ramps.quarry_ramp_w_m = 0.0;
        let mut seen = [0; 3];
        for seed in 1..=20u32 {
            let lay = plan(&c, u64::from(seed));
            if lay.rises.is_empty() {
                continue;
            }
            // Act
            let (hf, _, _) = ground(&c, &lay, &gc.build, base, u64::from(seed));
            let (map, land) = build(&gc, &c, seed, &mut |_| {}).expect("the stage builds");
            let tops: Vec<[f32; 2]> = lay.rises.iter().map(|r| rise_top(&c, r, 0.0, u64::from(seed)).to_array()).collect();
            let got = super::super::quality::tops(&map, &land, &gc.pathing, &gate_hull(&gc), &tops, TOP_REACH_M);
            let (map2, land2) = build(&gc, &no_ramps, seed, &mut |_| {}).expect("the stage builds without ramps");
            let bare = super::super::quality::tops(&map2, &land2, &gc.pathing, &gate_hull(&gc), &tops, TOP_REACH_M);
            // Assert
            for (k, rz) in lay.rises.iter().enumerate() {
                let i = lay.tile((rz.at.x as usize / lay.t).min(lay.g - 1), (rz.at.y as usize / lay.t).min(lay.g - 1));
                let terrace = g0 + lay.level[i] as f32 * c.level_m;
                let top = rise_top(&c, rz, 0.0, u64::from(seed));
                let at = hf[top.x as usize + lay.side * top.y as usize];
                let (range, rise) = match rz.kind {
                    RiseKind::Hill => (c.hill_h_m, at - terrace),
                    RiseKind::Ridge => (c.ridge_h_m, at - terrace),
                    RiseKind::Quarry => (c.quarry_depth_m, terrace - at),
                };
                assert!(rise >= range[0] - 0.3 && rise <= range[1] + 0.3, "seme {seed}: {:?} alto {rise:.2} m, fuori da {range:?}", rz.kind);
                assert_eq!(got[k], [true, true], "seme {seed}: {:?} a {:?} non raggiunto [a piedi, carro]", rz.kind, rz.at);
                match rz.kind {
                    RiseKind::Hill => {
                        seen[0] += 1;
                        // straight down its steep side: a step up no hull and no man climbs
                        let nav = crate::systems::pathing::NavGrid::from_map(&map, &gc.pathing);
                        let top = |t: f32| nav.top_at((rz.at + rz.dir * t).floor().as_ivec2());
                        let steepest = (0..(c.hill_r_m[1] as i32 + 4)).map(|t| top(t as f32) - top(t as f32 + 1.0)).fold(0.0f32, f32::max);
                        assert!(steepest > gc.tank.step_max_m && steepest > gc.pathing.max_step_m, "seme {seed}: il fianco ripido sale al massimo {steepest:.2} m a cella");
                    }
                    RiseKind::Ridge => {
                        seen[1] += 1;
                        assert_eq!(bare[k], [true, false], "seme {seed}: crinale senza rampa [a piedi dalle scale, carro mai]");
                    }
                    RiseKind::Quarry => {
                        seen[2] += 1;
                        assert_eq!(bare[k], [true, false], "seme {seed}: cava senza rampa [a piedi ci si cala, carro mai]");
                    }
                }
            }
        }
        assert!(seen.iter().all(|&k| k > 0), "colline, crinali, cave: {seen:?}");
    }

    #[test]
    #[ignore]
    fn quarry_section_probe() {
        let (c, gc) = (cfg(), game());
        let mut nr = c.clone();
        nr.quarry_ramp_w_m = 0.0;
        let base = gc.gis.base_m as f32;
        let sd: u32 = std::env::var("PROBE_SEED").ok().and_then(|v| v.parse().ok()).unwrap_or(1);
        let lay = plan(&nr, u64::from(sd));
        let rz = *lay.rises.iter().find(|r| r.kind == RiseKind::Quarry).expect("a quarry");
        let (hf, _, _) = ground(&nr, &lay, &gc.build, base, u64::from(sd));
        println!("dir {:?} at {:?} h {}", rz.dir, rz.at, rz.h);
        let (map, _land) = build(&gc, &nr, sd, &mut |_| {}).expect("builds");
        let nav = crate::systems::pathing::NavGrid::from_map(&map, &gc.pathing);
        println!("nav cell {} n {:?}", nav.cell_m, nav.n);
        for dz in (-18..=18).step_by(2) {
            let row: Vec<String> = (-18..=18).step_by(2).map(|dx| format!("{:5.1}", nav.top_at(bevy::math::IVec2::new(rz.at.x as i32 + dx, rz.at.y as i32 + dz)))).collect();
            println!("{}", row.join(""));
        }
        for dz in (-18..=18).step_by(2) {
            let row: Vec<String> = (-18..=18).step_by(2).map(|dx| format!("{:5.1}", hf[(rz.at.x as i32 + dx) as usize + lay.side * (rz.at.y as i32 + dz) as usize])).collect();
            println!("{}", row.join(""));
        }
    }

    /// Prints each stage's rises and what its gates fail (seeds 1-20), for tuning.
    #[test]
    #[ignore]
    fn the_rises_probe() {
        let (c, gc) = (cfg(), game());
        for seed in 1..=20u32 {
            let lay = plan(&c, u64::from(seed));
            let (map, land) = build(&gc, &c, seed, &mut |_| {}).expect("the stage builds");
            let kinds: Vec<String> = lay.rises.iter().map(|r| format!("{:?} {:.1} m a {:.0},{:.0}", r.kind, r.h, r.at.x, r.at.y)).collect();
            println!("seme {seed}: {kinds:?} -> {:?}", gate_failures(&gc, &c, seed, &map, &land));
        }
    }

    /// The director's playtest, 2026-12-12: a pond walled by trees kept the tank from the water, and the maps held
    /// only trees no hull crosses. Every stage (seeds 1-16) has bushes along its hedgerows, and every pond's rim is
    /// reeds with gaps: at least three of its twelve bearings hold no tree.
    #[test]
    fn ponds_open_to_the_hull_and_hedges_are_bushes() {
        // Arrange
        let (c, gc) = (cfg(), game());
        let mut ponds = 0;
        for seed in 1..=16u32 {
            // Act
            let lay = plan(&c, u64::from(seed));
            // (the countryside's: a desert's or a mountain's stage is its own grammar)
            if lay.sand.is_some() || lay.mount.is_some() || lay.farm.is_some() || lay.town.is_some() {
                continue;
            }
            let (_map, land) = build(&gc, &c, seed, &mut |_| {}).expect("the stage builds");
            // Assert
            assert!(land.bushes.len() > 300, "seme {seed}: solo {} cespugli", land.bushes.len());
            let Some(i) = lay.pond else { continue };
            ponds += 1;
            let m = lay.mid(i % lay.g, i / lay.g);
            let mut walled = [false; 12];
            for t in &land.trees {
                let d = Vec2::new(t[0] as f32 + 0.5, t[1] as f32 + 0.5) - m;
                if d.length() > c.pond_r_m * 0.8 && d.length() < c.pond_r_m * 1.6 {
                    let a = (d.y.atan2(d.x) / std::f32::consts::TAU + 1.0).fract();
                    walled[(a * 12.0) as usize % 12] = true;
                }
            }
            let open = walled.iter().filter(|w| !**w).count();
            assert!(open >= 3, "seme {seed}: lo stagno ha solo {open} direzioni libere da alberi");
        }
        assert!(ponds > 0, "nessuno stagno nei semi 1-16");
    }

    /// M2 group 6 (the director's D2): some stages are elongated, a valley 7-8 tiles wide and 12-13 long down the middle
    /// of a square of its length, walled by bluffs that no hull and no man climbs; everything the stage holds stands in
    /// the valley.
    #[test]
    fn elongated_stages_run_down_a_valley_walled_by_bluffs_that_nobody_climbs() {
        // Arrange (the countryside's look on its older plan: «Bocage» and «Cascina a corte» are square)
        let (mut c, gc) = (cfg(), game());
        c.campagna.as_mut().expect("the countryside's values").force_layout = Some(super::super::bocage::FIELDS);
        let mut long = 0;
        for seed in 1..=20u32 {
            let lay = plan(&c, u64::from(seed));
            // (the countryside's valley: «Uadi» and «Salita al passo» are elongated in their own grammar)
            if (lay.c0 == 0 && lay.c1 == lay.g) || lay.sand.is_some() || lay.mount.is_some() || lay.farm.is_some() || lay.town.is_some() {
                continue;
            }
            long += 1;
            assert!((c.long_tiles[0]..=c.long_tiles[1]).contains(&lay.g), "seme {seed}: lunga {} lotti", lay.g);
            assert!((c.long_wide[0]..=c.long_wide[1]).contains(&(lay.c1 - lay.c0)), "seme {seed}: larga {} lotti", lay.c1 - lay.c0);
            let inside = |v: Vec2| (lay.c0..lay.c1).contains(&(v.x as usize / lay.t));
            let mut things = vec![("partenza", lay.start), ("uscita", lay.exit)];
            things.extend(lay.camp.map(|v| ("campo", v)));
            things.extend(lay.depot.map(|v| ("deposito", v)));
            things.extend(lay.wreck.map(|v| ("relitto", v)));
            things.extend(lay.checkpoint.map(|q| ("posto di blocco", q.0)));
            things.extend(lay.borgo.map(|v| ("borgo", v)));
            things.extend(lay.rises.iter().map(|r| ("altura", r.at)));
            for (what, v) in things {
                assert!(inside(v), "seme {seed}: {what} a {v} fuori dalla valle");
            }
            // Act
            let (map, land) = build(&gc, &c, seed, &mut |_| {}).expect("the stage builds");
            let rows: Vec<usize> = (1..lay.g - 1).filter(|&row| (0..lay.c0).chain(lay.c1..lay.g).all(|col| lay.lot[lay.tile(col, row)] == Lot::Bluff)).collect();
            let row = rows[rows.len() / 2];
            let tops = [lay.mid(lay.c0 - 1, row), lay.mid(lay.c1, row)];
            let got = super::super::quality::tops(&map, &land, &gc.pathing, &gate_hull(&gc), &tops.map(|v| v.to_array()), 4.0);
            // Assert
            for (k, top) in tops.iter().enumerate() {
                assert_eq!(got[k], [false, false], "seme {seed}: la scarpata a {top} si raggiunge [a piedi, carro]");
                let beside = lay.mid(if k == 0 { lay.c0 } else { lay.c1 - 1 }, row);
                let (h, low) = (map.ground_at(top.x, top.y).expect("on the map").ground_m, map.ground_at(beside.x, beside.y).expect("on the map").ground_m);
                assert!(h - low >= (c.bluff_levels - 2) as f32 * c.level_m, "seme {seed}: la scarpata a {top} alta solo {:.1} m sulla valle", h - low);
            }
        }
        assert!(long >= 4, "solo {long} tappe allungate su 20");
    }

    /// M2 group 7: the looks (green, desert, flooded) each fall among seeds 1-30 and `--biome` forces one; a flooded
    /// stage's marshes hold pools a hand to a few hands deep (a hull wades them); a desert stage takes the desert's
    /// biome.
    #[test]
    fn the_looks_fall_by_seed_marshes_stay_shallow_and_the_desert_is_a_desert() {
        // Arrange
        let (c, gc) = (cfg(), game());
        let base = gc.gis.base_m as f32;
        let ids: Vec<&str> = c.looks.iter().map(|l| l.id.as_str()).collect();
        let mut seen = vec![0; c.looks.len()];
        let mut marshes = 0;
        // Act
        for seed in 1..=30u64 {
            let lay = plan(&c, seed);
            seen[lay.look] += 1;
            if !lay.lot.contains(&Lot::Marsh) {
                continue;
            }
            let (hf, wt, _) = ground(&c, &lay, &gc.build, base, seed);
            let (g0, _) = heights(&c, base);
            for (i, _) in lay.lot.iter().enumerate().filter(|(_, l)| **l == Lot::Marsh) {
                let (tx, tz) = ((i % lay.g) * lay.t, (i / lay.g) * lay.t);
                // the marsh's own pools: their water at its level (a river's or a pond's beside it is theirs)
                let wp = g0 + lay.level[i] as f32 * c.level_m - 0.15;
                for z in tz..tz + lay.t {
                    for x in tx..tx + lay.t {
                        let k = x + lay.side * z;
                        if (wt[k] - wp).abs() < 0.01 && wt[k] - hf[k] > 0.0 {
                            marshes += 1;
                            // Assert
                            assert!(wt[k] - hf[k] <= c.marsh_depth_m + 0.15, "seme {seed}: palude profonda {:.2} m a {x},{z}", wt[k] - hf[k]);
                        }
                    }
                }
            }
        }
        // Assert
        assert!(seen.iter().all(|&n| n > 0), "aspetti {ids:?} visti {seen:?}");
        assert!(marshes > 0, "nessuna pozza di palude nei semi 1-30");
        let mut forced = c.clone();
        forced.force_look = Some("deserto".into());
        let d = ids.iter().position(|&i| i == "deserto").expect("a desert look");
        assert!((1..=10).all(|s| plan(&forced, s).look == d), "--biome deserto non forzato");
        let (_, land) = build(&gc, &forced, 2, &mut |_| {}).expect("the desert stage builds");
        assert_eq!(land.land.spec.biome.as_ref().map(|b| b.id.as_str()), Some("desert"));
    }

    /// design/montagna.md S6: a mountain's slopes carry rockslide marks, one over a road's climb; brought down, it
    /// tears a scar out of the slope and heaps earth on the road past a hull's step (the road is cut).
    #[test]
    fn a_marked_slope_brought_down_heaps_earth_on_the_road_past_a_hulls_step() {
        // Arrange
        let (mut c, gc) = (cfg(), game());
        c.force_look = Some("montagna".into());
        for (layout, seed) in [(super::super::mountain::ALTURA, 4u32), (super::super::mountain::STEPS, 4), (super::super::mountain::PASS, 7)] {
            c.mountain.as_mut().expect("the mountain").force_layout = Some(layout);
            let (mut map, land) = build(&gc, &c, seed, &mut |_| {}).expect("the stage builds");
            let mark = land.slides.iter().find(|m| m.road).cloned().unwrap_or_else(|| panic!("impianto {layout}, seme {seed}: nessuna frana sulla strada"));
            let vm = map.voxel_m;
            let ids = map.ids.clone();
            let top_m = |map: &VoxelMap, p: Vec2| super::super::mountain::col_top(&map.world, (p.x / vm) as i32, (p.y / vm) as i32, ids.water) as f32 * vm;
            let (foot0, top0) = (top_m(&map, mark.foot), top_m(&map, mark.top));
            // Act
            let sc = &gc.slides;
            let way = super::super::mountain::bring_down(&mut map.world, vm, &ids, &mark, sc.scar_l_m, sc.scar_depth_m, sc.heap_l_m, sc.heap_h_m, sc.blocks, seed);
            // Assert: the heap on the road past the hull's step, the scar up the slope, its way from top to foot
            let foot1 = top_m(&map, mark.foot);
            assert!(foot1 - foot0 > gc.tank.step_max_m, "impianto {layout}, seme {seed}: il cumulo alto {:.2} m", foot1 - foot0);
            assert!(top0 - top_m(&map, mark.top) >= sc.scar_depth_m * 0.8, "impianto {layout}, seme {seed}: la cicatrice profonda {:.2} m", top0 - top_m(&map, mark.top));
            assert!(way.len() >= 3, "impianto {layout}, seme {seed}: {} punti di caduta", way.len());
        }
    }

    /// design/montagna.md M1, «Altopiano a gradoni»: 3-4 terraces, the top one 20-30 m over the start with the fort; each
    /// face a cliff the hull does not climb but by its road's ramp (a step past its 1.5 m somewhere along it); stone
    /// houses on the terraces (M8); the stage passes the gates (the hull reaches the exit, the goals are reached on foot).
    #[test]
    fn the_terraced_plateau_climbs_by_ramps_past_cliffs_to_the_fort() {
        // Arrange
        let (mut c, gc) = (cfg(), game());
        c.force_look = Some("montagna".into());
        c.mountain.as_mut().expect("the mountain").force_layout = Some(super::super::mountain::STEPS);
        for seed in [2u32, 4, 5] {
            // Act
            let (map, land) = build(&gc, &c, seed, &mut |_| {}).expect("the stage builds");
            let lay = plan(&looked(&c, u64::from(seed)), u64::from(seed));
            let m = lay.mount.as_ref().expect("a mountain's plan");
            let n = lay.side;
            let h = |p: Vec2| land.land.hf[(p.x.max(0.0) as usize).min(n - 1) + n * (p.y.max(0.0) as usize).min(n - 1)];
            // Assert: the terraces and their rise
            assert!((3..=4).contains(&m.benches.len()), "seme {seed}: {} ripiani", m.benches.len());
            let rise = m.benches.last().expect("a terrace").h1;
            assert!((20.0..=30.0).contains(&rise), "seme {seed}: {rise:.1} m in tutto");
            let fort = m.fort;
            assert!(h(fort) - h(lay.start) >= 18.0, "seme {seed}: il forte {:.1} m sopra la partenza", h(fort) - h(lay.start));
            // each face's cliff: a step past the hull's somewhere down it
            for (j, bn) in m.benches.iter().enumerate() {
                let x = (0..n).find(|&x| bn.sector[x] == super::super::mountain::CLIFF && x > 20 && x + 20 < n).expect("a cliff");
                let (z1, z0) = ((bn.rim[x] + 1.0) as usize, (bn.rim[x] - bn.run[x] - 2.0).max(0.0) as usize);
                let step = (z0..z1.min(n - 1)).map(|z| (land.land.hf[x + n * (z + 1)] - land.land.hf[x + n * z]).abs()).fold(0.0f32, f32::max);
                assert!(step > gc.tank.step_max_m, "seme {seed}: la parete {j} sale a gradini di {step:.2} m");
            }
            // stone houses on the terraces
            assert!(!m.homes.is_empty(), "seme {seed}: nessuna casa di pietra");
            assert!(gate_failures(&gc, &c, seed, &map, &land).is_empty(), "seme {seed}: {:?}", gate_failures(&gc, &c, seed, &map, &land));
        }
    }

    /// design/montagna.md M7, «Gola e diga»: the gorge sunk under the valley with the camp on its floor, the lake on
    /// the massif held by a dam whose gate is steel in a slot from its foot to its crest, the ledge at its foot reached
    /// on foot; the lake let down (the generator's reckoning) stands 0.6 m or more over the camp and not at the start;
    /// the stage passes the gates. (The water the game runs is tests/dam_flood.rs.)
    #[test]
    fn the_dam_holds_a_lake_over_the_gorge_and_its_flood_stands_over_the_camp() {
        // Arrange
        let (mut c, gc) = (cfg(), game());
        c.force_look = Some("montagna".into());
        c.mountain.as_mut().expect("the mountain").force_layout = Some(super::super::mountain::DAM);
        for seed in [1u32, 2, 4] {
            // Act
            let (map, land) = build(&gc, &c, seed, &mut |_| {}).expect("the stage builds");
            let lay = plan(&looked(&c, u64::from(seed)), u64::from(seed));
            let m = lay.mount.as_ref().expect("a mountain's plan");
            let (dm, gz) = (m.dam.as_ref().expect("a dam"), m.gorge.expect("a gorge"));
            let mark = land.dam.as_ref().expect("the dam's mark");
            let n = lay.side;
            let h = |p: Vec2| land.land.hf[(p.x as usize).min(n - 1) + n * (p.y as usize).min(n - 1)];
            // Assert: the camp down in the gorge, the start up in the valley
            let camp = lay.camp.expect("a camp");
            assert!(h(lay.start) - h(camp) >= gz[4], "seme {seed}: il campo {:.1} m sotto la partenza", h(lay.start) - h(camp));
            // the lake's water, its floor 15 m or more over the camp's
            let lake = (0..n * n).filter(|&i| land.land.wt[i] >= 0.0).count();
            assert!(lake as f32 > dm.r * dm.r, "seme {seed}: {lake} m2 di lago");
            assert!(h(dm.ledge) - h(camp) >= 14.0, "seme {seed}: la cengia {:.1} m sopra il campo", h(dm.ledge) - h(camp));
            // the gate: steel through the dam, more than a charge's crater
            let steel = super::super::mountain::gate_voxels(&map.world, map.voxel_m, mark);
            assert!(steel > 1500, "seme {seed}: paratoia di {steel} voxel");
            let fail = gate_failures(&gc, &c, seed, &map, &land);
            assert!(fail.is_empty(), "seme {seed}: {}", fail.join("; "));
        }
    }

    /// design/deserto.md, «Mare di dune» (D1): 4-5 ridges of dunes 2-4.5 m tall, three crests or more between the
    /// start and the camp; soft sand (DUNE) on the dunes, firm ground on the track; a wadi 2.4 m or more under the
    /// corridors whose banks stop a hull; the hull reaches the exit, the men the camp; the stage passes the gates.
    #[test]
    fn the_dune_sea_lays_ridges_of_soft_sand_and_a_wadi_whose_banks_stop_a_hull() {
        use crate::systems::tank::Ground as _;
        // Arrange
        let (mut c, gc) = (cfg(), game());
        c.force_look = Some("deserto".into());
        let d = c.looks.iter().position(|l| l.id == "deserto").expect("a desert look");
        assert_eq!(c.looks[d].grammar.as_deref(), Some("deserto"));
        let looked = with_look(&c, d);
        c.desert.as_mut().expect("the desert's values").force_layout = Some(super::super::desert::DUNES);
        for seed in [2u32, 4, 5] {
            // Act
            let lay = plan(&c, u64::from(seed));
            let sd = lay.sand.clone().expect("a desert's plan");
            let (map, land) = build(&gc, &c, seed, &mut |_| {}).expect("the desert builds");
            let n = land.land.n;
            let hf = &land.land.hf;
            let at = |p: Vec2| hf[(p.x.max(0.0) as usize).min(n - 1) + n * (p.y.max(0.0) as usize).min(n - 1)];
            // Assert: the ridges
            assert!((4..=5).contains(&sd.crest.len()), "seme {seed}: {} cordoni", sd.crest.len());
            let before = sd.crest.iter().filter(|l| l[n / 2] < sd.camp.y - 20.0).count();
            assert!(before >= 3, "seme {seed}: {before} creste prima del campo");
            let tallest = sd.height.iter().flatten().fold(0.0f32, |a, &b| a.max(b));
            assert!((2.0..=4.51).contains(&tallest), "seme {seed}: duna alta {tallest:.1} m");
            // soft sand on a dune's top, firm on the track
            assert_ne!(map.ids.dune, map.ids.sand, "nessun materiale DUNE");
            // (a crest's rock stands on some of them)
            let soft: Vec<usize> = (0..n * n).step_by(3).filter(|&i| land.land.soft.get(i).copied().unwrap_or(false)).collect();
            let sandy = soft.iter().filter(|&&i| map.soft((i % n) as f32 + 0.5, (i / n) as f32 + 0.5)).count();
            assert!(soft.len() > n * n / 60, "seme {seed}: {} celle di sabbia molle", soft.len());
            assert!(sandy * 10 >= soft.len() * 9, "seme {seed}: {sandy} di {} celle molli in cima di DUNE", soft.len());
            let road = &lay.ways[0].pts;
            let mid = road[road.len() / 2];
            assert!(!map.soft(mid.x, mid.y), "seme {seed}: la pista è sabbia molle");
            // the wadi: deep, its banks over a hull's step (away from the ramps)
            let (g0, _) = heights(&looked, gc.gis.base_m as f32);
            let level = g0 + sd.wadi_depth + 1.0;
            let k = sd.wadi.len();
            let mut banks = 0;
            for j in (k / 5..4 * k / 5).step_by(9) {
                let p = sd.wadi[j];
                if sd.ramps.iter().any(|r| r.distance(p) < 14.0) || road.iter().any(|r| r.distance(p) < 14.0) {
                    continue;
                }
                assert!(at(p) <= level - 2.4, "seme {seed}: l'uadi profondo {:.1} m", level - at(p));
                let side = (sd.wadi[j + 1] - sd.wadi[j - 1]).normalize_or_zero().perp() * (sd.wadi_half + 2.5);
                for w in [p + side, p - side] {
                    assert!(at(w) >= at(p) + gc.tank.step_max_m, "seme {seed}: sponda dell'uadi di {:.1} m", at(w) - at(p));
                }
                banks += 1;
            }
            assert!(banks >= 5, "seme {seed}: solo {banks} sponde misurate");
            // the hull to the exit, the men to the camp, the gates
            let cut: [[f32; 5]; 0] = [];
            let g = super::super::quality::gates(&map, &land, &gc.pathing, &gc.quality, &gate_hull(&gc), &cut, &[sd.camp.to_array()]);
            assert!(g.hull_reach, "seme {seed}: il carro non arriva all'uscita");
            assert!(g.foot_goals[0], "seme {seed}: a piedi non si arriva al campo");
            let fail = gate_failures(&gc, &c, seed, &map, &land);
            assert!(fail.is_empty(), "seme {seed}: {}", fail.join("; "));
        }
    }

    /// design/deserto.md, «Piana e mese»: 3-5 mesas 6-15 m tall on an open plain; their walls are rock benches past a
    /// hull's step all round but for the gully; the men reach each mesa's top by its gully and the camp; the hull
    /// reaches the exit round them; the stage passes the gates.
    #[test]
    fn the_mesa_plain_stands_rock_islands_the_men_climb_by_their_gullies() {
        // Arrange
        let (mut c, gc) = (cfg(), game());
        c.force_look = Some("deserto".into());
        let dc = c.desert.clone().expect("the desert's values");
        c.desert.as_mut().expect("the desert's values").force_layout = Some(super::super::desert::MESAS);
        for seed in [2u32, 4, 7] {
            // Act
            let lay = plan(&c, u64::from(seed));
            let sd = lay.sand.clone().expect("a desert's plan");
            let (map, land) = build(&gc, &c, seed, &mut |_| {}).expect("the mesa plain builds");
            let n = land.land.n;
            let hf = &land.land.hf;
            let at = |p: Vec2| hf[(p.x.max(0.0) as usize).min(n - 1) + n * (p.y.max(0.0) as usize).min(n - 1)];
            // Assert: the mesas
            assert!((3..=5).contains(&sd.mesas.len()), "seme {seed}: {} mese", sd.mesas.len());
            for m in &sd.mesas {
                assert!((6.0..=15.0).contains(&m.h), "seme {seed}: mesa alta {:.1} m", m.h);
                let (f, _) = m.gully;
                let gd = (f - m.at).normalize_or(Vec2::Y);
                let top = at(m.at + gd.perp() * 5.0);
                assert!(top - at(f) >= m.h - 1.0, "seme {seed}: la cima {:.1} m sopra la piana", top - at(f));
                // its walls: somewhere down each way off the top a step past the hull's (the gully's way aside)
                for k in 0..12 {
                    let a = k as f32 * std::f32::consts::TAU / 12.0;
                    let dir = Vec2::new(a.cos(), a.sin());
                    if dir.dot(gd) > 0.5 {
                        continue;
                    }
                    let foot = m.rim(m.at + dir * m.r) + m.h / dc.mesa_grade + 2.0;
                    let step = (0..foot as usize).map(|d| at(m.at + dir * d as f32) - at(m.at + dir * (d + 1) as f32)).fold(0.0f32, f32::max);
                    assert!(step >= gc.tank.step_max_m, "seme {seed}: parete della mesa con gradini di {step:.2} m al più");
                }
            }
            // the men to each top and to the camp, the hull to the exit
            let goals: Vec<[f32; 2]> = std::iter::once(sd.camp.to_array()).chain(sd.mesas.iter().map(|m| m.at.to_array())).collect();
            let cut: [[f32; 5]; 0] = [];
            let g = super::super::quality::gates(&map, &land, &gc.pathing, &gc.quality, &gate_hull(&gc), &cut, &goals);
            assert!(g.hull_reach, "seme {seed}: il carro non arriva all'uscita");
            assert!(g.foot_goals.iter().all(|&r| r), "seme {seed}: a piedi {:?} (campo, poi le cime)", g.foot_goals);
            // and no hull up on a mesa
            let tops: Vec<[f32; 2]> = sd.mesas.iter().map(|m| (m.at + (m.gully.0 - m.at).normalize_or(Vec2::Y).perp() * 5.0).to_array()).collect();
            let up = super::super::quality::tops(&map, &land, &gc.pathing, &gate_hull(&gc), &tops, 2.0);
            assert!(up.iter().all(|t| t[0] && !t[1]), "seme {seed}: [a piedi, carro] sulle cime {up:?}");
            let fail = gate_failures(&gc, &c, seed, &map, &land);
            assert!(fail.is_empty(), "seme {seed}: {}", fail.join("; "));
        }
    }

    /// design/deserto.md, «Uadi»: an elongated valley between escarpments no one climbs; a bed 3-5 m deep down its
    /// length, its floor wide and flat enough for a hull, with 2-3 branches coming down into it; the hull gets down onto
    /// its floor (by the ramps) and to the exit; the men reach the camp and the bed; the stage passes the gates.
    #[test]
    fn the_wadi_valley_runs_a_deep_bed_with_branches_between_escarpments_no_one_climbs() {
        // Arrange
        let (mut c, gc) = (cfg(), game());
        c.force_look = Some("deserto".into());
        let dc = c.desert.clone().expect("the desert's values");
        c.desert.as_mut().expect("the desert's values").force_layout = Some(super::super::desert::WADI);
        for seed in [2u32, 4, 7] {
            // Act
            let lay = plan(&c, u64::from(seed));
            let sd = lay.sand.clone().expect("a desert's plan");
            let (map, land) = build(&gc, &c, seed, &mut |_| {}).expect("the wadi valley builds");
            let n = land.land.n;
            let hf = &land.land.hf;
            let at = |p: Vec2| hf[(p.x.max(0.0) as usize).min(n - 1) + n * (p.y.max(0.0) as usize).min(n - 1)];
            // Assert: elongated, walled
            assert!((c.long_tiles[0]..=c.long_tiles[1]).contains(&lay.g), "seme {seed}: lunga {} lotti", lay.g);
            let v = sd.valley.clone().expect("a valley");
            assert!((dc.scarp_h_m[0]..=dc.scarp_h_m[1]).contains(&v.h), "seme {seed}: scarpate di {:.1} m", v.h);
            // the bed: deep under both banks, its floor flat across a hull's width
            assert!((dc.wadi_deep_m[0]..=dc.wadi_deep_m[1]).contains(&sd.wadi_depth), "seme {seed}: uadi di {:.1} m", sd.wadi_depth);
            let k = sd.wadi.len();
            let mut checked = 0;
            for j in (20..k.saturating_sub(20)).step_by(20) {
                let q = sd.wadi[j];
                if q.y < 20.0 || q.y > n as f32 - 20.0 || sd.ramps.iter().any(|r| r.distance(q) < 24.0) || sd.branches.iter().any(|b| b.line.iter().any(|m| m.distance(q) < sd.wadi_half + sd.wadi_depth / dc.wadi_bank_grade + b.half + 8.0)) {
                    continue;
                }
                let side = (sd.wadi[j + 1] - sd.wadi[j - 1]).normalize_or_zero().perp();
                let bank = sd.wadi_half + sd.wadi_depth / dc.wadi_bank_grade + 4.0;
                let lip = at(q + side * bank).min(at(q - side * bank)) - at(q);
                assert!(lip >= sd.wadi_depth - 0.6, "seme {seed}: sponde di {lip:.2} m a {q}");
                let flat = (at(q + side * (sd.wadi_half - 1.0)) - at(q)).abs().max((at(q - side * (sd.wadi_half - 1.0)) - at(q)).abs());
                assert!(flat <= 0.3, "seme {seed}: fondo non piano ({flat:.2} m) a {q}");
                checked += 1;
            }
            assert!(checked >= 4, "seme {seed}: solo {checked} punti del fondo");
            // the branches come down into it
            assert!((2..=3).contains(&sd.branches.len()), "seme {seed}: {} rami", sd.branches.len());
            for b in &sd.branches {
                let mouth = *b.line.last().expect("a branch's line");
                let to_bed = sd.wadi.iter().map(|w| w.distance(mouth)).fold(f32::INFINITY, f32::min);
                assert!(to_bed <= sd.wadi_half + 1.0, "seme {seed}: ramo a {to_bed:.1} m dal letto");
                let mid = b.line[b.line.len() / 2];
                assert!(at(b.line[0] + Vec2::Y * 0.0) > at(mid) - 0.01, "seme {seed}: il ramo non scende verso il letto");
            }
            // the escarpments: past each side a step no hull takes, their top far over the plain
            for z in [n / 4, n / 2, 3 * n / 4] {
                for (edge, dir) in [(v.left[z], -1.0f32), (v.right[z], 1.0)] {
                    let base = Vec2::new(edge, z as f32 + 0.5);
                    let run = v.h / dc.mesa_grade + 4.0;
                    let step = (0..run as usize).map(|d| (at(base + Vec2::X * dir * (d + 1) as f32) - at(base + Vec2::X * dir * d as f32)).abs()).fold(0.0f32, f32::max);
                    assert!(step >= gc.tank.step_max_m, "seme {seed}: scarpata con gradini di {step:.2} m al più");
                    assert!(at(base + Vec2::X * dir * run) - at(base - Vec2::X * dir * 4.0) >= v.h - 1.5, "seme {seed}: scarpata bassa a z {z}");
                }
            }
            // the hull to the exit and down onto the bed's floor; the men to the camp and the bed
            let floor = sd.wadi[k / 2];
            let goals = [sd.camp.to_array(), floor.to_array()];
            let cut: [[f32; 5]; 0] = [];
            let g = super::super::quality::gates(&map, &land, &gc.pathing, &gc.quality, &gate_hull(&gc), &cut, &goals);
            assert!(g.hull_reach, "seme {seed}: il carro non arriva all'uscita");
            assert!(g.foot_goals.iter().all(|&r| r), "seme {seed}: a piedi {:?} (campo, letto)", g.foot_goals);
            let z = n / 2;
            let tops = [floor.to_array(), [v.left[z] - v.h / dc.mesa_grade - 6.0, z as f32], [v.right[z] + v.h / dc.mesa_grade + 6.0, z as f32]];
            let up = super::super::quality::tops(&map, &land, &gc.pathing, &gate_hull(&gc), &tops, 2.0);
            assert!(up[0][1], "seme {seed}: il carro non scende sul fondo dell'uadi");
            assert!(up[1..].iter().all(|t| !t[0] && !t[1]), "seme {seed}: [a piedi, carro] sulle scarpate {up:?}");
            let fail = gate_failures(&gc, &c, seed, &map, &land);
            assert!(fail.is_empty(), "seme {seed}: {}", fail.join("; "));
        }
    }

    /// design/deserto.md, «Oasi» (step 4 and D5): a village of six houses or more round its square; a grove of palms
    /// round it (each a tree, drawn as a palm), none on the track; its pool's water and two ditches or more; the
    /// minefield before the camp, its mines in it and none within 15 m of the track, and its signs; the hull reaches
    /// the exit, the men the camp and the village's square; the stage passes the gates.
    #[test]
    fn the_oasis_stands_a_mud_village_in_its_palm_grove_and_a_marked_minefield_before_the_camp() {
        // Arrange
        let (mut c, gc) = (cfg(), game());
        c.force_look = Some("deserto".into());
        let dc = c.desert.clone().expect("the desert's values");
        c.desert.as_mut().expect("the desert's values").force_layout = Some(super::super::desert::OASIS);
        for seed in [2u32, 4, 7] {
            // Act
            let lay = plan(&c, u64::from(seed));
            let sd = lay.sand.clone().expect("a desert's plan");
            let o = sd.oasis.clone().expect("an oasis");
            let (map, land) = build(&gc, &c, seed, &mut |_| {}).expect("the oasis builds");
            let n = land.land.n;
            let cell = |i: usize| Vec2::new((i % n) as f32 + 0.5, (i / n) as f32 + 0.5);
            let road = &lay.ways[0].pts;
            let near_road = |q: Vec2, r: f32| road.iter().any(|p| p.distance(q) < r);
            // Assert: the village and its grove
            let houses = land.buildings.iter().filter(|b| Vec2::new((b.x0 + b.w / 2) as f32, (b.z0 + b.d / 2) as f32).distance(o.at) < 34.0).count();
            assert!(houses >= 6, "seme {seed}: {houses} case nel villaggio");
            assert!(land.palms.len() >= 60, "seme {seed}: {} palme", land.palms.len());
            assert!(land.palms.iter().all(|p| land.trees.contains(p)), "seme {seed}: una palma che non è un albero");
            assert!(land.palms.iter().all(|&[x, z]| !near_road(Vec2::new(x as f32 + 0.5, z as f32 + 0.5), 2.5)), "seme {seed}: una palma sulla pista");
            let pool = (0..n * n).filter(|&i| land.land.wt[i] >= 0.0 && cell(i).distance(o.pool) < dc.pool_r_m + 1.0).count();
            assert!(pool > 30, "seme {seed}: {pool} celle d'acqua nella pozza");
            assert!(o.canals.len() >= 2, "seme {seed}: {} canali", o.canals.len());
            // the minefield
            assert_eq!(land.minefields.len(), 1, "seme {seed}: campi minati");
            let f = &land.minefields[0];
            assert_eq!(f.mines.len() as u32, dc.mines_at + dc.mines_ap, "seme {seed}: mine");
            assert!(f.mines.iter().all(|m| f.holds(m.at, 0.0) && !near_road(m.at, 15.0)), "seme {seed}: una mina fuori dal campo o presso la pista");
            let signs: Vec<_> = land.props.iter().filter(|p| p.sign.is_some_and(|s| s.tex == "mines")).collect();
            assert!(signs.len() >= 8, "seme {seed}: {} cartelli del campo minato", signs.len());
            // each on its stake (a plate with no voxel under it is not drawn)
            let fallen = signs.iter().filter(|p| !crate::presentation::props_view::anchor_stands(&map, p.anchor)).count();
            assert_eq!(fallen, 0, "seme {seed}: {fallen} cartelli senza palo");
            // the hull to the exit, the men to the camp and the square, the gates
            let goals = [sd.camp.to_array(), o.at.to_array()];
            let cut: [[f32; 5]; 0] = [];
            let g = super::super::quality::gates(&map, &land, &gc.pathing, &gc.quality, &gate_hull(&gc), &cut, &goals);
            assert!(g.hull_reach, "seme {seed}: il carro non arriva all'uscita");
            assert!(g.foot_goals.iter().all(|&r| r), "seme {seed}: a piedi {:?} (campo, piazza)", g.foot_goals);
            let fail = gate_failures(&gc, &c, seed, &map, &land);
            assert!(fail.is_empty(), "seme {seed}: {}", fail.join("; "));
        }
    }

    /// design/campagna.md, «Bocage»: closed fields, each border a bank no hull and no man climbs (its gates and foot
    /// gaps apart), a dry stone wall 1 m high (cover, stepped over by the men), or a low hedge; the sunken lane between
    /// its banks; the hull reaches the exit, the men the camp and the farms; the stage passes the gates.
    #[test]
    fn bocage_closes_its_fields_with_banks_no_one_climbs_walls_the_men_step_over_and_a_sunken_lane() {
        // Arrange
        let (mut c, gc) = (cfg(), game());
        c.force_look = Some("verde".into());
        let bc = c.campagna.clone().expect("the countryside's values");
        c.campagna.as_mut().expect("the countryside's values").force_layout = Some(super::super::bocage::BOCAGE);
        let (hull_step, man_step) = (gc.tank.step_max_m, gc.pathing.max_step_m);
        for seed in [2u32, 4, 7] {
            // Act
            let lay = plan(&c, u64::from(seed));
            let fl = lay.farm.clone().expect("a bocage's plan");
            let (map, land) = build(&gc, &c, seed, &mut |_| {}).expect("the bocage builds");
            let n = land.land.n;
            let hf = &land.land.hf;
            let at = |p: Vec2| hf[(p.x.max(0.0) as usize).min(n - 1) + n * (p.y.max(0.0) as usize).min(n - 1)];
            // Assert: every kind of border, the banks over what anyone climbs, the walls 1 m
            use super::super::bocage::BorderKind;
            let count = |k: BorderKind| fl.borders.iter().filter(|b| b.kind == k).count();
            assert!(count(BorderKind::Bank) >= 8 && count(BorderKind::Wall) >= 3 && count(BorderKind::Hedge) >= 3, "seme {seed}: bordi {} {} {}", count(BorderKind::Bank), count(BorderKind::Wall), count(BorderKind::Hedge));
            let mut banks_seen = 0;
            for br in &fl.borders {
                let len = br.a.distance(br.b);
                let u = (br.b - br.a) / len;
                let side = Vec2::new(-u.y, u.x);
                for k in 1..8 {
                    let q = (br.a + u * len * k as f32 / 8.0).floor() + Vec2::splat(0.5);
                    let Some((dh, kind, _)) = fl.border_cell(&bc, q) else { continue };
                    if kind == BorderKind::Hedge || dh < br.h - 0.01 {
                        continue;
                    }
                    let off = if kind == BorderKind::Bank { bc.bank_w_m / 2.0 + 1.0 } else { 1.5 };
                    // (clear of the lane's banks and of another border's, where the foot is not the field's)
                    let other = |p: Vec2| {
                        let p = p.floor() + Vec2::splat(0.5);
                        fl.border_cell(&bc, p).is_some() || fl.lane_cell(&bc, p).is_some()
                    };
                    if other(q + side * off) || other(q - side * off) {
                        continue;
                    }
                    let (hi, lo) = (at(q + side * off).max(at(q - side * off)), at(q + side * off).min(at(q - side * off)));
                    match kind {
                        BorderKind::Bank => {
                            banks_seen += 1;
                            let rise = at(q) - hi;
                            assert!(rise > hull_step && rise > man_step, "seme {seed}: un argine di {rise:.2} m a {q:?}");
                        }
                        // a wall: a full metre of cover from either side, stepped over at least from one
                        _ => assert!(at(q) - hi >= 0.99 && at(q) - lo <= man_step + 0.26, "seme {seed}: un muretto di {:.2}-{:.2} m a {q:?}", at(q) - hi, at(q) - lo),
                    }
                }
            }
            assert!(banks_seen > 20, "seme {seed}: {banks_seen} punti d'argine misurati");
            // the lane sunk under the fields beside it
            let mid = lay.ways[0].pts[lay.ways[0].pts.len() / 2];
            assert!(at(mid) < at(mid + Vec2::new(9.0, 0.0)).max(at(mid + Vec2::new(0.0, 9.0))), "seme {seed}: la carrareccia non è incassata");
            // the hull to the exit, the men to the camp and the farms, the gates
            let farms: Vec<[f32; 2]> = lay.lot.iter().enumerate().filter(|(_, l)| **l == Lot::Farm).map(|(i, _)| lay.mid(i % lay.g, i / lay.g).to_array()).collect();
            assert!(!farms.is_empty(), "seme {seed}: nessuna fattoria");
            let mut goals = vec![fl.camp.to_array()];
            goals.extend(farms);
            let cut: [[f32; 5]; 0] = [];
            let g = super::super::quality::gates(&map, &land, &gc.pathing, &gc.quality, &gate_hull(&gc), &cut, &goals);
            assert!(g.hull_reach, "seme {seed}: il carro non arriva all'uscita");
            assert!(g.foot_goals.iter().all(|&r| r), "seme {seed}: a piedi {:?} (campo, fattorie)", g.foot_goals);
            let fail = gate_failures(&gc, &c, seed, &map, &land);
            assert!(fail.is_empty(), "seme {seed}: {}", fail.join("; "));
            // C-S4: ambush posts at a bank's foot beside a gate, away from the start, facing the gate; the mission
            // lays a band in wait on each
            assert!(land.ambushes.len() >= 2, "seme {seed}: {} posti d'imboscata", land.ambushes.len());
            for a in &land.ambushes {
                let at_p = Vec2::new(a[0], a[1]);
                let by_bank = (-3..=3).flat_map(|dz| (-3..=3).map(move |dx| (dx, dz))).any(|(dx, dz)| {
                    let q = (at_p + Vec2::new(dx as f32, dz as f32)).floor() + Vec2::splat(0.5);
                    matches!(fl.border_cell(&bc, q), Some((_, BorderKind::Bank, true))) || fl.lane_cell(&bc, q).is_some_and(|(_, crown)| crown)
                });
                assert!(by_bank, "seme {seed}: un'imboscata a {at_p:?} lontana da un argine");
                assert!(at_p.distance(lay.start) >= bc.ambush_gap_m, "seme {seed}: un'imboscata vicina alla partenza");
            }
            let mut inf = crate::systems::infantry::Infantry::spawn(&map, &gc.infantry, &gc.role, &gc.pathing, lay.start, 0.0).expect("the squad");
            let setup = crate::systems::mission::Setup { mission: &gc.mission, enemy: &gc.enemy, combat: &gc.combat, inf: &gc.infantry, roles: &gc.role, pc: &gc.pathing, ai: &gc.ai };
            let places = crate::systems::mission::Places { exit: Some(lay.exit), first: None, roam: None, ambush: land.ambushes.clone() };
            let (_, battle) = crate::systems::mission::start(&map, &mut inf, lay.start, &setup, 7, &places).expect("the mission");
            let lying = battle.bands.iter().filter(|b| b.post == crate::systems::ai::Post::Ambush).count();
            assert_eq!(lying, land.ambushes.len().min(gc.mission.ambush_max), "seme {seed}: bande in agguato");
            // C-S3: an engineer's charge on a bank's crown opens a breach a hull drives through
            if seed == 4 {
                let br = fl.borders.iter().find(|b| b.kind == BorderKind::Bank && b.a.distance(b.b) > 30.0).expect("a long bank");
                let u = (br.b - br.a).normalize();
                let side = Vec2::new(-u.y, u.x);
                let q = (1..20)
                    .map(|k| (br.a + u * (k as f32 * 2.0)).floor() + Vec2::splat(0.5))
                    .find(|&q| matches!(fl.border_cell(&bc, q), Some((_, BorderKind::Bank, true))) && fl.border_cell(&bc, (q + side * 3.0).floor() + Vec2::splat(0.5)).is_none() && fl.border_cell(&bc, (q - side * 3.0).floor() + Vec2::splat(0.5)).is_none())
                    .expect("a bank's crown with fields beside it");
                // (the column scanned: the heights' cache follows the edits only once they are committed in play)
                let top = |m: &VoxelMap, p: Vec2| {
                    let (ix, iz) = ((p.x / m.voxel_m) as i32, (p.y / m.voxel_m) as i32);
                    let [_, ny, _] = m.world.dims();
                    (0..ny as i32).rev().find(|&y| m.world.get(ix, y, iz).0 != 0).map_or(0.0, |y| (y + 1) as f32 * m.voxel_m)
                };
                let foot = top(&map, q + side * 3.0).max(top(&map, q - side * 3.0));
                let mut m2 = map.clone();
                let mut gone = Vec::new();
                crate::systems::gunnery::blast_crater(&mut m2, &gc.damage, bevy::math::Vec3::new(q.x, top(&map, q), q.y), gc.charge.kg, &mut gone);
                let before = top(&map, q) - foot;
                let after = (-1..=1).map(|k| top(&m2, q + u * k as f32) - foot).fold(f32::MIN, f32::max);
                println!("seme {seed}: argine {before:.2} m sopra il campo, dopo la carica {after:.2} m ({} voxel tolti)", gone.len());
                assert!(after < gc.tank.step_max_m, "seme {seed}: dopo la carica l'argine è ancora {after:.2} m sopra il campo");
            }
        }
    }

    /// design/campagna.md, «Cascina a corte»: the walled court across the drive (its wings stand tall, the camp in
    /// its yard, its face closed but for the gates and a few ruined breaches), the irrigated fields bordered by
    /// ditches deeper than the men climb, water in their bottom; the hull reaches the exit, the men the camp and the
    /// farm; the raiders lie in wait down in the ditches beside the culverts; the stage passes the gates.
    #[test]
    fn the_cascina_stands_its_walled_court_across_a_drive_in_a_plain_of_ditches_the_men_crawl_along() {
        // Arrange
        let (mut c, gc) = (cfg(), game());
        c.force_look = Some("verde".into());
        let bc = c.campagna.clone().expect("the countryside's values");
        c.campagna.as_mut().expect("the countryside's values").force_layout = Some(super::super::bocage::CASCINA);
        let (hull_step, man_step) = (gc.tank.step_max_m, gc.pathing.max_step_m);
        use super::super::bocage::BorderKind;
        for seed in [2u32, 4, 7] {
            // Act
            let lay = plan(&c, u64::from(seed));
            let fl = lay.farm.clone().expect("a cascina's plan");
            let (cc, half) = fl.court.expect("a court");
            let (map, land) = build(&gc, &c, seed, &mut |_| {}).expect("the cascina builds");
            let n = land.land.n;
            let hf = &land.land.hf;
            let idx = |p: Vec2| (p.x.max(0.0) as usize).min(n - 1) + n * (p.y.max(0.0) as usize).min(n - 1);
            let at = |p: Vec2| hf[idx(p)];
            let top = |p: Vec2| {
                let (ix, iz) = ((p.x / map.voxel_m) as i32, (p.y / map.voxel_m) as i32);
                let [_, ny, _] = map.world.dims();
                (0..ny as i32).rev().find(|&y| map.world.get(ix, y, iz).0 != 0).map_or(0.0, |y| (y + 1) as f32 * map.voxel_m)
            };
            // Assert: the ditches, deeper than anyone climbs from either side, water in them
            let ditches = fl.borders.iter().filter(|b| b.kind == BorderKind::Ditch).count();
            assert!(ditches >= 12, "seme {seed}: {ditches} fossi");
            let mut seen = 0;
            for br in fl.borders.iter().filter(|b| b.kind == BorderKind::Ditch) {
                let len = br.a.distance(br.b);
                let u = (br.b - br.a) / len;
                let side = Vec2::new(-u.y, u.x) * (bc.ditch_w_m / 2.0 + 1.0);
                for k in 1..8 {
                    let q = (br.a + u * len * k as f32 / 8.0).floor() + Vec2::splat(0.5);
                    let Some((dh, _, _)) = fl.border_cell(&bc, q) else { continue };
                    let other = |p: Vec2| {
                        let p = p.floor() + Vec2::splat(0.5);
                        fl.border_cell(&bc, p).is_some() || fl.lane_cell(&bc, p).is_some() || fl.in_yard(p)
                    };
                    if dh > -br.h + 0.01 || other(q + side) || other(q - side) || fl.lane_near(q).0 < bc.lane_half_m + bc.ditch_w_m + 3.0 {
                        continue;
                    }
                    seen += 1;
                    // (from the ground: the voxels' sides step down in a V the hull crosses, as a real tank a 3 m
                    // ditch, but no man climbs out of but at its steps)
                    let depth = at(q + side).min(at(q - side)) - at(q);
                    assert!(depth > man_step + 0.5, "seme {seed}: un fosso profondo {depth:.2} m a {q:?}");
                    assert!(land.land.wt[idx(q)] > at(q), "seme {seed}: un fosso senz'acqua a {q:?}");
                }
            }
            assert!(seen > 20, "seme {seed}: {seen} punti di fosso misurati");
            // the court: its wings stand tall about the yard, the camp in it
            // (its outer face, cell by cell, but the gates: a wall or a building over the hull's step)
            let (hw, hd) = (half.x as i32, half.y as i32);
            let (cx, cz) = (cc.x as i32, cc.y as i32);
            let mut face: Vec<(Vec2, Vec2)> = Vec::new();
            for x in cx - hw..cx + hw {
                if (x - cx).abs() > 5 {
                    face.push((Vec2::new(x as f32 + 0.5, (cz - hd) as f32 + 0.5), Vec2::Y));
                    face.push((Vec2::new(x as f32 + 0.5, (cz + hd - 1) as f32 + 0.5), -Vec2::Y));
                }
            }
            for z in cz - hd..cz + hd {
                face.push((Vec2::new((cx - hw) as f32 + 0.5, z as f32 + 0.5), Vec2::X));
                face.push((Vec2::new((cx + hw - 1) as f32 + 0.5, z as f32 + 0.5), -Vec2::X));
            }
            let shut = face.iter().filter(|(q, inw)| (0..2).map(|k| top(*q + *inw * k as f32)).fold(0.0, f32::max) - at(cc) > hull_step).count();
            println!("seme {seed}: corte chiusa {shut}/{}", face.len());
            assert!(shut as f32 >= face.len() as f32 * 0.8, "seme {seed}: corte chiusa per {shut} celle su {}", face.len());
            assert!((fl.camp - cc).abs().cmple(half).all(), "seme {seed}: il campo fuori dalla corte");
            // the hull to the exit; not without the drive and the culverts
            let farms: Vec<[f32; 2]> = lay.lot.iter().enumerate().filter(|(_, l)| **l == Lot::Farm).map(|(i, _)| lay.mid(i % lay.g, i / lay.g).to_array()).collect();
            let mut goals = vec![fl.camp.to_array()];
            goals.extend(farms);
            let cut: [[f32; 5]; 0] = [];
            let g = super::super::quality::gates(&map, &land, &gc.pathing, &gc.quality, &gate_hull(&gc), &cut, &goals);
            assert!(g.hull_reach, "seme {seed}: il carro non arriva all'uscita");
            assert!(g.foot_goals.iter().all(|&r| r), "seme {seed}: a piedi {:?} (campo, fattoria)", g.foot_goals);
            let fail = gate_failures(&gc, &c, seed, &map, &land);
            assert!(fail.is_empty(), "seme {seed}: {}", fail.join("; "));
            // the raiders in wait down in the ditches beside the culverts
            assert!(land.ambushes.len() >= 2, "seme {seed}: {} posti d'imboscata", land.ambushes.len());
            for a in &land.ambushes {
                let q = Vec2::new(a[0], a[1]).floor() + Vec2::splat(0.5);
                let ditch = matches!(fl.border_cell(&bc, q), Some((_, BorderKind::Ditch, _))) || fl.lane_cell(&bc, q).is_some_and(|(dh, _)| dh < 0.0);
                assert!(ditch, "seme {seed}: un'imboscata a {q:?} fuori dai fossi");
            }
        }
    }

    /// design/citta.md, «Quartiere in rovina»: a grid of blocks closed by palazzi of 2-5 storeys round courtyards the
    /// men reach through the androni (most closed to the hulls), barricades over the hull's step on some stretches,
    /// the hull still at the exit with any one open stretch closed (two ways), the men at the camp in the
    /// strongpoint; the raiders in wait inside the palazzi on the avenue and the square; the stage passes the gates.
    #[test]
    fn the_city_closes_its_blocks_round_courtyards_bars_its_streets_and_mans_the_palazzi_on_the_avenue() {
        // Arrange
        let (mut c, gc) = (cfg(), game());
        c.force_look = Some("citta".into());
        let uc = c.citta.clone().expect("the city's values");
        let (hull_step, man_step) = (gc.tank.step_max_m, gc.pathing.max_step_m);
        use super::super::urban::BlockKind;
        let mut barred_seen = 0;
        for seed in [2u32, 4, 7] {
            // Act
            let lay = plan(&c, u64::from(seed));
            let tn = lay.town.clone().expect("a city's plan");
            let (map, land) = build(&gc, &c, seed, &mut |_| {}).expect("the city builds");
            let n = land.land.n;
            let at = |p: Vec2| land.land.hf[(p.x.max(0.0) as usize).min(n - 1) + n * (p.y.max(0.0) as usize).min(n - 1)];
            let top = |p: Vec2| {
                let (ix, iz) = ((p.x / map.voxel_m) as i32, (p.y / map.voxel_m) as i32);
                let [_, ny, _] = map.world.dims();
                (0..ny as i32).rev().find(|&y| map.world.get(ix, y, iz).0 != 0).map_or(0.0, |y| (y + 1) as f32 * map.voxel_m)
            };
            // Assert: the palazzi, 5 storeys at most; every ringed block with an androne
            assert!(tn.palazzi.len() >= 40, "seme {seed}: {} palazzi", tn.palazzi.len());
            assert!(tn.palazzi.iter().all(|p| p.floors <= 5), "seme {seed}: un palazzo oltre 5 piani");
            let rings: Vec<_> = tn.blocks.iter().filter(|b| b.kind != BlockKind::Square).collect();
            for b in &rings {
                let has = tn.androni.iter().any(|a| a[0] as f32 >= b.lo.x - 0.5 && a[1] as f32 >= b.lo.y - 0.5 && (a[0] + a[2]) as f32 <= b.hi.x + 0.5 && (a[1] + a[3]) as f32 <= b.hi.y + 0.5);
                assert!(has, "seme {seed}: un isolato senza androne a {:?}", b.lo);
            }
            // the barricades over the hull's step, their low end the men step over
            for s in tn.stretches.iter().filter(|s| s.barred) {
                barred_seen += 1;
                let m = (s.a + s.b) / 2.0;
                let along_z = (s.a.x - s.b.x).abs() < 0.5;
                let across = if along_z { Vec2::X } else { Vec2::Y };
                let hi = top(m.floor() + Vec2::splat(0.5) - across * 2.0) - at(m);
                let low = top(m.floor() + Vec2::splat(0.5) + across * (uc.street_w_m / 2.0 - 1.0)) - at(m);
                assert!(hi > hull_step, "seme {seed}: barricata alta {hi:.2} m a {m:?}");
                assert!(low <= man_step + 0.01, "seme {seed}: il varco della barricata alto {low:.2} m a {m:?}");
            }
            // the courtyards: every one reached on foot, most not by the hull
            let yards: Vec<[f32; 2]> = rings.iter().filter(|b| b.kind == BlockKind::Court && !tn.in_yard(b.lo) && !tn.in_yard(b.hi)).map(|b| ((b.lo + b.hi) / 2.0).to_array()).collect();
            let got = super::super::quality::tops(&map, &land, &gc.pathing, &gate_hull(&gc), &yards, 3.0);
            assert!(got.iter().all(|r| r[0]), "seme {seed}: cortili a piedi {got:?}");
            let shut = got.iter().filter(|r| !r[1]).count();
            assert!(shut * 2 >= got.len(), "seme {seed}: solo {shut} cortili su {} chiusi al carro", got.len());
            // the hull to the exit, and with any one open inner stretch closed; the men to the camp
            let nf = n as f32;
            let cuts: Vec<[f32; 5]> = tn.stretches.iter().filter(|s| !s.barred && s.a.x > 0.5 && s.a.y > 0.5 && s.b.x < nf - 0.5 && s.b.y < nf - 0.5).map(|s| {
                let m = (s.a + s.b) / 2.0;
                [m.x, m.y, m.x, m.y, uc.street_w_m / 2.0 + 1.0]
            }).collect();
            let g = super::super::quality::gates(&map, &land, &gc.pathing, &gc.quality, &gate_hull(&gc), &cuts, &[tn.camp.to_array()]);
            assert!(g.hull_reach, "seme {seed}: il carro non arriva all'uscita");
            assert!(g.hull_without.iter().all(|&r| r), "seme {seed}: chiuso un tratto il carro non arriva {:?}", g.hull_without);
            assert!(g.foot_goals.iter().all(|&r| r), "seme {seed}: a piedi al caposaldo {:?}", g.foot_goals);
            let fail = gate_failures(&gc, &c, seed, &map, &land);
            assert!(fail.is_empty(), "seme {seed}: {}", fail.join("; "));
            // U-S1: the raiders in wait inside the palazzi
            assert!(land.ambushes.len() >= 2, "seme {seed}: {} palazzi presidiati", land.ambushes.len());
            let inside = |q: Vec2| tn.palazzi.iter().any(|p| !p.fallen && q.x >= p.x0 as f32 && q.y >= p.z0 as f32 && q.x <= (p.x0 + p.w) as f32 && q.y <= (p.z0 + p.d) as f32);
            let mut inf = crate::systems::infantry::Infantry::spawn(&map, &gc.infantry, &gc.role, &gc.pathing, lay.start, 0.0).expect("the squad");
            let setup = crate::systems::mission::Setup { mission: &gc.mission, enemy: &gc.enemy, combat: &gc.combat, inf: &gc.infantry, roles: &gc.role, pc: &gc.pathing, ai: &gc.ai };
            let places = crate::systems::mission::Places { exit: Some(lay.exit), first: None, roam: None, ambush: land.ambushes.clone() };
            let (_, mut battle) = crate::systems::mission::start(&map, &mut inf, lay.start, &setup, 7, &places).expect("the mission");
            let mut bl = crate::systems::garrison::Buildings::new(&map, &land.buildings, &gc.infantry.garrison);
            bl.mark(&mut inf.nav);
            crate::systems::garrison::house_ambushes(&mut inf, &mut bl, &map, &gc, &mut battle);
            let lying: Vec<_> = battle.bands.iter().filter(|b| b.post == crate::systems::ai::Post::Ambush).collect();
            assert_eq!(lying.len(), land.ambushes.len().min(gc.mission.ambush_max), "seme {seed}: bande in agguato");
            for b in lying {
                let men = &inf.squads[b.squad].soldiers;
                let indoors = men.iter().filter(|m| inside(m.pos)).count();
                assert!(indoors * 2 >= men.len(), "seme {seed}: {indoors} predoni su {} dentro il palazzo", men.len());
            }
        }
        assert!(barred_seen >= 2, "{barred_seen} barricate nei semi 2, 4, 7");
    }

    /// design/montagna.md, «Altura fortificata» and «Salita al passo»: the mountain is its own grammar, not the
    /// plain's terraces. The fort stands 18 m or more over the start; the gullies climb in steps a man takes, between
    /// walls a hull does not get over; the hull goes up only by the switchbacks (with a leg of them closed it does not
    /// reach the exit, and it did with no limit to its pitch and roll: S1); the men reach the fort; the heights are
    /// white and the valley is not; the stage passes the gates.
    #[test]
    fn the_mountain_stands_its_fort_on_a_spur_and_the_hull_goes_up_only_by_the_switchbacks() {
        // Arrange
        let (mut c, gc) = (cfg(), game());
        c.force_look = Some("montagna".into());
        let m = c.looks.iter().position(|l| l.id == "montagna").expect("a mountain look");
        assert_eq!(c.looks[m].grammar.as_deref(), Some("montagna"));
        let looked = with_look(&c, m);
        let (g0, _) = heights(&looked, gc.gis.base_m as f32);
        let line = g0 + c.looks[m].snow_above_m.expect("a snow line");
        for (layout, seed) in [(super::super::mountain::ALTURA, 4u32), (super::super::mountain::ALTURA, 9), (super::super::mountain::PASS, 4), (super::super::mountain::PASS, 7)] {
            // Act
            c.mountain.as_mut().expect("the mountain's values").force_layout = Some(layout);
            let lay = plan(&c, u64::from(seed));
            let mt = lay.mount.clone().expect("a mountain's plan");
            assert_eq!(mt.walls.is_some(), layout == super::super::mountain::PASS);
            let (map, land) = build(&gc, &c, seed, &mut |_| {}).expect("the mountain builds");
            let n = land.land.n;
            let hf = &land.land.hf;
            let at = |p: Vec2| hf[(p.x.max(0.0) as usize).min(n - 1) + n * (p.y.max(0.0) as usize).min(n - 1)];
            let road = &lay.ways[0].pts;
            let off_road = |p: Vec2| road.iter().all(|r| r.distance(p) > 8.0);
            // Assert: the fort over the start
            assert!(at(mt.fort) - at(lay.start) >= 18.0, "seme {seed}: il fortino {} m sopra la partenza", at(mt.fort) - at(lay.start));
            // the gullies: steps a man climbs, walls a hull does not get over
            assert!(!mt.gullies.is_empty());
            for gully in &mt.gullies {
                let k = gully.len();
                for j in 4..k - 4 {
                    let (a, b) = (gully[j - 1], gully[j]);
                    if off_road(a) && off_road(b) {
                        assert!((at(b) - at(a)).abs() <= 1.0, "seme {seed}: gradino di {} m nel canalone", (at(b) - at(a)).abs());
                    }
                }
                for j in k / 4..3 * k / 4 {
                    let side = (gully[j + 1] - gully[j - 1]).normalize_or_zero().perp() * 2.3;
                    let p = gully[j];
                    if off_road(p) {
                        for w in [p + side, p - side] {
                            assert!(at(w) >= at(p) + gc.tank.step_max_m, "seme {seed}: parete del canalone di {} m", at(w) - at(p));
                        }
                    }
                }
            }
            // the hull up only by the switchbacks; the men to the fort
            let mid = road[(mt.climb.0 + mt.climb.1) / 2];
            let cut = [[mid.x, mid.y, mid.x, mid.y, 9.0]];
            let goal = [mt.fort.to_array()];
            let g = super::super::quality::gates(&map, &land, &gc.pathing, &gc.quality, &gate_hull(&gc), &cut, &goal);
            assert!(g.hull_reach, "seme {seed}: il carro non arriva all'uscita");
            assert!(!g.hull_without[0], "seme {seed}: il carro sale anche senza i tornanti");
            assert!(g.foot_goals[0], "seme {seed}: a piedi non si arriva al fortino");
            // (on the height's stage it is the slope that holds it: the shoulder's scree is no step; on the pass's the
            // head wall's rock and the massifs hold it whatever its pitch)
            if layout == super::super::mountain::ALTURA {
                let mut free = gc.clone();
                (free.tank.pitch_max, free.tank.roll_max) = (0.0, 0.0);
                let g = super::super::quality::gates(&map, &land, &gc.pathing, &gc.quality, &gate_hull(&free), &cut, &goal);
                assert!(g.hull_without[0], "seme {seed}: senza limite di pendenza il carro saliva anche fuori dai tornanti");
            }
            // snow on the heights, none in the valley
            let snow = map.materials.id_of("GRASS~e9edf1").expect("a snow material");
            let v = map.voxel_m;
            let (mut high, mut white, mut low_white) = (0, 0, 0);
            for z in (0..n).step_by(3) {
                for x in (0..n).step_by(3) {
                    let h = hf[x + n * z];
                    let (vx, vz) = (((x as f32 + 0.5) / v) as i32, ((z as f32 + 0.5) / v) as i32);
                    let top = ((h + 3.0) / v) as i32;
                    let mat = (0..=top).rev().map(|y| map.world.get(vx, y, vz).0).find(|&k| k != 0).unwrap_or(0);
                    if h > line + 2.0 {
                        high += 1;
                        white += usize::from(mat == snow);
                    }
                    low_white += usize::from(h < line - 2.0 && mat == snow);
                }
            }
            assert_eq!(land.land.spec.biome.as_ref().map(|b| b.id.as_str()), Some("ice"));
            assert!(high > 100, "seme {seed}: solo {high} punti sopra la linea della neve");
            assert!(white * 10 >= high * 7, "seme {seed}: neve su {white} dei {high} punti sopra la linea");
            assert_eq!(low_white, 0, "seme {seed}: neve sotto la linea");
            let fails = gate_failures(&gc, &c, seed, &map, &land);
            assert!(fails.is_empty(), "seme {seed}: {fails:?}");
        }
    }

    /// Step M2, group 5: where the plan lays a village, at least six houses stand round its square, their doors within
    /// a quarter's reach of it, and a well in its middle; where it lays a petrol station, its tile holds the pumps and
    /// at least three fuel drums. Both turn up in seeds 1-20.
    #[test]
    fn the_villages_stand_round_their_square_and_the_petrol_stations_hold_their_drums() {
        // Arrange: under the green look's «Campi e fiume» (the others have fewer villages: the mountain's are rarer;
        // «Bocage» has farms and no village)
        let (mut c, gc) = (cfg(), game());
        c.force_look = Some("verde".into());
        c.campagna.as_mut().expect("the countryside's values").force_layout = Some(super::super::bocage::FIELDS);
        let t = c.tile_m as f32;
        let (mut villages, mut stations) = (0, 0);
        for seed in 1..=20u32 {
            // Act
            let lay = plan(&c, u64::from(seed));
            if lay.borgo.is_none() && lay.fuel.is_none() {
                continue;
            }
            let (_map, land) = build(&gc, &c, seed, &mut |_| {}).expect("the stage builds");
            // Assert
            if let Some(b) = lay.borgo {
                villages += 1;
                let round = land.buildings.iter().filter(|h| Vec2::new(h.x0 as f32 + h.w as f32 / 2.0, h.z0 as f32 + h.d as f32 / 2.0).distance(b) < t).count();
                assert!(round >= 6, "seme {seed}: solo {round} case attorno alla piazza");
                let well = land.props.iter().any(|q| q.kind == PropKind::Well && Vec2::new(q.at[0] as f32, q.at[2] as f32).distance(b) < 2.0);
                assert!(well, "seme {seed}: nessun pozzo in mezzo alla piazza");
            }
            if let Some(i) = lay.fuel {
                stations += 1;
                let m = lay.mid(i % lay.g, i / lay.g);
                let near = |k: PropKind| land.props.iter().filter(|q| q.kind == k && Vec2::new(q.at[0] as f32, q.at[2] as f32).distance(m) < t * 0.75).count();
                assert!(near(PropKind::Pump) >= 2, "seme {seed}: il distributore non ha le pompe");
                assert!(near(PropKind::FuelDrum) >= 3, "seme {seed}: solo {} fusti di carburante", near(PropKind::FuelDrum));
            }
        }
        assert!(villages >= 3 && stations >= 3, "borghi {villages}, distributori {stations} nei semi 1-20");
    }

    /// Step F0 (design/fazioni.md 3.1): a stage the Free Peoples hold, under the green look's «Campi e fiume» and the
    /// desert's oasis (the impianti the campaign gives their sectors), seeds 1-10, has their village: its people's place
    /// in its square, by its well, their board by it and their water tower.
    #[test]
    fn a_stage_the_free_peoples_hold_has_their_well_village() {
        for (look, force) in [("verde", Some(super::super::bocage::FIELDS)), ("deserto", None)] {
            // Arrange
            let (mut c, gc) = (cfg(), game());
            c.force_look = Some(look.into());
            if let Some(l) = force {
                c.campagna.as_mut().expect("the countryside's values").force_layout = Some(l);
            } else {
                c.desert.as_mut().expect("the desert's values").force_layout = Some(super::super::desert::OASIS);
            }
            (c.settle, c.settle_fort, c.settle_col) = (Some("coloni".into()), 1, 0x2e63b8);
            for seed in 1..=10u32 {
                // Act
                let (_map, land, s) = generate_tried(&gc, &c, seed, &mut |_| {}).expect("the stage builds");
                // Assert
                let at = land.made.settle.map(|p| Vec2::new(p.at[0] as f32, p.at[1] as f32) / 10.0);
                let Some(at) = at else { panic!("{look}, seme {seed} ({s}): nessun borgo per i Popoli Liberi") };
                let near = |k: PropKind, r: f32| land.props.iter().any(|q| q.kind == k && Vec2::new(q.at[0] as f32, q.at[2] as f32).distance(at) < r);
                assert!(near(PropKind::Well, c.borgo_square_m as f32 * 1.5), "{look}, seme {seed}: la gente non sta nella piazza del pozzo");
                assert!(land.props.iter().any(|q| q.sign.is_some_and(|g| g.tex == "borgo") && q.col == Some(0x2e63b8)), "{look}, seme {seed}: nessuna insegna blu");
                assert!(gate_failures(&gc, &c, s, &_map, &land).is_empty(), "{look}, seme {seed}: le porte della tappa falliscono");
            }
        }
    }

    /// Step F1 (design/fazioni.md 3, 6): on every look, a stage a faction holds (seeds 1-4) has its place for its
    /// people: the market, the checkpoint, the shrine, the enclave, and the Free Peoples' village in the mountain and
    /// the city too; the stage's gates still pass.
    #[test]
    fn a_stage_every_faction_holds_has_its_place() {
        for (look, f) in [("verde", "mercanti"), ("deserto", "ratti"), ("citta", "culto"), ("verde", "disertori"), ("montagna", "coloni"), ("citta", "coloni"), ("montagna", "mercanti")] {
            // Arrange
            let (mut c, gc) = (cfg(), game());
            c.force_look = Some(look.into());
            (c.settle, c.settle_fort, c.settle_col) = (Some(f.into()), 1, 0x808080);
            for seed in 1..=4u32 {
                // Act
                let (map, land, s) = generate_tried(&gc, &c, seed, &mut |_| {}).expect("the stage builds");
                // Assert
                let at = land.made.settle.map(|p| Vec2::new(p.at[0] as f32, p.at[1] as f32) / 10.0);
                let Some(at) = at else { panic!("{look}, seme {seed} ({s}): nessun luogo per i {f}") };
                // the deserters stand by their barrier pole (design/fazioni.md 3.3)
                if f == "disertori" {
                    let d = land.props.iter().filter(|q| q.kind == PropKind::Barrier).map(|q| Vec2::new(q.at[0] as f32, q.at[2] as f32).distance(at)).fold(f32::INFINITY, f32::min);
                    assert!(d < 10.0, "{look}, seme {seed}: i disertori a {d:.0} m dalla sbarra");
                }
                // the shrine and the enclave off the Horde's camps (the coordinator's note, 2026-12-20)
                if f == "culto" || f == "ratti" {
                    let d = land.sites.iter().filter(|q| q.kind == SiteKind::Camp).map(|q| Vec2::new(q.cx as f32, q.cz as f32).distance(at)).fold(f32::INFINITY, f32::min);
                    assert!(d >= c.settle_clear_m - 8.0, "{look}, seme {seed}: i {f} a {d:.0} m da un campo dell'Orda");
                }
                assert!(gate_failures(&gc, &c, s, &map, &land).is_empty(), "{look}, seme {seed}: le porte della tappa falliscono");
            }
        }
    }

    /// Step M2, group 1 (rules R7): every stage (seeds 1-12) holds a depot, a wreck and a checkpoint, each two tiles or
    /// more from the camp and from each other, and the depot and the wreck leave loot within half a tile of their place.
    #[test]
    fn every_stage_holds_a_depot_a_wreck_and_a_checkpoint_apart() {
        // Arrange
        let (c, gc) = (cfg(), game());
        let tile = c.tile_m as f32;
        for seed in 1..=12u32 {
            // Act (the mountain's grammar lays none of the three: its fort is its point of interest)
            let lay = plan(&c, u64::from(seed));
            if lay.mount.is_some() || lay.sand.is_some() || lay.farm.is_some() || lay.town.is_some() {
                continue;
            }
            let (map_, land) = build(&gc, &c, seed, &mut |_| {}).expect("the stage builds");
            // Assert
            let depot = lay.depot.expect("a depot");
            let wreck = lay.wreck.expect("a wreck");
            let (block, _, _) = lay.checkpoint.expect("a checkpoint");
            // two tiles apart, tile to tile (the checkpoint stands on its road, off its tile's middle)
            let apart = |a: Vec2, b: Vec2| ((a / tile).floor() - (b / tile).floor()).abs().max_element() >= 2.0;
            let mut places = vec![depot, wreck, block];
            places.extend(lay.camp);
            for (i, a) in places.iter().enumerate() {
                for b in &places[i + 1..] {
                    assert!(apart(*a, *b), "seme {seed}: {a:?} e {b:?} a meno di due lotti");
                }
            }
            let map = &map_;
            for (name, at) in [("magazzino", depot), ("posto di blocco", block)] {
                let per = (1.0 / map.voxel_m).round() as i32;
                let near = map.zones.iter().any(|z| z.name == name && Vec2::new(((z.lo[0] + z.hi[0]) / (2 * per)) as f32, ((z.lo[2] + z.hi[2]) / (2 * per)) as f32).distance(at) <= tile);
                assert!(near, "seme {seed}: nessun «{name}» vicino a {at:?}");
            }
            for at in [depot, wreck] {
                let near = land.wrecks.iter().any(|w| Vec2::new(w[0], w[1]).distance(at) <= tile * 0.5);
                assert!(near, "seme {seed}: nessun bottino a {at:?}");
            }
        }
    }

    /// Step M2, group 2: among seeds 1-12 an old stone bridge, a fallen bridge and a footbridge each stand somewhere;
    /// on every stage with a river the tank stays on its bank with the road's bridges and the ford closed at once (a
    /// fallen bridge and a footbridge carry no hull), and a man stands on the footbridge over every cell of water
    /// under its path, half a metre and more over the water.
    #[test]
    fn the_new_crossings_carry_whom_they_should() {
        // Arrange: the green look's stages (the other looks take some seeds)
        let (mut c, gc) = (cfg(), game());
        c.force_look = Some("verde".into());
        let (mut stones, mut fallen, mut foot) = (0, 0, 0);
        for seed in 1..=12u32 {
            // Act
            let lay = plan(&c, u64::from(seed));
            if lay.river.is_empty() {
                continue;
            }
            let (map, land) = build(&gc, &c, seed, &mut |_| {}).expect("the stage builds");
            let (cuts, goals) = gate_marks(&c, seed, &land);
            let g = super::super::quality::gates(&map, &land, &gc.pathing, &gc.quality, &gate_hull(&gc), &cuts, &goals);
            // Assert
            assert!(!g.hull_without_all, "seme {seed}: con i ponti della strada e il guado chiusi il carro passa ancora");
            stones += i32::from(lay.stone);
            fallen += i32::from(lay.fallen_at.is_some());
            if let Some(f) = lay.foot_at {
                foot += 1;
                let nav = crate::systems::pathing::NavGrid::from_map(&map, &gc.pathing);
                let n = land.land.n;
                let x = f.x.floor() as usize;
                let mut wet = 0;
                for z in (f.y as usize).saturating_sub(16)..(f.y as usize + 16).min(n) {
                    let i = x + n * z;
                    if land.land.wt[i] < 0.0 || land.land.hf[i] >= land.land.wt[i] {
                        continue;
                    }
                    wet += 1;
                    let cz = ((z as f32 + 0.5) / nav.cell_m) as i32;
                    let cx = ((x as f32 + 0.5) / nav.cell_m) as i32;
                    let k = cx as usize + nav.n[0] * cz as usize;
                    assert!(nav.standable(bevy::math::IVec2::new(cx, cz), &gc.pathing) && nav.top[k] >= land.land.wt[i] + 0.5, "seme {seed}: sulla passerella a ({x}, {z}) non si sta in piedi");
                }
                assert!(wet > 0, "seme {seed}: la passerella non passa sull'acqua");
            }
        }
        assert!(stones > 0 && fallen > 0 && foot > 0, "pietra {stones}, crollati {fallen}, passerelle {foot}");
    }

    /// Step M2, group 3: among seeds 1-30 a second river, a stream with its stepping stones, a pond and a canal each
    /// stand somewhere; the second river is deeper than any hull wades, the stream shallower (but over `ford_m`, so men
    /// wade it slowly) and its stones dry over its water, the pond's middle deeper than any hull wades, and the canal's
    /// floor further under its banks than the tank climbs.
    #[test]
    fn the_new_waters_are_as_deep_as_they_should() {
        // Arrange
        let (c, gc) = (cfg(), game());
        let base = gc.gis.base_m as f32;
        let (g0, _) = heights(&c, base);
        let deep = gc.tank.deep_water_m as f32;
        let (mut rivers, mut streams, mut ponds, mut canals) = (0, 0, 0, 0);
        for seed in 1..=30u32 {
            // Act
            let lay = plan(&c, u64::from(seed));
            let (hf, wt, _) = ground(&c, &lay, &gc.build, base, u64::from(seed));
            let n = lay.side;
            let depth_at = |p: Vec2| {
                let i = (p.x as usize).min(n - 1) + n * (p.y as usize).min(n - 1);
                (wt[i] - hf[i], i)
            };
            // Assert
            if !lay.branch.is_empty() {
                // the branch's middle, away from the river and the map's edge
                let mid = lay.branch[lay.branch.len() / 2];
                let (d, _) = depth_at(mid);
                if lay.branch_deep {
                    rivers += 1;
                    assert!(d > deep, "seme {seed}: il ramo ha {d} m d'acqua a {mid:?}");
                } else {
                    streams += 1;
                    assert!(d < deep && d > gc.pathing.ford_m as f32, "seme {seed}: il ruscello ha {d} m d'acqua a {mid:?}");
                    let at = lay.stones_at.expect("a stream has its stones");
                    // across the stream at the stones, as the stones were laid
                    let j = lay.branch.iter().enumerate().min_by(|a, b| a.1.distance(at).total_cmp(&b.1.distance(at))).map_or(0, |(j, _)| j);
                    let across = (lay.branch[(j + 2).min(lay.branch.len() - 1)] - lay.branch[j.saturating_sub(2)]).normalize_or(Vec2::Y).perp();
                    let reach = ((lay.branch_half + 1.0) * 2.0).floor() as i32;
                    let dry = (-reach..=reach).map(|k| at + across * k as f32 * 0.5).filter(|q| {
                        let (_, i) = depth_at(*q);
                        wt[i] >= 0.0
                    });
                    for q in dry {
                        let (d, _) = depth_at(q);
                        assert!(d <= 0.0, "seme {seed}: una pietra del guado sott'acqua a {q:?}");
                    }
                }
            }
            if let Some(pi) = lay.pond {
                ponds += 1;
                let (d, _) = depth_at(lay.mid(pi % lay.g, pi / lay.g));
                assert!(d > deep, "seme {seed}: lo stagno ha {d} m d'acqua nel mezzo");
            }
            if let Some([x, z0, z1]) = lay.canal {
                canals += 1;
                let (_, i) = depth_at(Vec2::new(x, (z0 + z1) / 2.0 + 8.0));
                assert!(g0 - hf[i] > gc.tank.step_max_m as f32, "seme {seed}: dal canale il carro risale ({} m)", g0 - hf[i]);
            }
        }
        assert!(rivers > 0 && streams > 0 && ponds > 0 && canals > 0, "rami {rivers}, ruscelli {streams}, stagni {ponds}, canali {canals}");
    }

    /// Step M1: every stage given (seeds 1-6) passes all the gates after its tries; on a stage with a river each
    /// crossing stands for the other, and closing both at once stops the tank.
    #[test]
    fn every_stage_passes_the_gates_and_its_crossings_stand_for_each_other() {
        // Arrange
        let (c, gc) = (cfg(), game());
        let mut rivers = 0;
        for seed in 1..=6u32 {
            // Act
            let (map, land, used) = generate_tried(&gc, &c, seed, &mut |_| {}).expect("the stage builds");
            // Assert
            assert_eq!(gate_failures(&gc, &c, used, &map, &land), Vec::<String>::new(), "seme {seed}");
            let (cuts, goals) = gate_marks(&c, used, &land);
            if cuts.len() >= 2 {
                rivers += 1;
                // the bridge and the ford closed together: one cut from one to the other, as wide as the river
                let (a, b) = (cuts[0], cuts[cuts.len() - 1]);
                let both = [[(a[0] + a[2]) * 0.5, (a[1] + a[3]) * 0.5, b[0], b[1], a[4].max(b[4])]];
                let g = super::super::quality::gates(&map, &land, &gc.pathing, &gc.quality, &gate_hull(&gc), &both, &goals);
                assert_eq!(g.hull_without, vec![false], "seme {seed}: senza ponte e guado il carro passa ancora");
            }
        }
        assert!(rivers > 0, "a stage with a river among the seeds");
    }
}

#[cfg(test)]
mod bridge_ends {
    use super::*;

    /// The director's playtest (2026-12-11, again): the road goes on over its bridge with no step and no slot. Just
    /// past each end of every bridge, across the carriageway, the voxel ground the hull rides is at the deck's height.
    #[test]
    fn every_bridge_meets_its_road_flush() {
        let game = GameConfig::load(std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/config/game.toml"))).expect("game.toml");
        let c: ModCfg = toml::from_str(include_str!("../../config/modules.toml")).expect("modules.toml");
        let mut seen = 0;
        let mut worst = 0.0f32;
        let mut report = Vec::new();
        for seed in 1..=8u32 {
            let (map, land) = generate(&game, &c, seed, &mut |_| {}).expect("the stage builds");
            for b in &land.bridges {
                let u = (Vec2::from(b.b) - Vec2::from(b.a)).normalize_or(Vec2::Y);
                for (end, out) in [(Vec2::from(b.a), -u), (Vec2::from(b.b), u)] {
                    for along in [0.25f32, 0.5, 1.0, 1.5, 2.0, 3.0] {
                        for across in [-0.9f32, -0.5, 0.0, 0.5, 0.9] {
                            let q = end + out * along + u.perp() * across * b.half_road;
                            let g = map.ground_at(q.x, q.y).expect("on the map");
                            let step = b.deck_m - g.ground_m;
                            if step.abs() > worst.abs() {
                                worst = step;
                            }
                            if step.abs() > 0.3 {
                                report.push(format!("seme {seed}: {step:+.2} m a {along} m oltre la testata, {across} della carreggiata ({q:?})"));
                            }
                        }
                    }
                }
                seen += 1;
            }
        }
        assert!(seen > 0, "nessun ponte");
        assert!(report.is_empty(), "{} gradini, il peggiore {worst:+.2} m:\n{}", report.len(), report[..report.len().min(20)].join("\n"));
    }
}
