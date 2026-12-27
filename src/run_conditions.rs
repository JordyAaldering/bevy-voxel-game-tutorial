//! Run conditions shared by the plugins: when does the game listen to keyboard and mouse input?
//!
//! Introduced in chapter 1. Used with `run_if` by the player, game mode and hotbar plugins.

#[cfg(since20)]
use crate::CreativeInventoryState;
#[cfg(since12)]
use crate::GameViewport;

use bevy::{
    prelude::*,
    window::{CursorGrabMode, CursorOptions, PrimaryWindow},
};

/// Whether the window has captured the cursor, so that mouse and keyboard control the game.
///
/// Since chapter 2 this is only possible in `GameState::Playing`. It is not the same: the game also plays while the
/// cursor is free, before the first click.
///
/// False when there is no primary window (anymore), because Bevy skips a condition whose `Single` finds nothing.
pub fn is_focused(cursor: Single<&CursorOptions, With<PrimaryWindow>>) -> bool {
    cursor.grab_mode == CursorGrabMode::Locked
}

/// Whether the game view receives input: it has captured the cursor, and it is the active editor tab.
/// Since chapter 20, the creative inventory must also be closed.
///
/// Without the editor (as in the structure editor), the game view fills the window and is always active.
#[cfg(since12)]
pub fn game_view_captured(
    game_viewport: Res<GameViewport>,
    #[cfg(since20)] inventory: Res<CreativeInventoryState>,
    cursor: Single<&CursorOptions, With<PrimaryWindow>>,
) -> bool {
    #[cfg(since20)]
    if inventory.open {
        return false;
    }

    game_viewport.is_active() && cursor.grab_mode == CursorGrabMode::Locked
}
