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
- **BlockEdit** (`voxel_world/block_edit.rs`, ch08): message that asks the world to break or place a voxel, or (ch22) a mesh structure. Applied in the order sent, in the same frame.
- **ChunkSystems** (`voxel_world.rs`, ch08): the public system sets of the world in `Update`: `Edit`, `Load` (ch10), `Generate` (ch13).
- **Load centre / ChunkLoadCentre** (`voxel_world/chunk_loading.rs`, ch10): resource with the x and z that chunks are loaded around; the player plugin writes it, the world reads it. `None` loads nothing. Since ch13 it starts at the spawn point.
- **Spawn radius / retire** (`voxel_world/load_radius.rs`, `voxel_world/chunk_loading.rs`, ch10): chunks within the radius around the load centre are spawned; chunks more than half a chunk outside it are *retired* (marked) and later despawned.

## Voxel types

- **VoxelType** (chapter file until ch18, `voxel_type.rs` since ch19): the voxel stored in a chunk. Since ch19 a packed `u16`: 3 category bits and 13 type bits.
- **VoxelTypeItem** (`voxel_type.rs`, ch19): the unpacked form of a `VoxelType`, a normal enum with the block or terrain type inside.
- **voxel_ids!** (`voxel_type.rs`, ch19): macro around the `BlockType` and `TerrainType` lists; generates `ALL` and `TryFrom<u16>`. A type's position in its list is its id in saves.
- **Category** (ch19, ch22): the top bits of a `VoxelType`: Air, Block, Terrain, and since ch22 Occupied.
- **BlockType** (chapter file, ch19): voxels rendered as cubes (log, leaves, glass, cotton, ...).
- **TerrainType** (chapter file, ch19): voxels rendered with marching cubes (grass, dirt, stone, ores).
- **Occupied** (ch22): voxel category for voxels covered by a mesh structure; stores an `OriginOffset`.
- **Voxel atlas** (`voxel_atlas.rs`, ch15): texture atlas (one packed image with a `TextureAtlasLayout`) built from `assets/voxels/` and the voxel TOML; replaces the fixed atlas of ch06.
- **Light level** (`BlockType::light_level`, ch23): how much light an emissive block emits (`None` = no light).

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
- **Ore / caves** (`ore.rs`; caves: `Caves` in `biome.rs`; both applied in `voxel_world/worldgen.rs`, ch17): ores placed by height range and rarity; caves carved by noise.
- **GPU noise** (`noise/gpu.rs`, ch18): noise evaluated in WESL compute shaders.
- **Structure** (`structure.rs`, ch16/ch21): a voxel structure (tree, house) stamped into the world. `StructurePlacement` says where a biome places it; `PlacedStructure` is one placement. Both are in `structure/placement.rs` since ch21; in ch16–20 `PlacedStructure` is an alias of `WorldCoord`.
- **Mesh structure** (`mesh_structure.rs`, ch22): a glTF model placed in the voxel world (trees); defined in `assets/meshes.toml`. Loaded as glTF `WorldAsset` / `WorldAssetRoot` (Bevy 0.20 names for `Scene` / `SceneRoot`).
- **Footprint** (ch22): the voxels a mesh structure occupies, relative to its origin.
- **Variant** (ch22): one of several models of a mesh structure; all variants share the footprint.
- **OriginOffset** (`mesh_structure.rs`, ch22): 4 bits per axis in an Occupied voxel pointing back to the structure's origin voxel.
- **MeshInstance** (`mesh_structure.rs`, ch22): one placed mesh structure, saved in the owning chunk's `ChunkData.meshes`.

## Rendering

