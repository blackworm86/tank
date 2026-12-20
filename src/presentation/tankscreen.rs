//! The tank screen (porting phase 5, sub-phase c): js/systems/tankscreen.js at commit 35266ce, iteration 72. The
//! command vehicle from above with its 9 standard systems around it, the main weapon and its rounds on the left, the
//! advanced slots on the right and a detail card for whatever the mouse is on. In the field (K) the game waits and the
//! screen only shows; in the workshop it is the "Mezzo" tab, where the same screen buys and mounts.
//!
//! The JS turns the vehicle in 3D in the middle (js/systems/showcase.js); the port draws the hull from above, with
//! each system's box tied to its part, until the showcase comes with the models.

use bevy::prelude::*;

use super::{
    hud::{gear_icon, part_icon},
    interface::{Pick, Screen, UiState},
    paint::{Align, ButtonOpts, Paint, hc, hex, rgba},
};
use crate::{
    config::GameConfig,
    content::{data::Content, shells::ShellDef},
    systems::{
        combat::Battle,
        gunnery::Gun,
        loadout::{self, Base, Catalog, Loadout, Scrap, TankStats},
    },
};

/// Which side of the hull drawing each standard system's box sits on (`STD_LEFT`, `STD_RIGHT`).
pub const STD_LEFT: [&str; 5] = ["turret", "stab", "gun", "coax", "radio"];
/// See [`STD_LEFT`].
pub const STD_RIGHT: [&str; 4] = ["armor", "engine", "tracks", "bay"];

/// What the panel reads and, live, changes.
pub struct PanelCtx<'a> {
    /// The catalogue and the loadout.
    pub cat: &'a Catalog,
    /// See `cat`.
    pub lo: &'a mut Loadout,
    /// The factory vehicle.
    pub base: Base,
    /// The scrap.
    pub scrap: &'a mut i32,
    /// The gun's rounds by kind and the kind loaded.
    pub ammo: &'a mut [u32],
    /// See `ammo`.
    pub loaded: usize,
    /// The rounds' definitions (`[[shell]]` order) and their descriptions.
    pub shells: &'a [ShellDef],
    /// See `shells`.
    pub content: Option<&'a Content>,
    /// The tank's integrity now and at most.
    pub hp: Option<(f32, f32)>,
    /// The screens' state.
    pub ui: &'a mut UiState,
    /// The workshop (buttons buy and mount), or the field (it only shows).
    pub live: bool,
    /// This garage's stock: two advanced systems the player lacks.
    pub stock: Vec<String>,
    /// The charge model (production/piano-armi.md C2) and the integrity of dirt, brick and concrete: the holes a Colpo
    /// digs, in its card.
    pub charge: (&'a crate::world::damage::DamageCfg, [f32; 3]),
}

/// A Colpo's charge from the gun mounted and the holes it digs in dirt, brick and concrete (piano-armi.md C2).
fn colpo_line(c: &PanelCtx, sh: &ShellDef) -> String {
    let (d, hp) = c.charge;
    let kg = sh.kg(c.lo.stats(&c.base, c.cat).live.calibre, d.charge_shell_k);
    let r = |h: f32| crate::world::damage::hole_r_m(d, kg, h);
    format!("Carica {kg:.2} kg · foro: terra {:.1} m, mattoni {:.1}, cemento {:.1}", r(hp[0]), r(hp[1]), r(hp[2]))
}

/// The rows of [label, now, next] for standard system `id` (`stdPreview`; next `None` at the top level).
pub fn std_preview(c: &PanelCtx, id: &str) -> Vec<(String, String, Option<String>)> {
    let rows = |s: &TankStats| -> Vec<(&'static str, String)> {
        let l = &s.live;
        match id {
            "turret" => vec![("Brandeggio", format!("{:.0}°/s", l.turret))],
            "stab" => vec![("Dispersione in moto", format!("x{:.2}", s.move_spread)), ("Tempo di mira", format!("x{:.2}", s.aim))],
            "gun" => vec![("Ricarica", format!("{:.2} s", l.reload)), ("Danno", format!("{:.0}", l.damage)), ("Dispersione", format!("x{:.2}", s.fire_spread))],
            "coax" => vec![("Calore sopportato", format!("x{:.2}", s.mg_heat)), ("Cadenza", format!("x{:.2}", c.base.coax_rate / l.coax_rate.max(1e-4)))],
            "armor" => vec![("Danni frontali", format!("-{:.0}%", (1.0 - l.armor[0] / c.base.armor[0].max(1e-4)) * 100.0)), ("Integrità", format!("{:.0}", l.hp))],
            "engine" => vec![("Velocità", format!("{:.1} m/s", l.speed)), ("Accelerazione", format!("{:.1}", l.accel))],
            "tracks" => vec![("Rotazione", format!("{:.0}°/s", l.turn)), ("Sale gradini fino a", format!("{:.2} m", l.climb))],
            "bay" => vec![("Posti a bordo", s.seats.to_string())],
            "radio" => vec![("Raggio radio", format!("{:.0} m", l.radio))],
            _ => Vec::new(),
        }
    };
    let now = rows(&c.lo.stats(&c.base, c.cat));
    let next = (c.lo.lvl(id) < c.cat.max_level).then(|| {
        let mut l2 = c.lo.clone();
        if let Some(i) = loadout::STD_IDS.iter().position(|s| *s == id) {
            l2.lv[i] += 1;
        }
        rows(&l2.stats(&c.base, c.cat))
    });
    now.into_iter().enumerate().map(|(i, (k, a))| (k.to_string(), a, next.as_ref().map(|n| n[i].1.clone()))).collect()
}

