//! The settlement of the faction holding a campaign sector (js/factions.js `buildSettlement`, `buildRuins`, `market`,
//! `hamlet`, `shrine`, `ratsCamp`, `buildCheckpoint` @35266ce): built with the layout on free ground near the main
//! road, its place where its people stand and talk. The deserters' checkpoint sits across the main road instead: its
//! sandbag walls either side, a bunker, the toll sign, and the barrier pole that lifts once the toll is paid. A
//! settlement that was destroyed is its ruins: broken walls, rubble, a burnt-out wreck, fires still going.
// The JS's 6.283 is its own value, not TAU: the same numbers make the same maps.
#![allow(clippy::approx_constant)]

use super::{
    fine::{fm, jround},
    house::{self, House, Roof},
    kit::{farmhouse, fine_car, fine_cylinder, signboard},
    plot::{Find, Plot, Prop, PropKind, Sign},
};

/// Where a settlement stands (js `sites.settle`): its people's place, and for the checkpoint the barrier's.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SettlePlace {
    /// Where its people stand, in tenths of a metre (x, z).
    pub at: [i32; 2],
    /// The barrier pole's foot on the road, in tenths of a metre: the deserters' checkpoint only.
    pub barrier: Option<[i32; 2]>,
    /// The lookout's place up its water tower, tenths of a metre (x, y, z): the Free Peoples' village walled and
    /// manned (fortification 2, design/fazioni.md 3.1) only.
    pub perch: Option<[i32; 3]>,
}

/// A prop on the ground at `g` (js `addProp(kind, x, g, z, { ay: g - 1, crush })`).
fn prop(kind: PropKind, x: f64, g: i32, z: f64, crush: bool, col: Option<u32>) -> Prop {
    let mut b = Prop::new(kind, x, f64::from(g), z);
    b.anchor[1] = g - 1;
    b.crush = crush;
    b.col = col;
    b
}

/// A point in metres as tenths (what [`SettlePlace`] keeps).
fn tenths(x: f64, z: f64) -> [i32; 2] {
    [(x * 10.0).round() as i32, (z * 10.0).round() as i32]
}

/// A free area of `w` × `d` near the main road (30 to 65 % of the way along it), or anywhere when there is none.
fn area_near_road(p: &mut Plot, rm: &[[i32; 2]], w: i32, d: i32) -> Option<super::plot::Area> {
    let near = if rm.len() > 30 {
        let q = rm[(rm.len() as f64 * (0.3 + p.r() * 0.35)).floor() as usize];
        p.find_area(w, d, Find { near: Some((f64::from(q[0]), f64::from(q[1]), 18.0)), road: 3, tries: 120, ..Default::default() })
    } else {
        None
    };
    near.or_else(|| p.find_area(w, d, Find { tries: 120, ..Default::default() }))
}

/// Builds the settlement of `faction` (none: nothing), or its ruins when `ruins`; `rm` the main road.
pub fn build(p: &mut Plot, rm: &[[i32; 2]], faction: Option<&str>, ruins: bool) -> Option<SettlePlace> {
    if ruins {
        return build_ruins(p, rm);
    }
    let f = faction?;
    if f == "disertori" && rm.len() > 40 {
        return build_checkpoint(p, rm);
    }
    let (w, d) = match f {
        "mercanti" => (14, 11),
        "coloni" => (18, 14),
        "culto" => (13, 13),
        "ratti" => (12, 10),
        _ => (12, 12),
    };
    let a = area_near_road(p, rm, w, d)?;
    p.level_ground(a.x, a.z, w, d, a.g, 1);
    let at = match f {
        "mercanti" => market(p, a.x, a.z, a.g),
        "coloni" => hamlet(p, a.x, a.z, a.g),
        "culto" => shrine(p, a.x, a.z, a.g),
        "ratti" => rats_camp(p, a.x, a.z, a.g),
        _ => return None,
    };
    p.keep_area(a.x, a.z, w, d, 3);
    Some(SettlePlace { at: tenths(at.0, at.1), barrier: None, perch: None })
}

