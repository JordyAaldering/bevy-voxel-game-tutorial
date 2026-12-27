//! The message that asks the world to change a voxel, and the system that does it.
//!
//! Introduced in chapter 8. The player input decides *what* to edit and sends a [`BlockEdit`]; only this module changes
//! the [`VoxelWorld`] for it. `VoxelWorldPlugin` registers `apply_block_edits` in `ChunkSystems::Edit`.

#[cfg(since19)]
use super::ExplicitAirBlocks;
use super::VoxelWorld;
#[cfg(since22)]
use crate::{MeshId, MeshStructures};
use crate::{VoxelType, WorldCoord};

use bevy::prelude::*;

/// A request to change the world, for example because the player clicked on a block.
///
/// Send it with a `MessageWriter` in a system that runs before `ChunkSystems::Edit`; it is then applied in the same
/// frame. A system that runs later has its edits applied in the next frame. It is one enum instead of a message type
/// per action, because messages of different types have no order between them.
#[derive(Clone, Copy, Message)]
pub enum BlockEdit {
    /// Replaces a voxel by air. Since chapter 22, a voxel of a mesh structure stays, but explicit air there goes.
    Break(WorldCoord),
    /// Puts a voxel at a position, which is usually the neighbor of the voxel that was clicked.
    Place(WorldCoord, VoxelType),
    /// Places a mesh structure, if its origin and every voxel of its footprint are free.
    #[cfg(since22)]
    PlaceMesh {
        id: MeshId,
        origin: WorldCoord,
        quarter_turns: u8,
    },
    /// Removes the mesh structure with this origin.
    #[cfg(since22)]
    RemoveMesh(WorldCoord),
}

/// Applies the edits in the order they were sent, so each one sees the result of those before it.
///
/// An edit that is not possible is ignored: the chunk may not be loaded or, since chapter 22, the voxel may belong to a
/// mesh structure. Since chapter 19 it also keeps the [`ExplicitAirBlocks`] of the structure editor up to date.
///
/// Performance: every edit notifies the chunks around it, but a chunk that is notified several times in one frame is
/// still meshed only once.
pub(super) fn apply_block_edits(
    mut commands: Commands,
    mut edits: MessageReader<BlockEdit>,
    mut world: ResMut<VoxelWorld>,
    #[cfg(since19)] mut air: ResMut<ExplicitAirBlocks>,
    #[cfg(since22)] structures: Res<MeshStructures>,
) {
    for &edit in edits.read() {
        match edit {
            BlockEdit::Break(coord) => {
                #[cfg(since22)]
                // Breaking an occupied voxel would leave a hole in its structure, see `RemoveMesh`. But a structure
                // can be placed over explicit air, which the player can still target; then only that is removed.
                if world.get_voxel(coord).is_some_and(VoxelType::is_occupied) {
                    air.coords.remove(&coord);
                    continue;
                }

                if world.get_voxel(coord).is_none() {
                    continue;
                }

                #[cfg(until18)]
                let air_voxel = VoxelType::Air;
                #[cfg(since19)]
                let air_voxel = VoxelType::AIR;
                #[cfg(since19)]
                if air.enabled && !air.coords.remove(&coord) && world.is_solid(coord) {
                    air.coords.insert(coord);
                }

                world.set_voxel(&mut commands, coord, air_voxel);
            }
            BlockEdit::Place(coord, voxel) => {
                #[cfg(until21)]
                let is_free = world.get_voxel(coord).is_some();
                #[cfg(since22)]
                // The ray of the player passes through occupied voxels, so the position is not necessarily air
                let is_free = world.get_voxel(coord).is_some_and(VoxelType::is_air);
                if !is_free {
                    continue;
                }

                #[cfg(since19)]
                if air.enabled {
                    if voxel.is_air() {
                        air.coords.insert(coord);
                    } else {
                        air.coords.remove(&coord);
                    }
                }

                world.set_voxel(&mut commands, coord, voxel);
            }
            #[cfg(since22)]
            BlockEdit::PlaceMesh {
                id,
                origin,
                quarter_turns,
            } => {
                // `place_mesh` checks the footprint, which does not have to include the origin
                if !world.get_voxel(origin).is_some_and(VoxelType::is_air) {
                    continue;
                }

                world.place_mesh(&mut commands, &structures, id, origin, quarter_turns);
            }
            #[cfg(since22)]
            BlockEdit::RemoveMesh(origin) => {
                world.remove_mesh(&mut commands, &structures, origin);
            }
        }
    }
}
