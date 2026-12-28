//! The soldier's expanded card (the director, 2026-12-22; mockup design/interfaccia-v01/carta-espansa/, its rules in
//! gioco.js; design/interfaccia-v01.md): over the row of cards, as wide as his squad's block, the big portrait, his
//! name, Job, level, health and experience, his powers as keys and the one under the mouse told in words.
//!
//! - It opens once the mouse has rested on his small card [`CardTimes::open_s`], moves to the card beside it after
//!   [`CardTimes::next_s`], and closes [`CardTimes::close_s`] after the mouse left both (config/interfaccia.json
//!   `card_open`). It does not open while a card is dragged, a power waits for its point or a menu is open.
//! - The mouse over it is the card's alone ([`Expanded::grabs`]): no click, right click, drag, wheel or shot of the
//!   tank reaches the field or the buttons under it; a click on nothing in it does nothing.
//! - A key is one of [`KeyState`]; a power with a point to give closes the card and waits for the point
//!   ([`Expanded::aim`]); the right button cancels it.

use bevy::prelude::*;

use super::paint::{Align, Paint};
use super::ui_layout::CardTimes;

/// A man by his squad and place in it.
pub type Man = (usize, usize);

/// The card's size in the drawing's pixels (1280 x 720).
pub const W: f32 = 264.0;
/// See [`W`].
pub const H: f32 = 182.0;
/// A key's side.
pub const KEY: f32 = 36.0;
/// The first key's corner from the card's corner, and the step to the next.
const KEYS: Vec2 = Vec2::new(9.0, 88.0);
/// See [`KEYS`].
const KEY_STEP: f32 = 84.0;
/// A key's hot box: the key and its word on its right.
const KEY_HOT_W: f32 = 80.0;
/// The golden key «Scegli la specialità»: corner and size from the card's corner.
const PROMO: [f32; 4] = [56.0, 51.0, 196.0, 22.0];
/// The pixel letters' size.
const LETTERS: f32 = 14.0;
/// His Job's symbol: corner and side from the card's corner, between his name and the health line, left of the Job's
/// name (the coordinator, 2026-12-24: drawn whole at 32 it covered «Salute»).
pub const SYMBOL: [f32; 3] = [64.0, 28.0, 16.0];
/// The lines of words on the card, as their letters stand (top, foot) from its corner: his name, his Job, «Salute».
pub const LINES: [(f32, f32); 3] = [(10.0, 21.0), (32.0, 43.0), (45.0, 56.0)];
/// Where the Job's name starts, from the card's corner.
const JOB_X: f32 = 84.0;
/// How long a key pressed is drawn down before its power is used, seconds (gioco.js: 110 ms).
pub const PRESS_S: f32 = 0.11;

/// The card's corner over squad block `s`: the block's first card at `first_card_x`, the row of cards at `row_y`.
pub fn corner(first_card_x: f32, row_y: f32) -> Vec2 {
    Vec2::new(first_card_x - 20.0, row_y - H - 1.0)
}

/// The box the card holds the mouse in, from its corner: the card and its shadow.
pub fn grab_box(at: Vec2) -> Rect {
    Rect::new(at.x - 4.0, at.y - 4.0, at.x + W + 4.0, at.y + H + 2.0)
}

/// A power waiting for its point on the field: the man, the power's id and its order.
#[derive(Clone, Debug, PartialEq)]
pub struct Aim {
    /// The man who will do it, he alone (the director, 2026-12-22: «Solo lui»).
    pub man: Man,
    /// The power (`power.<id>`).
    pub power: String,
    /// Its order (config/orders.toml id).
    pub order: String,
}

/// Where the expanded card is.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct Expanded {
    /// The man whose card is open.
    pub open: Option<Man>,
    /// The small card the mouse rests on, since when (real seconds).
    rest: Option<(Man, f32)>,
    /// The mouse left the cards at this time.
    leave: Option<f32>,
    /// The card's box the last frame it was drawn: the mouse there is the card's alone.
    pub grab: Option<Rect>,
    /// A key pressed, drawn down until this time, its power then used.
    pub down: Option<(usize, f32)>,
    /// A power waiting for its point.
    pub aim: Option<Aim>,
    /// The man's name, for the radio while his power waits for its point.
    pub aim_name: String,
    /// Orders asked of one man alone: the man, the order (config/orders.toml id) and its point, none for an order
    /// that goes at once (the Stimolanti); [`drive_aim`] hands them on.
    pub asked: Vec<(Man, String, Option<Vec2>)>,
    /// Radio lines to say: who and what.
    pub said: Vec<(String, String)>,
}

impl Expanded {
    /// One frame of the card's opening and closing (gioco.js `tick`): `under` the small card under the mouse,
    /// `on_card` the mouse over the open card, `blocked` a drag, an aim or a menu (nothing opens), `now` real seconds.
    pub fn tick(&mut self, under: Option<Man>, on_card: bool, blocked: bool, now: f32, t: &CardTimes) {
        let under = if blocked { None } else { under };
        match under {
            Some(u) if self.open != Some(u) => match self.rest {
                Some((r, t0)) if r == u => {
                    let wait = if self.open.is_some() { t.next_s } else { t.open_s };
                    if now - t0 >= wait {
                        (self.open, self.leave, self.down) = (Some(u), None, None);
                    }
                }
                _ => self.rest = Some((u, now)),
            },
            _ => self.rest = None,
        }
        if self.open.is_some() && under.is_none() && !on_card {
            let t0 = *self.leave.get_or_insert(now);
            if now - t0 >= t.close_s {
                self.close();
            }
        } else {
            self.leave = None;
        }
    }

    /// Closes the card.
    pub fn close(&mut self) {
        (self.open, self.leave, self.down, self.grab) = (None, None, None, None);
    }

    /// Man `man`'s power `r` used from his card: with a point to give, the card closes and the cursor waits for it;
    /// else the order goes at once. Either way the radio says it in his name.
    pub fn use_power(&mut self, man: Man, name: &str, r: &PowerRow) {
        if r.aim.is_empty() {
            self.asked.push((man, r.order.clone(), None));
            self.said.push((name.to_owned(), format!("{}, subito!", r.name)));
        } else {
            self.aim = Some(Aim { man, power: r.id.clone(), order: r.order.clone() });
            self.aim_name = name.to_owned();
            self.said.push((name.to_owned(), format!("indica {}. Destro o Esc annulla.", r.aim)));
        }
        self.close();
    }

