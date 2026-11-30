# Item stack model

This document describes the item stack model of mcrs: the value types, the read interface, the
comparisons, the crates and the entity form of a live stack. Read it before you change
`mcrs_minecraft_item_component`, `mcrs_minecraft_item_stack`, `mcrs_minecraft_item_table`,
`mcrs_minecraft_engine_item` or a crate that reads a stack.

The rules of behaviour are in `docs/spec/item-stack.md`; this document cites them by id
(`STK-*`).

## Two value types

`ItemTemplate` (`mcrs_minecraft_item_component`) is an item, a count and a raw patch
(STK-TPL-001). It keeps each patch entry that its reader gets (STK-TPL-007), and its derived
`PartialEq` and `Hash` include those entries. A value that holds stacks holds templates:
`BundleContents`, `ChargedProjectiles` and `Container`. Every codec reads and writes templates:
`read_saved`, `write_saved`, `WireStack::read`, `WireStack::write` and their variants.

`ItemStack` (`mcrs_minecraft_item_stack`) wraps a template whose patch is in normal form
(STK-PAT-005). The type makes this true by construction:

- `ItemStack::normalize(template, &prototypes)` makes a stack from a template. It drops each
  entry without effect (STK-PAT-004) and checks nothing else; it does not compare the count with
  the maximum stack size (STK-CNT-002). Custom, undecoded and undecoded-removal entries are kept.
- `set` and `unset` take the prototype table and keep the normal form in the same call
  (STK-PAT-006). A value equal to the prototype's drops out of the patch; a removal of a component
  the prototype lacks is not stored.
- `ItemStack::new(kind, count)` has an empty patch, which is normal for every item.
- `as_template` and `into_template` give the template back without a copy.

`ItemStack` has no `PartialEq`; callers compare with the named comparisons below.

So the decode of each format is one code path: decode a template, then `normalize`. A reader with
no prototype table, such as a proxy or a recorder, stops at the template or at the wire frame.

Why two types: STK-TPL-007 and STK-PAT-005 are different rules for the same shape of data. One
type with a flag would make every operation check it and would let a template with entries
without effect reach a slot. Normalizing only at the edges would make every comparison normalize
first or go through the prototype.

## Prototypes

`Prototype` (`mcrs_minecraft_item_stack/src/prototype.rs`) holds the default components of one
item and a dense slot for each `BuiltinKey`, so a read of the prototype is one index. The trait
`Prototypes` (`prototypes.rs`) maps a `Kind` to its prototype. `[Prototype]` and `ItemTable`
implement it.

`ItemTable` (`mcrs_minecraft_item_table`) bakes the prototypes from the data pack once for each
data load and leaks them, so a prototype is a `'static` borrow. A heavy component holds a
`Cow<'static, _>`, so a stack with an empty patch owns no heap data. `ItemTable` also implements
`NameLookup`, which the codecs use.

The patch is sorted by key, so a read of the patch is a binary search.

## One read interface: `StackView`

```rust
pub trait StackView {
    fn kind(&self) -> Kind;
    fn count(&self) -> u32;
    fn get<T: ItemComponent>(&self) -> Option<&T>;
}
```

`StackWithTable` implements it over a stack (`StackWithTable::new`) or a template
(`StackWithTable::of_template`) and a prototype table: the patch first, then the prototype
(STK-PAT-002). A raw patch and its normal form give the same effective component for each type,
because an entry without effect equals the prototype (STK-PAT-004). So a template needs no
normalization to be read.

`get` gives no component when neither the patch nor the prototype has one. A caller that needs a
neutral value, such as the repair cost, applies it itself. `count` is a `u32` so that a future
value with a count above 99 can implement the trait.

## Named comparisons

No caller compares raw patches.

| Function | Meaning | Rule |
|-|-|-|
| `ItemStack::same_item` | the same item | none |
| `ItemStack::same_components` | the same item and effective components | STK-EQ-001 |
| `ItemStack::exact` | the same item, components and count | STK-EQ-002 |
| `ItemStack::exact_option` | `exact` over two optional stacks | STK-EQ-002 |

Because a stack is in normal form, `same_components` compares the two patches directly. A merge
uses `same_components` and then the rule of its caller (STK-EQ-004). The hashed comparison of a
click is `matches_hashed` (STK-HSH-003).

## Copies and counts

- No `Arc` or `Rc` in a stack, a template or a prototype. A copy of a stack with an empty patch
  does not allocate; `crates/mcrs_minecraft_item_stack/tests/it/item_stack.rs` checks this with
  the counting allocator of `mcrs_test_alloc`.
