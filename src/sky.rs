use crate::*;

use bevy::{
    pbr::{ExtendedMaterial, MaterialExtension},
    render::render_resource::AsBindGroup,
    shader::ShaderRef,
};

pub type ChunkLightMaterial = ExtendedMaterial<StandardMaterial, ChunkLightExtension>;

/// Creates a Depth32Float sun-depth image with the comparison sampler used for chunk shadows.
///
/// The sampler filters with `Linear`: each comparison tests the 2x2 texels around the lookup and blends
/// the four results (hardware comparison filtering). The chunk shader combines four such taps into a
/// smooth filter over 2x2 to 3x3 texels and thresholds it, so edges stay sharp but follow smooth lines instead of the texel grid.
/// `ClampToEdge` keeps taps that reach past the map border on the border texels.
/// Independent dimensions let startup install a 1x1 placeholder before the sun target exists.
/// Shared by the material setup and sun-shadow plugin because both bindings must use the same sampler contract.
#[cfg(since24)]
pub fn sun_depth_image(width: u32, height: u32, label: &str) -> Image {
    use bevy::asset::RenderAssetUsages;
    use bevy::image::{ImageAddressMode, ImageCompareFunction, ImageFilterMode, ImageSampler, ImageSamplerDescriptor};
    use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

    let mut image = Image::new_uninit(
        Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        TextureFormat::Depth32Float,
        RenderAssetUsages::default(),
    );
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        label: Some(label.to_owned()),
        address_mode_u: ImageAddressMode::ClampToEdge,
        address_mode_v: ImageAddressMode::ClampToEdge,
        address_mode_w: ImageAddressMode::ClampToEdge,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        mipmap_filter: ImageFilterMode::Nearest,
        compare: Some(ImageCompareFunction::GreaterEqual),
        ..ImageSamplerDescriptor::default()
    });
    image
}

/// Applies the baked block and sky light of the chunk meshes (stored in their second UV set).
/// The sky light is scaled here by the time of day, so day and night never require a remesh.
#[derive(Asset, AsBindGroup, Reflect, Debug, Clone)]
pub struct ChunkLightExtension {
    /// The brightness of the sky, from 0 (night) to 1 (day).
    // The bindings of the base material use the slots below 100
    #[uniform(100)]
    pub sun_intensity: f32,
    /// Transforms world positions into the sun camera clip space.
    ///
    /// Refreshed with the authoritative camera transform; preserves Bevy reverse Z.
    #[cfg(since24)]
    #[uniform(101)]
    pub sun_view_projection: Mat4,
    /// Persistent sun depth image and its comparison sampler.
    ///
    /// Material setup installs a compatible placeholder before the real target exists.
    #[cfg(since24)]
    #[texture(102, sample_type = "depth")]
    #[sampler(103, sampler_type = "comparison")]
    pub sun_depth_texture: Option<Handle<Image>>,
    /// Unit vector from the player towards the sun, in world space.
    ///
    /// Set together with `sun_view_projection` from the same time-of-day value, so the shader's N·L test and the
    /// shadow map always agree. Surfaces facing away from it (N·L <= 0) are shadowed without a depth comparison,
    /// which removes the acne a grazing depth test causes on slopes. Below the horizon it points downwards;
    /// `shadow_strength` is zero then anyway.
    #[cfg(since24)]
    #[uniform(104)]
    pub sun_direction: Vec3,
    /// How strongly sun shadows apply, from 0 (none) to 1 (full): [`sun_shadow_strength`] of the same time of day.
    ///
    /// The shader returns `mix(1.0, shadowed, shadow_strength)`, so shadows fade out towards the horizon.
    #[cfg(since24)]
    #[uniform(105)]
    pub shadow_strength: f32,
}

impl Default for ChunkLightExtension {
    fn default() -> Self {
        Self {
            sun_intensity: 1.0,
            #[cfg(since24)]
            sun_view_projection: Mat4::IDENTITY,
            #[cfg(since24)]
            sun_depth_texture: None,
            #[cfg(since24)]
            sun_direction: Vec3::Y,
            #[cfg(since24)]
            shadow_strength: 1.0,
        }
    }
}

impl MaterialExtension for ChunkLightExtension {
    fn fragment_shader() -> ShaderRef {
        "shaders/chunk_light.wesl".into()
    }

    #[cfg(since24)]
    fn specialize(
        _pipeline: &bevy::pbr::MaterialExtensionPipeline,
        descriptor: &mut bevy::render::render_resource::RenderPipelineDescriptor,
        _layout: &bevy::mesh::MeshVertexBufferLayoutRef,
        _key: bevy::pbr::MaterialExtensionKey<Self>,
    ) -> Result<(), bevy::render::render_resource::SpecializedMeshPipelineError> {
        descriptor.fragment.as_mut().expect("chunk light fragment shader").shader_defs.push("SUN_SHADOW_INPUTS".into());
        Ok(())
    }
}

