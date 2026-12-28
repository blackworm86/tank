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
        hull::HullPick,
        loadout::{self, Base, Catalog, Loadout, Scrap, TankStats, WeaponDef},
    },
};

/// How many main weapons hull `cat` carries, a box each in the tank screen: one, the mech's two arms, the modular
/// tank's weapon in use and its two reserves (`1 +` [`Catalog::extra_max`]; design/ratti-nuove-unita.md §1.1, §1.3).
pub fn weapon_slots(cat: &Catalog) -> usize {
    1 + cat.extra_max
}

/// The weapon in box `i`: 0 the one in use ([`Loadout::weapon`]: the mech's left arm, the modular tank's in the robot
/// arm's hold), then [`Loadout::extra`] in order; `None` for an empty reserve.
pub fn slot_weapon(lo: &Loadout, i: usize) -> Option<&str> {
    if i == 0 { Some(lo.weapon.as_str()) } else { lo.extra.get(i - 1).map(String::as_str) }
}

/// Box `i`'s name: on the mech its arm and the button that fires it, on the modular tank its place in the robot arm's
/// round (the order it takes them in).
///
/// ```
/// use rustline::{presentation::tankscreen::slot_label, systems::loadout::Catalog};
/// let mech = Catalog { hull_arms: true, extra_max: 1, ..Default::default() };
/// assert_eq!(slot_label(&mech, 1), "Braccio destro (clic destro)");
/// let modular = Catalog { extra_max: 2, ..Default::default() };
/// assert_eq!(slot_label(&modular, 2), "Riserva 2");
/// ```
pub fn slot_label(cat: &Catalog, i: usize) -> String {
    match (cat.hull_arms, i) {
        (true, 0) => "Braccio sinistro (clic sinistro)".into(),
        (true, _) => "Braccio destro (clic destro)".into(),
        (false, 0) => "In tiro".into(),
        (false, k) => format!("Riserva {k}"),
    }
}

/// Where box `i` is, for a sentence ("… sul braccio destro", "… in riserva 1").
fn slot_where(cat: &Catalog, i: usize) -> String {
    match (cat.hull_arms, i) {
        (true, 0) => "sul braccio sinistro".into(),
        (true, _) => "sul braccio destro".into(),
        (false, 0) => "in tiro".into(),
        (false, k) => format!("in riserva {k}"),
    }
}

/// Why box `i` will not take weapon `w`, or `None`: a weapon not in the game yet goes nowhere. Every other goes in any
/// box, a heavy one on the mech's right arm too (25421e7e: each arm fires its own, crate::systems::arm_heavy); the one
/// place to say a box's own limits.
pub fn slot_refuses(_cat: &Catalog, _i: usize, w: &WeaponDef) -> Option<String> {
    (!w.ported()).then(|| format!("{}: non ancora disponibile.", w.name))
}

/// Puts weapon `id` in box `i` (the choice of the tank screen, workshop): bought first if it is not owned (as
/// [`Loadout::equip_weapon`]). On the mech one that is on the other arm goes on this one as well, bought once: two alike,
/// each with its own state (the director, 2026-12-28); on the modular tank one already in another box changes place with
/// this box's ([`swap_slots`]). The weapon it takes the place of stays owned, out of the boxes. The caller scales the
/// racks when box 0 changes ([`loadout::scale_ammo`]).
pub fn put_in_slot(lo: &mut Loadout, cat: &Catalog, i: usize, id: &str, scrap: &mut i32) -> Result<String, String> {
    let w = cat.weapon(id).ok_or_else(|| format!("{id}: arma sconosciuta."))?;
    if i >= weapon_slots(cat) {
        return Err("Questo scafo non ha quel riquadro.".into());
    }
    if slot_weapon(lo, i) == Some(id) {
        return Err(format!("{} è già {}.", w.name, slot_where(cat, i)));
    }
    if let Some(why) = slot_refuses(cat, i, w) {
        return Err(why);
    }
    if !cat.hull_arms
        && let Some(j) = (0..weapon_slots(cat)).find(|&j| slot_weapon(lo, j) == Some(id))
    {
        return swap_slots(lo, cat, i, j);
    }
    if !lo.weapons_owned.iter().any(|o| o == id) {
        if *scrap < w.cost {
            return Err(format!("Servono {} rottami.", w.cost));
        }
        *scrap -= w.cost;
        lo.weapons_owned.push(id.to_string());
    }
    if i == 0 {
        lo.weapon = id.to_string();
    } else if let Some(e) = lo.extra.get_mut(i - 1) {
        *e = id.to_string();
    } else {
        lo.extra.push(id.to_string());
    }
    Ok(format!("{} {}.", w.name, slot_where(cat, i)))
}

