# Script-engine cause census

ADR 0003 decided that SCE compiles one portable document into each
backend's own language, and that a runtime script engine is the fallback
for what cannot be decided at build time. This document is the
measurement that decision is worked against: **how often, and why, does a
document still need an engine?**

It exists before the programme deliberately. Ordering the work by guess
is how a long tail gets paid off first; the table below says which three
causes carry three quarters of the population.

## How the number is derived

`sce-build/tests/script_engine_census.rs` walks every tracked `.scxml`,
parses and analyzes each one, and holds the result to the ceilings below.
It is the same `SCXMLParser::parse_file` followed by `analyzer::analyze`
that the binary's own `scxml_host_requirement_facts` performs, which is
what makes the test and `sce-codegen check` unable to disagree about a
document's causes.

It runs in `tree-hygiene`, is registered in `UNFILTERABLE_GATES`, and
takes **0.65s** for the whole corpus.

### Three populations, not two

The distinction below is the one this document previously got wrong, in
both of its earlier instruments, so it is stated first.

| | 2026-09-16 | What it means |
|---|---|---|
| walked | 736 | every tracked `.scxml` |
| judged | 475 | documents a parse resolves, and therefore the denominator every count below is taken over |
| *(retired)* manifest-emitting | 650 | what the previous gate reported as "judged" |

The retired gate ran one `sce-codegen check` per document and counted a
document as judged whenever a manifest came back. But the facts function
behind that manifest parses the document itself and **returns nothing when
it cannot**, skipping it silently. So a document could be counted in that
denominator while contributing no cause and never having been asked --
the exact false-clean the gate existed to prevent, one level below where
it was looking. 475 is the population the causes actually come from.

That the two instruments report **identical counts for all eighteen
kinds** is the evidence they analyze the same documents; only the
denominator moved.

### What the 261 unjudged documents are

| | Count | |
|---|---|---|
| forge documents (root `sce:kind`) | 187 | stateless by construction -- no script engine is reachable from them, so their absence costs the census nothing |
| `sce:template` roots | 28 | not statecharts |
| `not-a-template` / deliberately unparseable fixtures | 2 | negative fixtures; the stage that judges them is not this one |
| statecharts a bare parse does not resolve | 44 | negative fixtures, every one |

**The 44 are explained, measured 2026-09-16.** Every one is a deliberate
negative fixture whose purpose is to be refused: 22 under
`tests/parsing/fixtures/`, 13 under `tests/w3c_template_parity/fixtures/`,
13 under `sce-build/tests/fixtures/`, and none outside a fixture directory.
Their diagnostics are the errors they exist to assert -- `<xi:include>` and
`<sce:use>` cycles, missing files, malformed templates, nesting depth
limits, and EventSchema type mismatches and enum overflows. **No real
statechart is silently skipped**, so this was a gap in this document, not a
defect in the instrument's reach.

⚠ **Reproducing it needs one correction, which cost a wrong claim first.**
The probe is one `sce-codegen check` per plain statechart, and it returns
**48** refusals, not 44. `check` is not the same predicate as the census's
`parse_file`: it also runs the validators and the backend, so four
documents that parse cleanly are refused later, each with `Forge codegen
error: ...` (no state nodes, an unknown initial state, two unknown
transition targets). 48 - 4 = 44, and that is what reconciles the probe
with `documents-judged`. The mistake to avoid is reading a `check` refusal
as a parse refusal -- `cmd_check`'s comment says the statechart arm reaches
the expander THROUGH `parse_file`, which makes parsing a part of `check`,
not the whole of it.

## Measured 2026-09-16

| | Count | Held as |
|---|---|---|
| Tracked documents walked | 736 | floor 700 -- an empty sweep must not read as a clean one |
| Documents judged | 475 | floor 450 -- documents that stop parsing would lower every count below while reading as progress |
| Documents needing an engine | 233 | ceiling |
| Documents using a native prefix (`cpp:` / `kt:`) | 1 | ceiling, and **not** a number to drive to zero |

The native-prefix column is asked of the parser, not grepped out of the
text: the parser is what decides whether `cpp:` in a `cond` is a native
guard or a string that merely starts that way.

### Causes by kind

Every number the test enforces lives in this one block, bookkeeping keys
included, so nothing it judges is parsed out of prose a later edit would
reword.

```census
documents-floor 700
documents-judged-floor 450
engine-documents 291
native-prefix-documents 2
datamodel-variable-init 570
transition-guard 292
assign-action 498
child-invoke-needs-script-engine 67
log-expr 36
send-param-expr 52
send-dynamic-attr 106
send-content-expr 1
foreach-action 20
static-invoke-namelist 12
donedata-param 10
donedata-content 5
inline-script-action 3
send-namelist 10
if-condition 28
elseif-condition 4
global-script 3
mesh-rpc-srcexpr 3
mesh-rpc-request-expr 3
hybrid-invoke 7
cancel-expr 3
```

