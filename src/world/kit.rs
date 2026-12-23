//! The big maps' built things and their layouts (porting phase 9c; js/biomes.js, js/structs.js `fineCylinder`,
//! `fineCar`, js/world.js `buildRuin`, `rockOutcrop`, `wgScatter`, js/content/base/lands.js @35266ce), on the fine grid
//! of [`super::fine`] through the plan of [`super::plot`]:
//!
//! - **B1** the city's fabric: lots 20 × 12 m ringed by sidewalks with their kerbs, between carriageways of asphalt
//!   broken in patches; a village's houses each on its plot behind a wall or a fence, a farm's yard fenced;
//! - **B2** row houses in terraces (shops, shutters), blocks of flats (masonry or a frame, a tower or two a map), a
//!   village church and its bell tower, a warehouse on steel trusses;
//! - **B7** dumpsters and burnt-out wrecks in the streets;
//! - **B9** things at true size: pylons 22 m tall on a power line, a water tower's legs 9 m, a fuel tank 6 m across,
//!   containers 6 × 2.5 m;
//! - the layouts: open land with huts, farms, villages, the ruined city; lone ruins, an industrial zone, rock
//!   outcrops, wrecks.
//!
//! [`build_layout`] adds, for every layout, the faction's settlement ([`super::settlements`]), the petrol station by
//! the main road, the hedgehogs and the power poles along the roads, the wires between the poles and the pylons, and
//! the props (lamps, barrels, signs, wells). The roads themselves are [`super::roads`]'s; there are no dirt tracks
//! off the one chain of roads (map redesign: design/map-quality.md).
// The JS's 6.28 and 3.14 are its own values, not TAU and PI: the same numbers make the same maps.
#![allow(clippy::approx_constant)]

use std::f64::consts::PI;

use super::{
    fine::{Fine, fm, jround},
    house::{self, House, Lived, Roof, Shape},
    noise::{fbm, hash2, vnoise},
    plot::{Area, Find, Mark, Pave, Plot, Prop, PropKind, Score, Sign, WireEnd},
};

/// Punches a hole of radius `r` in structure `s` round world point c (js `fhole`), drawing from the plan's rng.
fn hole(p: &mut Plot, s: usize, c: [f64; 3], r: f64) {
    let mut rng = p.rng.clone();
    p.structs[s].fhole(c[0], c[1], c[2], r, &mut rng);
    p.rng = rng;
}

/// An upright cylinder on the fine grid (js/structs.js `fineCylinder`): a round shell half a metre thick on a solid
/// floor, a band of `band` every 4 m, a cone cap of `cap`, centred on (cx + 0.5, cz + 0.5); in `into` (a water tower's
/// tank on its legs) or a new structure. Returns the structure.
#[allow(clippy::too_many_arguments)]
pub fn fine_cylinder(p: &mut Plot, cx: f64, cz: f64, r: f64, g: f64, h: f64, m: u8, band: Option<u8>, cap: Option<u8>, into: Option<usize>) -> usize {
    let f = f64::from(p.f);
    let rr_box = r.ceil() as i32 + 1;
    let cap_h = if cap.is_some() { r.ceil() } else { 0.0 };
    let s = match into {
        Some(s) => s,
        None => p.obj_struct("cisterna", cx.floor() as i32 - rr_box, cz.floor() as i32 - rr_box, 2 * rr_box + 2, 2 * rr_box + 2, g.floor() as i32, (h + cap_h).ceil() as i32 + 1),
    };
    let (mb, mc) = (band.unwrap_or(m), cap.unwrap_or(m));
    let (ox, oz, rr, th) = (cx + 0.5, cz + 0.5, r + 0.35, 0.5);
    let (sx, sz, x0, z0) = (p.structs[s].sx, p.structs[s].sz, p.structs[s].x0, p.structs[s].z0);
    let top = ((h + cap_h) * f).ceil() as i32;
    for fy in 0..top {
        let fyf = f64::from(fy);
        for fz in 0..sz {
            for fx in 0..sx {
                let (x, z) = (f64::from(x0) + (f64::from(fx) + 0.5) / f, f64::from(z0) + (f64::from(fz) + 0.5) / f);
                let d = (x - ox).hypot(z - oz);
                let mut mm = 0;
                if fyf < h * f {
                    if d <= rr && (fyf < th * f || d > rr - th) {
                        mm = if band.is_some() && (fyf / f).floor() as i32 % 4 == 3 { mb } else { m };
                    }
                } else {
                    let rc = rr * (1.0 - (fyf - h * f) / (cap_h * f));
                    if d <= rc && d > rc - th * 1.6 {
                        mm = mc;
                    }
                }
                if mm != 0 {
                    p.fput(x, g + (fyf + 0.5) / f, z, mm);
                }
            }
        }
    }
    s
}

/// A wrecked car, 4 × 2 m from (x, z) (along x when `ax`), its body of fine material `body` (js/structs.js `fineCar`):
/// a model, not voxels ([`PropKind::Wreck`]).
pub fn fine_car(p: &mut Plot, x: i32, z: i32, g: i32, ax: bool, body: u8) {
    // its columns kept as the JS's structure keeps them, and its draw, so the rest of the map is the JS's; the wreck
    // itself is a model now (the director, 2026-12-04: only the ground, the buildings and cover are voxels)
    p.obj_struct("relitto", x, z, if ax { 4 } else { 2 }, if ax { 2 } else { 4 }, g, 3);
    let _ns = (p.r() * 9999.0).floor() as i32;
    let (xf, zf) = (f64::from(x), f64::from(z));
    let mut w = Prop::new(PropKind::Wreck, if ax { xf + 2.0 } else { xf + 1.0 }, f64::from(g), if ax { zf + 1.0 } else { zf + 2.0 });
    w.yaw = if ax { 0.0 } else { PI / 2.0 };
    w.size = [4.0, 1.75, 2.0];
    w.fm = body;
    // A7: burnt out, blackened in patches (the JS's last draw of fineCar, so the rest of the map draws as the JS's)
    let burnt = 0.45 + p.r() * 0.5;
    w.variant = wreck_burnt_step(burnt);
    p.props.push(w);
}

/// A7: a wreck's burning (js `S.burnt`, 0.45-0.95) as one of [`WRECK_BURNT_STEPS`] steps, its model's variant.
pub fn wreck_burnt_step(burnt: f64) -> u8 {
    (((burnt - 0.45) / 0.5).clamp(0.0, 1.0) * f64::from(WRECK_BURNT_STEPS - 1)).round() as u8
}

/// A7: the steps a wreck's burning is drawn in (one model each).
pub const WRECK_BURNT_STEPS: u8 = 8;

/// A7: the burning of step `v` ([`wreck_burnt_step`]).
pub fn wreck_burnt(v: u8) -> f32 {
    0.45 + 0.5 * f32::from(v.min(WRECK_BURNT_STEPS - 1)) / f32::from(WRECK_BURNT_STEPS - 1)
}

/// A farmhouse: plastered walls, a tiled pitched roof with a chimney.
pub fn farmhouse(p: &mut Plot, x: i32, z: i32, g: i32, face: [f64; 2]) {
    let wall = if p.r() < 0.6 { fm::PLAST } else { fm::BRICK };
    let floors = if p.r() < 0.5 { 2 } else { 1 };
    let o = House { name: "fattoria", lived: Some(Lived::Folk), wall, corner: Some(fm::BRICK), roof: Roof::Gable, roof_t: Some(fm::TILE), chimney: true, floors, face, ..Default::default() };
    house::build(p, x, z, 6, 5, g, &o);
}

/// A barn: plank walls, a big door on a short side, a metal pitched roof, hay bales by it.
pub fn barn(p: &mut Plot, x: i32, z: i32, g: i32, face: [f64; 2]) {
    let o = House {
        name: "fienile",
        lived: Some(Lived::Folk),
        wall: fm::WOOD,
        corner: Some(fm::WOOD),
        roof: Roof::Gable,
        roof_t: Some(fm::METAL),
        win: false,
        door_w: 2,
        door_h: 3.0,
        face,
        ..Default::default()
    };
    house::build(p, x, z, 7, 9, g, &o);
    for k in 0..3 {
        hay_bale(p, x - 2, g, z + 2 + k * 2);
        if k != 1 {
            hay_bale(p, x - 2, g + 1, z + 2 + k * 2);
        }
    }
}

/// A bale of hay a metre each way at (x, y, z) metres, where the JS puts a 1 m HAY voxel: a model, its column held.
fn hay_bale(p: &mut Plot, x: i32, y: i32, z: i32) {
    p.claim(x, z);
    let mut b = Prop::new(PropKind::Hay, f64::from(x) + 0.5, f64::from(y), f64::from(z) + 0.5);
    b.crush = true;
    b.size = [1.0, 1.0, 1.0];
    b.fm = fm::HAY;
    p.props.push(b);
}

/// A grain silo: a tall ribbed cylinder with a cone cap, its ladder, a hole or two.
pub fn silo(p: &mut Plot, x: i32, z: i32, g: i32) {
    let s = fine_cylinder(p, f64::from(x), f64::from(z), 2.2, f64::from(g), 9.0, fm::METAL, Some(fm::STRIPE), Some(fm::METAL), None);
    let (ox, oz, r) = (f64::from(x) + 0.5, f64::from(z) + 0.5, 2.55);
    let a = (p.r() * 4.0).floor() * PI / 2.0;
    let (dx, dz) = (a.cos().round(), a.sin().round());
    let (lx, lz) = (ox + dx * (r + 0.15), oz + dz * (r + 0.15));
    let (px, pz) = (-dz, dx);
    let g = f64::from(g);
    let st = &mut p.structs[s];
    for sv in [-0.3, 0.3] {
        st.fbox(lx + px * sv - 0.12, g + 0.5, lz + pz * sv - 0.12, lx + px * sv + 0.13, g + 9.5, lz + pz * sv + 0.13, fm::RUST);
    }
    let mut yy = g + 0.75;
    while yy < g + 9.5 {
        st.fbox(lx - px.abs() * 0.3 - 0.12, yy, lz - pz.abs() * 0.3 - 0.12, lx + px.abs() * 0.3 + 0.13, yy + 0.25, lz + pz.abs() * 0.3 + 0.13, fm::RUST);
        yy += 0.5;
    }
    let n = 1 + (p.r() * 3.0).floor() as i32;
    for _ in 0..n {
        let (b, y, hr) = (p.r() * 6.28, g + 1.5 + p.r() * 7.0, 0.3 + p.r() * 0.45);
        hole(p, s, [ox + b.cos() * r, y, oz + b.sin() * r], hr);
    }
    if p.r() < 0.5 {
        let b = p.r() * 6.28;
        hole(p, s, [ox + b.cos() * 1.4, g + 10.0, oz + b.sin() * 1.4], 0.9);
    }
}

/// A water tower (B9: at true size): four legs braced in three bays, a deck, the tank on top; a rusty steel frame in
/// an industrial zone (js/biomes.js `waterTower`).
pub fn water_tower(p: &mut Plot, x: i32, z: i32, g: i32, steel: bool) {
    let top = f64::from(g) + p.cfg.wtower_h;
    let s = p.obj_struct("torre dell'acqua", x - 1, z - 1, 6, 6, g, (top - f64::from(g)).ceil() as i32 + 8);
    let wm = if steel { fm::RUST } else { fm::WOOD };
    let (xf, zf, gf) = (f64::from(x), f64::from(z), f64::from(g));
    let rings = [gf + 2.5, gf + (top - gf) * 0.55, top - 0.75];
    let legs = [[xf + 0.25, zf + 0.25], [xf + 3.75, zf + 0.25], [xf + 3.75, zf + 3.75], [xf + 0.25, zf + 3.75]];
    for [a, b] in legs {
        p.structs[s].fbox(a - 0.25, gf, b - 0.25, a + 0.25, top, b + 0.25, wm);
    }
    for i in 0..4 {
        let ([a, b], [c, d]) = (legs[i], legs[(i + 1) % 4]);
        for ry in rings {
            p.structs[s].fbox(a.min(c) - 0.125, ry, b.min(d) - 0.125, a.max(c) + 0.125, ry + 0.25, b.max(d) + 0.125, wm);
        }
        for k in 0..rings.len() - 1 {
            let (r0, r1) = (rings[k], rings[k + 1]);
            if p.r() < 0.75 {
                p.structs[s].fbeam(a, r0 + 0.25, b, c, r1, d, 0.25, wm);
            } else {
                p.structs[s].fbeam(a, r0 + 0.25, b, (a + c) / 2.0, r0 + 0.25, (b + d) / 2.0, 0.25, wm);
            }
            p.structs[s].fbeam(c, r0 + 0.25, d, a, r1, b, 0.25, wm);
        }
    }
    p.structs[s].fbox(xf - 0.25, top, zf - 0.25, xf + 4.25, top + 0.5, zf + 4.25, wm);
    let mut y = gf + 0.5;
    while y < top {
        p.structs[s].fbox(xf + 3.75, y, zf + 1.75, xf + 4.25, y + 0.25, zf + 2.25, fm::RUST);
        y += 0.5;
    }
    fine_cylinder(p, xf + 1.5, zf + 1.5, 1.9, top + 0.5, 3.5, if steel { fm::STRIPE } else { fm::METAL }, None, Some(fm::RUST), Some(s));
    let n = (p.r() * 3.0).floor() as i32;
    for _ in 0..n {
        let (b, hy, hr) = (p.r() * 6.28, top + 1.2 + p.r() * 1.8, 0.25 + p.r() * 0.3);
        hole(p, s, [xf + 2.0 + b.cos() * 2.2, hy, zf + 2.0 + b.sin() * 2.2], hr);
    }
}

/// A village church: a plastered nave with a tiled roof.
pub fn church(p: &mut Plot, x: i32, z: i32, g: i32) {
    let o = House {
        name: "chiesa",
        wall: fm::PLAST,
        corner: Some(fm::CONC),
        floors: 2,
        roof: Roof::Gable,
        roof_t: Some(fm::TILE),
        door_w: 2,
        door_h: 3.0,
        face: [0.0, 1.0],
        ..Default::default()
    };
    house::build(p, x, z, 6, 10, g, &o);
}

