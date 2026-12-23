//! The map's sites (porting phase 9c; js/world.js `wgSites`, `buildOutpost`, `buildCamp`, `buildFortress` and
//! js/settle.js `siteBest`, `campScore`, `outpostScore`, `riseAt`, `offWay` @35266ce): the start and the exit (or the
//! Horde's fortress) on the frame's diagonal, the friendly outposts along the way near water (two on a map with no
//! sector; a campaign sector sets its own count), the raider camps on the high ground that looks down on the way
//! through; each pad flattened into the relief before the hollows fill and the columns are written. Then their
//! buildings: an outpost's three ruined houses, a camp's raider house, the fortress's four blocks round its yard.
//!
//! A camp's lookout is the campaign's (crate::campaign::sector, a post 3 m east and 7 m north of the camp); the
//! outposts' garage is not built.
// The JS's 6.28 and 3.14 are its own values, not TAU and PI: the same numbers make the same maps.
#![allow(clippy::approx_constant)]

use bevy::math::Vec2;

use super::{
    fine::{fm, jround},
    house::{self, House, Lived},
    noise::{LandRng, smooth},
    plot::{Plot, Prop, PropKind, Site, SiteKind},
    relief::{Relief, dist_to},
};

/// How many sites a map holds (js `wgSites` with no campaign sector: two outposts, `camp_count` camps, the fortress).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SiteCounts {
    /// Friendly outposts along the way (0, 1 or 2).
    pub outposts: u32,
    /// Raider camps.
    pub camps: u32,
    /// The map's far end is a sector's exit rather than the Horde's fortress.
    pub exit: bool,
    /// How much a camp likes the high ground (config.js `camp_high_k`).
    pub camp_high_k: f64,
}

/// How a canonical spot stands over the land round it (metres, + on a rise; js/settle.js `riseAt`).
fn rise_at(land: &Relief, cx: f64, cz: f64) -> f64 {
    let n = land.n;
    let (px, pz) = land.frame.real(cx, cz);
    let mut s = 0.0;
    for k in 0..12 {
        let a = f64::from(k) / 12.0 * 6.2832;
        let (qx, qz) = land.frame.real(cx + a.cos() * 14.0, cz + a.sin() * 14.0);
        s += f64::from(land.hf[qx + n * qz]);
    }
    f64::from(land.hf[px + n * pz]) - s / 12.0
}

/// How far a canonical point lies off the straight way from the start to the exit (js/settle.js `offWay`).
fn off_way(land: &Relief, cx: f64, cz: f64) -> f64 {
    let ([ax, az], [bx, bz]) = (land.frame.sc, land.frame.ec);
    let (dx, dz) = (bx - ax, bz - az);
    let t = (((cx - ax) * dx + (cz - az) * dz) / (dx * dx + dz * dz)).clamp(0.0, 1.0);
    (cx - ax - dx * t).hypot(cz - az - dz * t)
}

/// The best of `n` tries (js/settle.js `siteBest`): each try gives a candidate or none, the score ranks them (with a
/// little chance in it).
fn site_best(rng: &mut LandRng, n: u32, mut try_one: impl FnMut(&mut LandRng) -> Option<(f64, f64)>, score: impl Fn(f64, f64) -> f64) -> Option<(f64, f64)> {
    let (mut best, mut bs) = (None, -1e9);
    for _ in 0..n {
        let Some(c) = try_one(rng) else { continue };
        let s = score(c.0, c.1) + rng.next_f64() * 1.2;
        if s > bs {
            bs = s;
            best = Some(c);
        }
    }
    best
}

/// How far an outpost and a camp keep from a stream, cells (Chebyshev): the pad the roads flatten again
/// ([`Site::pad_r`]: 17 and 9) and its 6-cell skirt, and a cell more.
const OUTPOST_STREAM_CLEAR: i32 = 24;
/// See [`OUTPOST_STREAM_CLEAR`].
const CAMP_STREAM_CLEAR: i32 = 16;
/// An outpost's pad, cells each side of its centre (`Site::pad_r`), kept off the water.
const OUTPOST_PAD: i32 = 17;
/// A camp's pad, the same.
const CAMP_PAD: i32 = 9;
/// How far beyond a pad's edge the water is weighed against the pad's height, cells.
const PAD_WATER_REACH: i32 = 12;
/// The cells a road takes to come down a metre (relax's rule M4b in roads.rs).
const ROAD_GRADE_CELLS: f32 = 2.0;

/// Whether a canonical spot suits a site (js `wgSites`'s `okSpot`): inside the map, not under the walls, off the
/// river, the lakes, the mesa and the ridges, `stream_d` cells from the streams (the pad and its skirt, as the roads
/// flatten them again), no water planned under its pad (`pad` cells round it, and a margin), and `min_d` from every
/// site in `avoid`.
fn ok_spot(land: &Relief, cx: f64, cz: f64, avoid: &[Site], min_d: f64, stream_d: i32, pad: i32) -> bool {
    let n = land.n as i32;
    let (rx, rz) = land.frame.real(cx, cz);
    let (rx, rz) = (rx as i32, rz as i32);
    if rx < 14 || rz < 14 || rx > n - 14 || rz > n - 14 {
        return false;
    }
    if land.wall[rx as usize + land.n * rz as usize] > 0.0 {
        return false;
    }
    let wide = land.spec.geos.iter().any(|g| g.id() == "river") && !land.river.is_empty();
    let rd = if land.river.is_empty() { 1e9 } else { dist_to(&land.river, cx, cz) };
    if rd < 12.0 || (wide && rd < 17.0) {
        return false;
    }
    // the pad and its edge on dry ground: a river bending as wide as the game's (the director's rule) reaches under a
    // pad its line keeps 12 m off
    let m = pad + 3;
    // and, for an outpost (whose road comes down to the water beside it), the water beyond low enough under the pad
    // for that road to reach it at the roads' grade (M4b: 1 m every 2 cells): the river's banks run gentle and low
    // (T3), so an outpost by them stands over them
    let h0 = land.hf[rx as usize + land.n * rz as usize];
    let reach = m + PAD_WATER_REACH;
    for z in (rz - reach).max(0)..=(rz + reach).min(n - 1) {
        for x in (rx - reach).max(0)..=(rx + reach).min(n - 1) {
            let w = land.wt[(x + n * z) as usize];
            if w < 0.0 {
                continue;
            }
            let d = (x - rx).abs().max((z - rz).abs()) - pad;
            if d <= 3 || (pad >= OUTPOST_PAD && (h0 - w) * ROAD_GRADE_CELLS > d as f32) {
                return false;
            }
        }
    }
    if land.lakes.iter().any(|l| (cx - l.x).hypot(cz - l.z) < l.r + 10.0) {
        return false;
    }
    // off the streams (map redesign, phase 1): a pad and its skirt never sit in a stream's bed
    if land.streams.iter().any(|s| s.cells.iter().any(|c| (c[0] - rx).abs().max((c[1] - rz).abs()) < stream_d)) {
        return false;
    }
    if !land.mesa.is_empty() && dist_to(&land.mesa, cx, cz) < 15.0 {
        return false;
    }
    if land.spec.geo.block(cx, cz) {
        return false;
    }
    avoid.iter().all(|a| (cx - a.cx).hypot(cz - a.cz) >= min_d)
}

