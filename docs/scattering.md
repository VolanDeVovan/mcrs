# Scattering: the footprint scheduler and the feature pipeline

The scheduler that plans work by footprints, and the scattered-object pipeline
that runs under it: features (ore, trees and the rest of the corpus) and, in
the same step loop, structure pieces. Structure placement, layout and the
structure index are in `structures.md`.

`worldgen.md` is the authority on invariants and vocabulary; this document
cites its sections and labels rather than restating them. `heightmap.md` owns
the maps the placement modifiers read.

The version named by `assets/minecraft/version.json` has no
`configured_feature` registry. A `Feature` carries its own configuration, a
`PlacedFeature` refers to it directly, and the corpus folder is
`data/minecraft/worldgen/feature/` of the client jar (235 files) beside
`worldgen/placed_feature/` (273 files). This document uses the names of that
version.

---

## 1. The scattering stage as an object

`worldgen.md` §1 defines the class: a stage whose write footprint leaves the
unit, so that the order in which units are processed is observable (W1) and
therefore part of the definition of the world. §11 defines the object inside
the stage: a placer chain and a generator, seeded from the triple of unit seed,
step number and global object index (F1, F2).

This section states precisely *what* is defined, so that the scheduler in §3
can be checked against it rather than against intuition.

**S1. A scattering stage is a family of per-unit programs plus a rank.** For
each unit `U` there is a program `run(U)` — the sequence of objects, in step
and index order, each drawing from the seed chain of S2 — and there is a total
order `rank` on units that is a pure function of unit coordinates. The world
after the stage is the world before it, with every write of every `run(U)`
applied, and where two writes land on one position the write from the unit of
higher rank is the one that stands. Nothing else is part of the definition: not
the thread that ran a unit, not the moment it ran, not the order in which two
units of unrelated positions ran.

**S2. The seed chain is data from the reference.** The unit seed is the
decoration seed of the column's block origin `(originX, originZ)`: reseed a
Xoroshiro source with the world seed, draw two longs and OR each with 1, and
take `(originX·a + originZ·b) ^ seed`. The wrapper matters: over a Xoroshiro
source a 32-bit draw is the top 32 bits of one Xoroshiro long, and the long
draw composes each long from two such draws, the first shifted up 32 and the
second added sign-extended, so each of the two longs costs two Xoroshiro longs
and is not either of them. `decoration_seed` in
`crates/mcrs_minecraft_worldgen_generator/src/stages.rs` does exactly that,
pinned against the per-chunk stream seeds the structure geometry fixture
records. An object's seed is `decorationSeed + index + 10000·step`, and every
reseed is a fresh 128-bit upgrade of the long. The decoration source is always
Xoroshiro, regardless of the `legacy_random_source` flag of the noise settings.
`XoroshiroRandom::new` performs the same upgrade
(`crates/mcrs_minecraft_random/src/xoroshiro.rs`).

Consequences of S2 that the scheduler must not break: the RNG state does not
carry across objects, so skipping an object that does not belong to the
window's biomes shifts nothing (absent features are skipped, present ones keep
their global index); the chain and the generator share one source, so the draw
order inside an object is part of the definition (§4.2).

**S3. What a program reads is part of the definition too.** An object reads
blocks, heightmaps and biomes, and its draws depend on what it read (a tree
clips its height to the free space above it; an ore vein draws a float per
candidate block when its air-exposure chance is fractional). So the state an
object sees must be pinned as precisely as the seed. This document pins it in
Wn2 (§3.4): a unit sees the window as it stood at the end of the previous rung
plus its own earlier writes in this rung, and never another unit's writes of
the same rung. That is a deliberate divergence from the reference, whose units
see whatever neighbours happened to be decorated first, i.e. the player's route
(§15 of `worldgen.md`, last paragraph).

**S4. The write footprint is a hard bound, not a hint.** Every object's origin
lies in its own column (`in_square` jitters by 0..15 from the column origin;
`count_on_every_layer` and `fixed_placement` do the same), and the reference
refuses any write beyond one column from it. The load checks the first half:
a placed feature whose placement chain can move an origin outside `[−16, 31]`
of the column origin is a load error
(`crates/mcrs_minecraft_worldgen_feature/src/biome_domain.rs`,
`check_feature_domains`). A write outside the footprint is a data error: the
corpus never does it, because the reference would have logged it. A write that
lands outside the window is dropped and asserted in debug builds, never
deferred and never applied later.

**S5. What is observable and what is not.** Observable: every block after the
stage; hence the rank (S1), the seed chain (S2), the read rule (S3), the rung
cuts (§3.2), the draw order inside an object (§4.2), and the object order
inside a unit — the topological sort of F2. Not observable, and therefore free
for the scheduler: which worker runs a unit, when, in what order relative to
units it shares no position with, whether a unit's program ran once or was
re-run after eviction (St1 of `worldgen.md`: a re-run is bit-identical).

