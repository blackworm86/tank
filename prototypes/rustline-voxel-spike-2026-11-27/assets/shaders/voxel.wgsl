// PROTOTYPE - NOT FOR PRODUCTION
// S2.2-S2.3 voxel pass (DESIGN.md section 3): primary rays, and from S2.3 a shadow ray towards the sun. Drawn on the back faces of the world's box by
// VoxelMaterial (src/render.rs). For each pixel: a ray from the camera, a DDA over the grid of 8^3 cells that leaps
// empty space by the skip distance stored in each empty cell, then a DDA over the voxels of each brick it meets.
// Writes the colour and the depth of the hit, so Bevy meshes in the same pass are hidden and hide correctly.
// Plain WGSL: Bevy 0.20 passes it through untouched, so the bindings are declared here by hand.
// Target: Bevy 0.20 forward opaque pass, Vulkan or DX12, GTX 1080 Ti; budget 3.5 ms of GPU at 1080p for the primary
// rays (DESIGN.md section 3). Texture reads inside loops and branches are what ray marching is (shader rules waived
// for this spike shader, as prototype code); no variants.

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

// Must match VoxelParams in src/render.rs.
struct VoxelParams {
    dims: vec4<u32>,     // world size in voxels, brick side
    cdims: vec4<u32>,    // grid size in cells, most cell steps
    atlas: vec4<u32>,    // atlas size in bricks
    scale: vec4<f32>,    // voxel side (m), ambient, per-voxel variation, shadows on (1) / off (0)
    sun: vec4<f32>,      // direction towards the sun
    fog: vec4<f32>,      // fog colour (linear), fog start (voxels)
    fog_end: vec4<f32>,  // fog end (voxels)
    palette: array<vec4<f32>, 256>,
};
@group(3) @binding(0) var grid: texture_3d<u32>;
@group(3) @binding(1) var atlas: texture_3d<u32>;
@group(3) @binding(2) var<uniform> p: VoxelParams;

struct FragIn {
    @builtin(position) frag_coord: vec4<f32>,
    @location(0) world_position: vec4<f32>,
};

struct FragOut {
    @location(0) color: vec4<f32>,
    @builtin(frag_depth) depth: f32,
};

const LOW: u32 = 0x3fffffffu;
const BRICK: f32 = 8.0;
const BRICK_STEPS: i32 = 24;
const EPS: f32 = 1e-4;
// How far (in voxels) the shadow ray starts off the face it leaves, so it does not hit its own voxel.
const SHADOW_LIFT: f32 = 0.01;

struct Hit {
    hit: bool,
    t: f32,          // distance along the ray, in voxels
    mat: u32,
    dmg: u32,
    axis: u32,       // axis of the face the ray came in through
    vox: vec3<i32>,
};

fn no_hit() -> Hit {
    return Hit(false, 0.0, 0u, 0u, 0u, vec3<i32>(0));
}

fn hash3(v: vec3<i32>) -> f32 {
    var h = (u32(v.x) * 73856093u) ^ (u32(v.y) * 19349663u) ^ (u32(v.z) * 83492791u);
    h = (h ^ (h >> 13u)) * 1274126177u;
    h = h ^ (h >> 16u);
    return f32(h & 0xffffu) / 65535.0;
}

// Index of the smallest component.
fn argmin3(v: vec3<f32>) -> u32 {
    if (v.x <= v.y && v.x <= v.z) { return 0u; }
    if (v.y <= v.z) { return 1u; }
    return 2u;
}

