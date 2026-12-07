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

#[cfg(all(since07, until14))]
pub const ATLAS_COLUMNS: u32 = 9;
#[cfg(all(since07, until14))]
pub const ATLAS_ROWS: u32 = 10;

#[cfg(since13)]
const SUBSURFACE_DEPTH: usize = 2;

#[cfg(since10)]
const CHUNK_LOAD_RADIUS: i32 = 7;
#[cfg(since10)]
pub const CHUNK_DESPAWN_PADDING: f32 = CHUNK_WIDTH as f32 * 0.5;

#[derive(Default)]
pub struct VoxelWorldPlugin {
    #[default(true)]
    generate_world: bool,
}

impl VoxelWorldPlugin {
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

#[derive(Default, Resource)]
pub struct VoxelWorld {
    pub chunks: HashMap<ChunkCoord, TChunkData>,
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

#[cfg(since19)]
const EMPTY_WORLD_CHUNK_RADIUS: i32 = 2;

#[cfg(since19)]
fn spawn_empty_world_chunks(mut commands: Commands, mut world: ResMut<VoxelWorld>, material: Res<ChunkMaterial>) {
    let radius = EMPTY_WORLD_CHUNK_RADIUS;
    for z in -radius..=radius {
        for x in -radius..=radius {
            let coord = ChunkCoord::new(x, z);
            if let Some(entity) = world.spawn_empty_chunk(&mut commands, coord) {
                commands.entity(entity).insert(MeshMaterial3d(material.0.clone()));
            }
        }
    }
}

#[cfg(since19)]
fn spawn_empty_chunks_around_player(
    mut commands: Commands,
    mut world: ResMut<VoxelWorld>,
    material: Res<ChunkMaterial>,
    player: Single<&Transform, With<Player>>,
) {
    let center = ChunkCoord::from_position(player.translation.x, player.translation.z);
    let radius = EMPTY_WORLD_CHUNK_RADIUS;
    let coords: Vec<_> = (-radius..=radius)
        .flat_map(|z| (-radius..=radius).map(move |x| ChunkCoord::new(center.x + x, center.z + z)))
        .collect();

    for coord in coords {
        if let Some(entity) = world.spawn_empty_chunk(&mut commands, coord) {
            commands.entity(entity).insert(MeshMaterial3d(material.0.clone()));
        }
    }
}

/// Marker component for a chunk that is currently being meshed on another thread.
#[cfg(since08)]
#[derive(Component)]
pub struct MeshTask(pub Task<Mesh>);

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
        app.add_systems(PreStartup, setup_chunk_material);

        #[cfg(only05)]
        app.add_systems(EguiPrimaryContextPass, chunk_debug_ui);

        #[cfg(since08)]
        app.add_systems(PostUpdate, (poll_mesh_tasks, remesh_chunks).chain());

        #[cfg(all(since10, until12))]
        app.add_systems(
            Update,
            (
                spawn_chunks_around_player,
                retire_distant_chunks,
                despawn_retired_chunks,
                poll_mesh_tasks,
                remesh_chunks,
            )
                .chain(),
        );