**S6. Structures occupy a slot in the same loop and consume none of the
feature numbering.** The reference walks eleven steps (or more if a data pack
has longer lists); in each step it first places the structure starts of that
step with a counter of their own, then the step's features with the sorted
global index. Feature seeds do not depend on the structure counter, so the
feature half produces the same features whether or not a dimension has
structures. `run_column` (`stages.rs`) places the step's structures
(`place_structures`) and then its features (`decorate`), step by step.

---

## 2. Footprints

**What radius a tree needs.** Foliage radius is bounded by the codec at 16,
trunk height at 32 plus two random terms, and the branching placers add
horizontal reach on top. The reference does not bound the tree by its data; it
bounds it by the write radius of the stage, one column, and drops the rest
(S4). A tree reads free space over a `minimum_size` footprint around the trunk
and rewrites leaf distances within its own bounding box, so its read radius is
the same one column. `r_w = r_r = 1`.

**What radius an ore vein needs.** A modern vein spreads `size/8 ≤ 8` blocks
from the origin along a random direction and probes a box a further
`ceil((size/16·2 + 1)/2) ≤ 5` blocks wide, so it reaches at most thirteen
blocks past an origin that lies inside the column: `r_w = 1`. Before placing it
scans the `OCEAN_FLOOR_WG` heightmap over that box, and with a fractional
air-exposure chance it reads six neighbours per candidate: `r_r = 1`.

**Where the reference's radii come from.** Features require terrain at radius
1 and write at radius 1; light requires initialised light at radius 1. Terrain
at radius 1 around features at radius 1 is the twenty-five-column window of one
rung (§3.2). The structure-starts requirement at radius 8 on the same lines is
the dependency §10 of `worldgen.md` rejects, and it is absent here.

**The two heightmap generations.** `WORLD_SURFACE_WG` and `OCEAN_FLOOR_WG` are
the terrain pair: built once when the column is filled and never updated by a
decoration write. The four final maps are updated on every decoration write. So
a placement that names a `_WG` map reads the column as the fill left it, and
one that names a final map reads it with the writes of earlier rungs and of the
column's own earlier objects. The predicates are identical, the contents are
not, and 27 shipped placements read the terrain pair
(`grep -l _WG worldgen/placed_feature/*.json` in the unpacked data pack: the
grass patches, the disks, both lava lakes, glow lichen, bamboo). In the
reference the terrain pair predates carving; here surface and carving run in
one pass and the pair is built after it (`build_terrain_heightmaps` in
`stages.rs`), so where a carver opened the top of a strip a `_WG` read differs
from the reference. `heightmap.md` §4 states the two generations; Wn3 below
carries the maps.

---

## 3. The scheduler

### 3.1 What is truth and what is derived

Every value is classified before it is stored, per the project's ECS rule:

| Value | Category | Owner | Note |
| --- | --- | --- | --- |
| Seed, compiled feature program (§4.3) | truth | the plan build | `DimensionPlan` (`crates/mcrs_minecraft_worldgen_generator/src/dimension_plan.rs`), built per dimension by `build_dimension_plans` (`crates/mcrs_minecraft_vanilla_worldgen/src/dimension_plans.rs`) and handed to the generation stage as a `FillContext` |
| Which columns players want, at which priority | derived from players | the generation stage, at each request | `worldgen.md` §16: never stored |
| A column's ladder stage | derived, but only recoverable by redoing the work | the staging store | an enum value (`Stage` in `crates/mcrs_minecraft_worldgen_generator/src/staging.rs`), not a marker (X10) |
| A filled column, its palettes, its six maps | materialised projection of the seed | the staging store | read by up to nine `Run`s per rung; recomputing is a whole fill |
| A unit's writes of one rung (its deltas) | materialised, temporary | the staging store | consumed by the merges of that rung, then dropped |
| The rank of a unit | pure function | nobody | `rank` in `staging.rs`, computed where compared |

There is one owner for every materialised value: the generation stage of the
world (`crates/mcrs_minecraft_vanilla_worldgen/src/generation_stage.rs`,
`GenerationStage`). It is an `mcrs_engine_link::Stage` driven by a `Link` with
`Placement::Thread`, one thread for each world. It holds the wanted columns
(`priority_index` and the `fresh` queue), the tasks on the `ChunkGen` pool
(`in_flight`) and the staging store
(`crates/mcrs_minecraft_worldgen_generator/src/staging.rs`, `StagingStore`).
Its completion handler (`GenerationStage::finish_stage`) has a branch for each
kind of task. The store is outside the ECS and outside the dimension (X1).

The world and the stage share no data. They exchange messages only:
`GenerationInput` (`Context`, `Want`, `Views`) one way and `GenerationAnswer`
(`mcrs_minecraft_engine_columns`) the other, a delivered column or `None` for
an abandoned one. In the main app the `WorldGeneration` resource holds one link
per world (`crates/mcrs_minecraft_vanilla_worldgen/src/world_generation.rs`).
`ask_world_columns` forwards the columns the dimension cells asked for and
their views after the dimension tick; `deliver_world_columns` takes the answers
in before the next tick, in the order of the column positions, and hands each
to the cells that asked (`DimCells::deliver_generated`). Nothing takes them in
between ticks.

### 3.2 The stage ladder

