//! Tests that the inventory UI appears together with the player camera. The plugins are the real ones, but no frame
//! runs: only their observers matter here.

use super::{CreativeInventoryPlugin, HotbarPlugin};
use crate::{PlayerCamera, VoxelAtlasAssets};

use bevy::{prelude::*, scene::ScenePlugin};

#[test]
fn the_player_camera_gets_the_hotbar_and_the_creative_inventory() {
    let mut app = App::new();
    app.add_plugins((
        TaskPoolPlugin::default(),
        AssetPlugin::default(),
        ScenePlugin::default(),
        HotbarPlugin,
        CreativeInventoryPlugin,
    ))
    .insert_resource(VoxelAtlasAssets {
        image: Handle::default(),
        layout: Handle::default(),
    });
    #[cfg(since22)]
    app.insert_resource(crate::MeshStructures::load().unwrap());

    let world = app.world_mut();
    let mut roots = world.query::<(&UiTargetCamera, &Children)>();
    assert_eq!(roots.iter(world).count(), 0);

    let camera = world.spawn(PlayerCamera).id();
    world.flush();
    let targets: Vec<_> = roots.iter(world).map(|(target, _)| target.entity()).collect();
    assert_eq!(targets, [camera, camera]);

    let mut names: Vec<_> = world
        .query::<(&Name, &Children)>()
        .iter(world)
        .filter(|(name, _)| ["Hotbar", "InventoryGrid"].contains(&name.as_str()))
        .map(|(name, children)| (name.as_str(), children.len()))
        .collect();
    names.sort();
    assert_eq!(names.len(), 2);
    assert_eq!(names[0], ("Hotbar", 10));
    assert!(names[1].1 > 10, "the grid has all blocks and terrain types");
}