/// B2: a village church's bell tower, 3 × 3 m and `bell_h` tall: masonry, concrete quoins and courses, the belfry's
/// arched openings, the bell on its beam, a pyramid roof of tiles and a cross (js/biomes.js `belltower`).
pub fn belltower(p: &mut Plot, x: i32, z: i32, g: i32) {
    let hh = p.cfg.bell_h;
    let s = p.obj_struct("campanile", x, z, 3, 3, g, hh.ceil() as i32 + 4);
    let m = if p.r() < 0.6 { fm::BRICK } else { fm::PLAST };
    p.structs[s].tint = p.building_tint(m);
    let (x, z, g) = (f64::from(x), f64::from(z), f64::from(g));
    let st = &mut p.structs[s];
    st.fbox(x, g, z, x + 3.0, g + hh, z + 3.0, m);
    let mut y = 4.0;
    while y < hh - 3.0 {
        st.fbox(x, g + y, z, x + 3.0, g + y + 0.25, z + 3.0, fm::CONC);
        y += 4.0;
    }
    for [a, b] in [[0.0, 0.0], [2.5, 0.0], [0.0, 2.5], [2.5, 2.5]] {
        st.fbox(x + a, g, z + b, x + a + 0.5, g + hh, z + b + 0.5, fm::CONC);
    }
    st.fbox(x, g + hh - 3.25, z, x + 3.0, g + hh - 3.0, z + 3.0, fm::CONC);
    st.fbox(x, g + hh - 0.25, z, x + 3.0, g + hh, z + 3.0, fm::CONC);
    st.fbox(x + 0.5, g + 0.25, z + 0.5, x + 2.5, g + hh - 0.25, z + 2.5, 0);
    st.fbox(x + 1.0, g + 0.25, z + 2.5, x + 2.0, g + 2.5, z + 3.0, 0);
    st.fbox(x + 1.0, g + hh - 3.0, z, x + 2.0, g + hh - 1.0, z + 3.0, 0);
    st.fbox(x, g + hh - 3.0, z + 1.0, x + 3.0, g + hh - 1.0, z + 2.0, 0);
    st.fbox(x + 1.25, g + hh - 1.0, z, x + 1.75, g + hh - 0.75, z + 3.0, 0);
    st.fbox(x, g + hh - 1.0, z + 1.25, x + 3.0, g + hh - 0.75, z + 1.75, 0);
    st.fbox(x + 0.5, g + hh - 1.25, z + 1.375, x + 2.5, g + hh - 1.0, z + 1.625, fm::BEAM);
    st.fbox(x + 1.125, g + hh - 2.25, z + 1.125, x + 1.875, g + hh - 1.25, z + 1.875, fm::RUST);
    for k in 0..6 {
        let i = f64::from(k) * 0.25;
        st.fbox(x + i, g + hh + f64::from(k) * 0.25, z + i, x + 3.0 - i, g + hh + f64::from(k + 1) * 0.25, z + 3.0 - i, fm::TILE);
    }
    st.fbox(x + 1.375, g + hh + 1.5, z + 1.375, x + 1.625, g + hh + 3.0, z + 1.625, fm::RUST);
    st.fbox(x + 1.125, g + hh + 2.25, z + 1.375, x + 1.875, g + hh + 2.5, z + 1.625, fm::RUST);
    if p.r() < p.cfg.struct_ruin {
        let (a, y) = (p.r() * 6.28, 3.0 + p.r() * (hh - 7.0));
        let f = f64::from(p.f);
        let r = f * (0.7 + p.r() * 0.6);
        p.structs[s].carve_sphere((1.5 + a.cos() * 1.5) * f, y * f, (1.5 + a.sin() * 1.5) * f, r, true);
    }
}

/// A desert hut: adobe walls, a flat roof with a low parapet.
pub fn adobe_hut(p: &mut Plot, x: i32, z: i32, g: i32, face: [f64; 2]) {
    let w = 4 + (p.r() * 3.0).floor() as i32;
    let d = 4 + (p.r() * 2.0).floor() as i32;
    house::build(p, x, z, w, d, g, &House { name: "capanna", wall: fm::ADOBE, roof: Roof::Flat, face, ..Default::default() });
}

/// A tin shack: corrugated walls and roof.
pub fn shack(p: &mut Plot, x: i32, z: i32, g: i32, face: [f64; 2]) {
    let o = House { name: "baracca", wall: fm::METAL, corner: Some(fm::RUST), roof: Roof::Shed, roof_t: Some(fm::RUST), face, ..Default::default() };
    house::build(p, x, z, 5, 4, g, &o);
}

/// Fills a box in the frame of a long thing (a container, a dumpster): `l` along it, `w` across, `ax` along x.
#[allow(clippy::too_many_arguments)]
fn frame_box(st: &mut Fine, ax: bool, x: f64, z: f64, l0: f64, y0: f64, w0: f64, l1: f64, y1: f64, w1: f64, m: u8) {
    if ax {
        st.fbox(x + l0, y0, z + w0, x + l1, y1, z + w1, m);
    } else {
        st.fbox(x + w0, y0, z + l0, x + w1, y1, z + l1, m);
    }
}

/// A shipping container, 6 × 2.5 m (along x when `ax`), 2.5 m tall, hollow with one end open; `stack`: a second on
/// top (js/biomes.js `container`).
pub fn container(p: &mut Plot, x: i32, z: i32, g: i32, ax: bool, stack: bool) {
    let (l, wd, hh) = (6.0, 2.5, 2.5);
    let n = if stack { 2 } else { 1 };
    let (sw, sd) = if ax { (6, 3) } else { (3, 6) };
    let s = p.obj_struct("container", x, z, sw, sd, g, (hh * f64::from(n)) as i32 + 1);
    let (xf, zf) = (f64::from(x), f64::from(z));
    for k in 0..n {
        let m = [fm::RUST, fm::RAID, fm::METAL, fm::STRIPE, fm::METAL][(p.r() * 5.0).floor() as usize];
        let y = f64::from(g) + f64::from(k) * hh;
        let open = k == 0;
        {
            let st = &mut p.structs[s];
            frame_box(st, ax, xf, zf, 0.0, y, 0.0, l, y + hh, wd, m);
            frame_box(st, ax, xf, zf, 0.5, y + 0.25, 0.5, l - if open { 0.0 } else { 0.5 }, y + hh - 0.5, wd - 0.5, 0);
            let mut li = 0.25;
            while li < l - 0.25 {
                frame_box(st, ax, xf, zf, li, y + 0.25, 0.0, li + 0.25, y + hh - 0.25, 0.25, 0);
                frame_box(st, ax, xf, zf, li, y + 0.25, wd - 0.25, li + 0.25, y + hh - 0.25, wd, 0);
                li += 0.5;
            }
            for [l0, w0] in [[0.0, 0.0], [l - 0.25, 0.0], [0.0, wd - 0.25], [l - 0.25, wd - 0.25]] {
                frame_box(st, ax, xf, zf, l0, y, w0, l0 + 0.25, y + hh, w0 + 0.25, fm::RUST);
            }
            frame_box(st, ax, xf, zf, 0.0, y, 0.0, l, y + 0.25, wd, fm::RUST);
        }
        if open {
            let v = p.r();
            let st = &mut p.structs[s];
            if v < 0.45 {
                frame_box(st, ax, xf, zf, l - 0.25, y + 0.25, 0.25, l, y + hh - 0.25, 1.0, m);
                frame_box(st, ax, xf, zf, l - 0.25, y + 0.25, 0.5, l, y + hh - 0.25, 0.75, fm::RUST);
            } else if v < 0.7 {
                frame_box(st, ax, xf, zf, l - 1.0, y + 0.25, wd - 0.5, l - 0.25, y + hh - 0.5, wd - 0.25, m);
            }
        } else {
            frame_box(&mut p.structs[s], ax, xf, zf, l - 0.25, y + 0.5, 0.75, l, y + hh - 0.5, 1.0, fm::RUST);
        }
        let holes = if p.r() < 0.6 { 1 + (p.r() * 2.0).floor() as i32 } else { 0 };
        for _ in 0..holes {
            let li = 0.8 + p.r() * (l - 1.6);
            let side = if p.r() < 0.5 { 0.12 } else { wd - 0.12 };
            let yy = y + 0.6 + p.r() * (hh - 1.2);
            let hr = 0.25 + p.r() * 0.3;
            let c = if ax { [xf + li, yy, zf + side] } else { [xf + side, yy, zf + li] };
            hole(p, s, c, hr);
        }
        if p.r() < 0.5 {
            let li = 1.0 + (p.r() * 3.0).floor();
            let side = if p.r() < 0.5 { 0.0 } else { wd - 0.25 };
            frame_box(&mut p.structs[s], ax, xf, zf, li, y + 0.75, side, li + 1.5, y + 1.75, side + 0.25, 0);
        }
    }
}

/// A power-line pylon (B9: at true size) `pylon_h` tall on a 4 × 4 m base: four steel legs leaning in, braced in rings
/// every 4 m with a diagonal a face, two cross arms across the line with their insulators (js/biomes.js `pylon`).
pub fn pylon(p: &mut Plot, x: i32, z: i32, g: i32, lx: f64, lz: f64) -> Vec<WireEnd> {
    let hh = p.cfg.pylon_h;
    let (cx, cz) = (f64::from(x) + 2.0, f64::from(z) + 2.0);
    let rb = 6;
    let s = p.obj_struct("traliccio", x + 2 - rb, z + 2 - rb, 2 * rb, 2 * rb, g, hh.ceil() as i32 + 3);
    let m = fm::STEEL;
    let (px, pz) = (-lz, lx);
    let (xf, zf, gf) = (f64::from(x), f64::from(z), f64::from(g));
    let foot = [[xf + 0.25, zf + 0.25], [xf + 3.75, zf + 0.25], [xf + 3.75, zf + 3.75], [xf + 0.25, zf + 3.75]];
    let lean = |q: [f64; 2], k: f64| [q[0] + (cx - q[0]) * 0.55 * k, q[1] + (cz - q[1]) * 0.55 * k];
    for q in foot {
        let t = lean(q, 1.0);
        p.structs[s].fbeam(q[0], gf, q[1], t[0], gf + hh, t[1], 0.5, m);
    }
    let (mut h0, mut zig) = (0.0, 0);
    let mut h = 4.0;
    while h < hh {
        let r0: Vec<[f64; 2]> = foot.iter().map(|&q| lean(q, h0 / hh)).collect();
        let r1: Vec<[f64; 2]> = foot.iter().map(|&q| lean(q, h / hh)).collect();
        for i in 0..4 {
            let (a, b, c, e) = (r1[i], r1[(i + 1) % 4], r0[i], r0[(i + 1) % 4]);
            if p.r() > 0.08 {
                p.structs[s].fbeam(a[0], gf + h, a[1], b[0], gf + h, b[1], 0.25, m);
            }
            if p.r() > 0.1 {
                if (i + zig) % 2 == 1 {
                    p.structs[s].fbeam(c[0], gf + h0, c[1], b[0], gf + h, b[1], 0.25, m);
                } else {
                    p.structs[s].fbeam(e[0], gf + h0, e[1], a[0], gf + h, a[1], 0.25, m);
                }
            }
        }
        h0 = h;
        zig += 1;
        h += 4.0;
    }
    let mut ends = Vec::new();
    let mut arm = |st: &mut Fine, y: f64, l: f64, cut: bool| {
        let far = if cut { l * 0.45 } else { l };
        st.fbeam(cx - px * l, y, cz - pz * l, cx + px * far, y, cz + pz * far, 0.25, m);
        let sides: &[f64] = if cut { &[-1.0] } else { &[-1.0, 1.0] };
        for &sv in sides {
            let (ex, ez) = (cx + px * l * sv, cz + pz * l * sv);
            st.fbeam(cx + px * 0.6 * sv, y + 1.5, cz + pz * 0.6 * sv, cx + px * l * 0.7 * sv, y, cz + pz * l * 0.7 * sv, 0.25, m);
            st.fbox(ex - 0.125, y - 1.25, ez - 0.125, ex + 0.125, y, ez + 0.125, fm::GLASS);
            ends.push(WireEnd { p: [ex, y - 1.25, ez], at: [ex, y + 0.125, ez] });
        }
    };
    let cut = p.r() < 0.25;
    let st = &mut p.structs[s];
    arm(st, gf + hh - 6.0, 4.5, false);
    arm(st, gf + hh - 2.0, 3.5, cut);
    st.fbeam(cx, gf + hh, cz, cx, gf + hh + 2.0, cz, 0.25, m);
    ends
}

/// A wall panel of a 1 m cell along x (`ax`) or z: from `a0` to `a1` along it, `t0` to `t1` across it.
#[allow(clippy::too_many_arguments)]
fn panel(st: &mut Fine, ax: bool, x: f64, z: f64, a0: f64, y0: f64, a1: f64, y1: f64, t0: f64, t1: f64, m: u8) {
    if ax {
        st.fbox(x + a0, y0, z + t0, x + a1, y1, z + t1, m);
    } else {
        st.fbox(x + t0, y0, z + a0, x + t1, y1, z + a1, m);
    }
}

