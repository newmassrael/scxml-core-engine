# ADR 0180 — A codec is printed or is a table of its value's layout, both from one plan, and every table is read and written by one interpreter

- Status: Proposed (2026-12-02), under the owner's standing rule: the most long-term correct, textbook structure, cost
  ignored, decided rather than asked. Each step is accepted on the criteria of section "Acceptance", which are fixed
  here, before any measurement of this record, in the form of ADR 0168 and ADR 0171: a step that passes them is
  accepted with no further acceptance step; a step that fails one is followed first by the record that repairs it.
- Step 2 built (2026-12-02): the runtime's `CodecTable` and row forms, `Maybe`, `FrameBytes`, `FrameText`,
  `FrameSlice`, the sealed `TableLayout`, `TableHook`, `ErasedSink`, the one `decode` and `encode` with `read`,
  `read_hooked`, `read_in_place`, `write` and `measure`, and the stated layouts of `sce-portable-bytes`' storages,
  which its typed collections now write through the same functions (`sce_portable_bytes::raw`). Where the text
  left a shape open the code reads it this way: `decode` is also handed the inputs a nested body or a list's entries
  are given; an owned table's key carries its profile, one codec at two profiles being two layouts; `write` answers a
  sink's own refusal as the `CodecError` it converts to; `CodecTable::new` computes the depth, the fewest bytes,
  whether the value owns an allocation and whether a frame is read into it, rather than being told them; an entry of
  a list held below its bound and past its capacity is read into the walker's spare place of `SHOWN_ENTRY_BYTES`
  and dropped there. The pad, chain and variant rows come with steps 3 and 5.
- Step 3 built (2026-12-02): the generator lowers a positional codec's plan to the rows of its owned type's table
  (`rust_table`), lays out every positional value and owned form `#[repr(C)]` with each gated field a `Maybe`, holds
  the lent profile's byte strings and texts as `FrameBytes` and `FrameText` and the inline profile's lists as
  `BoundedList`, and prints the sealed impls carrying the table, to whose entry points a codec off the hot path routes
  its reads and writes; `forge_table_differential` and `forge_table_round_trip` hold each table codec of the
  catalog to its printed form (D8). Where the text left a shape open the code reads it this way: the trait is two,
  `TableType`, which has no lifetime and through which a value is written and counted, and `TableLayout<'f>`, through
  which a frame of `'f` is read; a profile states its lists for each entry type (`StatesList`) as it states its byte
  strings and texts, and `LendsFor<'f>` says which frames it reads; what a table asks of a profile is the codec's
  `{Codec}Stated`, declared in every build beside its storage traits, which ask none of it; a read asks
  `{Codec}From<'f>` and a write `{Codec}Write` in every build, and where the build reads and writes the value by its
  table the impls of those traits ask `{Codec}Stated`, so no public signature depends on the build's lists, a read of a
  codec that holds one asks it through `{Codec}From<'f>`, and a profile with a container of its own holds every codec
  the build keeps printed (D2); each row's place is checked by a `let` of function-pointer type, and the fields'
  exhaustiveness by a destructure, inside the impl's table; a codec whose forms no table states stays printed and its
  unit says why in every build, a codec it holds counted as one a table states; a build names what it keeps printed
  with `--printed`, and a deployment takes the build's lists, stating its profile only where its tree states layouts;
  ADR 0155's printing is retired in this step, ahead of step 7, its cold codecs printed until their tables land. No
  row is a pad, a chain or a variant yet: a codec that needs one stays printed until step 5.
- Step 4 built (2026-12-03): `Bytes` and `Text` are `Bounded` over `FrameBytes` and `FrameText`; a view of its own
  is `#[repr(C)]` with each gated field a `Maybe`, and its lists are `ListView`s, which a row holds as
  `Held::Span`; the generator prints the view's table beside the value's, the same rows at the view's places, and a
  view reads and writes by it wherever the value does; `forge_table_differential` holds each such view of the
  catalog to its printed form. Where the text left a shape open the code reads it this way: a view's list is read by
  reading each entry into the walker's spare place and keeping the frame from the first entry, the count of entries
  read whole and the inputs they were handed, and is written by reading each entry again from that run, a run that
  holds fewer entries than its count refused as `InconsistentSource`; the count is a `u32`, so a count past it is
  refused as one past the bound, whatever bound the list states, by the printed scan of a view as by the walker, so
  the two forms refuse one set of frames; a codec is a table where each of its forms is
  (D1), so a view of its own has a table wherever its value has one; an entry of a view's list too large for the
  walker's spare place is refused by the table's own check where the build compiles, and that build names the codec
  printed, the generator stating no layout of its own; a table reaches no chain until step 5, so a view read by its
  table shows its hook nothing; `NonEmptyListView`, the list of a chain closed by an entry flag, is stated with the
  chains in step 5.
- Step 5 built (2026-12-03): a chain is a row over the list it fills, scanned by the `ChainScanTable` its layout
  prints from the context the printed scan reads, and, in the view of a document that states what the chain admits,
  judged by its `ChainAdmit`: the walker reads each entry by the entry's table, judges it before it shows it to the
  hook, and writes the flag that says another entry follows; a view's list of one entry or more (`NonEmptyListView`)
  is `#[repr(C)]`, its first entry held in place (`Held::Headed`). A variant is a row over its value's enum, which is
  `#[repr(C, u8)]` in every build wherever a table can state the codec, read by its table or not (D2), each arm's
  discriminant its place among the arms and the default arm last, its unknown tag `#[repr(transparent)]`: its tag is
  the bits of a number a row keeps, into which the encode derives the tag of the arm the value holds, keeping the bits
  `tag-except` leaves out, or the tag its caller hands it (`read_handed`); its arms are `VariantRows` by ascending
  tag, each body read by its own table at its offset in the enum; an arm under a build feature is a body a build
  without the feature refuses (`ArmBody::NotBuilt`). A field past a byte no field holds states its padding, read past
  and written as zeros. Where the text left a shape open the code reads it this way: the owned value's read judges no
  entry by what its chain admits, as the printed eager read judges none, and the view's does; a view read by its table
  shows each chain entry to its hook through `{Codec}TableHook`, which answers as the hook trait's `ChainHook` of the
  entry's type, so an arm's codec, through whose hook trait the view answers, states its layout as the codec its arm
  holds does; an arm's entry is the table's `write` of a value holding that arm, the printed `encode_{arm}` entries
  kept until step 6 states parts; a body its caller's tag dispatches is a table where the variant hands it the bits of
  its tag at the default arm, a known arm whose tag fixes those bits holding the one arm of the body they name, and
  stays printed where a field or a list holds it, where no row hands it a tag, or where the encode derives the bits
  from the arm the body holds; a variant whose tag is a byte its arm's body reads again stays printed; a codec of no
  field is a table of no row, so a codec that holds one is a table as it is with any other body; the hook trait's
  answers and `{Codec}TableHook` are declared in every build, the same items whichever codecs it names hot (D2), and a
  view no table of its build reads answers by the codecs it hands its hook to alone.
