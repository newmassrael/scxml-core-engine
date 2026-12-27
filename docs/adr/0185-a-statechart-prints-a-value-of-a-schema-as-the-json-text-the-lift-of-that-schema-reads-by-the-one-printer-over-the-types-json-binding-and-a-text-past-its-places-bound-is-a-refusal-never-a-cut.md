# ADR 0185 — A statechart prints a value of a schema as the JSON text the lift of that schema reads, by the one printer over the type's JSON binding, and a text past its place's bound is a refusal, never a cut

- Status: Accepted (2026-12-03) under the owner's standing rule (the most long-term correct structure, textbook in its
  foundations, cost ignored; decided, not asked), by the main session the owner delegated the decision to, on the
  plan of 2026-12-03 and the requester's answers to its four open questions ("The requester's answers"). Nothing of it
  is built but this record; "Order of work" says what lands in which step.
- Date: 2026-12-03
- Requested by: a downstream consumer, whose server delivers a fact as a webhook: the body is the JSON text of a record
  of an imported event schema, the text a reader of that schema reads back, held to the bound of the place it goes
  into (`http_fetch_request.body`, `string[16384]`, docs/SCE_HOST_FEATURES.md), and a text that does not fit is a
  refusal the document branches on, never a truncation. Rust only.
- Amends (each amended document gains an "Amended by: ADR 0185" line in the landing that moves it; ADR 0163 and ADR
  0087 gain theirs with this record):
  - ADR 0163 D12 (`<sce:print>` takes `schema` beside `codec`; a print writes no `offset`; `notInLanguage` lands
    in `refusal_code.scxml`'s revision 2, before ADR 0164's `tooManyNodes`, which then takes revision 3), D13 (the
    typed payload writers of Rust are the printer), D16 (its code names the print by schema too) and "Order of work"
    (the printer half of steps 9 and 12 and the Rust half of step 4 come first; the reader, and T2, stay owed);
  - ADR 0087 section 2.1 (a print by schema beside the lift by schema) and section 2.3 (code 19, `notInLanguage`);
  - `ARCHITECTURE.md` "JSON Number Text" (a `float32` row on Rust) and "JSON Object Key Order" (the Rust row names
    the printer); `docs/SCE_ACCEPTED_SUBSET.md` section 2.15 and its appendix; `SCE_ERROR_CONTRACT.md` (three
    codes); `schemas/sce-forge-ext.xsd` (`print` beside `lift`, `pre-release`, additive);
    `stdlib/lift/refusal_code.scxml` (code 19).
