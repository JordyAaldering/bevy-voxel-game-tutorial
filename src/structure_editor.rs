//! TODO: using chunks makes no sense here.
//! We just need a little space to build the structure.
//! The footprint of a *mesh structure* is bounded by `OriginOffset`: occupied voxels
//! point to their origin with 4 bits per axis, so an offset is from -8 to 7.
//! A voxel structure may reach at most one chunk from its origin.
//!
//! The structure editor works for chapter 22 and later. It relies on the cfg flags
//! from `build.rs` (e.g., `until14`, `only17`, `since20`) of whichever chapter is the
//! main binary in Cargo.toml.

// The types of `wgpu` are nested deeper than the default limit of 128 (used in `noise/gpu.rs`).
#![recursion_limit = "256"]

/// Earlier chapters lack what the editor needs, but they should still build.
#[cfg(until21)]
fn main() {
    eprintln!("The structure editor requires chapter 22 or later");
}

/// Applies `#[cfg(since22)]` to every item inside it.
macro_rules! since22 {
    ($($item:item)*) => { $(#[cfg(since22)] $item)* };
}

since22! {

// The editor doesn't use everything in the shared modules. An `allow` below only hides what this binary leaves out:
// the main binary compiles the same modules without it, so real dead code still gives a warning there.
mod biome;
#[allow(dead_code, reason = "used by the debug gizmos and telemetry")]
mod chunk;
mod chunk_neighbors;
mod coords;
mod game_state;
mod gamemode;
#[allow(dead_code, reason = "the game can be embedded in the docked editor")]
mod game_view;
mod inventory;
#[cfg(since23)]
mod light;
mod marching;
mod mesh_structure;
mod meshdata;
mod noise;
mod ore;
mod physics;
mod player;
mod raycast;
mod run_conditions;
#[allow(dead_code, unused_imports, reason = "the editor calls `init_save_dir` itself and does not save its world")]
mod save;
mod save_dir;
mod scene;
mod screenshot;
mod settings;
#[cfg(since23)]
#[allow(dead_code, reason = "used by the sun shadows (chapter 24)")]
mod sky;
mod structure;
mod voxel_atlas;
mod voxel_type;
#[allow(unused_imports, reason = "used by the debug gizmos")]
mod voxel_world;
mod world_gen;

use crate::{
    biome::*,
    chunk::*,
    chunk_neighbors::*,
    coords::*,
    game_state::*,
    gamemode::*,
    game_view::*,
    inventory::*,
    mesh_structure::*,
    meshdata::*,
    noise::*,
    ore::*,
    physics::*,
    player::*,
    raycast::*,
    run_conditions::*,
    save::*,
    save_dir::*,
    scene::*,
    screenshot::*,
    settings::*,
    structure::*,
    voxel::*,
    voxel_atlas::*,
    voxel_type::*,
    voxel_world::*,
    world_gen::*,
};
#[cfg(since23)]
use crate::{
    light::*,
    sky::*,
};

use std::{
    fs,
    path::{Path, PathBuf},
};

use bevy::prelude::*;
use bevy_inspector_egui::bevy_egui::{
    EguiContexts, EguiPlugin, EguiPrimaryContextPass,
};
use bevy_inspector_egui::egui;

// Lighting requires chunks to be 32 voxels wide
pub const CHUNK_WIDTH: usize = 32;
pub const CHUNK_HEIGHT: usize = 32;

/// Where a fresh editor world is saved when no save directory is passed on the command line (the old one is deleted).
const DEFAULT_SAVE_DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/savedata/structure_editor");
const STRUCTURE_DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/assets/structures");

mod voxel {
    use crate::voxel_ids;

    // The position in the list is the id in saved chunks, so add new types at the end.
    // Every type also needs an entry in `assets/voxels/voxels.toml`.
    voxel_ids! {
        /// Voxels drawn as cubes.
        pub enum BlockType {
            Log,
            Leaves,
            BrickGrey,
            BrickRed,
            Cactus,
            CottonBlue,
            CottonGreen,
            CottonRed,
            CottonWhite,
            Glass,
        }

        /// Voxels drawn as smooth terrain, with marching cubes.
        pub enum TerrainType {
            Grass,
            Dirt,
            Stone,
            StoneCoal,
            StoneIron,
            StoneGold,
            StoneDiamond,
            Sand,
            Snow,
            Ice,
        }
    }
}

#[cfg(since23)]
impl BlockType {
    pub fn light_level(self) -> Option<LightLevel> {
        let b = match self {
            Self::CottonBlue => 17,
            Self::CottonGreen => 13,
            Self::CottonRed => 9,
            Self::CottonWhite => 3,
            _ => return None,
        };
        Some(b)
    }
}

#[derive(Resource, Default)]
struct StructureEditorState {
    path: Option<PathBuf>,
    status: String,
    action: Option<StructureEditorAction>,
}

#[derive(Clone, Copy)]
enum StructureEditorAction {
    New,
    Load,
    Save,
}

fn main() -> AppExit {
    init_save_dir(DEFAULT_SAVE_DIR);

    App::new()
        .add_plugins((
            DefaultPlugins
                .set(ImagePlugin::default_nearest()),
            ScreenshotPlugin::default(),
            SettingsPlugin::default(),
            GameModePlugin::spectator(),
            EguiPlugin::default(),
            PlayerPlugin::default(),
            PhysicsPlugin::default(),
            VoxelWorldPlugin::empty_world(),
            GpuPlugin::default(),
            CreativeInventoryPlugin,
            HotbarPlugin,
            MeshStructurePlugin,
            #[cfg(since23)]
            LightPlugin,
            #[cfg(since23)]
            SkyPlugin,
            WorldGenPlugin,
        ))
        // There is no terrain to wait for
        .insert_state(GameState::Playing)
        .insert_resource(CreativeInventorySettings { show_air: true })
        .insert_resource(Hotbar::default())
        .insert_resource(ExplicitAirBlocks::enabled())
        .init_resource::<StructureEditorState>()
        .add_systems(Startup, (
            global_illumination.spawn(),
        ))
        .add_systems(PostStartup, (
            initialize_structure_editor,
        ))
        .add_systems(EguiPrimaryContextPass, structure_editor_menu)
        .add_systems(Update, (
            draw_origin,
            draw_explicit_air,
            // A click in the same frame still edits the old structure, not the one that replaces it
            handle_structure_editor_actions.after(ChunkSystems::Edit),
        ))
        .run()
}

fn draw_origin(mut gizmos: Gizmos) {
    let origin = Vec3::ZERO;
    let size = 0.5;

    // Three axes through the structure origin.
    gizmos.line(
        origin - Vec3::X * size,
        origin + Vec3::X * size,
        Color::srgb(1.0, 0.0, 0.0),
    );

    gizmos.line(
        origin - Vec3::Y * size,
        origin + Vec3::Y * size,
        Color::srgb(0.0, 1.0, 0.0),
    );

    gizmos.line(
        origin - Vec3::Z * size,
        origin + Vec3::Z * size,
        Color::srgb(0.0, 0.0, 1.0),
    );

    gizmos.cube(
        Transform::from_translation(origin)
            .with_scale(Vec3::splat(0.15)),
        Color::WHITE,
    );
}

fn draw_explicit_air(
    mut gizmos: Gizmos,
    air: Res<ExplicitAirBlocks>,
) {
    for coord in &air.coords {
        gizmos.cube(
            Transform::from_translation(coord.position() + Vec3::splat(0.5))
                .with_scale(Vec3::splat(0.98)),
            Color::srgba(0.25, 0.75, 1.0, 0.75),
        );
    }
}

fn initialize_structure_editor(
    mut commands: Commands,
    mut world: ResMut<VoxelWorld>,
    mut player: Single<&mut Transform, With<Player>>,
    mut camera: Single<&mut Transform, (With<PlayerCamera>, Without<Player>)>,
) {
    player.translation = vec3(4.0, 4.0, 4.0);
    player.rotation = Quat::from_rotation_y(std::f32::consts::FRAC_PI_4);
    camera.rotation = Quat::from_rotation_x(-0.6);

    world.set_voxel(
        &mut commands,
        WorldCoord::ZERO,
        VoxelType::from_block(BlockType::Log),
    );
}

fn handle_structure_editor_actions(
    mut commands: Commands,
    keyboard: Res<ButtonInput<KeyCode>>,
    mut world: ResMut<VoxelWorld>,
    material: Res<ChunkMaterial>,
    structures: Res<MeshStructures>,
    mut state: ResMut<StructureEditorState>,
    mut air: ResMut<ExplicitAirBlocks>,
) {
    let action = if keyboard.just_pressed(KeyCode::F4) {
        Some(StructureEditorAction::New)
    } else if keyboard.just_pressed(KeyCode::F3) {
        Some(StructureEditorAction::Load)
    } else if keyboard.just_pressed(KeyCode::F2) {
        Some(StructureEditorAction::Save)
    } else {
        state.action.take()
    };
    let Some(action) = action else {
        return;
    };

    if matches!(action, StructureEditorAction::New) {
        let empty = Structure { voxels: vec![], meshes: vec![] };
        match replace_structure(&mut commands, &mut world, &material, &structures, &empty)
            .and_then(|_| {
                world.set_voxel(
                    &mut commands,
                    WorldCoord::ZERO,
                    VoxelType::from_block(BlockType::Log),
                );
                Ok(())
            })
        {
            Ok(()) => {
                state.path = None;
                air.coords.clear();
                state.status = "New structure".into();
            }
            Err(error) => state.status = format!("Failed to create structure: {error}"),
        }
    }

    if matches!(action, StructureEditorAction::Save) {
        let path = state.path.clone().or_else(|| {
            rfd::FileDialog::new()
                .set_directory(STRUCTURE_DIR)
                .add_filter("Structure", &["toml"])
                .save_file()
        });

        if let Some(path) = path {
            match save_structure(&world, &air.coords, &structures, &path) {
                Ok((voxel_count, mesh_count)) => {
                    state.status = format!(
                        "Saved {voxel_count} voxels and {mesh_count} meshes to {}",
                        path.display(),
                    );
                    state.path = Some(path);
                }
                Err(error) => state.status = format!("Failed to save structure: {error}"),
            }
        }
    }

    if matches!(action, StructureEditorAction::Load) {
        let Some(path) = rfd::FileDialog::new()
            .set_directory(STRUCTURE_DIR)
            .add_filter("Structure", &["toml"])
            .pick_file()
        else {
            return;
        };

        match load_structure(&path) {
            Ok(structure) => match replace_structure(
                &mut commands,
                &mut world,
                &material,
                &structures,
                &structure,
            ) {
                Ok(voxel_count) => {
                    air.coords = structure.voxels
                        .into_iter()
                        .filter(|voxel| matches!(voxel.voxel, VoxelTypeItem::Air))
                        .map(|voxel| voxel.pos)
                        .collect();
                    state.status = format!(
                        "Loaded {voxel_count} voxels from {}",
                        path.display(),
                    );
                    state.path = Some(path);
                }
                Err(error) => state.status = format!("Failed to load structure: {error}"),
            },
            Err(error) => state.status = format!("Failed to load structure: {error}"),
        }
    }
}

fn structure_editor_menu(
    mut contexts: EguiContexts,
    mut state: ResMut<StructureEditorState>,
) -> Result {
    let ctx = contexts.ctx_mut()?;
    let mut root = egui::Ui::new(
        ctx.clone(),
        "structure_editor".into(),
        egui::UiBuilder::new()
            .layer_id(egui::LayerId::background())
            .max_rect(ctx.viewport_rect()),
    );

    egui::Panel::top("structure_editor_menu").show(&mut root, |ui| {
        ui.horizontal(|ui| {
            if ui.button("New  F4").clicked() {
                state.action = Some(StructureEditorAction::New);
            }
            if ui.button("Load  F3").clicked() {
                state.action = Some(StructureEditorAction::Load);
            }
            if ui.button("Save  F2").clicked() {
                state.action = Some(StructureEditorAction::Save);
            }

            if !state.status.is_empty() {
                ui.separator();
                ui.label(&state.status);
            }
        });
    });

    Ok(())
}

/// Writes the structure in `world` to `path`, and returns the number of voxels and meshes.
///
/// Every position is written once: solid voxels come from the chunks, and explicit air from `air`, because it is
/// ordinary air in the world. Explicit air inside a mesh structure is skipped, because the mesh occupies that position.
/// Both lists are sorted by position, so saving an unchanged structure gives the same file.
fn save_structure(
    world: &VoxelWorld,
    air: &std::collections::HashSet<WorldCoord>,
    structures: &MeshStructures,
    path: &Path,
) -> Result<(usize, usize), String> {
    let mut voxels: Vec<_> = air.iter()
        .filter(|&&pos| world.get_voxel(pos).is_some_and(|voxel| voxel.is_air()))
        .map(|&pos| StructureVoxel {
            pos,
            voxel: VoxelTypeItem::Air,
            direction: None,
            probability: None,
        })
        .collect();

    for (chunk_coord, chunk) in &world.chunks {
        for (local, voxel) in chunk.iter() {
            // Occupied voxels are saved as part of their mesh structure
            if voxel.is_air() || voxel.is_occupied() {
                continue;
            }

            voxels.push(StructureVoxel {
                pos: WorldCoord::from(*chunk_coord, local),
                voxel: voxel
                    .unpack()
                    .map_err(|error| format!("Invalid voxel in world: {error}"))?,
                direction: None,
                probability: None,
            });
        }
    }

    voxels.sort_by_key(|voxel| <[i32; 3]>::from(voxel.pos));

    // The variant and a random rotation depend on where the structure is placed, so they are not saved
    let mut meshes: Vec<_> = world.chunks.values()
        .flat_map(|chunk| &chunk.meshes)
        .map(|instance| {
            let fixed = structures.id(&instance.mesh)
                .is_some_and(|id| structures[id].rotation == MeshRotation::Fixed);
            StructureMesh {
                pos: instance.origin,
                mesh: instance.mesh.clone(),
                quarter_turns: fixed.then_some(instance.quarter_turns),
            }
        })
        .collect();
    meshes.sort_by_key(|mesh| <[i32; 3]>::from(mesh.pos));

    let count = (voxels.len(), meshes.len());
    let toml = toml::to_string_pretty(&Structure { voxels, meshes })
        .map_err(|error| format!("Failed to encode structure: {error}"))?;
    let mut bytes = toml.into_bytes();
    if !bytes.ends_with(b"\n") {
        bytes.extend_from_slice(b"\n");
    }

    write_atomic(path, &bytes).map_err(|error| format!("{}: {error}", path.display()))?;
    Ok(count)
}

fn load_structure(path: &Path) -> Result<Structure, String> {
    let toml = fs::read_to_string(path)
        .map_err(|error| format!("{}: {error}", path.display()))?;
    toml::from_str(&toml)
        .map_err(|error| format!("{}: {error}", path.display()))
}

fn replace_structure(
    commands: &mut Commands,
    world: &mut VoxelWorld,
    material: &ChunkMaterial,
    structures: &MeshStructures,
    structure: &Structure,
) -> Result<usize, String> {
    let positions: Vec<_> = structure.voxels.iter().map(|voxel| voxel.pos)
        .chain(structure.meshes.iter().map(|mesh| mesh.pos))
        .collect();

    for &pos in &positions {
        if !pos.in_bounds() {
            return Err(format!(
                "Voxel {} is outside the supported vertical range 0..{}",
                pos,
                CHUNK_HEIGHT - 1,
            ));
        }
    }

    for &pos in &positions {
        let chunk = pos.chunk_coord();
        for dz in -1..=1 {
            for dx in -1..=1 {
                let coord = ChunkCoord::new(chunk.x + dx, chunk.z + dz);
                if let Some(entity) = world.spawn_empty_chunk(commands, coord) {
                    commands.entity(entity).insert(MeshMaterial3d(material.0.clone()));
                }
            }
        }
    }

    let origins: Vec<_> = world.chunks.values()
        .flat_map(|chunk| &chunk.meshes)
        .map(|instance| instance.origin)
        .collect();
    for origin in origins {
        world.remove_mesh(commands, structures, origin);
    }

    for chunk_coord in world.chunks.keys().copied().collect::<Vec<_>>() {
        let Some(chunk) = world.get_chunk(chunk_coord) else {
            continue;
        };
        let solid_coords: Vec<_> = chunk.iter()
            .filter(|(_, voxel)| !voxel.is_air())
            .map(|(local, _)| WorldCoord::from(chunk_coord, local))
            .collect();
        for coord in solid_coords {
            world.set_voxel(commands, coord, VoxelType::AIR);
        }
    }

    for voxel in &structure.voxels {
        world.set_voxel(commands, voxel.pos, voxel.voxel.into());
    }

    for mesh in &structure.meshes {
        let id = structures.id(&mesh.mesh)
            .ok_or_else(|| format!("Unknown mesh structure: {}", mesh.mesh))?;
        if !world.place_mesh(commands, structures, id, mesh.pos, mesh.quarter_turns.unwrap_or(0)) {
            return Err(format!("Mesh structure {} at {} overlaps with a voxel", mesh.mesh, mesh.pos));
        }
    }

    Ok(structure.voxels.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    use bevy::ecs::world::CommandQueue;

    /// Loads `structure` into an empty world, saves that with its explicit air, and loads the file.
    fn load_and_save(structure: &Structure) -> Structure {
        let dir = TestSaveDir::new();
        let path = dir.path().join("structure.toml");
        let structures = MeshStructures::load().unwrap();
        let mut ecs = World::new();
        let mut world = VoxelWorld::from_world(&mut ecs);
        let mut queue = CommandQueue::default();
        let mut commands = Commands::new(&mut queue, &ecs);

        let material = ChunkMaterial(Handle::default());
        replace_structure(&mut commands, &mut world, &material, &structures, structure).unwrap();
        let air = structure.voxels.iter()
            .filter(|voxel| matches!(voxel.voxel, VoxelTypeItem::Air))
            .map(|voxel| voxel.pos)
            .collect();
        let count = save_structure(&world, &air, &structures, &path).unwrap();
        let saved = load_structure(&path).unwrap();
        assert_eq!(count, (saved.voxels.len(), saved.meshes.len()));
        saved
    }

    fn structure(voxels: &[(WorldCoord, VoxelTypeItem)]) -> Structure {
        let voxels = voxels.iter()
            .map(|&(pos, voxel)| StructureVoxel { pos, voxel, direction: None, probability: None })
            .collect();
        Structure { voxels, meshes: vec![] }
    }

    fn toml(structure: &Structure) -> String {
        toml::to_string_pretty(structure).unwrap()
    }

    #[test]
    fn saving_writes_every_voxel_and_explicit_air_once() {
        let log = VoxelTypeItem::Block(BlockType::Log);
        // Sorted by position, and in more than one chunk
        let house = structure(&[
            (WorldCoord::new(-1, 0, 0), log),
            (WorldCoord::new(-1, 1, 0), VoxelTypeItem::Air),
            (WorldCoord::ZERO, log),
            (WorldCoord::new(0, 1, 0), VoxelTypeItem::Air),
            (WorldCoord::new(0, 2, 0), log),
        ]);
        assert_eq!(toml(&load_and_save(&house)), toml(&house));
    }

    #[test]
    fn explicit_air_is_saved_without_solid_voxels() {
        let clearing = structure(&[(WorldCoord::ZERO, VoxelTypeItem::Air)]);
        assert_eq!(toml(&load_and_save(&clearing)), toml(&clearing));
    }

    /// The mesh occupies its voxels, so they are saved as the mesh only, without the explicit air that was there.
    #[test]
    fn explicit_air_inside_a_mesh_is_skipped() {
        let mesh = |pos| StructureMesh { pos, mesh: "oak".into(), quarter_turns: None };
        let mut tree = structure(&[
            (WorldCoord::new(0, 1, 0), VoxelTypeItem::Air),
            (WorldCoord::new(1, 0, 0), VoxelTypeItem::Air),
        ]);
        tree.meshes.push(mesh(WorldCoord::ZERO));

        let mut expected = structure(&[(WorldCoord::new(1, 0, 0), VoxelTypeItem::Air)]);
        expected.meshes.push(mesh(WorldCoord::ZERO));
        assert_eq!(toml(&load_and_save(&tree)), toml(&expected));

        // Without any voxels
        expected.voxels.clear();
        assert_eq!(toml(&load_and_save(&expected)), toml(&expected));
    }

    /// The house of the game has explicit air inside. It was saved by this editor, so it stays the same.
    #[test]
    fn saving_the_house_changes_nothing() {
        let house = load_structure(&Path::new(STRUCTURE_DIR).join("house.toml")).unwrap();
        assert_eq!(toml(&load_and_save(&house)), toml(&house));
    }
}

} // since22!
