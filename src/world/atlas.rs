//! The atlas of the tactical schemes (design/piano-generatore-mappe.md section 6, design/regole-mappe.md R10): one
//! board per seed with the scheme drawn from above (routes, zones, covers, links, points of interest, the Horde's
//! posts with what they see, hills, water and crossings), the heat map of the distance to cover, and the card of the
//! measures, green or red; beside it the ground under the scheme (step G2: height tint, shading, a contour every
//! metre, roads, water) and the ground's card. One HTML page, for the director to judge without playing every seed.

use std::fmt::Write as _;

use bevy::math::Vec2;

use super::ground_plan;
use super::scheme::{Crossing, Grid, PoiKind, Purpose, RouteKind, Scheme, SchemeCfg, WaterKind, ZoneKind, measure};

/// Pixels per metre on a board.
const PX: f32 = 1.6;

/// Draws the schemes of `count` seeds from `seed` into `<dir>/atlante.html`. How many passed every measure.
pub fn write(dir: &std::path::Path, c: &SchemeCfg, seed: u64, count: u32) -> std::io::Result<u32> {
    std::fs::create_dir_all(dir)?;
    let mut boards = String::new();
    let mut passed = 0;
    for k in 0..u64::from(count) {
        let (s, ok) = match ground_plan::stage_pair(c, seed + k) {
            Ok((s, _)) => (s, true),
            Err((s, _, _)) => (s, false),
        };
        passed += u32::from(ok);
        boards.push_str(&board(c, &s));
    }
    let html = format!(
        "<!doctype html><html lang=it><head><meta charset=utf-8><title>Atlante degli schemi: {name}</title><style>{CSS}</style></head><body>\
         <h1>Atlante degli schemi tattici — {name}</h1>\
         <p class=sub>Passi G1 e G2 (design/regole-mappe.md R1-R4). Semi {a}-{b}: {passed} su {count} passano tutte le misure, \
         dello schema e del terreno. L'ingresso è in basso, l'uscita in alto. Accanto a ogni schema il terreno: \
         tinta per quota (verde in basso, ocra in alto), luce da nord-ovest, una curva ogni metro, strade grigie, \
         borghi spianati beige, acqua azzurra.</p>{LEGEND}<div class=boards>{boards}</div></body></html>",
        name = c.name,
        a = seed,
        b = seed + u64::from(count) - 1,
    );
    std::fs::write(dir.join("atlante.html"), html)?;
    Ok(passed)
}

/// One board: the drawing and the card.
fn board(c: &SchemeCfg, s: &Scheme) -> String {
    let ground = match ground_plan::generate(&c.relief, s) {
        Ok(g) => g,
        Err((g, _)) => g,
    };
    let gcard = ground_plan::measure(&c.relief, s, &ground);
    let mut card = measure(c, s);
    let ok = card.iter().chain(&gcard).all(|k| k.ok);
    let mut rows = String::new();
    let split = card.len();
    card.extend(gcard);
    for (n, k) in card.iter().enumerate() {
        if n == 0 {
            rows.push_str("<tr><th colspan=3>Schema (R1-R2)</th></tr>");
        } else if n == split {
            rows.push_str("<tr><th colspan=3>Terreno (R3-R4)</th></tr>");
        }
        let _ = write!(rows, "<tr class={}><td>{}</td><td>{}</td><td>{}</td></tr>", if k.ok { "ok" } else { "ko" }, esc(k.name), esc(&k.value), esc(&k.limit));
    }
    let (pw, ph, rgb) = ground_plan::picture(&ground, 2.0);
    let img = format!(
        "<img class=relief width='{:.0}' height='{:.0}' alt='terreno' src='data:image/png;base64,{}'>",
        s.w * PX,
        s.l * PX,
        ground_plan::base64(&ground_plan::png(pw, ph, &rgb))
    );
    format!(
        "<section class=board><h2>Seme {} <span class={}>{}</span></h2><p class=sub>{} × {} m, {} vie, bozza {}</p><div class=row>{}<table>{}</table></div></section>",
        s.seed,
        if ok { "ok" } else { "ko" },
        if ok { "passa" } else { "non passa" },
        s.w,
        s.l,
        s.routes.len(),
        s.tries,
        svg(c, s) + &img,
        rows
    )
}

