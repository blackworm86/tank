// PROTOTYPE - NOT FOR PRODUCTION
// S2.2, the first voxel pass (DESIGN.md section 3). The brickmap goes to the GPU as two 3D textures with the same
// bytes as in memory: the grid (R32Uint, one texel a cell) and the brick atlas (Rg8Uint, a brick = an 8^3 region).
// The world is drawn as one box mesh with VoxelMaterial: its fragment shader (assets/shaders/voxel.wgsl) marches a
// ray from the camera through the grid and the bricks and writes colour and depth, so Bevy meshes drawn in the same
// opaque pass are occluded by the voxels and occlude them.
//
// Departure from DESIGN.md section 3 ("a full-screen triangle in Core3dSystems::MainPass"): a box drawn with a
// Bevy material does the same thing (one fragment per covered pixel, depth written) with far less render-graph code.
// Pixels outside the box cost nothing. If S2.4 shows the material path costs more, the full-screen pass replaces it.

use bevy::{
    asset::RenderAssetUsages,
    mesh::MeshVertexBufferLayoutRef,
    pbr::{Material, MaterialPipeline, MaterialPipelineKey},
    prelude::*,
    render::render_resource::{
        AsBindGroup, Extent3d, Face, RenderPipelineDescriptor, ShaderType, SpecializedMeshPipelineError,
        TextureDimension, TextureFormat,
    },
    shader::ShaderRef,
};
use serde::Deserialize;

use crate::materials::MaterialTable;
use crate::voxel::{B, BRICK_BYTES, Cell, VoxelWorld};

/// Renderer parameters, from spike.toml `[render]`.
#[derive(Deserialize, Clone, Debug)]
pub struct RenderCfg {
    /// WGSL file under assets/.
    pub shader: String,
    /// Bricks per axis of the atlas along x and y; z follows from the brick capacity.
    pub atlas_bricks_xy: [u32; 2],
    /// Most grid cells a ray visits before it gives up (a miss).
    pub max_cell_steps: u32,
    /// Direction the sunlight comes from (towards the sun), normalised in the code.
    pub sun_dir: [f32; 3],
    /// Share of the light that reaches faces turned away from the sun.
    pub ambient: f32,
    /// How much each voxel's shade differs from the next (0 = flat).
    pub voxel_variation: f32,
    /// Sun shadows by a second ray (S2.3); off = the S2.2 pass.
    pub shadows: bool,
    /// Fog: distance in metres where it starts and where it is full, and its colour (sRGB).
    pub fog_start_m: f32,
    pub fog_end_m: f32,
    pub fog_color: u32,
    /// Clear colour (sky), sRGB.
    pub sky_color: u32,
}

/// The uniform block of the voxel shader. Field order and types must match `VoxelParams` in voxel.wgsl.
#[derive(ShaderType, Clone, Debug)]
pub struct VoxelParams {
    /// World size in voxels (xyz) and the brick side (w).
    pub dims: UVec4,
    /// Grid size in cells (xyz) and the most cell steps a ray takes (w).
    pub cdims: UVec4,
    /// Atlas size in bricks (xyz).
    pub atlas: UVec4,
    /// Voxel side in metres (x), ambient (y), per-voxel variation (z), shadows on 1 / off 0 (w).
    pub scale: Vec4,
    /// Sun direction (xyz, towards the sun).
    pub sun: Vec4,
    /// Fog colour, linear (rgb); fog start in voxels (w).
    pub fog: Vec4,
    /// Fog end in voxels (x).
    pub fog_end: Vec4,
    /// Linear colour per material id.
    pub palette: [Vec4; 256],
}

/// The material drawn on the world's box.
#[derive(Asset, TypePath, AsBindGroup, Clone)]
pub struct VoxelMaterial {
    #[texture(0, sample_type = "u_int", dimension = "3d")]
    pub grid: Handle<Image>,
    #[texture(1, sample_type = "u_int", dimension = "3d")]
    pub atlas: Handle<Image>,
    #[uniform(2)]
    pub params: VoxelParams,
}

static SHADER_PATH: std::sync::OnceLock<String> = std::sync::OnceLock::new();

/// Must be called once before `MaterialPlugin::<VoxelMaterial>` is added (the shader path is in spike.toml).
pub fn set_shader_path(path: &str) {
    let _ = SHADER_PATH.set(path.to_string());
}

