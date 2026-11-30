# mcrs

**Minecraft Java Edition in Rust: a set of crates, a server and a client, built on [Bevy](https://bevyengine.org) ECS.**

[![License: MIT OR Apache-2.0](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue.svg)](#license)
[![Minecraft 26.4-snapshot-7](https://img.shields.io/badge/minecraft-26.4--snapshot--7-62b47a.svg)](assets/minecraft/version.json)
[![Bevy 0.20](https://img.shields.io/badge/bevy-0.20-232326.svg)](https://bevyengine.org)

mcrs is a server and a client for the latest Minecraft snapshot, and the crates
both of them are made of. Those crates are meant to be taken on their own: a
proxy, a bot, a minigame server, a world map or a structure viewer should take
only the layers it needs and pay for nothing above them.

> **Status: early development.** The world generator, the renderer and the
> protocol are well along; the public library API is not stable yet. See
> [Status](#status).

## Documentation

Everything is in [`docs/`](docs/README.md):

- What works today: [status](docs/status.md).
- How the code is organised: [architecture](docs/architecture.md) and [crate map](docs/crates.md).
- Hooking into the server: [extension points](docs/extension-points.md).
- Game behaviour, rule by rule: [specifications](docs/spec/README.md).

## Why mcrs

A new Minecraft server in Rust is announced about twice a year; there is a
[counter](https://dayssincelastrustmcserver.com/) for it, and a
[tracker](https://areweminecraftyet.com/) that still answers "not yet" for all
of them. Most follow the same recipe: take the Java server's classes, rewrite
them as Rust structs behind `Arc<Mutex<…>>`, keep the single game-tick thread,
and put async tasks around it. That is Java's object graph with a borrow
checker. It inherits the design that makes the vanilla server slow, and adds
locks and deadlocks of its own.

A new language does not fix that, and neither does a prompt that says
"rewrite Minecraft in Rust, make no mistakes". The hard part is deciding how
the game should be built once the Java is gone, and that is most of the work in
this repository. mcrs starts with the engine.

- **The ECS is the engine.** World state is components and resources; behaviour
  is systems, each one transformation over every entity that has the data it
  names. Bevy's scheduler runs systems in parallel when their data access does
  not overlap, and a system can split its entities across threads. Nobody
  writes a lock for that. The goal is mcrs code with no `Arc`, no `Mutex` and no
  trait object on the hot path; this is work in progress.
- **Parallel by what the work touches.** Java server forks move one job at a
  time off the main thread and sell it as a feature: async pathfinding, async
  entity tracking, parallel world ticking, sometimes as a paid jar. Folia goes
  further and cuts the world into regions, but a crowded spot still ends up on
  one thread. mcrs looks at what each piece of work reads and writes. A mob
  farm and the redstone that drives it sit in the same chunks, yet mob AI and
  redstone run in parallel, and so do two farms at opposite ends of a base.
  Work that really interacts stays together and runs in order, and the result
  is the same on any number of threads.
- **Work is proportional to change.** A resting entity and an untouched section
  cost nothing.
- **Vanilla is the reference.** Game behaviour worth pinning down is written in
  [`docs/spec/`](docs/spec).
  Vanilla is the authority on data and observable behaviour; the shape of the
  code is ours.
- **Parity is declared and tested.** Every subsystem is `exact` (protocol,
  saves, player movement, world generation), `semantic` (redstone, fluids,
  block updates) or an intentional deviation that is written down. Exact parts
  are compared with output of the game; world generation already matches in
  parity tests.
- **A toolkit, not a monolith.** Most Minecraft crates do one job: read NBT,
  open region files, parse a schematic, draw a map. There are many NBT crates
  alone, each with its own types, and gluing two of them together means
  converting between those types. mcrs crates can be taken one at a time in the
  same way, and they share their types: a block state read from a save is the
  same value the renderer meshes and the world generator places. Nothing
  below the engine needs Bevy, and only the network layer needs tokio.
- **Data-driven at run time.** Registries, biomes, dimensions, world
  generation and environment attributes are read from the vanilla data pack. A
  data pack that adds a biome or a dimension is picked up without a rebuild.
  Serde types read the data pack JSON, write the NBT of a save and cross the
  network, the way vanilla's `Codec` does.
- **Tracks the newest snapshot.** One version at a time, currently
  `26.4-snapshot-7`. Data and reports are regenerated from the game jar by a
  single command, so moving to the next snapshot is mostly a data update.

## Layers

See [docs/architecture.md](docs/architecture.md#layers).

Crates live under [`crates/`](crates): `mcrs_minecraft_*` for game-specific ones, `mcrs_*` for
generic ones. [docs/crates.md](docs/crates.md) maps them all.

## Status

What works and what is missing, per area, with the tests that show it and the
open issues: [docs/status.md](docs/status.md).

## Quick start

mcrs builds with a nightly Rust toolchain, which [`rust-toolchain.toml`](rust-toolchain.toml)
selects for you.

Run a server on a new world, or on an existing Java Edition save:

```bash
cargo run --release
cargo run --release -- "<path to a world folder>"
```

Run the client, which starts its own server for the world you give it:

```bash
cargo run --release -p mcrs_minecraft_client -- "<path to a world folder>"
```

The client reads textures and models from the official game jar; the
repository ships no Mojang art. A vanilla client of the same snapshot can also
join the server in offline mode.

Look at block models without a world:

```bash
cargo run --release -p mcrs_minecraft_client --example block_viewer --features pbr
```

## Use as a library

The crates are not on crates.io. Take them as a git dependency, with one pinned
commit for every mcrs crate in your tree:

```toml
[dependencies]
mcrs_minecraft_protocol = { git = "https://github.com/VolanDeVovan/mcrs", rev = "<commit>", default-features = false }
```

- Pin a `rev`, never `branch = "main"`: `main` moves to the next snapshot and
  the crates change shape with it. The API is not stable.
- Use a nightly toolchain, ideally the date in
  [`rust-toolchain.toml`](rust-toolchain.toml); that pin does not follow a git
  dependency. Stable Rust is not checked.
- Layers 1 to 3 build without Bevy with default features off (the list is
  `NO_BEVY_PACKAGES` in [`xtask/src/checks.rs`](xtask/src/checks.rs));
  `mcrs_minecraft_assets` still needs Bevy. Check what you pulled in with
  `cargo tree -e normal --prefix none | grep -i -E "bevy|tokio"`.

What blocks publishing to crates.io:

- Crates embed files outside their own folder: `mcrs_minecraft_core` reads
  `assets/minecraft/version.json` and the `bevy` feature of
  `mcrs_minecraft_network` embeds `assets/mcrs/server-icon.png`. A git
  dependency works because Cargo checks out the whole repository.
- Several public protocol and network APIs return `anyhow` errors instead of
  typed ones.
- The programs in [`examples/`](examples) are workspace members with
  `workspace = true` dependencies, so they build only inside this workspace.

## Development

```bash
cargo nextest run -p <crate>        # one crate
cargo nextest run --workspace       # everything, before a commit
cargo nextest run --profile full    # plus the exhaustive sweeps
```

Profiles, test tiers and fixture conventions: [docs/testing.md](docs/testing.md).

Updating to a new snapshot is one command; the procedure is in
[`tools/mcrs_minecraft_update/README.md`](tools/mcrs_minecraft_update/README.md).

## License

Licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or
[MIT license](LICENSE-MIT) at your option. Code adapted from
[valence](https://github.com/valence-rs/valence) keeps its own
[MIT notice](LICENSE-VALENCE-MIT).

mcrs is not affiliated with Mojang or Microsoft. Minecraft is a trademark of
Mojang Synergies AB.
