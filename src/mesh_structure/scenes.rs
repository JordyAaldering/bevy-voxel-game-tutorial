//! `MeshStructurePlugin`: loads the mesh structure assets and keeps the scenes of each chunk in sync with its
//! `MeshInstance`s.
//!
//! Introduced in chapter 22. It listens for the [`NeedsMeshSync`] marker and tags every scene it spawns with
//! [`PlacedMesh`].

use super::{MeshStructures, NeedsMeshSync, PlacedMesh};
use crate::{Chunk, VoxelWorld, WorldConfig};

use bevy::prelude::*;

pub struct MeshStructurePlugin;

impl Plugin for MeshStructurePlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(MeshStructures::load().unwrap_or_else(|e| panic!("Failed to load mesh structures: {e}")))
            .add_systems(PreStartup, load_mesh_assets)
            .add_systems(PostUpdate, sync_mesh_scenes);
    }
}

/// Chunk component that refers to the child entity grouping the scenes of its mesh structures.
#[derive(Component)]
struct MeshStructureGroup(Entity);

fn load_mesh_assets(mut structures: ResMut<MeshStructures>, asset_server: Res<AssetServer>) {
    for structure in &mut structures.structures {
        structure.scenes = structure
            .variants
            .iter()
            .map(|path| asset_server.load(GltfAssetLabel::Scene(0).from_asset(path.clone())))
            .collect();
        structure.preview_image = asset_server.load(structure.preview.clone());
    }
}

/// Spawns and despawns scenes so that they match the mesh instances of each chunk.
/// Runs for new chunk entities, and chunks whose instances have changed.
fn sync_mesh_scenes(
    mut commands: Commands,
    world: Res<VoxelWorld>,
    structures: Res<MeshStructures>,
    config: Res<WorldConfig>,
    chunks: Query<(Entity, &Chunk, Option<&MeshStructureGroup>), Or<(Added<Chunk>, With<NeedsMeshSync>)>>,
    children: Query<&Children>,
    placed: Query<&PlacedMesh>,
) {
    for (entity, chunk, group) in &chunks {
        commands.entity(entity).remove::<NeedsMeshSync>();
        let Some(data) = world.get_chunk(chunk.coord) else {
            continue;
        };

        let group = match group {
            Some(group) => group.0,
            None => {
                let group = commands
                    .spawn((Name::new("Mesh structures"), Transform::default(), Visibility::default(), ChildOf(entity)))
                    .id();
                commands.entity(entity).insert(MeshStructureGroup(group));
                group
            }
        };

        let spawned: Vec<_> = children
            .get(group)
            .into_iter()
            .flatten()
            .filter_map(|&child| placed.get(child).ok().map(|placed| (child, placed.origin)))
            .collect();

        for &(child, origin) in &spawned {
            if !data.meshes.iter().any(|instance| instance.origin == origin) {
                commands.entity(child).despawn();
            }
        }

        for instance in &data.meshes {
            if spawned.iter().any(|&(_, origin)| origin == instance.origin) {
                continue;
            }
            let Some(id) = structures.id(&instance.mesh) else {
                warn!("Unknown mesh structure {} at {}", instance.mesh, instance.origin);
                continue;
            };
            let structure = &structures[id];
            let (variant, rotation) = instance.variant_and_rotation(structure, config.seed);
            // The model stands in the middle of the bottom of its origin voxel
            let translation = instance.origin.position() - chunk.coord.position() + vec3(0.5, 0.0, 0.5);
            commands.spawn((
                Name::new(structure.name.clone()),
                PlacedMesh {
                    origin: instance.origin,
                },
                WorldAssetRoot(structure.scenes[variant].clone()),
                Transform {
                    translation,
                    rotation,
                    scale: Vec3::splat(structure.scale),
                },
                ChildOf(group),
            ));
        }
    }
}
