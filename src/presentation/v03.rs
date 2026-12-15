//! Interface v03's buttons (design/interfaccia-v01.md section 6): every button drawn from the director's sprites at
//! its place on the 1280 x 720 canvas. A button with states shows the one in force; a key turns them; a click goes
//! to the next (with two states, to the other); with more than two, the mouse over it shows the other states where
//! the drawing puts them, and a click on one picks it.

use bevy::prelude::*;

use super::paint::Paint;
use super::v01::{layout, PxBox};

/// A button's box as drawn, by its sprite's name, or None for a name the drawing lacks.
pub fn box_of(name: &str) -> Option<PxBox> {
    layout().buttons.get(name).copied()
}

/// Draws the sprite `name` at its drawn place moved by `(dx, dy)`; a squad's sprite (`SQ_`) has its frame tinted
/// `frame`. Returns its box on the canvas.
pub fn sprite(p: &mut Paint, name: &str, dx: f32, dy: f32, frame: Color) -> Option<Rect> {
    let [x, y, w, h] = box_of(name)?;
    let (x, y) = (x + dx, y + dy);
    p.v01_sprite(name, None, x, y, w, h, Color::WHITE);
    if name.starts_with("SQ_") {
        p.v01_sprite(&format!("{name}_FRAME"), None, x, y, w, h, frame);
    }
    Some(Rect::new(x, y, x + w, y + h))
}

/// Draws `name` at the place of `at` (another sprite: a button's own place), moved by `(dx, dy)`.
pub fn sprite_at(p: &mut Paint, name: &str, at: &str, dx: f32, dy: f32, frame: Color) -> Option<Rect> {
    let [ax, ay, _, _] = box_of(at)?;
    let [sx, sy, _, _] = box_of(name)?;
    sprite(p, name, ax - sx + dx, ay - sy + dy, frame)
}

/// A button of `n` states named `{base}_0` to `{base}_{n-1}`, drawn at `{base}_0`'s place moved by `(dx, dy)` and
/// showing state `cur`. Returns the state a click picked: the next one on the button, or the one clicked among the
/// others, which open once the mouse has rested on the button and stay while it is over the button or them (only
/// with more than two states, in the places the drawing gives `{base}_1` onwards, in their order without the one in
/// force). `tip` shows under the mouse.
#[allow(clippy::too_many_arguments)]
pub fn state_button(p: &mut Paint, base: &str, n: usize, cur: usize, dx: f32, dy: f32, frame: Color, tip: &str) -> Option<usize> {
    let home = format!("{base}_0");
    let cur = cur.min(n.saturating_sub(1));
    let r = sprite_at(p, &format!("{base}_{cur}"), &home, dx, dy, frame)?;
    let mut picked = None;
    let over = p.hover(r.min.x, r.min.y, r.width(), r.height());
    // the other states, in the drawn places of states 1 onwards: shown while the mouse is on the button or on them
    let others: Vec<usize> = (0..n).filter(|&k| k != cur).collect();
    let slots: Vec<String> = (1..n).map(|k| format!("{base}_{k}")).collect();
    if n > 2 && slots.iter().all(|s| box_of(s).is_some()) {
        let rects: Vec<Rect> = slots.iter().filter_map(|s| box_of(s)).map(|[x, y, w, h]| Rect::new(x + dx, y + dy, x + dx + w, y + dy + h)).collect();
        // the gap between the button and its first other state counts as over them, so the mouse can climb to them
        let area = rects.iter().fold(r, |a, s| a.union(*s));
        // they open once the mouse has rested on the button (hover_delay_s), and stay while it is over them
        if p.rested(Paint::key(("states", base, dx.to_bits(), dy.to_bits())), r, area) {
            for ((&k, slot), s) in others.iter().zip(&slots).zip(&rects) {
                sprite_at(p, &format!("{base}_{k}"), slot, dx, dy, frame);
                p.solid(s.min.x, s.min.y, s.width(), s.height());
                if p.hover(s.min.x, s.min.y, s.width(), s.height()) && p.click {
                    p.click = false;
                    picked = Some(k);
                }
            }
        }
    }
    p.solid(r.min.x, r.min.y, r.width(), r.height());
    p.command(r.min.x, r.min.y, r.width(), r.height(), tip);
    if over && p.click {
        p.click = false;
        picked = Some((cur + 1) % n);
    }
    picked
}

/// A plain button (one state): drawn at its place moved by `(dx, dy)`; true on a click.
pub fn button(p: &mut Paint, name: &str, dx: f32, dy: f32, frame: Color, tip: &str) -> bool {
    let Some(r) = sprite(p, name, dx, dy, frame) else { return false };
    p.solid(r.min.x, r.min.y, r.width(), r.height());
    p.command(r.min.x, r.min.y, r.width(), r.height(), tip);
    if p.hover(r.min.x, r.min.y, r.width(), r.height()) && p.click {
        p.click = false;
        return true;
    }
    false
}

