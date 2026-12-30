pub use input_settings::InputSettings;

use bevy::prelude::*;

/// Inserts the [`InputSettings`]. Since chapter 14 it loads them from a file, and saves them when the game exits.
#[derive(Default)]
pub struct SettingsPlugin;

impl Plugin for SettingsPlugin {
    fn build(&self, app: &mut App) {
        app.register_type::<InputSettings>();

        app.insert_resource(
            #[cfg(until13)]
            InputSettings::default(),
            #[cfg(since14)]
            InputSettings::load(),
        );

        #[cfg(since14)]
        app.add_systems(Last, (save_on_exit.in_set(bevy::app::OnAppExitSystems),));
    }
}

#[cfg(since14)]
fn save_on_exit(mut exits: MessageReader<AppExit>, input_settings: Res<InputSettings>) {
    if exits.read().next().is_none() {
        return;
    }

    input_settings.save();
}

mod input_settings {
    use better_default::Default;
    use bevy::prelude::*;
    use bevy_inspector_egui::prelude::*;

    /// The settings of mouse and keyboard. Public because the player input reads them, and the inspector of
    /// chapters 2 and 3 shows them.
    #[derive(Default, Resource, Reflect, InspectorOptions, serde::Serialize, serde::Deserialize)]
    #[reflect(Resource, InspectorOptions)]
    #[serde(default)]
    pub struct InputSettings {
        #[default(0.0025)]
        #[inspector(min = 0.0001, max = 0.01)]
        pub mouse_sensitivity: f32,
        /// Spectator flight speed in blocks per second. Read by `move_spectator`.
        #[cfg(until06)]
        #[default(15.0)]
        #[inspector(min = 0.1, max = 20.0)]
        pub move_speed: f32,
    }

    #[cfg(since14)]
    impl InputSettings {
        const DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/savedata/settings");

        fn path() -> std::path::PathBuf {
            std::path::Path::new(Self::DIR).join("camera.toml")
        }

        pub(super) fn save(&self) {
            let result = toml::to_string_pretty(self)
                .map_err(|e| e.to_string())
                .and_then(|toml| crate::write_atomic(&Self::path(), toml.as_bytes()).map_err(|e| e.to_string()));
            if let Err(error) = result {
                error!("Failed to save camera settings: {error}");
            }
        }

        /// Falls back to the defaults if the file is missing or invalid.
        pub(super) fn load() -> Self {
            use std::{fs, io};

            let toml = match fs::read_to_string(Self::path()) {
                Ok(toml) => toml,
                Err(error) if error.kind() == io::ErrorKind::NotFound => return Self::default(),
                Err(error) => {
                    error!("Failed to read camera.toml: {error}");
                    return Self::default();
                }
            };

            toml::from_str(&toml).unwrap_or_else(|error| {
                error!("Failed to parse camera.toml: {error}");
                Self::default()
            })
        }
    }

    /// Camera settings must survive the TOML representation used by save and load.
    #[cfg(all(test, since14))]
    #[test]
    fn camera_settings_round_trip_toml() {
        assert_eq!(
            InputSettings::path(),
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("savedata/settings/camera.toml")
        );
        let settings = InputSettings {
            mouse_sensitivity: 0.0075,
            ..Default::default()
        };
        let toml = toml::to_string_pretty(&settings).unwrap();
        let decoded: InputSettings = toml::from_str(&toml).unwrap();
        assert_eq!(decoded.mouse_sensitivity, settings.mouse_sensitivity);
    }
}
