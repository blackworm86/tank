//! The graphics quality, picked by itself (js/quality.js, P14). At start it reads the GPU's name and begins at a
//! level that GPU can hold (software 0, integrated 1, a small dedicated one 2, anything else 3), or at the level
//! saved for that GPU; in play (time running, the window focused) it steps down when the frames stay under
//! `ui.quality_down_fps` for `quality_down_s`, up again when they stay over `quality_up_fps` for `quality_up_s`,
//! never back over a level it had to leave. A step down that does not lift the frames by `quality_gain` nor over the
//! floor is followed by the next; when not even the lowest helps, the starting level comes back and the choice
//! stops: the frames are held by something else. `--quality 0-3` (or minima, bassa, media, alta) fixes it.
//!
//! A level sets the sun's shadows (`ui.quality_shadow_px`, 0 off; never on when `[render] mesh_shadows` is off), the
//! bloom (`ui.quality_bloom`, off: intensity 0), the SMAA (`ui.quality_smaa`) and the render scale
//! (`ui.quality_scale`, the JS's `ratio`): under 1 the 3D camera draws into an image that share of the window's side,
//! and a camera of its own lays it over the whole window, where the HUD is drawn at full size. The image's scale
//! factor is the window's times the share, so the 3D camera's logical size stays the window's and every
//! cursor-to-world mapping (`viewport_to_world`) keeps working unchanged.

use bevy::{light::DirectionalLightShadowMap, post_process::bloom::Bloom, prelude::*, render::renderer::RenderAdapterInfo, window::PrimaryWindow};

use crate::{config::GameConfig, content::data::Content, systems::combat::Battle};

/// The level names `--quality` takes, cheapest first.
pub const NAMES: [&str; 4] = ["minima", "bassa", "media", "alta"];

/// The level fixed on the command line (`--quality`), if any.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct QualityFixed(pub Option<usize>);

/// `--quality`'s word: a digit 0-3 or a level's name.
pub fn parse_level(s: &str) -> Option<usize> {
    NAMES.iter().position(|n| *n == s).or_else(|| s.parse::<usize>().ok().filter(|l| *l < NAMES.len()))
}

/// A first guess from the GPU's name (`qualityGuess`): software 0, integrated 1, small dedicated 2, anything else 3.
pub fn guess(gpu: &str) -> usize {
    let g = gpu.to_lowercase();
    if ["swiftshader", "basic render", "llvmpipe", "software"].iter().any(|k| g.contains(k)) {
        return 0;
    }
    if ["intel", "mali", "adreno", "powervr", "videocore"].iter().any(|k| g.contains(k)) {
        return 1;
    }
    let words: Vec<&str> = g.split(|c: char| !c.is_ascii_alphanumeric()).filter(|w| !w.is_empty()).collect();
    let digits = |w: &str| !w.is_empty() && w.chars().all(|c| c.is_ascii_digit());
    let small = words.windows(2).any(|w| w[0] == "mx" && w[1].len() == 3 && digits(w[1]))
        || words.iter().any(|w| w.len() == 5 && w.starts_with("mx") && digits(&w[2..]))
        || words.windows(2).any(|w| w[0] == "gt" && w[1].trim_end_matches('m').len() >= 3 && digits(w[1].trim_end_matches('m')))
        || words.windows(2).any(|w| w[0] == "gtx" && ["950", "960", "1050", "1060"].contains(&w[1].trim_end_matches('m')))
        || (g.contains("radeon") && ["vega", "graphics", "r5", "r7"].iter().any(|k| words.contains(k)));
    if small { 2 } else { 3 }
}

/// The automatic choice's numbers (`QUALITY_AUTO`, `ui.quality_*`) and what each level sets.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AutoRules {
    /// Under this many frames a second for `down_s` it steps down; over `up` for `up_s` it steps up.
    pub down: f32,
    /// See `down`.
    pub up: f32,
    /// See `down`.
    pub down_s: f32,
    /// See `down`.
    pub up_s: f32,
    /// Seconds ignored after a start or a change.
    pub warm_s: f32,
    /// A step down must lift the frames by this much (x) to count.
    pub gain: f32,
    /// The sun's shadow map by level, pixels (0: no shadows).
    pub shadow_px: Vec<u32>,
    /// The bloom by level.
    pub bloom: Vec<bool>,
    /// The 3D world's share of the window's side by level (1: the window itself).
    pub scale: Vec<f32>,
    /// The SMAA by level.
    pub smaa: Vec<bool>,
}

