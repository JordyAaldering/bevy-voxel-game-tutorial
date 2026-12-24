use crate::*;

#[cfg(since19)]
use std::collections::HashSet;
#[allow(unused_imports)]
use std::sync::Arc;

use better_default::Default;
#[allow(unused_imports)]
use bevy::{
    math::CompassQuadrant,
    platform::collections::HashMap,
    prelude::*,
    tasks::{AsyncComputeTaskPool, Task, block_on, futures_lite::future},
};
#[allow(unused_imports)]
use bevy_inspector_egui::{
    bevy_egui::{EguiContexts, EguiPrimaryContextPass},
    egui,
};

// Each submodule owns one part of the world's systems; `VoxelWorldPlugin::build` registers all of them, so the whole
// schedule can be read in one place.
#[cfg(since10)]
mod chunk_loading;
#[cfg(since13)]
mod generation;
#[cfg(since10)]
mod load_radius;
mod material;
#[cfg(all(since08, until12))]
mod meshing;
#[cfg(since13)]
mod worldgen;

#[cfg(since10)]
pub use load_radius::chunk_load_radius;
// The debug gizmos (chapter 12) draw the radii.
#[cfg(since12)]
pub use load_radius::{position_is_in_despawn_radius, position_is_in_spawn_radius};

#[cfg(all(since07, until14))]
pub const ATLAS_COLUMNS: u32 = 9;
#[cfg(all(since07, until14))]
pub const ATLAS_ROWS: u32 = 10;

/// Owns the voxel world: the `VoxelWorld` and `ChunkMaterial` resources and, depending on the chapter, chunk meshing,
/// chunk loading around the player and the chunk generation pipeline.
///
/// `build` registers the systems of all private submodules, so the whole schedule of the world reads in one place.
/// `default()` generates terrain; `empty_world()` is for the structure editor.
#[derive(Default)]
pub struct VoxelWorldPlugin {
    #[default(true)]
    generate_world: bool,
}

impl VoxelWorldPlugin {
    /// A world without terrain: a few empty chunks around the player, for the structure editor.
    ///
    /// Edge case: the flag is only read since chapter 19. Before that, this generates terrain just like `default()`.
    #[allow(dead_code)]
    pub fn empty_world() -> Self {
        Self { generate_world: false }
    }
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
            assert!(ecs.get::<Visibility>(world.entity).is_some());
            assert_eq!(*ecs.get::<Transform>(world.entity).unwrap(), Transform::IDENTITY);
            ecs.despawn(chunk);
            #[cfg(since10)]
            Arc::make_mut(world.chunks.get_mut(&coord).unwrap()).clear_entity();
            assert!(ecs.get_entity(world.entity).is_ok());
        }
    }

    #[cfg(since19)]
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

#[cfg(since19)]
#[derive(Default, Resource)]
pub struct ExplicitAirBlocks {
    pub enabled: bool,
    pub coords: HashSet<WorldCoord>,
}

#[cfg(since19)]
impl ExplicitAirBlocks {
    #[allow(dead_code)]
    pub fn enabled() -> Self {
        Self {
            enabled: true,
            coords: HashSet::new(),
        }
    }
}

#[cfg(all(since07, until14))]
#[derive(Resource)]
pub struct VoxelAtlas(pub TextureAtlasLayout);

