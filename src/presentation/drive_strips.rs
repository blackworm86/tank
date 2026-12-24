//! Frame strips of the player's tank driving in play, for the proof of the Rats' modular tank on its springs and the
//! hovertank in flight (the coordinator, 2026-12-24: «Strisce in gioco dei due mezzi in movimento viste di lato e
//! dalla camera normale»; src/presentation/suspension.rs).
//!
//! `RUSTLINE_STRISCE_GUIDA=<folder>` with `--test --hull <id>`: the tank drives by itself (still, forward at full
//! speed, a left turn on the move, a stop, backwards, still) twice, first with the camera close on its left side, then
//! as the game's camera has it; a photo every half second into the folder (`lato-NN.png`, `normale-NN.png`), then the
//! game quits. With `RUSTLINE_FILMATO=1` a film instead: the game's clock steps 1/30 s a frame and every frame is
//! a photo (`lato-NNNN.png`), for a GIF at the game's own speed. `RUSTLINE_STRISCE_VIA=<x>,<z>,<degrees>` puts the tank
//! there, heading so, at the start of each pass (a stretch of ground worth seeing); each half second the tank's place is
//! printed (`rustline guida:`), to find one. `RUSTLINE_STRISCE_LATO=<metres>,<degrees>` puts the first pass's camera that
//! far, turned that much from the left side towards the front (12,40: a three-quarter view close up, both arms seen).
//! `RUSTLINE_STRISCE_ARMI=<left>,<right>` gives the mech those two weapons (the loadout's main one and its second), as
//! the workshop would, without firing them.

use std::path::PathBuf;

use bevy::{app::RunFixedMainLoopSystems, prelude::*};

use crate::{
    presentation::camera::RtsCamera,
    systems::{PlayerControls, tank::Tank},
};

/// The drive's steps: seconds, forward (1, -1 back), turn (1 left).
const SCRIPT: [(f32, f32, f32); 6] = [(1.5, 0.0, 0.0), (3.0, 1.0, 0.0), (2.5, 1.0, 1.0), (1.5, 0.0, 0.0), (2.0, -1.0, 0.0), (1.0, 0.0, 0.0)];
/// A photo every so many seconds; the camera's distance on the side; frames left to the map and models first.
const SHOT_S: f32 = 0.5;
const SIDE_M: f32 = 30.0;
const WARM_FRAMES: u32 = 120;

/// The film's frames a second.
const FILM_FPS: f64 = 30.0;

/// The run's state.
#[derive(Resource)]
struct DriveRun {
    dir: PathBuf,
    /// A film: a photo every frame on a fixed clock.
    film: bool,
    /// Seconds into the drive, the pass (0 side, 1 normal), the photos taken this pass, the frames since the start.
    t: f32,
    pass: u8,
    shots: u32,
    frames: u32,
}

/// The plugin: on when `RUSTLINE_STRISCE_GUIDA` names a folder.
pub struct DriveStripsPlugin;

impl Plugin for DriveStripsPlugin {
    fn build(&self, app: &mut App) {
        let Some(dir) = std::env::var_os("RUSTLINE_STRISCE_GUIDA").map(PathBuf::from) else { return };
        let _ = std::fs::create_dir_all(&dir);
        let filming = std::env::var_os("RUSTLINE_FILMATO").is_some();
        if filming {
            app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(std::time::Duration::from_secs_f64(1.0 / FILM_FPS)));
        }
        app.insert_resource(DriveRun { dir, film: filming, t: 0.0, pass: 0, shots: 0, frames: 0 })
            .add_systems(
                RunFixedMainLoop,
                drive.after(super::tank_view::read_controls).in_set(RunFixedMainLoopSystems::BeforeFixedMainLoop),
            )
            .add_systems(Update, (side_camera.after(super::camera::follow_tank).before(super::camera::rts_apply), film, arm_weapons));
    }
}

/// The script's keys at `t` seconds, `None` past its end.
fn keys(t: f32) -> Option<(f32, f32)> {
    let mut at = 0.0;
    for (s, f, turn) in SCRIPT {
        at += s;
        if t < at {
            return Some((f, turn));
        }
    }
    None
}

