//! The packed voxel type stored in every chunk (ch19+), shared by the chapters and the structure editor.
//!
//! This file has the parts that stay the same when you add a block: the bit packing (`VoxelType`), the unpacked form
//! (`VoxelTypeItem`), and the `voxel_ids!` macro. The lists of blocks and terrain types are in the `voxel` module of
//! the crate root (the chapter file, or `structure_editor.rs`), which uses the macro to define `BlockType` and
//! `TerrainType`.

#[cfg(since22)]
use crate::OriginOffset;
use crate::{BlockType, TerrainType};

/// Defines enums whose variants are numbered from 0 in the order they are written, for use as the lower 13 bits of a
/// `VoxelType`.
///
/// Write normal enums inside the macro. Each one also gets:
///
/// - the derives and representation that every voxel enum needs. The TOML name of a variant is its name in lowercase.
/// - `ALL`: every variant, so that `ALL[id]` is the variant with that id.
/// - `TryFrom<u16>`: from an id back to the variant. For an unknown id, the error names the enum without its `Type`
///   suffix, e.g. "Invalid block type: 99" for `BlockType`.
///
/// Saved chunks contain the ids, so add new variants at the end: inserting or reordering them changes the voxels in
/// existing saves. Explicit discriminants (`Log = 3`) are not accepted, because `ALL[id]` relies on the numbering.
macro_rules! voxel_ids {
    ($(
        $(#[$meta:meta])*
        pub enum $name:ident { $($variant:ident),* $(,)? }
    )*) => { $(
        $(#[$meta])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        #[derive(wincode::SchemaWrite, wincode::SchemaRead)]
        #[derive(serde::Serialize, serde::Deserialize)]
        #[serde(rename_all = "lowercase")]
        #[repr(u16)]
        pub enum $name { $($variant),* }

        impl $name {
            // A macro can't count, so take the length of an array with one string per variant
            pub const ALL: [Self; [$(stringify!($variant)),*].len()] = [$(Self::$variant),*];
        }

        impl TryFrom<u16> for $name {
            type Error = String;

            fn try_from(value: u16) -> std::result::Result<Self, Self::Error> {
                Self::ALL.get(value as usize).copied().ok_or_else(|| {
                    let kind = stringify!($name).trim_end_matches("Type").to_lowercase();
                    format!("Invalid {kind} type: {value}")
                })
            }
        }
    )* };
}
// Makes the macro available by path, so the `voxel` module can import it like any other item
pub(super) use voxel_ids;

/// A compact representation of a voxel type.
///
/// A voxel can represent air, a block type, or a terrain type. These categories
/// are encoded into a single `u16` to keep voxel storage memory-efficient.
///
/// The 16 bits are divided into two fields:
///
/// - The upper 3 bits identify the voxel category.
/// - The lower 13 bits identify the specific type within that category.
///
/// This allows for up to 8 categories, each with up to 8192 distinct types.
///
/// The category discriminants are:
///
/// | Category | Bits  |
/// |----------|-------|
/// | Air      | `000` |
/// | Block    | `001` |
/// | Terrain  | `010` |
///
/// The individual block and terrain types are defined as separate enums.
/// Their discriminants are stored in the lower 13 bits, allowing them to
/// retain the type safety and readability of enums without requiring
/// a larger representation for every voxel.
///
/// A regular enum containing these categories would require the compiler
/// to represent both the category discriminant and its associated payload.
/// By encoding both explicitly, we guarantee that each `VoxelType` occupies
/// exactly two bytes.
///
/// Most operations can work directly on the packed representation using
/// bit masks, avoiding the need to unpack the value. The `unpack` method is
/// provided for cases where the actual `BlockType` or `TerrainType` is needed.
///
/// An occupied voxel (since chapter 22) is part of a mesh structure, such as a tree. It is invisible,
/// but solid. Its category bits are `011`, and its payload points to the origin of that structure.
#[derive(
    Clone,
    Copy,
    Debug,
    PartialEq,
    Eq,
    Hash,
    wincode::SchemaWrite,
    wincode::SchemaRead,
    serde::Serialize,
    serde::Deserialize,
)]
#[repr(transparent)]
pub struct VoxelType(u16);