/// A perimeter wall `len` metres from (x0, z0) along x (`ax`) or z: half a metre thick, 2.5 m tall, a pillar every
/// 3 m, broken down here and there (js/biomes.js `perimWall`).
#[allow(clippy::too_many_arguments)]
pub fn perim_wall(p: &mut Plot, x0: i32, z0: i32, len: i32, ax: bool, g: i32, m: u8) {
    let s = p.obj_struct("muro", x0, z0, if ax { len } else { 1 }, if ax { 1 } else { len }, g, 4);
    let gf = f64::from(g);
    let st = &mut p.structs[s];
    for k in 0..len {
        let (x, z) = if ax { (x0 + k, z0) } else { (x0, z0 + k) };
        let pil = k % 3 == 0;
        let h = hash2(x, z, 91);
        let (xf, zf) = (f64::from(x), f64::from(z));
        if !pil && h < 0.12 {
            let top = gf + 0.25 + (hash2(x, z, 92) * 2.0).floor() * 0.25;
            panel(st, ax, xf, zf, 0.0, gf, 1.0, top, 0.25, 0.75, if m == fm::CONC { fm::RUBC } else { fm::RUBB });
            if m == fm::CONC && hash2(x, z, 93) < 0.6 {
                st.fbox(xf + 0.375, gf + 0.25, zf + 0.375, xf + 0.625, gf + 1.0, zf + 0.625, fm::RUST);
            }
            continue;
        }
        let top = if pil {
            3.0
        } else if h < 0.3 {
            1.25 + (hash2(x, z, 94) * 3.0).floor() * 0.25
        } else {
            2.5
        };
        if pil {
            st.fbox(xf, gf, zf, xf + 1.0, gf + top, zf + 1.0, fm::CONC);
            if hash2(x, z, 95) < 0.7 {
                st.fbox(xf, gf + top - 0.25, zf, xf + 1.0, gf + top, zf + 1.0, fm::RUBC);
            }
        } else {
            panel(st, ax, xf, zf, 0.0, gf, 1.0, gf + top, 0.25, 0.75, m);
            panel(st, ax, xf, zf, 0.0, gf, 1.0, gf + 0.25, 0.25, 0.75, if m == fm::BRICK { fm::CONC } else { fm::RUBC });
            if top < 2.5 {
                if m == fm::CONC && hash2(x, z, 96) < 0.5 {
                    st.fbox(xf + 0.375, gf + top, zf + 0.375, xf + 0.625, gf + top + 0.5, zf + 0.625, fm::RUST);
                }
            } else if hash2(x, z, 97) < 0.5 {
                panel(st, ax, xf, zf, 0.0, gf + top - 0.25, 1.0, gf + top, 0.25, 0.75, fm::RUBC);
            }
        }
    }
}

/// A Czech hedgehog: three rusty steel beams crossed at the middle, 1.6 m tall (js/biomes.js `hedgehog`).
pub fn hedgehog(p: &mut Plot, x: i32, z: i32, g: i32) {
    // its columns kept as the JS's structure keeps them; the hedgehog itself is a model ([`PropKind::Hedgehog`])
    p.obj_struct("riccio", x - 1, z - 1, 3, 3, g, 3);
    let mut h = Prop::new(PropKind::Hedgehog, f64::from(x) + 0.5, f64::from(g), f64::from(z) + 0.5);
    h.size = [1.8, 1.6, 1.8];
    h.fm = fm::RUST;
    p.props.push(h);
}

/// B1: a plot's wall or fence, `len` metres from (x0, z0) along x (`ax`) or z, following the ground, a gap from
/// `gap.0` to `gap.1` for the gate (js/biomes.js `plotFence`).
#[allow(clippy::too_many_arguments)]
pub fn plot_fence(p: &mut Plot, x0: i32, z0: i32, len: i32, ax: bool, wall: bool, gap: (i32, i32)) {
    let mut cells = Vec::new();
    let (mut lo, mut hi) = (i32::MAX, i32::MIN);
    for k in 0..len {
        if k >= gap.0 && k < gap.1 {
            continue;
        }
        let (x, z) = if ax { (x0 + k, z0) } else { (x0, z0 + k) };
        if !p.in_map(x, z) {
            continue;
        }
        let i = p.idx(x, z);
        let g = p.ground(x, z);
        if g < 1 || p.sown[i] != 0 || p.road[i] != 0 || p.bld[i] || p.wet(i, g, 0.5) || p.stand[i] {
            continue;
        }
        cells.push((k, x, z, g));
        lo = lo.min(g);
        hi = hi.max(g);
    }
    if cells.is_empty() {
        return;
    }
    let s = p.obj_struct(if wall { "muro di cinta" } else { "staccionata" }, x0, z0, if ax { len } else { 1 }, if ax { 1 } else { len }, lo, hi - lo + 2);
    let m = if !wall {
        fm::WOOD
    } else if p.r() < 0.5 {
        fm::BRICK
    } else {
        fm::CONC
    };
    let ns = (p.r() * 9999.0).floor() as i32;
    if wall {
        p.structs[s].tint = p.building_tint(m);
    }
    let st = &mut p.structs[s];
    for (k, x, z, g) in cells {
        let (xf, zf, gf) = (f64::from(x), f64::from(z), f64::from(g));
        let h = hash2(x, z, ns);
        if wall {
            if h < 0.1 {
                let top = gf + 0.25 + (hash2(x, z, ns + 1) * 2.0).floor() * 0.25;
                panel(st, ax, xf, zf, 0.0, gf, 1.0, top, 0.25, 0.75, if m == fm::BRICK { fm::RUBB } else { fm::RUBC });
                continue;
            }
            // broken down to a metre at the least, still cover for a man crouched (`cover_min_m`)
            let top = if h < 0.22 { gf + 1.0 } else { gf + 1.25 };
            panel(st, ax, xf, zf, 0.0, gf, 1.0, top - 0.25, 0.25, 0.75, m);
            panel(st, ax, xf, zf, 0.0, top - 0.25, 1.0, top, 0.25, 0.75, fm::CONC);
        } else {
            if k % 2 == 0 {
                panel(st, ax, xf, zf, 0.375, gf, 0.625, gf + 1.25, 0.375, 0.625, fm::WOOD);
            }
            if h > 0.15 {
                panel(st, ax, xf, zf, 0.0, gf + 0.5, 1.0, gf + 0.75, 0.375, 0.625, fm::WOOD);
            }
            if hash2(x, z, ns + 3) > 0.15 {
                panel(st, ax, xf, zf, 0.0, gf + 0.95, 1.0, gf + 1.2, 0.375, 0.625, fm::WOOD);
            }
            for (a, ai) in [(0.0, 0), (0.5, 1)] {
                if hash2(x * 2 + ai, z, ns + 5) > 0.35 {
                    panel(st, ax, xf, zf, a + 0.125, gf + 0.25, a + 0.375, gf + 1.125, 0.375, 0.625, fm::WOOD);
                }
            }
        }
    }
}

/// B1: a plot's enclosure, the ring of the box `w` × `d` from (x0, z0), its 2 m gate in the middle of the side toward
/// `face` (js/biomes.js `plotRing`).
#[allow(clippy::too_many_arguments)]
pub fn plot_ring(p: &mut Plot, x0: i32, z0: i32, w: i32, d: i32, face: [f64; 2], wall: bool) {
    let side = if face[0].abs() > face[1].abs() {
        if face[0] > 0.0 { 'e' } else { 'w' }
    } else if face[1] > 0.0 {
        's'
    } else {
        'n'
    };
    let (gx, gz) = (w / 2 - 1, d / 2 - 2);
    let gate = |sd: char, g0: i32| if side == sd { (g0, g0 + 2) } else { (-1, -1) };
    plot_fence(p, x0, z0, w, true, wall, gate('n', gx));
    plot_fence(p, x0, z0 + d - 1, w, true, wall, gate('s', gx));
    plot_fence(p, x0, z0 + 1, d - 2, false, wall, gate('w', gz));
    plot_fence(p, x0 + w - 1, z0 + 1, d - 2, false, wall, gate('e', gz));
}

/// B1: a sidewalk round a lot, a metre wide (the ring of the box `w` × `d` from (x0, z0)): slabs 25 cm thick, a
/// concrete kerb along the street edge, a slab gone here and there (js/biomes.js `sidewalk`).
pub fn sidewalk(p: &mut Plot, x0: i32, z0: i32, w: i32, d: i32) {
    let mut cols = Vec::new();
    let mut ring = Vec::new();
    let (mut lo, mut hi) = (i32::MAX, i32::MIN);
    for dz in 0..d {
        for dx in 0..w {
            if dx > 0 && dz > 0 && dx < w - 1 && dz < d - 1 {
                continue;
            }
            let (x, z) = (x0 + dx, z0 + dz);
            if !p.in_map(x, z) {
                continue;
            }
            let i = p.idx(x, z);
            let g = p.ground(x, z);
            if g < 1 || p.wet(i, g, 0.5) || p.road[i] != 0 {
                continue;
            }
            ring.push((dx, dz, x, z, g));
            if p.sown[i] == 0 {
                cols.push(i);
            }
            lo = lo.min(g);
            hi = hi.max(g);
        }
    }
    if ring.is_empty() {
        return;
    }
    // a metre below the lowest cell: the slabs' footing down to the voxel ground (bilinear between the cells' middles,
    // up to half a metre under a cell's whole metre)
    let s = p.new_struct("marciapiede", x0, z0, w, d, lo, hi - lo + 1, 1, Some(&cols));
    p.structs[s].obj = true;
    let f = p.f;
    let ff = f64::from(f);
    let pave_broken = p.cfg.pave_broken;
    for (dx, dz, x, z, g) in ring {
        for iz in 0..f {
            for ix in 0..f {
                let kerb = (dx == 0 && ix == 0) || (dx == w - 1 && ix == f - 1) || (dz == 0 && iz == 0) || (dz == d - 1 && iz == f - 1);
                if !kerb && hash2((x * f + ix) >> 1, (z * f + iz) >> 1, 913) < pave_broken {
                    continue;
                }
                let m = if kerb { fm::CONC } else { fm::PAVE };
                let (fx, fz) = (f64::from(x) + (f64::from(ix) + 0.5) / ff, f64::from(z) + (f64::from(iz) + 0.5) / ff);
                p.fput(fx, f64::from(g) + 0.5 / ff, fz, m);
                // the footing: concrete under the slab down to the ground's voxels, so no slab hangs over a dip
                let ground = (f64::from(super::columns::ground_at(p.land, fx as f32, fz as f32)) * ff).round() as i32;
                for k in ground..g * f {
                    p.fput(fx, (f64::from(k) + 0.5) / ff, fz, fm::CONC);
                }
            }
        }
    }
}