/// Writes the drive's keys over the window's.
fn drive(
    run: Res<DriveRun>,
    cfg: Res<crate::config::GameConfig>,
    map: Option<Res<crate::world::VoxelMap>>,
    mut c: ResMut<PlayerControls>,
    mut tanks: Query<(&mut Tank, &mut crate::systems::TankPrev)>,
) {
    if run.frames < WARM_FRAMES {
        return;
    }
    if run.t == 0.0
        && let Some(v) = std::env::var("RUSTLINE_STRISCE_VIA").ok().map(|s| s.split(',').filter_map(|x| x.trim().parse::<f32>().ok()).collect::<Vec<_>>())
        && v.len() == 3
        && let (Ok((mut t, mut prev)), Some(map)) = (tanks.single_mut(), map.as_deref())
        && let Some(put) = Tank::spawn_near(&cfg.tank, map, Vec2::new(v[0], v[1]), v[2].to_radians())
    {
        // as the sandbox's player puts it (sandbox_qa.rs put): on free ground near there
        *t = put.clone();
        prev.0 = put;
    }
    let (f, turn) = keys(run.t).unwrap_or((0.0, 0.0));
    c.drive.fwd = f;
    c.drive.turn = turn;
    c.drive.fast = true;
}

/// `RUSTLINE_STRISCE_ARMI=<left>,<right>`: the loadout's main weapon (the mech's left arm) and its second (the right).
fn arm_weapons(lo: Option<ResMut<crate::systems::loadout::Loadout>>) {
    let Some(mut lo) = lo else { return };
    let Ok(v) = std::env::var("RUSTLINE_STRISCE_ARMI") else { return };
    let Some((l, r)) = v.split_once(',') else { return };
    if lo.weapon != l || lo.extra.first().map(String::as_str) != Some(r) {
        lo.weapon = l.to_string();
        lo.extra = vec![r.to_string()];
        println!("rustline guida: {l} a sinistra, {r} a destra");
    }
}

/// The first pass: the camera close on the tank's left side.
fn side_camera(run: Res<DriveRun>, cfg: Res<crate::config::GameConfig>, tanks: Query<&Tank>, mut cams: Query<&mut RtsCamera>) {
    let Ok(t) = tanks.single() else { return };
    if run.pass != 0 {
        // the second pass as the game starts its camera
        if run.t == 0.0 {
            for mut cam in &mut cams {
                cam.dist = cfg.camera.start_dist_m.clamp(cfg.camera.dist_min_m, cfg.camera.dist_max_m);
            }
        }
        return;
    }
    // the camera sits at (sin yaw, cos yaw) from its focus (camera.rs rig_transform); the tank's left is its +x
    // turned by its heading
    let left = Vec2::new(t.heading.cos(), -t.heading.sin());
    let fwd = Vec2::new(t.heading.sin(), t.heading.cos());
    let (dist, turn) = std::env::var("RUSTLINE_STRISCE_LATO")
        .ok()
        .and_then(|v| v.split_once(',').and_then(|(d, a)| Some((d.trim().parse::<f32>().ok()?, a.trim().parse::<f32>().ok()?))))
        .unwrap_or((SIDE_M, 0.0));
    let (s, c) = turn.to_radians().sin_cos();
    let at = left * c + fwd * s;
    for mut cam in &mut cams {
        cam.focus = t.pos;
        cam.focus_y = t.vy;
        cam.yaw = at.x.atan2(at.y);
        cam.yaw_target = cam.yaw;
        cam.dist = dist;
    }
}

/// The clock, the photos, the passes and the end.
fn film(mut commands: Commands, real: Res<Time<Real>>, mut run: ResMut<DriveRun>, mut exit: MessageWriter<AppExit>, tanks: Query<&Tank>) {
    run.frames += 1;
    if run.frames < WARM_FRAMES {
        return;
    }
    let before = run.t;
    run.t += if run.film { (1.0 / FILM_FPS) as f32 } else { real.delta_secs().min(0.1) };
    if (before / SHOT_S).floor() != (run.t / SHOT_S).floor()
        && let Ok(t) = tanks.single()
    {
        println!("rustline guida: pass {} t {:.1} pos {:.1},{:.1} heading {:.0}", run.pass, run.t, t.pos.x, t.pos.y, t.heading.to_degrees());
    }
    if run.film || (before / SHOT_S).floor() != (run.t / SHOT_S).floor() {
        use bevy::render::view::screenshot::{Screenshot, save_to_disk};
        let kind = if run.pass == 0 { "lato" } else { "normale" };
        let name = if run.film { format!("{kind}-{:04}.png", run.shots) } else { format!("{kind}-{:02}.png", run.shots) };
        commands.spawn(Screenshot::primary_window()).observe(save_to_disk(run.dir.join(name)));
        run.shots += 1;
    }
    if keys(run.t).is_none() {
        if run.pass == 0 {
            run.pass = 1;
            run.t = 0.0;
            run.shots = 0;
        } else {
            exit.write(AppExit::Success);
        }
    }
}
