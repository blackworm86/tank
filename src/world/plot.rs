//! The map's 1 m plan while its buildings go up (porting phase 9c; js/biomes.js `findArea`, `areaOK`, `onArea`,
//! `levelGround`, `keepArea`, js/settle.js `settleMaps` and the scores @35266ce): the relief before the columns, which
//! the buildings level, the columns each structure holds, the kept places, the distance maps, and the structures
//! themselves on their fine grids ([`super::fine`]) with the 1 m things (hay, rubble, a paved square) to write after
//! the columns.
//!
//! The JS reads its 1 m voxel world while it builds; here the plan reads the relief (`hf`, rounded to the metre as the
//! JS's columns are) and what it has placed itself, and the voxels are written once at the end.

use serde::Deserialize;

use super::{
    fine::{Fine, fm, jround},
    noise::LandRng,
    relief::Relief,
};

/// The rules of the big maps' buildings, from `data/base/rules/world.toml` with the JS's names (config.js @35266ce),
/// read into `[build]` (src/content/rules_map.rs).
#[derive(Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(deny_unknown_fields)]
pub struct BuildCfg {
    /// Lone ruins, rock outcrops and raider camps on a map.
    pub ruin_count: f64,
    /// See `ruin_count`.
    pub rock_count: f64,
    /// See `ruin_count`.
    pub camp_count: f64,
    /// Roaming raider patrols on a map with no campaign sector (a sector takes its share, js `S.patrolK`).
    pub patrol_count: f64,
    /// How ruined a building is (times 0.6 to 1.4), and at most where people live.
    pub struct_ruin: f64,
    /// See `struct_ruin`.
    pub lived_ruin: f64,
    /// A3: how much of a pitched roof is holed.
    pub roof_holes: f64,
    /// A5: the share of windows that keep the wreck of their frame.
    pub win_frame: f64,
    /// B4: how much of a frame's infill goes, times the ruin.
    pub infill_loss: f64,
    /// A5: the chance broken concrete shows its bars.
    pub rebar: f64,
    /// B5: the share of a building's breaches on the side that faced the guns, and of buildings hit from anywhere.
    pub shell_bias: f64,
    /// See `shell_bias`.
    pub shell_stray: f64,
    /// B4: the chance (times the ruin) a frame block lost a pillar and its slabs sag.
    pub sag_chance: f64,
    /// How high the rubble heaps.
    pub struct_rubble: f64,
    /// A6: the share of a lived-in house's windows that are boarded.
    pub lived_board: f64,
    /// B4: a frame block of this many storeys or more has a stair core.
    pub core_floors: f64,
    /// Towers on a map at most, the chance a wide city lot holds one, and their storeys.
    pub tower_max: f64,
    /// See `tower_max`.
    pub city_tower: f64,
    /// See `tower_max`.
    pub tower_floors_min: f64,
    /// See `tower_max`.
    pub tower_floors_max: f64,
    /// The most storeys a building has above ground (the director, 2026-12-10); a footprint asking for more is built as
    /// a stump of this many, cut by the war ([`crate::world::house::build`]). 0: no cap.
    pub max_floors: f64,
    /// How ruined such a stump stands, 0 to 1.
    pub cut_ruin: f64,
    /// B9: a water tower's legs, metres.
    pub wtower_h: f64,
    /// B9: a pylon's height and the metres between pylons.
    pub pylon_h: f64,
    /// See `pylon_h`.
    pub pylon_gap: f64,
    /// The chance a map holds an industrial zone.
    pub industry_p: f64,
    /// B1: metres of yard round a village house.
    pub plot_margin: f64,
    /// A6: the chance a village still has people.
    pub village_lived: f64,
    /// B1: a city street's width, the share of its asphalt broken, the share of a sidewalk's slabs gone.
    pub street_w: f64,
    /// See `street_w`.
    pub asph_broken: f64,
    /// See `street_w`.
    pub pave_broken: f64,
    /// B1: the share of city lots that hold a terrace; B2 the share of row houses with a shop.
    pub city_rows: f64,
    /// See `city_rows`.
    pub shop_share: f64,
    /// B7: the chance of a dumpster by a lot.
    pub dumpster_share: f64,
    /// B2: a village bell tower's height.
    pub bell_h: f64,
    /// A rock outcrop is at least this tall over the ground plus one (config.js `map_cliff`).
    pub map_cliff: f64,
    /// How much raiders want the high ground for a camp (js/settle.js `campScore`).
    pub camp_high_k: f64,
    /// 9d: cells a ramp takes to climb 1 m (M1).
    pub ramp_run: f64,
    /// 9d: metres of water over a ford's bed.
    pub ford_depth: f64,
    /// 9d: a road's half width, metres (2 × this + 1 wide): the clearances round the roads.
    pub road_half_width: f64,
    /// T4 (road revision): a main road's carriageway, metres (7-9) ...
    pub road_w_main: f64,
    /// ... a secondary road's (5-6) ...
    pub road_w_road: f64,
    /// ... a track's (3-4).
    pub road_w_track: f64,
    /// T4 (road revision): how worn the roads' asphalt is, 0-1: the main road's patches and potholes, the secondary
    /// roads' broken stretches (the faction and the war wear it; the class always reads).
    pub road_wear: f64,
    /// T4 (road revision): a main road's search pays this many metres for each turn: a few long straights ...
    pub road_turn_main: f64,
    /// ... and this share more a metre on the diagonals (45 degrees only where it must cross the map) ...
    pub road_diag_main: f64,
    /// ... and the ground's grade at this share of a lesser road's: it keeps straight, in cuttings and on embankments ...
    pub road_slope_main_k: f64,
    /// ... whose scarps are planes rising this many metres a metre ...
    pub road_scarp: f64,
    /// ... and a retaining wall instead where the land lies more than this many metres above or below it.
    pub road_wall_m: f64,
    /// ... and its turns are arcs of this radius, metres (smaller where its straights leave no room) ...
    pub road_arc_main: f64,
    /// ... its corners merged into one straight where its way strays from it by no more than this, metres ...
    pub road_jog_m: f64,
    /// ... a secondary road's bends no tighter than about this radius where its way lets them ...
    pub road_arc_road: f64,
    /// ... and a track's.
    pub road_arc_track: f64,
    /// T4: the steepest a main road (the trunk), a secondary road and a track climb along their axis.
    pub road_grade_main: f64,
    /// See `road_grade_main`.
    pub road_grade_road: f64,
    /// See `road_grade_main`.
    pub road_grade_track: f64,
    /// The road search never takes ground steeper than this, smoothed over 5 m.
    pub road_grade_hard: f64,
    /// Metres between the road search's nodes.
    pub road_node: f64,
    /// The search's cost of a 45 degree turn (squared with the angle).
    pub road_turn_k: f64,
    /// The cost of a metre of ground at the class's grade (squared with the grade).
    pub road_slope_k: f64,
    /// The cost of each metre of height the axis must cut or fill past the class's grade.
    pub road_earth_k: f64,
    /// T4: a new road keeps this far off the roads laid (no parallel roads), at `road_near_k` a metre at its nearest.
    pub road_near: f64,
    /// See `road_near`.
    pub road_near_k: f64,
    /// T5: a branch meets a road no nearer the water than this, metres, unless no other junction is left.
    pub road_junction_water: f64,
    /// A road keeps this far off the pads of the places it does not serve, metres.
    pub road_pad_clear: f64,
    /// T5: a crossing runs straight along its axis this far onto each bank, metres.
    pub road_span_straight: f64,
    /// ... over banks no steeper than this ...
    pub road_span_bank: f64,
    /// ... at this cost a metre over the water ...
    pub road_span_k: f64,
    /// T5: a secondary road fords water no longer than this along it, metres; a bridge beyond (the main road always
    /// crosses on a bridge, a track always fords).
    pub road_ford_span_max: f64,
    /// T5: a ford's bed and its ramps reach this far past the carriageway each side, metres.
    pub road_ford_wide: f64,
    /// T4: a road coming back within this of itself, metres, for more than `road_double_len`, is searched again
    /// paying `road_double_k` a metre near where it doubled back, at most `road_double_tries` times.
    pub road_double_gap: f64,
    /// See `road_double_gap`.
    pub road_double_len: f64,
    /// See `road_double_gap`.
    pub road_double_k: f64,
    /// See `road_double_gap`.
    pub road_double_tries: u32,
    /// T4: a road's shoulder blends into the ground over this many metres, up to `road_feather_max` where the axis
    /// cuts or fills more.
    pub road_feather_min: f64,
    /// See `road_feather_min`.
    pub road_feather_max: f64,
    /// Rule B8 reopened (the director, 2026-12-05), second version (design/bridge-rules.md): bridges a river has.
    pub bridges_max: u32,
    /// A bridge stands between these distances from a ford of the river, metres.
    pub bridge_ford_min: f64,
    /// See `bridge_ford_min`.
    pub bridge_ford_max: f64,
    /// P1: a span up to this is wooden, metres ...
    pub bridge_wood_len: f64,
    /// ... up to this concrete ...
    pub bridge_steel_len: f64,
    /// ... up to this one steel truss, longer two on a masonry pier.
    pub bridge_steel_max: f64,
    /// P1: the modules, never stretched: a wooden span, a concrete span, a steel truss's panel, metres.
    pub bridge_mod_wood: f64,
    /// See `bridge_mod_wood`.
    pub bridge_mod_conc: f64,
    /// See `bridge_mod_wood`.
    pub bridge_mod_steel: f64,
    /// P3: the carriageway of a road on each kind, metres.
    pub bridge_w_wood: f64,
    /// See `bridge_w_wood`.
    pub bridge_w_conc: f64,
    /// See `bridge_w_wood`.
    pub bridge_w_steel: f64,
    /// P3: the edge each side, metres.
    pub bridge_edge: f64,
    /// P5: the deck over the water for each kind, metres.
    pub bridge_clear_wood: f64,
    /// See `bridge_clear_wood`.
    pub bridge_clear_conc: f64,
    /// See `bridge_clear_wood`.
    pub bridge_clear_steel: f64,
    /// P5: a steel truss's height over its deck, metres.
    pub bridge_truss_h: f64,
    /// P4: degrees a river may pass under a bridge off square.
    pub bridge_angle: f64,
    /// P5: the deck stands at the higher bank, at most this far over the lower one, metres.
    pub bridge_high: f64,
    /// P3: a track's wooden bridge, a main road's concrete and steel ones: their carriageways, metres.
    pub bridge_w_track_wood: f64,
    /// See `bridge_w_track_wood`.
    pub bridge_w_main_conc: f64,
    /// See `bridge_w_track_wood`.
    pub bridge_w_main_steel: f64,
    /// P8: a bridge's materials stand hits this many times their own integrity, by kind.
    pub bridge_tough_wood: f64,
    /// See `bridge_tough_wood`.
    pub bridge_tough_conc: f64,
    /// See `bridge_tough_wood`.
    pub bridge_tough_steel: f64,
    /// P6: a span with less than this share of its voxels left is down, and its rubble lies in the river.
    pub bridge_down: f64,
    /// M2: an old stone bridge's arch, pier to pier, metres.
    pub bridge_mod_stone: f64,
    /// M2: its carriageway, one lane between parapets, metres.
    pub bridge_w_stone: f64,
    /// M2: its deck over the water, metres.
    pub bridge_clear_stone: f64,
    /// M2: its masonry stands hits this many times its own integrity.
    pub bridge_tough_stone: f64,
    /// M2: a footbridge's walk between its rails, metres: men cross it, no hull does.
    pub bridge_w_foot: f64,
    /// P6: a fallen span's rubble lies this far under the water, metres: a ford of wreckage.
    pub bridge_rubble: f64,
    /// Map redesign, phase 2 (src/world/lots.rs): 1 cuts the land outside the city into lots ...
    pub lots_on: u32,
    /// ... `lot_m` metres a side with their strip ...
    pub lot_m: f64,
    /// ... of `lot_gap` metres, where nothing is built.
    pub lot_gap: f64,
    /// Phase 8 (T7): a lot is in the built zone when a road passes within this many metres of it ...
    pub lot_zone_m: f64,
    /// ... no road within this many metres (no lot on a road) ...
    pub lot_road_m: f64,
    /// ... no water within this many metres (no lot on a bank) ...
    pub lot_bank_m: f64,
    /// ... and none within this many metres of a crossing's straight run before a bridge or a ford.
    pub lot_run_m: f64,
    /// T7: a lot a road cuts is shortened to the interior clear of it, its sides this many metres at least (0: closed).
    pub lot_cut_min_m: f64,
    /// T8 (phase 9): a footprint is cut into the ground this many metres at most where the land stands above its
    /// level ...
    pub found_cut_m: f64,
    /// ... and stands on a stone base this many metres high at most where the land falls below it; past either the
    /// building moves (0: no limit).
    pub found_base_m: f64,
    /// 9d: the map's share under woods, the trees a cell in a wood, the lone trees a cell elsewhere.
    pub forest_amount: f64,
    /// See `forest_amount`.
    pub forest_density: f64,
    /// See `forest_amount`.
    pub tree_scatter: f64,
    /// T9 (phase 10): how far the water draws the woods to it, metres (the reach of its blurred mask) ...
    pub tree_water_m: f64,
    /// ... and how much it lowers the forest noise's threshold at the water's edge.
    pub tree_water_k: f64,
    /// T9 (phase 10): the reach of the ground's mean a valley or a ridge is read against, metres ...
    pub tree_valley_m: f64,
    /// ... and how much each metre under that mean lowers the threshold (over it, raises it).
    pub tree_valley_k: f64,
    /// T9 (phase 10): the slope (rise over run) at which the trees are thinnest; they start thinning at half of it.
    pub tree_steep: f64,
    /// T9 (phase 10): no tree within this many metres of a building's walls (its windows, its loopholes) ...
    pub tree_wall_m: f64,
    /// ... nor within this many of its door.
    pub tree_door_m: f64,
    /// P4 (design/percezione-informazione.md): bushes a cell round a trunk, within `bush_ring_m` metres: the woods'
    /// undergrowth a man hides in ...
    pub bush_ring: f64,
    /// ... and how far round the trunk it grows.
    pub bush_ring_m: f64,
    /// P4: the share of the open ground under patches of scrub ...
    pub bush_patches: f64,
    /// ... and the bushes a cell inside a patch.
    pub bush_patch_density: f64,
    /// T9 (phase 10): the share of the ruined houses burnt out ...
    pub ruin_fire_p: f64,
    /// ... fallen in ...
    pub ruin_collapse_p: f64,
    /// ... and abandoned to the weather; the rest were shelled.
    pub ruin_neglect_p: f64,
    /// T9 (phase 10): a burnt-out house's shade, this share of its colour (soot).
    pub ruin_soot: f64,
    /// T9 (phase 10): the ground within this many metres of a road keeps little detail ...
    pub road_calm_m: f64,
    /// ... drawn this far (0 to 1) toward its mean over a few metres at the road's shoulder, less farther out.
    pub road_calm_k: f64,
    /// 9d: clusters of hedgehogs beside the roads a map.
    pub trap_clusters: f64,
    /// Groups of cover (low walls, sandbags, fences) in the open ground a map ([`super::kit::cover_clusters`]).
    pub cover_clusters: f64,
    /// 9d (B7): a wooden power pole's height, metres, and the road cells between two poles (0: none).
    pub pole_h: f64,
    /// See `pole_h`.
    pub pole_gap: f64,
    /// 9e: how much mud lies in hollows away from water (js/terrain.js `terrainCells`).
    pub mud_patches: f64,
    /// 9e: dry grass tufts per grassy cell, and loose stones and boulders a cell (looks only, js `rebuildDecor`).
    pub grass_tufts: f64,
    /// See `grass_tufts`.
    pub stone_density: f64,
    /// 9e (B7): the share of a city's street lamps still standing.
    pub lamp_share: f64,
    /// km-3: the map side (metres) the JS's counts of villages, farmsteads, huts, ruins, rocks and wrecks are for; a
    /// bigger map has as many more as its area holds (the same density), each the JS's size.
    pub layout_ref_m: f64,
    /// 9e (B6): each building's wall material in its own shade (1) or all alike (0).
    pub building_tint: f64,
    /// 9e (B6): the shades of plaster, brick, concrete and mud a building is drawn from (js/structs.js `TINTS`),
    /// 0xRRGGBB each.
    pub tint_plast: Vec<u32>,
    /// See `tint_plast`.
    pub tint_brick: Vec<u32>,
    /// See `tint_plast`.
    pub tint_conc: Vec<u32>,
    /// See `tint_plast`.
    pub tint_adobe: Vec<u32>,
    /// 9e (B7): a dumpster's paints.
    pub tint_bin: Vec<u32>,
}

