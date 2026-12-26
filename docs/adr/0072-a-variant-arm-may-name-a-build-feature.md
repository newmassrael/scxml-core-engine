# ADR 0072 — A variant arm may name a build feature

- Status: Accepted (2026-10-30), on the owner's instruction to optimise the footprint structurally
  until no optimisation point is left, and a downstream consumer's request.
- Amends: ADR 0057 (feature worlds), the codec variant surface (SCE Protocol-Synthesis RFC §5.B).
- Evidence: the consumer's request codec. Zenoh 1.10.1 accepts only Query as a request body,
  while zenoh-pico accepts Put, Del and Query. In the zenoh-preset images the Put and Del decoders
  are reached only through the Request decode: about 1.1 KB.

## Context

A codec document's `<sce:variant>` names the bodies it dispatches to, one `<sce:arm>` each. A
consumer whose target never receives one of those bodies still compiles its decoder, its enum
variants and every match arm that names it. A whole document can already be left out of a build;
an arm could not.

## Decision

### 1. The surface

`<sce:arm feature="name">`, with the name in `[a-z][a-z0-9-]*`. The arm is compiled where the
feature is on. The default is on, so a build that names no feature keeps every arm. Refused:
- the attribute on `<sce:default>` (the XSD refuses it; without the `xsd` feature the parser
  does);
- on the arm with `default="true"`, or one an overlay makes the default, because the codec's
  `Default` value is built from it (`codec/variant-feature-on-required-arm`);
- a malformed name;
- a gated arm that is the only one holding a body lifetime, since a build without it would leave
  the lifetime unused.

### 2. A build without the feature refuses the arm's tag

The tag of an arm that is not built is refused by decode, with `CodecError::VariantArmNotBuilt`
(Rust), `SCE_FORGE_CODEC_VARIANT_ARM_NOT_BUILT` (C) or `std::nullopt` with
`CodecError::VariantArmNotBuilt` recorded on the cursor (C++, `SceCursor::last_refusal`). It does
not go to `<sce:default>`. "This build does not take that body" and "a tag the document does not
know" are different facts. In the consumer's document the catch-all is Query, so routing a Put
frame there would decode it as a Query without an error. A `<sce:flag value>` seeds `Default` and is not checked on decode, so the
catch-all's own decoder would not catch the mismatch either. The refusing arm also keeps the match
total, so a gated arm needs no catch-all.

### 3. The backends

- Rust: `#[cfg(feature = "name")]` on the arm's variant in every generated enum, its imports,
  its generic parameters and every match arm. A `#[cfg(not(..))]` arm refuses the tag.
- C: `#if SCE_FEATURE_<NAME>` around the arm's kind, union member and cases, with
  `#ifndef SCE_FEATURE_<NAME>` / `#define SCE_FEATURE_<NAME> 1`, so the arm is present unless
  the build defines the macro to 0. An `#else` case refuses the tag.
- C++ gates the arm as C does, with the same `SCE_FEATURE_<NAME>` macro, defined to 1 unless the
  build defined it. The arm's alternative is left out of the `std::variant` where the macro is 0,
  which moves the index of every alternative after it, so nothing names such a variant's
  alternatives by a fixed index:
  - the alternative list carries each separator inside its alternative's guard;
  - the default value is chosen by type (`std::in_place_type_t`), and decode and encode name the
    arm's body by type, under the macro; a variant's alternatives are distinct types, which the
    encode's `std::get_if` already needed;
  - an `#else` case refuses the tag (`cursor.refuse(CodecError::VariantArmNotBuilt)`);
  - a parent's carrier bits compare the embedded body's index with one counted per build, adding
    `(SCE_FEATURE_<NAME> ? 1 : 0)` for each gated alternative before it, and the term of a gated
    arm is under its macro;
  - a variant without a gated arm is written as it was before.
- Go, Kotlin and Python keep the arm in every build, which is the default meaning.
  - Go's build tags are per file, and Kotlin and Python have no compile-time switch.
  - Each template says so where it loops over the arms.
