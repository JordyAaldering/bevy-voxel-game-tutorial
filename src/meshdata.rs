use crate::Direction;

use bevy::{
    asset::RenderAssetUsages,
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
};

/// The vertex data of one mesh, built up quad by quad and turned into a Bevy [`Mesh`] with
/// [`MeshData::build`].
///
/// Each quad adds four vertices (with their normals and UVs) and six indices. Chapter 7 replaces this
/// struct with a version that borrows the texture atlas, so that `add_quad` can look up a texture's UVs.
/// Keep the shared methods in sync with the `since07` version.
#[cfg(until06)]
#[derive(Default)]
pub struct MeshData {
    vertices: Vec<Vec3>,
    indices: Vec<u32>,
    normals: Vec<Vec3>,
    uvs: Vec<Vec2>,
}

/// The vertex data of one mesh, built up quad by quad and turned into a Bevy [`Mesh`] with
/// [`MeshData::build`].
///
/// It borrows the [`TextureAtlasLayout`] so that `add_quad` can turn a texture index into the UVs of
/// that tile; the borrow is why the struct has a lifetime. Keep the shared methods in sync with the
/// `until06` version.
#[cfg(since07)]
pub struct MeshData<'a> {
    atlas: &'a TextureAtlasLayout,
    vertices: Vec<Vec3>,
    indices: Vec<u32>,
    normals: Vec<Vec3>,
    uvs: Vec<Vec2>,
    /// `(block, sky)` light per vertex
    #[cfg(since23)]
    lights: Vec<Vec2>,
    #[cfg(since23)]
    light: Vec2,
}

#[cfg(until06)]
impl MeshData {
    /// Consumes the data and turns it into a triangle-list [`Mesh`].
    ///
    /// The vecs are moved into the mesh attributes, so nothing is copied. An empty `MeshData` gives an
    /// empty mesh. Keep in sync with the `since07` version.
    pub fn build(self) -> Mesh {
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.vertices)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.normals)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.uvs)
            .with_inserted_indices(Indices::U32(self.indices))
    }

    /// Appends the face of the unit voxel at `origin` that faces `direction`: 4 vertices (with
    /// normals and UVs that cover the whole texture) and 6 indices.
    #[cfg(until05)]
    pub fn add_quad(&mut self, direction: Direction, origin: Vec3) {
        let start = self.vertices.len() as u32;
        self.indices.extend(quad_indices(start));
        self.vertices.extend(quad_vertices(direction, origin));
        self.normals.extend(quad_normals(direction));
        self.uvs.extend(quad_uvs());
    }

    /// Appends the face of the unit voxel at `origin` that faces `direction`, like the chapter 3
    /// version, but with the given texture-atlas `uvs` (one per vertex).
    #[cfg(only06)]
    pub fn add_quad(&mut self, direction: Direction, origin: Vec3, uvs: [Vec2; 4]) {
        let start = self.vertices.len() as u32;
        self.indices.extend(quad_indices(start));
        self.vertices.extend(quad_vertices(direction, origin));
        self.normals.extend(quad_normals(direction));
        self.uvs.extend(uvs);
    }
}

#[cfg(since07)]
impl<'a> MeshData<'a> {
    pub fn new(atlas: &'a TextureAtlasLayout) -> Self {
        Self {
            atlas,
            vertices: Vec::new(),
            indices: Vec::new(),
            normals: Vec::new(),
            uvs: Vec::new(),
            #[cfg(since23)]
            lights: Vec::new(),
            #[cfg(since23)]
            light: Vec2::ZERO,
        }
    }

    /// Sets the normalised `(block, sky)` light of all vertices that are added from now on.
    #[cfg(since23)]
    pub fn set_light(&mut self, light: Vec2) {
        self.light = light;
    }