/// The hover zones: the detail card shows the zone under the mouse (`tsZone`).
fn zone(p: &Paint, hot: &mut Option<String>, x: f32, y: f32, w: f32, h: f32, item: &str) -> bool {
    if p.hover(x, y, w, h) {
        *hot = Some(item.to_string());
    }
    hot.as_deref() == Some(item)
}

/// `drawTankPanel`: the screen's content between x0 and x0 + w, from cy down to bottom.
pub fn draw_tank_panel(p: &mut Paint, c: &mut PanelCtx, x0: f32, w: f32, cy: f32, bottom: f32) {
    let mut hot = None;
    let l = (x0 + 24.0, 226.0);
    let r = (x0 + w - 24.0 - 226.0, 226.0);
    let cc = (l.0 + l.1 + 20.0, r.0 - 20.0 - (l.0 + l.1 + 20.0));
    let det_h = 122.0;
    let main_b = bottom - det_h - 10.0;
    draw_weapon_col(p, c, &mut hot, l, cy, main_b);
    draw_sys_col(p, c, &mut hot, r, cy);
    if c.live && c.ui.pick.is_some() {
        draw_pick(p, c, &mut hot, cc, cy, main_b);
    } else {
        draw_hull_col(p, c, &mut hot, cc, cy, main_b);
    }
    draw_detail(p, c, hot.as_deref(), x0 + 24.0, bottom - det_h, w - 48.0, det_h);
    c.ui.hot = hot;
}

/// The rack's size and fill now.
fn racks(c: &PanelCtx) -> (u32, u32) {
    (c.lo.stats(&c.base, c.cat).live.ammo, c.ammo.iter().sum())
}

/// Spends the scrap (or nothing in the sandbox) on one operation and returns its line.
fn spend(c: &mut PanelCtx, f: impl FnOnce(&mut PanelCtx, &mut i32) -> Result<String, String>) -> String {
    let free = c.ui.sandbox;
    let mut s = if free { i32::MAX / 2 } else { *c.scrap };
    let r = f(c, &mut s);
    if !free {
        *c.scrap = s;
    }
    r.unwrap_or_else(|e| e)
}

