//! The generation passes: pure functions that fill or change the voxels of one chunk.
//!
//! Introduced in chapter 13. They run inside the async tasks started by the `generation` module, so they take
//! plain data and never touch the ECS.

#[cfg(until16)]
use crate::TerrainConfig;
#[cfg(since19)]
use crate::TerrainType;
#[cfg(all(since16, until20))]
use crate::WorldCoord;
use crate::{CHUNK_HEIGHT, CHUNK_WIDTH, ChunkData, VoxelCoord, VoxelType};
#[cfg(since16)]
use crate::{ChunkCoord, PlacedStructure};
#[cfg(since17)]
use crate::{ChunkGenerationPhase, WorldConfig};
#[cfg(since18)]
use crate::{GpuBackend, NoiseGenerationTask};

const SUBSURFACE_DEPTH: usize = 2;

/// The voxel below the surface layers. Ores only replace this one.
#[cfg(until18)]
const STONE: VoxelType = VoxelType::Stone;
#[cfg(since19)]
const STONE: VoxelType = VoxelType::from_terrain(TerrainType::Stone);

#[cfg(until16)]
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
                chunk[VoxelCoord::new(x, y, z)] = STONE;
            }
        }
    }
}

#[cfg(since17)]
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
                chunk[VoxelCoord::new(x, y, z)] = STONE;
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
#[cfg(since17)]
pub(super) fn generate_ores(chunk: &mut ChunkData, config: &WorldConfig, maps: &[Vec<f32>]) {
    for x in 0..CHUNK_WIDTH {
        for z in 0..CHUNK_WIDTH {
            for y in 0..CHUNK_HEIGHT {
                let coord = VoxelCoord::new(x, y, z);
                if chunk[coord] != STONE {
                    continue;
                }

                if let Some(ore) = config
                    .ores
                    .iter()
                    .zip(maps)
                    .find_map(|(ore, map)| ore.contains_noise(y as i32, map[coord.index()]).then_some(ore.voxel))
                {
                    #[cfg(since19)]
                    let ore = VoxelType::from_terrain(ore);
                    chunk[coord] = ore;
                }
            }
        }
    }
}

/// Samples the 3D noise that `phase` needs: one map per ore, one for the caves, and none for the other phases.
///
/// Slow (one sample per voxel and map), so call it inside the generation task.
#[cfg(only17)]
pub(super) fn sample_noise(phase: ChunkGenerationPhase, config: &WorldConfig, coord: ChunkCoord) -> Vec<Vec<f32>> {
    match phase {
        ChunkGenerationPhase::Ores => config
            .ores
            .iter()
            .enumerate()
            .map(|(index, ore)| ore.noise_settings().area3(config.ore_seed(index), coord))
            .collect(),
        ChunkGenerationPhase::Caves => vec![config.caves.noise.area3(config.cave_seed(), coord)],
        _ => Vec::new(),
    }
}

/// Requests the 3D noise that `phase` needs: one map per ore, one for the caves, and none for the other phases.
///
/// This only queues the work, so call it on the main thread and wait for the maps inside the generation task, with
/// [`finish_noise`].
#[cfg(since18)]
pub(super) fn request_noise(
    backend: &mut GpuBackend,
    phase: ChunkGenerationPhase,
    config: &WorldConfig,
    coord: ChunkCoord,
) -> Vec<NoiseGenerationTask> {
    match phase {
        ChunkGenerationPhase::Ores => config
            .ores
            .iter()
            .enumerate()
            .map(|(index, ore)| backend.area3(ore.noise_settings(), config.ore_seed(index), coord))
            .collect(),
        ChunkGenerationPhase::Caves => vec![backend.area3(config.caves.noise, config.cave_seed(), coord)],
        _ => Vec::new(),
    }
}

/// Waits for all maps of [`request_noise`], in the same order. Stops at the first one that failed.
#[cfg(since18)]
pub(super) async fn finish_noise(tasks: Vec<NoiseGenerationTask>) -> Result<Vec<Vec<f32>>, String> {
    let mut maps = Vec::with_capacity(tasks.len());
    for task in tasks {
        maps.push(task.result().await?);
    }

    Ok(maps)
}

#[cfg(only16)]
pub(super) fn generate_structures(coord: ChunkCoord, config: &TerrainConfig) -> Vec<PlacedStructure> {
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

#[cfg(since17)]
pub(super) fn generate_structures(coord: ChunkCoord, config: &WorldConfig) -> Vec<PlacedStructure> {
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