/// Boxes `a` and `b` change weapons (the mech's two arms, the modular tank's order). A weapon moved to an empty reserve
/// goes to the end of the round; the weapon in use never stays empty; a box's limits are [`slot_refuses`]'.
pub fn swap_slots(lo: &mut Loadout, cat: &Catalog, a: usize, b: usize) -> Result<String, String> {
    let n = weapon_slots(cat);
    if a == b || a >= n || b >= n {
        return Err("Niente da scambiare.".into());
    }
    let (wa, wb) = (slot_weapon(lo, a).map(str::to_string), slot_weapon(lo, b).map(str::to_string));
    if wa.is_some() && wa == wb {
        return Err("Le due armi sono uguali: niente da scambiare.".into());
    }
    for (to, w) in [(a, &wb), (b, &wa)] {
        if let Some(why) = w.as_deref().and_then(|w| cat.weapon(w)).and_then(|d| slot_refuses(cat, to, d)) {
            return Err(why);
        }
    }
    let name = |w: &str| cat.weapon(w).map_or_else(|| w.to_string(), |d| d.name.clone());
    match (wa, wb) {
        (Some(x), Some(y)) => {
            for (i, w) in [(a, &y), (b, &x)] {
                if i == 0 {
                    lo.weapon = w.clone();
                } else {
                    lo.extra[i - 1] = w.clone();
                }
            }
            Ok(format!("{} {}, {} {}.", name(&y), slot_where(cat, a), name(&x), slot_where(cat, b)))
        }
        (Some(x), None) | (None, Some(x)) => {
            let from = if slot_weapon(lo, a).is_some() { a } else { b };
            if from == 0 {
                return Err("L'arma in tiro non resta vuota: scegline un'altra al suo posto.".into());
            }
            lo.extra.remove(from - 1);
            lo.extra.push(x.clone());
            Ok(format!("{} {}.", name(&x), slot_where(cat, lo.extra.len())))
        }
        (None, None) => Err("Niente da scambiare.".into()),
    }
}

/// Takes reserve `i` (1 or 2, the modular tank) off the boxes; the weapon stays owned. The weapon in use and the mech's
/// arms are never emptied.
pub fn clear_slot(lo: &mut Loadout, cat: &Catalog, i: usize) -> Result<String, String> {
    if i == 0 || cat.hull_arms || i > lo.extra.len() {
        return Err("Questo riquadro non si svuota.".into());
    }
    let w = lo.extra.remove(i - 1);
    Ok(format!("{} tolta dalle riserve (resta tua).", cat.weapon(&w).map_or(w.as_str(), |d| d.name.as_str())))
}

/// A weapon's numbers on one line: damage, reload, its rounds (in the director's trial with no round limit, its own
/// reload and its reach), as the tank screen's weapon boxes show them.
pub fn weapon_numbers(cat: &Catalog, w: &WeaponDef) -> String {
    if !w.ported() {
        return "Non ancora disponibile".into();
    }
    // the box is narrow: «continuo» alone, the seconds it lasts in the Details (draw_detail)
    let pace = cadence(cat, &w.kind, if cat.counted { w.reload_s } else { w.reload_s * w.free_reload_k }, false);
    if cat.counted {
        format!("Danno {:.0} · {pace} · {} colpi", w.damage, w.ammo)
    } else {
        format!("Danno {:.0} · {pace} · {:.0} m", w.damage, w.range_m)
    }
}

