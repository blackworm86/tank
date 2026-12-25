//! Films of the redrawn mech in play (the coordinator, 2026-12-24: «filmato IN GIOCO sul terreno irregolare: rampe,
//! gradini di voxel, macerie, una curva in pendenza, passo lento e corsa, con una vista a 84 m con il filtro pixel»;
//! src/presentation/mech_walk.rs). The player's own vehicle by its own keys, so what is filmed is the game.
//!
//! `RUSTLINE_MECH_FILM=<folder>` with `--test --hull mech`: the vehicle drives by a script while the game's clock steps
//! 1/30 s a frame, every frame a photo into the folder (`f-NNNN.png`); then the game quits. Each half second its place,
//! heading and speed are printed (`rustline mech:`), to find a stretch of ground worth filming.
//! - `RUSTLINE_MECH_COPIONE=<seconds>,<forward>,<turn>,<fast>;...`: the script's steps (forward 1, back -1; turn 1 left,
//!   -1 right; fast 1 full speed, 0 the infantry's pace). Without it: still, slow, fast, a turn, a stop, back, still.
//! - `RUSTLINE_MECH_VIA=<x>,<z>,<degrees>`: the vehicle put there, heading so, at the start.
//! - `RUSTLINE_MECH_VISTA=<metres>,<degrees>[,fissa]`: the camera that far from it, turned that much from its left side
//!   towards its front; with `fissa` the camera keeps the side it had at the start instead of turning with the
//!   vehicle. Without it the game's own camera (84 m at the start).
//! - `RUSTLINE_MECH_FILTRO=0`: the pixel filter off (a close look at the joints).
//! - `RUSTLINE_MECH_MIRA=<degrees>,<metres>[,<metres up>]`: where the mouse is held: that far from the vehicle, turned
//!   that much to the left of its bow, that high over the vehicle's ground (0,40: dead ahead, without it).
//! - `RUSTLINE_MECH_FUOCO=<from>,<to>[,<arm>]`: both triggers held between those seconds of the script; with `<arm>`
//!   only the left one (1) or the right one (2). A second after the start the mounted weapons' drawn muzzles are
//!   printed (`rustline mech bocche:`), each ahead of the mech, to its left and over its ground.
//! - `RUSTLINE_MECH_FOTO=0`: no photos, the printed lines only (looking for a stretch of ground); `RUSTLINE_MECH_FOTO=
//!   <n>`: a photo every n frames (a look at what a script does, before the film).
//! - `RUSTLINE_MECH_QUOTE=<metres>`: the drawn ground's heights written once into the folder (`quote.txt`: a line a row
//!   of z, a number every so many metres of x), to look for slopes, steps and rubble; and where that ground is drawn
//!   as a ramp (`rampe.txt`, 1) or left in voxel steps (0).
//! - `RUSTLINE_MECH_ARMI=<left>,<right>`: the mech's two weapons (the loadout's main one and its second), as the
//!   workshop would give them.
//! - `RUSTLINE_MECH_SALTO=<second>,<metres>[,<degrees>]`: at that second of the script the Jump Jets are asked a
//!   landing point that far from the mech, that much to the left of its bow (as a click with the system picked).
//! - `RUSTLINE_MECH_SCENA=<x>,<z>,<degrees>`: a lane of made-up obstacles laid on the ground from there along that
//!   heading before the script starts ([`lay_scene`]): steps of voxels up and down, a field of rubble, two craters.
//! - `RUSTLINE_MECH_COLPO=<n>`: the round of that kind loaded at the start (`[[shell]]` order), for a burst that leaves
//!   a crater or brings a wall down.
//! - `RUSTLINE_MECH_PASSO=libero`: the game's clock left to itself, frames as long as they take (as a player has them:
//!   the film's fixed 1/30 s hides what an uneven frame does to the walk); `RUSTLINE_MECH_PASSO=<n>`: n frames a second.
//! - `RUSTLINE_MECH_RATTI=<second>` (with `--sandbox` and `RUSTLINE_RATTI_MEZZO=ratti_mech`): the camera on the Rats'
//!   mech, not on ours, and from that second of the script the sandbox's enemies are let act (F5's switch).
//! - `RUSTLINE_MECH_PIEDI=1` (with or without a film): every frame, of every mech on three-segment legs, a line
//!   (`rustline piedi:`) with the frame's length, the walk's speed and cycle and each foot's node: standing or not,
//!   where, how high over the drawn ground. For a look at a foot's way frame by frame.
//!
//! With no photos the run ends with what it cost (`rustline mech costo:`): the frames' true time (the window has no
//! vsync), mean and 99th percentile, how many mechs on three-segment legs walked and what their walk took.
//!
//! The printed lines say the ground's slope under the vehicle too and, of a mech on three-segment legs, how far its
//! worse foot was left from where the walk wanted it since the line before (`fuori`), how far its arms are drawn
//! under their guns' aim (`alzo corto`) and how deep under the drawn ground (ramps, voxels' tops, a ford's bed) the
//! deepest point of a standing foot's sole was (`sotto`) and of a lifted one's (`in volo`).

