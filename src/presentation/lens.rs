//! The gunner's periscope (the director, 2026-12-28: «un cerchio che mostra ingrandito di 3 volte il mondo di gioco
//! attorno al cursore … di 150 pixel di diametro, con un cerchio bianco attorno, attivabile premendo e lasciando subito
//! il tasto centrale»): a round window on the world round the cursor, `[lens]` in config/game.toml.
//!
//! The world is drawn again, not its pixels enlarged: a second camera at the game camera's eye with a narrow frustum,
//! the piece of the game camera's own view round the cursor ([`LensView`]), so the lens's middle is the point under the
//! cursor and what hides a man outside hides him inside. It draws at the world's share of the window (quality.rs) with
//! the pixel filter's blocks as wide on the screen as outside, held on the ground ([`grid_shift`]): more detail, the
//! same look. The game reads the game camera alone (`With<RtsCamera>`), so the aim is the same with the lens on or off.
//!
//! The signs drawn over the world (the sight, the previews, the men's icons and bars) are drawn again by the same
//! systems ([`LensMarks`]) on a canvas of the lens's own with the lens's camera in the game camera's place, at their
//! own size: a second small camera lays them over the world's picture, at the interface's resolution, and
//! [`place_lens`] puts the round picture and its white ring over the field's signs and under the panels.
//!
//! Off, nothing of it exists: no camera, no picture, no system's work but a look at the switch.

use bevy::{
    camera::{CameraProjection, ImageRenderTarget, RenderTarget, SubCameraView},
    math::{Vec3A, Vec4},
    prelude::*,
    window::WindowEvent,
};
use serde::Deserialize;

use super::{
    camera::RtsCamera,
    interface::{Screen, to_screen},
    paint::{HudFonts, LensAt, Paint, PaintNode, PaintLayer, PaintPool},
    pixel_units::PixelView,
    plumes_pass::PlumeView,
    reticle::{ScriptCursor, on_field},
};
use crate::{
    config::GameConfig,
    core::GameState,
    systems::mission::{Mission, Outcome},
};

/// `[lens]` in config/game.toml.
#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct LensCfg {
    /// Its diameter, the interface's pixels (paint.rs: one of the screen's up to 1440p, two from there).
    pub diameter_px: f32,
    /// How many times larger than outside the world is in it.
    pub zoom: f32,
    /// The white ring's width, the interface's pixels.
    pub ring_px: f32,
    /// The middle button let go within this many seconds ...
    pub tap_s: f32,
    /// ... the cursor moved less than this many of the window's pixels, is a tap: the lens on or off. Past either one
    /// it turns the view.
    pub tap_px: f32,
    /// ... or the mouse less than this many of its own counts (the cursor stops at the screen's edge, the mouse does
    /// not).
    pub tap_counts: f32,
}

impl LensCfg {
    /// Why the values cannot work, if they cannot.
    pub fn check(&self) -> Result<(), String> {
        let over = |v: f32, least: f32| v.is_finite() && v > least;
        if !(over(self.diameter_px, 8.0) && self.diameter_px <= 700.0) {
            return Err(format!("diameter_px {} must be over 8 and at most 700", self.diameter_px));
        }
        if !(over(self.zoom, 1.0) && self.zoom <= 16.0) {
            return Err(format!("zoom {} must be over 1 and at most 16", self.zoom));
        }
        if !(self.ring_px.is_finite() && self.ring_px >= 0.0) {
            return Err(format!("ring_px {} must be 0 or more", self.ring_px));
        }
        if !(over(self.tap_s, 0.0) && over(self.tap_px, 0.0) && over(self.tap_counts, 0.0)) {
            return Err("tap_s, tap_px and tap_counts must be over 0".into());
        }
        Ok(())
    }
}

// ---- the middle button: a tap or a turn ------------------------------------------------------------------------------

/// What the mouse did in a frame, in the order it did it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MouseStep {
    /// The middle button went down.
    Down,
    /// ... and up.
    Up,
    /// The mouse moved by this many counts.
    Counts(Vec2),
    /// The cursor is here now, the window's pixels.
    Cursor(Vec2),
}

/// What the middle button asked in a frame.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Middle {
    /// Taps: the lens's.
    pub taps: u32,
    /// The view turned by the mouse, counts sideways.
    pub turn: f32,
}

/// The press the middle button is held in.
#[derive(Clone, Copy, Debug)]
struct Press {
    /// Seconds since it went down, as the frames count them.
    held: f32,
    /// Where the cursor was then, the farthest it has gone from there, and the mouse's counts since.
    from: Option<Vec2>,
    far: f32,
    counts: Vec2,
    /// Past a threshold: it turns the view until it is let go.
    turning: bool,
    /// Pressed on the interface: it can turn the view, not tap the lens.
    on_ui: bool,
}

