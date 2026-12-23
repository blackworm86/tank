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
    plot::{BuildCfg, Building, Mark, Pave, Plot, Prop, Site, Wire},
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
    /// The road cells (phase 9d), 1 m each, by class (1 a track, 2 a secondary road, 3 the main road; T4, road
    /// revision): their ground is the class's surface ([`RoadLook`]), under a ford's water too.
    pub road: Vec<u8>,
    /// The trees' cells (phase 9d, js `plantTrees`).
    pub trees: Vec<[i32; 2]>,
    /// The bushes' cells: hedges, undergrowth and reeds that hide men and that a hull crushes.
    pub bushes: Vec<[i32; 2]>,
    /// The props (phase 9e, js `world.props`).
    pub props: Vec<Prop>,
    /// The wires (phase 9e, js `world.wires`).
    pub wires: Vec<Wire>,
    /// The old raider wall on the main road and the first patrol's place (js `sites.firstWall`).
    pub first_wall: Option<sites::FirstWall>,
    /// The wrecks to strip for scrap, metres (js `sites.wrecks`).
    pub wrecks: Vec<[f32; 2]>,
    /// The yards of the Horde's depots, metres: where its stores stand, to take or to blow up
    /// (design/ia-generale.md §4).
    pub depots: Vec<[f32; 2]>,
    /// The bridges over the water (rule B8 reopened, map redesign phase 1; T5).
    pub bridges: Vec<super::bridges::Bridge>,
    /// The road crossings (indices into the roads' spans) that wanted a bridge none fitted: they stay fords (T5).
    pub unbridged: Vec<usize>,
    /// Phase 2: the lot grid and the blocks' lots (src/world/lots.rs); None in the city.
    pub lots: Option<super::lots::Lots>,
    /// T8 (phase 9): each levelled footprint, with how far it cut into the land and stood over it.
    pub founds: Vec<super::plot::Found>,
    /// T8 (phase 9): the closed hollows the foundations left, those still closed after the fill on open ground,
    /// and those left under works.
    pub hollows: [u32; 3],
    /// T9 (phase 10): the ruined houses by the event behind their damage: shelled, burnt out, fallen in, abandoned.
    pub ruin_events: [u32; 4],
    /// T4 (road revision): the villages' lots, their streets round them.
    pub village_lots: Vec<super::lots::Rect>,
    /// The lone ruins' footprints (corner and far corner, metres): in the open, off the lots (js `scatterRuins`).
    pub lone_ruins: Vec<super::lots::Rect>,
    /// The groups of cover in the open ground, each its middle, metres ([`crate::world::kit::cover_clusters`]).
    pub cover: Vec<[i32; 2]>,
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
    // T9 (phase 10): the ground beside the roads calmed before anything is built on it
    p.calm_road_sides();
    // T8 (phase 9): the hollows before the foundations, so the fill after takes only the new ones
    let before = super::drain::deep(p.land, FOUND_HOLLOW_M);
    sites::build_all(&mut p, sector.is_some());
    sites::camp_tents(&mut p, None);
    // the bridges before the layout's buildings, which keep off their ends
    let (bridges, unbridged) = super::bridges::build(&mut p, roads);
    // the raiders' wall on the road as the bridges' ramps left it (laid before them, it hung over a lowered ramp)
    let first_wall = sites::first_wall(&mut p, roads, sector.is_some_and(|s| s.fin));
    // T3: the canals' walls, works of man, after the roads that cross them
    kit::canal_walls(&mut p);
    // T6: a city's river between its quays
    kit::quay_walls(&mut p);
    // T4 (road revision): the main roads' retaining walls
    kit::road_walls(&mut p);
    let layout = spec.layout.as_ref().map_or("wild", |l| l.id.as_str());
    // phase 2: the lots outside the city, those under the sites' pads taken
    if b.lots_on > 0 && layout != "city" {
        // T7: the grid laid where it leaves the most lots in the built zones, the squares of four counted thrice
        let (pitch, gap) = (b.lot_m.round() as i32, b.lot_gap.round() as i32);
        let mut best: Option<(usize, super::lots::Lots)> = None;
        for dz in (0..pitch.max(1)).step_by(4) {
            for dx in (0..pitch.max(1)).step_by(4) {
                let mut lots = super::lots::Lots::shifted(p.n, pitch, gap, 5, dx, dz);
                lots.take_sites(&p.sites, 4);
                close_lots(&mut lots, &p, roads, b, false);
                let (one, four) = lots.open();
                if best.as_ref().is_none_or(|(s, _)| one + 3 * four > *s) {
                    best = Some((one + 3 * four, lots));
                }
            }
        }
        p.lots = best.map(|(_, mut l)| {
            close_lots(&mut l, &p, roads, b, true);
            l
        });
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
        houses: spec.layout.as_ref().map_or([0.0, 0.0, 4.0], |l| {
            let k = spec.kind.as_ref().map_or(1.0, |t| t.houses_k);
            [l.farms * k, l.villages * k, l.huts * k]
        }),
        adobe: spec.biome.as_ref().is_some_and(|b| b.adobe_hut),
        ns,
        road_main: &roads.main,
        road_paths: &roads.paths,
        faction: sector.and_then(|s| s.faction.as_deref()),
        settle_ruins: sector.is_some_and(|s| s.ruins),
    };
    let made = kit::build_layout(&mut p, sc);
    // T4 (road revision): the villages' streets round their blocks, and their lane to the network
    kit::village_streets(&mut p);
    // T8 (phase 9): the drainage again after the foundations: no new closed hollow, the earth filled to its lip
    let hollows = {
        let (bld, stand, road) = (&p.bld, &p.stand, &p.road);
        let (wriv, wlake) = (p.land.wriv.clone(), p.land.wlake.clone());
        let fillable = |i: usize| !bld.get(i).copied().unwrap_or(true) && !stand.get(i).copied().unwrap_or(true) && road.get(i).is_none_or(|&r| r == 0) && wriv[i] == 0 && wlake[i] == 0;
        super::drain::refill_new(p.land, &before, fillable, FOUND_HOLLOW_M)
    };
    let trees = super::trees::plant(&p, spec.forest, ns);
    // P4 (design/percezione-informazione.md): the undergrowth round the trunks and the patches of scrub a man hides in
    let bushes = super::trees::undergrowth(&p, &trees, ns);
    let mut ruin_events = [0u32; 4];
    for e in p.structs.iter().filter_map(|s| s.event) {
        use super::fine::RuinEvent as E;
        ruin_events[match e {
            E::Shelling => 0,
            E::Fire => 1,
            E::Collapse => 2,
            E::Neglect => 3,
        }] += 1;
    }
    Plan { sites: p.sites, buildings: p.buildings, made, structs: p.structs, marks: p.marks, road: p.road, trees, bushes, props: p.props, wires: p.wires, first_wall, wrecks: p.wrecks, depots: p.depots, bridges, unbridged, lots: p.lots, founds: p.founds, hollows, ruin_events, village_lots: p.village_lots, lone_ruins: p.lone_ruins, cover: p.cover }
}

