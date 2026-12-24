//! The mech's walk strips (the coordinator, 2026-12-23: «strisce di fotogrammi della camminata in piano piano e
//! forte, in curva, da fermo, su pendio, su macerie e in un cratere»): the viewer with `RUSTLINE_VISORE_PASSI=<folder>`
//! puts `models/ratti_mech.glb` on a ground of its own, walks it by script at exactly 60 frames a second and takes a
//! frame every [`EVERY`] frames of each walk once it is under way, from its side, with the pixel filter off
//! (`<folder>/<walk>-<nn>.png`), then exits. The ground is the same function its feet stand on ([`WalkGround`]), drawn
//! as a mesh; the walks are those of tests/walker.rs, at the game's acceleration (`tank_accel` 6 m/s², top speed
//! 7 m/s).

use std::path::PathBuf;

use bevy::{
    asset::RenderAssetUsages,
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
    render::view::screenshot::{Screenshot, save_to_disk},
};

use super::{
    pixel_units::PixelUnits,
    vehicle_model::{WalkGround, Walker},
    visore::{Orbit, StandFloor, StandRoot, Visore},
};

/// A frame taken every this many frames ...
const EVERY: u32 = 5;
/// ... this many frames in a strip.
const SHOTS: u32 = 12;
/// The game's speeding up (m/s²) and top speed (m/s): data/base/rules/tank.toml `tank_accel`, `tank_speed` ×
/// `hull_mech_speed`.
const ACCEL: f32 = 6.0;
const TOP: f32 = 7.0;

/// A walk of the strips: its name, the ground, how long before the strip starts (seconds), its speed and turn at each
/// time.
struct Walk {
    name: &'static str,
    ground: fn(Vec2) -> f32,
    stepped: bool,
    start: f32,
    speed: fn(f32) -> f32,
    turn: fn(f32) -> f32,
}

fn flat(_: Vec2) -> f32 {
    0.0
}
/// Up 25 % along +z past the first 2 m.
fn slope(p: Vec2) -> f32 {
    0.25 * (p.y.max(2.0) - 2.0)
}
/// Lumps up to 0.3 m in 0.25 m voxel steps, past the first 3 m.
fn rubble(p: Vec2) -> f32 {
    if p.y < 3.0 {
        return 0.0;
    }
    let h = 0.15 * ((1.7 * p.x).sin() * (2.3 * p.y).cos() + 1.0);
    (h / 0.25).round() * 0.25
}
/// A crater 1.5 m deep, 4 m round, at (0, 9).
fn crater(p: Vec2) -> f32 {
    -1.5 * (-(p - Vec2::new(0.0, 9.0)).length_squared() / 16.0).exp()
}

/// A turn of `w` from `t0` to `t1`, eased over a fifth of a second.
fn eased(w: f32, t0: f32, t1: f32, t: f32) -> f32 {
    let e = |x: f32| {
        let x = (x / 0.2).clamp(0.0, 1.0);
        x * x * (3.0 - 2.0 * x)
    };
    w * e(t - t0) * (1.0 - e(t - t1))
}

const WALKS: [Walk; 7] = [
    Walk { name: "piano-lento", ground: flat, stepped: false, start: 2.0, speed: |t| (ACCEL * t).min(1.5), turn: |_| 0.0 },
    Walk { name: "piano-forte", ground: flat, stepped: false, start: 2.5, speed: |t| (ACCEL * t).min(TOP), turn: |_| 0.0 },
    Walk { name: "curva", ground: flat, stepped: false, start: 2.5, speed: |t| (ACCEL * t).min(3.0), turn: |t| eased(0.45, 0.0, 99.0, t) },
    Walk { name: "da-fermo", ground: flat, stepped: false, start: 0.6, speed: |_| 0.0, turn: |t| eased(0.6, 0.3, 3.3, t) },
    Walk { name: "pendio", ground: slope, stepped: false, start: 3.0, speed: |t| (ACCEL * t).min(1.5), turn: |_| 0.0 },
    Walk { name: "macerie", ground: rubble, stepped: true, start: 3.0, speed: |t| (ACCEL * t).min(1.5), turn: |_| 0.0 },
    Walk { name: "cratere", ground: crater, stepped: false, start: 4.0, speed: |t| (ACCEL * t).min(1.5), turn: |_| 0.0 },
];

/// The strips' run: the folder, the walk under way, its time, the body's place and heading, the frames since its
/// strip began, its ground's mesh, the frames waited at the end.
#[derive(Resource)]
pub struct StripRun {
    dir: PathBuf,
    walk: usize,
    t: f32,
    at: Vec2,
    yaw: f32,
    frame: u32,
    ground: Option<Entity>,
    wait: u32,
    /// Frames waited before the first walk (the shaders built, the first frames drawn).
    warm: u32,
}

/// The viewer's walk strips (with `RUSTLINE_VISORE_PASSI`): time steps by exactly 1/60 s a frame.
pub struct WalkStripsPlugin(pub PathBuf);

