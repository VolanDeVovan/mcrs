# Extension points

Where user code changes or replaces what the server does: the members of the server plugin group,
the messages, events and system sets that a plugin reads, writes or cancels, and the test harness.
There is no plugin loader; user code is a Bevy plugin compiled into the binary.

## Where a plugin runs

The server has one main `App`. Each dimension, and each static cell of a dimension, is a `SubApp`
with its own `World`. `app.add_plugins(p)` reaches the main app only, which has no players and no
blocks. Gameplay plugins go into the dimension worlds through `AddDimensionPlugins`
(`mcrs_minecraft_engine_world::world::sub_app`):

```rust
pub trait AddDimensionPlugins {
    fn add_dimension_plugin(&mut self, plugin: impl Plugin + Clone) -> &mut Self;
    fn add_dimension_plugin_to(
        &mut self,
        dimension: impl Into<ResourceKeyBuf<Dimension>>,
        plugin: impl Plugin + Clone,
    ) -> &mut Self;
}
```

- `add_dimension_plugin` builds a clone of the plugin in every dimension world;
  `add_dimension_plugin_to` only in the world of that key (for example `OVERWORLD`).
- The plugin is `Clone` because each world builds its own clone. Clones build in the order they
  were added, after the `DimensionBuilders` functions (`fn(&World, &DimensionBuild, &mut SubApp)`,
  `mcrs_minecraft_engine_world::world::dimension_builders`), which the server uses for item
  entities, entity motion and falling blocks.
- A world is built when its dimension spawns. A plugin added after that does not reach it.
- Unique plugins: a unique plugin added for one key replaces, in that world, the unique plugins of
  the same name added for all dimensions. Any other unique plugin whose name the world already has is
  skipped with an error log.
- `PersistedAppExt::add_persistence_plugin(p)` (`mcrs_minecraft_engine_shared`) adds `p` to the
  main app and to every dimension world.

A dimension world has no `Time` and does not run `Main`. Each host tick it runs `First`,
`PreUpdate`, `FixedFirst` to `FixedLast`, `Update`, `PostUpdate` and `Last` once (startup schedules
once on the first tick); an idle world may skip the update schedules. Code in a dimension counts
ticks and never reads the wall clock.

Global state (game time, clocks, weather, game rules, world border, scoreboards) has one writer,
the main app. A dimension reads a versioned snapshot and sends a message to request a change.

A player changes dimension through the message `ChangeDimensionRequest { player, to, transform }`
(`mcrs_minecraft_engine_world::entity::player`). At the end of the tick the old world captures the
player's persisted components, despawns the entity and hands a departure to the host; the player
arrives in the new world on the next tick (`docs/command-dimensions.md`).

The server binary (`src/main.rs`) installs a `FallbackErrorHandler` and a `LogInsteadOfPanicPlugin`
in every dimension, so a failing system or command logs instead of panicking.

## The server plugin group

`MinecraftServerPlugins` (`mcrs_minecraft_server`) is a `PluginGroup`. Its fields take the settings:
`core: ServerCorePlugin`, `worlds: DimensionWorldsPlugin`, `world_gen: WorldGenPlugin`,
`network: ServerNetworkPlugin`. Members, in build order:

| Member | What it adds |
|---|---|
| `ServerCorePlugin` | registries, data pack, task pools, cell and muxer placement |
| `WorldgenRegistriesPlugin` | world generation registries |
| `CommandPlugin::<VanillaCommands>` | command engine and tree |
| `VanillaCommandsPlugin`, `WorldCommandsPlugin` | vanilla commands and their effects |
| `DimensionWorldsPlugin` | the dimension sub-apps |
| `VanillaChatPlugin` | `ChatPlugin` and operator broadcasts in every dimension |
| `VanillaEntityPhysicsPlugin` | mob motion and physics (dimension builder) |
| `VanillaPlayerPosePlugin` | player pose |
| `VanillaEntityAttributesPlugin` | `PlayerAttributesPlugin`, `PlayerVitalsPlugin`, `MobAttributesPlugin` |
| `VanillaRespawnPlugin` | respawn packet to `RespawnRequest`, spawn search |
| `VanillaDeathDropsPlugin` | inventory drops on death |
| `VanillaDeathMessagesPlugin` | death text and its broadcast |
| `VanillaSprintAttributePlugin`, `VanillaCreativeRangePlugin` | sprint speed modifier; creative reach (+0.5 blocks, +2.0 entities) |
| `VanillaItemEntityPlugin` | item engine, item entities, inventory and its packet edge (dimension builder) |
| `VanillaFallingBlockPlugin` | falling blocks (dimension builder) |
| `VanillaBlocksPlugin` | block rules: loot drops and support |
| `VanillaMobBrainPlugin` | mob AI |
| `VanillaItemPlugin` | item and inventory persistence |
| `VanillaBlockPlacePlugin` | block placement |
| `VanillaSwingPlugin` | punch and stab inputs to arm swings |
| `VanillaPlayerAttackPlugin` | attack packet to `DamageRequest` and knockback |
| `WorldGenPlugin` | world generation |
| `LightingPlugin` | lighting |
| `ServerNetworkPlugin` | listener, login, packet edge |