/// What a built area is for, to score it (js/settle.js).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Score {
    /// The first area found.
    First,
    /// Low, flat land near water, a short way from a road (`farmScore`).
    Farm,
    /// A little way off a road and near water (`villageScore`).
    Village,
    /// Near water (`hutScore`).
    Hut,
}

/// How [`Plot::find_area`] looks (js/biomes.js `findArea`'s options).
#[derive(Clone, Copy, Debug)]
pub struct Find {
    /// The margin kept free round the footprint, the ground's spread allowed under it, the cells kept off a road.
    pub margin: i32,
    /// See `margin`.
    pub flat: i32,
    /// See `margin`.
    pub road: i32,
    /// The tries, and how many good areas are scored at most.
    pub tries: u32,
    /// See `tries`.
    pub pick: u32,
    /// Near a point: within `r` of (cx, cz).
    pub near: Option<(f64, f64, f64)>,
    /// How the areas are ranked.
    pub score: Score,
    /// The block's whole size, metres, when it is more than the footprint and its margin (a village round its square):
    /// the lots it takes (src/world/lots.rs), the footprint in their middle.
    pub reserve: Option<(i32, i32)>,
}

impl Default for Find {
    fn default() -> Self {
        Self { margin: 2, flat: 3, road: 3, tries: 60, pick: 6, near: None, score: Score::First, reserve: None }
    }
}