/// How a weapon fires again: «ricarica N s», or for one that fires as long as it is held (the laser, the flamethrower:
/// `Catalog::run_s`) «continuo», and, when `long`, after how long it stops («si scalda in 8 s», «fiamma per 10 s»).
/// `kind` is the weapon's, `reload_s` its reload as it stands (the campaign's, or the trial's `free_reload_k` one).
///
/// ```
/// use rustline::presentation::tankscreen::cadence;
/// use rustline::systems::loadout::Catalog;
/// let cat = Catalog { run_s: vec![("laser".into(), 8.0), ("flame".into(), 10.0)], ..Default::default() };
/// assert_eq!(cadence(&cat, "laser", 0.0, true), "continuo, si scalda in 8 s");
/// assert_eq!(cadence(&cat, "flame", 0.08, true), "continuo, fiamma per 10 s");
/// assert_eq!(cadence(&cat, "laser", 0.0, false), "continuo");
/// assert_eq!(cadence(&cat, "shell", 3.0, true), "ricarica 3.0 s");
/// ```
pub fn cadence(cat: &Catalog, kind: &str, reload_s: f32, long: bool) -> String {
    if let Some((_, s)) = cat.run_s.iter().find(|(k, _)| k == kind) {
        return match (long && *s > 0.0, kind) {
            (false, _) => "continuo".into(),
            (true, "flame") => format!("continuo, fiamma per {s:.0} s"),
            (true, _) => format!("continuo, si scalda in {s:.0} s"),
        };
    }
    format!("ricarica {reload_s:.1} s")
}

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
    /// The hull played (`hull.<id>`): the drawing in the middle is its own for the Desert Rats' three.
    pub hull: String,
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
            "coax" => vec![("Calore sopportato", format!("x{:.2}", s.mg_heat)), ("Cadenza", format!("{:.1} colpi/s", 1.0 / l.coax_rate.max(1e-4)))],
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

/// The weapon boxes of a hull carrying more than one main weapon (design/ratti-nuove-unita.md §1.1, §1.3), from `y`
/// down; returns where the rounds start. Each box says its place (the mech's arm and its button, the modular tank's
/// place in the robot arm's round), the weapon and its numbers; in the workshop a click on a box opens the choice for
/// it ([`Pick::Slot`]); the mech's arms change places, the modular tank's three move up and down and a reserve empties.
fn draw_slots(p: &mut Paint, c: &mut PanelCtx, hot: &mut Option<String>, lx: f32, lw: f32, y: f32) -> f32 {
    let n = weapon_slots(c.cat);
    // the name at 27 and the numbers at the foot keep apart at 50 (46 made them touch: the photos of 2026-12-24)
    let bh = 50.0;
    let mut act: Option<Box<dyn FnOnce(&mut Loadout, &Catalog) -> Result<String, String>>> = None;
    for i in 0..n {
        let by = y + i as f32 * (bh + 6.0);
        let w = slot_weapon(c.lo, i).and_then(|id| c.cat.weapon(id)).cloned();
        let open = c.ui.pick == Some(Pick::Slot(i));
        let on = zone(p, hot, lx, by, lw, bh, &format!("slot:{i}"));
        let edge = if open { hex("#ffe08a") } else if w.is_some() { hex("#8a6a40") } else { hex("#3a2a20") };
        p.rrect(lx, by, lw, bh, 5.0, Some(if open { rgba(255, 224, 138, 0.12) } else if on { rgba(120, 70, 40, 0.45) } else { rgba(0, 0, 0, 0.3) }), Some(edge));
        p.text(slot_label(c.cat, i), lx + 8.0, by + 11.0, 13.0, if i == 0 { hex("#ffd9a0") } else { hc::GOLD }, Align::Left);
        match &w {
            Some(w) => {
                part_icon(p, "cannon", lx + 16.0, by + 27.0, 16.0);
                p.text(w.name.clone(), lx + 30.0, by + 27.0, 14.0, hc::TEXT, Align::Left);
                p.text(weapon_numbers(c.cat, w), lx + 8.0, by + bh - 9.0, 13.0, hc::DIM, Align::Left);
            }
            None => p.text(if c.live { "Vuota: clic per scegliere un'arma" } else { "Vuota" }, lx + 8.0, by + 28.0, 13.0, hex("#8a7a66"), Align::Left),
        }
        // the modular tank's order, two small keys on the box's top line (up: sooner in the round, down: later), and a
        // reserve emptied
        if c.live && !c.cat.hull_arms {
            let kx = lx + lw - 6.0;
            let mut keys: Vec<(&str, usize)> = Vec::new();
            if i > 0 && w.is_some() {
                keys.push(("×", 0));
            }
            if i + 1 < n && w.is_some() && slot_weapon(c.lo, i + 1).is_some() {
                keys.push(("↓", i + 1));
            }
            if i > 0 && w.is_some() {
                keys.push(("↑", i - 1));
            }
            for (k, (label, to)) in keys.into_iter().enumerate() {
                let bx = kx - (k as f32 + 1.0) * 22.0;
                if p.button(bx, by + 3.0, 20.0, 16.0, label, ButtonOpts::size(13.0)) {
                    act = Some(if label == "×" { Box::new(move |lo, cat| clear_slot(lo, cat, i)) } else { Box::new(move |lo, cat| swap_slots(lo, cat, i, to)) });
                }
            }
        }
        if c.live && on && p.click {
            p.click = false;
            c.ui.pick = if open { None } else { Some(Pick::Slot(i)) };
        }
    }
    let mut y = y + n as f32 * (bh + 6.0);
    if c.live && c.cat.hull_arms {
        // two alike: nothing to exchange, the key greyed
        let alike = slot_weapon(c.lo, 0) == slot_weapon(c.lo, 1);
        if p.button(lx, y, lw, 24.0, "Scambia i bracci", ButtonOpts::size(14.0).off(alike)) {
            act = Some(Box::new(|lo, cat| swap_slots(lo, cat, 0, 1)));
        }
        y += 30.0;
    }
    if let Some(f) = act {
        let (max0, before) = (racks(c).0, c.lo.weapon.clone());
        c.ui.msg = f(c.lo, c.cat).unwrap_or_else(|e| e);
        if c.lo.weapon != before {
            let max1 = racks(c).0;
            loadout::scale_ammo(c.ammo, max0, max1);
        }
    }
    y
}

