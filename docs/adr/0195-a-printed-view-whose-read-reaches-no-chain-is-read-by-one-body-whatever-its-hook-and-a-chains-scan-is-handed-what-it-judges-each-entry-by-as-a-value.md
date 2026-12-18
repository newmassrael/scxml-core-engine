# ADR 0195 — A printed view whose read reaches no chain is read by one body whatever its hook, and a chain's scan is handed what it judges each entry by as a value

- Status: Proposed (2026-12-06), under the owner's standing rule: the most long-term correct, textbook structure, cost
  ignored, decided rather than asked. Each decision is accepted on the criteria of section "Acceptance", which are
  fixed here, before any measurement of this record, in the form of ADR 0168 and ADR 0171: a decision that passes them
  is accepted with no further acceptance step; one that fails a criterion is withdrawn as section "What follows a
  failed criterion" says. Decisions 5 and 6 and the second half of decision 7 are conditional: each names what the
  consumer measures and what it decides, and is taken by an amendment of this record once that is measured.
- Amended 2026-12-06 on the consumer's figures (section "Amendment 2026-12-06"): decision 2 holds on its first row,
  decision 6 is not taken, and decision 8 is added, with criteria of its own fixed before its measurement.
- Amended again 2026-12-06 (section "Decision 8 withdrawn"): decisions 1 and 2 pass the size criterion on all three
  of the consumer's images; decision 8 fails its criterion 1 on one image and is withdrawn.
- Date: 2026-12-06
- Amends: ADR 0173 decision 4, as amended 2026-11-30 and 2026-12-02 (a view's chain is scanned by one routine per entry
  walk and hook): what the scan hands each entry it counts to is a value the scan is handed, not a type it is
  instantiated at, so the scan is `walk_chain_with::<W, H, A, K>` and `walk_chain::<W, C, H, K>` (decision 2). ADR
  0130 and ADR 0171 (a view reads with `read_with`, `read` being that read with `()`): a printed view no read of
  which reaches a chain reads its body in `read`, and its `read_with` is that read (decision 1).
- Amended by: ADR 0225, D7 (2026-12-18): what a scan judges each entry by is a value the keep of its site holds
  (`Kept::judging`), not an argument of the walk, and a chain's first entry is kept by the keep itself, so
  `KeepFirst` is gone; a view's read walks a chain whose rule is data through its hook (`ChainHook::walk`).
