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
    /// S3.6: water as voxels drawn see-through (no water plane); the clearest the surface gets (share of the water's
    /// own colour) and how fast depth hides the bottom (per metre).
    #[serde(default)]
    pub water_voxels: bool,
    #[serde(default)]
    pub water_clear: f32,
    #[serde(default)]
    pub water_absorb_m: f32,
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
    /// S3.6: water material id (x, 0 = none), clearest share (y), absorption a voxel of depth (z).
    pub water: Vec4,
    /// S3.6 smoke: on 1 / off 0 (x), cell side in voxels (y), extinction a voxel per unit of density (z), step along
    /// the ray in voxels (w).
    pub smoke: Vec4,
    /// The box with smoke in it, in voxels (xyz), and the most steps (w, in smoke_lo).
    pub smoke_lo: Vec4,
    pub smoke_hi: Vec4,
    /// The whole smoke volume in voxels (xyz), for the texture coordinates.
    pub smoke_size: Vec4,
    /// Smoke colour (linear rgb).
    pub smoke_col: Vec4,
    /// Sky colour (linear rgb): what smoke over the sky is blended with.
    pub sky: Vec4,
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
    /// S3.6: smoke density, R8Unorm, one texel per smoke cell, sampled with linear filtering.
    #[texture(3, dimension = "3d")]
    #[sampler(4)]
    pub smoke: Handle<Image>,
}

/// The smoke volume's texture (1 texel when there is no smoke).
pub fn smoke_image(dims: UVec3) -> Image {
    let mut img = Image::new(
        Extent3d { width: dims.x, height: dims.y, depth_or_array_layers: dims.z },
        TextureDimension::D3,
        vec![0u8; (dims.x * dims.y * dims.z) as usize],
        TextureFormat::R8Unorm,
        RenderAssetUsages::RENDER_WORLD,
    );
    img.sampler = bevy::image::ImageSampler::linear();
    img
}

/// Sets the smoke fields of the uniform block: off when there is no smoke box.
pub fn set_smoke_params(p: &mut VoxelParams, cfg: &crate::smoke::SmokeCfg, s: &crate::smoke::Smoke, voxel_m: f32) {
    let cv = s.cell_m / voxel_m;
    p.smoke = Vec4::new(if s.bx.is_some() { 1.0 } else { 0.0 }, cv, 3.0 * voxel_m / cfg.draw_opaque, cfg.draw_step * cv);
    let (lo, hi) = s.bx.unwrap_or((IVec3::ZERO, IVec3::ZERO));
    p.smoke_lo = (lo.as_vec3() * cv).extend(cfg.draw_steps as f32);
    p.smoke_hi = ((hi + IVec3::ONE).as_vec3() * cv).extend(0.0);
    p.smoke_size = (s.dims.as_vec3() * cv).extend(0.0);
    p.smoke_col = linear_rgb(cfg.color).extend(1.0);
}

// ---- S4.4: the pieces (DESIGN.md section 4) ---------------------------------------------------------------------------

/// The material of every piece: the world's grid, atlas and parameters (a piece takes the world's shadow), the pieces'
/// own atlas (Rg8Uint 256^3, material and damage as in the world's bricks) and a table with one row of 5 texels a slot
/// (Rgba32Float): the three rows of the piece's local-from-world map (metres to voxels of its volume), the slot's
/// corner in the atlas and the volume's size. Its fragment shader is `fragment_piece` in the same file as the world's.
#[derive(Asset, TypePath, AsBindGroup, Clone)]
pub struct PieceMaterial {
    #[texture(0, sample_type = "u_int", dimension = "3d")]
    pub grid: Handle<Image>,
    #[texture(1, sample_type = "u_int", dimension = "3d")]
    pub atlas: Handle<Image>,
    #[uniform(2)]
    pub params: VoxelParams,
    #[texture(3, dimension = "3d")]
    #[sampler(4)]
    pub smoke: Handle<Image>,
    #[texture(5, sample_type = "u_int", dimension = "3d")]
    pub piece_atlas: Handle<Image>,
    #[texture(6, sample_type = "float", filterable = false)]
    pub piece_table: Handle<Image>,
}

impl Material for PieceMaterial {
    fn fragment_shader() -> ShaderRef {
        ShaderRef::Path(SHADER_PATH.get().cloned().unwrap_or_else(|| "shaders/voxel.wgsl".into()).into())
    }

    /// Front faces (the default culling), and the piece's entry point.
    fn specialize(
        _pipeline: &MaterialPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _layout: &MeshVertexBufferLayoutRef,
        _key: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        if let Some(f) = descriptor.fragment.as_mut() {
            f.entry_point = Some("fragment_piece".into());
        }
        Ok(())
    }
}

