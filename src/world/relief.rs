//! The natural land of a map on a 1 m grid: the rolling ground, the mountains, the mesa and its canyon, worn by rain,
//! then the river with its fords and the lakes cut into it, softened, and settled on terraces.
//!
//! A port of the JS prototype's js/land.js (`wgWater`, `wgRelief`, `landErode`) and of the frame of js/world.js
//! (`wgFrame`) at commit 2d9cd4d. The rules and their numbers are the JS's; the tuning values come from
//! `[relief]` in config/game.toml with their config.js names. The geographies raise their ridges and plateaus here
//! (`GS.raise`, [`super::geography`]) and the shapes' rock walls stand here (`wallK`); the lakes' bowls are cut here
//! and filled by the hollows step ([`super::basins`], `wgBasins`), which also makes the ponds; the biome tints the
//! ground after ([`super::biome`]). A map is not the JS's map for the same seed (the JS draws more numbers before these
//! steps), but it is built by the same rules and the same seed always gives the same map.

use std::f64::consts::{FRAC_1_SQRT_2, PI};

use serde::Deserialize;

use super::{
    geography::{GeoShape, MapCfg, MapPick, MapSpec, preset},
    noise::{LandRng, fbm, smooth, vnoise},
};

/// The tuning values of the land, from `[relief]` in config/game.toml (config.js names in the comments there).
#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct ReliefCfg {
    /// Side of the map, metres (config.js `map_size`, rounded to 16 as the JS does).
    pub map_size_m: u32,
    /// The water's mean level, metres (config.js `water_level`).
    pub water_level_m: f64,
    /// Rolling of the low ground, metres (config.js `land_relief`).
    pub land_relief: f64,
    /// How tall the ridges grow (config.js `mountain_amount`).
    pub mountain_amount: f64,
    /// The mesa band and its canyon (the preset's `mesa`).
    pub mesa: bool,
    /// Lakes in the low ground (the preset's `lakes`).
    pub lakes: bool,
    /// How far the ground is pushed about, metres (config.js `land_warp`).
    pub land_warp: f64,
    /// Rain wearing the land, 0 = off (config.js `land_erosion`).
    pub land_erosion: f64,
    /// The most rain cuts any place down, metres (config.js `land_erode_max`).
    pub land_erode_max: f64,
    /// How much the river's surface falls along its course, metres (config.js `river_drop`).
    pub river_drop: f64,
    /// Chance the map has a river (config.js `river_chance`).
    pub river_chance: f64,
    /// How far the river swings either side of its line, metres (the JS's 11; a picked map takes `map.hydro`'s).
    pub river_bend_m: f64,
    /// The length of one of the river's bends along its course, metres; 0 keeps the JS's (7 radians over the course).
    pub river_bend_len_m: f64,
    /// Fords on a narrow river (config.js `river_fords`).
    pub river_fords: u32,
    /// The wide river of the river geography: wider, always two fords.
    pub wide_river: bool,
    /// Blur passes over the hills (config.js `terrain_smooth`).
    pub terrain_smooth: u32,
    /// The high land settles on levels (config.js `terrace_on`).
    pub terrace_on: bool,
    /// Metres between two levels (config.js `terrace_step`).
    pub terrace_step: f64,
    /// Levels over the low ground (config.js `terrace_levels`).
    pub terrace_levels: u32,
    /// How much of its rolling the low ground keeps (config.js `terrace_low_k`).
    pub terrace_low_k: f64,
    /// Share of the dry land on the first level or above (config.js `terrace_share`).
    pub terrace_share: f64,
    /// T1.2: the mesa band's height over the land, metres (the JS's 9).
    pub mesa_height_m: f64,
    /// T1.2: its mean half width, metres (the JS's 9-13).
    pub mesa_half_m: f64,
    /// T1.2: how much the half width swells and shrinks along it, metres either way.
    pub mesa_vary_m: f64,
    /// T1.2: how far its edges are pushed about, metres: no long straight step.
    pub mesa_warp_m: f64,
    /// T1.2: how far up or down a terrace's edge is pushed by a noise, metres of height (no edge along a contour).
    pub terrace_edge_warp_m: f64,
    /// T1.2: the size of that noise's lumps, metres.
    pub terrace_edge_scale_m: f64,
    /// T1.2 (phase 2c): how far a terrace's tread rolls up and down, metres (about this either way): no level lies at
    /// an exact height and reads as a plane. Only on a game map; the P1 test map keeps the JS's flat treads.
    #[serde(default)]
    pub terrace_tread_roll_m: f64,
    /// ... over swells of about this many metres (a low frequency, gentle under a road).
    #[serde(default = "tread_scale")]
    pub terrace_tread_scale_m: f64,
    /// T1.2: the steepest a terrace's face drops, metres per metre (1 = 45 degrees): a slope, not a plumb wall.
    pub terrace_face: f64,
    /// T1.2: the steepest where the rock stands as a short cliff, metres per metre.
    pub terrace_cliff_face: f64,
    /// T1.2: the cliffs stand where a small noise (0-1) is over this: patches, not long steps.
    pub terrace_cliff_k: f64,
    /// T1.2: how much the foot of a face is filled in toward its neighbours, a soft fillet (0 none).
    pub terrace_toe: f64,
    /// The director's rule, nature curved: how much a face's steepness swells and shrinks either way on a slow noise
    /// (0.3: from 0.7 to 1.3 of it), so no face lies flat along a line.
    #[serde(default = "face_vary")]
    pub terrace_face_vary: f64,
    /// ... over swells of about this many metres.
    #[serde(default = "face_scale")]
    pub terrace_face_scale_m: f64,
    /// The director's rule, nature curved: how far a terrace's edge is pushed sideways either way by a noise, metres:
    /// the levels are read from the ground that far off, so an edge bends even over a straight flank.
    #[serde(default = "edge_shift")]
    pub terrace_edge_shift_m: f64,
}

/// A polyline in canonical space: `[x, z, t]` with t from 0 to 1 along it.
pub type Line = Vec<[f64; 3]>;

/// A lake: its centre in canonical space, radius, noise seed, elongation, angle and the ground height it sank into.
#[derive(Clone, Debug, PartialEq)]
pub struct Lake {
    /// Centre x, canonical metres.
    pub x: f64,
    /// Centre z, canonical metres.
    pub z: f64,
    /// Radius, metres.
    pub r: f64,
    /// Seed of its shore's noise.
    pub s: i32,
    /// Elongation.
    pub e: f64,
    /// Angle, radians.
    pub a: f64,
    /// Height of the ground where it lies, metres.
    pub hb: f64,
}

/// The land of one map on its 1 m grid, index `x + n * z`.
#[derive(Clone, Debug)]
pub struct Relief {
    /// Cells per side.
    pub n: usize,
    /// Ground height per cell, metres.
    pub hf: Vec<f32>,
    /// The level the water stands at near each cell, metres; negative where there is none.
    pub wt: Vec<f32>,
    /// The river's own cells (1), which hold their level.
    pub wriv: Vec<u8>,
    /// The river's course, canonical space; empty when the map has none.
    pub river: Line,
    /// The fords, canonical points on the river.
    pub fords: Vec<[f64; 3]>,
    /// The streams that drain the land (map redesign, phase 1; [`super::hydro`]); none on the P1 test map.
    pub streams: Vec<super::hydro::Stream>,
    /// Where water may be crossed and how deep it is there: the river's fords and the streams' shallow stretches.
    pub crossings: Vec<super::hydro::Crossing>,
    /// The lakes.
    pub lakes: Vec<Lake>,
    /// The mesa band's line, canonical space; empty on a map without one (the sites keep off it, phase 9c).
    pub mesa: Line,
    /// The terrace thresholds, metres (empty with terraces off).
    pub terrace_th: Vec<f64>,
    /// The noise seed of this map, for the steps after the relief.
    pub ns: i32,
    /// The lakes' bowls (1): their level is found by the hollows step ([`super::basins`]).
    pub wlake: Vec<u8>,
    /// How much of the shape's rock wall stands on each cell, 0 to 1 (js/land.js `wallK`).
    pub wall: Vec<f32>,
    /// What the map is: biome, layout, geographies, shape.
    pub spec: MapSpec,
    /// The map's frame: canonical space, the start and the exit.
    pub frame: Frame,
    /// The canals (T3, a plain of canals): works of man, their walls built by the layout (`kit::canal_walls`).
    pub canals: Vec<Canal>,
    /// T6 (director, 6 December 2026): a city's level over each cell its district holds in full (NaN elsewhere; empty
    /// off a city): the river runs between quays there, its valley never cut into the city ([`city_flatten`]), and the
    /// layout builds their walls (`kit::quay_walls`).
    pub quay: Vec<f32>,
    /// T4 (road revision): the main roads' retaining walls, each a cell by a carriageway with the foot and the top of
    /// its wall, metres (the last laid of a cell counts); the layout builds them (`kit::road_walls`).
    pub road_walls: Vec<(usize, f32, f32)>,
    /// design/deserto.md D1: the cells of a dune's soft sand (empty: none); the columns top them with DUNE.
    pub soft: Vec<bool>,
}

impl Relief {
    /// The cells of the canals' water and walls (T3: works of man, their water held up by concrete walls, not by the
    /// ground): `basins::hold` leaves them as they are.
    #[must_use]
    pub fn walled(&self) -> Vec<bool> {
        let n = self.n;
        if self.canals.is_empty() {
            return vec![false; n * n];
        }
        (0..n * n)
            .map(|i| {
                let [cx, cz] = self.frame.canon(i % n, i / n);
                self.canals.iter().any(|c| c.dist(cx, cz) <= c.half_m + 1.5)
            })
            .collect()
    }
}

/// A canal (T3): a work of man, a straight run of flat water between walls; the network's runs meet at right angles.
#[derive(Clone, Debug, PartialEq)]
pub struct Canal {
    /// Its run's two ends, canonical metres (past the map's edge where it leaves the map).
    pub a: [f64; 2],
    /// See `a`.
    pub b: [f64; 2],
    /// Half its width, metres.
    pub half_m: f64,
    /// Its water's surface, metres (the same on every run of the network).
    pub level: f32,
    /// Its bed under the surface, metres.
    pub depth_m: f64,
    /// Its walls' top over the water, metres.
    pub bank_h_m: f64,
    /// Its walls' thickness, metres.
    pub wall_m: f64,
}

