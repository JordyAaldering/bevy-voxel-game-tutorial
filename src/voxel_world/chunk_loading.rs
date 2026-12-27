//! Spawns chunks around the [`ChunkLoadCentre`] and retires and despawns the ones that fall out of range.
//!
//! Introduced in chapter 10 for the infinite world; chapter 21 adds the empty-world variants used by the structure
//! editor. `VoxelWorldPlugin` registers the loading systems in `ChunkSystems::Load`; for the empty world it
//! registers `spawn_empty_world_chunks` in `Startup` and only `spawn_empty_chunks_around_centre` in `Update` (empty
//! chunks are never retired or despawned).

use super::load_radius::{chunk_is_in_despawn_radius, chunk_is_in_spawn_radius};
use super::{ChunkMaterial, VoxelWorld, chunk_load_radius};
use crate::{Chunk, ChunkCoord, NeedsDespawn};
#[cfg(until12)]
use crate::{TerrainConfig, generate_chunk};

use std::sync::Arc;

use bevy::prelude::*;

/// The horizontal position (x and z) that chunks are loaded around, or `None` as long as nobody has set it.
///
/// The world only reads it. The player plugin moves it along with the player, in a system that runs before
/// `ChunkSystems::Load`, so the world doesn't need to know that there is a player. While it is `None` no chunks are
/// spawned or retired. It has no default position, because the chunks around it would be loaded for nothing when the
/// player starts somewhere else.
#[derive(Default, Resource)]
pub struct ChunkLoadCentre(pub Option<Vec2>);

#[cfg(since21)]
const EMPTY_WORLD_CHUNK_RADIUS: i32 = 2;

#[cfg(since21)]
pub(super) fn spawn_empty_world_chunks(
    mut commands: Commands,
    mut world: ResMut<VoxelWorld>,
    material: Res<ChunkMaterial>,
) {
    let radius = EMPTY_WORLD_CHUNK_RADIUS;
    for z in -radius..=radius {
        for x in -radius..=radius {
            let coord = ChunkCoord::new(x, z);
            if let Some(entity) = world.spawn_empty_chunk(&mut commands, coord) {
                commands.entity(entity).insert(MeshMaterial3d(material.0.clone()));
            }
        }
    }
}

#[cfg(since21)]
pub(super) fn spawn_empty_chunks_around_centre(
    mut commands: Commands,
    mut world: ResMut<VoxelWorld>,
    material: Res<ChunkMaterial>,
    centre: Res<ChunkLoadCentre>,
) {
    let Some(centre) = centre.0 else {
        return;
    };
    let centre_chunk = ChunkCoord::from_position(centre.x, centre.y);
    let radius = EMPTY_WORLD_CHUNK_RADIUS;
    let coords: Vec<_> = (-radius..=radius)
        .flat_map(|z| (-radius..=radius).map(move |x| ChunkCoord::new(centre_chunk.x + x, centre_chunk.z + z)))
        .collect();

    for coord in coords {
        if let Some(entity) = world.spawn_empty_chunk(&mut commands, coord) {
            commands.entity(entity).insert(MeshMaterial3d(material.0.clone()));
        }
    }
}

pub(super) fn spawn_chunks_around_centre(
    mut commands: Commands,
    mut world: ResMut<VoxelWorld>,
    material: Res<ChunkMaterial>,
    centre: Res<ChunkLoadCentre>,
    #[cfg(until12)] config: Res<TerrainConfig>,
) {
    let Some(centre) = centre.0 else {
        return;
    };
    let centre_chunk = ChunkCoord::from_position(centre.x, centre.y);
    let load_radius_chunks = chunk_load_radius();

    for dz in -load_radius_chunks..=load_radius_chunks {
        for dx in -load_radius_chunks..=load_radius_chunks {
            let coord = ChunkCoord::new(centre_chunk.x + dx, centre_chunk.z + dz);

            if !chunk_is_in_spawn_radius(coord, centre) || world.is_loaded(coord) {
                continue;
            }

            #[cfg(until12)]
            let entity = world.spawn_chunk(&mut commands, coord, |chunk| generate_chunk(chunk, &config));
            #[cfg(since13)]
            let entity = world.spawn_chunk(&mut commands, coord);
            commands.entity(entity).insert(MeshMaterial3d(material.0.clone()));
        }
    }
}

pub(super) fn retire_distant_chunks(
    mut commands: Commands,
    centre: Res<ChunkLoadCentre>,
    chunks: Query<(Entity, &Chunk, Has<NeedsDespawn>)>,
) {
    let Some(centre) = centre.0 else {
        return;
    };

    for (entity, chunk, retired) in &chunks {
        let in_range = chunk_is_in_despawn_radius(chunk.coord, centre);

        if !in_range && !retired {
            commands.entity(entity).insert(NeedsDespawn);
        } else if in_range && retired {
            commands.entity(entity).remove::<NeedsDespawn>();
        }
    }
}

/// Despawns the chunks marked with [`NeedsDespawn`], and since chapter 14 saves them first. Their voxel data stays in
/// the [`VoxelWorld`].
///
/// `despawn_all` looks for the marker when the command is applied, not when this system runs. Both find the same
/// chunks, because only `retire_distant_chunks` changes the marker, and its commands are applied before this system.
pub(super) fn despawn_retired_chunks(
    mut commands: Commands,
    mut world: ResMut<VoxelWorld>,
    retired_chunks: Query<&Chunk, With<NeedsDespawn>>,
) {
    for chunk in &retired_chunks {
        trace!("Despawning chunk {}", chunk.coord);
        // Keep the voxel data; only the entity goes away
        if let Some(data) = world.chunks.get_mut(&chunk.coord) {
            Arc::make_mut(data).clear_entity();

            #[cfg(since14)]
            data.save();
        }
    }

    commands.despawn_all::<With<NeedsDespawn>>();
}
