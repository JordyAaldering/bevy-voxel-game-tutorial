//! Tests of the path from a mouse click to a changed voxel: the player input, the `BlockEdit` message and the order of
//! the `ChunkSystems`. They run the real plugins without a window or renderer.

use super::{BlockEdit, VoxelWorld, VoxelWorldPlugin};
#[cfg(until12)]
use crate::NeedsRemesh;
use crate::{CHUNK_WIDTH, Chunk, ChunkCoord, ChunkData, PlayerCamera, PlayerPlugin, VoxelType, WorldCoord};
#[cfg(since13)]
use crate::{ChunkGenerationPhase, NeedsGenerationCheck};

use std::{collections::BTreeSet, sync::Arc};

use bevy::{
    prelude::*,
    window::{CursorGrabMode, CursorOptions, PrimaryWindow},
};

#[cfg(until12)]
type Notified = NeedsRemesh;
#[cfg(since13)]
type Notified = NeedsGenerationCheck;

#[cfg(until18)]
const DIRT: VoxelType = VoxelType::Dirt;
#[cfg(since19)]
const DIRT: VoxelType = VoxelType::from_terrain(crate::TerrainType::Dirt);

/// An app with the player and world plugins and 3 by 3 finished chunks, with one layer of dirt at the bottom.
///
/// Systems whose resources are missing, such as meshing and the gizmos, are skipped instead of panicking.
fn app() -> App {
    let mut app = App::new();
    app.set_error_handler(bevy::ecs::error::ignore);
    app.add_plugins((PlayerPlugin::default(), VoxelWorldPlugin::default()));
    #[cfg(since22)]
    app.insert_resource(crate::MeshStructures::load().unwrap());

    for z in -1..=1 {
        for x in -1..=1 {
            let coord = ChunkCoord::new(x, z);
            let entity = app.world_mut().spawn(Chunk::new(coord)).id();
            let mut chunk = ChunkData::new(coord, entity);
            #[cfg(since13)]
            {
                chunk.generation_phase = ChunkGenerationPhase::Done;
            }
            for z in 0..CHUNK_WIDTH {
                for x in 0..CHUNK_WIDTH {
                    chunk[crate::VoxelCoord::new(x, 0, z)] = DIRT;
                }
            }
            app.world_mut().resource_mut::<VoxelWorld>().add_chunk(coord, Arc::new(chunk));
        }
    }
    app
}

fn is_solid(app: &App, pos: WorldCoord) -> bool {
    app.world().resource::<VoxelWorld>().is_solid(pos)
}

/// The chunks that were marked to be meshed again, and removes the markers.
fn take_notified(app: &mut App) -> BTreeSet<(i32, i32)> {
    let world = app.world_mut();
    let chunks: Vec<_> = world
        .query_filtered::<(Entity, &Chunk), With<Notified>>()
        .iter(world)
        .map(|(entity, chunk)| (entity, (chunk.coord.x, chunk.coord.z)))
        .collect();
    for &(entity, _) in &chunks {
        world.entity_mut(entity).remove::<Notified>();
    }
    chunks.into_iter().map(|(_, coord)| coord).collect()
}

fn send(app: &mut App, edits: impl IntoIterator<Item = BlockEdit>) {
    app.world_mut().write_message_batch(edits);
    app.world_mut().run_schedule(Update);
}

#[test]
fn edits_are_applied_in_the_order_they_were_sent() {
    let mut app = app();
    let pos = WorldCoord::new(1, 1, 1);

    send(&mut app, [BlockEdit::Place(pos, DIRT), BlockEdit::Break(pos)]);
    assert!(!is_solid(&app, pos));

    send(&mut app, [BlockEdit::Break(WorldCoord::new(1, 0, 1)), BlockEdit::Place(pos, DIRT)]);
    assert!(is_solid(&app, pos));
    assert!(!is_solid(&app, WorldCoord::new(1, 0, 1)));

    // Every edit is applied only once
    send(&mut app, [BlockEdit::Break(pos)]);
    app.world_mut().run_schedule(Update);
    assert!(!is_solid(&app, pos));
}

#[test]
fn an_edit_on_a_chunk_border_notifies_the_neighbor() {
    let mut app = app();

    send(&mut app, [BlockEdit::Break(WorldCoord::new(0, 0, 1))]);
    let notified = take_notified(&mut app);
    assert!(notified.contains(&(0, 0)) && notified.contains(&(-1, 0)), "{notified:?}");

    // Several edits in one frame notify the chunks of all of them
    let far = CHUNK_WIDTH as i32 * 2 - 1;
    send(
        &mut app,
        [
            BlockEdit::Break(WorldCoord::new(-1, 0, 1)),
            BlockEdit::Break(WorldCoord::new(far, 0, 1)),
        ],
    );
    let notified = take_notified(&mut app);
    assert!([(-1, 0), (0, 0), (1, 0)].iter().all(|coord| notified.contains(coord)), "{notified:?}");
}