- Step 6, D6 built (2026-12-03): `<sce:known keep="<field>">` (`schemas/sce-forge-ext.xsd`, where `<sce:known>` is
  declared, and the forge AST's `TlvKnown.keep`) names a field the view adds, a `Maybe` of the entry's view, which a
  name of a field of the codec or of another kept identity may not be. A view read by its table keeps the entry in
  the walk, by the `KeptEntry` places its `ChainAdmit` carries (`ChainAdmit::keeping`); a printed view keeps it in
  the one scan of the chain. Where the text left a shape open the code reads it this way: the printed scan hands each
  entry it counts to one value (`Noted`, a struct the read declares with the runtime's `Judge` for the entry, so the
  scan's routine is handed no function), which judges the list's law, notes the kinds the later gates and the
  group ask for (`ChainNotes`), keeps the first entry of a list of one entry or more and the kept entries; the scan
  answers its count and where its first entry ended (`ChainScanned`); a group's chain is refined by those notes
  (`Chain::from_scan`, `place_noted`) and a list of one entry or more is made of the kept first entry
  (`NonEmptyListView::scanned`), so a hooked read walks no chain twice. `Chain::new`, `Placed::new` and the lists'
  `OfKind` stay for what reads a list a value holds and no scan: the eager read, a value made by default and a
  projection from one form to another. Every other backend refuses a document that states `keep`, naming the
  `<sce:known>`, before the admission it refuses. A known identity whose entry is kept under `repeat="last"` is
  kept as the last read whole, whether or not a participant's hook was shown it. Since 2026-12-17 the places are the
  table's row's, by the rank the admission answers, and a printed view declares no `Noted` (docs/adr/0229, D8;
  docs/adr/0225, D2).
- Step 6, D5 built (2026-12-03): a positional codec's parts, `{Codec}Parts<'a>`, are `#[repr(C)]` with each gated
  field a `Maybe`, and carry a table of their own (`TableForm::Parts`), which the encode alone reads: a number or a
  flag at its place, a byte string as `Bounded<FrameRun<'a>, ..>` (a row of `Form::Run`, written and never read), a
  text as `FrameText`, a body's parts in place, a list's entries as `FrameSlice<'a, T>` of their parts and an arm as
  the variant's parts (`{Codec}PartsBody`); a number the encode derives (a length, a count) is a row of no place.
  `{Codec}Source` presents each field in the type the parts hold it in, and a consumer's value reaches the encode
  by filling the parts (`{Codec}Parts::of`); `{Codec}Parts::encode` and `{Codec}Wire::encode_form` take the place
  of `encode_source`. An arm's entry is handed the envelope's parts and the parts of the arm's body, and writes from
  that one form. Where the text left a shape open the code reads it this way: the printed form writes the codec's own
  three types (the owned value at a profile, the view, the parts) through one body over `{Codec}Form`, a trait the
  runtime's `__private::Form` seals and the documentation hides, so no writer is generic over a consumer's type; a
  codec read by its table has no printed writer, each of its forms written by its table; the runtime's `FrameRun`
  holds the slices of a run and `Gathered` is removed (ADR 0171 decision 7); an arm whose body is parts makes the
  table that holds the variant one no frame is read into (`CodecTable::decodable`), as a list lent by its sender does;
  an entry each caller hands a flag input keeps the one printed writer over its forms and reads none of them into its
  parts, which a consumer still fills by `{Codec}Parts::of`. The form trait declares only what a printed body of the
  codec's own unit calls: a parent counts a body it holds by the body's `write_form` into a sink that counts, and a
  printed codec whose parts are made from any form of it reads each form into them (`lowered`) and writes the wire from
  them alone, which carries ADR 0058's amendment of 2026-11-25 from a chain's entries to every codec a parent may lower;
  a codec read by its table reads no form into its parts, so a parent lowers only a body the build prints. D5 is
  stated for positional codecs: a CBOR or a content-line codec, which no table states, keeps the writer over its
  source it had, its encode named `encode_form` as every codec's is.
- Step 7 built (2026-12-04): the runtime's `table` module is the interpreter over `CodecTable` and the vocabulary its
  rows and a chain's rule are written in; ADR 0155's walker is removed with its traits and its chain reader
  (`FieldTable`, `TableOut`, `TableSource`, `ArmSource`, `DynSink`, `read_table`, `write_table`,
  `write_table_arm`, `ChainEntries`, `HeldEntries`, `read_chain_table`), and ADR 0155 is superseded. The generator
  prints none of them and no option chooses ADR 0155's form; a codec read by its table is written by it, its
  refusals recorded as the printed body records its own. Every function of a table codec that reads or writes it, the
  read, the read in place, the view's read, each form's write, a profile's read and write, an arm's entry and the
  encode, is `#[inline(always)]` and one call, so no read or write of a table codec is a symbol of its own, whatever
  its sites; `no_hot_body_calls_a_table_and_a_table_codec_is_one_call_held_in_place` holds it with D8's last bullet.
  The walker's refusals of a table that breaks a rule, which ADR 0155's tests held of its own tables, are held of
  `CodecTable::new` and `VariantRows::new`. Where the text left a shape open the code reads it this way: the
  vocabulary that stays is `Bits`, `Gate`, `Source`, `Span`, `Carry`, `ChainTable` and `ROW_INPUTS`, each as
  data the interpreter reads, so `Bits` keeps its `whole` and `range` alone and `Gate` no evaluation of its own;
  ADR 0155's `VariantTable`, whose arms were its field tables, goes with them, a variant's rows being
  `VariantRows`, `ArmRow` and `Otherwise`, as do its `Row`, `Read`, `Derive`, `Derived`, `VariantArm`,
  `VariantDefault`, `ArmAt`, `TABLE_ROWS` and `VARIANT_ARMS`; `ChainTable::carry_from` goes, since a chain a
  table or a view's scan table states carries nothing (`ChainScanTable::new`), and a chain that carries a value from
  one entry to the next is read by its rule as a type.
- Date: 2026-12-02
- Supersedes: ADR 0155 (a cold codec is a table of its fields, read and written by one walker), which is the Rust
  backend's alone, so it is superseded whole rather than amended for one backend. Its decisions 2 and 3 (a value
  reached by the index of each row through a trait implemented per codec and per source, `TableOut` and
  `TableSource`) are replaced by decisions D2 and D3 below. Its decisions 1, 4, 5 and 6 (the cold set is the
  complement of the hot closure, identical layouts are one table, a cold chain's rule is data, a hot read never calls
  the walker) are kept and restated in D1, D2 and D4, so nothing of it is left in force by reference.
- Amends, each on the landing of the step that moves it:
  - ADR 0173: decision 1's variant row reads its arm into the value's variant at the offsets its table states, not
    through `TableOut::arm`; decision 2's inputs a value says are fields its table reads; decision 3's field forms out
    of line are the form of a codec the build keeps printed off its hot path by name (D1); decisions 4 and 5 are the
    chain row of D4, whose walk also keeps the entries a consumer reads (D6).
  - ADR 0140, amendment of 2026-11-26 ("no public type depends on hotness"): no public type depends on the form a codec
    is generated in either (D2).
  - ADR 0139 section 1: the build's declaration of what stays printed gains the codecs it keeps printed off its hot
    path (D1).
  - ADR 0058 sections 1 and 2 and its amendment of 2026-11-25: the Rust encode reads a value that has a table (the
    owned type at a profile, the view, the parts a sender fills), never a source through a generic writer (D5).
  - ADR 0077 section 7: the containers a profile answers with for a codec's variable fields state their layout (D2).
  - ADR 0130 and ADR 0173 decision 5: a chain's admission may name the field of the read's record each known entry is
    kept in (D6).
- Amended by: ADR 0203 (2026-12-08, D5): D1's "no cost model inside SCE" holds for instructions and for every build
  but one. A build that asks for `ColdCodecs::Smaller` has the generator choose each cold codec's form by a stated
  model of its bytes (a table only where it is smaller than the printed body in every type and the set pays the
  walker), and each codec's unit says the figures; hotness and `--printed` stay the build's declarations.
- Amended by: ADR 0228 (2026-12-14, D5): D3's encoder writes through a crate-private face of one slot
  (`ByteSink::put_bytes`) in place of `&mut dyn SceSink<Error = CodecError>`, and encodes each number where it writes
  it; `ErasedSink` presents a sink by that face alone and is the runtime's own, no longer a public type.
- Amended 2026-12-13 (section "Amendment of 2026-12-13"): D5's parts hold a least value the build decides,
  `{Codec}Parts::VACANT`, a constant a writer fills a place of a staged list with.
- Amended 2026-12-17 (section "Amendment of 2026-12-17"): D5's parts hold a text as the run of the texts a sender
  gathers it from, `Bounded<FrameTextRun<'a>, ..>`, held to its bound by their bytes together and written by the one
  write of a run.
- Amended 2026-12-22 (section "Amendment of 2026-12-22"): D6's field of a kept identity whose body the document reads
  by a codec, and which no feature gates, holds that codec's view of the body, read once by the walk; an observer's
  read keeps none, and such a codec is printed in every build.
- Amended 2026-12-25 (section "Amendment of 2026-12-25"): D6's body kept as its view is kept in a place its read hands
  the walk as data, of one type for the bodies of its set, so a view that keeps one asks for no walker of its own.
- Amended 2026-12-26 (D2): `Maybe::set` writes a value that needs no drop where it lies and its flag after it.
- Related: ADR 0081 (a codec's encode is planned once and each backend prints the plan), ADR 0065 section 6 (the
  refinement program; lists held within their bounds, R7, and the law on the inputs of a list's entries judged in the
  scan, R8), ADR 0077 (a declared bound is part of a field's type), ADR 0128 (every read total, one verdict), ADR 0136
  (one routine per chain), ADR 0137 (a body read by one function placed by its sites), ADR 0100 section 1.2 (a body
  dispatched by its caller's tag), ADR 0168 (one source, two forms, the tables as the oracle), ADR 0171 (an arm's
  entry; a chain's entry shown as the walk decoded it), ADR 0174 (an imported unit held to its document by a digest).
- Requested by: a downstream bare-metal consumer, 2026-12-02 (its request for one interpreter over descriptor tables,
  which restates its earlier requests SR7 to SR10 in the terms of a design with no code per codec).

## Context

The consumer's codec job, read by line table on its two cooperative no-std images (a library that holds every message
kind of its protocol, and a client that holds what a client sends and receives), is in three parts:

| part | full library | client |
|---|---:|---:|
| generated codecs | 20,370 | 11,256 |
| this runtime, inlined into them | 7,975 | 4,850 |
| the consumer's readers and writers over them | 26,447 | 13,761 |
| total | 54,792 | 29,867 |

The generated part is one printed body per codec and per kind of body. Read from the symbol table, the bodies of one
method name over the codecs' types, with the bytes past the largest of them:

| body | full library | client |
|---|---|---|
| `{Codec}View::read_with` | 9 bodies, 5,628 B, 3,380 past the largest | 6, 3,790, 1,542 |
| `{Codec}In::read_into` | 8, 1,543, 1,129 | 6, 1,079, 665 |
| `{Codec}Wire::write_envelope` | 5, 1,192, 931 | 2, 494, 231 |
| `{Codec}Wire::write_source` | 4, 1,876, 647 | 2, 389, 105 |
| `{Codec}Wire::write_source_in` | 5, 857, 572 | 3, 432, 286 |
| `{Codec}Wire::write_parts_in` | 2, 400, 187 | 2, 385, 187 |

These are not instances of one generic body: each is a different codec's printed read or write, which only the
generator can share.

ADR 0155 tried to share them for the codecs off the hot path, and the consumer measured the opposite: its client's
codec job went from 32,316 to 38,635 bytes and its full library's from 64,308 to 75,629. Two causes were read. The
walker (`read_table` 2,549 B, `write_table` 2,093 B) is a fixed cost every image that holds one table links whole.
And each table brought code of its own larger than the printed body it replaced: the value is reached by the index of
each row through `TableOut` and `TableSource`, so every codec and every source type holds four or five `match`
bodies on the row index (`number`, `present`, `said`, `write`, the stores), and a nested write went through
`DynSink`, a second instance of every nested writer. A table was data plus a trait implementation per codec, and
the implementation cost more than the data saved. ADR 0155 chose the store by index because it refused the form the
table-driven parsers use, an offset into the value, on the ground that the owned value's containers belong to its
storage profile and a write at an offset bypasses their invariants (its "Alternatives considered").

The table-driven runtimes of the protobuf family (upb, in C) keep no code per message. A message's layout is a table
in read-only data, one row per field: its number, its kind, its offset in the message's struct, its presence (a has-bit
or a oneof's case word) and, for a nested message, its table. One decoder and one encoder, each one function for every
message, read and write a field by its row. A new message costs its rows and no instruction; the runtime owns the
representation of every field it writes (its strings, its arrays), so no write bypasses an invariant the runtime did
not state.

Two shapes of the consumer's own code follow from the generated one and are asked here with it:

- **A sender's value is written from a third source form.** The consumer lays every message out from the codec's
  parts, but two messages are still composed as the codec's lent owned value, so the extension entry is written from
  three source forms, each a generic instance of its writer (140 B for the third alone on the full library).
- **Entries are read twice.** A view's chain is walked once with the consumer's admitting hook, which keeps the
  entries the dispatch reads and moves them into the reader's record afterwards; five consumer sites and one generated
  read (`MsgPutView::read_with`, after its marker field) read the entries of a chain a second time with no hook
  (`ExtEntryView::read_with::<()>`, 209 B, four of its nine calls on the full library).

## Decision

### D1. Two forms per codec, from one description; the build says which codecs stay printed

A codec of a build's set is generated in one of two forms:

- **printed**: straight-line bodies, as today, in the forms ADRs 0139 and 0140 hold in place on the hot path, or with
  each field read and written out of line (ADR 0173 decision 3) off it;
- **a table**: a `static` descriptor of its value's layout and its wire (D2), read and written by the runtime's one
  interpreter (D3).

Which codecs stay printed is the build's declaration, never the generator's estimate. The build names its hot roots
(`--inline-decode-for`, ADR 0139), whose closure is printed in forms held in place, and may name codecs it keeps
printed off its hot path (`--printed`, a list checked against the set as the hot roots are, ADR 0139 section 2), which
are printed with their fields out of line. Every other codec of a set whose build names its hot roots is a table. A
list of hot roots that names no codec (`InlineDecode::Codecs` holding none) is a declaration too: no read of the set
is hot, and every codec the build does not name printed is a table. A consumer chooses both lists by its measured
instruction and byte rows: a codec whose move to the table raises a hot-path row is named hot, and one whose table
reads larger than its printed body is named printed (the consumer's SR7). There is no cost model inside SCE, no `cfg`
and no Cargo feature: a feature unifies across a dependency graph and a `cfg` is a property of a compilation, while
the choice is a fact of one image's workload, as hotness is (ADR 0139 section 1). A build that gives no list of hot
roots (`InlineDecode::None` or `Every`) prints every codec, as today; `ColdCodecs::Printed` stays the build the tables
are measured against, every codec printed with the same roots named.

Both forms are printed from the same analysis. The table printer is a printer of the codec's encode plan (ADR 0081
sections 1 and 2) and of the read facts the printed read is printed from (the model's gates, bounds, roles and
totality), the same values the printed bodies' printers take, never a second analysis of the document; no fact of a
codec is decided twice. A generator test holds that for every codec of the conformance corpus the table's rows and
the printed body are lowered from the one `CodecPlan` and the one read context.

The table form states every form a positional encoding's plan states (D2), so a positional codec is a table or
printed by the build's lists alone. The non-positional encodings (CBOR, ADR 0101; content lines) have plans that are
trees, not row sequences, and are printed; a record of their own may give them a table form. The generator's list of
reasons a codec is not a table shrinks to those encodings and to the walker's static bounds (D3), and a generator test
holds that no codec of the conformance corpus meets a bound.

### D2. The table addresses the value, not a source

A codec's owned type, its view and its parts (D5) are `#[repr(C)]`, in both forms. ADR 0140's amendment of
2026-11-26 already holds that no public type depends on hotness; it is extended here to the form: every `pub`
struct, enum, union, trait, type alias and field a set generates is the same text whichever codecs are printed and
whichever are tables, so a consumer that moves a codec between the build's lists changes no line of its code. A value
is a value of its type, and the table is a statement about that type.

The walker writes only places whose representation is stated, by the language or by this runtime:

- an unsigned or signed integer of 1, 2, 4 or 8 bytes, a `bool`, and an IEEE float as the bits of its width;
- a declared enum, `#[repr(uN)]` with explicit discriminants, which the walker writes only after testing the value
  against the set the row holds (`UndeclaredEnumValue` past it, ADR 0099); an open set is its carrier's integer;
- a field that may be absent: the runtime's `Maybe<T>`, its presence flag first and its value initialised exactly
  where the flag is set: `#[repr(transparent)]` over a `#[repr(u8)]` enum of an absent and a present arm, which the
  language lays out (RFC 2195) as a union of `#[repr(C)]` structs each led by the tag, so the flag is the tag, 0 or
  1, and the value lies where a `#[repr(C)]` struct of a byte and the value holds it. `core`'s `Option<T>` has a
  layout the compiler chooses for every `T` but a few pointer types, so no table can state where its presence lies;
  `Maybe<T>` is the has-bit and value of the table-driven runtimes, with the conversions a reader and a writer need
  (`as_option`, `into_option`, `From<Option<T>>`, `set`, `take`) and `Clone`, `PartialEq` and `Debug` by
  its `Option` reading. It has no `Drop` of its own: it drops its value as an enum drops its arm, so it needs a drop
  exactly where `T` does, and a view whose fields need none is no borrow its frame must outlive at its drop (amended
  2026-12-05: it was `#[repr(C)]` over a flag and a `MaybeUninit<T>`, with a `Drop` that every view holding one
  carried). `set` writes a value that needs no drop where it lies and its flag after it, as the walker does, by one
  `unsafe` block over the layout above; one that needs a drop is assigned, which drops what it replaces (amended
  2026-12-26: every write was an assignment, whose arm of the enum an optimizer made whole in the frame of its caller
  before it moved it, docs/adr/0225, D7, twelfth amendment);
- a byte string and a text of a view, or of a value at the lent profile: the runtime's `FrameBytes<'f>` and
  `FrameText<'f>`, `#[repr(C)]` pairs of a pointer and a length with the lifetime of the frame they borrow, since a
  Rust slice's layout is not stable. `Bounded<L, MAX, MIN>` and the aliases `Bytes<'a, MAX, MIN>` and
  `Text<'a, MAX, MIN>` become `#[repr(transparent)]` over them, so the generated text that names them is unchanged;
- an owned byte string, text or list: `SceBytes<N, S>`, `SceString<N, S>` and `BoundedList<T, N, S>` of
  `sce-portable-bytes` at a storage whose layout that crate states. Its two list storages hold their elements in
  representations of its own, `#[repr(C)]`, in place of `heapless::Vec` and `alloc::vec::Vec`: a length and an
  array of `N` uninitialised slots for `Inline`, and a pointer, a length and a capacity for `Heap`, grown by the
  global allocator. The crate exposes their raw operations (the next spare slot, the length committed after a slot is
  written, the clear) as one function per storage, generic over nothing but taking the element's `Layout`, so a
  container is written only by the code that owns its invariants. The profile's answer for a list held at `Heap`
  (`GrowVec<T>`, today `alloc::vec::Vec<T>`) becomes `BoundedList<T, { usize::MAX }, Heap>`. A profile that
  answers for a field with a container of its own (ADR 0077 section 7) is one a table cannot address: the codec's
  layout impl (D3) is bounded by the runtime's `StatedContainer` trait (`StatedString` for a byte string or a
  text, which no row holds as a list a view reads), so such a profile fails to compile at the codec and the profile
  it names, and its build names the codec printed;
- `Bounded` and `Lawful` (ADR 0065 section 6, R8) over a list, `#[repr(C)]`, the law's start beside the list;
- a view's list or chain: `ListView<'a, W, K>` and `NonEmptyListView`, `#[repr(C)]`, the span as `FrameBytes`,
  the count and the inputs carried;
- a nested record: a generated `#[repr(C)]` type with a table of its own;
- a variant: a generated `#[repr(C, uN)]` enum with explicit discriminants, whose layout the language states (a
  `#[repr(C)]` struct of the discriminant and a `#[repr(C)]` union of the arms' payloads). The generator prints the
  private mirror of that layout beside it, and the table's arm offsets are read off the mirror by
  `core::mem::offset_of!`, the size and alignment of the enum asserted equal to the mirror's.

A codec's table is a `CodecTable`: the type's size and alignment, its identity key (the digest of its document, ADR
0174, its codec's name and its form: owned, view or parts), its depth (D3) and its rows in wire order. A row is
`static` data:

- **its place**: the field's offset (`core::mem::offset_of!`) and the kind of place above, or none for a number the
  wire carries and the value does not hold (a flags carrier, which the walker keeps in its frame of numbers only);
- **its wire form**: a fixed unsigned integer of a width and a byte order (big, little, or the target's for a native
  field), or a bit range of an earlier fixed word (a field of a fixed layout); a ZInt held to 16, 32 or 64 bits; a
  byte string or a text whose count is a bit range of an earlier row with its arithmetic (`sce:length-arith`), a ZInt
  prefix, a fixed length or the rest of the frame; a nested codec by its `&'static CodecTable` and the inputs the
  row hands it, with its length where the wire prefixes one and its alignment where the wire pads to one; a list with
  its entry's table, the source of its count and its law; a chain by its `&'static ChainScanTable` (ADR 0173
  decision 4) with its admission (decision 5) and its entry's table; a variant by its tag (a bit range of an earlier
  row, a masked tag's excepted bits cleared, ADR 0100 section 1.1) and its arms' `&'static VariantTable` (ADR 0173
  decision 1), each arm its tag, its discriminant, its body's table and the inputs the envelope binds into it, and
  the default; a padding to an alignment (a DMA alignment);
- **its presence**: always, a bit of the row that holds the flag (`sce:present-if`), its complement, or a disjunction
  of such bits; the rows a gate group holds share one gate and one `Maybe` of the group's generated record;
- **its bound**: a byte string's, a text's and a list's least and greatest count (ADR 0077; ADR 0065 section 6, R7),
  an integer's range where its read refuses one, the declared set of an enum;
- **its encode**: what the plan derives into the row (a count, a flag from a presence, a tag from an arm, the length of
  a nested body, an input a body says, ADR 0058 section 3 and ADR 0173 decision 2) and the refusals the plan's totality
  analysis names for the row (ADR 0065 section 2), each stated as data the encode checks before it writes.

The list of wire forms is closed against the plan: a generator test fails when the plan of any positional codec of
the conformance corpus holds a form no row form states. A variant arm compiled under a build feature (ADR 0072) is a
row in every build, its table chosen by `#[cfg]` on two `const` items: the arm's body where the feature is on, and
the runtime's arm that refuses as `VariantArmNotBuilt` where it is off. A body its caller's tag dispatches (ADR 0100
section 1.2) is a variant row whose checked pair the walker builds from the arm the tag selected, so the pair's
invariant (the body is the arm its tag names) holds by construction.

Two codecs of a set whose tables are equal row for row name one table (ADR 0155 section 4, kept): their types differ
and their layouts are the same, which the equal offsets and forms state.

### D3. One reader and one writer, generic over nothing

The runtime's interpreter is two functions, `#[inline(never)]`, each one body in an image:

    unsafe fn decode<'f>(table: &'static CodecTable, reader: &mut SceReader<'f>, out: NonNull<u8>,
                         hook: &mut dyn TableHook<'f>);
    unsafe fn encode(table: &'static CodecTable, value: NonNull<u8>,
                     sink: &mut dyn SceSink<Error = CodecError>) -> Result<(), CodecError>;

`decode` reads every row of `table` from `reader` into the value at `out`, as ADR 0128 has every read: total, the
first refusal recorded in the reader is the frame's verdict, no read returns early, and a row past a refusal stores the
value a total read answers (zero, empty, absent, the variant's default arm with its body's total value). The hook a
view's read is handed travels with it; a read with none passes the runtime's `NoHook`. `encode` makes two passes
over the table, as the printed encode does: the first computes every derived number and makes every refusal the
plan states, so a refused value leaves the sink untouched (ADR 0065), and the second writes.

A nested codec, a list's entry, a chain's entry and a variant's arm are rows that name a table, and the walker
recurses on them. There is no trait implementation per codec, no instance per source type and no second instance of a
nested writer. The recursion is bounded by the table's depth, which the generator computes (the codecs of a set nest
without a cycle; a recursive type is ADR 0164's, held in an arena and not a codec's row), and the walker's frame is
fixed: the numbers it keeps for the rows after them (`KEPT_NUMBERS`), the inputs a row hands (`ROW_INPUTS`), and,
in the chain scan's frame only, the place an entry shown to a hook and not kept is decoded into
(`SHOWN_ENTRY_BYTES`, aligned to 16). These are the runtime's constants, and a codec that exceeds one is printed and
named so by the generator (D1). An image's stack bound is the root table's depth times the walker's frame, plus the
deepest sink or hook method it calls, each a figure a tool reads.

The sink is the caller's (the consumer's SR8). `encode` writes through `&mut dyn SceSink<Error = CodecError>`, and
the runtime's `ErasedSink<'k, K>` presents any `K: SceSink` as that sink: where `K` raises an error of its own, the
adapter keeps it aside and answers the walker a `CodecError` that ends the write, and the entry point hands the error
kept back to the caller as `K::Error` (`CodecError` already converts from `Infallible`). It is one instance per sink
type an image writes into, of a few methods each; the walker is one.

The hook is the caller's too. `TableHook<'f>` is object safe: it is shown each entry of a chain as its site
(`ChainSite`, ADR 0171), the bytes the entry occupies, and a `ShownEntry`, whose typed reading
`as_view::<E>()` answers the entry as `&E` only where `E`'s table key equals the entry's, so the cast a hook makes
is checked, not trusted. A key is a digest of the type's identity rather than a table's address, since Rust promises no
distinct address to two equal constants. The consumer's typed hooks (`ChainHook<'f, E>`, ADR 0130) are reached
through the runtime's adapter, one instance per hook type and entry type, as a read today asks one impl of a hook per
entry type it shows.

The unsafe core is private to the runtime (`pub(crate)`). The public face is safe:

- the runtime's generic entry points, `#[inline(always)]` and a few instructions each, over a type that has a
  table: `read` (a value made where the call puts it), `read_hooked`, `read_in_place` (an existing value read
  over, ADR 0175), `write` and `measure`;
