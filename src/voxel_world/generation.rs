//! Drives the phased chunk generation: starts a task for every chunk whose next phase is ready and applies the
//! results.
//!
//! Introduced in chapter 13. `VoxelWorldPlugin` registers the observer and both systems; the passes themselves live in
//! the `worldgen` module.

#[cfg(since19)]
use super::ChunkMaterial;
#[cfg(until14)]
use super::VoxelAtlas;
use super::worldgen::generate_chunk_height;
#[cfg(since16)]
use super::worldgen::generate_structures;
#[cfg(only17)]
use super::worldgen::sample_noise;
#[cfg(since18)]
use super::worldgen::{finish_noise, request_noise};
#[cfg(since17)]
use super::worldgen::{generate_caves, generate_ores};
use super::{ChunkLoadCentre, VoxelWorld};
#[cfg(since23)]
use crate::ChunkLight;
#[cfg(since18)]
use crate::GpuBackend;
#[cfg(since15)]
use crate::SharedVoxelAtlas;
#[cfg(since16)]
use crate::Structures;
#[cfg(until16)]
use crate::TerrainConfig;
#[cfg(since17)]
use crate::WorldConfig;
use crate::{
    Chunk, ChunkCoord, ChunkDataChanged, ChunkGenerationPhase, ChunkGenerationResult, ChunkGenerationTask,
    ChunkNeighbors, GameState, NeedsGenerationCheck,
};
#[cfg(since19)]
use crate::{ChunkMeshes, Direction, TerrainMesh, VoxelMesh, VoxelType};
#[cfg(since22)]
use crate::{MeshRotation, MeshStructures};
#[cfg(since21)]
use crate::{PlacedStructure, StructureAsset};

use std::sync::Arc;

#[cfg(since24)]
use bevy::camera::visibility::RenderLayers;
use bevy::{
    prelude::*,
    tasks::{AsyncComputeTaskPool, block_on, futures_lite::future},
};

/// How many chunks in each direction around the spawn point must be finished before the player spawns.
///
/// More than the chunk below the player, so there is also something to see. Much less than the load radius, so the game
/// starts while the chunks further away are still generated.
const READY_RADIUS: i32 = 2;

/// Returns the views in which both chunk mesh halves must render.
///
/// Explicit layer 0 keeps the mesh in the ordinary world camera while layer 1
/// lets the same geometry participate in the sun depth view. `RenderLayers` is
/// read from each renderable entity and is not inherited through `ChildOf`, so
/// callers attach this component directly to the mesh children. Constructing
/// the two-layer bitset is constant-time and does not duplicate mesh assets.
#[cfg(since24)]
fn chunk_mesh_render_layers() -> RenderLayers {
    RenderLayers::layer(0).with(1)
}

pub(super) fn on_chunk_data_changed(
    event: On<ChunkDataChanged>,
    chunks: Query<&Chunk>,
    world: Res<VoxelWorld>,
    mut commands: Commands,
) {
    // May be None if the chunk was despawned before the event was processed
    let Ok(chunk) = chunks.get(event.entity) else {
        return;
    };

    let chunk = world.get_chunk(chunk.coord).unwrap();

    // Ignore events for entities that have since been replaced by a reloaded chunk.
    if chunk.entity() == Some(event.entity) {
        commands.entity(event.entity).insert(NeedsGenerationCheck);
    }
}

/// Shows `mesh` on a mesh entity of a chunk: it replaces the `current` mesh, or becomes the first one.
///
/// Without vertices the entity gets no mesh at all, and loses the one it has. Most chunks have no blocks, and Bevy logs
/// a warning for every empty mesh that it sends to the GPU.
///
/// The first mesh is inserted together with the chunk material, although the entity may still have that from an earlier
/// mesh. Bevy's renderer forgets which material an entity uses when its `Mesh3d` is removed, and only looks again when
/// `MeshMaterial3d` or the visibility changes. With only a new `Mesh3d`, a block placed after the last one was broken
/// would stay invisible. This is also the only place where these entities get a material.
#[cfg(since19)]
fn show_mesh(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    material: &ChunkMaterial,
    entity: Entity,
    current: Option<&Mesh3d>,
    mesh: Mesh,
) -> Result<(), BevyError> {
    if mesh.count_vertices() == 0 {
        commands.entity(entity).remove::<Mesh3d>();
    } else if let Some(current) = current {
        meshes.insert(&current.0, mesh)?;
    } else {
        commands.entity(entity).insert((Mesh3d(meshes.add(mesh)), MeshMaterial3d(material.0.clone())));
    }

    Ok(())
}