#[test]
fn edits_outside_the_loaded_world_are_ignored() {
    let mut app = app();
    let far = CHUNK_WIDTH as i32 * 5;

    send(
        &mut app,
        [
            BlockEdit::Break(WorldCoord::new(far, 0, 0)),
            BlockEdit::Place(WorldCoord::new(0, -1, 0), DIRT),
            BlockEdit::Place(WorldCoord::new(far, 0, 0), DIRT),
        ],
    );
    assert!(take_notified(&mut app).is_empty());
}

#[cfg(since22)]
#[test]
fn mesh_structures_are_placed_and_removed_as_a_whole() {
    let mut app = app();
    let id = app.world().resource::<crate::MeshStructures>().id("oak").unwrap();
    let origin = WorldCoord::new(1, 1, 1);
    let occupied = |app: &App| app.world().resource::<VoxelWorld>().mesh_origin(origin) == Some(origin);
    let place = BlockEdit::PlaceMesh {
        id,
        origin,
        quarter_turns: 0,
    };

    // Occupied voxels can't be broken or replaced
    send(&mut app, [place, BlockEdit::Break(origin), BlockEdit::Place(origin, DIRT)]);
    assert!(occupied(&app));

    send(&mut app, [BlockEdit::RemoveMesh(origin), BlockEdit::Place(origin, DIRT)]);
    assert!(is_solid(&app, origin));

    send(&mut app, [place]);
    assert!(!occupied(&app));
}

#[cfg(since19)]
#[test]
fn the_structure_editor_remembers_explicit_air() {
    let mut app = app();
    app.insert_resource(super::ExplicitAirBlocks::enabled());
    let ground = WorldCoord::new(1, 0, 1);
    let above = WorldCoord::new(1, 1, 1);
    let air = |app: &App| app.world().resource::<super::ExplicitAirBlocks>().coords.clone();

    send(&mut app, [BlockEdit::Break(ground), BlockEdit::Place(above, VoxelType::AIR)]);
    assert_eq!(air(&app), [ground, above].into());

    // Breaking explicit air removes it, and so does placing a voxel there
    send(&mut app, [BlockEdit::Break(ground), BlockEdit::Place(above, DIRT)]);
    assert!(air(&app).is_empty());
}

/// A tree can be placed over explicit air, because its voxel is air. The player can then still target the explicit air.
#[cfg(since22)]
#[test]
fn breaking_explicit_air_inside_a_mesh_structure_keeps_the_structure() {
    let mut app = app();
    app.insert_resource(super::ExplicitAirBlocks::enabled());
    let id = app.world().resource::<crate::MeshStructures>().id("oak").unwrap();
    let origin = WorldCoord::new(1, 1, 1);
    let place = BlockEdit::PlaceMesh {
        id,
        origin,
        quarter_turns: 0,
    };

    send(&mut app, [BlockEdit::Place(origin, VoxelType::AIR), place]);
    assert!(app.world().resource::<super::ExplicitAirBlocks>().coords.contains(&origin));

    // The second click only happens if the ray still stops here, but it must not add the explicit air again
    for _ in 0..2 {
        send(&mut app, [BlockEdit::Break(origin)]);
        assert!(app.world().resource::<super::ExplicitAirBlocks>().coords.is_empty());
        assert_eq!(app.world().resource::<VoxelWorld>().mesh_origin(origin), Some(origin));
    }
}

/// An app like that of [`app`], with a player at (1, 1) who looks down at the ground.
fn app_with_player_looking_down() -> App {
    let mut app = app();
    app.init_resource::<ButtonInput<MouseButton>>();
    #[cfg(since20)]
    app.init_resource::<crate::CreativeInventoryState>().init_resource::<crate::Hotbar>();
    #[cfg(since22)]
    app.init_resource::<Assets<Mesh>>();
    app.world_mut().spawn((
        PrimaryWindow,
        CursorOptions {
            grab_mode: CursorGrabMode::Locked,
            ..default()
        },
    ));
    let camera = Transform::from_xyz(1.5, 2.5, 1.5).looking_to(Vec3::NEG_Y, Vec3::Z);
    app.world_mut().spawn((PlayerCamera, GlobalTransform::from(camera)));
    app
}

/// Presses a mouse button and runs `Update` once.
fn click(app: &mut App, button: MouseButton) {
    let mut mouse = app.world_mut().resource_mut::<ButtonInput<MouseButton>>();
    mouse.reset_all();
    mouse.press(button);
    app.world_mut().run_schedule(Update);
}

/// A click goes through the whole path in one run of `Update`: input, message, and the edit of the world.
#[test]
fn a_click_edits_the_world_in_the_same_frame() {
    let mut app = app_with_player_looking_down();
    let ground = WorldCoord::new(1, 0, 1);
    let above = WorldCoord::new(1, 1, 1);

    click(&mut app, MouseButton::Right);
    assert!(is_solid(&app, above) && is_solid(&app, ground));
    assert!(take_notified(&mut app).contains(&(0, 0)));

    click(&mut app, MouseButton::Left);
    assert!(!is_solid(&app, above) && is_solid(&app, ground));
}