use std::path::PathBuf;

use bevy::{app::RunFixedMainLoopSystems, prelude::*};

use crate::{
    presentation::camera::RtsCamera,
    systems::{PlayerControls, tank::Tank},
};

/// Frames left to the map and the models before the script starts; the film's frames a second; how often the place
/// is printed, seconds.
const WARM_FRAMES: u32 = 150;
const FILM_FPS: f64 = 30.0;

/// `RUSTLINE_MECH_PASSO`: the frames a second the game's clock is stepped by, `None` left to itself.
fn pace() -> Option<f64> {
    match std::env::var("RUSTLINE_MECH_PASSO").ok().as_deref() {
        Some("libero") => None,
        Some(n) => Some(n.parse().ok().filter(|n| *n > 0.0).unwrap_or(FILM_FPS)),
        None => Some(FILM_FPS),
    }
}
const SAY_S: f32 = 0.5;

/// The script without `RUSTLINE_MECH_COPIONE`.
const SCRIPT: &str = "1,0,0,0;4,1,0,0;4,1,0,1;3,1,1,1;1.5,0,0,0;2.5,-1,0,0;1.5,0,0,0";

/// One step of the script: its seconds and the keys held.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Step {
    /// How long, seconds.
    pub s: f32,
    /// 1 forward, -1 back.
    pub fwd: f32,
    /// 1 left, -1 right.
    pub turn: f32,
    /// Full speed, else the infantry's pace.
    pub fast: bool,
}

/// The script written as `<seconds>,<forward>,<turn>,<fast>;...`; a step that does not read is left out.
pub fn script(text: &str) -> Vec<Step> {
    text.split(';')
        .filter_map(|step| {
            let v: Vec<f32> = step.split(',').filter_map(|x| x.trim().parse().ok()).collect();
            (v.len() == 4 && v[0] > 0.0).then(|| Step { s: v[0], fwd: v[1].clamp(-1.0, 1.0), turn: v[2].clamp(-1.0, 1.0), fast: v[3] > 0.5 })
        })
        .collect()
}

/// The step at `t` seconds into the script, `None` past its end.
pub fn step_at(steps: &[Step], t: f32) -> Option<Step> {
    let mut end = 0.0;
    steps.iter().copied().find(|k| {
        end += k.s;
        t < end
    })
}

/// The run's state.
#[derive(Resource)]
struct FilmRun {
    dir: PathBuf,
    steps: Vec<Step>,
    /// Where the vehicle is put at the start: its place and heading.
    via: Option<(Vec2, f32)>,
    /// The camera: metres off, radians from the left side towards the front, the side kept (the yaw at the start).
    view: Option<(f32, f32, bool)>,
    held: Option<f32>,
    /// The vehicle has been put at `via`.
    placed: bool,
    /// The mouse: radians to the left of the bow, metres off, metres up.
    aim: Vec3,
    /// The triggers held from the first to the second, seconds.
    fire: Option<(f32, f32)>,
    filter: bool,
    photos: bool,
    /// The worst a foot was left from its place since the last line printed, metres.
    miss: f32,
    /// The deepest a standing foot's sole was under the drawn ground since the last line printed, metres.
    sunk: f32,
    /// ... and which point of the sole it was (the toes' tips front, outer, inner, hind: 0 to 3; their pads: 4 to 7).
    sunk_point: usize,
    /// ... and a lifted foot's.
    grazed: f32,
    /// Seconds into the script, the photos taken, the frames since the start.
    t: f32,
    shots: u32,
    frames: u32,
}

