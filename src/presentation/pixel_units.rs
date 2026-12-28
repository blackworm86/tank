//! The pixel-art filter on the units (prototype, the director's choice "Sì, solo unità", 2026-12-16): the soldiers,
//! the vehicles with the player's tank, and as `[pixel_units]` says the props, the trees, the bushes and the grass, drawn in blocks
//! of N × N screen pixels with a dark outline, while the voxel world stays at full resolution as it is
//! (assets/shaders/post_fx_pixel_units.wesl).
//!
//! How, with the one game camera untouched (mouse, aim, orders, selection, HUD and aids see the same camera as before):
//! the units are already drawn in the transmissive pass after the map and the x-ray twins (aids.rs
//! `units_after_twins`); with the filter on, the props, trees, bushes and grass join them there (their materials let a trace
//! of light through, as the units' do). Just before that pass ([`pixel_units_before`]) the map's colour and depth are
//! copied aside and the depth is cleared, so the pass draws the units alone, whole, over everything. Just after it
//! ([`pixel_units_composite`]) a fullscreen pass reads the units at the middle pixel of each N × N block (a render at
//! 1/N resolution, sampled nearest), compares each screen pixel's map depth with the block's unit depth (the nearer
//! wins, so a wall still hides a man pixel by pixel), draws a 1-block dark outline round the silhouettes (and between
//! a unit and one well behind it), and writes back colour and depth, so the smoke after it (plumes_pass.rs) meets the
//! blocky units.
//!
//! The rounds in flight (tracer_view.rs, tank_view.rs `show_shells`) are always drawn there, so they go in blocks too.
//! What is drawn after the composite reads the block side from [`PixelView::blocks`] and makes its own blocks: the
//! smoke, fire and blasts march once a block (plumes_pass.rs), the sparks and puffs show each block's middle
//! (fx_view.rs).
//!
//! What is built of voxels (the director, 2026-12-17: "anche per gli edifici"; `[pixel_units] buildings`): buildings,
//! walls, cover and rubble are drawn by the world's ray marcher, not as meshes, so they cannot join the units' pass.
//! Instead, with the filter on, the voxel pass marks their pixels in the colour's alpha ([`mark_built`],
//! voxel_env_world.wesl), and the same composite makes their blocks from the map's copy: a block whose middle pixel is
//! built shows that pixel on all its pixels that are built or lie behind it, with the same outline where it stands
//! `built_gap_m` in front of what is beside it. The ground and the water are read pixel by pixel as before. The
//! x-ray twins leave the alpha as they find it (aids.rs), so a twin over a wall goes in blocks with the wall.
//!
//! N follows the zoom in whole steps: the screen pixels a `pixel_m` (half a voxel, 12.5 cm) covers at the distance the
//! camera looks at, rounded, within `min_px..=max_px` ([`block_px`]). F12 turns it on and off (design/tasti.md). The
//! settings' «Filtro pixel: fine» halves it ([`fine_side`]; the director, 2026-12-21: the normal blocks were hard to
//! read), down to one pixel, where only the outline is left.
//!
//! Known limits of the prototype: the blocks are fixed to the screen, so units shimmer as the camera moves; units behind
//! a pixelated prop or tree lose their green x-ray twin (the twins see only the map's depth); the green twins inside
//! smoke meet the blocky depth and fray at the edges; what is built is one layer, so a wall's pixel in a block whose
//! middle is ground shows that ground's colour, and windows, beams and poles thinner than a block come and go.

use bevy::{
    core_pipeline::{
        Core3d, Core3dSystems, FullscreenShader,
        core_3d::{CORE_3D_DEPTH_FORMAT, main_opaque_pass_3d, main_transparent_pass_3d},
    },
    pbr::main_transmissive_pass_3d,
    prelude::*,
    render::{
        Render, RenderApp, RenderStartup, RenderSystems,
        camera::ExtractedCamera,
        extract_component::{ComponentUniforms, DynamicUniformIndex, ExtractComponent, ExtractComponentPlugin, UniformComponentPlugin},
        render_resource::{
            BindGroupEntries, BindGroupLayoutDescriptor, BindGroupLayoutEntries, CachedRenderPipelineId, ColorTargetState, ColorWrites,
            CompareFunction, DepthBiasState, DepthStencilState, Extent3d, FragmentState, LoadOp, PipelineCache, RenderPassDescriptor,
            RenderPipelineDescriptor, ShaderStages, ShaderType, SpecializedRenderPipeline, SpecializedRenderPipelines, StencilState, StoreOp,
            TextureDescriptor, TextureDimension, TextureFormat, TextureSampleType, TextureUsages,
            binding_types::{texture_2d, texture_depth_2d, uniform_buffer},
        },
        renderer::{RenderContext, RenderDevice, ViewQuery},
        texture::{CachedTexture, TextureCache},
        view::{ExtractedView, ViewDepthStencilTexture, ViewTarget},
    },
    shader::Shader,
    window::PrimaryWindow,
};
use serde::Deserialize;

use super::{
    bushes_view::BushPart,
    camera::RtsCamera,
    fog_view::{DecorPart, FogMat},
    props_view::PropPart,
    trees_view::TreePart,
    voxel_render::VoxelMaterial,
};
use crate::config::GameConfig;

/// The composite pass's shader.
const PIXEL_SHADER: &str = "embedded://rustline/shaders/post_fx_pixel_units.wesl";

/// The light a pixelated prop's, tree's or bush's material lets through: none to see, enough for Bevy to draw it in the
/// transmissive pass with the units (the same trace as aids.rs `UNIT_TRANSMISSION`).
pub(crate) const PIXEL_TRANSMISSION: f32 = 1e-4;

/// Below this, the camera looks too flat for its distance to the ground to be measured along its view: the rig's
/// distance is used.
const FLAT_LOOK: f32 = 0.05;

