# ADR 0202 — A peeked variant is read by its dispatch: the body of the arm its tag names is handed to a method of that arm

- Status: Accepted (2026-12-07), under the owner's standing rule: the most long-term correct, textbook structure,
  cost ignored, decided rather than asked.
- Amended: 2026-12-25 (D4: Rust reads a frame by its dispatch by an admission its caller names as a type,
  `dispatch_by`; at a downstream consumer's request; section "Amendment, 2026-12-25").
- Requested by: a downstream consumer, 2026-12-07 (its request SR16): the network message and the transport message
  as variant codecs whose read is the dispatch, so that its hand-written record pull and control read go.
- Related: ADR 0049 (a view is additive), ADR 0065 section 6 R3 (the tag a catch-all holds), ADR 0072 (a variant arm
  may name a build feature), ADR 0128 (a read is total and its refusal is the frame's verdict), ADR 0130 (a batch's
  records are pulled one at a time; a chain's entries are shown to a hook as they are read), ADR 0171 and ADR 0195
  (a view reads with `read_with`), ADR 0199 (an admission set reaches a read through its hook), ADR 0201 (a build
  feature on an arm and a known identity).

## Context

A codec that is one variant dispatching on a peeked byte, with no field of its own, is the shape of a Zenoh network
message and of a Zenoh transport message: the low bits of the first byte name the message, and that byte is the first
byte of the message's own body, which reads it again as its header. Every backend decodes such a codec into a value of
every arm, the arm's body inside it, and a consumer then matches on the arm.

A consumer that reads a message to act on it once wants neither the value of every arm nor the match. Its frames are
read on the path every message takes, on a target whose stack holds one message's view at a time, and the action
differs by arm. So it writes the dispatch by hand: peek the byte, read the body of the arm the byte names, hand it to
the code of that arm, and refuse or skip what no arm of its build reads. That hand code restates what the document
already says (which tag names which body, which arm a build leaves out, what is read for a tag no arm names) and goes
stale when the document changes.

ADR 0130's records read the same shape from a batch, a record at a time, and hand out a handle of the arm. They are a
pull of a sequence, Rust only: they end at a tag no arm names, a sequence needs an arm every build holds, and no record
reader is generated where every arm is under a feature. A single frame read to act on, on every backend, is another
read.

## Decision

**D1. Which codecs are read by their dispatch.** A codec whose variant dispatches on a peeked byte
(`<sce:peek-byte>`), which has no field of its own and takes no input, and whose every arm, the catch-all among
them, is the body of another codec read with no input and with a tag of its own. Such a frame is the body of one arm
and nothing else. A codec that holds anything beside the arm (a field, a flag it hands an arm, a tag its caller hands
it) is read by its decode alone: a value of that codec is the field and the arm together, which no method of one arm
is handed. One function of the generator decides it for every backend
(`sce-build/src/forge/generator/arm_dispatch.rs`, `reads_by_dispatch`), so a codec has a dispatch on every backend
that prints one or on none. The decode is unchanged beside it.

**D2. A visitor of one method per arm.** The dispatch is handed a visitor, whose method of an arm is `visit` and the
name the arm's body is imported as, spelled as the language spells a method (`visit_codec_zenoh_push` in Rust,
C++, C and Python; `VisitCodecZenohPush` in Go; `visitCodecZenohPush` in Kotlin and Swift), named by the same
function of the generator (`visit_method`). The catch-all's method is `other` (`Other` in Go), handed the tag no
arm names and the catch-all's body. No arm's method is named `other` or `unbuilt`, whatever the arm is named. What a
method answers is what the dispatch answers:

| Backend | The visitor | The dispatch |
|---|---|---|
| Rust | `trait {Codec}Visitor<'f, H = ()>` with `type Out` | `{Codec}View::dispatch(cursor, visitor)`, `dispatch_with(cursor, hook, visitor)` and `dispatch_by(admission, cursor, hook, visitor)`, `Result<V::Out, CodecError>` |
| C++ | a class with `Out` and the methods, a template parameter | `static Decoded<typename Visitor::Out> dispatch(SceCursor&, Visitor&)` |
| C11 | `{codec}_visitor_t`, a table of functions handed a context | `{codec}_dispatch(cursor, visitor, ctx)`, the status a function returns |
| Go | `{Codec}Visitor[R any]` | `Dispatch{Codec}[R any](cursor, visitor) (R, error)` |
| Kotlin | `interface {Codec}Visitor<R>` | `{Codec}.dispatch(cursor, visitor): Decoded<R>` |
| Python | `class {Codec}Visitor(Protocol)` | `{Codec}.dispatch(cursor, visitor)` |
| Swift | `protocol {Codec}Visitor` with `associatedtype Out` | `{Codec}.dispatch(&cursor, &visitor) throws(CodecError) -> V.Out` |

**D3. The read.** The dispatch peeks the first byte of the frame, which it does not consume, and reads the body of
the arm its tag names from where the frame starts, as the decode reads it, through the arm's own decode (its view, in
Rust). The cursor moves past the frame only where that body was read whole. A frame the body's read refuses is
answered with that refusal, the arm's method is not called, and the cursor stays where the frame starts, so a caller
handed `need-more-bytes` reads the frame again from the same place once more bytes have arrived (ADR 0128). An input
with no byte is `need-more-bytes`.

