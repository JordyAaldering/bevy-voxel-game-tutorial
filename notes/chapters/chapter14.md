# Chapter 14: saving (coding log)

Brief record of what was built and why, in order. Input for writing mode; not the chapter text.

- Optional save-directory argument (`save_dir.rs`, clap derive; added retroactively during the module-split task):
  `main` calls `init_save_dir(DEFAULT_SAVE_DIR)` first; every save path comes from `save_dir()`. No argument → the
  default directory is deleted and a fresh world is saved there; a path → the world is loaded from and saved to it.
  Chapters cannot read each other's chunk files, so `scripts/run-chapter.sh` gives each chapter `savedata/chapterNN`.
- Saving moved out of the chapter files (task `chapter-glue-plugins`): `save.rs` holds `WorldSave` and `write_atomic`,
  and `SavePlugin` (`save/plugin.rs`) calls `init_save_dir` and saves on exit. It is the first plugin, so the command
  line is still parsed before the window opens. The save format did not change.
- Removed an unused `DebugGizmos` struct that was left in `chapter14.rs`.
- Tests save and load chunks and `world.bin` in a temporary directory (`TestSaveDir` in `save_dir.rs`): the same voxels,
  which phases run again, and files that are cut off or belong to another chunk (task `warnings-and-tests`).
- The spawn point is the saved position, so the world also loads there first. Exiting before the player exists saves
  nothing, which keeps the old position (retroactive, task `game-state`).
