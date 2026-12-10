//! TODO: using chunks makes no sense here.
//! We just need a little space to build the structure.
//! The size of a structure is bounded by the VoxelType:
//! Occupied voxels point to their origin, with 4 bits for each axis,
//! as i32, so the maximum distance from the origin is 7 in each direction.
//!
//! The structure editor works for chapter 22 and later. It relies on the automatically
//! generated features (e.g., `until14`, `only17`, `since20`) of whichever chapter is the
//! main binary in Cargo.toml.

#![allow(unused)]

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

mod biome;
mod chunk;
mod chunk_neighbors;
mod coords;
mod gamemode;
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
mod save_dir;
mod scene;
mod screenshot;
mod settings;
#[cfg(since23)]
mod sky;
mod structure;
mod voxel_atlas;
mod voxel_world;

use crate::{
    biome::*,
    chunk::*,
    chunk_neighbors::*,
    coords::*,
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
    save_dir::*,
    scene::*,
    screenshot::*,
    settings::*,
    structure::*,
    voxel::*,
    voxel_atlas::*,
    voxel_world::*,
};
#[cfg(since23)]
use crate::{
    light::*,
    sky::*,
};

use std::{
    fs,
    io,
    path::{Path, PathBuf},
};

use bevy::{
    prelude::*,
    window::{CursorGrabMode, CursorOptions, PrimaryWindow},
};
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
    /// A compact representation of a voxel type.
    ///
    /// A voxel can represent air, a block type, or a terrain type. These categories
    /// are encoded into a single `u16` to keep voxel storage memory-efficient.
    ///
    /// The 16 bits are divided into two fields:
    ///
    /// - The upper 3 bits identify the voxel category.
    /// - The lower 13 bits identify the specific type within that category.
    ///
    /// This allows for up to 8 categories, each with up to 8192 distinct types.
    ///
    /// The category discriminants are:
    ///
    /// | Category | Bits  |
    /// |----------|-------|
    /// | Air      | `000` |
    /// | Block    | `001` |
    /// | Terrain  | `010` |
    /// | Occupied | `011` |
    ///
    /// The individual block and terrain types are defined as separate enums.
    /// Their discriminants are stored in the lower 13 bits, allowing them to
    /// retain the type safety and readability of enums without requiring
    /// a larger representation for every voxel.
    ///
    /// A regular enum containing these categories would require the compiler
    /// to represent both the category discriminant and its associated payload.
    /// By encoding both explicitly, we guarantee that each `VoxelType` occupies
    /// exactly two bytes.
    ///
    /// Most operations can work directly on the packed representation using
    /// bit masks, avoiding the need to unpack the value. The `unpack` method is
    /// provided for cases where the actual `BlockType` or `TerrainType` is needed.
    ///
    /// An occupied voxel is part of a mesh structure, such as a tree. It is invisible,
    /// but solid, and its payload points to the origin of that structure.
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    #[derive(wincode::SchemaWrite, wincode::SchemaRead)]
    #[derive(serde::Serialize, serde::Deserialize)]
    #[repr(transparent)]
    pub struct VoxelType(u16);

    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    #[derive(serde::Serialize, serde::Deserialize)]
    #[serde(rename_all = "lowercase")]
    pub enum VoxelTypeItem {
        Air,
        Block(BlockType),
        Terrain(TerrainType),
        Occupied(crate::OriginOffset),
    }

    impl Into<VoxelType> for VoxelTypeItem {
        fn into(self) -> VoxelType {
            match self {
                Self::Air => VoxelType::AIR,
                Self::Block(block) => VoxelType::from_block(block),
                Self::Terrain(terrain) => VoxelType::from_terrain(terrain),
                Self::Occupied(offset) => VoxelType::occupied(offset),
            }
        }
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    #[derive(wincode::SchemaWrite, wincode::SchemaRead)]
    #[derive(serde::Serialize, serde::Deserialize)]
    #[serde(rename_all = "lowercase")]
    #[repr(u16)]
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

    impl BlockType {
        pub const ALL: [Self; 10] = [
            Self::Log,
            Self::Leaves,
            Self::BrickGrey,
            Self::BrickRed,
            Self::Cactus,
            Self::CottonBlue,
            Self::CottonGreen,
            Self::CottonRed,
            Self::CottonWhite,
            Self::Glass,
        ];
    }

    impl TryFrom<u16> for BlockType {
        type Error = String;

        fn try_from(value: u16) -> std::prelude::v1::Result<Self, Self::Error> {
            Ok(match value {
                0 => Self::Log,
                1 => Self::Leaves,
                2 => Self::BrickGrey,
                3 => Self::BrickRed,
                4 => Self::Cactus,
                5 => Self::CottonBlue,
                6 => Self::CottonGreen,
                7 => Self::CottonRed,
                8 => Self::CottonWhite,
                9 => Self::Glass,
                _ => return Err(format!("Invalid block type: {value}")),
            })
        }
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    #[derive(wincode::SchemaWrite, wincode::SchemaRead)]
    #[derive(serde::Serialize, serde::Deserialize)]
    #[serde(rename_all = "lowercase")]
    #[repr(u16)]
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

    impl TerrainType {
        pub const ALL: [Self; 10] = [
            Self::Grass,
            Self::Dirt,
            Self::Stone,
            Self::StoneCoal,
            Self::StoneIron,
            Self::StoneGold,
            Self::StoneDiamond,
            Self::Sand,
            Self::Snow,
            Self::Ice,
        ];
    }

    impl TryFrom<u16> for TerrainType {
        type Error = String;

        fn try_from(value: u16) -> std::prelude::v1::Result<Self, Self::Error> {
            Ok(match value {
                0 => Self::Grass,
                1 => Self::Dirt,
                2 => Self::Stone,
                3 => Self::StoneCoal,
                4 => Self::StoneIron,
                5 => Self::StoneGold,
                6 => Self::StoneDiamond,
                7 => Self::Sand,
                8 => Self::Snow,
                9 => Self::Ice,
                _ => return Err(format!("Invalid terrain type: {value}")),
            })
        }
    }

    #[allow(dead_code)]
    impl VoxelType {
        /// The lower 13 bits are the type, the upper 3 bits are the category.
        const TYPE_MASK: u16 = 0x1FFF;
        const CATEGORY_MASK: u16 = 0xE000;

        const DISCRIMINANT_AIR: u16 = 0b000 << 13;
        const DISCRIMINANT_BLOCK: u16 = 0b001 << 13;
        const DISCRIMINANT_TERRAIN: u16 = 0b010 << 13;
        const DISCRIMINANT_OCCUPIED: u16 = 0b011 << 13;

        pub const AIR: Self = Self(Self::DISCRIMINANT_AIR);

        pub const fn from_block(block: BlockType) -> Self {
            Self(Self::DISCRIMINANT_BLOCK | (block as u16))
        }

        pub const fn from_terrain(terrain: TerrainType) -> Self {
            Self(Self::DISCRIMINANT_TERRAIN | (terrain as u16))
        }

        pub const fn occupied(offset: crate::OriginOffset) -> Self {
            Self(Self::DISCRIMINANT_OCCUPIED | offset.to_bits())
        }

        pub const fn is_transparent(self) -> bool {
            self.is_air() || self.is_occupied()
        }

        pub const fn is_solid(self) -> bool {
            !self.is_air()
        }

        pub const fn is_air(self) -> bool {
            (self.0 & Self::CATEGORY_MASK) == Self::DISCRIMINANT_AIR
        }

        pub const fn is_block(self) -> bool {
            (self.0 & Self::CATEGORY_MASK) == Self::DISCRIMINANT_BLOCK
        }

        pub const fn is_terrain(self) -> bool {
            (self.0 & Self::CATEGORY_MASK) == Self::DISCRIMINANT_TERRAIN
        }

        pub const fn is_occupied(self) -> bool {
            (self.0 & Self::CATEGORY_MASK) == Self::DISCRIMINANT_OCCUPIED
        }

        /// Where to find the origin of the mesh structure that occupies this voxel.
        pub const fn origin_offset(self) -> Option<crate::OriginOffset> {
            if self.is_occupied() {
                Some(crate::OriginOffset::from_bits(self.0 & Self::TYPE_MASK))
            } else {
                None
            }
        }

        pub const fn is_block_id(self, id: BlockType) -> bool {
            self.is_block() && (self.0 & Self::TYPE_MASK) == id as u16
        }

        pub const fn is_terrain_id(self, id: TerrainType) -> bool {
            self.is_terrain() && (self.0 & Self::TYPE_MASK) == id as u16
        }

        pub const fn block_id(self) -> Option<u16> {
            if self.is_block() {
                Some(self.0 & Self::TYPE_MASK)
            } else {
                None
            }
        }

        pub const fn terrain_id(self) -> Option<u16> {
            if self.is_terrain() {
                Some(self.0 & Self::TYPE_MASK)
            } else {
                None
            }
        }

        pub fn unpack(self) -> Result<VoxelTypeItem, String> {
            let discriminant = 0xE000 & self.0;
            let payload = 0x1FFF & self.0;
            Ok(match discriminant {
                Self::DISCRIMINANT_AIR => VoxelTypeItem::Air,
                Self::DISCRIMINANT_BLOCK => VoxelTypeItem::Block(BlockType::try_from(payload)?),
                Self::DISCRIMINANT_TERRAIN => VoxelTypeItem::Terrain(TerrainType::try_from(payload)?),
                Self::DISCRIMINANT_OCCUPIED => VoxelTypeItem::Occupied(crate::OriginOffset::from_bits(payload)),
                _ => return Err(format!("Invalid voxel discriminant: {discriminant:#X}")),
            })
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

/// Global world state, stored in `world.bin`.
#[derive(wincode::SchemaWrite, wincode::SchemaRead)]
struct WorldSave {
    player_position: [f32; 3],
    player_rotation: [f32; 4],
    camera_rotation: [f32; 4],
}

impl WorldSave {
    fn path() -> PathBuf {
        save_dir().join("world.bin")
    }

    fn save(&self) {
        let result = wincode::serialize(self)
            .map_err(|e| e.to_string())
            .and_then(|bytes| write_atomic(&Self::path(), &bytes).map_err(|e| e.to_string()));
        if let Err(error) = result {
            error!("Failed to save world: {error}");
        }
    }

    fn load() -> Option<Self> {
        let bytes = fs::read(Self::path()).ok()?;
        wincode::deserialize(&bytes)
            .inspect_err(|e| error!("Failed to decode world.bin: {e}"))
            .ok()
    }
}

/// Writes to a temporary file first, so a crash cannot leave a half-written save.
fn write_atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("tmp");
    fs::write(&tmp, bytes)?;
    fs::rename(tmp, path)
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
            SkyPlugin,
        ))
        .insert_resource(WorldConfig::load_or_create().unwrap_or_else(|e| panic!("Failed to load world config: {e}")))
        .insert_resource(Structures::load().unwrap_or_else(|e| panic!("Failed to load structures: {e}")))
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
            handle_structure_editor_actions,
        ))
        .run()
}

