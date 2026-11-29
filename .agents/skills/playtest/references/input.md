# Client requests

`cargo playtest state ID QUERY` reads one value. `cargo playtest input ID "ACTION"...` runs
actions in order and stops at the first error. Each request prints one JSON line.

```bash
cargo playtest state client-1 player | jq .player.health
cargo playtest state client-1 entities 8
cargo playtest state client-1 block -10 70 1
cargo playtest input client-1 "look 0 90" "attack" "hold forward,sprint 20"
```

## Queries of `state`

| Query | Reply |
| - | - |
| `ready` | `{"ready":{"joined","placed","terrain","meshing"}}`; `meshing` is `not_rendered`, `pending` or `done` |
| `player` | `{"player":{"x","y","z","yaw","pitch","health","food","game_mode","on_ground","slot"}}`; `null` for a value the client did not receive yet |
| `target` | `{"target":{"kind":...}}`: what the crosshair picks now, `entity`, `block` (with `face`) or `none` |
| `entities [RADIUS]` | `{"entities":[{"id","type","x","y","z","distance","name"}]}`: at most 32, nearest first, without the own player; `name` only for a player; radius 16, at most 128 |
| `block X Y Z` | `{"block":{"x","y","z","block","state"}}` |

## Actions of `input`

Each action answers `"done"` unless the table says otherwise.

| Action | Effect |
| - | - |
| `look YAW PITCH`, `look_at X Y Z`, `look_entity ID` | turns the player; ID is the `id` of `entities` |
| `hold KEYS TICKS` | holds `forward,back,left,right,jump,sneak,sprint`, joined with commas, for 1 to 1200 ticks |
| `attack [TICKS]` | one press of the attack button, held for TICKS ticks (1); answers `{"attacked":{...}}` with the pick at the press, as `target` |
| `slot N` | hotbar slot 0 to 8 |
| `chat TEXT` | sends a chat message of at most 256 characters |
| `command TEXT` | sends a command as the player |
| `key KEYS [FRAMES]` | presses the keys in order, holds them FRAMES frames (1, at most 600), releases them. KEYS are at most 4 names joined with `+`: a letter or a digit (`E`, `1`) or a Bevy `KeyCode` name (`F3`, `Escape`, `Enter`, `Space`, `ShiftLeft`) |
| `press KEYS`, `release KEYS` | a pressed key stays down until `release` or the end of the client |
| `pointer X Y` | moves the pointer to a pixel of the picture |
| `click X Y [left\|right\|middle] [shift]` | moves the pointer, then clicks (left); `shift` holds the left shift key around the click |
| `scroll N` | N wheel notches, -100 to 100, positive away from the user |
| `type TEXT` | types the text, one key press for each character |
| `wait joined\|world_ready\|on_ground` | what `cargo playtest wait` sends |

## Limits

- `"done"` after `chat` and `command` means sent, not accepted. The answer of the server is in
  the chat of the next screenshot. A player without `op` gets `Unknown or incomplete command`.
- `attack` hits what the crosshair picks, not the entity of `look_entity`: a block in front of
  the entity takes the hit, and in creative it breaks. The reply names what was hit. Check the
  effect on the server, for example `data get entity ... Health`.
- With the inventory open `attack` still answers with a pick, but hits nothing. Close the
  screen first.
- Pick a target by its `type` or `name` in `entities`, not by its place in the list.
- A request that waits (`hold`, `attack`, `key`, `wait`) keeps the one connection of the
  client; a second call to the same client waits for it. One call has 90 s (`--timeout S`).