/// T8 (phase 9): a hollow shallower than this (m) is no hollow: a voxel's rounding, not a pool.
const FOUND_HOLLOW_M: f32 = 0.05;

/// Phase 8 (T7): closes the lots off the built zones: those no road passes within `lot_zone_m` of, those a road
/// comes within `lot_road_m` of (no lot on a road), those water comes within `lot_bank_m` of (no lot on a bank), and
/// those within `lot_run_m` of a crossing's straight run before its bridge or ford.
fn close_lots(lots: &mut super::lots::Lots, p: &Plot, roads: &Roads, b: &BuildCfg, cut: bool) {
    let n = p.n;
    if p.sdr.len() != (n * n) as usize {
        return;
    }
    // the straight runs' clearance, cell by cell
    let mut run = vec![false; (n * n) as usize];
    let rr = b.lot_run_m.max(0.0) as f32;
    let ri = rr.ceil() as i32;
    for s in &roads.spans {
        let Some(l) = roads.lines.get(s.line) else { continue };
        for q in l.pts.iter().take(s.s1.min(l.pts.len().saturating_sub(1)) + 1).skip(s.s0) {
            let (cx, cz) = (q[0].floor() as i32, q[1].floor() as i32);
            for z in (cz - ri).max(0)..=(cz + ri).min(n - 1) {
                for x in (cx - ri).max(0)..=(cx + ri).min(n - 1) {
                    if (x as f32 + 0.5 - q[0]).hypot(z as f32 + 0.5 - q[1]) <= rr {
                        run[(x + n * z) as usize] = true;
                    }
                }
            }
        }
    }
    let (zone, near, bank) = (b.lot_zone_m, b.lot_road_m, b.lot_bank_m);
    let open = |r: &super::lots::Rect| {
        let (mut dr, mut dw, mut on_run) = (u8::MAX, u8::MAX, false);
        for z in r[1].max(0)..r[3].min(n) {
            for x in r[0].max(0)..r[2].min(n) {
                let i = (x + n * z) as usize;
                dr = dr.min(p.sdr[i]);
                dw = dw.min(p.sdw[i]);
                on_run |= run[i];
            }
        }
        f64::from(dr) <= zone && f64::from(dr) > near && f64::from(dw) > bank && !on_run
    };
    lots.close(open);
    // a lot a road cuts is shortened to the largest interior clear of it, its sides `lot_cut_min_m` at least: trimmed
    // from one side or from two that meet, a metre at a time
    let min = b.lot_cut_min_m.round() as i32;
    if cut && min > 0 {
        lots.shorten(|r| {
            let (w, d) = (r[2] - r[0], r[3] - r[1]);
            let mut best: Option<(i32, super::lots::Rect)> = None;
            for tx in 0..=(w - min) {
                for tz in 0..=(d - min) {
                    for (east, north) in [(false, false), (true, false), (false, true), (true, true)] {
                        let q = [
                            if east { r[0] } else { r[0] + tx },
                            if north { r[1] } else { r[1] + tz },
                            if east { r[2] - tx } else { r[2] },
                            if north { r[3] - tz } else { r[3] },
                        ];
                        let area = (q[2] - q[0]) * (q[3] - q[1]);
                        if best.is_none_or(|(a, _)| area > a) && open(&q) {
                            best = Some((area, q));
                        }
                    }
                }
            }
            best.map(|(_, q)| q)
        });
    }
}