/// Side of the pieces' atlas in texels, and the slots: 16 of 64^3 (z 0-64), 256 of 32^3 (z 64-192), 1024 of 16^3
/// (z 192-256), DESIGN.md section 4.
pub const PIECE_ATLAS: u32 = 256;
pub const PIECE_SLOTS: u32 = 16 + 256 + 1024;
/// Texels a row of the piece table.
pub const PIECE_ROW: u32 = 5;

/// Slot id -> (corner in texels, side).
pub fn piece_slot(id: u32) -> (UVec3, u32) {
    if id < 16 {
        (UVec3::new(id % 4, id / 4, 0) * 64, 64)
    } else if id < 272 {
        let i = id - 16;
        (UVec3::new(i % 8, (i / 8) % 8, i / 64) * 32 + UVec3::new(0, 0, 64), 32)
    } else {
        let i = id - 272;
        (UVec3::new(i % 16, (i / 16) % 16, i / 256) * 16 + UVec3::new(0, 0, 192), 16)
    }
}

/// The free slots of each size.
pub struct PieceAtlas {
    free: [Vec<u32>; 3],
}

impl Default for PieceAtlas {
    fn default() -> Self {
        Self { free: [(0..16).rev().collect(), (16..272).rev().collect(), (272..PIECE_SLOTS).rev().collect()] }
    }
}

impl PieceAtlas {
    /// The smallest free slot that holds a volume of `side` voxels at most on each axis (a bigger one when the small
    /// ones are taken); None when nothing fits.
    pub fn take(&mut self, side: u32) -> Option<u32> {
        let first = if side <= 16 { 2 } else if side <= 32 { 1 } else if side <= 64 { 0 } else { return None };
        (0..=first).rev().find_map(|k| self.free[k].pop())
    }
    pub fn give(&mut self, id: u32) {
        let k = if id < 16 { 0 } else if id < 272 { 1 } else { 2 };
        self.free[k].push(id);
    }
}

/// The pieces' atlas (zeros) and table (zeros) images.
pub fn piece_images() -> (Image, Image) {
    let n = PIECE_ATLAS;
    let atlas = Image::new(
        Extent3d { width: n, height: n, depth_or_array_layers: n },
        TextureDimension::D3,
        vec![0u8; (n * n * n * 2) as usize],
        TextureFormat::Rg8Uint,
        RenderAssetUsages::RENDER_WORLD,
    );
    let table = Image::new(
        Extent3d { width: PIECE_ROW, height: PIECE_SLOTS, depth_or_array_layers: 1 },
        TextureDimension::D2,
        vec![0u8; (PIECE_ROW * PIECE_SLOTS * 16) as usize],
        TextureFormat::Rgba32Float,
        RenderAssetUsages::RENDER_WORLD,
    );
    (atlas, table)
}

/// Bytes of piece volumes written to the GPU a frame at most (S4-SOLVER.md section 6: 1 MiB).
pub const PIECE_BYTES_PER_FRAME: usize = 1 << 20;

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
        // S4.4: the file also holds the pieces' entry point.
        if let Some(f) = descriptor.fragment.as_mut() {
            f.entry_point = Some("fragment".into());
        }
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
        water: Vec4::new(
            if cfg.water_voxels { crate::materials::id::WATER as f32 } else { 0.0 },
            cfg.water_clear,
            cfg.water_absorb_m * voxel_m,
            0.0,
        ),
        smoke: Vec4::ZERO,
        smoke_lo: Vec4::ZERO,
        smoke_hi: Vec4::ZERO,
        smoke_size: Vec4::ONE,
        smoke_col: Vec4::ZERO,
        sky: linear_rgb(cfg.sky_color).extend(1.0),
        palette,
    };
    (grid, atlas, params, bytes + world.grid.len() * 4)
}

// ---- S3.1: changed cells and bricks to the GPU (DESIGN.md section 7) -------------------------------------------------

/// One changed grid cell: its new grid value and, when it is a brick, the brick's bytes and its atlas slot (texels).
pub struct CellUpload {
    pub cell: [u32; 3],
    pub value: u32,
    pub brick: Option<([u32; 3], Vec<u8>)>,
}

