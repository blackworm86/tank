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
    paint::{Align, Paint, hc, hex, rgba},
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

/// The menu's layout, logical pixels (js `MENU`).
const W: f32 = 300.0;
const ROW: f32 = 26.0;
const HEAD: f32 = 26.0;
/// The row of the four paces under the title (design/percezione-informazione.md §4.1).
const PACE_ROW: f32 = 30.0;
/// Where the orders' rows start, from the menu's top.
const TOP: f32 = HEAD + PACE_ROW;
const PAD: f32 = 6.0;
const FOOT: f32 = 36.0;
const DESC_SIZE: f32 = 11.0;

/// What a row does. The full menu adds its orders here.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum OrderAct {
    /// "Avanti in ricognizione" (js `orderRecon`, [`Recon::start`]).
    Recon,
    /// An order of the full menu (phase 6, slice 2): sent to the squads picked by `squad_view` (`OrderMenu::sent`).
    Task(crate::systems::orders::Command),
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
            desc: format!("Vanno {ahead:.0} m davanti al carro, in silenzio e di riparo in riparo; al primo contatto si fermano al coperto e dicono cosa vedono e dove."),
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

/// The menu's height for its rows and the foot's lines.
fn height(rows: usize, lines: usize) -> f32 {
    TOP + rows as f32 * ROW + PAD + FOOT + lines.saturating_sub(2) as f32 * 13.0
}

/// The foot's lines: as many as the longest description needs, at least two.
fn foot_lines(items: &[OrderItem]) -> usize {
    items.iter().map(|it| Paint::wrap(&it.desc, W - 34.0, DESC_SIZE).len()).max().unwrap_or(1).max(2)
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
        let h = height(items.len(), foot_lines(&items));
        // At the mouse; with no mouse on the window (the automatic run), in the middle.
        let on = paint.mouse.x >= 0.0 && paint.mouse.y >= 0.0 && paint.mouse.x <= paint.w && paint.mouse.y <= paint.h;
        let at = if on { paint.mouse } else { Vec2::new(paint.w / 2.0, paint.h / 2.0) };
        let x = (at.x + 6.0).min(paint.w - W - 8.0);
        let y = (at.y + 6.0).min(paint.h - h - 8.0).max(8.0);
        menu.open = Some(OpenMenu { squad: s, x, y, items, sel: None, mouse: paint.mouse });
    }
    let Some(mut m) = menu.open.take() else { return Ok(()) };
    let p = &mut *paint;
    let lines = foot_lines(&m.items);
    let h = height(m.items.len(), lines);
    // The input.
    let hover = (p.mouse.x >= m.x && p.mouse.x <= m.x + W && p.mouse.y >= m.y + TOP)
        .then(|| ((p.mouse.y - m.y - TOP) / ROW).floor() as usize)
        .filter(|&k| k < m.items.len());
    // the pace row: a click on one of the four sets the squad's pace and the menu stays open
    let chip = (p.mouse.y >= m.y + HEAD && p.mouse.y < m.y + TOP).then(|| pace_at(p.mouse.x - m.x - 8.0, W - 16.0)).flatten();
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
        if let Some(pace) = chip {
            if let Some(i) = inf.as_deref_mut() {
                set_pace(i, m.squad, pace);
            }
        } else {
            match hover {
                Some(k) => pick = Some(k),
                None => close |= !(p.mouse.x >= m.x && p.mouse.x <= m.x + W && p.mouse.y >= m.y && p.mouse.y <= m.y + h),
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
        }
        return Ok(());
    }
    if close {
        return Ok(());
    }
    // The drawing (js `drawMenu`).
    let mc = sq_color(inf.as_ref().map_or(m.squad + 1, |i| i.number(m.squad)) - 1);
    p.rrect(m.x, m.y, W, h, 7.0, Some(rgba(18, 14, 11, 0.94)), Some(hc::EDGE));
    // its number (Infantry::number, the card's) and its name
    let title = inf.as_ref().and_then(|i| i.squads.get(m.squad).map(|q| format!("{} · {}", i.number(m.squad), q.name))).unwrap_or_else(|| format!("Squadra {}", m.squad + 1));
    p.text(title, m.x + 12.0, m.y + 14.0, 13.0, hc::GOLD, Align::Left);
    p.text("Tab · Invio · Esc", m.x + W - 10.0, m.y + 14.0, 11.0, hc::DIM, Align::Right);
    p.fill_rect(m.x, m.y + 4.0, 3.0, HEAD - 8.0, mc);
    // the four paces, the squad's lit (Corsa, Passo, Avanzata lenta, Furtiva)
    let now = inf.as_ref().and_then(|i| i.squads.get(m.squad)).map(|q| q.pace);
    let cw = (W - 16.0) / Pace::ALL.len() as f32;
    for (k, pace) in Pace::ALL.into_iter().enumerate() {
        let x = m.x + 8.0 + k as f32 * cw;
        let lit = now == Some(pace);
        let over = chip == Some(pace);
        let fill = if lit { rgba(79, 227, 224, 0.28) } else if over { rgba(79, 227, 224, 0.12) } else { rgba(60, 44, 30, 0.95) };
        p.rrect(x + 1.0, m.y + HEAD + 2.0, cw - 2.0, PACE_ROW - 6.0, 4.0, Some(fill), Some(if lit { hex(pace.tag().1) } else { hc::EDGE }));
        p.text(pace.tag().0, x + cw / 2.0, m.y + HEAD + PACE_ROW / 2.0 - 1.0, 11.0, if lit { hex(pace.tag().1) } else { hex("#e8dcc4") }, Align::Center);
    }
    let fy = m.y + h - (FOOT + lines.saturating_sub(2) as f32 * 13.0);
    p.fill_rect(m.x + 8.0, fy, W - 16.0, 1.0, rgba(142, 75, 39, 0.45));
    let sd = m.sel.and_then(|k| m.items.get(k));
    let (foot, fcol) = sd.map_or(("Mouse, Tab o frecce: scegli · Invio o click: ordina".to_string(), hc::DIM), |it| (it.desc.clone(), hex("#e8dcc4")));
    for (i, l) in Paint::wrap(&foot, W - 34.0, DESC_SIZE).into_iter().take(lines).enumerate() {
        p.text(l, m.x + 12.0, fy + 11.0 + i as f32 * 13.0, DESC_SIZE, fcol, Align::Left);
    }
    for (k, it) in m.items.iter().enumerate() {
        let y = m.y + TOP + k as f32 * ROW;
        if m.sel == Some(k) {
            p.rrect(m.x + 4.0, y + 1.0, W - 8.0, ROW - 2.0, 4.0, Some(rgba(79, 227, 224, 0.18)), None);
        }
        p.rrect(m.x + 10.0, y + 4.0, 20.0, 18.0, 3.0, Some(rgba(60, 44, 30, 0.95)), Some(hc::EDGE));
        p.text(it.key.clone(), m.x + 20.0, y + 13.0, 12.0, hc::GOLD, Align::Center);
        p.text(it.label.clone(), m.x + 40.0, y + 13.0, 13.0, it.col, Align::Left);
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