Every column climbs one ladder. Each step is a separate task on the generation
pool; `GenerationStage::dispatch`
(`crates/mcrs_minecraft_vanilla_worldgen/src/generation_dispatch.rs`) spawns
them.

```
Filled      fill, surface and carving, the terrain pair and the four final
            maps, packed palettes
Run(r)      the column's steps of rung r against its 3×3 window; every
            write, own or ring, into one delta per target column
Merged(r)   the base of rung r plus the nine incoming deltas of rung r,
            applied in rank order; the four final maps rebuilt
Delivered   the top snapshot becomes a stored column and leaves as a
            GenerationAnswer
```

`Filled` is `fill_column` (`stages.rs`). Fills are dispatched in groups of
4×4 columns that share one climate box and one set of aquifer cells
(`fill_group_climate`, `cover_fill_group`). A column found on disk enters as
`Filled` with `ColumnSource::Saved` and is placed at the top of the ladder at
once: it is never run again. `Run` is `run_region`, `Merged` is
`merge_column`, and delivery is `GenerationStage::emit_generated`, which builds
the stored column with its structures, block entities and ticks. Generated
entities are dropped at delivery for now (`structures.md` M7).

**Rungs.** The steps are cut into rungs at fixed step indices
(`RUNG_STARTS` in `crates/mcrs_minecraft_worldgen_generator/src/feature_program.rs`):
`raw_generation`..`strongholds`, `underground_ores`..`fluid_springs`,
`vegetal_decoration`, `top_layer_modification`. A rung with no feature and no
structure in the dimension is dropped, so a dimension has between zero and four
rungs (`FeatureProgram::rungs`). Within a rung the units cannot see each
other's writes (S3); across a cut they can, because rung `r + 1` reads the
merged result of rung `r`. The cuts exist so that a plant can ask whether it
can stand on ground a neighbour's lake dug (`a_plant_never_grows_on_a_lake_a_neighbour_dug` in
`crates/mcrs_minecraft_worldgen_generator/src/tests/rungs.rs`). They are part of the
definition (S5).

**Q1. Dependencies, derived from C2.** With `base(0) = Filled`,
`base(r) = Merged(r − 1)` and `R` rungs:

```
Run(r, U)     requires  base(r)       for every V with |V − U|∞ ≤ 1
Merged(r, U)  requires  Run(r, V)     for every V with |V − U|∞ ≤ 1
Delivered(U)  requires  Merged(R − 1, U)   (Filled when R = 0)
```

Hence `Delivered(U)` requires `Filled` over the square of side `4R + 1` around
`U`: two columns per rung. The fill cost per wanted column at view radius `V`
is `(2V + 1 + 4R)² / (2V + 1)²`, counted, not measured: 1.42 for one rung at
`V = 10`, 3.10 for four. `Owed::reach` in `generation_dispatch.rs` encodes
the same square.

**Q2. No stage waits on a stage of its own kind.** `Run(r, U)` reads only the
base snapshots of rung `r`, which are immutable once produced, and writes only
into memory nobody else holds. `Merged(r, U)` reads only deltas, which are
immutable once produced, and writes only `U`. So two `Run`s never conflict, two
`Merge`s never conflict, and C3 holds without a colouring, a barrier or a lock.
This is form 1 of `worldgen.md` §14 — compute locally, push cross-border output
into a delta queue, apply in a separate phase — chosen over the in-place
colouring for the reason in §3.3.

**Q3. The rank is the colour index, fixed as data.** With `r_w = r_r = 1` the
colouring formula gives `d = 2`, `k = 3` and nine colours;
`rank(U) = (x mod 3)·3 + (z mod 3)` with Euclidean remainders, so that negative
coordinates colour like positive ones. Merging applies the nine writers of a
position in ascending rank, last write standing. Any pure function of the
coordinates would define *a* world; this one keeps the colouring vocabulary
and makes the in-place executor comparable (§6). Changing it is a different
world (§15). No configuration hash exists in the workspace yet; St3 owes one,
and its inputs are fixed here so the first version is complete: the world
version, the data set's content hash, the precision profile, the unit size
(one column), the rank function (Q3), the rung cuts (§3.2) and the read rule
(Wn2). A mismatch on any of them means an untouched unit may not be
regenerated from the seed.

**Q4. The write and the merge are the whole of N1.** In the delta form the
conflict predicate is never evaluated, so the bug N1 describes — dropping one
radius from `d` — cannot occur. What replaces it is the merge-order bug: a
writer applied out of rank, or a delta lost between eviction and merge. §6 is
written against that.

### 3.3 Why not the colouring

An in-place scattering stage needs a colouring, and its barrier is paid at the
maximum unit cost of the batch (N3). There is a second cost, and it is the one
that decides the design here.

