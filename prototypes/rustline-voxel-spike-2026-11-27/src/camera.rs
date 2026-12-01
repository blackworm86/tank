// PROTOTYPE - NOT FOR PRODUCTION
// S2.3, the RTS camera (PLAN.md S2): a rig round a focus point on the ground. Zoom sets the distance (35-160 m) and
// the distance sets the pitch (33 degrees close, 56 far), as in the JS game's camera. WASD or arrows pan, the wheel
// zooms, Q/E or the right mouse button turn it. The measured views of spike.toml [[view]] drive the same rig.

use bevy::{
    input::mouse::{AccumulatedMouseMotion, AccumulatedMouseScroll},
    prelude::*,
};
use serde::Deserialize;

/// The rig's limits and speeds, from spike.toml `[camera]`.
#[derive(Deserialize, Clone, Debug)]
pub struct CameraCfg {
    pub fov_deg: f32,
    pub dist_min_m: f32,
    pub dist_max_m: f32,
    /// Pitch (degrees down from the horizon) at the nearest and at the farthest zoom.
    pub pitch_near_deg: f32,
    pub pitch_far_deg: f32,
    /// Where it starts: focus (x, z in metres), yaw (degrees, 0 = looking north) and distance.
    pub start_focus_m: [f32; 2],
    pub start_yaw_deg: f32,
    pub start_dist_m: f32,
    /// Pan speed: metres a second for each metre of distance.
    pub pan_k: f32,
    /// Share of the distance one wheel notch zooms.
    pub zoom_step: f32,
    /// Turn speed with Q/E (degrees a second) and with the mouse (degrees a pixel).
    pub turn_deg_s: f32,
    pub turn_deg_px: f32,
}

/// A measured view (spike.toml `[[view]]`).
#[derive(Deserialize, Clone, Debug)]
pub struct ViewCfg {
    pub name: String,
    pub focus_m: [f32; 2],
    pub yaw_deg: f32,
    pub dist_m: f32,
    pub screenshot: String,
}

/// The measured camera flight of S2.4 (spike.toml `[flight]`): keyframes the rig passes through in time.
#[derive(Deserialize, Clone, Debug)]
pub struct FlightCfg {
    pub enabled: bool,
    pub duration_s: f32,
    /// One row per measured frame: time, frame ms, GPU ms, focus, distance.
    pub frames_tsv: String,
    #[serde(default)]
    pub shot: Vec<ShotCfg>,
    pub key: Vec<KeyCfg>,
}

#[derive(Deserialize, Clone, Debug)]
pub struct ShotCfg {
    pub t_s: f32,
    pub path: String,
}

#[derive(Deserialize, Clone, Debug)]
pub struct KeyCfg {
    pub t_s: f32,
    pub focus_m: [f32; 2],
    pub yaw_deg: f32,
    pub dist_m: f32,
}

/// The rig at time t of a flight: eased between the two keyframes round t, held at the ends.
pub fn flight_at(keys: &[KeyCfg], t: f32) -> RtsCamera {
    let rig = |k: &KeyCfg| RtsCamera { focus: Vec2::from(k.focus_m), yaw: k.yaw_deg.to_radians(), dist: k.dist_m };
    let Some(first) = keys.first() else { return RtsCamera { focus: Vec2::ZERO, yaw: 0.0, dist: 90.0 } };
    if t <= first.t_s {
        return rig(first);
    }
    for w in keys.windows(2) {
        let (a, b) = (&w[0], &w[1]);
        if t <= b.t_s {
            let u = ((t - a.t_s) / (b.t_s - a.t_s).max(1e-6)).clamp(0.0, 1.0);
            let e = u * u * (3.0 - 2.0 * u);
            let (ra, rb) = (rig(a), rig(b));
            return RtsCamera {
                focus: ra.focus.lerp(rb.focus, e),
                yaw: ra.yaw + (rb.yaw - ra.yaw) * e,
                dist: ra.dist + (rb.dist - ra.dist) * e,
            };
        }
    }
    rig(keys.last().unwrap())
}

/// The rig on the camera entity.
#[derive(Component, Clone, Debug)]
pub struct RtsCamera {
    /// Focus on the ground: x, z in metres (y follows the ground).
    pub focus: Vec2,
    pub yaw: f32,
    pub dist: f32,
}

/// The ground height per voxel column, for the focus point (copied from the voxel world).
#[derive(Resource, Clone)]
pub struct HeightMap {
    pub nx: usize,
    pub nz: usize,
    pub voxel_m: f32,
    pub h: Vec<u16>,
}

impl HeightMap {
    /// Ground height in metres under (x, z) metres, clamped to the map.
    pub fn at(&self, x: f32, z: f32) -> f32 {
        let ix = ((x / self.voxel_m) as isize).clamp(0, self.nx as isize - 1) as usize;
        let iz = ((z / self.voxel_m) as isize).clamp(0, self.nz as isize - 1) as usize;
        self.h[ix + self.nx * iz] as f32 * self.voxel_m
    }
}

/// Pitch in radians for a distance: linear from pitch_near at dist_min to pitch_far at dist_max.
pub fn pitch_for(cfg: &CameraCfg, dist: f32) -> f32 {
    let t = ((dist - cfg.dist_min_m) / (cfg.dist_max_m - cfg.dist_min_m)).clamp(0.0, 1.0);
    (cfg.pitch_near_deg + (cfg.pitch_far_deg - cfg.pitch_near_deg) * t).to_radians()
}