#[cfg(until22)]
pub type ChunkMaterialAsset = StandardMaterial;
#[cfg(since23)]
pub type ChunkMaterialAsset = ChunkLightMaterial;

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

        #[cfg(all(since08, until12))]
        app.add_systems(PostUpdate, (meshing::poll_mesh_tasks, meshing::remesh_chunks).chain());

        #[cfg(all(since10, until12))]
        app.add_systems(
            Update,
            (
                chunk_loading::spawn_chunks_around_player,
                chunk_loading::retire_distant_chunks,
                chunk_loading::despawn_retired_chunks,
            )
                .chain(),
        );

        #[cfg(since13)]
        {
            app.add_observer(generation::on_chunk_data_changed);

            // Keep this block last in `build`: the empty world returns early, so anything registered after it would be
            // skipped for the structure editor.
            #[cfg(since19)]
            if !self.generate_world {
                // The structure editor keeps a small, empty world around the player instead of generating terrain.
                app.add_systems(Startup, chunk_loading::spawn_empty_world_chunks).add_systems(
                    Update,
                    (
                        chunk_loading::spawn_empty_chunks_around_player,
                        generation::poll_chunk_generation_tasks,
                        generation::start_chunk_generation_tasks,
                    )
                        .chain(),
                );
                return;
            }

            app.add_systems(
                Update,
                (
                    chunk_loading::spawn_chunks_around_player,
                    chunk_loading::retire_distant_chunks,
                    chunk_loading::despawn_retired_chunks,
                    generation::poll_chunk_generation_tasks,
                    generation::start_chunk_generation_tasks,
                )
                    .chain(),
            );
        }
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
    #[cfg(until12)]
    pub fn get_voxel(&self, pos: WorldCoord) -> Option<VoxelType> {
        if !pos.in_bounds() {
            return None;
        }

        let chunk_pos = pos.chunk_coord();
        self.get_chunk(chunk_pos).map(|chunk| {
            let voxel_pos = pos.local_coord();
            chunk[voxel_pos]
        })
    }

    #[cfg(since13)]
    pub fn get_voxel(&self, pos: WorldCoord) -> Option<VoxelType> {
        if !pos.in_bounds() {
            return None;
        }

        let chunk_pos = pos.chunk_coord();
        self.get_chunk(chunk_pos).filter(|chunk| chunk.generation_phase > ChunkGenerationPhase::Height).map(|chunk| {
            let voxel_pos = pos.local_coord();
            chunk[voxel_pos]
        })
    }

    pub fn is_solid(&self, pos: WorldCoord) -> bool {
        self.get_voxel(pos).is_some_and(VoxelType::is_solid)
    }
}

#[cfg(since08)]
impl VoxelWorld {
    #[cfg(until12)]
    pub fn get_chunk_mut(&mut self, pos: ChunkCoord) -> Option<&mut TChunkData> {
        self.chunks.get_mut(&pos)
    }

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

        if let Some(chunk) = self.get_chunk_mut(coord) {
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
            if let Some(neighbor) = self.get_chunk(coord + compass)
                && let Some(neighbor_entity) = neighbor.entity()
            {
                commands.entity(neighbor_entity).insert(NeedsRemesh);
            }
        }