/// T4 (road revision, director 6 December 2026): how the roads' classes look: each class's surface, the main road's
/// markings along its axes, and how worn the asphalt is.
pub struct RoadLook<'a> {
    /// A track's beaten earth (ROAD), also where the asphalt broke.
    pub track: u8,
    /// A secondary road's worn asphalt (ASPHALT_WORN).
    pub road: u8,
    /// The main road's asphalt (ASPHALT), as its bridge's deck; also the city's streets.
    pub main: u8,
    /// The main road's dashed centre line (LINE_Y, the bridge's yellow) ...
    pub line_y: u8,
    /// ... and its light edges (LINE_W).
    pub line_w: u8,
    /// The roads' axes: the main ones' markings follow them.
    pub lines: &'a [super::roads::Line],
    /// `road_wear`, 0-1.
    pub wear: f64,
}

impl<'a> RoadLook<'a> {
    /// The classes' materials from the table; an error names one it lacks.
    pub fn resolve(t: &MaterialTable, lines: &'a [super::roads::Line], wear: f64) -> Result<Self, String> {
        let id = |m: &str| t.id_of(m).ok_or_else(|| format!("no material named {m}"));
        Ok(Self { track: id("ROAD")?, road: id("ASPHALT_WORN")?, main: id("ASPHALT")?, line_y: id("LINE_Y")?, line_w: id("LINE_W")?, lines, wear })
    }

