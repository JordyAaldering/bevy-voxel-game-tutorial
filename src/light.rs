//! Block light and sky light, computed per chunk with a bitwise flood fill.
//!
//! Every row of voxels along the x axis is stored as the bits of a single `u64`, so that
//! light spreads through a whole row at once with a handful of bit operations.
//! Light loses one level per voxel it travels, so a chunk can only be lit by sources at most
//! [`PAD`] voxels away. The flood fill therefore covers the chunk plus [`PAD`] voxels on each
//! horizontal side, which is exactly 64 voxels wide.
//!
//! Computing the light is a phase of the chunk generation (`voxel_world/generation.rs`). The `material` submodule
//! renders the result, and [`LightPlugin`] registers that material.

mod material;
mod plugin;

pub use material::*;
pub use plugin::LightPlugin;

use crate::{CHUNK_HEIGHT, CHUNK_WIDTH, ChunkData, ChunkGenerationPhase, ChunkNeighbors, VoxelCoord, VoxelTypeItem};

use std::{
    collections::BTreeMap,
    ops::{Deref, DerefMut},
};

use bevy::prelude::*;

pub type LightLevel = u8;

/// The light level of a source at full strength; each voxel the light travels costs one level.
const MAX_LIGHT_LEVEL: usize = 17;
/// How far outside the chunk a light source can be while still lighting the chunk.
const PAD: usize = MAX_LIGHT_LEVEL - 1;
/// The width of the area the flood fill covers.
const SIDE: usize = CHUNK_WIDTH + 2 * PAD;
const _: () = assert!(SIDE == u64::BITS as usize, "A lightmap row must fit exactly in a u64");

/// The block light and sky light level of every voxel in a single chunk, 0 meaning unlit.
///
/// Sky light does not depend on the time of day; it is the light the sky would give
/// at full brightness, and is scaled at render time.
#[derive(Clone)]
pub struct ChunkLight {
    block: Box<[LightLevel]>,
    sky: Box<[LightLevel]>,
}

impl ChunkLight {
    /// Computes the light of `chunk`, taking the light that enters from its neighbors into account.
    pub fn compute(chunk: &ChunkData, neighbors: &ChunkNeighbors) -> Self {
        let input = LightInput::new(chunk, neighbors);
        Self {
            block: flood(&input.open, &input.sources),
            // All sky light starts at full strength
            sky: flood(&input.open, &BTreeMap::from([(MAX_LIGHT_LEVEL, input.sky)])),
        }
    }

    fn block(&self, pos: VoxelCoord) -> LightLevel {
        self.block[pos.index()]
    }

    fn sky(&self, pos: VoxelCoord) -> LightLevel {
        self.sky[pos.index()]
    }
}

impl ChunkData {
    /// The normalised `(block, sky)` light at a position relative to this chunk, which
    /// may be at most one chunk away horizontally. Above the world the sky is fully lit.
    pub fn light_at(&self, neighbors: &ChunkNeighbors, pos: IVec3) -> Vec2 {
        if pos.y < 0 {
            return Vec2::ZERO;
        }
        if pos.y >= CHUNK_HEIGHT as i32 {
            return Vec2::Y;
        }

        let width = CHUNK_WIDTH as i32;
        let chunk = chunk_at(self, neighbors, pos.x.div_euclid(width), pos.z.div_euclid(width));
        let Some(light) = chunk.and_then(|chunk| chunk.light.as_deref()) else {
            return Vec2::ZERO;
        };

        let local = VoxelCoord::new(pos.x.rem_euclid(width) as usize, pos.y as usize, pos.z.rem_euclid(width) as usize);
        vec2(light.block(local) as f32, light.sky(local) as f32) / MAX_LIGHT_LEVEL as f32
    }

    /// Sends the chunk back to the lighting phase, because one of the voxels its light depends on changed.
    pub fn invalidate_light(&mut self) {
        self.light_version = self.light_version.wrapping_add(1);
        self.generation_phase = self.generation_phase.min(ChunkGenerationPhase::Lighting);
    }
}

