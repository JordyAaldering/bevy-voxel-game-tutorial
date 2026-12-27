//! This module contains the various coordinate types used in the voxel world
//! and some accompanying utilities for operating on axes and directions.

#[cfg(since04)]
mod chunk_coord;
mod direction;
#[cfg(all(test, since04))]
mod tests;
#[cfg(since04)]
mod voxel_coord;
#[cfg(since07)]
mod world_coord;

#[cfg(since04)]
pub use chunk_coord::ChunkCoord;
pub use direction::Direction;
#[cfg(since04)]
pub use voxel_coord::VoxelCoord;
#[cfg(since07)]
pub use world_coord::WorldCoord;
