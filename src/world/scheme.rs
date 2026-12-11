//! The tactical scheme of a stage (design/regole-mappe.md R1-R2, step G1 of design/piano-generatore-mappe.md): the
//! game's plan drawn in 2D before any ground is built. The routes from the entry to the exit, each with its character
//! (Strada, Borgo, Bosco); the dense and open zones along them, with the lone covers and the screens in the open; the
//! links between the routes; the points of interest and their accesses; the Horde's defensive posts; the hills, each
//! with a purpose; the watercourse and where each route crosses it.
//!
//! [`generate`] draws a scheme from a seed and keeps it only if every measure of [`measure`] passes (R0.2); the
//! measures are the rules' thresholds, read from the biome's file ([`SchemeCfg`], `config/biomes/<biome>.toml`).
//! Pure: no world, no engine; the atlas (src/world/atlas.rs) draws the schemes for the director.
//!
//! Coordinates: metres, x across the stage (0..`w`), y along the travel (0 at the entry, `l` at the exit).

use bevy::math::Vec2;
use serde::Deserialize;

/// The rules of one biome's scheme (R0.4: a biome is a data file).
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SchemeCfg {
    /// The biome's name, for the atlas.
    pub name: String,
    /// R0.2: a scheme that fails a measure is drawn again, at most this often.
    pub tries: u32,
    /// R1: the stage's shape.
    pub shape: ShapeCfg,
    /// R2.1: the routes.
    pub routes: RoutesCfg,
    /// R2.2: the zones along them.
    pub zones: ZonesCfg,
    /// R2.3: the points of interest.
    pub pois: PoisCfg,
    /// R2.4: the Horde's posts.
    pub horde: HordeCfg,
    /// R2.5: the hills.
    pub hills: HillsCfg,
    /// R2.6: the watercourse.
    pub water: WaterCfg,
    /// Rv3: the escarpments and the ridge.
    pub scarps: ScarpsCfg,
    /// R9: the measures' thresholds.
    pub limits: Limits,
    /// R3-R4: the ground under the scheme (step G2).
    pub relief: super::ground_plan::ReliefCfg,
}

/// R1, see `config/biomes/campagna.toml`.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShapeCfg {
    pub square_p: f32,
    pub square_m: [f32; 2],
    pub long_w_m: [f32; 2],
    pub long_l_m: [f32; 2],
    pub gate_m: f32,
    pub step_m: f32,
}

/// R2.1, see `config/biomes/campagna.toml`.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RoutesCfg {
    pub three_p: f32,
    /// Rv2: the sideways shifts of a route (a 45° leg or a 90° elbow), the Strada at most one.
    pub legs: [u32; 2],
    /// How far a shift moves the route across, metres.
    pub leg_m: [f32; 2],
    /// The chance a shift is a 90° elbow rather than a 45° leg (not on the Strada).
    pub turn90_p: f32,
    /// The bends' radii: main road, secondary road, track.
    pub arc_m: [f32; 3],
    /// The chance of a side road from an outer route to the side edge.
    pub spur_p: f32,
    /// Rv2: how worn the roads are, 0-1 (patches, potholes, broken stretches, faded markings).
    pub wear: f32,
    pub edge_m: f32,
    pub traverses: [u32; 2],
    pub traverse_at: [f32; 2],
    pub sample_m: f32,
    pub dense: DenseShare,
}

/// The dense share of each route's length, by its character.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DenseShare {
    pub strada: f32,
    pub borgo: f32,
    pub bosco: f32,
}

/// R2.2, see `config/biomes/campagna.toml`.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ZonesCfg {
    pub dense_m: [f32; 2],
    pub open_m: [f32; 2],
    pub dense_half_m: [f32; 2],
    pub open_half_m: [f32; 2],
    pub borgo_half_m: [f32; 2],
    pub cover_gap_m: [f32; 2],
    pub cover_off_m: [f32; 2],
    pub screen_over_m: f32,
}

/// R2.3 and R7, see `config/biomes/campagna.toml`.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PoisCfg {
    pub count: [u32; 2],
    pub relitto_off_m: [f32; 2],
    pub deposito_off_m: [f32; 2],
    pub campo_off_m: [f32; 2],
    pub access_along_m: f32,
}

/// R2.4, see `config/biomes/campagna.toml`.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HordeCfg {
    pub off_m: [f32; 2],
    pub into_m: [f32; 2],
}

/// R2.5, see `config/biomes/campagna.toml`.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HillsCfg {
    /// The chance of 0, 1, 2, ... hills.
    pub count_p: Vec<f32>,
    pub radius_m: [f32; 2],
    pub height_m: [f32; 2],
    pub off_m: [f32; 2],
}

/// R2.6 and R4, see `config/biomes/campagna.toml`.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WaterCfg {
    pub at: [f32; 2],
    pub canal_tilt_deg: f32,
    pub borgo_ponte_p: f32,
    pub fiume_m: [f32; 2],
    pub ruscello_m: [f32; 2],
    pub canale_m: [f32; 2],
    /// Rv4 (second revision): the valley's axis tilts at most this across the stage ...
    pub tilt_deg: f32,
    /// ... and bows this far either side;
    pub valley_sway_m: [f32; 2],
    /// the meander belt is at most this share of the stage's length either side of it;
    pub belt_max: f32,
    /// the width swells and narrows by this share;
    pub wid_var: f32,
    /// the flood plain reaches this far past the belt, this high over the water;
    pub plain_margin_m: f32,
    pub plain_h_m: [f32; 2],
    /// the chance of a chute across a bend's neck (an island), the bend's length along the channel;
    pub branch_p: f32,
    pub branch_len_m: [f32; 2],
    /// at most this many oxbows are left of the bends cut off.
    pub oxbows: u32,
    /// Rv4 (second revision): how a river's or a stream's course grows.
    pub meander: super::meander::MeanderCfg,
    pub p: WaterP,
}

/// Rv3: the escarpments and the ridge, see `config/biomes/campagna.toml`.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ScarpsCfg {
    pub count: [u32; 2],
    pub h_m: [f32; 2],
    pub wiggle_m: [f32; 2],
    pub bend_m: [f32; 2],
    pub gaps: [u32; 2],
    pub gap_w_m: [f32; 2],
    pub ridge_p: f32,
    pub ridge_h_m: [f32; 2],
    pub ridge_w_m: [f32; 2],
    pub corridor_h_m: [f32; 2],
    pub clear_borgo_m: f32,
    pub clear_water_m: f32,
}

/// The chance of each kind of water.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WaterP {
    pub fiume: f32,
    pub ruscello: f32,
    pub canale: f32,
    pub nessuna: f32,
}

/// R9: the thresholds, see `config/biomes/campagna.toml`.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Limits {
    pub route_gap_m: f32,
    pub bare_m: f32,
    pub cover_reach_m: f32,
    pub dense_share: [f32; 2],
    pub sight_m: f32,
    pub sight_skip_m: f32,
    pub sight_corridor_m: f32,
    pub poi_count: [u32; 2],
    pub poi_route_m: f32,
    pub poi_access: u32,
    pub access_turn_deg: f32,
    pub poi_apart_m: f32,
    pub hills_max: u32,
    pub hill_h_m: [f32; 2],
    pub crossing_clear_m: f32,
    pub watch_m: f32,
    /// Rv3: the least passages an escarpment has.
    pub scarp_passes: u32,
}

/// A route's character (R2.1).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RouteKind {
    /// Open and fast, the tank's ground: the main road.
    Strada,
    /// Dense and slow, the infantry's ground: a secondary road through a hamlet and a farm.
    Borgo,
    /// Hidden, by the water at times: a track between woods and hedges.
    Bosco,
}

impl RouteKind {
    /// Its name on the atlas.
    pub fn name(self) -> &'static str {
        match self {
            RouteKind::Strada => "Strada",
            RouteKind::Borgo => "Borgo",
            RouteKind::Bosco => "Bosco",
        }
    }
}

/// What a zone is (R6.1, R6.2).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ZoneKind {
    Borgo,
    Fattoria,
    Bosco,
    Frutteto,
    Campi,
    Prati,
    BordoStrada,
}

impl ZoneKind {
    /// Dense (cover every few metres, the view stops) or open.
    pub fn dense(self) -> bool {
        matches!(self, ZoneKind::Borgo | ZoneKind::Fattoria | ZoneKind::Bosco | ZoneKind::Frutteto)
    }

    /// Its name on the atlas.
    pub fn name(self) -> &'static str {
        match self {
            ZoneKind::Borgo => "borgo",
            ZoneKind::Fattoria => "fattoria",
            ZoneKind::Bosco => "bosco",
            ZoneKind::Frutteto => "frutteto",
            ZoneKind::Campi => "campi",
            ZoneKind::Prati => "prati",
            ZoneKind::BordoStrada => "bordo strada",
        }
    }
}

/// A zone along a route: from `s.0` to `s.1` metres along it, reaching `half` metres either side.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Zone {
    pub kind: ZoneKind,
    pub s: (f32, f32),
    pub half: f32,
}

/// A lone cover in the open (a tree, a hedge, hay, a wreck, a low wall, a ruin, a crater).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cover {
    pub at: Vec2,
    /// Where it stands along its route, metres.
    pub s: f32,
    pub kind: &'static str,
}

/// A tall hedge or a row of trees across an open zone: it stops the view (R6.3) and gives light cover.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Screen {
    pub a: Vec2,
    pub b: Vec2,
    /// Where it crosses its route, metres along it.
    pub s: f32,
}

/// A route from the entry to the exit.
#[derive(Clone, Debug, PartialEq)]
pub struct Route {
    pub kind: RouteKind,
    /// Its line, a point every `step` metres.
    pub pts: Vec<Vec2>,
    pub step: f32,
    pub zones: Vec<Zone>,
    pub covers: Vec<Cover>,
    pub screens: Vec<Screen>,
}

impl Route {
    /// Its length, metres.
    pub fn len(&self) -> f32 {
        (self.pts.len().saturating_sub(1)) as f32 * self.step
    }

    /// True for a route with no line.
    pub fn is_empty(&self) -> bool {
        self.pts.len() < 2
    }

    /// The point `s` metres along it.
    pub fn at(&self, s: f32) -> Vec2 {
        let f = (s / self.step).clamp(0.0, (self.pts.len() - 1) as f32);
        let i = (f.floor() as usize).min(self.pts.len() - 2);
        self.pts[i].lerp(self.pts[i + 1], f - i as f32)
    }

    /// Its direction at `s`.
    pub fn dir(&self, s: f32) -> Vec2 {
        (self.at(s + self.step) - self.at(s - self.step)).normalize_or(Vec2::Y)
    }

    /// The nearest point of its line to `p`: the distance and how far along it is.
    pub fn nearest(&self, p: Vec2) -> (f32, f32) {
        poly_nearest(&self.pts, p, self.step)
    }

