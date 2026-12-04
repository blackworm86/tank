//! Fire and smoke from the fluid simulations baked in Blender (visual parity V4b; js/fxfire.js @35266ce).
//!
//! The prototype's asset pipeline baked a Mantaflow fire per variant ('blaze', 'flame') into flipbook atlases
//! (assets/fx/*.webp, taken whole from the JS's assets/fx/fx.js): `a` the smoke lit from the right, top and front plus
//! its coverage, `b` lit from the left, bottom and back plus the fire's own light, `mv` the motion from each frame to
//! the next. Each frame the fires gather into flames ([`Fx::flip_flames`]); each flame is a quad upright on screen,
//! leaning with the wind, playing its atlas at `fx_flip_fps` from its own phase: two frames blended along their motion,
//! the smoke lit by the scene's sun from six sides, the fire `fx_fire_hdr` brighter than white so it blooms.

use bevy::{
    asset::RenderAssetUsages,
    camera::visibility::NoFrustumCulling,
    image::{ImageLoaderSettings, ImageSampler},
    light::{NotShadowCaster, NotShadowReceiver},
    mesh::{Indices, MeshVertexBufferLayoutRef, PrimitiveTopology},
    pbr::{DistanceFog, FogFalloff, MaterialPipeline, MaterialPipelineKey},
    prelude::*,
    render::render_resource::{AsBindGroup, RenderPipelineDescriptor, ShaderType, SpecializedMeshPipelineError},
    shader::ShaderRef,
};

use crate::{
    config::GameConfig,
    presentation::camera::RtsCamera,
    systems::{
        fire::Fires,
        fx::{Flip, FlipFlame, Fx},
    },
};

/// The flipbooks' shader.
const FLIP_SHADER: &str = "shaders/spatial_fx_flipbook.wesl";
/// js/fxfire.js fxfLayer: flames drawn at most per variant (the nearest kept).
const MAX_FLAMES: usize = 400;
/// js/fxfire.js: the smoke's own colour, and the light it takes where the sun does not reach.
const SMOKE_COLOR: Vec3 = Vec3::new(0.11, 0.1, 0.095);
/// See [`SMOKE_COLOR`].
const AMBIENT: Vec3 = Vec3::new(0.45, 0.43, 0.42);

/// One baked fire's atlases and their shape (assets/fx/fx.js `meta`, written by the prototype's fx_flow.py).
struct Atlas {
    kind: Flip,
    /// The atlases' path without the `_a.webp` / `_b.webp` / `_mv.webp` end.
    stem: &'static str,
    frames: f32,
    cols: f32,
    rows: f32,
    /// A frame's size, pixels.
    fw: f32,
    /// See `fw`.
    fh: f32,
    /// The motion vectors' scale, pixels.
    mv_scale: f32,
}

/// The two baked fires (assets/fx/fx.js meta @35266ce).
const ATLASES: [Atlas; 2] = [
    Atlas { kind: Flip::Blaze, stem: "fx/blaze", frames: 64.0, cols: 8.0, rows: 8.0, fw: 192.0, fh: 288.0, mv_scale: 6.993_346_7 },
    Atlas { kind: Flip::Flame, stem: "fx/flame", frames: 64.0, cols: 8.0, rows: 8.0, fw: 128.0, fh: 256.0, mv_scale: 8.543_852 },
];

/// The flipbook shader's values (FlipParams in spatial_fx_flipbook.wesl, same order).
#[derive(Clone, Copy, Debug, Default, ShaderType)]
pub struct FlipParams {
    /// The clock, seconds.
    pub time: f32,
    /// The atlas: frames, columns, rows.
    pub frames: f32,
    /// See `frames`.
    pub cols: f32,
    /// See `frames`.
    pub rows: f32,
    /// The motion vectors' scale, pixels.
    pub mvs: f32,
    /// Frames a second it plays at.
    pub fps: f32,
    /// How much brighter than white the fire burns.
    pub heat: f32,
    /// The fog's start and end, metres.
    pub fog_near: f32,
    /// See `fog_near`.
    pub fog_far: f32,
    /// A frame's size, pixels.
    pub fpx: Vec2,
    /// The sun's colour, linear.
    pub sun_c: Vec3,
    /// The light where the sun does not reach, linear.
    pub amb: Vec3,
    /// The smoke's colour, linear.
    pub smoke_c: Vec3,
}

