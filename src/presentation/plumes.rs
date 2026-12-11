//! Fire and smoke as volumes (prototype, reports/Fuoco e fumo realistici.md): each burning thing is a plume, a
//! column or a ball of density and heat the voxel shader ray-marches (voxel_env_world.wesl `plumes_march`): the heat
//! glows with a blackbody colour, the smoke is black or white by its albedo, lit by the sun on one side and dark on
//! the other, and shades the ground under it.
//!
//! This first step is a lab: `RUSTLINE_PLUME_LAB=fusto|napalm|getto|mezzo|fienile|esplosioni|peggiore` lays the plumes of one
//! case a few metres from where the camera looks, so they can be seen and their cost measured against the same run
//! without them. The game's own fires do not feed it yet.

use bevy::prelude::*;

use super::{
    aids::{SmokeXrayMat, SmokeXrayMaterial},
    camera::RtsCamera,
    plumes_pass::PlumeView,
    voxel_render::VoxelMaterial,
};
use crate::world::VoxelMap;

/// The most plumes the shader takes (three rows each in `VoxelParams::plumes`).
pub const MAX_PLUMES: usize = 64;

/// A column (rising from `base`) or a ball (around `base`) of smoke and heat.
#[derive(Clone, Copy, Debug)]
pub struct Plume {
    /// Its foot (a column) or its middle (a ball), metres.
    pub base: Vec3,
    /// Its radius at the foot (a column; it widens upward) or its radius (a ball), metres.
    pub r: f32,
    /// A column's height, metres.
    pub h: f32,
    /// A ball, not a column.
    pub ball: bool,
    /// A stroke instead: a tube of radius `r` from `base` to `base + seg` (zero: not a stroke).
    pub seg: Vec3,
    /// How hot, 0 (smoke only) to about 1.5 (white-hot).
    pub heat: f32,
    /// How white its smoke, 0 (oily black) to 1 (steam white).
    pub albedo: f32,
    /// How dense its smoke.
    pub density: f32,
    /// Where the wind takes its top, metres sideways.
    pub wind: Vec2,
    /// Its noise's seed.
    pub seed: f32,
}

impl Plume {
    fn rows(&self) -> [Vec4; 3] {
        if self.seg != Vec3::ZERO {
            return [
                self.base.extend(self.r),
                Vec4::new(self.seg.y, 2.0, self.heat, self.albedo),
                Vec4::new(self.seg.x, self.seg.z, self.density, self.seed),
            ];
        }
        [
            self.base.extend(self.r),
            Vec4::new(self.h, if self.ball { 1.0 } else { 0.0 }, self.heat, self.albedo),
            Vec4::new(self.wind.x, self.wind.y, self.density, self.seed),
        ]
    }
}

/// The plumes drawn this frame.
#[derive(Resource, Default, Debug)]
pub struct Plumes(pub Vec<Plume>);

/// The lab's case and where it stands.
#[derive(Resource, Debug)]
struct Lab {
    case: String,
    at: Option<Vec3>,
    frames: Vec<f32>,
}

/// A fire with its smoke over it: the flames (`r`, `h`) and a column of smoke `smoke_h` tall.
#[allow(clippy::too_many_arguments)]
fn fire(out: &mut Vec<Plume>, at: Vec3, r: f32, h: f32, heat: f32, smoke_h: f32, albedo: f32, density: f32, wind: Vec2, seed: f32) {
    out.push(Plume { base: at, r, h, ball: false, seg: Vec3::ZERO, heat, albedo, density: density * 0.35, wind: wind * 0.1, seed });
    out.push(Plume { base: at + Vec3::Y * h * 0.6, r: r * 1.1, h: smoke_h, ball: false, seg: Vec3::ZERO, heat: heat * 0.08, albedo, density, wind, seed: seed + 7.0 });
}

