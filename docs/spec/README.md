# Specifications

Each document in this directory states the behaviour of one domain: what a player, the vanilla
client, a data pack, a save file or a library user can observe. A specification pins down
behaviour where the data pack and the public documentation leave a question open. It is not a
gate before code, and it does not describe our code.

The game's code may be read as a reference for data and behaviour. A specification states the
behaviour in its own words; it never copies the structure of the game's code, and code is never
ported from it.

## Structure of a specification

1. **Title and scope.** One paragraph: what the document covers and what it leaves out.
2. **Conventions** (section 0):
   - **Terms**: each term of the domain, defined once. Use that term every time after.
   - **Provenance and confidence**: the labels that the document uses (see below).
   - **Artefacts cited**: the reports, data pack files and fixtures that rules cite by path.
   - **ID prefixes**: the rule-id prefixes of the document and what each one covers.
3. **Rules**, grouped by topic. Each rule has an id, a statement and a provenance line.
4. **Intentional deviations** and **Known vanilla quirks**, when the document has any.
5. **Experiments**, when a rule depends on one.
6. **Unresolved**: the open points. An open point goes here and nowhere else.

### Rule ids

A rule id is `PREFIX-AREA-NNN`, for example `REG-PACK-003` or `CMD-TP-012`. The prefix names the
domain, the area names a group of rules in the document, and `NNN` is a three-digit number. An id
is never reused for a different rule. Code and tests can cite a rule by its id.

A rule is written as a heading (`### REG-PACK-003: Entry override`) or as a bold id at the start of
a paragraph (`**CON-GATE-001** (...)`). The line after the statement is:

```
Provenance: source_suggested. Kind: semantic. Confidence: medium.
```

### Provenance labels

- `black_box_confirmed`: an artefact that the game produced shows the behaviour. The rule cites
  the artefact by path.
- `source_suggested_black_box_confirmed`: taken from the reference, and an artefact cited by path
  agrees with it.
- `source_suggested`: taken from the reference, with no artefact yet. Confidence is at most medium.
  An experiment that would confirm it is attached when one is practical.
- `documentation`: player-facing behaviour from public documentation.
- `design`: an mcrs choice, where the documentation and the reference state nothing, or where
  mcrs selects a different behaviour. The rule states the reason. A rule taken from a third-party
  implementation (a proxy, an anticheat) is `design`.
- `unresolved`: not decided. It refers to the section "Unresolved".

Confidence is `high`, `medium` or `low`.

### Kinds

- **Wire**: bytes, ids and codecs that the vanilla client decodes. Exact. A choice inside the
  format that the client accepts either way (for example the order of node numbers) is not wire.
- **Client agreement**: the vanilla client computes the same result from the data that the
  server sends, for example the parse of a command line. The server must agree with the client
  on the input that a player types in normal use.
- **Semantic**: the meaning of the behaviour: the result in the world or the message that a player
  receives. Not the order of internal operations, the class of an internal error or a log line.
- **Layout**: a position, a size or a colour of the client GUI, in GUI units and ARGB values.
- **Deviation**: mcrs differs from the reference on purpose, because the reference has a defect
  or an accident there. The default kind for an accident of the reference.
- **Quirk**: mcrs reproduces an accident of the reference because an observer depends on it: the
  vanilla client predicts the result and a different one gives the player a visible error, or a
  data pack or a save file depends on it.
- **Unspecified**: an implementation selects the behaviour, and a parity test must not compare it.
  The rule states a bound, for example "at least once in 40 ticks".

Inside a grammar that the vanilla client parses, a deviation can make the server stricter than the
client, never more lenient, and never give a different meaning to input that both accept.

An entry in "Intentional deviations" has: **Rule** (the id), **Reference** (what the reference
does), **Reason**, **Visible to the client** (yes or no, and what the player sees), **Bug
reference** (`MC-12345` or `none`) and **Test** (what a differential test does on this difference).

An entry in "Known vanilla quirks" has: **Rule**, **Observer** (who depends on the accident, and
what breaks without it), **Reason** (why it is kept) and **Bug reference**.

## What gets a rule

Write a rule only when one of these observers can see a difference:

- the vanilla client: the bytes on the wire, or a result that the client predicts;
- a player in normal play: a result in the world, in the GUI or in a message;
- a data pack or a save file: a field, a default value or an error;
- a user of the library: a public message or a plugin point.

Do not write a rule for the order of internal operations that no observer sees, for the method of
a computation when each method gives the same result, for a defect of the reference that a player
does not meet in normal play, or for each separate input that a vanilla client never sends (write
one rule for the class).

A specification does not hold captured output, run logs, status records, issue rows, history or a
version header (the version is in `assets/minecraft/version.json`). Raw output goes to a test
fixture and the rule cites it by path.

