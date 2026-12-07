//! Structures that are rendered as a 3D model instead of as voxels, such as trees.
//!
//! A mesh structure still takes up space in the voxel world: every voxel of its footprint
//! is an invisible *occupied* voxel that points back to the structure's origin.
//! The chunk that contains the origin owns the [`MeshInstance`] and saves it.
//! The rendered scenes are derived from that data, just like chunk meshes.

use crate::*;

use std::{collections::BTreeMap, fs, sync::Arc};

use bevy::{
    prelude::*,
    ecs::system::SystemParam,
    picking::mesh_picking::ray_cast::{MeshRayCast, MeshRayCastSettings},
};
use serde::{Deserialize, Serialize};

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
        (range.contains(&x) && range.contains(&y) && range.contains(&z))
            .then_some(Self { x: x as i8, y: y as i8, z: z as i8 })
    }

    /// The offset from `cell` to `origin`.
    pub fn between(cell: WorldCoord, origin: WorldCoord) -> Option<Self> {
        let [cx, cy, cz] = <[i32; 3]>::from(cell);
        let [ox, oy, oz] = <[i32; 3]>::from(origin);
        Self::new(ox - cx, oy - cy, oz - cz)
    }

    /// Packs the offset into the lower 12 bits.
    pub const fn to_bits(self) -> u16 {
        (self.x as u8 & 0xF) as u16
            | ((self.y as u8 & 0xF) as u16) << 4
            | ((self.z as u8 & 0xF) as u16) << 8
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
            self.rotation == MeshRotation::Fixed || self.voxels.iter().all(|&voxel| {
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
        let structures: BTreeMap<String, MeshStructure> = serde_json::from_str(&json)
            .map_err(|e| format!("{}: {e}", Self::PATH))?;

        for (key, structure) in &structures {
            structure.validate().map_err(|e| format!("{}: {key}: {e}", Self::PATH))?;
        }

        let (keys, structures) = structures.into_iter().unzip();
        Ok(Self { keys, structures })
    }

    pub fn id(&self, key: &str) -> Option<MeshId> {
        self.keys.iter().position(|k| k == key).map(|index| MeshId(index as u16))
    }

    pub fn key(&self, id: MeshId) -> &str {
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
    pub fn variant_and_rotation(&self, structure: &MeshStructure, seed: i32) -> (usize, Quat) {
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
        self.get_chunk(origin.chunk_coord())?
            .meshes
            .iter()
            .find(|instance| instance.origin == origin)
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
        let cells: Vec<_> = structures[id].footprint(quarter_turns)
            .map(|offset| origin + offset)
            .collect();
        if !self.chunks.contains_key(&origin.chunk_coord())
            || !cells.iter().all(|&cell| self.get_voxel(cell).is_some_and(VoxelType::is_air))
        {
            return false;
        }

        for cell in cells {
            let offset = OriginOffset::between(cell, origin)
                .expect("Footprints are validated when they are loaded");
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
    pub fn remove_mesh(
        &mut self,
        commands: &mut Commands,
        structures: &MeshStructures,
        origin: WorldCoord,
    ) -> bool {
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

pub struct MeshStructurePlugin;

impl Plugin for MeshStructurePlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(MeshStructures::load().unwrap_or_else(|e| panic!("Failed to load mesh structures: {e}")))
            .add_systems(PreStartup, load_mesh_assets)
            .add_systems(PostUpdate, sync_mesh_scenes);
    }
}

/// Chunk component that refers to the child entity grouping the scenes of its mesh structures.
#[derive(Component)]
pub struct MeshStructureGroup(pub Entity);

/// The scene of a placed mesh structure.
#[derive(Component)]
pub struct PlacedMesh {
    pub origin: WorldCoord,
}

/// Marker component for a chunk whose mesh structure scenes no longer match its data.
#[derive(Component)]
#[component(storage = "SparseSet")]
pub struct NeedsMeshSync;

fn load_mesh_assets(mut structures: ResMut<MeshStructures>, asset_server: Res<AssetServer>) {
    for structure in &mut structures.structures {
        structure.scenes = structure.variants
            .iter()
            .map(|path| asset_server.load(GltfAssetLabel::Scene(0).from_asset(path.clone())))
            .collect();
        structure.preview_image = asset_server.load(structure.preview.clone());
    }
}

/// Spawns and despawns scenes so that they match the mesh instances of each chunk.
/// Runs for new chunk entities, and chunks whose instances have changed.
fn sync_mesh_scenes(
    mut commands: Commands,
    world: Res<VoxelWorld>,
    structures: Res<MeshStructures>,
    config: Res<WorldConfig>,
    chunks: Query<(Entity, &Chunk, Option<&MeshStructureGroup>), Or<(Added<Chunk>, With<NeedsMeshSync>)>>,
    children: Query<&Children>,
    placed: Query<&PlacedMesh>,
) {
    for (entity, chunk, group) in &chunks {
        commands.entity(entity).remove::<NeedsMeshSync>();
        let Some(data) = world.get_chunk(chunk.coord) else {
            continue;
        };

        let group = match group {
            Some(group) => group.0,
            None => {
                let group = commands.spawn((
                    Name::new("Mesh structures"),
                    Transform::default(),
                    Visibility::default(),
                    ChildOf(entity),
                )).id();
                commands.entity(entity).insert(MeshStructureGroup(group));
                group
            }
        };

        let spawned: Vec<_> = children.get(group)
            .into_iter()
            .flatten()
            .filter_map(|&child| placed.get(child).ok().map(|placed| (child, placed.origin)))
            .collect();

        for &(child, origin) in &spawned {
            if !data.meshes.iter().any(|instance| instance.origin == origin) {
                commands.entity(child).despawn();
            }
        }

        for instance in &data.meshes {
            if spawned.iter().any(|&(_, origin)| origin == instance.origin) {
                continue;
            }
            let Some(id) = structures.id(&instance.mesh) else {
                warn!("Unknown mesh structure {} at {}", instance.mesh, instance.origin);
                continue;
            };
            let structure = &structures[id];
            let (variant, rotation) = instance.variant_and_rotation(structure, config.seed);
            // The model stands in the middle of the bottom of its origin voxel
            let translation = instance.origin.position() - chunk.coord.position() + vec3(0.5, 0.0, 0.5);
            commands.spawn((
                Name::new(structure.name.clone()),
                PlacedMesh { origin: instance.origin },
                WorldAssetRoot(structure.scenes[variant].clone()),
                Transform {
                    translation,
                    rotation,
                    scale: Vec3::splat(structure.scale),
                },
                ChildOf(group),
            ));
        }
    }
}

/// What the player is looking at.
pub enum WorldHit {
    Voxel(VoxelHit),
    /// The origin of a mesh structure.
    Mesh(WorldCoord),
}

/// Casts rays against the actual triangles of placed mesh structures.
#[derive(SystemParam)]
pub struct MeshPicker<'w, 's> {
    ray_cast: MeshRayCast<'w, 's>,
    placed: Query<'w, 's, &'static PlacedMesh>,
    parents: Query<'w, 's, &'static ChildOf>,
}

impl MeshPicker<'_, '_> {
    /// The origin of the closest mesh structure hit by the ray, and the distance to it.
    pub fn cast(&mut self, origin: Vec3, look: Dir3, max_distance: f32) -> Option<(WorldCoord, f32)> {
        let Self { ray_cast, placed, parents } = self;
        // The hit entity is a mesh deep inside the scene, so walk up to the placed structure
        let owner = |mut entity: Entity| loop {
            if let Ok(placed) = placed.get(entity) {
                return Some(placed.origin);
            }
            entity = parents.get(entity).ok()?.parent();
        };
        let filter = |entity| owner(entity).is_some();
        let settings = MeshRayCastSettings::default().with_filter(&filter);

        let (entity, hit) = ray_cast.cast_ray(Ray3d::new(origin, look), &settings).first()?;
        (hit.distance <= max_distance).then(|| (owner(*entity).unwrap(), hit.distance))
    }

    /// Finds the closest voxel or mesh structure along the ray.
    /// The voxel ray skips occupied voxels, because the mesh inside them is hit precisely instead.
    pub fn find_target(
        &mut self,
        is_solid: impl Fn(WorldCoord) -> bool,
        origin: Vec3,
        look: Dir3,
        max_distance: f32,
    ) -> Option<WorldHit> {
        let mesh = self.cast(origin, look, max_distance);
        let voxel_distance = mesh.map_or(max_distance, |(_, distance)| distance);
        if let Some(hit) = find_voxel(is_solid, origin, look, voxel_distance) {
            return Some(WorldHit::Voxel(hit));
        }
        mesh.map(|(origin, _)| WorldHit::Mesh(origin))
    }
}

#[cfg(all(test, since22))]
mod tests {
    use super::*;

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

        let mut world = VoxelWorld::default();
        for z in -1..=1 {
            for x in -1..=1 {
                let coord = ChunkCoord::new(x, z);
                let mut chunk = ChunkData::new(coord, Entity::PLACEHOLDER);
                chunk.generation_phase = ChunkGenerationPhase::Done;
                world.chunks.insert(coord, Arc::new(chunk));
            }
        }
        let ecs = World::new();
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
                trees += config.placed_structures(column, x, z)
                    .iter()
                    .filter(|placed| matches!(placed.asset, StructureAsset::Mesh(_)))
                    .count();
            }
        }
        assert!(trees > 0);
    }

    #[test]
    fn meshes_json_is_valid() {
        let structures = MeshStructures::load().unwrap();
        assert!(structures.id("oak").is_some());
        assert!(structures.id("spruce").is_some());
    }
}
