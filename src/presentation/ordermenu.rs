//! The order menu (js/systems/ordermenu.js and js/hud.js `drawMenu` at commit 35266ce), the minimal one the director
//! chose ("A: menu minimo"): in the tactical pause, with a squad picked, holding the right button on the tank for
//! `menu_hold_s` opens the rows that fit the tank ("Seguimi", "Avanti in ricognizione", "Fermi qui"); the highlighted
//! row's description stands at the foot. A row is sent by a click, its number, or Tab / the arrows and Enter or Space;
//! Esc or a click outside closes the menu. A quicker right click is still the obvious order ("Vai qui, al riparo").
//!
//! The rows are [`OrderItem`]s built by [`tank_items`]: the full menu (attack, suppression, buildings, vehicles...)
//! grows by adding builders for what is under the mouse and [`OrderAct`] variants, the drawing and the input stay.

use bevy::prelude::*;

use super::{
    hud::sq_color,
    interface::Screen,
    paint::{Align, Paint, hex},
};
use crate::{
    campaign::{CampaignRun, recon::Recon},
    config::GameConfig,
    systems::{
        infantry::{Infantry, Pace, Side},
        order_table::OrderTable,
        orders::Command,
    },
};

/// The menu's width, the director's drawing (interface v01, design/interfaccia-v01.md): its shadow included.
const W: f32 = 234.0;

/// The drawing's measures (assets/ui/v01/layout.json, `order_menu`).
fn om() -> &'static super::v01::OrderMenuSlots {
    &super::v01::layout().slots.order_menu
}

/// What a row does. The full menu adds its orders here.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum OrderAct {
    /// "Avanti in ricognizione" (js `orderRecon`, [`Recon::start`]).
    Recon,
    /// An order of the full menu (phase 6, slice 2): sent to the squads picked by `squad_view` (`OrderMenu::sent`).
    Task(crate::systems::orders::Command),
    /// A special its squads' men have not the level for yet (design/soldati.md §5): shown grey, it does nothing.
    Locked,
}

/// A row of the menu.
#[derive(Clone, Debug, PartialEq)]
pub struct OrderItem {
    /// Its number key, "1" to "9" top to bottom (js `menuKeys`).
    pub key: String,
    /// What the row says.
    pub label: String,
    /// The label's colour.
    pub col: Color,
    /// What the order does, at the menu's foot.
    pub desc: String,
    /// The order.
    pub act: OrderAct,
}

/// The menu open: for which squad, where (logical pixels), its rows, the highlighted one.
#[derive(Clone, Debug, PartialEq)]
pub struct OpenMenu {
    /// The squad the orders go to.
    pub squad: usize,
    /// The top left corner.
    pub x: f32,
    /// See `x`.
    pub y: f32,
    /// The rows.
    pub items: Vec<OrderItem>,
    /// The highlighted row.
    pub sel: Option<usize>,
    /// The mouse when last seen: a row is highlighted only when the mouse moves onto it.
    pub mouse: Vec2,
}

/// The order menu's state, shared with the squad input (which leaves the mouse and the keys to an open menu).
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct OrderMenu {
    /// The menu on screen.
    pub open: Option<OpenMenu>,
    /// The right button went down on the tank: the real second and the point (metres). Let go before `menu_hold_s`
    /// it is the quick order there; held, the menu opens.
    pub hold: Option<(f32, Vec2)>,
    /// A squad whose menu should open this frame (set by the squad input, opened by the drawing at the mouse).
    pub want: Option<usize>,
    /// The menu just took a click or a key: the squad input waits until the buttons are up.
    pub swallow: bool,
    /// The rows of the menu to open with `want`, made by the squad input for what is under the mouse (phase 6, slice
    /// 2); `None`: the tank's rows.
    pub want_items: Option<Vec<OrderItem>>,
    /// A row of the full menu was sent: the menu's squad and the order, for the squad input to give.
    pub sent: Option<(usize, crate::systems::orders::Command)>,
}

impl OrderMenu {
    /// Whether the menu has the mouse and the keys (open, or its click still down).
    pub fn busy(&self) -> bool {
        self.open.is_some() || self.want.is_some() || self.swallow
    }
}

/// The squads on "Seguimi" as the interface sees them: the player's asks, given to the infantry once by
/// [`follow_tank`], and the squads' own [`crate::systems::infantry::Squad::follows`] read back each frame. The squad is
/// the one truth: an order the game gives it (a fall back, going into a building) that ends "Seguimi" is not undone
/// here.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct Following {
    /// By squad: following, as last read from the squads (or asked since).
    now: Vec<bool>,
    /// The asks not yet given to the infantry: squad, on.
    asked: Vec<(usize, bool)>,
}