- Related: ADR 0180 D1 (the build's lists decide which codecs stay printed), D2 (every public type is the same text in
  every build), D3 (one encoder, over an erased sink) and D4 (a table's hook is a trait object); ADR 0137 (a body read
  from one site is held in place); ADR 0140 (the forms held in place on the hot path); ADR 0065 section 6 R8 (the law
  of a list is judged by the scan that counts it); ADR 0168 (acceptance by the consumer's measurement).
- Requested by: a downstream bare-metal consumer, 2026-12-05 (its codec size requests R1 to R3, and three proposals of
  its own, judged in decision 7), under the owner's standing rule.

## Context

The consumer's codec job on its cooperative no-std API image grew by 9,786 B over the pin move that brought ADR 0180's
tables (`1121462803` to `b0b4161823`, 690 commits, the whole of ADR 0180's landing among them), of which lines of
`table::layout` were 4,027 B. Measured again at its pin `47a3e50b32b`, the move is still 7,653 B, and the
`table::layout` lines are 2,918 B over 45 bodies, held in place in each message's read. Its requests:

- **R1, one body per visitor.** Copies of one body made once per type of what it calls:

  | copy | bytes |
  |---|---:|
  | `ExtEntryView::read_with::<ChainAdmission>` | 262 |
  | `ExtEntryView::read_with::<()>` | 262 |
  | `walk_chain_with` over the extension entry's walk, two instances | 793 + 232 |
  | `ExtEntryWire::write_parts_in`, over `TxSink` and over `Layout` | 331 + 322 |

- **R2, the large read bodies.** `MsgPutView::read_with::<ChainAdmission>` 1,793 B, `QueryExtEntryView::read_with`
  1,205 B, the wire expression's 545 B, the reply's 534 B, the query's 474 B and the delete's 431 B: why so large, and
  can a table's interpretation shrink them with no loss of receive instructions.
- **R3, `table::layout`.** What its lines are for, whether the no-std twin needs them, and whether they can be a
  feature or smaller.

What follows is read from the source: this repository's runtime and generator, and the consumer's generated tree at
its pin, which it commits.

### R1: what each copy is a copy of

A Rust generic is compiled once for each type it is instantiated at, whether or not the body uses the type; a trait
object is compiled once and called through its table of functions, one indirect call per call. Which is right for a
parameter depends on how often its body calls it and whether the body uses it at all.

- **The entry's read never uses its hook.** The extension entry's view reads its header and dispatches to three arm
  bodies, a unit, a ZInt and a byte string, none of which holds a chain. Its `read_with<H>` takes the hook only to
  hand it to the arms, and nothing it reaches shows the hook an entry. The chain's scan reads each entry with the
  consumer's hook (`ChainAdmission`); every walk of the list after the scan (`ListWalk::read`) reads it with `()`,
  so no entry is shown twice. The one body is compiled for both: the two 262 B copies are the same instructions.
- **The scan is an instance per walk, hook, judge and admission.** `walk_chain_with::<W, H, J, A, K>` hands each
  entry it counts to `judge: &mut J`, and a view's read declares `J` beside the scan: `()` where the list has no
  law and the view notes nothing of it, the runtime's `Judging` where it has a law, and a `Noted` struct of its own
  where the view notes a kind a later gate asks for, keeps the first entry, or keeps the entry of a known identity
  (ADR 0180 D6). The consumer's tree scans 36 chains: 31 over `ExtEntryWalk`, 4 over `ExtEntryHeldWalk` (the form
  held in place of ADR 0140, in the put, the push, the delete and the transport frame header), and one, the query's,
  by its typed rule. Every one of its tables admits every entry (`AdmitsEvery`). Every judge is `()` but three: the
  put's, a `Noted` of the chain's notes, on both walks; the extension envelope's, a `Noted` of its first entry; and
  the query's, a `Noted` of its law. Each site that notes something is an instance of its own: the count of
  instances grows with the sites a set holds, not with its walks. Whether the consumer's two instances are one walk
  with two judges, or one per walk, the generic arguments of their symbols say.
- **The writer is generic over its sink.** `write_parts_in<K: SceSink>` is compiled for each sink an image writes the
  codec through, and the consumer writes the entry through two of its own: `TxSink`, whose error is `CodecError`,
  and `Layout`, whose error is `Infallible`. The sink is called once per field written.

The three parameters differ in how often they are called: the hook once per chain entry, the judge once per entry
counted, the sink once per field. A trait object adds one indirect call per call; it is the right price for the judge,
which a body calls as rarely as the hook, and the wrong one for the sink, which every field write of the send path
calls. The hook needs neither: where it is used it is used rarely, and where its body does not use it, it is no
parameter of the body at all.

A per-view hook as a trait object was considered and is rejected (decision 3): a view hands its hook to each body it
reads, each of which asks for its own hook trait, and handing a `&mut dyn {Parent}Hook` on as a
`&mut dyn {Child}Hook` is trait upcasting, stable from Rust 1.86, past the runtime's 1.85 and the consumer's 1.83;
without it each hand-over is a call through the parent's table on the receive path, once per body read.

### R2: what a large read body holds

A printed body is its own fields; each body its set reads from this one site, held in place (ADR 0137); the call of
its chain's scan; the conversion of each gated local from the `Option` the read decides it as into the view's
`Maybe`; and the view built once from what its reads return (ADR 0128). Counted in the consumer's tree:

| body | bytes | lines | bodies read | `Option` to `Maybe` | scan | of note |
|---|---:|---:|---:|---:|---|---|
| put | 1,793 | 103 | 3 | 4 | by table, a `Noted` | a group of two shapes by a noted kind, a guard that builds the whole default view on a refusal |
| query extension entry | 1,205 | 27 | 2 | 0 | none | both arm bodies are read from this site alone, so both are held in place; its header is a cold field read |
| wire expression | 545 | 32 | 2 | 0 | none | two arms |
| reply | 534 | 48 | 3 | 2 | by table | two cold field reads |
| query | 474 | 62 | 0 | 4 | by its rule, a `Noted` of the law | four cold field reads |
| delete | 431 | 39 | 1 | 2 | by table | |

A table's read would replace each with the walker's interpretation of its rows (ADR 0180 D3): the body's bytes leave
the image and each row of each frame read costs the walker's dispatch on the receive path. That is the trade ADR 0180
D1 already gives the build's lists to make, codec by codec, by the consumer's own instruction and byte rows; there is
no form that is the printed body's instruction count at the table's size. The query extension entry is the one whose
size is mostly another body's: its arms, held in place because it alone reads them.

### R3: what the `table::layout` lines are

They are not the walk. The walker's decode and encode are one function each, out of line and generic over nothing
(`walker::decode`, `walker::encode`), and each entry point of a table codec is one call of them held in place
(`e9ae49b7966`, ADR 0180 D8). The lines of `table/layout.rs` held in place in a printed body are the stated layouts
of the public types: `Maybe<T>`, a gated field, `#[repr(transparent)]` over a `#[repr(u8)]` enum whose tag is the
presence flag, and `FrameSlice<'a, T>`, a lent run as a `#[repr(C)]` pointer and count. A table's walker writes a
field at the offset its row states, which an `Option<T>` or a slice, whose layouts the compiler chooses, has none of,
so a gated field is a `Maybe` and a lent run a `FrameSlice` in every build, printed or table (ADR 0180 D2). Held in
place in a printed read are `Maybe::from(Option)` (a test of the `Option`, then the tag and the value written),
`Maybe::some` and `none`, `FrameSlice::new` (two stores), and, in the consumer's own code that reads a view,
`as_option` and `into_option` (a test of the tag).

- **The no-std twin needs them**: its views are the same types, and its tables are what the layouts are for.
- **They cannot be a feature**: Cargo unifies a crate's features across the graph, so a feature that changes a public
  type changes it for every crate that names it, the consumer's code among them; ADR 0180 D1 and D2 hold that no
  `cfg` and no feature decides a public type.
- **They may be smaller where the read builds the `Maybe` itself** rather than an `Option` it converts: the
  conversion's test is the read's own decision made twice. How much of the 2,918 B the conversion is, against the
  stores that remain and the consumer's own reads, the line table says (decision 6).

## Decisions

### 1. A printed view no read of which reaches a chain is read by one body whatever its hook

A view's read reaches a chain where its codec holds a `<sce:tlv-chain>` or holds a codec whose read reaches one: an
embedded body, a variant's arm, a list's entry (`CodecModel::reaches_chain_with`, one predicate for the generator
and for the enrichment of each import, `ImportContext::codec_view_reaches_no_chain`, as the view's lifetime is
decided). An import whose read cannot be resolved is taken to reach one.

A printed view whose read reaches none reads its body in `read`, which reads each body it holds with `()`, and its
`read_with<H>` is `#[inline(always)]` `read` under the name every view reads with a hook: one body for every hook,
compiled once. The attribute its sites give the body (ADR 0137) is `read`'s. A view whose read reaches a chain keeps
its body in `read_with`, and its `read` is that read with `()`, as before; a view read by its table keeps its read
as ADR 0180 D4 prints it, since the walker is one body already and takes its hook as a trait object. The forms held in
place on the hot path (ADR 0140) are unchanged: they are held in place where they are called and compiled with their
caller. No public declaration changes text: `read`, `read_with`, `decode_with` and the hook traits are what they
were. The alias view, a codec that is its own view, already reads this way.

### 2. A chain's scan is handed what it judges each entry by as a value

`walk_chain::<W, C, H, K>(reader, hook, scan, judge)` and `walk_chain_with::<W, H, A, K>(reader, rule, hook, scan,
judge)` take `judge: Option<&mut dyn Judge<W::Entry<'f>>>`: `None` where the list has no law and the view notes
nothing of it, `Some(&mut _law)` where it has a law, and `Some(&mut Noted { .. })` where the view notes something,
the struct its read declares beside the scan as before. The scan tests the judge once per entry it counts, and calls
it through its table where there is one. The chain's admission stays a type (ADR 0173 decision 4 as amended
2026-12-02): an image links the judgement of an admission only where one of its chains states one, and the test it
would replace is per entry. So the scan is one instance per entry walk, hook and admission, whatever each site notes.

