//!
//! K.jpg's OpenSimplex 2, smooth variant ("SuperSimplex")
//!
//! The 2D noise of chapter 9. The 3D version is in `opensimplex2s_3d.rs`, because nothing uses it before the caves of
//! chapter 17, and `examples/noise.rs` only includes this file.
//!

use std::{num::Wrapping, sync::LazyLock};

pub(super) const PRIME_X: u32 = 0x9270C86F;
pub(super) const PRIME_Y: u32 = 0x003817B5;
pub(super) const HASH_MULTIPLIER: u32 = 0xEEC546F5;

const SKEW_2D: f32 = 0.366025403784439;
const UNSKEW_2D: f32 = -0.21132486540518713;

const N_GRADS_2D_EXPONENT: i32 = 7;
const N_GRADS_2D: i32 = 1 << N_GRADS_2D_EXPONENT;

const NORMALIZER_2D: f32 = 0.05481866495625118;

const RSQUARED_2D: f32 = 2.0 / 3.0;

/// 2D OpenSimplex2S/SuperSimplex noise, standard lattice orientation.
pub fn noise2(seed: i32, x: f32, y: f32) -> f32 {
    // Get points for A2* lattice
    let s = SKEW_2D * (x + y);
    let xs = x + s;
    let ys = y + s;
    noise2_unskewed_base(seed, xs, ys)
}

/// 2D OpenSimplex2S/SuperSimplex noise base.
fn noise2_unskewed_base(seed: i32, xs: f32, ys: f32) -> f32 {
    let seed = Wrapping(seed as u32);

    // Get base points and offsets.
    let xsb = fast_floor(xs);
    let ysb = fast_floor(ys);
    let xi = (xs - xsb as f32) as f32;
    let yi = (ys - ysb as f32) as f32;

    // Prime pre-multiplication for hash.
    let xsbp = Wrapping(xsb as u32) * Wrapping(PRIME_X);
    let ysbp = Wrapping(ysb as u32) * Wrapping(PRIME_Y);

    // Unskew.
    let t = (xi + yi) * UNSKEW_2D as f32;
    let dx0 = xi + t;
    let dy0 = yi + t;

    // First vertex.
    let a0 = RSQUARED_2D - dx0 * dx0 - dy0 * dy0;
    let mut value = (a0 * a0) * (a0 * a0) * grad2(seed, xsbp, ysbp, dx0, dy0);

    // Second vertex.
    let a1 = (2.0 * (1.0 + 2.0 * UNSKEW_2D) * (1.0 / UNSKEW_2D + 2.0)) as f32 * t
        + ((-2.0 * (1.0 + 2.0 * UNSKEW_2D) * (1.0 + 2.0 * UNSKEW_2D)) as f32 + a0);
    let dx1 = dx0 - (1.0 + 2.0 * UNSKEW_2D) as f32;
    let dy1 = dy0 - (1.0 + 2.0 * UNSKEW_2D) as f32;
    value += (a1 * a1) * (a1 * a1) * grad2(seed, xsbp + Wrapping(PRIME_X), ysbp + Wrapping(PRIME_Y), dx1, dy1);

    // Third and fourth vertices.
    // Nested conditionals were faster than compact bit logic/arithmetic.
    let xmyi = xi - yi;
    if t < UNSKEW_2D as f32 {
        if xi + xmyi > 1.0 {
            let dx2 = dx0 - (3.0 * UNSKEW_2D + 2.0) as f32;
            let dy2 = dy0 - (3.0 * UNSKEW_2D + 1.0) as f32;
            let a2 = RSQUARED_2D - dx2 * dx2 - dy2 * dy2;
            if a2 > 0.0 {
                value += (a2 * a2)
                    * (a2 * a2)
                    * grad2(seed, xsbp + Wrapping(PRIME_X << 1), ysbp + Wrapping(PRIME_Y), dx2, dy2);
            }
        } else {
            let dx2 = dx0 - UNSKEW_2D as f32;
            let dy2 = dy0 - (UNSKEW_2D + 1.0) as f32;
            let a2 = RSQUARED_2D - dx2 * dx2 - dy2 * dy2;
            if a2 > 0.0 {
                value += (a2 * a2) * (a2 * a2) * grad2(seed, xsbp, ysbp + Wrapping(PRIME_Y), dx2, dy2);
            }
        }

        if yi - xmyi > 1.0 {
            let dx3 = dx0 - (3.0 * UNSKEW_2D + 1.0) as f32;
            let dy3 = dy0 - (3.0 * UNSKEW_2D + 2.0) as f32;
            let a3 = RSQUARED_2D - dx3 * dx3 - dy3 * dy3;
            if a3 > 0.0 {
                value += (a3 * a3)
                    * (a3 * a3)
                    * grad2(seed, xsbp + Wrapping(PRIME_X), ysbp + Wrapping(PRIME_Y << 1), dx3, dy3);
            }
        } else {
            let dx3 = dx0 - (UNSKEW_2D + 1.0) as f32;
            let dy3 = dy0 - UNSKEW_2D as f32;
            let a3 = RSQUARED_2D - dx3 * dx3 - dy3 * dy3;
            if a3 > 0.0 {
                value += (a3 * a3) * (a3 * a3) * grad2(seed, xsbp + Wrapping(PRIME_X), ysbp, dx3, dy3);
            }
        }
    } else {
        if xi + xmyi < 0.0 {
            let dx2 = dx0 + (1.0 + UNSKEW_2D) as f32;
            let dy2 = dy0 + UNSKEW_2D as f32;
            let a2 = RSQUARED_2D - dx2 * dx2 - dy2 * dy2;
            if a2 > 0.0 {
                value += (a2 * a2) * (a2 * a2) * grad2(seed, xsbp - Wrapping(PRIME_X), ysbp, dx2, dy2);
            }
        } else {
            let dx2 = dx0 - (UNSKEW_2D + 1.0) as f32;
            let dy2 = dy0 - UNSKEW_2D as f32;
            let a2 = RSQUARED_2D - dx2 * dx2 - dy2 * dy2;
            if a2 > 0.0 {
                value += (a2 * a2) * (a2 * a2) * grad2(seed, xsbp + Wrapping(PRIME_X), ysbp, dx2, dy2);
            }
        }

        if yi < xmyi {
            let dx2 = dx0 + UNSKEW_2D as f32;
            let dy2 = dy0 + (UNSKEW_2D + 1.0) as f32;
            let a2 = RSQUARED_2D - dx2 * dx2 - dy2 * dy2;
            if a2 > 0.0 {
                value += (a2 * a2) * (a2 * a2) * grad2(seed, xsbp, ysbp - Wrapping(PRIME_Y), dx2, dy2);
            }
        } else {
            let dx2 = dx0 - UNSKEW_2D as f32;
            let dy2 = dy0 - (UNSKEW_2D + 1.0) as f32;
            let a2 = RSQUARED_2D - dx2 * dx2 - dy2 * dy2;
            if a2 > 0.0 {
                value += (a2 * a2) * (a2 * a2) * grad2(seed, xsbp, ysbp + Wrapping(PRIME_Y), dx2, dy2);
            }
        }
    }

    value
}