- the generated methods a consumer calls today (`read_with`, `read_into`, `write_source` and the rest), each
  `#[inline(always)]` and one call of an entry point, so no symbol of a table codec's own is left in an image;
- `TableLayout<'f>`, which the generator implements for each owned type at its profile, each view and each parts
  type, as an `unsafe impl` carrying the table. The trait is `unsafe` to implement and sealed against code the
  generator did not write: its supertrait is in the runtime's `__private` module, which only generated code names.
  It is parameterised by the frame's lifetime, and a type that borrows implements it for its own lifetime alone, so a
  safe read cannot answer a view that outlives its frame.

#### The soundness argument

The walker is sound where each of these holds; the column says what discharges it.

| obligation | discharged by |
|---|---|
| Every offset, size and alignment the table states is the type's. | The table is built in the impl from `offset_of!`, `size_of` and `align_of` of `Self`; const assertions in the impl hold every row inside the type, the rows in wire order disjoint, and the variant's enum equal in size and alignment to its mirror. |
| The place at each offset has the type the row's form writes. | For each row the impl holds a `const` of type `fn(&Self) -> &P` returning `&self.field`, `P` the form's place type: a field of another type does not compile. |
| No field of the type is outside the table. | The impl destructures `Self` exhaustively in a `const fn`; a field added without a row does not compile. |
| Each value written is valid for its place. | The walker's invariant: integers of their width; a `bool` as 0 or 1; an enum only after the set test; a `Maybe` value only with its flag set; a text only after its UTF-8 test; a variant's discriminant only with its arm's body written; a container only through its owner's raw operations. Held by the runtime's unit tests under Miri. |
| The value at `out` is initialised when `decode` returns. | Every read is total (ADR 0128): every row's place is written on every path, a refusal's rows with their total value. The entry points read `out` as initialised only after `decode` returns. |
| A view's borrows live as long as its frame. | `FrameBytes<'f>` is made only from the reader's buffer of lifetime `'f`, and `TableLayout<'f>` ties the type to that `'f`. |
| A partly read owned value leaks nothing and holds nothing uninitialised. | A list's or a chain's entry is read into the container's next spare slot and counted only once its read is whole; an entry whose read recorded a refusal is dropped in its slot before the length moves. A value read over in place (`read_in_place`) is dropped in place first. |
| No unwind leaves a place uninitialised. | The walker holds no operation that panics (its arithmetic checked, its indexing by `get`, the module under `clippy::panic`, `indexing_slicing`, `arithmetic_side_effects` and `unwrap_used` denied); an allocation failure at the `Heap` storage is `handle_alloc_error`, which does not return; and `read_in_place` holds a guard whose drop aborts an unwind out of the walker rather than return a value it has dropped. |
| `encode` writes nothing through `value`. | It reads only, through a pointer made from `&T`. |
| Pointer provenance and alignment. | `out` and `value` are made from a reference to the whole value, every offset is inside it, and every place is aligned by `offset_of!` of an aligned base or by its container's slot. |

