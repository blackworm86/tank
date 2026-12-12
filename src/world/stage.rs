//! A stage of the procedural map generator made playable (step G3 of design/piano-generatore-mappe.md): the tactical
//! scheme ([`super::scheme`]) and the ground under it ([`super::ground_plan`]) turned into the game's land, roads,
//! bridges, sites, buildings, trees and cover, then the same voxels as every map ([`super::columns`], the layout's
//! stamp).
//!
//! What it builds (design/regole-mappe.md R5-R8): the ground and the water as G2 made them; each route a road of its
//! class (Strada a main road, Borgo a secondary road, Bosco a track; the links secondary roads) and the bridges the
//! existing bridge rules raise on its crossings; the start (a friendly outpost) at the entry, the way out at the exit,
//! a raider camp on the enemy camp; the hamlets' houses on both sides of their route, the farms' house, barn and silo,
//! the depot's shed, the wreck's carcasses; the woods, the orchards' rows, the hedges and the lone covers.
//!
//! The world is square (a side a multiple of 16 m): a long stage lies in its middle, meadow on both sides.

use std::time::Instant;

use bevy::math::Vec2;

use super::{
    MapLand, VoxelMap,
    brickmap::VoxelWorld,
    bridges, columns,
    damage::DamageProps,
    fine::{self, fm},
    geography::MapPick,
    gis::tree_cells,
    ground_plan::{self, Ground},
    house::{self, House, Lived, Roof},
    kit::{self, Made},
    layout::{self, Plan},
    materials::{GroundIds, MaterialTable},
    noise::hash2,
    plot::{Plot, Prop, PropKind, Site, SiteKind},
    relief::{self, Relief},
    roads::{self, Line, Roads, Span},
    scheme::{self, Crossing, PoiKind, RouteKind, Scheme, SchemeCfg, ZoneKind},
};
use crate::config::GameConfig;

/// A stage ready to be built: its scheme and its ground, and where they lie in the square world.
#[derive(Clone, Debug)]
pub struct Stage {
    pub scheme: Scheme,
    pub ground: Ground,
    /// The world's side, metres.
    pub side: usize,
    /// The stage's corner in the world, metres (the scheme's x across, its y along the world's z).
    pub off: Vec2,
    /// Rv2: how worn its roads are, 0-1.
    pub wear: f64,
}

/// The stage of `seed` for the biome `c`: its scheme and ground drawn until every measure passes (the last draft if
/// none does, as the atlas shows it).
pub fn plan(c: &SchemeCfg, seed: u64) -> Stage {
    let (scheme, ground) = match ground_plan::stage_pair(c, seed) {
        Ok(p) => p,
        Err((s, g, _)) => (s, g),
    };
    // Rv1: the scheme fills the square world (its side a multiple of 16 m)
    let side = ((scheme.w.max(scheme.l) / 16.0).ceil() as usize * 16).clamp(192, 992);
    let off = Vec2::ZERO;
    Stage { scheme, ground, side, off, wear: f64::from(c.routes.wear) }
}

/// The world's resource for a run on a stage (`--tappa`).
#[derive(bevy::prelude::Resource, Clone, Debug)]
pub struct StageMap(pub std::sync::Arc<Stage>);

