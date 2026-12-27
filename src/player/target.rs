//! Finds what the player looks at.
//!
//! Introduced in chapter 8. A plain module with a `SystemParam`; the selection outline and the breaking and placing of
//! blocks in `player_input.rs` both use it, so what is highlighted is always what a click acts on.

use super::PlayerCamera;
#[cfg(since19)]
use crate::ExplicitAirBlocks;
#[cfg(since22)]
use crate::{MeshPicker, WorldHit};
#[cfg(until21)]
use crate::{VoxelHit, find_voxel};
use crate::{VoxelWorld, WorldCoord};

use bevy::{ecs::system::SystemParam, prelude::*};

/// How far the player can reach, in blocks.
const INTERACTION_DISTANCE: f32 = 5.0;

/// Everything that is needed to find what the player looks at, as one system parameter.
///
/// The systems that use it don't have to know which resources the search reads. Like a system with a `Single`, they are
/// skipped when there is no player camera.
#[derive(SystemParam)]
pub(super) struct TargetFinder<'w, 's> {
    world: Res<'w, VoxelWorld>,
    camera: Single<'w, 's, &'static GlobalTransform, With<PlayerCamera>>,
    #[cfg(since19)]
    air: Res<'w, ExplicitAirBlocks>,
    #[cfg(since22)]
    picker: MeshPicker<'w, 's>,
}

impl TargetFinder<'_, '_> {
    /// The first voxel in the direction of the camera, or `None` if nothing is within reach.
    /// Since chapter 19 it also stops at explicit air, see `ExplicitAirBlocks`.
    ///
    /// Takes `self`, because a system looks only once per run. Performance: at most a few steps through the voxel grid.
    #[cfg(until21)]
    pub(super) fn find(self) -> Option<VoxelHit> {
        #[cfg(until18)]
        let is_target = |pos: WorldCoord| self.world.is_solid(pos);
        #[cfg(since19)]
        let is_target = |pos: WorldCoord| self.world.is_solid(pos) || self.air.coords.contains(&pos);

        find_voxel(is_target, self.camera.translation(), self.camera.forward(), INTERACTION_DISTANCE)
    }

    /// The first voxel or mesh structure in the direction of the camera, or `None` if nothing is within reach.
    /// It also stops at the explicit air of the structure editor.
    ///
    /// Takes `self`, because a system looks only once per run. Performance: it casts a ray against the placed mesh
    /// structures, so only call it when the target is needed.
    #[cfg(since22)]
    pub(super) fn find(mut self) -> Option<WorldHit> {
        // Occupied voxels are skipped; the mesh inside them is hit precisely instead
        let is_target = |pos: WorldCoord| {
            self.world.get_voxel(pos).is_some_and(|voxel| voxel.is_solid() && !voxel.is_occupied())
                || self.air.coords.contains(&pos)
        };

        self.picker.find_target(is_target, self.camera.translation(), self.camera.forward(), INTERACTION_DISTANCE)
    }
}
