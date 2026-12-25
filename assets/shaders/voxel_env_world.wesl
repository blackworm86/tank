// voxel_env_world.wesl: the voxel world of Rustline Commander, drawn by ray marching a brickmap.
//
// Author: Rustline Commander port (production/porting-plan.md P1), rewritten from the voxel spike's voxel.wgsl
// (prototypes/rustline-voxel-spike-2026-11-27, DESIGN.md section 3).
// Purpose: for each pixel of the world's box (drawn from its back faces by VoxelMaterial, src/presentation/
// voxel_render.rs), a ray from the camera crosses the grid of 8^3-voxel cells, leaping empty space by the skip distance
// each empty cell stores, then the voxels of each brick it meets. The hit is lit as three.js lights the JS's Lambert
// voxels (a hemisphere and a sun, with a shadow ray here) and shaded per face as js/view.js buildChunkGeo bakes its
// vertex colours (visual parity V1); what is built weathers as js/structs.js structWeatherShader weathers it (visual
// parity V5, rules A4/A7: plaster flaking, rust, grey wood, streaks, dust, dirt at the foot, from where the point is and
// what it is made of); under water the bottom shows through; fog by distance; then the fog of war from a texture of
// one texel a 1 m cell, read nearest (design/fog-of-war.md): never seen solid black, what is built there not even
// met by the ray (no black silhouette over land behind it), memory desaturated, darker and cold, a light line one
// voxel wide on the seen side of the edge with memory when `fog_edge` asks for it. Colour and depth are written, so Bevy
// meshes in the same pass hide the voxels and are hidden by them. The weathering costs about 110 hashes a pixel of
// something built, once per hit (not per step of the ray).
// Pipeline: Bevy 0.20 forward, main opaque pass; Vulkan or DX12. WESL: the view, the lights and the directional shadow
// come from Bevy's own modules (visual parity V2: Bevy's meshes cast their shadow on the voxels); the material's
// bindings are declared here by hand and must match VoxelParams in voxel_render.rs.
// Target and budget: GTX 1080 Ti at 1920x1080; primary rays and shadows <= 6 ms of GPU (the spike measured p99
// 2.47 ms for the same work, SPIKE-NOTE.md). No quality tiers and no variants yet: one entry point.
//
// Exception to .claude/rules/shader-code.md, recorded by ADR-0001 (Decision 4, the renderer is a ray marcher): the
// rules "no texture reads inside loops" and "avoid dynamic branching" cannot hold here. Ray marching IS a loop of
// texture reads that stops at the first hit; the loops are bounded (MAX cell steps from the uniform, BRICK_STEPS per
// brick) and the branches follow the data the ray meets.

import bevy_pbr::render::mesh_view_bindings::{view, lights, globals};
import bevy_pbr::render::mesh_view_types::DIRECTIONAL_LIGHT_FLAGS_SHADOWS_ENABLED_BIT;
import bevy_pbr::render::shadows::fetch_directional_shadow;

// The world's values (VoxelParams in voxel_render.rs, same order).
struct VoxelParams {
    dims: vec4<u32>,     // world size in voxels (xyz), brick side (w)
    cdims: vec4<u32>,    // grid size in cells (xyz), the most cell steps of a ray (w)
    atlas: vec4<u32>,    // atlas size in bricks (xyz)
    scale: vec4<f32>,    // voxel side in metres (x), per-voxel jitter (y), height tint (z), shadows on 1 / off 0 (w)
    sun: vec4<f32>,      // direction towards the sun (xyz), water level in voxels (w)
    sun_light: vec4<f32>,   // the sun's light, linear, x strength / pi (rgb): three.js Lambert
    hemi_sky: vec4<f32>,    // the hemisphere light from above, linear, x strength / pi (rgb)
    hemi_ground: vec4<f32>, // ... and from below
    face: vec4<f32>,     // ground sides (x), cliff rim (y), cliff foot (z), cliff height in voxels (w)
    fog: vec4<f32>,      // fog colour, linear (rgb); fog start in voxels (w)
    fog_end: vec4<f32>,  // fog end in voxels (x); the pixel filter asks for the built mask in alpha, 1 / 0 (y); the
                         // ramps on, 1 / 0 (z, ramps_tex); the development view of who drew each pixel, 1 / 0 (w,
                         // who_drew; voxel_render.rs TERRAIN_VIEW_ENV)
    water: vec4<f32>,    // water material id (x, 0 = none), clearest share (y), absorption a voxel of depth (z)
    palette: array<vec4<f32>, 256>, // linear colour per material id (rgb); its tag (w): 1 natural ground, 2 + the JS
                                    // fine material index for what is built, 0 water and the ids not defined
    lamps: array<vec4<f32>, 8>,     // blasts' and fires' lights, two rows each: where (xyz, metres), reach (w); light (rgb)
    weather: vec4<f32>,     // V5: wear (x), rust (y), streaks (z), grime at the foot (w)
    weather_b: vec4<f32>,   // ... each cell's variation (x), plaster flaking (y), dullness (z), foot texel in metres (w)
    brick_under: vec4<f32>, // the brick under flaked plaster, linear (rgb)
    dust: vec4<f32>,        // the dust on what faces up, linear (rgb)
    soot: vec4<f32>,        // A4: how black a wall over scorched ground goes (x), the scorch texel in metres (y);
                            // snow on what is built (z, 1 in the lands that have it)
    war: vec4<f32>,         // the fog of war (fog_view.rs FogParams): cell metres (x), memory dim (y), memory
                            // desaturation (z), how black the never seen (w)
    war_tint: vec4<f32>,    // memory tint (rgb), the edge line's lightening (w, 0: none)
    plumes: array<vec4<f32>, 192>, // presentation/plumes.rs: three rows a plume (see plume_at)
    plume_n: vec4<f32>,     // how many plumes (x)
    marks: vec4<f32>,       // tread marks (treads.rs): now, s (x), fade, s (y), texel, m (z; 0 none), how dark (w)
};
@group(3) @binding(0) var grid: texture_3d<u32>;   // one encoded cell a texel: tag in the top 2 bits
@group(3) @binding(1) var atlas: texture_3d<u32>;  // bricks: material (r), damage (g)
@group(3) @binding(2) var<uniform> p: VoxelParams;
@group(3) @binding(3) var foot: texture_2d<f32>;   // where the foot of what is built stands, metres (V5)
@group(3) @binding(4) var scorch: texture_2d<f32>; // how burnt the ground is, 0..1 (A4, js/world.js world.scorch)
@group(3) @binding(5) var war: texture_2d<f32>;    // the fog of war by 1 m cell: never 0, memory one half, seen 1
@group(3) @binding(6) var marks: texture_2d<f32>;  // tread marks: when marked, s (r, 0 never), the way it drove (g)
@group(3) @binding(7) var ramps_tex: texture_2d<u32>; // ramps (ramps.rs): top | bits (r), corner drops (g)
@group(3) @binding(8) var ramp_light_tex: texture_2d<u32>; // ramps' light (ramps.rs): corner gradients (r, g), read at a hit only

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
// The lights of blasts and fires (VoxelParams.lamps) and three.js's decay for them (js/particles.js: 1.6).
const LAMPS: u32 = 4u;
const LAMP_DECAY: f32 = 1.6;
// The share of a lamp's tint a wall takes (a face turned up takes all of it), and the most any face takes (shade).
const TINT_WALL: f32 = 0.3;
const TINT_MOST: f32 = 0.85;
// The smallest ray component the DDA divides by.
const MIN_DIR: f32 = 1e-7;
// Damage darkens a voxel by up to this share at 255.
const CRACK_DARKEN: f32 = 0.5;
// js/world.js hash2: three primes, a seed, then one round of mixing (Math.imul wraps as u32 multiplication does).
const HASH_PX: u32 = 374761393u;
const HASH_PZ: u32 = 668265263u;
const HASH_PS: u32 = 1442695041u;
const HASH_MIX: u32 = 1274126177u;
// js/view.js buildChunkGeo: a voxel's shade is 0.96 + hash x jitter; its hash takes (x*7 + y*3, z*13 - y, 77).
const JITTER_BASE: f32 = 0.96;
const JITTER_SEED: i32 = 77;
// Natural tops: x (0.92 + value noise x 0.16) over 6 m patches, seed 5.
const PATCH_BASE: f32 = 0.92;
const PATCH_SPAN: f32 = 0.16;
const PATCH_M: f32 = 6.0;
const PATCH_SEED: i32 = 5;
// Ground tops: the height tint's curve, (height - water) / 16 m - 0.25, held within -0.5 .. 0.7.
const TINT_M: f32 = 16.0;
const TINT_OFF: f32 = 0.25;
const TINT_LO: f32 = -0.5;
const TINT_HI: f32 = 0.7;
// Side faces: darker low down, full above 14 m; natural sides x (0.85 + 0.15 f), built ones x (0.8 + 0.2 f).
const SIDE_FULL_M: f32 = 14.0;
const SIDE_NAT_BASE: f32 = 0.85;
const SIDE_BUILT_BASE: f32 = 0.8;
// The JS's columns are 1 m: a cliff is looked for one metre away.
const COLUMN_M: f32 = 1.0;
// Distance given to a ray that leaves the world under the water: the bottom is out of sight.
const NO_BOTTOM: f32 = 1.0e4;
// The fog of war texture's values (fog_view.rs TEXEL): under the first never seen, under the second memory.
const WAR_NEVER_BELOW: f32 = 0.25;
const WAR_MEMORY_BELOW: f32 = 0.75;