**D4. Rust reads views, and only the arm's.** The Rust dispatch is a method of the codec's view, generated where views
are (ADR 0049): each arm is read as its view through `SceCursor::read_frame`, so the stack under the call holds the
view of the arm the tag names and no other, where the codec's own view holds an enum as large as its largest arm.
`dispatch_with` reads each arm with the hook it is handed (ADR 0130, ADR 0171, ADR 0199), which is shown each chain
entry as it is read and whose refusal is the frame's verdict, and hands the method the hook too, so what the method
reads further is read under the same admission; `dispatch` is `dispatch_with` with `()`. Every other backend
hands the arm's decoded value, as its decode makes it.

**D5. An arm a build leaves out is handed to `unbuilt`.** An arm under a build feature (ADR 0072; the model's
`VariantArm::feature`, whichever attribute of the document states it, so ADR 0201's arm feature gates the dispatch
as it gates the decode) is a method of the visitor in the builds that hold it and no other: `#[cfg(feature)]` in
Rust, the arm's `SCE_FEATURE_` macro in C and C++, `#if !SCE_FEATURE_..._OFF` in Swift. In a build without it, a
frame of its tag is handed to the visitor's `unbuilt` with the frame's first byte, nothing of the frame read and the
cursor where the frame starts. `unbuilt` refuses the frame with `variant-arm-not-built`, as the decode refuses it
(the tag is one the document names, so the catch-all does not read it as its own), unless the visitor answers for it:
a consumer whose framing tells it the frame's length answers with a skip. It is a provided method in Rust and Swift,
a member a C table may leave `NULL` (then the dispatch refuses), and a method a C++ visitor writes where its build
leaves an arm out. A codec with no gated arm has no `unbuilt`. Go, Kotlin and Python keep every arm in every build
(ADR 0072), so their visitors have none.

**D6. A tag no arm names.** With a catch-all, `other` is handed the tag and the catch-all's body: the tag in the type
of the tags no arm names where the backend's value holds one (Rust `{Codec}UnknownTag`, Swift's, and Kotlin's where
the codec is printed from its plan; ADR 0065 section 6 R3), and the integer the decode stores elsewhere. A consumer
that refuses such a frame answers a refusal from `other`. Without a catch-all, `codec/variant-arm-unreachable`
proves every tag the bits can hold names an arm, and the fallthrough no frame reaches answers
`undeclared-enum-value`, as the decode does.

**D7. Nothing of the document changes.** No attribute, no diagnostic code, no schema is added: the dispatch is a read
of what the document already states. A codec that D1 admits gains the visitor and the dispatch on every backend, and
every committed tree of generated code that holds one is regenerated.

## Amendment, 2026-12-25: a dispatch names its admission as a type

ADR 0225 (D7, ninth amendment) lets a read of one frame name the admission of its chains as a type
(`SceCursor::read_frame_by`), so an image whose every read names the document's own set (`ByDocument`) links no
walker of a set named at run time. The Rust dispatch had no such form. `dispatch_with` reads its arms by the hook its
caller hands it, so a consumer that names `ByDocument` at every read it writes still linked that walker for every arm of
its dispatch.

