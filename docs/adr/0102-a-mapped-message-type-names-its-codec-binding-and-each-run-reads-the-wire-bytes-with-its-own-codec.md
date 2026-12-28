# ADR 0102 — A mapped message type names its codec binding, and each run reads the wire bytes with its own codec

- Status: Accepted (decided by the owner 2026-11-14), under the standing rule of 2026-10-26 and 2026-10-27: the most
  long-term correct structure, textbook in its foundations, cost ignored. The owner chose the six decisions below; this
  record states their reasoning, checks the tree they change, and decides what they leave open: what a codec message
  type is (§1.1), where a binding is declared (§1.3), whether the comparison of encoded bytes is part of C3 (§2.5), the
  log record a decoded input writes (§2.4), the TTCN-3 types of a codec's value (§4) and the order of the landings.
  Numbered 0102 because 0099 to 0104 are written in parallel.
- Date: 2026-11-14
- Amends:
  - ADR 0091 answer 1 ("C2's codecs are independent libraries"), C2 and §7: the reference set's codecs are not all
    libraries (§5), and a message type may name a binding that is neither SCE's nor the downstream's (§1.2);
  - `docs/SCE_TEST_PROFILE.md` (TP): §6.3 and §11.3 to §11.5 (a codec document is a message type), §11.8 (the
    suite's `<sce:codec-binding>`), §9.2 (rule E1, and a rule E16), §9.3 obligation 6, §9.4 (the place `import`),
    §9.5 (the types of a codec's value, the `encode` attribute, which types get codec functions, consumer modules, the
    name contract, the manifest), §12.2 and §12.4 (a codec type crosses the system adapter as octets), §12.5 (the
    record `message-detected`);
  - `docs/SCE_TTCN3_LANE.md`: §1, §2.1, §3, §8, §12.4 and §14 in the commit after this one; §4 (the runner's
    `--record-dir`) and §10 (the trace's `octets` and `outputs`) with their landings;
  - the wire surfaces `sce-test-trace.v1`, `sce-test-log.v1`, `sce-ttcn3-types-manifest.v1` and
    `sce-ttcn3-witness.v1`, all `pre-release`, and their rows of `SCE_WIRE_CONTRACTS.md`.
- Amended by: ADR 0247, D6 and D8: the recorder of section 3 keeps an output once the adapter it wraps has taken it, and
  P13, which section 2.3 quotes, names the codec failure of a value among the dynamic errors and an adapter's failure
  no longer. The Rust runtime has both first.
- Scope:
  - the parser, model and checks of the profile (`sce-build/src/forge/test_profile.rs`, `test_profile_assembly.rs`,
    `test_template_check.rs`, `sce-build/src/test_component/`), `schemas/sce-forge-ext.xsd`, two new
    `DiagnosticCode` variants with their rows (`SCE_ERROR_CONTRACT.md`, `docs/SCE_ACCEPTED_SUBSET.md`);
  - the export (`sce-build/src/ttcn3_export/`, `tools/codegen/templates/ttcn3/`) and the validator
    (`sce-ttcn3-validator/`);
  - the trace and the log in the seven test runtimes and their generators: the configuration unit's codec door, the
    trace player, the recording adapter and the runner (Rust, Kotlin, C++, Go, Swift, Python, C11), and
    `sce-codegen check-trace`;
  - the corpus under `sce-build/tests/fixtures/test_profile/`.
- Related: ADR 0010, 0014 and 0015 (the content-line codec, its line records and its enum entries); ADR 0055 (a value
  that may be absent is of an optional type); ADR 0058 (presented and derived elements); ADR 0065 (declared totality);
  ADR 0077 (a declared bound is part of a field's type); ADR 0086 and 0092 (bounded lists and unions in the type
  grammar); ADR 0091 (the test profile and its TTCN-3 export, C1 to C3); ADR 0097 (generated code is a build output);
  ADR 0100 (a positional codec dispatches on a masked tag, refuses by rule, and states fixed values, value ranges and
  where a list ends); ADR 0101 (a CBOR entry takes the whole type grammar, a union as a map of one entry, the shape of
  TP §12.5's canonical value form); ADR 0103 (a frame is walked as events printed from the plan its decode is printed
  from); ADR 0104 (the content-line codec conforms to RFC 5545 and RFC 6868, as codec-format 3).

## Context

### What a protocol conformance suite asks of the lane

A consumer writes a conformance suite for a protocol in the test profile. Its implementations under test generate
their codecs with SCE, so the suite's lower tester must not read the wire with those codecs (ADR 0091, Context: a
codec shared by the tester and the implementation hides its own faults). The consumer therefore keeps two codecs of
its protocol that share nothing with the implementations: an SCE codec document written from the protocol's encoding
requirements, which the native run uses, and a TTCN-3 types module written apart from it by another author, encoded
by Titan's RAW engine and by external functions for what RAW cannot express (variable-length integers, extension
chains ended by a flag). The suite needs three things the lane does not have:

1. **A message type whose TTCN-3 codec is the consumer's.** The lane binds a codec for a message type only through
   the downstream's reference bindings, and those cover the formats SCE reads, not a consumer's.
2. **Wire bytes in the trace, read by both sides.** The comparison the suite exists for is that two independent codecs
   read the same bytes as the same value. A trace record holds the decoded value, and the native run uses no codec,
   so nothing in the lane ever puts one set of bytes in front of both codecs.
3. **A recorded live run.** The two executors cannot be fed the same inputs live. One runs against the
   implementation; a recorder writes what crossed its system interface, at the level of bytes, and the other replays
   it. Every mapped port is recorded, the port of the test management protocol among them.

### What the tree holds, checked at `eaec7ae62e`

- **A message type is an event schema.** `<sce:message type>` names an imported `event-schema` (TP §11.3), and every
  profile document's record is one. No document of the profile names a codec document, and nothing in the grammar
  relates a message type to one (`schemas/sce-forge-ext.xsd`, `<sce:message>`).
- **The export declares codec functions for every type any port carries.** `codec` in
  `sce-build/src/ttcn3_export/types.rs` walks every `test-port-type` the suite reaches, the port types of connected
  ports included, and declares `enc_R` and `dec_R` for each message, with no `with { encode … }` attribute anywhere.
  A connected port never encodes (ADR 0091 answer 1: a `connect` does not pass through the binding), so some of those
  functions are declared for a call that never happens.
