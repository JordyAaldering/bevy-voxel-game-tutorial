//! `WorldGenPlugin`: loads the settings and structures that terrain generation needs.
//!
//! Introduced in chapter 16. The types themselves are in `structure.rs` and `biome.rs`; the generation systems that use
//! them belong to `VoxelWorldPlugin`.

use crate::Structures;
#[cfg(since17)]
use crate::WorldConfig;

use bevy::prelude::*;

/// Inserts the `Structures` resource and, since chapter 17, the `WorldConfig` of the world in the save directory.
///
/// Everything is loaded in `build`, so the resources exist before the first system runs (spawning the player needs the
/// terrain height). Since chapter 17 the save directory must be known by then, so add it after `SavePlugin`.
///
/// Panics if a file is invalid: with other settings, new chunks would not fit the ones that are already saved.
pub struct WorldGenPlugin;

impl Plugin for WorldGenPlugin {
    fn build(&self, app: &mut App) {
        #[cfg(since17)]
        app.insert_resource(
            WorldConfig::load_or_create().unwrap_or_else(|e| panic!("Failed to load world config: {e}")),
        );
        app.insert_resource(Structures::load().unwrap_or_else(|e| panic!("Failed to load structures: {e}")));
    }
}
