use better_default::Default;
use bevy::prelude::*;

/// Inserts the [`GameMode`] resource, and switches between the modes with the F key.
#[derive(Default)]
pub struct GameModePlugin {
    #[default(GameMode::Survival)]
    starting_gamemode: GameMode,
}

#[cfg(since21)]
impl GameModePlugin {
    /// Starts in spectator mode, for the structure editor.
    #[allow(dead_code, reason = "only the structure editor uses it, which is a separate binary")]
    pub fn spectator() -> Self {
        Self {
            starting_gamemode: GameMode::Spectator,
        }
    }
}

/// How the player moves: walking with gravity and collisions, or flying through everything.
///
/// Public, together with its two run conditions, because `PhysicsPlugin` chooses its movement system with them.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Resource)]
pub enum GameMode {
    Survival,
    Spectator,
}

impl Plugin for GameModePlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(self.starting_gamemode).add_systems(Update, (toggle_gamemode.run_if(crate::is_focused),));
    }
}

pub fn is_gamemode_survival(mode: Res<GameMode>) -> bool {
    *mode == GameMode::Survival
}

pub fn is_gamemode_spectator(mode: Res<GameMode>) -> bool {
    *mode == GameMode::Spectator
}

fn toggle_gamemode(keyboard: Res<ButtonInput<KeyCode>>, mut mode: ResMut<GameMode>) {
    if keyboard.just_pressed(KeyCode::KeyF) {
        *mode = match *mode {
            GameMode::Survival => GameMode::Spectator,
            GameMode::Spectator => GameMode::Survival,
        };
    }
}