/// The flamethrower's jet from `from` toward `to`: a stream of burning fuel along its ballistic arc, strokes from knot
/// to knot, thin and white-hot at the nozzle, wider, cooler and smokier as it flies; a pool burning where it lands.
/// The fuel's flow is the noise running along each stroke (post_fx_plumes.wesl).
fn jet(out: &mut Vec<Plume>, from: Vec3, to: Vec3, t: f32, seed: f32) {
    let flight = 0.9;
    let g = Vec3::new(0.0, -9.8, 0.0);
    let v = (to - from - 0.5 * g * flight * flight) / flight;
    // the stream sways as the nozzle is swung and the fuel breaks up: more toward its end
    let side = (to - from).cross(Vec3::Y).normalize_or_zero();
    let at = |f: f32| {
        let s = f * flight;
        let sway = side * (t * 7.0 + f * 6.0).sin() * 0.35 * f + Vec3::Y * (t * 5.0 + f * 9.0).cos() * 0.2 * f;
        from + v * s + 0.5 * g * s * s + sway
    };
    let n = 7;
    for k in 0..n {
        let (f0, f1) = (k as f32 / n as f32, (k + 1) as f32 / n as f32);
        let age = (f0 + f1) * 0.5;
        let a = at(f0);
        out.push(Plume {
            base: a,
            r: 0.18 + 0.85 * age,
            h: 0.0,
            ball: false,
            seg: at(f1) - a,
            heat: 1.5 - 0.6 * age,
            albedo: 0.08,
            density: 0.25 + 0.6 * age,
            wind: Vec2::ZERO,
            seed: seed + k as f32,
        });
    }
    fire(out, to, 1.6, 1.4, 1.1, 12.0, 0.08, 1.0, Vec2::new(2.0, 1.0), seed + 20.0);
}

/// An explosion `age` seconds old: a fireball swelling, rising and cooling into black smoke, four puffs bursting out
/// of it so it is not a sphere, and three of dust rolling out along the ground and settling.
fn blast(out: &mut Vec<Plume>, at: Vec3, age: f32, seed: f32) {
    let r = 4.5 * (1.0 - (-age * 3.5).exp()) + 0.3;
    let heat = (1.6 - age * 1.3).max(0.0);
    let mid = at + Vec3::Y * (1.0 + age * 2.5);
    let ball = |base: Vec3, r: f32, heat: f32, albedo: f32, density: f32, seed: f32| Plume {
        base,
        r,
        h: 0.0,
        ball: true,
        seg: Vec3::ZERO,
        heat,
        albedo,
        density,
        wind: Vec2::ZERO,
        seed,
    };
    out.push(ball(mid, r, heat, 0.12, 0.5 + age * 0.3, seed));
    for k in 0..4 {
        let a = seed * 2.4 + k as f32 * 1.57 + (seed * 7.1 + k as f32).sin() * 0.5;
        let dir = Vec3::new(a.cos(), 0.45 + 0.35 * (seed + k as f32 * 1.3).sin(), a.sin()).normalize();
        out.push(ball(mid + dir * r * 0.45, r * 0.7, heat * 0.5, 0.12, 0.55 + age * 0.3, seed + 1.0 + k as f32));
    }
    let settle = (1.0 - age / 3.0).max(0.0);
    for k in 0..3 {
        let b = seed * 1.7 + k as f32 * 2.09;
        let reach = r * (0.9 + 0.5 * age.min(1.0));
        let q = at + Vec3::new(b.cos() * reach, 0.6, b.sin() * reach);
        out.push(ball(q, 0.8 + 2.5 * (1.0 - (-age * 2.0).exp()), 0.0, 0.55, 0.22 * settle, seed + 10.0 + k as f32));
    }
}

/// The lab's plumes for its case at `at` (the ground's height `g` at each place), at time `t`.
fn lab_plumes(case: &str, at: Vec3, t: f32, g: &dyn Fn(Vec2) -> f32) -> Vec<Plume> {
    let mut out = Vec::new();
    let p = |dx: f32, dz: f32| {
        let q = at.xz() + Vec2::new(dx, dz);
        Vec3::new(q.x, g(q), q.y)
    };
    let barrel = |out: &mut Vec<Plume>, q: Vec3, s: f32| fire(out, q + Vec3::Y * 0.9, 0.35, 1.6, 1.0, 10.0, 0.12, 0.6, Vec2::new(1.5, 0.8), s);
    let napalm = |out: &mut Vec<Plume>, q: Vec3, s: f32| fire(out, q, 2.2, 1.8, 1.15, 20.0, 0.06, 1.1, Vec2::new(3.0, 1.5), s);
    let vehicle = |out: &mut Vec<Plume>, q: Vec3, s: f32| fire(out, q + Vec3::Y * 1.2, 1.3, 2.8, 0.95, 26.0, 0.05, 1.3, Vec2::new(5.0, 2.0), s);
    let barn = |out: &mut Vec<Plume>, q: Vec3, s: f32| fire(out, q, 2.4, 3.5, 0.85, 22.0, 0.85, 0.8, Vec2::new(4.0, 2.0), s);
    match case {
        "fusto" => barrel(&mut out, p(4.0, 0.0), 1.0),
        "napalm" => napalm(&mut out, p(4.0, 2.0), 2.0),
        "getto" => jet(&mut out, p(-7.0, -3.0) + Vec3::Y * 1.4, p(6.0, 3.0), t, 3.0),
        "mezzo" => vehicle(&mut out, p(4.0, -2.0), 4.0),
        "fienile" => barn(&mut out, p(5.0, 3.0), 5.0),
        "nessuno" => {}
        "esplosioni" => {
            for (k, (dx, dz)) in [(6.0, 0.0), (-6.0, 7.0), (9.0, -8.0)].into_iter().enumerate() {
                blast(&mut out, p(dx, dz), (t + k as f32) % 3.0, 50.0 + k as f32);
            }
        }
        _ => {
            // the worst case: eight fires of every kind, three blasts one after another, the jet
            barrel(&mut out, p(-10.0, -8.0), 11.0);
            barrel(&mut out, p(-12.0, 6.0), 12.0);
            napalm(&mut out, p(9.0, -9.0), 13.0);
            vehicle(&mut out, p(12.0, 4.0), 14.0);
            vehicle(&mut out, p(-4.0, 12.0), 15.0);
            barn(&mut out, p(2.0, -14.0), 16.0);
            barn(&mut out, p(-15.0, -2.0), 17.0);
            napalm(&mut out, p(15.0, 12.0), 18.0);
            for k in 0..3 {
                let age = (t + k as f32) % 3.0;
                blast(&mut out, p(-3.0 + k as f32 * 5.0, -4.0 + k as f32 * 2.0), age, 30.0 + k as f32);
            }
            let mut j = Vec::new();
            jet(&mut j, p(-6.0, 2.0) + Vec3::Y * 1.4, p(4.0, 7.0), t, 40.0);
            let room = MAX_PLUMES.saturating_sub(out.len());
            out.extend(j.into_iter().take(room));
        }
    }
    out.truncate(MAX_PLUMES);
    out
}