impl Canal {
    /// How far a canonical point lies from the run's middle line.
    #[must_use]
    pub fn dist(&self, cx: f64, cz: f64) -> f64 {
        let (dx, dz) = (self.b[0] - self.a[0], self.b[1] - self.a[1]);
        let l2 = (dx * dx + dz * dz).max(1e-9);
        let t = (((cx - self.a[0]) * dx + (cz - self.a[1]) * dz) / l2).clamp(0.0, 1.0);
        (cx - self.a[0] - t * dx).hypot(cz - self.a[1] - t * dz)
    }
}

/// The map's frame (js/world.js `wgFrame`): the land is laid out in a canonical space where the start and the exit sit
/// on the diagonal, then turned by a random angle about the centre.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    /// Cells per side.
    pub n: usize,
    c: f64,
    ca: f64,
    sa: f64,
    /// The start, canonical.
    pub sc: [f64; 2],
    /// The exit, canonical.
    pub ec: [f64; 2],
}

impl Frame {
    /// The frame of a map `n` cells across turned by `alpha` radians.
    pub fn new(n: usize, alpha: f64) -> Self {
        let c = n as f64 / 2.0;
        let (ca, sa) = (alpha.cos(), alpha.sin());
        let (rdx, rdz) = (FRAC_1_SQRT_2 * (ca - sa), FRAC_1_SQRT_2 * (sa + ca));
        let far = |m: f64| (n as f64 / 2.0 - m) / rdx.abs().max(rdz.abs());
        let (ds, de) = (far(22.0), far(27.0));
        Frame {
            n,
            c,
            ca,
            sa,
            sc: [c - FRAC_1_SQRT_2 * ds, c - FRAC_1_SQRT_2 * ds],
            ec: [c + FRAC_1_SQRT_2 * de, c + FRAC_1_SQRT_2 * de],
        }
    }

    /// A map cell's position in canonical space.
    pub fn canon(&self, x: usize, z: usize) -> [f64; 2] {
        let (dx, dz) = (x as f64 - self.c, z as f64 - self.c);
        [self.c + dx * self.ca + dz * self.sa, self.c - dx * self.sa + dz * self.ca]
    }

    /// The canonical point of a map point (metres, not a cell's corner).
    #[must_use]
    pub fn canon_f(&self, x: f64, z: f64) -> [f64; 2] {
        let (dx, dz) = (x - self.c, z - self.c);
        [self.c + dx * self.ca + dz * self.sa, self.c - dx * self.sa + dz * self.ca]
    }

    /// The map cell of a canonical point, kept a cell inside the edge.
    pub fn real(&self, cx: f64, cz: f64) -> (usize, usize) {
        let (dx, dz) = (cx - self.c, cz - self.c);
        let hi = (self.n - 2) as f64;
        let x = (self.c + dx * self.ca - dz * self.sa).round().clamp(1.0, hi);
        let z = (self.c + dx * self.sa + dz * self.ca).round().clamp(1.0, hi);
        (x as usize, z as usize)
    }
}

/// Distance from (x, z) to the nearest point of a line (js/world.js `distTo`).
pub(crate) fn dist_to(pts: &Line, x: f64, z: f64) -> f64 {
    dist_t(pts, x, z).0
}

/// Distance from (x, z) to the nearest point of a line, and that point's t (js/land.js `distT`).
fn dist_t(pts: &Line, x: f64, z: f64) -> (f64, f64) {
    let (mut best, mut bt) = (f64::INFINITY, 0.0);
    for p in pts {
        let (dx, dz) = (p[0] - x, p[1] - z);
        let d = dx * dx + dz * dz;
        if d < best {
            best = d;
            bt = p[2];
        }
    }
    (best.sqrt(), bt)
}

/// A meandering line from a to b: a long bend, a shorter one on it, and noise (js/land.js `wgWater`, `poly`).
// The JS's own 6.28, not TAU: the phases, and so the maps, stay the JS's.
#[allow(clippy::approx_constant)]
/// `freq` is the long bend's phase over the whole line, radians; `nfreq` the noise's.
fn meander(rng: &mut LandRng, a: [f64; 2], b: [f64; 2], wig: f64, (freq, nfreq): (f64, f64), s: i32, n: usize) -> Line {
    let l = (b[0] - a[0]).hypot(b[1] - a[1]);
    let (px, pz) = (-(b[1] - a[1]) / l, (b[0] - a[0]) / l);
    let ph = rng.next_f64() * 6.28;
    let ph2 = rng.next_f64() * 6.28;
    (0..=n)
        .map(|i| {
            let t = i as f64 / n as f64;
            let off = (t * freq + ph).sin() * wig
                + (t * freq * 2.3 + ph2).sin() * wig * 0.35
                + (vnoise(t * nfreq, 0.5, s) - 0.5) * wig * 1.4;
            [a[0] + (b[0] - a[0]) * t + px * off, a[1] + (b[1] - a[1]) * t + pz * off, t]
        })
        .collect()
}

/// The river's water surface at t along its course.
fn river_level(up: f64, down: f64, flip: bool, t: f64) -> f64 {
    let u = if flip { 1.0 - t } else { t };
    up + (down - up) * u
}

/// Builds the land of one map from its seed.
///
/// ```
/// use rustline::world::relief::{generate, ReliefCfg};
/// let cfg: ReliefCfg = toml::from_str(r#"
///     map_size_m = 64
///     water_level_m = 4.0
///     land_relief = 11.0
///     mountain_amount = 1.0
///     mesa = true
///     lakes = false
///     land_warp = 18.0
///     land_erosion = 0.0
///     land_erode_max = 2.5
///     river_drop = 2.5
///     river_chance = 1.0
///     river_bend_m = 11.0
///     river_bend_len_m = 0.0
///     river_fords = 1
///     wide_river = false
///     terrain_smooth = 3
///     terrace_on = true
///     terrace_step = 4.0
///     terrace_levels = 2
///     terrace_low_k = 0.2
///     terrace_share = 0.4
///     mesa_height_m = 9.0
///     mesa_half_m = 11.0
///     mesa_vary_m = 6.0
///     mesa_warp_m = 10.0
///     terrace_edge_warp_m = 2.0
///     terrace_edge_scale_m = 26.0
///     terrace_tread_roll_m = 1.0
///     terrace_tread_scale_m = 40.0
///     terrace_face = 1.0
///     terrace_cliff_face = 2.6
///     terrace_cliff_k = 0.64
///     terrace_toe = 0.5
/// "#).unwrap();
/// let land = generate(&cfg, 1955);
/// assert_eq!(land.hf.len(), 64 * 64);
/// ```
pub fn generate(cfg: &ReliefCfg, seed: u32) -> Relief {
    build(cfg, seed, None)
}

/// Builds the land of a picked map (porting phase 9): the biome's and the geographies' preset over `base`, the
/// geographies' ridges and plateaus, the shape's rock walls (js/land.js `wgRelief` with `GS.raise` and `wallK`). The
/// P1 test map's pick gives the same land as [`generate`].
pub fn generate_with(base: &ReliefCfg, seed: u32, pick: &MapPick, m: &MapCfg) -> Relief {
    build(base, seed, Some((pick, m)))
}

