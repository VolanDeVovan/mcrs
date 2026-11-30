# Glossary

Terms that the code, the specifications and the notes of mcrs use. Some scaling terms (shard, cell,
tile) come from designs in `docs/cells.md`, `docs/replication.md` and
`docs/minecraft-bevy-sharding-architecture.md`; parts of those designs are not built yet.

## Rust and Bevy

| Term | Meaning |
|---|---|
| ECS | Entity component system. In Bevy an entity is an id, a component is data on that id, and a system is a function over every entity that has the components it names. |
| Plugin, plugin group | A plugin adds systems, resources and messages to an app. The server is the plugin group `MinecraftServerPlugins` (`mcrs_minecraft_server`); `disable::<T>()` leaves a member out. See `docs/extension-points.md`. |
| Main app, dimension world | The server has one main `App`. Each dimension (each cell of a dimension) is a `SubApp` with its own `World`. A plugin reaches a dimension world through `add_dimension_plugin`. |
| Crate naming | A crate specific to the game is `mcrs_minecraft_<name>`; a crate for a proven generic concept is `mcrs_<name>`. |
| Layer 1 to 7 | Wire, network, game data and rules, engine, vanilla, rendering, applications. A layer depends only on the layers below it (`docs/architecture.md`, section "Layers"). |
| Kernel | Pure Rust logic of one domain (blocks, physics, AI, light) without Bevy or tokio. The host gives it a view of the world through small traits; a step is a function call that reads state and the view and writes into buffers the caller owns. |
| Driver | Code that owns the shards of a domain, steps them and delivers their messages in a stable order. In the engine a driver is a Bevy plugin (layer 4). |

## World and scaling

| Term | Meaning |
|---|---|
| Domain | One area of simulation: block updates, redstone, fluids, entities. |
| Shard | A logical unit of causality and ownership inside a domain. Not a thread and not a square of space. |
| Cell | Owns a 3D box of hot space and is the unit of placement. Only the owner writes the columns of its box. It also holds a halo: the columns of other cells within the halo width (2 columns) of its boxes, which it never writes. One cell holds many shards. `mcrs_engine_cell`. |
| Cell tree | An octree over the chunk keys of one world; its leaves are cells. |
| World (engine) | One 3D space with its own cell tree. A dimension is one world. |
| Hot space, cold space | Hot space ticks; a ticket keeps it hot. Cold space is data in the data layer with no owner. |
| Ticket | A request to keep an area hot: a player's simulation zone, the spawn, a chunk loader, an ender pearl. |
| Data layer, store | The versioned chunks of cold space and their storage on disk (`mcrs_engine_store`). |
| Link, placement | A link connects two parts with messages only (`mcrs_engine_link`). `Placement` says where the far end runs: `Inline` or `Thread`. |
| Muxer, edge | The muxer is the client gateway: it holds the connections, decides what each client receives and encodes bytes once per set of subscribers (`mcrs_engine_muxer`). An edge is one muxer process. |
| Coordinator | Owns global state and the cell tree. |
| Stage, ladder | A stage raises chunk data one level off the tick (generation, light). The ladder is the chain of levels a chunk climbs: requested, generated, lit, active. |
| Tile | A square of columns; the unit of entity interest and entity work. One cell owns each tile. |
| Tile delta, tile stream | The entity events of one tile in one tick; a snapshot followed by deltas in tick order. |
| Tier | A rate of updates for a subject (tiers 0 to 3). Near players use a fast tier, far ones a slow tier. Mobs use the tracking range of their type. |
| Cap, budget | The cap limits the players one client sees; the budget limits bytes per second spent on players. Mobs count toward neither. |
| Subject, viewer | An entity that is seen; a client that sees it (`docs/replication.md`). |
| Section, column | 16x16x16 blocks; a vertical stack of sections that owns the heightmaps. Prefer these words to a bare "chunk". |
| Row | One record in a consumer table, such as a body-grid row (`mcrs_minecraft_physics`) or a player-table row (`mcrs_minecraft_engine_brain`). A row is a projection and never owns an entity's state. |