/// The offsets of the chunks whose light can change when the voxel at `pos` changes,
/// including the chunk itself.
pub fn chunks_lit_through(pos: VoxelCoord) -> impl Iterator<Item = (i32, i32)> {
    let reach = |p: usize| -> &'static [i32] {
        match (p < PAD, p >= CHUNK_WIDTH - PAD) {
            (true, true) => &[-1, 0, 1],
            (true, false) => &[-1, 0],
            (false, true) => &[0, 1],
            (false, false) => &[0],
        }
    };
    let (xs, zs) = (reach(pos.x), reach(pos.z));
    zs.iter().flat_map(move |&dz| xs.iter().map(move |&dx| (dx, dz)))
}

/// The centre chunk for offset `(0, 0)`, or one of its neighbors.
fn chunk_at<'a>(chunk: &'a ChunkData, neighbors: &'a ChunkNeighbors, dx: i32, dz: i32) -> Option<&'a ChunkData> {
    if (dx, dz) == (0, 0) {
        Some(chunk)
    } else {
        neighbors.at(dx, dz)
    }
}

/// One bit per voxel of the flood fill area. Each `u64` is a row along the x axis,
/// see [`LightMap::row`] for the order of the rows.
#[derive(Clone)]
struct LightMap(Box<[u64]>);

impl LightMap {
    fn empty() -> Self {
        Self(vec![0; SIDE * CHUNK_HEIGHT].into_boxed_slice())
    }

    /// The index of the row at height `y` and depth `z`.
    /// Rows above each other are adjacent, rows next to each other along z are `CHUNK_HEIGHT` apart.
    const fn row(y: usize, z: usize) -> usize {
        z * CHUNK_HEIGHT + y
    }

    fn set(&mut self, x: usize, y: usize, z: usize) {
        self[Self::row(y, z)] |= 1 << x;
    }

    fn union_with(&mut self, other: &LightMap) {
        for (row, other) in self.iter_mut().zip(other.iter()) {
            *row |= other;
        }
    }
}

impl Deref for LightMap {
    type Target = [u64];

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl DerefMut for LightMap {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.0
    }
}

/// What the flood fill needs to know about a chunk and its surroundings.
struct LightInput {
    /// Voxels light can travel through.
    open: LightMap,
    /// Voxels that see the sky straight above them.
    sky: LightMap,
    /// The positions of the light sources, per light level.
    sources: BTreeMap<usize, LightMap>,
}

impl LightInput {
    fn new(chunk: &ChunkData, neighbors: &ChunkNeighbors) -> Self {
        let mut transparent = LightMap::empty();
        let mut sources = BTreeMap::<usize, LightMap>::new();

        for dz in -1..=1 {
            for dx in -1..=1 {
                // A missing neighbor stays opaque, so no light passes through it
                if let Some(chunk) = chunk_at(chunk, neighbors, dx, dz) {
                    add_chunk(chunk, dx, dz, &mut transparent, &mut sources);
                }
            }
        }

        // Light sources are solid, but must let their own light out
        let mut open = transparent.clone();
        for source in sources.values() {
            open.union_with(source);
        }

        Self {
            open,
            sky: sky_columns(&transparent),
            sources,
        }
    }
}

/// Adds the voxels of the chunk at chunk offset `(dx, dz)` from the centre chunk.
/// Voxels outside of the lightmap can never influence the centre chunk and are skipped.
fn add_chunk(chunk: &ChunkData, dx: i32, dz: i32, transparent: &mut LightMap, sources: &mut BTreeMap<usize, LightMap>) {
    let base_x = PAD as i32 + dx * CHUNK_WIDTH as i32;
    let base_z = PAD as i32 + dz * CHUNK_WIDTH as i32;

    for (pos, voxel) in chunk.iter() {
        let x = base_x + pos.x as i32;
        let z = base_z + pos.z as i32;
        if !(0..SIDE as i32).contains(&x) || !(0..SIDE as i32).contains(&z) {
            continue;
        }
        let (x, y, z) = (x as usize, pos.y, z as usize);

        if voxel.is_transparent() {
            transparent.set(x, y, z);
        }

        if let Ok(VoxelTypeItem::Block(block)) = voxel.unpack()
            && let Some(level) = block.light_level()
        {
            let level = level as usize;
            debug_assert!((1..=MAX_LIGHT_LEVEL).contains(&level));
            sources.entry(level).or_insert_with(LightMap::empty).set(x, y, z);
        }
    }
}

