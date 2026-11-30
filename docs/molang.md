# Molang: compiler and runtime

This note describes `mcrs_molang` and `mcrs_molang_wgsl`. They parse, compile and evaluate
Molang for every host in mcrs: block definitions, block entity models, client entities, render
controllers and the GPU pose. The language is stated in `docs/spec/molang.md`. This note states
how mcrs executes it.

## 1. Goals and limits

- One implementation for every host, block conditions included.
- Modern semantics only. A versioned expression with a `version` below 7 compiles with the
  modern rules and gives the warning `OldMolangVersion`. The crate does not emulate old versions.
- No expression text survives into a frame. Every expression is compiled at load.
- One program serves many entities. The batch VM runs one program for a block of lanes.
- `#![no_std]` with `alloc`. No JIT, no `unsafe`, no platform code, no `dyn`, no `Arc`.
- A channel that only reads GPU inputs runs on the GPU (section 8).

Workload facts from the pinned Bedrock vanilla packs, `bedrock-samples` `1.26.60.5`
(`docs/molang-corpus.md`):

- 40,006 occurrences reduce to 5,011 distinct expressions. 32,814 occurrences are JSON numbers
  or Booleans, and 99.8% of keyframe values are numbers.
- 39,709 of 39,990 parsed occurrences are simple expressions. The p99 size of a distinct
  expression is 65 tokens and 31 AST nodes. The largest is one `pre_animation` script with
  176 statements and 4,626 tokens.
- The packs have no `loop`, no `for_each`, no `break` and no `continue`. 11 expressions use
  `->` (13 uses), always with `c.other` or `c.owning_entity` on the left side.
- Four queries have 39% of the query uses. 293 of 307 calls with arguments have only literal
  arguments.
- The rate classes of the 7,176 text expressions: `Constant` 13.7%, `Load` 18.5%, `Frame`
  0.1%, `EntityTick` 16.4%, `EntityFrame` 32.0%, `AnimationFrame` 19.3%. In bone channels, 93%
  of text expressions need a value in each frame, and 55.7% are `AnimationFrame`. In render
  controllers, 73.1% are `Load`.
- `math.random` occurs in 10.4% of text expressions, nearly all in particles.

## 2. Crates

| Crate | Content | Depends on |
|---|---|---|
| `mcrs_molang` | lexer, parser, IR, passes, bytecode, scalar VM, batch VM, math library, channel classification | no game crate |
| `mcrs_molang_wgsl` | lowering of a `PureProgram` to WGSL, the WGSL math library `LIBRARY` | `mcrs_molang` |

The core crate knows no query. A host implements `QueryHost` and resolves each query name at
compile time:

- `mcrs_minecraft_block` (`BlockQueries`) resolves `query.block_state`.
- The entity hosts (`mcrs_minecraft_entity_animation`, `mcrs_minecraft_entity_render`,
  `mcrs_minecraft_render_controller`) declare the entity queries of
  `docs/spec/molang-queries.md` in a `QueryRegistry`.

`mcrs_molang_wgsl` is a separate crate because its GPU tests need `wgpu` and `naga`.

## 3. Pipeline and public API

```
Source ─► text ─parse─► Syntax (spans)
       ─lower(layout, host, options)─► IR (typed, rated)
       ─optimize (if options.optimize)─► IR
       ─► constant result? Expression::Constant : Expression::Program(emit)
                                                   ├─► ScalarVm / BatchVm
                                                   └─classify─► PureProgram ─► WGSL
```

- `compile(source, layout, host, options) -> Result<Compiled, Vec<Diagnostic>>` takes a
  `Source`: `Number`, `Bool`, `Text`, `ScriptArray`, `Versioned` or `Other`. A number or a
  Boolean compiles to a constant with no parse. `compile_text` takes the text directly.
- `Compiled` holds the `Expression` and the `Warning`s.
- `Expression` is `Constant(Value)` or `Program(Program)`. `Expression::evaluate` runs it
  with a `ScalarVm`. `rate()` and `output()` give its rate class and its `ValueType`.
- `CompileOptions` holds the `Milestone`, the `optimize` flag (on by default) and an optional
  `ResourceSet` that resolves `geometry.*`, `material.*`, `texture.*` and resource arrays.