/// T6 (director, 6 December 2026): the quays of a city's river. Where the river's water lies more than `QUAY_STEP_M`
/// under the city's level ([`super::relief::Relief::quay`]), the city's edge cell is a wall of concrete from the low
/// side's ground to a parapet `QUAY_PARAPET_M` over the street, works of man, straight in its section; the roads pass
/// through. One structure a `QUAY_TILE` square of the map, so none is larger than that.
pub fn quay_walls(p: &mut Plot) {
    const QUAY_STEP_M: f32 = 1.0;
    const QUAY_PARAPET_M: f64 = 0.75;
    if p.land.quay.is_empty() {
        return;
    }
    let n = p.n;
    let mut cells: Vec<(i32, i32, f64, f64)> = Vec::new();
    for z in 1..n - 1 {
        for x in 1..n - 1 {
            let i = p.idx(x, z);
            let lv = p.land.quay[i];
            if !lv.is_finite() || p.road[i] != 0 || p.sown[i] != 0 || p.bld[i] || p.keep[i] {
                continue;
            }
            let hi = p.land.hf[i];
            if p.land.wt[i] >= 0.0 && p.land.wt[i] > hi {
                continue;
            }
            let low = [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().map(|&(dx, dz)| p.land.hf[p.idx(x + dx, z + dz)]).fold(f32::MAX, f32::min);
            if hi - low < QUAY_STEP_M {
                continue;
            }
            cells.push((x, z, f64::from(low).floor(), f64::from(hi) + QUAY_PARAPET_M));
        }
    }
    concrete_walls(p, "muro di sponda", cells);
}

/// T4 (road revision): a main road's retaining walls ([`super::relief::Relief::road_walls`]), concrete from the lower
/// side's ground to the higher, with a parapet over a fill; each cell's last wall counts, and only where its ground
/// still lies at the wall's foot and nothing else took the cell.
pub fn road_walls(p: &mut Plot) {
    let mut last: std::collections::HashMap<usize, (f32, f32)> = std::collections::HashMap::new();
    for &(i, lo, hi) in &p.land.road_walls {
        last.insert(i, (lo, hi));
    }
    let n = p.n;
    let mut cells: Vec<(i32, i32, f64, f64)> = last
        .into_iter()
        .filter(|&(i, (lo, hi))| {
            let dry = p.land.wt[i] < 0.0 || p.land.wt[i] < p.land.hf[i];
            dry && p.road[i] == 0 && !p.bld[i] && p.sown[i] == 0 && (p.land.hf[i] - lo).abs() <= 0.3 && hi - lo > 0.5
        })
        // its foot a metre into the ground as it lies now, so it stands on it
        .map(|(i, (_, hi))| ((i % n as usize) as i32, (i / n as usize) as i32, (f64::from(p.land.hf[i]) - 1.0).floor().max(0.0), f64::from(hi)))
        .collect();
    cells.sort_by_key(|c| (c.1, c.0));
    for c in &cells {
        let i = p.idx(c.0, c.1);
        p.keep[i] = true;
    }
    concrete_walls(p, "muro di sostegno", cells);
}

/// Walls of concrete, one structure a `QUAY_TILE` square of the map, each cell a column from its foot to its top.
fn concrete_walls(p: &mut Plot, name: &'static str, cells: Vec<(i32, i32, f64, f64)>) {
    const QUAY_TILE: i32 = 32;
    let ff = f64::from(p.f);
    let mut tiles: Vec<((i32, i32), Vec<(i32, i32, f64, f64)>)> = Vec::new();
    for c in cells {
        let t = (c.0 / QUAY_TILE, c.1 / QUAY_TILE);
        match tiles.iter_mut().find(|x| x.0 == t) {
            Some(x) => x.1.push(c),
            None => tiles.push((t, vec![c])),
        }
    }
    for (_, cs) in tiles {
        let (x0, z0) = cs.iter().fold((i32::MAX, i32::MAX), |a, c| (a.0.min(c.0), a.1.min(c.1)));
        let (x1, z1) = cs.iter().fold((i32::MIN, i32::MIN), |a, c| (a.0.max(c.0), a.1.max(c.1)));
        let foot = cs.iter().fold(f64::MAX, |a, c| a.min(c.2)).max(0.0) as i32;
        let top = cs.iter().fold(f64::MIN, |a, c| a.max(c.3)).ceil() as i32;
        let cols: Vec<usize> = cs.iter().map(|c| p.idx(c.0, c.1)).collect();
        let s = p.new_struct(name, x0, z0, x1 - x0 + 1, z1 - z0 + 1, foot, (top - foot).max(1), 0, Some(&cols));
        p.structs[s].obj = true;
        for &(x, z, lo, hi) in &cs {
            for iz in 0..p.f {
                for ix in 0..p.f {
                    let (fx, fz) = (f64::from(x) + (f64::from(ix) + 0.5) / ff, f64::from(z) + (f64::from(iz) + 0.5) / ff);
                    for k in (lo * ff).round() as i32..(hi * ff).round() as i32 {
                        p.fput(fx, (f64::from(k) + 0.5) / ff, fz, fm::CONC);
                    }
                }
            }
        }
    }
}

/// T3: a canal's walls (works of man): along each side of every run, concrete `wall_m` thick from the voxel ground
/// of its bed up to `bank_h_m` over its water, the face toward the water straight; none where a road crosses it. Each
/// side of a run is one structure, so a blown stretch falls as a wall does.
pub fn canal_walls(p: &mut Plot) {
    let canals = p.land.canals.clone();
    let fr = p.land.frame;
    let f = p.f;
    let ff = f64::from(f);
    for c in &canals {
        let top = f64::from(c.level) + c.bank_h_m;
        // the cells along each side: the water's edge, within a wall's thickness and a metre of the face
        let cross = |cx: f64, cz: f64| (c.b[0] - c.a[0]) * (cz - c.a[1]) - (c.b[1] - c.a[1]) * (cx - c.a[0]);
        let mut sides: [Vec<(i32, i32)>; 2] = [Vec::new(), Vec::new()];
        for z in 0..p.n {
            for x in 0..p.n {
                let [cx, cz] = fr.canon(x as usize, z as usize);
                let d = c.dist(cx, cz);
                if d < c.half_m - c.wall_m - 1.0 || d > c.half_m + 0.8 {
                    continue;
                }
                let i = p.idx(x, z);
                if p.road[i] != 0 || p.sown[i] != 0 {
                    continue;
                }
                sides[usize::from(cross(cx, cz) > 0.0)].push((x, z));
            }
        }
        for cells in &sides {
            if cells.is_empty() {
                continue;
            }
            let (x0, z0) = cells.iter().fold((i32::MAX, i32::MAX), |a, &(x, z)| (a.0.min(x), a.1.min(z)));
            let (x1, z1) = cells.iter().fold((i32::MIN, i32::MIN), |a, &(x, z)| (a.0.max(x), a.1.max(z)));
            let cols: Vec<usize> = cells.iter().map(|&(x, z)| p.idx(x, z)).collect();
            let bed = (f64::from(c.level) - c.depth_m).floor() as i32;
            let s = p.new_struct("muro del canale", x0, z0, x1 - x0 + 1, z1 - z0 + 1, bed.max(0), (top.ceil() as i32 - bed.max(0)).max(1), 0, Some(&cols));
            p.structs[s].obj = true;
            for &(x, z) in cells {
                for iz in 0..f {
                    for ix in 0..f {
                        let (fx, fz) = (f64::from(x) + (f64::from(ix) + 0.5) / ff, f64::from(z) + (f64::from(iz) + 0.5) / ff);
                        let [cx, cz] = fr.canon_f(fx, fz);
                        let d = c.dist(cx, cz);
                        if d < c.half_m - c.wall_m || d >= c.half_m {
                            continue;
                        }
                        let ground = (f64::from(super::columns::ground_at(p.land, fx as f32, fz as f32)) * ff).round() as i32;
                        for k in ground..(top * ff).round() as i32 {
                            p.fput(fx, (f64::from(k) + 0.5) / ff, fz, fm::CONC);
                        }
                    }
                }
            }
        }
    }
}

/// The wall, half a metre thick, that closes a metre's alley at the street (js/biomes.js `alleyWall`).
#[allow(clippy::too_many_arguments)]
pub fn alley_wall(p: &mut Plot, x: i32, z: i32, g: i32, ax: bool, off: f64, h: f64, m: u8) {
    let (xf, zf, gf) = (f64::from(x), f64::from(z), f64::from(g));
    for ia in 0..4 {
        let a = 0.125 + f64::from(ia) * 0.25;
        for ib in 0..2 {
            let b = 0.125 + f64::from(ib) * 0.25;
            let mut y = gf + 0.125;
            while y < gf + h {
                let mm = if y > gf + h - 0.25 { fm::CONC } else { m };
                if ax {
                    p.fput(xf + a, y, zf + off + b, mm);
                } else {
                    p.fput(xf + off + b, y, zf + a, mm);
                }
                y += 0.25;
            }
        }
    }
}

/// B2: a row house, `w` (5-7) metres of street front and `d` deep, 2-4 storeys of masonry, a pitched or a flat roof,
/// the door to the street; with `shop` a shop's front on the ground floor (js/biomes.js `rowHouse`).
#[allow(clippy::too_many_arguments)]
pub fn row_house(p: &mut Plot, x: i32, z: i32, w: i32, d: i32, g: i32, face: [f64; 2], shop: bool) {
    let brick = p.r() < 0.35;
    let fl = 2 + (p.r() * 3.0).floor() as i32;
    let corner = if brick || p.r() < 0.4 { fm::BRICK } else { fm::PLAST };
    let roof = if p.r() < 0.55 { Roof::Gable } else { Roof::Flat };
    let roof_t = if p.r() < 0.8 { fm::TILE } else { fm::METAL };
    let chimney = p.r() < 0.4;
    let shutter = if shop { [0, 1, 1, 2][(p.r() * 4.0).floor() as usize] } else { 0 };
    let ruin = p.cfg.struct_ruin * (0.5 + p.r() * 0.9);
    let o = House {
        name: "casa a schiera",
        wall: if brick { fm::BRICK } else { fm::PLAST },
        corner: Some(corner),
        floors: fl,
        roof,
        roof_t: Some(roof_t),
        chimney,
        face,
        shop_front: shop,
        shutter,
        ruin: Some(ruin),
        ..Default::default()
    };
    house::build(p, x, z, w, d, g, &o);
    if shop {
        shop_sign(p, x, z, w, d, g, face);
    }
}

/// The widths (5-7 m) of the houses in a row `len` metres long, a metre's alley between two (js `rowWidths`).
pub fn row_widths(p: &mut Plot, len: i32) -> Vec<i32> {
    for _ in 0..40 {
        let mut ws = Vec::new();
        let mut s = -1;
        while s < len - 5 {
            let w = 5 + (p.r() * 3.0).floor() as i32;
            if s + 1 + w > len {
                break;
            }
            ws.push(w);
            s += 1 + w;
        }
        if !ws.is_empty() && (s == len - 1 || s == len) {
            let k = ws.len();
            return ws.iter().enumerate().map(|(i, &w)| if i == k - 1 { w + (len - s) } else { w }).collect();
        }
    }
    vec![len]
}

/// B1/B2: a terrace block - row houses along both long streets, back to back over a 2 m yard (js `terraceBlock`).
pub fn terrace_block(p: &mut Plot, x: i32, z: i32, g: i32, bx: i32, bz: i32) {
    let d = (bz - 2) / 2;
    for (rz, face, off, wz) in [(z + bz - d, [0.0, 1.0], 0.5, z + bz - 1), (z, [0.0, -1.0], 0.0, z)] {
        let mut px = x;
        let ws = row_widths(p, bx);
        let k_last = ws.len() - 1;
        for (k, w) in ws.into_iter().enumerate() {
            let shop = p.r() < p.cfg.shop_share;
            row_house(p, px, rz, w, d, g, face, shop);
            px += w;
            if k < k_last {
                if p.r() < 0.6 {
                    let m = if p.r() < 0.5 { fm::BRICK } else { fm::CONC };
                    alley_wall(p, px, wz, g, true, off, 2.5, m);
                }
                px += 1;
            }
        }
    }
}

/// B2: a block of flats on the front street - masonry of 3-5 storeys, or a frame with balconies and shops, a tower
/// now and then; yard walls close the rest of the front and the back street (js `flatsBlock`).
#[allow(clippy::too_many_arguments)]
pub fn flats_block(p: &mut Plot, x: i32, z: i32, g: i32, bx: i32, bz: i32, frame: bool) {
    let c = p.cfg.clone();
    let tower = frame && bx >= 12 && f64::from(p.tower_n) < c.tower_max && p.r() < c.city_tower;
    if tower {
        p.tower_n += 1;
    }
    let w = if tower { 12 } else { bx.min(11 + (p.r() * 6.0).floor() as i32) };
    let d = if tower { 10 } else { 8 + (p.r() * 3.0).floor() as i32 };
    let hx = if p.r() < 0.5 { x } else { x + bx - w };
    let hz = z + bz - d;
    let max_f = ((p.vh - g - 7) / 3).max(3);
    let want = if tower {
        c.tower_floors_min as i32 + (p.r() * (c.tower_floors_max - c.tower_floors_min + 1.0)).floor() as i32
    } else {
        3 + (p.r() * 3.0).floor() as i32
    };
    let fl = max_f.min(want);
    let brick = !frame && p.r() < 0.4;
    let wall = if brick {
        fm::BRICK
    } else if !frame || p.r() < 0.5 {
        fm::PLAST
    } else {
        fm::BRICK
    };
    let shape = if !tower && w >= 13 && p.r() < 0.35 { Shape::L } else { Shape::Rect };
    let shop = frame && p.r() < 0.7;
    let shop_front = !frame && p.r() < c.shop_share;
    let shutter = [0, 1, 2][(p.r() * 3.0).floor() as usize];
    let balcony = frame && !tower && p.r() < 0.75;
    let skeleton = tower && p.r() < 0.4;
    let ruin = c.struct_ruin * (0.8 + p.r() * 0.6);
    let o = House {
        name: if tower { "torre" } else { "palazzina" },
        wall,
        corner: Some(fm::CONC),
        floors: fl,
        face: [0.0, 1.0],
        shape,
        frame,
        shop,
        shop_front,
        shutter,
        balcony,
        skeleton,
        ruin: Some(ruin),
        ..Default::default()
    };
    house::build(p, hx, hz, w, d, g, &o);
    let t = if p.r() < 0.5 { fm::BRICK } else { fm::CONC };
    let rest = if hx == x { (x + w + 1, bx - w - 1) } else { (x, bx - w - 1) };
    if rest.1 > 1 {
        perim_wall(p, rest.0, z + bz - 1, rest.1, true, g, t);
    }
    perim_wall(p, x, z, bx, true, g, t);
}

/// An empty lot: heaps of rubble, a broken wall along the front street (js `emptyLot`).
pub fn empty_lot(p: &mut Plot, x: i32, z: i32, g: i32, bx: i32, bz: i32) {
    for _ in 0..26 {
        let rx = x + (p.r() * f64::from(bx)).floor() as i32;
        let rz = z + (p.r() * f64::from(bz)).floor() as i32;
        let m = if p.r() < 0.5 { fm::CONC } else { fm::BRICK };
        let y = p.col_top(rx, rz);
        p.put(rx, y, rz, m);
    }
    let m = if p.r() < 0.5 { fm::BRICK } else { fm::CONC };
    perim_wall(p, x, z + bz - 1, bx, true, g, m);
}

/// B7: a dumpster, 1.75 × 1 m and 1.25 m tall (along x when `ax`): a steel bin, hollow, its lid half open or gone.
pub fn dumpster(p: &mut Plot, x: i32, z: i32, g: i32, ax: bool) {
    // its columns kept as the JS's structure keeps them, and its draws; the bin itself is a model
    p.obj_struct("cassonetto", x, z, if ax { 2 } else { 1 }, if ax { 1 } else { 2 }, g, 2);
    // its paint (js: always drawn, four colours)
    let k = p.cfg.tint_bin.len();
    let pick = (p.r() * k as f64).floor() as usize;
    let v = p.r();
    let (xf, zf) = (f64::from(x), f64::from(z));
    let mut d = Prop::new(PropKind::Dumpster, if ax { xf + 1.0 } else { xf + 0.5 }, f64::from(g), if ax { zf + 0.5 } else { zf + 1.0 });
    d.yaw = if ax { 0.0 } else { PI / 2.0 };
    d.col = p.cfg.tint_bin.get(pick).copied();
    d.variant = if v < 0.5 {
        0
    } else if v < 0.8 {
        1
    } else {
        2
    };
    d.size = [1.75, 1.25, 1.0];
    p.props.push(d);
}

/// B7: a lot's street furniture: lamps at the sidewalk's corners and along its long sides (some gone), a dumpster or
/// two by the kerb, a burnt-out wreck in the carriageway (js `streetFurniture`).
pub fn street_furniture(p: &mut Plot, x: i32, z: i32, g: i32, bx: i32, bz: i32) {
    // the lamps at the sidewalk's corners and along its long sides, some gone
    let lamp = |p: &mut Plot, lx: i32, lz: i32, yaw: f64| {
        if !p.in_map(lx, lz) {
            return;
        }
        let lg = p.ground(lx, lz);
        if p.r() < p.cfg.lamp_share && (lg - g).abs() <= 1 {
            let mut l = Prop::new(PropKind::Lamp, f64::from(lx) + 0.5, f64::from(lg) + 0.25, f64::from(lz) + 0.5);
            l.anchor[1] = lg - 1;
            l.crush = true;
            l.yaw = yaw;
            p.props.push(l);
        }
    };
    lamp(p, x - 1, z - 1, PI * 0.75);
    lamp(p, x + bx, z - 1, PI * 0.25);
    lamp(p, x - 1, z + bz, -PI * 0.75);
    lamp(p, x + bx, z + bz, -PI * 0.25);
    if bx >= 15 {
        for lx in [x + jround(f64::from(bx) / 3.0), x + jround(f64::from(bx) * 2.0 / 3.0)] {
            lamp(p, lx, z - 1, PI / 2.0);
            lamp(p, lx, z + bz, -PI / 2.0);
        }
    }
    for _ in 0..2 {
        if p.r() < p.cfg.dumpster_share {
            let south = p.r() < 0.5;
            let dx = x + 1 + (p.r() * f64::from(bx - 3)).floor() as i32;
            let dz = if south { z + bz + 1 } else { z - 2 };
            if p.area_ok(dx, dz, 2, 1, 0, 1, 0) {
                let g = p.ground(dx, dz);
                dumpster(p, dx, dz, g, true);
            }
        }
    }
    if p.r() < 0.55 {
        let ax = p.r() < 0.5;
        let (cx, cz) = if ax {
            (x + (p.r() * f64::from(bx - 4)).floor() as i32, z + bz + 2)
        } else {
            (x + bx + 2, z + (p.r() * f64::from(bz - 4)).floor() as i32)
        };
        if p.area_ok(cx, cz, if ax { 4 } else { 2 }, if ax { 2 } else { 4 }, 0, 1, 0) {
            let body = [fm::RUST, fm::RUST, fm::METAL, fm::RAID, fm::STRIPE][(p.r() * 5.0).floor() as usize];
            let g = p.col_top(cx, cz);
            fine_car(p, cx, cz, g, ax, body);
        }
    }
}

/// An industrial zone, 28 × 22 m: a warehouse on steel trusses, rows of containers, a steel water tower, a fuel tank,
/// a perimeter wall behind and on one side, hedgehogs at the gate (js `industrialZone`).
pub fn industrial_zone(p: &mut Plot) -> bool {
    let (w, d) = (28, 22);
    let Some(a) = p.find_area(w, d, Find { flat: 4, margin: 1, road: 2, tries: 200, ..Default::default() }) else {
        return false;
    };
    p.level_ground(a.x, a.z, w, d, a.g, 1);
    let (x, z, g) = (a.x, a.z, a.g);
    let wall = if p.r() < 0.5 { fm::METAL } else { fm::RUST };
    let roof = if p.r() < 0.6 { Roof::Gable } else { Roof::Shed };
    let ruin = p.cfg.struct_ruin * (0.3 + p.r() * 0.6);
    let o = House {
        name: "capannone",
        wall,
        corner: Some(fm::CONC),
        floors: 2,
        hall: true,
        trusses: true,
        frame: true,
        roof,
        roof_t: Some(fm::METAL),
        door_w: 3,
        door_h: 3.0,
        face: [0.0, 1.0],
        ruin: Some(ruin),
        ..Default::default()
    };
    house::build(p, x + 2, z + 2, 12, 9, g, &o);
    for k in 0..3 {
        let st = p.r() < 0.4;
        container(p, x + 16, z + 2 + k * 3, g, true, st);
        if p.r() < 0.6 {
            let st = p.r() < 0.3;
            container(p, x + 16, z + 11 + k * 3, g, true, st);
        }
    }
    water_tower(p, x + 3, z + 14, g, true);
    fine_cylinder(p, f64::from(x + 10), f64::from(z + 16), 2.6, f64::from(g), 6.0, fm::METAL, Some(fm::STRIPE), Some(fm::RUST), None);
    let m = if p.r() < 0.5 { fm::CONC } else { fm::BRICK };
    perim_wall(p, x, z + d - 1, w, true, g, m);
    perim_wall(p, x + w - 1, z, d - 6, false, g, fm::CONC);
    for k in 0..3 {
        hedgehog(p, x + w - 1 + if k % 2 == 1 { 2 } else { 0 }, (f64::from(z + d - 5) + f64::from(k) * 1.5) as i32, g);
    }
    p.keep_area(x, z, w, d, 1);
    true
}

/// A power line across the map: a straight run from edge to edge, a pylon every `pylon_gap` metres where the ground
/// lets it (js `powerLine`; the wires come with the props). Returns the pylons.
pub fn power_line(p: &mut Plot) -> u32 {
    if p.cfg.pylon_gap <= 0.0 {
        return 0;
    }
    let n = f64::from(p.n);
    let a = p.r() * PI;
    let cx = n * (0.3 + p.r() * 0.4);
    let cz = n * (0.3 + p.r() * 0.4);
    let (dx, dz) = (a.cos(), a.sin());
    let gap = p.cfg.pylon_gap.max(10.0);
    let mut count = 0;
    let mut prev: Option<Vec<WireEnd>> = None;
    let mut t = -n;
    while t <= n {
        let (ox, oz) = (jround(cx + dx * t), jround(cz + dz * t));
        t += gap;
        // (and the square its arms reach free of any other structure: a cell another owns keeps the pylon's voxels
        // out, and its wires would hang on nothing)
        let reach_free = (-4..8).all(|dz| (-4..8).all(|dx| !p.in_map(ox + dx, oz + dz) || (p.sown[p.idx(ox + dx, oz + dz)] == 0 && !p.bld[p.idx(ox + dx, oz + dz)])));
        if ox < 7 || oz < 7 || ox > p.n - 11 || oz > p.n - 11 || !p.area_ok(ox - 1, oz - 1, 6, 6, 0, 2, 1) || !reach_free {
            prev = None;
            continue;
        }
        let g = p.area_g(ox, oz, 4, 4);
        p.level_ground(ox, oz, 4, 4, g, 0);
        let ends = pylon(p, ox, oz, g, dx, dz);
        p.keep_area(ox - 2, oz - 2, 8, 8, 0);
        count += 1;
        // B7: the conductors from the last pylon
        p.string_wires(prev.as_deref(), &ends, 0.04);
        prev = Some(ends);
    }
    count
}

/// A farmstead: farmhouse, barn, a silo or a water tower, hay, a fence round the yard (js `farmstead`).
pub fn farmstead(p: &mut Plot) -> bool {
    let Some(a) = p.find_area(18, 16, Find { flat: 3, margin: 2, score: Score::Farm, tries: 120, ..Default::default() }) else {
        return false;
    };
    p.level_ground(a.x, a.z, 18, 16, a.g, 1);
    let g = a.g;
    farmhouse(p, a.x + 1, a.z + 1, g, [0.0, 1.0]);
    barn(p, a.x + 10, a.z + 1, g, [0.0, 1.0]);
    if p.r() < 0.5 {
        silo(p, a.x + 4, a.z + 12, g);
    } else {
        water_tower(p, a.x + 2, a.z + 10, g, false);
    }
    for k in 0..4 {
        let (hx, hz) = (a.x + 9 + k * 2, a.z + 13);
        hay_bale(p, hx, g, hz);
        hay_bale(p, hx + 1, g, hz);
        if k % 2 == 1 {
            hay_bale(p, hx, g + 1, hz);
        }
    }
    plot_fence(p, a.x, a.z + 15, 18, true, false, (7, 9));
    plot_fence(p, a.x + 17, a.z, 15, false, false, (5, 7));
    p.props.push(barrel(f64::from(a.x) + 8.5, f64::from(g), f64::from(a.z) + 7.5, g, 0x56693a));
    p.keep_area(a.x, a.z, 18, 16, 1);
    true
}

/// A village: a church and its bell tower (or a well) on a paved square, houses round it on their plots with their
/// doors to the square (js `village`).
pub fn village(p: &mut Plot) -> bool {
    // T4 (road revision, director 6 December 2026): on the lots, two streets crossing with the houses facing them
    if p.lots.is_some() {
        return village_cross(p);
    }
    let Some(c) = p.find_area(12, 12, Find { flat: 3, margin: 3, tries: 160, score: Score::Village, ..Default::default() }) else {
        return false;
    };
    village_round(p, c)
}

/// T4 (road revision, director 6 December 2026): a village on the lot grid, two streets crossing on the strips between
/// its lots, its square (the church or the well) on a lot's corner at the crossing, its houses on the lots along the
/// streets, each against its street with its door to it. A street is laid only from its first house to its last, so
/// where the hills leave few houses the village is a row along one street, never a ring round nothing. The crossing is
/// the one with the most free lots along its two streets; up to [`VILLAGE_HOUSES`] houses, the nearest lots first.
fn village_cross(p: &mut Plot) -> bool {
    let Some(l) = p.lots.clone() else { return false };
    let (pitch, gap) = (l.pitch, l.gap);
    let h = gap / 2;
    // the strip before lot k along an axis from `o`: [lo, hi)
    let strip = |o: i32, k: i32| (o + k * pitch - (gap - h), o + k * pitch + h);
    // the lots along the two streets of the crossing (ci, cj): the street along x between rows cj-1 and cj, the one
    // along z between columns ci-1 and ci; each with the side its street is on (0 +z, 1 -z, 2 +x, 3 -x)
    let arms = |ci: i32, cj: i32| -> Vec<(i32, i32, u8)> {
        let mut v = Vec::new();
        for a in ci - 2..=ci + 1 {
            v.push((a, cj - 1, 0));
            v.push((a, cj, 1));
        }
        for b in (cj - 2..=cj + 1).filter(|b| *b != cj - 1 && *b != cj) {
            v.push((ci - 1, b, 2));
            v.push((ci, b, 3));
        }
        v
    };
    let mut best: Option<(f64, i32, i32)> = None;
    for cj in 1..l.nz {
        for ci in 1..l.nx {
            let lots = arms(ci, cj);
            let free = lots.iter().filter(|&&(i, j, _)| l.free(i, j, 1, 1)).count();
            let centre = [(ci - 1, cj - 1), (ci, cj - 1), (ci - 1, cj), (ci, cj)].iter().filter(|&&(i, j)| l.free(i, j, 1, 1)).count();
            if centre < 2 || free < 4 {
                continue;
            }
            let s = free as f64 + p.r();
            if best.is_none_or(|b| s > b.0) {
                best = Some((s, ci, cj));
            }
        }
    }
    let Some((_, ci, cj)) = best else { return false };
    let (sx, sz) = (strip(l.ox, ci), strip(l.oz, cj));
    let (mx, mz) = ((sx.0 + sx.1) / 2, (sz.0 + sz.1) / 2);
    // the square on the corner of a central lot at the crossing
    let mut corners = vec![(ci - 1, cj - 1), (ci, cj - 1), (ci - 1, cj), (ci, cj)];
    for k in (1..corners.len()).rev() {
        let s = ((p.r() * (k + 1) as f64) as usize).min(k);
        corners.swap(k, s);
    }
    let mut square = None;
    for (i, j) in corners {
        if !l.free(i, j, 1, 1) {
            continue;
        }
        let r = l.interior(i, j, 1, 1);
        let x = if i == ci - 1 { r[2] - 12 } else { r[0] };
        let z = if j == cj - 1 { r[3] - 12 } else { r[1] };
        p.block = Some(r);
        let ok = p.area_ok(x, z, 12, 12, 1, 3, 2);
        p.block = None;
        if ok {
            let g = p.area_g(x, z, 12, 12);
            square = Some((i, j, Area { x, z, g }));
            break;
        }
    }
    let (lived, pm) = if let Some((i, j, c)) = square {
        if let Some(l) = p.lots.as_mut() {
            l.take(i, j, 1, 1);
        }
        p.village_lots.push(l.interior(i, j, 1, 1));
        let (_, _, lived, pm) = village_square(p, c);
        (lived, pm)
    } else {
        (if p.r() < p.cfg.village_lived { Some(Lived::Folk) } else { None }, jround(p.cfg.plot_margin))
    };
    // each street's reach along its axis: from its first house (or the square) to its last
    let mut reach = [(i32::MAX, i32::MIN); 2];
    if let Some((_, _, c)) = square {
        reach[0] = (c.x.min(mx), (c.x + 12).max(mx));
        reach[1] = (c.z.min(mz), (c.z + 12).max(mz));
    }
    let mut lots = arms(ci, cj);
    lots.sort_by_key(|&(i, j, _)| {
        let r = l.rect(i, j, 1, 1);
        ((r[0] + r[2]) / 2 - mx).abs() + ((r[1] + r[3]) / 2 - mz).abs()
    });
    let mut n = 0;
    for (i, j, side) in lots {
        if n >= VILLAGE_HOUSES {
            break;
        }
        if !p.lots.as_ref().is_some_and(|l| l.free(i, j, 1, 1)) {
            continue;
        }
        let q = l.interior(i, j, 1, 1);
        let w = 5 + (p.r() * 3.0).floor() as i32;
        let d = 5 + (p.r() * 2.0).floor() as i32;
        // against its street, along it at the lot's middle or a few metres either way
        let along_x = side < 2;
        let mut placed = None;
        for shift in [0, -4, 4] {
            let (hx, hz) = if along_x {
                ((q[0] + q[2]) / 2 - w / 2 + shift, if side == 0 { q[3] - pm - 1 - d } else { q[1] + pm + 1 })
            } else {
                (if side == 2 { q[2] - pm - 1 - w } else { q[0] + pm + 1 }, (q[1] + q[3]) / 2 - d / 2 + shift)
            };
            p.block = Some(q);
            let ok = p.area_ok(hx, hz, w, d, 1 + pm, 3, 2);
            p.block = None;
            if ok {
                placed = Some((hx, hz));
                break;
            }
        }
        let Some((hx, hz)) = placed else { continue };
        // its door to the street in front of it
        let front = if along_x { (hx + w / 2, mz) } else { (mx, hz + d / 2) };
        p.block = Some(q);
        village_house(p, hx, hz, w, d, front, lived, pm);
        p.block = None;
        if let Some(l) = p.lots.as_mut() {
            l.take(i, j, 1, 1);
        }
        p.village_lots.push(q);
        let k = usize::from(!along_x);
        let (a0, a1) = if along_x { (hx, hx + w) } else { (hz, hz + d) };
        reach[k] = (reach[k].0.min(a0.min(if along_x { mx } else { mz })), reach[k].1.max(a1.max(if along_x { mx } else { mz })));
        n += 1;
    }
    // the streets: the strip along x from its first house to its last, and the one along z
    if reach[0].0 < reach[0].1 {
        p.village_streets.push([reach[0].0 - 2, sz.0, reach[0].1 + 2, sz.1]);
    }
    if reach[1].0 < reach[1].1 {
        p.village_streets.push([sx.0, reach[1].0 - 2, sx.1, reach[1].1 + 2]);
    }
    n > 0 || square.is_some()
}

/// T4 (road revision, director 6 December 2026): a village's streets, asphalt, an orthogonal grid round its blocks (its
/// lots of 24 or 48 m, phase 8): the strip round each of its lots paved where nothing stands, no road runs and no water
/// lies, so the lots face their streets; then from the street nearest the road network a straight lane, one turn at
/// most, the strip's width, to it.
pub fn village_streets(p: &mut Plot) {
    let Some(gap) = p.lots.as_ref().map(|l| l.gap) else { return };
    let rects = p.village_streets.clone();
    if rects.is_empty() {
        return;
    }
    let n = p.n;
    let mut street = vec![false; (n * n) as usize];
    for r in &rects {
        for z in r[1]..r[3] {
            for x in r[0]..r[2] {
                if !p.in_map(x, z) || x < 2 || z < 2 || x >= n - 2 || z >= n - 2 {
                    continue;
                }
                let i = p.idx(x, z);
                if p.road[i] != 0 || p.bld[i] {
                    continue;
                }
                if p.pave_col(x, z, Pave::Worn) {
                    street[i] = true;
                    // nothing grows on a street
                    p.keep[i] = true;
                }
            }
        }
    }
    // the lane to the network: from the street cell nearest a road cell (within `LANE_MAX_M`), along x then along z
    const LANE_MAX_M: i32 = 48;
    let mut best: Option<(i32, [i32; 2], [i32; 2])> = None;
    for z in 0..n {
        for x in 0..n {
            if !street[p.idx(x, z)] || (x + z) % 2 != 0 {
                continue;
            }
            for dz in (-LANE_MAX_M..=LANE_MAX_M).step_by(2) {
                for dx in (-LANE_MAX_M..=LANE_MAX_M).step_by(2) {
                    let (rx, rz) = (x + dx, z + dz);
                    if !p.in_map(rx, rz) || p.road[p.idx(rx, rz)] == 0 {
                        continue;
                    }
                    let d = dx.abs() + dz.abs();
                    if best.is_none_or(|b| d < b.0) {
                        best = Some((d, [x, z], [rx, rz]));
                    }
                }
            }
        }
    }
    let Some((_, a, b)) = best else { return };
    let half = gap / 2;
    let lay = |p: &mut Plot, x: i32, z: i32, along_x: bool| {
        for k in -half..=half {
            let (cx, cz) = if along_x { (x, z + k) } else { (x + k, z) };
            if p.in_map(cx, cz) && p.road[p.idx(cx, cz)] == 0 && !p.bld[p.idx(cx, cz)] && p.pave_col(cx, cz, Pave::Worn) {
                let i = p.idx(cx, cz);
                p.keep[i] = true;
            }
        }
    };
    for x in a[0].min(b[0])..=a[0].max(b[0]) {
        lay(p, x, a[1], true);
    }
    for z in a[1].min(b[1])..=a[1].max(b[1]) {
        lay(p, b[0], z, false);
    }
}

/// The houses round a village's square (js `village`'s seven).
const VILLAGE_HOUSES: usize = 7;

/// The village round its square at `c`: the church or the well, then its houses.
fn village_round(p: &mut Plot, c: Area) -> bool {
    let (cx, cz, lived, pm) = village_square(p, c);
    let mut n = 0;
    for _ in 0..40 {
        if n >= VILLAGE_HOUSES {
            break;
        }
        let a = p.r() * 6.283;
        let rr = 13.0 + f64::from(pm) + p.r() * 6.0;
        let w = 5 + (p.r() * 3.0).floor() as i32;
        let d = 5 + (p.r() * 2.0).floor() as i32;
        let hx = jround(f64::from(cx) + a.cos() * rr - f64::from(w) / 2.0);
        let hz = jround(f64::from(cz) + a.sin() * rr - f64::from(d) / 2.0);
        if hx < 5 + pm || hz < 5 + pm || hx + w > p.n - 5 - pm || hz + d > p.n - 5 - pm || !p.area_ok(hx, hz, w, d, 1 + pm, 3, 2) {
            continue;
        }
        village_house(p, hx, hz, w, d, (cx, cz), lived, pm);
        n += 1;
    }
    true
}

/// A village's house at (`hx`, `hz`), `w` x `d`, its door to the square's middle `sq`, on its plot of `pm` metres.
#[allow(clippy::too_many_arguments)]
fn village_house(p: &mut Plot, hx: i32, hz: i32, w: i32, d: i32, sq: (i32, i32), lived: Option<Lived>, pm: i32) {
    let (cx, cz) = sq;
    let face = [f64::from(cx) - (f64::from(hx) + f64::from(w) / 2.0), f64::from(cz) - (f64::from(hz) + f64::from(d) / 2.0)];
    let ag = p.area_g(hx, hz, w, d);
    p.on_area(Some(Area { x: hx, z: hz, g: ag }), w, d, |p, x, z, gg| {
        let wall = [fm::PLAST, fm::BRICK, fm::PLAST, fm::ADOBE][(p.r() * 4.0).floor() as usize];
        let roof = if p.r() < 0.8 { Roof::Gable } else { Roof::Flat };
        let roof_t = if p.r() < 0.75 { fm::TILE } else { fm::METAL };
        let chimney = p.r() < 0.5;
        let floors = if p.r() < 0.3 { 2 } else { 1 };
        let shape = if p.r() < 0.3 { Shape::L } else { Shape::Rect };
        let o = House { name: "casa", lived, wall, corner: Some(fm::BRICK), roof, roof_t: Some(roof_t), chimney, floors, shape, face, ..Default::default() };
        house::build(p, x, z, w, d, gg, &o);
    });
    if pm > 0 {
        let wall = p.r() < 0.5;
        plot_ring(p, hx - pm - 1, hz - pm - 1, w + 2 * pm + 2, d + 2 * pm + 2, face, wall);
    }
}

/// A village's square at `c`, paved, with its church and bell tower or its well; returns its middle, whether its
/// houses are lived in, and their plots' margin.
fn village_square(p: &mut Plot, c: Area) -> (i32, i32, Option<Lived>, i32) {
    let (cx, cz) = (c.x + 6, c.z + 6);
    p.level_ground(c.x, c.z, 12, 12, c.g, 1);
    for dz in 0..12 {
        for dx in 0..12 {
            p.pave_col(c.x + dx, c.z + dz, Pave::Asphalt);
        }
    }
    p.keep_area(c.x, c.z, 12, 12, 1);
    if p.r() < 0.65 {
        church(p, c.x + 3, c.z + 2, c.g);
        belltower(p, c.x + 10, c.z + 8, c.g);
        p.keep_area(c.x + 10, c.z + 8, 3, 3, 1);
    } else {
        fine_cylinder(p, f64::from(cx), f64::from(cz), 1.6, f64::from(c.g), 1.0, fm::CONC, None, None, None);
        let mut well = Prop::new(PropKind::Well, f64::from(cx) + 0.5, f64::from(c.g) + 1.0, f64::from(cz) + 0.5);
        well.anchor[1] = c.g;
        p.props.push(well);
    }
    let lived = if p.r() < p.cfg.village_lived { Some(Lived::Folk) } else { None };
    (cx, cz, lived, jround(p.cfg.plot_margin))
}

/// The ruined city (B1): a street grid over a district of the map; each lot 20 × 12 m ringed by a sidewalk, between
/// carriageways of asphalt broken in patches; a terrace, a block of flats, a frame block or an empty lot on each; then
/// its street furniture (js `cityGrid`). Returns the lots built.
pub fn city_grid(p: &mut Plot, ns: i32) -> u32 {
    let n = p.n;
    let (bx, bz) = (20, 12);
    let sw = jround(p.cfg.street_w);
    let (sxs, szs) = (bx + 2 + sw, bz + 2 + sw);
    let ox = 6 + (p.r() * 6.0).floor() as i32;
    let oz = 6 + (p.r() * 6.0).floor() as i32;
    let district = |x: i32, z: i32| super::relief::city_district(x, z, ns);
    let mut lots = Vec::new();
    let mut ks: (Vec<i32>, Vec<i32>) = (Vec::new(), Vec::new());
    let mut kz = 0;
    while oz + kz * szs + bz < n - 6 {
        let mut kx = 0;
        while ox + kx * sxs + bx < n - 6 {
            let (x, z) = (ox + kx * sxs, oz + kz * szs);
            if district(x + bx / 2, z + bz / 2) {
                lots.push((x, z));
                ks.0.push(kx);
                ks.1.push(kz);
            }
            kx += 1;
        }
        kz += 1;
    }
    // T4 (road revision): the main streets, one along each axis through the district's middle (the strips past its
    // median lot), fresh asphalt with a dashed yellow centre line; the others worn asphalt without markings, never
    // earth; the patches where the asphalt broke worn on a main street too
    let median = |v: &mut Vec<i32>| {
        v.sort_unstable();
        v.get(v.len() / 2).copied()
    };
    let (mx0, mz0) = (median(&mut ks.0).map(|k| ox + k * sxs + bx + 1), median(&mut ks.1).map(|k| oz + k * szs + bz + 1));
    let main_z = |x: i32| mx0.is_some_and(|m| x >= m && x < m + sw);
    let main_x = |z: i32| mz0.is_some_and(|m| z >= m && z < m + sw);
    let f = p.f;
    let asph_broken = p.cfg.asph_broken;
    for &(x, z) in &lots {
        for dz in -1 - sw..bz + 1 + sw {
            for dx in -1 - sw..bx + 1 + sw {
                if dx >= -1 && dz >= -1 && dx <= bx && dz <= bz {
                    continue;
                }
                let (xx, zz) = (x + dx, z + dz);
                if !p.in_map(xx, zz) || p.road[p.idx(xx, zz)] != 0 {
                    continue;
                }
                if p.sites.iter().any(|s| f64::from(xx - s.x).hypot(f64::from(zz - s.z)) < f64::from(s.pad_r() + 1)) {
                    continue;
                }
                let (on_z, on_x) = (main_z(xx), main_x(zz));
                let fresh = (on_z || on_x) && fbm(f64::from(xx) / 3.5, f64::from(zz) / 3.5, ns + 17, 2) >= asph_broken;
                if !p.pave_col(xx, zz, if fresh { Pave::Asphalt } else { Pave::Worn }) || on_z == on_x {
                    continue;
                }
                // the centre line, a fine voxel wide in the street's middle, dashed 3 m on and 3 m off
                let along = if on_z { zz } else { xx };
                if along.rem_euclid(6) >= 3 {
                    continue;
                }
                let mid = if on_z { mx0.unwrap_or(0) } else { mz0.unwrap_or(0) } * f + sw * f / 2;
                for k in 0..f {
                    let (vx, vz) = if on_z { (mid, zz * f + k) } else { (xx * f + k, mid) };
                    p.marks.push(Mark::Paint([vx, vz]));
                }
            }
        }
    }
    let mut built = 0;
    for (lx, z) in lots {
        // a lot the water or the land's levels cut into: its halves, 9 m each
        let parts: Vec<(i32, i32)> = if p.area_ok(lx, z, bx, bz, 0, 4, 1) {
            vec![(lx, bx)]
        } else {
            [(lx, 9), (lx + bx - 9, 9)].into_iter().filter(|&(px, pw)| p.area_ok(px, z, pw, bz, 0, 4, 1)).collect()
        };
        for (x, w) in parts {
            let g = p.area_g(x, z, w, bz);
            let r = p.r();
            p.level_ground(x, z, w, bz, g, 1);
            let rows = p.cfg.city_rows;
            if r < rows {
                terrace_block(p, x, z, g, w, bz);
            } else if r < rows + 0.3 {
                flats_block(p, x, z, g, w, bz, false);
            } else if r < rows + 0.47 {
                flats_block(p, x, z, g, w, bz, true);
            } else {
                empty_lot(p, x, z, g, w, bz);
            }
            p.keep_area(x, z, w, bz, 1);
            sidewalk(p, x - 1, z - 1, w + 2, bz + 2);
            street_furniture(p, x, z, g, w, bz);
            built += 1;
        }
    }
    built
}

/// A lone ruin (js/world.js `buildRuin`): a ruined house, its door on the side facing the flattest ground, or a
/// broken wall.
pub fn build_ruin(p: &mut Plot, sx: i32, sz: i32, sh: i32) {
    let kind = p.r();
    let conc = p.r() < 0.55;
    p.r(); // (the JS draws a noise seed it does not use)
    if kind < 0.65 {
        let w = 4 + (p.r() * 4.0).floor() as i32;
        let d = 4 + (p.r() * 4.0).floor() as i32;
        let sides = [(0.0, -1.0, w / 2, -1), (0.0, 1.0, w / 2, d), (-1.0, 0.0, -1, d / 2), (1.0, 0.0, w, d / 2)];
        let (mut face, mut bd) = ([0.0, 1.0], 1e9);
        for (fx, fz, ox, oz) in sides {
            if !p.in_map(sx + ox, sz + oz) {
                continue;
            }
            let dh = f64::from((p.col_top(sx + ox, sz + oz) - sh).abs()) + p.r() * 0.5;
            if dh < bd {
                bd = dh;
                face = [fx, fz];
            }
        }
        p.level_ground(sx, sz, w, d, sh, 0);
        let floors = if p.r() < 0.3 { 2 } else { 1 };
        let ruin = 0.7 + p.r() * 0.3;
        let o = House { name: "rovina", wall: if conc { fm::CONC } else { fm::BRICK }, floors, face, ruin: Some(ruin), ..Default::default() };
        house::build(p, sx, sz, w, d, sh, &o);
    } else {
        // (T5, road revision: at most 7 m, inside its area, and it ends short of any road: no wall on a carriageway)
        let len = (5 + (p.r() * 7.0).floor() as i32).min(7);
        let h = 2 + (p.r() * 2.0).floor() as i32;
        let ax = p.r() < 0.5;
        let m = if conc { fm::CONC } else { fm::RUST };
        for k in 0..len {
            let (x, z) = if ax { (sx + k, sz) } else { (sx, sz + k) };
            let near_road = (-2..=2).any(|dz| (-2..=2).any(|dx| p.in_map(x + dx, z + dz) && p.road[p.idx(x + dx, z + dz)] != 0));
            if !p.in_map(x, z) || near_road {
                break;
            }
            let g = p.col_top(x, z);
            for y in 0..h - i32::from(k % 4 == 3) {
                p.put(x, g + y, z, m);
            }
        }
    }
}

/// A rock outcrop (natural ground): a cluster of rounded boulders, each a dome with its top broken by noise, a few
/// loose stones round them, grey with rusty patches (js/world.js `rockOutcrop`).
pub fn rock_outcrop(p: &mut Plot, x0: i32, z0: i32, r: f64, h: f64) {
    let ns = (p.r() * 9999.0).floor() as i32;
    let n = 2 + (p.r() * 3.0).floor() as i32;
    let top = (p.cfg.map_cliff + 1.0).max(h);
    let mut bs: Vec<(f64, f64, f64, f64)> = Vec::new();
    for k in 0..n {
        let a = p.r() * 6.283;
        let o = if k > 0 { r * (0.35 + p.r() * 0.45) } else { 0.0 };
        let rb = r * if k > 0 { 0.45 + p.r() * 0.35 } else { 0.7 + p.r() * 0.2 };
        let bh = top * if k > 0 { 0.55 + p.r() * 0.4 } else { 1.0 } + p.r();
        bs.push((f64::from(x0) + a.cos() * o, f64::from(z0) + a.sin() * o, rb.max(1.4), bh));
    }
    let loose = 3 + (p.r() * 4.0).floor() as i32;
    for _ in 0..loose {
        let a = p.r() * 6.283;
        let o = r * (1.1 + p.r() * 0.7);
        let rb = 1.3 + p.r() * 0.8;
        let bh = 1.0 + p.r() * 0.8;
        bs.push((f64::from(x0) + a.cos() * o, f64::from(z0) + a.sin() * o, rb, bh));
    }
    let rr = (r * 2.0).ceil() as i32 + 2;
    let wd = 2 * rr + 1;
    let mut ht = vec![0i32; (wd * wd) as usize];
    for dz in -rr..=rr {
        for dx in -rr..=rr {
            let (x, z) = (x0 + dx, z0 + dz);
            if !p.in_map(x, z) {
                continue;
            }
            let mut best = 0.0f64;
            for &(bx, bz, br, bh) in &bs {
                let d = (f64::from(x) + 0.5 - bx).hypot(f64::from(z) + 0.5 - bz) / (br * (0.82 + vnoise(f64::from(x) * 0.45, f64::from(z) * 0.45, ns + 3) * 0.36));
                if d >= 1.0 {
                    continue;
                }
                best = best.max(bh * (1.0 - d * d).powf(0.75) + (vnoise(f64::from(x) * 0.7, f64::from(z) * 0.7, ns + 5) - 0.5) * 1.2);
            }
            ht[(dx + rr + wd * (dz + rr)) as usize] = jround(best).max(0);
        }
    }
    for i in 0..(wd * wd) as usize {
        let (cx, cz) = ((i as i32) % wd, (i as i32) / wd);
        let mut m = 0;
        for (ex, ez) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            let (nx, nz) = (cx + ex, cz + ez);
            if nx >= 0 && nz >= 0 && nx < wd && nz < wd {
                m = m.max(ht[(nx + wd * nz) as usize]);
            }
        }
        if ht[i] > m + 1 {
            ht[i] = m + 1;
        }
    }
    for dz in -rr..=rr {
        for dx in -rr..=rr {
            let (x, z) = (x0 + dx, z0 + dz);
            let t = ht[(dx + rr + wd * (dz + rr)) as usize];
            if t < 1 || !p.in_map(x, z) {
                continue;
            }
            // nothing on a carriageway, a bridge's or a ford's included, nor a metre beside it (T5)
            let by_road = (-1..=1).any(|ez| (-1..=1).any(|ex| p.in_map(x + ex, z + ez) && p.road[p.idx(x + ex, z + ez)] != 0));
            if by_road {
                continue;
            }
            let g = p.ground(x, z);
            for y in 0..t {
                let red = vnoise(f64::from(x) * 0.35, f64::from(g + y) * 0.5 + f64::from(z) * 0.35, ns + 7) < 0.33;
                p.put_rock(x, g + y, z, red);
            }
        }
    }
}