fn build(base: &ReliefCfg, seed: u32, pick: Option<(&MapPick, &MapCfg)>) -> Relief {
    let mut rng = LandRng::new(seed);
    // js/world.js wgFrame: the map's noise seed and the turn of the map, then the geographies.
    let ns = (rng.next_f64() * 1e6).floor() as i32;
    let alpha = rng.next_f64() * PI * 2.0;
    let (cfg, mut spec) = match pick {
        Some((p, m)) => preset(base, p, m, &mut rng),
        None => (base.clone(), MapSpec::test()),
    };
    let cfg = &cfg;
    let n = cfg.map_size_m as usize;
    let frame = Frame::new(n, alpha);
    let (walls, wall_height, wall_vary) = pick.map_or((None, 0.0, 0.0), |(_, m)| (Some(m.walls()), m.wall_height_m, m.wall_height_vary_m));
    if let Some((_, m)) = pick {
        spec.geo = GeoShape::new(&spec.geos, n, ns, frame.sc, frame.ec, m, &mut rng);
    }
    let shape = spec.shape;
    // a game map's river is cut as a profile after the relief (T3, phase 4); the P1 test map keeps the JS's
    let t3 = matches!(pick, Some((p, _)) if !p.is_test());
    let wall_k = |cx: f64, cz: f64| walls.as_ref().map_or(0.0, |w| shape.wall(cx, cz, n, ns, w));
    let (river, fords, mesa, canyon) = water_lines(cfg, &frame, ns, &mut rng);
    let wide = cfg.wide_river && !river.is_empty();

    // 1. the bones: warped rolling ground, mountains, the mesa band cut by its canyon.
    let mut hf = vec![0f32; n * n];
    let geo = &spec.geo;
    super::par_rows(&mut hf, n, |z, row| {
        for (x, out) in row.iter_mut().enumerate() {
            let [cx, cz] = frame.canon(x, z);
            let wx = cx + (fbm(cx / 45.0, cz / 45.0, ns + 71, 3) - 0.5) * cfg.land_warp;
            let wz = cz + (fbm(cx / 45.0, cz / 45.0, ns + 72, 3) - 0.5) * cfg.land_warp;
            let mut h = 6.0 + fbm(wx / 36.0, wz / 36.0, ns, 4) * cfg.land_relief;
            let rg = 1.0 - (vnoise(wx / 20.0, wz / 20.0, ns + 7) * 2.0 - 1.0).abs();
            let mask = smooth(0.52, 0.75, fbm(wx / 50.0, wz / 50.0, ns + 9, 3));
            h += mask * rg * rg * 20.0 * cfg.mountain_amount;
            if cfg.mesa {
                // T1.2: the band's edges pushed about, its width swelling and its top rising and falling, so it reads
                // as a broken rock shelf, not two long parallel steps
                let (mx, mz) = (cx + (fbm(cx / 30.0, cz / 30.0, ns + 95, 3) - 0.5) * 2.0 * cfg.mesa_warp_m, cz + (fbm(cx / 30.0 + 7.0, cz / 30.0, ns + 96, 3) - 0.5) * 2.0 * cfg.mesa_warp_m);
                let hw = cfg.mesa_half_m + (fbm(cx / 40.0, cz / 40.0, ns + 97, 2) - 0.5) * 2.0 * cfg.mesa_vary_m;
                let top = cfg.mesa_height_m * smooth(0.3, 0.45, fbm(cx / 35.0, cz / 35.0, ns + 98, 2)) * (0.75 + 0.5 * fbm(cx / 18.0, cz / 18.0, ns + 99, 2));
                h += top * smooth(hw + 4.0, hw, dist_to(&mesa, mx, mz)) * (1.0 - smooth(5.5, 3.0, dist_to(&canyon, cx, cz)));
            }
            h += geo.raise(cx, cz); // ridges and passes, plateaus
            *out = h as f32;
        }
    });

    // 2. the rain.
    erode(&mut hf, n, (ns + 77) as u32, cfg.land_erosion, cfg.land_erode_max);

    // 3. the river runs from the map's high end to its low one, its surface dropping river_drop metres.
    let wl = cfg.water_level_m.round();
    let (up, down) = (wl + cfg.river_drop / 2.0, wl - cfg.river_drop / 2.0);
    let mut flip = false;
    if !river.is_empty() {
        let end_h = |a: usize, b: usize| {
            let (mut s, mut k) = (0.0, 0);
            for p in &river[a..b] {
                let (px, pz) = frame.real(p[0], p[1]);
                if px > 2 && pz > 2 && px < n - 3 && pz < n - 3 {
                    s += f64::from(hf[px + n * pz]);
                    k += 1;
                }
            }
            if k > 0 { s / f64::from(k) } else { 0.0 }
        };
        let len = river.len();
        flip = end_h(0, (len as f64 * 0.3) as usize) < end_h((len as f64 * 0.7) as usize, len);
    }

    // The lakes: in the low ground, off the start, the exit and the river.
    let mut lakes: Vec<Lake> = Vec::new();
    if cfg.lakes {
        for k in 0..40 {
            if lakes.len() >= 2 + usize::from(rng.next_f64() < 0.4) {
                break;
            }
            let mut best: Option<(f64, f64, f64)> = None;
            for _ in 0..6 {
                let ax = 16.0 + rng.next_f64() * (n as f64 - 32.0);
                let az = 16.0 + rng.next_f64() * (n as f64 - 32.0);
                let [x, z] = frame.canon(ax as usize, az as usize);
                let near = |p: [f64; 2], d: f64| (x - p[0]).hypot(z - p[1]) < d;
                if near(frame.sc, 36.0) || near(frame.ec, 36.0) || (!river.is_empty() && dist_to(&river, x, z) < 24.0) {
                    continue;
                }
                if lakes.iter().any(|l| (x - l.x).hypot(z - l.z) < l.r + 26.0) {
                    continue;
                }
                let (px, pz) = frame.real(x, z);
                let h = f64::from(hf[px + n * pz]);
                if best.is_none_or(|b| h < b.2) {
                    best = Some((x, z, h));
                }
            }
            if let Some((x, z, hb)) = best {
                let r = 6.0 + rng.next_f64() * 7.0;
                let e = 0.7 + rng.next_f64() * 0.6;
                #[allow(clippy::approx_constant)] // the JS's own 3.14, not PI: the lakes stay the JS's
                let a = rng.next_f64() * 3.14;
                lakes.push(Lake { x, z, r, s: ns + 300 + k, e, a, hb });
            }
        }
    }

    // 4. the water's beds, then the shape's walls.
    // each cell's height, water top, river, lake and wall, row by row on every core
    let mut cells = vec![(0f32, -1f32, 0u8, 0u8, 0f32); n * n];
    let hf_in = &hf;
    super::par_rows(&mut cells, n, |z, row| {
        for (x, out) in row.iter_mut().enumerate() {
            let [cx, cz] = frame.canon(x, z);
            let i = x + n * z;
            let (mut wt_i, mut wriv_i, mut wlake_i) = (-1f32, 0u8, 0u8);
            let mut h = f64::from(hf_in[i]);
            if !river.is_empty() && !t3 {
                let (dr, t) = dist_t(&river, cx, cz);
                // the width breathes along the course
                let wd = if wide { 3.2 } else { 0.0 } + (vnoise(t * 9.0, 2.5, ns + 81) - 0.5) * 2.2;
                let l = river_level(up, down, flip, t);
                if dr < 12.0 + wd * 1.5 {
                    // the banks, and never lower than the water: low land past them keeps dry behind a levee
                    h = h.min(l + 0.9 + (dr - 4.4 - wd).max(0.0) * (0.75 + vnoise(cx / 9.0, cz / 9.0, ns + 82) * 0.4));
                    if dr >= 7.0 + wd {
                        h = h.max(l + 0.6);
                    }
                    wt_i = l as f32;
                }
                if dr < 4.2 + wd {
                    h = h.min(l - 1.2);
                    wriv_i = 1;
                }
                if dr < 2.6 + wd {
                    h = h.min(l - 2.4 - smooth(2.6 + wd, 0.0, dr) * 0.8); // the deep channel
                }
                if !fords.is_empty() && dr < 4.2 + wd && fords.iter().any(|f| (cx - f[0]).hypot(cz - f[1]) < 6.0) {
                    h = h.max(l - 0.7); // a ford: shallow enough to drive
                }
                for f in &fords {
                    let df = (cx - f[0]).hypot(cz - f[1]);
                    if df < 16.0 {
                        h = h.min(l - 0.7 + (df - 5.0).max(0.0) * 0.5); // its banks come down to it as a track
                    }
                }
            }
            for lk in &lakes {
                let (dx, dz) = (cx - lk.x, cz - lk.z);
                let u = dx * lk.a.cos() + dz * lk.a.sin();
                let v = -dx * lk.a.sin() + dz * lk.a.cos();
                let ang = v.atan2(u);
                let r = lk.r * (0.72 + vnoise(ang.cos() * 1.6 + 5.0, ang.sin() * 1.6 + 5.0, lk.s) * 0.56); // an irregular shore
                let dl = (u / lk.e).hypot(v * lk.e);
                // a bowl with a low shoulder, so the water has a rim to fill to; the rim never fills a bend of the game's
                // river (the JS's, on the P1 test map, keeps its own)
                if dl < r + 9.0 && (wriv_i == 0 || cfg.river_bend_len_m <= 0.0) {
                    h = h.max(lk.hb + 0.1 - (dl - r - 4.0).max(0.0) * 0.45);
                }
                if dl < r + 5.0 {
                    h = h.min(lk.hb - 0.4 + (dl - r) * 0.5);
                    wt_i = wt_i.max((lk.hb - 0.6) as f32);
                    wlake_i = 1;
                }
                if dl < r {
                    h = h.min(lk.hb - 1.6 - (r - dl) * 0.22);
                }
            }
            let wk = wall_k(cx, cz);
            if wk > 0.0 {
                // the rock walls of a valley or a basin
                // their top rises and falls along the rim in wide lumps (T1.2), and in small ones as before
                let top = wall_height + (fbm(cx / 45.0, cz / 45.0, ns + 55, 3) - 0.5) * 2.0 * wall_vary;
                h = h * (1.0 - wk) + (top + fbm(cx / 9.0, cz / 9.0, ns + 52, 2) * 4.0) * wk;
            }
            *out = (h as f32, wt_i, wriv_i, wlake_i, wk as f32);
        }
    });
    let mut wt = vec![-1f32; n * n];
    let mut wriv = vec![0u8; n * n];
    let mut wlake = vec![0u8; n * n];
    let mut wall = vec![0f32; n * n];
    for (i, &(h, t, r, l, k)) in cells.iter().enumerate() {
        (hf[i], wt[i], wriv[i], wlake[i], wall[i]) = (h, t, r, l, k);
    }
    drop(cells);

    // 5. soft blurs: hills become ramps a tank can climb, while mesas and ridges stay cliffs; a river bed stays a bed.
    for _ in 0..cfg.terrain_smooth {
        let mut b = vec![0f32; n * n];
        for z in 0..n {
            for x in 0..n {
                let (mut s, mut k) = (0.0f64, 0);
                for dz in -1i32..=1 {
                    for dx in -1i32..=1 {
                        let (xx, zz) = (x as i32 + dx, z as i32 + dz);
                        if xx < 0 || zz < 0 || xx >= n as i32 || zz >= n as i32 {
                            continue;
                        }
                        s += f64::from(hf[xx as usize + n * zz as usize]);
                        k += 1;
                    }
                }
                let i = x + n * z;
                let m = s / f64::from(k);
                let mut v = if (m - f64::from(hf[i])).abs() < 2.5 { m as f32 } else { hf[i] };
                if wriv[i] != 0 {
                    v = v.min(hf[i] + 0.2);
                }
                b[i] = v;
            }
        }
        hf = b;
    }

    // 6. the high land settles on terrace_levels levels terrace_step apart (iterations 136 and 148 of the JS).
    let roll = if t3 { cfg.terrace_tread_roll_m } else { 0.0 };
    let terrace_th = if cfg.terrace_on { terraces(cfg, &frame, ns, &mut hf, &wt, &wall, roll, t3) } else { Vec::new() };

    let mut quay = Vec::new();
    // 6b. T6 (director, 6 December 2026): a city stands only on level ground; where the relief does not give it, its
    // districts are flattened before the water, the places and the roads, each to one level, blended softly to the land
    if t3
        && let Some((_, m)) = pick
        && spec.layout.as_ref().is_some_and(|l| l.id == "city")
    {
        quay = city_flatten(&mut hf, &wt, &wall, n, ns, m);
    }

    // 7. the water (T1 phase 4, T3): on a game map the river is cut into the finished relief as a profile, the land
    // the lower of itself and the profile, so it runs in from one edge and out by another through walls and terraces
    if t3
        && !river.is_empty()
        && let Some((_, m)) = pick
    {
        river_t3(&mut hf, &mut wt, &mut wriv, &frame, &river, &fords, wide, (up, down), &m.hydro, ns);
    }
    // the canals of a plain of canals (T2, T3)
    let canals = match pick {
        Some((_, m)) if t3 && spec.kind.as_ref().is_some_and(|k| k.canals) => canals_t3(&mut hf, &mut wt, &mut wriv, &frame, &m.hydro, ns),
        _ => Vec::new(),
    };
    // T6: in the city the river runs between quays: what its profile took from the city's level beside its water is
    // given back, a wall's face down to it (`kit::quay_walls`)
    for (i, &q) in quay.iter().enumerate() {
        let dry = !(wt[i] >= 0.0 && wt[i] > hf[i]) && wriv[i] == 0;
        if q.is_finite() && dry && hf[i] < q {
            hf[i] = q;
        }
    }
    let ford_depth = pick.map_or(0.7, |(_, m)| m.hydro.river_ford_depth_m as f32);
    // 7b. the streams (map redesign, phase 1): where the rain runs off the land into the river, the lakes or off the
    // map; the river's fords and the streams' shallow stretches are the crossings
    let mut streams = Vec::new();
    let mut crossings: Vec<super::hydro::Crossing> = fords
        .iter()
        .map(|f| {
            let (x, z) = frame.real(f[0], f[1]);
            super::hydro::Crossing { at: [x as f32 + 0.5, z as f32 + 0.5], depth_m: ford_depth, stream: None, bridge: false }
        })
        .collect();
    if let Some((p, m)) = pick
        && !p.is_test()
    {
        // the map type (T2) sets how many streams drain the land
        let mut hc = m.hydro.clone();
        if let Some(k) = &spec.kind {
            hc.streams_max = hc.streams_max.min(k.streams_max);
        }
        let h = &hc;
        let outlet: Vec<bool> = (0..n * n).map(|i| wriv[i] != 0 || wlake[i] != 0).collect();
        let site = |c: [f64; 2]| {
            let (x, z) = frame.real(c[0], c[1]);
            ([x as f64 + 0.5, z as f64 + 0.5], h.stream_site_clear_m)
        };
        let keep_off = [site(frame.sc), site(frame.ec)];
        let wt_in = wt.clone();
        let level = move |i: usize| (wt_in[i] >= 0.0).then_some(wt_in[i]);
        streams = super::hydro::streams(&hf, n, &outlet, &level, &keep_off, h, ns);
        super::hydro::carve(&mut hf, &mut wt, &mut wriv, n, &streams, h);
        for (k, s) in streams.iter().enumerate() {
            crossings.extend(s.crossings(k, h.stream_ford_len_m.ceil() as usize, h.stream_ford_max_m as f32));
        }
    }


    let mesa = if cfg.mesa { mesa } else { Vec::new() };
    Relief { n, hf, wt, wriv, river, fords, streams, crossings, lakes, mesa, terrace_th, ns, wlake, wall, spec, frame, canals, quay, road_walls: Vec::new(), soft: Vec::new() }
}