/// The camera transform for a rig.
pub fn rig_transform(cfg: &CameraCfg, rig: &RtsCamera, hm: &HeightMap) -> Transform {
    let pitch = pitch_for(cfg, rig.dist);
    let focus = Vec3::new(rig.focus.x, hm.at(rig.focus.x, rig.focus.y), rig.focus.y);
    // yaw 0 looks north (-z): the camera sits south of the focus.
    let back = Vec3::new(rig.yaw.sin() * pitch.cos(), pitch.sin(), rig.yaw.cos() * pitch.cos());
    Transform::from_translation(focus + back * rig.dist).looking_at(focus, Vec3::Y)
}

impl RtsCamera {
    pub fn from_view(v: &ViewCfg) -> Self {
        Self { focus: Vec2::from(v.focus_m), yaw: v.yaw_deg.to_radians(), dist: v.dist_m }
    }
}

/// Keyboard and mouse move the rig.
pub fn rts_control(
    cfg: Res<crate::SpikeConfig>,
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    buttons: Res<ButtonInput<MouseButton>>,
    motion: Res<AccumulatedMouseMotion>,
    scroll: Res<AccumulatedMouseScroll>,
    hm: Res<HeightMap>,
    mut q: Query<&mut RtsCamera>,
) {
    let c = &cfg.camera;
    let dt = time.delta_secs();
    for mut rig in &mut q {
        let mut pan = Vec2::ZERO;
        if keys.any_pressed([KeyCode::KeyW, KeyCode::ArrowUp]) { pan.y -= 1.0; }
        if keys.any_pressed([KeyCode::KeyS, KeyCode::ArrowDown]) { pan.y += 1.0; }
        if keys.any_pressed([KeyCode::KeyA, KeyCode::ArrowLeft]) { pan.x -= 1.0; }
        if keys.any_pressed([KeyCode::KeyD, KeyCode::ArrowRight]) { pan.x += 1.0; }
        if pan != Vec2::ZERO {
            // Screen directions turned by the yaw: up on screen is away from the camera.
            let (s, co) = rig.yaw.sin_cos();
            let world = Vec2::new(pan.x * co + pan.y * s, -pan.x * s + pan.y * co);
            let step = world.normalize() * c.pan_k * rig.dist * dt;
            rig.focus += step;
            rig.focus.x = rig.focus.x.clamp(0.0, hm.nx as f32 * hm.voxel_m);
            rig.focus.y = rig.focus.y.clamp(0.0, hm.nz as f32 * hm.voxel_m);
        }
        if scroll.delta.y != 0.0 {
            rig.dist = (rig.dist * (1.0 - c.zoom_step * scroll.delta.y.signum())).clamp(c.dist_min_m, c.dist_max_m);
        }
        let mut turn = 0.0;
        if keys.pressed(KeyCode::KeyQ) { turn -= c.turn_deg_s * dt; }
        if keys.pressed(KeyCode::KeyE) { turn += c.turn_deg_s * dt; }
        if buttons.pressed(MouseButton::Right) { turn += motion.delta.x * c.turn_deg_px; }
        rig.yaw += turn.to_radians();
    }
}

/// The rig sets the camera transform every frame.
pub fn rts_apply(cfg: Res<crate::SpikeConfig>, hm: Res<HeightMap>, mut q: Query<(&RtsCamera, &mut Transform)>) {
    for (rig, mut t) in &mut q {
        *t = rig_transform(&cfg.camera, rig, &hm);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cfg() -> CameraCfg {
        CameraCfg {
            fov_deg: 32.0, dist_min_m: 35.0, dist_max_m: 160.0, pitch_near_deg: 33.0, pitch_far_deg: 56.0,
            start_focus_m: [0.0, 0.0], start_yaw_deg: 0.0, start_dist_m: 90.0, pan_k: 1.0, zoom_step: 0.1,
            turn_deg_s: 90.0, turn_deg_px: 0.25,
        }
    }

    #[test]
    fn pitch_follows_zoom() {
        let c = cfg();
        assert!((pitch_for(&c, 35.0).to_degrees() - 33.0).abs() < 1e-4);
        assert!((pitch_for(&c, 160.0).to_degrees() - 56.0).abs() < 1e-4);
        assert!((pitch_for(&c, 10.0).to_degrees() - 33.0).abs() < 1e-4, "clamped below");
        assert!((pitch_for(&c, 97.5).to_degrees() - 44.5).abs() < 1e-3);
    }

    #[test]
    fn flight_passes_through_its_keys() {
        let k = |t: f32, x: f32, d: f32| KeyCfg { t_s: t, focus_m: [x, 0.0], yaw_deg: 0.0, dist_m: d };
        let keys = vec![k(0.0, 0.0, 40.0), k(10.0, 100.0, 160.0), k(20.0, 50.0, 40.0)];
        assert_eq!(flight_at(&keys, -1.0).focus.x, 0.0);
        assert_eq!(flight_at(&keys, 10.0).focus.x, 100.0);
        assert!((flight_at(&keys, 5.0).focus.x - 50.0).abs() < 1e-4, "half way, eased symmetric");
        assert_eq!(flight_at(&keys, 30.0).dist, 40.0, "held at the end");
    }

    #[test]
    fn camera_sits_at_distance_and_looks_at_focus() {
        let c = cfg();
        let hm = HeightMap { nx: 4, nz: 4, voxel_m: 1.0, h: vec![10; 16] };
        let rig = RtsCamera { focus: Vec2::new(2.0, 2.0), yaw: 0.0, dist: 50.0 };
        let t = rig_transform(&c, &rig, &hm);
        let focus = Vec3::new(2.0, 10.0, 2.0);
        assert!((t.translation.distance(focus) - 50.0).abs() < 1e-3);
        assert!(t.translation.z > focus.z, "yaw 0: the camera is south of the focus");
        let fwd = t.forward().as_vec3();
        assert!(fwd.dot((focus - t.translation).normalize()) > 0.9999);
    }
}