/// Tells a tap of the middle button from a turn of the view. Until a press is past `tap_s` or `tap_px` the view does
/// not move at all; the turn then starts from the threshold: what came before it is dropped, so there is no jerk.
#[derive(Clone, Debug, Default)]
pub struct TapOrTurn {
    press: Option<Press>,
    cursor: Option<Vec2>,
}

impl TapOrTurn {
    /// A frame of `dt` real seconds: `steps` in their order; `on_ui` with the mouse over the interface, `mute` with it
    /// on what takes the button for itself.
    ///
    /// ```
    /// # let cfg = rustline::config::GameConfig::load(std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("config/game.toml").as_path()).unwrap();
    /// use rustline::presentation::lens::{MouseStep::{Counts, Down, Up}, TapOrTurn};
    /// let mut t = TapOrTurn::default();
    /// assert_eq!(t.frame(&cfg.lens, 0.016, &[Down, Up], false, false).taps, 1);
    /// // a flick within one long frame is a turn, not a tap
    /// let m = t.frame(&cfg.lens, 0.2, &[Down, Counts(bevy::math::Vec2::new(90.0, 0.0)), Up], false, false);
    /// assert!(m.taps == 0 && m.turn > 0.0);
    /// ```
    pub fn frame(&mut self, c: &LensCfg, dt: f32, steps: &[MouseStep], on_ui: bool, mute: bool) -> Middle {
        let mut out = Middle::default();
        // the time went by before this frame's steps are seen: a press held since the last frame is that much older
        let was_held = self.press.is_some();
        if let Some(p) = &mut self.press {
            p.held += dt;
        }
        for s in steps {
            match *s {
                MouseStep::Down => {
                    if self.press.is_none() && !mute {
                        self.press = Some(Press { held: 0.0, from: self.cursor, far: 0.0, counts: Vec2::ZERO, turning: false, on_ui });
                    }
                }
                MouseStep::Up => {
                    if let Some(p) = self.press.take() {
                        // let go somewhere within the frame, which may be long: only what went by before it is the
                        // hand's for sure
                        let held = p.held - if was_held { dt } else { 0.0 };
                        if !p.turning && !p.on_ui && held < c.tap_s {
                            out.taps += 1;
                        }
                    }
                }
                MouseStep::Cursor(at) => {
                    self.cursor = Some(at);
                    if let Some(p) = &mut self.press {
                        let from = *p.from.get_or_insert(at);
                        p.far = p.far.max(at.distance(from));
                        p.turning |= p.far >= c.tap_px;
                    }
                }
                MouseStep::Counts(d) => {
                    let Some(p) = &mut self.press else { continue };
                    if p.turning {
                        out.turn += d.x;
                        continue;
                    }
                    let (a, b) = (p.counts.length(), (p.counts + d).length());
                    p.counts += d;
                    // with no word of the cursor (the automatic runs) the counts are its pixels
                    let most = if self.cursor.is_some() { c.tap_counts } else { c.tap_px };
                    if b >= most {
                        p.turning = true;
                        // only what is past the threshold
                        out.turn += d.x * ((b - most) / (b - a).max(1e-3)).clamp(0.0, 1.0);
                    }
                }
            }
        }
        if let Some(p) = &mut self.press {
            p.turning |= p.held >= c.tap_s;
        }
        out
    }

    /// The press is over without the button's word (the window lost the keyboard and mouse): no tap, no turn.
    pub fn drop_press(&mut self) {
        self.press = None;
    }

    /// The button is held.
    pub fn held(&self) -> bool {
        self.press.is_some()
    }
}

/// The mouse's steps this frame, in order, from the window's own events; what only the button's and the motion's sums
/// say (the automatic runs, the tests) goes in after them.
pub fn mouse_steps(events: &[MouseStep], held: bool, buttons: &ButtonInput<MouseButton>, motion: Vec2) -> Vec<MouseStep> {
    let mut out = events.to_vec();
    let has = |f: fn(&MouseStep) -> bool| events.iter().any(f);
    let moved = (motion != Vec2::ZERO && !has(|s| matches!(s, MouseStep::Counts(_)))).then_some(MouseStep::Counts(motion));
    if has(|s| matches!(s, MouseStep::Down | MouseStep::Up)) {
        out.extend(moved);
        return out;
    }
    let (down, up) = (buttons.just_pressed(MouseButton::Middle), buttons.just_released(MouseButton::Middle));
    if down && !held {
        out.insert(0, MouseStep::Down);
    }
    if up && (held || down) && !buttons.pressed(MouseButton::Middle) {
        out.push(MouseStep::Up);
    }
    out.extend(moved);
    out
}

