//! Drives the phased chunk generation: starts a task for every chunk whose next phase is ready and applies the
//! results.
//!
//! Introduced in chapter 13. `VoxelWorldPlugin` registers the observer and both systems; the passes themselves live in
//! the `worldgen` module.

use super::worldgen::*;
use super::*;

#[cfg(since24)]
use bevy::camera::visibility::RenderLayers;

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

#[cfg(all(since13, until18))]
pub(super) fn poll_chunk_generation_tasks(
    mut commands: Commands,
    mut world: ResMut<VoxelWorld>,
    mut meshes: ResMut<Assets<Mesh>>,
    #[cfg(since16)] structures: Res<Structures>,
    mut tasks: Query<(Entity, &Chunk, &mut ChunkGenerationTask, Option<&Mesh3d>)>,
) -> Result<(), BevyError> {
    for (entity, chunk, mut task, mesh3d) in &mut tasks {
        let Some(result) = block_on(future::poll_once(&mut task.0)) else {
            continue;
        };

        match result {
            #[cfg(until15)]
            ChunkGenerationResult::Data(generated) => {
                let data = &mut world[&chunk];

                assert_eq!(data.generation_phase, ChunkGenerationPhase::Height);

                data.set_voxels(*generated);
                data.generation_phase = data.generation_phase.next();
                world.notify_chunk(&mut commands, chunk.coord);
                world.notify_neighbors(&mut commands, chunk.coord);
            }
            #[cfg(since16)]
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
                    world.place_structure(&structures.tree, origin);
                }

                let data = &mut world[chunk];
                data.generation_phase = data.generation_phase.next();
                world.notify_chunk(&mut commands, chunk.coord);
                world.notify_neighbors(&mut commands, chunk.coord);
            }
            ChunkGenerationResult::Mesh(mesh) => {
                match mesh3d {
                    Some(handle) => {
                        meshes.insert(&handle.0, mesh)?;
                    }
                    None => {
                        commands.entity(entity).insert(Mesh3d(meshes.add(mesh)));
                    }
                }

                let data = &mut world[&chunk];
                assert!(data.generation_phase >= ChunkGenerationPhase::Mesh);
                data.generation_phase = data.generation_phase.next();
            }
            #[cfg(since18)]
            ChunkGenerationResult::Error(e) => panic!("Chunk {} generation failed: {e}", chunk.coord),
        }

        commands.entity(entity).remove::<ChunkGenerationTask>();
    }

    Ok(())
}