/// The time of day, as a fraction of a full day: 0 is midnight, 0.5 is noon.
#[derive(Resource)]
pub struct TimeOfDay {
    pub fraction: f32,
    /// How many real seconds a full day takes.
    pub day_length: f32,
    pub paused: bool,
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
    pub fn sun_intensity(&self) -> f32 {
        #[cfg(until23)]
        let sun_height = -(self.fraction * std::f32::consts::TAU).cos();
        #[cfg(since24)]
        let sun_height = sun_direction(self.fraction).y;
        smoothstep(-0.15, 0.25, sun_height)
    }
}

/// How far the sun's daily orbit is tilted away from the zenith, in radians (rotation around +X).
///
/// An untilted orbit puts the noon sun straight overhead, exactly parallel to every vertical block face, and the
/// sunrise/sunset sun parallel to every floor: the worst case for shadow acne. 25° keeps noon high while no axis-aligned
/// face is ever grazed for long. Sunrise and sunset stay at +X and -X because those lie on the rotation axis.
#[cfg(since24)]
const SUN_ORBIT_TILT: f32 = 25.0_f32.to_radians();

/// Returns the unit direction from the player towards the sun for a time-of-day fraction.
///
/// The fraction wraps at one full day. Untilted, midnight (`0`) is -Y, noon (`0.5`) is +Y and the quarter-day horizon
/// points are +X/-X; the circle is then rotated by [`SUN_ORBIT_TILT`] around +X, so noon leans towards +Z and midnight
/// towards -Z. The night half is kept (the sun continues below the horizon) so the shadow camera's orbit stays
/// continuous. This is the single source of the sun direction: the sun camera, the shader's sun-direction uniform,
/// the sky brightness ([`TimeOfDay::sun_intensity`]) and the shadow fade ([`sun_shadow_strength`]) all use it. O(1):
/// one sin/cos pair plus a constant rotation.
#[cfg(since24)]
pub fn sun_direction(fraction: f32) -> Vec3 {
    let angle = fraction.rem_euclid(1.0) * std::f32::consts::TAU;
    Quat::from_rotation_x(SUN_ORBIT_TILT) * Vec3::new(angle.sin(), -angle.cos(), 0.0)
}

/// Returns the unit normal of the sun's orbit plane: +Z rotated by [`SUN_ORBIT_TILT`] around +X.
///
/// It is perpendicular to every [`sun_direction`], so it is a never-degenerate up vector for a camera looking along
/// the sunlight, at noon and midnight as well as at the horizon.
#[cfg(since24)]
pub fn sun_orbit_normal() -> Vec3 {
    Quat::from_rotation_x(SUN_ORBIT_TILT) * Vec3::Z
}

/// Sun height (about sin 15°) below which shadows start to fade out (see [`sun_shadow_strength`]).
#[cfg(since24)]
const SUN_SHADOW_FADE_START_HEIGHT: f32 = 0.26;

/// Sun height (about sin 3°) at which shadows are gone entirely, also for surfaces facing away from the sun.
#[cfg(since24)]
const SUN_SHADOW_FADE_END_HEIGHT: f32 = 0.05;

/// Returns how strongly sun shadows apply, from 0 (none) to 1 (full), for a time-of-day fraction.
///
/// A `smoothstep` of the sun height ([`sun_direction`]) from [`SUN_SHADOW_FADE_END_HEIGHT`] to
/// [`SUN_SHADOW_FADE_START_HEIGHT`]: 0 at night and just above the horizon, 1 from about 15° up, smooth and rising in
/// between. Near the horizon the sky light is dimming anyway, so dusk and dawn fall back to plain sky light like
/// chapter 23. Computed on the CPU from the same quantised fraction as the sun camera, so the fade steps together with
/// the shadow map. The shader blends `mix(1.0, shadowed, strength)`. O(1).
#[cfg(since24)]
pub fn sun_shadow_strength(fraction: f32) -> f32 {
    smoothstep(SUN_SHADOW_FADE_END_HEIGHT, SUN_SHADOW_FADE_START_HEIGHT, sun_direction(fraction).y)
}

fn smoothstep(min: f32, max: f32, x: f32) -> f32 {
    let t = ((x - min) / (max - min)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[derive(Default)]
pub struct SkyPlugin;

impl Plugin for SkyPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(MaterialPlugin::<ChunkLightMaterial>::default())
            .init_resource::<TimeOfDay>()
            .add_systems(Update, (advance_time_of_day, update_sun_intensity).chain());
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
