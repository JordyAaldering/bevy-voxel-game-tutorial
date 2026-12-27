# Chapter 07: the player (coding log)

Brief record of what was built and why, in order. Input for writing mode; not the chapter text.

- The physics only runs in `GameState::Playing` (retroactive, task `game-state`). The player still falls before the
  first click, because the game starts in `Playing` with a free cursor.
- `clear_movement_input` empties `PhysicsInput` while the game doesn't listen to the keyboard (retroactive). Before, a
  held jump survived a pause, and from ch20 the player kept walking behind the open inventory. Tests:
  `src/player/tests.rs`.
- `GameMode` with its two run conditions, and `PhysicsInput`, are the only public items next to the plugins, because
  another plugin uses them (retroactive, task `standalone-plugins`).
