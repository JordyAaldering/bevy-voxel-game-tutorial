// The types of `wgpu` are nested deeper than the default limit of 128 (used in `noise/gpu.rs`).
#![recursion_limit = "256"]

mod biome;
mod chunk;
mod chunk_neighbors;
mod coords;
mod debug_gizmos;
mod debug_shaders;
mod editor;
mod game_state;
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
mod run_conditions;
mod save;
mod save_dir;
mod screenshot;
mod settings;
mod sky;
mod structure;
mod sun_shadow;
mod telemetry;
mod voxel_atlas;
mod voxel_type;
mod voxel_world;
mod world_gen;

use crate::{
    biome::*, chunk::*, chunk_neighbors::*, coords::*, debug_gizmos::*, debug_shaders::*, editor::*, game_state::*,
    game_view::*, gamemode::*, inventory::*, light::*, mesh_structure::*, meshdata::*, noise::*, ore::*, physics::*,
    player::*, raycast::*, run_conditions::*, save::*, save_dir::*, screenshot::*, settings::*, sky::*, structure::*,
    sun_shadow::*, telemetry::*, voxel::*, voxel_atlas::*, voxel_type::*, voxel_world::*, world_gen::*,
};

use bevy::prelude::*;

pub const CHUNK_WIDTH: usize = 32;
pub const CHUNK_HEIGHT: usize = 64;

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

fn main() -> AppExit {
    App::new()
        .add_plugins((
            SavePlugin,
            DefaultPlugins.set(ImagePlugin::default_nearest()),
            EditorPlugin,
            TelemetryPlugin,
            ScreenshotPlugin::default(),
            SettingsPlugin::default(),
            DebugGizmosPlugin::default(),
            DebugShadersPlugin,
            GameModePlugin::default(),
            PlayerPlugin::default(),
            PhysicsPlugin::default(),
            VoxelWorldPlugin::default(),
        ))
        .add_plugins((
            GpuPlugin::default(),
            CreativeInventoryPlugin,
            HotbarPlugin,
            LightPlugin,
            SkyPlugin,
            SunShadowPlugin::default(),
            MeshStructurePlugin,
            WorldGenPlugin,
        ))
        .init_state::<GameState>()
        .run()
}
