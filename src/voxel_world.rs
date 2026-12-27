#[cfg(since23)]
use crate::ChunkLightMaterial;
#[cfg(since22)]
use crate::MeshStructures;
#[cfg(since21)]
use crate::NeedsGenerationCheck;
#[cfg(all(since08, until12))]
use crate::NeedsRemesh;
#[cfg(since16)]
use crate::Structure;
#[cfg(since23)]
use crate::chunks_lit_through;
#[cfg(since08)]
use crate::{CHUNK_WIDTH, Chunk, VoxelCoord};
use crate::{ChunkCoord, ChunkData};
#[cfg(since13)]
use crate::{ChunkDataChanged, ChunkGenerationPhase, GameState};
#[cfg(since07)]
use crate::{VoxelType, WorldCoord};

#[cfg(since19)]
use std::collections::HashSet;
#[cfg(since08)]
use std::sync::Arc;

use better_default::Default;
#[cfg(all(since08, until18))]
use bevy::math::CompassQuadrant;
use bevy::{platform::collections::HashMap, prelude::*};
#[cfg(only05)]
use bevy_inspector_egui::{
    bevy_egui::{EguiContexts, EguiPrimaryContextPass},
    egui,
};

// Each submodule owns one part of the world's systems; `VoxelWorldPlugin::build` registers all of them, so the whole
// schedule can be read in one place.
#[cfg(since08)]
mod block_edit;
#[cfg(since10)]
mod chunk_loading;
#[cfg(since13)]
mod generation;
#[cfg(since10)]
mod load_radius;
mod material;
#[cfg(all(since08, until12))]
mod meshing;
#[cfg(all(test, since08))]
mod tests;
#[cfg(since13)]
mod worldgen;

#[cfg(since08)]
pub use block_edit::BlockEdit;
#[cfg(since10)]
pub use chunk_loading::ChunkLoadCentre;
#[cfg(since10)]
pub use load_radius::chunk_load_radius;
// The debug gizmos (chapter 12) draw the radii.
#[cfg(since12)]
pub use load_radius::{position_is_in_despawn_radius, position_is_in_spawn_radius};

#[cfg(all(since07, until14))]
pub const ATLAS_COLUMNS: u32 = 9;
#[cfg(all(since07, until14))]
const ATLAS_ROWS: u32 = 10;

/// Owns the voxel world: the `VoxelWorld` and `ChunkMaterial` resources and, depending on the chapter, chunk meshing,
/// chunk loading around the `ChunkLoadCentre` and the chunk generation pipeline.
///
/// Since chapter 8 other plugins edit the world by sending `BlockEdit` messages, and order themselves against its
/// systems with the `ChunkSystems` sets.
///
/// `build` registers the systems of all private submodules, so the whole schedule of the world reads in one place.
/// `default()` generates terrain; `empty_world()` (since chapter 21) is for the structure editor.
#[derive(Default)]
pub struct VoxelWorldPlugin {
    /// Whether to load and generate terrain, or keep a small, empty world.
    #[cfg(since21)]
    #[default(true)]
    generate_world: bool,
}

#[cfg(since21)]
impl VoxelWorldPlugin {
    /// A world without terrain: a few empty chunks around the load centre, for the structure editor.
    #[allow(dead_code, reason = "only the structure editor uses it, which is a separate binary")]
    pub fn empty_world() -> Self {
        Self { generate_world: false }
    }
}

/// The parts of the world's work in `Update`, in the order they run. Other plugins use these sets to run before or
/// after a part, without knowing the systems in it.
///
/// Order your own systems with `.before(...)` or `.after(...)` a set; only `VoxelWorldPlugin` adds systems to the sets,
/// and its `build` configures the order between them.
#[cfg(since08)]
#[derive(Clone, Debug, PartialEq, Eq, Hash, SystemSet)]
pub enum ChunkSystems {
    /// Applies the [`BlockEdit`] messages. Systems that send them run before this set.
    Edit,
    /// Spawns and despawns chunks around the `ChunkLoadCentre`. Systems that move the centre run before this set.
    #[cfg(since10)]
    Load,
    /// Applies the results of the background tasks, and starts the next generation phase of chunks that are ready.
    /// Meshing is one of these phases. (Before chapter 13 it has no set: it runs in `PostUpdate`, after all sets.)
    #[cfg(since13)]
    Generate,
}

