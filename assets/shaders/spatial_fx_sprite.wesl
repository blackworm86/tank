// spatial_fx_sprite.wesl: smoke puffs lit as a volume, and soft glowing flames (visual parity V4b).
//
// Author: Rustline Commander port (production/porting-plan.md, visual parity V4b), from the JS prototype's
// js/particles.js pfxLayer fragment shader @35266ce.
// Purpose: one material for both sprite layers of src/presentation/fx_view.rs. Smoke (lit = 1): each puff a lumpy
// ball, its normal from its round shape and the bumps of its picture, lit from above and the side in view space, dark
// in its own shadow, black smoke still grey where the light is on it, a fire under it glowing orange on its belly,
// thicker in its heart, fading into the fog's colour. Flames (lit = 0): premultiplied, adding their light and dimming
// what is behind them by `occ`, thinning with the fog.
// Vertex data (built on the CPU, squares facing the camera): uv over the picture (v down), uv_b = the corner in the
// turned square (x right, y up, -0.5 to 0.5), colour = rgba, normal = (cos spin, sin spin, heat) normalized by Bevy.
// Pipeline: Bevy 0.20 forward, transparent pass; smoke alpha-blended, flames premultiplied (One, OneMinusSrcAlpha);
// Bevy's mesh vertex shader. The two branches are chosen by `select` on the uniform, not by a branch.
// With the pixel filter on (`block`), each block of N × N pixels shows the sprite at its middle.
// Target and budget: 5 texture reads a pixel of smoke, 1 of flame; a few thousand overlapping sprites, under 1 ms at
// 1920x1080 on a GTX 1080 Ti in a heavy firefight. No variants.

import bevy_pbr::render::forward_io::VertexOutput;
import bevy_pbr::render::mesh_view_bindings::view;

// The sprites' values (SpriteParams in fx_view.rs, same order).
struct SpriteParams {
    fog_color: vec3<f32>, // the fog's colour, linear
    fog_near: f32,        // the fog's start and end, metres
    fog_far: f32,
    lit: f32,             // 1: smoke, lit as a volume; 0: flames
    occ: f32,             // how much a flame dims what is behind it
    block: f32,           // the pixel filter's block side, pixels, or 0 with it off
    shift: vec2<f32>,     // its grid's shift, pixels (pixel_units.rs grid_offset)
};
@group(3) @binding(0) var<uniform> p: SpriteParams;
@group(3) @binding(1) var map: texture_2d<f32>;   // the picture: only its alpha counts
@group(3) @binding(2) var samp: sampler;

// The step across the picture for its bumps, in uv.
const BUMP_STEP: f32 = 0.035;
// How round the ball is, and how much the picture's bumps tilt its normal.
const BALL_ROUND: f32 = 0.75;
const BUMP_TILT: f32 = 2.2;
// The least the normal leans towards the camera at the ball's rim.
const RIM_MIN: f32 = 0.06;
// The light, fixed in view space: from above, the left and the camera's side.
const LIGHT_DIR: vec3<f32> = vec3<f32>(-0.35, 0.8, 0.5);
// The smoke's shade from its dark side to its lit side, and the grey the light leaves on black smoke.
const SHADE_DARK: f32 = 0.4;
const SHADE_LIT: f32 = 1.3;
const SUN_GREY: vec3<f32> = vec3<f32>(0.1, 0.095, 0.09);
// A fire's glow on the belly of its smoke: its colour, where on the ball it starts and ends (y, up), and how much the
// dark side takes of it.
const BELLY_GLOW: vec3<f32> = vec3<f32>(1.0, 0.36, 0.07);
const BELLY_TOP: f32 = 0.35;
const BELLY_LOW: f32 = -0.6;
const BELLY_BASE: f32 = 0.6;
// Thicker in its heart: alpha = 1 - (1 - alpha)^HEART.
const HEART: f32 = 1.4;
// How much the fog thins a flame at its far end.
const FOG_THIN: f32 = 0.7;

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    // The pixel filter on: every pixel of a block shows what the sprite is at the block's middle (the picture's uv moved
    // there along its screen slopes, flat on a square), so sparks and puffs go in the units' blocks.
    let duv_x = dpdx(in.uv);
    let duv_y = dpdy(in.uv);
    let dub_x = dpdx(in.uv_b);
    let dub_y = dpdy(in.uv_b);
    let mid = (floor((in.position.xy + p.shift) / max(p.block, 1.0)) + 0.5) * max(p.block, 1.0) - p.shift;
    let shift = select(vec2<f32>(0.0), mid - in.position.xy, p.block > 1.5);
    let uv = in.uv + duv_x * shift.x + duv_y * shift.y;
    let uv_b = in.uv_b + dub_x * shift.x + dub_y * shift.y;
    let vc = in.color;
    let a0 = textureSample(map, samp, uv).a * vc.a;
    // The spin and the heat back from the normal Bevy normalized.
    let nz = in.world_normal;
    let len_xy = max(length(nz.xy), 1e-4);
    let rot = nz.xy / len_xy;
    let heat = nz.z / len_xy;
    // The picture's slope, up being -v; turned by the spin to the screen.
    let gx = textureSample(map, samp, uv + vec2<f32>(BUMP_STEP, 0.0)).a - textureSample(map, samp, uv - vec2<f32>(BUMP_STEP, 0.0)).a;
    let gy = textureSample(map, samp, uv - vec2<f32>(0.0, BUMP_STEP)).a - textureSample(map, samp, uv + vec2<f32>(0.0, BUMP_STEP)).a;
    let g = vec2<f32>(rot.x * gx - rot.y * gy, rot.y * gx + rot.x * gy);
    // A ball with bumps, lit in view space.
    let q = uv_b * 2.0;
    let n = normalize(vec3<f32>(q * BALL_ROUND - g * BUMP_TILT, sqrt(max(RIM_MIN, 1.0 - dot(q, q)))));
    let d = dot(n, normalize(LIGHT_DIR)) * 0.5 + 0.5;
    var smoke = vc.rgb * mix(SHADE_DARK, SHADE_LIT, d) + SUN_GREY * d * d;
    smoke += heat * BELLY_GLOW * smoothstep(BELLY_TOP, BELLY_LOW, q.y) * (BELLY_BASE + (1.0 - BELLY_BASE) * (1.0 - d));
    let smoke_a = 1.0 - pow(1.0 - a0, HEART);
    // The fog: the smoke fades to its colour, a flame thins.
    let depth = length(view.world_position - in.world_position.xyz);
    let f = smoothstep(p.fog_near, p.fog_far, depth);
    smoke = mix(smoke, p.fog_color, f);
    let fire_a = a0 * (1.0 - f * FOG_THIN);
    let is_smoke = p.lit > 0.5;
    return select(vec4<f32>(vc.rgb * fire_a, fire_a * p.occ), vec4<f32>(smoke, smoke_a), is_smoke);
}