/// A window event as a step of the mouse, if it is one.
pub fn step_of(e: &WindowEvent) -> Option<MouseStep> {
    use bevy::input::ButtonState;
    match e {
        WindowEvent::MouseButtonInput(b) if b.button == MouseButton::Middle => Some(if b.state == ButtonState::Pressed { MouseStep::Down } else { MouseStep::Up }),
        WindowEvent::MouseMotion(m) => Some(MouseStep::Counts(m.delta)),
        WindowEvent::CursorMoved(c) => Some(MouseStep::Cursor(c.position)),
        _ => None,
    }
}

// ---- the narrow view --------------------------------------------------------------------------------------------------

/// The piece of the game camera's view the lens shows, as a projection from the same eye: `mid` its middle and `half`
/// half its sides, shares of the whole view (x right, y down).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LensView {
    /// The game camera's vertical field, radians, its width over its height, its near and far planes, metres.
    pub fov: f32,
    /// See `fov`.
    pub aspect: f32,
    /// See `fov`.
    pub near: f32,
    /// See `fov`.
    pub far: f32,
    /// See the type.
    pub mid: Vec2,
    /// See the type.
    pub half: Vec2,
}

impl LensView {
    /// Its sides a metre ahead of the eye: left, right, bottom, top.
    fn sides(&self) -> (f32, f32, f32, f32) {
        let top = (self.fov * 0.5).tan();
        let right = top * self.aspect;
        let x = |u: f32| (2.0 * u - 1.0) * right;
        let y = |v: f32| (1.0 - 2.0 * v) * top;
        (x(self.mid.x - self.half.x), x(self.mid.x + self.half.x), y(self.mid.y + self.half.y), y(self.mid.y - self.half.y))
    }
}

impl CameraProjection for LensView {
    fn get_clip_from_view(&self) -> Mat4 {
        let (l, r, b, t) = self.sides();
        // Bevy's reversed, endless depth: near / distance
        Mat4::from_cols(
            Vec4::new(2.0 / (r - l), 0.0, 0.0, 0.0),
            Vec4::new(0.0, 2.0 / (t - b), 0.0, 0.0),
            Vec4::new((r + l) / (r - l), (t + b) / (t - b), 0.0, -1.0),
            Vec4::new(0.0, 0.0, self.near, 0.0),
        )
    }

    fn get_clip_from_view_for_sub(&self, _: &SubCameraView) -> Mat4 {
        // the lens is a piece of a view already: never cut again
        self.get_clip_from_view()
    }

    fn update(&mut self, _: f32, _: f32) {
        // its shape is the game camera's, set with it
    }

    fn far(&self) -> f32 {
        self.far
    }

    fn get_frustum_corners(&self, z_near: f32, z_far: f32) -> [Vec3A; 8] {
        let (l, r, b, t) = self.sides();
        let at = |x: f32, y: f32, z: f32| Vec3A::new(x * z.abs(), y * z.abs(), z);
        [at(r, b, z_near), at(r, t, z_near), at(l, t, z_near), at(l, b, z_near), at(r, b, z_far), at(r, t, z_far), at(l, t, z_far), at(l, b, z_far)]
    }
}

/// The corner of the lens's picture on the game view drawn `zoom` times larger, whole pixels: the picture `side` pixels
/// wide with the view's point `at` in its middle.
pub fn corner(at: Vec2, zoom: f32, side: u32) -> Vec2 {
    (at * zoom - side as f32 / 2.0).round()
}

/// The shift of the lens's block grid (pixel_units.rs `PixelView::shift`) that holds its blocks on the ground as the
/// lens moves and the camera pans: the game view's shift `game`, the lens's `corner`, blocks `block` pixels wide.
///
/// ```
/// use bevy::math::Vec2;
/// use rustline::presentation::lens::grid_shift;
/// // the lens a pixel of the game's view further: the ground three of its own, the grid with it
/// assert_eq!(grid_shift(Vec2::new(9.0, 6.0), Vec2::ZERO, 3.0, 4.0), Vec2::new(1.0, 2.0));
/// assert_eq!(grid_shift(Vec2::new(-1.0, 0.0), Vec2::new(1.0, 0.0), 3.0, 4.0), Vec2::new(2.0, 0.0));
/// assert_eq!(grid_shift(Vec2::new(9.0, 6.0), Vec2::ZERO, 3.0, 1.0), Vec2::ZERO);
/// ```
pub fn grid_shift(corner: Vec2, game: Vec2, zoom: f32, block: f32) -> Vec2 {
    let n = block.round().max(1.0);
    let s = (corner + (game * zoom).round()).round();
    Vec2::new(s.x.rem_euclid(n), s.y.rem_euclid(n))
}