- `Program::accesses()` gives the `Accesses`: the variables read and written and the query
  slots read. A host finds the inputs of a script without a second parse, and skips a script
  whose inputs did not change (CENT-SCR-006).

Every stage is a pure function of its inputs. A hot reload compiles the changed pack again.

## 4. Front end

- The tokens and the grammar are MOL-LEX and MOL-SYN of `docs/spec/molang.md`. Every syntax
  node carries a byte `Span` into the source text.
- The parser records diagnostics with spans. `compile` returns all diagnostics of an
  expression together; each has an `ErrorKind`.
- `loop`, `for_each`, `break`, `continue`, `->`, struct variables (`v.a.b`) and the random
  functions of `math` parse, and lowering rejects them with `ErrorKind::Unsupported` and a
  message that names the construct. A query or a math function of a later `Milestone` is
  rejected the same way.
- A client entity gives `initialize` and `pre_animation` as arrays of strings. One brace block
  can open in one entry and close in a later one, so `Source::ScriptArray` joins the entries
  with no text between them (MOL-LOAD-002) and parses the result as one program.

## 5. Storage

### 5.1 Variables

- `VariableLayout` gives each `variable.*` name of a host type a dense `VariableSlot`: an index
  in one of two banks, `Number` (`f32`) or `Bits` (`u64`, for strings and resources).
  Compilation declares the names it meets; a name with two types is a `TypeConflict`.
- `Variables` holds the values of one subject in layout order, with an "is set" bit per slot.
  A read of a clear slot is a missing value: it gives 0, and on the left side of `??` it
  selects the right side. A write sets the bit.
- `BatchVariables<N>` holds the same columns for `N` lanes.

### 5.2 Other storage

| Storage | Lifetime | Index |
|---|---|---|
| `temp.*` | one run of a program | an IR value; no memory slot |
| `context.*` | one call site of the host | a `QuerySlot`, from `QueryHost::resolve_context` |
| query | sampled by the host before a run | `QuerySlot` into `QueryValues` / `BatchQueries<N>` |
| `this` | one bone channel | `Subject::this` |

A `Subject` bundles the variables, the query values and `this` for one run of the scalar VM.
`BatchSubjects<N>` does the same for a block of lanes.

### 5.3 Block hosts

A block host has no variables. `query.block_state('<name>')` with a literal name resolves to the
slot of property `<name>` at compile time. A name that the block does not have is a compile
error, and so is a comparison with a literal outside the domain of the property
(`QueryHost::check_comparison`).

## 6. IR, rates and passes

The IR is typed values in nested regions. `Op` covers constants, `This`, `Query`, `LoadVar`,
`StoreVar`, the missing-value tests and markers used by `??`, unary, binary and ternary math,
string and resource comparison by bits, `Select`, `Table` (a lookup into a resource array),
`If` with two regions and their results, and `Return`. `&&`, `||`, `?:`, `?` without else and
`??` lower to `If`, so their right sides stay lazy.

Value types (`ValueType`): `Number` (`f32`; Booleans are `0.0` and `1.0`), `String` (64-bit
`string_hash` of the text; only `==` and `!=`) and `Resource` (`ResourceKind` and a `u32` id).

Each value has a `Rate`. The rate of a value is the highest rate of its operands; a query
declares its rate; the rate of a program is the rate of its result.

| Rate | The value is fixed for | Examples |
|---|---|---|
| `Constant` | always | literals, folded math |
| `Load` | one pack load and one host key | block properties of one state, resources, literal query arguments |
| `Frame` | one frame, for all entities | partial tick, time of day |
| `EntityTick` | one client tick of one entity | `is_baby`, `variant`, synced data |
| `EntityFrame` | one frame of one entity | `life_time`, head rotations |
| `AnimationFrame` | one frame of one animation instance | `anim_time`, `this` |

The host uses the rate to schedule a program: a `Load` program runs once per host key, an
`EntityTick` program once per tick. The time of an entity is one clock, `C = age + pt`
(`docs/entity-render.md`, section 4.2).