/// A found area: its corner and the height to level it to, metres.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Area {
    /// The corner.
    pub x: i32,
    /// See `x`.
    pub z: i32,
    /// The height.
    pub g: i32,
}

/// A building soldiers can enter (js/world.js `registerBuilding`): its footprint, ground floor, storeys and door cell.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Building {
    /// The footprint's corner and sides, metres.
    pub x0: i32,
    /// See `x0`.
    pub z0: i32,
    /// See `x0`.
    pub w: i32,
    /// See `x0`.
    pub d: i32,
    /// The ground floor's height, metres.
    pub g: i32,
    /// Storeys.
    pub floors: i32,
    /// The door's cell in the footprint.
    pub door: [i32; 2],
}

/// A site of the map (js/world.js `wgSites`): the start, the exit or the fortress, an outpost, a camp; its place
/// (cells) and the height of its flattened pad.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Site {
    /// What it is.
    pub kind: SiteKind,
    /// Its place on the map, cells.
    pub x: i32,
    /// See `x`.
    pub z: i32,
    /// Its place in the canonical frame.
    pub cx: f64,
    /// See `cx`.
    pub cz: f64,
    /// The pad's height, metres.
    pub g: i32,
}

/// The kinds of site.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SiteKind {
    /// Where the tank starts.
    Start,
    /// A sector's way out.
    Exit,
    /// The Horde's fortress (a map with no campaign sector).
    Fortress,
    /// A friendly outpost.
    Outpost,
    /// A raider camp.
    Camp,
}

impl Site {
    /// The radius of its flat pad (js/world.js `padR`).
    pub fn pad_r(&self) -> i32 {
        match self.kind {
            SiteKind::Fortress => 17,
            SiteKind::Camp => 9,
            SiteKind::Exit => 11,
            _ => 17,
        }
    }

    /// T8 (phase 9): the radius of its pad's round flat core, what stands on the pad inside it (a camp's hut and fires,
    /// an exit's ring, a place's yard); the core's edge wanders out by up to `PAD_WOBBLE_M` and the land blends to it
    /// over 3-6 m past, so no pad is a square plate. Houses beyond the core are levelled by their own footprints.
    pub fn core_r(&self) -> i32 {
        match self.kind {
            SiteKind::Camp => 6,
            SiteKind::Exit => 9,
            _ => 10,
        }
    }
}

/// T8 (phase 9): how far a pad's flat core wanders out past `Site::core_r`, by noise.
pub const PAD_WOBBLE_M: f32 = 2.5;

/// T8 (phase 9): a value noise over `scale` metres stretched to fill 0..1: the smoothed lattice keeps most of its values
/// between a third and two thirds, which held a flat's edge a whole cell row in place for metres.
#[must_use]
pub fn wobble(x: i32, z: i32, scale: f64, seed: i32) -> f32 {
    let v = super::noise::vnoise(f64::from(x) / scale, f64::from(z) / scale, seed);
    ((v - 0.5) * 2.5 + 0.5).clamp(0.0, 1.0) as f32
}

/// What a prop is (js/biomes.js `propModels`): a light model drawn over the voxels, never voxels.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PropKind {
    /// An oil drum, in its colour.
    Barrel,
    /// A drum of fuel (M2 group 5, the petrol station): it bursts into a fireball when it is destroyed.
    FuelDrum,
    /// A wooden crate.
    Crate,
    /// A stack of three tyres.
    Tyres,
    /// A petrol pump.
    Pump,
    /// A street lamp, its arm toward its bearing.
    Lamp,
    /// A well's beam, its roof and its bucket's rope.
    Well,
    /// A painted board ([`Prop::sign`]).
    Sign,
    /// A wrecked car, 4 × 2 m, its body of [`Prop::fm`] (out of the voxels by the director's rule, 2026-12-04).
    Wreck,
    /// A Czech hedgehog: three steel beams crossed, 1.6 m tall.
    Hedgehog,
    /// A bale of hay, a metre each way.
    Hay,
    /// A dumpster, 1.75 × 1 m, in its paint ([`Prop::col`]), its lid as [`Prop::variant`] says.
    Dumpster,
    /// A camp fire: a drum and its flames, drawn glowing.
    Fire,
    /// An exit post's green light, drawn glowing.
    Beacon,
    /// A motorbike on its wheels, in its paint ([`Prop::col`]).
    Bike,
    /// A checkpoint's striped barrier pole across the road.
    Barrier,
    /// A 1 m patch of yellow paint on the ground (the exit's dashed ring; js puts a `V.YEL` voxel in the ground's top).
    Paint,
    /// A settlement's flag on its pole in a drum ([`crate::campaign::banners`]): set down as the stage begins.
    Flag,
    /// The Horde's drape on a house's front, in a settlement it holds (see `Flag`).
    Drape,
    /// The radio mast of the Horde's base, 12 m (design/ia-generale.md §4): a model by hand
    /// ([`crate::presentation::horde_structures_view`]), fallen whole once destroyed.
    HordeMast,
    /// The antenna of the Horde's radio relay, 20 m (§3.1): standing until the relay falls (its radio post destroyed
    /// or taken), then shown fallen; a hit on it counts for nothing.
    HordeRelay,
    /// The Horde's cage (§4), its door toward the camp at its own +Z: shown open once its prisoners are out.
    HordeCage,
    /// A Horde quarters tent in a raiders' camp, flattened once destroyed.
    HordeTent,
    /// The scaffold and the engineers' gear of the Horde's building site (§3.1), fallen once destroyed.
    HordeScaffold,
}

/// A painted board (js/biomes.js `signTex`): what it says, and its size, metres.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sign {
    /// The JS's name of its painting (`fuel`, `farmacia`, `bar`...).
    pub tex: &'static str,
    /// Width, metres.
    pub w: f64,
    /// Height, metres.
    pub h: f64,
}

/// A prop (js/biomes.js `addProp`): where it stands, its bearing, and the 1 m voxel it stands on or hangs from; it
/// goes when that voxel does.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Prop {
    /// What it is.
    pub kind: PropKind,
    /// Its foot (a sign: its middle), metres.
    pub at: [f64; 3],
    /// Bearing, radians (the JS's rotation about y).
    pub yaw: f64,
    /// The 1 m voxel it stands on, metres.
    pub anchor: [i32; 3],
    /// Its colour (a barrel's), 0xRRGGBB; None for the model's own.
    pub col: Option<u32>,
    /// A vehicle crushes it.
    pub crush: bool,
    /// A sign's board.
    pub sign: Option<Sign>,
    /// Its footprint along its own x and z and its height, metres (what blocks and what covers; 0 for the props that
    /// block nothing).
    pub size: [f64; 3],
    /// The fine material it is made of where its colour is a material's (a wreck's body), 0 for none.
    pub fm: u8,
    /// A kind's variant (a dumpster's lid: 0 down, 1 up, 2 gone; a wreck's burning, [`WRECK_BURNT_STEPS`] steps).
    pub variant: u8,
}

