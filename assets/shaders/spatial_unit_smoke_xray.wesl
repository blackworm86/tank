// spatial_unit_smoke_xray.wesl: our unit's green twin where the smoke hides it.
//
// Author: Rustline Commander (fire and smoke prototype; the director, 2026-12-11: our units hidden by the smoke show
// green as when a building or the ground hides them).
// Purpose: the same flat green as the x-ray twins (spatial_unit_xray.wesl), over the part of the unit the eye sees,
// as strong as the smoke between the eye and it is thick: none in clear air, the full green where the smoke hides it.
// The smoke's thickness is the plumes' shape without its noise (as their shadow, voxel_env_world.wesl plume_shape), a
// few steps along the ray.
// Pipeline: Bevy 0.20 forward, transparent pass, after the plumes' pass (plumes_pass.rs); depth test: at the unit's
// own surface or nearer (pulled a little toward the eye), no depth write. Bevy's mesh vertex shader (skinned soldiers
// bend with their bones).
// Target and budget: 12 steps over at most 32 plumes' bounding spheres, only on our units' pixels.

import bevy_pbr::render::forward_io::VertexOutput;
import bevy_pbr::render::view_transformations::{depth_ndc_to_view_z, view_z_to_depth_ndc};
import bevy_pbr::render::mesh_view_bindings::view;

// The twin's values (SmokeXrayParams in aids.rs, same order).
struct SmokeXrayParams {
    color: vec4<f32>,             // the flat colour, linear
    count: vec4<f32>,             // how many plumes (x); the smoke's opacity that gives the full colour (y)
    plumes: array<vec4<f32>, 192>, // three rows a plume (plumes.rs Plume::rows)
};
@group(3) @binding(0) var<uniform> p: SmokeXrayParams;

const STEPS: i32 = 12;
const EXT: f32 = 1.6;          // as post_fx_plumes.wesl PLUME_EXT
const PULL_M: f32 = 0.05;      // toward the eye, so the twin is not lost behind its own unit's depth

struct FragOut {
    @location(0) color: vec4<f32>,
    @builtin(frag_depth) depth: f32,
};

// A plume's bounding sphere (as post_fx_plumes.wesl plume_bound).
fn bound(i: u32) -> vec4<f32> {
    let a = p.plumes[i * 3u];
    let b = p.plumes[i * 3u + 1u];
    let c = p.plumes[i * 3u + 2u];
    if (b.y > 1.5) {
        let e = vec3<f32>(c.x, b.x, c.y);
        return vec4<f32>(a.xyz + e * 0.5, length(e) * 0.5 + a.w);
    }
    if (b.y > 0.5) {
        return a;
    }
    let side = a.w * 4.6 + length(c.xy) * 0.5;
    return vec4<f32>(a.xyz + vec3<f32>(c.x * 0.5, b.x * 0.5, c.y * 0.5), sqrt(b.x * b.x * 0.25 + side * side));
}

// A plume's smoke at a point without its noise.
fn shape(i: u32, x: vec3<f32>) -> f32 {
    let a = p.plumes[i * 3u];
    let b = p.plumes[i * 3u + 1u];
    let c = p.plumes[i * 3u + 2u];
    if (b.y > 1.5) {
        let e = vec3<f32>(c.x, b.x, c.y);
        let len = max(length(e), 1.0e-3);
        let dir = e / len;
        let rel = x - a.xyz;
        let d = length(rel - dir * clamp(dot(rel, dir), 0.0, len));
        return c.z * 0.5 * (1.0 - smoothstep(a.w * 0.25, a.w, d));
    }
    if (b.y > 0.5) {
        return c.z * 0.5 * (1.0 - smoothstep(a.w * 0.35, a.w, length(x - a.xyz)));
    }
    let hh = x.y - a.y;
    let tall = max(b.x, 0.1);
    if (hh < 0.0 || hh > tall) {
        return 0.0;
    }
    let up = hh / tall;
    let rr = a.w * (1.0 + select(2.8, -0.6, b.z > 0.5) * up);
    let d = length(x.xz - (a.xz + c.xy * up * up));
    return c.z * 0.5 * (1.0 - smoothstep(rr * 0.3, rr, d)) * (1.0 - smoothstep(0.7, 1.0, up));
}

@fragment
fn fragment(in: VertexOutput) -> FragOut {
    let n = min(u32(p.count.x), 64u);
    if (n == 0u) {
        discard;
    }
    let cam = view.world_position;
    let to = in.world_position.xyz - cam;
    let t_end = length(to);
    let rd = to / max(t_end, 1.0e-3);
    // the smoke's optical depth from the eye to this point of the unit
    var od = 0.0;
    for (var i = 0u; i < n; i++) {
        let s = bound(i);
        let oc = cam - s.xyz;
        let bb = dot(oc, rd);
        let disc = bb * bb - (dot(oc, oc) - s.w * s.w);
        if (disc <= 0.0) {
            continue;
        }
        let sq = sqrt(disc);
        let a = max(-bb - sq, 0.0);
        let b = min(-bb + sq, t_end);
        if (b <= a) {
            continue;
        }
        let ds = (b - a) / f32(STEPS);
        for (var k = 0; k < STEPS; k++) {
            od += shape(i, cam + rd * (a + ds * (f32(k) + 0.5))) * EXT * ds;
        }
    }
    let hidden = smoothstep(0.25, p.count.y, 1.0 - exp(-od));
    if (hidden < 0.02) {
        discard;
    }
    var out: FragOut;
    out.color = vec4<f32>(p.color.rgb, hidden);
    out.depth = view_z_to_depth_ndc(min(depth_ndc_to_view_z(in.position.z) + PULL_M, -0.05));
    return out;
}