impl Following {
    /// The player asks squad `s` to follow, or to stop following.
    pub fn set(&mut self, s: usize, on: bool) {
        if self.now.len() <= s {
            self.now.resize(s + 1, false);
        }
        self.now[s] = on;
        self.asked.retain(|a| a.0 != s);
        self.asked.push((s, on));
    }

    /// Whether squad `s` follows.
    pub fn on(&self, s: usize) -> bool {
        self.now.get(s).copied().unwrap_or(false)
    }
}

/// Sets the pace of squad `squad` and of the other squads of ours picked with it: the order menu's pace row (design/
/// percezione-informazione.md §4.1). A plain right click never changes a squad's pace.
pub fn set_pace(inf: &mut Infantry, squad: usize, pace: Pace) {
    for (s, q) in inf.squads.iter_mut().enumerate() {
        if q.side == Side::Player && (s == squad || q.picked) {
            q.pace = pace;
        }
    }
}

/// Which of the four paces a point at `x` metres across the pace row's strip (of `width`) is on.
pub fn pace_at(x: f32, width: f32) -> Option<Pace> {
    (0.0..width).contains(&x).then(|| Pace::ALL[((x / width * Pace::ALL.len() as f32) as usize).min(Pace::ALL.len() - 1)])
}

/// The rows for a right click held on the tank (js `quickMenuItems` with `onTank`): follow, recon (with `recon_ahead`
/// metres, when the campaign's recon is there), hold; "Seguimi" and "Fermi qui" from the orders' table `t`. Numbered
/// 1, 2, 3.
pub fn tank_items(t: &OrderTable, recon_ahead: Option<f32>) -> Vec<OrderItem> {
    let row = |id: &str, act| {
        let r = t.row(id);
        OrderItem { key: String::new(), label: r.label(""), col: hex(&r.color), desc: r.desc.clone(), act }
    };
    let mut items = vec![row("follow", OrderAct::Task(Command::Follow))];
    if let Some(ahead) = recon_ahead {
        items.push(OrderItem {
            key: String::new(),
            label: "Avanti in ricognizione".into(),
            col: hex("#9fd8ff"),
            desc: format!("Vanno {ahead:.0} m davanti al carro, di riparo in riparo; al primo contatto si fermano e dicono cosa vedono."),
            act: OrderAct::Recon,
        });
    }
    items.push(row("hold", OrderAct::Task(Command::Hold)));
    for (i, it) in items.iter_mut().enumerate() {
        it.key = if i < 9 { (i + 1).to_string() } else { String::new() };
    }
    items
}

/// The point behind the tank a following squad goes to: `behind` metres off its tail.
pub fn behind_tank(pos: Vec2, heading: f32, behind: f32) -> Vec2 {
    pos - Vec2::new(heading.sin(), heading.cos()) * behind
}

/// The next row from `k` going `dir` (1 down, -1 up), wrapping round (js `menuStep`).
pub fn step_row(n: usize, k: Option<usize>, dir: i32) -> Option<usize> {
    if n == 0 {
        return None;
    }
    let n = n as i32;
    let from = match k {
        Some(k) => k as i32,
        None if dir > 0 => -1,
        None => n,
    };
    Some((from + dir).rem_euclid(n) as usize)
}

/// The room a row's label has, from its left to the row's number margin on the right, in a menu `w` wide.
fn label_room(w: f32) -> f32 {
    let o = om();
    o.bar_x + o.bar_w + (w - W) - (o.num_x - o.bar_x) - o.label_x
}

/// The menu's width for its rows: the drawing's, wider when a row's label would not fit whole (the coordinator,
/// 2026-12-22: every row read whole). Its plain middle is drawn longer ([`wide`]), its ends as drawn.
pub fn width(items: &[OrderItem]) -> f32 {
    let need = items.iter().map(|it| Paint::measure_px(&it.label, 14.0)).fold(0.0, f32::max);
    W + (need - label_room(W)).max(0.0).ceil()
}

/// A label cut to `room` pixels, "..." after it when cut (the menu's rows are never cut at its [`width`]).
fn fit(label: &str, room: f32) -> String {
    let mut out = label.to_owned();
    while Paint::measure_px(&out, 14.0) > room && out.pop().is_some() {}
    if out.len() < label.len() {
        out.push_str("...");
    }
    out
}

