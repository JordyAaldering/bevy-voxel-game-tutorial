//! Tests of saving and loading chunks. The files go to a temporary directory, see `TestSaveDir`.

use super::*;
use crate::save_dir::TestSaveDir;

#[cfg(until18)]
const DIRT: VoxelType = VoxelType::Dirt;
#[cfg(until18)]
const STONE: VoxelType = VoxelType::Stone;
#[cfg(since19)]
const DIRT: VoxelType = VoxelType::from_terrain(crate::TerrainType::Dirt);
#[cfg(since19)]
const STONE: VoxelType = VoxelType::from_block(crate::BlockType::BrickGrey);

/// A chunk with a few voxels, also in the first and the last position.
fn chunk(coord: ChunkCoord) -> ChunkData {
    let mut chunk = ChunkData::new(coord, Entity::PLACEHOLDER);
    chunk[VoxelCoord::new(0, 0, 0)] = DIRT;
    chunk[VoxelCoord::new(1, 2, 3)] = STONE;
    chunk[VoxelCoord::new(CHUNK_WIDTH - 1, CHUNK_HEIGHT - 1, CHUNK_WIDTH - 1)] = DIRT;
    chunk
}

/// The voxels in a form that can be compared in every chapter.
fn voxels(chunk: &ChunkData) -> Vec<u8> {
    chunk.iter().flat_map(|(_, voxel)| wincode::serialize(&voxel).unwrap()).collect()
}

#[test]
fn a_saved_chunk_loads_with_the_same_voxels() {
    let dir = TestSaveDir::new();
    let entity = Entity::from_raw_u32(7).unwrap();

    for coord in [ChunkCoord::new(0, 0), ChunkCoord::new(-1, 1), ChunkCoord::new(1, -1)] {
        let mut saved = chunk(coord);
        // Every chunk is different, so a mixed up file is noticed
        saved[VoxelCoord::new((coord.x + 4) as usize, 1, 0)] = DIRT;
        assert!(ChunkData::load(coord, entity).is_none(), "{coord} is not saved yet");
        saved.save();

        let loaded = ChunkData::load(coord, entity).unwrap();
        assert_eq!(loaded.coord, coord);
        assert!(voxels(&loaded) == voxels(&saved), "{coord}");
        // The entity of the saved chunk doesn't exist any more
        assert_eq!(loaded.entity(), Some(entity));
    }

    assert_eq!(dir.files(), ["chunk_-1_1.bin", "chunk_0_0.bin", "chunk_1_-1.bin"]);
}

#[test]
fn saving_again_replaces_the_file() {
    let dir = TestSaveDir::new();
    let coord = ChunkCoord::new(-2, -3);
    chunk(coord).save();

    let mut edited = chunk(coord);
    edited[VoxelCoord::new(2, 2, 2)] = STONE;
    edited.save();

    let loaded = ChunkData::load(coord, Entity::PLACEHOLDER).unwrap();
    assert!(voxels(&loaded) == voxels(&edited));
    assert_eq!(dir.files(), ["chunk_-2_-3.bin"]);
}

/// The mesh (and the light, since chapter 23) is not in the file, so a finished chunk has to redo those phases.
#[test]
fn phases_whose_result_is_not_saved_run_again() {
    let _dir = TestSaveDir::new();
    let coord = ChunkCoord::new(0, 0);
    let load_after = |phase| {
        let mut chunk = chunk(coord);
        chunk.generation_phase = phase;
        chunk.save();
        ChunkData::load(coord, Entity::PLACEHOLDER).unwrap().generation_phase
    };

    #[cfg(until22)]
    let first_unsaved = ChunkGenerationPhase::Mesh;
    #[cfg(since23)]
    let first_unsaved = ChunkGenerationPhase::Lighting;
    assert_eq!(load_after(ChunkGenerationPhase::Done), first_unsaved);
    assert_eq!(load_after(ChunkGenerationPhase::Mesh), first_unsaved);
    assert_eq!(load_after(first_unsaved), first_unsaved);

    // A chunk that was saved halfway continues where it was
    assert_eq!(load_after(ChunkGenerationPhase::Height), ChunkGenerationPhase::Height);
    #[cfg(since16)]
    assert_eq!(load_after(ChunkGenerationPhase::Structures), ChunkGenerationPhase::Structures);
}

#[test]
fn unreadable_files_are_not_loaded() {
    let dir = TestSaveDir::new();
    let coord = ChunkCoord::new(5, -5);
    chunk(coord).save();
    let path = dir.path().join(coord.filename());
    let bytes = fs::read(&path).unwrap();

    // The file of another chunk
    let other = ChunkCoord::new(-5, 5);
    fs::copy(&path, dir.path().join(other.filename())).unwrap();
    assert!(ChunkData::load(other, Entity::PLACEHOLDER).is_none());

    // A file that is cut off, or empty
    for length in [bytes.len() / 2, 0] {
        fs::write(&path, &bytes[..length]).unwrap();
        assert!(ChunkData::load(coord, Entity::PLACEHOLDER).is_none(), "{length} bytes");
    }
}

#[cfg(since22)]
#[test]
fn mesh_structures_are_saved_with_the_chunk() {
    use crate::{OriginOffset, WorldCoord};

    let _dir = TestSaveDir::new();
    let coord = ChunkCoord::new(-1, 0);
    let mut saved = chunk(coord);
    let occupied = VoxelType::occupied(OriginOffset::new(-8, 7, -1).unwrap());
    saved[VoxelCoord::new(4, 4, 4)] = occupied;
    saved.meshes.push(MeshInstance {
        mesh: "oak".into(),
        origin: WorldCoord::new(-1, 5, 0),
        quarter_turns: 3,
    });
    saved.save();

    let loaded = ChunkData::load(coord, Entity::PLACEHOLDER).unwrap();
    assert_eq!(loaded[VoxelCoord::new(4, 4, 4)], occupied);
    let [instance] = loaded.meshes.as_slice() else {
        panic!("expected one mesh structure, not {:?}", loaded.meshes);
    };
    assert_eq!(instance.mesh, "oak");
    assert_eq!(instance.origin, WorldCoord::new(-1, 5, 0));
    assert_eq!(instance.quarter_turns, 3);
}
