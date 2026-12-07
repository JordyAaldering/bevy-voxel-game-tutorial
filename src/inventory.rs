use crate::{
    BlockType,
    PlayerCamera,
    SharedVoxelAtlas,
    TerrainType,
    VoxelType,
    VoxelTypeItem,
    GameCursor,
    GameViewport,
    game_view_captured,
    VoxelAtlasAssets,
};
#[cfg(since22)]
use crate::{MeshId, MeshStructures};

use better_default::Default;
use bevy::{
    prelude::*,
    asset::uuid::Uuid,
    camera::RenderTarget,
    input::mouse::{MouseScrollUnit, MouseWheel},
    picking::{PickingSystems, pointer::{Location, PointerAction, PointerId, PointerInput, PointerLocation}},
    window::{CursorGrabMode, CursorOptions, PrimaryWindow},
};

const INVENTORY_POINTER: PointerId = PointerId::Custom(Uuid::from_u128(0x513fdb1910924cd3b8855f7cd53a1841));

/// Something that can be held in the inventory.
#[cfg(until21)]
pub type InventoryItem = VoxelTypeItem;

/// Something that can be held in the inventory.
#[cfg(since22)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InventoryItem {
    Voxel(VoxelTypeItem),
    Mesh(MeshId),
}

#[cfg(since22)]
impl From<VoxelTypeItem> for InventoryItem {
    fn from(item: VoxelTypeItem) -> Self {
        Self::Voxel(item)
    }
}

pub struct CreativeInventoryPlugin;

#[derive(Default, Resource)]
pub struct CreativeInventorySettings {
    /// Whether air is a pickable item in the creative inventory;
    /// used for the structure editor.
    pub show_air: bool,
}

#[derive(Default, Resource)]
pub struct CreativeInventoryState {
    pub open: bool,
    cursor_was_locked: bool,
}

#[derive(Clone, Default, Component)]
struct CreativeInventoryRoot;

#[derive(Clone, Default, Component)]
struct InventoryGrid;

#[derive(Default, Resource)]
pub struct HeldInventoryItem(pub Option<InventoryItem>);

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
            .add_systems(PostStartup, (
                spawn_creative_inventory,
                spawn_inventory_pointer,
                populate_inventory_icons,
            ).chain())
            .add_systems(First, (
                forward_inventory_pointer
                    .in_set(PickingSystems::PostInput),
            ))
            .add_systems(PreUpdate, (
                sync_inventory_pointer
                    .after(PickingSystems::ProcessInput)
                    .before(PickingSystems::Backend),
            ))
            .add_systems(Update, (
                    toggle_creative_inventory,
                    scroll_creative_inventory,
                    update_cursor_preview,
            ));
    }
}

fn spawn_creative_inventory(
    mut commands: Commands,
    atlas: Res<VoxelAtlasAssets>,
    settings: Res<CreativeInventorySettings>,
    camera: Single<Entity, With<PlayerCamera>>,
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
        .map(|item| inventory_item(
            item,
            &atlas,
            #[cfg(since22)] &meshes,
        ))
        .collect();
    let camera_entity = *camera;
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

    held.0 = if held.0 == Some(item.0) {
        None
    } else {
        Some(item.0)
    };

    click.propagate(false);
}

