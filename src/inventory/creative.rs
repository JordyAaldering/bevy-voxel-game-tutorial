//! `CreativeInventoryPlugin`: the creative inventory window, the item held on the cursor, and a virtual pointer that
//! forwards clicks from the game viewport into the inventory UI.
//!
//! Introduced in chapter 20. It writes [`HeldInventoryItem`] and [`CreativeInventoryState`]: the hotbar takes the held
//! item; the run conditions and the cursor capture read the state.

use super::{CreativeInventorySettings, CreativeInventoryState, HeldInventoryItem, InventoryItem, inventory_icon};
#[cfg(since22)]
use crate::MeshStructures;
use crate::{
    BlockType, GameCursor, GameState, GameViewport, PlayerCamera, SharedVoxelAtlas, TerrainType, VoxelAtlasAssets,
    VoxelTypeItem,
};

use better_default::Default;
use bevy::{
    asset::uuid::Uuid,
    camera::RenderTarget,
    input::mouse::{MouseScrollUnit, MouseWheel},
    picking::{
        PickingSystems,
        pointer::{Location, PointerAction, PointerId, PointerInput, PointerLocation},
    },
    prelude::*,
    window::{CursorGrabMode, CursorOptions, PrimaryWindow},
};

const INVENTORY_POINTER: PointerId = PointerId::Custom(Uuid::from_u128(0x513fdb1910924cd3b8855f7cd53a1841));

pub struct CreativeInventoryPlugin;

#[derive(Clone, Default, Component)]
struct CreativeInventoryRoot;

#[derive(Clone, Default, Component)]
struct InventoryGrid;

#[derive(Clone, Default, Component)]
struct CreativeInventoryItem(#[default(InventoryItem::from(VoxelTypeItem::Air))] InventoryItem);

#[derive(Clone, Default, Component)]
struct CreativeInventoryIcon(#[default(InventoryItem::from(VoxelTypeItem::Air))] InventoryItem);

#[derive(Clone, Default, Component)]
struct CursorItemPreview;

impl Plugin for CreativeInventoryPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<CreativeInventoryState>()
            .init_resource::<CreativeInventorySettings>()
            .init_resource::<HeldInventoryItem>()
            .add_observer(spawn_creative_inventory)
            .add_systems(PostStartup, spawn_inventory_pointer)
            .add_systems(First, (forward_inventory_pointer.in_set(PickingSystems::PostInput),))
            .add_systems(
                PreUpdate,
                (sync_inventory_pointer.after(PickingSystems::ProcessInput).before(PickingSystems::Backend),),
            )
            .add_systems(
                Update,
                (
                    toggle_creative_inventory.run_if(in_state(GameState::Playing)),
                    scroll_creative_inventory,
                    update_cursor_preview,
                    populate_inventory_icons,
                ),
            );
    }
}

/// Spawns the closed inventory window when the player camera is spawned, because the UI is drawn by that camera.
fn spawn_creative_inventory(
    camera: On<Add<PlayerCamera>>,
    mut commands: Commands,
    atlas: Res<VoxelAtlasAssets>,
    settings: Res<CreativeInventorySettings>,
    #[cfg(since22)] meshes: Res<MeshStructures>,
) {
    let mut items: Vec<InventoryItem> = BlockType::ALL
        .into_iter()
        .map(VoxelTypeItem::Block)
        .chain(TerrainType::ALL.into_iter().map(VoxelTypeItem::Terrain))
        .map(InventoryItem::from)
        .collect();
    if settings.show_air {
        items.insert(0, VoxelTypeItem::Air.into());
    }
    #[cfg(since22)]
    items.extend(meshes.ids().map(InventoryItem::Mesh));

    let item_scenes: Vec<Box<dyn Scene>> = items
        .into_iter()
        .map(|item| {
            inventory_item(
                item,
                &atlas,
                #[cfg(since22)]
                &meshes,
            )
        })
        .collect();
    let camera_entity = camera.entity;
    let preview_image = atlas.image.clone();

    commands.spawn_scene(bsn! {
        #CreativeInventory
        CreativeInventoryRoot
        UiTargetCamera(camera_entity)
        GlobalZIndex(10)
        Node {
            width: percent(100),
            height: percent(100),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            display: Display::None,
        }
        Children [
            #CursorItemPreview
            CursorItemPreview
            Node {
                position_type: PositionType::Absolute,
                left: px(0),
                top: px(0),
                width: px(36),
                height: px(36),
                display: Display::None,
            }
            ImageNode {
                image: preview_image,
            }
            GlobalZIndex(30)
            Pickable::IGNORE
            --
            #InventoryPanel
            ZIndex(1)
            Node {
                width: px(640),
                max_width: percent(90),
                height: percent(75),
                max_height: px(560),
                flex_direction: FlexDirection::Column,
                padding: UiRect::all(px(16)),
                row_gap: px(12),
            }
            BackgroundColor(Color::srgba(0.08, 0.08, 0.08, 0.95))
            Children [
                Text::new("Inventory")
                TextFont { font_size: FontSize::Px(24.0) }
                --
                #InventoryGrid
                InventoryGrid
                ScrollPosition::default()
                Node {
                    display: Display::Grid,
                    width: percent(100),
                    flex_grow: 1.0,
                    min_height: px(0),
                    grid_template_columns: RepeatedGridTrack::flex::<Vec<RepeatedGridTrack>>(5, 1.0),
                    column_gap: px(8),
                    row_gap: px(8),
                    overflow: Overflow::scroll_y(),
                }
                BackgroundColor(Color::srgba(0.02, 0.02, 0.02, 0.5))
                Children [{ item_scenes }]
            ]
            --
            #InventoryBackdrop
            Node {
                position_type: PositionType::Absolute,
                left: px(0),
                right: px(0),
                top: px(0),
                bottom: px(0),
            }
            BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.0))
            on(clear_held_item)
        ]
    });
}