Each line is a ceiling: the count may fall freely, and a rise fails the
test. A rise is not forbidden -- it is required to be deliberate, which
means editing this table in the same commit that causes it. A row whose
population reaches zero is removed in the commit that empties it, because
a ceiling nothing can breach is indistinguishable from one whose key was
never spelled correctly.

⚠ **2026-12-25, deliberately:** `send_param_payload.scxml`'s `depthPhase` asks every
channel at once whether a `<param>` nested past the depth a value leaves its script
engine at is `error.execution` (docs/adr/0246, D2), which only a document with an
engine can ask: two data items, the assign that records the error, the two `<param>`s
that read the datamodel and the two guards that judge them raise
`datamodel-variable-init` by two (568 to 570), `assign-action` by one (497 to 498),
`send-param-expr` by two (50 to 52) and `transition-guard` by two (290 to 292),
counted from the document by hand; the next run of the census reads the measured
numbers.

⚠ **2026-12-13, deliberately, eight to eleven days late:** six documents landed
between 2026-12-02 and 2026-12-05 without this table, each written in the
ECMAScript data model on purpose, and the hand count of 2026-12-09 below started
from ceilings that did not hold them.
- `integration_resources/history_below_domain`, `history_chain_below_domain` and
  `single_region_deep_history` (e3fc7884755) are the three charts whose steps
  entered an active state (docs/adr/0191), run on every channel: each state counts
  its entries in a `<data>` its `<onentry>` assigns, and guarded transitions read
  the counts to land in the final that names the clause that broke.
- `sce-build/tests/fixtures/formal_properties/turnstile_unpaid.scxml` (9ed01c044ef)
  and `turnstile_altered.scxml` (31456807276) are the refinement and the altered
  machine of `turnstile.scxml`, written in its data model, under the condition the
  2026-12-02 entry states for it. The refusal named there no longer stands: the
  model of a `sce-static` document is translated now, so rewriting the three is
  owed, and the ceilings fall with them.
- `docs/formal/documents/observed_calls.scxml` (4681469b6f3) is the chart whose
  runs seen from outside `docs/formal/traces.json` declares (docs/adr/0190, D9).

Together they raise `engine-documents` by six (285 to 291),
`datamodel-variable-init` by 23 (545 to 568: nine, eight and three counters, and
one in each of the other three), `assign-action` by 24 (473 to 497) and
`transition-guard` by 20 (270 to 290, the three charts' guards; `cond="false"`
of the altered turnstile is decided at build time), as the census of a2460e2b87a
measured them; the same run read `child-invoke-needs-script-engine` at 67, and
its ceiling is lowered to it. Tree Hygiene was red from the first push that
reached this test with them until this entry.

⚠ **2026-12-09, deliberately:**
`integration_resources/a_session_is_reached_by_its_id_written_or_computed/` (one engine document with two inline
children: eighteen data items, nineteen assigns, two `<if>`s, four `targetexpr`
sends and one `<send>` `<param>` that reads the datamodel) raises
`engine-documents` by one (284 to 285), `datamodel-variable-init` by eighteen
(527 to 545), `assign-action` by nineteen (454 to 473), `send-dynamic-attr` by
four (102 to 106), `if-condition` by two (26 to 28), `send-param-expr` by one
(49 to 50) and `child-invoke-needs-script-engine` by at most two (66 to 68),
counted from the document by hand; the next run of the census reads the
measured numbers.

⚠ **2026-12-02, deliberately, four days late:** two documents landed on
2026-11-28 and 2026-11-29 without this table, and each needs an engine because
the judge it feeds reads no other data model.
- `sce-build/tests/fixtures/formal_properties/turnstile.scxml` (791b1bd028d)
  and `door.scxml` (c9596ffa0db) are the machines the properties judge of
  docs/adr/0115, D15 translates into a model. That translation parses each
  `<data expr>` and `<assign expr>` with the ECMAScript frontend and refuses
  a `sce-static` document by name (`Construct::Datamodel` in
  `sce-build/crates/formal/src/formal/document_model.rs`), so neither can be written
  `sce-static` while that refusal stands; the day it lifts, both are rewritten
  and the ceilings fall with them.

They raise `engine-documents` by two (282 to 284), `datamodel-variable-init`
by two (`coins`, `alarms`: 525 to 527) and `assign-action` by three
(turnstile's two, door's one: 451 to 454), as the census of main at
11214628035 measured them. The same run read `transition-guard` at 270 and
`log-expr` at 36, under their ceilings, and both are lowered to it; the seven
`sce-static` documents of `tests/integration/static_class/` that landed after
that run carry no cause, since `analyze` stops at a `sce-static` document.

