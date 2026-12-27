//! The direction of the sun, the strength of its shadows, and the depth image they are read from.
//!
//! Introduced in chapter 24. A plain module, because the sky, the chunk material and `SunShadowPlugin` must all use the
//! same values.

use super::smoothstep;

use bevy::prelude::*;

/// How far the sun's daily orbit is tilted away from the zenith, in radians (rotation around +X).
///
/// An untilted orbit puts the noon sun straight overhead, exactly parallel to every vertical block face, and the
/// sunrise/sunset sun parallel to every floor: the worst case for shadow acne. 25° keeps noon high while no
/// axis-aligned face is ever grazed for long. Sunrise and sunset stay at +X and -X because those lie on the rotation
/// axis.
const SUN_ORBIT_TILT: f32 = 25.0_f32.to_radians();

/// Returns the unit direction from the player towards the sun for a time-of-day fraction.
///
/// The fraction wraps at one full day. Untilted, midnight (`0`) is -Y, noon (`0.5`) is +Y and the quarter-day horizon
/// points are +X/-X; the circle is then rotated by [`SUN_ORBIT_TILT`] around +X, so noon leans towards +Z and midnight
/// towards -Z. The night half is kept (the sun continues below the horizon) so the shadow camera's orbit stays
/// continuous. This is the single source of the sun direction: the sun camera, the shader's sun-direction uniform,
/// the sky brightness ([`super::TimeOfDay::sun_intensity`]) and the shadow fade ([`sun_shadow_strength`]) all use it.
/// O(1): one sin/cos pair plus a constant rotation.
pub fn sun_direction(fraction: f32) -> Vec3 {
    let angle = fraction.rem_euclid(1.0) * std::f32::consts::TAU;
    Quat::from_rotation_x(SUN_ORBIT_TILT) * Vec3::new(angle.sin(), -angle.cos(), 0.0)
}

/// Returns the unit normal of the sun's orbit plane: +Z rotated by [`SUN_ORBIT_TILT`] around +X.
///
/// It is perpendicular to every [`sun_direction`], so it is a never-degenerate up vector for a camera looking along
/// the sunlight, at noon and midnight as well as at the horizon.
pub fn sun_orbit_normal() -> Vec3 {
    Quat::from_rotation_x(SUN_ORBIT_TILT) * Vec3::Z
}

/// Sun height (about sin 15°) below which shadows start to fade out (see [`sun_shadow_strength`]).
const SUN_SHADOW_FADE_START_HEIGHT: f32 = 0.26;

/// Sun height (about sin 3°) at which shadows are gone entirely, also for surfaces facing away from the sun.
const SUN_SHADOW_FADE_END_HEIGHT: f32 = 0.05;

/// Returns how strongly sun shadows apply, from 0 (none) to 1 (full), for a time-of-day fraction.
///
/// A `smoothstep` of the sun height ([`sun_direction`]) from [`SUN_SHADOW_FADE_END_HEIGHT`] to
/// [`SUN_SHADOW_FADE_START_HEIGHT`]: 0 at night and just above the horizon, 1 from about 15° up, smooth and rising in
/// between. Near the horizon the sky light is dimming anyway, so dusk and dawn fall back to plain sky light like
/// chapter 23. Computed on the CPU from the same quantised fraction as the sun camera, so the fade steps together with
/// the shadow map. The shader blends `mix(1.0, shadowed, strength)`. O(1).
pub fn sun_shadow_strength(fraction: f32) -> f32 {
    smoothstep(SUN_SHADOW_FADE_END_HEIGHT, SUN_SHADOW_FADE_START_HEIGHT, sun_direction(fraction).y)
}

/// Creates a Depth32Float sun-depth image with the comparison sampler used for chunk shadows.
///
/// The sampler filters with `Linear`: each comparison tests the 2x2 texels around the lookup and blends
/// the four results (hardware comparison filtering). The chunk shader averages a 3x3 grid of such taps,
/// which reaches texel centres up to 2 texels away, and thresholds the result, so edges stay sharp but
/// follow smooth lines instead of the texel grid.
/// `ClampToEdge` keeps taps that reach past the map border on the border texels.
/// Independent dimensions let startup install a 1x1 placeholder before the sun target exists.
/// Shared by the material setup and sun-shadow plugin because both bindings must use the same sampler contract.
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