/// The scheme drawn from above, the entry at the bottom.
fn svg(c: &SchemeCfg, s: &Scheme) -> String {
    let (w, h) = (s.w * PX, s.l * PX);
    let p = |v: Vec2| format!("{:.1},{:.1}", v.x * PX, (s.l - v.y) * PX);
    let line = |pts: &[Vec2]| pts.iter().map(|v| p(*v)).collect::<Vec<_>>().join(" ");
    let mut o = String::new();
    let _ = write!(o, "<svg viewBox='0 0 {w:.0} {h:.0}' width='{w:.0}' height='{h:.0}'><rect width='100%' height='100%' fill='#e9e4cf'/>");
    // the heat map of the distance to cover, 8 m squares
    let g = Grid::of(s);
    let d = g.cover_distance();
    let step = 4;
    for y in (0..g.ny).step_by(step) {
        for x in (0..g.nx).step_by(step) {
            let v = d[y * g.nx + x];
            let col = if v <= 8.0 {
                continue;
            } else if v <= 20.0 {
                "#d8d27a"
            } else if v <= 40.0 {
                "#e3a35a"
            } else {
                "#d9644c"
            };
            let (cx, cy) = (x as f32 * g.cell, y as f32 * g.cell);
            let _ = write!(o, "<rect x='{:.1}' y='{:.1}' width='{:.1}' height='{:.1}' fill='{col}' opacity='0.28'/>", cx * PX, (s.l - cy - g.cell * step as f32) * PX, g.cell * step as f32 * PX, g.cell * step as f32 * PX);
        }
    }
    // the hills: two soft contour rings
    for hl in &s.hills {
        let (cx, cy) = (hl.at.x * PX, (s.l - hl.at.y) * PX);
        let _ = write!(o, "<circle cx='{cx:.1}' cy='{cy:.1}' r='{:.1}' fill='#b89a6a' opacity='0.35' stroke='#8a6a3a' stroke-width='1'/>", hl.r * PX);
        let _ = write!(o, "<circle cx='{cx:.1}' cy='{cy:.1}' r='{:.1}' fill='none' stroke='#8a6a3a' stroke-width='1'/>", hl.r * 0.5 * PX);
        let tag = match hl.purpose {
            Purpose::Crossroad => "incrocio",
            Purpose::Open => "zona aperta",
            Purpose::Poi(_) => "campo",
        };
        let _ = write!(o, "<text x='{cx:.1}' y='{:.1}' class=t>altura {:.1} m ({tag})</text>", cy - hl.r * PX - 3.0, hl.h);
    }
    // the zones along the routes
    for ro in &s.routes {
        for z in &ro.zones {
            let col = zone_col(z.kind);
            if z.kind == ZoneKind::Borgo {
                let (a, b) = (ro.at(z.s.0), ro.at(z.s.1));
                let (m, dv) = (ro.at((z.s.0 + z.s.1) * 0.5), (b - a).normalize_or(Vec2::Y));
                let (hl, hw) = ((z.s.1 - z.s.0) * 0.5, z.half);
                let n = dv.perp();
                let q = [m - dv * hl - n * hw, m + dv * hl - n * hw, m + dv * hl + n * hw, m - dv * hl + n * hw];
                let _ = write!(o, "<polygon points='{}' fill='{col}' opacity='0.85' stroke='#5a4a3a' stroke-width='1.5'/>", line(&q));
                // the blocks: a grid of 24 m
                let cols = ((hl * 2.0) / 24.0).floor().max(1.0) as i32;
                for k in 1..cols {
                    let t = -hl + 24.0 * k as f32;
                    let _ = write!(o, "<polyline points='{}' stroke='#e9e4cf' stroke-width='2' fill='none'/>", line(&[m + dv * t - n * hw, m + dv * t + n * hw]));
                }
            } else {
                let pts: Vec<Vec2> = (0..=((z.s.1 - z.s.0) / ro.step) as usize).map(|k| ro.at(z.s.0 + k as f32 * ro.step)).collect();
                let op = if z.kind.dense() { 0.75 } else { 0.45 };
                let _ = write!(o, "<polyline points='{}' stroke='{col}' stroke-width='{:.1}' stroke-linecap='round' stroke-linejoin='round' fill='none' opacity='{op}'/>", line(&pts), z.half * 2.0 * PX);
            }
        }
    }
    // the water and the crossings
    if let Some(wt) = &s.water {
        let col = if wt.kind == WaterKind::Canale { "#3d6f9e" } else { "#5d93c4" };
        let _ = write!(o, "<polyline points='{}' stroke='{col}' stroke-width='{:.1}' fill='none' stroke-linejoin='round'/>", line(&wt.pts), wt.width.max(2.0) * PX);
        // Rv4: the island's chute, thinner; the oxbows, still water; the flood plain's edges, dotted
        if let Some((pts, _)) = &wt.branch {
            let _ = write!(o, "<polyline points='{}' stroke='{col}' stroke-width='{:.1}' fill='none' stroke-linejoin='round'/>", line(pts), (wt.width * 0.6).max(2.0) * PX);
        }
        for (pts, _) in &wt.lakes {
            let _ = write!(o, "<polyline points='{}' stroke='#7fb0d8' stroke-width='{:.1}' fill='none' stroke-linejoin='round'/>", line(pts), (wt.width * 0.8).max(2.0) * PX);
        }
        if wt.kind != WaterKind::Canale && wt.axis.len() > 2 {
            for side in [-1.0f32, 1.0] {
                let edge: Vec<Vec2> = (0..wt.axis.len())
                    .map(|k| {
                        let (a, b) = (wt.axis[k.saturating_sub(1)], wt.axis[(k + 1).min(wt.axis.len() - 1)]);
                        wt.axis[k] + (b - a).normalize_or(Vec2::X).perp() * side * wt.plain[k]
                    })
                    .collect();
                let _ = write!(o, "<polyline points='{}' stroke='#5d93c4' stroke-width='1.5' fill='none' stroke-dasharray='2 4'/>", line(&edge));
            }
        }
        for (ri, at, sp, how) in &wt.crossings {
            let dv = s.routes[*ri].dir(*sp);
            match how {
                Crossing::Ponte => {
                    let span = wt.width + 6.0;
                    let _ = write!(o, "<polyline points='{}' stroke='#3a3a3a' stroke-width='{:.1}' fill='none'/>", line(&[*at - dv * span * 0.5, *at + dv * span * 0.5]), 9.0 * PX);
                    let _ = write!(o, "<text x='{:.1}' y='{:.1}' class=t>ponte</text>", at.x * PX + 8.0, (s.l - at.y) * PX - 6.0);
                }
                Crossing::Guado => {
                    let _ = write!(o, "<circle cx='{:.1}' cy='{:.1}' r='{:.1}' fill='none' stroke='#2b4f73' stroke-width='2' stroke-dasharray='4 3'/>", at.x * PX, (s.l - at.y) * PX, 8.0 * PX);
                    let _ = write!(o, "<text x='{:.1}' y='{:.1}' class=t>guado</text>", at.x * PX + 14.0, (s.l - at.y) * PX - 6.0);
                }
            }
        }
    }
    // what the Horde's posts see, 150 m round, stopped by dense zones and hedges
    for post in &s.posts {
        let mut fan = Vec::new();
        for k in 0..72 {
            let a = k as f32 * std::f32::consts::TAU / 72.0;
            let dir = Vec2::new(a.cos(), a.sin());
            let mut reach = 150.0;
            let mut t = 8.0;
            while t <= 150.0 {
                if !g.sees(post.at, post.at + dir * t, 6.0) {
                    reach = t;
                    break;
                }
                t += 2.0;
            }
            fan.push(post.at + dir * reach);
        }
        let _ = write!(o, "<polygon points='{}' fill='#c0392b' opacity='0.10'/>", line(&fan));
    }
    // Rv3: the escarpments (raised side hatched) and ridges, their passages left open
    for sc in &s.scarps {
        let col = if sc.band.is_some() { "#6b4f2a" } else { "#8a5a2a" };
        let _ = write!(o, "<polyline points='{}' stroke='{col}' stroke-width='3' fill='none' stroke-dasharray='10 3'/>", line(&sc.pts));
        if let Some(p) = sc.pts.get(sc.pts.len() / 2) {
            let what = if sc.band.is_some() { "crinale" } else { "scarpata" };
            let _ = write!(o, "<text x='{:.1}' y='{:.1}' class=t>{what} {:.1} m</text>", p.x * PX + 6.0, (s.l - p.y) * PX - 6.0, sc.h);
        }
    }
    // the routes, the links, the spurs, the hedges, the lone covers
    for t in s.traverses.iter().map(|t| &t.pts).chain(s.spurs.iter()) {
        let _ = write!(o, "<polyline points='{}' stroke='#7a7a7a' stroke-width='3' fill='none' stroke-dasharray='6 4'/>", line(t));
    }
    for ro in &s.routes {
        let (col, wd, dash) = match ro.kind {
            RouteKind::Strada => ("#2f2f2f", 8.0, ""),
            RouteKind::Borgo => ("#6d6d6d", 5.5, ""),
            RouteKind::Bosco => ("#7a5230", 3.5, " stroke-dasharray='7 4'"),
        };
        let _ = write!(o, "<polyline points='{}' stroke='{col}' stroke-width='{:.1}' fill='none'{dash}/>", line(&ro.pts), wd * PX * 0.5);
        let mid = ro.at(ro.len() * 0.18);
        let _ = write!(o, "<text x='{:.1}' y='{:.1}' class=r>{}</text>", mid.x * PX + 6.0, (s.l - mid.y) * PX, ro.kind.name());
        for q in &ro.screens {
            let _ = write!(o, "<polyline points='{}' stroke='#3f6b2a' stroke-width='4' fill='none' stroke-dasharray='3 2'/>", line(&[q.a, q.b]));
        }
        for cv in &ro.covers {
            let _ = write!(o, "<circle cx='{:.1}' cy='{:.1}' r='3.5' fill='#4b5d2a'><title>{}</title></circle>", cv.at.x * PX, (s.l - cv.at.y) * PX, cv.kind);
        }
    }
    // the points of interest and their accesses
    for poi in &s.pois {
        for a in &poi.access {
            let _ = write!(o, "<polyline points='{}' stroke='#1f4e79' stroke-width='1.5' fill='none' stroke-dasharray='2 3'/>", line(&[a[0], a[1]]));
        }
        let (x, y) = (poi.at.x * PX, (s.l - poi.at.y) * PX);
        let (shape, col) = match poi.kind {
            PoiKind::Deposito => (format!("<rect x='{:.1}' y='{:.1}' width='14' height='14'", x - 7.0, y - 7.0), "#2e6fb0"),
            PoiKind::Relitto => (format!("<polygon points='{:.1},{:.1} {:.1},{:.1} {:.1},{:.1}'", x, y - 9.0, x - 8.0, y + 6.0, x + 8.0, y + 6.0), "#d98a1f"),
            PoiKind::Campo => (format!("<polygon points='{:.1},{:.1} {:.1},{:.1} {:.1},{:.1} {:.1},{:.1}'", x, y - 10.0, x + 9.0, y, x, y + 10.0, x - 9.0, y), "#b0302a"),
        };
        let _ = write!(o, "{shape} fill='{col}' stroke='#fff' stroke-width='1.5'/><text x='{:.1}' y='{:.1}' class=p>{}</text>", x + 11.0, y + 4.0, poi.kind.name());
    }
    // the Horde's posts
    for post in &s.posts {
        let (x, y) = (post.at.x * PX, (s.l - post.at.y) * PX);
        let _ = write!(o, "<polygon points='{:.1},{:.1} {:.1},{:.1} {:.1},{:.1}' fill='#7b1d16' stroke='#fff' stroke-width='1.5'/>", x, y + 9.0, x - 8.0, y - 6.0, x + 8.0, y - 6.0);
    }
    // the entry and the exit
    let gw = c.shape.gate_m * PX;
    let _ = write!(o, "<rect x='{:.1}' y='{:.1}' width='{gw:.1}' height='8' fill='#1e8449'/><text x='{:.1}' y='{:.1}' class=g>INGRESSO</text>", s.gate_in * PX - gw * 0.5, h - 8.0, s.gate_in * PX - gw * 0.5, h - 12.0);
    let _ = write!(o, "<rect x='{:.1}' y='0' width='{gw:.1}' height='8' fill='#1e8449'/><text x='{:.1}' y='22' class=g>USCITA</text>", s.gate_out * PX - gw * 0.5, s.gate_out * PX - gw * 0.5);
    o.push_str("</svg>");
    o
}