`disable::<T>()` of the group builder leaves a member out; the binary does
`server.disable::<VanillaMobBrainPlugin>()` when mob AI is off. `DimensionWorldsPlugin` requires
`ServerCorePlugin` and `ServerNetworkPlugin` requires `DimensionWorldsPlugin`; a missing one panics
at build with both names.

Settings are plugin fields. Only the binary maps environment variables (`ServerSettings` of
`mcrs_minecraft_server_settings`) to fields; library code reads no environment and no files for
settings.

`ServerNetworkPlugin` (`mcrs_minecraft_engine_server`) fields include:

- `forwarding: Option<ForwardingSecret>`; `ForwardingSecret::new` returns `EmptyForwardingSecret`
  for an empty secret. `proxy_upstreams: Vec<IpAddr>`.
- `join_limits: JoinLimits { max_players, per_ip, join_rate }` (defaults 20, `Some(5)`, a rate).
  Login refuses in this order: ban list, whitelist (operators pass), `max_players`, `per_ip`,
  `join_rate`; the first failure wins.
- `profile: ServerProfile` (`Public` by default). `Local` makes loopback joins operators at the
  owners level, after the ban, whitelist and limit checks, without writing `ops.json`.
- `nbt_budget: NbtBudget` (`mcrs_minecraft_nbt`): 33 554 432 bytes and 262 144 tags per
  serverbound packet.
- `bind_address`, `motd`, `compression_threshold`, `whitelist`, `banlist`, `rate_limit` and others.

### Embedding a server

`MinecraftServerPlugins::embedded()` binds loopback on a port the OS picks, turns compression off
and leaves the task pools to the host (`owns_task_pools: false`). `ServerThread`
(`mcrs_minecraft_engine_server`) runs a server on its own thread:

```rust
let mut server = ServerThread::start(|| -> Result<App, MyError> { /* build the app */ })?;
server.address();          // Some(addr) once bound
server.request_shutdown(); // disconnect, save, exit
server.finish();           // request_shutdown, then join: Option<Result<AppExit, _>>
```

The app must contain `ShutdownPlugin`. Shutdown inside the app is the message `ShutdownRequest`.
The client's `LocalServerPlugin` (`mcrs_minecraft_client`) has `extend_server: fn(&mut App)`, which
adds plugins to its integrated server.

## Replaceable vanilla members

| Member | Replacement writes or reads |
|---|---|
| `VanillaRespawnPlugin` | Write `RespawnRequest { player, dimension, transform }` (`mcrs_minecraft_engine_damage`) in the player's world; `dimension` is the host entity of the target dimension. The engine restores vitals and food, sends respawn and position, and starts a dimension change for another dimension. |
| `VanillaDeathDropsPlugin` | Read `Died`. Vanilla drops the main inventory, off hand, armour feet to head; deletes vanishing-curse stacks; `keep_inventory` and spectators keep slots. Cursor and crafting grid drop later (hidden, leave or respawn), also with `keep_inventory`, and not through `RequestCheck`. |
| `VanillaDeathMessagesPlugin` | Write `DeathMessage { player, text }` in `PlayerDeathSet::Describe` (`mcrs_minecraft_engine_player_vitals`). The engine sends the kill packet in `Notify`; vanilla broadcasts in `Announce`. With no writer the death-screen text is empty. |
| `VanillaSwingPlugin` | Write `SwingPlayer` (`mcrs_minecraft_engine_player`). |

`SwingPlayer::new(player, hand, animation, duration)` reaches tracking observers;
`SwingPlayer::default_main(player)` is a 6-tick main-hand whack; `SwingPlayer::command(..)` also
reaches the player and skips the alive check. The engine rejects spectators and dead players and
applies one cooldown to both hands. Accepted placements and hand drops write their own swings.

## Blocks

All of this runs in dimension worlds.