- Scope: `sce-build` (the fold of a type into its JSON binding, the statement's parser, judge and lowering, the
  refusal of the other lanes); `sce-forge-runtime` (`grammar::json`, the printer, `no_std` with no heap, over the
  crate `sce-json-text`); `sce-rust-runtime` (a `float32` read once, the typed writers' numbers); every lane's table
  of the lift's codes (code 19). `SCE_FORGE.md` is not changed: no codec document is added, and its section 4.6's
  `json` encoding arrives with ADR 0163 step 9.
- Related: ADR 0044 (revisions), ADR 0086 sections 3.1 and 4 (the typed JSON wire form), ADR 0087 (`<sce:lift>`, the
  refusal record), ADR 0092 (a union's JSON form), ADR 0101 (one NaN; a negative zero is not a positive zero), ADR
  0133 (totality where the build proves it), ADR 0162 (a decimal's canonical text), ADR 0163 (D6 to D9, D12, D13, D16),
  ADR 0164 (an inductive member).

## Context

A statechart can read a text into a value of a schema (`<sce:lift schema>`, ADR 0087 section 2.1) and refuse it as
data, but it cannot write a value as a text. Rust writes a typed record's JSON in three places today, and they write
three texts: the inject seam of a schema of entries (`rust_record_wire_of` in `sce-build/src/forge/generator.rs`)
writes the fields in declared order, joined by `", "`, each number by Rust's `Display`; the inject seam of a composed
schema (`RustCarrier::Json`, `event_payload::record_json` and its siblings) writes the members sorted and compact, a
number by `to_string()`; and a `<send>`'s composed param is written by the parameter writer, a `float32` widened to
`f64` first. None of them writes `ARCHITECTURE.md`'s "JSON Number Text" for a float (`Display` writes `1e21` as
twenty-two digits and `NaN` and `inf`, which are not JSON), none is callable from a statement, and none writes into a
bounded place.

ADR 0163 decided the structure (D6: one printer over a plan that is data; D8: the binding of a type to JSON is a fold
beside `S(T)`, `G(T)` and `J(T)`; D12: `<sce:print>` writes a value's text into a `string[N]` or a refusal), but
orders the statement after its grammar reader (steps 6 to 9). The requester needs the print and not the reader.

**The print can be built before the reader, on two conditions.** ADR 0163 D7's law 1 is `parse(print(v)) = v`. With no
codec reader, `parse` is the lift by schema, which D8 states reads exactly the JSON codec's language, so law 1 is
stated and tested now as `lift(print(v)) = v` on Rust, and law 2 (one spelling) as `print(lift(t))` being a fixed
point of lifting then printing. Laws 4 and 5 are a reader's, and are not claimed. The conditions: (a) the Rust lift
reads a `float32` once (ADR 0163 D9), since today it reads through a binary64 and refuses a double above `f32::MAX`,
so the shortest spelling of `f32::MAX`, `3.4028235e38`, is refused and law 1 fails for that value; (b) the printer's
plan is the one ADR 0163 step 9's reader reads, so the reader joins it and no second binding exists. What waits for the
reader is the level of proof: ADR 0163's T2 is a theorem given T1, so until its steps 7 to 9 the round trip is held by
tests, and `docs/formal/README.md` names the printer tested, not proved.

## Decision

### D1. The statement

`<sce:print schema="Alias" expr="P" location="L" refusal="why"/>` is the `schema` form of ADR 0163 D12, beside its
`codec` form, as `<sce:lift>` has `schema` beside `codec`. `schema` names the JSON binding of that schema's type in
the lift's language: what it prints, `<sce:lift schema="Alias">` reads back to the same value. It is a statement, not
an expression: a failure inside an expression can only be `error.execution`, which carries no code the document can
test in place, and the requester needs a refusal held at the statement. The requester's line is
`<sce:print schema="Invoice" expr="_event.data" location="body" refusal="why"/>`, or, where the print is total (D4),
the same line with no `refusal`.

### D2. What it prints

ADR 0163 D8 under its defaults, which is ADR 0086 section 3.1's typed payload text: one compact text; a record's
members ascending by their UTF-8 bytes at every depth, a union's tag among them (ADR 0092 section 2.1); an absent
optional `null` under its key; an integer of up to 32 bits as its digits, a 64-bit integer as the quoted text of its
digits; a `float32` and a `float64` by their own shortest digits in ECMAScript's notation (`sce_json_text::write_f32`,
`write_f64`), a negative zero `-0`, and a float that is not finite refused `notInLanguage` at its pointer; `true` or
`false`; an enum by its variant's name; a text by `sce_json_text::write_quoted`; a byte string as the quoted Latin-1
text of its bytes; a decimal as its quoted canonical text (ADR 0162 D9). Its domain is exactly what the Rust lift by
schema reads: a type the lift's lowering refuses (a map, ADR 0108 D7; an inductive member before ADR 0164 lands on
Rust; a decimal, which no Rust machine holds yet, ADR 0162 D12) is refused by the same refusal, by name.

### D3. One printer, one plan

`sce-build` folds the type into ADR 0163 D8's JSON binding plan beside `S(T)`, `G(T)` and `J(T)` in
`sce-build/src/forge/value_type.rs` (`json_binding`, one exhaustive match over `ValueType`): per record its members
in print order, each its name and the position of its field in the record's declared order; per site its conversion;
per union its tag key and its cases, each case's members with the tag among them. The plan is laid out for both
directions: the member table in byte order of the names is also the reader's lookup table, so step 9's reader joins
it. Beside it the fold gives the plan's `MAX_TEXT` (`J(T)`), its deepest pointer (the container depth of the type,
which is what the lift's `depth` counts) and whether the type reaches a float.

The generated code is the plan as `static` tables and, per Rust type a print reaches, one presenter impl with one arm
per field that shows the field to the printer (ADR 0163 D6). The printer is one walker in
`sce_forge_runtime::grammar::json`, `no_std` with no heap, generic over the sink alone, writing through
`sce_json_text::Sink`; `sce-forge-runtime` gains a dependency on `sce-json-text` with no feature. No per-type printer
code is generated (ADR 0163 D6: a codec is printed as code only once its Verus specification exists).

### D4. The bound, totality and the refusal

`N` is the location's bound. The print is total exactly when `J(T) <= N` and `T` reaches no float (a float may be
NaN or infinite): then a `refusal` is refused (`validation/print-refusal`, naming `J(T)` and `N`), and the generated
code has no refusal path (the form of `write_total`, `backends/rust/forge-runtime/src/table/entry.rs`; ADR 0133).
Otherwise a `refusal` is required (the same code, naming why the print can refuse), and the print measures with
`Measure` first, then writes: a float that is not finite is `notInLanguage` (19) with its RFC 6901 pointer and no
bound, found during the measure; a text longer than `N` is `tooLong` (9) with the empty pointer (the whole value) and
`bound` `N`. On a refusal the location is left as it was; on success it is replaced whole and the refusal becomes
absent. The statement raises nothing. The measure is linear in the text, so measuring before writing keeps the
printer's cost linear (ADR 0163 D7, law 5's printing half) and never writes part of a text.