## Requirements that each specification inherits

A specification does not repeat these. A rule that differs from one of them states why.

- **Atomic file write**: a reader sees the old file or the new file, never a part of one (write
  to a temporary file in the same directory, then rename).
- **Failed write**: the operation reports the error to its caller or to the user, does not
  continue as if the write succeeded, and leaves the old file as it was.
- **Name case**: each rule that compares names states whether the comparison ignores case. A
  comparison of player names ignores ASCII case.
- **Configuration**: a behaviour is configured through the plugin that adds it, never from an
  environment variable or a file in the working directory.

## Experiments

An experiment is a short description of a run against the game, and it is the provenance of a
rule. Write the steps in the imperative and the observed result in the present tense. Raw output
goes to a test fixture, never into the specification.

These tools run an experiment against the game:

- `tools/vanilla-oracle` calls the game with no server and writes its output as a fixture.
- `tools/vanilla-server` starts the vanilla server for a script.
- `tools/mcrs_minecraft_client_recorder` records a vanilla client that the input agent of
  `tools/vanilla-client` plays.
- `tools/mcrs_minecraft_probe` runs a scenario of scripted clients against a server and writes
  what each client observes.

## Style

Write plain, precise English, loosely after ASD-STE100 Simplified Technical English:

- One term for one concept; define it in Terms and do not use synonyms.
- "must" and "must not" for a requirement, "can" for a permission; not "shall", "should" or "may".
- Simple present tense and active voice for a rule; the imperative for a step of an experiment.
- One topic per sentence, short sentences, a vertical list for a condition with more than two parts.

Tables, code blocks, JSON and NBT examples, and text quoted from the game keep their own form.

## Index

One line per specification: file, what it covers, rule-id prefix.

### Protocol and network

- [compression.md](compression.md): packet framing and compression. `FRAME`
- [connection-limits.md](connection-limits.md): player cap, connections per address, rate limits. `LIM`
- [login.md](login.md): handshake and the login sequence. `LOGIN`
- [nbt-quota.md](nbt-quota.md): NBT size and depth budget per packet. `NBQ`
- [proxy-forwarding.md](proxy-forwarding.md): Velocity modern forwarding. `FWD`
- [proxy-protocol.md](proxy-protocol.md): HAProxy PROXY protocol v1 and v2. `PXP`
- [status.md](status.md): server list ping. `STATUS`

### Bedrock

- [bedrock-wire.md](bedrock-wire.md): varints, little-endian primitives, packet header. `BEW`
- [bedrock-batch.md](bedrock-batch.md): batch framing and compression. `BEB`
- [bedrock-handshake.md](bedrock-handshake.md): login, network settings, resource pack handshake. `BEH`
- [bedrock-game-packets.md](bedrock-game-packets.md): start game, text, movement, input, chunks. `BEG`

### World and data

- [registry.md](registry.md): data pack registries, packs, tags, registry sync. `REG`
- [registry-fields.md](registry-fields.md): field schema of each registry entry. `REG-FLD`
- [snbt.md](snbt.md): SNBT read and write. `SNBT`
- [text-component.md](text-component.md): text components in JSON and NBT, and their display. `TXT`
- [numeric.md](numeric.md): bit-exact math (sine table, atan). `NUM`
- [heightmap.md](heightmap.md): heightmaps. `HM`
- [section-biomes.md](section-biomes.md): biomes in chunk sections. `BIO`
- [environment-attributes.md](environment-attributes.md): environment attributes and timelines. `ENVA`
- [persistence.md](persistence.md): world save files: level, players, lock. `SAVE`

### Blocks

- [block-breaking.md](block-breaking.md): breaking blocks on the server, creative and survival. `BRK`
- [block-placing.md](block-placing.md): placing blocks from items. `PLC`
- [block-support.md](block-support.md): support rules of torches, plants, carpets and others. `SUP`
- [block-connections.md](block-connections.md): fence, pane, bars, wall and gate connections. `CON`
- [block-simulation.md](block-simulation.md): neighbour and shape updates, scheduled and random ticks, block events, fire. `SIM`
- [block-drops.md](block-drops.md): block experience, explosion drops, drop counts. `BDR`
- [block-entity-sync.md](block-entity-sync.md): block entity data packets. `BES`
- [falling-block.md](falling-block.md): falling blocks. `FBK`

### Items and inventory

- [item-stack.md](item-stack.md): item stack forms, components and codecs. `STK`
- [item-entity.md](item-entity.md): item entities: spawn, merge, pickup. `IEN`
- [inventory.md](inventory.md): player inventory, menus and sync. `INV`
- [inventory-transactions.md](inventory-transactions.md): atomic inventory transactions, click limits. `ITX`
- [client-inventory.md](client-inventory.md): inventory clicks and packets on the client. `CINV`

