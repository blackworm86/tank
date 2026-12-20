//! The squads' cards under the player's hand, the parts the port first left out (production/porting-gaps/ui-comandi.md),
//! from the JS at commit 35266ce (js/systems/squads.js `cardInput`, `moveUnits`, `regroupTo`; js/hud.js the cards;
//! js/systems/play.js the box and Alt+1-9). The cards themselves are drawn by hud.rs; this reads the mouse over them
//! and draws what goes on top.
//!
//! - **A card dragged onto a post** round the tank (row 6): the squad takes that post of "Seguimi".
//! - **A soldier dragged** onto another card, or onto "+ nuova squadra" under the cards, moves there with the other
//!   soldiers picked (row 16); a click on a soldier's icon picks him (Shift adds), a white frame on his icon.
//! - **Alt+1-9** puts the picked soldiers (or every man of the picked squads) in squad N, a new one past the last
//!   (row 15, js `regroupTo`).
//! - **A left drag on the map** draws a dashed box: the squads with men in it are picked, and those men (row 13).
//! - **The pencil after a squad's name** renames it: the keys go to the name, Enter keeps it, Esc drops it (row 21).
//! - **The card's order line** as the JS words it (row 11, [`order_label`]).

use bevy::{
    input::keyboard::{Key, KeyboardInput},
    math::Isometry3d,
    prelude::*,
};

use super::{
    aids::{RadioHold, orders_on, send},
    hud::sq_color,
    interface::Screen,
    ordermenu::{Following, OrderMenu},
    paint::{Align, Paint, Zone, alpha, hex, rgba},
    squad_view::{DIGITS, post_spots},
};
use crate::{
    config::GameConfig,
    core::RunMode,
    systems::{
        PlayerControls,
        combat::Battle,
        formation::TankFormation,
        infantry::{Infantry, OrderKind, Squad},
        orders::{Command, SquadTasks, Task},
        tank::Tank,
    },
};

/// A press moves this far, logical pixels, before it is a drag: a soldier or the box (js 6), a card (js 8).
pub const DRAG_MAN_PX: f32 = 6.0;
/// See [`DRAG_MAN_PX`].
const DRAG_CARD_PX: f32 = 8.0;
/// The cards' layout, as hud.rs draws them (js hud.js): the soldiers' icons from x 32, 25 apart, 36 under the card's
/// top; an icon answers within 10 and 11 of its middle; the name from x 44 at 13 px, the pencil after it.
const ICON_X0: f32 = 32.0;
/// See [`ICON_X0`].
const ICON_DX: f32 = 25.0;
/// See [`ICON_X0`].
const ICON_DY: f32 = 36.0;
/// See [`ICON_X0`].
const NAME_X: f32 = 44.0;
/// The longest name drawn, logical pixels (js 120), and the most letters a name takes.
const NAME_MAX_PX: f32 = 120.0;
/// See [`NAME_MAX_PX`].
const NAME_MAX_CHARS: usize = 18;
/// The "+ nuova squadra" slot's height under the last card.
const NEW_CARD_H: f32 = 34.0;
/// The most men a squad without a catalogue: four, the director's rule (`economy.squad_max_size`).
const DEFAULT_SQUAD_MAX: usize = 4;
/// The lit post's rings: their radius (js 1.3 m) and lift over the ground.
const HOT_RING_M: f32 = 1.3;
/// See [`HOT_RING_M`].
const HOT_LIFT_M: f32 = 0.4;

/// What the cards hold: the soldiers picked, a drag under way, a name being written, the box.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct Cards {
    /// The soldiers picked, squad and man (js `state.picked`).
    pub men: Vec<(usize, usize)>,
    /// A press on a card: what, where it went down (logical pixels), moved past its threshold, Shift held.
    pub drag: Option<(Grab, Vec2, bool, bool)>,
    /// A squad's name being written, and the text so far (js `state.rename`).
    pub rename: Option<(usize, String)>,
    /// The left button down on the map: where (logical pixels), and Shift held.
    pub boxsel: Option<(Vec2, bool)>,
    /// A soldier's card held (interface v03): it becomes a drag past [`DRAG_MAN_PX`].
    pub hold: Option<Hold>,
    /// A soldier dropped where he can go, for [`card_input`] to do: squad and man, where.
    pub drop: Option<(usize, usize, DropOn)>,
    /// The last click on a squad's name: the squad and when (real seconds), for the double click that renames it.
    pub name_click: Option<(usize, f32)>,
}

/// A soldier's card held with the left button (interface v03, design/interfaccia-v01.md section 6).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hold {
    /// His squad.
    pub s: usize,
    /// His place in it.
    pub j: usize,
    /// Where the button went down, logical pixels.
    pub from: Vec2,
    /// From the card's corner to where it was taken.
    pub off: Vec2,
    /// Moved past [`DRAG_MAN_PX`]: a drag.
    pub moved: bool,
}

/// Where a dragged soldier goes (design/interfaccia-v01.md section 6).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DropOn {
    /// Into a squad with room: its "+" place or one of its cards.
    Into(usize),
    /// A new squad, in the empty block with this number.
    New(u32),
    /// A full squad's man: the two change places.
    Swap(usize, usize),
}

/// What a press on a card took hold of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Grab {
    /// The card of squad `s`.
    Squad(usize),
    /// Man `j` of squad `s`.
    Man(usize, usize),
}

/// The card's order line (js hud.js:468): what the squad is doing, in the JS's words. `follows` it is on "Seguimi",
/// `recon` on recon (`Some(true)` halted in contact), `moving` a man of it walks.
pub fn order_label(q: &Squad, follows: bool, recon: Option<bool>, moving: bool) -> &'static str {
    let alive: Vec<_> = q.soldiers.iter().filter(|m| m.alive()).collect();
    if alive.is_empty() {
        return "Persa";
    }
    if alive.iter().all(|m| m.inside()) {
        return "A bordo";
    }
    match q.task {
        Task::Board { .. } => "Sale a bordo",
        Task::Ride { done, .. } => {
            if done && alive.iter().any(|m| m.riding().is_some()) {
                "Sulla jeep"
            } else {
                "Sale sulla jeep"
            }
        }
        Task::Garrison { .. } => "Entra",
        Task::Garrisoned { .. } => "Nell'edificio",
        _ if follows || q.follows => "Segue",
        _ if recon == Some(true) => "Contatto",
        _ if recon.is_some() => "Ricognizione",
        Task::Escort { .. } => "Scorta",
        Task::Ambush { sprung: Some(_), .. } => "Agguato: fuoco!",
        Task::Ambush { set: true, .. } => "In agguato",
        Task::Ambush { .. } => "Si apposta",
        Task::Area { .. } => "Soppressione",
        _ if q.sector.is_some() && !moving && q.order.is_some() => "Sorveglia",
        Task::Retreat if moving => "Ripiega",
        Task::Attack { .. } => "Attacca",
        Task::Suppress { .. } => "Soppressione",
        _ if alive.iter().any(|m| m.riding().is_some()) => "Sul mezzo",
        _ => match q.order {
            None => "Ferma",
            Some((OrderKind::Assault, _)) if moving => "Assalto",
            Some(_) if moving && q.quiet_leg => "Marcia, non spara",
            Some(_) if moving => "In marcia",
            Some(_) => "In posizione",
        },
    }
}