/// Left: the main weapon and its rounds.
fn draw_weapon_col(p: &mut Paint, c: &mut PanelCtx, hot: &mut Option<String>, l: (f32, f32), cy: f32, main_b: f32) {
    let (lx, lw) = l;
    let Some(w0) = c.cat.weapon(&c.lo.weapon).cloned() else { return };
    p.text("Arma principale", lx, cy + 8.0, 16.0, hex("#ffd9a0"), Align::Left);
    let wy = cy + 22.0;
    let desc: Vec<String> = Paint::wrap(&w0.desc, lw - 20.0, 13.0).into_iter().take(3).collect();
    let wh = 34.0 + desc.len() as f32 * 16.0;
    let on = zone(p, hot, lx, wy, lw, wh, &format!("w:{}", w0.id));
    p.rrect(lx, wy, lw, wh, 5.0, Some(if on { rgba(120, 70, 40, 0.45) } else { rgba(0, 0, 0, 0.3) }), Some(hex("#8a6a40")));
    part_icon(p, "cannon", lx + 18.0, wy + 16.0, 20.0);
    p.text(w0.name.clone(), lx + 34.0, wy + 16.0, 15.0, hc::TEXT, Align::Left);
    for (k, d) in desc.iter().enumerate() {
        p.text(d.clone(), lx + 10.0, wy + 38.0 + k as f32 * 16.0, 13.0, hc::DIM, Align::Left);
    }
    let mut y = wy + wh + 8.0;
    if c.live {
        let open = c.ui.pick == Some(Pick::Weapon);
        if p.button(lx, y, lw, 26.0, if open { "Chiudi la scelta" } else { "Cambia arma" }, ButtonOpts::size(14.0).active(open)) {
            c.ui.pick = if open { None } else { Some(Pick::Weapon) };
        }
        y += 34.0;
    }
    let (am, tot) = racks(c);
    p.text("Colpi", lx, y + 8.0, 16.0, hex("#ffd9a0"), Align::Left);
    if am == 0 {
        p.text("Questa arma non usa colpi contati.", lx, y + 30.0, 13.0, hc::DIM, Align::Left);
        return;
    }
    // the director's trial (no round limit): the kinds it loads, nothing to count or buy
    let counted = c.cat.counted;
    if counted {
        p.text(format!("{tot} / {am}"), lx + lw, y + 8.0, 14.0, hex("#ffe08a"), Align::Right);
        p.bar(lx, y + 18.0, lw, 6.0, tot as f32 / am as f32, hex("#ffe08a"), None);
    } else {
        p.text("senza limite, a ricarica", lx + lw, y + 8.0, 13.0, hc::DIM, Align::Right);
    }
    y += 30.0;
    let room = am.saturating_sub(tot);
    let n = c.shells.len().max(1);
    let rh = 46f32.min(((main_b - y) / n as f32).floor());
    let ids: Vec<String> = c.shells.iter().map(|s| s.id.clone()).collect();
    for k in 0..c.shells.len() {
        let sh = c.shells[k].clone();
        let yy = y + k as f32 * rh;
        let cost = c.cat.round_cost(&sh.id);
        let loaded = c.loaded == k;
        let h2 = zone(p, hot, lx, yy, lw, rh - 4.0, &format!("s:{k}"));
        p.rrect(lx, yy, lw, rh - 4.0, 4.0, Some(if loaded { rgba(255, 224, 138, 0.12) } else if h2 { rgba(120, 70, 40, 0.4) } else { rgba(0, 0, 0, 0.3) }), Some(if loaded { hex("#ffe08a") } else { hex("#5a4030") }));
        // the same two letters as the round's box in the game (round_tag: AP, HE, FR, IN), then its name
        p.text(format!("{}  {}", super::hud::round_tag(c.shells, k), sh.name), lx + 10.0, yy + 12.0, 14.0, hc::TEXT, Align::Left);
        if counted {
            p.text(c.ammo.get(k).copied().unwrap_or(0).to_string(), lx + lw - 10.0, yy + 12.0, 15.0, hex("#ffe08a"), Align::Right);
        }
        if c.live && counted {
            let off = (room == 0 || *c.scrap < cost) && !c.ui.sandbox;
            let n5 = room.min(5);
            for (bx, bw, label, n) in [(lx + 8.0, 96.0, format!("+5 ({})", n5 as i32 * cost), 5), (lx + 110.0, lw - 118.0, format!("Riempi ({})", room as i32 * cost), 0)] {
                if p.button(bx, yy + 22.0, bw, 18.0, &label, ButtonOpts::size(13.0).off(off)) {
                    let id_refs: Vec<&str> = ids.iter().map(String::as_str).collect();
                    c.ui.msg = spend(c, |c, s| loadout::buy_ammo(c.cat, &id_refs, c.ammo, am, k, n, s));
                }
            }
        } else {
            // cut to the box (it ran under the next column), the whole line in Dettagli under the mouse
            let mut line = colpo_line(c, &sh);
            let room = lw - 20.0;
            if Paint::measure(&line, 13.0, false) > room {
                while !line.is_empty() && Paint::measure(&format!("{line}…"), 13.0, false) > room {
                    line.pop();
                }
                line = format!("{}…", line.trim_end_matches([' ', ',', '·']));
            }
            p.text(line, lx + 10.0, yy + 30.0, 13.0, hc::DIM, Align::Left);
        }
    }
}

/// The hull from above in the middle box, and where each standard system sits on it.
fn draw_hull_from_above(p: &mut Paint, x: f32, y: f32, w: f32, h: f32) -> Vec<(&'static str, Vec2)> {
    let (cx, cy) = (x + w / 2.0, y + h / 2.0);
    let s = (w / 120.0).min(h / 230.0).max(0.4);
    let r = |p: &mut Paint, x0: f32, y0: f32, ww: f32, hh: f32, col: Color| p.fill_rect(cx + x0 * s, cy + y0 * s, ww * s, hh * s, col);
    p.rrect(x, y, w, h, 6.0, Some(rgba(0, 0, 0, 0.25)), Some(rgba(90, 64, 48, 0.6)));
    r(p, -48.0, -86.0, 14.0, 172.0, hex("#3a3430"));
    r(p, 34.0, -86.0, 14.0, 172.0, hex("#3a3430"));
    for i in 0..11 {
        let yy = -84.0 + i as f32 * 15.6;
        r(p, -48.0, yy, 14.0, 3.0, hex("#5a5248"));
        r(p, 34.0, yy, 14.0, 3.0, hex("#5a5248"));
    }
    r(p, -34.0, -80.0, 68.0, 160.0, hex("#5f6a3e"));
    r(p, -34.0, -84.0, 68.0, 8.0, hex("#7d8758"));
    r(p, -26.0, 40.0, 52.0, 32.0, hex("#4a5230"));
    for i in 0..5 {
        r(p, -22.0 + i as f32 * 10.0, 44.0, 4.0, 24.0, hex("#3a4026"));
    }
    p.circle(cx, cy - 10.0 * s, 26.0 * s, Some(hex("#6f7f47")), Some((hex("#4a5530"), 2.0)));
    r(p, -4.0, -112.0, 8.0, 80.0, hex("#7a8650"));
    r(p, 10.0, -50.0, 4.0, 22.0, hex("#55603a"));
    r(p, 22.0, 54.0, 2.0, 40.0, hex("#cfc2a0"));
    r(p, -20.0, -8.0, 14.0, 26.0, hex("#55603a"));
    let at = |dx: f32, dy: f32| Vec2::new(cx + dx * s, cy + dy * s);
    vec![
        ("turret", at(-18.0, -22.0)),
        ("stab", at(-12.0, 0.0)),
        ("gun", at(0.0, -104.0)),
        ("coax", at(12.0, -44.0)),
        ("radio", at(23.0, 70.0)),
        ("armor", at(20.0, -80.0)),
        ("engine", at(14.0, 56.0)),
        ("tracks", at(41.0, 0.0)),
        ("bay", at(-13.0, 5.0)),
    ]
}