    /// The zone at `s`.
    pub fn zone_at(&self, s: f32) -> Option<&Zone> {
        self.zones.iter().find(|z| s >= z.s.0 && s <= z.s.1)
    }
}

/// A link between two neighbouring routes: (route, metres along it) at each end, and its line.
#[derive(Clone, Debug, PartialEq)]
pub struct Traverse {
    pub a: (usize, f32),
    pub b: (usize, f32),
    pub pts: Vec<Vec2>,
}

/// The kinds of point of interest (R7).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PoiKind {
    Deposito,
    Relitto,
    Campo,
}

impl PoiKind {
    /// Its name on the atlas.
    pub fn name(self) -> &'static str {
        match self {
            PoiKind::Deposito => "deposito",
            PoiKind::Relitto => "relitto",
            PoiKind::Campo => "campo nemico",
        }
    }
}

/// A point of interest: where, off which route, and its accesses (paths from a route to it).
#[derive(Clone, Debug, PartialEq)]
pub struct Poi {
    pub kind: PoiKind,
    pub at: Vec2,
    pub route: usize,
    pub access: Vec<[Vec2; 2]>,
}

/// A Horde defensive post (R2.4): on its route's dense zone, watching the open stretch before it (`watch`, metres
/// along the route).
#[derive(Clone, Debug, PartialEq)]
pub struct Post {
    pub route: usize,
    pub at: Vec2,
    pub watch: (f32, f32),
}

/// What a hill overlooks (R2.5).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Purpose {
    /// A link's junction.
    Crossroad,
    /// An open stretch of a route.
    Open,
    /// A point of interest (by index).
    Poi(usize),
}

/// A hill: centre, radius and height (metres), and its purpose.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hill {
    pub at: Vec2,
    pub r: f32,
    pub h: f32,
    pub purpose: Purpose,
}

/// The kinds of water (R4).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WaterKind {
    Fiume,
    Ruscello,
    Canale,
}

impl WaterKind {
    /// Its name on the atlas.
    pub fn name(self) -> &'static str {
        match self {
            WaterKind::Fiume => "fiume",
            WaterKind::Ruscello => "ruscello",
            WaterKind::Canale => "canale",
        }
    }
}

/// How a route crosses the water (R4).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Crossing {
    Ponte,
    Guado,
}

/// The watercourse, across the stage, and each route's crossing: (route, the point, metres along the route, how).
#[derive(Clone, Debug, PartialEq)]
pub struct Water {
    pub kind: WaterKind,
    /// The mean width, metres.
    pub width: f32,
    pub pts: Vec<Vec2>,
    /// Rv4: the width at each point.
    pub wid: Vec<f32>,
    /// Rv4: a second channel round an island (a chute across a bend's neck), its line and widths.
    pub branch: Option<(Vec<Vec2>, Vec<f32>)>,
    pub crossings: Vec<(usize, Vec2, f32, Crossing)>,
    /// Rv4 (second revision): the valley's axis, the meanders' belt round it ...
    pub axis: Vec<Vec2>,
    /// ... and the flood plain's half width at each of its points (a canal: its own half width; the bluffs wander,
    /// natural ground never runs straight along a map axis) and its height over the water;
    pub plain: Vec<f32>,
    pub plain_h: f32,
    /// the oxbows left of the bends cut off: standing water, their lines and widths.
    pub lakes: Vec<(Vec<Vec2>, Vec<f32>)>,
}

impl Water {
    /// Its channels: the main one, then the branch.
    pub fn channels(&self) -> Vec<(&[Vec2], &[f32])> {
        let mut v: Vec<(&[Vec2], &[f32])> = vec![(&self.pts, &self.wid)];
        if let Some((p, w)) = &self.branch {
            v.push((p, w));
        }
        v
    }

    /// The crossings of a line with every channel.
    pub fn hits(&self, line: &[Vec2]) -> Vec<(Vec2, f32)> {
        self.channels().iter().flat_map(|(p, _)| poly_hits(line, p)).collect()
    }

    /// How far `p` lies past the flood plain's edge (negative inside it).
    pub fn plain_clear(&self, p: Vec2) -> f32 {
        let (d, along) = poly_nearest(&self.axis, p, 4.0);
        d - self.plain[((along / 4.0).round() as usize).min(self.plain.len().saturating_sub(1))]
    }

    /// How far `p` lies from the nearest channel's edge.
    pub fn clear_of(&self, p: Vec2) -> f32 {
        self.channels().iter().map(|(pts, _)| poly_nearest(pts, p, 2.0).0).fold(f32::INFINITY, f32::min) - self.width * 0.5
    }
}

/// Rv3: an escarpment (or, with `band`, a ridge): its line, its height, the side it raises (left of its direction), the
/// gaps where it falls to a natural ramp (metres along it).
#[derive(Clone, Debug, PartialEq)]
pub struct Scarp {
    pub pts: Vec<Vec2>,
    pub h: f32,
    /// A ridge: its width; the band about the line is raised.
    pub band: Option<f32>,
    pub gaps: Vec<f32>,
    /// One of the corridor's flanks (an elongated stage): no passages needed.
    pub flank: bool,
}

/// A stage's tactical scheme.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Scheme {
    pub seed: u64,
    /// Width and length, metres.
    pub w: f32,
    pub l: f32,
    pub square: bool,
    /// The middles of the entry (on y = 0) and of the exit (on y = l), across.
    pub gate_in: f32,
    pub gate_out: f32,
    pub routes: Vec<Route>,
    pub traverses: Vec<Traverse>,
    pub pois: Vec<Poi>,
    pub posts: Vec<Post>,
    pub hills: Vec<Hill>,
    pub water: Option<Water>,
    /// Rv1: an elongated stage's corridor across (from, to); None on a square one.
    pub corridor: Option<(f32, f32)>,
    /// Rv3: the escarpments, the ridge and the corridor's flanks.
    pub scarps: Vec<Scarp>,
    /// Rv2: the side roads from an outer route to the side edge.
    pub spurs: Vec<Vec<Vec2>>,
    /// How many drafts it took.
    pub tries: u32,
}

/// One measure of the scheme's card: its name, the value, the threshold, whether it passes.
#[derive(Clone, Debug, PartialEq)]
pub struct Check {
    pub name: &'static str,
    pub value: String,
    pub limit: String,
    pub ok: bool,
}

/// Draws the scheme of `seed` (R0.2): drafts until every measure passes, at most `tries` times. The failing draft and
/// its card when none passes.
pub fn generate(c: &SchemeCfg, seed: u64) -> Result<Scheme, (Scheme, Vec<Check>)> {
    let mut last: Option<(Scheme, Vec<Check>)> = None;
    for t in 0..c.tries.max(1) {
        let mut rng = Rng::new(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ (u64::from(t) << 48) ^ 0x5bd1_e995);
        let Some(mut s) = draft(c, &mut rng) else { continue };
        s.seed = seed;
        s.tries = t + 1;
        let card = measure(c, &s);
        if card.iter().all(|k| k.ok) {
            return Ok(s);
        }
        last = Some((s, card));
    }
    Err(last.unwrap_or_else(|| {
        let s = Scheme { seed, tries: c.tries, ..Default::default() };
        (s, vec![Check { name: "costruzione", value: "nessuna bozza completa".into(), limit: "una bozza".into(), ok: false }])
    }))
}

// ---------------------------------------------------------------------------------------------------------------
// The draft

fn draft(c: &SchemeCfg, r: &mut Rng) -> Option<Scheme> {
    let mut s = frame(c, r);
    s.water = water(c, r, s.w, s.l);
    lay_routes(c, r, &mut s)?;
    cross(c, r, &mut s)?;
    lay_zones(c, r, &mut s)?;
    lay_traverses(c, r, &mut s)?;
    lay_scarps(c, r, &mut s)?;
    lay_hills(c, r, &mut s);
    lay_pois(c, r, &mut s)?;
    lay_posts(c, r, &mut s)?;
    prune_lakes(&mut s);
    Some(s)
}

/// Rv4: an oxbow no road, link or point of interest may touch: one that does is left silted up (dropped).
fn prune_lakes(s: &mut Scheme) {
    let Some(w) = s.water.as_mut() else { return };
    let lines: Vec<&[Vec2]> = s.routes.iter().map(|r| &r.pts[..]).chain(s.traverses.iter().map(|t| &t.pts[..])).chain(s.spurs.iter().map(|p| &p[..])).collect();
    w.lakes.retain(|(lk, wd)| {
        let half = wd.first().copied().unwrap_or(0.0) * 0.5;
        lk.iter().all(|p| lines.iter().all(|l| poly_nearest(l, *p, 2.0).0 > half + 8.0) && s.pois.iter().all(|q| q.at.distance(*p) > half + 20.0))
    });
}

/// Rv1: the square the stage fills, its side a multiple of 16 m (the world's); an elongated stage is a corridor in it.
fn frame(c: &SchemeCfg, r: &mut Rng) -> Scheme {
    let sh = &c.shape;
    let square = r.chance(sh.square_p);
    let snap = |v: f32| (v / 16.0).round() * 16.0;
    let (side, corridor) = if square {
        (snap(r.range(sh.square_m)), None)
    } else {
        let side = snap(r.range(sh.long_l_m));
        let cw = (r.range(sh.long_w_m) / sh.step_m).round() * sh.step_m;
        let x0 = ((side - cw) * 0.5).floor();
        (side, Some((x0, x0 + cw)))
    };
    Scheme { w: side, l: side, square, corridor, ..Default::default() }
}

/// The span across the routes take: the corridor, or the square less its edges.
fn lanes_span(c: &SchemeCfg, s: &Scheme) -> (f32, f32) {
    s.corridor.map_or((c.routes.edge_m, s.w - c.routes.edge_m), |(a, b)| (a + 14.0, b - 14.0))
}

