//! The presentation layer (presentazione): the window, the voxel world's view, the RTS camera, the tank on screen with
//! the gunner's sight, the measurement overlay and the screenshot run.

pub mod aids;
pub mod aim_run;
pub mod banners_view;
pub mod horde_structures_view;
pub mod bushes_view;
pub mod cards;
pub mod ai_view;
pub mod notice_view;
pub mod view_paint;
pub mod camera;
pub mod debris_view;
pub mod dropped_weapon;
pub mod fx_view;
pub mod hud;
pub mod ui_layout;
pub mod map_view;
pub mod pieces_view;
pub mod squad_view;
pub mod tank_view;
pub mod reticle;
pub mod voxel_render;
pub mod ramps;
pub mod paint;
pub mod interface;
pub mod minimap;
pub mod tankscreen;
pub mod workshop;
pub mod ordermenu;
pub mod heavy_view;
pub mod point_gate;
pub mod aim_preview;
pub mod lens;
pub mod lens_run;
pub mod hull_wreck;
// hoverfx: module
pub mod hover_fx;
// hoverfx: module end
pub mod twin_run;
pub mod vehicle_model;
pub mod mech_leg;
pub mod mech_gait;
pub mod mech_walk;
pub mod mech_film;
pub mod suspension;
pub mod drive_strips;
pub mod rider_view;
pub mod soldier_model;
pub mod trees_view;
pub mod glow;
pub mod plumes;
pub mod plumes_pass;
pub mod pixel_units;
pub mod tracer_view;
pub mod props_view;
pub mod loading_view;
pub mod quality;
pub mod recover;
pub mod transport_view;
pub mod fog_view;
pub mod sound;
pub mod vetrina;
pub mod visore;
pub mod focus_run;
pub mod command_view;
pub mod command_run;
pub mod ramp_run;
pub mod expanded_card;
pub mod card_run;
pub mod recon_run;
pub mod intercept_run;
pub mod arms_run;
pub mod convoy_run;
pub mod v01;
pub mod v03;
pub mod portrait;
pub mod shaders;
pub mod sapper_run;
pub mod siege_run;
pub mod shield_view;
pub mod rats_run;
pub mod rats_field_run;
pub mod turret_view;
pub mod drone_view;
// rats3: mech view
pub mod mech_view;
// rats3: mech view end
pub mod unit_marks;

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
    world::{VoxelMap, storeys::Crush},
};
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
        // The shaders built into the program, before the materials that load them (shaders.rs says why).
        shaders::embed(app);
        if !app.is_plugin_added::<FrameTimeDiagnosticsPlugin>() {
            app.add_plugins(FrameTimeDiagnosticsPlugin::default());
        }
        let uploads = UploadQueue::default();
        app.add_plugins(MaterialPlugin::<voxel_render::VoxelMaterial>::default())
            .insert_resource(uploads.clone())
            .add_systems(Startup, spawn_overlay)
            .add_systems(crate::world::MapReady, (ramps::build_field, voxel_render::spawn_world_view).chain())
            // props, trees and bushes drawn on the ramps as they appear (design: production/qa/evidence/rampe-dolci)
            .add_systems(Update, ramps::sink_new)
            // The controls go in before the fixed steps that read them.
            .add_systems(
                RunFixedMainLoop,
                (tank_view::read_controls, tank_view::script_controls, tank_view::slope_shot, tank_view::tread_demo, tank_view::mine_demo)
                    .chain()
                    .in_set(RunFixedMainLoopSystems::BeforeFixedMainLoop)
                    .run_if(resource_exists::<VoxelMap>),
            )
            .add_systems(
                Update,
                (
                    tank_view::spawn_tank_model,
                    tank_view::pose_tank_model,
                    tank_view::show_shells,
                    tank_view::show_heavy_rounds,
                    pieces_view::draw_pieces,
                    voxel_render::scorch_blasts,
                    voxel_render::scorch_fires,
                    voxel_render::feed_marks,
                    voxel_render::resend_after_loss,
                    voxel_render::queue_voxel_uploads,
                    voxel_render::follow_fog,
                    (camera::rts_control, camera::follow_tank, camera::rts_apply).chain(),
                )
                    .run_if(resource_exists::<VoxelMap>),
            )
            .init_resource::<squad_view::CommandView>()
            .add_systems(Startup, squad_view::spawn_pause_frame)
            .add_systems(Update, (squad_view::toggle_pause.run_if(crate::core::battle_runs), squad_view::pause_pan, squad_view::show_pause_frame))
            .add_systems(
                Update,
                (squad_view::squad_input, squad_view::draw_soldiers, squad_view::draw_squad_gizmos)
                    .run_if(resource_exists::<crate::systems::infantry::Infantry>),
            )
            .add_systems(Last, squad_view::drive_squad_run)
            .add_systems(Startup, hud::spawn_hud)
            .add_systems(Update, (debris_view::draw_debris, fx_view::draw_fx))
            .add_systems(Update, (hud::update_hud, hud::draw_battle, hud::end_of_mission))
            .add_systems(Last, hud::drive_mission_run)
            .add_plugins(recover::RecoverPlugin)
            // the proof of the aim (RUSTLINE_MIRA=<folder> with --sandbox)
            .add_plugins(aim_run::AimRunPlugin)
            .add_plugins(interface::InterfacePlugin)
            .add_plugins(trees_view::TreesViewPlugin)
            .add_plugins(bushes_view::BushesViewPlugin)
            .add_plugins(props_view::PropsViewPlugin)
            .add_plugins(banners_view::BannersViewPlugin)
            .add_plugins(horde_structures_view::HordeStructuresViewPlugin)
            .add_plugins(loading_view::LoadingViewPlugin)
            .init_resource::<ai_view::AiDebug>()
            .init_resource::<ai_view::ElemDebug>()
            .add_systems(Update, (ai_view::toggle_ai_debug, ai_view::draw_ai.after(interface::hide_unseen_raiders).after(paint::begin_paint).before(aids::draw_order_fans), ai_view::relay_radio, ai_view::toggle_elem_debug, ai_view::draw_elements))
            // being seen, made readable (design/percezione-informazione.md §7, P5): in every mode where the fight is
            .init_resource::<notice_view::ShowCones>()
            .init_resource::<minimap::ObjectiveLines>()
            .init_resource::<notice_view::Ghosts>()
            .init_resource::<notice_view::Heard>()
            .add_systems(Update, notice_view::toggle_cones.run_if(crate::core::field_keys))
            .add_systems(Update, v03::v03_keys.run_if(crate::core::field_keys))
            .init_resource::<notice_view::NoticeWatch>()
            .add_systems(Update, (notice_view::track_sight, notice_view::draw_notice, view_paint::paint_views).chain().after(interface::hide_unseen_raiders).run_if(resource_exists::<crate::systems::infantry::Infantry>))
            .add_systems(Last, ai_view::drive_ai_run)
            // the showcase of the signs for the director (RUSTLINE_AI_VETRINA=1 with --ai), in place of the run above
            .init_resource::<vetrina::VetrinaMouse>()
            .add_systems(Last, vetrina::drive_vetrina)
            .add_systems(PostUpdate, vetrina::vetrina_hide)
            // P9's proof, the band's target (RUSTLINE_AI_P9=1 with --ai), in place of the run above
            .add_systems(Last, focus_run::drive_focus_run)
            .add_systems(Last, command_run::drive_command_run)
            // P8's proof, the scouts (RUSTLINE_P8=<prefix> on any stage)
            .add_systems(Last, recon_run::drive_recon_run)
            // P11's proof, the intercepts (RUSTLINE_P11=<prefix> on any stage)
            .add_systems(Last, intercept_run::drive_intercept_run)
            // the convoy's proof (RUSTLINE_CONVOY=<prefix> on a campaign stage with a convoy, step G6c)
            .add_systems(Last, convoy_run::drive_convoy_run)
            // the siege's proof (RUSTLINE_SIEGE=<prefix> on a campaign stage with a siege, step G6d)
            .add_systems(Last, siege_run::drive_siege_run)
            // the engineers' proof (RUSTLINE_SAPPER=<prefix> on a stage with the Horde's engineers, step G2b)
            .add_systems(Last, sapper_run::drive_sapper_run)
            // the Rats' pulse shield's dome and its flashes (design/ratti-nuove-unita.md §3)
            .add_systems(Update, shield_view::draw_dome)
            // the Rats' automatic turrets' models (design/ratti-nuove-unita.md §3)
            .add_plugins(turret_view::TurretViewPlugin)
            .add_plugins(drone_view::DroneViewPlugin)
            // rats3: mech view plugin
            .add_plugins(mech_view::MechViewPlugin)
            .add_plugins(point_gate::PointGatePlugin)
            // the periscope round the cursor (the middle button's tap)
            .add_plugins(lens::LensPlugin)
            // the lens played, its proof (RUSTLINE_LENS_RUN=<folder>)
            .add_systems(PreUpdate, lens_run::drive_lens_run.before(bevy::input::InputSystems))
            // rats3: mech view plugin end
            // the Rats' modules' proof (RUSTLINE_RATTI): its keys pressed as a player's, after the keyboard is read
            .init_resource::<rats_run::RatsKey>()
            .add_systems(PreUpdate, rats_run::press_key.after(bevy::input::InputSystems).run_if(|| rats_run::prefix().is_some()))
            .add_systems(Last, rats_run::drive_rats_run)
            .add_systems(Last, rats_field_run::drive_field_run.run_if(|| rats_field_run::prefix().is_some()))
            .init_resource::<sapper_run::SapperDrive>()
            .add_systems(RunFixedMainLoop, sapper_run::push_drive.after(tank_view::read_controls).in_set(RunFixedMainLoopSystems::BeforeFixedMainLoop))
            .init_resource::<command_run::P10Look>()
            .add_systems(Update, command_run::hold_camera.after(camera::follow_tank).before(camera::rts_apply))
            // the ramps' photo run (RUSTLINE_RAMP_RUN=<folder>: production/qa/evidence/rampe-raccordo)
            .init_resource::<ramp_run::RampLook>()
            // the soldier's expanded card (design/interfaccia-v01.md, 2026-12-22): where it is, its grey icons
            .init_resource::<expanded_card::Expanded>()
            .add_systems(Update, (expanded_card::grey_icons, expanded_card::give_asked))
            // a power waiting for its point takes the click before the tank and the squads (the input read first)
            .add_systems(PreUpdate, expanded_card::drive_aim.after(bevy::input::InputSystems))
            .add_systems(Last, card_run::drive_card_run)
            .add_systems(Last, ramp_run::drive_ramp_run)
            .add_systems(Update, ramp_run::hold_camera.after(camera::follow_tank).before(camera::rts_apply))
            // the weapon boxes' photo run (RUSTLINE_ARMS_RUN=<folder>: production/qa/evidence/menu-k-armi)
            .add_systems(Last, arms_run::drive_arms_run)
            // the mech's two arms played, their rounds and two weapons alike (RUSTLINE_TWIN_RUN=<folder>)
            .add_systems(PreUpdate, twin_run::drive_twin_run.after(bevy::input::InputSystems))
            .add_systems(Update, command_view::draw_command.after(paint::begin_paint).before(aids::draw_order_fans).run_if(resource_exists::<crate::world::VoxelMap>))
            // an ability waiting for its point: what it does there, under the panels
            .add_systems(Update, aim_preview::draw_preview.after(paint::begin_paint).before(aids::draw_order_fans).run_if(resource_exists::<crate::world::VoxelMap>))
            // P8: the cards of the bands our scouts watched, our snipers' marks; under the director's panels
            .add_systems(Update, cards::draw_band_cards.after(interface::hide_unseen_raiders).after(paint::begin_paint).before(aids::draw_order_fans).run_if(resource_exists::<crate::world::VoxelMap>))
            .add_systems(Update, vetrina::vetrina_mouse.after(paint::begin_paint).before(hud::draw_pointer))
            .add_systems(Update, update_overlay)
            .add_systems(Last, (drive_shot_run, report_shots, drive_collapse_run, drive_fx_run));
        app.add_plugins(vehicle_model::VehicleModelPlugin);
        app.add_plugins(soldier_model::SoldierModelPlugin);
        app.add_plugins(dropped_weapon::DroppedWeaponPlugin);
        // The Horde's riders in sight: the bike's biker on his saddle (rider_view.rs).
        app.add_plugins(rider_view::RiderViewPlugin);
        // Visual parity V4: the bloom, the shoulder, the lights of blasts and fires, the tracers and the muzzle flashes.
        app.add_plugins(quality::QualityPlugin);
        app.add_plugins(fog_view::FogViewPlugin);
        // The pixel-art filter on the units (prototype, F12): pixel_units.rs.
        app.add_plugins(pixel_units::PixelUnitsPlugin);
        app.add_plugins(glow::GlowPlugin).add_plugins(plumes::PlumesPlugin).add_plugins(plumes_pass::PlumesPassPlugin)
            .init_resource::<tracer_view::Streaks>()
            .add_systems(FixedUpdate, tracer_view::catch_rounds.run_if(crate::core::battle_runs).after(crate::systems::PlaySet::Combat).before(crate::systems::PlaySet::Shells))
            .add_systems(Update, (tracer_view::age_streaks, tracer_view::draw_tracers).chain())
            .add_systems(Last, tracer_view::tracer_shot);
        app.add_plugins(fx_view::FxViewPlugin);
        app.add_plugins(transport_view::TransportViewPlugin);
        app.add_plugins(hull_wreck::HullWreckPlugin);
        // hoverfx: plugin
        app.add_plugins(hover_fx::HoverFxPlugin);
        // hoverfx: plugin end
        // The command aids the port first left out (production/porting-gaps/ui-comandi.md).
        app.add_plugins(aids::AidsPlugin);
        app.add_plugins(cards::CardsPlugin);
        app.add_plugins(sound::SoundPlugin);
        app.add_plugins(camera::ShakePlugin);
        // the marks on each unit stand clear of its model as drawn (unit_marks.rs; the director, 2026-12-20)
        app.init_resource::<unit_marks::Volumes>().init_resource::<unit_marks::Healing>().add_systems(Update, unit_marks::track_healing).add_systems(
            PostUpdate,
            unit_marks::measure_volumes
                .after(bevy::transform::TransformSystems::Propagate)
                .after(bevy::camera::visibility::VisibilitySystems::CalculateBounds)
                .after(bevy::camera::visibility::VisibilitySystems::VisibilityPropagate),
        );
        app.add_systems(Last, map_view::drive_map_run)
            .add_systems(Update, (map_view::destroy_for_closeup, map_view::blow_span_for_closeup, map_view::scorch_for_closeup, map_view::fire_for_closeup, map_view::garrison_for_closeup, map_view::shoot_loading))
            .add_systems(PostUpdate, (map_view::place_map_camera, map_view::hide_ui_for_t12, tank_view::slope_shot_hide).before(bevy::transform::TransformSystems::Propagate))
            .add_systems(Update, tank_view::slope_shot_view.before(camera::rts_apply).after(camera::follow_tank));
        if let Some(render) = app.get_sub_app_mut(RenderApp) {
            render
                .insert_resource(uploads)
                .add_systems(Render, voxel_render::upload_voxels.in_set(RenderSystems::PrepareResources));
        }
    }
}