/// Makes the map of a stage: `stage(k)` as stage `k` of [`super::GEN_STAGES`] begins.
pub fn generate(cfg: &GameConfig, st: &Stage, seed: u32, stage: &mut dyn FnMut(usize)) -> Result<(VoxelMap, MapLand), String> {
    let t0 = Instant::now();
    stage(0);
    let n = st.side;
    let mut materials = MaterialTable::new(&cfg.material)?;
    let ids = GroundIds::resolve(&materials)?;
    let mut rc = cfg.relief.clone();
    rc.map_size_m = n as u32;
    let pick = MapPick { size_m: Some(n as u32), ..MapPick::test() };
    let mut land: Relief = relief::generate_with(&rc, seed, &pick, &cfg.map);
    if land.n != n {
        return Err(format!("il rilievo ha {} celle, la tappa {n}", land.n));
    }
    ground_to_land(st, &mut land, cfg.gis.base_m as f32);
    let wl = (cfg.gis.base_m - 1.0).min(cfg.relief.water_level_m);
    stage(1);
    let roads = roads_of(st, &land, &cfg.build);
    stage(2);
    stage(3);
    let dims = cfg.world.dims(n as u32);
    let fine_f = (1.0 / cfg.world.voxel_m).round() as i32;
    let vh = dims[1] as i32 / fine_f;
    let mut roads = roads;
    let plan = plan_stage(&mut land, cfg, seed, st, &mut roads, vh, fine_f, wl.round() as i32);
    if plan.road.len() == roads.mask.len() {
        roads.mask.clone_from(&plan.road);
    }
    let fine_ids = fine::FineIds::resolve(&materials)?;
    let shades = layout::shades(&mut materials, &plan, &fine_ids)?;
    stage(4);
    // the temperate countryside wears the green biome's grass, water and sky until it has a biome of its own
    let green = cfg.map.biome.iter().find(|b| b.id == "forest").cloned();
    let bground = match &green {
        Some(b) => {
            let bg = super::biome::tint(&mut materials, ids, b)?;
            // the countryside is meadow: the bare soil and sand between the grass patches a drier green
            let grass = materials.get(bg.grass).map_or(0, |d| d.color);
            for (id, k) in [(ids.dirt, 0.72), (ids.sand, 0.6)] {
                let c = materials.get(id).map_or(0, |d| d.color);
                materials.set_color(id, super::biome::mix(c, grass, k));
            }
            Some(bg)
        }
        None => None,
    };
    land.spec.biome = green;
    // the countryside's hills are earth to their tops: no rock by height (the old maps' mountains began at 17 m, and
    // a 12 m hill on an escarpment's raised side reaches that); steep faces still show rock
    let mut cols = cfg.columns.clone();
    cols.rock_above_m = f32::INFINITY;
    let mut world: VoxelWorld = columns::build(&land, &cols, ids, dims, cfg.world.voxel_m, cfg.world.brick_capacity, bground).map_err(|e| e.to_string())?;
    world.set_kinds(materials.kinds(ids.water));
    stage(5);
    let look = layout::RoadLook::resolve(&materials, &roads.lines, st.wear)?;
    let zones = layout::stamp(&mut world, &plan, ids, &look, &fine_ids, &shades, fine_f).map_err(|e| e.to_string())?;
    stage(6);
    world.settle();
    world.rebuild();
    world.fit_capacity(cfg.world.brick_margin, cfg.world.brick_margin_min);
    world.set_tracking(true);
    let props_model = DamageProps::new(&materials);
    let map = VoxelMap { world, voxel_m: cfg.world.voxel_m, materials, ids, props: props_model, zones, missing: Vec::new(), seed, gen_ms: t0.elapsed().as_secs_f64() * 1000.0 };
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
        bridges: plan.bridges,
        lots: None,
        founds: plan.founds,
        found_hollows: plan.hollows,
        ruin_events: plan.ruin_events,
        village_lots: Vec::new(),
        lone_ruins: Vec::new(),
        cover: plan.cover,
    };
    Ok((map, out))
}

/// The ground and the water of the stage on the land's 1 m cells, the lowest at `base_m`; off the stage the ground
/// goes on from its edge.
fn ground_to_land(st: &Stage, land: &mut Relief, base_m: f32) {
    let n = st.side;
    let g = &st.ground;
    let lo = g.z.iter().copied().fold(f32::INFINITY, f32::min);
    let lift = base_m - lo;
    land.hf = vec![0.0; n * n];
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
    for z in 0..n {
        for x in 0..n {
            let i = x + n * z;
            let p = Vec2::new(x as f32 + 0.5, z as f32 + 0.5) - st.off;
            land.hf[i] = g.at(p) + lift;
            // off the stage the land and its water go on from its edge: the river runs to the map's side
            let cx = ((p.x / g.cell).round().max(0.0) as usize).min(g.nx - 1);
            let cz = ((p.y / g.cell).round().max(0.0) as usize).min(g.ny - 1);
            let w = g.water[cz * g.nx + cx];
            if w.is_finite() && w > g.at(p) + 0.05 {
                land.wt[i] = w + lift;
                land.wriv[i] = 1;
            }
        }
    }
}

/// The road classes of the routes (R5): the Strada a main road, the Borgo a secondary road, the Bosco a track.
fn class_of(k: RouteKind) -> u32 {
    match k {
        RouteKind::Strada => roads::MAIN,
        RouteKind::Borgo => roads::ROAD,
        RouteKind::Bosco => roads::TRACK,
    }
}

