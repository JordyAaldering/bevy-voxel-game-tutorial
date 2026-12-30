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
mod inventory;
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
mod scene;
mod screenshot;
mod settings;
mod structure;
mod telemetry;
mod voxel_atlas;
mod voxel_type;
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
    game_view::*,
    gamemode::*,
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
    telemetry::*,
    voxel::*,
    voxel_atlas::*,
    voxel_type::*,
    voxel_world::*,
    world_gen::*,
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
        .add_plugins((
            GpuPlugin::default(),
            CreativeInventoryPlugin,
            HotbarPlugin,
            MeshStructurePlugin,
            WorldGenPlugin,
        ))
        .init_state::<GameState>()
        .add_systems(Startup, (
            global_illumination.spawn(),
        ))
        .run()
}