#[cfg(until07)]
type TChunkData = ChunkData;
/// Chunk data is shared with meshing tasks. Writes go through [`Arc::make_mut`],
/// which only copies a chunk if a task is still reading it.
#[cfg(since08)]
type TChunkData = Arc<ChunkData>;

/// All loaded chunks, by chunk coordinate. The single source of truth for voxel data: systems read and edit voxels
/// through it (`get_voxel`, `set_voxel`), and chunk entities only point into it. `entity` is the identity-transform
/// parent of all chunk entities, including chunks spawned later by streaming or the structure editor.
#[derive(Resource)]
pub struct VoxelWorld {
    pub chunks: HashMap<ChunkCoord, TChunkData>,
    pub entity: Entity,
}

impl FromWorld for VoxelWorld {
    fn from_world(world: &mut World) -> Self {
        let entity = world.spawn((Name::new("VoxelWorld"), Transform::default(), Visibility::default())).id();
        Self {
            chunks: HashMap::default(),
            entity,
        }
    }
}

#[cfg(all(test, since08))]
mod hierarchy_tests {
    use super::*;
    use bevy::ecs::world::CommandQueue;

    #[test]
    fn chunks_and_reloaded_chunks_share_the_world_parent() {
        let mut ecs = World::new();
        let mut world = VoxelWorld::from_world(&mut ecs);
        let coord = ChunkCoord::new(0, 0);
        #[cfg(since13)]
        {
            let mut chunk = ChunkData::new(coord, Entity::PLACEHOLDER);
            chunk.clear_entity();
            world.add_chunk(coord, Arc::new(chunk));
        }

        let spawn_count = if cfg!(since10) { 2 } else { 1 };
        for _ in 0..spawn_count {
            let mut queue = CommandQueue::default();
            let mut commands = Commands::new(&mut queue, &ecs);
            #[cfg(until12)]
            let chunk = world.spawn_chunk(&mut commands, coord, |_| {});
            #[cfg(since13)]
            let chunk = world.spawn_chunk(&mut commands, coord);
            queue.apply(&mut ecs);

            assert_eq!(ecs.get::<ChildOf>(chunk).unwrap().parent(), world.entity);
            #[cfg(since13)]
            assert!(ecs.get::<InheritedVisibility>(chunk).is_some());
            assert!(ecs.get::<Visibility>(world.entity).is_some());
            assert_eq!(*ecs.get::<Transform>(world.entity).unwrap(), Transform::IDENTITY);
            ecs.despawn(chunk);
            #[cfg(since10)]
            Arc::make_mut(world.chunks.get_mut(&coord).unwrap()).clear_entity();
            assert!(ecs.get_entity(world.entity).is_ok());
        }
    }

    #[cfg(since21)]
    #[test]
    fn empty_editor_chunks_share_the_world_parent() {
        let mut ecs = World::new();
        let mut world = VoxelWorld::from_world(&mut ecs);
        let mut queue = CommandQueue::default();
        let mut commands = Commands::new(&mut queue, &ecs);
        let coord = ChunkCoord::new(0, 0);
        let chunk = world.spawn_empty_chunk(&mut commands, coord).unwrap();
        assert!(world.spawn_empty_chunk(&mut commands, coord).is_none());
        queue.apply(&mut ecs);

        assert_eq!(ecs.get::<ChildOf>(chunk).unwrap().parent(), world.entity);
    }
}

/// The positions that a structure being edited wants to be empty ("explicit air").
///
/// A voxel that is not part of a structure leaves the terrain as it is, while explicit air clears it. Both are ordinary
/// air in the world, so the structure editor remembers the difference here. It draws, saves and loads these positions,
/// the player can target them like a block, and `apply_block_edits` keeps them up to date.
///
/// In the game this is never enabled, so the set stays empty.
#[cfg(since19)]
#[derive(Default, Resource)]
pub struct ExplicitAirBlocks {
    /// Whether broken blocks are remembered as explicit air.
    pub enabled: bool,
    pub coords: HashSet<WorldCoord>,
}