struct Hit {
    hit: bool,
    t: f32,          // distance along the ray, in voxels
    mat: u32,
    dmg: u32,
    axis: u32,       // the axis of the face the ray came in through
    vox: vec3<i32>,
    n: vec3<f32>,    // a ramp's surface normal; zero: the face the ray came in through
    sy: f32,         // a ramp's surface height where it was met, voxels
};

fn no_hit() -> Hit {
    return Hit(false, 0.0, 0u, 0u, 0u, vec3<i32>(0), vec3<f32>(0.0), 0.0);
}

// js/world.js hash2: a stable value in [0, 1) for an integer point and a seed.
fn hash2(x: i32, z: i32, s: i32) -> f32 {
    var h = u32(x) * HASH_PX + u32(z) * HASH_PZ + u32(s) * HASH_PS;
    h = (h ^ (h >> 13u)) * HASH_MIX;
    h = h ^ (h >> 16u);
    return f32(h) / 4294967296.0;
}

// js/world.js vnoise: value noise, smoothstepped between the hashes of the four corners.
fn vnoise(x: f32, z: f32, s: i32) -> f32 {
    let ix = i32(floor(x));
    let iz = i32(floor(z));
    let fx = x - floor(x);
    let fz = z - floor(z);
    let u = fx * fx * (3.0 - 2.0 * fx);
    let v = fz * fz * (3.0 - 2.0 * fz);
    let a = hash2(ix, iz, s);
    let b = hash2(ix + 1, iz, s);
    let c = hash2(ix, iz + 1, s);
    let d = hash2(ix + 1, iz + 1, s);
    return a + (b - a) * u + (c - a) * v + (a - b - c + d) * u * v;
}