fn zone_col(k: ZoneKind) -> &'static str {
    match k {
        ZoneKind::Borgo => "#a3927c",
        ZoneKind::Fattoria => "#c79a55",
        ZoneKind::Bosco => "#4f7a3a",
        ZoneKind::Frutteto => "#86a35a",
        ZoneKind::Campi => "#ead68c",
        ZoneKind::Prati => "#b9d48d",
        ZoneKind::BordoStrada => "#cfc8b4",
    }
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

const CSS: &str = "body{font:14px system-ui,sans-serif;background:#f6f3ea;color:#222;margin:20px}h1{font-size:22px;margin:0 0 4px}\
h2{font-size:17px;margin:0 0 2px}.sub{color:#666;margin:0 0 10px}.boards{display:flex;flex-direction:column;gap:28px}\
.board{background:#fff;border:1px solid #ddd;border-radius:8px;padding:14px}.row{display:flex;gap:18px;align-items:flex-start;flex-wrap:wrap}\
img.relief{border:1px solid #ccc}th{text-align:left;padding:8px 6px 2px;font-size:13px}table{border-collapse:collapse;font-size:13px;max-width:560px}td{border-bottom:1px solid #eee;padding:4px 6px;vertical-align:top}\
tr.ok td:first-child{border-left:4px solid #2e8b57}tr.ko td:first-child{border-left:4px solid #c0392b}tr.ko{background:#fdecea}\
span.ok{color:#2e8b57}span.ko{color:#c0392b}.t{font-size:10px;fill:#5a4a3a}.r{font-size:13px;font-weight:700;fill:#222;paint-order:stroke;stroke:#fff;stroke-width:3px}\
.p{font-size:11px;font-weight:600;fill:#222;paint-order:stroke;stroke:#fff;stroke-width:3px}.g{font-size:11px;font-weight:700;fill:#1e8449}\
.legend{display:flex;flex-wrap:wrap;gap:6px 16px;font-size:12px;margin:0 0 16px}.legend i{display:inline-block;width:14px;height:10px;margin-right:5px;vertical-align:middle;border-radius:2px}";