/// Marks the overlay's text.
#[derive(Component)]
pub struct OverlayText;

/// The overlay starts hidden when the player plays (F2 shows it, interface.rs `screen_keys`), on the title too; the
/// automatic runs show it.
fn spawn_overlay(mut commands: Commands, cfg: Res<GameConfig>, mode: Res<RunMode>) {
    let c = cfg.overlay.color;
    let shown = if matches!(*mode, RunMode::Play) { Visibility::Hidden } else { Visibility::Inherited };
    commands.spawn((
        shown,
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
            if m.world.lost_to_full() > 0 {
                let _ = write!(t, "   magazzino mattoni pieno: {} voxel non cambiati", m.world.lost_to_full());
            }
        }
        None => {
            let _ = write!(t, "seme {}", seed.0);
        }
    }
    if let Ok((tank, gun)) = tanks.single() {
        let _ = write!(t, "\ncarro {:.0} km/h", tank.speed.abs() * 3.6);
        let def = &cfg.shell[gun.loaded];
        let _ = write!(t, "   colpo {} ({})", def.short, def.name.to_lowercase());
        for (s, n) in cfg.shell.iter().zip(&gun.ammo) {
            let _ = write!(t, "  {} {n}", s.short);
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
    let _ = write!(t, "\nWASD guida, Bloc Maiusc passo/veloce, mouse mira, clic spara, Tab colpo, Q/E ruota, centrale tenuto ruota libera, rotella zoom");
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
        RunMode::Collapse { .. } | RunMode::Squad { .. } | RunMode::Mission { .. } | RunMode::Fx { .. } | RunMode::Ai { .. } | RunMode::Map { .. } | RunMode::Hud { .. } | RunMode::Aids { .. } | RunMode::Sight { .. } => return,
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

/// Where the effects run is.
#[derive(Default)]
struct FxRun {
    /// The phase (see [`drive_fx_run`]), when the shells went, where the camera looks, the frame to exit on.
    phase: u8,
    t0: f32,
    bank: Vec3,
    tower: Vec3,
    exit_at: u32,
    /// The river beside the bank, where a shell splashes (js waterSplash).
    wet: Option<Vec3>,
    pass: bool,
    /// The tree shot at (production/porting-gaps/ia-mezzi.md): its cell, and how many stood before.
    tree: Option<[i32; 2]>,
    stood: usize,
    /// The thin wall built in the tank's way: its near face and the way it faces.
    wall: Option<(Vec2, Vec2)>,
}

/// A wall one voxel thick, 2.5 m over the ground and 8 m long, built of rock with its near face `ahead` metres in
/// front of `from` along `dir`, turned `slant` radians off square: laid voxel by voxel along its line, so a slanted
/// one touches its neighbours only at the corners, as a drawn wall does (production/porting-gaps/ia-mezzi.md, the
/// thin walls against a whole hull). Returns its face's middle and the way it faces.
fn build_thin_wall(m: &mut VoxelMap, from: Vec2, dir: Vec2, ahead: f32, slant: f32) -> (Vec2, Vec2) {
    let n = Vec2::from_angle(slant).rotate(dir);
    let along = Vec2::new(-n.y, n.x);
    let face = from + dir * ahead;
    let vm = m.voxel_m;
    let mut k = -4.0;
    while k <= 4.0 {
        let p = face + along * k;
        let (ix, iz) = ((p.x / vm) as i32, (p.y / vm) as i32);
        let g = i32::from(m.column(ix.max(0) as usize, iz.max(0) as usize).0);
        for y in g..g + (2.5 / vm) as i32 {
            let _ = m.world.set(ix, y, iz, m.ids.rock, 0);
        }
        k += vm * 0.5;
    }
    m.world.commit(usize::MAX);
    (face, n)
}

/// The effects run (`--fx <folder>`, P6): a shell bursts on a river's bank (its blast, then the crater filled with
/// water), then two incendiaries on the water tower's legs (the fire, then what it burnt); a screenshot of each, a
/// line of what happened; it exits with an error when no water ran in, nothing burnt or no smoke rose.
#[allow(clippy::too_many_arguments)]
fn drive_fx_run(
    mode: Res<RunMode>,
    cfg: Res<GameConfig>,
    time: Res<Time>,
    frames: Res<FrameCount>,
    stats: Res<FrameStats>,
    map: Option<ResMut<VoxelMap>>,
    d: Option<Res<Destruction>>,
    fires: Res<crate::systems::fire::Fires>,
    (mut fx, mut streaks): (ResMut<crate::systems::fx::Fx>, ResMut<tracer_view::Streaks>),
    mut rigs: Query<&mut camera::RtsCamera>,
    mut commands: Commands,
    mut exit: MessageWriter<AppExit>,
    mut st: Local<FxRun>,
    mut most_puffs: Local<usize>,
    (trees, tanks, mut controls): (Option<Res<crate::systems::trees::Trees>>, Query<&crate::systems::tank::Tank>, ResMut<crate::systems::PlayerControls>),
) {
    let RunMode::Fx { dir, exit_after } = &*mode else { return };
    let (Some(mut map), Some(d)) = (map, d) else { return };
    let r = &cfg.fx_run;
    *most_puffs = (*most_puffs).max(fx.puffs.len());
    let shot = |commands: &mut Commands, name: &str| {
        let _ = fs::create_dir_all(dir);
        commands.spawn(Screenshot::primary_window()).observe(save_to_disk(dir.join(name)));
    };
    // The camera on a point, from the side `yaw` (radians) names.
    let mut look = |at: Vec3, yaw: f32| {
        for mut rig in &mut rigs {
            rig.focus = at.xz();
            rig.focus_y = at.y;
            rig.dist = r.cam_dist_m;
            rig.yaw = yaw;
            rig.yaw_target = rig.yaw;
        }
    };
    let kind = |fire: bool| cfg.shell.iter().position(|s| (s.fire_k > 0.0) == fire && !s.pierce);
    // A round fired from a metre away, so no ground on the way stops it.
    let shell = |at: Vec3, vel: Vec3, kind: usize| crate::systems::gunnery::Shell {
        dmg_k: 1.0,
        pos: at - vel.normalize_or_zero(),
        vel,
        origin: (at - vel.normalize_or_zero()).xz(),
        life: 5.0,
        kind,
    };
    let t = time.elapsed_secs();
    match st.phase {
        0 if t >= r.start_s => {
            // The bank: a dry column beside water, nearest the map's middle; the tower's first leg.
            let vm = map.voxel_m;
            let [nx, _, nz] = map.world.dims();
            let mid = Vec2::splat(map.side_m() * 0.5);
            let mut best: Option<(f32, Vec3, f32)> = None;
            for z in 8..nz - 8 {
                for x in 8..nx - 8 {
                    let (g, top) = map.column(x, z);
                    if g != top {
                        continue;
                    }
                    for (dx, dz) in [(1i32, 0i32), (-1, 0), (0, 1), (0, -1)] {
                        let (gw, topw) = map.column((x as i32 + dx) as usize, (z as i32 + dz) as usize);
                        if topw >= gw + 2 && top <= topw + 8 {
                            // The burst a metre back from the water, on the bank.
                            let p = (Vec2::new(x as f32 + 0.5, z as f32 + 0.5) - Vec2::new(dx as f32, dz as f32) * 4.0) * vm;
                            if best.is_none_or(|(dd, _, _)| p.distance(mid) < dd) {
                                // The ground where it bursts, and the camera over the water looking at the bank.
                                best = Some((p.distance(mid), Vec3::new(p.x, map.height_at(p.x, p.y), p.y), (dx as f32).atan2(dz as f32)));
                            }
                        }
                    }
                }
            }
            let Some((_, bank, yaw)) = best else {
                println!("rustline effetti: nessuna riva sulla mappa");
                st.phase = 7;
                return;
            };
            st.bank = bank;
            if let Some(z) = map.zones.iter().find(|z| z.name == r.tower_zone) {
                // 1.5 m over the ground just outside the leg (the tower may stand on a slope).
                let (x, zz) = (z.lo[0] as f32 * vm + 0.25, z.lo[2] as f32 * vm + 0.25);
                st.tower = Vec3::new(x, map.height_at(x - 0.5, zz) + 1.5, zz);
            }
            look(bank, yaw);
            st.phase = 1;
        }
        1 if t >= r.start_s + 1.0 => {
            if let Some(k) = kind(false) {
                commands.spawn(shell(st.bank, Vec3::new(0.0, -r.shell_speed, 0.0), k));
            }
            st.t0 = t;
            st.phase = 2;
        }
        2 if t >= st.t0 + r.blast_shot_s => {
            shot(&mut commands, "porting-p6-fx-blast.png");
            st.phase = 9;
        }
        // V4c: the high explosive's ring of dust, of the bank's colour
        9 if t >= st.t0 + r.ring_shot_s => {
            shot(&mut commands, "porting-v4c-anello.png");
            let ring = fx.puffs.iter().filter(|p| p.kind == crate::systems::fx::Kind::Smoke && (p.at - st.bank).xz().length() > 1.0).count();
            println!("rustline effetti: anello dell'HE, {ring} sbuffi a più di 1 m dallo scoppio");
            st.phase = 10;
        }
        // V4c: a burst of rifle fire into the bank, the ring gone: each bullet a puff of what it strikes
        10 if t >= st.t0 + r.ring_shot_s + 2.0 => {
            let from = st.bank + Vec3::new(-18.0, 4.0, -18.0);
            let mut n = 0;
            for i in 0..16 {
                let a = i as f32 * 2.4;
                let at = st.bank.xz() + Vec2::new(a.cos(), a.sin()) * (3.0 + (i % 4) as f32);
                let to = Vec3::new(at.x, map.height_at(at.x, at.y), at.y);
                streaks.list.push(tracer_view::Streak::new(&cfg.fx, from, to, tracer_view::SIDE_COL[0], 0.0));
                if let Some(s) = crate::systems::fx::struck_at(&map, &cfg.fx, to, (to - from).normalize_or_zero()) {
                    fx.bullet_puff(&cfg.fx, to, s);
                    n += 1;
                }
            }
            println!("rustline effetti: 16 colpi sulla riva, {n} su qualcosa di solido");
            st.t0 = t - r.ring_shot_s - 2.0;
            st.phase = 11;
        }
        11 if t >= st.t0 + r.ring_shot_s + 2.25 => {
            shot(&mut commands, "porting-v4c-sbuffi.png");
            st.phase = 3;
        }
        3 if t >= st.t0 + r.water_shot_s => {
            shot(&mut commands, "porting-p6-fx-water.png");
            // The river: the nearest column of deep water to the bank, a shell straight down into it.
            let vm = map.voxel_m;
            let (bx, bz) = ((st.bank.x / vm) as i32, (st.bank.z / vm) as i32);
            let reach = (8.0 / vm) as i32;
            let mut best: Option<(i32, Vec3)> = None;
            for z in bz - reach..=bz + reach {
                for x in bx - reach..=bx + reach {
                    let (g, top) = map.column(x.max(0) as usize, z.max(0) as usize);
                    let d = (x - bx).pow(2) + (z - bz).pow(2);
                    if top >= g + 4 && best.is_none_or(|(bd, _)| d < bd) {
                        best = Some((d, Vec3::new((x as f32 + 0.5) * vm, top as f32 * vm + 6.0, (z as f32 + 0.5) * vm)));
                    }
                }
            }
            st.wet = best.map(|b| b.1);
            if let (Some(at), Some(k)) = (st.wet, kind(false)) {
                commands.spawn(shell(at, Vec3::new(0.0, -r.shell_speed, 0.0), k));
            }
            st.t0 = t;
            st.phase = 12;
        }
        12 if t >= st.t0 + r.splash_shot_s => {
            shot(&mut commands, "porting-spruzzi.png");
            let drops = fx.puffs.iter().filter(|p| p.kind == crate::systems::fx::Kind::Spray).count();
            println!("rustline effetti: il colpo nel fiume presso {:?}, {drops} gocce", st.wet);
            look(st.tower + Vec3::new(0.0, 2.0, 0.0), r.cam_yaw_deg.to_radians());
            st.t0 = t - r.water_shot_s;
            st.phase = 4;
        }
        4 if t >= st.t0 + r.water_shot_s + 1.0 => {
            if let Some(k) = kind(true) {
                for dz in [0.0, r.second_m] {
                    let at = st.tower + Vec3::new(0.0, 0.0, dz);
                    commands.spawn(shell(at, Vec3::new(r.shell_speed, 0.0, 0.0), k));
                }
            }
            st.t0 = t;
            st.phase = 5;
        }
        5 if t >= st.t0 + r.fire_shot_s => {
            shot(&mut commands, "porting-p6-fx-fire.png");
            let lit = fires.list.iter().filter(|f| f.voxel.is_some()).count();
            println!("rustline effetti: dopo {:.1} s, {} fuochi ({lit} su voxel) presso {:?}", r.fire_shot_s, fires.list.len(), fires.list.first().map(|f| f.at));
            st.phase = 6;
        }
        6 if t >= st.t0 + r.burnt_shot_s => {
            shot(&mut commands, "porting-p6-fx-burnt.png");
            println!(
                "rustline effetti: {} voxel d'acqua entrati nel cratere, {} fuochi accesi ora, {} voxel bruciati, sbuffi al massimo {}, modifiche peggiori {:.2} ms",
                d.flood.filled,
                fires.list.len(),
                fires.burnt_out,
                *most_puffs,
                d.stats.worst_edit_ms
            );
            st.pass = d.flood.filled > 0 && fires.burnt_out > 0 && *most_puffs > 0;
            println!("{}", summary_line("fx", &stats.summary(), cfg.measure.budget_ms));
            // The trees (js trees.js): the standing one nearest the tank 8 m off (in its sight, out of the fog), seen
            // before a shell flies at its trunk
            let from = tanks.iter().next().map_or(st.bank.xz(), |tk| tk.pos);
            let near = trees.as_deref().and_then(|tr| {
                tr.standing.iter().map(|(k, t)| (*k, t.ground)).min_by(|a, b| {
                    let da = (Vec2::new(a.0[0] as f32, a.0[1] as f32).distance(from) - 8.0).abs();
                    let db = (Vec2::new(b.0[0] as f32, b.0[1] as f32).distance(from) - 8.0).abs();
                    da.total_cmp(&db)
                })
            });
            if let Some((k, ground)) = near {
                st.tree = Some(k);
                st.stood = trees.as_deref().map_or(0, |t| t.standing.len());
                st.wet = Some(Vec3::new(k[0] as f32 + 0.5, ground + 1.0, k[1] as f32 + 0.5));
                // the camera on the tank's side, high over the crowns; `bank` keeps the way from the tank to the tree
                let to = Vec2::new(k[0] as f32 + 0.5, k[1] as f32 + 0.5) - from;
                st.bank = Vec3::new(to.x, 0.0, to.y).normalize_or(Vec3::X);
                look(Vec3::new(k[0] as f32 + 0.5, ground + 1.0, k[1] as f32 + 0.5), (-to.x).atan2(-to.y));
                for mut rig in &mut rigs {
                    rig.dist = r.cam_dist_m * 1.6;
                }
                st.t0 = t;
                st.phase = 13;
            } else {
                println!("rustline effetti: nessun albero sulla mappa");
                st.exit_at = frames.0 + exit_after;
                st.phase = 8;
            }
        }
        13 if t >= st.t0 + 1.0 => {
            shot(&mut commands, "porting-alberi-in-piedi.png");
            // an HE shell flat at the trunk from the tank's side: it bursts on the trunk (Shell::fly_past), the blast
            // fells it away from the tank
            if let (Some(at), Some(k)) = (st.wet, kind(false)) {
                commands.spawn(shell(at - st.bank * 5.0, st.bank * r.shell_speed, k));
            }
            st.t0 = t;
            st.phase = 14;
        }
        14 if t >= st.t0 + 2.5 => {
            shot(&mut commands, "porting-alberi-abbattuto.png");
            let (now, down) = trees.as_deref().map_or((0, false), |tr| (tr.standing.len(), st.tree.is_some_and(|k| !tr.standing.contains_key(&k))));
            println!("rustline effetti: albero {:?} colpito, abbattuto {down}; in piedi prima {}, ora {now}", st.tree, st.stood);
            st.pass &= down;
            // the thin wall: one voxel thick, 30 degrees off square, 7 m ahead of the tank, which drives at it full speed
            if let Some(tk) = tanks.iter().next() {
                let dir = Vec2::new(tk.heading.sin(), tk.heading.cos());
                let (face, n) = build_thin_wall(&mut map, tk.pos, dir, cfg.tank.half_length_m + 5.0, 30f32.to_radians());
                st.wall = Some((face, n));
                look(Vec3::new(face.x, map.height_at(face.x, face.y), face.y), (-dir.x).atan2(-dir.y) + 1.2);
                controls.drive = crate::systems::tank::DriveInput { fwd: 1.0, turn: 0.0, fast: true };
            }
            st.t0 = t;
            st.phase = 15;
        }
        15 if t >= st.t0 + 5.0 => {
            controls.drive = crate::systems::tank::DriveInput::default();
            shot(&mut commands, "porting-muro-sottile.png");
            let past = match (st.wall, tanks.iter().next()) {
                (Some((face, n)), Some(tk)) => (tk.pos - face).dot(n),
                _ => f32::INFINITY,
            };
            println!("rustline effetti: muro sottile di sbieco, il centro del carro a {past:.2} m dalla faccia (fermo prima: {})", past < 0.0);
            st.pass &= past < 0.0;
            st.exit_at = frames.0 + exit_after;
            st.phase = 8;
        }
        7 => {
            st.exit_at = frames.0 + exit_after;
            st.phase = 8;
        }
        8 if frames.0 >= st.exit_at => {
            exit.write(if st.pass { AppExit::Success } else { AppExit::error() });
        }
        _ => {}
    }
}
