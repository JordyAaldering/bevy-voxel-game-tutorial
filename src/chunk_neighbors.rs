use crate::{ChunkCoord, ChunkData};

use std::{ops::Index, sync::Arc};

use bevy::{
    math::{CompassOctant, CompassQuadrant},
    platform::collections::HashMap,
};

pub struct ChunkNeighbors {
    pub north: Option<Arc<ChunkData>>,
    pub north_east: Option<Arc<ChunkData>>,
    pub east: Option<Arc<ChunkData>>,
    pub south_east: Option<Arc<ChunkData>>,
    pub south: Option<Arc<ChunkData>>,
    pub south_west: Option<Arc<ChunkData>>,
    pub west: Option<Arc<ChunkData>>,
    pub north_west: Option<Arc<ChunkData>>,
}

impl ChunkNeighbors {
    pub fn from(pos: ChunkCoord, chunks: &HashMap<ChunkCoord, Arc<ChunkData>>) -> Self {
        Self {
            north:      chunks.get(&(pos + CompassOctant::North)).cloned(),
            north_east: chunks.get(&(pos + CompassOctant::NorthEast)).cloned(),
            east:       chunks.get(&(pos + CompassOctant::East)).cloned(),
            south_east: chunks.get(&(pos + CompassOctant::SouthEast)).cloned(),
            south:      chunks.get(&(pos + CompassOctant::South)).cloned(),
            south_west: chunks.get(&(pos + CompassOctant::SouthWest)).cloned(),
            west:       chunks.get(&(pos + CompassOctant::West)).cloned(),
            north_west: chunks.get(&(pos + CompassOctant::NorthWest)).cloned(),
        }
    }

    /// The neighbor at chunk offset `(dx, dz)`, or `None` if it is missing or not a direct neighbor.
    #[cfg(since23)]
    pub fn at(&self, dx: i32, dz: i32) -> Option<&ChunkData> {
        let octant = match (dx, dz) {
            ( 0,  1) => CompassOctant::North,
            ( 1,  1) => CompassOctant::NorthEast,
            ( 1,  0) => CompassOctant::East,
            ( 1, -1) => CompassOctant::SouthEast,
            ( 0, -1) => CompassOctant::South,
            (-1, -1) => CompassOctant::SouthWest,
            (-1,  0) => CompassOctant::West,
            (-1,  1) => CompassOctant::NorthWest,
            _ => return None,
        };
        self[octant].as_deref()
    }
}

impl Index<CompassQuadrant> for ChunkNeighbors {
    type Output = Option<Arc<ChunkData>>;

    fn index(&self, index: CompassQuadrant) -> &Self::Output {
        match index {
            CompassQuadrant::North => &self.north,
            CompassQuadrant::East  => &self.east,
            CompassQuadrant::South => &self.south,
            CompassQuadrant::West  => &self.west,
        }
    }
}

impl Index<CompassOctant> for ChunkNeighbors {
    type Output = Option<Arc<ChunkData>>;

    fn index(&self, index: CompassOctant) -> &Self::Output {
        match index {
            CompassOctant::North     => &self.north,
            CompassOctant::NorthEast => &self.north_east,
            CompassOctant::East      => &self.east,
            CompassOctant::SouthEast => &self.south_east,
            CompassOctant::South     => &self.south,
            CompassOctant::SouthWest => &self.south_west,
            CompassOctant::West      => &self.west,
            CompassOctant::NorthWest => &self.north_west,
        }
    }
}