    /// The mouse at `mouse` is the open card's alone.
    pub fn grabs(&self, mouse: Vec2) -> bool {
        self.open.is_some() && self.grab.is_some_and(|r| r.contains(mouse))
    }
}

/// A power's key.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum KeyState {
    /// To press.
    Ready,
    /// Waiting: seconds left and the share of the wait left (0-1).
    Cooling(f32, f32),
    /// Not opened yet: the level that opens it.
    Locked(u32),
    /// Out of the tank's radio: not to press.
    Deaf,
    /// Works by itself: dark, not to press.
    Auto,
    /// Not in the game yet (`coming` in data/base/jobs.toml): off, «In arrivo».
    Coming,
    /// Nothing left of what it uses (the squad's flashbangs, its grenades): off, «Finite».
    Empty,
    /// He rides a vehicle: off until he is afoot.
    Aboard,
    /// He has fallen: off.
    Down,
}

/// A key's state from the game's own reading of the power ([`crate::systems::jobs::power_state`], design/soldati.md
/// §5): `press`, a key to press; a power that works by itself and is ready shows «Auto».
///
/// ```
/// use rustline::presentation::expanded_card::{KeyState, from_power};
/// use rustline::systems::jobs::PowerState;
/// assert_eq!(from_power(true, PowerState::Ready), KeyState::Ready);
/// assert_eq!(from_power(false, PowerState::Ready), KeyState::Auto);
/// assert_eq!(from_power(true, PowerState::Wait(15.0, 60.0)), KeyState::Cooling(15.0, 0.25));
/// assert_eq!(from_power(true, PowerState::NoRadio), KeyState::Deaf);
/// ```
pub fn from_power(press: bool, s: crate::systems::jobs::PowerState) -> KeyState {
    use crate::systems::jobs::PowerState as P;
    match s {
        P::Ready | P::NotHis => {
            if press {
                KeyState::Ready
            } else {
                KeyState::Auto
            }
        }
        P::Wait(left, total) => KeyState::Cooling(left, if total > 0.0 { (left / total).clamp(0.0, 1.0) } else { 1.0 }),
        P::Locked(l) => KeyState::Locked(l),
        P::NoRadio => KeyState::Deaf,
        P::NoStock => KeyState::Empty,
        P::Coming => KeyState::Coming,
        P::Aboard => KeyState::Aboard,
        P::Down => KeyState::Down,
    }
}

/// A power's key state (gioco.js `stateOf`): `press` it is pressed (an order), `coming` not in the game yet, `need`
/// the level that opens it and `level` his, `heard` in the tank's radio, `wait` its seconds left and its whole wait.
///
/// ```
/// use rustline::presentation::expanded_card::{KeyState, key_state};
/// assert_eq!(key_state(true, false, 2, 1, true, None), KeyState::Locked(2));
/// assert_eq!(key_state(true, false, 1, 1, false, None), KeyState::Deaf);
/// assert_eq!(key_state(false, false, 1, 1, false, None), KeyState::Auto);
/// assert_eq!(key_state(true, false, 1, 3, true, Some((10.0, 40.0))), KeyState::Cooling(10.0, 0.25));
/// ```
pub fn key_state(press: bool, coming: bool, need: u32, level: u32, heard: bool, wait: Option<(f32, f32)>) -> KeyState {
    let cooling = wait.filter(|w| w.0 > 0.0).map(|(left, all)| KeyState::Cooling(left, if all > 0.0 { (left / all).min(1.0) } else { 1.0 }));
    if coming {
        KeyState::Coming
    } else if level < need {
        KeyState::Locked(need)
    } else if !press {
        cooling.unwrap_or(KeyState::Auto)
    } else if !heard {
        KeyState::Deaf
    } else {
        cooling.unwrap_or(KeyState::Ready)
    }
}

/// What the mouse is over on the card.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Hot {
    /// Key `i`.
    Key(usize),
    /// The golden key of the promotion.
    Promo,
}

/// What is under `mouse` on the card at `at` with `keys` keys, the golden key shown if `promo` (gioco.js `hotOf`).
pub fn hot_at(at: Vec2, mouse: Vec2, keys: usize, promo: bool) -> Option<Hot> {
    let m = mouse - at;
    let inside = |x: f32, y: f32, w: f32, h: f32| m.x >= x && m.y >= y && m.x < x + w && m.y < y + h;
    if promo && inside(PROMO[0], PROMO[1], PROMO[2], PROMO[3]) {
        return Some(Hot::Promo);
    }
    let (step, hot_w) = key_step(keys);
    (0..keys).find(|&i| inside(KEYS.x + i as f32 * step, KEYS.y, hot_w, KEY)).map(Hot::Key)
}

/// Whether a Job's name fits its line on the card, before his level's pips (a longer one gives its `unit.<id>.short`,
/// the super specialists', design/ratti-nuove-unita.md §2).
pub fn job_fits(job: &str) -> bool {
    Paint::measure_px(job, LETTERS) <= W - 46.0 - 84.0 - 4.0
}

/// The step from a key to the next on a card with `keys` keys, and a key's hot box: three keys each with its word
/// beside it; more (a super specialist's two trades, design/ratti-nuove-unita.md §2) closer, within the card, without
/// their words (the lock and the line under the keys say the rest).
pub fn key_step(keys: usize) -> (f32, f32) {
    if keys <= 3 {
        return (KEY_STEP, KEY_HOT_W);
    }
    (((W - 2.0 * KEYS.x - KEY) / (keys - 1) as f32).floor().min(KEY_STEP), KEY)
}

/// A key as the card shows it.
#[derive(Clone, Debug, PartialEq)]
pub struct KeyView {
    /// The power's id: its icon `poteri/<id>`.
    pub id: String,
    /// Pressed (an order) or working by itself.
    pub press: bool,
    /// Its state.
    pub state: KeyState,
    /// Its name and what it does.
    pub name: String,
    /// See `name`.
    pub desc: String,
}

