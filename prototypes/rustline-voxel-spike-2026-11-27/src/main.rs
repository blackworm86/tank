// PROTOTYPE - NOT FOR PRODUCTION
// Rustline Commander voxel spike, phase S0: a window that shows frame time,
// reads its parameters from spike.toml and records one measurement row.

use std::{fs, io::Write as _, path::PathBuf, time::Duration};

use bevy::{
    diagnostic::{DiagnosticsStore, FrameTimeDiagnosticsPlugin},
    prelude::*,
    render::view::screenshot::{Screenshot, save_to_disk},
    window::{PresentMode, WindowResolution},
};
use serde::Deserialize;

/// All tunable values of the spike, read from spike.toml (never hardcoded).
#[derive(Resource, Deserialize, Clone, Debug)]
struct SpikeConfig {
    window: WindowCfg,
    overlay: OverlayCfg,
    measure: MeasureCfg,
}

#[derive(Deserialize, Clone, Debug)]
struct WindowCfg {
    title: String,
    width: u32,
    height: u32,
    vsync: bool,
}

#[derive(Deserialize, Clone, Debug)]
struct OverlayCfg {
    font_size: f32,
}

#[derive(Deserialize, Clone, Debug)]
struct MeasureCfg {
    /// Frames skipped before measuring (shader compile, first uploads).
    warmup_frames: u32,
    /// Frames measured after the warm-up; 0 disables the measurement.
    measure_frames: u32,
    /// Screenshot taken when the measurement ends ("" = none).
    screenshot: String,
    /// TSV file that gets one row per measurement.
    perf_tsv: String,
    phase: String,
    scenario: String,
    exit_when_done: bool,
}

fn load_config() -> SpikeConfig {
    let path = std::env::args()
        .nth(1)
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("spike.toml"));
    let text = fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("cannot read {}: {e}", path.display()));
    toml::from_str(&text).unwrap_or_else(|e| panic!("bad {}: {e}", path.display()))
}

/// Frame times of the measured window, in milliseconds.
#[derive(Resource, Default)]
struct Measure {
    frame: u32,
    samples: Vec<f64>,
    done: bool,
    exit_at: Option<u32>,
}

#[derive(Component)]
struct OverlayText;

fn main() {
    let cfg = load_config();
    let present_mode = if cfg.window.vsync {
        PresentMode::AutoVsync
    } else {
        PresentMode::AutoNoVsync
    };
    App::new()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: cfg.window.title.clone(),
                resolution: WindowResolution::new(cfg.window.width, cfg.window.height),
                present_mode,
                ..default()
            }),
            ..default()
        }))
        .add_plugins(FrameTimeDiagnosticsPlugin::default())
        .insert_resource(cfg)
        .init_resource::<Measure>()
        .add_systems(Startup, setup)
        .add_systems(Update, (spin, update_overlay, measure))
        .run();
}

#[derive(Component)]
struct Spin;

