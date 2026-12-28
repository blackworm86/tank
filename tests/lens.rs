//! The gunner's periscope (the director, 2026-12-28: «un cerchio che mostra ingrandito di 3 volte il mondo di gioco
//! attorno al cursore»; «il tasto centrale del mouse tenuto premuto ruota ancora la visuale; assicurati che le due
//! funzioni non interferiscano»; design/tasti.md): a tap of the middle button and a turn of the view are never taken for
//! each other, the view is still in a tap, and the lens's middle is the point under the cursor. Without a window.

use std::{path::PathBuf, time::Duration};

use bevy::{
    camera::{CameraProjection, PerspectiveProjection},
    input::{
        ButtonState,
        mouse::{AccumulatedMouseMotion, AccumulatedMouseScroll, MouseButtonInput, MouseMotion},
    },
    prelude::*,
    window::{CursorMoved, WindowEvent, WindowFocused},
};
use rustline::{
    config::GameConfig,
    presentation::{
        camera::{RtsCamera, rts_control},
        lens::{Lens, LensView, MouseStep, TapOrTurn, corner, grid_shift},
    },
};

fn shipped() -> GameConfig {
    GameConfig::load(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("config/game.toml")).expect("config/game.toml loads")
}

/// What a hand does with the middle button: down at `down`, drawn `px` pixels sideways, up after `hold` seconds.
#[derive(Clone, Copy, Debug)]
struct Hand {
    down: f32,
    hold: f32,
    px: f32,
}

/// The camera's control alone, fed with the window's events as winit gives them.
struct Rig {
    app: App,
    window: Entity,
}

impl Rig {
    fn new() -> Self {
        let mut app = App::new();
        app.insert_resource(shipped())
            .init_resource::<Time<Real>>()
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<ButtonInput<MouseButton>>()
            .init_resource::<AccumulatedMouseMotion>()
            .init_resource::<AccumulatedMouseScroll>()
            .init_resource::<Lens>()
            .add_message::<WindowEvent>()
            .add_systems(Update, rts_control);
        app.world_mut().spawn(RtsCamera { focus: Vec2::splat(50.0), focus_y: 0.0, yaw: 0.0, yaw_target: 0.0, dist: 80.0 });
        let window = app.world_mut().spawn_empty().id();
        Self { app, window }
    }

    fn send(&mut self, e: impl Into<WindowEvent>) {
        self.app.world_mut().write_message(e.into());
    }

    fn button(&mut self, state: ButtonState) {
        let window = self.window;
        self.send(MouseButtonInput { button: MouseButton::Middle, state, window });
        let mut b = self.app.world_mut().resource_mut::<ButtonInput<MouseButton>>();
        if state == ButtonState::Pressed { b.press(MouseButton::Middle) } else { b.release(MouseButton::Middle) }
    }

    fn cursor(&mut self, x: f32) {
        let window = self.window;
        self.send(CursorMoved { window, position: Vec2::new(x, 300.0), delta: None });
    }

    fn frame(&mut self, dt: f32) {
        self.app.world_mut().resource_mut::<Time<Real>>().update_with_duration(Duration::from_secs_f32(dt));
        self.app.update();
        self.app.world_mut().resource_mut::<ButtonInput<MouseButton>>().clear();
    }

    /// The hand's gesture at frames of `dt` seconds: taps told, degrees turned. After it lets go the hand moves on.
    fn play(&mut self, h: Hand, dt: f32) -> (u32, f32) {
        let (taps, yaw) = self.told();
        self.cursor(600.0);
        let steps = h.px.abs().ceil() as usize;
        let mut todo: Vec<(f32, i32)> = vec![(h.down, -1)];
        todo.extend((1..=steps).map(|k| (h.down + h.hold * k as f32 / (steps + 1) as f32, k as i32)));
        todo.extend([(h.down + h.hold, -2), (h.down + h.hold + 0.002, -3)]);
        let mut t = 0.0;
        while !todo.is_empty() {
            t += dt;
            let due = todo.iter().take_while(|(at, _)| *at <= t).count();
            for (_, k) in todo.drain(..due).collect::<Vec<_>>() {
                match k {
                    -1 => self.button(ButtonState::Pressed),
                    -2 => self.button(ButtonState::Released),
                    -3 => {
                        self.send(MouseMotion { delta: Vec2::new(50.0, 0.0) });
                        self.cursor(650.0 + h.px);
                    }
                    k => {
                        self.send(MouseMotion { delta: Vec2::new(h.px / steps as f32, 0.0) });
                        self.cursor(600.0 + h.px * k as f32 / steps as f32);
                    }
                }
            }
            self.frame(dt);
        }
        self.frame(dt);
        let (taps1, yaw1) = self.told();
        (taps1 - taps, (yaw1 - yaw).to_degrees())
    }

    fn told(&mut self) -> (u32, f32) {
        let yaw = self.app.world_mut().query::<&RtsCamera>().single(self.app.world()).expect("one rig").yaw;
        (self.app.world().resource::<Lens>().taps, yaw)
    }
}