/// A soldier as his card shows him.
#[derive(Clone, Debug, PartialEq)]
pub struct CardView {
    /// His name.
    pub name: String,
    /// His Job's unit kind (the symbol) and its name.
    pub kind: String,
    /// See `kind`.
    pub job: String,
    /// His level, 0-3.
    pub level: u32,
    /// His health and experience, shares 0-1.
    pub hp: f32,
    /// See `hp`.
    pub xp: f32,
    /// Ready for a new Job: the golden key instead of the bars.
    pub ready: bool,
    /// His squad's colour, grey out of the radio.
    pub tint: Color,
    /// His powers.
    pub keys: Vec<KeyView>,
}

/// A colour of the mockup by its `#rrggbb` bytes.
const fn rgb(r: u8, g: u8, b: u8) -> Color {
    Color::srgb(r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0)
}

const SHADOW: Color = Color::srgba(10.0 / 255.0, 13.0 / 255.0, 10.0 / 255.0, 0.69);
const DARK: Color = rgb(0x24, 0x2d, 0x24);
const GREY: Color = rgb(0x8a, 0x8a, 0x8a);
const OFF: Color = rgb(0x5c, 0x62, 0x5c);
const RIM: Color = rgb(0x3b, 0x44, 0x3b);
const DESC: Color = rgb(0xb9, 0xc2, 0xb9);
const AMBER: Color = rgb(0xff, 0x7a, 0x14);
const GOLD: Color = rgb(0xff, 0xd3, 0x6a);
const YELLOW: Color = rgb(0xff, 0xf2, 0x3d);

/// The mockup's eight-sided box (gioco.js `oct`): its corners cut 4 pixels.
fn oct(p: &mut Paint, x: f32, y: f32, w: f32, h: f32, c: Color) {
    p.fill_rect(x + 4.0, y, w - 8.0, h, c);
    p.fill_rect(x + 2.0, y + 2.0, w - 4.0, h - 4.0, c);
    p.fill_rect(x, y + 4.0, w, h - 8.0, c);
}

/// A line of pixel letters with its foot at `foot` (the mockup's alphabetic baseline).
fn words(p: &mut Paint, s: impl Into<String>, x: f32, foot: f32, c: Color, align: Align) {
    p.text_px(s, x, foot - 4.0, LETTERS, c, align);
}

/// A key (gioco.js `key`) with its corner at (x, y): an order's key white and lit when ready, raised with a shadow and
/// pressed down 2 pixels; a power that works by itself a dark one.
fn key(p: &mut Paint, x: f32, y: f32, k: &KeyView, tint: Color, over: bool, pressed: bool) {
    let o = if pressed { 2.0 } else { 0.0 };
    if k.press {
        if !pressed {
            oct(p, x + 3.0, y + 3.0, KEY, KEY, rgb(0x0a, 0x0d, 0x0a));
        }
        let live = k.state == KeyState::Ready;
        oct(p, x + o, y + o, KEY, KEY, if live { Color::WHITE } else if over { rgb(0xbb, 0xbb, 0xbb) } else { OFF });
        oct(p, x + o + 2.0, y + o + 2.0, KEY - 4.0, KEY - 4.0, if live { if over { YELLOW } else { tint } } else { DARK });
    } else {
        oct(p, x, y, KEY, KEY, if over { Color::WHITE } else { RIM });
        oct(p, x + 2.0, y + 2.0, KEY - 4.0, KEY - 4.0, rgb(0x14, 0x19, 0x14));
    }
    // the icon as drawn, or its shape alone in grey (not opened, out of the radio, not in the game yet)
    let dim = match k.state {
        KeyState::Locked(_) | KeyState::Coming | KeyState::Empty | KeyState::Down => Some(OFF),
        KeyState::Deaf | KeyState::Aboard => Some(GREY),
        _ => None,
    };
    match dim {
        Some(c) => p.v01_sprite(&format!("poteri/{}_spento", k.id), None, x + o + 4.0, y + o + 4.0, 28.0, 28.0, c),
        None => p.v01_sprite(&format!("poteri/{}", k.id), None, x + o + 4.0, y + o + 4.0, 28.0, 28.0, Color::WHITE),
    }
    if let KeyState::Cooling(_, share) = k.state {
        let h = (16.0 * share).round() * 2.0;
        p.fill_rect(x + 2.0, y + 2.0, KEY - 4.0, h, Color::srgba(0.0, 0.0, 0.0, 0.69));
    }
    if matches!(k.state, KeyState::Locked(_) | KeyState::Coming) {
        p.v01_sprite("poteri/lock", None, x + 18.0, y + 18.0, 22.0, 22.0, Color::WHITE);
    }
}

/// The word beside a key, and whether it is white (to press), amber (waiting, out of the radio) or grey.
pub fn key_word(s: KeyState) -> (String, Color) {
    match s {
        KeyState::Ready => ("Usa".into(), Color::WHITE),
        KeyState::Cooling(left, _) => (format!("{} s", left.ceil() as i32), AMBER),
        KeyState::Locked(l) => (format!("Liv.{l}"), GREY),
        KeyState::Deaf => ("Fuori\nradio".into(), AMBER),
        KeyState::Auto => ("Auto".into(), GREY),
        KeyState::Coming => ("In\narrivo".into(), GREY),
        KeyState::Empty => ("Finite".into(), AMBER),
        KeyState::Aboard => ("A\nbordo".into(), GREY),
        KeyState::Down => ("".into(), GREY),
    }
}

/// The words under the keys for the key `k`: what it does, or why not (two lines at most: the coordinator,
/// 2026-12-22, the flashbang's words were cut).
pub fn key_desc(k: &KeyView) -> String {
    match k.state {
        KeyState::Deaf => "Lontano dal carro: la radio non lo raggiunge.".into(),
        KeyState::Aboard => "È su un mezzo: scende per usarlo.".into(),
        _ => k.desc.clone(),
    }
}

/// Why the key `k` is not ready, on its name's line at the right: the level that opens it, not in the game yet, out of
/// the radio, the seconds left.
pub fn key_tag(k: &KeyView) -> Option<(String, Color)> {
    match k.state {
        KeyState::Locked(l) => Some((format!("Liv. {l}"), GREY)),
        KeyState::Coming => Some(("In arrivo".into(), GREY)),
        KeyState::Deaf => Some(("Lontano".into(), AMBER)),
        KeyState::Empty => Some(("Finite".into(), AMBER)),
        KeyState::Aboard => Some(("A bordo".into(), GREY)),
        KeyState::Cooling(left, _) => Some((format!("{} s", left.ceil() as i32), AMBER)),
        _ => None,
    }
}

