// post_fx_plumes.wesl: fire and smoke drawn over the map and the units (presentation/plumes_pass.rs; reports/Fuoco e fumo realistici.md).
//
// Author: Rustline Commander (fire and smoke prototype).
// Purpose: after the map, the units and the transparent things are drawn, a fullscreen pass reads the depth of what
// each pixel shows and marches the plumes from the eye to it, so smoke in front of a tank or a man covers him and smoke
// behind him stays behind. Each plume a column widening as it rises and bent by the wind, or a ball; its smoke a 3D
// noise scrolled upward as fast as it is hot, black or white by its albedo, lit by the sun through the thickness of the
// plume on the sun's side and by its own fire from below; its heat glowing with a blackbody colour.
// Pipeline: Core3d, after the transmissive pass (the units) and before the transparent one (our units' green twins in
// the smoke, spatial_unit_smoke_xray.wesl, come after); blends light + what is behind × transmittance.
// Target and budget: only the pixels whose ray meets a plume's bounding sphere march; the lab's worst case (8 fires,
// 3 blasts, the jet) stays under 1 ms at 1280x720 on a GTX 1080 Ti.

import bevy_core_pipeline::fullscreen_vertex_shader::FullscreenVertexOutput;

// The pass's values (PlumeView in plumes_pass.rs, same order).
struct PlumeView {
    world_from_clip: mat4x4<f32>,
    cam: vec4<f32>,        // the eye, metres (xyz); time, seconds (w)
    sun: vec4<f32>,        // direction towards the sun (xyz)
    sun_light: vec4<f32>,  // the sun's light, linear (rgb)
    hemi_sky: vec4<f32>,   // the light from the sky, linear (rgb)
    count: vec4<f32>,      // how many plumes (x); the pixel filter's block side, pixels (y); its grid's shift (zw)
    plumes: array<vec4<f32>, 192>, // three rows a plume (see plume_at)
};
@group(0) @binding(0) var depth_tex: texture_depth_2d;
@group(0) @binding(1) var<uniform> pv: PlumeView;

const HASH_PX: u32 = 374761393u;
const HASH_PZ: u32 = 668265263u;
const HASH_PS: u32 = 1442695041u;
const HASH_MIX: u32 = 1274126177u;
const PLUME_EXT: f32 = 1.6;        // extinction a metre of smoke at density 1
const PLUME_STEP_M: f32 = 0.8;
const IGN_K: vec3<f32> = vec3<f32>(0.06711056, 0.00583715, 52.9829189);
const BALL_LUMP_MIN: f32 = 0.7;     // a ball's radius, its smallest and largest share where its surface sinks and swells
const BALL_LUMP_MAX: f32 = 1.45;
const PLUME_STEPS: i32 = 48;        // the most samples a ray takes
const PLUME_STEP_MIN_M: f32 = 0.1;  // the finest step, for the jet's thin stream
const PLUME_STEP_PER_R: f32 = 0.45; // a ball's or a stroke's step: this share of its radius
const MAX_PLUMES: u32 = 64u;
const FIRE_GLOW: f32 = 4.5;        // the flames' light a metre at heat 1
const SMOKE_BLACK: vec3<f32> = vec3<f32>(0.03, 0.028, 0.026);
const SMOKE_WHITE: vec3<f32> = vec3<f32>(0.8, 0.8, 0.78);
// The gas cannon's gas (the Studio's sheet m52): a plume whose albedo is GAS_ALBEDO_FROM or more is gas, its whiteness
// the rest, its smoke tinted this sickly yellow-green and glowing faintly of its own (plumes.rs GAS_ALBEDO).
const GAS_ALBEDO_FROM: f32 = 2.0;
const GAS_TINT: vec3<f32> = vec3<f32>(0.78, 1.0, 0.32);
const GAS_GLOW: vec3<f32> = vec3<f32>(0.09, 0.16, 0.02);
const FIRE_UNDER: vec3<f32> = vec3<f32>(1.0, 0.42, 0.1);
const HASH_PY: u32 = 2246822519u;