/// Middle: the vehicle with the 9 standard systems around it.
fn draw_hull_col(p: &mut Paint, c: &mut PanelCtx, hot: &mut Option<String>, cc: (f32, f32), cy: f32, main_b: f32) {
    let (cx, cw) = cc;
    let max = c.cat.max_level;
    p.text(format!("Sistemi standard · {max} livelli"), cx + cw / 2.0, cy + 8.0, 16.0, hex("#ffd9a0"), Align::Center);
    let bw = 150.0;
    let top = cy + 22.0;
    let n = STD_LEFT.len() as f32;
    let step = ((main_b - top) / n).floor();
    let bh = 64f32.min(step - 6.0);
    let vx = cx + bw + 12.0;
    let vw = cw - 2.0 * bw - 24.0;
    let at = draw_hull_from_above(p, vx, top, vw, main_b - top - 4.0);
    let mid = Vec2::new(vx + vw / 2.0, top + (main_b - top) / 2.0);
    let mut boxes: Vec<(&str, f32, f32, bool)> = STD_LEFT.iter().enumerate().map(|(i, id)| (*id, cx, top + i as f32 * step, true)).collect();
    for (i, id) in STD_RIGHT.iter().enumerate() {
        boxes.push((id, cx + cw - bw, top + ((i as f32 + 0.5) * step * n / STD_RIGHT.len() as f32 - step / 2.0).round(), false));
    }
    for (id, x, y, left) in boxes {
        let Some(sd) = c.cat.std_def(id).cloned() else { continue };
        let lv = c.lo.lvl(id);
        let cost = c.lo.std_cost(c.cat, id);
        let on = zone(p, hot, x, y, bw, bh, &format!("std:{id}"));
        let pt = at.iter().find(|(k, _)| *k == id).map_or(mid, |(_, v)| *v);
        let ex = if left { x + bw } else { x };
        p.line(ex, y + bh / 2.0, pt.x, pt.y, if on { hex("#ffe08a") } else if lv > 0 { rgba(255, 211, 106, 0.55) } else { rgba(200, 180, 140, 0.25) }, if on { 2.0 } else { 1.0 });
        p.circle(pt.x, pt.y, 3.0, Some(if on { hex("#ffe08a") } else { hex("#d8c6a4") }), None);
        p.rrect(x, y, bw, bh, 5.0, Some(if on { rgba(120, 70, 40, 0.6) } else { rgba(20, 14, 10, 0.85) }), Some(if lv > 0 { hex("#c8a050") } else { hex("#5a4030") }));
        part_icon(p, &sd.icon, x + 16.0, y + 14.0, 18.0);
        p.text(sd.short.clone(), x + 30.0, y + 14.0, 14.0, hc::TEXT, Align::Left);
        for i in 0..max {
            p.rrect(x + 10.0 + i as f32 * 18.0, y + 27.0, 14.0, 8.0, 2.0, Some(if i < lv { hex("#ffd36a") } else { rgba(255, 255, 255, 0.08) }), Some(hex("#8a6a40")));
        }
        p.text(format!("liv. {lv}/{max}"), x + bw - 8.0, y + 31.0, 13.0, if lv > 0 { hex("#ffd36a") } else { hc::DIM }, Align::Right);
        let free = c.ui.sandbox;
        match cost {
            None => p.text("Al massimo", x + 10.0, y + bh - 13.0, 13.0, hex("#b6d77a"), Align::Left),
            Some(cost) if c.live => {
                let label = if free { "Migliora (gratis)".to_string() } else { format!("Migliora ({cost})") };
                if p.button(x + 6.0, y + bh - 22.0, bw - 12.0 - if free { 28.0 } else { 0.0 }, 18.0, &label, ButtonOpts::size(13.0).off(*c.scrap < cost && !free)) {
                    c.ui.msg = spend(c, |c, s| c.lo.upgrade_std(c.cat, id, s));
                }
            }
            Some(cost) => p.text(format!("Prossimo: {cost} rottami"), x + 10.0, y + bh - 13.0, 13.0, hc::DIM, Align::Left),
        }
        if c.live && free && lv > 0 && p.button(x + bw - 30.0, y + bh - 22.0, 24.0, 18.0, "−", ButtonOpts::size(14.0)) {
            c.ui.msg = c.lo.lower_std(c.cat, id).unwrap_or_else(|e| e);
        }
    }
}

