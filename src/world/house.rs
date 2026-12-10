//! A house or a block of flats on the fine grid (porting phase 9c; js/structs.js `structHouse` and `ruinHouse`
//! @35266ce), the architecture rules A1-A6 and B2-B5 as the JS has them:
//!
//! - a footprint of a shape (a rectangle, an L, a U, round a court), the front where the door is always whole;
//! - masonry (walls and slabs half a metre thick, A1 windows a 3 m bay each with their lintels and sills, a plinth) or
//!   a concrete frame (pillars every 4 m, thin slabs, infill walls with ribbon windows, B2 shops, balconies, B4 a stair
//!   core, a skeleton);
//! - a flat roof behind a parapet or a pitched one (gable or shed) on boards and rafters, its eaves, a chimney, B2 a
//!   warehouse's steel trusses; B3 string courses, a cornice, quoins, a ground floor of its own stone;
//! - then ruined (A5, B5): the roof in from the end that faced the guns, breaches in V, holed floors and a hanging bay,
//!   bars out of broken concrete, B4 sagging slabs round a lost pillar, shell holes and a fallen corner, the rubble
//!   outside the walls; A6 the patches of a house people live in.
//!
//! B6, one colour a building, is the structure's tint ([`Fine::tint`]), stamped as a shade of its wall material. Left
//! out: the 1 m doorstep's clearing (the plan holds no 1 m voxels there).

use super::{
    fine::{Fine, RuinEvent, fm, jround},
    noise::{fbm, hash2, vnoise},
    plot::Plot,
};

/// Who lives in a house (A6).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lived {
    /// Settlers: holes patched with sheet, windows boarded, tarps on the roof.
    Folk,
    /// Raiders: painted panels, sandbagged windows on the ground floor, barbed wire on the parapet.
    Raid,
}

/// A roof.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Roof {
    /// Flat, behind a parapet.
    Flat,
    /// Two slopes, the ridge along the long side.
    Gable,
    /// One slope, high at the back.
    Shed,
}

/// A footprint's shape.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    /// A rectangle.
    Rect,
    /// The back corner left out.
    L,
    /// A notch in the back.
    U,
    /// A courtyard in the middle.
    Court,
}

/// What a house is (js/structs.js `structHouse`'s options `o`).
#[derive(Clone, Debug, PartialEq)]
pub struct House {
    /// Its name in the log.
    pub name: &'static str,
    /// The wall's fine material (`FM`).
    pub wall: u8,
    /// The corners' fine material (`None`: the wall's).
    pub corner: Option<u8>,
    /// The roof.
    pub roof: Roof,
    /// The roof's material (`None`: tiles).
    pub roof_t: Option<u8>,
    /// Storeys of 3 m.
    pub floors: i32,
    /// The door's side (a direction on the map).
    pub face: [f64; 2],
    /// The door's width, cells.
    pub door_w: i32,
    /// The door's height, metres.
    pub door_h: f64,
    /// Windows.
    pub win: bool,
    /// A chimney through a pitched roof.
    pub chimney: bool,
    /// One room up to the top slab (a warehouse, a hangar).
    pub hall: bool,
    /// B2: a hall's roof on steel trusses.
    pub trusses: bool,
    /// B4: a frame with most of its infill gone.
    pub skeleton: bool,
    /// How ruined, 0 to 1 (`None`: the map's `struct_ruin` × 0.6 to 1.4).
    pub ruin: Option<f64>,
    /// The footprint's shape.
    pub shape: Shape,
    /// A concrete frame rather than masonry.
    pub frame: bool,
    /// A frame's ground floor open between its pillars (a shop).
    pub shop: bool,
    /// B2: a masonry shop's front.
    pub shop_front: bool,
    /// B2: its shutter (0 none, 1 half down, 2 shut).
    pub shutter: u8,
    /// Balconies on a frame's front.
    pub balcony: bool,
    /// B3: a composed front (`false`: huts, sheds, barns keep plain walls).
    pub facade: bool,
    /// B3: the ground floor's own material (`Some(0)`: none; `None`: drawn).
    pub base: Option<u8>,
    /// B4: a stair core when the frame is tall enough.
    pub core: bool,
    /// The eaves past the walls, fine cells (`None`: 1 or 2).
    pub overhang: Option<i32>,
    /// People live there (A6).
    pub lived: Option<Lived>,
}

impl Default for House {
    fn default() -> Self {
        Self {
            name: "casa",
            wall: fm::PLAST,
            corner: None,
            roof: Roof::Flat,
            roof_t: None,
            floors: 1,
            face: [0.0, 1.0],
            door_w: 1,
            door_h: 2.25,
            win: true,
            chimney: false,
            hall: false,
            trusses: false,
            skeleton: false,
            ruin: None,
            shape: Shape::Rect,
            frame: false,
            shop: false,
            shop_front: false,
            shutter: 0,
            balcony: false,
            facade: true,
            base: None,
            core: true,
            overhang: None,
            lived: None,
        }
    }
}

/// The ruin's inputs (js `ruinHouse`'s H).
struct RuinH {
    w: i32,
    d: i32,
    fl: i32,
    m: i32,
    wall_m: u8,
    dx: i32,
    dz: i32,
    ox: i32,
    oz: i32,
    sl: i32,
    top: i32,
    ruin: f64,
    along_x: bool,
    roof_m: u8,
    hit: Option<usize>,
    frame: bool,
    pillar: Vec<bool>,
    core: Vec<bool>,
    /// A skyscraper cut by the war: its top storey broken off unevenly, the pillars' stubs and bars standing, burnt,
    /// a rubble field round its foot.
    cut: bool,
}

/// Sets the cells of the outer face's courses (B3 `outC`): beside (fx, ly, fz) out of the wall by (ox, oz).
#[allow(clippy::too_many_arguments)]
fn out_c(st: &mut Fine, fx0: i32, fz0: i32, gy: i32, fx: i32, ly: i32, fz: i32, ox: i32, oz: i32, m: u8) {
    if ox != 0 {
        st.set(fx0 + fx + ox, gy + ly, fz0 + fz, m);
    }
    if oz != 0 {
        st.set(fx0 + fx, gy + ly, fz0 + fz + oz, m);
    }
    if ox != 0 && oz != 0 {
        st.set(fx0 + fx + ox, gy + ly, fz0 + fz + oz, m);
    }
}

