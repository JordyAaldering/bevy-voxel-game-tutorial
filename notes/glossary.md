# Glossary

Terms used in the code, the chapters and these notes. One entry per line, so `grep -i TERM notes/glossary.md` finds it.
Format: `- **Term** (where, since chapter): definition.` Keep entries to one or two sentences; link a design note for more.

## World and coordinates

- **Voxel**: one cell of the world grid. Stored as a `VoxelType`.
- **Chunk** (`chunk.rs`, ch04): a column of `CHUNK_WIDTH × CHUNK_HEIGHT × CHUNK_WIDTH` voxels; the unit of generation, meshing, lighting and saving. The ECS entity has the `Chunk` component; the voxels live in `ChunkData`.
- **ChunkData** (`chunk.rs`, ch04): the voxels of one chunk plus per-chunk state (generation phase, mesh instances, light version). Shared behind an `Arc` and cloned on write.
- **VoxelWorld** (`voxel_world.rs`, ch05): resource mapping `ChunkCoord` to `ChunkData`; entry point for reading and writing voxels across chunks.
- **ChunkCoord** (`coords/chunk_coord.rs`, ch04): the (x, z) index of a chunk.
- **VoxelCoord** (`coords/voxel_coord.rs`, ch04): a position inside one chunk.
- **WorldCoord** (`coords/world_coord.rs`, ch07): an integer voxel position in the world; splits into `chunk_coord()` and `local_coord()`.
- **Direction** (`coords/direction.rs`, ch03): one of the six axis directions of a voxel face.
- **Neighbors / ChunkNeighbors** (`chunk_neighbors.rs`, ch08): the chunks around a chunk, needed by meshing and lighting to look across chunk borders.
- **Spawn radius / retire** (`voxel_world/load_radius.rs`, `voxel_world/chunk_loading.rs`, ch10): chunks within the radius around the player are spawned; chunks outside it are *retired* (marked) and later despawned.

## Voxel types

- **VoxelType** (chapter file, `mod voxel`): the voxel stored in a chunk. Since ch19 a packed `u16`: 3 category bits and 13 type bits.
- **Category** (ch19, ch22): the top bits of a `VoxelType`: Air, Block, Terrain, and since ch22 Occupied.
- **BlockType** (chapter file, ch19): voxels rendered as cubes (wood, glass, torch, ...).
- **TerrainType** (chapter file, ch19): voxels rendered with marching cubes (grass, dirt, stone, ores).
- **Occupied** (ch22): voxel category for voxels covered by a mesh structure; stores an `OriginOffset`.
- **Voxel atlas** (`voxel_atlas.rs`, ch15): texture array built from `assets/voxels/` and the voxel JSON; replaces the fixed atlas of ch06.
- **Light level** (`BlockType::light_level`, ch23): how much light an emissive block emits (0 = none).

## Generation

- **Generation phase** (`chunk/phase.rs`, ch13): the stage a chunk is in: Height → Ores → Caves → Structures → Lighting → Mesh → Done.
- **NeighborRequirement** (`chunk/phase.rs`, ch13): which neighbors must have reached a phase before a chunk may run it (`NONE` or `SQUARE_1`).
- **NeedsGenerationCheck** (`chunk/phase.rs`, ch13): marker for chunks whose phase may be able to advance.
- **ChunkGenerationTask** (`chunk/phase.rs`, ch13): component holding the async task of the phase being run.
- **ChunkDataChanged** (`chunk/phase.rs`, ch13): entity event fired when a chunk's data changes, so it and its neighbors are re-checked/re-meshed.
- **MeshTask** (`voxel_world/meshing.rs`, ch08–12): async remeshing task of a chunk; from ch13 the generation pipeline builds meshes.
- **NoiseSettings** (`noise.rs`, ch09): octaves, amplitude, frequency, bias of a noise layer; `area2` samples a chunk-sized area.
- **TerrainConfig** (chapter file, ch09–16): terrain settings before biomes; replaced by `WorldConfig`.
- **WorldConfig / Biome** (`biome.rs`, ch17): biomes chosen by temperature and humidity, each with height noise, surface/subsurface voxels and structures.
- **Ore / caves** (`ore.rs`, ch17): ores placed by height range and rarity; caves carved by noise.
- **GPU noise** (`noise/gpu.rs`, ch18): noise evaluated in WESL compute shaders.
- **Structure** (`structure.rs`, ch16/ch21): a voxel structure (tree, house) stamped into the world. `StructurePlacement` says where a biome places it; `PlacedStructure` is one placement.
- **Mesh structure** (`mesh_structure.rs`, ch22): a glTF model placed in the voxel world (trees, workbench); defined in `assets/meshes.json`. Loaded as glTF `WorldAsset` / `WorldAssetRoot` (Bevy 0.20 names for `Scene` / `SceneRoot`).
- **Footprint** (ch22): the voxels a mesh structure occupies, relative to its origin.
- **Variant** (ch22): one of several models of a mesh structure; all variants share the footprint.
- **OriginOffset** (`mesh_structure.rs`, ch22): 4 bits per axis in an Occupied voxel pointing back to the structure's origin voxel.
- **MeshInstance** (`mesh_structure.rs`, ch22): one placed mesh structure, saved in the owning chunk's `ChunkData.meshes`.

