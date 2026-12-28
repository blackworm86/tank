//! The RTS camera: a rig round a focus point. The wheel sets the distance and the distance sets the pitch (close and
//! low, far and steep, as the JS game's camera); Q and E turn it a quarter. In P2 the focus follows the tank with a
//! look toward the mouse (js/systems/play.js @2d9cd4d): WASD drive the tank, not the camera. Rewritten from the voxel
//! spike's camera.rs; the limits are config.js's (`[camera]` in config/game.toml).

use bevy::{input::mouse::AccumulatedMouseScroll, prelude::*};
use serde::Deserialize;

use crate::systems::{PlayerControls, TankPrev, tank::Tank};

/// The camera's shake (js play.js `cam.shake`, view.js), `[camera_shake]` in config/game.toml.
#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct ShakeCfg {
    /// The full shake, metres either way (js `tune.shake`, data `effects.shake`).
    pub shake_m: f32,
    /// What is left of it after a 60th of a second (js play.js: `cam.shake *= 0.9` a frame).
    pub fade: f32,
    /// The gun's shot, a share of the full (js tank.js:265).
    pub gun_k: f32,
    /// A burst shakes less with its distance from the tank, to none at this many metres (js combat.js:102) ...
    pub blast_near_m: f32,
    /// ... and a small one (a rocket's) by this share of a shell's.
    pub small_k: f32,
    /// The tank hit: a share of the full for each this many points of damage ...
    pub hurt_per: f32,
    /// ... at most this share (js combat.js:45: `min(1.6, amt / 30)`).
    pub hurt_max: f32,
    /// A storey crushing the one under it, a share of the full ... (js structs.js:772)
    pub storey_k: f32,
    /// ... less with its distance from the tank, to none at this many metres.
    pub storey_near_m: f32,
}

/// How hard the camera shakes now, metres; it fades by itself.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct CamShake {
    /// The shake, metres either way.
    pub amount: f32,
}

impl CamShake {
    /// A jolt: the shake becomes at least `m` (js `cam.shake = Math.max(cam.shake, ...)`).
    pub fn kick(&mut self, m: f32) {
        self.amount = self.amount.max(m);
    }

    /// After `dt` seconds: `fade` each 60th of a second.
    pub fn fade(&mut self, cfg: &ShakeCfg, dt: f32) {
        self.amount *= cfg.fade.powf(dt * 60.0);
    }
}

/// The camera's offset on the ground (x, z) at time `t` for a shake of `amount` (js view.js: a new random offset each
/// 60th of a second, `(hash2(f, 1, 3) - 0.5) * cam.shake`).
pub fn shake_offset(amount: f32, t: f32) -> Vec2 {
    let f = (t * 60.0).floor() as i32;
    let h = crate::presentation::sound::hash2;
    Vec2::new(h(f, 1, 3) - 0.5, h(f, 2, 3) - 0.5) * amount
}

/// How hard a burst `radius_m` wide at `at` shakes the camera of the tank at `tank` (js combat.js:102), metres.
pub fn blast_shake(cfg: &ShakeCfg, sound: &crate::presentation::sound::SoundCfg, b: &crate::systems::Blast, tank: Vec2) -> f32 {
    use crate::presentation::sound::{SfxKind, blast_sound};
    let k = match blast_sound(sound, b) {
        Some(SfxKind::Boom) => 1.0,
        Some(_) => cfg.small_k,
        None => return 0.0,
    };
    cfg.shake_m * (1.0 - b.at.xz().distance(tank) / cfg.blast_near_m).max(0.0) * k
}

/// What the shake saw last: the gun's shots and the tank's integrity.
#[derive(Resource, Default)]
struct ShakeSeen {
    shots: Option<u32>,
    hp: Option<f32>,
}