/// R2.6, Rv4: the watercourse from one side edge to the other, or none: a river or a stream bends in marked loops, its
/// width swells and narrows, and it may split round an island; a canal runs straight.
fn water(c: &SchemeCfg, r: &mut Rng, w: f32, l: f32) -> Option<Water> {
    let p = &c.water.p;
    let sum = (p.fiume + p.ruscello + p.canale + p.nessuna).max(1e-6);
    let k = r.f() * sum;
    let kind = if k < p.fiume {
        WaterKind::Fiume
    } else if k < p.fiume + p.ruscello {
        WaterKind::Ruscello
    } else if k < p.fiume + p.ruscello + p.canale {
        WaterKind::Canale
    } else {
        return None;
    };
    let y0 = l * r.range(c.water.at);
    let width = r.range(match kind {
        WaterKind::Fiume => c.water.fiume_m,
        WaterKind::Ruscello => c.water.ruscello_m,
        WaterKind::Canale => c.water.canale_m,
    });
    if kind == WaterKind::Canale {
        let tilt = r.range([-1.0, 1.0]) * c.water.canal_tilt_deg.to_radians();
        let a = Vec2::new(-4.0, y0 - (w * 0.5 + 4.0) * tilt.tan());
        let b = Vec2::new(w + 4.0, y0 + (w * 0.5 + 4.0) * tilt.tan());
        let pts = resample(&[a, b], 2.0);
        let wid = vec![width; pts.len()];
        return Some(Water { kind, width, axis: pts.clone(), plain: vec![width * 0.5; pts.len()], plain_h: 0.0, pts, wid, branch: None, crossings: Vec::new(), lakes: Vec::new() });
    }
    // Rv4 (second revision): a valley across the stage, tilted and gently bowed; the course grown in it by bank
    // erosion (src/world/meander.rs), its bends kept in a belt that fits the stage
    let wc = &c.water;
    let sway = r.range(wc.valley_sway_m);
    let room = y0.min(l - y0) - 12.0 - width * 0.5 - sway;
    let half = w * 0.5 + 30.0;
    let tilt_max = wc.tilt_deg.to_radians().min((room * 0.5 / half).max(0.0).atan());
    let tilt = r.range([-1.0, 1.0]) * tilt_max;
    let belt = (r.range(wc.meander.belt_w) * width).min(l * wc.belt_max).min(room - half * tilt.abs().tan()).max(width * 1.5);
    let span = half / tilt.cos();
    let ctrl: Vec<Vec2> = (0..=4).map(|k| Vec2::new(-span + span * 0.5 * k as f32, if k == 0 || k == 4 { 0.0 } else { r.range([-1.0, 1.0]) * sway })).collect();
    let axis_local = resample(&catmull(&ctrl, 12), 8.0);
    let course = super::meander::grow(&axis_local, width, belt, r.range(wc.meander.sinuosity), &wc.meander, r.next());
    let (cs, sn) = (tilt.cos(), tilt.sin());
    let mid = Vec2::new(w * 0.5, y0);
    let place = |v: &[Vec2]| -> Vec<Vec2> { v.iter().map(|p| mid + Vec2::new(p.x * cs - p.y * sn, p.x * sn + p.y * cs)).collect() };
    let mut pts = resample(&place(&course.pts), 2.0);
    // which way it flows: either
    if r.chance(0.5) {
        pts.reverse();
    }
    let axis = resample(&place(&axis_local), 4.0);
    // the width swells and narrows irregularly, over some five widths
    let salt = r.next();
    let wid: Vec<f32> = (0..pts.len()).map(|k| width * (1.0 + wc.wid_var * super::meander::noise1(k as f32 * 2.0 / (5.0 * width), salt))).collect();
    let inside = |p: &Vec2| p.x > 6.0 && p.x < w - 6.0 && p.y > 6.0 && p.y < l - 6.0;
    // the oxbows: the latest bends cut off, their ends silted up, clear of the channel
    let mut lakes = Vec::new();
    for o in course.oxbows.iter().rev() {
        if lakes.len() >= wc.oxbows as usize {
            break;
        }
        let line = resample(&place(o), 2.0);
        let cut = line.len() * 15 / 100;
        if line.len() < 12 {
            continue;
        }
        let line = line[cut..line.len() - cut].to_vec();
        if line.iter().all(inside) && line.iter().all(|p| poly_nearest(&pts, *p, 2.0).0 > width * 1.5) {
            let n = line.len();
            lakes.push((line, vec![width * 0.8; n]));
        }
    }
    let branch = if r.chance(wc.branch_p) { chute(&pts, width, wc.branch_len_m, r, &inside) } else { None };
    let (base, salt) = (belt + width * 0.5 + wc.plain_margin_m, r.next());
    let plain = (0..axis.len()).map(|k| base + wc.plain_margin_m * 1.5 * super::meander::noise1(k as f32 * 4.0 / 45.0, salt)).collect();
    Some(Water { kind, width, pts, wid, branch, crossings: Vec::new(), axis, plain, plain_h: r.range(wc.plain_h_m), lakes })
}

/// Rv4: an island: a chute across the neck of a bend `len` metres long (along the channel), bowing a little toward the
/// bend's apex, clear of the channel but where it leaves and rejoins it.
fn chute(pts: &[Vec2], width: f32, len: [f32; 2], r: &mut Rng, inside: &dyn Fn(&Vec2) -> bool) -> Option<(Vec<Vec2>, Vec<f32>)> {
    let n = pts.len();
    for _ in 0..40 {
        let arc = (r.range(len) / 2.0) as usize;
        if arc + 4 >= n {
            return None;
        }
        let i = (r.f() * (n - arc - 1) as f32) as usize;
        let j = i + arc;
        let (a, b) = (pts[i], pts[j]);
        let chord = a.distance(b);
        if !inside(&a) || !inside(&b) || chord < width * 3.0 || chord > arc as f32 * 2.0 * 0.7 || chord < arc as f32 * 2.0 * 0.15 {
            continue;
        }
        let dv = (b - a) / chord;
        let apex = pts[i..=j].iter().copied().max_by(|p, q| (*p - a).perp_dot(dv).abs().total_cmp(&(*q - a).perp_dot(dv).abs()))?;
        let m = (a + b) * 0.5;
        let line = resample(&catmull(&[a, m + (apex - m) * 0.3, b], 12), 2.0);
        let ends = (width * 2.0 / 2.0).ceil() as usize + 1;
        if line.len() <= ends * 2 + 2 {
            continue;
        }
        if line[ends..line.len() - ends].iter().all(|p| poly_nearest(pts, *p, 2.0).0 > width * 1.5) && line.iter().all(inside) {
            let k = line.len();
            return Some((line, vec![width * 0.5; k]));
        }
    }
    None
}

/// Whether a road line crosses the water as a road may (Rv4): the main channel once and a branch at most once, each
/// at 50° or more.
fn crosses_well(w: &Water, line: &[Vec2]) -> bool {
    for (ci, (ch, _)) in w.channels().iter().enumerate() {
        let hits = poly_hits(line, ch);
        if hits.len() != usize::from(ci == 0 || !hits.is_empty()) || hits.len() > 1 {
            return false;
        }
        for (p, k) in hits {
            let ki = (k as usize).min(line.len() - 2);
            let rd = (line[ki + 1] - line[ki]).normalize_or(Vec2::Y);
            let (_, along) = poly_nearest(ch, p, 2.0);
            let ci = ((along / 2.0) as usize).min(ch.len() - 2);
            let cd = (ch[ci + 1] - ch[ci]).normalize_or(Vec2::X);
            if rd.dot(cd).abs() > 50f32.to_radians().cos() {
                return false;
            }
        }
    }
    true
}

/// Rv2: the routes, each a road from the entry edge to the exit edge on its own lane: straight runs along the travel,
/// shifted across by 45° legs or 90° elbows, the corners rounded to its class's radius.
fn lay_routes(c: &SchemeCfg, r: &mut Rng, s: &mut Scheme) -> Option<()> {
    let rc = &c.routes;
    let n = if r.chance(rc.three_p) { 3 } else { 2 };
    let mut kinds = if n == 3 { vec![RouteKind::Strada, RouteKind::Borgo, RouteKind::Bosco] } else { vec![RouteKind::Strada, if r.chance(0.5) { RouteKind::Borgo } else { RouteKind::Bosco }] };
    r.shuffle(&mut kinds);
    let (lo, hi) = lanes_span(c, s);
    let lane = (hi - lo) / n as f32;
    let half_gap = c.limits.route_gap_m * 0.5 + 2.0;
    let l = s.l;
    for (i, kind) in kinds.into_iter().enumerate() {
        let band = (lo + lane * i as f32 + half_gap, lo + lane * (i + 1) as f32 - half_gap);
        let band = if band.1 < band.0 { ((band.0 + band.1) * 0.5, (band.0 + band.1) * 0.5) } else { band };
        // Rv4: a road crosses the river once, square enough for a bridge: a few tries for a lane that does
        let mut found = None;
        for _ in 0..24 {
            let mut x = r.range([band.0, band.1]);
            let mut v = vec![Vec2::new(x, 0.0)];
            let legs = if kind == RouteKind::Strada { r.int([0, 1]) } else { r.int(rc.legs) };
            let mut y_min = 40.0;
            for k in 0..legs {
                let y = (l * (0.15 + 0.7 * (k as f32 + r.f()) / legs.max(1) as f32)).max(y_min);
                let want = (x + r.sign() * r.range(rc.leg_m)).clamp(band.0, band.1);
                let dx = want - x;
                if dx.abs() < 10.0 {
                    continue;
                }
                let elbow = kind != RouteKind::Strada && r.chance(rc.turn90_p);
                let rise = if elbow { 0.0 } else { dx.abs() };
                if y + rise > l - 40.0 {
                    break;
                }
                v.push(Vec2::new(x, y));
                v.push(Vec2::new(want, y + rise));
                x = want;
                y_min = y + rise + 40.0;
            }
            v.push(Vec2::new(x, l));
            let radius = match kind {
                RouteKind::Strada => rc.arc_m[0],
                RouteKind::Borgo => rc.arc_m[1],
                RouteKind::Bosco => rc.arc_m[2],
            };
            let pts = resample(&fillet(&v, radius), rc.sample_m);
            if s.water.as_ref().is_none_or(|w| crosses_well(w, &pts)) {
                found = Some(pts);
                break;
            }
        }
        let pts = found?;
        if kind == RouteKind::Strada {
            s.gate_in = pts[0].x;
            s.gate_out = pts[pts.len() - 1].x;
        }
        s.routes.push(Route { kind, pts, step: rc.sample_m, zones: Vec::new(), covers: Vec::new(), screens: Vec::new() });
    }
    Some(())
}

/// A polyline's corners rounded (Rv2): each vertex becomes a curve tangent to both its sides, as round as `radius`
/// lets it within half of each side.
pub fn fillet(v: &[Vec2], radius: f32) -> Vec<Vec2> {
    if v.len() < 3 {
        return v.to_vec();
    }
    let mut out = vec![v[0]];
    for i in 1..v.len() - 1 {
        let (a, b, c) = (v[i - 1], v[i], v[i + 1]);
        let (u1, u2) = ((b - a).normalize_or(Vec2::Y), (c - b).normalize_or(Vec2::Y));
        let turn = u1.angle_to(u2).abs();
        if turn < 1e-3 {
            out.push(b);
            continue;
        }
        let t = (radius * (turn * 0.5).tan()).min(a.distance(b) * 0.5).min(b.distance(c) * 0.5);
        let (p1, p2) = (b - u1 * t, b + u2 * t);
        for k in 0..=10 {
            let f = k as f32 / 10.0;
            out.push(p1 * (1.0 - f) * (1.0 - f) + b * 2.0 * f * (1.0 - f) + p2 * f * f);
        }
    }
    out.push(v[v.len() - 1]);
    out
}

