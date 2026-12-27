//! Smooth lighting normals for binary terrain.
//!
//! Introduced in chapter 24. `chunk/terrain_mesh.rs` samples a [`SolidField`] around each chunk, and replaces the facet
//! normals of the terrain mesh with [`SolidField::smooth_normal`].

use bevy::prelude::*;

/// How far, in blocks per axis, [`SolidField::smooth_normal`] looks around a vertex.
///
/// Two and a half sigmas: the weight at the cut-off is under 5%, so cutting the kernel to a box barely
/// tilts the result (a 45 degree slope stays within about 1 degree of its facets; at 2.0 it was 3.5
/// degrees off). Vertices sit on edge midpoints, so the voxels read are at most two indices past the two
/// voxels of the vertex's edge, which is how far a terrain edit reaches into other chunks' normals.
const SMOOTH_NORMAL_RADIUS: f32 = 2.5;

/// Standard deviation, in blocks, of the Gaussian blur behind [`SolidField::smooth_normal`].
///
/// One block averages away the staircase of binary marching cubes (its ripple has a period of one or two
/// blocks) while still following hills that are a few blocks wide.
const SMOOTH_NORMAL_SIGMA: f32 = 1.0;

/// A box of solid/air flags, sampled once, used to compute smooth lighting normals for binary terrain.
///
/// Binary marching cubes builds a slope out of a few flat facet orientations, so lighting with the facet
/// normals makes whole slopes switch between lit and shadowed at once. The field instead describes the
/// smooth surface the voxels approximate: see [`SolidField::smooth_normal`].
///
/// Coordinates are voxel indices in the space of the mesh, so the voxel with index `i` has its centre at
/// `i + 0.5`. The box must hold every voxel centre within [`SMOOTH_NORMAL_RADIUS`] of every vertex
/// that is asked for; for edge-midpoint vertices the chunk mesher pads it by two voxels on every side.
pub struct SolidField {
    min: IVec3,
    size: UVec3,
    solid: Vec<bool>,
    /// Blurred normal per vertex position (exact `f32` bits), `None` where the sum cancels out.
    /// Triangles do not share vertices, so each position is asked for 4 to 6 times.
    blurred: bevy::platform::collections::HashMap<[u32; 3], Option<Vec3>>,
}

impl SolidField {
    /// Samples `solid` once for every voxel index in the box from `min` with `size` voxels per axis.
    ///
    /// The closure decides what lies outside the world and in missing chunks; it is not kept, so the
    /// field owns its data. Cost: one call per voxel of the box.
    pub fn new(min: IVec3, size: UVec3, solid: impl Fn(IVec3) -> bool) -> Self {
        let mut flags = Vec::with_capacity((size.x * size.y * size.z) as usize);
        for z in 0..size.z as i32 {
            for y in 0..size.y as i32 {
                for x in 0..size.x as i32 {
                    flags.push(solid(min + IVec3::new(x, y, z)));
                }
            }
        }

        Self {
            min,
            size,
            solid: flags,
            blurred: default(),
        }
    }

    /// The smooth lighting normal at a mesh `vertex`, or `flat` (the facet normal) when there is none.
    ///
    /// It is the negated gradient of the Gaussian-blurred occupancy, written as a sum: every solid voxel
    /// centre `c` within [`SMOOTH_NORMAL_RADIUS`] per axis adds `w(vertex - c) * (vertex - c)`, so it
    /// pushes the normal away from itself, closer voxels harder. The sum depends only on the position and
    /// the voxels around it, so vertices shared by several triangles get the same normal (lighting is
    /// continuous across facets) and equal world positions in two chunks get the same normal (no seams),
    /// except where the fallback below applies.
    ///
    /// Edge cases: when the sum nearly cancels (a voxel surrounded by an even mix of solid and air) or it
    /// points against `flat` (rare voxel-sized details where the blurred surface faces the other way;
    /// one-voxel pits, shafts, ledges, spikes and caves all keep the smooth normal), the facet normal of
    /// this triangle is returned instead. That choice is per triangle, so a vertex shared by a fallback
    /// triangle and a smooth one gets two normals and a small lighting crease. It cannot be made per
    /// position: no single normal faces the same side as every triangle there, and dropping the check
    /// would light those facets from behind.
    ///
    /// Performance: a vertex on an edge midpoint visits 5x5x6 = 150 voxels; the weights are computed
    /// once per axis. The sum is remembered per position, which is why this takes `&mut self`; that
    /// brought the smoothing of a 32x32 hillside chunk from about 4.8 ms down to about 1.2 ms (release).
    pub fn smooth_normal(&mut self, vertex: Vec3, flat: Vec3) -> Vec3 {
        let key = vertex.to_array().map(f32::to_bits);
        let blurred = match self.blurred.get(&key) {
            Some(&blurred) => blurred,
            None => {
                let blurred = self.blurred_normal(vertex);
                self.blurred.insert(key, blurred);
                blurred
            }
        };

        blurred.filter(|normal| normal.dot(flat) > 0.0).unwrap_or(flat)
    }

