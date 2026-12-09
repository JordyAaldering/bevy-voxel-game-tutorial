use crate::*;

use bevy::{
    pbr::{ExtendedMaterial, MaterialExtension},
    render::render_resource::AsBindGroup,
    shader::ShaderRef,
};

pub type ChunkLightMaterial = ExtendedMaterial<StandardMaterial, ChunkLightExtension>;

/// Creates a Depth32Float sun-depth image with the comparison sampler used for chunk shadows.
///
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
}

impl Default for ChunkLightExtension {
    fn default() -> Self {
        Self {
            sun_intensity: 1.0,
            #[cfg(since24)]
            sun_view_projection: Mat4::IDENTITY,
            #[cfg(since24)]
            sun_depth_texture: None,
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
    pub fn sun_intensity(&self) -> f32 {
        let sun_height = -(self.fraction * std::f32::consts::TAU).cos();
        smoothstep(-0.15, 0.25, sun_height)
    }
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
