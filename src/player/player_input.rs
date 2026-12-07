#[cfg(since07)]
use super::{Player, PlayerCamera};

use bevy::{
    prelude::*,
    input::mouse::AccumulatedMouseMotion,
    window::{CursorGrabMode, CursorOptions, PrimaryWindow},
};

#[cfg(only01)]
const MOVE_SPEED: f32 = 5.0;
#[cfg(only01)]
const MOUSE_SENSITIVITY: f32 = 0.0025;

#[cfg(since07)]
const MAX_PITCH: f32 = 1.4;

#[cfg(since08)]
const INTERACTION_DISTANCE: f32 = 5.0;

pub(super) fn register(app: &mut App) {
    app.add_systems(PreUpdate, toggle_cursor);

    #[cfg(since08)]
    app.add_systems(Update, (
        draw_selected_voxel,
    ));

    #[cfg(until06)]
    app.add_systems(Update, (
        (
            player_look,
            move_spectator,
        ).run_if(crate::is_focused),
    ));

    #[cfg(all(since07, until11))]
    app.add_systems(Update, (
        (
            player_look,
            #[cfg(since08)] break_place_block,
            get_movement_input,
        ).run_if(crate::is_focused),
    ));

    #[cfg(since12)]
    app.add_systems(Update, (
        (
            player_look,
            break_place_block,
            get_movement_input,
        ).run_if(crate::is_focused.and_then(crate::game_view_captured)),
    ));
}

#[cfg(until01)]
fn toggle_cursor(
    keyboard: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    mut cursor: Single<&mut CursorOptions, With<PrimaryWindow>>,
) {
    // Release the cursor when escape is pressed
    if keyboard.just_pressed(KeyCode::Escape) {
        cursor.grab_mode = CursorGrabMode::None;
        cursor.visible = true;
    }

    // Recapture when a click occurs
    if mouse.just_pressed(MouseButton::Left) {
        cursor.grab_mode = CursorGrabMode::Locked;
        cursor.visible = false;
    }
}

#[cfg(all(since02, until11))]
fn toggle_cursor(
    keyboard: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    mut cursor: Single<&mut CursorOptions, With<PrimaryWindow>>,
    egui_wants_input: Res<bevy_inspector_egui::bevy_egui::input::EguiWantsInput>,
) {
    // Release the cursor when escape is pressed
    if keyboard.just_pressed(KeyCode::Escape) {
        cursor.grab_mode = CursorGrabMode::None;
        cursor.visible = true;
    }

    // Recapture when a click occurs outside egui
    if mouse.just_pressed(MouseButton::Left)
        && !egui_wants_input.wants_pointer_input()
    {
        cursor.grab_mode = CursorGrabMode::Locked;
        cursor.visible = false;
    }
}

#[cfg(all(since12, until19))]
fn toggle_cursor(
    keyboard: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    mut cursor: Single<&mut CursorOptions, With<PrimaryWindow>>,
    game_cursor: Res<crate::GameCursor>,
    viewport: Res<crate::GameViewport>,
) {
    // Release the cursor when escape is pressed, or when the game view is no longer the active tab
    if keyboard.just_pressed(KeyCode::Escape)
        || (
            cursor.grab_mode != CursorGrabMode::None
            && !viewport.is_active()
        )
    {
        cursor.grab_mode = CursorGrabMode::None;
        cursor.visible = true;
    }

    // Capture only when clicking inside the game view
    if mouse.just_pressed(MouseButton::Left) && game_cursor.position.is_some() {
        cursor.grab_mode = CursorGrabMode::Locked;
        cursor.visible = false;
    }
}

#[cfg(since20)]
fn toggle_cursor(
    keyboard: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    viewport: Res<crate::GameViewport>,
    game_cursor: Res<crate::GameCursor>,
    inventory: Res<crate::CreativeInventoryState>,
    mut cursor: Single<&mut CursorOptions, With<PrimaryWindow>>,
) {
    // Release the cursor when escape is pressed, or when the game view is no longer the active tab
    if keyboard.just_pressed(KeyCode::Escape)
        || (
            cursor.grab_mode != CursorGrabMode::None
            && !viewport.is_active()
        )
    {
        cursor.grab_mode = CursorGrabMode::None;
        cursor.visible = true;
    }

    // Capture only when clicking inside the game view
    if mouse.just_pressed(MouseButton::Left)
        && game_cursor.position.is_some()
        && !inventory.open
    {
        cursor.grab_mode = CursorGrabMode::Locked;
        cursor.visible = false;
    }
}

