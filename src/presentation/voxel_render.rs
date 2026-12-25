//! The voxel renderer (the voxel spike's DESIGN.md section 3, ADR-0001 Decision 4): the brickmap goes to the GPU as
//! two 3D textures with the same bytes as in memory, the grid (R32Uint, one texel a cell) and the brick atlas (Rg8Uint,
//! a brick = an 8³ region), and the world is drawn as one box with [`VoxelMaterial`]. Its fragment shader
//! (assets/shaders/voxel_env_world.wesl) marches a ray from the camera through the grid and the bricks, shades the hit
//! with the sun and its shadow ray, shows the bottom through the water, and writes colour and depth, so Bevy meshes in
//! the same opaque pass hide the voxels and are hidden by them.
//!
//! P2: the cells the shots change go up as they change ([`queue_voxel_uploads`] in the main world, [`upload_voxels`]
//! in the render world), the spike's S3.1 `upload_voxels`: each changed cell writes its grid texel and, when it holds
//! a brick, the brick's 8³ texels into the atlas first, at most `max_bricks_per_frame` bricks a frame.

use std::{
    collections::VecDeque,
    sync::{Arc, Mutex, PoisonError},
};

use bevy::{
    asset::RenderAssetUsages,
    camera::{PerspectiveProjection, Projection},
    light::{NotShadowCaster, NotShadowReceiver},
    mesh::MeshVertexBufferLayoutRef,
    pbr::{Material, MaterialPipeline, MaterialPipelineKey},
    prelude::*,
    render::{
        render_asset::RenderAssets,
        render_resource::{
            AsBindGroup, Extent3d, Face, Origin3d, RenderPipelineDescriptor, ShaderType, SpecializedMeshPipelineError,
            TexelCopyBufferLayout, TexelCopyTextureInfo, TextureAspect, TextureDimension, TextureFormat,
        },
        renderer::RenderQueue,
        texture::GpuImage,
        view::Msaa,
    },
    shader::ShaderRef,
};
use serde::Deserialize;

use super::camera::{RtsCamera, rig_transform};
use crate::{
    config::GameConfig,
    world::{
        VoxelMap,
        brickmap::{B, Cell, VoxelKind, VoxelWorld},
        fine::FM_NAMES,
    },
};

/// The shader, under assets/. A file of the code, not a tuning value.
pub const VOXEL_SHADER: &str = "embedded://rustline/shaders/voxel_env_world.wesl";
/// Set, the ground is drawn in the colours of what drew each pixel, for development only (the shader's `who_drew`,
/// `fog_end.w`): the slope's cut surface green, a flat top blue, the side of a cut column red, a side bared under a cut
/// neighbour's top yellow, a plain side grey; a lit face the sun's shadow ray finds blocked darker.
pub const TERRAIN_VIEW_ENV: &str = "RUSTLINE_VISTA_TERRENO";

/// The renderer's values, from `[render]` in config/game.toml.
#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct RenderCfg {
    /// Bricks per axis of the atlas along x and y; z follows from `[world] brick_capacity`.
    pub atlas_bricks_xy: [u32; 2],
    /// The most grid cells a ray visits before it counts as a miss.
    pub max_cell_steps: u32,
    /// Direction towards the sun (normalised in the code).
    pub sun_dir: [f32; 3],
    /// Share of the light that reaches faces turned away from the sun.
    pub ambient: f32,
    /// The sun's colour, sRGB 0xRRGGBB, and its strength (three.js units: a Lambert face square to it reflects
    /// albedo × colour × `sun_k` / π). A biome map sets its own.
    pub sun_color: u32,
    /// See `sun_color`.
    pub sun_k: f32,
    /// The hemisphere light (three.js HemisphereLight): the sky's colour from above, the ground's from below, sRGB, and
    /// its strength. A biome map sets its own.
    pub hemi_sky: u32,
    /// See `hemi_sky`.
    pub hemi_ground: u32,
    /// See `hemi_sky`.
    pub hemi_k: f32,
    /// The fog that follows the camera (`fog_start_m` and `fog_end_m` both 0): it starts at the camera's distance ×
    /// `fog_near_k` and is full at × `fog_far_k` + `fog_far_add_m`.
    pub fog_near_k: f32,
    /// See `fog_near_k`.
    pub fog_far_k: f32,
    /// See `fog_near_k`.
    pub fog_far_add_m: f32,
    /// Subpixel morphological antialiasing on the frame.
    pub smaa: bool,
    /// Bevy's meshes (the tank, the men) cast their shadow from the sun, on each other and on the voxels (visual
    /// parity V2; the voxels' own shadow is the shader's ray).
    pub mesh_shadows: bool,
    /// The sun's shadow map: its side in pixels, a cascade to `shadow_first_m` metres and another to `shadow_max_m`.
    pub shadow_map_px: usize,
    /// See `shadow_map_px`.
    pub shadow_first_m: f32,
    /// See `shadow_map_px`.
    pub shadow_max_m: f32,
    /// Each voxel's faint shade: × (0.96 + hash × this) (data/ camera.vox_jitter).
    pub vox_jitter: f32,
    /// Ground tops lighter high up, darker low: × (1 + this × clamp((height − water) / 16 m − 0.25, −0.5, 0.7))
    /// (data/ camera.height_tint).
    pub height_tint: f32,
    /// A ground top at the edge of a drop of `cliff_m` or more: × this (data/ camera.cliff_rim) ...
    pub cliff_rim: f32,
    /// ... at the foot of a rise of `cliff_m` or more: × this (data/ camera.cliff_foot).
    pub cliff_foot: f32,
    /// The ground's side faces: × this × (0.85 + 0.15 × min(1, height / 14 m)) (data/ camera.side_dark).
    pub side_dark: f32,
    /// The height of a step that counts as a cliff, metres (data/ world.map_cliff).
    pub cliff_m: f32,
    /// Sun shadows by a second ray.
    pub shadows: bool,
    /// Fog: where it starts, metres from the camera (0 with `fog_end_m` 0: it follows the camera, `fog_near_k`).
    pub fog_start_m: f32,
    /// Fog: where it is full.
    pub fog_end_m: f32,
    /// Fog colour, sRGB 0xRRGGBB.
    pub fog_color: u32,
    /// Sky (clear) colour, sRGB 0xRRGGBB.
    pub sky_color: u32,
    /// The diorama's base under the map (M2): its bands from the top down, each `[thickness in metres, sRGB colour]`,
    /// so the map stands as a block of earth cut square (the director's reference); empty: none.
    pub plinth_bands: Vec<[f32; 2]>,
    /// The water's surface keeps at least this share of its own colour.
    pub water_clear: f32,
    /// How fast depth hides the bottom under the water, per metre.
    pub water_absorb_m: f32,
    /// Most changed bricks written to the GPU a frame; the rest wait for the next (DESIGN.md section 7 of the spike).
    pub max_bricks_per_frame: usize,
    /// Architecture rules A4/A7, everything built is old (visual parity V5, js/structs.js structWeatherShader): how
    /// worn it looks, stains, dust on top, wood gone grey (data/ world.struct_wear).
    pub struct_wear: f32,
    /// How much of the metal is rust, and its orange runs (data/ world.struct_rust).
    pub struct_rust: f32,
    /// Dark streaks running down the walls (data/ world.struct_streak).
    pub struct_streak: f32,
    /// Damp and dirt at the foot of the walls, the first 1.8 m (data/ world.struct_grime).
    pub struct_grime: f32,
    /// How much each 25 cm cell differs from the next (data/ world.struct_cellvar).
    pub struct_cellvar: f32,
    /// Plaster flaking off to the brick under it (data/ world.struct_peel).
    pub struct_peel: f32,
    /// How faded and grey the colours are (data/ world.struct_dull).
    pub struct_dull: f32,
    /// A4: how black a wall over scorched ground goes (data/ world.struct_soot, js/structs.js soot).
    pub struct_soot: f32,
    /// Gentle ground drawn as slopes ([`super::ramps`]): how far a plateau's edge rounds and how far a staircase is read
    /// as one slope, in columns. 0: off (`RUSTLINE_RAMPS` overrides it for a run).
    #[serde(default)]
    pub ramp_reach_cols: f32,
}

/// js/structs.js structWeatherShader `uBrick`: the brick that shows where the plaster has flaked off, sRGB.
pub const BRICK_UNDER: u32 = 0x6e4a3c;
/// js/structs.js structWeatherShader `uDust`: the dust on what faces up, sRGB.
pub const DUST: u32 = 0x857560;
/// The palette's tag (w) of natural ground; built materials carry `TAG_BUILT` + their fine material's index.
pub const TAG_NATURAL: f32 = 1.0;
/// See `TAG_NATURAL`. Water and the ids not defined carry 0.
pub const TAG_BUILT: f32 = 2.0;
/// The foot texture's value where no ground is known: so low that no wall is near it (no damp, no dirt).
pub const NO_FOOT: f32 = -1.0e4;
/// The foot texture's texel, metres.
pub const FOOT_M: f32 = 1.0;