- A codec's `sce:encode-may-fail` is decided over every arm, gated or not (ADR 0065), because it is
  one statement that holds in every feature world (ADR 0057).

## Consequences

- The consumer declares `request-put-del` in its codecs crate, default on, and turns it off in
  the zenoh-preset images. A parent that embeds Request through `<sce:variant-dispatch>` is gated
  the same way.
- In a build that leaves out every other arm, a variant enum has one variant. The Rust template
  then allows `irrefutable_let_patterns` on the `if let` that decodes into it, only for a variant
  that has a gated arm.
- The AST and XSD gain an optional attribute, additively; both surfaces are pre-release.
- A variant with n distinct features writes its source accessor once per subset of them (2^n). The
  consumer's case has one.

## Amendment, 2026-11-16: Swift gates the arm as C does, by a condition that turns it off

Swift's codec refused an arm under a feature by name until it was its turn. Swift has a compile-time
switch over one case of an enum and one case of a `switch`, so it is not a backend that keeps the arm
in every build, as Go, Kotlin and Python are; it gates the arm, as C and C++ do.

- A Swift compilation condition is set or not and holds no value, so it cannot default to on as the
  C macro does. The arm is built unless the build sets `SCE_FEATURE_<NAME>_OFF`: the C macro's name
  followed by `_OFF` (`-D SCE_FEATURE_REQUEST_PUT_DEL_OFF`, or `.define(..)` in a package's
  `swiftSettings`). A build that names no condition keeps every arm, which is the default meaning.
- The arm's case of the variant's enum, its case of the decode's and the encode's `switch`, its case
  of a caller-tag variant's `tag`, and its case of a parent's derivation of a carrier's bits from the
  arm (`<sce:variant-dispatch>`) are each under `#if !SCE_FEATURE_<NAME>_OFF`.
- In a build that sets the condition, the decode's `#else` case refuses the arm's tag with
  `CodecError.variantArmNotBuilt`, as §2 has every other backend refuse it, and does not read the
  frame as another arm.
- A value made before a frame is read starts at the arm the document marks as its default, which is
  never under a feature; with no such arm, at the first arm every build holds, and else at the
  catch-all.
- Considered and refused: SwiftPM package traits (SE-0450), whose condition is set where the trait is
  enabled. The generated file is compiled into the consumer's own target, so a target that declares
  no trait would leave every gated arm out, which reverses the default; and a trait needs tools
  version 6.1, past the 6.0 the Swift packages declare.

## Amendment, 2026-12-15: a build without the feature may cross the arm

- Status: Accepted (2026-12-15), on the consumer's request and the owner's rule to choose the
  long-term, textbook structure whatever it costs.
- Evidence: the consumer reads requests in batches and forwards those it does not serve. A node
  built without Query still receives `[Request{Query}, Request{Put}]`. Section 2 refuses the
  Query frame; the record's end is then unknown, so the batch stops and the Put after it is lost
  (ADR 0128: the first refusal is the frame's verdict).

### A. The surface

`unbuilt="refuse|cross"` on `<sce:arm>` and on `<sce:default>` says what a build without the
arm's feature does with the arm's tag. `refuse` is the default and is section 2. `cross` reads
past the arm's body by its framing alone and hands over the tag and the body's bytes.

- `unbuilt` needs `feature` on the same element (`validation/attribute-rule-violated`), and its
  value is one of the two (`validation/invalid-attribute`).
- `<sce:default>` may now name a feature, with `unbuilt="cross"` only: a build without it
  crosses every tag no arm names. With no `unbuilt`, the catch-all still has no tag of its own to
  refuse, and the refusal of section 1 stands (`codec/variant-feature-on-required-arm`).
- The `default="true"` arm, or the one an overlay makes the default, may name a feature with
  `unbuilt="cross"` only; section D says what its `Default` is. With refusal it is still refused
  by section 1.
- No new diagnostic code (ADR 0199, D9). The rules that need the imported documents are the
  generator's (`generate/unsupported`, as section 1's lifetime rule is):
  - the crossed body is a frame of its own: the arm's codec takes no input from the parent (no
    flag input, no caller tag through `<sce:variant-dispatch>`), and the parent derives nothing
    from the arm but its tag (no input the arm says, no group flag, no dispatch bits), because a
    body held as bytes says none of them;
  - the body and every codec its crossing reaches are positional: a CBOR, content-line or grammar
    codec finds its end by its own grammar, which is the code the build leaves out.

