//! Tests of the player input: keys that were held must not keep moving the player when the game stops listening.
//!
//! They run the real [`PlayerPlugin`] without a window or renderer. Systems whose resources or entities are missing
//! are skipped, so only the input is left.

use super::PlayerPlugin;
#[cfg(since20)]
use crate::CreativeInventoryState;
use crate::{GameState, PhysicsInput};

use bevy::{
    prelude::*,
    scene::ScenePlugin,
    state::app::StatesPlugin,
    window::{CursorOptions, PrimaryWindow},
};

/// A game that is being played, with a captured cursor.
fn playing() -> App {
    let mut app = App::new();
    app.set_error_handler(bevy::ecs::error::ignore);
    app.add_plugins((TaskPoolPlugin::default(), StatesPlugin, AssetPlugin::default(), ScenePlugin::default()))
        .init_resource::<ButtonInput<KeyCode>>()
        .init_resource::<ButtonInput<MouseButton>>()
        .init_resource::<PhysicsInput>()
        .insert_state(GameState::Playing);
    #[cfg(until11)]
    app.init_resource::<bevy_inspector_egui::bevy_egui::input::EguiWantsInput>();
    #[cfg(since20)]
    app.init_resource::<CreativeInventoryState>();
    app.add_plugins(PlayerPlugin);
    app.world_mut().spawn((PrimaryWindow, CursorOptions::default()));
    click(&mut app);
    app
}

/// Runs a frame with a left click in the game view.
fn click(app: &mut App) {
    #[cfg(since12)]
    {
        app.world_mut().resource_mut::<crate::GameCursor>().position = Some(Vec2::splat(100.0));
    }
    app.world_mut().resource_mut::<ButtonInput<MouseButton>>().press(MouseButton::Left);
    app.update();
    app.world_mut().resource_mut::<ButtonInput<MouseButton>>().reset_all();
}

fn keyboard(app: &mut App) -> Mut<'_, ButtonInput<KeyCode>> {
    app.world_mut().resource_mut::<ButtonInput<KeyCode>>()
}

/// What the physics would use in the next fixed step.
fn input(app: &App) -> &PhysicsInput {
    app.world().resource::<PhysicsInput>()
}

/// `FixedUpdate` runs before `Update`, so the first physics step after a pause uses the input from before the click.
#[test]
fn a_jump_does_not_survive_a_pause() {
    let mut app = playing();
    keyboard(&mut app).press(KeyCode::Space);
    app.update();
    assert!(input(&app).jump);

    keyboard(&mut app).press(KeyCode::Escape);
    app.update();
    assert_eq!(*app.world().resource::<State<GameState>>().get(), GameState::Paused);
    keyboard(&mut app).reset_all();
    app.update();
    assert!(!input(&app).jump);

    // Playing again, the keys work as before
    click(&mut app);
    assert!(!input(&app).jump);
    keyboard(&mut app).press(KeyCode::Space);
    app.update();
    assert!(input(&app).jump);
}

/// The physics goes on while the inventory is open, but the player stops walking, even with the key still down.
#[cfg(since20)]
#[test]
fn the_player_stops_walking_when_the_inventory_opens() {
    let mut app = playing();
    keyboard(&mut app).press(KeyCode::KeyW);
    app.update();
    assert_eq!(input(&app).movement, Vec2::Y);

    app.world_mut().resource_mut::<CreativeInventoryState>().open = true;
    app.update();
    assert_eq!(input(&app).movement, Vec2::ZERO);

    app.world_mut().resource_mut::<CreativeInventoryState>().open = false;
    app.update();
    assert_eq!(input(&app).movement, Vec2::Y);
}
