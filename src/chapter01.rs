mod player;
mod run_conditions;
mod scene;
mod screenshot;

use crate::{
    player::*,
    run_conditions::*,
    scene::*,
    screenshot::*,
};

use bevy::prelude::*;

fn main() -> AppExit {
    App::new()
        .add_plugins((
            DefaultPlugins,
            ScreenshotPlugin::default(),
            PlayerPlugin::default(),
        ))
        .add_systems(Startup, (
            global_illumination.spawn(),
            cube.spawn(),
        ))
        .run()
}

fn cube() -> impl Scene {
    bsn! {
        #Cube
        Transform::from_xyz(0.5, 0.5, 0.5)
        Mesh3d(asset_value(Cuboid::from_length(1.0)))
        MeshMaterial3d<StandardMaterial>(asset_value(Color::linear_rgb(0.2, 0.7, 0.3)))
    }
}
