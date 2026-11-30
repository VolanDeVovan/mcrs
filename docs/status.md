# Status

What works and what is missing, per area. "Evidence" names a test, bench or
example that shows the working part. Rows were checked against the code at commit
`9cbfb17d8`.

## Server and engine

| Area | Works | Missing | Evidence |
|---|---|---|---|
| World generation | Noise, surface, aquifers, carvers, features and structures, compared element by element with dumps of the game. Presets `normal` and `flat`. A dimension generator builds without Bevy, and `examples/worldgen_preview` generates an area without a server. | Parity is checked on reference seeds and chunks, not on every seed. Entities from generated structures. Per-column allocations in generation. | `crates/mcrs_minecraft_worldgen_generator/src/tests/biome_parity.rs`, `crates/mcrs_minecraft_server/benches/worldgen_throughput.rs` |
| Lighting | Sky light and block light in the light engine crates; a bulk-load example. Coloured block light exists. | Coloured static block light is not verified and not on by default. | `crates/mcrs_minecraft_vanilla_light/examples/bulk_load.rs` |
| Saves (Anvil) | Reads a Java world at the targeted data version. Writes changed chunks to region files, autosaves every 6000 ticks, saves the world and the players on a clean shutdown. A damaged region file is copied to `<save>/quarantine/` first. | Block entities from live state and entities in their chunks are not saved. A save of another data version is refused; there are no datafixers. | `crates/mcrs_minecraft_server/tests/it/anvil_block_states.rs`, `persistence.rs` |
| Gameplay | Join, cancellable chat, game modes, block placement, creative and bare-hand survival breaking, block drops from loot tables, item entities and pickup, inventory with armour slots, menus as data, creative clicks, poses, falling blocks, support loss, random ticks, block events, health, damage, death, respawn at the world spawn, death drops and messages, arm swings, player melee attacks with knockback. | Crafting, redstone, fluids, plant growth, trading. Respawn does not reset everything; no beds or respawn anchors. Tools dig no faster than the hand. | `crates/mcrs_minecraft_server/tests/it/chat.rs`, `player_attack.rs`, `death_drops.rs`, `death_messages.rs`, `respawn.rs`, `crates/mcrs_minecraft_vanilla_swing/tests/it/` |
| Commands | Parser, command tree filtered by permission level, commands packet, tab suggestions. Roots: `attribute`, `ban`, `banlist`, `damage`, `data`, `deop`, `execute`, `fill`, `forceload`, `gamemode`, `gamerule`, `kill`, `list`, `locate` (feature `locate`), `op`, `pardon`, `summon`, `teleport` and `tp`, `tick`, `time`, `weather`, `whitelist`. Console commands from stdin. | Bedrock command dialect. `/swing` has a specification (`docs/spec/command-swing.md`) but is not registered. | `crates/mcrs_minecraft_server/tests/it/commands.rs`, `op_level.rs`, `attribute_command.rs` |
| Entities and mobs | Mobs are ECS entities with motion, attributes and an optional brain. `summon` creates pig, cow, sheep, chicken and zombified piglin; pig, cow, sheep and chicken panic, stroll and look at players. Item entities, falling blocks, attribute replication. Hits go through a sorted queue with armour and immunity. Pathfinding has a path type table and a ground node evaluator in `mcrs_minecraft_pathfind`, not yet used by mobs. | Most other mobs. Natural spawning and despawning. One entity tracking path chosen by chunk. | `crates/mcrs_minecraft_server/tests/it/mob_ai.rs`, `mob_replication.rs`, `crates/mcrs_minecraft_engine_damage/tests/it/hit_order.rs` |
| Physics and movement | Collision and impulse kernel, server-side player movement check, comparison with recordings of the vanilla client, results independent of the thread count, the same movement kernel in the client, teleport confirmation. | | `crates/mcrs_minecraft_server/tests/it/tick_determinism.rs`, `teleport_confirmation.rs` |
| Data packs | Registries, biomes and dimensions come from the vanilla data pack at start, plus local packs (see `docs/env-vars.md`). A pack that adds a biome or a dimension needs no rebuild. | Reload while the server runs. | `crates/mcrs_minecraft_game_registries/examples/check_pack.rs` |
| Molang | Parser, compiler, scalar, batch and WGSL backends, a Bedrock corpus. | | `cargo nextest run -p mcrs_molang -p mcrs_molang_wgsl` |

## Protocol and network