    /// Consumes the data and turns it into a triangle-list [`Mesh`].
    ///
    /// The vecs are moved into the mesh attributes, so nothing is copied. An empty `MeshData` gives an
    /// empty mesh. Keep in sync with the `until06` version.
    pub fn build(self) -> Mesh {
        let mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.vertices)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.normals)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.uvs)
            .with_inserted_indices(Indices::U32(self.indices));

        #[cfg(since23)]
        // Read by the chunk material; this is the otherwise unused second UV set
        let mesh = mesh.with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, self.lights);

        mesh
    }

    pub fn add_quad(&mut self, direction: Direction, origin: Vec3, texture: usize) {
        let start = self.vertices.len() as u32;
        self.indices.extend(quad_indices(start));
        self.vertices.extend(quad_vertices(direction, origin));
        self.normals.extend(quad_normals(direction));
        self.uvs.extend(quad_uvs(self.atlas, texture));
        #[cfg(since23)]
        self.lights.extend([self.light; 4]);
    }

    /// Appends a triangle with mesh-local positions and atlas-space UVs.
    #[cfg(since19)]
    pub fn add_triangle(&mut self, vertices: [Vec3; 3], normals: [Vec3; 3], uvs: [Vec2; 3]) {
        let start = self.vertices.len() as u32;
        self.indices.extend([start, start + 1, start + 2]);
        self.vertices.extend(vertices);
        self.normals.extend(normals);
        self.uvs.extend(uvs);
        #[cfg(since23)]
        self.lights.extend([self.light; 3]);
    }

    /// Replaces every vertex normal with `f(position, normal)`, for example to turn the facet normals of
    /// terrain into smooth lighting normals ([`crate::marching::SolidField::smooth_normal`]).
    ///
    /// It runs on the finished vertex data, so texture and UV choice (which use the facet normal) have
    /// already happened. Positions are mesh-local; one call per vertex, shared vertices included.
    #[cfg(since24)]
    pub fn map_normals(&mut self, mut f: impl FnMut(Vec3, Vec3) -> Vec3) {
        for (normal, &position) in self.normals.iter_mut().zip(&self.vertices) {
            *normal = f(position, *normal);
        }
    }

    /// Polygonizes binary terrain samples at voxel centers.
    #[cfg(since19)]
    pub fn add_binary_marching_cube(
        &mut self,
        corners: [(Vec3, bool); 8],
        texture: impl Fn(usize, Direction) -> Option<usize>,
    ) {
        crate::marching::triangles(
            corners,
            |crate::marching::Triangle {
                 vertices,
                 normal,
                 solid_corner,
             }| {
                let direction = normal_direction(normal);
                let Some(texture) = texture(solid_corner, direction) else {
                    return;
                };

                let uv_quad = quad_uvs(self.atlas, texture);
                let uvs = vertices.map(|position| {
                    let local = position - corners[0].0;
                    let (u, v) = match direction {
                        Direction::Right => (1.0 - local.z, 1.0 - local.y),
                        Direction::Left => (local.z, 1.0 - local.y),
                        Direction::Top => (local.x, local.z),
                        Direction::Bottom => (local.x, 1.0 - local.z),
                        Direction::Front => (local.x, 1.0 - local.y),
                        Direction::Back => (1.0 - local.x, 1.0 - local.y),
                    };

                    vec2(
                        uv_quad[0].x + u * (uv_quad[1].x - uv_quad[0].x),
                        uv_quad[2].y + v * (uv_quad[0].y - uv_quad[2].y),
                    )
                });

                self.add_triangle(vertices, [normal; 3], uvs);
            },
        );
    }
}

