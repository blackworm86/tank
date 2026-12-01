//! The world layer (mondo): voxels, generation, relief, paths.
//!
//! Empty in P0. P1 brings the brickmap world and its renderer (production/porting-plan.md), rewritten from the voxel
//! spike's DESIGN.md (ADR-0001, Decision 4).

use bevy::prelude::*;

/// The world layer. Holds nothing yet; it is in the app so every layer has its place from the start.
///
/// ```
/// let mut app = bevy::prelude::App::new();
/// app.add_plugins(rustline::world::WorldPlugin);
/// ```
pub struct WorldPlugin;

impl Plugin for WorldPlugin {
    fn build(&self, _app: &mut App) {}
}
