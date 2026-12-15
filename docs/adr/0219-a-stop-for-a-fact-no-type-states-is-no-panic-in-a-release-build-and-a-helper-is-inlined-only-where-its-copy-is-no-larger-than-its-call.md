# ADR 0219 — A stop for a fact no type states is no panic in a release build, and a helper is inlined only where its copy is no larger than its call

- Status: Accepted (2026-12-10, on a bare-metal consumer's request carried by the owner's coordination: the
  generated Rust is to reach no panic in an image built for release, and a helper is to be copied where it is called
  only where the copy is no larger than the call. The construction is the textbook one where one exists, decided
  without asking; where none exists the reason is recorded, with the alternatives.)
- Date: 2026-12-10
- Amended (2026-12-11, on the same consumer's request): no attribute forces a proven read out of line; whether it is
  a call is the build's optimization level's to decide (D4 as amended). The generated Rust compares an index with a
  length in `usize`, so the read's test is the guard's and the optimizer removes it where it copies the read (D7).
  The probe holds that the algorithm it builds reaches no stop (D5 as amended).
- Amended (2026-12-12, on the same consumer's census of inlined copies): a runtime body of several callers that is
  larger than its call is split into a shell no larger than a call, inlined, and a core out of line; the inliner,
  which judges each call site alone, is left only bodies no larger than their call (D4 as amended, and the section
  "Amendment, 2026-12-12").
- Amended (2026-12-13, on the same consumer's census of its writes): a generated codec's printed write its set
  writes from two sites or more, and larger than its call, is out of line; one written from one site, or no larger
  than its call, is left to the compiler (the section "Amendment, 2026-12-13").
- Amended (2026-12-15, by docs/adr/0231 D3): the stop is a `const fn`, so a constant that meets it is a compile
  error. A release build that links the standard library panics where it aborted, since no abort is a `const fn` on
  stable Rust; a build with neither debug assertions nor the standard library halts in place, `loop {}`, as it did,
  without the spin hint, which is no `const fn` (D2 as amended).
- Scope: `backends/rust/forge-runtime/src/stop.rs` (new: the one stop), `algorithm.rs` (`proven`), `bounded.rs`
  (`CountedEntries`, the write of a walked run), `law.rs`, `codec.rs` (`Measured::write_into`, the slot a list
  gives up); the hint the Rust templates of an algorithm, a transform and a condition print
  (`tools/codegen/templates/forge/rust/`, `sce-build/src/forge/generator.rs`, `expr::operation_count`); the
  Rust spelling of a comparison of an index with a length (`sce-build/src/forge/expr.rs`, `types.rs`,
  `algorithm_reads.rs`, D7); the `nostd-mcu` gate's codec probe (`scripts/codec_frame_probe.sh`,
  `backends/rust/probes/nostd-codec-frame`).
- Related: SCE_FORGE.md §3.4.1 (the integer contract and the interval analysis whose proofs a body reads) and
  §4.12 (the proven append), docs/adr/0061 §3 (an accessor is a read of a value), docs/adr/0065 (a total encode
  returns its sink's error), docs/adr/0110 D1 (`SCE_UNREACHED`: C stops with a trap and calls no library),
  docs/adr/0204 (the one writer of a walked run), docs/adr/0210 D8 (an algorithm that returns bytes is two
  functions).

## Context

A bare-metal consumer builds its image with `panic = "abort"` and wants the unwinder out of it, about 195 KB of
tables on its target. Its gate follows the linked symbol graph from every generated function to a panic entry point.
It found sixteen paths, every one through the runtime:

- eight keyexpr matchers reach `algorithm::proven::at_ref`, whose read of an index the interval analysis proved in
  range panics where the proof was wrong;
- eight codec writers reach `BoundedIter::next`, whose walk of a list counted apart from its entries
  (`CountedEntries`) panics where the walk is more or fewer than the count.

The same consumer gates the size of inlined copies: a function whose copies, summed, are larger than as many calls
is a cost. `proven::at` was 56 copies, 694 bytes, where 56 calls are 448 on x86-64; a leaf algorithm the generator
hints `#[inline]` was two copies of 248 bytes each.

Two questions follow. Can the generated program be built so that no panic is reachable, by construction and not by
luck? And which helpers are worth copying where they are called?

## Decision

### D1. The branch of a proven read cannot be removed in general, so what it holds is no panic

The textbook constructions carry a range proof in a value that only a comparison makes: an index type indexed by
the bound (Xi and Pfenning's dependent ML), a branded index a checked constructor hands out, an array whose length
is a constant the index type is below, or iteration in place of indexing. Each turns "the index is in range" into
a value the read takes, and the read then needs no test.

The interval analysis proves facts the program never compares. A loop invariant comes from a widening fixpoint, a
relation between two lengths from the closure of a difference-bound matrix, `i < len(b)` from `i < len(a)` and an
earlier `return` where the two lengths differ. No comparison at the read exists to make the witness from. Making one
there is the very test this ADR is about. So no construction removes the branch for every proof the analysis makes,
and what can be built is a branch that holds no panic.

Where the guard is in the same function as the read and is the comparison the read's test makes (D7), the optimizer
sees both and removes the test. Elsewhere the test is the read's one check, and its failing side is the stop of D2.

Rejected:

- `get_unchecked` under the proof. A wrong proof would read past the end, which is undefined behaviour. It puts
  `unsafe` into generated code, which a consumer that forbids it cannot compile. And it gives up what SCE_FORGE.md
  §3.4.1 promises, that a broken proof never reads past the end.
- A default value for an index past the end. That is a silent wrong answer, which the integer contract exists to
  rule out.
- Carrying each fact to its read as a branded index made at the guard (witness lowering). It is incomplete in
  principle: a fixpoint invariant has no guard to make the brand at. It is also a large change to the generator,
  and every read it cannot carry would still need D2. A later change may add it as an optimisation that removes
  tests; it is not the mechanism of the property.

### D2. One stop for every fact the runtime's types cannot state: a panic with debug assertions, none without

`sce_forge_runtime::stop::broken(why)` is the stop. It panics with `why` where debug assertions are on, as the
overflow check of a proven `+` asserts its proof in that build. Where they are off it reaches no panic. With `std`
it aborts the process. Without `std` it halts in place, `loop { core::hint::spin_loop() }`, from one cold function
that takes no argument.

Amended 2026-12-15 (docs/adr/0231, D3): the stop is a `const fn`. With `std` and debug assertions off it panics,
which a `panic = "abort"` profile ends as an abort, since `std::process::abort` is no `const fn`. Without `std` it
halts in `loop {}`, the spin hint being no `const fn`; the bare-metal image still reaches no panic from the runtime.

Stable `core` has no trap to stop with (`core::intrinsics::abort` is unstable), so spinning is the portable stop
with no library, as `SCE_UNREACHED` falls back to on a compiler with no trap (docs/adr/0110, D1). A watchdog sees a
halt as a hang and resets, which is how a bare-metal image treats a program that cannot go on.

Every runtime stop of a fact that no type of the runtime states goes through it:

- the proven index read;
- the proven append (`proven::appended`);
- the proven division and remainder;
- a counted walk that is more or fewer than its count;
- a lawful walk whose entry breaks the law;
- a walked run's write that hands other bytes than its length;
- a measured write whose window or source changed;
- a lawful list whose default entries break its law;
- a list that refuses the entry it has just given room for;
- a decode door of a chain whose `held` does not find the arm its `install` made, and a placed chain whose list's
  default holds entries;
- the proven read of an optional value and of a union's case (`optional::proven`, `union_case::proven`).

A check that a frame's bytes can fail is a codec error, and only one that no input can fail is a stop. A decode
door's `install` and `held` are one generated pair, run on the value the door has just set, so no frame makes them
disagree, and their disagreement is a stop and not `CodecError`.

The proven division and remainder change most. `a / b` panics on a zero divisor, and on `MIN / -1`, even with
overflow checks off. They now compute `checked_div` and stop on `None`, which costs the test `/` already made.

Addition, subtraction, multiplication, negation and the shifts stay the bare operator, as SCE_FORGE.md §3.4.1 has
them. A release build without `overflow-checks` wraps them and panics nowhere. A release profile that turns
overflow checks on asks for their panics, and the property this ADR states is for the release profile's defaults:
debug assertions off and overflow checks off.

### D3. A list's count is read from the walk it writes; a walk that cannot count itself keeps a stop, not an error

`BoundedIter::new` takes an `ExactSizeIterator`, counts it by `len()` once, and a codec writes the count it reads
from the very walk it then writes. Those writes test nothing and hold no stop. A slice's walk, a profile's list,
every walk mapped from one and every source that is its own exact walk are such a walk. This is unchanged and is
what the consumer asked for.

`CountedEntries` remains for the walks whose length their own type does not give:

- a view's walk over bytes, which ends where a read is refused, so that a span no scan read yields no entry made of
  zeros (`ListIter`);
- the bytes of a walked run;
- a source `BoundedIter::counting` counts from a clone.

A walk of these that disagrees with its count is the stop of D2, with no panic in a release build.

It does not become a `CodecError`. A total encode returns its sink's error and nothing else (docs/adr/0065), and
that error may be `Infallible`. Nothing in a `K::Error` can say a source lied. Making every encode able to fail, for
a source that breaks what an accessor is (docs/adr/0061 §3) and that no safe source the runtime makes can break,
would give up the total encode for a failure no reachable value produces.

The codec table's walker writes into a sink whose error is `CodecError`, and it already answers `InconsistentSource`
for a walk shorter than its count. That is unchanged.

### D4. A helper is copied where it is called only where the copy is no larger than the call

The principle is the consumer's: a body no larger than the call it replaces is inlined; a larger one is outlined.

In the runtime:

- The proven read is a test, a load and a call of the stop where its test stays, and a load alone where the optimizer
  removes the test (D7). `proven::at` and `proven::at_ref` are thin `#[inline(always)]` entries that take the index
  to a `usize` and call `value_at::<T>` and `element_at::<T>`, one body for each element type, generic over nothing
  else. The two carry `#[inline]`, a hint and no more: whether a read is copied or called is the build's optimization
  level's to decide, as for any small function. An index no `usize` holds becomes `usize::MAX`, at which no slice
  holds an element.
- As first decided the two were `#[inline(never)]`, a call at every read. That kept the guard of a loop in the
  caller and the read's test in the callee, where no optimizer sees both, so the test was never removed and a loop
  paid a call, a test and a branch for each element. Amended 2026-12-11: the attribute is gone, and under the guard
  D7 writes a copied read is one load.
- The proven arithmetic is one instruction. `proven::appended` is a test and a call of the cold stop. Both stay
  `#[inline(always)]`.

In the generator, `#[inline]` is printed only on a leaf whose body is one expression of at most three operations.
An operation is every node of the expression's tree but a literal or a name, and a call counts once, its arguments
walked and its callee not. The rule covers an algorithm whose body is one `<sce:return>`, a transform's output, and
a condition. Every other function carries no attribute, and the compiler decides, seeing each call site. At
`opt-level = "s"` or `"z"` it inlines a body only where that saves bytes, and a function with one caller is
inlined with no copy left over. Amended 2026-12-12: the first of those holds of a body no larger than its call, the
second of any body; the inliner judges each site alone and counts no other copy, so a body larger than its call
with several callers is copied at each site it rates cheap. The runtime states where such a body of its own goes
(section "Amendment, 2026-12-12").

Three operations is a call's size on the targets SCE builds for. On thumbv7em a call is a four-byte `bl` and a move
for each argument not already in its register; an integer operation is one or two two-byte instructions. On x86-64 a
call is five bytes and its moves; an operation is three or four.

Three kinds of function keep `#[inline]` because each is one call:

- the wrapper of an algorithm that returns bytes (docs/adr/0210, D8);
- a lookup, which is one call of the runtime's `sce_lookup` or one `match` the compiler lowers to a table;
- a codec's delegations: `write_form` to `write_form_in`, `size_of` to `size_of_in`, and a chain rule's `read`.

How a case is judged on the target, which is what the proxy above stands for:

1. Build the consumer's image at its release profile.
2. `nm --print-size --size-sort` gives each out-of-line body's bytes.
3. `objdump -d` of a caller shows an inlined copy as the callee's instructions in place, and a call as `bl` (ARM)
   or `call` (x86-64) and its argument moves.
4. A helper is outlined where the bytes of its copies, summed, are more than as many call sequences. Amended
   2026-12-12: a call sequence is counted with what its caller does with the answer (the test of an `Option` it
   answers), and a generic helper outlined is one body for each of its instances.

The probe of D5 holds the runtime's half of this to the image it builds: its algorithm root reaches no stop, so
every proven read of that root lost its test (D7). Whether a read is copied is not held; that is the optimization
level's.

### D5. The `nostd-mcu` gate refuses a panic reachable from the generated code

`scripts/codec_frame_probe.sh` builds the codec goldens into a thumbv7em staticlib at a bare-metal profile:
`opt-level = "s"`, LTO and `panic = "abort"`. It now does three more things:

- It refuses any path from any root it reads to a panic entry point. The roots are the lent decodes, the encodes,
  the walked encode, the gated list's writes and the two owned projections.
- It stages the `algorithm_bytes_equal` golden, whose loop reads two proven indexes, as a new root, and refuses a
  panic reachable from it too.
- It refuses a call of the runtime's stop (`sce_forge_runtime::stop::`) reachable from that root: the call a proven
  read's bounds test makes where the test stays (D7). As first decided it required the root to reach
  `proven::value_at` as a call (D4); amended 2026-12-11. A second control,
  `sce_codec_frame_control_proven_read`, reads a slice by `proven::at` at an index nothing in the call bounds and
  must be read as a call of the stop, so a root read as clear proves something.

The control the script already had, an unchecked slice index that must be read as a call of the bounds-check panic,
keeps showing that the reading finds a panic where there is one. The probe is a staticlib of its own, so the property
is read on the code a consumer links, not on a host build.

### D6. The other runtimes

"No panic", as this ADR means it, is no path from generated code to the unwinder an image may drop. It is a property
of Rust, the one runtime with a panic machinery that an image can be built without. In the others the stop of a
broken proof is the language's own, and none adds a mechanism the program would not otherwise carry.

| Runtime | A proven index read | A broken count or walk |
| --- | --- | --- |
| C11 | `a.data[i]`, unchecked: a broken proof is undefined behaviour, the C convention. A path the generator proved unreached ends in `SCE_UNREACHED()`, a trap with no library. | The writer walks its own storage; no stop. |
| C++ | The same unchecked read. `Proven::held` stops with `std::abort()`. No exceptions. | As C11. |
| Go | The language's checked index: a runtime panic, which a `recover` may catch. No unwind tables for an image to drop. | The writer walks a slice; no stop. |
| Kotlin | The checked index: `IndexOutOfBoundsException`. | The writer walks a `List`; no stop. |
| Python | `IndexError`. | As Kotlin. |
| Swift | The checked subscript: a trap. | As Kotlin. |

### D7. Rust compares an index with a length in `usize`, so the read's test is the guard's

The read's test is `xs.get(i)`, `i <u xs.len()` in `usize`. The guard as first written narrowed the length to the
index's type, `i < xs.len() as u32`. On a 32-bit target the two are one comparison; on a 64-bit one the narrowed
length is another value, and no optimizer can read the one test from the other. So the generated Rust writes the
guard in the read's own terms, and the test becomes redundant wherever the optimizer sees both.

What is proven, and by whom:

- The generator proves each index read in range: the interval analysis of SCE_FORGE.md §3.4.1, whose proof the
  read's `proven::` spelling stands on. Nothing here changes it. A broken proof still stops (D2) and never reads past
  the end.
- rustc proves the read's test redundant where a comparison it can match dominates the read, and only there:
  - the same comparison on the same values: `(i as usize) < xs.len()` guards `xs.get(i as usize)`, and the
    dominated test folds (global value numbering, early common-subexpression elimination);
  - a comparison on another length that an earlier exit made equal: `a.len() != b.len()` returns, so `b.len()` is
    `a.len()` past it, and `(i as usize) < a.len()` guards `b.get(i as usize)` (equality propagation);
  - a bound checked before the loop: `e as usize > k.len()` returns, then `(i as usize) < e as usize` guards
    `k.get(i as usize)` (constraint elimination).
  Where it proves none, the test and its cold stop stay: correct and larger. The probe (D5) holds the property on the
  golden it builds, at the bare-metal release profile.

The shapes written in `usize`, on the Rust backend only:

1. A comparison, `<`, `<=`, `>`, `>=`, `===` or `!==`, whose operands are judged in an unsigned integer type of at
   most 32 bits and one side of which is `len(s)` of a sequence (a byte string, a text, a list or a buffer of one).
   The length is `s.len()`, an integer literal its digits, and any other side its value at the operands' type
   widened `as usize`. The widening is exact: a `usize` holds every value of a 32-bit type on every target the
   generated Rust is built for, which the runtime asserts where it compiles (`usize::BITS >= u32::BITS`), and the
   length is never narrowed.
2. A local that holds the length of a parameter: `<sce:var name="n" type="uint32" init="len(k)"/>`, where `k` is a
   text, byte string or list parameter that is not `inout` (a read-only view, whose length nothing in the body
   changes), `n` is a `uint32` (which holds every length, SCE_FORGE.md §3.4.1, so the local is the length and no
   narrowing of it), and no statement writes `n` (a name is declared once in a body). A comparison of shape 1's
   type with `n` whole as a side is written against `k.len()`, as shape 1 writes it: the same value. A local that is
   then read nowhere else is said to be unread on purpose (`let _ = &n;`), as any unread local is.

Left as they are:

- A 64-bit unsigned index is compared in `u64` (`i < xs.len() as u64`), which holds every length on every target,
  so the comparison is exact; on a 64-bit target the conversion is no instruction.
- A signed index keeps the length converted to its type (`i < xs.len() as i32`): a negative index has no `usize`,
  and the read converts it with `try_into`, whose test the optimizer removes only where it proves the index at least
  0.
- Two lengths compared, `a.len() != b.len()`, are already in `usize`.
- A local that holds the length of another local, of a field, of an `inout` parameter, or is declared another type
  or written again, is read as the local.
- Every other backend. C11 and C++ read unchecked (D6); the compilers of Go, Kotlin, Swift and Python remove their
  own tests or keep them, and the spelling of their comparisons is not this decision's.

Rejected:

- Narrowing the read's index to the guard's terms instead (`proven::at` taking a `u32` and comparing with
  `xs.len() as u32`): it would make the read's test wrong for a slice past `u32::MAX` on a 64-bit host, which the
  runtime cannot rule out from the slice alone.
- A branded or unchecked read under the guard: D1's reasons hold.
- Leaving the read out of line and letting a later link-time pass see the guard: no pass reads a test inside a callee
  as redundant with a comparison in its caller.

## Consequences

- A build with debug assertions keeps each stop's panic and its message, so the runtime's tests that ask for a stop
  are tests of the debug build (`#[cfg(debug_assertions)]`). A release image reaches no panic from a runtime stop.
  A broken proof there halts (no `std`) or aborts (`std`) rather than run the image's panic handler.
- A halt cannot be observed by a test in the same process. The release half of the property is held by the probe
  (D5), on the object a consumer links.
- A proven read under a guard D7 writes is one load where the release build copies it, and one call of its body
  for its element type where it does not. A read whose guard the optimizer cannot match keeps its test and the cold
  stop.
- Amended 2026-12-11: every committed tree whose Rust compares an unsigned index with a length is regenerated, the
  comparison spelled in `usize` (the algorithm goldens `algorithm_bytes_equal` and `algorithm_cobs_encode`, the
  mesh library's `causal_cut` and `dedup_admit`). No size budget in this repository holds the change; the size of the
  probe's algorithm root (`nm --print-size`) and a consumer's census of its copies are where it is measured.
- Five algorithm goldens lose their `#[inline]`: `algorithm_bytes_equal`, `algorithm_checked_arith`,
  `algorithm_crc16`, `algorithm_crc16_table` and the body of `algorithm_cobs_encode`. So does every committed
  tree's algorithm whose body is larger than one short expression. The trees are generated output and are
  regenerated, not edited.

## Amendment, 2026-12-12: a body larger than its call is placed by the runtime, not left to the inliner

### Context

The consumer counted, in its bare-metal image (thumbv7em, `opt-level = "s"`, fat LTO, at the pin `3924b0aa64`), the
runtime functions whose copies, summed, are larger than as many calls. Its census names a function by its module;
read against the source, the rows are these. The files named are unchanged from that pin to `ed24b34eeb8`.

| Function | Copies | Bytes copied | Bytes as calls |
|---|---:|---:|---:|
| `FrameRun::len`, the count of a run laid out (`table/layout.rs`) | 21 to 23 | 2,014 | about 10 a call |
| `SceCursor::read_frame` (`reader.rs`) | 15 | 2,090 | 147 |
| `<FrameRun as ByteRun>::write_to` (`bounded.rs`) | 12 | 642 | 110 |
| `SceReader::take_slice` (`reader.rs`) | 10 | 603 | 94 |
| `Maybe::as_option` (`table/layout.rs`) | 71 | 994 | 672 |
| `Bounded::new` (`bounded.rs`) | 90 | 828 | 766 |
| `ArrayBytes::as_slice` (`storage.rs`) | 35 | 763 | 370 |

The count of a run laid out appeared with the laid out form (`70af63462b`).

### Why they were copied

D4 left every function that carries no attribute to the compiler, on the ground that at `opt-level = "s"` it inlines
a body only where that saves bytes. That holds of a body no larger than its call. LLVM's inliner judges each call
site alone, the callee's cost against a threshold of its own model, and counts no other copy of the callee; under
fat LTO every function of the runtime is a candidate at every site of the image. A body a few times a call's size
that the model rates cheap, a short loop or a match of two arms, is copied at every site. Body by body:

- `FrameRun::len` carries no attribute and is generic over nothing: the inliner's own choice, at each reader of a
  run's length.
- The run's `write_to` carries no attribute and is generic over the sink: one instance for each sink, copied at
  each write of a run by the same choice.
- `ArrayBytes::as_slice` and `Bounded::new` carry none and are generic over their capacity and their list;
  `Maybe::as_option` carries `#[inline]`, a hint, and is generic over the value. Each is copied by the same choice.
- `SceReader::take_slice` carries `#[inline]` by decision: a field's read held where the field is (ADR 0128), its
  refusal one call (ADR 0137, section 2).
- `SceCursor::read_frame` carries `#[inline]` and is generic over the read it is handed, by decision (ADR 0137,
  section 4): each decode is an instance of its own.

### Decision

1. **A runtime body of several callers that is larger than its call is a shell and a core.** The shell, `#[inline]`,
   holds what is no larger than a call: a match on a form, the read of a field. The core, `#[inline(never)]`, holds
   the rest, generic over nothing where it can be, and over the sink alone where it writes one, one copy for each
   sink as `write_walked` is (docs/adr/0204, decision 8). Only a body no larger than its call is left to the
   inliner with no attribute.
2. **A case is judged with the call's whole cost.** A call sequence is counted with what its caller does with the
   answer, the test of an `Option` the call answers among it, and a generic helper outlined is one body for each of
   its instances (D4, step 4, as amended).
3. **A decision that holds a copy in place keeps it.** The forms held in place of a hot body (ADR 0140), the field
   forms ADR 0173 decision 3 prints, and a proven read whose guard the optimizer is to see (D7) are the decisions of
   their ADRs; this rule outlines none of them.

Body by body:

- **`FrameRun::len`**: the shell matches the form and answers a walked run's kept length; a run laid out is counted
  by `laid_len`, out of line and generic over nothing. A caller that made the run where it reads it folds the
  match away.
- **`<FrameRun as ByteRun>::write_to`**: the shell matches the form; a run laid out is written by `write_laid`, out
  of line and one copy for each sink, beside `write_walked`, which writes a walked run.
- **`ArrayBytes::as_slice`** (21.8 B a copy against 10.6 a call; changed): the copy held a test no value can fail. A
  value holds at most `CAP` bytes, as each constructor checks, and `get(..len)` with an empty answer beside it kept
  a branch and the empty answer. The length is now taken at most `CAP`, which the compiler sees, so the prefix is
  always there and the read is a load, a comparison and a conditional move: a call's size, held in place, with no
  call made. Outlining it would have added a call at each site and a body for each capacity to save what the
  rewrite saves without either.
- **`Maybe::as_option`** (14.0 B a copy against 9.5 a call; not changed): the call answers an `Option<&T>` its
  caller tests. In a copy the test of the flag is that test; after a call it is a comparison and a branch of its
  own, two to four bytes on Thumb, which puts the calls at 814 to 956 B before any body, and `Maybe<T>` outlined is
  one body for each value type. The copy is no larger than its call.
- **`Bounded::new`** (9.2 B a copy against 8.5 a call; not changed): within a byte of its call before the test of
  the `Option<Self>` it answers and a body for each list and bounds. The copy is no larger than its call.
- **`SceReader::take_slice`** (60 B a copy against 9.4 a call; not changed): every copy is a field's read whose place
  a decision states. A hot body's form held in place reads it where the field is, once per byte string of every
  message on the receive path (ADR 0140). An entry point reads it in place as ADR 0173 decision 3 prints it, the
  hot root's own fields read through its `decode` among them; a body outside the hot closure calls
  `cold::take_slice`. In the consumer's generated set every `cursor.take_slice` is in a hot codec, in its entry
  point or in its form held in place, and every cold codec calls `cold::take_slice`. A call at a hot site costs a
  call and a return for each byte string read and the registers the call clobbers in the caller, on the receive
  path; the refusal is a call already (`SceReader::fail`). Whether an entry point of a hot body reads its fields by the cold forms is ADR 0173
  decision 3's question, for every field form at once, reads and writes, and is not reopened here.
- **`SceCursor::read_frame`** (139 B a copy against 9.8 a call; not changed): it is generic over the read, so each
  decode is an instance of its own, whose one caller is that decode. No two copies are of one body, and no one body
  can serve them but by calling the read through a pointer, which ADR 0137 refused (a stack bound cannot follow
  it), at a cost of an indirect call for each frame received. Its part generic over nothing is out of line already,
  `begin_frame` and `end_frame` (ADR 0137, section 4; ADR 0138); what an instance holds beyond the read is those two
  calls and the move of the read's answer into the `Result`. A decode the consumer calls from several sites is
  copied with its instance at each, which is the placement of the consumer's own call (ADR 0137, section 1).

### What holds the decision

The runtime's unit tests read its own source, as they hold ADR 0137's, ADR 0138's and D4's placements as amended
2026-12-11: `a_runs_length_and_write_hold_only_the_match_on_its_form_in_place` holds that each shell matches the
form and calls its core, that `laid_len` is `#[inline(never)]` and generic over nothing and that `write_laid` is
`#[inline(never)]` and generic over the sink alone; `the_bytes_of_an_array_are_read_with_no_branch_to_an_empty_answer`
holds the bound `as_slice` reads by and what it answers.

A ledger of copies was considered and is not added. The probe of D5 builds one image at the bare-metal profile, but
it holds one or two call sites of each body, where a copy is the cheaper placement; a body's copies are counted in
a consumer's image, at the sites that image has. What the tests hold is that a placement once decided stays
decided; a new case is found by the census of a consumer's image, as these were.

### Rejected

- **`#[inline(never)]` on the whole of `FrameRun::len` and the run's write.** A walked run's length is a field read,
  and its reader would pay a call for one load.
- **A write of a run laid out through `&mut dyn SceSink`, one function for every sink**, as `cold::put_run` writes
  for a cold body. Each slice's write would be a call through a pointer on every encode; a program has few sinks,
  so one copy for each costs little.
- **Outlining `take_slice` behind a form held in place for hot sites**, as a ZInt is read (ADR 0140, section 3).
  Every entry point's byte string would be a call, the hot root's own fields read through its `decode` among them.
- **A lower inline threshold in the consumer's build** (`-C llvm-args=-inline-threshold=..`). It is a property of
  every crate of the image, and would outline bodies no larger than their call with the others.

### Consequences

- No public signature changes: `laid_len` and `write_laid` are private, and `FrameRun::len`, the run's
  `write_to` and `ArrayBytes::as_slice` keep theirs. No golden and no generated tree changes; nothing is
  regenerated.
- A run is a value an encode reads, never a decode (a decoded frame is read as `FrameBytes`), so no read of a
  received frame changes. On an encode, a run laid out costs one call for its length and one for its write, each a
  call and a return for each run, not for each slice.
- Expected at the consumer's next census: each copy of `FrameRun::len` and of the run's write is the match alone,
  beside one `laid_len` and one `write_laid` for each sink; each copy of `ArrayBytes::as_slice` is about a call's
  size; the other rows as they were.

## Amendment, 2026-12-13: a generated write its set writes from two sites is placed by the generator

### Context

The same consumer's census of its image measured the write side of its generated codecs. The body of a codec
written from several places of the set, the encoding of a value, a byte buffer, an entry of a chain of extensions,
was copied into each parent's write: one envelope's printed write held 1,896 bytes, and the layouts a request and a
response write held about 2,080, 1,813 and 1,250 bytes, most of them copies of bodies another write held too. Each
such body is a codec's printed write, `write_printed` or `write_printed_in`, or, for a codec whose forms are lowered
to its parts (docs/adr/0058, amendment of 2026-11-25), its `write_parts`. Each carried no attribute unless the build
asked every write inlined (`--inline-encode`, docs/adr/0136), so the inliner judged each call alone and copied a
body it judged cheap at each site, where the copies together cost more than one body and its calls.

### Decision

The generator places the function that holds a codec's printed write by the sites of its set that write it,
counted once with the set (`BodyReadSites`, docs/adr/0137), each place a parent holds the codec, a list's entries
by one walk, as one site:

- written from two sites or more, and larger than its call, the function is `#[inline(never)]`: one body for each
  type of sink and of form it is handed, which every site calls, as a walked list's write is one body for each sink
  (docs/adr/0204, D8) and a body read from two sites is out of line (docs/adr/0137);
- written from one site, the function carries no attribute, and the compiler copies a body of one caller with no
  copy left over;
- no larger than its call, the function carries no attribute either. A call costs its arguments, the call, and the
  test of the `Result` it answers, judged with its full cost as the amendment of 2026-12-12 judges a runtime body's:
  a write of one value of a fixed width, nothing derived before it and no input handed in, costs no more in place;
- asked inlined (`--inline-encode`), every write is inlined as before.

A delegating write, `write_printed` that calls `write_printed_in` with no flag set or reads the form into its parts,
keeps its own attribute: it is a call, no larger than one. A lowered codec's `write_parts_in` stays out of line, as
it was. A document generated alone, counted as a set of one, writes no codec from two sites and moves nothing.

What a write writes does not move: each byte, each refusal and the order of each chain's entries are what they were.
Where a body is placed is all that moves.

### What holds the decision

`sce-build/tests/a_body_write_is_out_of_line_where_its_set_writes_it_twice.rs` generates a set of two parents, one
body both write, one body one writes, and one both write that is no larger than its call: the first is out of line,
the others carry no attribute, and the first generated alone carries none. The unit test
`a_body_write_is_placed_by_its_sites_and_its_size` of `sce-build/src/forge/generator/rust_source.rs` holds each
branch of the placement, `--inline-encode` among them, which inlines a write whatever its sites.

### Rejected

- **Mark every printed write `#[inline(never)]`.** A body one site writes would cost a call it need not, and a body
  no larger than its call a call larger than itself.
- **Count the sites of each form and sink apart.** The set's count reads the import graph, which names where a
  codec is held, not which form a parent's value holds it in; each site is a call of one body per form and sink
  the compiler instantiates, so the count of places is the count of callers of each instance at most.
- **Leave the placement to the inliner, with a lower threshold in the consumer's build.** It is a property of every
  crate of the image, as the amendment of 2026-12-12 found, and the inliner judges one call at a time, not the set.

### Consequences

- Every generated Rust codec its set writes from two sites or more, and whose write is larger than its call, moves:
  its printed write gains `#[inline(never)]`. The goldens of `tests/forge/expected` are generated as one set, so
  each of their codecs held at two places or more moves, and they are regenerated with this change.
- A generated tree whose set is counted (the trees a build generates with its set's sites) moves the same way; a
  document generated alone does not.
