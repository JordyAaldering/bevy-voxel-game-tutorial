use crate::sky::ChunkLightMaterial;
use crate::sky::TimeOfDay;
use crate::sky::{sun_direction, sun_orbit_normal, sun_shadow_strength};
use crate::voxel_world::ChunkMaterial;
use crate::{PlacedMesh, Player};

use better_default::Default;
use bevy::{
    camera::RenderTarget,
    camera::ScalingMode,
    camera::visibility::{RenderLayers, VisibilitySystems},
    core_pipeline::Core3dSystems,
    core_pipeline::prepass::DepthPrepass,
    core_pipeline::schedule::Core3d,
    prelude::*,
    render::RenderApp,
    render::camera::ExtractedCamera,
    render::extract_resource::ExtractResource,
    render::extract_resource::ExtractResourcePlugin,
    render::render_asset::RenderAssets,
    render::render_resource::Extent3d,
    render::render_resource::Origin3d,
    render::render_resource::TexelCopyTextureInfo,
    render::render_resource::TextureAspect,
    render::renderer::RenderContext,
    render::renderer::ViewQuery,
    render::texture::GpuImage,
    render::view::ViewDepthStencilTexture,
};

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
#[derive(Default)]
pub struct SunShadowPlugin {
    /// Maximum distance from the player covered in either horizontal direction, in blocks.
    #[default(128.0)]
    pub shadow_distance: f32,
    /// Width and height of both the transient depth attachment and persistent target.
    #[default(2048)]
    pub resolution: u32,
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

impl SunShadowConfig {
    /// The width of one shadow-map texel in world units (blocks): the map's footprint divided by its resolution.
    ///
    /// The orthographic view is `2 * shadow_distance` wide, so 256 blocks over 2048 texels gives 0.125 blocks. Used to
    /// snap the sun camera to whole texels ([`snap_to_texels`]); the shader derives the same value from the matrix.
    fn texel_size(&self) -> f32 {
        2.0 * self.shadow_distance / self.resolution as f32
    }
}

/// How far the sun moves along its orbit between two shadow updates, in degrees.
///
/// The sun camera and the shader's sun direction only follow the time of day in steps of this size, so shadow edges
/// stay put and jump by a small amount now and then instead of crawling every frame. 0.25° (1440 steps per day) moves
/// the shadow of a caster up to about 28 blocks tall by less than one 0.125-block texel per step around noon (more near
/// the horizon, where shadows are long). The sky brightness keeps the smooth fraction.
const SUN_ANGLE_STEP_DEGREES: f32 = 0.25;

/// Rounds a time-of-day fraction to the nearest whole [`SUN_ANGLE_STEP_DEGREES`] of orbit.
///
/// Every fraction within half a step of a step centre maps to exactly the same value, so the sun inputs (and with them
/// the material) change only when a step boundary is crossed. The result may be `1.0` just before midnight, which
/// [`sun_direction`] wraps to `0.0`. O(1).
fn quantise_sun_fraction(fraction: f32) -> f32 {
    let steps_per_day = 360.0 / SUN_ANGLE_STEP_DEGREES;
    (fraction * steps_per_day).round() / steps_per_day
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
/// Returns the sun camera's rotation for a time-of-day fraction: looking along the sunlight (towards `-sun_direction`).
///
/// The up vector is the orbit normal ([`sun_orbit_normal`]), which is perpendicular to every sun direction, so the
/// rotation is never singular (noon and midnight included). Depends only on the fraction, so [`snap_to_texels`] can
/// use it before the camera position is known.
fn sun_camera_rotation(fraction: f32) -> Quat {
    Transform::IDENTITY.looking_to(-sun_direction(fraction), sun_orbit_normal()).rotation
}

/// Snaps `point` to the shadow map's texel grid: right/up components in the camera basis become whole texels and the
/// component along the sunlight becomes whole blocks.
///
/// The point is rotated into the camera's frame (`rotation` is the camera rotation), its x (right) and y (up)
/// coordinates are rounded to multiples of `texel_size`, its z (view direction) coordinate is rounded to a whole block,
/// and the result is rotated back. Centring the camera on a snapped point makes every texel cover the same world area
/// from frame to frame, so shadow edges do not crawl while the player walks. Rounding z is harmless: an orthographic
/// view does not change with distance, only the depth range shifts, by at most half a block (well inside the
/// ±`shadow_distance` range). It means the camera, and with it the sun matrix, only changes when the player crosses a
/// texel or a block along the sunlight, so the material is not rewritten every frame. Right/up move by at most half a
/// texel, z by at most half a block, and snapping an already snapped point changes nothing (up to float rounding). O(1).
fn snap_to_texels(point: Vec3, rotation: Quat, texel_size: f32) -> Vec3 {
    let local = rotation.inverse() * point;
    let snapped = Vec3::new(
        (local.x / texel_size).round() * texel_size,
        (local.y / texel_size).round() * texel_size,
        local.z.round(),
    );
    rotation * snapped
}

/// Builds a sun camera transform one shadow distance from and aimed at `target`.
///
/// The camera sits along [`sun_direction`] with [`sun_camera_rotation`]. The existing orthographic near/far range
/// covers one distance on either side of the target. Callers pass a texel-snapped target ([`snap_to_texels`]) and a
/// quantised fraction ([`quantise_sun_fraction`]) for a stable shadow map; this function does neither itself.
fn sun_camera_transform(target: Vec3, fraction: f32, shadow_distance: f32) -> Transform {
    Transform {
        translation: target + shadow_distance * sun_direction(fraction),
        rotation: sun_camera_rotation(fraction),
        ..Transform::IDENTITY
    }
}

/// Moves and rotates the sun view around the player root for the current time.
///
/// Querying Player rather than PlayerCamera excludes the eye offset and look
/// direction. Running before transform propagation ensures render extraction sees
/// the complete updated GlobalTransform in the same frame. The orbit also
/// continues below the horizon at night, matching TimeOfDay's signed sun height;
/// a shadow strength of 0 hides the shadows then.
/// For a stable shadow map the time of day is quantised ([`quantise_sun_fraction`])
/// and the camera centre is snapped to whole texels ([`snap_to_texels`]); the same
/// quantised fraction feeds the sun-direction uniform (so N·L and the map agree)
/// and the shadow-strength uniform.
/// Because both inputs only change in steps (the centre's component along the
/// sunlight is rounded to whole blocks), the material is rewritten only when the
/// player crosses a texel or block or the sun crosses a step, not every frame.
fn follow_player(
    player: Single<&Transform, With<Player>>,
    mut sun_camera: Single<(&mut Transform, &Projection), (With<SunShadowCamera>, Without<Player>)>,
    config: Res<SunShadowConfig>,
    time_of_day: Res<TimeOfDay>,
    depth_target: Res<SunDepthTarget>,
    chunk_material: Res<ChunkMaterial>,
    mut materials: ResMut<Assets<ChunkLightMaterial>>,
) {
    let fraction = quantise_sun_fraction(time_of_day.fraction);
    let target = snap_to_texels(player.translation, sun_camera_rotation(fraction), config.texel_size());
    let (camera_transform, camera_projection) = &mut *sun_camera;
    **camera_transform = sun_camera_transform(target, fraction, config.shadow_distance);
    let view_projection = sun_view_projection(camera_transform, camera_projection);
    let sun_direction = sun_direction(fraction);
    let shadow_strength = sun_shadow_strength(fraction);

    let Some(material) = materials.get(&chunk_material.0) else {
        return;
    };
    if !sun_material_inputs_changed(material, &depth_target.handle, view_projection, sun_direction, shadow_strength) {
        return;
    }
    if let Some(mut material) = materials.get_mut(&chunk_material.0) {
        material.extension.sun_depth_texture = Some(depth_target.handle.clone());
        material.extension.sun_view_projection = view_projection;
        material.extension.sun_direction = sun_direction;
        material.extension.shadow_strength = shadow_strength;
    }
}

/// Converts a camera transform and projection into clip space without changing Bevy's reverse-Z matrix.
///
/// The local transform is authoritative here, avoiding a frame of transform-propagation lag.
fn sun_view_projection(transform: &Transform, projection: &Projection) -> Mat4 {
    projection.get_clip_from_view() * transform.to_matrix().inverse()
}

/// Returns whether the sun handle, view-projection matrix, sun direction or shadow strength requires a material
/// update.
///
/// Exact comparison prevents unnecessary material invalidation while the orbit is unchanged. Each input is checked
/// separately, so a change in one can never leave the shader with a stale other.
fn sun_material_inputs_changed(
    material: &ChunkLightMaterial,
    depth_handle: &Handle<Image>,
    view_projection: Mat4,
    sun_direction: Vec3,
    shadow_strength: f32,
) -> bool {
    material.extension.sun_depth_texture.as_ref() != Some(depth_handle)
        || material.extension.sun_view_projection != view_projection
        || material.extension.sun_direction != sun_direction
        || material.extension.shadow_strength != shadow_strength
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
    fn sun_orbit_has_expected_tilted_directions() {
        let (sin_tilt, cos_tilt) = 25.0_f32.to_radians().sin_cos();
        assert_vec3_approx(sun_direction(0.0), Vec3::new(0.0, -cos_tilt, -sin_tilt));
        assert_vec3_approx(sun_direction(0.25), Vec3::X);
        assert_vec3_approx(sun_direction(0.5), Vec3::new(0.0, cos_tilt, sin_tilt));
        assert_vec3_approx(sun_direction(0.75), Vec3::NEG_X);
    }

    #[test]
    fn noon_sun_is_not_aligned_with_any_block_face() {
        let noon = sun_direction(0.5);
        assert!(noon.y < 0.99, "noon sun must not be straight up");
        assert!(noon.y > 0.85, "noon sun should still be high");
    }

    #[test]
    fn sun_directions_are_unit_and_perpendicular_to_orbit_normal() {
        for step in 0..16 {
            let direction = sun_direction(step as f32 / 16.0);
            assert!((direction.length() - 1.0).abs() <= EPSILON);
            assert!(direction.dot(sun_orbit_normal()).abs() <= EPSILON);
        }
    }

    #[test]
    fn equivalent_wrapped_fractions_match() {
        for fraction in [-2.0, -1.0, 0.0, 1.0, 2.0] {
            assert_vec3_approx(sun_direction(fraction), sun_direction(0.0));
        }
    }

    #[test]
    fn sun_camera_orbits_player_and_looks_along_sunlight() {
        let player = Vec3::new(12.0, -3.0, 7.0);
        let distance = 64.0;

        for fraction in [0.0, 0.25, 0.4, 0.5, 0.6, 0.75] {
            let transform = sun_camera_transform(player, fraction, distance);
            let direction = sun_direction(fraction);
            assert_vec3_approx(transform.translation, player + distance * direction);

            let forward = transform.rotation * Vec3::NEG_Z;
            assert_vec3_approx(forward, -direction);
            assert_vec3_approx(transform.rotation * Vec3::Y, sun_orbit_normal());
        }
    }

    #[test]
    fn sun_camera_rotation_is_finite_and_follows_the_sun_for_all_fractions() {
        for step in 0..720 {
            let fraction = step as f32 / 720.0;
            let rotation = sun_camera_rotation(fraction);
            assert!(rotation.is_finite(), "finite rotation at {fraction}");
            assert!((rotation.length() - 1.0).abs() <= EPSILON);
            assert_vec3_approx(rotation * Vec3::NEG_Z, -sun_direction(fraction));
        }
    }

    #[test]
    fn shadow_strength_fades_with_the_real_sun_height() {
        assert_eq!(sun_shadow_strength(0.0), 0.0, "midnight");
        assert_eq!(sun_shadow_strength(0.25), 0.0, "sunrise");
        assert_eq!(sun_shadow_strength(0.5), 1.0, "noon");
        let mut previous = 0.0;
        for step in 0..=250 {
            // Sunrise (0.25) to noon (0.5)
            let fraction = 0.25 + step as f32 / 1000.0;
            let strength = sun_shadow_strength(fraction);
            assert!(strength >= previous, "monotonic at {fraction}");
            if sun_direction(fraction).y <= 0.0 {
                assert_eq!(strength, 0.0);
            }
            if sun_direction(fraction).y >= 15.0_f32.to_radians().sin() + 0.01 {
                assert_eq!(strength, 1.0, "full above 15 degrees at {fraction}");
            }
            previous = strength;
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
    fn texel_snapping_is_idempotent_and_moves_at_most_half_a_texel() {
        let texel = 0.125;
        for fraction in [0.0, 0.3, 0.5, 0.71] {
            let rotation = sun_camera_rotation(fraction);
            for point in [
                Vec3::new(12.34, -3.21, 7.89),
                Vec3::new(-100.06, 40.5, 333.3),
                Vec3::ZERO,
            ] {
                let snapped = snap_to_texels(point, rotation, texel);
                let offset = rotation.inverse() * (snapped - point);
                assert!(offset.x.abs() <= texel * 0.5 + 1e-4 && offset.y.abs() <= texel * 0.5 + 1e-4);
                assert!(offset.z.abs() <= 0.5 + 1e-4, "view-direction snapping moves at most half a block");
                let local = rotation.inverse() * snapped;
                assert!((local.z - local.z.round()).abs() <= 1e-3, "view-direction component is a whole block");
                assert!((snap_to_texels(snapped, rotation, texel) - snapped).length() <= 1e-4);
            }
        }
    }

    #[test]
    fn nearby_player_positions_snap_to_the_same_centre() {
        let rotation = sun_camera_rotation(0.5);
        let texel = 0.125;
        let centre = rotation * Vec3::new(10.0 * texel, -4.0 * texel, 3.0);
        let nudge = rotation * Vec3::new(0.3 * texel, -0.2 * texel, 0.0);
        assert_vec3_approx(snap_to_texels(centre + nudge, rotation, texel), snap_to_texels(centre, rotation, texel));
    }

    #[test]
    fn view_direction_component_rounds_to_whole_blocks() {
        let rotation = sun_camera_rotation(0.42);
        let texel = 0.125;
        let centre = rotation * Vec3::new(8.0 * texel, 2.0 * texel, -37.0);
        for z in [-0.45, -0.2, 0.0, 0.3, 0.45] {
            let moved = centre + rotation * Vec3::new(0.0, 0.0, z);
            assert_vec3_approx(snap_to_texels(moved, rotation, texel), snap_to_texels(centre, rotation, texel));
        }

        let next_block = centre + rotation * Vec3::new(0.0, 0.0, 0.6);
        let offset = rotation.inverse() * (snap_to_texels(next_block, rotation, texel) - centre);
        assert!((offset.z - 1.0).abs() <= 1e-3, "crossing half a block moves the centre by one block, got {offset:?}");
    }

    #[test]
    fn quantised_sun_fraction_is_stable_within_a_step() {
        let step = SUN_ANGLE_STEP_DEGREES / 360.0;
        let centre = 600.0 * step;
        let quantised = quantise_sun_fraction(centre);
        assert!((quantised - centre).abs() <= 1e-6);
        for offset in [-0.4, -0.1, 0.0, 0.2, 0.45] {
            assert_eq!(quantise_sun_fraction(centre + offset * step), quantised);
        }
        assert!(quantise_sun_fraction(centre + 0.6 * step) > quantised);
        assert!((quantise_sun_fraction(0.123_456) - 0.123_456).abs() <= step * 0.5 + 1e-6);
    }

    #[test]
    fn unchanged_sun_inputs_do_not_request_material_update() {
        let handle = Handle::<Image>::default();
        let material = ChunkLightMaterial {
            base: StandardMaterial::default(),
            extension: ChunkLightExtension {
                sun_view_projection: Mat4::IDENTITY,
                sun_depth_texture: Some(handle.clone()),
                sun_direction: Vec3::Y,
                ..ChunkLightExtension::default()
            },
        };

        assert!(!sun_material_inputs_changed(&material, &handle, Mat4::IDENTITY, Vec3::Y, 1.0));
        assert!(sun_material_inputs_changed(&material, &handle, Mat4::ZERO, Vec3::Y, 1.0));
        assert!(sun_material_inputs_changed(&material, &handle, Mat4::IDENTITY, Vec3::X, 1.0));
        assert!(sun_material_inputs_changed(&material, &handle, Mat4::IDENTITY, Vec3::Y, 0.5));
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