/// Frames a second: the game's, an old PC's, a few.
const PACES: [f32; 4] = [144.0, 60.0, 20.0, 8.0];
/// Where in the frame the button goes down, seconds.
const DOWNS: [f32; 4] = [0.0, 0.003, 0.03, 0.09];

#[test]
fn a_tap_asks_for_the_lens_once_and_leaves_the_view_still_at_any_pace() {
    let mut r = Rig::new();
    for fps in PACES {
        for down in DOWNS {
            for hold in [0.004, 0.03, 0.08, 0.15, 0.2] {
                for px in [0.0, 2.0, 5.0] {
                    let h = Hand { down, hold, px };
                    assert_eq!(r.play(h, 1.0 / fps), (1, 0.0), "{h:?} at {fps} frames a second");
                }
            }
        }
    }
}

#[test]
fn a_drag_turns_the_view_and_never_asks_for_the_lens_however_short() {
    let mut r = Rig::new();
    for fps in PACES {
        for down in DOWNS {
            for hold in [0.01, 0.05, 0.12, 0.3, 0.9] {
                for px in [9.0, -14.0, 60.0, -200.0] {
                    let h = Hand { down, hold, px };
                    let (taps, turned) = r.play(h, 1.0 / fps);
                    assert_eq!(taps, 0, "{h:?} at {fps} frames a second");
                    assert!(turned * px > 0.0, "{h:?} at {fps} frames a second turned {turned} degrees");
                }
            }
        }
    }
}

/// A frame may last half a second on a loaded machine, and the release is known only by its frame: the time that frame
/// took is not the hand's (seen 2026-12-28: one tap of 40 lost while other programs were compiling).
#[test]
fn a_tap_let_go_in_a_very_long_frame_is_still_a_tap() {
    use MouseStep::{Down, Up};
    let c = shipped().lens;
    for frames in [&[0.016, 0.7][..], &[0.125, 0.125, 0.3], &[0.5, 0.5], &[0.016, 0.2, 0.4]] {
        let mut t = TapOrTurn::default();
        let last = frames.len() - 1;
        let taps: u32 = frames.iter().enumerate().map(|(k, dt)| t.frame(&c, *dt, if k == 0 { &[Down] } else if k == last { &[Up] } else { &[] }, false, false).taps).sum();
        assert_eq!(taps, 1, "{frames:?}");
    }
    // down for longer than a tap before the frame it is let go in: held, whatever the frames
    for frames in [&[0.016, 0.3, 0.016][..], &[0.125, 0.125, 0.125, 0.125], &[0.5, 0.5, 0.5]] {
        let mut t = TapOrTurn::default();
        let last = frames.len() - 1;
        let taps: u32 = frames.iter().enumerate().map(|(k, dt)| t.frame(&c, *dt, if k == 0 { &[Down] } else if k == last { &[Up] } else { &[] }, false, false).taps).sum();
        assert_eq!(taps, 0, "{frames:?}");
    }
}

#[test]
fn a_still_hold_is_no_tap() {
    let mut r = Rig::new();
    for (fps, hold) in [(144.0, 0.27), (60.0, 0.3), (20.0, 0.4), (8.0, 0.6)] {
        for down in DOWNS {
            let h = Hand { down, hold, px: 0.0 };
            assert_eq!(r.play(h, 1.0 / fps), (0, 0.0), "{h:?} at {fps} frames a second");
        }
    }
}

#[test]
fn the_turn_starts_from_the_threshold_without_a_jerk() {
    // Arrange: 60 frames a second, a pixel a frame
    let mut r = Rig::new();
    let c = shipped();
    r.cursor(600.0);
    r.frame(1.0 / 60.0);
    r.button(ButtonState::Pressed);
    r.frame(1.0 / 60.0);
    // Act
    let (mut last, mut most, mut first) = (r.told().1, 0.0f32, None);
    for k in 1..=30 {
        r.send(MouseMotion { delta: Vec2::X });
        r.cursor(600.0 + k as f32);
        r.frame(1.0 / 60.0);
        let yaw = r.told().1;
        if yaw != last && first.is_none() {
            first = Some(k);
        }
        most = most.max((yaw - last).to_degrees());
        last = yaw;
    }
    // Assert: nothing before 6 px, then never more than a pixel's turn in a frame
    let one = c.camera.drag_deg_px * (1.0 + 1.0 / c.camera.drag_boost_px);
    assert!(first.is_some_and(|k| k as f32 >= c.lens.tap_px), "turned from pixel {first:?}");
    assert!(most <= one + 1e-3, "{most} degrees in a frame, {one} a pixel");
}