// ---- the switch and its place -----------------------------------------------------------------------------------------

/// The lens: whether the player has it on, and where it is on the screen this frame.
#[derive(Resource, Clone, Debug, Default)]
pub struct Lens {
    /// On (the middle button's taps).
    pub on: bool,
    /// Taps not yet answered.
    pub taps: u32,
    /// Its middle this frame, the interface's pixels; None while it does not show.
    pub at: Option<Vec2>,
    /// The picture the screen shows, once made.
    picture: Option<Handle<Image>>,
}

/// The lens's cameras.
#[derive(Component)]
pub struct LensCamera;

/// The lens's canvas camera: the signs over the world's picture.
#[derive(Component)]
pub struct LensCanvas;

/// The lens's own canvas and its nodes.
#[derive(Resource, Default)]
struct LensPaint {
    paint: Paint,
    pool: PaintPool,
}

/// What stands while the lens is on: its two cameras, the world's picture, the canvas's root, and what they were made
/// for (the picture's side, the canvas's side, the window's scale, the world's share).
#[derive(Resource)]
struct LensParts {
    world: Entity,
    canvas: Entity,
    root: Entity,
    made: Made,
}

/// See [`LensParts`].
#[derive(Clone, Copy, Debug, PartialEq)]
struct Made {
    side: u32,
    canvas: u32,
    dpi: f32,
    share: f32,
}

/// The systems that draw the signs over the world, run a second time for the lens. They only draw: nothing of the game
/// changes in them.
#[derive(bevy::ecs::schedule::ScheduleLabel, Clone, Debug, PartialEq, Eq, Hash)]
pub struct LensMarks;

/// The lens's plugin.
pub struct LensPlugin;

impl Plugin for LensPlugin {
    fn build(&self, app: &mut App) {
        let drop_err = |In(_): In<Result<(), String>>| {};
        // on from the start for the runs that play with it (RUSTLINE_LENTE=1: aim_run.rs with the lens on)
        app.insert_resource(Lens { on: std::env::var_os("RUSTLINE_LENTE").is_some(), ..default() })
            .init_resource::<LensPaint>()
            .add_systems(Update, answer_taps.after(super::camera::rts_control).before(place_lens))
            .add_systems(
                PostUpdate,
                (
                    feed_lens.after(super::pixel_units::feed_view).before(bevy::camera::CameraUpdateSystems).before(bevy::transform::TransformSystems::Propagate),
                    draw_lens_marks.after(bevy::camera::CameraUpdateSystems).run_if(shown),
                    flush_lens.run_if(shown),
                )
                    .chain()
                    .before(bevy::ui::UiSystems::Prepare),
            )
            .init_schedule(LensMarks)
            .add_systems(
                LensMarks,
                (
                    super::ai_view::draw_ai,
                    super::command_view::draw_command,
                    super::cards::draw_band_cards,
                    super::hud::draw_world_marks.pipe(drop_err),
                    super::aids::draw_site_markers,
                    super::aim_preview::draw_preview,
                    super::aids::draw_order_fans,
                    super::aids::draw_order_aids,
                    super::aids::draw_cover_shields,
                    super::reticle::draw_reticle.pipe(drop_err),
                    super::mech_view::draw_right_sight,
                )
                    .chain(),
            );
    }
}

/// The lens is on the screen this frame.
fn shown(lens: Res<Lens>) -> bool {
    lens.at.is_some()
}

/// The field is on the screen and the player is playing it: no menu, no map, no screen over it.
fn in_field(screen: &Screen, state: Option<&State<GameState>>, mission: Option<&Mission>) -> bool {
    *screen == Screen::Play && on_field(state) && mission.is_none_or(|m| m.outcome == Outcome::Playing)
}

/// The taps put the lens on and off, in the field; on a menu they are dropped and it stays as it was.
fn answer_taps(mut lens: ResMut<Lens>, screen: Option<Res<Screen>>, state: Option<Res<State<GameState>>>, mission: Option<Res<Mission>>) {
    if lens.taps == 0 {
        return;
    }
    let taps = std::mem::take(&mut lens.taps);
    if screen.is_some_and(|s| in_field(&s, state.as_deref(), mission.as_deref())) && taps % 2 == 1 {
        lens.on = !lens.on;
    }
}

