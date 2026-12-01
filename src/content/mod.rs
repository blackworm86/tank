//! The content layer (contenuti): data entries with their behaviours. "A content is an entry" and "the core does not
//! know the contents" hold here as in the JS prototype (docs/architecture/rustline-modular-plan.md).
//!
//! P2: the tank's rounds ([`shells`]), read from `[[shell]]` of config/game.toml.

pub mod shells;

use bevy::prelude::*;

/// The content layer. Its entries are read with the values file; it adds no systems yet.
///
/// ```
/// let mut app = bevy::prelude::App::new();
/// app.add_plugins(rustline::content::ContentPlugin);
/// ```
pub struct ContentPlugin;

impl Plugin for ContentPlugin {
    fn build(&self, _app: &mut App) {}
}
