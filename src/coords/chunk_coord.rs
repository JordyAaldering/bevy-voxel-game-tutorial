use crate::CHUNK_WIDTH;

use bevy::math::{CompassOctant, CompassQuadrant, Vec3, vec3};

/// Coordinate of a chunk in the world.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[derive(wincode::SchemaWrite, wincode::SchemaRead)]
pub struct ChunkCoord {
    pub x: i32,
    pub z: i32,
}

impl ChunkCoord {
    pub const fn new(x: i32, z: i32) -> Self {
        Self { x, z }
    }

    #[cfg(since10)]
    pub const fn from_position(x: f32, z: f32) -> Self {
        Self {
            x: (x.floor() as i32).div_euclid(CHUNK_WIDTH as i32),
            z: (z.floor() as i32).div_euclid(CHUNK_WIDTH as i32),
        }
    }

    /// Returns the position of this chunk in world space.
    pub const fn position(self) -> Vec3 {
        vec3(self.x as f32 * CHUNK_WIDTH as f32, 0.0, self.z as f32 * CHUNK_WIDTH as f32)
    }

    #[cfg(since14)]
    pub fn filename(self) -> String {
        format!("chunk_{}_{}.bin", self.x, self.z)
    }
}

impl std::ops::Add<CompassQuadrant> for ChunkCoord {
    type Output = Self;

    fn add(self, rhs: CompassQuadrant) -> Self::Output {
        match rhs {
            CompassQuadrant::North => Self::new(self.x + 0, self.z + 1),
            CompassQuadrant::East  => Self::new(self.x + 1, self.z + 0),
            CompassQuadrant::South => Self::new(self.x + 0, self.z - 1),
            CompassQuadrant::West  => Self::new(self.x - 1, self.z + 0),
        }
    }
}

impl std::ops::Add<CompassOctant> for ChunkCoord {
    type Output = Self;

    fn add(self, rhs: CompassOctant) -> Self::Output {
        match rhs {
            CompassOctant::North     => Self::new(self.x + 0, self.z + 1),
            CompassOctant::NorthEast => Self::new(self.x + 1, self.z + 1),
            CompassOctant::East      => Self::new(self.x + 1, self.z + 0),
            CompassOctant::SouthEast => Self::new(self.x + 1, self.z - 1),
            CompassOctant::South     => Self::new(self.x + 0, self.z - 1),
            CompassOctant::SouthWest => Self::new(self.x - 1, self.z - 1),
            CompassOctant::West      => Self::new(self.x - 1, self.z + 0),
            CompassOctant::NorthWest => Self::new(self.x - 1, self.z + 1),
        }
    }
}

impl std::fmt::Display for ChunkCoord {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "({}, {})", self.x, self.z)
    }
}