**Placement.** A use-item-on packet becomes the message `UseItemOnRequest { entity, hand,
block_pos, face, cursor, sequence }` (`mcrs_minecraft_engine_block`). `VanillaBlockPlacePlugin`
checks reach, click point, height, a pending teleport, the held item, game mode, the target cell,
operator blocks, support and non-spectator players in the way (pose box), then resends the clicked
and adjacent states. To place by other rules, disable it and read `MessageReader<UseItemOnRequest>`.
The engine acknowledges every sequence itself; a negative sequence disconnects.

Reach helpers: `PlayerBody` (`mcrs_minecraft_engine_player`, query data of pose and attributes;
`dimensions()` scales by `minecraft:scale`); `eye_position(pos, dimensions)`,
`reach(attributes)` (`block_interaction_range` + 1) and `in_reach(eye, block, limit)` (eye to the
nearest point of the block cube) from `mcrs_minecraft_engine_block`.

**Breaking.** The break request is internal. The break systems form the public set `BlockBreakSet`
in `FixedUpdate`; order your system after it. Each survival break writes `BlockBroken { at, state,
left, other, harvests, breaker }` (`mcrs_minecraft_engine_world::block_drops`). A creative break
writes none.

**Drops and block rules.** `VanillaBlocksPlugin { chain_limit }` inserts `DimensionBlockRules`
(`mcrs_minecraft_engine_block`), a `fn(&mut SubApp)` that adds `BlockSimulationPlugin::new(rules)`
with a rules type implementing `BlockBehaviour` (`mcrs_minecraft_simulation`) and `BlockDrops`
(`mcrs_minecraft_engine_world::block_drops`). A world runs one rule set, so your own
`DimensionBlockRules` replaces vanilla drops and support together. The default is `InertBlocks`: no
drops, no support. Drops travel as the message `ItemDropped { at, stack }`. Loot tables come from
the data pack; the game rule `minecraft:block_drops` off stops drops.

**Falling blocks.** `FallingBlockPlugin { settings, concrete_pairs }`
(`mcrs_minecraft_vanilla_falling_block`) turns a `FallRequest { pos, state }` into an entity with
`PendingFall`, removes the block, makes a falling entity, marks it `Landed` and places the block.

| Set (`FixedUpdate`) | Cancel by |
|---|---|
| `FallingBlockSet::StartReview` | despawning the `PendingFall` entity |
| `FallingBlockSet::LandingReview` | removing `Landed` |

`Settings::new(max_age: Option<NonZeroU32>)` (`mcrs_minecraft_falling_block`); default 600 ticks,
`None` means no limit. `VanillaFallingBlockPlugin` has no fields; a host that needs another age adds
`FallingBlockPlugin` itself.

Not there: cancellable break and place events; rules of several plugins that compose, and a
rule that emits a non-block effect, so nothing in the server writes `FallRequest` yet.

## Chat

`PlayerChatEvent { player, text, cancelled }` (`mcrs_minecraft_chat_server`) is triggered in the
sender's dimension world after validation, from a queued command, so the broadcast follows the
observers. A line with an illegal character is dropped and logged; a sender with chat hidden gets
`chat.disabled.options` and no event fires. An observer sets `cancelled` or replaces `text`; the
result is broadcast to all players. Open: the event lives in the chat crate, observers have no
priority, and a replaced text can exceed the 256-character limit of the packet.

## Commands

`AppCommandsExt` (`mcrs_minecraft_command_engine`):

```rust
fn add_command<A, B, C, S, M>(
    &mut self,
    build: impl FnOnce(&mut CommandRegistrar<'_, A, B>) -> Result<C, BuildError>,
    handler: S,
) -> Result<&mut Self, RegistrationError>
where
    S: IntoSystem<In<Call<B, C>>, CommandResult, M> + Clone + Send + Sync + 'static, /* .. */;
fn add_command_effect<E: Send + Sync + 'static>(&mut self, apply: fn(&mut Worlds<'_>, E)) -> &mut Self;
```

- Call after `CommandPlugin` and before the app finishes (`RegistrationError::NoTree` otherwise).
  `add_modifying_command` adds a handler for modifier nodes such as those of `/execute`.
- The builder adds nodes with `literal(parent, name)` and `arg(parent, name, type)` under
  `NodeId::ROOT`, marks terminal nodes with `runs(..)` and returns argument handles. A node that
  clashes with the tree returns `RegistrationError::Tree(BuildError::Conflict { .. })` and the tree
  is left unchanged.
- `requires(PermissionCheck::Require(CommandLevel::Gamemasters))`. `CommandLevel` is `All`,
  `Moderators`, `Gamemasters`, `Admins`, `Owners`. A player below a node's level neither sees nor
  runs it. There are no string permission nodes.