/// Right: the advanced slots.
fn draw_sys_col(p: &mut Paint, c: &mut PanelCtx, hot: &mut Option<String>, r: (f32, f32), cy: f32) {
    let (rx, rw) = r;
    let n = c.cat.slots as usize;
    p.text("Sistemi avanzati", rx, cy + 8.0, 16.0, hex("#ffd9a0"), Align::Left);
    p.text(format!("{} / {n}", c.lo.systems.len()), rx + rw, cy + 8.0, 14.0, hc::GOLD, Align::Right);
    let sh = 52.0;
    let mut unmount = None;
    for i in 0..n {
        let y = cy + 22.0 + i as f32 * (sh + 6.0);
        let Some(id) = c.lo.systems.get(i).cloned() else {
            p.rrect(rx, y, rw, sh, 5.0, Some(rgba(0, 0, 0, 0.2)), Some(hex("#3a2a20")));
            p.text("Slot libero", rx + 10.0, y + 16.0, 14.0, hex("#8a7a66"), Align::Left);
            if c.live && p.button(rx + 8.0, y + 28.0, rw - 16.0, 18.0, "Monta o compra un sistema", ButtonOpts::size(13.0)) {
                c.ui.pick = Some(Pick::System);
            }
            continue;
        };
        let Some(sd) = c.cat.system(&id).cloned() else { continue };
        let key = if sd.active { c.lo.sys_key(c.cat, &id) } else { None };
        let on = zone(p, hot, rx, y, rw, sh, &format!("sys:{id}"));
        p.rrect(rx, y, rw, sh, 5.0, Some(if on { rgba(120, 70, 40, 0.5) } else { rgba(0, 0, 0, 0.3) }), Some(if sd.active { hex("#8fe0ff") } else { hex("#8a6a40") }));
        p.text(sd.name.clone(), rx + 10.0, y + 15.0, 14.0, if sd.active { hex("#eaf7ff") } else { hc::TEXT }, Align::Left);
        let line = if sd.active { format!("Attivo · tasto {}", key.map_or("-".to_string(), |k| k.to_string())) } else { "Passivo".to_string() };
        p.text(line, rx + 10.0, y + 36.0, 13.0, if sd.active { hex("#9fd8ff") } else { hc::DIM }, Align::Left);
        if c.live && p.button(rx + rw - 74.0, y + 27.0, 66.0, 18.0, "Smonta", ButtonOpts::size(13.0)) {
            unmount = Some(id);
        }
    }
    if let Some(id) = unmount {
        c.ui.msg = c.lo.unmount(c.cat, &id).unwrap_or_else(|e| e);
        let max = c.lo.stats(&c.base, c.cat).live.ammo;
        loadout::trim_ammo(c.ammo, max);
    }
    let y = cy + 22.0 + n as f32 * (sh + 6.0) + 4.0;
    let store = c.lo.owned.iter().filter(|o| !c.lo.mod_on(o)).count();
    if c.live {
        let open = c.ui.pick == Some(Pick::System);
        let label = if open { "Chiudi la scelta".to_string() } else { format!("Magazzino ({store}) e vendita") };
        if p.button(rx, y, rw, 26.0, &label, ButtonOpts::size(14.0).active(open)) {
            c.ui.pick = if open { None } else { Some(Pick::System) };
        }
    } else {
        let s = format!("Si comprano e si montano in officina. {}", if store > 0 { format!("{store} in magazzino.") } else { String::new() });
        for (k, l) in Paint::wrap(&s, rw, 13.0).iter().enumerate() {
            p.text(l.clone(), rx, y + 10.0 + k as f32 * 16.0, 13.0, hc::DIM, Align::Left);
        }
    }
}

/// One item of the choice.
struct Item {
    key: String,
    name: String,
    line: String,
    col: Color,
    off: bool,
    active: bool,
    act: Act,
}

/// What an item of the choice does.
enum Act {
    Weapon(String),
    Mount(String),
    Buy(String),
}

