#[cfg(since19)]
use crate::{BlockType, TerrainType};
use crate::{Direction, VoxelType};

use std::{collections::BTreeSet, fs, path::Path, sync::Arc};

use better_default::Default;
use bevy::{
    asset::RenderAssetUsages,
    image::{CompressedImageFormats, ImageSampler, ImageType, TextureAtlasBuilder},
    platform::collections::HashMap,
    prelude::*,
};

const VOXELS_DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/assets/voxels");

#[cfg(since20)]
#[derive(Resource)]
pub struct VoxelAtlasAssets {
    pub image: Handle<Image>,
    pub layout: Handle<TextureAtlasLayout>,
}

/// A voxel's inventory icon and either one set of faces or multiple variants.
#[cfg(since19)]
#[derive(serde::Deserialize)]
struct VoxelSpec {
    icon: String,
    #[serde(flatten)]
    faces: VoxelFaces,
}

/// A voxel is either described by a single set of faces, or by a list of
/// alternative looks of which one is picked per voxel position.
#[derive(serde::Deserialize)]
#[serde(untagged, deny_unknown_fields)]
enum VoxelFaces {
    Faces(FaceSpec),
    Variants { variants: Vec<FaceSpec> },
}

impl VoxelFaces {
    fn variants(&self) -> &[FaceSpec] {
        match self {
            Self::Faces(spec) => std::slice::from_ref(spec),
            Self::Variants { variants } => variants,
        }
    }
}

#[derive(Resource)]
pub struct SharedVoxelAtlas(pub Arc<VoxelAtlas>);

#[cfg(until18)]
#[derive(Resource)]
pub struct VoxelAtlas {
    layout: TextureAtlasLayout,
    /// Atlas index per voxel type, variant, and direction. Air is never rendered and has no variants.
    faces: Vec<Vec<[usize; 6]>>,
}

#[cfg(since19)]
#[derive(Resource)]
pub struct VoxelAtlas {
    layout: TextureAtlasLayout,
    /// Atlas index per voxel type, used for inventory icons.
    #[cfg(since20)]
    icons: HashMap<VoxelType, usize>,
    /// Atlas index per voxel type, variant, and direction. Air is never rendered and has no variants.
    faces: HashMap<VoxelType, Vec<[usize; 6]>>,
}

impl VoxelAtlas {
    pub fn layout(&self) -> &TextureAtlasLayout {
        &self.layout
    }
}

#[cfg(until18)]
impl VoxelAtlas {
    /// `variant_seed` picks one of the voxel's variants; the same seed always gives the same variant.
    pub fn texture(&self, voxel: VoxelType, direction: Direction, variant_seed: u32) -> usize {
        let variants = &self.faces[voxel as usize];
        variants[variant_seed as usize % variants.len()][direction as usize]
    }
}

#[cfg(since19)]
impl VoxelAtlas {
    #[cfg(since20)]
    pub fn icon(&self, voxel: VoxelType) -> usize {
        *self.icons.get(&voxel).expect("voxel has no atlas icon")
    }

    /// `variant_seed` picks one of the voxel's variants; the same seed always gives the same variant.
    pub fn texture(&self, voxel: VoxelType, direction: Direction, variant_seed: u32) -> usize {
        let variants = self.faces.get(&voxel).expect("voxel has no atlas entry");
        variants[variant_seed as usize % variants.len()][direction as usize]
    }
}

/// Describes which image is used on each face of a voxel, as found in `voxels_ch15.toml` or `voxels.toml`.
/// More specific faces take precedence: `front`/`back`/`left`/`right`, then
/// `sides` (horizontal faces only) or `top`/`bottom`, then `all`.
#[derive(Default, serde::Deserialize)]
#[serde(default, deny_unknown_fields)]
struct FaceSpec {
    all: Option<String>,
    top: Option<String>,
    bottom: Option<String>,
    sides: Option<String>,
    front: Option<String>,
    back: Option<String>,
    left: Option<String>,
    right: Option<String>,
}

