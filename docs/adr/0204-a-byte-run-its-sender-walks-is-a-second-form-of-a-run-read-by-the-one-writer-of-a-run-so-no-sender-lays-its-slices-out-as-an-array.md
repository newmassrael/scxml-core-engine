# ADR 0204 — A byte run its sender walks is a second form of `FrameRun`, read by the one writer of a run, so no sender lays a run's slices out as an array

- Status: Accepted (2026-12-07), under the owner's standing rule: the most long-term correct, textbook structure,
  cost ignored, decided rather than asked.
- Date: 2026-12-07; decision 8, and the length a walked run keeps (decisions 1, 2, 4 and 7), on 2026-12-08, after
  the landing gate refused the first form of this record's code (decision 8 says why).
- Requested by: a downstream bare-metal consumer, 2026-12-07 (its request SR18, "a run the sender walks"), which
  follows its cache's move to chained chunks: a cached sample's payload, encoding schema and attachment lie in a chain
  of fixed chunks, and a reply writes them from there.
- Amends: ADR 0171 decision 7 (a bytes field presented as a run of slices): a run's slices are handed in order by a
  walk every run answers, not iterated; ADR 0180 D5 (a sender's parts are the value): the place of a run holds either
  form, by the amendment of 2026-12-07 recorded there.
- Amended 2026-12-09 (section "Amendment of 2026-12-09"): section 4's two refused exits stand, and the exactness a
  list's walk had to be checked for is now carried by its type wherever its entries count themselves.
- Amended 2026-12-22 (section "Amendment of 2026-12-22"): a walk's `each` is handed `OnBytes<'_>`, a borrowed
  callback of two words with no table, where it was handed `&mut dyn FnMut(&[u8])`.
- Amended by: ADR 0228 (2026-12-14): decision 8's `write_walked` is one function for every sink, generic over
  nothing, which writes each slice through the one slot of the sink's presentation (`ByteSink::put_bytes`), and each
  sink is presented by one function of its own (`write_walked_into`); the reading states that call too.
- Related: ADR 0061 section 3 (a list whose walk is not its count panics, by one function), ADR 0065 (what an encode
  can refuse), ADR 0173 decision 3 (a cold body's field forms out of line), ADR 0200 (the size of a codec's value,
  which reads a run's length).

## Context

A codec's parts hold a byte string as `Bounded<FrameRun<'a>, MAX, MIN>` (ADR 0180, D5), and the writer reads its length
for the length prefix and writes its slices one write each (ADR 0171, decision 7). `FrameRun` was one form: a lent
pointer and a count over `FrameBytes`, the slices laid out in an array the sender holds.

A sender whose bytes lie in a chain of chunks finds each slice by walking the chain's links. To write them through a
`FrameRun` it first writes one `FrameBytes` per chunk into an array of its own, on the stack of the thread that
answers, and the length of that array bounds how many chunks one sample may take: a bound the protocol does not have
and no upstream implementation has.

The consumer's size rule (its request on a codec with no hand code, section 1) holds every change to the codec job of
its no-std images "not higher": a byte string's writer must not be instantiated twice in a build that writes both a
run laid out and one walked.

## Decision

### 1. `FrameRun` has two forms: laid out and walked

`FrameRun::new(&[FrameBytes])`, `FrameRun::one(&FrameBytes)` and `FrameRun::empty()` make the laid out form, as before.
`FrameRun::walked(walk: &'a dyn RunWalk)` makes the walked form. `RunWalk` (in `sce_forge_runtime::codec` and
`sce_forge_runtime::table`) is what a sender implements over its chain:

- `len(&self) -> usize`: the bytes of every slice together, which the length prefix says; a run asks it once, where
  it is made, and keeps the answer (decision 8);
- `each(&self, f: OnBytes<'_>)`: each slice handed to `f` in order, once, by `f.call(slice)`; an empty slice adds no
  byte (the amendment of 2026-12-22; it took `&mut dyn FnMut(&[u8])`);
- `is_empty(&self)`, provided.

The walker is lent, so nothing is boxed and no allocator is reached; the runtime stays `no_std` with no `alloc`. The
trait is `Sync`: a run lends its walker wherever it lends its bytes, and `FrameRun` stays `Send` and `Sync` as it
was, so parts that cross a thread or an `.await` still do. `&[u8]`, `FrameBytes` and `FrameRun` are walks too.

### 2. One writer of a run: each reader dispatches on the form inside

No codec part is generic over its run's type. The parts keep `Bounded<FrameRun<'a>, ..>`, so the generated writer, its
templates and its goldens are unchanged, and the run's type is one in every build. Each reader of a run dispatches on
its form inside the runtime:

- **Its length.** `FrameRun::len` is the one public length both forms answer, a run laid out counting its slices and
  a walked run answering the length it keeps: what its walker said where the run was made (`FrameRun::walked`), read
  with no call. `Entries::entry_count` (so `Bounded::new` and `Bounded::len`), the length prefix the writer derives,
  the count a table derives (`Form::Run`) and a codec's size (ADR 0200) all read it.
- **Its write.** `ByteRun::write_to` of a `FrameRun` writes a run laid out by its slices and a walked run by the
  slices its walk hands, each by one write. It is generic over the sink alone, as it was, so a build that writes both
  forms holds one instance of it for each sink. Its walked branch is one call, of the one function that writes a
  walked run (decision 8).
- **A cold printed body's write.** A body outside the hot closure wrote a run by a loop over an iterator of its slices
  around `cold::put_slice`; a walked run lends no such iterator. It now writes it by one call out of line,
  `cold::put_run(w, run: &dyn RunWalk)`, generic over the sink's error alone, as every cold form is (ADR 0173,
  decision 3), over the run as the walk of its slices: one copy writes a slice, a run laid out and a walked run. The
  generator prints `::sce_forge_runtime::cold::put_run(w, <value>.inner())?;` where it printed the loop.
- **The table's write.** The interpreter's one body of a byte string writes a `Form::Run` place by the run's own
  write, over `dyn SceSink<Error = CodecError>`, and a `Form::Bytes` or `Form::Text` place as the run of its one
  slice by the same body.

### 3. A run's slices are handed, not iterated

`ByteRun` is `Entries + RunWalk + Copy`. Its `type Slices` and `slices()`, an external iterator, are removed, since a
walked run lends a slice only for the call that hands it; `write_to` and `same_bytes` are provided over the walk.
`RunSlices` is removed. `FrameRun::pieces()` answers the slices of a run laid out and `None` for a walked run, and
`FrameRun::each` hands the slices of either. A `FrameRun`'s entries (`Entries::entries`) are its bytes by value,
`RunBytes`: a run laid out walks its slices, and a walked run is walked again to find each byte, which no encode does.

### 4. A walk whose length is not the bytes it hands panics, by name

A walked run's length is the sender's answer where the run is made, which the run keeps, and the length prefix is
written from it before the first byte of the run. A walk that then hands more bytes or fewer has written a frame no
reader takes. The write counts the bytes the walk hands and, where they are not the length the run keeps, panics:
"a byte run's walk handed other bytes than its length (docs/adr/0204)", through one function out of line,
`run_changed`, in every build. That is how the runtime already treats a list whose walk is not its count
(`entries_changed`, ADR 0061 section 3): the source broke its contract, and the frame is not the source's value.

A debug assertion is refused: a release build would write the corrupt frame in silence. An error is refused too: the
printed writer's error is the sink's own (`K::Error`, `Infallible` for a counter and a growing buffer), which no codec
error can be carried in, and refusing it as `InconsistentSource` in the table form alone would make the two forms
answer one fact two ways, which `forge_table_differential` holds them not to. A sink's own refusal mid-walk is
answered as the sink's error, and the count is not judged then. A comparison does not panic: it judges content.

### 5. Only an encode reads the walked form

A decode still yields `FrameBytes`: a frame is one span. A table that holds a run is read from no frame
(`CodecTable::decodable`), and the interpreter's read past a run writes the run of none, as before. Nothing reads a
walked run back.

### 6. Two runs are compared by their content, across forms

`ByteRun::same_bytes`, and so `PartialEq` of `FrameRun` and `Bounded::same_bytes`, holds where two runs hold the same
bytes in order, however each is cut and in whichever form each is held. With no iterator to zip, each slice of one run
is compared with the other's bytes at its offset, walking the other once per slice: a comparison's cost, never an
encode's.

### 7. The table's place for a run holds either form

The place of a `Form::Run` row is the runtime's `FrameRun`, of the layout `Layout::new::<FrameRun>()` states, in either
form; the row reads it through the run's own length and write and never by an offset into it. `FrameRun` is no longer
`#[repr(C)]`: it holds its form as an enum the runtime keeps private, three words where it was two. A walked run
holds its walker and the length it keeps, and the compiler tells the form by the walker's pointer, so the kept length
takes no word more; a unit test holds the three words. The parts stay `#[repr(C)]`, their table stating the run's
place by the runtime's type as it did.

### 8. A run's write calls through a walker in one function, and an encode's stack is read through that call

The walked form is a call through a pointer by design: the sender's walk is erased so that a run's type, and so its
writer, is one (decision 2, and the first alternative below). Such a call has no callee in an object's disassembly,
and the MCU gate reads the worst-case stack of a codec's encode statically (`scripts/codec_frame_probe.sh` over
`tools/mcu_stack`), refusing a call through a pointer that nothing states. The first form of this record's code was
refused there on 2026-12-08: a codec's write over a `SliceSink` held three such calls, the walker's `len` for the
prefix, its `each`, and its `len` again for the count, inlined into whichever generated function wrote the run, so
no statement could name their callers.