/// The soldier's icon on card `card` under `at`, his place in the squad.
fn icon_at(card: Rect, at: Vec2, n: usize) -> Option<usize> {
    (0..n).find(|&j| {
        let (ix, iy) = (ICON_X0 + j as f32 * ICON_DX, card.min.y + ICON_DY);
        (at.x - ix).abs() < 10.0 && (at.y - iy).abs() < 11.0
    })
}

/// Where the pencil after a squad's name answers.
fn pencil_rect(card: Rect, name: &str) -> Rect {
    let nw = Paint::measure(name, 13.0, true).min(NAME_MAX_PX);
    Rect::new(NAME_X + 2.0 + nw, card.min.y + 4.0, NAME_X + 20.0 + nw, card.min.y + 23.0)
}

/// The "+ nuova squadra" slot under the last card.
fn new_card_rect(cards: &[Rect]) -> Option<Rect> {
    let last = cards.last()?;
    Some(Rect::new(last.min.x, last.max.y + 5.0, last.max.x, last.max.y + 5.0 + NEW_CARD_H))
}

/// The post round the tank within `pick_m` of `at`, the nearest.
fn hot_post(spots: &[Vec2], at: Vec2, pick_m: f32) -> Option<usize> {
    (0..spots.len()).filter(|&j| spots[j].distance(at) <= pick_m).min_by(|&a, &b| spots[a].distance(at).total_cmp(&spots[b].distance(at)))
}

/// The men a regroup moves: the soldiers picked, else every man on his feet of the squads picked (js `regroupTo`).
fn regroup_men(inf: &Infantry, cards: &Cards) -> Vec<(usize, usize)> {
    if !cards.men.is_empty() {
        return cards.men.clone();
    }
    inf.picked().into_iter().flat_map(|s| inf.squads[s].soldiers.iter().enumerate().filter(|(_, m)| m.alive() && m.afoot()).map(move |(j, _)| (s, j))).collect()
}

/// What a regroup reads besides the squads.
struct RegroupCtx<'a> {
    cfg: &'a GameConfig,
    jobs: &'a crate::systems::jobs::Jobs,
    cat: Option<&'a crate::campaign::catalog::Catalog>,
}

/// Moves `men` into `to` (a new squad when `None`): the campaign's carry kept right, the radio saying it, the squad
/// they are in picked; or the radio saying why not.
fn regroup(
    inf: &mut Infantry,
    bl: Option<&mut crate::systems::garrison::Buildings>,
    link: Option<&mut crate::campaign::squads::SquadLink>,
    battle: Option<&mut Battle>,
    cx: &RegroupCtx,
    (men, to): (&[(usize, usize)], Option<usize>),
    cards: &mut Cards,
) -> Option<usize> {
    let max_size = cx.cat.map_or(DEFAULT_SQUAD_MAX, |c| c.r("economy.squad_max_size").round().max(1.0) as usize);
    let lim = crate::systems::solo::Regroup { max_squads: cx.jobs.trade.max_squads, max_size, trade: &cx.jobs.trade };
    let name = |slots: &[String]| cx.cat.map(|c| crate::campaign::barracks::squad_name(c, slots));
    let mut made = None;
    let line = match crate::systems::solo::move_men(inf, bl, cx.cfg, men, to, &lim, name) {
        Ok(s) => {
            made = Some(s);
            // the carry: each man moved is no longer carried in the squad he left (the last first, as move_men)
            if let Some(l) = link {
                let mut gone: Vec<_> = men.iter().copied().filter(|&(f, _)| f != s).collect();
                gone.sort_unstable();
                gone.dedup();
                for &(f, j) in gone.iter().rev() {
                    l.left(f, j);
                }
            }
            inf.pick(Some(s), false);
            cards.men.clear();
            // js `moveUnits`: "Squadra N: n soldati." with N its card's number
            let n = inf.squads[s].soldiers.len();
            let k = inf.number(s);
            (inf.squads[s].name.clone(), format!("Squadra {k}: {n} {}.", if n == 1 { "soldato" } else { "soldati" }))
        }
        Err(why) => ("Radio".to_owned(), why),
    };
    if let Some(b) = battle {
        b.say(&line.0, &line.1);
    }
    made
}

/// Man `a` and man `b` of two squads change places ([`crate::systems::solo::swap_men`]): the campaign's carry kept
/// right, the radio saying it, `a`'s new squad picked; or the radio saying why not.
fn swap(
    inf: &mut Infantry,
    bl: Option<&mut crate::systems::garrison::Buildings>,
    link: Option<&mut crate::campaign::squads::SquadLink>,
    battle: Option<&mut Battle>,
    cx: &RegroupCtx,
    (a, b): ((usize, usize), (usize, usize)),
    cards: &mut Cards,
) {
    let max_size = cx.cat.map_or(DEFAULT_SQUAD_MAX, |c| c.r("economy.squad_max_size").round().max(1.0) as usize);
    let lim = crate::systems::solo::Regroup { max_squads: cx.jobs.trade.max_squads, max_size, trade: &cx.jobs.trade };
    let name = |slots: &[String]| cx.cat.map(|c| crate::campaign::barracks::squad_name(c, slots));
    let line = match crate::systems::solo::swap_men(inf, bl, cx.cfg, a, b, &lim, name) {
        Ok(()) => {
            if let Some(l) = link {
                l.swapped(a.0, a.1);
                l.swapped(b.0, b.1);
            }
            inf.pick(Some(b.0), false);
            cards.men.clear();
            (inf.squads[b.0].name.clone(), format!("Squadre {} e {}: due soldati scambiati.", inf.number(a.0), inf.number(b.0)))
        }
        Err(why) => ("Radio".to_owned(), why),
    };
    if let Some(b) = battle {
        b.say(&line.0, &line.1);
    }
}