/// The numbers of an environment variable, comma separated.
fn numbers(name: &str) -> Vec<f32> {
    std::env::var(name).map_or(Vec::new(), |s| s.split(',').filter_map(|x| x.trim().parse().ok()).collect())
}

/// The plugin: on when `RUSTLINE_MECH_FILM` names a folder.
pub struct MechFilmPlugin;

impl Plugin for MechFilmPlugin {
    fn build(&self, app: &mut App) {
        if std::env::var_os("RUSTLINE_MECH_PIEDI").is_some() {
            app.add_systems(PostUpdate, feet.after(bevy::transform::TransformSystems::Propagate));
        }
        let Some(dir) = std::env::var_os("RUSTLINE_MECH_FILM").map(PathBuf::from) else { return };
        let _ = std::fs::create_dir_all(&dir);
        let steps = script(&std::env::var("RUSTLINE_MECH_COPIONE").unwrap_or_else(|_| SCRIPT.to_string()));
        let via = Some(numbers("RUSTLINE_MECH_VIA")).filter(|v| v.len() == 3).map(|v| (Vec2::new(v[0], v[1]), v[2].to_radians()));
        let side = std::env::var("RUSTLINE_MECH_VISTA").unwrap_or_default();
        let view = Some(numbers("RUSTLINE_MECH_VISTA")).filter(|v| v.len() >= 2).map(|v| (v[0], v[1].to_radians(), side.ends_with("fissa")));
        let filter = std::env::var("RUSTLINE_MECH_FILTRO").map_or(true, |v| v != "0");
        let aim = numbers("RUSTLINE_MECH_MIRA");
        let aim = Vec3::new(aim.first().copied().unwrap_or(0.0).to_radians(), aim.get(1).copied().unwrap_or(40.0), aim.get(2).copied().unwrap_or(0.0));
        let fire = Some(numbers("RUSTLINE_MECH_FUOCO")).filter(|v| v.len() >= 2).map(|v| (v[0], v[1]));
        if let Some(fps) = pace() {
            app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(std::time::Duration::from_secs_f64(1.0 / fps)));
        }
        app.insert_resource(FilmRun { dir, steps, via, view, held: None, placed: false, aim, fire, filter, photos: std::env::var("RUSTLINE_MECH_FOTO").map_or(true, |v| v != "0"), miss: 0.0, sunk: 0.0, sunk_point: 0, grazed: 0.0, t: 0.0, shots: 0, frames: 0 })
            .add_systems(RunFixedMainLoop, drive.after(super::tank_view::read_controls).in_set(RunFixedMainLoopSystems::BeforeFixedMainLoop))
            .add_systems(Update, (camera.after(super::camera::follow_tank).before(super::camera::rts_apply), film, arm_weapons));
    }
}

