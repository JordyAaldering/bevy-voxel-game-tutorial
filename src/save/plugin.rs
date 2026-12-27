//! `SavePlugin`: chooses the save directory at startup and saves the world on exit.

use super::WorldSave;
use crate::{Player, PlayerCamera, VoxelWorld, init_save_dir};

use bevy::{app::OnAppExitSystems, prelude::*};

/// Where a fresh world is saved when no save directory is passed on the command line (the old one is deleted).
const DEFAULT_SAVE_DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/savedata/world");

/// Sets the save directory (see `init_save_dir`) and saves all chunks and the player when the game exits.
///
/// Add it as the first plugin, before `DefaultPlugins`. `build` parses the command line, which can exit the process,
/// and may delete the previous save, so it must run before anything loads from the save directory.
///
/// Not used by the structure editor, which has its own default directory and does not save its world on exit.
pub struct SavePlugin;

impl Plugin for SavePlugin {
    fn build(&self, app: &mut App) {
        init_save_dir(DEFAULT_SAVE_DIR);

        // The set runs after the window has sent `AppExit`
        app.add_systems(Last, save_on_exit.in_set(OnAppExitSystems));
    }
}

/// Saves every chunk in memory, including those without an entity, and the player's position and orientation.
///
/// Blocks until all files are written, which is fine because the game is closing.
///
/// Bevy skips the system when there is no player, so when the game exits during `GameState::WorldGeneration`. The save
/// then stays as it was, with the old position. Nothing is lost: new chunks are generated again in the next run.
fn save_on_exit(
    mut exits: MessageReader<AppExit>,
    world: Res<VoxelWorld>,
    player: Single<&Transform, With<Player>>,
    camera: Single<&Transform, (With<PlayerCamera>, Without<Player>)>,
) {
    if exits.read().next().is_none() {
        return;
    }

    for chunk in world.chunks.values() {
        chunk.save();
    }

    WorldSave {
        player_position: player.translation.to_array(),
        player_rotation: player.rotation.to_array(),
        camera_rotation: camera.rotation.to_array(),
    }
    .save();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::save_dir::TestSaveDir;

    #[test]
    fn exiting_before_the_player_exists_keeps_the_saved_position() {
        let _dir = TestSaveDir::new();
        let position = [5.0, 6.0, 7.0];
        WorldSave {
            player_position: position,
            player_rotation: Quat::IDENTITY.to_array(),
            camera_rotation: Quat::IDENTITY.to_array(),
        }
        .save();

        let mut app = App::new();
        app.init_resource::<VoxelWorld>().add_systems(Last, save_on_exit);
        app.world_mut().write_message(AppExit::Success);
        app.update();
        assert_eq!(WorldSave::load().unwrap().player_position, position);

        app.world_mut().spawn((Player, Transform::from_xyz(1.0, 2.0, 3.0)));
        app.world_mut().spawn((PlayerCamera, Transform::default()));
        app.world_mut().write_message(AppExit::Success);
        app.update();
        assert_eq!(WorldSave::load().unwrap().player_position, [1.0, 2.0, 3.0]);
    }
}