/// Each frame: the gun's shot, a burst near the tank, the tank hit jolt the camera.
fn kick_shake(
    cfg: Res<crate::config::GameConfig>,
    tanks: Query<(&Tank, &crate::systems::gunnery::Gun)>,
    battle: Option<Res<crate::systems::combat::Battle>>,
    lo: Option<Res<crate::systems::loadout::Loadout>>,
    mut blasts: MessageReader<crate::systems::Blast>,
    mut seen: ResMut<ShakeSeen>,
    mut shake: ResMut<CamShake>,
) {
    let c = &cfg.camera_shake;
    let Some((tank, gun)) = tanks.iter().next() else { return };
    // a gun's shot jolts it; the rocket launcher's does not (js loadout.js:185)
    let rocket = lo.as_ref().is_some_and(|l| crate::systems::gunnery::fires_rockets(&l.weapon));
    if seen.shots.is_some_and(|n| gun.shots > n) && !rocket {
        shake.kick(c.shake_m * c.gun_k);
    }
    seen.shots = Some(gun.shots);
    for b in blasts.read() {
        shake.kick(blast_shake(c, &cfg.sound, b, tank.pos));
    }
    if let Some(b) = battle {
        if let Some(hp) = seen.hp.filter(|&hp| b.tank_hp < hp) {
            shake.kick(c.shake_m * ((hp - b.tank_hp) / c.hurt_per).min(c.hurt_max));
        }
        seen.hp = Some(b.tank_hp);
    }
}

/// After the rig has set the camera: the shake moves it and the point it looks at alike, then fades.
fn apply_shake(cfg: Res<crate::config::GameConfig>, time: Res<Time>, mut shake: ResMut<CamShake>, mut q: Query<&mut Transform, With<RtsCamera>>) {
    let off = shake_offset(shake.amount, time.elapsed_secs());
    for mut t in &mut q {
        t.translation += Vec3::new(off.x, 0.0, off.y);
    }
    shake.fade(&cfg.camera_shake, time.delta_secs());
}

/// The camera's shake: the jolts and the offset after the rig.
pub struct ShakePlugin;

impl Plugin for ShakePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<CamShake>()
            .init_resource::<ShakeSeen>()
            .add_systems(Update, (kick_shake, apply_shake).chain().after(rts_apply).run_if(resource_exists::<crate::world::VoxelMap>));
    }
}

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
    /// Metres the camera looks ahead of its focus at the nearest zoom, none at the farthest (js view.js `cam_ahead`).
    pub ahead_m: f32,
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
    /// Following the tank: the rate the focus closes on it (1/s), and the look toward the mouse, a share of the way
    /// there, at most `look_max_m`.
    pub follow_rate: f32,
    pub look_k: f32,
    pub look_max_m: f32,
    /// Q and E turn the view by this many degrees; the view eases there at this rate (1/s).
    pub turn_step_deg: f32,
    pub turn_ease: f32,
    /// With the middle button held, the view turns this many degrees for each pixel the mouse moves sideways ...
    pub drag_deg_px: f32,
    /// ... and faster as it moves faster: twice as fast at this many pixels a frame, three times at twice that.
    pub drag_boost_px: f32,
}

/// The rig on the camera entity.
#[derive(Component, Clone, Debug, PartialEq)]
pub struct RtsCamera {
    /// Focus on the ground: x, z in metres (its height follows the ground).
    pub focus: Vec2,
    /// Height of the focus, metres.
    pub focus_y: f32,
    /// Yaw, radians (0 looks north), and the yaw it eases toward.
    pub yaw: f32,
    pub yaw_target: f32,
    /// Distance to the focus, metres.
    pub dist: f32,
}

impl RtsCamera {
    /// The starting rig for a map `side_m` metres square.
    pub fn start(cfg: &CameraCfg, side_m: f32) -> Self {
        let yaw = cfg.start_yaw_deg.to_radians();
        Self {
            focus: Vec2::from(cfg.start_focus) * side_m,
            focus_y: 0.0,
            yaw,
            yaw_target: yaw,
            dist: cfg.start_dist_m.clamp(cfg.dist_min_m, cfg.dist_max_m),
        }
    }

