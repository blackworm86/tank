//! What is brighter than white (visual parity V4; js/post.js and js/particles.js PFX.lights @35266ce).
//!
//! With `fx_bloom` above 0 the camera draws in HDR: the excess over `fx_bloom_threshold` blooms (Bevy's bloom, added
//! over the scene, as the JS's dual-filter blur is), then a soft shoulder keeps what is brighter than white white-hot
//! instead of clipping it (post.js's composite, a fullscreen pass after the bloom). The blasts and the fires throw up
//! to four flickering lights: on the voxels through the voxel shader (three.js's point light with decay 1.6), on the
//! models through Bevy's point lights.
//!
//! Scarto dal JS: Bevy's bloom spreads over more mips than the JS's five and has no taming of a single bright pixel
//! (`/(1 + e/4)`); a Bevy point light falls off with the square of the distance, the JS's with the power 1.6 (the
//! voxels keep the JS's).

use bevy::{
    core_pipeline::{
        Core3dSystems,
        fullscreen_material::{FullscreenMaterial, FullscreenMaterialPlugin},
        tonemapping::tonemapping,
    },
    ecs::{schedule::ScheduleConfigs, system::BoxedSystem},
    post_process::bloom::{Bloom, BloomCompositeMode, BloomPrefilter},
    prelude::*,
    render::{RenderApp, extract_component::ExtractComponent, render_resource::ShaderType},
    shader::ShaderRef,
};

use crate::{
    config::GameConfig,
    presentation::{camera::RtsCamera, voxel_render::VoxelMaterial},
    systems::{
        fire::Fires,
        fx::{Fx, LAMPS},
    },
};

/// The soft shoulder's shader.
const SHOULDER_SHADER: &str = "embedded://rustline/shaders/post_fx_shoulder.wesl";
/// How far the bloom spreads: Bevy's bloom has eight mips from 512 px down, the JS's five from half the screen
/// down (to a 32nd); Bevy fades a mip's share from full at this fraction of the chain to none at twice it, so 0.4 keeps
/// the first four whole, weakens the fifth and sixth and drops the last two (bevy_post_process bloom
/// compute_blend_factor).
const BLOOM_HIGH_PASS: f32 = 0.4;
/// js/particles.js: the lights are 0xff8a3a.
const LAMP_COLOR: u32 = 0xff8a3a;

/// js/post.js's composite: above `knee` the brightest channel is eased towards `knee + span` at `rate`, and from
/// `white_lo` to `white_hi` it is pushed `white_k` of the way to white.
#[derive(Component, ExtractComponent, Clone, Copy, ShaderType)]
#[extract_app(RenderApp)]
pub struct Shoulder {
    /// See the type.
    pub knee: f32,
    /// See the type.
    pub span: f32,
    /// See the type.
    pub rate: f32,
    /// See the type.
    pub white_lo: f32,
    /// See the type.
    pub white_hi: f32,
    /// See the type.
    pub white_k: f32,
}

impl Default for Shoulder {
    /// js/post.js: `if (m > 0.9) s = 0.9 + (1 - exp(-(m - 0.9) * 2.5)) * 0.1`, `mix(c, s, smoothstep(1.3, 5, m) * 0.55)`.
    fn default() -> Self {
        Self { knee: 0.9, span: 0.1, rate: 2.5, white_lo: 1.3, white_hi: 5.0, white_k: 0.55 }
    }
}

impl FullscreenMaterial for Shoulder {
    fn fragment_shader() -> ShaderRef {
        SHOULDER_SHADER.into()
    }

    /// After the bloom, before the tonemapping that writes the screen (js/post.js: scene + bloom, then the shoulder).
    fn schedule_configs(system: ScheduleConfigs<BoxedSystem>) -> ScheduleConfigs<BoxedSystem> {
        system.in_set(Core3dSystems::PostProcess).after(bevy::post_process::bloom::bloom).before(tonemapping)
    }
}

