//! Pure functions that decide which chunks are close enough to the load centre to be loaded or kept.
//!
//! Introduced in chapter 10. Chunk loading uses the chunk variants; `debug_gizmos.rs` draws the radii with the
//! position variants, which the parent module re-exports.

#[cfg(since13)]
use crate::ChunkGenerationPhase;
use crate::{CHUNK_WIDTH, ChunkCoord};

use bevy::prelude::*;

const CHUNK_LOAD_RADIUS: i32 = 7;
const CHUNK_DESPAWN_PADDING: f32 = CHUNK_WIDTH as f32 * 0.5;

/// The spawn radius around the load centre, in chunks.
///
/// From chapter 13 on it adds `ChunkGenerationPhase::total_padding()`: a chunk needs its neighbours to reach the
/// earlier generation phases before it can finish, so the ring of loaded chunks is wider than the ring the player
/// sees as finished terrain. Used by chunk loading and by the debug gizmos. Cheap: a constant plus a sum.
pub fn chunk_load_radius() -> i32 {
    #[cfg(until12)]
    let generation_padding = 0;
    #[cfg(since13)]
    let generation_padding = ChunkGenerationPhase::total_padding();
    CHUNK_LOAD_RADIUS + generation_padding
}

pub(super) fn chunk_is_in_despawn_radius(coord: ChunkCoord, centre: Vec2) -> bool {
    let half_chunk = CHUNK_WIDTH as f32 * 0.5;
    let position = coord.position().xz() + Vec2::splat(half_chunk);
    position_is_in_despawn_radius(position, centre)
}

pub(super) fn chunk_is_in_spawn_radius(coord: ChunkCoord, centre: Vec2) -> bool {
    let half_chunk = CHUNK_WIDTH as f32 * 0.5;
    let position = coord.position().xz() + Vec2::splat(half_chunk);
    position_is_in_spawn_radius(position, centre)
}

/// Whether a horizontal world `position` is still close enough to `centre` to keep its chunk loaded.
///
/// Same shape as the spawn radius, `CHUNK_DESPAWN_PADDING` (half a chunk) larger. Because the shape only grows, every
/// position inside the spawn radius is also inside the despawn radius. This hysteresis stops a chunk on the border
/// from being spawned and despawned again every time the centre moves a little. (A circle would not do: the rounded
/// square of the spawn radius reaches about 1.19 times the radius on the diagonal, so its corner chunks would be
/// spawned and despawned every frame.)
pub fn position_is_in_despawn_radius(position: Vec2, centre: Vec2) -> bool {
    let radius = chunk_load_radius() as f32 * CHUNK_WIDTH as f32 + CHUNK_DESPAWN_PADDING;
    is_in_rounded_square(position, centre, radius)
}

/// Whether a horizontal world `position` is close enough to `centre` for its chunk to be spawned.
///
/// The shape is a rounded square, see `is_in_rounded_square`.
pub fn position_is_in_spawn_radius(position: Vec2, centre: Vec2) -> bool {
    let radius = chunk_load_radius() as f32 * CHUNK_WIDTH as f32;
    is_in_rounded_square(position, centre, radius)
}

/// Whether `position` lies inside the shape of the given `radius` around `centre`, shared by the spawn and despawn
/// radius so one always contains the other.
///
/// The shape is a superellipse: `SQUARENESS` blends a circle (0.0) into a square (1.0); 0.5 gives a rounded square
/// (exponent 4), which covers the corners of the view better than a circle without loading a full square. The
/// general case uses three `powf` calls per position, which is fine for the few hundred chunks checked per frame.
fn is_in_rounded_square(position: Vec2, centre: Vec2, radius: f32) -> bool {
    const SQUARENESS: f32 = 0.5;

    let offset = (centre - position).abs() / radius;

    if SQUARENESS == 0.0 {
        offset.length_squared() <= 1.0
    } else if SQUARENESS == 1.0 {
        offset.max_element() <= 1.0
    } else {
        let exponent = 2.0 / (1.0 - SQUARENESS);
        (offset.x.powf(exponent) + offset.y.powf(exponent)).powf(1.0 / exponent) <= 1.0
    }
}