/// R4, Rv4: where each route crosses each channel of the water, once, and how.
fn cross(c: &SchemeCfg, r: &mut Rng, s: &mut Scheme) -> Option<()> {
    let Some(wat) = s.water.as_mut() else { return Some(()) };
    let chans: Vec<Vec<Vec2>> = wat.channels().iter().map(|(p, _)| p.to_vec()).collect();
    for (i, ro) in s.routes.iter().enumerate() {
        for (ci, ch) in chans.iter().enumerate() {
            let hits = poly_hits(&ro.pts, ch);
            if hits.len() != usize::from(ci == 0 || !hits.is_empty()) {
                return None;
            }
            for (p, k) in hits {
                let how = match (wat.kind, ro.kind) {
                    (WaterKind::Canale, _) | (_, RouteKind::Strada) => Crossing::Ponte,
                    (_, RouteKind::Borgo) => {
                        if r.chance(c.water.borgo_ponte_p) {
                            Crossing::Ponte
                        } else {
                            Crossing::Guado
                        }
                    }
                    (_, RouteKind::Bosco) => Crossing::Guado,
                };
                wat.crossings.push((i, p, k * ro.step, how));
            }
        }
    }
    Some(())
}

/// R2.2: the dense and open zones along each route, the lone covers and the screens in the open.
fn lay_zones(c: &SchemeCfg, r: &mut Rng, s: &mut Scheme) -> Option<()> {
    let z = &c.zones;
    let crossings: Vec<(usize, f32)> = s.water.as_ref().map_or(Vec::new(), |w| w.crossings.iter().map(|x| (x.0, x.2)).collect());
    let l_half = s.l * 0.5;
    for (i, ro) in s.routes.iter_mut().enumerate() {
        let t = match ro.kind {
            RouteKind::Strada => c.routes.dense.strada,
            RouteKind::Borgo => c.routes.dense.borgo,
            RouteKind::Bosco => c.routes.dense.bosco,
        };
        let total = ro.len();
        let mut at = 0.0;
        let mut dense = r.chance(t);
        let mut zones = Vec::new();
        while at < total - 1.0 {
            let (d, o) = if t < 0.5 {
                let o = r.range([(z.open_m[0] + z.open_m[1]) * 0.5, z.open_m[1]]);
                (clampr(o * t / (1.0 - t) * r.range([0.85, 1.15]), z.dense_m), o)
            } else {
                let d = r.range([(z.dense_m[0] + z.dense_m[1]) * 0.5, z.dense_m[1]]);
                (d, clampr(d * (1.0 - t) / t * r.range([0.85, 1.15]), z.open_m))
            };
            let len = if dense { d } else { o };
            let mut end = (at + len).min(total);
            // a last scrap too short to be a zone joins this one, if that keeps it within its kind's length
            let (min_len, max_len) = if dense { (z.dense_m[0], z.dense_m[1]) } else { (z.open_m[0], z.open_m[1]) };
            if total - end < z.dense_m[0].min(z.open_m[0]) && total - at <= max_len + min_len * 0.5 {
                end = total;
            }
            let kind = if dense { dense_kind(ro.kind, r) } else { open_kind(ro.kind, r) };
            let half = r.range(if dense { z.dense_half_m } else { z.open_half_m });
            zones.push(Zone { kind, s: (at, end), half });
            at = end;
            dense = !dense;
        }
        // the Borgo route's hamlet: its dense zone nearest the middle, clear of the crossing
        if ro.kind == RouteKind::Borgo {
            let cross_s: Vec<f32> = crossings.iter().filter(|x| x.0 == i).map(|x| x.1).collect();
            let clear = c.limits.crossing_clear_m;
            let mut cands: Vec<usize> = (0..zones.len()).filter(|&k| zones[k].kind.dense() && !cross_s.iter().any(|&q| q > zones[k].s.0 - clear && q < zones[k].s.1 + clear)).collect();
            cands.sort_by(|&a, &b| {
                let m = |k: usize| ((zones[k].s.0 + zones[k].s.1) * 0.5 - total * 0.5).abs();
                m(a).total_cmp(&m(b))
            });
            let k = *cands.first()?;
            zones[k].kind = ZoneKind::Borgo;
            zones[k].half = r.range(z.borgo_half_m);
        }
        // R2.4: the second half needs a dense zone after an open stretch, for the Horde's post: a long last open zone
        // gives its far end to one
        let needs = |zs: &[Zone], ro: &Route| !zs.windows(2).any(|w| !w[0].kind.dense() && w[1].kind.dense() && w[0].s.1 - w[0].s.0 >= 30.0 && ro.at(w[1].s.0).y >= l_half && w[1].s.0 < total - 10.0);
        if needs(&zones, ro)
            && let Some(last) = zones.last().copied()
            && !last.kind.dense()
            && last.s.1 - last.s.0 >= 70.0
        {
            let cut = last.s.1 - z.dense_m[0];
            if let Some(q) = zones.last_mut() {
                q.s.1 = cut;
            }
            zones.push(Zone { kind: dense_kind(ro.kind, r), s: (cut, last.s.1), half: r.range(z.dense_half_m) });
        }
        ro.zones = zones;
        // in the open, a lone cover every cover_gap along the route, and a screen across a long open zone
        let zs = ro.zones.clone();
        for zn in zs.iter().filter(|q| !q.kind.dense()) {
            let mut prev = zn.s.0;
            let mut p = prev + r.range(z.cover_gap_m);
            while p < zn.s.1 - 2.0 {
                let side = r.sign();
                let at = ro.at(p) + ro.dir(p).perp() * side * r.range(z.cover_off_m);
                ro.covers.push(Cover { at, s: p, kind: cover_kind(zn.kind, r) });
                prev = p;
                p = prev + r.range(z.cover_gap_m);
            }
            // screens across it, evenly, so that no open run between them is longer than screen_over
            let len = zn.s.1 - zn.s.0;
            let cuts = (len / z.screen_over_m).ceil() as usize;
            for k in 1..cuts {
                let m = zn.s.0 + len * k as f32 / cuts as f32;
                let (c0, n) = (ro.at(m), ro.dir(m).perp());
                let reach = zn.half + 20.0;
                ro.screens.push(Screen { a: c0 - n * reach, b: c0 + n * reach, s: m });
            }
        }
    }
    // R7: every stage has a farm for the depot; if none came, the Strada's dense zone nearest the middle is one
    if !s.routes.iter().any(|ro| ro.zones.iter().any(|z| matches!(z.kind, ZoneKind::Fattoria | ZoneKind::Borgo))) {
        let ro = s.routes.iter_mut().find(|ro| ro.kind == RouteKind::Strada)?;
        let mid = ro.len() * 0.5;
        let z = ro.zones.iter_mut().filter(|z| z.kind.dense()).min_by(|a, b| ((a.s.0 + a.s.1) * 0.5 - mid).abs().total_cmp(&((b.s.0 + b.s.1) * 0.5 - mid).abs()))?;
        z.kind = ZoneKind::Fattoria;
    }
    Some(())
}

fn dense_kind(route: RouteKind, r: &mut Rng) -> ZoneKind {
    let k = r.f();
    match route {
        RouteKind::Strada => [ZoneKind::Fattoria, ZoneKind::Fattoria, ZoneKind::Frutteto, ZoneKind::Bosco][(k * 4.0) as usize % 4],
        RouteKind::Borgo => [ZoneKind::Fattoria, ZoneKind::Fattoria, ZoneKind::Frutteto][(k * 3.0) as usize % 3],
        RouteKind::Bosco => [ZoneKind::Bosco, ZoneKind::Bosco, ZoneKind::Bosco, ZoneKind::Frutteto][(k * 4.0) as usize % 4],
    }
}

fn open_kind(route: RouteKind, r: &mut Rng) -> ZoneKind {
    let k = r.f();
    match route {
        RouteKind::Strada => {
            if k < 0.4 {
                ZoneKind::BordoStrada
            } else {
                ZoneKind::Campi
            }
        }
        RouteKind::Borgo => {
            if k < 0.6 {
                ZoneKind::Campi
            } else {
                ZoneKind::Prati
            }
        }
        RouteKind::Bosco => {
            if k < 0.7 {
                ZoneKind::Prati
            } else {
                ZoneKind::Campi
            }
        }
    }
}

fn cover_kind(zone: ZoneKind, r: &mut Rng) -> &'static str {
    let k = (r.f() * 3.0) as usize % 3;
    match zone {
        ZoneKind::BordoStrada => ["relitto", "cratere", "muretto"][k],
        ZoneKind::Campi => ["fieno", "siepe", "macchina agricola"][k],
        _ => ["albero", "muretto a secco", "rovina"][k],
    }
}

/// R2.1, Rv2: the links between neighbouring routes, straight across (90° to the travel) about the middle, clear of
/// the water and of the crossings; and now and then a side road from an outer route to the side edge.
fn lay_traverses(c: &SchemeCfg, r: &mut Rng, s: &mut Scheme) -> Option<()> {
    let n = s.routes.len();
    if n < 2 {
        return Some(());
    }
    // neighbours across: the routes ordered by where they run at mid length
    let mut order: Vec<usize> = (0..n).collect();
    order.sort_by(|&a, &b| s.routes[a].at(s.routes[a].len() * 0.5).x.total_cmp(&s.routes[b].at(s.routes[b].len() * 0.5).x));
    let count = r.int(c.routes.traverses);
    let clear = c.limits.crossing_clear_m;
    let dry = |s: &Scheme, pts: &[Vec2]| s.water.as_ref().is_none_or(|w| w.hits(pts).is_empty() && pts.iter().all(|p| w.clear_of(*p) > 4.0) && w.crossings.iter().all(|x| x.1.distance(pts[0]) >= clear && x.1.distance(pts[pts.len() - 1]) >= clear));
    let mut taken: Vec<(usize, f32)> = Vec::new();
    for k in 0..count {
        let pair = if n == 3 { if k == 0 { (r.int([0, 1])) as usize } else { 1 - taken.first().map_or(0, |t| t.0) } } else { 0 };
        let (ia, ib) = (order[pair], order[pair + 1]);
        let mut done = false;
        for _ in 0..12 {
            let y = s.l * r.range(c.routes.traverse_at);
            if taken.iter().any(|t| t.0 == pair && (t.1 - y).abs() < 60.0) {
                continue;
            }
            let sa = s_at_y(&s.routes[ia], y);
            let sb = s_at_y(&s.routes[ib], y);
            let (a, b) = (s.routes[ia].at(sa), s.routes[ib].at(sb));
            // straight across: both ends at the same y (a route on a 45° leg there would skew it)
            if (a.y - b.y).abs() > 1.0 {
                continue;
            }
            let pts = resample(&[a, b], 2.0);
            if !dry(s, &pts) {
                continue;
            }
            s.traverses.push(Traverse { a: (ia, sa), b: (ib, sb), pts });
            taken.push((pair, y));
            done = true;
            break;
        }
        if !done && k == 0 {
            return None;
        }
    }
    // a side road off the outer route of a square stage, to the side edge
    if s.corridor.is_none() && r.chance(c.routes.spur_p) {
        let left = r.chance(0.5);
        let io = if left { order[0] } else { order[n - 1] };
        for _ in 0..8 {
            let y = s.l * r.range([0.25, 0.75]);
            let sa = s_at_y(&s.routes[io], y);
            let a = s.routes[io].at(sa);
            let b = Vec2::new(if left { -2.0 } else { s.w + 2.0 }, a.y);
            let pts = resample(&[a, b], 2.0);
            if dry(s, &pts) && s.traverses.iter().all(|t| (t.pts[0].y - a.y).abs() > 40.0) {
                s.spurs.push(pts);
                break;
            }
        }
    }
    Some(())
}

