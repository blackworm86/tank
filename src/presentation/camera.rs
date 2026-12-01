//! The RTS camera: a rig round a focus point on the ground. The wheel sets the distance and the distance sets the
//! pitch (close and low, far and steep, as the JS game's camera); WASD or the arrows pan, Q/E or the right mouse button
//! turn it. Rewritten from the voxel spike's camera.rs; the limits are config.js's (`[camera]` in config/game.toml).

use bevy::{
    input::mouse::{AccumulatedMouseMotion, AccumulatedMouseScroll},
    prelude::*,
};
use serde::Deserialize;

use crate::world::VoxelMap;

/// The rig's limits and speeds, from `[camera]` in config/game.toml.
#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct CameraCfg {
    /// Vertical field of view, degrees.
    pub fov_deg: f32,
    /// Nearest distance to the focus, metres.
    pub dist_min_m: f32,
    /// Farthest distance to the focus, metres.
    pub dist_max_m: f32,
    /// Pitch at the nearest zoom, degrees down from the horizon.
    pub pitch_near_deg: f32,
    /// Pitch at the farthest zoom.
    pub pitch_far_deg: f32,
    /// Where it starts: the focus as a share of the map's side (x, z).
    pub start_focus: [f32; 2],
    /// Starting yaw, degrees (0 looks north, -z).
    pub start_yaw_deg: f32,
    /// Starting distance, metres.
    pub start_dist_m: f32,
    /// Pan speed: metres a second for each metre of distance.
    pub pan_k: f32,
    /// Share of the distance one wheel notch zooms.
    pub zoom_step: f32,
    /// Turn speed with Q/E, degrees a second.
    pub turn_deg_s: f32,
    /// Turn speed with the right mouse button, degrees a pixel.
    pub turn_deg_px: f32,
}

/// The rig on the camera entity.
#[derive(Component, Clone, Debug, PartialEq)]
pub struct RtsCamera {
    /// Focus on the ground: x, z in metres (its height follows the ground).
    pub focus: Vec2,
    /// Yaw, radians (0 looks north).
    pub yaw: f32,
    /// Distance to the focus, metres.
    pub dist: f32,
}

impl RtsCamera {
    /// The starting rig for a map `side_m` metres square.
    pub fn start(cfg: &CameraCfg, side_m: f32) -> Self {
        Self {
            focus: Vec2::from(cfg.start_focus) * side_m,
            yaw: cfg.start_yaw_deg.to_radians(),
            dist: cfg.start_dist_m.clamp(cfg.dist_min_m, cfg.dist_max_m),
        }
    }

    /// Moves the focus by a screen direction (x right, y down the screen) for `dt` seconds, kept on the map.
    ///
    /// ```
    /// use bevy::math::Vec2;
    /// use rustline::presentation::camera::RtsCamera;
    /// let mut rig = RtsCamera { focus: Vec2::new(50.0, 50.0), yaw: 0.0, dist: 100.0 };
    /// rig.pan(Vec2::new(0.0, -1.0), 0.9, 1.0, 192.0); // "up" with yaw 0 is north, -z
    /// assert_eq!(rig.focus, Vec2::new(50.0, 0.0));
    /// ```
    pub fn pan(&mut self, dir: Vec2, pan_k: f32, dt: f32, side_m: f32) {
        if dir == Vec2::ZERO {
            return;
        }
        let (s, c) = self.yaw.sin_cos();
        let world = Vec2::new(dir.x * c + dir.y * s, -dir.x * s + dir.y * c).normalize();
        self.focus = (self.focus + world * pan_k * self.dist * dt).clamp(Vec2::ZERO, Vec2::splat(side_m));
    }

    /// Zooms by wheel notches (positive: closer), within the limits.
    pub fn zoom(&mut self, notches: f32, cfg: &CameraCfg) {
        if notches != 0.0 {
            self.dist = (self.dist * (1.0 - cfg.zoom_step * notches.signum())).clamp(cfg.dist_min_m, cfg.dist_max_m);
        }
    }
}

/// Pitch in radians for a distance: from the near pitch at the nearest zoom to the far pitch at the farthest.
pub fn pitch_for(cfg: &CameraCfg, dist: f32) -> f32 {
    let t = ((dist - cfg.dist_min_m) / (cfg.dist_max_m - cfg.dist_min_m)).clamp(0.0, 1.0);
    (cfg.pitch_near_deg + (cfg.pitch_far_deg - cfg.pitch_near_deg) * t).to_radians()
}

/// The camera transform of a rig whose focus stands `ground_y` metres high.
pub fn rig_transform(cfg: &CameraCfg, rig: &RtsCamera, ground_y: f32) -> Transform {
    let pitch = pitch_for(cfg, rig.dist);
    let focus = Vec3::new(rig.focus.x, ground_y, rig.focus.y);
    // yaw 0 looks north (-z): the camera sits south of the focus
    let back = Vec3::new(rig.yaw.sin() * pitch.cos(), pitch.sin(), rig.yaw.cos() * pitch.cos());
    Transform::from_translation(focus + back * rig.dist).looking_at(focus, Vec3::Y)
}