// js/world.js hash2: a stable value in [0, 1) for an integer point and a seed.
fn hash2(x: i32, z: i32, s: i32) -> f32 {
    var h = u32(x) * HASH_PX + u32(z) * HASH_PZ + u32(s) * HASH_PS;
    h = (h ^ (h >> 13u)) * HASH_MIX;
    h = h ^ (h >> 16u);
    return f32(h) / 4294967296.0;
}

fn hash3(q: vec3<i32>, s: i32) -> f32 {
    var h = u32(q.x) * HASH_PX + u32(q.z) * HASH_PZ + u32(q.y) * HASH_PY + u32(s) * HASH_PS;
    h = (h ^ (h >> 13u)) * HASH_MIX;
    h = h ^ (h >> 16u);
    return f32(h) / 4294967296.0;
}

fn vnoise3(q: vec3<f32>, s: i32) -> f32 {
    let i = vec3<i32>(floor(q));
    let f = q - floor(q);
    let u = f * f * (3.0 - 2.0 * f);
    let x00 = mix(hash3(i, s), hash3(i + vec3<i32>(1, 0, 0), s), u.x);
    let x10 = mix(hash3(i + vec3<i32>(0, 1, 0), s), hash3(i + vec3<i32>(1, 1, 0), s), u.x);
    let x01 = mix(hash3(i + vec3<i32>(0, 0, 1), s), hash3(i + vec3<i32>(1, 0, 1), s), u.x);
    let x11 = mix(hash3(i + vec3<i32>(0, 1, 1), s), hash3(i + vec3<i32>(1, 1, 1), s), u.x);
    return mix(mix(x00, x10, u.y), mix(x01, x11, u.y), u.z);
}

fn fbm3(q: vec3<f32>, s: i32) -> f32 {
    return vnoise3(q, s) * 0.62 + vnoise3(q * 2.37 + vec3<f32>(17.1), s) * 0.38;
}

// Heat 0 (cold) .. 1.5 (white-hot) to the light it gives.
fn blackbody(t: f32) -> vec3<f32> {
    let a = vec3<f32>(0.45, 0.03, 0.0);
    let b = vec3<f32>(1.0, 0.28, 0.02);
    let c = vec3<f32>(1.0, 0.68, 0.22);
    let d = vec3<f32>(1.0, 0.93, 0.78);
    if (t < 0.4) {
        return a * (t / 0.4);
    }
    if (t < 0.75) {
        return mix(a, b, (t - 0.4) / 0.35);
    }
    if (t < 1.1) {
        return mix(b, c, (t - 0.75) / 0.35);
    }
    return mix(c, d, clamp((t - 1.1) / 0.4, 0.0, 1.0));
}

// A plume's bounding sphere: middle (xyz) and radius (w), metres.
fn plume_bound(i: u32) -> vec4<f32> {
    let a = pv.plumes[i * 3u];
    let b = pv.plumes[i * 3u + 1u];
    let c = pv.plumes[i * 3u + 2u];
    if (b.y > 1.5) {
        // a stroke: from its start (xyz) to start + (c.x, b.x, c.y)
        let e = vec3<f32>(c.x, b.x, c.y);
        return vec4<f32>(a.xyz + e * 0.5, length(e) * 0.5 + a.w);
    }
    if (b.y > 0.5) {
        return vec4<f32>(a.xyz, a.w * BALL_LUMP_MAX);
    }
    let side = a.w * 4.6 + length(c.xy) * 0.5;
    return vec4<f32>(a.xyz + vec3<f32>(c.x * 0.5, b.x * 0.5, c.y * 0.5), sqrt(b.x * b.x * 0.25 + side * side));
}

