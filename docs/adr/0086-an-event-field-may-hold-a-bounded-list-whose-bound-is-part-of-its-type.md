# ADR 0086 — An event's field may hold a bounded list of any type, and every composed type has a size the build knows

- Status: Accepted (2026-11-03). Written at the owner's order of that day as landing 1 of ADR 0085 (its open
  question 1, recommended there as an ADR of its own), under the rule of 2026-10-26 and 2026-10-27: the most
  long-term correct structure, textbook in its foundations, cost ignored. The first draft restricted what a list may
  hold and refused nesting. On review the owner replaced that with one orthogonal type system, a machine's event slot
  sized by the build and signed values in deterministic CBOR; on a second review, the same day, with every text and
  byte string bounded without exception and one notation for every bound, written in the type. The owner accepted
  the result the same day ("Owner's answers"). Amended after acceptance on 2026-11-04, at the owner's order: every
  place of a Rust machine holds its bound in its Rust type (section 7.4, answer G, landing step 4). Amended again
  on 2026-11-06, at the owner's order: a list states its lower count in its type, beside its bound, so "every
  bound, written in the type" covers the fewest elements too (section 15, answer H, landing step 9). Amended again
  on 2026-11-08, at the owner's order: who owns an event's data in a C11 machine and its runtime, the inputs of
  the slot section 8.1 did not list, and no buffer of an event's size on a stack (section 8.5, answer I). Amended
  again on 2026-11-28, under the owner's standing rule, at a downstream consumer's request: no collection is
  unbounded, and the deployment, never the document, chooses where each keeps its elements (section 16, landing step
  10). Section 16 accepted on 2026-11-29 under the owner's standing rule, with every amendment of the independent
  review (section 16.10, "Amended on acceptance"); its withdrawal of the unbounded `segmented` queue and its bound of
  the engine's inbox accepted under the owner's delegation of 2026-11-29. Amended again on 2026-12-03, under the
  owner's standing rule, at a downstream consumer's request: a `<content expr>` that names a record is the event's
  data whole, judged as one value against the event's schema, and crosses as the pairs every reader of a send
  reads (section 5, item 2). Amended again on 2026-12-06, under the owner's standing rule: deploy judges the schemas
  of an event two machines exchange by section 10 over the whole type grammar, each in the scope of its own document
  (section 10, the amendment after item 4). Amended again on 2026-12-08, under the owner's standing rule, at a
  downstream consumer's request: a C11 machine's slot holds an input in the builds that write its text, so a row
  of a link a machine is only driven with is no input of its slot (section 8, item 7). Amended again on 2026-12-22,
  under the owner's standing rule, at a downstream consumer's report: a build script that names no class builds for
  its target's, and no value a Rust machine holds whole in a frame passes the stack it runs on (section 16.11).
  Amended again on 2026-12-26, at a downstream consumer's request: a C++ machine holds a text, a byte string and a
  list in place, a deployment names what may grow, and a payload past the stack is refused as Rust's is (section
  16.12).
  Amended again on 2026-12-27: a composed value read through an index is taken whole by no statement, and the
  document is refused where it is read (section 6, item 1); and a `<send>` that leaves out a field every delivery
  carries is refused for a scalar as for a composed field, by one code of its own (section 5, item 2, and
  section 10, item 1).
- Date: 2026-11-03; amended 2026-11-04, 2026-11-06, 2026-11-08, 2026-11-28, 2026-12-03, 2026-12-06, 2026-12-08,
  2026-12-22, 2026-12-26 and 2026-12-27; section 16 accepted 2026-11-29
- Amended by: ADR 0108 D1 and D7 (2026-11-19): section 1's grammar gains `map<K, T>[B]` and `set<K>[B]`, whose
  key is a fixed-width integer, `bool`, an enum, a bounded text or byte string, or a record whose every field is
  a key (`validation/map-key-type`), whose bracket states no lower count, and which no event schema's field holds
  (`validation/map-in-wire-position`).
- Amended by: ADR 0166 D2 and D3 (2026-11-29, accepted, not yet built): section 1's grammar gains `$P`, a document's
  type parameter, and `[$N]`, a bound parameter; section 5.1's `fits` admits an instance only where the same generic
  at equal canonical arguments is expected.
- Amended by: ADR 0162 (2026-11-29): section 1's grammar gains `decimal(P, S)` in `T` and `K`; section 2.1 gains its
  rows of `J` and `C`; section 3.1 its JSON spelling, the canonical text as a string; section 7.1 its Rust rows; and
  section 9's signed form holds its CBOR decimal fraction.
- Amended by: ADR 0164 (2026-11-29), sections 1.1, 1.5, 2.1, 4 and 7: an alias that names a member of an inductive
  document takes one bracket, its node bound and an optional depth bound (`union:U[B, depth D]`); a type that contains
  itself within one such document is admitted with that bound, and through the imports of several stays refused; its
  sizes are computed by dynamic programming over the node count; a reader counts nodes and refuses the one past the
  bound (`tooManyNodes`); and every lane holds it in an arena.
- Amended by: ADR 0163 ("Amendment (2026-12-25)", A1, A2 and A6), built on Rust: section 1.1's grammar gains
  `json_object[B, depth D, members K]` in `T`, a JSON object of no schema held as its canonical text, whose three
  bounds are each written, a number or `name=N`; it is no key of a map, and stands as a field of an event schema, a
  variable, an `optional` of either and what a record that holds one may be. Section 2.1 gains its row: `J` is `B`,
  since the text is the value's own JSON, and `C` is `h(B) + B`, a text string of it. In section 5.1 a value fits a
  place whose three bounds are each at least its own. Section 6.1's refusal of `===` between two composed values
  does not hold of two of these, which are compared by their texts.
- Amended by: ADR 0192 D1 (2026-12-05, accepted, not yet built): section 1's bound, in a document with bound
  parameters, may be an expression of them (`+`, `*`, `/` by a positive natural), evaluated at each instance.
- Amended by: ADR 0223 D1 to D3 and D6 (2026-12-11): section 6.1's whole value is also taken into a record's field
  from a variable of a type that fits it and from a call of an imported algorithm, the call made before the field is
  written; section 7.3's compositions gain `list<string[N]>` in an algorithm's parameter, and in no other slot.
- Amended by: ADR 0163 (its amendment of 2027-01-01): on Rust, section 7.3's compositions gain a record that holds a
  `json_object` in an algorithm's parameter, of the record or of a list of it, which a statechart's call hands over.
- Amends:
  - ADR 0087 section 1.1: the JSON Schema of a list that states a lower count carries `minItems`, and its GBNF
    grammar leaves the shorter lists out (section 15.9, 15.10); section 2.3: a fourteenth refusal code, `tooFew`
    (section 15.11);
  - ADR 0042 section 2: its sentence "an event cannot carry a list" stops being true (section 12);
  - ADR 0077 section 7: a bound "absent where the protocol states none" stays a reading of a codec's frame, which
    describes a protocol SCE does not own; a value type of the language (an event schema's field, a variable, an
    algorithm's slot) states every bound, and one that does not is refused (section 1.4);
  - ADR 0085 section 5: a C11 machine's slot is sized by the build from the events it takes, and
    `SCE_MAX_DATA_LEN` is retired (section 8), in place of an assertion against that knob;
  - ADR 0085 section 6: the bound is written in the type (`list<record:Op>[shared_parts=64]`, section 1.2), not
    as `sce:capacity`; the Mesh carries the list inside the JSON text of
    `_event.data`, not as a CBOR array; a list a later revision added takes no `sce:default`; and a list enters the
    signed bytes as deterministic CBOR (section 9), not as "its length and then each element's fields";
  - ADR 0076: a `<foreach>` over a list whose bound is declared has its passes counted (section 6.3);
  - ADR 0055: `optional<T>` may stand inside a list and a list inside an optional;
  - SCE_FORGE.md section 4.12 (the list rule and the record rule) and docs/SCE_ACCEPTED_SUBSET.md section 2.15
    ("List variables"): a list's element is any bounded type, and a record may hold any bounded type, a list
    included; a payload's text is held to its bound when the payload is read, not only when it is assigned
    (section 4.4).
- Scope:
  - the forge model: one value type for every position, which replaces `FieldType`'s scalar-or-optional, the
    `ListElemType` and `OptionalElemType` element sets, and gives a codec entry a type of its own;
  - `sce-build`'s readers (`forge/parser.rs`), revision rules (`forge/schema_revision.rs`), statechart typing, send
    rules, internal-queue bound, and the generator's schema units, lifts, send lowerings and C11 slot sizing;
  - the payload readers and writers of the eight runtimes: Rust, Go, Kotlin, Python, C++, Swift, C11, and the
    Interpreter's `sce_static.js`;
  - the C11 runtime and templates that hold `_event.data` in `SCE_MAX_DATA_LEN` bytes;
  - a deterministic CBOR encoder of typed values, with vectors, in `sce-rust-trust` (used for signing from ADR 0085
    landing 5 on);
  - `schemas/sce-forge-ext.xsd`, `apis/forge-ast.v1.schema.json`, the replay-scenario and scenario-set
    vocabularies; SCE_FORGE.md section 4.12, docs/SCE_ACCEPTED_SUBSET.md, ARCHITECTURE.md ("JSON Object Key
    Order");
  - a new diagnostic code and fix (section 11) in `sce-build/src/forge/diagnostic.rs`, SCE_ERROR_CONTRACT.md and
    the acceptance-doc appendix; a `sce-codegen bound-spelling` printer;
  - every committed document that writes a bound as an attribute (rewritten into the type) and the five committed
    event schemas with an unbounded text (section 1.4).
- Related: ADR 0005 (bound and declare), ADR 0044 (the revisions of a schema), ADR 0047 (the number a variant
  declares), ADR 0050 (`sce:limit`), ADR 0055 (optional values), ADR 0065 (a codec is a total printer and a partial
  parser), ADR 0077 (a declared bound is part of a field's type), ADR 0085 (a change is one signed unit).

## Context

ADR 0085 sends a change of several operations as one event, `record_list.change`, whose `ops` is an ordered,
bounded list of records of a declared schema. An event schema cannot declare such a field today.

**What a field may be.** An event schema's field is typed by `FieldType`: a scalar or an optional scalar
(`sce-build/src/forge/model.rs:4821-4848`, "Neither has record or list members"). Its reader,
`read_schema_field_type` (`parser.rs:12120-12160`), refuses everything else, `list<…>` included. The same reader and
type serve the entries of a CBOR or content-line codec (`parser.rs:2023`, `2341`). A content-line codec has a list of
its own, spelled `sce:repeated="true"` with `sce:max-count` (`parser.rs:2471-2474`).

**Lists exist elsewhere, with a narrow element.** An algorithm's slot (`AlgorithmValueType::List`,
`model.rs:4605-4616`) and a `sce-static` variable (docs/SCE_ACCEPTED_SUBSET.md, "List variables") may be `list<T>`.
`T` is one of `ListElemType` (`model.rs:4929`): a fixed-width number or `bool` (`list_elem_admitted`,
`model.rs:4687-4702`), or a record. A string or bytes element is refused, "a bounded list of them has no size to
declare" (`parser.rs:12061`), and so are an enum, an optional and a list. Yet a record may hold a bounded string
(SCE_FORGE.md section 4.12), so `list<record:R>` with one text field holds what `list<string>` may not. What may
stand inside an optional is a third set (`OptionalElemType`, `model.rs:4770`). The three sets grew one
position at a time, and none follows from the others.

**Each backend holds a list in its own type**: Rust `Vec<R>`, Kotlin `List<R>`, C++ `std::vector<R>`, Go `[]R`
(`static_lowering.rs:3406`, `2493`, `7237`, `8434`), and C11 `{ size_t len; R data[N]; }` (`bounded_record_list`,
`static_lowering.rs:10810`).

**The wire already carries arrays.** `_event.data` is a JSON object (Rust `PayloadFields::decode`,
`backends/rust/runtime/src/event_payload.rs:76-100`). Its keys are ordered by UTF-8 bytes "at every depth", an
array keeps its order, and a `<param>` name that repeats collects its values into an array (ARCHITECTURE.md:826-835).
C11's reader can already step past a nested array (`sce_payload_skip_container`,
`backends/c/runtime/include/sce/event_payload.h:121`). A 64-bit integer travels as the text of its digits
(`event_payload.rs:204-240`).

**Nothing reads or writes one.** Every runtime's reader looks a field up by name in a flat object and reads one
scalar: Rust `PayloadFields`, Go `LiftPayload` (`backends/go/runtime/event_payload.go:43`), Kotlin
`EventPayload.decode` (`EventPayload.kt:241`), Python `_decode`/`_as` (`event_payload.py:148`, `189`), C++
`EventPayloadFields` (`sce/include/common/EventPayloadLift.h:56`), Swift `PayloadFields` (`EventPayload.swift:46`),
C11 `sce_payload_*`, and the Interpreter's `SceStatic.field` (`sce-build/src/forge/static_js/sce_static.js:215`). A
`<param>` value needs a wire slot, and a list has none (`forge/types.rs:688-700`; refused at
`static_lowering.rs:14234-14236`).

**Where a bound is held, and where it is not.** A schema's bounded text is not held to its bound when the payload
is lifted (`PayloadFields::text`, `event_payload.rs:303-308`), only when an assignment takes it into a variable.
Rust's `HeapList` treats `N` as advisory (`backends/rust/portable-bytes/src/lib.rs:53-71`). A schema's text or byte
string may declare no bound at all: of the 174 committed event-schema documents, five do
(`sce-build/tests/fixtures/event_schema/schema_job_completed_multi.scxml:16`, `job_id`;
`event_schema/schema_on_builtin_error.scxml:14`, `reason`; `host_processor/host_invoker_perm_request.scxml:15`,
`scope`; `no_std/schema_portable_probe.scxml:18`, `label`; `static_datamodel/schema_echo.scxml:17`, `tag`), and so
do inline documents in five tests of `sce-build/tests` (section 1.4).

**A bound has five spellings.** A schema's text writes `sce:max-size`, a variable's list or text `sce:capacity`, an
algorithm's local `capacity=` and its return `returns-max-size=`, each with `sce:limit` beside it; a content-line
list writes `sce:max-count`, and ADR 0085 section 6 proposed `sce:capacity` for an event field. Each is an
attribute of the declaration, so it can bound only the outermost type, and a type nested inside another has nowhere
to write its bound.

**C11 holds every delivery in one global slot.** `SCE_MAX_DATA_LEN` (256 by default,
`backends/c/runtime/include/sce/types.h:76`) sizes the data of every event record of every machine in a build, of
the scheduled sends, of the host processor's buffers and of the autoforward carrier (`types.h:369`;
`host_processor.h:157`, `629`, `641`, `893`; `tools/codegen/templates/c/state_machine.h.jinja2:375`, `468`,
`524-536`, `575-579`). A send that does not fit is refused (`sce_forge_wire_end`, `state_machine.c.jinja2:131-137`);
a copy into the slot cuts the text short (`types.h:183-194`, `330`). The standard host asks a build to raise the knob
by hand (`backends/c/host-features/include/sce/standard_host.h:18-20`). The number is a guess the build makes for
every machine at once, while the generator knows, for a bounded schema, the exact largest text.

**Around the payload.** The Mesh carries `_event.data` as its JSON text (`PayloadCodec::Json`); CBOR and typed
payloads are refused when they arrive (`backends/rust/mesh/src/router.rs:670-685`). A saved state keeps a waiting
send's data as text (`schemas/sce-saved-state.v2.schema.json:181`, `240`). The trust layer signs typed values, not
the JSON text, in a scheme of its own: each value as decimal or UTF-8 text with its length in front, in an order a
hand-written table gives (`backends/rust/trust/src/message.rs:4-23`, `48-53`, `355-421`). The replay vocabulary
types a variable's list of records (`Holds::List`, `sce-build/src/scenario_replay.rs:722-790`) and every payload
field as a present scalar (`Holds::of_schema`, `scenario_replay.rs:772`). The scenario set refuses "a list as a
payload value" (`sce-build/src/scenario_set.rs:1266`). The internal-queue bound marks a `<foreach>` whose body
raises as not proven (`sce-build/src/internal_queue_bound.rs:479-492`).

**Why ADR 0042 said no.** Section 2 reads "a parent statechart cannot [read `values`], and an event cannot carry a
list", so the list tells its parent one value per event. That is a limit of the language, not of the protocol.

## The textbook structure