- `Count` holds `1..=99` (STK-CNT-001). `Count::capacity` gives the limit of a slot from
  `MaxStackSize`. The wire reader rejects a count above 99 (STK-CNT-009).

## Crates

| Crate | Layer | Owns |
|-|-|-|
| `mcrs_minecraft_item_component` | 3 | each component value type, `Builtin`, `BuiltinKey`, `ComponentType`, the `DataComponentType` keys, `Kind`, `Count`, `PatchEntry`, `ItemTemplate`, `Neutral`; `#![no_std]` |
| `mcrs_minecraft_item_stack` | 3 | `ItemStack`, `Prototype`, `Prototypes`, `StackView`, `StackWithTable`, `SlotStack`; the saved codec, the wire codec and frames, the hashed stack |
| `mcrs_minecraft_item_table` | 3 | `ItemTable`, the bake from the data pack, the name tables |
| `mcrs_minecraft_engine_item` | 4 | the entity form of a live stack, its commands and slot holders |

`ItemTemplate`, the patch, `Kind` and `Count` live in the component crate because a nested value
such as `BundleContents` holds templates and a template holds a patch of `Builtin` values: these
types form one cycle and must be in one crate.

## How a packet carries a stack

A packet carries a wire frame of `mcrs_minecraft_item_stack`, not a second typed model:

- `WireStack`: the bytes of one wire stack (STK-NET-001), with checked bounds. Its `Encode` and
  `Decode` need no context.
- `WireStackWithLength`: one wire stack with a length prefix (STK-NET-007). `Decode` checks each
  value with the shape of its type id, inside the length and under the NBT budget; the value must
  fill its length exactly (STK-NET-010).
- `HashedStack`: `Encode` and `Decode` with no context; each type id is checked against
  `DataComponentType`.

`WireStack::write` and `WireStack::read` are the one conversion between a template and the frame,
through a `NameLookup`. The bounds need only the wire shape of each type id (STK-NET-002); a type
without a model gets a shape that only skips its bytes.

Reasons: a proxy, a recorder or a bot decodes packets with no registries; the engine encodes
packets outside the ECS; one stack model stays. A context parameter on packet decode, a typed raw
stack and unresolved entries inside `ItemStack` would each add a second path or an invalid state.

## The entity form of a live stack

A live stack, one in a loaded slot, an item entity or equipment, is an ECS entity in
`mcrs_minecraft_engine_item`. Each effective component that is not neutral is an ECS component.

### State classification

| Stored thing | Class | Owner or writer |
|-|-|-|
| `Kind` | authoritative truth, immutable for the life of the stack | the spawn command |
| `Count` | authoritative truth | a system (`Query<&mut Count>`), `consume`, the commit of a request, `give` |
| item component `T` | authoritative truth | a system (`Query<&mut T>`), `set`, `unset`, `reset` |
| `Removed` | authoritative truth | `set`, `unset`, `reset`, the spawn command |
| `InSlot` | authoritative truth of the placement | the placement commands |
| `Dropped` | authoritative truth of the placement | `drop_at`, `give_or_drop` |
| `Selected` | authoritative truth | the system that reads the input of the holder |
| `Slots` | materialized: the index from a slot number to the stack, with the occupancy | the hooks of `InSlot` |
| `Equipped` | materialized: the stack in the selected slot | one projection system |
| row hash | derived at each read, not stored | none |
| prototype table | materialized from the data pack, immutable after the bake | the bake, once for each data load |
| `Given`, `RequestResult` | temporal fact | the command that did the action |

`Slots` makes "first free slot" and "stack of slot n" one array read. `Equipped` lets a system
filter with `With<Equipped>`; the selected slot changes at the rate of player input, so the
structural change is rare.

### Storage contract and the write rule

A stack entity stores each effective component (STK-PAT-002) as an ECS component, with two
exceptions: a component whose value is the neutral value of its type (`Neutral`) is not stored,
and a component that a patch removed is not stored; for a type with a neutral value the removal
is a bit in `Removed`. Thus:

- `Query<&T>` and `Changed<T>` do not match a stack that has the neutral value of `T`.
- `Effective<T>`, `Stacks` and the free function `effective` give the neutral value for such a
  stack.
- A stored value equal to the neutral value is legal; the merge check (`Stacks::mergeable`,
  `StackRows::mergeable`) and the row hash treat it as absent.

Write in place (`Query<&mut T>`) when the stack stores `T`. Use the command `set` of
`StackCommandsExt` when it may not; `set` then moves the entity to another archetype. Both give
the same merge check, row hash and value form. A system that writes no item data, such as a
network or save system, reads through `Stacks` (`to_value` builds an `ItemStack`).