#[cfg(since19)]
pub(super) fn poll_chunk_generation_tasks(
    mut commands: Commands,
    mut world: ResMut<VoxelWorld>,
    mut meshes: ResMut<Assets<Mesh>>,
    structures: Res<Structures>,
    mut tasks: Query<(Entity, &Chunk, &mut ChunkGenerationTask, Option<&ChunkMeshes>)>,
    voxel_meshes: Query<&Mesh3d, With<VoxelMesh>>,
    terrain_meshes: Query<&Mesh3d, With<TerrainMesh>>,
    material: Res<ChunkMaterial>,
    #[cfg(since22)] mesh_structures: Res<MeshStructures>,
) -> Result<(), BevyError> {
    for (entity, chunk, mut task, chunk_meshes) in &mut tasks {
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
            ChunkGenerationResult::Structures(origins) => {
                assert_eq!(world[chunk].generation_phase, ChunkGenerationPhase::Structures);
                for origin in origins {
                    #[cfg(until20)]
                    {
                        // A cave may have removed the surface below the tree.
                        let ground = origin + Direction::Bottom;
                        if world.chunks[&chunk.coord][ground.local_coord()] == VoxelType::AIR {
                            continue;
                        }
                        world.place_structure(&structures.tree, origin);
                    }
                    #[cfg(since21)]
                    {
                        let ground = origin.origin + Direction::Bottom;
                        if world.chunks[&chunk.coord][ground.local_coord()] == VoxelType::AIR {
                            continue;
                        }
                        match &origin.asset {
                            StructureAsset::Voxel(name) => {
                                let structure = structures
                                    .structures
                                    .get(name)
                                    .ok_or_else(|| BevyError::error(format!("Unknown voxel structure: {name}")))?;
                                #[cfg(until21)]
                                world.place_structure(structure, origin.origin);
                                #[cfg(since22)]
                                world
                                    .place_structure(&mut commands, &mesh_structures, structure, origin.origin)
                                    .map_err(BevyError::error)?;
                            }
                            #[cfg(until21)]
                            StructureAsset::Mesh(name) => {
                                warn!("Cannot place mesh structure {name} yet");
                            }
                            #[cfg(since22)]
                            StructureAsset::Mesh(name) => {
                                let id = mesh_structures
                                    .id(name)
                                    .ok_or_else(|| BevyError::error(format!("Unknown mesh structure: {name}")))?;
                                // A fixed rotation is chosen by whoever places it, which a biome cannot do
                                if mesh_structures[id].rotation == MeshRotation::Fixed {
                                    return Err(BevyError::error(format!(
                                        "Mesh structure {name} has a fixed rotation, so it can only be placed as part of a structure",
                                    )));
                                }
                                // Silently skipped if something is already in the way
                                world.place_mesh(&mut commands, &mesh_structures, id, origin.origin, 0);
                            }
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
            ChunkGenerationResult::Mesh { voxels, terrain } => {
                match chunk_meshes {
                    Some(handle) => {
                        let voxel_handle = &voxel_meshes.get(handle.voxels)?.0;
                        meshes.insert(voxel_handle, voxels)?;

                        let terrain_handle = &terrain_meshes.get(handle.terrain)?.0;
                        meshes.insert(terrain_handle, terrain)?;
                    }
                    None => {
                        let voxels = commands
                            .spawn((
                                VoxelMesh,
                                Name::new("Voxels mesh"),
                                Mesh3d(meshes.add(voxels)),
                                MeshMaterial3d(material.0.clone()),
                                #[cfg(since24)]
                                chunk_mesh_render_layers(),
                                ChildOf(entity),
                            ))
                            .id();
                        let terrain = commands
                            .spawn((
                                TerrainMesh,
                                Name::new("Terrain mesh"),
                                Mesh3d(meshes.add(terrain)),
                                MeshMaterial3d(material.0.clone()),
                                #[cfg(since24)]
                                chunk_mesh_render_layers(),
                                ChildOf(entity),
                            ))
                            .id();
                        commands.entity(entity).insert(ChunkMeshes { voxels, terrain });
                    }
                }

                let data = &mut world[chunk];
                #[cfg(until22)]
                {
                    assert!(data.generation_phase >= ChunkGenerationPhase::Mesh);
                    data.generation_phase = data.generation_phase.next();
                }
                // An edit may have sent the chunk back to the lighting phase while this mesh was built
                #[cfg(since23)]
                if data.generation_phase >= ChunkGenerationPhase::Mesh {
                    data.generation_phase = data.generation_phase.next();
                }
            }
            ChunkGenerationResult::Error(e) => panic!("Chunk {} generation failed: {e}", chunk.coord),
        }

        commands.entity(entity).remove::<ChunkGenerationTask>();
    }

    Ok(())
}

#[cfg(all(since13, until17))]
pub(super) fn start_chunk_generation_tasks(
    mut commands: Commands,
    world: Res<VoxelWorld>,
    #[cfg(until16)] config: Res<TerrainConfig>,
    #[cfg(since17)] config: Res<WorldConfig>,
    #[cfg(until14)] atlas: Res<VoxelAtlas>,
    #[cfg(since15)] atlas: Res<SharedVoxelAtlas>,
    chunks: Query<(Entity, &Chunk), (With<NeedsGenerationCheck>, Without<ChunkGenerationTask>)>,
) {
    let pool = AsyncComputeTaskPool::get();

    for (entity, chunk) in &chunks {
        let data = &world.get_chunk(chunk.coord).unwrap();

        let phase = data.generation_phase;
        commands.entity(entity).remove::<NeedsGenerationCheck>();

        if !world.neighbors_ready_for(
            chunk.coord,
            match phase {
                ChunkGenerationPhase::Done => ChunkGenerationPhase::Mesh,
                _ => phase,
            },
        ) {
            continue;
        }

        let task = match phase {
            #[cfg(until15)]
            ChunkGenerationPhase::Height => {
                let data = Arc::clone(data);
                let config = config.clone();
                info!("Generating height data for chunk {}", chunk.coord);
                pool.spawn(async move {
                    let mut generated = Box::new((*data).clone());
                    generate_chunk_height(&mut generated, &config);
                    ChunkGenerationResult::Data(generated)
                })
            }
            #[cfg(only16)]
            ChunkGenerationPhase::Height => {
                let data = Arc::clone(data);
                let config = config.clone();
                trace!("Generating {:?} for chunk {}", phase, chunk.coord);
                pool.spawn(async move {
                    let mut generated = Box::new((*data).clone());
                    match phase {
                        ChunkGenerationPhase::Height => generate_chunk_height(&mut generated, &config),
                        _ => unreachable!(),
                    }
                    ChunkGenerationResult::Data(phase, generated)
                })
            }
            #[cfg(since17)]
            ChunkGenerationPhase::Height | ChunkGenerationPhase::Ores | ChunkGenerationPhase::Caves => {
                let data = Arc::clone(data);
                let config = config.clone();
                let coord = chunk.coord;
                trace!("Generating {:?} for chunk {}", phase, chunk.coord);
                pool.spawn(async move {
                    let mut generated = Box::new((*data).clone());
                    let maps: Vec<Vec<f32>> = match phase {
                        ChunkGenerationPhase::Ores => config
                            .ores
                            .iter()
                            .enumerate()
                            .map(|(index, ore)| ore.noise_settings().area3(config.ore_seed(index), coord))
                            .collect(),
                        ChunkGenerationPhase::Caves => {
                            vec![config.caves.noise.area3(config.cave_seed(), coord)]
                        }
                        _ => Vec::new(),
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
            ChunkGenerationPhase::Mesh | ChunkGenerationPhase::Done => {
                if !world.neighbors_ready_for(chunk.coord, ChunkGenerationPhase::Mesh) {
                    continue;
                }

                let data = Arc::clone(data);
                let coord = chunk.coord;
                let neighbors = ChunkNeighbors::from(coord, &world.chunks);
                #[cfg(until14)]
                let atlas = atlas.0.clone();
                #[cfg(since15)]
                let atlas = Arc::clone(&atlas.0);
                trace!("Generating mesh for chunk {}", coord);
                pool.spawn(async move {
                    #[cfg(until14)]
                    let mesh = ChunkGenerationResult::Mesh(data.build_mesh(&neighbors, &atlas));
                    #[cfg(since15)]
                    let mesh = ChunkGenerationResult::Mesh(data.build_mesh(&neighbors, coord, &atlas));
                    mesh
                })
            }
        };

        commands.entity(entity).insert(ChunkGenerationTask(task));
    }
}

#[cfg(since18)]
pub(super) fn start_chunk_generation_tasks(
    mut commands: Commands,
    world: Res<VoxelWorld>,
    config: Res<WorldConfig>,
    atlas: Res<SharedVoxelAtlas>,
    mut noise_backend: ResMut<crate::GpuBackend>,
    chunks: Query<(Entity, &Chunk), (With<NeedsGenerationCheck>, Without<ChunkGenerationTask>)>,
) {
    let pool = AsyncComputeTaskPool::get();

    for (entity, chunk) in &chunks {
        let data = &world.chunks[&chunk.coord];

        let phase = data.generation_phase;

        if !world.neighbors_ready_for(
            chunk.coord,
            match phase {
                ChunkGenerationPhase::Done => ChunkGenerationPhase::Mesh,
                _ => phase,
            },
        ) {
            commands.entity(entity).remove::<NeedsGenerationCheck>();
            continue;
        }

        commands.entity(entity).remove::<NeedsGenerationCheck>();

        let task = match phase {
            ChunkGenerationPhase::Height | ChunkGenerationPhase::Ores | ChunkGenerationPhase::Caves => {
                let data = Arc::clone(data);
                let config = config.clone();
                let noise_tasks: Vec<_> = match phase {
                    ChunkGenerationPhase::Ores => config
                        .ores
                        .iter()
                        .enumerate()
                        .map(|(index, ore)| {
                            noise_backend.area3(ore.noise_settings(), config.ore_seed(index), chunk.coord)
                        })
                        .collect(),
                    ChunkGenerationPhase::Caves => {
                        vec![noise_backend.area3(config.caves.noise, config.cave_seed(), chunk.coord)]
                    }
                    _ => Vec::new(),
                };
                trace!("Generating {:?} for chunk {}", phase, chunk.coord);
                pool.spawn(async move {
                    let mut generated = Box::new((*data).clone());
                    let mut maps = Vec::with_capacity(noise_tasks.len());
                    for task in noise_tasks {
                        match task.result().await {
                            Ok(values) => maps.push(values),
                            Err(error) => return ChunkGenerationResult::Error(error),
                        }
                    }
                    match phase {
                        ChunkGenerationPhase::Height => generate_chunk_height(&mut generated, &config),
                        ChunkGenerationPhase::Ores => generate_ores(&mut generated, &config, &maps),
                        ChunkGenerationPhase::Caves => generate_caves(&mut generated, &config, &maps[0]),
                        _ => unreachable!(),
                    }
                    ChunkGenerationResult::Data(phase, generated)
                })
            }
            ChunkGenerationPhase::Structures => {
                let coord = chunk.coord;
                let config = config.clone();

                trace!("Generating structures for chunk {}", coord);

                pool.spawn(async move { ChunkGenerationResult::Structures(generate_structures(coord, &config)) })
            }
            #[cfg(since23)]
            ChunkGenerationPhase::Lighting => {
                let coord = chunk.coord;
                let neighbors = ChunkNeighbors::from(chunk.coord, &world.chunks);
                let data = Arc::clone(data);

                trace!("Propagating lighting {}", coord);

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
                let atlas = Arc::clone(&atlas.0);
                let coord = chunk.coord;
                trace!("Generating mesh for chunk {}", coord);

                #[cfg(until18)]
                let task =
                    pool.spawn(async move { ChunkGenerationResult::Mesh(data.build_mesh(&neighbors, coord, &atlas)) });
                #[cfg(since19)]
                let task = pool.spawn(async move {
                    ChunkGenerationResult::Mesh {
                        voxels: data.build_mesh(&neighbors, coord, &atlas),
                        terrain: data.build_terrain_mesh(&neighbors, &atlas),
                    }
                });
                task
            }
        };

        commands.entity(entity).insert(ChunkGenerationTask(task));
    }
}

#[cfg(all(test, since24))]
mod tests {
    use super::*;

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
