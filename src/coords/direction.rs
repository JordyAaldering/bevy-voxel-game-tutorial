#[cfg(since05)]
use bevy::math::CompassQuadrant;

#[derive(Clone, Copy, Debug)]
#[cfg_attr(since05, derive(PartialEq, Eq, Hash))]
#[cfg_attr(since16, derive(serde::Serialize, serde::Deserialize))]
pub enum Direction {
    /// Increasing x
    Right,
    /// Decreasing x
    Left,
    /// Increasing y
    Top,
    /// Decreasing y
    Bottom,
    /// Increasing z
    Front,
    /// Decreasing z
    Back,
}

impl Direction {
    pub const ALL: [Self; 6] = [
        Self::Right,
        Self::Left,
        Self::Top,
        Self::Bottom,
        Self::Front,
        Self::Back,
    ];

    #[cfg(since23)]
    pub const fn offset(self) -> bevy::math::IVec3 {
        use bevy::math::IVec3;
        match self {
            Self::Right => IVec3::X,
            Self::Left => IVec3::NEG_X,
            Self::Top => IVec3::Y,
            Self::Bottom => IVec3::NEG_Y,
            Self::Front => IVec3::Z,
            Self::Back => IVec3::NEG_Z,
        }
    }
}

#[cfg(since05)]
impl TryInto<CompassQuadrant> for Direction {
    type Error = ();

    fn try_into(self) -> Result<CompassQuadrant, Self::Error> {
        match self {
            Self::Right => Ok(CompassQuadrant::East),
            Self::Left => Ok(CompassQuadrant::West),
            Self::Front => Ok(CompassQuadrant::North),
            Self::Back => Ok(CompassQuadrant::South),
            _ => Err(()),
        }
    }
}