/// `[pixel_units]` in config/game.toml: the filter's look.
#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct PixelUnitsCfg {
    /// On at the start (F12 turns it on and off while playing).
    pub on: bool,
    /// The world size of one block at the distance the camera looks at, metres (half a voxel: the units look built at
    /// the voxels' scale).
    pub pixel_m: f32,
    /// The smallest block side, screen pixels (far zoom) ...
    pub min_px: u32,
    /// ... and the largest (near zoom).
    pub max_px: u32,
    /// The dark outline round the silhouettes, one block wide.
    pub outline: bool,
    /// Its colour, sRGB 0xRRGGBB.
    pub outline_color: u32,
    /// The outline also runs where a unit stands in front of another at least this many metres behind it.
    pub outline_gap_m: f32,
    /// The props (wrecks, barrels, hay, cheval-de-frise) pixelated with the units.
    pub props: bool,
    /// The trees too.
    pub trees: bool,
    /// The bushes too.
    pub bushes: bool,
    /// The grass, the tall grass, the wheat and the loose stones too (the director, 2026-12-17: «voglio che anche
    /// l'erba sia pixelata»).
    pub grass: bool,
    /// What is built of voxels too (buildings, walls, cover, rubble: the materials with `built = true`), the ground and
    /// the water left as they are.
    pub buildings: bool,
    /// The outline of what is built runs where it stands at least this many metres in front of what is beside it on
    /// the screen (a roof against the ground behind, a house before another): wider than the units' `outline_gap_m`,
    /// so windows, parapets and rubble take no line.
    pub built_gap_m: f32,
    /// The blocks held on the ground while the camera pans: the camera's drawn position moves in whole screen pixels
    /// at the focus ([`snap_eye`], a few centimetres, the rig itself untouched) and the block grid moves with it
    /// ([`grid_offset`]). Off: the grid stays still on the screen and the blocks crawl over what pans under it.
    pub anchor: bool,
    /// The outline round a silhouette runs only where it stands at least this many metres in front of what the map
    /// shows beside it (0: everywhere, as before). The grass and the stones take no outline at all, whatever this says
    /// (their material marks them, fog_view.rs `FogParams::mesh`): with the grass in blocks every tuft had a black rim
    /// and the ground went speckled.
    pub rim_gap_m: f32,
    /// «Filtro pixel: fine» when the player has not chosen yet (the settings keep the choice, [`load_fine`]): the
    /// director, 2026-12-21, found the normal blocks hard to read and asked for twice the resolution.
    pub fine: bool,
    /// The fine filter's block side is the normal one times this, rounded ([`fine_side`]): 0.5 halves it.
    pub fine_scale: f32,
    /// ... never under this many pixels (1: every pixel its own block, the outline alone left).
    pub fine_min_px: u32,
}

impl PixelUnitsCfg {
    /// Why the values cannot work, if they cannot.
    ///
    /// ```
    /// # let cfg = rustline::config::GameConfig::load(std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("config/game.toml").as_path()).unwrap();
    /// let mut c = cfg.pixel_units.clone();
    /// assert!(c.check().is_ok());
    /// c.min_px = c.max_px + 1;
    /// assert!(c.check().is_err());
    /// ```
    pub fn check(&self) -> Result<(), String> {
        if !(self.pixel_m.is_finite() && self.pixel_m > 0.0) {
            return Err(format!("pixel_m {} must be more than 0", self.pixel_m));
        }
        if self.min_px == 0 || self.max_px < self.min_px {
            return Err(format!("min_px {} and max_px {}: 1 <= min_px <= max_px", self.min_px, self.max_px));
        }
        if !(self.outline_gap_m.is_finite() && self.outline_gap_m >= 0.0) {
            return Err(format!("outline_gap_m {} must be 0 or more", self.outline_gap_m));
        }
        if !(self.built_gap_m.is_finite() && self.built_gap_m >= 0.0) {
            return Err(format!("built_gap_m {} must be 0 or more", self.built_gap_m));
        }
        if !(self.rim_gap_m.is_finite() && self.rim_gap_m >= 0.0) {
            return Err(format!("rim_gap_m {} must be 0 or more", self.rim_gap_m));
        }
        if !(self.fine_scale.is_finite() && self.fine_scale > 0.0 && self.fine_scale <= 1.0) {
            return Err(format!("fine_scale {} must be over 0 and at most 1", self.fine_scale));
        }
        if self.fine_min_px == 0 || self.fine_min_px > self.max_px {
            return Err(format!("fine_min_px {}: 1 <= fine_min_px <= max_px {}", self.fine_min_px, self.max_px));
        }
        Ok(())
    }
}

/// The block side in screen pixels: how many pixels `pixel_m` covers at `dist_m` from a perspective camera of vertical
/// field `fov` (radians) on a view `view_h_px` high, rounded to a whole number, within `min_px..=max_px`.
///
/// ```
/// # let cfg = rustline::config::GameConfig::load(std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("config/game.toml").as_path()).unwrap();
/// use rustline::presentation::pixel_units::block_px;
/// let c = &cfg.pixel_units;
/// let fov = 32f32.to_radians();
/// // 1080 pixels over the 48 m the view spans 84 m away: 22.4 pixels a metre, 2.8 for 12.5 cm
/// assert_eq!(block_px(1080.0, fov, 84.0, c), 3);
/// assert_eq!(block_px(1080.0, fov, 35.0, c), 7);
/// assert_eq!(block_px(1080.0, fov, 160.0, c), c.min_px.max(1));
/// ```
pub fn block_px(view_h_px: f32, fov: f32, dist_m: f32, cfg: &PixelUnitsCfg) -> u32 {
    let span_m = 2.0 * dist_m.max(0.01) * (fov * 0.5).tan();
    let n = (cfg.pixel_m * view_h_px / span_m.max(1e-3)).round();
    (n.max(0.0) as u32).clamp(cfg.min_px, cfg.max_px)
}

/// The fine filter's block side from the normal one `n`: `n` times `fine_scale`, rounded (half a pixel up), never
/// under `fine_min_px`. Halving: 3 gives 2, 7 gives 4, 2 gives 1.
///
/// ```
/// # let cfg = rustline::config::GameConfig::load(std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("config/game.toml").as_path()).unwrap();
/// use rustline::presentation::pixel_units::fine_side;
/// let c = &cfg.pixel_units;
/// assert_eq!([2, 3, 4, 5, 7, 12].map(|n| fine_side(n, c)), [1, 2, 2, 3, 4, 6]);
/// ```
pub fn fine_side(n: u32, cfg: &PixelUnitsCfg) -> u32 {
    ((n as f32 * cfg.fine_scale).round() as u32).max(cfg.fine_min_px)
}

