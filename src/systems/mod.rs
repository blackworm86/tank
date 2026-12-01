//! The systems layer (sistemi): units, the tank, squads, combat, collapses.
//!
//! Empty in P0. P2 brings the tank, P3 destruction and collapses, P4 the infantry (production/porting-plan.md).

use bevy::prelude::*;

/// The systems layer. Holds nothing yet; it is in the app so every layer has its place from the start.
///
/// ```
/// let mut app = bevy::prelude::App::new();
/// app.add_plugins(rustline::systems::SystemsPlugin);
/// ```
pub struct SystemsPlugin;

impl Plugin for SystemsPlugin {
    fn build(&self, _app: &mut App) {}
}