The calls through a walker are therefore few and named, and the reading states them:

- **A walked run keeps its length.** `FrameRun::walked` asks `walk.len()` once and the run holds the answer. Every
  later read of the run's length, a bound, a prefix, a size and the write's own count, reads the run and calls
  nothing. `FrameRun::walked` is not `const` for that reason.
- **One function writes a walked run.** `bounded::write_walked::<K>` is out of line, one copy for each sink. It calls
  the walker's `each` with a closure that writes each slice into the sink, and holds the bytes handed to the length
  the run keeps. `ByteRun::write_to` of a `FrameRun` calls it for the walked form, and `cold::put_run` and the
  provided `ByteRun::write_to` are written over it. A codec's own write holds a direct call in its walked branch and
  no call through a pointer. The function lends its own locals to the closure, so its call of `each` is never a tail
  jump, which the reader would not see.
- **The reading states that call and guesses nothing.** It follows `write_walked` into every `RunWalk::each` the
  image holds, the way it follows any call through a trait object (`--dyn`, class-hierarchy analysis), and each
  `each` into the closure `write_walked` hands it. No number of bytes is allowed for an unknown callee
  (`--indirect`): the bound is made of frames the image holds. The frame instrument holds a walker of its own, a
  chain of chunks, and an entry point that encodes an extension entry of a reply from it
  (`sce_codec_frame_reply_walked_encode`), so the call has an implementation to follow, and the stack of a walked
  write is printed beside the reply's, each frame of it held below one inline list.