/// The choice (workshop): the main weapons, or the store and this garage's stock (`drawPick`).
fn draw_pick(p: &mut Paint, c: &mut PanelCtx, hot: &mut Option<String>, cc: (f32, f32), cy: f32, main_b: f32) {
    let (cx, cw) = cc;
    p.rrect(cx, cy, cw, main_b - cy, 6.0, Some(rgba(20, 14, 10, 0.92)), Some(hex("#8a6a40")));
    let wpn = c.ui.pick == Some(Pick::Weapon);
    p.text(if wpn { "Scegli l'arma principale" } else { "Sistemi avanzati: magazzino e vendita" }, cx + 14.0, cy + 16.0, 16.0, hex("#ffd9a0"), Align::Left);
    if p.button(cx + cw - 128.0, cy + 6.0, 120.0, 22.0, "Indietro  (Esc)", ButtonOpts::size(13.0)) {
        c.ui.pick = None;
        return;
    }
    let free = c.ui.sandbox;
    let mut items = Vec::new();
    if wpn {
        for w in &c.cat.weapons {
            let own = c.lo.weapons_owned.contains(&w.id);
            let eq = c.lo.weapon == w.id;
            let line = if !w.ported() {
                "Non ancora disponibile".to_string()
            } else if eq {
                "Montata".into()
            } else if own {
                "Tua: click per montare".into()
            } else if free {
                "Prendi e monta (gratis)".into()
            } else {
                format!("Compra e monta: {} rottami", w.cost)
            };
            let col = if !w.ported() { hex("#7a6a58") } else if eq { hex("#b6d77a") } else if own { hc::TEXT } else { hc::GOLD };
            items.push(Item { key: format!("w:{}", w.id), name: w.name.clone(), line, col, off: !w.ported() || (!own && !free && *c.scrap < w.cost), active: eq, act: Act::Weapon(w.id.clone()) });
        }
    } else {
        let slot_free = (c.lo.systems.len() as u32) < c.cat.slots;
        for id in c.lo.owned.iter().filter(|o| !c.lo.mod_on(o)) {
            let name = c.cat.system(id).map_or(id.clone(), |s| s.name.clone());
            let line = if slot_free { "In magazzino: click per montare" } else { "In magazzino (nessuno slot libero)" };
            items.push(Item { key: format!("sys:{id}"), name, line: line.into(), col: hc::TEXT, off: !slot_free, active: false, act: Act::Mount(id.clone()) });
        }
        let sell: Vec<String> = if free { c.cat.systems.iter().map(|s| s.id.clone()).filter(|id| !c.lo.owned.contains(id)).collect() } else { c.stock.iter().filter(|id| !c.lo.owned.contains(id)).cloned().collect() };
        for id in sell {
            let Some(sd) = c.cat.system(&id) else { continue };
            let line = if free { "Prendi (gratis)".to_string() } else { format!("Compra: {} rottami", sd.cost) };
            items.push(Item { key: format!("sys:{id}"), name: sd.name.clone(), line, col: hc::GOLD, off: !free && *c.scrap < sd.cost, active: false, act: Act::Buy(id) });
        }
        if items.is_empty() {
            p.text("Niente in magazzino e niente in vendita in questa officina.", cx + 14.0, cy + 50.0, 13.0, hc::DIM, Align::Left);
        }
    }
    let many = items.len() > 10;
    let ih = if many { 40.0 } else { 52.0 };
    let gap = if many { 6.0 } else { 8.0 };
    let rows = (((main_b - cy - 44.0) / (ih + gap)).floor() as usize).max(1);
    // as many columns as it takes to show every item: 21 main weapons do not fit in two (the director, 2026-12-19:
    // «ho visto che hai eliminato delle armi dal gioco»)
    let cols = items.len().div_ceil(rows).max(2);
    let iw = ((cw - 28.0 - 10.0 * (cols - 1) as f32) / cols as f32).floor();
    let mut chosen = None;
    for (i, it) in items.iter().enumerate() {
        let x = cx + 14.0 + (i % cols) as f32 * (iw + 10.0);
        let y = cy + 38.0 + (i / cols) as f32 * (ih + gap);
        if p.button(x, y, iw, ih, "", ButtonOpts::default().off(it.off).active(it.active)) {
            chosen = Some(i);
        }
        zone(p, hot, x, y, iw, ih, &it.key);
        p.text(it.name.clone(), x + 8.0, y + if many { 12.0 } else { 16.0 }, 14.0, hc::TEXT, Align::Left);
        p.text(it.line.clone(), x + 8.0, y + if many { 29.0 } else { 37.0 }, 13.0, if it.off { hex("#9a8a78") } else { it.col }, Align::Left);
    }
    let Some(i) = chosen else { return };
    match &items[i].act {
        Act::Weapon(id) => {
            let max0 = racks(c).0;
            let (id, before) = (id.clone(), c.lo.weapon.clone());
            c.ui.msg = spend(c, |c, s| c.lo.equip_weapon(c.cat, &id, s));
            if c.lo.weapon != before {
                let max1 = racks(c).0;
                loadout::scale_ammo(c.ammo, max0, max1);
                c.ui.pick = None;
            }
        }
        Act::Mount(id) => {
            c.ui.msg = c.lo.mount(c.cat, id).unwrap_or_else(|e| e);
            if c.lo.systems.len() as u32 >= c.cat.slots {
                c.ui.pick = None;
            }
        }
        Act::Buy(id) => {
            let id = id.clone();
            c.ui.msg = spend(c, |c, s| c.lo.buy_system(c.cat, &id, s));
        }
    }
}