/// A free spot for a lone ruin, a rock or a wreck (js/world.js `wgScatter`'s `freeSpot`): dry, `min_site` metres from
/// the sites, nothing built and no road near, its ground within `flat_max` of level.
pub fn free_spot(p: &mut Plot, min_site: f64, flat_max: i32) -> Option<(i32, i32, i32)> {
    let n = p.n;
    for _ in 0..80 {
        let x = 6 + (p.r() * f64::from(n - 12)).floor() as i32;
        let z = 6 + (p.r() * f64::from(n - 12)).floor() as i32;
        let h = p.col_top(x, z);
        if p.wet(p.idx(x, z), h, 1.0) {
            continue;
        }
        if p.sites.iter().any(|s| f64::from(s.x - x).hypot(f64::from(s.z - z)) < min_site) {
            continue;
        }
        let (mut bad, mut maxd, mut near_road) = (false, 0, false);
        for dz in -3..=8 {
            for dx in -3..=8 {
                if !p.in_map(x + dx, z + dz) {
                    bad = true;
                    continue;
                }
                let i = p.idx(x + dx, z + dz);
                if dx <= 3 && dz <= 3 {
                    maxd = maxd.max((p.col_top(x + dx, z + dz) - h).abs());
                }
                if p.road[i] != 0 {
                    near_road = true;
                }
                // nothing of it stands in water, a river's bed above all (T3): the spot's centre alone is not enough
                if p.sown[i] != 0 || p.keep[i] || (dx >= 0 && dz >= 0 && p.wet(i, p.ground(x + dx, z + dz), 1.0)) {
                    bad = true;
                }
            }
        }
        if bad || near_road || maxd > flat_max {
            continue;
        }
        return Some((x, z, h));
    }
    None
}

