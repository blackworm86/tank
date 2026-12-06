// spatial_unit_xray.wesl: a unit's see-through twin, drawn only where something stands in front of it.
//
// Author: Rustline Commander port (production/porting-gaps/ui-comandi.md row 1), from the JS prototype's
// js/view.js addXray @35266ce (a MeshBasicMaterial with depthFunc GreaterDepth, no fog, no depth write).
// Purpose: a flat colour, green for the player's units and red for the raiders. The depth test that keeps it to the
// hidden parts is set on the pipeline (src/presentation/aids.rs XrayMaterial::specialize: drawn only behind what is
// already in the depth buffer). As the JS, the twins are drawn before the figures: in the alpha-mask pass, when only
// the map (voxel ground and buildings, trees, props) has written its depth, the units coming after in the
// transmissive pass (aids.rs units_after_twins). So a unit's own parts and the other units never light a twin. Each
// fragment of the twin is still taken no farther than its mesh's origin and pulled `pull` metres toward the camera:
// feet and tracks sunk a little in the ground are not "behind" it, while a wall, a roof or a hill in front still is.
// Pipeline: Bevy 0.20 forward, alpha-mask pass, Bevy's mesh vertex shader (skinned soldiers bend with their bones);
// writes its own depth (no early depth test for the twins). Perspective camera only.
// Target and budget: no texture reads, a handful of ALU a pixel; a few hundred figures. No variants.

import bevy_pbr::render::forward_io::VertexOutput;
import bevy_pbr::render::view_transformations::{depth_ndc_to_view_z, view_z_to_depth_ndc};
import bevy_pbr::render::mesh_functions::get_world_from_local;
import bevy_pbr::render::mesh_view_bindings::view;

// The twin's values (XrayParams in aids.rs, same order).
struct XrayParams {
    color: vec4<f32>, // the flat colour, linear, with its alpha
    pull: f32,        // metres the twin is pulled toward the camera for the depth test
};
@group(3) @binding(0) var<uniform> p: XrayParams;

// The nearest the pulled depth may come: just short of the camera's own plane (view z is negative ahead).
const NEAREST_Z: f32 = -0.05;

struct FragOut {
    @location(0) color: vec4<f32>,
    @builtin(frag_depth) depth: f32,
};

@fragment
fn fragment(in: VertexOutput) -> FragOut {
    var out: FragOut;
    out.color = p.color;
    // view z grows toward zero as the fragment comes toward the camera. A fragment on the unit's far side is taken no
    // farther than the mesh's own origin (inside the unit), so its twin is never behind the unit's near side.
    let origin = get_world_from_local(in.instance_index)[3];
    let origin_z = (view.view_from_world * origin).z;
    let z = min(max(depth_ndc_to_view_z(in.position.z), origin_z) + p.pull, NEAREST_Z);
    out.depth = view_z_to_depth_ndc(z);
    return out;
}