fn inventory_item(
    item: InventoryItem,
    atlas: &VoxelAtlasAssets,
    #[cfg(since22)] meshes: &MeshStructures,
) -> Box<dyn Scene> {
    #[cfg(until21)]
    let name = voxel_item_name(item);
    #[cfg(since22)]
    let name = match item {
        InventoryItem::Voxel(voxel) => voxel_item_name(voxel),
        InventoryItem::Mesh(id) => meshes[id].name.clone(),
    };
    let image = atlas.image.clone();
    Box::new(bsn! {
        CreativeInventoryItem(item)
        Node {
            height: px(88),
            flex_direction: FlexDirection::Column,
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            row_gap: px(4),
        }
        BackgroundColor(Color::srgba(0.2, 0.2, 0.2, 0.9))
        on(on_inventory_item_clicked)
        Children [
            CreativeInventoryIcon(item)
            ImageNode { image }
            Node {
                width: px(44),
                height: px(44),
            }
            Pickable::IGNORE
            --
            Text::new(name)
            TextFont { font_size: FontSize::Px(12.0) }
            Pickable::IGNORE
        ]
    })
}

fn voxel_item_name(item: VoxelTypeItem) -> String {
    match item {
        VoxelTypeItem::Block(block) => format!("{block:?}"),
        VoxelTypeItem::Terrain(terrain) => format!("{terrain:?}"),
        VoxelTypeItem::Air => "Air".into(),
        #[cfg(since22)]
        VoxelTypeItem::Occupied(_) => "Occupied".into(),
    }
}

fn on_inventory_item_clicked(
    mut click: On<PointerClick>,
    items: Query<&CreativeInventoryItem>,
    mut held: ResMut<HeldInventoryItem>,
) {
    let Ok(item) = items.get(click.entity) else {
        return;
    };

    held.0 = if held.0 == Some(item.0) { None } else { Some(item.0) };

    click.propagate(false);
}

fn clear_held_item(mut click: On<PointerClick>, mut held: ResMut<HeldInventoryItem>) {
    held.0 = None;
    click.propagate(false);
}

fn spawn_inventory_pointer(mut commands: Commands) {
    commands.spawn(INVENTORY_POINTER);
}

fn cancel_inventory_pointer(commands: &mut Commands, location: Location) {
    commands.write_message(PointerInput::new(INVENTORY_POINTER, location.clone(), PointerAction::Cancel));
    for button in PointerButton::iter() {
        commands.write_message(PointerInput::new(INVENTORY_POINTER, location.clone(), PointerAction::Release(button)));
    }
}

fn forward_inventory_pointer(
    mut commands: Commands,
    mut inputs: MessageReader<PointerInput>,
    game_cursor: Res<GameCursor>,
    game_viewport: Res<GameViewport>,
    inventory: Res<CreativeInventoryState>,
    render_target: Single<&RenderTarget, With<PlayerCamera>>,
    window: Single<Entity, With<PrimaryWindow>>,
    mut pointers: Query<(&PointerId, &mut PointerLocation)>,
) {
    let Some((_, mut pointer)) = pointers.iter_mut().find(|(id, _)| **id == INVENTORY_POINTER) else {
        return;
    };

    if !game_viewport.is_embedded() {
        if let Some(location) = pointer.location.take() {
            cancel_inventory_pointer(&mut commands, location);
        }
        for _ in inputs.read() {}
        return;
    }

    let Some(target) = render_target.normalize(Some(*window)) else {
        return;
    };

    for input in inputs.read().filter(|input| input.pointer_id == PointerId::Mouse) {
        let Some(position) = inventory.open.then_some(game_cursor.position).flatten() else {
            if let Some(location) = pointer.location.take() {
                cancel_inventory_pointer(&mut commands, location);
            }
            continue;
        };
        let location = Location {
            target: target.clone(),
            position,
        };
        let previous = pointer.location.as_ref().map(|location| location.position).unwrap_or(position);
        pointer.location = Some(location.clone());
        if matches!(input.action, PointerAction::Move { .. }) || previous != position {
            commands.write_message(PointerInput::new(
                INVENTORY_POINTER,
                location.clone(),
                PointerAction::Move {
                    delta: position - previous,
                },
            ));
        }
        if !matches!(input.action, PointerAction::Move { .. }) {
            commands.write_message(PointerInput::new(INVENTORY_POINTER, location, input.action));
        }
    }

    let position = inventory.open.then_some(game_cursor.position).flatten();
    if let Some(position) = position {
        let location = Location { target, position };
        if pointer.location.as_ref() != Some(&location) {
            let previous = pointer.location.as_ref().map(|location| location.position).unwrap_or(position);
            pointer.location = Some(location.clone());
            commands.write_message(PointerInput::new(
                INVENTORY_POINTER,
                location,
                PointerAction::Move {
                    delta: position - previous,
                },
            ));
        }
    } else if let Some(location) = pointer.location.take() {
        cancel_inventory_pointer(&mut commands, location);
    }
}

