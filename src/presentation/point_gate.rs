//! The guns kept still while a command waits for its point (the director, 2026-12-28: «cliccando il punto sul terreno
//! dove saltare con il mech, prima parte un colpo dell'arma, poi il mech salta»). The controls are read once a frame
//! before the fixed steps, and the guns fire in those steps: whoever takes a click as its own must take it before them.
//! So here, in one chain between the reading of the controls and the hulls' own inputs, the clicks of the armed
//! systems and of the salvos' marks are read, then the gate closes: no cannon, no coax, no arm of the mech while a
//! system, a soldier's power or a salvo waits for a point, nor after the click that gave or cancelled it till both
//! buttons are up. A rail gun charging when the gate closes loses its charge: let go it would fire.

use bevy::{
    app::{RunFixedMainLoop, RunFixedMainLoopSystems},
    prelude::*,
};

use super::{aids, expanded_card, heavy_view, mech_view, paint::Paint, tank_view};
use crate::systems::{PlayerControls, active::Actives, arsenal, heavy::Heavy, loadout::Catalog, mech, mech::MechArms};

/// The inputs that lay points and the gate, before the fixed steps.
pub struct PointGatePlugin;

impl Plugin for PointGatePlugin {
    fn build(&self, app: &mut App) {
        // a soldier's power waiting for its point: his squad knows it before the click is read
        app.add_systems(PreUpdate, super::expanded_card::squad_waits.after(bevy::input::InputSystems).before(super::expanded_card::drive_aim).run_if(resource_exists::<super::expanded_card::Expanded>));
        app.init_resource::<PointGate>().add_systems(
            RunFixedMainLoop,
            // the right arm's salvo takes its clicks before the left arm's
            (mech_view::right_salvo_input, heavy_view::salvo_input, heavy_view::active_input, close_gate)
                .chain()
                .after(tank_view::read_controls)
                .after(tank_view::script_controls)
                .after(aids::radio_hold)
                .before(mech::mech_input)
                .before(arsenal::arsenal_input)
                .in_set(RunFixedMainLoopSystems::BeforeFixedMainLoop)
                .run_if(resource_exists::<Paint>),
        );
    }
}

/// The gate on the guns: see the module.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PointGate {
    /// A command waited for its point in the last frame.
    was: bool,
    /// A click was a command's: closed till both buttons are up.
    held: bool,
    /// Closed this frame.
    closed: bool,
}

impl PointGate {
    /// One frame: `waiting` a command waits for its point; `orders` the clicks are orders (the pause, the radio);
    /// `down` a button is down, `clicked` one went down in this frame. True while the guns keep still for a command;
    /// under the orders they are still already, and only the click that began there is held back.
    ///
    /// ```
    /// use rustline::presentation::point_gate::PointGate;
    ///
    /// let mut g = PointGate::default();
    /// assert!(g.step(true, false, false, false), "a power waits");
    /// assert!(g.step(false, false, true, true), "the click that gives its point");
    /// assert!(g.step(false, false, true, false), "still down");
    /// assert!(!g.step(false, false, false, false), "up: the guns are the player's again");
    /// ```
    pub fn step(&mut self, waiting: bool, orders: bool, down: bool, clicked: bool) -> bool {
        self.held = down && (self.held || waiting || self.was || (orders && clicked));
        self.was = waiting;
        self.closed = waiting || self.held;
        self.closed
    }

    /// The guns keep still this frame.
    pub fn closed(&self) -> bool {
        self.closed
    }
}

/// Whether a command waits for a point on the ground: an active system armed, or just asked for and not yet armed by
/// the fixed step, or its points not yet taken; a soldier's power of the expanded card; a salvo being marked with
/// Shift.
pub fn waiting(actives: Option<&Actives>, cat: Option<&Catalog>, power: bool, marking: bool) -> bool {
    let aimed = |id: &String| cat.and_then(|c| c.system(id)).is_some_and(|s| s.aim_n > 0);
    power || marking || actives.is_some_and(|a| a.armed.is_some() || !a.fire.is_empty() || a.press.iter().any(aimed))
}

/// Before the fixed steps, the points' clicks read: closes or opens the gate, and while it is closed takes the trigger
/// and the coax (on the mech the right arm's trigger) and lets a rail gun's charge go without a shot.
#[allow(clippy::too_many_arguments)]
pub fn close_gate(
    buttons: Res<ButtonInput<MouseButton>>,
    vt: Res<Time<Virtual>>,
    (actives, cat): (Option<Res<Actives>>, Option<Res<Catalog>>),
    card: Option<Res<expanded_card::Expanded>>,
    radio: Option<Res<aids::RadioHold>>,
    mut gate: ResMut<PointGate>,
    mut c: ResMut<PlayerControls>,
    (mut heavy, mut arms): (Option<ResMut<Heavy>>, Option<ResMut<MechArms>>),
) {
    let marking = heavy.as_deref().is_some_and(|h| h.kind == Some("salvo") && h.shift && !h.auto_shift)
        || arms.as_deref().is_some_and(|a| a.kind == Some("salvo") && a.heavy.shift && !a.heavy.auto_shift);
    let power = card.is_some_and(|x| x.aim.is_some());
    let both = [MouseButton::Left, MouseButton::Right];
    let orders = vt.is_paused() || radio.is_some_and(|r| r.on);
    if !gate.step(waiting(actives.as_deref(), cat.as_deref(), power, marking), orders, buttons.any_pressed(both), buttons.any_just_pressed(both)) {
        return;
    }
    (c.trigger, c.coax) = (false, false);
    if let Some(h) = heavy.as_deref_mut().filter(|h| h.charge > 0.0) {
        (h.charge, h.hold_t) = (0.0, 0.0);
    }
    if let Some(a) = arms.as_deref_mut().filter(|a| a.heavy.charge > 0.0) {
        (a.heavy.charge, a.heavy.hold_t) = (0.0, 0.0);
    }
}