/// A plain button drawing `name` at the place of `at` (the director's drawing swapped two icons: Q and E); true on a
/// click.
pub fn button_at(p: &mut Paint, name: &str, at: &str, tip: &str) -> bool {
    let Some(r) = sprite_at(p, name, at, 0.0, 0.0, Color::WHITE) else { return false };
    p.solid(r.min.x, r.min.y, r.width(), r.height());
    p.command(r.min.x, r.min.y, r.width(), r.height(), tip);
    if p.hover(r.min.x, r.min.y, r.width(), r.height()) && p.click {
        p.click = false;
        return true;
    }
    false
}

/// Squad block `s`'s (from 0) offset from squad 1's, as drawn: one block pitch a squad.
///
/// ```
/// use rustline::presentation::{v01, v03};
/// assert_eq!(v03::block_dx(2), 2.0 * v01::layout().blocks.pitch);
/// ```
pub fn block_dx(s: usize) -> f32 {
    s as f32 * layout().blocks.pitch
}

/// Where the chosen squad's name button sits from the others' (it has no shadow and is drawn larger, as squad 2's in
/// the drawing): its corner less an unchosen one's, a block's pitch taken off.
pub fn selected_offset() -> (f32, f32) {
    match (box_of("SQ_NAME"), box_of("SQ_NAME_SEL")) {
        (Some(a), Some(b)) => (b[0] - a[0] - layout().blocks.pitch, b[1] - a[1]),
        _ => (0.0, 0.0),
    }
}

/// Interface v03's keys with no older home (design/interfaccia-v01.md section 6): G the next formation of the squads
/// following the tank, in the buttons' order; R the radio open or closed. On the field, the order menu shut.
pub fn v03_keys(
    keys: Res<ButtonInput<KeyCode>>,
    screen: Res<super::interface::Screen>,
    mut ui: ResMut<super::interface::UiState>,
    form: Option<ResMut<crate::systems::formation::TankFormation>>,
    menu: Option<Res<super::ordermenu::OrderMenu>>,
) {
    if *screen != super::interface::Screen::Play || menu.is_some_and(|m| m.open.is_some()) {
        return;
    }
    if keys.just_pressed(KeyCode::KeyG)
        && let Some(mut f) = form
    {
        f.form = next_form(f.form);
        f.changed = true;
    }
    if keys.just_pressed(KeyCode::KeyR) {
        ui.radio_open = !ui.radio_open;
    }
}

/// The formation after `f` in the buttons' order ([`super::hud::FORM_ORDER`]), round again.
///
/// ```
/// use rustline::{presentation::v03::next_form, systems::formation::Formation};
/// assert_eq!(next_form(Formation::EchL), Formation::EchR);
/// assert_eq!(next_form(Formation::Free), Formation::EchL);
/// ```
pub fn next_form(f: crate::systems::formation::Formation) -> crate::systems::formation::Formation {
    let order = super::hud::FORM_ORDER;
    let i = order.iter().position(|x| *x == f).unwrap_or(order.len() - 1);
    order[(i + 1) % order.len()]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_state_is_drawn() {
        for (base, n) in [("SQ_GAIT", 4), ("SQ_ROE", 3), ("SQ_FOLLOW", 2), ("SQ_MOUNT", 2), ("FORM", 6), ("SPEED", 2), ("CONES", 2)] {
            for k in 0..n {
                assert!(box_of(&format!("{base}_{k}")).is_some(), "{base}_{k}");
            }
        }
        for name in ["PAUSE_BTN", "ALL_SELECT", "ALL_FOLLOW", "ALL_GAIT", "ALL_ROE", "ROT_CW", "ROT_CCW", "SYSTEM", "SQ_NAME", "SQ_NAME_SEL", "EMPTY_SLOT"] {
            assert!(box_of(name).is_some(), "{name}");
        }
    }

    #[test]
    fn the_chosen_name_sits_two_pixels_up_left() {
        assert_eq!(selected_offset(), (-2.0, -2.0));
        assert_eq!(layout().blocks.pitch, 272.0);
    }

    #[test]
    fn a_squads_other_states_climb_over_its_button() {
        let b = |k: usize| box_of(&format!("SQ_GAIT_{k}")).unwrap();
        assert!(b(1)[1] < b(0)[1] && b(2)[1] < b(1)[1] && b(3)[1] < b(2)[1]);
        assert_eq!(b(1)[1] - b(2)[1], 48.0);
    }
}