        #[cfg(since19)]
        {
            app.add_observer(on_chunk_data_changed);

            if self.generate_world {
                app.add_systems(
                    Update,
                    (
                        spawn_chunks_around_player,
                        retire_distant_chunks,
                        despawn_retired_chunks,
                        poll_chunk_generation_tasks,
                        start_chunk_generation_tasks,
                    )
                        .chain(),
                );
            } else {
                app.add_systems(Startup, spawn_empty_world_chunks).add_systems(
                    Update,
                    (spawn_empty_chunks_around_player, poll_chunk_generation_tasks, start_chunk_generation_tasks)
                        .chain(),
                );
            }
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
        self.get_chunk(chunk_pos)
            .filter(|chunk| chunk.generation_phase > ChunkGenerationPhase::Height)
            .map(|chunk| {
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
            self.notify_chunk(commands, chunk_pos + CompassQuadrant::West);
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

        // The edit can also change the light of every chunk that is close enough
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

#[cfg(until05)]
fn setup_chunk_material(mut commands: Commands, mut materials: ResMut<Assets<StandardMaterial>>) {
    let material = materials.add(Color::linear_rgb(0.2, 0.7, 0.3));

    commands.insert_resource(ChunkMaterial(material));
}

#[cfg(all(since06, until14))]
fn setup_chunk_material(
    mut commands: Commands,
    mut materials: ResMut<Assets<StandardMaterial>>,
    asset_server: Res<AssetServer>,
) {
    let texture = asset_server.load("spritesheet.png");

    let material = materials.add(StandardMaterial {
        base_color_texture: Some(texture),
        perceptual_roughness: 0.9,
        reflectance: 0.1,
        ..default()
    });

    commands.insert_resource(ChunkMaterial(material));

    #[cfg(since07)]
    commands.insert_resource(VoxelAtlas(TextureAtlasLayout::from_grid(
        UVec2::splat(ATLAS_COLUMNS * ATLAS_ROWS),
        ATLAS_COLUMNS,
        ATLAS_ROWS,
        None,
        None,
    )));
}

#[cfg(all(since15, until19))]
fn setup_chunk_material(
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let (atlas, image) = build_voxel_atlas(&mut images).unwrap_or_else(|e| panic!("Failed to build voxel atlas: {e}"));
    let texture = images.add(image);
    commands.insert_resource(SharedVoxelAtlas(Arc::new(atlas)));

    let material = materials.add(StandardMaterial {
        base_color_texture: Some(texture),
        perceptual_roughness: 0.9,
        reflectance: 0.1,
        ..default()
    });

    commands.insert_resource(ChunkMaterial(material));
}

#[cfg(since20)]
fn setup_chunk_material(
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<ChunkMaterialAsset>>,
    mut atlas_layouts: ResMut<Assets<TextureAtlasLayout>>,
) {
    let (atlas, image) = build_voxel_atlas(&mut images).unwrap_or_else(|e| panic!("Failed to build voxel atlas: {e}"));

    let texture = images.add(image);
    let layout = atlas_layouts.add(atlas.layout().clone());

    commands.insert_resource(SharedVoxelAtlas(Arc::new(atlas)));
    commands.insert_resource(VoxelAtlasAssets {
        image: texture.clone(),
        layout,
    });

    let base = StandardMaterial {
        base_color_texture: Some(texture),
        perceptual_roughness: 0.9,
        reflectance: 0.1,
        ..default()
    };
    #[cfg(until22)]
    let material = materials.add(base);
    #[cfg(since23)]
    let material = materials.add(ChunkLightMaterial {
        base,
        extension: ChunkLightExtension::default(),
    });

    commands.insert_resource(ChunkMaterial(material));
}

/// Starts building the mesh of every chunk marked with [`NeedsRemesh`] on a background thread.
/// A chunk that is still being meshed stays marked, and is meshed again once that task is done.
#[cfg(since08)]
fn remesh_chunks(
    mut commands: Commands,
    world: Res<VoxelWorld>,
    #[cfg(until14)] atlas: Res<VoxelAtlas>,
    #[cfg(since15)] atlas: Res<SharedVoxelAtlas>,
    chunks: Query<(Entity, &Chunk), (With<NeedsRemesh>, Without<MeshTask>)>,
) {
    let pool = AsyncComputeTaskPool::get();

    for (entity, chunk) in &chunks {
        let Some(data) = world.get_chunk(chunk.coord) else {
            continue;
        };

        // The task cannot borrow the world, so it gets shared handles to the data it needs
        let data = Arc::clone(data);
        let coord = chunk.coord;
        let neighbors = ChunkNeighbors::from(coord, &world.chunks);
        #[cfg(until14)]
        let atlas = atlas.0.clone();
        #[cfg(since15)]
        let atlas = Arc::clone(&atlas.0);
        let task = pool.spawn(async move {
            #[cfg(until14)]
            let mesh = data.build_mesh(&neighbors, &atlas);
            #[cfg(since15)]
            let mesh = data.build_mesh(&neighbors, coord, &atlas);
            mesh
        });

        commands.entity(entity).remove::<NeedsRemesh>().insert(MeshTask(task));
    }
}

/// Applies the meshes of finished [`MeshTask`]s.
#[cfg(since08)]
fn poll_mesh_tasks(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut tasks: Query<(Entity, &mut MeshTask, Option<&Mesh3d>)>,
) -> Result<(), BevyError> {
    for (entity, mut task, mesh3d) in &mut tasks {
        let Some(mesh) = block_on(future::poll_once(&mut task.0)) else {
            continue;
        };

        match mesh3d {
            Some(handle) => {
                // The chunk already has a mesh, so replace it
                meshes.insert(&handle.0, mesh)?;
            }
            None => {
                // The chunk does not have a mesh yet, so spawn one
                commands.entity(entity).insert(Mesh3d(meshes.add(mesh)));
            }
        }

        commands.entity(entity).remove::<MeshTask>();
    }

    Ok(())
}

#[cfg(since10)]
fn spawn_chunks_around_player(
    mut commands: Commands,
    mut world: ResMut<VoxelWorld>,
    material: Res<ChunkMaterial>,
    player: Single<&Transform, With<Player>>,
    #[cfg(until12)] config: Res<crate::TerrainConfig>,
) {
    let center = ChunkCoord::from_position(player.translation.x, player.translation.z);
    let player_position = player.translation.xz();
    let load_radius_chunks = chunk_load_radius();

    for dz in -load_radius_chunks..=load_radius_chunks {
        for dx in -load_radius_chunks..=load_radius_chunks {
            let coord = ChunkCoord::new(center.x + dx, center.z + dz);

            if !chunk_is_in_spawn_radius(coord, player_position) || world.is_loaded(coord) {
                continue;
            }

            #[cfg(until12)]
            let entity = world.spawn_chunk(&mut commands, coord, |chunk| crate::generate_chunk(chunk, &config));
            #[cfg(since13)]
            let entity = world.spawn_chunk(&mut commands, coord);
            commands.entity(entity).insert(MeshMaterial3d(material.0.clone()));
        }
    }
}

#[cfg(since10)]
fn retire_distant_chunks(
    mut commands: Commands,
    player: Single<&Transform, With<Player>>,
    chunks: Query<(Entity, &Chunk, Has<NeedsDespawn>)>,
) {
    let player_position = player.translation.xz();

    for (entity, chunk, retired) in &chunks {
        let in_range = chunk_is_in_despawn_radius(chunk.coord, player_position);

        if !in_range && !retired {
            commands.entity(entity).insert(NeedsDespawn);
        } else if in_range && retired {
            commands.entity(entity).remove::<NeedsDespawn>();
        }
    }
}

#[cfg(since10)]
pub fn chunk_load_radius() -> i32 {
    #[cfg(until12)]
    let generation_padding = 0;
    #[cfg(since13)]
    let generation_padding = ChunkGenerationPhase::total_padding();
    CHUNK_LOAD_RADIUS + generation_padding
}

#[cfg(since10)]
pub fn chunk_is_in_despawn_radius(coord: ChunkCoord, player_position: Vec2) -> bool {
    let half_chunk = CHUNK_WIDTH as f32 * 0.5;
    let center = coord.position().xz() + Vec2::splat(half_chunk);
    position_is_in_despawn_radius(center, player_position)
}

#[cfg(since10)]
pub fn chunk_is_in_spawn_radius(coord: ChunkCoord, player_position: Vec2) -> bool {
    let half_chunk = CHUNK_WIDTH as f32 * 0.5;
    let center = coord.position().xz() + Vec2::splat(half_chunk);
    position_is_in_spawn_radius(center, player_position)
}

#[cfg(since10)]
pub fn position_is_in_despawn_radius(position: Vec2, player_position: Vec2) -> bool {
    let radius = chunk_load_radius() as f32 * CHUNK_WIDTH as f32 + CHUNK_DESPAWN_PADDING;
    player_position.distance_squared(position) <= radius * radius
}

#[cfg(since10)]
pub fn position_is_in_spawn_radius(position: Vec2, player_position: Vec2) -> bool {
    const SQUARENESS: f32 = 0.5;

    let radius = chunk_load_radius() as f32 * CHUNK_WIDTH as f32;
    let offset = (player_position - position).abs() / radius;

    if SQUARENESS == 0.0 {
        offset.length_squared() <= 1.0
    } else if SQUARENESS == 1.0 {
        offset.max_element() <= 1.0
    } else {
        let exponent = 2.0 / (1.0 - SQUARENESS);
        (offset.x.powf(exponent) + offset.y.powf(exponent)).powf(1.0 / exponent) <= 1.0
    }
}

#[cfg(since10)]
fn despawn_retired_chunks(
    mut commands: Commands,
    mut world: ResMut<VoxelWorld>,
    retired_chunks: Query<(Entity, &Chunk), With<NeedsDespawn>>,
) {
    for (entity, chunk) in &retired_chunks {
        trace!("Despawning chunk {}", chunk.coord);
        // Keep the voxel data; only the entity goes away
        if let Some(data) = world.chunks.get_mut(&chunk.coord) {
            Arc::make_mut(data).clear_entity();

            #[cfg(since14)]
            data.save();
        }

        commands.entity(entity).despawn();
    }
}

#[cfg(all(since13, until16))]
fn generate_chunk_height(chunk: &mut ChunkData, config: &TerrainConfig) {
    let heights = config.height.area2(config.seed, chunk.coord.x, chunk.coord.z);
    for x in 0..CHUNK_WIDTH {
        for z in 0..CHUNK_WIDTH {
            let height = (heights[x + z * CHUNK_WIDTH] as i32 as usize).clamp(0, CHUNK_HEIGHT - 1);

            // Top layer is grass
            chunk[VoxelCoord::new(x, height, z)] = VoxelType::Grass;
            // Two layers of dirt
            for y in height.saturating_sub(SUBSURFACE_DEPTH)..height {
                chunk[VoxelCoord::new(x, y, z)] = VoxelType::Dirt;
            }
            // Below that is stone
            for y in 0..height.saturating_sub(SUBSURFACE_DEPTH) {
                chunk[VoxelCoord::new(x, y, z)] = VoxelType::Stone;
            }
        }
    }
}

#[cfg(all(since17, until18))]
fn generate_chunk_height(chunk: &mut ChunkData, config: &WorldConfig) {
    let columns = config.columns(chunk.coord);
    for x in 0..CHUNK_WIDTH {
        for z in 0..CHUNK_WIDTH {
            let column = &columns[x + z * CHUNK_WIDTH];
            let height = column.height;

            chunk[VoxelCoord::new(x, height, z)] = column.surface;
            for y in height.saturating_sub(SUBSURFACE_DEPTH)..height {
                chunk[VoxelCoord::new(x, y, z)] = column.subsurface;
            }
            // Below that is stone
            for y in 0..height.saturating_sub(SUBSURFACE_DEPTH) {
                chunk[VoxelCoord::new(x, y, z)] = VoxelType::Stone;
            }
        }
    }
}

#[cfg(since19)]
fn generate_chunk_height(chunk: &mut ChunkData, config: &WorldConfig) {
    let columns = config.columns(chunk.coord);
    for x in 0..CHUNK_WIDTH {
        for z in 0..CHUNK_WIDTH {
            let column = &columns[x + z * CHUNK_WIDTH];
            let height = column.height;

            let pos = VoxelCoord::new(x, height, z);
            chunk[pos] = VoxelType::from_terrain(column.surface);

            for y in height.saturating_sub(SUBSURFACE_DEPTH)..height {
                let pos = VoxelCoord::new(x, y, z);
                chunk[pos] = VoxelType::from_terrain(column.subsurface);
            }

            for y in 0..height.saturating_sub(SUBSURFACE_DEPTH) {
                let pos = VoxelCoord::new(x, y, z);
                chunk[pos] = VoxelType::from_terrain(TerrainType::Stone);
            }
        }
    }
}

/// Carves caves out of the terrain, which has to be done before structures are placed on top of it.
/// Only this chunk is read and written, the noise is a pure function of the world position.
#[cfg(since17)]
fn generate_caves(chunk: &mut ChunkData, config: &WorldConfig, noise: &[f32]) {
    let columns = config.columns(chunk.coord);
    for x in 0..CHUNK_WIDTH {
        for z in 0..CHUNK_WIDTH {
            let height = columns[x + z * CHUNK_WIDTH].height;
            // Caves may open up at the surface, only the bottom layer is kept
            for y in 1..=height {
                let pos = VoxelCoord::new(x, y, z);
                if noise[pos.index()] > config.caves.threshold {
                    #[cfg(until18)]
                    {
                        chunk[pos] = VoxelType::Air;
                    }
                    #[cfg(since19)]
                    {
                        chunk[pos] = VoxelType::AIR;
                    }
                }
            }
        }
    }
}

/// Replaces stone with ore. Only stone is replaced, so ores do not overwrite the surface.
#[cfg(all(since17, until18))]
fn generate_ores(chunk: &mut ChunkData, config: &WorldConfig, maps: &[Vec<f32>]) {
    for x in 0..CHUNK_WIDTH {
        for z in 0..CHUNK_WIDTH {
            for y in 0..CHUNK_HEIGHT {
                let coord = VoxelCoord::new(x, y, z);
                if chunk[coord] != VoxelType::Stone {
                    continue;
                }
                if let Some(ore) = config
                    .ores
                    .iter()
                    .zip(maps)
                    .find_map(|(ore, map)| ore.contains_noise(y as i32, map[coord.index()]).then_some(ore.voxel))
                {
                    chunk[coord] = ore;
                }
            }
        }
    }
}

/// Replaces stone with ore. Only stone is replaced, so ores do not overwrite the surface.
#[cfg(since19)]
fn generate_ores(chunk: &mut ChunkData, config: &WorldConfig, maps: &[Vec<f32>]) {
    for x in 0..CHUNK_WIDTH {
        for z in 0..CHUNK_WIDTH {
            for y in 0..CHUNK_HEIGHT {
                let coord = VoxelCoord::new(x, y, z);
                if !chunk[coord].is_terrain_id(TerrainType::Stone) {
                    continue;
                }

                if let Some(ore) = config
                    .ores
                    .iter()
                    .zip(maps)
                    .find_map(|(ore, map)| ore.contains_noise(y as i32, map[coord.index()]).then_some(ore.voxel))
                {
                    chunk[coord] = VoxelType::from_terrain(ore);
                }
            }
        }
    }
}

#[cfg(only16)]
fn generate_structures(coord: ChunkCoord, config: &TerrainConfig) -> Vec<WorldCoord> {
    /// Local (x, z) columns of each chunk that get a tree: one in the middle, and one in the corner
    /// whose leaves overflow into three neighbouring chunks.
    const TREE_COLUMNS: [(usize, usize); 2] = [(CHUNK_WIDTH / 2, CHUNK_WIDTH / 2), (CHUNK_WIDTH - 1, CHUNK_WIDTH - 1)];

    let heights = config.height.area2(config.seed, coord.x, coord.z);
    let mut origins = Vec::new();
    for (x, z) in TREE_COLUMNS {
        let world_x = coord.x * CHUNK_WIDTH as i32 + x as i32;
        let world_z = coord.z * CHUNK_WIDTH as i32 + z as i32;

        // Trees stand on top of the grass
        let height = (heights[x + z * CHUNK_WIDTH] as i32 as usize).clamp(0, CHUNK_HEIGHT - 1);
        let world_y = height as i32 + 1;
        origins.push(WorldCoord::new(world_x, world_y, world_z));
    }
    origins
}

#[cfg(all(since17, until20))]
type GeneratedStructures = Vec<WorldCoord>;
#[cfg(since21)]
type GeneratedStructures = Vec<PlacedStructure>;

#[cfg(since17)]
fn generate_structures(coord: ChunkCoord, config: &WorldConfig) -> GeneratedStructures {
    let columns = config.columns(coord);
    let mut origins = Vec::new();
    for z in 0..CHUNK_WIDTH {
        let world_z = coord.z * CHUNK_WIDTH as i32 + z as i32;

        for x in 0..CHUNK_WIDTH {
            let world_x = coord.x * CHUNK_WIDTH as i32 + x as i32;

            let column = &columns[x + z * CHUNK_WIDTH];
            #[cfg(until20)]
            if config.has_tree(column, world_x, world_z) {
                // Trees stand on top of the surface
                let world_y = column.height as i32 + 1;
                origins.push(WorldCoord::new(world_x, world_y, world_z));
            }
            #[cfg(since21)]
            origins.extend(config.placed_structures(column, world_x, world_z));
        }
    }
    origins
}

#[cfg(since13)]
fn on_chunk_data_changed(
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
fn poll_chunk_generation_tasks(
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
fn poll_chunk_generation_tasks(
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
                                ChildOf(entity),
                            ))
                            .id();
                        let terrain = commands
                            .spawn((
                                TerrainMesh,
                                Name::new("Terrain mesh"),
                                Mesh3d(meshes.add(terrain)),
                                MeshMaterial3d(material.0.clone()),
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
fn start_chunk_generation_tasks(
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
                            .map(|(index, ore)| ore.noise_settings().area3(config.ore_seed(index), coord.x, coord.z))
                            .collect(),
                        ChunkGenerationPhase::Caves => {
                            vec![config.caves.noise.area3(config.cave_seed(), coord.x, coord.z)]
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
fn start_chunk_generation_tasks(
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
