//! `GameState`: what the game as a whole is doing.
//!
//! Introduced in chapter 2. A plain module, because several plugins read and change the state. The chapter file adds it
//! to the app with `init_state`; the structure editor uses `insert_state` to start in [`GameState::Playing`].

use bevy::prelude::*;

/// What the game as a whole is doing. Systems that only make sense in one state use the run condition `in_state`.
///
/// Escape pauses the game, and the click that captures the cursor resumes it (`toggle_cursor` in the player input).
/// Playing does not mean that the cursor is captured: before the first click it is still free, just like in the
/// creative inventory (chapter 20). So input that belongs to the game uses the conditions in `run_conditions.rs`. The
/// opposite does hold: the cursor is only ever captured while playing.
///
/// Since chapter 13 the game starts by generating the world. Nothing goes back to that state, so the player spawns
/// once.
///
/// Change it with `NextState::set_if_different`: a plain `set` also runs `OnEnter` when the state stays the same.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, States)]
pub enum GameState {
    /// The first chunks are generated around the spawn point, and there is no player yet. The game tab says so.
    #[cfg(since13)]
    #[default]
    WorldGeneration,
    /// The world moves on: since chapter 7 the physics, and since chapter 23 the time of day.
    #[cfg_attr(until12, default)]
    Playing,
    /// The world stands still and the cursor is free. Chunks are still loaded and generated.
    Paused,
}

#[cfg(all(test, since13))]
mod tests;
