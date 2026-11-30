# Bevy

The Bevy version is the one in `Cargo.lock`. Answer API questions from its source in
`~/.cargo/registry/src/*/bevy_*-<version>/`, not from memory of older releases.

Traps of 0.20 that memory of earlier releases gets wrong (checked against 0.20.1):

- Buffered events are `Message`s: `MessageReader`, `MessageWriter`, `add_message`,
  `on_message`. Observers take `On<E>`; targeted events derive `EntityEvent`.
- Resources are components on their own entities, marked `IsResource`. `Query<Entity>`,
  `EntityRef` and `EntityMut` queries see them (add `Without<IsResource>`), and a broad
  `EntityMut` query conflicts with every `Res`/`ResMut` in the same system. Inserting a
  resource component on a second entity removes the new value with a warning.
- `Replace`/`on_replace` is `Discard`/`on_discard`; `ComponentHooks` is in `ecs::lifecycle`.
- `NextState::set` always transitions, even to the current state; `set_if_different` does not.
  `OnTransition` has the fields `exited` and `entered`.
- Condition combinators are `and_then`/`or_else`/`nand_then`/`nor_else` or the `*_eager`
  forms; `and`/`or` are gone.
- `ExecutorKind` is gone: `schedule.set_executor(SingleThreadedExecutor::new())`.
- Ambiguity detection defaults to `LogLevel::Ignore`. Simulation schedules are tested with it
  set to `LogLevel::Error`, on the main app and on every `SubApp`, before the first `update()`.
- `Single<D, F>` and `Populated<D, F>` skip the system when nothing (or, for `Single`, more
  than one entity) matches. `Single` needs `D: IterQueryData`.
- `set_max_delta` is on `Time<Virtual>`. `TimeUpdateStrategy::FixedTimesteps(n)` runs `n`
  fixed steps only while `n` steps fit in `max_delta` (250 ms by default).
- Rendering: `PointLight::shadow_maps_enabled`, `bevy::shader::ShaderRef`, material bind
  group 3.