#[cfg(until06)]
fn player_look(
    mouse: Res<AccumulatedMouseMotion>,
    mut camera: Single<&mut Transform, With<Camera3d>>,
    #[cfg(since02)] settings: Res<crate::InputSettings>,
) {
    let delta = mouse.delta;

    let sensitivity = {
        #[cfg(until01)] { MOUSE_SENSITIVITY }
        #[cfg(since02)] { settings.mouse_sensitivity }
    };

    if delta != Vec2::ZERO {
        camera.rotate_y(-delta.x * sensitivity);
        camera.rotate_local_x(-delta.y * sensitivity);
    }
}

#[cfg(since07)]
fn player_look(
    mouse: Res<AccumulatedMouseMotion>,
    mut camera: Single<&mut Transform, (With<PlayerCamera>, Without<Player>)>,
    mut player: Single<&mut Transform, (With<Player>, Without<PlayerCamera>)>,
    settings: Res<crate::InputSettings>,
) {
    let delta = mouse.delta;

    if delta != Vec2::ZERO {
        // Horizontal movement rotates the entire player around the world Y axis
        player.rotate_y(-delta.x * settings.mouse_sensitivity);
        // Vertical movement rotates only the camera around its local X axis
        let (yaw, mut pitch, roll) = camera.rotation.to_euler(EulerRot::YXZ);

        pitch -= delta.y * settings.mouse_sensitivity;
        pitch = pitch.clamp(-MAX_PITCH, MAX_PITCH);

        camera.rotation = Quat::from_euler(EulerRot::YXZ, yaw, pitch, roll);
    }
}

#[cfg(until06)]
fn move_spectator(
    time: Res<Time>,
    keyboard: Res<ButtonInput<KeyCode>>,
    mut camera: Single<&mut Transform, With<Camera3d>>,
    #[cfg(since02)] settings: Res<crate::InputSettings>,
) {
    let delta = vec3(
        f32::from(keyboard.pressed(KeyCode::KeyD)) - f32::from(keyboard.pressed(KeyCode::KeyA)),
        f32::from(keyboard.pressed(KeyCode::Space)) - f32::from(keyboard.pressed(KeyCode::ShiftLeft)),
        f32::from(keyboard.pressed(KeyCode::KeyW)) - f32::from(keyboard.pressed(KeyCode::KeyS)),
    );

    let speed = {
        #[cfg(not(since02))] { MOVE_SPEED }
        #[cfg(since02)] { settings.move_speed }
    };

    if delta != Vec3::ZERO {
        let direction = delta.x * camera.right() + delta.y * Vec3::Y + delta.z * camera.forward();
        camera.translation += speed * time.delta_secs() * direction.normalize();
    }
}

#[cfg(since07)]
fn get_movement_input(
    keyboard: Res<ButtonInput<KeyCode>>,
    mut input: ResMut<crate::PhysicsInput>,
) {
    input.movement.x = f32::from(keyboard.pressed(KeyCode::KeyD)) - f32::from(keyboard.pressed(KeyCode::KeyA));
    input.movement.y = f32::from(keyboard.pressed(KeyCode::KeyW)) - f32::from(keyboard.pressed(KeyCode::KeyS));
    input.jump = keyboard.pressed(KeyCode::Space);
    input.crouch = keyboard.pressed(KeyCode::ShiftLeft);
}