    /// One step of following a target at `at` (x, z) standing `y` high: the focus closes on it at `follow_rate`.
    ///
    /// ```
    /// use bevy::math::Vec2;
    /// use rustline::presentation::camera::RtsCamera;
    /// let mut rig = RtsCamera { focus: Vec2::ZERO, focus_y: 0.0, yaw: 0.0, yaw_target: 0.0, dist: 80.0 };
    /// rig.follow(Vec2::new(10.0, 0.0), 2.0, 4.0, 0.25);
    /// assert_eq!(rig.focus, Vec2::new(10.0, 0.0)); // min(1, 4 x 0.25): all the way
    /// ```
    pub fn follow(&mut self, at: Vec2, y: f32, rate: f32, dt: f32) {
        let k = (rate * dt).min(1.0);
        self.focus += (at - self.focus) * k;
        self.focus_y += (y - self.focus_y) * k;
    }

    /// Turns the view at once by a mouse drag of `dx` pixels this frame (the middle button held): `deg_px` degrees a
    /// pixel, growing with the drag's speed so a small move turns finely and a big one fast; no easing, the target
    /// follows.
    ///
    /// ```
    /// use rustline::presentation::camera::RtsCamera;
    /// let mut rig = RtsCamera { focus: bevy::math::Vec2::ZERO, focus_y: 0.0, yaw: 0.0, yaw_target: 0.0, dist: 80.0 };
    /// rig.drag(10.0, 0.1, 20.0);
    /// assert!((rig.yaw.to_degrees() - 1.5).abs() < 1e-4 && rig.yaw == rig.yaw_target);
    /// ```
    pub fn drag(&mut self, dx: f32, deg_px: f32, boost_px: f32) {
        let turn = (dx * deg_px * (1.0 + dx.abs() / boost_px.max(1.0))).to_radians();
        self.yaw += turn;
        self.yaw_target = self.yaw;
    }

    /// Eases the yaw toward its target.
    pub fn ease_yaw(&mut self, rate: f32, dt: f32) {
        self.yaw += (self.yaw_target - self.yaw) * (1.0 - (-rate * dt).exp());
    }