/// T6 and T8 (phase 5): how a site's place is chosen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlaceRules {
    /// The most earth cut away under a pad, uphill, metres (T8) ...
    pub cut_m: f64,
    /// ... and the most a stone base raises it, downhill, metres (T8): a pad's ground ranging more than both is vetoed.
    pub base_m: f64,
    /// How far the start and the exit may move off their corner of the way to find level ground, metres.
    pub end_r_m: f64,
    /// How much the score likes level ground: this times the share of the T8 limits the pad's ground uses.
    pub flat_k: f64,
}

/// What the choice of the sites' places did (T6, T11): the observations, not a verdict.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PlaceStats {
    /// Candidate places vetoed because their ground ranges more than T8's cut and base.
    pub vetoed_slope: u32,
    /// Candidate places vetoed for anything else: water, walls, ridges, the map's edge, other sites.
    pub vetoed_other: u32,
    /// Outposts and camps left out: every candidate was vetoed.
    pub left_out: u32,
    /// Sites standing on ground beyond T8's limits all the same: the start or the exit, which every map has.
    pub steep: u32,
}

/// The lowest, the highest and the mean of the ground under a pad, `r` cells each side of (x, z).
fn footprint(land: &Relief, x: i32, z: i32, r: i32) -> (f64, f64, f64) {
    let n = land.n as i32;
    let (mut lo, mut hi, mut sum, mut cnt) = (f64::INFINITY, f64::NEG_INFINITY, 0.0, 0.0);
    for zz in (z - r).max(0)..=(z + r).min(n - 1) {
        for xx in (x - r).max(0)..=(x + r).min(n - 1) {
            let h = f64::from(land.hf[(xx + n * zz) as usize]);
            lo = lo.min(h);
            hi = hi.max(h);
            sum += h;
            cnt += 1.0;
        }
    }
    (lo, hi, sum / f64::max(cnt, 1.0))
}

/// The share of T8's limits a pad at canonical (cx, cz) uses, and its level, the ground's mean kept within the cut
/// above and the base below: `None` when the ground ranges more than both together (the veto).
fn fit(land: &Relief, cx: f64, cz: f64, pad: i32, pr: &PlaceRules) -> (f64, Option<f64>) {
    let (x, z) = land.frame.real(cx, cz);
    let (lo, hi, mean) = footprint(land, x as i32, z as i32, pad);
    let span = pr.cut_m + pr.base_m;
    let used = (hi - lo) / span.max(0.01);
    (used, (hi - lo <= span).then(|| mean.clamp(hi - pr.cut_m, lo + pr.base_m)))
}

/// The start's or the exit's place (T6): its corner of the way if its ground is level enough for T8, else the most
/// level spot within `end_r_m` that is, nearer the corner first; with none, the most level one, counted as steep.
fn end_spot(land: &Relief, corner: [f64; 2], pad: i32, pr: &PlaceRules, st: &mut PlaceStats) -> [f64; 2] {
    let n = land.n as i32;
    let mut cands = vec![corner];
    let rings = (pr.end_r_m / 4.0).floor() as i32;
    for k in 1..=rings {
        let r = f64::from(k) * 4.0;
        let m = 6 * k;
        for j in 0..m {
            let a = f64::from(j) / f64::from(m) * std::f64::consts::TAU;
            cands.push([corner[0] + a.cos() * r, corner[1] + a.sin() * r]);
        }
    }
    let (mut best, mut bs) = (None, f64::NEG_INFINITY);
    let (mut flat, mut fu) = (corner, f64::INFINITY);
    for c in cands {
        let (x, z) = land.frame.real(c[0], c[1]);
        let (x, z) = (x as i32, z as i32);
        // on the map, off the walls, no water under the pad
        let dry = ((z - pad - 3).max(0)..=(z + pad + 3).min(n - 1)).all(|zz| ((x - pad - 3).max(0)..=(x + pad + 3).min(n - 1)).all(|xx| land.wt[(xx + n * zz) as usize] < 0.0));
        if x < 2 || z < 2 || x > n - 3 || z > n - 3 || land.wall[x as usize + land.n * z as usize] > 0.0 || !dry {
            st.vetoed_other += 1;
            continue;
        }
        let (used, lv) = fit(land, c[0], c[1], pad, pr);
        if used < fu {
            (flat, fu) = (c, used);
        }
        if lv.is_none() {
            st.vetoed_slope += 1;
            continue;
        }
        let s = -used * pr.flat_k - (c[0] - corner[0]).hypot(c[1] - corner[1]) / pr.end_r_m.max(1.0);
        if s > bs {
            (best, bs) = (Some(c), s);
        }
    }
    best.unwrap_or_else(|| {
        st.steep += 1;
        flat
    })
}

