//! The mech's right arm's own sight (design/ratti-nuove-unita.md §1.1: «mirino separato per arma»): the tank's
//! reticle is the left arm's (reticle.rs); the right arm's is a smaller ring on the point its round meets, marked D,
//! with its own reload filling round it, and its rounds left beside it.

use std::f32::consts::{FRAC_PI_2, TAU};

use bevy::prelude::*;

use super::{
    interface::{Screen, to_screen},
    paint::{Align, Paint, hex},
};
use crate::{
    config::GameConfig,
    core::GameState,
    systems::{
        mech::MechArms,
        mission::{Mission, Outcome},
    },
};

/// The right arm's sight drawn over the field.
pub struct MechViewPlugin;

impl Plugin for MechViewPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, draw_right_sight.after(super::paint::begin_paint).before(super::paint::flush_paint).run_if(resource_exists::<Paint>));
    }
}

/// The ring of the right arm: on the point its round meets, `cross_gap_px` across and a half, cream when loaded, its
/// reload in amber round it; D beside it, and its rounds left.
#[allow(clippy::too_many_arguments)]
fn draw_right_sight(
    mut paint: ResMut<Paint>,
    screen: Res<Screen>,
    cfg: Res<GameConfig>,
    vt: Res<Time<Virtual>>,
    arms: Option<Res<MechArms>>,
    mission: Option<Res<Mission>>,
    state: Option<Res<State<GameState>>>,
    cams: Query<(&Camera, &GlobalTransform), With<Camera3d>>,
) {
    let Some(arms) = arms.filter(|a| a.rules.is_some()) else { return };
    if *screen != Screen::Play || !super::reticle::on_field(state.as_deref()) || mission.is_some_and(|m| m.outcome != Outcome::Playing) {
        return;
    }
    if vt.is_paused() || paint.over_ui() || arms.jump.is_some() {
        return;
    }
    let (Some(gun), Some((cam, gt))) = (arms.gun.as_ref(), cams.iter().next()) else { return };
    let Some(at) = arms.sight.surface.as_ref().map(|s| s.c).or(arms.sight.aim.as_ref().map(|a| a.p)) else { return };
    let p = &mut *paint;
    let Some(s) = to_screen(cam, gt, at, p.scale) else { return };
    let r = cfg.tank_model.cross_gap_px * 1.5;
    let (cream, amber) = (hex("#f4f7f2"), hex("#f0a64a"));
    let reload = arms.right_reload().unwrap_or(0.0);
    p.circle(s.x, s.y, r, None, Some((if reload > 0.0 { hex("#9a9a9a") } else { cream }, 1.6)));
    if reload > 0.0 {
        // filling clockwise from the top, as the left arm's (reticle.rs)
        p.arc(s.x, s.y, r + 3.0, -FRAC_PI_2, -FRAC_PI_2 + TAU * (1.0 - reload), amber, 2.6);
    }
    let left: u32 = gun.ammo.iter().sum();
    p.text("D", s.x + r + 5.0, s.y - 4.0, 12.0, cream, Align::Left);
    if !gun.ammo.is_empty() {
        p.text(format!("{left}"), s.x + r + 5.0, s.y + 9.0, 11.0, if left == 0 { hex("#ff6b55") } else { cream }, Align::Left);
    }
}