- **What the statement does not cover is refused, not assumed.** A cold body writes a run as a walk of itself
  (`cold::put_run`, decision 2): `put_run` asks the run's length through the pointer, and the walk `write_walked`
  then calls is the run's own `each` (`impl RunWalk for FrameRun`), which calls on through a walker the run may
  hold. The instrument's statement names neither, so an image that holds a cold body's write of a run fails the
  reading by name until what those calls reach is stated. No committed golden holds a cold body.

A consumer that reads the stacks of its own images states the same two pairs over its own walkers (the migration
guide's section of this record).

## Consequences

- No byte any codec writes changes. No golden moves: no committed golden holds a cold printed body. A cold printed
  body's write of a run is printed as one call of `cold::put_run` where it was a loop, so a consumer regenerates its
  codecs.
- The runtime's API moves, as the migration guide's section of this record says: `ByteRun::slices` and `RunSlices`
  are gone, `ByteRun` asks `RunWalk`, `FrameRun::pieces` answers an `Option`, a run's entries are bytes by value, and
  `FrameRun` is three words. `&dyn RunWalk` asks no `RefUnwindSafe`, so a `FrameRun` is no longer `UnwindSafe`.
- Code: a run's write dispatches once on its form, its walked branch is a call, and the program holds one write of
  a walked run for each sink, one `put_run` for each error a cold sink answers and one `run_changed`. Stack: each
  byte string of a parts value takes one word more, and an encode from a walked run goes deeper by the write of a
  walked run, the walker's `each` and the write of a slice. The consumer measures the codec job of its images on its
  size rule.
- A sender whose bytes lie in any number of chunks writes them from where they lie, with no array of slices.

## Alternatives considered

- **Parts generic over their run, `R: ByteRun`, written by one generic writer.** Monomorphisation instantiates a
  generic writer once for each run type it is called with, so a build that writes a run laid out and a run walked
  holds two writers of every codec with a byte string, and the codec job rises with every such codec: the size rule
  refuses it. Every parts type, `{Codec}Source`, `{Codec}Form` and the tables' places would also take the parameter.
  It is the one route on which an encode holds no call through a pointer, and the stack reading of decision 8 is
  what the erased walk costs instead. Refused.
- **The array form alone, the sender laying out a `FrameBytes` per chunk.** It bounds the chunks of a sample by the
  array's length on the answering stack, which the request exists to remove. Refused.
- **The walked form alone, a run laid out written as a walk of its array.** Every run's write would be an indirect
  call per slice, and `FrameRun::new` would need a walker value the sender holds, since a slice of `FrameBytes` is
  unsized and has no vtable to lend. The laid out form is the common one. Refused.
- **A cursor in `RunWalk`** (`first` and `next` lending slices for the run's lifetime), so a run keeps an external
  iterator. A walker over chunks it reads under a borrow can lend a slice for a call and not for the run's whole
  lifetime; internal iteration is what such a walk lends, and what the request names. Refused.
- **Two words kept by a tagged pointer** (a count of `usize::MAX` marking a pointer to a walker). One word of stack per
  field bought with `unsafe` the layout of no type states. Refused.
- **A boxed walker.** It reaches an allocator, which the runtime's no-alloc profile has none of. Refused.
- **The walker asked for its length at each read.** The first form of the code. The ask is inlined into every
  generated function that reads a run's length, so an encode holds calls through a pointer wherever the compiler puts
  them and no statement of the stack names their callers; and a walker whose answer moved between the prefix and the
  write would be held to a count the prefix did not say. Refused for the length the run keeps (decision 8).
- **An allowance in bytes for the walker's call** (`--indirect N` to the stack reader). A number nobody measured in
  place of the frames the image holds: it hides a walker that grows, and it stands for every other call through a
  pointer an encode comes to hold. Refused.

## Verification

- `sce-forge-runtime` unit tests (`bounded`): a walked run of several slices, an empty one among them, writes the
  bytes, one write each, and the length of the run laid out of the same slices, is held to a field's bound by its
  bytes, and compares equal to it; a walked run is the same as any run of its bytes however cut, and not the same as
  one of other bytes, fewer or more; a walked run of no slice is empty and writes nothing; a walk that hands fewer or
  more bytes than its length panics by name; a walked run asks its walker's length once, where it is made, through a
  bound, a length and a write; a run of either form is three words. `cold`: `put_run` writes what the run's own
  write writes, in every room. `table::walker_tests`: a table writes and counts a walked run as it does the run laid
  out.
- `sce-build` (`forge_conformance`): a generated codec's parts written from a walked run write the frame of the same
  chunks laid out, length prefix included, printed, printed cold and as a table.
- `forge-conformance` (`forge_bytes_as_a_run_of_slices`): the query's parameters walked write the frame of the same
  slices laid out.
- `nostd-mcu` (`scripts/codec_frame_probe.sh`): a reply's encode and the encode of an entry whose byte body is
  walked are each read to a worst-case stack on `thumbv7em-none-eabihf` with every call through a walker stated and
  no allowance, and no frame of either chain holds a whole inline list.

## Amendment of 2026-12-09: a list's walk counts its own entries

A downstream consumer measures that a C library it ships holds no panic path, and found the stop of a list's walk
(`entries_changed`) in every encode of a list it writes, though each of those lists is a slice whose walk cannot
disagree with its count. The walk held a count beside its entries and tested the one against the other at every
entry, so the stop was in the code of every walk, whatever the walk was.

Section 4's analysis stands, and both exits it refuses stay refused. An error cannot be carried: the printed
writer's error is the sink's own, `Infallible` for a counter, a growing buffer and a measured window. A walk that ends
early or late in silence writes a frame no reader takes, which is worse than a stop.

What changes is where the count is read. `BoundedIter` holds no count of its own: it walks an `ExactSizeIterator`, and
its length is that walk's own, so the count a codec writes before the entries and the entries it then writes come
from one walk and agree by construction. A source's list accessor is typed so
(`BoundedIter<impl ExactSizeIterator<Item = impl EntryForm> + Clone, MAX>`), the walk of a slice, of a profile's list
read through its slice, of a run of entries a frame lends, and every walk mapped from one is such a walk, and the
walks of a chain (`Slots`, `SkipAt`, `PlacedEntries`) report what their own state has left. None of them tests a
count, so none holds the stop.

Entries whose own walk does not count them keep the stop of section 4 and ADR 0061 section 3, in one adapter,
`CountedEntries`: a hand-written source's iterator, which `BoundedIter::counting` counts once from a clone, a view's
list, whose walk reads each entry again from the frame's bytes and ends where a read is refused, and a run's bytes
walked one by one. A walk built from a slice never instantiates it, and the runtime's tests hold that by its type.

The byte run's own stop of section 4 (`run_changed`) is unchanged by this amendment: a walked run's length is still the
sender's answer, read apart from the bytes its walk hands.

## Amendment of 2026-12-10: the stop is no panic in a release build (ADR 0219)

Section 4's stop and the amendment's `CountedEntries` stop stay where they are and stop what they stopped. What a
stop is changes (ADR 0219, D2). Each goes through the runtime's one stop, which panics with its message only where debug
assertions are on. A release build aborts the process with `std` and halts in place without it. So an image built for
release reaches no panic from a walk that disagrees with its count, and the `nostd-mcu` probe refuses one that does
(ADR 0219, D5). The reasons this ADR gives against an error and against a silent end are unchanged.

## Amendment of 2026-12-22: a walk is handed a borrowed callback of two words, `OnBytes`

Requested by the downstream consumer that implements `RunWalk`, which measured what the callback cost its images: a
closure lent as `&mut dyn FnMut(&[u8])` puts a table in the image for each closure type so lent (its drop, its size,
its alignment and its call entries), with the relocations the table carries, and a shim that forwards the call. Its
measure, not repeated here: 13 to 21 bytes for the forwarding shim, 53 to 72 for its closure, and 32 to 48 for each
table and its relocations.

`RunWalk::each` is now `fn each(&self, f: OnBytes<'_>)`. `OnBytes<'a>` (in `sce_forge_runtime::codec` and
`sce_forge_runtime::table`, beside the lent types of `table::layout`) is two words: the address of a function and the
context it is called with, the closure lent, erased to a non-null pointer, and a `PhantomData<&'a mut ()>` that holds
the borrow. `OnBytes::new(&'a mut F)` for any `F: FnMut(&[u8])` keeps the address of one function made for that `F`,
which casts the context back to `F` and calls it; `OnBytes::call(&mut self, bytes)` is safe; `OnBytes::reborrow`
lends the same callback for a shorter while, to each of several walks in turn. It is handed by value, two words in
two registers, as the fat reference it replaces was.

It is sound because the function is the one for exactly the closure the context points at (both are set together
by `new`, never written again, and copied together by a reborrow); the lifetime keeps the closure alive and its owner
away from it while the callback lives; `call` takes `&mut self` and the type is not `Clone`, so no two calls of one
closure overlap; and the raw context makes the type neither `Send` nor `Sync`, since whether the erased closure may
cross a thread is not known. The type's documentation states this argument and the reading of it under the borrow
models Miri checks, and its unit tests and three doctests that must not compile (not `Send`, not `Sync`, the closure
used while lent) hold it.

- **What an image holds.** For each closure type lent to a walk, one function, the call through the context; no
  table, no shim, no relocation of a table. The write of a walked run (decision 8) lends one closure, so an image that
  writes walked runs holds one such function where it held a table and a shim.
- **The stack reading (decision 8) follows the new call.** A walk's `each` reaches, through the callback, the function
  made for the closure `write_walked` lends, `table::layout::hand::<bounded::write_walked::{closure#0}>`, and that
  function, or the closure where it is not inlined into it, writes the slice through the sink's presentation.
  `scripts/codec_frame_probe.sh` states those pairs (`--dyn`) in place of the pair that named the closure.
- **What stays.** No byte any codec writes changes; no golden or template moves, since no generated code implements
  or calls a walk. `FrameRun`, its forms, its length and its write are as they were, and `FrameRun` stays `Copy`,
  `Send` and `Sync`.

Refused alternatives:

- **`&mut dyn FnMut(&[u8])`, as it was.** The table and the shim are the cost the request removes.
- **`each` generic over its closure (`fn each<F: FnMut(&[u8])>`).** No table either, but a generic method makes
  `RunWalk` no trait object, and a run lends its walker as `&dyn RunWalk` so that a run's type, and so its writer, is
  one (decision 2, and this record's first refused alternative).
- **`&mut OnBytes<'_>`.** A pointer to the two words, read through on every call, and the borrow of a callback the
  walk would own: the value is as cheap to hand on, and `reborrow` lends it for a while where a walk needs it again.
- **An `unsafe` callback type a walk implements by hand** (a raw function pointer and context in the trait's own
  signature). Every implementor would write the cast the runtime writes once, and could get it wrong.

Verification: the unit tests of `table::layout` (a callback hands each slice to the closure it lends, in order; a
reborrow hands to the same closure; two closure types each call their own; a closure that captures nothing is called;
the callback is two words, its absence too; every walk the runtime answers hands its slices through it), the
doctests of `OnBytes`, and every test of a walk listed under Verification above, each walk now written over the
callback.

## Measured

Nothing yet. The consumer reads the codec job of its images at the landing SHA and records it here.