/// Places the map's sites and flattens their pads into the relief (js/world.js `wgSites`; T6 and T8, phase 5). Every
/// candidate place is vetoed when it fails `ok_spot` or when its ground ranges more than T8's cut and base allow, and
/// the rest are ranked by their score: the JS's (water for an outpost, high ground and the way for a camp) and level
/// ground. Returns them, the start first, then the exit or the fortress, the outposts, the camps (nearest the start
/// first), and what the choice did.
pub fn place(land: &mut Relief, c: &SiteCounts, rng: &mut LandRng, water_level_m: f64, pr: &PlaceRules) -> (Vec<Site>, PlaceStats) {
    let n = land.n as i32;
    let fr = land.frame;
    let mut st = PlaceStats::default();
    let place_at = |cx: f64, cz: f64, kind: SiteKind| {
        let (x, z) = fr.real(cx.round(), cz.round());
        Site { kind, x: x as i32, z: z as i32, cx, cz, g: 0 }
    };
    let end_kind = if c.exit { SiteKind::Exit } else { SiteKind::Fortress };
    let pad_of = |k: SiteKind| Site { kind: k, x: 0, z: 0, cx: 0.0, cz: 0.0, g: 0 }.pad_r();
    let s0 = end_spot(land, fr.sc, pad_of(SiteKind::Start), pr, &mut st);
    let e0 = end_spot(land, fr.ec, pad_of(end_kind), pr, &mut st);
    let mut placed = vec![place_at(s0[0], s0[1], SiteKind::Start), place_at(e0[0], e0[1], end_kind)];
    let (sc, ec) = (fr.sc, fr.ec);
    // outposts along the way, near water on dry level ground
    let ts: &[f64] = match c.outposts {
        0 => &[],
        1 => &[0.5],
        _ => &[0.3, 0.68],
    };
    for &t in ts {
        let mut k = 0;
        let land_r: &Relief = land;
        let avoid = placed.clone();
        let (mut vs, mut vo) = (0u32, 0u32);
        let try_one = |rng: &mut LandRng| {
            while k < 200 {
                let off = (rng.next_f64() - 0.5) * (60.0 + f64::from(k));
                let along = (rng.next_f64() - 0.5) * (f64::from(k) * 0.3).min(40.0);
                let cx = sc[0] + (ec[0] - sc[0]) * t + off * 0.7 + along;
                let cz = sc[1] + (ec[1] - sc[1]) * t - off * 0.7 + along;
                k += 1;
                if !ok_spot(land_r, cx, cz, &avoid, 26.0, OUTPOST_STREAM_CLEAR, OUTPOST_PAD) {
                    vo += 1;
                } else if fit(land_r, cx, cz, OUTPOST_PAD, pr).1.is_none() {
                    vs += 1;
                } else {
                    return Some((cx, cz));
                }
            }
            None
        };
        let score = |cx: f64, cz: f64| {
            let mut dw = if land_r.river.is_empty() { 99.0 } else { dist_to(&land_r.river, cx, cz) };
            for l in &land_r.lakes {
                dw = dw.min((cx - l.x).hypot(cz - l.z) - l.r);
            }
            -(dw.min(60.0) - 24.0).abs() / 12.0 - rise_at(land_r, cx, cz).abs() * 0.3 - fit(land_r, cx, cz, OUTPOST_PAD, pr).0 * pr.flat_k
        };
        let got = site_best(rng, 8, try_one, score);
        (st.vetoed_slope, st.vetoed_other) = (st.vetoed_slope + vs, st.vetoed_other + vo);
        match got {
            Some((cx, cz)) => placed.push(place_at(cx, cz, SiteKind::Outpost)),
            None => st.left_out += 1,
        }
    }
    // camps, the first close to the start: raiders hold the high ground that looks down on the way through
    let mut camps: Vec<Site> = Vec::new();
    for k in 0..c.camps {
        let land_r: &Relief = land;
        let avoid: Vec<Site> = placed.iter().chain(camps.iter()).copied().collect();
        let (vs, vo) = (std::cell::Cell::new(0u32), std::cell::Cell::new(0u32));
        let camp_try = |rng: &mut LandRng, first: bool| -> Option<(f64, f64)> {
            for _ in 0..40 {
                let (cx, cz) = if first {
                    let a = std::f64::consts::FRAC_PI_4 + (rng.next_f64() - 0.5) * 0.9;
                    let d = 54.0 + rng.next_f64() * 8.0;
                    (sc[0] + a.cos() * d, sc[1] + a.sin() * d)
                } else {
                    let (x, z) = (16.0 + rng.next_f64() * f64::from(n - 32), 16.0 + rng.next_f64() * f64::from(n - 32));
                    let q = fr.canon(x as usize, z as usize);
                    (q[0], q[1])
                };
                if (cx - sc[0]).hypot(cz - sc[1]) < 50.0 || (cx - ec[0]).hypot(cz - ec[1]) < 30.0 || !ok_spot(land_r, cx, cz, &avoid, 24.0, CAMP_STREAM_CLEAR, CAMP_PAD) {
                    vo.set(vo.get() + 1);
                    continue;
                }
                if fit(land_r, cx, cz, CAMP_PAD, pr).1.is_none() {
                    vs.set(vs.get() + 1);
                    continue;
                }
                return Some((cx, cz));
            }
            None
        };
        let score = |cx: f64, cz: f64| rise_at(land_r, cx, cz) * c.camp_high_k - off_way(land_r, cx, cz) / 25.0 - fit(land_r, cx, cz, CAMP_PAD, pr).0 * pr.flat_k;
        let got = site_best(rng, if k > 0 { 14 } else { 8 }, |rng| camp_try(rng, k == 0), score).or_else(|| site_best(rng, 8, |rng| camp_try(rng, false), score));
        (st.vetoed_slope, st.vetoed_other) = (st.vetoed_slope + vs.get(), st.vetoed_other + vo.get());
        match got {
            Some((cx, cz)) => camps.push(place_at(cx, cz, SiteKind::Camp)),
            None => st.left_out += 1,
        }
    }
    // the camps nearest the start first
    camps.sort_by(|a, b| (a.cx - sc[0]).hypot(a.cz - sc[1]).total_cmp(&(b.cx - sc[0]).hypot(b.cz - sc[1])));
    placed.extend(camps);
    // flatten each site: its pad at the ground's mean kept within T8's cut and base (high ground stays high), the land
    // round it eased onto it
    for s in &mut placed {
        let r = match s.kind {
            SiteKind::Fortress => 18,
            SiteKind::Camp => 9,
            _ => 11,
        };
        let (lo, hi, mean) = footprint(land, s.x, s.z, s.pad_r());
        let level = if hi - lo <= pr.cut_m + pr.base_m { mean.clamp(hi - pr.cut_m, lo + pr.base_m) } else { mean };
        let target = level.min(24.0).max(water_level_m + 2.0);
        for dz in -r - 7..=r + 7 {
            for dx in -r - 7..=r + 7 {
                let (x, z) = (s.x + dx, s.z + dz);
                if x < 0 || z < 0 || x >= n || z >= n {
                    continue;
                }
                let k = smooth(f64::from(r + 7), f64::from(r), f64::from(dx).hypot(f64::from(dz)));
                let i = (x + n * z) as usize;
                land.hf[i] = (f64::from(land.hf[i]) + (target - f64::from(land.hf[i])) * k) as f32;
            }
        }
        s.g = jround(target);
    }
    (placed, st)
}

