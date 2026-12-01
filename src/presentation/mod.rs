//! The presentation layer (presentazione): the window, the view, the measurement overlay and the screenshot run.
//!
//! In P0 the view is a placeholder scene (`[test_scene]` in config/game.toml); P1 replaces it with the voxel world.

use std::{fmt::Write as _, fs};

use bevy::{
    diagnostic::{DiagnosticPath, DiagnosticsStore, FrameCount, FrameTimeDiagnosticsPlugin},
    prelude::*,
    render::view::screenshot::{Screenshot, save_to_disk},
    text::FontSize,
    window::{PresentMode, WindowResolution},
};

use crate::{
    config::{GameConfig, WindowCfg},
    core::{FrameStats, GameSeed, RunMode, summary_line},
};

/// The window the game opens, from `[window]` of the values file.
///
/// ```
/// use rustline::config::WindowCfg;
/// let w = WindowCfg { title: "t".into(), width: 1280, height: 720, vsync: true };
/// let plugin = rustline::presentation::window_plugin(&w);
/// assert_eq!(plugin.primary_window.unwrap().resolution.physical_width(), 1280);
/// ```
pub fn window_plugin(w: &WindowCfg) -> WindowPlugin {
    WindowPlugin {
        primary_window: Some(Window {
            title: w.title.clone(),
            resolution: WindowResolution::new(w.width, w.height),
            present_mode: if w.vsync { PresentMode::AutoVsync } else { PresentMode::AutoNoVsync },
            ..default()
        }),
        ..default()
    }
}

/// The view, the overlay with fps and ms per frame, and the screenshot run. Needs the render plugins
/// (`DefaultPlugins`) and [`crate::core::CorePlugin`].
///
/// ```no_run
/// let mut app = bevy::prelude::App::new();
/// app.add_plugins((bevy::prelude::DefaultPlugins, rustline::presentation::PresentationPlugin));
/// ```
pub struct PresentationPlugin;

impl Plugin for PresentationPlugin {
    fn build(&self, app: &mut App) {
        if !app.is_plugin_added::<FrameTimeDiagnosticsPlugin>() {
            app.add_plugins(FrameTimeDiagnosticsPlugin::default());
        }
        app.add_systems(Startup, (spawn_test_scene, spawn_overlay))
            .add_systems(Update, update_overlay)
            .add_systems(Last, drive_shot_run);
    }
}

/// Marks the overlay's text.
#[derive(Component)]
struct OverlayText;

fn rgb(c: [f32; 3]) -> Color {
    Color::srgb(c[0], c[1], c[2])
}

fn spawn_test_scene(
    mut commands: Commands,
    cfg: Res<GameConfig>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let s = &cfg.test_scene;
    commands.insert_resource(ClearColor(rgb(s.sky_color)));
    commands.spawn((
        Camera3d::default(),
        Transform::from_translation(Vec3::from_array(s.camera_position))
            .looking_at(Vec3::from_array(s.camera_look_at), Vec3::Y),
    ));
    commands.spawn((
        DirectionalLight { illuminance: s.sun_lux, shadow_maps_enabled: true, ..default() },
        Transform::default().looking_to(Vec3::from_array(s.sun_direction), Vec3::Y),
    ));
    commands.spawn((
        Mesh3d(meshes.add(Plane3d::default().mesh().size(s.ground_size_m, s.ground_size_m))),
        MeshMaterial3d(materials.add(rgb(s.ground_color))),
    ));
    let m = s.marker_size_m;
    commands.spawn((
        Mesh3d(meshes.add(Cuboid::new(m, m, m))),
        MeshMaterial3d(materials.add(rgb(s.marker_color))),
        Transform::from_xyz(0.0, m * 0.5, 0.0),
    ));
}

fn spawn_overlay(mut commands: Commands, cfg: Res<GameConfig>) {
    commands.spawn((
        Text::new(""),
        TextFont { font_size: FontSize::Px(cfg.overlay.font_size), ..default() },
        TextColor(rgb(cfg.overlay.color)),
        Node { position_type: PositionType::Absolute, top: Val::Px(10.0), left: Val::Px(12.0), ..default() },
        OverlayText,
    ));
}

/// Rewrites the overlay in place: the text's buffer is reused, no allocation per frame.
fn update_overlay(
    diagnostics: Res<DiagnosticsStore>,
    mut stats: ResMut<FrameStats>,
    cfg: Res<GameConfig>,
    seed: Res<GameSeed>,
    mut q: Query<&mut Text, With<OverlayText>>,
) {
    let Ok(mut text) = q.single_mut() else { return };
    let fps = smoothed(&diagnostics, &FrameTimeDiagnosticsPlugin::FPS);
    let ms = smoothed(&diagnostics, &FrameTimeDiagnosticsPlugin::FRAME_TIME);
    let t = &mut text.0;
    t.clear();
    let _ = writeln!(t, "Rustline Commander, P0 impianto");
    let _ = writeln!(t, "{fps:.0} fps   {ms:.2} ms per frame");
    if stats.warming_up() {
        let _ = writeln!(t, "riscaldamento...");
    } else {
        let (worst, p99, n) = (stats.recent_worst(), stats.recent_p99(), stats.recent_len());
        let _ = writeln!(t, "ultimi {n} frame: peggiore {worst:.2} ms, p99 {p99:.2} ms (budget {} ms)", cfg.measure.budget_ms);
    }
    let _ = write!(t, "seme {}", seed.0);
}

/// The smoothed value of a diagnostic, 0 before it has one.
fn smoothed(d: &DiagnosticsStore, path: &DiagnosticPath) -> f64 {
    d.get(path).and_then(|v| v.smoothed()).unwrap_or(0.0)
}

/// The screenshot run: the shot on its frame, then a clean exit once the file is written.
fn drive_shot_run(
    mode: Res<RunMode>,
    frames: Res<FrameCount>,
    stats: Res<FrameStats>,
    cfg: Res<GameConfig>,
    mut commands: Commands,
    mut exit: MessageWriter<AppExit>,
) {
    let RunMode::Shot { path, at, exit_after } = &*mode else { return };
    if frames.0 == *at {
        println!("{}", summary_line("shot", &stats.summary(), cfg.measure.budget_ms));
        if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
            let _ = fs::create_dir_all(dir);
        }
        commands.spawn(Screenshot::primary_window()).observe(save_to_disk(path.clone()));
    }
    if frames.0 >= at.saturating_add(*exit_after) {
        exit.write(AppExit::Success);
    }
}