impl Prop {
    /// A prop at (x, y, z) on the voxel under its foot (the JS's defaults: no bearing, `ay` one under `y`).
    pub fn new(kind: PropKind, x: f64, y: f64, z: f64) -> Self {
        Self {
            kind,
            at: [x, y, z],
            yaw: 0.0,
            anchor: [x.floor() as i32, y.floor() as i32 - 1, z.floor() as i32],
            col: None,
            crush: false,
            sign: None,
            size: [0.0; 3],
            fm: 0,
            variant: 0,
        }
    }
}

/// Where a wire hangs from a support (js/biomes.js `powerPole`'s and `pylon`'s ends): the point, and the point of the
/// support's cell that holds it, metres.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WireEnd {
    /// Where the wire hangs, metres.
    pub p: [f64; 3],
    /// The support's cell that holds it, metres: the wire goes when it does.
    pub at: [f64; 3],
}

/// A wire between two supports (js `world.wires`), sagging `sag` × its span in the middle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wire {
    /// One end.
    pub a: WireEnd,
    /// The other end.
    pub b: WireEnd,
    /// The sag, a share of the span.
    pub sag: f64,
}

/// A paved top's surface (T4, road revision, director 6 December 2026): the streets of a city and of a village are
/// asphalt, never earth; a city's main streets and the squares fresh, the other streets worn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pave {
    /// Asphalt, as the main road's.
    Asphalt,
    /// Worn asphalt, as a secondary road's.
    Worn,
}

/// A 1 m thing written after the columns.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    /// A cube of a fine material (hay, rubble, a wall's course) at (x, y, z) metres.
    Cube([i32; 3], u8),
    /// The top of a column's ground paved (a street, a square), with its surface.
    Top([i32; 2], Pave),
    /// One fine voxel of a street's top painted, at (x, z) in fine voxels (a city's main street's centre line).
    Paint([i32; 2]),
    /// A cube of natural rock at (x, y, z) metres: `true` the red strata, `false` the grey (a rock outcrop).
    Rock([i32; 3], bool),
}

/// T8 (phase 9): a footprint levelled for what stands on it, and how far the land under it was cut or built up.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Found {
    /// The footprint's corner and sides, metres.
    pub x0: i32,
    /// See `x0`.
    pub z0: i32,
    /// See `x0`.
    pub w: i32,
    /// See `x0`.
    pub d: i32,
    /// Its level, metres.
    pub g: i32,
    /// The deepest the land under it stood above its level (the cut), metres.
    pub cut_m: f32,
    /// The highest its level stood above the land under it (the base), metres.
    pub base_m: f32,
    /// A site's own building on its pad, levelled at the pad's height.
    pub site: bool,
    /// Whether its cut passes `found_cut_m` or its base `found_base_m`.
    pub over: bool,
}

/// The plan: the land being built on, what is placed, the structures.
pub struct Plot<'a> {
    /// The relief (its `hf` levelled as the buildings go up) and its water.
    pub land: &'a mut Relief,
    /// Cells a side.
    pub n: i32,
    /// The world's height, metres.
    pub vh: i32,
    /// Fine cells a metre.
    pub f: i32,
    /// The water's level, metres (js `world.WL`).
    pub wl: i32,
    /// Which structure holds each column (its index + 1; 0 none).
    pub sown: Vec<u32>,
    /// A place kept: nothing else is built there, no tree grows (js `world.keep`).
    pub keep: Vec<bool>,
    /// A building's footprint (js `world.bld`).
    pub bld: Vec<bool>,
    /// Something stands on the ground (js `world.hmap > groundOf`).
    pub stand: Vec<bool>,
    /// A road (js `world.road`; the roads come with phase 9d).
    pub road: Vec<u8>,
    /// Metres to the nearest water (js/settle.js `sdW`; 99 at most).
    pub sdw: Vec<u8>,
    /// Metres to the nearest road (js/settle.js `sdR`; 99 at most).
    pub sdr: Vec<u8>,
    /// The structures, in the order they were raised.
    pub structs: Vec<Fine>,
    /// The 1 m things.
    pub marks: Vec<Mark>,
    /// The buildings soldiers can enter.
    pub buildings: Vec<Building>,
    /// The map's sites.
    pub sites: Vec<Site>,
    /// Phase 2: the lots outside the city; None where there are none (the city, the test map).
    pub lots: Option<super::lots::Lots>,
    /// A block being filled (a village round its square): its lots' interior, every footprint inside it.
    pub block: Option<super::lots::Rect>,
    /// The lots the last area found took.
    pub last_lot: Option<super::lots::Rect>,
    /// T4 (road revision): the villages' lots, their square's and their houses'.
    pub village_lots: Vec<super::lots::Rect>,
    /// The lone ruins' footprints (corner and far corner, metres): in the open, off the lots (js `scatterRuins`).
    pub lone_ruins: Vec<super::lots::Rect>,
    /// The groups of cover in the open ground, each its middle, metres ([`crate::world::kit::cover_clusters`]).
    pub cover: Vec<[i32; 2]>,
    /// T4 (road revision): the villages' streets, each a rect of a lot strip from its first house to its last.
    pub village_streets: Vec<super::lots::Rect>,
    /// T8 (phase 9): the footprints levelled, with their cut and base.
    pub founds: Vec<Found>,
    /// The Horde's structures' footprints, (x0, z0, w, d, their ground), cells: levelled again once the stage is
    /// dressed, so its models stand on what is there ([`crate::world::modular`]).
    pub flats: Vec<[i32; 5]>,
    /// The draws.
    pub rng: LandRng,
    /// The rules.
    pub cfg: BuildCfg,
    /// B5: the side the map's guns stood on (js `world.shellA`), drawn with the first house.
    pub shell_a: Option<f64>,
    /// 9e: the props (js `world.props`).
    pub props: Vec<Prop>,
    /// The wrecks to strip for scrap, metres (js `sites.wrecks`): the scatter's, not the settlements' heaps.
    pub wrecks: Vec<[f32; 2]>,
    /// The yards of the Horde's depots, metres: where its stores stand, to take or to blow up
    /// (design/ia-generale.md §4).
    pub depots: Vec<[f32; 2]>,
    /// 9e: the wires (js `world.wires`).
    pub wires: Vec<Wire>,
    /// Towers raised on this map.
    pub tower_n: u32,
}

impl<'a> Plot<'a> {
    /// The plan of a relief: `vh` metres of world height, `f` fine cells a metre, water at `wl` metres.
    pub fn new(land: &'a mut Relief, vh: i32, f: i32, wl: i32, cfg: BuildCfg, seed: u32) -> Self {
        let n = land.n as i32;
        let nn = (n * n) as usize;
        let mut p = Self {
            land,
            n,
            vh,
            f,
            wl,
            sown: vec![0; nn],
            keep: vec![false; nn],
            bld: vec![false; nn],
            stand: vec![false; nn],
            road: vec![0; nn],
            sdw: vec![99; nn],
            sdr: vec![99; nn],
            structs: Vec::new(),
            marks: Vec::new(),
            buildings: Vec::new(),
            sites: Vec::new(),
            lots: None,
            block: None,
            last_lot: None,
            village_lots: Vec::new(),
            lone_ruins: Vec::new(),
            cover: Vec::new(),
            village_streets: Vec::new(),
            founds: Vec::new(),
            flats: Vec::new(),
            rng: LandRng::new(seed),
            cfg,
            shell_a: None,
            props: Vec::new(),
            wrecks: Vec::new(),
            depots: Vec::new(),
            wires: Vec::new(),
            tower_n: 0,
        };
        p.settle_maps();
        p
    }

    /// A draw in [0, 1).
    pub fn r(&mut self) -> f64 {
        self.rng.next_f64()
    }

    /// Whether (x, z) is on the map.
    pub fn in_map(&self, x: i32, z: i32) -> bool {
        x >= 0 && z >= 0 && x < self.n && z < self.n
    }

    /// The cell index of (x, z) (on the map).
    pub fn idx(&self, x: i32, z: i32) -> usize {
        (x + self.n * z) as usize
    }

    /// The natural ground's height at (x, z), whole metres (js `groundOf`).
    pub fn ground(&self, x: i32, z: i32) -> i32 {
        if !self.in_map(x, z) {
            return 0;
        }
        jround(f64::from(self.land.hf[self.idx(x, z)])).clamp(1, self.vh - 12)
    }

