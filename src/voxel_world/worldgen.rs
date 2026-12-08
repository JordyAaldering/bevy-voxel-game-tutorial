//! The generation passes: pure functions that fill or change the voxels of one chunk.
//!
//! Introduced in chapter 13. They run inside the async tasks started by the `generation` module, so they take
//! plain data and never touch the ECS.

use super::*;

const SUBSURFACE_DEPTH: usize = 2;

#[cfg(all(since13, until16))]
pub(super) fn generate_chunk_height(chunk: &mut ChunkData, config: &TerrainConfig) {
    let heights = config.height.area2(config.seed, chunk.coord);
    for x in 0..CHUNK_WIDTH {
        for z in 0..CHUNK_WIDTH {
            let height = (heights[x + z * CHUNK_WIDTH] as i32 as usize).clamp(0, CHUNK_HEIGHT - 1);

            // Top layer is grass
            chunk[VoxelCoord::new(x, height, z)] = VoxelType::Grass;
            // Two layers of dirt
            for y in height.saturating_sub(SUBSURFACE_DEPTH)..height {
                chunk[VoxelCoord::new(x, y, z)] = VoxelType::Dirt;
            }
            // Below that is stone
            for y in 0..height.saturating_sub(SUBSURFACE_DEPTH) {
                chunk[VoxelCoord::new(x, y, z)] = VoxelType::Stone;
            }
        }
    }
}

#[cfg(all(since17, until18))]
pub(super) fn generate_chunk_height(chunk: &mut ChunkData, config: &WorldConfig) {
    let columns = config.columns(chunk.coord);
    for x in 0..CHUNK_WIDTH {
        for z in 0..CHUNK_WIDTH {
            let column = &columns[x + z * CHUNK_WIDTH];
            let height = column.height;

            chunk[VoxelCoord::new(x, height, z)] = column.surface;
            for y in height.saturating_sub(SUBSURFACE_DEPTH)..height {
                chunk[VoxelCoord::new(x, y, z)] = column.subsurface;
            }
            // Below that is stone
            for y in 0..height.saturating_sub(SUBSURFACE_DEPTH) {
                chunk[VoxelCoord::new(x, y, z)] = VoxelType::Stone;
            }
        }
    }
}

#[cfg(since19)]
pub(super) fn generate_chunk_height(chunk: &mut ChunkData, config: &WorldConfig) {
    let columns = config.columns(chunk.coord);
    for x in 0..CHUNK_WIDTH {
        for z in 0..CHUNK_WIDTH {
            let column = &columns[x + z * CHUNK_WIDTH];
            let height = column.height;

            let pos = VoxelCoord::new(x, height, z);
            chunk[pos] = VoxelType::from_terrain(column.surface);

            for y in height.saturating_sub(SUBSURFACE_DEPTH)..height {
                let pos = VoxelCoord::new(x, y, z);
                chunk[pos] = VoxelType::from_terrain(column.subsurface);
            }

            for y in 0..height.saturating_sub(SUBSURFACE_DEPTH) {
                let pos = VoxelCoord::new(x, y, z);
                chunk[pos] = VoxelType::from_terrain(TerrainType::Stone);
            }
        }
    }
}

/// Carves caves out of the terrain, which has to be done before structures are placed on top of it.
/// Only this chunk is read and written, the noise is a pure function of the world position.
#[cfg(since17)]
pub(super) fn generate_caves(chunk: &mut ChunkData, config: &WorldConfig, noise: &[f32]) {
    let columns = config.columns(chunk.coord);
    for x in 0..CHUNK_WIDTH {
        for z in 0..CHUNK_WIDTH {
            let height = columns[x + z * CHUNK_WIDTH].height;
            // Caves may open up at the surface, only the bottom layer is kept
            for y in 1..=height {
                let pos = VoxelCoord::new(x, y, z);
                if noise[pos.index()] > config.caves.threshold {
                    #[cfg(until18)]
                    {
                        chunk[pos] = VoxelType::Air;
                    }
                    #[cfg(since19)]
                    {
                        chunk[pos] = VoxelType::AIR;
                    }
                }
            }
        }
    }
}