/// Builds a house at (x0, z0), `w` × `d` cells, its ground floor at `g` (js/structs.js `structHouse`): writes it into a
/// new structure of the plot, ruins it and registers it. Returns the structure's index.
#[allow(clippy::too_many_lines, clippy::cognitive_complexity)]
pub fn build(p: &mut Plot, x0: i32, z0: i32, w: i32, d: i32, g: i32, o: &House) -> usize {
    let c = p.cfg.clone();
    // the director, 2026-12-10: no building above `max_floors`; a taller one is a skyscraper cut by the war, a stump
    // of that many storeys on a concrete frame, its top broken and burnt
    let max_fl = if c.max_floors >= 1.0 { c.max_floors as i32 } else { i32::MAX };
    let cut = o.floors > max_fl && !o.hall;
    let fl = o.floors.clamp(1, max_fl);
    let f = p.f;
    let (mm, below) = (1, 1);
    let sh = 3 * f;
    // the typologies (A.2): every building of 5 storeys, and every cut skyscraper, is a concrete frame
    let frame = o.frame || cut || (fl >= 5 && !o.hall);
    let t = (f >> 1).max(1);
    let sl = if frame { 1 } else { (f >> 1).max(1) };
    let pr = (f >> 1).max(1) + 1;
    let wall_m = o.wall;
    let corn_m = o.corner.unwrap_or(wall_m);
    let roof_m = o.roof_t.unwrap_or(fm::TILE);
    // the door side and the footprint, in the door's frame: u along the front, v back from it
    let fc = o.face;
    let side = if fc[0].abs() > fc[1].abs() {
        if fc[0] > 0.0 { 'e' } else { 'w' }
    } else if fc[1] > 0.0 {
        's'
    } else {
        'n'
    };
    let ns_side = side == 'n' || side == 's';
    let (uu, vd) = if ns_side { (w, d) } else { (d, w) };
    let uv = |mx: i32, mz: i32| match side {
        's' => (mx, d - 1 - mz),
        'n' => (mx, mz),
        'e' => (mz, w - 1 - mx),
        _ => (mz, mx),
    };
    let mut shape = o.shape;
    if shape == Shape::Court && (uu < 10 || vd < 10) {
        shape = if uu >= 7 && vd >= 7 { Shape::L } else { Shape::Rect };
    }
    if (shape == Shape::L || shape == Shape::U) && (uu < 7 || vd < 7) {
        shape = Shape::Rect;
    }
    let mut fp = vec![false; (w * d) as usize];
    for mz in 0..d {
        for mx in 0..w {
            let (u, v) = uv(mx, mz);
            let inn = match shape {
                Shape::L => !(u >= (f64::from(uu) * 0.5).ceil() as i32 && v >= (f64::from(vd) * 0.5).ceil() as i32),
                Shape::U => {
                    let a = uu / 3;
                    !(u >= a && u < uu - a && v >= (f64::from(vd) * 0.45).ceil() as i32)
                }
                Shape::Court => !(u >= 3 && u < uu - 3 && v >= 3 && v < vd - 3),
                Shape::Rect => true,
            };
            fp[(mx + w * mz) as usize] = inn;
        }
    }
    let inn = |mx: i32, mz: i32| mx >= 0 && mz >= 0 && mx < w && mz < d && fp[(mx + w * mz) as usize];
    let roof = if shape == Shape::Rect && o.roof != Roof::Flat && !cut { o.roof } else { Roof::Flat };
    // the roof's height over the top slab, a fine column at a time: ridge along the long side
    let (ww_f, dd_f) = (w * f, d * f);
    let along_x = w >= d;
    let run = if along_x { dd_f } else { ww_f };
    let slope = if roof == Roof::Shed { 0.38 + p.r() * 0.08 } else { 0.56 + p.r() * 0.14 };
    let back_high = roof == Roof::Shed && if along_x { side == 'n' } else { side == 'w' };
    let rh = |fx: i32, fz: i32| -> i32 {
        let r = f64::from(if along_x { fz } else { fx });
        match roof {
            Roof::Flat => 0,
            Roof::Gable => ((r + 0.5).min(f64::from(run) - r - 0.5) * slope).floor() as i32,
            Roof::Shed => ((if back_high { f64::from(run) - r - 0.5 } else { r + 0.5 }) * slope).floor() as i32,
        }
    };
    let mut max_rh = 0;
    for r in 0..run {
        max_rh = max_rh.max(if along_x { rh(0, r) } else { rh(r, 0) });
    }
    let chim = o.chimney && roof != Roof::Flat;
    let roof_top_m = (f64::from(max_rh + 2) / f64::from(f)).ceil() as i32 + i32::from(chim) + 1;
    let trussed = o.trusses && o.hall && roof != Roof::Flat;
    let core_on = frame && f64::from(fl) >= c.core_floors && o.core && !o.hall && uu >= 7 && vd >= 7;
    let s = p.new_struct(o.name, x0 - mm, z0 - mm, w + 2 * mm, d + 2 * mm, g, fl * 3 + roof_top_m + if core_on { 3 } else { 0 }, below, None);
    let gy = below * f;
    let (fx0, fz0) = (mm * f, mm * f);
    let base = gy + fl * sh;
    // the door: the middle of the front
    let dxc = match side {
        'w' => 0,
        'e' => w - 1,
        _ => w / 2,
    };
    let dzc = match side {
        'n' => 0,
        's' => d - 1,
        _ => d / 2,
    };
    let dw = o.door_w.max(1);
    let door_h = jround(o.door_h * f64::from(f));
    let sill = if frame { f } else { jround(0.75 * f64::from(f)) };
    let win_h = jround(1.5 * f64::from(f));
    let hs = (p.r() * 99999.0).floor() as i32;
    let ww = if p.r() < 0.5 { f } else { jround(1.25 * f64::from(f)) };
    let lint_m = if matches!(wall_m, fm::ADOBE | fm::WOOD | fm::METAL | fm::RUST) { fm::BEAM } else { fm::CONC };
    let plinth_m = if matches!(wall_m, fm::PLAST | fm::BRICK) { fm::CONC } else { 0 };
    let win_run = |pa: i32, len_f: i32| -> Option<[i32; 3]> {
        let nb = jround(f64::from(len_f) / f64::from(3 * f)).max(1);
        let bw = f64::from(len_f) / f64::from(nb);
        let k = (nb - 1).min((f64::from(pa) / bw).floor() as i32);
        let w0 = jround((f64::from(k) + 0.5) * bw - f64::from(ww) / 2.0);
        (w0 > t && w0 + ww - 1 <= len_f - t - 2).then_some([w0, w0 + ww - 1, k])
    };
    let ruin_v0 = match o.ruin {
        Some(r) => r,
        None => c.struct_ruin * (0.6 + p.r() * 0.8),
    };
    let ruin_v = if cut {
        ruin_v0.max(c.cut_ruin)
    } else if o.lived.is_some() {
        ruin_v0.min(c.lived_ruin)
    } else {
        ruin_v0
    };
    let bay = 4;
    let pillar_at = |mx: i32, mz: i32| frame && (mx % bay == 0 || mx == w - 1) && (mz % bay == 0 || mz == d - 1);
    // B3: a composed front
    let fac = o.facade && !o.hall && matches!(wall_m, fm::PLAST | fm::BRICK | fm::CONC);
    let course = fac && fl > 1;
    let cornice = fac && roof == Roof::Flat && fl > 1;
    let quoin = fac && !frame && t >= 2 && corn_m != wall_m;
    let course_m = if wall_m == fm::BRICK && !frame { fm::BRICK } else { fm::CONC };
    let gf_m = if fac && !frame && fl >= 2 && o.base != Some(0) {
        match o.base {
            Some(b) => b,
            None => {
                if wall_m == fm::PLAST && p.r() < 0.4 {
                    fm::BRICK
                } else {
                    fm::CONC
                }
            }
        }
    } else {
        0
    };
    let groove = gf_m == fm::CONC && t >= 2;
    let quoin_m = if corn_m == wall_m { fm::CONC } else { corn_m };
    let pq = (f >> 1).max(1);
    let shop_f = !frame && o.shop_front;
    let shop_h = sh - sl - 1;
    let (win_frame, infill_loss) = (c.win_frame, c.infill_loss);
    // B6: one colour a building, its main wall material in one shade (faded paints on plaster, a brick, a concrete)
    p.structs[s].tint = p.building_tint(wall_m);
    {
        let st_ = &mut p.structs[s];
        // the foundation
        for fz in 0..dd_f {
            for fx in 0..ww_f {
                if inn(fx / f, fz / f) {
                    for fy in 0..gy {
                        st_.set(fx0 + fx, fy, fz0 + fz, fm::CONC);
                    }
                }
            }
        }
        for fz in 0..dd_f {
            for fx in 0..ww_f {
                let (mx, mz) = (fx / f, fz / f);
                if !inn(mx, mz) {
                    continue;
                }
                let (ix, iz) = (fx % f, fz % f);
                let xm = ix < t && !inn(mx - 1, mz);
                let xp = ix >= f - t && !inn(mx + 1, mz);
                let zm = iz < t && !inn(mx, mz - 1);
                let zp = iz >= f - t && !inn(mx, mz + 1);
                let ic = |ax: i32, az: i32| inn(mx + ax, mz) && inn(mx, mz + az) && !inn(mx + ax, mz + az);
                let inner = (ix < t && iz < t && ic(-1, -1))
                    || (ix >= f - t && iz < t && ic(1, -1))
                    || (ix < t && iz >= f - t && ic(-1, 1))
                    || (ix >= f - t && iz >= f - t && ic(1, 1));
                let wall = xm || xp || zm || zp || inner;
                let (wx, wz) = (xm || xp, zm || zp);
                let corner = ((!inn(mx - 1, mz) || !inn(mx + 1, mz)) && (!inn(mx, mz - 1) || !inn(mx, mz + 1)))
                    || ic(-1, -1)
                    || ic(1, -1)
                    || ic(-1, 1)
                    || ic(1, 1);
                let front = (side == 'n' && zm && mz == 0)
                    || (side == 's' && zp && mz == d - 1)
                    || (side == 'w' && xm && mx == 0)
                    || (side == 'e' && xp && mx == w - 1);
                let along = if wz { mx } else { mz };
                let d_at = if wz { dxc } else { dzc };
                let pil = pillar_at(mx, mz) && ix >= f / 2 - 2 && ix < f / 2 + 2 && iz >= f / 2 - 2 && iz < f / 2 + 2;
                let pil_wall = pillar_at(mx, mz) && wall;
                let rhh = rh(fx, fz);
                let pa = if wz { fx } else { fz };
                let len_f = if wz { ww_f } else { dd_f };
                let dep = if xm {
                    ix
                } else if xp {
                    f - 1 - ix
                } else if zm {
                    iz
                } else if zp {
                    f - 1 - iz
                } else {
                    0
                };
                let ox = if xm { -1 } else { i32::from(xp) };
                let oz = if zm { -1 } else { i32::from(zp) };
                let oxs = if xm && ix == 0 {
                    -1
                } else if xp && ix == f - 1 {
                    1
                } else {
                    0
                };
                let ozs = if zm && iz == 0 {
                    -1
                } else if zp && iz == f - 1 {
                    1
                } else {
                    0
                };
                let qx = f64::from(if inn(mx, mz - 1) { f - 1 - iz } else { iz }) < f64::from(f) / 2.0;
                let qz = f64::from(if inn(mx - 1, mz) { f - 1 - ix } else { ix }) < f64::from(f) / 2.0;
                for ly in 0..fl * sh + pr + rhh + 2 {
                    let st = ly / sh;
                    let sy = ly % sh;
                    let slab = st < fl && sy >= sh - sl && !(o.hall && (st < fl - 1 || trussed));
                    let mut m = 0u8;
                    if ly < fl * sh {
                        if pil {
                            m = fm::CONC;
                        } else if slab {
                            m = if wall && !frame {
                                if fl > 1 {
                                    fm::CONC
                                } else if corner {
                                    corn_m
                                } else {
                                    wall_m
                                }
                            } else {
                                fm::CONC
                            };
                        } else if wall {
                            m = if corner || pil_wall {
                                if frame { fm::CONC } else { corn_m }
                            } else {
                                wall_m
                            };
                            let mut gf_cell = false;
                            if gf_m != 0 && st == 0 && !corner && !pil_wall {
                                m = gf_m;
                                gf_cell = sy >= (f >> 1).max(1);
                            }
                            if !frame && plinth_m != 0 && st == 0 && sy < (f >> 1).max(1) && !corner {
                                m = plinth_m;
                            }
                            if !corner && !pil_wall {
                                let on_door = front && st == 0 && (along - d_at).abs() < dw && sy < door_h;
                                let shop_open = frame && o.shop && front && st == 0 && sy < door_h;
                                let shop_in = shop_f && front && st == 0 && pa >= t + f && pa < len_f - t - f && (pa < d_at * f - 1 || pa > (d_at + dw) * f);
                                let shop_win = shop_in && sy >= 1 && sy < shop_h;
                                if shop_in && sy == shop_h {
                                    m = lint_m;
                                    gf_cell = false;
                                }
                                let mut win = None;
                                if !frame && o.win && (!o.hall || st == fl - 1) {
                                    win = win_run(pa, len_f);
                                    if let Some(wn) = win
                                        && front
                                        && st == 0
                                    {
                                        let (d0, d1) = ((d_at - dw + 1) * f - 2, (d_at + dw) * f + 1);
                                        if wn[1] >= d0 && wn[0] <= d1 {
                                            win = None;
                                        }
                                    }
                                }
                                let in_win = win.is_some_and(|wn| pa >= wn[0] && pa <= wn[1]);
                                let win_ok = if frame {
                                    o.win && sy >= sill && sy < sill + win_h && (!o.hall || st == fl - 1)
                                } else {
                                    in_win && sy >= sill && sy < sill + win_h
                                };
                                if let Some(wn) = win
                                    && pa >= wn[0] - 1
                                    && pa <= wn[1] + 1
                                    && sy == sill + win_h
                                {
                                    m = lint_m;
                                    gf_cell = false;
                                }
                                if front && st == 0 && (along - d_at).abs() <= dw && sy == door_h && !on_door {
                                    m = lint_m;
                                    gf_cell = false;
                                }
                                if gf_cell && groove && dep == 0 && sy % 2 == 1 && sy < sh - sl {
                                    m = 0;
                                }
                                if in_win && sy == sill - 1 && dep == 0 {
                                    st_.set(fx0 + fx + ox, gy + ly, fz0 + fz + oz, lint_m);
                                }
                                if on_door || shop_open || win_ok || shop_win {
                                    m = 0;
                                }
                                if shop_win
                                    && o.shutter > 0
                                    && dep == 0
                                    && sy >= if o.shutter > 1 { 1 } else { shop_h - 3 }
                                    && hash2(pa >> 2, sy, hs + 61) > 0.12
                                {
                                    m = if (sy + (pa >> 3)) % 4 != 0 { fm::METAL } else { fm::RUST };
                                }
                                if let Some(wn) = win
                                    && win_ok
                                    && !frame
                                    && dep == t - 1
                                    && (pa == wn[0] || pa == wn[1] || sy == sill || sy == sill + win_h - 1)
                                    && hash2(wn[2] * 7 + st * 31 + if wz { 1 } else { 2 }, hs, 5) < win_frame
                                {
                                    m = fm::WOOD;
                                }
                                // B4: a frame's infill goes in patches
                                if frame
                                    && st >= 1
                                    && fbm(f64::from(mx) / 2.5 + f64::from(st) * 3.1, f64::from(mz) / 2.5 + f64::from(st) * 1.7, hs + 55, 2)
                                        < if o.skeleton { 0.62 } else { ruin_v * infill_loss }
                                {
                                    m = 0;
                                }
                                if frame && sy == sh - sl - 1 {
                                    m = 0;
                                }
                            }
                        }
                    } else if roof == Roof::Flat {
                        if ly < fl * sh + pr && wall {
                            m = if ly == fl * sh + pr - 1 {
                                fm::CONC
                            } else if corner {
                                corn_m
                            } else {
                                wall_m
                            };
                        }
                    } else {
                        let ry = ly - fl * sh;
                        if ry < rhh && wall && if along_x { wx } else { wz } {
                            m = wall_m;
                        }
                    }
                    if m != 0 {
                        st_.set(fx0 + fx, gy + ly, fz0 + fz, m);
                    }
                    if fac && (oxs != 0 || ozs != 0) && !o.skeleton {
                        if ly < fl * sh {
                            if ly % sh == sh - sl && if ly / sh < fl - 1 { course } else { cornice } {
                                out_c(st_, fx0, fz0, gy, fx, ly, fz, oxs, ozs, if ly / sh < fl - 1 { course_m } else { fm::CONC });
                            } else if quoin && corner && !pil_wall {
                                let long = (ly / pq) % 2 == 0;
                                out_c(st_, fx0, fz0, gy, fx, ly, fz, if long || qx { oxs } else { 0 }, if !long || qz { ozs } else { 0 }, quoin_m);
                            }
                        } else if cornice && ly == fl * sh + pr - 1 {
                            out_c(st_, fx0, fz0, gy, fx, ly, fz, oxs, ozs, fm::CONC);
                        }
                    }
                }
            }
        }
    }
    // the pitched roof: boards and rafters under the tiles or the sheet, the eaves past the walls, a ridge on top
    let mut ovh = 0;
    if roof != Roof::Flat {
        let ov = match o.overhang {
            Some(v) => v,
            None => {
                if p.r() < 0.5 {
                    1
                } else {
                    2
                }
            }
        };
        ovh = ov;
        let hole = c.roof_holes * (0.35 + ruin_v);
        let top0 = gy + fl * sh;
        for fz in -ov..dd_f + ov {
            for fx in -ov..ww_f + ov {
                let r = rh(fx, fz);
                let y = top0 + r;
                if y < gy + 1 {
                    continue;
                }
                let ridge = if along_x { fx } else { fz };
                let n = fbm(f64::from(fx) / (1.6 * f64::from(f)), f64::from(fz) / (1.6 * f64::from(f)), hs + 3, 2);
                let tile = n >= hole;
                let board = n >= hole * 0.55 || ridge % 3 == 0;
                if board {
                    p.structs[s].set(fx0 + fx, y, fz0 + fz, fm::BEAM);
                }
                if tile {
                    p.structs[s].set(fx0 + fx, y + 1, fz0 + fz, roof_m);
                    if roof == Roof::Gable && r == max_rh && p.r() < 0.9 {
                        p.structs[s].set(fx0 + fx, y + 2, fz0 + fz, roof_m);
                    }
                }
            }
        }
    }
    // balconies on a frame building's front
    if frame && o.balcony {
        for st in 1..fl {
            for u in 1..uu - 1 {
                if (u / 2) % 2 == 0 {
                    continue;
                }
                let mx = if ns_side {
                    u
                } else if side == 'w' {
                    -1
                } else {
                    w
                };
                let mz = if side == 'e' || side == 'w' {
                    u
                } else if side == 'n' {
                    -1
                } else {
                    d
                };
                for iz in 0..f {
                    for ix in 0..f {
                        let (fx, fz, ly0) = (fx0 + mx * f + ix, fz0 + mz * f + iz, gy + st * sh - sl);
                        for k in 0..sl {
                            p.structs[s].set(fx, ly0 + k, fz, fm::CONC);
                        }
                        let edge = (side == 'n' && iz == 0) || (side == 's' && iz == f - 1) || (side == 'w' && ix == 0) || (side == 'e' && ix == f - 1);
                        if edge {
                            for k in 0..f {
                                p.structs[s].set(fx, ly0 + sl + k, fz, fm::METAL);
                            }
                        }
                    }
                }
            }
        }
    }
    // a chimney through a pitched roof
    if chim {
        let (cmx, cmz) = ((w - 2).min(1), (d - 2).min(1));
        for iz in 0..f {
            for ix in 0..f {
                for ly in base..base + max_rh + 2 + f {
                    p.structs[s].set(fx0 + cmx * f + ix, ly, fz0 + cmz * f + iz, fm::BRICK);
                }
            }
        }
    }
    // the doorstep outside (the rubble keeps off it)
    let ox = x0
        + dxc
        + match side {
            'w' => -1,
            'e' => 1,
            _ => 0,
        };
    let oz = z0
        + dzc
        + match side {
            'n' => -1,
            's' => 1,
            _ => 0,
        };
    // B2: a warehouse's roof on steel trusses, one every 4 m across the span
    if trussed {
        let top0 = gy + fl * sh;
        let along_l = if along_x { ww_f } else { dd_f };
        let mut a = 2 * f + (f >> 1);
        while a < along_l - 2 * f {
            for sx in 0..run {
                let (fx, fz) = if along_x { (a, sx) } else { (sx, a) };
                let yb = top0 - 1;
                let yt = yb.max(top0 + rh(fx, fz) - 1);
                let k = sx % f;
                let st_ = &mut p.structs[s];
                st_.set(fx0 + fx, yb, fz0 + fz, fm::STEEL);
                st_.set(fx0 + fx, yt, fz0 + fz, fm::STEEL);
                if k == 0 {
                    for y in yb..=yt {
                        st_.set(fx0 + fx, y, fz0 + fz, fm::STEEL);
                    }
                } else {
                    let kk = if f64::from(sx) < f64::from(run) / 2.0 { k } else { f - k };
                    st_.set(fx0 + fx, yb + jround(f64::from(yt - yb) * f64::from(kk) / f64::from(f)), fz0 + fz, fm::STEEL);
                }
            }
            a += 4 * f;
        }
    }
    // B4: a frame block's stair core, 3 x 3 m at the back in the middle
    let mut core = vec![false; (w * d) as usize];
    if core_on {
        let (u0, v0) = (uu / 2 - 1, vd - 4);
        let cm = |u: i32, v: i32| match side {
            's' => (u, d - 1 - v),
            'n' => (u, v),
            'e' => (w - 1 - v, u),
            _ => (v, u),
        };
        let (mut ok, mut mx0, mut mz0, mut mx1, mut mz1) = (true, i32::MAX, i32::MAX, -1, -1);
        for v in v0..v0 + 3 {
            for u in u0..u0 + 3 {
                let (mx, mz) = cm(u, v);
                if !inn(mx, mz) {
                    ok = false;
                }
                mx0 = mx0.min(mx);
                mz0 = mz0.min(mz);
                mx1 = mx1.max(mx);
                mz1 = mz1.max(mz);
            }
        }
        if ok {
            let (cx0, cx1, cz0, cz1) = (mx0 * f, (mx1 + 1) * f, mz0 * f, (mz1 + 1) * f);
            let top_y = base + sh;
            let n1 = sh >> 1;
            for mz in mz0..=mz1 {
                for mx in mx0..=mx1 {
                    core[(mx + w * mz) as usize] = true;
                }
            }
            let door_face = match side {
                's' => "z1",
                'n' => "z0",
                'e' => "x1",
                _ => "x0",
            };
            let (xm2, zm2) = ((cx0 + cx1) >> 1, (cz0 + cz1) >> 1);
            let dh = jround(2.25 * f64::from(f));
            let st_ = &mut p.structs[s];
            for fz in cz0..cz1 {
                for fx in cx0..cx1 {
                    let ring = fx == cx0 || fx == cx1 - 1 || fz == cz0 || fz == cz1 - 1;
                    let face = if fx == cx0 {
                        "x0"
                    } else if fx == cx1 - 1 {
                        "x1"
                    } else if fz == cz0 {
                        "z0"
                    } else if fz == cz1 - 1 {
                        "z1"
                    } else {
                        ""
                    };
                    let mid = if face.starts_with('x') {
                        (f64::from(fz) + 0.5 - f64::from(zm2)).abs() < f64::from(f) / 2.0
                    } else {
                        (f64::from(fx) + 0.5 - f64::from(xm2)).abs() < f64::from(f) / 2.0
                    };
                    for y in gy..top_y {
                        let sy = (y - gy) % sh;
                        let in_door = face == door_face && mid && sy < dh;
                        st_.set(fx0 + fx, y, fz0 + fz, if ring && !in_door { fm::CONC } else { 0 });
                    }
                    st_.set(fx0 + fx, top_y, fz0 + fz, fm::CONC);
                }
            }
            // the flights, along x: up the low half of z to a landing at the far end, back in the high half
            let (ix0, ix1, half) = (cx0 + 1, cx1 - 1, (cz0 + cz1) >> 1);
            let steps = |st_: &mut Fine, fx: i32, y: i32, za: i32, zb: i32| {
                for fz in za..zb {
                    st_.set(fx0 + fx, y, fz0 + fz, fm::CONC);
                    if y > gy {
                        st_.set(fx0 + fx, y - 1, fz0 + fz, fm::CONC);
                    }
                }
            };
            for st in 0..fl {
                let ys = gy + st * sh;
                let mut k = 0;
                while k < n1 && ix0 + k < ix1 {
                    steps(st_, ix0 + k, ys + k, cz0 + 1, half);
                    k += 1;
                }
                for fx in (ix1 - 1).min(ix0 + n1)..ix1 {
                    steps(st_, fx, ys + n1, cz0 + 1, cz1 - 1);
                }
                for k in 0..sh - n1 - 1 {
                    steps(st_, ix0.max(ix1 - 1 - (ix1 - ix0 - n1) - k), ys + n1 + 1 + k, half, cz1 - 1);
                }
            }
        }
    }
    // B5: the side that faced the map's guns took the shells
    let shell_a = match p.shell_a {
        Some(a) => a,
        None => {
            let a = p.r() * std::f64::consts::PI * 2.0;
            p.shell_a = Some(a);
            a
        }
    };
    let sa = [shell_a.cos(), shell_a.sin()];
    let nrm = [[0.0, -1.0], [0.0, 1.0], [-1.0, 0.0], [1.0, 0.0]];
    let mut hit = 0;
    for k in 1..4 {
        if nrm[k][0] * sa[0] + nrm[k][1] * sa[1] > nrm[hit][0] * sa[0] + nrm[hit][1] * sa[1] {
            hit = k;
        }
    }
    if p.r() < c.shell_stray {
        hit = (p.r() * 4.0).floor() as usize;
    }
    let pillar: Vec<bool> = (0..w * d).map(|i| pillar_at(i % w, i / w)).collect();
    ruin(
        p,
        s,
        &RuinH {
            w,
            d,
            fl,
            m: mm,
            wall_m,
            dx: dxc,
            dz: dzc,
            ox,
            oz,
            sl,
            top: base + max_rh + 3,
            ruin: ruin_v,
            along_x,
            roof_m: if roof == Roof::Flat { 0 } else { roof_m },
            hit: Some(hit),
            frame,
            pillar,
            core,
            cut,
        },
    );
    // A6: where people live the house is patched up with whatever was to hand
    if let Some(lived) = o.lived {
        let raid = lived == Lived::Raid;
        let wall_top = gy + fl * sh;
        let faces: [(i32, char); 4] = [(ww_f, 'n'), (ww_f, 's'), (dd_f, 'w'), (dd_f, 'e')];
        let at = |sd: char, u: i32| match sd {
            'n' => (u, 0),
            's' => (u, dd_f - 1),
            'w' => (0, u),
            _ => (ww_f - 1, u),
        };
        let lived_board = c.lived_board;
        for (l, sd) in faces {
            let wz = sd == 'n' || sd == 's';
            let is_front = sd == side;
            let mut tops = vec![gy; l as usize];
            for u in 0..l {
                let (fx, fz) = at(sd, u);
                for y in (gy..wall_top).rev() {
                    if p.structs[s].get(fx0 + fx, y, fz0 + fz) != 0 {
                        tops[u as usize] = y + 1;
                        break;
                    }
                }
            }
            for u in t..l - t {
                let (fx, fz) = at(sd, u);
                if !inn(fx / f, fz / f) {
                    continue;
                }
                let (mut lm, mut rm) = (0, 0);
                for k in 1..=6 {
                    if u - k >= 0 {
                        lm = lm.max(tops[(u - k) as usize]);
                    }
                    if u + k < l {
                        rm = rm.max(tops[(u + k) as usize]);
                    }
                }
                let patch_top = wall_top.min(tops[u as usize].max(lm.min(rm)));
                let win = win_run(u, l);
                let along = u / f;
                let board = win.is_some_and(|wn| hash2(wn[2] * 13 + if wz { 1 } else { 3 }, hs, 41) < lived_board);
                for y in gy..patch_top {
                    if p.structs[s].get(fx0 + fx, y, fz0 + fz) != 0 {
                        continue;
                    }
                    let st = (y - gy) / sh;
                    let sy = (y - gy) % sh;
                    if is_front && st == 0 && (along - if wz { dxc } else { dzc }).abs() < dw && sy < door_h {
                        continue;
                    }
                    let in_win = win.is_some_and(|wn| u >= wn[0] && u <= wn[1] && sy >= sill && sy < sill + win_h);
                    let m = if in_win {
                        if !board {
                            continue;
                        }
                        if raid && st == 0 {
                            if sy < sill + win_h - 1 { fm::BAG } else { 0 }
                        } else if (sy - sill) % 2 == 0 {
                            fm::WOOD
                        } else {
                            0
                        }
                    } else if raid && hash2(u / f, st, hs + 5) < 0.3 {
                        if hash2(u >> 1, y >> 2, hs) < 0.5 { fm::RAID } else { fm::STRIPE }
                    } else if u % 2 != 0 {
                        fm::RUST
                    } else {
                        fm::METAL
                    };
                    if m != 0 {
                        p.structs[s].set(fx0 + fx, y, fz0 + fz, m);
                    }
                }
                // barbed wire along a raider's parapet
                if raid && roof == Roof::Flat && p.structs[s].get(fx0 + fx, wall_top + pr - 1, fz0 + fz) != 0 {
                    p.structs[s].set(fx0 + fx, wall_top + pr + 1, fz0 + fz, fm::RUST);
                    if u % f == 0 {
                        p.structs[s].set(fx0 + fx, wall_top + pr, fz0 + fz, fm::RUST);
                    }
                }
            }
        }
        if roof != Roof::Flat {
            for fz in -ovh..dd_f + ovh {
                for fx in -ovh..ww_f + ovh {
                    let y = gy + fl * sh + rh(fx, fz);
                    let st_ = &mut p.structs[s];
                    let b = st_.get(fx0 + fx, y, fz0 + fz);
                    let tt = st_.get(fx0 + fx, y + 1, fz0 + fz);
                    if b == fm::BEAM && tt == 0 && fbm(f64::from(fx) / f64::from(2 * f), f64::from(fz) / f64::from(2 * f), hs + 21, 2) > 0.4 {
                        st_.set(fx0 + fx, y + 1, fz0 + fz, fm::CLOTH);
                        if hash2(fx, fz, hs + 23) < 0.06 {
                            st_.set(fx0 + fx, y + 2, fz0 + fz, fm::TYRE);
                        }
                    } else if tt != 0 && tt != fm::CLOTH && hash2(fx, fz, hs + 29) < 0.008 {
                        st_.set(fx0 + fx, y + 2, fz0 + fz, fm::TYRE);
                    }
                }
            }
        }
    }
    // the storeys' slabs for the collapses: the foundation's top, then each storey's slab (a hall: its top one only)
    let mut slabs = vec![[gy - sl, gy]];
    for st in 0..fl {
        if o.hall && st < fl - 1 {
            continue;
        }
        let y0 = gy + (st + 1) * sh - sl;
        slabs.push([y0, y0 + sl]);
    }
    p.structs[s].slabs = slabs;
    // its bill of elements (production/piano-correzioni-collaudo.md A1): walls, pillars, slab bays and roof, read off
    // this layout
    p.structs[s].plan = Some(crate::world::elements::Plan {
        org: [0, 0, 0],
        f,
        off: fx0,
        gy,
        sh,
        sl,
        fl,
        w,
        d,
        t,
        fp: fp.clone(),
        frame,
        slab_at: (0..fl).map(|st| !(o.hall && (st < fl - 1 || trussed))).collect(),
    });
    p.register_building(x0, z0, w, d, g, fl, [dxc, dzc]);
    s
}