/// The stage's roads as the game's: the mask the ground's roadways are, a line per route and link with its class and
/// its profile, and a crossing for each bridge, for the bridge rules to raise.
fn roads_of(st: &Stage, land: &Relief, b: &super::plot::BuildCfg) -> Roads {
    let n = st.side;
    let g = &st.ground;
    let mut mask = vec![0u8; n * n];
    for z in 0..n {
        for x in 0..n {
            let p = Vec2::new(x as f32 + 0.5, z as f32 + 0.5) - st.off;
            let (cx, cz) = ((p.x / g.cell).round(), (p.y / g.cell).round());
            if cx >= 0.0 && cz >= 0.0 && (cx as usize) < g.nx && (cz as usize) < g.ny && g.kind[cz as usize * g.nx + cx as usize] == 1 {
                mask[x + n * z] = 1;
            }
        }
    }
    let mut lines = Vec::new();
    let mut spans = Vec::new();
    let wet = |q: Vec2| {
        let (x, z) = (q.x.floor() as i32, q.y.floor() as i32);
        x >= 0 && z >= 0 && (x as usize) < n && (z as usize) < n && land.wt[x as usize + n * z as usize] >= 0.0
    };
    let mut add = |pts: Vec<Vec2>, class: u32, trunk: bool, crossings: Vec<Vec<f32>>, step: f32| {
        let li = lines.len();
        // the carriageway's half width less half a cell (`Line::hw`) from its class's whole width
        let hw = (match class {
            roads::MAIN => b.road_w_main,
            roads::ROAD => b.road_w_road,
            _ => b.road_w_track,
        } as f32
            / 2.0
            - 0.5)
            .max(0.5);
        let grade = match class {
            roads::MAIN => b.road_grade_main,
            roads::ROAD => b.road_grade_road,
            _ => b.road_grade_track,
        } as f32;
        let h: Vec<f32> = pts.iter().map(|p| land.hf[(p.x.floor().clamp(0.0, (n - 1) as f32) as usize) + n * (p.y.floor().clamp(0.0, (n - 1) as f32) as usize)]).collect();
        let m = pts.len();
        let mut runs = Vec::new();
        // each group of crossings is one bridge: one alone over its water, two close together (Rv4: round an island)
        // one long span from the first's near bank to the last's far bank
        for group in crossings {
            let (Some(&first), Some(&last)) = (group.first(), group.last()) else { continue };
            let k0 = ((first / step).round() as usize).min(m.saturating_sub(1));
            let k1 = ((last / step).round() as usize).min(m.saturating_sub(1));
            let (mut w0, mut w1) = (k0, k1);
            while w0 > 0 && wet(pts[w0 - 1]) {
                w0 -= 1;
            }
            while w1 + 1 < m && wet(pts[w1 + 1]) {
                w1 += 1;
            }
            let reach = (8.0 / step).ceil() as usize;
            let (s0, s1) = (w0.saturating_sub(reach), (w1 + reach).min(m - 1));
            let dir = (pts[s1] - pts[s0]).normalize_or(Vec2::Y);
            runs.push((w0, w1));
            spans.push(Span { line: li, s0, s1, w0, w1, dir: dir.into(), river: true, bridge: true, water_m: (w1 - w0 + 1) as f32 * step, long: group.len() > 1 });
        }
        lines.push(Line { pts: pts.iter().map(|p| [p.x, p.y]).collect(), h, fixed: vec![f32::NAN; m], class, hw, grade, trunk, join: None, runs });
    };
    let s = &st.scheme;
    for (ri, ro) in s.routes.iter().enumerate() {
        let mut bridges: Vec<f32> = s.water.as_ref().map_or(Vec::new(), |w| w.crossings.iter().filter(|x| x.0 == ri && x.3 == Crossing::Ponte).map(|x| x.2).collect());
        bridges.sort_by(f32::total_cmp);
        // grouped as the ground laid their decks: the crossings under one deck are one bridge
        let mut groups: Vec<Vec<f32>> = Vec::new();
        for b in bridges {
            let deck = g.spans.iter().find(|d| d.0 == ri && b >= d.1 && b <= d.2).map(|d| d.1);
            let same = groups.last().and_then(|gp| gp.last()).is_some_and(|&prev| deck.is_some() && g.spans.iter().any(|d| d.0 == ri && Some(d.1) == deck && prev >= d.1 && prev <= d.2));
            if same {
                groups.last_mut().expect("a group").push(b);
            } else {
                groups.push(vec![b]);
            }
        }
        add(ro.pts.iter().map(|p| *p + st.off).collect(), class_of(ro.kind), ro.kind == RouteKind::Strada, groups, ro.step);
    }
    for t in &s.traverses {
        add(t.pts.iter().map(|p| *p + st.off).collect(), roads::ROAD, false, Vec::new(), 2.0);
    }
    for sp in &s.spurs {
        add(sp.iter().map(|p| (*p + st.off).clamp(Vec2::ZERO, Vec2::splat(n as f32 - 0.5))).collect(), roads::ROAD, false, Vec::new(), 2.0);
    }
    // each road cell takes its road's class (1 a track, 2 a secondary road, 3 the main road), the highest where two meet
    for l in &lines {
        let r = l.hw + 1.0;
        for p in &l.pts {
            let (x0, x1) = ((p[0] - r).floor().max(0.0) as usize, ((p[0] + r).ceil() as usize).min(n - 1));
            let (z0, z1) = ((p[1] - r).floor().max(0.0) as usize, ((p[1] + r).ceil() as usize).min(n - 1));
            for z in z0..=z1 {
                for x in x0..=x1 {
                    let i = x + n * z;
                    if mask[i] != 0 && (x as f32 + 0.5 - p[0]).hypot(z as f32 + 0.5 - p[1]) <= r {
                        mask[i] = mask[i].max(l.class as u8 + 1);
                    }
                }
            }
        }
    }
    let paths: Vec<Vec<[i32; 2]>> = lines.iter().map(Line::cells).collect();
    let main = s.routes.iter().position(|r| r.kind == RouteKind::Strada).map_or_else(|| paths.first().cloned().unwrap_or_default(), |i| paths[i].clone());
    let ford_cells = (0..n * n).filter(|&i| mask[i] != 0 && land.wt[i] > land.hf[i]).count() as u32;
    Roads { mask, paths, main, ford_cells, lines, spans, ..Default::default() }
}