impl AutoRules {
    /// Read from `rules.ui`.
    pub fn from_content(c: &Content) -> Self {
        let num = |v: &toml::Value| v.as_float().or_else(|| v.as_integer().map(|i| i as f64));
        let n = |k: &str| c.rule("ui", k).and_then(num).unwrap_or(0.0) as f32;
        let list = |k: &str| -> Vec<f64> { c.rule("ui", k).and_then(|v| v.as_array()).map(|a| a.iter().filter_map(num).collect()).unwrap_or_default() };
        Self {
            down: n("quality_down_fps"),
            up: n("quality_up_fps"),
            down_s: n("quality_down_s"),
            up_s: n("quality_up_s"),
            warm_s: n("quality_warm_s"),
            gain: n("quality_gain"),
            shadow_px: list("quality_shadow_px").into_iter().map(|v| v as u32).collect(),
            bloom: list("quality_bloom").into_iter().map(|v| v > 0.5).collect(),
            scale: list("quality_scale").into_iter().map(|v| (v as f32).clamp(0.25, 1.0)).collect(),
            smaa: list("quality_smaa").into_iter().map(|v| v > 0.5).collect(),
        }
    }
}

/// The automatic choice's state (`QUALITY`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Pick {
    /// The level now.
    pub level: usize,
    /// The highest it may climb back to.
    pub ceil: usize,
    /// Whether it still chooses.
    pub auto: bool,
    /// A step down on trial: the level it left and the frames it had there.
    pub trial: Option<(usize, f32)>,
    /// Seconds still ignored.
    pub warm: f32,
    /// The window's seconds and frames.
    pub sum: f32,
    /// See `sum`.
    pub n: u32,
    /// Seconds over `up`.
    pub good: f32,
    /// The frames a second of the last window.
    pub fps: f32,
}

impl Pick {
    /// Starting at `level`, choosing by itself or not.
    pub fn new(level: usize, auto: bool, r: &AutoRules) -> Self {
        Self { level, ceil: NAMES.len() - 1, auto, warm: r.warm_s, ..Default::default() }
    }

    /// One frame of `dt` real seconds (`qualityTick`); `measurable`: time runs and the window has the focus. The new
    /// level and why, when it changes.
    pub fn tick(&mut self, r: &AutoRules, dt: f32, measurable: bool) -> Option<(usize, String)> {
        if !self.auto || dt <= 0.0 || dt > 0.25 {
            return None;
        }
        if !measurable {
            (self.sum, self.n, self.warm) = (0.0, 0, r.warm_s);
            return None;
        }
        if self.warm > 0.0 {
            self.warm -= dt;
            return None;
        }
        self.sum += dt;
        self.n += 1;
        if self.sum < r.down_s {
            return None;
        }
        let fps = self.n as f32 / self.sum;
        (self.fps, self.sum, self.n) = (fps, 0.0, 0);
        if let Some((from, was)) = self.trial {
            if fps >= was * r.gain || fps >= r.down {
                // it helped: stay, and never climb back over it
                (self.trial, self.ceil) = (None, self.level);
                return None;
            }
            if self.level > 0 {
                return Some(self.set(self.level - 1, format!("{fps:.0} fps"), r));
            }
            // no level helped: the cap is elsewhere, not the drawing
            (self.trial, self.ceil, self.auto) = (None, from, false);
            return Some(self.set(from, format!("nessun guadagno: {fps:.0} fps anche al minimo, il limite non è la grafica"), r));
        }
        if fps < r.down && self.level > 0 {
            self.trial = Some((self.level, fps));
            return Some(self.set(self.level - 1, format!("{fps:.0} fps"), r));
        }
        self.good = if fps >= r.up { self.good + r.down_s } else { 0.0 };
        if self.good >= r.up_s && self.level < self.ceil {
            return Some(self.set(self.level + 1, format!("{fps:.0} fps"), r));
        }
        None
    }

    fn set(&mut self, l: usize, why: String, r: &AutoRules) -> (usize, String) {
        (self.level, self.warm, self.sum, self.n, self.good) = (l, r.warm_s, 0.0, 0, 0.0);
        (l, why)
    }
}