#[cfg(since19)]
impl ExplicitAirBlocks {
    /// An empty set that remembers broken blocks. Only the structure editor (chapter 22 and later) and tests use it.
    #[allow(dead_code, reason = "only the structure editor and tests use it")]
    pub fn enabled() -> Self {
        Self {
            enabled: true,
            coords: HashSet::new(),
        }
    }
}

/// Where each tile is in the texture atlas, used to look up the texture coordinates when a chunk mesh is built.
///
/// Inserted together with the [`ChunkMaterial`]. Public because `chapter07.rs` builds its mesh itself; after that only
/// the meshing in this module uses it. Chapter 15 replaces it with the `VoxelAtlas` of `voxel_atlas.rs`.
#[cfg(all(since07, until14))]
#[derive(Resource)]
pub struct VoxelAtlas(pub TextureAtlasLayout);

#[cfg(until22)]
type ChunkMaterialAsset = StandardMaterial;
#[cfg(since23)]
type ChunkMaterialAsset = ChunkLightMaterial;

/// The one material that all chunks share, so a change to it is visible on every chunk at once.
///
/// Inserted in `PreStartup`, so it exists before any chunk is spawned. Public because other modules use it: the chapter
/// files that spawn their own chunks (until chapter 9), the structure editor, and the plugins that change the material:
/// the sky (chapter 23), and the sun shadows and debug shaders (chapter 24).
#[derive(Resource)]
pub struct ChunkMaterial(pub Handle<ChunkMaterialAsset>);

impl Plugin for VoxelWorldPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<VoxelWorld>();
        #[cfg(since19)]
        app.init_resource::<ExplicitAirBlocks>();
        app.add_systems(PreStartup, material::setup_chunk_material);

        #[cfg(only05)]
        app.add_systems(EguiPrimaryContextPass, chunk_debug_ui);

        #[cfg(since10)]
        app.init_resource::<ChunkLoadCentre>().configure_sets(
            Update,
            (
                ChunkSystems::Edit,
                ChunkSystems::Load,
                #[cfg(since13)]
                ChunkSystems::Generate,
            )
                .chain(),
        );

        #[cfg(since08)]
        app.add_message::<BlockEdit>().add_systems(Update, block_edit::apply_block_edits.in_set(ChunkSystems::Edit));

        #[cfg(all(since08, until12))]
        app.add_systems(PostUpdate, (meshing::poll_mesh_tasks, meshing::remesh_chunks).chain());

        #[cfg(since13)]
        app.add_observer(generation::on_chunk_data_changed).add_systems(
            Update,
            (generation::poll_chunk_generation_tasks, generation::start_chunk_generation_tasks)
                .chain()
                .in_set(ChunkSystems::Generate),
        );

        #[cfg(since13)]
        app.add_systems(
            Update,
            generation::finish_world_generation
                .after(ChunkSystems::Generate)
                .run_if(in_state(GameState::WorldGeneration)),
        );

        #[cfg(since21)]
        // The structure editor keeps a small, empty world around the load centre instead of generating terrain. Keep
        // the loading systems last in `build`: this returns early, so anything registered after it would be skipped.
        if !self.generate_world {
            app.add_systems(Startup, chunk_loading::spawn_empty_world_chunks)
                .add_systems(Update, chunk_loading::spawn_empty_chunks_around_centre.in_set(ChunkSystems::Load));
            return;
        }

        #[cfg(since10)]
        app.add_systems(
            Update,
            (
                chunk_loading::spawn_chunks_around_centre,
                chunk_loading::retire_distant_chunks,
                chunk_loading::despawn_retired_chunks,
            )
                .chain()
                .in_set(ChunkSystems::Load),
        );
    }
}

impl VoxelWorld {
    pub fn add_chunk(&mut self, pos: ChunkCoord, chunk: TChunkData) {
        debug_assert!(!self.chunks.contains_key(&pos));
        self.chunks.insert(pos, chunk);
    }

    pub fn get_chunk(&self, pos: ChunkCoord) -> Option<&TChunkData> {
        self.chunks.get(&pos)
    }

    #[cfg(until07)]
    pub fn iter(&self) -> impl Iterator<Item = (&ChunkCoord, &TChunkData)> {
        self.chunks.iter()
    }
}