/// The unpacked form of a `VoxelType`, for code that needs the actual block or terrain type: structure files, the
/// inventory and light sources. Convert with `VoxelType::unpack` and `.into()`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum VoxelTypeItem {
    Air,
    Block(BlockType),
    Terrain(TerrainType),
    #[cfg(since22)]
    Occupied(OriginOffset),
}

impl Into<VoxelType> for VoxelTypeItem {
    fn into(self) -> VoxelType {
        match self {
            Self::Air => VoxelType::AIR,
            Self::Block(block) => VoxelType::from_block(block),
            Self::Terrain(terrain) => VoxelType::from_terrain(terrain),
            #[cfg(since22)]
            Self::Occupied(offset) => VoxelType::occupied(offset),
        }
    }
}

impl VoxelType {
    /// The lower 13 bits are the type, the upper 3 bits are the category.
    const TYPE_MASK: u16 = 0x1FFF;
    const CATEGORY_MASK: u16 = 0xE000;

    const DISCRIMINANT_AIR: u16 = 0b000 << 13;
    const DISCRIMINANT_BLOCK: u16 = 0b001 << 13;
    const DISCRIMINANT_TERRAIN: u16 = 0b010 << 13;
    #[cfg(since22)]
    const DISCRIMINANT_OCCUPIED: u16 = 0b011 << 13;

    pub const AIR: Self = Self(Self::DISCRIMINANT_AIR);

    pub const fn from_block(block: BlockType) -> Self {
        Self(Self::DISCRIMINANT_BLOCK | (block as u16))
    }

    pub const fn from_terrain(terrain: TerrainType) -> Self {
        Self(Self::DISCRIMINANT_TERRAIN | (terrain as u16))
    }

    #[cfg(since22)]
    pub const fn occupied(offset: OriginOffset) -> Self {
        Self(Self::DISCRIMINANT_OCCUPIED | offset.to_bits())
    }

    #[cfg(until21)]
    pub const fn is_transparent(self) -> bool {
        self.is_air()
    }

    #[cfg(since22)]
    pub const fn is_transparent(self) -> bool {
        self.is_air() || self.is_occupied()
    }

    pub const fn is_solid(self) -> bool {
        !self.is_air()
    }

    pub const fn is_air(self) -> bool {
        (self.0 & Self::CATEGORY_MASK) == Self::DISCRIMINANT_AIR
    }

    pub const fn is_block(self) -> bool {
        (self.0 & Self::CATEGORY_MASK) == Self::DISCRIMINANT_BLOCK
    }

    pub const fn is_terrain(self) -> bool {
        (self.0 & Self::CATEGORY_MASK) == Self::DISCRIMINANT_TERRAIN
    }

    #[cfg(since22)]
    pub const fn is_occupied(self) -> bool {
        (self.0 & Self::CATEGORY_MASK) == Self::DISCRIMINANT_OCCUPIED
    }

    /// Where to find the origin of the mesh structure that occupies this voxel.
    #[cfg(since22)]
    pub const fn origin_offset(self) -> Option<OriginOffset> {
        if self.is_occupied() {
            Some(OriginOffset::from_bits(self.0 & Self::TYPE_MASK))
        } else {
            None
        }
    }