    /// The height of the top of what stands at (x, z) (js `colTop`): the ground, or a metre over it where something
    /// stands.
    pub fn col_top(&self, x: i32, z: i32) -> i32 {
        self.ground(x, z) + i32::from(self.in_map(x, z) && self.stand[self.idx(x, z)])
    }

    /// Whether ground of height `g` at cell `i` is under the water, or less than `above` over it (js `wetGround`).
    pub fn wet(&self, i: usize, g: i32, above: f64) -> bool {
        let l = self.land.wt[i];
        l >= 0.0 && f64::from(g) < f64::from(l).round() + above
    }

    /// js/settle.js `settleMaps`: the metres (4-neighbour steps, 99 at most) to the nearest water and road.
    pub fn settle_maps(&mut self) {
        let n = self.n as usize;
        let mut w = vec![99u8; n * n];
        let mut r = vec![99u8; n * n];
        let (mut qw, mut qr) = (Vec::new(), Vec::new());
        for i in 0..n * n {
            let (x, z) = ((i % n) as i32, (i / n) as i32);
            if self.wet(i, self.ground(x, z), 0.0) {
                w[i] = 0;
                qw.push(i);
            }
            if self.road[i] != 0 {
                r[i] = 0;
                qr.push(i);
            }
        }
        for (d, q) in [(&mut w, &mut qw), (&mut r, &mut qr)] {
            let mut k = 0;
            while k < q.len() {
                let c = q[k];
                k += 1;
                let (x, z) = (c % n, c / n);
                let v = d[c] + 1;
                if v >= 99 {
                    continue;
                }
                let mut near = [None; 4];
                if x > 0 {
                    near[0] = Some(c - 1);
                }
                if x < n - 1 {
                    near[1] = Some(c + 1);
                }
                if z > 0 {
                    near[2] = Some(c - n);
                }
                if z < n - 1 {
                    near[3] = Some(c + n);
                }
                for j in near.into_iter().flatten() {
                    if d[j] > v {
                        d[j] = v;
                        q.push(j);
                    }
                }
            }
        }
        self.sdw = w;
        self.sdr = r;
    }

    /// T9 (phase 10): the ground beside the roads keeps little detail, so the small units stand out on it (Company of
    /// Heroes 3): from 3 m off a carriageway (past its shoulder) out to `road_calm_m` the land is drawn toward its mean
    /// over a few metres, by `road_calm_k` at the shoulder fading to nothing, the weight itself blurred so its edge is
    /// round. The water and its banks (3 m), what stands, the roads and the sites' pads are left as they are.
    pub fn calm_road_sides(&mut self) {
        let (k, reach) = (self.cfg.road_calm_k as f32, self.cfg.road_calm_m as f32);
        let n = self.n as usize;
        if k <= 0.0 || reach <= 3.0 || self.sdr.len() != n * n {
            return;
        }
        let w0: Vec<f32> = (0..n * n).map(|i| k * (1.0 - super::roads::blend((f32::from(self.sdr[i]) - 3.0) / (reach - 3.0)))).collect();
        let w = super::trees::box_blur(&w0, n, 2, 2);
        let mean = super::trees::box_blur(&self.land.hf, n, 2, 2);
        for i in 0..n * n {
            let (x, z) = ((i % n) as i32, (i / n) as i32);
            if self.sdr[i] < 3 || self.sdw[i] < 3 || self.road[i] != 0 || self.stand[i] || self.bld[i] || w[i] <= 0.0 {
                continue;
            }
            if self.sites.iter().any(|s| (s.x - x).pow(2) + (s.z - z).pow(2) < (s.core_r() + 15).pow(2)) {
                continue;
            }
            self.land.hf[i] += (mean[i] - self.land.hf[i]) * w[i].min(1.0);
        }
    }

    /// A distance map's value at (x, z), 99 off the map (js/settle.js `sdAt`).
    pub fn sd_at(&self, water: bool, x: f64, z: f64) -> f64 {
        let (x, z) = (jround(x), jround(z));
        if !self.in_map(x, z) {
            return 99.0;
        }
        f64::from(if water { self.sdw[self.idx(x, z)] } else { self.sdr[self.idx(x, z)] })
    }

    /// The natural ground under a footprint (plus margin `m`) levelled to height `g`: cut down or filled
    /// (js/biomes.js `levelGround`; the margin only softens real steps).
    pub fn level_ground(&mut self, x0: i32, z0: i32, w: i32, d: i32, g: i32, m: i32) {
        // T8 (phase 9): how far the land under the footprint is cut and built up, before it is levelled
        let (mut cut, mut base) = (0.0f32, 0.0f32);
        for z in z0.max(0)..(z0 + d).min(self.n) {
            for x in x0.max(0)..(x0 + w).min(self.n) {
                let i = self.idx(x, z);
                if self.land.wt[i] >= 0.0 && self.land.wt[i] > self.land.hf[i] {
                    continue;
                }
                cut = cut.max(self.land.hf[i] - g as f32);
                base = base.max(g as f32 - self.land.hf[i]);
            }
        }
        let site = self.sites.iter().any(|s| (x0 + w / 2 - s.x).abs() <= s.pad_r() && (z0 + d / 2 - s.z).abs() <= s.pad_r());
        let over = self.cfg.found_cut_m > 0.0 && (f64::from(cut) > self.cfg.found_cut_m + 0.01 || f64::from(base) > self.cfg.found_base_m + 0.01);
        self.founds.push(Found { x0, z0, w, d, g, cut_m: cut, base_m: base, site, over });
        for dz in -m..d + m {
            for dx in -m..w + m {
                let (x, z) = (x0 + dx, z0 + dz);
                if !self.in_map(x, z) || x < 1 || z < 1 || x >= self.n - 1 || z >= self.n - 1 {
                    continue;
                }
                let edge = dx < 0 || dz < 0 || dx >= w || dz >= d;
                // (phase 8: with the lots the margin is levelled too and the soft skirt meets the land from it; a
                // margin left as it was stood a cell wide along the box's straight sides, a trench or a ridge)
                if edge && self.lots.is_none() && (self.ground(x, z) - g).abs() <= 1 {
                    continue;
                }
                let i = self.idx(x, z);
                // (a margin reaching a road leaves the carriageway as it was laid)
                if edge && self.lots.is_some() && self.road[i] != 0 {
                    continue;
                }
                self.land.hf[i] = g as f32;
                // a footprint levelled under the level a stream's bank kept (a pad raised it dry, the levelling took it
                // down again) holds no water: a building never stands in a stream (map redesign, phase 1)
                if !edge && self.land.wt[i] > g as f32 {
                    self.land.wt[i] = -1.0;
                }
            }
        }
        if self.lots.is_some() {
            self.soft_skirt(x0 - m, z0 - m, w + 2 * m, d + 2 * m, g);
        }
    }

    /// The director's rule (nature curved, design/map-quality.md) and T8 (phase 9): the land round a levelled box keeps
    /// the box's level in full up to a contour `SKIRT_WOBBLE_M` out at most, then gives it up over `SKIRT_BLEND_M` to
    /// `SKIRT_BLEND_M` + `SKIRT_SPREAD_M`, both wandering by noise: a slope of irregular width with rounded corners,
    /// never a square plate with a straight step round it; what stands, the roads and the water are left as they are.
    fn soft_skirt(&mut self, x0: i32, z0: i32, w: i32, d: i32, g: i32) {
        const SKIRT: i32 = 9;
        const SKIRT_BLEND_M: f32 = 3.0;
        const SKIRT_SPREAD_M: f32 = 3.0;
        const SKIRT_WOBBLE_M: f32 = 3.0;
        let gf = g as f32;
        for z in z0 - SKIRT..z0 + d + SKIRT {
            for x in x0 - SKIRT..x0 + w + SKIRT {
                if !self.in_map(x, z) || x < 1 || z < 1 || x >= self.n - 1 || z >= self.n - 1 {
                    continue;
                }
                let (ex, ez) = ((x0 - x).max(x - (x0 + w - 1)).max(0), (z0 - z).max(z - (z0 + d - 1)).max(0));
                if ex == 0 && ez == 0 {
                    continue;
                }
                let i = self.idx(x, z);
                if self.sown[i] != 0 || self.bld[i] || self.stand[i] || self.road[i] != 0 || self.land.wt[i] >= 0.0 {
                    continue;
                }
                let start = SKIRT_WOBBLE_M * wobble(x, z, 2.0, 1201);
                let width = SKIRT_BLEND_M + SKIRT_SPREAD_M * super::noise::vnoise(f64::from(x) / 5.0, f64::from(z) / 5.0, 977) as f32;
                let e = ((ex as f32).hypot(ez as f32) - 0.5 - start).max(0.0);
                let h = &mut self.land.hf[i];
                *h = gf + (*h - gf) * super::roads::blend(e / width);
            }
        }
    }