### Loot and predicates

- [loot.md](loot.md): loot table evaluation, context, entries. `LOOT-EVL`, `LOOT-CTX`, `LOOT-RND`
- [loot-conditions.md](loot-conditions.md): loot conditions and number providers. `LOOT-CND`, `LOOT-NUM`
- [loot-functions.md](loot-functions.md): loot item modifiers. `LOOT-MOD`
- [block-loot.md](block-loot.md): loot tables of blocks. `LOOT-SRC`
- [container-loot.md](container-loot.md): lootable containers. `CTL`
- [predicates.md](predicates.md): entity, location, item and block predicates. `PRED`

### Entities and combat

- [entity-physics.md](entity-physics.md): entity movement, collision, order of a tick. `PHY`
- [entity-tracking.md](entity-tracking.md): tracking ranges and entity updates. `TRK`
- [attributes.md](attributes.md): attributes, modifiers and their sync. `ATR`
- [player-pose.md](player-pose.md): pose and eye height. `POSE`
- [arm-swing.md](arm-swing.md): arm swing replication and cooldown. `SWG`
- [player-attack.md](player-attack.md): melee attack and knockback. `ATK`
- [entity-damage.md](entity-damage.md): hits, fall damage, death, damage packets. `DMG`
- [environment-damage.md](environment-damage.md): fire, drowning, freezing, cactus and similar damage. `ENV`
- [player-death.md](player-death.md): death, respawn, death message. `PLD`
- [dimension-change.md](dimension-change.md): moving a player between dimensions. `DIM`
- [hunger.md](hunger.md): food, exhaustion, regeneration. `HNG`
- [experience.md](experience.md): experience orbs, levels, pickup. `XP`
- [explosions.md](explosions.md): explosions: damage and block destruction. `EXP`
- [projectiles.md](projectiles.md): arrows, snowballs and other projectiles. `PRJ`
- [status-effects.md](status-effects.md): mob effects: add, tick, sync. `EFX`

### Mobs and AI

- [entity-ai-timing.md](entity-ai-timing.md): AI tick timing, lag, staggering. `AIT`
- [mob-goals.md](mob-goals.md): goal selector and passive goals. `GOAL`
- [mob-combat-goals.md](mob-combat-goals.md): melee, target and avoid goals. `CGOAL`
- [mob-brain.md](mob-brain.md): brain memories, sensors, activities. `BRAIN`
- [mob-brain-sensors.md](mob-brain-sensors.md): brain sensors, a part of mob-brain. `BRAIN`
- [pathfinding.md](pathfinding.md): path search, node evaluation, path following. `PATH`
- [mob-animals.md](mob-animals.md): breeding, age, animal interaction. `ANIM`
- [mob-pig.md](mob-pig.md): pig variants and animation. `MPIG`
- [mob-frog.md](mob-frog.md): frog animation and rendering. `MFROG`
- [mob-llama.md](mob-llama.md): llama caravans, spit, strength. `LLAMA`
- [mob-wolf.md](mob-wolf.md): wolf taming, anger, goals. `WOLF`

### Movement and anticheat

- [movement-checks.md](movement-checks.md): server validation of player movement. `MVC`
- [client-knowledge.md](client-knowledge.md): what the server knows of the client state and latency. `CK`
- [reach.md](reach.md): reach checks. `RCH`
- [teleport-confirmation.md](teleport-confirmation.md): teleport confirmation, Java and Bedrock. `TP`

### Commands

- [command-parser.md](command-parser.md): command parsing, suggestions, usage text. `CMD`
- [commands-packet.md](commands-packet.md): the command tree packet. `CMDP`
- [command-permissions.md](command-permissions.md): permission levels and checks. `PERM`
- [argument-block.md](argument-block.md): block state and block predicate arguments. `ARG-BLK`
- [argument-coordinates.md](argument-coordinates.md): coordinate, rotation and swizzle arguments. `ARG-COORD`
- [argument-entity.md](argument-entity.md): entity selector argument. `ARG-ENT`
- [argument-keywords.md](argument-keywords.md): keyword arguments (heightmap, anchor and others). `ARG-KW`
- [argument-resource.md](argument-resource.md): resource and resource-or-tag arguments. `ARG-RES`
- [command-attribute.md](command-attribute.md): `/attribute`. `CMD-ATTR`
- [command-damage.md](command-damage.md): `/damage`. `CMD-DMG`
- [command-data.md](command-data.md): `/data`. `CMD-DATA`
- [command-execute.md](command-execute.md): `/execute`. `CMD-EX`
- [command-fill.md](command-fill.md): `/fill` without a filter. `CMD-FILL`
- [command-forceload.md](command-forceload.md): `/forceload`. `CMD-FL`
- [command-gamemode.md](command-gamemode.md): `/gamemode`. `CMD-GM`
- [command-gamerule.md](command-gamerule.md): `/gamerule`. `CMD-GR`
- [command-give.md](command-give.md): `/give`. `CMD-GIVE`
- [command-kill.md](command-kill.md): `/kill`. `CMD-KILL`
- [command-list.md](command-list.md): `/list`. `CMD-LIST`
- [command-locate.md](command-locate.md): `/locate`. `CMD-LOC`
- [command-swing.md](command-swing.md): `/swing`. `CMD-SWG`
- [command-teleport.md](command-teleport.md): `/teleport` and `/tp`. `CMD-TP`
- [command-tick.md](command-tick.md): `/tick` query and sprint. `CMD-TICK`
- [command-time.md](command-time.md): `/time`. `CMD-TIME`
- [command-weather.md](command-weather.md): `/weather clear`. `CMD-W`

