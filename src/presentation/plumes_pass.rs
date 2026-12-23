//! Fire and smoke drawn over the map and the units (assets/shaders/post_fx_plumes.wesl): a fullscreen pass between the
//! transmissive pass (the units) and the transparent one, when the map and the units have written their depth. The
//! transparent things come after it: among them the green twins of our units hidden in the smoke (aids.rs
//! `SmokeXrayMaterial`). Each
//! pixel reads how far its ray goes and marches the plumes up to there, so the smoke in front of a tank or a man covers
//! him and the smoke behind him stays behind. With no plume the pass is skipped.
//!
//! The camera's depth texture is made readable for it (`Camera3d::depth_texture_usages`, voxel_render.rs).

use bevy::{
    core_pipeline::{Core3d, Core3dSystems, FullscreenShader, core_3d::main_transparent_pass_3d},
    pbr::main_transmissive_pass_3d,
    prelude::*,
    render::{
        Render, RenderApp, RenderStartup, RenderSystems,
        extract_component::{ComponentUniforms, DynamicUniformIndex, ExtractComponent, ExtractComponentPlugin, UniformComponentPlugin},
        render_resource::{
            BindGroupEntries, BindGroupLayoutDescriptor, BindGroupLayoutEntries, BlendComponent, BlendFactor, BlendOperation, BlendState,
            CachedRenderPipelineId, ColorTargetState, ColorWrites, FragmentState, PipelineCache, RenderPassDescriptor,
            RenderPipelineDescriptor, ShaderStages, ShaderType, SpecializedRenderPipeline, SpecializedRenderPipelines, TextureFormat,
            binding_types::{texture_depth_2d, uniform_buffer},
        },
        renderer::{RenderContext, RenderDevice, ViewQuery},
        view::{ExtractedView, ViewDepthStencilTexture, ViewTarget},
    },
    shader::Shader,
};

/// The pass's shader.
const PLUME_SHADER: &str = "embedded://rustline/shaders/post_fx_plumes.wesl";

/// What the pass needs of the view and the plumes this frame, on the camera (post_fx_plumes.wesl `PlumeView`, same order).
#[derive(Component, ExtractComponent, Clone, Copy, ShaderType)]
#[extract_app(RenderApp)]
pub struct PlumeView {
    /// From clip space to the world (the camera's projection and place, unjittered).
    pub world_from_clip: Mat4,
    /// The eye, metres (xyz); the time the smoke scrolls by, seconds (w).
    pub cam: Vec4,
    /// Towards the sun (xyz).
    pub sun: Vec4,
    /// The sun's light, linear (rgb).
    pub sun_light: Vec4,
    /// The sky's light, linear (rgb).
    pub hemi_sky: Vec4,
    /// How many plumes (x); the pixel filter's block side, pixels, or 0 with it off (y: the march then runs once a block,
    /// from its middle, so the smoke goes in the same blocks as the units).
    pub count: Vec4,
    /// Three rows a plume (plumes.rs `Plume::rows`).
    pub plumes: [Vec4; 192],
}

impl Default for PlumeView {
    fn default() -> Self {
        Self {
            world_from_clip: Mat4::IDENTITY,
            cam: Vec4::ZERO,
            sun: Vec4::Y,
            sun_light: Vec4::ONE,
            hemi_sky: Vec4::ONE,
            count: Vec4::ZERO,
            plumes: [Vec4::ZERO; 192],
        }
    }
}

/// The pass's layout and shader.
#[derive(Resource)]
struct PlumePipeline {
    layout: BindGroupLayoutDescriptor,
    fullscreen: FullscreenShader,
    shader: Handle<Shader>,
}

impl SpecializedRenderPipeline for PlumePipeline {
    type Key = TextureFormat;

