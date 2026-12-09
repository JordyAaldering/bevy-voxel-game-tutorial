use crate::sky::ChunkLightMaterial;
use crate::sky::TimeOfDay;
use crate::voxel_world::ChunkMaterial;
use crate::{PlacedMesh, Player};

use bevy::camera::RenderTarget;
use bevy::camera::ScalingMode;
use bevy::camera::visibility::{RenderLayers, VisibilitySystems};
use bevy::core_pipeline::Core3dSystems;
use bevy::core_pipeline::prepass::DepthPrepass;
use bevy::core_pipeline::schedule::Core3d;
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
        .add_systems(
            PostUpdate,
            (
                follow_player.before(TransformSystems::Propagate),
                sync_sun_shadow_casters.before(VisibilitySystems::CheckVisibility),
            ),
        );

        app.get_sub_app_mut(RenderApp)
            .expect("render app should exist when SunShadowPlugin follows DefaultPlugins")
            .add_systems(Core3d, copy_sun_depth.after(Core3dSystems::Prepass).before(Core3dSystems::MainPass));
    }
}

/// Marks a hierarchy whose meshes also cast shadows in the sun view.
///
/// Render layers belong to individual entities and are not inherited, so the
/// sync system tags every current or subsequently spawned [`Mesh3d`] below the
/// marker. Ordinary rendering on layer 0 is preserved, including any unrelated
/// layers already assigned to a mesh. Removing the marker is intentionally not
/// an automatic rollback operation; a hierarchy must be despawned or explicitly
/// retagged if it should leave the sun view.
#[derive(Component)]
pub struct SunShadowCaster;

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
/// Layer 1 is the explicit caster layer: chunk meshes join it directly, and
/// meshes below a [`SunShadowCaster`] are tagged as their scenes finish loading.
/// Main-world queries use this marker, while render-world selection stays
/// private to the camera order documented in copy_sun_depth.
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
/// Direct RenderLayers 0+1 membership on chunk mesh children lets this layer-1
/// camera render the same handles as the ordinary view without copying geometry.
/// The bootstrap transform uses noon above the origin; PostUpdate replaces it
/// with the player-centred time-of-day orbit before rendering.
fn spawn_sun_shadow_view(mut commands: Commands, mut images: ResMut<Assets<Image>>, config: Res<SunShadowConfig>) {
    let handle =
        images.add(crate::sky::sun_depth_image(config.resolution, config.resolution, "sun shadow depth image sampler"));
    commands.insert_resource(SunDepthTarget {
        handle,
        resolution: config.resolution,
    });

    let diameter = config.shadow_distance * 2.0;
    commands.spawn((
        Camera3d::default(),
        SunShadowCamera,
        Transform::from_xyz(0.0, config.shadow_distance, 0.0).looking_at(Vec3::ZERO, Vec3::Z),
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
/// Returns the sun's direction away from the player for a time-of-day fraction.
///
/// The fraction wraps at one full day. Midnight (`0`) is -Y, noon (`0.5`) is +Y,
/// and the quarter-day horizon points use +X/-X. Keeping the signed night half
/// gives the camera a continuous orbit, at O(1) cost.
fn sun_from_player(fraction: f32) -> Vec3 {
    let angle = fraction.rem_euclid(1.0) * std::f32::consts::TAU;
    Vec3::new(angle.sin(), -angle.cos(), 0.0)
}

/// Builds a sun camera transform one shadow distance from and aimed at `player`.
///
/// The fixed +Z camera up is perpendicular to the x-y orbit, avoiding a
/// singular rotation at noon and midnight. The existing orthographic near/far
/// range covers one distance on either side of the target.
fn sun_camera_transform(player: Vec3, fraction: f32, shadow_distance: f32) -> Transform {
    let camera = player + shadow_distance * sun_from_player(fraction);
    Transform::from_translation(camera).looking_at(player, Vec3::Z)
}

/// Moves and rotates the sun view around the player root for the current time.
///
/// Querying Player rather than PlayerCamera excludes the eye offset and look
/// direction. Running before transform propagation ensures render extraction sees
/// the complete updated GlobalTransform in the same frame. The orbit also
/// continues below the horizon at night, matching TimeOfDay's signed sun height.
fn follow_player(
    player: Single<&Transform, With<Player>>,
    mut sun_camera: Single<(&mut Transform, &Projection), (With<SunShadowCamera>, Without<Player>)>,
    config: Res<SunShadowConfig>,
    time_of_day: Res<TimeOfDay>,
    depth_target: Res<SunDepthTarget>,
    chunk_material: Res<ChunkMaterial>,
    mut materials: ResMut<Assets<ChunkLightMaterial>>,
) {
    let (camera_transform, camera_projection) = &mut *sun_camera;
    **camera_transform = sun_camera_transform(player.translation, time_of_day.fraction, config.shadow_distance);
    let view_projection = sun_view_projection(camera_transform, camera_projection);

    let Some(material) = materials.get(&chunk_material.0) else {
        return;
    };
    if !sun_material_inputs_changed(material, &depth_target.handle, view_projection) {
        return;
    }
    if let Some(mut material) = materials.get_mut(&chunk_material.0) {
        material.extension.sun_depth_texture = Some(depth_target.handle.clone());
        material.extension.sun_view_projection = view_projection;
    }
}

/// Converts a camera transform and projection into clip space without changing Bevy's reverse-Z matrix.
///
/// The local transform is authoritative here, avoiding a frame of transform-propagation lag.
fn sun_view_projection(transform: &Transform, projection: &Projection) -> Mat4 {
    projection.get_clip_from_view() * transform.to_matrix().inverse()
}

/// Returns whether the sun handle or view-projection matrix requires a material update.
///
/// Exact comparison prevents unnecessary material invalidation while the orbit is unchanged.
fn sun_material_inputs_changed(
    material: &ChunkLightMaterial,
    depth_handle: &Handle<Image>,
    view_projection: Mat4,
) -> bool {
    material.extension.sun_depth_texture.as_ref() != Some(depth_handle)
        || material.extension.sun_view_projection != view_projection
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::sky::ChunkLightExtension;

    const EPSILON: f32 = 1e-5;

    fn assert_vec3_approx(actual: Vec3, expected: Vec3) {
        assert!((actual - expected).length() <= EPSILON, "expected {expected:?}, got {actual:?}");
    }

    #[test]
    fn sun_orbit_has_expected_cardinal_directions() {
        assert_vec3_approx(sun_from_player(0.0), Vec3::NEG_Y);
        assert_vec3_approx(sun_from_player(0.25), Vec3::X);
        assert_vec3_approx(sun_from_player(0.5), Vec3::Y);
        assert_vec3_approx(sun_from_player(0.75), Vec3::NEG_X);
    }

    #[test]
    fn equivalent_wrapped_fractions_match() {
        for fraction in [-2.0, -1.0, 0.0, 1.0, 2.0] {
            assert_vec3_approx(sun_from_player(fraction), Vec3::NEG_Y);
        }
    }

    #[test]
    fn sun_camera_orbits_player_and_looks_along_sunlight() {
        let player = Vec3::new(12.0, -3.0, 7.0);
        let distance = 64.0;

        for fraction in [0.0, 0.25, 0.5, 0.75] {
            let transform = sun_camera_transform(player, fraction, distance);
            let direction = sun_from_player(fraction);
            assert_vec3_approx(transform.translation, player + distance * direction);

            let forward = transform.rotation * Vec3::NEG_Z;
            assert_vec3_approx(forward, -direction);
            assert_vec3_approx(transform.rotation * Vec3::Y, Vec3::Z);
        }
    }

    #[test]
    fn noon_and_midnight_rotations_are_finite_and_non_degenerate() {
        for fraction in [0.0, 0.5] {
            let transform = sun_camera_transform(Vec3::ZERO, fraction, 64.0);
            assert!(transform.rotation.is_finite());
            assert!((transform.rotation.length() - 1.0).abs() <= EPSILON);
        }
    }

    #[test]
    fn sun_matrix_places_player_at_reverse_z_midpoint() {
        let player = Vec3::new(12.0, -3.0, 7.0);
        let projection = Projection::Orthographic(OrthographicProjection {
            near: 0.0,
            far: 128.0,
            area: Rect::from_center_half_size(Vec2::ZERO, Vec2::splat(64.0)),
            ..OrthographicProjection::default_3d()
        });
        let matrix = sun_view_projection(&sun_camera_transform(player, 0.5, 64.0), &projection);

        assert_vec3_approx(matrix.project_point3(player), Vec3::new(0.0, 0.0, 0.5));
        assert!(matrix.project_point3(player + Vec3::Y * 32.0).z > 0.5);
        assert!(matrix.project_point3(player - Vec3::Y * 32.0).z < 0.5);
    }

    #[test]
    fn noon_sun_matrix_uses_cardinal_transform() {
        let player = Vec3::new(4.0, 5.0, 6.0);
        let projection = Projection::Orthographic(OrthographicProjection {
            near: 0.0,
            far: 128.0,
            area: Rect::from_center_half_size(Vec2::ZERO, Vec2::splat(64.0)),
            ..OrthographicProjection::default_3d()
        });
        let matrix = sun_view_projection(&sun_camera_transform(player, 0.5, 64.0), &projection);

        assert_vec3_approx(matrix.project_point3(player), Vec3::new(0.0, 0.0, 0.5));
        assert!(matrix.project_point3(player + Vec3::Y).z > 0.5);
    }

    #[test]
    fn unchanged_sun_inputs_do_not_request_material_update() {
        let handle = Handle::<Image>::default();
        let material = ChunkLightMaterial {
            base: StandardMaterial::default(),
            extension: ChunkLightExtension {
                sun_view_projection: Mat4::IDENTITY,
                sun_depth_texture: Some(handle.clone()),
                ..ChunkLightExtension::default()
            },
        };

        assert!(!sun_material_inputs_changed(&material, &handle, Mat4::IDENTITY));
        assert!(sun_material_inputs_changed(&material, &handle, Mat4::ZERO));
    }

    #[test]
    fn sun_shadow_layers_preserve_existing_layers() {
        let layers = sun_shadow_layers(Some(&RenderLayers::layer(7)));
        assert!(layers.intersects(&RenderLayers::layer(0)));
        assert!(layers.intersects(&RenderLayers::layer(1)));
        assert!(layers.intersects(&RenderLayers::layer(7)));
    }

    #[test]
    fn sync_tags_current_and_late_marked_descendant_meshes() {
        let mut app = App::new();
        app.add_systems(Update, sync_sun_shadow_casters);

        let root = app.world_mut().spawn(SunShadowCaster).id();
        let current = app.world_mut().spawn((Mesh3d::default(), ChildOf(root))).id();
        let unmarked = app.world_mut().spawn(Mesh3d::default()).id();
        app.update();

        assert!(app.world().get::<RenderLayers>(current).is_some_and(|layers| {
            layers.intersects(&RenderLayers::layer(0)) && layers.intersects(&RenderLayers::layer(1))
        }));
        assert!(app.world().get::<RenderLayers>(unmarked).is_none());

        let late = app.world_mut().spawn((Mesh3d::default(), ChildOf(root))).id();
        app.update();
        assert!(app.world().get::<RenderLayers>(late).is_some_and(|layers| {
            layers.intersects(&RenderLayers::layer(0)) && layers.intersects(&RenderLayers::layer(1))
        }));
    }

    #[test]
    fn adding_marker_tags_an_existing_hierarchy() {
        let mut app = App::new();
        app.add_systems(Update, sync_sun_shadow_casters);

        let root = app.world_mut().spawn_empty().id();
        let child = app.world_mut().spawn(ChildOf(root)).id();
        let mesh = app.world_mut().spawn((Mesh3d::default(), ChildOf(child))).id();
        app.world_mut().entity_mut(root).insert(SunShadowCaster);
        app.update();

        let layers = app.world().get::<RenderLayers>(mesh).unwrap();
        assert!(layers.intersects(&RenderLayers::layer(0)));
        assert!(layers.intersects(&RenderLayers::layer(1)));
    }
}

/// Adds the ordinary and sun-view layers while preserving unrelated render layers.
fn sun_shadow_layers(layers: Option<&RenderLayers>) -> RenderLayers {
    layers.cloned().unwrap_or_default().with(0).with(1)
}

/// Adds current and late-spawned meshes of marked hierarchies to the sun view.
///
/// Bevy spawns glTF scenes asynchronously beneath `WorldAssetRoot`, and render
/// layers are not inherited. The newly-added mesh pass catches ordinary and
/// scene descendants, while the newly-added marker pass handles a marker placed
/// on an already-loaded hierarchy. Both passes run before visibility is checked.
fn sync_sun_shadow_casters(
    mut commands: Commands,
    added_meshes: Query<Entity, Added<Mesh3d>>,
    added_casters: Query<Entity, Or<(Added<SunShadowCaster>, Added<PlacedMesh>)>>,
    casters: Query<(), Or<(With<SunShadowCaster>, With<PlacedMesh>)>>,
    meshes: Query<(), With<Mesh3d>>,
    parents: Query<&ChildOf>,
    children: Query<&Children>,
    layers: Query<&RenderLayers>,
) {
    for mesh in &added_meshes {
        if has_sun_shadow_ancestor(mesh, &casters, &parents) {
            let new_layers = sun_shadow_layers(layers.get(mesh).ok());
            commands.entity(mesh).insert(new_layers);
        }
    }

    for root in &added_casters {
        let mut pending: Vec<Entity> = vec![root];
        while let Some(entity) = pending.pop() {
            if meshes.contains(entity) {
                let new_layers = sun_shadow_layers(layers.get(entity).ok());
                commands.entity(entity).insert(new_layers);
            }

            if let Ok(children) = children.get(entity) {
                for child in children.iter() {
                    pending.push(child);
                }
            }
        }
    }
}

/// Whether `entity` or one of its ancestors opts a hierarchy into sun shadows.
fn has_sun_shadow_ancestor(
    entity: Entity,
    casters: &Query<(), Or<(With<SunShadowCaster>, With<PlacedMesh>)>>,
    parents: &Query<&ChildOf>,
) -> bool {
    let mut current = entity;
    loop {
        if casters.contains(current) {
            return true;
        }

        let Ok(parent) = parents.get(current) else {
            return false;
        };
        current = parent.0;
    }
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