/// Draws the card of `v` with its corner at `at`, `hot` under the mouse, key `pressed` drawn down; `portrait` his big
/// face (picture, part, tint, the head's shift), `symbol` his Job's cell of UNIT_SYMBOLS and its side.
#[allow(clippy::too_many_arguments)]
pub fn draw(p: &mut Paint, at: Vec2, v: &CardView, hot: Option<Hot>, pressed: Option<usize>, portrait: Option<(Handle<Image>, Rect, Color, f32)>, symbol: Option<(Rect, f32)>) {
    let (x, y) = (at.x.round(), at.y.round());
    let col = v.tint;
    oct(p, x + 3.0, y + 3.0, W, H, SHADOW);
    oct(p, x, y, W, H, col);
    oct(p, x + 4.0, y + 4.0, 40.0, 71.0, Color::BLACK);
    oct(p, x + 48.0, y + 4.0, W - 52.0, 71.0, Color::BLACK);
    oct(p, x + 4.0, y + 79.0, W - 8.0, H - 83.0, Color::BLACK);
    if let Some((img, src, tint, dx)) = portrait {
        p.sprite(&img, src, (x + 4.0 + dx).round(), y + 4.0, 40.0, 71.0, tint);
    }
    for (a, b) in [(4.0, 4.0), (42.0, 4.0), (4.0, 73.0), (42.0, 73.0)] {
        p.fill_rect(x + a, y + b, 2.0, 2.0, col);
    }
    words(p, v.name.clone(), x + 56.0, y + 21.0, Color::WHITE, Align::Left);
    if let Some((src, _)) = symbol {
        let [sx, sy, side] = SYMBOL;
        p.v01_sprite("UNIT_SYMBOLS", Some(src), x + sx, y + sy, side, side, Color::WHITE);
    }
    words(p, v.job.clone(), x + JOB_X, y + LINES[1].1, col, Align::Left);
    for i in 0..3u32 {
        let px = x + W - 46.0 + i as f32 * 12.0;
        if i < v.level {
            p.v01_sprite("PIP", None, px, y + 34.0, 8.0, 8.0, Color::WHITE);
        } else {
            p.fill_rect(px + 2.0, y + 36.0, 4.0, 4.0, RIM);
        }
    }
    if v.ready {
        let on = hot == Some(Hot::Promo);
        oct(p, x + PROMO[0], y + PROMO[1], PROMO[2], PROMO[3], if on { Color::WHITE } else { GOLD });
        words(p, "Scegli la specialità", x + PROMO[0] + PROMO[2] / 2.0, y + PROMO[1] + 16.0, rgb(0x2a, 0x1a, 0x10), Align::Center);
    } else {
        let bar = |p: &mut Paint, by: f32, f: f32, c: Color, label: &str| {
            words(p, label, x + 56.0, y + by + 8.0, GREY, Align::Left);
            p.fill_rect(x + 112.0, y + by, 136.0, 8.0, rgb(0x26, 0x26, 0x26));
            p.fill_rect(x + 112.0, y + by, (68.0 * f.clamp(0.0, 1.0)).round() * 2.0, 8.0, c);
        };
        let hc = if v.hp < 0.25 { rgb(0xff, 0x24, 0x24) } else if v.hp < 0.75 { AMBER } else { rgb(0x4d, 0xff, 0x3d) };
        bar(p, 48.0, v.hp, hc, "Salute");
        bar(p, 64.0, v.xp, YELLOW, if v.level > 2 { "Élite" } else { "Esp." });
    }
    let (step, _) = key_step(v.keys.len());
    for (i, k) in v.keys.iter().enumerate() {
        let (kx, ky) = (x + KEYS.x + i as f32 * step, y + KEYS.y);
        key(p, kx, ky, k, col, hot == Some(Hot::Key(i)), pressed == Some(i));
        if step < KEY_STEP {
            continue;
        }
        // one line beside the key's middle, two round it
        let (w, c) = key_word(k.state);
        let lines: Vec<&str> = w.split('\n').collect();
        for (n, l) in lines.iter().enumerate() {
            let foot = if lines.len() == 1 { 22.0 } else { 15.0 + 14.0 * n as f32 };
            words(p, *l, kx + 42.0, ky + foot, c, Align::Left);
        }
    }
    let shown = match hot {
        Some(Hot::Key(i)) => v.keys.get(i),
        _ => v.keys.first(),
    };
    if let Some(k) = shown {
        words(p, k.name.clone(), x + 10.0, y + 142.0, Color::WHITE, Align::Left);
        if let Some((tag, c)) = key_tag(k) {
            words(p, tag, x + W - 10.0, y + 142.0, c, Align::Right);
        }
        for (n, l) in wrap_px(&key_desc(k), W - 20.0).into_iter().take(2).enumerate() {
            words(p, l, x + 10.0, y + 157.0 + n as f32 * 14.0, DESC, Align::Left);
        }
    }
}

/// A power as the card reads it from the data (`power.<id>` in data/base/jobs.toml, its words in the locale).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PowerRow {
    /// Its id.
    pub id: String,
    /// The Job (unit id) and the level that opens it.
    pub job: String,
    /// See `job`.
    pub level: u32,
    /// The super specialists who join its Job and have it too, at the same level (`unit.<id>.joins`, design/
    /// ratti-nuove-unita.md §2), by unit id.
    pub also: Vec<String>,
    /// A key to press: it gives an order of its own (`order`, a row of config/orders.toml that is not an equipment's;
    /// the storm has none: a man alone does not storm, design/interfaccia-v01.md);
    /// else it works by itself.
    pub press: bool,
    /// Not in the game yet (`coming`; Armi's P5 and P6 take it away).
    pub coming: bool,
    /// The order it gives (`order`, config/orders.toml), empty for none.
    pub order: String,
    /// Its name, what it does and what to point at (`power.<id>.name`, `.desc`, `.aim`; the aim empty: it goes at
    /// once).
    pub name: String,
    /// See `name`.
    pub desc: String,
    /// See `name`.
    pub aim: String,
}

