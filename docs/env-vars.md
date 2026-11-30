# Environment variables

Every environment variable that the server binary, the client, the tests, the
benchmarks and the build read. Library code reads none: a plugin takes its
configuration through its fields, and only the binaries map variables to
fields.

## Server binary

`src/main.rs` calls `ServerSettings::read` of
`crates/mcrs_minecraft_server_settings/src/server_settings.rs` with the prefix
`MCRS_`.

- Unset: the default applies.
- A value that does not parse: a warning in the log, and the default applies.
  `MCRS_FORWARDING` and `MCRS_PROXY_UPSTREAMS` are strict: a value that does not
  parse stops the server, and so does `MCRS_FORWARDING` on with an empty
  `MCRS_FORWARDING_SECRET`.
- On/off values: `on`, `1`, `true`, `yes` and `off`, `0`, `false`, `no`, in any
  case.
- Whitespace around a value is trimmed, except for `MCRS_FORWARDING_SECRET`.

| Variable | Default | Meaning |
|---|---|---|
| `MCRS_PORT` | `25565` | Port, 1 to 65535. The server listens on all interfaces (`0.0.0.0`). |
| `MCRS_COMPUTE_THREADS` | plugin default | Size of the compute thread pool, a positive count. |
| `MCRS_WORLD_SEED` | `0` | Seed of a new world, signed or unsigned 64-bit. A negative seed keeps its bits, like a Java long. |
| `MCRS_WORLD_PRESET` | `normal` | Preset of a new world, short (`flat`) or namespaced (`minecraft:flat`), lower-cased. |
| `MCRS_DEFAULT_GAMEMODE` | `creative` | Game mode of a new player: `survival`, `creative`, `adventure` or `spectator`. |
| `MCRS_MOB_AI` | on | Off removes the mob brain plugin (`VanillaMobBrainPlugin`). |
| `MCRS_LAN_ANNOUNCE` | on | Announce the server on the local network. A server bound to loopback never announces. |
| `MCRS_COMPRESSION_THRESHOLD` | `256` | Packet size in bytes from which packets are compressed. A negative number turns compression off. |
| `MCRS_ACCEPT_TRANSFERS` | off | Accept players that another server transfers. |
| `MCRS_ENABLE_STATUS` | on | Answer status requests (server list ping). |
| `MCRS_HIDE_ONLINE_PLAYERS` | off | Leave the player names out of the status; the counts stay. |
| `MCRS_FORWARDING` | off | Velocity modern forwarding: take UUID, name, profile properties and address from the proxy. When on, every login must come through the proxy. |
| `MCRS_FORWARDING_SECRET` | empty | Secret shared with Velocity, used exactly as given. |
| `MCRS_PROXY_UPSTREAMS` | unset | Exact IP addresses of trusted proxies, separated by commas (no port, no range). A connection from one of them must start with a PROXY protocol v1 or v2 header; the client address is taken from it. An empty value stops the server. |
| `MCRS_LOCAL_PACKS` | unset | Extra data pack folder names under `assets/mcrs/datapacks`, separated by commas. They join `mcrs` and `beta`; all local packs are layered by folder name, so where two packs ship the same file the later name wins, whatever the order in the variable. A name with a path separator, `.` or `..` is refused. |
| `MCRS_SPAWN` | unset | `x,y,z` in blocks where a joining player stands, over the saved position and the level spawn. |
| `RUST_LOG` | | Log filter. |

The server has no online mode yet: anyone who reaches the port can join
under any name.

### Files and arguments

- The first argument is a world folder. Seed and dimensions of an existing save
  override `MCRS_WORLD_SEED` and `MCRS_WORLD_PRESET`. Without the argument
  nothing is written to disk.
- From the working directory: `ops.json` (read at start), `whitelist.json` and
  `banned-players.json`.
- Lines on stdin run as server commands.
- A first SIGINT/SIGTERM saves and stops the server; a second one exits at once.

### Local data packs