/// Rv3: 1-3 escarpments across the travel, each raising the side toward the exit by 2-4 m, curving naturally from edge
/// to edge, clear of the hamlets and the water, with 0-2 gaps away from the roads; sometimes a ridge; on an elongated
/// stage the corridor's two flanks.
fn lay_scarps(c: &SchemeCfg, r: &mut Rng, s: &mut Scheme) -> Option<()> {
    let sc = &c.scarps;
    let natural = |r: &mut Rng, a: Vec2, b: Vec2, wiggle: f32| -> Vec<Vec2> {
        let len = a.distance(b);
        let d = (b - a).normalize_or(Vec2::X);
        let nrm = Vec2::new(-d.y, d.x);
        let mut ctrl = vec![a];
        let mut t = 0.0;
        while t < len {
            t = (t + r.range(sc.bend_m)).min(len);
            let off = if t >= len { 0.0 } else { r.range([-1.0, 1.0]) * wiggle };
            ctrl.push(a + d * t + nrm * off);
        }
        resample(&catmull(&ctrl, 12), 2.0)
    };
    if let Some((x0, x1)) = s.corridor {
        // the flanks: the left one drawn up the travel raises its left (outside), the right one drawn down raises its
        let h = r.range(sc.corridor_h_m);
        let wg = r.range(sc.wiggle_m) * 0.5;
        let left = natural(r, Vec2::new(x0, -8.0), Vec2::new(x0, s.l + 8.0), wg);
        let right = natural(r, Vec2::new(x1, s.l + 8.0), Vec2::new(x1, -8.0), wg);
        for pts in [left, right] {
            // where the water runs out through a flank, the flank opens to its valley
            let gaps = s.water.as_ref().map_or(Vec::new(), |w| w.hits(&pts).iter().map(|(_, k)| k * 2.0).collect());
            s.scarps.push(Scarp { pts, h, band: None, gaps, flank: true });
        }
    }
    let borgo_far = |s: &Scheme, pts: &[Vec2], clear: f32| {
        s.routes.iter().all(|ro| {
            ro.zones.iter().filter(|z| matches!(z.kind, ZoneKind::Borgo | ZoneKind::Fattoria)).all(|z| {
                let mut sp = z.s.0;
                while sp <= z.s.1 {
                    if poly_nearest(pts, ro.at(sp), 2.0).0 < z.half + clear {
                        return false;
                    }
                    sp += 6.0;
                }
                true
            })
        })
    };
    let (xa, xb) = s.corridor.map_or((-10.0, s.w + 10.0), |(a, b)| (a - 6.0, b + 6.0));
    let want = r.int(sc.count);
    let mut ys: Vec<f32> = Vec::new();
    for k in 0..want {
        for _ in 0..12 {
            let y = s.l * (0.18 + 0.64 * (k as f32 + r.f()) / want.max(1) as f32);
            if ys.iter().any(|q| (q - y).abs() < 45.0) {
                continue;
            }
            let (dy, wg) = (r.range([-12.0, 12.0]), r.range(sc.wiggle_m));
            let pts = natural(r, Vec2::new(xa, y), Vec2::new(xb, y + dy), wg);
            let wet_ok = s.water.as_ref().is_none_or(|w| pts.iter().all(|p| w.plain_clear(*p) > sc.clear_water_m));
            if !wet_ok || !borgo_far(s, &pts, sc.clear_borgo_m) {
                continue;
            }
            // the gaps: natural ramps away from where the roads cross
            let roads: Vec<f32> = s.routes.iter().map(|ro| &ro.pts).chain(s.traverses.iter().map(|t| &t.pts)).chain(s.spurs.iter()).flat_map(|line| poly_hits(&pts, line)).map(|(_, k)| k * 2.0).collect();
            let len = (pts.len() - 1) as f32 * 2.0;
            let mut gaps = Vec::new();
            for _ in 0..r.int(sc.gaps) {
                for _ in 0..10 {
                    let g = r.range([20.0, len - 20.0]);
                    if roads.iter().chain(gaps.iter()).all(|q| (q - g).abs() > 30.0) {
                        gaps.push(g);
                        break;
                    }
                }
            }
            s.scarps.push(Scarp { pts, h: r.range(sc.h_m), band: None, gaps, flank: false });
            ys.push(y);
            break;
        }
    }
    if r.chance(sc.ridge_p) {
        for _ in 0..12 {
            let y = s.l * r.range([0.3, 0.7]);
            if ys.iter().any(|q| (q - y).abs() < 50.0) {
                continue;
            }
            let wdt = r.range(sc.ridge_w_m);
            let (dy, wg) = (r.range([-20.0, 20.0]), r.range(sc.wiggle_m));
            let pts = natural(r, Vec2::new(xa, y), Vec2::new(xb, y + dy), wg);
            let wet_ok = s.water.as_ref().is_none_or(|w| pts.iter().all(|p| w.plain_clear(*p) > sc.clear_water_m + wdt * 0.5));
            if !wet_ok || !borgo_far(s, &pts, sc.clear_borgo_m + wdt * 0.5) {
                continue;
            }
            s.scarps.push(Scarp { pts, h: r.range(sc.ridge_h_m), band: Some(wdt), gaps: Vec::new(), flank: false });
            break;
        }
    }
    Some(())
}

/// R2.5: 0-2 hills, each overlooking a junction or an open stretch of the second half.
fn lay_hills(c: &SchemeCfg, r: &mut Rng, s: &mut Scheme) {
    let hc = &c.hills;
    let k = r.f() * hc.count_p.iter().sum::<f32>().max(1e-6);
    let mut acc = 0.0;
    let want = hc.count_p.iter().position(|p| {
        acc += p;
        k < acc
    }).unwrap_or(hc.count_p.len().saturating_sub(1));
    let mut targets: Vec<(Vec2, Purpose)> = s.traverses.iter().flat_map(|t| [t.pts[0], *t.pts.last().unwrap_or(&t.pts[0])]).map(|p| (p, Purpose::Crossroad)).collect();
    for ro in &s.routes {
        for z in ro.zones.iter().filter(|z| !z.kind.dense()) {
            let m = ro.at((z.s.0 + z.s.1) * 0.5);
            if m.y > s.l * 0.5 {
                targets.push((m, Purpose::Open));
            }
        }
    }
    for _ in 0..want {
        for _ in 0..10 {
            if targets.is_empty() {
                return;
            }
            let (t, purpose) = targets[(r.f() * targets.len() as f32) as usize % targets.len()];
            let a = r.f() * std::f32::consts::TAU;
            let at = t + Vec2::new(a.cos(), a.sin()) * r.range(hc.off_m);
            let rad = r.range(hc.radius_m);
            let inside = at.x > 15.0 && at.x < s.w - 15.0 && at.y > 40.0 && at.y < s.l - 40.0;
            let dry = s.water.as_ref().is_none_or(|w| w.plain_clear(at) > rad + 8.0);
            let apart = s.hills.iter().all(|h| h.at.distance(at) > h.r + rad) && s.scarps.iter().all(|sc| poly_nearest(&sc.pts, at, 2.0).0 > rad + 12.0 + sc.band.unwrap_or(0.0) * 0.5);
            let no_borgo = s.routes.iter().all(|ro| ro.zones.iter().filter(|z| z.kind == ZoneKind::Borgo).all(|z| ro.at((z.s.0 + z.s.1) * 0.5).distance(at) > rad + z.half));
            if inside && dry && apart && no_borgo {
                s.hills.push(Hill { at, r: rad, h: r.range(hc.height_m), purpose });
                break;
            }
        }
    }
}

/// R2.3, R7: 3-5 points of interest, one of each kind first, each with two paths from its route.
fn lay_pois(c: &SchemeCfg, r: &mut Rng, s: &mut Scheme) -> Option<()> {
    let pc = &c.pois;
    let count = r.int(pc.count) as usize;
    let mut kinds = vec![PoiKind::Deposito, PoiKind::Relitto, PoiKind::Campo];
    r.shuffle(&mut kinds);
    // the fourth and fifth are a second of two kinds, never three of one
    let mut extra = vec![PoiKind::Deposito, PoiKind::Relitto, PoiKind::Campo];
    r.shuffle(&mut extra);
    kinds.extend(extra.into_iter().take(count.saturating_sub(3)));
    kinds.truncate(count);
    for kind in kinds {
        let mut placed = false;
        for _ in 0..48 {
            let Some((ri, sp, at)) = poi_spot(c, r, s, kind) else { continue };
            let ro = &s.routes[ri];
            let off = ro.nearest(at).0;
            let along = pc.access_along_m.max(off * 0.9);
            let a1 = ro.at((sp - along).max(0.0));
            let a2 = ro.at((sp + along).min(ro.len()));
            let access = vec![[a1, at], [a2, at]];
            let wet = s.water.as_ref().is_some_and(|w| access.iter().any(|p| !w.hits(&[p[0], p[1]]).is_empty()) || w.clear_of(at) < 8.0);
            let on_road = s.routes.iter().any(|q| q.nearest(at).0 < 6.0);
            let apart = s.pois.iter().all(|p| p.at.distance(at) >= c.limits.poi_apart_m);
            let inside = at.x > 8.0 && at.x < s.w - 8.0 && at.y > 30.0 && at.y < s.l - 30.0;
            if wet || on_road || !apart || !inside {
                continue;
            }
            if kind == PoiKind::Campo
                && let Some(h) = s.hills.iter_mut().find(|h| h.at.distance(at) < 1.0)
            {
                h.purpose = Purpose::Poi(s.pois.len());
            }
            s.pois.push(Poi { kind, at, route: ri, access });
            placed = true;
            break;
        }
        if !placed {
            return None;
        }
    }
    Some(())
}