## Rendering

- **MeshData** (`meshdata.rs`, ch03): builder for quads/triangles that becomes a Bevy `Mesh`.
- **ChunkMeshes** (`chunk.rs`, ch19): the two meshes of a chunk: `voxels` (cubes) and `terrain` (marching cubes).
- **Marching cubes** (`marching.rs`, ch19): builds the smooth terrain surface from terrain voxels.
- **ChunkMaterial** (`voxel_world.rs`, ch05): the material shared by chunk meshes.
- **ChunkLightMaterial** (`sky.rs`, ch23): `ExtendedMaterial` that applies baked light and `sun_intensity` (shader `assets/shaders/chunk_light.wesl`).
- **Block light / sky light** (`light.rs`, ch23): light from emissive blocks and from the open sky, each 0..`MAX_LIGHT_LEVEL`, baked per vertex into `ATTRIBUTE_UV_1`.
- **ChunkLight / LightMap** (`light.rs`, ch23): computed light levels of a chunk / one bit per voxel of the flood-fill area.
- **Light version** (`ChunkData`, ch23): counter bumped by `invalidate_light`; lighting tasks started for an older version are discarded.
- **Sun shadow view** (`sun_shadow.rs`, ch24): the player-centred, orthographic, depth-only camera that continuously orbits using `TimeOfDay` and +Z up, looking toward the player from the signed sun direction. Voxel/terrain chunk meshes, `PlacedMesh` descendants, and hierarchies marked `SunShadowCaster` render in its separate layer as well as the ordinary layer. Late scene children are tagged by the caster sync system because render layers are not inherited.
- **Sun depth target** (`sun_shadow.rs`, ch24): the persistent Depth32Float image copied from the sun shadow view’s transient Bevy depth attachment after the prepass. It stores raw reverse-Z depth (empty is zero); cutout pixels are excluded by the same prepass.
- **Sun shadow visibility** (`chunk_light.wesl`, ch24): a 0..1 value from reverse-Z `GreaterEqual` PCF. It attenuates only baked sky light before block/sky selection, leaving block light and the minimum night brightness intact.
- **SunDepth debug view** (`debug_shaders.rs`, ch24): a runtime full-screen post-process selected through reflected `DebugShaderSettings` that directly loads the raw sun depth target instead of showing the ordinary game image.
- **TimeOfDay** (`sky.rs`, ch23): resource driving the sun and `sun_intensity`.

## Game and tools

- **GameMode** (`gamemode.rs`, ch07): survival/creative style movement modes.
- **Raycast / DDA** (`raycast.rs`, ch08): voxel traversal to find the targeted voxel. Since ch22 `MeshPicker` checks mesh structures first.
- **Inventory / hotbar** (`inventory.rs`, `inventory/creative.rs`, `inventory/hotbar.rs`, ch20): creative inventory grid and hotbar; items are `InventoryItem` (Voxel | Mesh, ch22).
- **Editor** (`editor.rs`, `editor/`, ch12): egui_dock editor with an orbit camera; the game renders into the **game view** (`game_view.rs`), whose cursor is tracked by `GameCursor`.
- **Telemetry** (`telemetry.rs`, ch11): axum websocket server streaming stats to `ws/telemetry.html`.
- **Structure editor** (`src/structure_editor.rs`, ch21+): separate binary to build structures; works for ch22+ only.
- **Save data** (ch14): chunk `.bin` files (wincode) plus `world.bin` (and `world.json` since ch17) in the save directory; settings JSON in `savedata/settings`.
- **Save directory** (`save_dir.rs`, ch14): where the world is loaded from and saved to; the optional command-line argument, or else `DEFAULT_SAVE_DIR` (`savedata/world`), which is wiped for a fresh world each run. `scripts/run-chapter.sh` uses `savedata/chapterNN`.

## Tutorial machinery

- **Chapter file** (`src/chapterNN.rs`): the crate root of chapter NN; only config, plugin wiring and the `voxel` module.
- **Active chapter**: the chapter whose file is the `main` bin path in `Cargo.toml` (`scripts/chapter.sh N` switches it).
- **Chapter gates** (`build.rs`): `sinceNN`, `untilNN`, `onlyNN` cfg flags. See `notes/design/chapter-gates.md`.
- **Expanded source** (`scripts/chapter-diff.sh`): a chapter's code with all gates resolved, in `target/chapter-src/NN`.
