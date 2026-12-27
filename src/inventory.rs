//! The inventory: the items a player can hold, the hotbar and the creative inventory.
//!
//! Introduced in chapter 20. This root holds the item type, the resources that other code uses (`Hotbar`,
//! `CreativeInventoryState`, `CreativeInventorySettings`), and what only the two plugins share (`HeldInventoryItem` and
//! the icon helper). The plugins live in their own files and only talk to each other through these resources.

use crate::{BlockType, SharedVoxelAtlas, TerrainType, VoxelAtlasAssets, VoxelType, VoxelTypeItem};
#[cfg(since22)]
use crate::{MeshId, MeshStructures};

use better_default::Default;
use bevy::prelude::*;

mod creative;
mod hotbar;
#[cfg(test)]
mod tests;

pub use creative::CreativeInventoryPlugin;
pub use hotbar::HotbarPlugin;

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

#[derive(Default, Resource)]
pub struct CreativeInventorySettings {
    /// Whether air is a pickable item in the creative inventory;
    /// used for the structure editor.
    pub show_air: bool,
}

/// Whether the creative inventory is open. While it is, the player input doesn't reach the game.
#[derive(Default, Resource)]
pub struct CreativeInventoryState {
    pub open: bool,
    cursor_was_locked: bool,
}

/// The item on the cursor, picked up in the creative inventory and dropped in a slot of the hotbar.
#[derive(Default, Resource)]
struct HeldInventoryItem(Option<InventoryItem>);

/// The items in the hotbar. The player input places the selected one.
#[derive(Resource)]
pub struct Hotbar {
    slots: [InventoryItem; 10],
    selected: usize,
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
            ]
            .map(InventoryItem::from),
            selected: 0,
        }
    }
}

impl Hotbar {
    pub fn selected(&self) -> InventoryItem {
        self.slots[self.selected]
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
