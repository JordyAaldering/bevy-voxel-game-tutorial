mod biome;
mod chunk;
mod chunk_neighbors;
mod coords;
mod debug_gizmos;
mod editor;
mod game_view;
mod gamemode;
mod inventory;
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
mod screenshot;
mod settings;
mod sky;
mod structure;
#[cfg(since24)]
mod sun_shadow;
mod telemetry;
mod voxel_atlas;
mod voxel_world;

use crate::{
    biome::*, chunk::*, chunk_neighbors::*, coords::*, debug_gizmos::*, editor::*, game_view::*, gamemode::*,
    inventory::*, light::*, mesh_structure::*, meshdata::*, noise::*, ore::*, physics::*, player::*, raycast::*,
    save_dir::*, screenshot::*, settings::*, sky::*, structure::*, telemetry::*, voxel::*, voxel_atlas::*,
    voxel_world::*,
};

#[cfg(since24)]
use crate::sun_shadow::*;

use std::{
    fs, io,
    path::{Path, PathBuf},
};

use bevy::{
    app::OnAppExitSystems,
    prelude::*,
    window::{CursorGrabMode, CursorOptions, PrimaryWindow},
};

pub const CHUNK_WIDTH: usize = 32;
pub const CHUNK_HEIGHT: usize = 64;

/// Where a fresh world is saved when no save directory is passed on the command line (the old one is deleted).
const DEFAULT_SAVE_DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/savedata/world");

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
    #[derive(
        Clone,
        Copy,
        Debug,
        PartialEq,
        Eq,
        Hash,
        wincode::SchemaWrite,
        wincode::SchemaRead,
        serde::Serialize,
        serde::Deserialize,
    )]
    #[repr(transparent)]
    pub struct VoxelType(u16);

    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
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

    #[derive(
        Clone,
        Copy,
        Debug,
        PartialEq,
        Eq,
        Hash,
        wincode::SchemaWrite,
        wincode::SchemaRead,
        serde::Serialize,
        serde::Deserialize,
    )]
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

    #[derive(
        Clone,
        Copy,
        Debug,
        PartialEq,
        Eq,
        Hash,
        wincode::SchemaWrite,
        wincode::SchemaRead,
        serde::Serialize,
        serde::Deserialize,
    )]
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
        wincode::deserialize(&bytes).inspect_err(|e| error!("Failed to decode world.bin: {e}")).ok()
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
            DefaultPlugins.set(ImagePlugin::default_nearest()),
            EditorPlugin,
            TelemetryPlugin,
            ScreenshotPlugin::default(),
            SettingsPlugin::default(),
            DebugGizmosPlugin::default(),
            GameModePlugin::default(),
            PlayerPlugin::default(),
            PhysicsPlugin::default(),
            VoxelWorldPlugin::default(),
            GpuPlugin::default(),
            CreativeInventoryPlugin,
            HotbarPlugin,
            (
                SkyPlugin,
                #[cfg(since24)]
                SunShadowPlugin {
                    shadow_distance: 64.0,
                    resolution: 1024,
                },
                MeshStructurePlugin,
            ),
        ))
        .insert_resource(WorldConfig::load_or_create().unwrap_or_else(|e| panic!("Failed to load world config: {e}")))
        .insert_resource(Structures::load().unwrap_or_else(|e| panic!("Failed to load structures: {e}")))
        .add_systems(Last, (save_on_exit.in_set(OnAppExitSystems),))
        .run()
}

fn is_focused(cursor: Single<&CursorOptions, With<PrimaryWindow>>) -> bool {
    cursor.grab_mode == CursorGrabMode::Locked
}

fn game_view_captured(
    game_viewport: Res<GameViewport>,
    inventory: Res<CreativeInventoryState>,
    cursor: Single<&CursorOptions, With<PrimaryWindow>>,
) -> bool {
    game_viewport.is_active() && cursor.grab_mode == CursorGrabMode::Locked && !inventory.open
}

fn save_on_exit(
    mut exits: MessageReader<AppExit>,
    world: Res<VoxelWorld>,
    player: Single<&Transform, With<Player>>,
    camera: Single<&Transform, (With<PlayerCamera>, Without<Player>)>,
) {
    if exits.read().next().is_none() {
        return;
    }

    world.save();

    WorldSave {
        player_position: player.translation.to_array(),
        player_rotation: player.rotation.to_array(),
        camera_rotation: camera.rotation.to_array(),
    }
    .save();
}