/// The lab, from `RUSTLINE_PLUME_LAB`: its plumes laid where the camera looks once the map stands.
fn run_lab(time: Res<Time>, lab: Option<ResMut<Lab>>, map: Option<Res<VoxelMap>>, rigs: Query<&RtsCamera>, mut plumes: ResMut<Plumes>) {
    let (Some(mut lab), Some(map)) = (lab, map) else { return };
    // the measure: every 300 frames, their mean and their 99th percentile on stderr
    lab.frames.push(time.delta_secs() * 1000.0);
    if lab.frames.len() == 300 {
        let mut v = std::mem::take(&mut lab.frames);
        v.sort_by(f32::total_cmp);
        let mean = v.iter().sum::<f32>() / v.len() as f32;
        eprintln!("plume lab {}: {mean:.2} ms mean, {:.2} ms p99", lab.case, v[296]);
    }
    // where the camera looks now: the shot runs move the camera after the map stands
    let Ok(rig) = rigs.single() else { return };
    let f = rig.focus;
    lab.at = Some(Vec3::new(f.x, map.height_at(f.x, f.y), f.y));
    let at = lab.at.expect("set above");
    let g = |q: Vec2| map.height_at(q.x, q.y);
    plumes.0 = lab_plumes(&lab.case, at, time.elapsed_secs(), &g);
}

/// Each frame: the plumes into the voxel material, and their flames' light into the lamps the fires leave free.
#[allow(clippy::type_complexity)]
fn feed(
    mut commands: Commands,
    time: Res<Time>,
    plumes: Res<Plumes>,
    boxes: Query<&MeshMaterial3d<VoxelMaterial>>,
    mut materials: ResMut<Assets<VoxelMaterial>>,
    mut cams: Query<(Entity, &Camera, &GlobalTransform, Option<&mut PlumeView>), With<RtsCamera>>,
    smoke: Option<Res<SmokeXrayMat>>,
    mut smoke_mats: ResMut<Assets<SmokeXrayMaterial>>,
    mut was: Local<usize>,
) {
    let n = plumes.0.len().min(MAX_PLUMES);
    if n == 0 && *was == 0 {
        return;
    }
    *was = n;
    let Ok(handle) = boxes.single() else { return };
    let Some(mut m) = materials.get_mut(&handle.0) else { return };
    for (i, p) in plumes.0.iter().take(n).enumerate() {
        m.params.plumes[i * 3..i * 3 + 3].copy_from_slice(&p.rows());
    }
    m.params.plume_n = Vec4::new(n as f32, 0.0, 0.0, 0.0);
    // our units' green twins where the smoke hides them (aids.rs SmokeXrayMaterial)
    if let Some(sm) = smoke.as_ref().and_then(|h| smoke_mats.get_mut(&h.0)) {
        let mut sm = sm;
        sm.p.count.x = n as f32;
        sm.p.plumes = m.params.plumes;
    }
    // the fullscreen pass's view of them (plumes_pass.rs): drawn over the units too
    for (e, cam, at, view) in &mut cams {
        let clip_from_world = cam.clip_from_view() * at.to_matrix().inverse();
        let v = PlumeView {
            world_from_clip: clip_from_world.inverse(),
            cam: at.translation().extend(time.elapsed_secs_wrapped()),
            sun: m.params.sun.truncate().extend(0.0),
            sun_light: m.params.sun_light,
            hemi_sky: m.params.hemi_sky,
            count: Vec4::new(n as f32, 0.0, 0.0, 0.0),
            plumes: m.params.plumes,
        };
        match view {
            Some(mut old) => *old = v,
            None => {
                commands.entity(e).insert(v);
            }
        }
    }
    let mut hot: Vec<&Plume> = plumes.0.iter().filter(|p| p.heat > 0.5 && !p.ball).collect();
    hot.sort_by(|a, b| (b.heat * b.r).total_cmp(&(a.heat * a.r)));
    let free: Vec<usize> = (0..4).filter(|i| m.params.lamps[i * 2 + 1].truncate() == Vec3::ZERO).collect();
    for (i, p) in free.into_iter().zip(hot) {
        let flicker = 0.85 + 0.15 * (p.seed * 13.0 + p.base.x).sin();
        m.params.lamps[i * 2] = (p.base + Vec3::Y * (p.h * 0.4 + 0.5)).extend(8.0 + p.r * 4.0);
        m.params.lamps[i * 2 + 1] = (Vec3::new(1.0, 0.45, 0.12) * 2.2 * p.heat * flicker).extend(0.0);
    }
}

