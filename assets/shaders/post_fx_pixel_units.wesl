// post_fx_pixel_units.wesl: the units drawn in blocks over the full-resolution voxel world (presentation/pixel_units.rs).
//
// Author: Rustline Commander (pixel filter on the units, prototype, 2026-12-16).
// Purpose: the units (and the props, trees and bushes the filter takes) were drawn alone, over a cleared depth, into
// the frame; their colour and depth are copied in `unit_*`, the map's as it was before them in `map_*`. Each screen
// pixel reads the unit at the middle of its N x N block (a render at 1/N resolution, sampled nearest) and compares the
// block's unit depth with its own map depth: the nearer wins, so a wall still cuts a man at full resolution. A block
// with no unit next to one with a unit is the dark outline, at that unit's depth; so is a unit block next to a unit
// nearer by `outline_gap_m` or more (a man in front of a tank). Colour and depth are written back for the smoke.
// Pipeline: Core3d, right after the transmissive pass (the units), before the plumes' pass and the transparent one;
// no blending, depth written with compare Always.
// Target and budget: one fullscreen pass, nine texel reads a pixel, about 0.1 ms at 1920x1080 on a GTX 1080 Ti class
// card; the four copies of colour and depth around the units cost about as much again.

import bevy_core_pipeline::fullscreen_vertex_shader::FullscreenVertexOutput;

// The pass's values (PixelView in pixel_units.rs, same order).
struct PixelView {
    block: vec4<f32>,   // block side, pixels (x); the camera's near plane, metres (y); outline gap, metres (z); outline on (w)
    outline: vec4<f32>, // the outline's colour, linear (rgb)
    size: vec4<f32>,    // the view, pixels (xy); the filter on (z)
};
@group(0) @binding(0) var map_color: texture_2d<f32>;
@group(0) @binding(1) var map_depth: texture_depth_2d;
@group(0) @binding(2) var unit_color: texture_2d<f32>;
@group(0) @binding(3) var unit_depth: texture_depth_2d;
@group(0) @binding(4) var<uniform> pv: PixelView;

struct Out {
    @location(0) color: vec4<f32>,
    @builtin(frag_depth) depth: f32,
};

// Bevy's depth is reversed and infinite: 0 is nothing drawn, and a depth d lies near / d metres away.
const NOTHING: f32 = 0.0;
const DEPTH_EPS: f32 = 1e-7;

// The pixel a block is read at: its middle, kept on the screen.
fn middle(b: vec2<i32>) -> vec2<i32> {
    let n = i32(pv.block.x);
    let hi = vec2<i32>(pv.size.xy) - vec2<i32>(1);
    return clamp(b * n + vec2<i32>(n / 2), vec2<i32>(0), hi);
}

// The unit depth of a block (NOTHING where it shows no unit).
fn block_depth(b: vec2<i32>) -> f32 {
    return textureLoad(unit_depth, middle(b), 0);
}

// Metres from the eye of a reversed depth.
fn metres(d: f32) -> f32 {
    return pv.block.y / max(d, DEPTH_EPS);
}

@fragment
fn fragment(in: FullscreenVertexOutput) -> Out {
    let p = vec2<i32>(in.position.xy);
    let n = max(i32(pv.block.x), 1);
    let b = p / n;
    let md = textureLoad(map_depth, p, 0);
    let mc = textureLoad(map_color, p, 0);
    var d = block_depth(b);
    var c = textureLoad(unit_color, middle(b), 0);
    // the four neighbouring blocks: the nearest unit among them (unrolled: no reads in a loop)
    let near = max(max(block_depth(b + vec2<i32>(1, 0)), block_depth(b - vec2<i32>(1, 0))),
                   max(block_depth(b + vec2<i32>(0, 1)), block_depth(b - vec2<i32>(0, 1))));
    let outline_on = pv.block.w > 0.5;
    // outside a silhouette, next to it: the outline at the neighbour's depth
    let rim = outline_on && d <= NOTHING && near > NOTHING;
    // inside one, next to a unit well in front of it: the outline at its own depth
    let seam = outline_on && d > NOTHING && near > NOTHING && metres(d) - metres(near) >= pv.block.z;
    if rim {
        d = near;
    }
    if rim || seam {
        c = vec4<f32>(pv.outline.rgb, 1.0);
    }
    // the nearer wins (reversed depth: greater is nearer)
    if d > NOTHING && d >= md {
        return Out(vec4<f32>(c.rgb, 1.0), d);
    }
    return Out(mc, md);
}
