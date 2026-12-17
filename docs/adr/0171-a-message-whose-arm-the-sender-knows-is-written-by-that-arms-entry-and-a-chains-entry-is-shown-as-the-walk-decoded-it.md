# ADR 0171 — A message whose variant's arm the sender knows is written by that arm's entry, a chain's entry is shown as the walk decoded it at a site its rule names, and an embedded body or a bytes field is written where it lies

- Status: Proposed (2026-11-29). Accepted per step on the criteria of section "Acceptance", which are fixed here, before
  any measurement of this record. The owner's ruling of 2026-11-29 (the most long-term correct, textbook structure, cost
  ignored), relayed by the consumer, makes a step that passes them accepted with no further acceptance step; a step that
  fails one is followed first by the record that repairs that axis.
- Date: 2026-11-29
- Amends: ADR 0058 (a codec encodes any value that presents its fields): a codec with a variant presents its fields in
  two interfaces, its envelope and its arm (decision 1); ADR 0126 (the writes before a variant's body are printed once):
  the head stays as it is and each arm gains an entry that calls it (decision 2); ADR 0130 (a chain's entries are shown
  as they are read): the hook is shown the decoded entry and its bytes for the frame's lifetime (decision 4), at a site
  the chain's rule holds as a constant (decision 5).
- Related: ADR 0065 (what an encode can refuse), ADR 0072 (a variant arm may name a build feature), ADR 0077 §7 (the
  wire writes every form of a value through one interface), ADR 0081 (the encode is planned once), ADR 0136 (a chain is
  read by one routine), ADR 0138 (a vle is encoded and read by one function), ADR 0168 (the form of acceptance this
  record takes).
- Requested by: a downstream bare-metal consumer, 2026-11-28 (its codec lane's requests R1 to R6), with the owner's
  rulings of 2026-11-29 on each.

## Context

The consumer measured the codec area of its C ABI image (API twin, `pico-api-coop-nostd`, tree `1a462b7ffa`) by line
table, each byte placed at the innermost source line that is not the language's own runtime: 70,825 B against
zenoh-pico 1.10.2's 36,707 B for the same protocol.

| origin (line table) | bytes |
|---|---|
| generated codecs (the consumer's generated tree) | 16,896 |
| SCE runtime (`sce_forge_runtime`) | 18,499 |
| consumer's hand code above the codecs | 32,322 |
| no source line | 3,108 |
| **total** | **70,825** |

What SCE prints and links, 35,395 B, is about zenoh-pico's whole codec area. The gap is the consumer's hand code, and
the consumer's record of why each piece is hand code is the same in every case: the generated codec does not offer the
form the consumer's sender or receiver needs.

- **Writers (15,235 B of hand code):** `lent_layout` 3,606, `lent_control` 3,454, `lent_request` 2,270,
  `lent_response` 2,097, `lent_push` 1,470, `tx_buf::encode` 923, `handshake_encode` 776, `frame_encode` 639. The
  largest symbols: the declaration writer (`LentDeclaration::write_wire`, 3,939 B with what it inlines), the reply
  writer (`ResponseWriter::write_layout` 2,483, `ReplyBody::write_wire` 3,013), the get writer
  (`RequestWriter::write_layout` 1,850), the push writer (`write_push` 1,156). The consumer replaced three of them
  with the generated whole-message writer over one parts type and measured the client grow by 3,386 B (its F2, F3, F5,
  reverted): one parts type holding every arm and every optional field as a run-time value makes the one monomorphic
  writer hold the code of every arm and every field, where the hand writer held what the build sends. What a sender
  that knows its arm needs is a writer of that arm (R6), and two shapes the parts form cannot hold today: a body that is
  a codec of its own inside a length (R1) and a bytes field that lies in several slices (R2).
- **Readers (about 17,000 B of hand code):** `ext_admit` 3,193, `inbound` 2,680, `ext_view` 2,515,
  `body_read` 2,388, `network_message` 1,521, `push_read` 987, `response_read` 882, `pull` 772,
  `request_read` 470, `ext_chain` 384 and the rest. A hook is shown each chain entry as bytes only, so a hook that
  judges an entry by its body decodes it a second time, and cannot keep the decoded entry (R4); and the site is a value
  compared per entry, so a hook that tells its chains apart compares names at run time (R5). The consumer reads its
  chains by hand rather than through the generated walk.
- **SCE's own runtime (18,499 B):** `codec.rs` 5,491 B in 39 bodies, `reader.rs` 5,247 in 54, `bounded.rs` 3,141
  in 54, `storage.rs` 1,388, `view.rs` 1,011, `algorithm.rs` 996 (the key-expression algorithms, not a codec),
  `membership.rs` 625. Spread over 39 to 54 bodies each, these are the runtime's short forms held in place where a
  body reads or writes (a ZInt of one or two bytes, a capacity test, a bound), which ADR 0140 holds in place on the hot
  path and calls out of line elsewhere. The vle is already one decode and one encode (ADR 0138): the out-of-line
  `SceCursor::read_vle_inner` (434 B) is the one decode, which `SceReader::read_vle_inner` (81 B) calls past its
  one- and two-byte reads, and `encode_vle` (341 B) is the one encode, which a sink's `write_vle_long` (92 B) calls
  past its one- and two-byte stores. Neither pair is a copy, and this record names no runtime change.

The consumer asked for six changes (its codec lane, section 3). The owner ruled on each on 2026-11-29: R1, R2, R4, R5
and R6 accepted; R3 refused as a build mode and kept as the generator's default rule. This record decides them.

## The textbook structure

A message with a variant is a product of its common fields and a sum of its arms: `Frame = Envelope × (Arm_1 + ... +
Arm_n)`. Its encoder is a fold over that type, and the fold of a sum is the sum of the folds of its constructors
(Meijer, Fokkinga and Paterson, FPCA 1991, cited by ADR 0058): the encoder of the value `(e, inj_i b)` is the encoder
of the constructor `i` applied to `e` and `b`. ASN.1 says the same of a CHOICE: its encoding is its alternative's,
under the alternative's tag (ITU-T X.690 §8.13). A sender that holds an `Arm_i` holds the argument of one constructor;
the encoder of that constructor is what it calls, and the encoders of the other constructors are not reached from it.
ADR 0058 gave the frame one interface, `{Codec}Source`, which presents the sum, so a sender with one arm in hand has to
build a value of the whole sum to write it. This record factors the interface along the type: the envelope's fields in
one, the arm in the other, and one entry per constructor.

The hook of ADR 0130 is a visitor of the walk (Gamma et al., *Design Patterns*, 1994): the walk decodes an entry and
the visitor is shown the decoded entry. ADR 0130 showed it the bytes and left the decode to it. A visitor shown less
than the walk holds decodes again. Typing the visitor by the element it visits (`ChainHook<'f, E>`) and naming the
site as a constant of the chain's type puts the dispatch where the type system resolves it.

## Decision

### 1. A codec with a variant presents its envelope and its arm in two interfaces (R6)

For each codec with a variant, the Rust printer prints:

- `{Codec}EnvelopeSource`: one accessor for each field `{Codec}Source` presents today other than the variant, with the
  same name and type;
- `{Codec}Source: {Codec}EnvelopeSource`, which keeps `body()` alone;
- `{Codec}EnvelopeParts<'a>`: the fields of `{Codec}Parts` other than `body`, of the same types, implementing
  `{Codec}EnvelopeSource`.

Every form that implements `{Codec}Source` (the builder, the owned value, the view, the parts, `&T`) implements both,
the accessors moved into the envelope's impl unchanged. A codec with no variant is unchanged. A consumer that implements
`{Codec}Source` for a type of its own moves the accessors other than `body` into an impl of `{Codec}EnvelopeSource`;
nothing else in its impl changes.

### 2. Each arm has an entry, which writes that arm and reaches no other

`{Codec}Wire` gains, for each arm of the codec's variant, three functions named by the arm's import alias `{arm}` (the
name `{Codec}VariantSource::{Arm}` is spelled from), and for the default arm three named `default`:

```rust
pub fn encode_{arm}<S: {Codec}EnvelopeSource + ?Sized, B: {ArmCodec}Source + ?Sized, K: SceSink>(
    src: &S, body: &B, w: &mut K{inputs}) -> {result}
#[doc(hidden)]
pub fn write_{arm}<S: {Codec}EnvelopeSource + ?Sized, B: {ArmCodec}Source + ?Sized, K: SceSink>(
    src: &S, body: &B, w: &mut K{inputs}) -> {result}
#[doc(hidden)]
pub fn count_{arm}<S: {Codec}EnvelopeSource + ?Sized, B: {ArmCodec}Source + ?Sized>(
    src: &S, body: &B{inputs}) -> {count}

pub fn encode_default<S: {Codec}EnvelopeSource + ?Sized, B: {DefaultCodec}Source + ?Sized, K: SceSink>(
    src: &S, tag: {Codec}UnknownTag, body: &B, w: &mut K{inputs}) -> {result}
```

with `write_default` and `count_default` likewise. `{result}` is `write_source`'s: `Result<(), K::Error>` for a total
encode, `Result<(), CodecError> where CodecError: From<K::Error>` for one that can refuse (ADR 0065 §4); `{count}` is
`count_source`'s (`usize`, or `Result<usize, CodecError>`); `{inputs}` are the flag inputs `write_source` takes. A
codec a parent may set flags of (`write_source_in`) has `write_{arm}_in` too, taking `over: &{Codec}Overrides` last,
and `write_{arm}` is it with none set. `encode_{arm}` is `write_{arm}` behind the guard `encode_source` has: where a
child can refuse, the frame is counted first (`count_{arm}`) and the sink is untouched by a refusal. `write_{arm}` is
what a parent's write calls, the guard made by the parent. An arm under a build feature (ADR 0072) has its entries under
the same `#[cfg]`.

What an entry prints is the codec's encode plan with the arm fixed. Every place the plan reads which arm the value
holds is a fact of the entry, printed as its value: the tag (`Derive::VariantTag`) is the arm's constant, or the
default arm's `tag`; an input the arm says (`Measured::ArmSays`) and a check of one (`CheckSite::Arm`) are the arm's
alone; the body is written by the arm's codec, `{ArmCodec}Wire::write_source(body, w, ...)`, with what the parent
hands it (`HandedFrom`) as `write_source` hands it. Where the plan answers a place for the head
(`EncodePlan::envelope`, ADR 0126), the entry is the call of `write_envelope` with the fields read off `src` and the
arm's write, so the head is the one copy every arm and `write_source` share. A codec that lowers its source to its
parts (`write_parts_in`) lowers the envelope and the arm's body into `{Codec}Parts` and calls `write_parts_in`, so its
wire stays one function. `write_source` and `encode_source` stay: a value that holds its arm as a run-time choice is
written by them.

An entry is generic, so an entry no one calls is not compiled, and one called is compiled for the types it is called
with. An image holds the arms it sends and no other, with no option, no feature and no list of arms stated by a consumer.

The body of an arm whose codec has a variant of its own is passed as that codec's source and written by its
`write_source`. A sender whose body holds one arm of that inner variant presents it as a type whose `body()` returns
that arm; `write_source` is compiled for that type and its match has one reachable arm. The entries are not printed
for paths of nested arms (section "Alternatives considered").

### 3. A function called from two places is out of line by the generator's rule (R3, refused as an option)

R3 asked for a build option printing every writer for one named sink type. Refused: a generic writer called with one
sink type is already compiled once for it, and a second sink type is a second instance the consumer chose. What R3
protects against, one writer body copied into every caller, is the generator's rule already: `write_envelope` and
`write_parts_in` are `#[inline(never)]` (ADR 0126, ADR 0136), and this record keeps the rule for the entries: an
entry is marked as `write_source` is (`write_attribute`), and the head it calls stays out of line.

### 4. A chain's entry is shown to its hook as the walk decoded it, with the frame's lifetime (R4)

`sce_forge_runtime::codec::ChainHook` becomes

```rust
pub trait ChainHook<'f, E> {
    fn entry(&mut self, site: ChainSite, entry: &E, bytes: &'f [u8]) -> Result<(), EntryRefused>;
}
impl<'f, E> ChainHook<'f, E> for () { /* admits every entry */ }
```

`walk_chain` shows the hook the entry `W::read_with` returned (`&W::Entry<'f>`) and the bytes it occupies
(`SceReader::since`, which already returns `&'f [u8]`), right after it is read, as before. A generated `read_with`,
`decode_with` or `Records` read that takes a hook `H` bounds it by `ChainHook<'f, E>` for each entry view type `E`
of a chain its read reaches, itself and every codec it embeds; the generator computes the set from the imports, each
entry type named once. `()` satisfies every bound, so a read without a hook is unchanged. A hook that keeps an entry
holds the decoded view, which borrows the frame for `'f`.

### 5. The chain's site is a constant of its rule (R5)

`ChainScanRule<E>` gains `const SITE: ChainSite`, which the generator writes for each chain's marker type, and
`walk_chain` reads the site from `C::SITE`; `ChainScan` keeps the inputs alone. `walk_chain` is instantiated per walk,
rule and hook, so in each instance the site a hook is shown is a constant, and a hook's comparison of it with another
site's constant is a comparison of two constants, which the instance folds.

### 6. An embedded body inside a length (R1): `sce:length-from`, under an arm chosen by the entry's identity

The length R1 asks for is a construct the grammar already holds, and this record adds none. `<sce:embed sce:length-from="<id>">`
names a sibling integer field declared before the embed (a vle, typically). The sibling is derived
(`codec_roles::Derivation::EncodedLengthOf`, ADR 0058 §1): the encode computes it as the length of the embedded body's
frame, counted by the body's own writer, writes it, then writes the body; the decode reads the body from a sub-window of
exactly that many bytes, so the body reads no byte past it. A value states the length
only where a gate leaves the body out, as with a `length-ref` field's length. Every backend reads and writes it, and
the corpus holds it in the shape R1 names: `codec_zenoh_source_info_ext` (a vle size, then a source-info body within
it), `codec_zenoh_timestamp_ext`, `codec_present_if_length_from` (the same, gated) and
`codec_zenoh_decl_ext_keyexpr`.

A consumer describes a ZBuf extension whose body is a codec of its own as that pair: the size field and the embed
bounded by it, the body's codec its fields (a query value's encoding, then its payload as the rest of the window). A
body that is a variant is written through the arm entry of decision 2 like any embedded body; the parent's length is the
count of what the body's writer writes.

Corrected 2026-11-30: the first form of this decision said R1 needs nothing new, and for the body R1 named that is
false. The consumer's query carries its value in a ZBuf extension (id 3), and the entry codec of the query's chain
dispatches on `header.enc` alone, so the value, the source info (id 1) and the attachment (id 5) reach one arm. A body
that reads an encoding before its payload would read a source info or an attachment as an encoding. The value's entry
must be told apart by its identity (`id | M | enc`, the header without Z), which is ADR 0100 §1.1, a tag that is a
carrier with named flags cleared (`<sce:variant tag="header" tag-except="header.Z">`, one arm per identity), with
§1.2, the identities no arm names read by their encoding through a caller-tag body dispatched on `header.enc` at the
`<sce:default>`. ADR 0100 is accepted and none of its steps is built. Until its L1 elements land, R1 is not met for the
query value, and the consumer writes the get with R2 (decision 7), the value as a run of slices.

Refused: a binding by the chain of the entry's own id into the entry, as a flag input that picks the arm. The id is a
range of the entry's own header; a chain that hands it back states the entry's dispatch a second time, outside the
entry, and every chain that reads the entry must bind it.

Refused: a second spelling, `sce:length-prefix="vle"` on the embed with no named field, as R1 suggested. It states the
same wire with a field the document does not name, and two spellings of one shape are two paths through the parser,
the plan and seven backends that must agree. The named field is also what a view reads the declared size from.

### 7. A bytes field presented as several slices (R2)

A source's accessor of a `bytes` field returns `Bounded<impl ByteRun, MAX, MIN>` in place of `Bytes<'_, MAX, MIN>`
(an opaque return type of a trait's method holds every lifetime in scope, so it borrows the source as `Bytes<'_>` did).
`sce_forge_runtime::codec::ByteRun` is the bytes of one field as a run of slices: its length (the sum, which is its
count of entries) and its slices in order. It is `Copy`, as a slice is, so an encode reads it as often as it reads a
slice. `&[u8]` implements it, so `Bytes` is still a source of it, and so does `Gathered`, the slices of a
`&[&[u8]]` held in order, so a consumer presents a field that lies in two places, a get's parameters and its `_anyke`
suffix, as the two slices. A `Bounded` counts what its list holds: a bare `&[&[u8]]` is a list of slices, counted by
the slice, and `Gathered` is the run that counts their bytes, so `Bounded<Gathered, MAX, MIN>::new` refuses a run of
more than `MAX` bytes however few slices hold it.

The encode writes a length from `len()` and the slices one after the other, one write each; the writer of a cold
codec's table (ADR 0155) reads a row's bytes the same way (`TableSource::byte_count`, `TableSource::write_bytes`). Two
runs are compared by their bytes, however each is cut. The parts, the builder, the owned value and the view keep
`Bytes`: they hold one slice, which is a run of one. A codec whose source is read into its parts, by its own write
(`write_parts_in`) or by a parent's (`{Codec}Parts::of`), presents a `bytes` field as the `Bytes` its parts hold:
a run of several slices could be held there only by copying it together.

## Acceptance

### Criteria (fixed before any measurement of this record)

Each step of section "Order of the changes" is accepted when, on the consumer's client image (`pico-client-coop-nostd`)
and API twin (`pico-api-coop-nostd`), with the consumer's half of that step landed on a pin of the step, the step
**dominates** the consumer's main, measured as ADR 0168 measures: one toolchain, one build, the same case.

1. **Size.** The bytes of every allocated section with contents (`SHF_ALLOC` and not `SHT_NOBITS`) of the stripped file
   are lower in total, and the static RAM (`.data` plus `.bss`) is not higher.
2. **Codec area.** The size ledger's codec area by line table is lower.
3. **Receive.** The callgrind of one received message (Push, Request, Response) is not higher.
4. **Send.** The callgrind of one put, one get and one reply written is not higher.
5. **Open.** The callgrind of the handshake is not higher.
6. **Stack.** The image's stack bound is not higher.

No axis may be worse, and criterion 1 must fall on at least one image. The Rust goldens, the conformance lane and the
codec clippy check passing is a precondition of the measurement, not a criterion. Fat-LTO size and callgrind figures are
deterministic; "not higher" has no tolerance.

A step whose SCE half lands before the consumer's half is measured on the consumer's main with only the pin moved: it
must leave every axis where it was or lower (a change the consumer does not call yet adds nothing an image links).

### Prediction (to test the model; it accepts nothing and rejects nothing)

The model: an image loses the hand code a step lets the consumer delete, and gains the generated code of what it calls,
one instance per arm called. The consumer's own predictions for its steps (codec lane section 4):

| step | consumer's half | codec area, twin | codec area, client |
|---|---|---|---|
| R4, R5 | RD4: Push, Response, Request read by the generated walk with the one hook | about the second walks and the hand readers it deletes | the same |
| R6 with R1 | F2: the reply written by its arm's entry | -800 to +600 | |
| R6 | F5: the push, the interest and the retraction by their arms' entries | -700 to -1,500 | -500 to -1,000 |
| R6 with R1, R2 | F6: the get by its arm's entry | -1,000 to -2,000 | |
| whole lane | F1 to F6 | -2,750 to -6,900 | -800 to -2,200 |

A step whose measurement leaves its band is followed by a correction of the model, recorded beside this table. It does
not change the verdict of the criteria.

## Consequences

- A consumer's own `impl {Codec}Source` of a codec with a variant splits in two (decision 1). The generated forms change
  with the generator.
- The Rust goldens of every codec with a variant show the envelope trait, the envelope parts and the arm entries; the
  bytes of `write_source` and `encode_source` do not change, and the conformance lane writes every arm of every codec
  both ways and compares the bytes (step 2's test).
- `ChainHook` is a trait of the entry type: a consumer's hook is written once per entry type its reads reach. A hook of
  one entry type can no longer be handed to a read that reaches another, which is the compile error it should be.
- R1 is the existing `sce:length-from` under an arm chosen by the entry's identity, ADR 0100 §1.1 and §1.2
  (decision 6); R2 and R6 are interfaces of the backends whose writers are instantiated per source type: Rust in this
  record, C++ in a landing of its own that reads the same plan facts.

## Alternatives considered

- **Entries for every path of nested arms** (`write_{arm}_{inner_arm}`, taking each level's envelope). The set grows as
  the product of the nested arms, and what it gives is what a body type with one arm already gives through the inner
  codec's `write_source` compiled for that type. Refused.
- **A consumer-stated set of arms** (an option or a feature listing what an image sends). The linker already keeps only
  the entries called; a list states what the call graph knows and can disagree with it. Refused by the owner's ruling.
- **An uninhabited placeholder for the arms not held**, so a value of the whole `{Codec}Source` can be built over one arm
  and `write_source` folds the match. It relies on the optimiser to fold a match the generator can print folded, and
  adds a type every source trait implements. Refused: the generator evaluates the arm and prints the result, as ADR 0168
  does for a machine's configuration.
- **The arm's body passed as a writer** (a closure or a `WriteInto` trait) in place of its source. The head may read the
  arm's facts (its tag, an input it says, its length); a writer hides them. Refused.
- **R3 as an option** (`--sink-type`). Decision 3.
- **The hook shown a decoded entry of one type for every chain** (`dyn Any` or one union of every entry type). A run-time
  dispatch where the types say it statically. Refused.
- **The site as a number per chain, generated per set of codecs**. Two sets generated apart could give one number to two
  chains; the codec's name and the field's id are unique, and a constant of them folds as a number would. Refused.

## Order of the changes

1. This record, Proposed.
2. R4 and R5: `ChainHook<'f, E>`, `ChainScanRule::SITE`, `walk_chain`, the generated read bounds and sites; runtime
   tests and the Rust goldens. The consumer's half (RD4) is written against this shape on its pin branch.
3. R6: decisions 1 and 2 in the Rust printer; a conformance test that writes every arm of every codec with a variant
   through its entry and through `write_source` and compares the bytes and the counts; the goldens.
4. R2: `ByteRun` and the bytes accessor; goldens and the conformance lane.
5. R1: no change of this record's own (decision 6). The consumer describes a ZBuf body with `sce:length-from` once the
   body's arm is chosen by the entry's identity, ADR 0100's L1 elements (§1.1, §1.2), which land in that record's order.
6. Each step measured by the consumer on the criteria; the verdict recorded here.
7. C++: decisions 1, 2 and 7 in the C++ printer, in a landing of its own.

## Amendment (2026-12-17): every printed writer reads its source where it lies, and no form is lowered to its parts

Requested by a downstream consumer, 2026-12-17: its senders build a codec's parts only to write them, in about nine
places (the writers of a request and a response, the layout of a push and of a declaration, a chain's entries held in
slots that an unused entry fills, the parts of a query and of a reply). It asks that the writer read the source of
decision 1 itself, one writer function for each type of source and out of line, each field read by its accessor where
the plan writes it, a chain's entries given by their identity with no empty slot and no placeholder entry, and the
count the same writer run into a sink that counts. Status: Proposed (2026-12-17), byte-invariant: no wire byte moves.

### What the interfaces already carry

- **Every element the plan writes.** ADR 0232 (D2 to D4) prints this writer for a codec that states
  `sce:source="in-place"`: `{Codec}Source` (`{Codec}EnvelopeSource` beside the arm) is the trait every form is
  written through, with one accessor for each element the value presents: a field's value, an optional field's
  `Option`, a gate's group, a list as a counted walk of its entries' sources, the arm's body as a source of the arm's
  codec. The elements the encoding determines (a length, a count, a presence flag, the tag) are no accessor; the writer
  computes them. `{Codec}Wire::write_printed` reads each accessor where the plan writes it, the head apart where ADR
  0126 splits it, and is placed by ADR 0219. The arm entries of decision 2 take a source of the envelope and a source of
  the arm's codec, of any type.
- **A chain by identity.** A chain placed by identity is `{Codec}{Chain}Source` there: one accessor for each identity
  the chain knows, giving the entry or none, the forwarded entries, and the walk the writer writes, so a sender hands
  the entries it has and no slot is filled. A chain that is a list of entries is a walk of the entries' sources, which
  holds what the sender walks and nothing else.
- **The count.** `size_of` and `count_{arm}` read the same source: for a printed codec they are the plan's size pass
  (ADR 0200), which sums the widths the plan writes and moves no byte, and for a codec read by its table `size_of` runs
  the table's write into `CountSink`. The writer takes any sink, so a sender that counts by its own runs the one writer
  into it. The conformance lane holds all three to the number of bytes written.

### What is missing

The writer is a statement of each codec. A codec that states nothing (`parts`, every document but the conformance
twins) is written as ADR 0058 and ADR 0180 D5 decided: `{Codec}Source` is parts-typed, a consumer's value reaches the
encode by `{Codec}Parts::of`, the form trait is sealed, and a codec a chain writes reads every form into its parts and
writes them by `write_parts_in` (ADR 0058, amendment of 2026-11-25). A consumer would state `in-place` on every codec,
and ADR 0232 D7 left the lowered path in place until a consumer's measurement decided it. That measurement is the
request: its build prints every codec (`ColdCodecs::Printed`) and writes each from its own types.

The one writer that cannot read a consumer's type is a table (ADR 0180): it reads a value by the layout of the codec's
own forms, which a consumer's type does not state.

### Decision

1. The Rust printer prints every codec whose writer it prints as ADR 0232 D2 to D4 print an in-place codec, whatever
   the codec states: one source trait, unsealed, a provided write that is the printed body, the parts, the owned value
   and the view among its implementations. `{Codec}Parts::of`, `{Codec}EnvelopeParts::of`, the form trait's `lowered`,
   `write_parts`, `write_parts_in` and `size_parts` are no longer printed for it, and no arm entry lowers its two
   sources: there is one writer and no path that lowers.
2. A codec its build reads by its table is unchanged: the table writes the layout of its own forms (ADR 0180 D5), and a
   consumer's value reaches it by `{Codec}Parts::of`, the table's input. A build without tables has no such codec.
3. `sce:source="in-place"` keeps the one meaning that still differs: no build reads the codec by its table, so its
   source is the one a consumer implements in every build. ADR 0232 D5 (it holds only codecs that state it) and D6
   (the other lanes refuse it by name) stand.
4. ADR 0232 D7 is answered: the lowered path is removed.
5. A text is presented as a byte string is: `Bounded<impl TextRun, MAX, MIN>`, the run of the texts it is gathered from
   (ADR 0180, amendment of 2026-12-17), which the writer writes one piece at a time and counts by the bytes of all of
   them. The parts hold the `FrameTextRun`, and a codec read by its table presents that.
6. An arm a build crosses (ADR 0072, amendment of 2026-12-15) is an alternative of `{Codec}VariantForm` under no
   feature, its tag and its bytes lent. A source presents the one a decode handed it, so a consumer that relays a
   message it does not serve writes it from its own type; the writer writes the bytes as they were read, `size_of`
   counts them and `tag_of` answers the tag the frame named. There is no arm entry for it, since a sender that knows
   its arm has a body.

### Consequences

- **The accessors of `{Codec}Source` follow the form the build gives the codec.** ADR 0140 holds the structs, the enums
  and the types of their fields to one spelling whichever codecs a build names hot. A source trait is not among them:
  a printed codec's takes any run of bytes, any walk of entries and any source of a body, and a table's takes the
  parts, whose layout the table reads. A build that names its hot codecs, or prints a cold codec where its printed form
  is the smaller (`ColdCodecs::Smaller`), decides it codec by codec, so a consumer that implements a source and builds
  with tables states `sce:source="in-place"` on that codec.
- **One writer for each type of source.** A program that writes one codec from its parts and from a type of its own
  holds two copies of the writer, which is what the request asks for and the size it accepts.
- **The public face changes for every printed codec.** The migration is in `docs/SCE_CODEC_CONSUMER_MIGRATION.md`.

### Order

1. This amendment, with the feasibility above.
2. The Rust printer: every printed codec read where it lies, the lowered path removed; the generator's tests restated.
3. The conformance lane: a consumer's own types written by the printed writer and the same values' parts written by
   the table, byte for byte; each count equal to the bytes written; a chain that writes the entries its source gives
   and no other.
4. The consumer's migration (`docs/SCE_CODEC_CONSUMER_MIGRATION.md`); the goldens follow the generator.