/// A baked fire's material: its three atlases, read as data (not sRGB), and its values.
#[derive(Asset, TypePath, AsBindGroup, Clone)]
pub struct FlipMaterial {
    /// The values.
    #[uniform(0)]
    pub p: FlipParams,
    /// The smoke lit from the right, top, front, and its coverage.
    #[texture(1)]
    #[sampler(2)]
    pub a: Handle<Image>,
    /// The smoke lit from the left, bottom, back, and the fire's own light.
    #[texture(3)]
    pub b: Handle<Image>,
    /// The motion from each frame to the next.
    #[texture(4)]
    pub mv: Handle<Image>,
}

impl Material for FlipMaterial {
    fn fragment_shader() -> ShaderRef {
        ShaderRef::Path(FLIP_SHADER.into())
    }

    /// Premultiplied: the fire adds its light, the smoke covers what is behind it (js/fxfire.js: One, OneMinusSrcAlpha).
    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Premultiplied
    }

    /// Both faces: the quads are turned to the camera on the CPU.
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

/// A flame's quad: upright on screen and leaning `lean`, its foot at `f.at`. Its corners, with their uv (0 at the
/// foot), the flame's phase, fire and smoke as a colour, and the sun in the quad's own frame as a normal.
fn flame_quad(f: &FlipFlame, right: Vec3, up: Vec3, back: Vec3, sun: Vec3, out: &mut (Vec<[f32; 3]>, Vec<[f32; 2]>, Vec<[f32; 4]>, Vec<[f32; 3]>)) {
    let ay2 = Vec2::new(f.lean, 1.0).normalize();
    let ay = right * ay2.x + up * ay2.y;
    let ax = right * ay2.y - up * ay2.x;
    let lit = [sun.dot(ax), sun.dot(ay), sun.dot(back)];
    for (u, v) in [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)] {
        out.0.push((f.at + ax * (u - 0.5) * f.w + ay * v * f.h).to_array());
        out.1.push([u, v]);
        out.2.push([f.phase, f.fire, f.smoke, 0.0]);
        out.3.push(lit);
    }
}

/// A mesh of the flames' quads; with none, one quad of no size and no strength (Bevy warns about an empty mesh).
fn flames_mesh(flames: &[FlipFlame], right: Vec3, up: Vec3, back: Vec3, sun: Vec3) -> Mesh {
    let none = [FlipFlame { kind: Flip::Flame, at: Vec3::ZERO, w: 0.0, h: 0.0, lean: 0.0, phase: 0.0, fire: 0.0, smoke: 0.0 }];
    let flames = if flames.is_empty() { &none[..] } else { flames };
    let mut q = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    let mut idx = Vec::with_capacity(flames.len() * 6);
    for (i, f) in flames.iter().enumerate() {
        flame_quad(f, right, up, back, sun, &mut q);
        let b = (4 * i) as u32;
        idx.extend_from_slice(&[b, b + 1, b + 2, b, b + 2, b + 3]);
    }
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, q.0)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, q.1)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, q.2)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, q.3)
        .with_inserted_indices(Indices::U32(idx))
}

/// Marks the flipbook layers.
#[derive(Component)]
pub struct FlipLayer;

/// Each layer's mesh and material, one per baked fire.
#[derive(Default)]
pub struct FlipLayers(Vec<(Flip, Handle<Mesh>, Handle<FlipMaterial>)>);

