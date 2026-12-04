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
    materials::GroundIds,
    noise::LandRng,
    plot::{BuildCfg, Building, Mark, Plot, Site},
    relief::Relief,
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
}

/// Places the sites and flattens their pads (js `wgSites`): before the hollows fill.
pub fn place_sites(land: &mut Relief, b: &BuildCfg, seed: u32, water_level_m: f64) -> Vec<Site> {
    let mut rng = LandRng::new(seed ^ 0x0051_73e5);
    let counts = SiteCounts { outposts: 2, camps: b.camp_count.max(0.0).round() as u32, exit: false, camp_high_k: b.camp_high_k };
    sites::place(land, &counts, &mut rng, water_level_m)
}

/// Plans the sites' buildings and the layout's (js `wgStructures`, `buildLayout`, `wgScatter`), levelling the relief
/// under them. `vh` the world's height and `f` the fine cells a metre.
pub fn plan(land: &mut Relief, b: &BuildCfg, seed: u32, sites_in: Vec<Site>, vh: i32, f: i32, water_level_m: f64) -> Plan {
    let spec = land.spec.clone();
    let ns = land.ns;
    let mut p = Plot::new(land, vh, f, water_level_m.round() as i32, b.clone(), seed ^ 0x0009_cb1d);
    p.sites = sites_in;
    sites::build_all(&mut p, false);
    let layout = spec.layout.as_ref().map_or("wild", |l| l.id.as_str());
    let (ruins_k, rocks_k) = spec.layout.as_ref().map_or((1.0, 1.0), |l| (l.ruins_k, l.rocks_k));
    let sc = Scatter {
        layout,
        ruins: (b.ruin_count * ruins_k).round() as i32,
        rocks: (b.rock_count * rocks_k).round() as i32,
        wrecks: 9,
        adobe: spec.biome.as_ref().is_some_and(|b| b.adobe_hut),
        ns,
    };
    let made = kit::build_layout(&mut p, sc);
    Plan { sites: p.sites, buildings: p.buildings, made, structs: p.structs, marks: p.marks }
}

/// Writes a plan into the world after its columns: the paved tops (ROAD, or DIRT where the asphalt broke), the 1 m
/// cubes, then the structures. Returns the structures' zones.
pub fn stamp(w: &mut VoxelWorld, plan: &Plan, g: GroundIds, road: u8, ids: &FineIds, f: i32) -> Result<Vec<Zone>, BrickmapError> {
    let [nx, _, _] = w.dims();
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
    for s in &plan.structs {
        if let Some(z) = s.stamp(w, ids)? {
            zones.push(z);
        }
    }
    Ok(zones)
}