/// A friendly outpost: three ruined houses in its corners, their doors to the yard (js `buildOutpost`).
pub fn build_outpost(p: &mut Plot, s: Site) {
    // the corners no road crosses
    let n = p.n;
    let corners: Vec<(i32, i32)> = [(-9, -9), (5, -9), (-9, 5), (5, 5)]
        .into_iter()
        .filter(|&(a, b)| {
            !(-1..=4).any(|dz| (-1..=5).any(|dx| {
                let (x, z) = (s.x + a + dx, s.z + b + dz);
                p.in_map(x, z) && p.road.get((x + n * z) as usize).is_some_and(|&r| r != 0)
            }))
        })
        .take(3)
        .collect();
    for (k, (a, b)) in corners.into_iter().enumerate() {
        let ruin = 0.3 + p.r() * 0.3;
        let o = House {
            name: "avamposto",
            lived: Some(Lived::Folk),
            wall: if k == 1 { fm::PLAST } else { fm::CONC },
            corner: Some(fm::CONC),
            face: [0.0, if b < 0 { 1.0 } else { -1.0 }],
            ruin: Some(ruin),
            ..Default::default()
        };
        // T8 (phase 9): the corner houses stand past the pad's round core, each on its own levelled footprint
        p.level_ground(s.x + a, s.z + b, 5, 4, s.g, 1);
        house::build(p, s.x + a, s.z + b, 5, 4, s.g, &o);
    }
    // barrels and crates in the yard
    let (x, z, g) = (f64::from(s.x), f64::from(s.z), s.g);
    for k in 0..4 {
        let col = if k % 2 == 1 { 0x56693a } else { 0x8e4b27 };
        p.props.push(on_ground(PropKind::Barrel, x - 3.0 + f64::from(k) * 0.9, g, z + 3.5 + f64::from(k % 2) * 0.8, Some(col)));
    }
    p.props.push(on_ground(PropKind::Crate, x + 3.5, g, z - 3.5, None));
    p.props.push(on_ground(PropKind::Crate, x + 4.4, g, z - 3.3, None));
}

/// A prop standing on the ground at height `g` (js `addProp(kind, x, g, z, { ay: g - 1, crush: true, col })`).
fn on_ground(kind: PropKind, x: f64, g: i32, z: f64, col: Option<u32>) -> Prop {
    let mut b = Prop::new(kind, x, f64::from(g), z);
    b.anchor[1] = g - 1;
    b.crush = !matches!(kind, PropKind::Fire);
    b.col = col;
    b
}

/// A raider camp: one raider house in the middle of its ring (js `buildCamp`).
pub fn build_camp(p: &mut Plot, s: Site) {
    let ruin = 0.35 + p.r() * 0.3;
    let o = House { name: "campo dei predoni", lived: Some(Lived::Raid), wall: fm::CONC, corner: Some(fm::CONC), face: [0.0, 1.0], ruin: Some(ruin), ..Default::default() };
    house::build(p, s.x - 2, s.z - 2, 5, 5, s.g, &o);
    // its two fires
    let (x, z) = (f64::from(s.x), f64::from(s.z));
    p.props.push(on_ground(PropKind::Fire, x + 4.5, s.g, z + 3.5, None));
    p.props.push(on_ground(PropKind::Fire, x - 3.5, s.g, z + 3.5, None));
}

/// The radio post's spot's side, cells: the post comes in play as a vehicle 3.2 m round (`[unit.depot] radius_m`).
const POST_PAD: i32 = 7;
/// How far its way out runs beyond it, cells.
const POST_WAY: i32 = 9;
/// The farthest the radio post's spot's middle stands from its camp's, metres (the post set down by the camp's middle
/// before came to rest 5.7 to 7 m off it).
const POST_FAR_M: f32 = 7.3;
/// The farthest a round spot's middle stands from its camp's ([`round_pad`]), metres: on a side of the house's corner a
/// disc clears it only that far out.
const ROUND_FAR_M: f32 = 7.9;