/// The shader's uniform block. Field order and types match `VoxelParams` in voxel_env_world.wesl.
#[derive(ShaderType, Clone, Debug)]
pub struct VoxelParams {
    /// World size in voxels (xyz), brick side (w).
    pub dims: UVec4,
    /// Grid size in cells (xyz), most cell steps of a ray (w).
    pub cdims: UVec4,
    /// Atlas size in bricks (xyz).
    pub atlas: UVec4,
    /// Voxel side in metres (x), per-voxel jitter (y), height tint (z), shadows on 1 / off 0 (w).
    pub scale: Vec4,
    /// Direction towards the sun (xyz), the water level in voxels (w).
    pub sun: Vec4,
    /// The sun's light, linear, × strength / π (rgb).
    pub sun_light: Vec4,
    /// The hemisphere light from above and from below, linear, × strength / π (rgb).
    pub hemi_sky: Vec4,
    /// See `hemi_sky`.
    pub hemi_ground: Vec4,
    /// The faces: ground sides (x), cliff rim (y), cliff foot (z), cliff height in voxels (w).
    pub face: Vec4,
    /// Fog colour, linear (rgb); fog start in voxels (w).
    pub fog: Vec4,
    /// Fog end in voxels (x); 1 while the pixel filter wants what is built marked in the colour's alpha, else 0 (y,
    /// pixel_units.rs `mark_built`); 1 while the ramps are on (z, [`super::ramps`]).
    pub fog_end: Vec4,
    /// Water material id (x, 0 = none), clearest share (y), absorption a voxel of depth (z).
    pub water: Vec4,
    /// Linear colour per material id (rgb); 1 for natural ground, 0 for the rest (w).
    pub palette: [Vec4; 256],
    /// The lights blasts and fires throw (visual parity V4, js/particles.js PFX.lights), two rows a light: where it is,
    /// metres, and how far it reaches (xyz, w); its light, linear, × strength / π (rgb), and how far it turns what it
    /// lights toward its colour at the same brightness (w, the hovertank's glow; 0 the blasts' and fires'). Strength
    /// 0: off.
    pub lamps: [Vec4; 8],
    /// The weathering of what is built (visual parity V5): wear (x), rust (y), streaks (z), grime at the foot (w).
    pub weather: Vec4,
    /// ... each cell's variation (x), plaster flaking (y), dullness (z), the foot texture's texel in metres (w).
    pub weather_b: Vec4,
    /// The brick under flaked plaster, linear (rgb).
    pub brick_under: Vec4,
    /// The dust on what faces up, linear (rgb).
    pub dust: Vec4,
    /// A4, scorched ground: how black a wall over it goes (x, `struct_soot`), the scorch texture's texel in metres (y);
    /// snow on what is built, 1 in the lands that have it (z, js/view.js snowTop).
    pub soot: Vec4,
    /// The fog of war's look (design/fog-of-war.md, [`super::fog_view::FogParams`]): cell metres (x), memory dim (y),
    /// memory desaturation (z), how black the never seen (w) ...
    pub war: Vec4,
    /// ... the memory's tint (rgb), the edge line's lightening (w).
    pub war_tint: Vec4,
    /// The plumes of fire and smoke ([`super::plumes`]), three rows each: foot or middle (xyz) and radius (w); height
    /// (x), a ball 1 / a column 0 (y), heat (z), albedo (w); wind at the top (xy), density (z), seed (w).
    pub plumes: [Vec4; 192],
    /// How many plumes (x).
    pub plume_n: Vec4,
    /// Tread marks ([`crate::systems::treads`]): now, seconds of the game's clock (x), how long a mark fades (y), the
    /// marks' texel, metres (z, 0: none), how dark they go (w).
    pub marks: Vec4,
}

/// The palette's tag (w) of a material (visual parity V5): `TAG_NATURAL` for natural ground; for what is built,
/// `TAG_BUILT` + the JS fine material index of its base (js/structs.js `FM`: the weathering knows plaster, metal, wood
/// and tiles by it; a building's own shade, `PLAST~d9a55a`, is its base's; 0 for a base the JS does not have); 0 for
/// water and the ids not defined.
///
/// ```
/// use rustline::presentation::voxel_render::{TAG_BUILT, palette_tag};
/// use rustline::world::brickmap::VoxelKind;
/// assert_eq!(palette_tag(VoxelKind::Built, "PLAST~d9a55a"), TAG_BUILT + 3.0);
/// assert_eq!(palette_tag(VoxelKind::Built, "STEEL"), TAG_BUILT + 22.0);
/// assert_eq!(palette_tag(VoxelKind::Natural, "SAND"), 1.0);
/// assert_eq!(palette_tag(VoxelKind::Empty, "WATER"), 0.0);
/// ```
pub fn palette_tag(kind: VoxelKind, name: &str) -> f32 {
    match kind {
        VoxelKind::Natural => TAG_NATURAL,
        VoxelKind::Built => {
            let base = name.split('~').next().unwrap_or_default();
            TAG_BUILT + FM_NAMES.iter().position(|n| !n.is_empty() && *n == base).unwrap_or(0) as f32
        }
        VoxelKind::Empty => 0.0,
    }
}

/// Where the foot of what is built stands, per `FOOT_M` of the map (visual parity V5: the damp and the dirt rise from
/// it, js/structs.js `aSt.y`, a structure's ground `S.g`): the top of the foundation of the zone over it, else the
/// relief's ground (`ground`: its cells a side and its heights, metres, [`crate::world::relief::Relief`] `n` and
/// `hf`), metres; `NO_FOOT`
/// where neither is known. Size in texels (x, z), then the values row by row.
pub fn foot_heights(map: &VoxelMap, ground: Option<(usize, &[f32])>) -> (UVec2, Vec<f32>) {
    let [nx, _, nz] = map.world.dims();
    let vm = map.voxel_m;
    let (w, d) = (((nx as f32 * vm) / FOOT_M).ceil() as u32, ((nz as f32 * vm) / FOOT_M).ceil() as u32);
    let size_m = nx as f32 * vm;
    let mut out = Vec::with_capacity((w * d) as usize);
    for j in 0..d {
        for i in 0..w {
            let (x, z) = ((i as f32 + 0.5) * FOOT_M, (j as f32 + 0.5) * FOOT_M);
            let (vx, vz) = ((x / vm).floor() as i32, (z / vm).floor() as i32);
            let zone = map.zones.iter().find(|zn| (zn.lo[0]..zn.hi[0]).contains(&vx) && (zn.lo[2]..zn.hi[2]).contains(&vz));
            let below = ground.filter(|(n, hf)| *n > 0 && hf.len() == n * n).map(|(n, hf)| {
                let cell = size_m / n as f32;
                let (ri, rj) = (((x / cell) as usize).min(n - 1), ((z / cell) as usize).min(n - 1));
                hf[ri + n * rj]
            });
            out.push(match (zone, below) {
                (Some(zn), _) => zn.base as f32 * vm,
                (None, Some(g)) => g,
                (None, None) => NO_FOOT,
            });
        }
    }
    (UVec2::new(w, d), out)
}

/// The light of the scene (js/view.js:31-36, js/biomes.js applyBiomeView): the `[render]` values, or a biome map's.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lights {
    /// The sun's colour, sRGB, and strength.
    pub sun_color: u32,
    /// See `sun_color`.
    pub sun_k: f32,
    /// The hemisphere light's sky and ground colours, sRGB, and strength.
    pub hemi_sky: u32,
    /// See `hemi_sky`.
    pub hemi_ground: u32,
    /// See `hemi_sky`.
    pub hemi_k: f32,
}

impl Lights {
    /// The `[render]` values, with the biome's when the map has one.
    pub fn of(cfg: &RenderCfg, biome: Option<&crate::world::geography::BiomeDef>) -> Self {
        match biome {
            Some(b) => Self { sun_color: b.sun_color, sun_k: b.sun_k as f32, hemi_sky: b.hemi_sky, hemi_ground: b.hemi_ground, hemi_k: b.hemi_k as f32 },
            None => Self { sun_color: cfg.sun_color, sun_k: cfg.sun_k, hemi_sky: cfg.hemi_sky, hemi_ground: cfg.hemi_ground, hemi_k: cfg.hemi_k },
        }
    }
}

/// The fog's start and end, metres from the camera: fixed when `[render]` sets them, else following the camera's
/// distance from what it looks at (js/view.js:799).
///
/// ```
/// # let cfg = rustline::config::GameConfig::load(std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("config/game.toml").as_path()).unwrap();
/// let (near, far) = rustline::presentation::voxel_render::fog_range(&cfg.render, 84.0);
/// assert!((near - 84.0 * 1.3).abs() < 1e-3 && (far - (84.0 * 3.4 + 60.0)).abs() < 1e-3);
/// ```
pub fn fog_range(cfg: &RenderCfg, cam_dist_m: f32) -> (f32, f32) {
    if cfg.fog_start_m == 0.0 && cfg.fog_end_m == 0.0 {
        (cam_dist_m * cfg.fog_near_k, cam_dist_m * cfg.fog_far_k + cfg.fog_far_add_m)
    } else {
        (cfg.fog_start_m, cfg.fog_end_m)
    }
}

/// A light's colour as three.js lights a Lambert face: linear × strength / π.
fn lambert_light(color: u32, k: f32) -> Vec4 {
    (linear_rgb(color) * k / std::f32::consts::PI).extend(0.0)
}

