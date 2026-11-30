# Rust style

What clippy, rustfmt and `xtask` do not check. Panics, `SAFETY` lines, function length,
nesting, comments, the Bevy-free crates and the layers are checked by tools; ownership and
dispatch rules are in `docs/architecture.md`.

## Crates and modules

- A crate is one abstraction, ideally a handful of files. Split a crate when a dependency
  forces it (a part that needs a heavy dependency makes every user of the other parts pay),
  not by topic alone.
- All `.rs` files of a crate sit flat in `src/`. Needing `foo/mod.rs` means the crate is too
  big: make `foo.rs`, `foo_bar.rs`, or split the crate. Older crates with directories move
  when you touch them.
- `lib.rs` and any module with submodules hold only `mod` lines, re-exports and a few lines of
  glue.
- A file is named after its primary item: `EditBox` in `edit_box.rs`. Three primary items are
  three files. About 500 lines is the point to look for a split by meaning.
- One public path per item: private modules with every item re-exported at the root
  (preferred), or public modules and no re-exports.
- A lower crate never depends on a higher one for a helper; move the helper down.
- A new crate gets `[lints] workspace = true`, `[lib] doctest = false`, an entry in
  `[workspace.dependencies]`, and `#![no_std]` + `alloc` or a commit message that names the
  dependency that needs `std`. A crate without Bevy goes in `NO_BEVY_PACKAGES` in
  `xtask/src/checks.rs`.

## Imports

- One module per `use`; never `use a::{b::C, d::E}`. Merge `use` lines of the same module.
- Import types and use them unqualified. Call free functions through their module
  (`mem::swap`, `dim::deliver`), except on a name collision (`io::Error`).
- Scope a trait import locally unless the whole file uses it.
- No glob imports, except `use super::*` in an inline test module, `use Enum::*` inside a
  function that matches on it, `pub use sub::*` in a non-leaf module, and the Bevy preludes.
  No prelude of our own.

## Types and signatures

- An enum instead of a bool parameter when `f(x, true)` does not say what `true` means.
- Named fields instead of tuples: a return of values that are not a pair by nature (`(min,
  max)` can stay) is a struct, and so is a tuple in a table row, a `Vec` or an `Option` on a
  packet.
- No magic values: no `Option<Result<T, ()>>`, `Option<Option<T>>`, `char`/`u8` codes or a
  `bool` field that picks a variant.
- A newtype instead of a type alias when the meaning differs, the type needs its own API, the
  underlying type may change, or the two are easy to mix up.
- Accept `&str`, `&[T]`, `&T`, `Option<&T>`; never `&String`, `&Vec<T>`, `&Box<T>`,
  `&Option<T>`.
- Input that is only iterated is `impl IntoIterator`; return an iterator unless the caller needs
  ownership or random access. `impl Into<T>` only where the call site of a library API matters.
- A trait exists for generics or extension, never to group methods.
- Counters use `checked_*` and return an error, or `wrapping_*` for ids that wrap by design.
- Public errors implement `Display` and `core::error::Error` (short plain English), and are
  `Copy` when possible.
- `#[non_exhaustive]` on a public enum, or a public struct with public fields, that will grow;
  add a constructor when other crates build it. A fixed ontology (`Key`, `ErrorKind`) stays
  exhaustive.
- `#[must_use]` on pure functions and lazy types, not on functions returning `Result`.
- A layer-4 engine is generic over the set the application supplies, with no default that names
  vanilla.

## Naming

- An extension trait ends in `Ext`.
- No abbreviations; single letters only for trivial closures and loop indices.
- A type does not reuse the name of a type its users import from another crate.

## Implementation

- Annotate the variable instead of a turbofish on `into()`, `parse()`, `collect()`.
- Short iterator chains; no chain in a `for` header; no `for_each`.
- Every `assert!` and `debug_assert!` has a message that says why the condition holds.
- Plain code over `macro_rules!`; a macro only for long repeated `From` or trait impls, and it
  never takes a function body as `tt`.
- No `catch_unwind`, no unstable features. `unsafe` only when safe code cannot do the job, in
  its own small module.

## Where helpers live

Search these before writing a helper; `docs/crates.md` maps every crate.

| Need | Crate | Item |
|---|---|---|
| `lerp`, floor division, clamp | `mcrs_minecraft_numeric` | `lerp`, `floor_div`, `clamp_f32` |
| default check for serde | `mcrs_minecraft_core` | `is_default` |
| directions and axes | `mcrs_minecraft_core` | `Direction`, `Axis` |
| block, section, local, column positions | `mcrs_voxel` | `BlockPos`, `SectionPos`, `LocalPos`, `ColumnPos` (the chunk position) |
| resource location parsing | `mcrs_minecraft_resource` | `ResourceLocation::read` |
| var-int | `mcrs_minecraft_wire` | `VarInt` |
| random sources | `mcrs_minecraft_random` | `Random` |
| atomic file write | `mcrs_minecraft_anvil` | `write_atomic` |