impl Material for VoxelMaterial {
    fn fragment_shader() -> ShaderRef {
        ShaderRef::Path(SHADER_PATH.get().cloned().unwrap_or_else(|| "shaders/voxel.wgsl".into()).into())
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

fn srgb_to_linear(c: u8) -> f32 {
    let c = c as f32 / 255.0;
    if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
}

pub fn linear_rgb(hex: u32) -> Vec3 {
    Vec3::new(srgb_to_linear((hex >> 16) as u8), srgb_to_linear((hex >> 8) as u8), srgb_to_linear(hex as u8))
}

/// Where brick b sits in the atlas, in bricks.
pub fn atlas_slot(b: u32, atlas: UVec3) -> UVec3 {
    UVec3::new(b % atlas.x, (b / atlas.x) % atlas.y, b / (atlas.x * atlas.y))
}

/// Atlas size in bricks for a capacity: x and y from the config, z enough for every brick.
pub fn atlas_dims(cfg: &RenderCfg, capacity: u32) -> UVec3 {
    let (ax, ay) = (cfg.atlas_bricks_xy[0], cfg.atlas_bricks_xy[1]);
    UVec3::new(ax, ay, capacity.div_ceil(ax * ay))
}

/// Builds the two textures and the uniform block from the world. Returns (grid, atlas, params, texture bytes).
pub fn build_gpu_data(world: &VoxelWorld, mats: &MaterialTable, cfg: &RenderCfg, capacity: u32, voxel_m: f32) -> (Image, Image, VoxelParams, usize) {
    let cd = world.cdims;
    let mut grid_bytes = Vec::with_capacity(world.grid.len() * 4);
    for &v in &world.grid {
        grid_bytes.extend_from_slice(&v.to_le_bytes());
    }
    let grid = Image::new(
        Extent3d { width: cd[0] as u32, height: cd[1] as u32, depth_or_array_layers: cd[2] as u32 },
        TextureDimension::D3,
        grid_bytes,
        TextureFormat::R32Uint,
        RenderAssetUsages::RENDER_WORLD,
    );

    let ad = atlas_dims(cfg, capacity);
    let (tw, th, td) = (ad.x as usize * B, ad.y as usize * B, ad.z as usize * B);
    let mut atlas_bytes = vec![0u8; tw * th * td * 2];
    for &v in &world.grid {
        let Cell::Brick(b) = Cell::decode(v) else { continue };
        let slot = atlas_slot(b, ad);
        let src = world.brick(b);
        for lz in 0..B {
            for ly in 0..B {
                let (z, y) = (slot.z as usize * B + lz, slot.y as usize * B + ly);
                let dst = 2 * (slot.x as usize * B + tw * (y + th * z));
                let s = 2 * B * (ly + B * lz);
                atlas_bytes[dst..dst + 2 * B].copy_from_slice(&src[s..s + 2 * B]);
            }
        }
    }
    debug_assert_eq!(BRICK_BYTES, 2 * B * B * B);
    let bytes = atlas_bytes.len();
    let atlas = Image::new(
        Extent3d { width: tw as u32, height: th as u32, depth_or_array_layers: td as u32 },
        TextureDimension::D3,
        atlas_bytes,
        TextureFormat::Rg8Uint,
        RenderAssetUsages::RENDER_WORLD,
    );

    let mut palette = [Vec4::ZERO; 256];
    for (i, p) in palette.iter_mut().enumerate() {
        if let Some(m) = mats.get(i as u8) {
            *p = linear_rgb(m.color).extend(1.0);
        }
    }
    let sun = Vec3::from(cfg.sun_dir).normalize();
    let params = VoxelParams {
        dims: UVec4::new(world.dims[0] as u32, world.dims[1] as u32, world.dims[2] as u32, B as u32),
        cdims: UVec4::new(cd[0] as u32, cd[1] as u32, cd[2] as u32, cfg.max_cell_steps),
        atlas: ad.extend(0),
        scale: Vec4::new(voxel_m, cfg.ambient, cfg.voxel_variation, if cfg.shadows { 1.0 } else { 0.0 }),
        sun: sun.extend(0.0),
        fog: linear_rgb(cfg.fog_color).extend(cfg.fog_start_m / voxel_m),
        fog_end: Vec4::new(cfg.fog_end_m / voxel_m, 0.0, 0.0, 0.0),
        palette,
    };
    (grid, atlas, params, bytes + world.grid.len() * 4)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn atlas_slots_are_unique_and_in_range() {
        let ad = UVec3::new(64, 64, 32);
        let mut seen = std::collections::HashSet::new();
        for b in (0..131_072u32).step_by(97) {
            let s = atlas_slot(b, ad);
            assert!(s.x < ad.x && s.y < ad.y && s.z < ad.z);
            assert!(seen.insert(s));
        }
        assert_eq!(atlas_slot(131_071, ad), UVec3::new(63, 63, 31));
    }

    #[test]
    fn srgb_round_numbers() {
        assert_eq!(srgb_to_linear(0), 0.0);
        assert!((srgb_to_linear(255) - 1.0).abs() < 1e-6);
        assert!((srgb_to_linear(128) - 0.2158).abs() < 1e-3);
    }
}
