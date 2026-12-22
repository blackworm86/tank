//! Sparks, flashes, dust and spray on screen (P6, visual parity V4b; js/particles.js @35266ce draws them as soft sprites
//! in two layers; fire and smoke are volumes now, presentation/plumes.rs). Each frame the sprites of `systems::fx`
//! become two meshes of squares
//! facing the camera, each turned by its spin: the smoke laid over what is behind it, far to near, lit as a volume (a
//! lumpy ball whose normal comes from its round shape and the bumps of its picture, the light from above and the side,
//! a fire under it glowing orange on its belly); the flames premultiplied, adding their light and dimming what is
//! behind them a little (`fx_fire_occlude`) so they still read on pale sand. Both thin into the fog. The two pictures
//! are the JS's: a soft glow for the flames, 26 soft blobs for a puff.

use bevy::{
    asset::RenderAssetUsages,
    camera::visibility::NoFrustumCulling,
    image::Image,
    light::{NotShadowCaster, NotShadowReceiver},
    mesh::{Indices, MeshVertexBufferLayoutRef, PrimitiveTopology},
    pbr::{DistanceFog, FogFalloff, MaterialPipeline, MaterialPipelineKey},
    prelude::*,
    render::render_resource::{
        AsBindGroup, Extent3d, RenderPipelineDescriptor, ShaderType, SpecializedMeshPipelineError, TextureDimension, TextureFormat,
    },
    shader::ShaderRef,
};

use crate::{
    config::GameConfig,
    presentation::camera::RtsCamera,
    systems::fx::{Fx, Sprite},
};

/// The sprites' shader.
const SPRITE_SHADER: &str = "embedded://rustline/shaders/spatial_fx_sprite.wesl";
/// js/particles.js pfxTexture: the pictures are 128 pixels a side.
const PICTURE_PX: u32 = 128;
/// js/particles.js pfxTexture(true): the puff's blobs.
const PUFF_BLOBS: usize = 26;
/// The canvas generator's seed, multiplier and modulus (a fixed pattern, not the game's rng).
const PUFF_SEED: u64 = 7;
/// See `PUFF_SEED`.
const LCG_MUL: u64 = 16_807;
/// See `PUFF_SEED`.
const LCG_MOD: u64 = 2_147_483_647;
/// The glow's gradient stops (offset, alpha).
const GLOW_STOPS: [(f32, f32); 4] = [(0.0, 1.0), (0.25, 0.75), (0.55, 0.22), (1.0, 0.0)];
/// A blob's gradient stops (offset, alpha).
const BLOB_STOPS: [(f32, f32); 3] = [(0.0, 0.5), (0.55, 0.24), (1.0, 0.0)];
/// With the pixel filter on, the least a spark or a flash measures across, in blocks.
const MIN_BLOCKS: f32 = 1.5;
/// Where the fog's start and end go when the camera has none: far beyond any map.
const NO_FOG: (f32, f32) = (1.0e5, 2.0e5);

/// The sprite shader's values (SpriteParams in spatial_fx_sprite.wesl, same order).
#[derive(Clone, Copy, Debug, Default, ShaderType)]
pub struct SpriteParams {
    /// The fog's colour, linear.
    pub fog_color: Vec3,
    /// The fog's start, metres.
    pub fog_near: f32,
    /// The fog's end, metres.
    pub fog_far: f32,
    /// 1: smoke, lit as a volume and laid over; 0: flames, premultiplied.
    pub lit: f32,
    /// How much a flame dims what is behind it.
    pub occ: f32,
    /// The pixel filter's block side, pixels, or 0 with it off (pixel_units.rs): the sprites go in its blocks.
    pub block: f32,
    /// Its grid's shift, pixels (pixel_units.rs grid_offset): the sprites' blocks are the units' blocks.
    pub shift: Vec2,
}

/// A layer's material: its picture and its values.
#[derive(Asset, TypePath, AsBindGroup, Clone)]
pub struct SpriteMaterial {
    /// The values.
    #[uniform(0)]
    pub p: SpriteParams,
    /// The picture (only its alpha counts).
    #[texture(1)]
    #[sampler(2)]
    pub map: Handle<Image>,
}