/// What a layout builds and how many lone things go round it (the map's preset).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Scatter<'s> {
    /// The layout's id (`wild`, `rural`, `villages`, `city`).
    pub layout: &'s str,
    /// Lone ruins.
    pub ruins: i32,
    /// Rock outcrops.
    pub rocks: i32,
    /// Wrecks.
    pub wrecks: i32,
    /// km-3: how many times the JS's map the map's area is (at least 1): the layout's villages, farmsteads and huts
    /// come that many times over.
    pub area_k: f64,
    /// T6: the layout's farmsteads, villages and huts on a map the JS's size, each times the map type's `houses_k`.
    pub houses: [f64; 3],
    /// The biome's hut is adobe (the desert's) rather than a tin shack.
    pub adobe: bool,
    /// The map's noise seed.
    pub ns: i32,
    /// The main road, start to exit (9d; empty: none).
    pub road_main: &'s [[i32; 2]],
    /// Each road's cells (9d).
    pub road_paths: &'s [Vec<[i32; 2]>],
    /// The faction holding the campaign sector, whose settlement stands on the map (js `S.faction`).
    pub faction: Option<&'s str>,
    /// The sector's settlement was destroyed: its ruins instead (js `S.ruins`).
    pub settle_ruins: bool,
}

/// What [`build_layout`] made.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Made {
    /// The layout's places (huts, farms, villages, city lots).
    pub places: u32,
    /// Lone ruins.
    pub ruins: u32,
    /// T8 (phase 9): fenced gardens where a place found no level within the foundations' limits.
    pub gardens: u32,
    /// Industrial zones.
    pub industry: u32,
    /// Pylons.
    pub pylons: u32,
    /// Petrol stations by the main road (9d).
    pub stations: u32,
    /// Hedgehogs beside the roads (9d).
    pub traps: u32,
    /// Groups of cover in the open (`cover_clusters`).
    pub cover: u32,
    /// Power poles along the roads (9d, B7).
    pub poles: u32,
    /// The settlement of the faction holding the sector (js `sites.settle`).
    pub settle: Option<super::settlements::SettlePlace>,
    /// The middle of the Horde's base, metres, when the stage has one (design/ia-generale.md §4, step G5c).
    pub base: Option<[i32; 2]>,
    /// The middle cell of the Horde's cage, metres, when the stage has prisoners (design/ia-generale.md §4, step G5d).
    pub prison: Option<[i32; 2]>,
    /// The raiders' camp the Horde's radio relay stands by, metres, when the stage has one (design/ia-generale.md
    /// §3.1, step G6c): the base's middle when the stage has a base too.
    pub relay: Option<[i32; 2]>,
    /// The raiders' camp the Horde's outpost is being built by, metres, when the stage has its building site
    /// (design/ia-generale.md §3.1, step G6c).
    pub site: Option<[i32; 2]>,
    /// The radio post's spot by each raiders' camp, its middle cell (crate::world::sites::post_pads): where the
    /// Horde's radio post is set down when its camp is the post's (crate::horde::command), clear of everything else.
    pub posts: [Option<[i32; 2]>; 4],
}

