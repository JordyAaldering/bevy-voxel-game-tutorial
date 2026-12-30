//! The directory the world is loaded from and saved to, optionally chosen on the command line.
//!
//! Introduced in chapter 14 with saving. `SavePlugin`, the first plugin (or the `main` of the structure editor), calls
//! `init_save_dir` once; every save path (chunk files, `world.bin`, `world.toml`) is then built from `save_dir()`.
//!
//! - With a directory argument, the world in it is loaded and saved back there, so a run continues where the last
//!   one with the same directory stopped. `scripts/run-chapter.sh` passes `savedata/chapterNN`, one per chapter,
//!   because chapters cannot read each other's chunk files.
//! - Without one, every run starts a fresh world: the binary's default directory is deleted first and the new world
//!   is saved there, replacing the previous one. That includes an edited `world.toml`, which is recreated with the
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
/// Call it before any other plugin is added, and so before anything reads a save: on `--help` or an invalid argument
/// clap prints a message and exits the process, which is best done before a window opens. A second call does nothing,
/// so it cannot delete the save of a running world. Panics if the old save cannot be deleted, because the new world
/// would otherwise mix with it.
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
    SAVE_DIR.get().expect("`init_save_dir` must be called first: is `SavePlugin` the first plugin?")
}

/// A save directory for one test, in the temporary directory of the system. It is empty at the start, and removed when
/// this value is dropped, also when the test fails.
///
/// `save_dir()` is one path for the whole process, while tests run at the same time in several threads. So all tests
/// share the path, and wait here until the test before them is done. The path has the process id in it, because
/// `cargo test` can run at the same time for several chapters.
#[cfg(test)]
pub struct TestSaveDir(#[allow(dead_code, reason = "only keeps the lock")] std::sync::MutexGuard<'static, ()>);

#[cfg(test)]
impl TestSaveDir {
    pub fn new() -> Self {
        static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

        // A failed test poisons the lock, but its directory is gone, so the next test can go on
        let lock = LOCK.lock().unwrap_or_else(|error| error.into_inner());
        let name = format!("voxel-test-{}", std::process::id());
        let dir = SAVE_DIR.get_or_init(|| std::env::temp_dir().join(&name));
        // Never delete a directory that somebody else chose
        assert!(dir.ends_with(&name), "the save directory was set before the test");
        fs::create_dir_all(dir).unwrap();
        Self(lock)
    }

    pub fn path(&self) -> &'static Path {
        save_dir()
    }

    /// The names of the files in the directory, sorted.
    pub fn files(&self) -> Vec<String> {
        let mut names: Vec<_> =
            fs::read_dir(self.path()).unwrap().map(|entry| entry.unwrap().file_name().into_string().unwrap()).collect();
        names.sort();
        names
    }
}

#[cfg(test)]
impl Drop for TestSaveDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(self.path());
    }
}