#[test]
fn a_press_the_window_loses_the_focus_in_is_no_tap() {
    let mut r = Rig::new();
    r.button(ButtonState::Pressed);
    r.frame(1.0 / 60.0);
    let window = r.window;
    r.send(WindowFocused { window, focused: false });
    r.frame(1.0 / 60.0);
    r.button(ButtonState::Released);
    r.frame(1.0 / 60.0);
    assert_eq!(r.told().0, 0);
}

/// Where a view-space direction falls on a picture `size` wide, pixels, y down.
fn on_picture(clip: Mat4, p: Vec3, size: Vec2) -> Vec2 {
    let n = clip.project_point3(p);
    Vec2::new((n.x + 1.0) * 0.5, (1.0 - n.y) * 0.5) * size
}

#[test]
fn the_lens_shows_the_game_view_three_times_larger_round_the_cursor() {
    let c = shipped().lens;
    for (view, share) in [(Vec2::new(1280.0, 720.0), 1.0), (Vec2::new(1920.0, 1080.0), 1.0), (Vec2::new(640.0, 360.0), 0.5)] {
        // Arrange: the game's camera and the lens's piece of its view
        let game = PerspectiveProjection { fov: 32f32.to_radians(), aspect_ratio: view.x / view.y, ..default() };
        let side = (c.diameter_px * share).round() as u32;
        for at in [view * 0.5, view * Vec2::new(0.2, 0.7), view * Vec2::new(0.99, 0.02)] {
            let at = at.round();
            let k = corner(at, c.zoom, side);
            let half = side as f32 / 2.0;
            let lens = LensView { fov: game.fov, aspect: game.aspect_ratio, near: game.near, far: game.far, mid: (k + half) / (view * c.zoom), half: Vec2::splat(half) / (view * c.zoom) };
            // Act: points of the world at the cursor and 10 pixels off it, near and far
            for off in [Vec2::ZERO, Vec2::new(10.0, 0.0), Vec2::new(-7.0, 4.0)] {
                for d in [20.0, 84.0, 300.0] {
                    let n = (at + off) / view * 2.0 - 1.0;
                    let top = (game.fov * 0.5).tan();
                    let p = Vec3::new(n.x * top * game.aspect_ratio, -n.y * top, -1.0) * d;
                    assert!((on_picture(game.get_clip_from_view(), p, view) - (at + off)).length() < 0.02);
                    let got = on_picture(lens.get_clip_from_view(), p, Vec2::splat(side as f32));
                    // Assert: from the middle, three times as far; half a pixel for the picture's whole pixels
                    assert!((got - half - off * c.zoom).abs().max_element() <= 0.52, "{at} {off}: {got} on {side}");
                    // the depth is the game camera's: what hides a man outside hides him inside
                    let (a, b) = (game.get_clip_from_view().project_point3(p).z, lens.get_clip_from_view().project_point3(p).z);
                    assert!((a - b).abs() < 1e-6);
                }
            }
        }
    }
}

#[test]
fn the_lens_blocks_stay_on_the_ground_as_it_moves() {
    let (zoom, side, n) = (3.0, 150, 5.0);
    // a spot of the ground at the game view's pixel 400, 300: its place in its block, the lens over it from many sides
    let spot = Vec2::new(400.0, 300.0);
    let place = |at: Vec2, pan: Vec2| {
        let k = corner(at, zoom, side);
        // the camera panned: the spot moved on the view and the game's grid with it (pixel_units.rs grid_offset)
        let on = (spot + pan) * zoom - k;
        let s = on + grid_shift(k, -pan, zoom, n);
        Vec2::new(s.x.rem_euclid(n), s.y.rem_euclid(n))
    };
    let first = place(spot, Vec2::ZERO);
    for at in [Vec2::new(401.0, 300.0), Vec2::new(390.0, 312.0), Vec2::new(377.0, 299.0)] {
        for pan in [Vec2::ZERO, Vec2::new(1.0, 0.0), Vec2::new(-4.0, 3.0)] {
            assert_eq!(place(at, pan), first, "the lens at {at}, panned {pan}");
        }
    }
}

/// The lens's camera is a `Camera3d` too: a system that takes the game's by that name finds two and stops working while
/// the lens is on. The game's is the one with the rig, `With<RtsCamera>`.
#[test]
fn no_system_takes_the_game_camera_by_camera3d() {
    fn look(dir: &std::path::Path, bad: &mut Vec<String>) {
        for e in std::fs::read_dir(dir).expect("src is there").flatten() {
            let p = e.path();
            if p.is_dir() {
                look(&p, bad);
            } else if p.extension().is_some_and(|x| x == "rs") && !p.ends_with("visore.rs") {
                let s = std::fs::read_to_string(&p).expect("a source file");
                bad.extend(s.lines().enumerate().filter(|(_, l)| l.contains("With<Camera3d>") && !l.trim_start().starts_with("//")).map(|(i, _)| format!("{}:{}", p.display(), i + 1)));
            }
        }
    }
    let mut bad = Vec::new();
    look(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src"), &mut bad);
    assert!(bad.is_empty(), "With<RtsCamera> instead: {bad:#?}");
}
