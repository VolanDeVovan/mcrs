---
name: playtest
description: Run the real game from the command line with `cargo playtest` - the mcrs server, a vanilla server and the mcrs client - drive the client, read its state, take a screenshot, look at it, and stop your runs. Load before you report a change to a client, render, GUI, mesh or model crate as done, to check a visible change or a game mechanic on a live server, to compare with vanilla, to run a bot, and when the owner asks to run the client or to see a change. Triggers - playtest, run the client, start the client, launch the game, screenshot, check visually, game mechanic, parity with vanilla, GUI, menu, bot, web client, build-web.
---

# Playtest

A change that a player sees is done when you saw it: run the game, open the screenshot with the
Read tool, and say what is on it. If you did not run it, say so.

## The main run

Run from the root of the worktree, inside the development shell.

```bash
cargo playtest build                                    # as a background command; takes minutes
cargo playtest start server --gamemode creative --wait  # {"id":"server-1",...} when it takes players
cargo playtest start client --server server-1 --wait    # {"id":"client-1",...} when the world is drawn
cargo playtest shot client-1                            # {"path":"target/runs/client-1/screenshots/<n>.png"}
grep -cE "ERROR|panicked" target/runs/client-1/log.txt target/runs/server-1/log.txt
cargo playtest stop client-1 server-1
```

Read the picture at the printed path and describe it: the world is drawn (terrain, sky, not one
colour), the changed element is there and matches the issue, no texture is magenta and black,
no text or GUI part is missing or out of place. A picture costs context only when you Read it,
and the check is not done until you did.

## Rules

- **Build after every code change**, in the background. `start` refuses a binary that is older
  than one of its sources (`stale`) or that `build` did not make (`unstamped`). There is no
  override.
- **Use the ids that `start` prints.** Other sessions work in the same worktree, so your server
  can be `server-3`. The examples of this skill use `server-1` and `client-1`.
- **No `--name` is a clean run. `--name N` is a stand that is reused.** A start under the name
  of a finished run takes its folder again: the world of a server, the options of a client and
  the screenshots stay, the log starts empty. The reply says `"state":"reused"` and shows the
  `previous` start. Read the old log before you start under the name again.
- **Wait, never sleep.** `start --wait` returns when a server is `ready` or a client has
  `world_ready`. `cargo playtest wait ID CONDITION` returns in the tick the condition holds.
- **Start drawing clients one after another**, each with `--wait`. Clients that load at once
  can stall, and the server drops them.
- **Logs are files.** `grep` and `tail` the file `target/runs/<id>/log.txt`. `cmd` prints the
  `line` of its mark in the log: `tail -n +<line> target/runs/<id>/log.txt` shows what the
  server wrote after the command.
- **Stop your own ids, and only those.** With names of one prefix that is
  `cargo playtest stop --prefix P`, and `cargo playtest list --prefix P` shows them. Without
  `--prefix`, `list` shows every run of the worktree. A run also stops after 30 minutes without a command (`--idle DUR` changes it); a client keeps
  its server alive.

## Wait conditions

| Condition | For | Holds when |
| - | - | - |
| `ready` | server, vanilla | the server takes players |
| `joined` | client | the client is in the game |
| `world_ready` | client | the columns around the player are loaded and drawn |
| `on_ground` | client | the own player stands on a block |
| `--log REGEX` | any | the log gets a matching line after the call |

- The timeout is 90 s; `--timeout S` changes it.
- Wait for `world_ready` once, at the join. Later the client can report its meshes as pending
  for a long time: after a respawn wait for `on_ground`, then take the screenshot.
- The player can still fall after the join. Wait for `on_ground` before you aim.
- A headless client reaches `world_ready` when its columns are loaded.

## Facts that cost calls

| Fact | Detail |
| - | - |
| Player name | the id with `_` for `-`: `client-1` plays as `client_1`; `--username U` gives another |
| Commands of a player | need `op` on both servers: `cargo playtest cmd server-1 "op client_1"` after the join |
| Spawn | all players spawn on one point; move them apart with `teleport` |
| `~` in a console command | is relative to 0 0 0, not to a player: write `execute at client_1 run ...` |
| Reach | a survival player hits an entity closer than 3 blocks; summon a target 2 blocks away |
| Yaw and pitch | yaw 0 looks along +z, yaw 90 along -x; pitch 90 looks down |
| Pixel of `click` | the pixel of a screenshot, 1280 x 720, origin top left |
| An argument that starts with `-` | is read as an option unless it is a number: write `block -10 70 1` or `"block -10 70 1"`, never `block "-10 70 1"` |
| Console of the mcrs server | has no `setblock` (use `fill` with one corner twice), `difficulty` and `seed` yet; the reply is `Unknown or incomplete command` |
| Headless client | no picture: `shot`, `key`, `press`, `release`, `pointer`, `click`, `scroll` and `type` fail |
| Item use | the client has none yet: no right click on the world, no block placement, no eating |

## Errors

An error is `{"error":"..."}` on stderr with exit code 1, or 2 for a wrong command line. It says
what to do and names the log file; read the file. These need more than the message:

| Error | Do |
| - | - |
| `X is started, but its wait for ... failed: ...` | the run is alive: read its log, then `stop X` |
| `X did not reach world_ready within 90 s; now: {"ready":...}` | the state shows what is missing; read the client log |
| `the connection to the server is lost` | the server ended or dropped this client: read both logs, take a screenshot, start a new client. `state ID ready` still answers |
| `X lost its guard and its game still runs as pid N` | `kill N` yourself, then start again; a start under the name is refused until then |
| `"reason":"killed"` in the reply of `stop` | the game did not exit within 10 s after TERM |
| `X exited with status N` | the game crashed or closed: `grep -B5 -A20 panicked target/runs/X/log.txt` |

## More

- `references/input.md`: every query of `state` and every action of `input` with its reply.
  Read it before you drive a client beyond a screenshot.
- `references/scenarios.md`: command blocks for a GUI, a menu, an attack on a mob, the HUD and
  death, parity with vanilla, two players, a saved world, a disconnect, a title screen, a bot,
  a window for the owner, settings. Read the one you need.
- `references/web-client.md`: the client in a browser. Read it for a change to the web build.
- `cargo playtest help` and `cargo playtest <command> --help` print every option.
  `tools/mcrs_minecraft_playtest/README.md` says how the tool works inside.