### D5. The refusal record and its codes

The record is `sce:std/lift/refusal.scxml` as it stands: a print has no offset in a text it read, so ADR 0163 D12's
second revision, which adds `offset` for a codec's reading, is not needed here and still lands with that statement.
`sce:std/lift/refusal_code.scxml` gains `notInLanguage` at ADR 0163 D12's number 19, in the enum's revision 2
(`sce:since="2"`); ADR 0164's `tooManyNodes` (16) then takes revision 3, and ADR 0163's other codes (17, 18, 20, 21)
the revision their statement lands in. Every lane's runtime table of the codes gains 19, since each lane's test reads
the document and holds its table equal to it, and so do
`sce-build/tests/fixtures/static_datamodel/enum_harness_code.scxml` and `tests/host_features/model_outcome_classes.json`
(which defers it: no lift reaches it).

### D6. How it type-checks

In the judge beside `lift` (`sce-build/src/forge/static_datamodel.rs`), each refusal placed on the attribute that
breaks it:

- `schema`: an event schema or a union the document imports (`validation/invalid-attribute`, listing the aliases);
- `expr`: a place of a composed value (a variable, a field of a record variable, a `<foreach>` item, `_event.data`
  of the transition's event or a part of it) whose type is the schema's `record:R` or `union:U`
  (`crate::forge::lift::same_record` / `same_union`); anything else is `expression/type-mismatch`, naming both
  types;
- `location`: a variable of type `string[N]`, or a field of type `string[N]` of a record variable that is not
  optional (`request.body`), `N` after `--limit`; anything else is `validation/print-location`;
- `refusal`: as the lift's, a variable of `optional<record:L>`, `L` the standard refusal document, required or
  refused by D4 (`validation/print-refusal`);
- the longest pointer to a float place fits the refusal's `path` (`validation/lift-path-bound`, as the lift's, ADR
  0087 section 2.4).

Under any other data model the element is `scxml/static-datamodel-rule`, as `<sce:lift>`'s.

### D7. One typed JSON writer on Rust

The printer becomes what Rust writes for a typed value: the inject seam's `data` of both kinds and a host-run
result's `wire()` become the printer's text, written into a `String` sink under `std`; `rust_record_wire_of`, the
`RustCarrier::Json` writers and `event_payload::{optional_json, list_json, record_json, union_json}` go. A `<send>`'s
composed param is written by the printer into the parameter object in its own step (the parameter writer keeps the
object and the collecting of repeated names). Then "the text the runtime writes for a record" is one text.

### D8. Lanes

Rust serves it. Kotlin, Go, Python, Swift, C++, C11 and the Interpreter refuse `<sce:print>` by name with
`codegen/text-codec-not-served`, naming the lane and the construct (ADR 0163 D16), a `GenerateError` that exits 7, so a
tree that holds the fixture on those lanes leaves it out (`skip_unsupported`). C11 joins as ADR 0163 D16's second lane
when a consumer asks for it; the requester confirmed it does not.

### D9. The model

`sce-codegen model` refuses a document that holds `<sce:print>` by `Construct::TextCodec` (ADR 0163 D15), added in
the step that adds the statement.

## Decided while writing this record

Each a reading where the plan left the form open.

1. **The runtime's plan is a tree of `'static` tables.** `Site` names what one place is printed as (`Number`,
   `Digits`, `Float32`, `Float64`, `Bool`, `Name`, `Text`, `Bytes`, `Decimal`, `Optional`, `List`, `Record`,
   `Union`); a `RecordPlan` is its members in print order, each its name and its slot, a field's declared position
   with its site or, in a union's case, the tag; a `UnionPlan` is its cases in declared order, each its variant's name
   and its members. A `Plan` is a root site, its `MAX_TEXT` and its deepest pointer. A machine holds one plan per
   schema it prints, `static SCE_JSON_PLAN_<ALIAS>`, its record, union and list tables written inline in the
   initializer, which the compiler lays out as `'static` data; a schema printed by several statements is one static.