    /// Phase 8 (T7): the strips between the taken lots are feathered ground, never a straight incised line. The ground
    /// is eased toward a smoothed copy of itself (a 5 x 5 m mean, three times) by a weight that is whole in the strips
    /// and falls to nothing over `FEATHER_FADE_M` into the lots, out past the strips and toward what stands and the
    /// levelled ground kept round it, the roads, the water and the fields (left as they are), each distance swelled and shrunk by a slow noise: the change never
    /// stops along a lot's straight edge, where it left a one-voxel step (the photos of phase 8).
    pub fn feather_strips(&mut self) {
        const FEATHER_FADE_M: f32 = 4.0;
        let Some(lots) = self.lots.as_ref() else { return };
        if lots.taken.is_empty() {
            return;
        }
        let n = self.n;
        let gap = lots.gap as f32;
        let taken = lots.taken.clone();
        let reach = lots.gap + FEATHER_FADE_M as i32 + 3;
        let nn = (n * n) as usize;
        // what is left as it is, and how far each cell lies from it (8 neighbours, up to the fade)
        let mut fixed_d = vec![f32::MAX; nn];
        let mut q = std::collections::VecDeque::new();
        for z in 0..n {
            for x in 0..n {
                let i = self.idx(x, z);
                if self.road[i] != 0 || self.sown[i] != 0 || self.land.wt[i] >= 0.0 || self.bld[i] || self.stand[i] || self.keep[i] {
                    fixed_d[i] = 0.0;
                    q.push_back((x, z));
                }
            }
        }
        while let Some((x, z)) = q.pop_front() {
            let d = fixed_d[self.idx(x, z)] + 1.0;
            if d > FEATHER_FADE_M + 2.0 {
                continue;
            }
            for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)] {
                let (a, b) = (x + dx, z + dz);
                if self.in_map(a, b) && fixed_d[self.idx(a, b)] > d {
                    fixed_d[self.idx(a, b)] = d;
                    q.push_back((a, b));
                }
            }
        }
        let fade = |d: f32| {
            let t = (d / FEATHER_FADE_M).clamp(0.0, 1.0);
            1.0 - t * t * (3.0 - 2.0 * t)
        };
        let mut w = vec![0.0f32; nn];
        let mut cells = Vec::new();
        for z in 1..n - 1 {
            for x in 1..n - 1 {
                let i = self.idx(x, z);
                if fixed_d[i] == 0.0 {
                    continue;
                }
                let (cx, cz) = (x as f32 + 0.5, z as f32 + 0.5);
                // outside every lot: the distance to the nearest; inside one: the depth into it
                let (mut out, mut depth) = (f32::MAX, 0.0f32);
                for r in &taken {
                    if x < r[0] - reach || z < r[1] - reach || x >= r[2] + reach || z >= r[3] + reach {
                        continue;
                    }
                    let ex = (r[0] as f32 - cx).max(cx - r[2] as f32).max(0.0);
                    let ez = (r[1] as f32 - cz).max(cz - r[3] as f32).max(0.0);
                    if ex == 0.0 && ez == 0.0 {
                        depth = depth.max((cx - r[0] as f32).min(r[2] as f32 - cx).min(cz - r[1] as f32).min(r[3] as f32 - cz));
                    } else {
                        out = out.min(ex.hypot(ez));
                    }
                }
                if out == f32::MAX && depth == 0.0 {
                    continue;
                }
                let wob = 2.5 * (2.0 * super::noise::vnoise(f64::from(x) / 4.0, f64::from(z) / 4.0, 5309) as f32 - 1.0);
                // (outside, the weight is gone by the strip's width: the smoothed copy moves the land up to 6 m out from
                // a lot's edge, and a weight reaching past that left the change's straight toe there)
                let k = if depth > 0.0 { fade(depth + wob) } else { fade(out - gap + FEATHER_FADE_M + wob) };
                let k = k * (1.0 - fade(fixed_d[i] - 1.0 + wob.abs()));
                if k > 0.0 {
                    w[i] = k;
                    cells.push((x, z));
                }
            }
        }
        // the smoothed copy
        let mut sm = self.land.hf.clone();
        for _ in 0..3 {
            let prev = sm.clone();
            for &(x, z) in &cells {
                let (mut s, mut k) = (0.0f32, 0.0f32);
                for dz in -2..=2 {
                    for dx in -2..=2 {
                        if self.in_map(x + dx, z + dz) {
                            s += prev[self.idx(x + dx, z + dz)];
                            k += 1.0;
                        }
                    }
                }
                sm[self.idx(x, z)] = s / k;
            }
        }
        for &(x, z) in &cells {
            let i = self.idx(x, z);
            let t = 0.5 + 0.4 * super::noise::vnoise(f64::from(x) / 6.0, f64::from(z) / 6.0, 4111) as f32;
            self.land.hf[i] += (sm[i] - self.land.hf[i]) * t * w[i];
        }
    }

    /// Marks a box (plus margin) as kept (js `keepArea`).
    pub fn keep_area(&mut self, x0: i32, z0: i32, w: i32, d: i32, m: i32) {
        for z in z0 - m..z0 + d + m {
            for x in x0 - m..x0 + w + m {
                if self.in_map(x, z) {
                    let i = self.idx(x, z);
                    self.keep[i] = true;
                }
            }
        }
    }

    /// The height a footprint is levelled to: its ground's mean, over the water (js `areaG`); T8 (phase 9): moved
    /// into the levels its cut and its base allow ([`Self::found_span`]) when there are any.
    pub fn area_g(&self, x: i32, z: i32, w: i32, d: i32) -> i32 {
        let (mut s, mut n) = (0, 0);
        for dz in 0..d {
            for dx in 0..w {
                s += self.ground(x + dx, z + dz);
                n += 1;
            }
        }
        let g = jround(f64::from(s) / f64::from(n.max(1)));
        let g = match self.found_span(x, z, w, d) {
            Some((lo, hi)) => g.clamp(lo, hi),
            None => g,
        };
        (self.wl + 1).max(g)
    }

    /// T8 (phase 9): the whole levels a footprint can take with its cut within `found_cut_m` of the land's highest
    /// point under it and its base within `found_base_m` of the lowest; None when no level does (or with no limits).
    pub fn found_span(&self, x: i32, z: i32, w: i32, d: i32) -> Option<(i32, i32)> {
        if self.cfg.found_cut_m <= 0.0 {
            return None;
        }
        let (mut lo, mut hi) = (f32::MAX, f32::MIN);
        for zz in z.max(0)..(z + d).min(self.n) {
            for xx in x.max(0)..(x + w).min(self.n) {
                let h = self.land.hf[self.idx(xx, zz)];
                lo = lo.min(h);
                hi = hi.max(h);
            }
        }
        let a = (hi - self.cfg.found_cut_m as f32 - 0.01).ceil() as i32;
        let b = (lo + self.cfg.found_base_m as f32 + 0.01).floor() as i32;
        (a <= b).then_some((a, b))
    }

    /// Whether a footprint (plus margin `m`) is free, dry, within `flat` metres of level and `road` cells off a road,
    /// away from the sites (js `areaOK`).
    #[allow(clippy::too_many_arguments)]
    pub fn area_ok(&self, x: i32, z: i32, w: i32, d: i32, m: i32, flat: i32, road: i32) -> bool {
        if self.block.is_some_and(|r| !super::lots::within(&r, x, z, w, d)) {
            return false;
        }
        let (mut lo, mut hi) = (i32::MAX, i32::MIN);
        for dz in -m..d + m {
            for dx in -m..w + m {
                let (xx, zz) = (x + dx, z + dz);
                if !self.in_map(xx, zz) {
                    return false;
                }
                let i = self.idx(xx, zz);
                let g = self.ground(xx, zz);
                if self.wet(i, g, 1.0) || self.bld[i] || self.keep[i] || self.stand[i] || self.sown[i] != 0 {
                    return false;
                }
                if dx >= 0 && dz >= 0 && dx < w && dz < d {
                    lo = lo.min(g);
                    hi = hi.max(g);
                }
            }
        }
        if hi - lo > flat {
            return false;
        }
        // T8 (phase 9): some level keeps the footprint's cut and base within their limits
        if self.cfg.found_cut_m > 0.0 && self.found_span(x, z, w, d).is_none() {
            return false;
        }
        for dz in -road..d + road {
            for dx in -road..w + road {
                if self.in_map(x + dx, z + dz) && self.road[self.idx(x + dx, z + dz)] != 0 {
                    return false;
                }
            }
        }
        for s in &self.sites {
            let r = f64::from(s.pad_r() + 4);
            let cx = s.x.clamp(x, x + w);
            let cz = s.z.clamp(z, z + d);
            if f64::from(cx - s.x).hypot(f64::from(cz - s.z)) < r {
                return false;
            }
        }
        true
    }

    /// How well an area suits what goes on it (js/settle.js).
    fn score(&self, s: Score, a: Area, w: i32, d: i32) -> f64 {
        let (cx, cz) = (f64::from(a.x) + f64::from(w) / 2.0, f64::from(a.z) + f64::from(d) / 2.0);
        match s {
            Score::First => 0.0,
            Score::Farm => -self.sd_at(true, cx, cz) / 12.0 - self.sd_at(false, cx, cz) / 40.0 - f64::from(a.g - self.wl) / 8.0,
            Score::Village => -(self.sd_at(false, cx, cz) - 10.0).abs() / 8.0 - self.sd_at(true, cx, cz) / 20.0,
            Score::Hut => -self.sd_at(true, cx, cz) / 15.0,
        }
    }

    /// A free area for a `w` × `d` building (js `findArea`): with a score, the best of up to `pick` good areas found.
    pub fn find_area(&mut self, w: i32, d: i32, o: Find) -> Option<Area> {
        self.last_lot = None;
        if self.lots.is_some() {
            return self.find_in_lots(w, d, o);
        }
        let n = self.n;
        let (mut best, mut bs, mut got) = (None, -1e9, 0);
        for _ in 0..o.tries {
            let x = match o.near {
                Some((cx, _, r)) => jround(cx + (self.r() - 0.5) * 2.0 * r - f64::from(w) / 2.0),
                None => 6 + (self.r() * f64::from(n - 12 - w)).floor() as i32,
            };
            let z = match o.near {
                Some((_, cz, r)) => jround(cz + (self.r() - 0.5) * 2.0 * r - f64::from(d) / 2.0),
                None => 6 + (self.r() * f64::from(n - 12 - d)).floor() as i32,
            };
            if x < 5 || z < 5 || x + w > n - 5 || z + d > n - 5 {
                continue;
            }
            if !self.area_ok(x, z, w, d, o.margin, o.flat, o.road) {
                continue;
            }
            let a = Area { x, z, g: self.area_g(x, z, w, d) };
            if o.score == Score::First {
                return Some(a);
            }
            let s = self.score(o.score, a, w, d) + self.r() * 0.5;
            if s > bs {
                bs = s;
                best = Some(a);
            }
            got += 1;
            if got >= o.pick {
                break;
            }
        }
        best
    }

    /// Phase 2: [`Self::find_area`] on the lots: the block's size (its footprint and margin, or `reserve`) decides how
    /// many lots it takes, the areas are drawn inside free groups of that many (near the point, with `near`), and the
    /// group of the area chosen is taken. None when no free group holds a good area, or the block is larger than two
    /// lots a side. Phase 8 (T7): a block is a catalogue piece, a square of one lot or four (24 or 48 m with their
    /// strips); the footprint decides it, the margin kept where the lot has room, the strips round it free anyway.
    /// A block wider than half a lot's interior that no single lot holds (a farm on uneven ground) is tried on a square
    /// of four.
    fn find_in_lots(&mut self, w: i32, d: i32, o: Find) -> Option<Area> {
        let lots = self.lots.as_ref()?;
        let (bw, bd) = o.reserve.unwrap_or((w, d));
        let s = lots.span(bw.max(w))?.max(lots.span(bd.max(d))?);
        let half = (lots.pitch - lots.gap) / 2;
        self.find_in_lots_of(w, d, o, s).or_else(|| (s == 1 && w.max(d) > half).then(|| self.find_in_lots_of(w, d, o, 2)).flatten())
    }

    /// [`Self::find_in_lots`] on the free squares of `s` x `s` lots.
    fn find_in_lots_of(&mut self, w: i32, d: i32, o: Find, s: i32) -> Option<Area> {
        let lots = self.lots.as_ref()?;
        let (si, sj) = (s, s);
        let mut groups = lots.groups(si, sj);
        if let Some((cx, cz, r)) = o.near {
            groups.retain(|&(i, j)| {
                let q = lots.interior(i, j, si, sj);
                let (px, pz) = (cx.clamp(f64::from(q[0]), f64::from(q[2])), cz.clamp(f64::from(q[1]), f64::from(q[3])));
                (px - cx).hypot(pz - cz) <= r
            });
        }
        if groups.is_empty() {
            return None;
        }
        let rects: Vec<super::lots::Rect> = groups.iter().map(|&(i, j)| lots.interior(i, j, si, sj)).collect();
        let (mut best, mut bs, mut got) = (None, -1e9, 0);
        for _ in 0..o.tries {
            let k = ((self.r() * groups.len() as f64) as usize).min(groups.len() - 1);
            let q = rects[k];
            let (rw, rd) = (q[2] - q[0], q[3] - q[1]);
            let (x, z) = if o.reserve.is_some() {
                (q[0] + (rw - w) / 2, q[1] + (rd - d) / 2)
            } else {
                let (fx, fz) = ((rw - w - 2 * o.margin).max(0), (rd - d - 2 * o.margin).max(0));
                (q[0] + o.margin.min(rw - w) + (self.r() * f64::from(fx + 1)).floor() as i32, q[1] + o.margin.min(rd - d) + (self.r() * f64::from(fz + 1)).floor() as i32)
            };
            if !super::lots::within(&q, x, z, w, d) || !self.area_ok(x, z, w, d, o.margin, o.flat, o.road) {
                continue;
            }
            let a = Area { x, z, g: self.area_g(x, z, w, d) };
            let s = if o.score == Score::First { 0.0 } else { self.score(o.score, a, w, d) + self.r() * 0.5 };
            if s > bs {
                bs = s;
                best = Some((a, k));
            }
            got += 1;
            if o.score == Score::First || got >= o.pick {
                break;
            }
        }
        let (a, k) = best?;
        let (i, j) = groups[k];
        self.last_lot = self.lots.as_mut().map(|l| l.take(i, j, si, sj));
        Some(a)
    }

    /// Whether a lone thing's box (a ruin) lies inside one lot, off the strips; true where there are no lots.
    #[must_use]
    pub fn in_lot(&self, x: i32, z: i32, w: i32, d: i32) -> bool {
        self.lots.as_ref().is_none_or(|l| l.inside_one(x, z, w, d))
    }

    /// Builds something on a found area: levels the ground first, then calls `make(x, z, g)`, then keeps the area
    /// (js `onArea`).
    pub fn on_area(&mut self, a: Option<Area>, w: i32, d: i32, make: impl FnOnce(&mut Self, i32, i32, i32)) -> bool {
        let Some(a) = a else { return false };
        self.level_ground(a.x, a.z, w, d, a.g, 1);
        make(self, a.x, a.z, a.g);
        self.keep_area(a.x, a.z, w, d, 1);
        true
    }

    /// A new structure over the 1 m box from (x0, z0), `w` × `d` columns, its ground floor at `g`, `h` metres tall over
    /// it and `below` metres of foundation (js/structs.js `newStruct`). Columns another structure holds stay out of it,
    /// and with `cols` so do the columns not listed. Returns its index.
    #[allow(clippy::too_many_arguments)]
    pub fn new_struct(&mut self, name: &str, x0: i32, z0: i32, w: i32, d: i32, g: i32, h: i32, below: i32, cols: Option<&[usize]>) -> usize {
        let f = self.f;
        let yb = g - below;
        let hgt = (self.vh - yb).min(h + below).max(1);
        let id = self.structs.len();
        let mut own = vec![false; (w * d) as usize];
        for dz in 0..d {
            for dx in 0..w {
                let (x, z) = (x0 + dx, z0 + dz);
                if !self.in_map(x, z) {
                    continue;
                }
                let i = self.idx(x, z);
                if self.sown[i] != 0 || cols.is_some_and(|c| !c.contains(&i)) {
                    continue;
                }
                self.sown[i] = id as u32 + 1;
                own[(dx + w * dz) as usize] = true;
            }
        }
        let (sx, sy, sz) = (w * f, hgt * f, d * f);
        self.structs.push(Fine {
            name: name.to_owned(),
            x0,
            z0,
            w,
            d,
            g,
            yb,
            f,
            sx,
            sy,
            sz,
            cells: vec![0; (sx * sy * sz) as usize],
            own,
            obj: false,
            slabs: Vec::new(),
            plan: None,
            tint: None,
            tough: None,
            event: None,
        });
        id
    }

    /// B7: wires from the ends of one line of supports to the next, each end to the nearer of the next support's (the
    /// arms may face either way) (js `stringWires`).
    pub fn string_wires(&mut self, a: Option<&[WireEnd]>, b: &[WireEnd], sag: f64) {
        let Some(a) = a else { return };
        if b.is_empty() {
            return;
        }
        let d = |e: &WireEnd, f: &WireEnd| (e.p[0] - f.p[0]).hypot(e.p[2] - f.p[2]);
        for ea in a.iter().take(b.len()) {
            let eb = b.iter().fold(b[0], |m, e| if d(e, ea) < d(&m, ea) { *e } else { m });
            self.wires.push(Wire { a: *ea, b: eb, sag });
        }
    }

    /// B6: one colour a building, the shade its main material `m` is drawn in (js/structs.js `buildingTint`, its
    /// `paint` left out: nothing passes one): a draw from the material's shades, None for a material without any or
    /// with `building_tint` off (no draw then, as the JS).
    pub fn building_tint(&mut self, m: u8) -> Option<(u8, u32)> {
        let k = self.shades(m).len();
        if k == 0 || self.cfg.building_tint < 0.5 {
            return None;
        }
        let pick = ((self.r() * k as f64).floor() as usize).min(k - 1);
        Some((m, self.shades(m)[pick]))
    }

    /// B6: the shades of a fine material (empty: none).
    fn shades(&self, m: u8) -> &[u32] {
        match m {
            fm::PLAST => &self.cfg.tint_plast,
            fm::BRICK => &self.cfg.tint_brick,
            fm::CONC => &self.cfg.tint_conc,
            fm::ADOBE => &self.cfg.tint_adobe,
            _ => &[],
        }
    }

    /// A structure for one built object, `w` × `d` columns from (x0, z0), from height `g`, `h` metres tall
    /// (js/structs.js `objStruct`).
    #[allow(clippy::too_many_arguments)]
    pub fn obj_struct(&mut self, name: &str, x0: i32, z0: i32, w: i32, d: i32, g: i32, h: i32) -> usize {
        let h = h.min(self.vh - g).max(1);
        let s = self.new_struct(name, x0, z0, w, d, g, h, 0, None);
        self.structs[s].obj = true;
        s
    }

    /// An object's structure with `below` metres of foundation under `g`: the JS's 1 m columns stand at whole metres,
    /// so what it raises on `groundOf` stands on the ground; the relief here is finer (bilinear between the cells),
    /// and a thing on no levelled ground (a pole, a hedgehog) would float by up to half a metre and be dropped as loose.
    /// Its foot reaches into the ground instead.
    #[allow(clippy::too_many_arguments)]
    pub fn obj_struct_sunk(&mut self, name: &str, x0: i32, z0: i32, w: i32, d: i32, g: i32, h: i32, below: i32) -> usize {
        let h = h.min(self.vh - g).max(1);
        let s = self.new_struct(name, x0, z0, w, d, g, h, below, None);
        self.structs[s].obj = true;
        s
    }

    /// Writes fine material `m` at world point (x, y, z) into the structure holding that column (js/structs.js
    /// `fput`). Returns its index.
    pub fn fput(&mut self, x: f64, y: f64, z: f64, m: u8) -> Option<usize> {
        let (ix, iz) = (x.floor() as i32, z.floor() as i32);
        if !self.in_map(ix, iz) {
            return None;
        }
        let o = self.sown[self.idx(ix, iz)];
        if o == 0 {
            return None;
        }
        let s = &mut self.structs[o as usize - 1];
        let f = f64::from(s.f);
        let (fx, fy, fz) = (
            ((x - f64::from(s.x0)) * f + 1e-6).floor() as i32,
            ((y - f64::from(s.yb)) * f + 1e-6).floor() as i32,
            ((z - f64::from(s.z0)) * f + 1e-6).floor() as i32,
        );
        s.set(fx, fy, fz, m);
        Some(o as usize - 1)
    }

    /// A 1 m cube of fine material `m` at (x, y, z) metres (js `put` of a 1 m kind); something stands there after.
    pub fn put(&mut self, x: i32, y: i32, z: i32, m: u8) {
        if !self.in_map(x, z) || y < 0 || y >= self.vh {
            return;
        }
        let i = self.idx(x, z);
        self.stand[i] = true;
        self.marks.push(Mark::Cube([x, y, z], m));
    }

    /// Empties the columns `cols` from their ground up (js `setV(x, y, z, 0)` for `y >= hi`): the 1 m cubes and rocks
    /// planned there and the fine cells of the structures that hold them.
    pub fn clear_columns(&mut self, cols: &[(i32, i32)]) {
        let mut gone = vec![false; (self.n * self.n) as usize];
        for &(x, z) in cols {
            if !self.in_map(x, z) {
                continue;
            }
            let i = self.idx(x, z);
            gone[i] = true;
            let g = self.ground(x, z);
            let o = self.sown[i];
            if o == 0 {
                continue;
            }
            let s = &mut self.structs[o as usize - 1];
            let f = s.f;
            let (fx0, fz0, fy0) = ((x - s.x0) * f, (z - s.z0) * f, ((g - s.yb) * f).max(0));
            for fy in fy0..s.sy {
                for fz in fz0..fz0 + f {
                    for fx in fx0..fx0 + f {
                        s.set(fx, fy, fz, 0);
                    }
                }
            }
        }
        let n = self.n;
        let hf = &self.land.hf;
        let vh = self.vh;
        self.marks.retain(|m| match *m {
            Mark::Cube([x, y, z], _) | Mark::Rock([x, y, z], _) if x >= 0 && z >= 0 && x < n && z < n && gone[(x + n * z) as usize] => {
                y < jround(f64::from(hf[(x + n * z) as usize])).clamp(1, vh - 12)
            }
            _ => true,
        });
    }

    /// Marks the column of (x, z) as holding something (js `put`'s `stand`), with nothing written in the voxels: an
    /// obstacle drawn as a model (a hay bale) keeps the same place in the plan as the voxel it replaces.
    pub fn claim(&mut self, x: i32, z: i32) {
        if self.in_map(x, z) {
            let i = self.idx(x, z);
            self.stand[i] = true;
        }
    }

    /// A 1 m cube of natural rock at (x, y, z) metres (a rock outcrop's, js/world.js `rockOutcrop`).
    pub fn put_rock(&mut self, x: i32, y: i32, z: i32, red: bool) {
        if !self.in_map(x, z) || y < 0 || y >= self.vh {
            return;
        }
        let i = self.idx(x, z);
        self.stand[i] = true;
        self.marks.push(Mark::Rock([x, y, z], red));
    }

    /// Paves a column's top (js/biomes.js `paveCol`) where nothing stands on its dry ground, with the surface `pave`.
    pub fn pave_col(&mut self, x: i32, z: i32, pave: Pave) -> bool {
        if !self.in_map(x, z) {
            return false;
        }
        let i = self.idx(x, z);
        let g = self.ground(x, z);
        if g < 1 || self.stand[i] || self.sown[i] != 0 || self.wet(i, g, 0.5) {
            return false;
        }
        self.marks.push(Mark::Top([x, z], pave));
        true
    }

    /// Registers a building soldiers can enter (js `registerBuilding`).
    #[allow(clippy::too_many_arguments)]
    pub fn register_building(&mut self, x0: i32, z0: i32, w: i32, d: i32, g: i32, floors: i32, door: [i32; 2]) {
        for dz in 0..d {
            for dx in 0..w {
                if self.in_map(x0 + dx, z0 + dz) {
                    let i = self.idx(x0 + dx, z0 + dz);
                    self.bld[i] = true;
                }
            }
        }
        self.buildings.push(Building { x0, z0, w, d, g, floors, door });
    }
}