**Orthogonality.** A language is orthogonal when a small set of type constructors combines in every way, each
combination meaning what its parts mean (van Wijngaarden et al., *Revised Report on the Algorithmic Language
Algol 68*, 1975; the report's design states orthogonality as its principle). Restricting a constructor's argument
to some types is a non-orthogonality a programmer has to learn case by case, and it is how `list<record:R>` came to
hold a text that `list<string>` may not.

**A bound composes.** ASN.1 is the precedent for a bounded, composable interface type: `SEQUENCE (SIZE (0..N)) OF
T` for any `T`, `UTF8String (SIZE (0..N))`, `OCTET STRING (SIZE (0..N))`, a `SEQUENCE` of any of them, and so on
to any depth (ITU-T X.680, its SEQUENCE OF, string and size-constraint clauses). Its packed encoding uses the
constraints to choose the size of every length it encodes (ITU-T X.691). XDR does the same with `T x<N>` and
`string s<N>` (RFC 4506 sections 4.10-4.13), and
CDDL with occurrences (RFC 8610 section 3.2). A bounded list of `T` is the refinement `{ xs : [T] | len xs <= N }`
(Rondon, Kawaguchi and Jhala, "Liquid Types", PLDI 2008), which ADR 0077 applies to a byte string.

**A finite type has a finite size.** If every leaf type has a largest encoding and every constructor's largest
encoding is a function of its parts' largest encodings, the largest encoding of any type is computed by structural
recursion over the type. The recursion ends because a type is a finite tree: a type that contains itself has no
largest value and is refused.

**Parse, don't validate.** A decoder accepts exactly the values of its type and refuses the rest before it stores
or allocates anything (King, "Parse, don't validate", 2019; ADR 0077 section 2).

**Order.** A JSON array is "an ordered sequence" (RFC 8259 section 5); a CBOR array keeps its order too (RFC 8949
section 3.1). `[a, b]` and `[b, a]` are two values in every encoding.

**Sign one encoding of the abstract value.** A distinguished encoding writes each abstract value as exactly one
string of bytes (ITU-T X.690, DER). CBOR's core deterministic encoding (RFC 8949 section 4.2.1) is that for CBOR:
preferred serialization (the shortest head of every integer and length, the shortest float that keeps the value),
definite lengths, and map keys sorted by the bytes of their encodings. A signer that writes deterministic CBOR needs
no scheme of its own, and any CBOR library on any platform can check it.

**Adding a repeated field is compatible when absent means empty** (proto3's repeated fields; Avro's reader-side
defaults). A list a later revision adds reads as empty from an earlier delivery.

## Decision

**The language has one value type, and every constructor takes every type: `list<T>` and `optional<T>` over any
type, and a record over fields of any type. Every text, byte string and list states its bound, without exception,
in the type itself and at every depth, so every type has a largest encoding the build computes. An event schema's
field may be any such type. Every reader refuses a value outside its type before it stores it, naming the path to
the place; no sender can write one. A C11 machine's event slot is always computed by the build from the events it
can receive, and `SCE_MAX_DATA_LEN` is retired. A signed value is encoded as deterministic CBOR; this landing adds
the encoder, and ADR 0085's domain bump starts signing with it.**

### 1. One type grammar

1. **The types.** One grammar, read by one reader, for every position that declares a value: an event schema's
   field, a `sce-static` variable, an algorithm's parameter, return and local.

   ```
   T ::= uint8 | uint16 | uint32 | uint64 | int8 | int16 | int32 | int64 | float32 | float64 | bool
       | enum:<alias>
       | string[B] | bytes[B]
       | optional<T>
       | record:<alias>
       | list<T>[B] | list<T>[M..B]
   B ::= <positive integer> | <limit name>=<positive integer>
   M ::= <whole number of zero or more, at most the number of B>
   ```

   The lower count `M..` of a list was added by the amendment of 2026-11-06 (section 15); `list<T>[B]` is
   `list<T>[0..B]`.

   A record is the struct an imported event schema declares, whatever its fields are. A schema that holds a list, an
   optional, a byte string or another record is a record type like any other.
2. **One notation for every bound: in the type, at every depth.** A bound is written in brackets after the type it
   bounds, the outermost included: `sce:type="list&lt;list&lt;string[8]&gt;[4]&gt;[3]"` is at most 3 lists of at
   most 4 texts of at most 8 bytes, and `sce:type="string[merge_text=96]"` is a text of at most 96 bytes whose bound
   a build moves with `--limit merge_text=N` (ADR 0050). The same spelling serves an event schema's field, a
   variable and an algorithm's slot: `<sce:var type="list&lt;int64&gt;[16]"/>`, `<sce:return
   type="bytes[64]"/>`. A type is then a value that carries everything a reader needs, the way ASN.1's `SEQUENCE
   (SIZE (0..N)) OF T` and XDR's `T x<N>` carry their bounds, and a bound cannot be written where nothing reads it.
3. **The attributes are legacy synonyms of the outermost bound.** `sce:max-size` (a text or byte string),
   `sce:max-count` (a list), `sce:capacity` (a variable's list, text or byte string), and an algorithm's
   `capacity=` (a local) and `returns-max-size=` (a return), each with `sce:limit` beside it, are read in this landing
   as the bracket on the outermost type they bound, with a diagnostic that says so and carries the rewrite
   (`validation/bound-attribute-superseded`, section 11). They are refused in the next revision of the authoring
   grammar (SCE_WIRE_CONTRACTS.md, the "Authoring grammar" row). Both forms on one declaration (a bracket on the
   outermost type and an attribute that bounds it) are refused as `validation/incompatible-attributes`, even when the
   two numbers agree: one bound, one spelling. The attributes that are not bounds of a value type are untouched: a
   binary codec field's `sce:max-size` and a `<sce:repeat max-count>` describe a foreign frame's layout (ADR 0077),
   a content-line entry's `sce:max-count` beside `sce:repeated` belongs to a codec, and `sce:capacity` on
   `<scxml>` is the depth of the event queue.
4. **Every text and byte string is bounded, without exception.** A `string` or `bytes` without a bound is refused
   wherever it stands, an event schema's top-level field included (`validation/attribute-rule-violated` on the
   `sce:type`, naming the place in the type that lacks it). A type is a set of values with a largest member, or it
   is not a type of this language. ADR 0077 section 7 is amended to say so: a bound "absent where the protocol states
   none" remains a reading of a codec's frame, which describes a protocol SCE does not own (a peer's Zenoh frame
   keeps no bound the peer does not state), and not of a value type, whose protocol SCE writes.

   **Migration of the committed schemas.** Each unbounded field gets a bound at least the longest value any test or
   scenario of the tree sends it, so no test value changes. The values seen while writing this are at most 21 bytes
   (`TRANSPORT_UNAVAILABLE`); the landing measures each field's longest value before it sets the bound, and raises
   the number below where one is longer:

   | Document | Field | Bound |
   |---|---|---|
   | `sce-build/tests/fixtures/event_schema/schema_job_completed_multi.scxml:16` | `job_id` | `string[64]` |
   | `sce-build/tests/fixtures/event_schema/schema_on_builtin_error.scxml:14` | `reason` | `string[64]` |
   | `sce-build/tests/fixtures/host_processor/host_invoker_perm_request.scxml:15` | `scope` | `string[64]` |
   | `sce-build/tests/fixtures/no_std/schema_portable_probe.scxml:18` | `label` | `string[32]` |
   | `sce-build/tests/fixtures/static_datamodel/schema_echo.scxml:17` | `tag` | `string[32]` |

   `schema_on_builtin_error` exists to be refused for its event name; it gains the bound so that the refusal it pins
   is still the first one met. `schema_portable_probe` pins the `no_std` text's storage; the test that reads it moves
   from the profile's default capacity to the declared bound. The inline documents of five tests
   (`a_host_run_result_may_hold_a_field_that_may_be_absent.rs`, `a_static_datamodel_holds_every_variable_to_a_type.rs`,
   `a_typed_host_invoke_is_held_to_its_schemas.rs`, `an_algorithm_rule_is_refused_at_the_attribute_that_breaks_it.rs`,
   `event_schema_bytes_guard.rs`) gain a bound the same way, except where a test's subject is the unbounded field
   itself: that test now asserts the refusal of item 4. The generated trees that hold `schema_echo` (Rust, Go, Kotlin
   and Swift `static_datamodel`) are regenerated. An application's own schemas move the same way, told by the
   refusal which field to bound.
5. **What stays refused, and why each is principle rather than convenience.**
   - `optional<optional<T>>`: JSON's `null` and CBOR's `null` are one value, so two absences cannot be told apart on
     any wire (ADR 0055's rule, kept).
   - A type that contains itself, directly or through records: it has no largest value (section 2.1). Refused at
     import resolution as `validation/cross-kind-circular-dependency`.
   Nothing else is refused by its shape.
6. **The model.** One enum, `ValueType`, with a constructor per line of the grammar; a bound is a field of the
   constructor it bounds (`List { elem: Box<ValueType>, max: Bound }`, `Text { max: Bound }`), so the bound is part
   of the type in the code, `schema_revision::divergence` compares it, and the AST export carries it. `FieldType`,
   `AlgorithmValueType`, `ListElemType` and `OptionalElemType` are replaced by it; a position that does not yet lower
   a composition says so where it lowers it (section 7.3), never in the grammar.
7. **A codec entry keeps a type of its own.** A CBOR or content-line codec describes a foreign protocol's frame, not
   a value of the language; its entries move from `FieldType` to `EntryType` (a scalar or an optional scalar), and
   its list stays `sce:repeated`. Amended by ADR 0101 section 1: this holds for a content-line codec alone; a CBOR
   codec's entry is a value of the language, typed by `ValueType` at any depth.
8. **An event schema may import an event schema** (`<sce:import kind="event-schema">`) to name a record anywhere in
   a field's type.

   **Amended 2026-12-03, under the owner's standing rule, at a downstream consumer's request: a type is resolved in
   the scope of the document that declares it.** An alias is local to the document that writes it, and the record a
   schema's `record:Terms` names is the document the schema's own import resolves to, at any depth. A statechart that
   imports the schema holds a value of that record whatever it imports itself, as a module sees the types of a type
   it imports through that type's own module: it reads the record's fields, carries it whole and relays it
   (`<content expr="_event.data"/>`, section 5.2) with no import of the record's document. Where the statechart
   imports that document too, the record is held under the statechart's alias, found by the record's identity; where
   it does not, under a name made from the record document's own name, as an enum a schema's field holds is (ADR
   0054), never the spelling of one of the statechart's aliases and never one its text can write
   (`SCXMLModel::schema_records`, named once where the document is parsed, `name_schema_records`). An enum field of
   such a record is named the same way, from the record's own import. Every lane and the Interpreter read the records
   a statechart holds through one table (`composed_lowering::StatechartRecords`), so the rule is kept once. A place
   reached through a record or a schema is typed as that document declares it, and an enum it names is held under
   the name the machine holds that enum by (`composed_lowering::held_place`), so a list of an enum a schema's field
   holds is written by a send as the field's own reader reads it, whatever alias the statechart imports it under. A
   statechart imports a document only for a name its own text writes: a `record:<alias>` or an `enum:<alias>` its
   variables, expressions or params name is refused without its import as before (section 7.3), whatever schema it
   imports holds that type. Held by `sce-build/tests/a_record_a_schema_imports_is_held_through_that_schema.rs` and by
   `scenarios/static_composed_relay.json` on every lane.

### 2. The size calculus

1. **Three sizes, one recursion.** For every type the generator computes, by structural recursion, the largest
   JSON text `J(T)` of a value, the largest deterministic CBOR encoding `C(T)`, and, for C11, the storage the static
   layout takes (section 7.2). A type that contains itself is refused before the recursion runs, and every other type
   is a finite tree, so the recursion ends. `h(n)` is the length of a CBOR head for the argument `n`: 1 below 24, 2
   below 2^8, 3 below 2^16, 5 below 2^32, 9 otherwise.

   | Type | `J(T)`, bytes of JSON | `C(T)`, bytes of deterministic CBOR |
   |---|---|---|
   | `uint8`, `uint16`, `uint32` | 3, 5, 10 | 2, 3, 5 |
   | `int8`, `int16`, `int32` | 4, 6, 11 | 2, 3, 5 |
   | `uint64`, `int64` | 22 (the quoted digits; `-9223372036854775808` is 20) | 9 |
   | `float32`, `float64` | 25, 25 (a single crosses as the double it widens to; ECMAScript's spelling, ARCHITECTURE.md "JSON Number Text", is longest as `-0.00000` and seventeen digits, in the band from 1e-6 to 1e-5) | 5, 9 |
   | `bool` | 5 | 1 |
   | `enum:E` | 2 + the longest escaped name of `E` | a closed `E`: the greatest h over its declared numbers, h(n) for n of zero or more and h(-1 - n) below zero (section 9.2); an open `E` (`sce:strict-variants="false"`): `C` of its underlying type |
   | `string[B]` | 2 + 6B (every byte at its worst escape, `\u00XX`) | h(B) + B |
   | `bytes[B]` | 2 + 6B (the Latin-1 text the wire spells) | h(B) + B |
   | `optional<T>` | max(4, `J(T)`) | max(1, `C(T)`) |
   | `record:R` with fields f1..fn | 2 + Σ (`J(quoted id)` + 1 + `J(Tf)`) + (n - 1) | h(n) + Σ (`C(id)` + `C(Tf)`) |
   | `list<T>[B]` | 2 + B·`J(T)` + (B - 1) | h(B) + B·`C(T)` |

2. **A schema unit names its sizes.** A unit already declares its event, its revision and each text's bound
   (docs/SCE_ACCEPTED_SUBSET.md, "The unit names its event and its revision"). It now also declares each outer
   bound (`<FIELD>_MAX_COUNT`, `<FIELD>_MAX_SIZE`) and `DATA_MAX_LEN`, `J` of the payload as a record of its fields.
   One function of the generator computes each size, and every reader of a size calls it.
3. **The sizes are tight.** For each composition the conformance fixtures declare, a maximal value (every list full,
   every text at its bound of control characters, every number at its longest spelling) is written by each runtime's
   writer, and its length is exactly `J` (`C` for the CBOR encoder). A size that is only an upper bound would waste a
   slot and hide a writer that spells a value longer than the rule.

### 3. The wire form

1. **JSON, as today.** A value is spelled by its type, at every depth: a 64-bit integer as the text of its digits,
   another number as a JSON number, a truth value as `true` or `false`, an enum as its variant's declared name, a text
   as a JSON string, a byte string as the Latin-1 text of its bytes, an absent optional as `null`, a record as an
   object with its keys ascending by UTF-8 bytes (ARCHITECTURE.md, "at every depth"), a list as an array in its
   order. The empty list is `[]`, and a writer of the revision that declares a field always writes its key.
2. **The Mesh carries it unchanged**, inside the JSON text under `PayloadCodec::Json` (`router.rs:670-685`). The
   envelope does not change; ADR 0085 section 6's "CBOR array" is corrected. A saved state keeps a waiting send's
   data as text, unchanged.
3. **Signing is not the wire.** The JSON text is what travels and what a host may rewrite; the signed bytes are the
   deterministic CBOR of the typed value (section 9). The two orders of a record's keys differ on purpose: JSON orders
   by the key's bytes (ARCHITECTURE.md), deterministic CBOR by the bytes of the encoded key, which puts a shorter key
   first. Each follows its own standard.

### 4. Validation where a delivery is read

1. **Every lift refuses before it stores**, at every depth, a value outside its type:
   - a list that is not an array, or longer than its bound: elements are counted and the walk stops at the first one
     past the bound, before decoding it (ADR 0077 section 2);
   - a text or byte string past its bound; a number outside its width, or not in its spelling; an enum name its enum
     does not declare (in a closed enum); a record that is not an object or lacks a field of its schema (one an
     element schema's later revision added is read from that schema's defaults, section 10); `null` where the type is
     not optional.

   A key a record's schema does not declare is stepped over, as one in the payload is (`event_payload.rs:63-65`).
2. **The delivery is refused whole**, the transition does not run and `error.execution` is raised once, as for any
   payload that does not fit (`scenarios/static_whole_payload.json`). The reason names the path through every depth
   as a JSON Pointer (RFC 6901): `'items' holds 4 elements, past the 3 its schema declares`,
   `'items/2/tags/0' is 9 bytes, past the 8 its type declares`, `'items/1/due' is null, and its type is not
   optional`.
3. **One reader shape per runtime.** Each runtime's scalar readers become readers of one value at one path, and
   three combinators walk a list, an optional and a record, each calling the reader of its part. The generator writes
   each field's reader by walking its type, one call per constructor, so a composition of any depth is read by the
   same few functions: Rust `PayloadFields`, Go `LiftPayload`, Kotlin `EventPayload.Fields`, Python `_decode`/`_as`,
   C++ `EventPayloadFields`, Swift `PayloadFields`, C11 `sce_payload_*` (a cursor over an array and a
   `sce_payload_fields_t` over an object, header-only, no allocation, one static sentence per refusal as the header
   requires; the path is composed by the caller from generation-time literals and the indices), and the
   Interpreter's `SceStatic.field`, which takes a recursive type descriptor (`{list: T, max: B}`,
   `{optional: T}`, `{record: {...}}`, `{string: B}`).
4. **A top-level text is held at the lift too.** Every bounded text and byte string is held to its bound wherever
   it stands, the top level included, so one payload follows one rule (ADR 0077 section 2). SCE_FORGE.md section
   4.12's "judged against its bound only by the assignment" is amended.

   **Amended 2026-11-09: the rule holds on every lane.** The walk over a composed type held every bound, but the
   lift of a schema of entries (each field a scalar, a text, a byte string or an optional of one) held a text to no
   bound on any lane, and a byte string to none but on Rust and C11, whose buffer is the bound. Each lane's lift now
   reads a text and a byte string at the top level by the reader that reads one inside a composition, with the bound
   its type declares (`lift_text_bound` and `lift_bytes_bound` in `sce-build/src/forge/generator.rs`), and a present
   value of an optional text or byte string the same way:

   | Lane | A text of `string[B]` | A byte string of `bytes[B]` |
   |---|---|---|
   | Rust | `PayloadFields::text(name, B)`, held by `PayloadValue::text_within`, which `text::<N>` calls | `PayloadFields::bytes::<B>`, the capacity of `SceBytes<B>` |
   | Go | `PayloadTextWithin(fields, name, B)`, held by `PayloadValue.Text` | `PayloadBytes(fields, name, B)`, held by `PayloadValue.Bytes` |
   | Kotlin | `Fields.string(name, B)`, held by `Value.string` | `Fields.bytes(name, B)`, held by `Value.bytes` |
   | Python | `Text(B)` in the lift's field, read by `read_value` | `Bytes(B)`, read by `read_value` |
   | C++ | `EventPayloadFields::value`, then `EventPayloadValue::readText(B, …)` | `EventPayloadValue::readBytes(B, …)` |
   | C11 | `sce_payload_field`, then `sce_payload_value_text(…, B)` into a buffer of `B + 1` bytes | `sce_payload_value_bytes(…, B, …)` |
   | Swift | `PayloadFields.text(_:bound:)`, held by `PayloadValue.text(bound:)` | `PayloadFields.bytes(_:capacity:)` |
   | Interpreter | `SceStatic.field(_event.data, name, {string: B})` | `SceStatic.field(_event.data, name, {bytes: B})` |

   A number was held to its width, and a list to both its counts and every bound inside it, on every lane already.
   `scenarios/static_record_string.json` takes a label past its bound into a wider variable and
   `scenarios/static_payload_bytes.json` measures a frame past its bound: each is refused whole on every lane that
   replays them, and `scenarios/static_union.json` refuses a list short of its lower count, one past its bound and a
   text past its bound inside a case. The composed payload of each lane's `a_composed_payload_is_read_at_any_depth`
   test is refused whole for a nested text, a nested byte string, the top-level text and the top-level count.

   The Interpreter reads a delivery whole at its door too. The lowering installs, beside the library, the record of
   each event whose payload the document reads (`SceStatic.door`), and the Interpreter, when it takes an event and
   before it selects a transition (`StateMachine::processTakenEvent`), asks the library's reader of it, which reads
   every field as `SceStatic.field` reads one and answers the sentence of the first refusal. A delivery so refused is
   replaced by the `error.execution` that carries the sentence, as on every lane (amended the same day, below). A
   field past its bound refuses the delivery even on a route that reads none of it
   (`scenarios/static_payload_bytes.json`, a sensor of 40 to 49).

   The door covers a composed payload too (amended 2026-11-09). An event whose schema holds a list, a record or an
   optional value of either is installed with the descriptor of its schema's record and marked composed
   (`SceStatic.door(<event>, <type>, true)`): its door reads the data whole, as `SceStatic.payload` does, refuses a
   delivery outside its type before any transition is selected, and keeps the value it read for the event being
   processed. Every expression of the content reads that value through `SceStatic.taken(<event>, _event.data)`, so a
   delivery is walked once, as a generated machine lifts it once; one that arrived under a longer name the
   transition's descriptor matches, which no door of that name took, is read there whole instead. The read that
   used to open the content of each transition on such an event (`leading_read_edits`), which refused inside the
   transition and so let the transition be taken, is removed with it
   (`AComposedDeliveryOutsideItsTypeTakesNoTransition`, on `static_composed_payload`).

   The shared record list (ADR 0046) follows: an edit whose text is past `shared_typed_text` is refused where it is
   read, as every delivery outside its type is, and the list's own check of the text (`typed`, of the same bound),
   which no delivery could reach any more, is retired with the variant `textTooLong` (ADR 0046, section 6, amended
   2026-11-09). A statechart cannot send such an edit (ADR 0050), and a host that does is answered `error.execution`;
   `scenarios/record_list_parent.json` states it.

   A call that hands an algorithm `_event.data` whose schema holds text stays refused, for its real reason: the value
   fits now, and the Rust payload struct of a schema of entries still holds the text in the engine's own text type,
   where the algorithm's record holds `SceString<N>`, so the copy would be a conversion that can fail in its type. It
   is lifted when that struct holds the field's bounded text, as a composed payload's struct does (section 7.4).

5. **Amended 2026-11-09: a refused delivery is replaced at the door, on every lane.** Item 2 says a delivery the
   door refuses is refused whole: its transition does not run, and `error.execution` stands in its place. No lane did
   that until this amendment. Each lifted the payload where it took the event, raised `error.execution` into the
   internal queue when the lift refused, and then selected transitions for the refused event with no payload bound:
   a guard that reads the payload was false, content that reads it was skipped, and a transition that reads none of
   it was taken, its target entered. The generator recorded the reason beside every lift: a script engine given the
   same guard on the same data raises `error.execution` and treats the guard as false (measured 2026-09-22), and a
   native lowering that answered otherwise would make the optimisation observable. The Interpreter's door, installed
   earlier the same day, kept that behaviour by rewriting each guard that reads the payload into
   `SceStatic.admitted() && (…)` and each such content into `<if cond="SceStatic.admitted()">`.

   That measurement is superseded. It compared the typed lift with a reader that holds no type, so the one answer it
   could match was the untyped one. An event schema is a contract at the boundary: an event that fails its type is
   not that event, and validating at the boundary means it is never delivered. Taking its transition anyway let a
   delivery the document cannot read move the machine (a transition that reads none of the payload, or a target
   whose content was skipped), which is what item 2 forbids. The owner's standing rule decides it: the rule of this
   ADR, not the old measurement, is what every lane implements.

   On every lane the door is where the event is taken off its queue, and the replacement happens there:

   | Lane | The door | What it answers |
   |---|---|---|
   | Rust | `Engine::bind_lifted_payload`, asked by `bind_queued` | `Admission::{Admitted, Replaced, Refused}` |
   | Go | `Engine.liftTypedPayload` | the event taken and `admitted`, `inPlace` or `refusedWhole` |
   | Kotlin | `StateMachineEngine.bindTypedPayload` | the event taken, or `null` |
   | Python | `Engine._admit`, over the policy's `lift_event_payload` (the lift moved out of `set_current_event`) | the event taken and whether it is the replacement, or `None` |
   | C++ | `StaticExecutionEngine::bindTypedPayload` | `Admission::{Admitted, InPlace, Refused}` |
   | C11 | `<sm>_lift_payload`, which rewrites the dequeued event in place | `<SM>_DOOR_ADMITTED`, `_IN_PLACE` or `_REFUSED` |
   | Swift | `Engine.liftPayload` | the event taken and whether it is the replacement, or `nil` |
   | Interpreter | `StateMachine::processTakenEvent`, asking `__sceDequeued` | the refusal's sentence, or the empty text |

   - The replacement is the platform error `error.execution` whose data is the refusal's sentence (`` `<event>`
     payload: <reason> ``), bound as `_event` with no typed payload. No transition is selected for the refused
     delivery.
   - It takes the refused delivery's position: it is answered at once, in that delivery's turn. Taken off the
     external queue, it is the engine's own error all the same: no `<finalize>` or autoforward runs for it, an error a
     handler raises while answering it is a link in its chain, and one no transition matches is counted as an
     unhandled error, not as a discarded external event.
   - A generated machine whose document declares no `error.execution` has no event to put in the delivery's place:
     the delivery is refused and nothing is taken. It is not dropped unseen. An external delivery so refused is
     counted as a **discarded external event**, and named the last one: the hook every lane already has for an
     external event that moved nothing (`discarded_external_events` and `last_discarded_event` on Rust,
     `DiscardedExternalEvents` and `LastDiscardedEvent` on Go, `discardedExternalEvents()` and `lastDiscardedEvent()`
     on Kotlin, `discarded_external_events` and `last_discarded_event` on Python, `discardedExternalEvents` and
     `lastDiscardedEvent` on Swift and C++, `_discarded_external_events` and `_last_discarded_event` on C11). The
     unhandled-error count cannot serve: it names an `error.*` event, and such a document declares none. The
     Interpreter, which names events by text, takes the error and finds no transition for it, which is its own
     answer to the same question (`TransitionResult::success` false, `getStatistics().failedTransitions`). A
     delivery refused off the internal queue is not counted, as an internal event no transition matches is not:
     both ends of it are in the document.
   - Nothing is added to a queued entry and no saved state changes. Every door is at the dequeue, so a saved queue
     holds a delivery as it arrived, and the restored machine judges it when it takes it, with the same answer. The
     queue never holds a refused delivery's error: the internal queue's bound counts none for the lift any more
     (`sce-build/src/internal_queue_bound.rs`).
   - The Interpreter's `SceStatic.admitted()` and the rewriting that held guards and content to it (`door_edits`) are
     removed: no refused delivery reaches a guard. On the generated lanes the check a guard or content makes that the
     payload bound is its own event's (the tag, `!= null`, `is not None`, `matches!`) stays, for a reason that is not
     the door's: an event of another name that the transition's descriptor also matches (`a` matching `a.b`) carries
     no payload of the transition's event, and a Rust `no_std` build lifts no wire.
   - `scenarios/sync_client.json`, run 9, is the case the old behaviour got wrong: a `sync.page` whose `more` is a
     number is not taken, so the last-page transition, which reads nothing of the payload and was taken before, does
     not run, the listing goes on, and the `error.execution` is counted in its place. Every other step of every
     scenario that refuses a delivery keeps its expectation: each such delivery met only guards that read the payload
     or targetless content that reads it, where the two behaviours agree.

   The rule is the type's, not the data model's. An `ecmascript` document whose guard the generator lowers to a
   typed comparison (NL to IR Item C1), or whose `<sce:action>` reads a payload through its arguments, has the same
   door on the generated lanes, and the lowering for the Interpreter (`sce-codegen lower`) gives it the same door:
   it installs the library and the record of each such event (`install_doors` in
   `sce-build/src/forge/static_js.rs`, in a `<datamodel>` of its own when the document declares none) and changes
   nothing else of the document. The Interpreter then refuses such a delivery whole as every generated machine does
   (`AnEcmascriptDocumentRefusesADeliveryOutsideItsSchemaWhole`, on `event_schema/statechart_lifted.scxml`). A
   document that reads no payload through a schema is lowered as it is.

### 5. Validation where a value is written

1. **The relation "fits".** A value of type `S` may stand where `T` is expected when `S` fits `T`:
   - a number, `bool` or `enum` fits only its own type (an enum: the same enum document or a revision of it, ADR
     0044);
   - `string[a]` fits `string[b]`, and `bytes[a]` fits `bytes[b]`, when `a <= b`;
   - `list<S>[a]` fits `list<T>[b]` when `S` fits `T` and `a <= b`;
   - `optional<S>` fits `optional<T>` when `S` fits `T`; `S` fits `optional<T>` when `S` fits `T`;
   - `record:R` fits `record:Q` when both name one document (a record type is its document, SCE_FORGE.md section
     4.12) or two revisions of one schema.

   Each bound is read after its limit name and `--limit`. This is the rule
   the build already keeps for a text sent to a field (docs/SCE_ACCEPTED_SUBSET.md:3927) and for the type a field
   reads (`:3907`), extended pointwise through the type.
2. **A statechart sends a composed value by its name.** `<param name="ops" expr="staged"/>` names a variable, a
   field of a record variable, or a part of the payload of the event the transition is on (to forward it). It is
   accepted when its type fits the field's; otherwise it is refused as `scxml/static-datamodel-rule`, naming the
   field, its reader and the first place, by path, where the type does not fit. Because the build proved the fit, the
   send checks nothing at run time. A composed value written as an expression that is not a name is refused
   (`expression/unsupported-construct`), as a list read as a value is today.

   **Amended 2026-12-03, under the owner's standing rule, at a downstream consumer's request: the payload whole
   is the root case.** A `<send>`'s `<content expr>` that names a place holding a record (a record variable, a
   field of one, the payload of the event the transition is on, `_event.data`, to forward it, or a record within
   it, `_event.data.terms`) is the event's data whole, and is judged as one value against the schema the document
   imports for the event. It fits where it is a record of that schema (one document, or two revisions of one
   schema, item 1). A record of another document is the object of its fields, as the same pairs written as params
   are, and fits where it holds no field the schema does not declare and every field the schema's first revision
   declares. A misfit is refused once as `scxml/static-datamodel-rule`, naming the schema, the record and the
   field. The record then crosses as the pairs of its fields, each the `<param name="f" expr="record.f"/>` it
   abbreviates and held to the rule that param is, a composed field by its name as above; a list field whose lower
   count the place does not prove is refused there and sent as a `<param>` instead, since a field of a record
   that crosses whole has no count held when the send runs (section 15.6). Where the build knows no schema for the
   event, a composed field has nothing to fit and is refused by name, as a composed `<param>` is. A place that
   holds a list, a map or a set, named whole, is refused: a typed event's data is a record of the fields its
   schema declares, and such a value crosses as one of them, by name. One value, sent as an event whose schema holds a
   composed field every delivery carries, gives that field none and is refused there as a `<send>` of no pair is
   (section 10.1); the gate that runs before the judge reads no type, so under this data model it counts a
   `<content expr>` as giving every field and leaves the content to the judge. The item of a `<foreach>` over a list of
   records of one entry per field is read as before, field by field. The pairs a send carries (its `<param>`s,
   its `namelist`'s names and a content record's fields) are one list, `Action::payload_pairs`, which the
   event-schema check, the judge and every backend's lowering read, so a `namelist` name the schema does not
   declare is refused as a `<param>`'s would be (`validation/event-payload-field-unknown`). A `<donedata>`'s
   `<content expr>` reads the same pairs; its done event has no schema, so a composed field there stays refused.
   The Interpreter, which runs the document's own `<send>`, has its `<content expr>` rewritten to the object of
   those pairs, so it sends the record every generated backend writes, a wide integer as the text of its digits.
   Nothing changes on the wire or in a receiver. Held by
   `sce-build/tests/a_send_carries_a_whole_record_as_its_content.rs` and by
   `scenarios/static_composed_content.json` on every lane. Each pair keeps the element it was written in
   (`Param::origin`) after the pairs are folded into the element's params, so a refusal of a content record's
   field, by the judge or by a backend's lowering, names the `<content expr>` and the field and is placed on that
   attribute, never on a `<param>` the author did not write
   (`sce-build/tests/a_refused_pair_of_a_content_record_names_the_content.rs`).

   **Amended 2026-12-27: what a send leaves out is one refusal, whatever the field holds and however the data is
   written.** A record of another document that lacks a field of the schema's first revision, one value and an inline
   text are refused as a `<send>` whose pairs leave the field out is (section 10, item 1), as
   `validation/event-payload-field-missing`, and no longer as `scxml/static-datamodel-rule`; one value is refused where
   the schema declares scalars alone too. The fields are asked where the document is read, before a lowering is, and a
   `<content expr>` is asked by the judge, which types it.
3. **The lowering.** `wire_param_slot` (`types.rs:688`) gives a composed value a slot, and `lower_wire_value`
   (`static_lowering.rs:14124`) writes it through the runtime's writer by walking its type. Each writer of the
   ARCHITECTURE.md key-order table gains the array and nested-object cases, held to
   `tests/json_text/object_key_order.json` with composed cases. C11's `sce_forge_wire`
   (`backends/c/forge-runtime/include/sce/forge/wire.h`, which closes an array for a repeated name at `:300`) gains
   the opening and closing of an array and of an object at any depth.
4. **A host's injected value is refused where it is made** (ADR 0077 section 3). Rust holds a list in
   `BoundedList<T, N>`, a new type of `sce-portable-bytes` whose every constructor refuses more than `N` on both
   profiles (`SceOwnedList`'s `N` is advisory under `alloc`), and a text in a type that refuses past its bound; the
   nested type is the composition of those (`BoundedList<BoundedList<SceString<8>, 4>, 3>`; the text type is
   `SceString<N>` since section 7.4, which folded `BoundedText<N>` into it). Kotlin and Python check
   in the record's constructor (`init`, `__post_init__`), recursively through a generated check per composition. Go
   and Swift have no checked constructor on a plain struct; the generated `raise_<event>` runs the same generated
   check before it encodes. C++ holds every upper bound in its type since section 7.4's amendment of 2026-11-09
   (`OwnedList<T, N>`, `OwnedText<N>`, `OwnedBytes<N>`), so its `raise<Event>` checks only a list's lower count,
   which no type holds, and the bound of a text or a byte string that is a whole entry, which it takes as a view
   of what the host holds. C11's encode refuses a `len` past a bound at any depth.

### 6. A statechart reads a composed payload as it reads a variable of the same type

1. **What reads it**, at any depth: `len(_event.data.items)`, `len(_event.data.items[i].tags)`, an index into a
   list of any element (`_event.data.items[i].tags[j]`), a field of a record element, `<foreach>` over any list in
   the payload or in an item of an enclosing `<foreach>`, and `<assign location="kept" expr="_event.data.items"/>`,
   which takes the value whole into a variable whose type it fits (section 5.1), a copy that cannot fail. A value that
   does not fit is refused (`scxml/static-datamodel-rule`), naming the narrowing to use: an append in a `<foreach>`.
   A composed value as an operand, or a comparison of two composed values, is refused
   (`expression/unsupported-construct`).

   **Amended 2026-12-27: what is taken whole is read through no index.** A list an element holds
   (`_event.data.items[i].tags`) or an element that is a list (`_event.data.grid[i]`) is read by `len` and a
   further index wherever it stands. No statement takes it whole: not an `<assign>`, not the head of a `<foreach>`
   and not a pair of a `<send>`; a `<sce:print>` names what it writes by a path of names (ADR 0185, D1), so an index
   in it was no such path already. The read of an element can fail (ADR 0099, section 1), and none
   of these has a way to say so. No backend lowered one, and `check` accepted the document, so its author learnt it
   from the backend, one at a time. The judge now refuses it where the document is read
   (`scxml/static-datamodel-rule`), once for every backend, and names what takes it: the item of a `<foreach>` over
   the list that holds it, which is a place that is there. An element of a list of records or unions is still taken
   whole into a variable of its type (ADR 0099, section 5.3), and what a map holds at a key is ADR 0108, D12 rule 6.
2. **The typing.** A payload path is typed by the one value type, so a statechart rule of section 2.15 is written
   once for every type and every depth.
3. **The queue bound** (ADR 0076). A `<foreach>` over a list with a declared bound runs its body at most that many
   times, and nested loops multiply their bounds (`internal_queue_bound.rs:479-492`). A receiver that raises one
   event per element, as ADR 0085's does, is then proven.

### 7. The types each backend generates

1. **The table.** `N` is a bound after its limit name and `--limit`; each constructor composes with the others to
   any depth.

   | Backend | `list<T>[N]` | `string[N]` / `bytes[N]` | `optional<T>` | record |
   |---|---|---|---|---|
   | Rust (schema unit) | `BoundedList<T, N>` | bounded text / `SceBytes<N>` checked | `Option<T>` | struct, `Clone` |
   | Rust (machine) | `sce_portable_bytes::BoundedList<T, N>` | `SceString<N>` / `SceBytes<N>` | `Option<T>` | the machine's record |
   | Kotlin | `List<T>` | `String` / `ByteArray` | `T?` | data class, checked in `init` |
   | C++ (schema unit) | `SCE::Forge::OwnedList<T, N, SceStorage>` | `OwnedText<N, SceStorage>` / `OwnedBytes<N, SceStorage>` | `std::optional<T>` | struct, a template over `SceStorage` where it holds one of them (section 16.12) |
   | C++ (machine) | `SCE::Forge::OwnedList<T, N>` | `OwnedText<N>` / `OwnedBytes<N>` | `std::optional<T>` | the machine's record |
   | Go | `[]T` | `string` / `[]byte` | the backend's optional (ADR 0055) | struct |
   | Python | `list[T]` | `str` / `bytes` | `Optional[T]` | the record class, checked in `__post_init__` |
   | Swift | `[T]` | `String` / `[UInt8]` | `T?` | struct |
   | C11 (schema unit) | `{ uint32_t len; T items[N]; }` | `sce_static_string_<N>_t` / `{ uint32_t len; uint8_t data[N]; }` | `{ bool present; T value; }` | struct |
   | C11 (machine) | `{ size_t len; T data[N]; }` | `sce_static_string_<N>_t` / `sce_static_bytes_<N>_t` | `{ bool present; T value; }` | the machine's record |
   | Interpreter | array | string | `null` or the value | plain object |

   *As landed (step 3, C11, 2026-11-09).* The C11 machine holds a list in `{ size_t len; T data[N]; }`, the
   shape its list variables already had, and not in the schema unit's `{ uint32_t len; T items[N]; }`. A C11
   expression reads a list by `.len` and `.data` whichever place holds it (`len(x)`, `x[i]`, a `<foreach>`'s
   copy), since the type an expression is typed by tells a variable's list from a payload's no more than its
   element; and a list variable and a payload's list of one shape have to be one type, so a list taken whole
   from one into the other is the assignment of a struct, or, into a larger bound, the constructor its
   declaration holds (`<type>_of`). The machine's list types are named by their shape
   (`sce_static_list_uint8_2_t`, `<machine>_record_item_list_3_t`, `sce_static_string_8_list_4_t`) and
   declared under a guard of that name (`c11_list_type`, `c11_list_def` in
   `sce-build/src/forge/static_lowering.rs`), apart from the schema unit's `sce_list_*` names, so a program that
   includes both declares neither twice. A text a composed value holds is the buffer of its bound
   (`sce_static_string_<N>_t`), as a text variable and a record's text field are, and an expression reads it as
   the buffer's text at any depth (`read_composed_texts_through_buffers`, `sce-build/src/forge/expr.rs`, landed
   2026-11-11): the first landing of the step refused such a read by name while its row said the C11 machine
   reads what section 6.1 names, and a row claims every read section 6.1 names or none.

2. **C11 lays out every composition statically.** Each distinct composition is one named type, its name mangled
   from its structure (`sce_list_3_list_4_string_8_t`), declared once under a guard as `sce_static_string_<N>_t` is
   today, so the same composition is one type across the documents of a build. A record holding a list is still
   copied by assignment, since a C struct holding an array is. Storage is the compiler's `sizeof` of that layout,
   known at build time.
3. **A backend or position that does not lower a composition yet refuses it by name** with
   `generate/unsupported-feature` (as `swift_event_schema_unlowered`, `generator.rs:28396`, does today), naming the
   field and the constructor. That is a step of the landing, not a rule of the language.

   *A name a backend reserves is no such refusal* (amended 2026-11-16). A field of a record a composed value holds
   is a member of the struct a backend holds the record in, so a field named by a word one backend reserves could
   not be declared there. The parser refuses that name once, for every backend, at the row of the document that
   declares it (`validation/reserved-code-identifier`, `reject_malformed` in `sce-build/src/scxml_identifier.rs`,
   docs/SCE_ACCEPTED_SUBSET.md section 2.14), and every record a payload holds at any depth is a document of its
   own and passes through it. The Swift and C11 gates each repeated that judgment over the records a composed
   payload names (`SwiftTarget::unsupported`, `CTarget::unsupported`); no route reaches them past the parser, so
   they could never answer, and a mutant of either could only survive. They are removed, and the refusal is pinned
   where it is made, one record below the payload, on Swift with `fileprivate` and on C11 with `restrict`
   (`a_composed_record_whose_field_swift_reserves_is_refused_by_name`,
   `a_composed_record_whose_field_c_reserves_is_refused_where_it_is_declared`), each run for a second backend
   too, which the same document is refused for. The same ground holds where no composed value is: the Swift gate's
   arms for a field of a schema of plain fields and for an enum's variant (spelled lowerCamelCase, as the parser
   spells a `<sce:variant name>` for Swift), and the Go and Python gates' arms for a record's field, judged names
   the parser had already refused, and are removed with them
   (`a_reserved_name_a_machine_holds_is_refused_where_it_is_declared`).

   *A statechart's variable may be a list of texts* (amended 2026-11-23). `list<string[N]>[M]` was a composition no
   lowering of a statechart's variable held, refused by its element by every lane, while a list of texts a payload or
   the deployment holds was read. It is now one position of the table, `ComposedLowering::text_lists`, held by the
   Interpreter (an array of strings), Rust (`BoundedList<SceString<N>, M>`) and C11 (the machine's list layout over
   `sce_static_string_<N>_t`), each through the paths a list of numbers takes: an append holds the text to the
   element's bound as an assignment to a `string[N]` variable does, and a text past it raises `error.execution` as a
   full list does; `len`, an index, a `<foreach>`, a clear and a saved state read and write it as they do a list of
   numbers, an element read as a text. Every other lane refuses it by name, by its element, until its own step, and
   an algorithm's slot holds none yet. A map's value that is a list of texts is not held yet either (docs/adr/0108,
   D12 admits a list of numbers, `bool`s or records at a key).

   *An algorithm's record parameter may hold a list* (amended 2026-11-27). A record whose schema holds a list of
   numbers or `bool`s, every other field one entry, was accepted by `check` and refused by every generated lane where
   an algorithm named it (`generate/unsupported-feature`), a composition no algorithm's slot held. It is now one
   position of the table on Rust (`ALGORITHM_LISTED_RECORD_BACKENDS`, `sce-build/src/forge/codegen_matrix.rs`), the
   algorithm's parameter alone: lent by reference in the type the schema's unit declares (`&OrderPayload`, its list
   a `BoundedList<T, N>` whose bound is part of its type, as item 4 holds it), read by `len`, an index and a
   `<sce:foreach>` as a list parameter is, lent whole to another algorithm's list parameter (a view of its argument,
   which states no bound and holds the field to its element alone), and handed whole to another algorithm's parameter of
   its schema. The parameter is read and never written, so a reference is all it
   needs and no copy of the caller's list is made. A record that holds a list is no local, return, element, optional
   value or part of a map of an algorithm yet, and each is refused by name; every other lane refuses such a record by
   name, naming the backends that hold one (SCE_FORGE.md section 4.12, "A record that holds a list").

   *A record parameter's list may hold records* (amended 2026-12-03). The list field of such a record may hold
   records too (`list<record:Grant>[64]`), on the same lanes and in the same one position. It is read as a list
   parameter of records is: by `len` and the item of a `<sce:foreach>`, never by an index, and lent whole to another
   algorithm's list parameter of records. The element is named by its schema document, not by the alias the schema
   that holds the list gives it, so the item is a record of the algorithm's own import of that document; an algorithm
   that imports none has no name to read an element by, and is refused at the parameter, naming the field and the
   schema.
4. **A Rust machine holds every bound in its type** (amended 2026-11-04, answer G). The machine row of the table is
   every place a Rust machine has, not only a composed one: a variable, a record the machine declares, the payload
   struct of an event it reads, at the top level and at any depth. A `list<T>[N]` is
   `sce_portable_bytes::BoundedList<T, N>`, a `string[N]` is `SceString<N>`, a `bytes[N]` is `SceBytes<N>`, an
   `optional<T>` is `Option<T>` and a record is the machine's record, one representation per type of the machine.
   The first landing of step 3 held a list in a `Vec<T>` and a text in a `String`, with the bound kept by the
   machine at run time (each append and each assignment comparing a length to a number the generator wrote beside
   it); the schema unit already held the same values in bounded types, and C11 in fixed layouts. Four reasons, each
   one the textbook's, decide for the bounded types:
   - **An illegal value cannot be represented.** A list past its bound is not a value of `BoundedList<T, N>`: every
     constructor and every append refuses it. The refinement `{ xs : [T] | len xs <= N }` (Liquid Types, above) is
     then held by construction, where it was held by every write remembering to check (King's "parse, don't
     validate", applied to the machine's own storage).
   - **One representation per type.** A value of `list<T>[N]` is one Rust type in the machine, in the schema unit and
     in a composed payload, so nothing converts it where it crosses from one to another, and two places of one type
     are copied by `Clone`.
   - **The build's proof is checked again by rustc.** Where the judge proved that a value of `S` fits a place of `T`
     (section 5.1) and the two bounds differ, the copy is a widening conversion of `sce-portable-bytes` whose bounds
     are const parameters, `BoundedList::<T, N>::widened(&list)`, whose body names a constant that asserts `M <= N`
     (`Fits::<M, N>::OK`, evaluated by rustc where the conversion is instantiated; the minimum Rust version has no
     inline `const` block), as `SceString::widened` already does. A generator that writes a copy the judge did not prove fails to compile where
     it is written, rather than refusing at run time a value that was never meant to arrive.
   - **No allocator is needed.** `sce-portable-bytes` holds these types inline (`heapless`) on the profile without
     `alloc` and in growable storage on the others, behind one name. A composed value therefore lowers on a machine
     built `--no-std`, and the refusal of a composed read and copy for that profile (`rust no_std`) goes; what is
     still refused there is refused by name for what the profile lacks, the JSON wire (section 3), not for its storage.
   - **One type for each, hard on every profile** (decided 2026-11-04, after the first reason above was found not to
     hold for text). Until then `SceString<N>` and `SceBytes<N>` named a codec's storage profiles, whose heap form
     keeps `N` advisory, beside `BoundedText<N>` and `BoundedBytes<N>`, whose bound was hard: two types for one value
     type, one of which could hold an illegal value under `alloc`. Now `SceString<N>` is the one text type (what
     `BoundedText<N>` was, which goes), `SceBytes<N>` the one byte-string type (`BoundedList<u8, N>`, so a byte string
     bounds and widens as every list does; `BoundedBytes<N>` goes), and every constructor and append of both refuses
     past `N` on every profile. A codec's frame keeps its own storage profiles (`HeapStr`/`InlineStr`,
     `HeapBytes`/`InlineBytes`), whose heap form's advisory `N` is the reading of a protocol SCE does not own that
     section 1.4 keeps for codecs. Nothing is cut to fit a bound: a literal is built by `sce_text!` or
     `sce_bytes!`, which a literal past the bound does not compile; any other value by a constructor that refuses
     it, or by a widening from a smaller bound. A generated machine names the three types through the runtime it
     already depends on (`sce_rust_runtime::portable`), so a crate that holds a machine needs no other dependency.

   **What waits for section 4.4 on every lane.** The struct of an entry event's payload and a host-run
   invocation's request and result records keep the wire's text and byte string on Rust, the bound held where a
   value of one is written into a machine's place, as every other lane holds it. Holding them in
   `SceString<N>` would refuse a payload whose text is past its bound where the payload is read, which is section
   4.4, and doing that on Rust alone would make a delivery one lane refuses whole and another refuses at the
   assignment, reopening the atomicity of a record list's change. Those records move to the bounded types with
   section 4.4 on every lane at once, at ADR 0085 landing 4 (one change, one event), beside the lift that holds a
   top-level payload text to its bound (commit `509061aded`, parked for the same reason). A composed payload's
   text is held at the lift already (section 4.1), on every lane that reads one. Until section 4.4 lands, a call
   that hands an algorithm `_event.data` whose schema holds text stays refused at check on every lane
   (docs/SCE_ACCEPTED_SUBSET.md section 2.15, "State an algorithm takes and gives back").

   The bound refusal stays where the language puts it: an assignment or an `<sce:append>` that would pass a place's
   bound is refused at that statement and raises `error.execution` (section 5, docs/SCE_ACCEPTED_SUBSET.md
   section 2.15); a value the judge proved to fit is copied by a conversion that cannot fail. The generated public
   types a host compiles against change with it (the published `Data` struct, the payload structs, the records): the
   consumer's migration is in docs/SCE_CODEC_CONSUMER_MIGRATION.md, "A Rust machine holds a list's bound in its type".

   **C++ is the next target of the same reasoning**, which holds there unchanged: the C++ runtime gains bounded
   container templates, a list and a text whose bound is a template argument, and the C++ machine row moves to them
   in a later landing; this amendment does not change C++. **Kotlin, Go, Python and Swift keep the rows of the
   table**, a checked constructor or a bound kept by the machine: none of their type systems has a constant
   parameter a bound could be, so a bound in the type has no spelling there.

   **A C++ machine holds every bound in its type too** (amended 2026-11-09, the later landing answer G names). C++
   holds exactly what Rust holds, in C++ spellings: the owned forms of the forge runtime's `Bounded<L, Max, Min>`
   (`backends/cpp/forge-runtime/include/sce/forge/bounded.h`), the counterparts of the views `Text`, `Bytes` and
   `List` a codec presents, are `SCE::Forge::OwnedText<N>` (`Bounded<std::string, N>`, Rust's `SceString<N>`),
   `SCE::Forge::OwnedBytes<N>` (`Bounded<std::vector<std::uint8_t>, N>`, `SceBytes<N>`) and
   `SCE::Forge::OwnedList<T, N>` (`Bounded<std::vector<T>, N>`, `BoundedList<T, N>`). A machine's variable, its
   record's field and a composed payload's place are one of them, and the schema unit's `string[N]` field and every
   composition it holds are too, so a CBOR codec's list of records with a text field is held within every bound by
   its types on C++ as on Rust and is printed with an encode that refuses nothing. Every write goes through the
   runtime's checked construction (`SCE::Forge::Checked::held<B>`, `heldList<N>`), which records the capacity
   failure an assignment past the bound raises as `error.execution`, and never cuts a value; an append through the
   list's own `push`, which refuses past `N`; a literal through `literal`, whose length the compiler judges against
   the bound (`static_assert`), so a literal past it does not compile; a copy the judge proved to fit through the
   widening constructor, which exists only where the bounds hold (`widenedMap` for a list of a converted element);
   an id a `<send idlocation>` or an `<invoke idlocation>` generates through the variable's type's `make`, refused
   whole past the bound, as on Rust. A host is lent a view of what a place holds, whichever storage it holds it in
   (`std::string_view`, `SCE::Forge::Bytes<N>`, `SCE::Forge::List<T, N>`; before section 16.12 the `const std::string &`
   and the `const std::vector<T> &`), and builds a value for a payload through `make` or `literal`. The type has no mutable
   access to an element, throws nothing of its own, and is C++17. What waits for section 4.4 on Rust waits on C++
   alike: an entry event's payload struct and a host-run invocation's records keep the wire's `std::string` and
   `std::vector<std::uint8_t>`, the bound held where a value is written into a machine's place.

### 8. C11 sizes each machine's slot, and `SCE_MAX_DATA_LEN` is retired

1. **The slot is the machine's.** Each generated machine already declares its own event record
   (`<sm>_event_with_meta_t`, `state_machine.h.jinja2:375`). Its `data` becomes `char data[<SM>_DATA_LEN]`, where the
   generator computes `<SM>_DATA_LEN` as the largest of:
   - `DATA_MAX_LEN` of every schema whose event the machine can receive (its transitions' descriptors, its closed
     interface, the results of its host-run invocations);
   - the largest data each of its own sends to itself can write (a literal's length, which the template already
     asserts at `state_machine.c.jinja2:151`, or the `J` of its typed params);
   - the events an `<invoke autoforward="true">` parent forwards to it, for a machine that is such a child.

   The number is always computed; no document or build states it. Every value of a machine without a script engine
   is typed, and every type is bounded (section 1.4), so every input above has a size. The data of an event no schema
   declares is not kept by such a machine: under `sce-static` no expression can read it (a payload is read through
   its schema), so its slot holds nothing for it, and its enqueue keeps the event's name and metadata only. The
   scheduled-send records, the host request buffers and the delayed-host-send rows the template declares
   (`state_machine.h.jinja2:468`, `524-536`, `575-579`) take the same number, or the `J` of what they hold when that
   is smaller.

   A machine whose data model is a script engine (Lua, the C11 backend's) computes its values in the engine, where no
   type bounds them. Such a machine already allocates, through the engine's own heap, so it holds an event's data in
   storage the engine allocates for that event, sized to the text it carries, and has no fixed slot. A fixed slot
   exists for a machine that must not allocate, and that machine has no script engine. Neither kind of machine reads
   a number from its build.
2. **The runtime holds no slot of its own.** The structs of the C11 runtime that hold data by the global knob hold a
   view of the machine's buffer instead (`const char *data; size_t len`) or are declared by the generated machine at
   its size: the autoforward carrier (`types.h:369`), the host processor's response and request records
   (`host_processor.h:157`, `629`, `641`, `893`), and `sce_copy_bounded_data` (`types.h:330`), which becomes a copy
   that refuses a text past the destination rather than cutting it.
3. **Migration for a host that sets the knob.** `SCE_MAX_DATA_LEN` is removed from `types.h`. A build that still
   defines it fails with `#error` in `types.h` saying that the slot is computed, so a stale flag is never silently
   ignored. A host drops the flag. Where it raised the number so that some event's data fit, that event's data is
   now declared: by a schema, with a bound on every text, whose `DATA_MAX_LEN` sizes the slot. The standard host's
   note (`standard_host.h:18-20`) becomes a schema: its HTTP result is a
   declared result schema whose `DATA_MAX_LEN` the generator reads. The C11 tests that pass the flag
   (`backends/c/tests/CMakeLists.txt`, `test_static_scalars.c`, `test_host_processor.c`, `test_host_features.c`,
   `test_ai_loop.c`) move with the landing.
4. **What this replaces.** ADR 0085 section 5 asked for a static assertion against the knob. A slot sized by the
   build makes the assertion unnecessary: no slot can be smaller than what its machine receives.
5. **Who owns an event's data, and for how long (amended 2026-11-08, answer I; Accepted 2026-11-08).** Landing
   step 5's first slice computes `<SM>_DATA_LEN` (item 1, from the schemas whose event a transition takes or whose
   record a host-run invocation completes with) and declares every buffer the machine owns at it, with
   `SCE_MAX_DATA_LEN` kept as its floor for the inputs nothing sizes yet. The rest of step 5 needed two decisions
   item 2 and the paragraph on script engines in item 1 left open, and the slice found inputs item 1 does not list.
   Each was proposed below with its options, the recommendation and why; the owner accepted every recommendation of
   (a), (b) and (c) as written, and added (d).

   **The rule every recommendation applies.** Every buffer of event data has exactly one owner, and the owner
   knows its size. A function that reads data only during a call takes a borrowed view, a pointer and a length,
   valid for that call and never kept. Storage that outlives a call belongs to the one holder that keeps it, and a
   value that changes holder is moved (the old holder keeps nothing) or copied into storage the new holder owns,
   never shared. This is the ownership and borrowing discipline of the textbook (Rust's affine moves and borrows,
   C++'s `unique_ptr`), spelled in C as it already spells it in this runtime: a caller-allocated buffer with its
   capacity, filled by a writer that refuses what does not fit (`snprintf`, `sce_host_response_push`); and a value
   that crosses to another thread is handed over, never shared (Hoare's communicating processes, which the inbox
   of ADR 0084 already is).

   **(a) A machine whose data model is a script engine.** What holds event data in such a machine: its two event
   queues (entries by value), its scheduled-send entries, the rows of a delayed host-served send, the buffers a
   send writes its payload into, and `_event`, which the engine copies into its own string when the event is
   dequeued. It has no saved state (a C11 machine with an engine has no save API) and no rows of host requests.
   - a1. **An owned text per event, allocated through the engine's allocator** (`lua_getallocf`), moved and never
     copied in place: an enqueue allocates the text and copies the data in; the queue entry owns it; the dequeue
     moves it out, hands it to the engine, and frees it; a scheduled entry owns its text until it fires (moved into
     a queue), is cancelled or the machine is destroyed (freed); a send to another session copies into storage
     the receiver allocates. An allocation that fails refuses the act: a send raises `error.execution`, and a
     host's enqueue answers false, as a full queue does.
   - a2. A reference into the engine's registry (`luaL_ref`). Tried and retired (the scheduled entry's comment in
     `state_machine.h.jinja2`): a reference means nothing outside the engine that issued it, so it cannot cross to
     another session, and the queue would hold a handle whose release depends on an engine call at every exit path.
   - a3. An arena per machine. No type bounds a script value, so its size is a number of the build again, which
     answers B and E exclude.
   - a4. The fixed slot of today. That is `SCE_MAX_DATA_LEN`, which item 1 retires.

   Recommended: a1. It is the only option with no number of the build and no cut text; each move clears its
   source, so a text is freed exactly once by construction rather than by every exit path remembering; and the
   allocator is the one the engine already uses, which a host may replace when it creates the engine, so the
   machine has one heap. With it, the record a host hands an event in, `<sm>_event_with_meta_t`, carries its data
   as a borrowed view (`const char *data` and its length, valid for the call of `_raise_external`) on both kinds of
   machine, and the queue entry becomes a private type that owns: a slot of `<SM>_DATA_LEN` on a machine without
   an engine, an owned text on one with. A host that wrote into `meta.data` writes the view instead; the C11
   tests that do so move with the landing. The inbox of a machine with an engine cannot call the engine's
   allocator, since a post comes from another thread or an interrupt handler and the engine is not reentrant; a
   post there hands over storage the poster allocated with the function that releases it (a move with its
   deleter), called by the owner once the event is applied. A poster in an interrupt handler hands static storage
   with a release that marks it free.

   *As landed (step 5, the slice after the first).* A script machine's `<sm>_queued_event_t` holds `char *data`
   and its `data_size`, and so does its scheduled entry. A host's or a send's event is copied once, into a text the
   engine's allocator gives, when it is queued. A scheduled entry's text is moved into the queue when it comes due.
   The drain frees the current event's text once `set_current_event` has handed it to the engine and every
   autoforward child has been given it, before the transitions run. A `<cancel>` frees the entries it drops, and
   `_destroy` frees every text the machine still holds before `lua_close`. Each free clears its holder, so a holder
   freed twice frees nothing. `_owned_event_texts` reports how many texts the machine holds, and a C test counts
   them after each act. The inbox's event and event-by-name inputs carry the poster's storage with an
   `sce_inbox_release_fn` (`sce/inbox.h`), which is a deleter: it calls no function of the machine, so the
   containment check does not take it as a host callback. The machine calls it once, after it applies the input or
   at `_destroy` for an input still in the inbox. A host-run invocation's ending, a host's reply, the scratch roles
   and a delayed host-served send's rows still hold the slot on a script machine. They are inputs of slice 4,
   where the floor goes.

   **(b) The runtime's records that hold data by the knob.** Each takes the rule above by the lifetime of its data:

   | Record | Lifetime of its data | Recommended |
   |---|---|---|
   | `sce_forwarded_event_t` (`types.h`) | one synchronous call, parent to child | a view; the child copies into its own slot and keeps nothing for an event it has no schema for (item 1) |
   | `sce_host_send_response_t` (`host_processor.h`) | written by the handler during the call, read by the machine after it returns | the list carries views into text storage the machine declares (`SCE_MAX_HOST_RESPONSES` texts of `<SM>_DATA_LEN`), filled only through `sce_host_response_push`, which already refuses what does not fit |
   | `sce_host_invoke_response_t` (`done_data`, `refusal`) | the same | two caller-provided buffers with their capacities, set through two writers that refuse what does not fit |
   | `sce_host_invoke_ending_t` (the ADR 0084 inbox) | posted from another context, applied later by the owner | the inbox input becomes the machine's own record (`<sm>_inbox_input_t` already is, and holds the ending by the runtime's type); its data slot is `<SM>_DATA_LEN`; the post takes a view and copies, and a post whose data does not fit is refused and counted, as a post into a full inbox is |
   | `sce_mesh_call_t` (`host_processor.h`) | queued by the endpoint, taken by the machine | the take fills a record the machine provides, whose data is a buffer of `<SM>_DATA_LEN` with its capacity; a call whose data does not fit is refused at the endpoint and reported to the machine as the delivery that failed |
   | `sce_copy_bounded_data` (`types.h`) | any copy into a slot | a copy into a destination of a stated capacity that answers whether it fit, in place of one that cuts |

   The options against which these are recommended: every record declared by the generated machine (the handler
   types are the runtime's and serve many machines, so a handler would need one function per machine); a view
   everywhere (a view into the poster's frame dangles once the post returns, so the inbox needs a copy); and a
   heap per record (a machine without an engine must not allocate). Each recommendation is the textbook's choice
   for its lifetime: borrowed for a call, caller-allocated with a capacity for an out-parameter, copied into the
   receiver's storage for a value that crosses a thread.

   **(c) Inputs item 1 does not list**, which have to be settled before the floor goes (step 5's last slice):
   - c1. **A delivery's text is not bounded by `J`.** JSON's insignificant whitespace and a key the schema does not
     declare (stepped over by section 4.1, and sent by the scenario of section 14.2) make an accepted text longer
     than `J`, and a delivery past a bound has to reach the lift to be refused whole with `error.execution`
     (section 4.2), not be refused by the door. Recommended: the door lifts the delivery when it is enqueued and the
     queue holds the canonical JSON the writer spells of the lifted value, which is at most `J` by section 2.3, or
     for a delivery that does not fit its schema a mark and its reason, which raise `error.execution` in the
     event's place in the queue, so the order of events is kept. The alternative, a door that refuses any text
     longer than the slot, answers a valid delivery differently from every other lane.
   - c2. **The reasons a machine raises itself.** An `error.execution` carries its reason in `_event.data`, a
     sentence of the build or the runtime and, for a lift, a path. Recommended: each sentence is a literal the
     build knows and a path is bounded by the schema's keys and the digits of its bounds, so the largest reason is
     one more input of item 1, computed by the same calculus.
   - c3. **What a child session sends to its parent.** A child's done data and its sends to `#_parent` are sized by
     the child's own document, which is generated with the parent. Recommended: an input of the parent's slot,
     from the child's own computation.
   - c4. **Memory.** Every queue entry holds a slot, so a machine whose largest schema is large pays it per entry:
     the standard host's HTTP result (`stdlib/host/http_fetch_result.scxml`, a body of 16384 bytes and headers of
     4096) has `J` = 123074 bytes, about 7.9 MB for the two queues at `SCE_MAX_EVENTS` = 32. Recommended: keep the
     queue value-typed and statically reservable, as item 1 decides, and let the C11 queue take the depth a
     document declares (`sce:capacity`, which the Rust profile without `alloc` already reads), so a machine that
     takes large events takes few of them at a time. *As landed:* each C11 machine declares
     `<SM>_EVENT_QUEUE_DEPTH`, the root's `sce:capacity` or, where the document states none, the deployment's
     `SCE_MAX_EVENTS`, and both queues, the inbox's drain and the saved queue read it.

   **(d) No buffer of an event's size lives on a stack** (added by the owner). A local of `<SM>_DATA_LEN` bytes
   overflows a microcontroller's stack once the slot holds a large schema: 123 KB for the HTTP result of c4, where
   an MCU's stack is a few kilobytes. Every buffer sized by the slot is therefore the machine's own storage, a
   member of the machine's struct, reused from one step to the next and lent as a view for the length of a call:
   - an event a function builds and enqueues is the view record of (a), whose data points at text that already has
     an owner (a literal, the machine's done data, a scheduled entry, a buffer below), so it costs no slot; the
     queue entry owns the copy, and the event being processed is held in one member of the machine;
   - each buffer a function writes data into before it hands it on (a send's payload and its texts, a request's
     texts, a lift's reason, the quoted fields of a record it writes, the deadline's reason) is a member of one
     scratch record of the machine, one member per role, so two roles that are live at once never share storage;
     a role is never live twice at once, since no function that writes into one calls itself on the same machine;
   - an input posted to or taken from the inbox is written into its slot and read out of it in place, by a push
     and a pop that hand the slot to the caller's writer or reader, since a poster runs on another context, which
     the machine's storage is not, and may be an interrupt handler.

   A test generates C11 machines that hold every kind of buffer and refuses any function-local array whose size
   names `_DATA_LEN`.

   **(e) The scratch roles share storage by liveness, allocated as a compiler allocates registers (Accepted
   2026-11-08, added by the owner).** One member per role (d) costs a slot per role; roles never live at once may
   share one. The generator allocates them as Chaitin allocates registers ("Register allocation and spilling via
   graph coloring", 1982): an interference graph over the roles, coloured, each colour one anonymous `union` of
   `<sm>_scratch_t` that holds every role of that colour under the role's own name, sized by its largest role.
   The analysis is `sce-build/src/forge/c11_scratch.rs`:
   - *What counts as live.* A role is live in an activity: the stretch of the generated code from the statement
     that writes it to its last read (a `<send>` from the evaluation of its payload to the send, a host-run
     invocation's start from its first pair to the host's answer, a lift from its first field to the error it
     raises). Every role an activity writes is taken as live through the whole activity, which over-approximates
     each role's own range.
   - *How reentrancy is modelled.* An activity contains another when the other can begin and end while the first
     is in progress: a call it makes, or a function a host may call from inside a handler it calls. The pairs are
     listed once, an edge in doubt included, and containment is their transitive closure. A host handler is one
     activity, containing what a host may call from inside one (a typed raise, a typed completion, a raise by
     name, a completion by token); a machine's own drive (`_step`, `_tick`, a restore) is not, since its owner
     drives it at a macrostep boundary and not from inside one of its calls (docs/adr/0084). The drain of the inbox
     `_raise_external` makes before it enqueues is an activity that writes no role: it applies inputs held in the
     machine's own `inbox_taken`, and each raise it makes is a view the queue copies.
   - *Interference.* Two roles interfere when an activity of one is an activity of the other, contains it, or is
     contained by it; then some program point has both live. Activities neither of which contains the other run
     one after the other.
   - *Why it is sound.* The colouring is greedy in the fixed order of the roles: each takes the smallest colour no
     earlier role it interferes with holds, so two interfering roles never share a colour, and two roles of one
     colour never have a program point where both are live, given that the containment pairs over-approximate
     what can run during an activity. The order makes the output reproducible, and the colours are at most one
     more than the largest number of roles any role interferes with.

   Tests: a unit test asks every interfering pair for different storage, and holds a colouring that merges two of
   them as unsound; a test on the HTTP host machine asks for one union per colour and every role declared once
   inside one; the test of (d) stays. The containment pairs are checked against the code rather than trusted: the
   generated C marks where each activity begins (`/* sce-scratch-activity: <name> */`, running to the end of the
   block that holds the mark), and a test generates a corpus that runs every activity, reads the call graph of the
   emitted functions, takes a call through a member of a struct (a function pointer) as a host callback, and takes
   a host callback to contain what every public function that does not drive the machine can enter. Every
   containment it observes must be in the closure of the pairs, so an edge the code exercises cannot be dropped.

6. **The inputs the floor still covers, and the floor's end (Accepted 2026-11-09, the owner's standing rule).**
   After item 5 the floor `SCE_MAX_DATA_LEN` still sizes what no declaration does: a delivery's text that is
   longer than `J` (c1), the reasons a machine raises itself (c2), the data of a literal or computed send, a
   typed param, a donedata and a child's send to `#_parent` (c3), and, on a machine with a script engine, the
   buffers item 5 (a) left at the slot. The owner's standing rule is the textbook structure, decided without
   asking; each decision below is that structure, applied to one of those inputs, and the floor goes once all
   five hold.

   **(a) The door's own buffers.** The door lifts each delivery, when it is enqueued, into a door slot the
   machine owns, a member of the machine's struct apart from the event being processed, so a send to the
   machine itself during a macrostep writes into the door slot and can never overwrite the current event's
   text. The queue holds what the lift makes of the delivery: the canonical JSON the writer spells of the
   lifted value, or, for a delivery that does not fit its schema, a refusal mark with its reason, which raises
   `error.execution` in the event's place in the queue (c1, as recommended there). A canonical rewrite is at
   most `J` of its schema (section 2.3), so the queue's entries need no room for whitespace or for a key the
   schema does not declare. That bound holds once every lift refuses before it stores at every depth (section
   4.4), which another change makes hold on every lane; the door relies on it, and states that it does.

   **(b) Reasons from one table.** Every reason text a machine can raise comes from one Rust table, the single
   source (`sce-build/src/forge/c11_reasons.rs`), in place of the literals the templates and the lowerings
   wrote at each raise site. A row has a name and a text, and a text may hold holes the generator fills with
   the document's own text (an attribute's value, an element's name), never with a value of the run. The
   templates emit a reason by the name of its row (`reason(row, ...)`), and so do the generator's own
   lowerings; each instantiation is recorded, and the longest is an input of the slot, so no reason the
   machine raises is longer than the slot that holds it. A reason the runtime composes from a sentence of its
   own (a refusal of the payload reader) takes the sentence from a row of the same table, which a test holds
   equal to the runtime's text.

   *As landed (the first part of (b)).* `REASONS` holds every reason a C11 template writes at a raise site, the
   sentence a `sce-static` lowering writes for a failure of its own (row `lowering`, which carries that
   cross-backend sentence whole) and a native action's missing payload. The book is the thread's for one
   machine's generation (`c11_reasons::scope`), as the deployment's limits are, because the lowerings reach a
   reason through `'static` targets shared by every document. The machine's source is rendered before its
   header, `seal` answers the longest reason, and `<SM>_DATA_LEN_DECLARED` is one more than the largest of the
   schemas' `DATA_MAX_LEN` and that length; a reason emitted after `seal` refuses the render. A sentence a
   lowering builds eagerly is measured even where the C11 spelling drops it, which over-approximates and never
   under-sizes. The reasons composed with a value of the run (a lift's refusal, a request field's refusal, a
   deadline the host cannot read) and a host's own refusal text are still held by the floor: what they quote is
   bounded by (c) and (a).

   *As landed (the second part of (b)).* A row may quote a value of the run, `{v}`, and every quote carries a
   bound the build knows (`c11_reasons::Quote`): a bound the runtime publishes for the sentences it answers with,
   or a bound the document's own text gives, spelled `%.<n>s` so the C library holds it on every path. The reason
   is measured at its row's text plus each quote's bound. `sce/event_payload.h` publishes
   `SCE_PAYLOAD_REFUSAL_MAX_LEN` (120) and asserts each of its sentences fits it; `sce/request_field.h` publishes
   `SCE_REQUEST_REFUSAL_MAX_LEN` over its own sentences and the payload reader's; `sce/host_processor.h` declares
   `SCE_HOST_INVOKE_REFUSAL_MAX_LEN` (255), past which `sce_host_invoke_answer_refusal` refuses a host's reason
   whole. Each generated machine ends its source with one static assertion per bound its reasons quote, that the
   header it compiles with publishes no more than the generator sized it by. A lift's refusal, a request field's
   refusal and a host's refusal are so sized; a deadline the host cannot read quotes the deadline's text, whose
   bound is the text expression's, and lands with (c).

   **(c) Bounds for text expressions (amended 2026-11-09, the owner's standing rule).** A text-valued
   expression's bound is computed by an analysis of its own beside type inference, not carried in the type:
   abstract interpretation with a second abstract domain, the lengths, over the same expression tree and the
   same environment the inference reads. `InferredType` stays the type it is, `Copy` and `Eq`, and two
   expressions of one type are of one type whatever their bounds. `sce-build/src/forge/text_bound.rs`
   computes `text_bound(expr, env)`, the most bytes of the text the expression denotes: `Bounded(n)`, or
   `Unbounded` with its reason, which names the subexpression that has none. The rules follow the lattice of
   lengths:
   - a typed place (a variable, a record's field, a field of `_event.data`, a loop's item) takes the `B` of
     its `string[B]`, from `sce:capacity`, `sce:max-size` or the bracket;
   - a string literal takes the bytes of the text it denotes, its escapes read;
   - a concatenation takes the saturating sum of its operands', a conditional the larger of its branches';
   - a number or a boolean read as text takes the longest text of its type, from one table (20 for an
     `int64`, 25 for a real, 5 for a boolean);
   - anything else is `Unbounded`, with the reason.

   The analysis is one for every lane, and the C11 join of strings (`SCE_FORGE_CONCAT`) sizes its buffer by
   it. The C11 size calculus is its first consumer: every `<send>` a `sce-static` machine lowers, whatever
   it targets, and every `<donedata>`, is measured as the JSON it writes (a place at its type's `J`, a text
   at the escapes of section 2.1 over its bound, a param's name and its grouping as the writer spells them),
   and the largest is an input of the slot; a literal payload of any other machine is measured the same
   way. A child's share of that, its sends to `#_parent` and its done data, is published by its header as
   `<SM>_DATA_LEN_TO_PARENT`, and its parent's slot holds the largest of its children's (c3). The deadline
   of a host-run invocation is quoted by its reason at the bound of its expression. An expression the
   calculus needs whose bound is `Unbounded` is refused by name on C11, never sized by a guess.

   *Why not a field of the type.* `InferredType::Str(bound)` with an equality that ignores the bound was
   proposed and rejected: type identity and the abstraction of a value are separate domains, and an equality
   that ignores a field is a false equality, which every comparison of types would then rely on (119 sites
   name `InferredType::Str`). The textbook keeps a value's abstraction beside its type, as an interval
   analysis keeps a number's range beside its width.

   *As landed (calls).* A call takes the bound its callee's signature states on what it returns
   (`FuncSig::ret_bound`): an imported algorithm's `string[N]` or `bytes[N]` return, the present value's for
   an optional one, and a procedure helper's byte string at its `returns-max-size`. A byte string an
   expression computes is bounded by the same reading of places and calls (`byte_string_bound_of`), which
   measures a computed `bytes` param of a send. A call whose callee states no bound stays `Unbounded`, the
   call named in the reason.

   **(d) Growable buffers for script machines.** On a machine with a script engine, the remaining buffers of
   event data grow in the engine's heap, through the machine's allocator, each with one owner: the scratch
   roles, a host-run invocation's endings, a host's replies, an invocation's answers and the inbox's endings.
   The inbox change brings the poster's storage and a release function, as the inbox's event inputs already
   have (item 5 (a), *as landed*). The runtime's writers of replies and answers gain a growing variant behind
   the same shape of API, so a handler writes the same calls whichever kind of machine it answers.

   *As landed (the first part of (d)).* `sce/types.h` declares `sce_alloc_fn`, an allocator of the shape of
   `lua_Alloc`, with `sce_text_alloc_copy` and `sce_text_alloc_free`. A reply list
   (`sce_host_send_response_list_t`) and an invocation's answer (`sce_host_invoke_response_t`) given an
   allocator copy each text whole into storage of its own size there, owned until
   `sce_host_response_list_release` or `sce_host_invoke_response_release` frees it once; a text the heap
   cannot give is counted as `unallocated`, apart from one past fixed storage, and raised as
   `error.execution` with the row `event_data_unallocated`. A script machine hands the writers its engine's
   allocator and releases each answer once it is raised, and its scratch holds no `answer` and no `replies`
   role (`c11_scratch::GROWN_ON_A_SCRIPT_ENGINE`). Its inbox's ending carries the poster's storage with an
   `sce_inbox_release_fn`, as an event does, and `_inbox_post_ending` takes the release; an ending routed to
   a session below is released once that session took its copy. A unit test asks the writers under the C
   tests' counting allocator (`backends/c/tests/unit/counting_alloc.h`) that every text is freed exactly
   once. The other scratch roles still hold the slot on a script machine.

   *As landed (the second part of (d), 2026-11-09).* A script machine holds every role its engine's
   values are written into (`c11_scratch::GROWN_IN_THE_SCRATCH`: payload, content, pairs, request,
   invoke_content, message, done and the BasicHTTP reply) as a `sce_grown_text_t` of its own, outside
   every colour, grown through the engine's allocator by `sce_grown_text_reserve`, reused from one write
   to the next and freed once by `release_scratch` before the engine is closed. Only its typed roles
   (a typed raise's data, a typed result's, a restore's failure), which the slot bounds, stay coloured
   unions. Every site reaches a grown role through one set of accessors the source defines for its
   kind of machine, `SCE_SCRATCH_BUF`, `SCE_SCRATCH_CAP`, `SCE_SCRATCH_RESERVE` and
   `SCE_SCRATCH_REFUSE`, so a site is written once and none sizes a role by `sizeof`, which would be a
   pointer's size on a script machine; a test refuses any such spelling in a script machine's generated
   C. A site reserves the text's length before it writes: a Lua string's own length, a request field's
   longest spelling (`sce_request_field_wire_size`), a child's done data as `_done_data_wire` measures
   it (it now answers the whole length, as `snprintf` does), and a reason at
   `<SM>_DATA_LEN_REASONS`, the longest reason the machine raises. A literal payload is viewed in its
   static storage, not copied. A reserve the heap refuses refuses the act whole, counted and raised as
   `error.execution` (`refuse_event_data`, row `event_data_unallocated`), and no text is cut, where the
   Lua writers cut one to the buffer before. A refusal whose own error the heap cannot hold is counted
   and not raised again (`refusing_event_data`), so a heap that gives nothing ends the chain at one
   link.

   *As landed (the inputs the floor held on a machine with no script engine, 2026-11-09).* Three
   inputs of such a machine's slot had no declaration after (b) to (d). Each now takes its bound
   from one, by the textbook rule: a bound comes from a declaration, and an input with none is
   refused by name at generation, never cut.
   - *A host's data by name.* Every machine has the doors a host hands an event by name through
     (`_raise_external_forwarded`, the inbox's input by name, a host-served send's replies, a Mesh
     raise), and an event the document declares by a schema is held at that schema's `J` (item 1).
     For an event no schema declares, nothing in the document bounds the data, so the host ABI
     declares the bound: `SCE_UNTYPED_EVENT_DATA_MAX_LEN` (255 bytes) in `sce/types.h`, a constant
     and not a setting. A machine with no script engine takes it as an input of its slot
     (`C11DataSlot::untyped`) and asserts it against the header it compiles with, as it asserts
     the bounds its reasons quote (`c11_reasons::UNTYPED_EVENT_DATA`, `hold_bound`). Data past the
     slot is refused whole at the door, counted and named, as it was; a C test hands a machine
     data of the bound, which it keeps, and data past its slot, which it refuses.
   - *A host's reply.* A host-run invocation that declares `sce:result` is held at the result's
     `J` (item 1). One that declares none ends with data no schema declares, which the host hands
     as it hands an event by name, so the same ABI bound is its declaration; so is the data of its
     failure, and of a host-served send's reply. A refusal of every machine that takes such an
     ending was weighed and not taken: `statechart_static_host_invoke.scxml`, which seven lanes
     run, `static_host_invoke_overflow.scxml`, `static_param_repeat.scxml` and the `sce-static`
     documents of `a_static_datamodel_holds_every_variable_to_a_type.rs` run untyped host-run
     invocations and take their `done.invoke` or `error.invoke`, and a result type there changes
     the host's generated interface on every lane.
   - *A child's done data.* A child whose data model is a script engine is a cause of its parent's
     engine under every data model (`ChildInvokeNeedsScriptEngine`, which `is_typed_under_static`
     does not admit), so a machine with a slot is never handed done data a script engine computed:
     the parent grows it in its heap (d). What the floor did hold was the done data of a machine
     with no engine under a data model other than `sce-static`, an inline `<content>` finished at
     build time, which the machine holds in its `done_data` buffer and no measure counted.
     `c11_literal_sent_data` now measures every `<donedata>` of such a machine
     (`c11_done_data_bound`: a value its data model fixes at build time at the JSON every engine
     writes it in, a pair at its name with its value) into its slot and, for a top-level final,
     into `<SM>_DATA_LEN_TO_PARENT`, which its parent's slot holds. Done data a machine with no
     engine cannot bound is refused by name; one with an engine grows it.

   What the floor still holds on a machine with no script engine is the text of a delivery longer
   than its schema's `J` (c1), which the door's own buffers of (a) take.

   **(e) Retire the knob.** Once (a) to (d) hold, `SCE_MAX_DATA_LEN` is removed and a build that defines it
   fails with `#error` (item 3), and every test and note that names it moves.

   They land in the order (b), (c), (d), (a), (e). Each new behaviour comes with a test and a mutant, and the
   containment check and the stack scanner of item 5 stay green; a new activity mark or containment pair is
   added only where the code really has the activity, with the reason in the pair's own comment.

7. **The slot holds what a build writes into it (amended 2026-12-08, the owner's standing rule).** Item 1 made
   every event "the machine can receive" an input of the slot, at its schema's `J`. That is right for an event
   whose data reaches the machine as text: a host, a send or a table hands it the text, and the queue keeps it. It
   is wrong for an event a link's coupling raises (ADR 0111, D2). The machine takes such an event as its typed
   record: under the drive the record is lent to the call that processes the event and the queue's entry holds no
   data of it, and a post keeps the record in the inbox's slot. The record's text is written only where something
   reads the text. Counted in every build, it sized every queue entry, every inbox slot and the scratch by a text no
   build without a reader ever writes: a row that carries a byte string of 262140 bytes has a `J` of about 1.5 MB,
   six bytes of text for each byte, in a machine that is only driven and holds the bytes as a view.

   **The rule.** An input is an input of the builds that write it, and the slot of a build is one more than the
   largest input that build writes. A build is what its deployment declares when it compiles the machine: whether
   the machine has an inbox (`SCE_MAX_INBOX`, ADR 0084) and whether it has its trace port
   (`<MACHINE>_TRACE_PORT`, ADR 0115). Both are read by the preprocessor, so the generator writes the slot of each
   build and the machine's header chooses among them (`<SM>_DATA_LEN_DECLARED`, under `#if` where they differ and
   one number where they do not). The number is still computed: no document and no build states one.

   | Input | What writes its text | Builds |
   |---|---|---|
   | an event a transition takes, a host-run invocation's result, an end of a host handle, the open of a link's instance, a reason, a send's data, the data of an event no schema declares | a host, a send, a table, the machine | every build |
   | a row of a link whose record holds a byte string lent | a post, which cannot keep a view of the pump's bytes and keeps the record's JSON (ADR 0111, D2); the run trace | one with an inbox, one with the trace port |
   | any other row of a link, the event a link's refusals are posted as, the event a link signals its backpressure by | the run trace, which says an event's data in that text | one with the trace port |
   | any of the three, in a machine whose own readers read the text of every event (a script engine, an autoforwarded child) | the coupling, beside the record | every build |

   **The coupling is the event's one producer.** A row's event has no inject seam and no lend a host calls (ADR
   0111, D2): the link's pump raises it, and so with a refusal and a signal. So such an event is the coupling's
   input whether or not a transition takes it, and is sized as the coupling writes it, where it was sized as an
   event any host hands the machine once a transition took it. Data another producer hands the machine under the
   event's name, a host through `_raise_external` or a parent's send, is held to the slot as any data is: kept
   where it fits and refused whole past it, counted, and raised as `error.execution` where the document names it
   (item 5 (b)). This is a narrowing, and the one this amendment makes: such data up to the row's `J` was kept in
   every build.

   **Why the document states nothing.** Whether a row can be posted is decided statically, and by the deployment.
   Who holds the drive when a link is pumped is a fact of the deployment's threads (ADR 0111, D2, "who applies the
   events"; ADR 0084), and the deployment, never the document, chooses storage (section 16.1, item 2). A C11
   deployment already declares it: `<machine>_post_<link>` exists where `SCE_MAX_INBOX` is past zero, and a machine
   built with no inbox has only the drive. A statement in the document that a link is only driven would say the
   same thing a second time, in the place that does not know it. A switch for a build that has an inbox and still
   only drives one of its links was weighed and not added: no consumer has that build, and a queue that holds a
   posted row typed (below) removes its reason.

   **What this leaves.** A build with an inbox still holds the JSON of a row it is lent in every slot, and a build
   with the trace port holds every row's. The buffer a delivery's byte string is lifted into
   (`lifted_<event>_<field>`, one of the field's bound) is a member of the machine in every build. What removes
   the first is a queue that holds a posted row in a typed form and writes its text where the trace port reads it,
   the next amendment of this section. The second goes with a door that refuses a row's event from any producer
   but its coupling, a step of that amendment.

   **Other lanes.** The slot is the C11 lane's: no other lane's machine declares a buffer of `_event.data` sized
   by `J`. What each lane's queue holds of a posted row is read lane by lane in the next amendment.

   Tests: `a_c11_slot_is_sized_by_the_inputs_its_build_writes` (the three sizes from inputs of each kind);
   `a_statechart_receives_a_link_s_rows.rs` (a row lent a byte string of 4096 and of 8192 bytes, whose driven
   slot does not grow; a row that copies a text of 250 bytes, which an inbox does not make an input; which builds
   write a row's text, read off the machine's readers); and the refusal's and the signal's tests of their inputs.

8. **A queue holds an event its coupling raised as the record, and its text is written where a reader reads it
   (amended 2026-12-08, the owner's standing rule).** Item 7 sized the slot by what a build writes into it, and left
   two of those writes standing: a build with an inbox kept a row that lends a byte string as the record's JSON, six
   bytes of text for each byte, in every queue entry, every inbox slot and the scratch, and a build with the trace
   port kept every row's. This item removes both by changing what an entry holds.

   **Why the slot held text, and what that reason covers.** Items 1 to 5 hold an event's data as text because text
   is how data reaches a machine: a host, a send and a table each hand it text, the queue keeps the one copy it was
   handed, and the take is the one door every delivery passes, where the typed view is read out of the text once
   (section 4.2). Text is also what a machine hands on: to a script engine, to an autoforwarded child, to the run
   trace (ADR 0156, D17), to a saved state. Each of those is a boundary of the machine, where one form has to serve
   every lane and every reader. The queue is not one of them. Nothing in items 1 to 5 asks a queue to store text for
   an event whose producer hands the machine a typed record: a payload already rides each entry beside its text
   (`payload`, which the inject seam and the coupling fill), and since item 7 a row that lends nothing is held as
   that record alone in a build with no reader of its text. The reason is for the form at a boundary, and never was
   one for the form in store.

   What kept a lending row as text was one fact of the C11 record, and no reason of this section. A byte string the
   record lends is a view (`sce_forge_bytes_view_t`; ADR 0111, the amendment of 2026-12-08 on the C11 lend), and
   the payload union is handed by value in `_event_with_meta_t`, which a host stands on its stack, so the union
   cannot own the bytes (item 5 (d)). The JSON in the slot was where the bytes lived. That amendment asked why the
   slot should not keep a record that owns its bytes, and answered that it would be a second type for the one event.
   The answer here keeps the one type: the record holds the view in both cases, and it is the entry, not the record,
   that keeps the bytes.

   **The rule.** An event a link's coupling raises (a row's, the event its refusals are posted as, the event it
   signals its backpressure by) is held from its post to its take as its record, the member of the payload union
   under its tag. The byte strings the record lends are held in the entry's slot as the bytes themselves, end to end
   in the order the record declares them. Each view keeps its `len`, and its `data` is aimed where the machine
   takes the event, at the slot of its current external event, so no holder on the way keeps a pointer into another
   holder. A holder copies as many bytes as the record counts, since a byte string may hold a NUL, and ends them with
   a NUL as it ends a text, so a slot has one rule for where what it holds ends; a record whose count is past the
   bound of its field, which no post writes, is refused as data past the slot is. The post writes no JSON and the
   take reads none. A posted byte string is copied once, as bytes, where it
   was written twice, as text into the slot and as bytes out of it.

   This is the entry ADR 0111, D2 describes for a link without an rx-pool, one that "copies each event's value into
   the inbox entry, whose size is then the largest payload of an event the machine receives": the value, where the
   lane had kept the value's text.

   **Why the record and not the codec's encoding.** The other typed form is the frame: keep the bytes the pump
   received, bounded by the codec's largest encoding, and decode them where the event is taken. It was weighed and
   not taken. The pump has decoded the frame already, to choose the row (`when`) and to hold the value to the
   record's bounds before a slot is taken, which the inbox's writer cannot give back; a second decode at the take
   repeats that work, and can refuse where no pump is there to count the refusal. A row with no `decode` has no
   codec of its own, and `header` is the framer's record, which no row's codec encodes. The two forms are of one
   size where it matters, since the byte strings dominate both. And the record is what the Rust lane's queue holds
   (below), so the two lanes that couple a link hold one thing.

   **The slot.** The table of item 7 becomes:

   | Input | What the slot holds of it | Builds |
   |---|---|---|
   | an event a transition takes, a host-run invocation's result, an end of a host handle, the open of a link's instance, a reason, a send's data, the data of an event no schema declares | its text, `J` bytes and the NUL | every build |
   | a row of a link whose record lends a byte string that is a view of its frame, on a link pumped over its `<sce:rx-pool>` (ADR 0111, D4, amendments of 2026-12-08) | nothing: the entry keeps the record, the index of the frame's slot and its hold of it, and the bytes stay in the pool's slot | none |
   | any other row of a link whose record lends a byte string | the bytes and their NUL: the sum of the bounds of the byte strings the record lends, and one | one with an inbox |
   | any other row of a link, the event a link's refusals are posted as, the event a link signals its backpressure by | nothing: the record is the entry's payload | none |
   | any of the three, in a machine whose own readers read the text of every event (a script engine, an autoforwarded child) | its text, which the coupling writes | every build |

   The trace port adds nothing to the slot, so the header chooses between two sizes where it chose among three
   (`<SM>_DATA_LEN_DECLARED`). For a row whose body is a byte string of 262140 bytes, an entry of a build with an
   inbox holds 262141 bytes for it where it held about 1.5 MB.

   **The text, at each reader.** Each reader of the text of a coupled event has it written from the record, where
   it reads.

   - *The run trace.* A step says the data of the event it takes as text (ADR 0156, D17). For a coupled event the
     text is written when the step is opened, from the record every reader of the event reads (`sm->event_data`,
     ADR 0124, D1), posted or lent alike, into one buffer the machine holds in a build with its trace port
     (`trace_data`, of `<SM>_TRACE_DATA_LEN`, one more than the largest `J` of the coupled events the trace
     says). One buffer in a machine, where the text sized every entry. A lend queues no text for the trace either:
     its entry holds nothing in every build.
   - *A saved state.* A save writes an event's data as text, and read that text out of the entry. An entry that
     holds a coupled record has none. ADR 0111, D1 said such an event "is saved as its value", and D1 and D2
     together leave that value no reader: a restore closes every instance the save held open (D1), and an event a
     coupling raised of an instance its table no longer holds is discarded where it is taken (D2), a row's, a
     refusal's and a signal's alike. A saved coupled event could only ever be discarded. So a save leaves out an
     entry that holds a coupled record, in both lanes, and that sentence of D1 is withdrawn. Before this item each
     lane wrote such an entry with whatever text it held, which in Rust, and in a C11 build with no trace port for a
     row that lends nothing, was none: a restored machine met an event of that name with no data.
   - *The machine's own readers.* A machine whose own readers read the text of every event is the fourth row of
     the table and is not changed: its reader reads the slot, so the coupling writes the text there in every build,
     and such a machine takes a lending row as it takes every delivery that carries its data as text, by the lift.

   **A coupled event with no record.** The coupling is the event's one producer (item 7), and from this item the
   one producer whose delivery is read. An entry of a coupled event that reaches the take with no record came from
   elsewhere: a host or a peer handed the machine text under the event's name, a save an earlier build wrote held
   one, or the call that lent its record returned before the machine's turn reached it (ADR 0124, D5, which
   already calls it a delivery that carries no data of the lend). The take refuses it at the door every delivery
   meets (section 4.2): `error.execution` in its place where the document declares it, its reason saying that the
   event is its link's to raise. Both lanes say one sentence, behind the event's name as they say a reader's
   sentence: "the event is its link's to raise, and this delivery carries no record of its link". The generator
   spells it once (`link_coupling::NO_RECORD_OF_ITS_LINK`); the C11 table of reasons carries it as a row of its own
   (`lift_no_record`, section 8.6 (b)), and the Rust refusal carries the code of a value that is absent, at the
   whole delivery. Item 7 kept such text where it fit the slot and lifted a record out of it. Nothing lifts a
   coupled event's record out of text now, so its reader and the buffer the machine held for each lent byte string
   in every build (`lifted_<event>_<field>`, of the field's bound) are not generated.
   This completes the narrowing item 7 began: text under a coupled event's name is refused whatever its size. The
   machine of the table's fourth row is the exception that row already is: the coupling's own delivery is text
   there, so text under the name is read.

   **What this leaves.** A build with an inbox holds the bounds of a row's lent byte strings in every entry,
   whether or not that link's rows are ever posted: a deployment that drives its links and has other contexts post
   only small events pays them. Item 7 said of a switch by which a build with an inbox declares a link only driven
   that a queue that holds a posted row typed "removes its reason". It does not: it divides that cost by six.
   What removes it is the structure ADR 0111, D2 decided and neither lane has built, a link with an
   `<sce:rx-pool>` whose posted event holds its frame's slot (D4), so that an entry is "a handle and a header, not
   a frame". That is the next step of the receive coupling. A switch is still not added: it would state in a build
   flag what the pool makes unnecessary, and would stay behind as a second way to say it. The C11 lane has built it
   (ADR 0111, amendment of 2026-12-08, "where a C11 entry holds its frame's slot, and where it lets go"): the first
   row of the table above, for a row whose codec lends its byte string.

   **Other lanes.** Rust, the other lane that couples a link, holds this already: its entry is the event with its
   payload, the record a post made (`InboxInput::external_typed`), its byte strings in the bounded type of the
   storage its build chooses, and its text is written beside the record only for a machine whose own readers read
   it; its run trace says a coupled event's data from the record. It owed the two steps that are not about storage,
   the save that leaves a coupled record out and the door that reads no text under a coupled event's name, and
   takes each with the C11 lane's, (b) and (d) below. Its machine whose own readers read the text keeps the lift of
   a coupled event, as the C11 one does, though its coupling posts the record beside the text there: one document
   answers text under the name alike in both lanes. Its build without `std` has no door that refuses (section 4.2),
   and takes a delivery with no record as one that carries no data. Go, Kotlin, Python, Swift, the C++ static
   engine and the Interpreter couple no link. Their entries hold an event's text because every producer they have
   hands them text, which is items 1 to 5 and is right. A lane that comes to couple a link holds the record in its
   queue from the commit that couples it; none owes a step before then.

   **Order.** An entry can hold bytes in its slot only once no reader reads the slot of a coupled event as text, so
   the readers move first, and the steps land in this order. (a) The C11 trace port writes a coupled event's text
   from the record, and neither a post nor a lend writes one for it: the trace port sizes no slot (`C11DataSlot`,
   two sizes and `trace_data`). (b) A save leaves out an entry that holds a coupled record, in C11 and in Rust.
   (c) The C11 entry: the post keeps the bytes, each holder copies what the record says the slot holds, the take
   aims the views, and the slot is sized by the bounds. (d) The door refuses a coupled event with no record, in C11
   and in Rust, and the C11 reader and buffers go. Each step lands with its tests, and (a) and (c) move the
   generated text `a_statechart_receives_a_link_s_rows.rs` holds.

### 9. Signed values are deterministic CBOR

1. **The rule.** From ADR 0085's one domain bump, `sce-trust/event/3`, the bytes a signature covers are the
   deterministic CBOR encoding (RFC 8949 section 4.2.1, core deterministic encoding requirements) of the array
   `[domain, list, event, payload]`: the domain text, the list's name, the event's name, and the payload as a map of
   every field of its schema. The subject bytes (`Signing::subject`) are the same encoding of the payload restricted
   to the fields whose role is not `Change`. The operation bytes (`operation_bytes`, `message.rs:318`) are the
   encoding of `[operation domain, signed message bytes, link]`, with the link as a map of its fields. The length
   prefixes of `part` (`message.rs:380`) go.
2. **The mapping from a type to CBOR.**
   - An unsigned number: major type 0. A signed number: major type 0 when it is zero or more, major type 1 otherwise.
     Shortest head in both (preferred serialization).
   - `float32`, `float64`: major type 7, the shortest of half, single and double precision that holds the value
     exactly (RFC 8949 section 4.2.1 with section 4.1); a NaN is `0xf97e00`.
   - `bool`: `0xf4`, `0xf5`.
   - `enum:E`: **its declared number** (`value=`, ADR 0047), as an integer of `E`'s underlying type. The JSON wire
     spells the name, and a signature over the name would be closer to the text; but an open enum
     (`sce:strict-variants="false"`) holds numbers no variant names, so only the number covers every value, and the
     number is what the underlying type declares for the wire. A revision of an enum adds variants and never
     renumbers one (ADR 0044), so the number is as stable as the name.
   - `string[N]`: major type 3. `bytes[N]`: major type 2, the bytes themselves, not the Latin-1 text JSON carries.
   - `optional<T>`: **`null` (`0xf6`) when absent**, the encoding of `T` when present; the key is always in the map.
     A map's keys are then a function of the schema's revision alone, so a delivery and its rewrite sign alike, and
     an absent value is never confused with a field the sender's revision lacks; `optional<optional<T>>` is refused
     (section 1.5), so `null` is unambiguous.
   - `record:R`: a map of every field of `R`, keys the field ids as text, values by their types; a field a later
     revision of `R` added and a value lacks is encoded as its default, so an older and a newer delivery that mean
     the same sign alike (`message.rs`'s rule today). Keys sorted by the bytes of their encodings.
   - `list<T>[N]`: an array of definite length, elements in order.
   - A key of the delivery that the schema does not declare is not signed, as today.
3. **Vectors** (hexadecimal; each is a test of the encoder):

   | Value | Type | Encoding |
   |---|---|---|
   | 0 | `uint8` | `00` |
   | 500 | `uint32` | `19 01 f4` |
   | 18446744073709551615 | `uint64` | `1b ff ff ff ff ff ff ff ff` |
   | -1 | `int64` | `20` |
   | -500 | `int32` | `39 01 f3` |
   | -9223372036854775808 | `int64` | `3b 7f ff ff ff ff ff ff ff` |
   | 1.5 | `float64` | `f9 3e 00` |
   | 0.1 | `float32` | `fa 3d cc cc cd` |
   | 0.1 | `float64` | `fb 3f b9 99 99 99 99 99 9a` |
   | true | `bool` | `f5` |
   | variant `week`, declared 2 | `enum:E` over `uint8` | `02` |
   | "ab" | `string[8]` | `62 61 62` |
   | 00 ff | `bytes[4]` | `42 00 ff` |
   | absent | `optional<int64>` | `f6` |
   | [] | `list<uint8>[3]` | `80` |
   | [1, 2] | `list<uint8>[3]` | `82 01 02` |
   | [[1], []] | `list<list<uint8>[2]>[2]` | `82 81 01 80` |
   | {id: 1, label: "a"} | record | `a2 62 69 64 01 65 6c 61 62 65 6c 61 61` |
   | {aa: 1, b: 2} | record | `a2 61 62 02 62 61 61 01` (`b` first: its encoding is shorter) |

4. **Where it lands.** This ADR adds the encoder, a function of a value and its type descriptor, in
   `sce-rust-trust`, with the vectors above and a property test: the encoding of a value decodes, by any conforming
   CBOR decoder, to the same value, and re-encoding gives the same bytes. Each Rust schema unit declares its type
   descriptor (`TYPE`), so the trust layer reads a schema's types from the generated unit and its table states only
   each signed event, its author field and its fields' roles, held to the schemas as today. No signed event changes
   here: `sce-trust/event/2` keeps its bytes, and ADR 0085 landing 5 switches the domain and the encoding at once.

### 10. Revisions of a schema unit (ADR 0044)

1. **A field of the first revision** is carried by every delivery; an empty list is `[]`, an absent optional `null`.

   **Amended 2026-12-27: a `<send>` that leaves one out is refused where the document is read.** A receiver refuses a
   delivery that lacks such a field (section 4), so a send that gives it no value fails at each peer each time it runs.
   The build refused that for a composed field alone, as a lowering no backend had, and a send that left out a scalar
   built. It is one fact of the document and has one code, `validation/event-payload-field-missing`, the other half of
   `validation/event-payload-field-unknown`: it names every such field at once, in the schema's order, on the `<send>`.
   An optional field is given by a variable of its type, which holds `null` where it has no value; a field a later
   revision added may be left out (item 2, ADR 0044). A `<raise>` is asked nothing, since it carries no data and reaches
   no peer; an entry of the journal and a revocation are held to their records by their own rules (ADR 0114 D1, ADR
   0116 D6); and under the ECMAScript data model a `<content>` is asked nothing, since what it holds is known when the
   send runs. Held by `sce-build/tests/event_schema_kind.rs` and
   `sce-build/tests/a_send_carries_a_whole_record_as_its_content.rs`.
2. **A list a later revision adds** declares `sce:since="k"` and no `sce:default`; a delivery without it reads the
   empty list, and `defaults_wire` (`schema_revision.rs:144`) writes `[]` for it. `sce:default` on a list is refused
   (`validation/attribute-rule-violated`): the empty list is the only value meaning "the sender said nothing", and the
   language has no literal for any other. An `optional<list<T>>` a later revision adds reads absent, as any optional
   does.
3. **A record inside a field grows by its own schema's revisions.** Each record value is read with its schema's
   defaults, at any depth. ADR 0044's rule (a) judges a record type inside a field by applying the rule to the two
   record schemas, not by their texts, so two builds whose records are revisions of one schema declare one field.
4. **No bound is raised by a later revision.** Rule (a) refuses another bound at any depth, another element, another
   record document or a change of constructor. Raising a bound is safe for the reader and unsafe for an older
   receiver of a newer delivery, so the symmetric rule refuses it. A limit name (`[name=N]`) moves a bound for the
   whole build.

   **Amended 2026-12-06, under the owner's standing rule: deploy judges the schemas of an event two machines exchange by
   this section.** Item 12 of section 15 kept deploy from judging any two revisions of a schema whose field holds a
   list, a record or an optional over either, and parted every such pair at that field, until a build sent such an event
   between machines. A downstream deployment now does: one machine relays a request whose field holds a record
   (`<content expr="_event.data"/>`, section 5.2) to another, the sender importing the request's schema alone and the
   receiver the record's document besides, and deploy refused the pair as two declarations of one record. Deploy now
   judges the two schemas field by field over the whole type grammar (`schema_revision::scoped_divergence`), each read
   in the scope of the document that declares it (section 1.8, amended 2026-12-03), never in the scope of the machine
   that imports it: items 3 and 4 above at any depth, a list by item 12 of section 15, an `optional<T>` by `T` and by
   ADR 0055 section 6, a union as two revisions of one union, a decimal declared alike. Two records are of one schema
   when they declare one event, whatever file each is read from, and are judged at their own revisions; a record of
   another schema, or a revision that drops a field, parts at the field, and the refusal keeps the code
   `mesh/event-schema-mismatch` and names the path inside the record (`Divergence::Within`). A record met again inside
   itself is judged once. A map and a set, refused in an event schema's field until they have a wire form (ADR 0108 D7),
   and a type parameter, which no schema a deployment sends holds (ADR 0166 D6), still part at the field
   (`composed_parting`). Each statechart keeps the record schemas and the enum documents its imports reach, by document
   (`SCXMLModel::record_documents`), from the one walk of its imports that resolves its scope. Held by the unit tests of
   `schema_revision.rs` and by `sce-build/tests/event_schema_kind.rs`.

### 11. Diagnostics

1. **One new code, for the legacy spelling.** A bound written as an attribute is not a refusal in this landing: it
   is read, and the author is told the spelling is superseded and given its rewrite. No existing code states that
   fact. `validation/removed-attribute` is a refusal of an attribute that is gone, with a fix that deletes a key at a
   configuration path; `validation/codec-format-superseded` names a codec document's format. So the landing adds
   **`validation/bound-attribute-superseded`**, stage `validation`, its spec anchor this ADR's section 1.3, with a
   new deterministic fix kind **`move_bound_into_type`** (payload `element`, `attrs[]` the attributes to remove, and
   `type` the `sce:type` that carries the bound, `[name=N]` where a `sce:limit` named it). `sce-codegen
   bound-spelling <document>` prints a document so rewritten, every other byte as written, as `sce-codegen
   codec-format` does for a codec; the landing runs it over every committed document, so the tree carries none.
   - **How it is reported.** Diagnostics carry no severity (SCE_ERROR_CONTRACT.md section 1); a record that does not
     stop the run is emitted with a successful run's manifest and exit 0, as an expression the SCXML rule for an
     unevaluable `cond` obliges a build to accept already is (same section), and `sce-codegen --lint` promotes it to
     fatal. The next revision of the authoring grammar refuses the
     attributes, with the same code and fix.
   - **Where it is registered.** The `DiagnosticCode` variant and the `Fix` variant in
     `sce-build/src/forge/diagnostic.rs`; the code's row in docs/SCE_ACCEPTED_SUBSET.md's appendix, which
     `acceptance_doc_covers_every_code` requires; the generated catalog of SCE_ERROR_CONTRACT.md section 5 and the
     fix's row in section 3.1; a golden of each attribute it reads.
2. **Every other refusal is an existing class of fact**, and the goldens of its sites gain cases:

| Refusal | Code | Stage |
|---|---|---|
| a bound written as an attribute (the legacy spelling; reported, not refused, in this landing) | `validation/bound-attribute-superseded`, fix `move_bound_into_type` | parse |
| a bracket on the outermost type and an attribute that bounds it, on one declaration | `validation/incompatible-attributes` | parse |
| a `string`, `bytes` or `list` with no bound, at any depth, an event schema's top-level field included | `validation/attribute-rule-violated`, naming the place in the type | parse |
| a bound that is not a positive 32-bit integer, or a malformed `[name=N]` | `validation/attribute-rule-violated` | parse |
| a bracket on a type that has no bound (a number, `bool`, an enum, a record, an optional) | `validation/attribute-rule-violated` | parse |
| `optional<optional<T>>` | `validation/invalid-attribute`, with the candidates | parse |
| an alias the document does not import | `validation/invalid-attribute`, with the candidates | parse |
| a type that contains itself | `validation/cross-kind-circular-dependency` | import resolution |
| `sce:default` on a list | `validation/attribute-rule-violated` | parse |
| a composed type on a content-line entry (a CBOR entry holds one since ADR 0101 section 1) | `validation/invalid-attribute`, with the entry types | parse |
| a value sent, forwarded or assigned whole where its type does not fit | `scxml/static-datamodel-rule`, naming the path | check |
| a `<send>` that gives a field every delivery carries no value (amended 2026-12-27) | `validation/event-payload-field-missing`, naming each | check |
| a composed value as an operand, or compared | `expression/unsupported-construct` | check |
| two machines whose fields are not one field | `mesh/event-schema-mismatch` | deploy |
| a position or backend that does not lower a composition yet | `generate/unsupported-feature` | generate |

A run-time refusal is a sentence carried by `error.execution`, not a diagnostic.

### 12. ADR 0042, and why its reason no longer holds

ADR 0042 section 2 announced a register in one event and each further value in another because "an event cannot
carry a list". That limit is gone. What section 2 decides stays: only registers that moved are told, once the change
is whole, to a parent, and only when the list was started with `announce`. ADR 0085 landing 4 changes the telling:
`record_list.register` carries all of a register's live values as one `values` list, bounded by `shared_roster` (a
register holds at most one live value for each member who wrote it at the same time), and `record_list.value` with
its ordinal goes. The constraint behind the old sentence holds in another form, a receiver must be able to hold what
a delivery carries, and the bound in the type meets it. Section 1's third point ("a record is spread over several
fields of one row") is how the list stores what an application writes, and stands.

### 13. Wire surfaces (SCE_WIRE_CONTRACTS.md)

No status flips.

- **Authoring grammar** (`pre-release`). The XSD's patterns for `sce:type` are regular and cannot match a
  recursive grammar, so the type attribute becomes a lexical string of the type alphabet, and the parser judges the
  structure with a diagnostic that names the rule, as the patterns' comments already say of `list<string>`
  (`sce-forge-ext.xsd:131-160`, `275-283`). The comments of `sce:max-size` (`:601`), `sce:max-count` (`:578`),
  `sce:capacity` (`:296-303`) and `sce:limit` say that on a value type each is the legacy spelling of a bracket,
  read with `validation/bound-attribute-superseded`. Two changes are not additive, both allowed while the surface is
  `pre-release` (its policy item 1): an event schema's text or byte string with no bound, valid until now, is
  refused (the five committed documents are migrated in the landing, section 1.4); and the next revision of the
  grammar refuses the legacy attributes.
- **Forge AST export** (`pre-release`). A type is the recursive `ValueType`, its bounds inside it; a number, `bool`
  or enum keeps its bare string, and a bounded type is exported in one shape whichever spelling the document used,
  so the export does not tell a bracket from a legacy attribute.
- **Diagnostics** (`pre-release`). One code and one fix kind are added (section 11), additively.
- **Replay scenario** (`registered`). `Holds::of_schema` types a field by its whole type, so a `null` at any depth is
  judged by the type at that place; the checker and every driver change with it.
- **Scenario set** (`pre-release`). Its refusal of "a list as a payload value" becomes a refusal of a value whose
  shape the machine's schema does not declare.
- `_event.data` has no row; ARCHITECTURE.md's key order and docs/SCE_ACCEPTED_SUBSET.md hold its shape.

### 14. Tests on every lane

Each test fails when the rule it pins is removed; the landing checks each once against a mutant of that rule.

1. **Fixtures** (new, `sce-build/tests/fixtures/static_datamodel/`), every bound in the type:
   - `event_batch_item.scxml`, a record: `id` `uint32`, `amount` `int64`, `label` `string[8]`, `level`
     `enum:SignalLevel`, `due` `optional<int64>`, `blob` `bytes[4]`, and `tags` `list<string[8]>[4]`, so a record
     holds a list;
   - `event_batch.scxml`, `batch.sent`, revision 2: `items` `list<record:Item>[batch_items=3]`; `grid`
     `list<list<uint8>[2]>[2]`; `levels` `list<enum:SignalLevel>[2]`; `maybe` `list<optional<uint16>>[2]`; `spare`
     `optional<list<uint8>[2]>`; `note` `string[4]`; and `late` `list<uint8>[2]` with `sce:since="2"`;
   - `legacy_bound_spelling.scxml`, the same schema as `event_batch_item` written with `sce:max-size` and
     `sce:max-count`: it generates what `event_batch_item` generates, byte for byte, and its check reports one
     `validation/bound-attribute-superseded` for each attribute, with the rewrite that turns it into
     `event_batch_item`'s text;
   - `static_list_payload.scxml`, which takes `batch.sent`, copies `items` whole into `kept`, walks it and each item's
     `tags` in nested `<foreach>`es, reads `grid[i][j]`, `len` at each depth and an optional element, and on
     `batch.echo` sends `batch.sent` to `#_internal` with `<param name="items" expr="kept"/>`, so a list it sent
     returns through its own lift.
2. **The scenario** `scenarios/static_list_payload.json`, expected values derived from the documents: the empty
   lists; the maximal value of every field (every list full at every depth, every text at its bound); one past each
   bound at each depth (`items`, `items/0/tags`, `grid/1`), refused whole with the path; a 9-byte `items/2/tags/0`;
   an element missing `amount`; `null` in `items/1/id` and accepted in `maybe/0` and `items/0/due`; an enum name
   `levels` does not declare; an `amount` past 2^53 as digits; `items` given as an object; an unknown key inside an
   element; a 5-byte top-level `note`; a revision-1 delivery without `late`; the round trip, with the `sent` text in
   canonical key order at every depth; and the order of `[a, b]` kept. It replays on Rust
   (`backends/rust/tests/tests/static_scenarios.rs`, `backends/rust/scenarios/src/machines.rs`), Kotlin
   (`StaticScenarioTest.kt`), Python (`test_static_scenarios.py`), Go (`static_scenarios_test.go`), C11
   (`test_static_scalars.c`), Swift (`StaticDatamodelTests`, `Replay.swift`) and the Interpreter
   (`AStaticDatamodelRunsLoweredUnderTheInterpreterTest.cpp`); C++ derives its suite from the directory. Eight lanes.
3. **Each runtime's reader and writer**: each constructor at depths 1, 2 and 3; the bound refused before the element
   past it is decoded; the path in every refusal; a maximal value written at exactly `J` bytes.
4. **`sce-build`**: a golden for each refusal of section 11; the size calculus per constructor and per composition
   against the table of section 2.1, and tight against a maximal value (section 2.3);
   `a_schema_unit_names_its_event_revision_and_bounds.rs` gains the outer bounds and `DATA_MAX_LEN`;
   `a_send_is_held_to_the_schema_its_receiver_reads.rs` gains "fits" at each depth; the queue bound proves nested
   `<foreach>`es that raise; a C11 machine's `<SM>_DATA_LEN` equals the largest of its inputs, a machine that takes
   an event with no schema keeps no slot for its data, and a build that defines `SCE_MAX_DATA_LEN` stops at the
   `#error`; an event schema with an unbounded text, at the top level and nested, is refused at the place in the
   type; a bracket and an attribute on one declaration are refused even when they agree; `sce-codegen
   bound-spelling` rewrites each legacy attribute and its `sce:limit`, and a document so rewritten checks with no
   record and generates the same bytes; `--lint` turns the legacy record into a refusal.
5. **The CBOR encoder** (`sce-rust-trust`): every vector of section 9.3; preferred serialization of every integer and
   length boundary (23/24, 255/256, 65535/65536, 2^32 - 1/2^32); key order by encoding; a property test of decode
   and re-encode; `C` of a maximal value equal to its encoding's length.
6. **Mutation casefiles** under `sce-build/tests/mutations`: each lift's count comparison, the inner text bound, the
   "fits" comparison of bounds, the slot computation, and the CBOR key order and head length.

*As landed (amended 2026-11-16).* The scenario of item 2 is `scenarios/static_composed_payload.json`, over the
machine `static_composed_payload` in place of `static_list_payload`: the latter's `kept` is a list of records that
hold a list, a place no lowering holds (section 7.3; docs/adr/0087 holds such a record only as
`optional<record:R>`), so its machine is refused on every lane and a scenario of it would replay nowhere. The
replay types a composed payload by walking its schema's type in the statechart's scope (`MachineFacts::of`,
`sce-build/src/scenario_replay.rs`), as it types a schema of entries by `Holds::of_schema`, and every driver
delivers a step's data as its JSON text, so the scenario is replayed on the seven lanes and the Interpreter by the
drivers item 2 names (C++ by the suite the build makes from the directory). It holds the empty lists, every list
full at every depth with every text at its bound, one past each bound at each depth (`items`, `items/1/tags`,
`grid/1`, `items/2/tags/0`, the top-level `note` and `late`), an element without `amount`, a variant `levels`
does not declare, `items` given as an object, `null` read in `maybe/0` and a present `due`, a key a record does
not declare stepped over, a delivery of the first revision without `late`, and the order of a list kept. Three
cases of item 2 are not stated, each for a reason of the format or of a lane: a `null` where the type is not
optional, which the format itself refuses (`null-not-optional`), left to each runtime's reader tests (item 3); an
`amount` past 2^53, which the Interpreter's data model refuses where a generated machine reads it (docs/SCE_ACCEPTED_SUBSET.md,
"It runs once lowered"), so no one answer holds on every lane; and the round trip of a sent text, which
`static_composed_payload` does not send and each lane's own test of `static_composed_send` holds. Each lane
also runs section 6 in a harness of its own over `static_composed_payload` and `static_composed_send`, the list
docs/SCE_ACCEPTED_SUBSET.md keeps beside "Which backend lowers a composed value". The walk and Rust's spelling are held by
`a_composed_value_is_walked_once_per_constructor.cases`, C11's by `a_c11_machine_reads_and_sends_a_composed_value.cases`,
and every other lane's spelling by a casefile of its own (`a_<lane>_machine_spells_each_composed_constructor.cases`
for Go, Kotlin, Python, Swift and C++, `an_interpreter_lowering_spells_each_composed_constructor.cases`), each case
taking away one list bound, one text bound, one lower count, one revision's defaults or one copy. The Interpreter's
door is held where it runs (`a_static_interpreter_composed_payload_is_read_at_any_depth_ctest.cases`). A C++ machine
holds each bound twice, in the reader's bound and in the bounded type the reader fills, which reads at most the
smaller (section 7.4), so a mutant of either alone does not change what the machine does, and the C++ casefile judges
the spelling's own tests.

### 15. A list states its lower count (amended 2026-11-06, answer H)

1. **Why.** Every bound is written in the type (section 1.2), and until this amendment a list's bound was its most
   elements only. The answer schema a build writes from `list<T>[n]` (ADR 0087 section 1.1) carries `maxItems` and
   no `minItems`, so a grammar-constrained decoder may write `[]` for a list the application needs filled. Measured
   on 2026-11-06, a Gemma 4 model under constrained decoding answered an empty list in 32 of 45 cases of a list that
   must hold at least 3, and in 36 of 55 cases of one that must hold at least 1. Constrained decoding distorts a
   model's distribution toward the grammar's shortest path (Park, Wang, Berg-Kirkpatrick, Polikarpova and
   D'Antoni, "Grammar-Aligned Decoding", 2024); the textbook remedy is to take that path out of the grammar, and the
   grammar is folded from the type, so the path is taken out of the type, the single source. ASN.1 writes the same
   fact in the same place: `SEQUENCE (SIZE (1..N)) OF T` (ITU-T X.680, its size-constraint clause), and CDDL as the
   occurrence `m*n` (RFC 8610 section 3.2).
2. **The notation.** `list<T>[M..B]` is a list of at least `M` and at most `B` elements, `0 <= M <= B`, the lower
   count written before `..` in the one bracket the bound already stands in. `list<T>[B]` stays and means
   `list<T>[0..B]`; a lower count of zero is not printed, so `list<T>[0..8]` and `list<T>[8]` are one type and one
   text, `list<T>[8]`. A named bound pairs with a lower count as `[M..name=N]`: the name moves the upper bound only
   (ADR 0050), and the lower count is a literal of the type, which no build moves. A build whose `--limit name=N`
   puts `N` below `M` would give the type no value, and is refused where the type is read, as `M` past a written
   bound is. Refused:
   - `M` past the bound (`list<uint8>[4..3]`, or `[3..name=8]` under `--limit name=2`):
     `validation/lower-count-past-bound`;
   - a lower count that is not a whole number of zero or more (`[-1..3]`, `[..3]`, `[3..]`): the malformed-bound
     class of section 11, `validation/attribute-rule-violated`;
   - a lower count on a type that is not a list, and on a list where nothing reads the count (item 7, item 8):
     `validation/lower-count-misplaced`.

   **Texts and byte strings take none.** Their bracket counts bytes, and a lower bound in bytes is not trivially
   symmetric with the upper one: JSON Schema's `minLength` counts characters, so a text of at least `M` bytes is no
   `minLength` the schema could state (a character takes one to four bytes); its GBNF grammar would need a chain
   that counts from below; and the lift would need a code of its own for a text too short. None of the grounds above
   measured a text. `string[1..8]` and `bytes[0..4]` are refused, and the legacy attribute `sce:max-count`, which
   states no lower count, stays a synonym of the upper bound alone: a list with a lower count is written in the
   bracket.
3. **The model.** `Bound` gains `min`, the fewest elements, 0 where none is stated (and on every text and byte
   string). Two types are equal only when their lower counts are, and the forge-AST export writes `"min"` beside
   `"max"` in a list's object when it is past zero and leaves it out otherwise, so every export written before this
   amendment is unchanged.
4. **The size calculus is unchanged.** The largest value of `list<T>[M..B]` is a full list, so `J` and `C` read `B`
   alone, and so do C11's layout and Rust's `BoundedList<T, N>`.
5. **Where a delivery is read (section 4).** A list with fewer than `M` elements is refused where it is read, at
   any depth, the delivery whole and `error.execution` raised once, as a list past its bound is: the elements are
   counted before any is decoded, the count judged after the upper bound, and the reason names the path:
   `'items' holds 0 elements, fewer than the 3 its type declares`. Each runtime's list reader takes the lower count
   beside the bound: Rust `PayloadValue::list_within`, Go `ReadListWithin`, Kotlin `Value.listWithin`, Python
   `ListOf(..., least=M)`, C++ `readListWithin`, Swift `list(least:bound:)`, C11 `sce_payload_list_open_within`,
   and the Interpreter's descriptor `{list: T, max: B, min: M}`; each reader of a list that states none reads it as
   it did.
6. **Where a value is written (section 5).** "Fits" gains the lower count: `list<S>[a..b]` fits `list<T>[c..d]`
   when `S` fits `T`, `b <= d` and `a >= c`. A copy, an assignment or a forward takes only a value that fits, so
   none of them checks a count at run time. A send is the one place a value may be written whose lower count the
   build does not prove: a variable filled by appends fits a field but for its lower count (item 7). Its send checks
   the count at run time before it encodes, and refuses the event with `error.execution` naming the path, the
   sentence of item 5. That is hybrid type checking: what the build can decide it decides, and what it cannot is
   checked where the value crosses (Flanagan, "Hybrid Type Checking", POPL 2006). A host's injected value is checked
   where it is made, beside its upper bound (section 5.4): Kotlin `ValueBounds.listWithin` in `init`, Python
   `check_value` in `__post_init__`, the generated check of Go (`CheckListWithin`), C++
   (`EventPayloadBounds::listWithin`) and Swift (`checkList(least:bound:)`), Rust's `check_count`, and C11's
   `<name>_holds_at_least` beside `<name>_within` (one C11 layout serves a bound of every lower count). The lower count
   is not held in a Rust type, against the grain of section 7.4: a type with a lower count has no empty value, and
   every list a machine builds passes through counts below it, one append at a time, so the type that holds a list
   while it is built cannot be the type that states the count. Section 7.4's reason holds for the upper bound, which
   no append may pass; the lower count is held at the two crossings, where a value is read and where it is written
   whole, on Rust as on every other lane.
7. **A variable and an algorithm's slot state no lower count.** Each starts empty and is filled an element at a
   time (docs/adr/0076, `<sce:append>`), so a lower count in its own type, at any depth, would be broken by every
   value it holds before it is full, and is refused (`validation/lower-count-misplaced`). A record's schema may
   state one in its fields: a value of a record enters a place whole (a lift, a copy of a payload's record, a
   forward), never built. A copy of a list that states a lower count into a variable that states none fits.
8. **A list a later revision adds states none.** A delivery that lacks it reads the empty list (section 10.2), which
   a lower count would refuse, so such a list is refused with one (`validation/lower-count-misplaced`). An
   `optional<list<T>[M..B]>` a later revision adds reads absent, and may state one.
9. **JSON Schema.** `S(list<T>[M..B])` writes `"minItems": M` when `M` is past zero, between `items` and `maxItems`
   in the one keyword order (ADR 0087 section 1.1, item 2): `{"type":"array","items":S(T),"minItems":3,
   "maxItems":8}`. `schemas/sce-payload-schema.v1.schema.json` admits it, an integer of at least 1, beside
   `maxItems`, and states the keyword order with it.
10. **GBNF.** A list that states a lower count writes its required elements as a chain, as every bound of the
    grammar is written (ADR 0087's `GbnfRules`: llama.cpp makes a repetition past 2000 unbounded, so no bound is a
    repetition `{m,n}`). With `X` the rule of an element, `G(list<T>[M..B])` for `M >= 1` is
    `"[" X X-least-(M-1) X-tail-(B-M) "]"`, where `X-least-k ::= "," X X-least-(k-1)` and `X-least-1 ::= "," X`,
    and a term whose index is zero is left out: exactly the language of `"[" X ( "," X ){M-1,B-1} "]"`. For `M = 0`
    the rule is unchanged. The empty list is then no sentence of the grammar of a list that needs one element, and
    the shortest path of the grammar holds `M` elements.
11. **The lift (ADR 0087 section 2.3).** A fourteenth refusal code, `tooFew`, number 14: a list short of its lower
    count. Its pointer is the list, and its `bound` is the lower count `M` in elements, as `tooMany`'s is the upper
    bound. `sce:std/lift/refusal_code.scxml` gains the variant; every runtime's code carries it, and its reader
    raises it where item 5 refuses. The reference harness's own code enum repeats the lift's codes by number
    (`enum_harness_code.scxml`), so it repeats `tooFew` at 14 and moves its own `notOffered` from 14 to 15. The
    outcome class table (`tests/host_features/model_outcome_classes.json`) names `tooFew` deferred beside `tooMany`
    until a schema a lift reads holds a list (ADR 0087, "Landing order", item 8).
12. **Revisions (section 10, ADR 0044).** Lowering a list's lower count is a widening, as `T` to `optional<T>` is
    (ADR 0055 section 6): every value of `[a..n]` is a value of `[c..n]` when `c <= a`, so a delivery an older
    sender wrote reads in a newer receiver. Two schemas of one event are revisions of one when, beside the rule of
    section 10, each list both declare has one element type and one bound, and the later revision's lower count is
    at most the earlier's; two schemas of one revision state one lower count. A newer sender's shorter list reaching
    a receiver built before the lowering is refused there (`tooFew`, `error.execution`), as a newer sender's `null`
    is, and a deployment that lowers a count upgrades the receivers first. Raising a lower count is not a revision:
    a value an older sender wrote may then be refused, so the two schemas part at the field, as at any other change
    of its type (section 10.4). No marker such as `sce:optional-since` is needed: the revisions' own numbers order
    the two, and nothing reads a value as of an earlier revision's count (a saved state names a list by its element
    and upper bound). The rule is `schema_revision::list_count_revises`, and deploy judges two revisions of a schema
    that holds a list by it, at any depth, since a build sends such an event between machines (section 10, amended
    2026-12-06).
13. **Diagnostics (section 11).** Two codes, stage `validation`, each anchored to this section:
    - **`validation/lower-count-past-bound`**: the lower count is past the bound, as written or after `--limit`,
      so the type has no value. No fix: swapping the two numbers changes what the type says, and which of them to
      lower is the author's choice.
    - **`validation/lower-count-misplaced`**: a lower count where nothing reads it: on a string or bytes, in a
      variable's or an algorithm slot's type, on a list a later revision adds. Fix `replace_with`, the type with
      every lower count removed: the one type that keeps everything else the declaration says, and the edit is no
      choice.
    The codes stand in docs/SCE_ACCEPTED_SUBSET.md's appendix (`acceptance_doc_covers_every_code`), in the generated
    catalog of SCE_ERROR_CONTRACT.md section 5 and in `schemas/sce-diagnostic.v1.schema.json`.
14. **Wire surfaces (section 13).** No status flips, and every change is additive. Authoring grammar
    (`pre-release`): `[M..B]` was refused as a malformed bound and is read now; the XSD's type alphabet already holds
    `.`, and its comment states the grammar. Forge AST (`pre-release`): the optional `min`. Diagnostics
    (`pre-release`): two codes, one existing fix kind. Payload schema (`pre-release`): the optional `minItems`.
15. **Tests.** `value_type.rs`: the notation read, printed and refused (each refusal of item 2, the limit that
    passes the lower count), the export of `min`, "fits" with a lower count against the set of values each type
    holds, the JSON Schema's `minItems` and the GBNF chain, each against the recognizer; `payload_schema.rs`: the
    fixture `sce-build/tests/fixtures/payload_schema/answer_counted.scxml`, whose smallest value holds each lower
    count and whose value one short of a count both forms refuse; `schema_revision.rs`: lowering is a revision,
    raising and a changed bound are not; each runtime's reader refuses one short with `tooFew`, its pointer and
    bound, on the shared table `tests/json_text/payload_refusal.json`, which gains `min` in its type descriptor;
    each writer's check refuses one short; the parser refuses each misplaced count; the goldens of the two codes.
16. **The model (added 2027-01-02).** The model of a `sce-static` document holds such a list between its two counts,
    and holds a send to the count the place does not prove, item 6's check (ADR 0156, D17).

### 16. No collection is unbounded, and the deployment chooses where each keeps its elements (amended 2026-11-28, accepted 2026-11-29)

A downstream consumer moving a protocol stack's logic into SCE documents asked that this be one rule, stated once:
there is no unbounded collection. Every list, map, set, queue, log and buffer has a bound in its type; where it keeps
its elements is the deployment's choice, fixed storage on a microcontroller and storage that grows as it is used on an
application processor, where the bound is a quota; reaching the bound is refused and counted; what an application
processor calls unbounded is a declared large bound; one document serves both; and the model of a document is finite
on every deployment. Section 1 says the first of these for every value type, and the record of each kind says it for
its own. Read kind by kind (16.2), the rule held for most and not for all. This section states the rule (16.1),
confirms it where it held, and closes it where it did not (16.3 to 16.7).

Accepted on 2026-11-29 under the owner's standing rule, with every amendment of the independent review ("Amended on
acceptance", 16.10). Two of its decisions overturn what the owner admitted before, and the main session accepted them
under the owner's delegation of 2026-11-29: the withdrawal of the unbounded `segmented` queue (16.5), which the
admission of 2026-09-30 named "bounded, unbounded and no-alloc" (`SCE_FORGE.md` §10, "Application: 2026-09-30
`queue`"), so that its word "unbounded" now reads "grown to a declared bound"; and the bound of the engine's inbox on
the lanes that held it unbounded (16.7).

#### 16.1 The rule

1. **A bound is part of the type of every collection.** A value type states it in its bracket (section 1.2; ADR 0108
   D1 for a map and a set). A kind states it in its document, as a constant or by a key of the deployment: a queue's
   `capacity` (RFC §synth-5-P), a log's `<sce:retention>` (ADR 0062). A reference to bytes held elsewhere states the
   most bytes it names (ADR 0153 D7). A storing form of a codec's field states what it holds, its bound or the
   deployment's capacity (ADR 0077 section 7; 16.4). A collection with no bound is no type of the language (section
   1.4) and no document of a kind. A bound may be named (`[name=N]`, ADR 0050), so a deployment moves it with
   `--limit` and the document stays one text.
2. **The deployment chooses the storage, and the document never does.** There are three storages, named so in every
   place this section speaks of one. **Fixed**: the bound reserved in the value or in the machine that holds it (Rust's
   marker `Inline`). **Lent**: a run of memory a host lends for the collection's life, its length a run-time value
   under the bound and refused past it (ADR 0154 D1, ADR 0157 D3, ADR 0111 D4; Rust's `Lent` and `LentIndexed`).
   **Grown**: allocated as the collection fills, and never past the bound (Rust's marker `Heap`). A machine of
   `platform.class: mcu` holds every collection fixed or lent, and holds it so because the lanes the build generates for
   that class are Rust and C11 alone (`KindClass::McuClass`, `sce-build/src/forge/codegen_matrix.rs`). A machine of
   `platform.class: ap` may hold any of them grown. A deployment may name the storage of one variable of a machine,
   `machines.<m>.variables.<variable>.storage`, `fixed` or `grown`, over its class's (16.3, item 2); `grown` is refused
   on an `mcu` machine. C11 has fixed and lent storage alone (ADR 0110), so a C11 machine deployed on an application
   processor reserves the declared bound of each collection whole, as it does on a microcontroller: the residue of a
   lane with no heap, which a list, a text or a byte string lent to it would narrow (16.3, item 4). The lanes of a
   host with a heap grow (ADR 0108 D4, "Storage"): Kotlin, Go, Python, Swift and the Interpreter. C++ was counted
   among them; since 2026-12-26 its bounded types hold their elements in place, and grow only where the deployment
   names it (16.12).
3. **The bound is a quota, the same on every storage.** At its bound a collection answers what its type says it
   answers there, on every storage, and never holds more. A map's put answers `full` (ADR 0108 D4). A statechart's
   append raises `error.execution`, or writes `full`, `dropped` or `evicted` into the outcome it names (ADR 0157
   D4). An algorithm's append fails the algorithm with its capacity failure (16.4). A queue hands the value back as
   `Full`, `Dropped` or `Evicted` and counts its losses in `lost` (ADR 0157 D1). A log forgets its oldest entry and
   tells each reader that fell behind how many it missed (ADR 0062). A store of a text or a byte string past its bound
   is refused whole as `error.execution`, and the block ends (section 5, ADR 0133). A storing decode past its capacity
   answers `CapacityExceeded` (ADR 0077 section 7). An inbox past its capacity refuses the post as `full` (ADR 0147
   D1; 16.7). An upload past a blob's bound is refused at the byte that passes it (ADR 0153 D2). Each answer is a value
   or an event its reader reads, so it is counted, by the document in a variable of its own, which the snapshot and the
   saved state carry, or by the host where the host is the reader. A storage decides where the elements live and never
   how many there may be, so one saved state means one thing on every storage (section 7.4; ADR 0108, Alternatives
   rejected, 1).
4. **What an application processor calls unbounded is a declared large bound.** Its tables are bounded by a number its
   deployment chooses (ADR 0108 D4's `[ap_max_faces=4096]`), and a limit read at start is a value of the machine at
   most that bound (ADR 0108 D4, ADR 0111 D4, ADR 0157 D4's `limit`). In grown storage a large bound costs what is
   held, not what is allowed.
5. **One document serves both.** Nothing in a document names a storage, so the document a microcontroller runs in
   fixed storage is the one an application processor runs in grown storage, under the same names of its bounds and
   numbers of its own.
6. **The model is finite on every deployment.** A document's model holds values and never storage (ADR 0115 D7), the
   numbers of a build are constants of its module, and a value of a type with a bound is one of finitely many. So the
   model of one document is finite under every deployment's numbers, and the storage a deployment chose changes
   nothing in it. An exploration may run a named bound at a number smaller than any deployment's, since each named
   bound is a constant of the module (ADR 0115 D7), and its verdict states the numbers it ran at; it holds for every
   number only where ADR 0156 D5's conditions or a proof (ADR 0156 D9) say so.
7. **A deployment may state its memory, and is then held to it.** Memory that a grown collection has not yet been
   given lies below the model. `platform.memory_budget`, optional, is the most bytes a machine's collections may hold:
   where a deployment states it, the build sums, per instance of each machine, every collection's bound times the size
   of its slot, the inbox's included, and refuses a deployment whose sum passes it
   (`deploy/memory-budget-exceeded`, naming the machine, the sum, the budget and the largest terms). Where a
   deployment states none, a deployment that grows promises the memory of its declared bounds, and an allocator that
   fails short of a bound is a failure of the host, named with every verdict as an assumption (ADR 0156 D1, item 4).
8. **A collection may bound the sum of its elements' bytes.** A list or a map whose elements hold texts or byte
   strings may state, beside its count, the most bytes those texts and byte strings hold together, at any depth:
   `list<record:Reply>[64, total=reply_bytes=16384]`, `map<K, V>[B, total=name=N]`. The total is a bound of the
   type, a named one like any other, because it decides which values exist and so what a saved state means; it is
   not a property of the storage, which never changes what a collection holds (item 3). Reaching it is the
   collection's full, answered as its count's full is: a put's `full`, an append's `error.execution` or outcome
   `full`. Its fixed storage is then a pool, one run of the total's bytes that the elements' texts and byte strings are
   drawn from, beside the slots of the count, so a microcontroller reserves the total and not the count times the
   largest element (an arena with a quota: Hanson, "Fast allocation and deallocation of memory based on object
   lifetimes", Software: Practice and Experience 20(1), 1990). A total no smaller than the count times the largest
   element's bytes states nothing and is refused (`validation/attribute-rule-violated`).

#### 16.2 Each kind, read against the rule

| Collection | Its bound | Its storage | At its bound | Held |
|---|---|---|---|---|
| `list<T>[M..B]`: a variable, a field, a payload | section 1 | C11 fixed (section 7.1); a heap lane grows; Rust chosen by the build's `alloc` feature (section 7.4) | `error.execution`, or ADR 0157 D4's outcome | not on Rust (16.3) |
| an algorithm's list local, return and destination (`SCE_FORGE.md` §4.12) | the type's | C11 fixed, or the caller's (ADR 0082); Rust `SceOwnedList`, `HeapList` under `alloc`, whose `N` is advisory; C++ `push_back`, Go `append` and the Python, Kotlin and Swift appends | the bounded lanes fail; the others grow past it (`ListSpelling::push`, `sce-build/src/forge/generator.rs`: "fallible on the bounded backends and grows the others") | no (16.4) |
| `string[B]`, `bytes[B]` | section 1.4 | as a list | refused whole, `error.execution` (section 5) | not on Rust (16.3) |
| a codec's owned list, text or byte string with no bound and no capacity (ADR 0077 section 7) | none | Rust's `GrowBytes`, `GrowStr` and `GrowVec` (`backends/rust/forge-runtime/src/storage.rs`), "for a field of any bound"; C11 refuses it | none | no (16.4) |
| `map<K, V>[B]`, `set<K>[B]` | ADR 0108 D1 | C11 fixed; a heap lane grows; Rust's parameter: `Inline`, `Heap`, `Linear` (ADR 0108 D4), `Lent`, `LentIndexed` (ADR 0154) | `full` (ADR 0108 D4) | the type yes; a generated Rust machine's own map takes `DefaultMapStorage`, which the build's `alloc` feature chooses (16.3) |
| `queue` with `<sce:bounded>` | `capacity`, a constant or a key of the deployment (RFC §synth-5-P); `c` under it at run time (ADR 0111 D4) | its own `capacity` slots, or `slots_for(c)` its caller lends (ADR 0157 D3) | `Full`, `Dropped`, `Evicted` and `lost` (ADR 0157 D1) | yes, but none grows (16.5) |
| `queue` with `<sce:segmented>` | none: "the injected allocator" bounds it (RFC §synth-5-P) | grown, chosen by the document; refused on an `mcu` machine (`queue/segmented-needs-alloc`) | nothing short of the allocator | no (16.5) |
| `queue` with `<sce:intrusive>` | none the document states: the length of the array of nodes its caller holds, under the `u32` index (ADR 0088) | the caller's nodes | a push cannot fail | no (16.5) |
| `broadcast-log` | `<sce:retention>`, a constant or a key of the deployment (ADR 0062) | fixed on every lane, `retention + 1` slots | forgets its oldest; `Lagged` to a reader that fell behind (ADR 0062) | yes (16.6) |
| the engine's inbox (ADR 0084) | C11's and Rust's bare-metal: the deployment's; C++, Go, Python and Rust with `std`: none (`sce/include/core/EngineInbox.h`, an LSCQ) | fixed where bounded; grown where not | `full` where bounded (ADR 0147 D1) | not on the hosted lanes (16.7) |
| a blob's reference, `record:BlobRef` | `sce:max-size` with `sce:limit` (ADR 0153 D7) | the host's store | refused at the byte that passes it (ADR 0153 D2) | yes |
| a view's result and each nest | a declared bound (ADR 0151 D2, D8) | derived and not saved (ADR 0151 D4) | cut in its order, with `total` (ADR 0151 D2) | yes |

#### 16.3 Lists, texts, byte strings and maps on Rust: every type names its storage, and the deployment chooses it

**What did not hold.** Section 7.4 holds a list, a text and a byte string in `BoundedList<T, N>`, `SceString<N>` and
`SceBytes<N>`, whose storage the leaf crate's `alloc` feature chooses (`BoundedListStorage` and `SceStringStorage`
in `backends/rust/portable-bytes/src/lib.rs`). ADR 0108 D4 (amended 2026-11-21) found that place wrong for a map:
Cargo turns a feature on for every crate of a build once one crate asks for it, so as soon as one crate of a build has
an allocator, every list of the build grows on the heap, and a machine of fixed memory cannot keep its lists in fixed
storage beside a machine with a heap in one build. The same amendment left a type that names no storage, a generated
machine's own map variables among them, in `DefaultMapStorage`, which that feature chooses too. Beside them stand two
more families a feature chooses between, `InlineList`, `HeapList` and `SceOwnedList`, and `InlineStr` and `HeapStr`.
None of it is the deployment's choice.

**Decision.**

1. **One family per collection, its storage a type parameter with no default.** `BoundedList<T, N, S>`,
   `SceString<N, S>` and `SceBytes<N, S>`, and a schema unit's record that holds any of them (`<Schema>Payload<S>`),
   take the storage as `BoundedMap<K, V, N, S>` does, over the map's markers: `Inline` for fixed storage and `Heap`
   for grown storage, so one family of markers serves every collection and a deployment's choice is one marker.
   `InlineList`, `HeapList` and `SceOwnedList` fold into `BoundedList`, and `InlineStr` and `HeapStr` into
   `SceString`. No type has a default storage: `DefaultMapStorage`, `SceOwnedList`'s choice and the feature-chosen
   storages of `BoundedList` and `SceString` retire, and a type names its storage wherever it is written.
2. **The generator names the storage of every collection a Rust machine holds** (a variable, a record's field, a
   payload's place, at any depth, and each map, a `Linear` one included) from the deployment of the machine it
   generates: `Inline` for a machine of `platform.class: mcu` and `Heap` for one of `ap`, or what
   `machines.<m>.variables.<variable>.storage` names for that variable and everything it holds. A machine generated
   with no deployment names `Inline`, which every target holds; a machine a build script generates without naming a
   class is generated for its target's class, and no value a machine holds whole in a frame may pass its stack budget
   (16.11, amended 2026-12-22). A value's storage changes nothing any of its operations
   answers (16.1, item 3), which is why it may follow the class.
3. **Equality, widening and a conversion at one bound.** Two values of one type are equal when their elements are,
   whatever their storages, as a map's equality is (ADR 0108 D4). A widening converts to a larger bound whatever the
   storages (section 7.4). Beside it, a value converts to the same bound in another storage, and the conversion cannot
   fail, since both hold at most `N` (`From`, with no check). One schema unit used in one build by a machine of each
   class is `<Schema>Payload<Inline>` in one and `<Schema>Payload<Heap>` in the other; the generated adapter of the
   receiving machine applies the conversion where a value crosses between them, at the door a post enters (ADR 0084)
   and at a link's event (ADR 0111 D2), so no host converts by hand.
4. **A run lent to a list, a text or a byte string is not added here.** No host lends one yet, and it is the
   parameter's next storage when one does, on Rust and on C11, whose residue on an application processor it would
   narrow (16.1, item 2), as ADR 0154 D2 adds a slot's generation where its use is. An algorithm's
   list in storage its caller holds is ADR 0082's already.

#### 16.4 An algorithm's lists and a codec's owned fields are held to their bounds on every lane

**What did not hold.** An algorithm's list local, return and destination declare a bound (`SCE_FORGE.md` §4.12), and
the bounded lanes refuse past it; the others grow past it. Rust's `SceOwnedList` is `HeapList` under `alloc`, whose
`N` is advisory and whose push never fails; C++ `push_back`, Go `append` and the Python, Kotlin and Swift appends
check nothing. And a codec's field that states no bound and is given no capacity has an owned form in Rust's growable
profiles, `GrowBytes`, `GrowStr` and `GrowVec`, "for a field of any bound" (ADR 0077 section 7).

**Decision.**

1. **Every lane's algorithm append checks the bound.** An append to an algorithm's list checks `len < N` first and, past
   it, answers the algorithm's capacity failure, the failure the bounded lanes answer now; `ListSpelling::push` prints
   that check on every lane. `HeapList`'s push refuses past `N` (and it folds into `BoundedList`, 16.3), so no Rust
   list holds more than its bound on any storage.
   *Amended 2026-12-27.* A statechart that assigns such a list to a variable counts it no more. The count
   (`StaticTarget::list_within` and `state_list_within`) was written while lists grew past their bound; since this
   decision the list is within the return's bound, and a return's bound above the variable's is refused where the
   document is built. `a_list_a_call_gave_back_is_within_its_bound_because_the_calls_signature_is`
   (`sce-build/tests/a_static_machine_hands_algorithms_the_state_it_holds.rs`) holds both on every lane: a lane whose
   append stops refusing owes the count again.
2. **A codec's owned field holds what it states.** A storing form of a field takes its capacity from the deployment
   and, with none, the field's bound (ADR 0077 section 7, unchanged). A field with neither has no storing form on any
   lane: it is read as a view of the receive buffer, which holds it whole, and a storing form of it is refused at
   generation, naming the field, as C11 refuses it today. `GrowBytes`, `GrowStr` and `GrowVec` retire, and ADR 0077
   section 7's "its owned form takes growable profiles only" is amended to this. A heap node that keeps such a field
   states a capacity for it, a declared large bound (16.1, item 4).

#### 16.5 Queues: each states its bound, and the deployment says whether its slots are fixed or grown

**What did not hold.** `<sce:segmented>` states no bound and is the document's choice, refused on an `mcu` machine,
so a document that holds one serves no microcontroller. `<sce:intrusive>` holds at most as many nodes as the array
its caller lends, a length no document states, under the `u32` index alone. And no queue whose bound is stated grows
as it is used.

**Why withdrawal is the textbook answer.** A bound, a full policy and a progress guarantee belong to the abstract data
type; whether its slots are one array or a list of segments is its representation, hidden behind it (Liskov and
Zilles, "Programming with abstract data types", SIGPLAN Notices 9(4), 1974; Parnas, "On the criteria to be used in
decomposing systems into modules", CACM 15(12), 1972). ADR 0108 split a map the same way. So the document states the
type and the deployment chooses the representation; segmentation survives as grown storage.

**Decision.**

1. **One statement of the bound.** `<sce:bounded capacity="N"/>`, or `source="deploy"` with its key, is the bound of
   every queue that keeps its elements in slots, and a queue's run-time capacity `c` stays under it (ADR 0111 D4).
2. **The slots are the deployment's.** `machines.<m>.queues.<queue>.storage` in the deployment, beside the same
   table's `min_wrap_ops` (`sce-build/src/mesh/deploy.rs`), is `fixed` or `grown`. `fixed`, the default and today's
   queue, holds its own `capacity` slots or is made over `slots_for(c)` slots its caller lends, which its host chooses
   where it makes the queue (ADR 0157 D3). `grown` allocates its slots in segments of
   `machines.<m>.queues.<queue>.segment` as the queue fills and frees them as it drains, never holding more than `c`
   elements, with `machines.<m>.queues.<queue>.allocator_progress`, the progress of the allocator the host injects,
   which `<sce:segmented allocator-progress>` stated until now. A grown queue's push gives the lesser of its row's
   progress and `allocator_progress` (RFC §synth-5-P, "Segmented push"). The default is `fixed`, and not the class's:
   a queue's storage decides which row of ADR 0157 D2's selection serves it, and so what progress it can give, so the
   deployment names it rather than inheriting it.
3. **What grown storage refuses.** `grown` on a machine of `platform.class: mcu` is refused at the deploy stage as
   `queue/grown-needs-alloc`, a new code that replaces `queue/segmented-needs-alloc`, which names an element this
   section withdraws. `grown` with a side in an interrupt handler is refused as `queue/alloc-in-isr`, as
   `<sce:segmented>` is today.
4. **The rows of grown storage.** The sequential ring and the locked ring are ADR 0157 D1's table itself, with no step
   of their own (ADR 0157 D5, item 2), and keep it over slots that grow, since the slots are moved only by the party
   that holds the queue, its one context or its lock. They serve `grown` now, at `exact` fullness. The linked Lamport
   rings and LSCQ, which RFC §synth-5-P's selection gives `<sce:segmented>`, are unbounded as published; holding
   either to `c` needs an occupancy count its producers and consumers share, a changed algorithm, so each held to `c`
   is a candidate under ADR 0157 D3 ("What a row is") and serves no document until its verification (ADR 0157 D5, item
   6) promotes it. **The progress this costs:** until then a `shared` grown queue is `blocking`, and one whose
   declared progress only those rows could reach is refused by `queue/progress-unreachable`, whose fix names `fixed`
   storage or `blocking`. A queue that must be lock-free on an application processor keeps `fixed` storage, where the
   Lamport ring and SCQ serve it as today.
5. **The runtimes stay as the candidates' bodies.** The linked Lamport rings and LSCQ (`queue_segmented.h` of the C
   and C++ forge runtimes, `queue/linked.rs` and `queue/lscq.rs` of the Rust one) stay, with their GenMC tests
   (`lscq_segment_handover.cpp`, `engine_inbox_*.cpp`), as the bodies of the candidates of item 4 and of the
   inbox's (16.7); no document selects them until a candidate is promoted.
6. **`<sce:segmented>` is withdrawn.** Its bound was the allocator's, which is no bound, and its storage was the
   document's choice. A document that writes it is refused as `queue/segmented-superseded`, a new code whose message
   names the rewrite, `<sce:bounded>` with a capacity and the deployment's storage. It carries no fix: the capacity is
   the author's to state. The three committed documents that hold one
   (`tests/forge/resources/queue_conformance_segmented.scxml`, one producer and one consumer,
   `queue_conformance_segmented_many.scxml` and `queue_segmented_lscq.scxml`, many and many) declare
   `<sce:progress>lock-free</sce:progress>` with `shared` sharing. They are rewritten as `<sce:bounded>` with the
   capacity their contract scenarios fill and the deployment's `fixed` storage, so the Lamport ring and SCQ keep
   serving them lock-free. Two new documents hold grown storage: one with `<sce:sharing>owner</sce:sharing>` (the
   sequential ring) and one declaring `blocking` (the locked ring).
7. **An intrusive queue states its bound too.** `<sce:intrusive capacity="N"/>`, or `source="deploy"` with its key,
   is the most elements the queue may hold. Vyukov's list keeps one of its caller's nodes as its stub
   (`Mpsc::new(nodes, len, stub)`), so the list is made over an array of at most `capacity + 1` nodes, and a longer
   one is refused where it is made, as ADR 0154 D1 refuses a run past a map's bound. The constructor answers that
   refusal: Rust's `unsafe fn new` returns `Result<Self, _>` where it returned `Self`, C++'s `IntrusiveMpsc` is made
   by a factory that answers it, and C11's initializer answers `false`, which amends ADR 0088 section 1's signatures.
   The push still cannot fail: a node is in at most one queue at a time (ADR 0088, section 1), so the bound is held
   where the nodes are given and the queue never holds more than the array allows. The nodes are the caller's on every
   deployment, which is what the mode is. ADR 0088's "takes no attribute" is amended to this one.

#### 16.6 A log keeps fixed storage on every deployment

A `broadcast-log` forgets only when it is full and never shrinks, so from its `retention`-th publish it holds its
bound whatever its storage. Slots grown in its first lap would differ from reserved slots only before then, and would
add to ADR 0062's protocol a publication of new slots to its readers, which the protocol does not have and its model
does not judge. Its retention is the deployment's (`source="deploy"`), which is the choice the rule asks of it.

#### 16.7 The engine's inbox is bounded on every lane

**What did not hold.** The inbox holds what other threads post before the machine reads it (ADR 0084). C11's and
Rust's bare-metal inbox take the deployment's capacity and refuse a post past it as `full` (ADR 0147 D1); the C++
engine's is unbounded on the forge LSCQ (`sce/include/core/EngineInbox.h`), and Go's, Python's and Rust's with `std`
are unbounded too (`ARCHITECTURE.md`, "Engine Threading").

**Decision.** Every lane's inbox has a capacity, `machines.<m>.inbox.capacity` in the deployment: on a machine of
`platform.class: mcu` the capacity of its fixed inbox, as today; on one of `ap` a declared large bound over grown
storage. A post past it is refused as `full`, the outcome ADR 0147 D1's promise already has, and the poster counts
it. ADR 0084 D2 is amended so: no input waits for a macrostep, and none is taken past the capacity. The hosted lanes'
inbox is served by the locked ring over grown storage until an LSCQ held to the capacity is promoted under ADR 0157
D3, so its post is `blocking` until then; the C11 and bare-metal Rust inboxes keep their rings. A deployment that
states no capacity for an `ap` machine is refused, naming the key, since a default would be a number no one chose.

#### 16.8 Outside the rule

- **A codec's frame read as a view** describes the bytes of a protocol SCE does not own and keeps no bound its peer
  does not state (section 1.4). It is read from a buffer of bounded length, a link's slot (ADR 0111 D4) or a buffer
  its caller holds, and what a machine keeps of it is a value of the language or a storing form, held to this rule
  (16.4).
- **The engine's own queues** other than the inbox: the internal queue and the delayed sends are sized by what the
  document can raise and leave waiting (ADR 0076, ADR 0132), fixed on every deployment.

#### 16.9 Order of work

Each step lands with a test that fails without it.

1. This section.
2. **Rust's storage** (16.3): `BoundedList`, `SceString`, `SceBytes` and the schema unit's records over `Inline` and
   `Heap` with no default, the families folded, the conversion at one bound and its use at the door and at a link, the
   generator naming the storage from the class and `Inline` with no deployment, a machine's maps likewise, and the
   consumer's migration in `docs/SCE_CODEC_CONSUMER_MIGRATION.md`. Tests: in `backends/rust/portable-bytes`,
   `an_inline_collection_never_allocates_in_a_build_with_an_allocator` (a test binary built with `alloc` and a
   counting global allocator: a list, a text and a byte string held `Inline` and filled to their bounds allocate
   nothing; red where the storage is still the feature's), `a_collection_answers_alike_on_every_storage` (every
   operation's answer, and equality, across `Inline` and `Heap`) and `a_value_converts_between_storages_at_one_bound`;
   in `sce-build/tests`, `a_deployment_chooses_where_a_machine_keeps_its_collections.rs` (a machine holding a list, a
   text, a byte string and a map names `Inline` for each when generated for an `mcu` machine or with no deployment,
   and `Heap` for an `ap` machine; red where the generator names none). Every scenario of `static_datamodel` replays
   on the Rust lane under both classes.
3. **An algorithm's lists and a codec's owned fields** (16.4): the check in `ListSpelling::push` on every lane,
   `HeapList`'s refusal, the retirement of `GrowBytes`, `GrowStr` and `GrowVec` and the refusal of a storing form
   with neither bound nor capacity. Tests: `an_algorithm_list_refuses_past_its_bound_on_every_lane`, a numerical
   reference case (`tests/forge/conformance/numerical_reference.json`, generated by `gen_cases.py`) whose algorithm
   appends one past its local's bound and must answer the capacity failure on every lane (red on a lane that grows);
   and a refusal case of a codec whose field states neither.
4. **The queue's storage** (16.5): `machines.<m>.queues.<queue>.storage`, `segment` and `allocator_progress` read by
   the deploy reader; `grown` over the sequential and locked rings on every lane with a heap that generates a queue,
   Rust first; `queue/segmented-superseded` and `queue/grown-needs-alloc` with their rows in the acceptance document's
   appendix, `queue/segmented-needs-alloc` retired; the three documents rewritten and the two grown ones added. Tests:
   `sce-build/tests/queue_kind.rs` refuses `<sce:segmented>`, `grown` on an `mcu` machine, `grown` with an
   interrupt-handler side and `grown` at `lock-free` for a `shared` queue, and accepts the two grown documents; the
   contract scenarios (`tests/forge/conformance/queue_contract.json`) run on fixed, lent and grown storage
   (`backends/rust/generator-judged/tests/judged/forge_queue.rs`), one of them filling a grown queue to `c`, refused at
   `c` exactly, drained, and filled again (red where a grown queue takes one past `c`); the history checker judges the
   stress runs of a grown locked ring.
5. **The intrusive bound** (16.5, item 7): the attribute, its reader, the constructors that answer, and the refusal
   of an array past `capacity + 1` nodes on Rust, C++ and C11 (`an_intrusive_queue_refuses_an_array_past_its_capacity`,
   red where an array of `capacity + 2` nodes is taken); the committed intrusive queue documents gain a capacity.
6. **The inbox** (16.7): `machines.<m>.inbox.capacity` read and required on an `ap` machine, the hosted lanes'
   inbox over the locked ring with `full`, and the GenMC and history tests of ADR 0147 run with a capacity on every
   lane (`a_hosted_inbox_refuses_a_post_past_its_capacity`, red where a post past it is taken).
7. **The memory budget** (16.1, item 7): `platform.memory_budget` and `deploy/memory-budget-exceeded`, with a case
   one byte past a stated budget refused and one at it accepted.
8. **A total of bytes and a variable's storage** (16.1, items 2 and 8): the bracket's `total` in `value_type.rs`,
   its refusal, its answer on every lane that lowers the collection, the pool storage on Rust and C11, and
   `machines.<m>.variables.<variable>.storage`. Tests: a scenario `static_list_total` of `static_datamodel`, replayed
   on every lane, whose appends reach the total before the count and are answered `full` there (red where the count
   alone is judged); a C11 size test that the machine of a list of 64 records of `bytes[1500]` with a total of 16384
   reserves the total and not 64 times 1500; and a generator test that a variable named `grown` on an `ap` machine is
   `Heap` while its siblings are the class's, and that `grown` on an `mcu` machine is refused.
9. **The documents** brought to this section: RFC §synth-5-P (its storage modes, its selection table and its
   "Amended by" line, which this amendment adds), ADR 0108 D4 "Storage", ADR 0088 section 1, ADR 0157 D2's selection
   table, ADR 0084 D2, ADR 0077 section 7, `SCE_FORGE.md` §10's admission of `queue` (its dated note, which this
   amendment adds), `schemas/sce-forge-ext.xsd` (`<sce:segmented>` withdrawn, `capacity` on `<sce:intrusive>`),
   `apis/forge-ast.v1.schema.json`'s `QueueStorage` (a `pre-release` surface in `SCE_WIRE_CONTRACTS.md`), and
   `docs/SCE_ACCEPTED_SUBSET.md` (the `queue` paragraphs and §2.15's Rust storage). ADR 0084, ADR 0088, ADR 0108,
   ADR 0157 and the RFC carry an "Amended by: ADR 0086 section 16" line from this amendment on, so a reader of each
   finds it.

#### 16.10 Amended on acceptance

Items 1 to 12 are the independent review's, by its number there; items 13 to 16 the consumer's. Each was accepted
by the main session on 2026-11-29.

1. An algorithm's lists and a codec's owned fields with no bound are kinds the first text missed: two rows in 16.2,
   16.4, and step 3 of 16.9 (review 1).
2. The three `segmented` documents keep `lock-free` over `fixed` storage, two grown documents are added, the
   runtimes of the linked rings and LSCQ stay as candidates' bodies with their GenMC tests, and the progress lost is
   stated (16.5, items 4 to 6; review 2).
3. `grown` with an interrupt-handler side is refused as `queue/alloc-in-isr`, `grown` on an `mcu` machine as
   `queue/grown-needs-alloc` at the deploy stage, and a grown push gives the lesser of its row's and its allocator's
   progress (16.5, items 2 and 3; review 3).
4. The engine's inbox is bounded on every lane (16.7; review 4), under the owner's delegation of 2026-11-29.
5. No type has a default storage, a machine generated with no deployment names `Inline`, and the list and text
   families fold into one each (16.3, item 1; review 5).
6. The conversion at one bound between storages, and where it is applied (16.3, item 3; review 6).
7. The admission of 2026-09-30 and ADR 0088's "takes no attribute" are cited as overturned, the word "unbounded" is
   read as "grown to a declared bound", and the admission gains a dated note (this section's preamble; review 7),
   under the owner's delegation of 2026-11-29.
8. Step 8 of 16.9 names the grammar, the forge AST's `QueueStorage`, the admission's note and the RFC's pointer
   (review 8).
9. `platform.memory_budget` (16.1, item 7; review 9).
10. The intrusive queue's stub, the constructors that answer, and "no bound the document states" (16.5, item 7; review
    10).
11. One vocabulary of storages, and the full key `machines.<m>.queues.<queue>.storage` (16.1, item 2; 16.5; review
    11).
12. Why a machine of `platform.class: mcu` holds fixed or lent storage, and how C++ grows (16.1, item 2; review 12).

A downstream consumer reviewed the draft as its user on 2026-11-28. Its points, each accepted, are marked so:

13. A bound on the sum of a collection's elements' bytes (16.1, item 8), from the consumer's review. It asked for it as
    a storage; it is a bound of the type, since a storage never changes what a collection holds (16.1, item 3), and
    the pool is the fixed storage of a collection that states one.
14. The storage of one variable named by the deployment over its class's (16.1, item 2; 16.3, item 2), from the
    consumer's review.
15. An exploration's named bounds smaller than a deployment's, and the numbers a verdict ran at (16.1, item 6), from
    the consumer's review.
16. The residue of C11 on an application processor, which reserves each declared bound whole (16.1, item 2), from the
    consumer's review.

#### 16.11 No value a Rust machine holds whole in a frame passes the stack it runs on (amended 2026-12-22)

Amended on 2026-12-22 under the owner's standing rule, at a downstream consumer's report.

**What did not hold.** A consumer's Rust build script generated its served machines with `compile_scxml`, which
names no platform class. Item 2 of 16.3 gives such a machine `Inline`, "which every target holds": true of the
memory a machine is placed in, and not of the stack, since a frame holds some of a machine's values whole. The
machines held collections of large bounds at several depths, each value as large as the product of its bounds, and
one of the consumer's parity tests needed a stack frame of 24.8 GB. The build accepted the configuration without a
word and the machine failed at run time, on the stack. The consumer's workaround was to name `ap` in its build
script. Three causes:

1. The build-script facades (`compile_scxml`, `compile_scxml_with_derives`, `compile_scxml_with_host_processors`)
   generate the hosted profile for the target Cargo builds the crate for, and passed no class, so a machine built for
   a Linux host got the storage chosen for no target in particular. Cargo states the target to every build script;
   nothing read it.
2. `Inline` reserves each bound in the value that holds it. ADR 0175 writes a machine into its slot one field at a
   time, so the machine need not cross a frame; but every machine was also written with constructors that return it
   by value (`new`, `new_with_session_id`, `Default` and their kind), each of which holds it whole, and the
   payload of each event is held whole wherever it is raised, injected and lifted (ADR 0175, D8).
3. Nothing measured those values against any stack, so the build wrote a machine that overflowed the first time one
   was made.

**Decision.** A build must not write a Rust machine that overflows the stack it may run on: what every use holds
whole in a frame and passes the stack is refused, and what only some uses hold whole is written without those uses.

1. **A build script that names no class builds for its target's.** `compile_scxml`, `compile_scxml_with_derives` and
   `compile_scxml_with_host_processors` read the target's system from `CARGO_CFG_TARGET_OS`, which Cargo states to
   every build script, through `PlatformClass::of_target_os`: `none` and the RTOS systems (`espidf`, `nuttx`,
   `rtems`, `solid_asp3`) are `mcu`, and every other system, each a hosted one with a heap, is `ap`. So a build
   script for a Linux host generates `Heap` and one for a bare-metal target `Inline`. `compile_scxml_for_class`
   states the class whatever the target. Where nothing states a target (a caller outside Cargo, `sce-codegen
   generate`, and `compile_scxml_with_imports`, whose caller states every option in `ForgeCompileOptions`), item 2
   of 16.3 stands: `Inline`. The class read is a fact of the target, not a number chosen for it.
2. **What a value reserves in place is measured, at least.** A value of the storage the machine is generated with
   reserves (`sce-build/src/forge/inline_size.rs`): a number's width; a text's, a byte string's and a regular
   expression's bound; a list's bound times its element; a map's bound times its key and its value; a set's bound
   times its key; a record's fields summed; a union's largest case; an optional value's present value; a decimal's
   carrier. Padding, a length, a map's index and a tag count nothing, and so do what the machine keeps on the heap
   (`Heap`), what it is lent (a byte string lent on, ADR 0111 D7; a map over the runs its opener lends, ADR 0206
   D4; any bound that is an open value), the view a link's row is read through (ADR 0111 D2), a type parameter, a
   term of an inductive document, a text of a schema of entries (held in the runtime's text, which its type does not
   bound), and a record the scope does not resolve. The machine is the sum of its variables at the top and in each
   state; a payload is the sum of its schema's fields. A judgement on the measure is therefore never a guess; a
   value it passes may be somewhat larger, which the budget's margin answers.
3. **A payload past the budget is refused by name, since every use holds it whole.** The payload of each event the
   machine's typed channel carries is held whole by every raise, inject and lift (ADR 0175, D8), so a payload past
   the stack overflows the first time it is made, whatever the host does. Such a document is refused as
   `codegen/inline-value-over-stack-budget`, located on the `<scxml>` element, naming the machine, the payload,
   its largest field with its type and bytes, what the payload reserves, the budget and the storage, and nothing is
   written. The refusal is certain, so it is a refusal and not a warning.
4. **A machine past the budget is written with no constructor that returns it by value, and is not refused.** Only
   a by-value constructor holds the machine whole; built in place (`new_in_place`, `new_with_session_id_in_place`,
   `new_with_identity_in_place`, `open_in_place`, `open_with_identity_in_place` and their `_simulated` forms, in
   `Engine::new_boxed_with` or `Engine::new_in_place_with`; a restore through `restore_boxed` or
   `restore_in_place`) it crosses no frame, as
   `a_machine_holds_no_collection_on_the_stack` holds for a machine of about 6.5 MB on a thread of 1 MiB. A refusal
   would turn away a valid machine, and a by-value constructor left in place would trust the host not to call it.
   So the template writes none: `new`, `new_simulated`, `new_with_session_id`, `new_with_checked_session_id`,
   `new_with_identity`, `open`, `open_with_identity` and their `_simulated` forms, `for_child`, `Default`, and the
   persisting trait's `restore_with` and `restore` are absent from such a machine (`built_only_in_place`,
   `render_rust`), the overflow cannot be written, and a host that calls one gets the compiler's answer that it does
   not exist, beside the `_in_place` form each absent constructor's documentation names. A test component is built in
   its box for every machine. `new_const` is absent too: a `const fn` may be called at run time, where it holds the
   machine whole in a frame as `new` does. A program that keeps such a machine in a `static` writes it into the
   static's own storage as it starts, through `Engine::new_in_place_with` over a `MaybeUninit` it places, with an
   `_in_place` constructor as the policy's
   initializer. On a target with no source of randomness the runtime reads (`wasm32-unknown-unknown`), where every
   constructor that draws the session's incarnation is absent (ADR 0150, D6), the host gives the id and the
   incarnation to `new_with_identity_in_place` (or `open_with_identity_in_place`), in a box or a static alike. The
   memory a machine reserves in its slot is a quantity of its own, `platform.memory_budget` (16.1,
   item 7), which this does not change.
5. **The budget is the deployment's, and with none the least stack a thread a hosted Rust program starts is given.**
   `platform.stack_budget` states the bytes of stack the threads that run the machine are given; zero is refused
   where the deployment is read. With none the budget is 2 MiB. A machine generated with no deployment may be run on
   any thread of its host, and is routinely run on one the program spawns: a `std::thread` with `RUST_MIN_STACK`
   unset and a tokio worker each have 2 MiB. The main thread's 8 MiB on Linux and macOS is the most a value could
   count on, and a value between the two overflows the first spawned thread that makes it, so a default of 8 MiB
   would let exactly that overflow through. A deployment whose threads have more states it; one whose threads have
   less (a microcontroller's, a Windows main thread's 1 MiB) states that and is held to it. The principle of 16.7,
   that a default would be a number no one chose, is kept: 2 MiB sizes nothing and is chosen for no machine, it is
   the least stack a hosted Rust program gives a thread it starts.
6. **Only Rust chooses between fixed and grown storage by class, so only Rust is held here.** A C11 machine holds
   every collection fixed (ADR 0110) and is written into a slot its host places, its initialisation writing through
   a pointer, so no frame holds it whole, and its payloads are held in its slot (section 8.5). Go, Kotlin, Python,
   Swift and the Interpreter hold every collection on the heap, so no value they hold in a frame grows with a bound.
   C++ was counted among these; it holds its values in place since 2026-12-26 and is held to the stack by 16.12.
7. **What the measure does not read yet.** The storage the deployment names for one variable
   (`machines.<m>.variables.<variable>.storage`, 16.1 item 2) is not implemented; when it lands the measure reads
   each variable's storage from it, as the generator will. A `no_std` machine's internal and delayed-send queues
   hold the payload sum at their depth in the engine, which the measure does not add, so a bare-metal refusal is a
   lower bound too.

Held by tests: `sce-build/tests/a_value_past_every_stack_is_refused_by_name.rs` (a payload past the stack refused,
naming the type and the bytes; a machine of 16 MiB and one of 4 MiB built only in place; the same kept on the heap,
and a machine that fits, keeping their by-value constructors; a deployment's budget; a build script for a hosted
target and for one with no system), the doc tests of `backends/rust/scenarios/src/integration.rs` (`new` and
`Default` of `built_where_it_lives` do not compile, its `new_in_place` in `Engine::new_boxed_with` does),
`a_build_script_names_the_class_of_its_host` in
`sce-build/tests/a_deployment_chooses_where_a_machine_keeps_its_collections.rs`, the measure's own tests in
`sce-build/src/forge/inline_size.rs`, and `a_target_with_no_system_or_an_rtos_is_a_microcontroller` and
`a_platform_states_the_stack_its_threads_are_given` in `sce-build/src/mesh/deploy.rs`.

#### 16.12 C++ holds a bounded value in place, and a deployment names what may grow (amended 2026-12-26)

Amended on 2026-12-26 at a downstream consumer's request, beside ADR 0236.

**What did not hold.** Item 2 of 16.1 counted C++ among the lanes that grow, and item 6 of 16.11 rested on it. ADR 0236
D1, the later record, holds generated C++ to allocating nothing once a machine is built, an event's payload and an
algorithm's result included. A type that grows over `std::vector` and `std::string` allocates when it is first written,
so the two records contradict each other, and the later one states the property that was asked for.

**Decision.**

1. **The storage of a C++ text, byte string and list is a parameter with no default,** as item 1 of 16.3 gives Rust:
   `OwnedText`, `OwnedBytes` and `OwnedList` take `Inline` or `Heap`, and a record a schema unit declares takes the
   parameter where it holds one of them. `Inline` is an array of the bound with a count
   (`backends/cpp/forge-runtime/include/sce/forge/inline_list.h`), `Heap` the `std::string` or `std::vector` of before.
   There is no second bounded type: `Bounded<L, Max, Min>` holds either list, and answers alike over both. The elements
   of an array have a default value, and a copy and a comparison read the ones held and no other. C++ lowers no map and
   no set yet (ADR 0108, landing 8), so nothing is decided of theirs.
2. **A value is held in place unless the deployment names it `grown`.** A variable is named by
   `machines.<m>.variables.<variable>.storage` (16.1, item 2), and a payload by `machines.<m>.events.<event>.storage`;
   what is named grown grows at every depth. The C++ lane reads both, and a deployment that writes either for a lane
   that does not read it is refused by name, since a key that is ignored would let a deployment believe what is not so.
   The platform's class chooses nothing for C++: a class that made each hosted machine grow would take the property from
   the deployments that asked for it. A machine generated with no deployment is held in place whole.
3. **A value that may grow is still bounded.** `make` takes a view and judges its count before it copies, and `push`
   judges it before it appends, so a grown value refuses an element past its bound without allocating for it. At the
   bound both storages answer what 16.1, item 3 says, so naming one changes no run. An algorithm that returns a text
   answers it in a result whether or not it declares `may-fail`, as Rust's does (ADR 0184, D1), since what it returns
   may be longer than its return says; so a document that is no algorithm, which receives no failure, calls none that
   returns a text on C++ either.
4. **What stands on one stack at once is held to the stack budget, and what passes it is refused by name.** The budget
   is the whole stack of a thread, so no one value is compared with it alone. The generator sums what can stand at the
   same moment:
   - the widest payload of an event, once: the host's own value, whose frame may call the step that takes the event. The
     raise takes each field by reference and builds the payload in the storage the event's carrier holds, the queue
     moves a pointer to it, and a delivery read from JSON is read into the machine's own field, so none of them adds a
     copy. What a handler sends carries its data as JSON text, so no handler makes a payload whole but the one that
     starts an invocation of a seam, whose answer it holds;
   - twice the widest value a handler makes: the value it converts for the place it assigns, and the temporary an
     optional value or the case of a union is filled from. A value counts where a statement writes the location that
     holds it, an append counting the element it makes. Reading a payload out of JSON makes each element of a list, and
     the record of a union's case, beside the place it goes to, and a machine built of its deployment's values writes
     the start of every variable again. A value of the place's own type is assigned from where it is held;
   - a copy of each list a nest of `<foreach>`s walks and writes. A loop walks a list where it is held, and walks a copy
     of the list as it was when the loop began only where its body writes that list. The copy stands until the loop
     ends, so a loop inside it that copies its own list stands beside it, and two loops one after the other do not. A
     machine whose handler nests two, over a `list<uint32>[1000]` and a `list<uint32>[500]`, holds 4,000 and 2,000 bytes
     of copies and sums to 71,544. No document the tree tracks nests two;
   - the algorithms of one expression: the deepest chain it calls, each with its variables and its result; the copies
     the first of that chain is lent, one of each record, union and list of records, which are the algorithm's own types
     and not the machine's; and what each call of the expression answers, since each answer stands until the expression
     ends;
   - or, where it is more than those three together, what a child holds. A child a machine starts runs on its parent's
     stack. While it is started, a slot stands for each variable of it a value can be handed to, beside the start of its
     widest variable, written again, and the algorithms the values are read by; after that, what its own steps hold by
     this same rule. So a child is judged in its parent's sum, by its parent's budget, and not by itself where the run
     that generates its parent generates it (`generate --as-child`, a child a document carries). One a deployment places
     on another partition runs on a stack of its own, stands in no sum of its parent's, and is judged as any machine;
   - 64 KiB for the frames of the engine and of its host.
   The widest value, the copies and the algorithms need not be of one statement, so the sum is an upper bound of what
   one moment holds. It counts the temporaries the language makes, and not that a compiler told to optimize nothing may
   give each temporary of a function a place of its own; what such a build holds past the sum is not measured. The
   machine the test runs has one statement and is run built both ways. A sum past the budget is refused as
   `codegen/inline-value-over-stack-budget`, which names the machine, each value of the sum (a payload with its largest
   field, or a variable) with its type and so its bound, the bytes of each part, the budget, and the key that lets the
   value whose growth lowers the sum most grow, under the machine that holds it. A parent's deployment is read for its
   children, each by its own entry, and a machine of `platform.class: mcu` is offered no key. The measure of a value is
   item 2 of 16.11's, except that a text of a schema of entries counts at its bound, being held in place too. An
   algorithm is held to the 512 KiB of item 5 by its own chain and the same 64 KiB; no deployment names an algorithm and
   none can let its values grow, so its refusal says that its owner narrows the bound. The 64 KiB are chosen and not
   measured: the test that runs a machine on a thread of the budget exactly is what holds them, and frames that need
   more raise the number.
5. **With no `platform.stack_budget` a C++ machine is held to 512 KiB.** Item 5 of 16.11 takes the least stack a thread
   a hosted program starts is given, and that number is the language's: Rust's library gives every thread it starts 2
   MiB, and C++'s leaves it to the platform. By their documentation macOS gives a second thread 512 KiB, Windows 1 MiB,
   and glibc the limit of the process, 8 MiB as most systems set it. musl gives 128 KiB, which is below the default, so
   a deployment on it sets `platform.stack_budget` itself, as does any whose threads have less than 512 KiB.
6. **A machine past the budget is written, and is held where its host places it.** C++ builds an object where it is
   declared, so nothing generated needs a machine to cross a frame: no function of a generated unit or of the engine
   returns a machine by value, and none makes a second one to assign over the first. Its header says how many bytes the
   machine reserves at least, and that one past the budget belongs in static storage, in an object on the heap or in
   another object, and not in a function's own variables. That last is the host's to keep; no refusal could see it.
7. **What stays as it is, and where it closes.** The engine's queues carry a payload in a `std::any`, which allocates
   for one of any size: that is the step of the engine's header (ADR 0236, step 7). A codec's record keeps the grown
   form, bounded as its field states: five of the 356 codecs in the tree, the mesh's, own from 16 to 48 MiB, which no
   frame holds, and a codec is generated with no machine whose deployment could name them. The reader of a payload's
   JSON stops at a NUL, which a text held in place does not end in, and keeps the names it met in lists of its own, so a
   `<sce:lift>` copies the text it reads onto the heap: that is a step of the reader's.

**What the budget refuses today: at most eleven machines of 994 and seven algorithms of 257, none of them the C++
lane's.** Counted on 2026-12-26 over every statechart and every algorithm the tree tracks, from the documents by the
rules of items 1 and 4 and not by the generator, which judges each machine of the C++ lane as it writes it. The count
takes the widest variable for one a statement writes, whether or not any does, and is an upper bound.

| Budget | Machines refused, at most | Algorithms refused |
|---|---|---|
| 2 MiB | 2 | 0 |
| 1 MiB | 5 | 0 |
| 512 KiB | 11 | 7 |
| 256 KiB | 16 | 8 |
| 128 KiB | 17 | 11 |

The eleven hold a text, a byte string, a list or a map of 262,140 bytes or more, and were written for wide values: nine
fixtures of C11, two of which Rust runs too, one of the formal models, and `built_where_it_lives` of Rust, whose payload
`shelf.held` alone reserves 2,097,156 bytes. The seven algorithms are C11's too. No C++ build names any of the eighteen.
Of the machines the scenarios replay, `record_list` sums most: a payload of 8,413 bytes, a variable of 77,824 twice, a
call of 286,861 (the chain of `mv_value_keep`, 143,361, the 71,820 it is lent and the 71,680 it answers) and the 64 KiB,
516,458 bytes in all. That is 7,830 below the default, so a build that raises `merge_values` past its 512 lets one of
the list's variables grow or states a wider stack. The widest payload of the host features' machines reserves 20,564
bytes (`host.http.exchange.request`). The examples of the documentation, 17 documents, import no payload schema. The
variables of seven machines pass 512 KiB together, none of them named by a C++ build; item 6 is what they would meet.

**What the steps below leave.** The gate of ADR 0236 counts the places of generated C++ that allocate, by class and by
file. Its count after the last step is written here from its run; until then this section claims none.

**Order of work.** Each step lands alone, with a test that fails without it: the in-place lists; the engine's headers
taking a span where they take `const std::vector<State> &`; the lists the policy answers the engine with, a constant
table where the document fixes them and an in-place list of its states otherwise; an algorithm's results; the payloads,
with the two keys, the budget and the refusal. A result or a payload a host reads changes its type, which is an entry of
`docs/migration/` in the commit that changes it.

Held by tests: an in-place list, text and byte string filled to its bound allocates nothing, and one past it is refused
on both storages alike (red where either copies before it counts); a payload and a variable whose sum passes the budget
are each refused with the parts of the sum and the key, and generated with that key written; each part of item 4 is read
off a document that has it (a nest of copying loops, a chain of algorithms with what it is lent and answers, a child
started with values and one that steps, and a place of that child the deployment lets grow), the machine generated on a
stack of its sum and refused on one of a byte less; either key is refused for a lane that does not read it; a machine
whose sum is the budget is raised, read and answered on a thread of exactly that stack (red where a copy more stands
than item 4 counts, or the 64 KiB do not hold the frames); every machine and algorithm of the C++ lane fits the default
budget; no function of a generated machine returns one by value. The parts and the thread are
`sce-build/tests/what_a_cpp_machine_holds_at_once_is_held_to_its_stack.rs`.

## Landing order

1. **The type grammar and the model**: `ValueType`, the bracket bounds and the legacy attributes read as their
   synonyms, `validation/bound-attribute-superseded` with `move_bound_into_type` and `sce-codegen bound-spelling`,
   the codec entry's `EntryType`, the refusals (an unbounded text or byte string among them), the revision rules, the
   size calculus, the XSD, the AST export. In the same change, every committed document is rewritten by
   `sce-codegen bound-spelling` and the five unbounded schemas get their bounds (section 1.4), so the tree checks
   with no record, and the generated trees are regenerated (they change only where `schema_echo`'s bound appears).
   Every backend refuses a composition it does not lower by name.
2. **The runtimes**: the reader of one value at one path with its three combinators, the writers, `BoundedList`
   and the bounded text type, in the eight runtimes, with their unit tests.
3. **The generator for event fields and statechart variables**: schema units with their sizes, lifts, sends,
   statechart reads at any depth, the queue bound, then the fixtures and the scenario on eight lanes, and every
   committed generated tree regenerated (Rust, Go, Kotlin and Swift `static_datamodel`; the Go round-trip tree where
   its source set takes the fixtures).
4. **The Rust machine holds every bound in its type** (section 7.4, added 2026-11-04), after step 3's Rust lane and
   before its other lanes: `sce-portable-bytes` gains the widening conversions and the operations a machine performs
   on a list, a text and a byte string, each refusing past its bound on both profiles; the Rust target spells every
   place of a machine (variables, records, payload structs, saved state, host views) in the bounded types, and every
   lowering of an assignment, an `<sce:append>`, a `<foreach>`, `len`, a comparison and a copy over them; the
   refusal of a composed value on a machine built `--no-std` goes; the Rust trees are regenerated.
5. **C11's slot**: `<SM>_DATA_LEN`, the runtime's views, the engine-allocated data of a script-engine machine,
   `SCE_MAX_DATA_LEN` retired with its `#error`, the tests that set it moved.
6. **Algorithms' slots and bodies** over every composition, on every backend.
7. **The deterministic CBOR encoder** with its vectors; unused for signing until ADR 0085 landing 5.
8. **The next revision of the authoring grammar**, after this ADR's landings: the legacy attributes are refused,
   with the same code and fix.
9. **The lower count of a list** (section 15, added 2026-11-06), in five changes: the notation in the model, the
   parser, the XSD's comment and the AST export, with its refusals and the revision rule; the JSON Schema's
   `minItems` and the GBNF chain, with the payload-schema fixture; the code `tooFew` in the standard library's
   refusal code, the reference harness's enum and every runtime's code; the count in every runtime's list reader
   and writer's check, and in the Rust composed lift; the two diagnostic codes. A send that lowers a composed value
   (step 3) calls the writer's count check where the build does not prove the count (section 15.6). No committed
   document states a lower count, so a tree changes only where the standard library's refusal code and the
   harness's enum are generated.
   The send's run-time count check landed after the rest of this step (2026-11-09), when ADR 0085's
   `record_change.ops` (`[1..shared_parts]`) was the first committed field to state a lower count and the list
   sent it from a variable filled by appends, which the judge then refused. The judge asks
   `value_type::fits_but_for_count`: a list that fits a field but for the field's own, outermost lower count is
   accepted with that count left to the send, and every other misfit, a lower count inside an element among them,
   is refused as before. The lowering (`composed_wire_value`) writes the check through one method of each
   backend's spelling, `ComposedSpelling::send_counted`, in the failure channel the backend's `<send>` already
   reads a param's evaluation from: Rust's `AlgorithmError` (`sce_forge_runtime::algorithm::holds_at_least`),
   Kotlin's `AlgorithmFailure`, Go's, C++'s and Swift's recorded failure, Python's
   `sce_algorithm.holds_at_least`, the Interpreter's `SceStatic.holdsAtLeast`, each as `precondition`, and C11's
   refused wire, before the pair is written. A short list fails the param, so the event is refused whole with
   `error.execution` and nothing of it is delivered. `static_composed_send` sends `counted.sent`
   (`event_counted.scxml`, a `list<uint8>[1..2]`) empty, which is refused, and then with one element, which
   arrives, on every lane. In the same landing the judge put the payload of an event whose schema holds a
   composed field in scope for a scalar `<param>`, as it already was for an `<assign>` and an `<if>`: it had read
   the scope off the schema's view of one entry per field, which such a schema has none of, so `record_list_parent`
   could not forward the `by` of a `record_list.change`. A scalar field of a schema that also holds a list is a
   typed scalar like any other; `static_composed_send` forwards `counted.sent`'s list and its scalar `hops` on
   every lane.
10. **No collection is unbounded** (section 16, added 2026-11-28), in the order section 16.9 gives.

ADR 0085 landing 4 is the first user of steps 1 to 5, and its landing 5 of step 7. (Steps 5 to 8 were numbered 4
to 7 before the amendment of 2026-11-04 inserted step 4.) ADR 0085's amendment of 2026-11-08 applies this grammar to
a CBOR codec's entry, a bounded list of records, in its landing 3a, for the Mesh envelope's causal context; section
3.2's "the envelope does not change" stays true of the event fields this ADR adds.

## Consequences

- One type grammar, in which every constructor takes every type and every bound is written in the type; a
  document's author learns no list of exceptions and no second spelling.
- Every type has a largest JSON text and a largest CBOR encoding the build knows, and C11 sizes each machine's slot
  from them; the global guess `SCE_MAX_DATA_LEN` is gone, and no number replaces it in a document or a build.
- Five committed schemas gain a bound, and every committed document is rewritten to the bracket spelling; an
  application's documents are told each rewrite by a diagnostic until the next revision of the grammar refuses the
  attributes.
- Every bound is held at every depth on every backend: at the lift, at the send by the build, at an injected value
  by its constructor or raise.
- Signatures move to a standard encoding any CBOR library checks, at the one domain bump ADR 0085 already makes.
- More generated code per composition, and more cases in each runtime's reader and writer.
- No later revision raises a bound.
- A list states its fewest elements in its type (section 15), so an answer schema and its grammar leave out the
  lists an application cannot use, and every reader refuses them with `tooFew`; a later revision may lower a lower
  count and not raise it.

## Alternatives rejected

- **Restricting a list's element to fixed-width numbers, `bool` and records** (the first draft, and the language
  until now). It was the size of the implementation, not a principle: the stated reason, that a list of texts "has no
  size to declare", is false once a text states its bound, and the restriction was inconsistent, since a record
  element could hold the bounded text that `list<string>` could not.
- **Refusing nesting** (the first draft). Its reasons were the record rule as it stood, first normal form, and that a
  refusal can be lifted. The record rule was itself the restriction above; normalisation is a modelling choice an
  author may make, not one the type system needs to force; and a bound composes, so a nested type has a size like
  any other (ASN.1 has nested bounded sequences since its first edition).
- **Excluding enums from list elements.** An enum is a bounded value with a declared number; nothing about a list
  makes it different.
- **A global `SCE_MAX_DATA_LEN`, or an assertion against it** (the first draft and ADR 0085 section 5). The build
  knows the exact largest delivery of a bounded schema; a number guessed once for every machine wastes memory in
  most and is too small in some.
- **An unbounded top-level text or byte string kept legal** (the first revision of this ADR, after ADR 0077 section
  7). It left one kind of type without a largest value, so a schema holding one had no `DATA_MAX_LEN`, could not be a
  record type, and needed a number from outside the type to size a C11 slot. ADR 0077 section 7's reading is right
  for a frame of a protocol SCE does not own, and stays there; a value type of the language is SCE's own protocol,
  and states its bound.
- **A document-level `sce:max-data` for data the build cannot bound** (the first revision). It was
  `SCE_MAX_DATA_LEN` moved into the document. Once every type is bounded, a machine without a script engine has no
  such data, and one with a script engine allocates already.
- **The outermost bound as an attribute and inner bounds in the type** (the first revision). Two notations for one
  fact, chosen by depth; a type moved into a list would have to change spelling. One notation in the type keeps a
  type the same text wherever it stands, and the attributes stay only as synonyms for one revision of the grammar.
- **Refusing the attributes at once.** Every document written until now, the standard library's included, would stop
  checking in one landing. Codec format 1 was refused at once because a bare entry meant the opposite in format 2;
  a bound attribute means exactly what its bracket means, so it can be read for one revision while each document is
  told its rewrite.
- **A signing scheme of the trust layer's own** (length-prefixed texts, extended with a count for a list). It is
  injective, but no tool outside this repository reads it, every new type needs a new rule, and decimal texts are a
  second spelling of numbers CBOR spells natively.
- **Signing the JSON text in a canonical form** (RFC 8785). Its numbers are IEEE doubles, which cannot hold a 64-bit
  value, and it ties a signature to a text a host rewrites.
- **An enum signed as its name.** An open enum holds numbers that no name spells.
- **An absent optional as a missing key in the signed map.** It makes the key set depend on the value, and an absent
  value would sign like a field the sender's revision lacks.
- **A default other than the empty list**, **cutting a value past its bound to fit**, **repeated `<param>` names as a
  list**, **one event per element with an ordinal**: each invents or loses values, or brings back the reassembly ADR
  0085 removes.

## Owner's answers

The owner reviewed the first draft on 2026-11-03 and answered:

- **A. One orthogonal, fully composable bounded type system.** `list<T>` admits every type of the language as `T`:
  fixed-width numbers, `bool`, enums, bounded texts and byte strings, `optional<T>`, records of event schemas and
  lists, nested. A schema with a list field is a record type like any other. Every composition has a size the build
  knows, by the calculus of section 2. The first draft's restrictions are under "Alternatives rejected".
- **B. C11 sizes each machine's slot** from the largest encoding of the events it can receive, and the global
  `SCE_MAX_DATA_LEN` is retired, with the migration of section 8.3. Every composition is laid out statically.
- **C. Signed values are deterministic CBOR** (RFC 8949 section 4.2.1) from ADR 0085's one domain bump; the wire
  stays JSON. This ADR adds the encoder and its vectors; ADR 0085 switches the domain (section 9).
- **D. Kept from the first draft's recommendations**: a top-level bounded text is held when a payload is read, in
  this landing; the record list tells a register's values as one `values` list bounded by `shared_roster`, in ADR
  0085 landing 4; a later revision may not raise a bound (ADR 0044); the tests run on eight lanes. (The first
  draft's `sce:max-count` is superseded by answer F.)

The owner reviewed the revision the same day and answered:

- **E. Every type is bounded, without exception.** Every text and byte string of an event schema declares its bound,
  and one that does not is refused; ADR 0077 section 7 is amended to keep its "absent bound" for codec frames only.
  The five committed schemas that have none are migrated (section 1.4). No `sce:max-data` is introduced, and the C11
  slot is always computed (section 8). Keeping an unbounded top-level text legal is under "Alternatives rejected".
- **F. One bound notation.** A bound is written in the type at every depth, the outermost included
  (`list<string[8]>[4]`, `[name=N]` for a limit). `sce:max-count`, `sce:max-size` and `sce:capacity` are legacy
  synonyms of the outermost bound, reported with `validation/bound-attribute-superseded` in this landing and refused
  in the next revision of the grammar; both forms on one declaration are refused (sections 1.2, 1.3, 11).
- **Kept from the revision**: `optional<optional<T>>` refused, for its reason (section 1.5); an enum signed as its
  number, and an absent optional as `null` with its key present (section 9.2).

Decided while writing, within those answers, and open to the owner's review: an algorithm's `capacity=` and
`returns-max-size=` are legacy synonyms too, since they bound a value type as the three attributes do (section 1.3);
the bounds given to the five schemas (section 1.4); a machine with a script engine holds event data in storage its
engine allocates, since no type bounds a script value and such a machine allocates already, and a machine without
one keeps no data for an event no schema declares, since nothing can read it (section 8.1); the new code and the
new fix kind, `move_bound_into_type` (section 11).

The owner reviewed the first landing of step 3 on 2026-11-04 and answered:

- **G. Every place of a Rust machine holds its bound in its Rust type**, one representation per machine type:
  `list<T>[N]` is `sce_portable_bytes::BoundedList<T, N>`, `string[N]` `SceString<N>`, `bytes[N]` `SceBytes<N>`,
  `optional<T>` `Option<T>`, a record the machine's record, for variables, records and payload structs, at the top
  level and composed alike. The reasons are section 7.4's: an illegal value is unrepresentable, the machine and the
  schema unit hold one type and convert nothing between them, each proven fit is checked again by rustc through a
  widening conversion whose bounds are const parameters, and the types are inline without an allocator, so the
  `rust no_std` refusal of a composed value goes. C++ is the next target of the same reasoning, with bounded
  container templates in its runtime, in a later landing (landed 2026-11-09: section 7.4, `OwnedText<N>`,
  `OwnedBytes<N>`, `OwnedList<T, N>`); Kotlin, Go, Python and Swift keep checked constructors and
  bounds kept by the machine, having no constant parameter for a bound. The change of the generated public types is
  a consumer's migration, recorded with the landing (landing step 4).

The owner decided on 2026-11-06, from a measurement of the answer schemas under constrained decoding:

- **H. A list states its lower bound in its type, beside its upper bound**: "every bound, written in the type"
  covers the fewest elements. The grounds are section 15.1's: an answer schema from `list<T>[n]` carries
  `maxItems` and no `minItems`, so grammar-constrained decoding admits `[]`; a Gemma 4 model so constrained answered
  an empty list in 32 of 45 cases of a list that must hold at least 3 and in 36 of 55 of one that must hold at
  least 1; and the textbook remedy for a decoder drawn to the grammar's shortest path is to take that path out of
  the grammar, which is folded from the type. Raising a lower count is not additive, since an old value may then be
  refused; lowering one is. Decided while writing, within that answer, and open to the owner's review: the spelling
  `[M..B]` and `[M..name=N]`, a name moving the upper bound only (section 15.2); texts and byte strings left out
  (section 15.2); the lower count held at the two crossings rather than in a Rust type, and a send's run-time count
  check where the build does not prove it (section 15.6); a variable, an algorithm's slot and a list a later
  revision adds stating none (sections 15.7, 15.8); the GBNF chain in place of a repetition (section 15.10); the
  number 14 for `tooFew` and 15 for the harness's `notOffered` (section 15.11); and the two codes, the second with
  `replace_with` (section 15.13).

The owner reviewed the proposed amendment of section 8 on 2026-11-08, after the first slice of landing step 5, and
answered:

- **I. Who owns an event's data, as section 8.5 recommends, and no buffer of an event's size on a stack.** (a) A
  machine with a script engine holds each event's data in an owned text from the engine's allocator, moved and
  never copied in place; the record a host hands an event in carries its data as a view on both kinds of machine,
  and the queue entry owns. (b) The runtime's records take the rule by the lifetime of their data: a view for a
  call, a caller-provided buffer with its capacity for an out-parameter, a copy into the receiver's slot for an
  input that crosses to another context, and copies that refuse what does not fit in place of copies that cut.
  (c) The inputs section 8.1 did not list are settled as recommended: the door lifts a delivery and the queue
  holds its canonical text or a refusal mark, a machine's own reasons and a child's sends are inputs of the slot,
  and the C11 queue takes the depth a document declares. (d), the owner's addition: every buffer sized by the
  slot is the machine's own storage, reused from step to step and lent as a view for a call, since a local of
  the slot's size overflows a microcontroller's stack. (e), decided the same day by the rule "cost no object; the
  most long-term correct, textbook structure": the scratch roles share storage by liveness, as a compiler
  allocates registers, a greedy colouring of their interference graph in a fixed order, proven sound. The landing
  order within step 5: the first slice with (d), (e) and (b), which land together, since the first slice alone
  would drop data that does not fit without a word; then (a); then (c) and the retirement of `SCE_MAX_DATA_LEN`
  with its `#error`.
