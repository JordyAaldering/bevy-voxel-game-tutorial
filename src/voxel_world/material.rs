//! Creates the chunk material (and, depending on the chapter, the voxel texture atlas) before startup.
//!
//! Introduced in chapter 05; later chapters swap the flat colour for a texture (06), a texture atlas (07, 15) and the
//! light-aware material (23). `VoxelWorldPlugin` registers `setup_chunk_material` in `PreStartup`, so the
//! [`ChunkMaterial`] resource exists before any chunk is spawned.

use super::ChunkMaterial;
#[cfg(since15)]
use super::ChunkMaterialAsset;
#[cfg(all(since07, until14))]
use super::{ATLAS_COLUMNS, ATLAS_ROWS, VoxelAtlas};
#[cfg(since20)]
use crate::VoxelAtlasAssets;
#[cfg(since23)]
use crate::{ChunkLightExtension, ChunkLightMaterial};
#[cfg(since15)]
use crate::{SharedVoxelAtlas, build_voxel_atlas};

#[cfg(since15)]
use std::sync::Arc;

use bevy::prelude::*;

#[cfg(until05)]
pub(super) fn setup_chunk_material(mut commands: Commands, mut materials: ResMut<Assets<StandardMaterial>>) {
    let material = materials.add(Color::linear_rgb(0.2, 0.7, 0.3));

    commands.insert_resource(ChunkMaterial(material));
}

#[cfg(all(since06, until14))]
pub(super) fn setup_chunk_material(
    mut commands: Commands,
    mut materials: ResMut<Assets<StandardMaterial>>,
    asset_server: Res<AssetServer>,
) {
    let texture = asset_server.load("spritesheet.png");

    let material = materials.add(StandardMaterial {
        base_color_texture: Some(texture),
        perceptual_roughness: 0.9,
        reflectance: 0.1,
        ..default()
    });

    commands.insert_resource(ChunkMaterial(material));

    #[cfg(since07)]
    commands.insert_resource(VoxelAtlas(TextureAtlasLayout::from_grid(
        UVec2::splat(ATLAS_COLUMNS * ATLAS_ROWS),
        ATLAS_COLUMNS,
        ATLAS_ROWS,
        None,
        None,
    )));
}

#[cfg(since15)]
pub(super) fn setup_chunk_material(
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<ChunkMaterialAsset>>,
    #[cfg(since20)] mut atlas_layouts: ResMut<Assets<TextureAtlasLayout>>,
) {
    let (atlas, image) = build_voxel_atlas(&mut images).unwrap_or_else(|e| panic!("Failed to build voxel atlas: {e}"));
    let texture = images.add(image);
    #[cfg(since20)]
    commands.insert_resource(VoxelAtlasAssets {
        image: texture.clone(),
        layout: atlas_layouts.add(atlas.layout().clone()),
    });
    commands.insert_resource(SharedVoxelAtlas(Arc::new(atlas)));

    let material = StandardMaterial {
        base_color_texture: Some(texture),
        perceptual_roughness: 0.9,
        reflectance: 0.1,
        #[cfg(since20)]
        alpha_mode: AlphaMode::Mask(0.5),
        ..default()
    };

    #[cfg(since23)]
    let material = ChunkLightMaterial {
        base: material,
        extension: ChunkLightExtension {
            #[cfg(since24)]
            sun_depth_texture: Some(images.add(crate::sky::sun_depth_image(1, 1, "sun shadow material placeholder"))),
            ..default()
        },
    };

    commands.insert_resource(ChunkMaterial(materials.add(material)));
}
