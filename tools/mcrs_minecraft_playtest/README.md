# mcrs_minecraft_playtest

A command line that builds, starts, drives and stops the mcrs server, the pinned vanilla server
and the mcrs client. It is for agents and for people: output is JSON, logs and pictures are
files, and no game outlives its use.

The skill `playtest` (`.agents/skills/playtest/`) says how an agent uses it.

## Use

```
cargo playtest <command>
```

The alias in `.cargo/config.toml` runs the tool from the target directory of the workspace. Run
it from the root of the worktree, the directory with `Cargo.lock`; any other directory is a
usage error.

| Command | Does | Prints |
| - | - | - |
| `build [server] [client]` | release build of the game, both by default | `{"built":[...],"seconds":N}` |
| `start server [--name N] [--wait] [--world DIR] [--seed S] [--gamemode M] [--env K=V]... [--idle DUR]` | starts the mcrs server | `{"id","pid","port","log","screenshots","game","state"}` |
| `start vanilla [--name N] [--wait] [--seed S] [--gamemode M] [--idle DUR]` | starts the pinned vanilla server | the same |
| `start client [--name N] [--wait] [--server ID \| --address HOST:PORT] [--username U] [--offscreen WxH \| --window \| --headless] [--env K=V]... [--idle DUR]` | starts the client | the same |
| `wait ID ready\|joined\|world_ready\|on_ground [--timeout S]` | blocks until the condition holds | `{"line":"..."}` for a server, `"done"` for a client |
| `wait ID --log REGEX [--timeout S]` | blocks until the log gets a matching line | `{"line":"..."}` |
| `cmd ID "command"... [--window MS]` | runs console commands of a server in order | `[{"command","line","reply":[...]}]` |
| `input ID "action"... [--timeout S]` | runs client actions in order, stops at the first error | one reply line for each action |
| `state ID QUERY [--timeout S]` | reads the client | one reply line |
| `shot ID` | takes a screenshot of a client | `{"path":"..."}` |
| `list [--prefix P]` | the runs of this worktree, alive and finished; with `--prefix` only the ids that start with P | `[{"id","kind","port","server","started","alive","ended"}]` |
| `stop [ID...] [--prefix P]` | stops the runs with these ids and every live run whose id starts with `P`; one of the two is required | `[{"id","ended"}]` |

- stdout holds JSON only. An error is `{"error":"..."}` on stderr. The exit code is 0, 1 for an
  error, 2 for a wrong command line.
- `cargo playtest help` and `cargo playtest help <command>` print the usage text, not JSON.
- Nothing is cut short: a log is a file, and `grep`, `tail` and `jq` choose what to read.
- `DUR` is a number with a unit: `90s`, `30m`, `2h`. `0` means no limit.

## Build stamp

`start` runs only a binary that `build` made and whose sources did not change since.

- `build` notes the time before it calls cargo. After a good build it writes
  `target/runs/build.json` with the path of each binary and the time its build started. The
  path comes from the `compiler-artifact` message of cargo.
- `start server` and `start client` read the dep-info file of cargo, `<binary>.d`. It names the
  sources of the binary, also the files of `include_str!`. `.` and `..` in a path are resolved
  as text. A path counts when it is inside the worktree and outside the folder of the binary.
- The binary is stale when a source is missing or has a modification time after the recorded
  start of the build. The same holds for a newer `Cargo.lock`, `rust-toolchain.toml` or
  `.cargo/config.toml`, and for a newer `Cargo.toml` in a folder above a source, up to the
  root. A changed test, document, asset or tool does not count: the game reads assets at run
  time.
- The time of the binary is not used. The workspace sets `checksum-freshness`, so cargo does
  not link again after a file was only touched, and the binary keeps its old time. A new
  `build` records a new start, and the binary is fresh again.
- A stale binary gives the error `stale` with the first 20 paths and their number. No record
  or no dep-info file gives `unstamped`. Both name `cargo playtest build <game>`. There is no
  override.
- A source that a build script reads is not in the dep-info file of the binary, so a change of
  it alone is not seen.
- `build` runs one cargo build for each binary: one call with two `-p` loses the feature
  `control` of the client.

## Runs

```
<worktree>/target/runs/
  build.json
  <id>/
    run.json   log.txt   stdin   lease   lock   console.lock   control.sock   screenshots/   game/
```

- Without `--name` an id is `server-1`, `vanilla-1`, `client-1`: the first number whose folder
  does not exist. Such a run always gets a clean folder.
- `--name` gives a fixed id: at most 16 of `a-z`, `0-9` and `-`. A named run is a stand that
  stays. A name of a live run is an error. A name without a folder makes one. A name of a run
  that lost its guard is an error while the pid of its game in `run.json` is alive (a signal
  0); the error names the pid. A name of a finished run uses its folder again: `game/` with what the game wrote there and
  `screenshots/` stay, `log.txt` starts empty, `run.json` is replaced.