/// One of the menu's pieces `w` wide: as drawn up to its plain middle (every piece is all alike from 20 to 212 px),
/// that column drawn longer, then its right end as drawn, so no pixel of the drawing is stretched out of shape.
#[allow(clippy::too_many_arguments)]
fn wide(p: &mut Paint, name: &str, x: f32, y: f32, w: f32, h: f32, tint: Color) {
    const CUT: f32 = 120.0;
    if w <= W {
        p.v01_sprite(name, None, x, y, W, h, tint);
        return;
    }
    let extra = w - W;
    p.v01_sprite(name, Some(Rect::new(0.0, 0.0, CUT, h)), x, y, CUT, h, tint);
    p.v01_sprite(name, Some(Rect::new(CUT, 0.0, CUT + 1.0, h)), x + CUT, y, extra + 1.0, h, tint);
    p.v01_sprite(name, Some(Rect::new(CUT + 1.0, 0.0, W, h)), x + CUT + extra + 1.0, y, W - CUT - 1.0, h, tint);
}

/// The menu's height for its rows: the drawing's top, a row each, its foot.
fn height(rows: usize) -> f32 {
    let o = om();
    o.top_h + rows as f32 * o.row_h + o.foot_h
}

/// Opens, draws and drives the menu (js `openMenu`, `menuInput`, `drawMenu`).
#[allow(clippy::too_many_arguments)]
pub fn draw_order_menu(
    mut paint: ResMut<Paint>,
    screen: Res<Screen>,
    keys: Res<ButtonInput<KeyCode>>,
    vt: Res<Time<Virtual>>,
    cfg: Res<GameConfig>,
    mut menu: ResMut<OrderMenu>,
    mut follow: ResMut<Following>,
    (run, mut recon): (Option<Res<CampaignRun>>, Option<ResMut<Recon>>),
    mut inf: Option<ResMut<Infantry>>,
) -> Result<(), String> {
    if *screen != Screen::Play || !super::aids::orders_on(&vt) {
        menu.open = None;
        menu.want = None;
        // The rows asked for go with the menu that did not open: the next one is the tank's unless asked again.
        menu.want_items = None;
        menu.hold = None;
        return Ok(());
    }
    if let Some(s) = menu.want.take() {
        let ahead = recon.is_some().then(|| run.as_ref().map(|r| r.cat.r("tactics.recon_ahead") as f32)).flatten();
        let items = menu.want_items.take().unwrap_or_else(|| tank_items(&cfg.infantry.orders, ahead));
        let h = height(items.len());
        // At the mouse; with no mouse on the window (the automatic run), in the middle.
        let on = paint.mouse.x >= 0.0 && paint.mouse.y >= 0.0 && paint.mouse.x <= paint.w && paint.mouse.y <= paint.h;
        let at = if on { paint.mouse } else { Vec2::new(paint.w / 2.0, paint.h / 2.0) };
        let x = (at.x + 6.0).min(paint.w - width(&items) - 8.0);
        let y = (at.y + 6.0).min(paint.h - h - 8.0).max(8.0);
        menu.open = Some(OpenMenu { squad: s, x, y, items, sel: None, mouse: paint.mouse });
    }
    let Some(mut m) = menu.open.take() else { return Ok(()) };
    let p = &mut *paint;
    let o = om();
    let h = height(m.items.len());
    let mw = width(&m.items);
    // The input.
    let hover = (p.mouse.x >= m.x && p.mouse.x <= m.x + mw && p.mouse.y >= m.y + o.top_h)
        .then(|| ((p.mouse.y - m.y - o.top_h) / o.row_h).floor() as usize)
        .filter(|&k| k < m.items.len());
    // the foot's lines: a click on the fire rule's or the pace's cycles it and the menu stays open (the director)
    let foot = m.y + o.top_h + m.items.len() as f32 * o.row_h;
    let on_line = |dy: f32| p.mouse.x >= m.x && p.mouse.x <= m.x + mw && p.mouse.y >= foot + dy - o.text_dy && p.mouse.y < foot + dy - o.text_dy + o.row_h;
    let (roe_hit, pace_hit) = (on_line(o.roe[1]), on_line(o.pace[1]));
    if p.mouse != m.mouse {
        m.mouse = p.mouse;
        if hover.is_some() {
            m.sel = hover;
        }
    }
    let back = keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]);
    if keys.just_pressed(KeyCode::Tab) {
        m.sel = step_row(m.items.len(), m.sel, if back { -1 } else { 1 });
    }
    if keys.just_pressed(KeyCode::ArrowDown) {
        m.sel = step_row(m.items.len(), m.sel, 1);
    }
    if keys.just_pressed(KeyCode::ArrowUp) {
        m.sel = step_row(m.items.len(), m.sel, -1);
    }
    let mut pick = None;
    if keys.any_just_pressed([KeyCode::Enter, KeyCode::NumpadEnter, KeyCode::Space]) {
        pick = m.sel;
    }
    const DIGITS: [KeyCode; 9] = [KeyCode::Digit1, KeyCode::Digit2, KeyCode::Digit3, KeyCode::Digit4, KeyCode::Digit5, KeyCode::Digit6, KeyCode::Digit7, KeyCode::Digit8, KeyCode::Digit9];
    if pick.is_none() {
        pick = DIGITS.iter().take(m.items.len()).position(|&k| keys.just_pressed(k));
    }
    let mut close = keys.just_pressed(KeyCode::Escape);
    if pick.is_none() && p.click {
        p.click = false;
        menu.swallow = true;
        if roe_hit || pace_hit {
            if let Some(i) = inf.as_deref_mut()
                && let Some(q) = i.squads.get(m.squad)
            {
                if roe_hit {
                    let next = q.posture.next();
                    i.squads[m.squad].posture = next;
                } else {
                    let next = q.pace.next();
                    set_pace(i, m.squad, next);
                }
            }
        } else {
            match hover {
                Some(k) => pick = Some(k),
                None => close |= !(p.mouse.x >= m.x && p.mouse.x <= m.x + mw && p.mouse.y >= m.y && p.mouse.y <= m.y + h),
            }
        }
    }
    if let Some(k) = pick {
        menu.swallow = true;
        let s = m.squad;
        match m.items[k].act {
            OrderAct::Recon => {
                follow.set(s, false);
                if let Some(r) = recon.as_mut() {
                    r.start(s);
                }
            }
            // every order, "Seguimi" and "Fermi qui" too, goes to the squads picked and through `orders::give`
            OrderAct::Task(cmd) => menu.sent = Some((s, cmd)),
            OrderAct::Locked => {}
        }
        return Ok(());
    }
    if close {
        return Ok(());
    }
    // The drawing: the director's menu (interface v01) in three bands, the top with the squad's band in its colour and
    // name, a band a row (the one chosen on its colour), the foot with the fire rule and the pace, both a click away.
    let mc = sq_color(inf.as_ref().map_or(m.squad + 1, |i| i.number(m.squad)) - 1);
    wide(p, "ORDER_TOP", m.x, m.y, mw, o.top_h, Color::WHITE);
    wide(p, "ORDER_BAND", m.x, m.y, mw, o.top_h, mc);
    p.solid(m.x, m.y, mw, h);
    let sq = inf.as_ref().and_then(|i| i.squads.get(m.squad));
    let title = sq.map_or_else(|| format!("SQUADRA {}", m.squad + 1), |q| menu_title(&q.name));
    p.ink_text(title, m.x + o.title[0], m.y + o.title[1], Color::WHITE, Align::Left);
    for (k, it) in m.items.iter().enumerate() {
        let y = m.y + o.top_h + k as f32 * o.row_h;
        wide(p, "ORDER_ROW", m.x, y, mw, o.row_h, Color::WHITE);
        if m.sel == Some(k) {
            p.fill_rect(m.x + o.bar_x, y, o.bar_w + (mw - W), o.row_h, mc);
        }
        p.ink_text((k + 1).to_string(), m.x + o.num_x, y + o.text_dy, Color::WHITE, Align::Left);
        let label = fit(&it.label, label_room(mw));
        // a special the men have not the level for yet: grey (design/soldati.md §5)
        let ink = if it.act == OrderAct::Locked { Color::srgb(0.55, 0.52, 0.48) } else { Color::WHITE };
        p.ink_text(label, m.x + o.label_x, y + o.text_dy, ink, Align::Left);
        p.command(m.x, y, mw, o.row_h, it.desc.clone());
    }
    wide(p, "ORDER_FOOT", m.x, foot, mw, o.foot_h, Color::WHITE);
    if let Some(q) = sq {
        p.ink_text("ROE:", m.x + o.roe[0], foot + o.roe[1], Color::WHITE, Align::Left);
        p.ink_text(q.posture.names().0, m.x + o.roe_value_x, foot + o.roe[1], Color::WHITE, Align::Left);
        p.command(m.x, foot + o.roe[1] - o.text_dy, mw, o.row_h, "Regola d'ingaggio: un clic la cambia (X)");
        p.ink_text("Andatura:", m.x + o.pace[0], foot + o.pace[1], Color::WHITE, Align::Left);
        p.ink_text(q.pace.name(), m.x + o.pace_value_x, foot + o.pace[1], Color::WHITE, Align::Left);
        p.command(m.x, foot + o.pace[1] - o.text_dy, mw, o.row_h, "Andatura: un clic la cambia (Z)");
    }
    menu.open = Some(m);
    Ok(())
}