/// Ruins a fresh house (js/structs.js `ruinHouse`, A5 and B4-B5): the roof, the walls' breaches, the floors, a lost
/// pillar's sagging slabs, shell holes and a fallen corner, the rubble outside the walls.
#[allow(clippy::too_many_lines)]
fn ruin(p: &mut Plot, s: usize, h: &RuinH) {
    let c = p.cfg.clone();
    let f = p.structs[s].f;
    let (w, d, fl, mm) = (h.w, h.d, h.fl, h.m);
    let dmg = h.ruin.clamp(0.0, 1.0);
    let ns = (p.r() * 99999.0).floor() as i32;
    // T9 (phase 10): the event behind the damage, drawn from the ruin's own seed (no draw of the plan's: the rest of
    // the map stays as it was); only shelling has a side that faced the guns
    let ev = {
        let q = hash2(ns, s as i32, 4441);
        let (a, b, cc) = (c.ruin_fire_p, c.ruin_fire_p + c.ruin_collapse_p, c.ruin_fire_p + c.ruin_collapse_p + c.ruin_neglect_p);
        if dmg <= EVENT_MIN {
            RuinEvent::Shelling
        } else if q < a {
            RuinEvent::Fire
        } else if q < b {
            RuinEvent::Collapse
        } else if q < cc {
            RuinEvent::Neglect
        } else {
            RuinEvent::Shelling
        }
    };
    let ev = if h.cut { RuinEvent::Fire } else { ev };
    p.structs[s].event = (dmg > EVENT_MIN).then_some(ev);
    let hit = if ev == RuinEvent::Shelling { h.hit } else { None };
    // how hard each kind of damage falls, by the event: the walls' breaches, the floors' holes
    let (breach_k, floor_k) = match ev {
        RuinEvent::Shelling | RuinEvent::Collapse => (1.0, 1.0),
        RuinEvent::Fire => (0.4, 1.35),
        RuinEvent::Neglect => (0.3, 0.7),
    };
    let sh = 3 * f;
    let (sx, sy, sz, sg, syb) = {
        let st = &p.structs[s];
        (st.sx, st.sy, st.sz, st.g, st.yb)
    };
    let gy = (sg - syb) * f;
    let (fx0, fz0) = (mm * f, mm * f);
    let (ww, dd) = (w * f, d * f);
    let sl = h.sl;
    let wall_top = gy + fl * sh;
    let mut holes: Vec<[f64; 4]> = Vec::new();
    let (bx0, bz0, bx1, bz1) = (-fx0, -fz0, sx - fx0, sz - fz0);
    let t = (f >> 1).max(1);
    let outside = |fx: i32, fz: i32| fx < 0 || fz < 0 || fx >= ww || fz >= dd;
    let in_core = |fx: i32, fz: i32| !outside(fx, fz) && h.core[((fx / f) + w * (fz / f)) as usize];
    let hit_k = |sd: usize| match hit {
        None => 1.0,
        Some(hs) if hs == sd => 1.7,
        Some(_) => 0.75,
    };
    let clear = |p: &mut Plot, fx: i32, fz: i32, y0: i32| {
        let st = &mut p.structs[s];
        for fy in y0.max(0)..st.sy {
            st.set(fx0 + fx, fy, fz0 + fz, 0);
        }
    };
    #[allow(clippy::too_many_arguments)]
    fn rebar(st: &mut Fine, fx: i32, fy: i32, fz: i32, dx: i32, dy: i32, dz: i32, n: i32) {
        for k in 1..=n {
            let (x, y, z) = (fx + dx * k, fy + dy * k, fz + dz * k);
            if x < 0 || y < 0 || z < 0 || x >= st.sx || y >= st.sy || z >= st.sz || st.get(x, y, z) != 0 {
                return;
            }
            st.set(x, y, z, fm::RUST);
        }
    }
    // (the same draws as before whatever the event: off shelling the biased side is any side, by a hash)
    let side = |p: &mut Plot| -> usize {
        match h.hit {
            Some(hs) if p.r() < c.shell_bias => {
                if hit.is_some() {
                    hs
                } else {
                    ((hash2(hs as i32, ns, 77) * 4.0) as usize).min(3)
                }
            }
            _ => (p.r() * 4.0).floor() as usize,
        }
    };
    // 1. the roof
    if dmg > 0.2 {
        let hx: i32 = match h.hit {
            None => -1,
            Some(hs) => {
                if h.along_x {
                    match hs {
                        2 => 1,
                        3 => 0,
                        _ => -1,
                    }
                } else {
                    match hs {
                        0 => 1,
                        1 => 0,
                        _ => -1,
                    }
                }
            }
        };
        let lr = if h.along_x { ww } else { dd };
        let share = ((dmg - 0.2) * 1.5 * (0.6 + p.r() * 0.6)).min(1.0);
        // a fire takes the whole roof (its rafters and boards burn); time brings it in from the middle
        let share = if ev == RuinEvent::Fire { 1.0 } else { share };
        let cut = jround(f64::from(lr) * share);
        let lo = if hx >= 0 && p.r() < 0.8 { hx == 1 } else { p.r() < 0.5 };
        let (a0, a1) = if ev == RuinEvent::Neglect {
            ((lr - cut) / 2, (lr + cut) / 2)
        } else if lo {
            (-1_000_000_000, cut)
        } else {
            (lr - cut, 1_000_000_000)
        };
        for fz in bz0..bz1 {
            for fx in bx0..bx1 {
                if in_core(fx, fz) {
                    continue;
                }
                let (a, tt) = if h.along_x { (fx, fz) } else { (fz, fx) };
                let jg = jround(3.0 * (vnoise(f64::from(tt) / 3.0, 0.5, ns) - 0.5));
                if a + jg >= a0 && a + jg < a1 {
                    clear(p, fx, fz, wall_top - if outside(fx, fz) { f } else { 0 });
                }
            }
        }
        if cut > f && ev != RuinEvent::Neglect {
            holes.push(if h.along_x {
                [
                    f64::from(if lo { fx0 } else { fx0 + ww - 1 }),
                    f64::from(fz0) + f64::from(dd) / 2.0,
                    f64::from(dd.min(3 * f)) * 0.7,
                    if lo { 2.0 } else { 3.0 },
                ]
            } else {
                [
                    f64::from(fx0) + f64::from(ww) / 2.0,
                    f64::from(if lo { fz0 } else { fz0 + dd - 1 }),
                    f64::from(ww.min(3 * f)) * 0.7,
                    if lo { 0.0 } else { 1.0 },
                ]
            });
        }
    }
    // 2. the walls: how far down from the top each fine column of each side is broken
    let mut prof: [Vec<i32>; 4] = [vec![0; ww as usize], vec![0; ww as usize], vec![0; dd as usize], vec![0; dd as usize]];
    for (sd, pr) in prof.iter_mut().enumerate() {
        for (a, v) in pr.iter_mut().enumerate() {
            *v = jround(dmg * 2.2 * hit_k(sd) * vnoise(a as f64 / (1.2 * f64::from(f)), sd as f64 * 3.7, ns + 11));
        }
    }
    // time wears the tops down evenly, a course or two all round
    if ev == RuinEvent::Neglect {
        for (sd, pr) in prof.iter_mut().enumerate() {
            for (a, v) in pr.iter_mut().enumerate() {
                *v += jround(dmg * f64::from(f) * (0.5 + vnoise(a as f64 / (3.0 * f64::from(f)), sd as f64 * 5.3, ns + 17)));
            }
        }
    }
    let nb = jround(dmg * (1.5 + f64::from(fl)) * (0.6 + p.r() * 0.8));
    for _ in 0..nb {
        let sd = side(p);
        let l = prof[sd].len() as f64;
        let cc = p.r() * l;
        let depth = jround(dmg * f64::from(fl * sh) * (0.3 + p.r() * 0.8) * hit_k(sd).min(1.25) * breach_k);
        let half = jround(f64::from(f) * (0.4 + p.r() * 1.4));
        for (a, v) in prof[sd].iter_mut().enumerate() {
            *v = (*v).max(depth - 0.max(jround((a as f64 + 0.5 - cc).abs()) - half));
        }
        if depth > f {
            let r = f64::from(half) + f64::from(depth) * 0.35;
            holes.push(if sd < 2 {
                [f64::from(fx0) + cc, f64::from(if sd == 0 { fz0 } else { fz0 + dd - 1 }), r, sd as f64]
            } else {
                [f64::from(if sd == 2 { fx0 } else { fx0 + ww - 1 }), f64::from(fz0) + cc, r, sd as f64]
            });
        }
    }
    // T9 (phase 10): brick breaks along its courses, a stepped edge two fine cells a step; adobe washes round
    if h.wall_m == fm::BRICK {
        for pr in &mut prof {
            for a in (0..pr.len()).step_by(2) {
                let v = pr[a].max(pr.get(a + 1).copied().unwrap_or(0));
                let v = (v + 1) / 2 * 2;
                pr[a] = v;
                if let Some(b) = pr.get_mut(a + 1) {
                    *b = v;
                }
            }
        }
    } else if h.wall_m == fm::ADOBE {
        for pr in &mut prof {
            let src = pr.clone();
            for a in 0..pr.len() {
                let (l, r) = (a.saturating_sub(2), (a + 2).min(src.len() - 1));
                pr[a] = jround(f64::from(src[l..=r].iter().sum::<i32>()) / (r - l + 1) as f64);
            }
        }
    }
    let eb = t + 1;
    for fz in bz0..bz1 {
        for fx in bx0..bx1 {
            let (dn, ds, dwv, de) = (fz, dd - 1 - fz, fx, ww - 1 - fx);
            let m = dn.min(ds).min(dwv).min(de);
            if m > eb {
                continue;
            }
            let sd = if m == dn {
                0
            } else if m == ds {
                1
            } else if m == dwv {
                2
            } else {
                3
            };
            let a = if sd < 2 { fx.clamp(0, ww - 1) } else { fz.clamp(0, dd - 1) };
            let cv = prof[sd][a as usize];
            if cv <= 0 {
                continue;
            }
            let y0 = wall_top - cv;
            clear(p, fx, fz, y0);
            if y0 > gy && p.structs[s].get(fx0 + fx, y0 - 1, fz0 + fz) == fm::CONC && hash2(fx * 3 + fz, y0, ns) < c.rebar * 0.5 {
                let n = 1 + (hash2(fx, fz, ns + 1) * 2.0).floor() as i32;
                rebar(&mut p.structs[s], fx0 + fx, y0 - 1, fz0 + fz, 0, 1, 0, n);
            }
        }
    }
    // 3. the floors
    for st in 0..fl {
        let y0 = gy + (st + 1) * sh - sl;
        let lim = dmg * (0.25 + 0.4 * f64::from(st + 1) / f64::from(fl)) * floor_k;
        let mut gone = vec![false; (ww * dd) as usize];
        // a bay hanging from one edge onto the floor under it (never over the ground floor's rooms)
        if st >= 1 && ww > 4 * f && dd > 4 * f && p.r() < dmg * 0.9 {
            let ax = p.r() < 0.5;
            let (l, wd) = if ax { (ww, dd) } else { (dd, ww) };
            let len = jround(f64::from(l - 3 * f).min(f64::from(f) * (2.0 + p.r() * 3.0)));
            let wid = jround(f64::from(wd - 3 * f).min(f64::from(f) * (2.0 + p.r() * 3.0)));
            let a0 = jround(1.5 * f64::from(f) + p.r() * f64::from(0.max(l - 3 * f - len)));
            let b0 = jround(1.5 * f64::from(f) + p.r() * f64::from(0.max(wd - 3 * f - wid)));
            let hl = p.r() < 0.5;
            for b in b0..b0 + wid {
                for a in a0..a0 + len {
                    let (fx, fz) = if ax { (a, b) } else { (b, a) };
                    let stc = &mut p.structs[s];
                    if stc.get(fx0 + fx, y0, fz0 + fz) == 0 {
                        continue;
                    }
                    let tt = f64::from(if hl { a - a0 } else { a0 + len - 1 - a }) / f64::from((len - 1).max(1));
                    let drop = jround(tt * f64::from(sh - sl));
                    for k in 0..sl {
                        stc.set(fx0 + fx, y0 + k, fz0 + fz, 0);
                    }
                    for k in 0..sl {
                        stc.set(fx0 + fx, y0 - drop + k, fz0 + fz, fm::CONC);
                    }
                    if (if hl { a == a0 } else { a == a0 + len - 1 }) && hash2(fx, fz, ns + 4) < 0.5 {
                        let dir = if hl { -1 } else { 1 };
                        rebar(stc, fx0 + fx, y0 + (sl >> 1), fz0 + fz, if ax { dir } else { 0 }, 0, if ax { 0 } else { dir }, 1);
                    }
                }
            }
        }
        // holed more near the side that faced the guns
        let near = |fx: i32, fz: i32| -> f64 {
            match hit {
                None => 1.0,
                Some(hs) => {
                    let v = [f64::from(fz) / f64::from(dd), f64::from(dd - 1 - fz) / f64::from(dd), f64::from(fx) / f64::from(ww), f64::from(ww - 1 - fx) / f64::from(ww)];
                    0.45 + 1.1 * (1.0 - v[hs])
                }
            }
        };
        let stc = &mut p.structs[s];
        for fz in 0..dd {
            for fx in 0..ww {
                if !in_core(fx, fz)
                    && fbm(f64::from(fx) / (2.5 * f64::from(f)), f64::from(fz) / (2.5 * f64::from(f)), ns + 7 + st * 13, 2) < lim * near(fx, fz)
                {
                    gone[(fx + ww * fz) as usize] = true;
                    for k in 0..sl {
                        stc.set(fx0 + fx, y0 + k, fz0 + fz, 0);
                    }
                }
            }
        }
        // the bars out of a hole's edge
        for fz in 0..dd {
            for fx in 0..ww {
                if gone[(fx + ww * fz) as usize] || stc.get(fx0 + fx, y0, fz0 + fz) != fm::CONC {
                    continue;
                }
                for (a, b) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                    let (x, z) = (fx + a, fz + b);
                    if x < 0 || z < 0 || x >= ww || z >= dd || !gone[(x + ww * z) as usize] {
                        continue;
                    }
                    if hash2(fx * 7 + a, fz * 5 + b, ns + st) < c.rebar {
                        let n = 1 + (hash2(fx, fz, ns + 9) * 2.0).floor() as i32;
                        rebar(stc, fx0 + fx, y0 + (sl >> 1), fz0 + fz, a, 0, b, n);
                    }
                }
            }
        }
    }
    // B4: a frame's slabs sag where a pillar was lost
    if h.frame && fl >= 2 && p.r() < dmg * c.sag_chance {
        let mut pil = Vec::new();
        for mz in 0..d {
            for mx in 0..w {
                if h.pillar[(mx + w * mz) as usize] && (mx == 0 || mz == 0 || mx == w - 1 || mz == d - 1) {
                    pil.push((mx, mz));
                }
            }
        }
        let on_hit: Vec<(i32, i32)> = pil
            .iter()
            .copied()
            .filter(|&(mx, mz)| match hit {
                None => true,
                Some(hs) => [mz == 0, mz == d - 1, mx == 0, mx == w - 1][hs],
            })
            .collect();
        let from = if on_hit.is_empty() { pil } else { on_hit };
        let pick = (p.r() * from.len() as f64).floor() as usize;
        if let Some(&(pmx, pmz)) = from.get(pick) {
            let st0 = 1 + (p.r() * f64::from(fl - 1)).floor() as i32;
            let rr = f64::from(4 * f);
            let sag = jround(f64::from(f) * (0.75 + p.r() * 0.75));
            let (pcx, pcz) = (f64::from(pmx * f) + f64::from(f) / 2.0, f64::from(pmz * f) + f64::from(f) / 2.0);
            let stc = &mut p.structs[s];
            for y in gy + st0 * sh..wall_top {
                for iz in 0..f {
                    for ix in 0..f {
                        stc.set(fx0 + pmx * f + ix, y, fz0 + pmz * f + iz, 0);
                    }
                }
            }
            for k in st0..fl {
                let y0 = gy + (k + 1) * sh - sl;
                for fz in 0..dd {
                    for fx in 0..ww {
                        if in_core(fx, fz) {
                            continue;
                        }
                        let dd2 = (f64::from(fx) + 0.5 - pcx).hypot(f64::from(fz) + 0.5 - pcz);
                        if dd2 >= rr {
                            continue;
                        }
                        let drop = (sh - sl - 1).min(jround(f64::from(sag) * (1.0 - dd2 / rr)));
                        if drop <= 0 {
                            continue;
                        }
                        let keep: Vec<u8> = (0..sl).map(|q| stc.get(fx0 + fx, y0 + q, fz0 + fz)).collect();
                        for q in 0..sl {
                            stc.set(fx0 + fx, y0 + q, fz0 + fz, 0);
                        }
                        for (q, &kv) in keep.iter().enumerate() {
                            if kv != 0 {
                                stc.set(fx0 + fx, y0 + q as i32 - drop, fz0 + fz, kv);
                            }
                        }
                    }
                }
            }
            let sd = if pmz == 0 {
                0.0
            } else if pmz == d - 1 {
                1.0
            } else if pmx == 0 {
                2.0
            } else {
                3.0
            };
            holes.push([f64::from(fx0) + pcx, f64::from(fz0) + pcz, f64::from(f) * 1.4, sd]);
        }
    }
    // 4. shell holes through the walls, and a fallen corner
    let top = if h.top != 0 { h.top } else { wall_top + t };
    let nh = jround(dmg * f64::from(2 + fl) + p.r() * 1.5 * (dmg * 3.0).min(1.0));
    for _ in 0..nh {
        let sd = side(p);
        let tt = 0.15 + p.r() * 0.7;
        let hy = f64::from(gy) + f64::from(f) * 1.2 + p.r() * (f64::from(fl * sh) - f64::from(f) * 1.5);
        let r = f64::from(f) * (0.6 + p.r() * 1.1 * (0.5 + dmg));
        let hx = if sd < 2 {
            f64::from(fx0) + tt * f64::from(ww)
        } else if sd == 2 {
            f64::from(fx0)
        } else {
            f64::from(fx0 + ww - 1)
        };
        let hz = if sd < 2 {
            f64::from(if sd == 0 { fz0 } else { fz0 + dd - 1 })
        } else {
            f64::from(fz0) + tt * f64::from(dd)
        };
        // (the draws made whatever the event: only shells hole the walls)
        if ev == RuinEvent::Shelling {
            p.structs[s].carve_sphere(hx, hy, hz, r, true);
            holes.push([hx, hz, r, sd as f64]);
        }
    }
    // a fallen corner: always where the house fell in, never from a fire or from time alone
    let fall = p.r() < dmg * 1.1;
    if (fall && matches!(ev, RuinEvent::Shelling | RuinEvent::Collapse)) || (ev == RuinEvent::Collapse && dmg > 0.2) {
        let hs2: i32 = hit.map_or(-1, |v| v as i32);
        let (lx, lz) = (p.r() < 0.5, p.r() < 0.5);
        let cx = match hs2 {
            2 => fx0,
            3 => fx0 + ww - 1,
            _ => {
                if lx {
                    fx0
                } else {
                    fx0 + ww - 1
                }
            }
        };
        let cz = match hs2 {
            0 => fz0,
            1 => fz0 + dd - 1,
            _ => {
                if lz {
                    fz0
                } else {
                    fz0 + dd - 1
                }
            }
        };
        let r = f64::from(f) * (1.8 + p.r() * 1.6) * (0.6 + dmg * 0.6) * if ev == RuinEvent::Collapse { 1.3 } else { 1.0 };
        let cy = f64::from(top) - p.r() * f64::from(sh);
        p.structs[s].carve_sphere(f64::from(cx), cy, f64::from(cz), r, true);
        holes.push([f64::from(cx), f64::from(cz), r * 1.2, if cx == fx0 { 2.0 } else { 3.0 }]);
    }
    // 4b. a skyscraper cut by the war: the top storey broken off unevenly (from a quarter of a storey to more than one
    // down), the pillars standing a little over it with their bars bent out, the rest of it fallen round the foot
    if h.cut {
        let is_pillar = |fx: i32, fz: i32| !outside(fx, fz) && h.pillar[((fx / f) + w * (fz / f)) as usize];
        for fz in 0..dd {
            for fx in 0..ww {
                if is_pillar(fx, fz) {
                    continue;
                }
                // the stair core, stiffer, keeps more of its height, but nothing over the cut
                let n = vnoise(f64::from(fx) / (2.5 * f64::from(f)), f64::from(fz) / (2.5 * f64::from(f)), ns + 71);
                let drop = if in_core(fx, fz) { jround(f64::from(sh) * 0.3 * n) } else { jround(f64::from(sh) * (0.25 + 1.15 * n)) };
                clear(p, fx, fz, wall_top - drop);
            }
        }
        let mut done = std::collections::HashSet::new();
        for fz in 0..dd {
            for fx in 0..ww {
                if !is_pillar(fx, fz) {
                    continue;
                }
                // each pillar broken at a height of its own, from a little over the top slab to most of a storey
                // under it, its bars bent out of the break
                let cell = (fx / f, fz / f);
                let n = hash2(cell.0 * 13 + 7, cell.1 * 29 + 3, ns + 91);
                let p_top = wall_top + jround(f64::from(f) * 1.2 * n) - jround(f64::from(sh) * 0.7 * (1.0 - n));
                clear(p, fx, fz, p_top);
                if !done.insert(cell) {
                    continue;
                }
                let stub = 0;
                let (px, pz) = (fx0 + fx, fz0 + fz);
                let wall_top = p_top;
                let n_bars = 1 + (p.r() * 3.0) as i32;
                for b in 0..n_bars {
                    let (dx, dz) = [(1, 0), (-1, 0), (0, 1), (0, -1)][((b as usize) + (p.r() * 4.0) as usize) % 4];
                    let len = 2 + (p.r() * f64::from(f)) as i32;
                    let (bx, bz) = (if p.r() < 0.4 { dx } else { 0 }, if p.r() < 0.4 { dz } else { 0 });
                    rebar(&mut p.structs[s], px, wall_top + stub - 1, pz, bx, 1, bz, len);
                }
            }
        }
        // the fallen part round the foot: a mound on every side, the most on the side the guns faced
        for sd in 0..4usize {
            let n = if Some(sd) == h.hit { 3 } else { 2 };
            for k in 0..n {
                let tt = (f64::from(k) + 0.5 + (p.r() - 0.5) * 0.6) / f64::from(n);
                let (hx, hz) = match sd {
                    0 => (f64::from(fx0) + tt * f64::from(ww), f64::from(fz0)),
                    1 => (f64::from(fx0) + tt * f64::from(ww), f64::from(fz0 + dd - 1)),
                    2 => (f64::from(fx0), f64::from(fz0) + tt * f64::from(dd)),
                    _ => (f64::from(fx0 + ww - 1), f64::from(fz0) + tt * f64::from(dd)),
                };
                holes.push([hx, hz, f64::from(f) * (2.2 + p.r() * 1.4), sd as f64]);
            }
        }
    }
    // (what hangs on nothing goes when the structure is written: Fine::stamp)
    // 5. the rubble: never in the rooms, the door or its step
    let rub = if h.wall_m == fm::BRICK { fm::RUBB } else { fm::RUBC };
    let (kx, kz) = (h.dx + mm, h.dz + mm);
    let (sx0, sz0) = (p.structs[s].x0, p.structs[s].z0);
    for [hx, hz, r, sd] in holes {
        let out = f64::from(f) * 0.6;
        let sd = sd as i32;
        let cx = hx
            + match sd {
                2 => -out,
                3 => out,
                _ => 0.0,
            };
        let cz = hz
            + match sd {
                0 => -out,
                1 => out,
                _ => 0.0,
            };
        let rr = r * 1.1 + f64::from(f) * 0.6;
        let hh_max = (f64::from(f) * 1.4).min(r * 0.55 + f64::from(f) * 0.3) * (0.5 + c.struct_rubble * 0.5);
        let mut fz = (cz - rr).floor() as i32;
        while f64::from(fz) <= cz + rr {
            let mut fx = (cx - rr).floor() as i32;
            while f64::from(fx) <= cx + rr {
                let (cur_x, cur_z) = (fx, fz);
                fx += 1;
                if cur_x < 0 || cur_z < 0 || cur_x >= sx || cur_z >= sz {
                    continue;
                }
                let (mx, mz) = (cur_x.div_euclid(f), cur_z.div_euclid(f));
                if mx > mm && mz > mm && mx < mm + w - 1 && mz < mm + d - 1 {
                    continue;
                }
                if (mx == kx && mz == kz) || (sx0 + mx == h.ox && sz0 + mz == h.oz) {
                    continue;
                }
                let dd2 = (f64::from(cur_x) + 0.5 - cx).hypot(f64::from(cur_z) + 0.5 - cz) / rr;
                if dd2 >= 1.0 {
                    continue;
                }
                let hh = jround(hh_max * (1.0 - dd2 * dd2) * (0.7 + 0.6 * hash2(cur_x, cur_z, ns + 9)));
                if hh <= 0 {
                    continue;
                }
                let ground = p.ground(sx0 + mx, sz0 + mz);
                let base = 0.max((ground - syb) * f);
                let stc = &mut p.structs[s];
                for fy in base..(base + hh).min(sy) {
                    if stc.get(cur_x, fy, cur_z) == 0 {
                        let q = hash2(cur_x * 3, cur_z + fy * 5, ns);
                        let q2 = hash2(cur_x, fy * 7 + cur_z, ns + 1);
                        let m = if q < 0.07 && ev != RuinEvent::Fire {
                            fm::BEAM
                        } else if q < 0.1 {
                            fm::RUST
                        } else if q < 0.16 && h.roof_m != 0 {
                            h.roof_m
                        } else if q2 < 0.25 {
                            h.wall_m
                        } else {
                            rub
                        };
                        stc.set(cur_x, fy, cur_z, m);
                    }
                }
            }
            fz += 1;
        }
    }
    if dmg > EVENT_MIN {
        decay(p, s, ev, dmg, h.wall_m, ns, c.ruin_soot);
    }
}

