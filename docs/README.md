# docs/

Technical documents of mcrs. Read the one for the area you change; `crates.md` maps every
crate, `spec/` states game behaviour rule by rule.

## Start here

| File | About |
|---|---|
| `status.md` | what works and what is missing, per area |
| `architecture.md` | layers, the tick, how data crosses between worlds, ownership rules |
| `crates.md` | every crate with its description (`cargo run -p xtask -- crate-map` regenerates it) |
| `glossary.md` | terms used across the code and the docs |
| `extension-points.md` | every message and plugin point a server user can replace or cancel |

## Writing code

| File | About |
|---|---|
| `ecs.md` | classifying state (truth, derived, materialized, temporal fact) and recurring ECS defects |
| `bevy.md` | where to look up the Bevy API and the 0.20 traps |
| `rust-style.md` | style that clippy and `xtask` do not check; where shared helpers live |
| `ecs-lint.md` | `mcrs_lint`, the rustc driver that checks the ECS rules |
| `testing.md` | test profiles, tiers, fixtures, parity tests, the xtask checks |
| `env-vars.md` | environment variables of the server, client, tests, benches and build |

## Engine and server

| File | About |
|---|---|
| `minecraft-bevy-sharding-architecture.md` | principles of the server: compatibility levels, sharding, ticks, determinism |
| `cells.md` | cells, the Muxer and the data layer |
| `replication.md` | sending entities of a world to clients at scale |
| `command-dimensions.md` | commands that run across dimensions |
| `registry-graph.md` | which registries a value refers to |

## Simulation and players

| File | About |
|---|---|
| `physics-architecture.md` | per-tick entity simulation, the block domain, movement checks |
| `damage.md` | health, the hit pipeline, death and respawn |
| `lag-compensation.md` | lag compensation and reach checks |
| `pose.md` | pose and eye height |
| `swing.md` | arm swing replication |
| `inventory.md` | inventories and containers on the server and the client |
| `items.md` | the item stack model: stack, template, view and their crates |

## World generation

`worldgen.md` first; the others detail one stage each.

| File | About |
|---|---|
| `worldgen.md` | invariants, fields and the pipeline |
| `aquifer.md` | the fluid level field |
| `surface.md` | surface material rules and carving |
| `heightmap.md` | heightmaps and the seam with light |
| `scattering.md` | the footprint scheduler and the feature pipeline |
| `structures.md` | structure placement, layout, materialisation and search |

## Rendering and Molang

| File | About |
|---|---|
| `terrain-render.md` | terrain buffers, passes, GPU culling and the WebGL2 path |
| `entity-render.md` | GPU entity rendering |
| `entity-render-budget.md` | the workload model of the entity renderer |
| `player-render.md` | player rendering: crates, inputs and seams |
| `molang.md` | the Molang compiler and runtime |
| `molang-corpus.md` | extracting Molang expressions from the Bedrock packs |
