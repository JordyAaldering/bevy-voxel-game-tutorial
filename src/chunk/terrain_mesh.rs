//! The terrain mesh of a chunk, separate from the mesh of its blocks.
//!
//! Introduced in chapter 19, when terrain became smooth. The chunk generation (`voxel_world/generation.rs`) builds both
//! meshes in one task, and spawns an entity for each.

use super::{ChunkData, variant_seed};
use crate::{CHUNK_HEIGHT, CHUNK_WIDTH, ChunkNeighbors, MeshData, VoxelAtlas, VoxelCoord};

use bevy::prelude::*;

#[derive(Component)]
pub struct ChunkMeshes {
    pub voxels: Entity,
    pub terrain: Entity,
}

#[derive(Component)]
pub struct VoxelMesh;

#[derive(Component)]
pub struct TerrainMesh;

impl ChunkData {
    pub fn build_terrain_mesh(&self, neighbors: &ChunkNeighbors, atlas: &VoxelAtlas) -> Mesh {
        // self.build_density_terrain_mesh(neighbors, atlas)
        self.build_binary_terrain_mesh(neighbors, atlas)
    }

    /// Builds the binary marching-cubes mesh of the terrain voxels, with samples at voxel centres.
    ///
    /// Requires the north, east and north-east neighbours for the cells on the far border. From chapter
    /// 24 on it also replaces the facet normals with smooth lighting normals (see
    /// [`Self::terrain_solid_field`]), which read two voxels into all eight neighbours; textures and
    /// UVs still follow the facet normal.
    fn build_binary_terrain_mesh(&self, neighbors: &ChunkNeighbors, atlas: &VoxelAtlas) -> Mesh {
        use crate::marching::OFFSETS;

        let north = neighbors.north.as_deref().expect("Terrain meshing requires the north neighbor");
        let north_east = neighbors.north_east.as_deref().expect("Terrain meshing requires the north-east neighbor");
        let east = neighbors.east.as_deref().expect("Terrain meshing requires the east neighbor");

        let sample = |x: usize, y: usize, z: usize| {
            if y == CHUNK_HEIGHT {
                return None;
            }

            let chunk = match (x == CHUNK_WIDTH, z == CHUNK_WIDTH) {
                (false, false) => self,
                (false, true) => north,
                (true, false) => east,
                (true, true) => north_east,
            };

            Some((chunk, VoxelCoord::new(x % CHUNK_WIDTH, y, z % CHUNK_WIDTH)))
        };

        let index = |x: usize, y: usize, z: usize| x + (CHUNK_WIDTH + 1) * (y + (CHUNK_HEIGHT + 1) * z);

        let mut terrain_field = vec![false; (CHUNK_WIDTH + 1) * (CHUNK_HEIGHT + 1) * (CHUNK_WIDTH + 1)];
        for z in 0..=CHUNK_WIDTH {
            for y in 0..=CHUNK_HEIGHT {
                for x in 0..=CHUNK_WIDTH {
                    terrain_field[index(x, y, z)] = sample(x, y, z).is_some_and(|(chunk, pos)| chunk[pos].is_terrain());
                }
            }
        }

        let mut mesh = MeshData::new(atlas.layout());
        for z in 0..CHUNK_WIDTH {
            for y in 0..CHUNK_HEIGHT {
                for x in 0..CHUNK_WIDTH {
                    let corners = OFFSETS.map(|(dx, dy, dz)| {
                        let (x, y, z) = (x + dx, y + dy, z + dz);
                        (vec3(x as f32 + 0.5, y as f32 + 0.5, z as f32 + 0.5), terrain_field[index(x, y, z)])
                    });

                    if corners.iter().all(|corner| corner.1) || corners.iter().all(|corner| !corner.1) {
                        continue;
                    }

                    let samples = OFFSETS.map(|(dx, dy, dz)| sample(x + dx, y + dy, z + dz));
                    #[cfg(since23)]
                    {
                        // The surface is lit by the brightest voxel around it
                        let light = OFFSETS
                            .map(|(dx, dy, dz)| {
                                self.light_at(neighbors, IVec3::new((x + dx) as i32, (y + dy) as i32, (z + dz) as i32))
                            })
                            .into_iter()
                            .fold(Vec2::ZERO, Vec2::max);
                        mesh.set_light(light);
                    }
                    mesh.add_binary_marching_cube(corners, |corner, direction| {
                        let (chunk, pos) = samples[corner].expect("A solid terrain sample must reference a voxel");
                        let voxel = chunk[pos];
                        Some(atlas.texture(voxel, direction, variant_seed(chunk.coord, pos)))
                    });
                }
            }
        }

        #[cfg(since24)]
        // Light with the smooth surface the voxels approximate, not the facets
        {
            let mut field = self.terrain_solid_field(neighbors);
            mesh.map_normals(|position, flat| field.smooth_normal(position, flat));
        }

        mesh.build()
    }