/// The vertices for a quad in the given direction.
///
/// ```text
///     (0,1,0)—————————————(1,1,0)
///         / |            / |
///        /  |           /  |
/// (0,1,1)————————(1,1,1)   |
///       |   |          |   |
///       |   |          |   |
///       |  (0,0,0)—————|——(1,0,0)
///       | /            | /
///       |/             |/
/// (0,0,1)——————————————(1,0,1)
/// ```
pub fn quad_vertices(direction: Direction, origin: Vec3) -> [Vec3; 4] {
    match direction {
        Direction::Right => [
            origin + Vec3::X + Vec3::Z,
            origin + Vec3::X,
            origin + Vec3::X + Vec3::Y + Vec3::Z,
            origin + Vec3::X + Vec3::Y,
        ],
        Direction::Left => [origin, origin + Vec3::Z, origin + Vec3::Y, origin + Vec3::Y + Vec3::Z],
        Direction::Top => [
            origin + Vec3::Y + Vec3::Z,
            origin + Vec3::X + Vec3::Y + Vec3::Z,
            origin + Vec3::Y,
            origin + Vec3::X + Vec3::Y,
        ],
        Direction::Bottom => [origin, origin + Vec3::X, origin + Vec3::Z, origin + Vec3::X + Vec3::Z],
        Direction::Front => [
            origin + Vec3::Z,
            origin + Vec3::X + Vec3::Z,
            origin + Vec3::Y + Vec3::Z,
            origin + Vec3::X + Vec3::Y + Vec3::Z,
        ],
        Direction::Back => [origin + Vec3::X, origin, origin + Vec3::X + Vec3::Y, origin + Vec3::Y],
    }
}

/// The vertex indices for a quad (two triangles).
///
/// ```text
/// 2————3
/// | \  |
/// |  \ |
/// 0————1
/// ```
fn quad_indices(start: u32) -> [u32; 6] {
    [
        // First triangle
        start + 0, // Bottom left
        start + 1, // Bottom right
        start + 2, // Top left
        // Second triangle
        start + 2, // Top left
        start + 1, // Bottom right
        start + 3, // Top right
    ]
}

/// The normals of the corners of a quad.
fn quad_normals(direction: Direction) -> [Vec3; 4] {
    let normal = match direction {
        Direction::Right => Vec3::X,
        Direction::Left => Vec3::NEG_X,
        Direction::Top => Vec3::Y,
        Direction::Bottom => Vec3::NEG_Y,
        Direction::Front => Vec3::Z,
        Direction::Back => Vec3::NEG_Z,
    };
    [normal; 4]
}

/// The UV coordinates of the corners of a quad.
///
/// Note that the y-axis is flipped in UV coordinates;
/// the bottom left vertex has $y = 1$ in UV coordinates.
#[cfg(until05)]
fn quad_uvs() -> [Vec2; 4] {
    [
        vec2(0.0, 1.0), // Bottom left
        vec2(1.0, 1.0), // Bottom right
        vec2(0.0, 0.0), // Top left
        vec2(1.0, 0.0), // Top right
    ]
}

#[cfg(since07)]
fn quad_uvs(atlas: &TextureAtlasLayout, index: usize) -> [Vec2; 4] {
    let rect = atlas.textures[index];
    let size = atlas.size.as_vec2();
    // Inset a little bit so that we don't sample neighboring tiles, causing thin white lines
    let inset = Vec2::splat(0.01);
    let min = (rect.min.as_vec2() + inset) / size;
    let max = (rect.max.as_vec2() - inset) / size;
    [
        vec2(min.x, max.y), // Bottom left
        vec2(max.x, max.y), // Bottom right
        vec2(min.x, min.y), // Top left
        vec2(max.x, min.y), // Top right
    ]
}

#[cfg(since19)]
fn normal_direction(normal: Vec3) -> Direction {
    let abs = normal.abs();
    if abs.y >= abs.x && abs.y >= abs.z {
        if normal.y >= 0.0 {
            Direction::Top
        } else {
            Direction::Bottom
        }
    } else if abs.x >= abs.z {
        if normal.x >= 0.0 {
            Direction::Right
        } else {
            Direction::Left
        }
    } else if normal.z >= 0.0 {
        Direction::Front
    } else {
        Direction::Back
    }
}

