// post_fx_shoulder.wesl: the soft shoulder of Rustline Commander's HDR picture (visual parity V4).
//
// Author: Rustline Commander port (production/porting-plan.md, visual parity V4), from the JS prototype's
// js/post.js composite @35266ce.
// Purpose: after the bloom is added over the scene, what is brighter than white is eased towards white instead of
// clipped: above `knee` the brightest channel is compressed into `span` at `rate`, and from `white_lo` to `white_hi`
// it is pushed `white_k` of the way to white, so the cores of flames, flashes and tracers read white-hot. Below the
// knee the palette is left as it is.
// Pipeline: Bevy 0.20 FullscreenMaterial (src/presentation/glow.rs Shoulder), Core3d post-process after the bloom and
// before the tonemapping (None in this game); reads the HDR view target, writes it back.
// Target and budget: one texture read a pixel; well under 0.1 ms at 1920x1080 on a GTX 1080 Ti.

import bevy_core_pipeline::fullscreen_vertex_shader::FullscreenVertexOutput;

// The shoulder's values (Shoulder in glow.rs, same order).
struct Shoulder {
    knee: f32,
    span: f32,
    rate: f32,
    white_lo: f32,
    white_hi: f32,
    white_k: f32,
};

@group(0) @binding(0) var screen: texture_2d<f32>;
@group(0) @binding(1) var screen_sampler: sampler;
@group(0) @binding(2) var<uniform> s: Shoulder;

@fragment
fn fragment(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let src = textureSample(screen, screen_sampler, in.uv);
    let m = max(src.r, max(src.g, src.b));
    // The brightest channel past the knee, eased into the span; the colour scaled to it and pushed towards white.
    let v = s.knee + (1.0 - exp(-max(m - s.knee, 0.0) * s.rate)) * s.span;
    let eased = mix(src.rgb * (v / max(m, 1e-4)), vec3<f32>(v), smoothstep(s.white_lo, s.white_hi, m) * s.white_k);
    // Below the knee the colour is left as it is (select, not a branch).
    return vec4<f32>(select(src.rgb, eased, m > s.knee), src.a);
}