/// Bottom: the detail of what the mouse is on, and the vehicle's numbers (`drawDetail`).
fn draw_detail(p: &mut Paint, c: &PanelCtx, it: Option<&str>, x: f32, y: f32, w: f32, h: f32) {
    p.rrect(x, y, w, h, 6.0, Some(rgba(14, 10, 8, 0.85)), Some(hex("#7a5a40")));
    let sw = 300.0;
    let dw = w - sw - 30.0;
    let mut lines = Vec::new();
    let (mut title, mut desc, mut foot, mut foot_col) = (String::new(), String::new(), String::new(), hc::DIM);
    match it {
        None => {
            title = "Dettagli".into();
            desc = format!("Passa il mouse su un sistema, sull'arma, su un colpo o su uno slot per vedere cosa fa{}", if c.live { " e quanto costa." } else { "." });
        }
        Some(s) if s.starts_with("std:") => {
            let id = &s[4..];
            if let Some(sd) = c.cat.std_def(id) {
                title = format!("{} · livello {}/{}", sd.name, c.lo.lvl(id), c.cat.max_level);
                desc = sd.desc.clone();
            }
            for (k, a, b) in std_preview(c, id) {
                lines.push(format!("{k}: {a}{}", b.map_or(String::new(), |b| format!("  →  {b}"))));
            }
            let cost = c.lo.std_cost(c.cat, id);
            foot = match cost {
                None => "Al livello massimo.".into(),
                Some(_) if c.ui.sandbox => "Prova: i livelli salgono e scendono gratis (− abbassa).".into(),
                Some(n) => format!("Prossimo livello: {n} rottami{}", if c.live { "" } else { " (in officina)" }),
            };
            foot_col = if cost.is_none() { hex("#b6d77a") } else { hc::GOLD };
        }
        Some(s) if s.starts_with("w:") => {
            if let Some(w0) = c.cat.weapon(&s[2..]) {
                title = format!("{}{}", w0.name, if c.lo.weapon == w0.id { " · montata" } else { "" });
                desc = w0.desc.clone();
                if w0.ported() {
                    let min = if w0.min_m > 0.0 { format!("{:.0}-", w0.min_m) } else { String::new() };
                    // the director's trial (no round limit): its own cadence, no rounds to carry
                    let (reload, colpi) = if c.cat.counted { (w0.reload_s, format!(" · {} colpi", w0.ammo)) } else { (w0.reload_s * w0.free_reload_k, String::new()) };
                    lines.push(format!(
                        "Danno {:.0} · ricarica {:.1} s · gittata {min}{:.0} m{colpi}{}",
                        w0.damage,
                        reload,
                        w0.range_m,
                        if w0.weight_k > 0.0 { " · pesa (meno velocità)" } else { "" }
                    ));
                    lines.push(format!("In movimento: dispersione x{}", w0.move_k));
                } else {
                    lines.push("Arma pesante: non ancora disponibile.".into());
                }
                if !c.lo.weapons_owned.contains(&w0.id) && !c.ui.sandbox {
                    foot = format!("Costa {} rottami (poi si cambia gratis).", w0.cost);
                    foot_col = hc::GOLD;
                }
            }
        }
        Some(s) if s.starts_with("s:") => {
            if let Some(sh) = s[2..].parse::<usize>().ok().and_then(|k| c.shells.get(k)) {
                let loaded = c.shells.get(c.loaded).is_some_and(|l| l.id == sh.id);
                title = format!("{} · {}{}", sh.short, sh.name, if loaded { " · caricato" } else { "" });
                desc = c.content.and_then(|ct| ct.text(&format!("round.{}.desc", sh.id))).unwrap_or("").to_string();
                let extra = if sh.pierce {
                    " · trapassa i muri"
                } else if sh.id == "inc" {
                    " · incendia ciò che brucia"
                } else {
                    ""
                };
                lines.push(format!("{}{extra}", colpo_line(c, sh)));
                foot = if c.cat.counted { format!("Un colpo: {} rottami. In marcia Tab cambia il tipo caricato.", c.cat.round_cost(&sh.id)) } else { "In marcia Tab cambia il tipo caricato.".into() };
            }
        }
        Some(s) if s.starts_with("sys:") => {
            let id = &s[4..];
            if let Some(sd) = c.cat.system(id) {
                title = sd.name.clone();
                desc = sd.desc.clone();
                lines.push(if sd.active {
                    match c.lo.sys_key(c.cat, id) {
                        Some(k) => format!("Si usa col tasto {k}, poi si ricarica."),
                        None => "Montato prende uno dei tasti da 1 a 6.".into(),
                    }
                } else {
                    "Lavora da solo finché è montato.".into()
                });
                if !c.lo.owned.iter().any(|o| o == id) && !c.ui.sandbox {
                    foot = format!("Costa {} rottami.", sd.cost);
                    foot_col = hc::GOLD;
                }
            }
        }
        Some(_) => {}
    }
    p.text(title, x + 14.0, y + 16.0, 16.0, hex("#ffd9a0"), Align::Left);
    let dl: Vec<String> = Paint::wrap(&desc, dw, 13.0).into_iter().take(2).collect();
    for (k, l) in dl.iter().enumerate() {
        p.text(l.clone(), x + 14.0, y + 36.0 + k as f32 * 16.0, 13.0, hc::TEXT, Align::Left);
    }
    let mut ly = y + 36.0 + dl.len() as f32 * 16.0;
    for l in lines.iter().take(3) {
        if let Some(s) = Paint::wrap(l, dw, 13.0).first() {
            p.text(s.clone(), x + 14.0, ly, 13.0, hex("#cfe6a8"), Align::Left);
        }
        ly += 16.0;
    }
    if !foot.is_empty() {
        p.text(foot, x + 14.0, (ly + 2.0).max(y + h - 14.0), 13.0, foot_col, Align::Left);
    }
    // The vehicle's numbers.
    let st = c.lo.stats(&c.base, c.cat);
    let sx = x + w - sw - 14.0;
    p.line(sx - 12.0, y + 10.0, sx - 12.0, y + h - 10.0, hex("#5a4030"), 1.0);
    let hp = c.hp.map_or(st.live.hp, |(h, _)| h);
    let rows = [
        ("Integrità", format!("{:.0} / {:.0}", hp, st.live.hp)),
        ("Velocità", format!("{:.1} m/s", st.live.speed)),
        ("Corazza fronte", format!("-{:.0}%", (1.0 - c.lo.armor_take(c.cat, 0)) * 100.0)),
        ("Torretta", format!("{:.0}°/s", st.live.turret)),
        ("Ricarica", format!("{:.2} s", st.live.reload)),
        ("Radio", format!("{:.0} m", st.live.radio)),
        ("Posti", st.seats.to_string()),
        ("Slot avanzati", st.slots.to_string()),
    ];
    for (i, (k, v)) in rows.iter().enumerate() {
        let cx = sx + (i % 2) as f32 * (sw / 2.0);
        let yy = y + 18.0 + (i / 2) as f32 * 22.0;
        p.text(*k, cx, yy, 13.0, hc::DIM, Align::Left);
        p.text(v.clone(), cx + sw / 2.0 - 12.0, yy, 13.0, hc::TEXT, Align::Right);
    }
}