/// Writes the script's keys over the window's; at the start puts the vehicle where the run says.
fn drive(
    mut run: ResMut<FilmRun>,
    cfg: Res<crate::config::GameConfig>,
    mut map: Option<ResMut<crate::world::VoxelMap>>,
    (mut c, cursor): (ResMut<PlayerControls>, Option<ResMut<super::reticle::ScriptCursor>>),
    mut tanks: Query<(&mut Tank, &mut crate::systems::TankPrev)>,
    (arms, mut jumped): (Option<ResMut<crate::systems::mech::MechArms>>, Local<bool>),
    sandbox: Option<ResMut<crate::systems::sandbox::Sandbox>>,
) {
    if let (Some(mut sb), Some(&from)) = (sandbox, numbers("RUSTLINE_MECH_RATTI").first())
        && run.t >= from
        && !sb.active
    {
        sb.active = true;
    }
    // from a little before the script, so the vehicle has settled where it is put when the photos start
    if run.frames + 30 < WARM_FRAMES {
        return;
    }
    if !run.placed
        && let (Some(map), &[x, z, deg]) = (map.as_deref_mut(), numbers("RUSTLINE_MECH_SCENA").as_slice())
    {
        lay_scene(map, &cfg, Vec2::new(x, z), deg.to_radians());
    }
    if !run.placed
        && let Some((at, heading)) = run.via
        && let (Ok((mut t, mut prev)), Some(map)) = (tanks.single_mut(), map.as_deref())
        && let Some(put) = Tank::spawn_near(&cfg.tank, map, at, heading)
    {
        *t = put.clone();
        prev.0 = put;
    }
    run.placed = true;
    // the mouse held where the run says, as an automatic run holds it (reticle.rs)
    if let Ok((t, _)) = tanks.single() {
        let way = t.heading + run.aim.x;
        let p = Vec3::new(t.pos.x + way.sin() * run.aim.y, t.vy + run.aim.z, t.pos.y + way.cos() * run.aim.y);
        c.mouse = Some(p);
        if let Some(mut cursor) = cursor {
            cursor.0 = Some(p);
        }
    }
    if run.t == 0.0
        && let Some(&kind) = numbers("RUSTLINE_MECH_COLPO").first()
    {
        c.pick = Some(kind as usize);
    }
    if !*jumped
        && let (&[at, m, ..], Some(mut arms), Ok((t, _))) = (numbers("RUSTLINE_MECH_SALTO").as_slice(), arms, tanks.single())
        && run.t >= at
    {
        *jumped = true;
        let way = t.heading + numbers("RUSTLINE_MECH_SALTO").get(2).copied().unwrap_or(0.0).to_radians();
        arms.want = Some(Vec3::new(t.pos.x + way.sin() * m, 0.0, t.pos.y + way.cos() * m));
    }
    let firing = run.fire.is_some_and(|(a, b)| run.t >= a && run.t < b);
    let arm = numbers("RUSTLINE_MECH_FUOCO").get(2).map_or(0, |a| *a as u32);
    c.trigger = firing && arm != 2;
    c.coax = firing && arm != 1;
    let k = step_at(&run.steps, run.t).unwrap_or(Step { s: 0.0, fwd: 0.0, turn: 0.0, fast: false });
    c.drive.fwd = k.fwd;
    c.drive.turn = k.turn;
    c.drive.fast = k.fast;
}

/// The scene's lane, metres: its half width; where the steps start and how deep a tread is; the rises of the steps up,
/// the landing's length and the steps down, in voxels over the ground; where the rubble starts and ends, the size of
/// its heaps and their most, voxels; where the two craters are.
const LANE_HALF_M: f32 = 4.0;
const STEPS_AT_M: f32 = 8.0;
const TREAD_M: f32 = 1.5;
const STEPS_UP: [i32; 7] = [1, 2, 3, 4, 4, 2, 0];
const RUBBLE_M: [f32; 2] = [24.0, 38.0];
const HEAP_M: f32 = 1.6;
const HEAP_MOST: f32 = 3.6;
const CRATERS_M: [f32; 2] = [43.0, 48.0];

/// A number in 0..1 from two whole ones, the same every run.
fn speck(a: i32, b: i32) -> f32 {
    let mut h = (a as u32).wrapping_mul(0x9e37_79b1) ^ (b as u32).wrapping_mul(0x85eb_ca6b);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2c1b_3c6d);
    h ^= h >> 12;
    (h & 0xffff) as f32 / 65535.0
}

/// The same, smooth: [`speck`] at the whole points round (x, z), blended.
fn lumps(x: f32, z: f32) -> f32 {
    let (ix, iz) = (x.floor(), z.floor());
    let (fx, fz) = (x - ix, z - iz);
    let (fx, fz) = (fx * fx * (3.0 - 2.0 * fx), fz * fz * (3.0 - 2.0 * fz));
    let at = |dx: i32, dz: i32| speck(ix as i32 + dx, iz as i32 + dz);
    (at(0, 0) * (1.0 - fx) + at(1, 0) * fx) * (1.0 - fz) + (at(0, 1) * (1.0 - fx) + at(1, 1) * fx) * fz
}

