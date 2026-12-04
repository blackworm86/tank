//! Smoke, flames and sparks on screen (P6; js/particles.js draws them as soft sprites in two layers). Each frame the
//! sprites of `systems::fx` (the puffs and the fires' blazes) become two meshes of squares facing the camera, coloured
//! per corner: the smoke laid over what is behind it, far to near, and the flames added to it so they glow. A soft
//! round image made once gives every square its shape.

use bevy::{
    asset::RenderAssetUsages,
    camera::visibility::NoFrustumCulling,
    image::Image,
    light::{NotShadowCaster, NotShadowReceiver},
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};

use crate::{
    config::GameConfig,
    systems::{
        fire::Fires,
        fx::{Fx, Sprite},
    },
};

/// Marks the two meshes of the effects.
#[derive(Component)]
pub struct FxLayer;

/// The two layers: their meshes, kept to be replaced each frame.
#[derive(Default)]
pub struct FxMeshes {
    smoke: Option<Handle<Mesh>>,
    fire: Option<Handle<Mesh>>,
}

/// A soft round puff, `n` pixels a side: white, its alpha falling smoothly to the rim, a little uneven so a billow
/// does not read as a disc.
fn puff_image(n: u32) -> Image {
    let mut data = Vec::with_capacity((n * n * 4) as usize);
    for y in 0..n {
        for x in 0..n {
            let (u, v) = ((x as f32 + 0.5) / n as f32 * 2.0 - 1.0, (y as f32 + 0.5) / n as f32 * 2.0 - 1.0);
            let r = (u * u + v * v).sqrt();
            let a = (u.atan2(v) * 5.0).sin() * 0.06 + (u * 9.0 + v * 7.0).sin() * 0.04;
            let k = (1.0 - (r + a).clamp(0.0, 1.0)).powf(1.6);
            data.extend_from_slice(&[255, 255, 255, (k * 255.0) as u8]);
        }
    }
    Image::new(Extent3d { width: n, height: n, depth_or_array_layers: 1 }, TextureDimension::D2, data, TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::RENDER_WORLD)
}

/// A mesh of squares, one a sprite, facing the camera (its right and up); with none, one square of no size and no
/// colour (Bevy warns every frame about a mesh without vertices).
fn quads(sprites: &[Sprite], right: Vec3, up: Vec3) -> Mesh {
    let none = [Sprite { at: Vec3::ZERO, size: 0.0, rgba: [0.0; 4], add: false }];
    let sprites = if sprites.is_empty() { &none[..] } else { sprites };
    let n = sprites.len();
    let (mut pos, mut uv, mut col, mut idx) = (Vec::with_capacity(4 * n), Vec::with_capacity(4 * n), Vec::with_capacity(4 * n), Vec::with_capacity(6 * n));
    for (i, s) in sprites.iter().enumerate() {
        let (r, u) = (right * s.size * 0.5, up * s.size * 0.5);
        for (p, t) in [(s.at - r - u, [0.0, 1.0]), (s.at + r - u, [1.0, 1.0]), (s.at + r + u, [1.0, 0.0]), (s.at - r + u, [0.0, 0.0])] {
            pos.push(p.to_array());
            uv.push(t);
            col.push(s.rgba);
        }
        let b = (4 * i) as u32;
        idx.extend_from_slice(&[b, b + 1, b + 2, b, b + 2, b + 3]);
    }
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, col)
        .with_inserted_indices(Indices::U32(idx))
}

/// Each frame: the puffs' and the fires' sprites into the two meshes, the smoke far to near.
#[allow(clippy::too_many_arguments)]
pub fn draw_fx(
    mut commands: Commands,
    cfg: Res<GameConfig>,
    fx: Res<Fx>,
    fires: Res<Fires>,
    cams: Query<&GlobalTransform, With<Camera3d>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
    mut layers: Local<FxMeshes>,
    mut buf: Local<Vec<Sprite>>,
) {
    let Ok(cam) = cams.single() else { return };
    if layers.smoke.is_none() {
        let tex = images.add(puff_image(64));
        for add in [false, true] {
            let mesh = meshes.add(quads(&[], Vec3::X, Vec3::Y));
            let mat = materials.add(StandardMaterial {
                base_color: Color::WHITE,
                base_color_texture: Some(tex.clone()),
                unlit: true,
                alpha_mode: if add { AlphaMode::Add } else { AlphaMode::Blend },
                double_sided: true,
                cull_mode: None,
                ..default()
            });
            commands.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(mat), Transform::default(), NoFrustumCulling, NotShadowCaster, NotShadowReceiver, FxLayer));
            if add {
                layers.fire = Some(mesh);
            } else {
                layers.smoke = Some(mesh);
            }
        }
    }
    buf.clear();
    fx.sprites(&cfg.fx, &mut buf);
    Fx::fire_sprites(&cfg.fx, &fires.list, fires.t, &mut buf);
    let eye = cam.translation();
    let (right, up) = (cam.right().as_vec3(), cam.up().as_vec3());
    let (mut smoke, fire): (Vec<Sprite>, Vec<Sprite>) = buf.iter().partition(|s| !s.add);
    smoke.sort_by(|a, b| b.at.distance_squared(eye).total_cmp(&a.at.distance_squared(eye)));
    if let Some(h) = &layers.smoke {
        let _ = meshes.insert(h, quads(&smoke, right, up));
    }
    if let Some(h) = &layers.fire {
        let _ = meshes.insert(h, quads(&fire, right, up));
    }
}
