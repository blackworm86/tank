// voxel_env_world.wgsl: the voxel world of Rustline Commander, drawn by ray marching a brickmap.
//
// Author: Rustline Commander port (production/porting-plan.md P1), rewritten from the voxel spike's voxel.wgsl
// (prototypes/rustline-voxel-spike-2026-11-27, DESIGN.md section 3).
// Purpose: for each pixel of the world's box (drawn from its back faces by VoxelMaterial, src/presentation/
// voxel_render.rs), a ray from the camera crosses the grid of 8^3-voxel cells, leaping empty space by the skip distance
// each empty cell stores, then the voxels of each brick it meets. The hit is shaded by the sun with a shadow ray, the
// ambient and a per-voxel variation; under water the bottom shows through; fog by distance. Colour and depth are
// written, so Bevy meshes in the same pass hide the voxels and are hidden by them.
// Pipeline: Bevy 0.20 forward, main opaque pass; Vulkan or DX12. Plain WGSL: Bevy passes it through untouched, so the
// bindings are declared here by hand and must match VoxelParams in voxel_render.rs.
// Target and budget: GTX 1080 Ti at 1920x1080; primary rays and shadows <= 6 ms of GPU (the spike measured p99
// 2.47 ms for the same work, SPIKE-NOTE.md). No quality tiers and no variants yet: one entry point.
//
// Exception to .claude/rules/shader-code.md, recorded by ADR-0001 (Decision 4, the renderer is a ray marcher): the
// rules "no texture reads inside loops" and "avoid dynamic branching" cannot hold here. Ray marching IS a loop of
// texture reads that stops at the first hit; the loops are bounded (MAX cell steps from the uniform, BRICK_STEPS per
// brick) and the branches follow the data the ray meets.

// The first fields of Bevy's view uniform (bevy_render ViewUniform, group 0 binding 0); only these are read.
struct View {
    clip_from_world: mat4x4<f32>,
    unjittered_clip_from_world: mat4x4<f32>,
    world_from_clip: mat4x4<f32>,
    world_from_view: mat4x4<f32>,
    view_from_world: mat4x4<f32>,
    clip_from_view: mat4x4<f32>,
    view_from_clip: mat4x4<f32>,
    world_position: vec3<f32>,
    exposure: f32,
};
@group(0) @binding(0) var<uniform> view: View;

// The world's values (VoxelParams in voxel_render.rs, same order).
struct VoxelParams {
    dims: vec4<u32>,     // world size in voxels (xyz), brick side (w)
    cdims: vec4<u32>,    // grid size in cells (xyz), the most cell steps of a ray (w)
    atlas: vec4<u32>,    // atlas size in bricks (xyz)
    scale: vec4<f32>,    // voxel side in metres (x), ambient (y), per-voxel variation (z), shadows on 1 / off 0 (w)
    sun: vec4<f32>,      // direction towards the sun (xyz)
    fog: vec4<f32>,      // fog colour, linear (rgb); fog start in voxels (w)
    fog_end: vec4<f32>,  // fog end in voxels (x)
    water: vec4<f32>,    // water material id (x, 0 = none), clearest share (y), absorption a voxel of depth (z)
    palette: array<vec4<f32>, 256>, // linear colour per material id
};
@group(3) @binding(0) var grid: texture_3d<u32>;   // one encoded cell a texel: tag in the top 2 bits
@group(3) @binding(1) var atlas: texture_3d<u32>;  // bricks: material (r), damage (g)
@group(3) @binding(2) var<uniform> p: VoxelParams;

struct FragIn {
    @builtin(position) frag_coord: vec4<f32>,
    @location(0) world_position: vec4<f32>,
};

struct FragOut {
    @location(0) color: vec4<f32>,
    @builtin(frag_depth) depth: f32,
};