/// What the main world hands the render world, behind a lock both hold (one writer, one reader, short holds).
#[derive(Default)]
pub struct Uploads {
    pub items: std::collections::VecDeque<CellUpload>,
    /// The two textures, once `setup_voxel` has made them.
    pub ids: Option<(AssetId<Image>, AssetId<Image>)>,
    /// Render-thread time of the writes, per frame that wrote anything (ms), and bricks written in all.
    pub frame_ms: Vec<f64>,
    pub bricks_written: usize,
    /// S3.6: the smoke texture and the boxes waiting to be written (corner, size, one byte a cell), with the
    /// render-thread ms of each frame that wrote smoke.
    pub smoke_id: Option<AssetId<Image>>,
    pub smoke: Vec<(UVec3, UVec3, Vec<u8>)>,
    pub smoke_ms: Vec<f64>,
    /// S4.4: the pieces' atlas and table, the volumes waiting (corner in texels, size, bytes), this frame's table, and
    /// the render-thread ms of each frame that wrote pieces with the bytes it wrote.
    pub piece_ids: Option<(AssetId<Image>, AssetId<Image>)>,
    pub piece_vols: std::collections::VecDeque<(UVec3, UVec3, Vec<u8>)>,
    pub piece_table: Option<Vec<u8>>,
    pub piece_ms: Vec<(f64, usize)>,
}

#[derive(Resource, Clone, Default)]
pub struct UploadQueue(pub std::sync::Arc<std::sync::Mutex<Uploads>>);

/// Most bricks written per frame (DESIGN.md section 7); the rest wait for the next frame.
pub const MAX_BRICKS_PER_FRAME: usize = 256;

/// Drains the world's changed cells into the queue. Returns how many cells it queued.
pub fn queue_changed(world: &mut VoxelWorld, atlas: UVec3, q: &UploadQueue) -> usize {
    let changed = std::mem::take(&mut world.changed);
    let cd = world.cdims;
    let mut u = q.0.lock().unwrap();
    for &c in &changed {
        let c = c as usize;
        let v = world.grid[c];
        let cell = [(c % cd[0]) as u32, ((c / cd[0]) % cd[1]) as u32, (c / (cd[0] * cd[1])) as u32];
        let brick = match Cell::decode(v) {
            Cell::Brick(b) => Some(((atlas_slot(b, atlas) * B as u32).to_array(), world.brick(b).to_vec())),
            _ => None,
        };
        u.items.push_back(CellUpload { cell, value: v, brick });
    }
    changed.len()
}