// Whether a voxel is solid (water counts as air); under the world solid, beside or above it air.
fn solid_at(v: vec3<i32>) -> bool {
    let dims = vec3<i32>(p.dims.xyz);
    if (v.y < 0) {
        return true;
    }
    if (any(v < vec3<i32>(0)) || any(v >= dims)) {
        return false;
    }
    let water = u32(p.water.x);
    let cell = v / BRICK_I;
    let g = textureLoad(grid, cell, 0).r;
    let tag = g >> TAG_SHIFT;
    if (tag == TAG_EMPTY) {
        return false;
    }
    if (tag == TAG_UNIFORM) {
        return (g & LOW) != water;
    }
    let b = g & LOW;
    let ad = p.atlas.xyz;
    let slot = vec3<i32>(vec3<u32>(b % ad.x, (b / ad.x) % ad.y, b / (ad.x * ad.y))) * BRICK_I;
    let m = textureLoad(atlas, slot + (v - cell * BRICK_I), 0).r;
    return m != 0u && m != water;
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
        if (texel.r != 0u && texel.r != skip && !war_hidden(texel.r, vox)) {
            return Hit(true, t, texel.r, texel.g, axis, vox, vec3<f32>(0.0), 0.0);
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

// The whole ray from t_min on (coming in through a face of axis `axis_min` when that is past the world's box): into
// the box, then cell by cell (leaping empty space), into the bricks it meets. The voxels as cubes.
fn trace_cubes(ro: vec3<f32>, rd: vec3<f32>, skip: u32, t_min: f32, axis_min: u32) -> Hit {
    let inv = 1.0 / rd;
    let dims = vec3<f32>(p.dims.xyz);
    let ta = (vec3<f32>(0.0) - ro) * inv;
    let tb = (dims - ro) * inv;
    let tn = min(ta, tb);
    let tf = max(ta, tb);
    let t_box = max(max(tn.x, max(tn.y, tn.z)), 0.0);
    var t = max(t_box, t_min);
    let t_far = min(tf.x, min(tf.y, tf.z));
    if (t >= t_far) {
        return no_hit();
    }
    var axis = 0u;
    if (tn.y >= tn.x && tn.y >= tn.z) { axis = 1u; } else if (tn.z >= tn.x && tn.z >= tn.y) { axis = 2u; }
    if (t_min > t_box) {
        axis = axis_min;
    }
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
            let vox = clamp(vec3<i32>(floor(pos)), cell * BRICK_I, cell * BRICK_I + vec3<i32>(BRICK_I - 1));
            if ((v & LOW) != skip && !war_hidden(v & LOW, vox)) {
                return Hit(true, t, v & LOW, 0u, axis, vox, vec3<f32>(0.0), 0.0);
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

// ---- Ramps: gentle ground drawn as slopes (src/presentation/ramps.rs, the director 2026-12-17 and 2026-12-22) ----------
// Gentle natural ground is drawn as slopes: each column's top is cut by two flat triangles over its four corners
// (drops of at most RAMP_MAX_DROP voxels, from ramps_tex), the corners shared by every column of a gentle group so the
// surface is one. The surface lies inside the column's top voxels, so a ray meets one of them as a cube first; inside
// the column the ray against each triangle's plane is solved in closed form (no sampling). The light uses the
// corners' gradients blended across the triangle, so it runs on from one column to the next. A ray that passes over
// the surface goes on from where it leaves the column, at most RAMP_PASSES times.
const RAMP_PASSES: i32 = 3;
const RAMPS_BIT: u32 = 65536u;     // ramps.rs RAMPS_BIT: the column ramps
const DIAG_BC_BIT: u32 = 131072u;  // ramps.rs DIAG_BC_BIT: cut along the -x+z / +x-z diagonal
const RAMP_MAX_DROP: i32 = 3;      // ramps.rs MAX_DROP: voxels the surface may cut under the top
const DROP_UNIT: f32 = 85.0;       // ramps.rs DROP_UNIT: a drop's byte to the voxel
const GRAD_UNIT: f32 = 63.0;       // ramps.rs GRAD_UNIT: a gradient's signed byte to a voxel a column
const RAMP_SEAM: f32 = 0.004;      // voxels: a ray this close to the surface where it meets a voxel is on it
const RAMP_EDGE: f32 = 1e-4;       // how far past a triangle's edge a point still lies in it

struct RampCut {
    plain: bool,     // the cube as it is (no ramp here, or the ray came in under the surface)
    hit: bool,       // met the surface (else it passed over it)
    t: f32,
    n: vec3<f32>,
    sy: f32,
    top: i32,        // the column's top + 1
};

// The four corners' heights under the top (-x-z, +x-z, -x+z, +x+z), voxels, from a texel's g.
fn ramp_heights(g: u32) -> vec4<f32> {
    return -vec4<f32>(f32(g & 255u), f32((g >> 8u) & 255u), f32((g >> 16u) & 255u), f32(g >> 24u)) / DROP_UNIT;
}

// A corner's gradient from its 16 bits: x then z, signed bytes.
fn ramp_grad(v: u32) -> vec2<f32> {
    let x = i32(v << 24u) >> 24u;
    let z = i32(v << 16u) >> 24u;
    return vec2<f32>(f32(x), f32(z)) / GRAD_UNIT;
}

// The four corners' weights at (u, w) in the column: the triangle the point lies in, barycentric (ramps.rs Patch).
fn ramp_weights(u_in: f32, w_in: f32, bc: bool) -> vec4<f32> {
    let u = clamp(u_in, 0.0, 1.0);
    let w = clamp(w_in, 0.0, 1.0);
    if (bc) {
        if (u + w <= 1.0) {
            return vec4<f32>(1.0 - u - w, u, w, 0.0);
        }
        return vec4<f32>(0.0, 1.0 - w, 1.0 - u, u + w - 1.0);
    }
    if (u >= w) {
        return vec4<f32>(1.0 - u, u - w, 0.0, w);
    }
    return vec4<f32>(1.0 - w, 0.0, w - u, u);
}

// The normal the light uses at (u, w) in column col: the corners' gradients blended (their own texture, read here only,
// so the rays that walk the columns read half the bytes).
fn ramp_normal(col: vec2<i32>, bc: bool, u: f32, w: f32) -> vec3<f32> {
    let gr = textureLoad(ramp_light_tex, col, 0);
    let l = ramp_weights(u, w, bc);
    let g = ramp_grad(gr.r & 0xffffu) * l.x + ramp_grad(gr.r >> 16u) * l.y + ramp_grad(gr.g & 0xffffu) * l.z + ramp_grad(gr.g >> 16u) * l.w;
    return normalize(vec3<f32>(-g.x, 1.0, -g.y));
}

// How many voxels under its top a column's surface cuts at most: its deepest corner, rounded up (most columns 1, so
// the ray tries the cut only in the top voxel, as before the cuts of two and three).
fn ramp_deep(g: u32) -> i32 {
    let m = max(max(g & 0xffu, (g >> 8u) & 0xffu), max((g >> 16u) & 0xffu, g >> 24u));
    return i32((m + u32(DROP_UNIT) - 1u) / u32(DROP_UNIT));
}

// The ray inside the footprint of voxel v's column, from t0 (where it met v) to t1 (where it leaves the footprint).
fn ramp_cut(ro: vec3<f32>, rd: vec3<f32>, t0: f32, t1: f32, v: vec3<i32>) -> RampCut {
    let plain = RampCut(true, true, t0, vec3<f32>(0.0), 0.0, 0);
    let tx = textureLoad(ramps_tex, v.xz, 0);
    let top_i = i32(tx.r & 0xffffu);
    if ((tx.r & RAMPS_BIT) == 0u || tx.g == 0u || v.y >= top_i || v.y < top_i - ramp_deep(tx.g)) {
        return plain;
    }
    let top = f32(top_i);
    let e = ramp_heights(tx.g);
    let bc = (tx.r & DIAG_BC_BIT) != 0u;
    let q0 = ro + rd * t0;
    let u0 = q0.x - f32(v.x);
    let w0 = q0.z - f32(v.z);
    let over = q0.y - top - dot(ramp_weights(u0, w0, bc), e);
    if (over <= 0.0) {
        // on the surface where the ray meets the voxel (a ray coming on from the column beside, or a top face where the
        // drop is nil): the surface; clearly under it: the wall of a step, as a cube
        if (over > -RAMP_SEAM) {
            return RampCut(false, true, t0, ramp_normal(v.xz, bc, u0, w0), q0.y, top_i);
        }
        return plain;
    }
    // each triangle is a plane, height = top + p0 + pu u + pw w: the first point where the ray goes down through one
    // inside that triangle
    let span = t1 - t0;
    var best = span + 1.0;
    for (var k = 0; k < 2; k++) {
        var pl = vec3<f32>(e.x, e.y - e.x, e.z - e.x); // a, b, c
        if (bc && k == 1) {
            pl = vec3<f32>(e.y + e.z - e.w, e.w - e.z, e.w - e.y); // b, c, d
        } else if (!bc && k == 0) {
            pl = vec3<f32>(e.x, e.y - e.x, e.w - e.y); // a, b, d: u >= w
        } else if (!bc) {
            pl = vec3<f32>(e.x, e.w - e.z, e.z - e.x); // a, c, d: u < w
        }
        let slope = rd.y - pl.y * rd.x - pl.z * rd.z;
        if (slope >= 0.0) {
            continue;
        }
        let s = -(q0.y - top - pl.x - pl.y * u0 - pl.z * w0) / slope;
        if (s < 0.0 || s > span || s >= best) {
            continue;
        }
        let u = u0 + rd.x * s;
        let w = w0 + rd.z * s;
        var inside = u >= -RAMP_EDGE && u <= 1.0 + RAMP_EDGE && w >= -RAMP_EDGE && w <= 1.0 + RAMP_EDGE;
        if (bc) {
            inside = inside && select(u + w >= 1.0 - RAMP_EDGE, u + w <= 1.0 + RAMP_EDGE, k == 0);
        } else {
            inside = inside && select(u <= w + RAMP_EDGE, u >= w - RAMP_EDGE, k == 0);
        }
        if (inside) {
            best = s;
        }
    }
    if (best > span) {
        return RampCut(false, false, t1, vec3<f32>(0.0), 0.0, top_i);
    }
    return RampCut(false, true, t0 + best, ramp_normal(v.xz, bc, u0 + rd.x * best, w0 + rd.z * best), q0.y + rd.y * best, top_i);
}

// The material and damage of a voxel (0 outside the world).
fn vox_at(v: vec3<i32>) -> vec2<u32> {
    let dims = vec3<i32>(p.dims.xyz);
    if (any(v < vec3<i32>(0)) || any(v >= dims)) {
        return vec2<u32>(0u);
    }
    let cell = v / BRICK_I;
    let g = textureLoad(grid, cell, 0).r;
    let tag = g >> TAG_SHIFT;
    if (tag == TAG_EMPTY) {
        return vec2<u32>(0u);
    }
    if (tag == TAG_UNIFORM) {
        return vec2<u32>(g & LOW, 0u);
    }
    let bk = g & LOW;
    let ad = p.atlas.xyz;
    let slot = vec3<i32>(vec3<u32>(bk % ad.x, (bk / ad.x) % ad.y, bk / (ad.x * ad.y))) * BRICK_I;
    return textureLoad(atlas, slot + (v - cell * BRICK_I), 0).rg;
}

// How many columns a ray may pass over inside their top voxels (above the drawn slope, under the cubes' tops) before
// the march takes over again.
const RAMP_WALK: i32 = 16;

// The whole ray, with the ramps when they are on (fog_end.z): the first voxel met as a cube; inside a ramped column's
// top voxel the drawn surface decides; a ray that passes over it walks on column by column (one texel each) while it
// stays inside the next column's top voxel, else the march goes on from there.
fn trace(ro: vec3<f32>, rd: vec3<f32>, skip: u32) -> Hit {
    if (p.fog_end.z < 0.5) {
        return trace_cubes(ro, rd, skip, 0.0, 0u);
    }
    let inv = 1.0 / rd;
    let dims = vec2<i32>(p.dims.xz);
    var t0 = 0.0;
    var ax = 0u;
    for (var i = 0; i < RAMP_PASSES; i++) {
        let h = trace_cubes(ro, rd, skip, t0, ax);
        if (!h.hit || abs(p.palette[h.mat].w - TAG_NATURAL) > 0.5) {
            return h;
        }
        var col = h.vox;
        var tin = h.t;
        var axis_in = h.axis;
        var walked = false;
        var resume = false;
        for (var k = 0; k < RAMP_WALK; k++) {
            let lo = vec2<f32>(col.xz);
            let ex = (select(lo, lo + vec2<f32>(1.0), rd.xz > vec2<f32>(0.0)) - ro.xz) * inv.xz;
            let t1 = min(ex.x, ex.y);
            let cut = ramp_cut(ro, rd, tin, t1, col);
            if (cut.plain) {
                if (!walked) {
                    return h;
                }
                // a step's wall met while walking: the face it came in through
                let md = vox_at(col);
                return Hit(true, tin, md.x, md.y, axis_in, col, vec3<f32>(0.0), 0.0);
            }
            if (cut.hit) {
                // the slope wears its column's top voxel, whichever of the top voxels the ray met
                let top_v = vec3<i32>(col.x, cut.top - 1, col.z);
                let md = vox_at(top_v);
                return Hit(true, cut.t, md.x, md.y, 1u, top_v, cut.n, cut.sy);
            }
            // passed over: the next column along the ray, if the ray is still inside its ramped top voxel
            let along_x = ex.x < ex.y;
            let nxt = col.xz + select(vec2<i32>(0, select(-1, 1, rd.z > 0.0)), vec2<i32>(select(-1, 1, rd.x > 0.0), 0), along_x);
            axis_in = select(2u, 0u, along_x);
            let y = ro.y + rd.y * t1;
            var ok = all(nxt >= vec2<i32>(0)) && all(nxt < dims);
            var top = 0;
            var deep = 1;
            if (ok) {
                let tx = textureLoad(ramps_tex, nxt, 0);
                top = i32(tx.r & 0xffffu);
                deep = ramp_deep(tx.g);
                ok = (tx.r & RAMPS_BIT) != 0u && tx.g != 0u && y < f32(top) && y >= f32(top - deep);
            }
            if (!ok) {
                t0 = t1 + EPS;
                ax = axis_in;
                resume = true;
                break;
            }
            col = vec3<i32>(nxt.x, clamp(i32(floor(y)), top - deep, top - 1), nxt.y);
            tin = t1;
            walked = true;
        }
        if (!resume) {
            t0 = tin + EPS;
            ax = axis_in;
        }
    }
    return trace_cubes(ro, rd, skip, t0, ax);
}

// ---- Weathering, visual parity V5 (architecture rules A4/A7, js/structs.js structWeatherShader @35266ce) ----------
// The palette's tags (voxel_render.rs TAG_NATURAL, TAG_BUILT).
const TAG_NATURAL: f32 = 1.0;
const TAG_BUILT: f32 = 2.0;
// The JS fine materials (js/structs.js FM) the weathering tells apart.
const FM_PLAST: f32 = 3.0;
const FM_WOOD: f32 = 5.0;
const FM_METAL: f32 = 6.0;
const FM_RUST: f32 = 7.0;
const FM_BEAM: f32 = 10.0;
const FM_TILE: f32 = 11.0;
const FM_STRIPE: f32 = 15.0;
const FM_RAID: f32 = 16.0;
const FM_JUNK: f32 = 17.0;
const FM_TYRE: f32 = 19.0;
const FM_DECK: f32 = 20.0;
const FM_STEEL: f32 = 22.0;
// The JS's sine hash and its value noise.
const WH_DOT: vec3<f32> = vec3<f32>(12.9898, 78.233, 37.719);
const WH_AMP: f32 = 43758.5453;
// A point just inside the face, metres; the cells of the variation, a side of 25 cm.
const INSET_M: f32 = 0.02;
const CELLS_PER_M: f32 = 4.0;
const CELL_SEED_M: f32 = 17.0;
// Faded and grey: towards the colour's own grey, a little warm.
const LUMA: vec3<f32> = vec3<f32>(0.299, 0.587, 0.114);
const FADED_TINT: vec3<f32> = vec3<f32>(1.03, 0.98, 0.9);
// The broad stains' and the middle noise's scales and offset.
const BIG_K: f32 = 0.45;
const MID_K: f32 = 1.6;
const MID_OFF: f32 = 3.1;
// Plaster flaking to the brick, more where the damp rises (the first DAMP_M above the foot): the flakes' noise, their
// edge darkened, the brick's shade under them.
const PEEL_K: f32 = 1.1;
const PEEL_OFF: f32 = 7.0;
const DAMP_PEEL: f32 = 0.1;
const DAMP_M: f32 = 2.5;
const PEEL_EDGE: f32 = 0.6;
const PEEL_LO: f32 = 0.66;
const PEEL_HI: f32 = 0.7;
const PEEL_EDGE_DARK: f32 = 0.35;
const BRICK_BASE: f32 = 0.75;
const BRICK_SPAN: f32 = 0.35;
// Rust in patches, a rusty part rusting all over; its colours; the orange runs down a metal wall.
const RUST_K: f32 = 1.3;
const RUST_OFF: f32 = 11.0;
const RUST_LO: f32 = 0.42;
const RUST_HI: f32 = 0.72;
const RUSTY_EXTRA: f32 = 0.45;
const RUST_DARK: vec3<f32> = vec3<f32>(0.2, 0.07, 0.025);
const RUST_LIGHT: vec3<f32> = vec3<f32>(0.42, 0.16, 0.05);
const RUST_RUN: vec3<f32> = vec3<f32>(0.38, 0.13, 0.04);
const RUN_K: f32 = 0.7;
// Wood gone silver-grey.
const WOOD_GREY: f32 = 0.9;
const WOOD_TINT: vec3<f32> = vec3<f32>(1.0, 0.96, 0.88);
const WOOD_WEAR: f32 = 0.5;
// Tiles: some new, some burnt, some gone dark.
const TILE_BASE: f32 = 0.7;
const TILE_SPAN: f32 = 0.55;
// Streaks down the walls: across the wall (x) and down it (y), two noises.
const STREAK_X: f32 = 3.0;
const STREAK_Y: f32 = 0.22;
const STREAK_LO: f32 = 0.58;
const STREAK_HI: f32 = 0.9;
const BAND_X: f32 = 0.7;
const BAND_Y: f32 = 0.8;
const BAND_SEED: f32 = 4.0;
const BAND_LO: f32 = 0.2;
const BAND_HI: f32 = 0.8;
// Dust on what faces up.
const DUST_BASE: f32 = 0.8;
const DUST_SPAN: f32 = 0.3;
const DUST_K: f32 = 0.45;
const DUST_LO: f32 = 0.3;
const DUST_HI: f32 = 0.75;
// Damp and dirt at the foot, the first GRIME_M.
const GRIME_M: f32 = 1.8;
const GRIME_BASE: f32 = 0.55;
// Broad stains.
const STAIN_K: f32 = 0.3;
const STAIN_LO: f32 = 0.45;
const STAIN_HI: f32 = 0.8;

fn wh(q: vec3<f32>) -> f32 {
    return fract(sin(dot(q, WH_DOT)) * WH_AMP);
}

fn wn(q: vec3<f32>) -> f32 {
    let i = floor(q);
    var f = fract(q);
    f = f * f * (3.0 - 2.0 * f);
    return mix(
        mix(mix(wh(i), wh(i + vec3<f32>(1.0, 0.0, 0.0)), f.x), mix(wh(i + vec3<f32>(0.0, 1.0, 0.0)), wh(i + vec3<f32>(1.0, 1.0, 0.0)), f.x), f.y),
        mix(mix(wh(i + vec3<f32>(0.0, 0.0, 1.0)), wh(i + vec3<f32>(1.0, 0.0, 1.0)), f.x), mix(wh(i + vec3<f32>(0.0, 1.0, 1.0)), wh(i + vec3<f32>(1.0, 1.0, 1.0)), f.x), f.y),
        f.z,
    );
}

// Three octaves of the noise, as the JS's wf.
fn wf(q: vec3<f32>) -> f32 {
    return wn(q) * 0.55 + wn(q * 2.03) * 0.3 + wn(q * 4.1) * 0.15;
}

// 1 when the fine material m is x, else 0.
fn is_fm(m: f32, x: f32) -> f32 {
    return select(0.0, 1.0, abs(m - x) < 0.5);
}

// The foot of what is built under a point, metres (the foot texture, a texel each weather_b.w metres).
fn foot_at(xz: vec2<f32>) -> f32 {
    let size = vec2<i32>(textureDimensions(foot));
    let t = clamp(vec2<i32>(floor(xz / p.weather_b.w)), vec2<i32>(0), size - vec2<i32>(1));
    return textureLoad(foot, t, 0).r;
}

// Scorched ground (A4): the ground's tops go towards this burnt black, by up to BURNT_MAX, BURNT_K a unit of scorch
// (js/ground.js); a wall over it blackens by struct_soot × SOOT_K a unit, half as much from SOOT_M over its foot up
// (js/structs.js meshStruct).
const BURNT: vec3<f32> = vec3<f32>(0.05, 0.045, 0.04);
const BURNT_MAX: f32 = 0.75;
const BURNT_K: f32 = 1.2;
const SOOT_K: f32 = 1.6;
const SOOT_M: f32 = 6.0;
const SOOT_HIGH: f32 = 0.5;
// Snow on what is built in the ice lands (js/view.js snowTop): what faces up goes to this white plus SNOW_K of its own
// colour.
const SNOW: vec3<f32> = vec3<f32>(0.62, 0.64, 0.68);
const SNOW_K: f32 = 0.3;

// Whether nothing solid stands 1, 2, 4 or 8 m over a voxel: the top of its column, where the snow lies (js/view.js
// snowTop: the column's top voxel), not a sill or a brick course under the eaves.
fn open_sky(v: vec3<i32>) -> bool {
    let m = max(i32(round(1.0 / p.scale.x)), 1);
    return !(solid_at(v + vec3<i32>(0, m, 0)) || solid_at(v + vec3<i32>(0, 2 * m, 0)) || solid_at(v + vec3<i32>(0, 4 * m, 0))
        || solid_at(v + vec3<i32>(0, 8 * m, 0)));
}

// Tread marks (design/deserto.md D3): a hull's treads on the ground's tops, cleats across the way it drove, fading
// over p.marks.y. Each ground takes them its own way: snow shadowed blue, grass crushed browner, sand, dirt and
// gravel grooved darker, asphalt and rock barely scuffed (the darker a ground, the less it shows).
const CLEAT_M: f32 = 0.18;
const MARK_SNOW: vec3<f32> = vec3<f32>(0.62, 0.70, 0.90);
const MARK_GRASS: vec3<f32> = vec3<f32>(0.70, 0.60, 0.40);
fn tread_ground(c: vec3<f32>, xz: vec2<f32>) -> vec3<f32> {
    if (p.marks.z <= 0.0) {
        return c;
    }
    let size = vec2<i32>(textureDimensions(marks));
    let t = clamp(vec2<i32>(floor(xz / p.marks.z)), vec2<i32>(0), size - 1);
    let m = textureLoad(marks, t, 0).rg;
    if (m.x <= 0.0) {
        return c;
    }
    let fresh = clamp(1.0 - (p.marks.x - m.x) / max(p.marks.y, 1.0), 0.0, 1.0);
    if (fresh <= 0.0) {
        return c;
    }
    let along = dot(xz, vec2<f32>(sin(m.y), cos(m.y)));
    let cleat = 0.7 + 0.3 * step(0.5, fract(along / CLEAT_M));
    let k = clamp(fresh * p.marks.w * cleat, 0.0, 1.0);
    let lum = dot(c, vec3<f32>(0.2126, 0.7152, 0.0722));
    if (lum > 0.45 && c.b >= c.r * 0.95) {
        return mix(c, c * MARK_SNOW, k);
    }
    if (c.g > c.r * 1.05 && c.g > c.b * 1.15) {
        return mix(c, c * MARK_GRASS, k);
    }
    return c * (1.0 - k * mix(0.10, 0.45, clamp(lum * 2.5, 0.0, 1.0)));
}

// How burnt the ground is under a point, 0..1 (the scorch texture, a texel each soot.y metres).
fn scorch_at(xz: vec2<f32>) -> f32 {
    let size = vec2<i32>(textureDimensions(scorch));
    let t = clamp(vec2<i32>(floor(xz / p.soot.y)), vec2<i32>(0), size - vec2<i32>(1));
    return textureLoad(scorch, t, 0).r;
}

// Everything built is old: from where the point is in the world and what it is made of (m, the JS fine material),
// each 25 cm cell a little lighter or darker, a dull dirty palette, plaster flaking off to the brick, metal rusting in
// patches with orange runs, wood gone silver-grey, tiles mismatched, dark streaks down the walls, dust on what faces
// up, damp and dirt at the foot, broad stains. The JS's branches by material are masks here (select), so the work is
// the same for every built voxel.
fn weather(c_in: vec3<f32>, at: vec3<f32>, n: vec3<f32>, m: f32) -> vec3<f32> {
    let q = at - n * INSET_M;
    let cid = floor(q * CELLS_PER_M);
    let above = q.y - foot_at(q.xz);
    let wear = p.weather.x;
    let rust = p.weather.y;
    var col = c_in;
    let lum = dot(col, LUMA);
    col = mix(col, vec3<f32>(lum) * FADED_TINT, p.weather_b.z);
    col *= 1.0 + (wh(cid + m * CELL_SEED_M) - 0.5) * p.weather_b.x;
    let big = wf(q * BIG_K);
    let mid = wf(q * MID_K + MID_OFF);
    let plaster = is_fm(m, FM_PLAST);
    let metal = max(max(max(is_fm(m, FM_METAL), is_fm(m, FM_RUST)), max(is_fm(m, FM_STRIPE), is_fm(m, FM_RAID))),
        max(max(is_fm(m, FM_JUNK), is_fm(m, FM_TYRE)), is_fm(m, FM_STEEL)));
    let wood = max(max(is_fm(m, FM_WOOD), is_fm(m, FM_BEAM)), is_fm(m, FM_DECK));
    let tile = is_fm(m, FM_TILE);
    // Plaster flaking to the brick, more where the damp rises.
    let fp = wf(q * PEEL_K + PEEL_OFF) + DAMP_PEEL * (1.0 - smoothstep(0.0, DAMP_M, above));
    let pe = smoothstep(PEEL_LO, PEEL_HI, fp) * p.weather_b.y;
    let edged = col * (1.0 - PEEL_EDGE_DARK * smoothstep(PEEL_EDGE, PEEL_LO, fp) * p.weather_b.y);
    col = mix(col, mix(edged, p.brick_under.rgb * (BRICK_BASE + BRICK_SPAN * wh(cid + 5.0)), pe), plaster);
    // Rust in patches; a rusty part rusting all over.
    let rk = clamp(smoothstep(RUST_LO, RUST_HI, wf(q * RUST_K + RUST_OFF)) * rust + is_fm(m, FM_RUST) * RUSTY_EXTRA, 0.0, 1.0);
    col = mix(col, mix(RUST_DARK, RUST_LIGHT, wh(cid + 9.0)), rk * metal);
    // Wood gone grey; tiles mismatched.
    col = mix(col, vec3<f32>(lum * WOOD_GREY) * WOOD_TINT, WOOD_WEAR * wear * wood);
    col *= mix(1.0, TILE_BASE + TILE_SPAN * wh(cid + 2.0), tile);
    // Streaks running down the walls (and orange runs on metal); dust on what faces up.
    let wall = select(0.0, 1.0, abs(n.y) < 0.5);
    let top = select(0.0, 1.0, n.y > 0.5);
    let al = dot(q.xz, vec2<f32>(-n.z, n.x));
    let st = smoothstep(STREAK_LO, STREAK_HI, wn(vec3<f32>(al * STREAK_X, q.y * STREAK_Y, m)))
        * smoothstep(BAND_LO, BAND_HI, wn(vec3<f32>(al * BAND_X, q.y * BAND_Y, BAND_SEED))) * wall;
    col *= 1.0 - p.weather.z * st;
    col = mix(col, RUST_RUN, rust * RUN_K * st * metal);
    col = mix(col, p.dust.rgb * (DUST_BASE + DUST_SPAN * mid), wear * DUST_K * smoothstep(DUST_LO, DUST_HI, mid) * top);
    // Damp and dirt at the foot; broad stains.
    col *= 1.0 - p.weather.w * (1.0 - smoothstep(0.0, GRIME_M, above)) * (GRIME_BASE + (1.0 - GRIME_BASE) * mid);
    col *= 1.0 - wear * STAIN_K * smoothstep(STAIN_LO, STAIN_HI, big);
    // Soot (A4): a face over scorched ground goes black, more near the ground.
    let sc = scorch_at(q.xz);
    let soot = min(p.soot.x, sc * p.soot.x * SOOT_K);
    let low = 1.0 - min(1.0, max(above, 0.0) / SOOT_M) * SOOT_HIGH;
    col *= 1.0 - soot * low;
    return col;
}

// The face's shade, js/view.js buildChunkGeo (the JS bakes it in the vertex colours): a faint per-voxel jitter; natural
// tops patched by value noise, ground tops lighter high and darker low, lit at the rim of a cliff and dark at its foot;
// sides darker low down, natural ones by side_dark too.
fn face_shade(h: Hit, n: vec3<f32>, natural: bool) -> f32 {
    let vm = p.scale.x;
    let v = h.vox;
    var k = JITTER_BASE + hash2(v.x * 7 + v.y * 3, v.z * 13 - v.y, JITTER_SEED) * p.scale.y;
    if (n.y > 0.5) {
        if (natural) {
            k *= PATCH_BASE + vnoise(f32(v.x) * vm / PATCH_M, f32(v.z) * vm / PATCH_M, PATCH_SEED) * PATCH_SPAN;
            // Height reads as light: the top of this voxel against the water level, per 16 m.
            let top = select(f32(v.y + 1), h.sy, dot(h.n, h.n) > 0.0);
            k *= 1.0 + p.scale.z * clamp((top - p.sun.w) * vm / TINT_M - TINT_OFF, TINT_LO, TINT_HI);
            // A drop the tank cannot drive: a neighbour column a metre away whose ground is `cliff` lower (air there
            // at this height less the cliff) lights the rim; one `cliff` higher (solid at this height plus the
            // cliff) darkens the foot.
            let step = max(i32(round(COLUMN_M / vm)), 1);
            let c = i32(round(p.face.w));
            var low = false;
            var high = false;
            for (var i = 0; i < 4; i++) {
                let d = select(select(vec3<i32>(0, 0, step), vec3<i32>(0, 0, -step), i == 3), select(vec3<i32>(step, 0, 0), vec3<i32>(-step, 0, 0), i == 1), i < 2);
                low = low || !solid_at(v + d - vec3<i32>(0, c, 0));
                high = high || solid_at(v + d + vec3<i32>(0, c, 0));
            }
            k *= select(select(1.0, p.face.z, high), p.face.y, low);
        }
    } else {
        let f = min(1.0, f32(v.y) * vm / SIDE_FULL_M);
        k *= select(SIDE_BUILT_BASE + (1.0 - SIDE_BUILT_BASE) * f, p.face.x * (SIDE_NAT_BASE + (1.0 - SIDE_NAT_BASE) * f), natural && n.y > -0.5);
    }
    return k;
}

// The shadow Bevy's meshes (the tank, the men) cast on a point of the voxels, from the first directional light's
// shadow map (1 lit, 0 in shadow); the voxels themselves are not in the map (their box casts nothing), their shadow is
// the ray's.
fn mesh_shadow(world: vec3<f32>, n: vec3<f32>, frag_xy: vec2<f32>) -> f32 {
    if (lights.n_directional_lights == 0u) {
        return 1.0;
    }
    if ((lights.directional_lights[0].flags & DIRECTIONAL_LIGHT_FLAGS_SHADOWS_ENABLED_BIT) == 0u) {
        return 1.0;
    }
    let view_z = (view.view_from_world * vec4<f32>(world, 1.0)).z;
    return fetch_directional_shadow(0u, vec4<f32>(world, 1.0), n, view_z, frag_xy);
}

// A step's sliver (ramps.rs SeamCause::RimStep): where gentle ground meets a wall's straight rim it keeps its top and
// closes its step within a column, so the side of a ramping column shows as a thin triangle over its gentle neighbour,
// drawn dark as a rock face: on a finger of ground seen across, two of them make a dark spike (the director,
// 2026-12-22: dark triangles at the base of the rock terraces; production/qa/evidence/rampe-raccordo/piede/). Such a
// side, inside the column's cut and over a ramping neighbour a voxel lower at most, is lit and patched as the slope it
// closes: its normal and height from the column's surface at that point. A wall's side (a neighbour two voxels or
// more down, or not ramping) stays a side.
const SLIVER_SHUT: f32 = 0.02; // voxels: a step this low at a corner is shut there
fn step_sliver(ro: vec3<f32>, rd: vec3<f32>, h: Hit) -> Hit {
    if (p.fog_end.z < 0.5 || dot(h.n, h.n) > 0.0 || h.axis == 1u) {
        return h;
    }
    let tx = textureLoad(ramps_tex, h.vox.xz, 0);
    let top = i32(tx.r & 0xffffu);
    if ((tx.r & RAMPS_BIT) == 0u || tx.g == 0u || h.vox.y < top - ramp_deep(tx.g)) {
        return h;
    }
    // the column in front of the face, on the ray's side
    let back = select(vec2<i32>(0, select(1, -1, rd.z > 0.0)), vec2<i32>(select(1, -1, rd.x > 0.0), 0), h.axis == 0u);
    let nb = h.vox.xz + back;
    if (any(nb < vec2<i32>(0)) || any(nb >= vec2<i32>(p.dims.xz))) {
        return h;
    }
    let tn = textureLoad(ramps_tex, nb, 0);
    let ntop = i32(tn.r & 0xffffu);
    if ((tn.r & RAMPS_BIT) == 0u || ntop < top - 1) {
        return h;
    }
    // the two corners of the shared side, the column's and the neighbour's: a sliver tapers to nothing at one of them
    // (a whole step of a voxel, the rocks' cubes, stays a side)
    let ec = ramp_heights(tx.g) + vec4<f32>(f32(top));
    let en = ramp_heights(tn.g) + vec4<f32>(f32(ntop));
    var gaps = vec2<f32>(0.0);
    if (back.x > 0) {
        gaps = vec2<f32>(ec.y - en.x, ec.w - en.z);
    } else if (back.x < 0) {
        gaps = vec2<f32>(ec.x - en.y, ec.z - en.w);
    } else if (back.y > 0) {
        gaps = vec2<f32>(ec.z - en.x, ec.w - en.y);
    } else {
        gaps = vec2<f32>(ec.x - en.z, ec.y - en.w);
    }
    let shut = abs(gaps) < vec2<f32>(SLIVER_SHUT);
    if (shut.x == shut.y) {
        return h;
    }
    let q = ro + rd * h.t;
    var out = h;
    out.n = ramp_normal(h.vox.xz, (tx.r & DIAG_BC_BIT) != 0u, q.x - f32(h.vox.x), q.z - f32(h.vox.z));
    out.sy = q.y;
    return out;
}

// The colour of a hit as three.js lights a Lambert face: the material's colour times the face's shade, times the
// hemisphere light (sky from above, ground from below) and the sun (with its shadow ray), darkened by damage.
fn shade(ro: vec3<f32>, rd: vec3<f32>, h_in: Hit, frag_xy: vec2<f32>) -> vec3<f32> {
    let sgn = -sign(rd);
    let face_n = vec3<f32>(
        select(0.0, sgn.x, h_in.axis == 0u),
        select(0.0, sgn.y, h_in.axis == 1u),
        select(0.0, sgn.z, h_in.axis == 2u),
    );
    let h = step_sliver(ro, rd, h_in);
    var n = face_n;
    if (dot(h.n, h.n) > 0.0) {
        n = h.n; // a ramp's surface, or a step's sliver drawn as the slope it closes
    }
    var lambert = max(dot(n, p.sun.xyz), 0.0);
    // Shadow: a second ray from just off the lit face towards the sun; anything solid blocks it, water lets the light
    // through. Faces turned away from the sun skip it. A sliver's ray leaves off its own side, not its slope's normal.
    if (p.scale.w > 0.5 && lambert > 0.0) {
        let lift = select(n, face_n, dot(h_in.n, h_in.n) == 0.0 && h_in.axis != 1u);
        let s = trace(ro + rd * h.t + lift * SHADOW_LIFT, safe_dir(p.sun.xyz), u32(p.water.x));
        lambert = select(lambert, 0.0, s.hit);
    }
    if (lambert > 0.0) {
        lambert *= mesh_shadow((ro + rd * h.t) * p.scale.x, n, frag_xy);
    }
    if (lambert > 0.0 && p.plume_n.x > 0.5) {
        lambert *= plumes_shadow((ro + rd * h.t) * p.scale.x);
    }
    let hemi = mix(p.hemi_ground.rgb, p.hemi_sky.rgb, 0.5 * n.y + 0.5);
    var light = hemi + p.sun_light.rgb * lambert;
    // The lights of blasts and fires (visual parity V4): three.js point lights with decay 1.6 and a cut-off at their
    // reach, no shadow (js/particles.js PFX.lights, three.js getDistanceAttenuation).
    let at_m = (ro + rd * h.t) * p.scale.x;
    // A lamp with a tint share (its colour row's w, the hovertank's glow, hover_fx.rs) also turns what it lights toward
    // its colour at the same brightness, by that share falling off as its light does: a blue light on orange sand reads
    // blue, not as a white glare. The blasts' and fires' (w 0) light only. A face turned up takes all of the share, a
    // wall only TINT_WALL of it (lit, barely coloured), and nothing passes TINT_MOST, so no wall, roof or ground goes
    // the lamp's colour whole (the coordinator, 2026-12-25: «non devono diventare azzurri pieni»).
    var tint_rgb = vec3<f32>(0.0);
    var tint_w = 0.0;
    for (var i = 0u; i < LAMPS; i++) {
        let c = p.lamps[i * 2u + 1u].rgb;
        if (dot(c, c) <= 0.0) {
            continue;
        }
        let to = p.lamps[i * 2u].xyz - at_m;
        let d = length(to);
        let cut = clamp(1.0 - pow(d / p.lamps[i * 2u].w, 4.0), 0.0, 1.0);
        let facing = max(dot(n, to / max(d, 1e-3)), 0.0);
        light += c * facing * cut * cut / max(pow(d, LAMP_DECAY), 0.01);
        let tw = p.lamps[i * 2u + 1u].w * facing * cut * cut * mix(TINT_WALL, 1.0, max(n.y, 0.0));
        tint_rgb += c * tw;
        tint_w += tw;
    }
    let col = p.palette[h.mat];
    let crack = 1.0 - CRACK_DARKEN * f32(h.dmg) / 255.0;
    var c = col.rgb * face_shade(h, n, abs(col.w - TAG_NATURAL) < 0.5) * crack;
    // Scorched ground (A4): its tops go towards a burnt black.
    if (abs(col.w - TAG_NATURAL) < 0.5 && n.y > 0.5) {
        c = mix(c, BURNT, min(BURNT_MAX, scorch_at(at_m.xz) * BURNT_K));
        c = tread_ground(c, at_m.xz);
    }
    // What is built weathers (V5); the branch follows the material the ray met.
    if (col.w > TAG_BUILT - 0.5) {
        c = weather(c, at_m, n, col.w - TAG_BUILT);
        if (p.soot.z > 0.5 && n.y > 0.5 && open_sky(h.vox)) {
            c = SNOW + c * SNOW_K;
        }
    }
    let lit = c * light;
    if (tint_w <= 0.0) {
        return lit;
    }
    let hue = tint_rgb / max(dot(tint_rgb, LUMA), 1e-4);
    return mix(lit, hue * dot(lit, LUMA), clamp(tint_w, 0.0, TINT_MOST));
}

// The fog of war under a point, metres: the texel of its cell (0 outside the map: never seen).
fn war_at(xz: vec2<f32>) -> f32 {
    let size = vec2<i32>(textureDimensions(war));
    let c = vec2<i32>(floor(xz / p.war.x));
    if (any(c < vec2<i32>(0)) || any(c >= size)) {
        return 0.0;
    }
    return textureLoad(war, c, 0).r;
}

// The fog of war beside a cell for its rim line: outside the map counts as seen, so the map's own sides (its section
// in earth, the diorama's edge) take no line.
fn war_beside(xz: vec2<f32>) -> f32 {
    let size = vec2<f32>(textureDimensions(war)) * p.war.x;
    if (any(xz < vec2<f32>(0.0)) || any(xz >= size)) {
        return 1.0;
    }
    return war_at(xz);
}

// The fog of war at a voxel's column.
fn war_voxel(v: vec3<i32>) -> f32 {
    return war_at((vec2<f32>(v.xz) + 0.5) * p.scale.x);
}

// What is built where nobody has looked is not there for the eye's ray: no black silhouette of it over land behind.
fn war_hidden(mat: u32, v: vec3<i32>) -> bool {
    return p.palette[mat].w > TAG_BUILT - 0.5 && war_voxel(v) < WAR_NEVER_BELOW;
}

// The fog of war on a hit's colour: never seen black, memory grey, dark and cold, seen as it is with the light line
// on the voxels of the cell's rim that border a cell in memory.
fn war_look(c: vec3<f32>, v: vec3<i32>) -> vec3<f32> {
    let s = war_voxel(v);
    if (s < WAR_NEVER_BELOW) {
        return c * (1.0 - p.war.w);
    }
    if (s < WAR_MEMORY_BELOW) {
        return mix(c, vec3<f32>(dot(c, LUMA)), p.war.z) * p.war.y * p.war_tint.rgb;
    }
    if (p.war_tint.w <= 0.0) {
        return c;
    }
    // the voxel's place in its cell, and whether the cell beyond that side is in memory
    let n = max(i32(round(p.war.x / p.scale.x)), 1);
    let local = ((v.xz % vec2<i32>(n)) + vec2<i32>(n)) % vec2<i32>(n);
    let vm = p.scale.x;
    let mid = (vec2<f32>(v.xz) + 0.5) * vm;
    var rim = false;
    rim = rim || (local.x == 0 && war_beside(mid - vec2<f32>(p.war.x, 0.0)) < WAR_MEMORY_BELOW);
    rim = rim || (local.x == n - 1 && war_beside(mid + vec2<f32>(p.war.x, 0.0)) < WAR_MEMORY_BELOW);
    rim = rim || (local.y == 0 && war_beside(mid - vec2<f32>(0.0, p.war.x)) < WAR_MEMORY_BELOW);
    rim = rim || (local.y == n - 1 && war_beside(mid + vec2<f32>(0.0, p.war.x)) < WAR_MEMORY_BELOW);
    return select(c, c + (vec3<f32>(1.0) - c) * p.war_tint.w, rim);
}

// Water as a surface, not as coloured blocks (reports/Mappe tattiche modulari procedurali.md, "Per l'acqua"): the
// water voxels' top is the level; on it a normal from two layers of scrolled value noise makes the waves; what lies
// under shows through, each colour lost by its own rate along the ray (Beer-Lambert, red first), the deep water
// taking the water's own lit colour; the sky and the sun reflect by Schlick's Fresnel; foam where the bottom comes
// within a few hands of the surface (banks, fords, piers). Costs one more ray (the bottom) a water pixel, as before.
const WATER_ABSORB: vec3<f32> = vec3<f32>(0.62, 0.2, 0.11); // per metre of water crossed
const WATER_F0: f32 = 0.02;
const WAVE_BIG_M: f32 = 2.6;      // the long waves' size, metres
const WAVE_SMALL_M: f32 = 0.7;    // the ripples'
const WAVE_BIG_H: f32 = 0.07;     // their slopes' weight
const WAVE_SMALL_H: f32 = 0.03;
const WAVE_SPEED: f32 = 0.35;     // metres a second the patterns drift
const GLINT_POW: f32 = 220.0;
const GLINT_K: f32 = 0.9;
const FOAM_M: f32 = 0.25;         // foam where the water is shallower than this: a line at the shore, never a shallow marsh
const FOAM_COL: vec3<f32> = vec3<f32>(0.82, 0.86, 0.85);
const SKY_UP: vec3<f32> = vec3<f32>(0.32, 0.45, 0.62); // the sky the surface mirrors, linear

fn wave_h(xz: vec2<f32>, t: f32) -> f32 {
    let a = vnoise(xz.x / WAVE_BIG_M + t * WAVE_SPEED * 0.6, xz.y / WAVE_BIG_M + t * WAVE_SPEED * 0.35, 91);
    let b = vnoise(xz.x / WAVE_SMALL_M - t * WAVE_SPEED * 0.9, xz.y / WAVE_SMALL_M + t * WAVE_SPEED * 0.7, 92);
    return a * WAVE_BIG_H * WAVE_BIG_M + b * WAVE_SMALL_H * WAVE_SMALL_M;
}

fn wave_n(xz: vec2<f32>, t: f32) -> vec3<f32> {
    let e = 0.12;
    let h0 = wave_h(xz, t);
    let hx = wave_h(xz + vec2<f32>(e, 0.0), t);
    let hz = wave_h(xz + vec2<f32>(0.0, e), t);
    return normalize(vec3<f32>(-(hx - h0) / e, 1.0, -(hz - h0) / e));
}

fn water_look(ro: vec3<f32>, rd: vec3<f32>, h: Hit, lit: vec3<f32>, frag_xy: vec2<f32>) -> vec3<f32> {
    let vm = p.scale.x;
    let water = u32(p.water.x);
    let at_m = (ro + rd * h.t) * vm;
    let t = globals.time;
    let top = h.axis == 1u && rd.y < 0.0;
    var n = vec3<f32>(0.0, 1.0, 0.0);
    if (top) {
        n = wave_n(at_m.xz, t);
    } else {
        let sgn = -sign(rd);
        n = vec3<f32>(select(0.0, sgn.x, h.axis == 0u), 0.0, select(0.0, sgn.z, h.axis == 2u));
    }
    // what lies under, seen a little bent by the waves
    let bend = vec3<f32>(n.x, 0.0, n.z) * 0.35;
    let rd2 = safe_dir(normalize(rd + bend));
    let o2 = ro + rd * (h.t + EPS);
    let below = trace(o2, rd2, water);
    var depth_m = 60.0;
    var under = lit;
    var natural_bed = false;
    if (below.hit) {
        natural_bed = abs(p.palette[below.mat].w - TAG_NATURAL) < 0.5;
        under = shade(o2, rd2, below, frag_xy);
        depth_m = below.t * vm;
    }
    let trans = exp(-WATER_ABSORB * depth_m);
    var c = under * trans + lit * (vec3<f32>(1.0) - trans);
    if (top) {
        // foam: the bottom near the surface, broken by a drifting noise
        let depth_v = depth_m * abs(rd2.y);
        let ripple = vnoise(at_m.x * 1.7 + t * 0.4, at_m.z * 1.7 - t * 0.3, 93);
        let foam = select(0.0, 1.0, natural_bed) * (1.0 - smoothstep(0.0, FOAM_M, depth_v)) * smoothstep(0.3, 0.6, ripple + (1.0 - depth_v / FOAM_M) * 0.4);
        let hemi = mix(p.hemi_ground.rgb, p.hemi_sky.rgb, 0.75) + p.sun_light.rgb * max(p.sun.y, 0.0);
        c = mix(c, FOAM_COL * hemi, clamp(foam, 0.0, 0.85));
        // the sky and the sun on the surface
        let cos_v = clamp(dot(-rd, n), 0.0, 1.0);
        let fres = WATER_F0 + (1.0 - WATER_F0) * pow(1.0 - cos_v, 5.0);
        let r = reflect(rd, n);
        let sky = mix(p.fog.rgb, SKY_UP, clamp(r.y, 0.0, 1.0));
        c = mix(c, sky, fres);
        let glint = pow(max(dot(r, p.sun.xyz), 0.0), GLINT_POW) * GLINT_K;
        c += p.sun_light.rgb * glint * (1.0 - foam);
    }
    return c;
}

// Fire and smoke (presentation/plumes.rs): the plumes themselves are drawn over everything by post_fx_plumes.wesl; here only
// their shadow on the ground (plumes_shadow), from their shape without its noise.
const PLUME_EXT: f32 = 1.6;        // extinction a metre of smoke at density 1
const MAX_PLUMES: u32 = 64u;

// A plume's bounding sphere: middle (xyz) and radius (w), metres.
fn plume_bound(i: u32) -> vec4<f32> {
    let a = p.plumes[i * 3u];
    let b = p.plumes[i * 3u + 1u];
    let c = p.plumes[i * 3u + 2u];
    if (b.y > 0.5) {
        return a;
    }
    let side = a.w * 4.6 + length(c.xy) * 0.5;
    return vec4<f32>(a.xyz + vec3<f32>(c.x * 0.5, b.x * 0.5, c.y * 0.5), sqrt(b.x * b.x * 0.25 + side * side));
}

// A plume's smoke at a point without its noise (the shadow's cheap measure).
fn plume_shape(i: u32, x: vec3<f32>) -> f32 {
    let a = p.plumes[i * 3u];
    let b = p.plumes[i * 3u + 1u];
    let c = p.plumes[i * 3u + 2u];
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

// How much sun reaches a point (metres) through the plumes: their smoke between it and the sun, three samples a plume.
fn plumes_shadow(at_m: vec3<f32>) -> f32 {
    let n = min(u32(p.plume_n.x), MAX_PLUMES);
    let sd = safe_dir(p.sun.xyz);
    var od = 0.0;
    for (var i = 0u; i < n; i++) {
        let s = plume_bound(i);
        let oc = at_m - s.xyz;
        let bb = dot(oc, sd);
        let disc = bb * bb - (dot(oc, oc) - s.w * s.w);
        if (disc <= 0.0) {
            continue;
        }
        let sq = sqrt(disc);
        let a = max(-bb - sq, 0.0);
        let b = -bb + sq;
        if (b <= a) {
            continue;
        }
        let seg = (b - a) / 3.0;
        for (var k = 0; k < 3; k++) {
            od += plume_shape(i, at_m + sd * (a + seg * (f32(k) + 0.5))) * PLUME_EXT * seg;
        }
    }
    return exp(-od);
}

// The alpha of a pixel of what is built while the pixel filter asks for the mask (post_fx_pixel_units.wesl reads
// anything under one half as built).
const MASK_BUILT: f32 = 0.0;

// The development view (fog_end.w, voxel_render.rs TERRAIN_VIEW_ENV): what drew the pixel, in a colour each, its
// light kept as brightness. Green: a slope's cut surface; blue: a flat top; red: the side of a column inside its own
// cut; yellow: a side bared under the top of a cut column in front of it; grey: a plain side. A face turned to the sun
// whose shadow ray is blocked is drawn at WHO_SHADOW of its brightness.
const WHO_SHADOW: f32 = 0.45;
fn who_drew(ro: vec3<f32>, rd: vec3<f32>, h: Hit, lit: vec3<f32>) -> vec3<f32> {
    let lum = 0.35 + 0.65 * clamp(dot(lit, vec3<f32>(0.3, 0.6, 0.1)) * 1.6, 0.0, 1.0);
    let sgn = -sign(rd);
    var n = vec3<f32>(select(0.0, sgn.x, h.axis == 0u), select(0.0, sgn.y, h.axis == 1u), select(0.0, sgn.z, h.axis == 2u));
    var c = vec3<f32>(0.6);
    if (dot(h.n, h.n) > 0.0) {
        n = h.n;
        c = vec3<f32>(0.15, 0.85, 0.15);
    } else if (h.axis == 1u) {
        c = vec3<f32>(0.2, 0.35, 0.95);
    } else {
        let tx = textureLoad(ramps_tex, h.vox.xz, 0);
        let own = (tx.r & RAMPS_BIT) != 0u && tx.g != 0u && h.vox.y >= i32(tx.r & 0xffffu) - ramp_deep(tx.g);
        // the column in front of the face, on the ray's side
        let back = select(vec2<i32>(0, select(1, -1, rd.z > 0.0)), vec2<i32>(select(1, -1, rd.x > 0.0), 0), h.axis == 0u);
        let tn = textureLoad(ramps_tex, h.vox.xz + back, 0);
        let bared = (tn.r & RAMPS_BIT) != 0u && tn.g != 0u && h.vox.y < i32(tn.r & 0xffffu);
        c = select(select(vec3<f32>(0.6), vec3<f32>(1.0, 0.85, 0.1), bared), vec3<f32>(0.95, 0.15, 0.15), own);
    }
    var k = lum;
    if (max(dot(n, p.sun.xyz), 0.0) > 0.0 && trace(ro + rd * h.t + n * SHADOW_LIFT, safe_dir(p.sun.xyz), u32(p.water.x)).hit) {
        k *= WHO_SHADOW;
    }
    return c * k;
}

@fragment
fn fragment(in: FragIn) -> FragOut {
    let vm = p.scale.x;
    let cam = view.world_position;
    let rd = safe_dir(normalize(in.world_position.xyz - cam));
    let ro = cam / vm;
    let h = trace(ro, rd, 0u);
    if (!h.hit) {
        discard; // the sky: the clear colour shows (the smoke before it is post_fx_plumes.wesl's)
    }
    var c = shade(ro, rd, h, in.frag_coord.xy);
    if (p.fog_end.w > 0.5) {
        c = who_drew(ro, rd, h, c);
    }
    // Water: a moving surface over what lies under it (water_look).
    let water = u32(p.water.x);
    if (water != 0u && h.mat == water) {
        c = water_look(ro, rd, h, c, in.frag_coord.xy);
    }
    c = mix(c, p.fog.rgb, smoothstep(p.fog.w, p.fog_end.x, h.t));
    c = war_look(c, h.vox);
    let clip = view.clip_from_world * vec4<f32>((ro + rd * h.t) * vm, 1.0);
    // The pixel filter on what is built (post_fx_pixel_units.wesl): while it is on, alpha tells it the pixels of what
    // is built, MASK_BUILT, from the ground, the water and everything else, 1. Its pass writes alpha back to 1.
    let built = p.fog_end.y > 0.5 && p.palette[h.mat].w > TAG_BUILT - 0.5;
    var out: FragOut;
    out.color = vec4<f32>(c, select(1.0, MASK_BUILT, built));
    out.depth = clip.z / clip.w;
    return out;
}