/// Every power of the data, each Job's by its level; `orders` the orders' table (a power whose order is an
/// equipment's row, the flashbangs, works by itself).
pub fn power_rows(c: &crate::content::data::Content, orders: &crate::systems::order_table::OrderTable) -> Vec<PowerRow> {
    let joins = crate::systems::jobs::joins_of(c);
    let mut v: Vec<PowerRow> = c
        .of_kind("power")
        .map(|(id, e)| {
            let flag = |k: &str| e.fields.get(k).and_then(toml::Value::as_bool).unwrap_or(false);
            let text = |k: &str| c.text(&format!("power.{id}.{k}")).unwrap_or_default().to_owned();
            let order = e.text("order").unwrap_or_default().to_owned();
            let press = orders.rows.iter().find(|r| r.id == order).is_some_and(|r| !r.equip);
            let job = e.text("job").unwrap_or_default().to_owned();
            PowerRow {
                id: id.clone(),
                also: joins.iter().filter(|(_, j)| j.contains(&job)).map(|(u, _)| u.clone()).collect(),
                job,
                level: e.num("level").unwrap_or(0.0).max(0.0) as u32,
                press,
                coming: flag("coming"),
                order,
                name: text("name"),
                desc: text("desc"),
                aim: text("aim"),
            }
        })
        .collect();
    v.sort_by(|a, b| (a.job.as_str(), a.level).cmp(&(b.job.as_str(), b.level)));
    v
}

/// The keys of a man of Job `kind` at `level`, in the tank's radio or not (`heard`); `wait` gives a power's seconds
/// left and its whole wait, if it has one running.
pub fn keys_of(rows: &[PowerRow], kind: &str, level: u32, heard: bool, wait: impl Fn(&str) -> Option<(f32, f32)>) -> Vec<KeyView> {
    rows.iter()
        .filter(|r| r.job == kind || r.also.iter().any(|a| a == kind))
        .map(|r| KeyView { id: r.id.clone(), press: r.press, state: key_state(r.press, r.coming, r.level, level, heard, wait(&r.id)), name: r.name.clone(), desc: r.desc.clone() })
        .collect()
}

/// Each frame: the powers the cards asked go to their men alone, the director's «Solo lui» (Armi's
/// [`crate::systems::orders::ManTasks`], design/soldati.md §5 «Un uomo solo»). The order is built as the menu builds it
/// ([`super::squad_view::command`]) on the ground; the rocket and the anti-materiel shot at the raiders' vehicle under
/// the point, picked as a transport is (`infantry.ride.pick_m`); the suppression a sector from where he stands to the
/// point. A point with nothing there for the power is said on the radio in his name.
pub fn give_asked(
    mut xc: ResMut<Expanded>,
    cfg: Res<crate::config::GameConfig>,
    inf: Option<Res<crate::systems::infantry::Infantry>>,
    battle: Option<Res<crate::systems::combat::Battle>>,
    tasks: Option<ResMut<crate::systems::orders::ManTasks>>,
    bl: Option<Res<crate::systems::garrison::Buildings>>,
) {
    use crate::systems::orders::ManTask;
    if xc.asked.is_empty() {
        return;
    }
    let (Some(inf), Some(mut tasks)) = (inf, tasks) else {
        xc.asked.clear();
        return;
    };
    for ((s, j), order, at) in std::mem::take(&mut xc.asked) {
        let Some(m) = inf.squads.get(s).and_then(|q| q.soldiers.get(j)) else { continue };
        // on its way into a building of its own choice his squad lets him go (garrison::give_way, with the order)
        let alone = bl.as_deref().is_some_and(|bl| crate::systems::garrison::going_alone(&inf, bl, s));
        if let Some(why) = crate::systems::orders::keeps_men(&inf.squads[s]).filter(|_| !alone) {
            xc.said.push((m.name.clone(), format!("non posso, {why}.")));
            continue;
        }
        match power_command(&order, (s, j), at.unwrap_or(m.pos), &inf, battle.as_deref(), &cfg) {
            Some(cmd) => tasks.0.push(ManTask { squad: s, man: j, cmd }),
            None => xc.said.push((m.name.clone(), "lì non c'è niente per questo.".into())),
        }
    }
}

/// The command the power's order `order` of man `(s, j)` becomes at `p`: the suppression from where he stands toward
/// it, a shot at a vehicle on the vehicle there, else the order's own (`None`: nothing for it there). The preview under
/// the cursor is of this same command (aim_preview.rs).
pub fn power_command(
    order: &str,
    (s, j): Man,
    p: Vec2,
    inf: &crate::systems::infantry::Infantry,
    battle: Option<&crate::systems::combat::Battle>,
    cfg: &crate::config::GameConfig,
) -> Option<crate::systems::orders::Command> {
    use super::squad_view::{Under, command, hull_under};
    use crate::systems::orders::Command;
    let from = inf.squads.get(s)?.soldiers.get(j)?.pos;
    match order {
        "supp_area" => {
            let d = p - from;
            Some(Command::SuppArea { at: from, tip: p, face: d.x.atan2(d.y) })
        }
        "rpg" | "anti_mat" => battle.and_then(|b| hull_under(&b.hulls, p, cfg.infantry.ride.pick_m)).and_then(|id| command(order, inf, Under::Hull(id), p, None, &[s])),
        _ => command(order, inf, Under::Ground, p, None, &[s]),
    }
}

/// Where the power's order `order` goes with the cursor on `ground` and the guns' aim on `mouse`: the ground under the
/// cursor; for a shot at a vehicle, with none there, the aim, which lies on the vehicle's body when the cursor is over
/// it and the ground is behind it.
pub fn power_point(order: &str, ground: Vec2, mouse: Option<Vec3>, hulls: &[crate::systems::combat::HullMark], pick_m: f32) -> Vec2 {
    let hull = |p: Vec2| super::squad_view::hull_under(hulls, p, pick_m).is_some();
    match mouse {
        Some(m) if matches!(order, "rpg" | "anti_mat") && !hull(ground) && hull(m.xz()) => m.xz(),
        _ => ground,
    }
}

