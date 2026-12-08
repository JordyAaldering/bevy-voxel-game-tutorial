//! The directory the world is loaded from and saved to, optionally chosen on the command line.
//!
//! Introduced in chapter 14 with saving. `main` calls `init_save_dir` once, before the app is built; every save path
//! (chunk files, `world.bin`, `world.json`) is then built from `save_dir()`.
//!
//! - With a directory argument, the world in it is loaded and saved back there, so a run continues where the last
//!   one with the same directory stopped. `scripts/run-chapter.sh` passes `savedata/chapterNN`, one per chapter,
//!   because chapters cannot read each other's chunk files.
//! - Without one, every run starts a fresh world: the binary's default directory is deleted first and the new world
//!   is saved there, replacing the previous one. That includes an edited `world.json`, which is recreated with the
//!   defaults; keep edits in a directory you pass explicitly.
//!
//! A global instead of a resource: chunks are loaded and saved from plain methods (`ChunkData::load`,
//! `ChunkData::save`) that have no access to the ECS, and the directory never changes after startup.

use std::{
    fs, io,
    path::{Path, PathBuf},
    sync::OnceLock,
};

use clap::Parser;

/// Command-line arguments of the game.
#[derive(Parser)]
struct Args {
    /// Directory to load the world from and save it to (relative to the current directory). Created when missing.
    /// Without it, a fresh world is created and replaces the previous save in the default directory.
    save_dir: Option<PathBuf>,
}

/// Set once by `init_save_dir`, read by `save_dir`.
static SAVE_DIR: OnceLock<PathBuf> = OnceLock::new();

/// Parses the command line and remembers the save directory. Without an argument it deletes `default` and uses it,
/// so the run starts a fresh world.
///
/// Call it first in `main`, before anything reads a save: on `--help` or an invalid argument clap prints a message
/// and exits the process, which is best done before a window opens. A second call does nothing, so it cannot delete
/// the save of a running world. Panics if the old save cannot be deleted, because the new world would otherwise mix
/// with it.
pub fn init_save_dir(default: &str) {
    if SAVE_DIR.get().is_some() {
        return;
    }

    let dir = match Args::parse().save_dir {
        Some(dir) => dir,
        None => {
            match fs::remove_dir_all(default) {
                Ok(()) => {}
                Err(error) if error.kind() == io::ErrorKind::NotFound => {}
                Err(error) => panic!("Failed to delete the previous save in {default}: {error}"),
            }
            PathBuf::from(default)
        }
    };

    let _ = SAVE_DIR.set(dir);
}

/// The save directory chosen at startup.
///
/// Panics if `init_save_dir` has not run: saving to a guessed place could overwrite the wrong save.
pub fn save_dir() -> &'static Path {
    SAVE_DIR.get().expect("`init_save_dir` must be called at the start of `main`")
}