/// The squads on "Seguimi" (phase 6, slice 3): the infantry is told who follows, and the tank's formation puts them on
/// their posts round it (systems/formation.rs, js formation.js `escortPosts`). A squad with no man alive stops following.
pub fn follow_tank(mut follow: ResMut<Following>, inf: Option<ResMut<Infantry>>) {
    let Some(mut inf) = inf else { return };
    for (s, on) in std::mem::take(&mut follow.asked) {
        if s < inf.squads.len() {
            crate::systems::formation::set_follow(&mut inf, s, on);
        }
    }
    // a squad with no man alive stops following; what the squads do is what the interface shows
    for s in 0..inf.squads.len() {
        if inf.squads[s].follows && !inf.squads[s].soldiers.iter().any(|m| m.alive()) {
            crate::systems::formation::set_follow(&mut inf, s, false);
        }
    }
    let now: Vec<bool> = inf.squads.iter().map(|q| q.follows).collect();
    if follow.now != now {
        follow.now = now;
    }
}

/// The campaign's automatic run with `RUSTLINE_AUTO_MENU` set: 3 s into the sector the pause, squad 1 picked, the
/// menu opened on the tank with "Avanti in ricognizione" highlighted, a screenshot (`porting-interfaccia-menu-ordini.png`
/// in the run's folder), then that row sent and time running again.
#[allow(clippy::too_many_arguments)]
pub fn auto_menu(
    mut commands: Commands,
    real: Res<Time<Real>>,
    mut vt: ResMut<Time<Virtual>>,
    run: Option<Res<CampaignRun>>,
    play: Option<Res<crate::campaign::sector::SectorPlay>>,
    mut inf: Option<ResMut<Infantry>>,
    mut menu: ResMut<OrderMenu>,
    mut recon: Option<ResMut<Recon>>,
    mut st: Local<(u8, f32)>,
) {
    use bevy::render::view::screenshot::{Screenshot, save_to_disk};
    let Some(dir) = run.as_ref().and_then(|r| r.auto.clone()) else { return };
    if std::env::var_os("RUSTLINE_AUTO_MENU").is_none() || !play.is_some_and(|p| p.ready) {
        return;
    }
    let Some(inf) = inf.as_mut() else { return };
    let now = real.elapsed_secs();
    match st.0 {
        0 => *st = (1, now),
        1 if now - st.1 > 3.0 && !inf.squads.is_empty() => {
            vt.pause();
            inf.selected = Some(0);
            menu.want = Some(0);
            *st = (2, now);
        }
        2 if menu.open.is_some() => {
            if let Some(m) = menu.open.as_mut() {
                m.sel = m.items.iter().position(|i| i.act == OrderAct::Recon).or(Some(0));
            }
            if now - st.1 > 1.0 {
                let _ = std::fs::create_dir_all(&dir);
                let path = dir.join("porting-interfaccia-menu-ordini.png");
                commands.spawn(Screenshot::primary_window()).observe(save_to_disk(path.clone()));
                println!("rustline menu ordini: screenshot {}", path.display());
                *st = (3, now);
            }
        }
        3 if now - st.1 > 1.0 => {
            let rows: Vec<String> = menu.open.as_ref().map(|m| m.items.iter().map(|i| format!("{} {}", i.key, i.label)).collect()).unwrap_or_default();
            println!("rustline menu ordini: righe [{}], si manda la ricognizione", rows.join(", "));
            menu.open = None;
            if let Some(r) = recon.as_mut() {
                r.start(0);
            }
            vt.unpause();
            *st = (4, now);
        }
        _ => {}
    }
}

