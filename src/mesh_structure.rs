//! Structures that are rendered as a 3D model instead of as voxels, such as trees.
//!
//! A mesh structure still takes up space in the voxel world: every voxel of its footprint
//! is an invisible *occupied* voxel that points back to the structure's origin.
//! The chunk that contains the origin owns the [`MeshInstance`] and saves it.
//! The rendered scenes are derived from that data, just like chunk meshes.
//!
//! Introduced in chapter 22. This root holds the data and the `VoxelWorld` API. `MeshStructurePlugin` (in `scenes`)
//! spawns the scenes; it reacts to the [`NeedsMeshSync`] marker that `place_mesh`/`remove_mesh` insert, and tags each
//! scene with [`PlacedMesh`], which the `picker` module reads.

use crate::{VoxelType, VoxelWorld, WorldCoord, hash01};

use std::{collections::BTreeMap, fs, sync::Arc};

use bevy::prelude::*;
use serde::{Deserialize, Serialize};

mod picker;
mod scenes;
#[cfg(test)]
mod tests;

pub use picker::{MeshPicker, WorldHit};
pub use scenes::MeshStructurePlugin;

const VARIANT_SALT: u64 = 0x5641_5249_414E_54;
const YAW_SALT: u64 = 0x5941_57;

/// Points from an occupied voxel to the origin of the mesh structure that occupies it.
/// Each axis is stored in four bits, so every component lies in `-8..=7`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct OriginOffset {
    x: i8,
    y: i8,
    z: i8,
}

impl OriginOffset {
    const MIN: i32 = -8;
    const MAX: i32 = 7;

    /// Returns `None` if the offset does not fit in four bits per axis.
    pub fn new(x: i32, y: i32, z: i32) -> Option<Self> {
        let range = Self::MIN..=Self::MAX;
        (range.contains(&x) && range.contains(&y) && range.contains(&z)).then_some(Self {
            x: x as i8,
            y: y as i8,
            z: z as i8,
        })
    }

    /// The offset from `cell` to `origin`.
    fn between(cell: WorldCoord, origin: WorldCoord) -> Option<Self> {
        let [cx, cy, cz] = <[i32; 3]>::from(cell);
        let [ox, oy, oz] = <[i32; 3]>::from(origin);
        Self::new(ox - cx, oy - cy, oz - cz)
    }

    /// Packs the offset into the lower 12 bits.
    pub const fn to_bits(self) -> u16 {
        (self.x as u8 & 0xF) as u16 | ((self.y as u8 & 0xF) as u16) << 4 | ((self.z as u8 & 0xF) as u16) << 8
    }

    pub const fn from_bits(bits: u16) -> Self {
        // Shift the four bits to the top of an `i8` and back, which extends the sign
        const fn axis(bits: u16) -> i8 {
            (((bits & 0xF) as u8) << 4) as i8 >> 4
        }

        Self {
            x: axis(bits),
            y: axis(bits >> 4),
            z: axis(bits >> 8),
        }
    }

    /// The origin of the structure that occupies `cell`.
    pub fn origin(self, cell: WorldCoord) -> WorldCoord {
        cell + WorldCoord::new(self.x as i32, self.y as i32, self.z as i32)
    }
}

/// How a mesh structure is rotated around the vertical axis.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MeshRotation {
    /// Any angle, derived from the world seed and the origin, like a tree.
    /// The footprint is never rotated, so it may only contain voxels straight above or below the origin.
    Random,
    /// A multiple of 90 degrees that is chosen when it is placed, like a workbench.
    /// The footprint rotates along.
    Fixed,
}

/// A structure that is rendered as a mesh, loaded from `assets/meshes.json`.
#[derive(Deserialize)]
pub struct MeshStructure {
    /// Human-readable name.
    pub name: String,
    /// Image shown in the inventory.
    pub preview: String,
    /// Paths to the glTF files; one is picked for every placement.
    /// Variants share the footprint, so they should have a similar size.
    pub variants: Vec<String>,
    #[serde(default = "default_scale")]
    pub scale: f32,
    pub rotation: MeshRotation,
    /// The voxels that the mesh occupies, relative to its origin.
    pub voxels: Vec<WorldCoord>,
    #[serde(skip)]
    scenes: Vec<Handle<WorldAsset>>,
    #[serde(skip)]
    pub preview_image: Handle<Image>,
}