impl Material for SpriteMaterial {
    fn fragment_shader() -> ShaderRef {
        ShaderRef::Path(SPRITE_SHADER.into())
    }

    /// Smoke: plain alpha over what is behind; flames: premultiplied (js/particles.js: One, OneMinusSrcAlpha).
    fn alpha_mode(&self) -> AlphaMode {
        if self.p.lit > 0.5 { AlphaMode::Blend } else { AlphaMode::Premultiplied }
    }

    /// Both faces: the squares are turned to the camera on the CPU.
    fn specialize(
        _pipeline: &MaterialPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _layout: &MeshVertexBufferLayoutRef,
        _key: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        descriptor.primitive.cull_mode = None;
        Ok(())
    }
}

/// Marks the two meshes of the effects.
#[derive(Component)]
pub struct FxLayer;

/// The two layers: their meshes, kept to be replaced each frame, and their materials.
#[derive(Default)]
pub struct FxMeshes {
    smoke: Option<(Handle<Mesh>, Handle<SpriteMaterial>)>,
    fire: Option<(Handle<Mesh>, Handle<SpriteMaterial>)>,
}

/// A white picture `n` pixels a side whose alpha is `alpha(x, y)` (pixel centres, 0 to n, y down as on a canvas).
fn picture(n: u32, alpha: impl Fn(f32, f32) -> f32) -> Image {
    let mut data = Vec::with_capacity((n * n * 4) as usize);
    for y in 0..n {
        for x in 0..n {
            let a = alpha(x as f32 + 0.5, y as f32 + 0.5).clamp(0.0, 1.0);
            data.extend_from_slice(&[255, 255, 255, (a * 255.0).round() as u8]);
        }
    }
    Image::new(
        Extent3d { width: n, height: n, depth_or_array_layers: 1 },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8Unorm,
        RenderAssetUsages::RENDER_WORLD,
    )
}

/// A canvas radial gradient's alpha at `d` of its radius, through its (offset, alpha) stops.
fn stops(d: f32, s: &[(f32, f32)]) -> f32 {
    for w in s.windows(2) {
        if d <= w[1].0 {
            let k = ((d - w[0].0) / (w[1].0 - w[0].0)).max(0.0);
            return w[0].1 + (w[1].1 - w[0].1) * k;
        }
    }
    s[s.len() - 1].1
}

/// js/particles.js pfxTexture(false): a soft round glow for flames.
fn glow_picture(n: u32) -> Image {
    let h = n as f32 / 2.0;
    picture(n, |x, y| stops(((x - h).powi(2) + (y - h).powi(2)).sqrt() / h, &GLOW_STOPS))
}

/// js/particles.js pfxTexture(true): a lumpy puff, 26 overlapping soft blobs in a fixed pattern, each laid over the
/// ones before it.
fn puff_picture(n: u32) -> Image {
    let nf = n as f32;
    let mut s = PUFF_SEED;
    let mut rnd = || {
        s = (s * LCG_MUL) % LCG_MOD;
        s as f32 / LCG_MOD as f32
    };
    let blobs: Vec<(f32, f32, f32)> = (0..PUFF_BLOBS)
        .map(|_| {
            #[allow(clippy::approx_constant)] // the JS's own 6.28, not TAU: the flames' phases stay the JS's
            let a = rnd() * 6.28;
            let d = rnd().sqrt() * nf * 0.24;
            let rr = nf * (0.1 + rnd() * 0.15);
            (nf / 2.0 + a.cos() * d, nf / 2.0 + a.sin() * d, rr)
        })
        .collect();
    picture(n, |x, y| {
        blobs.iter().fold(0.0, |acc, &(bx, by, rr)| {
            let a = stops(((x - bx).powi(2) + (y - by).powi(2)).sqrt() / rr, &BLOB_STOPS);
            a + acc * (1.0 - a)
        })
    })
}