/// Where the lens goes this frame, over the field's signs and under the panels: round the cursor, not over the
/// interface nor off the window; its picture round, its white ring round it.
#[allow(clippy::too_many_arguments)]
pub fn place_lens(
    cfg: Res<GameConfig>,
    lens: Option<ResMut<Lens>>,
    paint: Option<ResMut<Paint>>,
    screen: Res<Screen>,
    state: Option<Res<State<GameState>>>,
    mission: Option<Res<Mission>>,
    script: Option<Res<ScriptCursor>>,
    cams: Query<(&Camera, &GlobalTransform), With<RtsCamera>>,
) {
    let (Some(mut lens), Some(mut paint)) = (lens, paint) else { return };
    paint.lens = LensAt::Off;
    if !lens.on {
        if lens.at.is_some() || lens.picture.is_some() {
            (lens.at, lens.picture) = (None, None);
        }
        return;
    }
    let scripted = script.and_then(|s| s.0).zip(cams.iter().next()).and_then(|(w, (cam, gt))| to_screen(cam, gt, w, paint.scale));
    let at = scripted.unwrap_or(paint.mouse_screen());
    let on_screen = at.x >= 0.0 && at.y >= 0.0 && at.x <= paint.w && at.y <= paint.h;
    let show = !cams.is_empty() && on_screen && in_field(&screen, state.as_deref(), mission.as_deref()) && (scripted.is_some() || !paint.over_ui());
    lens.at = show.then_some(at);
    let (Some(at), Some(img)) = (lens.at, lens.picture.clone()) else { return };
    let c = &cfg.lens;
    let r = c.diameter_px / 2.0;
    paint.lens = LensAt::Ring(r);
    paint.disc(&img, at.x, at.y, r);
    if c.ring_px > 0.0 {
        paint.circle(at.x, at.y, r, None, Some((Color::WHITE, c.ring_px)));
    }
}

/// What the game camera wears that the lens's wears too.
type Look = (
    &'static Transform,
    &'static Projection,
    &'static Camera,
    &'static Msaa,
    &'static bevy::camera::Exposure,
    Option<&'static PixelView>,
    Option<&'static PlumeView>,
    Option<&'static bevy::pbr::DistanceFog>,
    Option<&'static bevy::light::AmbientLight>,
    Option<&'static bevy::post_process::bloom::Bloom>,
    Option<&'static super::glow::Shoulder>,
    Has<bevy::anti_alias::smaa::Smaa>,
);