    /// The terrain occupancy around this chunk, for [`crate::marching::SolidField::smooth_normal`].
    ///
    /// Voxel `(x, y, z)` of this chunk is index `(x, y, z)`, matching the mesh space of
    /// [`Self::build_binary_terrain_mesh`] (centres at `i + 0.5`). The box reaches two voxels past every
    /// side, which covers the blur radius of every vertex and reads into all eight neighbours, so equal
    /// world positions get equal normals in both chunks. Below the world counts as solid and above it as
    /// air. A missing neighbour (only in tests; meshing requires all eight) repeats the nearest column of
    /// this chunk.
    ///
    /// Cost: 37 x 69 x 37 (about 94k) voxel reads, once per terrain mesh.
    #[cfg(since24)]
    fn terrain_solid_field(&self, neighbors: &ChunkNeighbors) -> crate::marching::SolidField {
        let width = CHUNK_WIDTH as i32;
        let height = CHUNK_HEIGHT as i32;
        let solid = |pos: IVec3| {
            if pos.y < 0 {
                return true;
            }
            if pos.y >= height {
                return false;
            }

            let (dx, dz) = (pos.x.div_euclid(width), pos.z.div_euclid(width));
            let (chunk, x, z) = match neighbors.at(dx, dz) {
                Some(chunk) => (chunk, pos.x.rem_euclid(width), pos.z.rem_euclid(width)),
                // `at(0, 0)` is `None` too: this chunk, where clamping changes nothing
                None => (self, pos.x.clamp(0, width - 1), pos.z.clamp(0, width - 1)),
            };
            chunk[VoxelCoord::new(x as usize, pos.y as usize, z as usize)].is_terrain()
        };

        crate::marching::SolidField::new(
            IVec3::splat(-2),
            UVec3::new(CHUNK_WIDTH as u32 + 5, CHUNK_HEIGHT as u32 + 5, CHUNK_WIDTH as u32 + 5),
            solid,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{BlockType, ChunkCoord, TerrainType, VoxelType, build_voxel_atlas};
    use bevy::mesh::VertexAttributeValues;
    use std::sync::Arc;

    #[test]
    fn flat_terrain_keeps_a_flat_surface_across_chunk_edges() {
        let coord = ChunkCoord::new(0, 0);
        let mut chunks = bevy::platform::collections::HashMap::default();
        for z in -1..=1 {
            for x in -1..=1 {
                let coord = ChunkCoord::new(x, z);
                let mut chunk = ChunkData::new(coord, Entity::PLACEHOLDER);
                for z in 0..CHUNK_WIDTH {
                    for x in 0..CHUNK_WIDTH {
                        for y in 0..3 {
                            chunk[VoxelCoord::new(x, y, z)] = VoxelType::from_terrain(TerrainType::Stone);
                        }
                    }
                }
                chunks.insert(coord, Arc::new(chunk));
            }
        }
        let mut images = Assets::<Image>::default();
        let (atlas, _) = build_voxel_atlas(&mut images).unwrap();
        let neighbors = ChunkNeighbors::from(coord, &chunks);
        let mesh = chunks[&coord].build_terrain_mesh(&neighbors, &atlas);
        let Some(VertexAttributeValues::Float32x3(positions)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION) else {
            panic!("missing positions")
        };
        let area: f32 = positions
            .chunks_exact(3)
            .map(|triangle| {
                let [a, b, c] = [triangle[0], triangle[1], triangle[2]].map(Vec3::from_array);
                (b - a).cross(c - a).length() / 2.0
            })
            .sum();
        assert_eq!(area, (CHUNK_WIDTH * CHUNK_WIDTH) as f32);
        assert!(positions.iter().all(|position| position[1] == 3.0));

        #[cfg(since24)]
        // Smooth lighting normals of flat ground point straight up, also on the borders
        {
            let Some(VertexAttributeValues::Float32x3(normals)) = mesh.attribute(Mesh::ATTRIBUTE_NORMAL) else {
                panic!("missing normals")
            };
            assert!(normals.iter().all(|&normal| Vec3::from_array(normal).angle_between(Vec3::Y) < 1e-5));
        }
    }

    #[test]
    #[cfg(since24)]
    fn smooth_normals_match_across_chunk_borders() {
        let width = CHUNK_WIDTH as i32;
        let mut chunks = bevy::platform::collections::HashMap::default();
        for cz in -1..=1 {
            for cx in -1..=2 {
                let coord = ChunkCoord::new(cx, cz);
                let mut chunk = ChunkData::new(coord, Entity::PLACEHOLDER);
                for z in 0..CHUNK_WIDTH {
                    for x in 0..CHUNK_WIDTH {
                        // A slope that rises along x and z, across the border between chunks 0 and 1
                        let (wx, wz) = (cx * width + x as i32, cz * width + z as i32);
                        let height = (10 + wx.div_euclid(2) + wz.div_euclid(3)).clamp(1, CHUNK_HEIGHT as i32 - 1);
                        for y in 0..height as usize {
                            chunk[VoxelCoord::new(x, y, z)] = VoxelType::from_terrain(TerrainType::Stone);
                        }
                    }
                }
                chunks.insert(coord, Arc::new(chunk));
            }
        }

        let mut images = Assets::<Image>::default();
        let (atlas, _) = build_voxel_atlas(&mut images).unwrap();
        let [west, east] = [ChunkCoord::new(0, 0), ChunkCoord::new(1, 0)].map(|coord| {
            let mesh = chunks[&coord].build_terrain_mesh(&ChunkNeighbors::from(coord, &chunks), &atlas);
            let (Some(VertexAttributeValues::Float32x3(positions)), Some(VertexAttributeValues::Float32x3(normals))) =
                (mesh.attribute(Mesh::ATTRIBUTE_POSITION), mesh.attribute(Mesh::ATTRIBUTE_NORMAL))
            else {
                panic!("missing positions or normals")
            };
            positions
                .iter()
                .zip(normals)
                .map(|(&position, &normal)| (Vec3::from_array(position), Vec3::from_array(normal)))
                .collect::<Vec<_>>()
        });

        // The west mesh's last cells end at x = CHUNK_WIDTH + 0.5, where the east mesh's first cells start
        let border = CHUNK_WIDTH as f32 + 0.5;
        let mut shared = 0;
        for &(position, normal) in west.iter().filter(|(position, _)| position.x == border) {
            let local = position - Vec3::X * CHUNK_WIDTH as f32;
            for &(_, other) in east.iter().filter(|(other, _)| *other == local) {
                assert!(normal.angle_between(other) < 1e-5, "{position}: {normal} vs {other}");
                shared += 1;
            }
        }

        assert!(shared > 0);
    }

    #[test]
    fn terrain_mesh_ignores_density_and_uses_neighboring_chunks() {
        let coord = ChunkCoord::new(0, 0);
        let mut chunk = ChunkData::new(coord, Entity::PLACEHOLDER);
        let voxel = VoxelType::from_terrain(TerrainType::Stone);
        let edge = VoxelCoord::new(CHUNK_WIDTH - 1, 10, CHUNK_WIDTH - 1);
        chunk[edge] = voxel;
        let mut chunks = bevy::platform::collections::HashMap::default();
        for coord in [ChunkCoord::new(1, 0), ChunkCoord::new(0, 1), ChunkCoord::new(1, 1)] {
            chunks.insert(coord, Arc::new(ChunkData::new(coord, Entity::PLACEHOLDER)));
        }
        let diagonal = ChunkCoord::new(1, 1);
        let diagonal_pos = VoxelCoord::new(0, 10, 0);
        Arc::make_mut(chunks.get_mut(&diagonal).unwrap())[diagonal_pos] = voxel;
        let neighbors = ChunkNeighbors::from(coord, &chunks);
        let mut images = Assets::<Image>::default();
        let (atlas, _) = build_voxel_atlas(&mut images).unwrap();
        let first = chunk.build_terrain_mesh(&neighbors, &atlas);
        let second = chunk.build_terrain_mesh(&neighbors, &atlas);
        let Some(VertexAttributeValues::Float32x3(positions)) = first.attribute(Mesh::ATTRIBUTE_POSITION) else {
            panic!("missing positions")
        };
        assert!(!positions.is_empty());
        assert_eq!(first.attribute(Mesh::ATTRIBUTE_POSITION), second.attribute(Mesh::ATTRIBUTE_POSITION));

        Arc::make_mut(chunks.get_mut(&diagonal).unwrap())[diagonal_pos] = VoxelType::AIR;
        let without_diagonal = chunk.build_terrain_mesh(&ChunkNeighbors::from(coord, &chunks), &atlas);
        assert_ne!(first.attribute(Mesh::ATTRIBUTE_POSITION), without_diagonal.attribute(Mesh::ATTRIBUTE_POSITION));

        Arc::make_mut(chunks.get_mut(&diagonal).unwrap())[diagonal_pos] = VoxelType::from_block(BlockType::Log);
        let diagonal_block = chunk.build_terrain_mesh(&ChunkNeighbors::from(coord, &chunks), &atlas);
        assert_eq!(
            diagonal_block.attribute(Mesh::ATTRIBUTE_POSITION),
            without_diagonal.attribute(Mesh::ATTRIBUTE_POSITION)
        );
    }

    #[test]
    fn blocks_do_not_affect_terrain_meshes() {
        let coord = ChunkCoord::new(0, 0);
        let mut chunk = ChunkData::new(coord, Entity::PLACEHOLDER);
        let mut chunks = bevy::platform::collections::HashMap::default();
        for coord in [ChunkCoord::new(1, 0), ChunkCoord::new(0, 1), ChunkCoord::new(1, 1)] {
            chunks.insert(coord, Arc::new(ChunkData::new(coord, Entity::PLACEHOLDER)));
        }
        let neighbors = ChunkNeighbors::from(coord, &chunks);
        let mut images = Assets::<Image>::default();
        let (atlas, _) = build_voxel_atlas(&mut images).unwrap();
        let terrain_pos = VoxelCoord::new(10, 10, 10);
        let block_pos = VoxelCoord::new(11, 10, 10);
        chunk[block_pos] = VoxelType::from_block(BlockType::Log);
        let blocks_only = chunk.build_terrain_mesh(&neighbors, &atlas);
        let Some(VertexAttributeValues::Float32x3(positions)) = blocks_only.attribute(Mesh::ATTRIBUTE_POSITION) else {
            panic!("missing positions")
        };
        assert!(positions.is_empty());

        chunk[terrain_pos] = VoxelType::from_terrain(TerrainType::Stone);
        let next_to_block = chunk.build_terrain_mesh(&neighbors, &atlas);
        let Some(VertexAttributeValues::Float32x3(positions)) = next_to_block.attribute(Mesh::ATTRIBUTE_POSITION)
        else {
            panic!("missing positions")
        };
        assert!(!positions.is_empty());
        chunk[block_pos] = VoxelType::AIR;
        let next_to_air = chunk.build_terrain_mesh(&neighbors, &atlas);
        for attribute in [Mesh::ATTRIBUTE_POSITION, Mesh::ATTRIBUTE_NORMAL, Mesh::ATTRIBUTE_UV_0] {
            assert_eq!(next_to_block.attribute(attribute), next_to_air.attribute(attribute));
        }
    }
}