fn default_scale() -> f32 {
    1.0
}

impl MeshStructure {
    /// The occupied voxels relative to the origin, after rotating by `quarter_turns` times 90 degrees.
    pub fn footprint(&self, quarter_turns: u8) -> impl Iterator<Item = WorldCoord> + '_ {
        let quarter_turns = match self.rotation {
            MeshRotation::Random => 0,
            MeshRotation::Fixed => quarter_turns % 4,
        };

        self.voxels.iter().map(move |&voxel| {
            let [mut x, y, mut z] = <[i32; 3]>::from(voxel);
            // Matches `Quat::from_rotation_y`, which turns +x towards -z
            for _ in 0..quarter_turns {
                (x, z) = (z, -x);
            }
            WorldCoord::new(x, y, z)
        })
    }

    fn validate(&self) -> Result<(), String> {
        if self.variants.is_empty() {
            return Err("at least one variant is required".into());
        }

        debug_assert!(
            self.rotation == MeshRotation::Fixed
                || self.voxels.iter().all(|&voxel| {
                    let [x, _, z] = <[i32; 3]>::from(voxel);
                    x == 0 && z == 0
                }),
            "{}: a randomly rotated footprint may only contain voxels with x and z equal to 0",
            self.name,
        );

        for quarter_turns in 0..4 {
            for offset in self.footprint(quarter_turns) {
                if OriginOffset::between(offset, WorldCoord::ZERO).is_none() {
                    return Err(format!("voxel {offset} is too far from the origin"));
                }
            }
        }

        Ok(())
    }
}

/// Index of a mesh structure, which is cheap to copy around, for example in the inventory.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct MeshId(u16);

/// All mesh structures, ordered by key.
#[derive(Resource)]
pub struct MeshStructures {
    keys: Vec<String>,
    structures: Vec<MeshStructure>,
}

impl MeshStructures {
    const PATH: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/assets/meshes.json");

    pub fn load() -> Result<Self, String> {
        let json = fs::read_to_string(Self::PATH).map_err(|e| format!("{}: {e}", Self::PATH))?;
        // A `BTreeMap` keeps the order, and therefore every `MeshId`, independent of the file
        let structures: BTreeMap<String, MeshStructure> =
            serde_json::from_str(&json).map_err(|e| format!("{}: {e}", Self::PATH))?;

        for (key, structure) in &structures {
            structure.validate().map_err(|e| format!("{}: {key}: {e}", Self::PATH))?;
        }

        let (keys, structures) = structures.into_iter().unzip();
        Ok(Self { keys, structures })
    }

    pub fn id(&self, key: &str) -> Option<MeshId> {
        self.keys.iter().position(|k| k == key).map(|index| MeshId(index as u16))
    }

    fn key(&self, id: MeshId) -> &str {
        &self.keys[id.0 as usize]
    }

    pub fn ids(&self) -> impl Iterator<Item = MeshId> {
        (0..self.keys.len() as u16).map(MeshId)
    }
}

impl std::ops::Index<MeshId> for MeshStructures {
    type Output = MeshStructure;

    fn index(&self, id: MeshId) -> &Self::Output {
        &self.structures[id.0 as usize]
    }
}

/// One mesh structure in the world, owned and saved by the chunk that contains its origin.
#[derive(Clone, Debug, wincode::SchemaWrite, wincode::SchemaRead)]
pub struct MeshInstance {
    /// Key of the [`MeshStructure`]. A key, unlike a [`MeshId`], stays valid when structures are added.
    pub mesh: String,
    pub origin: WorldCoord,
    /// Multiples of 90 degrees; only used by structures with a [`MeshRotation::Fixed`] rotation.
    pub quarter_turns: u8,
}

impl MeshInstance {
    /// The variant and rotation are not saved, but derived from the seed and origin,
    /// so a structure looks the same wherever it is placed from.
    fn variant_and_rotation(&self, structure: &MeshStructure, seed: i32) -> (usize, Quat) {
        let variant = (random(seed, self.origin, VARIANT_SALT) * structure.variants.len() as f32) as usize;
        let yaw = match structure.rotation {
            MeshRotation::Random => random(seed, self.origin, YAW_SALT) * std::f32::consts::TAU,
            MeshRotation::Fixed => self.quarter_turns as f32 * std::f32::consts::FRAC_PI_2,
        };
        (variant.min(structure.variants.len() - 1), Quat::from_rotation_y(yaw))
    }
}