    fn specialize(&self, format: TextureFormat) -> RenderPipelineDescriptor {
        // out = light + what is behind × transmittance (the shader gives light in rgb, transmittance in a)
        let blend = BlendState {
            color: BlendComponent { src_factor: BlendFactor::One, dst_factor: BlendFactor::SrcAlpha, operation: BlendOperation::Add },
            alpha: BlendComponent { src_factor: BlendFactor::Zero, dst_factor: BlendFactor::One, operation: BlendOperation::Add },
        };
        RenderPipelineDescriptor {
            label: Some("plumes".into()),
            layout: vec![self.layout.clone()],
            vertex: self.fullscreen.to_vertex_state(),
            fragment: Some(FragmentState {
                shader: self.shader.clone(),
                targets: vec![Some(ColorTargetState { format, blend: Some(blend), write_mask: ColorWrites::ALL })],
                ..default()
            }),
            ..default()
        }
    }
}

/// The pipeline this view draws the plumes with.
#[derive(Component)]
struct PlumePipelineId(CachedRenderPipelineId);

fn init_pipeline(mut commands: Commands, fullscreen: Res<FullscreenShader>, assets: Res<AssetServer>) {
    let layout = BindGroupLayoutDescriptor::new(
        "plumes_layout",
        &BindGroupLayoutEntries::sequential(ShaderStages::FRAGMENT, (texture_depth_2d(), uniform_buffer::<PlumeView>(true))),
    );
    // the renderer started again (recover.rs): the pipelines made for the old one go
    commands.insert_resource(SpecializedRenderPipelines::<PlumePipeline>::default());
    commands.insert_resource(PlumePipeline { layout, fullscreen: fullscreen.clone(), shader: assets.load(PLUME_SHADER) });
}

fn prepare_pipelines(
    mut commands: Commands,
    cache: Res<PipelineCache>,
    base: Res<PlumePipeline>,
    mut pipelines: ResMut<SpecializedRenderPipelines<PlumePipeline>>,
    views: Query<(Entity, &ExtractedView), With<PlumeView>>,
) {
    for (e, view) in &views {
        let id = pipelines.specialize(&cache, &base, view.target_format);
        commands.entity(e).insert(PlumePipelineId(id));
    }
}

/// After the units, before the transparent things: the plumes over what each pixel shows (after the pixel filter's
/// blocks too, pixel_units.rs).
fn plumes_pass(
    view: ViewQuery<(&ViewTarget, &ViewDepthStencilTexture, &PlumeView, &DynamicUniformIndex<PlumeView>, &PlumePipelineId)>,
    base: Res<PlumePipeline>,
    cache: Res<PipelineCache>,
    uniforms: Res<ComponentUniforms<PlumeView>>,
    device: Res<RenderDevice>,
    mut ctx: RenderContext,
) {
    let (target, depth, plume_view, index, id) = view.into_inner();
    if plume_view.count.x < 0.5 {
        return;
    }
    let (Some(pipeline), Some(binding)) = (cache.get_render_pipeline(id.0), uniforms.uniforms().binding()) else { return };
    let bind = device.create_bind_group(
        "plumes_bind_group",
        &cache.get_bind_group_layout(&base.layout),
        &BindGroupEntries::sequential((&depth.attachment.texture.default_view, binding)),
    );
    let desc = RenderPassDescriptor {
        label: Some("plumes"),
        color_attachments: &[Some(target.get_color_attachment())],
        depth_stencil_attachment: None,
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    };
    let mut pass = ctx.command_encoder().begin_render_pass(&desc);
    pass.set_pipeline(pipeline);
    pass.set_bind_group(0, &bind, &[index.index()]);
    pass.draw(0..3, 0..1);
}

/// The fullscreen plume pass.
pub struct PlumesPassPlugin;

impl Plugin for PlumesPassPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((ExtractComponentPlugin::<PlumeView>::default(), UniformComponentPlugin::<PlumeView>::default()));
        let Some(render) = app.get_sub_app_mut(RenderApp) else { return };
        render
            .init_resource::<SpecializedRenderPipelines<PlumePipeline>>()
            .add_systems(RenderStartup, init_pipeline)
            .add_systems(Render, prepare_pipelines.in_set(RenderSystems::Prepare))
            .add_systems(
                Core3d,
                plumes_pass
                    .after(main_transmissive_pass_3d)
                    .after(super::pixel_units::PixelCompositeSet)
                    .before(main_transparent_pass_3d)
                    .in_set(Core3dSystems::MainPass),
            );
    }
}