/// The mouse over the cards and the map's box (js `cardInput`, the box of play.js): a card dragged onto a post, a
/// soldier dragged onto a card or onto "+ nuova squadra", a soldier's icon clicked, the pencil, the box; Alt+1-9.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn card_input(
    cfg: Res<GameConfig>,
    mode: Res<RunMode>,
    keys: Res<ButtonInput<KeyCode>>,
    buttons: Res<ButtonInput<MouseButton>>,
    vt: Res<Time<Virtual>>,
    paint: Res<Paint>,
    mut cards: ResMut<Cards>,
    inf: Option<ResMut<Infantry>>,
    (controls, mut radio, mut tasks, mut follow, menu): (Res<PlayerControls>, ResMut<RadioHold>, ResMut<SquadTasks>, ResMut<Following>, Res<OrderMenu>),
    (form, tanks, cams): (Res<TankFormation>, Query<&Tank>, Query<(&Camera, &GlobalTransform), With<Camera3d>>),
    (mut bl, jobs, cat, mut battle, mut link): (
        Option<ResMut<crate::systems::garrison::Buildings>>,
        Option<Res<crate::systems::jobs::Jobs>>,
        Option<Res<crate::campaign::CampaignRun>>,
        Option<ResMut<Battle>>,
        Option<ResMut<crate::campaign::squads::SquadLink>>,
    ),
    (tr, mut view): (Option<Res<crate::systems::transport::Transports>>, ResMut<super::squad_view::CommandView>),
) {
    let Some(mut inf) = inf else { return };
    if !matches!(*mode, RunMode::Play | RunMode::Aids { .. }) {
        return;
    }
    // a soldier dropped on a squad's block (interface v03): driving or ordering alike
    if let Some((s, j, on)) = cards.drop.take()
        && let Some(jobs) = jobs.as_deref()
    {
        let cx = RegroupCtx { cfg: &cfg, jobs, cat: cat.as_deref().map(|r| &r.cat) };
        match on {
            DropOn::Into(t) => {
                regroup(&mut inf, bl.as_deref_mut(), link.as_deref_mut(), battle.as_deref_mut(), &cx, (&[(s, j)], Some(t)), &mut cards);
            }
            DropOn::New(k) => {
                if let Some(t) = regroup(&mut inf, bl.as_deref_mut(), link.as_deref_mut(), battle.as_deref_mut(), &cx, (&[(s, j)], None), &mut cards) {
                    crate::systems::solo::take_number(&mut inf, t, k);
                }
            }
            DropOn::Swap(t, k) => swap(&mut inf, bl.as_deref_mut(), link.as_deref_mut(), battle.as_deref_mut(), &cx, ((s, j), (t, k)), &mut cards),
        }
    }
    // the soldiers picked who are gone (fallen, moved) drop out
    cards.men.retain(|&(s, j)| inf.squads.get(s).and_then(|q| q.soldiers.get(j)).is_some_and(|m| m.alive()));
    if !orders_on(&vt) || cards.rename.is_some() {
        cards.drag = None;
        cards.boxsel = None;
        return;
    }
    let shift = keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]);
    let ours = inf.ours();
    let at = paint.mouse;
    let tank = tanks.single().ok();
    // Alt+1-9: the picked soldiers (or the picked squads' men) into squad N, a new one past the last (js `regroupTo`)
    if keys.any_pressed([KeyCode::AltLeft, KeyCode::AltRight])
        && let Some(jobs) = jobs.as_deref()
    {
        let cx = RegroupCtx { cfg: &cfg, jobs, cat: cat.as_deref().map(|r| &r.cat) };
        for (k, key) in DIGITS.iter().enumerate() {
            if keys.just_pressed(*key) {
                let men = regroup_men(&inf, &cards);
                // Alt+N: into the squad numbered N (Infantry::number), a new one when none is
                let to = inf.by_number(k + 1);
                regroup(&mut inf, bl.as_deref_mut(), link.as_deref_mut(), battle.as_deref_mut(), &cx, (&men, to), &mut cards);
            }
        }
    }
    if buttons.just_pressed(MouseButton::Left) && menu.open.is_none() {
        let card = paint.cards.iter().position(|r| r.contains(at)).and_then(|k| ours.get(k).map(|&s| (s, paint.cards[k])));
        match card {
            Some((s, r)) => {
                let q = &inf.squads[s];
                if pencil_rect(r, &q.name).contains(at) {
                    cards.rename = Some((s, q.name.clone()));
                } else if let Some(j) = icon_at(r, at, q.soldiers.len()).filter(|&j| q.soldiers[j].alive() && q.soldiers[j].afoot()) {
                    cards.drag = Some((Grab::Man(s, j), at, false, shift));
                } else {
                    cards.drag = Some((Grab::Squad(s), at, false, shift));
                }
            }
            None if !form.button.is_some_and(|b| b.contains(at)) && !paint.over_ui() => cards.boxsel = Some((at, shift)),
            None => {}
        }
    }
    if let Some((g, from, moved, _)) = cards.drag.as_mut() {
        let limit = if matches!(g, Grab::Man(..)) { DRAG_MAN_PX } else { DRAG_CARD_PX };
        if at.distance(*from) > limit {
            *moved = true;
        }
    }
    if buttons.just_released(MouseButton::Left) {
        if let Some((g, _, moved, add)) = cards.drag.take() {
            match (g, moved) {
                // a soldier onto another card or onto the new squad's slot (js `dragSoldier`)
                (Grab::Man(s, j), true) => {
                    let men = if cards.men.contains(&(s, j)) { cards.men.clone() } else { vec![(s, j)] };
                    let onto = paint.cards.iter().position(|r| r.contains(at)).and_then(|k| ours.get(k).copied());
                    let to = match onto {
                        Some(t) if t != s => Some(Some(t)),
                        None if new_card_rect(&paint.cards).is_some_and(|r| r.contains(at)) => Some(None),
                        _ => None,
                    };
                    if let (Some(to), Some(jobs)) = (to, jobs.as_deref()) {
                        let cx = RegroupCtx { cfg: &cfg, jobs, cat: cat.as_deref().map(|r| &r.cat) };
                        regroup(&mut inf, bl.as_deref_mut(), link.as_deref_mut(), battle.as_deref_mut(), &cx, (&men, to), &mut cards);
                    }
                }
                // a soldier clicked: picked (Shift adds or takes him off), his squad picked
                (Grab::Man(s, j), false) => {
                    if !add {
                        cards.men.clear();
                    }
                    if let Some(i) = cards.men.iter().position(|&m| m == (s, j)) {
                        cards.men.remove(i);
                    } else {
                        cards.men.push((s, j));
                    }
                    inf.pick(Some(s), add);
                }
                // a card onto a post round the tank: "Seguimi" on that post (js `assignPost`)
                (Grab::Squad(s), true) => {
                    let mouse = if radio.on { radio.mouse } else { controls.mouse };
                    let spots = post_spots(&cfg, form.form, &inf, tank);
                    let hot = mouse.and_then(|m| hot_post(&spots, m.xz(), cfg.command.post_pick_m));
                    if let (Some(j), Some(t)) = (hot, tank)
                        && inf.in_radio(s, t.pos, &cfg.infantry)
                    {
                        let cmd = Command::Post { j, n: spots.len(), form: form.form };
                        if send(&mut tasks, &mut radio, s, cmd) {
                            follow.set(s, true);
                        }
                    }
                }
                (Grab::Squad(_), false) => {}
            }
        }
        // the box: the squads with a man inside it picked, and those men (js play.js, Shift adds)
        if let Some((from, add)) = cards.boxsel.take()
            && at.distance(from) > DRAG_MAN_PX
            && let Some((cam, gt)) = cams.iter().find(|(c, _)| c.is_active)
        {
            let r = Rect::from_corners(from, at);
            if !add {
                inf.pick(None, false);
                cards.men.clear();
                view.vehicles.clear();
            }
            // our vehicles inside it too (design/orders.md section 6)
            for t in tr.as_deref().into_iter().flat_map(|tr| tr.list.iter()).filter(|t| t.hit.alive()) {
                let on = super::interface::to_screen(cam, gt, Vec3::new(t.d.pos.x, t.vy + 1.0, t.d.pos.y), paint.scale).is_some_and(|p| r.contains(p));
                if on && !view.vehicles.contains(&t.d.id) {
                    view.vehicles.push(t.d.id);
                }
            }
            for &s in &ours {
                let inside: Vec<usize> = inf.squads[s]
                    .soldiers
                    .iter()
                    .enumerate()
                    .filter(|(_, m)| m.alive() && m.afoot())
                    .filter(|(_, m)| super::interface::to_screen(cam, gt, Vec3::new(m.pos.x, m.y + 1.0, m.pos.y), paint.scale).is_some_and(|p| r.contains(p)))
                    .map(|(j, _)| j)
                    .collect();
                if inside.is_empty() || !tank.is_some_and(|t| inf.in_radio(s, t.pos, &cfg.infantry)) {
                    continue;
                }
                inf.pick(Some(s), true);
                cards.men.extend(inside.into_iter().map(|j| (s, j)));
            }
        }
    }
    if !buttons.pressed(MouseButton::Left) {
        cards.drag = None;
        cards.boxsel = None;
    }
}