⚠ **2026-11-12, deliberately:** one document lands with this table, and it
exists to need an engine.
- `sce-build/tests/fixtures/swift_ecmascript/ecma_invoke_seeds.scxml` is the
  Swift backend's carrier of what a child takes of the values an `<invoke>`
  hands it (docs/adr/0098): two inline children, each of which declares
  `<data>` its engine initializes, so the child's engine is what it tests.

It raises `engine-documents` by one, `datamodel-variable-init` by one (the
parent's `box`) and `child-invoke-needs-script-engine` by two (`inv_early`,
`inv_late`), as the analyzer counts the parent: an inline child's own causes
are not the parent's.

⚠ **2026-11-16, deliberately, counted by hand and not yet measured:** the
documents of docs/adr/0098 (a value an invoke hands its child is the initial
value of the child's top-level `<data>`), each needing an engine, since the
child's engine is what they test.
- `integration_resources/a_child_takes_a_handed_value_in_place_of_its_data`,
  the canonical fixture of every channel. It replaces the documents each
  backend's step carried beside its driver: the Rust one,
  `tests/integration/a_child_takes_a_handed_value_in_place_of_its_data.scxml`,
  counted here on 2026-11-12, and the C++, Go, Kotlin, Python and C11 ones,
  which were not.
- `backends/c/tests/integration_resources/a_handed_value_past_its_bounds_is_its_datas_error`,
  C11's alone: the bounds of the copy between two Lua states.

Read against `script_engine_analyzer::analyze`, from main's ceilings with the
Rust document taken out (one document, eleven `<data>`, ten `<assign>`s, one
child invoke): the canonical parent's seventeen `<data>` and the C11
document's two raise `datamodel-variable-init` by 19 (506 to 525); its fourteen
`<assign>`s raise `assign-action` by 14 (437 to 451); the fourteen guarded
transitions by which it judges its children's reports raise `transition-guard`
by 14 (258 to 272); its four invokes and the C11 document's one raise
`child-invoke-needs-script-engine` by five (61 to 66); its one invoke with a
`namelist` raises `static-invoke-namelist` by one (11 to 12); and the two
documents raise `engine-documents` by two (280 to 282). The children's own
causes are their documents', which the sweep does not walk. The `sce-static`
sibling, `tests/integration/a_static_child_declares_its_data_with_a_handed_value.scxml`,
needs no engine and carries no cause. A ceiling the census finds above its
count is lowered to it on the next run that reads it.

⚠ **2026-11-10, deliberately, two days late (again):** one document landed on
2026-11-08 without this table, and it exists to need an engine.
- `backends/c/tests/integration_resources/a_script_machine_owns_each_event_text`
  (67b7e26597) is the carrier of what a C11 machine whose data model is a script
  engine does with each event's text (docs/adr/0086, section 8.5 (a)): it holds
  the text in the allocator of its engine, moved from holder to holder and freed
  once, so the engine is what the document tests.

It raised `engine-documents` by one, `assign-action` by five and
`datamodel-variable-init` by one, as the census measured it. Tree Hygiene was
red from the first push that reached this test until this entry.

⚠ **2026-11-10, deliberately, two days late:** three documents landed on
2026-11-07 and 2026-11-08 without this table, and each exists to need an engine.
- `backends/c/tests/integration_resources/system_variable_writes` (2c8580cb23)
  is the carrier of which writes to a system variable the script engine
  refuses, and `event_blank_fields` (c98e788063) of what a blank `_event`
  origin and origintype are pushed as; both are C11 documents whose point is
  the binding the generated machine gives the engine, so the engine is what
  they test.
- `tests/mesh/brake_causal_pool.scxml` (5a969afd05) drives a causal SOME/IP
  pool through its generated router, with a `<param expr>` an engine reads.

Together they raised `engine-documents` by three, `assign-action` by three and
`datamodel-variable-init` by two, as the census measured them; the third
document's cause, `send-param-expr`, was under its ceiling. Tree Hygiene was
red from the first push that reached this test until this entry.

⚠ **2026-11-06, deliberately:** the event-origin pair (docs/adr/0090) is held
by documents that read `_event.origin` and `_event.origintype` and keep what
they read, so each is an engine document by construction.
- `integration_resources/an_origin_is_the_address_its_sender_published`,
  `an_event_no_processor_delivered_has_no_origin` and
  `a_host_names_its_origin_in_its_own_terms` (tests 1 to 3), and C11's
  `backends/c/tests/integration_resources/a_host_pair_runs_no_finalize` and
  `a_type_alias_names_its_processor`.
- `tests/mesh/parent_session_f_reply.scxml` and `worker_session_f_reply.scxml`
  answer a remote child and its parent at the origin each sent from, and
  `tests/mesh/brake_invoke.scxml` now guards its `done.invoke` on the origin
  the transport wrote (test 4).
- `sce-build/tests/fixtures/codegen_smoke/keyword_names.scxml` gives its
  reserved-word data ids to an engine, whose readers each backend escapes.

These nine are engine documents that were not. Over the whole change the
census measured `engine-documents` up by one, `datamodel-variable-init` by 28,
`assign-action` by 17, `if-condition` by seven, `send-dynamic-attr` by six and
`child-invoke-needs-script-engine` by two.

⚠ **2026-11-05, deliberately, one day late:** three fixtures landed on
2026-11-04 without this table, and each exists to need an engine.
- `backends/kotlin/tests/fixtures/jvm_long_text/jvm_long_text_ecmascript.scxml`
  (713f6141c9) hands texts past one JVM class-file constant to the Kotlin
  script engine: through a variable's `expr`, an `<assign>` and a final's
  `<donedata>` content.
- `sce-build/tests/fixtures/host_processor/statechart_host_request.scxml` and
  `statechart_host_mesh_request.scxml` (c5f9236049) hold both engines' host
  requests to one shared table: a `<send namelist>`, and a mesh-rpc invoke
  whose peer is a `srcexpr` and whose params are expressions.

Together they raised `assign-action` by four, `datamodel-variable-init` by five,
and `donedata-content`, `send-namelist`, `mesh-rpc-srcexpr` and
`mesh-rpc-request-expr` by one each, as the census measured them. Tree Hygiene
was red from the next push that reached this test until this entry.

⚠ **2026-10-31, deliberately:** the four `datamodel="ecmascript"` fixtures of the
Swift backend's script engine (`sce-build/tests/fixtures/swift_ecmascript/`:
a guard that mixes `In()` with an expression, a guard that reads the event
being handled, a guard that cannot be evaluated, and the session variables)
exist to be lowered to Lua and run, so each is an engine document by
construction. Together they raised `engine-documents` by four,
`datamodel-variable-init` by two and `transition-guard` by five, as the census
measured them. The W3C documents the same backend runs are read from
`resources/`, which the census does not judge.

