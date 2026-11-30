# Testing

The runner is [cargo-nextest](https://nexte.st); `.config/nextest.toml` pins its
minimum version and holds the profiles.

```bash
cargo nextest run -p <crate>                 # one crate
cargo nextest run --workspace                # everything in the default tier
cargo nextest run --workspace --profile full # plus exhaustive:: and online::
```

Do not use `cargo test`: it ignores `.config/nextest.toml`, and most crates set
`doctest = false`.

Every profile first runs the setup script `fetch-client-jar`
(`cargo run -p mcrs_minecraft_client_jar --example fetch`), which installs the
client jar of the targeted version and unpacks its data pack into the cache.
The first run needs network access to Mojang.

## Layout

- One integration-test binary per crate: `tests/it/main.rs` plus one module per
  topic. A test that needs other features or another harness may have its own
  `[[test]]` target (for example `scene_frames` of `mcrs_minecraft_client`,
  which needs the feature `scene`).
- Expensive fixtures (a loaded registry, a baked pack, a parsed fixture file)
  are built once and shared through a `std::sync::LazyLock`.
- Cases that differ only in data are one test over a table.

## Tiers

A tier is a module prefix in the test path. Profiles select tests by it.

| Prefix | Meaning |
|---|---|
| `exhaustive::` | Sweeps over large inputs. Keep a small case of each sweep in the default tier. |
| `gpu::` | Needs a GPU. |
| `online::` | Needs network access beyond the setup script. |
| `vanilla_server::` | Needs a running vanilla server. |

| Profile | Selects | Timeouts |
|---|---|---|
| `default` | all except the four prefixes | 15 s slow period, killed after 4; whole run 5 min |
| `ci` | as `default`, no fail-fast | as `default` per test |
| `ci-hosted` | as `default`, no fail-fast | 60 s period, killed after 5; whole run 30 min |
| `full` | all except `gpu::` and `vanilla_server::` | 60 s period, killed after 5 |
| `gpu` | only `gpu::` | 60 s period, killed after 5 |
| `vanilla-server` | only `vanilla_server::`; run it through `tools/vanilla-server/run.sh` | 60 s period, killed after 5 |

## Blessed files

Some tests compare a generated file with a checked-in copy. When the copy is
stale the test fails and says how to rewrite it:

```bash
MCRS_BLESS=1 cargo nextest run -p <crate>
```

The tests that honour it: `crates/mcrs_minecraft_mesh/src/pack.rs`,
`crates/mcrs_minecraft_render/src/shader_layout_emit.rs` (both need exactly
`1`), and `tests/it/mob_assets.rs` of `mcrs_minecraft_entity_model` and
`mcrs_minecraft_entity_animation` (any value). Read the diff before you commit
it; a diff you cannot explain means the change is wrong.

## Parity tests

A parity test claims to match the game, so its expected values come from a file
the game produced.

- The file is named `parity.rs` or `*_parity.rs`.
- It loads its expected values through `mcrs_minecraft_fixtures`.
- The test name carries the id of the specification rule it checks.

The `parity` check of xtask (`scripts/hooks/run-checks commit`) enforces this:
in a parity file, a test that loads no fixture or asserts against a literal is
an error. Outside parity files, a test that claims vanilla behaviour, compares
against a literal and loads no fixture gets a warning.

Fixtures:

- `tools/fixtures.json` is the one table of fixture name, the Gradle task of
  `tools/vanilla-oracle` that makes it, and its output folders.
- `tools/captures.json` records the game version each fixture was captured
  at. Loading a fixture that is not recorded, or that was captured at another
  version than `assets/minecraft/version.json`, fails with the command that
  fixes it:

  ```bash
  cargo run -p mcrs_minecraft_update -- recapture <fixture name | --all>
  ```

## Checks

`scripts/hooks/run-checks <trigger>` builds `xtask` and runs the checks of a
trigger; with no argument it lists the triggers. Run it by hand, or install it as a git
hook (for example `push` as `pre-push`).

| Trigger | Runs |
|---|---|
| `edit` | `fmt` of changed files |
| `commit` | `comments`, `parity`, `fmt` |
| `push` | `comments`, `parity`, `fmt`, `ecs-lint` |
| `lint` | `comments`, `parity`, `fmt`, `keys`, `crate-map`, `ecs-lint` |
| `clippy` | `clippy` |
| `test` | tests of the crates changed since the base ref and their dependents (profile `ci`) |
| `portability` | builds without Bevy, for wasm32 and without std (`no-bevy`, `layers`, `example-dependencies`, `wasm32`, `no-std`) |
| `full` | the whole workspace with the `full` profile |
| `gpu` | the `gpu` profile over every crate that depends on wgpu |

`cargo run -p xtask -- strip-comments` removes comments that the `comments`
check rejects.

With `CI` set, the `test` trigger excludes every crate that depends on wgpu and every crate
that depends on those, so client and renderer tests run only through the `gpu` trigger or
`cargo nextest run -p <crate>`.
