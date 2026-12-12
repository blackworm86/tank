//! The view's turns (the director, 2026-12-12): Q and E a quarter, the middle button held a free turn that grows with
//! the drag's speed, and both in the tactical pause too.

use std::{path::PathBuf, time::Duration};

use bevy::{
    input::mouse::{AccumulatedMouseMotion, AccumulatedMouseScroll},
    prelude::*,
};
use rustline::{
    config::GameConfig,
    presentation::camera::{RtsCamera, rts_control},
};

fn shipped_config() -> GameConfig {
    GameConfig::load(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("config/game.toml")).expect("config/game.toml loads")
}

/// An app with only the camera's control, its game clock paused (the tactical pause).
fn paused_app() -> App {
    let mut app = App::new();
    let mut vt = Time::<Virtual>::default();
    vt.pause();
    app.insert_resource(shipped_config())
        .insert_resource(vt)
        .init_resource::<Time<Real>>()
        .init_resource::<ButtonInput<KeyCode>>()
        .init_resource::<ButtonInput<MouseButton>>()
        .init_resource::<AccumulatedMouseMotion>()
        .init_resource::<AccumulatedMouseScroll>()
        .add_systems(Update, rts_control);
    app.world_mut().spawn(RtsCamera { focus: Vec2::splat(50.0), focus_y: 0.0, yaw: 0.0, yaw_target: 0.0, dist: 80.0 });
    app
}

fn yaw(app: &mut App) -> f32 {
    app.world_mut().query::<&RtsCamera>().single(app.world()).expect("one rig").yaw
}

/// A frame of `dt` real seconds.
fn frame(app: &mut App, dt: f32) {
    app.world_mut().resource_mut::<Time<Real>>().update_with_duration(Duration::from_secs_f32(dt));
    app.update();
}

#[test]
fn q_turns_the_view_a_quarter_in_the_tactical_pause() {
    // Arrange
    let mut app = paused_app();
    // Act: Q, then a second of real time with the game clock stopped
    app.world_mut().resource_mut::<ButtonInput<KeyCode>>().press(KeyCode::KeyQ);
    frame(&mut app, 1.0 / 60.0);
    app.world_mut().resource_mut::<ButtonInput<KeyCode>>().clear();
    for _ in 0..60 {
        frame(&mut app, 1.0 / 60.0);
    }
    // Assert
    assert!((yaw(&mut app).to_degrees() + 90.0).abs() < 1.0, "yaw {:.1} degrees", yaw(&mut app).to_degrees());
}

#[test]
fn the_middle_button_turns_freely_and_faster_with_a_faster_drag_in_the_pause() {
    // Arrange
    let mut app = paused_app();
    app.world_mut().resource_mut::<ButtonInput<MouseButton>>().press(MouseButton::Middle);
    // Act: two slow frames of 10 px
    for _ in 0..2 {
        app.world_mut().resource_mut::<AccumulatedMouseMotion>().delta = Vec2::new(10.0, 0.0);
        frame(&mut app, 1.0 / 60.0);
    }
    let slow = yaw(&mut app);
    // one fast frame of the same 20 px
    app.world_mut().resource_mut::<AccumulatedMouseMotion>().delta = Vec2::new(20.0, 0.0);
    frame(&mut app, 1.0 / 60.0);
    let fast = yaw(&mut app) - slow;
    // without the button the mouse turns nothing
    app.world_mut().resource_mut::<ButtonInput<MouseButton>>().release(MouseButton::Middle);
    app.world_mut().resource_mut::<AccumulatedMouseMotion>().delta = Vec2::new(200.0, 0.0);
    let before = yaw(&mut app);
    frame(&mut app, 1.0 / 60.0);
    // Assert
    assert!(slow > 0.0, "the slow drag turned the view");
    assert!(fast > slow * 1.2, "the fast drag turns more for the same pixels: {fast} against {slow}");
    assert!(slow.to_degrees() < 5.0, "a small drag turns finely: {:.2} degrees", slow.to_degrees());
    assert_eq!(yaw(&mut app), before, "no button, no turn");
}