2. **A value shows itself.** `Show::show(&self) -> Shown<'_>` is implemented by the runtime for every integer, both
   floats, `bool`, `str`, `[u8]`, `SceString`, `SceBytes`, `Option<T>`, `BoundedList<T, N, S>` and a reference,
   and generated for each record, union and enum a print reaches; a record shows its members by position
   (`Present::member`), a union its case and its case's record (`PresentUnion`), a list its elements
   (`PresentList`). The site decides the spelling, so a `u64` shown at a `Digits` site is quoted and a `u32` at a
   `Number` site is not. A presenter asked for a position it does not hold answers `None`, which the walker treats as a
   table that disagrees with its plan: a defect of the generator, not a value, and it panics in a cold function, as
   `write_total` does.
3. **The pointer is a stack the caller lends.** The walker records the step it is in at each depth in a slice of
   `Step` (a member's name or a list's index) the generated statement reserves at the plan's deepest pointer, so a
   refusal of a float names its place with no heap; `PrintRefusal::pointer::<P, S>()` writes it as RFC 6901's pointer
   into the refusal record's `path`, by whole tokens, whose bound the judge held to the longest pointer.
4. **The two forms are two functions.** `print_into` measures, refuses or writes, and returns the refusal;
   `print_total` writes into the place with no refusal in its signature, and panics in a cold function if the plan
   and the presenters disagree. The judge calls a print total only where neither refusal can happen, so the panic is a
   generator's defect.
5. **The refusal's code is matched onto the document's enum.** The runtime's `PrintCode` has two values,
   `NotInLanguage` and `TooLong`; the lowering writes an exhaustive match of it onto the machine's enum of
   `refusal_code.scxml`, so a runtime code the document does not declare is a compile error.
6. **`_event.data` is shown in place.** A print of the transition's payload shows the payload's own view (the parts
   a schema of entries is read through, or the record of a composed schema), with the same plan as the record of its
   schema, so the payload is not copied before it is printed.
7. **The build names what a print presents; the target spells it.** `print::presented` walks the binding from the
   printed value and names the records, the unions with each case's record, and the enums the print reaches, as the
   machine's own types. The Rust target writes one presenter per type per machine, deduplicated by name across the
   machine's prints and placed with its composed definitions. `_event.data` taken whole presents its members by
   their positions in the binding's root, through the payload's view; the record type of the payload's schema is not
   presented, since a machine need not declare it.
8. **The fixture prints into a request of its own.** The plan named `http_fetch_request`'s body as the place; a record
   variable of that schema needs the start rules of the standard host's request, which are no part of a print, so
   `static_print.scxml` prints into `print_request.scxml`, a 256-byte text field beside a field the print leaves as
   it is.
9. **A float that is not finite is lent, not delivered.** No JSON delivery carries NaN or an infinity, so no scenario
   reaches D4's refusal of one; `backends/rust/scenarios/tests/text_codec.rs` lends a reading through the machine's
   typed entry (ADR 0124) and holds the refusal, its pointer and the place kept.
10. **Not served is told apart from not yet lowered.** The C++ scenario suite lists `static_print` among the machines
    it does not generate, and the Interpreter's drivers (sce-build's lowering test, the C++ replay, the visualizer's
    replay) take `codegen/text-codec-not-served` as a refusal by name beside `generate/unsupported-feature`.

## Rejected alternatives

- **An expression function (`jsonText(x)` in `<assign expr>`)**: an expression's failure is `error.execution` only,
  with no code, and the block is abandoned; a text an expression returns needs a destination and a bound it does not
  have; ADR 0163 D12 already decided a statement.
- **Truncating, or `may-fail` with `error.execution`**: the requester forbids the first; the second gives the
  document no reason and no branch in place.
- **Calling today's `RustCarrier::Json` writer and copying into the place**: heap only, numbers by `Display` (not
  "JSON Number Text"), and a third consumer of a writer D7 removes.
- **Generating a printer per type as code**: ADR 0163 D6 prints a codec as code only once its Verus specification
  exists, and a printed form beside the plan is two forms to hold equal.
- **Waiting for ADR 0163's reader (steps 6 to 9)**: blocks a consumer on a reader it does not need; law 1 is stated
  against the lift now, and the plan is shared.