- The handler is a system whose first parameter is `In<Call<..>>`; it returns `CommandResult` and
  writes text with `CommandOutput::success(invocation, text, Feedback::..)`. A change to another
  world is an effect: `output.effect(&mut EffectQueue<E>, e)`, applied after the call in order by
  the function registered with `add_command_effect` (`docs/command-dimensions.md`).
- `CommandEvent` (`player()`, `source()`, `line()`, `cancelled`) is triggered in the source
  dimension before a line runs; an observer cancels it.
- `/damage` and `/kill` enqueue hits; read `Damaged` and `Died` for the applied result.
- Limits: vanilla command builders are `pub(crate)`; argument types come from the argument set of
  the command set (`VanillaCommands`), so another type needs a command set of your own.

## Damage

Push `DamageRequest::new(target, hit, writer, tick, sequence)` into the resource `PendingHits`
(`mcrs_minecraft_engine_damage`). `DamageSet::{Collect, Filter, Apply, Report}` is chained in
`TickSet::WorldWrite` after motion; `DamageSet::{PacketCollect, ..PacketReport}` runs between client
input and simulation for attack packets. In `Filter`, edit with `requests_mut()` or drop with
`retain()`. Requests apply sorted by target `EntityUuid`, `WriterKey`, tick and sequence; read
`Damaged` and `Died` in `Report`. Player `Defence` holds only game-mode invulnerability today.
Details: `docs/damage.md`.

## Players

- Marker `Player` (`mcrs_minecraft_engine_world::entity::player`). Components: `GameProfile`,
  `PlayerFlying`, `PlayerOpLevel` (`mcrs_minecraft_engine_shared`), `PlayerGameMode`
  (`mcrs_minecraft_game_mode`, `bevy` feature), `Vitals`, `AttributeInstances`.
- Ids: `GameProfile::id` survives reconnects; `PlayerSession` in the `Owner` component names the
  connection and survives a dimension change (use it to address a player across worlds and to send
  packets); `Entity` is local to one world.
- Attributes: `AttributeInstances::apply(attribute, &InstanceEdit::{SetBase, Put, Remove})`
  (`mcrs_minecraft_entity_attribute`) returns `InstanceChange`; or write the message
  `AttributeEdit { target, attribute, edit }` (`mcrs_minecraft_engine_mob_attributes`), which marks
  the component changed only on a real change. Synced attributes go to the player and its viewers.
  The file keeps bases and `ModifierKind::Permanent` modifiers; transient ones survive a dimension
  change.
- Send a packet: write `OutboundPlayerPacket` built with `to(session, payload)` or
  `to_target(target, payload)` (`mcrs_minecraft_engine_shared`); `system_chat(raw_text)`
  (`mcrs_minecraft_command_engine`) builds a chat payload.

## Persisted components

`PersistedAppExt` (`mcrs_minecraft_engine_shared`) registers a player component in the snapshot
that the server captures on autosave, leave, dimension change and cell crossing, and that it writes
to the player file:

```rust
fn register_persisted<T: Component + Serialize + DeserializeOwned>(
    &mut self, keys: &'static [&'static str], scope: PersistScope) -> &mut Self;
fn register_persisted_as<T: Component, F: PersistedForm<T>>(
    &mut self, keys: &'static [&'static str], scope: PersistScope) -> &mut Self;
fn register_persisted_codec(
    &mut self, keys: &'static [&'static str], scope: PersistScope,
    capture: fn(&World, Entity, CaptureCause) -> Result<Option<NbtTag>, PersistedError>,
    apply: fn(&mut World, Entity, &NbtTag) -> Result<(), PersistedError>) -> &mut Self;
fn add_persistence_plugin(&mut self, plugin: impl Plugin + Clone) -> &mut Self;
```

- Keys are top-level keys of the snapshot and the file. One key holds the whole value; several
  keys need a compound, one field per key of the same name.
- `PersistScope::Persisted` reaches the file and travels; `PersistScope::TravelOnly` only travels
  (client settings, view distance, `ShiftKey` under `mcrs:shift_key`).
- `PersistedForm<T>`: `from_value(&T) -> Self`, `into_value(self) -> Result<T, String>`; an `Err`
  fails the player load. The game mode is saved this way as `playerGameType`; `Vitals` under
  `Health`, `AbsorptionAmount`, `HurtTime`, `DeathTime`, clamped on load.
- `CaptureCause` is `Autosave`, `Leave`, `DimensionChange`, `CellCrossing` and
  `#[non_exhaustive]`.