/// The stage's plan: the bridges, the sites, the buildings of the hamlets, farms and points of interest, the trees and
/// the covers.
#[allow(clippy::too_many_arguments)]
fn plan_stage(land: &mut Relief, cfg: &GameConfig, seed: u32, st: &Stage, roads: &mut Roads, vh: i32, f: i32, wl: i32) -> Plan {
    let n = st.side;
    let ni = n as i32;
    let s = &st.scheme;
    let o = st.off;
    // a bridge's carriageway is its road's: the road goes on over the deck at its own width, never narrower or wider
    let mut build = cfg.build.clone();
    (build.bridge_w_main_conc, build.bridge_w_main_steel) = (build.road_w_main, build.road_w_main);
    (build.bridge_w_conc, build.bridge_w_steel, build.bridge_w_wood) = (build.road_w_road, build.road_w_road, build.road_w_road);
    build.bridge_w_track_wood = build.road_w_track;
    let mut p = Plot::new(land, vh, f, wl, build, seed ^ 0x57a6_e000);
    p.road = roads.mask.clone();
    p.settle_maps();
    // the bridges on the crossings the scheme gave a bridge; the others stay the ground's fords
    let (bridges, _) = bridges::build(&mut p, roads);
    // the sites: the start at the entry, the way out at the exit, the raiders' camp on the enemy camp
    let cell = |v: Vec2| (v.x.floor() as i32, v.y.floor() as i32);
    let site = |p: &Plot, kind: SiteKind, at: Vec2| {
        let (x, z) = cell(at);
        let (x, z) = (x.clamp(20, ni - 21), z.clamp(20, ni - 21));
        Site { kind, x, z, cx: f64::from(x), cz: f64::from(z), g: p.land.hf[p.idx(x, z)].round() as i32 }
    };
    let mut sites = vec![site(&p, SiteKind::Start, Vec2::new(s.gate_in, 14.0) + o), site(&p, SiteKind::Exit, Vec2::new(s.gate_out, s.l - 14.0) + o)];
    for poi in s.pois.iter().filter(|q| q.kind == PoiKind::Campo) {
        sites.push(site(&p, SiteKind::Camp, poi.at + o));
    }
    p.sites = sites;
    super::sites::build_all(&mut p, false);
    // the hamlets' houses, the farms
    let mut made = Made::default();
    for ro in &s.routes {
        let half_road = match ro.kind {
            RouteKind::Strada => cfg.build.road_w_main,
            RouteKind::Borgo => cfg.build.road_w_road,
            RouteKind::Bosco => cfg.build.road_w_track,
        } as f32
            / 2.0
            + 1.0;
        for z in &ro.zones {
            match z.kind {
                ZoneKind::Borgo => made.places += hamlet(&mut p, ro, z.s, half_road, o),
                ZoneKind::Fattoria => made.places += u32::from(farm(&mut p, ro, z.s, z.half, half_road, o)),
                _ => {}
            }
        }
    }
    // the points of interest
    for poi in &s.pois {
        let (x, z) = cell(poi.at + o);
        match poi.kind {
            PoiKind::Deposito => {
                let (w, d) = (14, 9);
                let (x0, z0) = (x - w / 2, z - d / 2);
                if free(&p, x0 - 2, z0 - 2, w + 4, d + 4) {
                    let g = p.area_g(x0, z0, w, d);
                    p.level_ground(x0 - 1, z0 - 1, w + 2, d + 2, g, 1);
                    let shed = House { name: "deposito", wall: fm::METAL, roof: Roof::Flat, floors: 2, hall: true, trusses: true, win: false, door_w: 4, door_h: 4.0, face: [0.0, -1.0], ..Default::default() };
                    house::build(&mut p, x0, z0, w, d, g, &shed);
                    kit::container(&mut p, x0, z0 + d + 2, g, true, false);
                    kit::container(&mut p, x0 + 7, z0 + d + 2, g, true, true);
                    made.places += 1;
                }
            }
            PoiKind::Relitto => {
                let g = p.ground(x, z);
                kit::fine_car(&mut p, x - 2, z - 1, g, true, fm::METAL);
                kit::fine_car(&mut p, x + 3, z + 3, g, false, fm::METAL);
                p.wrecks.push([x as f32, z as f32]);
            }
            PoiKind::Campo => {}
        }
    }
    // the woods, the orchards and the hedges as tree cells; the lone covers by their kind
    let mut wood = vec![0u8; n * n];
    let mut orchard: Vec<[i32; 2]> = Vec::new();
    for ro in &s.routes {
        for z in ro.zones.iter().filter(|z| matches!(z.kind, ZoneKind::Bosco | ZoneKind::Frutteto)) {
            let mut sp = z.s.0;
            while sp <= z.s.1 {
                let c = ro.at(sp) + o;
                let d = ro.dir(sp);
                let across = Vec2::new(d.y, -d.x);
                let mut t = -z.half;
                while t <= z.half {
                    let q = c + across * t;
                    let (x, zz) = cell(q);
                    if p.in_map(x, zz) {
                        let i = p.idx(x, zz);
                        if z.kind == ZoneKind::Bosco {
                            // the wood's edge frays: fewer trees toward its rim
                            if hash2(x, zz, seed as i32 ^ 0x77) > f64::from((t.abs() / z.half - 0.6).max(0.0) * 2.0) {
                                wood[i] = 1;
                            }
                        } else if ((sp - z.s.0) as i32).rem_euclid(5) == 0 && (t.round() as i32).rem_euclid(6) == 0 && t.abs() > 6.0 {
                            orchard.push([x, zz]);
                        }
                    }
                    t += 1.0;
                }
                sp += 1.0;
            }
        }
        for sc in &ro.screens {
            let (a, b) = (sc.a + o, sc.b + o);
            let len = a.distance(b);
            let mut t = 0.0;
            while t <= len {
                let q = a + (b - a) * (t / len.max(1e-3));
                let (x, zz) = cell(q);
                if p.in_map(x, zz) {
                    let i = p.idx(x, zz);
                    wood[i] = 2;
                }
                t += 2.0;
            }
        }
        for cv in &ro.covers {
            let (x, z) = cell(cv.at + o);
            if !p.in_map(x, z) || p.road[p.idx(x, z)] != 0 || p.bld[p.idx(x, z)] {
                continue;
            }
            let g = p.ground(x, z);
            let along = ro.dir(cv.s).y.abs() > ro.dir(cv.s).x.abs();
            match cv.kind {
                "albero" | "siepe" => orchard.extend([[x, z], [x + 2, z], [x - 2, z]]),
                "muretto" => kit::perim_wall(&mut p, x - 2, z, 5, along, g, fm::CONC),
                "muretto a secco" => kit::perim_wall(&mut p, x - 2, z, 5, along, g, fm::BRICK),
                "relitto" | "macchina agricola" => kit::fine_car(&mut p, x, z, g, !along, fm::METAL),
                "fieno" => {
                    for k in 0..3 {
                        p.props.push(Prop::new(PropKind::Hay, f64::from(x + k) + 0.5, f64::from(g), f64::from(z) + 0.5));
                    }
                }
                "rovina" => kit::build_ruin(&mut p, x, z, 6),
                _ => {}
            }
            p.cover.push([x, z]);
        }
    }
    // the trees: off the roads, the buildings, the water and the sites' pads
    let mut keep = vec![0u8; n * n];
    for z in 0..ni {
        for x in 0..ni {
            let i = p.idx(x, z);
            if p.bld[i] || p.road[i] != 0 || p.land.wt[i] >= 0.0 {
                keep[i] = 1;
            }
        }
    }
    for st in &p.sites {
        let r = st.pad_r() + 2;
        for z in (st.z - r).max(0)..(st.z + r).min(ni) {
            for x in (st.x - r).max(0)..(st.x + r).min(ni) {
                if (st.x - x).pow(2) + (st.z - z).pow(2) < r * r {
                    keep[x as usize + n * z as usize] = 1;
                }
            }
        }
    }
    let woods: Vec<u8> = wood.iter().map(|&w| u8::from(w == 1)).collect();
    let hedges: Vec<u8> = wood.iter().map(|&w| u8::from(w == 2)).collect();
    let mut trees = tree_cells(&woods, &keep, n, 0.12, seed as i32 ^ 0x5a5a);
    trees.extend(tree_cells(&hedges, &keep, n, 0.8, seed as i32 ^ 0x5a5b));
    trees.extend(orchard.into_iter().filter(|c| c[0] > 1 && c[1] > 1 && c[0] < ni - 2 && c[1] < ni - 2 && keep[c[0] as usize + n * c[1] as usize] == 0));
    Plan {
        sites: p.sites.clone(),
        buildings: p.buildings.clone(),
        made,
        structs: std::mem::take(&mut p.structs),
        marks: std::mem::take(&mut p.marks),
        road: p.road.clone(),
        trees,
        bushes: Vec::new(),
        props: std::mem::take(&mut p.props),
        wires: std::mem::take(&mut p.wires),
        first_wall: None,
        wrecks: std::mem::take(&mut p.wrecks),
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
}

/// Whether the rectangle is on the map and clear of roads, water and buildings.
fn free(p: &Plot, x0: i32, z0: i32, w: i32, d: i32) -> bool {
    (z0..z0 + d).all(|z| {
        (x0..x0 + w).all(|x| {
            p.in_map(x, z) && {
                let i = p.idx(x, z);
                p.road[i] == 0 && !p.bld[i] && p.land.wt[i] < 0.0
            }
        })
    })
}

/// A hamlet's houses on both sides of its route over `span`, set back from the roadway, facing it (R6.1: 1 to 3
/// storeys, plaster or brick, a pitched roof). How many stood.
fn hamlet(p: &mut Plot, ro: &scheme::Route, span: (f32, f32), half_road: f32, o: Vec2) -> u32 {
    let mut built = 0;
    for side in [-1.0f32, 1.0] {
        let mut sp = span.0 + 4.0;
        while sp < span.1 - 6.0 {
            let along_len = 8 + (p.r() * 4.0) as i32;
            let depth = 7 + (p.r() * 3.0) as i32;
            let d = ro.dir(sp + along_len as f32 / 2.0);
            let across = Vec2::new(d.y, -d.x) * side;
            let c = ro.at(sp + along_len as f32 / 2.0) + o + across * (half_road + 2.5 + depth as f32 / 2.0);
            let along_z = d.y.abs() >= d.x.abs();
            let (w, dd) = if along_z { (depth, along_len) } else { (along_len, depth) };
            let (x0, z0) = ((c.x - w as f32 / 2.0).round() as i32, (c.y - dd as f32 / 2.0).round() as i32);
            if free(p, x0 - 1, z0 - 1, w + 2, dd + 2) {
                let g = p.area_g(x0, z0, w, dd);
                p.level_ground(x0 - 1, z0 - 1, w + 2, dd + 2, g, 1);
                let face = if along_z { [f64::from(-side.signum() * d.y.signum()), 0.0] } else { [0.0, f64::from(side.signum() * d.x.signum())] };
                let brick = p.r() < 0.4;
                let floors = 1 + (p.r() * 2.6) as i32;
                let h = House {
                    name: "casa del borgo",
                    wall: if brick { fm::BRICK } else { fm::PLAST },
                    corner: Some(fm::BRICK),
                    roof: Roof::Gable,
                    roof_t: Some(fm::TILE),
                    floors: floors.min(3),
                    chimney: true,
                    lived: Some(Lived::Folk),
                    face: [-face[0], -face[1]],
                    ..Default::default()
                };
                house::build(p, x0, z0, w, dd, g, &h);
                built += 1;
            }
            sp += along_len as f32 + 1.0 + (p.r() * 4.0) as f32;
        }
    }
    built
}

/// A farm beside its route: the house, the barn and the silo round a yard, off the roadway (R6.1).
fn farm(p: &mut Plot, ro: &scheme::Route, span: (f32, f32), half: f32, half_road: f32, o: Vec2) -> bool {
    let sp = (span.0 + span.1) / 2.0;
    let d = ro.dir(sp);
    for side in [1.0f32, -1.0] {
        let across = Vec2::new(d.y, -d.x) * side;
        let c = ro.at(sp) + o + across * (half_road + 4.0 + (half * 0.35).min(14.0));
        let (x, z) = (c.x.round() as i32, c.y.round() as i32);
        if !free(p, x - 10, z - 9, 22, 20) {
            continue;
        }
        let g = p.area_g(x - 9, z - 8, 20, 18);
        p.level_ground(x - 10, z - 9, 22, 20, g, 1);
        let face = [f64::from(-across.x.round()), f64::from(-across.y.round())];
        kit::farmhouse(p, x - 8, z - 7, g, face);
        kit::barn(p, x + 2, z - 8, g, face);
        kit::silo(p, x + 7, z + 5, g);
        return true;
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cfg() -> SchemeCfg {
        toml::from_str(include_str!("../../config/biomes/campagna.toml")).expect("the countryside's file reads")
    }

    #[test]
    fn every_bridge_meets_its_road_without_a_step() {
        let game = crate::config::GameConfig::load(std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/config/game.toml"))).expect("the values file reads");
        let c = cfg();
        let mut seen = 0;
        for seed in 1..=12u64 {
            let st = plan(&c, seed);
            let (_, land) = generate(&game, &st, seed as u32, &mut |_| {}).expect("the stage builds");
            for b in &land.bridges {
                let v = Vec2::from(b.b) - Vec2::from(b.a);
                let u = v.normalize_or(Vec2::Y);
                // just past each end, across the carriageway: no step and no slot between the deck and the road
                for (end, out) in [(Vec2::from(b.a), -u), (Vec2::from(b.b), u)] {
                    for along in [0.25f32, 0.5, 0.75, 1.0, 1.5, 2.0] {
                        for across in [-0.5f32, 0.0, 0.5] {
                            let q = end + out * along + u.perp() * across * (b.half_road - 0.5);
                            let i = q.x as usize + land.land.n * q.y as usize;
                            let step = b.deck_m - land.land.hf[i];
                            assert!(step.abs() <= 0.3, "seed {seed}: the road {step:.2} m under the deck {along} m past its end at {q:?}");
                        }
                    }
                }
                seen += 1;
            }
        }
        assert!(seen > 0, "no bridge in eight stages");
    }

    #[test]
    fn a_stage_lies_inside_its_square_world() {
        let c = cfg();
        for seed in 1..=10 {
            let st = plan(&c, seed);
            assert!(st.side % 16 == 0 && (192..=992).contains(&st.side));
            assert!(st.off.x >= 0.0 && st.off.y >= 0.0);
            assert!(st.off.x + st.scheme.w <= st.side as f32 + 0.5 && st.off.y + st.scheme.l <= st.side as f32 + 0.5, "seed {seed}");
        }
    }
}