/// Applies the results of finished generation tasks, moves their chunks to the next phase, and notifies the chunks that
/// may have been waiting for that.
///
/// Fails when a biome names a structure that does not exist. Edge case: from chapter 17, an edit in a chunk whose ore
/// or cave task is running is lost, because the result replaces all voxels.
pub(super) fn poll_chunk_generation_tasks(
    mut commands: Commands,
    mut world: ResMut<VoxelWorld>,
    mut meshes: ResMut<Assets<Mesh>>,
    #[cfg(since16)] structures: Res<Structures>,
    #[cfg(until18)] mut tasks: Query<(Entity, &Chunk, &mut ChunkGenerationTask, Option<&Mesh3d>)>,
    #[cfg(since19)] mut tasks: Query<(Entity, &Chunk, &mut ChunkGenerationTask, Option<&ChunkMeshes>)>,
    #[cfg(since19)] current_meshes: Query<&Mesh3d, Or<(With<VoxelMesh>, With<TerrainMesh>)>>,
    #[cfg(since19)] material: Res<ChunkMaterial>,
    #[cfg(since22)] mesh_structures: Res<MeshStructures>,
) -> Result<(), BevyError> {
    for (entity, chunk, mut task, chunk_mesh) in &mut tasks {
        let Some(result) = block_on(future::poll_once(&mut task.0)) else {
            continue;
        };

        match result {
            ChunkGenerationResult::Data(phase, generated) => {
                let data = &mut world[chunk];
                assert_eq!(data.generation_phase, phase);
                data.set_voxels(*generated);
                data.generation_phase = data.generation_phase.next();
                world.notify_chunk(&mut commands, chunk.coord);
                world.notify_neighbors(&mut commands, chunk.coord);
            }
            #[cfg(since16)]
            ChunkGenerationResult::Structures(origins) => {
                assert_eq!(world[chunk].generation_phase, ChunkGenerationPhase::Structures);
                for origin in origins {
                    #[cfg(since21)]
                    let PlacedStructure { asset, origin } = origin;

                    #[cfg(since19)]
                    // A cave may have removed the surface below the structure.
                    if world[chunk][(origin + Direction::Bottom).local_coord()] == VoxelType::AIR {
                        continue;
                    }

                    #[cfg(until20)]
                    world.place_structure(&structures.tree, origin);
                    #[cfg(since21)]
                    match asset {
                        StructureAsset::Voxel(name) => {
                            let structure = structures
                                .structures
                                .get(&name)
                                .ok_or_else(|| BevyError::error(format!("Unknown voxel structure: {name}")))?;
                            #[cfg(until21)]
                            world.place_structure(structure, origin);
                            #[cfg(since22)]
                            world
                                .place_structure_with_meshes(&mut commands, &mesh_structures, structure, origin)
                                .map_err(BevyError::error)?;
                        }
                        #[cfg(until21)]
                        StructureAsset::Mesh(name) => {
                            warn!("Cannot place mesh structure {name} yet");
                        }
                        #[cfg(since22)]
                        StructureAsset::Mesh(name) => {
                            let id = mesh_structures
                                .id(&name)
                                .ok_or_else(|| BevyError::error(format!("Unknown mesh structure: {name}")))?;
                            // A fixed rotation is chosen by whoever places it, which a biome cannot do
                            if mesh_structures[id].rotation == MeshRotation::Fixed {
                                return Err(BevyError::error(format!(
                                    "Mesh structure {name} has a fixed rotation, so it can only be placed as part of a structure",
                                )));
                            }
                            // Silently skipped if something is already in the way
                            world.place_mesh(&mut commands, &mesh_structures, id, origin, 0);
                        }
                    }
                }

                let data = &mut world[chunk];
                data.generation_phase = data.generation_phase.next();
                world.notify_chunk(&mut commands, chunk.coord);
                world.notify_neighbors(&mut commands, chunk.coord);
            }
            #[cfg(since23)]
            ChunkGenerationResult::Light { light, version } => {
                let data = &mut world[chunk];
                // A voxel changed while the light was computed, so it has to be computed again
                if data.light_version != version {
                    world.notify_chunk(&mut commands, chunk.coord);
                } else {
                    data.light = Some(Arc::new(light));
                    data.generation_phase = data.generation_phase.next();
                    world.notify_chunk(&mut commands, chunk.coord);
                    world.notify_neighbors(&mut commands, chunk.coord);
                }
            }
            #[cfg(until18)]
            ChunkGenerationResult::Mesh(mesh) => {
                match chunk_mesh {
                    Some(handle) => {
                        meshes.insert(&handle.0, mesh)?;
                    }
                    None => {
                        commands.entity(entity).insert(Mesh3d(meshes.add(mesh)));
                    }
                }

                let data = &mut world[chunk];
                assert!(data.generation_phase >= ChunkGenerationPhase::Mesh);
                data.generation_phase = data.generation_phase.next();
            }
            #[cfg(since19)]
            ChunkGenerationResult::Mesh { voxels, terrain } => {
                let chunk_meshes = match chunk_mesh {
                    Some(&ChunkMeshes { voxels, terrain }) => ChunkMeshes { voxels, terrain },
                    None => {
                        let voxels = commands
                            .spawn((
                                VoxelMesh,
                                Name::new("Voxels mesh"),
                                #[cfg(since24)]
                                chunk_mesh_render_layers(),
                                ChildOf(entity),
                            ))
                            .id();
                        let terrain = commands
                            .spawn((
                                TerrainMesh,
                                Name::new("Terrain mesh"),
                                #[cfg(since24)]
                                chunk_mesh_render_layers(),
                                ChildOf(entity),
                            ))
                            .id();
                        commands.entity(entity).insert(ChunkMeshes { voxels, terrain });
                        ChunkMeshes { voxels, terrain }
                    }
                };
                for (entity, mesh) in [(chunk_meshes.voxels, voxels), (chunk_meshes.terrain, terrain)] {
                    let current = current_meshes.get(entity).ok();
                    show_mesh(&mut commands, &mut meshes, &material, entity, current, mesh)?;
                }

                let data = &mut world[chunk];
                #[cfg(until22)]
                {
                    assert!(data.generation_phase >= ChunkGenerationPhase::Mesh);
                    data.generation_phase = data.generation_phase.next();
                }
                #[cfg(since23)]
                // An edit may have sent the chunk back to the lighting phase while this mesh was built
                if data.generation_phase >= ChunkGenerationPhase::Mesh {
                    data.generation_phase = data.generation_phase.next();
                }
            }
            #[cfg(since18)]
            ChunkGenerationResult::Error(e) => panic!("Chunk {} generation failed: {e}", chunk.coord),
        }

        commands.entity(entity).remove::<ChunkGenerationTask>();
    }

    Ok(())
}