The judge is the scan's one indirect call. Its callees are the runtime's `Judging::judge` and the `Noted::judge` of
each site that notes something, each of which reads no frame and calls no read, so a tool that bounds an image's stack
resolves the call by the impls of `Judge` the generated tree holds, a set the generator writes, as it resolves the
table hook's (ADR 0180 D4) and the erased sink's.

### 3. The hook stays a type parameter

Rejected: the per-view hook trait as a trait object (`&mut dyn {Codec}Hook`). The hook trait asks for a `ChainHook`
of each entry type its read reaches, whose `ADMITS` is an associated constant, which no trait object has; a
dyn-compatible twin of it, and an upcast or a call through a table per body handed the hook (section R1), would put an
indirect call on every body read of the receive path to remove copies that decisions 1 and 2 remove with none: the
measured copies are of a body that does not use its hook and of a scan whose judge is a type per site. A view whose
read reaches a chain and is read with two hook types is still two copies; the consumer reads each such view with one.

### 4. A printed writer stays generic over its sink

Rejected: a printed writer over `&mut dyn SceSink<Error = CodecError>` entered through `ErasedSink`. A writer calls
its sink once per field, so erasing it puts an indirect call on every field write of the send path, which is what a
printed writer is printed to avoid (ADR 0061, ADR 0138). The one-body writer exists already: a table's encode is one
function over an erased sink (ADR 0180 D3). A codec an image writes through two sinks, whose second copy costs more
than its printed write buys, is a table of that build (ADR 0180 D1), or is written through one sink type. What the
consumer measures to choose is in section "What the consumer measures".