### B. The crossing read

A lane-neutral crossing plan (`sce-build/src/forge/cross_plan.rs`) is printed from the same codec
model the full read is generated from, so there is no second grammar. It is a program of 64-bit
words, one routine for each codec the crossing reaches, and each runtime reads every program by
one interpreter (`sce_forge_runtime::cross` in Rust), which a lane that prints the crossing ports
word for word. The unit of the crossing document holds
its program as a constant, because the body's own unit is the one the build leaves out; every
crossed arm of the unit shares it, and a build links the interpreter once however many codecs it
crosses. A routine keeps a value in one of sixteen slots of its own where the end of the frame
depends on it and skips every other value by its size:

- kept: a carrier whose flag a gate, a tag or a chain's end reads; a tag field and a peeked byte;
  a length or a count; the field a chain identifies its entries by; an input a codec hands an
  embedded one;
- skipped: every other value, by its width, its ZInt or QUIC varint encoding, its length or the
  rest of its frame;
- not judged: bounds, fixed values, enum membership, UTF-8, admission sets, chain hooks, laws and
  depths. A reader that builds the arm judges them.

The crossing read refuses only what keeps it from finding the end: a frame shorter than what it
says (`NeedMoreBytes`), a ZInt past its width (`VleWidthOverflow`), a length no integer of the
target holds (`LengthOutOfRange`), a tag no arm of a variant inside the body names where it has
no catch-all (`UndeclaredEnumValue`), and a list or a chain whose entry takes no byte where the
frame decides its end (`TooManyElements`). Where the body's bytes are more than the value holds
(section C), the crossing is refused as `LengthOutOfRange` too.

The statement the tests hold it to: for every frame the full read accepts, the crossing read
accepts it and consumes the same bytes. The converse does not hold; content the full read refuses
is crossed.

The generator refuses a crossing (`generate/unsupported`, naming the body and why) whose body is
no frame of its own: one that takes inputs from the codec that holds it, reads a body whose tag
its caller gives with no `<sce:variant-dispatch>`, is not laid out by position, reads a number
of more than eight bytes, or keeps more than sixteen numbers in one routine.

### C. The crossed value

- On a lane that gates (Rust, C, C++, Swift), a variant that crosses an arm gains one alternative,
  `Crossed`, under no feature: every build has it, so the presence conditions stay monotone (ADR
  0057 §1) and code written against a crossing build compiles in Cargo's union of features. The
  decode makes it only where the arm's feature is off. The arm's own alternative stays under the
  feature, as in section 3, and so does a catch-all that names one.
- It holds the tag the frame named and the body's bytes as the frame holds them: the bytes the
  arm's body read consumes, the peeked byte included where the variant peeks.
- It is opaque. Only a decode and `Default` make one: Rust keeps its members private and answers
  them by accessors (`tag()`, `body()`, `bytes()`); C++ and Swift likewise; C says so on the
  type.
- The encode writes the bytes verbatim in the arm's place. The tag the parent derives from the arm
  is the one it holds, as the catch-all presents the tag it keeps, whether the parent embeds the
  body or holds it in an arm or in the default arm's pair (ADR 0100 §1.2). A crossed value adds no
  refusal, so `sce:encode-may-fail` and the totality of the encode are the statements they were
  (ADR 0065).
- Round trip: the bytes are written as they were read, so a crossing build decodes the frame to the
  same value, and a build with the feature decodes the same bytes to the arm.
- Equality is by tag and bytes.
- Storage: a view and `Lent` borrow the bytes from the frame. An owned profile copies them, at a
  capacity of the largest frame of a crossed body a build that reads the arm accepts (its largest
  received size, ADR 0077 §7); a body with no largest frame is held as a byte string of the codec
  with no bound is. A variant that crosses an
  arm therefore borrows in every build, which also removes section 1's lifetime question for a
  crossed arm.

