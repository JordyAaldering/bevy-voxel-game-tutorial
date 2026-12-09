use crate::Player;

use bevy::asset::RenderAssetUsages;
use bevy::camera::RenderTarget;
use bevy::camera::ScalingMode;
use bevy::camera::visibility::RenderLayers;
use bevy::core_pipeline::Core3dSystems;
use bevy::core_pipeline::prepass::DepthPrepass;
use bevy::core_pipeline::schedule::Core3d;
use bevy::image::ImageCompareFunction;
use bevy::image::ImageSampler;
use bevy::image::ImageSamplerDescriptor;
use bevy::prelude::*;
use bevy::render::RenderApp;
use bevy::render::camera::ExtractedCamera;
use bevy::render::extract_resource::ExtractResource;
use bevy::render::extract_resource::ExtractResourcePlugin;
use bevy::render::render_asset::RenderAssets;
use bevy::render::render_resource::Extent3d;
use bevy::render::render_resource::Origin3d;
use bevy::render::render_resource::TexelCopyTextureInfo;
use bevy::render::render_resource::TextureAspect;
use bevy::render::render_resource::TextureDimension;
use bevy::render::render_resource::TextureFormat;
use bevy::render::renderer::RenderContext;
use bevy::render::renderer::ViewQuery;
use bevy::render::texture::GpuImage;
use bevy::render::view::ViewDepthStencilTexture;

/// Configures the chapter-24 depth-only view used to capture the world from the sun.
///
/// The orthographic view is centred on the player and limited by shadow_distance.
/// Bevy transient prepass depth is copied into a persistent square image because
/// wgpu cannot render into and sample the same depth texture in one frame. This
/// step creates no visible shadows or lighting changes.
///
/// Positive, finite values are required. Invalid values panic during plugin setup
/// rather than creating an invalid projection or GPU allocation; larger values
/// increase the covered volume or per-frame copy cost respectively.
pub struct SunShadowPlugin {
    /// Maximum distance from the player covered in either horizontal direction, in blocks.
    pub shadow_distance: f32,
    /// Width and height of both the transient depth attachment and persistent target.
    pub resolution: u32,
}

impl Default for SunShadowPlugin {
    fn default() -> Self {
        Self {
            shadow_distance: 64.0,
            resolution: 1024,
        }
    }
}

impl Plugin for SunShadowPlugin {
    fn build(&self, app: &mut App) {
        let diameter = self.shadow_distance * 2.0;
        assert!(
            self.shadow_distance.is_finite() && self.shadow_distance > 0.0 && diameter.is_finite(),
            "shadow distance must be positive and finite"
        );
        assert!(self.resolution > 0, "sun depth resolution must be positive");

        app.insert_resource(SunShadowConfig {
            shadow_distance: self.shadow_distance,
            resolution: self.resolution,
        })
        .add_plugins(ExtractResourcePlugin::<SunDepthTarget>::default())
        .add_systems(Startup, spawn_sun_shadow_view)
        .add_systems(PostUpdate, follow_player.before(TransformSystems::Propagate));

        app.get_sub_app_mut(RenderApp)
            .expect("render app should exist when SunShadowPlugin follows DefaultPlugins")
            .add_systems(Core3d, copy_sun_depth.after(Core3dSystems::Prepass).before(Core3dSystems::MainPass));
    }
}

/// Immutable values shared by the main-world setup and player-follow systems.
///
/// This keeps the public plugin as the one configuration point without exposing
/// the render target, handle, or render-world representation.
#[derive(Resource)]
struct SunShadowConfig {
    shadow_distance: f32,
    resolution: u32,
}

/// Identifies the camera whose transient depth buffer is copied.
///
/// Its render layer keeps ordinary chapter geometry out of this bootstrap view.
/// Main-world queries use this marker, while render-world selection stays private
/// to the camera order documented in copy_sun_depth.
#[derive(Component)]
struct SunShadowCamera;

/// Owns the sampleable copy of the sun camera's current-frame depth.
///
/// Extraction clones only the asset handle. The resolution bounds each GPU copy
/// to the matching transient viewport; the handle remains private until sampling
/// is introduced in a later step.
#[derive(Clone, Resource)]
struct SunDepthTarget {
    handle: Handle<Image>,
    resolution: u32,
}

