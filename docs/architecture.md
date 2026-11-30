# Architecture rules

The layers of the workspace, how data crosses between worlds, and the ownership rules of
library code. `AGENTS.md` holds the short form; this is the full one.

## Layers

Each layer depends only on the layers below it. A user takes any prefix and pays for nothing
above it.

1. **Wire**: ids and positions, NBT, text, keys; codec traits and primitive codecs; framing,
   compression, encryption; the packets whose fields are not game data (handshake, status,
   login, configuration). No Bevy, no tokio, no files on disk.
2. **Network**: the connection state machine, login on both sides, Mojang authentication,
   proxy forwarding, raw frame passthrough, and the edge core: frames encoded once,
   subscriptions, per-connection encryption. tokio, no Bevy.
3. **Game data and rules**: registries baked from the data pack; blocks, items, entities and
   the other value types with their dense tables and the packets that carry them; section
   storage, volumes and Anvil I/O. Beside them, rules crates: kernels and pure models without
   Bevy (block simulation, light propagation, movement, collision, inventory transactions,
   world generation). Rules depend on data, never the reverse. Usable without the engine.
4. **Engine**: Bevy plugins for worlds, dimensions, chunk sources, players, events and
   commands, and the generic drivers of the kernels. No vanilla behaviour by default.
5. **Vanilla**: behaviour crates without Bevy (what a block, an item or a mob does) and the
   removable plugins that wire that behaviour, gameplay, world generation and lighting into
   the engine.
6. **Rendering**: meshing and pipelines over layer 3 data. Depends on neither the network, the
   client nor the server.
7. **Applications**: the server binary, the client, the examples.

- Logic lives in crates without Bevy; Bevy crates schedule it. A `bevy` feature on a crate
  below layer 4 adds derives, at most one resource and one message, is off by default and adds
  no system. tokio is likewise a feature below layer 2.
- Headless is first-class. The client is network, world state and input; rendering is a plugin
  it adds. A bot is the client with rendering off.
- What the server does with a player, a chunk, a command or a packet goes through a public
  message or plugin point a user can replace or cancel (`docs/extension-points.md`).
  Configuration comes through the plugin, never from environment variables or files in the
  working directory.
- A `pub` item in layers 1–4 is a commitment to users. Keep the rest `pub(crate)`, and give
  errors that cross a public boundary a type a caller can match on.
- A crate specific to the game is named `mcrs_minecraft_*`; `mcrs_*` is for a concept that is
  proven generic.

`xtask` checks the layers and the Bevy-free crates.

## The tick

The tick runs in phases with few sync points: ingest packets; simulate in parallel, each entity
writing only itself and emitting messages; resolve cross-entity effects and world writes
serially in sorted order; project derived state; encode packets in parallel per connection.
Global mutable state has one writer in the main app and reaches dimension sub-apps as a
read-only snapshot. The empty tick has a budget: systems are gated by run conditions.

## Crossing a boundary

Each boundary has one mechanism. Do not add another.

- Main app to a dimension sub-app, and back: a field of `DimInput` and a field of `DimOutput`
  (`SubAppWorld<DimInput, DimOutput>`). Nothing else crosses.
- Main world to render world: a small `Copy` setting uses Bevy `ExtractResource`. A buffer
  moves in an extract system that takes `ResMut<MainWorld>`, as `extract_entities` does in
  `mcrs_minecraft_entity_render`.
- Background work to a world: a task that a system polls with `check_ready`, as
  `mcrs_minecraft_client_world` does for columns. A stage that runs inline or on a thread uses
  `Link` of `mcrs_engine_link`.
- No new `Arc<Mutex<..>>` queue between worlds. A real cross-thread seam, such as a GPU map
  callback or a thread of another runtime, stays behind one named type with
  `#[expect(..., reason = "...")]`.

## Ownership, locks, dispatch and allocation

New library code in layers 1–4 follows these from the first commit; existing code moves when it
is touched for another reason. Code written against Bevy's or tokio's own API is out of scope.

- No shared ownership: no `Arc` or `Rc`. Data has one owner, and the owner lends it. Data that
  crosses a world or a thread is moved, or copied when its version changes.
- No interior mutability or locks: no `Mutex`, `RwLock`, `RefCell`, `Cell`, `OnceCell` holding
  mutable state, or atomics used as shared state.
- No trait objects: no `dyn` and no `Any`. A heterogeneous set is a generic parameter or an
  enum. A stored callback is a `fn` pointer or an id the host resolves.
- A kernel reads the world through `&W`, where `W` is bound by the smallest traits it uses.
  One trait covers one aspect; only the methods that define it are required, every other method
  has a default body returning `None`, `false` or empty. The crate that owns the trait owns its
  one empty host. A closure passed for one call is `impl Fn`, never `&dyn`. `BodyView` and
  `NoBodies` in `mcrs_minecraft_physics` are the model.
- No allocation on a hot path. Scratch buffers belong to the caller; borrow the input. An error
  is data, rendered to text at the edge. A hot path that claims zero allocations has a test
  with a counting allocator.
- Memory: the size of a type carried by every section or every entity is pinned by an
  `assert!(size_of::<T>() <= N)` test, and parsed data pack JSON is dropped once the dense tables
  are built.
- A new library crate starts as `#![no_std]` with `alloc` unless a dependency forbids it, and
  its commit message says which one.

When a rule cannot be met, keep the use and state the reason in an `#[expect(..., reason =
"...")]` or in the commit message; do not work around it with an equivalent in disguise.