### D. `Default`

A value made by default holds the arm `Default` chose before (the marked arm, else the first arm,
else the catch-all at tag 0). Where that arm is crossed and the build leaves it out, it is the
crossed alternative of the arm's tag holding F, the least frame of the body: every gate the
body's own flags hold closed, every length and count zero, every number zero but those the
document fixes, and the tag the arm's own where the variant peeks it from the body's first byte.
The generator computes F from the body's model (`cross_plan::least_frame`) and prints it as a
constant of the unit, so the crossing build links nothing of the body to make it. It is the frame
the crossing reads past, so `Default` round-trips in the crossing build; where the body's own
`Default` is its least value the full build writes the same bytes, which the conformance fixture
holds in each lane's two builds. A body whose least frame cannot hold the tag (no number of its first byte holds the peeked
bits) is refused by name.

### E. The lanes

- Rust: the `#[cfg(not(feature))]` arm of every decode reads the frame by
  `sce_forge_runtime::cross::read` and makes `Crossed(::sce_forge_runtime::cross::Crossed<T, B>)`,
  with T the tag's type and B `Bytes<'a, N>` lent from the frame in a view or a `Lent` value, and
  the profile's `Bounded<S::Bytes, N>` when owned, the profile holding the bytes at the storage
  tag `{Codec}CrossedArmField`; N is the capacity of section C. Every form of the value
  (`{Codec}VariantForm`, the parts, the view) has the alternative, and the record of a batch
  (ADR 0130) a `Crossed` record read past when it is handed out. A codec whose variant crosses
  an arm is printed, not read by a table (ADR 0180): the table has no row for a crossing. A
  dispatch (ADR 0202) gains `crossed(arm)`, which every visitor answers, since a crossed frame
  is a value of every build and not a refusal.
- C: the `#else` case of a crossed arm's tag, in the decode and in the dispatch, reads the frame
  by `sce_forge_cross_into` (`backends/c/forge-runtime/include/sce/c/forge/cross.h`) through
  the unit's `{codec}_cross_read`, which holds the program as a `static const uint64_t` array
  and is compiled only where some crossed arm's macro is 0, and makes the kind
  `{CODEC}_BODY_KIND_CROSSED`, under no guard, holding `{codec}_crossed_t`: the tag, the
  length and `bytes[{CODEC}_CROSSED_MAX]`, N of section C. C has no unbounded byte string, so a
  crossed body with no largest frame is refused by name unless the build bounds it
  (`codec_capacities`, ADR 0077 §7). The include of a codec only gated arms hold is inside their
  macros, and so is the catch-all's kind where it names a feature. The value's check refuses a
  crossed arm past N as `SCE_FORGE_CODEC_LENGTH_OUT_OF_RANGE` before the first byte, and the
  encode writes its bytes. A dispatch's visitor gains `crossed`, set in every build. Only a codec
  printed from its plan (ADR 0081 step 4) prints the crossing; one the template prints is refused
  by name.
- C++ and Swift leave a gated arm out (section 3) and do not print the crossing yet. Each
  refuses a codec that crosses an arm by name, as Swift refused a gated arm by name until its
  turn (amendment of 2026-11-16); see below.
- Go, Kotlin and Python read every arm in every build (section 3), so `unbuilt` changes nothing
  there.

Which lanes cross and which refuse, until when:

| Lane | A codec that crosses an arm | Until |
|---|---|---|
| Rust | printed: the crossing build reads past the arm, by printed routines or by the interpreter (section H) | landed (`forge_crossed_arm`, `forge_crossed_arm_by_table`, `a_crossing_is_printed_where_it_is_the_smaller`) |
| C | printed: the crossing build reads past the arm, by the interpreter; its printed lowering (section H) is owed | landed (`a_c_build_crosses_an_arm_it_leaves_out`; ctest `cross_runtime_c`, `crossed_arm_on_c`, `crossed_arm_off_c`) |
| C++ | refused by name | its round lands its runtime's interpreter, its printer and its harness |
| Swift | refused by name | the same, for Swift |
| Go, Kotlin, Python | printed: every arm read in every build | nothing to cross |

