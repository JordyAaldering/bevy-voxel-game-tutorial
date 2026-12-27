//! `LightPlugin`: makes the chunk light visible.

use super::ChunkLightMaterial;

use bevy::prelude::*;

/// Registers [`ChunkLightMaterial`], which every chunk mesh uses to render its baked light.
///
/// It has no systems: the light itself is computed as a phase of the chunk generation in `VoxelWorldPlugin`, and
/// `SkyPlugin` updates the brightness of the sky in the material.
pub struct LightPlugin;

impl Plugin for LightPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(MaterialPlugin::<ChunkLightMaterial>::default());
    }
}
