//! The map run (`--map <folder>`, porting phase 9): the generated map from high up and from the start's corner, a
//! screenshot of each, the map's line and the frame numbers, then a clean exit. The views are set on the camera's
//! transform after the rig has set it (PostUpdate, before the transforms propagate), so the rig and the tank's follow
//! are left as they are.

use std::fs;

use bevy::{
    prelude::*,
    render::view::screenshot::{Screenshot, save_to_disk},
};

use crate::{
    config::GameConfig,
    core::{FrameStats, RunMode},
    world::{MapLand, VoxelMap},
};

/// The values the map run changes before the app is built: the fog pushed past the map and a wide lens, so the whole
/// of it shows.
pub fn overview_config(cfg: &mut GameConfig) {
    cfg.render.fog_start_m = 2000.0;
    cfg.render.fog_end_m = 4000.0;
    cfg.render.max_cell_steps = cfg.render.max_cell_steps.max(1024);
    // a wide lens, so the camera sees the whole map from under 300 m (the ray marcher's far rays lose precision)
    cfg.camera.fov_deg = 60.0;
}

/// Where the map run is.
#[derive(Resource, Default)]
pub struct MapRun {
    /// 0 waiting for the map to upload, 1 high shot taken, 2 corner shot taken.
    phase: u8,
    exit_at: f32,
}

/// The seconds the run waits for the map to reach the GPU before the first shot, then between the shots.
const SETTLE_S: f32 = 4.0;
const BETWEEN_S: f32 = 1.5;

/// The map run's view on the camera (PostUpdate, before the transforms propagate).
pub fn place_map_camera(
    mode: Res<RunMode>,
    cfg: Res<GameConfig>,
    st: Option<Res<MapRun>>,
    map: Option<Res<VoxelMap>>,
    land: Option<Res<MapLand>>,
    mut cams: Query<&mut Transform, With<Camera3d>>,
) {
    let RunMode::Map { .. } = &*mode else { return };
    let (Some(map), Some(land)) = (map, land) else { return };
    let phase = st.map_or(0, |s| s.phase);
    let side = map.side_m();
    // The view: from high up over the middle in the first phase, from the start's corner after.
    let fov = cfg.camera.fov_deg.to_radians();
    let mid = Vec3::new(side / 2.0, 0.0, side / 2.0);
    let view = if phase == 0 {
        // 55 degrees down, far enough that the whole side fits the frame's height
        let d = side * 0.7 / (fov / 2.0).tan();
        let pitch = 55f32.to_radians();
        Transform::from_translation(mid + Vec3::new(0.0, pitch.sin(), pitch.cos()) * d).looking_at(mid, Vec3::Y)
    } else {
        let (sx, sz) = land.land.frame.real(land.land.frame.sc[0], land.land.frame.sc[1]);
        let start = Vec3::new(sx as f32, map.height_at(sx as f32, sz as f32), sz as f32);
        let back = (start - mid).with_y(0.0).normalize_or_zero();
        Transform::from_translation(start + back * side * 0.15 + Vec3::Y * side * 0.35).looking_at(mid.lerp(start, 0.3), Vec3::Y)
    };
    for mut c in &mut cams {
        *c = view;
    }
}

/// The map run: the shots, the lines, the exit.
#[allow(clippy::too_many_arguments)]
pub fn drive_map_run(
    mode: Res<RunMode>,
    time: Res<Time>,
    stats: Res<FrameStats>,
    map: Option<Res<VoxelMap>>,
    land: Option<Res<MapLand>>,
    mut commands: Commands,
    mut exit: MessageWriter<AppExit>,
    st: Option<ResMut<MapRun>>,
) {
    let RunMode::Map { dir, .. } = &*mode else { return };
    let (Some(map), Some(land)) = (map, land) else { return };
    let Some(mut st) = st else {
        commands.insert_resource(MapRun::default());
        return;
    };
    let t = time.elapsed_secs();
    let spec = &land.land.spec;
    let tag = format!(
        "{}-{}-{}-{}",
        spec.biome.as_ref().map_or("prova", |b| b.id.as_str()),
        spec.geos.iter().map(|g| g.id()).collect::<Vec<_>>().join("+"),
        spec.shape.id(),
        map.seed
    );
    let shot = |commands: &mut Commands, name: &str| {
        let _ = fs::create_dir_all(dir);
        commands.spawn(Screenshot::primary_window()).observe(save_to_disk(dir.join(name)));
    };
    match st.phase {
        0 if t >= SETTLE_S => {
            println!("{}", land.summary_line());
            println!("{}", map.summary_line());
            shot(&mut commands, &format!("porting-mappe-{tag}-alto.png"));
            st.phase = 1;
            st.exit_at = t + BETWEEN_S;
        }
        1 if t >= st.exit_at => {
            shot(&mut commands, &format!("porting-mappe-{tag}-angolo.png"));
            let s = stats.summary();
            println!("rustline mappa: frame medio {:.2} ms, peggiore {:.2} ms", s.mean_ms, s.worst_ms);
            st.phase = 2;
            st.exit_at = t + BETWEEN_S;
        }
        2 if t >= st.exit_at => {
            exit.write(AppExit::Success);
        }
        _ => {}
    }
}
