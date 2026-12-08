use crate::*;

use std::{fs, path::Path};

#[cfg(since21)]
use bevy::platform::collections::HashMap;

use bevy::prelude::*;
#[cfg(since21)]
use serde::{Deserialize, Serialize};

/// Structures loaded from `assets/structures`.
#[derive(Resource)]
pub struct Structures {
    #[cfg(until20)]
    pub tree: Structure,
    #[cfg(since21)]
    pub structures: HashMap<String, Structure>,
}

impl Structures {
    const DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/assets/structures");

    pub fn load() -> Result<Self, String> {
        Ok(Self {
            #[cfg(until18)]
            tree: Self::load_structure("tree_ch16")?,
            #[cfg(all(since19, until20))]
            tree: Self::load_structure("tree")?,
            #[cfg(since21)]
            structures: {
                let mut structures = HashMap::new();
                for entry in fs::read_dir(Self::DIR).map_err(|e| format!("{}: {e}", Self::DIR))? {
                    let entry = entry.map_err(|e| format!("{}: {e}", Self::DIR))?;
                    let path = entry.path();
                    if path.extension().and_then(|ext| ext.to_str()) != Some("json") {
                        continue;
                    }
                    let name = path
                        .file_stem()
                        .and_then(|name| name.to_str())
                        .ok_or_else(|| format!("Invalid structure filename: {}", path.display()))?;
                    if name == "tree_ch16" {
                        continue;
                    }
                    let structure = Self::load_structure(name)?;
                    structures.insert(name.to_owned(), structure);
                }
                structures
            },
        })
    }

    pub fn load_structure(name: &str) -> Result<Structure, String> {
        let path = Path::new(Self::DIR).join(format!("{name}.json"));
        let json = fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        serde_json::from_str(&json).map_err(|e| format!("{}: {e}", path.display()))
    }
}

/// An asset that can be placed into the world.
#[cfg(since21)]
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum StructureAsset {
    Voxel(String),
    Mesh(String),
}

/// How often a structure is placed.
#[cfg(since21)]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum StructurePlacementStrategy {
    Density(f32),
}

/// A structure and the strategy that controls where it is placed in a biome.
#[cfg(since21)]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct StructurePlacement {
    pub asset: StructureAsset,
    pub placement: StructurePlacementStrategy,
}

/// A concrete structure placement produced for a chunk.
#[cfg(since21)]
#[derive(Clone, Debug)]
pub struct PlacedStructure {
    pub asset: StructureAsset,
    pub origin: WorldCoord,
}

/// Set a coordinate to air to require that space to be cleared by the structure,
/// otherwise if there happens to be any voxels already at that position it remains.
/// For trees, for example, we don't want to clear the space below it.
/// But we do want to clear the space inside a house.
/// A prefab placed relative to an origin voxel.
/// Structures must always be placed with their origin voxel at coordinate (0, 0, 0).
/// This means that the bounding box of the structure must contain the origin.
/// Voxel placement in the world is determined by the structure's origin.
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Structure {
    /// Offset-from-origin voxels. Positions not listed are left untouched.
    pub voxels: Vec<StructureVoxel>,
    /// Mesh structures that are part of this structure.
    #[cfg(since22)]
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub meshes: Vec<StructureMesh>,
}

/// A mesh structure inside a voxel structure.
/// Its variant, and a random rotation, depend on where the structure ends up in the world.
#[cfg(since22)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct StructureMesh {
    /// Offset of the mesh's origin, relative to the structure origin.
    pub pos: WorldCoord,
    /// Key of the mesh structure in `assets/meshes.json`.
    pub mesh: String,
    /// Multiples of 90 degrees, for meshes with a fixed rotation.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quarter_turns: Option<u8>,
}

#[derive(serde::Serialize, serde::Deserialize)]
pub struct StructureVoxel {
    /// Offset relative to the structure origin (can be negative).
    pub pos: WorldCoord,
    #[cfg(until18)]
    pub voxel: VoxelType,
    #[cfg(since19)]
    pub voxel: VoxelTypeItem,
    /// Orientation, for voxels that have one (e.g. logs).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub direction: Option<Direction>,
    /// Probability of this voxel being placed, between 0.0 and 1.0.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub probability: Option<f32>,
}