    /// The surface of a road cell of mask value `m` (1 a track, 2 a secondary road, 3 the main road) at (x, z): the
    /// class's, worn by `wear` into patches and potholes on the main road, broken stretches on a secondary one.
    fn surface(&self, m: u8, x: i32, z: i32) -> u8 {
        use super::noise::{fbm, hash2};
        let w = self.wear;
        match m {
            3 => {
                if hash2(x, z, 711) < w * 0.04 {
                    self.track
                } else if fbm(f64::from(x) / 3.0, f64::from(z) / 3.0, 712, 2) < 0.25 + w * 0.15 && hash2(x / 3, z / 3, 713) < w {
                    self.road
                } else {
                    self.main
                }
            }
            2 => {
                if fbm(f64::from(x) / 9.0, f64::from(z) / 9.0, 714, 2) < 0.2 + w * 0.35 || hash2(x, z, 715) < w * 0.08 {
                    self.track
                } else {
                    self.road
                }
            }
            _ => self.track,
        }
    }

    /// The diorama's ruined asphalt (M2), voxel by voxel over a cell's surface `s` (a main or a secondary road's): the
    /// repairs in rectangles of the other asphalt, cracks in a dark net, potholes down to the earth with a dark rim,
    /// and the edges crumbling into the verge (`edge_m`, how far the voxel lies from the road's edge), all the more the
    /// more worn the road. `dark` is the cracks' and the rims' material.
    fn ruin(&self, s: u8, xm: f64, zm: f64, edge_m: f64, dark: u8) -> u8 {
        use super::noise::{fbm, hash2};
        if s != self.main && s != self.road {
            return s;
        }
        let w = self.wear;
        let bx = (xm / 1.0).floor() as i32;
        // the verge eating the edge: earth in a ragged band up to 0.8 m in
        if edge_m < 0.8 && fbm(xm / 1.3, zm / 1.3, 741, 2) * 0.8 + edge_m / 0.8 * 0.6 < 0.35 + w * 0.3 {
            return self.track;
        }
        // potholes, one at most in each 4 m block, 0.4-1 m across, earth inside a dark rim
        let (px, pz) = ((xm / 4.0).floor() as i32, (zm / 4.0).floor() as i32);
        if hash2(px, pz, 742) < w * 0.35 {
            let cx = f64::from(px) * 4.0 + 1.0 + 2.0 * hash2(px, pz, 743);
            let cz = f64::from(pz) * 4.0 + 1.0 + 2.0 * hash2(px, pz, 744);
            let r = 0.4 + 0.6 * hash2(px, pz, 745);
            let d = (xm - cx).hypot(zm - cz) * (1.0 + 0.35 * (fbm(xm * 2.0, zm * 2.0, 746, 1) - 0.5));
            if d < r - 0.25 {
                return self.track;
            }
            if d < r {
                return dark;
            }
        }
        // cracks: the ridges of a noise, a few centimetres wide, branching
        let c = fbm(xm / 5.0, zm / 5.0, 747, 3);
        if (c - 0.5).abs() < 0.01 + w * 0.012 {
            return dark;
        }
        // repairs: rectangles of the other asphalt, longer along the road than across
        let (rx, rz) = (bx.div_euclid(3), (zm / 2.0).floor() as i32);
        if hash2(rx, rz, 748) < w * 0.12 {
            return if s == self.main { self.road } else { self.main };
        }
        s
    }
}