- **MeshData** (`meshdata.rs`, ch03): builder for quads/triangles that becomes a Bevy `Mesh`.
- **ChunkMeshes** (`chunk/terrain_mesh.rs`, ch19): the two meshes of a chunk: `voxels` (cubes) and `terrain` (marching cubes).
- **Marching cubes** (`marching.rs`, ch19): builds the smooth terrain surface from terrain voxels.
- **ChunkMaterial** (`voxel_world.rs`, ch05): the material shared by chunk meshes.
- **ChunkLightMaterial** (`light/material.rs`, ch23): `ExtendedMaterial` that applies baked light and `sun_intensity` (shader `assets/shaders/chunk_light.wesl`).
- **Block light / sky light** (`light.rs`, ch23): light from emissive blocks and from the open sky, each 0..`MAX_LIGHT_LEVEL`, baked per vertex into `ATTRIBUTE_UV_1`.
- **ChunkLight / LightMap** (`light.rs`, ch23): computed light levels of a chunk / one bit per voxel of the flood-fill area.
- **Light version** (`ChunkData`, ch23): counter bumped by `invalidate_light`; lighting tasks started for an older version are discarded.
- **Sun shadow view** (`sun_shadow.rs`, ch24): the player-centred, orthographic, depth-only camera that continuously orbits along the tilted sun path (`sky::sun_direction`, up = the orbit normal), looking toward the player from the signed sun direction. Voxel/terrain chunk meshes and `PlacedMesh` descendants render in its separate layer as well as the ordinary layer. Late scene children are tagged by the caster sync system because render layers are not inherited.
- **Shadow strength** (`sky::sun_shadow_strength`, uniform `shadow_strength`, ch24): how much the sun shadow darkens sky light, 0 to 1: a smoothstep of the sun height from sin 3° to sin 15°, computed on the CPU from the quantised fraction. The shader applies `mix(1.0, shadowed, shadow_strength)`, so shadows fade out at dusk and are absent at night.
- **Sun depth target** (`sun_shadow.rs`, ch24): the persistent Depth32Float image copied from the sun shadow view’s transient Bevy depth attachment after the prepass. It stores raw reverse-Z depth (empty is zero); cutout pixels are excluded by the same prepass.
- **Sun shadow visibility** (`chunk_light.wesl`, ch24): 0 or 1 from N·L gating and nine (3x3) reverse-Z `GreaterEqual` linear comparison taps, averaged and thresholded at 0.5 with a ramp about one pixel wide (hard edges that follow smooth lines, not the texel grid). It attenuates only baked sky light before block/sky selection, leaving block light and the minimum night brightness intact.
- **N·L / terminator** (`chunk_light.wesl`, ch24): the dot product of the surface normal and the direction towards the sun; where it is ≤ 0 (past the terminator, the line where a surface turns away from the sun) the surface is shadowed without reading the shadow map, which removes acne on slopes almost parallel to the sunlight. On marching-cubes terrain the gate uses the smooth lighting normal (since the smooth-terminator task), so the terminator sweeps across a hill instead of following facet edges.
- **Shadow terminator problem** (ch24): with a hard N·L gate, a coarse mesh of flat facets crosses the terminator facet by facet, so whole slopes "pop" into shadow and neighbouring facets shadow each other (sawtooth). Known from Chiang, Li & Burley, "Taming the Shadow Terminator" (2019) and Hanika, "Hacking the Shadow Terminator" (2021); fixed here with smooth lighting normals plus a terrace offset.
- **Smooth lighting normal** (`marching::SolidField::smooth_normal`, ch24): the normal stored in `ATTRIBUTE_NORMAL` for marching-cubes vertices: the negated gradient of a Gaussian-blurred (sigma 1, cut at 2.5 blocks) solid-occupancy field, so it describes the smooth hill the voxels approximate. Used for N·L and the shadow offset only; the shader rebuilds the flat facet normal for face shading. Falls back to the facet normal where the blur cancels or points against the facet.
- **Terrace offset** (`chunk_light.wesl`, `SUN_SHADOW_TERRACE_OFFSET`, ch24): an extra half-block push of the shadow lookup along the smooth normal, applied where smooth and facet normals disagree, so the lookup point lies above the facet staircase and facets stop shadowing their neighbours. Zero on block faces, flat ground and models, which keep tight contact shadows.
- **Filter-then-threshold** (`chunk_light.wesl`, ch24): shadow edges made by smoothly filtering the comparison results (a 3x3 grid of linear taps) and then cutting at 0.5; the cut follows the filter's smooth 0.5 contour, so edges are hard without texel stairs. The ramp width uses `fwidth` (screen-space change per pixel), which needs uniform control flow.
- **Shadow acne / peter-panning** (ch24): acne is self-shadowing speckle or sawtooth stripes when a surface compares against its own depth in the shadow map; peter-panning is the opposite error, shadows detaching from their caster because the bias is too large.
- **Slope-scaled bias** (`chunk_light.wesl`, ch24): a normal offset proportional to the shadow-map texel size times sin(angle to the sun) (`SUN_SHADOW_SLOPE_BIAS_TEXELS`, with a `SUN_SHADOW_MIN_BIAS_TEXELS` floor), so grazing surfaces get enough bias against acne and sun-facing ones little enough to avoid peter-panning.
- **Stable shadow map / texel snapping** (`sun_shadow.rs`, ch24): the sun camera centre is snapped to whole texels across the sunlight (and whole blocks along it) and the sun angle is quantised to `SUN_ANGLE_STEP_DEGREES`, so the texel grid stays fixed in the world and shadow edges do not crawl.
- **Sun path tilt** (`sky/sun.rs`, ch24): `SUN_ORBIT_TILT` (25°) rotates the sun's orbit around +X so the noon sun is never parallel to vertical block faces; sunrise and sunset stay at +X/-X.
- **SunDepth debug view** (`debug_shaders.rs`, ch24): a runtime full-screen post-process selected through reflected `DebugShaderSettings` that directly loads the raw sun depth target instead of showing the ordinary game image.
- **TimeOfDay** (`sky.rs`, ch23): resource driving the sun and `sun_intensity`. Can be changed and stopped (`paused`) in the inspector; not saved.