#[cfg(since19)]
#[test]
fn a_click_stops_at_explicit_air() {
    let mut app = app_with_player_looking_down();
    app.insert_resource(super::ExplicitAirBlocks::enabled());
    let ground = WorldCoord::new(1, 0, 1);
    send(&mut app, [BlockEdit::Place(WorldCoord::new(1, 1, 1), VoxelType::AIR)]);

    click(&mut app, MouseButton::Left);
    assert!(app.world().resource::<super::ExplicitAirBlocks>().coords.is_empty());
    assert!(is_solid(&app, ground));
}

/// The model of the tree is not loaded in a test, so the ray finds the ground behind the occupied voxel.
#[cfg(since22)]
#[test]
fn a_click_goes_through_occupied_voxels() {
    let mut app = app_with_player_looking_down();
    let id = app.world().resource::<crate::MeshStructures>().id("oak").unwrap();
    let origin = WorldCoord::new(1, 1, 1);
    let place = BlockEdit::PlaceMesh {
        id,
        origin,
        quarter_turns: 0,
    };
    send(&mut app, [place]);
    assert_eq!(app.world().resource::<VoxelWorld>().mesh_origin(origin), Some(origin));

    click(&mut app, MouseButton::Left);
    assert!(!is_solid(&app, WorldCoord::new(1, 0, 1)));
    assert_eq!(app.world().resource::<VoxelWorld>().mesh_origin(origin), Some(origin));
}

/// The names of the systems in `Update`, in the order in which they are started.
fn update_order() -> Vec<String> {
    app().world_mut().schedule_scope(Update, |world, schedule| {
        schedule.initialize(world).unwrap();
        schedule.systems().unwrap().map(|(_, system)| system.name().to_string()).collect()
    })
}

#[test]
fn the_world_runs_after_the_input_and_in_a_fixed_order() {
    let names = update_order();
    let expected = [
        "break_place_block",
        "apply_block_edits",
        #[cfg(since10)]
        "spawn_chunks_around_centre",
        #[cfg(since10)]
        "retire_distant_chunks",
        #[cfg(since10)]
        "despawn_retired_chunks",
        #[cfg(since13)]
        "poll_chunk_generation_tasks",
        #[cfg(since13)]
        "start_chunk_generation_tasks",
    ];
    let position = |system: &str| names.iter().position(|name| name.ends_with(system)).unwrap();
    assert!(expected.map(position).is_sorted(), "{names:#?}");

    #[cfg(since10)]
    assert!(position("move_load_centre") < position("spawn_chunks_around_centre"), "{names:#?}");
}

/// Chapter 14 and later would load the chunks from the save directory, which a test doesn't have.
#[cfg(all(since10, until13))]
#[test]
fn chunks_are_loaded_around_the_player_in_the_same_frame() {
    use super::{ChunkMaterial, load_radius::chunk_is_in_spawn_radius};
    use crate::Player;

    let mut app = app();
    app.insert_resource(ChunkMaterial(Handle::default()));
    #[cfg(until12)]
    app.init_resource::<crate::TerrainConfig>();

    // Without a player the centre is not set, so nothing is loaded
    app.world_mut().run_schedule(Update);
    assert_eq!(app.world().resource::<VoxelWorld>().chunks.len(), 9);

    // Far enough to despawn the 3 by 3 chunks at the origin
    let player = Vec3::new(CHUNK_WIDTH as f32 * 40.5, 10.0, CHUNK_WIDTH as f32 * -30.2);
    app.world_mut().spawn((Player, Transform::from_translation(player)));
    app.world_mut().run_schedule(Update);

    let world = app.world().resource::<VoxelWorld>();
    for z in -60..=60 {
        for x in -60..=60 {
            let coord = ChunkCoord::new(x, z);
            assert_eq!(world.is_loaded(coord), chunk_is_in_spawn_radius(coord, player.xz()), "{coord}");
        }
    }

    // The entities of the chunks at the origin are gone, and every loaded chunk has exactly one
    let loaded = world.chunks.values().filter(|chunk| chunk.entity().is_some()).count();
    let entities = app.world_mut().query::<&Chunk>().iter(app.world()).count();
    assert_eq!(entities, loaded);
}

#[cfg(since10)]
#[test]
fn the_load_centre_follows_the_player() {
    let mut app = app();
    let centre = |app: &mut App| {
        app.world_mut().run_schedule(Update);
        app.world().resource::<super::ChunkLoadCentre>().0
    };
    assert_eq!(centre(&mut app), None);

    let player = app.world_mut().spawn((crate::Player, Transform::from_xyz(1.0, 2.0, 3.0))).id();
    assert_eq!(centre(&mut app), Some(Vec2::new(1.0, 3.0)));

    app.world_mut().get_mut::<Transform>(player).unwrap().translation.x = -5.0;
    assert_eq!(centre(&mut app), Some(Vec2::new(-5.0, 3.0)));
}