- The reply of `start` has `"state":"new"` or `"state":"reused"`. A reused run also has
  `"previous":{"started","ended","seed","gamemode"}` from the old `run.json`: the options of
  the previous start, not facts about the world. It has a `"note"` when a given `--seed`
  differs from the previous one: a world that the run kept is not made again. There is no note
  for `--gamemode`: vanilla applies a new one to a kept world (`force-gamemode`). Both servers keep the world of a named
  run in `game/`: vanilla always writes one there, and a named mcrs server without `--world`
  gets the world folder `game/world`. An mcrs server without a name and without `--world`
  keeps no world. `start server --world DIR` says `reused` when `DIR` is not empty.
- `game/` is the working directory of the game. `log.txt` is its stdout and stderr; `start`
  sets `NO_COLOR=1`, so the log has no colour codes.
- `stdin` is the console of a server, a FIFO. `control.sock` is the control socket of a client.
  The folder has the mode 0700.
- `run.json` is written by the guard only: at the start, and at the end with
  `ended: {reason, status, at}`. The reason is `exited`, `stopped`, `idle`, or `killed` for a
  game that did not exit within the 10 s after TERM of a stop or an idle stop. It also holds
  the seed, the game mode and whether the id was given with `--name`.
- The times in `run.json` and `list` are local time, `2026-11-29 14:02:11`. They are UTC when
  the local offset cannot be read.
- `start` removes finished runs with a numbered id that are older than 24 hours. It never
  removes a named run.

## Guard

Each run has a guard: the same binary with a hidden command, detached from the terminal. It
does not know what it runs.

- It holds an exclusive lock on `lock` for its whole life. A run is alive when a shared lock on
  that file fails. No command asks whether a pid exists, so a reused pid cannot be taken for a
  run. Two starts with one name at once: the guard that gets the lock runs, the other start
  fails.
- It starts the game in a process group of its own and signals the group, so the children of
  the game end with it.
- Every 500 ms it checks: has the game exited; is `lease` gone; has `lease` changed.
- `lease` is a small file. Each command that names a run writes a new mark into it, at its
  start and at its end, and while it waits for a log line or for the reply of a client. The
  guard resets its idle timer when the content changed. Nothing
  compares clocks of two processes. A run without a change for its idle time (30 minutes) is
  stopped with `ended: idle`.
- A mark is written without creating the file. `stop` deletes `lease`; the guard then sends
  TERM to the group and writes `ended: stopped`. When the game is still there after 10 s, the
  guard sends KILL and writes `ended: killed` with the status 137.
- `stop` with an id that has no run stops the other runs first, prints them, and then fails
  with exit code 1 and the unknown ids. `stop --prefix P` without a live run of that prefix
  prints `[]`.
- The guard of a client writes a mark into the lease of its server on every check. A server
  lives while someone uses it or one of its clients is alive. `stop` of a server does not stop
  its clients: they show the disconnect screen.
- `cargo clean` deletes the leases, so every guard stops its game.

When a run is down, each command says why:

```
{"error":"server-2 was stopped after 30 min idle at 2026-11-29 14:02:11 (log: target/runs/server-2/log.txt); start a new one"}
{"error":"client-1 exited with status 101 at 2026-11-29 14:05:40 (log: target/runs/client-1/log.txt)"}
{"error":"main lost its guard and its game still runs as pid 4211: kill 4211, then start it under the name main again (log: target/runs/main/log.txt)"}
{"error":"server-2 lost its guard and its game, pid 4211, is gone: start a new one (log: target/runs/server-2/log.txt)"}
{"error":"server-3 did not exit within 10 s after TERM and was killed at 2026-11-29 14:07:02 (log: target/runs/server-3/log.txt)"}
```

## Start

- The server gets `BEVY_ASSET_ROOT` (the worktree), `MCRS_PORT` (a free port),
  `MCRS_LAN_ANNOUNCE=0`, and `MCRS_WORLD_SEED` and `MCRS_DEFAULT_GAMEMODE` when given.
  `--world DIR` must exist.
- The client gets `BEVY_ASSET_ROOT`, `MCRS_SERVER`, `MCRS_GAME_DIR`, `MCRS_SCREENSHOT_DIR`,
  `MCRS_USERNAME` (the id with `_` for `-`), `MCRS_OFFSCREEN=1280x720` unless `--window` or
  `--headless` (`--offscreen WxH` gives another size; a width or a height of 0 is a usage
  error), the arguments `--control ../control.sock`, and `--headless` when asked. Without
  `--server` and `--address` it shows its title screen, and `--wait` fails after 90 s: there
  is no world.
- The vanilla server gets `eula.txt` and `server.properties` in `game/`: `online-mode=false`,
  `white-list=false`, `enforce-secure-profile=false`, `spawn-protection=0`, seed `42` and
  `creative` by default. The jar comes from `tools/vanilla-server/run.sh fetch`. Java is
  `$JAVA_HOME/bin/java`, else `java`; a version other than `java_version` of
  `assets/minecraft/version.json` is an error before the start.