In-place execution with the colour order means: `U` may run when every
conflicting unit of lower colour has run. With nine colours and `d = 2`, a unit
of colour 8 waits for its lower-coloured neighbours within two columns; each of
those waits for its own; the chain is strictly decreasing in colour, so it has
at most eight steps, each of at most two columns. Counting the lexicographic
order on `(x mod 3, z mod 3)`: the `x` residue can fall twice, the `z` residue
twice per `x` level, and a fall of a residue is a displacement of `+2` or `−1`;
the reach of a chain is four columns in `x` and sixteen in `z`. A streaming
dispatcher — one that pops the nearest wanted column (`walk_fresh` in
`generation_dispatch.rs`) rather than decorating a closed batch — must
therefore fill and decorate columns up to sixteen away from the view before it
can deliver a column at the edge, and those columns are wanted by nobody. There
is no batch to put a wave barrier around, only a frontier that moves with the
player.

The delta form has no chain. `Run(r, U)` needs nothing of its own rung that has
run, `Merged(r, U)` needs exactly the nine runs around it, and the reach is the
two columns per rung of Q1. The price is S3: a unit cannot see its neighbours'
writes of the same rung, which the reference's units can see when the route
happens to have decorated the neighbour first. Since that visibility is
route-dependent in the reference, it was never part of any reproducible world,
and giving it up loses no parity that was attainable (§15). What it changes in
the picture — trees at a border can interleave with the neighbour's trees, a
lake can cut a neighbour's trunk — the reference also does, on some routes.
The rung cuts give back the visibility that matters most: everything of an
earlier rung is seen.

### 3.4 The window

**Wn1. A window is nine owning snapshots and one private centre.** A `Run`
task receives the nine base snapshots of its 3×3 (`RegionSnapshots`, nine
`Arc<FilledSnapshot>`; X7: an owning snapshot crosses the boundary, never a
key) and a dense buffer for its own column, unpacked from the centre snapshot.
The dense buffer is the per-worker `ColumnBlocks`
(`crates/mcrs_minecraft_worldgen_generator/src/column_blocks.rs`); F7 is
honoured for the centre. Ring reads go through the snapshots' paletted
sections. Whether the ring should be flat too is unmeasured; the ring is read
by the tree's free-space scan and the vein's probe and adjacency tests, and the
count of those reads per column is what decides it. Unpacking eight neighbours
densely would be eight more buffers of 98,304 cells per worker, which T2
argues against without a measurement for it.

**Wn2. The read rule.** A read at position `p` answers, in this order: the
unit's own earlier write to `p` in this rung if there is one, anywhere in the
3×3; else the block of the base snapshot that holds `p`; else, outside the
3×3, air, with a debug assertion. The reference logs a read outside the write
zone as unsafe, so the corpus does not do it; the fixed answer keeps the rule a
pure function should a data pack do it anyway. Own writes in the centre are in
the dense buffer; own writes in the ring are in one map per ring slot, keyed
by cell index (`ColumnRegion` in `stages.rs`).

**Wn3. The window carries six maps per column.** The terrain pair (`SURFACE`,
`SOLID` in the vocabulary of `heightmap.md` §2, answering `WORLD_SURFACE_WG`
and `OCEAN_FLOOR_WG`), frozen at `Filled` and carried unchanged through every
merge; and the four final maps (`heightmap.md` §2), as of the base snapshot for
the ring and **live for the centre**: every write into the centre updates them
by the rule of `heightmap.md` §5 (`ColumnHeightmapSet::apply_write`,
`mcrs_minecraft_heightmap`). A tree write is the cheap "rise" branch; an ore
write replaces stone with ore and moves nothing, which the §7 cut-off of
`heightmap.md` recognises in one predicate comparison; a lake removes blocks
and pays the descent, and lakes are few. After a merge that applied any write
the four final maps are rebuilt once (`build_column_heightmaps`,
`mcrs_minecraft_heightmap`), because a neighbour's delta can raise them too.

**Wn4. The biome set is computed once per `Run`.** F6 asks for once per batch;
here the batch is the unit, and the set is the union of the distinct entries of
every section palette of the nine snapshots (`VoxelPalette::for_each_distinct`,
`crates/mcrs_minecraft_chunk/src/voxel_palette.rs`), intersected with the
biomes the feature program knows. The block-resolution biome query the `biome`
filter needs (F3, Cl4) reads the window's stored palettes; unlike the surface
stage, whose read radius is zero and which must re-evaluate climate, this stage
has the ring in hand.

**Wn5. The writer.** `set(p, state)`: in the centre, store into the dense
buffer, append to the own list and update the live maps; in the ring, insert
into that slot's map, last write standing; outside the 3×3, drop and assert
(S4). Block entities, entities and scheduled ticks are collected the same way.
At the end of the run every slot's writes, the own list included, become one
`ColumnDelta` addressed to that column, tagged with the source's rank
(`ColumnRegion::finish`). The merge applies the nine deltas of a target in
ascending source rank, own delta included, so a higher-ranked neighbour's write
replaces the column's own write to the same cell (S1). Block entities settle
by position the same way, and one whose block no longer carries a block entity
is dropped.

### 3.5 The dispatcher

The queue has a key (`ColumnKey`: squared distance to the nearest player, then
position) and a shape (`GenerationStage::fresh`, a `BTreeSet` popped from the
front, with `priority_index` mapping a column to its key). A wanted column
asks for the top of the ladder.

