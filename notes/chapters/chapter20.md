# Chapter 20: the inventory (coding log)

Brief record of what was built and why, in order. Input for writing mode; not the chapter text.

- The hotbar and the inventory spawn with an observer of `Add<PlayerCamera>`. The hotbar marks the `Hotbar` as changed, or its
  slots would stay empty (retroactive, task `game-state`).
- The inventory opens only in `GameState::Playing`, and the world goes on while it is open. Escape does nothing then.
