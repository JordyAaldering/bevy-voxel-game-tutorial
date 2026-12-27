//! Saving: the global world state in `world.bin`, and the file writing that every save uses.
//!
//! Introduced in chapter 14. This root is a plain module for everything that loads or saves; [`SavePlugin`] sets the
//! save directory at startup and saves the world on exit. Chunks save themselves (`ChunkData::save`), and the location
//! of the files comes from `save_dir.rs`.

mod plugin;

pub use plugin::SavePlugin;

use crate::save_dir;

use std::{
    fs, io,
    path::{Path, PathBuf},
};

use bevy::prelude::*;

/// Global world state, stored in `world.bin`: where the player was, and where they were looking.
///
/// Saved by [`SavePlugin`] on exit and loaded when the player spawns. The fields are plain arrays, so the format does
/// not depend on Bevy's types. The file has no version: changing a field makes existing saves unreadable.
#[derive(wincode::SchemaWrite, wincode::SchemaRead)]
pub struct WorldSave {
    pub player_position: [f32; 3],
    pub player_rotation: [f32; 4],
    pub camera_rotation: [f32; 4],
}

impl WorldSave {
    fn path() -> PathBuf {
        save_dir().join("world.bin")
    }

    /// Replaces `world.bin`. Failure is only logged, because this runs while the game is closing.
    fn save(&self) {
        let result = wincode::serialize(self)
            .map_err(|e| e.to_string())
            .and_then(|bytes| write_atomic(&Self::path(), &bytes).map_err(|e| e.to_string()));
        if let Err(error) = result {
            error!("Failed to save world: {error}");
        }
    }

    /// Returns `None` if the world has not been saved yet, or if the file could not be read or decoded.
    pub fn load() -> Option<Self> {
        let bytes = fs::read(Self::path()).ok()?;
        wincode::deserialize(&bytes).inspect_err(|e| error!("Failed to decode world.bin: {e}")).ok()
    }
}

/// Writes to a temporary file first, so a crash cannot leave a half-written save. Creates missing directories.
///
/// The temporary file has the same name with the extension `tmp`, so two files that only differ in their extension must
/// not be written at the same time.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("tmp");
    fs::write(&tmp, bytes)?;
    fs::rename(tmp, path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::save_dir::TestSaveDir;

    #[test]
    fn the_world_save_survives_a_round_trip() {
        let dir = TestSaveDir::new();
        assert!(WorldSave::load().is_none());

        WorldSave {
            player_position: [-1.5, 20.25, 3.0e6],
            player_rotation: [0.0, 1.0, 0.0, 0.0],
            camera_rotation: [-0.5, 0.0, 0.0, 0.75],
        }
        .save();
        let loaded = WorldSave::load().unwrap();
        assert_eq!(loaded.player_position, [-1.5, 20.25, 3.0e6]);
        assert_eq!(loaded.player_rotation, [0.0, 1.0, 0.0, 0.0]);
        assert_eq!(loaded.camera_rotation, [-0.5, 0.0, 0.0, 0.75]);
        // The temporary file is gone
        assert_eq!(dir.files(), ["world.bin"]);

        fs::write(dir.path().join("world.bin"), [1, 2, 3]).unwrap();
        assert!(WorldSave::load().is_none());
    }

    #[test]
    fn writing_creates_missing_directories() {
        let dir = TestSaveDir::new();
        let path = dir.path().join("a/b/file.json");
        write_atomic(&path, b"old and longer").unwrap();
        write_atomic(&path, b"new").unwrap();
        assert_eq!(fs::read(path).unwrap(), b"new");
    }
}