// The cell encoding of src/world/brickmap.rs: the tag in the top 2 bits, the value in the low 30.
const TAG_SHIFT: u32 = 30u;
const LOW: u32 = 0x3fffffffu;
const TAG_EMPTY: u32 = 0u;
const TAG_UNIFORM: u32 = 1u;
// Brick side in voxels (brickmap.rs B).
const BRICK: f32 = 8.0;
const BRICK_I: i32 = 8;
// A ray crosses at most 8 + 8 + 8 voxels of a brick.
const BRICK_STEPS: i32 = 24;
// How far past a boundary a ray is nudged, in voxels, so it lands inside the next cell.
const EPS: f32 = 1e-4;
// How far off its face a shadow ray starts, in voxels, so it does not hit its own voxel.
const SHADOW_LIFT: f32 = 0.01;
// The smallest ray component the DDA divides by.
const MIN_DIR: f32 = 1e-7;
// Damage darkens a voxel by up to this share at 255.
const CRACK_DARKEN: f32 = 0.5;
// The hash of a voxel position: three large primes, then two rounds of mixing.
const HASH_PX: u32 = 73856093u;
const HASH_PY: u32 = 19349663u;
const HASH_PZ: u32 = 83492791u;
const HASH_MIX: u32 = 1274126177u;
// Distance given to a ray that leaves the world under the water: the bottom is out of sight.
const NO_BOTTOM: f32 = 1.0e4;

struct Hit {
    hit: bool,
    t: f32,          // distance along the ray, in voxels
    mat: u32,
    dmg: u32,
    axis: u32,       // the axis of the face the ray came in through
    vox: vec3<i32>,
};

fn no_hit() -> Hit {
    return Hit(false, 0.0, 0u, 0u, 0u, vec3<i32>(0));
}

// A stable pseudo-random value in [0, 1] for a voxel position.
fn hash3(v: vec3<i32>) -> f32 {
    var h = (u32(v.x) * HASH_PX) ^ (u32(v.y) * HASH_PY) ^ (u32(v.z) * HASH_PZ);
    h = (h ^ (h >> 13u)) * HASH_MIX;
    h = h ^ (h >> 16u);
    return f32(h & 0xffffu) / 65535.0;
}

// Index of the smallest component.
fn argmin3(v: vec3<f32>) -> u32 {
    if (v.x <= v.y && v.x <= v.z) { return 0u; }
    if (v.y <= v.z) { return 1u; }
    return 2u;
}

// A direction with no zero component (the DDA divides by each).
fn safe_dir(d: vec3<f32>) -> vec3<f32> {
    return select(d, vec3<f32>(MIN_DIR), abs(d) < vec3<f32>(MIN_DIR));
}

// The voxels of one brick, from where the ray enters the cell to where it leaves. Material `skip` counts as air (the
// ray under the water's surface; 0 = nothing skipped).
fn march_brick(ro: vec3<f32>, rd: vec3<f32>, inv: vec3<f32>, t_in: f32, cell: vec3<i32>, b: u32, axis_in: u32, skip: u32) -> Hit {
    let lo = cell * BRICK_I;
    let hi = lo + vec3<i32>(BRICK_I - 1);
    var vox = clamp(vec3<i32>(floor(ro + rd * (t_in + EPS))), lo, hi);
    let stp = vec3<i32>(sign(rd));
    let tdelta = abs(inv);
    var tmax = (vec3<f32>(vox) + select(vec3<f32>(0.0), vec3<f32>(1.0), rd > vec3<f32>(0.0)) - ro) * inv;
    let ad = p.atlas.xyz;
    let slot = vec3<i32>(vec3<u32>(b % ad.x, (b / ad.x) % ad.y, b / (ad.x * ad.y))) * BRICK_I;
    var t = t_in;
    var axis = axis_in;
    for (var k = 0; k < BRICK_STEPS; k++) {
        let texel = textureLoad(atlas, slot + (vox - lo), 0);
        if (texel.r != 0u && texel.r != skip) {
            return Hit(true, t, texel.r, texel.g, axis, vox);
        }
        axis = argmin3(tmax);
        if (axis == 0u) {
            t = tmax.x; vox.x += stp.x; tmax.x += tdelta.x;
        } else if (axis == 1u) {
            t = tmax.y; vox.y += stp.y; tmax.y += tdelta.y;
        } else {
            t = tmax.z; vox.z += stp.z; tmax.z += tdelta.z;
        }
        if (any(vox < lo) || any(vox > hi)) {
            break;
        }
    }
    return no_hit();
}