#[cfg(since07)]
impl VoxelWorld {
    /// The voxel at `pos`, or `None` above or below the world and in chunks that are not loaded.
    ///
    /// Since chapter 13 also `None` in a chunk without terrain: its voxels only mean something after the height phase.
    pub fn get_voxel(&self, pos: WorldCoord) -> Option<VoxelType> {
        if !pos.in_bounds() {
            return None;
        }

        let chunk = self.get_chunk(pos.chunk_coord())?;
        #[cfg(since13)]
        if chunk.generation_phase <= ChunkGenerationPhase::Height {
            return None;
        }

        Some(chunk[pos.local_coord()])
    }

    pub fn is_solid(&self, pos: WorldCoord) -> bool {
        self.get_voxel(pos).is_some_and(VoxelType::is_solid)
    }
}

#[cfg(since08)]
impl VoxelWorld {
    /// Spawns an entity for the chunk at `coord`. The voxel data is generated only
    /// if it does not exist yet, so earlier modifications survive unloading.
    #[cfg(until12)]
    pub fn spawn_chunk(
        &mut self,
        commands: &mut Commands,
        coord: ChunkCoord,
        generate_chunk: impl FnOnce(&mut ChunkData),
    ) -> Entity {
        let entity = commands
            .spawn((
                Name::new(format!("Chunk {coord}")),
                Transform::from_translation(coord.position()),
                Chunk::new(coord),
                NeedsRemesh,
                ChildOf(self.entity),
            ))
            .id();

        if let Some(chunk) = self.chunks.get_mut(&coord) {
            Arc::make_mut(chunk).set_entity(entity);
        } else {
            let mut chunk = ChunkData::new(coord, entity);
            generate_chunk(&mut chunk);
            self.add_chunk(coord, Arc::new(chunk));
        }

        // Existing neighbors previously treated this side as open, so their border faces change
        for compass in [
            CompassQuadrant::North,
            CompassQuadrant::East,
            CompassQuadrant::South,
            CompassQuadrant::West,
        ] {
            self.notify_chunk(commands, coord + compass);
        }

        entity
    }

    /// Changes one voxel, and notifies every chunk whose mesh (or light, since chapter 23) may change with it.
    ///
    /// Panics if the chunk of `pos` has no data, so only use positions for which `get_voxel` returned a voxel.
    pub fn set_voxel(&mut self, commands: &mut Commands, pos: WorldCoord, voxel: VoxelType) {
        let voxel_pos = pos.local_coord();
        let chunk_pos = pos.chunk_coord();
        let chunk = self.chunks.get_mut(&chunk_pos).unwrap();
        Arc::make_mut(chunk)[voxel_pos] = voxel;

        self.notify_chunk(commands, chunk_pos);
        self.notify_chunks_bordering(commands, chunk_pos, voxel_pos);

        #[cfg(since23)]
        // The edit can also change the light of every chunk that is close enough. That reach also covers
        // the smooth lighting normals of terrain (from chapter 24), which read two voxels into neighbours.
        for (dx, dz) in chunks_lit_through(voxel_pos) {
            let coord = ChunkCoord::new(chunk_pos.x + dx, chunk_pos.z + dz);
            if let Some(chunk) = self.chunks.get_mut(&coord) {
                Arc::make_mut(chunk).invalidate_light();
                self.notify_chunk(commands, coord);
            }
        }
    }

    /// Notifies the neighbors of `chunk_pos` whose mesh depends on the voxel at `voxel_pos`: a voxel on a chunk border
    /// influences the faces of the adjacent chunk.
    #[cfg(until18)]
    fn notify_chunks_bordering(&self, commands: &mut Commands, chunk_pos: ChunkCoord, voxel_pos: VoxelCoord) {
        if voxel_pos.x == 0 {
            self.notify_chunk(commands, chunk_pos + CompassQuadrant::West);
        } else if voxel_pos.x == CHUNK_WIDTH - 1 {
            self.notify_chunk(commands, chunk_pos + CompassQuadrant::East);
        }

        if voxel_pos.z == 0 {
            self.notify_chunk(commands, chunk_pos + CompassQuadrant::South);
        } else if voxel_pos.z == CHUNK_WIDTH - 1 {
            self.notify_chunk(commands, chunk_pos + CompassQuadrant::North);
        }
    }