/// A mesh of squares, one a sprite, facing the camera (its right and up) and turned by the sprite's spin. Per corner:
/// its uv, its place in the turned square (-0.5 to 0.5, x right, y up) as the second uv, the colour, and the spin and
/// the heat as the normal (cos, sin, heat: Bevy normalizes it on the way, the shader divides by the length of its xy).
/// With none, one square of no size and no colour (Bevy warns every frame about a mesh without vertices).
fn quads(sprites: &[Sprite], right: Vec3, up: Vec3) -> Mesh {
    let none = [Sprite { at: Vec3::ZERO, size: 0.0, rgba: [0.0; 4], add: false, rot: 0.0, heat: 0.0 }];
    let sprites = if sprites.is_empty() { &none[..] } else { sprites };
    let n = sprites.len();
    let mut pos = Vec::with_capacity(4 * n);
    let mut uv = Vec::with_capacity(4 * n);
    let mut loc = Vec::with_capacity(4 * n);
    let mut col = Vec::with_capacity(4 * n);
    let mut nrm = Vec::with_capacity(4 * n);
    let mut idx = Vec::with_capacity(6 * n);
    for (i, s) in sprites.iter().enumerate() {
        let (sn, cs) = s.rot.sin_cos();
        for (px, py) in [(-0.5f32, -0.5f32), (0.5, -0.5), (0.5, 0.5), (-0.5, 0.5)] {
            let r = Vec2::new(cs * px - sn * py, sn * px + cs * py);
            pos.push((s.at + (right * r.x + up * r.y) * s.size).to_array());
            uv.push([px + 0.5, 0.5 - py]);
            loc.push(r.to_array());
            col.push(s.rgba);
            nrm.push([cs, sn, s.heat]);
        }
        let b = (4 * i) as u32;
        idx.extend_from_slice(&[b, b + 1, b + 2, b, b + 2, b + 3]);
    }
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, loc)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, col)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, nrm)
        .with_inserted_indices(Indices::U32(idx))
}

/// Each frame: the puffs' sprites (sparks, flashes, dust, spray; fire and smoke are the plumes', plumes.rs) into the two meshes, the smoke far to near; the fog's values to both.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn draw_fx(
    mut commands: Commands,
    cfg: Res<GameConfig>,
    fx: Res<Fx>,
    cams: Query<(&GlobalTransform, Option<&DistanceFog>, &Camera, &Projection, Option<&super::pixel_units::PixelView>), With<RtsCamera>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<SpriteMaterial>>,
    mut images: ResMut<Assets<Image>>,
    mut layers: Local<FxMeshes>,
    mut buf: Local<Vec<Sprite>>,
    (ramps, map): (Option<Res<super::ramps::RampField>>, Option<Res<crate::world::VoxelMap>>),
) {
    let Ok((cam, fog, camera, proj, pixel)) = cams.single() else { return };
    if layers.smoke.is_none() {
        for lit in [true, false] {
            let map = images.add(if lit { puff_picture(PICTURE_PX) } else { glow_picture(PICTURE_PX) });
            let mesh = meshes.add(quads(&[], Vec3::X, Vec3::Y));
            let p = SpriteParams { lit: if lit { 1.0 } else { 0.0 }, occ: cfg.fx.fire_occlude, ..default() };
            let mat = materials.add(SpriteMaterial { p, map });
            commands.spawn((
                Mesh3d(mesh.clone()),
                MeshMaterial3d(mat.clone()),
                Transform::default(),
                NoFrustumCulling,
                NotShadowCaster,
                NotShadowReceiver,
                FxLayer,
            ));
            if lit {
                layers.smoke = Some((mesh, mat));
            } else {
                layers.fire = Some((mesh, mat));
            }
        }
    }
    buf.clear();
    fx.sprites(&cfg.fx, &mut buf);
    // on the drawn ground, not the column's top (src/presentation/ramps.rs)
    if let (Some(f), Some(map)) = (ramps.as_deref(), map.as_deref())
        && f.on()
    {
        for s in buf.iter_mut() {
            s.at.y -= f.sit_m(s.at, crate::systems::infantry::ground_y(map, Vec2::new(s.at.x, s.at.z)));
        }
    }
    let eye = cam.translation();
    // with the pixel filter on, a spark or a flash is never smaller than a block and a half, or it would fall between
    // the blocks' middles and vanish
    let block = pixel.and_then(|v| v.blocks()).unwrap_or(0.0);
    if block > 1.5 {
        let fov = match proj {
            Projection::Perspective(p) => p.fov,
            _ => 1.0,
        };
        let h = camera.physical_viewport_size().map_or(1080.0, |s| s.y as f32).max(1.0);
        let per_m = block * 2.0 * (fov * 0.5).tan() / h * MIN_BLOCKS;
        for s in buf.iter_mut().filter(|s| s.add) {
            s.size = s.size.max(s.at.distance(eye) * per_m);
        }
    }
    let (right, up) = (cam.right().as_vec3(), cam.up().as_vec3());
    let (mut smoke, fire): (Vec<Sprite>, Vec<Sprite>) = buf.iter().partition(|s| !s.add);
    smoke.sort_by(|a, b| b.at.distance_squared(eye).total_cmp(&a.at.distance_squared(eye)));
    let (fog_color, (near, far)) = match fog {
        Some(f) => {
            let c = f.color.to_linear();
            let span = match f.falloff {
                FogFalloff::Linear { start, end } => (start, end),
                _ => NO_FOG,
            };
            (Vec3::new(c.red, c.green, c.blue), span)
        }
        None => (Vec3::ZERO, NO_FOG),
    };
    for (layer, list) in [(&layers.smoke, &smoke), (&layers.fire, &fire)] {
        let Some((mesh, mat)) = layer else { continue };
        let _ = meshes.insert(mesh, quads(list, right, up));
        if let Some(mut m) = materials.get_mut(mat) {
            m.p.fog_color = fog_color;
            m.p.fog_near = near;
            m.p.fog_far = far;
            m.p.occ = cfg.fx.fire_occlude;
            m.p.block = block;
            m.p.shift = pixel.map_or(Vec2::ZERO, |v| v.shift());
        }
    }
}

