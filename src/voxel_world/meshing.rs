//! Builds chunk meshes on background threads.
//!
//! Introduced in chapter 08. A chunk marked with [`NeedsRemesh`] gets a mesh task; the finished mesh is applied in a
//! later frame. `VoxelWorldPlugin` registers both systems in `PostUpdate`. Used until chapter 12: from chapter 13 on
//! the generation pipeline builds the meshes as its last phase, and nothing marks chunks with `NeedsRemesh` any more.

use super::{VoxelAtlas, VoxelWorld};
use crate::{Chunk, ChunkNeighbors, NeedsRemesh};

use std::sync::Arc;

use bevy::{
    prelude::*,
    tasks::{AsyncComputeTaskPool, Task, block_on, futures_lite::future},
};

/// Marker component for a chunk that is currently being meshed on another thread.
#[derive(Component)]
pub(super) struct MeshTask(Task<Mesh>);

/// Starts building the mesh of every chunk marked with [`NeedsRemesh`] on a background thread.
/// A chunk that is still being meshed stays marked, and is meshed again once that task is done.
pub(super) fn remesh_chunks(
    mut commands: Commands,
    world: Res<VoxelWorld>,
    atlas: Res<VoxelAtlas>,
    chunks: Query<(Entity, &Chunk), (With<NeedsRemesh>, Without<MeshTask>)>,
) {
    let pool = AsyncComputeTaskPool::get();

    for (entity, chunk) in &chunks {
        let Some(data) = world.get_chunk(chunk.coord) else {
            continue;
        };

        // The task cannot borrow the world, so it gets shared handles to the data it needs
        let data = Arc::clone(data);
        let neighbors = ChunkNeighbors::from(chunk.coord, &world.chunks);
        let atlas = atlas.0.clone();
        let task = pool.spawn(async move { data.build_mesh(&neighbors, &atlas) });

        commands.entity(entity).remove::<NeedsRemesh>().insert(MeshTask(task));
    }
}

/// Applies the meshes of finished [`MeshTask`]s.
pub(super) fn poll_mesh_tasks(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut tasks: Query<(Entity, &mut MeshTask, Option<&Mesh3d>)>,
) -> Result<(), BevyError> {
    for (entity, mut task, mesh3d) in &mut tasks {
        let Some(mesh) = block_on(future::poll_once(&mut task.0)) else {
            continue;
        };

        match mesh3d {
            Some(handle) => {
                // The chunk already has a mesh, so replace it
                meshes.insert(&handle.0, mesh)?;
            }
            None => {
                // The chunk does not have a mesh yet, so spawn one
                commands.entity(entity).insert(Mesh3d(meshes.add(mesh)));
            }
        }

        commands.entity(entity).remove::<MeshTask>();
    }

    Ok(())
}