fn setup(
    mut commands: Commands,
    cfg: Res<SpikeConfig>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    // Placeholder scene: the voxel renderer replaces it in S2.
    commands.spawn((
        Camera3d::default(),
        Transform::from_xyz(4.0, 3.0, 6.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));
    commands.spawn((
        DirectionalLight {
            shadow_maps_enabled: true,
            ..default()
        },
        Transform::from_xyz(3.0, 8.0, 4.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));
    commands.spawn((
        Mesh3d(meshes.add(Plane3d::default().mesh().size(12.0, 12.0))),
        MeshMaterial3d(materials.add(Color::srgb(0.32, 0.30, 0.24))),
    ));
    commands.spawn((
        Mesh3d(meshes.add(Cuboid::new(1.0, 1.0, 1.0))),
        MeshMaterial3d(materials.add(Color::srgb(0.55, 0.36, 0.20))),
        Transform::from_xyz(0.0, 0.8, 0.0),
        Spin,
    ));
    commands.spawn((
        Text::new("..."),
        TextFont {
            font_size: bevy::text::FontSize::Px(cfg.overlay.font_size),
            ..default()
        },
        TextColor(Color::srgb(0.95, 0.95, 0.85)),
        Node {
            position_type: PositionType::Absolute,
            top: Val::Px(10.0),
            left: Val::Px(12.0),
            ..default()
        },
        OverlayText,
    ));
}

fn spin(time: Res<Time>, mut q: Query<&mut Transform, With<Spin>>) {
    for mut t in &mut q {
        t.rotate_y(time.delta_secs() * 0.8);
    }
}

fn update_overlay(
    diagnostics: Res<DiagnosticsStore>,
    measure: Res<Measure>,
    cfg: Res<SpikeConfig>,
    mut q: Query<&mut Text, With<OverlayText>>,
) {
    let fps = diagnostics
        .get(&FrameTimeDiagnosticsPlugin::FPS)
        .and_then(|d| d.smoothed())
        .unwrap_or(0.0);
    let ms = diagnostics
        .get(&FrameTimeDiagnosticsPlugin::FRAME_TIME)
        .and_then(|d| d.smoothed())
        .unwrap_or(0.0);
    let worst = measure.samples.iter().cloned().fold(0.0, f64::max);
    let state = if measure.done {
        "misura salvata".to_string()
    } else if measure.frame < cfg.measure.warmup_frames {
        format!("riscaldamento {}/{}", measure.frame, cfg.measure.warmup_frames)
    } else {
        format!("misura {}/{}", measure.samples.len(), cfg.measure.measure_frames)
    };
    for mut text in &mut q {
        text.0 = format!(
            "Rustline voxel spike - {} - {}\nfps {fps:.0}   frame {ms:.2} ms   peggiore {worst:.2} ms\n{state}",
            cfg.measure.phase, cfg.measure.scenario
        );
    }
}

fn measure(
    mut commands: Commands,
    time: Res<Time>,
    cfg: Res<SpikeConfig>,
    mut m: ResMut<Measure>,
    mut exit: MessageWriter<AppExit>,
) {
    m.frame += 1;
    if let Some(at) = m.exit_at {
        // Leave a few frames for the screenshot to reach the disk.
        if m.frame >= at {
            exit.write(AppExit::Success);
        }
        return;
    }
    let mc = &cfg.measure;
    if m.done || mc.measure_frames == 0 || m.frame <= mc.warmup_frames {
        return;
    }
    m.samples.push(time.delta().as_secs_f64() * 1000.0);
    if (m.samples.len() as u32) < mc.measure_frames {
        return;
    }
    m.done = true;

    let mut sorted = m.samples.clone();
    sorted.sort_by(|a, b| a.total_cmp(b));
    let avg_ms = sorted.iter().sum::<f64>() / sorted.len() as f64;
    let worst = *sorted.last().unwrap();
    let p99 = sorted[((sorted.len() as f64 * 0.99).ceil() as usize - 1).min(sorted.len() - 1)];
    let fps = 1000.0 / avg_ms;
    info!("S0 measure: fps {fps:.1}, worst {worst:.2} ms, p99 {p99:.2} ms");

    let date = today();
    let row = format!(
        "{date}\t{}\t{}\t{fps:.1}\t{worst:.2}\t{p99:.2}\t-\t-\t{}x{} vsync={} frames={}\n",
        mc.phase, mc.scenario, cfg.window.width, cfg.window.height, cfg.window.vsync, sorted.len()
    );
    let new_file = !std::path::Path::new(&mc.perf_tsv).exists();
    if let Ok(mut f) = fs::OpenOptions::new().create(true).append(true).open(&mc.perf_tsv) {
        if new_file {
            let _ = f.write_all(
                b"data_utc\tfase\tscenario\tfps_medio\tms_peggiore\tms_p99\tvram_mb\tram_mb\tnote\n",
            );
        }
        let _ = f.write_all(row.as_bytes());
    }

    if !mc.screenshot.is_empty() {
        commands
            .spawn(Screenshot::primary_window())
            .observe(save_to_disk(mc.screenshot.clone()));
    }
    if mc.exit_when_done {
        m.exit_at = Some(m.frame + 30);
    }
}

/// UTC date as YYYY-MM-DD without extra crates (the TSV column is data_utc).
fn today() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or(Duration::ZERO)
        .as_secs() as i64;
    let days = secs.div_euclid(86_400);
    // Civil-from-days (Howard Hinnant).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + if m <= 2 { 1 } else { 0 };
    format!("{y:04}-{m:02}-{d:02}")
}