fn is_focused(cursor: Single<&CursorOptions, With<PrimaryWindow>>) -> bool {
    cursor.grab_mode == CursorGrabMode::Locked
}

fn game_view_captured(
    cursor: Single<&CursorOptions, With<PrimaryWindow>>,
    inventory: Res<CreativeInventoryState>,
) -> bool {
    is_focused(cursor) && !inventory.open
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
                .add_filter("Structure", &["json"])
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
            .add_filter("Structure", &["json"])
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

fn save_structure(
    world: &VoxelWorld,
    air: &std::collections::HashSet<WorldCoord>,
    structures: &MeshStructures,
    path: &Path,
) -> Result<(usize, usize), String> {
    let mut voxels = Vec::new();
    for (chunk_coord, chunk) in &world.chunks {
        for (local, voxel) in chunk.iter() {
            // Occupied voxels are saved as part of their mesh structure
            if voxel.is_air() || voxel.is_occupied() {
                continue;
            }

            for pos in air {
                if world.get_voxel(*pos).is_some_and(|voxel| voxel.is_air()) {
                    voxels.push(StructureVoxel {
                        pos: *pos,
                        voxel: VoxelTypeItem::Air,
                        direction: None,
                        probability: None,
                    });
                }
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
    let json = serde_json::to_string_pretty(&Structure { voxels, meshes })
        .map_err(|error| format!("Failed to encode structure: {error}"))?;
    let mut bytes = json.into_bytes();
    bytes.push(b'\n');
    write_atomic(path, &bytes).map_err(|error| format!("{}: {error}", path.display()))?;
    Ok(count)
}

fn load_structure(path: &Path) -> Result<Structure, String> {
    let json = fs::read_to_string(path)
        .map_err(|error| format!("{}: {error}", path.display()))?;
    serde_json::from_str(&json)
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

} // since22!