impl ExtractResource<RenderApp> for SunDepthTarget {
    type Source = Self;

    fn extract_resource(source: &Self::Source) -> Self {
        source.clone()
    }
}

/// Creates the persistent depth image and the orthographic depth-only camera.
///
/// RenderTarget::None is intentional: Camera3d image targets normally provide a
/// color attachment, while this view uses Bevy's internal depth attachment only.
/// The bootstrap transform points straight down from above the origin; PostUpdate
/// recentres it on the player before rendering. Later time-of-day rotation is not
/// mixed into this setup.
fn spawn_sun_shadow_view(mut commands: Commands, mut images: ResMut<Assets<Image>>, config: Res<SunShadowConfig>) {
    let extent = Extent3d {
        width: config.resolution,
        height: config.resolution,
        depth_or_array_layers: 1,
    };
    let mut depth_image =
        Image::new_uninit(extent, TextureDimension::D2, TextureFormat::Depth32Float, RenderAssetUsages::default());
    depth_image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        label: Some("sun shadow depth image sampler".to_owned()),
        compare: Some(ImageCompareFunction::Always),
        ..ImageSamplerDescriptor::default()
    });

    let handle = images.add(depth_image);
    commands.insert_resource(SunDepthTarget {
        handle,
        resolution: config.resolution,
    });

    let diameter = config.shadow_distance * 2.0;
    commands.spawn((
        Camera3d::default(),
        SunShadowCamera,
        Transform::from_xyz(0.0, config.shadow_distance, 0.0).looking_at(Vec3::ZERO, Vec3::NEG_Z),
        Projection::Orthographic(OrthographicProjection {
            near: 0.0,
            far: diameter,
            scaling_mode: ScalingMode::Fixed {
                width: diameter,
                height: diameter,
            },
            ..OrthographicProjection::default_3d()
        }),
        Camera {
            order: -1,
            ..Camera::default()
        },
        RenderTarget::None {
            size: UVec2::splat(config.resolution),
        },
        Msaa::Off,
        DepthPrepass,
        RenderLayers::layer(1),
    ));
}

/// Moves the sun view with the player root while preserving its fixed rotation.
///
/// Querying Player rather than PlayerCamera excludes the eye offset and look
/// direction. Running before transform propagation ensures render extraction sees
/// the updated GlobalTransform in the same frame. The O(1) translation follows
/// gameplay motion; time-of-day rotation is deliberately deferred to a later step.
fn follow_player(
    player: Single<&Transform, With<Player>>,
    mut sun_camera: Single<&mut Transform, (With<SunShadowCamera>, Without<Player>)>,
    config: Res<SunShadowConfig>,
) {
    sun_camera.translation = player.translation + Vec3::Y * config.shadow_distance;
}

/// Copies only the sun camera's transient prepass depth into the persistent image.
///
/// This runs after depth prepass generation and before the main pass. Negative
/// camera order isolates the sun view in the render world so ordinary cameras
/// cannot supply the source texture. The full configured square is copied once
/// per frame after its GPU image becomes available, which can take one frame.
fn copy_sun_depth(
    view: ViewQuery<(&ExtractedCamera, &ViewDepthStencilTexture)>,
    target: Option<Res<SunDepthTarget>>,
    images: Res<RenderAssets<GpuImage>>,
    mut render_context: RenderContext,
) {
    let Some(target) = target else {
        return;
    };

    let (camera, source) = view.into_inner();
    if camera.order >= 0 {
        return;
    }

    let Some(destination) = images.get(target.handle.id()) else {
        return;
    };

    let command_encoder = render_context.command_encoder();
    command_encoder.push_debug_group("copy sun shadow depth");
    command_encoder.copy_texture_to_texture(
        TexelCopyTextureInfo {
            texture: source.texture(),
            mip_level: 0,
            origin: Origin3d::ZERO,
            aspect: TextureAspect::All,
        },
        TexelCopyTextureInfo {
            texture: &destination.texture,
            mip_level: 0,
            origin: Origin3d::ZERO,
            aspect: TextureAspect::All,
        },
        Extent3d {
            width: target.resolution,
            height: target.resolution,
            depth_or_array_layers: 1,
        },
    );
    command_encoder.pop_debug_group();
}