    /// Notifies the neighbors of `chunk_pos` whose mesh depends on the voxel at `voxel_pos`: a voxel on a chunk border
    /// influences the faces of the adjacent chunk, and the marching cells of diagonal chunks.
    #[cfg(since19)]
    fn notify_chunks_bordering(&self, commands: &mut Commands, chunk_pos: ChunkCoord, voxel_pos: VoxelCoord) {
        let x_offsets: &[i32] = if voxel_pos.x <= 1 {
            &[-1, 0]
        } else if voxel_pos.x >= CHUNK_WIDTH - 2 {
            &[0, 1]
        } else {
            &[0]
        };
        let z_offsets: &[i32] = if voxel_pos.z <= 1 {
            &[-1, 0]
        } else if voxel_pos.z >= CHUNK_WIDTH - 2 {
            &[0, 1]
        } else {
            &[0]
        };

        for &dz in z_offsets {
            for &dx in x_offsets {
                if dx != 0 || dz != 0 {
                    self.notify_chunk(commands, ChunkCoord::new(chunk_pos.x + dx, chunk_pos.z + dz));
                }
            }
        }
    }

    /// Marks the chunk at `coord` to be meshed again, because its own voxels or those of a neighbor changed.
    /// Does nothing if the chunk is not loaded.
    #[cfg(until12)]
    fn notify_chunk(&self, commands: &mut Commands, coord: ChunkCoord) {
        if let Some(entity) = self.get_chunk(coord).and_then(|chunk| chunk.entity()) {
            commands.entity(entity).insert(NeedsRemesh);
        }
    }
}

#[cfg(since08)]
impl std::ops::Index<&Chunk> for VoxelWorld {
    type Output = ChunkData;

    fn index(&self, chunk: &Chunk) -> &Self::Output {
        self.chunks.get(&chunk.coord).expect("A chunk entity cannot exist without its data")
    }
}

#[cfg(since08)]
impl std::ops::IndexMut<&Chunk> for VoxelWorld {
    fn index_mut(&mut self, chunk: &Chunk) -> &mut Self::Output {
        Arc::make_mut(self.chunks.get_mut(&chunk.coord).expect("A chunk entity cannot exist without its data"))
    }
}

#[cfg(since13)]
impl VoxelWorld {
    /// Spawns a chunk without any blocks, or returns `None` if the chunk already exists.
    ///
    /// The chunk skips world generation: its phase is already `Done`, and it only gets the [`NeedsGenerationCheck`]
    /// marker to be meshed. The caller adds the chunk material to the returned entity.
    ///
    /// Only for a world without terrain: the empty-world systems in `chunk_loading.rs` use it, and it is public because
    /// the structure editor also calls it, for the chunks around a structure that it loads.
    #[cfg(since21)]
    pub fn spawn_empty_chunk(&mut self, commands: &mut Commands, coord: ChunkCoord) -> Option<Entity> {
        if self.chunks.contains_key(&coord) {
            return None;
        }

        let entity = commands
            .spawn((
                Name::new(format!("Chunk {coord}")),
                Transform::from_translation(coord.position()),
                Chunk::new(coord),
                NeedsGenerationCheck,
                ChildOf(self.entity),
            ))
            .id();
        let mut chunk = ChunkData::new(coord, entity);
        chunk.generation_phase = ChunkGenerationPhase::Done;
        self.add_chunk(coord, Arc::new(chunk));

        Some(entity)
    }

    fn spawn_chunk(&mut self, commands: &mut Commands, coord: ChunkCoord) -> Entity {
        let entity = commands
            .spawn((
                Name::new(format!("Chunk {coord}")),
                Transform::from_translation(coord.position()),
                Chunk::new(coord),
                ChildOf(self.entity),
            ))
            .id();

        if let Some(chunk) = self.chunks.get_mut(&coord) {
            Arc::make_mut(chunk).set_entity(entity);
        } else {
            #[cfg(until13)]
            let chunk = ChunkData::new(coord, entity);

            #[cfg(since14)]
            let chunk = ChunkData::load(coord, entity).unwrap_or_else(|| ChunkData::new(coord, entity));

            self.add_chunk(coord, Arc::new(chunk));
        }

        commands.trigger(ChunkDataChanged { entity });

        entity
    }

