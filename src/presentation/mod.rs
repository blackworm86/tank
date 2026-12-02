//! The presentation layer (presentazione): the window, the voxel world's view, the RTS camera, the tank on screen with
//! the gunner's sight, the measurement overlay and the screenshot run.

pub mod camera;
pub mod debris_view;
pub mod hud;
pub mod pieces_view;
pub mod squad_view;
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
    systems::{
        ShotStats,
        destruction::{self, Before, Destruction},
        gunnery::Gun,
        tank::Tank,
    },
    world::{VoxelMap, WorldSet, storeys::Crush},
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
                    pieces_view::draw_pieces,
                    voxel_render::queue_voxel_uploads,
                    (camera::rts_control, camera::follow_tank, camera::rts_apply).chain(),
                )
                    .run_if(resource_exists::<VoxelMap>),
            )
            .init_resource::<squad_view::CommandView>()
            .add_systems(Startup, squad_view::spawn_pause_frame)
            .add_systems(Update, (squad_view::toggle_pause, squad_view::pause_pan, squad_view::show_pause_frame))
            .add_systems(
                Update,
                (squad_view::squad_input, squad_view::draw_soldiers, squad_view::draw_squad_gizmos)
                    .run_if(resource_exists::<crate::systems::infantry::Infantry>),
            )
            .add_systems(Last, squad_view::drive_squad_run)
            .add_systems(Startup, hud::spawn_hud)
            .add_systems(Update, debris_view::draw_debris)
            .add_systems(Update, (hud::update_hud, hud::draw_battle, hud::end_of_mission))
            .add_systems(Last, hud::drive_mission_run)
            .add_systems(Update, update_overlay)
            .add_systems(Last, (drive_shot_run, report_shots, drive_collapse_run));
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
    destruction: Option<Res<Destruction>>,
    tanks: Query<(&Tank, &Gun)>,
    mut q: Query<&mut Text, With<OverlayText>>,
) {
    let Ok(mut text) = q.single_mut() else { return };
    let fps = smoothed(&diagnostics, &FrameTimeDiagnosticsPlugin::FPS);
    let ms = smoothed(&diagnostics, &FrameTimeDiagnosticsPlugin::FRAME_TIME);
    let t = &mut text.0;
    t.clear();
    let _ = writeln!(t, "Rustline Commander, P5 fetta verticale");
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
    if let Some(d) = destruction.as_deref()
        && d.stats.creaks + d.stats.births > 0
    {
        let s = &d.stats;
        let _ = write!(
            t,
            "\ncrolli: {} pezzi vivi ({} svegli), {} nati, {} rotture, {} pose, {} voxel di macerie; fisica {:.2} ms",
            d.phys.pieces.len(),
            d.last_step.awake,
            s.births,
            s.breaks,
            s.set_downs,
            s.poured,
            d.last_step.step_ms
        );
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
        RunMode::Collapse { .. } | RunMode::Squad { .. } | RunMode::Mission { .. } => return,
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

/// Where the collapse run is.
#[derive(Default)]
struct CollapseRun {
    /// 0 waiting, 1 shot before taken, 2 cut, 3 fall shot taken, 4 over (waiting to exit).
    phase: u8,
    cut_t: f32,
    quiet: f32,
    before: Option<(Before, usize)>,
    exit_at: u32,
    pass: bool,
}

/// The collapse run (`--collapse <folder>`, P3): the camera on the test row, a screenshot, the cuts, a screenshot of the
/// fall, and once nothing moves (or at the timeout) a last screenshot, the checks of S4-SOLVER.md section 11 and the
/// frame numbers; it exits with an error when a check fails.
#[allow(clippy::too_many_arguments)]
fn drive_collapse_run(
    mode: Res<RunMode>,
    cfg: Res<GameConfig>,
    time: Res<Time>,
    frames: Res<FrameCount>,
    stats: Res<FrameStats>,
    map: Option<ResMut<VoxelMap>>,
    d: Option<Res<Destruction>>,
    mut rigs: Query<&mut camera::RtsCamera>,
    mut commands: Commands,
    mut exit: MessageWriter<AppExit>,
    mut st: Local<CollapseRun>,
) {
    let RunMode::Collapse { dir, exit_after, case } = &*mode else { return };
    let (Some(mut map), Some(d)) = (map, d) else { return };
    let r = &cfg.collapse_run;
    let Some(rc) = r.case.iter().find(|c| case.as_ref().is_none_or(|n| &c.name == n)) else { return };
    if let Some(z) = map.zones.iter().find(|z| z.name == r.focus_zone) {
        let vm = map.voxel_m;
        let c = Vec2::new((z.lo[0] + z.hi[0]) as f32, (z.lo[2] + z.hi[2]) as f32) * 0.5 * vm;
        for mut rig in &mut rigs {
            rig.focus = c;
            rig.focus_y = z.base as f32 * vm;
            rig.dist = r.cam_dist_m;
            rig.yaw = r.cam_yaw_deg.to_radians();
            rig.yaw_target = rig.yaw;
        }
    }
    let shot = |commands: &mut Commands, name: &str| {
        let _ = fs::create_dir_all(dir);
        commands.spawn(Screenshot::primary_window()).observe(save_to_disk(dir.join(name)));
    };
    let t = time.elapsed_secs();
    match st.phase {
        0 if t >= r.cut_after_s - 0.5 => {
            shot(&mut commands, &format!("porting-p3-pancake-{}-before.png", rc.name));
            st.phase = 1;
        }
        1 if t >= r.cut_after_s => {
            let names: Vec<&str> = rc.cut.iter().map(|c| c.zone.as_str()).collect();
            let b = destruction::before(&map, &names, 40.0);
            let n: usize = rc.cut.iter().filter_map(|c| destruction::cut(&mut map, c)).sum();
            println!("rustline crolli: caso «{}», {} tagli, {n} voxel tolti", rc.name, rc.cut.len());
            st.before = Some((b, n));
            st.cut_t = t;
            st.phase = 2;
        }
        2 if d.falling.first().and_then(|f| f.t0).is_some_and(|t0| d.now() - t0 >= r.fall_shot_s) || t >= st.cut_t + r.fall_wait_s => {
            shot(&mut commands, &format!("porting-p3-pancake-{}-during.png", rc.name));
            st.phase = 3;
        }
        3 => {
            st.quiet = if d.busy() { 0.0 } else { st.quiet + time.delta_secs() };
            if st.quiet >= r.quiet_s || t - st.cut_t > r.timeout_s {
                shot(&mut commands, &format!("porting-p3-pancake-{}-after.png", rc.name));
                if let Some((b, n)) = &st.before {
                    let c = destruction::checks(&map, &d, b, *n);
                    let s = &d.stats;
                    println!(
                        "rustline crolli: finito {:.1} s dopo i tagli; {} scricchiolii, {} cadute, {} pezzi nati, {} urti ({} lasciati), {} rotture, {} crateri, {} pose ({} forzate, {} prima delle piastrelle), {} minuscoli, {} voxel di macerie, regolatore {} volte; modifiche peggiori {:.2} ms, passo di fisica peggiore {:.2} ms",
                        t - st.cut_t, s.creaks, s.falls, s.births, s.impacts, s.dropped, s.breaks, s.craters, s.set_downs, s.forced, s.held_late,
                        s.tiny, s.poured, s.regulated, s.worst_edit_ms, s.worst_phys_ms
                    );
                    println!("rustline controlli: {}", c.line());
                    let blocks: Vec<String> = d
                        .block_log
                        .iter()
                        .map(|r| {
                            let order: Vec<String> =
                                r.crushed.iter().map(|c| format!("{}{}", c.1, if c.2 == Crush::Down { "v" } else { "^" })).collect();
                            format!(
                                "{} cede al piano {}, {} piani schiacciati [{}] in {:.2} s, fine {:?}, inclinazione {:.1} gradi, cima spostata {:.1} m, cima da {:.1} a {:.1} m, gonna {} e cumulo {} voxel, {} schegge",
                                d.col.zones.list[r.zone].zone.name,
                                r.fail,
                                r.crushed.len(),
                                order.join(" "),
                                r.t1 - r.t0,
                                r.end,
                                r.theta_deg,
                                r.drift_m,
                                r.top0,
                                r.top1,
                                r.skirt,
                                r.heap,
                                r.spalls
                            )
                        })
                        .collect();
                    println!("rustline piani: {}", if blocks.is_empty() { "nessun blocco".into() } else { blocks.join("; ") });
                    let f = destruction::fall_checks(&map, &d, b, rc, r, &r.focus_zone);
                    match &f {
                        Some(f) => println!("rustline caduta («{}»): {}", rc.name, f.line()),
                        None => println!("rustline caduta («{}»): la zona {} non c'è", rc.name, r.focus_zone),
                    }
                    st.pass = c.pass() && f.is_some_and(|f| f.pass());
                }
                println!("{}", summary_line("collapse", &stats.summary(), cfg.measure.budget_ms));
                st.exit_at = frames.0 + exit_after;
                st.phase = 4;
            }
        }
        4 if frames.0 >= st.exit_at => {
            exit.write(if st.pass { AppExit::Success } else { AppExit::error() });
        }
        _ => {}
    }
}