/// The raiders' camps' spots for the Horde's radio post ([`super::kit::Made::posts`], by the camps' order, four at
/// most), for the camps `now` picks that have none yet: `POST_PAD` cells a side whose middle stands 7 m from the
/// camp's, a cell beyond its house (5 by 5) toward +z, else -z, +x, -x, slid a cell or two along that side; then
/// against the house, slid up to four, its middle never more than [`POST_FAR_M`] off; with none, a round one
/// ([`round_pad`]). On no other structure's cells or spot (one may touch it), no road, water, prop or depot's reach,
/// its ground within a metre; levelled to its middle's ground, kept and stood on, and left out of every other
/// structure's spot ([`Plot::flats`]), and so is the way out from it, `POST_WAY` cells straight on beyond it with
/// nothing built or standing on them but a yard's wall or fence or sandbags and their ground no more than a metre over
/// the spot's (the tank reaches it and hits it). A camp with none keeps the post where the game set it down before.
pub fn post_pads(p: &mut Plot, out: &mut [Option<[i32; 2]>; 4], now: impl Fn(&Site) -> bool) {
    let camps: Vec<Site> = p.sites.iter().filter(|s| s.kind == SiteKind::Camp).copied().collect();
    for (k, s) in camps.into_iter().take(out.len()).enumerate() {
        if out[k].is_some() || !now(&s) {
            continue;
        }
        // (each with its way out: the cells beyond it, away from the house)
        let w = POST_WAY;
        // (a cell off the house's side, slid along it a cell or two; then against it, slid up to four: its middle
        // never more than POST_FAR_M from the camp's)
        let p_ = POST_PAD;
        let spots: Vec<((i32, i32), [i32; 4])> = [(4, 2), (3, 4)]
            .into_iter()
            .flat_map(|(d, r)| [0].into_iter().chain((1..=r).flat_map(|k| [-k, k])).map(move |o| (d, o)))
            .flat_map(|(d, o)| [((s.x - 3 + o, s.z + d), [s.x - 3 + o, s.z + d + p_, p_, w]), ((s.x - 3 + o, s.z - d - p_ + 1), [s.x - 3 + o, s.z - d - p_ + 1 - w, p_, w]), ((s.x + d, s.z - 4 + o), [s.x + d + p_, s.z - 4 + o, w, p_]), ((s.x - d - p_ + 1, s.z - 4 + o), [s.x - d - p_ + 1 - w, s.z - 4 + o, w, p_])])
            .filter(|&((x0, z0), _)| ((x0 + p_ / 2 - s.x).pow(2) + (z0 + p_ / 2 - s.z).pow(2)) as f32 <= POST_FAR_M * POST_FAR_M)
            .collect();
        // (no other structure's spot on it, though one may touch it: the cage's beside it leaves room for both)
        let open = |p: &Plot, x0: i32, z0: i32| {
            let (x1, z1) = (x0 + POST_PAD, z0 + POST_PAD);
            let cells = || (z0..z1).flat_map(move |z| (x0..x1).map(move |x| (x, z)));
            x0 >= 2 && z0 >= 2 && x1 <= p.n - 2 && z1 <= p.n - 2
                && !p.flats.iter().any(|&[fx, fz, fw, fd, _]| x0 < fx + fw && fx < x1 && z0 < fz + fd && fz < z1)
                && cells().all(|(x, z)| { let i = p.idx(x, z); p.sown[i] == 0 && p.road[i] == 0 && p.land.wt[i] < 0.0 && !p.bld[i] && !p.stand[i] && !p.keep[i] })
                && { let (lo, hi) = cells().map(|(x, z)| p.ground(x, z)).fold((i32::MAX, i32::MIN), |(l, h), g| (l.min(g), h.max(g))); hi - lo <= 1 }
                && !p.props.iter().any(|q| (f64::from(x0)..f64::from(x0 + POST_PAD)).contains(&q.at[0]) && (f64::from(z0)..f64::from(z0 + POST_PAD)).contains(&q.at[2]))
                && super::modular::off_depots(p, x0, z0, POST_PAD, POST_PAD)
        };
        // (and the way out bare: nothing built or standing on it but what is low, a yard's wall or fence, sandbags,
        // its ground no more than a metre over the spot's)
        let low = |p: &Plot, i: usize| p.sown[i] == 0 || p.structs.get(p.sown[i] as usize - 1).is_some_and(|f| ["muro di cinta", "staccionata", "sacchi di sabbia"].contains(&f.name.as_str()));
        let bare = |p: &Plot, x0: i32, z0: i32, [wx, wz, ww, wd]: [i32; 4]| {
            let g = p.ground(x0 + POST_PAD / 2, z0 + POST_PAD / 2);
            (wz..wz + wd).all(|z| (wx..wx + ww).all(|x| p.in_map(x, z) && { let i = p.idx(x, z); low(p, i) && !p.bld[i] && !p.stand[i] && p.ground(x, z) <= g + 1 }))
        };
        let Some(((x0, z0), way)) = spots.into_iter().find(|&((x, z), w)| open(p, x, z) && bare(p, x, z, w)) else {
            out[k] = round_pad(p, &s);
            continue;
        };
        let g = p.ground(x0 + POST_PAD / 2, z0 + POST_PAD / 2);
        p.level_ground(x0, z0, POST_PAD, POST_PAD, g, 1);
        for z in z0..z0 + POST_PAD {
            for x in x0..x0 + POST_PAD {
                let i = p.idx(x, z);
                p.keep[i] = true;
                p.stand[i] = true;
            }
        }
        p.flats.push([x0, z0, POST_PAD, POST_PAD, g]);
        p.flats.push([way[0], way[1], way[2], way[3], super::modular::KEEP_OFF]);
        out[k] = Some([x0 + POST_PAD / 2, z0 + POST_PAD / 2]);
    }
}

