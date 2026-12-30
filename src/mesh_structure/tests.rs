//! Tests of the mesh structure data, its packing and its placement in the voxel world.

use super::*;
use crate::{BlockType, CHUNK_WIDTH, ChunkCoord, ChunkData, ChunkGenerationPhase, StructureAsset, WorldConfig};

#[test]
fn origin_offset_survives_packing() {
    for x in -8..=7 {
        for y in -8..=7 {
            for z in -8..=7 {
                let offset = OriginOffset::new(x, y, z).unwrap();
                assert!(offset.to_bits() < 1 << 12);
                assert_eq!(OriginOffset::from_bits(offset.to_bits()), offset);
                assert_eq!(VoxelType::occupied(offset).origin_offset(), Some(offset));
            }
        }
    }
    assert!(OriginOffset::new(8, 0, 0).is_none());
    assert!(OriginOffset::new(0, -9, 0).is_none());
}

#[test]
fn occupied_voxels_are_solid_but_transparent() {
    let voxel = VoxelType::occupied(OriginOffset::new(0, -3, 0).unwrap());
    assert!(voxel.is_occupied() && voxel.is_solid() && voxel.is_transparent());
    assert!(!voxel.is_block() && !voxel.is_terrain() && !voxel.is_air());
    assert_eq!(VoxelType::from_block(BlockType::Log).origin_offset(), None);
}

#[test]
fn fixed_footprint_rotates_like_the_mesh() {
    let structure = MeshStructure {
        name: "bench".into(),
        preview: String::new(),
        variants: vec![String::new()],
        scale: 1.0,
        rotation: MeshRotation::Fixed,
        voxels: vec![WorldCoord::new(1, 0, 0)],
        scenes: Vec::new(),
        preview_image: Handle::default(),
    };
    for quarter_turns in 0..4 {
        let rotated = structure.footprint(quarter_turns).next().unwrap();
        let expected = Quat::from_rotation_y(quarter_turns as f32 * std::f32::consts::FRAC_PI_2) * Vec3::X;
        assert!(rotated.position().distance(expected) < 1e-5, "{quarter_turns}: {rotated} != {expected}");
    }
}

#[test]
fn fixed_structures_face_the_player() {
    // Looking towards -z, the front (+z) should stay as it is
    assert_eq!(quarter_turns_facing(Vec3::NEG_Z), 0);
    let look = Vec3::new(0.3, -0.2, 0.9);
    let front = Quat::from_rotation_y(quarter_turns_facing(look) as f32 * std::f32::consts::FRAC_PI_2) * Vec3::Z;
    assert!(front.dot(-look) > 0.0);
}

#[test]
fn placing_and_removing_keeps_voxels_and_instances_in_sync() {
    use bevy::ecs::world::CommandQueue;

    let structures = MeshStructures::load().unwrap();
    let oak = structures.id("oak").unwrap();

    let mut ecs = World::new();
    let mut world = VoxelWorld::from_world(&mut ecs);
    for z in -1..=1 {
        for x in -1..=1 {
            let coord = ChunkCoord::new(x, z);
            let mut chunk = ChunkData::new(coord, Entity::PLACEHOLDER);
            chunk.generation_phase = ChunkGenerationPhase::Done;
            world.chunks.insert(coord, Arc::new(chunk));
        }
    }
    let mut queue = CommandQueue::default();
    let mut commands = Commands::new(&mut queue, &ecs);

    // On the corner of a chunk, the origin chunk is not the chunk of every voxel
    let origin = WorldCoord::new(-1, 10, -1);
    assert!(world.place_mesh(&mut commands, &structures, oak, origin, 0));
    assert_eq!(world.mesh_instance(origin).unwrap().mesh, "oak");
    for y in 10..14 {
        assert_eq!(world.mesh_origin(WorldCoord::new(-1, y, -1)), Some(origin));
    }
    assert_eq!(world.mesh_origin(WorldCoord::new(-1, 14, -1)), None);

    // The footprint is taken, so a second tree cannot be placed inside it
    assert!(!world.place_mesh(&mut commands, &structures, oak, WorldCoord::new(-1, 12, -1), 0));

    assert!(world.remove_mesh(&mut commands, &structures, origin));
    assert!(world.mesh_instance(origin).is_none());
    for y in 10..14 {
        assert_eq!(world.get_voxel(WorldCoord::new(-1, y, -1)), Some(VoxelType::AIR));
    }
}

#[test]
fn default_biomes_place_trees() {
    let config = WorldConfig::default();
    let mut trees = 0;
    for chunk in 0..64 {
        let coord = ChunkCoord::new(chunk % 8, chunk / 8);
        for (index, column) in config.columns(coord).iter().enumerate() {
            let x = coord.x * CHUNK_WIDTH as i32 + (index % CHUNK_WIDTH) as i32;
            let z = coord.z * CHUNK_WIDTH as i32 + (index / CHUNK_WIDTH) as i32;
            trees += config
                .placed_structures(column, x, z)
                .iter()
                .filter(|placed| matches!(placed.asset, StructureAsset::Mesh(_)))
                .count();
        }
    }
    assert!(trees > 0);
}

#[test]
fn meshes_toml_is_valid() {
    let structures = MeshStructures::load().unwrap();
    assert!(structures.id("oak").is_some());
    assert!(structures.id("spruce").is_some());
}