⚠ **2026-10-11, deliberately:** refusing an unqualified attribute outside the
SCXML Recommendation's tables (`ADR 0021`) made the tree's documents say what
they mean, and several of them now carry an expression an engine reads where
they carried an attribute nobody read. The WebSocket loopback server's two
`<send expr="_event.data"/>` became `<content expr="_event.data"/>`, and W3C
conformance fixtures 354, 519 and 534 write their condition as `cond` where
they wrote `name` or `expr`. Together these raised `engine-documents` by one,
`transition-guard` by one and `send-dynamic-attr` by two; the figures are what
this test observed over the whole change, not split per document. A rise
because a condition that was never evaluated is now evaluated is the count
telling the truth, not the tree getting worse.

## What the table says

- **Three causes carry 75%** of the 884 records: `<data>` initialisers,
  transition guards, and `<assign>`. These are the ECMAScript expression
  core, and they are the programme's first three sections. Nothing about
  that ordering was decided by preference.
- **`unresolved-external-script` has no population here**, and
  `elseif-condition` has only the three `<elseif>`s of one integration
  fixture (`event_type_names_its_queue`, 2026-09-26) — no W3C document
  uses one. A programme section for either would be written against
  almost no evidence.
- **The escape hatch is essentially unused in SCE's own corpus: 1
  document.** That is the baseline the ADR's escape-hatch column
  ratchets against. ⚠ **2 since 2026-09-22, deliberately:**
  `tests/integration/test_thermostat.scxml` now carries a `cpp:` guard,
  because it is the one document a test EXECUTES one from —
  `examples/smart_light` is generated and never run. The same commit took
  that document off the engine: its five `<script>` calls to undeclared
  functions and its script guard became `<sce:action>`s and the native
  guard, which is what `engine-documents`, `transition-guard` and
  `inline-script-action` fell by. ⚠ **2026-09-26, deliberately:** the host
  invoker fixture's `locating` state (idlocation member paths: two sends, a
  guard, four assigns, five counters) and the new
  `integration_resources/typed_reader_names/` (one engine document: eleven
  typed `<data>` and four assigns) raised `engine-documents`,
  `datamodel-variable-init`, `transition-guard`, `assign-action` and
  `send-dynamic-attr`. ⚠ **2026-09-26 again, deliberately:** the host
  invoker fixture's `timed` state (a host-run invocation's deadline: three
  counters, the two outcome guards, three assigns, and the `<cancel
  sendidexpr="''">` that must not reach a deadline — the first document to
  raise `cancel-expr` past 1) and the new
  `onexit_runs_before_the_state_leaves.scxml` (one engine document) raised
  `engine-documents`, `datamodel-variable-init`, `transition-guard`,
  `assign-action` and `cancel-expr`. Then the fixture's `typed` state (a
  typed host-run completion: three counters, three assigns) raised
  `datamodel-variable-init` and `assign-action` — and NOT
  `transition-guard`: its two guards read the `sce:result` record and lower
  natively, which is the point of the state. Then
  `the_run_ends_by_exiting_every_state.scxml` (one engine document: three
  handler records, four assigns, an `In()` inside an `<if>`) raised
  `engine-documents`, `datamodel-variable-init` and `assign-action`. Then
  the `typed` state's typed request (the `scope` and `level` a
  `PermRequest` is built from, and the `retype` assign that makes `level` a
  text so the request no longer fits) raised `datamodel-variable-init` by
  two and `assign-action` by one. Then
  `late_data_binds_on_first_entry.scxml` (one engine document: three
  handler records and the late-bound state's two `<data>`, four assigns)
  raised `engine-documents`, `datamodel-variable-init` by five and
  `assign-action` by four. Then `event_type_names_its_queue.scxml` (one
  engine document: three records, nine assigns across three
  `<if>`/`<elseif>`/`<else>` chains that read `_event.type`, and a
  `<send>` `<param>`) raised `engine-documents`, `datamodel-variable-init`
  by three, `assign-action` by nine, `if-condition` by three,
  `send-param-expr` by one, and gave `elseif-condition` its first three.
  Then `cancelling_an_invoke_raises_nothing.scxml` (one engine document:
  one counter and the two assigns that bump it) raised `engine-documents`,
  `datamodel-variable-init` by one and `assign-action` by two. Then
  `an_invoke_left_before_it_starts_raises_nothing.scxml` (one engine
  document: one counter and the assign that bumps it) raised
  `engine-documents`, `datamodel-variable-init` and `assign-action` by one.
  Then `a_bad_donedata_pair_is_ignored.scxml` (one engine document: four
  data items, three assigns, one guard that reads the done event's shape,
  and a `<donedata>` of `<param>`s) raised `engine-documents` by one,
  `datamodel-variable-init` by four, `assign-action` by three, and
  `transition-guard` and `donedata-param` by one. Then
  `a_bad_send_param_ends_its_block.scxml` (one engine document: seven
  data items, seven assigns, two guards that read the sent values, and
  five `<send>` `<param>`s that read the datamodel — a failing `expr`, two
  `expr="1"`, which is not a string literal, a failing `location` and a
  valid one) raised `engine-documents` by one, `transition-guard` by two,
  `datamodel-variable-init` and `assign-action` by seven, and
  `send-param-expr` by five. The same commit made the analyzer count a
  `<send>` `<param>` given only a `location` under `send-param-expr`; no
  other tracked document has one, so it moved no other count. Then
  `a_payload_rides_on_its_own_event.scxml` (one engine document: four data
  items, six assigns, five guards that read `_event.data`, two `<param>`s
  with a numeric `expr` and one `namelist`) raised `engine-documents` and
  `send-namelist` by one, `datamodel-variable-init` by four,
  `assign-action` by six, `transition-guard` by five and `send-param-expr`
  by two. Then `a_child_reply_arrives_without_a_tick.scxml` (one engine
  document: one counter and the assign that bumps it; its inline child is
  split out and not tracked) raised `engine-documents`,
  `datamodel-variable-init` and `assign-action` by one. Then
  `a_child_may_send_many_events_in_one_tick.scxml` (one engine document of
  the same shape) raised the same three by one, and — its inline child
  iterating with `<foreach>`, which needs an engine where the earlier
  fixture's child did not — `child-invoke-needs-script-engine` by one.
  Then `send_param_payload.scxml`'s `escapePhase` (the payload must be
  JSON: a text with a newline and an object whose member names hold `"`
  and `\`, both read from `<data>` so they reach the runtime serialiser,
  and the two guards that judge them) raised `datamodel-variable-init`,
  `send-param-expr` and `transition-guard` by two — in the commit after
  the one that caused it, which left the tree red until this.
  Then `an_error_inside_a_foreach_ends_its_block.scxml` (one engine
  document: eleven data items, nine assigns, three `<foreach>` and two
  `<send>` `<param>`s that read the datamodel) raised `engine-documents` by
  one, `datamodel-variable-init` by eleven, `assign-action` by nine,
  `foreach-action` by three and `send-param-expr` by two.
  Then `statechart_host_processor.scxml`'s `pairs` state (what a host-served
  send carries: a namelist entry, a literal and an unreadable `<param>`, the
  counter that sees the unreadable one, and the `served > 0` guard that
  reaches it) raised `datamodel-variable-init` by three and
  `assign-action`, `transition-guard`, `send-param-expr` and `send-namelist`
  by one each — re-derived from this test's output after a rebase, not
  merged, since two rounds raising one counter merge to the wrong number.
  Then `an_error_ends_the_block_it_was_raised_in.scxml` (one engine
  document failing five different elements, with a `<script>`, a `<log
  expr>`, a `<cancel sendidexpr>`, an `<if>` and a nested pair of
  `<foreach>`) and `a_bad_invoke_argument_is_reported_once.scxml` (one
  engine document whose three inline children need an engine and two of
  whose invokes carry a namelist; the children are split out and not
  tracked) together raised, as the census measured them,
  `engine-documents` by two, `datamodel-variable-init` by twenty-four,
  `assign-action` by twenty-two, `foreach-action`,
  `child-invoke-needs-script-engine`, `static-invoke-namelist` and
  `if-condition` by two, and `transition-guard`, `inline-script-action`,
  `log-expr` and `cancel-expr` by one.
  Then `a_bad_send_argument_discards_its_message.scxml` (one engine
  document: four data items, eight assigns, and six `<send>`s whose own
  arguments fail — a namelist, an `eventexpr`, a `targetexpr`, a
  `delayexpr`, an `idlocation` and a `typeexpr`) raised `engine-documents`
  and `send-namelist` by one, `datamodel-variable-init` by four,
  `assign-action` by eight and `send-dynamic-attr` by five. The whole
  table was re-derived from this test's output after a rebase, not merged.
  Then `a_delay_is_a_css2_time.scxml` (one engine document: six data items,
  six assigns, and two `<send delayexpr>`s — one whose value is a bare number
  and one that races a static delay) raised `engine-documents` by one,
  `datamodel-variable-init` and `assign-action` by six and `send-dynamic-attr`
  by two. Then `integration_resources/a_hybrid_invoke_carries_its_arguments/`
  (three engine documents: the parent's seven data items, six assigns and
  two `<if>`s over its three hybrid invokes, the `keeper` candidate's three
  data items and four `<send>` `<param>`s, `bare`'s one data item) raised
  `engine-documents` by three, `datamodel-variable-init` by eleven,
  `assign-action` by six, `send-param-expr` by four, `if-condition` by two
  and `hybrid-invoke` by three — and `child-invoke-needs-script-engine` by
  three, because a candidate that runs an engine is now the same cause a
  static child is. Then
  `integration_resources/a_peer_named_at_run_time_reaches_the_router/` (one
  engine document: four data items, two assigns and two `targetexpr` sends)
  and `integration_resources/a_self_sent_event_names_its_origin/` (one engine
  document: six data items, five assigns, two `<if>`s over `_event.origin` and
  two `targetexpr` sends) raised `engine-documents` by two,
  `datamodel-variable-init` by ten, `assign-action` by seven,
  `send-dynamic-attr` by four and `if-condition` by two. ⚠ The first landed
  just before the second-to-last entry above was measured on a tree without
  it, so the ceilings that shipped with that entry were already short on
  `main` — which is how a ledger ahead of its own tree reads.
  ⚠ **2026-09-28, deliberately:** the host invoker fixture's `failing`
  state (a host-run invocation's failure: two counters, the guard that
  reads `_event.invokeid`, `_event.data`, `_event.origin` and
  `_event.origintype` together, and two assigns) raised
  `datamodel-variable-init` by two, `transition-guard` by one and
  `assign-action` by two.
  ⚠ **2026-09-28, deliberately:**
  `integration_resources/a_mesh_request_reaches_the_router/` (one engine
  document: three counters, the two guards on `done.invoke.ask` and
  `error.invoke.ask`, three assigns) raised `engine-documents` by one,
  `datamodel-variable-init` and `assign-action` by three and
  `transition-guard` by two. Its Mesh request's `<param>`s were literals, so
  the new `mesh-rpc-request-expr` cause had no population in the tree yet.
  Then
  `integration_resources/a_send_content_expr_is_the_payload/` (one engine
  document: eight data items, seven assigns, three guards over `_event.data`,
  one `<if>`, and four `<content expr>` sends) raised `engine-documents` by
  one, `datamodel-variable-init` by eight, `assign-action` by seven,
  `transition-guard` by three, `if-condition` by one and `send-dynamic-attr`
  by four. Then
  `integration_resources/a_send_reaches_only_what_its_target_names/` (one
  engine document with an inline child: eight data items, eight assigns, one
  `<if>`, two `<content expr>` sends of its own and a child whose reply
  carries a third) raised `engine-documents` by one,
  `datamodel-variable-init` by eight, `assign-action` by eight,
  `child-invoke-needs-script-engine` by one, `if-condition` by one and
  `send-dynamic-attr` by two. Then the Mesh request fixture's `force` param,
  computed so the request's event data is pinned as typed, gave the
  `mesh-rpc-request-expr` cause its first population: 1. Then the host
  invoker fixture's `refusing` state (a start the host refuses: two
  counters, the guard on `_event.data.reason`, two assigns) raised
  `datamodel-variable-init` by two, `transition-guard` by one and
  `assign-action` by two. Then
  `integration_resources/a_delayed_send_reaches_what_its_target_names/` (one
  engine document with two inline children: nine data items, eleven assigns,
  three `<if>`s, the guard on the second `hello`, and one delayed
  `<content expr>` send to a child) raised `engine-documents` by one,
  `datamodel-variable-init` by nine, `assign-action` by eleven,
  `if-condition` by three, and `transition-guard`,
  `child-invoke-needs-script-engine` and `send-dynamic-attr` by one each.
  Then `integration_resources/an_error_ends_the_block_it_was_raised_in/`
  took three more onentry blocks, each on an `<if>` whose own cond fails
  (eight data items, ten assigns; the two conds that read the datamodel on
  `<if>`s and one on an `<elseif>`, where the `false` and `true` conds beside
  them are constants), and raised `datamodel-variable-init` by eight,
  `assign-action` by ten, `if-condition` by two and `elseif-condition` by
  one; `engine-documents` did not move, as the document already needed one.
  ⚠ **2026-09-29, caught up:** `tests/mesh/wss_loopback/client.scxml` took
  an `<invoke type="sce:mesh-rpc">` whose two `<param>`s are expressions
  (`b9ffee0e86`) and raised `engine-documents` and `mesh-rpc-request-expr`
  by one each; it landed without this table, so `main` read red until
  the next entry below re-derived the whole block. Then
  `integration_resources/a_target_expression_is_routed_as_its_literal_is/`
  (one engine document with an inline child: twenty data items, fifteen
  assigns, the two guards on `_event.type`, and twelve `targetexpr` sends)
  raised `engine-documents` and `child-invoke-needs-script-engine` by one,
  `datamodel-variable-init` by twenty, `assign-action` by fifteen,
  `send-dynamic-attr` by twelve and `transition-guard` by two.
  ⚠ **2026-09-29, caught up again:** `tests/mesh/motor_delayed_reply_expr.scxml`
  (one engine document: a delayed reply whose peer is a `targetexpr`,
  `641fb130a3`) raised `engine-documents` and `send-dynamic-attr` by one each,
  and `integration_resources/a_send_reaches_only_what_its_target_names/`'s
  `afterOrphan` counter (`c0b9808b26`: one `<data>` and the assign that marks
  the orphan `#_parent` send passed) raised `datamodel-variable-init` and
  `assign-action` by one each. Both landed without this table, so `main` read
  red until this entry re-derived the whole block from the test's output.
  Then `integration_resources/a_delayed_http_send_is_posted_when_due/` (one
  engine document: one data item and a delayed BasicHTTP `targetexpr` send;
  the `<param>` is a literal, so it counts nothing) raised `engine-documents`,
  `datamodel-variable-init` and `send-dynamic-attr` by one each. ⚠ **2026-09-30,
  deliberately:** the same document's `zeroexpr` send (a `delayexpr` that
  evaluates to `0ms`, which the zero-delay case needs because a literal `0s`
  is finished at build time and never reaches the run-time check) raised
  `send-dynamic-attr` by one more, 64 to 65. It landed without this row, so
  `main` read red until this entry. ⚠ **2026-09-30, deliberately, again:**
  `integration_resources/a_send_reaches_only_what_its_target_names/` took the
  same orphan `#_parent` through a `targetexpr`, at once and delayed (the
  document carries a `#_parent` send, so its machine can have a parent and be
  started without one, which no other `targetexpr` fixture's root does): three
  data items, two assigns and two `targetexpr` sends raised
  `datamodel-variable-init` by three (446 to 449), `assign-action` by two
  (386 to 388) and `send-dynamic-attr` by two (65 to 67).
  ⚠ **2026-10-02, deliberately:** `tests/integration/external_chain_is_bounded.scxml`
  (one engine document, and it has to be one: its `zero_expr` outcome needs a
  `delayexpr`, which `sce-static` refuses; seven data items, fifteen assigns,
  two guards, and two `delayexpr` sends)
  raised `engine-documents` by one (264 to 265), `datamodel-variable-init` by
  seven (449 to 456), `assign-action` by fifteen (388 to 403),
  `transition-guard` by two (242 to 244) and `send-dynamic-attr` by two (67 to
  69). It landed without this entry, so `main` read red until this one; the
  block was re-derived from this test's output, not merged.
  ⚠ **2026-10-04, deliberately:**
  `integration_resources/an_event_keeps_the_name_it_was_sent_under/an_event_keeps_the_name_it_was_sent_under.scxml`
  (one engine document, and it has to be one: the child's guard reads
  `_event.name`, the name an event arrived under, which no `sce-static` machine
  has — the stem exists to hold that name on seven channels) raised
  `engine-documents` and `child-invoke-needs-script-engine` by one each (266 to
  267 and 55 to 56). It landed without this entry, so `main` read red until
  this one.
  ⚠ **2026-10-04, deliberately, again:** two documents of the arrival-name
  work, each of which has to be an engine document because its point is a name
  `sce-static` cannot hold. `backends/c/tests/integration_resources/autoforward_keeps_the_arrival_name/`
  (an autoforwarding inline child whose two guards read `_event.name`; the
  child is split out and not tracked, but needs an engine) raised
  `engine-documents` and `child-invoke-needs-script-engine` by one each (267
  to 268 and 56 to 57).
  `integration_resources/a_computed_event_name_is_matched_like_any_other/`
  (six `<send eventexpr>`, over the external and the internal queue, now and
  after a delay, and the six guards that take each only when `_event.name` is
  the whole name sent) raised `engine-documents` by one (268 to 269),
  `transition-guard` by six (244 to 250) and `send-dynamic-attr` by six (88 to
  94). The block was re-derived from this test's output, not merged; the two
  floors are a sweep-shrink guard, not a ceiling, and stay where they were.
  ⚠ **2026-11-03, deliberately:** `tests/integration/inbox_probe.scxml` (one
  ECMAScript document: the machine appends each event it takes, with its
  untyped `_event.data`, to one string, so that the order in which the C++
  engine's inbox applied what other threads posted can be read back; one
  data item, three assigns; docs/adr/0084) raised `assign-action` by three
  (403 to 406). `engine-documents` and `datamodel-variable-init` rose too and
  stayed under their ceilings.
  ⚠ **2026-11-05, deliberately:** a `<send>`'s inline `<content>` text that is
  an expression of the document is now a cause of its own,
  `send-content-expr`, because the reading of the text no longer follows from
  whether something else needs an engine (`filters::inline_content_reading`).
  One tracked document carries one: `told` in
  `sce-build/tests/fixtures/host_processor/statechart_host_request.scxml`
  (`n + 1`), which needed an engine already. The block was then checked
  against this test's output, which agrees on it. The same change's fixture
  `inline_content_is_read_by_its_data_model.scxml` raised
  `child-invoke-needs-script-engine` by one (57 to 58): its `reporter` child
  ends with an inline donedata `<content>`, which still costs the child an
  engine, since a generated parent lifts a child's done data from the child's
  engine state.
  ⚠ **2026-11-06, deliberately:**
  `integration_resources/an_assignment_keeps_the_document_it_is_given/` (one
  ECMAScript document: one data item with an initializer, two assigns of
  `_event.data`, two guards that read the DOM through each location) raises
  `engine-documents` by one, `datamodel-variable-init` by one (473 to 474),
  `transition-guard` by two (256 to 258) and `assign-action` by two (410 to
  412). The figures were derived by reading the document against
  `script_engine_analyzer`, not from this test's output; where the two
  disagree the test's block is the one to carry.
  ⚠ **2026-11-06, deliberately, predicted from the fixtures and not yet
  measured:** a `<donedata>`'s inline `<content>` text now costs an engine only
  when it is an expression of the document, the one reading every backend's
  `<final>` template already asked (`filters::inline_content_reading`), as a
  `<send>`'s does. A C11 machine with no engine holds such a text in its own
  `done_data` buffer (`SCXMLModel::holds_done_data_outside_engine`), and a
  parent asks every child for its done data through the child's
  `_done_data_wire`, wherever it holds it, so the reason the entry above gave
  no longer holds. Five records of `donedata-content` were fixed readings and
  leave it (10 to 5): test294's `'foo'`, test529's `21`, the long text of
  `backends/kotlin/tests/fixtures/jvm_long_text/jvm_long_text_ecmascript.scxml`,
  and both finals of
  `sce-build/tests/fixtures/codegen_smoke/final_inline_text.scxml`, which
  carried nothing else and leaves `engine-documents`. The
  `reporter` child above needs no engine now, so
  `child-invoke-needs-script-engine` falls by one (58 to 57). The five that
  stay are `<content expr>`s. With both entries `engine-documents` is 274.
  A consumer pairing `cond="cpp:…"` with
  `datamodel="null"` is a separate population living in its own
  repository, and this number does not see it.
- **50% of judged documents need an engine** (264 of 524). The remaining
  50% already compile without one, which is what makes "the engine is a
  fallback" a description of the tree rather than an aspiration.
  ⚠ This figure was previously stated as 32%, taken over the 736 walked
  documents rather than the 475 the causes were measured over. The
  population did not change; the denominator was wrong.

## What this cost before

The first instrument was a shell gate running one `sce-codegen check` per
tracked document: **2610s**, against a `PUSH_BUDGET_S` of 300. Almost none
of that was the measurement.

- `check`'s contract is that it reaches the verdict `generate` would --
  the same parse, the same validators, **the same backend codegen** -- and
  with no `--language` it sweeps every backend. The census reads two
  fields that a parse and an analyze already produce.
- One process per document paid a 95 MB debug binary's start-up 736 times.
  Putting 50 documents through a single process changed nothing (148s),
  which is how the cost was identified as compute rather than spawn.

Neither finding justified moving the gate somewhere the cost would be less
visible. Parsing and analyzing the whole corpus in one process is already
paid for several times over in the same lane -- `scope_obligation` does
exactly this per tracked document -- and the census now costs 0.65s.