/// T9 (phase 10): a house damaged this much or less is no ruin: worn by the fighting round it, no event of its own
/// (the roof stays on under 0.2 too).
const EVENT_MIN: f64 = 0.2;

/// T9 (phase 10): what the event and the years leave on a ruin's materials. A fire takes every timber, board, tile
/// and cloth and blackens the building's shade (`soot` of its colour); time rots the timber. Plaster spalls off the
/// faces in patches, the brick under it showing (more with time); brick, adobe and concrete keep their own breaks
/// (stepped courses, washed rounds, bars: in the walls' profile and the slabs' holes).
fn decay(p: &mut Plot, s: usize, ev: RuinEvent, dmg: f64, wall_m: u8, ns: i32, soot: f64) {
    let st = &mut p.structs[s];
    let f = f64::from(st.f.max(1));
    let (sx, sy, sz) = (st.sx, st.sy, st.sz);
    let spall = dmg * if ev == RuinEvent::Neglect { 0.6 } else { 0.3 };
    for y in 0..sy {
        for z in 0..sz {
            for x in 0..sx {
                let m = st.get(x, y, z);
                if m == 0 {
                    continue;
                }
                // a house of wood (A5) keeps the charred stumps of its walls: the fire takes part of them, not all
                // (all of it left a bare pad); a house of stone loses its timbers, roof and shutters whole
                let wood_wall = wall_m == fm::WOOD && m == fm::WOOD && hash2(x * 5 + z * 3, y, ns + 57) >= dmg * 0.6;
                let burnt = ev == RuinEvent::Fire && matches!(m, fm::WOOD | fm::BEAM | fm::TILE | fm::CLOTH) && !wood_wall;
                let rotten = ev == RuinEvent::Neglect && matches!(m, fm::WOOD | fm::BEAM) && hash2(x * 7 + z, y, ns + 31) < dmg * 0.5;
                if burnt || rotten {
                    st.set(x, y, z, 0);
                    continue;
                }
                if m == fm::PLAST && wall_m == fm::PLAST && spall > 0.0 {
                    let face = [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().any(|&(a, b)| st.get(x + a, y, z + b) == 0);
                    if face && fbm(f64::from(x + z) / (1.5 * f), f64::from(y) / (1.5 * f), ns + 21, 2) < spall {
                        st.set(x, y, z, fm::BRICK);
                    }
                }
            }
        }
    }
    if ev == RuinEvent::Fire {
        st.tint = st.tint.map(|(m, col)| {
            let k = soot.clamp(0.0, 1.0);
            let ch = |sh: u32| ((f64::from((col >> sh) & 0xff) * k).round() as u32).min(255) << sh;
            (m, ch(16) | ch(8) | ch(0))
        });
    }
}