/// The quality in play: the choice, the GPU it is saved for, its rules, the level last put on the renderer.
#[derive(Resource, Clone, Debug, Default)]
pub struct Quality {
    /// See the type.
    pub pick: Pick,
    /// See the type.
    pub gpu: String,
    /// See the type.
    pub rules: Option<AutoRules>,
    /// See the type.
    pub applied: Option<usize>,
}

impl Quality {
    /// The settings row's words: "automatica (bassa)" while it chooses, else the level fixed.
    pub fn label(&self) -> String {
        let name = NAMES[self.pick.level.min(NAMES.len() - 1)];
        if self.pick.auto { format!("automatica ({name})") } else { name.to_string() }
    }

    /// The settings row's click: automatic, then each level from the cheapest, then automatic again (starting from the
    /// GPU's guess). The choice is kept for this GPU.
    pub fn cycle(&mut self) {
        let Some(r) = self.rules.clone() else { return };
        self.pick = if self.pick.auto {
            Pick::new(0, false, &r)
        } else if self.pick.level + 1 < NAMES.len() {
            Pick::new(self.pick.level + 1, false, &r)
        } else {
            Pick::new(guess(&self.gpu), true, &r)
        };
        save(&self.gpu, self.pick.level, !self.pick.auto);
    }
}

/// Where the level reached is kept for the GPU (`qualitySave`): the user's data folder, `rustline/quality.toml`.
fn save_path() -> Option<std::path::PathBuf> {
    let base = std::env::var_os("APPDATA").or_else(|| std::env::var_os("XDG_DATA_HOME")).or_else(|| std::env::var_os("HOME"))?;
    Some(std::path::PathBuf::from(base).join("rustline").join("quality.toml"))
}

/// The level saved for `gpu`, if any.
fn load_saved(gpu: &str) -> Option<(usize, bool)> {
    let t: toml::Table = std::fs::read_to_string(save_path()?).ok()?.parse().ok()?;
    if t.get("gpu")?.as_str()? != gpu {
        return None;
    }
    let level = t.get("level")?.as_integer().map(|l| l as usize).filter(|l| *l < NAMES.len())?;
    Some((level, t.get("fixed").and_then(|f| f.as_bool()).unwrap_or(false)))
}

/// Keeps `level` for `gpu` (a private folder that cannot be written: not remembered).
fn save(gpu: &str, level: usize, fixed: bool) {
    let Some(p) = save_path() else { return };
    let mut t = toml::Table::new();
    t.insert("gpu".into(), gpu.into());
    t.insert("level".into(), (level as i64).into());
    t.insert("fixed".into(), fixed.into());
    if let Some(d) = p.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    let _ = std::fs::write(p, t.to_string());
}

/// Once the data are read: the starting level (fixed, saved for this GPU, or guessed).
fn start_quality(mut q: ResMut<Quality>, fixed: Option<Res<QualityFixed>>, content: Option<Res<Content>>, adapter: Option<Res<RenderAdapterInfo>>) {
    if q.rules.is_some() {
        return;
    }
    let Some(c) = content else { return };
    let r = AutoRules::from_content(&c);
    let gpu = adapter.map(|a| a.name.clone()).unwrap_or_default();
    let fixed = fixed.and_then(|f| f.0);
    let saved = load_saved(&gpu);
    let level = fixed.or(saved.map(|s| s.0)).unwrap_or_else(|| guess(&gpu));
    // fixed on the command line or in the settings (saved for this GPU), else it chooses by itself
    let auto = fixed.is_none() && !saved.is_some_and(|s| s.1);
    println!("rustline grafica: GPU «{gpu}», qualità {} ({})", NAMES[level], if auto { "automatica" } else { "fissata" });
    q.pick = Pick::new(level, auto, &r);
    (q.gpu, q.rules) = (gpu, Some(r));
}