/// Keyboard and mouse move the rig.
pub fn rts_control(
    cfg: Res<crate::config::GameConfig>,
    map: Res<VoxelMap>,
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    buttons: Res<ButtonInput<MouseButton>>,
    motion: Res<AccumulatedMouseMotion>,
    scroll: Res<AccumulatedMouseScroll>,
    mut q: Query<&mut RtsCamera>,
) {
    let c = &cfg.camera;
    let dt = time.delta_secs();
    let axis = |neg: [KeyCode; 2], pos: [KeyCode; 2]| {
        f32::from(u8::from(keys.any_pressed(pos))) - f32::from(u8::from(keys.any_pressed(neg)))
    };
    let dir = Vec2::new(
        axis([KeyCode::KeyA, KeyCode::ArrowLeft], [KeyCode::KeyD, KeyCode::ArrowRight]),
        axis([KeyCode::KeyW, KeyCode::ArrowUp], [KeyCode::KeyS, KeyCode::ArrowDown]),
    );
    let mut turn = axis([KeyCode::KeyQ, KeyCode::KeyQ], [KeyCode::KeyE, KeyCode::KeyE]) * c.turn_deg_s * dt;
    if buttons.pressed(MouseButton::Right) {
        turn += motion.delta.x * c.turn_deg_px;
    }
    for mut rig in &mut q {
        rig.pan(dir, c.pan_k, dt, map.side_m());
        rig.zoom(scroll.delta.y, c);
        rig.yaw += turn.to_radians();
    }
}

/// The rig sets the camera transform every frame.
pub fn rts_apply(cfg: Res<crate::config::GameConfig>, map: Res<VoxelMap>, mut q: Query<(&RtsCamera, &mut Transform)>) {
    for (rig, mut t) in &mut q {
        *t = rig_transform(&cfg.camera, rig, map.height_at(rig.focus.x, rig.focus.y));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cfg() -> CameraCfg {
        let all: toml::Table = toml::from_str(include_str!("../../config/game.toml")).unwrap();
        all["camera"].clone().try_into().unwrap()
    }

    #[test]
    fn pitch_follows_the_zoom_between_its_limits() {
        let c = cfg();
        assert!((pitch_for(&c, c.dist_min_m) - c.pitch_near_deg.to_radians()).abs() < 1e-6);
        assert!((pitch_for(&c, c.dist_max_m) - c.pitch_far_deg.to_radians()).abs() < 1e-6);
        assert!((pitch_for(&c, c.dist_max_m * 10.0) - c.pitch_far_deg.to_radians()).abs() < 1e-6);
    }

    #[test]
    fn zoom_stays_within_its_limits() {
        let c = cfg();
        let mut rig = RtsCamera { focus: Vec2::ZERO, yaw: 0.0, dist: c.dist_min_m };
        rig.zoom(1.0, &c);
        assert_eq!(rig.dist, c.dist_min_m);
        for _ in 0..100 {
            rig.zoom(-1.0, &c);
        }
        assert_eq!(rig.dist, c.dist_max_m);
    }

    #[test]
    fn panning_keeps_the_focus_on_the_map() {
        let mut rig = RtsCamera { focus: Vec2::new(5.0, 5.0), yaw: 0.0, dist: 100.0 };
        rig.pan(Vec2::new(-1.0, -1.0), 1.0, 10.0, 192.0);
        assert_eq!(rig.focus, Vec2::ZERO);
    }

    #[test]
    fn panning_follows_the_yaw() {
        // Yaw 90 degrees: the camera sits east of the focus and looks west (-x), so "up" moves the focus to -x.
        let mut rig = RtsCamera { focus: Vec2::new(100.0, 100.0), yaw: std::f32::consts::FRAC_PI_2, dist: 10.0 };
        rig.pan(Vec2::new(0.0, -1.0), 1.0, 1.0, 192.0);
        assert!((rig.focus - Vec2::new(90.0, 100.0)).length() < 1e-4, "{:?}", rig.focus);
    }

    #[test]
    fn the_camera_looks_at_its_focus_from_its_distance() {
        let c = cfg();
        let rig = RtsCamera { focus: Vec2::new(40.0, 60.0), yaw: 0.3, dist: 80.0 };
        let t = rig_transform(&c, &rig, 7.0);
        let focus = Vec3::new(40.0, 7.0, 60.0);
        assert!((t.translation.distance(focus) - 80.0).abs() < 1e-3);
        assert!(t.forward().dot((focus - t.translation).normalize()) > 0.9999);
    }

    #[test]
    fn the_start_is_inside_the_map_and_the_zoom_limits() {
        let c = cfg();
        let rig = RtsCamera::start(&c, 192.0);
        assert!(rig.focus.min_element() >= 0.0 && rig.focus.max_element() <= 192.0);
        assert!(rig.dist >= c.dist_min_m && rig.dist <= c.dist_max_m);
    }
}