// A plume at a point (metres), time `t`: its smoke's density (x), its heat (y), the plume's thickness toward the sun
// (z, metres) and how high up the plume the point is (w, 0 at its foot).
fn plume_at(i: u32, x: vec3<f32>, t: f32) -> vec4<f32> {
    let a = pv.plumes[i * 3u];
    let b = pv.plumes[i * 3u + 1u];
    let c = pv.plumes[i * 3u + 2u];
    let heat = b.z;
    var shape = 0.0;
    var core = 0.0;
    var thick = 0.0;
    var up = 0.5;
    var q = x;
    if (b.y > 1.5) {
        // a stroke of burning fuel: a tube round the segment, its noise running along it fast
        let r = a.w;
        let e = vec3<f32>(c.x, b.x, c.y);
        let len = max(length(e), 1.0e-3);
        let dir = e / len;
        let rel = x - a.xyz;
        let s = clamp(dot(rel, dir), 0.0, len);
        let d = length(rel - dir * s);
        if (d > r) {
            return vec4<f32>(0.0);
        }
        shape = 1.0 - smoothstep(r * 0.25, r, d);
        core = 1.0 - smoothstep(0.0, r * 0.8, d);
        thick = r;
        q = (rel - dir * t * 9.0) * (2.2 / max(r, 0.3));
        let n = fbm3(q + vec3<f32>(c.w * 3.7), i32(c.w * 7.0));
        let dens = c.z * shape * smoothstep(0.35, 0.65, n + shape * 0.2);
        let temp = heat * core * smoothstep(0.2, 0.7, n + core * 0.45) * 1.3;
        return vec4<f32>(dens, temp, thick, 0.2);
    }
    if (b.y > 0.5) {
        let r = a.w;
        let rel = x - a.xyz;
        // a cauliflower, not a sphere: the radius swells and sinks with a slow noise over the ball's surface
        let lump = mix(BALL_LUMP_MIN, BALL_LUMP_MAX, vnoise3(rel / max(r, 0.5) * 1.3 + vec3<f32>(c.w * 5.1, -t * 0.4, 0.0), i32(c.w * 3.0)));
        let d = length(rel) / lump;
        if (d > r) {
            return vec4<f32>(0.0);
        }
        shape = 1.0 - smoothstep(r * 0.4, r, d);
        core = 1.0 - smoothstep(0.0, r * 0.7, d);
        let o = dot(rel, pv.sun.xyz);
        thick = max(sqrt(max(r * r - (d * d - o * o), 0.0)) - o, 0.0);
        q = rel / max(r, 0.5) * 1.7 + vec3<f32>(0.0, -t * 0.7, 0.0);
    } else {
        let hh = x.y - a.y;
        let tall = max(b.x, 0.1);
        if (hh < -0.3 || hh > tall) {
            return vec4<f32>(0.0);
        }
        up = clamp(hh / tall, 0.0, 1.0);
        let axis = a.xz + c.xy * up * up;
        let grow = select(2.8, -0.6, heat > 0.5);
        let wob = 0.8 + 0.4 * vnoise3(vec3<f32>(a.x * 0.1, hh * 0.25 - t * 0.6, a.z * 0.1), i32(c.w * 5.0));
        let rr = a.w * (1.0 + grow * up) * wob;
        let off = x.xz - axis;
        let d = length(off);
        if (d > rr) {
            return vec4<f32>(0.0);
        }
        shape = (1.0 - smoothstep(rr * 0.3, rr, d)) * (1.0 - smoothstep(0.7, 1.0, up)) * smoothstep(-0.3, 0.3, hh);
        core = (1.0 - smoothstep(0.0, rr * 0.9, d)) * exp(-2.6 * up);
        let flat_sun = max(length(pv.sun.xz), 0.2);
        let o = dot(off, pv.sun.xz / flat_sun);
        thick = max(sqrt(max(rr * rr - (d * d - o * o), 0.0)) - o, 0.0) / flat_sun;
        let rise = 1.2 + 3.5 * heat;
        q = vec3<f32>(x.x, x.y - t * rise, x.z) * (0.85 + 0.5 * min(heat, 1.0));
        if (heat > 0.5) {
            // flames: tongues, the noise stretched upward and rising fast
            q = vec3<f32>(x.x * 1.6, (x.y - t * rise * 1.4) * 0.6, x.z * 1.6);
        }
    }
    let n = fbm3(q + vec3<f32>(c.w * 3.7), i32(c.w * 7.0));
    let dens = c.z * shape * smoothstep(0.38, 0.62, n + shape * 0.22);
    var temp = heat * core * smoothstep(0.25, 0.75, n + core * 0.35) * 1.25;
    if (b.y > 0.5) {
        // a fireball burns through its whole body, in turbulent tongues, not only at its middle
        temp = heat * shape * smoothstep(0.35, 0.75, n + core * 0.3) * 1.3;
    }
    return vec4<f32>(dens, temp, thick, up);
}