/// T8 (phase 9): a fenced garden on a free lot, `GARDEN_W` x `GARDEN_D` metres, its fence following the ground: no
/// foundation, so no cut nor base. Returns whether one was made.
fn garden(p: &mut Plot) -> bool {
    const GARDEN_W: i32 = 12;
    const GARDEN_D: i32 = 10;
    // a garden levels nothing: the foundations' limits are not its own
    let keep = p.cfg.found_cut_m;
    p.cfg.found_cut_m = 0.0;
    let a = p.find_area(GARDEN_W, GARDEN_D, Find { flat: 4, margin: 1, road: 2, ..Default::default() });
    p.cfg.found_cut_m = keep;
    let Some(a) = a else { return false };
    let gate = (GARDEN_W / 2 - 1, GARDEN_W / 2 + 1);
    plot_fence(p, a.x, a.z, GARDEN_W, true, false, gate);
    plot_fence(p, a.x, a.z + GARDEN_D - 1, GARDEN_W, true, false, (0, 0));
    plot_fence(p, a.x, a.z + 1, GARDEN_D - 2, false, false, (0, 0));
    plot_fence(p, a.x + GARDEN_W - 1, a.z + 1, GARDEN_D - 2, false, false, (0, 0));
    p.keep_area(a.x, a.z, GARDEN_W, GARDEN_D, 1);
    true
}

/// The layout's buildings, the lone ruins, an industrial zone, the power line, the rocks and the wrecks
/// (js/biomes.js `buildLayout` and js/world.js `wgScatter`, without what needs the roads).
pub fn build_layout(p: &mut Plot, sc: Scatter) -> Made {
    let mut made = Made::default();
    let times = |n: f64| (n * sc.area_k).round() as i32;
    // T6 (director, 6 December 2026): how many of each the data give, by layout and map type
    let [farms, villages, huts] = sc.houses;
    let tried = if sc.layout == "city" { 0 } else { times(farms + villages + huts) };
    if sc.layout == "city" {
        made.places += city_grid(p, sc.ns);
    } else {
        for _ in 0..times(villages) {
            made.places += u32::from(village(p));
        }
        for _ in 0..times(farms) {
            made.places += u32::from(farmstead(p));
        }
        {
            for _ in 0..times(huts) {
                let a = p.find_area(6, 6, Find { score: Score::Hut, ..Default::default() });
                let face = [p.r() - 0.5, p.r() - 0.5];
                let adobe = sc.adobe;
                let built = p.on_area(a, 6, 6, |p, x, z, g| {
                    if adobe {
                        adobe_hut(p, x, z, g, face);
                    } else {
                        shack(p, x, z, g, face);
                    }
                });
                made.places += u32::from(built);
            }
        }
    }
    // T8 (phase 9): a place that found no level within the foundations' limits on any lot becomes a ruin on a lot
    // (smaller, it fits where a farm does not), or else a fenced garden, which follows the ground
    if p.lots.is_some() {
        for _ in 0..(tried - made.places as i32).max(0) {
            if let Some(a) = p.find_area(9, 9, Find { flat: 2, margin: 1, road: 2, ..Default::default() }) {
                let g = p.area_g(a.x + 1, a.z + 1, 7, 7);
                build_ruin(p, a.x + 1, a.z + 1, g);
                made.ruins += 1;
            } else {
                made.gardens += u32::from(garden(p));
            }
        }
    }
    // the settlement of the faction holding the sector (js factions.js `buildSettlement`)
    if sc.faction.is_some() || sc.settle_ruins {
        made.settle = super::settlements::build(p, sc.road_main, sc.faction, sc.settle_ruins);
    }
    // 9d: a petrol station beside the main road
    let rm = sc.road_main;
    if rm.len() > 40 && p.r() < 0.8 {
        let q = rm[(rm.len() as f64 * (0.4 + p.r() * 0.3)) as usize];
        let a = p.find_area(9, 10, Find { near: Some((f64::from(q[0]), f64::from(q[1]), 12.0)), road: 2, tries: 90, ..Default::default() });
        made.stations += u32::from(p.on_area(a, 9, 10, petrol_station));
    }
    for _ in 0..sc.ruins {
        // a lone ruin stands anywhere off the roads, 18 m from the sites, in the open as on the lots (js `scatterRuins`;
        // production/stato-gioco-2026-12-06.md, problem 3: on the lots alone the open ground had no cover)
        // its footprint (up to 7 m, its structure a metre more) within the foundations' limits
        let spot = (0..12).find_map(|_| {
            let (x, z, _) = free_spot(p, 18.0, 2)?;
            p.area_ok(x, z, 8, 8, 0, 2, 2).then(|| (x, z, p.area_g(x, z, 8, 8)))
        });
        if let Some((x, z, h)) = spot {
            build_ruin(p, x, z, h);
            p.lone_ruins.push([x, z, x + 8, z + 8]);
            made.ruins += 1;
        }
    }
    if p.r() < p.cfg.industry_p {
        made.industry += u32::from(industrial_zone(p));
    }
    // phase 8 (T7): the strips between the blocks feathered, before the poles, the rocks and the wrecks stand on them
    p.feather_strips();
    made.pylons = power_line(p);
    made.traps = trap_clusters(p);
    made.cover = cover_clusters(p);
    if matches!(sc.layout, "rural" | "villages") {
        for path in sc.road_paths {
            made.poles += road_poles(p, path);
        }
    }
    for _ in 0..sc.rocks {
        if let Some((x, z, _)) = free_spot(p, 14.0, 3) {
            let (r, h) = (2.5 + p.r() * 2.5, 2.0 + (p.r() * 3.0).floor());
            rock_outcrop(p, x + 2, z + 2, r, h);
        }
    }
    for _ in 0..sc.wrecks {
        if let Some((x, z, h)) = free_spot(p, 16.0, 2) {
            let ax = p.r() < 0.5;
            fine_car(p, x, z, h, ax, fm::RUST);
            p.wrecks.push([x as f32 + 1.0, z as f32 + 1.0]);
        }
    }
    made
}