/// Each frame: the fires' flames into one mesh per baked fire, nearest kept, drawn far to near.
#[allow(clippy::too_many_arguments)]
pub fn draw_flipbooks(
    mut commands: Commands,
    cfg: Res<GameConfig>,
    time: Res<Time>,
    fires: Option<Res<Fires>>,
    cams: Query<(&GlobalTransform, Option<&DistanceFog>), With<RtsCamera>>,
    suns: Query<(&DirectionalLight, &GlobalTransform)>,
    assets: Res<AssetServer>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<FlipMaterial>>,
    mut layers: Local<FlipLayers>,
) {
    let Ok((cam, fog)) = cams.single() else { return };
    if layers.0.is_empty() {
        let data = |path: String| {
            assets.load_builder().with_settings(|s: &mut ImageLoaderSettings| {
                s.is_srgb = false;
                s.sampler = ImageSampler::linear();
            }).load::<Image>(path)
        };
        for at in &ATLASES {
            let p = FlipParams { frames: at.frames, cols: at.cols, rows: at.rows, mvs: at.mv_scale, fpx: Vec2::new(at.fw, at.fh), amb: AMBIENT, smoke_c: SMOKE_COLOR, ..default() };
            let mat = materials.add(FlipMaterial { p, a: data(format!("{}_a.webp", at.stem)), b: data(format!("{}_b.webp", at.stem)), mv: data(format!("{}_mv.webp", at.stem)) });
            let mesh = meshes.add(flames_mesh(&[], Vec3::X, Vec3::Y, Vec3::Z, Vec3::Y));
            commands.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(mat.clone()), Transform::default(), NoFrustumCulling, NotShadowCaster, NotShadowReceiver, FlipLayer));
            layers.0.push((at.kind, mesh, mat));
        }
    }
    let flames = match (&fires, cfg.fx.flip > 0.0) {
        (Some(f), true) => Fx::flip_flames(&cfg.fx, &Fx::fire_lives(&f.list, f.t)),
        _ => Vec::new(),
    };
    let (sun_dir, sun_c) = suns.iter().next().map_or((Vec3::Y, Vec3::ONE), |(l, t)| {
        let c = l.color.to_linear();
        (t.back().as_vec3(), Vec3::new(c.red, c.green, c.blue))
    });
    let (near, far) = match fog.map(|f| f.falloff.clone()) {
        Some(FogFalloff::Linear { start, end }) => (start, end),
        _ => (1.0e5, 2.0e5),
    };
    let eye = cam.translation();
    let (right, up, back) = (cam.right().as_vec3(), cam.up().as_vec3(), cam.back().as_vec3());
    for (kind, mesh, mat) in &layers.0 {
        let mut list: Vec<FlipFlame> = flames.iter().filter(|f| f.kind == *kind).copied().collect();
        list.sort_by(|a, b| a.at.distance_squared(eye).total_cmp(&b.at.distance_squared(eye)));
        list.truncate(MAX_FLAMES);
        list.reverse();
        let _ = meshes.insert(mesh, flames_mesh(&list, right, up, back, sun_dir));
        if let Some(mut m) = materials.get_mut(mat) {
            m.p.time = time.elapsed_secs();
            m.p.heat = cfg.fx.fire_hdr;
            m.p.fps = cfg.fx.flip_fps;
            m.p.fog_near = near;
            m.p.fog_far = far;
            m.p.sun_c = sun_c;
        }
    }
}

/// The fire flipbooks.
pub struct FlipbookPlugin;

impl Plugin for FlipbookPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(MaterialPlugin::<FlipMaterial>::default()).add_systems(Update, draw_flipbooks);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_flame_stands_on_its_foot_and_leans_with_the_wind() {
        let f = FlipFlame { kind: Flip::Flame, at: Vec3::new(1.0, 2.0, 3.0), w: 2.0, h: 4.0, lean: 0.0, phase: 0.3, fire: 1.0, smoke: 0.5 };
        let m = flames_mesh(&[f], Vec3::X, Vec3::Y, Vec3::Z, Vec3::Y);
        let Some(bevy::mesh::VertexAttributeValues::Float32x3(p)) = m.attribute(Mesh::ATTRIBUTE_POSITION) else { panic!("positions") };
        assert_eq!(p[0], [0.0, 2.0, 3.0], "foot, left");
        assert_eq!(p[2], [2.0, 6.0, 3.0], "top, right");
        let Some(bevy::mesh::VertexAttributeValues::Float32x3(n)) = m.attribute(Mesh::ATTRIBUTE_NORMAL) else { panic!("normals") };
        assert_eq!(n[0], [0.0, 1.0, 0.0], "the sun overhead: straight up the flame");
        let leaning = FlipFlame { lean: -0.5, ..f };
        let m = flames_mesh(&[leaning], Vec3::X, Vec3::Y, Vec3::Z, Vec3::Y);
        let Some(bevy::mesh::VertexAttributeValues::Float32x3(p)) = m.attribute(Mesh::ATTRIBUTE_POSITION) else { panic!("positions") };
        assert!(p[3][0] < p[0][0], "the top drifts to the left: {:?}", p[3]);
    }
}