// What the plumes give along a ray from `ro_m` (metres) on `rd` up to `t_end` metres: their light (rgb) and how much
// of what lies behind still shows through (w).
fn plumes_march(ro_m: vec3<f32>, rd: vec3<f32>, t_end: f32, frag_xy: vec2<f32>) -> vec4<f32> {
    let n = min(u32(pv.count.x), MAX_PLUMES);
    if (n == 0u) {
        return vec4<f32>(0.0, 0.0, 0.0, 1.0);
    }
    // only the plumes this ray passes through: their index and their stretch of the ray
    var hit: array<u32, 64>;
    var span: array<vec2<f32>, 64>;
    var fine: array<f32, 64>;      // the step this plume wants
    var m = 0u;
    var t0 = 1.0e9;
    var t1 = -1.0e9;
    for (var i = 0u; i < n; i++) {
        let s = plume_bound(i);
        let oc = ro_m - s.xyz;
        let bb = dot(oc, rd);
        let disc = bb * bb - (dot(oc, oc) - s.w * s.w);
        if (disc > 0.0) {
            let sq = sqrt(disc);
            if (-bb + sq > 0.0 && -bb - sq < t_end) {
                hit[m] = i;
                span[m] = vec2<f32>(-bb - sq, -bb + sq);
                // balls and strokes are small: step a share of their radius; a column the usual step
                let kind = pv.plumes[i * 3u + 1u].y;
                fine[m] = select(PLUME_STEP_M, clamp(pv.plumes[i * 3u].w * PLUME_STEP_PER_R, PLUME_STEP_MIN_M, PLUME_STEP_M), kind > 0.5);
                m++;
                t0 = min(t0, -bb - sq);
                t1 = max(t1, -bb + sq);
            }
        }
    }
    t0 = max(t0, 0.0);
    t1 = min(t1, t_end);
    if (t1 <= t0) {
        return vec4<f32>(0.0, 0.0, 0.0, 1.0);
    }
    // the march skips the gaps between the plumes and steps as finely as the plumes it is in want
    // interleaved gradient noise: an even spread of the first step from pixel to pixel, which reads as a fine
    // texture rather than as grain (Jimenez 2014)
    let jitter = fract(IGN_K.z * fract(dot(frag_xy, IGN_K.xy)));
    var tt = t0;
    var first = true;
    var tr = 1.0;
    var light = vec3<f32>(0.0);
    let time = pv.cam.w;
    for (var k = 0; k < PLUME_STEPS; k++) {
        var ds = PLUME_STEP_M;
        var inside = false;
        var next = 1.0e9;
        for (var j = 0u; j < m; j++) {
            if (tt >= span[j].x && tt <= span[j].y) {
                inside = true;
                ds = min(ds, fine[j]);
            } else if (span[j].x > tt) {
                next = min(next, span[j].x);
            }
        }
        if (!inside) {
            if (next >= t1) {
                break;
            }
            tt = next;
            continue;
        }
        if (first) {
            tt += ds * jitter;
            first = false;
        }
        if (tt >= t1) {
            break;
        }
        let x = ro_m + rd * tt;
        var dens = 0.0;
        var temp = 0.0;
        var lit = 0.0;
        var white = 0.0;
        var under = 0.0;
        var gas = 0.0;
        for (var j = 0u; j < m; j++) {
            if (tt < span[j].x || tt > span[j].y) {
                continue;
            }
            let i = hit[j];
            let v = plume_at(i, x, time);
            if (v.x <= 0.0 && v.y <= 0.0) {
                continue;
            }
            let row = pv.plumes[i * 3u + 1u];
            dens += v.x;
            temp = max(temp, v.y);
            lit += v.x * exp(-PLUME_EXT * pv.plumes[i * 3u + 2u].z * 0.45 * v.z);
            // gas: the tint's share, and its own whiteness (step() and not a branch)
            let is_gas = step(GAS_ALBEDO_FROM, row.w);
            white += v.x * (row.w - GAS_ALBEDO_FROM * is_gas);
            gas += v.x * is_gas;
            under += v.x * min(row.z, 1.0) * (1.0 - v.w);
        }
        if (dens > 1.0e-4 || temp > 1.0e-3) {
            let w = 1.0 / max(dens, 1.0e-4);
            let smoke = mix(SMOKE_BLACK, SMOKE_WHITE, white * w) * mix(vec3<f32>(1.0), GAS_TINT, gas * w);
            let l = pv.sun_light.rgb * max(pv.sun.y, 0.0) * 1.6 * (lit * w) + pv.hemi_sky.rgb * mix(0.3, 0.9, white * w) + FIRE_UNDER * min(under * w, 1.0) * 0.9;
            let st = exp(-dens * PLUME_EXT * ds);
            light += tr * (smoke * l * (1.0 - st) + GAS_GLOW * (gas * w) * (1.0 - st) + blackbody(temp) * temp * FIRE_GLOW * ds);
            tr *= st * exp(-temp * 0.25 * ds);
            if (tr < 0.02) {
                break;
            }
        }
        tt += ds;
    }
    return vec4<f32>(light, tr);
}