/// The material drawn on the world's box.
#[derive(Asset, TypePath, AsBindGroup, Clone)]
pub struct VoxelMaterial {
    /// The grid: one encoded cell a texel.
    #[texture(0, sample_type = "u_int", dimension = "3d")]
    pub grid: Handle<Image>,
    /// The bricks: (material, damage) a texel.
    #[texture(1, sample_type = "u_int", dimension = "3d")]
    pub atlas: Handle<Image>,
    /// The values.
    #[uniform(2)]
    pub params: VoxelParams,
    /// Where the foot of what is built stands, metres, a texel each `FOOT_M` ([`foot_heights`], visual parity V5).
    #[texture(3, sample_type = "float", filterable = false)]
    pub foot: Handle<Image>,
    /// How burnt the ground is, a texel a metre (A4, [`crate::world::scorch::Scorch`]), written by changed rows.
    #[texture(4, sample_type = "float", filterable = false)]
    pub scorch: Handle<Image>,
    /// The fog of war, a texel a fog cell ([`super::fog_view::FogView`]), read nearest.
    #[texture(5, sample_type = "float", filterable = false)]
    pub war: Handle<Image>,
    /// The tread marks, a texel each `[treads] texel_m`: when marked, seconds (r), the way the hull drove (g).
    #[texture(6, sample_type = "float", filterable = false)]
    pub marks: Handle<Image>,
    /// The ramps ([`super::ramps`]): a texel a column, its top and its corners' drops.
    #[texture(7, sample_type = "u_int")]
    pub ramps: Handle<Image>,
    /// The ramps' light ([`super::ramps`]): a texel a column, its corners' gradients.
    #[texture(8, sample_type = "u_int")]
    pub ramp_light: Handle<Image>,
}

impl Material for VoxelMaterial {
    fn fragment_shader() -> ShaderRef {
        ShaderRef::Path(VOXEL_SHADER.into())
    }

    /// The box is drawn from its back faces, so the ray starts right even with the camera inside the box.
    fn specialize(
        _pipeline: &MaterialPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _layout: &MeshVertexBufferLayoutRef,
        _key: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        descriptor.primitive.cull_mode = Some(Face::Front);
        Ok(())
    }
}

/// An sRGB 0xRRGGBB colour in linear light.
///
/// ```
/// let c = rustline::presentation::voxel_render::linear_rgb(0xffffff);
/// assert!((c.x - 1.0).abs() < 1e-6);
/// ```
pub fn linear_rgb(hex: u32) -> Vec3 {
    let ch = |shift: u32| {
        let c = ((hex >> shift) & 0xff) as f32 / 255.0;
        if c <= 0.040_45 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
    };
    Vec3::new(ch(16), ch(8), ch(0))
}

/// Where brick `b` sits in an atlas of `atlas` bricks, in bricks.
///
/// ```
/// use bevy::math::UVec3;
/// use rustline::presentation::voxel_render::atlas_slot;
/// assert_eq!(atlas_slot(64 * 64 + 65, UVec3::new(64, 64, 16)), UVec3::new(1, 1, 1));
/// ```
pub fn atlas_slot(b: u32, atlas: UVec3) -> UVec3 {
    UVec3::new(b % atlas.x, (b / atlas.x) % atlas.y, b / (atlas.x * atlas.y))
}

/// Atlas size in bricks for a capacity: x and y from `[render]`, z enough for every brick. km-1: past a cube (z over
/// x and y) x and y double until it is one again, so no side of a large atlas passes 2048 texels (the 3D side many
/// D3D12 adapters allow) up to 16 M bricks; under 64 × 64 × 64 bricks nothing changes.
pub fn atlas_dims(xy: [u32; 2], capacity: u32) -> UVec3 {
    let (mut x, mut y) = (xy[0], xy[1]);
    let z = |x: u32, y: u32| capacity.div_ceil(x * y).max(1);
    while z(x, y) > x.max(y) && x.max(y) < 256 {
        x *= 2;
        y *= 2;
    }
    UVec3::new(x, y, z(x, y))
}

/// The grid texture's bytes: the grid as it is, little-endian.
pub fn grid_bytes(world: &VoxelWorld) -> Vec<u8> {
    world.grid().iter().flat_map(|v| v.to_le_bytes()).collect()
}

/// The atlas texture's bytes: every brick copied to its slot, row by row.
pub fn atlas_bytes(world: &VoxelWorld, ad: UVec3) -> Vec<u8> {
    let (tw, th, td) = (ad.x as usize * B, ad.y as usize * B, ad.z as usize * B);
    let mut out = vec![0u8; tw * th * td * 2];
    for &v in world.grid() {
        let Cell::Brick(b) = Cell::decode(v) else { continue };
        let slot = atlas_slot(b, ad);
        let src = world.brick(b);
        for lz in 0..B {
            for ly in 0..B {
                let (z, y) = (slot.z as usize * B + lz, slot.y as usize * B + ly);
                let dst = 2 * (slot.x as usize * B + tw * (y + th * z));
                let s = 2 * B * (ly + B * lz);
                out[dst..dst + 2 * B].copy_from_slice(&src[s..s + 2 * B]);
            }
        }
    }
    out
}

/// The most cells a ray may visit on a map of `cdims` cells: `[render] max_cell_steps`, or more on a bigger map. A ray
/// steps from cell to cell across one plane of cells at a time, so inside the grid it crosses at most cx + cy + cz of
/// them: with that many steps no ray stops short of the far side (a 1 km map would lose its ground past ~400 m with 320).
///
/// ```
/// use bevy::math::UVec3;
/// use rustline::presentation::voxel_render::cell_steps;
/// assert_eq!(cell_steps(320, UVec3::new(96, 40, 96)), 320, "the test map: the config's budget is enough");
/// assert_eq!(cell_steps(320, UVec3::new(512, 40, 512)), 1065, "a 1024 m map: every plane of cells, and the first cell");
/// ```
pub fn cell_steps(config_steps: u32, cdims: UVec3) -> u32 {
    config_steps.max(cdims.x + cdims.y + cdims.z + 1)
}

/// The bytes of one z layer of the atlas, `layer` (in bricks): the bricks whose slots lie in it, in place, the rest
/// zero. The layers in order are [`atlas_bytes`]; a layer holds the bricks `layer × ad.x × ad.y` onward.
pub fn atlas_layer_bytes(world: &VoxelWorld, ad: UVec3, layer: u32) -> Vec<u8> {
    let (tw, th) = (ad.x as usize * B, ad.y as usize * B);
    let mut out = vec![0u8; tw * th * B * 2];
    let per = ad.x * ad.y;
    let end = ((layer + 1) * per).min(world.brick_slots() as u32);
    for b in layer * per..end {
        let slot = atlas_slot(b, ad);
        let src = world.brick(b);
        for lz in 0..B {
            for ly in 0..B {
                let y = slot.y as usize * B + ly;
                let dst = 2 * (slot.x as usize * B + tw * (y + th * lz));
                let s = 2 * B * (ly + B * lz);
                out[dst..dst + 2 * B].copy_from_slice(&src[s..s + 2 * B]);
            }
        }
    }
    out
}

/// The most atlas bytes the first fill sends a frame: the atlas goes up a few layers at a time (64 MiB, a 1 km map's in
/// about thirty frames), never whole in memory.
pub const ATLAS_FILL_BYTES_PER_FRAME: usize = 64 << 20;

/// The shader's values for a map.
pub fn voxel_params(map: &VoxelMap, cfg: &RenderCfg, ad: UVec3, lights: &Lights, water_level_m: f32, fog_m: (f32, f32)) -> VoxelParams {
    let [x, y, z] = map.world.dims().map(|d| d as u32);
    let [cx, cy, cz] = map.world.cdims().map(|d| d as u32);
    let vm = map.voxel_m;
    let colors = map.materials.colors();
    let kinds = map.materials.kinds(map.ids.water);
    let mut palette = [Vec4::ZERO; 256];
    for (id, ((p, &c), kind)) in palette.iter_mut().zip(&colors).zip(kinds).enumerate() {
        let name = map.materials.get(id as u8).map(|d| d.name.as_str()).unwrap_or_default();
        *p = linear_rgb(c).extend(palette_tag(kind, name));
    }
    VoxelParams {
        dims: UVec4::new(x, y, z, B as u32),
        cdims: UVec4::new(cx, cy, cz, cell_steps(cfg.max_cell_steps, UVec3::new(cx, cy, cz))),
        atlas: ad.extend(0),
        scale: Vec4::new(vm, cfg.vox_jitter, cfg.height_tint, if cfg.shadows { 1.0 } else { 0.0 }),
        sun: Vec3::from(cfg.sun_dir).normalize().extend(water_level_m / vm),
        sun_light: lambert_light(lights.sun_color, lights.sun_k),
        hemi_sky: lambert_light(lights.hemi_sky, lights.hemi_k),
        hemi_ground: lambert_light(lights.hemi_ground, lights.hemi_k),
        face: Vec4::new(cfg.side_dark, cfg.cliff_rim, cfg.cliff_foot, cfg.cliff_m / vm),
        fog: linear_rgb(cfg.fog_color).extend(fog_m.0 / vm),
        fog_end: Vec4::new(fog_m.1 / vm, 0.0, 0.0, if std::env::var_os(TERRAIN_VIEW_ENV).is_some() { 1.0 } else { 0.0 }),
        water: Vec4::new(f32::from(map.ids.water), cfg.water_clear, cfg.water_absorb_m * vm, 0.0),
        palette,
        lamps: [Vec4::ZERO; 8],
        weather: Vec4::new(cfg.struct_wear, cfg.struct_rust, cfg.struct_streak, cfg.struct_grime),
        weather_b: Vec4::new(cfg.struct_cellvar, cfg.struct_peel, cfg.struct_dull, FOOT_M),
        brick_under: linear_rgb(BRICK_UNDER).extend(0.0),
        soot: Vec4::new(cfg.struct_soot, FOOT_M, 0.0, 0.0),
        dust: linear_rgb(DUST).extend(0.0),
        // all seen until the fog's look is set (spawn_world_view)
        war: Vec4::new(crate::systems::fog::CELL_M, 1.0, 0.0, 0.0),
        war_tint: Vec4::new(1.0, 1.0, 1.0, 0.0),
        plumes: [Vec4::ZERO; 192],
        plume_n: Vec4::ZERO,
        marks: Vec4::ZERO,
    }
}

