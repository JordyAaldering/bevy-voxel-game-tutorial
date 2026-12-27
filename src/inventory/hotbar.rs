//! `HotbarPlugin`: the row of ten quick-access slots at the bottom of the screen, selected with the number keys or the
//! scroll wheel.
//!
//! Introduced in chapter 20. It owns the UI of the [`Hotbar`] resource; clicking a slot while an item is held (see
//! [`HeldInventoryItem`]) puts that item in the slot.

use super::{HeldInventoryItem, Hotbar, inventory_icon};
#[cfg(since22)]
use crate::MeshStructures;
use crate::{PlayerCamera, SharedVoxelAtlas, VoxelAtlasAssets, game_view_captured};

use better_default::Default;
use bevy::{input::mouse::MouseWheel, prelude::*};

pub struct HotbarPlugin;

impl Plugin for HotbarPlugin {
    fn build(&self, app: &mut App) {
        // `init_resource` keeps an existing resource, so this is safe next to `CreativeInventoryPlugin`.
        app.init_resource::<Hotbar>().init_resource::<HeldInventoryItem>().add_observer(spawn_hotbar).add_systems(
            Update,
            (
                (hotbar_keyboard_input, hotbar_scroll_input).run_if(game_view_captured),
                (update_hotbar_ui, update_hotbar_icons).after(hotbar_keyboard_input),
            ),
        );
    }
}

/// GUI component for a single hotbar slot, which holds the icon of the block
/// and a visual indicator if it is selected.
#[derive(Component, Clone, Default)]
struct HotbarSlot {
    index: usize,
}

#[derive(Component, Clone, Default)]
struct HotbarIcon {
    index: usize,
}

/// Spawns the UI of the hotbar when the player camera is spawned, because the UI is drawn by that camera.
fn spawn_hotbar(
    camera: On<Add<PlayerCamera>>,
    mut commands: Commands,
    mut hotbar: ResMut<Hotbar>,
    atlas: Res<VoxelAtlasAssets>,
) {
    // The icons and the selected slot are only drawn after a change, and the new slots don't have them yet
    hotbar.set_changed();

    let slots: Vec<Box<dyn Scene>> = hotbar
        .slots
        .iter()
        .copied()
        .enumerate()
        .map(|(index, _)| {
            let image = atlas.image.clone();
            Box::new(bsn! {
                HotbarSlot { index }
                Node {
                    width: px(48),
                    height: px(48),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                }
                BackgroundColor(Color::srgba(0.3, 0.3, 0.3, 0.9))
                on(on_hotbar_slot_clicked)
                Children [
                    HotbarIcon { index }
                    ImageNode { image }
                    Node {
                        width: px(36),
                        height: px(36),
                    }
                    Pickable::IGNORE
                ]
            }) as Box<dyn Scene>
        })
        .collect();
    let camera_entity = camera.entity;

    commands.spawn_scene(bsn! {
        UiTargetCamera(camera_entity)
        GlobalZIndex(20)
        Pickable::IGNORE
        Node {
            width: percent(100),
            height: percent(100),
            flex_direction: FlexDirection::Column,
            justify_content: JustifyContent::FlexEnd,
            align_items: AlignItems::Center,
            padding: UiRect::bottom(px(24)),
        }
        Children [
            #Hotbar
            Node {
                flex_direction: FlexDirection::Row,
                column_gap: px(4),
                padding: UiRect::all(px(4)),
            }
            BackgroundColor(Color::srgba(0.05, 0.05, 0.05, 0.8))
            Children [{ slots }]
        ]
    });
}

fn on_hotbar_slot_clicked(
    mut click: On<PointerClick>,
    slots: Query<&HotbarSlot>,
    mut hotbar: ResMut<Hotbar>,
    mut held: ResMut<HeldInventoryItem>,
) {
    let Ok(slot) = slots.get(click.entity) else {
        return;
    };

    if let Some(item) = held.0.take() {
        hotbar.slots[slot.index] = item;
    }

    click.propagate(false);
}

fn update_hotbar_icons(
    hotbar: Res<Hotbar>,
    atlas: Res<VoxelAtlasAssets>,
    voxel_atlas: Res<SharedVoxelAtlas>,
    asset_server: Res<AssetServer>,
    mut icons: Query<(&HotbarIcon, &mut ImageNode)>,
    #[cfg(since22)] meshes: Res<MeshStructures>,
) {
    if !hotbar.is_changed() {
        return;
    }

    for (icon, mut image) in &mut icons {
        *image = inventory_icon(
            hotbar.slots[icon.index],
            &atlas,
            &voxel_atlas,
            &asset_server,
            #[cfg(since22)]
            &meshes,
        );
    }
}

fn hotbar_keyboard_input(keyboard: Res<ButtonInput<KeyCode>>, mut hotbar: ResMut<Hotbar>) {
    let keys = [
        KeyCode::Digit1,
        KeyCode::Digit2,
        KeyCode::Digit3,
        KeyCode::Digit4,
        KeyCode::Digit5,
        KeyCode::Digit6,
        KeyCode::Digit7,
        KeyCode::Digit8,
        KeyCode::Digit9,
        KeyCode::Digit0,
    ];

    for (index, key) in keys.iter().enumerate() {
        if keyboard.just_pressed(*key) {
            hotbar.selected = index;
            return;
        }
    }
}

fn hotbar_scroll_input(mut mouse: MessageReader<MouseWheel>, mut hotbar: ResMut<Hotbar>) {
    for event in mouse.read() {
        if event.y < 0.0 {
            hotbar.selected = (hotbar.selected + 1) % 10;
        } else if event.y > 0.0 {
            hotbar.selected = (hotbar.selected + 9) % 10;
        }
    }
}

fn update_hotbar_ui(hotbar: Res<Hotbar>, mut slots: Query<(&HotbarSlot, &mut BackgroundColor)>) {
    if !hotbar.is_changed() {
        return;
    }

    for (slot, mut background) in &mut slots {
        background.0 = if slot.index == hotbar.selected {
            Color::WHITE
        } else {
            Color::BLACK
        };
    }
}