#[cfg(all(test, since19))]
mod binary_marching_tests {
    use super::*;
    use bevy::mesh::VertexAttributeValues;
    use std::collections::BTreeSet;

    const CORNERS: [Vec3; 8] = [
        Vec3::new(0.0, 0.0, 0.0),
        Vec3::new(1.0, 0.0, 0.0),
        Vec3::new(1.0, 0.0, 1.0),
        Vec3::new(0.0, 0.0, 1.0),
        Vec3::new(0.0, 1.0, 0.0),
        Vec3::new(1.0, 1.0, 0.0),
        Vec3::new(1.0, 1.0, 1.0),
        Vec3::new(0.0, 1.0, 1.0),
    ];

    fn geometry(mask: u8, origin: Vec3) -> Mesh {
        let atlas = TextureAtlasLayout::from_grid(UVec2::splat(16), 1, 1, None, None);
        let mut data = MeshData::new(&atlas);
        let corners = std::array::from_fn(|i| (CORNERS[i] + origin, mask & (1 << i) != 0));
        data.add_binary_marching_cube(corners, |_, _| Some(0));
        data.build()
    }

    fn positions(mesh: &Mesh) -> &[[f32; 3]] {
        let Some(VertexAttributeValues::Float32x3(positions)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION) else {
            panic!("missing positions")
        };
        positions
    }

    #[test]
    fn all_binary_cases_produce_nondegenerate_triangles() {
        for mask in 0u8..=255 {
            let mesh = geometry(mask, Vec3::ZERO);
            let positions = positions(&mesh);
            let Some(VertexAttributeValues::Float32x3(normals)) = mesh.attribute(Mesh::ATTRIBUTE_NORMAL) else {
                panic!("missing normals")
            };
            assert_eq!(positions.is_empty(), mask == 0 || mask == 255, "mask {mask}");
            for (vertices, normals) in positions.chunks_exact(3).zip(normals.chunks_exact(3)) {
                let cross = (Vec3::from_array(vertices[1]) - Vec3::from_array(vertices[0]))
                    .cross(Vec3::from_array(vertices[2]) - Vec3::from_array(vertices[0]));
                assert!(cross.length_squared() > 1e-10, "mask {mask}");
                assert!(cross.normalize().dot(Vec3::from_array(normals[0])) > 0.999, "mask {mask}");
                assert!(vertices.iter().flatten().all(|v| (0.0..=1.0).contains(v)), "mask {mask}");
                assert!(
                    vertices.iter().all(|p| p.iter().filter(|&&v| v == 0.5).count() == 1
                        && p.iter().all(|&v| v == 0.0 || v == 0.5 || v == 1.0)),
                    "mask {mask}"
                );
            }
        }
    }

