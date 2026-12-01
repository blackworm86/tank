//! The voxel renderer (the voxel spike's DESIGN.md section 3, ADR-0001 Decision 4): the brickmap goes to the GPU as
//! two 3D textures with the same bytes as in memory, the grid (R32Uint, one texel a cell) and the brick atlas (Rg8Uint,
//! a brick = an 8³ region), and the world is drawn as one box with [`VoxelMaterial`]. Its fragment shader
//! (assets/shaders/voxel_env_world.wgsl) marches a ray from the camera through the grid and the bricks, shades the hit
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
        brickmap::{B, Cell, VoxelWorld},
    },
};

/// The shader, under assets/. A file of the code, not a tuning value.
pub const VOXEL_SHADER: &str = "shaders/voxel_env_world.wgsl";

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
    /// How much each voxel's shade differs from its neighbour's (0 = flat).
    pub voxel_variation: f32,
    /// Sun shadows by a second ray.
    pub shadows: bool,
    /// Fog: where it starts, metres from the camera.
    pub fog_start_m: f32,
    /// Fog: where it is full.
    pub fog_end_m: f32,
    /// Fog colour, sRGB 0xRRGGBB.
    pub fog_color: u32,
    /// Sky (clear) colour, sRGB 0xRRGGBB.
    pub sky_color: u32,
    /// The water's surface keeps at least this share of its own colour.
    pub water_clear: f32,
    /// How fast depth hides the bottom under the water, per metre.
    pub water_absorb_m: f32,
    /// Most changed bricks written to the GPU a frame; the rest wait for the next (DESIGN.md section 7 of the spike).
    pub max_bricks_per_frame: usize,
}