/// A camp's radio post's spot when no square one is free round its house: the disc the vehicle turns in (3.5 m round
/// its middle, its model's corners 3.2 m off) on any side of the camp, its middle 5.5 to [`ROUND_FAR_M`] from the
/// camp's, the nearest to 7 m first; nothing built, kept, standing or levelled for another on it, no prop, road or
/// water, its ground within a metre, off the depots; the way out from it, away from the camp, bare 3 cells wide for 9 m
/// and kept off by every other structure for 16. Its cells levelled one by one (a square round it would cut the
/// house's corner), kept and stood on, and the ring round it levelled where nothing stands, else at its height already. Returns its middle cell.
fn round_pad(p: &mut Plot, s: &Site) -> Option<[i32; 2]> {
    const R2: i32 = 12;
    let disc: Vec<(i32, i32)> = (-3..=3).flat_map(|b| (-3..=3).map(move |a| (a, b))).filter(|(a, b)| a * a + b * b <= R2).collect();
    // (the ring round it its ground meets: levelled too where nothing stands, else already at its height)
    let ring: Vec<(i32, i32)> = (-4..=4).flat_map(|b| (-4..=4).map(move |a| (a, b))).filter(|(a, b)| (R2 + 1..=18).contains(&(a * a + b * b))).collect();
    let free = |p: &Plot, x: i32, z: i32, g: i32| p.in_map(x, z) && { let i = p.idx(x, z); p.sown[i] == 0 && p.road[i] == 0 && p.land.wt[i] < 0.0 && !p.bld[i] && !p.stand[i] && !p.keep[i] && (p.ground(x, z) - g).abs() <= 1 };
    let mut at: Vec<(i32, i32)> = (-8..=8).flat_map(|dz| (-8..=8).map(move |dx| (dx, dz))).filter(|&(dx, dz)| { let d = ((dx * dx + dz * dz) as f32).sqrt(); (5.5..=ROUND_FAR_M).contains(&d) }).collect();
    at.sort_by_key(|&(dx, dz)| ((((dx * dx + dz * dz) as f32).sqrt() - 7.0).abs() * 100.0) as i32);
    let low = |p: &Plot, i: usize| p.sown[i] == 0 || p.structs.get(p.sown[i] as usize - 1).is_some_and(|f| ["muro di cinta", "staccionata", "sacchi di sabbia"].contains(&f.name.as_str()));
    let in_flat = |p: &Plot, x: i32, z: i32| p.flats.iter().any(|&[fx, fz, fw, fd, _]| (fx..fx + fw).contains(&x) && (fz..fz + fd).contains(&z));
    let (cx, cz) = at.into_iter().map(|(dx, dz)| (s.x + dx, s.z + dz)).find(|&(cx, cz)| {
        let g = p.ground(cx, cz);
        let fits = disc.iter().all(|&(a, b)| {
            let (x, z) = (cx + a, cz + b);
            x >= 2 && z >= 2 && x < p.n - 2 && z < p.n - 2 && { let i = p.idx(x, z); p.sown[i] == 0 && p.road[i] == 0 && p.land.wt[i] < 0.0 && !p.bld[i] && !p.stand[i] && !p.keep[i] && (p.ground(x, z) - g).abs() <= 1 } && !in_flat(p, x, z)
        });
        let met = ring.iter().all(|&(a, b)| { let (x, z) = (cx + a, cz + b); (free(p, x, z, g) && !in_flat(p, x, z)) || p.in_map(x, z) && (p.land.hf[p.idx(x, z)] - g as f32).abs() < 0.05 });
        let (mx, mz) = (f64::from(cx) + 0.5, f64::from(cz) + 0.5);
        let u = Vec2::new((cx - s.x) as f32, (cz - s.z) as f32).normalize();
        let way = (3..=9).all(|t| (-1..=1).all(|l| {
            let q = Vec2::new(cx as f32 + 0.5, cz as f32 + 0.5) + u * t as f32 + u.perp() * l as f32;
            let (x, z) = (q.x.floor() as i32, q.y.floor() as i32);
            p.in_map(x, z) && { let i = p.idx(x, z); low(p, i) && !p.bld[i] && !p.stand[i] && p.ground(x, z) <= g + 1 }
        }));
        fits && met && way && !p.props.iter().any(|q| (q.at[0] - mx).hypot(q.at[2] - mz) < 4.0) && super::modular::off_depots(p, cx - 3, cz - 3, 7, 7)
    })?;
    let g = p.ground(cx, cz);
    for &(a, b) in &disc {
        let i = p.idx(cx + a, cz + b);
        p.land.hf[i] = g as f32;
        p.keep[i] = true;
        p.stand[i] = true;
        p.flats.push([cx + a, cz + b, 1, 1, g]);
    }
    for &(a, b) in &ring {
        let (x, z) = (cx + a, cz + b);
        if free(p, x, z, g) && !in_flat(p, x, z) {
            let i = p.idx(x, z);
            p.land.hf[i] = g as f32;
        }
    }
    let u = Vec2::new((cx - s.x) as f32, (cz - s.z) as f32).normalize();
    for t in (4..=16).step_by(2) {
        let q = Vec2::new(cx as f32 + 0.5, cz as f32 + 0.5) + u * t as f32;
        p.flats.push([q.x.floor() as i32 - 1, q.y.floor() as i32 - 1, 3, 3, super::modular::KEEP_OFF]);
    }
    Some([cx, cz])
}

/// The raiders' camps' tents, once everything else round them is built ([`build_all`] builds the camps, the lots and
/// the rest come after): a Horde quarters tent, its model 8 by 5.5 m (crate::presentation::horde_structures_view), on
/// the first spot of 8 by 6 cells round the camp's house (5 by 5) that nothing else takes, its door toward the house:
/// 2 cells off its side, then 5, 8 and 11, east, west, behind and in front, level with the house or a side's half
/// further along either way; with none, no tent. With `posts` (the map keeps the radio post's spots,
/// [`post_pads`]), none by a camp with no spot for the post.
pub fn camp_tents(p: &mut Plot, posts: Option<&[Option<[i32; 2]>; 4]>) {
    use std::f64::consts::{FRAC_PI_2, PI};
    let camps: Vec<Site> = p.sites.iter().filter(|s| s.kind == SiteKind::Camp).copied().collect();
    for (k, s) in camps.into_iter().enumerate() {
        // (none by a camp of a map that keeps the radio post's spots and has none for it: the post comes to rest out
        // from the camp's middle as it did, where the tent would stand)
        if posts.is_some_and(|ps| k < ps.len() && ps[k].is_none()) {
            continue;
        }
        let mut spots = Vec::new();
        for gap in [2, 5, 8, 11] {
            for along in [0, -6, 6] {
                spots.push((s.x + 3 + gap, s.z - 4 + along, 6, 8, -FRAC_PI_2));
                spots.push((s.x - 8 - gap, s.z - 4 + along, 6, 8, FRAC_PI_2));
                spots.push((s.x - 4 + along, s.z - 8 - gap, 8, 6, 0.0));
                spots.push((s.x - 4 + along, s.z + 3 + gap, 8, 6, PI));
            }
        }
        if let Some((tx, tz, w, d, yaw)) = spots.into_iter().find(|&(tx, tz, w, d, _)| super::modular::clear_spot(p, tx, tz, w, d)) {
            super::modular::structure(p, PropKind::HordeTent, tx, tz, w, d, 0.0, yaw, [8.0, 2.8, 5.5]);
        }
    }
}