/// Each frame, once the game camera stands where it will be drawn from: the lens's cameras made, moved and pointed, or
/// taken away with the lens.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn feed_lens(
    mut commands: Commands,
    cfg: Res<GameConfig>,
    mut lens: ResMut<Lens>,
    parts: Option<Res<LensParts>>,
    mut own: ResMut<LensPaint>,
    paint: Option<Res<Paint>>,
    share: Option<Res<super::quality::WorldScale>>,
    mut images: ResMut<Assets<Image>>,
    game: Query<Look, (With<RtsCamera>, Without<LensCamera>)>,
    mut cams: Query<(&mut Camera, Has<LensCanvas>), (With<LensCamera>, Without<RtsCamera>)>,
) {
    let gone = |commands: &mut Commands, own: &mut LensPaint, p: &LensParts| {
        for e in [p.world, p.canvas, p.root] {
            commands.entity(e).try_despawn();
        }
        *own = LensPaint::default();
        commands.remove_resource::<LensParts>();
    };
    let (Some(paint), Ok(look)) = (paint, game.single()) else {
        if let Some(p) = parts {
            gone(&mut commands, &mut own, &p);
            (lens.at, lens.picture) = (None, None);
        }
        return;
    };
    let Some(at) = lens.at else {
        match parts {
            // off: nothing is left of it
            Some(p) if !lens.on => gone(&mut commands, &mut own, &p),
            // on, over the interface or on a menu: it waits, drawing nothing
            Some(_) => {
                for (mut c, _) in &mut cams {
                    if c.is_active {
                        c.is_active = false;
                    }
                }
            }
            None => {}
        }
        return;
    };
    let (t, proj, cam, msaa, exposure, pixel, plume, fog, ambient, bloom, shoulder, smaa) = look;
    let (Projection::Perspective(p), Some(view)) = (proj, cam.physical_viewport_size()) else { return };
    let c = &cfg.lens;
    let share = share.and_then(|s| s.applied).map_or(1.0, |(k, _)| k);
    let dpi = if paint.dpi > 0.0 { paint.dpi } else { 1.0 };
    // the screen's pixels of the lens, and the world's picture's
    let canvas = (c.diameter_px * paint.scale * dpi).round().max(2.0) as u32;
    let side = (canvas as f32 * share).round().max(2.0) as u32;
    let made = Made { side, canvas, dpi, share };
    let view = view.as_vec2();
    // the cursor on the game's view, and the lens's piece of it
    let mid = at * paint.scale * dpi * share;
    let corner = corner(mid, c.zoom, side);
    let whole = view * c.zoom;
    let piece = LensView {
        fov: p.fov,
        aspect: p.aspect_ratio,
        near: p.near,
        far: p.far,
        mid: (corner + side as f32 / 2.0) / whole,
        half: Vec2::splat(side as f32 / 2.0) / whole,
    };
    let pixel = pixel.map(|v| {
        let s = grid_shift(corner, v.shift(), c.zoom, v.block.x);
        PixelView { size: Vec4::new(side as f32, side as f32, v.size.z, v.size.w), rim: Vec4::new(v.rim.x, s.x, s.y, v.rim.w), ..*v }
    });
    let plume = plume.map(|v| PlumeView {
        world_from_clip: (piece.get_clip_from_view() * t.to_matrix().inverse()).inverse(),
        cam: t.translation.extend(v.cam.w),
        count: Vec4::new(v.count.x, v.count.y, 0.0, 0.0).with_zw(pixel.map_or(Vec2::ZERO, |p| p.shift())),
        ..*v
    });
    let moving = (*t, Projection::custom(piece));
    let world = match parts {
        Some(ref p) if p.made == made => {
            for (mut c, _) in &mut cams {
                if !c.is_active {
                    c.is_active = true;
                }
            }
            p.world
        }
        old => {
            if let Some(p) = old {
                gone(&mut commands, &mut own, &p);
            }
            let format = bevy::render::render_resource::TextureFormat::Rgba8UnormSrgb;
            let mut picture = |side: u32, smooth: bool| {
                let mut img = Image::new_target_texture(side, side, format, None);
                img.sampler = if smooth { bevy::image::ImageSampler::linear() } else { bevy::image::ImageSampler::nearest() };
                images.add(img)
            };
            let world_img = picture(side, !super::quality::whole_ratio(share));
            let out_img = picture(canvas, false);
            // before the game camera and the one that lays the world over the window (quality.rs, order 1)
            let world = commands
                .spawn((
                    LensCamera,
                    Camera3d {
                        depth_texture_usages: (bevy::render::render_resource::TextureUsages::RENDER_ATTACHMENT
                            | bevy::render::render_resource::TextureUsages::TEXTURE_BINDING
                            | bevy::render::render_resource::TextureUsages::COPY_SRC)
                            .into(),
                        ..default()
                    },
                    Camera { order: -2, ..default() },
                    RenderTarget::Image(ImageRenderTarget { handle: world_img.clone(), scale_factor: dpi * share }),
                    *msaa,
                    *exposure,
                    bevy::core_pipeline::tonemapping::Tonemapping::None,
                    bevy::core_pipeline::tonemapping::DebandDither::Disabled,
                    bevy::pbr::ScreenSpaceTransmission { steps: 0, ..default() },
                    moving.clone(),
                ))
                .id();
            if let Some(b) = bloom {
                // its mips from the lens's own size: they start 512 high whatever the picture is
                let top = (side.max(8).next_power_of_two() / 2).max(8);
                commands.entity(world).insert(bevy::post_process::bloom::Bloom { max_mip_dimension: top, ..b.clone() });
            }
            if let Some(s) = shoulder {
                commands.entity(world).insert(*s);
            }
            if let Some(a) = ambient {
                commands.entity(world).insert(a.clone());
            }
            if smaa {
                commands.entity(world).insert(bevy::anti_alias::smaa::Smaa::default());
            }
            let layer = bevy::camera::visibility::RenderLayers::layer(LENS_LAYER);
            let canvas_cam = commands
                .spawn((
                    LensCamera,
                    LensCanvas,
                    Camera2d,
                    Camera { order: -1, ..default() },
                    RenderTarget::Image(ImageRenderTarget { handle: out_img.clone(), scale_factor: dpi }),
                    bevy::core_pipeline::tonemapping::Tonemapping::None,
                    bevy::core_pipeline::tonemapping::DebandDither::Disabled,
                    Msaa::Off,
                    layer,
                ))
                .id();
            let full = || Node { position_type: PositionType::Absolute, left: Val::Px(0.0), top: Val::Px(0.0), width: Val::Percent(100.0), height: Val::Percent(100.0), ..default() };
            let root = commands.spawn((full(), bevy::ui::UiTargetCamera(canvas_cam))).id();
            commands.spawn((full(), ZIndex(-1), ImageNode { image: world_img, image_mode: bevy::ui::widget::NodeImageMode::Stretch, ..default() }, ChildOf(root)));
            own.pool.set_root(root);
            lens.picture = Some(out_img);
            commands.insert_resource(LensParts { world, canvas: canvas_cam, root, made });
            world
        }
    };
    let mut e = commands.entity(world);
    e.insert(moving);
    if let Some(v) = pixel {
        e.insert(v);
    }
    if let Some(v) = plume {
        e.insert(v);
    }
    if let Some(f) = fog {
        e.insert(f.clone());
    }
}