impl FaceSpec {
    fn resolve(&self, direction: Direction) -> Option<&str> {
        match direction {
            Direction::Top => self.top.as_ref(),
            Direction::Bottom => self.bottom.as_ref(),
            Direction::Front => self.front.as_ref().or(self.sides.as_ref()),
            Direction::Back => self.back.as_ref().or(self.sides.as_ref()),
            Direction::Left => self.left.as_ref().or(self.sides.as_ref()),
            Direction::Right => self.right.as_ref().or(self.sides.as_ref()),
        }
        .or(self.all.as_ref())
        .map(String::as_str)
    }
}

#[cfg(since19)]
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct VoxelSpecs {
    blocks: HashMap<BlockType, VoxelSpec>,
    terrain: HashMap<TerrainType, VoxelSpec>,
}

/// The image name of one face: the voxel, its variant, the direction of the face, and the name.
type ResolvedFace = (VoxelType, usize, Direction, String);

/// Looks up the image name of every face of every variant of `voxel`. Fails if there are no variants, or if a face
/// has no image.
fn resolve_faces(voxel: VoxelType, faces: &VoxelFaces) -> Result<Vec<ResolvedFace>, String> {
    if faces.variants().is_empty() {
        return Err(format!("{voxel:?} has an empty list of variants in the voxel atlas specification"));
    }

    let mut resolved = Vec::new();
    for (variant, face_spec) in faces.variants().iter().enumerate() {
        for direction in Direction::ALL {
            let name = face_spec
                .resolve(direction)
                .ok_or_else(|| format!("{voxel:?} variant {variant} has no image for its {direction:?} face"))?;
            resolved.push((voxel, variant, direction, name.to_owned()));
        }
    }

    Ok(resolved)
}

/// Loads the images with these `names` from `assets/voxels`, and packs them into one image.
///
/// Returns the layout, the index in that layout of each name, and the packed image. The names are a sorted set, so
/// every image is loaded once, and always in the same order.
fn pack_images(
    images: &mut Assets<Image>,
    names: BTreeSet<String>,
) -> Result<(TextureAtlasLayout, HashMap<String, usize>, Image), String> {
    let mut loaded = Vec::new();
    for name in names {
        let path = Path::new(VOXELS_DIR).join(format!("{name}.png"));
        let bytes = fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        let image = Image::from_buffer(
            &bytes,
            ImageType::Extension("png"),
            CompressedImageFormats::NONE,
            true,
            ImageSampler::nearest(),
            RenderAssetUsages::default(),
        )
        .map_err(|e| format!("{}: {e}", path.display()))?;
        loaded.push((name, images.add(image)));
    }

    let mut builder = TextureAtlasBuilder::default();
    for (_, handle) in &loaded {
        builder.add_texture(Some(handle.id()), images.get(handle).unwrap());
    }

    let (layout, sources, image) = builder.build().map_err(|e| format!("failed to pack atlas: {e}"))?;
    let indices =
        loaded.into_iter().map(|(name, handle)| (name, sources.texture_index(handle.id()).unwrap())).collect();

    Ok((layout, indices, image))
}

/// TOML schema checks for the chapter-gated voxel atlas specifications.
#[cfg(test)]
mod tests {
    use super::*;

    /// The frozen pre-category atlas must retain the raw voxel-key TOML representation.
    #[cfg(until18)]
    #[test]
    fn frozen_voxel_spec_is_toml_valid() {
        let toml = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/assets/voxels/voxels_ch15.toml"));
        let specs: HashMap<VoxelType, VoxelFaces> = toml::from_str(toml).unwrap();
        assert!(VoxelType::ALL.into_iter().filter(|voxel| voxel.is_solid()).all(|voxel| specs.contains_key(&voxel)));
    }