- **A trace input holds a value.** `schemas/sce-test-trace.v1.schema.json` requires `value` on every input, and the
  native trace players deliver it as a value: the native side runs no codec (TP §12.2, "matching is on values, not on
  encoded bytes"). The player records what the components send to the system ports, as values, and writes no file of
  it.
- **The lane leaves both gaps open.** `docs/SCE_TTCN3_LANE.md` §14 lists "SCE's own codecs in the lane" (only the
  TTCN-3 side encodes, so SCE's generated codecs and the reference bindings are never compared on the same bytes) and
  "Positional binary codecs" (no reference binding) as open.
- **The content-line binding no longer runs on libical.** libical 4.0.7, the library ADR 0091 answer 1 pinned, does
  not write SCE's content-line format: it strips trailing whitespace from a value, writes a backslash of an
  `X-` property's value twice, and writes RFC 6868's caret escapes in parameter values, which codec-format 2 does not
  read (ADR 0104 takes RFC 6868 into format 3). It refused 39 of the 52 encode cases of SCE's oracle
  (`codec_content_line_*` of `tests/forge/conformance/numerical_reference.json`). The downstream replaced it with a
  binding written from RFC 5545 §3.1 and `SCE_FORGE.md` §4.6.4 alone, without reading SCE's codec sources, which
  passes the oracle whole at `SCE_PIN` `eaec7ae62e`: 98 of 98 decode cases, 52 of 52 encode cases, 77 of 77
  rejects. The lane document's §1, §2.1 and §3 still name libical and its licence.
- **The binding refuses three content-line shapes by name.** An enum entry, a `sce:separator` list of values and the
  line records of a repeated property with parameters (ADR 0014, 0015) have no TTCN-3 type stated anywhere, so the
  binding has no value to read them into.

## The textbook structure

- **TTCN-3 separates a type from its encoding, and the encoding from its implementation.** A type is declared once; an
  `encode` attribute names the encoding rules its values take on the wire, and a `variant` attribute their parameters
  (ES 201 873-1 clause 27). The implementation of the rules is the test system's: TCI's codec interface (ES 201
  873-6, TCI-CD) encodes and decodes for the TTCN-3 executable. One abstract test suite runs with any codec that
  implements its encodings.
- **The system interface carries octets.** TRI's message operations (ES 201 873-5), `triSend` outward and
  `triEnqueueMsg` inward, carry the encoded message; the codec sits between the executable and the system adapter, on
  the executable's side. An adapter that handed values across would have no place for the codec, which is the one
  component the lane exists to check. (The texts of -5 and -6 were not at hand, as `docs/SCE_TTCN3_LANE.md` records;
  slice D1 checks these operations against them, as it checks the others.)
- **Two independent implementations given one input are compared on their outputs.** This is differential testing
  (McKeeman, *Differential Testing for Software*, Digital Technical Journal 10(1), 1998). Its power is bounded by how
  independent the two are (Knight and Leveson, 1986, cited by ADR 0091 C2), so the independence of each pair is
  stated, not assumed (§5).
- **An encoding is canonical or it is not.** ASN.1 has BER, which admits several encodings of one value, beside DER,
  which admits one (ITU-T X.690). RFC 8949 §4.2 defines deterministically encoded CBOR on the same principle. Two
  encoders can be compared byte for byte only where both write the canonical encoding; where the rules admit several,
  a difference is no defect of either (§2.5).
- **A data description defines its infoset.** A DFDL schema (OGF GFD.207) describes the format and, by the same
  declarations, the infoset a parse yields; ADR 0100 takes the codec document as such a description. The value of a
  codec document is therefore defined by the document, and a second statement of it elsewhere would be a second
  definition of one thing (§1.1).

## Decision

### 1. A message type at the system interface, and its binding

#### 1.1 A codec document is a message type: its value is a record, its record view

A message type of the profile is an event schema, as today, or a codec document. A codec document is named where an
event schema is: by `<sce:message type>` of a `test-port-type` (TP §11.3), by `record:<alias>` of a template's
`sce:type` (§11.4), and by the imports of a component that reads its fields (§11.5), each through
`<sce:import kind="codec">`.

The value of a codec message is the codec's **record view**: a record of the type grammar whose fields are the
codec's presented entries (ADR 0058 §1), in declaration order, each of the type §4 gives it. The build derives the
record view from the document, once, before any generator reads it, as an event-schema model and one more for each
record it holds that no document declares (a content-line line record, §4.1); every rule of the profile over a
record, its templates, its matching, its canonical value form (TP §12.5), its native readers and writers and E1,
reads the derived schema as it reads a written one. The record view's name, in the types module, the log and the
trace, is the codec's unit name, and so is the event it travels under (TP §11.3's rule that two types of one port
differ by their event names holds it). Its native unit is named `<codec unit>_message`, since the codec's own unit
holds the codec's name on every backend.

A codec whose value cannot be read from octets alone is no message type: one that takes a flag input or a caller's
tag (SCE_FORGE.md §4.6, §4.6.3), and one an entry of which has no type of the profile (§4). Each is refused by name
(`generate/unsupported-feature`), naming the entry or the input.

Why the codec's own value and not an event schema beside it: the codec document defines its value (the DFDL view
above). An event schema written beside it would state every field a second time, and a check that the two agree would
be a third reading. The record view is not a second definition: it is derived, and nothing an author writes can make
it disagree with the codec. Why a derived record and not the codec's own generated type: each backend holds a codec's
value in a type of its own shape (on Rust, a borrowed form, an owned mirror generic over a storage profile, gate
groups; C11's fixed buffers), and the profile's walk would need a reading of each shape on each backend. The record
view gives the profile one shape, the one it already reads, and a backend converts between it and the codec's value
in one place (§2.2).

#### 1.2 Each codec message type a system port carries has one binding

A binding is the implementation of a codec message type's encoding on the TTCN-3 side. There are two kinds:

- **The reference binding of the codec's encoding**, the default: the downstream's codec for the encoding the
  document is written in (DD §8.4), which reads the codec document for the format's parameters (keys, properties,
  parameters, separators, the enum documents' texts, the layout). CBOR runs on libcbor; content-line is the
  downstream's own, written from RFC 5545 §3.1 and SCE_FORGE.md §4.6.4; positional is written the same way from
  SCE_FORGE.md §4.6 once ADR 0100 lands (step 8 below).
- **A consumer binding**, named by the TTCN-3 module that implements it: a module the consumer supplies from its own
  repository, under its own licence, that defines the message type, every type it reaches but the integer types of
  the type grammar, and its `enc_R` and `dec_R` of the signatures TP §9.5 states, by whatever means the consumer
  chooses (Titan's RAW engine with its `variant` attributes, external functions in C++, or both).

The native run always uses SCE's codec, generated from the codec document, whichever binding the TTCN-3 side uses: the
two runs read the wire with two codecs, which is what the comparison needs (§2).

An event schema carried by a system port has no SCE codec and takes no binding: its messages cross the native
system adapter as values, as today, and its encoding is the test system's, which TTCN-3 permits an abstract test suite
to leave. The export declares its codec functions without an `encode` attribute (§1.4). The lane's reference set has
no codec for it, so a suite that runs in the lane carries codec types on its system ports (§12.4 of the lane, rewritten
by this record's second commit).

#### 1.3 The binding is declared in the test suite

```xml
<sce:import kind="codec" src="codecs/frame.scxml" as="Frame"/>
<sce:codec-binding type="Frame" ttcn3-module="proto_types" canonical="true"/>
```

`<sce:codec-binding>` is a child of the `test-suite` root. `type` names an imported codec that a system port of a
configuration of the suite carries; `ttcn3-module` names the consumer's module, a TTCN-3 identifier under the name
contract (§4.5); `canonical`, `false` where it is not written, states that the module's encode writes the one encoding
the codec document writes, which the encode check holds (§2.5). A codec type with no `<sce:codec-binding>` has its
reference binding. Refused, as `test-profile/codec-binding`: a `type` that is not a codec, or that no system port of
the suite carries; a type bound twice; and a type the closures of two modules reach (below). A consumer binding of an
event schema is refused by the same code: the native run would have no codec to read the same octets with, so the
binding would buy nothing the comparison can use.

The closure of a consumer module is every type its bound message types reach, but the integer types. A type in the
closures of two consumer modules, or of a consumer module and a type the types module defines (the record view of a
reference-bound type, or a type a template, a component variable or another port's message reaches outside the
closure), is refused: TTCN-3 has one definition of a name, and a consumer's codec needs its `variant` attributes on
the definitions its encoding reads.

Why the suite, and not a lane manifest:

- **The export is a function of the documents.** The binding changes the export's text: which module defines a type
  and its codec functions, and what the behaviour module imports. `docs/SCE_CODEGEN_DETERMINISM.md` and TP §9.5
  ("Text") make the export a function of the documents and the generator, and the witness relates every place of the
  modules to a construct of the documents (TP §9.4). A manifest outside the documents would make the export a
  function of a file the validator does not read.
- **SCE reads no file of the downstream.** `docs/SCE_TTCN3_LANE.md` §2.4 forbids it, and the native run and
  `check-trace` need to know which types are codec types. A manifest in the downstream is out of SCE's reach; one in
  SCE beside the suite is a second document kind, outside the authoring grammar and `check`, saying what the suite can
  say.
- **ADR 0091 put the same kind of choice in the suite.** A test case's feature selection is written on its
  `<sce:execute>` in the suite, as TTCN-3's control part writes it, and not in a configuration of the lane. The
  binding is a property of the suite's executable test suite, which is the suite's export.

Why the suite and not the port type or the system port: a `test-port-type` is shared by connected and mapped ports
and by several suites, and a binding concerns the system interface of one suite. A system port is finer than a type:
two system ports carrying one type under two bindings would need two definitions of one name in one module, which
TTCN-3 does not have. One suite, one types module, one definition and one codec per type.

A suite that is run both with the reference bindings and with a consumer's is two suite documents. A suite document
is its imports, its `<sce:execute>`s, its module parameters and its bindings, so the second one is a few lines that
import the same test cases.

#### 1.4 What the export writes

- **E1** gains the codec document: a reference-bound codec message type is its record view's `type record`, with the
  attribute `with { encode "<encoding>" }`, where `<encoding>` names the encoding rules and their version:
  `sce-cbor/2`, `sce-content-line/2` (`/3` once ADR 0104 lands), `sce-positional` (no format is written on a
  positional document). The records the record view holds that no document declares (§4.1) are written beside it,
  with no attribute. A consumer-bound type and its closure are not written into the types module.
- **The codec functions** are declared for each type a system port of the suite carries, and for no other: a connected
  port does not encode. For a reference-bound codec type and for an event schema they are declared in the types
  module, as today; for a consumer-bound type, the consumer's module defines them.
- **E16 (new)**: the consumer bindings of the suite. The behaviour module imports each consumer module once, after the
  types module, in the order of the modules' names: `import from proto_types all;`. The witness names each import as a
  place of the kind `import` of one E16 entry, whose construct is the suite's root, as the integer types are E1's
  places under the suite's root. The validator's form check holds each import to a module a `<sce:codec-binding>`
  names, and each module so named to one import.
- **The manifest** states every type, a consumer module's types among them with the member `module`, and each codec
  function pair with its binding (§4.6). The validator reads SCE's two modules; a consumer's module is held to the
  manifest by the lane before it runs (DD §11), which is how C2 asks a replaced types module to be held. TP §9.3
  obligation 6 ("the types module and the templates denote the same sets of values") then holds for a consumer module
  through the manifest and the lane's check, not through the validator, and TP §9.3 says so.

### 2. Wire bytes in the trace

#### 2.1 An input holds a value or its octets

Each input record of `sce-test-trace.v1` holds exactly one of:

- `value`, the message in the canonical value form of TP §12.5, as today;
- `octets`, the message as it was on the wire, in the byte form of TP §12.5: the octets in upper-case hex, two digits
  each, the empty text for no octets. One input is one message, so a decode must take every octet of it.

An input holds `octets` only for a codec message type; `octets` for an event schema is refused (§2.6). The trace also
gains `outputs`, written by a recorder (§3): the messages the run sent to its system ports, each with `at`, `port`,
`type` and one of `value` or `octets`, in the order they were sent. A player replays `inputs` and does not deliver
`outputs`; a reader holds them to their form and order. Both are additive to a `pre-release` surface.

#### 2.2 A codec message crosses the system adapter as octets, on both sides

As TRI places it, a message of a codec type crosses the system adapter encoded, in both directions and on both sides,
whatever form the trace gives it in:

- **An `octets` input** is decoded at its instant (TP §12.4 step 1), in the order of the trace: the native run with
  SCE's codec, generated from the document, the TTCN-3 run with its binding's `dec_R`.
- **A `value` input** of a codec type is encoded and then decoded, at its instant: the native run with SCE's codec,
  the TTCN-3 run with its binding's `enc_R` and then `dec_R`. A value input of an event schema is delivered as a
  value, as today.
- **A send** of a codec type to a system port is encoded: the native run with SCE's codec, the TTCN-3 run with its
  binding's `enc_R`.

The decoded value is the message the run delivers; it is the value its templates match and its log writes. On the
native side the codec's door is the unit of the test configuration, the home of the system ports' readers already
(`docs/SCE_TTCN3_LANE.md` §10.5): for each codec type a system port takes, it declares `decode_<type>` (octets to the
record view, through the codec's generated decode and the conversion of its value to the record view) and
`encode_<type>` (the reverse), each generated from one walk of the record view that every backend's generator shares,
as `canonical_form` is shared (TP §12.5). The system adapter interface of each runtime gains the octets of a codec
type in both directions beside the value of an event schema (TP §12.2).

#### 2.3 A codec failure is `error`

*Amended 2026-12-26 (the last amendment below): the octets of an input that no codec reads are a message of the test
case and no codec failure. This section holds for a value the test case sends, and for a value an input hands.*

A decode that refuses the octets, that needs more octets than the input holds (`dec_R`'s 2), or that leaves octets
unread, and an encode that refuses a value, are a codec failure: P13's "a codec or adapter failure", `error`, on both
sides alike. The failure is recorded as a dynamic error is (TP §12.5): a `verdict-set` with `error` and no reason, of
the component whose port the system port is mapped to for an input, and of the sending component for a send, after
that send's `message-sent`; nothing more is delivered, and the test case ends with `error`. A test that wants to judge
a malformed frame rather than stop on it maps a port whose message type holds the frame as a byte string, which every
octet sequence decodes into.

The TTCN-3 side must write the same records in the same order, which the downstream's binding and logger plugin keep
(DD §9.3): a send is logged before its encode, and a refusal of `enc_R` or `dec_R`, or octets `dec_R` leaves unread,
is raised as a dynamic test case error, which the plugin writes as the `verdict-set` above.

#### 2.4 The log records each decoded input: `message-detected`

`sce-test-log.v1` gains the record `message-detected`, with `component`, `port`, `type` and `value`: written when the
run appends a message from the system adapter to its port's queue (TP §12.4 step 1), after it is decoded, before any
snapshot of the round; `component` and `port` are the component and its port the system port is mapped to, and
`value` is the decoded value in the canonical form. It is TCI's event of a message detected at a port (`tliMDetected_m`
of ES 201 873-6's test logging interface, a name slice D1 checks against the text with the others). It is written for
every input, an event schema's included, so the native writer has one rule. (Amended 2026-12-26: of an input no codec
reads it holds `octets` in place of `value`.)

Without it the two codecs' readings are compared only where a branch takes the message (`message-received`), which is
after matching: a message that decodes to two values, one of which no template matches, shows as a difference of
behaviour some rounds later, or not at all where the message stays in its queue until the test case ends. With it,
C3 compares every decoded input at the instant it was decoded. The record changes the expected log of every run whose
system adapter delivers an input, `answers_the_job.json` among them, so it lands on all seven writers at once (step 4).

The log records values only. The octets of an input are the trace's, the same bytes on both sides by construction, and
writing them into the log would add nothing to C3.

#### 2.5 The encode check: a check of the codecs beside C3, not part of it

Both runs encode each send of a codec type. Where both encoders write one canonical encoding, the lane compares the
two runs' octets of each such send. This is a separate check of the lane, the **encode check**, and not part of C3:

- **C3 is the executed half of the export's theorem** (ADR 0091 §1, TP §9.3), whose observables are values: the
  messages sent and received on each port, the timeouts and the verdict. An encoding is not an observable of the
  abstract test suite. Folding bytes into C3 would make a disagreement of two codecs read as a failure of the
  translation, which is what C3's `error` asserts.
- **Its subject is a pair of codecs, not a test case.** A divergence of two encoders shows on every test case that
  sends that value; the check reports it once per type and value, naming the test cases.
- **It is conditional, and C3 is not.** Two encoders may disagree on bytes with neither wrong, where the encoding
  admits several spellings of a value (BER beside DER). SCE's encodings each write one: CBOR's deterministic encoding
  (SCE_FORGE.md §4.6.1, RFC 8949 §4.2), content-line's one folding (§4.6.4), a positional layout's bytes with every
  derived element derived (ADR 0058). A reference binding implements those rules and is canonical by construction; a
  consumer binding is canonical where its `<sce:codec-binding canonical="true">` says so, and is not checked
  otherwise.

The check compares the `outputs` of the two runs' records (§3) of a test case whose logs C3 found equal: the `n`-th
output of each, on the same port and of the same type, where both carry `octets` and the binding is canonical. A
difference names the test case, the instant, the port, the type and both octet strings; the lane's run fails, and no
verdict and no log changes. A test case C3 failed is not judged by it.

#### 2.6 `check-trace`

`sce-codegen check-trace` reads `octets` and `outputs` with the Rust reader and refuses, beside the refusals of
`docs/SCE_TTCN3_LANE.md` §10.2: an input or an output that gives `octets` for a type that is no codec type
(`test-profile/trace-octets`, new); an output on a port that is no system port, or of a type its port's `out` list
does not name (`trace-port`, `trace-type`, at `/outputs/<n>`). It does not decode: a codec failure is an outcome of the
run that both sides must reach alike (§2.3), not a malformed trace, and a recorded trace of an implementation that
sent a malformed frame is a correct trace.

#### 2.7 What this closes

The two items of `docs/SCE_TTCN3_LANE.md` §14: SCE's generated codecs now read the same bytes as the binding in every
octets input, and write bytes the encode check compares; a positional message type is bound by a consumer's module
now and by the reference positional binding once ADR 0100 lands.

### 3. The recorder

A recorder is a system adapter that wraps another and records, at the boundary of TRI, what crosses it: every input,
as the octets received for a codec type and as the value for an event schema, at the instant the run delivered it (the
`NOW` of TP §12.4 step 1, not the time the bytes reached a socket), and every output, as the octets the encode wrote
for a codec type and as the value for an event schema, at the instant it was sent, once the adapter it wraps has taken
it (amended by ADR 0247, D8: a message whose send failed has not crossed). It records every mapped port,
those of the test management protocol and of any other test control among them: the replay must reproduce the run's
inputs whole, and an indication of an upper tester steers the run as much as a frame of the implementation does. It
writes one `sce-test-trace.v1` per test case, `inputs` and `outputs`, which either executor replays.

Each executor is recorded by a recorder at its own adapter boundary, since neither can tap the other's:

- **The TTCN-3 executor**: the downstream's recorder (DD §8.1), in its test ports, between the transport and `dec_R`
  inward and between `enc_R` and the transport outward.
- **The native executor**: a recording adapter in each of the seven test runtimes, which wraps any system adapter, the
  trace player or a consumer's live one. The runner writes the record of each test case when it is given
  `--record-dir <dir>`, `<test case>.json` each (`docs/SCE_TTCN3_LANE.md` §4); a consumer's live executor wraps its
  own adapter in it. The record of a replay holds the inputs as they crossed: a value input of a codec type is recorded
  as the octets its encode wrote.

### 4. The TTCN-3 types of a codec's value

The record view of a codec of each encoding is given by the tables below. Each row is a type of the type grammar,
which TP §6.3 already exports; the rows add only the records no document declares and the rule of absence.

#### 4.1 Content-line

| Entry | Type of the record view | TTCN-3 |
|---|---|---|
| a single-valued `string` with `sce:max-size` N | `string[N]` | `universal charstring`, its bound stated as TP §9.5 states one |
| an integer, a `bool` | its type | the integer type of its width, `boolean` |
| an enum entry, `enum:E` | `enum:E` | the `enumerated` of E's document (§4.2) |
| a single-valued property with `sce:separator` | `list<T>[m..V]`, `V` its `sce:max-values` | `record length (m .. V) of T` |
| a repeated property, no parameter, no separator | `list<T>[m..C]`, `C` its `sce:max-count` | `record length (m .. C) of T` |
| a repeated property with a parameter or a separator | `list<record:L>[m..C]`, `L` its line record | `record length (m .. C) of <codec>_<entry>_line` |
| a parameter of a single-valued property | its type | a field of the codec's record |
| `optional<T>` on a single-valued entry or parameter | an optional field | an `optional` field, `omit` where absent |

`T` is the type of one value (`string[N]`, an integer, a `bool` or an enum). `m` is 1 where the entry is required,
since a required entry of any list shape needs a line (SCE_FORGE.md §4.6.4), and 0 where it is `optional<…>`. A list
entry that is optional is a list that may be empty, not an optional field: the codec has one wire form for "no line",
the empty list, and a record view with both `omit` and the empty list would give one wire form two values, so a value
decoded from its own encoding would not be the value encoded.

**The line record** `L` of a repeated property is `type record <codec>_<entry>_line { … }`, the record the codec
itself gives each line (`<Codec><Entry>Line`, SCE_FORGE.md §4.6.4): each parameter of the property, by its entry's
id, in declaration order, optional or required per line as its type says (ADR 0014), then the line's value, by the
property entry's own id, of type `T`, or `record length (1 .. V) of T` where the property has a separator; the value
is never `optional`, since a line holds one. For `tests/forge/resources/codec_content_line_records.scxml`:

```ttcn3
type record codec_content_line_records_attendee_line {
  universal charstring attendeeCn optional, // at most 24 bytes of UTF-8
  universal charstring attendeeRole, // at most 16 bytes of UTF-8
  universal charstring attendee // at most 40 bytes of UTF-8
}

type record codec_content_line_records_exdate_line {
  universal charstring exdateTzid optional, // at most 24 bytes of UTF-8
  record length(1 .. 3) of universal charstring exdate // at most 20 bytes of UTF-8
}

type record codec_content_line_records {
  universal charstring uid, // at most 24 bytes of UTF-8
  record length(0 .. 3) of codec_content_line_records_attendee_line attendee,
  record length(0 .. 3) of codec_content_line_records_exdate_line exdate,
  record length(0 .. 4) of universal charstring categories, // at most 12 bytes of UTF-8
  record length(0 .. 2) of universal charstring geo // at most 16 bytes of UTF-8
} with { encode "sce-content-line/2" }
```

The line's value is named by the entry's id, and not `value` as the codec's generated record and the oracle name it:
`value` and `values` are words the export reserves (`ttcn3_export::names::RESERVED`; `value` is a keyword of -1), and
the entry's id is a name of the document, which the name contract prefers to any name the export makes. The
conversion between the codec's value and the record view (§2.2) renames the one field.

Refused by name (`generate/unsupported-feature`), as having no type of the profile, whose types are bounded (TP §6.3):
a `string` entry with no `sce:max-size`, and a repeated property with no `sce:max-count`. Refused as TP §9.5 refuses
them in any record: an enum of an open set.

#### 4.2 An enum entry: no name is mangled

An enum entry's TTCN-3 type is the `enumerated` E1 writes for its enum document (TP §9.5), with the variants' declared
names and numbers. The text a variant is written by on the wire (its `sce:text`, `NEEDS-ACTION`, else its name) is
the encoding's: the binding reads it from the enum document, as SCE's codec reads it from the same table, and it never
names anything in TTCN-3. There is no name-mangling contract because there is no mangling: the contract is TP §9.5's
identity, every name the export writes the document's own, and a name TTCN-3 cannot take is refused
(`test-profile/export-name`), never renamed. A mangling (`NEEDS-ACTION` to `NEEDS_ACTION`) would give one variant two
names, the document's and the module's, which the log, the witness and a consumer's module would have to map, and it
would collide where two texts differ only by the characters it replaced; the texts are unique under ASCII case folding
(ADR 0015) and nothing makes them unique after a replacement.

#### 4.3 CBOR

ADR 0101 gives a CBOR entry the whole type grammar, so a CBOR codec's record view is its entries as the fields of
`type record <codec>`, by their ids, in declaration order (the keys are the encoding's, as a `variant` would be), each
of its own type, which TP §6.3 already exports:

| Entry type | TTCN-3 |
|---|---|
| an integer, `bool`, `enum:E` | as TP §6.3 |
| `float32`, `float64`, at any depth | none: no type of the profile (TP §8.1) |
| `string` with `sce:max-size` N, `bytes` with `sce:max-size` N | `universal charstring`, `octetstring`, bound stated |
| `bytes` with `sce:length` N | `octetstring`, its exact length stated in the manifest (`min_octets` = `max_octets` = N) and in the comment |
| `record:R`, at any depth | the `record` of R's event schema |
| `union:U` | the `union` of U, one alternative per case (ADR 0092) |
| `list<T>[m..N]` | `record length (m .. N) of T` |
| `optional<T>` as an entry, or as a field of a record at any depth | an `optional` field, `omit` where absent |

A list of `optional<T>`, and `optional` anywhere a TTCN-3 field is not, are refused by the export, as TP §9.5 refuses
them in an event schema, and by the export alone: the native run carries the list in a codec's message as it does in an
event schema's, an absent element `null` in its place (TP §12.5). A float is in the view, which is the codec's value and
nothing else, and is refused by name wherever a form of the profile is asked of it: by the export, and by the door of a
configuration that carries the codec (amendment of 2026-12-27). A `string` or `bytes` with no bound is refused by name (`generate/unsupported-feature`): it has no type of
the profile, as on content-line.

#### 4.4 Positional, once ADR 0100 lands

A positional codec is a message type from step 2 of the landing order, since the amendment of 2026-12-21, which
derives its record view there; step 5 generates it on Rust and step 6 on the other backends, each of which refuses it
by name until then. The TTCN-3 export refuses a positional codec bound to no consumer's module by name
(`generate/unsupported-feature`, naming this record's step 8) until step 8, after ADR 0100 lands, writes its rows. Its
record view is its presented value (ADR 0058 §1), and every derived element is the encoding's, not a field: a length,
a count, a flag a gate or an arm derives, a fixed value (ADR 0100 §3) and a tag are what a consumer's RAW module
states with its own attributes (`LENGTHTO`, `PRESENCE`, `TAG`, `CROSSTAG`) and the reference binding reads from the
document. A presented field is a field of its type; an embedded body a field of the body's record view; a
`<sce:repeat>` and a chain a `record length (m .. n) of` the entry's record view; a variant a `union` of its arms, each
named by the document's name of its arm, an arm with no body `record {}`; a gated field an `optional` field. Step 8
writes the rows into TP §9.5, with the made names of a gate group and of a default arm's alternative under the rule of
§4.5, and holds them to ADR 0103's descriptors of the same elements.

#### 4.5 The name contract

TP §9.5's contract is unchanged: identity, and a refusal where TTCN-3 cannot take a name. It gains:

- among the names the export makes, `<codec>_<entry>_line` for each line record, `<codec>` the codec's unit name and
  `<entry>` the entry's id as written; where it collides with a name of the documents, the written one is refused, as
  for every made name;
- among the names of the documents, each consumer module named by `ttcn3-module`, which is in the scope of the module
  definitions: it must be a TTCN-3 identifier, not a reserved word, and distinct from the names of the two modules and
  of every definition;
- the record view's fields, which are the codec's entry ids, and the line record's, which are entry ids too.

#### 4.6 The manifest

`sce-ttcn3-types-manifest.v1` (`pre-release`) gains, each member additive:

- on a `record`: `event` becomes optional (a line record travels as no event); `line`, on a line record, names the
  codec type and the entry it is the line of; `module`, on a type a consumer module defines, names that module;
- on an `octetstring`: `min_octets`, where the codec states an exact length;
- on each entry of `codec`: `binding`, absent for an event schema (its encoding is the test system's), else one of the
  two kinds; `codec` lists only types a system port carries (§1.4), which removes entries a suite with a connected
  port of a type no system port carries had before, a change the `pre-release` status admits.

```json
{"kind":"record","name":"codec_content_line_records_attendee_line",
 "line":{"codec":"codec_content_line_records","entry":"attendee"},
 "fields":[{"name":"attendeeCn","type":{"kind":"universal charstring","max_utf8_bytes":24},"optional":true},
           {"name":"attendeeRole","type":{"kind":"universal charstring","max_utf8_bytes":16},"optional":false},
           {"name":"attendee","type":{"kind":"universal charstring","max_utf8_bytes":40},"optional":false}]}

{"type":"codec_content_line_records","encode":"enc_codec_content_line_records",
 "decode":"dec_codec_content_line_records",
 "binding":{"kind":"reference","encoding":"sce-content-line/2","document":"codecs/records.scxml"}}

{"type":"frame","encode":"enc_frame","decode":"dec_frame",
 "binding":{"kind":"consumer","module":"proto_types","canonical":true}}
```

`document` names the codec document as the witness names a document (relative to the suite's directory, or by its
`sce:std/` name), so the binding finds the document it reads the format's parameters from. `encoding` is the text of
the type's `encode` attribute.

### 5. The lane document

`docs/SCE_TTCN3_LANE.md` is edited in the commit after this one:

- **§1, the third condition.** The TTCN-3 side's codecs run on a library neither SCE nor Titan wrote, or on an
  implementation written in the downstream from the specifications without reading SCE's codec sources, or, for a
  type a suite binds so, on a consumer's module. The three are not equally independent, and the condition says how:
  a library written from the RFC by others (libcbor) reads the format apart from SCE's generator and apart from SCE's
  page; a binding written clean-room from SCE's page reads it apart from the generator only, so it removes the
  generator's defects from the comparison (C2's first kind, an independent encoding engine) and shares any error of
  the page, on both sides of the wire where the comparison cannot see it; a consumer's module written from the
  protocol's requirements by another author is C2's second kind, an independent protocol reading. Agreement is
  evidence to the extent of that independence and no further (ADR 0091 C2).
- **§2.1**: the reference bindings, without libical; a consumer's binding is not the downstream's.
- **§3**: the licence of libical and MPL-2.0 is removed; libcbor stays, and a consumer binding is the consumer's
  code under the consumer's licence. `LICENSE-THIRD-PARTY.md`'s section on the lane says the same.
- **§8**: the summary of the reference set, without libical.
- **§12.4**: the corpus's codec documents and its octets traces, per §1 and §2.
- **§14**: the two open items closed by this record, and the move off libical among what is closed.

## Conformance

Each property lands with the step that makes it hold, and is held on every backend from the landing that gives the
backend the step.

- **C-1. A codec is a message type through its record view.** `sce-build/tests/a_codec_is_a_message_type.rs`: the
  record view of every content-line and CBOR codec of `tests/forge/resources` that has one is the table of §4 (each
  row by a fixture: an enum entry, a separator list, a repeated property with a separator, line records, optional and
  required lists, a CBOR record at depth, a union, an exact-length byte string); each refusal of §1.1 and §4 by name.
- **C-2. The record view is the oracle's value.** For every decoded case of the `codec_content_line_*` and CBOR
  entries of `numerical_reference.json`, the decode of its `encoded` bytes by the Rust codec, converted to the record
  view, writes the canonical form of the case's `decoded` value, an absent entry left out and the line's `value` named
  by its entry: the conversion is checked against the independent models, not against itself.
- **C-3. The binding is the suite's.** `a_codec_binding_is_declared_by_its_suite`: each refusal of
  `test-profile/codec-binding` (§1.3), and its row in the acceptance document's appendix
  (`acceptance_doc_covers_every_code`).
- **C-4. The export.** `a_test_suite_is_exported_to_ttcn3.rs` gains a suite whose system ports carry a content-line
  codec, a CBOR codec and a consumer-bound codec: the types module holds the record views with their `encode`
  attributes and their line records, no consumer-bound type and no codec function of a type only a connected port
  carries; the behaviour module imports the consumer module (E16); the manifest is held to its schema
  (`a_types_manifest_is_held_to_its_wire_schema`), the witness to its own; and every export of the fixtures is held to
  the validator (`a_ttcn3_export_is_validated_apart_from_the_exporter`), whose rule table and reader take E16 and the
  attribute.
- **C-5. The trace.** `a_test_trace_is_held_to_its_wire_schema.rs` gains `octets` and `outputs`, and refuses an input
  with both `value` and `octets` or with neither; `a_trace_is_checked_against_its_suite.rs` gains
  `test-profile/trace-octets` and the outputs' refusals of §2.6. Each backend's reader of a trace is held to the same
  refusals, in the words of the Rust one.
- **C-6. Each side's codec reads the octets.** Per backend: an octets input of each codec kind replays to the log the
  same value input writes; a value input of a codec type is encoded and decoded (a codec whose decode of its own
  encoding differs is caught by C-2 first); an octets input the codec refuses, one cut short, and one with an octet
  left over each end the test case with `error` at the input's instant, the `verdict-set` of §2.3 written; a send its
  codec refuses ends it after its `message-sent`. (Amended 2026-12-26: the three octets inputs are messages no
  template matches, held by the acceptance of that amendment.)
- **C-7. `message-detected`.** All seven log writers write it at the point of §2.4, and the seven runs of
  `answers_the_job` are held to the one expected log, which gains the record
  (`a_test_log_is_held_to_its_wire_schema.rs` and each backend's twin of it).
- **C-8. The record.** Per backend, the runner with `--record-dir` writes the record of each trace of the corpus, and
  the seven records of each are held to one expected record, byte for byte: the seven generated codecs of each codec
  kind encode the corpus's sends alike, which is the encode check run inside SCE across its own backends.
- **C-9. The corpus.** Every trace of the corpus replays to its expected log on every backend that generates its
  suite (`the_corpus_replays_to_its_expected_logs`), the octets traces of each codec kind among them, and a test of
  the corpus holds that every message type a system port of a runnable suite carries is a codec type and that each
  codec kind has an octets trace and a refused frame.

## Landing order

Each step is one or more landings; each keeps every lane green, and each landing that changes a generated tree says
which and regenerates it, where ADR 0097 has not yet moved the tree out of the repository.

### SCE

1. **This record**, and the lane document's edits of §5.
2. **The codec message type and its binding, in the build.** The xsd and the parser: `<sce:import kind="codec">` in a
   `test-port-type`, a `test-template`, a `test-component` and a `test-suite`, and `<sce:codec-binding>`; the derived
   record view of content-line and CBOR codecs, and its refusals (§1.1, §4); `test-profile/codec-binding` with its
   rows. TP §6.3 and §11.3 to §11.8 are amended. Tests: C-1, C-2 (Rust codec), C-3. A codec named as a message type is
   refused by name on every backend until step 5 or 6 lifts the refusal for it (TP §11.9's pattern). Landed
   2026-12-21, with the record view of binary codecs pulled in from step 8 (amendment of 2026-12-21).
3. **The export and the validator.** E1 for codec types with the `encode` attribute and the line records; codec
   functions for system-port types only; E16; the manifest's members and the witness's place `import`, with both
   schemas and their `SCE_WIRE_CONTRACTS.md` rows; the validator's reader, form check and rule table. TP §9.2 to §9.5
   are amended. Tests: C-4. Landed 2026-12-21. The types module writes the record view of a CBOR or a content-line
   codec; a positional or a grammar codec bound to no consumer's module is refused by name in the export and is not
   read by the validator until step 8 writes its rows, and one bound to a consumer's module is exported, since the
   types module does not write it. The manifest's schema holds it in
   `every_manifest_the_export_writes_validates_against_the_wire_schema`, which C-4 names
   `a_types_manifest_is_held_to_its_wire_schema`.
4. **`message-detected` on all seven writers at once**, with the expected log, the log's schema and its row, and TP
   §12.5 amended. One landing, because the seven are held to one file. Tests: C-7. Landed 2026-12-21: each runtime
   writes the record where it appends an input to its port's queue, and an input it cannot queue writes only the
   dynamic error; every expected log of the corpus whose trace delivers an input gains it.
5. **The trace's octets and outputs, the codec door and the recorder, on Rust.** The trace schema, its reader and
   `check-trace` (`test-profile/trace-octets`, its rows); the codec message type generated on Rust (its record view's
   unit and the configuration unit's `decode_<type>` and `encode_<type>`); the octets path of the system adapter and
   the trace player; the recording adapter and the runner's `--record-dir`. The trace's row of `SCE_WIRE_CONTRACTS.md`,
   the lane's §4 and §10 and TP §12.2 and §12.4 are amended. Tests: C-5, C-6 and C-8 on Rust.
   First landing 2026-12-21: the trace's `octets` and `outputs` in its schema and its Rust reader, `check-trace`'s
   `test-profile/trace-octets` and its `/outputs/<n>` refusals, and the codec door of the Rust runtime: what crosses
   the system adapter (`Crossing`, a value or the octets of a codec type) and the decode and the encode a
   configuration's unit declares (`Codecs`, `CODECS`), with a codec failure ending the test case with `error`
   (C-6, held with a codec written by hand in the runtime's tests). Every generated configuration declares no codec
   type yet, so the octets of an input are refused as those of no codec type until the codec message type is
   generated on Rust.
   Second landing 2026-12-22: the codec message type generated on Rust. Each record the record view of a codec a
   template or a port type names derives is generated as a unit `<name>_message` of the set, with the union of the
   arms and the enum of their tag (`forge/generator/message_units.rs`). The configuration's unit declares the codec
   door of each positional codec type its system ports carry (a CBOR codec has its door since step 5c, and a
   content-line codec since step 5d), planned once for every backend (`forge/codec_door.rs`) and spelled
   in Rust (`forge/generator/rust_codec_door.rs`): the codec's own generated decode and encode at the default storage
   profile, and a conversion each way between the codec's value and the view's, which refuses a value past the bound
   of the other side; octets past the value are refused. A trace's octets input of a codec type is handed to the run
   as its octets. A test component that imports the codec holds every record the view derives, the enum its fields
   name and the enum of the tag of its arms. `codegen_matrix::CODEC_MESSAGE_BACKENDS` names Rust; every other backend
   keeps the refusal of step 2. Tests: `backends/rust/tests/tests/a_codec_message_crosses_its_door.rs` runs the
   fixture's suite AOT on the octets of a ping and of a catch-all frame (C-6 with a generated codec), and
   `a_codec_is_a_message_type.rs` holds the configuration's door and the tester's generation.
   Third landing 2026-12-22: the recorder and the runner's `--record-dir` on Rust. `RecordingAdapter`
   (`backends/rust/runtime/src/test/recorder.rs`) wraps any system adapter and records each input at the `NOW` the
   run takes it, a value of a codec type as the octets the configuration's door encodes it to, and each send to a
   system port as it crossed; `record_suite_with_traces` wraps each test case's player in it, and the runner writes
   each record with `--record-dir`. An input the adapter hands the run at the instant a dynamic error ends it is
   recorded, since it crossed; one due after the end is not. Every trace of the corpus has its expected record,
   `expected_records/<test case>.json` beside its expected log, written by `scripts/regen_corpus_expected_logs.sh`.
   Tests: C-8 on Rust, `the_corpus_replays_to_its_expected_logs.rs` and `a_test_suite_runs_through_its_runner.rs`,
   which also replay the records to the same logs; the recorder's own cases in its module; and
   `a_codec_message_crosses_its_door.rs`, which records a frame handed as its octets and as its value, both as its
   octets, and replays the record to the same log.

   Step 5b, **the octets message type** (amendment of 2026-12-23), on Rust and in the export: the send landed
   first, then the receive side.

   Step 5c, **the door of a CBOR codec** (amendment of 2026-12-27), on Rust: the door and the runs of C-6 land first,
   then C-2 through the generated codec. Both are built.

   Step 5d, **the door of a content-line codec** (the same amendment), on Rust, with its cases of C-2 and C-6. Built.
6. **The other six backends, one at a time**, each lifting the refusal of step 2 for itself as it lands, for every
   encoding steps 5 to 5d give a door; it follows step 4 of ADR 0162. *The order is that of docs/adr/0247, C++ first
   (amended 2026-12-27; it was the one S1 took):* a backend takes this step directly after its runtime has the system
   adapter of docs/adr/0247, D6, whose calls carry octets from their first version, so the author of an adapter
   changes their code once. A backend whose test profile matches no union yet
   (`codegen_matrix::TEST_PROFILE_UNION_BACKENDS`) refuses by name a codec message type whose record view reaches one,
   as it refuses an event schema that does. Tests: C-5, C-6 and C-8 on each.
   *The recorder of C++ lands before its codec door (2026-12-27)*, since docs/adr/0247 step 5 needs it: `RecordingAdapter`
   (`sce/include/test/Recorder.h`), `recordSuiteWithTraces` and the runner's `--record-dir`, with C-8 over the suites
   C++ generates. It keeps octets as octets and a value in its canonical form; a value handed for a codec type is kept
   as the octets its door encodes it to once C++ has the door.
7. **The corpus.** Codec documents for the message types of the system ports of the runnable suites, CBOR and
   content-line; octets traces of each codec kind with a refused frame among them; value traces of a codec type; the
   expected logs and records. Tests: C-9.
8. **Positional message types**, after ADR 0100 lands: the record view of a positional codec (§4.4), derived from step
   2 since the amendment of 2026-12-21, with its rows written into TP §9.5, the native conversion on each backend in the order of step 6, and octets traces of a
   positional codec in the corpus.

### Downstream (`sce-ttcn3-titan`)

Named here as slices of the downstream; DD §13.2 numbers them and may split them further.

- **D6. Bindings by type.** The reference bindings read each codec function pair's `binding` from the manifest and the
  codec document it names, and refuse an `encoding` they do not implement by its text (the content-line binding
  refuses `sce-content-line/3` until it implements ADR 0104's format); the lane holds a consumer module to the
  manifest before it runs and compiles the consumer module the suite's E16 imports; the positional reference binding,
  written from SCE_FORGE.md §4.6 without reading SCE's codec sources, after ADR 0100 lands, held to SCE's positional
  oracle whole as the content-line binding was.
- **D7. Octets at the test ports, and the recorder.** The test ports decode each input of a codec type with `dec_R`
  and encode each send with `enc_R` (§2.2), and the trace player hands an octets input to `dec_R` and a value input to
  `enc_R` then `dec_R`; a codec failure is the dynamic error of §2.3, and an octets input `dec_R` does not read whole is
  enqueued as an `unreadable_octets` (the amendment of 2026-12-26); the logger plugin writes `message-detected`; the
  recorder of DD §8.1 writes `inputs` and `outputs` of every mapped port (§3).
- **D8. The encode check** of §2.5, in the lane runner beside C3, reported apart from it.

D6 and D7 need SCE's steps 3 and 5 at the `SCE_PIN` they move to; D8 needs step 5 and D7.

## Consequences

- A protocol's conformance suite can run in the lane with a TTCN-3 codec of its own: the native run reads the wire
  with SCE's codec of the protocol, the TTCN-3 run with the consumer's, and C3 compares what each read from the same
  bytes. That is C2's second kind of independence, which no reference binding gives.
- SCE's generated codecs are in the lane: every octets input is a differential test of SCE's codec against a binding,
  and C-8 holds SCE's seven backends to one encoding of every send of the corpus.
- The native system adapter interface carries octets for a codec type, which is TRI's shape and not the value-carrying
  shape TP §12.2 had. A consumer's live adapter for a codec type moves bytes and no longer encodes, since the run
  does.
- Every log of a run with system inputs gains `message-detected` records, and every expected log of the corpus
  changes once (step 4).
- A message type's value is read by one more walk in every backend's generator, the conversion between a codec's value
  and its record view; it is the price of keeping the profile on one shape of record.
- A suite run under two bindings is two suite documents.
- The lane's independence is stated per binding (§5); a reader of a lane report learns how far the agreement it shows
  goes.

## Alternatives rejected

- **A lane manifest that names each type's binding.** The export would stop being a function of the documents, the
  validator could not check it, and SCE would read the downstream's file or keep a second kind of document outside
  its grammar (§1.3).
- **A command-line option of `export-ttcn3` that names bindings.** Two exports of one suite would differ by an input
  no document records, and the witness would name places no construct accounts for.
- **The binding on the port type or on the system port.** Too coarse and too fine respectively (§1.3).
- **An event schema for each message, and a codec document checked to agree with it.** Each field stated twice, and a
  third reading to hold the two together.
- **A codec document that encodes a named event schema**, the ASN.1 split of abstract syntax and encoding rules. It
  would re-express every codec as an encoding of a schema, leave a positional codec's derived elements, flags and
  arms without a field in that schema, and turn the consumer's codec documents into two documents each. The codec
  document is a data description that defines its infoset, as ADR 0100 takes it, and the record view is that
  infoset.
- **The codec's own generated type as the message.** Each backend's codec value has its own shape, a storage profile,
  a borrowed form or fixed buffers, and the profile's walk would read each (§1.1).
- **Octets in the log.** The two sides log the same input bytes by construction, so C3 would gain nothing; and the
  octets of a send would make C3 compare encodings, which §2.5 keeps apart.
- **The encode check inside C3** (§2.5).
- **Decoding a trace in `check-trace`.** The build does not run generated codecs, and a decode failure is a run's
  outcome, not a malformed trace (§2.6).
- **A decode failure as a message that does not match.** The message would stay at the head of its port's queue and
  block every receive branch of that port (TP §5, a receive examines the head), so the run would end on its guard
  for a reason it does not name; and ADR 0091 §4 makes a codec failure `error`. (Chosen after all, with the log naming
  the octets: the amendment of 2026-12-26.)
- **The native run decodes inputs and does not encode sends.** A send the TTCN-3 side's encode refuses would end that
  run with `error` and the native run with a verdict, and C3 would report the difference without its cause.
- **Keeping libical, with its output corrected around it.** A library that does not implement the format would be
  wrapped in a second implementation of the format, and the wrapper, not the library, would be the codec.
- **Mangled enum names** (§4.2).
- **`value` and `values` as the line record's field names**, as the codec's record and the oracle name them: both are
  reserved, and the entry's id is a name of the document (§4.1).

## Questions left open

None. Decided 2026-11-14; the first step is 2 above. The name `tliMDetected_m` and the shape of TRI's message
operations are checked against ES 201 873-5 and -6 in the downstream's slice D1, as the lane's other TRI and TCI names
are, and the downstream design is corrected there where the texts differ.

## Amendment, 2026-12-21: a binary codec is a message type, and step 2 landed

A consumer asked for a port of a `test-port-type` to carry its protocol's binary messages, written as its own codec
documents. Until step 8 such a port needed a second schema written beside each codec, the duplication §1.1 rejects
("an event schema for each message, and a codec document checked to agree with it"). The record view of §4.4 is a
function of the codec document alone; what step 8 waits for is ADR 0100's descriptors and the export's rows, not the
view. So the view is derived from step 2 for every codec whose value is read from its octets alone, and step 8 keeps
the rest: the rows of TP §9.5, the native conversion on each backend, and the corpus.

**One derivation.** `sce-build/src/forge/record_view.rs` derives the record view once, for the two readers of a
codec's value: the row of a link (ADR 0111, D1), which reaches a positional codec's fields under the names
`<Codec>View`, as before, its refusals in their words; and a message type, which reaches every value below, each
record named by the codec's unit name. A link's row and a message type read one derivation, so a codec the two share
has one view.

**What a binary codec's view holds** (§4.4, as a message type reads it):

- a presented field of its own type, a variable-length integer of its declared integer type, a field of an
  enumeration a value of that enum, read in the scope of the codec's imports;
- an embedded body a field of the body's record view, made once;
- a chain of entries (`<sce:tlv-chain>`) a `list` of the entry's record view, bounded by its `max-depth`, the number
  its limit takes; a gated list `optional<list<T>[N]>`;
- a variant the field `arm` of the union `<codec>_arm`, one case per arm, named by the alias the codec reads the
  arm's body by and numbered by its tag, holding the body's view, or nothing for a body of no field; the catch-all arm
  (`<sce:default>`) the case `other`, numbered one past the largest tag, whose record `<codec>_other` holds the tag it
  read and then the body's fields. The tag is a value of the enum `<codec>_arm_tag`, the narrowest unsigned integer
  that holds every number. `other` and not `default`, which is a TTCN-3 keyword (§4.5);
- no element the encoding derives: a length, a count, a tag, a flag a gate or an arm reads.

**Refused by name** (`generate/unsupported-feature`, naming the element and why): a codec that takes a flag input
or its variant's tag from its caller, whose value is not read from its octets alone; a field whose bound the build
fixes; a flag the encoding derives from a field that holds other bits (a gate's flag, a fixed flag, a part of a tag),
and a chain ended by a flag of its entries, since a record holds no part of a field; a catch-all arm whose tag is a part
of a byte; two arms that read one body by one alias, whose cases would take one name (import the body once per arm);
and a text read by a grammar (`sce:encoding="grammar"`), whose value no table of §4 gives a record. Two records the
views derive under one name are `validation/duplicate-id`. (The amendment of 2026-12-22 lifts the refusals of a flag in a
field that holds other bits, of a chain ended by a flag of its entries and of a catch-all arm whose tag is a part of a
byte.)

**Step 2 as it landed.**

- The xsd and the parser take `<sce:import kind="codec">` in a `test-port-type` (a `<sce:message>` names one), a
  `test-template` (`record:<alias>` names one), a `test-component` (the view types the received message, as an
  imported schema's record does) and a `test-suite`, and `<sce:codec-binding>` (`TestSuiteModel::codec_bindings`).
- `test-profile/codec-binding` holds the rules of §1.3, with its rows in `SCE_ERROR_CONTRACT.md`, the diagnostic
  schema and the acceptance document's appendix. A closure is every record, union and enum the bound types reach, each
  told by its document; the types module's are what a message type no binding binds, a template and a component
  variable reach outside the closures.
- A codec named as a message type is refused by name where it would be generated: a template of one and a component
  that uses it (every backend), a configuration whose system port carries one, and the export of a suite that imports
  one. Step 3 lifted the export's refusal for a CBOR or a content-line codec, and step 5 the generators' on Rust
  (`codegen_matrix::CODEC_MESSAGE_BACKENDS`), a configuration's for a positional codec alone (step 5c lifted it for a
  CBOR codec, and step 5d for a content-line one); the other six keep it until step 6 lands on each.
- C-1 and C-3 are `sce-build/tests/a_codec_is_a_message_type.rs`. C-2 holds every decoded case of the content-line
  and CBOR codecs of `numerical_reference.json`, converted to the record view, to the reader of the canonical form a
  trace's input is read by (`trace_check::read_canonical`); the Rust codec's own decode converted to the view is
  generated with the door of each encoding, steps 5c and 5d, which write the conversion, and holds C-2 through it:
  `backends/rust/generator-judged/tests/judged/a_codec_message_is_the_value_the_reference_decodes.rs`.
  `codec_cbor_composed` is outside C-2: a float has no type of the profile (TP §8.1).

## Amendment, 2026-12-22: the bits a header shares, a chain its entries end, and a tag in a part of a byte

A protocol packs its message's identifier and the flags that announce what follows into one header byte, ends its
chain of extensions by a flag of each entry, and reads a message's identifier from the first byte of the message's
own body. Three refusals of the amendment of 2026-12-21 stood in the way of such a protocol, though each element they
refused is one the encoding derives or one the value says as a field of its own, which §1.1's rule, no element the
encoding derives, already decides. This amendment lifts them by that rule and adds the acceptance of a batch read to
the end of its frame.

**A flag in a carrier that holds other bits.** A carrier of flags none of which the encoding derives is held whole, as
before. Any other carrier is held by the flags the encoding does not derive, each a field of the view of its own,
`<carrier>_<flag>` in snake case: a `bool` of one bit, the narrowest unsigned integer that holds its bits otherwise.
The flags the encoding derives are the ones the codec's roles derive (a gate's flag, a fixed flag, the bits of a tag, a
flag bound to an input the body it is bound to says) and the ones the codec's holder writes (a chain's continuation
flag of its entries; the tag a variant reads from its arm's first byte). The roles are the ones the codec's encode is
printed by, each codec it holds read from its document (`codec_roles_of_document`), so a flag bound to an input a body
says is derived in the view as it is in the encode. A body whose fields its inputs gate holds each such field as an
optional one, as a gated field of any codec is, and a gated list is `optional<list<T>[N]>`. The codec's own encode
writes every derived bit back: the door writes a carrier from its parts with the derived bits clear, and a part of more
than one bit past its bits is a value the codec cannot carry, which the door refuses as a codec failure (§2.3). A
carrier of a derived flag that holds a bit no flag names stays refused by name, since no field of the view would hold
that bit. Which bits a carrier holds, by the form of its size, is the amendment of 2026-12-25.

**A chain ended by a flag of its entries** is a `list` of the entry's view, bounded by its `max-depth`, each entry
holding none of the flag: the chain sets it on every entry but the last, from its place in the list.

**A catch-all arm whose tag is a part of a byte.** The record `<codec>_other` holds the tag it read under the flag's
name, as the narrowest unsigned integer of the flag's bits (five bits are a `uint8`), whether the flag is one of a
carrier of the codec (`tag="header.enc"`) or of the arm's first byte (`tag="peek.mid"`, `<sce:peek-byte>`). The encode
refuses a value past the flag's bits, and one that names a declared arm's tag, which is that arm's value and would give
the view two spellings of one frame (the codec's own unknown-tag type, Rust's `<Codec>UnknownTag::new`). Where the tag
is read from the arm's first byte, the body of each arm holds none of that flag in its view, and the door writes the
arm's tag, or the tag the record of the catch-all arm holds, into the body's first byte, since the body's encode writes
the byte it holds; an arm whose view holds no field and whose body does not fix that flag is refused by name in the
door.

**A catch-all arm whose tag leaves flags out of its field** (`tag="header" tag-except="header.Z"`) is decided as the
part of a byte is: the record `<codec>_other` holds the tag it read as one number of the field's type under the
field's name, the bits `tag-except` leaves out clear. Those bits are their holder's, a chain's continuation flag of its
entries, or a field of the view where nothing writes them, and the encode writes them back from there. The encode
refuses a tag that sets a bit left out, and one that names a declared arm's tag, as for the part of a byte (the codec's
unknown-tag type). Where the body of the catch-all arm reads its own arm by bits inside the tag (`<sce:variant-dispatch>`
on its import, docs/adr/0100 §1.2), the record holds the body's arm beside the tag, and the encode refuses a value whose
body holds another arm than the one the tag's bits name (Rust's `<Codec>DefaultArm::new`). Such a body names an arm for
every value the bits can hold, a reserved one among them (docs/adr/0100 §1.2). The bundle of the fixture below holds
such an entry in a chain inside a list.

**A read to the end inside an element of a list read to the end.** A decode is greedy: an element whose own read runs
to the end of the frame (a list read until the frame ends, a tail) leaves nothing for an element after it, so a list
read to the end holds such an element only as its last. The document holds what it can by itself: a read to the end is
the last read of its codec, no field and no variant after it (`validate_codec_tail_is_last`, which held a tail to it
and now holds a list read until the frame ends, and `validate_codec_read_to_end_has_no_variant`), refused at the
element as `validation/attribute-rule-violated`. A value that places an element that reads to the end before the last
element of a list read to the end has octets that decode to another value: the codec's encode refuses it, a refusal of
the totality analysis (docs/adr/0065 §2) every printer writes, with a predicate per codec of whether a value of it
reads to the end. That refusal is the codec's, not the door's, whose conversion would otherwise hold a second rule of the codec, and it
is one rule: a read that ends only by the end of the frame, or whose extent its decode cannot tell, is followed by no
other read in the value it encodes. A value reads to the end where its last present read does: a tail, a list read
until the frame ends, a chain that ends with the frame (`terminate-on` `exhaust-or-depth`), a body no
`sce:length-from` bounds whose value reads to the end, the last entry of a list or chain whose value does, or the arm
a variant holds whose body does (`codec_end`, beside the encode plan). The encode refuses an entry that reads to the
end before another entry or a read, and an unbounded body that does before a read, as `read-to-end-not-last`
(`ReadToEndNotLast`), a refusal of the totality analysis, so a codec that holds such a place declares
`sce:encode-may-fail="true"`. Every backend prints the test, through a predicate of every codec a value of which may
read to the end that its holder asks: `{Codec}Wire::reads_to_end(src)` on Rust, `reads_to_end` of the codec's source
on C++ and Python, `readsToEnd` on Kotlin and Swift, `{Codec}ReadsToEnd` on Go and `{codec}_reads_to_end` on C11
(`SCE_FORGE_CODEC_READ_TO_END_NOT_LAST`). A backend that keeps the template's encode for a codec whose plan holds a form
its printer does not lower, or that does not bind a group the test would read, refuses such a codec by name. The document holds the same rule for a chain that ends with the frame: a read after one is refused at its
`terminate-on`. The conformance fixture `codec_read_to_end_list` holds a list of such entries and its refused values,
and the batch of the fixture below holds a carry before another unit refused.

**Acceptance.** The fixture of `sce-build/tests/fixtures/test_profile/codec_message/` gains an envelope, a variant
that reads the five-bit identifier at bit 0 from its arm's first byte, over a call (a header byte of a fixed identifier
and three derived flags, a body whose two fields two of them announce, a variable-length integer, and a chain of
extensions ended by an entry flag and gated by the third) and a cast (a header that holds two flags the value says),
with a catch-all arm; an extension whose variant is on a two-bit flag of its header, with a catch-all arm; and a batch,
a list of units read to the end of the frame, each unit a variant on the five-bit identifier of its header, whose last
unit may be a carry that reads its envelopes to the end; and a bundle, a list of items read to the end of the frame,
each item holding a chain of attributes ended by the flag Z of its entries, whose variant reads its tag from the whole
header but Z, with a declared arm and a catch-all arm whose body reads its own arm by two bits inside the tag. The port
type carries the envelope, the batch and the bundle both ways and the suite binds the three. The view of each is held by `a_codec_is_a_message_type.rs`; the round trip, octets decoded by
the codec's own decode into the view and the view encoded by its own encode to the same octets, of a frame of each
shape, a catch-all arm of each tag shape among them, and the door's refusal of a tag and a flag past their bits, of a
tag that sets a bit its field leaves out of it or names a declared arm, and of a body of an arm the tag does not name, by
`backends/rust/tests/tests/a_codec_message_crosses_its_door.rs`.

## Amendment, 2026-12-23: the octets message type, for a frame no codec writes

A conformance suite injects frames a well-formed encode never writes: a header cut short, a length past its bound,
octets where a field belongs. By section 2.2 a message of a codec type crosses encoded by its codec, which writes only
well-formed frames, so such a frame had no type to be sent as. This amendment adds one, as step 5b of the landing
order.

**The type.** `<sce:message type="octets" max-size="N" direction="out"/>` names on a port type the octets message type
of the bound N, beside the codec type of the port. `octets` is a reserved type name, read from no import; `max-size`
is a positive integer, required on it and on no other message type, whose own document bounds it. The type's one name
is `octets_<N>`: the type of a message of it in the test log, the event it travels under, and the type the types module
of the export declares. A template of it is a template of `bytes[N]` of the same bound, an octets literal or a bytes
expression, which a component sends or receives on a port whose type lists the octets message type of that bound
(`test-profile/port-direction` otherwise). Its direction is `out`, `in` or `inout`, the last two on a port no codec
reads.

**The native run.** The send writes `message-sent` with the type `octets_<N>` and the value its octets in upper-case
hex, as every byte string of the log is written. The codec door of the configuration encodes a message of it as the
octets it holds, with no codec, so it crosses the system adapter as `Crossing::Octets` and the runtime is unchanged. The door decodes a frame of it as
the octets it is given, with no codec. A frame past the bound of the type is refused by the door, and the refusal
ends the test case with `error` as a codec failure does (section 2.3). The refusal is the text the door's decode
returns (`CodecRefusal`), which names the two lengths: no codec reads the frame, so no codec's error type gains a case
for it, and a frame is met in a run, so no diagnostic code of the documents does.

**The trace.** An input of it is given as its `octets`, whose count the run judges, or as its `value`, the canonical
form of a byte string, which the reader and `check-trace` hold to the bound. A recorder writes it as its octets.

**The export.** The types module declares `type octetstring octets_<N> length (0 .. N);` once for each bound, however
many port types list it, since a port's message list names types and no subtype of one (ES 201 873-1 §6.2.9); the
port type lists `out octets_<N>;`, `in` or `inout` as the message says; and a template of `bytes[N]` is of `octets_<N>` where the suite declares it, since
a port sends a value of a type its list names. The codec functions `enc_octets_<N>` and `dec_octets_<N>` of a type a
system port carries have the binding `octets`, which encodes a message as itself; the manifest's schema gains the
definition kind `octetstring` and the binding kind `octets`. The type is
E1 of the first port type, by its unit name, that lists it, which the validator derives from the documents on its own.

**Refused by name.** `test-profile/octets-message`: a `max-size` on a message other than the octets message type; and
the octets message type on the `in` list of a port type a codec message type of which is on it too, since a frame the
system adapter hands the run is read by one decoder, and section 2.3 keeps a port whose codec holds the frame as a
byte string for judging a received malformed frame. The octets message type with no `max-size` is
`validation/missing-attribute`, and one whose `max-size` is past 32 bits `validation/attribute-rule-violated`;
the grammar refuses a `max-size` that is no positive integer (`xml/schema-validation`).
A configuration whose system ports carry the octets message type and a record of the same name is refused, since the
test log would name two types alike.

**Landing.** The send landed first, on Rust and in the export, and the receive side second, on Rust. A backend that generates no codec message type
(`codegen_matrix::CODEC_MESSAGE_BACKENDS`) refuses a template of the octets message type and a configuration whose
system port carries it by name, as it refuses those of a codec type, until step 6 brings the codec type there.

**Acceptance.** `sce-build/tests/fixtures/test_profile/octets_message/` holds three port types that list the octets
message type of the bound 16, one beside an event schema it takes in and one that lists it `inout`, a template of
`bytes[16]`, a tester that sends it on a port of each of the first two, a listener that receives it on the third and
sends it back, and the suite that runs each in a configuration that maps its ports to system ports. `a_test_suite_is_exported_to_ttcn3.rs` holds the one
declaration, the port lists, the template's type and the binding; `backends/rust/tests/tests/an_octets_message_crosses_as_written.rs`
runs the suite and holds the octets each system port was sent, the `message-sent` of each, the door's encode and
decode, the verdict of a frame that matches, of one that does not and of one past the bound, and the replay of a
record; `a_trace_is_checked_against_its_suite.rs` holds the inputs `check-trace` accepts and the one it refuses;
`a_ttcn3_export_is_validated_apart_from_the_exporter.rs` holds the suite's export to the validator; the refusals are rows of `a_test_profile_document_is_held_to_what_it_states.rs`.

## Amendment, 2026-12-25: the bits a carrier of flags holds, by the form of its size

The amendment of 2026-12-22 holds a carrier of a derived flag by its other flags where the flags name every bit of it,
and the width of the carrier was read from a fixed size alone. A carrier that is a variable-length integer was so
refused whatever its flags named, with a refusal that said a bit had no name. A protocol that packs an identifier above
the flag that announces what follows it, in one variable-length integer, had no message type for that reason.

**The bits of each size.** `BitSize::number_bits` states them once, for each form a size has, and the validator, the
record view and the value domain of `sce:range` read it there:

- a fixed size holds its own bits, which may be fewer than its type's;
- a `vle` holds the bits of its type. Its encoding has no width of its own, and every backend's decode refuses a value
  past the type (`VleWidthOverflow`), so no frame holds a bit past it;
- a `quic-varint` holds the bits of its type, and sixty-two where the type is `uint64`: the encoding carries no more
  (RFC 9000 §16, docs/adr/0198 D5). No decode sets the two bits above them, and an encode refuses a value that has
  either;
- octets to the end of the frame or as many as a length says, a list, a chain and an embedded codec are no number.

**A flag is a bit a frame holds.** The validator held a flag to the type of its carrier. It holds it to the bits above
now, so a flag at bit 62 or 63 of a `quic-varint`, or past a fixed size narrower than its type, is refused at its
`bit` or its `width`: no encode writes it and no decode sets it, as no frame holds an arm's tag past 2^62 - 1, which is
refused at the arm. The end of a flag is counted without overflow, so a width no carrier has is refused however large it
is. A flag may be as wide as its carrier, sixty-four bits among them, and is then the whole of the number: every site
that masks a flag takes its bits from one function (`codec_constraints::flag_bits`), where some shifted by the width
and made of sixty-four an empty mask. A carrier whose size is no number is refused at its `sce:bit-size`. The refusals are
`validation/attribute-rule-violated`. The view therefore meets a carrier of every bit named, of whichever size, or
one with a bit left unnamed, which it refuses as before.

**What is measured, and when.** The door writes a carrier with its derived bits clear and measures nothing. A
variable-length integer is as long as its value makes it, so a derived bit can lengthen it: the encode folds every
derived bit, and the bit a chain sets on its entries, into the carrier first, and holds its checks, finds the length a
parent states of it and writes it from that one value.

**The flag a chain sets on its entries** may be a bit of a carrier of any of the three sizes. The encode plan named it
as one the entry's encode takes from the chain, and the entry's encode took only the flags of a carrier of a fixed
size, so the code generated for a chain of entries that end on a flag of a variable-length integer named a member its
entries do not have, in every language. The flags a parent may set are now the one-bit flags the value presents,
whatever the size of their carrier.

**Acceptance.** The fixture of `sce-build/tests/fixtures/test_profile/codec_message/` gains a packed message, whose
first number is a `uint32` `vle` of a flag that gates the schema after it and an identifier of thirty-one bits; and a
parcel, a tally behind its length, whose first number is a `uint64` `quic-varint` of a serial of sixty-one bits and the
flag that gates its chain, and whose entries end on the eighth bit of a `uint16` `vle`. The port type carries both,
both ways, and the suite binds them. `a_codec_is_a_message_type.rs` holds the view of each and, for a fixed size, a
`vle` and a `quic-varint`, a carrier whose every bit is named held and one with a bit unnamed refused;
`a_codec_message_crosses_its_door.rs` holds the round trip of each at the edge of each length of its integers, with
the derived bit clear and set, the length of a tally whose serial alone would be one octet and whose derived bit makes
it eight, and the refusal of a value past the bits of its flag. The tests of the parser and of the encode plan hold the
bits a flag may name and the flags a parent may set, for each size.

## Amendment, 2026-12-25: a flag the arm of a body says, and a flag a value may leave to nobody

A codec may read a body it holds by bits of its own header: the body's variant takes its tag from its holder, and the
import hands it a flag (`<sce:variant-dispatch flag="header.enc"/>`, docs/adr/0100 §1.2). The codec's encode writes the
flag from the arm the body holds, so by §1.1 the flag is no field of the view. The view held it all the same, as the
field `header_enc` beside the body, and the encode wrote the arm's bits whatever the field said: a template stated the
encoding twice, and where its two statements disagreed the frame carried the one and the test log the other.

**Cause.** The amendment of 2026-12-22 says the view reads the roles the codec's encode is printed by. It read them for
a flag bound to an input a body says and not for a flag a body's arm fills: the first is read through one interface that
a generation's resolved imports and a document's own imports both answer (`codec_roles::InputImports`), the second was
read from the resolved imports alone, which a reader of documents has none of and passed as an empty list. The dispatch
an import declares is now part of what that interface answers, so the classification takes no list a caller can leave
empty, and an import the reader does not know is a line of `CodecRoles::unresolved`. A test holds the roles read each
way to be one for every codec of the fixtures. The analysis of where an encode refuses (docs/adr/0065 §2) read the roles
the same way: a gate over such a flag beside another flag, and an input bound to it, are relations the encode holds a
value to, and the analysis named neither.

**A flag a value may leave to nobody.** A body a gate leaves out says nothing of the flag, nor does an arm whose body
reads no tag, and the frame carries the bits all the same. docs/adr/0065 §6 R4a decides what the encode writes there:
the bits the value presents. So the flag is the value's to say in exactly those values, and the view holds it there:

- a flag some part of every value says is no field: a body that is always there, two bodies on one flag of which one is
  always there, a variant every arm of which reads its body by the flag;
- a flag each part of which a value may leave out is the field `<carrier>_<flag>` of the type of the amendment of
  2026-12-22, optional. It is present exactly where the value holds none of the parts that say the flag: one gated
  body, two bodies on one flag that are both gated, or the arms of a variant some of which read their body by it.

The rule asks what derives the flag and not which kind of derivation it is, so it holds for each flag of a carrier the
encoding derives: a flag bound to an input a gated body says, and a length, a count or an encoded length held in a flag
whose content is gated, as for a flag a body's arm fills. A flag a gate, a tag or a fixed value derives is said by
every value (`CodecRoles::determined`).

**A carrier of any size.** The carrier is one the amendment above holds by its flags, whichever form its size has: the
flags the view holds and the ones it leaves out name every bit a frame holds of it, or it is refused by name. In a
variable-length integer the bits an arm says are part of the number the encode measures, so a body can lengthen the
header that announces it.

**A stored part.** A value redirect (docs/SCE_TEST_PROFILE.md §11.5) stores a part of a codec message as of a message of
an event schema, typed by the view (§1.1). The rule that holds a redirect to its template read the template's types
without the views of its codecs, and so refused every redirect of a codec message, whatever part it named. It reads them
in the scope the template itself is read in (`record_view::message_scope`).

**One frame, one value.** The door writes the flag from the one that says it. A value that states the field beside a part
that says the flag is refused, whether or not the two agree, and so is one that leaves the field out where nothing says
the flag: either would give one frame two values, and a template that matches one would not match the other. The refusal
is the door's, a codec failure (§2.3), and its message names the rule in the types that have such a flag alone.

**The words of a refusal.** A template, a value redirect, and an expression of a branch's content that name an element
the encoding derives are refused as ones that name no field are, by the codes they had (`test-profile/record-fields`,
`test-profile/message-read`, `expression/unknown-member`). The message now says what the element is derived from, or
that the codec's holder writes it. A template written before this amendment that names such a flag drops the line.

**What this leaves.** A length or a count that is a field of its own, not gated, whose content is gated is stated by the
value where the content is absent (docs/adr/0058 §1), and the view holds no field for it, so a frame that states one
other than zero beside no content is not told from one that states zero. The rule above is the one that decides it; it is
not applied to a field here, since a length gated with its content is absent with it and has nothing to state, which is a
second question. Two bodies on one flag that hold different arms are one value of the view and of the codec, and no
frame says both; the encode does not refuse it.

**Acceptance.** `sce-build/tests/fixtures/test_profile/codec_message/` gains a second suite, whose port carries a tagged
value (a header of an identifier, two flags and the encoding of a body that is always there), a hint (the same body,
gated by a flag), a choice (a variant of a plain number and of two arms that read their body by the encoding, the
catch-all arm among them) and a stamp (a hint whose header is a `uint64` `quic-varint`, the encoding and the gate its
highest bits). Its tester sends a tagged value of each arm of the body and a hint without a body and with one, and
matches what comes back; `backends/rust/tests/tests/a_flag_a_body_says_is_left_to_the_encode.rs` runs it, holds the
octets to ones worked out by hand, round-trips a frame of each shape, a stamp of one octet and of each arm among them,
and holds the door's refusals. `a_codec_is_a_message_type.rs` holds the views, the flags of each derivation, the view
of a carrier of each size and the words of the refusals,
`a_test_suite_is_exported_to_ttcn3.rs` the templates and types the export writes, and
`a_dispatch_on_an_import_holds_wherever_the_import_is_used.rs` the refusals the analysis names.

## Amendment, 2026-12-26: octets no codec reads are a message of the test case

Section 2.3 ends a test case with `error` where an input's octets cannot be decoded. For a conformance suite that is the
wrong owner: the system under test sent the octets, and whether an answer nobody can read is a `fail` or an `inconc` is
what the test case is written to say. `error` says that the test case could not be carried out as its documents say
(docs/adr/0247, D6), and it could. This amendment makes such an input a message that no template matches.

**What the standard says.** The texts are the pinned ones of ADR 0091 answer 2.

- A decode that yields no value is a mismatch and no error. "Encoding attributes also participate in matching in an
  implicit way, by preventing the decoder to produce an abstract value from the received message" (-1 §22.2.2, NOTE
  2); the codec answers "the distinct value null" where the octets are not of the type it is asked for (-6
  §7.3.2.2.1).
- `p.receive` with no argument "shall remove the message on the top of the incoming port queue (if any)" (-1 §22.2.2,
  "Receive any message"): it asks for no type, so for no decode.
- The message is in the queue before anything reads it: the system adapter enqueues it encoded and "the decoding of
  receivedMessage has to be done in the TE" (-5 §5.5.3.4), and `tliMDetected_m` logs "the received encoded message"
  (-6 §7.3.4.1.15).
- Where a behaviour itself asks for a decode, its failure "shall cause a test case error" (-1 §22.2.2, `@decoded`).
  That is the line this amendment draws too.

**The rule.** It takes the place of section 2.3 for the octets of an input, and of nothing else.

| Case | Before | Now |
|---|---|---|
| octets of an input its codec refuses, that end before the message does, or of which some are left | `error` | a message of the port |
| octets of an input past the bound of the octets message type (amendment of 2026-12-23) | `error` | a message of the port |
| a value the test case sends that its codec refuses | `error` | unchanged |
| a value the adapter or a trace hands for a codec type, where its encode or the decode after it refuses | `error` | unchanged: these are no octets the system under test sent |
| octets for a type that is no codec type, on a port nothing maps, or for a component that is gone | `error` | unchanged |

**The queue.** An entry of a port's queue is a message with its value, or *unreadable octets*: the name of the type the
adapter said they are of, the octets as they came, and why they could not be read, in the codec's words. It never holds
the part a decode had read, since a value that stands for half a message is one a template could match. It is appended
in step 1 of the round (docs/SCE_TEST_PROFILE.md §12.4) in the input's turn, takes one place of the queue, and the
inputs after it are delivered and decoded each in its own turn, those of the same instant among them.

- A receive with a template does not match it, whatever the template, `<sce:any-value/>` at the root among them: there
  is no value of the type.
- A receive any (P2) takes it, as it takes every message.
- Where no branch takes it, it stands at the head of its queue as any message nothing matches does, and a timer or the
  guard ends the test case. There is no rule of its own for that.

**No frame is cut.** The octets are kept whole, however many they are, in the queue, in the record and in the trace, so
their count is the length of what was sent, and a part of a frame never stands where a whole one would. Where the bound
of the octets message type is what refuses them, the reason beside the record names both lengths, that of the frame and
the bound: `a frame of 17 octets is past the 16 'octets_16' holds`. A runtime whose storage does not hold the frame ends
the run by its own bound, as it does for a value it does not hold (docs/SCE_TEST_PROFILE.md §12.6), and keeps no part of
it; and a system adapter that was given a part of a message alone says that its observation is incomplete, a failure of
the test system and no message (docs/adr/0247, D6). *Not chosen:* the first octets of a long frame with its length and a
mark beside them. The record would then hold what nobody sent, and a replay would hand the run another frame.

**What the arm sees: that a message came, and no more.** A message a receive any takes is not stored (-1 §22.2.2,
restriction d; P4), so its content has no name for the octets, and the arm does not learn whether they could be read. A
test case that must tell the two apart says so by the order of its arms, with what the profile has: a receive with a
template of the type whose root is `<sce:any-value/>` takes every message that could be read, and a receive any after it
is left with those that could not.

    <transition sce:receive="link" sce:test-template="the_answer" target="answered"/>
    <transition sce:receive="link" sce:test-template="any_frame" target="another_answer"/>
    <transition sce:receive="link" target="no_frame"/>

A port that takes several codec types has one such arm for each. *Not chosen:* a receive of unreadable octets of its own
(an attribute, or their octets as `_event.data`). It is no receive of -1, two arms already say it, and a test case that
judges the octets themselves has the octets message type for its port.

**The log.** `message-detected` and `message-received` hold exactly one of `value` and `octets`, spelled as in the trace
(section 2.1), with the same `type` either way:

    {"at":"250","component":"mtc","kind":"message-detected","octets":"0300250104","port":"link","type":"frame"}

`octets` in a record says that they could not be read; a message that was read is its value, as section 2.4 has it.
Every other record is unchanged.

*Why they could not be read stands beside the record and not in it.* C3 compares two logs byte for byte, and each side
reads with a codec of its own (section 5), whose words and whose first complaint about a frame with two faults are its
own. A reason in the record would make two codecs that agree, both unable to read, a disagreement, and each malformed
frame an `error`. It is the rule the `verdict-set` of a dynamic error has (§12.5). So the reason is

- in the protocol of docs/adr/0247, the member `detail` of the `record` frame of a `message-detected`, on the same
  line as the record it explains, there exactly where that record holds `octets`;
- in process, a field of the record the sink is handed (`RecordSink`), which the canonical log does not write;
- in the lines of the result, for a reader.

Whether the octets can be read at all is compared. Two codecs that differ there read the wire differently, and that is
the disagreement C3 is for.

**The schemas.** `sce-test-log.v1` loses the promise that the two records have a `value`, so the change is not additive.
The surface is `pre-release`, where such a change lands without a new version (SCE_WIRE_CONTRACTS.md, "Policy while
`pre-release`", item 1): name and status stay, and its row says what the two records hold. No log written before changes
but that of a run which met such octets. `sce-test-run-frame.v1` takes the record by reference and gains `detail`. A
member added there is a new version of the protocol once a program writes it, and none does yet, so this lands before
the first one does and the protocol stays `sce-test-run.v1`. `sce-test-trace.v1` is unchanged.

**A replay** reads what it reads today. The recorder keeps an input as the octets it came as before anything decodes it,
unreadable or not, so a trace of such a run holds them, the replay decodes them again and meets the same refusal at the
same instant: the same log and the same verdict. `check-trace` decodes nothing and is unchanged. A trace recorded before
this amendment ends at the input that ended its run; replayed now, the run goes on past it to the arm that takes it, or
to a timer or the guard.

**The export.** The arm is written as it is today, `[guard] p.receive { … }` (E8), and means this by the clause above.
The port's type gains one line. The exported decode is an external function the test port calls before it enqueues
(section 2.2), and the queue of the pinned tool holds values of the types the port lists and nothing else, though its
receive any takes whichever is at the head. So the types module declares, and a port type whose `in` list names a codec
type or the octets message type lists last,

    type record unreadable_octets { charstring message_type, octetstring octets }

    in unreadable_octets;

The test port enqueues one where `dec_R` answers 1 or 2 or leaves octets, or where the frame is past the bound of the
octets message type. No template of the suite is of the type, so no receive with a template takes it, and a receive any
does: the two queues hold the same messages, and the theorem (docs/SCE_TEST_PROFILE.md §9.3) needs no clause about
decoding. The type is E1 of the first port type, by its unit name, that takes octets in, as the octets message type is
of the first that lists it, and its line is E3 of each. The manifest states it as a record of no event, no codec
function is of it, its octets have no bound, and a document whose record would have its name is refused as two types of
one name are (`test-profile/export-name`). The logger writes its records with `type` from `message_type` and `octets`.

Every port type that takes octets in lists it, whether a system port has the type or not. A `map` asks that the
component's port type take in all the system port's does (ES 201 873-1 §21.1.1 c), so a line on the system port's type
alone would make the map of two port types one the standard refuses. On a port that is connected and not mapped no value
of it comes, and the line changes nothing.

*Not chosen:* the text unchanged and the tool's queue taught to hold a message of no type. That is a change to the tool,
and an exported suite would then run only on tools that have it.

**Each lane.**

- **Rust** is the one that generates codec messages today, and takes the whole of this. Its queue's entry is one
  exhaustive type of the two forms; a receive any asks the runtime for a door of its own that returns no message, so
  the door of a receive with a template still returns one.
- **Kotlin, C++, Go, Swift, Python, C11** refuse codec messages and the octets message type by name until step 6
  (`codegen_matrix::CODEC_MESSAGE_BACKENDS`), so no run of theirs meets such octets. Each takes this with its step 6
  and is held to the logs Rust is held to. On C11 the octets of an entry count against the queue's storage as a value
  does.
- **The TTCN-3 executor**, slice D7: the test port and the logger as above, in place of the dynamic error D7 names.

**What it costs.** A receive any that skips what a test case does not care for now skips malformed frames too, where the
run ended with `error` before; the log shows each. And a frame SCE's codec wrongly refuses now counts against the system
under test, where `error` pointed at the test system. What answers that is C3, whose second codec reads the same octets,
and the reason beside the record, which names what was refused.

**The alternative rejected before.** *A decode failure as a message that does not match* was refused because the message
would block its port until the guard ended the run "for a reason it does not name", and because ADR 0091 section 4 makes
a codec failure `error`. The log now names the octets at the instant they came; an arm can take them, and a suite that
has none has decided to wait; and section 4 speaks of faults of the test system, which octets the system under test sent
are not.

**What changes with it.** §2.2 (what a queue holds), §5.2 and docs/adr/0247's text of it (a codec failure is of a value
the codec refuses), §11.3 (the bound of the octets message type), §12.4 step 1 and §12.5; ADR 0091 section 4; the
export's port types and types module (§9.2 E1 and E3, §9.5); docs/adr/0247 D6 (its example "octets its codec does not
read") and D8 (`detail`); docs/adr/0242 step 7 (the log of a refused frame); the lane's §10.4, §10.5, §12.4 and §14.
`test-profile/octets-message` stays: a frame is still read by one decoder.

**Acceptance**, in place of C-6 for an input. `sce-build/tests/fixtures/test_profile/unreadable_octets/` holds a message
of a stream, its length before it, whose body a tag of its first octet picks, and a suite of four test cases over it,
their traces, logs and records under `runs/unreadable_octets_suite/`: a greeting whose header announces an extension
that is not there, a carry of its head alone, which reads, a carry whose entry is cut short with a sign of life behind
it, and the same two before a tester that takes only what reads.

- on a codec of the fixtures, one frame the codec refuses, one that ends inside a body its header announces, one with
  an octet left over, and on a port of the octets message type one past its bound: each is taken by a receive any, by
  no receive with a template, not one of `<sce:any-value/>` either, and with neither arm the guard ends the test case
  with the frame at the head;
- a frame that cannot be read and a whole one after it at the same instant: a receive any takes the first, and a
  template matches the second;
- a send and a value input the codec refuses, and octets for a type that is no codec type: `error`, as before;
- the record of a frame past the bound holds every octet of it, and the reason beside it names both lengths;
- each run's record replays to its log and its verdict, byte for byte;
- the schema refuses a record with both members, with neither, and a `message-sent` with `octets`; the frame of a
  `message-detected` has `detail` exactly where its record holds `octets`;
- the export lists the type on the port types named above and on no other, and the validator derives it apart from the
  exporter.

## Amendment, 2026-12-27: the door of a CBOR codec, and of a content-line codec after it

Section 2.2 gives each codec type a system port takes its door, and the second landing of step 5 wrote the door of a
positional codec alone. A configuration whose port type names a CBOR or a content-line codec is refused by name at the
import. The landing order said neither: it read as if step 5 had built the door of every encoding, and named no later
step for the rest, though the corpus of step 7 is CBOR and content-line documents. The two sides stood apart by it. The
export writes a CBOR and a content-line codec and refuses a positional one until step 8; the native run took a
positional one alone. So no codec type could be both exported and run, and no frame be put in front of both codecs, which
is what the record exists for (Context, item 2). Steps 5c and 5d close that on Rust, CBOR first, and step 6 then brings
each of the six other backends every encoding at once: the walk is shared, and a backend spells it once.

**One plan, an arm for each encoding.** `forge/codec_door.rs` decides by the encoding, with no arm for the rest. Each arm
gives the same thing, the fields of the view in its order and the step that crosses each, and the spelling of a backend
reads the steps and never the encoding.

- **Positional**, as it stands.
- **CBOR** (step 5c). A field of the view is the entry of the same id. The encoding derives no field: a key and an exact
  length are the document's, so the plan has no flag, no tag and no arm. A number, a `bool` and a value of an enum cross
  as they are; a text and a byte string are held to the bound of the side they cross to, and a byte string of an exact
  length to that length; an optional entry crosses by its value where it is present. A record, a union and a list are of
  the types their own documents declare on both sides, so they cross whole, with no walk inside them.
- **Content-line** (step 5d). A field of the view is the entry of the same id, and the encoding derives none. Its texts
  and its lists are held in the storage profile's own containers, with no bound in their type, so a list crosses an
  element at a time and a text by its characters; the encode holds each to its bound where it writes a line. A line
  record is declared by the codec's own unit and by a unit of the view (§4.1), so it crosses by a conversion of its own,
  which names the line's value by the property's id on the side of the view and `value`, or `values` where the line holds
  a list of them, on the side of the codec.
- **A text read by a grammar** has no record view, and is refused before a door is asked for.

**What the door refuses.** A value with no form in the test log (TP §12.5) cannot be a message of a run: a float at any
depth, and a decimal and a value of a recursive type where a codec holds one. The door refuses the codec that holds one
where the configuration's port type imports it, naming the entry (`generate/unsupported-feature`). The refusal of a
float says what to write in its place: an integer that counts a stated fraction of the unit, or a text of a stated bound.
The view still holds a float, since it is a function of the codec's document alone (§1.1). A list of `optional<T>` has a
form and crosses; the export alone refuses it (§4.3).

**The units of a view.** A record the view derives is a unit of its own (§1.1). A record, a union or an enum a document
declares, which an entry of a CBOR codec names, has the unit its own document is generated as, and the run that writes the
set writes it once; the units of a message are the derived ones alone. A test component that reads the message holds such
a record, and every record and enum it reaches, itself or through a case of a union, as it holds one that a schema it
imports names (ADR 0086, §1.8): it imports the record's document only to write its name.

**C-2 holds a composed entry.** Of the CBOR codecs C-2 names, `codec_cbor_map` holds no record, no list and no union, and
`codec_cbor_composed` is outside C-2 for its floats, so no composed entry was held to the independent model. The
reference states one already: the cases of `codec_cbor_payload_record` are the values of the codecs
`codec_cbor_payload_note` and `codec_cbor_payload_leaves` (`tests/forge/conformance/codec_cbor_composed/`), the second a
record of a field of every kind a signed record may hold, a list, a nested record, optional fields and a union among
them. C-2 takes them, in the record view and, on Rust, through the codec's own decode and the door.

**Acceptance.** Step 5c: `sce-build/tests/a_codec_is_a_message_type.rs` holds the door of a CBOR codec and of a
content-line codec, and the refusal of each value of no form, naming its entry;
`sce-build/tests/generate_with_imports.rs` a set whose CBOR message holds a declared union, each unit written once;
`backends/rust/tests/tests/a_cbor_message_crosses_its_door.rs` holds C-6 with a generated CBOR codec, an optional
record, a list of `optional<T>`, a list of unions and a byte string of an exact length among its entries, and
`backends/rust/generator-judged/tests/judged/a_codec_message_is_the_value_the_reference_decodes.rs` C-2. Step 5d:
`backends/rust/tests/tests/a_content_line_message_crosses_its_door.rs` holds C-6 with a generated content-line codec
of every row of §4.1, and the reference test C-2 with each content-line codec of its table.