fn clear_held_item(
    mut click: On<PointerClick>,
    mut held: ResMut<HeldInventoryItem>,
) {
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
        let location = Location { target: target.clone(), position };
        let previous = pointer.location.as_ref().map(|location| location.position).unwrap_or(position);
        pointer.location = Some(location.clone());
        if matches!(input.action, PointerAction::Move { .. }) || previous != position {
            commands.write_message(PointerInput::new(
                INVENTORY_POINTER, location.clone(), PointerAction::Move { delta: position - previous },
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
                INVENTORY_POINTER, location, PointerAction::Move { delta: position - previous },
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
        game_cursor.position
            .zip(render_target.normalize(Some(*window)))
            .map(|(position, target)| Location {
                target,
                position,
            })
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
        #[cfg(since22)] &meshes,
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

    let max_y = (
        computed.content_size().y - computed.size().y
    ).max(0.0) * computed.inverse_scale_factor();

    for event in mouse.read() {
        let delta = match event.unit {
            MouseScrollUnit::Line => event.y * 40.0,
            MouseScrollUnit::Pixel => event.y,
        };

        position.y = (position.y - delta).clamp(0.0, max_y);
    }
}

pub struct HotbarPlugin;

impl Plugin for HotbarPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Hotbar>()
            .add_systems(PostStartup, (
                spawn_hotbar, // .after(spawn_player),
            ))
            .add_systems(Update, (
                (
                    hotbar_keyboard_input,
                    hotbar_scroll_input,
                ).run_if(game_view_captured),
                (
                    update_hotbar_ui,
                    update_hotbar_icons,
                ).after(hotbar_keyboard_input),
            ));
    }
}

#[derive(Resource)]
pub struct Hotbar {
    slots: [InventoryItem; 10],
    selected: usize,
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

impl Default for Hotbar {
    fn default() -> Self {
        Self {
            slots: [
                VoxelTypeItem::Terrain(TerrainType::Grass),
                VoxelTypeItem::Terrain(TerrainType::Dirt),
                VoxelTypeItem::Terrain(TerrainType::Stone),
                VoxelTypeItem::Terrain(TerrainType::Sand),
                VoxelTypeItem::Terrain(TerrainType::Ice),
                VoxelTypeItem::Block(BlockType::Log),
                VoxelTypeItem::Block(BlockType::Leaves),
                VoxelTypeItem::Block(BlockType::BrickGrey),
                VoxelTypeItem::Block(BlockType::CottonBlue),
                VoxelTypeItem::Block(BlockType::Glass),
            ].map(InventoryItem::from),
            selected: 0,
        }
    }
}

impl Hotbar {
    pub fn selected(&self) -> InventoryItem {
        self.slots[self.selected]
    }
}

fn spawn_hotbar(
    mut commands: Commands,
    hotbar: Res<Hotbar>,
    atlas: Res<VoxelAtlasAssets>,
    camera: Single<Entity, With<PlayerCamera>>,
) {
    let slots: Vec<Box<dyn Scene>> = hotbar.slots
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
    let camera_entity = *camera;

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

fn populate_inventory_icons(
    atlas: Res<VoxelAtlasAssets>,
    voxel_atlas: Res<SharedVoxelAtlas>,
    asset_server: Res<AssetServer>,
    mut icons: Query<(&CreativeInventoryIcon, &mut ImageNode)>,
    #[cfg(since22)] meshes: Res<MeshStructures>,
) {
    for (icon, mut image) in &mut icons {
        *image = inventory_icon(
            icon.0,
            &atlas,
            &voxel_atlas,
            &asset_server,
            #[cfg(since22)] &meshes,
        );
    }
}

fn inventory_icon(
    item: InventoryItem,
    atlas: &VoxelAtlasAssets,
    voxel_atlas: &SharedVoxelAtlas,
    asset_server: &AssetServer,
    #[cfg(since22)] meshes: &MeshStructures,
) -> ImageNode {
    #[cfg(since22)]
    let item = match item {
        InventoryItem::Voxel(item) => item,
        InventoryItem::Mesh(id) => return ImageNode::new(meshes[id].preview_image.clone()),
    };

    if item == VoxelTypeItem::Air {
        ImageNode::new(asset_server.load("items/air.png"))
    } else {
        let voxel: VoxelType = item.into();
        ImageNode::from_atlas_image(
            atlas.image.clone(),
            TextureAtlas {
                layout: atlas.layout.clone(),
                index: voxel_atlas.0.icon(voxel),
            },
        )
    }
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
            #[cfg(since22)] &meshes,
        );
    }
}

fn hotbar_keyboard_input(
    keyboard: Res<ButtonInput<KeyCode>>,
    mut hotbar: ResMut<Hotbar>,
) {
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

fn hotbar_scroll_input(
    mut mouse: MessageReader<MouseWheel>,
    mut hotbar: ResMut<Hotbar>,
) {
    for event in mouse.read() {
        if event.y < 0.0 {
            hotbar.selected = (hotbar.selected + 1) % 10;
        } else if event.y > 0.0 {
            hotbar.selected = (hotbar.selected + 9) % 10;
        }
    };
}

fn update_hotbar_ui(
    hotbar: Res<Hotbar>,
    mut slots: Query<(&HotbarSlot, &mut BackgroundColor)>,
) {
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
