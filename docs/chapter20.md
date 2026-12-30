# Inventory

We now have access to many different blocks and terrain types, but no way to choose which one we want to place.
For this, we need some kind of inventory.
For now, we'll implement just a _creative_ inventory, from which we can pick any voxel type and place it in the world.
We also need a _hotbar_: a row of slots at the bottom of the screen, for the voxels we're currently using.

To start, we'll define just the hotbar, with a predefined selection of voxels.
Then we'll add the creative inventory, from which you can drag voxels into the hotbar.

Unlike the editor, which is a tool for us, the inventory is part of the game, so we'll build it with [Bevy's UI](https://bevy.org/learn/quick-start/getting-started/ui) rather than egui.
Bevy's UI is built from entities with a `Node` component, laid out with flexbox or CSS grid, and we can spawn it with `bsn!` scenes just like the rest of our game.

## Items

What can we put in the inventory?
For now only voxels, but later chapters will add other things.
So I define an `InventoryItem` type, which for now is just the unpacked voxel type from the previous chapter, `VoxelTypeItem`.
It's small and `Copy`, so we can pass it around freely.

We need three shared resources:

- `Hotbar`: ten slots with an item each, and the index of the selected slot.
  I fill it with a selection of terrain types and blocks by default.
- `HeldInventoryItem`: the item that's currently "on the cursor", picked up from the creative inventory, if any.
- `CreativeInventoryState`: whether the creative inventory is open, which the player's input needs to know.

I split the code into a `HotbarPlugin` and a `CreativeInventoryPlugin`.
They only communicate through these resources, so either one works without the other.

## Icons

Each item needs an icon.
We already have all textures in the voxel atlas, so the easiest icon is one of those textures.
Add an `icon` key to every entry of `voxels.toml` with the name of an image, for example the side of a grass block, and store the atlas index of each icon in the `VoxelAtlas`.

Bevy's `ImageNode` can show a single tile of an atlas with `ImageNode::from_atlas_image`, which takes the image and a `TextureAtlas` with the layout handle and the index.
That means the atlas image and layout must be assets, so in the material setup, also add the layout to `Assets<TextureAtlasLayout>`, and keep both handles in a resource.

## The hotbar

Spawn the hotbar as a row of ten square slots at the bottom centre of the screen, each with an icon as a child.
Give each slot a `HotbarSlot { index }` component, so we know which slot is which.

Select a slot with the number keys (1 to 9, and 0 for the tenth), or by scrolling the mouse wheel, wrapping around at both ends.
Highlight the selected slot by changing its `BackgroundColor`, and update the icons whenever the `Hotbar` resource changes (`hotbar.is_changed()`).

Then change the place action of chapter 8: instead of always placing dirt, place the voxel in the selected slot.

> Our game view is rendered to an image in the editor, so the UI has to be rendered to that image too.
> Give the UI's root node a `UiTargetCamera` with the player camera's entity; otherwise Bevy draws it on the window, behind the editor.

That camera doesn't exist yet at startup, because the player only spawns once the first chunks are ready.
So spawn the UI from an observer of `On<Add<PlayerCamera>>`, like we did in chapter 12 to render the camera into its tab.
The new slots don't have their icons and highlight yet, so also call `hotbar.set_changed()` there; otherwise they only appear once you select another slot.

## The creative inventory

Press E to open the creative inventory: a window in the centre of the screen, with a scrollable grid of every voxel type.
Spawn it hidden, from the same kind of observer as the hotbar.
While it's open, release the cursor so you can click, and don't let the player walk, look around or break blocks.
When it closes, capture the cursor again if it was captured before.

Opening the inventory doesn't pause the game: we free the cursor ourselves, and the state stays `Playing`.
Only let E do something `in_state(GameState::Playing)`, so you can't open the inventory while the game is paused.
The other way around, let `toggle_cursor` ignore both Escape and clicks while the inventory is open.
A click now picks an item instead of capturing the cursor, so if Escape did pause the game, you couldn't resume it.

Clicking an item in the grid picks it up into `HeldInventoryItem`, and draw its icon at the cursor so you can see what you're holding.
Clicking a hotbar slot while holding an item puts it in that slot.
Clicking anywhere else drops it.

For the clicks, use Bevy's [picking](https://docs.rs/bevy/latest/bevy/picking/index.html): an observer on each item with `on(on_item_clicked)` in the scene, which receives `On<PointerClick>` events.
For scrolling, a `Node` with `overflow: Overflow::scroll_y()` and a `ScrollPosition` that you change on mouse-wheel events.

### Clicking inside the game tab

There's one problem, though.
Picking works with the mouse position in the window, but our UI is drawn into the game tab of the editor, at a different position and size.
So clicks never hit the right item.

The solution is a _custom pointer_.
Bevy's picking supports multiple pointers, each with its own `PointerId`, which is how it supports touch input, for example.
I spawn a pointer with `PointerId::Custom`, and every frame I send it `PointerInput` messages at the position of our `GameCursor` from chapter 12, which is the cursor position mapped into the game view.
Its location points at the player camera's render target image, rather than the window, so picking tests it against the UI in that image.
When the cursor leaves the game view, cancel the pointer and release its buttons, so nothing stays pressed.

## Transparent blocks

Now that we can place glass, it would be nice if it were see-through.
The cheapest way is _alpha masking_: every pixel is either fully opaque or fully transparent, depending on whether its alpha is above a threshold.
Set the chunk material's `alpha_mode` to `AlphaMode::Mask(0.5)`.
Unlike real transparency (`AlphaMode::Blend`), this needs no sorting, and the depth buffer keeps working.

Faces behind glass are still hidden by our mesher, because glass is solid.
To fix that, make transparent blocks count as transparent in the face-visibility check, but don't hide faces between two glass blocks.
That fits better with lighting in chapter 23, which also needs to know which blocks let light through, so I'll leave it for now.