**Q5. A request names the top of the ladder, and requests propagate by Q1.** A
view that wants column `U` (`ask_world_columns`; `GenerationStage::want`) asks
for `Delivered(U)`; the dispatcher derives what each neighbour owes
(`owed`, `Owed::reach`): `Run` and `Merged` of each rung over the shrinking
squares of Q1 and `Filled` over the whole square, each at the priority of the
column that needs it. The derived requests are computed from the store at
dispatch, never stored (`worldgen.md` §16). A derived request that is already
satisfied or already in flight is a no-op.

**Q6. A task is dispatched only when its inputs are in the store.** Readiness
is checked by scanning the 3×3 of the store on each attempt
(`StagingStore::neighbourhood_reached`): nine lookups in a hash map, cheap
enough not to warrant a per-column dependency counter until a profile says
otherwise. The check runs when a task completes, over the 3×3 that may have
been waiting on it (`touched`), and when a request arrives.

**Q7. The staging store is bounded by the halo, and eviction is safe.**
`GenerationStage::screen` abandons a wanted column that left every view's
`LOADING_RINGS` and answers it with `None`; `GenerationStage::evict_outside_halo`
cancels the tasks and drops the store entries farther than `LOADING_RINGS`
plus two columns per rung from every view. Once a column's rung is merged, the
snapshots and deltas below it are released (`release_merged_below`).
Evicting a column and filling it again later is bit-identical by St1 and costs
one fill. The store holds at most the halo of the views; its size is
unmeasured.

**Q8. Delivery is the only point where a column becomes visible, and nothing
writes into it afterwards.** By Q1, when `U` is delivered every unit that can
write into `U` has run its last rung and its delta has been merged. Light reads
its neighbours at radius one (`SkyFrontier::of`,
`crates/mcrs_minecraft_light_engine/src/epoch.rs`), and every neighbour it can
see is either delivered — and so final — or absent, which the light stage
already treats as "not yet" and repairs when the neighbour arrives
(`crates/mcrs_minecraft_vanilla_light/src/light_stage.rs`). No radius-two
dependency on light is declared.

### 3.6 The single-threaded oracle

The executor that stays in the tests forever (`worldgen.md` §19, list item 2)
is `generate_area`
(`crates/mcrs_minecraft_worldgen_generator/src/generate_area.rs`): the same
three stage functions driven by one thread in a fixed order — fill the region
and its halo, then for each rung run every column and merge every column. It
shares every line with the parallel path except the dispatch. A divergence
between the two is a race — a worker-local cache that leaked across columns, a
snapshot handed out before it was complete, a delta lost between eviction and
merge — and never rounding, because no floating-point path differs between
them.

The oracle is not an in-place sequential decorator. An executor that lets later
units of a rung read earlier units' writes implements a different definition
(S3), and it exists only as the measurement instrument of §6.

---

## 4. The feature pipeline

### 4.1 Assets

Two registries, both type-dispatched, both ordinary serde, both in
`crates/mcrs_minecraft_worldgen_feature/src/proto.rs`.

`worldgen/feature/<id>.json` is a `Feature`: a `type` field and the fields of
that type (the 58 registered types are listed in the registry; the corpus uses
47 of them, `tree` 45 times, `simple_block` 37, `ore` 30, `random_selector`
21). In Rust that is one enum dispatched on `type`. An unknown type is a load
error, as a mismatch with the targeted version always is.

`worldgen/placed_feature/<id>.json` is a `PlacedFeature`: `feature` and
`placement`. `feature` is a `Holder<Feature>`: either an id or an inline
`Feature`, and so is every placed-feature reference inside a selector feature
(`trees_plains` in the corpus inlines two and references one). That is the
either-form of `worldgen.md`'s serde section: a hand-written `Deserialize` with
a symmetric `Serialize`, so the shape round-trips unchanged. `placement` is a
list of `PlacementModifier`
(`crates/mcrs_minecraft_worldgen_feature/src/placement.rs`), a tagged enum
over the eighteen registered types (the corpus uses fifteen, `biome` 211
times, `count` 201, `in_square` 198, `block_predicate_filter` 155, `heightmap`
111).

Nested shapes the two registries pull in:

| Shape | Where |
| --- | --- |
| `IntProvider`, `HeightProvider`, `VerticalAnchor` | `mcrs_minecraft_value_provider` |
| `BlockState` (name or name plus properties), `BlockPredicate` (sixteen types), `BlockStateProvider` | `mcrs_minecraft_block_predicate` |
| `RuleTest` (`predicate_type`-tagged, ten types) | `mcrs_minecraft_worldgen_feature/src/rule_test.rs` |
| `TrunkPlacer` (ten), `FoliagePlacer` (twelve), `TreeDecorator` (eleven), `FeatureSize` (two), `RootPlacer` (one) | `mcrs_minecraft_worldgen_feature/src/tree.rs` |