/// The ruined city's districts (B1, js `cityGrid`): where its street grid is laid, the cells whose slow noise passes
/// `CITY_DISTRICT`. Shared by the relief, which flattens them (T6), the city's grid and the quality report.
#[must_use]
pub fn city_district(x: i32, z: i32, ns: i32) -> bool {
    fbm(f64::from(x) / 60.0, f64::from(z) / 60.0, ns + 91, 2) > CITY_DISTRICT
}

/// The district noise's threshold (js `cityGrid`'s 0.36).
const CITY_DISTRICT: f64 = 0.36;

/// T6 (director, 6 December 2026): the city's districts flattened, each connected district to one whole level (the
/// median of the ground under it), in full up to `city_flat_pad_m` past the district (its blocks reach out of it)
/// plus a wandering of up to `city_flat_wobble_m`, then given back to the land over `city_flat_blend_m`, so no step
/// and no straight edge is left; the water and the shape's walls are left as they are. Returns each cell's level where
/// it is held in full (NaN elsewhere), for the quays.
fn city_flatten(hf: &mut [f32], wt: &[f32], wall: &[f32], n: usize, ns: i32, m: &MapCfg) -> Vec<f32> {
    let core: Vec<bool> = (0..n * n).map(|i| city_district((i % n) as i32, (i / n) as i32, ns)).collect();
    // the connected districts and the level of each
    let mut label = vec![u32::MAX; n * n];
    let mut levels = Vec::new();
    for s in 0..n * n {
        if !core[s] || label[s] != u32::MAX {
            continue;
        }
        let id = levels.len() as u32;
        let (mut stack, mut hs) = (vec![s], Vec::new());
        label[s] = id;
        while let Some(i) = stack.pop() {
            hs.push(hf[i]);
            let (x, z) = (i % n, i / n);
            for (dx, dz) in [(-1i32, 0i32), (1, 0), (0, -1), (0, 1)] {
                let (xx, zz) = (x as i32 + dx, z as i32 + dz);
                if xx < 0 || zz < 0 || xx >= n as i32 || zz >= n as i32 {
                    continue;
                }
                let j = xx as usize + n * zz as usize;
                if core[j] && label[j] == u32::MAX {
                    label[j] = id;
                    stack.push(j);
                }
            }
        }
        hs.sort_by(f32::total_cmp);
        levels.push(hs[hs.len() / 2].round());
    }
    let mut held = vec![f32::NAN; n * n];
    if levels.is_empty() {
        return held;
    }
    // how far each cell lies from the nearest district, and which (a two-pass chamfer distance)
    let mut dist: Vec<f32> = core.iter().map(|&c| if c { 0.0 } else { f32::MAX }).collect();
    let steps = [(-1i32, 0i32, 1.0f32), (0, -1, 1.0), (-1, -1, std::f32::consts::SQRT_2), (1, -1, std::f32::consts::SQRT_2)];
    for pass in 0..2 {
        let order: Box<dyn Iterator<Item = usize>> = if pass == 0 { Box::new(0..n * n) } else { Box::new((0..n * n).rev()) };
        for i in order {
            let (x, z) = ((i % n) as i32, (i / n) as i32);
            for &(dx, dz, w) in &steps {
                let (dx, dz) = if pass == 0 { (dx, dz) } else { (-dx, -dz) };
                let (xx, zz) = (x + dx, z + dz);
                if xx < 0 || zz < 0 || xx >= n as i32 || zz >= n as i32 {
                    continue;
                }
                let j = xx as usize + n * zz as usize;
                if dist[j] + w < dist[i] {
                    dist[i] = dist[j] + w;
                    label[i] = label[j];
                }
            }
        }
    }
    let (pad, blend_m, wobble) = (m.city_flat_pad_m as f32, m.city_flat_blend_m.max(1.0) as f32, m.city_flat_wobble_m as f32);
    for i in 0..n * n {
        if label[i] == u32::MAX || wt[i] >= 0.0 {
            continue;
        }
        let (x, z) = ((i % n) as f64, (i / n) as f64);
        let e = (dist[i] - pad - wobble * vnoise(x / 9.0, z / 9.0, ns + 93) as f32).max(0.0);
        let k = (1.0 - super::roads::blend(e / blend_m)) * (1.0 - wall[i]);
        let g = levels[label[i] as usize];
        hf[i] += (g - hf[i]) * k;
        if k >= 1.0 {
            held[i] = g;
        }
    }
    held
}

/// T3 (phase 4): the river as a profile cut into the finished relief (Génevaux et al. 2013). Its surface falls along
/// its course from upstream, never higher than the JS's straight fall from `up` to `down` and never closer than
/// `river_freeboard_m` under the lowest land beside its channel and floodplain, so it is cut in and never dammed. Across
/// it: the channel `river_half_m` (plus `river_wide_m` where it runs wide) `river_depth_m` deep in its middle, then
/// [`HydroCfg::bank`]: a low shore, the flat floodplain, a bank rising softly at the banks' slope, a valley's side. Each
/// cell is the lower of the land and this. The fords raise the channel's bed to `river_ford_depth_m`.
#[allow(clippy::too_many_arguments)]
fn river_t3(hf: &mut [f32], wt: &mut [f32], wriv: &mut [u8], fr: &Frame, river: &Line, fords: &[[f64; 3]], wide: bool, (up, down): (f64, f64), h: &super::hydro::HydroCfg, ns: i32) {
    let n = fr.n;
    let nf = n as f64;
    let len = river.len();
    if len < 2 {
        return;
    }
    let wd_at = |t: f64| if wide { h.river_wide_m } else { 0.0 } + (vnoise(t * 9.0, 2.5, ns + 81) - 0.5) * 2.2;
    let inside = |cx: f64, cz: f64| {
        let (dx, dz) = (cx - fr.c, cz - fr.c);
        let (x, z) = (fr.c + dx * fr.ca - dz * fr.sa, fr.c + dx * fr.sa + dz * fr.ca);
        (x >= 0.0 && z >= 0.0 && x < nf - 1.0 && z < nf - 1.0).then_some((x as usize, z as usize))
    };
    // the lowest land within the channel and its floodplain, point by point along the course (none off the map)
    let g: Vec<f64> = river
        .iter()
        .map(|p| {
            let reach = h.river_half_m + wd_at(p[2]) + h.river_shore_m + h.river_floodplain_m;
            let r = reach.ceil() as i32;
            let mut m = f64::INFINITY;
            for dz in (-r..=r).step_by(2) {
                for dx in (-r..=r).step_by(2) {
                    if f64::from(dx * dx + dz * dz).sqrt() <= reach
                        && let Some((x, z)) = inside(p[0] + f64::from(dx), p[1] + f64::from(dz))
                    {
                        m = m.min(f64::from(hf[x + n * z]));
                    }
                }
            }
            m
        })
        .collect();
    // upstream is the higher end
    let end = |a: usize, b: usize| {
        let v: Vec<f64> = g[a..b].iter().copied().filter(|x| x.is_finite()).collect();
        if v.is_empty() { 0.0 } else { v.iter().sum::<f64>() / v.len() as f64 }
    };
    let from_end = end(0, len * 3 / 10) < end(len * 7 / 10, len);
    let order: Vec<usize> = if from_end { (0..len).rev().collect() } else { (0..len).collect() };
    let mut level = vec![0f64; len];
    let (mut low, mut prev) = (f64::INFINITY, f64::INFINITY);
    for (k, &j) in order.iter().enumerate() {
        low = low.min(g[j]);
        let fall = up + (down - up) * k as f64 / (len - 1) as f64;
        let l = fall.min(low - h.river_freeboard_m).min(prev);
        level[j] = l;
        prev = l;
    }
    let top = hf.iter().copied().fold(f32::MIN, f32::max);
    let depth = h.river_depth_m + if wide { 0.4 } else { 0.0 };
    // the metres along the course at each point, so a ford is a band across the channel, not a disc
    let mut along = vec![0f64; len];
    for k in 1..len {
        along[k] = along[k - 1] + (river[k][0] - river[k - 1][0]).hypot(river[k][1] - river[k - 1][1]);
    }
    let along_t = |t: f64| {
        let kf = t * (len - 1) as f64;
        let k0 = (kf.floor() as usize).min(len - 1);
        along[k0] + (along[(k0 + 1).min(len - 1)] - along[k0]) * (kf - k0 as f64)
    };
    let ford_at: Vec<f64> = fords.iter().map(|f| along_t(f[2])).collect();
    let mut cells: Vec<(f32, f32, u8)> = (0..n * n).map(|i| (hf[i], wt[i], wriv[i])).collect();
    super::par_rows(&mut cells, n, |z, row| {
        for (x, out) in row.iter_mut().enumerate() {
            let [cx, cz] = fr.canon(x, z);
            let (dr, t) = dist_t(river, cx, cz);
            let w = h.river_half_m + wd_at(t);
            let kf = t * (len - 1) as f64;
            let k0 = (kf.floor() as usize).min(len - 1);
            let l = level[k0] + (level[(k0 + 1).min(len - 1)] - level[k0]) * (kf - k0 as f64);
            if dr > w + f64::from(h.bank_reach(top - l as f32, true)) {
                continue;
            }
            let ground = f64::from(out.0);
            if dr < w {
                let mut bed = l - depth * (1.0 - (dr / w).powi(2));
                // a ford: a band across the channel, about 10 m along it, its edges ragged, shallow enough to drive
                let s = along_t(t);
                let ragged = (vnoise(dr * 0.6, s * 0.2, ns + 83) - 0.5) * 3.0;
                if ford_at.iter().any(|&a| (s - a).abs() < 5.0 + ragged) {
                    bed = bed.max(l - h.river_ford_depth_m);
                }
                out.0 = ground.min(bed) as f32;
                out.1 = l as f32;
                out.2 = 1;
            } else {
                out.0 = h.fit((dr - w) as f32, true, out.0, l as f32, h.wob(x as f64, z as f64));
            }
        }
    });
    for (i, &(a, b, c)) in cells.iter().enumerate() {
        (hf[i], wt[i], wriv[i]) = (a, b, c);
    }
}

