#[cfg(since12)]
use crate::{
    CHUNK_HEIGHT, CHUNK_WIDTH, ChunkSystems, Player, VoxelWorld, position_is_in_despawn_radius,
    position_is_in_spawn_radius,
};
#[cfg(since22)]
use crate::{ChunkCoord, WorldCoord};
#[cfg(since13)]
use crate::{ChunkGenerationPhase, chunk_load_radius};

use better_default::Default;
use bevy::{
    pbr::wireframe::{WireframeConfig, WireframePlugin},
    prelude::*,
};
#[cfg(since12)]
use bevy_inspector_egui::prelude::*;

#[derive(Default)]
pub struct DebugGizmosPlugin {
    /// Whether mesh wireframes are shown.
    pub wireframe: bool,
    /// Whether chunk borders are shown.
    #[cfg(since12)]
    #[default(true)]
    pub chunk_borders: bool,
    /// Whether the chunk spawn radius is drawn around the player.
    #[cfg(since12)]
    #[default(true)]
    pub chunk_spawn_radius: bool,
    /// Whether voxels occupied by mesh structures are shown, with a line to their origin.
    #[cfg(since22)]
    pub occupied: bool,
}

#[cfg(since12)]
#[derive(Default, Resource, Reflect, InspectorOptions)]
#[reflect(Resource, InspectorOptions)]
struct DebugGizmos {
    #[inspector()]
    chunk_borders: bool,
    #[inspector()]
    chunk_spawn_radius: bool,
    #[cfg(since22)]
    #[inspector()]
    occupied: bool,
}

impl Plugin for DebugGizmosPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((WireframePlugin::default(),)).insert_resource(WireframeConfig {
            global: self.wireframe,
            ..default()
        });

        #[cfg(since12)]
        app.register_type::<DebugGizmos>()
            .insert_resource(DebugGizmos {
                chunk_borders: self.chunk_borders,
                chunk_spawn_radius: self.chunk_spawn_radius,
                #[cfg(since22)]
                occupied: self.occupied,
            })
            .add_systems(
                Update,
                (
                    draw_chunk_borders,
                    draw_chunk_spawn_radius,
                    #[cfg(since22)]
                    draw_occupied_voxels,
                )
                    .after(ChunkSystems::Load),
            );
    }
}

#[cfg(since12)]
fn draw_chunk_borders(settings: Res<DebugGizmos>, world: Res<VoxelWorld>, mut gizmos: Gizmos) {
    if !settings.chunk_borders {
        return;
    }

    for (coord, chunk) in &world.chunks {
        if chunk.has_entity() {
            let mut sw = coord.position();
            sw.y = CHUNK_HEIGHT as f32 + 0.01;
            gizmos.lineloop(
                [
                    sw,
                    sw + vec3(0.0, 0.0, CHUNK_WIDTH as f32),
                    sw + vec3(CHUNK_WIDTH as f32, 0.0, CHUNK_WIDTH as f32),
                    sw + vec3(CHUNK_WIDTH as f32, 0.0, 0.0),
                ],
                #[cfg(until12)]
                Color::WHITE,
                #[cfg(since13)]
                chunk.generation_phase.color(),
            );
        }
    }
}

#[cfg(since12)]
fn draw_chunk_spawn_radius(settings: Res<DebugGizmos>, player: Single<&Transform, With<Player>>, mut gizmos: Gizmos) {
    if !settings.chunk_spawn_radius {
        return;
    }

    let center = player.translation;

    gizmos.lineloop(chunk_radius_boundary(center, position_is_in_despawn_radius), Color::srgb(1.0, 0.3, 0.2));

    gizmos.lineloop(chunk_radius_boundary(center, position_is_in_spawn_radius), Color::srgb(0.2, 0.7, 1.0));

    #[cfg(since13)]
    {
        let spawn_radius = chunk_load_radius() as f32 * CHUNK_WIDTH as f32;
        let visible_radius = spawn_radius - ChunkGenerationPhase::total_padding() as f32 * CHUNK_WIDTH as f32;
        gizmos.lineloop(
            chunk_radius_boundary(center, move |position, player| {
                position.distance_squared(player) <= visible_radius * visible_radius
            }),
            Color::srgb(0.3, 1.0, 0.2),
        );
    }
}

#[cfg(since12)]
fn chunk_radius_boundary(center: Vec3, predicate: impl Fn(Vec2, Vec2) -> bool) -> impl Iterator<Item = Vec3> {
    const SEGMENTS: usize = 128;

    let center_2d = center.xz();
    (0..SEGMENTS).map(move |index| {
        let angle = index as f32 / SEGMENTS as f32 * std::f32::consts::TAU;
        let direction = Vec2::from_angle(angle);
        let mut inside = 0.0;
        let mut outside = CHUNK_WIDTH as f32;
        while predicate(center_2d + direction * outside, center_2d) {
            outside *= 2.0;
        }
        for _ in 0..24 {
            let distance = (inside + outside) * 0.5;
            if predicate(center_2d + direction * distance, center_2d) {
                inside = distance;
            } else {
                outside = distance;
            }
        }
        let point = center_2d + direction * inside;
        vec3(point.x, center.y + 0.1, point.y)
    })
}

/// Draws the occupied voxels in the chunks around the player, and a line from each to its origin.
#[cfg(since22)]
fn draw_occupied_voxels(
    settings: Res<DebugGizmos>,
    world: Res<VoxelWorld>,
    player: Single<&Transform, With<Player>>,
    mut gizmos: Gizmos,
) {
    if !settings.occupied {
        return;
    }

    let center = ChunkCoord::from_position(player.translation.x, player.translation.z);
    for dz in -1..=1 {
        for dx in -1..=1 {
            let coord = ChunkCoord::new(center.x + dx, center.z + dz);
            let Some(chunk) = world.get_chunk(coord) else {
                continue;
            };

            for (pos, voxel) in chunk.iter() {
                let Some(offset) = voxel.origin_offset() else {
                    continue;
                };
                let cell = WorldCoord::from(coord, pos);
                let position = cell.position() + Vec3::splat(0.5);
                gizmos.cube(
                    Transform::from_translation(position).with_scale(Vec3::splat(0.9)),
                    Color::srgb(1.0, 0.5, 0.0),
                );
                let origin = offset.origin(cell).position() + Vec3::splat(0.5);
                gizmos.line(position, origin, Color::srgb(1.0, 0.0, 1.0));
            }
        }
    }
}