/// The power waiting for its point (gioco.js `pointerdown`): the left click on the field gives it there, the right
/// button or Esc cancels it; each is the power's alone (the tank does not fire, no squad takes an order, the pause does
/// not open). With the man fallen meanwhile there is nothing left to give. The radio lines the card asked for are said.
pub fn drive_aim(
    mut xc: ResMut<Expanded>,
    mut buttons: ResMut<ButtonInput<MouseButton>>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    paint: Res<Paint>,
    controls: Option<Res<crate::systems::PlayerControls>>,
    (inf, battle, cfg): (Option<Res<crate::systems::infantry::Infantry>>, Option<Res<crate::systems::combat::Battle>>, Option<Res<crate::config::GameConfig>>),
    mut log: Option<ResMut<super::interface::RadioLog>>,
    real: Res<Time<Real>>,
) {
    let fallen = |(s, j): Man| inf.as_deref().and_then(|i| i.squads.get(s)?.soldiers.get(j)).is_some_and(|m| !m.alive());
    if xc.aim.as_ref().is_some_and(|a| fallen(a.man)) {
        xc.aim = None;
    }
    if let Some(aim) = xc.aim.clone() {
        let name = xc.aim_name.clone();
        if buttons.just_pressed(MouseButton::Right) || keys.just_pressed(KeyCode::Escape) {
            buttons.reset(MouseButton::Right);
            keys.clear_just_pressed(KeyCode::Escape);
            xc.aim = None;
            xc.said.push((name, "ordine annullato.".into()));
        } else if buttons.just_pressed(MouseButton::Left)
            && !paint.over_ui()
            && let Some((at, mouse)) = controls.as_deref().and_then(|c| Some((c.ground?, c.mouse)))
        {
            buttons.reset(MouseButton::Left);
            xc.aim = None;
            let at = power_point(&aim.order, at.xz(), mouse, battle.as_deref().map_or(&[], |b| &b.hulls), cfg.map_or(0.0, |c| c.infantry.ride.pick_m));
            let aim_squad = aim.man.0;
            xc.asked.push((aim.man, aim.order, Some(at)));
            // kept by his squad he says so instead ([`give_asked`])
            if inf.as_deref().and_then(|i| i.squads.get(aim_squad)).is_none_or(|q| crate::systems::orders::keeps_men(q).is_none()) {
                xc.said.push((name, "ricevuto.".into()));
            }
        }
    }
    if let Some(log) = log.as_deref_mut() {
        for (who, text) in std::mem::take(&mut xc.said) {
            log.say(&who, &text, Color::WHITE, real.elapsed_secs());
        }
    }
}

/// Each frame, before the click is read ([`drive_aim`]), the pause included: the squad whose man has a power waiting
/// for its point or just given it is known to the squads' own rules ([`crate::systems::orders::PowerWaits`]); one on
/// its way into a building of its own choice gives it up ([`crate::systems::garrison::give_way`]).
pub fn squad_waits(
    xc: Res<Expanded>,
    cfg: Res<crate::config::GameConfig>,
    waits: Option<ResMut<crate::systems::orders::PowerWaits>>,
    inf: Option<ResMut<crate::systems::infantry::Infantry>>,
    bl: Option<ResMut<crate::systems::garrison::Buildings>>,
) {
    let of = xc.aim.as_ref().map(|a| a.man.0).or(xc.asked.first().map(|a| a.0.0));
    if let Some(mut w) = waits {
        w.0 = of;
    }
    if let (Some(s), Some(mut inf), Some(mut bl)) = (of, inf, bl)
        && crate::systems::garrison::going_alone(&inf, &bl, s)
    {
        crate::systems::garrison::give_way(&mut inf, &mut bl, &cfg, s);
    }
}

/// `s` in lines at most `w` wide in the pixel letters (gioco.js `wrap`).
pub fn wrap_px(s: &str, w: f32) -> Vec<String> {
    let mut out = Vec::new();
    let mut line = String::new();
    for word in s.split(' ') {
        let tried = if line.is_empty() { word.to_owned() } else { format!("{line} {word}") };
        if !line.is_empty() && Paint::measure_px(&tried, LETTERS) > w {
            out.push(std::mem::replace(&mut line, word.to_owned()));
        } else {
            line = tried;
        }
    }
    out.push(line);
    out
}

/// Makes each power's grey icon `poteri/<id>_spento` from its drawn one once it is loaded: every pixel that is not
/// black turned white, the black kept, so a tint greys the shape as the mockup does (gioco.js `icon` with `dim`).
/// The director retouches only the drawn icons; the grey ones follow.
pub fn grey_icons(mut paint: ResMut<Paint>, mut images: ResMut<Assets<Image>>, mut done: Local<bool>) {
    if *done {
        return;
    }
    let Some(art) = paint.art.as_mut() else { return };
    let mut left = false;
    // the powers' icons and the tank's modules' (super::v01::MODULE_ICONS), greyed the same way
    let all = super::v01::POWER_ICONS.iter().map(|id| ("poteri", *id)).chain(super::v01::MODULE_ICONS.iter().map(|id| ("moduli", *id)));
    for (dir, id) in all {
        let grey = format!("{dir}/{id}_spento");
        if art.v01.contains_key(&grey) {
            continue;
        }
        let Some(src) = art.v01.get(&format!("{dir}/{id}")).and_then(|h| images.get(h)).cloned() else {
            left = true;
            continue;
        };
        art.v01.insert(grey, images.add(greyed(src)));
    }
    *done = !left;
}

/// The grey shape of an icon: see [`grey_icons`]. A pixel is black when each of its channels is under 40.
pub fn greyed(mut img: Image) -> Image {
    if let Some(d) = img.data.as_mut() {
        for px in d.chunks_exact_mut(4) {
            if px[3] == 0 {
                continue;
            }
            let black = px[0] < 40 && px[1] < 40 && px[2] < 40;
            let v = if black { 0x11 } else { 0xff };
            (px[0], px[1], px[2]) = (v, v, v);
        }
    }
    img
}

#[cfg(test)]
mod tests {
    use super::*;

    fn times() -> CardTimes {
        CardTimes { open_s: 0.3, next_s: 0.12, close_s: 0.25 }
    }

    /// Frames of 1/60 s with the mouse on small card `under` and over the open card or not, from `t0`; the time after.
    fn run(e: &mut Expanded, under: Option<Man>, on_card: bool, t0: f32, secs: f32) -> f32 {
        let mut t = t0;
        while t < t0 + secs {
            e.tick(under, on_card, false, t, &times());
            t += 1.0 / 60.0;
        }
        t
    }