    /// The split block and terrain atlas must deserialize with category-aware TOML tables.
    #[cfg(since19)]
    #[test]
    fn split_voxel_spec_is_toml_valid() {
        let toml = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/assets/voxels/voxels.toml"));
        let specs: VoxelSpecs = toml::from_str(toml).unwrap();
        assert!(BlockType::ALL.into_iter().all(|block| specs.blocks.contains_key(&block)));
        assert!(TerrainType::ALL.into_iter().all(|terrain| specs.terrain.contains_key(&terrain)));
    }
}

/// Builds the atlas from the images in `assets/voxels`, as described by `voxels_ch15.toml`.
#[cfg(until18)]
pub fn build_voxel_atlas(images: &mut Assets<Image>) -> Result<(VoxelAtlas, Image), String> {
    let toml_path = Path::new(VOXELS_DIR).join("voxels_ch15.toml");
    let toml = fs::read_to_string(&toml_path).map_err(|e| format!("{}: {e}", toml_path.display()))?;
    let specs: HashMap<VoxelType, VoxelFaces> =
        toml::from_str(&toml).map_err(|e| format!("{}: {e}", toml_path.display()))?;

    let mut resolved = Vec::new();
    for voxel in VoxelType::ALL.into_iter().filter(|v| v.is_solid()) {
        let spec =
            specs.get(&voxel).ok_or_else(|| format!("no entry for {voxel:?} in the voxel atlas specification"))?;
        resolved.extend(resolve_faces(voxel, spec)?);
    }

    let names = resolved.iter().map(|(.., name)| name.clone()).collect();
    let (layout, indices, image) = pack_images(images, names)?;

    let mut faces = vec![Vec::new(); VoxelType::ALL.len()];
    for (voxel, variant, direction, name) in resolved {
        let variants: &mut Vec<[usize; 6]> = &mut faces[voxel as usize];
        if variants.len() <= variant {
            variants.resize(variant + 1, [0; 6]);
        }

        variants[variant][direction as usize] = indices[&name];
    }

    Ok((VoxelAtlas { layout, faces }, image))
}

/// Builds the atlas from the images in `assets/voxels`, as described by `voxels.toml`.
#[cfg(since19)]
pub fn build_voxel_atlas(images: &mut Assets<Image>) -> Result<(VoxelAtlas, Image), String> {
    let toml_path = Path::new(VOXELS_DIR).join("voxels.toml");
    let toml = fs::read_to_string(&toml_path).map_err(|e| format!("{}: {e}", toml_path.display()))?;
    let specs: VoxelSpecs = toml::from_str(&toml).map_err(|e| format!("{}: {e}", toml_path.display()))?;

    let mut resolved = Vec::new();
    let mut resolved_icons = Vec::new();
    for (voxel, spec) in
        BlockType::ALL.into_iter().map(|block| (VoxelType::from_block(block), specs.blocks.get(&block))).chain(
            TerrainType::ALL.into_iter().map(|terrain| (VoxelType::from_terrain(terrain), specs.terrain.get(&terrain))),
        )
    {
        let Some(spec) = spec else {
            return Err(format!("no entry for {voxel:?} in the voxel atlas specification"));
        };

        resolved_icons.push((voxel, spec.icon.clone()));
        resolved.extend(resolve_faces(voxel, &spec.faces)?);
    }

    let face_names = resolved.iter().map(|(.., name)| name.clone());
    let icon_names = resolved_icons.iter().map(|(_, name)| name.clone());
    let (layout, indices, image) = pack_images(images, face_names.chain(icon_names).collect())?;

    #[cfg(since20)]
    let icons = resolved_icons.into_iter().map(|(voxel, name)| (voxel, indices[&name])).collect();

    let mut faces = HashMap::default();
    for (voxel, variant, direction, name) in resolved {
        let variants = faces.entry(voxel).or_insert_with(Vec::new);
        if variants.len() <= variant {
            variants.resize(variant + 1, [0; 6]);
        }

        variants[variant][direction as usize] = indices[&name];
    }

    let atlas = VoxelAtlas {
        layout,
        #[cfg(since20)]
        icons,
        faces,
    };
    Ok((atlas, image))
}
