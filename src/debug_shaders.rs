use crate::{ChunkLightMaterial, ChunkMaterial, PlayerCamera};

use bevy::{
    core_pipeline::{
        FullscreenShader,
        schedule::{Core3d, Core3dSystems},
        tonemapping::tonemapping,
    },
    prelude::*,
    render::{
        GpuResourceAppExt, Render, RenderApp, RenderStartup, RenderSystems,
        camera::ExtractedCamera,
        diagnostic::RecordDiagnostics,
        extract_component::{ExtractComponent, ExtractComponentPlugin},
        render_asset::RenderAssets,
        render_resource::{
            BindGroup, BindGroupEntries, BindGroupLayoutDescriptor, BindGroupLayoutEntries, CachedRenderPipelineId,
            ColorTargetState, ColorWrites, FragmentState, Operations, PipelineCache, RenderPassColorAttachment,
            RenderPassDescriptor, RenderPipelineDescriptor, ShaderStages, SpecializedRenderPipeline,
            SpecializedRenderPipelines, TextureFormat, binding_types::texture_depth_2d,
        },
        renderer::{RenderContext, RenderDevice, ViewQuery},
        texture::GpuImage,
        view::{ExtractedView, ViewTarget},
    },
};
use bevy_inspector_egui::prelude::*;

/// Adds runtime shader-output debugging for the chapter-24 player camera.
///
/// The facility starts enabled in the ordinary game view. Selecting `SunDepth`
/// performs one diagnostic full-screen draw; `Normal` and disabled settings do
/// not prepare bind groups or issue render work.
#[derive(Default)]
pub struct DebugShadersPlugin;

/// Chooses which diagnostic output replaces the player camera image.
#[derive(Default, Clone, Copy, Debug, PartialEq, Eq, Reflect)]
enum DebugShaderMode {
    /// Keep Bevy's ordinary player-camera output unchanged.
    #[default]
    Normal,
    /// Replace the image with the raw reverse-Z sun-depth texture.
    SunDepth,
}

/// Reflected runtime controls shown in the editor's Resources inspector.
///
/// Disabling takes precedence over the selected mode. The resource is transient
/// and intentionally not included in saved settings.
#[derive(Resource, Reflect, InspectorOptions)]
#[reflect(Resource, InspectorOptions)]
struct DebugShaderSettings {
    #[inspector()]
    enabled: bool,
    #[inspector()]
    mode: DebugShaderMode,
}

impl Default for DebugShaderSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            mode: DebugShaderMode::Normal,
        }
    }
}

impl Plugin for DebugShadersPlugin {
    fn build(&self, app: &mut App) {
        app.register_type::<DebugShaderMode>()
            .register_type::<DebugShaderSettings>()
            .init_resource::<DebugShaderSettings>()
            .add_plugins(ExtractComponentPlugin::<SunDepthDebug>::default())
            .add_systems(PostUpdate, sync_sun_depth_debug);

        let Some(render_app) = app.get_sub_app_mut(RenderApp) else {
            return;
        };

        render_app
            .init_gpu_resource::<SpecializedRenderPipelines<SunDepthDebugPipeline>>()
            .add_systems(RenderStartup, init_sun_depth_debug_pipeline)
            .add_systems(
                Render,
                (
                    prepare_sun_depth_debug_pipelines.in_set(RenderSystems::Prepare),
                    prepare_sun_depth_debug_bind_group.in_set(RenderSystems::PrepareBindGroups),
                ),
            )
            .add_systems(Core3d, draw_sun_depth_debug.in_set(Core3dSystems::PostProcess).after(tonemapping));
    }
}

/// Main-world marker carrying the depth image that the render world must bind.
///
/// Synchronization inserts or removes this only for the player camera. Normal
/// mode therefore avoids extraction and all subsequent render preparation.
#[derive(Component, Clone, ExtractComponent)]
#[extract_app(RenderApp)]
struct SunDepthDebug {
    depth: Handle<Image>,
}

/// Keeps the private depth marker aligned with inspector settings and material changes.
fn sync_sun_depth_debug(
    mut commands: Commands,
    settings: Res<DebugShaderSettings>,
    player_camera: Option<Single<Entity, With<PlayerCamera>>>,
    chunk_material: Option<Res<ChunkMaterial>>,
    materials: Res<Assets<ChunkLightMaterial>>,
) {
    let Some(player_camera) = player_camera else {
        return;
    };
    if !settings.enabled || settings.mode == DebugShaderMode::Normal {
        commands.entity(*player_camera).remove::<SunDepthDebug>();
        return;
    }

    let Some(depth) = chunk_material
        .and_then(|material| materials.get(&material.0))
        .and_then(|material| material.extension.sun_depth_texture.clone())
    else {
        commands.entity(*player_camera).remove::<SunDepthDebug>();
        return;
    };

    commands.entity(*player_camera).insert(SunDepthDebug { depth });
}

/// Render-pipeline recipe for the full-screen depth display.
///
/// The target format is part of specialization because the editor uses
/// `Bgra8UnormSrgb`, while a normal window target can use RGBA formats.
#[derive(Resource)]
struct SunDepthDebugPipeline {
    layout: BindGroupLayoutDescriptor,
    fullscreen_shader: FullscreenShader,
    fragment_shader: Handle<Shader>,
}

/// Identifies the specialized pipeline selected for one extracted camera.
#[derive(Component)]
struct SunDepthDebugPipelineId {
    id: CachedRenderPipelineId,
}

/// Caches the depth bind group and source asset to detect image-handle changes.
#[derive(Component)]
struct SunDepthDebugBindGroup {
    image: AssetId<Image>,
    bind_group: BindGroup,
}