    /// The uncached sum of [`Self::smooth_normal`], normalised, or `None` when it nearly cancels out.
    fn blurred_normal(&self, vertex: Vec3) -> Option<Vec3> {
        let [xs, ys, zs] = [vertex.x, vertex.y, vertex.z].map(taps);
        let mut sum = Vec3::ZERO;
        let mut total = 0.0;
        for &(z, dz, wz) in zs.iter().flatten() {
            for &(y, dy, wy) in ys.iter().flatten() {
                for &(x, dx, wx) in xs.iter().flatten() {
                    let weight = wx * wy * wz;
                    total += weight;
                    if self.solid(IVec3::new(x, y, z)) {
                        sum += weight * vec3(dx, dy, dz);
                    }
                }
            }
        }

        (sum.length() > 1e-4 * total).then(|| sum.normalize())
    }

    /// Whether the voxel with this index is solid. Points outside the box are a bug in the caller;
    /// release builds clamp them to the nearest voxel of the box.
    fn solid(&self, pos: IVec3) -> bool {
        let local = pos - self.min;
        debug_assert!(
            local.cmpge(IVec3::ZERO).all() && local.cmplt(self.size.as_ivec3()).all(),
            "{pos} lies outside the solid field"
        );
        let local = local.clamp(IVec3::ZERO, self.size.as_ivec3() - 1).as_uvec3();
        self.solid[(local.x + self.size.x * (local.y + self.size.y * local.z)) as usize]
    }
}

/// The voxels along one axis that lie within [`SMOOTH_NORMAL_RADIUS`] of coordinate `p`, as
/// `(index, p - centre, gaussian weight)`. There are at most six, because the radius is two and a half blocks.
fn taps(p: f32) -> [Option<(i32, f32, f32)>; 6] {
    let first = (p - 0.5 - SMOOTH_NORMAL_RADIUS).ceil() as i32;
    let last = (p - 0.5 + SMOOTH_NORMAL_RADIUS).floor() as i32;
    std::array::from_fn(|i| {
        let index = first + i as i32;
        (index <= last).then(|| {
            let offset = p - (index as f32 + 0.5);
            (index, offset, (-offset * offset / (2.0 * SMOOTH_NORMAL_SIGMA * SMOOTH_NORMAL_SIGMA)).exp())
        })
    })
}

#[cfg(test)]
mod tests {
    use super::super::{OFFSETS, triangles};
    use super::*;

    /// Runs binary marching cubes over the cells with lower corner in `0..cells` and returns every vertex
    /// with its facet normal and smooth normal. The field is padded so that no lookup leaves it.
    fn smooth_and_flat_normals(cells: IVec3, solid: impl Fn(IVec3) -> bool) -> Vec<(Vec3, Vec3)> {
        let mut field = SolidField::new(IVec3::splat(-3), (cells + 7).as_uvec3(), &solid);
        let mut normals = Vec::new();
        for z in 0..cells.z {
            for y in 0..cells.y {
                for x in 0..cells.x {
                    let corners = OFFSETS.map(|(dx, dy, dz)| {
                        let pos = IVec3::new(x + dx as i32, y + dy as i32, z + dz as i32);
                        (pos.as_vec3() + 0.5, solid(pos))
                    });
                    triangles(corners, |triangle| {
                        for vertex in triangle.vertices {
                            normals.push((triangle.normal, field.smooth_normal(vertex, triangle.normal)));
                        }
                    });
                }
            }
        }

        assert!(!normals.is_empty());
        normals
    }

    #[test]
    fn flat_ground_has_upward_smooth_normals() {
        for (_, smooth) in smooth_and_flat_normals(IVec3::new(6, 6, 6), |pos| pos.y < 3) {
            assert!(smooth.angle_between(Vec3::Y) < 1e-5, "{smooth}");
        }
    }

    #[test]
    fn staircase_slope_gets_the_normal_of_its_plane() {
        // One block up for every two blocks along x
        let ideal = vec3(-1.0, 2.0, 0.0).normalize();
        let normals = smooth_and_flat_normals(IVec3::new(12, 8, 4), |pos| pos.y < pos.x.div_euclid(2) + 1);
        let flat_spread = normals.iter().map(|(flat, _)| flat.angle_between(ideal)).fold(0.0, f32::max);
        let smooth_spread = normals.iter().map(|(_, smooth)| smooth.angle_between(ideal)).fold(0.0, f32::max);
        assert!(flat_spread > 20f32.to_radians(), "{}", flat_spread.to_degrees());
        assert!(smooth_spread < 5f32.to_radians(), "{}", smooth_spread.to_degrees());
    }

    #[test]
    fn diagonal_slope_keeps_its_facet_normal() {
        for (flat, smooth) in smooth_and_flat_normals(IVec3::new(8, 8, 4), |pos| pos.y < pos.x) {
            assert!(smooth.angle_between(flat) < 2f32.to_radians(), "{flat} {smooth}");
        }
    }

    #[test]
    fn surrounded_vertex_falls_back_to_the_flat_normal() {
        let mut field = SolidField::new(IVec3::splat(-3), UVec3::splat(6), |_| true);
        assert_eq!(field.smooth_normal(vec3(0.5, 0.5, 0.0), Vec3::Z), Vec3::Z);
    }
}