/// T3 (phase 4): a plain's canals, works of man. A main canal crosses the way between a third and two thirds of it,
/// square to it, from edge to edge; `canal_branches` branches leave it square, along the way, at least
/// `canal_clear_m` to its side. The water is flat on the whole network, `canal_bank_h_m` under the lowest land along
/// it; the bed `canal_depth_m` under it, flat; a towpath `canal_berm_m` wide level with the walls' top; then the land is
/// cut back straight at 45 degrees. Every run is straight: the frame's turn sets its angle on the map.
fn canals_t3(hf: &mut [f32], wt: &mut [f32], wriv: &mut [u8], fr: &Frame, h: &super::hydro::HydroCfg, ns: i32) -> Vec<Canal> {
    let n = fr.n;
    let nf = n as f64;
    let r = |k: i32| super::noise::hash2(k, 7, ns + 401);
    let (way, across) = ([FRAC_1_SQRT_2, FRAC_1_SQRT_2], [FRAC_1_SQRT_2, -FRAC_1_SQRT_2]);
    let t = 0.35 + r(0) * 0.3;
    let mid = [fr.sc[0] + (fr.ec[0] - fr.sc[0]) * t, fr.sc[1] + (fr.ec[1] - fr.sc[1]) * t];
    let far = nf * 1.5;
    let run = |o: [f64; 2], d: [f64; 2], a: f64, b: f64| ([o[0] + d[0] * a, o[1] + d[1] * a], [o[0] + d[0] * b, o[1] + d[1] * b]);
    let mut runs = vec![run(mid, across, -far, far)];
    for k in 0..h.canal_branches {
        let side = if k % 2 == 0 { 1.0 } else { -1.0 };
        let off = side * (h.canal_clear_m + r(10 + k as i32) * nf * 0.15);
        let o = [mid[0] + across[0] * off, mid[1] + across[1] * off];
        let dir = if r(20 + k as i32) < 0.5 { 1.0 } else { -1.0 };
        runs.push(run(o, way, 0.0, dir * far));
    }
    let mk = |(a, b): ([f64; 2], [f64; 2])| Canal { a, b, half_m: h.canal_half_m, level: 0.0, depth_m: h.canal_depth_m, bank_h_m: h.canal_bank_h_m, wall_m: h.canal_wall_m };
    let mut canals: Vec<Canal> = runs.into_iter().map(mk).collect();
    // the water's level: under the lowest land along the network, on the map
    let reach = h.canal_half_m + h.canal_berm_m;
    let mut low = f32::INFINITY;
    for (i, &g) in hf.iter().enumerate() {
        let [cx, cz] = fr.canon(i % n, i / n);
        if canals.iter().any(|c| c.dist(cx, cz) <= reach) {
            low = low.min(g);
        }
    }
    if !low.is_finite() {
        return Vec::new();
    }
    let level = low - h.canal_bank_h_m as f32;
    for c in &mut canals {
        c.level = level;
    }
    let top = level + h.canal_bank_h_m as f32;
    for i in 0..n * n {
        let [cx, cz] = fr.canon(i % n, i / n);
        let d = canals.iter().map(|c| c.dist(cx, cz)).fold(f64::INFINITY, f64::min);
        if d < h.canal_half_m {
            hf[i] = hf[i].min(level - h.canal_depth_m as f32);
            wt[i] = level;
            wriv[i] = 1;
        } else if d < reach {
            hf[i] = hf[i].min(top);
        } else {
            hf[i] = hf[i].min(top + (d - reach) as f32);
        }
    }
    canals
}

/// How far the game's river keeps off the start and the exit, metres, where its straight course passes farther: a
/// start's pad (17 m) and room for its road to come down to a ford at the roads' grade.
const RIVER_CLEAR_M: f64 = 45.0;

/// The default size of a tread's swells, metres (serde).
fn tread_scale() -> f64 {
    40.0
}

/// The default swell of a face's steepness either way (serde): none where a config leaves it out.
fn face_vary() -> f64 {
    0.0
}

/// The default sideways push of a terrace's edge, metres (serde): 0 where a config leaves it out (the P1 test
/// maps and the doc example keep their land).
fn edge_shift() -> f64 {
    0.0
}

/// The default size of a face's swells, metres (serde).
fn face_scale() -> f64 {
    14.0
}

/// The cells within `r` of a cell, each with its distance: the faces are held to their slope over a round
/// neighbourhood, so that a face drawn over the grid is no octagon with long straight sides along the axes and the
/// diagonals (the director's rule, nature curved).
fn disc(r: i32) -> Vec<(i32, i32, f32)> {
    let mut v = Vec::new();
    for dz in -r..=r {
        for dx in -r..=r {
            let d = ((dx * dx + dz * dz) as f32).sqrt();
            if d > 0.0 && d <= r as f32 + 0.01 {
                v.push((dx, dz, d));
            }
        }
    }
    v
}

/// The long lines: the river's course, the mesa and its canyon, the fords (js/land.js `wgWater`).
fn water_lines(cfg: &ReliefCfg, fr: &Frame, ns: i32, rng: &mut LandRng) -> (Line, Vec<[f64; 3]>, Line, Line) {
    let nf = fr.n as f64;
    // the river crosses the way somewhere between a third and two thirds of it, at a slant of its own (or there is none)
    let rt = 0.35 + rng.next_f64() * 0.3;
    let rb = (rng.next_f64() - 0.5) * 1.3;
    let rm = [fr.sc[0] + (fr.ec[0] - fr.sc[0]) * rt, fr.sc[1] + (fr.ec[1] - fr.sc[1]) * rt];
    let rdir = [(-PI / 4.0 + rb).cos(), (-PI / 4.0 + rb).sin()];
    let rl = nf * 0.95;
    let river = if cfg.wide_river || rng.next_f64() < cfg.river_chance {
        let a = [rm[0] - rdir[0] * rl, rm[1] - rdir[1] * rl];
        let b = [rm[0] + rdir[0] * rl, rm[1] + rdir[1] * rl];
        // one bend every river_bend_len_m along the course, the noise's swings a little shorter; 0 keeps the JS's
        let (freq, nfreq, pts) = if cfg.river_bend_len_m > 0.0 {
            let f = std::f64::consts::TAU * 2.0 * rl / cfg.river_bend_len_m.max(10.0);
            (f, f * 0.6, ((2.0 * rl) as usize).max(320))
        } else {
            (7.0, 4.0, 320)
        };
        // the game's bends swing no nearer the start and the exit than the straight course passes them, nor nearer
        // than RIVER_CLEAR_M: their pads stand high and a road down to a ford beside them would need a dam or a cliff
        let clear = |p: [f64; 2]| ((p[0] - rm[0]) * rdir[1] - (p[1] - rm[1]) * rdir[0]).abs().min(RIVER_CLEAR_M) - 1.0;
        let save = rng.clone();
        let mut wig = cfg.river_bend_m;
        loop {
            *rng = save.clone();
            let line = meander(rng, a, b, wig, (freq, nfreq), ns + 3, pts);
            let ok = [fr.sc, fr.ec].iter().all(|p| dist_to(&line, p[0], p[1]) >= clear(*p));
            if ok || cfg.river_bend_len_m <= 0.0 || wig < 1.0 {
                break line;
            }
            wig *= 0.75;
        }
    } else {
        Vec::new()
    };
    let mesa = meander(rng, [nf * 0.3, nf * 1.1], [nf * 1.1, nf * 0.3], 5.0, (4.0, 4.0), ns + 4, 160);
    let canyon = meander(rng, [nf * 0.5, nf * 0.5], [nf * 0.9, nf * 0.9], 7.0, (7.0, 4.0), ns + 5, 120);
    let wide = cfg.wide_river && !river.is_empty();
    let mut fords = Vec::new();
    let at = |f: f64| river[((river.len() as f64 * f).floor() as usize).min(river.len() - 1)];
    if wide {
        let f1 = at(0.3 + rng.next_f64() * 0.12);
        let f2 = at(0.6 + rng.next_f64() * 0.12);
        fords.extend([f1, f2]);
    } else if !river.is_empty() {
        // every river can be forded somewhere: river_fords fords spread along the way
        let k_all = f64::from(cfg.river_fords.max(1));
        for k in 0..cfg.river_fords {
            fords.push(at(0.36 + (f64::from(k) + 0.2 + rng.next_f64() * 0.6) * 0.28 / k_all));
        }
    }
    (river, fords, mesa, canyon)
}