/// The renderer's parts a level sets.
type Renderer<'w, 's> = (Query<'w, 's, &'static mut DirectionalLight>, Option<ResMut<'w, DirectionalLightShadowMap>>, Query<'w, 's, &'static mut Bloom>);

/// Every frame: the automatic choice, and the level put on the sun, its shadow map and the bloom when it changed (a
/// camera made later gets it too).
fn tick_quality(real: Res<Time<Real>>, vt: Res<Time<Virtual>>, cfg: Res<GameConfig>, mut q: ResMut<Quality>, windows: Query<&Window, With<PrimaryWindow>>, (mut suns, mut map, mut blooms): Renderer, battle: Option<ResMut<Battle>>) {
    let Some(r) = q.rules.clone() else { return };
    let focused = windows.single().is_ok_and(|w| w.focused);
    if let Some((l, why)) = q.pick.tick(&r, real.delta_secs(), focused && !vt.is_paused()) {
        let gpu = q.gpu.clone();
        save(&gpu, l, false);
        println!("rustline grafica: qualità {} ({why})", NAMES[l]);
        if let Some(mut b) = battle {
            b.say("Grafica", &format!("qualità {} (automatica, {why})", NAMES[l]));
        }
    }
    let l = q.pick.level;
    let px = r.shadow_px.get(l).copied().unwrap_or(0);
    let shadows = px > 0 && cfg.render.mesh_shadows;
    let bloom = if r.bloom.get(l).copied().unwrap_or(true) { cfg.fx.bloom } else { 0.0 };
    let fresh = blooms.iter().any(|b| (b.intensity - bloom).abs() > 1e-6) || suns.iter().any(|s| s.shadow_maps_enabled != shadows);
    if q.applied == Some(l) && !fresh {
        return;
    }
    for mut s in &mut suns {
        if s.shadow_maps_enabled != shadows {
            s.shadow_maps_enabled = shadows;
        }
    }
    if shadows
        && let Some(m) = map.as_deref_mut()
    {
        let size = (px as usize).min(cfg.render.shadow_map_px);
        if m.size != size {
            m.size = size;
        }
    }
    for mut b in &mut blooms {
        if (b.intensity - bloom).abs() > 1e-6 {
            b.intensity = bloom;
        }
    }
    q.applied = Some(l);
}

/// The voxels' own shadow (a second ray in their shader, `[render] shadows`, the costlier of the two) follows the sun's
/// shadow maps: at minima and bassa no shadow at all, as in the JS. Written only when it changes (a write reloads the
/// material's bind group).
fn voxel_shadow(cfg: Res<GameConfig>, q: Res<Quality>, boxes: Query<&MeshMaterial3d<super::voxel_render::VoxelMaterial>>, mut materials: ResMut<Assets<super::voxel_render::VoxelMaterial>>) {
    let (Some(r), Some(l)) = (q.rules.as_ref(), q.applied) else { return };
    let on = cfg.render.shadows && r.shadow_px.get(l).copied().unwrap_or(0) > 0;
    let want = if on { 1.0 } else { 0.0 };
    for h in &boxes {
        if materials.get(&h.0).is_some_and(|m| m.params.scale.w != want)
            && let Some(mut m) = materials.get_mut(&h.0)
        {
            m.params.scale.w = want;
        }
    }
}

/// The 3D world drawn smaller than the window (`ui.quality_scale`): the image it is drawn into, the camera and the
/// sprite that lay it over the window, and what was last applied.
#[derive(Resource, Default)]
pub struct WorldScale {
    /// The image, while the share is under 1.
    pub image: Option<Handle<Image>>,
    /// The camera over the window and its sprite.
    pub cover: Option<(Entity, Entity)>,
    /// The share and the image's size last applied.
    pub applied: Option<(f32, UVec2)>,
}

/// The layer only the cover camera and its sprite are on: the gizmos and the world stay off it.
const COVER_LAYER: usize = 31;

/// The image's size for a window `w` x `h` physical pixels at `share` of the side, at least a pixel each way.
///
/// ```
/// use bevy::math::UVec2;
/// assert_eq!(rustline::presentation::quality::scaled_size(1920, 1080, 0.5), UVec2::new(960, 540));
/// assert_eq!(rustline::presentation::quality::scaled_size(1, 1, 0.4), UVec2::new(1, 1));
/// ```
pub fn scaled_size(w: u32, h: u32, share: f32) -> UVec2 {
    UVec2::new(((w as f32 * share).round() as u32).max(1), ((h as f32 * share).round() as u32).max(1))
}

/// Whether the enlargement keeps hard pixels: a whole ratio (0.5: each pixel a 2x2 block) is read nearest, any other
/// share smoothed (nearest would make blocks of uneven sizes).
///
/// ```
/// assert!(rustline::presentation::quality::whole_ratio(0.5));
/// assert!(!rustline::presentation::quality::whole_ratio(0.75));
/// ```
pub fn whole_ratio(share: f32) -> bool {
    let r = 1.0 / share;
    (r - r.round()).abs() < 1e-3
}

/// Puts the level's render scale and SMAA on the 3D camera: under 1 it draws into an image of that share and the
/// cover camera shows it over the window; at 1 it draws to the window again. Redone when the share or the window's
/// size changes.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn world_scale(
    mut commands: Commands,
    q: Res<Quality>,
    cfg: Res<GameConfig>,
    windows: Query<&Window, With<PrimaryWindow>>,
    mut cams: Query<(Entity, &mut bevy::camera::RenderTarget, Has<bevy::anti_alias::smaa::Smaa>), With<Camera3d>>,
    mut ws: ResMut<WorldScale>,
    mut images: ResMut<Assets<Image>>,
    mut sprites: Query<&mut Sprite>,
) {
    let (Some(r), Some(l)) = (q.rules.as_ref(), q.applied) else { return };
    let Ok(win) = windows.single() else { return };
    let smaa = cfg.render.smaa && r.smaa.get(l).copied().unwrap_or(true);
    for (e, _, has) in &cams {
        if smaa && !has {
            commands.entity(e).insert(bevy::anti_alias::smaa::Smaa::default());
        } else if !smaa && has {
            commands.entity(e).remove::<bevy::anti_alias::smaa::Smaa>();
        }
    }
    let share = r.scale.get(l).copied().unwrap_or(1.0);
    let (pw, ph) = (win.resolution.physical_width(), win.resolution.physical_height());
    let size = scaled_size(pw, ph, share);
    if cams.is_empty() {
        // no world (the title, the campaign's screens): the cover and its last picture go
        if let Some((cam, sprite)) = ws.cover.take() {
            commands.entity(cam).despawn();
            commands.entity(sprite).despawn();
        }
        (ws.image, ws.applied) = (None, None);
        return;
    }
    if pw == 0 || ph == 0 {
        return;
    }
    // a camera made since (a new map's) draws to the window: redo it
    let fresh = cams.iter().any(|(_, t, _)| (share < 0.999) != matches!(*t, bevy::camera::RenderTarget::Image(_)));
    if ws.applied == Some((share, size)) && !fresh {
        return;
    }
    ws.applied = Some((share, size));
    if share >= 0.999 {
        for (_, mut t, _) in &mut cams {
            *t = bevy::camera::RenderTarget::Window(bevy::window::WindowRef::Primary);
        }
        if let Some((cam, sprite)) = ws.cover.take() {
            commands.entity(cam).despawn();
            commands.entity(sprite).despawn();
        }
        ws.image = None;
        return;
    }
    let mut img = Image::new_target_texture(size.x, size.y, bevy::render::render_resource::TextureFormat::Rgba8UnormSrgb, None);
    img.sampler = if whole_ratio(share) { bevy::image::ImageSampler::nearest() } else { bevy::image::ImageSampler::linear() };
    let handle = images.add(img);
    let target = bevy::camera::ImageRenderTarget { handle: handle.clone(), scale_factor: win.resolution.scale_factor() * share };
    for (_, mut t, _) in &mut cams {
        *t = bevy::camera::RenderTarget::Image(target.clone());
    }
    let cover_size = Vec2::new(win.width(), win.height());
    match ws.cover {
        Some((_, sprite)) if sprites.get_mut(sprite).is_ok() => {
            let mut sp = sprites.get_mut(sprite).expect("checked above");
            sp.image = handle.clone();
            sp.custom_size = Some(cover_size);
        }
        _ => {
            let layer = bevy::camera::visibility::RenderLayers::layer(COVER_LAYER);
            // after the 3D camera (order 0), under the loading screen's (100); the HUD goes to the highest-order
            // camera on the window (bevy_ui DefaultUiCamera), this one
            let cam = commands
                .spawn((
                    Camera2d,
                    Camera { order: 1, ..default() },
                    bevy::core_pipeline::tonemapping::Tonemapping::None,
                    bevy::core_pipeline::tonemapping::DebandDither::Disabled,
                    Msaa::Off,
                    layer.clone(),
                ))
                .id();
            let sprite = commands.spawn((Sprite { image: handle.clone(), custom_size: Some(cover_size), ..default() }, layer)).id();
            ws.cover = Some((cam, sprite));
        }
    }
    ws.image = Some(handle);
    println!("rustline grafica: mondo disegnato a {}x{} ({:.0}% del lato), allargato a {pw}x{ph}", size.x, size.y, share * 100.0);
}