/// Writes a plan into the world after its columns: the roads' tops (each class's surface, the main road's markings;
/// [`RoadLook`]), the paved tops (the city's asphalt, or DIRT where it broke), the 1 m cubes, then the structures.
/// Returns the structures' zones.
#[allow(clippy::too_many_arguments)]
pub fn stamp(w: &mut VoxelWorld, plan: &Plan, g: GroundIds, look: &RoadLook, ids: &FineIds, shades: &[Vec<(u8, u8)>], f: i32) -> Result<Vec<Zone>, BrickmapError> {
    let [nx, _, _] = w.dims();
    // the roads: the top of the ground (under a ford's water too) is the class's surface, 1 m cell by cell (js
    // wgColumns)
    let n = (plan.road.len() as f64).sqrt() as i32;
    let road = look.main;
    let top_at = |w: &VoxelWorld, vx: i32, vz: i32| {
        let mut top = i32::from(w.heights()[vx as usize + nx * vz as usize]) - 1;
        while top >= 1 && w.get(vx, top, vz).0 == g.water {
            top -= 1;
        }
        top
    };
    for z in 0..n {
        for x in 0..n {
            let m = plan.road[(x + n * z) as usize];
            if m == 0 {
                continue;
            }
            let s = look.surface(m, x, z);
            // the sides of this cell on the road's edge (a neighbour off the road), for the crumbling verge
            let off = |dx: i32, dz: i32| {
                let (a, b) = (x + dx, z + dz);
                a < 0 || b < 0 || a >= n || b >= n || plan.road[(a + n * b) as usize] == 0
            };
            let (wl, wr, wn, ws) = (off(-1, 0), off(1, 0), off(0, -1), off(0, 1));
            for vz in z * f..(z + 1) * f {
                for vx in x * f..(x + 1) * f {
                    let top = top_at(w, vx, vz);
                    if top >= 1 {
                        let (xm, zm) = ((f64::from(vx) + 0.5) / f64::from(f), (f64::from(vz) + 0.5) / f64::from(f));
                        let (fx, fz) = (xm - f64::from(x), zm - f64::from(z));
                        let mut edge = f64::INFINITY;
                        for (on, d) in [(wl, fx), (wr, 1.0 - fx), (wn, fz), (ws, 1.0 - fz)] {
                            if on {
                                edge = edge.min(d);
                            }
                        }
                        w.set(vx, top, vz, look.ruin(s, xm, zm, edge, g.bed), 0)?;
                    }
                }
            }
        }
    }
    // the main road's markings (T4): the bridge's dashed yellow centre line, 3 m on and 3 off, and a light line a
    // quarter metre in from each edge, fine voxel by fine voxel along its axis, on its own cells and dry
    let ff = f as f32;
    for l in look.lines.iter().filter(|l| l.class == super::roads::MAIN && l.hw > 0.0) {
        let edge = l.hw + 0.5;
        let mut along = 0.0f32;
        // each fine voxel's offset and station from the nearest point of the whole axis, so the lines follow an arc
        // without the steps of its segments (road revision, the photos' wavy edges)
        let mut near: std::collections::HashMap<(i32, i32), (f32, f32)> = std::collections::HashMap::new();
        for k in 0..l.pts.len().saturating_sub(1) {
            let (a, c) = (l.pts[k], l.pts[k + 1]);
            let ab = [c[0] - a[0], c[1] - a[1]];
            let len = ab[0].hypot(ab[1]).max(1e-4);
            let u = [ab[0] / len, ab[1] / len];
            let r = edge + 0.5;
            let (x0, x1) = (((a[0].min(c[0]) - r) * ff).floor() as i32, ((a[0].max(c[0]) + r) * ff).ceil() as i32);
            let (z0, z1) = (((a[1].min(c[1]) - r) * ff).floor() as i32, ((a[1].max(c[1]) + r) * ff).ceil() as i32);
            for vz in z0.max(0)..z1.min(n * f) {
                for vx in x0.max(0)..x1.min(n * f) {
                    let q = [(vx as f32 + 0.5) / ff - a[0], (vz as f32 + 0.5) / ff - a[1]];
                    let t = (q[0] * u[0] + q[1] * u[1]).clamp(0.0, len);
                    let off = (q[0] - u[0] * t).hypot(q[1] - u[1] * t);
                    let e = near.entry((vx, vz)).or_insert((f32::INFINITY, 0.0));
                    if off < e.0 {
                        *e = (off, along + t);
                    }
                }
            }
            along += len;
        }
        for ((vx, vz), (off, st)) in near {
            let centre = off < 0.5 / ff && st.rem_euclid(6.0) < 3.0;
            let side = off >= edge - 0.5 && off < edge - 0.5 + 1.0 / ff;
            if (!centre && !side) || plan.road[(vx / f + n * (vz / f)) as usize] == 0 {
                continue;
            }
            // the paint worn off in patches, the more the more worn the road
            if super::noise::hash2(vx / (2 * f), vz / (2 * f), 716) < look.wear * 0.5 {
                continue;
            }
            let top = i32::from(w.heights()[vx as usize + nx * vz as usize]) - 1;
            if top < 1 || w.get(vx, top, vz).0 == g.water {
                continue;
            }
            w.set(vx, top, vz, if centre { look.line_y } else { look.line_w }, 0)?;
        }
    }
    for m in &plan.marks {
        match *m {
            Mark::Top([x, z], pave) => {
                for vz in z * f..(z + 1) * f {
                    for vx in x * f..(x + 1) * f {
                        let top = i32::from(w.heights()[vx as usize + nx * vz as usize]) - 1;
                        if top < 1 || w.get(vx, top, vz).0 == g.water {
                            continue;
                        }
                        w.set(vx, top, vz, if pave == Pave::Asphalt { road } else { look.road }, 0)?;
                    }
                }
            }
            Mark::Cube([x, y, z], m) => w.fill_box([x * f, y * f, z * f], [(x + 1) * f, (y + 1) * f, (z + 1) * f], ids.0[m as usize])?,
            Mark::Paint([vx, vz]) => {
                if vx >= 0 && vz >= 0 && vx < nx as i32 && vz < (n * f) {
                    let top = i32::from(w.heights()[vx as usize + nx * vz as usize]) - 1;
                    if top >= 1 && w.get(vx, top, vz).0 != g.water {
                        w.set(vx, top, vz, look.line_y, 0)?;
                    }
                }
            }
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

#[cfg(test)]
mod tests {
    use super::*;

    /// The diorama's ruined asphalt (M2): a worn main road shows its asphalt broken by repairs, cracks, potholes down to
    /// the earth and a crumbling edge, yet stays a road (most of it asphalt).
    #[test]
    fn a_worn_main_road_is_patched_cracked_and_holed_but_still_asphalt() {
        // Arrange: a main road 8 m wide along x, 60 m of it, its edges at z 0 and 8
        let (track, road, main, dark) = (6u8, 12u8, 11u8, 1u8);
        let look = RoadLook { track, road, main, line_y: 13, line_w: 14, lines: &[], wear: 0.85 };
        let mut count = std::collections::HashMap::new();
        // Act
        for vz in 0..32 {
            for vx in 0..240 {
                let (xm, zm) = ((f64::from(vx) + 0.5) / 4.0, (f64::from(vz) + 0.5) / 4.0);
                let m = look.ruin(main, xm, zm, zm.min(8.0 - zm), dark);
                *count.entry(m).or_insert(0usize) += 1;
            }
        }
        // Assert
        let all = 240 * 32;
        let share = |m: u8| *count.get(&m).unwrap_or(&0) as f64 / f64::from(all);
        assert!(share(main) > 0.5, "asphalt {:.2}", share(main));
        assert!(share(road) > 0.02, "repairs {:.3}", share(road));
        assert!(share(dark) > 0.005, "cracks and rims {:.3}", share(dark));
        assert!(share(track) > 0.02, "potholes and the edge {:.3}", share(track));
    }
}