- Register inside a plugin added with `add_persistence_plugin`. The main app needs the registration
  too: a file key no codec claims makes the file unreadable, and the player joins empty without the
  file being overwritten.
- The same keys in the same order replace an earlier registration; a partial overlap is refused
  with an error log. An absent component stores nothing; apply inserts or replaces.
- In tests, `PersistedRegistry::capture_file` returns the file part and `capture` also includes
  travel-only keys.

## Inventory

Details: `docs/inventory.md`. In a server the item engine, `VanillaInventoryPlugin` and
`InventoryServerPlugin` live in every dimension world (dimension builder of
`VanillaItemEntityPlugin`), so register inventory rules with `add_dimension_plugin`.

- Five client packets become one `InventoryInput` message (`mcrs_minecraft_inventory_server`),
  applied in `InventorySet::Input` (`mcrs_minecraft_vanilla_inventory`).
- A request first triggers the entity event `RequestCheck` on the player
  (`mcrs_minecraft_engine_item`); an observer calls `check.deny(Denial { source, code })`, and the
  first denial wins. Then each holder's `SlotPolicy` gives a `SlotAccess { limit, take, place }`
  per slot; `Gate` is `Permits`, `Refuses` or `Ask(GateId)`. `ItemAppExt::register_slot_gate(fn(&World,
  &GateQuery) -> Filter)` returns the id. One refused operation rejects the whole request.
- The result is `RequestResult { holder, id, outcome: Result<(), Refusal> }` with
  `Refusal::Denied(Denial)` or `Refusal::Rejected(..)`.
- The close request skips `RequestCheck` and take gates. `HolderCommandsExt::give` and
  `give_or_drop` make no request and ignore the policy.
- `ItemAppExt::allocate_request_source()` is the only source of a `RequestSource`
  (`RegisterError::SourcesExhausted` when none is left); `RequestId` carries it.
- Menus: `MenuLayout::of(MenuType::Generic9x3)` or `MenuLayout::new(kind, entries, routes)`, both
  `Option` (`mcrs_minecraft_inventory_menu`). `MenuCommandsExt::{open_menu, open_titled_menu,
  close_menu}` on `EntityCommands` take `MenuParts` and `MenuButtons`
  (`mcrs_minecraft_engine_inventory_menu`). A button press writes `EntryPressed { viewer, menu,
  entry, button }`; `MenuOpened` and `MenuClosed` are triggered and written. A menu closes when its
  holder loses `Slots`. Example: `examples/inventory_minigame`.

## Testing a server

The harness is a module of the server crate's integration tests,
`crates/mcrs_minecraft_server/tests/it/host_app/mod.rs`, not a published crate.

| Call | Does |
|---|---|
| `make_host_app()` | a host app with assets, registries, fixed 20 Hz time, two task pool threads and the host messages; no server plugins |
| `PlayServer::start(app, ops, default_level)` | finishes the app, sets operators and the default level, reaches the playing state with one overworld; `start_in` takes a dimension list |
| `join(uuid, name)` | admits a player and runs 3 ticks; returns the anchor entity and its packets |
| `queue(anchor, &packet)` | queues a serverbound packet as if from the socket |
| `ticks_all(n)` | runs `n` host ticks (update plus host and dimension hand-over); returns every sent packet. `ticks(anchor, n)` returns one player's packets |
| `world()`, `world_in(dim)` | the world of the first or a named dimension |
| `player_in(dim, anchor)`, `session_of(anchor)`, `game_mode(anchor)` | lookups |

No wall clock is involved; ticks are exact. A test adds the plugin under test itself:

```rust
let mut app = host_app::make_host_app();
app.add_dimension_plugin(ChatPlugin);
let mut server = PlayServer::start(app, &[], 0);
let (sender, _) = server.join(Uuid::from_u128(1), "Sender");
server.world().add_observer(censor);
server.queue(sender, &line("hello"));
let sent = server.ticks_all(2);
```

Run one module with `cargo nextest run -p mcrs_minecraft_server chat::`.
`schedule_ambiguity.rs` builds `MinecraftServerPlugins::embedded()` and fails on any unordered
conflicting pair in the simulation schedules; a plugin outside that app must be added to the test to
be checked. `tick_determinism.rs` checks that the world a tick produces does not depend on where
the dimension worlds run (inline or on threads).

## Planned, not built

- Cancellable join, leave, move, block break and place events.
- A replaceable chunk source per dimension, with empty and flat sources run on the task pool.
  Today chunks come from the dimension's generator and the save.
- Creating and removing dimensions at run time and a message that moves a player to a named world.
- A headless harness crate that ticks a dimension without a player.