/// A squad's name being written (js `state.rename`): the keys go to the name and to nothing else (read before the
/// game's systems and then cleared), Enter keeps it, Esc drops it, a click off the card keeps it.
pub fn rename_keys(
    mut cards: ResMut<Cards>,
    mut typed: MessageReader<KeyboardInput>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    buttons: Res<ButtonInput<MouseButton>>,
    paint: Res<Paint>,
    inf: Option<ResMut<Infantry>>,
) {
    let Some((s, mut text)) = cards.rename.clone() else {
        typed.clear();
        return;
    };
    let Some(mut inf) = inf else {
        cards.rename = None;
        return;
    };
    let mut done: Option<bool> = None;
    for k in typed.read().filter(|k| k.state.is_pressed()) {
        match &k.logical_key {
            Key::Enter => done = Some(true),
            Key::Escape => done = Some(false),
            Key::Backspace => {
                text.pop();
            }
            Key::Space if text.chars().count() < NAME_MAX_CHARS => text.push(' '),
            Key::Character(c) if text.chars().count() < NAME_MAX_CHARS => text.extend(c.chars().filter(|c| !c.is_control())),
            _ => {}
        }
    }
    // a click off the card keeps what was written
    if buttons.just_pressed(MouseButton::Left) && !paint.cards.iter().any(|r| r.contains(paint.mouse)) {
        done = Some(true);
    }
    keys.reset_all();
    match done {
        Some(keep) => {
            let name = text.trim();
            if keep
                && !name.is_empty()
                && let Some(q) = inf.squads.get_mut(s)
            {
                q.name = name.to_owned();
                q.named = true;
            }
            cards.rename = None;
        }
        None => cards.rename = Some((s, text)),
    }
}

/// What the cards show on top of hud.rs's drawing: the pencil after each name and the name being written, the
/// soldiers picked framed white, the soldier dragged under the mouse with "+ nuova squadra", the card dragged with its
/// line "→ posto"; the map's box.
pub fn draw_cards_extra(cfg: Res<GameConfig>, vt: Res<Time<Virtual>>, real: Res<Time<Real>>, screen: Res<Screen>, cards: Res<Cards>, inf: Option<Res<Infantry>>, mut paint: ResMut<Paint>) {
    let Some(inf) = inf else { return };
    if *screen != Screen::Play || !orders_on(&vt) && cards.rename.is_none() {
        return;
    }
    let p = &mut *paint;
    let ours = inf.ours();
    let rects = p.cards.clone();
    let dim = hex("#b8b0a0");
    for (&s, r) in ours.iter().zip(rects.iter()) {
        let q = &inf.squads[s];
        let col = sq_color(inf.number(s) - 1);
        match &cards.rename {
            Some((rs, text)) if *rs == s => {
                let caret = if (real.elapsed_secs() / 0.4) as i32 % 2 == 1 { "|" } else { " " };
                let shown = format!("{text}{caret}");
                let nw = Paint::measure(&shown, 13.0, true).min(NAME_MAX_PX);
                p.rrect(NAME_X - 5.0, r.min.y + 4.0, (nw + 12.0).max(90.0), 19.0, 3.0, Some(rgba(10, 8, 6, 0.96)), Some(col));
                p.text_b(shown, NAME_X, r.min.y + 14.0, 13.0, hex("#f0e6d0"), Align::Left);
            }
            _ => {
                // the pencil: a short slanted stroke and its tip
                let pr = pencil_rect(*r, &q.name);
                let (x, y) = (pr.min.x + 9.0, pr.min.y + 10.0);
                p.line(x - 3.0, y + 3.0, x + 5.0, y - 5.0, dim, 2.0);
                p.triangle(Vec2::new(x - 6.0, y + 6.0), Vec2::new(x - 4.5, y + 1.5), Vec2::new(x - 1.5, y + 4.5), dim);
            }
        }
        for &(_, j) in cards.men.iter().filter(|m| m.0 == s) {
            let (ix, iy) = (ICON_X0 + j as f32 * ICON_DX, r.min.y + ICON_DY);
            p.fill_rect(ix - 10.0, iy - 11.0, 20.0, 22.0, rgba(255, 255, 255, 0.22));
            p.stroke_rect(ix - 10.0, iy - 11.0, 20.0, 22.0, Color::WHITE, 1.5);
        }
    }
    let m = p.mouse;
    if let Some((g, _, true, _)) = cards.drag {
        match g {
            Grab::Man(s, j) => {
                // the card it can go to lit, the slot for a new squad, the soldier under the mouse (js hud.js:478)
                if let Some(k) = rects.iter().position(|r| r.contains(m))
                    && ours.get(k).is_some_and(|&t| t != s)
                {
                    let r = rects[k];
                    p.stroke_rect(r.min.x, r.min.y, r.width(), r.height(), sq_color(inf.number(ours[k]) - 1), 2.5);
                }
                if let Some(r) = new_card_rect(&rects) {
                    let on = r.contains(m);
                    p.rrect(r.min.x, r.min.y, r.width(), r.height(), 6.0, Some(rgba(79, 227, 224, if on { 0.25 } else { 0.08 })), Some(hex("#4fe3e0")));
                    p.text("+ nuova squadra", r.center().x, r.center().y, 13.0, hex("#4fe3e0"), Align::Center);
                }
                let n = if cards.men.contains(&(s, j)) { cards.men.len() } else { 1 };
                let kind = inf.squads.get(s).and_then(|q| q.soldiers.get(j)).and_then(|x| cfg.role.get(x.role)).map_or("rifle", |r| r.id.as_str());
                super::hud::unit_icon(p, kind, m.x + 6.0, m.y + 6.0, 20.0, Color::WHITE, Color::WHITE, false);
                if n > 1 {
                    p.text(format!("×{n}"), m.x + 20.0, m.y - 6.0, 12.0, Color::WHITE, Align::Left);
                }
            }
            Grab::Squad(s) => {
                let col = sq_color(inf.number(s) - 1);
                let name: String = inf.squads[s].name.chars().take(12).collect();
                p.rrect(m.x + 14.0, m.y - 26.0, 130.0, 20.0, 4.0, Some(rgba(10, 14, 12, 0.9)), Some(col));
                p.text(format!("{} {name} → posto", inf.number(s)), m.x + 79.0, m.y - 16.0, 11.0, col, Align::Center);
            }
        }
    }
    if let Some((from, _)) = cards.boxsel
        && from.distance(m) > DRAG_MAN_PX
    {
        let r = Rect::from_corners(from, m);
        let cyan = hex("#4fe3e0");
        p.fill_rect(r.min.x, r.min.y, r.width(), r.height(), alpha(cyan, 0.08));
        let c = [r.min, Vec2::new(r.max.x, r.min.y), r.max, Vec2::new(r.min.x, r.max.y)];
        for i in 0..4 {
            let (a, b) = (c[i], c[(i + 1) % 4]);
            p.dashed(a.x, a.y, b.x, b.y, cyan, 1.5, 5.0, 4.0);
        }
    }
}