    #[test]
    fn the_jobs_symbol_stays_clear_of_his_name_the_jobs_name_and_the_health_line() {
        // Arrange
        let [x, y, side] = SYMBOL;
        let [name, _, health] = LINES;
        // Act / Assert: below his name, above «Salute», left of the Job's name, inside the black box beside the portrait
        assert!(y > name.1, "over his name");
        assert!(y + side < health.0, "over «Salute»: {} past {}", y + side, health.0);
        assert!(x + side < JOB_X, "over the Job's name");
        assert!(x >= 48.0 && y >= 4.0, "out of its box");
    }

    #[test]
    fn the_card_opens_after_its_rest_moves_to_the_next_sooner_and_closes_after_the_mouse_leaves() {
        // Arrange
        let mut e = Expanded::default();
        // Act and assert: not before 0.3 s, then open
        let t = run(&mut e, Some((0, 1)), false, 0.0, 0.25);
        assert_eq!(e.open, None, "not before open_s");
        let t = run(&mut e, Some((0, 1)), false, t, 0.1);
        assert_eq!(e.open, Some((0, 1)));
        // the card beside it: 0.12 s, not 0.3
        let t = run(&mut e, Some((0, 2)), false, t, 0.1);
        assert_eq!(e.open, Some((0, 1)), "not before next_s");
        let t = run(&mut e, Some((0, 2)), false, t, 0.05);
        assert_eq!(e.open, Some((0, 2)), "next_s, not open_s");
        // over the open card it stays; off both, it closes after 0.25 s
        let t = run(&mut e, None, true, t, 2.0);
        assert_eq!(e.open, Some((0, 2)), "the mouse on the card keeps it");
        let t = run(&mut e, None, false, t, 0.2);
        assert_eq!(e.open, Some((0, 2)), "not before close_s");
        run(&mut e, None, false, t, 0.1);
        assert_eq!(e.open, None);
    }

    #[test]
    fn a_drag_or_an_aim_opens_no_card() {
        let mut e = Expanded::default();
        let mut t = 0.0;
        while t < 2.0 {
            e.tick(Some((1, 0)), false, true, t, &times());
            t += 1.0 / 60.0;
        }
        assert_eq!(e.open, None);
    }

    #[test]
    fn the_open_card_holds_the_mouse_in_its_box_and_nowhere_else() {
        // Arrange: squad 1's card open, drawn over the row of cards at 624
        let at = corner(432.0, 624.0);
        let e = Expanded { open: Some((1, 0)), grab: Some(grab_box(at)), ..Expanded::default() };
        // Assert: inside its box (a key, its empty corner, its shadow) the mouse is the card's; outside it is not
        assert!(e.grabs(at + Vec2::new(20.0, 100.0)) && e.grabs(at + Vec2::new(W - 2.0, 2.0)) && e.grabs(at + Vec2::new(W + 2.0, H + 1.0)));
        assert!(!e.grabs(at + Vec2::new(-10.0, 10.0)) && !e.grabs(at + Vec2::new(10.0, H + 10.0)));
        assert!(!Expanded { open: None, ..e.clone() }.grabs(at + Vec2::new(20.0, 100.0)), "closed, it holds nothing");
    }

    #[test]
    fn the_mouse_on_the_open_card_reaches_no_other_box_and_its_click_is_the_cards() {
        // Arrange: the card open over squad 0, its box held from the frame before; a button under it
        let at = corner(160.0, 624.0);
        let mut p = Paint::default();
        p.grab = Some(grab_box(at));
        p.begin(1280.0, 720.0, Some(at + Vec2::new(30.0, 170.0)), true);
        // Act: what begin_paint does with the click
        p.card_click = p.grabbed() && std::mem::take(&mut p.click);
        // Assert: the button under the card is not hovered and takes no click; the field sees the interface
        assert!(!p.hover(at.x + 10.0, at.y + 160.0, 40.0, 20.0), "a button under the card");
        assert!(p.over_ui(), "the field sees the interface: no order, no shot");
        assert!(p.card_click && !p.click, "the click is the card's alone");
        // and off the card, all is as before
        p.begin(1280.0, 720.0, Some(Vec2::new(900.0, 100.0)), true);
        assert!(!p.grabbed() && p.hover(890.0, 90.0, 20.0, 20.0));
    }

    #[test]
    fn every_key_state_comes_from_the_data_and_the_man() {
        assert_eq!(key_state(true, false, 1, 1, true, None), KeyState::Ready);
        assert_eq!(key_state(true, false, 1, 1, true, Some((12.0, 20.0))), KeyState::Cooling(12.0, 0.6));
        assert_eq!(key_state(true, false, 2, 1, true, None), KeyState::Locked(2));
        assert_eq!(key_state(true, false, 1, 1, false, None), KeyState::Deaf);
        assert_eq!(key_state(false, false, 2, 2, false, None), KeyState::Auto, "a power that works by itself needs no radio");
        assert_eq!(key_state(false, false, 2, 2, true, Some((5.0, 45.0))), KeyState::Cooling(5.0, 5.0 / 45.0), "the toolbox waiting shows its seconds");
        assert_eq!(key_state(true, true, 1, 3, true, None), KeyState::Coming, "not in the game yet, whatever his level");
        assert_eq!(key_state(true, false, 1, 1, true, Some((0.0, 20.0))), KeyState::Ready, "the wait over");
    }

    #[test]
    fn the_hot_box_is_a_key_with_its_word_or_the_golden_key() {
        let at = Vec2::new(100.0, 200.0);
        assert_eq!(hot_at(at, at + Vec2::new(10.0, 90.0), 3, false), Some(Hot::Key(0)));
        assert_eq!(hot_at(at, at + Vec2::new(9.0 + 84.0 + 70.0, 100.0), 3, false), Some(Hot::Key(1)), "its word too");
        assert_eq!(hot_at(at, at + Vec2::new(9.0 + 168.0 + 10.0, 100.0), 2, false), None, "no third key");
        assert_eq!(hot_at(at, at + Vec2::new(60.0, 55.0), 3, true), Some(Hot::Promo));
        assert_eq!(hot_at(at, at + Vec2::new(60.0, 55.0), 3, false), None);
        assert_eq!(hot_at(at, at + Vec2::new(5.0, 150.0), 3, true), None, "the words: nothing");
    }