    #[test]
    fn adjacent_triangles_have_consistent_winding() {
        for mask in 0u8..=255 {
            let mesh = geometry(mask, Vec3::ZERO);
            let triangles: Vec<_> = positions(&mesh).chunks_exact(3).collect();
            for (i, first) in triangles.iter().enumerate() {
                for second in &triangles[..i] {
                    for a in 0..3 {
                        for b in 0..3 {
                            assert!(
                                first[a] != second[b] || first[(a + 1) % 3] != second[(b + 1) % 3],
                                "same directed edge in mask {mask}"
                            );
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn diagonal_surface_is_planar() {
        let mesh = geometry(0b1011_1011, Vec3::ZERO);
        assert!(positions(&mesh).iter().all(|p| (p[0] + p[2] - 1.5).abs() < 1e-6));
    }

    #[test]
    fn l_contours_form_flat_and_planar_faces_without_center_vertices() {
        for missing in 0..4 {
            for upper in [false, true] {
                let mask = (0b1111 ^ (1 << missing)) << if upper { 4 } else { 0 };
                let mesh = geometry(mask, Vec3::ZERO);
                let positions = positions(&mesh);
                assert_eq!(positions.len(), 9, "mask {mask}");
                assert!(
                    positions.iter().all(|p| {
                        p.iter().filter(|&&v| v == 0.5).count() == 1
                            && p.iter().all(|&v| v == 0.0 || v == 0.5 || v == 1.0)
                    }),
                    "mask {mask}"
                );
                let triangles: Vec<_> = positions.chunks_exact(3).collect();
                assert_eq!(
                    triangles.iter().filter(|triangle| triangle.iter().all(|p| p[1] == 0.5)).count(),
                    1,
                    "mask {mask}"
                );
                let slopes: Vec<_> = triangles
                    .iter()
                    .filter(|triangle| !triangle.iter().all(|p| p[1] == 0.5))
                    .map(|triangle| {
                        let [a, b, c] = [triangle[0], triangle[1], triangle[2]].map(Vec3::from_array);
                        (b - a).cross(c - a).normalize()
                    })
                    .collect();
                assert_eq!(slopes.len(), 2);
                assert!(slopes[0].dot(slopes[1]) > 0.99999, "mask {mask}");
            }
        }
    }

    #[test]
    fn samples_without_material_do_not_produce_triangles() {
        let atlas = TextureAtlasLayout::from_grid(UVec2::splat(16), 1, 1, None, None);
        let mut data = MeshData::new(&atlas);
        let corners = std::array::from_fn(|i| (CORNERS[i], i == 0 || i == 1));
        data.add_binary_marching_cube(corners, |corner, _| (corner == 0).then_some(0));
        let mesh = data.build();
        let positions = positions(&mesh);
        assert!(!positions.is_empty());
        assert!(
            positions
                .chunks_exact(3)
                .all(|triangle| { (triangle[0][0] + triangle[1][0] + triangle[2][0]) / 3.0 <= 0.5 })
        );
    }

    fn face_segments(mesh: &Mesh) -> BTreeSet<((i32, i32), (i32, i32))> {
        let mut segments = BTreeSet::new();
        for triangle in positions(mesh).chunks_exact(3) {
            for (a, b) in [(0, 1), (1, 2), (2, 0)] {
                let (a, b) = (triangle[a], triangle[b]);
                if (a[0] - 1.0).abs() < 1e-6 && (b[0] - 1.0).abs() < 1e-6 {
                    let point =
                        |p: [f32; 3]| ((p[1] * 1_000_000.0).round() as i32, (p[2] * 1_000_000.0).round() as i32);
                    let (a, b) = (point(a), point(b));
                    if a != b {
                        segments.insert((a, b));
                    }
                }
            }
        }
        segments
    }

    #[test]
    fn adjacent_cells_resolve_all_shared_faces_consistently() {
        let left_meshes: Vec<_> = (0u8..=255).map(|mask| face_segments(&geometry(mask, Vec3::ZERO))).collect();
        let right_meshes: Vec<_> = (0u8..=255)
            .map(|mask| {
                face_segments(&geometry(mask, Vec3::X)).into_iter().map(|(a, b)| (b, a)).collect::<BTreeSet<_>>()
            })
            .collect();
        for face in 0u8..16 {
            for left_other in 0u8..16 {
                for right_other in 0u8..16 {
                    let mut left = 0u8;
                    let mut right = 0u8;
                    for (i, (l, r)) in [(1, 0), (2, 3), (6, 7), (5, 4)].into_iter().enumerate() {
                        if face & (1 << i) != 0 {
                            left |= 1 << l;
                            right |= 1 << r;
                        }
                    }
                    for (i, (l, r)) in [(0, 1), (3, 2), (7, 6), (4, 5)].into_iter().enumerate() {
                        if left_other & (1 << i) != 0 {
                            left |= 1 << l;
                        }
                        if right_other & (1 << i) != 0 {
                            right |= 1 << r;
                        }
                    }
                    assert_eq!(
                        left_meshes[left as usize], right_meshes[right as usize],
                        "face {face}, left {left_other}, right {right_other}",
                    );
                }
            }
        }
    }
}
