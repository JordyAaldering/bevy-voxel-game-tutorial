use bevy::prelude::*;

/// Whether terrain samples touching diagonally across a face are connected.
const CONNECT_DIAGONALS: bool = true;

pub const OFFSETS: [(usize, usize, usize); 8] = [
    (0, 0, 0),
    (1, 0, 0),
    (1, 0, 1),
    (0, 0, 1),
    (0, 1, 0),
    (1, 1, 0),
    (1, 1, 1),
    (0, 1, 1),
];

pub struct Triangle {
    pub vertices: [Vec3; 3],
    pub normal: Vec3,
    pub solid_corner: usize,
}

/// Visits the triangles of a binary terrain cell, with outward normals and a nearby solid corner.
/// Corner positions and occupancy must be supplied in [`OFFSETS`] order.
pub fn triangles(corners: [(Vec3, bool); 8], mut visit: impl FnMut(Triangle)) {
    let solid = corners.map(|(_, solid)| solid);
    const EDGES: [(usize, usize); 12] = [
        (0, 1),
        (1, 2),
        (2, 3),
        (3, 0),
        (4, 5),
        (5, 6),
        (6, 7),
        (7, 4),
        (0, 4),
        (1, 5),
        (2, 6),
        (3, 7),
    ];

    // Each face lists corners and edges in the same cyclic order.
    const FACES: [([usize; 4], [usize; 4]); 6] = [
        ([0, 1, 2, 3], [0, 1, 2, 3]),
        ([4, 5, 6, 7], [4, 5, 6, 7]),
        ([0, 1, 5, 4], [0, 9, 4, 8]),
        ([3, 2, 6, 7], [2, 10, 6, 11]),
        ([0, 3, 7, 4], [3, 11, 7, 8]),
        ([1, 2, 6, 5], [1, 10, 5, 9]),
    ];

    if solid.iter().all(|&value| value) || solid.iter().all(|&value| !value) {
        return;
    }

    let mut points = [Vec3::ZERO; 12];
    let mut links = [[usize::MAX; 2]; 12];
    for (i, &(a, b)) in EDGES.iter().enumerate() {
        if solid[a] != solid[b] {
            points[i] = corners[a].0.lerp(corners[b].0, 0.5);
        }
    }

    let mut connect = |a: usize, b: usize| {
        for (from, to) in [(a, b), (b, a)] {
            let slot = links[from]
                .iter_mut()
                .find(|link| **link == usize::MAX)
                .expect("A marching-cube edge must have at most two connections");
            *slot = to;
        }
    };

    for (face, edges) in FACES {
        let crossings: Vec<_> = (0..4).filter(|&i| solid[face[i]] != solid[face[(i + 1) % 4]]).collect();

        match crossings.as_slice() {
            [] => {}
            [a, b] => connect(edges[*a], edges[*b]),
            [_, _, _, _] => {
                // Both cells sharing a face must resolve its ambiguity identically.
                for i in 0..4 {
                    if solid[face[i]] != CONNECT_DIAGONALS {
                        connect(edges[(i + 3) % 4], edges[i]);
                    }
                }
            }
            _ => unreachable!("A cube face has an even number of crossings"),
        }
    }

    let mut visited = [false; 12];
    for start in 0..12 {
        if links[start][0] == usize::MAX || visited[start] {
            continue;
        }

        let mut contour = Vec::new();
        let mut previous = usize::MAX;
        let mut current = start;
        loop {
            assert!(!visited[current], "Invalid marching-cube contour");
            visited[current] = true;
            contour.push(points[current]);
            let next = if links[current][0] != previous {
                links[current][0]
            } else {
                links[current][1]
            };
            assert_ne!(next, usize::MAX, "Open marching-cube contour");
            if next == start {
                break;
            }
            previous = current;
            current = next;
        }

        for [a, b, c] in triangulate_contour(&contour, corners[0].0, corners[6].0) {
            let mut vertices = [contour[a], contour[b], contour[c]];
            let mut normal = (vertices[1] - vertices[0]).cross(vertices[2] - vertices[0]).normalize_or_zero();
            assert_ne!(normal, Vec3::ZERO, "Degenerate marching-cube triangle");

            let centroid = (vertices[0] + vertices[1] + vertices[2]) / 3.0;
            let solid_corner = (0..8)
                .filter(|&corner| solid[corner])
                .min_by(|&a, &b| {
                    corners[a].0.distance_squared(centroid).total_cmp(&corners[b].0.distance_squared(centroid))
                })
                .expect("A surface has a solid corner");

            let p = (centroid - corners[0].0) / (corners[6].0 - corners[0].0);
            let d = solid.map(|value| if value { 1.0 } else { 0.0 });
            let gradient = vec3(
                (d[1] - d[0]) * (1.0 - p.y) * (1.0 - p.z)
                    + (d[2] - d[3]) * (1.0 - p.y) * p.z
                    + (d[5] - d[4]) * p.y * (1.0 - p.z)
                    + (d[6] - d[7]) * p.y * p.z,
                (d[4] - d[0]) * (1.0 - p.x) * (1.0 - p.z)
                    + (d[5] - d[1]) * p.x * (1.0 - p.z)
                    + (d[7] - d[3]) * (1.0 - p.x) * p.z
                    + (d[6] - d[2]) * p.x * p.z,
                (d[3] - d[0]) * (1.0 - p.x) * (1.0 - p.y)
                    + (d[2] - d[1]) * p.x * (1.0 - p.y)
                    + (d[7] - d[4]) * (1.0 - p.x) * p.y
                    + (d[6] - d[5]) * p.x * p.y,
            );

            let outward = if gradient.length_squared() > 0.0 {
                -gradient
            } else {
                centroid - corners[solid_corner].0
            };

            if normal.dot(outward) < 0.0 {
                vertices.swap(1, 2);
                normal = -normal;
            }

            visit(Triangle {
                vertices,
                normal,
                solid_corner,
            });
        }
    }
}

