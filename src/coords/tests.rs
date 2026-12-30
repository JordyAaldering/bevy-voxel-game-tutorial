//! Tests of the conversions between the coordinate types, mostly at negative coordinates and on chunk borders.
//!
//! They only use the chunk size of the crate root, which is not the same in every chapter.

use super::*;
use crate::{CHUNK_HEIGHT, CHUNK_WIDTH};

#[cfg(since07)]
use bevy::math::CompassQuadrant;
#[cfg(since10)]
use bevy::math::Vec3;

const WIDTH: i32 = CHUNK_WIDTH as i32;

#[test]
fn every_voxel_of_a_chunk_has_its_own_index() {
    let mut used = vec![false; CHUNK_WIDTH * CHUNK_HEIGHT * CHUNK_WIDTH];
    for z in 0..CHUNK_WIDTH {
        for y in 0..CHUNK_HEIGHT {
            for x in 0..CHUNK_WIDTH {
                let index = VoxelCoord::new(x, y, z).index();
                assert!(!used[index]);
                used[index] = true;
            }
        }
    }
    assert!(used.iter().all(|&used| used));
}

#[test]
fn a_step_out_of_the_chunk_is_out_of_bounds() {
    let first = VoxelCoord::new(0, 0, 0);
    let last = VoxelCoord::new(CHUNK_WIDTH - 1, CHUNK_HEIGHT - 1, CHUNK_WIDTH - 1);
    for (positive, negative) in [
        (Direction::Right, Direction::Left),
        (Direction::Top, Direction::Bottom),
        (Direction::Front, Direction::Back),
    ] {
        assert!((first + positive).in_bounds() && !(first + negative).in_bounds());
        assert!((last + negative).in_bounds() && !(last + positive).in_bounds());
        assert_eq!(first + positive + negative, first);
    }
}

#[test]
fn chunk_positions_are_multiples_of_the_width() {
    assert_eq!(ChunkCoord::new(-2, 3).position().to_array(), [-2.0 * WIDTH as f32, 0.0, 3.0 * WIDTH as f32]);
}

/// Coordinates on both sides of the chunk borders around 0, with their chunk and the position in that chunk.
#[cfg(since07)]
const BORDERS: [(i32, i32, usize); 7] = [
    (-WIDTH - 1, -2, CHUNK_WIDTH - 1),
    (-WIDTH, -1, 0),
    (-1, -1, CHUNK_WIDTH - 1),
    (0, 0, 0),
    (1, 0, 1),
    (WIDTH - 1, 0, CHUNK_WIDTH - 1),
    (WIDTH, 1, 0),
];

#[cfg(since07)]
#[test]
fn world_coordinates_split_into_chunk_and_voxel() {
    for (x, chunk_x, local_x) in BORDERS {
        for (z, chunk_z, local_z) in BORDERS {
            let pos = WorldCoord::new(x, 1, z);
            let (chunk, voxel) = (ChunkCoord::new(chunk_x, chunk_z), VoxelCoord::new(local_x, 1, local_z));
            assert_eq!((pos.chunk_coord(), pos.local_coord()), (chunk, voxel), "{pos}");
            assert_eq!(WorldCoord::from(chunk, voxel), pos);
            assert_eq!(chunk.position() + voxel.local_position(), pos.position());
        }
    }
}

#[cfg(since07)]
#[test]
fn the_world_is_only_bounded_vertically() {
    let far = 1_000_000;
    assert!(WorldCoord::new(-far, 0, far).in_bounds());
    assert!(WorldCoord::new(far, CHUNK_HEIGHT as i32 - 1, -far).in_bounds());
    assert!(!WorldCoord::new(0, -1, 0).in_bounds());
    assert!(!WorldCoord::new(0, CHUNK_HEIGHT as i32, 0).in_bounds());
}

/// The mesher looks up a neighbor as chunk plus compass direction, while an edit steps through world coordinates. Both
/// must find the same chunk.
#[cfg(since07)]
#[test]
fn a_step_over_a_chunk_border_ends_in_the_neighbor() {
    for chunk in [ChunkCoord::new(0, 0), ChunkCoord::new(-1, -1), ChunkCoord::new(-3, 2)] {
        for direction in Direction::ALL {
            let Ok(compass): Result<CompassQuadrant, _> = direction.try_into() else {
                continue;
            };

            // The far corner is on the border in the positive directions, and the near corner in the negative ones
            let corner = match direction {
                Direction::Right | Direction::Front => CHUNK_WIDTH - 1,
                _ => 0,
            };
            let pos = WorldCoord::from(chunk, VoxelCoord::new(corner, 0, corner));
            assert_eq!((pos + direction).chunk_coord(), chunk + compass, "{chunk} {direction:?}");
        }
    }
}

/// Structure TOML stores positions as `pos = [x, y, z]`; TOML values need a containing key.
#[cfg(since07)]
#[test]
fn world_coordinates_are_toml_arrays() {
    /// TOML wrapper for the coordinate array, which cannot be a root value.
    #[derive(serde::Serialize, serde::Deserialize)]
    struct Position {
        pos: WorldCoord,
    }

    let pos = WorldCoord::new(-1, 2, -30);
    let inline = "pos = [-1, 2, -30]\n";
    assert_eq!(toml::from_str::<Position>(inline).unwrap().pos, pos);

    let serialized = toml::to_string_pretty(&Position { pos }).unwrap();
    assert_eq!(toml::from_str::<Position>(&serialized).unwrap().pos, pos);
}

#[cfg(since10)]
#[test]
fn a_position_belongs_to_the_chunk_around_it() {
    let width = WIDTH as f32;
    for (position, chunk) in [
        (-width - 0.01, -2),
        (-width, -1),
        (-0.01, -1),
        (-0.0, 0),
        (0.0, 0),
        (width - 0.01, 0),
        (width, 1),
    ] {
        assert_eq!(ChunkCoord::from_position(position, 0.5), ChunkCoord::new(chunk, 0), "x = {position}");
        assert_eq!(ChunkCoord::from_position(0.5, position), ChunkCoord::new(0, chunk), "z = {position}");
    }

    // The same chunk as that of the voxel at this position
    let Vec3 { x, z, .. } = WorldCoord::new(-WIDTH - 1, 0, -1).position() + Vec3::splat(0.5);
    assert_eq!(ChunkCoord::from_position(x, z), WorldCoord::new(-WIDTH - 1, 0, -1).chunk_coord());
}

/// Existing saves have these names, and two chunks must never share a file.
#[cfg(since14)]
#[test]
fn chunk_filenames_keep_the_sign() {
    assert_eq!(ChunkCoord::new(-1, 12).filename(), "chunk_-1_12.bin");
    assert_ne!(ChunkCoord::new(1, -1).filename(), ChunkCoord::new(-1, 1).filename());
}