/// How far the camera at `eye`, looking along `forward`, is from the plane `ground_y` high where its look meets it,
/// metres; `fallback` when it looks too flat to meet it.
///
/// ```
/// use bevy::math::Vec3;
/// use rustline::presentation::pixel_units::look_distance;
/// let d = look_distance(Vec3::new(0.0, 30.0, 40.0), Vec3::new(0.0, -0.6, -0.8), 0.0, 84.0);
/// assert!((d - 50.0).abs() < 1e-4);
/// assert_eq!(look_distance(Vec3::ZERO, Vec3::X, 0.0, 84.0), 84.0);
/// ```
pub fn look_distance(eye: Vec3, forward: Vec3, ground_y: f32, fallback: f32) -> f32 {
    if forward.y < -FLAT_LOOK && eye.y > ground_y { (eye.y - ground_y) / -forward.y } else { fallback }
}

/// The shift of the block grid, whole pixels from 0 to `side - 1`, that keeps the blocks on the ground while the camera
/// pans: the eye at `eye`, its `right` and `up` axes, `m_per_px` metres a screen pixel at the focus, blocks `side`
/// pixels wide. A point at the focus distance moves on the screen by as many pixels as the eye moves along `right` and
/// `up` (right: left on the screen; up: down, the screen's y going down), so the grid shifts by as much and the point
/// keeps its place in its block. Nearer or farther things move a little more or less than the grid, and turning or
/// zooming moves everything: there the blocks still crawl.
///
/// ```
/// use bevy::math::{Vec2, Vec3};
/// use rustline::presentation::pixel_units::grid_offset;
/// // a block of 4 pixels, 0.25 m a pixel: one block is a metre on the ground
/// let at = |x: f32, y: f32| grid_offset(Vec3::new(x, y, 0.0), Vec3::X, Vec3::Y, 0.25, 4);
/// assert_eq!(at(0.0, 0.0), Vec2::ZERO);
/// assert_eq!(at(0.5, 0.0), Vec2::new(2.0, 0.0));
/// assert_eq!(at(1.0, 0.0), Vec2::ZERO);
/// assert_eq!(at(0.0, 0.25), Vec2::new(0.0, 3.0));
/// assert_eq!(grid_offset(Vec3::ONE, Vec3::X, Vec3::Y, 0.25, 1), Vec2::ZERO);
/// ```
pub fn grid_offset(eye: Vec3, right: Vec3, up: Vec3, m_per_px: f32, side: u32) -> Vec2 {
    if side <= 1 || !(m_per_px.is_finite() && m_per_px > 0.0) {
        return Vec2::ZERO;
    }
    // f64: the eye is hundreds of metres out, thousands of pixels, and only the part within a block counts
    let n = f64::from(side);
    let along = |axis: Vec3, sign: f64| {
        let px = sign * f64::from(eye.dot(axis)) / f64::from(m_per_px);
        (px.round().rem_euclid(n)) as f32
    };
    Vec2::new(along(right, 1.0), along(up, -1.0))
}

/// The eye moved the least along `right` and `up` that puts it on whole screen pixels of `m_per_px` metres: a point
/// at the focus distance then moves on the screen by whole pixels only, so it meets the blocks' middles at the same
/// spot of it frame after frame and its blocks do not flicker. Less than half a pixel each way, a few centimetres.
///
/// ```
/// use bevy::math::Vec3;
/// use rustline::presentation::pixel_units::snap_eye;
/// let e = snap_eye(Vec3::new(1.03, 2.0, 7.0), Vec3::X, Vec3::Y, 0.25);
/// assert!((e - Vec3::new(1.0, 2.0, 7.0)).length() < 1e-5);
/// assert_eq!(snap_eye(Vec3::ONE, Vec3::X, Vec3::Y, 0.0), Vec3::ONE);
/// ```
pub fn snap_eye(eye: Vec3, right: Vec3, up: Vec3, m_per_px: f32) -> Vec3 {
    if !(m_per_px.is_finite() && m_per_px > 0.0) {
        return eye;
    }
    let m = f64::from(m_per_px);
    let back = |axis: Vec3| {
        let px = f64::from(eye.dot(axis)) / m;
        ((px.round() - px) * m) as f32
    };
    eye + right * back(right) + up * back(up)
}

/// Whether the filter is on now (F12).
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PixelUnits {
    /// On.
    pub on: bool,
    /// The block grid held still on the screen instead of moving with the camera ([`grid_offset`]): only the pan run
    /// sets it, to show the two side by side.
    pub fixed_grid: bool,
    /// «Filtro pixel: fine»: blocks of [`fine_side`] instead of [`block_px`] (the settings, saved with [`save_fine`]).
    pub fine: bool,
}

/// Where the filter's choice is kept: the user's data folder, `rustline/filtro-pixel.toml`, beside the quality's.
fn prefs_path() -> Option<std::path::PathBuf> {
    let base = std::env::var_os("APPDATA").or_else(|| std::env::var_os("XDG_DATA_HOME")).or_else(|| std::env::var_os("HOME"))?;
    Some(std::path::PathBuf::from(base).join("rustline").join("filtro-pixel.toml"))
}

/// «Fine» or «normale» as the settings last kept it (`None`: never chosen, or the file unreadable).
pub fn load_fine() -> Option<bool> {
    let t: toml::Table = std::fs::read_to_string(prefs_path()?).ok()?.parse().ok()?;
    t.get("fine")?.as_bool()
}

/// Keeps the choice (a folder that cannot be written: not remembered).
pub fn save_fine(fine: bool) {
    let Some(p) = prefs_path() else { return };
    let mut t = toml::Table::new();
    t.insert("fine".into(), fine.into());
    if let Some(d) = p.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    let _ = std::fs::write(p, t.to_string());
}

/// What the composite pass needs of the view this frame, on the game camera (post_fx_pixel_units.wesl `PixelView`,
/// same order).
#[derive(Component, ExtractComponent, Clone, Copy, Debug, Default, ShaderType)]
#[extract_app(RenderApp)]
pub struct PixelView {
    /// The block side, pixels (x); the camera's near plane, metres (y); `outline_gap_m` (z); the outline on 1 / off 0 (w).
    pub block: Vec4,
    /// The outline's colour, linear (rgb); `built_gap_m` (w).
    pub outline: Vec4,
    /// The view's size, pixels (xy); the filter on 1 / off 0 (z); what is built in blocks too 1 / not 0 (w).
    pub size: Vec4,
    /// `rim_gap_m` (x); the grid's shift, whole pixels 0 to block side - 1 ([`grid_offset`], yz).
    pub rim: Vec4,
}

impl PixelView {
    /// The filter is on for this view.
    pub fn on(&self) -> bool {
        self.size.z > 0.5
    }