| Area | Works | Missing | Evidence |
|---|---|---|---|
| Java protocol | Handshake, status, login, configuration and play for one game version. 76 of 144 clientbound and 52 of 69 serverbound play packets are typed; the rest are known by name and travel as raw bytes. | Typed cookies, transfer, custom query and player chat. Older clients (to be translated at the edge). | `crates/mcrs_minecraft_protocol_game/tests/it/packet_tables.rs` |
| Network | TCP with compression, status with MOTD and icon, transfer, LAN announcement, whitelist, bans, Velocity modern forwarding, PROXY protocol v1/v2 from trusted upstreams, player cap, per-IP and join-rate limits, an accept-rate limit per IP, packet rate limit, NBT budget per serverbound packet. | Online mode: encryption and session authentication. Legacy BungeeCord forwarding. A proxy library. | `crates/mcrs_minecraft_server/tests/it/login_handshake_e2e.rs`, `proxy_forwarding.rs`, `crates/mcrs_minecraft_network/tests/it/proxy_protocol.rs` |
| Bedrock | A sans-IO RakNet crate with a tokio UDP driver (`mcrs_raknet`), Bedrock wire and protocol crates. | Not wired into the server. | `cargo nextest run -p mcrs_raknet` |

## Client

The client runs on Bevy and wgpu. It joins the mcrs server, its own
integrated server, or (with `--headless`) runs without rendering as a bot. A
vanilla client of the same snapshot can join the mcrs server in offline mode.

| Area | Works | Missing | Evidence |
|---|---|---|---|
| Rendering | Terrain with the block models and light of the game, sky, clouds, fog. Mobs that have a model in `assets/mcrs/entity` (pig, frog, player); players with skins and poses. Name tags, sign text, F3 overlay. Default view of 96 columns (range 2 to 96). | Other mob models. Sound, particles, weather (rain only dims the sun and moon). Memory at 96 columns is not bounded. Rendering inside a host app that owns the window and camera. | `crates/mcrs_minecraft_client/src/name_tag.rs` |
| Screens | Title screen and local worlds (create, delete, open; Save and Quit), pause and option screens, chat with command suggestions, F3+F4 game mode switcher, hotbar. | | |
| Inventory | Survival inventory and the generic container screens (`generic_9x1`..`generic_9x6`, `generic_3x3`, `hopper`): clicks, drag preview, double click, tooltips, predicted clicks. Creative screen: tabs, scroll, search, destroy slot. | Saved hotbars; player figure in the survival tab; creative hotbar drag gathers from the whole inventory; only the `minecraft:vanilla` feature flag; Operator Items tab has no button in Controls. Special item models draw no icon; dynamic icons do not refresh. Tooltips lack enchantments, italics, and the advanced component count can be low. | `crates/mcrs_minecraft_client/tests/it/screen_clicks.rs`, `creative_screen_clicks.rs`, `creative_actions.rs` |
| Health and combat | Native health and food HUD, death screen with respawn. Left click attacks the entity under the crosshair. | Absorption, poisoned, withered and frozen hearts, damage blinking, regeneration wave; no score line on the death screen. | `crates/mcrs_minecraft_client_gui/src/health_hud.rs`, `death_screen_plugin.rs` |
| Web build | Chrome draws the world over WebGPU and WebGL2. | No mobs on WebGL2. No GUI, HUD or death screen in the browser entry point. CPU and GPU frame times not measured. | `crates/mcrs_minecraft_client/src/web.rs` |

Platforms tried: macOS with Metal (Apple M4 Max), Linux with Wayland and X11,
Windows (native, release build). CI excludes every crate that depends on wgpu
and every crate above it (see `docs/testing.md`), so a green CI run does not
cover the renderer.

## Library and tools

| Area | Works | Missing | Evidence |
|---|---|---|---|
| Library | Layers 1 to 3 build without Bevy (list `NO_BEVY_PACKAGES`), some crates also for wasm32 and without std (`WASM32_PACKAGES`, `NO_STD_PACKAGES`), all in `xtask/src/checks.rs`. Seven examples in `examples/`, each with a dependency-tree check. | Nothing on crates.io; the API is not stable. Minimal server, lobby and arena examples. See README "Use as a library". | `scripts/hooks/run-checks portability` |
| Tools | Snapshot update (`tools/mcrs_minecraft_update`), vanilla oracle, mob bench, server benches, client recorder, Molang corpus, xtask checks, probe (scripted clients against a vanilla trace). | A report of specification rules that no test names. | tool READMEs |

## Decided not to do

Older game versions, datafixers, a facade or Bukkit-like API
crate. A plugin loader (jar, wasm or scripts) has no decision.