The engine tracks the rows of each stack in `RowMask`, a `[u64; 4]` with room for 256 component
rows; `Removed` uses the same mask. A stack has `Removed` only when its patch has a removal.

### Writers and invariants

- Placement and structure change through commands only. A system does not insert or remove
  `InSlot`, `Dropped`, `Removed`, `Kind` or `Equipped`.
- A stack has at most one placement: `InSlot` and `Dropped` are never on one entity.
- `Count` is never zero. `consume` of the full count despawns the stack.
- A move (`put_in`, `put_at`, `swap_with`, `drop_at`, a swap of a request) keeps the entity and
  changes placement components only. A merge despawns a source that becomes empty; a split of a
  request spawns one entity. These are the only cases where a stack entity ends or starts.
- The remainder of `give(stack_entity)` keeps its placement. The remainder of `give(value)` is a
  new stack without placement, named by `Given`.
- Item components are registered in the plugin build only (`RegisterError` otherwise).
- A command applies at the next sync point.

`InSlot` is an immutable component with hooks. After each command flush:

1. `Slots::get(i)` of a holder is `Some(stack)` if and only if that stack has `InSlot` with that
   holder and index `i`.
2. An insert into an occupied slot gives the slot to the new stack; the previous stack loses
   `InSlot` and stays alive without placement.
3. An insert that names a slot that does not exist removes the `InSlot` again.
4. An insert of `InSlot` removes `Dropped`, and the reverse.
5. The removal of `Slots`, or the despawn of the holder, despawns its stacks. The despawn of a
   stack clears its slot.

A holder gets new slots through an insert of `Slots`, never by replacing the value in place.

Wrong input never panics: a read on an entity that is not a stack gives `None`; a kind missing
from the table spawns nothing; a slot out of range changes nothing, and a request gives a
`Refusal`; `Count::new(0)` gives `None`; a command on a despawned entity does nothing; bytes that
do not decode give `Err`. The engine reads untyped columns for the merge check, the row hash and
`to_value` with `unsafe`; each block states its condition.

### Known differences from the value model

- The entity form (`row.rs`, `needed`) drops a stored value equal to the neutral value when the
  prototype lacks that component, while `ItemStack::normalize` keeps such an entry. The entity form
  cannot tell an explicit neutral entry from no entry.
- `effective` gives the neutral value for an absent row without a removal, so the entity form reads
  `Some(neutral)` where `StackView::get` reads `None`.

## Planned, not built

- **Live stack form.** Whether a live stack stays an entity or becomes a value in a component of
  its holder is open. A benchmark decides: a hopper scan, an item farm of thousands of merging item
  entities, a chest that loads, opens, changes and saves, and thousands of mobs whose equipment is
  compared with a snapshot; measured by tick time, allocations per tick and memory per stack. The
  answer also closes the two differences above.
- **Change of item.** `ItemStack::with_kind(kind, &table)` changes the item, keeps the patch and
  normalizes it against the new prototype; a transmute command does the same on a stack entity
  without a despawn.
- **Counts above 99.** A public `StackDraft` (a template and a `u32` count) with a `split` into
  normalized stacks of at most a given size (STK-CNT-007, LOOT-OUT-001 of `docs/spec/loot.md`;
  LOOT-MOD-011 of `docs/spec/loot-functions.md` for a count of 0). It replaces the private
  `WorkStack` of `mcrs_minecraft_loot_table`. A trade result above 99 (U6 of the specification) is
  a draft; how a slot or packet receives it needs a rule first.
- **More comparisons.** `exact_ignoring(flags)` and `subset` need a rule in a specification before
  code.
- **`from_template`.** `normalize` followed by the strict validation of STK-TPL-006, for recipe,
  trade and loot results.
- **Views.** A `StackView` over an entity row, without a copy to a value. Predicates, tooltips and
  loot conditions taking `impl StackView` directly, which removes `ComponentHolder` and
  `ItemSubject` of `mcrs_minecraft_predicate`.
- **Snapshots.** A snapshot that cannot borrow its stack keeps a 64-bit digest over the normal
  form; whether a collision is acceptable is stated per snapshot.
- **Codec crates.** The saved codec, the wire codec and the hash move out of
  `mcrs_minecraft_item_stack` into their own crates, each owning its trait, so a proxy builds only
  the wire codec.
- **Removal of the first model.** `ProtoStack` and the component types, `patch.rs`, `stack.rs` and
  `hash_ops.rs` of `mcrs_minecraft_item` go once their last callers move.