## Entities and simulation

| Term | Meaning |
|---|---|
| `EntityUuid`, `WriterKey` | `EntityUuid` is the stable key that orders entities. `WriterKey` names a source of writes: a command, an entity or a block. Damage requests sort by target UUID, writer, tick and sequence. Both live in `mcrs_minecraft_entity_key`. |
| Player ids | `GameProfile::id` survives reconnects. `PlayerSession` (held in the `Owner` component) names one connection and survives a dimension change. A Bevy `Entity` is local to one world; the host also has a separate anchor entity per player. The wire entity id is odd for players (from the session) and even for other entities (from ranges per dimension). |
| `Vitals`, `Defence` | The shared health state of players and mobs; the inputs that reduce or reject a hit. `mcrs_minecraft_damage`. See `docs/damage.md`. |
| Brain, goals, wait | The mob AI stage. Its kernel wakes only the mobs that a timer or a fact names; goals are picked per tile; waits replace checks every tick. |
| Volume | One API over blocks, heights, biomes, light and block entities (`mcrs_minecraft_volume`). A read of a section that is outside, not loaded or held by another writer returns `Unavailable`; nothing loads on access. |
| Collision table | Block shapes and flags for the physics kernel (`mcrs_minecraft_physics`). |

## Parity and tests

| Term | Meaning |
|---|---|
| Exact parity | Observable behaviour matches the game closely: protocol, saves, player movement, generation. |
| Semantic parity | Meaning and result match; order inside a tick can differ: redstone, fluids, block updates. |
| Intentional deviation | A recorded, deliberate difference from the game (`docs/spec/README.md`). |
| Quirk | An accident of the game kept on purpose because the vanilla client, a data pack or a save depends on it. |
| Rule id | The id of one rule in a specification, such as `CMD-TP-013`. Tests name it. |
| Provenance label | States the origin of a rule, such as `source_suggested` (`docs/spec/README.md`). |
| Oracle dump | Output of a vanilla run taken with `tools/vanilla-oracle`; tests compare to it element by element. |
| Fixture, capture, recapture | A reference file for tests; taking it; taking it again after a version change (`cargo run -p mcrs_minecraft_update -- recapture`). `MCRS_BLESS=1` rewrites some generated expected files. |
| Corpus | The game data version that the fixtures are tied to (`tools/captures.json`). Also the Molang test corpus. |

## Game data and rendering

| Term | Meaning |
|---|---|
| Snapshot | A test version of the game. mcrs follows one snapshot at a time; the pin is `assets/minecraft/version.json`. |
| DataVersion | The data format version of a save. A mismatch is an error; there are no data fixers. |
| Registry, data pack | Registries (blocks, biomes, dimensions and others) load from a data pack. |
| Resource location, key | A name such as `minecraft:stone`. It lives at the edges (data pack, wire, commands); code inside uses numeric ids. |
| Molang | The expression language of Bedrock entity definitions. `mcrs_molang` compiles it; `mcrs_molang_wgsl` lowers it to WGSL. |
| Impostor | A far mob drawn as one quad from a baked set of views (`mcrs_minecraft_entity_render`). |
| Arena | One large GPU buffer of terrain data: quads, model vertices, faces, groups or sections. See `docs/terrain-render.md`. |
| Group | A run of terrain quads that the GPU cull tests and draws as one unit. |
| Full path, minimal path | `RenderPath` of `mcrs_minecraft_render`: the full path uses compute, indirect draws and storage buffers; the minimal path (WebGL2) reads the same data from textures and does not cull. |
| Depth pyramid | A mip chain of depth (`hiz.rs`) for two-pass occlusion culling. |
| `MCRS_HOT` | A client knob of the `dev` feature that keeps one CPU core spinning, for measurements. Unrelated to hot space. |