`optimize` runs three passes. The program without passes is the reference: a pass must keep
every result bit for bit, NaN, ±∞ and −0 included.

1. Value numbering over the regions, with constant folding, folding of a `Select` or `Table`
   with a constant index, and the exact identities `x*1`, `x/1`, `1*x`, `x+(-0)`, `-0+x`, `x-0`.
   A variable load is numbered per write epoch, so a load after a store is not merged.
2. Select formation: an `If` whose arms are pure and cheap becomes a `Select`.
3. Dead value removal.

Forbidden rewrites: `x*0 → 0` and `x-x → 0` (NaN and ∞), `x+0 → x` (`-0 + 0` is `+0`),
reassociation, FMA contraction, and eager evaluation of an arm with an effect.

## 7. Execution

### 7.1 Bytecode

`emit` writes a register program. `Program` holds the instructions, a span per instruction, the
counts of number registers (`f32`) and bits registers (`u64`), the resource tables, the output
type, the rate and the `Accesses`. Control flow is structured: `If`, `Else`, `EndIf`.

### 7.2 Scalar VM

`ScalarVm::run(program, subject)` runs one program for one subject. It is the reference for the
tests and the executor that every host uses today. The VM keeps its registers between runs, so
a host keeps one VM and reuses it.

### 7.3 Batch VM

`BatchVm<N>` runs one program for `N` lanes. `run` takes the first `subjects.lanes` lanes;
`run_masked` takes a mask of active lanes. An inactive lane keeps its variables and gives no
result. The output is `BatchOutput::Numbers` or `BatchOutput::Bits`.

- A register is a column `[f32; N]` or `[u64; N]`.
- Both arms of a `Select` are computed and selected by mask. An `If` runs its arms under lane
  masks.
- The batch VM gives the same bits as the scalar VM. Both call one implementation of each math
  function in `math.rs`.

The benchmarks and tests use 64 and 256 lanes. No host uses the batch VM yet.

### 7.4 Random

`math.random`, `math.random_integer`, `math.die_roll` and `math.die_roll_integer` are rejected
at lowering. When they are added, they follow MOL-RAND-001: one stream per subject seeded by
the network id of the entity, draws in source order, no folding or merging, CPU only.

## 8. GPU channels

### 8.1 Classification

`Expression::classify(gpu_input)` gives a bone channel a `ChannelClass`. The closure gives the
`InputRange` of each query slot that is a GPU input, and `None` for any other slot.

| Class | Condition | Processor |
|---|---|---|
| `Constant` | a constant, or a program of rate `Load` or lower | baked by the host |
| `Pure(PureProgram)` | numbers only, no write, no string, no table, no missing value, only GPU inputs, finite constants, no domain risk (section 8.2), not too large | GPU, lowered WGSL |
| `State(StateReason)` | anything else; `StateReason` says why | CPU; the result goes to the GPU as a scalar input |

Keyframe curves are not Molang and do not pass through the classifier;
`mcrs_minecraft_entity_render` handles them. The specifications fix only the result:
`docs/spec/entity-animation.md`, EANIM-GPU-003, gives the one pose tolerance that every path
meets. The mapping of queries to GPU inputs (MOLQ-HOST-006) and the input record are described
in `docs/entity-render.md`, sections 4.1 to 4.5.

A `PureProgram` holds number registers only, `PureInstr`s with structured `If`/`Else`/`EndIf`,
and a list of `PureInput`s (`This`, a query slot or a variable slot).

### 8.2 Domain risk and division

The lowering follows `docs/spec/molang.md`, MOL-NUM-005:

- A division lowers to `select(a / b, 0.0, b == 0.0)`. WGSL does not guarantee a result for a
  division by zero, so the test of the divisor is explicit.
- An interval pass computes a range for each register from the input ranges and the constants.
- A call of `math.sqrt`, `math.ln`, `math.pow`, `math.exp`, `math.asin` or `math.acos` whose
  argument range leaves the finite domain of the function is a domain risk
  (`StateReason::DomainRisk`), and the CPU computes the channel.
- No non-finite value reaches a vertex: the CPU writes `0.0` for a non-finite input, and the
  WGSL function returns its value limited to `[-1e6, 1e6]`, and `0.0` for a NaN.

