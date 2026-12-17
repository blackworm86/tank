// spatial_map_fog.wesl: the map's meshes (props, trees, grass and stones, wires) under the fog of war.
//
// Author: Rustline Commander port (design/fog-of-war.md, the director's fog of 2026-12-06).
// Purpose: Bevy's own StandardMaterial lighting (pbr.wesl's forward path), then the fog of war read from a texture of
// one texel a 1 m fog cell (src/presentation/fog_view.rs FogView), nearest, so the edges step along the grid as the
// voxels' do: a cell never seen draws nothing (the voxels under it are black), a cell in memory is desaturated, darker
// and a little cold, a cell seen now is as lit.
// Pipeline: Bevy 0.20 forward, main opaque pass; ExtendedMaterial<StandardMaterial, FogExt>, the extension at
// @group(3) @binding(100, 101), not bindless. Bevy's mesh vertex shader.
// Target and budget: one texture read a pixel more than StandardMaterial. No variants.

import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{alpha_discard, apply_pbr_lighting, main_pass_post_lighting_processing},
    pbr_types::STANDARD_MATERIAL_FLAGS_UNLIT_BIT,
};

// The fog's look (FogParams in fog_view.rs, same order).
struct FogParams {
    a: vec4<f32>,    // cell metres (x), memory dim (y), memory desaturation (z), how black the never seen (w)
    tint: vec4<f32>, // memory tint (rgb), the edge line (w, the voxels' only)
    mesh: vec4<f32>, // 1: lying on the ground, no outline in the pixel filter (x)
};
@group(3) @binding(100) var fog_tex: texture_2d<f32>;
@group(3) @binding(101) var<uniform> fp: FogParams;

// The texel's value under the states (fog_view.rs TEXEL): never 0, memory one half, seen one.
const NEVER_BELOW: f32 = 0.25;
const MEMORY_BELOW: f32 = 0.75;
const LUMA: vec3<f32> = vec3<f32>(0.299, 0.587, 0.114);
// The alpha of what takes no outline in the pixel filter (post_fx_pixel_units.wesl OUTLINED_ABOVE).
const NO_OUTLINE_ALPHA: f32 = 0.5;

fn fog_state(xz: vec2<f32>) -> f32 {
    let size = vec2<i32>(textureDimensions(fog_tex));
    let c = vec2<i32>(floor(xz / fp.a.x));
    if (any(c < vec2<i32>(0)) || any(c >= size)) {
        return 0.0;
    }
    return textureLoad(fog_tex, c, 0).r;
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    let s = fog_state(in.world_position.xz);
    if (s < NEVER_BELOW) {
        discard; // never seen: nothing of it is drawn
    }
    var pbr_input = pbr_input_from_standard_material(in, is_front);
    pbr_input.material.base_color = alpha_discard(pbr_input.material.flags, pbr_input.material.alpha_cutoff, pbr_input.material.base_color);
    var out: FragmentOutput;
    if ((pbr_input.material.flags & STANDARD_MATERIAL_FLAGS_UNLIT_BIT) == 0u) {
        out.color = apply_pbr_lighting(pbr_input);
    } else {
        out.color = pbr_input.material.base_color;
    }
    if (s < MEMORY_BELOW) {
        let c = out.color.rgb;
        out.color = vec4<f32>(mix(c, vec3<f32>(dot(c, LUMA)), fp.a.z) * fp.a.y * fp.tint.rgb, out.color.a);
    }
    out.color = main_pass_post_lighting_processing(pbr_input, out.color);
    // the grass and the stones: an alpha the pixel filter reads as "no outline round me" (post_fx_pixel_units.wesl)
    if (fp.mesh.x > 0.5) {
        out.color.a = NO_OUTLINE_ALPHA;
    }
    return out;
}