/// The shader's uniform block. Field order and types match `VoxelParams` in voxel_env_world.wgsl.
#[derive(ShaderType, Clone, Debug)]
pub struct VoxelParams {
    /// World size in voxels (xyz), brick side (w).
    pub dims: UVec4,
    /// Grid size in cells (xyz), most cell steps of a ray (w).
    pub cdims: UVec4,
    /// Atlas size in bricks (xyz).
    pub atlas: UVec4,
    /// Voxel side in metres (x), ambient (y), per-voxel variation (z), shadows on 1 / off 0 (w).
    pub scale: Vec4,
    /// Direction towards the sun (xyz).
    pub sun: Vec4,
    /// Fog colour, linear (rgb); fog start in voxels (w).
    pub fog: Vec4,
    /// Fog end in voxels (x).
    pub fog_end: Vec4,
    /// Water material id (x, 0 = none), clearest share (y), absorption a voxel of depth (z).
    pub water: Vec4,
    /// Linear colour per material id.
    pub palette: [Vec4; 256],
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

/// Atlas size in bricks for a capacity: x and y from `[render]`, z enough for every brick.
pub fn atlas_dims(xy: [u32; 2], capacity: u32) -> UVec3 {
    UVec3::new(xy[0], xy[1], capacity.div_ceil(xy[0] * xy[1]).max(1))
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

/// The shader's values for a map.
pub fn voxel_params(map: &VoxelMap, cfg: &RenderCfg, ad: UVec3) -> VoxelParams {
    let [x, y, z] = map.world.dims().map(|d| d as u32);
    let [cx, cy, cz] = map.world.cdims().map(|d| d as u32);
    let vm = map.voxel_m;
    let colors = map.materials.colors();
    let mut palette = [Vec4::ZERO; 256];
    for (p, &c) in palette.iter_mut().zip(&colors) {
        *p = linear_rgb(c).extend(1.0);
    }
    VoxelParams {
        dims: UVec4::new(x, y, z, B as u32),
        cdims: UVec4::new(cx, cy, cz, cfg.max_cell_steps),
        atlas: ad.extend(0),
        scale: Vec4::new(vm, cfg.ambient, cfg.voxel_variation, if cfg.shadows { 1.0 } else { 0.0 }),
        sun: Vec3::from(cfg.sun_dir).normalize().extend(0.0),
        fog: linear_rgb(cfg.fog_color).extend(cfg.fog_start_m / vm),
        fog_end: Vec4::new(cfg.fog_end_m / vm, 0.0, 0.0, 0.0),
        water: Vec4::new(f32::from(map.ids.water), cfg.water_clear, cfg.water_absorb_m * vm, 0.0),
        palette,
    }
}

fn texture_3d(size: UVec3, data: Vec<u8>, format: TextureFormat) -> Image {
    Image::new(
        Extent3d { width: size.x, height: size.y, depth_or_array_layers: size.z },
        TextureDimension::D3,
        data,
        format,
        RenderAssetUsages::RENDER_WORLD,
    )
}

/// Startup, after the map: the textures, the world's box, the camera on its rig and the sun for Bevy's meshes.
pub fn spawn_world_view(
    mut commands: Commands,
    cfg: Res<GameConfig>,
    map: Res<VoxelMap>,
    mut images: ResMut<Assets<Image>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<VoxelMaterial>>,
    uploads: Res<UploadQueue>,
) {
    let r = &cfg.render;
    let ad = atlas_dims(r.atlas_bricks_xy, map.world.capacity());
    let cd = UVec3::from_array(map.world.cdims().map(|d| d as u32));
    let grid = images.add(texture_3d(cd, grid_bytes(&map.world), TextureFormat::R32Uint));
    let atlas = images.add(texture_3d(ad * B as u32, atlas_bytes(&map.world, ad), TextureFormat::Rg8Uint));
    {
        let mut u = uploads.lock();
        u.textures = Some(VoxelTextures { grid: grid.id(), atlas: atlas.id(), atlas_bricks: ad });
        u.max_bricks_per_frame = r.max_bricks_per_frame;
    }
    let material = materials.add(VoxelMaterial { grid, atlas, params: voxel_params(&map, r, ad) });
    let size = Vec3::from_array(map.world.dims().map(|d| d as f32)) * map.voxel_m;
    commands.spawn((
        Mesh3d(meshes.add(Cuboid::from_size(size))),
        MeshMaterial3d(material),
        Transform::from_translation(size * 0.5),
        NotShadowCaster,
        NotShadowReceiver,
    ));
    commands.insert_resource(ClearColor(Color::LinearRgba(LinearRgba::from_vec3(linear_rgb(r.sky_color)))));
    let mut rig = RtsCamera::start(&cfg.camera, map.side_m());
    rig.focus_y = map.height_at(rig.focus.x, rig.focus.y);
    let at = rig_transform(&cfg.camera, &rig);
    commands.spawn((
        Camera3d::default(),
        Projection::Perspective(PerspectiveProjection { fov: cfg.camera.fov_deg.to_radians(), ..default() }),
        // The voxel pass writes depth per pixel: one sample a pixel.
        Msaa::Off,
        at,
        rig,
    ));
    let sun = Vec3::from(r.sun_dir).normalize();
    commands.spawn((DirectionalLight::default(), Transform::default().looking_to(-sun, Vec3::Y)));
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
    /// The textures, once the world's view is spawned.
    pub textures: Option<VoxelTextures>,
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

/// Main world, every frame: the cells the world changed go to the queue.
pub fn queue_voxel_uploads(mut map: ResMut<VoxelMap>, uploads: Res<UploadQueue>) {
    let changed = map.world.take_changed();
    if changed.is_empty() {
        return;
    }
    let mut u = uploads.lock();
    let Some(t) = u.textures else { return };
    let items = cell_uploads(&map.world, &changed, t.atlas_bricks);
    u.items.extend(items);
}

/// Render world (`RenderSystems::PrepareResources`): writes the queued cells into the two textures, each brick before
/// its grid texel, so the grid never points at a brick the atlas does not hold yet.
pub fn upload_voxels(uploads: Res<UploadQueue>, images: Res<RenderAssets<GpuImage>>, queue: Res<RenderQueue>) {
    let mut u = uploads.lock();
    if u.items.is_empty() {
        return;
    }
    let Some(t) = u.textures else { return };
    let (Some(grid), Some(atlas)) = (images.get(t.grid), images.get(t.atlas)) else { return };
    let t0 = std::time::Instant::now();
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
    fn srgb_round_numbers() {
        assert_eq!(linear_rgb(0x000000), Vec3::ZERO);
        assert!((linear_rgb(0x808080).x - 0.2158).abs() < 1e-3);
    }
}
