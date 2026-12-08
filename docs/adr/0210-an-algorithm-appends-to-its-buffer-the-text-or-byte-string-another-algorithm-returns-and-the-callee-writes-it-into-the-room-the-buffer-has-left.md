# ADR 0210 — An algorithm appends to its buffer the text or byte string another algorithm returns, and the callee writes it into the room the buffer has left

- Status: Accepted (2026-12-08), under the owner's standing rule: the most long-term correct, textbook structure,
  cost ignored, decided and not asked. "Order of work" lists the steps; step 1 lands with this record.
- Requested by: a downstream consumer's request, its item 12. Its serializer of a record is a generic over the
  record that appends the bytes of each field, and the bytes of a field are another algorithm's value
  (`serde_unsigned_bytes<W of unsigned>(value: $W) -> bytes[8]`, `serde_text_bytes(text: string[M]) ->
  bytes[M + 10]`). On Rust the call was refused, so it asks one algorithm for one byte at a time,
  `serde_unsigned_byte(value, k) -> uint8`, in a loop: a call per byte, where the request is one call per field.
  Its profile is `#![no_std]` with no allocator.
- Amends: SCE_FORGE.md section 4.12 ("Scope (v2)", and "A text an algorithm returns is written into its caller's
  storage on Rust"); docs/SCE_ACCEPTED_SUBSET.md section 2.15; ADR 0184, D1, the item "An algorithm's body",
  which this record closes.
- Related: ADR 0082 (a list an algorithm returns is written into a destination its caller holds), ADR 0086
  section 16.3 (the storage of a collection is a parameter of its type), ADR 0099 (a failure is not a value), ADR
  0166 (a generic is called as its instances), ADR 0184 (a text or a byte string an algorithm returns is written
  into storage its caller holds), ADR 0187 D1 (a text appended to a byte buffer appends its UTF-8 bytes), ADR 0192
  (a bound may be an expression of a generic's parameters), ADR 0205 D4 (an encode stands only as the whole value
  appended to a byte buffer).

## Context

An algorithm that returns `bytes[M]` or `string[M]` builds its value forward in a buffer (byte-buffer-build,
SCE_FORGE.md section 4.12; text-buffer-build, ADR 0184 D3) or returns a text whole. Since ADR 0184 its Rust function
takes the caller's `&mut SceBytes<M, SceStorage>` or `&mut SceString<M, SceStorage>` last and answers whether the
value was written; C11 has taken a destination behind a pointer since ADR 0082. A statechart's `<assign>` hands it
one. An algorithm's body did not: ADR 0184 D1 left that as a later step and refused the call on Rust by the return.

What the tree did with such a call before this record, measured where each lane lowers it:

- **Rust** refused every call of an algorithm that returns a text or a byte string from another algorithm's body
  (`expression/unsupported-construct`, "which it writes into a destination its caller holds and no algorithm's body
  hands it on Rust yet"). The refusal was Rust's alone: it was set where the import is read, for that language.
- **The other lanes typed the call as a plain value and no test ran one.** C++ printed an append of the call as
  `out.insert(out.end(), f(x).begin(), f(x).end())`: two calls, and two iterators of two different vectors. C11
  printed a call that hands no destination, which does not compile. Go, Kotlin, Python, Swift and the Interpreter
  printed an append of a value they hold on the heap, which reads as right and which nothing executed.
- **No document of the standard library or of the fixtures makes such a call**, so nothing shipped depends on what
  any lane printed.

The request is the shape every serializer has: the bytes of a whole are the bytes of its parts, in order, each
part's bytes built by the function that knows the part. Without the call, the part's function is asked for one byte
at a time, and its body is evaluated once per byte.

## What the textbooks say

- **Destination-passing style.** A function whose result is a value of a size not fixed by its type is compiled to
  one that takes the place its result is written into; the caller owns the storage, and handing the value over
  allocates and copies nothing (Minamide, "A functional representation of data structures with a hole", POPL 1998;
  Shaikhha, Fitzgibbon, Peyton Jones and Vytiniotis, "Destination-passing style for efficient memory management",
  FHPC 2017). The source language keeps value semantics: a call denotes the value the callee builds, and where that
  value is consumed decides the destination the compiler hands down.
- **The return slot.** C++ has compiled a returned object this way since its first ABIs, and since C++17 the
  language guarantees it: the callee constructs its result in storage the caller designates, and no copy exists to
  be elided.
- **A cursor over the unfilled part of a buffer.** A writer that appends is handed the part of its caller's buffer
  that is not written yet, bounded, and what it writes becomes part of the buffer as it is written: Rust's
  `BorrowedBuf` and `BorrowedCursor` (RFC 2930), and the limited writers of every buffer library. The cursor is
  what makes the destination of a value appended to a buffer the buffer's own room.
- **A view type removes the bound from the code.** A function generic over a bound `N` is compiled once per `N`;
  a view of the buffer that does not name `N` is compiled once. It is a property of the runtime's types and not
  of the language the documents are written in.

## Decision

**D1. What a call means.** In an algorithm's body, `Callee(a, b)`, with `Callee` an imported algorithm that
returns `bytes[M]` or `string[M]`, denotes the value the callee builds from its arguments. Its static type is
the callee's return type, a byte string or a text of at most `M`. The body observes the value and nothing of the
callee's storage: the semantics are a value's, on every lane, whatever a lane does to avoid holding one.

**D2. Where a call stands.** The call stands as the whole `expr` of an `<sce:append>` whose target is a buffer
the body declares:

| the callee returns | the target is | what is appended |
|---|---|---|
| `bytes[M]` | a byte buffer | the bytes |
| `string[M]` | a text buffer (ADR 0184 D3) | the text |
| `string[M]` | a byte buffer | the text's UTF-8 bytes (ADR 0187 D1) |

The list is closed. Anywhere else the call is refused where it is written, as `expression/unsupported-construct`,
naming the call and the one place it stands: an operand (`len(Callee(x))`, `Callee(x) === 'a'`, `Callee(x)[0]`),
an argument of another call, a condition, the `init` of a local, the value of an `<sce:assign>` or of an
`<sce:return>`, the element appended to a `list<T>`, and the statement `<sce:call>`, which would drop the value
where it is made. A byte string appended to a text buffer is the type mismatch it is for any byte string
(`algorithm/append-type-mismatch`). No code is added: each refusal is of a kind the contract already names.

One place is enough because it is the one place the language receives a byte string or a text whole and keeps it:
a buffer. Every other use reads the value and lets it go, and a value that is let go needs storage of the size of
its bound for the length of an expression, which on the lanes that hold a bound in the value is a frame of `M`
bytes the document does not show. A body that needs the value to read it holds it in a buffer it declares; a byte
buffer and a text buffer are the output alone today (section 4.12, "Scope (v2)"), and a working buffer of bytes or
of text, when the language takes one, receives a call by this same statement with no new rule.

**D3. Evaluation.** The arguments are evaluated once each, left to right, before the callee runs; an argument reads
the buffer only as any expression does (`len(out)`, `out[i]`), which yields a number, so nothing the callee is
lent aliases the room it writes. The callee runs once. What it builds follows what the buffer held, in the order it
was built.

**D4. The bound.** The append is the append of section 4.12, and its capacity rule is unchanged: a value that would
take the buffer past its declared capacity is the buffer's capacity failure on the lanes that hold the bound in the
value (Rust and C11), answered through the channel every buffer-returning algorithm of those lanes already has
(`Result<(), CapacityExceeded>`, `bool`), and the lanes that grow their buffers grow. A callee builds at most `M`
bytes wherever it writes: past `M` it fails as it fails when a host calls it. So the room a callee is handed is
the smaller of `M` and what the buffer has left, the two bounds are one test, and a caller cannot tell a callee
that ran out of its own bound from a buffer that ran out of room: both are `capacity-exceeded`. No build-time proof
is added here. The bound a call contributes, `M`, rides with the import (`ImportContext::returned_buffer`), which
is what a proof of every append's bound reads when the tree has one.

**D5. Failure.** A failure is not a value (ADR 0099). A callee that declares `may-fail` is called only from a body
that declares `may-fail`, the rule of every call of such an algorithm (SCE_FORGE.md section 3.4.1), and its failure
is the caller's. A callee that declares none still answers the capacity failure of D4, which every caller that
holds a buffer already answers. When a call fails the calling algorithm fails, and what its destination holds
after a failure is not specified (section 4.12), so bytes a failed callee wrote are never read.

**D6. No recursion.** An algorithm calls only the algorithms it imports, and a cycle of imports is refused where
the documents are read (`validation/cross-kind-circular-dependency`). A callee is therefore never its caller,
directly or through others, and the depth of destinations handed down is the depth of the import graph, fixed at
build time.

**D7. One judgment.** `sce-build/src/forge/buffer_call.rs` judges every such call where the document is read,
once, before any lane renders the body and before the judges that type it, on every route: a backend's and the
Interpreter's. The verdict does not depend on the lane. A lane that does not lower the call then refuses the
algorithm by name (`generate/unsupported-feature`), naming the call and the lanes that lower it
(`codegen_matrix::ALGORITHM_BUFFER_CALL_BACKENDS`). Rust is listed. C11, C++, Go, Kotlin, Python, Swift and the
Interpreter are not, and each joins in the change that gives it the lowering of D8 and a test that runs it: C11 by
the destination its buffer already is, the growing lanes by an append into the caller's own container.

**D8. The lowering: the callee writes into the room the buffer has left.**

- *The runtime.* `sce-portable-bytes` gains `Destination<'a, T, N, S>`, the part of a `BoundedList<T, N, S>`
  one value is written into: the elements past a base, up to a limit. It appends (`push`, `extend_from_slice`),
  empties itself back to its base (`clear`), reserves, and reads what it holds as a slice, so a body written
  against a byte string is written against it unchanged; `TextDestination<'a, N, S>` is the same over a text
  (`try_push_str`, `try_push_char`, `assign_str`, read as a `str`). `BoundedList::destination()` is the whole
  list, base 0 and limit `N`; `tail(bound)` is the room left, base the length and limit the smaller of
  `length + bound` and `N`. Both hold no storage of their own and write through the list's own operations, in every
  storage, with and without an allocator; the one `unsafe` is a text's bytes read as a `str`, as `SceString`
  reads its own.
- *The callee.* A Rust algorithm that returns a text or a byte string is written as two functions. `<symbol>_into`
  holds the body and writes into a `Destination` or a `TextDestination`. `<symbol>` keeps the signature of ADR
  0184 D1, the caller's `&mut SceBytes<M, SceStorage>` or `&mut SceString<M, SceStorage>`, and is
  `<symbol>_into` over the whole of it. A host, a statechart and every existing caller call what they called, and
  the destination is emptied where the body empties it, as before.
- *The caller.* `<sce:append target="out" expr="Callee(a, b)"/>` is `callee_into(a, b, &mut out.tail(M))?;`
  (`text_tail(M)` for a text into a byte buffer). No value is held between the two: no copy, and no frame of `M`
  bytes. A callee's bytes are written once, where they stay.
- *Both profiles.* The destination is the list's own storage, so the lowering is one text for `Inline` and for
  `Heap`; nothing allocates that the buffer itself would not.

**D9. A generic.** A generic algorithm is called as its instances (ADR 0166 D5): the callee of
`serde_unsigned_bytes<uint32>` is the instance's unit, its symbol and its bound `M` the instance's own, the
bound evaluated at the instance's arguments (ADR 0192). A generic caller is judged once as a generic and lowered as
each instance. Nothing in D1 to D8 reads whether a callee or a caller came from a generic.

## Considered and rejected

- **A value held in a frame and copied into the buffer** (`let v = { let mut d = empty(); callee(args, &mut d)?;
  d }; out.extend_from_slice(&v)?`), which is how a list returned whole is taken today (ADR 0082). It touches no
  existing function. It holds `M` bytes in the caller's frame for each call site and copies them; on the profile
  that asked, the frame is the scarce thing, and a serializer of a record of twenty fields would hold twenty such
  values over its life. The copy is also the one thing destination-passing exists to remove.
- **The public function itself appending** (no `_into`, the existing function no longer emptying its
  destination). Every existing caller hands a destination it expects emptied; the change would be silent and would
  turn a second call into a concatenation.
- **One function generic over a sink trait**, `fn f<D: ByteSink>(…, out: &mut D)`. The bound `M` leaves the
  signature: a host could hand a destination of any bound, and ADR 0184 D1's "the bound is the type's" would be
  kept by a run-time test alone. A wrapper keeps the typed signature and costs a line.
- **The room left as a storage of its own** (`SceBytes<M, Tail<'a>>`, handed to the unchanged function).
  `ListStorage` is sealed, its markers are `Copy` values that own their elements, and a storage that borrows
  another list's slots would be a third storage every collection of the crate would have to answer for.
- **A destination that does not name the caller's bound** (a view over the stated layouts of ADR 0180 D2, so
  `<symbol>_into` is compiled once and not once per bound of a buffer that calls it). It is the right end state
  for code size and it changes only the runtime type and the parameter that names it, not this decision. It
  needs writes through raw addresses in the crate whose layouts are stated, for a saving that exists only where one
  callee is appended to buffers of different bounds and is not inlined. It is recorded in "Consequences" as the
  cost this record accepts.
- **The call as a value anywhere an expression stands**, each use given a temporary. It is what the heap lanes
  printed unasked and what no test ran; on the bounded lanes it is the frame of the first alternative at every use,
  and it makes `Callee(x) === Callee(y)` two hidden buffers. The closed position says in the document where the
  bytes go.
- **The body written twice**, once over the caller's byte string and once over a destination. One body is one
  thing to prove; the wrapper adds nothing a compiler does not remove.
- **A new diagnostic code for a misplaced call.** `expression/unsupported-construct` already names a construct
  that stands where the language does not take it, with the place it does stand in its text; ADR 0205 D4 refuses a
  misplaced call of a codec the same way.

## Consequences

- A serializer is written as its parts: one call per field, each field's bytes written once into the frame's
  buffer. The request's `serde_record_bytes<R>` appends `serde_unsigned_bytes<W>(value.f)` and
  `serde_text_bytes(value.name)`.
- Every Rust algorithm that returns a text or a byte string gains a second public function, `<symbol>_into`, and
  its body moves there. The signature and the behaviour of `<symbol>` do not change. A committed generated unit of
  such an algorithm changes text and is generated again.
- **Cost accepted: one instantiation per bound.** `<symbol>_into` is generic over the bound of the buffer it
  writes into, because an inline list's type carries its bound. A callee appended to buffers of two bounds is
  compiled twice where it is not inlined. A leaf callee is hinted inline (section 4.12) and costs nothing.
- **A tightening on the lanes that are not Rust.** A call of such an algorithm from an algorithm's body, which
  those lanes typed as a value and no test ran, is now judged by D2 on every lane and refused by name where the
  lane has no lowering. No standard document and no fixture made one.
- A transform, a validator or any other document that is no algorithm still cannot call such an algorithm on Rust:
  it holds no buffer to append to. Its refusal is unchanged but for its words.
- The list case of ADR 0082 (a list returned whole, taken by an `<sce:assign>` through a value in the frame) is
  not changed here. `Destination` is generic over its element, so the same lowering is open to it.

## Order of work

1. This record.
2. The runtime: `Destination` and `TextDestination` in `sce-portable-bytes`, with their tests.
3. The callee: a Rust algorithm that returns a text or a byte string is written as `<symbol>` over
   `<symbol>_into`. No call is admitted yet; the refusal of ADR 0184 D1 stands.
4. The judgment and the call: `buffer_call.rs`, `ALGORITHM_BUFFER_CALL_BACKENDS` with Rust, the Rust lowering of
   D8, the refusal by name on every other lane and in the Interpreter, and the documents amended above. The
   refusal of ADR 0184 D1 is withdrawn for an algorithm's body in this step.
5. Each other lane, in a change of its own, with a test that runs it.

## Decided where the proof of every append met this record

The proof of SCE_FORGE.md section 4.12 (a byte string returned with no `may-fail` has every append of its body
proven within its bound, or the algorithm is refused by `algorithm/append-past-capacity`) landed beside this
record. D4 said what such a proof would read; these are the decisions the two made together.

1. **A call adds at most `M` to the proof.** The analysis grows a buffer's length by what each append adds, and a
   call appended whole adds at most the bound its callee's return states, whatever room the lowering hands the
   callee and whatever the callee writes. The bound reaches the analysis as the callee's `FuncSig::ret_bound`,
   set from `ImportContext::returned_buffer` in the scope every judge of a body types it in, and is read by
   `text_bound::called_bound`; the encode of an imported codec (ADR 0205) is read the same way, by the codec's
   most encoded bytes. A caller that declares no `may-fail` is proven where those bounds keep its buffer within
   its own and refused where they can carry it past: three calls of a callee that returns `bytes[8]` stand in a
   buffer of 24 bytes and not in one of 10, though each writes four. D4's rule at run time is then what a caller
   that declares `may-fail` runs.
2. **`<symbol>_into` keeps the capacity failure of its room, and `<symbol>` is where the proof is read.** The
   proof is of a body over the whole bound of its buffer. `<symbol>_into` is handed a room that D4 makes the
   smaller of `M` and what its caller's buffer has left, so an append of a body whose appends are all proven can
   still pass the room it is written in, and that is its caller's `capacity-exceeded`. So the body's appends
   stay `?` and `<symbol>_into` answers `Result<(), CapacityExceeded>` whether or not the algorithm declares
   `may-fail`. `<symbol>` hands the body the whole destination, where the proof holds: for a byte string
   returned with no `may-fail` it answers nothing and reads the body's answer through
   `sce_forge_runtime::algorithm::proven::appended`, which stops the program only where the proof is broken.
   This amends the second item of "Consequences": the signature of such a `<symbol>` is the one the proof gives
   it, with no `Result`.
3. **Not taken: a body that answers nothing, its caller testing the room first.** A caller that makes the call
   only where `M` bytes are left refuses a value that fits the room it had, against D4, which hands the smaller
   room and lets the value decide.
4. **Not taken: each append of a proven body read as proven.** `proven::appended(out.push(b))` inside
   `<symbol>_into` stops the program in a room smaller than the bound, where D4 answers a failure the caller
   declared.
