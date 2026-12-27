//! Tests of the game states: waiting for the first chunks, spawning the player, and pausing. They run the real plugins
//! without a window or renderer.
//!
//! The resources that generation tasks need are missing, so no chunk makes progress by itself. The tests decide which
//! chunks are finished.

use super::GameState;
#[cfg(since14)]
use crate::save_dir::TestSaveDir;
use crate::{
    Chunk, ChunkCoord, ChunkLoadCentre, ChunkMaterial, GameCursor, GameMode, GameModePlugin, NeedsGenerationCheck,
    PhysicsInput, PhysicsPlugin, Player, PlayerPlugin, VoxelWorldPlugin,
};

use std::time::Duration;

use bevy::{
    prelude::*,
    scene::ScenePlugin,
    state::app::StatesPlugin,
    window::{CursorGrabMode, CursorOptions, PrimaryWindow},
};

/// The app of the game, or with [`VoxelWorldPlugin::empty_world`] that of the structure editor. Without a state.
fn app_with(world: VoxelWorldPlugin) -> App {
    let mut app = App::new();
    // Systems whose resources are missing are skipped instead of panicking
    app.set_error_handler(bevy::ecs::error::ignore);
    app.add_plugins((
        TaskPoolPlugin::default(),
        StatesPlugin,
        AssetPlugin::default(),
        ScenePlugin::default(),
        GameModePlugin::default(),
        PlayerPlugin::default(),
        PhysicsPlugin::default(),
        world,
    ));
    #[cfg(until16)]
    app.init_resource::<crate::TerrainConfig>();
    #[cfg(since17)]
    app.init_resource::<crate::WorldConfig>();
    #[cfg(since20)]
    app.init_resource::<crate::CreativeInventoryState>();
    app.insert_resource(ChunkMaterial(Handle::default()))
        .init_resource::<Time>()
        .init_resource::<ButtonInput<KeyCode>>()
        .init_resource::<ButtonInput<MouseButton>>();
    app.world_mut().spawn((PrimaryWindow, CursorOptions::default()));
    app
}

/// The game, after the frame in which the first chunks were spawned.
fn game() -> App {
    let mut app = app_with(VoxelWorldPlugin::default());
    app.init_state::<GameState>();
    app.update();
    app
}

/// The game, after the player has spawned.
fn game_with_player() -> App {
    let mut app = game();
    finish_chunks(&mut app, |_| true);
    app.update();
    app.update();
    assert_eq!(state(&app), GameState::Playing);
    app
}

fn state(app: &App) -> GameState {
    *app.world().resource::<State<GameState>>().get()
}

/// The positions of all players.
fn players(app: &mut App) -> Vec<Vec3> {
    let world = app.world_mut();
    world.query_filtered::<&Transform, With<Player>>().iter(world).map(|player| player.translation).collect()
}

fn centre(app: &App) -> Vec2 {
    app.world().resource::<ChunkLoadCentre>().0.unwrap()
}

/// Gives the chunks for which `finished` is true a mesh, and nothing left to do. It gets the distance to the centre.
fn finish_chunks(app: &mut App, finished: impl Fn(IVec2) -> bool) {
    let centre = centre(app);
    let centre = ChunkCoord::from_position(centre.x, centre.y);
    let world = app.world_mut();
    let chunks: Vec<_> = world.query::<(Entity, &Chunk)>().iter(world).map(|(e, chunk)| (e, chunk.coord)).collect();
    assert!(!chunks.is_empty());
    for (entity, coord) in chunks {
        if !finished(IVec2::new(coord.x - centre.x, coord.z - centre.z)) {
            continue;
        }

        #[cfg(until18)]
        let mesh = Mesh3d(Handle::default());
        #[cfg(since19)]
        let mesh = crate::ChunkMeshes {
            voxels: Entity::PLACEHOLDER,
            terrain: Entity::PLACEHOLDER,
        };
        world.entity_mut(entity).insert(mesh).remove::<NeedsGenerationCheck>();
    }
}

/// Runs a frame in which `key` was just pressed.
fn press(app: &mut App, key: KeyCode) {
    app.world_mut().resource_mut::<ButtonInput<KeyCode>>().press(key);
    app.update();
    app.world_mut().resource_mut::<ButtonInput<KeyCode>>().reset_all();
}

/// Runs a frame with a left click in the middle of the game view.
fn click(app: &mut App) {
    app.world_mut().resource_mut::<GameCursor>().position = Some(Vec2::splat(100.0));
    app.world_mut().resource_mut::<ButtonInput<MouseButton>>().press(MouseButton::Left);
    app.update();
    app.world_mut().resource_mut::<ButtonInput<MouseButton>>().reset_all();
}

fn cursor_is_captured(app: &mut App) -> bool {
    let world = app.world_mut();
    world.query::<&CursorOptions>().single(world).unwrap().grab_mode == CursorGrabMode::Locked
}

/// Runs the physics for a tenth of a second, while a spectator tries to fly up.
fn run_physics(app: &mut App) {
    app.insert_resource(GameMode::Spectator);
    app.world_mut().resource_mut::<PhysicsInput>().jump = true;
    app.world_mut().resource_mut::<Time>().advance_by(Duration::from_millis(100));
    app.world_mut().run_schedule(FixedUpdate);
}

