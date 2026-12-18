// post_fx_pixel_units.wesl: the units, and what is built of voxels, drawn in blocks over the full-resolution ground
// (presentation/pixel_units.rs).
//
// Author: Rustline Commander (pixel filter on the units, prototype, 2026-12-16; on what is built, 2026-12-17).
// Purpose: the units (and the props, trees and bushes the filter takes) were drawn alone, over a cleared depth, into
// the frame; their colour and depth are copied in `unit_*`, the map's as it was before them in `map_*`. Each screen
// pixel reads the unit at the middle of its N x N block (a render at 1/N resolution, sampled nearest) and compares the
// block's unit depth with its own map depth: the nearer wins, so a wall still cuts a man. A block with no unit next to
// one with a unit is the dark outline, at that unit's depth; so is a unit block next to a unit nearer by
// `outline_gap_m` or more (a man in front of a tank). Colour and depth are written back for the smoke.
//
// What is built (buildings, walls, cover, rubble; `size.w`): the voxel pass marks its pixels in the map colour's alpha
// (voxel_env_world.wesl MASK_BUILT; the ground, the water and Bevy's meshes carry 1). The map is one layer, so the
// blocks are made from it: a block whose middle pixel is built shows that pixel's colour and depth on all its pixels
// that are built or lie behind it, and the ground in front of it stays as it is, at full resolution. A pixel of
// something built in a block whose middle is not shows what the middle shows (the thin bits a block misses are lost,
// as on the units). The outline: a block whose middle is not built, next to one that is and stands `built_gap_m` or
// more in front of what the middle shows (the roofs and corners against the ground behind, never the foot of a wall);
// and a built block next to one that much nearer. The gap is wider than the units' (1.5 m against 0.75): at 0.75
// every window, parapet and lump of rubble took a line and a ruin went black at the normal zoom. The units then meet
// this map, blocks against blocks.
// Pipeline: Core3d, right after the transmissive pass (the units), before the plumes' pass and the transparent one;
// no blending, depth written with compare Always, alpha written back to 1.
// Target and budget: one fullscreen pass, eight texel reads a pixel for the units and ten more for what is built,
// about 0.2 ms at 1920x1080 on a GTX 1080 Ti class card; the four copies of colour and depth around the units cost
// about as much again. One entry point, no variants: `size.w` skips the built part's reads.

import bevy_core_pipeline::fullscreen_vertex_shader::FullscreenVertexOutput;