/// Where a point of interest of `kind` could stand: (route, metres along it, the spot).
fn poi_spot(c: &SchemeCfg, r: &mut Rng, s: &Scheme, kind: PoiKind) -> Option<(usize, f32, Vec2)> {
    let pc = &c.pois;
    let side = r.sign();
    let pick = |r: &mut Rng, v: &[(usize, Zone)]| -> Option<(usize, Zone)> { if v.is_empty() { None } else { Some(v[(r.f() * v.len() as f32) as usize % v.len()]) } };
    let all: Vec<(usize, Zone)> = s.routes.iter().enumerate().flat_map(|(i, ro)| ro.zones.iter().map(move |z| (i, *z))).collect();
    match kind {
        PoiKind::Relitto => {
            let open: Vec<_> = all.iter().copied().filter(|(_, z)| !z.kind.dense() && z.s.1 - z.s.0 >= 50.0).collect();
            let (ri, z) = pick(r, &open)?;
            let ro = &s.routes[ri];
            let sp = (z.s.0 + z.s.1) * 0.5 + r.range([-10.0, 10.0]);
            Some((ri, sp, ro.at(sp) + ro.dir(sp).perp() * side * r.range(pc.relitto_off_m)))
        }
        PoiKind::Deposito => {
            let farms: Vec<_> = all.iter().copied().filter(|(_, z)| matches!(z.kind, ZoneKind::Fattoria | ZoneKind::Borgo)).collect();
            let (ri, z) = pick(r, &farms)?;
            let ro = &s.routes[ri];
            let sp = if z.kind == ZoneKind::Borgo { if r.chance(0.5) { z.s.0 + 6.0 } else { z.s.1 - 6.0 } } else { r.range([z.s.0 + 8.0, (z.s.1 - 8.0).max(z.s.0 + 8.0)]) };
            Some((ri, sp, ro.at(sp) + ro.dir(sp).perp() * side * r.range(pc.deposito_off_m)))
        }
        PoiKind::Campo => {
            // on a hill near a route, if there is one, else by a dense zone of the second half
            let hill = s.hills.iter().filter(|h| !matches!(h.purpose, Purpose::Poi(_))).find_map(|h| {
                let (d, sp, ri) = s.routes.iter().enumerate().map(|(i, ro)| (ro.nearest(h.at).0, ro.nearest(h.at).1, i)).min_by(|a, b| a.0.total_cmp(&b.0))?;
                (d <= c.limits.poi_route_m && h.at.y > s.l * 0.45).then_some((ri, sp, h.at))
            });
            if hill.is_some() && r.chance(0.7) {
                return hill;
            }
            let ends: Vec<_> = s
                .routes
                .iter()
                .enumerate()
                .flat_map(|(i, ro)| ro.zones.windows(2).filter(|w| w[0].kind.dense() != w[1].kind.dense()).map(move |w| (i, w[0].s.1)))
                .filter(|&(i, sp)| s.routes[i].at(sp).y > s.l * 0.45)
                .collect();
            if ends.is_empty() {
                return None;
            }
            let (ri, end) = ends[(r.f() * ends.len() as f32) as usize % ends.len()];
            let ro = &s.routes[ri];
            let sp = (end + r.range([-15.0, 15.0])).clamp(0.0, ro.len());
            Some((ri, sp, ro.at(sp) + ro.dir(sp).perp() * side * r.range(pc.campo_off_m)))
        }
    }
}

/// R2.4: one post per route in the second half, in a dense zone facing the open stretch before it.
fn lay_posts(c: &SchemeCfg, r: &mut Rng, s: &mut Scheme) -> Option<()> {
    for (i, ro) in s.routes.iter().enumerate() {
        let cands: Vec<(Zone, Zone)> = ro
            .zones
            .windows(2)
            .filter(|w| !w[0].kind.dense() && w[1].kind.dense() && w[0].s.1 - w[0].s.0 >= 30.0)
            .filter(|w| ro.at(w[1].s.0).y >= s.l * 0.5 && w[1].s.0 < ro.len() - 10.0)
            .map(|w| (w[0], w[1]))
            .collect();
        if cands.is_empty() {
            return None;
        }
        let (open, dense) = cands[(r.f() * cands.len() as f32) as usize % cands.len()];
        let sp = (dense.s.0 + r.range(c.horde.into_m)).min(dense.s.1);
        let at = ro.at(sp) + ro.dir(sp).perp() * r.sign() * r.range(c.horde.off_m);
        s.posts.push(Post { route: i, at, watch: open.s });
    }
    Some(())
}

/// How far along `ro` it first reaches `y`.
fn s_at_y(ro: &Route, y: f32) -> f32 {
    let k = ro.pts.iter().position(|p| p.y >= y).unwrap_or(ro.pts.len() - 1);
    k as f32 * ro.step
}

// ---------------------------------------------------------------------------------------------------------------
// The measures (R9 on the scheme)

/// The scheme's card: every measure of R2 against the biome's thresholds.
pub fn measure(c: &SchemeCfg, s: &Scheme) -> Vec<Check> {
    let lim = &c.limits;
    let mut card = Vec::new();
    let mut add = |name: &'static str, value: String, limit: String, ok: bool| card.push(Check { name, value, limit, ok });
    // R1: the shape
    let sh = &c.shape;
    let within = |v: f32, r: [f32; 2]| v >= r[0] - 0.5 && v <= r[1] + 0.5;
    let snapped = |v: [f32; 2]| [(v[0] / 16.0).round() * 16.0, (v[1] / 16.0).round() * 16.0];
    let cw = s.corridor.map_or(s.w, |(a, b)| b - a);
    let shape_ok = s.w == s.l && s.w % 16.0 == 0.0 && if s.square { within(s.w, snapped(sh.square_m)) } else { within(cw, sh.long_w_m) && within(s.l, snapped(sh.long_l_m)) };
    let what = if s.square { format!("quadrata {:.0} × {:.0} m", s.w, s.l) } else { format!("allungata: corridoio di {cw:.0} m in {:.0} × {:.0} m", s.w, s.l) };
    add("forma", what, "R1, Rv1".into(), shape_ok);
    // R2.1: the routes, apart past the fan
    let n = s.routes.len();
    add("vie", format!("{n} ({})", s.routes.iter().map(|r| r.kind.name()).collect::<Vec<_>>().join(", ")), "2-3".into(), (2..=3).contains(&n));
    let mut gap = f32::INFINITY;
    let band = |ro: &Route| -> Vec<Vec2> { ro.pts.clone() };
    for i in 0..n {
        for j in (i + 1)..n {
            let (a, b) = (band(&s.routes[i]), band(&s.routes[j]));
            for p in &a {
                gap = gap.min(b.iter().map(|q| q.distance(*p)).fold(f32::INFINITY, f32::min));
            }
        }
    }
    add("distanza fra le vie", format!("{gap:.0} m"), format!("≥ {:.0} m", lim.route_gap_m), gap >= lim.route_gap_m);
    // R2.2: no bare stretch, the dense share
    let bare = s.routes.iter().map(|ro| bare_run(ro, lim.cover_reach_m)).fold(0.0, f32::max);
    add("tratto senza riparo", format!("{bare:.0} m"), format!("≤ {:.0} m", lim.bare_m), bare <= lim.bare_m);
    let total: f32 = s.routes.iter().map(Route::len).sum();
    let dense: f32 = s.routes.iter().flat_map(|ro| ro.zones.iter()).filter(|z| z.kind.dense()).map(|z| z.s.1 - z.s.0).sum();
    let share = if total > 0.0 { dense / total } else { 0.0 };
    add("fitto lungo le vie", format!("{:.0}%", share * 100.0), format!("{:.0}-{:.0}%", lim.dense_share[0] * 100.0, lim.dense_share[1] * 100.0), share >= lim.dense_share[0] && share <= lim.dense_share[1]);
    // R6.3 in the scheme: the longest view along a route
    let g = Grid::of(s);
    let sight = s.routes.iter().map(|ro| longest_view(&g, ro, lim)).fold(0.0, f32::max);
    add("vista lungo una via", format!("{sight:.0} m"), format!("≤ {:.0} m, entro {:.0} m dalla via (fra le vie le siepi dei campi arrivano in G3)", lim.sight_m, lim.sight_corridor_m), sight <= lim.sight_m);
    // R2.3: the points of interest
    let np = s.pois.len() as u32;
    add("punti d'interesse", format!("{np} ({})", s.pois.iter().map(|p| p.kind.name()).collect::<Vec<_>>().join(", ")), format!("{}-{}", lim.poi_count[0], lim.poi_count[1]), np >= lim.poi_count[0] && np <= lim.poi_count[1]);
    let far = s.pois.iter().map(|p| route_dist(s, p.at)).fold(0.0, f32::max);
    add("distanza dei punti d'interesse da una via", format!("{far:.0} m"), format!("≤ {:.0} m", lim.poi_route_m), far <= lim.poi_route_m);
    let access = s.pois.iter().map(|p| accesses(s, p, lim.access_turn_deg)).min().unwrap_or(0);
    add("accessi ai punti d'interesse", format!("{access}"), format!("≥ {}", lim.poi_access), access >= lim.poi_access);
    let mut apart = f32::INFINITY;
    for (i, a) in s.pois.iter().enumerate() {
        for b in &s.pois[i + 1..] {
            apart = apart.min(a.at.distance(b.at));
        }
    }
    add("punti d'interesse distanti fra loro", if apart.is_finite() { format!("{apart:.0} m") } else { "—".into() }, format!("≥ {:.0} m", lim.poi_apart_m), apart >= lim.poi_apart_m);
    // R2.5: the hills
    let hills_ok = s.hills.len() as u32 <= lim.hills_max && s.hills.iter().all(|h| h.h >= lim.hill_h_m[0] - 1e-3 && h.h <= lim.hill_h_m[1] + 1e-3);
    let what = s
        .hills
        .iter()
        .map(|h| match h.purpose {
            Purpose::Crossroad => "su un incrocio".to_string(),
            Purpose::Open => "su una zona aperta".to_string(),
            Purpose::Poi(k) => format!("sul {}", s.pois.get(k).map_or("?", |p| p.kind.name())),
        })
        .collect::<Vec<_>>();
    add("alture", if what.is_empty() { "nessuna".into() } else { format!("{} ({})", what.len(), what.join(", ")) }, format!("0-{}, {:.0}-{:.0} m, con uno scopo", lim.hills_max, lim.hill_h_m[0], lim.hill_h_m[1]), hills_ok);
    // R2.6, R4: the water
    match &s.water {
        None => add("acqua", "nessuna".into(), "≤ 1 corso".into(), true),
        Some(w) => {
            let chans = w.channels().len();
            let once = (0..n).all(|i| {
                let hits = w.hits(&s.routes[i].pts).len();
                (1..=chans).contains(&hits) && w.crossings.iter().filter(|x| x.0 == i).count() == hits
            });
            let bridge = w.crossings.iter().any(|x| x.3 == Crossing::Ponte);
            let two = w.kind != WaterKind::Fiume || w.crossings.len() >= 2;
            let clear = lim.crossing_clear_m;
            let junction_clear = s.traverses.iter().all(|t| w.crossings.iter().all(|x| x.1.distance(t.pts[0]) >= clear && x.1.distance(*t.pts.last().unwrap_or(&t.pts[0])) >= clear));
            let borgo_clear = w.crossings.iter().all(|x| s.routes[x.0].zones.iter().filter(|z| z.kind == ZoneKind::Borgo).all(|z| x.2 < z.s.0 - clear || x.2 > z.s.1 + clear));
            let links_dry = s.traverses.iter().all(|t| w.hits(&t.pts).is_empty()) && s.spurs.iter().all(|p| w.hits(p).is_empty());
            let bridges = w.crossings.iter().filter(|x| x.3 == Crossing::Ponte).count();
            add(
                "acqua",
                format!("{} di {:.0} m{}; {} ponti, {} guadi", w.kind.name(), w.width, if w.branch.is_some() { ", con un'isola" } else { "" }, bridges, w.crossings.len() - bridges),
                "ogni via la passa una volta, su ponte o guado; un ponte per ogni scafo; due passaggi su un fiume".into(),
                once && bridge && two && junction_clear && borgo_clear && links_dry,
            );
        }
    }
    // Rv3: the escarpments, each with its passages (the roads through it and its gaps)
    let mut passes = Vec::new();
    for sc in s.scarps.iter().filter(|sc| !sc.flank) {
        let roads = s.routes.iter().map(|ro| &ro.pts).chain(s.traverses.iter().map(|t| &t.pts)).chain(s.spurs.iter()).map(|line| poly_hits(&sc.pts, line).len()).sum::<usize>();
        passes.push(roads + sc.gaps.len());
    }
    let few = passes.iter().copied().min().unwrap_or(usize::MAX);
    let ridges = s.scarps.iter().filter(|sc| sc.band.is_some()).count();
    add(
        "scarpate e crinali",
        if passes.is_empty() { "nessuna".into() } else { format!("{} scarpate, {} crinali; passaggi {:?}", passes.len() - ridges, ridges, passes) },
        format!("≥ {} passaggi ciascuna", lim.scarp_passes),
        few >= lim.scarp_passes as usize,
    );
    // R2.4: the Horde's posts
    let posts_ok = s.posts.len() == n
        && (0..n).all(|i| s.posts.iter().filter(|p| p.route == i).count() == 1)
        && s.posts.iter().all(|p| {
            let ro = &s.routes[p.route];
            let near = (0..=8).map(|k| ro.at(p.watch.0 + (p.watch.1 - p.watch.0) * k as f32 / 8.0).distance(p.at)).fold(f32::INFINITY, f32::min);
            p.at.y >= s.l * 0.5 - 1.0 && near <= lim.watch_m
        });
    add("posizioni dell'Orda", format!("{}", s.posts.len()), format!("una per via, nella seconda metà, a ≤ {:.0} m dalla zona aperta che guarda", lim.watch_m), posts_ok);
    card
}