/// The menu's title from a squad's name, in capitals: "SQUADRA" goes before it once, never twice when the name
/// already begins with it ("Squadra 1" gives "SQUADRA 1", "Lupi" gives "SQUADRA LUPI").
///
/// ```
/// use rustline::presentation::ordermenu::menu_title;
/// assert_eq!(menu_title("Squadra 1"), "SQUADRA 1");
/// assert_eq!(menu_title("Lupi"), "SQUADRA LUPI");
/// ```
pub fn menu_title(name: &str) -> String {
    squad_label(name).to_uppercase()
}

/// A squad's name as said in a line: "Squadra" before it once, never twice when the name already begins with it
/// ("Squadra 1" stays "Squadra 1", "Lupi" gives "Squadra Lupi").
///
/// ```
/// use rustline::presentation::ordermenu::squad_label;
/// assert_eq!(squad_label("Squadra 1"), "Squadra 1");
/// assert_eq!(squad_label("Lupi"), "Squadra Lupi");
/// ```
pub fn squad_label(name: &str) -> String {
    let n = name.trim();
    if n.to_lowercase().starts_with("squadra") { n.to_owned() } else { format!("Squadra {n}") }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tank_menu_has_follow_recon_hold_numbered() {
        let items = tank_items(&OrderTable::builtin(), Some(25.0));
        let rows: Vec<(&str, &str, OrderAct)> = items.iter().map(|i| (i.key.as_str(), i.label.as_str(), i.act)).collect();
        assert_eq!(rows, vec![("1", "Seguimi", OrderAct::Task(Command::Follow)), ("2", "Avanti in ricognizione", OrderAct::Recon), ("3", "Fermi qui", OrderAct::Task(Command::Hold))]);
        assert!(items[1].desc.contains("25 m"), "the recon row says how far: {}", items[1].desc);
    }

    #[test]
    fn without_the_campaign_recon_the_menu_has_two_rows() {
        let labels: Vec<String> = tank_items(&OrderTable::builtin(), None).into_iter().map(|i| format!("{} {}", i.key, i.label)).collect();
        assert_eq!(labels, vec!["1 Seguimi", "2 Fermi qui"]);
    }

    /// The coordinator, 2026-12-22: every row of the menu is read whole. Each order's name with a long thing it names
    /// and the grey row of a level to come («Liv.N ·», design/soldati.md §5) fit the menu's width; a menu of short rows
    /// keeps the drawing's.
    #[test]
    fn every_row_of_the_menu_is_read_whole_and_short_rows_keep_the_drawings_width() {
        // Arrange: the shipped table, what a row names as long as the storm's flashbangs and grenades left
        let t = OrderTable::builtin();
        let row = |label: String| OrderItem { key: "1".into(), label, col: Color::WHITE, desc: String::new(), act: OrderAct::Task(Command::Hold) };
        let labels: Vec<String> = t.rows.iter().flat_map(|r| [r.label(if r.id == "storm" { " (flashbang 12, granate 12)" } else { " (flashbang 12)" }), format!("Liv.3 · {}", r.short)]).collect();
        // Act / Assert
        for l in &labels {
            let w = width(&[row(l.clone())]);
            assert_eq!(fit(l, label_room(w)), *l, "cut at {w} px");
            assert!(w < 480.0, "{l}: {w} px (the screen is 1280)");
        }
        let all: Vec<OrderItem> = labels.iter().cloned().map(row).collect();
        let w = width(&all);
        assert!(all.iter().all(|it| fit(&it.label, label_room(w)) == it.label));
        assert_eq!(width(&tank_items(&t, None)), W, "short rows: the menu as drawn");
        assert!(width(&tank_items(&t, Some(25.0))) > W, "«Avanti in ricognizione» was cut");
    }

    #[test]
    fn the_highlight_wraps_round() {
        assert_eq!(step_row(3, None, 1), Some(0));
        assert_eq!(step_row(3, None, -1), Some(2));
        assert_eq!(step_row(3, Some(2), 1), Some(0));
        assert_eq!(step_row(3, Some(0), -1), Some(2));
        assert_eq!(step_row(0, None, 1), None);
    }

    #[test]
    fn following_is_behind_the_tail() {
        let p = behind_tank(Vec2::new(10.0, 10.0), 0.0, 14.0);
        assert!((p - Vec2::new(10.0, -4.0)).length() < 1e-4, "{p}");
        let mut f = Following::default();
        f.set(2, true);
        assert!(f.on(2) && !f.on(0));
        f.set(2, false);
        assert!(!f.on(2));
    }
}