/// [`build`] for the cult's shrine and the rats' enclave on a stage of modules, kept `clear` metres from every point
/// of `away` (the Horde's camps): the main road is tried at points along 20 to 80 % of its way, then the whole map, the
/// first area that far from them taken; with none, the farthest one found (design/fazioni.md 3.4-3.5).
pub fn build_away(p: &mut Plot, rm: &[[i32; 2]], f: &str, away: &[[f64; 2]], clear: f64) -> Option<SettlePlace> {
    let (w, d) = if f == "culto" { (13, 13) } else { (12, 10) };
    let gap = |a: super::plot::Area| away.iter().map(|q| (f64::from(a.x) + f64::from(w) / 2.0 - q[0]).hypot(f64::from(a.z) + f64::from(d) / 2.0 - q[1])).fold(f64::INFINITY, f64::min);
    let mut best: Option<(super::plot::Area, f64)> = None;
    // twelve tries by the road, then six anywhere (the city's road leaves no room by it, as for [`build`])
    for k in 0..18 {
        let near = (k < 12 && rm.len() > 30).then(|| rm[(rm.len() as f64 * (0.2 + p.r() * 0.6)).floor() as usize]);
        let o = Find { near: near.map(|q| (f64::from(q[0]), f64::from(q[1]), 18.0)), road: 3, tries: 120, ..Default::default() };
        let Some(a) = p.find_area(w, d, o) else { continue };
        let g = gap(a);
        if best.is_none_or(|(_, b)| g > b) {
            best = Some((a, g));
        }
        if g >= clear {
            break;
        }
    }
    let (a, _) = best?;
    p.level_ground(a.x, a.z, w, d, a.g, 1);
    let at = if f == "culto" { shrine(p, a.x, a.z, a.g) } else { rats_camp(p, a.x, a.z, a.g) };
    p.keep_area(a.x, a.z, w, d, 3);
    Some(SettlePlace { at: tenths(at.0, at.1), barrier: None, perch: None })
}

/// The ruins of a destroyed settlement (js `buildRuins`, iteration 159).
fn build_ruins(p: &mut Plot, rm: &[[i32; 2]]) -> Option<SettlePlace> {
    let a = area_near_road(p, rm, 14, 12)?;
    let (x, z, g) = (a.x, a.z, a.g);
    p.level_ground(x, z, 14, 12, g, 1);
    // the walls of two houses, broken to different heights
    for (hx, hz) in [(1, 1), (8, 2)] {
        for a in 0..5 {
            for b in 0..5 {
                if a > 0 && a < 4 && b > 0 && b < 4 {
                    continue;
                }
                let h = (p.r() * 3.0).floor() as i32;
                for y in 0..h {
                    let m = if p.r() < 0.7 { fm::CONC } else { fm::WOOD };
                    p.put(x + hx + a, g + y, z + hz + b, m);
                }
            }
        }
    }
    // rubble
    for _ in 0..10 {
        let (rx, rz) = (x + 1 + (p.r() * 12.0).floor() as i32, z + 7 + (p.r() * 4.0).floor() as i32);
        let m = if p.r() < 0.5 { fm::JUNK } else { fm::CONC };
        p.put(rx, g, rz, m);
    }
    fine_car(p, x + 5, z + 8, g, true, fm::RUST);
    for k in 0..3 {
        p.props.push(prop(PropKind::Fire, f64::from(x) + 2.5 + f64::from(k) * 4.0, g, f64::from(z) + 4.5 + f64::from(k % 2) * 3.0, false, None));
    }
    p.keep_area(x, z, 14, 12, 3);
    Some(SettlePlace { at: tenths(f64::from(x + 7), f64::from(z + 6)), barrier: None, perch: None })
}

/// The merchants' market: striped stalls of canvas on posts, a lorry with its load, crates, the sign.
fn market(p: &mut Plot, x: i32, z: i32, g: i32) -> (f64, f64) {
    for k in 0..3 {
        let (sx, sz) = (x + 1 + k * 4, z + 1);
        for (a, b) in [(0, 0), (2, 0), (0, 2), (2, 2)] {
            for y in 0..2 {
                p.put(sx + a, g + y, sz + b, fm::WOOD);
            }
        }
        for a in 0..3 {
            for b in 0..3 {
                p.put(sx + a, g + 2, sz + b, if (a + k) % 2 == 1 { fm::CLOTH } else { fm::RAID });
            }
        }
        p.put(sx + 1, g, sz + 2, fm::WOOD); // the counter
        p.props.push(prop(PropKind::Crate, f64::from(sx) + 1.5, g, f64::from(sz) + 0.6, true, None));
    }
    // the lorry: a cab with glass, a bed with crates
    let (lx, lz) = (x + 2, z + 6);
    for a in 0..7 {
        for b in 0..3 {
            p.put(lx + a, g, lz + b, fm::JUNK);
            if a < 2 {
                p.put(lx + a, g + 1, lz + b, if b == 1 { fm::GLASS } else { fm::METAL });
                p.put(lx + a, g + 2, lz + b, fm::METAL);
            } else if b != 1 {
                p.put(lx + a, g + 1, lz + b, fm::RUST);
            }
        }
    }
    for k in 0..3 {
        let mut c = Prop::new(PropKind::Crate, f64::from(lx) + 3.0 + f64::from(k) * 1.2, f64::from(g + 1), f64::from(lz) + 1.5);
        c.anchor[1] = g;
        p.props.push(c);
    }
    signboard(p, x + 11, z + 8, g, 0.0, "market", false);
    p.props.push(prop(PropKind::Barrel, f64::from(x) + 10.5, g, f64::from(z) + 5.5, true, Some(0xffd36a)));
    (f64::from(x) + 6.5, f64::from(z) + 4.8)
}