fn sync_inventory_pointer(
    game_cursor: Res<GameCursor>,
    game_viewport: Res<GameViewport>,
    inventory: Res<CreativeInventoryState>,
    render_target: Single<&RenderTarget, With<PlayerCamera>>,
    window: Single<Entity, With<PrimaryWindow>>,
    mut pointers: Query<(&PointerId, &mut PointerLocation)>,
) {
    let Some((_, mut pointer)) = pointers.iter_mut().find(|(id, _)| **id == INVENTORY_POINTER) else {
        return;
    };
    let location = if inventory.open && game_viewport.is_embedded() {
        game_cursor
            .position
            .zip(render_target.normalize(Some(*window)))
            .map(|(position, target)| Location { target, position })
    } else {
        None
    };
    pointer.location = location;
}

fn update_cursor_preview(
    held: Res<HeldInventoryItem>,
    state: Res<CreativeInventoryState>,
    game_cursor: Res<GameCursor>,
    atlas: Res<VoxelAtlasAssets>,
    voxel_atlas: Res<SharedVoxelAtlas>,
    asset_server: Res<AssetServer>,
    preview: Single<(&mut Node, &mut ImageNode), With<CursorItemPreview>>,
    #[cfg(since22)] meshes: Res<MeshStructures>,
) {
    let (mut node, mut image) = preview.into_inner();

    let Some(item) = held.0.filter(|_| state.open) else {
        node.display = Display::None;
        return;
    };

    let Some(position) = game_cursor.position else {
        node.display = Display::None;
        return;
    };

    node.display = Display::Flex;
    node.left = px(position.x + 16.0);
    node.top = px(position.y + 16.0);
    *image = inventory_icon(
        item,
        &atlas,
        &voxel_atlas,
        &asset_server,
        #[cfg(since22)]
        &meshes,
    );
}

fn toggle_creative_inventory(
    keyboard: Res<ButtonInput<KeyCode>>,
    mut state: ResMut<CreativeInventoryState>,
    mut held: ResMut<HeldInventoryItem>,
    mut root: Single<&mut Node, With<CreativeInventoryRoot>>,
    mut cursor: Single<&mut CursorOptions, With<PrimaryWindow>>,
) {
    if !keyboard.just_pressed(KeyCode::KeyE) {
        return;
    }

    state.open = !state.open;

    if state.open {
        state.cursor_was_locked = cursor.grab_mode == CursorGrabMode::Locked;

        cursor.grab_mode = CursorGrabMode::None;
        cursor.visible = true;

        root.display = Display::Flex;
    } else {
        root.display = Display::None;

        // Closing the inventory also drops the held item.
        held.0 = None;

        if state.cursor_was_locked {
            cursor.grab_mode = CursorGrabMode::Locked;
            cursor.visible = false;
        }
    }
}

fn scroll_creative_inventory(
    mut mouse: MessageReader<MouseWheel>,
    state: Res<CreativeInventoryState>,
    grid: Single<(&mut ScrollPosition, &ComputedNode), With<InventoryGrid>>,
) {
    if !state.open {
        return;
    }

    let (mut position, computed) = grid.into_inner();

    let max_y = (computed.content_size().y - computed.size().y).max(0.0) * computed.inverse_scale_factor();

    for event in mouse.read() {
        let delta = match event.unit {
            MouseScrollUnit::Line => event.y * 40.0,
            MouseScrollUnit::Pixel => event.y,
        };

        position.y = (position.y - delta).clamp(0.0, max_y);
    }
}

/// Replaces the placeholder image of new icons with the picture of their item.
fn populate_inventory_icons(
    atlas: Res<VoxelAtlasAssets>,
    voxel_atlas: Res<SharedVoxelAtlas>,
    asset_server: Res<AssetServer>,
    mut icons: Query<(&CreativeInventoryIcon, &mut ImageNode), Added<CreativeInventoryIcon>>,
    #[cfg(since22)] meshes: Res<MeshStructures>,
) {
    for (icon, mut image) in &mut icons {
        *image = inventory_icon(
            icon.0,
            &atlas,
            &voxel_atlas,
            &asset_server,
            #[cfg(since22)]
            &meshes,
        );
    }
}
