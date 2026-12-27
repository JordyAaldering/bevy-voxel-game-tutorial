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
mod physics;
mod player;
mod raycast;
mod run_conditions;
mod save;
mod save_dir;
mod scene;
mod screenshot;
mod settings;
mod telemetry;
mod voxel_world;

use crate::{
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
    physics::*,
    player::*,
    raycast::*,
    run_conditions::*,
    save::*,
    save_dir::*,
    scene::*,
    screenshot::*,
    settings::*,
    telemetry::*,
    voxel::*,
    voxel_world::*,
};

use bevy::prelude::*;

pub const CHUNK_WIDTH: usize = 32;
pub const CHUNK_HEIGHT: usize = 64;

#[derive(Clone, Resource)]
struct TerrainConfig {
    seed: i32,
    height: NoiseSettings,
}

impl Default for TerrainConfig {
    fn default() -> Self {
        Self {
            seed: 0,
            height: NoiseSettings {
                amplitude: 10.0,
                frequency: 0.01,
                bias: 20.0,
                ..default()
            },
        }
    }
}

mod voxel {
    use crate::{Direction, ATLAS_COLUMNS};

    #[derive(Clone, Copy)]
    #[derive(wincode::SchemaWrite, wincode::SchemaRead)]
    pub enum VoxelType {
        Air,
        Grass,
        Dirt,
        Stone,
    }

    impl VoxelType {
        pub fn is_transparent(self) -> bool {
            matches!(self, VoxelType::Air)
        }

        pub fn is_solid(self) -> bool {
            !matches!(self, VoxelType::Air)
        }

        pub fn texture(self, direction: Direction) -> usize {
            fn atlas_index(x: usize, y: usize) -> usize {
                x + (y * ATLAS_COLUMNS as usize)
            }

            match self {
                Self::Grass => {
                    match direction {
                        Direction::Top => atlas_index(5, 1),
                        Direction::Bottom => atlas_index(7, 5),
                        _ => atlas_index(7, 4),
                    }
                },
                Self::Dirt => atlas_index(7, 5),
                Self::Stone => atlas_index(3, 4),
                _ => unreachable!(),
            }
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
        ))
        .init_state::<GameState>()
        .init_resource::<TerrainConfig>()
        .add_systems(Startup, (
            global_illumination.spawn(),
        ))
        .run()
}