/// The resources the tank panel works on, gathered for the field view and the workshop.
pub type PanelRes<'w> = (Option<Res<'w, Catalog>>, Option<ResMut<'w, Loadout>>, Option<Res<'w, super::interface::LoadoutLink>>, Option<ResMut<'w, Scrap>>);

/// Runs the tank panel on the live resources: copies in, the panel, and back only what changed (so an unchanged
/// loadout does not set the tank's numbers again).
#[allow(clippy::too_many_arguments)]
pub fn with_panel(
    p: &mut Paint,
    cfg: &GameConfig,
    content: Option<&Content>,
    ui: &mut UiState,
    res: PanelRes,
    battle: Option<&Battle>,
    gun: &mut Mut<Gun>,
    live: bool,
    stock: Vec<String>,
    draw: impl FnOnce(&mut Paint, &mut PanelCtx),
) -> Result<(), String> {
    let (cat, lo, link, scrap) = res;
    let (Some(cat), Some(mut lo), Some(mut scrap)) = (cat, lo, scrap) else { return Err(crate::hud_err!("il carico del carro non è pronto")) };
    let base = link.map_or_else(|| Base::from_config(cfg), |l| l.base);
    let mut lo_v = lo.clone();
    let mut s = scrap.0;
    let mut ammo = gun.ammo.clone();
    let mut c = PanelCtx {
        cat: &cat,
        lo: &mut lo_v,
        base,
        scrap: &mut s,
        ammo: &mut ammo,
        loaded: gun.loaded,
        shells: &cfg.shell,
        content,
        hp: battle.map(|b| (b.tank_hp, b.tank_max)),
        ui,
        live,
        stock,
        charge: (&cfg.damage, ["DIRT", "BRICK", "CONC"].map(|n| cfg.material.iter().find(|m| m.name == n).map_or(1.0, |m| m.hp))),
    };
    draw(p, &mut c);
    if lo_v != *lo {
        *lo = lo_v;
    }
    if s != scrap.0 {
        scrap.0 = s;
    }
    if ammo != gun.ammo {
        gun.ammo = ammo;
    }
    Ok(())
}

/// The field view of the tank screen (K), over the paused battlefield (`drawTankScreen`).
#[allow(clippy::too_many_arguments)]
pub fn draw_tank_screen(
    mut paint: ResMut<Paint>,
    screen: Res<Screen>,
    cfg: Res<GameConfig>,
    content: Option<Res<Content>>,
    mut ui: ResMut<UiState>,
    res: PanelRes,
    battle: Option<Res<Battle>>,
    mut guns: Query<&mut Gun>,
) -> Result<(), String> {
    if *screen != Screen::Tank {
        return Ok(());
    }
    let Ok(mut gun) = guns.single_mut() else { return Ok(()) };
    let (w, h) = (paint.w, paint.h);
    let p = &mut *paint;
    // the field dark under it: at 0.62 the buildings showed through the panel's text (legibility test of 2026-12-15)
    p.fill_rect(0.0, 0.0, w, h, rgba(14, 10, 8, 0.85));
    let (x0, y0, pw, ph) = (40.0, 40.0, w - 80.0, h - 80.0);
    p.panel(x0, y0, pw, ph);
    let hull = res.0.as_ref().map_or(String::new(), |c| c.hull_name.clone());
    let sc = res.3.as_ref().map_or(0, |s| s.0);
    p.text(format!("Mezzo · {hull}"), x0 + 24.0, y0 + 30.0, 24.0, hex("#ffd9a0"), Align::Left);
    gear_icon(p, x0 + pw - 200.0, y0 + 30.0, 10.0, hc::GOLD);
    p.text(format!("{sc} rottami"), x0 + pw - 184.0, y0 + 30.0, 18.0, hc::GOLD, Align::Left);
    with_panel(p, &cfg, content.as_deref(), &mut ui, res, battle.as_deref(), &mut gun, false, Vec::new(), |p, c| draw_tank_panel(p, c, x0, pw, y0 + 62.0, y0 + ph - 40.0))?;
    p.text("K o Esc: torna alla guida   ·   il gioco è in pausa   ·   in officina si comprano e si montano i pezzi", x0 + pw / 2.0, y0 + ph - 20.0, 13.0, hc::DIM, Align::Center);
    Ok(())
}