/// How far the eye sees through pixel `px` along the ray of `ndc`: what was drawn there, or the sky.
fn seen_to(px: vec2<f32>, ndc: vec2<f32>, cam: vec3<f32>) -> f32 {
    let size = vec2<i32>(textureDimensions(depth_tex));
    let d = textureLoad(depth_tex, clamp(vec2<i32>(px), vec2<i32>(0), size - 1), 0);
    if (d > 1.0e-7) {
        let q = pv.world_from_clip * vec4<f32>(ndc, d, 1.0);
        return length(q.xyz / q.w - cam);
    }
    return 400.0;
}

@fragment
fn fragment(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let size = vec2<f32>(textureDimensions(depth_tex));
    // the pixel filter on (count.y: its block side): the whole block marches the ray of its middle pixel, so the smoke
    // goes in blocks with the units; only a pixel whose own thing stands well in front of the middle's stops sooner
    let nb = pv.count.y;
    var px = in.position.xy;
    if (nb > 1.5) {
        px = (floor((in.position.xy + pv.count.zw) / nb) + 0.5) * nb - pv.count.zw;
    }
    let uv = px / size;
    let ndc = vec2<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0);
    let near = pv.world_from_clip * vec4<f32>(ndc, 1.0, 1.0);
    let cam = pv.cam.xyz;
    let rd = normalize(near.xyz / near.w - cam);
    var t_end = seen_to(px, ndc, cam);
    if (nb > 1.5) {
        let own_ndc = vec2<f32>(in.uv.x * 2.0 - 1.0, 1.0 - in.uv.y * 2.0);
        let own = seen_to(in.position.xy, own_ndc, cam);
        if (own < t_end - 0.5) {
            t_end = own;
        }
    }
    return plumes_march(cam, rd, t_end, px);
}
