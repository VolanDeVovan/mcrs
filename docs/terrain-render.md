# Terrain rendering

How `mcrs_minecraft_render` draws terrain: the GPU buffers, the pass order, the GPU cull, the
WebGL2 path and two-pass occlusion. Mobs are in `docs/entity-render.md`; this note covers them only
where they join the frame.

## Crates

- `mcrs_minecraft_render`: terrain, sky, clouds, deferred lighting, world text and name tags.
  Layer 6; it depends on neither the network, the client nor the server.
- `mcrs_minecraft_mesh`: meshing of sections into packed quads, model vertices, faces and groups.
- `mcrs_minecraft_entity_render`: mobs, in the `WorldPass::Entities` stage of the same frame.
- `mcrs_minecraft_light_render`: the colour light volume, propagated in `WorldPass::Upload`.
- `mcrs_minecraft_client`: streams columns, meshes them off the tick, hands the results to the
  renderer and runs the CPU cave cull (`ClientTerrainPlugin`, `cave.rs`).

`TerrainPlugin { budget, uploads }` is the entry point. `Budget` holds the capacities (quads,
models, faces, groups, sections, upload bytes, tint size). Meshes reach the render world through
`Uploads`, a queue that the client fills and `upload_frame` drains.

## GPU buffers

Geometry lives in a few large buffers, the arenas (`arenas.rs`):

| Arena | Holds |
|---|---|
| quads | packed greedy quads |
| vertices | vertices of model (non-cube) blocks |
| faces | faces of model blocks |
| groups | the group table: one record per group of quads, the unit of culling and drawing |
| sections | per-section descriptors |

An allocator packs data toward offset 0. The quad, vertex, face and group arenas start at 16 MiB
(or their limit) and grow in 16 MiB steps with a quarter of headroom, up to their budget; growing
copies the old contents and rebinds. The section arena has a fixed size. The client takes the quad, model and face budgets from `MCRS_ARENA=quads,models,faces` in
megabytes, and the upload budget from `MCRS_UPLOAD`.

## Render path

`RenderPath::of(device, adapter)` picks one path when the plugin finishes:

- **Full**: the adapter has compute shaders, indirect execution and vertex storage, compute
  workgroups are non-zero, and a shader stage binds at least 8 storage buffers. Arenas are storage
  buffers; a compute cull writes indirect draw arguments.
- **Minimal** (WebGL2 and weaker devices): the same shaders with the `MINIMAL` define. Arenas
  become 2D array textures of words and the group table a vertex buffer. There is no cull and no
  occlusion pass; every resident group is drawn. Mobs are not drawn on this path; world text and
  name tags are.

Mobs draw only on the full path and only when their passes fit the device limits. Each pass binds
at most 8 storage buffers, the WebGPU browser limit, so a browser on WebGPU draws mobs.

## Pass order

The frame runs in the `Core3d` schedule as the chained system sets of `WorldPass`, inside
`Core3dSystems::MainPass`, before Bevy's transparent pass. Bevy's own opaque pass is removed.

| Set | Systems | Path |
|---|---|---|
| `Upload` | `upload_frame`: apply mesh uploads, fit the depth pyramid to the view; light volume propagation | both |
| `Cull` | `cull_frame`: compute cull of sections, groups and quads against the view, the cave bits and last frame's depth pyramid | full |
| `Opaque` | `draw_gbuffer`: sky into the world image (and the cloud image when `ImprovedTransparency` is on), then opaque terrain into the gbuffer | both |
| `Occlusion` | `build_occlusion`: rebuild the pyramid from this frame's depth, re-test the candidates | full |
| `OpaqueSecond` | `draw_gbuffer_second`: draw the candidates that passed, then rebuild the pyramid for the next frame | full |
| `Entities` | mob passes (`mcrs_minecraft_entity_render`) | full |
| `Lighting` | `draw_lighting`: one deferred lighting pass over the gbuffer | both |
| `Overlay` | world text, name tags | both |
| `Forward` | `draw_forward_deferred`: clouds and translucent terrain of both draw sets; then `present` writes the world image to the view target | both |

The gbuffer formats are `GBUFFER_FORMATS`; shaders read them through `gbuffer_encode`. Depth uses
reversed Z (`DEPTH_COMPARE = GreaterEqual`, `Depth32Float`).

## GPU cull

The cull (`cull.rs`) is a chain of compute dispatches: sections, groups, quads, then count, scan and
scatter that compact the visible quads into draw arguments (`DrawArgRow::FirstPassDraws`). Sections
are tested against the render distance, the cave visibility bits and the view frustum; groups
against the frustum and the direction of their face; groups and quads also against the depth
pyramid. Per-quad culling (`QuadCull`) can be toggled with F8.

The cave cull is separate and runs on the CPU: the client walks the open faces between sections
from the camera on the async task pool and writes one bit per section slot, which the GPU cull reads
(`Terrain::write_cave_visibility`). `MCRS_CAVE=0` turns it off; C toggles it at run time.

## Two-pass occlusion

The depth pyramid (`hiz.rs`) is a mip chain of depth, built by a compute pass that reduces the depth
buffer and then each level to the farthest depth of its footprint (the minimum, with reversed Z).

1. `Cull` tests groups against the pyramid of the previous frame. A group that only this test hides
   is not drawn but kept as a candidate.
2. `Opaque` draws the visible groups.
3. `Occlusion` rebuilds the pyramid from the depth just drawn and re-tests the candidates
   (`groups_second`, `quads_second`).
4. `OpaqueSecond` draws the candidates that pass in a second draw set
   (`DrawArgRow::SecondPassDraws`), then rebuilds the pyramid for the next frame.

A group that comes into view behind a moving occluder is drawn in the same frame, not one frame
late. The forward pass draws translucent terrain from both draw sets. Occlusion runs only on the
full path and only when the first pass has visible entries. `Occlusion(false)`, `MCRS_OCCLUSION=0`
or the O key turns it off.

## Debug

`DebugViews` and `SelectedView` select a debug view (F10 steps forward, Shift+F10 back), such as
wireframe, albedo, normals, depth, block grid, lighting term or forward translucents. `DrawMask` masks draw kinds (`MCRS_DRAWS` under the `dev`
feature). `FrameCounts` and `PassTimestamps` report draws and pass times.
