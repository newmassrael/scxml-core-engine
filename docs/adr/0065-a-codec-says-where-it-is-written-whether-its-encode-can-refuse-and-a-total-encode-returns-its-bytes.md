# ADR 0065 — A codec says where it is written whether its encode can refuse, and a total encode returns its bytes

- Status: Accepted (2026-10-30). The owner ordered the work started on the recommendation of that day, under the rule
  of 2026-10-26 and 2026-10-27: the most long-term correct structure, textbook in its foundations, cost ignored. One
  amendment comes from the measurement in §0 and is marked "Amended" in §3. Totality is a property of the codec's
  abstract syntax, its source trait. It is not a property of the builder alone, as the recommendation assumed.
- Date: 2026-10-30
- Amended 2026-12-13 (section "Amendment of 2026-12-13"): a fact the generator decides is not checked again at run
  time (ADR 0180's `{Codec}Parts::VACANT`); a list's law (R8) reads values, so `Lawful::new` keeps its check.
- Amended by: ADR 0204, amendment of 2026-12-09: the walk a source returns for a list counts its own entries
  (`BoundedIter` over an `ExactSizeIterator`) and tests no count; entries whose walk does not count them are held
  to their count by `CountedEntries`, which keeps the stop of R2.
- Amends: ADR 0058 §2 ("the facade is uniformly fallible") and its consequence "`encode_to_vec` of every Rust codec is
  a `Result`".
- Scope:
  - `sce-build/src/forge/codec_totality.rs` (new; the refusal analysis, backend-neutral);
  - the codec root attribute `sce:encode-may-fail`, with its model field, parser and XSD;
  - two diagnostic codes;
  - the Rust half of `sce-build/src/forge/generator/rust_source.rs`, `tools/codegen/templates/forge/rust/codec.rs.jinja2`
    and `backends/rust/forge-runtime/src/codec.rs`, which gets the sink's own error and the infallible widening;
  - SCE_FORGE.md §4.6;
  - every codec document in the tree, which states its totality once;
  - the goldens under `tests/forge/expected/` and `backends/rust/mesh/src/generated/`.
  The other five backends keep their encode until each takes the source interface (ADR 0058 §6). The declaration is
  a property of the document, so `check` judges it for every backend.
- Related:
  - ADR 0058 (the source interface; its §2 is what this ADR amends);
  - ADR 0061 (`Measured`, the witness that a write cannot fail, which a total codec gets without a check);
  - ADR 0063 (the same principle for an integer operation: a total function returns a plain value, and a value that
    can fail says so where it is written);
  - SCE_FORGE.md §3.4.1 (`may-fail` on an algorithm's signature, and `algorithm/undeclared-integer-failure`).

## Context

ADR 0058 §2 made `encode_to_vec` of every Rust codec return `Result<Vec<u8>, CodecError>`, including codecs that
cannot refuse. Whether a codec can refuse (`codec_source_can_refuse`) is used only to skip a counting pass. Its
argument was stability: adding a refusing child to a codec should never change its consumers' types.

That trades a truth for a convenience. A caller of a codec that cannot refuse writes `?` or `.expect` for an error that
does not exist, and the type no longer separates the codecs that can refuse from those that cannot. The build knows
which is which and discards it. ADR 0063 states the principle this contradicts: a total function returns a plain
value, and one that can fail says so where it is written, checked by the build.

## 0. Measurement (2026-10-30)

Over the 128 Rust codec goldens in `tests/forge/expected/`, the encode-side refusal sites were read off `write_source`
and `encode_source`, the one skeleton every representation runs (ADR 0058 §2). A sink's `BufferOverflow` is not
counted, because it is the sink's refusal and not the source's.

| Refusal | Sites | What the abstract syntax admits that the encoding cannot carry |
|---|---|---|
| `LengthOutOfRange` | 51 | a byte or text length past a field narrower than `usize` (a 4-bit, `u8`, `u16` or `u32` length); an empty value where the wire carries the length minus one (`zid`); a default arm's tag past the tag's bits (`header.mid > 0x1F`) |
| `PresentIfMismatch` | 32 | a gated field whose presence disagrees with a gate the encoder cannot derive: a flag a parent passes in, a disjunction of two flags, a chain's `has(..)` |
| `TlvChainOverflow` | 24 | a chain longer than its declared depth |
| `TooManyElements` | 14 | a list longer than its `max-count` |
| `InconsistentSource` | 4 | two lists sharing one count with different lengths; a stated length of absent content that differs from the derived one |
| `LengthOutOfRange`, vacuous | 22 | `u64::try_from(usize)`, which cannot fail on any target Rust supports |

- 81 codecs have a site, 71 of them a non-vacuous one, and 57 have none or only vacuous ones. A codec that holds a
  refusing child refuses too. The transitive set is the first output of step 1.
- Which representation can reach a site:
  - **Builder** `X<'a>`: lists are bounded (`heapless::Vec<_, N>`), but bytes and text are `&'a [u8]` and `&'a str`
    of any length, a tag is a `u8`, and a flag and a gated `Option` are stored apart. It reaches every kind except
    `TooManyElements`.
  - **Parts** `XParts<'a>` and any hand-written `XSource`: lists are slices or iterators of any length. They reach
    every kind.
  - **Owned mirror**: `Heap` storage is unbounded, so it reaches every kind (SCE_FORGE.md §4.6).
  - **Decoded view**: the decode checked what the encode would. It reaches none, by ADR 0058 §5 laws 1 and 2, held by
    the 40,000-frame sweep and not by a type.
- The split of 41 codecs that can refuse and 78 that cannot, reported on 2026-10-29, counted the builder alone. It is
  superseded by this table.

## The textbook structure

An encoder is a printer. Over its abstract syntax it is total: every value of the abstract syntax has a frame.
Parsing, its inverse, is partial: some byte strings are not frames. Rendel and Ostermann state the pair this way
(*Invertible Syntax Descriptions*, Haskell Symposium 2010). Verified format libraries build their serializers the same
way: EverParse (Ramananandro et al., USENIX Security 2019) and Narcissus (Delaware et al., ICFP 2019) put a format's
constraints into a refinement of the value type, and the serializer is total over that refinement.

The gap the measurement finds is therefore a gap between the abstract syntax and the encodable set. The source trait
admits values that have no frame: a length past its field, a list past its bound, a tag past its bits, a flag that
disagrees with a presence. Each refusal is a refinement `{ s : XSource | admissible(s) }` checked late, at the encode,
on every call. The textbook answer is the one ADR 0061 already applies to a single value, *parse, don't validate*
(King, 2019). The refinement is checked once, where the value is made, by a constructor that returns a witness, and
everything after the witness is total.

That gives three facts, and this ADR keeps them apart:

1. **Totality is a property of the abstract syntax.** A codec is total exactly when its source trait admits no value
   without a frame. Then every representation that implements the trait is total, the builder, the parts, a view or
   a consumer's own type, and `encode_source` is total for every `S`. A property of one representation only (the
   builder) would leave `encode_source` fallible and the facade split by representation, which is the shape this
   ADR removes.
2. **A total encode returns its bytes.** The only error left is the sink's. A sink that cannot refuse (a `Vec`, a
   counter) has an uninhabited error, so the compiler, not a comment or an `unreachable!`, proves that the frame is
   produced.
3. **A codec states its totality where it is written, and the build checks the statement.** If the statement were
   inferred, a one-line schema edit (a disjunction gate, a narrower length) would silently change a public signature
   that a consumer compiles against. Declared, the same edit is refused at generation with the reason, and its
   author chooses. This is the rule of SCE_FORGE.md §3.4.1 for `may-fail` on an algorithm and of ADR 0063 for an
   integer operation, applied to an encode.

## Decision

### 1. The declaration: `sce:encode-may-fail`

A codec document's root takes `sce:encode-may-fail`, an `xs:boolean`.

- **Absent or `false`: the encode is total.** That is the default.
- **`true`: the encode can refuse a source,** and the declaration is the codec's public statement of it.

It is a property of the document, like `sce:encoding`, so every backend and `check` read the same value.

### 2. The analysis: the refusals of a codec, with their reasons