- A vanilla operator is made at the console after the player joined: `cmd vanilla-1 "op NAME"`.
- `--env` wins over every variable above.
- `--wait` makes `start` wait after the guard answered: for `ready` of a server or a vanilla
  server, for `world_ready` of a client, with the default timeout of 90 s. Then it prints its
  reply. When the wait fails, the error says that the run is started and what it waited for;
  the run stays alive.

## Wait

| Condition | For | Check |
| - | - | - |
| `ready` | server, vanilla | a log line: `entering Playing state`, or `Done (...)! For help` |
| `joined`, `world_ready`, `on_ground` | client | the request `wait` of the client; the client answers in the tick the condition holds |
| `--log REGEX` | any | a log line written after the call |

- A named condition of the wrong kind of run is an error that lists the conditions.
- When the run ends during a wait or a client request, the error names the reason and the
  path of the log.
- When a client wait times out, the launcher closes the connection, and the error carries the
  `ready` state of the client.
- A client answers a wait with `the connection to the server is lost` when its connection
  ended. It gives the same error to `player`, `target`, `entities`, `block`, `look`, `look_at`,
  `look_entity`, `hold`, `attack`, `slot`, `chat` and `command`; `ready` still answers. A headless client whose first connection was refused never had one: its wait runs
  to the timeout.

## Console

`cmd` appends the line `playtest> <command>` to `log.txt`, then writes the command to the
FIFO. Neither server logs a console command itself, so the mark is what separates the output of
one command from the next. `line` in the reply is the line number of the mark.

`reply` holds the console lines after the mark: for mcrs the text after `mcrs_console: `, for
vanilla the text after `]: ` without `System chat: `. `cmd` collects until no such line came
for 300 ms, at most `--window` (2000 ms) for each command.

One `cmd` call at a time talks to a server: a call holds an exclusive lock on `console.lock`
from its first mark until it has the replies of its last command, and another call waits for
the lock. So a call gets only the replies of its own commands.

## Client requests

The client is built with the feature `control`. Without it there is no control socket and
`--control` ends the client with an error.

- One request line goes in, one JSON line comes out. A line is at most 4096 bytes.
- The client reads one request in each tick, in `FixedUpdate` before the local player tick, so
  a read after an input shows the effect of that input.
- The client serves one connection at a time. A request that waits (`hold`, `attack`, `key`,
  `wait`) keeps it. When the peer closes, the client drops what that peer
  asked for: a request that waits, a request it has not started, and the waits of a `key`
  script, so its keys are released at once. Then it takes the next connection.
- The launcher does not parse requests or replies. It opens one connection for each call,
  retries only the connect while the client has not made its socket yet, sends each line and
  prints each reply as it is. `--timeout` (90 s) covers the whole call.
- `key`, `press`, `release`, `pointer`, `click`, `scroll` and `type` write the input messages of
  Bevy before the input systems of each frame, as the window system writes them. They need a
  primary window: an off-screen client has one of the off-screen size, a headless client has
  none.

`.agents/skills/playtest/references/input.md` lists each request and its reply. The crate
`mcrs_minecraft_client_control` holds the parser `Request` and the reply type `Reply`.

## Limits

- A guard that is killed, with any signal, leaves its game running. The next command says
  `lost its guard`, names the pid and says whether it is alive. A start under the name is
  refused while it is. Nothing kills by pid: kill it yourself. A pid that another process got
  after the game ended counts as alive.
- `stop` signals the process group of the game. A child that ignores TERM can outlive a game
  that exits within the 10 s.
- A game that does not end within the 10 s is killed: `ended.reason` is `killed` and
  `ended.status` is 137.
- Two `shot` calls at the same moment get the same picture.
- The free port is taken with a bind to port 0 and released before the game starts. Two starts
  in the same millisecond can get one port; the second game then fails with a clear log.
- A client with `--window` on a locked macOS screen draws black. An off-screen and a headless
  client do not depend on the screen.
- There is no item use, no inventory slot query, no list of GUI widgets, no picture of the web
  client and no recording.
- Unix only: the guard uses process groups and signals, the console a FIFO and the client a
  Unix socket.

## TODO: RCON

`cmd` over the FIFO and the log is temporary. The reply is not tied to the command: it is
guessed from the position in the log, a prefix and a pause of 300 ms. A slow command loses its
reply, a console line that the server writes for another reason in the same 300 ms is taken as
a reply, and a command without a reply costs the whole `--window`.

The replacement is RCON on both servers: `enable-rcon` in `server.properties` for vanilla, and
an implementation for the mcrs server from a specification `docs/spec/rcon.md` (one command
source for each connection, replies through that source; the open question is how a command
that moved to another dimension reports its end). Then `cmd` speaks RCON, and the FIFO `stdin`
and the reply filter over the log are deleted in the same change. The mark `playtest> ...` in
the log stays.