Where the type of a value depends on a sibling — every one of the shapes above
— the tag is a field of the same object and no `DeserializeSeed` is needed. The
seed case of `worldgen.md` (a map key choosing the value's type) does not occur
in these registries.

**Fe1. Validate at plan build, never at run.** The protos keep ids;
resolution to indices, `VoxelId`s and tag masks happens once, when
`build_dimension_plans` runs at `OnEnter(AppState::Playing)`:
`WorldTables::build` gathers the registries
(`crates/mcrs_minecraft_worldgen_generator/src/world_tables.rs`) and
`DimensionPlan::build` compiles the feature program of each dimension
(`FeatureProgram::build`). The result is immutable and shared with the
generation stage through `FillContext`. Every range the reference's codecs
enforce is enforced: `count` 0..4096, ore `size` 0..64 and the air-exposure
chance 0..1, foliage radius 0..16, offsets −16..16, environment-scan steps
1..32. An id that resolves to nothing — a feature a biome names, a block a
provider names, a tag a rule test names — is a plan error naming the asset
(`PlanError::FeatureSteps`, `PlanError::FeatureProgram`), and the server
exits.

A biome's step list (`BiomeFile::features`,
`crates/mcrs_minecraft_biome_file/src/lib.rs`) is a holder set per step:
either a `#tag` of placed features or a list of ids. The shipped corpus uses
ids only and ships no `tags/worldgen/placed_feature/`. A tag expands to its
entries in the tag file's order (`build_feature_steps`,
`crates/mcrs_minecraft_worldgen_feature/src/compile.rs`).

**Fe2. Loading goes through the registry loader.** `feature`,
`placed_feature` and the other worldgen registries are declared once with
`Declaration::data` (`crates/mcrs_minecraft_worldgen/src/registries.rs`,
`add_vanilla_worldgen`). The loader reads every file of each registry folder,
so no dependency walk is needed and a reference between registries is an id
joined at plan build. The compiled forms are `CompiledPlacedFeature`
(`compile.rs`) and `FeatureProgram`
(`crates/mcrs_minecraft_worldgen_generator/src/feature_program.rs`), whose
chains are `Modifier` lists (`mcrs_minecraft_worldgen_feature::placer`) and
whose generators are `Generator` values; the placing code is in
`mcrs_minecraft_worldgen_feature_place`.

**Fe3. Beta's populate step is one feature.** Beta draws every object of a
chunk's populate step from one `LegacyRandom` seeded per chunk
(`beta_chunk_seed`), in the order the step walk fixes, and where that stream
stands when an object starts depends on what the objects before it read: clay
spends its vein draws only where it finds water. A placed feature is seeded
from the decoration seed, its step and its index alone, so no split into one
placed feature per object reproduces that stream. The step is therefore one
feature type, `mcrs:beta_populate`, which every `beta_*` biome lists and the
`Run` of §3.2 runs like any other feature; it seeds its own stream and ignores
the source its step hands it. Its table stays Beta code, and its veins cross
column borders as Beta's did.

### 4.2 The modifier chain

The reference's placer is an explicit stack machine: a stack of positions with
the index of the modifier that should consume each; the origin is pushed with
index 0; the loop pops, runs one modifier, and pushes that modifier's outputs
**in reverse** so they pop in emission order; outputs of the last modifier go
to the generator. The random source is shared by every modifier and by the
generator, so the traversal order fixes the draw order and is part of the
definition (S5). An empty chain runs the generator at the origin directly.

**Fe4. The chain is compiled to an enum and driven by reused stacks.** One
`Vec<Modifier>` per placed feature, no boxing, no recursion; one
`PlacerScratch` per worker
(`crates/mcrs_minecraft_worldgen_feature/src/placer/mod.rs`) with the
position stack, the index stack and the output buffer, cleared between objects
and never reallocated in steady state (F5). The traversal is the reference's,
reverse push included; a placer that processed outputs in emission order
without reversing would draw in a different order and place a different world.

What each modifier reads, so that its footprint is known before it runs:

| Modifier | Reads | Draws |
| --- | --- | --- |
| `count`, `noise_based_count`, `noise_threshold_count`, `count_on_every_layer` | the count provider; the two noise variants sample a simplex noise with the fixed seed 2345 that no world seed enters; the layer variant reads `MOTION_BLOCKING` and descends through blocks per layer | count, then per-layer jitter |
| `in_square` | nothing | two |
| `height_range` | the height provider against the dimension extent | the provider's |
| `heightmap` | one map at the origin's strip; which generation, per Wn3 | none |
| `surface_water_depth_filter` | `OCEAN_FLOOR` and `WORLD_SURFACE` at the strip | none |
| `surface_relative_threshold_filter` | one map at the strip | none |
| `block_predicate_filter` | blocks around the origin through a `BlockPredicate`; `would_survive` is four tag rules by block family, §5.2 | a `random_*` rule test draws |
| `environment_scan` | a vertical run of blocks, at most 32 | none |
| `biome` | the block-resolution biome at the origin, then the biome's feature set | none |
| `rarity_filter`, `random_chance` | nothing | one float |
| `offset` | nothing | three |
| `randomly_selected` | one of its sub-modifiers | one, then the sub-modifier's |
| `fixed_placement` | the origin's column | none |
| `cuboid` | nothing | the two size providers |

Every read above is inside the origin's column or within one column of it,
which is the `r_r = 1` of §2.