/// A sector's exit (js `buildExit`): a dashed yellow ring on the ground 7.5 to 9 m out, and at its four corners a
/// post of metal and hazard stripes with a green light on top, none on a road.
pub fn build_exit(p: &mut Plot, s: Site) {
    for dz in -9i32..=9 {
        for dx in -9i32..=9 {
            let d = f64::from(dx).hypot(f64::from(dz));
            // dashed: every other quarter radian
            if !(7.5..=9.0).contains(&d) || (((f64::from(dz).atan2(f64::from(dx)) + 7.0) * 4.0) as i32) % 2 == 1 {
                continue;
            }
            let (x, z) = (s.x + dx, s.z + dz);
            if !p.in_map(x, z) {
                continue;
            }
            let t = p.col_top(x, z);
            if t > 1 {
                let mut m = Prop::new(PropKind::Paint, f64::from(x) + 0.5, f64::from(t) - 0.01, f64::from(z) + 0.5);
                m.anchor[1] = t - 1;
                p.props.push(m);
            }
        }
    }
    let n = p.n;
    for (a, b) in [(-7, -7), (7, -7), (-7, 7), (7, 7)] {
        let (x, z) = (s.x + a, s.z + b);
        if !p.in_map(x, z) || p.road.get((x + n * z) as usize).is_some_and(|&r| r != 0) {
            continue;
        }
        let t = p.col_top(x, z);
        for y in 0..4 {
            p.put(x, t + y, z, if y % 2 == 1 { fm::STRIPE } else { fm::METAL });
        }
        let mut l = Prop::new(PropKind::Beacon, f64::from(x) + 0.5, f64::from(t + 4), f64::from(z) + 0.5);
        l.anchor = [x, t + 3, z];
        p.props.push(l);
    }
}

/// The Horde's fortress: four ruined blocks of flats round its yard, their doors to the yard (js `buildFortress`).
pub fn build_fortress(p: &mut Plot, s: Site) {
    for (ax, az) in [(-1, -1), (1, -1), (-1, 1), (1, 1)] {
        let (w, d) = (7, 7);
        let x0 = if ax < 0 { s.x - 13 } else { s.x + 6 };
        let z0 = if az < 0 { s.z - 13 } else { s.z + 6 };
        p.level_ground(x0, z0, w, d, s.g, 1);
        let ruin = 0.35 + p.r() * 0.25;
        let o = House {
            name: "fortezza",
            lived: Some(Lived::Raid),
            wall: fm::CONC,
            corner: Some(fm::CONC),
            floors: 3,
            face: [f64::from(-ax), f64::from(-az)],
            ruin: Some(ruin),
            ..Default::default()
        };
        house::build(p, x0, z0, w, d, s.g, &o);
    }
}

/// The sites' buildings (js/world.js `wgStructures`): the start's outpost (a map with no campaign sector), the
/// outposts, the camps, the fortress.
pub fn build_all(p: &mut Plot, campaign: bool) {
    let sites = p.sites.clone();
    for &s in &sites {
        match s.kind {
            SiteKind::Start if !campaign => build_outpost(p, s),
            SiteKind::Outpost => build_outpost(p, s),
            SiteKind::Camp => build_camp(p, s),
            SiteKind::Fortress => build_fortress(p, s),
            SiteKind::Exit => build_exit(p, s),
            SiteKind::Start => {}
        }
    }
    // friendly outposts keep their roads open: nothing of theirs stands on a road or beside it
    let n = p.n;
    let road = |x: i32, z: i32| x >= 0 && z >= 0 && x < n && z < n && p.road[(x + n * z) as usize] != 0;
    let mut cols = Vec::new();
    for o in sites.iter().filter(|s| matches!(s.kind, SiteKind::Start | SiteKind::Outpost)) {
        for dz in -13..=13 {
            for dx in -13..=13 {
                let (x, z) = (o.x + dx, o.z + dz);
                if p.in_map(x, z) && (-1..=1).any(|b| (-1..=1).any(|a| road(x + a, z + b))) {
                    cols.push((x, z));
                }
            }
        }
    }
    p.clear_columns(&cols);
}

/// The old raider wall across the main road a short drive from the start, where the first patrol stands beyond it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FirstWall {
    /// The wall's middle, on the road (cells).
    pub at: [i32; 2],
    /// The first patrol's middle, metres: beside the road further on.
    pub patrol: [f32; 2],
}