/// Deterministic value in `[0, 1)` for a position.
fn random(seed: i32, origin: WorldCoord, salt: u64) -> f32 {
    let [x, y, z] = <[i32; 3]>::from(origin);
    hash01(seed, x, z, salt ^ (y as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15))
}

/// The number of quarter turns that makes the front (+z) of a fixed structure face the player.
pub fn quarter_turns_facing(look: Vec3) -> u8 {
    let yaw = (-look.x).atan2(-look.z);
    (yaw / std::f32::consts::FRAC_PI_2).round().rem_euclid(4.0) as u8
}

impl VoxelWorld {
    /// The origin of the mesh structure that occupies `coord`, if any.
    pub fn mesh_origin(&self, coord: WorldCoord) -> Option<WorldCoord> {
        let offset = self.get_voxel(coord)?.origin_offset()?;
        Some(offset.origin(coord))
    }

    pub fn mesh_instance(&self, origin: WorldCoord) -> Option<&MeshInstance> {
        self.get_chunk(origin.chunk_coord())?.meshes.iter().find(|instance| instance.origin == origin)
    }

    /// Places a mesh structure, if every voxel of its footprint is air.
    /// Occupied voxels are invisible and let light through like air, so nothing has to be remeshed.
    pub fn place_mesh(
        &mut self,
        commands: &mut Commands,
        structures: &MeshStructures,
        id: MeshId,
        origin: WorldCoord,
        quarter_turns: u8,
    ) -> bool {
        let cells: Vec<_> = structures[id].footprint(quarter_turns).map(|offset| origin + offset).collect();
        if !self.chunks.contains_key(&origin.chunk_coord())
            || !cells.iter().all(|&cell| self.get_voxel(cell).is_some_and(VoxelType::is_air))
        {
            return false;
        }

        for cell in cells {
            let offset = OriginOffset::between(cell, origin).expect("Footprints are validated when they are loaded");
            let chunk = self.chunks.get_mut(&cell.chunk_coord()).unwrap();
            Arc::make_mut(chunk)[cell.local_coord()] = VoxelType::occupied(offset);
        }

        let owner = self.chunks.get_mut(&origin.chunk_coord()).unwrap();
        Arc::make_mut(owner).meshes.push(MeshInstance {
            mesh: structures.key(id).to_owned(),
            origin,
            quarter_turns,
        });
        if let Some(entity) = owner.entity() {
            commands.entity(entity).insert(NeedsMeshSync);
        }
        true
    }

    /// Removes the mesh structure at `origin`, and clears the voxels that it occupied.
    pub fn remove_mesh(&mut self, commands: &mut Commands, structures: &MeshStructures, origin: WorldCoord) -> bool {
        let Some(owner) = self.chunks.get_mut(&origin.chunk_coord()) else {
            return false;
        };
        let Some(index) = owner.meshes.iter().position(|instance| instance.origin == origin) else {
            return false;
        };
        let instance = Arc::make_mut(owner).meshes.swap_remove(index);
        if let Some(entity) = owner.entity() {
            commands.entity(entity).insert(NeedsMeshSync);
        }

        let Some(id) = structures.id(&instance.mesh) else {
            warn!("Removed unknown mesh structure {}", instance.mesh);
            return true;
        };
        for offset in structures[id].footprint(instance.quarter_turns) {
            let cell = origin + offset;
            // Only clear voxels that still point to this structure
            if self.mesh_origin(cell) == Some(origin) {
                let chunk = self.chunks.get_mut(&cell.chunk_coord()).unwrap();
                Arc::make_mut(chunk)[cell.local_coord()] = VoxelType::AIR;
            }
        }
        true
    }
}

/// The scene of a placed mesh structure.
///
/// Public because `SunShadowPlugin` (chapter 24) lets everything below it cast shadows.
#[derive(Component)]
pub struct PlacedMesh {
    origin: WorldCoord,
}

/// Lets the tests of `SunShadowPlugin` spawn one, while the field stays private.
#[cfg(all(test, since24))]
impl Default for PlacedMesh {
    fn default() -> Self {
        Self {
            origin: WorldCoord::ZERO,
        }
    }
}

/// Marker component for a chunk whose mesh structure scenes no longer match its data.
#[derive(Component)]
#[component(storage = "SparseSet")]
struct NeedsMeshSync;