### 5. The large read bodies are the build's to place (conditional)

No form is added. Each of the six bodies is printed or a table by the build's lists (ADR 0180 D1), chosen by the
consumer's rows: a body moves to the table list where its codec job falls and its receive instructions do not rise.
This record takes no position on which, since that is the consumer's workload; it records why each is the size it is
(section R2), and it decides nothing about the guard that builds the default view on a refusal, which is the put's
alone and is off the path of a frame that reads whole.

### 6. A read builds the `Maybe` it decides (conditional)

Where the consumer's line table shows that `Maybe::from(Option)` and what it holds in place are more than half of
the `table::layout` lines of its codec job, the generator writes each gated local of a printed view as the `Maybe`
itself, `Maybe::some` where the gate holds and `Maybe::none` where it does not, and a later gate that reads it reads
it through `as_option`; no public type changes. Where they are not, nothing is changed, and the lines are the price
of ADR 0180 D2.

### 7. The consumer's proposals

- **(i) The table walk out of line, one body per direction (estimated -1.5 to -2.5 KB): rejected, as already so.**
  `walker::decode` and `walker::encode` are each one function out of line, generic over nothing, for every table
  of the image, and each entry point is one call held in place (section R3). The `table::layout` lines are the
  representation of the public types held in place in printed bodies and in the consumer's code, not the walk;
  what can shrink of them is decision 6's.
- **(ii) The judge of `walk_chain_with` as a value, not a type (estimated -0.2 to -0.8 KB): accepted, as decision
  2.** The textbook ground: a parameter called once per entry counted, never inlined to advantage, by a body as large
  as the scan loop, is a value; the type made the instance count grow with the sites. It is a trait object in an
  `Option`, so a scan that judges nothing calls nothing.
- **(iii) A readout of the generated code that splits the tables' read-only bytes from code bytes: accepted, as the
  consumer's readout.** It judges nothing: ADR 0168's size criterion sums every allocated section, code and read-only
  data alike, and stays the one figure judged. SCE's part is conditional: a table's rows are an associated constant,
  promoted to an anonymous read-only object, which a readout by symbol name cannot give to its codec; where the
  consumer's readout reports bytes it cannot attribute so, the generator names each table in a `static` of its
  codec, which the associated constant refers to (a constant may name a static from Rust 1.83).

### 8. A run's length is one body out of line (withdrawn 2026-12-06)

`FrameRun::len`, the bytes of a lent run's slices together, is a loop over the slices, read wherever an encode bounds
a run: each printed writer of a codec whose parts hold a run reads it through `Entries::entry_count` of its
`Bounded<FrameRun>`. It is declared `#[inline(never)]`, so an image holds it once. ADR 0137 holds a body in place
where one site reads it; this one is read from as many sites as there are writers of a run, and is neither small
enough that the call costs more than the body nor read on a path where a call per run matters beside the slices it
writes. The attribute is on the runtime's declaration, so no template and no consumer's code changes; a test reads
the declaration, since Rust states no inlining a program can observe.

## Amendment 2026-12-06: the consumer's figures