/// A card dragged over the world: the post under the mouse lit white (js drawEscortPosts `hot`).
#[allow(clippy::type_complexity)]
pub fn draw_hot_post(
    cfg: Res<GameConfig>,
    cards: Res<Cards>,
    inf: Option<Res<Infantry>>,
    (controls, radio, form, tanks): (Res<PlayerControls>, Res<RadioHold>, Res<TankFormation>, Query<&Tank>),
    map: Option<Res<crate::world::VoxelMap>>,
    mut gizmos: Gizmos,
) {
    let (Some(inf), Some(map)) = (inf, map) else { return };
    let Some((Grab::Squad(_), _, true, _)) = cards.drag else { return };
    let mouse = if radio.on { radio.mouse } else { controls.mouse };
    let spots = post_spots(&cfg, form.form, &inf, tanks.single().ok());
    let Some(j) = mouse.and_then(|m| hot_post(&spots, m.xz(), cfg.command.post_pick_m)) else { return };
    let p = spots[j];
    let at = Vec3::new(p.x, crate::systems::infantry::ground_y(&map, p) + HOT_LIFT_M, p.y);
    let flat = Quat::from_rotation_x(std::f32::consts::FRAC_PI_2);
    for r in [HOT_RING_M, HOT_RING_M * 0.85] {
        gizmos.circle(Isometry3d::new(at, flat), r, Color::WHITE);
    }
}

/// The cards' parts: [`Cards`], the keys of a name being written, the mouse over the cards, the lit post. The drawing
/// on top of the cards, [`draw_cards_extra`], is in the interface's paint chain.
pub struct CardsPlugin;

impl Plugin for CardsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Cards>()
            .init_resource::<CardsRun>()
            .add_systems(Last, drive_cards_run)
            .add_systems(PreUpdate, rename_keys.after(bevy::input::InputSystems))
            .add_systems(Update, (card_input.before(super::squad_view::squad_input), draw_hot_post));
    }
}

/// The scripted look at the cards (`--aids`, once the aids' scenes are done: `start`): the real mouse and keys, as
/// messages, drag a soldier onto "+ nuova squadra", write the new squad's name, drag the first card onto a post and draw
/// a box round our men; a screenshot of each. `pass` when each did what it should.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct CardsRun {
    /// The aids' run hands over.
    pub start: bool,
    /// Over: the aids' run ends.
    pub done: bool,
    /// Each scene did what it should.
    pub pass: bool,
    /// Where the camera should look, and turned this much from the aids' run's bearing, radians.
    pub focus: Option<Vec2>,
    /// See `focus`.
    pub yaw_off: f32,
    step: u8,
    t0: f32,
    squads: usize,
    new: Option<usize>,
    box_to: Vec2,
    supp: Option<(usize, usize, f32)>,
}

/// The name the scripted run writes.
const RUN_NAME: &str = "Vedette";
/// Seconds between the scripted run's steps; the longer wait lets the camera settle.
const RUN_STEP_S: f32 = 0.3;
/// See [`RUN_STEP_S`].
const RUN_SETTLE_S: f32 = 0.9;
/// The sector's suppression in the scripted run: the apex this far from the tip at most, metres; the most seconds to
/// get there, and the least of firing before the picture.
const RUN_SUPP_REACH_M: f32 = 30.0;
/// See [`RUN_SUPP_REACH_M`].
const RUN_SUPP_S: f32 = 14.0;
/// See [`RUN_SUPP_REACH_M`].
const RUN_SUPP_FIRE_S: f32 = 4.0;
/// The exit's scene: the camera this share of the way from the tank to the exit.
const RUN_EXIT_K: f32 = 0.6;
/// The box's margin round our men, logical pixels.
const RUN_BOX_PX: f32 = 30.0;