/// The lab's film (`RUSTLINE_PLUME_VIDEO=<folder>`): time steps a fixed 1/30 s a frame, the camera comes close, and
/// after a warm-up each frame goes to `<folder>/f0000.png`...; the run ends when the last is written.
#[derive(Resource, Debug)]
struct Film {
    dir: std::path::PathBuf,
    frame: u32,
}

/// Frames of warm-up (the map stands, the fires catch), then frames filmed (30 a second), then frames to let the last
/// screenshots reach the disk.
const FILM_WARM: u32 = 90;
const FILM_FRAMES: u32 = 240;
const FILM_TAIL: u32 = 40;

fn film(mut commands: Commands, film: Option<ResMut<Film>>, mut rigs: Query<&mut RtsCamera>, mut exit: MessageWriter<AppExit>) {
    use bevy::render::view::screenshot::{Screenshot, save_to_disk};
    let Some(mut film) = film else { return };
    film.frame += 1;
    if let Ok(mut rig) = rigs.single_mut() {
        rig.dist = 34.0;
    }
    let k = film.frame.saturating_sub(FILM_WARM);
    if film.frame > FILM_WARM && k <= FILM_FRAMES {
        let path = film.dir.join(format!("f{:04}.png", k - 1));
        commands.spawn(Screenshot::primary_window()).observe(save_to_disk(path));
    }
    if k > FILM_FRAMES + FILM_TAIL {
        exit.write(AppExit::Success);
    }
}

/// The plumes, and the lab when `RUSTLINE_PLUME_LAB` names a case.
pub struct PlumesPlugin;

impl Plugin for PlumesPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Plumes>();
        if let Ok(case) = std::env::var("RUSTLINE_PLUME_LAB") {
            app.insert_resource(Lab { case, at: None, frames: Vec::new() });
            if let Some(dir) = std::env::var_os("RUSTLINE_PLUME_VIDEO") {
                let dir = std::path::PathBuf::from(dir);
                let _ = std::fs::create_dir_all(&dir);
                app.insert_resource(Film { dir, frame: 0 })
                    .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(std::time::Duration::from_secs_f64(1.0 / 30.0)))
                    .add_systems(Update, film);
            }
        }
        app.add_systems(Update, (run_lab, feed).chain().after(super::glow::light_lamps));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_case_fits_the_shader() {
        for case in ["fusto", "napalm", "getto", "mezzo", "fienile", "esplosioni", "peggiore"] {
            for t in [0.0, 1.3, 2.9] {
                let v = lab_plumes(case, Vec3::ZERO, t, &|_| 0.0);
                assert!(!v.is_empty() && v.len() <= MAX_PLUMES, "{case}: {}", v.len());
                assert!(v.iter().all(|p| p.r > 0.0 && p.density > 0.0), "{case}");
            }
        }
    }

    #[test]
    fn a_blast_swells_and_cools() {
        let (mut a, mut b) = (Vec::new(), Vec::new());
        blast(&mut a, Vec3::ZERO, 0.1, 0.0);
        blast(&mut b, Vec3::ZERO, 1.5, 0.0);
        assert!(b[0].r > a[0].r && b[0].heat < a[0].heat);
    }
}
