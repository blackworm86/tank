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
        app.add_systems(Update, draw_right_sight.after(super::paint::begin_paint).before(super::lens::place_lens).run_if(resource_exists::<Paint>));
    }
}

/// The ring of the right arm: on the point its round meets, `cross_gap_px` across and a half, cream when loaded, its
/// reload in amber round it; D beside it, and its rounds left.
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_right_sight(
    mut paint: ResMut<Paint>,
    screen: Res<Screen>,
    cfg: Res<GameConfig>,
    vt: Res<Time<Virtual>>,
    arms: Option<Res<MechArms>>,
    mission: Option<Res<Mission>>,
    state: Option<Res<State<GameState>>>,
    cams: Query<(&Camera, &GlobalTransform), With<super::camera::RtsCamera>>,
    (actives, card): (Option<Res<crate::systems::active::Actives>>, Option<Res<super::expanded_card::Expanded>>),
) {
    // an ability waiting for its point: the arrow and its preview (aim_preview.rs)
    if super::aim_preview::picking(actives.as_deref(), card.as_deref()) {
        return;
    }
    let Some(arms) = arms.filter(|a| a.rules.is_some()) else { return };
    if *screen != Screen::Play || !super::reticle::on_field(state.as_deref()) || mission.is_some_and(|m| m.outcome != Outcome::Playing) {
        return;
    }
    if vt.is_paused() || paint.over_ui() || arms.jump.is_some() {
        return;
    }
    let Some((cam, gt)) = cams.iter().next() else { return };
    let p = &mut *paint;
    let scale = p.scale;
    right_sight(p, &|w| to_screen(cam, gt, w, scale), &cfg, &arms);
}

/// The right arm's sight on `p`, its point through `proj` (as [`super::reticle::SightScene::draw`] for the tank's).
pub fn right_sight(p: &mut Paint, proj: &dyn Fn(Vec3) -> Option<Vec2>, cfg: &GameConfig, arms: &MechArms) {
    let Some(gun) = arms.gun.as_ref() else { return };
    let Some(at) = arms.sight.surface.as_ref().map(|s| s.c).or(arms.sight.aim.as_ref().map(|a| a.p)) else { return };
    let Some(s) = proj(at) else { return };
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
    // a heavy weapon on the right arm says its state on the tank's bar, as the left arm's (hud.rs `heavy_row`): by the
    // ring only what serves while aiming, the rockets marked while Shift marks the salvo (the coordinator, 2026-12-24)
    if arms.kind.is_some() {
        if arms.kind == Some("salvo") && arms.heavy.shift && !arms.heavy.marks.is_empty() {
            p.text(format!("{}", arms.heavy.marks.len()), s.x + r + 5.0, s.y + 9.0, 11.0, hex("#ffe08a"), Align::Left);
        }
        return;
    }
    if !gun.ammo.is_empty() {
        p.text(format!("{left}"), s.x + r + 5.0, s.y + 9.0, 11.0, if left == 0 { hex("#ff6b55") } else { cream }, Align::Left);
    }
}

// rats5: right salvo input
/// Each frame, after the controls: with a rocket salvo on the right arm, Shift held is its marking, each right click
/// a mark at the point under the mouse; the click is the right arm's, so the left arm's salvo does not take it as its
/// «take the last back» (heavy_view.rs `salvo_input`), and its marks are never the left arm's.
pub(super) fn right_salvo_input(
    keys: Res<ButtonInput<KeyCode>>,
    mut buttons: ResMut<ButtonInput<MouseButton>>,
    paint: Res<Paint>,
    vt: Res<Time<Virtual>>,
    controls: Res<crate::systems::PlayerControls>,
    arms: Option<ResMut<MechArms>>,
) {
    let Some(mut arms) = arms.filter(|a| a.kind == Some("salvo")) else { return };
    let shift = keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]) && !vt.is_paused();
    let auto = arms.heavy.auto_shift;
    arms.heavy.shift = shift || auto;
    if shift
        && buttons.just_pressed(MouseButton::Right)
        && !paint.over_ui()
        && let Some(m) = controls.mouse
    {
        arms.heavy.clicks.push(m);
        buttons.clear_just_pressed(MouseButton::Right);
    }
}
// rats5: right salvo input end
