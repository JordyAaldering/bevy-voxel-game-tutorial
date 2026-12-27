# Chapter 02: inspecting the world (coding log)

Brief record of what was built and why, in order. Input for writing mode; not the chapter text.

- `GameState` with `Playing` and `Paused` (retroactive, task `game-state`). Escape only asks for `Paused`; `OnEnter(Paused)`
  frees the cursor. The click that captures the cursor resumes. Nothing moves by itself yet, so there is not much to pause
  until the physics of ch07.
- Use `set_if_different`: a plain `set` also runs `OnEnter` when the state stays the same.
- There is no `MainMenu` state until there is a menu (task `decisions`).