### 8.3 WGSL lowering

`mcrs_molang_wgsl::lower(program, name)` (or `write_function` into a buffer) writes one WGSL
function:

```
fn <name>(opaque_zero: u32, i0: f32, i1: f32, …) -> f32
```

- The caller binds each input `iK` to the field of the entity records that holds
  `program.inputs()[K]`.
- `opaque_zero` must be a zero that the shader compiler cannot see, such as a field of the
  frame uniforms. Metal compiles with fast math: it contracts `a * b + c` to an FMA, folds and
  reorders constants, drops the sign of zero and flushes subnormal values. Each float operand
  and result goes through an integer operation with this zero, so the compiler has nothing to
  rewrite.
- The functions call `mcrs_molang_wgsl::LIBRARY`. A module includes it once.

The CPU twin (`tests/it/twin` of `mcrs_molang_wgsl`) runs a `PureProgram` with the algorithms
of the library, operation for operation, and has the bits of the GPU result; each subnormal
float result is flushed to zero in the twin and on the GPU. The twin is the reference of the GPU
parity tests only. The scalar VM stays the reference of the language, and it does not flush
subnormal values.

| Function | Algorithm in the library | Bits against the scalar VM |
|---|---|---|
| `+`, `-`, `*`, comparisons, logic, `abs`, `floor`, `ceil`, `trunc`, `round`, `sign`, `copy_sign`, `min`, `max`, `clamp` | the IEEE operation | equal |
| `/` | integer long division, round to nearest even; `0.0` for a zero divisor | equal |
| `sqrt` | integer digit-by-digit root, round to nearest | equal |
| `mod` | integer remainder, as `fmodf` | equal |
| `lerp`, `inverse_lerp`, `min_angle`, `lerprotate`, `hermite_blend`, `in_range`, `approx_eq`, easing `quad` to `quint`, `circ`, `back`, `bounce` | the formulas of MOL-MATH-002 and MOL-MATH-003 over the operations above | equal |
| `sin`, `cos` | the exact reduction of MOL-NUM-004, quadrant, Taylor polynomials to degree 9 and 10 | not equal; error less than `1e-7` |
| `exp`, `ln`, `pow` | reduction by `ln 2`, polynomial; `pow` is `exp(e · ln b)` | not equal; about 1 step, `pow` about 6 steps |
| `atan`, `atan2`, `asin`, `acos` | reduction to `[0, tan(π/8)]`, Taylor polynomial; `asin` and `acos` through `atan2` | not equal; about 2 steps |
| easing `sine`, `expo`, `elastic` | the functions above | not equal |

"Equal" excludes subnormal results, which the GPU flushes to zero.

## 9. Tests

`crates/mcrs_molang/tests/it`:

- `corpus.rs`: the corpus gate. `tools/molang-corpus` writes the occurrences of the pinned
  Bedrock vanilla packs to `.corpus/molang.jsonl`, outside the repository
  (`docs/molang-corpus.md`). The parser must parse every line of the forms `string`,
  `script_array` and `versioned_object`. Only parse errors fail the gate; an `Unsupported`
  error of a later milestone does not.
- `differential.rs`: generated programs. `batch_equals_scalar_and_passes_keep_every_bit` runs
  the batch VM against the scalar VM, and the optimized program against the unoptimized one,
  bit for bit. `scalar_agrees_with_molangjs` compares the scalar VM with molangjs through
  `tools/molang-diff`; the harness skips or normalises the known differences listed in
  `tools/molang-diff/README.md`.
- `spec.rs`: rules of `docs/spec/molang.md` that the corpus does not cover.
- `channel_class.rs`: the classes and state reasons.

`crates/mcrs_molang_wgsl/tests/it`: `lowering.rs` validates the library and every lowered form with naga; `corpus.rs` lowers every
`Pure` expression of the corpus and validates it;
`gpu_fuzz.rs` runs lowered channels in a compute shader on a headless device and compares
them with the twin (bit for bit) and with the scalar VM (within the pose tolerance).

`crates/mcrs_molang/benches/eval.rs` (criterion) measures the scalar and batch VMs at 256
lanes.
