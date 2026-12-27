//! Picks what the player is looking at: a voxel or a placed mesh structure.
//!
//! Introduced in chapter 22. It is a plain module with a `SystemParam`, used by `TargetFinder` in `player/target.rs`;
//! it finds mesh structures through their [`PlacedMesh`] component.

use super::PlacedMesh;
use crate::{VoxelHit, WorldCoord, find_voxel};

use bevy::{
    ecs::system::SystemParam,
    picking::mesh_picking::ray_cast::{MeshRayCast, MeshRayCastSettings},
    prelude::*,
};

/// What the player is looking at.
pub enum WorldHit {
    Voxel(VoxelHit),
    /// The origin of a mesh structure.
    Mesh(WorldCoord),
}

/// Casts rays against the actual triangles of placed mesh structures.
#[derive(SystemParam)]
pub struct MeshPicker<'w, 's> {
    ray_cast: MeshRayCast<'w, 's>,
    placed: Query<'w, 's, &'static PlacedMesh>,
    parents: Query<'w, 's, &'static ChildOf>,
}

impl MeshPicker<'_, '_> {
    /// The origin of the closest mesh structure hit by the ray, and the distance to it.
    fn cast(&mut self, origin: Vec3, look: Dir3, max_distance: f32) -> Option<(WorldCoord, f32)> {
        let Self {
            ray_cast,
            placed,
            parents,
        } = self;
        // The hit entity is a mesh deep inside the scene, so walk up to the placed structure
        let owner = |mut entity: Entity| loop {
            if let Ok(placed) = placed.get(entity) {
                return Some(placed.origin);
            }
            entity = parents.get(entity).ok()?.parent();
        };
        let filter = |entity| owner(entity).is_some();
        let settings = MeshRayCastSettings::default().with_filter(&filter);

        let (entity, hit) = ray_cast.cast_ray(Ray3d::new(origin, look), &settings).first()?;
        (hit.distance <= max_distance).then(|| (owner(*entity).unwrap(), hit.distance))
    }

    /// Finds the closest voxel or mesh structure along the ray.
    /// The voxel ray skips occupied voxels, because the mesh inside them is hit precisely instead.
    pub fn find_target(
        &mut self,
        is_solid: impl Fn(WorldCoord) -> bool,
        origin: Vec3,
        look: Dir3,
        max_distance: f32,
    ) -> Option<WorldHit> {
        let mesh = self.cast(origin, look, max_distance);
        let voxel_distance = mesh.map_or(max_distance, |(_, distance)| distance);
        if let Some(hit) = find_voxel(is_solid, origin, look, voxel_distance) {
            return Some(WorldHit::Voxel(hit));
        }
        mesh.map(|(origin, _)| WorldHit::Mesh(origin))
    }
}