/// The longest stretch of `ro` without cover (R2.2): its dense zones cover all their length, a lone cover or a screen
/// within `reach` of the route covers its spot; from the entry to the exit.
pub fn bare_run(ro: &Route, reach: f32) -> f32 {
    let mut marks: Vec<(f32, f32)> = ro.zones.iter().filter(|z| z.kind.dense()).map(|z| z.s).collect();
    marks.extend(ro.covers.iter().filter(|c| ro.nearest(c.at).0 <= reach).map(|c| (c.s, c.s)));
    marks.extend(ro.screens.iter().map(|q| (q.s, q.s)));
    marks.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut end = 0.0_f32;
    let mut worst = 0.0_f32;
    for (a, b) in marks {
        if a > end {
            worst = worst.max(a - end);
        }
        end = end.max(b);
    }
    worst.max(ro.len() - end)
}

/// The longest view along `ro` (R6.3): from each point, the farthest point further along it seen in a straight line
/// past no dense zone and no screen.
fn longest_view(g: &Grid, ro: &Route, lim: &Limits) -> f32 {
    longest_view_at(g, ro, lim).0
}

/// [`longest_view`], with where it is seen from and to (metres along the route).
pub fn longest_view_at(g: &Grid, ro: &Route, lim: &Limits) -> (f32, f32, f32) {
    let mut best = (0.0_f32, 0.0, 0.0);
    let step = 4.0;
    let n = (ro.len() / step) as usize;
    for i in 0..=n {
        let p = ro.at(i as f32 * step);
        for j in (i + 1)..=n {
            let q = ro.at(j as f32 * step);
            let d = p.distance(q);
            if d > lim.sight_m + 60.0 {
                break;
            }
            // along the route: the line stays within the corridor (across the fields between the routes the
            // hedgerows of R6.2 stop it, laid in G3)
            let inside = (1..8).all(|k| ro.nearest(p.lerp(q, k as f32 / 8.0)).0 <= lim.sight_corridor_m);
            if d > best.0 && inside && g.sees(p, q, lim.sight_skip_m) {
                best = (d, i as f32 * step, j as f32 * step);
            }
        }
    }
    best
}

/// How far `p` is from the nearest route or link.
pub fn route_dist(s: &Scheme, p: Vec2) -> f32 {
    let a = s.routes.iter().map(|r| r.nearest(p).0).fold(f32::INFINITY, f32::min);
    let b = s.traverses.iter().map(|t| poly_nearest(&t.pts, p, 2.0).0).fold(f32::INFINITY, f32::min);
    a.min(b)
}

/// How many of a point of interest's accesses arrive from distinct directions (at least `turn` degrees apart),
/// leaving out any that crosses the water.
pub fn accesses(s: &Scheme, p: &Poi, turn: f32) -> u32 {
    let ok: Vec<Vec2> = p
        .access
        .iter()
        .filter(|a| s.water.as_ref().is_none_or(|w| w.hits(&[a[0], a[1]]).is_empty()))
        .map(|a| (a[0] - a[1]).normalize_or_zero())
        .collect();
    let mut kept: Vec<Vec2> = Vec::new();
    for d in ok {
        if kept.iter().all(|k| k.angle_to(d).abs().to_degrees() >= turn) {
            kept.push(d);
        }
    }
    kept.len() as u32
}

/// The scheme rasterised at 2 m: where the view stops (dense zones, screens) and where there is cover (those and the
/// lone covers).
pub struct Grid {
    pub cell: f32,
    pub nx: usize,
    pub ny: usize,
    pub block: Vec<bool>,
    pub cover: Vec<bool>,
}

impl Grid {
    /// The scheme's grid.
    pub fn of(s: &Scheme) -> Self {
        let cell = 2.0;
        let (nx, ny) = (((s.w / cell).ceil() as usize).max(1), ((s.l / cell).ceil() as usize).max(1));
        let mut g = Grid { cell, nx, ny, block: vec![false; nx * ny], cover: vec![false; nx * ny] };
        for ro in &s.routes {
            for z in ro.zones.iter().filter(|z| z.kind.dense()) {
                if z.kind == ZoneKind::Borgo {
                    let (a, b) = (ro.at(z.s.0), ro.at(z.s.1));
                    // the hamlet's blocks round the route's own middle, along its chord
                    let (mid, d) = (ro.at((z.s.0 + z.s.1) * 0.5), (b - a).normalize_or(Vec2::Y));
                    let half_len = (z.s.1 - z.s.0) * 0.5;
                    g.fill(|p| {
                        let v = p - mid;
                        v.dot(d).abs() <= half_len && v.dot(d.perp()).abs() <= z.half
                    });
                } else {
                    // rounded at its ends: a zone does not spill along its route into the open ones beside it
                    let mut k = z.s.0;
                    while k <= z.s.1 {
                        let r = z.half.min((k - z.s.0).min(z.s.1 - k) + 4.0);
                        g.disk(ro.at(k), r);
                        k += ro.step;
                    }
                }
            }
            for q in &ro.screens {
                // a hedge is a band 3 m thick: no line of sight slips between its cells
                let n = (q.a.distance(q.b) / 1.0) as usize;
                for k in 0..=n {
                    g.disk(q.a.lerp(q.b, k as f32 / n.max(1) as f32), 1.5);
                }
            }
            for c in &ro.covers {
                g.mark(c.at, false);
            }
        }
        g
    }

    fn idx(&self, p: Vec2) -> Option<usize> {
        let (x, y) = ((p.x / self.cell).floor(), (p.y / self.cell).floor());
        (x >= 0.0 && y >= 0.0 && (x as usize) < self.nx && (y as usize) < self.ny).then(|| y as usize * self.nx + x as usize)
    }

    fn mark(&mut self, p: Vec2, blocks: bool) {
        if let Some(i) = self.idx(p) {
            self.cover[i] = true;
            self.block[i] |= blocks;
        }
    }

    fn disk(&mut self, c: Vec2, r: f32) {
        let k = (r / self.cell).ceil() as i32;
        let (cx, cy) = ((c.x / self.cell).floor() as i32, (c.y / self.cell).floor() as i32);
        for dy in -k..=k {
            for dx in -k..=k {
                let (x, y) = (cx + dx, cy + dy);
                if x < 0 || y < 0 || x as usize >= self.nx || y as usize >= self.ny {
                    continue;
                }
                let p = Vec2::new((x as f32 + 0.5) * self.cell, (y as f32 + 0.5) * self.cell);
                if p.distance(c) <= r {
                    let i = y as usize * self.nx + x as usize;
                    self.block[i] = true;
                    self.cover[i] = true;
                }
            }
        }
    }

    fn fill(&mut self, inside: impl Fn(Vec2) -> bool) {
        for y in 0..self.ny {
            for x in 0..self.nx {
                if inside(Vec2::new((x as f32 + 0.5) * self.cell, (y as f32 + 0.5) * self.cell)) {
                    let i = y * self.nx + x;
                    self.block[i] = true;
                    self.cover[i] = true;
                }
            }
        }
    }

    /// Whether `p` sees `q`: no blocking cell on the line between them, `skip` metres in from each end.
    pub fn sees(&self, p: Vec2, q: Vec2, skip: f32) -> bool {
        let d = p.distance(q);
        let n = d as usize;
        (0..=n).map(|k| k as f32).filter(|&k| k >= skip && k <= d - skip).all(|k| self.idx(p.lerp(q, k / d.max(1e-3))).is_none_or(|i| !self.block[i]))
    }

    /// For every cell, how far the nearest cover is, metres (a chamfer distance).
    pub fn cover_distance(&self) -> Vec<f32> {
        let (nx, ny) = (self.nx, self.ny);
        let mut d: Vec<f32> = self.cover.iter().map(|&c| if c { 0.0 } else { f32::INFINITY }).collect();
        let (a, b) = (self.cell, self.cell * std::f32::consts::SQRT_2);
        for y in 0..ny {
            for x in 0..nx {
                let i = y * nx + x;
                let mut v = d[i];
                if x > 0 {
                    v = v.min(d[i - 1] + a);
                }
                if y > 0 {
                    v = v.min(d[i - nx] + a);
                    if x > 0 {
                        v = v.min(d[i - nx - 1] + b);
                    }
                    if x + 1 < nx {
                        v = v.min(d[i - nx + 1] + b);
                    }
                }
                d[i] = v;
            }
        }
        for y in (0..ny).rev() {
            for x in (0..nx).rev() {
                let i = y * nx + x;
                let mut v = d[i];
                if x + 1 < nx {
                    v = v.min(d[i + 1] + a);
                }
                if y + 1 < ny {
                    v = v.min(d[i + nx] + a);
                    if x + 1 < nx {
                        v = v.min(d[i + nx + 1] + b);
                    }
                    if x > 0 {
                        v = v.min(d[i + nx - 1] + b);
                    }
                }
                d[i] = v;
            }
        }
        d
    }
}

