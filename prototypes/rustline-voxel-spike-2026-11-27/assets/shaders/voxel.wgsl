// PROTOTYPE - NOT FOR PRODUCTION
// S2.2-S2.3 voxel pass (DESIGN.md section 3): primary rays, and from S2.3 a shadow ray towards the sun; from S4.4 the
// pieces too (fragment_piece, at the end). Drawn on the back faces of the world's box by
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
    water: vec4<f32>,    // S3.6: water material id (x), clearest share (y), absorption a voxel of depth (z)
    smoke: vec4<f32>,    // S3.6: on (x), cell side in voxels (y), extinction a voxel per unit of density (z), step (w)
    smoke_lo: vec4<f32>, // the box with smoke, voxels (xyz); most steps (w)
    smoke_hi: vec4<f32>,
    smoke_size: vec4<f32>, // the whole smoke volume, voxels
    smoke_col: vec4<f32>,  // smoke colour (linear)
    sky: vec4<f32>,        // sky colour (linear)
    palette: array<vec4<f32>, 256>,
};
@group(3) @binding(0) var grid: texture_3d<u32>;
@group(3) @binding(1) var atlas: texture_3d<u32>;
@group(3) @binding(2) var<uniform> p: VoxelParams;
@group(3) @binding(3) var smoke_tex: texture_3d<f32>;
@group(3) @binding(4) var smoke_samp: sampler;
// S4.4, the pieces (PieceMaterial in src/render.rs; the world's material does not bind these, its entry point does
// not read them): the pieces' atlas, and the table with one row of 5 texels a slot (local-from-world rows 0-2,
// metres to voxels; the slot's corner in the atlas; the volume's size).
@group(3) @binding(5) var piece_atlas: texture_3d<u32>;
@group(3) @binding(6) var piece_table: texture_2d<f32>;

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

// The voxels of one brick, from the ray's entry into the cell to its exit. Material `skip` counts as air (S3.6: the
// ray under the water's surface; 0 = nothing skipped).
fn march_brick(ro: vec3<f32>, rd: vec3<f32>, inv: vec3<f32>, t_in: f32, cell: vec3<i32>, b: u32, axis_in: u32, skip: u32) -> Hit {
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
        if (any(vox < lo) || any(vox > lo + vec3<i32>(7))) {
            break;
        }
    }
    return no_hit();
}