/// The sprites' material.
pub struct FxViewPlugin;

impl Plugin for FxViewPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(MaterialPlugin::<SpriteMaterial>::default());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::mesh::VertexAttributeValues;

    #[test]
    fn the_puff_is_thick_in_its_heart_and_clear_at_its_corners() {
        let img = puff_picture(PICTURE_PX);
        let data = img.data.as_ref().expect("pixels");
        let a = |x: u32, y: u32| data[((y * PICTURE_PX + x) * 4 + 3) as usize];
        let mid = PICTURE_PX / 2;
        assert!(a(mid, mid) > 100, "the heart: {}", a(mid, mid));
        assert_eq!(a(0, 0), 0, "the corner is clear");
    }

    #[test]
    fn the_glow_is_full_at_its_centre_and_gone_at_its_rim() {
        assert_eq!(stops(0.0, &GLOW_STOPS), 1.0);
        assert!((stops(0.4, &GLOW_STOPS) - (0.75 + (0.22 - 0.75) * 0.5)).abs() < 1e-6);
        assert_eq!(stops(1.2, &GLOW_STOPS), 0.0);
    }

    #[test]
    fn a_spun_square_keeps_its_size_and_carries_its_spin_and_heat() {
        let s = Sprite { at: Vec3::ZERO, size: 2.0, rgba: [1.0; 4], add: false, rot: std::f32::consts::FRAC_PI_2, heat: 0.5 };
        let m = quads(&[s], Vec3::X, Vec3::Y);
        let Some(VertexAttributeValues::Float32x3(p)) = m.attribute(Mesh::ATTRIBUTE_POSITION) else { panic!("positions") };
        // A quarter turn: the bottom-left corner goes to the bottom-right.
        assert!((p[0][0] - 1.0).abs() < 1e-5 && (p[0][1] + 1.0).abs() < 1e-5, "{:?}", p[0]);
        let Some(VertexAttributeValues::Float32x3(n)) = m.attribute(Mesh::ATTRIBUTE_NORMAL) else { panic!("normals") };
        assert!((n[0][1] - 1.0).abs() < 1e-5 && n[0][2] == 0.5, "spin and heat ride the normal: {:?}", n[0]);
    }
}