/// Starts a background task for every marked chunk whose next phase can run.
///
/// A chunk whose neighbors are not far enough yet only loses its [`NeedsGenerationCheck`]: it is marked again when one
/// of them finishes a phase. A chunk that already has a task keeps the marker until that task is done. The tasks get
/// shared handles to the data they need, because they can't borrow the world.
pub(super) fn start_chunk_generation_tasks(
    mut commands: Commands,
    world: Res<VoxelWorld>,
    #[cfg(until16)] config: Res<TerrainConfig>,
    #[cfg(since17)] config: Res<WorldConfig>,
    #[cfg(until14)] atlas: Res<VoxelAtlas>,
    #[cfg(since15)] atlas: Res<SharedVoxelAtlas>,
    #[cfg(since18)] mut noise_backend: ResMut<GpuBackend>,
    chunks: Query<(Entity, &Chunk), (With<NeedsGenerationCheck>, Without<ChunkGenerationTask>)>,
) {
    let pool = AsyncComputeTaskPool::get();

    for (entity, chunk) in &chunks {
        let data = &world.chunks[&chunk.coord];
        let phase = data.generation_phase;
        commands.entity(entity).remove::<NeedsGenerationCheck>();

        // A finished chunk is checked again when voxels in or next to it change, and then only needs a new mesh
        let required_phase = match phase {
            ChunkGenerationPhase::Done => ChunkGenerationPhase::Mesh,
            _ => phase,
        };
        if !world.neighbors_ready_for(chunk.coord, required_phase) {
            continue;
        }

        let task = match phase {
            #[cfg(until16)]
            ChunkGenerationPhase::Height => {
                let data = Arc::clone(data);
                let config = config.clone();
                #[cfg(until15)]
                info!("Generating height data for chunk {}", chunk.coord);
                #[cfg(only16)]
                trace!("Generating {:?} for chunk {}", phase, chunk.coord);
                pool.spawn(async move {
                    let mut generated = Box::new((*data).clone());
                    generate_chunk_height(&mut generated, &config);
                    ChunkGenerationResult::Data(phase, generated)
                })
            }
            #[cfg(since17)]
            ChunkGenerationPhase::Height | ChunkGenerationPhase::Ores | ChunkGenerationPhase::Caves => {
                let data = Arc::clone(data);
                let config = config.clone();
                #[cfg(since18)]
                let noise = request_noise(&mut noise_backend, phase, &config, chunk.coord);
                trace!("Generating {:?} for chunk {}", phase, chunk.coord);
                pool.spawn(async move {
                    let mut generated = Box::new((*data).clone());
                    #[cfg(only17)]
                    let maps = sample_noise(phase, &config, generated.coord);
                    #[cfg(since18)]
                    let maps = match finish_noise(noise).await {
                        Ok(maps) => maps,
                        Err(error) => return ChunkGenerationResult::Error(error),
                    };
                    match phase {
                        ChunkGenerationPhase::Height => generate_chunk_height(&mut generated, &config),
                        ChunkGenerationPhase::Ores => generate_ores(&mut generated, &config, &maps),
                        ChunkGenerationPhase::Caves => generate_caves(&mut generated, &config, &maps[0]),
                        _ => unreachable!(),
                    }
                    ChunkGenerationResult::Data(phase, generated)
                })
            }
            #[cfg(since16)]
            ChunkGenerationPhase::Structures => {
                let coord = chunk.coord;
                let config = config.clone();
                trace!("Generating structures for chunk {}", coord);
                pool.spawn(async move { ChunkGenerationResult::Structures(generate_structures(coord, &config)) })
            }
            #[cfg(since23)]
            ChunkGenerationPhase::Lighting => {
                let data = Arc::clone(data);
                let neighbors = ChunkNeighbors::from(chunk.coord, &world.chunks);
                trace!("Propagating lighting {}", chunk.coord);
                pool.spawn(async move {
                    ChunkGenerationResult::Light {
                        light: ChunkLight::compute(&data, &neighbors),
                        version: data.light_version,
                    }
                })
            }
            ChunkGenerationPhase::Mesh | ChunkGenerationPhase::Done => {
                let data = Arc::clone(data);
                let neighbors = ChunkNeighbors::from(chunk.coord, &world.chunks);
                let atlas = atlas.0.clone();
                trace!("Generating mesh for chunk {}", chunk.coord);
                pool.spawn(async move {
                    #[cfg(until18)]
                    let result = ChunkGenerationResult::Mesh(data.build_mesh(&neighbors, &atlas));
                    #[cfg(since19)]
                    let result = ChunkGenerationResult::Mesh {
                        voxels: data.build_mesh(&neighbors, &atlas),
                        terrain: data.build_terrain_mesh(&neighbors, &atlas),
                    };
                    result
                })
            }
        };

        commands.entity(entity).insert(ChunkGenerationTask(task));
    }
}

