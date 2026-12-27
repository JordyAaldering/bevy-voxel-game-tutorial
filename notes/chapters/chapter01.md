# Chapter 1: a first scene (coding log)

Brief record of what was built and why, in order. Input for writing mode; not the chapter text.

- `is_focused` moved from every chapter file to `run_conditions.rs` (retroactive, task `chapter-glue-plugins`), joined
  by `game_view_captured` in ch12. `PlayerPlugin::build` registers the player's systems directly instead of through
  `register(app)` functions.
- `toggle_cursor` has one version for all chapters (retroactive, task `player-input-dedup`): it first decides whether to
  release or capture, and later chapters (2, 12, 20) each add a condition.
