mod player_entity;
mod player_input;

#[allow(unused_imports)]
pub use player_entity::*;

#[cfg(since12)]
use crate::{GameCursor, GameViewport};

#[cfg(since12)]
use bevy::picking::PickingSystems;
use bevy::prelude::*;

#[derive(Default)]
pub struct PlayerPlugin;

impl Plugin for PlayerPlugin {
    fn build(&self, app: &mut App) {
        #[cfg(since12)]
        app.init_resource::<GameViewport>()
            .init_resource::<GameCursor>()
            .add_systems(First, (GameCursor::update.before(PickingSystems::PostInput),));
        player_entity::register(app);
        player_input::register(app);
    }
}