fn texture_3d(size: UVec3, data: Vec<u8>, format: TextureFormat) -> Image {
    Image::new(
        Extent3d { width: size.x, height: size.y, depth_or_array_layers: size.z },
        TextureDimension::D3,
        data,
        format,
        RenderAssetUsages::default(),
    )
}

/// Startup, after the map: the textures, the world's box, the camera on its rig and the sun for Bevy's meshes.
///
/// The frame is the JS's (js/view.js:22-36): no tonemapping (three.js r186's default), the scene's light a hemisphere
/// and a sun (the biome's on a biome map), antialiasing (SMAA here, the JS's 4× MSAA: the voxel pass writes one depth a
/// pixel), and the fog that follows the camera ([`follow_fog`]). Bevy's meshes take the same light: the sun as a
/// directional light of illuminance `sun_k` under an exposure of 1 (so a face square to it reflects albedo × `sun_k`
/// / π, as in three.js), the hemisphere as an ambient light of its sky and ground colours' mean (Bevy has no hemisphere
/// light: tops get a little less sky, undersides a little more).
#[allow(clippy::too_many_arguments)]
pub fn spawn_world_view(
    mut commands: Commands,
    cfg: Res<GameConfig>,
    map: Res<VoxelMap>,
    land: Option<Res<crate::world::MapLand>>,
    content: Option<Res<crate::content::data::Content>>,
    mut images: ResMut<Assets<Image>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<VoxelMaterial>>,
    mut plain: ResMut<Assets<StandardMaterial>>,
    uploads: Res<UploadQueue>,
    ramps: Option<Res<super::ramps::RampField>>,
) {
    let r = &cfg.render;
    let lights = Lights::of(r, land.as_ref().and_then(|l| l.land.spec.biome.as_ref()));
    let ad = atlas_dims(r.atlas_bricks_xy, map.world.capacity());
    let cd = UVec3::from_array(map.world.cdims().map(|d| d as u32));
    let grid = images.add(texture_3d(cd, grid_bytes(&map.world), TextureFormat::R32Uint));
    // the atlas is made empty on the GPU and filled a few layers a frame (queue_voxel_uploads): never whole in memory
    let ts = ad * B as u32;
    let atlas = images.add(Image::new_uninit(
        Extent3d { width: ts.x, height: ts.y, depth_or_array_layers: ts.z },
        TextureDimension::D3,
        TextureFormat::Rg8Uint,
        RenderAssetUsages::default(),
    ));
    {
        let mut u = uploads.lock();
        u.textures = Some(VoxelTextures { grid: grid.id(), atlas: atlas.id(), atlas_bricks: ad });
        u.fill = 0..(map.world.brick_slots() as u32).div_ceil(ad.x * ad.y);
        u.max_bricks_per_frame = r.max_bricks_per_frame;
        u.gpu_grid = map.world.grid().to_vec();
    }
    let fog = fog_range(r, cfg.camera.start_dist_m);
    let (fd, feet) = foot_heights(&map, land.as_ref().map(|l| (l.land.n, &l.land.hf[..])));
    let foot = images.add(Image::new(
        Extent3d { width: fd.x, height: fd.y, depth_or_array_layers: 1 },
        TextureDimension::D2,
        feet.iter().flat_map(|f| f.to_le_bytes()).collect(),
        TextureFormat::R32Float,
        RenderAssetUsages::default(),
    ));
    let burnt = crate::world::scorch::Scorch::new(fd.x, fd.y);
    let scorch = images.add(Image::new(
        Extent3d { width: fd.x, height: fd.y, depth_or_array_layers: 1 },
        TextureDimension::D2,
        burnt.cells.clone(),
        TextureFormat::R8Unorm,
        RenderAssetUsages::default(),
    ));
    uploads.lock().scorch = Some(scorch.id());
    commands.insert_resource(burnt);
    let mut params = voxel_params(&map, r, ad, &lights, cfg.relief.water_level_m as f32, fog);
    // snow on what is built in the lands that have it (js/view.js snowTop)
    params.soot.z = if land.as_ref().and_then(|l| l.land.spec.biome.as_ref()).is_some_and(|b| b.snow) { 1.0 } else { 0.0 };
    // the fog of war painted on the voxels (design/fog-of-war.md): its cells' states, a texel each
    let war_view = super::fog_view::FogView::new(map.side_m(), &mut images);
    let look = super::fog_view::FogLook::from_content(content.as_deref()).params();
    params.war = look.a;
    params.war_tint = look.tint;
    let war = war_view.image.clone();
    commands.insert_resource(war_view);
    commands.insert_resource(super::fog_view::HeldCells::default());
    // the tread marks (design/deserto.md D3): unmarked ground, the hulls' treads written in by boxes
    let mw = (map.side_m() / cfg.treads.texel_m).ceil().max(1.0) as u32;
    let marks = images.add(Image::new(
        Extent3d { width: mw, height: mw, depth_or_array_layers: 1 },
        TextureDimension::D2,
        vec![0u8; (mw * mw * 8) as usize],
        TextureFormat::Rg32Float,
        RenderAssetUsages::default(),
    ));
    uploads.lock().marks = Some(marks.id());
    params.marks = Vec4::new(0.0, cfg.treads.fade_s, cfg.treads.texel_m, cfg.treads.strength);
    // the ramps (super::ramps): a texel a column, from the field made first at MapReady; off: one empty texel
    let ramp_field = ramps.as_deref().cloned().unwrap_or_default();
    let (rw, rh, (ramp_bytes, light_bytes)) = if ramp_field.on() {
        (ramp_field.n[0] as u32, ramp_field.n[1] as u32, super::ramps::bytes(&ramp_field.texels))
    } else {
        (1, 1, (vec![0u8; 8], vec![0u8; 8]))
    };
    let ramp_image = |bytes: Vec<u8>| Image::new(Extent3d { width: rw, height: rh, depth_or_array_layers: 1 }, TextureDimension::D2, bytes, TextureFormat::Rg32Uint, RenderAssetUsages::default());
    let ramps = images.add(ramp_image(ramp_bytes));
    let ramp_light = images.add(ramp_image(light_bytes));
    let reach = if ramp_field.on() { ramp_field.reach } else { 0.0 };
    {
        let mut u = uploads.lock();
        u.ramps = Some(ramps.id());
        u.ramp_light = Some(ramp_light.id());
        u.ramp_reach = reach;
    }
    params.fog_end.z = if reach > 0.0 { 1.0 } else { 0.0 }; // the shader's ramps on (1) or off
    let material = materials.add(VoxelMaterial { grid, atlas, params, foot, scorch, war, marks, ramps, ramp_light });
    let size = Vec3::from_array(map.world.dims().map(|d| d as f32)) * map.voxel_m;
    commands.spawn((
        Mesh3d(meshes.add(Cuboid::from_size(size))),
        MeshMaterial3d(material),
        Transform::from_translation(size * 0.5),
        NotShadowCaster,
        NotShadowReceiver,
    ));
    // the diorama's base: bands of earth under the map, the map's own section running on down into them
    let mut y = 0.0f32;
    for [h, rgb] in &r.plinth_bands {
        let rgb = *rgb as u32;
        let c = Color::srgb_u8((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8);
        commands.spawn((
            Mesh3d(meshes.add(Cuboid::new(size.x, *h, size.z))),
            MeshMaterial3d(plain.add(StandardMaterial { base_color: c, perceptual_roughness: 1.0, reflectance: 0.0, ..default() })),
            Transform::from_xyz(size.x * 0.5, y - h * 0.5, size.z * 0.5),
            NotShadowCaster,
        ));
        y -= h;
    }
    commands.insert_resource(ClearColor(Color::LinearRgba(LinearRgba::from_vec3(linear_rgb(r.sky_color)))));
    let mut rig = RtsCamera::start(&cfg.camera, map.side_m());
    rig.focus_y = map.height_at(rig.focus.x, rig.focus.y);
    let at = rig_transform(&cfg.camera, &rig);
    let fog_color = Color::LinearRgba(LinearRgba::from_vec3(linear_rgb(r.fog_color)));
    let hemi = linear_rgb(lights.hemi_sky).lerp(linear_rgb(lights.hemi_ground), 0.5);
    let mut cam = commands.spawn((
        // the depth readable: the smoke's pass reads how far each pixel's ray goes (plumes_pass.rs); copied by the
        // pixel filter on the units (pixel_units.rs)
        Camera3d {
            depth_texture_usages: (bevy::render::render_resource::TextureUsages::RENDER_ATTACHMENT
                | bevy::render::render_resource::TextureUsages::TEXTURE_BINDING
                | bevy::render::render_resource::TextureUsages::COPY_SRC)
                .into(),
            ..default()
        },
        Projection::Perspective(PerspectiveProjection { fov: cfg.camera.fov_deg.to_radians(), ..default() }),
        // The voxel pass writes depth per pixel: one sample a pixel.
        Msaa::Off,
        bevy::core_pipeline::tonemapping::Tonemapping::None,
        // The transmissive pass on: the units are drawn there, after the x-ray twins have met the map's depth alone
        // (aids.rs units_after_twins). No copy of the screen: nothing is seen through them.
        bevy::pbr::ScreenSpaceTransmission { steps: 0, ..default() },
        // No tonemapping, so no dithering either (Bevy dithers in its tonemapping pass).
        bevy::core_pipeline::tonemapping::DebandDither::Disabled,
        // Exposure 1 (Bevy divides by 1.2 × 2^ev100): light values are three.js's.
        bevy::camera::Exposure { ev100: -(1.2f32.log2()) },
        bevy::light::AmbientLight {
            color: Color::LinearRgba(LinearRgba::from_vec3(hemi)),
            brightness: lights.hemi_k / std::f32::consts::PI,
            affects_lightmapped_meshes: true,
        },
        bevy::pbr::DistanceFog {
            color: fog_color,
            directional_light_color: Color::NONE,
            directional_light_exponent: 8.0,
            falloff: bevy::pbr::FogFalloff::Linear { start: fog.0, end: fog.1 },
        },
        at,
        rig,
    ));
    if r.smaa {
        cam.insert(bevy::anti_alias::smaa::Smaa::default());
    }
    let sun = Vec3::from(r.sun_dir).normalize();
    commands.spawn((
        DirectionalLight {
            color: Color::LinearRgba(LinearRgba::from_vec3(linear_rgb(lights.sun_color))),
            illuminance: lights.sun_k,
            shadow_maps_enabled: r.mesh_shadows,
            ..default()
        },
        bevy::light::CascadeShadowConfigBuilder {
            num_cascades: 2,
            first_cascade_far_bound: r.shadow_first_m,
            maximum_distance: r.shadow_max_m,
            ..default()
        }
        .build(),
        Transform::default().looking_to(-sun, Vec3::Y),
    ));
    commands.insert_resource(bevy::light::DirectionalLightShadowMap { size: r.shadow_map_px });
}

/// Every frame: the fog where the camera's distance puts it (js/view.js:799), on the voxels and on Bevy's meshes. The
/// voxels' material is rewritten only when the fog moved by more than a few centimetres.
pub fn follow_fog(
    cfg: Res<GameConfig>,
    mut cams: Query<(&RtsCamera, &mut bevy::pbr::DistanceFog)>,
    boxes: Query<&MeshMaterial3d<VoxelMaterial>>,
    mut materials: ResMut<Assets<VoxelMaterial>>,
    storm: Option<Res<crate::systems::storm::Storm>>,
    mut look: (ResMut<ClearColor>, Query<&mut DirectionalLight>),
    mut base: Local<Option<(Vec4, f32)>>,
    mut last_k: Local<f32>,
) {
    /// Below this change, in voxels, the material is left as it is.
    const FOG_EPS_VOX: f32 = 0.2;
    let Ok((rig, mut fog)) = cams.single_mut() else { return };
    let (mut near, mut far) = fog_range(&cfg.render, rig.dist);
    // D4: a sandstorm's haze closes in on the camera's focus, the sky and the fog go the dust's colour, the sun dims
    // (the wall of its front already veils a little)
    let c = &cfg.storm;
    let k = storm.as_deref().map_or(0.0, |s| {
        let e = s.t - s.at;
        let wall = if (0.0..c.warn_s + c.ramp_s).contains(&e) { 0.3 * s.front(c) } else { 0.0 };
        s.k.max(wall)
    });
    if k > 0.0 {
        near += (rig.dist + c.haze_near_m - near) * k;
        far += (rig.dist + c.haze_far_m - far) * k;
    }
    let dust = Color::srgb(c.dust_col[0], c.dust_col[1], c.dust_col[2]).to_linear().to_vec3();
    let fog_col = linear_rgb(cfg.render.fog_color).lerp(dust, k);
    let tint = (k - *last_k).abs() > 0.004 || (k == 0.0) != (*last_k == 0.0);
    if let bevy::pbr::FogFalloff::Linear { start, end } = &mut fog.falloff
        && ((*start - near).abs() > 1e-3 || (*end - far).abs() > 1e-3)
    {
        *start = near;
        *end = far;
    }
    if tint {
        fog.color = Color::LinearRgba(LinearRgba::from_vec3(fog_col));
        let (clear, suns) = &mut look;
        clear.0 = Color::LinearRgba(LinearRgba::from_vec3(linear_rgb(cfg.render.sky_color).lerp(dust, k)));
        for mut sun in suns.iter_mut() {
            let b = base.get_or_insert((Vec4::ZERO, sun.illuminance));
            sun.illuminance = b.1 * (1.0 - k * (1.0 - c.sun_k));
        }
    }
    let Ok(handle) = boxes.single() else { return };
    let vm = cfg.world.voxel_m;
    let changed = tint || materials.get(&handle.0).is_some_and(|m| (m.params.fog.w - near / vm).abs() > FOG_EPS_VOX || (m.params.fog_end.x - far / vm).abs() > FOG_EPS_VOX);
    if changed && let Some(mut m) = materials.get_mut(&handle.0) {
        m.params.fog.w = near / vm;
        m.params.fog_end.x = far / vm;
        if tint {
            let b = base.get_or_insert((m.params.sun_light, 0.0));
            if b.0 == Vec4::ZERO {
                b.0 = m.params.sun_light;
            }
            m.params.sun_light = b.0 * (1.0 - k * (1.0 - c.sun_k));
            m.params.fog = fog_col.extend(near / vm);
            *last_k = k;
        }
    }
}

// ---- P2: changed cells to the GPU (the spike's S3.1) -------------------------------------------------------------------

/// The two textures the cells go into, and the atlas's size in bricks.
#[derive(Clone, Copy, Debug)]
pub struct VoxelTextures {
    pub grid: AssetId<Image>,
    pub atlas: AssetId<Image>,
    pub atlas_bricks: UVec3,
}

/// One changed grid cell: its new grid value and, when it holds a brick, the brick's bytes and its atlas corner (texels).
#[derive(Clone, Debug, PartialEq)]
pub struct CellUpload {
    pub cell: UVec3,
    pub value: u32,
    pub brick: Option<(UVec3, Vec<u8>)>,
}

/// What the main world hands the render world.
#[derive(Default, Debug)]
pub struct Uploads {
    /// Cells waiting, oldest first.
    pub items: VecDeque<CellUpload>,
    /// The atlas's first fill: the z layers (bricks) still to send, and those sent and not yet written (their first
    /// texel's z, their bytes).
    pub fill: std::ops::Range<u32>,
    pub layers: VecDeque<(u32, Vec<u8>)>,
    /// The whole grid to write, after the renderer started again.
    pub grid_all: Option<Vec<u8>>,
    /// The renderer started again (recover.rs): everything goes up again ([`resend_after_loss`]).
    pub resend: bool,
    /// The textures, once the world's view is spawned.
    pub textures: Option<VoxelTextures>,
    /// The grid as the GPU has it (the cells sent last), so a cell held under the fog of war keeps its brick: a brick
    /// slot it still shows is not written over by another cell's brick while it is held.
    pub gpu_grid: Vec<u32>,
    /// The scorch texture (A4), and its rows changed and not yet written: the first row and their bytes.
    pub scorch: Option<AssetId<Image>>,
    pub scorch_rows: VecDeque<(u32, Vec<u8>)>,
    /// The tread marks' texture, and the boxes marked and not yet written: corner, size (texels), bytes.
    pub marks: Option<AssetId<Image>>,
    pub marks_boxes: VecDeque<(UVec2, UVec2, Vec<u8>)>,
    /// The ramps: the cut's texture and the light's, the reach (0: off), and the boxes redone and not yet written:
    /// corner, size, the cut's bytes and the light's.
    pub ramps: Option<AssetId<Image>>,
    pub ramp_light: Option<AssetId<Image>>,
    pub ramp_reach: f32,
    pub ramp_boxes: VecDeque<(UVec2, UVec2, Vec<u8>, Vec<u8>)>,
    /// Most bricks written a frame (`[render] max_bricks_per_frame`).
    pub max_bricks_per_frame: usize,
    /// Bricks written in all, and the slowest frame's writes, ms (render thread).
    pub bricks_written: usize,
    pub worst_ms: f64,
}

/// The queue both worlds hold: the main world pushes, the render world drains; each holds the lock briefly.
#[derive(Resource, Clone, Default, Debug)]
pub struct UploadQueue(pub Arc<Mutex<Uploads>>);

impl UploadQueue {
    /// The queue, locked. A poisoned lock (a panic while held) still hands over its data: the cells are plain values.
    pub fn lock(&self) -> std::sync::MutexGuard<'_, Uploads> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// The uploads of the cells `changed` (grid indices) of a world, with an atlas `ad` bricks in size.
pub fn cell_uploads(world: &VoxelWorld, changed: &[u32], ad: UVec3) -> Vec<CellUpload> {
    let cd = world.cdims();
    changed
        .iter()
        .map(|&c| {
            let c = c as usize;
            let value = world.grid()[c];
            let cell = UVec3::new((c % cd[0]) as u32, ((c / cd[0]) % cd[1]) as u32, (c / (cd[0] * cd[1])) as u32);
            let brick = match Cell::decode(value) {
                Cell::Brick(b) => Some((atlas_slot(b, ad) * B as u32, world.brick(b).to_vec())),
                _ => None,
            };
            CellUpload { cell, value, brick }
        })
        .collect()
}

/// Whether a grid cell's footprint has a fog cell seen now (no fog view: all seen).
fn cell_in_view(view: Option<&super::fog_view::FogView>, world: &VoxelWorld, voxel_m: f32, c: u32) -> bool {
    let Some(v) = view else { return true };
    let cd = world.cdims();
    let (cx, cz) = (c as usize % cd[0], c as usize / (cd[0] * cd[1]));
    let side = B as f32 * voxel_m;
    let lo = Vec2::new(cx as f32 * side, cz as f32 * side);
    v.any_seen(lo, lo + Vec2::splat(side))
}

/// The brick a grid value points at, if any.
fn brick_of(value: u32) -> Option<u32> {
    match Cell::decode(value) {
        Cell::Brick(b) => Some(b),
        _ => None,
    }
}

/// Main world, every frame: the atlas's next layers while its first fill lasts (up to
/// [`ATLAS_FILL_BYTES_PER_FRAME`], each from the bricks as they are now), then the cells the world changed go to the
/// queue. Under the fog of war (design/fog-of-war.md) a cell changed where no fog cell of its footprint is seen is
/// held ([`super::fog_view::HeldCells`]) and goes up, as it is then, once one is seen; a held cell whose brick slot
/// another cell going up now takes goes up with it (its slot is about to show something else).
pub fn queue_voxel_uploads(
    mut map: ResMut<VoxelMap>,
    uploads: Res<UploadQueue>,
    view: Option<Res<super::fog_view::FogView>>,
    held: Option<ResMut<super::fog_view::HeldCells>>,
    mut field: Option<ResMut<super::ramps::RampField>>,
) {
    {
        let mut u = uploads.lock();
        if let Some(t) = u.textures
            && !u.fill.is_empty()
        {
            let ad = t.atlas_bricks;
            let per_layer = (ad.x * ad.y) as usize * B * B * B * 2;
            let n = (ATLAS_FILL_BYTES_PER_FRAME / per_layer).max(1) as u32;
            let (lo, hi) = (u.fill.start, (u.fill.start + n).min(u.fill.end));
            for layer in lo..hi {
                let bytes = atlas_layer_bytes(&map.world, ad, layer);
                u.layers.push_back((layer * B as u32, bytes));
            }
            u.fill.start = hi;
        }
    }
    let changed = map.world.take_changed();
    // the ramps: the columns round each changed cell's footprint redone (their corners read `reach` round), for the
    // shader and for what is drawn on the ground
    {
        let reach = uploads.lock().ramp_reach;
        if reach > 0.0 && !changed.is_empty() {
            let cd = map.world.cdims();
            let [nx, _, nz] = map.world.dims().map(|d| d as i32);
            let mut cols: Vec<(i32, i32)> = changed.iter().map(|&c| ((c as usize % cd[0]) as i32, (c as usize / (cd[0] * cd[1])) as i32)).collect();
            cols.sort_unstable();
            cols.dedup();
            let m = super::ramps::redo_margin(reach);
            let mut boxes = Vec::with_capacity(cols.len());
            for (cx, cz) in cols {
                let (x0, z0) = ((cx * B as i32 - m).max(0), (cz * B as i32 - m).max(0));
                let (x1, z1) = (((cx + 1) * B as i32 + m).min(nx), ((cz + 1) * B as i32 + m).min(nz));
                let t = super::ramps::texels(&map.world, x0, z0, x1, z1, reach);
                let (at, size) = (UVec2::new(x0 as u32, z0 as u32), UVec2::new((x1 - x0) as u32, (z1 - z0) as u32));
                if let Some(f) = field.as_deref_mut() {
                    f.write_box(at, size, &t);
                }
                let (cut, light) = super::ramps::bytes(&t);
                boxes.push((at, size, cut, light));
            }
            uploads.lock().ramp_boxes.extend(boxes);
        }
    }
    let fresh = view.as_ref().is_some_and(|v| v.fresh);
    if changed.is_empty() && !fresh {
        return;
    }
    let (world, vm) = (&map.world, map.voxel_m);
    let in_view = |c: u32| cell_in_view(view.as_deref(), world, vm, c);
    let mut now = match held {
        Some(mut h) => {
            let mut now = h.sift(changed, in_view);
            if fresh {
                now.extend(h.release(in_view));
            }
            // a held cell's brick slot taken by a cell going up: the held one goes up too
            if !h.cells.is_empty() && !now.is_empty() {
                let u = uploads.lock();
                let slots: std::collections::HashMap<u32, u32> =
                    h.cells.iter().filter_map(|&c| u.gpu_grid.get(c as usize).and_then(|&g| brick_of(g)).map(|b| (b, c))).collect();
                drop(u);
                let taken: Vec<u32> = now.iter().filter_map(|&c| brick_of(world.grid()[c as usize])).filter_map(|b| slots.get(&b).copied()).collect();
                for c in taken {
                    h.cells.remove(&c);
                    now.push(c);
                }
            }
            now
        }
        None => changed,
    };
    if now.is_empty() {
        return;
    }
    now.sort_unstable();
    now.dedup();
    let mut u = uploads.lock();
    let Some(t) = u.textures else { return };
    for &c in &now {
        if let Some(g) = u.gpu_grid.get_mut(c as usize) {
            *g = world.grid()[c as usize];
        }
    }
    let items = cell_uploads(world, &now, t.atlas_bricks);
    u.items.extend(items);
}

/// Main world, when the renderer started again (recover.rs): the new textures hold the map as it was made, so the voxels,
/// the burnt ground, the tread marks and the ramps all go up as they are now. The cells held under the fog of war go up
/// with the rest: what they showed is gone with the old card.
pub fn resend_after_loss(
    map: Option<Res<VoxelMap>>,
    uploads: Res<UploadQueue>,
    scorch: Option<Res<crate::world::scorch::Scorch>>,
    treads: Option<Res<crate::systems::treads::Treads>>,
    field: Option<Res<super::ramps::RampField>>,
    held: Option<ResMut<super::fog_view::HeldCells>>,
) {
    let mut u = uploads.lock();
    if !u.resend {
        return;
    }
    let (Some(map), Some(t)) = (map, u.textures) else { return };
    u.resend = false;
    u.items.clear();
    u.layers.clear();
    u.fill = 0..(map.world.brick_slots() as u32).div_ceil(t.atlas_bricks.x * t.atlas_bricks.y);
    u.gpu_grid = map.world.grid().to_vec();
    u.grid_all = Some(grid_bytes(&map.world));
    if let Some(mut h) = held {
        h.cells.clear();
    }
    u.scorch_rows.clear();
    if let Some(s) = scorch {
        u.scorch_rows.push_back((0, s.cells.clone()));
    }
    u.marks_boxes.clear();
    if let Some(m) = treads.filter(|m| !m.cells.is_empty()) {
        let bytes = m.cells.iter().flat_map(|c| c.iter().flat_map(|v| v.to_le_bytes())).collect();
        u.marks_boxes.push_back((UVec2::ZERO, UVec2::new(m.w as u32, m.h as u32), bytes));
    }
    u.ramp_boxes.clear();
    if let Some(f) = field.filter(|f| f.on()) {
        let (cut, light) = super::ramps::bytes(&f.texels);
        u.ramp_boxes.push_back((UVec2::ZERO, UVec2::new(f.n[0] as u32, f.n[1] as u32), cut, light));
    }
}

/// Main world, every frame: each blast that digs burns the ground round it (A4, js/world.js blastVoxels), and the rows
/// it changed go to the queue.
pub fn scorch_blasts(mut blasts: MessageReader<crate::systems::Blast>, scorch: Option<ResMut<crate::world::scorch::Scorch>>, uploads: Res<UploadQueue>) {
    let Some(mut scorch) = scorch else {
        blasts.clear();
        return;
    };
    for b in blasts.read() {
        scorch.burn(b.at.xz() / FOOT_M, b.radius_m / FOOT_M);
    }
    if let Some(rows) = scorch.take_rows() {
        uploads.lock().scorch_rows.push_back(rows);
    }
}

/// Main world, every frame: a patch of ground set alight burns the ground under it once (the Studio's sheet m51: the
/// napalm leaves black ground), wider where the flamethrower's fuel soaked it.
pub fn scorch_fires(fires: Option<Res<crate::systems::fire::Fires>>, scorch: Option<ResMut<crate::world::scorch::Scorch>>, uploads: Res<UploadQueue>, mut seen: Local<std::collections::HashSet<(i32, i32)>>) {
    let (Some(fires), Some(mut scorch)) = (fires, scorch) else { return };
    if fires.list.is_empty() {
        seen.clear();
        return;
    }
    for f in fires.list.iter().filter(|f| f.voxel.is_none()) {
        let key = ((f.at.x * 2.0).floor() as i32, (f.at.z * 2.0).floor() as i32);
        if seen.insert(key) {
            scorch.burn(f.at.xz() / FOOT_M, if f.fuel > 0.0 { SCORCH_NAPALM_M } else { SCORCH_FIRE_M } / FOOT_M);
        }
    }
    if let Some(rows) = scorch.take_rows() {
        uploads.lock().scorch_rows.push_back(rows);
    }
}

/// [`scorch_fires`]: the radius a napalm patch and a plain ground fire burn, metres.
const SCORCH_NAPALM_M: f32 = 0.7;
/// See [`SCORCH_NAPALM_M`].
const SCORCH_FIRE_M: f32 = 0.2;

/// Main world, every frame: the treads marked since the last frame go to the queue, and every half second the shader is
/// told the game's clock, so the marks fade (design/deserto.md D3).
pub fn feed_marks(
    time: Res<Time<Virtual>>,
    treads: Option<ResMut<crate::systems::treads::Treads>>,
    uploads: Res<UploadQueue>,
    boxes: Query<&MeshMaterial3d<VoxelMaterial>>,
    mut materials: ResMut<Assets<VoxelMaterial>>,
    mut told: Local<f32>,
) {
    let treads_now = treads.map(|mut treads| {
        let marked = treads.take_boxes();
        if !marked.is_empty() {
            uploads.lock().marks_boxes.extend(marked);
        }
        treads
    });
    let now = time.elapsed_secs();
    if (now - *told).abs() < 0.5 {
        return;
    }
    let Ok(handle) = boxes.single() else { return };
    let Some(mut m) = materials.get_mut(&handle.0) else { return };
    m.params.marks.x = now;
    *told = now;
    // `RUSTLINE_LOG_MARKS`: every 10 s, the clock the shader fades the marks by and how many texels it still draws
    if std::env::var_os("RUSTLINE_LOG_MARKS").is_some() && (now / 10.0).floor() != ((now - 0.5) / 10.0).floor() {
        let fade = m.params.marks.y;
        let (shown, all) = treads_now.as_deref().map_or((0, 0), |t| (t.drawn(now, fade), t.cells.iter().filter(|c| c[0] > 0.0).count()));
        println!("rustline marks: [{now:6.1} s] shader clock {:.1}, fade {fade:.0} s, texels drawn {shown}, faded {}", m.params.marks.x, all - shown);
    }
}

/// Render world (`RenderSystems::PrepareResources`): writes the queued cells into the two textures, each brick before
/// its grid texel, so the grid never points at a brick the atlas does not hold yet.
pub fn upload_voxels(uploads: Res<UploadQueue>, images: Res<RenderAssets<GpuImage>>, queue: Res<RenderQueue>) {
    let mut u = uploads.lock();
    if let Some(scorch) = u.scorch.and_then(|id| images.get(id)) {
        let w = scorch.texture.width();
        while let Some((z, bytes)) = u.scorch_rows.pop_front() {
            queue.write_texture(
                TexelCopyTextureInfo { texture: &scorch.texture, mip_level: 0, origin: Origin3d { x: 0, y: z, z: 0 }, aspect: TextureAspect::All },
                &bytes,
                TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(w), rows_per_image: None },
                Extent3d { width: w, height: bytes.len() as u32 / w, depth_or_array_layers: 1 },
            );
        }
    }
    if let Some(marks) = u.marks.and_then(|id| images.get(id)) {
        let (w, h) = (marks.texture.width(), marks.texture.height());
        while let Some((at, size, bytes)) = u.marks_boxes.pop_front() {
            if at.x + size.x > w || at.y + size.y > h || bytes.len() != (size.x * size.y * 8) as usize {
                continue;
            }
            queue.write_texture(
                TexelCopyTextureInfo { texture: &marks.texture, mip_level: 0, origin: Origin3d { x: at.x, y: at.y, z: 0 }, aspect: TextureAspect::All },
                &bytes,
                TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(size.x * 8), rows_per_image: None },
                Extent3d { width: size.x, height: size.y, depth_or_array_layers: 1 },
            );
        }
    }
    if let (Some(ramps), Some(light)) = (u.ramps.and_then(|id| images.get(id)), u.ramp_light.and_then(|id| images.get(id))) {
        let (w, h) = (ramps.texture.width(), ramps.texture.height());
        while let Some((at, size, cut, lit)) = u.ramp_boxes.pop_front() {
            let n = (size.x * size.y * 8) as usize;
            if at.x + size.x > w || at.y + size.y > h || cut.len() != n || lit.len() != n {
                continue;
            }
            for (tex, bytes) in [(&ramps.texture, &cut), (&light.texture, &lit)] {
                queue.write_texture(
                    TexelCopyTextureInfo { texture: tex, mip_level: 0, origin: Origin3d { x: at.x, y: at.y, z: 0 }, aspect: TextureAspect::All },
                    bytes,
                    TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(size.x * 8), rows_per_image: None },
                    Extent3d { width: size.x, height: size.y, depth_or_array_layers: 1 },
                );
            }
        }
    }
    if u.items.is_empty() && u.layers.is_empty() && u.grid_all.is_none() {
        return;
    }
    let Some(t) = u.textures else { return };
    let (Some(grid), Some(atlas)) = (images.get(t.grid), images.get(t.atlas)) else { return };
    if let Some(bytes) = u.grid_all.take() {
        let size = grid.texture.size();
        queue.write_texture(
            TexelCopyTextureInfo { texture: &grid.texture, mip_level: 0, origin: Origin3d::ZERO, aspect: TextureAspect::All },
            &bytes,
            TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(4 * size.width), rows_per_image: Some(size.height) },
            size,
        );
    }
    let t0 = std::time::Instant::now();
    // the first fill's layers before the cells: a cell's brick is never older than its layer
    let (tw, th) = (t.atlas_bricks.x * B as u32, t.atlas_bricks.y * B as u32);
    while let Some((z, bytes)) = u.layers.pop_front() {
        queue.write_texture(
            TexelCopyTextureInfo { texture: &atlas.texture, mip_level: 0, origin: Origin3d { x: 0, y: 0, z }, aspect: TextureAspect::All },
            &bytes,
            TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(2 * tw), rows_per_image: Some(th) },
            Extent3d { width: tw, height: th, depth_or_array_layers: B as u32 },
        );
    }
    let mut bricks = 0;
    while let Some(item) = u.items.front() {
        if item.brick.is_some() && bricks >= u.max_bricks_per_frame {
            break;
        }
        let Some(item) = u.items.pop_front() else { break };
        if let Some((slot, bytes)) = &item.brick {
            let b = B as u32;
            queue.write_texture(
                TexelCopyTextureInfo {
                    texture: &atlas.texture,
                    mip_level: 0,
                    origin: Origin3d { x: slot.x, y: slot.y, z: slot.z },
                    aspect: TextureAspect::All,
                },
                bytes,
                TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(2 * b), rows_per_image: Some(b) },
                Extent3d { width: b, height: b, depth_or_array_layers: b },
            );
            bricks += 1;
        }
        queue.write_texture(
            TexelCopyTextureInfo {
                texture: &grid.texture,
                mip_level: 0,
                origin: Origin3d { x: item.cell.x, y: item.cell.y, z: item.cell.z },
                aspect: TextureAspect::All,
            },
            &item.value.to_le_bytes(),
            TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(4), rows_per_image: Some(1) },
            Extent3d { width: 1, height: 1, depth_or_array_layers: 1 },
        );
    }
    u.bricks_written += bricks;
    let ms = t0.elapsed().as_secs_f64() * 1000.0;
    u.worst_ms = u.worst_ms.max(ms);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::brickmap::VoxelWorld;

    fn shipped() -> GameConfig {
        GameConfig::load(std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("config/game.toml").as_path()).expect("config/game.toml loads")
    }

    #[test]
    fn a_biome_map_takes_its_sun_and_sky_light_and_the_others_the_renders() {
        let cfg = shipped();
        let base = Lights::of(&cfg.render, None);
        assert_eq!((base.sun_color, base.sun_k, base.hemi_k), (cfg.render.sun_color, cfg.render.sun_k, cfg.render.hemi_k));
        let ice = cfg.map.biome.iter().find(|b| b.id == "ice").expect("the ice biome in data/");
        let l = Lights::of(&cfg.render, Some(ice));
        assert_eq!((l.sun_color, l.hemi_sky, l.hemi_ground), (ice.sun_color, ice.hemi_sky, ice.hemi_ground));
        assert!((l.sun_k - ice.sun_k as f32).abs() < 1e-6 && (l.hemi_k - ice.hemi_k as f32).abs() < 1e-6);
    }

    /// A map 8 m square of air, with a building's zone over x and z 2-4 m whose foundation tops out at 1.5 m.
    fn zoned_map(cfg: &GameConfig) -> VoxelMap {
        use crate::world::{
            collapse::Zone,
            damage::DamageProps,
            materials::{GroundIds, MaterialTable},
        };
        let materials = MaterialTable::new(&cfg.material).unwrap();
        let ids = GroundIds::resolve(&materials).unwrap();
        let vm = cfg.world.voxel_m;
        let n = (8.0 / vm) as usize;
        let world = VoxelWorld::new([n, 8, n], 64).unwrap();
        let v = |m: f32| (m / vm) as i32;
        let zone = Zone { name: "house".into(), lo: [v(2.0), 0, v(2.0)], hi: [v(4.0), 8, v(4.0)], base: v(1.5), slabs: Vec::new(), plan: None };
        let props = DamageProps::new(&materials);
        VoxelMap { world, voxel_m: vm, materials, ids, props, zones: vec![zone], missing: Vec::new(), seed: 0, gen_ms: 0.0 }
    }

    #[test]
    fn a_wall_stands_on_its_foundation_inside_its_zone_and_on_the_ground_outside() {
        let cfg = shipped();
        let map = zoned_map(&cfg);
        let hf: Vec<f32> = (0..64).map(|i| i as f32 * 0.1).collect();
        let (size, feet) = foot_heights(&map, Some((8, &hf)));
        assert_eq!(size, UVec2::new(8, 8), "a texel a metre");
        let at = |i: usize, j: usize| feet[i + 8 * j];
        assert!((at(2, 3) - 1.5).abs() < 1e-6, "inside the zone, the top of its foundation: {}", at(2, 3));
        assert!((at(5, 6) - hf[5 + 8 * 6]).abs() < 1e-6, "outside, the relief's ground");
        let (_, bare) = foot_heights(&map, None);
        assert_eq!(bare[0], NO_FOOT, "no relief: no ground known outside the zones");
        assert!((bare[2 + 8 * 2] - 1.5).abs() < 1e-6, "the zone still knows its foot");
    }

    #[test]
    fn a_light_reflects_off_a_lambert_face_over_pi_as_in_three_js() {
        // White at strength pi: a white face square to it reflects exactly white.
        let w = lambert_light(0xffffff, std::f32::consts::PI);
        assert!((w - Vec4::new(1.0, 1.0, 1.0, 0.0)).abs().max_element() < 1e-5, "{w}");
    }

    #[test]
    fn changed_cells_go_up_with_their_bricks() {
        let mut w = VoxelWorld::new([16, 8, 8], 4).unwrap();
        w.put_cell(0, 0, 0, &[3; 512]).unwrap();
        w.put_cell(1, 0, 0, &[3; 512]).unwrap();
        w.rebuild();
        w.set(9, 7, 0, 0, 0).unwrap();
        w.commit(1);
        let changed = w.take_changed();
        let ups = cell_uploads(&w, &changed, UVec3::new(2, 2, 1));
        let up = ups.iter().find(|u| u.cell == UVec3::new(1, 0, 0)).expect("the dug cell goes up");
        let (slot, bytes) = up.brick.as_ref().expect("with its brick");
        assert_eq!(*slot, UVec3::ZERO, "the first brick, slot 0");
        assert_eq!(bytes.len(), 2 * 512);
        assert_eq!(bytes[2 * (1 + 8 * 7)], 0, "voxel (9, 7, 0) is air in the brick");
        assert_eq!(Cell::decode(up.value), Cell::Brick(0));
    }

    /// The card lost (recover.rs) after a cell was dug under the fog and the ground burnt: all goes up as it is now, not
    /// as the map was made, and what waited for the old card is dropped; asked once, it goes once.
    #[test]
    fn after_a_lost_card_the_world_goes_up_again_as_it_is_now() {
        let mut map = zoned_map(&shipped());
        map.world.put_cell(1, 0, 0, &[3; 512]).unwrap();
        map.world.rebuild();
        map.world.set(9, 7, 0, 0, 0).unwrap();
        map.world.commit(1);
        let now = grid_bytes(&map.world);
        let mut scorch = crate::world::scorch::Scorch::new(8, 8);
        scorch.burn(Vec2::new(4.0, 4.0), 2.0);
        let _ = scorch.take_rows();
        let burnt = scorch.cells.clone();
        assert!(burnt.iter().any(|&c| c > 0));
        let uploads = UploadQueue::default();
        {
            let mut u = uploads.lock();
            let id = AssetId::<Image>::default();
            u.textures = Some(VoxelTextures { grid: id, atlas: id, atlas_bricks: UVec3::new(2, 2, 16) });
            u.layers.push_back((0, vec![1]));
            u.scorch_rows.push_back((3, vec![1]));
            u.resend = true;
        }
        let mut world = World::new();
        world.insert_resource(map);
        world.insert_resource(scorch);
        world.insert_resource(uploads.clone());
        world.insert_resource(super::super::fog_view::HeldCells { cells: [1].into_iter().collect() });
        let run = world.register_system(resend_after_loss);
        world.run_system(run).unwrap();
        {
            let mut u = uploads.lock();
            assert!(!u.resend && u.layers.is_empty(), "asked once, and nothing left of the old card's");
            assert_eq!(u.grid_all.take(), Some(now));
            assert_eq!(u.fill, 0..1, "every brick again");
            assert_eq!(u.scorch_rows.drain(..).collect::<Vec<_>>(), [(0, burnt)]);
        }
        assert!(world.resource::<super::super::fog_view::HeldCells>().cells.is_empty(), "nothing held: the old look is gone");
        world.run_system(run).unwrap();
        assert!(uploads.lock().grid_all.is_none(), "not a second time");
    }

    #[test]
    fn atlas_slots_are_unique_and_in_range() {
        let ad = UVec3::new(64, 64, 16);
        let mut seen = std::collections::HashSet::new();
        for b in (0..65_536u32).step_by(97) {
            let s = atlas_slot(b, ad);
            assert!(s.x < ad.x && s.y < ad.y && s.z < ad.z);
            assert!(seen.insert(s));
        }
        assert_eq!(atlas_slot(65_535, ad), UVec3::new(63, 63, 15));
    }

    #[test]
    fn the_atlas_holds_every_brick_at_its_slot() {
        let mut w = VoxelWorld::new([16, 8, 8], 4).unwrap();
        let mut m = [0u8; 512];
        m[3 + 8 * (4 + 8 * 5)] = 9;
        w.put_cell(1, 0, 0, &m).unwrap();
        let ad = UVec3::new(2, 2, 1);
        let bytes = atlas_bytes(&w, ad);
        let (tw, th) = (16, 16);
        // brick 0 sits in slot (0, 0, 0): voxel (3, 4, 5) at texel (3, 4, 5)
        assert_eq!(bytes[2 * (3 + tw * (4 + th * 5))], 9);
        assert_eq!(bytes.iter().filter(|&&v| v != 0).count(), 1);
    }

    #[test]
    fn the_atlas_layers_in_order_are_the_whole_atlas() {
        // some 33 bricks in an atlas of 4 × 4 bricks a layer: three layers or so, the last part empty
        let mut w = VoxelWorld::new([64, 32, 64], 1 << 14).unwrap();
        w.fill_box([0, 0, 0], [32, 9, 64], 3).unwrap();
        w.set(5, 20, 7, 9, 0).unwrap();
        w.rebuild();
        let ad = UVec3::new(4, 4, (w.brick_slots() as u32).div_ceil(16));
        let layers = (w.brick_slots() as u32).div_ceil(ad.x * ad.y);
        assert!(layers > 1, "more than one layer: {layers}");
        let mut all: Vec<u8> = (0..layers).flat_map(|l| atlas_layer_bytes(&w, ad, l)).collect();
        let whole = atlas_bytes(&w, ad);
        all.resize(whole.len(), 0);
        assert_eq!(all, whole);
    }

    #[test]
    fn the_grid_goes_up_as_it_is() {
        let w = VoxelWorld::new([16, 8, 8], 1).unwrap();
        let g = grid_bytes(&w);
        assert_eq!(g.len(), 8);
        assert_eq!(u32::from_le_bytes(g[0..4].try_into().unwrap()), w.grid()[0]);
    }

    #[test]
    fn the_atlas_has_room_for_the_capacity() {
        let ad = atlas_dims([64, 64], 65_536);
        assert_eq!(ad, UVec3::new(64, 64, 16));
        assert!(atlas_dims([64, 64], 65_537).z == 17);
    }

    #[test]
    fn a_large_atlas_widens_so_no_side_passes_2048_texels() {
        // under 262 144 bricks: as before
        for cap in [1, 65_536, 200_000, 262_144] {
            assert_eq!(atlas_dims([64, 64], cap), UVec3::new(64, 64, cap.div_ceil(4096)), "{cap}");
        }
        // a 1 km map's 2 M bricks, and the 2 GiB cap: every side within 2048 texels, room for every brick
        for cap in [1_666_744, 2_083_430, 2_097_152, 16_777_216] {
            let ad = atlas_dims([64, 64], cap);
            assert!(ad.max_element() * B as u32 <= 2048, "{cap}: {ad}");
            assert!(ad.x * ad.y * ad.z >= cap, "{cap}: {ad}");
        }
    }

    #[test]
    fn srgb_round_numbers() {
        assert_eq!(linear_rgb(0x000000), Vec3::ZERO);
        assert!((linear_rgb(0x808080).x - 0.2158).abs() < 1e-3);
    }
}