/// The voxels that have only transparent voxels above them, up to the top of the world.
fn sky_columns(transparent: &LightMap) -> LightMap {
    let mut sky = LightMap::empty();
    for z in 0..SIDE {
        // Everything above the world is sky
        let mut column = u64::MAX;
        for y in (0..CHUNK_HEIGHT).rev() {
            let row = LightMap::row(y, z);
            column &= transparent[row];
            sky[row] = column;
        }
    }
    sky
}

/// Spreads the light of `sources` through the `open` voxels, and returns the light level
/// of every voxel in the centre chunk.
///
/// Every iteration spreads the light one voxel further, and lowers the light level by one.
/// Sources are only added once the iteration reaches their light level, so all light in the
/// lightmap always has the same strength. A voxel's light level is the iteration in which
/// light first reached it.
fn flood(open: &LightMap, sources: &BTreeMap<usize, LightMap>) -> Box<[LightLevel]> {
    let mut levels = vec![0; CHUNK_WIDTH * CHUNK_HEIGHT * CHUNK_WIDTH].into_boxed_slice();
    let mut reached = LightMap::empty();
    let mut next = LightMap::empty();
    let mut lit = LightMap::empty();

    for level in (1..=MAX_LIGHT_LEVEL).rev() {
        if let Some(source) = sources.get(&level) {
            reached.union_with(source);
        }

        record_newly_lit(level as LightLevel, &reached, &mut lit, &mut levels);

        if level == 1 {
            break;
        }

        let grew = grow_one_round(&reached, open, &mut next);
        std::mem::swap(&mut reached, &mut next);

        // The lightmap has converged when nothing changed and no weaker sources are left to add
        if !grew && sources.range(..level).next().is_none() {
            break;
        }
    }

    levels
}

/// Writes `level` for all voxels of the centre chunk that were reached for the first time.
fn record_newly_lit(level: LightLevel, reached: &LightMap, lit: &mut LightMap, levels: &mut [LightLevel]) {
    for z in PAD..PAD + CHUNK_WIDTH {
        for y in 0..CHUNK_HEIGHT {
            let row = LightMap::row(y, z);
            let new = reached[row] & !lit[row];
            lit[row] |= new;

            // Only the middle CHUNK_WIDTH bits belong to the chunk itself
            let mut bits = (new >> PAD) & ((1 << CHUNK_WIDTH) - 1);
            while bits != 0 {
                let x = bits.trailing_zeros() as usize;
                bits &= bits - 1;
                levels[VoxelCoord::new(x, y, z - PAD).index()] = level;
            }
        }
    }
}