        entity
    }

    #[cfg(until12)]
    pub fn set_voxel(&mut self, commands: &mut Commands, pos: WorldCoord, voxel: VoxelType) {
        let voxel_pos = pos.local_coord();
        let chunk_pos = pos.chunk_coord();
        let chunk = self.get_chunk_mut(chunk_pos).unwrap();
        Arc::make_mut(chunk)[voxel_pos] = voxel;

        if let Some(entity) = chunk.entity() {
            commands.entity(entity).insert(NeedsRemesh);
        }

        // Voxels on a chunk border influence the faces of the adjacent chunk
        if voxel_pos.x == 0 {
            if let Some(neighbor) = self.get_chunk(chunk_pos + CompassQuadrant::West)
                && let Some(entity) = neighbor.entity()
            {
                commands.entity(entity).insert(NeedsRemesh);
            }
        } else if voxel_pos.x == CHUNK_WIDTH - 1 {
            if let Some(neighbor) = self.get_chunk(chunk_pos + CompassQuadrant::East)
                && let Some(entity) = neighbor.entity()
            {
                commands.entity(entity).insert(NeedsRemesh);
            }
        }
        if voxel_pos.z == 0 {
            if let Some(neighbor) = self.get_chunk(chunk_pos + CompassQuadrant::South)
                && let Some(entity) = neighbor.entity()
            {
                commands.entity(entity).insert(NeedsRemesh);
            }
        } else if voxel_pos.z == CHUNK_WIDTH - 1 {
            if let Some(neighbor) = self.get_chunk(chunk_pos + CompassQuadrant::North)
                && let Some(entity) = neighbor.entity()
            {
                commands.entity(entity).insert(NeedsRemesh);
            }
        }
    }

    #[cfg(all(since13, until18))]
    pub fn set_voxel(&mut self, commands: &mut Commands, pos: WorldCoord, voxel: VoxelType) {
        let voxel_pos = pos.local_coord();
        let chunk_pos = pos.chunk_coord();
        let chunk = self.chunks.get_mut(&chunk_pos).unwrap();
        Arc::make_mut(chunk)[voxel_pos] = voxel;

        self.notify_chunk(commands, chunk_pos);

        // Voxels on a chunk border influence the faces of the adjacent chunk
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

    #[cfg(since19)]
    pub fn set_voxel(&mut self, commands: &mut Commands, pos: WorldCoord, voxel: VoxelType) {
        let voxel_pos = pos.local_coord();
        let chunk_pos = pos.chunk_coord();
        let chunk = self.chunks.get_mut(&chunk_pos).unwrap();
        Arc::make_mut(chunk).set_voxel(voxel_pos, voxel);

        self.notify_chunk(commands, chunk_pos);

        // Border edits can change neighboring voxel meshes and diagonal marching cells.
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

        // The edit can also change the light of every chunk that is close enough. That reach also covers
        // the smooth lighting normals of terrain (from chapter 24), which read two voxels into neighbours.
        #[cfg(since23)]
        for (dx, dz) in chunks_lit_through(voxel_pos) {
            let coord = ChunkCoord::new(chunk_pos.x + dx, chunk_pos.z + dz);
            if let Some(chunk) = self.chunks.get_mut(&coord) {
                Arc::make_mut(chunk).invalidate_light();
                self.notify_chunk(commands, coord);
            }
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
    #[cfg(since19)]
    pub fn spawn_empty_chunk(&mut self, commands: &mut Commands, coord: ChunkCoord) -> Option<Entity> {
        if self.chunks.contains_key(&coord) {
            return None;
        }

        let entity = commands
            .spawn((
                Name::new(format!("Chunk {coord}")),
                Transform::from_translation(coord.position()),
                InheritedVisibility::default(),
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

    pub fn spawn_chunk(&mut self, commands: &mut Commands, coord: ChunkCoord) -> Entity {
        let entity = commands
            .spawn((
                Name::new(format!("Chunk {coord}")),
                Transform::from_translation(coord.position()),
                InheritedVisibility::default(),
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

    pub fn get_chunk_neighbor(&self, pos: ChunkCoord, dx: i32, dz: i32) -> Option<&ChunkData> {
        let neighbor_pos = ChunkCoord::new(pos.x + dx, pos.z + dz);
        self.chunks.get(&neighbor_pos).map(Arc::as_ref)
    }

    /// Whether all neighbors required by `phase` have completed the phase before it.
    pub fn neighbors_ready_for(&self, coord: ChunkCoord, phase: ChunkGenerationPhase) -> bool {
        phase.neighbor_requirement().offsets().all(|(dx, dz)| {
            self.get_chunk_neighbor(coord, dx, dz).is_some_and(|neighbor| neighbor.generation_phase >= phase)
        })
    }

    /// Notifies the chunk at `coord` that its, or its neighbors' voxel data has changed.
    /// This triggers the chunk to advance to the next generation phase, if applicable.
    pub fn notify_chunk(&self, commands: &mut Commands, coord: ChunkCoord) {
        if let Some(entity) = self.get_chunk(coord).and_then(|chunk| chunk.entity()) {
            trace!("Notifying chunk {} of voxel data change", coord);
            commands.trigger(ChunkDataChanged { entity });
        }
    }

    pub fn notify_neighbors(&self, commands: &mut Commands, coord: ChunkCoord) {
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
pub fn chunk_debug_ui(mut contexts: EguiContexts, world: Res<VoxelWorld>) -> Result {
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

#[cfg(since14)]
impl VoxelWorld {
    pub fn save(&self) {
        for chunk in self.chunks.values() {
            chunk.save();
        }
    }
}

impl VoxelWorld {
    /// Writes the structure into the world, without triggering remeshes.
    /// Structures cannot extend further than one chunk away from their origin.
    #[cfg(all(since16, until18))]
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
            Arc::make_mut(chunk)[coord.local_coord()] = voxel.voxel;
        }
    }

    /// Writes the structure into the world, without triggering remeshes.
    /// Structures cannot extend further than one chunk away from their origin.
    #[cfg(all(since19, until21))]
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
            let voxel_type: VoxelType = voxel.voxel.into();
            chunk[local] = voxel_type;
        }
    }

    /// Writes the structure into the world, without triggering remeshes.
    /// Structures cannot extend further than one chunk away from their origin.
    /// Voxels occupied by a mesh structure are left alone, so it is never cut in half.
    #[cfg(since22)]
    pub fn place_structure(
        &mut self,
        commands: &mut Commands,
        mesh_structures: &MeshStructures,
        structure: &Structure,
        origin: WorldCoord,
    ) -> Result<(), String> {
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
            if !chunk[local].is_occupied() {
                chunk[local] = voxel.voxel.into();
            }
        }

        for mesh in &structure.meshes {
            let id = mesh_structures.id(&mesh.mesh).ok_or_else(|| format!("Unknown mesh structure: {}", mesh.mesh))?;
            self.place_mesh(commands, mesh_structures, id, origin + mesh.pos, mesh.quarter_turns.unwrap_or(0));
        }
        Ok(())
    }
}