/// Starts the game when the chunks within [`READY_RADIUS`] of the load centre have a mesh. That is the last phase, so
/// the player can also stand on them.
///
/// It also starts when no chunk has work left: then the missing chunks will never come, for example because the load
/// radius is too small, and waiting longer would not help. Waits as long as there is no load centre.
///
/// Runs after `ChunkSystems::Generate`. By then every chunk that can continue has a task or a [`NeedsGenerationCheck`],
/// also the chunks that were spawned in this frame.
pub(super) fn finish_world_generation(
    centre: Res<ChunkLoadCentre>,
    #[cfg(until18)] meshed: Query<&Chunk, With<Mesh3d>>,
    #[cfg(since19)] meshed: Query<&Chunk, With<ChunkMeshes>>,
    unfinished: Query<(), Or<(With<ChunkGenerationTask>, With<NeedsGenerationCheck>)>>,
    mut next_state: ResMut<NextState<GameState>>,
) {
    let Some(centre) = centre.0 else {
        return;
    };
    let centre = ChunkCoord::from_position(centre.x, centre.y);

    let is_near = |chunk: &&Chunk| {
        (chunk.coord.x - centre.x).abs() <= READY_RADIUS && (chunk.coord.z - centre.z).abs() <= READY_RADIUS
    };
    let needed = (2 * READY_RADIUS + 1).pow(2) as usize;

    if meshed.iter().filter(is_near).count() == needed || unfinished.is_empty() {
        next_state.set_if_different(GameState::Playing);
    }
}