fn grad2(seed: Wrapping<u32>, xsvp: Wrapping<u32>, ysvp: Wrapping<u32>, dx: f32, dy: f32) -> f32 {
    let mut hash = seed ^ xsvp ^ ysvp;
    hash *= HASH_MULTIPLIER;
    hash ^= hash.0 >> (32 - N_GRADS_2D_EXPONENT + 1);
    let gi = (hash.0 as i32 & ((N_GRADS_2D - 1) << 1)) as usize;
    GRADIENTS_2D[gi | 0] * dx + GRADIENTS_2D[gi | 1] * dy
}

pub(super) fn fast_floor(x: f32) -> i32 {
    let xi = x as i32;
    if x < xi as f32 { xi - 1 } else { xi }
}

#[rustfmt::skip]
const GRAD2_SRC: &[f32] = &[
     0.382683432365090,  0.923879532511287,
     0.923879532511287,  0.382683432365090,
     0.923879532511287, -0.382683432365090,
     0.382683432365090, -0.923879532511287,
    -0.382683432365090, -0.923879532511287,
    -0.923879532511287, -0.382683432365090,
    -0.923879532511287,  0.382683432365090,
    -0.382683432365090,  0.923879532511287,
    //-----------------------------------//
     0.130526192220052,  0.991444861373810,
     0.608761429008721,  0.793353340291235,
     0.793353340291235,  0.608761429008721,
     0.991444861373810,  0.130526192220051,
     0.991444861373810, -0.130526192220051,
     0.793353340291235, -0.608761429008720,
     0.608761429008721, -0.793353340291235,
     0.130526192220052, -0.991444861373810,
    -0.130526192220052, -0.991444861373810,
    -0.608761429008721, -0.793353340291235,
    -0.793353340291235, -0.608761429008721,
    -0.991444861373810, -0.130526192220052,
    -0.991444861373810,  0.130526192220051,
    -0.793353340291235,  0.608761429008721,
    -0.608761429008721,  0.793353340291235,
    -0.130526192220052,  0.991444861373810,
];

static GRADIENTS_2D: LazyLock<Vec<f32>> = LazyLock::new(|| {
    GRAD2_SRC
        .into_iter()
        .map(|v| (v / NORMALIZER_2D) as f32)
        .collect::<Vec<_>>() // cache divisions
        .into_iter()
        .cycle()
        .take((N_GRADS_2D * 2) as usize)
        .collect()
});
