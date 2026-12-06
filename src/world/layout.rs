//! The big maps' man-made side, start to end (porting phase 9c): the sites placed and their pads flattened into the
//! relief ([`super::sites`]), then, after the hollows fill, the plan of the sites' buildings and the layout's
//! ([`super::kit`]) on the 1 m grid ([`super::plot`]), and once the columns are written the plan goes into the voxels:
//! the paved tops, the 1 m cubes, then each structure in the order it was raised ([`super::fine::Fine::stamp`]), each
//! a zone of the collapses.

use super::{
    brickmap::{BrickmapError, VoxelWorld},
    collapse::Zone,
    fine::{Fine, FineIds},
    kit::{self, Made, Scatter},
    materials::{GroundIds, MaterialTable},
    noise::LandRng,
    plot::{BuildCfg, Building, Mark, Plot, Prop, Site, Wire},
    geography::SectorSites,
    relief::Relief,
    roads::Roads,
    sites::{self, SiteCounts},
};

/// The plan of a big map's buildings, made on the relief before its columns.
#[derive(Clone, Debug, Default)]
pub struct Plan {
    /// The map's sites.
    pub sites: Vec<Site>,
    /// The buildings soldiers can enter.
    pub buildings: Vec<Building>,
    /// What the layout made.
    pub made: Made,
    /// The structures on their fine grids, in the order they were raised.
    pub structs: Vec<Fine>,
    /// The 1 m things.
    pub marks: Vec<Mark>,
    /// The road cells (phase 9d), 1 m each: their ground is ROAD, under a ford's water too.
    pub road: Vec<u8>,
    /// The trees' cells (phase 9d, js `plantTrees`).
    pub trees: Vec<[i32; 2]>,
    /// The props (phase 9e, js `world.props`).
    pub props: Vec<Prop>,
    /// The wires (phase 9e, js `world.wires`).
    pub wires: Vec<Wire>,
    /// The old raider wall on the main road and the first patrol's place (js `sites.firstWall`).
    pub first_wall: Option<sites::FirstWall>,
    /// The wrecks to strip for scrap, metres (js `sites.wrecks`).
    pub wrecks: Vec<[f32; 2]>,
    /// The bridges over the river (rule B8 reopened, map redesign phase 1).
    pub bridges: Vec<super::bridges::Bridge>,
    /// The roads laid from each bridgehead back to the chain, each one's cells from the bridgehead (B8 v2, P4).
    pub bridge_roads: Vec<Vec<[i32; 2]>>,
    /// Phase 2: the lot grid and the blocks' lots (src/world/lots.rs); None in the city.
    pub lots: Option<super::lots::Lots>,
}

/// Places the sites and flattens their pads (js `wgSites`; T6 and T8 by `m`'s `place_*`): before the hollows fill. `camps` the campaign sector's
/// camps (`world.camp_count` when `None`), `sector` its other counts: its own outposts (two with none) and an exit at
/// the far end (the Horde's fortress with none, or on the last sector).
pub fn place_sites(land: &mut Relief, b: &BuildCfg, m: &super::geography::MapCfg, seed: u32, water_level_m: f64, camps: Option<u32>, sector: Option<&SectorSites>) -> (Vec<Site>, sites::PlaceStats) {
    let mut rng = LandRng::new(seed ^ 0x0051_73e5);
    let counts = SiteCounts {
        outposts: sector.map_or(2, |s| s.outposts),
        camps: camps.unwrap_or(b.camp_count.max(0.0).round() as u32),
        exit: sector.is_some_and(|s| !s.fin),
        camp_high_k: b.camp_high_k,
    };
    let pr = sites::PlaceRules { cut_m: m.place_cut_m, base_m: m.place_base_m, end_r_m: m.place_end_r_m, flat_k: m.place_flat_k };
    sites::place(land, &counts, &mut rng, water_level_m, &pr)
}

