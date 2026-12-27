mod player_entity;
mod player_input;
#[cfg(since08)]
mod target;
#[cfg(all(test, since07))]
mod tests;

#[cfg(since07)]
pub use player_entity::*;

#[cfg(since08)]
use crate::ChunkSystems;
#[cfg(since02)]
use crate::GameState;
use crate::is_focused;
#[cfg(since12)]
use crate::{GameCursor, GameViewport, game_view_captured};

#[cfg(since12)]
use bevy::picking::PickingSystems;
use bevy::prelude::*;

/// Spawns the player, and turns keyboard and mouse input into looking, moving and (since chapter 8) editing voxels.
/// Since chapter 10 it also moves the point that chunks are loaded around.
///
/// Since chapter 13 the player spawns when the world around the spawn point is ready: in the one transition from
/// `GameState::WorldGeneration` to `Playing`, so not again after a pause.
///
/// `build` registers the systems of the private submodules, so the whole schedule of the player reads in one place.
/// Since chapter 12 it also tracks the cursor position inside the game view.
#[derive(Default)]
pub struct PlayerPlugin;

impl Plugin for PlayerPlugin {
    fn build(&self, app: &mut App) {
        #[cfg(since12)]
        app.init_resource::<GameViewport>()
            .init_resource::<GameCursor>()
            .add_systems(First, (GameCursor::update.before(PickingSystems::PostInput),));

        #[cfg(until12)]
        app.add_systems(Startup, player_entity::spawn_player);

        #[cfg(since13)]
        app.add_systems(OnEnter(GameState::WorldGeneration), player_entity::load_around_spawn_point).add_systems(
            OnTransition {
                exited: GameState::WorldGeneration,
                entered: GameState::Playing,
            },
            player_entity::spawn_player,
        );

        #[cfg(since21)]
        // The structure editor has no terrain to wait for, so it is already playing at startup
        app.add_systems(Startup, player_entity::spawn_player.run_if(in_state(GameState::Playing)));

        #[cfg(until12)]
        app.add_systems(PreUpdate, player_input::toggle_cursor);

        #[cfg(since13)]
        // Without a player there is nothing to pause
        app.add_systems(PreUpdate, player_input::toggle_cursor.run_if(not(in_state(GameState::WorldGeneration))));

        #[cfg(since02)]
        app.add_systems(OnEnter(GameState::Paused), player_input::release_cursor);

        #[cfg(since08)]
        app.add_systems(Update, (player_input::draw_selected_voxel.after(ChunkSystems::Edit),));

        #[cfg(since10)]
        app.add_systems(Update, player_entity::move_load_centre.before(ChunkSystems::Load));

        #[cfg(until06)]
        app.add_systems(Update, ((player_input::player_look, player_input::move_spectator).run_if(is_focused),));

        #[cfg(all(since07, until11))]
        app.add_systems(
            Update,
            ((
                player_input::player_look,
                #[cfg(since08)]
                player_input::break_place_block.before(ChunkSystems::Edit),
                player_input::get_movement_input,
            )
                .run_if(is_focused),),
        );

        #[cfg(all(since07, until11))]
        app.add_systems(Update, player_input::clear_movement_input.run_if(not(is_focused)));

        #[cfg(since12)]
        app.add_systems(
            Update,
            ((
                player_input::player_look,
                player_input::break_place_block.before(ChunkSystems::Edit),
                player_input::get_movement_input,
            )
                .run_if(is_focused.and_then(game_view_captured)),),
        );

        #[cfg(since12)]
        app.add_systems(Update, player_input::clear_movement_input.run_if(not(game_view_captured)));
    }
}