// The voxels of one brick, from the ray's entry into the cell to its exit.
fn march_brick(ro: vec3<f32>, rd: vec3<f32>, inv: vec3<f32>, t_in: f32, cell: vec3<i32>, b: u32, axis_in: u32) -> Hit {
    let lo = cell * 8;
    var vox = clamp(vec3<i32>(floor(ro + rd * (t_in + EPS))), lo, lo + vec3<i32>(7));
    let stp = vec3<i32>(sign(rd));
    let tdelta = abs(inv);
    var tmax = (vec3<f32>(vox) + select(vec3<f32>(0.0), vec3<f32>(1.0), rd > vec3<f32>(0.0)) - ro) * inv;
    let ad = p.atlas.xyz;
    let slot = vec3<i32>(vec3<u32>(b % ad.x, (b / ad.x) % ad.y, b / (ad.x * ad.y))) * 8;
    var t = t_in;
    var axis = axis_in;
    for (var k = 0; k < BRICK_STEPS; k++) {
        let texel = textureLoad(atlas, slot + (vox - lo), 0);
        if (texel.r != 0u) {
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
        if (any(vox < lo) || any(vox > lo + vec3<i32>(7))) {
            break;
        }
    }
    return no_hit();
}

// The whole ray: into the world's box, then cell by cell (leaping empty space), into bricks where it meets them.
fn trace(ro: vec3<f32>, rd: vec3<f32>) -> Hit {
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
        let tag = v >> 30u;
        var lo = vec3<f32>(cell) * BRICK;
        var hi = lo + vec3<f32>(BRICK);
        if (tag == 0u) {
            // Empty: no solid cell within (skip - 1) cells, so leap out of that whole cube.
            let s = f32(max(v & LOW, 1u) - 1u) * BRICK;
            lo -= vec3<f32>(s);
            hi += vec3<f32>(s);
        } else if (tag == 1u) {
            let vox = clamp(vec3<i32>(floor(pos)), cell * 8, cell * 8 + vec3<i32>(7));
            return Hit(true, t, v & LOW, 0u, axis, vox);
        } else {
            let h = march_brick(ro, rd, inv, t, cell, v & LOW, axis);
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

@fragment
fn fragment(in: FragIn) -> FragOut {
    let vm = p.scale.x;
    let cam = view.world_position;
    var rd = normalize(in.world_position.xyz - cam);
    // No zero components: the DDA divides by them.
    rd = select(rd, vec3<f32>(1e-7), abs(rd) < vec3<f32>(1e-7));
    let ro = cam / vm;
    let h = trace(ro, rd);
    if (!h.hit) {
        discard;
    }
    let sgn = -sign(rd);
    let n = vec3<f32>(
        select(0.0, sgn.x, h.axis == 0u),
        select(0.0, sgn.y, h.axis == 1u),
        select(0.0, sgn.z, h.axis == 2u),
    );
    let base = p.palette[h.mat].rgb;
    let ambient = p.scale.y;
    var lambert = max(dot(n, p.sun.xyz), 0.0);
    // Shadow (S2.3): a second ray from just off the lit face towards the sun; anything solid on the way blocks it.
    // scale.w = 1 turns it on. Faces turned away from the sun skip it (they are dark anyway).
    if (p.scale.w > 0.5 && lambert > 0.0) {
        let shadow_origin = ro + rd * h.t + n * SHADOW_LIFT;
        let s = trace(shadow_origin,select(p.sun.xyz, vec3<f32>(1e-7), abs(p.sun.xyz) < vec3<f32>(1e-7)));
        if (s.hit) {
            lambert = 0.0;
        }
    }
    let shade = ambient + (1.0 - ambient) * lambert;
    let vary = 1.0 + (hash3(h.vox) - 0.5) * 2.0 * p.scale.z;
    let crack = 1.0 - 0.5 * f32(h.dmg) / 255.0;
    var c = base * shade * vary * crack;
    let fog = smoothstep(p.fog.w, p.fog_end.x, h.t);
    c = mix(c, p.fog.rgb, fog);

    let world = (ro + rd * h.t) * vm;
    let clip = view.clip_from_world * vec4<f32>(world, 1.0);
    var out: FragOut;
    out.color = vec4<f32>(c, 1.0);
    out.depth = clip.z / clip.w;
    return out;
}
