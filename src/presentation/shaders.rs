//! The game's own shaders, built into the program.
//!
//! A material's bind group layout is compiled into the program (`#[texture(n)]` and the like), while a shader read
//! from `assets/shaders/` at start is whatever the folder holds at that moment. When the two come from different
//! states of the sources (a build left from before a change, a folder edited while the game starts), the shader asks
//! for a binding the layout lacks: wgpu stops the first frame with «Shader global ResourceBinding { group: 3,
//! binding: 7 } is not available in the pipeline layout» and Bevy closes the game. Built in, every shader is the
//! one its program was compiled with. `tests/shader_bindings.rs` checks that the files agree with their structs.

use bevy::asset::io::embedded::EmbeddedAssetRegistry;
use bevy::prelude::*;
use std::path::{Path, PathBuf};

/// Where the built-in shaders are found by the asset server: `embedded://rustline/shaders/<file>`.
pub const PREFIX: &str = "embedded://rustline/shaders/";

/// Every shader of the game, by file name, with its text as it was when the program was built.
pub const SHADERS: [(&str, &[u8]); 8] = [
    ("voxel_env_world.wesl", include_bytes!("../../assets/shaders/voxel_env_world.wesl")),
    ("spatial_unit_xray.wesl", include_bytes!("../../assets/shaders/spatial_unit_xray.wesl")),
    ("spatial_unit_smoke_xray.wesl", include_bytes!("../../assets/shaders/spatial_unit_smoke_xray.wesl")),
    ("spatial_fx_sprite.wesl", include_bytes!("../../assets/shaders/spatial_fx_sprite.wesl")),
    ("spatial_map_fog.wesl", include_bytes!("../../assets/shaders/spatial_map_fog.wesl")),
    ("post_fx_shoulder.wesl", include_bytes!("../../assets/shaders/post_fx_shoulder.wesl")),
    ("post_fx_pixel_units.wesl", include_bytes!("../../assets/shaders/post_fx_pixel_units.wesl")),
    ("post_fx_plumes.wesl", include_bytes!("../../assets/shaders/post_fx_plumes.wesl")),
];

/// Registers [`SHADERS`] with the `embedded` asset source. It goes before the plugins whose materials load them.
pub fn embed(app: &mut App) {
    let registry = app.world_mut().resource_mut::<EmbeddedAssetRegistry>();
    for (name, text) in SHADERS {
        registry.insert_asset(PathBuf::new(), &Path::new("rustline/shaders").join(name), text);
    }
}