/// `RUSTLINE_MECH_SCENA`: the made-up lane the walk is filmed on, laid over the ground from `from` along `heading`
/// (the coordinator: «gradini di voxel e macerie»). Steps of concrete a voxel high up to a landing a metre over the
/// ground, then down by two voxels at a time; a field of the game's own rubble in heaps up to some 90 cm; two
/// craters of the gun's high-explosive round. Every column is raised over its own ground, so the lane follows a
/// slope.
fn lay_scene(map: &mut crate::world::VoxelMap, cfg: &crate::config::GameConfig, from: Vec2, heading: f32) {
    let vm = map.voxel_m;
    let fwd = Vec2::new(heading.sin(), heading.cos());
    let side = Vec2::new(fwd.y, -fwd.x);
    let (Some(conc), Some(rubc), Some(rubb)) = (map.materials.id_of("CONC"), map.materials.id_of("RUBC"), map.materials.id_of("RUBB")) else { return };
    let [nx, _, nz] = map.world.dims();
    let n = |m: f32| (m / vm).round() as i32;
    for a in 0..n(RUBBLE_M[1]) {
        for d in -n(LANE_HALF_M)..n(LANE_HALF_M) {
            let (along, across) = (a as f32 * vm, d as f32 * vm);
            let p = from + fwd * along + side * across;
            let (ix, iz) = ((p.x / vm) as i32, (p.y / vm) as i32);
            if ix < 0 || iz < 0 || ix >= nx as i32 || iz >= nz as i32 {
                continue;
            }
            let tread = ((along - STEPS_AT_M) / TREAD_M).floor();
            let (up, mat) = if along >= RUBBLE_M[0] {
                // heaps: lumps a heap wide, thinned to nothing at the field's edges, a speck of roughness on top
                let edge = ((along - RUBBLE_M[0]).min(RUBBLE_M[1] - along) / 2.0).min((LANE_HALF_M - across.abs()) / 1.5).clamp(0.0, 1.0);
                let h = lumps(p.x / HEAP_M, p.y / HEAP_M) * HEAP_MOST * edge + speck(ix, iz) - 0.9;
                (h.round() as i32, if speck(iz, ix) < 0.45 { rubb } else { rubc })
            } else if tread >= 0.0 && (tread as usize) < STEPS_UP.len() {
                (STEPS_UP[tread as usize], conc)
            } else {
                (0, conc)
            };
            let g = i32::from(map.column(ix as usize, iz as usize).0);
            for y in g..g + up.max(0) {
                let _ = map.world.set(ix, y, iz, mat, 0);
            }
        }
    }
    map.world.commit(usize::MAX);
    if let Some(he) = cfg.shell.iter().find(|s| !s.pierce && s.id != "frag") {
        let mut gone = Vec::new();
        for (i, at) in CRATERS_M.iter().enumerate() {
            let p = from + fwd * *at + side * (i as f32 * 2.4 - 1.2);
            let y = map.height_at(p.x, p.y);
            crate::systems::gunnery::explode(map, &cfg.damage, &cfg.gun, he, Vec3::new(p.x, y, p.y), Vec3::NEG_Y, 12.0, &mut gone);
        }
        map.world.commit(usize::MAX);
    }
}

/// `RUSTLINE_MECH_ARMI=<left>,<right>`: the loadout's main weapon (the mech's left arm) and its second (the right).
fn arm_weapons(lo: Option<ResMut<crate::systems::loadout::Loadout>>) {
    let Some(mut lo) = lo else { return };
    let Ok(v) = std::env::var("RUSTLINE_MECH_ARMI") else { return };
    let Some((l, r)) = v.split_once(',') else { return };
    if lo.weapon != l || lo.extra.first().map(String::as_str) != Some(r) {
        lo.weapon = l.to_string();
        lo.extra = vec![r.to_string()];
        println!("rustline mech: {l} a sinistra, {r} a destra");
    }
}

/// The camera on the vehicle's side, and the pixel filter as the run says.
fn camera(
    mut run: ResMut<FilmRun>,
    tanks: Query<&Tank>,
    mut cams: Query<&mut RtsCamera>,
    filter: Option<ResMut<super::pixel_units::PixelUnits>>,
    rats: Query<&Transform, (With<super::mech_walk::MechWalker>, With<crate::horde::view::VehBox>)>,
) {
    if let Some(mut f) = filter
        && f.on != run.filter
    {
        f.on = run.filter;
    }
    let (Ok(t), Some((dist, turn, keep))) = (tanks.single(), run.view) else { return };
    // the camera sits at (sin yaw, cos yaw) from its focus (camera.rs rig_transform); the vehicle's left is its +x
    // turned by its heading
    let heading = if keep && run.frames >= WARM_FRAMES { *run.held.get_or_insert(t.heading) } else { t.heading };
    let left = Vec2::new(heading.cos(), -heading.sin());
    let fwd = Vec2::new(heading.sin(), heading.cos());
    let at = left * turn.cos() + fwd * turn.sin();
    // (`RUSTLINE_MECH_RATTI`: on the Rats' mech)
    let on = Some(()).filter(|_| std::env::var_os("RUSTLINE_MECH_RATTI").is_some()).and_then(|_| rats.iter().next()).map_or((t.pos, t.vy), |r| (r.translation.xz(), r.translation.y));
    for mut cam in &mut cams {
        cam.focus = on.0;
        cam.focus_y = on.1;
        cam.yaw = at.x.atan2(at.y);
        cam.yaw_target = cam.yaw;
        cam.dist = dist;
    }
}

