#[cfg(since10)]
use crate::ChunkLoadCentre;

use bevy::prelude::*;

// =====================================
// Player entity components and markers.
// =====================================

#[cfg(since07)]
const PLAYER_EYE_HEIGHT: f32 = 1.6;

/// Marks the player entity. Its transform is the position of the feet, and the direction the body faces.
///
/// Public because other plugins need to find the player: the physics move it, the debug gizmos (chapter 12) and the sun
/// shadows (chapter 24) are drawn around it, and the save (chapter 14) stores its transform. The structure editor also
/// moves it.
#[cfg(since07)]
#[derive(Clone, Default, Component)]
pub struct Player;

/// Marks the camera of the player: a child of the [`Player`] at eye height, which looks up and down.
///
/// Public because other plugins need to tell it apart from their own cameras: the editor (chapter 12) shows it in the
/// game tab, the inventory and hotbar (chapter 20) draw their UI on it, and the debug shaders (chapter 24) change what
/// it renders. The save (chapter 14) stores its rotation. The structure editor also moves it.
#[cfg(since07)]
#[derive(Clone, Default, Component)]
pub struct PlayerCamera;

// =======================================
// Systems for spawning the player entity.
// =======================================

#[cfg(until03)]
pub(super) fn spawn_player(mut commands: Commands) {
    commands.spawn_scene(player(vec3(1.5, 2.0, 4.0)));
}

#[cfg(all(since04, until06))]
pub(super) fn spawn_player(mut commands: Commands) {
    commands.spawn_scene(player(vec3(5.0, 6.0, 11.0)));
}

#[cfg(all(since07, until08))]
pub(super) fn spawn_player(mut commands: Commands) {
    commands.spawn_scene(player(vec3(4.5, 5.0, 4.5), Quat::IDENTITY, Quat::IDENTITY));
}

#[cfg(all(since09, until12))]
pub(super) fn spawn_player(mut commands: Commands, terrain: Res<crate::TerrainConfig>) {
    let height = terrain.height.sample2(terrain.seed, 0.0, 0.0);

    commands.spawn_scene(player(vec3(0.5, height + 1.0, 0.5), Quat::IDENTITY, Quat::IDENTITY));
}

/// Where the player starts: just above the terrain near the origin, or since chapter 14 at the saved position.
///
/// Computed from the settings of the terrain, so it doesn't need any chunks.
#[cfg(since13)]
fn spawn_point(
    #[cfg(until16)] terrain: &crate::TerrainConfig,
    #[cfg(since17)] terrain: &crate::WorldConfig,
    #[cfg(since14)] save: Option<&crate::WorldSave>,
) -> Vec3 {
    #[cfg(since14)]
    if let Some(save) = save {
        return save.player_position.into();
    }

    #[cfg(until16)]
    let height = terrain.height.sample2(terrain.seed, 0.0, 0.0);
    #[cfg(since17)]
    let height = terrain.column(0, 0).height as f32;

    #[cfg(only13)]
    let spawn_point = vec3(0.5, height + 1.0, 0.5);
    #[cfg(since14)]
    let spawn_point = vec3(1.5, height + 1.0, 1.5);
    spawn_point
}

/// Loads the world around the point where the player will spawn, by setting the [`ChunkLoadCentre`].
///
/// Runs when the world generation starts. From then on nothing moves the centre until the player exists.
#[cfg(since13)]
pub(super) fn load_around_spawn_point(
    #[cfg(until16)] terrain: Res<crate::TerrainConfig>,
    #[cfg(since17)] terrain: Res<crate::WorldConfig>,
    mut centre: ResMut<ChunkLoadCentre>,
) {
    let position = spawn_point(
        &terrain,
        #[cfg(since14)]
        crate::WorldSave::load().as_ref(),
    );
    centre.0 = Some(position.xz());
}

#[cfg(only13)]
pub(super) fn spawn_player(mut commands: Commands, terrain: Res<crate::TerrainConfig>) {
    commands.spawn_scene(player(spawn_point(&terrain), Quat::IDENTITY, Quat::IDENTITY));
}

/// Spawns the player where they were when the game was saved, or above the terrain in a new world.
#[cfg(since14)]
pub(super) fn spawn_player(
    mut commands: Commands,
    #[cfg(until16)] terrain: Res<crate::TerrainConfig>,
    #[cfg(since17)] terrain: Res<crate::WorldConfig>,
) {
    let save = crate::WorldSave::load();

    let position = spawn_point(&terrain, save.as_ref());
    let rotation = save.as_ref().map(|save| Quat::from_array(save.player_rotation)).unwrap_or(Quat::IDENTITY);
    let camera_rotation = save.as_ref().map(|save| Quat::from_array(save.camera_rotation)).unwrap_or(Quat::IDENTITY);

    commands.spawn_scene(player(position, rotation, camera_rotation));
}

/// Loads the world around the player, by moving the [`ChunkLoadCentre`] to the player every frame.
///
/// Runs before `ChunkSystems::Load`, so the world uses the position of the current frame: `FixedUpdate`, which moves
/// the player, has already run. Skipped without a player: since chapter 13 the centre then stays at the spawn point.
#[cfg(since10)]
pub(super) fn move_load_centre(player: Single<&Transform, With<Player>>, mut centre: ResMut<ChunkLoadCentre>) {
    centre.0 = Some(player.translation.xz());
}

// ================================================
// Bevy scene notation (bsn) for the player entity.
// ================================================

#[cfg(until06)]
fn player(position: Vec3) -> impl Scene {
    bsn! {
        #Player
        Camera3d
        Transform::from_translation(position)
            .looking_at(vec3(0.5, 0.5, 0.5), Vec3::Y)
        Projection::Perspective(PerspectiveProjection {
            fov: 0.9,
        })
        Msaa::Off
    }
}

#[cfg(since07)]
fn player(position: Vec3, rotation: Quat, camera_rotation: Quat) -> impl Scene {
    bsn! {
        #Player
        Player
        Transform {
            translation: position,
            rotation,
        }
        Projection::Perspective(PerspectiveProjection {
            fov: 0.9
        })
        InheritedVisibility
        Children [
            PlayerCamera
            Camera3d
            Msaa::Off
            Transform {
                translation: Vec3::new(0.0, PLAYER_EYE_HEIGHT, 0.0),
                rotation: camera_rotation,
            }
        ]
    }
}
