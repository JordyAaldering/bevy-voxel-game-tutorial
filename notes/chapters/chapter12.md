# Chapter 12: the editor (coding log)

Brief record of what was built and why, in order. Input for writing mode; not the chapter text.

- `configure_game_camera` is an observer of `Add<PlayerCamera>`, and `update_view_targets` works without a game camera,
  because from ch13 the player spawns later (retroactive, task `game-state`).
- Opening another tab while the cursor is captured pauses the game. All tabs keep working while it is paused.
- `EditorPlugin` adds `DefaultInspectorConfigPlugin` (retroactive, task `decisions`). `WorldInspectorPlugin` did that until
  ch11; without it, numbers and checkboxes in the inspector tab are error messages instead of values you can edit.
- `update_view_targets` runs after the egui pass (`EguiPostUpdateSet::EndPass`) and before `CameraUpdateSystems`, so a
  tab that becomes visible shows its camera in the same frame (retroactive, task `decisions`).