    /// The block, terrain type or origin offset in this voxel. Fails for ids and categories that don't exist, for
    /// example in a save from a version with more blocks.
    #[cfg_attr(
        until22,
        allow(dead_code, reason = "the game first needs it for light sources, in chapter 23")
    )]
    pub fn unpack(self) -> Result<VoxelTypeItem, String> {
        let discriminant = self.0 & Self::CATEGORY_MASK;
        let payload = self.0 & Self::TYPE_MASK;
        Ok(match discriminant {
            Self::DISCRIMINANT_AIR => VoxelTypeItem::Air,
            Self::DISCRIMINANT_BLOCK => VoxelTypeItem::Block(BlockType::try_from(payload)?),
            Self::DISCRIMINANT_TERRAIN => VoxelTypeItem::Terrain(TerrainType::try_from(payload)?),
            #[cfg(since22)]
            Self::DISCRIMINANT_OCCUPIED => VoxelTypeItem::Occupied(OriginOffset::from_bits(payload)),
            _ => return Err(format!("Invalid voxel discriminant: {discriminant:#X}")),
        })
    }
}

/// These tests run for the chapter and for the structure editor (`cargo test` tests both binaries), so they also check
/// the editor's own copy of the block and terrain lists.
///
/// All chapters from ch19 share the tables below. To test a type that chapter NN adds, put `#[cfg(sinceNN)]` before its
/// entry; without the gate, the tests of older chapters don't compile.
#[cfg(test)]
mod tests {
    use super::*;

    /// The ids and names used by existing saves, structure files and `voxels.toml`. Never change an entry; when you add
    /// a type at the end of its list, you can add it here too, with a `sinceNN` gate (see above).
    const BLOCKS: &[(BlockType, u16, &str)] = &[
        (BlockType::Log, 0x2000, "log"),
        (BlockType::Leaves, 0x2001, "leaves"),
        (BlockType::BrickGrey, 0x2002, "brickgrey"),
        (BlockType::BrickRed, 0x2003, "brickred"),
        (BlockType::Cactus, 0x2004, "cactus"),
        (BlockType::CottonBlue, 0x2005, "cottonblue"),
        (BlockType::CottonGreen, 0x2006, "cottongreen"),
        (BlockType::CottonRed, 0x2007, "cottonred"),
        (BlockType::CottonWhite, 0x2008, "cottonwhite"),
        (BlockType::Glass, 0x2009, "glass"),
    ];
    const TERRAIN: &[(TerrainType, u16, &str)] = &[
        (TerrainType::Grass, 0x4000, "grass"),
        (TerrainType::Dirt, 0x4001, "dirt"),
        (TerrainType::Stone, 0x4002, "stone"),
        (TerrainType::StoneCoal, 0x4003, "stonecoal"),
        (TerrainType::StoneIron, 0x4004, "stoneiron"),
        (TerrainType::StoneGold, 0x4005, "stonegold"),
        (TerrainType::StoneDiamond, 0x4006, "stonediamond"),
        (TerrainType::Sand, 0x4007, "sand"),
        (TerrainType::Snow, 0x4008, "snow"),
        (TerrainType::Ice, 0x4009, "ice"),
    ];

    /// TOML needs a top-level key, so enum serialization is checked inside this wrapper.
    #[derive(serde::Serialize, serde::Deserialize)]
    struct VoxelValue {
        voxel: VoxelTypeItem,
    }

    /// Checks the packed value, both save formats (wincode for chunks, TOML for structures) and unpacking of one type.
    fn check_format(item: VoxelTypeItem, bits: u16, expected: &str) {
        let voxel: VoxelType = item.into();
        assert_eq!(voxel.0, bits, "{item:?}");
        assert_eq!(voxel.unpack(), Ok(item));
        assert_eq!(wincode::serialize(&voxel).unwrap(), bits.to_le_bytes(), "{item:?}");
        assert_eq!(wincode::deserialize::<VoxelType>(&bits.to_le_bytes()).unwrap(), voxel);
        let toml = toml::to_string_pretty(&VoxelValue { voxel: item }).unwrap();
        assert_eq!(toml, expected);
        assert_eq!(toml::from_str::<VoxelValue>(&toml).unwrap().voxel, item);
    }