#[test]
fn the_player_spawns_when_the_chunks_around_the_spawn_point_are_ready() {
    #[cfg(since14)]
    let _dir = TestSaveDir::new();
    let mut app = game();

    // Finished chunks further away don't count
    finish_chunks(&mut app, |offset| offset.abs().max_element() > 2);
    app.update();
    app.update();
    assert_eq!(state(&app), GameState::WorldGeneration);
    assert!(players(&mut app).is_empty());

    // All but one
    finish_chunks(&mut app, |offset| offset.abs().max_element() <= 2 && offset != IVec2::new(-2, 1));
    app.update();
    app.update();
    assert_eq!(state(&app), GameState::WorldGeneration);
    assert!(players(&mut app).is_empty());

    let spawn_point = centre(&app);
    finish_chunks(&mut app, |offset| offset == IVec2::new(-2, 1));
    app.update();
    app.update();
    assert_eq!(state(&app), GameState::Playing);
    let players = players(&mut app);
    assert_eq!(players.len(), 1);
    assert_eq!(players[0].xz(), spawn_point);
}

/// The chunks near the spawn point are not finished, but none of the chunks has work left.
#[test]
fn the_waiting_ends_when_the_missing_chunks_never_load() {
    #[cfg(since14)]
    let _dir = TestSaveDir::new();
    let mut app = game();

    let world = app.world_mut();
    let chunks: Vec<_> = world.query_filtered::<Entity, With<Chunk>>().iter(world).collect();
    for &chunk in &chunks[1..] {
        world.entity_mut(chunk).remove::<NeedsGenerationCheck>();
    }
    app.update();
    app.update();
    assert_eq!(state(&app), GameState::WorldGeneration);

    app.world_mut().entity_mut(chunks[0]).remove::<NeedsGenerationCheck>();
    app.update();
    app.update();
    assert_eq!(state(&app), GameState::Playing);
    assert_eq!(players(&mut app).len(), 1);
}

#[test]
fn pausing_does_not_spawn_another_player() {
    #[cfg(since14)]
    let _dir = TestSaveDir::new();
    let mut app = game_with_player();
    let before = players(&mut app);

    for _ in 0..2 {
        click(&mut app);
        assert_eq!(state(&app), GameState::Playing);
        assert!(cursor_is_captured(&mut app));

        press(&mut app, KeyCode::Escape);
        assert_eq!(state(&app), GameState::Paused);
        assert!(!cursor_is_captured(&mut app));
    }
    click(&mut app);
    assert_eq!(state(&app), GameState::Playing);
    assert_eq!(players(&mut app), before);
}

#[test]
fn the_world_generation_cannot_be_paused() {
    #[cfg(since14)]
    let _dir = TestSaveDir::new();
    let mut app = game();

    press(&mut app, KeyCode::Escape);
    click(&mut app);
    app.update();
    assert_eq!(state(&app), GameState::WorldGeneration);
    assert!(!cursor_is_captured(&mut app));
}

#[test]
fn the_world_stands_still_while_paused() {
    #[cfg(since14)]
    let _dir = TestSaveDir::new();
    let mut app = game_with_player();
    #[cfg(since23)]
    app.add_plugins(crate::SkyPlugin);
    #[cfg(since23)]
    let time_of_day = |app: &App| app.world().resource::<crate::TimeOfDay>().fraction;

    press(&mut app, KeyCode::Escape);
    #[cfg(since23)]
    let fraction = time_of_day(&app);
    let before = players(&mut app);
    run_physics(&mut app);
    app.update();
    assert_eq!(players(&mut app), before);
    #[cfg(since23)]
    assert_eq!(time_of_day(&app), fraction);

    click(&mut app);
    run_physics(&mut app);
    app.update();
    assert!(players(&mut app)[0].y > before[0].y);
    #[cfg(since23)]
    assert_ne!(time_of_day(&app), fraction);
}

#[cfg(since20)]
#[test]
fn escape_does_not_pause_behind_the_open_inventory() {
    let _dir = TestSaveDir::new();
    let mut app = game_with_player();

    app.world_mut().resource_mut::<crate::CreativeInventoryState>().open = true;
    press(&mut app, KeyCode::Escape);
    assert_eq!(state(&app), GameState::Playing);

    app.world_mut().resource_mut::<crate::CreativeInventoryState>().open = false;
    press(&mut app, KeyCode::Escape);
    assert_eq!(state(&app), GameState::Paused);
}

#[cfg(since14)]
#[test]
fn the_player_spawns_at_the_saved_position() {
    let dir = TestSaveDir::new();
    let save = crate::WorldSave {
        player_position: [-1000.5, 42.0, 77.0],
        player_rotation: Quat::from_rotation_y(1.0).to_array(),
        camera_rotation: Quat::from_rotation_x(0.5).to_array(),
    };
    std::fs::write(dir.path().join("world.bin"), wincode::serialize(&save).unwrap()).unwrap();

    // The world is loaded there too
    let mut app = game();
    assert_eq!(centre(&app), vec2(-1000.5, 77.0));
    finish_chunks(&mut app, |_| true);
    app.update();
    app.update();

    let world = app.world_mut();
    let player = world.query_filtered::<&Transform, With<Player>>().single(world).unwrap();
    assert_eq!(player.translation, vec3(-1000.5, 42.0, 77.0));
    assert_eq!(player.rotation.to_array(), save.player_rotation);
    let camera = world.query_filtered::<&Transform, With<crate::PlayerCamera>>().single(world).unwrap();
    assert_eq!(camera.rotation.to_array(), save.camera_rotation);
}

#[cfg(since21)]
#[test]
fn the_structure_editor_starts_in_playing() {
    let _dir = TestSaveDir::new();
    let mut app = app_with(VoxelWorldPlugin::empty_world());
    app.insert_state(GameState::Playing);

    app.update();
    assert_eq!(state(&app), GameState::Playing);
    assert_eq!(players(&mut app).len(), 1);

    press(&mut app, KeyCode::Escape);
    click(&mut app);
    assert_eq!(state(&app), GameState::Playing);
    assert_eq!(players(&mut app).len(), 1);
}
