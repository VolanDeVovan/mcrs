# Pose and eye height: design

Design note for the pose and the eye height of a player. Behaviour comes from
`docs/spec/player-pose.md` (POSE), `docs/spec/entity-physics.md` (PHY), `docs/spec/client-camera.md`
(CCAM) and `docs/spec/client-player-render.md` (CPR).

## 1. Classification of the state

| Value | Kind | Owner |
|-------|------|-------|
| pose of a player | authoritative truth on the server; derived on a client from entity data | the selection system of the server |
| shift key state (`ShiftKey`) | authoritative truth, from `player_input` and `interact` | the packet ingest |
| swim state, fall flying, spin attack, sleep | authoritative truth, each in its own domain | fluids, elytra flight, riptide, beds; none exists on the server yet |
| box, eye height | derived from the position, the pose and the `scale` attribute; never stored | none |
| entity data entries 0 and 6 | a projection of the pose and the flags | `publish_pose`, on `Changed`; `OwnPoseEntries` keeps the last entries sent to the player |
| eye filter of the camera | derived state with history (CCAM-EYE-001) | the camera tick of the client |

## 2. Crate map

| Crate | Layer | Content |
|-------|-------|---------|
| `mcrs_minecraft_pose` (`no_std`) | 3, data | `Pose` with the wire codec (feature `wire`) and a `Component` derive (feature `bevy`); `Dimensions`, `Scaling`; `Pose::player_dimensions` |
| `mcrs_minecraft_physics` | 3, rules | `select_pose(view, &PoseInputs, &mut Scratch) -> Pose`; `tick_player` calls it |
| `mcrs_minecraft_engine_player` | 4 | `Pose` and `ShiftKey` required on a player; the ingest of `player_input` and `interact`; the sets `PoseSystems::{Select, Publish}`; `publish_pose`, the entries 0 and 6 for trackers and for the player |
| `mcrs_minecraft_server` | 7 | `VanillaPlayerPosePlugin` adds `PlayerPosePlugin` (`player_pose.rs`), whose `select_player_poses` calls `select_pose` in `PoseSystems::Select` |
| `mcrs_minecraft_client_world`, `mcrs_minecraft_client` | 7 | `local_motion::eye_height`; the eye filter of the camera; the reach ray of block breaking |
| `mcrs_minecraft_entity_visual`, `mcrs_minecraft_entity_render` | 6 | POSE-REN-001 to POSE-REN-009; the eye height of a remote player from its pose |

Reason for `mcrs_minecraft_pose`: a proxy, a viewer and a world map read the pose and its box (POSE-API-003).
They must not take the physics kernel or the entity registries for that.

## 3. Use cases

| User | Takes | Does not take |
|------|-------|---------------|
| proxy | `mcrs_minecraft_pose` to decode entry 6 | physics, Bevy |
| world map, model viewer | `mcrs_minecraft_pose`, the drawing of POSE-REN | physics, network |
| headless bot | the client without rendering: `select_pose` through `tick_player`, the eye height for its target ray | rendering |
| minigame server | `mcrs_minecraft_engine_player`; a system in `PoseSystems::Select` after the vanilla one replaces the pose (for example, no crawl) | — |
| server with other rules | leaves out `VanillaPlayerPosePlugin` and writes `Pose` itself | the vanilla selection |

## 4. Server tick

1. Ingest: `player_input` and `interact` set `ShiftKey` (POSE-SRV-002). Bit 1 of the shared flags
   is derived from it when the entries are encoded.
2. Movement.
3. `PoseSystems::Select` (in `TickSet::Simulate`): `select_player_poses` calls `select_pose` for
   every player each tick (PHY-BOX-006). It writes `Pose` with `set_if_neq`. User systems run
   after it.
4. `PoseSystems::Publish` (in `TickSet::Project`): `publish_pose` runs on a change of `Pose`,
   `ShiftKey`, `PlayerSprinting` or `Vitals`. It builds the entries 0 and 6 once, pushes them to
   the trackers as `TileEvents` and sends the changed entries to the player (POSE-NET-003).

Not wired yet: `select_player_poses` passes `false` for sleeping, swimming, fall flying, spin
attack and passenger, and `0.0` for the fall distance. Those domains do not exist on the server, so
the server selects only standing, crouching, and the poses that a low ceiling forces.

The box and the eye height are functions of the pose (POSE-SRV-010). Each reader computes them.
Nothing pushes a new box into another state.
