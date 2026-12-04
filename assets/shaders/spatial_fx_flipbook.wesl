// spatial_fx_flipbook.wesl: fire and smoke from the fluid simulations baked in Blender (visual parity V4b).
//
// Author: Rustline Commander port (production/porting-plan.md, visual parity V4b), from the JS prototype's
// js/fxfire.js FXF_FS @35266ce.
// Purpose: a flame is a quad upright on screen (built on the CPU, src/presentation/flipbook.rs) that plays a flipbook
// atlas from its own phase: two frames blended along the motion between them, so 24 frames a second look smooth; the
// smoke lit by the scene's sun from six sides (atlas `a` holds right, top, front, `b` left, bottom, back); the fire's
// own light (b.a, stored as its square root) through a ramp of red to white-yellow, `heat` brighter than white so the
// bloom makes it glow; a soft oval so the frame's border never shows; the fog thins it with distance.
// Vertex data: uv (0 at the flame's foot), colour = (phase, fire strength, smoke strength, -), normal = the sun in the
// quad's frame (x along its width, y up it, z towards the camera).
// Pipeline: Bevy 0.20 forward, transparent pass, premultiplied alpha (One, OneMinusSrcAlpha), Bevy's mesh vertex
// shader; the atlases are read as data (not sRGB).
// Target and budget: 7 texture reads a pixel of flame, a few hundred small quads; under 0.5 ms at 1920x1080 on a
// GTX 1080 Ti with a dozen fires on screen. No variants.

import bevy_pbr::render::forward_io::VertexOutput;
import bevy_pbr::render::mesh_view_bindings::view;

// The flipbook's values (FlipParams in flipbook.rs, same order).
struct FlipParams {
    time: f32,       // the clock, seconds
    frames: f32,     // frames in the atlas
    cols: f32,       // the atlas's columns and rows of frames
    rows: f32,
    mvs: f32,        // the motion vectors' scale, pixels
    fps: f32,        // frames a second it plays at
    heat: f32,       // how much brighter than white the fire burns
    fog_near: f32,   // the fog's start and end, metres
    fog_far: f32,
    fpx: vec2<f32>,  // a frame's size, pixels
    sun_c: vec3<f32>,   // the sun's colour, linear
    amb: vec3<f32>,     // the light where the sun does not reach
    smoke_c: vec3<f32>, // the smoke's own colour
};
@group(3) @binding(0) var<uniform> p: FlipParams;
@group(3) @binding(1) var ta: texture_2d<f32>;   // smoke lit from the right, top, front (rgb), coverage (a)
@group(3) @binding(2) var samp: sampler;
@group(3) @binding(3) var tb: texture_2d<f32>;   // smoke lit from the left, bottom, back (rgb), the fire's light (a)
@group(3) @binding(4) var tm: texture_2d<f32>;   // the motion to the next frame (rg)

// The fire's ramp (js/fxfire.js): deep red, orange, white-yellow, by its light.
const FIRE_DEEP: vec3<f32> = vec3<f32>(0.9, 0.16, 0.02);
const FIRE_MID: vec3<f32> = vec3<f32>(1.0, 0.55, 0.12);
const FIRE_HOT: vec3<f32> = vec3<f32>(1.0, 0.9, 0.65);
// How much of the sun the smoke takes, and how much of the fire's light falls on its own smoke.
const SUN_GAIN: f32 = 1.6;
const FIRE_ON_SMOKE: f32 = 0.15;
// How much the fog thins it at its far end.
const FOG_THIN: f32 = 0.7;
// Kept inside a frame when blending along the motion.
const UV_EDGE: f32 = 0.002;

// Where uv of frame f lies in the atlas (frames row by row from the top; uv 0 at the flame's foot).
fn cell(f: f32, uv: vec2<f32>) -> vec2<f32> {
    let r = floor(f / p.cols);
    let c = f - r * p.cols;
    return vec2<f32>((c + uv.x) / p.cols, (r + 1.0 - uv.y) / p.rows);
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let uv = in.uv;
    let vc = in.color;
    let l = in.world_normal;
    // Two frames and how far between them, from the flame's own phase.
    let ph = fract(p.time * p.fps / p.frames + vc.x) * p.frames;
    let f0 = floor(ph);
    let f1 = (f0 + 1.0) % p.frames;
    let t = ph - f0;
    // The motion from f0 to f1, in uv (the atlas's y runs down): each frame is pulled along it towards the other.
    var m = (textureSample(tm, samp, cell(f0, uv)).rg - 0.5) * 2.0 * p.mvs / p.fpx;
    m.y = -m.y;
    let u0 = clamp(uv - m * t, vec2<f32>(UV_EDGE), vec2<f32>(1.0 - UV_EDGE));
    let u1 = clamp(uv + m * (1.0 - t), vec2<f32>(UV_EDGE), vec2<f32>(1.0 - UV_EDGE));
    let a = mix(textureSample(ta, samp, cell(f0, u0)), textureSample(ta, samp, cell(f1, u1)), t);
    let b = mix(textureSample(tb, samp, cell(f0, u0)), textureSample(tb, samp, cell(f1, u1)), t);
    // Six-way light: each side's baked light weighed by how much the sun comes from that side.
    let lit = a.r * max(l.x, 0.0) + b.r * max(-l.x, 0.0) + a.g * max(l.y, 0.0) + b.g * max(-l.y, 0.0)
        + a.b * max(l.z, 0.0) + b.b * max(-l.z, 0.0);
    // A soft oval, a little higher than wide: the frame's border never shows.
    let edge = 1.0 - smoothstep(0.55, 1.0, length(vec2<f32>((uv.x - 0.5) * 2.0, max(uv.y - 0.3, 0.0) * 1.45)));
    let alpha = a.a * vc.z * edge;
    let e = b.a * b.a * vc.y * edge;
    var fire = mix(FIRE_DEEP, FIRE_MID, smoothstep(0.05, 0.45, e));
    fire = mix(fire, FIRE_HOT, smoothstep(0.45, 0.9, e)) * e * p.heat;
    let smoke = p.smoke_c * (p.amb + p.sun_c * lit * SUN_GAIN) + fire * FIRE_ON_SMOKE;
    let depth = length(view.world_position - in.world_position.xyz);
    let fog = 1.0 - smoothstep(p.fog_near, p.fog_far, depth) * FOG_THIN;
    return vec4<f32>((smoke * alpha + fire) * fog, alpha * fog);
}
