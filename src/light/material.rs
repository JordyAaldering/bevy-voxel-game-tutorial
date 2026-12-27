//! The chunk material, which applies the light that is baked into the chunk meshes.
//!
//! Introduced in chapter 23; chapter 24 adds the inputs of the sun shadows. A plain module, because the material is
//! created by `voxel_world/material.rs` and updated by the sky and sun shadow plugins.

use bevy::{
    pbr::{ExtendedMaterial, MaterialExtension},
    prelude::*,
    render::render_resource::AsBindGroup,
    shader::ShaderRef,
};

/// The material of all chunk meshes since chapter 23: a `StandardMaterial` with [`ChunkLightExtension`].
pub type ChunkLightMaterial = ExtendedMaterial<StandardMaterial, ChunkLightExtension>;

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
    /// How strongly sun shadows apply, from 0 (none) to 1 (full): [`crate::sun_shadow_strength`] of the same time
    /// of day.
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