// ---------------------------------------------------------------------------------------------------------------
// Geometry and the draw

/// A Catmull-Rom curve through `ctrl`, `per` points a span.
pub fn catmull(ctrl: &[Vec2], per: usize) -> Vec<Vec2> {
    if ctrl.len() < 2 {
        return ctrl.to_vec();
    }
    let n = ctrl.len();
    let mut out = Vec::with_capacity(n * per);
    for i in 0..n - 1 {
        let p0 = ctrl[i.saturating_sub(1)];
        let (p1, p2) = (ctrl[i], ctrl[i + 1]);
        let p3 = ctrl[(i + 2).min(n - 1)];
        for k in 0..per {
            let t = k as f32 / per as f32;
            let (t2, t3) = (t * t, t * t * t);
            out.push(0.5 * ((2.0 * p1) + (p2 - p0) * t + (2.0 * p0 - 5.0 * p1 + 4.0 * p2 - p3) * t2 + (3.0 * p1 - p0 - 3.0 * p2 + p3) * t3));
        }
    }
    out.push(ctrl[n - 1]);
    out
}

/// The line `poly` again with a point every `step` metres along it.
pub fn resample(poly: &[Vec2], step: f32) -> Vec<Vec2> {
    if poly.len() < 2 {
        return poly.to_vec();
    }
    let mut out = vec![poly[0]];
    let mut need = step;
    for w in poly.windows(2) {
        let (mut a, b) = (w[0], w[1]);
        let mut seg = a.distance(b);
        while seg >= need {
            a = a.lerp(b, need / seg);
            out.push(a);
            seg = a.distance(b);
            need = step;
        }
        need -= seg;
    }
    if out.last().is_some_and(|l| l.distance(poly[poly.len() - 1]) > step * 0.25) {
        out.push(poly[poly.len() - 1]);
    }
    out
}

/// The nearest point of the line `pts` (a point every `step` m) to `p`: the distance and how far along it is.
pub fn poly_nearest(pts: &[Vec2], p: Vec2, step: f32) -> (f32, f32) {
    let mut best = (f32::INFINITY, 0.0);
    for (i, w) in pts.windows(2).enumerate() {
        let (a, b) = (w[0], w[1]);
        let ab = b - a;
        let t = ((p - a).dot(ab) / ab.length_squared().max(1e-9)).clamp(0.0, 1.0);
        let d = p.distance(a + ab * t);
        if d < best.0 {
            best = (d, (i as f32 + t) * step);
        }
    }
    if pts.len() == 1 {
        best = (p.distance(pts[0]), 0.0);
    }
    best
}

/// Where the line `a` crosses the line `b`: each point, and how far along `a` it is in its points (index + fraction).
pub fn poly_hits(a: &[Vec2], b: &[Vec2]) -> Vec<(Vec2, f32)> {
    let mut out = Vec::new();
    for (i, s) in a.windows(2).enumerate() {
        for t in b.windows(2) {
            if let Some((p, u)) = seg_hit(s[0], s[1], t[0], t[1]) {
                // a crossing on a shared point counts once
                if out.last().is_none_or(|l: &(Vec2, f32)| l.0.distance(p) > 0.5) {
                    out.push((p, i as f32 + u));
                }
            }
        }
    }
    out
}

fn seg_hit(a: Vec2, b: Vec2, c: Vec2, d: Vec2) -> Option<(Vec2, f32)> {
    let (r, s) = (b - a, d - c);
    let den = r.perp_dot(s);
    if den.abs() < 1e-9 {
        return None;
    }
    let t = (c - a).perp_dot(s) / den;
    let u = (c - a).perp_dot(r) / den;
    ((0.0..1.0).contains(&t) && (0.0..=1.0).contains(&u)).then(|| (a + r * t, t))
}

fn clampr(v: f32, r: [f32; 2]) -> f32 {
    v.clamp(r[0], r[1])
}

/// The scheme's draw: splitmix64.
struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Self {
        Rng(seed)
    }

    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Uniform in [0, 1).
    fn f(&mut self) -> f32 {
        (self.next() >> 40) as f32 / (1u64 << 24) as f32
    }

    fn range(&mut self, r: [f32; 2]) -> f32 {
        r[0] + (r[1] - r[0]) * self.f()
    }

    fn int(&mut self, r: [u32; 2]) -> u32 {
        r[0] + (self.next() % u64::from(r[1].saturating_sub(r[0]) + 1)) as u32
    }

    fn chance(&mut self, p: f32) -> bool {
        self.f() < p
    }

    fn sign(&mut self) -> f32 {
        if self.chance(0.5) { 1.0 } else { -1.0 }
    }

    fn shuffle<T>(&mut self, v: &mut [T]) {
        for i in (1..v.len()).rev() {
            let j = (self.next() % (i as u64 + 1)) as usize;
            v.swap(i, j);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cfg() -> SchemeCfg {
        toml::from_str(include_str!("../../config/biomes/campagna.toml")).expect("the countryside's scheme file reads")
    }

    #[test]
    fn every_seed_of_fifty_gives_a_scheme_that_passes_every_measure_and_the_stages_vary() {
        let c = cfg();
        let mut seen = (false, false, false, false, [false; 4]);
        for seed in 1..=50 {
            match generate(&c, seed) {
                Ok(s) => {
                    assert!(measure(&c, &s).iter().all(|k| k.ok), "seed {seed}");
                    seen.0 |= s.square;
                    seen.1 |= !s.square;
                    seen.2 |= s.routes.len() == 2;
                    seen.3 |= s.routes.len() == 3;
                    let k = s.water.as_ref().map_or(3, |w| w.kind as usize);
                    seen.4[k] = true;
                }
                Err((_, card)) => panic!("seed {seed}: {:?}", card.iter().filter(|k| !k.ok).collect::<Vec<_>>()),
            }
        }
        assert!(seen.0 && seen.1, "square and elongated stages");
        assert!(seen.2 && seen.3, "two and three routes");
        assert!(seen.4.iter().all(|&b| b), "a river, a stream, a canal and no water: {:?}", seen.4);
    }

    #[test]
    fn the_same_seed_draws_the_same_scheme() {
        let c = cfg();
        assert_eq!(generate(&c, 7).ok(), generate(&c, 7).ok());
        assert_ne!(generate(&c, 7).ok(), generate(&c, 8).ok());
    }

    #[test]
    fn routes_pushed_together_fail_the_distance_measure() {
        let c = cfg();
        let mut s = (1..).find_map(|k| generate(&c, k).ok()).expect("a seed passes");
        // the second route drawn 30 m beside the first
        let first = s.routes[0].pts.clone();
        s.routes[1].pts = first.iter().map(|p| *p + Vec2::X * 30.0).collect();
        let card = measure(&c, &s);
        assert!(!card.iter().find(|k| k.name == "distanza fra le vie").unwrap().ok);
    }

    #[test]
    fn an_open_stretch_stripped_of_its_covers_fails_the_bare_measure() {
        let c = cfg();
        let mut s = (1..).find_map(|k| generate(&c, k).ok()).expect("a seed passes");
        for ro in &mut s.routes {
            ro.covers.clear();
            ro.screens.clear();
        }
        let card = measure(&c, &s);
        assert!(!card.iter().find(|k| k.name == "tratto senza riparo").unwrap().ok);
    }

    #[test]
    fn a_route_crossing_the_water_is_counted_once_and_a_line_beside_it_never() {
        let water = resample(&[Vec2::new(0.0, 50.0), Vec2::new(100.0, 50.0)], 2.0);
        let across = resample(&[Vec2::new(40.0, 0.0), Vec2::new(45.0, 100.0)], 2.0);
        let beside = resample(&[Vec2::new(0.0, 60.0), Vec2::new(100.0, 61.0)], 2.0);
        assert_eq!(poly_hits(&across, &water).len(), 1);
        assert!(poly_hits(&beside, &water).is_empty());
    }

    fn step_failed(c: &SchemeCfg, r: &mut Rng) -> &'static str {
        let mut s = frame(c, r);
        let (w, l) = (s.w, s.l);
        s.water = water(c, r, w, l);
        if lay_routes(c, r, &mut s).is_none() { return "passo: vie"; }
        if cross(c, r, &mut s).is_none() { return "passo: attraversamenti"; }
        if lay_zones(c, r, &mut s).is_none() { return "passo: zone"; }
        if lay_traverses(c, r, &mut s).is_none() { return "passo: traverse"; }
        if lay_scarps(c, r, &mut s).is_none() { return "passo: scarpate"; }
        lay_hills(c, r, &mut s);
        if lay_pois(c, r, &mut s).is_none() { return "passo: punti d'interesse"; }
        if lay_posts(c, r, &mut s).is_none() { return "passo: Orda"; }
        "passo: ?"
    }

    /// The measures that fail most over 300 seeds, draft by draft (`cargo test -- --ignored --nocapture`): what to
    /// tune in the biome's file.
    #[test]
    #[ignore]
    fn which_measures_fail_most() {
        let c = cfg();
        let mut fails: std::collections::BTreeMap<&str, u32> = Default::default();
        let (mut drafts, mut none, mut lost) = (0, 0, 0);
        for seed in 1..=300 {
            for t in 0..c.tries {
                let mut rng = Rng::new(seed * 7919 + u64::from(t));
                drafts += 1;
                match draft(&c, &mut rng) {
                    None => {
                        none += 1;
                        // which step gave up
                        let mut r2 = Rng::new(seed * 7919 + u64::from(t));
                        let step = step_failed(&c, &mut r2);
                        *fails.entry(step).or_default() += 1;
                    }
                    Some(s) => {
                        let card = measure(&c, &s);
                        card.iter().filter(|k| !k.ok).for_each(|k| *fails.entry(k.name).or_default() += 1);
                        if seed <= 6 && let Some(k) = card.iter().find(|k| !k.ok && k.name == "vista lungo una via") {
                            let g = Grid::of(&s);
                            for ro in &s.routes {
                                let v = longest_view_at(&g, ro, &c.limits);
                                if v.0 > c.limits.sight_m {
                                    println!("seme {seed}: {} {} da {:.0} a {:.0}, ripari {:?}: {:?}", ro.kind.name(), k.value, v.1, v.2, ro.screens.iter().map(|q| q.s as i32).collect::<Vec<_>>(), ro.zones.iter().map(|z| (z.kind.name(), z.s.0 as i32, z.s.1 as i32)).collect::<Vec<_>>());
                                }
                            }
                        }
                    }
                }
            }
            lost += u32::from(generate(&c, seed).is_err());
        }
        println!("bozze {drafts}, incomplete {none}, semi persi {lost}/300, fallimenti {fails:?}");
    }
}