    /// Moves the focus by a screen direction (x right, y down the screen) for `dt` seconds, kept on the map.
    ///
    /// ```
    /// use bevy::math::Vec2;
    /// use rustline::presentation::camera::RtsCamera;
    /// let mut rig = RtsCamera { focus: Vec2::new(50.0, 50.0), focus_y: 0.0, yaw: 0.0, yaw_target: 0.0, dist: 100.0 };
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

/// The camera transform of a rig.
pub fn rig_transform(cfg: &CameraCfg, rig: &RtsCamera) -> Transform {
    let pitch = pitch_for(cfg, rig.dist);
    // close in, the camera looks ahead of the focus (js view.js updateCamera `ah`)
    let zoom_t = ((rig.dist - cfg.dist_min_m) / (cfg.dist_max_m - cfg.dist_min_m)).clamp(0.0, 1.0);
    let ahead = cfg.ahead_m * (1.0 - zoom_t);
    let focus = Vec3::new(rig.focus.x - rig.yaw.sin() * ahead, rig.focus_y, rig.focus.y - rig.yaw.cos() * ahead);
    // yaw 0 looks north (-z): the camera sits south of the focus
    let back = Vec3::new(rig.yaw.sin() * pitch.cos(), pitch.sin(), rig.yaw.cos() * pitch.cos());
    Transform::from_translation(focus + back * rig.dist).looking_at(focus, Vec3::Y)
}

/// The middle button's press and the window's events read so far.
#[derive(Default)]
pub struct Middle {
    press: super::lens::TapOrTurn,
    seen: bevy::ecs::message::MessageCursor<bevy::window::WindowEvent>,
}

/// The wheel zooms; Q and E turn the view a quarter, eased, always (the role's special is T: the director,
/// 2026-12-12); the middle button held turns it freely with the mouse ([`RtsCamera::drag`]), tapped it is the lens's
/// ([`super::lens::TapOrTurn`]). All of it on the real clock, so the view turns in the tactical pause too.
#[allow(clippy::too_many_arguments)]
pub fn rts_control(
    cfg: Res<crate::config::GameConfig>,
    real: Res<Time<Real>>,
    keys: Res<ButtonInput<KeyCode>>,
    buttons: Res<ButtonInput<MouseButton>>,
    motion: Res<bevy::input::mouse::AccumulatedMouseMotion>,
    scroll: Res<AccumulatedMouseScroll>,
    (events, mut middle, lens): (Option<Res<Messages<bevy::window::WindowEvent>>>, Local<Middle>, Option<ResMut<super::lens::Lens>>),
    mut q: Query<&mut RtsCamera>,
    ui: Option<ResMut<super::interface::UiState>>,
    paint: Option<Res<super::paint::Paint>>,
) {
    let c = &cfg.camera;
    // the mouse on the soldier's expanded card is the card's alone: no wheel, no drag of the view
    let (grabbed, on_ui) = paint.map_or((false, false), |p| (p.grabbed(), p.over_ui()));
    // the middle button: a tap is the lens's (super::lens), what is held longer or moved turns the view
    let (mut steps, mut lost) = (Vec::new(), false);
    if let Some(ev) = &events {
        for e in middle.seen.read(ev) {
            lost |= matches!(e, bevy::window::WindowEvent::WindowFocused(f) if !f.focused);
            steps.extend(super::lens::step_of(e));
        }
    }
    if lost {
        middle.press.drop_press();
    }
    let steps = super::lens::mouse_steps(&steps, middle.press.held(), &buttons, motion.delta);
    let asked = middle.press.frame(&cfg.lens, real.delta_secs(), &steps, on_ui, grabbed);
    if asked.taps > 0
        && let Some(mut l) = lens
    {
        l.taps += asked.taps;
    }
    let step = c.turn_step_deg.to_radians();
    // E clockwise, Q counter-clockwise, and the view's buttons (interface v03)
    let clicked = ui.map_or(0, |mut u| std::mem::take(&mut u.turn));
    let turn = f32::from(u8::from(keys.just_pressed(KeyCode::KeyE))) - f32::from(u8::from(keys.just_pressed(KeyCode::KeyQ))) + clicked as f32;
    let drag = if grabbed { 0.0 } else { asked.turn };
    for mut rig in &mut q {
        rig.zoom(if grabbed { 0.0 } else { scroll.delta.y }, c);
        rig.yaw_target += turn * step;
        if drag != 0.0 {
            rig.drag(drag, c.drag_deg_px, c.drag_boost_px);
        }
        rig.ease_yaw(c.turn_ease, real.delta_secs());
    }
}

/// The focus follows the tank (drawn between its fixed steps) plus a look toward the mouse.
pub fn follow_tank(
    cfg: Res<crate::config::GameConfig>,
    time: Res<Time>,
    fixed: Res<Time<Fixed>>,
    controls: Res<PlayerControls>,
    mode: Res<crate::core::RunMode>,
    vt: Res<Time<Virtual>>,
    tanks: Query<(&Tank, &TankPrev)>,
    mut q: Query<&mut RtsCamera>,
) {
    // The collapse and squad runs frame what they show themselves; in the tactical pause the player pans.
    if matches!(*mode, crate::core::RunMode::Collapse { .. } | crate::core::RunMode::Squad { .. } | crate::core::RunMode::Mission { .. } | crate::core::RunMode::Fx { .. } | crate::core::RunMode::Ai { .. } | crate::core::RunMode::Aids { .. }) || vt.is_paused() {
        return;
    }
    let c = &cfg.camera;
    let Ok((tank, prev)) = tanks.single() else { return };
    let a = fixed.overstep_fraction();
    let at = prev.0.pos.lerp(tank.pos, a);
    let y = prev.0.vy + (tank.vy - prev.0.vy) * a;
    let look = controls.mouse.map_or(Vec2::ZERO, |m| ((m.xz() - at) * c.look_k).clamp_length_max(c.look_max_m));
    for mut rig in &mut q {
        rig.follow(at + look, y, c.follow_rate, time.delta_secs());
    }
}

/// The rig sets the camera transform every frame.
pub fn rts_apply(cfg: Res<crate::config::GameConfig>, mut q: Query<(&RtsCamera, &mut Transform)>) {
    for (rig, mut t) in &mut q {
        *t = rig_transform(&cfg.camera, rig);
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
        let mut rig = RtsCamera { focus: Vec2::ZERO, focus_y: 0.0, yaw: 0.0, yaw_target: 0.0, dist: c.dist_min_m };
        rig.zoom(1.0, &c);
        assert_eq!(rig.dist, c.dist_min_m);
        for _ in 0..100 {
            rig.zoom(-1.0, &c);
        }
        assert_eq!(rig.dist, c.dist_max_m);
    }

    #[test]
    fn panning_keeps_the_focus_on_the_map() {
        let mut rig = RtsCamera { focus: Vec2::new(5.0, 5.0), focus_y: 0.0, yaw: 0.0, yaw_target: 0.0, dist: 100.0 };
        rig.pan(Vec2::new(-1.0, -1.0), 1.0, 10.0, 192.0);
        assert_eq!(rig.focus, Vec2::ZERO);
    }

    #[test]
    fn panning_follows_the_yaw() {
        // Yaw 90 degrees: the camera sits east of the focus and looks west (-x), so "up" moves the focus to -x.
        let mut rig = RtsCamera { focus: Vec2::new(100.0, 100.0), focus_y: 0.0, yaw: std::f32::consts::FRAC_PI_2, yaw_target: 0.0, dist: 10.0 };
        rig.pan(Vec2::new(0.0, -1.0), 1.0, 1.0, 192.0);
        assert!((rig.focus - Vec2::new(90.0, 100.0)).length() < 1e-4, "{:?}", rig.focus);
    }

    #[test]
    fn the_camera_looks_at_its_focus_from_its_distance() {
        // Arrange: zoomed all the way out, where the camera looks at the focus itself.
        let c = cfg();
        let rig = RtsCamera { focus: Vec2::new(40.0, 60.0), focus_y: 7.0, yaw: 0.3, yaw_target: 0.3, dist: c.dist_max_m };
        // Act
        let t = rig_transform(&c, &rig);
        // Assert
        let focus = Vec3::new(40.0, 7.0, 60.0);
        assert!((t.translation.distance(focus) - c.dist_max_m).abs() < 1e-3);
        assert!(t.forward().dot((focus - t.translation).normalize()) > 0.9999);
    }

    #[test]
    fn close_in_the_camera_looks_ahead_of_its_focus() {
        // Arrange: zoomed all the way in, yaw 0 (looking north, -z).
        let c = cfg();
        let rig = RtsCamera { focus: Vec2::new(40.0, 60.0), focus_y: 7.0, yaw: 0.0, yaw_target: 0.0, dist: c.dist_min_m };
        // Act
        let t = rig_transform(&c, &rig);
        // Assert: the point looked at is ahead_m north of the focus (js view.js cam_ahead).
        let ahead = Vec3::new(40.0, 7.0, 60.0 - c.ahead_m);
        assert!(t.forward().dot((ahead - t.translation).normalize()) > 0.9999);
        assert!((t.translation.distance(ahead) - c.dist_min_m).abs() < 1e-3);
    }

    #[test]
    fn the_start_is_inside_the_map_and_the_zoom_limits() {
        let c = cfg();
        let rig = RtsCamera::start(&c, 192.0);
        assert!(rig.focus.min_element() >= 0.0 && rig.focus.max_element() <= 192.0);
        assert!(rig.dist >= c.dist_min_m && rig.dist <= c.dist_max_m);
    }
}