    #[test]
    fn saved_ids_and_names_do_not_change() {
        assert_eq!(size_of::<VoxelType>(), 2);
        check_format(VoxelTypeItem::Air, 0, "voxel = \"air\"\n");
        for &(block, bits, name) in BLOCKS {
            check_format(VoxelTypeItem::Block(block), bits, &format!("[voxel]\nblock = \"{name}\"\n"));
        }

        for &(terrain, bits, name) in TERRAIN {
            check_format(VoxelTypeItem::Terrain(terrain), bits, &format!("[voxel]\nterrain = \"{name}\"\n"));
        }
    }

    /// Occupied voxels retain their signed origin offset in packed saves and in TOML structures.
    #[cfg(since22)]
    #[test]
    fn occupied_round_trips_toml() {
        let offset = OriginOffset::new(1, -1, 2).unwrap();
        check_format(VoxelTypeItem::Occupied(offset), 0x62F1, "[voxel.occupied]\nx = 1\ny = -1\nz = 2\n");
    }

    #[test]
    fn all_is_indexed_by_id() {
        let blocks: Vec<_> = BLOCKS.iter().map(|(block, ..)| *block).collect();
        let terrain: Vec<_> = TERRAIN.iter().map(|(terrain, ..)| *terrain).collect();
        assert!(BlockType::ALL.starts_with(&blocks));
        assert!(TerrainType::ALL.starts_with(&terrain));
        for (id, block) in BlockType::ALL.into_iter().enumerate() {
            assert_eq!(block as usize, id);
        }

        for (id, terrain) in TerrainType::ALL.into_iter().enumerate() {
            assert_eq!(terrain as usize, id);
        }
    }

    #[test]
    fn every_voxel_is_in_one_category() {
        let blocks = BlockType::ALL.map(VoxelType::from_block);
        let terrain = TerrainType::ALL.map(VoxelType::from_terrain);
        assert!(VoxelType::AIR.is_air() && !VoxelType::AIR.is_block() && !VoxelType::AIR.is_terrain());
        assert!(!VoxelType::AIR.is_solid() && VoxelType::AIR.is_transparent());
        assert!(blocks.iter().all(|voxel| voxel.is_block() && !voxel.is_terrain() && !voxel.is_air()));
        assert!(terrain.iter().all(|voxel| voxel.is_terrain() && !voxel.is_block() && !voxel.is_air()));
        // The first block and the first terrain type both have id 0, like air
        assert!(blocks.iter().chain(&terrain).all(|voxel| voxel.is_solid() && !voxel.is_transparent()));
    }

    #[test]
    fn invalid_values_are_errors() {
        assert_eq!(VoxelType(0x3FFF).unpack(), Err("Invalid block type: 8191".into()));
        assert_eq!(VoxelType(0x5FFF).unpack(), Err("Invalid terrain type: 8191".into()));
        assert_eq!(VoxelType(0x8000).unpack(), Err("Invalid voxel discriminant: 0x8000".into()));
    }

    /// `voxels.toml` is shared by the chapter and the structure editor, so a type that was added to only one of their
    /// lists fails here.
    ///
    /// A chapter that adds a type can't just add it to this file: older chapters read it too, and their atlas rejects
    /// unknown keys. Give those chapters a copy of the old file, like `voxels_ch15.toml` for ch15-18, and gate the path
    /// here and in `voxel_atlas.rs`.
    #[test]
    fn lists_match_voxels_toml() {
        use std::collections::BTreeSet;

        let toml = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/assets/voxels/voxels.toml"));
        let toml: toml::Value = toml::from_str(toml).unwrap();
        let keys = |section: &str| -> BTreeSet<String> {
            toml.get(section).unwrap().as_table().unwrap().keys().cloned().collect()
        };

        let blocks: BTreeSet<_> = BLOCKS.iter().map(|(_, _, name)| (*name).to_owned()).collect();
        let terrain: BTreeSet<_> = TERRAIN.iter().map(|(_, _, name)| (*name).to_owned()).collect();
        assert_eq!(blocks, keys("blocks"));
        assert_eq!(terrain, keys("terrain"));
    }
}