/// 9d: a petrol station (js/biomes.js `petrolStation`): a canopy on four posts, one maybe gone to a rusted stump and
/// the slab sagging toward it, a few of its tiles gone, a striped rim; a little shop behind it. The pumps, the sign and
/// the barrels are props.
pub fn petrol_station(p: &mut Plot, x: i32, z: i32, g: i32) {
    let s = p.obj_struct("distributore", x, z, 6, 4, g, 5);
    let (xf, zf, gf) = (f64::from(x), f64::from(z), f64::from(g));
    let top = gf + 3.0;
    let posts = [[0.5, 0.5], [5.5, 0.5], [0.5, 3.5], [5.5, 3.5]];
    let lost = if p.r() < 0.6 { (p.r() * 4.0).floor() as i32 } else { -1 };
    let sag = if lost < 0 { 0.0 } else { 0.75 + (p.r() * 3.0).floor() * 0.25 };
    for (i, [a, b]) in posts.iter().enumerate() {
        let st = &mut p.structs[s];
        if i as i32 == lost {
            st.fbox(xf + a - 0.25, gf, zf + b - 0.25, xf + a + 0.25, gf + 0.5, zf + b + 0.25, fm::RUST);
        } else {
            st.fbox(xf + a - 0.25, gf, zf + b - 0.25, xf + a + 0.25, top, zf + b + 0.25, fm::METAL);
        }
    }
    for ai in 0..12 {
        for bi in 0..8 {
            let (a, b) = (f64::from(ai) * 0.5, f64::from(bi) * 0.5);
            let d = if lost < 0 { 9.0 } else { (a + 0.25 - posts[lost as usize][0]).hypot(b + 0.25 - posts[lost as usize][1]) };
            let dy = (sag * (1.0 - d / 3.5).max(0.0) * 4.0).round() / 4.0;
            if hash2(x * 4 + ai, z * 4 + bi, 98) < 0.08 && a > 0.4 && a < 5.5 && b > 0.4 && b < 3.5 {
                continue;
            }
            let rim = a < 0.4 || a > 5.4 || b < 0.4 || b > 3.4;
            let m = if !rim {
                fm::METAL
            } else if hash2(ai, bi, x + 99) < 0.3 {
                fm::RUST
            } else {
                fm::STRIPE
            };
            p.structs[s].fbox(xf + a, top - dy, zf + b, xf + a + 0.5, top + 0.5 - dy, zf + b + 0.5, m);
        }
    }
    for px in [2.0, 4.0] {
        let mut pump = Prop::new(PropKind::Pump, xf + px, gf, zf + 2.0);
        pump.anchor[1] = g - 1;
        p.props.push(pump);
    }
    let o = House { name: "negozio", wall: fm::PLAST, corner: Some(fm::STRIPE), roof: Roof::Flat, shop: true, face: [0.0, -1.0], ..Default::default() };
    house::build(p, x, z + 6, 6, 4, g, &o);
    signboard(p, x + 8, z + 1, g, 0.0, "fuel", false);
    for (k, col) in [0x7e3a2a, 0x56693a, 0x6f777a].into_iter().enumerate() {
        let kf = k as f64;
        p.props.push(barrel(xf + 7.0 + kf * 0.9, gf, zf + 6.0 + (k % 2) as f64 * 0.9, g, col));
    }
}

/// A barrel standing on the ground at height `g` (js `addProp('barrel', ...)` with `ay: g - 1`, `crush`).
fn barrel(x: f64, y: f64, z: f64, g: i32, col: u32) -> Prop {
    let mut b = Prop::new(PropKind::Barrel, x, y, z);
    b.anchor[1] = g - 1;
    b.crush = true;
    b.col = Some(col);
    b
}

/// A signboard on two wooden posts (1 m voxels), its painted board a prop facing `yaw` (js `signboard`).
pub fn signboard(p: &mut Plot, x: i32, z: i32, g: i32, yaw: f64, tex: &'static str, wide: bool) {
    let (ux, uz) = (jround(yaw.cos()), jround(-yaw.sin()));
    let half = if wide { 2 } else { 1 };
    for s in [-half, half] {
        // (from a metre under the ground: the relief here is finer than the JS's whole metres)
        for y in -1..3 {
            p.put(x + ux * s, g + y, z + uz * s, fm::WOOD);
        }
    }
    let mut b = Prop::new(PropKind::Sign, f64::from(x) + 0.5, f64::from(g) + 3.2, f64::from(z) + 0.5);
    b.yaw = yaw;
    b.anchor = [x + ux * half, g + 2, z + uz * half];
    b.sign = Some(if wide { Sign { tex, w: 5.2, h: 1.9 } } else { Sign { tex, w: 3.2, h: 1.5 } });
    p.props.push(b);
}

/// A minefield's warning sign (design/deserto.md D5): a thin wooden stake 1.3 m tall, its small painted plate on top
/// facing along `yaw` (both faces painted).
pub fn mine_sign(p: &mut Plot, x: i32, z: i32, g: i32, yaw: f64) {
    // a stake 25 cm thick as a power pole's, its foot a metre into the ground (a stake floating over the finer ground
    // has no support and falls, and its plate with it)
    let s = p.obj_struct_sunk("cartello", x - 1, z - 1, 3, 3, g, 3, 1);
    let (cx, cz, gf) = (f64::from(x) + 0.5, f64::from(z) + 0.5, f64::from(g));
    p.structs[s].fbox(cx - 0.125, gf - 1.0, cz - 0.125, cx + 0.125, gf + 1.3, cz + 0.125, fm::WOOD);
    let mut b = Prop::new(PropKind::Sign, cx, gf + 1.55, cz);
    b.yaw = yaw;
    b.anchor = [x, g, z];
    b.sign = Some(Sign { tex: "mines", w: 1.2, h: 0.6 });
    p.props.push(b);
}

/// A shop's sign on the front wall over its windows, gone when that wall is (js `shopSign`).
pub fn shop_sign(p: &mut Plot, x: i32, z: i32, w: i32, d: i32, g: i32, face: [f64; 2]) {
    let [fx, fz] = face;
    let len = (if fx != 0.0 { f64::from(d) } else { f64::from(w) } - 2.5).clamp(2.0, 4.5);
    let y = f64::from(g) + 2.55;
    let tex = ["farmacia", "alimentari", "tabacchi", "ferramenta", "bar", "hotel", "market"][(p.r() * 7.0).floor() as usize];
    let (xf, zf, wf, df) = (f64::from(x), f64::from(z), f64::from(w), f64::from(d));
    let cx = if fx > 0.0 { xf + wf + 0.12 } else if fx < 0.0 { xf - 0.12 } else { xf + wf / 2.0 };
    let cz = if fz > 0.0 { zf + df + 0.12 } else if fz < 0.0 { zf - 0.12 } else { zf + df / 2.0 };
    let yaw = if fx > 0.0 {
        PI / 2.0
    } else if fx < 0.0 {
        -PI / 2.0
    } else if fz < 0.0 {
        PI
    } else {
        0.0
    };
    let mut b = Prop::new(PropKind::Sign, cx, y, cz);
    b.yaw = yaw;
    let ax = if fx > 0.0 { xf + wf - 1.0 } else if fx < 0.0 { xf } else { xf + wf / 2.0 };
    let az = if fz > 0.0 { zf + df - 1.0 } else if fz < 0.0 { zf } else { zf + df / 2.0 };
    b.anchor = [ax.floor() as i32, g + 2, az.floor() as i32];
    b.sign = Some(Sign { tex, w: len, h: 0.62 });
    p.props.push(b);
}

/// A free spot for a hedgehog (js `trapSpot`): dry, level, nothing built, sown or standing, no road under it or beside.
fn trap_spot(p: &Plot, x: i32, z: i32) -> bool {
    let n = p.n;
    let g = p.ground(x, z);
    if x < 3 || z < 3 || x > n - 4 || z > n - 4 || p.wet(p.idx(x, z), g, 1.0) {
        return false;
    }
    for b in -1..=1 {
        for a in -1..=1 {
            let i = p.idx(x + a, z + b);
            if p.road[i] != 0 || p.sown[i] != 0 || p.bld[i] || p.stand[i] || p.ground(x + a, z + b) != g {
                return false;
            }
        }
    }
    true
}

/// `cover_clusters` groups of cover in the open ground, off the roads and 16 m from the sites, each of two to four
/// pieces within 8 m: a stretch of low wall (1.25 m, broken no lower than a metre), a line of sandbags a metre high or
/// a stretch of fence (production/stato-gioco-2026-12-06.md, problem 3: the open ground had nowhere to take cover; the
/// wrecks are the sector's own count). Returns how many groups stand.
pub fn cover_clusters(p: &mut Plot) -> u32 {
    let mut n = 0;
    for _ in 0..p.cfg.cover_clusters.round() as i32 {
        let Some((x, z, _)) = free_spot(p, 16.0, 2) else { continue };
        let pieces = 2 + (p.r() * 3.0).floor() as i32;
        for _ in 0..pieces {
            let (ox, oz) = ((p.r() * 4.0).floor() as i32, (p.r() * 4.0).floor() as i32);
            let (px, pz, ax) = (x + ox, z + oz, p.r() < 0.5);
            let len = 3 + i32::from(p.r() < 0.5);
            let k = p.r();
            if k < 0.35 {
                plot_fence(p, px, pz, len, ax, true, (0, 0));
            } else if k < 0.65 {
                for s in 0..len {
                    let (cx, cz) = if ax { (px + s, pz) } else { (px, pz + s) };
                    if !p.in_map(cx, cz) {
                        continue;
                    }
                    let i = p.idx(cx, cz);
                    let g = p.col_top(cx, cz);
                    if p.road[i] != 0 || p.bld[i] || p.stand[i] || p.sown[i] != 0 || p.wet(i, g, 0.5) {
                        continue;
                    }
                    p.put(cx, g, cz, fm::BAG);
                }
            } else {
                plot_fence(p, px, pz, len + 1, ax, false, (0, 0));
            }
        }
        p.keep_area(x - 1, z - 1, 10, 10, 0);
        p.cover.push([x + 3, z + 3]);
        n += 1;
    }
    n
}

/// 9d: `trap_clusters` clusters of three to five hedgehogs a few metres off the roads (js `trapClusters`).
pub fn trap_clusters(p: &mut Plot) -> u32 {
    let roads: Vec<usize> = (0..p.road.len()).filter(|&i| p.road[i] != 0).collect();
    let mut n = 0;
    if roads.is_empty() {
        return 0;
    }
    for _ in 0..p.cfg.trap_clusters.round() as i32 {
        let r = roads[(p.r() * roads.len() as f64) as usize];
        let (ax, az) = ((r as i32) % p.n, (r as i32) / p.n);
        let k0 = 3 + (p.r() * 3.0).floor() as i32;
        let (mut k, mut tries) = (0, 0);
        while k < k0 && tries < 30 {
            tries += 1;
            let x = (f64::from(ax) + (p.r() - 0.5) * 12.0).round() as i32;
            let z = (f64::from(az) + (p.r() - 0.5) * 12.0).round() as i32;
            if !trap_spot(p, x, z) {
                continue;
            }
            let g = p.ground(x, z);
            hedgehog(p, x, z, g);
            p.keep_area(x - 1, z - 1, 3, 3, 0);
            n += 1;
            k += 1;
        }
    }
    n
}

/// B7: a wooden power pole `pole_h` tall, leaning now and then, a cross arm across the line (ux, uz) with two glass
/// insulators (js `powerPole`; the wires are props).
pub fn power_pole(p: &mut Plot, x: i32, z: i32, g: i32, ux: f64, uz: f64) -> Vec<WireEnd> {
    let hh = p.cfg.pole_h;
    let s = p.obj_struct_sunk("palo", x - 1, z - 1, 3, 3, g, hh.ceil() as i32 + 1, 1);
    let (cx, cz, gf) = (f64::from(x) + 0.5, f64::from(z) + 0.5, f64::from(g));
    let lean = if p.r() < 0.2 { (p.r() - 0.5) * 0.8 } else { 0.0 };
    let st = &mut p.structs[s];
    st.fbeam(cx, gf, cz, cx + lean * uz, gf + hh, cz - lean * ux, 0.25, fm::WOOD);
    st.fbox(cx - 0.125, gf - 1.0, cz - 0.125, cx + 0.125, gf, cz + 0.125, fm::WOOD); // its foot a metre into the ground
    let (tx, tz, y) = (cx + lean * uz, cz - lean * ux, gf + hh - 0.5);
    st.fbeam(tx - ux * 0.9, y, tz - uz * 0.9, tx + ux * 0.9, y, tz + uz * 0.9, 0.25, fm::WOOD);
    [-0.75, 0.75]
        .into_iter()
        .map(|sd| {
            let (px, pz) = (tx + ux * sd, tz + uz * sd);
            st.fbox(px - 0.125, y + 0.25, pz - 0.125, px + 0.125, y + 0.5, pz + 0.125, fm::GLASS);
            WireEnd { p: [px, y + 0.5, pz], at: [px, y + 0.125, pz] }
        })
        .collect()
}

/// B7: a line of power poles along a road, `pole_gap` cells apart, a few metres off one side (js `roadPoles`).
pub fn road_poles(p: &mut Plot, path: &[[i32; 2]]) -> u32 {
    if path.len() < 30 || p.cfg.pole_gap <= 0.0 {
        return 0;
    }
    let off = p.cfg.road_half_width + p.cfg.road_feather_max + 2.0;
    let gap = (p.cfg.pole_gap.round() as usize).max(1);
    let sd = if p.r() < 0.5 { -1.0 } else { 1.0 };
    let mut n = 0;
    let mut prev: Option<Vec<WireEnd>> = None;
    let mut last: Option<[i32; 2]> = None;
    let mut i = 4;
    while i + 4 < path.len() {
        let (a, b) = (path[i - 3], path[i + 3]);
        let l = f64::from(b[0] - a[0]).hypot(f64::from(b[1] - a[1]));
        let l = if l == 0.0 { 1.0 } else { l };
        let (dx, dz) = (f64::from(b[0] - a[0]) / l, f64::from(b[1] - a[1]) / l);
        let x = (f64::from(path[i][0]) - dz * off * sd).round() as i32;
        let z = (f64::from(path[i][1]) + dx * off * sd).round() as i32;
        // where the road turns back on itself the next pole along it may stand a few metres from the last: it waits
        if last.is_some_and(|q| f64::from(q[0] - x).hypot(f64::from(q[1] - z)) < p.cfg.pole_gap * 0.5) {
            i += 1;
            continue;
        }
        if !(x < 3 || z < 3 || x > p.n - 4 || z > p.n - 4) && p.area_ok(x - 1, z - 1, 3, 3, 0, 3, 1) {
            let g = p.ground(x, z);
            last = Some([x, z]);
            let ends = power_pole(p, x, z, g, -dz, dx);
            p.keep_area(x - 1, z - 1, 3, 3, 0);
            n += 1;
            p.string_wires(prev.as_deref(), &ends, 0.035);
            prev = Some(ends);
        } else {
            prev = None;
        }
        i += gap;
    }
    n
}