/// Render world, `RenderSystems::PrepareResources`: writes the queued cells and bricks into the two textures.
pub fn upload_voxels(
    q: Res<UploadQueue>,
    images: Res<bevy::render::render_asset::RenderAssets<bevy::render::texture::GpuImage>>,
    queue: Res<bevy::render::renderer::RenderQueue>,
) {
    use bevy::render::render_resource::{Origin3d, TexelCopyBufferLayout, TexelCopyTextureInfo, TextureAspect};
    let t0 = std::time::Instant::now();
    let mut u = q.0.lock().unwrap();
    // S3.6: the smoke boxes, oldest first (each is the union of the smoke and the box sent before, so cells that
    // cleared go up as zero).
    if !u.smoke.is_empty()
        && let Some(sid) = u.smoke_id
        && let Some(tex) = images.get(sid)
    {
        for (lo, size, bytes) in std::mem::take(&mut u.smoke) {
            queue.write_texture(
                TexelCopyTextureInfo { texture: &tex.texture, mip_level: 0, origin: Origin3d { x: lo.x, y: lo.y, z: lo.z }, aspect: TextureAspect::All },
                &bytes,
                TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(size.x), rows_per_image: Some(size.y) },
                Extent3d { width: size.x, height: size.y, depth_or_array_layers: size.z },
            );
        }
        let ms = t0.elapsed().as_secs_f64() * 1000.0;
        u.smoke_ms.push(ms);
    }
    // S4.4: the pieces' volumes (1 MiB a frame at most; one larger than that goes alone) and the table.
    if let Some((pa, pt)) = u.piece_ids
        && let (Some(atlas), Some(table)) = (images.get(pa), images.get(pt))
        && (!u.piece_vols.is_empty() || u.piece_table.is_some())
    {
        let t0 = std::time::Instant::now();
        let mut bytes = 0;
        while let Some((_, _, b)) = u.piece_vols.front() {
            if bytes > 0 && bytes + b.len() > PIECE_BYTES_PER_FRAME {
                break;
            }
            let (lo, size, b) = u.piece_vols.pop_front().unwrap();
            queue.write_texture(
                TexelCopyTextureInfo { texture: &atlas.texture, mip_level: 0, origin: Origin3d { x: lo.x, y: lo.y, z: lo.z }, aspect: TextureAspect::All },
                &b,
                TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(2 * size.x), rows_per_image: Some(size.y) },
                Extent3d { width: size.x, height: size.y, depth_or_array_layers: size.z },
            );
            bytes += b.len();
        }
        if let Some(t) = u.piece_table.take() {
            queue.write_texture(
                TexelCopyTextureInfo { texture: &table.texture, mip_level: 0, origin: Origin3d::ZERO, aspect: TextureAspect::All },
                &t,
                TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(PIECE_ROW * 16), rows_per_image: Some(PIECE_SLOTS) },
                Extent3d { width: PIECE_ROW, height: PIECE_SLOTS, depth_or_array_layers: 1 },
            );
        }
        let ms = t0.elapsed().as_secs_f64() * 1000.0;
        u.piece_ms.push((ms, bytes));
    }
    if u.items.is_empty() {
        return;
    }
    let t0 = std::time::Instant::now();
    let Some((gid, aid)) = u.ids else { return };
    let (Some(grid), Some(atlas)) = (images.get(gid), images.get(aid)) else { return };
    let mut bricks = 0;
    while let Some(item) = u.items.front() {
        if item.brick.is_some() && bricks >= MAX_BRICKS_PER_FRAME {
            break;
        }
        let item = u.items.pop_front().unwrap();
        // The brick first, so the grid never points at a brick the atlas does not hold yet.
        if let Some((slot, bytes)) = &item.brick {
            queue.write_texture(
                TexelCopyTextureInfo {
                    texture: &atlas.texture,
                    mip_level: 0,
                    origin: Origin3d { x: slot[0], y: slot[1], z: slot[2] },
                    aspect: TextureAspect::All,
                },
                bytes,
                TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(2 * B as u32), rows_per_image: Some(B as u32) },
                Extent3d { width: B as u32, height: B as u32, depth_or_array_layers: B as u32 },
            );
            bricks += 1;
        }
        queue.write_texture(
            TexelCopyTextureInfo {
                texture: &grid.texture,
                mip_level: 0,
                origin: Origin3d { x: item.cell[0], y: item.cell[1], z: item.cell[2] },
                aspect: TextureAspect::All,
            },
            &item.value.to_le_bytes(),
            TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(4), rows_per_image: Some(1) },
            Extent3d { width: 1, height: 1, depth_or_array_layers: 1 },
        );
    }
    u.bricks_written += bricks;
    let ms = t0.elapsed().as_secs_f64() * 1000.0;
    u.frame_ms.push(ms);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn changed_cells_are_queued_with_their_bricks() {
        let mut w = VoxelWorld::new([32, 32, 32], 64, 64);
        w.rebuild();
        w.changed.clear();
        w.set(3, 4, 5, 7, 9);
        w.commit();
        let q = UploadQueue::default();
        let ad = UVec3::new(4, 4, 4);
        // S4.5: the cell, then the empty cells round it whose skip distance it lowered (63 in this 4^3-cell world).
        assert_eq!(queue_changed(&mut w, ad, &q), 64);
        let u = q.0.lock().unwrap();
        assert!(u.items.iter().skip(1).all(|i| i.brick.is_none()), "the neighbours are cells only");
        let item = &u.items[0];
        assert_eq!(item.cell, [0, 0, 0]);
        let (slot, bytes) = item.brick.as_ref().expect("a brick");
        assert_eq!(*slot, [0, 0, 0], "first brick, first slot");
        assert_eq!((bytes[2 * (3 + 8 * (4 + 8 * 5))], bytes[2 * (3 + 8 * (4 + 8 * 5)) + 1]), (7, 9));
        assert!(w.changed.is_empty(), "drained");
    }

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
    fn piece_slots_tile_the_atlas_without_overlap() {
        let mut seen = std::collections::HashSet::new();
        for id in 0..PIECE_SLOTS {
            let (lo, side) = piece_slot(id);
            assert!(lo.max_element() + side <= PIECE_ATLAS, "slot {id} fits");
            assert_eq!(lo % side, UVec3::ZERO, "slot {id} is aligned to its size");
            // Mark its 16^3 sub-blocks: none may be taken twice.
            for z in (0..side).step_by(16) {
                for y in (0..side).step_by(16) {
                    for x in (0..side).step_by(16) {
                        assert!(seen.insert(lo + UVec3::new(x, y, z)), "slot {id} overlaps another");
                    }
                }
            }
        }
        assert_eq!(seen.len() as u32, (PIECE_ATLAS / 16).pow(3), "the slots fill the atlas");
        let mut a = PieceAtlas::default();
        assert_eq!(piece_slot(a.take(10).unwrap()).1, 16);
        assert_eq!(piece_slot(a.take(20).unwrap()).1, 32);
        assert_eq!(piece_slot(a.take(64).unwrap()).1, 64);
        assert!(a.take(65).is_none());
    }

    #[test]
    fn srgb_round_numbers() {
        assert_eq!(srgb_to_linear(0), 0.0);
        assert!((srgb_to_linear(255) - 1.0).abs() < 1e-6);
        assert!((srgb_to_linear(128) - 0.2158).abs() < 1e-3);
    }
}