A lane that refuses answers `prints_crossed_arm` false (`sce-build/src/forge/generator.rs`), and
the generator refuses the codec with `generate/unsupported`: "codec '<name>': the arm of '<body>'
is crossed by a build without its feature (unbuilt="cross"), which has no <lane> lowering yet",
the first crossed arm named, the catch-all last. So no build of such a lane leaves the arm out and
refuses its frames one by one where the document said to cross them: the document is refused
before any code is written. `sce-build/tests/a_build_may_cross_an_arm_it_leaves_out.rs`
(`a_lane_that_prints_no_crossing_refuses_the_codec_by_name`) holds each refusing lane to it. A
lane's round turns its answer to true together with its printer, its runtime's interpreter of the
program (section B) and its harness: the batch of section A in both builds, a malformed crossed
body refused, a crossed body written back byte for byte, and the size statement of section G.

### F. Analyses and printers

Every reader of a codec's arms reads `crosses` from the model (`VariantArm::crosses`): the AST, the
pseudocode printer and its reader, the encode plan's arms, the totality and size analyses, and the
crossing plan. The formal and test-suite printers read a document's every arm, which is the build
with every feature on, so a crossed arm is printed as the arm it is there.

### G. The size

In a crossing build, the generated unit names nothing of the arm's codec outside the arm's
feature: the import, the alternatives, the reads, the bounds and the hooks are all under it, and
the program belongs to the unit. The conformance tests hold this by compiling the crossing build
with the crossed codec's own unit, and every unit only it imports, left out: the Rust crate does
not compile their modules (`backends/rust/forge-conformance/tests/forge_crossed_arm.rs`), and a
lane that prints the crossing holds its harness to the same. Code that is not compiled is not linked. The
main session measures `cargo bloat` or `nm --size-sort` on a binary that batch-reads requests,
in both builds.

### Considered and refused

- One crossed alternative per arm: the tag is then the alternative, and a consumer that forwards
  every crossed request matches each. One alternative with its tag forwards them all.
- Giving the arm's own alternative another payload in a crossing build: the type of the payload then
  depends on the features, which is not monotone.
- Reading the body by the full read in a skipping mode: that links the body's code, which is what
  the build leaves out.
- One crosser function printed per codec in each unit: a build that crosses several codecs links
  one copy each, and every lane prints its own; one program read by one interpreter per runtime
  is printed once, by the plan.
- A crossed `Default` with no body bytes, or one built by the body's encode at run time: the first
  is another frame than a full build writes, and the second links the body, as a second encoder
  printed into the crossing unit would.
- A `unbuilt` crossing on Go, Kotlin and Python: they compile every arm, so there is nothing to
  cross.

## Amendment, 2026-12-15 (second): the program is printed, or read by the interpreter, as the build chooses

- Status: Accepted (2026-12-15), on the consumer's measurement of the crossing above and its
  request to lower the program to printed code as well as to the interpreter's table, as
  docs/adr/0180 lowers a codec to printed code or to a table of its layout from one plan.
- What the measurement found: one crossed unit (a request whose query arm is crossed) on the
  consumer's no_std image held 7,006 bytes of the crossing, the interpreter (`cross::run`, 6,027
  bytes) and the program's words (792 bytes), against 3,000 bytes of the query's read left out.
  Crossing one arm cost more than the code it removed, so the table lowering alone defeats the
  purpose of section G for a build that crosses few arms.

### H. Two lowerings of one program

The plan of section B is unchanged: `cross_plan::program` prints the words, and nothing else
states how a frame is crossed. The words are now lowered two ways:

- **table**: the words are a constant of the unit and the runtime's one interpreter reads them
  (`cross::read`, as section B says);
