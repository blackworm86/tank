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

/// Places the map's sites and flattens their pads into the relief (js/world.js `wgSites`). Returns them, the start
/// first, then the exit or the fortress, the outposts, the camps (nearest the start first).
pub fn place(land: &mut Relief, c: &SiteCounts, rng: &mut LandRng, water_level_m: f64) -> Vec<Site> {
    let n = land.n as i32;
    let fr = land.frame;
    let place_at = |cx: f64, cz: f64, kind: SiteKind| {
        let (x, z) = fr.real(cx.round(), cz.round());
        Site { kind, x: x as i32, z: z as i32, cx, cz, g: 0 }
    };
    let (sc, ec) = (fr.sc, fr.ec);
    let mut placed = vec![place_at(sc[0], sc[1], SiteKind::Start), place_at(ec[0], ec[1], if c.exit { SiteKind::Exit } else { SiteKind::Fortress })];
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
        let try_one = |rng: &mut LandRng| {
            while k < 200 {
                let off = (rng.next_f64() - 0.5) * (60.0 + f64::from(k));
                let along = (rng.next_f64() - 0.5) * (f64::from(k) * 0.3).min(40.0);
                let cx = sc[0] + (ec[0] - sc[0]) * t + off * 0.7 + along;
                let cz = sc[1] + (ec[1] - sc[1]) * t - off * 0.7 + along;
                k += 1;
                if ok_spot(land_r, cx, cz, &avoid, 26.0, OUTPOST_STREAM_CLEAR, OUTPOST_PAD) {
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
            -(dw.min(60.0) - 24.0).abs() / 12.0 - rise_at(land_r, cx, cz).abs() * 0.3
        };
        if let Some((cx, cz)) = site_best(rng, 8, try_one, score) {
            placed.push(place_at(cx, cz, SiteKind::Outpost));
        }
    }
    // camps, the first close to the start: raiders hold the high ground that looks down on the way through
    let mut camps: Vec<Site> = Vec::new();
    for k in 0..c.camps {
        let land_r: &Relief = land;
        let avoid: Vec<Site> = placed.iter().chain(camps.iter()).copied().collect();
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
                    continue;
                }
                return Some((cx, cz));
            }
            None
        };
        let score = |cx: f64, cz: f64| rise_at(land_r, cx, cz) * c.camp_high_k - off_way(land_r, cx, cz) / 25.0;
        let got = site_best(rng, if k > 0 { 14 } else { 8 }, |rng| camp_try(rng, k == 0), score).or_else(|| site_best(rng, 8, |rng| camp_try(rng, false), score));
        if let Some((cx, cz)) = got {
            camps.push(place_at(cx, cz, SiteKind::Camp));
        }
    }
    // the camps nearest the start first
    camps.sort_by(|a, b| (a.cx - sc[0]).hypot(a.cz - sc[1]).total_cmp(&(b.cx - sc[0]).hypot(b.cz - sc[1])));
    placed.extend(camps);
    // flatten each site: its pad at the mean of the ground under it (high ground stays high), the land round it eased
    // onto it
    for s in &mut placed {
        let r = match s.kind {
            SiteKind::Fortress => 18,
            SiteKind::Camp => 9,
            _ => 11,
        };
        let (mut sum, mut cnt) = (0.0f64, 0.0f64);
        for dz in -r..=r {
            for dx in -r..=r {
                let (x, z) = (s.x + dx, s.z + dz);
                if x < 0 || z < 0 || x >= n || z >= n || dx * dx + dz * dz > r * r {
                    continue;
                }
                sum += f64::from(land.hf[(x + n * z) as usize]);
                cnt += 1.0;
            }
        }
        let target = (sum / cnt.max(1.0)).min(24.0).max(water_level_m + 2.0);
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
    placed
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
pub fn first_wall(p: &mut Plot, rm: &[[i32; 2]], fin: bool) -> Option<FirstWall> {
    let start = p.sites.iter().find(|s| s.kind == SiteKind::Start).copied()?;
    let len = rm.len();
    if len <= 30 || fin {
        return None;
    }
    // the wall stands past the start's pad
    let iw = (len - 8).min(((start.pad_r() + 12) as usize).max(len * 3 / 10));
    let (ir, ip) = (len / 2, (len as f64 * 0.72).floor() as usize);
    let (a, b) = (rm[iw], rm[iw + 4]);
    let (dx, dz) = (f64::from(b[0] - a[0]), f64::from(b[1] - a[1]));
    let l = dx.hypot(dz).max(1e-9);
    let (px, pz) = (-dz / l, dx / l);
    // across the road only: a tank can blast it or drive round over the shoulder
    for s in -3i32..=3 {
        let (x, z) = (jround(f64::from(a[0]) + px * f64::from(s)), jround(f64::from(a[1]) + pz * f64::from(s)));
        let top = p.col_top(x, z);
        for y in top..top + 2 + i32::from(s.abs() % 3 == 1) {
            p.put(x, y, z, if (s + y).rem_euclid(3) == 0 { fm::RAID } else { fm::JUNK });
        }
    }
    let (r, q) = (rm[ir], rm[ip]);
    super::kit::rock_outcrop(p, jround(f64::from(r[0]) + px * 7.0), jround(f64::from(r[1]) + pz * 7.0), 3.0, 3.0);
    let patrol = [(f64::from(q[0]) + 0.5 + px * 3.0) as f32, (f64::from(q[1]) + 0.5 + pz * 3.0) as f32];
    Some(FirstWall { at: a, patrol })
}