#[cfg(all(since08, until21))]
fn draw_selected_voxel(
    mut gizmos: Gizmos,
    world: Res<crate::VoxelWorld>,
    #[cfg(since19)] air: Res<crate::ExplicitAirBlocks>,
    camera: Single<&GlobalTransform, With<PlayerCamera>>,
) {
    let Some(crate::VoxelHit { coord, direction }) = crate::raycast::find_voxel(
        #[cfg(until18)] |pos| world.is_solid(pos),
        #[cfg(since19)] |pos| world.is_solid(pos) || air.coords.contains(&pos),
        camera.translation(),
        camera.forward(),
        INTERACTION_DISTANCE,
    ) else {
        return;
    };

    let origin = coord.position();
    let vertices = crate::meshdata::quad_vertices(direction, origin);

    gizmos.line(vertices[0], vertices[1], Color::WHITE);
    gizmos.line(vertices[1], vertices[3], Color::WHITE);
    gizmos.line(vertices[3], vertices[2], Color::WHITE);
    gizmos.line(vertices[2], vertices[0], Color::WHITE);
}

#[cfg(all(since08, until19))]
fn break_place_block(
    mut commands: Commands,
    mouse: Res<ButtonInput<MouseButton>>,
    mut world: ResMut<crate::VoxelWorld>,
    camera: Single<&GlobalTransform, With<PlayerCamera>>,
) {
    let do_break = mouse.just_pressed(MouseButton::Left);
    let do_place = mouse.just_pressed(MouseButton::Right);
    if !(do_break || do_place) {
        return;
    }

    let origin = camera.translation();
    let look = camera.forward();

    if let Some(crate::VoxelHit { coord, direction }) = crate::raycast::find_voxel(
        |pos| world.is_solid(pos),
        origin,
        look,
        INTERACTION_DISTANCE,
    ) {
        trace!("Hit {:?} at {:?}", coord, direction);
        if do_break {
            #[cfg(until18)]
            let voxel = crate::VoxelType::Air;
            #[cfg(since19)]
            let voxel = crate::VoxelType::AIR;
            world.set_voxel(&mut commands, coord, voxel);
        } else /* if do_place */ {
            #[cfg(until18)]
            let voxel = crate::VoxelType::Dirt;
            #[cfg(since19)]
            let voxel = crate::VoxelType::from_terrain(crate::TerrainType::Dirt);
            let neighbor = coord + direction;
            if world.get_voxel(neighbor).is_some() {
                world.set_voxel(&mut commands, neighbor, voxel);
            }
        }
    }
}

#[cfg(all(since20, until21))]
fn break_place_block(
    mut commands: Commands,
    mouse: Res<ButtonInput<MouseButton>>,
    mut world: ResMut<crate::VoxelWorld>,
    camera: Single<&GlobalTransform, With<PlayerCamera>>,
    hotbar: Res<crate::Hotbar>,
    mut air: ResMut<crate::ExplicitAirBlocks>,
) {
    let do_break = mouse.just_pressed(MouseButton::Left);
    let do_place = mouse.just_pressed(MouseButton::Right);
    if !(do_break || do_place) {
        return;
    }

    let origin = camera.translation();
    let look = camera.forward();

    if let Some(crate::VoxelHit { coord, direction }) = crate::raycast::find_voxel(
        |pos| world.is_solid(pos) || air.coords.contains(&pos),
        origin,
        look,
        INTERACTION_DISTANCE,
    ) {
        trace!("Hit {:?} at {:?}", coord, direction);
        if do_break {
            if air.enabled && !air.coords.remove(&coord) && world.is_solid(coord) {
                air.coords.insert(coord);
            }

            world.set_voxel(&mut commands, coord, crate::VoxelType::AIR);
        } else /* if do_place */ {
            let neighbor = coord + direction;
            if world.get_voxel(neighbor).is_some() {
                let voxel_type: crate::VoxelType = hotbar.selected().into();

                if air.enabled {
                    if voxel_type.is_air() {
                        air.coords.insert(neighbor);
                    } else {
                        air.coords.remove(&neighbor);
                    }
                }

                world.set_voxel(&mut commands, neighbor, voxel_type);
            }
        }
    }
}

/// Whether the voxel ray of [`crate::MeshPicker::find_target`] stops at `pos`.
/// Occupied voxels are skipped; the mesh inside them is hit precisely instead.
#[cfg(since22)]
fn is_target(world: &crate::VoxelWorld, air: &crate::ExplicitAirBlocks, pos: crate::WorldCoord) -> bool {
    world.get_voxel(pos).is_some_and(|voxel| voxel.is_solid() && !voxel.is_occupied())
        || air.coords.contains(&pos)
}