/// Initializes the one-binding depth layout and loads the diagnostic shader.
fn init_sun_depth_debug_pipeline(
    mut commands: Commands,
    fullscreen_shader: Res<FullscreenShader>,
    asset_server: Res<AssetServer>,
) {
    let layout = BindGroupLayoutDescriptor::new(
        "sun_depth_debug_bind_group_layout",
        &BindGroupLayoutEntries::single(ShaderStages::FRAGMENT, texture_depth_2d()),
    );
    commands.insert_resource(SunDepthDebugPipeline {
        layout,
        fullscreen_shader: fullscreen_shader.clone(),
        fragment_shader: asset_server.load("shaders/debug_depth.wesl"),
    });
}

impl SpecializedRenderPipeline for SunDepthDebugPipeline {
    type Key = TextureFormat;

    /// Specializes only the output format; vertex and bindings are constant.
    fn specialize(&self, key: Self::Key) -> RenderPipelineDescriptor {
        RenderPipelineDescriptor {
            label: Some("sun_depth_debug".into()),
            layout: vec![self.layout.clone()],
            vertex: self.fullscreen_shader.to_vertex_state(),
            fragment: Some(FragmentState {
                shader: self.fragment_shader.clone(),
                targets: vec![Some(ColorTargetState {
                    format: key,
                    blend: None,
                    write_mask: ColorWrites::ALL,
                })],
                ..default()
            }),
            ..default()
        }
    }
}

/// Selects or removes the target-format-specific pipeline for marked cameras.
fn prepare_sun_depth_debug_pipelines(
    mut commands: Commands,
    pipeline_cache: Res<PipelineCache>,
    mut pipelines: ResMut<SpecializedRenderPipelines<SunDepthDebugPipeline>>,
    pipeline: Option<Res<SunDepthDebugPipeline>>,
    cameras: Query<(Entity, &ExtractedView, Option<&SunDepthDebug>), With<ExtractedCamera>>,
) {
    let Some(pipeline) = pipeline else {
        return;
    };
    for (entity, view, debug) in &cameras {
        if debug.is_none() {
            commands.entity(entity).remove::<SunDepthDebugPipelineId>();
            continue;
        }
        let id = pipelines.specialize(&pipeline_cache, &pipeline, view.target_format);
        commands.entity(entity).insert(SunDepthDebugPipelineId { id });
    }
}

/// Prepares a fresh bind group once the persistent depth image reaches the GPU.
///
/// Cameras missing a ready image retain no bind group, so startup placeholder
/// transitions and delayed uploads skip the draw cleanly without stale values.
fn prepare_sun_depth_debug_bind_group(
    mut commands: Commands,
    render_device: Res<RenderDevice>,
    pipeline_cache: Res<PipelineCache>,
    pipeline: Option<Res<SunDepthDebugPipeline>>,
    images: Res<RenderAssets<GpuImage>>,
    mut cameras: Query<(Entity, Option<&SunDepthDebug>, Option<&mut SunDepthDebugBindGroup>), With<ExtractedCamera>>,
) {
    let Some(pipeline) = pipeline else {
        return;
    };
    let layout = pipeline_cache.get_bind_group_layout(&pipeline.layout);
    for (entity, debug, existing) in &mut cameras {
        let Some(debug) = debug else {
            commands.entity(entity).remove::<SunDepthDebugBindGroup>();
            continue;
        };
        let image_id = debug.depth.id();
        let Some(image) = images.get(image_id) else {
            commands.entity(entity).remove::<SunDepthDebugBindGroup>();
            continue;
        };
        if existing.as_ref().is_some_and(|group| group.image == image_id) {
            continue;
        }

        let bind_group = render_device.create_bind_group(
            "sun_depth_debug_bind_group",
            &layout,
            &BindGroupEntries::single(&image.texture_view),
        );
        commands.entity(entity).insert(SunDepthDebugBindGroup {
            image: image_id,
            bind_group,
        });
    }
}

/// Replaces one marked camera's post-process destination with the sun-depth image.
///
/// The full-screen triangle visits every destination pixel exactly once. Missing
/// pipelines, bind groups, or GPU assets skip the pass and leave normal output.
fn draw_sun_depth_debug(
    view: ViewQuery<(&ViewTarget, &SunDepthDebugBindGroup, &SunDepthDebugPipelineId)>,
    pipeline_cache: Res<PipelineCache>,
    mut render_context: RenderContext,
) {
    let (view_target, bind_group, pipeline_id) = view.into_inner();
    let Some(pipeline) = pipeline_cache.get_render_pipeline(pipeline_id.id) else {
        return;
    };
    let post_process = view_target.post_process_write();

    let descriptor = RenderPassDescriptor {
        label: Some("sun_depth_debug"),
        color_attachments: &[Some(RenderPassColorAttachment {
            view: post_process.destination,
            depth_slice: None,
            resolve_target: None,
            ops: Operations::default(),
        })],
        depth_stencil_attachment: None,
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    };

    let diagnostics = render_context.diagnostic_recorder();
    let diagnostics = diagnostics.as_deref();
    let mut pass = render_context.command_encoder().begin_render_pass(&descriptor);
    let pass_span = diagnostics.pass_span(&mut pass, "sun_depth_debug");
    pass.set_pipeline(pipeline);
    pass.set_bind_group(0, &bind_group.bind_group, &[]);
    pass.draw(0..3, 0..1);
    pass_span.end(&mut pass);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn debug_facility_defaults_to_normal_output() {
        let settings = DebugShaderSettings::default();

        assert!(settings.enabled);
        assert_eq!(settings.mode, DebugShaderMode::Normal);
    }
}