## Game and tools

- **GameMode** (`gamemode.rs`, ch07): the movement mode, `Survival` or `Spectator` (flying); F switches.
- **Raycast / DDA** (`raycast.rs`, ch08): voxel traversal to find the targeted voxel. Since ch22 `MeshPicker` checks mesh structures first.
- **Explicit air** (`ExplicitAirBlocks`, ch19): positions that a structure wants to be empty, so placing it clears them. Only the structure editor records them; in the game the set stays empty.
- **TargetFinder** (`player/target.rs`, ch08): system parameter that finds what the player looks at, for the selection outline and for breaking and placing.
- **Inventory / hotbar** (`inventory.rs`, `inventory/creative.rs`, `inventory/hotbar.rs`, ch20): creative inventory grid and hotbar; items are `InventoryItem` (Voxel | Mesh, ch22).
- **Editor** (`editor.rs`, `editor/`, ch12): egui_dock editor with an orbit camera; the game renders into the **game view** (`game_view.rs`), whose cursor is tracked by `GameCursor`.
- **Telemetry** (`telemetry.rs`, ch11): axum websocket server streaming stats to `ws/telemetry.html`.
- **Structure editor** (`src/structure_editor.rs`, ch21+): separate binary to build structures; works for ch22+ only.
- **Save data** (ch14): chunk `.bin` files (wincode) plus `world.bin` (and `world.toml` since ch17) in the save directory; settings TOML in `savedata/settings`.
- **Save directory** (`save_dir.rs`, ch14): where the world is loaded from and saved to; the optional command-line argument, or else the default of `SavePlugin` (`savedata/world`), which is wiped for a fresh world each run. `scripts/run-chapter.sh` uses `savedata/chapterNN`.
- **SavePlugin** (`save/plugin.rs`, ch14): the first plugin; sets the save directory and saves the world on exit.
- **WorldGenPlugin** (`world_gen.rs`, ch16): loads `Structures` and (ch17) `WorldConfig`; must come after `SavePlugin`.
- **GameState** (`game_state.rs`, ch02): what the game as a whole is doing: `Playing`, `Paused`, and since ch13 `WorldGeneration`, the wait for the chunks around the spawn point.
- **Spawn point** (`player/player_entity.rs`, ch13): where the player starts: the saved position (ch14), or else above the terrain. The world loads around it before the player exists.
- **Run conditions** (`run_conditions.rs`): `is_focused` (ch01, the cursor is captured) and `game_view_captured` (ch12, and the game view is the active tab; ch20, and the inventory is closed).

## Tutorial machinery

- **Chapter file** (`src/chapterNN.rs`): the crate root of chapter NN; only config, plugin wiring and the `voxel` module (chapters up to 16 also hold some terrain code).
- **Active chapter**: the chapter whose file is the `main` bin path in `Cargo.toml` (`scripts/chapter.sh N` switches it).
- **Chapter gates** (`build.rs`): `sinceNN`, `untilNN`, `onlyNN` cfg flags. See `notes/design/chapter-gates.md`.
- **Expanded source** (`scripts/chapter-diff.sh`): a chapter's code with all gates resolved, in `target/chapter-src/NN`.