/// The bloom from `[fx]`: added over the scene, cut at the threshold, no extra low frequencies.
fn bloom(gain: f32, threshold: f32) -> Bloom {
    Bloom {
        intensity: gain,
        low_frequency_boost: 0.0,
        low_frequency_boost_curvature: 0.0,
        high_pass_frequency: BLOOM_HIGH_PASS,
        prefilter: BloomPrefilter { threshold, threshold_softness: 0.0 },
        composite_mode: BloomCompositeMode::Additive,
        ..default()
    }
}

/// The camera, once: the bloom and the shoulder when `fx_bloom` is on (the bloom brings HDR with it).
pub fn add_bloom(mut commands: Commands, cfg: Res<GameConfig>, cams: Query<Entity, Added<RtsCamera>>) {
    if cfg.fx.bloom <= 0.0 {
        return;
    }
    for e in &cams {
        commands.entity(e).insert((bloom(cfg.fx.bloom, cfg.fx.bloom_threshold), Shoulder::default()));
    }
}

/// Marks the pooled point lights of blasts and fires.
#[derive(Component)]
pub struct LampLight(usize);

/// An sRGB colour as linear rgb.
fn linear(c: u32) -> Vec3 {
    let l = Color::srgb_u8((c >> 16) as u8, (c >> 8) as u8, c as u8).to_linear();
    Vec3::new(l.red, l.green, l.blue)
}

/// Each frame: the lights of the blasts and fires, onto the voxels and the models.
#[allow(clippy::too_many_arguments)]
pub fn light_lamps(
    mut commands: Commands,
    cfg: Res<GameConfig>,
    fx: Res<Fx>,
    fires: Option<Res<Fires>>,
    boxes: Query<&MeshMaterial3d<VoxelMaterial>>,
    mut materials: ResMut<Assets<VoxelMaterial>>,
    mut lights: Query<(&LampLight, &mut PointLight, &mut Transform)>,
    mut was_lit: Local<bool>,
) {
    if lights.is_empty() {
        for i in 0..LAMPS {
            commands.spawn((LampLight(i), PointLight { color: Color::srgb_u8(0xff, 0x8a, 0x3a), intensity: 0.0, shadow_maps_enabled: false, ..default() }, Transform::default()));
        }
    }
    let (list, now) = fires.as_ref().map_or((&[][..], 0.0), |f| (&f.list[..], f.t));
    let lamps = fx.lamps(list, now);
    let col = linear(LAMP_COLOR);
    for (l, mut p, mut t) in &mut lights {
        match lamps.get(l.0) {
            // three.js candela to Bevy lumens: 4π.
            Some(q) => {
                t.translation = q.at;
                p.intensity = cfg.fx.fire_light * q.k * 4.0 * std::f32::consts::PI;
                p.range = q.range;
            }
            None => p.intensity = 0.0,
        }
    }
    if lamps.is_empty() && !*was_lit {
        return;
    }
    *was_lit = !lamps.is_empty();
    let Ok(handle) = boxes.single() else { return };
    let Some(mut m) = materials.get_mut(&handle.0) else { return };
    for i in 0..LAMPS {
        let (a, b) = match lamps.get(i) {
            Some(q) => (q.at.extend(q.range), (col * cfg.fx.fire_light * q.k / std::f32::consts::PI).extend(0.0)),
            None => (Vec4::ZERO, Vec4::ZERO),
        };
        m.params.lamps[i * 2] = a;
        m.params.lamps[i * 2 + 1] = b;
    }
}

/// The bloom, the shoulder and the lights of blasts and fires.
pub struct GlowPlugin;

impl Plugin for GlowPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(FullscreenMaterialPlugin::<Shoulder>::default())
            .add_systems(Update, (add_bloom, light_lamps.run_if(resource_exists::<crate::world::VoxelMap>)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bloom_is_added_over_the_scene_from_the_threshold_up() {
        let b = bloom(1.0, 1.0);
        assert_eq!((b.intensity, b.prefilter.threshold, b.low_frequency_boost), (1.0, 1.0, 0.0));
        assert!(matches!(b.composite_mode, BloomCompositeMode::Additive));
    }
}