/// The clock, the photos and the end.
fn film(
    mut commands: Commands,
    time: Res<Time>,
    mut run: ResMut<FilmRun>,
    mut exit: MessageWriter<AppExit>,
    tanks: Query<&Tank>,
    walkers: Query<&super::mech_walk::MechWalker>,
    (map, ramps): (Option<Res<crate::world::VoxelMap>>, Option<Res<super::ramps::RampField>>),
    (cost, mut clock): (Option<Res<super::mech_walk::WalkCost>>, Local<(Option<std::time::Instant>, Vec<f32>)>),
    muzzles: Query<(&super::vehicle_model::FxNode, &GlobalTransform)>,
) {
    run.frames += 1;
    if run.frames < WARM_FRAMES {
        return;
    }
    // the frames' true time, whatever the game's clock is told
    let now = std::time::Instant::now();
    if let Some(was) = clock.0.replace(now) {
        clock.1.push((now - was).as_secs_f32() * 1000.0);
    }
    if run.frames == WARM_FRAMES
        && let (Some(&cell), Some(map)) = (numbers("RUSTLINE_MECH_QUOTE").first().filter(|c| **c > 0.0), map.as_deref())
    {
        let side = (map.side_m() / cell) as usize;
        let rows: Vec<String> = (0..side)
            .map(|z| {
                let row: Vec<String> = (0..side)
                    .map(|x| format!("{:.2}", super::vehicle_model::walk_ground(None, Some(map), ramps.as_deref(), f32::MAX, Vec2::new(x as f32 + 0.5, z as f32 + 0.5) * cell)))
                    .collect();
                row.join(" ")
            })
            .collect();
        let _ = std::fs::write(run.dir.join("quote.txt"), rows.join("\n"));
        if let Some(r) = ramps.as_deref() {
            let rows: Vec<String> = (0..side)
                .map(|z| (0..side).map(|x| if r.surface_m(Vec2::new(x as f32 + 0.5, z as f32 + 0.5) * cell).is_some() { "1" } else { "0" }).collect::<Vec<_>>().join(" "))
                .collect();
            let _ = std::fs::write(run.dir.join("rampe.txt"), rows.join("\n"));
        }
    }
    let before = run.t;
    run.t += time.delta_secs();
    if before < 1.0
        && run.t >= 1.0
        && let Ok(t) = tanks.single()
    {
        let (fwd, left) = (Vec2::new(t.heading.sin(), t.heading.cos()), Vec2::new(t.heading.cos(), -t.heading.sin()));
        let mut said: Vec<String> = muzzles
            .iter()
            .filter(|(n, _)| n.0.starts_with("FX.muzzle") || n.0.starts_with("FX.launch.1"))
            .map(|(n, g)| {
                let d = g.translation().xz() - t.pos;
                format!("{} avanti {:.2} a sinistra {:+.2} alto {:.2}", n.0, d.dot(fwd), d.dot(left), g.translation().y - t.vy)
            })
            .collect();
        said.sort();
        println!("rustline mech bocche: {}", said.join("; "));
    }
    let walker = walkers.iter().next();
    run.miss = run.miss.max(walker.map_or(0.0, |w| w.miss_m));
    if let Some(w) = walker.filter(|w| w.sunk_m > run.sunk) {
        (run.sunk, run.sunk_point) = (w.sunk_m, w.sunk_point);
    }
    run.grazed = run.grazed.max(walker.map_or(0.0, |w| w.grazed_m));
    if (before / SAY_S).floor() != (run.t / SAY_S).floor()
        && let Ok(t) = tanks.single()
    {
        let short = walker.map_or([0.0; 2], |w| w.short_deg);
        println!(
            "rustline mech: t {:.1} pos {:.1},{:.1} alto {:.2} prua {:.0} passo {:.2} m/s pendenza {:.0} {:.0} fuori {:.3} m alzo corto {:.1} {:.1} bacino {:.2} sotto {:.3} punto {} in volo {:.3}",
            run.t,
            t.pos.x,
            t.pos.y,
            t.vy,
            t.heading.to_degrees(),
            t.speed,
            t.pitch.to_degrees(),
            t.roll.to_degrees(),
            run.miss,
            short[0],
            short[1],
            walker.map_or(0.0, |w| w.reach_m),
            run.sunk,
            run.sunk_point,
            run.grazed
        );
        run.miss = 0.0;
        (run.sunk, run.grazed) = (0.0, 0.0);
    }
    let every = numbers("RUSTLINE_MECH_FOTO").first().map_or(1, |n| *n as u32).max(1);
    if run.photos && run.shots % every == 0 {
        use bevy::render::view::screenshot::{Screenshot, save_to_disk};
        commands.spawn(Screenshot::primary_window()).observe(save_to_disk(run.dir.join(format!("f-{:04}.png", run.shots))));
    }
    run.shots += 1;
    if step_at(&run.steps, run.t).is_none() {
        if !run.photos && !clock.1.is_empty() {
            let ms = &mut clock.1;
            ms.sort_by(f32::total_cmp);
            let c = cost.as_deref().copied().unwrap_or_default();
            println!(
                "rustline mech costo: {} fotogrammi, media {:.2} ms, mediana {:.2} ms, 99° percentile {:.2} ms; {} mech a gambe nuove, camminata {:.1} µs a mech a fotogramma",
                ms.len(),
                ms.iter().sum::<f32>() / ms.len() as f32,
                ms[ms.len() / 2],
                ms[(ms.len() * 99 / 100).min(ms.len() - 1)],
                walkers.iter().count(),
                c.us / f64::from(c.walks.max(1))
            );
        }
        exit.write(AppExit::Success);
    }
}