### D4. Chains, admission and variants are rows over the forms that exist

A chain row names the chain's `ChainScanTable` (its site, its end, its depth, its flag, its carries, ADR 0173
decision 4) and its `ChainAdmit` where the document states one (decision 5), and its entry's table. The walker calls
the one chain scan: the rule's decisions are `RuleScan`'s, out of the loop, as the amendment of 2026-11-30 made them,
and the loop reads each entry by `decode` over the entry's table, judges it by the admission before the hook is shown
it, and hands it to the law the row states, so a list's law is judged in the scan that counts it (ADR 0065 section 6,
R8). The law is data: the two automata R8 has (a flag bound to every entry; whether the entry before has an
identifier) are a kind and the row of the entry's table whose bit the entry says. In an owned value the chain's entries
go into the list's container; in a view the chain is its span, its count and its inputs.

A variant row is the cold variant of ADR 0173 decision 1 over the value's `#[repr(C, uN)]` enum: the walker finds the
arm by its tag, writes the arm's discriminant, and reads the arm's body by its table at the arm's offset. An arm's
entry (ADR 0171 decision 2) is `write` of the envelope's value holding that arm.

### D5. A sender's parts are the value

The encode reads values that have a table, and nothing else: the owned type at a profile, the view, and the codec's
parts, `{Codec}Parts<'a>`, which a sender fills where it lays a message out. The parts are `#[repr(C)]`, with a
table of their own that the encode alone reads: numbers and flags as places, byte strings and texts as `FrameBytes`
and `FrameText` of the sender's lifetime, a nested body's parts in place, a list's entries as a lent run of their
parts (`FrameSlice<'a, T>`, a pointer and a count), an arm as the variant's parts. There is no third source form: a
message the consumer composes today as the codec's lent owned value is composed as its parts, and the extension entry
is written from one form by one writer (the consumer's SR9).

ADR 0058's source trait (`{Codec}Source`, a value that presents its fields) stays the interface a consumer's own type
is presented through, and it is presented by filling the parts (`{Codec}Parts::of`, which the amendment of 2026-11-25
made for flat codecs, for every positional codec): the copy is the source type's, and the writer is the one
`encode`. No writer generic over a source remains, in either form.

As built, the printed form writes the codec's own three types, the owned value, the view and the parts, through one
body over a sealed trait (`{Codec}Form`, whose supertrait is the runtime's `__private::Form`), and the table form
writes each by its table; no writer is generic over a consumer's type, and `{Codec}Parts::of` is the one function a
source bounds. The parts hold a byte string as a `FrameRun`, the slices a sender lends in order, so a field that lies
in several places is written from where it lies (ADR 0171 decision 7). The run is laid out or walked: see the
amendment of 2026-12-07.

### D6. The entries a consumer keeps are the walk's, by row

A chain's admission (`<sce:known id="..." repeat="..."/>`, ADR 0173 decision 5) may name, for a known identity, the
field of the read's record its entry is kept in: `keep="<field>"`. The view gains that field, `pub` and named by
the document, a `Maybe` of the entry's view; `ChainAdmit`'s known identities carry the field's offset. The walk
decodes a kept entry into its field, so the last occurrence is what the field holds under `repeat="last"` and a
second refuses the frame under `repeat="refuse"`; the hook is shown it as today and keeps nothing it does not decide
itself. A consumer reads the kept entry from the record the reader filled, and no second read of a chain is needed
(the consumer's SR10). An entry no admission keeps is shown to the hook and not held.

A read with a hook shows every chain it reaches to that hook, in either form: the generator prints no read of a chain
with no hook inside a read with one (the read after a marker field included), and a generator test asserts it. The
other backends refuse a document that states `keep`, by name, as they refuse admission (ADR 0173 decision 5). The
attribute is an additive change of `schemas/sce-forge.xsd` and of the forge AST's schema, both `pre-release`
(`SCE_WIRE_CONTRACTS.md`).

### D7. The table form supersedes ADR 0155's path

The runtime keeps one walker. At step 7 it loses `FieldTable`, `TableOut`, `TableSource`, `ArmSource`,
`DynSink`, `read_table`, `write_table`, `write_table_arm`, `ChainEntries`, `HeldEntries` and
`read_chain_table`; `Bits`, `Gate`, `Span`, `Carry`, `ChainTable`, `VariantTable` and the chain scan's
types stay as the vocabulary of rows. The generator loses the printing of `TableOut` and `TableSource` impls and
`NotWrittenByTable`: a codec is written by its table wherever it is read by one, its refusals included. ADR 0155 is
superseded rather than amended because its central decisions are reversed, not refined, and it was the Rust backend's
alone: an amendment would leave a record whose decisions 2 and 3 a reader must know to skip. What it decided that
stands is restated here.

### D8. Verification

- **Two forms of one corpus.** The conformance build generates every positional codec of
  `tests/forge/conformance/fixtures.json` twice, each with a list of hot roots that names no codec (D1): every codec
  printed (`ColdCodecs::Printed`) and every codec a table (`ColdCodecs::Tables`). A
  differential test of `sce-forge-conformance`, `forge_table_differential`, replays every vector of the corpus
  through both and holds the table form to the printed one: the decoded value, the refusal kind, the bytes encoded,
  and the bytes counted.
- **Round trips.** `forge_table_round_trip` holds, over values the conformance byte model generates from fixed seeds
  (`tests/forge/conformance/binary_model.py`, its vectors committed), that a value encoded and decoded is the value,
  and that a frame in the canonical form the model writes (the shortest ZInt, the entries the chain admits), decoded
  without refusal and encoded again, is the frame. No new dependency is taken.
- **The unsafe core under Miri.** The runtime's unit tests of the walker, over tables and `#[repr(C)]` types written
  by hand (every row form, a refusal at every row, a list entry refused mid-read at each storage, a read in place over
  a value that owns heap storage), run under Miri in the gate that runs the queue runtime under it
  (`scripts/gates/forge-rust.sh`), as `cargo miri test -p sce-forge-runtime --lib table::`.
- **What no hot body holds.** A generator test of a set with hot roots named holds that no hot body calls `decode`,
  `encode` or the chain scan over a table (ADR 0155 section 6, kept), and that every method of a table codec is
  `#[inline(always)]` and one call of an entry point.

### D9. Acceptance, fixed before any measurement

Each step from 3 on is accepted on all of these, read on the consumer's two images at the step's landing SHA and at its
base, one toolchain, one build, fat LTO, so "not higher" has no tolerance. Step 7 removes code no image links, and its
criterion 1 is "not higher" in place of "lower".

1. **Bytes.** The codec job, read by the consumer's size ledger with the walker counted and with the tables'
   read-only data counted by symbol beside the text (a byte moved from code into a table is still a byte), is lower on
   both images than at the base, and lower than the same build with every codec printed (`ColdCodecs::Printed`). The
   client's is also under the figure of the C implementation the consumer compares itself with and has locked as its
   target. In the stripped image, the bytes of every allocated section that holds contents are not higher in total, as
   ADR 0168's criterion 1 reads them.
2. **A codec's cost.** A codec moved to the table costs its table's rows and no text of its own; a codec whose table
   reads larger than its printed body is named printed by the build (D1) and stays printed.
3. **One body.** `decode` and `encode` are one symbol each in each image's symbol table, and the chain scan of a
   table's entries is one instance.
4. **No body per codec.** No `read_with`, `read_into`, `write_source`, `write_source_in`, `write_envelope` or
   `write_parts_in` symbol of a table codec is in either image.
5. **Instructions.** The consumer's hot-path rows, read by its harnesses on the shipped no-std form (a received data
   message's subscriber window, the batch and frame-header stage, the record's decode stage, a small data message
   sent), are each at or under their reading at the base. The cold operations (declare and retract, open and close)
   are read and recorded with each step and are not gated: a table costs a few instructions a field once per entity.

The tests of D8 passing is a precondition of the measurement, not a criterion.

## Consequences

- Every Rust positional codec's public types change once, in both forms: `#[repr(C)]` declarations, `Maybe<T>` for
  every field that may be absent, `FrameBytes` and `FrameText` under the view's `Bytes` and `Text`, the parts
  `#[repr(C)]` with `FrameSlice` lists, and a `Heap` profile's list as `BoundedList`. Every committed Rust codec
  tree and golden moves at steps 3 to 6, and `docs/SCE_CODEC_CONSUMER_MIGRATION.md` gains the section each of those
  steps owes a consumer. No other backend changes.
- `sce-portable-bytes` states the layout of its two list storages and drops its dependency on `heapless` for them;
  the statechart runtime, which holds its lists in the same types, keeps their behaviour and their API.
- The runtime's `table` module is rewritten around `CodecTable` and the walker; ADR 0155's walker, its traits and its
  chain reader are removed (D7). The `cold` module of ADR 0173 decision 3 stays, for the codecs a build keeps printed
  off its hot path.
- A table codec's read and write cost a dispatch per row and an indirect call per sink write, once per event, off the
  hot path; the hot path is printed as before and its types are the same types.
- An image's stack bound gains the walker's frame times the deepest table's depth, a figure the generator states per
  root codec.
- The generator's reasons a codec is not a table shrink to the non-positional encodings and the walker's bounds;
  `NotWrittenByTable` and most of `NotATable` go, and the generator test that lists them for the conformance corpus
  lists what is left.

## Alternatives considered

- **Keep ADR 0155's stores by row index.** Measured larger than the printed bodies (Context): the trait
  implementations per codec and per source cost more than the data saved. Refused.
- **A walker generic over the value.** Each type would instantiate the walker, the copy per codec this record removes.
  Refused.
- **A function pointer per field or per codec in the table** (a store or a write the row calls). Code per field again,
  and a call graph whose callees a stack analysis cannot read, which ADR 0136 keeps out of a bare-metal image. Refused:
  the only indirect calls are to the caller's sink and hook, one implementation per type the image holds.
- **Keep `Option<T>` and write it through a store per type.** Its layout is the compiler's for every `T` but a few
  pointer types; a store per type is the code per codec again. Refused for `Maybe<T>`.
- **Types of their own for a table codec**, `#[repr(C)]` only where a codec is a table. A consumer's code would name
  the form, and moving a codec between the build's lists would break it, the defect ADR 0140's amendment of 2026-11-26
  removed for hotness. Refused.
- **A cost model or a feature that chooses the form.** The cost of a form is a fact of one image's workload and its
  measured rows; a model inside SCE would decide for the consumer what it measures, and a feature unifies across a
  dependency graph. Refused: the build's two lists.
- **Tables on the hot path too, with a per-message fast table of parse functions specialised by wire form** (upb's
  fast path). ADRs 0138 and 0140 measured a call per field on the per-message path in its instructions. Refused: the
  hot path stays printed.
- **A view read lazily, each field decoded where it is asked.** A view is scanned once and judged once (ADR 0137, ADR
  0128); a lazy view would move refusals to each access. Refused.
- **Type the entry a hook is shown by the table's address, or by `TypeId`.** Rust promises no distinct address to two
  equal constants (as ADR 0173 found for sites), and `TypeId` needs a `'static` type, which a view is not. Refused
  for the identity key.
- **Keep a second, unhooked read of the entries a consumer reads.** It is the code and the instructions D6 removes.
  Refused.
- **Make the walker public as an `unsafe` API.** Its soundness rests on the layouts the generator states and
  asserts; a hand-written table would be a hand-written proof. Refused: the core is private and the layout trait
  sealed.

## Measured

Nothing yet. The consumer measures each step from 3 on, on the criteria of D9, and the verdict is recorded here with
the SHA it was read at.

## Amendment of 2026-12-07: the place of a run holds a run laid out or walked (ADR 0204)

D5's parts hold a byte string as `Bounded<FrameRun<'a>, ..>`, which was the slices a sender lays out, a pointer and a
count over `FrameBytes`. A sender whose bytes lie in a chain of chunks would lay that array out on its stack, bounding
the chunks of a value by its length. ADR 0204 gives `FrameRun` a second form, `FrameRun::walked(&'a dyn RunWalk)`, a
walk the sender lends that answers the run's length and hands its slices in order, and this record's table form takes
it as follows.

- **The place.** A `Form::Run` row's place holds the runtime's `FrameRun` in either form, of the layout
  `Layout::new::<FrameRun>()` states, which is three words where it was two; `FrameRun` is no longer `#[repr(C)]`,
  since no row reads a run by an offset into it. The parts stay `#[repr(C)]` and their table states the place by the
  runtime's type, as it did.
- **The read of the place.** The interpreter reads a run only through the run's own length (`FrameRun::len`), for the
  count a row derives and the length it writes, and its own write (`ByteRun::write_to`), which dispatches on the form:
  one body writes a byte string, a text and a run of either form, and the interpreter holds one instance of the run's
  write, over `dyn SceSink<Error = CodecError>`. A walk whose length is not the bytes it hands panics by name, as in
  the printed form (ADR 0204, decision 4).
- **Decoding.** Unchanged: a table that holds a run is read from no frame, and a decode yields `FrameBytes`.

The printed form reads the same run by the same methods, and a cold printed body writes it by one call out of line,
`cold::put_run` (ADR 0204, decision 2), so the two forms of a codec write one frame for a run of either form.

## Amendment of 2026-12-13: the parts hold a least value the build decides

A sender that lays a message out from D5's parts often stages a chain's entries in an array of the chain's longest
length and lends the run its entries fill. Each slot needs a value before an entry is stored in it, which no read
reads. A consumer wrote that value by hand, and for an entry whose default arm holds the pair of a tag and a body
(ADR 0100 §1.2) it had to build it through the pair's checked constructor at run time, and then clone it into each slot.
That check and those copies were the largest items of a measured writer, and the check tested facts the build had
already decided.

- **The value.** `{Codec}Parts::VACANT` is the least value of the parts, an associated constant: every number zero,
  every element a gate decides absent (`Maybe::none()`), every list, byte string and text of no entry
  (`Bounded::empty()`, a constant of the runtime's `EmptyRun` forms), each embedded body its own `VACANT`, and an
  arm of the variant. The arm is the one a value made by default holds, where its body has a least value; otherwise
  the first known arm whose body has one; otherwise the default arm, holding the least tag it admits, and where the
  bits of its tag choose its body's arm, the least tag whose bits name the arm its body's least value holds. An arm a
  build feature compiles in is never chosen, so the value is the same in every build.
- **Where there is none.** The build prints no `VACANT` where the codec's encode can refuse a value (ADR 0065), since
  the least value must be one the encode writes. It also prints none where a member of the parts has no value the
  build can state as a constant: an enumerated number, a group of fields, a list or a byte string whose fewest is
  above none, a list its entries say an input of by a law (ADR 0065 §6 R8), a chain placed by identity, or a body or
  arm whose own parts have none. A parent reads whether an import's parts have one, and which arm it holds, as the
  import is generated (`ImportContext::codec_parts_vacant`).
- **No check left to run.** A constructor of the parts checks two facts: a default arm's tag is no arm's
  (`{Codec}UnknownTag::new`), and the arm of the pair's body is the one the tag's bits name
  (`{Codec}DefaultArm::new`). The build decides both. The tag is still made by its constructor, but where the constant
  is evaluated, so a tag the arm does not admit stops the build and never a run. The pair is written as its fields,
  in the module that owns them, with the tag the build chose. A fact the generator decides is not checked again at
  run time.
- **Tests.** `sce-build/tests/a_codecs_parts_hold_the_least_value_the_build_decides.rs` holds the printed constant
  of the extension entry and of an entry whose least value is its default arm's, and the absence of one for a body
  of a chain of one entry or more. It also compiles the set with `rustc` and holds that each least value equals the
  value its checked constructors build, and encodes the same bytes. The runtime's
  `an_empty_run_of_each_form_is_a_constant_that_holds_nothing` holds `Bounded::empty` for each form.

## Amendment of 2026-12-17: the parts hold a text as the run of the texts a sender gathers it from

D5's parts held a text as one `Text`, a `Bounded<FrameText<'a>, ..>`. A downstream consumer composes a key as a prefix
it keeps and the rest of the key, two texts that lie apart, and had to copy them into one buffer before the parts could
hold the key, as a sender of a byte string would have before ADR 0171 decision 7. The parts now hold a text as the
byte string's run of slices, each slice a whole text: a gathered write, as `writev` writes the buffers an `iovec`
names.

- **The type.** The runtime's `FrameTextRun<'a>` is the run of the texts a sender lends in order, `FrameTextRun::new`
  over `&'a [FrameText<'a>]`. It is `#[repr(transparent)]` over a `FrameRun` laid out whose slices are the texts'
  bytes, so each piece is a whole `str`, no character is cut between two pieces, and the run's bytes are UTF-8. A text
  has no walked form: a walk a sender lends hands bytes (ADR 0204), and nothing about them says they are UTF-8.
- **The forms.** The parts hold a text as `Bounded<FrameTextRun<'a>, MAX, MIN>` and a consumer's source presents it
  so. The form trait the printed body writes through presents `Bounded<impl TextRun, MAX, MIN>`, where `TextRun` is a
  sealed `ByteRun` implemented by `FrameText` (the one text the owned value and the view hold, unchanged) and by
  `FrameTextRun`, as it presents a byte string as `Bounded<impl ByteRun, ..>`. A value that holds one text lends it
  to the parts as the run of that one text (`Bounded::lent`, now over both runs).
- **One writer.** A text run is a run, and its write is the run's: each piece by one write, in order. A text of one
  piece is the run of one (`FrameTextRun::one`), written by the same code, so no writer of a text remains beside it.
  The printed body writes a text by the statements it writes a byte string by (its length `v.len()`, its bytes
  `v.write_to(w)`, a cold body `cold::put_run`), and the table writes it by a `Form::Run` row, whose place holds the
  text run as the run it is laid out as. The interpreter is unchanged.
- **The bound.** `Bounded::new` holds the run to `MIN..=MAX` by the bytes of its pieces together, once, where the run
  is made, and `TryFrom<FrameTextRun>` refuses a run outside the bound with `CodecError::LengthOutOfRange`, the error
  a text of one piece is refused with. No piece is held to the bound alone: two pieces that each lie inside it and
  hold more together are refused.
- **Reading.** Unchanged: a decode yields one text, `FrameText`, and the view and the owned value hold one.
- **Other backends.** None prints a codec's parts but Rust's, and the document language and its grammars are
  unchanged, so no backend has a construct to print or to refuse.
- **Tests.** The runtime's `a_text_in_pieces_is_bounded_by_the_bytes_of_its_pieces_together`,
  `a_text_in_pieces_is_written_in_order_by_the_write_of_a_run`,
  `a_text_run_is_laid_out_as_the_run_of_its_pieces_bytes` and the walker's
  `a_text_in_pieces_writes_the_frame_its_one_text_writes`; the generator's
  `the_parts_write_a_text_and_a_byte_string_as_runs` and
  `a_text_is_presented_as_a_run_of_texts_and_written_one_piece_at_a_time`; and
  `backends/rust/forge-conformance/tests/forge_text_as_a_run_of_pieces.rs`, which writes a key expression's suffix
  from pieces, holds its length to their sum, its bytes to their order and its bound to their sum, and reads the frame
  back as the one text.

## Amendment of 2026-12-18: a kept identity is written from a field of its own (SR30)

D6 keeps the entry of an identity in a field on the read side only: the view adds `Maybe` of the entry's view, and the
parts still hold the chain as the list of its entries. A sender that holds the value of a query in a field of its own
copied it into an entry, and the entry into a list. Under an `<sce:entry-flag-bind>` it also built that list as a
`Lawful` over the marker the value follows or not. SR30 asks for the write side of `keep`. A chain now states what its
parts hold of it beside the identities it keeps, and the parts hold each of those in a field of its own, as the view
does.

- **The document.** `tail="list|none"` on `<sce:tlv-chain>` (`schemas/sce-forge-ext.xsd`, `tlvTailType`; the forge
  AST's `TlvAdmission.tail`, absent where it is not stated, so a document that does not state it keeps its AST). It
  is a part of the admission and needs a `<sce:known keep>`. It is refused beside `place`, which holds every entry in
  its places. A chain that states it is ended by an entry flag, by which each entry says whether another follows, and
  is gated by `sce:present-if`, since its fields may hold no entry.
- **The fields.** Each identity the chain keeps in every build (`keep`, no `feature`) is a field of the codec's
  parts. An identity an `<sce:entry-flag-bind>` waits for is not one, since an entry must precede what it sets. The
  field is a `Maybe` of the parts of the codec its body is written by: the `body` codec, or the codec of the arm of
  the entry codec's variant its bits select. A unit's parts are empty, so the field is a presence; an integer's are a
  `u64`; a byte string's are its run. The form presents the field as `Option<&impl {Body}Form>`. The chain's own member
  holds the entries written after the fields: within `max-depth` less the fields under `tail="list"`, presented
  under the chain's bound (`BoundedIter::widened`, `Lawful::widened`), and no member under `tail="none"`, presented
  as none. The owned value and the view hold the chain as its list and present no field.
- **The write.** The fields are written before the list, in the order the document states the identities. Each
  present field is written as an entry: the header is the identity, and the flag that ends the chain is set where a
  later field or the list holds an entry. The chain's gate flag is set where any entry is, and `size_of` counts by the
  same rule. The identity fixes every bit of its carrier but that flag, so a carrier that holds another flag is
  refused. The fields and the list write the bytes the same entries in a list write; no wire changes.
- **The inputs.** A field's entry follows no entry a bind waits for, so the chain hands its body 0 for each input the
  entry codec forwards from a bound input. A body that says such an input itself is held to it clear before a byte is
  written (`PresentIfMismatch` at the chain, which the totality names). The value of a query is such a body: its ZBuf
  says `after_shm` by its arm, so the value is written in the inline arm and never as the marker's sliced form. With
  `tail="none"` the marker is not written, and a sender builds no list and no `Lawful`.
- **What is refused, by name.** Every backend but Rust refuses such a chain by its tail (`tail_chain_refusal`). No
  table writes it, so every build prints it. The Rust printer refuses it:
  - where the codec is read in place;
  - where a group holds the chain;
  - where the carrier holds another flag;
  - where the fields leave the list no entry of its depth;
  - where a gate reads which identities the chain holds;
  - where an input is said by the start of its list or bound to its entries;
  - where a body has no codec, or takes an input the chain does not hand it.
- **Tests.** `sce-build/tests/a_kept_identity_is_written_from_a_field_of_its_own.rs` holds the parse, each
  refusal, the AST, the refusal of every other backend and the printed fields, flags and checks.
  `the_grammar_accepts_what_the_parser_accepts.rs` holds the grammar.
  `backends/rust/forge-conformance/tests/forge_chain_kept.rs` holds the bytes of each shape of fields and list to
  the twin that holds them as its list, the flag of the first, a middle and the last entry with and without a list,
  the chain of no list, `size_of` to the length written, the frame read back, and the value of a query written and
  refused.

## Amendment of 2026-12-22: a kept identity whose body a codec reads keeps the body's view

D6 keeps the entry of an identity in its field. The walk reads the body of a known identity by its codec to judge it
(ADR 0225, D7, second amendment of 2026-12-20), and then drops the view it read. A consumer that needs the body read
it a second time from the entry the field held. The same consumer counted its read of a get, whose timestamp is such
a body, against the reference implementation, and asked that the body be read once. The field now holds the view the
walk reads.

- **What the field holds.** An identity that states `keep` and `body` and no `feature` is kept as the body's view:
  its field is `Maybe` of the view of the `body` codec (`Maybe<{module}::{Codec}View>`), not of the entry's. The
  walk fills it from the one read of the body that judges it (`keep_entry_body`), so no body is read twice. Which
  entry is kept does not change: the last one under `repeat="last"`, and a second one refuses the frame under
  `repeat="refuse"`. An identity that states `keep` and no `body` keeps its entry. So does an identity whose body
  only a set reads (ADR 0199, amendment of 2026-12-10), since the document names no codec for it.
- **An identity known under a feature keeps its entry, so a field's type depends on the feature.** This follows
  the tail precedent (amendment of 2026-12-18), where the parts hold a field only for an identity kept in every
  build. A field holds a body's view only where every build of the document knows the identity and reads its body.
  An identity a build may not know is held as the entry, as every kept entry is. As a result, the type of a kept
  field depends on whether its identity states a `feature`: `Maybe` of the body's view without one, `Maybe` of the
  entry's view with one. A document that adds or drops `feature` on such an identity changes the field's type.
- **A set that reads the body by another codec.** Where the reader's set names another codec for the body (ADR 0199,
  amendment of 2026-12-10), the walk reads the body by the set's codec, which judges the frame and is shown to the
  hook as before. It then reads the body again by the document's codec for the field. Where the document's codec
  refuses the body, the field is none and the frame stands: the set judges the frame, and the field is the
  document's. Only such a reader reads a body twice.
- **An observer's read keeps no body.** This is a change of behaviour. An observer's read
  (`SceCursor::observing`, ADR 0229, D2) judges nothing and reads no body, so in it a field kept as a body's view
  is none, where it held the entry before. A consumer that reads as an observer and needs the entry reads it from the
  chain's list, or reads as a participant.
- **No table keeps a body.** A table's walker keeps entries in slots and reads no body into one. A codec whose view
  keeps a body as its view is therefore no table of its value's layout. Its unit says why, naming the chain, the
  identity and its keep, as it does for `place="by-identity"` and `tail`, and every build prints it. A build that asks
  for tables of every cold codec (`ColdCodecs::Tables`) generates it printed and does not refuse it.
- **The keep holds a keeper of bodies as a type** (replaced by the amendment of 2026-12-25).
  `Kept<'n, E, K, J, F, B = NoBodies>`, and
  `Kept::keeping_bodies(keeper)` makes `B` the keeper's type. A keeper implements `KeepsBodies<'f, H>`: whether
  it keeps a body (`KEEPS`, `false` for `NoBodies` alone, so a walk that keeps no body holds no test of it), how
  many slots it holds after the slots of the entries (`SLOTS`), and `keep`, which reads, shows and keeps the body
  of a slot. `walk_chain_with` and `ChainHook::walk` take the keep as
  `&mut Kept<'_, E, K, impl Judge<E>, impl HoldsFirst<E>, impl KeepsBodies<'f, Self>>`. The generator prints a
  keeper for each chain that keeps a body as its view (`{Codec}{Chain}Kept`, a borrow of each such field) and hands
  it to the walk beside the slots of the entries. An adapter around the consumer's hook was rejected: it would
  forward every hook method of the codec's hook trait, a second copy of that trait for each codec.
- **The lanes differ only in representation.** The other backends hold every entry in the value and answer the kept
  accessor with the last entry of the identity (ADR 0229, D4). Rust's field holds the body of that same entry, read by
  the document's codec. Read through either lane's accessor, the value is the same: the body of the last kept entry,
  as the document's codec reads it. Where that codec refuses the body under a set that reads it by another, Rust holds
  none, and the other lanes hold an entry whose body that codec refuses.
  `a_kept_body_is_the_body_of_the_entry_the_corpus_keeps_under_every_set` (`forge_chain_admission_sets.rs`) holds
  this. For every row of the corpus of `codec_admission_push` and `codec_admission_request` and every set that reads
  the row, it checks the Rust field against the codec's read of the body of the entry `binary_model.py` keeps. That
  is the place every other lane's harness holds its kept accessor to.
- **What it costs** (replaced by the amendment of 2026-12-25). The walk of a view that keeps a body as its view calls
  `keep_entry_body`, one function out of line for each keeper and hook, once for each entry of such an identity, in
  place of `judge_entry_body` or `read_entry_body`. The runtime's test counts those calls: one keep and no judgement or read for each such entry. It
  counts calls, not instructions. The image's size and instructions are the consumer's to measure.
- **Tests.** The runtime's `a_body_the_view_keeps_is_kept_as_its_view_by_the_walks_one_read`; the generator's
  `a_body_kept_as_its_view_is_kept_by_its_identity_and_in_no_slot` and `a_body_kept_as_its_view_keeps_the_codec_printed`;
  `a_view_that_keeps_a_body_as_its_view_is_printed_where_a_build_makes_tables` and
  `a_kept_body_a_set_reads_by_another_codec_is_read_again_by_the_documents`, which compiles and runs a set whose
  set reads the body by the unit while the document reads it by a ZInt; and in `forge_chain_admission_sets.rs`,
  `an_observers_read_keeps_no_body` and the corpus test above.
- **What moves.** The Rust goldens of `codec_walks_one_b` and `codec_walks_one_c`, the two goldens whose chains keep
  an identity a codec reads the body of. The catalog's `codec_admission_push` and `codec_admission_request` hold no
  golden; the conformance build generates them. No other backend's output, no byte a codec reads or writes, and no
  verdict.

## Amendment of 2026-12-25: the places of the kept bodies are data of one type for a set

The amendment of 2026-12-22 made the keeper of bodies a type of the keep, one printed for each view that keeps a body.
The walker is generic over the keep, so each such view was an instance of the walker and of the step that keeps, and a
downstream consumer measured three thumbv7em images 5,792, 8,048 and 7,952 bytes larger than at its earlier pin, for
the 320 and 154 bytes of the second read it had asked to be rid of. ADR 0225, D7, tenth amendment, records the
measurement, the repair, and what it was weighed against. This section states what it changes here.

- **What a field holds does not change.** An identity that states `keep` and `body` and no `feature` is kept as its
  body's view, by the one read that judges it. The feature rule, the set that names another codec, the observer's read
  that keeps none, and the codec that is no table stand as the amendment of 2026-12-22 states them.
- **How it is kept.** A view's read that keeps bodies holds a local array of pairs, each the identity and a borrow of the
  field, or of the local its value is built of, as an arm of the sum its set's bodies state
  (`let mut _bodies_extensions = [(0x41, SetBodiesKept::CodecWalksStamp(&mut _out.stamp))];`), and hands it to the
  keep by `.keeping_bodies(KeptBodies::new(&mut _bodies_extensions))`. The body step finds the identity there and
  hands its place to the arm that reads the body by its codec, which reads the view into it (ADR 0225, D7, eleventh
  amendment; the tenth had each arm find it, judge the body and move the view). An identity whose entry is kept keeps
  its slot by rank; one whose body is kept has none.
- **What a field holds of a refused frame** is not to be read, as in every view read into a place (ADR 0227): a body
  refused leaves in it what the read made of the body.
- **Which name states it.** `ChainBodies::Keeps`, on the bodies the chains of the set's entry codec are admitted by. A
  set none of whose views keeps a body states `()`, and its chains print what they printed.
- **What it costs.** No instance of the walker and no body step more for a view that keeps a body. The body step holds
  the search of the places once. The keep holds the places in the frame of the read that keeps, an identity and a
  borrow for each.
- **What moves.** The Rust text of every view that reads a chain over an entry whose set keeps a body, of the module of
  the set's bodies, and of a view that reads a chain at all, whose local keep's type gains the place it names for the
  places. No other backend's output, no byte a codec reads or writes, and no verdict.

## Order of the changes

1. This record.
2. The runtime: `CodecTable`, the row forms, `Maybe`, `FrameBytes`, `FrameText`, `FrameSlice`, `TableLayout`,
   `TableHook`, `ErasedSink`, `decode` and `encode` with the entry points, and the stated layouts of
   `sce-portable-bytes`' storages; unit tests over tables written by hand, run under Miri (D8).
3. The generator: `#[repr(C)]` types and their tables for the scalar, byte, text, nested and list forms, the layout
   impls with their assertions, the printed form over the same types, and the differential test with the round trips
   (D8). Every Rust golden moves; the migration guide's section lands with it.
4. Views: `FrameBytes` under `Bytes` and `Text`, the view's lists, the view's tables and the hooked read.
5. Chains, admission and variants as rows (D4), the arms' entries, a body its caller's tag dispatches, an arm under a
   feature.
6. The parts form and the source presented by filling it (D5); the kept entries and `keep` (D6).
7. ADR 0155's path retired (D7).
8. The consumer generates its set with its lists, measures on D9 and the verdict is recorded under "Measured".