/// Triangulates a contour using its edge crossings, preferring coplanar adjacent faces.
/// `min` and `max` are the cell's opposite corners; returned indices refer to `contour`.
fn triangulate_contour(contour: &[Vec3], min: Vec3, max: Vec3) -> Vec<[usize; 3]> {
    type Best = Option<(usize, f32, Vec<[usize; 3]>)>;

    /// Allows contour edges and internal diagonals that do not lie on a cell face.
    fn allowed_edge(contour: &[Vec3], min: Vec3, max: Vec3, a: usize, b: usize) -> bool {
        if b == a + 1 || (a == 0 && b == contour.len() - 1) {
            return true;
        }
        // An internal edge on a cube face would change the shared face contour.
        !(0..3).any(|axis| {
            contour[a][axis] == contour[b][axis] && (contour[a][axis] == min[axis] || contour[a][axis] == max[axis])
        })
    }

    /// Enumerates valid contour triangulations and retains the flattest candidate.
    fn search(
        contour: &[Vec3],
        min: Vec3,
        max: Vec3,
        pending: &mut Vec<(usize, usize)>,
        triangles: &mut Vec<[usize; 3]>,
        best: &mut Best,
    ) {
        let Some((a, b)) = pending.pop() else {
            let normals: Vec<_> = triangles
                .iter()
                .map(|&[a, b, c]| (contour[b] - contour[a]).cross(contour[c] - contour[a]).normalize())
                .collect();
            let mut coplanar = 0;
            let mut bending = 0.0;
            for i in 0..triangles.len() {
                for j in 0..i {
                    if triangles[i].iter().filter(|vertex| triangles[j].contains(vertex)).count() != 2 {
                        continue;
                    }
                    let dot = normals[i].dot(normals[j]).clamp(-1.0, 1.0);
                    coplanar += usize::from(dot > 1.0 - 1e-6);
                    bending += 1.0 - dot;
                }
            }
            // Favor larger flat patches, then the least bending between the remaining faces.
            if best.as_ref().is_none_or(|(best_coplanar, best_bending, _)| {
                coplanar > *best_coplanar || (coplanar == *best_coplanar && bending < *best_bending - 1e-6)
            }) {
                *best = Some((coplanar, bending, triangles.clone()));
            }
            return;
        };

        if b > a + 1 {
            for middle in a + 1..b {
                if !allowed_edge(contour, min, max, a, middle)
                    || !allowed_edge(contour, min, max, middle, b)
                    || (contour[middle] - contour[a]).cross(contour[b] - contour[a]).length_squared() < 1e-10
                {
                    continue;
                }
                triangles.push([a, middle, b]);
                pending.push((a, middle));
                pending.push((middle, b));
                search(contour, min, max, pending, triangles, best);
                pending.pop();
                pending.pop();
                triangles.pop();
            }
        } else {
            search(contour, min, max, pending, triangles, best);
        }
        pending.push((a, b));
    }

    if contour.len() == 3 {
        return vec![[0, 1, 2]];
    }
    let mut best = None;
    search(contour, min, max, &mut vec![(0, contour.len() - 1)], &mut Vec::new(), &mut best);
    best.expect("Marching-cube contour has no valid triangulation").2
}