/// `RUSTLINE_MECH_PIEDI`: every mech's feet, every frame.
fn feet(time: Res<Time>, map: Option<Res<crate::world::VoxelMap>>, ramps: Option<Res<super::ramps::RampField>>, walkers: Query<(Entity, &super::mech_walk::MechWalker, &GlobalTransform)>, nodes: Query<&GlobalTransform>) {
    for (e, w, root) in &walkers {
        let s = nodes.get(w.hull).map_or(1.0, |g| g.scale().y);
        let mut line = format!("rustline piedi: t {:.4} dt {:.4} mech {} v {:.2} fase {:.3} volo {} corpo {:.2}", time.elapsed_secs(), time.delta_secs(), e.index(), w.state.v * s, w.state.phase, u8::from(w.state.air), root.translation().y);
        for i in 0..2 {
            let Ok(p) = nodes.get(w.legs[i].bones[3].0).map(|g| g.translation()) else { continue };
            let ground = super::vehicle_model::walk_ground(None, map.as_deref(), ramps.as_deref(), f32::MAX, p.xz());
            line += &format!(" | {} {:.3} {:.3} {:.3} {:.3}", u8::from(w.state.feet[i].planted), p.x, p.z, p.y, p.y - ground);
        }
        println!("{line}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_script_reads_its_steps_and_leaves_out_what_does_not_read() {
        let steps = script("1.5,0,0,0; 3,1,-1,1;oops;2,5,0,0");
        assert_eq!(steps.len(), 3);
        assert_eq!(steps[1], Step { s: 3.0, fwd: 1.0, turn: -1.0, fast: true });
        assert_eq!(steps[2].fwd, 1.0, "a key is never more than held");
    }

    #[test]
    fn the_step_at_a_time_is_the_one_under_way_and_none_past_the_end() {
        let steps = script(SCRIPT);
        assert_eq!(steps.len(), 7);
        assert_eq!(step_at(&steps, 0.5).map(|k| k.fwd), Some(0.0));
        assert_eq!(step_at(&steps, 1.5).map(|k| (k.fwd, k.fast)), Some((1.0, false)));
        assert_eq!(step_at(&steps, 5.5).map(|k| k.fast), Some(true));
        assert_eq!(step_at(&steps, steps.iter().map(|k| k.s).sum::<f32>() + 0.01), None);
    }
}