- **A JSON codec document per schema and `<sce:print codec>`**: the `json` encoding needs ADR 0163 D8's codec root and
  its required `sce:unknown-members` (its step 9); the `schema` form names a language ADR 0087 already fixed.
  `codec=` joins later over the same printer.
- **A refusal record or code of its own**: ADR 0163's open question 10 keeps one record; a text past its bound is
  `tooLong` already (one code per fact, ADR 0092 section 4).
- **Writing into the location and undoing on overflow**: a refused print would have written part of a text; the
  measure first is linear and leaves the place untouched.
- **A presenter keyed by the walker's own trait over every Rust type, with no plan**: the plan would then be the Rust
  types' shape, which the reader of ADR 0163 step 9 cannot read; the plan is the data both directions share.

## Order of work

Each step lands as a commit with the test that fails without it.

1. This record, accepted, with the "Amended by: ADR 0185" lines of ADR 0163 and ADR 0087.
2. **The probe**: `backends/rust/runtime/tests/a_typed_value_is_written_as_one_json_text.rs` writes one value per
   shape through today's writers and asserts today's texts, and that the Rust lift refuses `3.4028235e38`; each later
   step flips its cases.
3. **ADR 0163 step 4, Rust half (D9)**: `PayloadValue::float32` rounds the decimal once into binary32 and refuses at
   `2^128 - 2^103`; the Rust writers write a `float32` by `write_f32` and a `float64` by `write_f64`;
   `tests/json_text/float32_text.json` gains its reading cases, read by the Rust lift.
4. **The binding plan (D3, build)**: `json_binding` in `value_type.rs`, with unit tests for every constructor's arm,
   the member order with a union's tag among the members, and `MAX_TEXT` equal to `J(T)`.
5. **The printer (D3, runtime)**: `sce_forge_runtime::grammar::json`;
   `backends/rust/forge-runtime/tests/a_value_is_printed_as_its_types_json.rs` holds it to
   `object_key_order.json`, `string_escape.json`, `real_text.json` and `float32_text.json`'s writing cases, a
   negative zero, a float that is not finite at its exact pointer, and the largest value printed in exactly
   `MAX_TEXT` bytes with a place one byte short refused by the measure.
6. **Law 1 against the lift**: `backends/rust/generator-judged/tests/judged/a_printed_value_is_read_back_by_the_lift.rs`.
7. **The statement (D1, D4 to D6, D8, D9)**: the parser, the model, the judge, the XSD, the three codes, the Rust
   lowering, the refusal on the six other targets and the Interpreter, code 19 on every lane, `Construct::TextCodec`;
   `sce-build/tests/a_statechart_prints_a_value_of_a_schema_as_json.rs`, the fixture
   `sce-build/tests/fixtures/static_datamodel/static_print.scxml` with its scenario replayed on Rust, and the
   statement's tests in `backends/rust/scenarios/tests/text_codec.rs`.
8. **D7, the seams**: the inject seam's `data` and the host result's `wire()` through the printer, the old writers
   removed.
9. **D7, the send**: a `<send>`'s composed param printed into the parameter object.
10. **Documents**: `ARCHITECTURE.md`'s two tables, subset section 2.15 and its appendix, `SCE_ERROR_CONTRACT.md`,
    `docs/formal/README.md` (the printer tested, not proved; T2 owed to ADR 0163 steps 7 to 9), ADR 0163's status.
    The documents a step's own gate reads (the appendix row of a new code, the error contract's entry) land with
    that step.

## The requester's answers

1. No schema of theirs holds a float: texts, unsigned integers, `bool`, enums, optionals and bounded lists, money as a
   decimal. Each body is one record per fact well under 16384 bytes, so their print is total and has no refusal; the
   total form is exercised by a test of its own.
2. A receiver verifies the MAC over the bytes it received and reads them with its own JSON reader; it never prints them
   again. It needs valid JSON in one form.
3. The house form (sorted members, ECMAScript's notation) until a receiver asks for another, which ADR 0163 D8's
   `sce:member-order` and `sce:float-notation` bring with the `codec=` form.
4. Rust only.

## Consequences

- A statechart writes a value of a schema as a text another reader of that schema reads, into a bounded place, and
  branches on a refusal where one can happen; where none can, it holds no refusal.
- Rust's three typed JSON writers become one (steps 8 and 9), and a `float32` is read once and written by its own
  digits on Rust; the other lanes' half of ADR 0163 step 4 stays that record's.
- `refusal_code.scxml` moves, so every committed tree that generates it moves with it.
- The printer is tested, not proved, until ADR 0163's reader and its theorems land.