/// The layer only the lens's canvas camera is on: no sprite of another camera's, no gizmo is drawn there.
const LENS_LAYER: usize = 30;

/// The signs over the world drawn again for the lens: its canvas and its camera stand in the game's for as long as
/// [`LensMarks`] runs. The gizmos are off meanwhile: they are in the world, the lens's camera sees the game's.
fn draw_lens_marks(world: &mut World) {
    let Some(lens_cam) = world.get_resource::<LensParts>().map(|p| p.world) else { return };
    let Ok(game_cam) = world.query_filtered::<Entity, With<RtsCamera>>().single(world) else { return };
    let d = world.resource::<GameConfig>().lens.diameter_px;
    // the camera made this frame is not computed yet: its signs come with the next
    let ready = world.get::<Camera>(lens_cam).is_some_and(|c| c.logical_viewport_size().is_some());
    world.resource_scope(|world, mut own: Mut<LensPaint>| {
        let paint = &mut own.paint;
        paint.begin_lens(world.resource::<Paint>(), d);
        if !ready {
            return;
        }
        std::mem::swap(paint, world.resource_mut::<Paint>().bypass_change_detection());
        let was = swap_cameras(world, game_cam, lens_cam, None);
        let gizmos = switch_gizmos(world, Some(false));
        world.run_schedule(LensMarks);
        switch_gizmos(world, gizmos);
        swap_cameras(world, game_cam, lens_cam, was);
        std::mem::swap(paint, world.resource_mut::<Paint>().bypass_change_detection());
        paint.keep_within(d);
    });
}

/// Puts one camera's values in the other's place, and the game camera's place in the world as it is drawn this frame
/// (`back`: as it was); returns what it was.
fn swap_cameras(world: &mut World, game: Entity, lens: Entity, back: Option<GlobalTransform>) -> Option<GlobalTransform> {
    let mut q = world.query::<&mut Camera>();
    if let Ok([mut a, mut b]) = q.get_many_mut(world, [game, lens]) {
        std::mem::swap(a.bypass_change_detection(), b.bypass_change_detection());
    }
    let at = back.or_else(|| world.get::<Transform>(game).map(|t| GlobalTransform::from(*t)))?;
    let mut gt = world.get_mut::<GlobalTransform>(game)?;
    Some(std::mem::replace(gt.bypass_change_detection(), at))
}

/// Switches the gizmos on or off (None: as they are); returns what they were.
fn switch_gizmos(world: &mut World, on: Option<bool>) -> Option<bool> {
    let mut store = world.get_resource_mut::<GizmoConfigStore>()?;
    let (c, _) = store.config_mut::<DefaultGizmoConfigGroup>();
    let was = c.enabled;
    c.enabled = on?;
    Some(was)
}

/// The lens's canvas onto its nodes.
#[allow(clippy::type_complexity)]
fn flush_lens(
    mut own: ResMut<LensPaint>,
    fonts: Option<Res<HudFonts>>,
    mut commands: Commands,
    mut nodes: super::paint::NodeQueries,
    mut layers: Query<&mut Node, (With<PaintLayer>, Without<PaintNode>)>,
) {
    let Some(fonts) = fonts else { return };
    let own = &mut *own;
    super::paint::lay_out(&own.paint, &fonts, &mut own.pool, &mut commands, &mut nodes, &mut layers);
}

#[cfg(test)]
mod tests {
    use bevy::ecs::system::RunSystemOnce;

    use super::*;

    fn world(screen: Screen) -> World {
        let mut w = World::new();
        w.insert_resource(GameConfig::load(concat!(env!("CARGO_MANIFEST_DIR"), "/config/game.toml").as_ref()).expect("the shipped config"));
        w.insert_resource(screen);
        w.insert_resource(Lens::default());
        w
    }

    #[test]
    fn a_tap_puts_the_lens_on_and_the_next_one_off_in_the_field_alone() {
        // Arrange
        let mut w = world(Screen::Play);
        let tap = |w: &mut World| {
            w.resource_mut::<Lens>().taps = 1;
            w.run_system_once(answer_taps).unwrap();
            w.resource::<Lens>().on
        };
        // Act, Assert
        assert!(tap(&mut w));
        w.insert_resource(Screen::Tank);
        assert!(tap(&mut w), "on a menu the tap is nobody's, the lens as it was");
        w.insert_resource(Screen::Play);
        assert!(!tap(&mut w));
    }