/// Spreads the light in `reached` to the six neighbors of every voxel, storing the result in `next`.
/// Returns whether any voxel was newly lit.
fn grow_one_round(reached: &LightMap, open: &LightMap, next: &mut LightMap) -> bool {
    let mut any_new = 0;

    // The outermost z rows are deliberately not grown into: light that far from the chunk
    // can never reach it anymore. Only a source of full strength placed there can, and
    // those are still read when spreading into the rows next to them.
    for z in 1..SIDE - 1 {
        for y in 0..CHUNK_HEIGHT {
            let row = LightMap::row(y, z);

            let here = reached[row];
            let mut grown = here
                | here << 1 // spread towards +x
                | here >> 1 // spread towards -x
                | reached[row - CHUNK_HEIGHT] // spread towards +z
                | reached[row + CHUNK_HEIGHT]; // spread towards -z
            if y > 0 {
                grown |= reached[row - 1]; // spread up from below
            }
            if y + 1 < CHUNK_HEIGHT {
                grown |= reached[row + 1]; // spread down from above
            }

            // Light does not pass through solid voxels
            next[row] = grown & open[row];
            any_new |= next[row] & !here;
        }
    }

    any_new != 0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn map(f: impl Fn(usize, usize, usize) -> bool) -> LightMap {
        let mut map = LightMap::empty();
        for z in 0..SIDE {
            for y in 0..CHUNK_HEIGHT {
                for x in 0..SIDE {
                    if f(x, y, z) {
                        map.set(x, y, z);
                    }
                }
            }
        }
        map
    }

    fn point(x: usize, y: usize, z: usize) -> LightMap {
        map(|px, py, pz| (px, py, pz) == (x, y, z))
    }

    fn at(levels: &[LightLevel], x: usize, y: usize, z: usize) -> LightLevel {
        levels[VoxelCoord::new(x, y, z).index()]
    }

    #[test]
    fn light_falls_off_with_distance_and_stops_at_walls() {
        let open = map(|x, _, _| x != PAD + 3);
        let sources = BTreeMap::from([(17, point(PAD + 1, 10, PAD + 1))]);
        let levels = flood(&open, &sources);

        assert_eq!(at(&levels, 1, 10, 1), 17);
        assert_eq!(at(&levels, 2, 10, 1), 16);
        assert_eq!(at(&levels, 2, 12, 3), 12);
        // Wall at x = 3, is a full wall
        assert_eq!(at(&levels, 3, 10, 1), 0);
        assert_eq!(at(&levels, 4, 10, 1), 0);
    }

    #[test]
    fn weaker_sources_are_added_later() {
        let open = map(|_, _, _| true);
        let sources = BTreeMap::from([(17, point(PAD, 10, PAD)), (5, point(PAD + 20, 10, PAD))]);
        let levels = flood(&open, &sources);

        assert_eq!(at(&levels, 20, 10, 0), 5);
        assert_eq!(at(&levels, 22, 10, 0), 3);
    }

    #[test]
    fn light_from_outside_the_chunk_reaches_in() {
        let open = map(|_, _, _| true);
        let sources = BTreeMap::from([(17, point(0, 5, PAD))]);
        let levels = flood(&open, &sources);

        assert_eq!(at(&levels, 0, 5, 0), 1);
        assert_eq!(at(&levels, 1, 5, 0), 0);
    }

    #[test]
    fn sky_light_starts_at_full_strength_and_fades_below_the_sky() {
        let open = map(|_, _, _| true);
        let sky = map(|_, y, _| y >= 20);
        let levels = flood(&open, &BTreeMap::from([(MAX_LIGHT_LEVEL, sky)]));

        // The top voxel, not a fixed height: the structure editor's chunks are lower than the game's
        assert_eq!(at(&levels, 5, CHUNK_HEIGHT - 1, 5), 17);
        assert_eq!(at(&levels, 5, 20, 5), 17);
        assert_eq!(at(&levels, 5, 19, 5), 16);
        assert_eq!(at(&levels, 5, 15, 5), 12);
    }

    #[test]
    fn sky_columns_stop_at_the_first_opaque_voxel() {
        let transparent = map(|x, y, z| (x, y, z) != (3, 10, 4));
        let sky = sky_columns(&transparent);

        assert_ne!(sky[LightMap::row(11, 4)] & 1 << 3, 0);
        assert_eq!(sky[LightMap::row(10, 4)] & 1 << 3, 0);
        assert_eq!(sky[LightMap::row(0, 4)] & 1 << 3, 0);
        // Neighbouring columns are not affected
        assert_ne!(sky[LightMap::row(0, 4)] & 1 << 4, 0);
    }

    #[test]
    fn a_light_map_keeps_every_voxel_apart() {
        let last = (SIDE - 1, CHUNK_HEIGHT - 1, SIDE - 1);
        // The corners, and the voxels before and after the end of a row
        let voxels = [
            (0, 0, 0),
            (SIDE - 1, 0, 0),
            (0, 1, 0),
            (0, 0, 1),
            (SIDE - 1, 0, SIDE - 1),
            last,
        ];
        for (x, y, z) in voxels {
            let map = point(x, y, z);
            assert_eq!(map.iter().map(|row| row.count_ones()).sum::<u32>(), 1);
            assert_eq!(map[LightMap::row(y, z)], 1 << x);
        }

        let mut union = LightMap::empty();
        for (x, y, z) in voxels {
            union.union_with(&point(x, y, z));
            // Adding the same light twice changes nothing
            union.union_with(&point(x, y, z));
        }
        assert_eq!(union.iter().map(|row| row.count_ones()).sum::<u32>(), voxels.len() as u32);
        assert!(voxels.iter().all(|&(x, y, z)| union[LightMap::row(y, z)] & 1 << x != 0));
    }

    /// The rows of one z are stored from bottom to top, directly followed by those of the next z. Light at the bottom
    /// must not continue at the top of the previous z, and light at the top not at the bottom of the next one.
    #[test]
    fn light_does_not_wrap_around() {
        let open = map(|_, _, _| true);
        let levels = flood(&open, &BTreeMap::from([(17, point(PAD, 0, PAD + 1))]));
        assert_eq!(at(&levels, 0, 0, 0), 16);
        assert_eq!(at(&levels, 0, CHUNK_HEIGHT - 1, 0), 0);

        let levels = flood(&open, &BTreeMap::from([(17, point(PAD, CHUNK_HEIGHT - 1, PAD))]));
        assert_eq!(at(&levels, 0, CHUNK_HEIGHT - 1, 1), 16);
        assert_eq!(at(&levels, 0, 0, 1), 0);
    }

    /// The whole path from voxels to light, over the border between chunk (-1, 0) and chunk (0, 0).
    #[test]
    fn light_crosses_the_border_between_chunks() {
        use crate::{BlockType, ChunkCoord, VoxelType};
        use std::sync::Arc;

        let new_chunk = |x| ChunkData::new(ChunkCoord::new(x, 0), Entity::PLACEHOLDER);
        let mut west = new_chunk(-1);
        west[VoxelCoord::new(CHUNK_WIDTH - 1, 5, 8)] = VoxelType::from_block(BlockType::CottonBlue);
        let mut chunks = bevy::platform::collections::HashMap::from_iter([(ChunkCoord::new(-1, 0), Arc::new(west))]);
        let mut centre = new_chunk(0);
        let neighbors = ChunkNeighbors::from(centre.coord, &chunks);
        let light = ChunkLight::compute(&centre, &neighbors);
        assert_eq!(light.block(VoxelCoord::new(0, 5, 8)), 16);
        assert_eq!(light.block(VoxelCoord::new(3, 5, 10)), 11);
        assert_eq!(light.sky(VoxelCoord::new(0, 0, 0)), 17);

        // Read back from the other side: x = -1 is the last column of the western chunk
        centre.light = Some(Arc::new(light));
        let west = Arc::make_mut(chunks.get_mut(&ChunkCoord::new(-1, 0)).unwrap());
        west.light = Some(Arc::new(ChunkLight::compute(west, &ChunkNeighbors::from(west.coord, &Default::default()))));
        let neighbors = ChunkNeighbors::from(centre.coord, &chunks);
        let block_light = |x, y, z| centre.light_at(&neighbors, IVec3::new(x, y, z)).x;
        assert_eq!(block_light(-1, 5, 8), 1.0);
        assert_eq!(block_light(-2, 5, 8), 16.0 / 17.0);
        assert_eq!(block_light(0, 5, 8), 16.0 / 17.0);
        // Below the world, and in a chunk that isn't there
        assert_eq!(centre.light_at(&neighbors, IVec3::new(0, -1, 0)), Vec2::ZERO);
        assert_eq!(centre.light_at(&neighbors, IVec3::new(0, 5, -1)), Vec2::ZERO);
        // Above the world is sky, also next to the chunk
        assert_eq!(centre.light_at(&neighbors, IVec3::new(-1, CHUNK_HEIGHT as i32, 0)), Vec2::Y);
    }

    #[test]
    fn edits_relight_only_the_chunks_they_can_reach() {
        let chunks = |x, z| {
            let mut chunks = chunks_lit_through(VoxelCoord::new(x, 0, z)).collect::<Vec<_>>();
            chunks.sort();
            chunks
        };

        assert_eq!(chunks(0, 20), vec![(-1, 0), (-1, 1), (0, 0), (0, 1)]);
        assert_eq!(chunks(31, 15), vec![(0, -1), (0, 0), (1, -1), (1, 0)]);
    }
}