const LEGEND: &str = "<div class=legend>\
<span><i style='background:#2f2f2f'></i>via Strada (strada principale)</span><span><i style='background:#6d6d6d'></i>via Borgo (secondaria)</span>\
<span><i style='background:#7a5230'></i>via Bosco (pista)</span><span><i style='background:#7a7a7a'></i>traversa</span>\
<span><i style='background:#a3927c'></i>borgo</span><span><i style='background:#c79a55'></i>fattoria</span><span><i style='background:#4f7a3a'></i>bosco</span>\
<span><i style='background:#86a35a'></i>frutteto</span><span><i style='background:#ead68c'></i>campi</span><span><i style='background:#b9d48d'></i>prati</span>\
<span><i style='background:#cfc8b4'></i>bordo strada</span><span><i style='background:#3f6b2a'></i>siepe alta o filare</span><span><i style='background:#4b5d2a;border-radius:7px'></i>riparo isolato</span>\
<span><i style='background:#2e6fb0'></i>deposito</span><span><i style='background:#d98a1f'></i>relitto</span><span><i style='background:#b0302a'></i>campo nemico</span>\
<span><i style='background:#7b1d16'></i>posizione dell'Orda, in rosso chiaro quello che vede</span><span><i style='background:#5d93c4'></i>acqua</span>\
<span><i style='background:#d8d27a'></i><i style='background:#e3a35a'></i><i style='background:#d9644c'></i>riparo a più di 8, 20, 40 m</span></div>";