/// Rain wearing the land (js/land.js `landErode`): each drop runs downhill with some inertia, picks up soil where it
/// speeds up and drops it where it slows. No cell sinks more than `max_m` or rises more than 0.6 of it.
fn erode(h: &mut [f32], n: usize, seed: u32, amount: f64, max_m: f64) {
    if amount <= 0.0 {
        return;
    }
    // The JS's constants of the drop's physics.
    const INERTIA: f64 = 0.35;
    const CAP_K: f64 = 5.0;
    const MIN_SLOPE: f64 = 0.02;
    const ERODE_K: f64 = 0.35;
    const DEPOSIT_K: f64 = 0.3;
    const EVAP: f64 = 0.025;
    const GRAV: f64 = 4.0;
    const MAX_STEPS: usize = 48;
    let mut r = LandRng::new(seed);
    let drops = (n as f64 * n as f64 * 0.45 * amount).round() as usize;
    let h0 = h.to_vec();
    let at = |h: &[f32], i: usize| f64::from(h[i]);
    let put = |h: &mut [f32], i: usize, fx: f64, fz: f64, v: f64| {
        for (j, w) in [(i, (1.0 - fx) * (1.0 - fz)), (i + 1, fx * (1.0 - fz)), (i + n, (1.0 - fx) * fz), (i + n + 1, fx * fz)] {
            h[j] = (f64::from(h[j]) + v * w) as f32;
        }
    };
    let hi = n as f64 - 2.0;
    for _ in 0..drops {
        let mut x = 1.0 + r.next_f64() * (n as f64 - 3.0);
        let mut z = 1.0 + r.next_f64() * (n as f64 - 3.0);
        let (mut dx, mut dz, mut sp, mut w, mut sed) = (0.0f64, 0.0f64, 1.0f64, 1.0f64, 0.0f64);
        for _ in 0..MAX_STEPS {
            let (ix, iz) = (x as usize, z as usize);
            let (fx, fz) = (x - ix as f64, z - iz as f64);
            let i = ix + n * iz;
            let (a, b, c, d) = (at(h, i), at(h, i + 1), at(h, i + n), at(h, i + n + 1));
            let gx = (b - a) * (1.0 - fz) + (d - c) * fz;
            let gz = (c - a) * (1.0 - fx) + (d - b) * fx;
            let h0v = a * (1.0 - fx) * (1.0 - fz) + b * fx * (1.0 - fz) + c * (1.0 - fx) * fz + d * fx * fz;
            dx = dx * INERTIA - gx * (1.0 - INERTIA);
            dz = dz * INERTIA - gz * (1.0 - INERTIA);
            let l = dx.hypot(dz);
            if l < 1e-6 {
                break;
            }
            dx /= l;
            dz /= l;
            let (nx, nz) = (x + dx, z + dz);
            if nx < 1.0 || nz < 1.0 || nx >= hi || nz >= hi {
                break;
            }
            let (jx, jz) = (nx as usize, nz as usize);
            let (gx2, gz2) = (nx - jx as f64, nz - jz as f64);
            let j = jx + n * jz;
            let h1 = at(h, j) * (1.0 - gx2) * (1.0 - gz2)
                + at(h, j + 1) * gx2 * (1.0 - gz2)
                + at(h, j + n) * (1.0 - gx2) * gz2
                + at(h, j + n + 1) * gx2 * gz2;
            let dh = h1 - h0v;
            let cap = (-dh).max(MIN_SLOPE) * sp * w * CAP_K;
            if sed > cap || dh > 0.0 {
                let amt = if dh > 0.0 { dh.min(sed) } else { (sed - cap) * DEPOSIT_K };
                sed -= amt;
                put(h, i, fx, fz, amt);
            } else {
                let amt = ((cap - sed) * ERODE_K).min(-dh);
                put(h, i, fx, fz, -amt);
                sed += amt;
            }
            sp = (sp * sp - dh * GRAV).max(0.0).sqrt();
            w *= 1.0 - EVAP;
            x = nx;
            z = nz;
            if w < 0.05 {
                break;
            }
        }
    }
    for (v, v0) in h.iter_mut().zip(h0) {
        let (lo, hi) = (f64::from(v0) - max_m, f64::from(v0) + max_m * 0.6);
        *v = f64::from(*v).clamp(lo, hi) as f32;
    }
}

/// The terraces (js/land.js `wgRelief` step 6): the top `terrace_share` of the dry land is the first level, half of
/// that the second, and so on; the low ground under the first level is pressed toward its middle height; between two
/// levels a ramp where the slow noise says so, a clean step elsewhere; never a cliff of two levels. Returns the
/// thresholds.
#[allow(clippy::too_many_arguments)]
fn terraces(cfg: &ReliefCfg, fr: &Frame, ns: i32, hf: &mut [f32], wt: &[f32], wall: &[f32], roll_m: f64, curved: bool) -> Vec<f64> {
    let n = fr.n;
    let mut land: Vec<f64> = (0..n * n).filter(|&i| wt[i] < 0.0).map(|i| f64::from(hf[i])).collect();
    if land.is_empty() {
        return Vec::new();
    }
    land.sort_by(f64::total_cmp);
    let s = cfg.terrace_step;
    let l = cfg.terrace_levels as usize;
    let q = |k: f64| land[((land.len() as f64 * k).floor() as usize).min(land.len() - 1)];
    let mut th: Vec<f64> =
        (0..=l).map(|k| q(if k < l { 1.0 - cfg.terrace_share * 0.5f64.powi(k as i32) } else { 0.985 })).collect();
    for k in 1..th.len() {
        th[k] = th[k].max(th[k - 1] + 2.0); // two levels never crowd into one hillside
    }
    let lo = q(0.3);
    let low = |v: f64| lo + (v - lo) * cfg.terrace_low_k;
    // the ground the levels are read from: each cell's own, pushed sideways by a noise (bilinear)
    let src = hf.to_vec();
    let at = |x: f64, z: f64| {
        let (x, z) = (x.clamp(0.0, (n - 1) as f64), z.clamp(0.0, (n - 1) as f64));
        let (x0, z0) = (x.floor() as usize, z.floor() as usize);
        let (x1, z1) = ((x0 + 1).min(n - 1), (z0 + 1).min(n - 1));
        let (fx, fz) = (x - x0 as f64, z - z0 as f64);
        let g = |a: usize, b: usize| f64::from(src[a + n * b]);
        (g(x0, z0) * (1.0 - fx) + g(x1, z0) * fx) * (1.0 - fz) + (g(x0, z1) * (1.0 - fx) + g(x1, z1) * fx) * fz
    };
    for z in 0..n {
        for x in 0..n {
            let i = x + n * z;
            if wt[i] >= 0.0 {
                continue;
            }
            let h = f64::from(hf[i]);
            let [cx, cz] = fr.canon(x, z);
            // phase 2c (the director's rule, nature curved): the treads roll about `roll_m` either way on a low noise,
            // the low ground pressed by terrace_low_k half as much, so no level lies at one exact height
            let rs = cfg.terrace_tread_scale_m.max(1.0);
            let roll = if roll_m > 0.0 {
                ((fbm(cx / rs, cz / rs, ns + 96, 3) - 0.5) * 4.0 + (fbm(cx / rs * 2.3, cz / rs * 2.3, ns + 97, 2) - 0.5) * 1.2) * roll_m * (0.5 + 0.5 * smooth(th[0] - 3.0, th[0], h))
            } else {
                0.0
            };
            if h <= th[0] - 3.0 {
                hf[i] = (low(h) + roll) as f32;
                continue;
            }
            // T1.2: the edges are pushed up and down by a noise at two sizes, so none follows a contour of the land
            // below (or a wall's straight run)
            let sc = cfg.terrace_edge_scale_m.max(1.0);
            let sh = if curved { cfg.terrace_edge_shift_m } else { 0.0 };
            let hs = if sh > 0.0 {
                let ss = sc * 0.7;
                let dx = (fbm(cx / ss, cz / ss, ns + 102, 2) - 0.5) * 2.0 * sh;
                let dz = (fbm(cx / ss, cz / ss, ns + 103, 2) - 0.5) * 2.0 * sh;
                // only where the shifted ground is dry land too, so no level is read off a river's bed
                let (xs, zs) = (x as f64 + dx, z as f64 + dz);
                let j = (xs.round().clamp(0.0, (n - 1) as f64) as usize) + n * (zs.round().clamp(0.0, (n - 1) as f64) as usize);
                if wt[j] < 0.0 { at(xs, zs) } else { h }
            } else {
                h
            };
            let he = hs + ((fbm(cx / sc, cz / sc, ns + 92, 3) - 0.5) * 2.0 + (fbm(cx / sc * 3.0, cz / sc * 3.0, ns + 94, 2) - 0.5) * 0.8) * cfg.terrace_edge_warp_m;
            let levels = l + usize::from(wall[i] > 0.5); // a valley's or basin's rock wall: one more level
            let ramp = smooth(0.42, 0.62, fbm(cx / 38.0, cz / 38.0, ns + 91, 2)); // 0: a step; 1: a long ramp
            let mut up = 0.0;
            for k in 0..levels {
                let gap = th.get(k + 1).copied().unwrap_or(th[k] + 3.0) - th[k];
                let w = ((0.06 + ramp * 0.44) * gap.min(6.0)).max(0.15);
                up += smooth(th[k] - w, th[k] + w, he);
            }
            hf[i] = (low(h.min(th[0])) + up * s + roll) as f32;
        }
    }
    // where the old slope crossed two levels in one cell, the lower cell is raised to a ledge
    for _ in 0..8 {
        let mut changed = false;
        for z in 0..n {
            for x in 0..n {
                let i = x + n * z;
                if wt[i] >= 0.0 {
                    continue;
                }
                let mut m = 0.0f32;
                for (dx, dz) in [(1i32, 0i32), (-1, 0), (0, 1), (0, -1)] {
                    let (xx, zz) = (x as i32 + dx, z as i32 + dz);
                    if xx >= 0 && zz >= 0 && xx < n as i32 && zz < n as i32 {
                        let j = xx as usize + n * zz as usize;
                        if wt[j] < 0.0 {
                            m = m.max(hf[j]);
                        }
                    }
                }
                if f64::from(m - hf[i]) > s + 0.25 {
                    hf[i] = m - s as f32;
                    changed = true;
                }
            }
        }
        if !changed {
            break;
        }
    }
    faces(cfg, fr, ns, hf, wt, curved);
    th
}

