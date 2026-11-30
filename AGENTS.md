# mcrs

A Minecraft library, server and client in Rust on Bevy ECS. The server and the client are two
consumers of crates that a proxy, a bot, a minigame server, a world map or a model viewer must
be able to take on their own. Assume every subsystem you touch is read by both processes, by
code outside this repository, and by systems that do not exist yet.

Documentation is indexed in `docs/README.md`. Read the document of the area you change before
designing; `docs/crates.md` maps every crate.

## Architecture

Crates form seven layers: wire, network, game data and rules, engine, vanilla, rendering,
applications. Each depends only on the layers below it; logic lives in crates without Bevy and
Bevy crates schedule it. Full rules, including how data crosses between worlds and the
ownership rules, are in `docs/architecture.md`. The ones that are easy to break:

- Library code never panics: no `unwrap`, `expect`, `panic!`, `unreachable!`, `todo!` or
  unchecked indexing outside tests (clippy denies them). Input a caller can get wrong returns
  `Option` or `Result`.
- No `Arc`, `Rc`, locks, interior mutability, `dyn` or `Any` in new library code of layers
  1–4. One owner lends the data; a heterogeneous set is a generic or an enum.
- Each boundary has one mechanism: `DimInput`/`DimOutput` between the main app and a dimension
  sub-app, an extract system into the render world, a task polled with `check_ready` for
  background work. Do not add another.
- What the server does with a player, a chunk, a command or a packet goes through a public
  message or plugin point a user can replace or cancel. Configuration comes through the
  plugin, never from environment variables or files in the working directory.

## The game as a reference

The game is the authority on data and behaviour, never on code shape. Read its code to learn
what it does and take its JSON layouts, defaults, constants, semantics and ordering. Do not
port it: rethink each piece for this architecture. A manager object with a mutable map and an
`init()`, a sampler poked from outside, or an `update_*`/`invalidate_*`/`apply_to_*` method
that pushes values into somebody else's state means the game's object graph leaked in; Bevy
answers those with a resource, a system and change detection.

Compatibility target is Java Edition: its behaviour, data and protocol. Bedrock Edition is a
source of architecture ideas, since it is itself built on an ECS with data-driven entity
components; take its public material (pack documentation, `bedrock-samples`, Molang), not its
behaviour where it differs from Java. Bedrock clients are a planned optional protocol
(`mcrs_raknet`, `mcrs_minecraft_bedrock_*`), not wired in yet.

Behaviour worth pinning down goes in `docs/spec/` (format and index in `docs/spec/README.md`).

- Target version: `assets/minecraft/version.json`, read through `mcrs_minecraft_core::VERSION`.
  No backward compatibility, no datafixer.
- The data pack and resource pack come from the pinned client jar. Generated reports and
  definitions are written by `cargo run -p mcrs_minecraft_update`, never by hand.
- If it ships as JSON, read it from the asset, and derive sets from registries instead of
  hand-written lists. A shape is a `Serialize`/`Deserialize` type validated at load, never a
  function over `serde_json::Value`.

## ECS

Classify every value before storing it: authoritative truth, derived state, materialized
derived state, or temporal fact. Store the truth, derive the rest, and give each
materialization one owner. `docs/ecs.md` has the method and the recurring defects;
`docs/bevy.md` has the 0.20 API traps (Bevy's source in `~/.cargo/registry` beats memory).

- A system is one transformation over every entity with its components, never "tick this
  entity". A block is not an entity: block properties are dense tables by numeric id, tags are
  bitsets, and a tick loop does no `HashMap`, string or `dyn` lookup.
- Work is proportional to change, not to population. `Changed<T>` still visits every
  candidate, so sparse changes take an explicit work queue. Idle systems are gated by run
  conditions.
- No system takes `&mut World` except at seams (extraction, a queued command, driving a
  sub-app, a test fixture). No structural change on a hot path: state that flips often is a
  value, not a marker.
- No allocation in a steady-state tick, and the tick never waits: disk, generation and
  decompression run on the task pool and the tick collects what is ready.
- A fact both server and client hold is one component in the shared crate; a client crate adds
  only prediction, last-sent and interface state.
- A simulation partition is a shard, never a thread or a "region".

An exception to these rules needs a measurement, stated in the commit message.

## Code

- Small crates, one abstraction each, files flat in `src/`; `lib.rs` holds only `mod` lines and
  re-exports. More style in `docs/rust-style.md`.
- No comments outside `examples/` except `// SAFETY:`. `cargo run -p xtask -- commit` rejects
  them; `cargo run -p xtask -- strip-comments` removes them.
- Before writing a helper, value type or fixture, search `docs/crates.md` and the workspace and
  use the existing one; if its canonical crate lacks it, add it there.
- One way to do one thing: a migration ends with the old path deleted.
- Do the change you were asked for; no renames or cleanup outside it.
- Commit messages are plain Conventional Commits.

## Testing

Do not write tests by default. `docs/testing.md` has the profiles and conventions.

- `cargo nextest run -p <crate>` for the crates you touched; never `cargo test`.
  `cargo nextest run --workspace` once before a push.
- A test must be able to fail because of our code: no test that restates a constant or a
  derive, exercises std, Bevy or serde, re-implements the formula under test, or repeats
  another test. The system under test is the production system.
- Cases that differ only in data are one test over a table. Sweeps live in `mod exhaustive`
  (skipped by the default profile, run by `--profile full`) and keep a small default case.
- Never delete or weaken a test to go green. Report results with the actual output.
