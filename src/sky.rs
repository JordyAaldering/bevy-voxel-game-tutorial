#[cfg(since24)]
mod sun;

#[cfg(since24)]
pub use sun::*;

use crate::{ChunkLightMaterial, ChunkMaterial, GameState};

use bevy::prelude::*;
use bevy_inspector_egui::prelude::*;

/// The time of day, as a fraction of a full day: 0 is midnight, 0.5 is noon.
///
/// `SkyPlugin` advances it, and it can be changed in the inspector, also while the game is paused. It is not saved.
///
/// Public because the sun shadows (chapter 24) follow the same `fraction`; they only read it.
#[derive(Resource, Reflect, InspectorOptions)]
#[reflect(Resource, InspectorOptions)]
pub struct TimeOfDay {
    #[inspector(min = 0.0, max = 1.0, speed = 0.001_f32)]
    pub fraction: f32,
    /// How many real seconds a full day takes. Not 0, because the time advances by a fraction of it.
    #[inspector(min = 1.0)]
    day_length: f32,
    /// Stops the time while the game goes on, for example to look at one moment of the day.
    paused: bool,
}

impl Default for TimeOfDay {
    fn default() -> Self {
        Self {
            fraction: 0.5,
            day_length: 30.0, // 20.0 * 60.0,
            paused: false,
        }
    }
}

impl TimeOfDay {
    /// The brightness of the sky, with a smooth transition around sunrise and sunset.
    ///
    /// From chapter 24 the height is the y of the tilted [`sun_direction`], so the sky darkens exactly when the
    /// shadow-casting sun sets; shadows fade out before that ([`sun_shadow_strength`]). The tilt scales the height by
    /// `cos(SUN_ORBIT_TILT)` but keeps sunrise and sunset at the same fractions (0.25 and 0.75).
    fn sun_intensity(&self) -> f32 {
        #[cfg(until23)]
        let sun_height = -(self.fraction * std::f32::consts::TAU).cos();
        #[cfg(since24)]
        let sun_height = sun_direction(self.fraction).y;
        smoothstep(-0.15, 0.25, sun_height)
    }
}

fn smoothstep(min: f32, max: f32, x: f32) -> f32 {
    let t = ((x - min) / (max - min)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Advances the [`TimeOfDay`], and gives the chunk material the matching brightness of the sky.
#[derive(Default)]
pub struct SkyPlugin;

impl Plugin for SkyPlugin {
    fn build(&self, app: &mut App) {
        // The brightness is updated in every state: the time can also be changed in the inspector while the game is
        // paused, and the sky has to match the start time before the game is playing
        app.register_type::<TimeOfDay>().init_resource::<TimeOfDay>().add_systems(
            Update,
            (advance_time_of_day.run_if(in_state(GameState::Playing)), update_sun_intensity).chain(),
        );
    }
}

fn advance_time_of_day(time: Res<Time>, mut time_of_day: ResMut<TimeOfDay>) {
    if time_of_day.paused {
        return;
    }
    let delta = time.delta_secs() / time_of_day.day_length;
    time_of_day.fraction = (time_of_day.fraction + delta).rem_euclid(1.0);
}

fn update_sun_intensity(
    time_of_day: Res<TimeOfDay>,
    chunk_material: Option<Res<ChunkMaterial>>,
    mut materials: ResMut<Assets<ChunkLightMaterial>>,
) {
    let Some(chunk_material) = chunk_material else {
        return;
    };

    let intensity = time_of_day.sun_intensity();
    // Peek first, so the material is only marked as changed when it needs to be
    let Some(material) = materials.get(&chunk_material.0) else {
        return;
    };
    if (material.extension.sun_intensity - intensity).abs() < 1e-3 {
        return;
    }

    if let Some(mut material) = materials.get_mut(&chunk_material.0) {
        material.extension.sun_intensity = intensity;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ChunkLightExtension;

    use bevy::state::app::StatesPlugin;

    /// The inspector changes the resource through reflection, so the test does too.
    #[test]
    fn changing_the_time_while_paused_updates_the_sky() {
        let mut app = App::new();
        app.add_plugins((TaskPoolPlugin::default(), StatesPlugin, AssetPlugin::default(), SkyPlugin))
            .insert_state(GameState::Paused)
            .init_resource::<Time>()
            .init_asset::<ChunkLightMaterial>();
        let material = app.world_mut().resource_mut::<Assets<ChunkLightMaterial>>().add(ChunkLightMaterial {
            base: StandardMaterial::default(),
            extension: ChunkLightExtension::default(),
        });
        app.insert_resource(ChunkMaterial(material.clone()));
        let brightness = |app: &App| {
            app.world().resource::<Assets<ChunkLightMaterial>>().get(&material).unwrap().extension.sun_intensity
        };

        app.update();
        assert_eq!(brightness(&app), 1.0);

        let registry = app.world().resource::<AppTypeRegistry>().read();
        assert!(registry.get_type_data::<ReflectResource>(std::any::TypeId::of::<TimeOfDay>()).is_some());
        drop(registry);
        let mut time_of_day = app.world_mut().resource_mut::<TimeOfDay>();
        *time_of_day.path_mut::<f32>("fraction").unwrap() = 0.0;
        app.update();
        assert_eq!(brightness(&app), 0.0);
    }
}