#[cfg(all(test, since19))]
mod tests {
    use super::*;

    #[test]
    fn only_meshes_with_vertices_are_shown() {
        use crate::voxel_world::ChunkMaterialAsset;
        use bevy::{asset::RenderAssetUsages, ecs::world::CommandQueue, mesh::PrimitiveTopology};

        let mut ecs = World::new();
        let mut meshes = Assets::<Mesh>::default();
        let material = ChunkMaterial(Handle::default());
        let entity = ecs.spawn_empty().id();
        let mut show = |vertices: usize| {
            let mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
                .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, vec![[0.0; 3]; vertices]);
            let current = ecs.get::<Mesh3d>(entity).cloned();
            ecs.clear_trackers();
            let mut queue = CommandQueue::default();
            let mut commands = Commands::new(&mut queue, &ecs);
            show_mesh(&mut commands, &mut meshes, &material, entity, current.as_ref(), mesh).unwrap();
            queue.apply(&mut ecs);

            let shown = ecs.entity(entity).get_ref::<Mesh3d>()?;
            // Bevy forgets the material of an entity that loses its mesh, until the material changes
            let material = ecs.entity(entity).get_ref::<MeshMaterial3d<ChunkMaterialAsset>>().unwrap();
            assert_eq!(material.is_changed(), shown.is_added());
            assert_eq!(meshes.get(&shown.0).unwrap().count_vertices(), vertices);
            Some(shown.0.id())
        };

        assert_eq!(show(0), None);
        let first = show(3);
        assert!(first.is_some());
        // An edit changes the mesh in place
        assert_eq!(show(6), first);
        // The last block of the chunk is broken, and a new one is placed
        assert_eq!(show(0), None);
        assert!(show(3).is_some());
    }

    #[cfg(since24)]
    #[test]
    fn chunk_mesh_layers_cover_world_and_sun_views() {
        let layers = chunk_mesh_render_layers();

        assert!(layers.intersects(&RenderLayers::layer(0)));
        assert!(layers.intersects(&RenderLayers::layer(1)));
        assert!(!layers.intersects(&RenderLayers::layer(2)));

        // Bevy treats an absent component as this layer-0-only default.
        let default_layers = RenderLayers::default();
        assert!(default_layers.intersects(&RenderLayers::layer(0)));
        assert!(!default_layers.intersects(&RenderLayers::layer(1)));
    }
}