/// Drives [`CardsRun`].
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn drive_cards_run(
    mode: Res<RunMode>,
    cfg: Res<GameConfig>,
    real: Res<Time<Real>>,
    mut run: ResMut<CardsRun>,
    (paint, cards, inf, mut follow, map): (Res<Paint>, Res<Cards>, Option<Res<Infantry>>, ResMut<Following>, Option<Res<crate::world::VoxelMap>>),
    (form, tanks, cams): (Res<TankFormation>, Query<&Tank>, Query<(&Camera, &GlobalTransform), With<Camera3d>>),
    mut wins: Query<(Entity, &mut Window), With<bevy::window::PrimaryWindow>>,
    (mut clicks, mut typed): (MessageWriter<bevy::input::mouse::MouseButtonInput>, MessageWriter<KeyboardInput>),
    mut commands: Commands,
    (mut tasks, mut vt, mut controls): (ResMut<SquadTasks>, ResMut<Time<Virtual>>, ResMut<PlayerControls>),
    (mut fog, mission): (Option<ResMut<crate::systems::fog::Fog>>, Option<Res<crate::systems::mission::Mission>>),
) {
    use bevy::{
        input::ButtonState,
        render::view::screenshot::{Screenshot, save_to_disk},
    };
    let RunMode::Aids { dir, .. } = &*mode else { return };
    let (Some(inf), Some(map)) = (inf, map) else { return };
    let Ok((win_e, mut win)) = wins.single_mut() else { return };
    if !run.start || run.done {
        return;
    }
    let t = real.elapsed_secs();
    let wait = match run.step {
        15 => RUN_SETTLE_S * 2.0,
        11 | 14 | 20 | 22 => RUN_SETTLE_S,
        _ => RUN_STEP_S,
    };
    if run.step > 0 && t < run.t0 + wait {
        return;
    }
    let scale = paint.scale;
    let mut cursor = |at: Vec2| win.set_cursor_position(Some(at * scale));
    let mut click = |state: ButtonState| {
        clicks.write(bevy::input::mouse::MouseButtonInput { button: MouseButton::Left, state, window: win_e });
    };
    let shot = |commands: &mut Commands, name: &str| {
        let _ = std::fs::create_dir_all(dir);
        commands.spawn(Screenshot::primary_window()).observe(save_to_disk(dir.join(name)));
    };
    let ours = inf.ours();
    let card_of = |s: usize| ours.iter().position(|&o| o == s).and_then(|k| paint.cards.get(k).copied());
    let cam = cams.iter().find(|(c, _)| c.is_active);
    run.t0 = t;
    match run.step {
        0 => {
            // interface v03 (design/interfaccia-v01.md section 6): a soldier's card dragged into the first empty block
            run.pass = true;
            run.squads = ours.len();
            let cv = &super::v01::layout().slots.cards;
            let so = paint.zone_off(Zone::Squads);
            let card = |s: usize, j: usize| cv.slot(inf.number(s).saturating_sub(1), j).map(|(_, x)| Vec2::new(x + cv.card_w / 2.0, cv.y + cv.h / 2.0) + so);
            let two = ours.iter().copied().find(|&s| inf.number(s) <= super::hud::BLOCKS && inf.squads[s].soldiers.iter().filter(|m| m.alive() && m.afoot()).count() >= 2);
            let Some(at) = two.and_then(|s| card(s, inf.squads[s].soldiers.iter().position(|m| m.alive() && m.afoot()).unwrap_or(0))) else {
                println!("rustline schede: nessuna squadra di due uomini con la scheda");
                run.pass = false;
                run.step = 20;
                return;
            };
            cursor(at);
        }
        1 | 12 | 16 => click(ButtonState::Pressed),
        // a double click on the new squad's name: the name to write
        6 | 7 => {
            click(ButtonState::Pressed);
            click(ButtonState::Released);
        }
        2 => {
            let cv = &super::v01::layout().slots.cards;
            match (1..=super::hud::BLOCKS).find(|&k| inf.by_number(k).is_none()).and_then(|k| cv.slot(k - 1, 0)) {
                Some((_, x)) => cursor(Vec2::new(x + cv.card_w / 2.0, cv.y + cv.h / 2.0) + paint.zone_off(Zone::Squads)),
                None => {
                    println!("rustline schede: nessun blocco libero");
                    run.pass = false;
                }
            }
        }
        3 => shot(&mut commands, "porting-gap-trascina-soldato.png"),
        4 | 19 => click(ButtonState::Released),
        5 => {
            run.new = (ours.len() == run.squads + 1).then(|| ours.last().copied()).flatten();
            println!("rustline schede: {} squadre, prima {}", ours.len(), run.squads);
            run.pass &= run.new.is_some();
            shot(&mut commands, "porting-gap-nuova-squadra.png");
            let so = paint.zone_off(Zone::Squads);
            let name = run.new.and_then(|s| super::v03::box_of("SQ_NAME").map(|[x, y, w, h]| Vec2::new(x + super::v03::block_dx(inf.number(s) - 1) + w / 2.0, y + h / 2.0) + so));
            match name {
                Some(at) => cursor(at),
                None => run.step = 9,
            }
        }
        8 => {
            run.pass &= cards.rename.is_some();
            // the name there is cleared first, as a player would
            let old = cards.rename.as_ref().map_or(0, |r| r.1.chars().count());
            for _ in 0..old {
                for state in [ButtonState::Pressed, ButtonState::Released] {
                    typed.write(KeyboardInput { key_code: KeyCode::Backspace, logical_key: Key::Backspace, state, text: None, repeat: false, window: win_e });
                }
            }
            for c in RUN_NAME.chars() {
                for state in [ButtonState::Pressed, ButtonState::Released] {
                    typed.write(KeyboardInput { key_code: KeyCode::KeyA, logical_key: Key::Character(c.to_string().into()), state, text: None, repeat: false, window: win_e });
                }
            }
        }
        9 => {
            shot(&mut commands, "porting-gap-rinomina.png");
            for state in [ButtonState::Pressed, ButtonState::Released] {
                typed.write(KeyboardInput { key_code: KeyCode::Enter, logical_key: Key::Enter, state, text: None, repeat: false, window: win_e });
            }
        }
        10 => {
            let named = run.new.and_then(|s| inf.squads.get(s)).is_some_and(|q| q.named && q.name == RUN_NAME);
            println!("rustline schede: nome {}", if named { "scritto" } else { "mancante" });
            run.pass &= named;
            // the tank from the other side: in the aids' scene the house stands between the camera and it
            run.focus = tanks.single().ok().map(|t| t.pos);
            run.yaw_off = std::f32::consts::PI;
            // the card dragged onto a post round the tank was the old panel's (interface v01): on to the box
            run.step = 14;
        }
        11 => {
            // the first card, by its order line, out of the icons and the pencil
            if let Some(r) = ours.first().and_then(|&s| card_of(s)) {
                cursor(Vec2::new(r.max.x - 20.0, r.max.y - 8.0));
            }
        }
        13 => {
            // the post farthest from the tank on screen: the pointer on the ground, not on the hull
            let tk = tanks.single().ok();
            let spots = post_spots(&cfg, form.form, &inf, tk);
            let ground = |p: Vec2| Vec3::new(p.x, crate::systems::infantry::ground_y(&map, p), p.y);
            let at = cam.and_then(|(c, gt)| {
                let scr = |p: Vec2| super::interface::to_screen(c, gt, ground(p), scale);
                let mid = tk.and_then(|t| scr(t.pos))?;
                spots.iter().filter_map(|&p| scr(p).map(|q| (p, q))).max_by(|a, b| a.1.distance(mid).total_cmp(&b.1.distance(mid)))
            });
            match at {
                Some((p, q)) => {
                    cursor(q);
                    // the world's pointer: the game reads it from the window only in play (tank_view `read_controls`)
                    controls.mouse = Some(ground(p));
                }
                None => run.pass = false,
            }
        }
        14 => {
            shot(&mut commands, "porting-gap-scheda-su-posto.png");
            click(ButtonState::Released);
        }
        17 => cursor(run.box_to),
        18 => shot(&mut commands, "porting-gap-riquadro.png"),
        20 => {
            println!("rustline schede: {} soldati nel riquadro", cards.men.len());
            run.pass &= !cards.men.is_empty();
            // the sector's suppression (row 19): a squad with a machine gunner keeps the nearest raiders under fire
            let gunner = |q: &Squad| q.soldiers.iter().any(|m| m.alive() && m.afoot() && cfg.role.get(m.role).is_some_and(|r| cfg.ai.sup.mg_roles.contains(&r.id)));
            let tk = tanks.single().ok().map(|t| t.pos);
            let mg = ours.iter().copied().find(|&s| gunner(&inf.squads[s]) && tk.is_some_and(|t| inf.in_radio(s, t, &cfg.infantry)));
            let mid = |q: &Squad| {
                let men: Vec<Vec2> = q.soldiers.iter().filter(|m| m.alive()).map(|m| m.pos).collect();
                men.iter().copied().sum::<Vec2>() / men.len().max(1) as f32
            };
            let foe = mg.and_then(|s| {
                let at = mid(&inf.squads[s]);
                inf.squads.iter().enumerate().filter(|(_, q)| q.side == crate::systems::infantry::Side::Raider && q.soldiers.iter().any(|m| m.alive())).min_by(|a, b| mid(a.1).distance(at).total_cmp(&mid(b.1).distance(at))).map(|(r, q)| (s, r, mid(q)))
            });
            let Some((s, r, tip)) = foe else {
                println!("rustline schede: nessuna squadra con mitragliere o nessun predone");
                run.pass = false;
                run.done = true;
                return;
            };
            // the apex within `RUN_SUPP_REACH` of the tip, on the side of the squad
            let from = mid(&inf.squads[s]);
            let at = tip + (from - tip).normalize_or(Vec2::Y) * from.distance(tip).min(RUN_SUPP_REACH_M);
            let face = (tip - at).x.atan2((tip - at).y);
            // as squad_input does: any order but a post ends "Seguimi"
            follow.set(s, false);
            tasks.0.push(crate::systems::orders::TaskRequest { squad: s, cmd: Command::SuppArea { at, tip, face } });
            run.supp = Some((s, r, real.elapsed_secs()));
            run.focus = Some((at + tip) * 0.5);
            vt.unpause();
        }
        21 => {
            // the squad there and firing a while (up to `RUN_SUPP_S`), then the picture
            let Some((s, r, t0)) = run.supp else { return };
            let walking = inf.squads[s].soldiers.iter().any(|m| m.alive() && !m.path.is_empty());
            if walking && t < t0 + RUN_SUPP_S || t < t0 + RUN_SUPP_FIRE_S {
                return;
            }
            vt.pause();
            shot(&mut commands, "porting-gap-soppressione-settore.png");
            let pinned = inf.squads[r].soldiers.iter().filter(|m| m.alive() && m.sup > 0.0).count();
            let label = order_label(&inf.squads[s], false, None, walking);
            println!("rustline schede: soppressione sul settore, {pinned} predoni soppressi, scheda \"{label}\"");
            run.pass &= pinned > 0 && label == "Soppressione";
            // the places' labels (row 44): the exit, explored as a scout would, the camera on it
            match mission.as_deref().map(|m| m.exit) {
                Some(exit) => {
                    if let Some(f) = fog.as_deref_mut() {
                        let c = f.cell(exit);
                        f.exp_t[c] = 1;
                        f.exp[c] = 1.0;
                    }
                    // the camera between the tank and the exit (it stands at the map's edge), its label in sight
                    let tk = tanks.single().ok().map_or(exit, |t| t.pos);
                    run.focus = Some(tk.lerp(exit, RUN_EXIT_K));
                    run.yaw_off = 0.0;
                }
                None => {
                    println!("rustline schede: nessuna uscita");
                    run.pass = false;
                    run.done = true;
                }
            }
        }
        22 => {
            shot(&mut commands, "porting-gap-cartelli-siti.png");
            run.done = true;
        }
        15 => {
            // after the card on the post: the box round our men, its first corner off the cards
            box_corners(&mut run, &inf, &follow, &paint, cam, &mut cursor);
        }
        _ => {}
    }
    run.step += 1;
}