// The pass's values (PixelView in pixel_units.rs, same order).
struct PixelView {
    block: vec4<f32>,   // block side, pixels (x); the camera's near plane, metres (y); outline gap, metres (z); outline on (w)
    outline: vec4<f32>, // the outline's colour, linear (rgb); the outline gap of what is built, metres (w)
    size: vec4<f32>,    // the view, pixels (xy); the filter on (z); what is built in blocks too (w)
    rim: vec4<f32>,     // the silhouette's outline only this many metres in front of the map beside it (x); the
                        // grid's shift, pixels, 0 to block-1 (yz): it moves with the camera, so the blocks stay on the
                        // ground while it pans and do not crawl over the units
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
// A map pixel whose alpha is under this is of something built (voxel_env_world.wesl MASK_BUILT is 0, the rest 1).
const BUILT_BELOW: f32 = 0.5;

// The grid's shift, whole pixels (rim.yz, pixel_units.rs grid_offset).
fn shift() -> vec2<i32> {
    return vec2<i32>(round(pv.rim.yz));
}

// The pixel a block is read at: its middle, kept on the screen. Block b covers the pixels p with (p + shift) / n = b.
fn middle(b: vec2<i32>) -> vec2<i32> {
    let n = i32(pv.block.x);
    let hi = vec2<i32>(pv.size.xy) - vec2<i32>(1);
    return clamp(b * n + vec2<i32>(n / 2) - shift(), vec2<i32>(0), hi);
}

// The unit depth of a block (NOTHING where it shows no unit).
fn block_depth(b: vec2<i32>) -> f32 {
    return textureLoad(unit_depth, middle(b), 0);
}

// A unit alpha at or under this takes no outline: the grass and the stones lying on the ground (spatial_map_fog.wesl
// NO_OUTLINE_ALPHA).
const OUTLINED_ABOVE: f32 = 0.75;

// The unit depth of a block that takes an outline (NOTHING where it shows none, or grass).
fn outlined_depth(b: vec2<i32>) -> f32 {
    let m = middle(b);
    return select(NOTHING, textureLoad(unit_depth, m, 0), textureLoad(unit_color, m, 0).a > OUTLINED_ABOVE);
}

// The depth of what is built at a block's middle (NOTHING where the middle shows something else).
fn built_depth(b: vec2<i32>) -> f32 {
    let m = middle(b);
    let built = textureLoad(map_color, m, 0).a < BUILT_BELOW;
    return select(NOTHING, textureLoad(map_depth, m, 0), built);
}

// Metres from the eye of a reversed depth.
fn metres(d: f32) -> f32 {
    return pv.block.y / max(d, DEPTH_EPS);
}

@fragment
fn fragment(in: FullscreenVertexOutput) -> Out {
    let p = vec2<i32>(in.position.xy);
    let n = max(i32(pv.block.x), 1);
    let b = (p + shift()) / n;
    let outline_on = pv.block.w > 0.5;
    let own = textureLoad(map_color, p, 0);
    // the map this pixel shows: its own, or its block's where something built is in it
    var mc = own.rgb;
    var md = textureLoad(map_depth, p, 0);
    if pv.size.w > 0.5 {
        let m = middle(b);
        let mid = textureLoad(map_color, m, 0);
        let mid_d = textureLoad(map_depth, m, 0);
        let mid_built = mid.a < BUILT_BELOW;
        // the four neighbouring blocks: the nearest built among them
        let bnear = max(max(built_depth(b + vec2<i32>(1, 0)), built_depth(b - vec2<i32>(1, 0))),
                        max(built_depth(b + vec2<i32>(0, 1)), built_depth(b - vec2<i32>(0, 1))));
        // a neighbour stands well in front of what this block's middle shows: the outline, at the neighbour's depth
        // outside what is built, at the block's own inside it
        let edge = outline_on && bnear > NOTHING && metres(mid_d) - metres(bnear) >= pv.outline.w;
        var bd = select(NOTHING, mid_d, mid_built);
        var bc = mid.rgb;
        if edge && !mid_built {
            bd = bnear;
        }
        if edge {
            bc = pv.outline.rgb;
        }
        if own.a < BUILT_BELOW {
            // a pixel of something built is its block's: what is built there or the outline, else what the middle shows
            mc = select(mid.rgb, bc, bd > NOTHING);
            md = select(mid_d, bd, bd > NOTHING);
        } else if bd > NOTHING && bd >= md {
            // the ground, a mesh or the sky behind the block's built thing: covered by it (reversed depth: greater
            // is nearer)
            mc = bc;
            md = bd;
        }
    }
    var d = block_depth(b);
    var c = textureLoad(unit_color, middle(b), 0);
    // the four neighbouring blocks: the nearest unit among them (unrolled: no reads in a loop)
    // (the grass takes none: only what stands, the men, the vehicles, the props, draws it)
    let near = max(max(outlined_depth(b + vec2<i32>(1, 0)), outlined_depth(b - vec2<i32>(1, 0))),
                   max(outlined_depth(b + vec2<i32>(0, 1)), outlined_depth(b - vec2<i32>(0, 1))));
    // this block shows something that takes an outline (not the grass)
    let own_out = d > NOTHING && c.a > OUTLINED_ABOVE;
    // outside a silhouette, next to it: the outline at the neighbour's depth, over the map where the neighbour stands
    // `rim_gap_m` in front of it, over the grass where it stands in front of the grass
    let over_map = d <= NOTHING && (md <= NOTHING || metres(md) - metres(near) >= pv.rim.x);
    let over_grass = d > NOTHING && !own_out && near >= d;
    let rim = outline_on && near > NOTHING && (over_map || over_grass);
    // inside one, next to a unit well in front of it: the outline at its own depth
    let seam = outline_on && own_out && near > NOTHING && metres(d) - metres(near) >= pv.block.z;
    if rim {
        d = near;
    }
    if rim || seam {
        c = vec4<f32>(pv.outline.rgb, 1.0);
    }
    // the nearer wins
    if d > NOTHING && d >= md {
        return Out(vec4<f32>(c.rgb, 1.0), d);
    }
    return Out(vec4<f32>(mc, 1.0), md);
}
