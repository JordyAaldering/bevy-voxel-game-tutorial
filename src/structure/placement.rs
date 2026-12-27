//! Which structures a biome has, and where one is placed in the world.
//!
//! Introduced in chapter 21. `WorldConfig` (`biome.rs`) stores the placements of each biome and turns them into
//! `PlacedStructure`s, which the chunk generation then writes into the world.

use crate::WorldCoord;

use serde::{Deserialize, Serialize};

/// An asset that can be placed into the world.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum StructureAsset {
    Voxel(String),
    Mesh(String),
}

/// How often a structure is placed.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum StructurePlacementStrategy {
    Density(f32),
}

/// A structure and the strategy that controls where it is placed in a biome.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct StructurePlacement {
    pub asset: StructureAsset,
    pub placement: StructurePlacementStrategy,
}

/// A concrete structure placement produced for a chunk.
#[derive(Clone, Debug)]
pub struct PlacedStructure {
    pub asset: StructureAsset,
    pub origin: WorldCoord,
}
