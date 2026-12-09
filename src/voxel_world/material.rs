//! Creates the chunk material (and, depending on the chapter, the voxel texture atlas) before startup.
//!
//! Introduced in chapter 05; later chapters swap the flat colour for a texture (06), a texture atlas (07, 15) and the
//! light-aware material (23). `VoxelWorldPlugin` registers `setup_chunk_material` in `PreStartup`, so the
//! [`ChunkMaterial`] resource exists before any chunk is spawned.

use super::*;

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

#[cfg(all(since15, until19))]
pub(super) fn setup_chunk_material(
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let (atlas, image) = build_voxel_atlas(&mut images).unwrap_or_else(|e| panic!("Failed to build voxel atlas: {e}"));
    let texture = images.add(image);
    commands.insert_resource(SharedVoxelAtlas(Arc::new(atlas)));

    let material = materials.add(StandardMaterial {
        base_color_texture: Some(texture),
        perceptual_roughness: 0.9,
        reflectance: 0.1,
        ..default()
    });

    commands.insert_resource(ChunkMaterial(material));
}

#[cfg(since20)]
pub(super) fn setup_chunk_material(
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<ChunkMaterialAsset>>,
    mut atlas_layouts: ResMut<Assets<TextureAtlasLayout>>,
) {
    let (atlas, image) = build_voxel_atlas(&mut images).unwrap_or_else(|e| panic!("Failed to build voxel atlas: {e}"));

    let texture = images.add(image);
    let layout = atlas_layouts.add(atlas.layout().clone());

    commands.insert_resource(SharedVoxelAtlas(Arc::new(atlas)));
    commands.insert_resource(VoxelAtlasAssets {
        image: texture.clone(),
        layout,
    });

    let base = StandardMaterial {
        base_color_texture: Some(texture),
        perceptual_roughness: 0.9,
        reflectance: 0.1,
        alpha_mode: AlphaMode::Mask(0.5),
        ..default()
    };
    #[cfg(until22)]
    let material = materials.add(base);
    #[cfg(since23)]
    let material = {
        #[allow(unused_mut)]
        let mut extension = ChunkLightExtension::default();
        #[cfg(since24)]
        {
            extension.sun_depth_texture =
                Some(images.add(crate::sky::sun_depth_image(1, 1, "sun shadow material placeholder")));
        }
        materials.add(ChunkLightMaterial { base, extension })
    };
    commands.insert_resource(ChunkMaterial(material));
}
