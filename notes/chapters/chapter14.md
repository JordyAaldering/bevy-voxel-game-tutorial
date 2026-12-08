# Chapter 14: saving (coding log)

Brief record of what was built and why, in order. Input for writing mode; not the chapter text.

- Optional save-directory argument (`save_dir.rs`, clap derive; added retroactively during the module-split task):
  `main` calls `init_save_dir(DEFAULT_SAVE_DIR)` first; every save path comes from `save_dir()`. No argument → the
  default directory is deleted and a fresh world is saved there; a path → the world is loaded from and saved to it.
  Chapters cannot read each other's chunk files, so `scripts/run-chapter.sh` gives each chapter `savedata/chapterNN`.