### Server administration

- [bans.md](bans.md): player and address bans: files, commands, join check. `BAN`
- [whitelist.md](whitelist.md): whitelist file, command, join check. `WL`
- [loopback-operators.md](loopback-operators.md): loopback players as operators. `LOOP`

### Client gameplay

- [client-block-breaking.md](client-block-breaking.md): dig prediction and sequence numbers on the client. `CBK`
- [client-entities.md](client-entities.md): entity interpolation and simulation on the client. `CENTS`
- [client-controls.md](client-controls.md): mouse turn, keys, scroll. `CTRL`
- [client-camera.md](client-camera.md): camera, field of view, eye pose. `CCAM`
- [client-hotbar.md](client-hotbar.md): hotbar selection and its HUD. `CHB`

### Client interface

- [client-widget.md](client-widget.md): widget toolkit: buttons, layout, focus, multiline text. `WID`
- [client-edit-box.md](client-edit-box.md): text edit box. `EDIT`
- [client-list.md](client-list.md): selection lists, scroll areas, tabs. `LIST`, `SCRL`
- [client-tooltip.md](client-tooltip.md): tooltip drawing and hover events. `TIP`
- [client-gui-sprite.md](client-gui-sprite.md): GUI sprite scaling and glint. `GSPR`
- [client-font.md](client-font.md): font providers and glyphs. `FONT`
- [client-menu.md](client-menu.md): pause, options and video menus. `MENU`
- [client-title-screen.md](client-title-screen.md): title screen, panorama, loading. `TITLE`
- [client-world-screens.md](client-world-screens.md): select world and create world screens. `WORLD`
- [client-chat.md](client-chat.md): chat screen, chat log, sending. `CHAT`
- [client-commands.md](client-commands.md): command suggestions and hints on the client. `CCMD`
- [client-container-screen.md](client-container-screen.md): container screens: drag, tooltip, layout. `CCS`
- [client-creative-inventory.md](client-creative-inventory.md): creative inventory screen. `CCI`
- [client-game-mode-switcher.md](client-game-mode-switcher.md): F3+F4 game mode switcher. `CGMS`
- [client-health-hud.md](client-health-hud.md): health and food HUD. `CHH`
- [client-crosshair.md](client-crosshair.md): crosshair and attack indicator. `CHR`
- [client-sign-text.md](client-sign-text.md): sign text rendering. `SIGN`
- [dialog.md](dialog.md): server dialogs: data, screen, actions, wire. `DLG`

### Rendering

- [block-model-resolution.md](block-model-resolution.md): block state and model file resolution. `BMR`
- [block-face-bake.md](block-face-bake.md): baking block model faces: UV, rotation. `BFB`
- [block-smooth-light.md](block-smooth-light.md): smooth lighting and ambient occlusion of block faces. `BSL`
- [block-entity-models.md](block-entity-models.md): chest, bell, banner, shulker box and other block entity models. `BEM`
- [client-fog.md](client-fog.md): world fog and sky colour. `CFOG`
- [client-entity-render.md](client-entity-render.md): entity rendering and name tags. `CEREN`
- [client-player-render.md](client-player-render.md): player model and skins. `CPR`
- [client-entity-definition.md](client-entity-definition.md): client entity and render controller files (Bedrock format). `CENT`
- [entity-geometry.md](entity-geometry.md): geometry files (Bedrock format). `EGEO`
- [entity-animation.md](entity-animation.md): animation and animation controller files (Bedrock format). `EANIM`
- [molang.md](molang.md): the Molang language. `MOL`
- [molang-queries.md](molang-queries.md): Molang queries that a host provides. `MOLQ`