    /// The block side in the view's pixels while the filter is on, else `None`: what draws itself in blocks (the
    /// rounds, the smoke, the sparks) or must be at least a block wide to be seen reads it.
    pub fn blocks(&self) -> Option<f32> {
        self.on().then_some(self.block.x.max(1.0))
    }

    /// The grid's shift, pixels: block `b` covers the pixels `p` with `floor((p + shift) / side) = b`. Everything drawn
    /// in blocks adds it, so all of it shares one grid, and that grid moves with the ground.
    pub fn shift(&self) -> Vec2 {
        Vec2::new(self.rim.y, self.rim.z)
    }
}

/// The composite pass in the render world's `Core3d`: the smoke's pass comes after it (plumes_pass.rs), so it meets the
/// blocky units.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct PixelCompositeSet;

/// The filter's plugin: the state and F12, the view's values, the materials that join the units, the photo run, and the
/// two passes in the render world.
pub struct PixelUnitsPlugin;

impl Plugin for PixelUnitsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<PixelUnits>()
            .add_plugins((ExtractComponentPlugin::<PixelView>::default(), UniformComponentPlugin::<PixelView>::default()))
            .add_systems(Startup, start_state)
            .add_systems(Update, (toggle_key, mark_materials, mark_built).chain())
            .add_systems(PostUpdate, feed_view.before(bevy::transform::TransformSystems::Propagate))
            .add_systems(Last, (drive_pixel_run, drive_pixel_pan));
        let Some(render) = app.get_sub_app_mut(RenderApp) else { return };
        render
            .init_resource::<SpecializedRenderPipelines<PixelPipeline>>()
            .add_systems(RenderStartup, init_pipeline)
            .add_systems(Render, (prepare_pipelines.in_set(RenderSystems::Prepare), prepare_textures.in_set(RenderSystems::PrepareResources)))
            .add_systems(
                Core3d,
                (
                    pixel_units_before.after(main_opaque_pass_3d).before(main_transmissive_pass_3d),
                    pixel_units_composite.after(main_transmissive_pass_3d).before(main_transparent_pass_3d).in_set(PixelCompositeSet),
                )
                    .in_set(Core3dSystems::MainPass),
            );
    }
}

/// Startup: the filter as `[pixel_units] on` says.
fn start_state(cfg: Res<GameConfig>, mut state: ResMut<PixelUnits>) {
    state.on = cfg.pixel_units.on;
    state.fine = load_fine().unwrap_or(cfg.pixel_units.fine);
}

/// F12 turns the filter on and off, anywhere (a development key: design/tasti.md).
fn toggle_key(keys: Res<ButtonInput<KeyCode>>, mut state: ResMut<PixelUnits>) {
    if keys.just_pressed(KeyCode::F12) {
        state.on = !state.on;
        println!("rustline filtro pixel: {}", if state.on { "acceso" } else { "spento" });
    }
}

/// The materials made to let a trace of light through, to be set back when the filter goes off.
#[derive(Default)]
struct Marked {
    std: std::collections::HashSet<AssetId<StandardMaterial>>,
    fog: std::collections::HashSet<AssetId<FogMat>>,
}

/// With the filter on, the props', trees' and bushes' materials (as `[pixel_units]` picks them) go to the transmissive
/// pass with the units: each new mesh as it comes, all of them when the filter comes on; off, they go back.
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
fn mark_materials(
    cfg: Res<GameConfig>,
    state: Res<PixelUnits>,
    mut std_mats: ResMut<Assets<StandardMaterial>>,
    mut fog_mats: ResMut<Assets<FogMat>>,
    mut marked: Local<Marked>,
    stds: Query<(Entity, Ref<MeshMaterial3d<StandardMaterial>>)>,
    fogs: Query<(Entity, Ref<MeshMaterial3d<FogMat>>)>,
    parents: Query<&ChildOf>,
    groups: Query<(Has<PropPart>, Has<TreePart>, Has<BushPart>, Has<DecorPart>)>,
) {
    let c = &cfg.pixel_units;
    if state.is_changed() && !state.on {
        for id in marked.std.drain() {
            if let Some(mut m) = std_mats.get_mut(id) {
                m.specular_transmission = 0.0;
            }
        }
        for id in marked.fog.drain() {
            if let Some(mut m) = fog_mats.get_mut(id) {
                m.base.specular_transmission = 0.0;
            }
        }
        return;
    }
    if !state.on {
        return;
    }
    let all = state.is_changed();
    let picked = |e: Entity| {
        std::iter::once(e)
            .chain(parents.iter_ancestors(e))
            .any(|a| groups.get(a).is_ok_and(|(p, t, b, d)| (p && c.props) || (t && c.trees) || (b && c.bushes) || (d && c.grass)))
    };
    for (e, m) in &stds {
        let id = m.0.id();
        if !(all || m.is_changed()) || marked.std.contains(&id) || !picked(e) {
            continue;
        }
        let Some(mat) = std_mats.get(id) else { continue };
        if mat.alpha_mode != AlphaMode::Opaque || mat.specular_transmission > PIXEL_TRANSMISSION {
            continue;
        }
        if let Some(mut mat) = std_mats.get_mut(id) {
            mat.specular_transmission = PIXEL_TRANSMISSION;
        }
        marked.std.insert(id);
    }
    for (e, m) in &fogs {
        let id = m.0.id();
        if !(all || m.is_changed()) || marked.fog.contains(&id) || !picked(e) {
            continue;
        }
        let Some(mat) = fog_mats.get(id) else { continue };
        if mat.base.alpha_mode != AlphaMode::Opaque || mat.base.specular_transmission > PIXEL_TRANSMISSION {
            continue;
        }
        if let Some(mut mat) = fog_mats.get_mut(id) {
            mat.base.specular_transmission = PIXEL_TRANSMISSION;
        }
        marked.fog.insert(id);
    }
}

/// Whether the voxel pass must mark the pixels of what is built for the composite: the filter on and `buildings` asked.
///
/// ```
/// use rustline::presentation::pixel_units::built_mask;
/// assert!(built_mask(true, true));
/// assert!(!built_mask(false, true) && !built_mask(true, false));
/// ```
pub fn built_mask(on: bool, buildings: bool) -> bool {
    on && buildings
}

