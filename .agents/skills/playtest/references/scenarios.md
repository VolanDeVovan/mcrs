# Scenarios

Each block starts after the main run of `SKILL.md`: a built game, the server `server-1` and the
client `client-1` at `world_ready`. Put your ids in. Stop your runs at the end.

## Contents

GUI and menus, an attack on a mob, HUD and death, parity with vanilla, two players, a saved
world, a disconnect, a client without our server, a bot, a window for the owner, settings, a
crash.

## GUI and menus

```bash
cargo playtest input client-1 "key E"                # the inventory; "key Escape" opens the game menu
cargo playtest shot client-1                         # Read it; take the pixel of a slot or a button
cargo playtest input client-1 "click 400 235" "pointer 450 235" "scroll -3"
cargo playtest shot client-1
cargo playtest input client-1 "key Escape"           # closes the screen
```

`pointer` alone shows a tooltip. `type TEXT` writes into a text field.

## An attack on a mob

```bash
cargo playtest wait client-1 on_ground
cargo playtest cmd server-1 "execute at client_1 run summon pig ~ ~ ~2 {NoAI:1b}"
cargo playtest state client-1 entities 8             # take the id of the pig
cargo playtest input client-1 "look_entity 2" "attack"
cargo playtest cmd server-1 "data get entity @e[type=pig,limit=1] Health"
```

The reply of `attack` names what was hit. `{"attacked":{"kind":"none"}}` or a block means that
the target is too far or behind something.

## HUD and death

```bash
cargo playtest cmd server-1 "gamemode survival client_1" "damage client_1 6"
cargo playtest shot client-1                         # hearts
cargo playtest cmd server-1 "kill client_1"
cargo playtest shot client-1                         # the death screen; take the pixel of Respawn
cargo playtest input client-1 "click 640 425"
cargo playtest wait client-1 on_ground
```

## Parity with vanilla

Same seed, same game mode, same commands, same view; then compare the two pictures.

```bash
cargo playtest start server  --name ours-s   --seed 42 --gamemode creative --wait
cargo playtest start vanilla --name theirs-s --seed 42 --gamemode creative --wait
cargo playtest start client --name ours   --server ours-s   --wait
cargo playtest start client --name theirs --server theirs-s --wait
cargo playtest cmd ours-s "op ours"
cargo playtest cmd theirs-s "op theirs"
for c in ours theirs; do
  cargo playtest input $c "command time set noon" "look 0 20"
  cargo playtest shot $c
done
cargo playtest stop ours theirs ours-s theirs-s
```

- These names are stands: the next start finds the world in `target/runs/<name>/game`, and a
  new `--seed` does not make it again (the reply has a `note`). For a new world delete
  `target/runs/<name>` first, or use no name.
- The first `start vanilla` downloads the server jar. Vanilla needs the Java that
  `assets/minecraft/version.json` names; the development shell has it.

## Two players

```bash
cargo playtest start client --server server-1 --wait   # the next id, for example client-2
cargo playtest cmd server-1 "execute at client_2 run teleport client_2 ~3 ~ ~"
cargo playtest state client-1 entities 8               # the other player has "name":"client_2"
```

## A saved world

```bash
cargo playtest start server --name keep --gamemode creative --wait
cargo playtest start client --name eye --server keep --wait
cargo playtest wait eye on_ground
cargo playtest input eye "look 0 90" "attack"         # breaks the block below; the reply names it
cargo playtest stop eye keep
cargo playtest start server --name keep --wait        # "state":"reused"
cargo playtest start client --name eye --server keep --wait
cargo playtest state eye block X Y Z                  # the block of the reply above
cargo playtest cmd keep "execute if block X Y Z minecraft:air"
cargo playtest stop eye keep
```

- A named server keeps its world in `target/runs/<name>/game/world`. A server without a name
  starts in a new world each time.
- `--world DIR` puts the world where you choose. `DIR` must exist; a relative path is relative
  to the worktree.

## A disconnect

```bash
cargo playtest stop server-1
cargo playtest shot client-1                          # the disconnect screen
cargo playtest stop client-1
```

## A client without our server

```bash
cargo playtest start client                               # the title screen; no --wait: there is no world
cargo playtest start client --address 203.0.113.7:25565   # a server that playtest did not start
```

Such a client still takes `shot`, `key` and `click`.

## A bot

```bash
cargo playtest start client --headless --server server-1 --wait   # the next id, for example client-2
cargo playtest wait client-2 on_ground
cargo playtest input client-2 "hold forward 40" "chat hello"
cargo playtest state client-2 player
```

## A window for the owner

```bash
cargo playtest start client --server server-1 --window
```

The window has no idle limit and keeps its server alive. The owner closes it.

## Settings

```bash
cargo playtest start client --server server-1 --offscreen 1920x1080 --env MCRS_VIEW=12
```

`--env KEY=VALUE` sets a variable of the game, on a server too.
`crates/mcrs_minecraft_client/src/config.rs` reads the `MCRS_*` variables of the client. With
another `--offscreen` size `click` uses the pixels of that size.

## A crash

```bash
cargo playtest list | jq -c '.[] | select(.ended != null and .ended.reason == "exited")'
grep -B5 -A20 panicked target/runs/client-1/log.txt
```