/// Left: the main weapon and its rounds; on a hull carrying more, a box for each ([`draw_slots`]) and the rounds of
/// the one in use.
fn draw_weapon_col(p: &mut Paint, c: &mut PanelCtx, hot: &mut Option<String>, l: (f32, f32), cy: f32, main_b: f32) {
    let (lx, lw) = l;
    let Some(w0) = c.cat.weapon(&c.lo.weapon).cloned() else { return };
    let many = weapon_slots(c.cat) > 1;
    let mut y = if many {
        p.text("Armi principali", lx, cy + 8.0, 16.0, hex("#ffd9a0"), Align::Left);
        let y = draw_slots(p, c, hot, lx, lw, cy + 22.0);
        if !c.live {
            p.text("Si scelgono e si scambiano in officina.", lx, y + 6.0, 13.0, hc::DIM, Align::Left);
            y + 18.0
        } else {
            y
        }
    } else {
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
        wy + wh + 8.0
    };
    if c.live && !many {
        let open = c.ui.pick == Some(Pick::Weapon);
        if p.button(lx, y, lw, 26.0, if open { "Chiudi la scelta" } else { "Cambia arma" }, ButtonOpts::size(14.0).active(open)) {
            c.ui.pick = if open { None } else { Some(Pick::Weapon) };
        }
        y += 34.0;
    }
    let (am, tot) = racks(c);
    // with more weapons the racks are the one in use's (the right arm's and the reserves' fill up at each sector)
    let title = match (many, c.cat.hull_arms) {
        (false, _) => "Colpi",
        (true, true) => "Colpi del sinistro",
        (true, false) => "Colpi in tiro",
    };
    p.text(title, lx, y + 8.0, 16.0, hex("#ffd9a0"), Align::Left);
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
        // shorter beside the longer title of a hull with more weapons
        p.text(if many { "a ricarica" } else { "senza limite, a ricarica" }, lx + lw, y + 8.0, 13.0, hc::DIM, Align::Right);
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

/// The player's colours on the Desert Rats' hulls (vehicle_model.rs `PLAYERS_PAINT`): the sheet's olive, the second
/// olive, the dark olive of the rings and hatches, the joints' gunmetal, the tar black; and the lit front edge.
const OUR: [&str; 6] = ["#5f6b3b", "#525d33", "#434b2d", "#3b3b38", "#3b3835", "#7d8758"];

/// The Desert Rats' three hulls from above, in the player's colours (design/ratti-nuove-unita.md §1, the models'
/// shapes): the redrawn mech's helmet of a torso with its gun pods close at its sides and its toes peeping out, the hovertank with its side plates and two jets, the
/// modular tank on eight wheels with two weapons on the rack behind the turret and the robot arm. `None` for the other
/// hulls, drawn as before. Returns where each standard system sits.
fn draw_rats_hull(p: &mut Paint, hull: &str, cx: f32, cy: f32, s: f32) -> Option<Vec<(&'static str, Vec2)>> {
    let [sheet, olive2, rings, joints, tar, edge] = OUR.map(hex);
    let r = |p: &mut Paint, x0: f32, y0: f32, ww: f32, hh: f32, col: Color| p.fill_rect(cx + x0 * s, cy + y0 * s, ww * s, hh * s, col);
    let at = |dx: f32, dy: f32| Vec2::new(cx + dx * s, cy + dy * s);
    let spots = |v: [(f32, f32); 9]| -> Vec<(&'static str, Vec2)> { ["turret", "stab", "gun", "coax", "radio", "armor", "engine", "tracks", "bay"].into_iter().zip(v).map(|(k, (dx, dy))| (k, at(dx, dy))).collect() };
    match hull {
        "mech" => {
            // drawn in metres off the redrawn model (e656cc50, ratti_mech.glb and its sheet ratti_mech-c04.png's top
            // view): `x` to the mech's right, `z` forward, 4.88 m from the jets' mouths (z -1.63) to the muzzles
            // (z 3.25), 4.49 m across the outer toes; MK units a metre, the plan's middle MZ on the box's middle
            const MK: f32 = 26.0;
            const MZ: f32 = 0.81;
            let m = |x: f32, z: f32| Vec2::new(cx + x * MK * s, cy - (z - MZ) * MK * s);
            let rm = |p: &mut Paint, x0: f32, z0: f32, x1: f32, z1: f32, col: Color| {
                let (a, b) = (m(x0.min(x1), z0.max(z1)), m(x0.max(x1), z0.min(z1)));
                p.fill_rect(a.x, a.y, b.x - a.x, b.y - a.y, col);
            };
            // a convex plate by its corners, a fan of triangles
            let plate = |p: &mut Paint, pts: &[(f32, f32)], col: Color| {
                for w in 1..pts.len() - 1 {
                    p.triangle(m(pts[0].0, pts[0].1), m(pts[w].0, pts[w].1), m(pts[w + 1].0, pts[w + 1].1), col);
                }
            };
            for sx in [-1.0f32, 1.0] {
                // the feet under it all, the leg 1.44 m off the middle: the hub a little ahead of the hip, three toes
                // ahead (one straight, two splayed 36 degrees) and one behind; from above only the front and the
                // outer toes' claws show past the pods
                let hub = m(sx * 1.44, 0.06);
                let toe = (0.24 * MK * s).max(2.0);
                for (tx, tz) in [(1.44, 1.31), (2.13, 1.06), (0.83, 1.02), (1.44, -0.92)] {
                    let t = m(sx * tx, tz);
                    p.line(hub.x, hub.y, t.x, t.y, tar, toe);
                }
                p.circle(hub.x, hub.y, 0.3 * MK * s, Some(tar), None);
                // the two jump jets under the radiator, pointing back, their dark mouths
                rm(p, sx * 0.20, -1.25, sx * 0.73, -1.55, joints);
                rm(p, sx * 0.25, -1.55, sx * 0.67, -1.63, tar);
            }
            // the radiator across the back
            rm(p, -0.73, -1.10, 0.73, -1.30, rings);
            // the torso, a faceted helmet: the body with its corners cut, the lit front edge, the cabin jutting out
            // ahead of it with its big glass, the roof in two slopes with the modules' two plates on its back corners
            plate(p, &[(-0.80, 1.19), (0.80, 1.19), (1.09, 0.85), (1.09, -1.05), (0.88, -1.25), (-0.88, -1.25), (-1.09, -1.05), (-1.09, 0.85)], sheet);
            rm(p, -0.80, 1.12, 0.80, 1.19, edge);
            plate(p, &[(-0.38, 1.52), (0.38, 1.52), (0.47, 1.19), (-0.47, 1.19)], rings);
            plate(p, &[(-0.28, 1.46), (0.28, 1.46), (0.34, 1.24), (-0.34, 1.24)], tar);
            plate(p, &[(-0.58, 0.55), (0.58, 0.55), (0.83, 0.30), (0.83, -1.14), (-0.83, -1.14), (-0.83, 0.30)], olive2);
            for sx in [-1.0f32, 1.0] {
                rm(p, sx * 0.32, -0.55, sx * 0.75, -0.99, rings);
            }
            // the gun pods close to the torso, 1.64 m off the middle: the octagon's body with its outer corners cut,
            // the module's plate on top, the dark feed box behind, and the gun forward (the right one mirrored, so on
            // both what juts out goes outward): sleeve and recuperator, collar, barrel, the fat muzzle brake
            for sx in [-1.0f32, 1.0] {
                let (i, o) = (sx * 1.20, sx * 2.08);
                rm(p, sx * 1.30, -0.56, sx * 1.98, -1.08, joints);
                plate(p, &[(i, 0.97), (sx * 1.92, 0.97), (o, 0.80), (o, -0.40), (sx * 1.92, -0.56), (i, -0.56)], olive2);
                rm(p, i, 0.97, sx * 1.92, 0.91, edge);
                rm(p, sx * 1.39, 0.56, sx * 1.89, -0.22, rings);
                rm(p, sx * 1.42, 0.97, sx * 1.86, 1.42, joints);
                rm(p, sx * 1.86, 0.97, sx * 1.98, 1.30, rings);
                rm(p, sx * 1.51, 1.42, sx * 1.77, 1.62, rings);
                rm(p, sx * 1.56, 1.62, sx * 1.72, 2.82, joints);
                rm(p, sx * 1.50, 2.82, sx * 1.78, 3.25, joints);
            }
            let at_m = |x: f32, z: f32| (x * MK, -(z - MZ) * MK);
            Some(spots([at_m(-0.45, 0.10), at_m(0.45, -0.20), at_m(-1.64, 2.30), at_m(1.64, 2.30), at_m(0.54, -0.77), at_m(-0.80, 0.95), at_m(0.46, -1.42), at_m(-2.00, 1.00), at_m(0.0, 1.35)]))
        }
        "hovertank" => {
            // the side plates in place of tracks, the hull, its front, the two jets set in the back
            for sx in [-1.0, 1.0] {
                r(p, sx * 42.0 - 6.0, -84.0, 12.0, 168.0, rings);
                r(p, sx * 42.0 - 6.0, -84.0, 12.0, 4.0, edge);
            }
            r(p, -36.0, -92.0, 72.0, 184.0, sheet);
            r(p, -36.0, -96.0, 72.0, 8.0, edge);
            for sx in [-1.0, 1.0] {
                p.circle(cx + sx * 17.0 * s, cy + 74.0 * s, 12.0 * s, Some(tar), Some((joints, 2.0)));
                p.circle(cx + sx * 17.0 * s, cy + 74.0 * s, 5.0 * s, Some(joints), None);
                // the pulse shield's four plates flat on the deck
                for sy in [-1.0, 1.0] {
                    r(p, sx * 26.0 - 5.0, sy * 46.0 - 5.0, 10.0, 10.0, olive2);
                }
            }
            p.circle(cx, cy - 10.0 * s, 27.0 * s, Some(olive2), Some((rings, 2.0)));
            r(p, -4.0, -118.0, 8.0, 84.0, rings);
            r(p, -14.0, -20.0, 12.0, 14.0, rings);
            Some(spots([(-18.0, -24.0), (-8.0, -13.0), (0.0, -108.0), (10.0, -40.0), (24.0, 40.0), (20.0, -84.0), (17.0, 74.0), (42.0, 0.0), (-12.0, 30.0)]))
        }
        "carro_modulare" => {
            // eight wheels, four a side, their hubs
            for k in 0..4 {
                let wy = -74.0 + k as f32 * 44.0;
                for sx in [-1.0, 1.0] {
                    r(p, sx * 45.0 - 7.0, wy, 14.0, 30.0, tar);
                    r(p, sx * 45.0 - 3.0, wy + 11.0, 6.0, 8.0, joints);
                }
            }
            r(p, -38.0, -96.0, 76.0, 190.0, sheet);
            r(p, -38.0, -100.0, 76.0, 8.0, edge);
            // the troops' door behind
            r(p, -16.0, 80.0, 32.0, 10.0, rings);
            // the rack fixed to the turret, the two reserves pointing back over the deck
            r(p, -22.0, -10.0, 44.0, 24.0, rings);
            for sx in [-1.0, 1.0] {
                r(p, sx * 11.0 - 3.0, -4.0, 6.0, 70.0, joints);
            }
            p.circle(cx, cy - 34.0 * s, 24.0 * s, Some(olive2), Some((rings, 2.0)));
            r(p, -4.0, -122.0, 8.0, 70.0, rings);
            // the robot arm on its ring ahead, folded back towards the rack
            p.circle(cx + 26.0 * s, cy - 66.0 * s, 6.0 * s, Some(joints), Some((tar, 1.5)));
            p.line(cx + 26.0 * s, cy - 66.0 * s, cx + 30.0 * s, cy - 6.0 * s, joints, (4.0 * s).max(2.0));
            p.circle(cx + 30.0 * s, cy - 6.0 * s, 4.0 * s, Some(tar), None);
            Some(spots([(-18.0, -42.0), (-10.0, -22.0), (0.0, -112.0), (10.0, -56.0), (24.0, 60.0), (26.0, -92.0), (-24.0, 58.0), (45.0, -30.0), (0.0, 84.0)]))
        }
        _ => None,
    }
}

/// The hull from above in the middle box, and where each standard system sits on it: the Desert Rats' three as their
/// models ([`draw_rats_hull`]), the others as before.
fn draw_hull_from_above(p: &mut Paint, hull: &str, x: f32, y: f32, w: f32, h: f32) -> Vec<(&'static str, Vec2)> {
    let (cx, cy) = (x + w / 2.0, y + h / 2.0);
    let s = (w / 120.0).min(h / 230.0).max(0.4);
    let r = |p: &mut Paint, x0: f32, y0: f32, ww: f32, hh: f32, col: Color| p.fill_rect(cx + x0 * s, cy + y0 * s, ww * s, hh * s, col);
    p.rrect(x, y, w, h, 6.0, Some(rgba(0, 0, 0, 0.25)), Some(rgba(90, 64, 48, 0.6)));
    if let Some(at) = draw_rats_hull(p, hull, cx, cy, s) {
        return at;
    }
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
    // a system the hull has not (the mech's coax) is out of the catalogue, and so of the column
    let left: Vec<&str> = STD_LEFT.iter().copied().filter(|id| c.cat.std_def(id).is_some()).collect();
    let n = left.len().max(1) as f32;
    let step = ((main_b - top) / n).floor();
    let bh = 64f32.min(step - 6.0);
    let vx = cx + bw + 12.0;
    let vw = cw - 2.0 * bw - 24.0;
    let at = draw_hull_from_above(p, &c.hull, vx, top, vw, main_b - top - 4.0);
    let mid = Vec2::new(vx + vw / 2.0, top + (main_b - top) / 2.0);
    let mut boxes: Vec<(&str, f32, f32, bool)> = left.iter().enumerate().map(|(i, id)| (*id, cx, top + i as f32 * step, true)).collect();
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
        // a system this hull never raises (the mech's bay: it carries no one), said as such, not a dead key
        if c.cat.hull_locked.iter().any(|l| l == id) {
            p.text("Non si migliora", x + 10.0, y + bh - 13.0, 13.0, hex("#c87a5a"), Align::Left);
            continue;
        }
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
    /// A weapon for box `.0` ([`put_in_slot`]).
    Slot(usize, String),
    Mount(String),
    Buy(String),
}

/// The choice (workshop): the main weapons, or the store and this garage's stock (`drawPick`).
fn draw_pick(p: &mut Paint, c: &mut PanelCtx, hot: &mut Option<String>, cc: (f32, f32), cy: f32, main_b: f32) {
    let (cx, cw) = cc;
    p.rrect(cx, cy, cw, main_b - cy, 6.0, Some(rgba(20, 14, 10, 0.92)), Some(hex("#8a6a40")));
    let slot = match c.ui.pick {
        Some(Pick::Slot(i)) => Some(i),
        _ => None,
    };
    let wpn = c.ui.pick == Some(Pick::Weapon) || slot.is_some();
    let title = match slot {
        Some(i) => format!("Arma per: {}", slot_label(c.cat, i)),
        None if wpn => "Scegli l'arma principale".into(),
        None => "Sistemi avanzati: magazzino e vendita".into(),
    };
    p.text(title, cx + 14.0, cy + 16.0, 16.0, hex("#ffd9a0"), Align::Left);
    if p.button(cx + cw - 128.0, cy + 6.0, 120.0, 22.0, "Indietro  (Esc)", ButtonOpts::size(13.0)) {
        c.ui.pick = None;
        return;
    }
    let free = c.ui.sandbox;
    let mut items = Vec::new();
    if let Some(i) = slot {
        // the weapons for one box: here, in another box (the mech's other arm: a second one alike; the modular tank's
        // boxes change places), refused, owned, or to buy
        for w in &c.cat.weapons {
            let own = c.lo.weapons_owned.contains(&w.id);
            let in_box = |j: usize| slot_weapon(c.lo, j) == Some(w.id.as_str());
            let at = if in_box(i) { Some(i) } else { (0..weapon_slots(c.cat)).find(|&j| in_box(j)) };
            let no = slot_refuses(c.cat, i, w);
            let line = if !w.ported() {
                "Non ancora disponibile".to_string()
            } else if let Some(why) = &no {
                why.clone()
            } else if at == Some(i) {
                "Montata qui".into()
            } else if let Some(j) = at {
                if c.cat.hull_arms { "Tua, anche sull'altro braccio".into() } else { format!("{}: scambia", slot_label(c.cat, j)) }
            } else if own {
                "Tua: clic per montarla qui".into()
            } else if free {
                "Prendi e monta (gratis)".into()
            } else {
                format!("Compra e monta: {} rottami", w.cost)
            };
            let col = if no.is_some() { hex("#7a6a58") } else if at == Some(i) { hex("#b6d77a") } else if at.is_some() || own { hc::TEXT } else { hc::GOLD };
            items.push(Item { key: format!("w:{}", w.id), name: w.name.clone(), line, col, off: no.is_some() || (!own && !free && *c.scrap < w.cost), active: at == Some(i), act: Act::Slot(i, w.id.clone()) });
        }
    } else if wpn {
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
        Act::Slot(slot, id) => {
            let max0 = racks(c).0;
            let (slot, id, before) = (*slot, id.clone(), c.lo.clone());
            c.ui.msg = spend(c, |c, s| put_in_slot(c.lo, c.cat, slot, &id, s));
            if c.lo.weapon != before.weapon {
                let max1 = racks(c).0;
                loadout::scale_ammo(c.ammo, max0, max1);
            }
            if *c.lo != before {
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
            let locked = c.cat.hull_locked.iter().any(|l| l == id);
            foot = match cost {
                None if locked && id == "bay" => "Il mech non trasporta truppe: il vano è chiuso e non si migliora.".into(),
                None if locked => "Questo scafo non lo migliora.".into(),
                None => "Al livello massimo.".into(),
                Some(_) if c.ui.sandbox => "Prova: i livelli salgono e scendono gratis (− abbassa).".into(),
                Some(n) => format!("Prossimo livello: {n} rottami{}", if c.live { "" } else { " (in officina)" }),
            };
            foot_col = if locked { hex("#c87a5a") } else if cost.is_none() { hex("#b6d77a") } else { hc::GOLD };
        }
        Some(s) if s.starts_with("slot:") => {
            let i = s[5..].parse::<usize>().unwrap_or(0);
            match slot_weapon(c.lo, i).and_then(|id| c.cat.weapon(id)) {
                Some(w0) => {
                    title = format!("{} · {}", slot_label(c.cat, i), w0.name);
                    desc = w0.desc.clone();
                    lines.push(weapon_numbers(c.cat, w0));
                    lines.push(format!("Gittata {:.0} m · in movimento dispersione x{}", w0.range_m, w0.move_k));
                }
                None => {
                    title = format!("{} · vuota", slot_label(c.cat, i));
                    desc = "Il braccio robotizzato prende le armi di riserva in quest'ordine; un riquadro vuoto lo salta.".into();
                }
            }
            foot = if c.live { "Clic: scegli l'arma per questo riquadro." } else { "Si scelgono e si scambiano in officina." }.into();
        }
        Some(s) if s.starts_with("w:") => {
            if let Some(w0) = c.cat.weapon(&s[2..]) {
                title = format!("{}{}", w0.name, if c.lo.weapon == w0.id { " · montata" } else { "" });
                desc = w0.desc.clone();
                if w0.ported() {
                    let min = if w0.min_m > 0.0 { format!("{:.0}-", w0.min_m) } else { String::new() };
                    // the director's trial (no round limit): its own cadence, no rounds to carry
                    let colpi = if c.cat.counted { format!(" · {} colpi", w0.ammo) } else { String::new() };
                    lines.push(format!(
                        "Danno {:.0} · {} · gittata {min}{:.0} m{colpi}{}",
                        w0.damage,
                        cadence(c.cat, &w0.kind, if c.cat.counted { w0.reload_s } else { w0.reload_s * w0.free_reload_k }, true),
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
                // the choice for one box: why it will not take this one
                if let Some(Pick::Slot(i)) = c.ui.pick
                    && let Some(why) = slot_refuses(c.cat, i, w0)
                {
                    foot = why;
                    foot_col = hex("#c87a5a");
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
                let tab = if c.cat.hull_arms { "In marcia Tab cambia il colpo del braccio sinistro, Maiusc+Tab quello del destro." } else { "In marcia Tab cambia il tipo caricato." };
                foot = if c.cat.counted { format!("Un colpo: {} rottami. {tab}", c.cat.round_cost(&sh.id)) } else { tab.into() };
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
pub type PanelRes<'w> = (Option<Res<'w, Catalog>>, Option<ResMut<'w, Loadout>>, Option<Res<'w, super::interface::LoadoutLink>>, Option<ResMut<'w, Scrap>>, Option<Res<'w, HullPick>>);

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
    let (cat, lo, link, scrap, hull) = res;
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
        hull: hull.map_or_else(|| crate::systems::hull::CONFIG_HULL.to_string(), |h| h.0.clone()),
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