    fn get_chunk_neighbor(&self, pos: ChunkCoord, dx: i32, dz: i32) -> Option<&ChunkData> {
        let neighbor_pos = ChunkCoord::new(pos.x + dx, pos.z + dz);
        self.chunks.get(&neighbor_pos).map(Arc::as_ref)
    }

    /// Whether all neighbors required by `phase` have completed the phase before it.
    fn neighbors_ready_for(&self, coord: ChunkCoord, phase: ChunkGenerationPhase) -> bool {
        phase.neighbor_requirement().offsets().all(|(dx, dz)| {
            self.get_chunk_neighbor(coord, dx, dz).is_some_and(|neighbor| neighbor.generation_phase >= phase)
        })
    }

    /// Notifies the chunk at `coord` that its, or its neighbors' voxel data has changed.
    /// This triggers the chunk to advance to the next generation phase, if applicable.
    fn notify_chunk(&self, commands: &mut Commands, coord: ChunkCoord) {
        if let Some(entity) = self.get_chunk(coord).and_then(|chunk| chunk.entity()) {
            trace!("Notifying chunk {} of voxel data change", coord);
            commands.trigger(ChunkDataChanged { entity });
        }
    }

    fn notify_neighbors(&self, commands: &mut Commands, coord: ChunkCoord) {
        for dz in -1..=1 {
            for dx in -1..=1 {
                if dx != 0 || dz != 0 {
                    self.notify_chunk(commands, ChunkCoord::new(coord.x + dx, coord.z + dz));
                }
            }
        }
    }
}

#[cfg(since10)]
impl VoxelWorld {
    fn is_loaded(&self, coord: ChunkCoord) -> bool {
        self.chunks.get(&coord).is_some_and(|chunk| chunk.entity().is_some())
    }
}

#[cfg(only05)]
fn chunk_debug_ui(mut contexts: EguiContexts, world: Res<VoxelWorld>) -> Result {
    egui::Window::new("Chunks").show(contexts.ctx_mut()?, |ui| {
        ui.label(format!("Loaded chunks: {}", world.chunks.len()));

        ui.separator();

        for (coord, chunk) in &world.chunks {
            let solid_voxels = chunk.iter().filter(|(_, v)| !matches!(v, crate::VoxelType::Air)).count();

            ui.collapsing(format!("Chunk {coord}"), |ui| ui.label(format!("Solid voxels: {solid_voxels}")));
        }
    });

    Ok(())
}

#[cfg(since16)]
impl VoxelWorld {
    /// Writes the voxels of the structure into the world, without triggering remeshes.
    /// Structures cannot extend further than one chunk away from their origin.
    ///
    /// Since chapter 22, voxels occupied by a mesh structure are left alone, so it is never cut in half. The meshes of
    /// the structure itself are placed by `place_structure_with_meshes`.
    fn place_structure(&mut self, structure: &Structure, origin: WorldCoord) {
        for voxel in &structure.voxels {
            let coord = origin + voxel.pos;
            if !coord.in_bounds() {
                continue;
            }

            let chunk = self
                .chunks
                .get_mut(&coord.chunk_coord())
                .expect("Structure generation requires all neighboring chunk data");
            let chunk = Arc::make_mut(chunk);
            let local = coord.local_coord();
            #[cfg(since22)]
            if chunk[local].is_occupied() {
                continue;
            }

            #[cfg(until18)]
            let voxel_type = voxel.voxel;
            #[cfg(since19)]
            let voxel_type = voxel.voxel.into();
            chunk[local] = voxel_type;
        }
    }

    /// Writes the voxels of the structure into the world, and then places its mesh structures.
    ///
    /// Same limits as [`Self::place_structure`]. Fails when the structure names an unknown mesh structure; its voxels
    /// are already placed by then.
    #[cfg(since22)]
    fn place_structure_with_meshes(
        &mut self,
        commands: &mut Commands,
        mesh_structures: &MeshStructures,
        structure: &Structure,
        origin: WorldCoord,
    ) -> Result<(), String> {
        self.place_structure(structure, origin);

        for mesh in &structure.meshes {
            let id = mesh_structures.id(&mesh.mesh).ok_or_else(|| format!("Unknown mesh structure: {}", mesh.mesh))?;
            self.place_mesh(commands, mesh_structures, id, origin + mesh.pos, mesh.quarter_turns.unwrap_or(0));
        }
        Ok(())
    }
}
