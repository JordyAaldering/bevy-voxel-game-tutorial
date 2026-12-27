#[cfg(since13)]
mod phase;
#[cfg(since19)]
mod terrain_mesh;
#[cfg(all(test, since14))]
mod tests;

#[cfg(since13)]
pub use phase::*;
#[cfg(since19)]
pub use terrain_mesh::*;

#[cfg(since23)]
use crate::ChunkLight;
#[cfg(since22)]
use crate::MeshInstance;
#[cfg(since15)]
use crate::VoxelAtlas;
use crate::{CHUNK_HEIGHT, CHUNK_WIDTH, Direction, VoxelCoord, VoxelType};
#[cfg(since08)]
use crate::{ChunkCoord, ChunkNeighbors, MeshData};
#[cfg(since14)]
use crate::{save_dir, write_atomic};

#[cfg(since23)]
use std::sync::Arc;
#[cfg(since14)]
use std::{fs, io, path::PathBuf};

#[cfg(since08)]
use bevy::prelude::*;

/// ECS component of a chunk. The voxels are not in here but in the `VoxelWorld`, under the same `coord`.
///
/// Since chapter 13 it requires `InheritedVisibility`, so every chunk entity gets one without naming it in the spawn
/// call. Bevy warns about children with a mesh whose parent does not have it.
#[cfg(since08)]
#[derive(Component)]
#[cfg_attr(since13, require(InheritedVisibility))]
pub struct Chunk {
    pub coord: ChunkCoord,
}

/// Marker component for a chunk that needs to be remeshed.
/// This is added when a chunk is modified, and removed when a mesh generation task is spawned.
/// If a chunk is modified whilst its mesh is being generated, it will remain dirty and be remeshed again once
/// the task is finished.
#[cfg(all(since08, until12))]
#[derive(Component)]
#[component(storage = "SparseSet")]
pub struct NeedsRemesh;

/// Marker component for a chunk that is out of range. `retire_distant_chunks` adds it, or removes it when the chunk is
/// in range again.
///
/// Only for chunks: `despawn_retired_chunks` despawns every entity that has it.
#[cfg(since10)]
#[derive(Component)]
#[component(storage = "SparseSet")]
pub struct NeedsDespawn;

#[derive(Clone)]
#[cfg_attr(since14, derive(wincode::SchemaWrite, wincode::SchemaRead))]
pub struct ChunkData {
    #[cfg(since08)]
    pub coord: ChunkCoord,
    voxels: [VoxelType; CHUNK_WIDTH * CHUNK_HEIGHT * CHUNK_WIDTH],
    #[cfg(since08)]
    #[cfg_attr(since14, wincode(skip))]
    entity: Option<Entity>,
    #[cfg(since13)]
    pub generation_phase: ChunkGenerationPhase,
    /// The block and sky light levels of all voxels in the chunk.
    #[cfg(since23)]
    #[wincode(skip)]
    pub light: Option<Arc<ChunkLight>>,
    /// Increased whenever the light has to be computed again, so that outdated lighting tasks can be discarded.
    #[cfg(since23)]
    #[wincode(skip)]
    pub light_version: u32,
    /// The mesh structures whose origin lies in this chunk.
    #[cfg(since22)]
    pub meshes: Vec<MeshInstance>,
}

#[cfg(since08)]
impl Chunk {
    pub fn new(coord: ChunkCoord) -> Self {
        Self { coord }
    }
}

impl ChunkData {
    #[cfg(until07)]
    pub fn new() -> Self {
        Self {
            voxels: [VoxelType::Air; _],
        }
    }

    #[cfg(since13)]
    pub fn set_voxels(&mut self, other: ChunkData) {
        self.voxels = other.voxels;
    }

    pub fn get_neighbor_voxel(&self, pos: VoxelCoord, direction: Direction) -> Option<VoxelType> {
        let neighbor_pos = pos + direction;
        if neighbor_pos.in_bounds() {
            Some(self[neighbor_pos])
        } else {
            None
        }
    }

    pub fn iter(&self) -> impl Iterator<Item = (VoxelCoord, VoxelType)> {
        (0..CHUNK_WIDTH).flat_map(move |z| {
            (0..CHUNK_HEIGHT).flat_map(move |y| {
                (0..CHUNK_WIDTH).map(move |x| {
                    let pos = VoxelCoord::new(x, y, z);
                    (pos, self[pos])
                })
            })
        })
    }
}

#[cfg(since08)]
impl ChunkData {
    pub fn new(coord: ChunkCoord, entity: Entity) -> Self {
        Self {
            coord,
            #[cfg(until18)]
            voxels: [VoxelType::Air; _],
            #[cfg(since19)]
            voxels: [VoxelType::AIR; _],
            entity: Some(entity),
            #[cfg(since13)]
            generation_phase: ChunkGenerationPhase::Height,
            #[cfg(since23)]
            light: None,
            #[cfg(since23)]
            light_version: 0,
            #[cfg(since22)]
            meshes: Vec::new(),
        }
    }

    pub fn entity(&self) -> Option<Entity> {
        self.entity
    }

    #[cfg(since12)]
    pub fn has_entity(&self) -> bool {
        self.entity.is_some()
    }

    pub fn set_entity(&mut self, entity: Entity) {
        debug_assert!(self.entity.is_none());
        self.entity = Some(entity);
    }

    #[cfg(since10)]
    pub fn clear_entity(&mut self) {
        self.entity = None;
    }