/// The settlers' hamlet: two farmhouses, a well, hay and a fence.
fn hamlet(p: &mut Plot, x: i32, z: i32, g: i32) -> (f64, f64) {
    farmhouse(p, x + 1, z + 1, g, [0.0, 1.0]);
    farmhouse(p, x + 10, z + 1, g, [0.0, 1.0]);
    fine_cylinder(p, f64::from(x + 8), f64::from(z + 10), 1.6, f64::from(g), 1.0, fm::CONC, None, None, None);
    let mut well = Prop::new(PropKind::Well, f64::from(x) + 8.5, f64::from(g + 1), f64::from(z) + 10.5);
    well.anchor[1] = g;
    p.props.push(well);
    for k in 0..3 {
        p.put(x + 2 + k * 2, g, z + 12, fm::HAY);
        p.put(x + 3 + k * 2, g, z + 12, fm::HAY);
    }
    for k in 0..18 {
        if k % 6 != 3 {
            p.put(x + k, g, z + 13, fm::WOOD);
        }
    }
    signboard(p, x + 14, z + 10, g, 0.0, "village", false);
    (f64::from(x) + 8.5, f64::from(z + 8))
}

/// The Rust cult's shrine: a ring of scrap totems with red tops round a heap of wrecks, fires, a banner.
fn shrine(p: &mut Plot, x: i32, z: i32, g: i32) -> (f64, f64) {
    let (cx, cz) = (x + 6, z + 6);
    for k in 0..6 {
        let a = f64::from(k) / 6.0 * 6.283;
        let (tx, tz) = (jround(f64::from(cx) + a.cos() * 5.5), jround(f64::from(cz) + a.sin() * 5.5));
        for y in 0..5 {
            p.put(tx, g + y, tz, if y == 4 { fm::RAID } else if y % 2 == 1 { fm::RUST } else { fm::JUNK });
        }
        if k % 2 == 1 {
            p.props.push(prop(PropKind::Fire, f64::from(tx) + 0.5 - a.cos() * 1.2, g, f64::from(tz) + 0.5 - a.sin() * 1.2, false, None));
        }
    }
    // the heap of sacred wrecks
    fine_car(p, cx - 2, cz - 1, g, true, fm::RUST);
    fine_car(p, cx - 1, cz + 1, g + 1, true, fm::RUST);
    for y in 0..7 {
        p.put(cx + 3, g + y, cz - 3, fm::RUST);
    }
    let mut banner = Prop::new(PropKind::Sign, f64::from(cx) + 3.5, f64::from(g) + 6.4, f64::from(cz) - 2.5);
    banner.yaw = std::f64::consts::FRAC_PI_4;
    banner.anchor = [cx + 3, g + 6, cz - 3];
    banner.sign = Some(Sign { tex: "cult", w: 2.4, h: 2.4 });
    p.props.push(banner);
    (f64::from(cx) + 0.5, f64::from(cz) + 4.5)
}