    #[test]
    fn the_lens_hides_over_the_interface_and_on_the_menus_and_comes_back() {
        // Arrange: on, its picture made, the mouse in the field and then on a panel
        let mut w = world(Screen::Play);
        w.spawn((Camera::default(), GlobalTransform::default(), RtsCamera { focus: Vec2::ZERO, focus_y: 0.0, yaw: 0.0, yaw_target: 0.0, dist: 80.0 }));
        *w.resource_mut::<Lens>() = Lens { on: true, picture: Some(Handle::default()), ..default() };
        w.insert_resource(Paint::default());
        let look = |w: &mut World, mouse: Vec2| {
            let mut p = w.resource_mut::<Paint>();
            p.begin(1280.0, 720.0, Some(mouse), false);
            p.solid(0.0, 0.0, 200.0, 100.0);
            p.begin(1280.0, 720.0, Some(mouse), false);
            w.run_system_once(place_lens).unwrap();
            (w.resource::<Lens>().at, w.resource::<Paint>().shape_count())
        };
        // Act, Assert: the picture and its ring round the mouse, or nothing at all
        assert_eq!(look(&mut w, Vec2::new(600.0, 400.0)), (Some(Vec2::new(600.0, 400.0)), 2));
        assert_eq!(look(&mut w, Vec2::new(50.0, 50.0)), (None, 0), "over the panel");
        w.insert_resource(Screen::SectorMap);
        assert_eq!(look(&mut w, Vec2::new(600.0, 400.0)), (None, 0), "on the map");
        w.insert_resource(Screen::Play);
        assert!(look(&mut w, Vec2::new(600.0, 400.0)).0.is_some(), "back in the field, as it was");
    }

    #[test]
    fn the_lens_canvas_has_the_mouse_in_its_middle_and_keeps_what_shows_on_it() {
        // Arrange
        let mut screen = Paint::default();
        screen.begin(2560.0, 1440.0, Some(Vec2::new(900.0, 700.0)), true);
        let mut p = Paint::default();
        // Act
        p.begin_lens(&screen, 150.0);
        p.fill_rect(70.0, 70.0, 10.0, 10.0, Color::WHITE);
        p.line(-50.0, 75.0, 400.0, 75.0, Color::WHITE, 1.0);
        p.fill_rect(300.0, 20.0, 10.0, 10.0, Color::WHITE);
        p.keep_within(150.0);
        // Assert: the screen's scale, no click, the box off it dropped
        assert_eq!((p.mouse, p.scale, p.w, p.click), (Vec2::splat(75.0), 2.0, 150.0, false));
        assert!(!p.over_ui());
        assert_eq!(p.shape_count(), 2);
    }

    #[test]
    fn a_tag_beside_the_cursor_goes_outside_the_ring_and_is_not_cut_by_the_lens() {
        // Arrange: a 1280 x 720 canvas, a tag 100 wide and 22 high
        let mut p = Paint::default();
        p.begin(1280.0, 720.0, None, false);
        let (by, size) = (Vec2::new(26.0, 22.0), Vec2::new(100.0, 22.0));
        let mid = Vec2::new(600.0, 300.0);
        // Act, Assert: off, its usual step
        assert_eq!(p.tag_at(mid, by, size), Some(mid + by));
        p.lens = LensAt::Ring(75.0);
        for (at, by, below) in [(mid, by, true), (mid, -by, false), (Vec2::new(5.0, 40.0), -by, true), (Vec2::new(1275.0, 700.0), by, false)] {
            let q = p.tag_at(at, by, size).unwrap();
            assert_eq!(q.y > at.y, below, "{at} {by}");
            assert!(if below { q.y >= at.y + 75.0 } else { q.y + size.y <= at.y - 75.0 }, "outside the ring: {at} {by}");
            assert!(q.x >= 0.0 && q.x + size.x <= 1280.0 && q.y >= 0.0 && q.y + size.y <= 720.0, "on the screen: {at} {by}");
        }
        let mut own = Paint::default();
        own.begin_lens(&p, 150.0);
        assert_eq!(own.tag_at(Vec2::splat(75.0), by, size), None, "not in the lens");
    }

    #[test]
    fn values_that_cannot_work_are_refused() {
        let c = world(Screen::Play).resource::<GameConfig>().lens.clone();
        assert!(c.check().is_ok());
        assert_eq!((c.diameter_px, c.zoom), (150.0, 3.0), "the director, 2026-12-28");
        for bad in [LensCfg { zoom: 1.0, ..c.clone() }, LensCfg { diameter_px: 0.0, ..c.clone() }, LensCfg { tap_s: 0.0, ..c.clone() }, LensCfg { ring_px: f32::NAN, ..c.clone() }] {
            assert!(bad.check().is_err(), "{bad:?}");
        }
    }
}
