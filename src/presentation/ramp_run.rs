//! The ramps' photo run (`RUSTLINE_RAMP_RUN=<folder>`, the evidence of production/qa/evidence/rampe-raccordo/; with
//! `RUSTLINE_FOG=0` so the ground is seen): the frame time at the start's view, then, the game stopped, the places
//! where the drawn ground meets itself or something else ([`super::ramps::seams`]), each near and at the game's
//! distance, the pixel filter off and on. The places are written to `<folder>/luoghi.txt` and read back from the file
//! `RUSTLINE_RAMP_SPOTS` names, so a run after a change frames the same views. Last, a blast of [`CRATER_KG`] at the
//! open slope (or the first place), and its crater framed the same way (`cratere-*`): the field redone round it. Then
//! an order's marker and a puff of dust on the top of the column that ramps most near there (`segni-*`): both sit on
//! the drawn ground, not the column's top.

use bevy::prelude::*;

use super::{camera::RtsCamera, pixel_units::PixelUnits, ramps::RampField};
use crate::{
    config::GameConfig,
    world::{VoxelMap, brickmap::VoxelKind},
};

/// Where the camera is held, focus (metres) and distance; set by [`drive_ramp_run`].
#[derive(Resource, Default)]
pub struct RampLook(pub Option<(Vec2, f32)>);

/// Holds the camera where the run put it, after the tank's follow and before the rig is applied.
pub fn hold_camera(look: Res<RampLook>, map: Option<Res<VoxelMap>>, mut rigs: Query<&mut RtsCamera>) {
    let (Some((at, dist)), Some(map)) = (look.0, map) else { return };
    for mut rig in &mut rigs {
        (rig.focus, rig.dist, rig.focus_y) = (at, dist, crate::systems::infantry::ground_y(&map, at));
    }
}

/// Where the run is.
#[derive(Default)]
pub struct RampRun {
    step: usize,
    t0: f32,
    frames: Vec<f64>,
    spots: Vec<(String, Vec2)>,
    blasted: bool,
    /// The marks' place, once chosen (metres, the column's top).
    marks: Option<Vec3>,
}

/// The blast at the end, kilograms of explosive.
const CRATER_KG: f32 = 4.0;
/// How far from the crater's middle the marks go, metres (out of its rim).
const MARKS_OFF_CRATER_M: f32 = 5.0;

/// Real seconds the run waits for the map and the first uploads; how long it measures; between a view and its photo.
const SETTLE_S: f32 = 10.0;
const MEASURE_S: f32 = 5.0;
const SHOT_S: f32 = 1.5;

/// The places: for each kind of seam, the one with most of its kind round it (within `ROUND` columns), and a slope
/// with no seam near; name and point, metres.
fn find_spots(map: &VoxelMap, f: &RampField) -> Vec<(String, Vec2)> {
    const ROUND: i32 = 12;
    let [nx, _, nz] = map.world.dims();
    let s = super::ramps::seams(&map.world, 0, 0, nx as i32, nz as i32, f.reach);
    // the kind of a seam: steep, or what the column that is not natural ground holds
    let kind = |x: &super::ramps::Seam| -> &'static str {
        match x.cause {
            super::ramps::SeamCause::Steep => return "ripido",
            super::ramps::SeamCause::BesideWall => return "accanto-parete",
            super::ramps::SeamCause::RimStep => return "ciglio",
            super::ramps::SeamCause::NotNatural => {}
        }
        let (bx, bz) = if x.along_x { (x.x + 1, x.z) } else { (x.x, x.z + 1) };
        let mut what = "bordo-vuoto";
        for (cx, cz) in [(x.x, x.z), (bx, bz), (x.x - 1, x.z), (x.x, x.z - 1), (x.x + 1, x.z + 1), (bx + 1, bz), (bx, bz + 1)] {
            if cx < 0 || cz < 0 || cx >= nx as i32 || cz >= nz as i32 {
                continue;
            }
            let h = map.world.heights()[cx as usize + nx * cz as usize] as i32;
            if h == 0 {
                continue;
            }
            let (m, _) = map.world.get(cx, h - 1, cz);
            match map.world.kind(m) {
                VoxelKind::Built => return "bordo-costruito",
                VoxelKind::Empty if m != 0 => what = "bordo-acqua",
                _ => {}
            }
        }
        what
    };
    let kinds: Vec<&str> = s.iter().map(kind).collect();
    let mut out = Vec::new();
    for k in ["ripido", "accanto-parete", "bordo-acqua", "bordo-costruito"] {
        let mine: Vec<&super::ramps::Seam> = s.iter().zip(&kinds).filter(|(_, kk)| **kk == k).map(|(x, _)| x).collect();
        let best = mine.iter().step_by((mine.len() / 400).max(1)).max_by_key(|a| mine.iter().filter(|b| (b.x - a.x).abs() <= ROUND && (b.z - a.z).abs() <= ROUND).count());
        if let Some(b) = best {
            out.push((k.to_string(), Vec2::new(b.x as f32 + 0.5, b.z as f32 + 0.5) * map.voxel_m));
        }
    }
    // a slope with no seam within ROUND columns: the light along it
    let near_seam = |x: i32, z: i32| s.iter().any(|a| (a.x - x).abs() <= ROUND && (a.z - z).abs() <= ROUND);
    let ramping = |x: i32, z: i32| f.texels.get(x as usize + nx * z as usize).is_some_and(|t| t[0] & super::ramps::RAMPS_BIT != 0 && t[1] != 0);
    'find: for z in (ROUND..nz as i32 - ROUND).step_by(7) {
        for x in (ROUND..nx as i32 - ROUND).step_by(7) {
            let many = (-4..=4).flat_map(|j| (-4..=4).map(move |i| (i, j))).filter(|&(i, j)| ramping(x + i, z + j)).count();
            if many >= 60 && !near_seam(x, z) {
                out.push(("pendio".into(), Vec2::new(x as f32 + 0.5, z as f32 + 0.5) * map.voxel_m));
                break 'find;
            }
        }
    }
    out
}