/// The Iron Rats' camp: tents, junk heaps, their motorbikes, a fire, the sign.
fn rats_camp(p: &mut Plot, x: i32, z: i32, g: i32) -> (f64, f64) {
    for (tx, tz) in [(1, 1), (6, 1)] {
        for l in 0..3 {
            p.put(x + tx, g, z + tz + l, fm::CLOTH);
            p.put(x + tx + 2, g, z + tz + l, fm::CLOTH);
            p.put(x + tx + 1, g + 1, z + tz + l, fm::CLOTH);
        }
    }
    for k in 0..5 {
        let (jx, jz) = (x + 1 + k * 2, z + 8);
        p.put(jx, g, jz, if k % 2 == 1 { fm::RUST } else { fm::JUNK });
        if k % 2 == 0 {
            p.put(jx, g + 1, jz, fm::JUNK);
        }
    }
    for (k, col) in [0x8a2a20, 0x2a3a5a, 0x3a3a3a].into_iter().enumerate() {
        let mut b = prop(PropKind::Bike, f64::from(x) + 3.0 + k as f64 * 1.6, g, f64::from(z + 6), true, Some(col));
        b.yaw = 0.4 * k as f64;
        p.props.push(b);
    }
    p.props.push(prop(PropKind::Fire, f64::from(x) + 10.5, g, f64::from(z) + 5.5, false, None));
    signboard(p, x + 10, z + 1, g, 0.0, "ratti", false);
    (f64::from(x + 6), f64::from(z) + 5.5)
}

/// The deserters' checkpoint across the main road: sandbag walls either side, a striped barrier, a bunker, the toll.
fn build_checkpoint(p: &mut Plot, rm: &[[i32; 2]]) -> Option<SettlePlace> {
    let i = (rm.len() as f64 * 0.38).floor() as usize;
    let (a, b) = (rm[i], rm[(i + 4).min(rm.len() - 1)]);
    let (dx, dz) = (f64::from(b[0] - a[0]), f64::from(b[1] - a[1]));
    let l = dx.hypot(dz).max(1e-9);
    let (px, pz) = (-dz / l, dx / l);
    let (ax, az) = (f64::from(a[0]), f64::from(a[1]));
    let off = p.cfg.road_half_width.round() + 4.0;
    for side in [1.0, -1.0] {
        for s in 0..5 {
            for t in -1..=1 {
                let (x, z) = (
                    jround(ax + px * side * (off + f64::from(s)) + dx / l * f64::from(t)),
                    jround(az + pz * side * (off + f64::from(s)) + dz / l * f64::from(t)),
                );
                if !p.in_map(x, z) || p.road[p.idx(x, z)] != 0 {
                    continue;
                }
                let h = p.col_top(x, z);
                p.put(x, h, z, fm::BAG);
                if t == 0 {
                    p.put(x, h + 1, z, if s == 0 { fm::STRIPE } else { fm::BAG });
                }
            }
        }
    }
    // the bunker on one side
    let (bx, bz) = (jround(ax + px * (off + 7.0)), jround(az + pz * (off + 7.0)));
    if p.in_map(bx - 3, bz - 3) && p.in_map(bx + 3, bz + 3) && p.in_lot(bx - 3, bz - 3, 6, 6) && p.area_ok(bx - 2, bz - 2, 4, 4, 0, 3, 1) {
        let g = p.area_g(bx - 2, bz - 2, 4, 4);
        p.level_ground(bx - 2, bz - 2, 4, 4, g, 0);
        let o = House { name: "posto di blocco", wall: fm::CONC, roof: Roof::Flat, roof_t: Some(fm::CONC), face: [-px, -pz], ..Default::default() };
        house::build(p, bx - 2, bz - 2, 4, 4, g, &o);
    }
    // the barrier pole across the road (a prop: it lifts once the toll is paid), the toll sign beside it
    let g = p.col_top(a[0], a[1]);
    let mut bar = Prop::new(PropKind::Barrier, ax + 0.5, f64::from(g), az + 0.5);
    bar.yaw = (-pz).atan2(px);
    bar.anchor = [a[0], -1, a[1]];
    p.props.push(bar);
    let (sx, sz) = (jround(ax + px * (off + 1.0) - dx / l * 3.0), jround(az + pz * (off + 1.0) - dz / l * 3.0));
    let mut sign = Prop::new(PropKind::Sign, f64::from(sx) + 0.5, f64::from(p.col_top(sx, sz)) + 2.2, f64::from(sz) + 0.5);
    sign.yaw = (-dx).atan2(-dz);
    sign.anchor = [sx, -1, sz];
    sign.sign = Some(Sign { tex: "toll", w: 2.8, h: 1.1 });
    p.props.push(sign);
    Some(SettlePlace { at: tenths(ax + 0.5 + px * (off - 1.0), az + 0.5 + pz * (off - 1.0)), barrier: Some(tenths(ax + 0.5, az + 0.5)), perch: None })
}