**Fe5. The step loop is the reference's.** For each step of the rung: the
structure slot — the starts of that step reaching the column (`structures.md`
M5); then the features of this step present in the window's biomes, ascending
by global index, each reseeded by S2 and placed with the biome check.

### 4.3 The topological sort

F2 prescribes copying the algorithm, and this section says which parts. Input:
the biome source's possible biomes in the source's own order, and per biome its
list of step lists. `build_features_per_step`
(`crates/mcrs_minecraft_worldgen_feature/src/sort.rs`) implements it.

1. Assign each distinct placed feature an index in order of first encounter,
   walking biomes in input order and steps in order. Identity is entry
   identity: two biomes naming the same registry entry share one vertex, two
   inline copies of the same shape are two vertices.
2. Vertices are `(step, index, feature)` ordered by step then index; the edge
   map is ordered the same way, and each biome's list contributes the edges
   `feature[i] → feature[i+1]` within its own list, with every vertex present
   even when it has no successor.
3. Depth-first search over the edge map's key order, with the three-set
   colouring: a vertex is emitted after its successors, in post-order; a back
   edge is a cycle. The emitted list is reversed.
4. The result is split by step, keeping the sorted order within each step; a
   feature's position in its step's list is the `index` of S2.

A cycle is a plan error naming the biomes involved (the reference's reduction
loop is diagnostics, not recovery).

**Fe6. The sort output belongs to the dimension.** The possible biomes differ
per biome source, so the sorted lists are part of each dimension's
`FeatureProgram`, beside its carver table (`CarverBiomeTable`,
`crates/mcrs_minecraft_worldgen_generator/src/modern_carvers.rs`) and its
router. Per step: the sorted list of compiled placed features. Per biome: a bit
set over each step's list saying which of the step's features the biome
carries — the union across the window's biomes is the set of features the step
runs, and the per-biome test is what the `biome` filter asks. The set is
derived from the registries at plan build, so a data pack that adds a feature
to a biome is picked up without a code change.

**Fe7. The order of possible biomes is part of the definition for every biome
source.** The reference takes the distinct biomes in order of first appearance
in the parameter list; the in-repo overworld and nether lists keep that order
(`crates/mcrs_minecraft_biome/src/overworld_preset.rs`). The other sources
(`crates/mcrs_minecraft_biome/src/source.rs`, `BiomeSource`): `Fixed` is one
biome; `TheEnd` is the five end biomes in the reference's order; `Beta` is the
eleven land biomes in `BetaLandBiome` discriminant order; Beta has no ocean
biome. The Beta order is ours to fix, since the reference has no such source;
it is fixed here and covered by the configuration hash (Q3).

### 4.4 Block access from an object

Objects see the window through one reader and one writer (Wn2, Wn5), with
world-absolute coordinates, through the `WorldGenVolume` trait
(`crates/mcrs_minecraft_worldgen_feature/src/placer/mod.rs`) that
`ColumnRegion` implements. Beyond blocks a generator needs: the six maps of
Wn3, the block-resolution biome (Wn4), the dimension extent, the block tags
resolved to masks at plan build, block entities and scheduled ticks, and the
property-transition tables a tree needs to rewrite a leaf's `distance` — a
state-to-state map per block built at plan build from the block definitions
(`WorldStates`, `crates/mcrs_minecraft_worldgen_feature/src/placer/states.rs`).

---

## 5. The first two consumers

### 5.1 Ore on the modern path

`ore` is 30 features and `scattered_ore` two; their placements are `count`,
`in_square`, `height_range` (uniform or trapezoid over anchors), `biome`, and
sometimes `rarity_filter`, as in `ore_coal_upper` and `ore_diamond` in the
corpus. From the assets a vein needs:

- `targets`: a list of `{target: RuleTest, state: BlockState}`. The corpus's
  rule tests are `tag_match` over `stone_ore_replaceables`,
  `deepslate_ore_replaceables` and `height_specific_ore_replaceables`,
  `height_match` on `y`, and `any_of`, `all_of`, `not` over them — resolved to
  tag masks and ranges at plan build.
- `size` 0..64 and `discard_chance_on_air_exposure` 0..1.

From the window it reads the terrain `OCEAN_FLOOR_WG` map over its probe box
(the box reaches the ring), the block at every candidate, and six neighbours
per candidate when the chance is fractional.

The algorithm: `size` sphere centres interpolated along the segment with one
double drawn each, the pairwise cull of a smaller sphere inside a larger one,
and a per-box `tested` bit set that visits every position once across spheres.
The bit set is not an optimisation: with a fractional air-exposure chance every
visited candidate draws a float, so visiting a position twice draws twice.

The Beta ore port (`crates/mcrs_minecraft_worldgen_feature_place/src/ore_beta.rs`,
`OreConfig`) is the Beta algorithm — no cull, no bit set, no probe, `+2` on
the vertical endpoints. The modern vein is a second function beside it
(`ore_modern.rs`), not a flag on the first: the loop structure differs, and
little more than the vertical offset convention is shared.

### 5.2 Trees