// The whole ray: into the world's box, then cell by cell (leaping empty space), into the bricks it meets.
fn trace(ro: vec3<f32>, rd: vec3<f32>, skip: u32) -> Hit {
    let inv = 1.0 / rd;
    let dims = vec3<f32>(p.dims.xyz);
    let ta = (vec3<f32>(0.0) - ro) * inv;
    let tb = (dims - ro) * inv;
    let tn = min(ta, tb);
    let tf = max(ta, tb);
    var t = max(max(tn.x, max(tn.y, tn.z)), 0.0);
    let t_far = min(tf.x, min(tf.y, tf.z));
    if (t >= t_far) {
        return no_hit();
    }
    var axis = 0u;
    if (tn.y >= tn.x && tn.y >= tn.z) { axis = 1u; } else if (tn.z >= tn.x && tn.z >= tn.y) { axis = 2u; }
    let cmax = vec3<i32>(p.cdims.xyz) - vec3<i32>(1);
    let up = rd > vec3<f32>(0.0);
    for (var i = 0u; i < p.cdims.w; i++) {
        if (t >= t_far) {
            break;
        }
        let pos = ro + rd * (t + EPS);
        let cell = clamp(vec3<i32>(floor(pos / BRICK)), vec3<i32>(0), cmax);
        let v = textureLoad(grid, cell, 0).r;
        let tag = v >> TAG_SHIFT;
        var lo = vec3<f32>(cell) * BRICK;
        var hi = lo + vec3<f32>(BRICK);
        if (tag == TAG_EMPTY) {
            // No solid cell within (skip - 1) cells: leap out of that whole cube.
            let s = f32(max(v & LOW, 1u) - 1u) * BRICK;
            lo -= vec3<f32>(s);
            hi += vec3<f32>(s);
        } else if (tag == TAG_UNIFORM) {
            if ((v & LOW) != skip) {
                let vox = clamp(vec3<i32>(floor(pos)), cell * BRICK_I, cell * BRICK_I + vec3<i32>(BRICK_I - 1));
                return Hit(true, t, v & LOW, 0u, axis, vox);
            }
            // A cell all of the skipped material: crossed like air, without a leap.
        } else {
            let h = march_brick(ro, rd, inv, t, cell, v & LOW, axis, skip);
            if (h.hit) {
                return h;
            }
        }
        let te = (select(lo, hi, up) - ro) * inv;
        axis = argmin3(te);
        t = max(te[axis], t + EPS);
    }
    return no_hit();
}

// The colour of a hit: the material's, lit by the sun (with its shadow ray) and the ambient, varied per voxel and
// darkened by damage.
fn shade(ro: vec3<f32>, rd: vec3<f32>, h: Hit) -> vec3<f32> {
    let sgn = -sign(rd);
    let n = vec3<f32>(
        select(0.0, sgn.x, h.axis == 0u),
        select(0.0, sgn.y, h.axis == 1u),
        select(0.0, sgn.z, h.axis == 2u),
    );
    let ambient = p.scale.y;
    var lambert = max(dot(n, p.sun.xyz), 0.0);
    // Shadow: a second ray from just off the lit face towards the sun; anything solid blocks it, water lets the light
    // through. Faces turned away from the sun skip it.
    if (p.scale.w > 0.5 && lambert > 0.0) {
        let s = trace(ro + rd * h.t + n * SHADOW_LIFT, safe_dir(p.sun.xyz), u32(p.water.x));
        lambert = select(lambert, 0.0, s.hit);
    }
    let lit = ambient + (1.0 - ambient) * lambert;
    let vary = 1.0 + (hash3(h.vox) - 0.5) * 2.0 * p.scale.z;
    let crack = 1.0 - CRACK_DARKEN * f32(h.dmg) / 255.0;
    return p.palette[h.mat].rgb * lit * vary * crack;
}

@fragment
fn fragment(in: FragIn) -> FragOut {
    let vm = p.scale.x;
    let cam = view.world_position;
    let rd = safe_dir(normalize(in.world_position.xyz - cam));
    let ro = cam / vm;
    let h = trace(ro, rd, 0u);
    if (!h.hit) {
        discard; // the sky: the clear colour shows
    }
    var c = shade(ro, rd, h);
    // Water: its surface over what lies under it, more opaque the deeper the water.
    let water = u32(p.water.x);
    if (water != 0u && h.mat == water) {
        let o2 = ro + rd * (h.t + EPS);
        let below = trace(o2, rd, water);
        var under = p.fog.rgb;
        var depth = NO_BOTTOM;
        if (below.hit) {
            under = shade(o2, rd, below);
            depth = below.t;
        }
        let a = max(p.water.y, 1.0 - exp(-depth * p.water.z));
        c = mix(under, c, a);
    }
    c = mix(c, p.fog.rgb, smoothstep(p.fog.w, p.fog_end.x, h.t));
    let clip = view.clip_from_world * vec4<f32>((ro + rd * h.t) * vm, 1.0);
    var out: FragOut;
    out.color = vec4<f32>(c, 1.0);
    out.depth = clip.z / clip.w;
    return out;
}