/// The scripted run's box: the card on the post checked, the box's corners round our men in sight.
fn box_corners(run: &mut CardsRun, inf: &Infantry, follow: &Following, paint: &Paint, cam: Option<(&Camera, &GlobalTransform)>, cursor: &mut impl FnMut(Vec2)) {
    let ours = inf.ours();
    let scale = paint.scale;
    {
        let on = ours.first().is_some_and(|&s| follow.on(s));
        println!("rustline schede: scheda sul posto, {}", if on { "segue" } else { "non segue" });
        run.pass &= on;
        let pts: Vec<Vec2> = cam
            .map(|(c, gt)| {
                ours.iter()
                    .flat_map(|&s| inf.squads[s].soldiers.iter().filter(|m| m.alive() && m.afoot()))
                    .filter_map(|m| super::interface::to_screen(c, gt, Vec3::new(m.pos.x, m.y + 1.0, m.pos.y), scale))
                    .filter(|p| !paint.cards.iter().any(|r| r.contains(*p)) && p.x > 0.0 && p.y > 0.0 && p.x < paint.w && p.y < paint.h)
                    .collect()
            })
            .unwrap_or_default();
        match pts.iter().copied().reduce(Vec2::min).zip(pts.iter().copied().reduce(Vec2::max)) {
            Some((lo, hi)) => {
                let edge = Vec2::new(paint.w, paint.h) - 2.0;
                cursor((lo - RUN_BOX_PX).clamp(Vec2::splat(2.0), edge));
                run.box_to = (hi + RUN_BOX_PX).clamp(Vec2::splat(2.0), edge);
            }
            None => run.pass = false,
        }
    }
}

/// A band's card, open once a scout of ours has watched it (design/percezione-informazione.md §5, §7, P8): how many
/// men it has left, their arms (the trade's name and how many bear it), whether its radio man lives, its task.
#[derive(Clone, Debug, PartialEq)]
pub struct BandCard {
    /// Its living men.
    pub men: usize,
    /// Their arms: the trade's name, how many.
    pub arms: Vec<(String, usize)>,
    /// Its radio man lives.
    pub radio: bool,
    /// Its task: the commander's (P10), else what the band does in words (F3's), else its state.
    pub task: String,
    /// Its role, what is left of it (design/ia-generale.md §2.1): its specialist fallen, a band of riflemen.
    pub role: crate::systems::command::BandRole,
}

/// Band `k`'s card as it stands (see [`BandCard`]).
pub fn band_card(roles: &[crate::systems::infantry::RoleDef], b: &Battle, inf: &Infantry, k: usize) -> BandCard {
    use crate::systems::ai::BandState;
    let Some(band) = b.bands.get(k) else { return BandCard { men: 0, arms: Vec::new(), radio: false, task: String::new(), role: Default::default() } };
    let men: Vec<&crate::systems::infantry::Soldier> = inf.squads.get(band.squad).map(|q| q.soldiers.iter().filter(|m| m.alive()).collect()).unwrap_or_default();
    let mut arms: Vec<(String, usize)> = Vec::new();
    for m in &men {
        let name = roles.get(m.role).map_or("?", |d| d.name.as_str());
        match arms.iter_mut().find(|a| a.0 == name) {
            Some(a) => a.1 += 1,
            None => arms.push((name.to_owned(), 1)),
        }
    }
    let radio = band.radio.and_then(|i| inf.squads.get(band.squad)?.soldiers.get(i)).is_some_and(|m| m.alive());
    let task = match b.command.as_ref().and_then(|c| c.tasks.get(k).copied().flatten()) {
        Some(t) => t.name().to_owned(),
        None if !band.task.is_empty() => band.task.to_owned(),
        None => match band.state {
            BandState::Calm => "a riposo",
            BandState::Suspicious => "sospettosa",
            BandState::Engaged => "combatte",
            BandState::Searching => "cerca",
            BandState::Retreating => "ripiega",
        }
        .to_owned(),
    };
    BandCard { men: men.len(), arms, radio, task, role: b.band_role(roles, inf, k) }
}

/// Which of `pts` (the open cards' places on the screen) lies nearest `to` (the pointer): the one card shown.
pub fn nearest_to(pts: &[Vec2], to: Vec2) -> Option<usize> {
    pts.iter().enumerate().min_by(|a, b| a.1.distance_squared(to).total_cmp(&b.1.distance_squared(to))).map(|(i, _)| i)
}

/// The colour of a sniper's mark: the yellow of the director's palette (design/interfaccia-v01.md §4, `#fff23d`),
/// which stands out on the raiders' red.
const MARK_COL: Color = Color::srgb(1.0, 0.949, 0.239);