/// The voxel world's material told to mark what is built (voxel_env_world.wesl, `fog_end.y`: the mask goes in the
/// colour's alpha, which the composite reads and writes back to 1). Off with the filter: the voxels then write alpha 1
/// as they always did. Checked every frame, so a map that comes later takes it; written only when it differs.
fn mark_built(
    cfg: Res<GameConfig>,
    state: Res<PixelUnits>,
    boxes: Query<&MeshMaterial3d<VoxelMaterial>>,
    mut materials: ResMut<Assets<VoxelMaterial>>,
) {
    let want = f32::from(u8::from(built_mask(state.on, cfg.pixel_units.buildings)));
    for h in &boxes {
        if materials.get(&h.0).is_some_and(|m| m.params.fog_end.y != want)
            && let Some(mut m) = materials.get_mut(&h.0)
        {
            m.params.fog_end.y = want;
        }
    }
}

/// Before the transforms go down: the game camera's block side for this frame's zoom, the filter's state and the
/// grid's shift for the pass; with `anchor` the drawn eye put on whole pixels.
#[allow(clippy::type_complexity)]
pub(crate) fn feed_view(
    mut commands: Commands,
    cfg: Res<GameConfig>,
    state: Res<PixelUnits>,
    mut cams: Query<(Entity, &Camera, &mut Transform, &Projection, &RtsCamera, Option<&mut PixelView>)>,
) {
    let c = &cfg.pixel_units;
    for (e, cam, mut t, proj, rig, view) in &mut cams {
        let Projection::Perspective(p) = proj else { continue };
        let Some(size) = cam.physical_viewport_size() else { continue };
        let dist = look_distance(t.translation, *t.forward(), rig.focus_y, rig.dist);
        let n = block_px(size.y as f32, p.fov, dist, c);
        let n = if state.fine { fine_side(n, c) } else { n };
        let m_per_px = 2.0 * dist.max(0.01) * (p.fov * 0.5).tan() / (size.y as f32).max(1.0);
        // the blocks held on the ground: the drawn eye on whole pixels, the grid shifted with it (the camera is a root
        // entity, so its transform is the one drawn; the rig sets it afresh every frame)
        let off = if state.on && c.anchor && !state.fixed_grid {
            let (right, up) = (*t.right(), *t.up());
            t.translation = snap_eye(t.translation, right, up, m_per_px);
            grid_offset(t.translation, right, up, m_per_px, n)
        } else {
            Vec2::ZERO
        };
        let line = super::voxel_render::linear_rgb(c.outline_color);
        let v = PixelView {
            block: Vec4::new(n as f32, p.near, c.outline_gap_m, f32::from(u8::from(c.outline))),
            outline: line.extend(c.built_gap_m),
            size: Vec4::new(size.x as f32, size.y as f32, f32::from(u8::from(state.on)), f32::from(u8::from(c.buildings))),
            rim: Vec4::new(c.rim_gap_m, off.x, off.y, 0.0),
        };
        match view {
            Some(mut old) => *old = v,
            None => {
                commands.entity(e).insert(v);
            }
        }
    }
}

// ---- the photo run (RUSTLINE_PIXEL_RUN=<folder>) ---------------------------------------------------------------------

/// Where the photo run is.
#[derive(Default)]
struct PixelRun {
    /// The folder, once read; the step; real seconds when the step began; frame times summed and counted.
    dir: Option<std::path::PathBuf>,
    step: usize,
    t0: f32,
    sum: f64,
    frames: u32,
    /// The measured frames, off then on, ms a frame.
    off_ms: Vec<f64>,
    on_ms: Vec<f64>,
    /// `RUSTLINE_PIXEL_PAIR=fine`: the filter on normal against on fine, instead of off against on.
    fine_pair: bool,
}

/// Real seconds the run waits for the map, the models and the first uploads.
const RUN_SETTLE_S: f32 = 10.0;
/// Seconds after a change before measuring, and how long each measure lasts.
const RUN_WARM_S: f32 = 2.0;
/// See [`RUN_WARM_S`].
const RUN_MEASURE_S: f32 = 4.0;
/// Seconds between setting a view and its photo.
const RUN_SHOT_S: f32 = 1.5;
/// How many measures, alternately off and on.
const RUN_MEASURES: usize = 4;