/// `RUSTLINE_RAMP_RUN=<folder>`: see the module.
#[allow(clippy::too_many_arguments)]
pub fn drive_ramp_run(
    (real, cfg): (Res<Time<Real>>, Res<GameConfig>),
    (map, field): (Option<ResMut<VoxelMap>>, Option<Res<RampField>>),
    mut state: ResMut<PixelUnits>,
    mut vt: ResMut<Time<Virtual>>,
    mut look: ResMut<RampLook>,
    rigs: Query<&RtsCamera>,
    mut commands: Commands,
    mut exit: MessageWriter<AppExit>,
    mut run: Local<RampRun>,
    (mut view, mut fx, store): (Option<ResMut<super::squad_view::CommandView>>, Option<ResMut<crate::systems::fx::Fx>>, Option<Res<bevy::diagnostic::DiagnosticsStore>>),
) {
    let Ok(dir) = std::env::var("RUSTLINE_RAMP_RUN") else { return };
    let dir = std::path::PathBuf::from(dir);
    let (Some(mut map), Some(field)) = (map, field) else { return };
    if rigs.is_empty() {
        return;
    }
    let now = real.elapsed_secs();
    if run.step == 0 {
        (run.step, run.t0) = (1, now);
        return;
    }
    let since = now - run.t0;
    let shot = |commands: &mut Commands, name: &str| {
        let _ = std::fs::create_dir_all(&dir);
        commands.spawn(bevy::render::view::screenshot::Screenshot::primary_window()).observe(bevy::render::view::screenshot::save_to_disk(dir.join(name)));
        println!("rustline rampe: foto {name}");
    };
    match run.step {
        // the frame time at the start's view, the filter on, the game running
        1 if since >= SETTLE_S => {
            state.on = true;
            (run.step, run.t0) = (2, now);
        }
        2 => {
            if since > 1.0 {
                run.frames.push(f64::from(real.delta_secs()) * 1000.0);
            }
            if since >= MEASURE_S + 1.0 {
                let mut v = run.frames.clone();
                v.sort_by(f64::total_cmp);
                let avg = v.iter().sum::<f64>() / v.len().max(1) as f64;
                let p99 = v.get((v.len() as f64 * 0.99) as usize).copied().unwrap_or(0.0);
                println!("rustline rampe: rampe {} (raggio {}), {:.2} ms a fotogramma, p99 {:.2} ms, {} fotogrammi", field.on(), field.reach, avg, p99, v.len());
                // the GPU's time of each render pass, when measured (RUSTLINE_GPU_TIME, src/lib.rs): the last frames' mean
                for d in store.iter().flat_map(|st| st.iter()) {
                    let path = d.path().as_str();
                    if path.ends_with("elapsed_gpu")
                        && let Some(ms) = d.average()
                    {
                        println!("rustline rampe: gpu {path} {ms:.3} ms");
                    }
                }
                // RUSTLINE_RAMP_TIME_ONLY: the times and no photos
                if std::env::var("RUSTLINE_RAMP_TIME_ONLY").is_ok() {
                    exit.write(AppExit::Success);
                    return;
                }
                // the places: read back, or found and written
                run.spots = match std::env::var("RUSTLINE_RAMP_SPOTS").ok().and_then(|p| std::fs::read_to_string(p).ok()) {
                    Some(text) => text
                        .lines()
                        .filter_map(|l| {
                            let mut it = l.split_whitespace();
                            let (n, x, z) = (it.next()?, it.next()?.parse().ok()?, it.next()?.parse().ok()?);
                            Some((n.to_string(), Vec2::new(x, z)))
                        })
                        .collect(),
                    None => find_spots(&map, &field),
                };
                let _ = std::fs::create_dir_all(&dir);
                let text: String = run.spots.iter().map(|(n, p)| format!("{n} {:.2} {:.2}\n", p.x, p.y)).collect();
                let _ = std::fs::write(dir.join("luoghi.txt"), text);
                println!("rustline rampe: luoghi {:?}", run.spots);
                vt.set_relative_speed(0.0);
                (run.step, run.t0) = (3, now);
            }
        }
        // each place: near and at the game's distance, off then on
        s if s >= 3 => {
            let p = s - 3;
            if p / 4 == run.spots.len() && !run.blasted && !run.spots.is_empty() {
                // the crater: a blast on the ground at the first place, the world committed as the game does
                run.blasted = true;
                let at = run.spots.iter().find(|s| s.0 == "pendio").unwrap_or(&run.spots[0]).1;
                let vm = map.voxel_m;
                let c = Vec3::new(at.x, crate::systems::infantry::ground_y(&map, at), at.y) / vm;
                let m = &mut *map;
                let gone = crate::world::damage::charge_sphere(&mut m.world, &m.props, &cfg.damage, c, CRATER_KG, vm, &mut Vec::new()).gone;
                m.world.commit(cfg.world.skip_boxes_per_commit);
                println!("rustline rampe: cratere a {at:?}, {gone} voxel tolti");
                run.spots.push(("cratere".into(), at));
                run.t0 = now;
                return;
            }
            if p / 4 == run.spots.len() && run.blasted && run.marks.is_none() {
                // the marks: on a gentle slope a dozen metres round the open slope, out of the crater, where the
                // ground is drawn most under its top (a third to a whole voxel), at a column's centre
                let at = run.spots.iter().find(|s| s.0 == "pendio").unwrap_or(&run.spots[0]).1;
                let vm = map.voxel_m;
                let gentle = |p: &Vec2| p.distance(at) > MARKS_OFF_CRATER_M && (0.3 * vm..=vm).contains(&field.drop_m(*p));
                let best = (-48..=48)
                    .flat_map(|j| (-48..=48).map(move |i| Vec2::new(i as f32 + 0.5, j as f32 + 0.5)))
                    .map(|o| at + o * vm)
                    .filter(gentle)
                    .max_by(|a, b| field.drop_m(*a).total_cmp(&field.drop_m(*b)))
                    .unwrap_or(at);
                let top = Vec3::new(best.x, crate::systems::infantry::ground_y(&map, best), best.y);
                println!("rustline rampe: segni a {best:?}, calo {:.3} m", field.drop_m(best));
                if let Some(fx) = fx.as_deref_mut() {
                    fx.dust(&cfg.fx, top);
                    fx.flash(&cfg.fx, top, 60.0, 1.0, 0xffd080);
                }
                run.marks = Some(top);
                run.spots.push(("segni".into(), best));
                run.t0 = now;
                return;
            }
            // the marker fades by the real clock: held new while the marks are shot
            if let (Some(top), Some(view)) = (run.marks, view.as_deref_mut()) {
                view.marker = Some((top, crate::systems::infantry::OrderKind::Move, 0.0));
            }
            let Some((name, at)) = run.spots.get(p / 4).cloned() else {
                look.0 = None;
                if since >= 1.0 {
                    exit.write(AppExit::Success);
                }
                return;
            };
            let (zoom, dist) = if p % 4 < 2 { ("vicino", cfg.camera.dist_min_m) } else { ("gioco", cfg.camera.start_dist_m) };
            let on = p % 2 == 1;
            if look.0 != Some((at, dist)) || state.on != on {
                look.0 = Some((at, dist));
                state.on = on;
                run.t0 = now;
                return;
            }
            if since >= SHOT_S {
                shot(&mut commands, &format!("{name}-{zoom}-{}.png", if on { "acceso" } else { "spento" }));
                (run.step, run.t0) = (s + 1, now);
            }
        }
        _ => {}
    }
}