The consumer measured (b) and (c) on its image at the merge base of this record's first landing (its stripped
bare-metal API library, the codecs unchanged from its main), by its size gate's line-table readout, each byte given to
the source line its inlined call is written at. Of the 2,913 B, 2,335 B are written in the generated codecs and 578 B in
the consumer's own code.

**Decision 2's row.** The image links three scan instances: `walk_chain_with` over the extension entry's walk with
the admission's rule twice, once judging nothing (793 B) and once with `MsgPutView`'s noting judge (232 B), and
`walk_chain` over the query's extensions (142 B). The first two are one walk with two judges, so the first row of
the prediction holds for them: decision 2 makes them one instance, and the size falls by about the smaller one, less
the test and the call it adds. The query's scan is a walk of its own and stays one instance.

**Decision 6: not taken.** Of the 2,913 B the line table gives `table::layout`, `Maybe::from(Option)` with what it
holds in place is 305 B in 17 copies (76 B of them in the consumer's code), under half; `Maybe::as_option` is 729 B
in 26 copies, a read of a value at about 13 B a site, which neither decision 6 nor a body out of line would make
smaller; `Clone` is 223 B and `FrameSlice::as_slice` 190 B. The lines are the price of ADR 0180
D2, as decision 6 says where its condition fails.

**Decision 8: added.** The largest function is `FrameRun::len`, 1,459 B in 6 copies, every one held in place in a
generated printed writer through `entry_count` (the encoding, extension buffer, timestamp, buffer slice, error and
put codecs, the query's among them), on the send path alone; the consumer's code reads it nowhere. Decision 8 makes
them one body.

### Decision 8's criteria (fixed before its measurement)

Accepted at its landing when, measured as the criteria above measure it, against the merge base:

1. **Size.** The bytes of every allocated section with contents in the stripped file are lower by at least 1 KB, and
   `table::layout`'s lines in the line table are lower by at least 1 KB.
2. **Send.** The callgrind of one sent message is not higher in any function but the writers that bound a run and
   `FrameRun::len` itself, and in those by no more than 6 instructions for each run an encode bounds (the call, the
   return, and the entry and exit of a function of one argument).
3. **Receive.** The callgrind of one received message is not higher: no read bounds a run.
4. **Stack.** The image's stack bound is not higher by more than one frame of `FrameRun::len`.

A failure of criterion 1 or 2 withdraws decision 8, by the record that repairs it.

Prediction: one body of about 80 B and six calls of about 8 B each in place of 1,459 B, so about -1.3 KB, all of it
in the codec job.

## Decision 8 withdrawn

The consumer measured decisions 1 and 2 at their landing (cd701c3f5ab) against the merge base, and decision 8 at its
landing (eb82d6dd00c, measured with 7d3db38018c, which changes no generated file) against cd701c3f5ab, each on its
three images, by symbol sums.

**Decisions 1 and 2: criterion 1 holds.** The images are 457 B, 483 B and 334 B smaller. The two instances of the
extension entry's scan judging nothing are one (-831 B, +922 B with the admission's rule), and each printed read
that reaches no chain is one body: `WireexprView` (545 B, renamed), `ExtEntryView` (two of 262 B, now one),
`QueryExtEntryView` (-1,205 B, +1,244 B). Criteria 2 to 4 are read from the consumer's receive lane and stack
bound when it measures them.

**Decision 8: criterion 1 fails.** Two images are smaller, by 1,156 B and 1,148 B, almost all of it in the writers
the length was held in place in (`RequestWriter::write_layout` -712 B, `MsgPutWire::write_printed` -392 B). The
third image is 271 B larger: with the length out of line its writers are smaller, and the compiler holds other
bodies in place in them (`lay_push` +152 B, `write_init` +136 B). Criterion 1 asks every allocated section to be
lower by 1 KB, so it fails on that image; criterion 2 cannot be read until the runs a get bounds are counted (its
send rises by 13.9 instructions), and is not needed for the verdict.

So decision 8 is withdrawn, as section "What follows a failed criterion" of its criteria says: `FrameRun::len` is
declared with no inlining attribute again, and its test is removed. Two forms were weighed and not taken. An
attribute on each generated writer that bounds a run would fix by hand what the build's lists place (ADR 0180 D1).
A `cfg` that keeps the length in place on some builds would make the runtime's text differ by build (ADR 0180 D2).
The measurement shows that the choice depends on what else each writer holds. That choice is the compiler's cost
model, on the image it builds, and no fixed attribute in the runtime makes it rightly for every image.

## Acceptance

### Criteria (fixed before any measurement of this record)

Each of decisions 1 and 2 is accepted at its landing when, measured as ADR 0168 measures (the consumer's main and a pin
branch, one toolchain, one build, the same case; the merge base of the landing the baseline):

1. **Size.** The bytes of every allocated section with contents in the stripped file are lower in total for the two
   decisions together, and the codec job of the size ledger is lower; static RAM is not higher.
2. **Receive.** The callgrind of one received message, collected inside the entry that takes it (ADR 0168, amended
   2026-11-30), is not higher in any function but the chain scan's instances and the judges they call. Those are not
   higher by more than what decision 2 adds by design, counted here before any measurement: 2 instructions for each
   entry a scan with no judge counts, and 8 for each entry a scan with a judge counts (the test, the call through the
   table, the return and the judge's own entry and exit). A message with no chain entry is not higher at all.
3. **Send.** The callgrind of one sent message is not higher, with no tolerance: no write is touched.
4. **Stack.** The image's stack bound is not higher, its tool resolving the judge's call as decision 2 says.
5. **SCE.** The goldens the two decisions move regenerate, compile and round-trip; the conformance sets with and
   without hot roots compile with and without views; no `pub` declaration of a generated view changes text.

### What follows a failed criterion

A failure of criterion 2 in the scan withdraws decision 2: the judge is a type again, by the record that repairs it.
Decision 1 adds no instruction to any path, so a failure of criterion 2 elsewhere is a defect of the landing, not of a
decision. A failure of criterion 1 with both decisions in reads the attribution below before anything is withdrawn.

### Prediction

| change | bytes |
|---|---:|
| the entry's read, one body (decision 1) | -262 |
| the scan, if the two instances are one walk with two judges (decision 2) | about -200: the smaller instance, less the test and the call it adds and the judge out of line with its table |
| the scan, if they are one per walk | 0 |
| the writers (decision 4) | 0 |

So -0.26 to -0.46 KB on the image as it stands. The scan's part holds for every site a later document adds that notes
something. Receive: unchanged for a message with no chain entry, and within criterion 2's count for one with entries.

## What the consumer measures

- Criteria 1 to 4 at each landing's SHA, by its size gate's case and its cachegrind lane, against the merge base.
- The generic arguments of each `walk_chain_with` and `walk_chain` instance its image links, demangled, before and
  after decision 2, which say which row of the prediction holds.
- For decision 5: each of the six bodies moved to the table list in turn (by its lists, ADR 0180 D1), its codec job and
  its receive instructions; a body moves where the job falls and the receive does not rise.
- For decision 6: the line table's attribution of the 2,918 B of `table::layout` by function (`Maybe::from`,
  `some`, `none`, `as_option`, `into_option`, `FrameSlice::new`, `Clone`, `Default`), split between the
  generated reads and its own code.
- For decision 4: the extension entry moved to the table list, its codec job and its send and receive instructions.
- For decision 7 (iii): its readout, and whether the tables' bytes are attributable to their codecs by symbol.

## Consequences

- `walk_chain` and `walk_chain_with` take one type parameter fewer and the judge as a value: code that calls them by
  hand passes `None` where it passed `&mut ()` and `Some(&mut judge)` where it passed `&mut judge`
  (`docs/SCE_CODEC_CONSUMER_MIGRATION.md`).
- Every generated Rust view that scans a chain changes text, and every printed view whose read reaches no chain moves
  its body from `read_with` to `read`; a consumer regenerates, and changes no line of its own code but a hand call
  of the scan.
- The chain module's rule stays a type or data with no function pointer; the judge is the scan's one indirect call,
  whose callees the generated tree states.

## Order of the changes

1. This record, and its amendment of ADR 0173 decision 4.
2. Decision 2: the runtime's scan, the generator's judge, the migration section.
3. Decision 1: the generator's predicate, the enrichment of each import, the view template.
4. The goldens and the consumer's tree regenerated, and the consumer's measurement of criteria 1 to 4.
5. Decisions 5 and 6 and decision 7's second half, each by an amendment of this record on the consumer's figures.
6. Decision 8: the runtime's declaration and its test, then the consumer's measurement of its criteria.
7. Decision 8 withdrawn on that measurement: the attribute and its test removed.