- **printed**: `sce-build/src/forge/cross_print.rs` prints a function per routine
  (`cross_<codec>`), reading the words as `cross::run` reads them. It is the interpreter
  specialized to one program: every operand the interpreter reads off the words while it runs
  (an operation, a gate's slot and mask, an offset, a width, a shift, which routine a call names,
  a variant's values) is read by the printer instead and printed as a constant; what depends on
  the frame (the slots) is a local. Each instruction is printed as the call of the step the
  interpreter makes for it, the same function of `sce_forge_runtime::cross` (`take`, `pick`,
  `fixed`, `skip`, `list`, `chain`, `unnamed`, and the reader's `read_vle_u64`,
  `read_quic_varint_u64`, `take_rest` and `peek_u8`), so the two lowerings consume the same
  bytes and refuse alike by construction, not by two codes kept equal. A gate is a test of
  constant masks; a slot is a local only where a step reads what it keeps, a value no step reads
  is read past, and a gate on a slot no step sets is decided where it is printed. A routine whose
  entries a chain reads answers the slots the chain reads off them (its end flag, its identifier).

The decode, the view, the dispatch and the records of the unit read a crossed frame by
`cross::hold(reader, tag, cross_<codec>)` (`Records::hold_crossed` for a record) in place of
`cross::read(reader, &PROGRAM, at, tag)`: the arm's routine reads past the body, and `hold`
answers its bytes as `read` does, refused as `LengthOutOfRange` past the bound of section C.
`Crossed`, the least frame of section D and the accessors are the same in both lowerings, so a
consumer's code does not change with the lowering.

Which lowering a unit is printed in is the build's choice, `ForgeCompileOptions::cross_lowering`
(`generate --cross-lowering smaller|printed|table`), by default the smaller by the size model of
docs/adr/0203 (`cross_print::CrossingSize`):

- printed: a function per routine (`body`), and per instruction a read (`field_read`), a call
  with its loop (`held`) or the arms it dispatches to (`arm_dispatch` each), with the test of
  its gate (`gate`);
- table: eight bytes a word, and the interpreter, which an image that holds one crossing table
  links whole (`cross_print::INTERPRETER`, the 6,027 bytes the consumer measured);
- the call of the crossing at each site is one call in either lowering and is counted in neither.

The unit says both figures beside what it prints. The request of the conformance crate counts 360
bytes printed and 6,427 as a table, and is printed.

The invariants of section B hold of both lowerings: for every frame the full read accepts, each
consumes the same bytes, and each refuses only the refusals section B lists. The conformance
crate holds them to one text of cases (`backends/rust/forge-conformance/tests/crossed_arm/cases.rs`)
read over the request printed (`forge_crossed_arm`) and over the request as a table
(`forge_crossed_arm_by_table`), each in the build with the feature and in the build without it;
the runtime's `a_printed_routine_holds_what_the_interpreter_holds` holds a routine printed as
`cross_print` prints it to the interpreter's answer, frame by frame.

A lane that crosses an arm (C, C++, Swift) brings both lowerings: its runtime's interpreter, and
an emitter of `cross_print`'s decoded routines that calls its runtime's steps.

### Considered and refused (section H)

- A second structure the planner writes beside the words, with an encoder to words and a printer
  of code: the words are already the plan's one statement of the crossing, and a second structure
  would be a second grammar of it, which two printers would have to keep equal. The printer reads
  the words as the interpreter does.
- Printing each instruction's work inline rather than as the interpreter's step: the steps are
  where a refusal is decided (a length past the frame, a sum below zero, an entry that takes no
  byte), and two codes of each would be two places to keep equal. A step is a few instructions,
  inlined where the compiler finds it smaller.
- The table lowering only, as section B chose: the consumer's measurement above.
- The printed lowering only: a build that crosses many codecs links one function per routine of
  each unit, which a table read by one interpreter can undercut; the size model chooses, and the
  build may choose otherwise.

The refusal of section B's "one crosser function printed per codec in each unit" stands where its
reason does, a routine printed in each unit that reaches it: a routine that several units of a
set reach is to be printed once, in the set's module of shared bodies (docs/adr/0225, D6), named
by the digest of its text as the module's other items are. A unit compiled alone, as the
conformance crate compiles the request, prints its routines in its own text.
