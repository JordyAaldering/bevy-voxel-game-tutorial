//! Spawns chunks around the player and retires and despawns the ones that fall out of range.
//!
//! Introduced in chapter 10 for the infinite world; chapter 19 adds the empty-world variants used by the structure
//! editor. `VoxelWorldPlugin` registers the loading systems at the start of its `Update` chain; for the empty world it
//! registers `spawn_empty_world_chunks` in `Startup` and only `spawn_empty_chunks_around_player` in `Update` (empty
//! chunks are never retired or despawned).

use super::load_radius::{chunk_is_in_despawn_radius, chunk_is_in_spawn_radius};
use super::*;

#[cfg(since19)]
const EMPTY_WORLD_CHUNK_RADIUS: i32 = 2;

#[cfg(since19)]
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

#[cfg(since19)]
pub(super) fn spawn_empty_chunks_around_player(
    mut commands: Commands,
    mut world: ResMut<VoxelWorld>,
    material: Res<ChunkMaterial>,
    player: Single<&Transform, With<Player>>,
) {
    let center = ChunkCoord::from_position(player.translation.x, player.translation.z);
    let radius = EMPTY_WORLD_CHUNK_RADIUS;
    let coords: Vec<_> = (-radius..=radius)
        .flat_map(|z| (-radius..=radius).map(move |x| ChunkCoord::new(center.x + x, center.z + z)))
        .collect();

    for coord in coords {
        if let Some(entity) = world.spawn_empty_chunk(&mut commands, coord) {
            commands.entity(entity).insert(MeshMaterial3d(material.0.clone()));
        }
    }
}

pub(super) fn spawn_chunks_around_player(
    mut commands: Commands,
    mut world: ResMut<VoxelWorld>,
    material: Res<ChunkMaterial>,
    player: Single<&Transform, With<Player>>,
    #[cfg(until12)] config: Res<crate::TerrainConfig>,
) {
    let center = ChunkCoord::from_position(player.translation.x, player.translation.z);
    let player_position = player.translation.xz();
    let load_radius_chunks = chunk_load_radius();

    for dz in -load_radius_chunks..=load_radius_chunks {
        for dx in -load_radius_chunks..=load_radius_chunks {
            let coord = ChunkCoord::new(center.x + dx, center.z + dz);

            if !chunk_is_in_spawn_radius(coord, player_position) || world.is_loaded(coord) {
                continue;
            }

            #[cfg(until12)]
            let entity = world.spawn_chunk(&mut commands, coord, |chunk| crate::generate_chunk(chunk, &config));
            #[cfg(since13)]
            let entity = world.spawn_chunk(&mut commands, coord);
            commands.entity(entity).insert(MeshMaterial3d(material.0.clone()));
        }
    }
}

pub(super) fn retire_distant_chunks(
    mut commands: Commands,
    player: Single<&Transform, With<Player>>,
    chunks: Query<(Entity, &Chunk, Has<NeedsDespawn>)>,
) {
    let player_position = player.translation.xz();

    for (entity, chunk, retired) in &chunks {
        let in_range = chunk_is_in_despawn_radius(chunk.coord, player_position);

        if !in_range && !retired {
            commands.entity(entity).insert(NeedsDespawn);
        } else if in_range && retired {
            commands.entity(entity).remove::<NeedsDespawn>();
        }
    }
}

pub(super) fn despawn_retired_chunks(
    mut commands: Commands,
    mut world: ResMut<VoxelWorld>,
    retired_chunks: Query<(Entity, &Chunk), With<NeedsDespawn>>,
) {
    for (entity, chunk) in &retired_chunks {
        trace!("Despawning chunk {}", chunk.coord);
        // Keep the voxel data; only the entity goes away
        if let Some(data) = world.chunks.get_mut(&chunk.coord) {
            Arc::make_mut(data).clear_entity();

            #[cfg(since14)]
            data.save();
        }

        commands.entity(entity).despawn();
    }
}