/// T1.2: the terraces' faces as nature leaves them. A face drops at most `terrace_face` metres per metre (a slope, not
/// a plumb wall), or `terrace_cliff_face` in the patches where a small noise rises over `terrace_cliff_k` (short,
/// ragged cliffs); a steeper drop is shared out, the top worn back and the foot built up, until none is left. Then the
/// foot is filled in toward its neighbours by `terrace_toe`, a soft fillet. Water and its beds are left as they are.
/// `curved` (the terrain rules v3 maps, the director's rule that nature is curved): the slope is held over a round
/// neighbourhood instead of the eight cells round each, and it swells and shrinks by `terrace_face_vary` on a slow
/// noise, so a face is never a long straight side along an axis or a diagonal of the grid.
fn faces(cfg: &ReliefCfg, fr: &Frame, ns: i32, hf: &mut [f32], wt: &[f32], curved: bool) {
    let n = fr.n;
    let ni = n as i32;
    let lim: Vec<f32> = (0..n * n)
        .map(|i| {
            let [cx, cz] = fr.canon(i % n, i / n);
            let cliff = smooth(cfg.terrace_cliff_k, cfg.terrace_cliff_k + 0.05, fbm(cx / 14.0, cz / 14.0, ns + 93, 2));
            let fs = cfg.terrace_face_scale_m.max(1.0);
            let vary = if curved { cfg.terrace_face_vary } else { 0.0 };
            let swell = 1.0 + vary * ((fbm(cx / fs, cz / fs, ns + 101, 2) - 0.5) * 2.0).clamp(-1.0, 1.0);
            ((cfg.terrace_face * swell).min(cfg.terrace_cliff_face) + (cfg.terrace_cliff_face - (cfg.terrace_face * swell).min(cfg.terrace_cliff_face)) * cliff) as f32
        })
        .collect();
    const NB: [(i32, i32, f32); 8] = [(1, 0, 1.0), (-1, 0, 1.0), (0, 1, 1.0), (0, -1, 1.0), (1, 1, 1.414), (-1, 1, 1.414), (1, -1, 1.414), (-1, -1, 1.414)];
    // the terrain rules v3 maps over a round neighbourhood; the P1 test map keeps its eight neighbours
    let round = if curved { disc(3) } else { NB.to_vec() };
    for _ in 0..24 {
        let mut moved = 0f32;
        for z in 0..ni {
            for x in 0..ni {
                let i = (x + ni * z) as usize;
                if wt[i] >= 0.0 {
                    continue;
                }
                for &(dx, dz, d) in &round {
                    let (xx, zz) = (x + dx, z + dz);
                    if xx < 0 || zz < 0 || xx >= ni || zz >= ni {
                        continue;
                    }
                    let j = (xx + ni * zz) as usize;
                    if wt[j] >= 0.0 {
                        continue;
                    }
                    let most = lim[i].min(lim[j]) * d;
                    let drop = hf[i] - hf[j];
                    if drop > most {
                        let e = (drop - most) * 0.5;
                        hf[i] -= e;
                        hf[j] += e;
                        moved = moved.max(e);
                    }
                }
            }
        }
        if moved < 0.02 {
            break;
        }
    }
    for _ in 0..2 {
        let old = hf.to_vec();
        for z in 1..ni - 1 {
            for x in 1..ni - 1 {
                let i = (x + ni * z) as usize;
                if wt[i] >= 0.0 {
                    continue;
                }
                let around: Vec<f32> = NB.iter().map(|(dx, dz, _)| (x + dx + ni * (z + dz)) as usize).filter(|j| wt[*j] < 0.0).map(|j| old[j]).collect();
                let mean = around.iter().sum::<f32>() / around.len().max(1) as f32;
                // only the foot, where the ground round a cell stands higher than it
                if mean > old[i] {
                    hf[i] = old[i] + (mean - old[i]) * cfg.terrace_toe as f32;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The shipped `[relief]`, at 96 m so the tests stay fast.
    fn cfg() -> ReliefCfg {
        let all: toml::Table = toml::from_str(include_str!("../../config/game.toml")).unwrap();
        let mut c: ReliefCfg = all["relief"].clone().try_into().unwrap();
        c.map_size_m = 96;
        c
    }

    /// The frame `generate` used for this seed (its first two draws).
    fn frame_of(n: usize, seed: u32) -> Frame {
        let mut r = LandRng::new(seed);
        let _ns = r.next_f64();
        Frame::new(n, r.next_f64() * PI * 2.0)
    }

    #[test]
    fn the_same_seed_gives_the_same_land() {
        let (a, b) = (generate(&cfg(), 7), generate(&cfg(), 7));
        assert_eq!(a.hf, b.hf);
        assert_eq!(a.wt, b.wt);
    }

    #[test]
    fn two_seeds_give_two_lands() {
        assert_ne!(generate(&cfg(), 7).hf, generate(&cfg(), 8).hf);
    }

    #[test]
    fn the_river_bed_lies_under_its_water() {
        let land = generate(&cfg(), 7);
        assert!(!land.river.is_empty(), "river_chance 1 always gives a river");
        let bed: Vec<usize> = (0..land.hf.len()).filter(|&i| land.wriv[i] != 0).collect();
        assert!(!bed.is_empty());
        for i in bed {
            assert!(land.hf[i] < land.wt[i], "cell {i}: bed {} not under water {}", land.hf[i], land.wt[i]);
        }
    }

    #[test]
    fn a_ford_is_shallow_enough_to_drive() {
        let land = generate(&cfg(), 7);
        let f = land.fords.first().expect("a ford");
        let frame = frame_of(land.n, 7);
        // The deepest river cell within 3 m of the ford: 0.7 m by the rule, give or take the blur and the few
        // centimetres the river's surface falls across the ford.
        let mut deepest = 0.0f32;
        for z in 0..land.n {
            for x in 0..land.n {
                let [cx, cz] = frame.canon(x, z);
                let i = x + land.n * z;
                if land.wriv[i] != 0 && (cx - f[0]).hypot(cz - f[1]) < 3.0 {
                    deepest = deepest.max(land.wt[i] - land.hf[i]);
                }
            }
        }
        assert!(deepest > 0.0 && deepest <= 0.8, "ford depth {deepest} m");
    }

    #[test]
    fn the_dry_land_keeps_no_cliff_of_two_levels() {
        let c = cfg();
        let land = generate(&c, 7);
        let n = land.n;
        for z in 0..n {
            for x in 0..n - 1 {
                let (i, j) = (x + n * z, x + 1 + n * z);
                if land.wt[i] < 0.0 && land.wt[j] < 0.0 {
                    let d = f64::from((land.hf[i] - land.hf[j]).abs());
                    assert!(d <= c.terrace_step + 0.25 + 1e-3, "cells {i}-{j} differ {d} m");
                }
            }
        }
    }

    #[test]
    fn no_river_without_the_chance() {
        let mut c = cfg();
        c.river_chance = 0.0;
        let land = generate(&c, 7);
        assert!(land.river.is_empty() && land.fords.is_empty());
        assert!(land.wriv.iter().all(|&v| v == 0));
    }

    #[test]
    fn erosion_never_cuts_deeper_than_its_cap() {
        let n = 32;
        let mut h: Vec<f32> = (0..n * n).map(|i| ((i % n) as f32 * 0.7).sin() * 4.0 + (i / n) as f32 * 0.3).collect();
        let h0 = h.clone();
        erode(&mut h, n, 3, 2.0, 1.5);
        for (a, b) in h.iter().zip(&h0) {
            assert!(f64::from(*a) >= f64::from(*b) - 1.5 - 1e-4 && f64::from(*a) <= f64::from(*b) + 0.9 + 1e-4);
        }
        assert_ne!(h, h0, "it wore something");
    }

    // ---- porting phase 9: the geographies and the shapes ----

    use crate::world::geography::{Geo, MapPick, Shape, tests::map_cfg};

    fn pick(geo: Geo, shape: Shape) -> MapPick {
        MapPick { biome: Some("desert".into()), layout: None, geos: Some(vec![geo]), shape, size_m: Some(96), camps: None, sector: None, kind: None }
    }

    #[test]
    fn the_test_pick_gives_the_p1_land() {
        let a = generate(&cfg(), 7);
        let b = generate_with(&cfg(), 7, &MapPick::test(), &map_cfg());
        assert_eq!((a.hf, a.wt), (b.hf, b.wt));
    }

    #[test]
    fn a_picked_map_is_the_same_for_the_same_seed() {
        let p = pick(Geo::Ridges, Shape::Basin);
        let (a, b) = (generate_with(&cfg(), 11, &p, &map_cfg()), generate_with(&cfg(), 11, &p, &map_cfg()));
        assert_eq!(a.hf, b.hf);
        assert_eq!(a.spec, b.spec);
        assert_eq!(a.spec.geo.ridges.len(), 1, "a 96 m map has one ridge");
    }

    #[test]
    fn a_terraces_face_is_a_slope_with_short_cliffs_not_a_plumb_wall() {
        // Arrange: a map of plateaus in a basin, with its walls and terraces
        let c = cfg();
        let p = MapPick { size_m: Some(192), ..pick(Geo::Plateau, Shape::Basin) };
        for seed in 1..4 {
            // Act
            let land = generate_with(&c, seed, &p, &map_cfg());
            let n = land.n;
            let (mut pairs, mut steep, mut worst) = (0usize, 0usize, 0f32);
            for z in 0..n {
                for x in 0..n - 1 {
                    for j in [x + 1 + n * z, x + n * (z + 1)] {
                        let i = x + n * z;
                        if j >= n * n || land.wt[i] >= 0.0 || land.wt[j] >= 0.0 {
                            continue;
                        }
                        let d = (land.hf[i] - land.hf[j]).abs();
                        pairs += 1;
                        steep += usize::from(d > c.terrace_face as f32 + 0.05);
                        worst = worst.max(d);
                    }
                }
            }
            // Assert (design/terrain-rules.md T1.2): no drop over the cliffs' own, and the cliffs a small share
            assert!(worst <= c.terrace_cliff_face as f32 + 0.05, "seed {seed}: a drop of {worst} m in one metre");
            assert!((steep as f64 / pairs as f64) < 0.03, "seed {seed}: {steep} of {pairs} steeper than the face");
        }
    }

    #[test]
    fn a_basins_rim_is_no_circle_seen_from_above() {
        // Arrange: the rules in the data, and the same with no push, no swelling and a foot of one width
        let stray = |m: &MapCfg, seed: u32| {
            // a sector's size (160-224 m): on the tests' 96 m the rim runs off the map's sides
            let land = generate_with(&cfg(), seed, &MapPick { size_m: Some(192), ..pick(Geo::Plateau, Shape::Basin) }, m);
            let (edge, cast) = crate::world::checks::rim(&land);
            // the rim may run off the map's sides, where they are nearest the middle
            assert!(edge.len() * 3 > cast * 2, "most rays meet the wall: {} of {cast} on {} m", edge.len(), land.n);
            crate::world::checks::rim_stray(&edge, true)
        };
        let round = MapCfg { wall_warp_m: 0.0, wall_radius_vary: 0.0, wall_rim_min_m: 7.0, wall_rim_max_m: 7.0, ..map_cfg() };
        for seed in 1..9 {
            // Act
            let (rough, circle) = (stray(&map_cfg(), seed), stray(&round, seed));
            // Assert: the circle's edge strays from a circle only by the grid; the rule's (design/terrain-rules.md T1.2)
            // about ten times more
            assert!(circle < 0.02, "seed {seed}: the circle strays {circle}");
            assert!(rough > 0.04 && rough > 10.0 * circle, "seed {seed}: the rim strays {rough}, the circle {circle}");
        }
    }

    #[test]
    fn a_basin_is_ringed_by_its_rock_wall() {
        let land = generate_with(&cfg(), 5, &pick(Geo::River, Shape::Basin), &map_cfg());
        let n = land.n;
        // the corners are all wall, the middle none
        assert!(land.wall[0] > 0.99 && land.wall[n * n - 1] > 0.99);
        assert_eq!(land.wall[n / 2 + n * (n / 2)], 0.0);
        // the wall stands at least wall_height_m - 1 over the low ground (its level is one more terrace), at the corner
        // farthest from the river, which cuts its way through the wall to come in and go out (T3)
        let dry: Vec<f32> = (0..n * n).filter(|&i| land.wall[i] == 0.0 && land.wt[i] < 0.0).map(|i| land.hf[i]).collect();
        let low = dry.iter().copied().fold(f32::INFINITY, f32::min);
        let off = |x: usize, z: usize| {
            let [cx, cz] = land.frame.canon(x, z);
            dist_to(&land.river, cx, cz)
        };
        let (x, z) = [(0, 0), (n - 1, 0), (0, n - 1), (n - 1, n - 1)].into_iter().max_by(|a, b| off(a.0, a.1).total_cmp(&off(b.0, b.1))).unwrap();
        let corner = land.hf[x + n * z];
        assert!(corner > low + 6.0, "corner {corner} over the low ground {low}");
    }

    #[test]
    fn the_wide_river_has_two_fords() {
        // the river in a valley (T2) runs wide
        let p = MapPick { kind: Some("valley_river".into()), ..pick(Geo::River, Shape::Open) };
        let land = generate_with(&cfg(), 5, &p, &map_cfg());
        assert!(!land.river.is_empty(), "the river geography always has its river");
        assert_eq!(land.fords.len(), 2);
    }

    #[test]
    fn a_ridges_map_rises_on_its_ridge_off_the_passes() {
        let mut flat = cfg();
        flat.land_erosion = 0.0;
        flat.terrace_on = false;
        flat.river_chance = 0.0;
        let mut m = map_cfg();
        m.river_chance = 0.0;
        let p = pick(Geo::Ridges, Shape::Open);
        let land = generate_with(&flat, 3, &p, &m);
        let gs = &land.spec.geo;
        let fr = land.frame;
        // the highest raise of the ridge on the map shows in the land
        let (mut best, mut at) = (0.0, 0);
        for z in 0..land.n {
            for x in 0..land.n {
                let [cx, cz] = fr.canon(x, z);
                let r = gs.raise(cx, cz);
                if r > best {
                    best = r;
                    at = x + land.n * z;
                }
            }
        }
        assert!(best > 5.0, "the ridge stands {best} m somewhere");
        assert!(land.hf[at] > 5.0 + 4.0, "the land there is {} m", land.hf[at]);
    }

    #[test]
    fn a_valley_stands_between_its_rock_walls() {
        let mut c = cfg();
        c.map_size_m = 224;
        let p = MapPick { biome: Some("desert".into()), layout: None, geos: Some(vec![Geo::Ridges]), shape: Shape::Valley, size_m: Some(224), camps: None, sector: None, kind: None };
        let land = generate_with(&c, 1955, &p, &map_cfg());
        let n = land.n;
        let mean = |f: &dyn Fn(usize) -> bool| {
            let v: Vec<f32> = (0..n * n).filter(|&i| f(i) && land.wt[i] < 0.0).map(|i| land.hf[i]).collect();
            v.iter().sum::<f32>() / v.len().max(1) as f32
        };
        let (wall, floor) = (mean(&|i| land.wall[i] > 0.99), mean(&|i| land.wall[i] == 0.0));
        // the JS at 35266ce, the same picks and seed in its level test: walls 14.5 m over a floor of 9.8 m (the terraces
        // press the walls, which are most of the map's top 40 %, onto their levels)
        assert!(wall > floor + 3.5 && wall < floor + 8.0, "walls {wall} m over a floor of {floor} m");
    }

    /// A valley's river on a sector's size, with its walls and terraces.
    fn valley_river(seed: u32) -> Relief {
        let p = MapPick { biome: Some("forest".into()), size_m: Some(192), kind: Some("valley_river".into()), ..pick(Geo::River, Shape::Valley) };
        generate_with(&cfg(), seed, &p, &map_cfg())
    }

    #[test]
    fn the_river_enters_by_one_edge_and_leaves_by_another_never_rising() {
        for seed in 1..5 {
            // Act
            let land = valley_river(seed);
            let n = land.n;
            // Assert (design/terrain-rules.md T3): its water touches two of the map's sides, or two ends of one
            let wet = |x: usize, z: usize| land.wriv[x + n * z] != 0;
            let sides = [(0..n).any(|k| wet(0, k)), (0..n).any(|k| wet(n - 1, k)), (0..n).any(|k| wet(k, 0)), (0..n).any(|k| wet(k, n - 1))];
            assert!(sides.iter().filter(|s| **s).count() >= 2, "seed {seed}: the river touches the sides {sides:?}");
            // its level along the course only falls, one way or the other
            let lv: Vec<f32> = land
                .river
                .iter()
                .filter_map(|p| {
                    let (x, z) = land.frame.real(p[0], p[1]);
                    let i = x + n * z;
                    // real() keeps a cell inside the edge: the points off the map land away from their own
                    let c = land.frame.canon(x, z);
                    ((c[0] - p[0]).hypot(c[1] - p[1]) <= 1.0 && land.wriv[i] != 0).then_some(land.wt[i])
                })
                .collect();
            assert!(lv.len() > n / 2, "seed {seed}: the course is on the map");
            let down = lv.first() >= lv.last();
            for w in lv.windows(2) {
                let rise = if down { w[1] - w[0] } else { w[0] - w[1] };
                assert!(rise <= 0.02, "seed {seed}: the water rises {rise} m along its course");
            }
        }
    }

    #[test]
    fn the_rivers_banks_are_gentle_not_a_canyon() {
        let h = map_cfg().hydro;
        for seed in 1..5 {
            // Arrange, act
            let land = valley_river(seed);
            let n = land.n;
            // the dry cells within the bank's run of the river's water
            let near = |i: usize| {
                let (x, z) = ((i % n) as i64, (i / n) as i64);
                let r = h.bank_run_m as i64;
                (-r..=r).any(|dz| (-r..=r).any(|dx| {
                    let (a, b) = (x + dx, z + dz);
                    a >= 0 && b >= 0 && a < n as i64 && b < n as i64 && land.wriv[a as usize + n * b as usize] != 0 && (dx * dx + dz * dz) as f64 <= h.bank_run_m * h.bank_run_m
                }))
            };
            let (mut pairs, mut steep) = (0usize, 0usize);
            for z in 0..n - 1 {
                for x in 0..n - 1 {
                    let i = x + n * z;
                    if land.wriv[i] != 0 || !near(i) {
                        continue;
                    }
                    for j in [i + 1, i + n] {
                        if land.wriv[j] == 0 {
                            pairs += 1;
                            steep += usize::from((land.hf[i] - land.hf[j]).abs() > 0.2 + 0.05);
                        }
                    }
                }
            }
            // Assert (T3): the banks rise 10-20 % within their run; a few steps where a terrace or the valley's wall comes
            // down to them
            let share = steep as f64 / pairs.max(1) as f64;
            assert!(pairs > 200 && share < BANK_STEEP_SHARE, "seed {seed}: {steep} of {pairs} bank steps over 20 %");
        }
    }

    /// The share of steps steeper than 20 % allowed along the river's banks (terraces and valley walls that come down
    /// to them).
    const BANK_STEEP_SHARE: f64 = 0.05;

    #[test]
    fn a_plain_of_canals_has_straight_canals_of_still_water() {
        let p = MapPick { biome: Some("forest".into()), size_m: Some(192), kind: Some("plain_canals".into()), ..pick(Geo::Plateau, Shape::Open) };
        // Act
        let land = generate_with(&cfg(), 4, &p, &map_cfg());
        // Assert: a main canal across the way and its branches, straight by construction, and one level of water in all
        assert!(land.canals.len() >= 2, "{} canals", land.canals.len());
        assert!(land.river.is_empty(), "no river beside the canals");
        let wet: Vec<usize> = (0..land.hf.len()).filter(|&i| land.wriv[i] != 0).collect();
        assert!(wet.len() > 500, "{} canal cells", wet.len());
        let level = land.canals[0].level;
        for i in wet {
            assert!((land.wt[i] - level).abs() < 1e-4, "cell {i}: water at {} not {level}", land.wt[i]);
            assert!(land.hf[i] < land.wt[i], "cell {i}: the bed over the water");
        }
    }
}
