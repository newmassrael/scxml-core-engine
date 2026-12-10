# ADR 0219 — A stop for a fact no type states is no panic in a release build, and a helper is inlined only where its copy is no larger than its call

- Status: Accepted (2026-12-10, on a bare-metal consumer's request carried by the owner's coordination: the
  generated Rust is to reach no panic in an image built for release, and a helper is to be copied where it is called
  only where the copy is no larger than the call. The construction is the textbook one where one exists, decided
  without asking; where none exists the reason is recorded, with the alternatives.)
- Date: 2026-12-10
- Scope: `backends/rust/forge-runtime/src/stop.rs` (new: the one stop), `algorithm.rs` (`proven`), `bounded.rs`
  (`CountedEntries`, the write of a walked run), `law.rs`, `codec.rs` (`Measured::write_into`, the slot a list
  gives up); the hint the Rust templates of an algorithm, a transform and a condition print
  (`tools/codegen/templates/forge/rust/`, `sce-build/src/forge/generator.rs`, `expr::operation_count`); the
  `nostd-mcu` gate's codec probe (`scripts/codec_frame_probe.sh`, `backends/rust/probes/nostd-codec-frame`).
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

Where the guard is in the same function as the read, the optimizer sees both and removes the test. Elsewhere the
test is the read's one check, and its failing side is the stop of D2.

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

- The proven read is a test, a load and a call of the stop: larger than a call. `proven::at` and `proven::at_ref`
  are thin `#[inline(always)]` entries that take the index to a `usize` and call an out-of-line read,
  `value_at::<T>` and `element_at::<T>`. That makes one body for each element type, generic over nothing else. An
  index no `usize` holds becomes `usize::MAX`, at which no slice holds an element.
- The proven arithmetic is one instruction. `proven::appended` is a test and a call of the cold stop. Both stay
  `#[inline(always)]`.

In the generator, `#[inline]` is printed only on a leaf whose body is one expression of at most three operations.
An operation is every node of the expression's tree but a literal or a name, and a call counts once, its arguments
walked and its callee not. The rule covers an algorithm whose body is one `<sce:return>`, a transform's output, and
a condition. Every other function carries no attribute, and the compiler decides, seeing each call site. At
`opt-level = "s"` or `"z"` it inlines a body only where that saves bytes, and a function with one caller is
inlined with no copy left over.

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
4. A helper is outlined where the bytes of its copies, summed, are more than as many call sequences.

The probe of D5 holds the runtime's half of this to the image it builds: its algorithm root reaches
`proven::value_at` as a call, so the proven read is one body and not a copy at each read.

### D5. The `nostd-mcu` gate refuses a panic reachable from the generated code

`scripts/codec_frame_probe.sh` builds the codec goldens into a thumbv7em staticlib at a bare-metal profile:
`opt-level = "s"`, LTO and `panic = "abort"`. It now does three more things:

- It refuses any path from any root it reads to a panic entry point. The roots are the lent decodes, the encodes,
  the walked encode, the gated list's writes and the two owned projections.
- It stages the `algorithm_bytes_equal` golden, whose loop reads two proven indexes, as a new root, and refuses a
  panic reachable from it too.
- It requires that root to reach `proven::value_at`.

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

## Consequences

- A build with debug assertions keeps each stop's panic and its message, so the runtime's tests that ask for a stop
  are tests of the debug build (`#[cfg(debug_assertions)]`). A release image reaches no panic from a runtime stop.
  A broken proof there halts (no `std`) or aborts (`std`) rather than run the image's panic handler.
- A halt cannot be observed by a test in the same process. The release half of the property is held by the probe
  (D5), on the object a consumer links.
- A proven read is one call in a release image. A hot loop pays a call for each element, which is the trade the
  size rule makes.
- Five algorithm goldens lose their `#[inline]`: `algorithm_bytes_equal`, `algorithm_checked_arith`,
  `algorithm_crc16`, `algorithm_crc16_table` and the body of `algorithm_cobs_encode`. So does every committed
  tree's algorithm whose body is larger than one short expression. The trees are generated output and are
  regenerated, not edited.