/// P8 on the screen (design/percezione-informazione.md §5, §7): over each band whose card is open and whose men our
/// eyes see, its card; on each radio man or runner a sniper of ours marked, while our eyes see him, a red frame round
/// him (and its ring on the minimap). Both are stand-ins till the director draws them (design/interfaccia-v01.md): the
/// panels' half-black ground and the pixel letters, the palette's yellow.
#[allow(clippy::too_many_arguments)]
pub fn draw_band_cards(
    cfg: Res<GameConfig>,
    recon: Option<Res<crate::campaign::recon::Recon>>,
    (battle, inf, seen): (Option<Res<Battle>>, Option<Res<Infantry>>, Option<Res<super::interface::SeenMen>>),
    cams: Query<(&Camera, &GlobalTransform), With<Camera3d>>,
    mut paint: ResMut<Paint>,
    mut minimarks: Option<ResMut<super::minimap::MiniMarks>>,
    (fig_size, vols): (Option<Res<super::aids::BigFigures>>, Option<Res<super::unit_marks::Volumes>>),
) {
    let (Some(recon), Some(b), Some(inf)) = (recon, battle, inf) else { return };
    let Ok((cam, gt)) = cams.single() else { return };
    let mk = super::unit_marks::Marker::new(cam, gt, paint.scale, &cfg, vols.as_deref(), fig_size.as_deref(), 0.0);
    let all = super::interface::SeenMen::default();
    let seen = seen.as_deref().unwrap_or(&all);
    let scale = paint.scale;
    // the marks: corners round the man's figure as drawn, 3 px off it
    for &(s, i) in &recon.marked {
        let Some(m) = inf.squads.get(s).and_then(|q| q.soldiers.get(i)).filter(|m| m.alive() && seen.sees(s, i)) else { continue };
        if let Some(mk) = minimarks.as_mut() {
            mk.next.push(super::minimap::MiniMark::Ring { at: m.pos, r: 4.0, col: MARK_COL });
        }
        let Some(fr) = mk.man(s, i, m).map(|f| f.rect()) else { continue };
        let (p, hw, k) = (fr.center(), fr.half_size() + Vec2::splat(3.0), 7.0);
        for (sx, sy) in [(-1.0f32, -1.0f32), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
            let c = Vec2::new(p.x + sx * hw.x, p.y + sy * hw.y);
            paint.line(c.x, c.y, c.x - sx * k, c.y, MARK_COL, 2.0);
            paint.line(c.x, c.y, c.x, c.y - sy * k, MARK_COL, 2.0);
        }
    }
    // the cards: one at a time (the director, 2026-12-17), the band's nearest the pointer, by its leader over its head
    let open: Vec<(usize, Vec2)> = (0..b.bands.len())
        .filter(|&k| recon.card_open(k) && super::notice_view::band_seen(&b, &inf, seen, k))
        .filter_map(|k| {
            let at = b.rep(&inf, k)?;
            let y = inf.squads.get(b.bands[k].squad).and_then(|q| q.soldiers.iter().find(|m| m.alive())).map_or(0.0, |m| m.y);
            super::interface::to_screen(cam, gt, Vec3::new(at.x, y + 2.6, at.y), scale).map(|p| (k, p))
        })
        .collect();
    let pts: Vec<Vec2> = open.iter().map(|o| o.1).collect();
    if let Some(&(k, p)) = nearest_to(&pts, paint.mouse).and_then(|j| open.get(j)) {
        let c = band_card(&cfg.role, &b, &inf, k);
        let arms = c.arms.iter().map(|(n, k)| if *k > 1 { format!("{n} x{k}") } else { n.clone() }).collect::<Vec<_>>().join(", ");
        // a band of the clock's waves carries the hunters' name: nothing is had from it (design/ia-generale.md §4.3)
        let hunters = if b.bands.get(k).is_some_and(|x| x.wave) { " · cacciatori" } else { "" };
        let lines = [format!("BANDA · {} · {} uomini{hunters}", c.role.name(), c.men), arms, format!("radio: {}", if c.radio { "sì" } else { "no" }), format!("compito: {}", c.task)];
        let (size, lh, pad) = (14.0, 16.0, 6.0);
        let w = lines.iter().map(|l| Paint::measure_px(l, size)).fold(0.0, f32::max) + pad * 2.0;
        let hgt = lh * lines.len() as f32 + pad * 2.0;
        // under the radio's tab, over the squads' row (their names' buttons stand 56 px over the cards), and left of
        // the minimap while it is that high: it never covers them
        // (each where its block shows on the screen: paint.rs `Zone`)
        let slots = &super::v01::layout().slots;
        let (ro, so, vo) = (paint.zone_off(Zone::Radio), paint.zone_off(Zone::Squads), paint.zone_off(Zone::View));
        let radio_foot = slots.radio.tab[1] + slots.radio.tab[3] + 4.0 + ro.y;
        let squads_top = slots.cards.y - 56.0 - 4.0 + so.y;
        let top = (p.y - hgt).min(squads_top - hgt).max(radio_foot);
        let mm = &slots.minimap;
        let right = if top < mm.tab[1] + mm.tab[3] + vo.y { mm.panel[0] - 4.0 + vo.x } else { paint.w - 2.0 };
        let x = (p.x + 18.0).min(right - w).max(2.0);
        paint.fill_rect(x, top, w, hgt, Color::srgba(0.0, 0.0, 0.0, 0.75));
        for (j, l) in lines.iter().enumerate() {
            paint.text_px(l.clone(), x + pad, top + pad + lh * j as f32 + lh * 0.5, size, Color::WHITE, Align::Left);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::systems::infantry::{Side, Soldier};

    fn squad() -> Squad {
        Squad::new(Side::Player, vec![Soldier::new(0, Vec2::ZERO, 1.0, 0.0, 30.0)])
    }

    #[test]
    fn the_card_says_what_the_squad_does_in_the_js_words() {
        let mut q = squad();
        assert_eq!(order_label(&q, false, None, false), "Ferma");
        assert_eq!(order_label(&q, true, None, false), "Segue");
        assert_eq!(order_label(&q, false, Some(false), true), "Ricognizione");
        assert_eq!(order_label(&q, false, Some(true), false), "Contatto");
        q.task = Task::Ambush { set: false, sprung: None };
        assert_eq!(order_label(&q, false, None, true), "Si apposta");
        q.task = Task::Ambush { set: true, sprung: None };
        assert_eq!(order_label(&q, false, None, false), "In agguato");
        q.task = Task::Retreat;
        assert_eq!(order_label(&q, false, None, true), "Ripiega");
        q.task = Task::Free;
        q.order = Some((OrderKind::Assault, Vec2::ONE));
        assert_eq!(order_label(&q, false, None, true), "Assalto");
        q.quiet_leg = true;
        q.order = Some((OrderKind::Move, Vec2::ONE));
        assert_eq!(order_label(&q, false, None, true), "Marcia, non spara");
        q.quiet_leg = false;
        assert_eq!(order_label(&q, false, None, false), "In posizione");
        q.soldiers[0].hp = 0.0;
        assert_eq!(order_label(&q, false, None, false), "Persa");
    }

    #[test]
    fn an_icon_answers_near_its_middle_and_the_new_squad_slot_lies_under_the_last_card() {
        let card = Rect::new(14.0, 100.0, 244.0, 152.0);
        assert_eq!(icon_at(card, Vec2::new(32.0 + 25.0 * 2.0 + 5.0, 136.0), 4), Some(2));
        assert_eq!(icon_at(card, Vec2::new(32.0 + 25.0 * 5.0, 136.0), 4), None);
        let slot = new_card_rect(&[card]).expect("a slot");
        assert_eq!((slot.min.y, slot.max.y), (157.0, 157.0 + NEW_CARD_H));
        assert_eq!(hot_post(&[Vec2::ZERO, Vec2::new(5.0, 0.0)], Vec2::new(4.2, 0.0), 1.6), Some(1));
        assert_eq!(hot_post(&[Vec2::ZERO], Vec2::new(4.0, 0.0), 1.6), None);
    }
}