    /// Builds the mesh of all visible voxel faces. Since chapter 19 only of blocks: terrain has a separate mesh,
    /// see `build_terrain_mesh`.
    ///
    /// Uses owned data only, so it can run on another thread. Without a neighbor, the faces on that side are visible.
    pub fn build_mesh(
        &self,
        neighbors: &ChunkNeighbors,
        #[cfg(until14)] atlas: &TextureAtlasLayout,
        #[cfg(since15)] atlas: &VoxelAtlas,
    ) -> Mesh {
        #[cfg(until14)]
        let mut mesh = MeshData::new(atlas);
        #[cfg(since15)]
        let mut mesh = MeshData::new(atlas.layout());

        #[cfg(until18)]
        let voxels = self.iter().filter(|(_, v)| !matches!(v, VoxelType::Air));
        #[cfg(since19)]
        let voxels = self.iter().filter(|(_, v)| v.is_block());

        for (voxel_pos, voxel) in voxels {
            for direction in Direction::ALL {
                if self.is_face_visible(neighbors, voxel_pos, direction) {
                    let origin = voxel_pos.local_position();

                    #[cfg(until14)]
                    let texture = voxel.texture(direction);
                    #[cfg(since15)]
                    let texture = atlas.texture(voxel, direction, variant_seed(self.coord, voxel_pos));

                    #[cfg(since23)]
                    // A face is lit by the voxel in front of it
                    mesh.set_light(self.light_at(neighbors, voxel_pos.as_ivec3() + direction.offset()));
                    mesh.add_quad(direction, origin, texture);
                }
            }
        }

        mesh.build()
    }

    fn is_face_visible(&self, neighbors: &ChunkNeighbors, voxel_pos: VoxelCoord, direction: Direction) -> bool {
        use bevy::math::CompassQuadrant;

        if let Some(neighbor) = self.get_neighbor_voxel(voxel_pos, direction) {
            #[cfg(since19)]
            if neighbor.is_terrain() {
                return true;
            }
            return neighbor.is_transparent();
        }

        // Chunks only exist horizontally, always show the top-most but never the bottom-most faces
        let Ok(compass) = direction.try_into() else {
            return direction == Direction::Top;
        };

        // If the chunk does not exist, we assume it is empty and show the face
        let Some(neighbor_chunk) = &neighbors[compass] else {
            return true;
        };

        let neighbor_pos = match compass {
            CompassQuadrant::North => VoxelCoord { z: 0, ..voxel_pos },
            CompassQuadrant::East => VoxelCoord { x: 0, ..voxel_pos },
            CompassQuadrant::South => VoxelCoord {
                z: CHUNK_WIDTH - 1,
                ..voxel_pos
            },
            CompassQuadrant::West => VoxelCoord {
                x: CHUNK_WIDTH - 1,
                ..voxel_pos
            },
        };

        let neighbor = neighbor_chunk[neighbor_pos];
        #[cfg(since19)]
        if neighbor.is_terrain() {
            return true;
        }
        neighbor.is_transparent()
    }
}

impl std::ops::Index<VoxelCoord> for ChunkData {
    type Output = VoxelType;

    fn index(&self, pos: VoxelCoord) -> &Self::Output {
        &self.voxels[pos.index()]
    }
}

impl std::ops::IndexMut<VoxelCoord> for ChunkData {
    fn index_mut(&mut self, pos: VoxelCoord) -> &mut Self::Output {
        &mut self.voxels[pos.index()]
    }
}

#[cfg(since14)]
impl ChunkData {
    fn path(coord: ChunkCoord) -> PathBuf {
        save_dir().join(coord.filename())
    }

    pub fn save(&self) {
        let result = wincode::serialize(self)
            .map_err(|e| e.to_string())
            .and_then(|bytes| write_atomic(&Self::path(self.coord), &bytes).map_err(|e| e.to_string()));
        if let Err(error) = result {
            error!("Failed to save chunk {}: {error}", self.coord);
        }
    }

    /// Returns `None` if there is no saved chunk, or it could not be read.
    pub fn load(coord: ChunkCoord, entity: Entity) -> Option<Self> {
        let bytes = match fs::read(Self::path(coord)) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return None,
            Err(error) => {
                error!("Failed to read chunk {coord}: {error}");
                return None;
            }
        };

        match wincode::deserialize::<Self>(&bytes) {
            Ok(mut chunk) if chunk.coord == coord => {
                chunk.entity = Some(entity);
                // Meshes are not saved, so a loaded chunk always has to be meshed again
                #[cfg(until22)]
                let first_unsaved_phase = ChunkGenerationPhase::Mesh;
                #[cfg(since23)]
                // Since chapter 23, the light is not saved either
                let first_unsaved_phase = ChunkGenerationPhase::Lighting;
                chunk.generation_phase = chunk.generation_phase.min(first_unsaved_phase);
                Some(chunk)
            }
            Ok(_) => {
                error!("Saved chunk file for {coord} contains a different chunk");
                None
            }
            Err(error) => {
                error!("Failed to decode chunk {coord}: {error}");
                None
            }
        }
    }
}

/// Deterministic per-position hash, so a voxel keeps its variant when remeshed or reloaded.
#[cfg(since15)]
fn variant_seed(chunk_pos: ChunkCoord, voxel_pos: VoxelCoord) -> u32 {
    let x = chunk_pos.x.wrapping_mul(CHUNK_WIDTH as i32).wrapping_add(voxel_pos.x as i32);
    let z = chunk_pos.z.wrapping_mul(CHUNK_WIDTH as i32).wrapping_add(voxel_pos.z as i32);
    let mut h = (x as u32).wrapping_mul(0x9E37_79B1)
        ^ (voxel_pos.y as u32).wrapping_mul(0x85EB_CA77)
        ^ (z as u32).wrapping_mul(0xC2B2_AE3D);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^ (h >> 13)
}