/// The old raider wall across the main road, a rock beside the road for the squad to hide behind, and the place of
/// the first patrol beyond them (js/world.js `wgFirstWall`). None on a short road, or on the last sector (`fin`).
pub fn first_wall(p: &mut Plot, roads: &super::roads::Roads, fin: bool) -> Option<FirstWall> {
    let rm: &[[i32; 2]] = &roads.main;
    let start = p.sites.iter().find(|s| s.kind == SiteKind::Start).copied()?;
    let len = rm.len();
    if len <= 30 || fin {
        return None;
    }
    // the wall stands past the start's pad
    let mut iw = (len - 8).min(((start.pad_r() + 12) as usize).max(len * 3 / 10));
    // ... and on dry land, never on a bridge or a ford or their approaches, where no shoulder lets a tank drive round it
    // (the T11 report's 1049: a wall across a bridge's deck closed the city's only crossing): further along until it
    // stands `FIRST_WALL_DRY` metres from every crossing's run and from the water
    const FIRST_WALL_DRY: f32 = 12.0;
    let runs: Vec<[f32; 2]> = roads.spans.iter().flat_map(|s| roads.lines.get(s.line).map(|l| l.pts[s.s0.min(l.pts.len() - 1)..=s.s1.min(l.pts.len() - 1)].to_vec()).unwrap_or_default()).collect();
    let wet_near = |c: [i32; 2]| {
        let q = [c[0] as f32 + 0.5, c[1] as f32 + 0.5];
        let r = FIRST_WALL_DRY as i32;
        runs.iter().any(|s| (s[0] - q[0]).hypot(s[1] - q[1]) < FIRST_WALL_DRY)
            || (-r..=r).any(|dz| {
                (-r..=r).any(|dx| {
                    let (x, z) = (c[0] + dx, c[1] + dz);
                    p.in_map(x, z) && {
                        let i = p.idx(x, z);
                        p.land.wt[i] >= 0.0 && p.land.wt[i] > p.land.hf[i]
                    }
                })
            })
    };
    while iw + 1 < len - 8 && (wet_near(rm[iw]) || wet_near(rm[iw + 4])) {
        iw += 1;
    }
    // the rock and the patrol beyond it, further along where the wall moved off a crossing
    let (ir, ip) = ((len / 2).max(iw + 6).min(len - 1), ((len as f64 * 0.72).floor() as usize).max(iw + 12).min(len - 1));
    let (a, b) = (rm[iw], rm[iw + 4]);
    let (dx, dz) = (f64::from(b[0] - a[0]), f64::from(b[1] - a[1]));
    let l = dx.hypot(dz).max(1e-9);
    let (px, pz) = (-dz / l, dx / l);
    // across the road only: a tank can blast it or drive round over the shoulder; a structure of fine voxels, each
    // column from the ground as the road left it (1 m cubes on the cell's whole metre hung over a carriageway laid a
    // fraction of a metre lower: T11, road revision)
    let mut cells: Vec<(i32, i32, i32)> = Vec::new();
    for s in -3i32..=3 {
        let (x, z) = (jround(f64::from(a[0]) + px * f64::from(s)), jround(f64::from(a[1]) + pz * f64::from(s)));
        if p.in_map(x, z) && p.sown[p.idx(x, z)] == 0 && !cells.iter().any(|c| (c.0, c.1) == (x, z)) {
            cells.push((x, z, s));
        }
    }
    if !cells.is_empty() {
        let (x0, z0) = cells.iter().fold((i32::MAX, i32::MAX), |m, c| (m.0.min(c.0), m.1.min(c.1)));
        let (x1, z1) = cells.iter().fold((i32::MIN, i32::MIN), |m, c| (m.0.max(c.0), m.1.max(c.1)));
        let lo = cells.iter().map(|c| p.ground(c.0, c.1)).min().unwrap_or(0) - 1;
        let hi = cells.iter().map(|c| p.ground(c.0, c.1)).max().unwrap_or(0) + 4;
        let cols: Vec<usize> = cells.iter().map(|c| p.idx(c.0, c.1)).collect();
        let st = p.new_struct("muro dei predoni", x0, z0, x1 - x0 + 1, z1 - z0 + 1, lo.max(0), hi - lo.max(0), 0, Some(&cols));
        p.structs[st].obj = true;
        let (f, ff) = (p.f, f64::from(p.f));
        for &(x, z, s) in &cells {
            let h = 2 + i32::from(s.abs() % 3 == 1);
            for iz in 0..f {
                for ix in 0..f {
                    let (fx, fz) = (f64::from(x) + (f64::from(ix) + 0.5) / ff, f64::from(z) + (f64::from(iz) + 0.5) / ff);
                    let g = (f64::from(super::columns::ground_at(p.land, fx as f32, fz as f32)) * ff).round() as i32;
                    for k in 0..h * f {
                        let m = if (s + k / f).rem_euclid(3) == 0 { fm::RAID } else { fm::JUNK };
                        p.fput(fx, (f64::from(g + k) + 0.5) / ff, fz, m);
                    }
                }
            }
            p.claim(x, z);
        }
    }
    let (r, q) = (rm[ir], rm[ip]);
    super::kit::rock_outcrop(p, jround(f64::from(r[0]) + px * 7.0), jround(f64::from(r[1]) + pz * 7.0), 3.0, 3.0);
    let patrol = [(f64::from(q[0]) + 0.5 + px * 3.0) as f32, (f64::from(q[1]) + 0.5 + pz * 3.0) as f32];
    Some(FirstWall { at: a, patrol })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// T8's limits as the data has them.
    const RULES: PlaceRules = PlaceRules { cut_m: 1.0, base_m: 1.5, end_r_m: 16.0, flat_k: 1.0 };

    /// The shipped relief on 96 m, its ground replaced by a ramp rising `grade` metres a metre along x, and no water.
    fn ramp(grade: f32) -> Relief {
        let all: toml::Table = toml::from_str(include_str!("../../config/game.toml")).unwrap();
        let mut c: super::super::relief::ReliefCfg = all["relief"].clone().try_into().unwrap();
        c.map_size_m = 96;
        let mut land = super::super::relief::generate(&c, 7);
        let n = land.n;
        for i in 0..n * n {
            land.hf[i] = 5.0 + (i % n) as f32 * grade;
            land.wt[i] = -1.0;
            land.wall[i] = 0.0;
        }
        land
    }

    #[test]
    fn a_place_on_ground_steeper_than_t8_allows_is_vetoed() {
        // Arrange: a camp's pad, 19 cells across, on a 20 % ramp (3.6 m across it, over the 1 + 1.5 m)
        let land = ramp(0.2);
        let mid = land.frame.canon(48, 48);
        // Act
        let (used, level) = fit(&land, mid[0], mid[1], CAMP_PAD, &RULES);
        // Assert
        assert!(level.is_none() && used > 1.0, "used {used}");
    }

    #[test]
    fn a_place_within_t8_is_levelled_within_the_cut_and_the_base() {
        // Arrange: the same pad on a 10 % ramp (1.8 m across it)
        let land = ramp(0.1);
        let mid = land.frame.canon(48, 48);
        let (x, z) = land.frame.real(mid[0], mid[1]);
        let (lo, hi, _) = footprint(&land, x as i32, z as i32, CAMP_PAD);
        // Act
        let (used, level) = fit(&land, mid[0], mid[1], CAMP_PAD, &RULES);
        // Assert: cut no more than a metre above, a base no more than 1.5 m below
        let g = level.expect("a level");
        assert!(used < 1.0 && hi - g <= RULES.cut_m + 1e-9 && g - lo <= RULES.base_m + 1e-9, "level {g} on {lo}-{hi}");
    }

    #[test]
    fn the_start_on_steep_ground_moves_to_level_ground_or_is_counted_steep() {
        // Arrange: a 30 % ramp everywhere, then the same with a level shelf near the start's corner
        let steep = ramp(0.3);
        let mut shelf = ramp(0.3);
        let corner = shelf.frame.sc;
        let (cx, cz) = shelf.frame.real(corner[0] + 8.0, corner[1]);
        let n = shelf.n as i32;
        for z in (cz as i32 - 20).max(0)..(cz as i32 + 21).min(n) {
            for x in (cx as i32 - 20).max(0)..(cx as i32 + 21).min(n) {
                shelf.hf[(x + n * z) as usize] = 9.0;
            }
        }
        // Act
        let (mut a, mut b) = (PlaceStats::default(), PlaceStats::default());
        let _ = end_spot(&steep, corner, 17, &RULES, &mut a);
        let at = end_spot(&shelf, corner, 17, &RULES, &mut b);
        // Assert: no level ground, so the start stays and is counted; with the shelf it moves onto it, nothing steep
        assert_eq!(a.steep, 1);
        assert!(a.vetoed_slope > 0);
        assert_eq!(b.steep, 0);
        assert!(fit(&shelf, at[0], at[1], 17, &RULES).1.is_some());
    }
}