`tree` is 45 features; `trees_plains` in the corpus is a `random_selector` over
`oak_bees_005`, `fancy_oak_bees_005` and `fallen_oak_tree`, placed with `count`
over a weighted list, `in_square`, `surface_water_depth_filter`,
`heightmap: OCEAN_FLOOR`, `block_predicate_filter: would_survive oak_sapling`,
`biome`. From the assets a tree needs:

- `trunk_placer`: all ten types in the corpus (`straight` 19, `fancy` 6,
  `poplar` 6, `dark_oak` 5, `giant`, `cherry`, `upwards_branching` 2 each,
  `bending`, `forking`, `mega_jungle` 1 each).
- `foliage_placer`: twelve types in the corpus, `blob` 16 and `fancy`,
  `poplar` 6 each at the top.
- `trunk_provider`, `foliage_provider`, `below_trunk_provider`: state
  providers, `simple_state_provider` mostly, `rule_based_state_provider` with
  a block predicate for the dirt under a trunk (`oak` in the corpus).
- `minimum_size`: `two_layers_feature_size` or `three_layers_feature_size`.
- `decorators`: `place_on_ground` 20, `beehive` 16, `shelf_mushroom` 6,
  `leave_vine` 5, and six rarer ones. `beehive` places a bee nest and then, if
  the level hands back a block entity, draws `2 + nextInt(2)` occupants with
  `nextInt(599)` each. The draws sit inside that block-entity branch, so a
  level without block entities would also skip them and shift every later
  draw; the window holds block entities, so the draws always happen.
- `ignore_vines`, `root_placer` (mangrove only).

From the window it reads free space (air or the `replaceable_by_trees` tag)
over the `minimum_size` footprint up to the tree's height, vines when not
ignored, the block under a sapling for `would_survive`, and its own bounding
box during the leaf-distance pass. It writes logs, leaves with `distance` and
`persistent`, roots, and the decorators' blocks.

**`would_survive` is four rules over tags.** The corpus tests thirteen states
through it; at the targeted version each one's survival test is a tag test
plus a shape, and the tags are in the data pack
(`data/minecraft/tags/block/supports_*.json`):

| States | Rule |
| --- | --- |
| the ten saplings, `firefly_bush` | the block below is in `supports_vegetation` |
| `sugar_cane` | below is sugar cane; or below is in `supports_sugar_cane` and one of its four horizontal neighbours is in `supports_sugar_cane_adjacently` as a block or as a fluid |
| `cactus` | no horizontal neighbour is solid or lava; below is cactus or in `supports_cactus`; above is not liquid |
| `mangrove_propagule` | below is in `supports_mangrove_propagule`; the hanging form tests `supports_hanging_mangrove_propagule` above |

The shapes are code, keyed by block family at plan build
(`FeatureProgram::would_survive`); the tags are data. A `would_survive` naming
a state outside these families is a plan error with the state's name (Fe1),
and a fifth shape is added when a data pack needs it. "Solid" and "liquid"
come from the block definitions.

The reference records every write of a tree in four sets and runs the
leaf-distance pass over their bounding box afterwards. That pass reads the
leaves of other trees inside the box and lowers their `distance`; under Wn2 it
reads the base snapshots of the ring, which hold the leaves of earlier rungs
only, and the own-column leaves it wrote itself. Then it asks the level to
update shapes on every face of the written shape (the shape update on each face
cell and its outward neighbour). For leaves that is one more distance
recomputation from the neighbour. Live-world block updates inside a feature are
not reproduced: the tree's own pass already recomputes every leaf it wrote.

---

## 6. Verification

Bit for bit against the reference, where the reference computes without a
world — each fixture is a dump from `tools/vanilla-oracle` and carries the
world version of `assets/minecraft/version.json`:

- the sort, per shipped biome source
  (`crates/mcrs_minecraft_worldgen_feature/tests/it/feature_sort.rs`);
- ore geometry over a flat all-stone array
  (`crates/mcrs_minecraft_worldgen_feature_place/tests/it/ore_vein_parity.rs`);
- tree geometry, through the oracle's stub level
  (`crates/mcrs_minecraft_worldgen_feature_place/tests/it/tree_geometry_parity.rs`).

Decorated chunks of a real world are not attainable (§15 of `worldgen.md`,
S3): a dump taken from a running server is a dump of one route.

Structurally: every shipped `feature` and `placed_feature` round-trips to an
equal JSON value, every id every biome names resolves at plan build, and the
set of feature types with no generator is a census over the assets pinned by
name (`crates/mcrs_minecraft_worldgen_generator/src/tests/corpus_generators.rs`).

The race and the merge: the oracle of §3.6 against the parallel stage over a
region, decoded blocks compared bit for bit, through every order the definition
says is unobservable (S5) — in-flight limits, request orders, batch sizes,
forced evictions (`assert_region_agrees` in
`crates/mcrs_minecraft_vanilla_worldgen/src/generation_tests.rs`, over the
fixtures of `crates/mcrs_minecraft_worldgen_generator/src/tests/ladder.rs`).

How far Wn2 sits from an in-place sequential executor over the same region is
not yet measured.