    /// Every power's words fit the card: two lines under the keys, its name and why it is not ready one line, the
    /// key's word its room beside the key (the coordinator, 2026-12-22: the flashbang's words were cut).
    #[test]
    fn every_powers_words_fit_the_card() {
        // Arrange
        let c = crate::content::data::load(&std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("data")).expect("data/ loads").0;
        let rows = power_rows(&c, &crate::systems::order_table::OrderTable::builtin());
        // Act: every place a power's words do not fit
        let mut bad = Vec::new();
        for r in &rows {
            // «In arrivo» only on the powers not in the game yet
            let states = [KeyState::Ready, KeyState::Locked(3), KeyState::Deaf, KeyState::Cooling(59.0, 0.5), KeyState::Empty, KeyState::Aboard, KeyState::Down].into_iter().chain(r.coming.then_some(KeyState::Coming));
            for state in states {
                let k = KeyView { id: r.id.clone(), press: r.press, state, name: r.name.clone(), desc: r.desc.clone() };
                let lines = wrap_px(&key_desc(&k), W - 20.0);
                if lines.len() > 2 {
                    bad.push(format!("power.{} {state:?}: {} lines {lines:?}", r.id, lines.len()));
                }
                let tag = key_tag(&k).map_or(0.0, |t| Paint::measure_px(&t.0, LETTERS) + 12.0);
                let line = Paint::measure_px(&r.name, LETTERS) + tag;
                if line > W - 20.0 {
                    bad.push(format!("power.{} {state:?}: the name and why {line} px of {}", r.id, W - 20.0));
                }
                // no wider than the mockup's widest word beside a key, «arrivo» (gioco.js)
                for l in key_word(state).0.split('\n') {
                    let (w, room) = (Paint::measure_px(l, LETTERS), Paint::measure_px("arrivo", LETTERS));
                    if w > room {
                        bad.push(format!("{state:?}: «{l}» beside the key passes the next key, {w} px of {room}"));
                    }
                }
            }
        }
        // Assert
        assert!(bad.is_empty(), "{} words that do not fit:\n{}", bad.len(), bad.join("\n"));
    }

    /// The game's own data: every Job's keys as the director's mockup shows them (design/interfaccia-v01/carta-espansa/
    /// icone.js `JOBS`), each power with its words and an icon.
    #[test]
    fn every_jobs_keys_come_from_the_data_with_words_and_an_icon() {
        // Arrange
        let c = crate::content::data::load(&std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("data")).expect("data/ loads").0;
        let rows = power_rows(&c, &crate::systems::order_table::OrderTable::builtin());
        let ids = |kind: &str| keys_of(&rows, kind, 3, true, |_| None).into_iter().map(|k| (k.id, k.press)).collect::<Vec<_>>();
        // Assert: the mockup's order, pressed keys and powers that work by themselves
        assert_eq!(ids("recruit"), vec![("learn_fast".into(), false)]);
        assert_eq!(ids("rifle"), vec![("storm".into(), false), ("flash".into(), false), ("grenades".into(), false)], "the storm is the squad's");
        assert_eq!(ids("scout"), vec![("recon".into(), true), ("binoculars".into(), false), ("thermal".into(), false)]);
        assert_eq!(ids("medic"), vec![("heal".into(), true), ("stims".into(), true), ("cold_blood".into(), false)]);
        assert_eq!(ids("eng"), vec![("satchel".into(), true), ("toolbox".into(), false), ("shaped".into(), false)]);
        assert_eq!(ids("mg"), vec![("suppress".into(), true), ("anti_inf".into(), false)]);
        // the anti-materiel shot is pressed once its order is in the table (Armi's P5): which powers, not whether
        assert_eq!(ids("sniper").into_iter().map(|k| k.0).collect::<Vec<String>>(), vec!["anti_mat".to_owned(), "fifty".to_owned()]);
        assert_eq!(ids("at"), vec![("rpg".into(), true), ("mines".into(), true)], "P6: the mines are pressed on a point");
        for r in &rows {
            assert!(!r.name.is_empty() && !r.desc.is_empty(), "power.{} has no words", r.id);
            assert!(!r.press || r.coming || r.id == "stims" || !r.aim.is_empty(), "power.{}: pressed, what does he point at?", r.id);
            let png = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(format!("assets/ui/v01/poteri/{}.png", r.id));
            assert!(png.exists() && super::super::v01::POWER_ICONS.contains(&r.id.as_str()), "power.{} has no icon", r.id);
        }
        // every power is in the game since P6: an anti-tank man of level 3 has his mines; a rifleman of level 1 has his
        // storm only
        let at = keys_of(&rows, "at", 3, true, |_| None);
        assert_eq!(at[1].state, KeyState::Ready);
        let rifle = keys_of(&rows, "rifle", 1, true, |_| None);
        assert_eq!(rifle.iter().map(|k| k.state).collect::<Vec<_>>(), vec![KeyState::Auto, KeyState::Locked(2), KeyState::Locked(3)], "the storm is the squad's: by itself on his card");
        let deaf = keys_of(&rows, "medic", 2, false, |id| (id == "stims").then_some((30.0, 60.0)));
        assert_eq!(deaf.iter().map(|k| k.state).collect::<Vec<_>>(), vec![KeyState::Deaf, KeyState::Deaf, KeyState::Locked(3)], "out of the radio no key is pressed");
    }

    #[test]
    fn the_grey_icon_keeps_the_black_and_whitens_the_rest() {
        use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
        let px = [255, 36, 36, 255, 0, 0, 0, 255, 0, 0, 0, 0, 255, 255, 255, 255];
        let img = Image::new(Extent3d { width: 4, height: 1, depth_or_array_layers: 1 }, TextureDimension::D2, px.to_vec(), TextureFormat::Rgba8UnormSrgb, default());
        let g = greyed(img);
        assert_eq!(g.data.unwrap(), vec![255, 255, 255, 255, 0x11, 0x11, 0x11, 255, 0, 0, 0, 0, 255, 255, 255, 255]);
    }
}
