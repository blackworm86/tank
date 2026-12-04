//! The map's sites (porting phase 9c; js/world.js `wgSites`, `buildOutpost`, `buildCamp`, `buildFortress` and
//! js/settle.js `siteBest`, `campScore`, `outpostScore`, `riseAt`, `offWay` @35266ce): the start and the exit (or the
//! Horde's fortress) on the frame's diagonal, two friendly outposts along the way near water, the raider camps on the
//! high ground that looks down on the way through; each pad flattened into the relief before the hollows fill and the
//! columns are written. Then their buildings: an outpost's three ruined houses, a camp's raider house, the fortress's
//! four blocks round its yard.
//!
//! Left out: what the missions and the props add (the camps' fires and lookout posts, barrels, crates, the exit's
//! ring and beacons, the garage), and the campaign sector's own counts (`world.spec`), which the campaign will pass.
// The JS's 6.28 and 3.14 are its own values, not TAU and PI: the same numbers make the same maps.
#![allow(clippy::approx_constant)]

use super::{
    fine::{fm, jround},
    house::{self, House, Lived},
    noise::{LandRng, smooth},
    plot::{Plot, Site, SiteKind},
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

/// Whether a canonical spot suits a site (js `wgSites`'s `okSpot`): inside the map, not under the walls, off the
/// river, the lakes, the mesa and the ridges, and `min_d` from every site in `avoid`.
fn ok_spot(land: &Relief, cx: f64, cz: f64, avoid: &[Site], min_d: f64) -> bool {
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
    if land.lakes.iter().any(|l| (cx - l.x).hypot(cz - l.z) < l.r + 10.0) {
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
                if ok_spot(land_r, cx, cz, &avoid, 26.0) {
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
                if (cx - sc[0]).hypot(cz - sc[1]) < 50.0 || (cx - ec[0]).hypot(cz - ec[1]) < 30.0 || !ok_spot(land_r, cx, cz, &avoid, 24.0) {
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
    for (k, (a, b)) in [(-9, -9), (5, -9), (-9, 5)].into_iter().enumerate() {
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
}

/// A raider camp: one raider house in the middle of its ring (js `buildCamp`).
pub fn build_camp(p: &mut Plot, s: Site) {
    let ruin = 0.35 + p.r() * 0.3;
    let o = House { name: "campo dei predoni", lived: Some(Lived::Raid), wall: fm::CONC, corner: Some(fm::CONC), face: [0.0, 1.0], ruin: Some(ruin), ..Default::default() };
    house::build(p, s.x - 2, s.z - 2, 5, 5, s.g, &o);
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
    for s in sites {
        match s.kind {
            SiteKind::Start if !campaign => build_outpost(p, s),
            SiteKind::Outpost => build_outpost(p, s),
            SiteKind::Camp => build_camp(p, s),
            SiteKind::Fortress => build_fortress(p, s),
            _ => {}
        }
    }
}
