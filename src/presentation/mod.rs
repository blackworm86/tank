//! The presentation layer (presentazione): the window, the voxel world's view, the RTS camera, the tank on screen with
//! the gunner's sight, the measurement overlay and the screenshot run.

pub mod camera;
pub mod tank_view;
pub mod voxel_render;

use std::{fmt::Write as _, fs};

use bevy::{
    diagnostic::{DiagnosticPath, DiagnosticsStore, FrameCount, FrameTimeDiagnosticsPlugin},
    pbr::MaterialPlugin,
    prelude::*,
    render::{Render, RenderApp, RenderSystems},
    render::view::screenshot::{Screenshot, save_to_disk},
    text::FontSize,
    window::{PresentMode, WindowResolution},
};

use crate::{
    config::{GameConfig, WindowCfg},
    core::{FrameStats, GameSeed, RunMode, summary_line},
    systems::{ShotStats, gunnery::Gun, tank::Tank},
    world::{VoxelMap, WorldSet},
};
use tank_view::SightOnTop;
use voxel_render::UploadQueue;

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

/// The voxel world's view, the camera, the overlay with fps and ms per frame, and the screenshot run. Needs the render
/// plugins (`DefaultPlugins`), [`crate::core::CorePlugin`] and [`crate::world::WorldPlugin`].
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
        let uploads = UploadQueue::default();
        app.add_plugins(MaterialPlugin::<voxel_render::VoxelMaterial>::default())
            .init_gizmo_group::<SightOnTop>()
            .insert_resource(uploads.clone())
            .add_systems(
                Startup,
                (voxel_render::spawn_world_view.after(WorldSet::Generate), spawn_overlay, tank_view::configure_gizmos),
            )
            // The controls go in before the fixed steps that read them.
            .add_systems(
                RunFixedMainLoop,
                (tank_view::read_controls, tank_view::script_controls)
                    .in_set(RunFixedMainLoopSystems::BeforeFixedMainLoop)
                    .run_if(resource_exists::<VoxelMap>),
            )
            .add_systems(
                Update,
                (
                    tank_view::spawn_tank_model,
                    tank_view::pose_tank_model,
                    tank_view::show_shells,
                    tank_view::spawn_flashes,
                    tank_view::fade_flashes,
                    tank_view::draw_sight,
                    voxel_render::queue_voxel_uploads,
                    (camera::rts_control, camera::follow_tank, camera::rts_apply).chain(),
                )
                    .run_if(resource_exists::<VoxelMap>),
            )
            .add_systems(Update, update_overlay)
            .add_systems(Last, (drive_shot_run, report_shots));
        if let Some(render) = app.get_sub_app_mut(RenderApp) {
            render
                .insert_resource(uploads)
                .add_systems(Render, voxel_render::upload_voxels.in_set(RenderSystems::PrepareResources));
        }
    }
}

/// Marks the overlay's text.
#[derive(Component)]
struct OverlayText;

fn spawn_overlay(mut commands: Commands, cfg: Res<GameConfig>) {
    let c = cfg.overlay.color;
    commands.spawn((
        Text::new(""),
        TextFont { font_size: FontSize::Px(cfg.overlay.font_size), ..default() },
        TextColor(Color::srgb(c[0], c[1], c[2])),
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
    map: Option<Res<VoxelMap>>,
    shots: Res<ShotStats>,
    tanks: Query<(&Tank, &Gun)>,
    mut q: Query<&mut Text, With<OverlayText>>,
) {
    let Ok(mut text) = q.single_mut() else { return };
    let fps = smoothed(&diagnostics, &FrameTimeDiagnosticsPlugin::FPS);
    let ms = smoothed(&diagnostics, &FrameTimeDiagnosticsPlugin::FRAME_TIME);
    let t = &mut text.0;
    t.clear();
    let _ = writeln!(t, "Rustline Commander, P2 carro");
    let _ = writeln!(t, "{fps:.0} fps   {ms:.2} ms per frame");
    if stats.warming_up() {
        let _ = writeln!(t, "riscaldamento...");
    } else {
        let (worst, p99, n) = (stats.recent_worst(), stats.recent_p99(), stats.recent_len());
        let _ = writeln!(t, "ultimi {n} frame: peggiore {worst:.2} ms, p99 {p99:.2} ms (budget {} ms)", cfg.measure.budget_ms);
    }
    match map {
        Some(m) => {
            let _ = write!(t, "seme {}, mappa {:.0} m, generata in {:.0} ms", seed.0, m.side_m(), m.gen_ms);
        }
        None => {
            let _ = write!(t, "seme {}", seed.0);
        }
    }
    if let Ok((tank, gun)) = tanks.single() {
        let _ = write!(t, "\ncarro {:.0} km/h", tank.speed.abs() * 3.6);
        let def = &cfg.shell[gun.loaded];
        let _ = write!(t, "   colpo {} ({})", def.id, def.name);
        for (s, n) in cfg.shell.iter().zip(&gun.ammo) {
            let _ = write!(t, "  {} {n}", s.id);
        }
        if gun.reload > 0.0 {
            let _ = write!(t, "   ricarica {:.1} s", gun.reload);
        } else {
            let _ = write!(t, "   pronto");
        }
        if shots.blasts > 0 {
            let _ = write!(
                t,
                // The overlay's font has no accented letters: plain words only.
                "\n{} colpi a segno, {} voxel tolti, modifica massima {:.2} ms",
                shots.blasts, shots.voxels_gone, shots.worst_edit_ms
            );
        }
    }
    let _ = write!(t, "\nWASD guida, Bloc Maiusc passo/veloce, mouse mira, clic spara, Tab colpo, Q/E ruota, rotella zoom");
}

/// The smoothed value of a diagnostic, 0 before it has one.
fn smoothed(d: &DiagnosticsStore, path: &DiagnosticPath) -> f64 {
    d.get(path).and_then(|v| v.smoothed()).unwrap_or(0.0)
}

/// The automatic runs end with a line on the shots: rounds that burst, voxels dug, the slowest edit (main thread) and
/// the slowest GPU write of changed cells (render thread).
fn report_shots(
    mode: Res<RunMode>,
    frames: Res<FrameCount>,
    shots: Res<ShotStats>,
    uploads: Res<UploadQueue>,
    mut done: Local<bool>,
) {
    let last = match &*mode {
        RunMode::Play => return,
        RunMode::Smoke { frames } => *frames,
        RunMode::Shot { at, .. } => *at,
    };
    // Once, on the run's last frame (the frame counter may tick before or after this system in Last).
    if frames.0 >= last && !*done {
        *done = true;
        let u = uploads.lock();
        println!(
            "rustline colpi: {} a segno, {} voxel tolti, modifica massima {:.2} ms, {} mattoni alla GPU, scrittura massima {:.2} ms",
            shots.blasts, shots.voxels_gone, shots.worst_edit_ms, u.bricks_written, u.worst_ms
        );
    }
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