#[cfg(since22)]
fn draw_selected_voxel(
    mut gizmos: Gizmos,
    world: Res<crate::VoxelWorld>,
    air: Res<crate::ExplicitAirBlocks>,
    structures: Res<crate::MeshStructures>,
    mut picker: crate::MeshPicker,
    camera: Single<&GlobalTransform, With<PlayerCamera>>,
) {
    let target = picker.find_target(
        |pos| is_target(&world, &air, pos),
        camera.translation(),
        camera.forward(),
        INTERACTION_DISTANCE,
    );

    match target {
        Some(crate::WorldHit::Voxel(crate::VoxelHit { coord, direction })) => {
            let origin = coord.position();
            let vertices = crate::meshdata::quad_vertices(direction, origin);

            gizmos.line(vertices[0], vertices[1], Color::WHITE);
            gizmos.line(vertices[1], vertices[3], Color::WHITE);
            gizmos.line(vertices[3], vertices[2], Color::WHITE);
            gizmos.line(vertices[2], vertices[0], Color::WHITE);
        }
        // Outline the voxels that the mesh structure occupies
        Some(crate::WorldHit::Mesh(origin)) => {
            let Some(instance) = world.mesh_instance(origin) else {
                return;
            };
            let Some(id) = structures.id(&instance.mesh) else {
                return;
            };
            for offset in structures[id].footprint(instance.quarter_turns) {
                let center = (origin + offset).position() + Vec3::splat(0.5);
                gizmos.cube(Transform::from_translation(center), Color::WHITE);
            }
        }
        None => {}
    }
}

#[cfg(since22)]
fn break_place_block(
    mut commands: Commands,
    mouse: Res<ButtonInput<MouseButton>>,
    mut world: ResMut<crate::VoxelWorld>,
    camera: Single<&GlobalTransform, With<PlayerCamera>>,
    hotbar: Res<crate::Hotbar>,
    mut air: ResMut<crate::ExplicitAirBlocks>,
    structures: Res<crate::MeshStructures>,
    mut picker: crate::MeshPicker,
) {
    let do_break = mouse.just_pressed(MouseButton::Left);
    let do_place = mouse.just_pressed(MouseButton::Right);
    if !(do_break || do_place) {
        return;
    }

    let origin = camera.translation();
    let look = camera.forward();

    let target = picker.find_target(
        |pos| is_target(&world, &air, pos),
        origin,
        look,
        INTERACTION_DISTANCE,
    );

    match target {
        Some(crate::WorldHit::Mesh(origin)) => {
            trace!("Hit mesh structure at {:?}", origin);
            if do_break {
                world.remove_mesh(&mut commands, &structures, origin);
            }
        }
        Some(crate::WorldHit::Voxel(crate::VoxelHit { coord, direction })) => {
            trace!("Hit {:?} at {:?}", coord, direction);
            if do_break {
                if air.enabled && !air.coords.remove(&coord) && world.is_solid(coord) {
                    air.coords.insert(coord);
                }

                world.set_voxel(&mut commands, coord, crate::VoxelType::AIR);
                return;
            }

            // The ray passes through occupied voxels, so the neighbor is not necessarily air
            let neighbor = coord + direction;
            if !world.get_voxel(neighbor).is_some_and(crate::VoxelType::is_air) {
                return;
            }

            match hotbar.selected() {
                crate::InventoryItem::Voxel(item) => {
                    let voxel_type: crate::VoxelType = item.into();

                    if air.enabled {
                        if voxel_type.is_air() {
                            air.coords.insert(neighbor);
                        } else {
                            air.coords.remove(&neighbor);
                        }
                    }

                    world.set_voxel(&mut commands, neighbor, voxel_type);
                }
                crate::InventoryItem::Mesh(id) => {
                    let quarter_turns = crate::quarter_turns_facing(*look);
                    world.place_mesh(&mut commands, &structures, id, neighbor, quarter_turns);
                }
            }
        }
        None => {}
    }
}