/// Replaces stone with ore. Only stone is replaced, so ores do not overwrite the surface.
#[cfg(all(since17, until18))]
pub(super) fn generate_ores(chunk: &mut ChunkData, config: &WorldConfig, maps: &[Vec<f32>]) {
    for x in 0..CHUNK_WIDTH {
        for z in 0..CHUNK_WIDTH {
            for y in 0..CHUNK_HEIGHT {
                let coord = VoxelCoord::new(x, y, z);
                if chunk[coord] != VoxelType::Stone {
                    continue;
                }
                if let Some(ore) = config
                    .ores
                    .iter()
                    .zip(maps)
                    .find_map(|(ore, map)| ore.contains_noise(y as i32, map[coord.index()]).then_some(ore.voxel))
                {
                    chunk[coord] = ore;
                }
            }
        }
    }
}

/// Replaces stone with ore. Only stone is replaced, so ores do not overwrite the surface.
#[cfg(since19)]
pub(super) fn generate_ores(chunk: &mut ChunkData, config: &WorldConfig, maps: &[Vec<f32>]) {
    for x in 0..CHUNK_WIDTH {
        for z in 0..CHUNK_WIDTH {
            for y in 0..CHUNK_HEIGHT {
                let coord = VoxelCoord::new(x, y, z);
                if !chunk[coord].is_terrain_id(TerrainType::Stone) {
                    continue;
                }

                if let Some(ore) = config
                    .ores
                    .iter()
                    .zip(maps)
                    .find_map(|(ore, map)| ore.contains_noise(y as i32, map[coord.index()]).then_some(ore.voxel))
                {
                    chunk[coord] = VoxelType::from_terrain(ore);
                }
            }
        }
    }
}

#[cfg(only16)]
pub(super) fn generate_structures(coord: ChunkCoord, config: &TerrainConfig) -> Vec<WorldCoord> {
    /// Local (x, z) columns of each chunk that get a tree: one in the middle, and one in the corner
    /// whose leaves overflow into three neighbouring chunks.
    const TREE_COLUMNS: [(usize, usize); 2] = [(CHUNK_WIDTH / 2, CHUNK_WIDTH / 2), (CHUNK_WIDTH - 1, CHUNK_WIDTH - 1)];

    let heights = config.height.area2(config.seed, coord);
    let mut origins = Vec::new();
    for (x, z) in TREE_COLUMNS {
        let world_x = coord.x * CHUNK_WIDTH as i32 + x as i32;
        let world_z = coord.z * CHUNK_WIDTH as i32 + z as i32;

        // Trees stand on top of the grass
        let height = (heights[x + z * CHUNK_WIDTH] as i32 as usize).clamp(0, CHUNK_HEIGHT - 1);
        let world_y = height as i32 + 1;
        origins.push(WorldCoord::new(world_x, world_y, world_z));
    }
    origins
}

#[cfg(all(since17, until20))]
pub(super) type GeneratedStructures = Vec<WorldCoord>;
#[cfg(since21)]
pub(super) type GeneratedStructures = Vec<PlacedStructure>;

#[cfg(since17)]
pub(super) fn generate_structures(coord: ChunkCoord, config: &WorldConfig) -> GeneratedStructures {
    let columns = config.columns(coord);
    let mut origins = Vec::new();
    for z in 0..CHUNK_WIDTH {
        let world_z = coord.z * CHUNK_WIDTH as i32 + z as i32;

        for x in 0..CHUNK_WIDTH {
            let world_x = coord.x * CHUNK_WIDTH as i32 + x as i32;

            let column = &columns[x + z * CHUNK_WIDTH];
            #[cfg(until20)]
            if config.has_tree(column, world_x, world_z) {
                // Trees stand on top of the surface
                let world_y = column.height as i32 + 1;
                origins.push(WorldCoord::new(world_x, world_y, world_z));
            }
            #[cfg(since21)]
            origins.extend(config.placed_structures(column, world_x, world_z));
        }
    }
    origins
}