- **`{Codec}View::dispatch_by(admission, cursor, hook, visitor)`** is `dispatch_with` by an admission: the chains of
  the arm are judged by the set the admission states, whatever set the cursor carries, and walked by the admission's
  walk. `dispatch_with` and `dispatch` do not change.
- **One body.** `dispatch_by` is one call of `dispatch_with`, so the arms are printed once. The other way round,
  `dispatch_with` as a call of `dispatch_by` by the admission its cursor holds, has no type to name. `BySet` holds a
  set, and an observer's cursor holds none. A read by an admission also walks by that admission and not by a walker
  the hook names (`ChainHook::walk`), which `dispatch_with` walks by.
- **The runtime's part** is `SceCursor::judged_by(admission, hook, read)`: the cursor carries the admission's set
  while `read` runs and its own set again after it, and `read` is handed the hook as a `JudgedBy` of the admission. It
  is to a read that takes the cursor what `read_frame_by` is to a read that takes a reader. An arm the build crosses
  (ADR 0072) and a tag the document refuses are read from the same cursor, so they need no case of their own.
- **The method is handed the `JudgedBy`, not the hook inside it.** D4 hands a method the hook so that what it reads
  further is read under the same admission. A method handed the caller's own hook would read further by the walker,
  which is the read this amendment takes out of the image. So the visitor of `dispatch_by` is a
  `{Codec}Visitor<'f, JudgedBy<'h, S, H>>`: one generic over its hook serves `dispatch_with` and `dispatch_by` alike,
  and one written for a single hook type is written for the `JudgedBy` of it, whose `hook()` is the hook.
- **Not measured here.** What an image saves by naming `ByDocument` at its dispatch is the consumer's to measure. The
  codec frame probe (`scripts/codec_frame_probe.sh`) reads no codec by its dispatch, so it holds nothing of this.
- **Tests.** `a_frame_dispatched_by_an_admission_is_visited_as_one_dispatched_with_the_hook`, of two files: the
  generator's (`a_set_prints_an_admission_its_chains_state_alike_once`) compiles a set and dispatches its frames both
  ways, by the document's set and by one that refuses an entry the document admits, and holds the type of the hook the
  method is handed; the conformance crate's (`forge_source_round_trip`) dispatches the network message.
  `the_rust_dispatch_by_an_admission_is_one_call_of_the_dispatch_with_a_hook` holds the generated text, and
  `a_cursor_judged_by_an_admission_reads_as_a_frame_read_by_it` the runtime's part.

## Consequences

- The goldens of `codec_variant_peek_basic` and `codec_zenoh_network_envelope` gain the dispatch on every backend,
  and so do the committed Swift machines of both. No byte of any decode or encode changes.
- The consumer states its network message and its transport message as peeked variants (each message's body reads
  the header byte the variant peeks) and deletes its record pull's per-kind lends and its control read's dispatch.
  Its acceptance is `network_message::record_walk_tests`, the control read tests of `inbound` and
  `codec_roundtrip`, unchanged, and a new test that reaches every arm by its id and refuses an id of no arm.
- A variant that reads its tag from a field of its own and hands the arm that field's flags (the fixture
  `codec_transport_envelope`) has no dispatch: its value is the field and the arm together.

## Alternatives considered

- **A dispatch over the codec's own view: read the enum of every arm, then match.** It holds the largest arm's view
  on the stack whatever arm the frame is, which is what the consumer writes its hand dispatch to avoid. Refused.
- **ADR 0130's records for a single frame.** A record reader ends at a tag no arm names and is not generated where
  every arm is gated, both right for a batch and wrong for one frame read to act on; and it is Rust only. Refused.
- **A closure per arm handed to the dispatch.** Every arm is one more parameter of the call, the order of the arms is
  the order of the parameters, and a build that leaves an arm out changes the call's arity. A visitor names each
  method, and a gated method is gated where it is declared. Refused.
- **One hook method for every arm, handed an enum of the arm.** That enum is the codec's view again. Refused.
- **A tag no arm names refused by the dispatch itself where a catch-all is declared.** The document says the
  catch-all reads such a frame; refusing it is the consumer's decision, which `other` makes. Refused.
- **A dispatch for a variant with fields of its own.** Each method would be handed the fields beside the arm, which
  is a value of the codec, and the shape the request names has none. Not taken here; a record of its own decides it if
  a consumer asks.
