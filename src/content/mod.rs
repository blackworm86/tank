//! The content layer (contenuti): data entries with their behaviours. "A content is an entry" and "the core does not
//! know the contents" hold here as in the JS prototype (docs/architecture/rustline-modular-plan.md).
//!
//! Empty in P0; the first entries come with the tank's rounds in P2.

use bevy::prelude::*;

/// The content layer. Holds nothing yet; it is in the app so every layer has its place from the start.
///
/// ```
/// let mut app = bevy::prelude::App::new();
/// app.add_plugins(rustline::content::ContentPlugin);
/// ```
pub struct ContentPlugin;

impl Plugin for ContentPlugin {
    fn build(&self, _app: &mut App) {}
}