A local pack is a folder `assets/mcrs/datapacks/<pack>/` with a `pack.mcmeta`
and the namespace folders directly inside it, with no `data/` wrapper:
`assets/mcrs/datapacks/<pack>/<namespace>/worldgen/...`. The packs `mcrs` and
`beta` are always loaded; `MCRS_LOCAL_PACKS` adds more.

`cargo run -p mcrs_minecraft_game_registries --example check_pack -- <dir>`
loads a pack in the standard layout (`pack.mcmeta` and `data/`) over the
vanilla pack and prints every diagnostic. `examples/loot_validate` checks loot
tables without a server.

### Behind a proxy

With neither `MCRS_FORWARDING` nor `MCRS_PROXY_UPSTREAMS`, every player has the
address of the proxy, so the per-address limits apply to all of them together:

- at most 5 players per address (`JoinLimits::per_ip`),
- 3 logins, then 1 per 4 seconds (`JoinLimits::join_rate`),
- the accept-rate limit before login: 5 connections, then 1 per 2 seconds,
  status pings included. It is off when forwarding is on, and it skips listed
  upstreams.

Loopback addresses are exempt from these limits. Do not put a proxy on loopback
in front of a server built with `ServerProfile::Local`: that profile makes every
loopback join an operator. The binary uses `ServerProfile::Public`.

## Client

The native client (`crates/mcrs_minecraft_client/src/native.rs`) collects every
`MCRS_*` variable and strips the prefix; the first value of a name wins. The
browser build reads the same settings as lower-case query parameters
(`?time=6000`) and ignores empty values; native file, window and integrated
server settings do not apply there.

- An invalid `VIEW`, `OPTIONS`, `RESOLUTION` or `OFFSCREEN` stops the native
  client with a message on stderr.
- On/off settings accept lower-case `on`, `1`, `true`, `yes`, `off`, `0`,
  `false`, `no`; another spelling is logged and the default stays.
- `ASYNC`, `MESH`, `MESH_FLIGHT` and `UPLOAD` fall back to the default when they
  do not parse. A bad `STATS` or `CENSUS` interval becomes one second.

A client built with `singleplayer` (the default) runs an integrated server and
reads `MCRS_WORLD_SEED`, `MCRS_WORLD_PRESET`, `MCRS_DEFAULT_GAMEMODE`,
`MCRS_SPAWN` and `MCRS_LOCAL_PACKS` for it. The operating system picks its port.

Arguments: a world folder (selected in the world list when it lies in `saves`),
`--headless` (no window and no rendering; needs `MCRS_SERVER`), and
`--control <socket>` (feature `control`, Unix only).

| Variable | Default | Meaning |
|---|---|---|
| `MCRS_SERVER` | none | Native: `host:port` to join. Without it a singleplayer build opens the title screen. Web: `?server=` is an HTTPS WebTransport URL, used with `?cert=`. |
| `MCRS_CERT` | none | Web only: certificate hash of the server. |
| `MCRS_GAME_DIR` | platform data folder | Game directory: `saves`, `options.json`, `command_history.txt`, the `ops.json` of the integrated server. Default `~/Library/Application Support/mcrs` (macOS), `$XDG_DATA_HOME/mcrs` or `~/.local/share/mcrs` (Linux), `%APPDATA%\mcrs` (Windows). |
| `MCRS_USERNAME` | `Player` | Player name. |
| `MCRS_VIEW` | `96` | Render distance in columns, 2 to 96. Wins over the options file. |
| `MCRS_OPTIONS` | `options.json` in the game directory | Options file (JSON; unknown fields are an error). The native client writes changed options back. |
| `MCRS_HISTORY` | `command_history.txt` in the game directory | Command history file. |
| `MCRS_FULLSCREEN` | options file (off) | Fullscreen. Ignored when `MCRS_RESOLUTION` is set. |
| `MCRS_VSYNC` | options file (off) | Vertical sync at start. |
| `MCRS_GUI_SCALE` | options file (`0`, auto) | Fixed GUI scale. |
| `MCRS_OPEN_TO_LAN` | off | The integrated server listens on every interface and announces itself. No authentication. |
| `MCRS_OCCLUSION` | on | Depth pyramid occlusion test. |
| `MCRS_CAVE` | on | Cave graph culling. |
| `MCRS_CHUNK_MAP`, `MCRS_LIGHT_LEVELS` | off | Debug overlays. |
| `MCRS_ASYNC` | half the cores, at least 4 | Threads of the native async compute pool (meshing, column decode, lighting). |
| `MCRS_MESH`, `MCRS_MESH_FLIGHT` | 2048, 2048 (web 32, 128) | Sections admitted to the mesher per frame, and jobs in flight. |
| `MCRS_UPLOAD` | `4` | Upload budget per frame in MiB. |
| `MCRS_ARENA` | `192,640,512` (web `32,208,80`) | Base arena budgets in MB for quads, models and faces. The native client multiplies each by 4. |
| `MCRS_OFFSCREEN` | none | `<width>x<height>`: render without a window into an off-screen image at 20 frames per second. |

