#[cfg(since08)]
use super::target::TargetFinder;
#[cfg(since07)]
use super::{Player, PlayerCamera};

use bevy::{
    input::mouse::AccumulatedMouseMotion,
    prelude::*,
    window::{CursorGrabMode, CursorOptions, PrimaryWindow},
};

#[cfg(only01)]
const MOVE_SPEED: f32 = 5.0;
#[cfg(only01)]
const MOUSE_SENSITIVITY: f32 = 0.0025;

#[cfg(since07)]
const MAX_PITCH: f32 = 1.4;

/// Releases the cursor when escape is pressed, and captures it again when the player clicks.
///
/// Since chapter 2 this also pauses and resumes the game. It only asks for the pause: `release_cursor` runs when the
/// state changes, later in the same frame, so everything that pauses the game also frees the cursor.
///
/// Only a click that is meant for the game captures it: since chapter 2 not a click on an egui window, and since
/// chapter 12 only a click inside the game view. Since chapter 12 the cursor is also released when another editor tab
/// is opened. Since chapter 20 neither escape nor a click does anything while the creative inventory is open: the
/// cursor is already free, and clicks pick an item.
pub(super) fn toggle_cursor(
    keyboard: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    mut cursor: Single<&mut CursorOptions, With<PrimaryWindow>>,
    #[cfg(since02)] mut next_state: ResMut<NextState<crate::GameState>>,
    #[cfg(all(since02, until11))] egui_wants_input: Res<bevy_inspector_egui::bevy_egui::input::EguiWantsInput>,
    #[cfg(since12)] game_cursor: Res<crate::GameCursor>,
    #[cfg(since12)] viewport: Res<crate::GameViewport>,
    #[cfg(since20)] inventory: Res<crate::CreativeInventoryState>,
) {
    let release = keyboard.just_pressed(KeyCode::Escape);
    #[cfg(since20)]
    // Otherwise the game would be paused behind the open inventory, where a click can't resume it
    let release = release && !inventory.open;
    #[cfg(since12)]
    // Also release it when the game view is no longer the active tab
    let release = release || (cursor.grab_mode != CursorGrabMode::None && !viewport.is_active());

    if release {
        #[cfg(until01)]
        {
            cursor.grab_mode = CursorGrabMode::None;
            cursor.visible = true;
        }
        #[cfg(since02)]
        next_state.set_if_different(crate::GameState::Paused);
    }

    let capture = mouse.just_pressed(MouseButton::Left);
    #[cfg(all(since02, until11))]
    // Ignore clicks on egui windows
    let capture = capture && !egui_wants_input.wants_pointer_input();
    #[cfg(since12)]
    // Capture only when clicking inside the game view
    let capture = capture && game_cursor.position.is_some();
    #[cfg(since20)]
    // Clicks in the creative inventory pick an item
    let capture = capture && !inventory.open;

    if capture {
        cursor.grab_mode = CursorGrabMode::Locked;
        cursor.visible = false;
        #[cfg(since02)]
        next_state.set_if_different(crate::GameState::Playing);
    }
}

/// Frees the cursor when the game is paused.
#[cfg(since02)]
pub(super) fn release_cursor(mut cursor: Single<&mut CursorOptions, With<PrimaryWindow>>) {
    cursor.grab_mode = CursorGrabMode::None;
    cursor.visible = true;
}

#[cfg(until06)]
pub(super) fn player_look(
    mouse: Res<AccumulatedMouseMotion>,
    mut camera: Single<&mut Transform, With<Camera3d>>,
    #[cfg(since02)] settings: Res<crate::InputSettings>,
) {
    let delta = mouse.delta;

    let sensitivity = {
        #[cfg(until01)]
        {
            MOUSE_SENSITIVITY
        }
        #[cfg(since02)]
        {
            settings.mouse_sensitivity
        }
    };

    if delta != Vec2::ZERO {
        camera.rotate_y(-delta.x * sensitivity);
        camera.rotate_local_x(-delta.y * sensitivity);
    }
}

#[cfg(since07)]
pub(super) fn player_look(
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
pub(super) fn move_spectator(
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
        #[cfg(not(since02))]
        {
            MOVE_SPEED
        }
        #[cfg(since02)]
        {
            settings.move_speed
        }
    };

    if delta != Vec3::ZERO {
        let direction = delta.x * camera.right() + delta.y * Vec3::Y + delta.z * camera.forward();
        camera.translation += speed * time.delta_secs() * direction.normalize();
    }
}