/// How far, in blocks per axis, [`SolidField::smooth_normal`] looks around a vertex.
///
/// Two and a half sigmas: the weight at the cut-off is under 5%, so cutting the kernel to a box barely
/// tilts the result (a 45 degree slope stays within about 1 degree of its facets; at 2.0 it was 3.5
/// degrees off). Vertices sit on edge midpoints, so the voxels read are at most two indices past the two
/// voxels of the vertex's edge, which is how far a terrain edit reaches into other chunks' normals.
#[cfg(since24)]
const SMOOTH_NORMAL_RADIUS: f32 = 2.5;

/// Standard deviation, in blocks, of the Gaussian blur behind [`SolidField::smooth_normal`].
///
/// One block averages away the staircase of binary marching cubes (its ripple has a period of one or two
/// blocks) while still following hills that are a few blocks wide.
#[cfg(since24)]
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
#[cfg(since24)]
pub struct SolidField {
    min: IVec3,
    size: UVec3,
    solid: Vec<bool>,
    /// Blurred normal per vertex position (exact `f32` bits), `None` where the sum cancels out.
    /// Triangles do not share vertices, so each position is asked for 4 to 6 times.
    blurred: bevy::platform::collections::HashMap<[u32; 3], Option<Vec3>>,
}

#[cfg(since24)]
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
#[cfg(since24)]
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
    use super::*;

    #[test]
    fn face_diagonal_follows_configured_connectivity() {
        let corners = OFFSETS.map(|(x, y, z)| (vec3(x as f32, y as f32, z as f32), y == 0 && x == z));
        let mut edges = Vec::new();
        triangles(corners, |triangle| {
            for i in 0..3 {
                edges.push((triangle.vertices[i], triangle.vertices[(i + 1) % 3]));
            }
        });
        let a = vec3(0.5, 0.0, 0.0);
        let connected = vec3(1.0, 0.0, 0.5);
        let disconnected = vec3(0.0, 0.0, 0.5);
        let has_edge = |b| edges.iter().any(|&(u, v)| (u == a && v == b) || (u == b && v == a));
        assert_eq!(has_edge(connected), CONNECT_DIAGONALS);
        assert_eq!(has_edge(disconnected), !CONNECT_DIAGONALS);
    }

    /// Runs binary marching cubes over the cells with lower corner in `0..cells` and returns every vertex
    /// with its facet normal and smooth normal. The field is padded so that no lookup leaves it.
    #[cfg(since24)]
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
    #[cfg(since24)]
    fn flat_ground_has_upward_smooth_normals() {
        for (_, smooth) in smooth_and_flat_normals(IVec3::new(6, 6, 6), |pos| pos.y < 3) {
            assert!(smooth.angle_between(Vec3::Y) < 1e-5, "{smooth}");
        }
    }

    #[test]
    #[cfg(since24)]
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
    #[cfg(since24)]
    fn diagonal_slope_keeps_its_facet_normal() {
        for (flat, smooth) in smooth_and_flat_normals(IVec3::new(8, 8, 4), |pos| pos.y < pos.x) {
            assert!(smooth.angle_between(flat) < 2f32.to_radians(), "{flat} {smooth}");
        }
    }

    #[test]
    #[cfg(since24)]
    fn surrounded_vertex_falls_back_to_the_flat_normal() {
        let mut field = SolidField::new(IVec3::splat(-3), UVec3::splat(6), |_| true);
        assert_eq!(field.smooth_normal(vec3(0.5, 0.5, 0.0), Vec3::Z), Vec3::Z);
    }
}
