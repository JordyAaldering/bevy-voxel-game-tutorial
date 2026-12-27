// The types of `wgpu` are nested deeper than the default limit of 128 (used in `noise/gpu.rs`).
#![recursion_limit = "256"]

mod biome;
mod chunk;
mod chunk_neighbors;
mod coords;
mod debug_gizmos;
mod editor;
mod game_state;
mod gamemode;
mod game_view;
mod meshdata;
mod noise;
mod ore;
mod physics;
mod player;
mod raycast;
mod run_conditions;
mod save;
mod save_dir;
mod scene;
mod screenshot;
mod settings;
mod structure;
mod telemetry;
mod voxel_atlas;
mod voxel_world;
mod world_gen;

use crate::{
    biome::*,
    chunk::*,
    chunk_neighbors::*,
    coords::*,
    debug_gizmos::*,
    editor::*,
    game_state::*,
    gamemode::*,
    game_view::*,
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
    telemetry::*,
    voxel::*,
    voxel_atlas::*,
    voxel_world::*,
    world_gen::*,
};

use bevy::prelude::*;

pub const CHUNK_WIDTH: usize = 32;
pub const CHUNK_HEIGHT: usize = 64;

mod voxel {
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    #[derive(wincode::SchemaWrite, wincode::SchemaRead)]
    #[derive(serde::Serialize, serde::Deserialize)]
    #[serde(rename_all = "lowercase")]
    pub enum VoxelType {
        Air,
        Grass,
        Dirt,
        Stone,
        StoneCoal,
        StoneIron,
        StoneGold,
        StoneDiamond,
        Log,
        Leaves,
        BrickGrey,
        BrickRed,
        Cactus,
        CottonBlue,
        CottonGreen,
        CottonRed,
        CottonWhite,
        Sand,
        Snow,
        Glass,
        Ice,
    }

    impl VoxelType {
        pub const ALL: [Self; 21] = [
            Self::Air,
            Self::Grass,
            Self::Dirt,
            Self::Stone,
            Self::StoneCoal,
            Self::StoneIron,
            Self::StoneGold,
            Self::StoneDiamond,
            Self::Log,
            Self::Leaves,
            Self::BrickGrey,
            Self::BrickRed,
            Self::Cactus,
            Self::CottonBlue,
            Self::CottonGreen,
            Self::CottonRed,
            Self::CottonWhite,
            Self::Sand,
            Self::Snow,
            Self::Glass,
            Self::Ice,
        ];

        pub fn is_transparent(self) -> bool {
            matches!(self, VoxelType::Air)
        }

        pub fn is_solid(self) -> bool {
            !matches!(self, VoxelType::Air)
        }
    }
}

fn main() -> AppExit {
    App::new()
        .add_plugins((
            SavePlugin,
            DefaultPlugins
                .set(ImagePlugin::default_nearest()),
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
            WorldGenPlugin,
        ))
        .init_state::<GameState>()
        .add_systems(Startup, (
            global_illumination.spawn(),
        ))
        .run()
}