// The whole ray: into the world's box, then cell by cell (leaping empty space), into bricks where it meets them.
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
        let tag = v >> 30u;
        var lo = vec3<f32>(cell) * BRICK;
        var hi = lo + vec3<f32>(BRICK);
        if (tag == 0u) {
            // Empty: no solid cell within (skip - 1) cells, so leap out of that whole cube.
            let s = f32(max(v & LOW, 1u) - 1u) * BRICK;
            lo -= vec3<f32>(s);
            hi += vec3<f32>(s);
        } else if (tag == 1u) {
            if ((v & LOW) != skip) {
                let vox = clamp(vec3<i32>(floor(pos)), cell * 8, cell * 8 + vec3<i32>(7));
                return Hit(true, t, v & LOW, 0u, axis, vox);
            }
            // A cell all of the skipped material: cross it like air, without a leap.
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
// darkened by damage. No fog.
fn shade(ro: vec3<f32>, rd: vec3<f32>, h: Hit) -> vec3<f32> {
    let sgn = -sign(rd);
    let n = vec3<f32>(
        select(0.0, sgn.x, h.axis == 0u),
        select(0.0, sgn.y, h.axis == 1u),
        select(0.0, sgn.z, h.axis == 2u),
    );
    let base = p.palette[h.mat].rgb;
    let ambient = p.scale.y;
    var lambert = max(dot(n, p.sun.xyz), 0.0);
    // Shadow (S2.3): a second ray from just off the lit face towards the sun; anything solid on the way blocks it
    // (water lets the light through, S3.6). scale.w = 1 turns it on. Faces turned away from the sun skip it.
    if (p.scale.w > 0.5 && lambert > 0.0) {
        let shadow_origin = ro + rd * h.t + n * SHADOW_LIFT;
        let s = trace(shadow_origin, select(p.sun.xyz, vec3<f32>(1e-7), abs(p.sun.xyz) < vec3<f32>(1e-7)), u32(p.water.x));
        if (s.hit) {
            lambert = 0.0;
        }
    }
    let lit = ambient + (1.0 - ambient) * lambert;
    let vary = 1.0 + (hash3(h.vox) - 0.5) * 2.0 * p.scale.z;
    let crack = 1.0 - 0.5 * f32(h.dmg) / 255.0;
    return base * lit * vary * crack;
}

// S3.6 smoke: the share of light that crosses the smoke box along the ray up to t_end (voxels). The box is clipped to
// the ray, then sampled at most smoke_lo.w times (trilinear, one texel a 1 m cell); the density crossed times the
// extinction gives the transmittance exp(-od).
fn smoke_through(ro: vec3<f32>, rd: vec3<f32>, t_end: f32) -> f32 {
    if (p.smoke.x < 0.5) {
        return 1.0;
    }
    let inv = 1.0 / rd;
    let a = (p.smoke_lo.xyz - ro) * inv;
    let b = (p.smoke_hi.xyz - ro) * inv;
    let lo = min(a, b);
    let hi = max(a, b);
    let t0 = max(max(lo.x, lo.y), max(lo.z, 0.0));
    let t1 = min(min(hi.x, hi.y), min(hi.z, t_end));
    if (t1 <= t0) {
        return 1.0;
    }
    let n = clamp(u32(ceil((t1 - t0) / p.smoke.w)), 1u, u32(p.smoke_lo.w));
    let dt = (t1 - t0) / f32(n);
    var od = 0.0;
    for (var i = 0u; i < n; i++) {
        let q = ro + rd * (t0 + (f32(i) + 0.5) * dt);
        od += textureSampleLevel(smoke_tex, smoke_samp, q / p.smoke_size.xyz, 0.0).r;
    }
    return exp(-od * dt * p.smoke.z);
}

@fragment
fn fragment(in: FragIn) -> FragOut {
    let vm = p.scale.x;
    let cam = view.world_position;
    var rd = normalize(in.world_position.xyz - cam);
    // No zero components: the DDA divides by them.
    rd = select(rd, vec3<f32>(1e-7), abs(rd) < vec3<f32>(1e-7));
    let ro = cam / vm;
    let h = trace(ro, rd, 0u);
    if (!h.hit) {
        // Smoke over the sky (S3.6): drawn against the sky colour at the box's far face; nothing = no pixel.
        let ts = smoke_through(ro, rd, 1.0e9);
        if (ts > 0.995) {
            discard;
        }
        let clip_far = view.clip_from_world * vec4<f32>(in.world_position.xyz, 1.0);
        var sky_out: FragOut;
        sky_out.color = vec4<f32>(mix(p.smoke_col.rgb, p.sky.rgb, ts), 1.0);
        sky_out.depth = clip_far.z / clip_far.w;
        return sky_out;
    }
    var c = shade(ro, rd, h);
    // Water (S3.6): the surface over what lies under it, more opaque the deeper the water.
    let water = u32(p.water.x);
    if (water != 0u && h.mat == water) {
        let o2 = ro + rd * (h.t + EPS);
        let below = trace(o2, rd, water);
        var under = p.fog.rgb;
        var depth = 1.0e4;
        if (below.hit) {
            under = shade(o2, rd, below);
            depth = below.t;
        }
        let a = max(p.water.y, 1.0 - exp(-depth * p.water.z));
        c = mix(under, c, a);
    }
    // Smoke between the camera and the hit (S3.6).
    c = mix(p.smoke_col.rgb, c, smoke_through(ro, rd, h.t));
    let fog = smoothstep(p.fog.w, p.fog_end.x, h.t);
    c = mix(c, p.fog.rgb, fog);

    let world = (ro + rd * h.t) * vm;
    let clip = view.clip_from_world * vec4<f32>(world, 1.0);
    var out: FragOut;
    out.color = vec4<f32>(c, 1.0);
    out.depth = clip.z / clip.w;
    return out;
}

// ---- S4.4: a piece (DESIGN.md section 4) ------------------------------------------------------------------------------
// Drawn on the front faces of a box the size of the piece's volume. The ray from the camera is taken into the volume's
// voxels by the piece's local-from-world map (row `slot` of the table, the slot number comes in uv.x), marched there
// voxel by voxel, shaded like the world (sun with the world's shadow, ambient, per-voxel variation, cracks, fog) and
// written with its depth; a ray that meets nothing is discarded. No smoke over a piece, no shadow of the pieces.

struct PieceIn {
    @builtin(position) frag_coord: vec4<f32>,
    @location(0) world_position: vec4<f32>,
    @location(2) uv: vec2<f32>,
};

// A ray crosses at most 64 + 64 + 64 voxels of a 64^3 volume.
const PIECE_STEPS: i32 = 192;
// Offset that keeps the per-voxel variation of two pieces apart.
const PIECE_HASH: i32 = 7919;

@fragment
fn fragment_piece(in: PieceIn) -> FragOut {
    let row = i32(in.uv.x + 0.5);
    // The warm-up box points past the table: nothing to draw.
    if (row >= i32(textureDimensions(piece_table).y)) {
        discard;
    }
    let m0 = textureLoad(piece_table, vec2<i32>(0, row), 0);
    let m1 = textureLoad(piece_table, vec2<i32>(1, row), 0);
    let m2 = textureLoad(piece_table, vec2<i32>(2, row), 0);
    let slot = vec3<i32>(textureLoad(piece_table, vec2<i32>(3, row), 0).xyz);
    let size = textureLoad(piece_table, vec2<i32>(4, row), 0).xyz;
    let cam = view.world_position;
    var rw = normalize(in.world_position.xyz - cam);
    rw = select(rw, vec3<f32>(1e-7), abs(rw) < vec3<f32>(1e-7));
    // The same parameter t (metres along rw) in both frames: local = ro + rd * t.
    let ro = vec3<f32>(dot(m0.xyz, cam) + m0.w, dot(m1.xyz, cam) + m1.w, dot(m2.xyz, cam) + m2.w);
    var rd = vec3<f32>(dot(m0.xyz, rw), dot(m1.xyz, rw), dot(m2.xyz, rw));
    rd = select(rd, vec3<f32>(1e-7), abs(rd) < vec3<f32>(1e-7));
    let inv = 1.0 / rd;
    let ta = -ro * inv;
    let tb = (size - ro) * inv;
    let tn = min(ta, tb);
    let tf = max(ta, tb);
    var t = max(max(tn.x, max(tn.y, tn.z)), 0.0);
    let t_far = min(tf.x, min(tf.y, tf.z));
    if (t >= t_far) {
        discard;
    }
    var axis = 0u;
    if (tn.y >= tn.x && tn.y >= tn.z) { axis = 1u; } else if (tn.z >= tn.x && tn.z >= tn.y) { axis = 2u; }
    let hi = vec3<i32>(size) - vec3<i32>(1);
    var vox = clamp(vec3<i32>(floor(ro + rd * (t + EPS))), vec3<i32>(0), hi);
    let stp = vec3<i32>(sign(rd));
    let tdelta = abs(inv);
    var tmax = (vec3<f32>(vox) + select(vec3<f32>(0.0), vec3<f32>(1.0), rd > vec3<f32>(0.0)) - ro) * inv;
    var texel = vec4<u32>(0u);
    for (var k = 0; k < PIECE_STEPS; k++) {
        texel = textureLoad(piece_atlas, slot + vox, 0);
        if (texel.r != 0u) {
            break;
        }
        axis = argmin3(tmax);
        if (axis == 0u) {
            t = tmax.x; vox.x += stp.x; tmax.x += tdelta.x;
        } else if (axis == 1u) {
            t = tmax.y; vox.y += stp.y; tmax.y += tdelta.y;
        } else {
            t = tmax.z; vox.z += stp.z; tmax.z += tdelta.z;
        }
        if (any(vox < vec3<i32>(0)) || any(vox > hi)) {
            break;
        }
    }
    if (texel.r == 0u) {
        discard;
    }
    // The face's normal, back to the world: the map's rows are the world axes in local terms, so a local axis in the
    // world is the column of those rows.
    let sgn = -sign(rd);
    let nl = vec3<f32>(select(0.0, sgn.x, axis == 0u), select(0.0, sgn.y, axis == 1u), select(0.0, sgn.z, axis == 2u));
    let n = normalize(vec3<f32>(m0.x, m1.x, m2.x) * nl.x + vec3<f32>(m0.y, m1.y, m2.y) * nl.y + vec3<f32>(m0.z, m1.z, m2.z) * nl.z);
    let vm = p.scale.x;
    let world = cam + rw * t;
    var lambert = max(dot(n, p.sun.xyz), 0.0);
    if (p.scale.w > 0.5 && lambert > 0.0) {
        let s = trace(world / vm + n * SHADOW_LIFT, select(p.sun.xyz, vec3<f32>(1e-7), abs(p.sun.xyz) < vec3<f32>(1e-7)), u32(p.water.x));
        if (s.hit) {
            lambert = 0.0;
        }
    }
    let ambient = p.scale.y;
    let lit = ambient + (1.0 - ambient) * lambert;
    let vary = 1.0 + (hash3(vox + vec3<i32>(row * PIECE_HASH)) - 0.5) * 2.0 * p.scale.z;
    let crack = 1.0 - 0.5 * f32(texel.g) / 255.0;
    var c = p.palette[texel.r].rgb * lit * vary * crack;
    c = mix(c, p.fog.rgb, smoothstep(p.fog.w, p.fog_end.x, t / vm));
    let clip = view.clip_from_world * vec4<f32>(world, 1.0);
    var out: FragOut;
    out.color = vec4<f32>(c, 1.0);
    out.depth = clip.z / clip.w;
    return out;
}