/// The photos' zooms: name and the rig's distance, metres (the start's, the nearest, the farthest of `[camera]`).
fn run_zooms(cfg: &GameConfig) -> [(&'static str, f32); 3] {
    let c = &cfg.camera;
    [("normale", c.start_dist_m), ("vicino", c.dist_min_m), ("lontano", c.dist_max_m)]
}

/// The next step of the photo run, from now.
fn next_step(run: &mut PixelRun, now: f32) {
    run.step += 1;
    run.t0 = now;
    run.sum = 0.0;
    run.frames = 0;
}

/// `RUSTLINE_PIXEL_RUN=<folder>` in any mode with the game camera (the window as `[window]` opens it: a copy of the
/// values file with 1920 × 1080, passed with `--config`, gives the photos at that size), the frame time with the
/// filter off and on (twice each, the game running), then the game stopped and a photo of the same view off and on at
/// the normal, near and far zoom into the folder; a line of the numbers, exit. With `RUSTLINE_PIXEL_PAIR=fine` the
/// pair is the filter on «normale» and on «fine» instead (`-normale.png`, `-fine.png`).
#[allow(clippy::too_many_arguments)]
fn drive_pixel_run(
    real: Res<Time<Real>>,
    cfg: Res<GameConfig>,
    mut state: ResMut<PixelUnits>,
    mut vt: ResMut<Time<Virtual>>,
    windows: Query<&Window, With<PrimaryWindow>>,
    mut rigs: Query<&mut RtsCamera>,
    views: Query<&PixelView>,
    mut commands: Commands,
    mut exit: MessageWriter<AppExit>,
    mut run: Local<PixelRun>,
    mut read: Local<bool>,
) {
    if !*read {
        *read = true;
        run.dir = std::env::var("RUSTLINE_PIXEL_RUN").ok().filter(|d| !d.is_empty()).map(Into::into);
        run.fine_pair = std::env::var("RUSTLINE_PIXEL_PAIR").is_ok_and(|v| v == "fine");
    }
    let Some(dir) = run.dir.clone() else { return };
    // the pair compared: off and on, or on normal and on fine
    let pair = run.fine_pair;
    let (first, second) = if pair { ("normale", "fine") } else { ("spento", "acceso") };
    let set = |state: &mut PixelUnits, second: bool| {
        if pair {
            state.on = true;
            state.fine = second;
        } else {
            state.on = second;
        }
    };
    let is_second = |state: &PixelUnits| if pair { state.on && state.fine } else { state.on };
    if rigs.is_empty() {
        return;
    }
    let now = real.elapsed_secs();
    if run.step == 0 {
        run.t0 = now;
        run.step = 1;
        return;
    }
    let since = now - run.t0;
    let dt = f64::from(real.delta_secs()) * 1000.0;
    let shot = |commands: &mut Commands, name: &str| {
        let _ = std::fs::create_dir_all(&dir);
        commands.spawn(bevy::render::view::screenshot::Screenshot::primary_window()).observe(bevy::render::view::screenshot::save_to_disk(dir.join(name)));
    };
    let first_photo = 2 + 2 * RUN_MEASURES;
    match run.step {
        1 if since >= RUN_SETTLE_S => {
            if let Ok(w) = windows.single() {
                println!("rustline filtro pixel: finestra {}x{} pixel", w.resolution.physical_width(), w.resolution.physical_height());
            }
            set(&mut state, false);
            next_step(&mut run, now);
        }
        s if (2..first_photo).contains(&s) => {
            // even: warming with the filter as this measure wants; odd: measuring
            let want_on = ((s - 2) / 2) % 2 == 1;
            if (s - 2) % 2 == 0 {
                if is_second(&state) != want_on {
                    set(&mut state, want_on);
                }
                if since >= RUN_WARM_S {
                    next_step(&mut run, now);
                }
            } else {
                run.sum += dt;
                run.frames += 1;
                if since >= RUN_MEASURE_S {
                    let ms = run.sum / f64::from(run.frames.max(1));
                    if want_on {
                        run.on_ms.push(ms);
                    } else {
                        run.off_ms.push(ms);
                    }
                    next_step(&mut run, now);
                }
            }
        }
        s if s >= first_photo => {
            // the photos: for each zoom, off then on, the game stopped
            let p = s - first_photo;
            // step `first_photo` lasts one frame (it sets the first zoom and moves on): the numbers once, the game stopped
            if p == 0 {
                vt.set_relative_speed(0.0);
                let avg = |v: &[f64]| v.iter().sum::<f64>() / v.len().max(1) as f64;
                let (off, on) = (avg(&run.off_ms), avg(&run.on_ms));
                let size = views.iter().next().map_or(Vec2::ZERO, |v| Vec2::new(v.size.x, v.size.y));
                println!(
                    "rustline filtro pixel: finestra {:.0}x{:.0}, {first} {:.2} ms ({:.0} fps), {second} {:.2} ms ({:.0} fps); misure {first} {:?}, {second} {:?}",
                    size.x,
                    size.y,
                    off,
                    1000.0 / off.max(1e-3),
                    on,
                    1000.0 / on.max(1e-3),
                    run.off_ms,
                    run.on_ms
                );
            }
            let zooms = run_zooms(&cfg);
            let Some(&(name, dist)) = zooms.get(p / 3) else {
                if since >= 2.0 {
                    exit.write(AppExit::Success);
                }
                return;
            };
            match p % 3 {
                // the zoom set, the filter off
                0 => {
                    for mut r in &mut rigs {
                        r.dist = dist;
                    }
                    set(&mut state, false);
                    next_step(&mut run, now);
                }
                1 if since >= RUN_SHOT_S => {
                    let n = views.iter().next().map_or(0.0, |v| v.block.x);
                    println!("rustline filtro pixel: {name}, {dist:.0} m, blocco {n:.0} px");
                    shot(&mut commands, &format!("filtro-pixel-{name}-{first}.png"));
                    set(&mut state, true);
                    next_step(&mut run, now);
                }
                2 if since >= RUN_SHOT_S => {
                    let n = views.iter().next().map_or(0.0, |v| v.block.x);
                    println!("rustline filtro pixel: {name}, {second}, blocco {n:.0} px");
                    shot(&mut commands, &format!("filtro-pixel-{name}-{second}.png"));
                    next_step(&mut run, now);
                }
                _ => {}
            }
        }
        _ => {}
    }
}

// ---- the pan run (RUSTLINE_PIXEL_PAN=<folder>) -----------------------------------------------------------------------

/// How many frames each half of the pan run keeps.
const PAN_FRAMES: usize = 16;
/// How far the camera moves a frame in the pan run, in blocks at the focus: not a whole number, so a still grid slides.
const PAN_BLOCKS_A_FRAME: f32 = 0.37;

/// Where the pan run is.
#[derive(Default)]
struct PixelPan {
    /// The folder, once read; the step; real seconds when the step began; the focus it starts from.
    dir: Option<std::path::PathBuf>,
    step: usize,
    t0: f32,
    start: Vec2,
}

/// `RUSTLINE_PIXEL_PAN=<folder>` in any mode with the game camera: the game stopped and the filter on, the camera pans
/// at a steady speed and every frame is saved, first with the block grid held still on the screen
/// (`pan-fisso-NN.png`), then from the same start with it moving with the camera (`pan-agganciato-NN.png`); exit.
#[allow(clippy::too_many_arguments)]
fn drive_pixel_pan(
    real: Res<Time<Real>>,
    mut state: ResMut<PixelUnits>,
    mut vt: ResMut<Time<Virtual>>,
    mut rigs: Query<(&mut RtsCamera, &GlobalTransform, &Projection)>,
    views: Query<&PixelView>,
    mut commands: Commands,
    mut exit: MessageWriter<AppExit>,
    mut run: Local<PixelPan>,
    mut read: Local<bool>,
) {
    if !*read {
        *read = true;
        run.dir = std::env::var("RUSTLINE_PIXEL_PAN").ok().filter(|d| !d.is_empty()).map(Into::into);
    }
    let Some(dir) = run.dir.clone() else { return };
    let Some((mut rig, gt, proj)) = rigs.iter_mut().next() else { return };
    let fov = match proj {
        Projection::Perspective(p) => p.fov,
        _ => return,
    };
    let now = real.elapsed_secs();
    let since = now - run.t0;
    // the step a frame: along the screen's right and a little along its up, on the ground
    let block_m = views.iter().next().map_or(0.1, |v| {
        let m_per_px = 2.0 * rig.dist * (fov * 0.5).tan() / v.size.y.max(1.0);
        v.block.x * m_per_px
    });
    let right = gt.right().as_vec3();
    let ahead = gt.forward().as_vec3();
    let dir_xz = (Vec2::new(right.x, right.z) + 0.4 * Vec2::new(ahead.x, ahead.z).normalize_or_zero()).normalize_or_zero();
    let half = PAN_FRAMES + 2;
    match run.step {
        0 => {
            run.t0 = now;
            run.step = 1;
        }
        1 if since >= RUN_SETTLE_S => {
            vt.set_relative_speed(0.0);
            state.on = true;
            state.fixed_grid = true;
            run.start = rig.focus;
            run.step = 2;
            run.t0 = now;
        }
        s if s >= 2 => {
            let k = s - 2;
            let (part, i) = (k / half, k % half);
            if part >= 2 {
                if since >= 2.0 {
                    exit.write(AppExit::Success);
                }
                return;
            }
            // two still frames to settle after a jump, then the frames, the camera moving
            if i < 2 {
                rig.focus = run.start;
                state.fixed_grid = part == 0;
                if since >= RUN_SHOT_S || i == 1 {
                    run.step += 1;
                    run.t0 = now;
                }
                return;
            }
            let name = if part == 0 { "fisso" } else { "agganciato" };
            let _ = std::fs::create_dir_all(&dir);
            commands
                .spawn(bevy::render::view::screenshot::Screenshot::primary_window())
                .observe(bevy::render::view::screenshot::save_to_disk(dir.join(format!("pan-{name}-{:02}.png", i - 2))));
            rig.focus += dir_xz * block_m * PAN_BLOCKS_A_FRAME;
            run.step += 1;
            run.t0 = now;
            if i + 1 == half {
                println!("rustline filtro pixel: pan {name}, {PAN_FRAMES} fotogrammi, {:.3} m a fotogramma", block_m * PAN_BLOCKS_A_FRAME);
            }
        }
        _ => {}
    }
}

// ---- the render world ----------------------------------------------------------------------------------------------

/// The pass's layout and shader.
#[derive(Resource)]
struct PixelPipeline {
    layout: BindGroupLayoutDescriptor,
    fullscreen: FullscreenShader,
    shader: Handle<Shader>,
}

impl SpecializedRenderPipeline for PixelPipeline {
    type Key = TextureFormat;

    fn specialize(&self, format: TextureFormat) -> RenderPipelineDescriptor {
        RenderPipelineDescriptor {
            label: Some("pixel_units".into()),
            layout: vec![self.layout.clone()],
            vertex: self.fullscreen.to_vertex_state(),
            fragment: Some(FragmentState {
                shader: self.shader.clone(),
                targets: vec![Some(ColorTargetState { format, blend: None, write_mask: ColorWrites::ALL })],
                ..default()
            }),
            // every pixel writes the depth it shows: the map's or the block's unit (the smoke reads it)
            depth_stencil: Some(DepthStencilState {
                format: CORE_3D_DEPTH_FORMAT,
                depth_write_enabled: Some(true),
                depth_compare: Some(CompareFunction::Always),
                stencil: StencilState::default(),
                bias: DepthBiasState::default(),
            }),
            ..default()
        }
    }
}

/// The pipeline this view composites with.
#[derive(Component)]
struct PixelPipelineId(CachedRenderPipelineId);

/// The copies the passes read, this frame: the map's colour and depth before the units, the units' after.
#[derive(Component)]
struct PixelTextures {
    map_color: CachedTexture,
    map_depth: CachedTexture,
    unit_color: CachedTexture,
    unit_depth: CachedTexture,
}

fn init_pipeline(mut commands: Commands, fullscreen: Res<FullscreenShader>, assets: Res<AssetServer>) {
    let color = texture_2d(TextureSampleType::Float { filterable: false });
    let layout = BindGroupLayoutDescriptor::new(
        "pixel_units_layout",
        &BindGroupLayoutEntries::sequential(
            ShaderStages::FRAGMENT,
            (color, texture_depth_2d(), color, texture_depth_2d(), uniform_buffer::<PixelView>(true)),
        ),
    );
    // the renderer started again (recover.rs): the pipelines made for the old one go
    commands.insert_resource(SpecializedRenderPipelines::<PixelPipeline>::default());
    commands.insert_resource(PixelPipeline { layout, fullscreen: fullscreen.clone(), shader: assets.load(PIXEL_SHADER) });
}

fn prepare_pipelines(
    mut commands: Commands,
    cache: Res<PipelineCache>,
    base: Res<PixelPipeline>,
    mut pipelines: ResMut<SpecializedRenderPipelines<PixelPipeline>>,
    views: Query<(Entity, &ExtractedView), With<PixelView>>,
) {
    for (e, view) in &views {
        let id = pipelines.specialize(&cache, &base, view.target_format);
        commands.entity(e).insert(PixelPipelineId(id));
    }
}

/// A texture the size of the view for one of the copies.
fn copy_texture(cache: &mut TextureCache, device: &RenderDevice, label: &'static str, size: Extent3d, format: TextureFormat) -> CachedTexture {
    cache.get(
        device,
        TextureDescriptor {
            label: Some(label),
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format,
            usage: TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST,
            view_formats: &[],
        },
    )
}

/// The copies for each view with the filter on; none for the others (the passes then do nothing).
fn prepare_textures(
    mut commands: Commands,
    mut cache: ResMut<TextureCache>,
    device: Res<RenderDevice>,
    views: Query<(Entity, &ExtractedCamera, &ExtractedView, &PixelView)>,
) {
    for (e, cam, view, pv) in &views {
        let Some(size) = cam.physical_target_size.filter(|_| pv.on()) else {
            commands.entity(e).remove::<PixelTextures>();
            continue;
        };
        let ext = Extent3d { width: size.x, height: size.y, depth_or_array_layers: 1 };
        commands.entity(e).insert(PixelTextures {
            map_color: copy_texture(&mut cache, &device, "pixel_units_map_color", ext, view.target_format),
            map_depth: copy_texture(&mut cache, &device, "pixel_units_map_depth", ext, CORE_3D_DEPTH_FORMAT),
            unit_color: copy_texture(&mut cache, &device, "pixel_units_unit_color", ext, view.target_format),
            unit_depth: copy_texture(&mut cache, &device, "pixel_units_unit_depth", ext, CORE_3D_DEPTH_FORMAT),
        });
    }
}

/// The view's size as a copy's extent.
fn view_extent(cam: &ExtractedCamera) -> Option<Extent3d> {
    cam.physical_target_size.map(|s| Extent3d { width: s.x, height: s.y, depth_or_array_layers: 1 })
}

/// After the map (opaque, then the twins), before the units: the map's colour and depth set aside, the depth cleared so
/// the transmissive pass draws the units whole. Nothing until the composite's pipeline is ready (else the units would
/// show through the walls for a frame).
fn pixel_units_before(
    view: ViewQuery<(&ViewTarget, &ViewDepthStencilTexture, &ExtractedCamera, &PixelTextures, &PixelPipelineId)>,
    cache: Res<PipelineCache>,
    mut ctx: RenderContext,
) {
    let (target, depth, cam, tex, id) = view.into_inner();
    let (Some(ext), Some(_)) = (view_extent(cam), cache.get_render_pipeline(id.0)) else { return };
    let enc = ctx.command_encoder();
    enc.copy_texture_to_texture(target.main_texture().as_image_copy(), tex.map_color.texture.as_image_copy(), ext);
    enc.copy_texture_to_texture(depth.attachment.texture.texture.as_image_copy(), tex.map_depth.texture.as_image_copy(), ext);
    let mut att = depth.get_attachment(StoreOp::Store);
    if let Some(ops) = att.depth_ops.as_mut() {
        // Bevy's depth is reversed: 0 is the far plane, nothing drawn
        ops.load = LoadOp::Clear(0.0);
    }
    let desc = RenderPassDescriptor {
        label: Some("pixel_units_clear_depth"),
        color_attachments: &[],
        depth_stencil_attachment: Some(att),
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    };
    drop(ctx.command_encoder().begin_render_pass(&desc));
}

/// After the units: their colour and depth set aside, then the blocks over the map, pixel by pixel, colour and depth.
#[allow(clippy::type_complexity)]
fn pixel_units_composite(
    view: ViewQuery<(&ViewTarget, &ViewDepthStencilTexture, &ExtractedCamera, &PixelTextures, &DynamicUniformIndex<PixelView>, &PixelPipelineId)>,
    base: Res<PixelPipeline>,
    cache: Res<PipelineCache>,
    uniforms: Res<ComponentUniforms<PixelView>>,
    device: Res<RenderDevice>,
    mut ctx: RenderContext,
) {
    let (target, depth, cam, tex, index, id) = view.into_inner();
    let (Some(ext), Some(pipeline), Some(binding)) = (view_extent(cam), cache.get_render_pipeline(id.0), uniforms.uniforms().binding()) else { return };
    let enc = ctx.command_encoder();
    enc.copy_texture_to_texture(target.main_texture().as_image_copy(), tex.unit_color.texture.as_image_copy(), ext);
    enc.copy_texture_to_texture(depth.attachment.texture.texture.as_image_copy(), tex.unit_depth.texture.as_image_copy(), ext);
    let bind = device.create_bind_group(
        "pixel_units_bind_group",
        &cache.get_bind_group_layout(&base.layout),
        &BindGroupEntries::sequential((
            &tex.map_color.default_view,
            &tex.map_depth.default_view,
            &tex.unit_color.default_view,
            &tex.unit_depth.default_view,
            binding,
        )),
    );
    let desc = RenderPassDescriptor {
        label: Some("pixel_units"),
        color_attachments: &[Some(target.get_color_attachment())],
        depth_stencil_attachment: Some(depth.get_attachment(StoreOp::Store)),
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    };
    let mut pass = ctx.command_encoder().begin_render_pass(&desc);
    pass.set_pipeline(pipeline);
    pass.set_bind_group(0, &bind, &[index.index()]);
    pass.draw(0..3, 0..1);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cfg() -> PixelUnitsCfg {
        let all: toml::Table = toml::from_str(include_str!("../../config/game.toml")).unwrap();
        all["pixel_units"].clone().try_into().unwrap()
    }

    #[test]
    fn the_shipped_values_hold_and_start_on() {
        let c = cfg();
        assert!(c.check().is_ok());
        assert!(c.on, "the filter starts on (the director, 2026-12-20): F12 turns it off");
        assert!((c.pixel_m - 0.125).abs() < 1e-6, "half a 25 cm voxel");
        assert!(c.buildings, "the director, 2026-12-17: what is built goes in blocks with the units");
        assert!(c.anchor, "the blocks stay on the ground while the camera pans");
        assert!(c.fine && (c.fine_scale - 0.5).abs() < 1e-6, "the director, 2026-12-21: the fine filter, half the block, by default");
        assert_eq!(fine_side(3, &c), 2, "the normal zoom's 3 px blocks go to 2");
    }

    #[test]
    fn what_is_built_is_marked_only_with_the_filter_on() {
        let c = cfg();
        assert!(built_mask(true, c.buildings));
        assert!(!built_mask(false, c.buildings), "filter off: the voxels write alpha 1 as they always did");
        assert!(!built_mask(true, false));
    }

    #[test]
    fn the_block_grows_in_whole_steps_as_the_camera_comes_closer() {
        // Arrange
        let c = cfg();
        let fov = 32f32.to_radians();
        // Act: from the farthest zoom to the nearest, 1080 pixels high
        let sides: Vec<u32> = (35..=160).rev().map(|d| block_px(1080.0, fov, d as f32, &c)).collect();
        // Assert: never smaller nearer, always within the clamp, from the floor to more than it
        assert!(sides.windows(2).all(|w| w[1] >= w[0]), "{sides:?}");
        assert!(sides.iter().all(|&n| (c.min_px..=c.max_px).contains(&n)));
        assert_eq!(sides[0], c.min_px);
        assert!(*sides.last().unwrap() > c.min_px);
    }

    #[test]
    fn a_block_is_half_a_voxel_wide_at_the_focus() {
        // Arrange: a view where 12.5 cm is exactly 5 pixels: 40 pixels a metre
        let c = PixelUnitsCfg { max_px: 64, ..cfg() };
        let fov = 32f32.to_radians();
        let dist = 1080.0 / 40.0 / (2.0 * (fov * 0.5).tan());
        // Act, Assert
        assert_eq!(block_px(1080.0, fov, dist, &c), 5);
        // a taller window: more pixels for the same 12.5 cm
        assert_eq!(block_px(2160.0, fov, dist, &c), 10);
    }

    #[test]
    fn wrong_values_are_refused() {
        for bad in [
            PixelUnitsCfg { pixel_m: 0.0, ..cfg() },
            PixelUnitsCfg { min_px: 0, ..cfg() },
            PixelUnitsCfg { min_px: 9, max_px: 3, ..cfg() },
            PixelUnitsCfg { outline_gap_m: -1.0, ..cfg() },
            PixelUnitsCfg { built_gap_m: f32::NAN, ..cfg() },
        ] {
            assert!(bad.check().is_err(), "{bad:?}");
        }
    }
}