impl Plugin for WalkStripsPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(std::time::Duration::from_secs_f64(1.0 / 60.0)))
            .insert_resource(WalkGround(WALKS[0].ground))
            .insert_resource(StripRun { dir: self.0.clone(), walk: 0, t: 0.0, at: Vec2::ZERO, yaw: 0.0, frame: 0, ground: None, wait: 0, warm: 0 })
            .add_systems(Update, drive_strips);
    }
}

/// A ground's mesh: `half` metres round `mid`, in cells of `cell` metres, flat-shaded; `stepped`, each cell flat at
/// the height of its middle (voxels' tops, so rubble shows its steps).
fn ground_mesh(g: fn(Vec2) -> f32, stepped: bool, mid: Vec2, half: f32, cell: f32) -> Mesh {
    let n = (2.0 * half / cell) as i32;
    let (mut pos, mut nor) = (Vec::new(), Vec::new());
    for i in 0..n {
        for j in 0..n {
            let x0 = mid.x - half + i as f32 * cell;
            let z0 = mid.y - half + j as f32 * cell;
            let c = [Vec2::new(x0, z0), Vec2::new(x0, z0 + cell), Vec2::new(x0 + cell, z0 + cell), Vec2::new(x0 + cell, z0)];
            let h = g(Vec2::new(x0 + cell * 0.5, z0 + cell * 0.5));
            let p: Vec<Vec3> = c.iter().map(|q| Vec3::new(q.x, if stepped { h } else { g(*q) }, q.y)).collect();
            for tri in [[0, 1, 2], [0, 2, 3]] {
                let (a, b, d) = (p[tri[0]], p[tri[1]], p[tri[2]]);
                let nn = (b - a).cross(d - a).normalize_or(Vec3::Y);
                for q in [a, b, d] {
                    pos.push(q.to_array());
                    nor.push(nn.to_array());
                }
            }
        }
    }
    let count = pos.len() as u32;
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, nor)
        .with_inserted_indices(Indices::U32((0..count).collect()))
}

/// Each frame: the mech's root walked by the walk's script over its ground, the camera on its side, the strip's
/// frames taken; the next walk, or the end.
#[allow(clippy::too_many_arguments)]
fn drive_strips(
    mut commands: Commands,
    mut run: ResMut<StripRun>,
    mut own: ResMut<WalkGround>,
    v: Res<Visore>,
    mut pixel: ResMut<PixelUnits>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut roots: Query<&mut Transform, (With<StandRoot>, Without<Orbit>)>,
    walkers: Query<(), With<Walker>>,
    mut floors: Query<&mut Visibility, With<StandFloor>>,
    mut cams: Query<&mut Orbit>,
    mut exit: MessageWriter<AppExit>,
) {
    pixel.on = false;
    for mut f in &mut floors {
        *f = Visibility::Hidden;
    }
    let Some(root) = v.shown.as_ref().map(|s| s.root) else { return };
    if !walkers.contains(root) {
        return; // the mech is still being read
    }
    if run.warm < 90 {
        run.warm += 1;
        return;
    }
    let Some(w) = WALKS.get(run.walk) else {
        run.wait += 1;
        if run.wait > 30 {
            println!("rustline visore: strisce della camminata in {}", run.dir.display());
            exit.write(AppExit::Success);
        }
        return;
    };
    if run.ground.is_none() {
        own.0 = w.ground;
        let mesh = meshes.add(ground_mesh(w.ground, w.stepped, Vec2::new(0.0, 8.0), 18.0, 0.25));
        let mat = materials.add(StandardMaterial { base_color: Color::srgb(0.62, 0.55, 0.42), perceptual_roughness: 1.0, reflectance: 0.0, ..default() });
        run.ground = Some(commands.spawn((Mesh3d(mesh), MeshMaterial3d(mat))).id());
        (run.t, run.at, run.yaw, run.frame) = (0.0, Vec2::ZERO, 0.0, 0);
    }
    let dt = 1.0 / 60.0;
    let (sp, tn) = ((w.speed)(run.t), (w.turn)(run.t));
    run.yaw += tn * dt;
    let dir = Vec2::new(run.yaw.sin(), run.yaw.cos());
    run.at += dir * sp * dt;
    run.t += dt;
    let (at, yaw) = (run.at, run.yaw);
    if let Ok(mut t) = roots.get_mut(root) {
        *t = Transform::from_xyz(at.x, (w.ground)(at), at.y).with_rotation(Quat::from_rotation_y(yaw));
    }
    for mut o in &mut cams {
        o.at = Vec3::new(at.x, (w.ground)(at) + 1.7, at.y);
        o.yaw = yaw + std::f32::consts::FRAC_PI_2;
        o.pitch = 0.12;
        o.dist = 17.0;
    }
    if run.t >= w.start {
        if run.frame % EVERY == 0 {
            let _ = std::fs::create_dir_all(&run.dir);
            let file = run.dir.join(format!("{}-{:02}.png", w.name, run.frame / EVERY));
            commands.spawn(Screenshot::primary_window()).observe(save_to_disk(file));
        }
        run.frame += 1;
        if run.frame >= EVERY * SHOTS {
            if let Some(g) = run.ground.take() {
                commands.entity(g).despawn();
            }
            run.walk += 1;
        }
    }
}