### Measurement and development knobs

These change what the client draws or measures; do not set them for play.
Variables marked `dev` need `--features dev`.

| Variable | Meaning |
|---|---|
| `MCRS_HOT` | `dev`, native. Keep one CPU core spinning against downclocking. |
| `MCRS_GPU_HOT` | Burn that many GPU workgroups after each frame. |
| `MCRS_STATS` | Seconds between F3 lines written to the log with the overlay hidden. |
| `MCRS_PROBE` | `0` disables GPU pass timestamps, `1` requests them every frame; default: for F3 or stats. `MTL_HUD_ENCODER_TIMING_ENABLED` (Metal HUD) disables them. |
| `MCRS_RESOLUTION` | Window of exactly `<width>x<height>`. |
| `MCRS_LATENCY` | `dev`, native. Swapchain frame-latency hint. |
| `MCRS_MONITOR` | `dev`, native. `primary` keeps the window on the primary display; any other value picks the display with the highest refresh rate (the `dev` default). |
| `MCRS_CENSUS` | `dev`. Seconds between lines counting traced columns by stage. |
| `MCRS_TRACY_PREVIEW` | `dev` and `telemetry-tracy`. Stream frame images to Tracy. |
| `MCRS_CHUNK_GUARD`, `MCRS_LIGHT_GUARD` | `dev`, native. Consistency checks of the player's column and of sky light. `warn` logs, `0` disables, any other value panics on a failure. |
| `MCRS_GPUTRACE` | `dev`, macOS. Path of a GPU trace capture. |
| `MCRS_RASTER` | `dev`. Fraction in (0, 1] for the raster pass. |
| `MCRS_DRAWS` | `dev`. Comma list of draw numbers to keep. |
| `MCRS_SKY` | `dev`. Comma list of sky passes: `disc,twilight,celestial,stars,clouds`. |
| `MCRS_FLY`, `MCRS_TURN` | `dev`, native. Scripted flight at this flying speed; turn round after `MCRS_TURN` seconds. |
| `MCRS_TIME` | Pin every clock to a tick count. |
| `MCRS_POS`, `MCRS_LOOK`, `MCRS_SCREEN`, `MCRS_CURSOR` | Native capture setup: position `x,y,z`, view `yaw,pitch`, screen (`title` by default, `none`, `inventory`, `pause`, `options`, `video`, `accessibility`), cursor `x,y` in GUI units. The browser applies only `LOOK`, to the sky-only view. |
| `MCRS_MENU` | `dev`, native singleplayer. Open a sample container after joining: `generic_9x1`..`generic_9x6`, `generic_3x3` or `hopper`. |
| `MCRS_PLAY` | `dev`, native singleplayer. `1` starts the world folder given as the argument when it is in `saves`. |
| `MCRS_CAPTURE` | Native. Write one screenshot to this `.png` path after the scene settles, then exit. |
| `MCRS_SCREENSHOT_DIR` | Native screenshot directory, default `screenshots`, relative to the working directory. |
| `MCRS_SCENE_DIR`, `MCRS_SCENE_RECORD` | Feature `scene`, native. Windowless scene capture directory, and a recording of the vanilla client to take entities from. |