/// Records the movement keys that are held in `PhysicsInput`, which the physics reads in `FixedUpdate`.
///
/// Only runs while the game has captured the cursor; otherwise [`clear_movement_input`] runs instead.
#[cfg(since07)]
pub(super) fn get_movement_input(keyboard: Res<ButtonInput<KeyCode>>, mut input: ResMut<crate::PhysicsInput>) {
    input.movement.x = f32::from(keyboard.pressed(KeyCode::KeyD)) - f32::from(keyboard.pressed(KeyCode::KeyA));
    input.movement.y = f32::from(keyboard.pressed(KeyCode::KeyW)) - f32::from(keyboard.pressed(KeyCode::KeyS));
    input.jump = keyboard.pressed(KeyCode::Space);
    input.crouch = keyboard.pressed(KeyCode::ShiftLeft);
}

/// Lets go of all movement keys. Runs every frame in which the game doesn't listen to the keyboard.
///
/// Without it `PhysicsInput` would keep the keys that were held last. The player would then jump after a pause, because
/// `FixedUpdate` runs before `Update`, and would keep walking behind the open creative inventory (chapter 20), where
/// the physics goes on.
#[cfg(since07)]
pub(super) fn clear_movement_input(mut input: ResMut<crate::PhysicsInput>) {
    *input = default();
}

/// Draws the edges of the voxel face that the player looks at. Since chapter 22, it draws the voxels that a mesh
/// structure occupies when the player looks at one.
#[cfg(since08)]
pub(super) fn draw_selected_voxel(
    mut gizmos: Gizmos,
    target: TargetFinder,
    #[cfg(since22)] world: Res<crate::VoxelWorld>,
    #[cfg(since22)] structures: Res<crate::MeshStructures>,
) {
    let Some(hit) = target.find() else {
        return;
    };

    #[cfg(since22)]
    let hit = match hit {
        crate::WorldHit::Voxel(hit) => hit,
        // Outline the voxels that the mesh structure occupies
        crate::WorldHit::Mesh(origin) => {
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

            return;
        }
    };

    let vertices = crate::meshdata::quad_vertices(hit.direction, hit.coord.position());

    gizmos.line(vertices[0], vertices[1], Color::WHITE);
    gizmos.line(vertices[1], vertices[3], Color::WHITE);
    gizmos.line(vertices[3], vertices[2], Color::WHITE);
    gizmos.line(vertices[2], vertices[0], Color::WHITE);
}

/// Asks the world to break the voxel the player looks at (left click), or to place one against it (right click).
/// Since chapter 20 it places the selected item of the hotbar. Since chapter 22 that can be a mesh structure, and a
/// left click on a mesh structure removes it as a whole.
///
/// Only finds the target and sends a [`crate::BlockEdit`]; the world decides whether the edit is possible. Runs before
/// `ChunkSystems::Edit`, so the edit is applied in the same frame. With both buttons in one frame, only breaks.
#[cfg(since08)]
pub(super) fn break_place_block(
    mouse: Res<ButtonInput<MouseButton>>,
    target: TargetFinder,
    mut edits: MessageWriter<crate::BlockEdit>,
    #[cfg(since20)] hotbar: Res<crate::Hotbar>,
    #[cfg(since22)] camera: Single<&GlobalTransform, With<PlayerCamera>>,
) {
    let do_break = mouse.just_pressed(MouseButton::Left);
    let do_place = mouse.just_pressed(MouseButton::Right);
    if !(do_break || do_place) {
        return;
    }

    let Some(hit) = target.find() else {
        return;
    };

    #[cfg(since22)]
    let hit = match hit {
        crate::WorldHit::Voxel(hit) => hit,
        crate::WorldHit::Mesh(origin) => {
            trace!("Hit mesh structure at {:?}", origin);
            if do_break {
                edits.write(crate::BlockEdit::RemoveMesh(origin));
            }

            return;
        }
    };

    trace!("Hit {:?} at {:?}", hit.coord, hit.direction);
    if do_break {
        edits.write(crate::BlockEdit::Break(hit.coord));
        return;
    }

    let neighbor = hit.coord + hit.direction;
    #[cfg(until18)]
    let edit = crate::BlockEdit::Place(neighbor, crate::VoxelType::Dirt);
    #[cfg(only19)]
    let edit = crate::BlockEdit::Place(neighbor, crate::VoxelType::from_terrain(crate::TerrainType::Dirt));
    #[cfg(all(since20, until21))]
    let edit = crate::BlockEdit::Place(neighbor, hotbar.selected().into());
    #[cfg(since22)]
    let edit = match hotbar.selected() {
        crate::InventoryItem::Voxel(item) => crate::BlockEdit::Place(neighbor, item.into()),
        crate::InventoryItem::Mesh(id) => crate::BlockEdit::PlaceMesh {
            id,
            origin: neighbor,
            quarter_turns: crate::quarter_turns_facing(*camera.forward()),
        },
    };
    edits.write(edit);
}