`sce-build/src/forge/codec_totality.rs` computes `refusals(model, child) -> Vec<Refusal>`. It replaces the boolean
`can_refuse_with`, which over-approximated (any variant, any list). Each `Refusal` names:

- the element: a field id, a variant's tag or a gate;
- the kind: one of the error kinds in the table of §0;
- the bound it can break, for example "a length of `payload` past 15, the width of `carrier.len`";
- for a child, the alias it holds and that child's own refusals.

The analysis reads the codec model and `codec_roles` (ADR 0058 §1), never a backend's output, so it is the one
statement of when an encode can refuse. A codec holds a child that refuses only if it refuses too, so the analysis
is transitive, through the import resolution `codec_source_can_refuse` uses today.

### 3. The check: the declaration agrees with the analysis

The check runs once, before any backend renders, so every backend and `check` refuse the same documents.

- A codec declared total with a refusal is refused with `codec/undeclared-encode-refusal` at the row of the first
  element the encode refuses at, with the reason, as every other validation of a document reports its first
  refusal. `sce-build/tests/codec_totality.rs` lists every place of every codec at once. Two repairs are right and the record proposes neither: declare
  `sce:encode-may-fail="true"`, or change the grammar so the refusal is gone (a wider length field, a bound the
  value's type already keeps).
- A codec declared `may-fail` with no refusal is refused with `codec/encode-may-fail-without-refusal`. A declaration
  that is not true is the uniform `Result` of ADR 0058 §2 in one document: it tells every consumer to handle an
  error that cannot occur.

*Amended.* The recommendation of 2026-10-30 assumed that most codecs would be total once their own builder was. §0
shows that every list codec, every codec whose length field is narrower than `usize`, and every codec that holds such
a codec can refuse at its source trait. Step 1 therefore declares `may-fail` on more than half the tree, and each step
of §6 removes declarations. That ordering is the reason the check refuses an untrue declaration: a declaration that
outlives its last refusal would hide the progress of §6 from every consumer.

### 4. The interface: a total codec's encode has only the sink's error

`SceSink` gains `type Error`. `VecSink` and `CountSink` take `core::convert::Infallible`. `SliceSink`, `WindowSink`
and a consumer's own sink take `CodecError`, and `From<Infallible> for CodecError` lets `?` cross from one to the
other.

| | total codec | `may-fail` codec |
|---|---|---|
| `write_source`, `encode_source`, `encode` | `Result<(), K::Error>` | `Result<(), CodecError>`, `where CodecError: From<K::Error>` |
| `encode_to_vec` | `Vec<u8>` | `Result<Vec<u8>, CodecError>` |
| `measure` | `Measured<'_, X, S>` | `Result<Measured<'_, X, S>, CodecError>` |
| `write_window` | `Result<usize, CodecError>` (the window's own overflow) | the same |

- In a total codec's `encode_to_vec`, `let Ok(()) = …;` is an irrefutable pattern, because the error type is
  uninhabited (Rust 1.82). The proof that a frame is produced is the type checker's.
- A refusal site emitted into a total codec's body does not compile: `CodecError` does not convert into a generic
  `K::Error`. The Rust compiler is therefore a second checker of the analysis on every golden, and a refusal that the
  analysis misses breaks the golden build rather than a consumer.
- `SourceWrite` (ADR 0061) states the error of its codec through a generic associated type: `type Error<E>`, which
  is `E` for a total codec and `CodecError` for a `may-fail` one. `measure` and `Measured::write_into` are written
  once over it.
- A `may-fail` parent holds a total child through `?`, and a total parent never holds a `may-fail` child (§2).
- A `<send>` payload of a total codec in a procedure has no failure to report, so the `Event::Fail` path of ADR 0058
  §2 is emitted only for a `may-fail` codec.

*Amendment of 2026-11-24: a sink over an array the build proves large enough cannot refuse.* A write into storage of
fixed size went through `SliceSink`, whose `BufferOverflow` is found at run time, so a consumer that knew the most a
write takes still held a `Result` it could not answer, and an `expect` to drop it. The runtime's `array_sink` module
states that knowledge in the types:
- `BoundedWrite` is a write that states the most and the fewest bytes it writes as constants derived from its parts:
  a `u8`; a VLE of a width (`Vle<u16>`, `Vle<u32>`, `Vle<u64>`), bounded by `vle_len` of the width's largest value
  and written by the sink's own method; an array, its length times its entry; a tuple of up to four, the sum of its
  members; a reference, what it refers to. The trait is sealed, so every constant is derived and none is claimed.
- `ArraySink<N, MIN>` holds the bytes of one such write. `ArraySink::written` is admitted by the build only where the
  write's most is at most `N` and its fewest at least `MIN`; the sink the write goes through cannot refuse
  (`Error = Infallible`) and is not reachable from outside the runtime, so no write the build did not judge reaches it.
- A bounded `bytes` field is made of the bytes with no check: `From<&ArraySink>` for a borrowed `Bytes`, and
  `Bounded::from_sink` for an owned `ArrayBytes`. Each is admitted where `N` is at most the field's bound (and the
  owned buffer's capacity) and the sink's fewest at least the field's.
- A codec's own encode is not a `BoundedWrite`: its `MAX_ENCODED_BYTES` is the build's to state, and stating it
  through the trait is left until a caller writes a whole frame this way.

### 5. A conversion that cannot fail is not written as one that can

The 22 vacuous sites (`u64::try_from(usize)`) are emitted as `sce_forge_runtime::codec::widen_usize(n)`, a `const fn`
next to a compile-time assertion that `usize::BITS <= 64`. A conversion that cannot fail does not make a codec
`may-fail`, and the analysis does not count it.

### 6. The refinement program: each refusal leaves the abstract syntax

The end state is a tree in which no codec declares `may-fail`, because no source trait admits a value without a frame.
Each kind of refusal is removed by a type that cannot hold the refused value. The check runs at the type's
constructor, where the value is made, and that is the one place left that returns a `CodecError`. A decode builds the
same types through the same constructors, and their error becomes the decode's. A step lands one kind across the
tree, and the declarations it makes untrue are removed in the same commit, as §3 requires.

- **R1, bounded bytes and text.** `Bytes<'a, MIN, MAX>` and `Text<'a, MIN, MAX>` hold a borrowed slice whose length
  lies in `MIN..=MAX`, checked by `new`. `From<&[u8; N]>` is total when `N` lies in range, so a fixed-size key costs
  nothing. The bounds are those of the length field: `0..=15` for a 4-bit length, `1..=16` for a length written as
  itself minus one. A field whose length is 64 bits or a VLE of 64 bits is unbounded and keeps `&[u8]`. The CBOR
  codecs' exact lengths and maximum sizes take the same types.
  *Landed 2026-11-01, through ADR 0077.* `Bytes` and `Text` are names for R2's `Bounded`, with `MIN` last:
  `Bytes<'a, MAX, MIN = 0>`.
  - ADR 0077 §5 requires a bound of every `tail` and `length-ref` field, so none of them keeps `&[u8]`. A CBOR entry
    with no size keeps its bare type.
  - A CBOR exact length is `Bytes<'a, N, N>`, which converts to `&[u8; N]` and `[u8; N]`, and a value's default is its
    fewest zero bytes (`Fewest`, one `Default` over every list a bound holds).
  - A CBOR codec that refused only for a size became total, the Mesh envelope among them. The one refusal `cbor()`
    still derives is an enum with a signed carrier.
  - A content-line codec stays out of R1, for the reason in ADR 0077 §3.
- **R2, bounded lists.** A list item of the trait is `Bounded<I, MAX>`, an iterator whose length was counted once,
  against `max-count` or the chain's depth, by its constructor. A builder's `heapless::Vec<_, N>` converts to it
  totally when `N <= MAX`, which the generator asserts at compile time. A slice or an iterator converts through the
  checked constructor. A list that is shorter or longer on its second walk is the impure source of ADR 0061 §3 and
  panics; it is not refused.
  *Landed 2026-10-31, after R3.* The bound is a property of the wire, not of where the entries are kept, so it is a
  runtime type of its own. The storage profiles stay as they are: the heap profile's containers grow past their
  declared capacity by design, for text and bytes as for lists.
  - `Bounded<L, MAX>` holds a list `L` (a slice, a `heapless::Vec`, a profile's list, a view's list over bytes), and
    `new` checks it once. Arrays within the bound and `heapless::Vec<_, N>` with `N <= MAX` convert without a check,
    which the build asserts. It reads as its list through `Deref` and has no mutable access but `refill`, the
    decode's fill in place, which leaves it inside its bounds (R7).
  - The source trait returns `BoundedIter<I, MAX>`. It carries the entries and their count, and it is an
    `ExactSizeIterator` whose walk panics when the entries differ from the count. Its `map` keeps the count, so a
    foreign source writes `self.list.iter().map(Entry)`.
  - Each form of a value holds a list whose type proves the bound. The decoded value's `heapless::Vec` is sized to
    the bound and converts as it is. `Parts`, the owned form and the view hold a `Bounded`.
  - The owned form's capacity for a chain was 16 against a `max-depth` of 8. It is now the list's bound.
  - The decode builds the view's list through the constructor, after its scan has refused an entry past the bound
    with the error it gave before.
  - 14 documents became total and lost their declaration, among them the Zenoh `put`, `del`, `err`, `query`,
    `reply`, `response` and the extension envelope.
- **R3, the default arm's tag.** A codec emits `XUnknownTag`, a newtype whose constructor admits a value inside the
  tag's bits and outside every known arm's tag. That also closes the case of a default arm that carries a known tag,
  which a decode would read back as the known arm, a break of ADR 0058 §5 law 1.
  *Landed 2026-10-31, before R1.* A codec that holds a codec that can refuse counts its source before it writes, so
  the caller's sink is untouched when the held codec refuses, and that count is a second copy of the write in the
  program. A consumer measured it on a Zenoh `put`, whose one held codec that could refuse was `ext_entry`, and
  `ext_entry`'s one refusal was this tag. With R3 a codec whose held codecs no longer refuse loses the count. The
  constructor is `new(tag) -> Option<Self>`, as `char::from_u32` is: a tag an arm names is not a
  length, and no `CodecError` names it. The decode does not call it: the arms before its catch-all take every tag the
  document names (an arm left out of a build refusing its tag, ADR 0072) and the tag is read from its bits, so the
  catch-all builds the value directly. An arm under a build feature is among the known tags in every build.
  The consumer measured R3 (multicast image, thumbv7m): its text shrank by 256 bytes and the frame emitter by 58.
  The `put` codec's own count was gone, but its counting copy stayed (782 to 770 bytes), because `put` still refuses an
  extension chain longer than its bound, and the codecs that hold `put` count it. The copy goes when nothing counts
  `put`, which is R2.
  The set of tags a default arm holds depends on the tag's bits and the arms' tags only, not on the bodies the arms
  hold. Two codecs whose arms name the same tags under the same bits therefore have the same set. The consumer has
  two such codecs, an extension entry and a query extension entry that differ in one arm's body. It converted one's
  tag to the other's through `new(tag.get())`, an `unreachable!()` for the `None` that cannot happen, and an
  assertion over all 256 bytes. The runtime now holds the set as `TagSpace` (the largest tag and the known tags as
  runs). Each `XUnknownTag` states its set by implementing the trait `UnknownTag`. `UnknownTag::from_unknown` converts
  any other codec's tag whose set is inside the target's. The inclusion is a constant asserted where the call is
  compiled, so the conversion has no failure and no check at run time. This is refinement subtyping: one predicate
  implies the other. It is decided per pair at the call, so no step has to see both documents. The value that
  `from_unknown` hands to the constructor carries an `Admitted` proof that only the runtime can make.
- **R4, gate normal forms.** A gate the encoder cannot derive becomes a sum type over the cases it allows:
  - a disjunction `a.X || b.Y` becomes one arm for each satisfying assignment of the flags it names;
  - a flag a parent passes in that gates fields here is derived in the other direction, so the parent's bit is
    computed from the arm the child presents, as ADR 0058 §1 derives a one-flag gate;
  - a stated length of absent content and the content become one sum, which replaces two `Option`s.

  *Designed 2026-10-31, in three steps, the first landing alone.* A flag-input is an attribute of the codec that
  holds it, in the sense of an attribute grammar: the decode inherits it, since the parent reads the bit before the
  child is reached, and the encode can synthesize it, since the child's value already says it. What follows decides
  where it is synthesized and where a refusal stays.
  - **R4a, an input the child says.** A child synthesizes an input when exactly one thing in it says the input: one
    presented element gated on the input alone (`I` or `!I`), or one embedded body, always there, that the child
    hands the input on to and whose codec synthesizes it. A length or count gated with its content follows the
    content and says nothing. The encode then takes no argument for that input, and `{Codec}::input_{i}(src)`
    returns it. The decode still takes it. In the parent, a carrier flag bound to a child that synthesizes the input
    is derived from the child, as a parent tag is (ADR 0058 §1): from the embedded body, or from the arm of the
    variant that binds it. Where no body says it (a gated body that is absent, an arm that binds nothing), the
    carrier keeps the bit the value presents, as it does for a length with no content to measure. The refusal moves
    to the one place where two things can disagree. A flag bound to a list or a chain is one value handed to every
    entry, so the parent checks each entry's input against it. An input that a chain supplies from the entry before
    is checked by the chain. Neither is a refusal of the entry's codec. A flag that a child says and that something
    else in the parent also says is derived from two sources, and the parent refuses a value whose sources
    disagree (`InconsistentSource`).
    *Landed 2026-10-31.* `codec_roles` records the inputs a value says and the checks that move to the parent;
    `classify_with` reads the held codecs' inputs from either a generation's resolved imports or a document's own,
    so the analysis and the generation agree. Ten documents became total and lost their declaration: the Zenoh
    `wireexpr`, the three declarations that hand `N` on to it (`decl_kexpr`, `decl_subscriber`, `decl_token`),
    `interest_body`, `request`, `open_body` and the three undeclarations. A parent that held one of them no longer
    passes the bit, and a carrier flag bound to one is derived: the transport envelope's `A` from the `init` or
    `open` arm, a request's `N` from its key expression. The parents of `chain_prev_entry` gained a refusal, since
    every entry now says `tagged`, which the chain hands each of them from one bit, and the entry codec still
    refuses at `after_marker` until R4b. A Rust broadcast log of an element that says a flag input stores the flag as
    the element says it, and its `publish` no longer takes it. A flag that was overridable lost its override where it
    became derived (`header_a` of the transport envelope, `header_n` of `interest_body`).
  - **R4b, gate groups.** The elements gated on one input or one one-bit flag form one group for each polarity. A
    group of one element is that element, as it is now. A larger group becomes a struct, and a gate with elements
    under both polarities becomes a sum with one arm for each, named after the flag (`{Flag}` when it is set,
    `Not{Flag}` when it is clear). A stated length of absent content joins the arm in which its content is absent:
    that is the third bullet above. The source presents the group or the sum, each form holds it, and the flag is
    derived from it. An input gated on several elements is then said by one group, and R4a applies to it.
    *Landed 2026-11-01.* A group is read off the document by `codec_roles` (`GateGroup`): the presented fields one
    gate decides, by side, a gate being a flag-input one bit wide or a one-bit flag of one of the codec's own
    carriers. A stated length whose content is all on one side is on the other side. A group of one side is a struct
    `{Codec}{Gate}` that a value holds or not (`Option`). A group of two sides is an enum of that name, with a side
    `{Gate}` present while the gate holds and `Not{Gate}` present while it does not. An element whose type differs
    between the forms (text, bytes, a list, a body) is a type parameter of the group, so one type serves the source
    trait, the parts, the decoded value, the view and the owned form. Each form holds the group in one field
    named after the gate, and the source trait presents it by one accessor. The decode still reads each element
    into a local, a list or a body included, and builds the group under the test it read them by. The encode
    binds each element back to an `Option` local, so each statement that writes an element is the one it was. The
    gate is derived from the side: a flag of the codec as one gated field's presence was, an input as R4a says
    (`InputSource::Group`). Two refusals go with it: fields one flag announces that disagree, and a stated length
    beside its content. Eight documents became total: `init_syn_body` and its envelope, `decl_queryable` with the
    `declaration` and `declare` that hold it, `chain_flag_entry`, `chain_prev_entry` and `value_zbuf`. The Zenoh
    `init_body` and `join` hold their group and keep the refusal of R1 for their `zid`.
  - **R4c, disjunctions**: the first bullet above, with each satisfying assignment of the flags as one arm.
    *Landed 2026-11-01.* A group is now a sum of arms (`GateGroup::arms`), each the elements present under one
    assignment of its gates, and possibly no arm (`absent`); R4b's two sides and one side are its cases. A gate
    `a.X || b.Y` whose clauses each read a one-bit flag of the codec's own carrier, a different flag each, that no
    other gate reads and nothing else derives, makes a group with an arm for each satisfying assignment, each arm
    holding every field the gate gates, ordered by how many flags it holds set and then in the gate's order; the one
    assignment that does not satisfy it is no arm. Each flag is derived from the arm (`Derivation::ArmOf`), and the
    gate is no longer a check of the source. The arms are named after the flags they hold set (`WantsA`, `WantsB`,
    `WantsAWantsB`, `Neither` for none), and the group after the carrier and its flags
    (`flags_wants_a_or_wants_b`). A disjunction over an input or a chain's membership stays a check; the latter is
    R6. Three documents became total: `present_if_disjunction`, the Zenoh `interest`, and the network envelope that
    holds it.
  - **R4d, an input every arm says.** A variant whose every arm, the default among them, the codec hands an input on
    to, and whose codec says it, says the input: an attribute synthesized over a sum is the arm's, and a value holds
    one arm, so exactly one thing says it in any value. R4a's rule is that rule, read over the arms.
    *Landed 2026-11-01, after R1.* `InputSource::EveryArm` holds, for each arm's codec, the input of it that is bound,
    since an arm may name the input otherwise, and `input_{i}` matches on the arm. No arm is held to a handed value,
    since none is handed, and a parent derives the flag from the embedded variant by R4a's rule unchanged. A second
    bind of one input on one arm's import is not this, since two inputs of one arm can disagree. A consumer's
    parent-tag dispatcher for its wire expressions is the case that asked for this, and it and nine of the codecs above
    it became total. Its `request` did not: that holds a query whose extension chain keeps its refusal, where one arm
    of three says an input the chain supplies.
  - **R4e, an input some arms read.** R4d's sum again, with the attribute undefined on the other arms. An arm the
    codec does not hand the input to has no bit it could change, so a value in that arm has nothing to disagree with:
    the input is "don't care" there, not unknown. The value says `Option<bool>`, and nothing is left for the codec to
    be handed.
    *Landed 2026-11-02.* `InputSource::SomeArms`, and `Forward { partly }` for a body that says an input this way, so a
    codec that hands it on says it the same way. `input_{i}` answers an `Option`. Such a codec's encode takes no
    argument and refuses nothing for it, so an extension entry with one ZBuf arm became total. The holder is another
    matter: its flag or chain states a value for every entry, so `None` agrees and `Some` is held to that value. A
    carrier flag bound to such a body is therefore checked and not derived, because a value in another arm leaves the
    bit the value's own, and a chain keeps its refusal until its list holds its law in its type. A broadcast log stores
    a flag for every element, so an element that says one partly is still handed it.

  Other backends keep their checks until they take the source interface. Their encode is still handed every input.
- **R5, a shared count.** Lists that share one count are presented as one list whose entries carry each list's item,
  the second one optional when its list is gated.

  *R5 landed 2026-11-01, and replaced the sentence above.* An `Option` on each entry lets a value give some entries
  a second item and others none, which the wire cannot carry: one refusal would have left for another. The gate
  decides the second list whole, so it is a sum (`options.H`): the arm where it holds holds both lists as one value,
  and the other holds the first list alone.
  - That value is `Aligned<A, B>`, two lists its constructor holds to one count, with no mutable access but a
    decode's (amendment of 2026-11-05, below), as `Bounded` is. `Σ n. Vec n A × Vec n B` and `Vec n (A × B)` are the
    same type, and the first is the one the wire has: two runs of entries, which a view holds as two spans of bytes
    with nothing copied to pair them.
  - `gate_groups` puts the list that is always present on both sides of the gate, and the group says the two are
    aligned. The second list is then no second source of the number (`counted_with_another`): the count is the first
    list's, and the encode has nothing to compare.
  - The `Derivation` keeps both lists, and `checks` is unchanged, for an encode that holds no group.
  - Three lists of one count, two lists that are both gated, and two that are always present stay a check: no
    document in the tree is one, and each stays correct as a check.
  - `repeat_unconditional_count`, the conformance mirror of a link state's weights, became total and lost its
    declaration.
- **R6, a gate on a chain's content** (`chain.has(id)`, SCE_FORGE.md §4.6.2). Where the entry the gate names carries
  no content of its own, the entry is derived from the field's presence. Where it does carry content, the relation
  is a dependent pair, and the codec keeps `may-fail` until this ADR's open question is answered.
  *Designed 2026-11-01, after the open question.* The answer is no: two documents name an entry with content, so
  R6 takes the dependent pair, and an entry with no content is its case where the content is nothing.
  - **The language.** A chain is a sequence of entries, at most `D` long, and `has(k)` is a predicate of the
    sequence. The sequences it holds for factor in exactly one way, at the first entry whose identifier is `k`:
    `(E∖k)^a · k · E^b` with `a + b ≤ D − 1`, where `E∖k` is an entry whose identifier is not `k`. The sequences it
    does not hold for are `(E∖k)^c` with `c ≤ D`. The first is a list with one place marked, the one-hole context of
    a list (Huet's zipper, the derivative of the list type), with the entry at that place.
  - **The value.** The gate is a variable of the group machinery of R4 (`GateVar::Member`), so the fields it
    decides form a group whose arms are its cases, and a disjunction with a flag (`has(7) || header.wide`) or a
    second key is an R4c group over several variables. The chain is an element of every arm, since its type
    differs between them. The arm where the gate holds holds `Placed<L, D − 1, 1>`: the other entries and the place
    of the named one among them. The arm where it does not holds `Bounded<Except<L, k>, D>`. A group over several
    keys holds one place for each key its arm holds set.
  - **The place is part of the value.** The protocols these documents describe do not order a chain's entries
    (a Zenoh sender writes source info, shared memory and attachment in that order, so the marker of a `put` is
    in the middle of a chain that has an attachment). A fixed place for the derived entry would write a frame that
    a decode accepted in another order with its entries moved, which law 4 forbids, or would make the decode
    refuse it. With the place in the value, every frame the decode accepts is written back as it came.
  - **The checks are at the constructors.** `Placed::new` checks the place against the entries and that no entry
    before the place has the identifier `k`; `Except::new` checks the identifier; each counts against its bound
    as `Bounded` does. They return `CodecError` and are the one place left that can.
  - **The named entry.** Its content is the entry's codec specialised at `k`: the identifier's bits are fixed, and
    where the identifier holds a variant's tag, the arm of that tag is the body. Where nothing is left, as for the
    Zenoh marker `0x12` (identifier 2, mandatory, unit encoding; `Z` is the chain's own flag), the arm holds the
    place alone. The encode writes the entry from the identifier and the content, and the decode builds the
    content from the entry it finds there.
  - **The chain's own gate.** A chain that is itself gated (`header.E`) is absent exactly when it holds no entry
    (R7), so the arm where the gate holds has its chain present, and the flag is derived from the arm and the
    other entries.

  It lands in three steps, as R4 did: the runtime's types; R6a, a named entry with no content (the consumer's
  `put` and `chain_has_marker`), where the roles and the generator land together because a group drives the
  generation and the analysis must say what it generates; and R6b, a named entry with content.
  *The runtime's types landed 2026-11-01.* `membership` holds `Key<E>` (a kind of entry, generated over every
  form of the entry), `Except<L, K>` (a list with no entry of the kind, checked by `new`, and an `Entries` like
  any list, so `Bounded` holds it) and `Placed<L, K, MAX>` (the others, at most `MAX`, and the place, checked by
  `new` against the bound, the end of the list and the first-occurrence rule). The encode walks a `Placed` as
  `Slots`, each entry and `Slot::Named` at the place, and a walk whose entries disagree with their count panics
  as a bounded walk does.
  *R6a landed 2026-11-01.* The runtime's types first took the chain's bounds: `Except<L, K, MAX, MIN>` counts the
  chain, `Placed<L, K, MAX>`'s `MAX` is the chain's, so both arms hold the one list `L`, and either is walked as
  `Slots`; `place_first` splits a decoded chain at its first entry of the kind, and `Without` reads a view's
  chain without the named entry, since a span of bytes cannot leave a middle entry out.
  - `codec_roles::named_entry_is_bare` says whether the entry a gate names is its identifier alone: the identifier
    is a whole flags carrier, the flags it leaves out are the chain's own, the carrier is the entry's one field,
    and the variant arm the identifier's tag selects presents nothing. Both import paths supply the entry's shape
    (`EntryShape`), so the analysis and the generation agree.
  - Such a gate is `GateVar::Member`, and its group holds the chain in both arms before the fields of each side;
    the gate stays in `checks` for an encode that holds no group, and `source_checks` leaves it out.
  - The source trait presents the group with the chain as one `BoundedIter` both arms refine, so a hand-written
    source cannot present a chain that disagrees with its fields. The encode binds the chain as `Slots` from the
    arm the value holds and writes `Slot::Named` from the kind's entry (`{Group}Key::named()`, the decoded entry
    with the identifier and the empty arm). A delegating `Either` over the entry's source was not possible: a
    variant's source holds references to its arm bodies, which such a value would have to make itself.
  - `chain_has_marker`, the conformance mirror of the consumer's `put`, became total and lost its declaration.

  *R6b designed 2026-11-01.* An entry with content is the value's to hold, not the codec's to derive, so the value
  holds it where it stands among the others and the arm where the gate holds needs no place of its own: it is the
  chain whole, refined to hold an entry of the kind (`Having<L, K, MAX>`), the place being where its first one is.
  That is the dependent pair of the language above with nothing derived: `(E∖k)^a · k · E^b` held as the sequence it
  is. A bare entry keeps `Placed`, since what the codec derives a value does not present (ADR 0058 §1). Both arms of
  such a group walk as one `BoundedIter`, so its encode is the encode of any chain. It lands in two steps:
  - R6b-1, one key on a gated chain (`chain_has_envelope`): the arms' defaults are an absent chain and nothing
    to hold, as R6a's are.
  - R6b-2, a chain that is always present, and several keys on one chain or a key in a disjunction
    (`chain_has_tagged`): both arms of an always-present chain hold an entry or more, so a value's default holds
    the default entry in the arm its identifier selects, and several keys hold one refinement for each key an
    arm holds.

  *R6b-1 landed 2026-11-01.* The runtime adds `Having<L, K, MAX>`. `GateVar::Member` says whether its entry is
  bare, and `memberships` holds every one-clause gate whose key its identifier can hold (`named_key_fits`: no
  wider than the flag or field, no bit the identifier leaves out), a bare entry on any chain and one with content
  on a gated chain. Where such an entry's gate holds, the arm holds `Having` and its walk is the chain's, so the
  encode, the decode and the view read the chain as any chain; only the refinement is new. `chain_has_envelope`
  became total and lost its declaration.

  *R6b-2 landed 2026-11-01, and replaced part of the design above.* The design held one refinement for each key an
  arm holds, and left the gate in a disjunction a separate problem. `chain_has_tagged` showed one structure behind
  R6a, R6b-1 and both: a field's gate is a formula over atoms, the chain's memberships and the one-bit flags of the
  codec's own carriers joined with them, and the value is the sum over the atoms' assignments, a truth table.
  - `membership_groups` takes the least set of a chain's atoms closed under the gates that read one, and makes one
    group with an arm for every assignment: the chain, refined by what the arm sets and clears, the fields whose
    gates hold, and a stated length where its content is absent. `chain_has_tagged` has three atoms and eight arms.
    A flag among them is derived from the arm (R4c), and every arm holds the chain, so a value always holds one. R6a
    and R6b-1 are the case of one atom, with the same arms.
  - A flat sum is the choice over a decision tree that shares arms: `priority` turns on `has(7)` and `wide` together
    and the chain on `has(7)` and `has(9)`, so the atoms do not factor into independent parts, and a value that
    held them apart could disagree with itself.
  - The runtime's refinement is one type, `Chain<L, H, A, MAX, MIN>`, over sets of kinds (`Kinds`, tuples of up to
    eight). `Except` is its `H = ()` and `Having` its `A = ()`, and both are gone: three copies of one check.
  - A chain that is always present holds one entry or more, so a value's default is the chain's own default in the
    arm its entries' kinds select with every flag clear. The kinds are asked of the entries at run time, as a decode
    asks them, because the identifier of a default entry is the entry codec's to say (a variant's default arm can
    set it) and the generator would otherwise state it a second time.
  - A bare entry keeps `Placed` only as a chain's one gate. Among other gates it is held where it stands: one place
    says where the first entry of one kind is, and the chain whole says it of every kind.
  - The identifier is now judged before the statement of totality, since the refusals a codec has are those of the
    entries its identifier tells apart; a document with no such identifier used to get a verdict about them first.
  - The gates stay checks where a gate reads two chains' entries, an input or a flag something else derives, or
    where the atoms number more than eight (256 arms). No document in the tree is one, and each stays correct as a
    check. `chain_has_tagged` became total and lost its declaration, the last chain gate in the tree to do so.

  *Amendment of 2026-11-05: R5's and R6's values are filled in place by a decode.* A Rust decode that read a
  group's lists and chain into locals and built the arm from them by value carried a copy of each inline list in
  its frame, and one more for each move (measured on an MCU client: a put's `decode_into` frame of 1,416 bytes, its
  decode chain 77% of the worst stack chain; docs/adr/0077 §7). The eager decode now installs the arm the gates name
  before it reads the first element it builds, and reads each element into the arm's field. Two of R5's and R6's
  types are filled that way, through one door each, and each door keeps the type's invariant after every call:
  - `Aligned::refill_first` fills the first list where the arm holds it and gives the second as many default
    entries, so the two are of one count until `Aligned::refill_second` reads the second and holds it to the
    first's count. A first list past the second's bound, or past what the second's profile holds, is refused there;
    on any `Err` both lists are empty. So an `Aligned` is of one count after every call, whoever calls it.
  - `decode_chain_in` (and `decode_placed_in` for a bare entry's place, R6a) installs the arm a function makes of
    a chain not yet read, fills the chain where the arm holds it, and checks its bounds and kinds there.
    When they are not the arm's, or the fill fails, the value is put back to its default, so it holds no chain its
    type does not describe once the door returns. A chain's kinds name its arm only after it is read, so the decode
    expects the arm where it holds no gated kind and, when the chain holds one, reads it again from where it began
    into the arm its kinds name; the second reading holds the kinds of the first. `Placed`'s arm is installed
    holding the named entry alone, which is a value of its type.
  - The doors are a generated decode's. They cannot be private to the runtime, since the decode that calls them is
    generated into the consumer's crate, nor sealed, since a key the generated code can name any crate can name.
    They are hidden from the documentation (`#[doc(hidden)]`), and the functions the chain door is handed for the
    arm it installs and finds capture nothing, which the build asserts (each is zero-sized), so nothing it is
    handed holds state an unread chain could be kept in; only a static the caller writes on purpose could. They are
    called directly, so the door costs no indirect call. The guarantee the types state is therefore exact for every
    caller of `Aligned`'s doors, and for every caller of the chain doors that does not keep the chain `install` is
    handed.
  - A view's group keeps its locals: a view's list is a span of the frame, a few words whatever its bound.
  - A group whose gates are not all read before its first built element (a flag carried after it) is still built
    by value, with the old copies; no document in the tree is one.
- **R7, a chain closed by an entry flag holds at least one entry.** A chain that ends at the entry whose flag is
  clear (`terminate-on="entry-flag"`) is one entry or more: every entry but the last has the flag set, so the
  grammar has no word for none. Two places disagree with it. The encode accepts a list with none, writing no byte
  for an ungated chain, and setting a gated chain's flag from `Some` before writing no byte. The decode stops
  when the frame ends before the first entry and builds the empty list. An empty chain is therefore read back only
  where nothing follows it on the wire; elsewhere the decode reads the next field as an entry, which is a value the
  encode accepted and the decode does not reproduce (ADR 0058 §5 law 1), and no refusal names it. Whether a frame
  is accepted then depends on what follows the chain, which is no grammar of the chain. Found 2026-11-01 while
  reading the chains R6 names; it comes before R6 in the order of work, since R6's arms hold their chains in its
  form.
  - The decode refuses a chain that the frame ends before its first entry (`NeedMoreBytes`), as it refuses one that
    ends after an entry whose flag is set. This narrows what the decode accepts, by frames no sender of the
    grammar writes, and it is the one change of this ADR that does. The stop at the end of the frame belongs to a
    chain that ends with the frame (`terminate-on` not `entry-flag`), whose loop the entry-flag chain shares in
    every backend's generator. The decode is not the source interface, and every backend decodes the same frames,
    so the six backends change it in one step.
  - The list of the chain is bounded below by one, checked by its constructor as `Bounded` checks its maximum
    (`Bounded<L, MAX, MIN>`, `MIN` defaulting to 0 so that every other list reads as before).
  - A gated chain stays an `Option` of that list. An `Option` of a list of one entry or more is the same type as a
    list in which no entry is the absent chain, and it is that under every gate R4 holds (a flag, an input, a
    group, a disjunction), where the plain list would hold only under a flag that nothing else reads.
  - A source that presented a present empty chain wrote no frame its decode reproduces, so law 4 does not keep its
    bytes.

  *The decode landed 2026-11-01, alone.* The generator's loop for a chain reads the stop at the end of the frame
  only for a chain that ends with the frame (`chain_end_of_frame_stop`), in the six backends and in the Rust view's
  scan, and 117 goldens lost the stop. It narrows the decode by the frames above and refuses them as short, so a
  value the encode accepts with an empty chain is now refused where it is read, not read as another value. The
  encode's types follow in a step of their own.

  *The encode landed 2026-11-01, in Rust.* `Bounded` and `BoundedIter` take `MIN` after `MAX`, defaulting to 0, and
  their constructors check it; an array converts where its length lies in the bounds, and a `heapless::Vec`, which
  may be empty, converts only where `MIN` is 0. A chain closed by an entry flag is `Bounded<_, MAX, 1>` in every form
  and in the source trait (`codec_totality::list_least`):
  - The builder holds `Bounded<heapless::Vec<_, N>, N, 1>`, whose default is one default entry, so a codec's default
    value is a frame its decode reads back; the envelope's default was a header its own decode reads as cut short.
    The decode and the projection from the owned form fill it where it sits through `Bounded::refill`, which checks
    the count it leaves and restores the fewest default entries on an error, so the list is never outside its bounds.
  - A view of a chain that is always present holds `NonEmptyListView`, the first entry decoded and the list after
    it, since a view needs a default and a list over bytes has none. A gated chain's view stays an `Option` of a
    `ListView`, whose default is the absent chain, so no view of a Zenoh message grew.

    *Amended 2026-12-27: a chain an arm of a group holds.* A gate that decides the chain with another field puts it
    in an arm of a group (R4b, R4c), where the view holds it with no `Option` of its own. The view's read makes the
    arm of the `Option` it read the chain into, and asks the list for no default (`rust_group_storage`). Where the
    group's default starts in the arm that holds the chain, as where a clear flag says it is present, the view holds
    it by its first entry as it holds one always present (`codec_totality::held_by_its_first_entry`, by
    `GateGroup::default_arms`, which the group's own default is printed by). A view of either form did not compile
    before: the build reached the refusal of a list view over no bytes that holds an entry, in the runtime and with
    no word of the document. A document of the corpus states the first form (`codec_admission_beside`).
  The other backends write the list their value holds, past its bound or empty, as their encode's contract states
  for every list; they take both bounds when they take the source interface (ADR 0058 §6).
- **R8, a law on the inputs of a list's entries.** R4a left two refusals with the list: a flag bound to every entry of
  a list, which the parent checks each entry against, and an input a chain supplies from the entry before, which the
  chain checks. Both are a relation between entries of one list, or between the list and one value beside it, that
  every entry's codec takes part in and none can hold alone.
  *Measured 2026-11-02, after R4e.* 14 documents in the tree declare `may-fail`. Nine refuse at this relation and
  nothing else: four for a bound flag alone (`chain_flag_carrier`, `repeat_flag_carrier`, `repeat_flag_gated`,
  `chain_flag_forward`), one for the entry before alone (`zenoh_query_value`), and four for both
  (`chain_prev_carrier`, `chain_prev_gated`, `chain_prev_tail`, `chain_prev_tail_gated`). Of the consumer's 37
  declarations, 35 no longer refuse anything, and the two that do (`query` and `request`) refuse at the entry before.
  The other five in the tree are four content-line codecs (ADR 0077 §3) and the parent R4e left (`some_arms_say_parent`).

  Both relations are a language over the list that a small automaton decides: a state, a value each entry must say
  in it, and the state after the entry. A bound flag is the automaton whose state is the flag and never changes.
  The entry before is the automaton whose state starts clear and becomes whether the entry has the identifier. A list
  with both runs the two together, one state for each. The list is the refinement of its entries by that language,
  and its constructor runs the automaton once, as `Bounded::new` counts once.
  - The runtime holds one type, `Lawful<L, A>`: a bounded list or a chain `L`, and the state the automaton `A` starts
    in, which is the value's to give where the automaton's start is not fixed. `new(start, list)` runs `A` over the
    entries and returns `None` where an entry says a value other than its state's. An automaton is generated for
    each list, over every form of its entry, as a chain's kinds are (R6); it asks each entry the input through
    `{Codec}::input_{i}`.
  - A bound flag is derived from the list's start, as any derived flag is: the encode writes the start in the flag's
    bit, whatever the carrier the value presents holds there. An empty list still has a start. That is also what a
    decode needs: the frame states the flag before the list, whether it has entries or not, and a flag derived from
    the first entry would read an empty list's flag as clear.
  - A list that a gate leaves absent has no start. The carrier then keeps the bit the value presents, as R4a says of
    a gated body that is absent, so the flag is the value's exactly where nothing else says it.
  - A parent's own input bound to every entry is said by the list's start (R4a), and partly where the list is gated,
    which R4e already says.
  - The automaton of the entry before has no start the value gives. A list that runs only it holds `()` there.
  - The decode reads each entry under the state the automaton is in, as it reads the input now, so the entries it
    reads say that state, and it builds the list through the same constructor.
  - Each check of the parent and of the chain at the encode goes, and with it the refusal `PresentIfMismatch` at a
    list. Law 5 holds it: `new` refuses exactly the lists the encode refused, with the same kind where a decode or a
    projection converts the error.

  It lands in two steps: R8a, the type and a bound flag, which makes `chain_flag_carrier`, `repeat_flag_carrier`,
  `repeat_flag_gated` and `chain_flag_forward` total; and R8b, the entry before, which makes the other five total,
  and the consumer's `query` and `request` with them. Rust first; the other backends take the law when they take the
  source interface (ADR 0058 §6), as they take R7's bounds.

  *R8a landed 2026-11-02.* The runtime holds `Lawful<L, A>` over a `Bounded` list, with `Uniform<S>` and
  `AfterKey<S, K>` as its automata and a tuple of them for a list with several. `codec_roles` records a list's laws
  (`list_laws`) where it recorded checks, and a bound flag is a `BoundInput` derivation whose site is the list. A parent's
  own input handed on to such a list is `InputSource::List`, partial where the list is gated. Three cases keep the check:
  entries that say the input in some of their values only, a chain whose memberships a group holds (R6, whose `Chain`
  does not yet hold a law), and a flag a declaration of another kind also derives. The four documents above lost their
  declaration. A parent no longer overrides the flag, so `{Codec}Overrides` lost its field. Each walk of a lawful list
  runs the automaton again and panics where an entry says otherwise, as `BoundedIter` does for its count.

  *R8b designed 2026-11-02.* The entries the entry before supplies an input to are, in the tree and in the consumer,
  entries that say it in some of their values only: the value entry of a query reads `after_shm` in its ZBuf arm and
  nowhere else (R4e). An entry that says nothing of an input has no bit the input could change, so it disagrees with
  no state. The automaton reads what an entry says as an `Option`: `Says` answers `Option<bool>`, a step admits an entry
  that says nothing, and the state after it is what it would be after any entry (the flag, unchanged, for a bound
  flag; whether the entry has the identifier, for the entry before). That also lifts the first of R8a's three cases
  for a bound flag, so a list keeps the check only where a group holds the chain's memberships or another
  declaration derives the flag. A bound flag of a list whose entries all say nothing is still the list's start: the
  frame states it, and a decode reads it back. The kinds the entry before is asked for are the chain's `Key` types,
  generated for the identifiers its binds name as they are for the ones its gates name (R6).

  *R8b landed 2026-11-02.* `Says::says` answers `Option<bool>`, and both automata admit `None` with the state they would
  have after any entry. `codec_roles` records an input a chain supplies from the entry before as a list law, and a
  chain whose memberships a group holds keeps the check. The five documents above lost their declaration: the query
  value and the four chains that read the entry before. A refusal test whose document tags a variant by the flag the
  import binds still declares one, since there the flag has a second derivation and the chain keeps its check. The
  tree's codecs that still declare `may-fail` are the four content-line codecs (ADR 0077 §3) and `some_arms_say_parent`.

  *Amended 2026-12-01: a view's scan judges the law.* A view's scan reads each entry of a lawful list once, to check
  it and count it, and then made the list by `Lawful::new`, which walked the list again to run the automaton: every
  entry was decoded twice, and the second walk was a copy of the entry's read without the hook, linked for that check
  alone (a consumer measured 969 bytes for one chain beside the 896 of the hooked read). The scan now runs the
  automaton on each entry as it counts it: the runtime's `Judging<A, E>` steps the law, `walk_chain` and
  `walk_chain_with` hand it each entry they count (`()` for a list with no law), a repeat's loop steps it after the
  entry's read, and `Judging::lawful` makes the `Lawful` list from that judgement where every step held and the
  list counts the entries stepped. It is the second way to hold one, beside `Lawful::new`, and it holds the list to
  the same law. The refusal is the same `PresentIfMismatch`, recorded after the scan as before, so a frame's first
  refusal does not move. The eager decode and the source interface are unchanged: their lists are held in memory, and
  `Lawful::new` runs over them without decoding anything.

  *Amended 2026-12-02: the law's step is one function for each law.* The consumer measured the typed scan of its
  query value's chain, whose list is held to the law of the entry before, at 242 B (`walk_chain<.., Judging<..>>`)
  where the same scan with no law was 116 B. Read from the code, the step of the law, the `Option` of its state and
  its count of the entries stepped were inlined into the scan's loop, and the loop tested the frame once to judge the
  entry and again to count it. `Judging::step` is now `#[inline(never)]`: one copy for each law and form of entry,
  which every scan of a list held to that law calls (a chain's scan, by its rule as a type or as data, a repeat's
  loop, and the form held in place for a hot body). `walk_chain` and `walk_chain_with` test the frame once after
  the entry's show, and count and judge the entry in that branch. `Judging` keeps its count of the entries stepped,
  inside the step, so `Judging::lawful` still holds the list to the number of entries it judged; a scan that judges
  is the scan that counts and one call for each entry it counts. What a frame reads and refuses does not move.

- **R9, the encoded length of a body.** *Added 2026-12-08, from a consumer's document.* A field an embedded body is
  read from the length of (`sce:length-from`) holds how many bytes the body encodes to, and the analysis took that
  number as one with no bound: `number_bound` had no arm for `Derivation::EncodedLengthOf`, so a field narrower than
  64 bits refused `LengthOutOfRange` whatever the body was. The consumer's one-byte size before a record of two bytes
  and a byte string of at most 252 was refused as one that "may be past 255", and its document had to declare
  `may-fail` for a refusal no value reaches.

  The number has a bound, and it is not a new one. A frame a codec encodes is no longer than the codec's largest
  frame, which `codec_size::largest_encoded_bytes` answers for the size of a log's slot (ADR 0062, step 6a), and
  answers only where it is sure:
  - a field at its full width, a VLE and a QUIC variable-length integer at the longest their width takes;
  - a field or a body a gate may leave out as if it were there, and the widest arm of a variant, an arm a build
    feature gates among them;
  - a byte string, a text and a list at the bound its type holds (R1, R2), a chain at its depth, each entry at its
    codec's largest frame;
  - the padding a `sce:dma-burst-align` codec fills up to its payload;
  - a codec it holds at that codec's own largest frame, read the same way;
  - no number where a field states no bound, where an import is not a document the build reads, or where the imports
    close a cycle, and then the name of the field or the import that leaves it so.
  The bound is never below a frame the body's source can present, on the premise of R1 and R2: the source holds each
  bounded thing in a type that cannot exceed its bound. It may be above the longest frame (two fields no value holds
  together count both), which costs a check and never a wrong byte.

  `Imports::codec_largest_encoded_bytes` asks it of the body's codec, and `number_bound` takes it for an encoded
  length, the largest of them where several bodies share the number. Both routes to the analysis answer from the one
  function. The generation route reads `ImportContext::codec_largest_encoded_bytes`, which
  `validate_and_enrich_imports` fills beside `codec_source_can_refuse`; the route that reads a document with its
  imports unresolved (`UnresolvedImports`) reads the import where it is asked. A length whose field holds the bound
  is no refusal, and the plan writes it with nothing checked (`Narrow::Cast`). One whose field does not, or whose
  body has no largest frame, is refused as before, and the refusal now says which: "the body it counts encodes to as
  many as 256 bytes", or the field of the body that states no bound, in the words a size is refused in
  (`codec_size::Unbounded`). `codec_size::held_bytes` is the one sentence for a held codec with no size, for the
  report of a size and for this refusal. No diagnostic code is added.

  - No document of the tree declared `may-fail` for this refusal alone, so none loses its declaration.
    `codec_quic_varint_positions` keeps its own for the varint its value presents, and its encode loses the check of
    `inner_len`, which a body of two bytes never reached.
  - `codec_encoded_length_checked` held the refusal in a 16-bit field before a body of at most 511 bytes. This step
    would have left it a codec that refuses for its body alone, and the kind without a case that reaches it (Law 3).
    Its length is now one byte: the catalog holds a body of 255 bytes, the most the byte says, and refuses one of 257
    before a byte is written.
  - The figure a profile sized a frame's storage by (`ImportContext::codec_max_bytes`, a generated
    `MAX_ENCODED_BYTES`) was another number, from a formula of its own that could be below a frame. It is this size
    since the same day, read for the node (`codec_size::Measure::WRITTEN`: a byte string and a list at what a storing
    form holds of it), so no frame is past a stated `MAX_ENCODED_BYTES`, and a codec with no largest frame states
    none. The most bytes an algorithm's call of an encode answers reads the bound above (ADR 0205, "Decided while
    building", 3, which records both).

  *Amended 2026-12-25: the field's bits bound the number, not its type.* A fixed field may have fewer bits than its
  type (ADR 0095 §3), and an encode writes those bits alone. `largest_held` read the type, so a `uint32` of 24 bits
  was one that holds 2^32 - 1: a body whose largest frame lay between the two was judged to fit, and a body with no
  largest frame was checked against the type. Every printed encode then wrote a body of 2^24 bytes behind a length of
  zero, a frame that says another body, and refused nothing; Rust's table form alone refused it, its rows being
  written from the field's bits. `largest_held` is now the bits a frame holds of the field (`BitSize::number_bits`),
  less the sign of a signed one, and the analysis, the seven printed encodes and the table's rows read that one
  number. The length of a byte string or a text and the count of a list could not lie: the type of what they measure
  is already held to the bits that carry them (ADR 0077 §1). So a length in a signed field narrower than its type is
  now a refusal the analysis names, and the content's bound, which counts the sign among the bits, is above it.
  `codec_encoded_length_narrow` is the case: a `uint16` of eight bits before a body of 255 bytes, and one of 256
  refused.

A source made of refined types cannot be refused, but the refinement leaves the trait shape alone. A consumer that
implements `XSource` on its own type returns refined values from the same accessors.

## Laws

For every codec `X`:

1. **Declaration.** `X` is declared total exactly when the analysis finds no refusal (§3).
2. **Soundness.** For a total `X`, `encode_source` returns `Ok` over every sink whose error is uninhabited. Two things
   hold it: the type of §4, and the conformance sweep, which runs every source shape ADR 0058 §5 lists, the shapes
   that break each bound included, against every total codec.
3. **Completeness.** For a `may-fail` `X`, each refusal the analysis names has a conformance source that the encode
   refuses with that kind.
4. **Conservation.** The bytes of every accepted source are those before this ADR. The 40,000-frame sweep and the
   golden bytes do not move.
5. **Refinement** (each step of §6). A refined constructor refuses exactly what the encode refused before the step,
   with the same kind, and a decode of a frame refused by the new type gives the error it gave before.

The mutation round for step 1 kills five mutants:

- an analysis that drops a kind;
- a check that accepts an untrue declaration in either direction;
- a facade that keeps `Result` on a total codec;
- a widening that narrows;
- a transitive refusal that is not propagated.

## Consequences

- A caller of a total codec writes `let bytes = X::encode_to_vec(&v);`. A caller of a `may-fail` codec writes `?` and
  knows it is not a formality.
- Adding a refusal to a total codec is refused where it is written, with the reason. A consumer's types change only
  when an author declares the change.
- `SceSink` implementors outside the tree add `type Error = CodecError;`. In the consumer that is one impl
  (`TxSink`).
- The consumer's codecs change in step 1 by their own totality. A total codec drops one `?` at each call site,
  and a `may-fail` codec is unchanged. Each step of §6 then removes `?` from the codecs it makes total.
- The `may-fail` codecs of step 1 are the list of what §6 has left to do, read off the documents.

## Considered alternatives

- **The uniform `Result` of ADR 0058 §2, kept.** Refused, because it discards what the build knows and contradicts
  ADR 0063.
- **The signature inferred from the analysis, with no declaration.** It is sound, and a schema edit then changes a
  public signature with nothing at the author's end to say so. Refused for the reason of §3 in "The textbook
  structure".
- **Totality per representation**, a plain `encode_to_vec` on the builder or the view of a codec whose trait admits
  more. It splits one codec's surface by representation, leaves `encode_source` fallible, and rests the view's case on
  a tested law, not a type. Refused. A decoded view becomes total when its codec does.
- **An `unreachable!()` in a total `encode_to_vec`** in place of the sink's error type. It is shorter, and the proof
  sits in a comment where the compiler cannot check it, so a refusal the analysis misses becomes a panic in a
  consumer rather than a compile error in the golden build. Refused.
- **A `may-fail` declaration kept as a reservation** for a codec that might gain a refusal. Refused, because it is an
  untrue statement that every consumer pays for. A codec that gains a refusal changes its declaration in the same
  commit, and its consumers see the change in their types.
- **The refinement of §6 first, with no declaration in between.** It reaches the same end, and the codecs it has not
  reached yet stay without a stated totality for as long as it takes. The declaration makes the remaining work a
  visible property of each document and lets the total codecs return their bytes now.

## Order of work

1. The analysis, the declaration and its check with the two codes, the sink's error type, the signatures of §4, the
   widening of §5, and the declarations across the tree. The goldens are regenerated once. The conformance sweep
   holds laws 1 to 4, and the mutation round holds the five mutants above.
2. R1. Then R2, R3, R4 and R5, each one step, each removing the declarations it makes untrue.
3. R7, then R6, then R8a and R8b.
4. The other five backends, as each takes the source interface (ADR 0058 §6), with the same signatures in their
   idiom: a total encode returns its bytes, and a `may-fail` one returns the backend's failure. *Amended by ADR 0081
   (2026-11-03):* the refinements of §6 reach each backend through the encode plan, which names them, and its printer.

## Questions left open

- Whether every `chain.has(id)` gate in the tree names an entry with no content of its own (R6). *Answered
  2026-11-01: no.* The Zenoh `put` of the consumer and `chain_has_marker` name the marker `0x12`, whose identifier
  is the whole entry header but its continuation flag, so nothing is left. `chain_has_envelope` names `0x2` by the
  4-bit identifier alone, which leaves the mandatory bit and the body, and `chain_has_tagged` names entries that
  carry a body byte. R6 therefore takes the dependent pair.
- What holds a flag bound to a body that some arms of its variant say, where an arm says nothing
  (`some_arms_say_parent`, left by R4e). The flag would join the arms that say nothing, which are the held codec's
  arms, not the parent's; the parent would hold a sum over another codec's arms. Open until a document in a consumer
  needs it.

## Amendment of 2026-12-10: the stop is no panic in a release build (ADR 0219)

The stops this ADR names (a walk whose entries disagree with their count, R2; a walk whose entries break their law,
R8; a default list that breaks its law) stay where they are and stop what they stopped. What a stop is changes
(ADR 0219, D2). Each goes through the runtime's one stop, which panics with its message only where debug assertions
are on. A release build aborts the process with `std` and halts in place without it. "Panics" in this ADR reads as
that stop. A total encode still returns its sink's error and nothing else (ADR 0219, D3).

## Amendment of 2026-12-13: a fact the generator decides is not checked again; a list's law is not such a fact

A consumer measured its writer and asked for two things: a constant for a slot of a chain no read reads, and a
construction of a lawful list (R8) with no check where the generator has proved the law. The first is ADR 0180's
amendment of the same day: `{Codec}Parts::VACANT`. It is made with no check left to run, because the facts a
constructor of it would check (a default arm's tag is no arm's, and the pair's body is of the arm the tag's bits
name) are the build's own decisions. The rule it follows is this record's: a fact the generator decides is not checked
again at run time.

A list's law is not such a fact, and `Lawful::new` stays the one constructor of a list held to its law, beside
`Judging::lawful` for a scan.

- **The law reads values, not kinds.** What an entry says is read off its value. In the tree and in the consumer, each
  input an entry says is set exactly when a field of the entry is present or an arm of a group of the entry is held
  (R4a, R4e): the query value's `after_shm` is which of two arms, each holding other fields, the value holds. The
  entry before is of the kind `K` by its identifier, a number of the value, which a default arm holds as any tag no
  arm names, the kind `K`'s among them. Every one of the tree's laws (`chain_prev_*`, `chain_flag_*`,
  `repeat_flag_*`, `zenoh_query_value`) and the consumer's one (the query's extensions, `AfterKey` over the
  query entry) admits both a list that follows it and one that does not, in the types of the parts. No arm of their
  entries follows the law by its kind alone, so a generator's proof has no list to prove it of.
- **A construction with no check would be a hole.** A safe `Lawful` constructor that skips the walk would let safe
  code hold a list that breaks the law, and the encode would then write a frame whose flags disagree with its entries.
  The refusal `Lawful::new` makes today would go, and law 5 (Refinement, section "Laws") would no longer hold.
- **Deriving the input on the write side does not remove the check.** The write could take entries without the
  input and derive it from the entry before as it walks, so every list it writes follows the law. That holds where the
  input is a bit of its own. Here it is the shape of the entry (which arm of a group it holds, whether a field is
  present). An entry given without it is not an entry, and an entry given with it has the shape the caller chose. The
  write would refuse a shape the derived input disagrees with, which is the same check at another place, or choose
  the shape itself, which needs a body of each shape from the caller. Neither is a construction that cannot fail.

The check stays where the value is: `Lawful::new` runs the automaton once over the list a writer builds, and a
view's scan judges each entry as it counts it (`Judging`).