## Tests, benchmarks, tools and build

| Variable | Read by | Meaning |
|---|---|---|
| `MCRS_BLESS` | `mcrs_minecraft_mesh` (`src/pack.rs`), `mcrs_minecraft_render` (`src/shader_layout_emit.rs`), `mcrs_minecraft_entity_model` and `mcrs_minecraft_entity_animation` (`tests/it/mob_assets.rs`) | Rewrite the checked-in generated file. Mesh and shader layouts need exactly `1`; model and animation accept any value. See `docs/testing.md`. |
| `MCRS_JAR_WORKERS` | `mcrs_minecraft_client_jar` online download test | Download workers, default 4. |
| `MCRS_CLIENT_JAR` | `mcrs_minecraft_entity_render` GPU test `impostor_flip` | Path of the client jar. |
| `MCRS_VANILLA_SERVER_JAR`, `MCRS_SCENE_CLIENT`, `MCRS_SCENE_ENTITIES` | `scene_frames` test of `mcrs_minecraft_client` | Vanilla server jar (default: the one `tools/vanilla-server/run.sh fetch` puts in `target/`), another client binary, and where scene entities come from: `summon`, `record` or `skip` (default). |
| `MINECRAFT_EULA` | `scene_frames` test | Must be `true` to start a vanilla server. |
| `MCRS_MOLANG_CORPUS` | ignored corpus tests of `mcrs_molang` and `mcrs_molang_wgsl` | Path of the corpus file; unset skips the test. |
| `MCRS_GPU_FUZZ_PROGRAMS` | `gpu_fuzz` test of `mcrs_molang_wgsl` | Number of fuzz programs, default 10000. |
| `PROPTEST_CASES` | `differential` test of `mcrs_molang` | Case count. |
| `MCRS_BENCH_WORLD`, `MCRS_BENCH_AREA` | `random_ticks_save` bench of `mcrs_minecraft_server` | A saved world directory (unset skips the run), and `<dimension> <x> <z> <radius>` to load only that area (center in blocks, radius in columns). |
| `MCRS_BIN` | `tools/mob-bench/run.sh` | Path of the `mcrs` binary, default `target/release/mcrs`. |
| `MCRS_VANILLA_SERVER` | `tests/it/vanilla_server.rs` (set by `tools/vanilla-server/run.sh`) | `host:port` of a vanilla server to join. |
| `MCRS_DRAW_ONLY`, `MCRS_GPU_HOT`, `MCRS_SPLIT_DRAW` | `stress_field` example of `mcrs_minecraft_entity_render` | Draw only `full_rigs` or `impostors`; GPU hold workgroups (default 16384); split the draw in two passes. |
| `LIGHT_APP`, `LIGHT_INTAKE`, `LIGHT_PRIORITY` | `bulk_load` example of `mcrs_minecraft_vanilla_light` | Run inside a Bevy app; columns taken per tick; `distance` to order by distance. |
| `MCRS_COMMIT_HASH` | `mcrs_minecraft_network` at build time (`option_env!`) | Commit hash the server reports. |
| `MCRS_LINT_TICK_SCHEDULES`, `MCRS_LINT_DEBUG` | the ECS lint driver in `lints/` | Extra tick schedules (set in `.cargo/config.toml`), and debug output when set. |
| `CHECKS_BASE_REF` | `xtask` | Base ref for changed-file selection, for example `origin/main`. |
| `CI`, `RUNNER_ENVIRONMENT` | `xtask test` | With `CI` set, crates that depend on wgpu are excluded; `RUNNER_ENVIRONMENT=github-hosted` selects the `ci-hosted` profile. |

The client jar cache lives in `~/Library/Caches/mcrs` (macOS),
`$XDG_CACHE_HOME/mcrs` or `~/.cache/mcrs` (Linux) and `%LOCALAPPDATA%\mcrs`
(Windows); the jar itself is looked up in the launcher folder
(`~/.minecraft`, `%APPDATA%\.minecraft`, `~/Library/Application Support/minecraft`).