/// Plans the sites' buildings and the layout's (js `wgStructures`, `buildLayout`, `wgScatter`), levelling the relief
/// under them. `vh` the world's height and `f` the fine cells a metre; `sector` the campaign sector's counts (none:
/// the start's own outpost, nine wrecks).
#[allow(clippy::too_many_arguments)]
pub fn plan(land: &mut Relief, b: &BuildCfg, seed: u32, sites_in: Vec<Site>, roads: &Roads, vh: i32, f: i32, water_level_m: f64, sector: Option<&SectorSites>) -> Plan {
    let road = roads.mask.clone();
    let spec = land.spec.clone();
    let ns = land.ns;
    let mut p = Plot::new(land, vh, f, water_level_m.round() as i32, b.clone(), seed ^ 0x0009_cb1d);
    p.sites = sites_in;
    if road.len() == p.road.len() {
        p.road = road;
        p.settle_maps(); // how far each cell lies from a road, now that the roads are laid (js/settle.js)
    }
    sites::build_all(&mut p, sector.is_some());
    let first_wall = sites::first_wall(&mut p, &roads.main, sector.is_some_and(|s| s.fin));
    // the bridges before the layout's buildings, which keep off their ends
    let (bridges, bridge_roads) = super::bridges::build(&mut p);
    // T3: the canals' walls, works of man, after the roads that cross them
    kit::canal_walls(&mut p);
    let layout = spec.layout.as_ref().map_or("wild", |l| l.id.as_str());
    // phase 2: the lots outside the city, those under the sites' pads taken
    if b.lots_on > 0 && layout != "city" {
        let mut lots = super::lots::Lots::new(p.n, b.lot_m.round() as i32, b.lot_gap.round() as i32, 5);
        lots.take_sites(&p.sites, 4);
        p.lots = Some(lots);
    }
    let (ruins_k, rocks_k) = spec.layout.as_ref().map_or((1.0, 1.0), |l| (l.ruins_k, l.rocks_k));
    // km-3: a map bigger than the JS's holds as many more of each as its area does (the city's districts already cover
    // any map, by their noise)
    let area_k = if b.layout_ref_m > 0.0 { (f64::from(p.n) / b.layout_ref_m).powi(2).max(1.0) } else { 1.0 };
    let sc = Scatter {
        layout,
        ruins: (b.ruin_count * ruins_k * area_k).round() as i32,
        rocks: (b.rock_count * rocks_k * area_k).round() as i32,
        wrecks: (f64::from(sector.map_or(9, |s| s.wrecks)) * area_k).round() as i32,
        area_k,
        adobe: spec.biome.as_ref().is_some_and(|b| b.adobe_hut),
        ns,
        road_main: &roads.main,
        road_paths: &roads.paths,
        faction: sector.and_then(|s| s.faction.as_deref()),
        settle_ruins: sector.is_some_and(|s| s.ruins),
    };
    let made = kit::build_layout(&mut p, sc);
    let trees = super::trees::plant(&p, spec.forest, ns);
    Plan { sites: p.sites, buildings: p.buildings, made, structs: p.structs, marks: p.marks, road: p.road, trees, props: p.props, wires: p.wires, first_wall, wrecks: p.wrecks, bridges, bridge_roads, lots: p.lots }
}

/// Writes a plan into the world after its columns: the paved tops (ROAD, or DIRT where the asphalt broke), the 1 m
/// cubes, then the structures. Returns the structures' zones.
#[allow(clippy::too_many_arguments)]
pub fn stamp(w: &mut VoxelWorld, plan: &Plan, g: GroundIds, road: u8, ids: &FineIds, shades: &[Vec<(u8, u8)>], f: i32) -> Result<Vec<Zone>, BrickmapError> {
    let [nx, _, _] = w.dims();
    // the roads: the top of the ground (under a ford's water too) is ROAD, 1 m cell by cell (js wgColumns)
    let n = (plan.road.len() as f64).sqrt() as i32;
    for z in 0..n {
        for x in 0..n {
            if plan.road[(x + n * z) as usize] == 0 {
                continue;
            }
            for vz in z * f..(z + 1) * f {
                for vx in x * f..(x + 1) * f {
                    let mut top = i32::from(w.heights()[vx as usize + nx * vz as usize]) - 1;
                    while top >= 1 && w.get(vx, top, vz).0 == g.water {
                        top -= 1;
                    }
                    if top >= 1 {
                        w.set(vx, top, vz, road, 0)?;
                    }
                }
            }
        }
    }
    for m in &plan.marks {
        match *m {
            Mark::Top([x, z], asphalt) => {
                for vz in z * f..(z + 1) * f {
                    for vx in x * f..(x + 1) * f {
                        let top = i32::from(w.heights()[vx as usize + nx * vz as usize]) - 1;
                        if top < 1 || w.get(vx, top, vz).0 == g.water {
                            continue;
                        }
                        w.set(vx, top, vz, if asphalt { road } else { g.dirt }, 0)?;
                    }
                }
            }
            Mark::Cube([x, y, z], m) => w.fill_box([x * f, y * f, z * f], [(x + 1) * f, (y + 1) * f, (z + 1) * f], ids.0[m as usize])?,
            Mark::Rock([x, y, z], red) => w.fill_box([x * f, y * f, z * f], [(x + 1) * f, (y + 1) * f, (z + 1) * f], if red { g.red } else { g.rock })?,
        }
    }
    let mut zones = Vec::new();
    for (k, s) in plan.structs.iter().enumerate() {
        // B6: the building's shade of its material in place of the material; a bridge's tougher materials
        let mut own = *ids;
        for &(m, id) in shades.get(k).map_or(&[][..], Vec::as_slice) {
            own.0[m as usize] = id;
        }
        if let Some(z) = s.stamp(w, &own)? {
            zones.push(z);
        }
    }
    Ok(zones)
}

/// B6 (phase 9e): each structure's own materials in place of the fine ones, by structure, each added to the table as a
/// material of its own (before the table's kinds and props are read): its shade ([`Fine::tint`]), and a bridge's
/// materials as tough as its kind ([`Fine::tough`], design/bridge-rules.md P8). Errors name one the table could not
/// hold.
pub fn shades(t: &mut MaterialTable, plan: &Plan, ids: &FineIds) -> Result<Vec<Vec<(u8, u8)>>, String> {
    plan.structs
        .iter()
        .map(|s| {
            let mut own = Vec::new();
            if let Some((m, hex)) = s.tint {
                own.push((m, t.shade(ids.0[m as usize], hex)?));
            }
            if let Some(k) = s.tough {
                let mut seen = [false; 256];
                for &c in &s.cells {
                    if c != 0 && !seen[c as usize] {
                        seen[c as usize] = true;
                        own.push((c, t.toughen(ids.0[c as usize], k)?));
                    }
                }
            }
            Ok(own)
        })
        .collect()
}