/// The graphics quality.
pub struct QualityPlugin;

impl Plugin for QualityPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Quality>().init_resource::<WorldScale>().add_systems(Update, (start_quality, tick_quality, voxel_shadow, world_scale).chain());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn r() -> AutoRules {
        let c = crate::content::data::load("data".as_ref()).unwrap().0;
        AutoRules::from_content(&c)
    }

    /// Frames of `fps` for `secs`, measurable; the last change.
    fn run(p: &mut Pick, r: &AutoRules, fps: f32, secs: f32) -> Option<(usize, String)> {
        let mut last = None;
        for _ in 0..(secs * fps) as usize {
            if let Some(c) = p.tick(r, 1.0 / fps, true) {
                last = Some(c);
            }
        }
        last
    }

    #[test]
    fn the_gpu_name_gives_the_first_guess() {
        assert_eq!(guess("Microsoft Basic Render Driver"), 0);
        assert_eq!(guess("Intel(R) Iris(R) Xe Graphics"), 1);
        assert_eq!(guess("NVIDIA GeForce MX450"), 2);
        assert_eq!(guess("NVIDIA GeForce GTX 1050"), 2);
        assert_eq!(guess("NVIDIA GeForce RTX 4070"), 3);
        assert_eq!(guess(""), 3);
    }

    #[test]
    fn quality_takes_a_digit_or_a_name() {
        assert_eq!((parse_level("0"), parse_level("media"), parse_level("4"), parse_level("ultra")), (Some(0), Some(2), None, None));
    }

    #[test]
    fn slow_frames_step_it_down_and_it_does_not_climb_back_over_what_helped() {
        let r = r();
        let mut p = Pick::new(3, true, &r);
        assert_eq!(run(&mut p, &r, 30.0, r.warm_s + r.down_s + 0.2).map(|c| c.0), Some(2));
        // the step down helped: 50 fps, over the floor
        run(&mut p, &r, 50.0, r.warm_s + r.down_s + 0.2);
        assert_eq!((p.level, p.ceil, p.trial), (2, 2, None));
        // fast frames for long: it stays, its ceiling is 2
        run(&mut p, &r, 90.0, 30.0);
        assert_eq!(p.level, 2);
    }

    #[test]
    fn fast_frames_step_it_up_and_no_gain_at_the_bottom_gives_the_start_back_and_stops() {
        let r = r();
        let mut p = Pick::new(1, true, &r);
        run(&mut p, &r, 90.0, r.warm_s + r.up_s + r.down_s * 2.0);
        assert_eq!(p.level, 2, "up after up_s over up");
        let mut q = Pick::new(2, true, &r);
        // 30 fps whatever the level: down to 0, then back to 2 and the choice stops
        run(&mut q, &r, 30.0, 60.0);
        assert_eq!((q.level, q.auto), (2, false));
    }

    #[test]
    fn a_fixed_level_does_not_move_and_the_levels_have_their_numbers() {
        let r = r();
        let mut p = Pick::new(0, false, &r);
        run(&mut p, &r, 200.0, 30.0);
        assert_eq!(p.level, 0);
        assert_eq!((r.shadow_px.len(), r.bloom.len(), r.scale.len(), r.smaa.len()), (NAMES.len(), NAMES.len(), NAMES.len(), NAMES.len()));
        // the integrated GPUs' level draws a quarter of the pixels, in clean 2x2 blocks; the top one the window's own
        assert!(r.scale[1] <= 0.5 && whole_ratio(r.scale[1]) && r.scale[3] == 1.0 && !r.smaa[1]);
        assert!(r.shadow_px[0] == 0 && r.shadow_px[3] > 0 && !r.bloom[0] && r.bloom[3]);
    }
}
