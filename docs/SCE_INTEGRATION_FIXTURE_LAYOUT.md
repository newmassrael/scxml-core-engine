# SCE Integration Fixture Layout (Non-W3C-IRP)

This document records the per-backend layout for hand-curated integration
fixtures — SCXML programs that exercise semantics not covered by the W3C
IRP suite. The W3C IRP suite (under `resources/<N>/test<N>.txml`, where
each fixture is regenerated to `test<N>.scxml` and consumed by the
per-backend W3C harnesses) remains the spec-conformance baseline; the
integration layer described here is strictly additive.

The stems are the directories under `integration_resources/`; this document
does not restate them. An earlier revision did, and the list was wrong within
one round of a stem being added — `event_origin_is_a_location` landed and the
sentence still named eleven.

A fixture placed there is a **seven-channel commitment** — C++ Interpreter,
C++ AOT, Rust, Go, Kotlin, Python, C11 — and the commitment splits in two.

The sites that GENERATE each channel are loud when they are missing: the two
CMake registrations (the build fails). The Rust, Go, Kotlin and Python
machines need no site of their own: `tools/codegen/trees/rust-integration.toml`,
`go-integration.toml`, `kotlin-integration.toml` and `python-integration.toml`
generate every directory of `integration_resources/` (ADR 0097), and the Rust
crate's build script declares a module for each directory it placed.

The sites that ASSERT are silent. Generated code that nobody runs still
compiles, so a stem can land with a machine in all seven channels and a test
driver in two while every gate stays green. That is not hypothetical:
measured 2026-08-11, `event_origin_is_a_location` had exactly that shape, and
when the five silent channels were finally asked, all five were violating the
clause the fixture exists to prove. `sce-build/tests/integration_stem_registration.rs`
now requires both halves — including this document's own entry, because a
fixture with no recorded axis is an axis nobody chose.

A fixture whose semantics only some backends implement does not belong here —
its committed trees would advertise coverage that does not exist. Close the
parity gap first, then add the fixture.

`autoforward_event_fields` covers W3C §6.4's exact-copy requirement for
`<invoke autoforward="true">`: the forwarded event must reach the child with
its `_event.data`, `_event.origin` and `_event.invokeid` intact. Every channel
asserts it — C++ Interpreter + AOT, Rust, Go, Kotlin, Python, C11 — because
each backend forwarded only the event name (Python: name + payload) until the
carrier landed.

`an_event_keeps_the_name_it_was_sent_under` covers the name an event arrives under
(W3C §5.10 with §3.12.1): a transition on `request` takes `request.new` by
whole-token matching, and `_event.name` is then the name the event was sent under,
not the descriptor it was matched through. The parent writes `request.new`; the
child writes only `request`, so the name reaches it from outside the document it is
matched in — the one way a name a document does not write can arrive. Every channel
asserts it, because every AOT engine carried an event as the enum member of a name
its document writes: before the arrival name travelled beside the member
(`ARCHITECTURE.md` "Event Names at the Door") such a name was dropped, and where it
was delivered the child was told the shorter one. The public IRP suite never reads a
name its document does not write, so nothing else fails.

`a_computed_event_name_is_matched_like_any_other` covers the same rule for a name the
machine computes itself (W3C §3.12.1 with §5.10): a `<send eventexpr>` names its event
at run time, so no build can know the name, and it has to meet the rule a name that
arrives from outside meets — the document's own event of that name, else the longest
token prefix of it the document writes, else its wildcard — and tell the machine the
whole name. The document sends six, each waiting for the one before it: to this
session's external queue now (`request.new` takes the transition on `request`), to it
after a delay (`other.thing` takes `*`), to the internal queue now and after a delay,
and — with the target computed too (`targetexpr`), which every engine routes through
the table that classifies a target value — to `#_internal` now and to this session by
its id after a delay; each is taken only when `_event.name` is the whole name. The
delay is the point of the second, the fourth and the sixth: a scheduler entry that
held the member and not the name delivers an event the machine is then told is called
something shorter. Every channel
asserts it, the Interpreter's included; before it every AOT engine looked a computed
name up exactly in the table of the names its document writes and dropped one that
was not in it, in silence (`ARCHITECTURE.md` "Event Names at the Door").

`flat_lifecycle` and `nested_lifecycle` cover the transition function a document
may declare (`sce:transition-function="emit"`, SCE Accepted Subset §2.21,
`docs/SCE_TRANSITION_FUNCTION.md`): a pure function of (state, event) the generator
computes at build time, by the selection rule every engine follows at run time, and
writes beside the machine. The axis is that the two are one fact. Every driver walks
its engine to each state of the function by the shortest event path the function
gives, sends it every event there, and holds the configuration the engine reaches,
and whether it took the event or discarded it, to the function generated beside the
machine — the Interpreter included, which generates nothing and is held to the
function the build computed for the same document. The flat document is a cycle
with a targetless transition and a self-transition with a target, and no final;
the nested one reaches every selection rule: transitions held by an ancestor, each
way a compound state names its default child, an internal and an external
transition, a prefix and a wildcard descriptor, and a top-level final. The drive is
written once per language and shared by the two stems
(`backends/rust/tests/src/transition_function_equivalence.rs`,
`backends/go/tests/harness/transition_function.go`,
`backends/kotlin/tests/src/test/kotlin/com/sce/integration/TransitionFunctionEquivalence.kt`,
`backends/python/tests/integration/transition_function_equivalence.py`,
`backends/c/tests/integration/transition_function_equivalence.h`,
`tests/integration/TransitionFunctionEquivalence.h`). Each committed tree holds the
function beside the machine: Rust declares it as a module in the stem's `mod.rs`, Go
as the package directory `<stem>_transition_function/`, Kotlin as the file
`<stem>TransitionFunction.kt`; the Python module is generated beside the machine's
and gitignored with it, and C++ and C11 generate it at build time.

**Fixtures stay on one axis.** `autoforward_event_fields` returns the child's
verdict as its own event rather than as `<donedata>`, so a regression in the
donedata lift cannot surface as an autoforward failure; `donedata_local_invoke`
owns that axis. An earlier revision coupled the two and a C11 donedata gap
masqueraded as an autoforward bug on that backend alone.

The donedata axis is split the same way. `donedata_local_invoke` pins the
payload *shapes* — a `<param>` table and a `<content>` scalar — on a child
whose initial configuration is already its top-level `<final>`, so the lift
and the `done.invoke.<id>` raise sit in the same call. `donedata_late_completion`
pins the *timing*: the child answers an event first and reaches `<final>` two
macrosteps in, which is a different completion-detection site in every AOT
backend. It reuses the sibling's `<param name="result" expr="42"/>` payload
verbatim so a shape the sibling already proves green cannot be what fails
there. Deleting the late-completion lift from
`tools/codegen/templates/c/invoke_methods.jinja2` reds
`c11_integration_donedata_late_completion` while
`c11_integration_donedata_local_invoke` stays green — the sibling is
structurally blind to that site.

`send_param_payload` covers W3C §6.2's `<param>` payload contract on the two
send paths that had no runtime witness — one `<send target="#_parent">` from a
`datamodel="null"` child, which needs no script engine, and one
`<send target="#_internal">` whose params must arrive as `_event.data`. Both
were fixed at the template layer while no committed fixture had a machine of
either shape, so every suite could show was that nothing regressed. The two
land in distinct final states (`failChildPayload` / `failInternalPayload`) so a
failure names the path rather than reporting "payload lost". Its last phase
asks that the payload is JSON at all (RFC 8259 §7): a value holding a newline
and an object whose member names hold `"` and `\`, which Kotlin wrote raw until
2026-09-27, so the receiver read no `_event.data`. The names are an object's
members, not `<param name>`s, because W3C types the latter NMTOKEN and a
document could not spell them there (`kotlin_event_data_is_json.cases`). Adding it closed
two C11 parity gaps that the missing fixture had hidden: a literal param was
formatted through the runtime Lua formatter, which does not compile in a
machine with no `lua_State`; and `<send target="#_internal">` with `<param>`
children fell through to the unenumerated-shape fallback and raised
`error.execution`.

`send_namelist_over_http` covers the two halves of `<send namelist>` on the
BasicHTTP wire, both of which the IRP corpus states and neither of which it
measures. W3C §C.2 asks that a namelist's names and values become POST
parameters; test518 is titled exactly that and its whole verdict is
`<transition event="test" target="pass"/>`, which passes on arrival whatever
the form carried — the Rust channel posted an empty form for as long as that
was the only witness, because its BasicHTTP arm collected `<param>` alone.
W3C §6.2.3 discards a message whose arguments would not evaluate and §5.9.2
reports it; `<param>`'s per-item exception (§5.7.1, "ignore the name and
value") has no counterpart for a namelist anywhere in the specification, so
the two clauses are complementary rather than competing. The fixture reads
its own posted form back out of the echoed event, the way test567 reads a
`<param>`, and settles the negative half on a delayed `<send>` the way
test553 does. Adding it found one clause with two implementations inside
C11: its SCXMLEventProcessor arm reads a namelist item with a declared-guard
and is right, while its BasicHTTP arm lowered the same item through the
ECMAScript frontend, which refused the document instead of raising at run
time — invisible to test553, which declares no `<data>` at all.

Hosted by Rust, Go, Python and C11. Not by C++ or Kotlin, and the reason is
recorded in `sce-build/tests/integration_stem_registration.rs`: the C++
integration lane's own server answers a fixed body rather than echoing the
form, and the Kotlin test tree binds no BasicHTTP harness at all. Both are
missing harness, not engine behaviour.

`invoke_param_error_starts_the_child` covers the one place two clauses meet
over a `<param>`. W3C §6.4.2 terminates an `<invoke>` when "the evaluation of
its arguments produces an error", and the sentence after it — "Otherwise the
Processor MUST start a new logical instance" — makes the alternative explicit.
W3C §5.7.1 says a failing `<param>` costs `error.execution` and "MUST ignore
the name and value", then delegates only the SUCCESSFUL name and value to the
context: "See 5.5 `<donedata>`, 6.2 `<send>` and 6.4 `<invoke>` for details."
5.7.1 governs, because it has already said what the failure costs in this
context by name — reading 6.4.2 over it leaves "ignore the name and value"
with no invoked session for the name to be absent from. test343 settles the
same clause from the `<donedata>` side and no IRP document reaches the invoke
context, which is why every channel answered differently and none was red:
five were silent (C++ AOT wrote a log line, which is not a queue), and two —
Kotlin and the C++ Interpreter — cancelled the whole invoke without saying so,
which a document sees as a stall rather than as an error.

The child reports from a `<transition>` body rather than `<onentry>`, and that
is a deliberate un-binding of two axes: C11 used to seed an invoke's params
AFTER `_init_with_parent`, which had already run the child's `<onentry>`, so a
child that reported on entry would have measured the seeding ORDER instead of
what a failed `<param>` costs. That order was its own debt, the C11 `_init`
split, and docs/adr/0098 closed it: a C11 child's start (`_init_with_parent`,
or `_init_invoked` for a child that does not address its parent) takes the
values its invoke hands it before it declares its datamodel, so its top-level
`<script>`, its first `<onentry>` and its first macrostep read them. The
fixture keeps reporting from a transition body, which is still one axis.

`a_child_takes_a_handed_value_in_place_of_its_data` covers what a child does
with the values an `<invoke>` hands it (§scxml-6.4, docs/adr/0098): a value
whose name is the id of a top-level `<data>` of the child is that `<data>`'s
initial value, declared in place of its own, so the `<data>`'s own expression
is never evaluated; a state's `<data>`, early- or late-bound, never takes one;
a name no top-level `<data>` declares is not added; an object arrives whole,
as the child's own copy; and the child's top-level `<script>`, first
`<onentry>` and first macrostep read the handed value. Where
`invoke_param_seeds_declared_child_data` asks which session EVALUATES a
`<param>`, this one asks what the child's START does with the value it is
given, and in what order. Its children's own expressions fail
(`undefined.invalidProperty`) or act (`effects.push(..)`), which is what makes
"evaluate, then overwrite" observable: five backends did exactly that before
the ADR, and every W3C fixture that seeds a child (226, 240, 241, 243, 244,
245, 276) seeds a `<data>` whose own value is `0` or absent, so none told the
orders apart. The parent keeps each child's report in its own `<data>` and
judges it, landing a failure in a `<final>` named for the sentence that broke,
and it judges the child's error count after every other value: a driver over
an engine that refuses to hold `refusable` (C++ Interpreter and AOT, Rust, Go,
Kotlin) reaches `failChildRaised` with every other value in its place, which
is §scxml-5.3's answer for a value the session cannot hold. The first draft of
each backend's step carried its own document beside its driver; they were
folded into this one when the last backend landed, and two questions only one
channel can ask stayed outside it: C11's bounds on the copy between two Lua
states (`backends/c/tests/integration_resources/a_handed_value_past_its_bounds_is_its_datas_error/`)
and a `datamodel="sce-static"` child's typed handed values
(`tests/integration/a_static_child_declares_its_data_with_a_handed_value.scxml`).

`empty_finalize_updates_the_location` covers the clause an empty element
carries. W3C §6.5.2 gives `<finalize>` with no executable content a meaning of
its own — the Processor "MUST update the data model each time an event is
received from the child process ... for each item in the 'namelist' attribute
and each such `<param>` element ... as if by `<assign>` with any return value
that has a name that matches" — and then draws the line: "the automatic update
does not take place if the `<finalize>` element is absent as opposed to empty."

Nothing here asked it. The whole corpus holds two `<finalize>` documents —
W3C test233 (the content runs before transition selection) and test234 (in
parallel, only the invoking state's runs) — and zero empty ones. Measured
2026-08-22 the clause had no implementation either, and for a reason worth
recording: `finalize_content` is one string, so an empty element and a missing
one were the same value, and every engine gates the finalize step on that
string being non-empty. The clause was unrepresentable rather than merely
unimplemented. The fix is the clause's own wording — "as if by `<assign>`"
names the content the empty element stands for, so both parsers synthesise
that content and every channel's existing finalize path runs it unchanged.

Adding it found a second gap on the way: the `<finalize>` body reaches the
engine as author-language text, and Rust and Go handed the parser's JavaScript
to a Lua engine unlowered. A `<finalize>` worked there only when its
JavaScript was valid Lua as well — test233's single bare assignment is, which
is why the surface passed on a coincidence. Python and C11 already applied
`to_lua_script`; Kotlin needed none at the time (its default engine was Rhino,
a JavaScript engine) and neither does the C++ AOT channel (its engine lowers
author-language text itself, through `sce-build`'s ECMAScript frontend), which
is why the fix landed in exactly two templates. ⚠ Kotlin's half of that
sentence expired on 2026-08-30: its templates render `<script>` through the
`to_script_source_script` pair filter, so the run's `--script-engine` decides,
and the default lowers at build time. The reason it still needs no
`to_lua_script` is the pair filter, not Rhino.

The children answer from a `<transition>` body rather than `<onentry>`, and
the two invokes are sequential rather than parallel: §scxml-6.5's "only the
finalize code in the original invoking state is executed" is test234's axis,
and running both at once would let that clause decide this fixture's verdict.

The autoforward family is three fixtures on three questions, and each was
built blind to the other two. `autoforward_done_invoke` pins *which* events
are forwarded: Appendix D's `mainEventLoop` forwards whatever comes off the
external queue without consulting its name, so `done.invoke.<id>` is inside
the set and the only exclusion — the cancel event — is expressed as control
flow rather than as a name test. `autoforward_internal_queue` pins the
negative half, which the same loop expresses purely by position: the internal
drain has no forwarding step at all, so an `error.execution` raised there must
never reach a child, and must be excluded by *where it was raised* rather than
by a filter that recognised its name. `autoforward_dequeue_point` pins *when*:
the forward sits one statement after the dequeue and before transition
selection, which neither sibling can see, because both were deliberately built
to be blind to it.

`invoke_precedes_external_dequeue` and `invoke_precedes_dequeue_midrun` split
Appendix D's invoke-before-dequeue ordering the same way. The first pins the
start-up case: the external queue is named exactly once in `mainEventLoop` and
it is after `invoke(inv)`, so an engine that folds the external drain into the
macrostep loop consumes what `<onentry>` queued while the children do not yet
exist — a lost event, not a reordered one. The second pins that the ordering
is not a property of start-up: `statesToInvoke` is filled by `enterStates`, so
a state entered by an *external* event's transition arms an invoke that must
start before the next event comes off the queue. An engine that drains to
exhaustion inside one step passes the first and fails the second.

`nested_final_not_terminal` covers W3C SCXML 3.7: only a `<final>` whose parent
is the `<scxml>` element ends the session. Appendix D's `enterStates` splits
the two cases in one branch, so `isFinalState(s)` is a structural question and
not by itself the completion criterion. An engine that answers "has this
session ended?" with the bare structural predicate reports completion the
moment a compound state finishes, while the machine is still live. The trap is
the naming: Appendix D's separate `isInFinalState(s)` is a third thing again,
asking whether a compound or parallel state has completed for the done.state
computation.

`event_descriptor_spellings_agree` covers W3C SCXML 3.12.1: a transition with
`event` of `wild`, one with `wild.`, and one with `wild.*` are "functionally
equivalent since they are token prefixes of exactly the same set of event
names", and a descriptor ending in `.*` matches "zero or more tokens", so a
bare `.*` is an empty token prefix that matches every event. The axis is
descriptor matching itself, which is why the fixture carries no `<invoke>`,
no `<parallel>`, no delay and no datamodel.

Its cases are all positive polarity — the descriptor under test must fire for
the machine to reach `pass` — because the W3C corpus writes these descriptors
only in negative polarity. Test 399 sends `foo.zoo` to `foo.*` and catches its
bare `foo` with `event="*"`, so no W3C document delivers a bare `foo` to a
`foo.*` handler; and tests 311, 312, 313 and 314 each write
`<transition event=".*" target="fail"/>`, which an engine whose `.*` matches
nothing passes by never taking the transition it must not take. Measured
2026-09-13, that is how five of the seven channels came to disagree with the
clause under a green conformance suite. A fourth state, `bounded`, guards the
opposite error: a matcher repaired by stripping `.*` and comparing raw string
prefixes would match `wilder` against `wild.*`, which the token rule forbids.
Each case has its own failure final, so one assertion per channel names the
spelling that disagreed.

⚠ Not every case measures every channel, and the difference is worth stating
rather than leaving a reader to assume. `suffixed`, `dotted` and `bounded`
reach a runtime matcher on C++, Rust, Go and Python, and the analyzer's
precomputed lists on Kotlin and C11 — both halves are real there. `universal`
is different: a bare `.*` compiles to Kotlin's `else` arm and to C11's
`event != EVENT_NONE`, so on those two channels no matcher is consulted and
the case cannot fail. It measures `.*` on the four matcher channels only.

`wildcard_in_document_order` owns what a matching wildcard still has to
respect. W3C SCXML 3.12.1 lets `*` match every event and changes nothing else,
so 3.13's `cond` still decides whether the transition is enabled, and a
`type="internal"` transition whose target is a proper descendant of its
compound source still does not exit that source. The Kotlin generator used to
hoist a bare wildcard out of its state's transitions into a hand-written `else`
branch, and that branch carried no condition and spelled
`TransitionResult.External` instead of calling `render_result`, which is what
reads `is_true_internal`. Both left with the hoisting in `6d42d6735a`, and
neither had a witness: measured 2026-09-15, no W3C document and no fixture here
writes a wildcard with a `cond` or with `type="internal"`.
`event_descriptor_spellings_agree` owns which spellings match; this fixture
owns what a match leaves in place.

Four cases, each with its own failure final. A guarded wildcard with its guard
false must leave the event to its ancestor's transition; the same wildcard with
its guard true must fire, which is the control — a repair that never fires a
guarded wildcard passes the first case and fails this one. An internal wildcard,
guarded and then unguarded, must run its source's `<onentry>` once. The two
internal cases are separate because a generator that keeps document order emits
a guarded wildcard in place and an unguarded one as the branch that ends the
list, and each is a place to render the result by hand.

Measured 2026-09-15 by reverting each repair in
`tools/codegen/templates/kotlin/process_event.kt.jinja2` and regenerating this
stem's Kotlin tree. Sealing a guarded wildcard as `else` without its condition
lands the Kotlin driver in `failGuardIgnored`; a hand-written
`TransitionResult.External` in place of `render_result` lands it in
`failSealedInternalReentered` from the sealing branch and in
`failGuardedInternalReentered` from the guarded one. Each revert fails its own
case and no other. They are recorded here rather than as a `scripts/mutate`
casefile because that harness runs cargo and ctest, and the Kotlin witness runs
under Gradle.

`parallel_regions_take_own_transitions` covers W3C SCXML 3.4: when one event
enables a transition in more than one region of a `<parallel>`, every such
region takes its own in the same microstep. The fixture is asymmetric on
purpose, because a symmetric one passes under a wrong exit set as readily as
under a right one — one region's transition is an external self-transition,
whose domain Appendix D resolves through `findLCCA` over `getProperAncestors`,
candidates that never include the state itself. Answering with the state left
`computeExitSet`'s climb without a stopping point: it ran to the document root,
the exit set named the enclosing `<parallel>`, and conflict resolution preempted
the other region. The verdict is a top-level `<final id="settled">` guarded on
both regions' assignments having run, so a region that moved without executing
its transition content still fails — and a top-level final is the one
observable every backend exposes, including the ones that report a single
current leaf rather than a configuration.

`parallel_self_transition_keeps_its_leaf` owns the axis immediately after that
one: a region that took an external self-transition still holds an atomic
state, so it answers the NEXT event. The two are separate fixtures because the
sibling's question can be answered correctly by a configuration that is already
broken — a region can take its transition and run its content exactly as
required and still be left holding no leaf, which is present by every ancestor
test while nothing inside it can ever fire again. Measured 2026-08-14 with the
defect `sce-build/tests/mutations/parallel_microstep_owns_exit_and_entry.cases`
restores: the sibling's whole C++ AOT driver stays green (SURVIVED, 0/2 red)
and this one's goes red (CAUGHT, 1/2). What differs is which region the
engine's single current-state pointer is resting in when the event arrives —
re-exiting a leaf the microstep has already moved out of is harmless, and
re-exiting one it just re-entered is the loss — so the self-transitioning
region is first in document order here and second in the sibling. The deeper
region answers `e` once and then goes quiet, which leaves the second `e`
addressed to the self-transitioning region alone, and `settled` is guarded on
`n == 1 && m == 2`.

`ancestor_entry_is_not_default_entry` covers W3C SCXML 3.3 + Appendix D: a
compound state entered only because the transition's target lies inside it does
not take its default initial child. Appendix D asks that as two functions —
`addDescendantStatesToEnter` for the target, `addAncestorStatesToEnter` for
everything between the target and the LCCA — and an engine with one entry
function answers both with the first, leaving two children of one compound
state in the configuration.

Two things had to be true at once for that to survive the W3C IRP suite, and
the fixture is shaped by both. The first is that the block computing the
default child is emitted inside `{% if model.has_parallel_states %}` in every
backend's entry-action template, so a machine with no `<parallel>` never grows
the code that has the defect — measured 2026-08-15, this same document with
`drive` promoted to the root passes on the Rust channel while the defect is
still in the templates, which is why the second region `idle` is load-bearing
and answers nothing. The second is that the extra child is a *sibling* of the
target rather than an ancestor of it, so every structural check still holds and
the engine's current-leaf pointer is right; a document only notices when the
spurious state DOES something. The verdict is therefore a counter written by
that state's `<onentry>`, and `settled` is guarded on
`targeted == 1 && defaulted == 0` so a run that never reached the target fails
the same way one that entered both does.

It was found by running `examples/ai_loop/ai_loop.scxml`, not by reading: there
the wrongly-entered state's `<onentry>` sends the opening prompt, so the
supervised session was re-introduced to itself every time a person answered a
dialog — on both AOT engines, with every W3C fixture green.

`event_data_arrives_as_sent` covers W3C SCXML 5.10 + B.2: a payload a HOST
injects reaches the datamodel as a value. Every other fixture here drives its
machine with an empty payload — measured 2026-08-16, the data argument was
`""` in every call on every channel — so the boundary an embedder calls was
covered by nothing, while the payload paths the W3C IRP suite does exercise
(`<send><content>`, `<param>`, `<donedata>`) all originate INSIDE the document
and are lowered on separate code.

The document asks five claims and lands each failure in a `<final>` of its own:
`mangled` when a JSON object did not become addressable properties, `garbled`
when text did not arrive as that string, `evaluated` when a payload shaped like
an expression was RUN, `flattened` when a well-formed XML payload did not become
a DOM, `swallowed` when a payload that opens like XML but is not a document did
not reach the document at all, and `settled` when all five held.

The last two arrived on 2026-08-19 and are one question asked twice.
§scxml-B-2-8-1 conditions the DOM reading on the content BEING a document and
then closes with a MUST of its own — "Otherwise, the Processor MUST treat the
content as a space-normalized string literal" — so a leading `<` is a guess
about which reading applies rather than the reading itself. Nine script engines
gave four answers to that guess going wrong: Rust and Go answered nil, the two
C++ engines built a DOM out of whatever fragment happened to parse
(`XMLDocument::isValid` asked whether the tree was non-empty rather than whether
the parse succeeded), and C11 had no XML rung on the event path at all, so it
answered a string where its six siblings answered a document. Nothing sent such
a payload until the round before, which filled `_event.data` in at 192 `error.*`
raise sites with messages that name the failing construct — every platform error
opens with `<` and is not a document.

The XML payload carries leading whitespace on purpose: the reading is chosen by
the first non-blank character, and the scan past it is small enough to look
redundant. It is what a mutation to the C11 rung's scan is caught by.

The first guard tests `_event.data` before indexing it, which is not defensive style: a
backend that drops the payload leaves the variable nil, and the run would then
report an evaluation error rather than the missing payload.

Three defects, all silent, all found by giving the fixture a channel. C11 built
the assignment as Lua SOURCE (`_event.data = (<raw>)`) and discarded the load
result, so a JSON object parsed as a Lua array, a JSON object with a string
value did not parse at all and left the PREVIOUS event's data in place, and a
payload was executable code. C++ AOT emitted `currentEventMetadata_` only for
machines hosting an `<invoke>`, so the base engine's public `processEvent(Event,
const EventMetadata &)` did not compile for any other machine; and once it did,
that overload stored the metadata without populating the policy's pending
fields, which is what `_event` is bound from. The `<content>` path was green
throughout on all three.

`parallel_completion_raises_done_state` covers W3C SCXML 3.4 + 3.7: a
`<parallel>` is done once every region has reached a `<final>`, and that raises
`done.state.<parallel>`. A parallel owns no `<final>` of its own — the regions
do — so a rule that registers the event by walking from a final to its direct
parent never reaches it, while the C++ and C11 emitters raise it from the
grandparent regardless. The result was generated code naming an enumerator the
model never declared, which `check` cannot see because acceptance is decided
before anything is compiled. Nothing in the fixture listens for
`done.state.run`: an event named by a transition is collected from that
attribute, which would register it no matter what the `<final>` walk does and
leave the fixture unable to fail.

`parallel_done_state_is_delivered` covers the other half of the same clause,
and the split is forced rather than chosen. Its sibling above cannot listen for
`done.state.run`: an event named by a transition is collected from that `event`
attribute, so a listener would register the enumerator no matter what the
`<final>` walk does and leave that fixture unable to fail. What it proves is
therefore that the event is *declared*, which the build proves by compiling.

Declared is not delivered. A backend that names the enumerator and never raises
it, or raises it where nothing selects from, compiles clean and passes there.
Measured 2026-08-13: all six code-generating backends do raise it, and no
channel asserted so — every driver on the pair checked that the regions reached
`a2`/`b2`, which is the precondition and not the event. So this fixture
listens, and its verdict is the top-level `<final>` `settled`, which the
completion event alone can reach and which the Kotlin channel can observe
through the single current leaf it exposes.

One shape worth recording, because it cost a round of red drivers: completion
is selected in the SAME macrostep as the regions' finals, so once the step
returns the parallel has been exited and `a2`/`b2` are gone. Asserting them as
a precondition fails against an engine that has done exactly the right thing.
Each driver therefore makes one assertion and puts the configuration in its
failure message, where `a1`/`b1` and `a2`/`b2` name the two different defects.

`event_origin_is_a_location` covers W3C SCXML Appendix C.1: the origin of a
delivered event is the `location` the sending session published for the SCXML
Event I/O Processor, and that location is a usable `<send>` target. The public
IRP suite cannot separate the two halves — test336 and test350 both check
`_event.origin` by sending to it with the sender and the receiver being the
same session, so any value at all round-trips. This fixture puts a peer session
on the other end, which is the only arrangement where a bare session id and a
published location differ. A mismatch lands in `fail`; a routing violation
leaves the parent parked in `await_reply` and the harness times out, which is a
weaker signal on purpose, because a target that resolves nowhere produces no
event to transition on.

The fixture is single-axis to the point of comparing the two strings for
equality rather than testing a prefix: the guard is evaluated by whichever
engine the backend embeds, and a failed evaluation raises `error.execution` and
reads as a false condition — so a probe written with a method one engine lacks
reports a violation that is not there.

`session_ids_are_distinct` covers W3C SCXML 5.10: `_sessionid` is bound to the
system-generated id for the *current session*, so two sessions are two ids.
Appendix C.1.1 derives the address a session publishes from that id, which is
what makes a shared id a routing defect rather than a cosmetic one — two live
sessions reading one id publish one address, and a `<send>` addressed to
either reaches both. The public IRP suite cannot ask: every test that reaches
`_sessionid` runs a single session, so a processor handing the same value to
every session it starts passes all of them, which is what the C11 backend did
until this fixture was added.

Its reach is stated in the fixture rather than implied. The two children are
separate inline documents, so a processor deriving an id from the document
still tells them apart — this pins the property across the channels and does
not by itself reproduce the C11 defect. The same-document case, two sessions
of one machine told apart only by the ordinal the processor issues, is pinned
by `sce-build/tests/c11_session_identity.rs`, which instantiates one generated
machine twice; expressing it as a fixture would need a second canonical
document per stem, which the single-document regen contract above does not
carry.

Every channel asserts it, and the reason is the history: the C++ pair landed
first and its own comment claimed the other five answered the same question.
They had no driver at all. All five were violating the clause, in five
different ways — two names for one child session (Rust, Go), no conversion at
the `_event` boundary (all five), a `#_<invokeid>` origin that is §6.4's
addressing form rather than C.1's published location (C11), and two buffers
sized for an id rather than an address (C11), where a truncated address is
indistinguishable from a spec violation.

`invoke_unsupported_type` covers W3C §6.4.1: an `<invoke>` whose `type` names
no processor the platform implements is valid SCXML that must raise
`error.execution`, not a document to reject. Both engines were silent here in
different ways — the Interpreter substituted its SCXML handler for the unknown
type and started a child session the author never asked for, while AOT dropped
the `<invoke>` from the model outright and produced no observable at all. The
fixture is single-axis to the point of carrying no `src` and no `<content>`:
§6.4.1 classifies on `type` alone, before any child document would be
resolved, so a fixture that supplied one would let a child-materialization
regression masquerade as an unsupported-type regression. It is also why this
stem is the only one for which `sce-codegen --plan generate` names no child:
there is no child to synthesize.

Every channel asserts it, because wiring one backend does not close the
contract for the rest: the `Invoke::Unsupported` model variant is skipped by
each template's `scxml`-family filter until that backend is wired explicitly,
which moves the silent drop from the parser into the templates rather than
removing it. Measured directly during the work that added this fixture —
after the C++ lowering landed, five backends still emitted zero raise sites
while reporting successful generation. C11 needed three separate gates opened
(the entry-action switch, the `scxml_family` include guards, and an
`execute_pending_invokes` arm past the `| scxml` filter's index space), and
Rust passed a generated-source assertion while still resting in `probe` at
runtime, so the emit-site check and the runtime channel are not
substitutes for one another.

`invoke_candidate_selects_the_child` covers the other half of W3C §6.4.3:
the value the expression computes is the child that runs. Its axis is the
SELECTION, and it needs something no other invoke fixture in this tree has —
**two children that answer differently**. Every existing one has a single
child, or children whose answers are indistinguishable, so a machine that
ran the wrong document, or ran a build-time stub and ignored the value
entirely, passes all of them. That is measured, not hypothetical: five AOT
backends did exactly that and nothing went red (SCE_ACCEPTED_SUBSET.md
§2.13).

So `chosen` sends `from.chosen` to its parent and `other` sends
`from.other`. Right child reaches `pass`, wrong child reaches `fail`, stub
reaches neither and parks in `probe` — three outcomes, three states.

The expression computes a `file:` URI deliberately. Matching is on the
document stem, and a declaration that only recognised one spelling of a
path would be a trap rather than a contract.

⚠ The fixture earned its keep on its first run: the Python channel reached
`fail` because the stem was being cut out of a `ScriptValue`'s repr rather
than its string. A fixture whose candidates answered alike would have gone
green over it.

`a_hybrid_invoke_carries_its_arguments` is the same invoke's other axis: its
ARGUMENTS (W3C §6.4.1 + §6.4.3). The value always names `keeper`; the second
candidate, `bare`, exists to disagree — it declares `nowhere`, the one name
`keeper` does not — so a backend that filters by the wrong candidate's
`<data>`, or by all of them, hands `keeper` a variable it never declared, and
`keeper` reports `typeof nowhere` rather than leaving the leak to be inferred
from an absence. Three phases, each with its own invoke: four `<param>`s (an
expression, a `location`, `location=""`, and a name `keeper` does not keep), a
`namelist`, and an unreadable `namelist` beside a readable `<param>`, which
must start nothing. `keeper` reports from an eventless transition so every
backend has seeded it first. Expected: `errors` 2, `started` 2, `paramsOk` 1,
`namelistOk` 1, ending in `done`.

`a_self_sent_event_names_its_origin` covers W3C §C.1 from the sender's own
side: an event a session sends to itself carries that session's published
location as `_event.origin`, now and after a delay, and a reply sent to it
arrives — W3C test336's shape, which the public suite asks only once. Its last
phase is the other half of the same clause: a `targetexpr` that evaluates to
`''` names no session, so it raises `error.communication` and delivers
nothing. The send and the `settle` that ends that phase sit in two `<onentry>`
blocks, because the error ends the block it is raised in (§4.9); a `nowhere`
that WAS delivered arrives ahead of `settle` and is counted as `strayed`.
Measured 2026-09-28, three engines could only pass test336 by reading an EMPTY
target as "this session", because their self-sent events carried no origin
at all — two defects that cancel on the one test that sees them. Expected:
`immediateOk` 1, `replied` 1, `delayedOk` 1, `unreachable` 1, `strayed` 0,
ending in `done`.

`an_origin_is_the_address_its_sender_published` asks the same clause of every
route a session sends by (docs/adr/0090, test 1): a self-send, a child's send
to `#_parent` and a parent's send to `#_<invokeid>`. Each time `_event.origin`
is the location the sender published, `_event.origintype` is the SCXML
processor's URI, and a reply sent with `targetexpr="_event.origin"
typeexpr="_event.origintype"` arrives — the child's reply to its parent goes to
the parent's location, which is the half no other fixture asks. The self-send
is written with the alias `type="scxml"`, so the origintype it reads is the
URI the alias names and never the spelling. Expected: `selfOk` 1,
`selfReplied` 1, `childOk` 1, `childReplied` 1, `parentOk` 1, `parentReplied`
1, ending in `done`.

`an_event_no_processor_delivered_has_no_origin` is the absence (docs/adr/0090,
test 2): an event the host raises itself and the reply a host processor
answers a `<send>` with, both naming no party, read `_event.origin` and
`_event.origintype` as `''`. No engine invents an origin for them — neither the
receiving session's own address nor the SCXML processor's type. The driver
registers a processor for `x-sce-host`, the type the build is told the host
serves. Expected: `postedBlank` 1, `replyBlank` 1, ending in `done`.

`a_host_names_its_origin_in_its_own_terms` is the host's pair (docs/adr/0090,
test 3): a host-run `<invoke type="x-sce-host">` is ended with the origin
{`x-sce-host`, `motor`}, and the document reads `motor` and `x-sce-host`. The
address has no scheme, so an engine that read an address by its shape wrapped
it as an SCXML location, and one that defaulted the type reported the SCXML
processor. Expected: `hostNamed` 1, ending in `done`.

`a_peer_named_at_run_time_reaches_the_router` covers SCE_MESH.md §mesh-19's
run-time half: a `targetexpr` that evaluates to a Mesh peer (`#hmi`) reaches
the host's Mesh router, the `sce:mesh` host-served processor, as a literal
`#peer` target does — the build cannot lower it, because the peer is only
named once the expression is evaluated. Beside it, a `targetexpr` naming
`#_internal` is not a peer (`#_` stays W3C's) and still reaches this session.
The axis is the ROUTE, so each driver runs it twice: with a router registered
the router sees one request (processor `sce:mesh`, target `#hmi`, event
`ping`) and `refused` is 0; with none it is a send to a host processor nobody
serves, `refused` 1 (W3C §6.2.5). `looped` is 1 and the run ends in `done`
either way. Run on Rust, Go, Kotlin, Python and C11; not on C++, whose Mesh
route is the deploy-built `TransportRouter` the integration lane does not
build (`channel_cannot_host` in `sce-build/tests/integration_stem_registration.rs`
says so, and why).

`a_mesh_request_reaches_the_router` covers SCE_MESH.md §9.5's request half
on the same route: an `<invoke type="sce:mesh-rpc">` is lowered to a
host-served invoke of that type, which the host's Mesh router runs through
the runtime's mesh-rpc door. Each driver registers a router that records the
start and answers nothing, and checks the request — type `sce:mesh-rpc`, id
`ask`, src `#motor`, and the params `_mesh_event`, `_mesh_deadline_ms` and
`speed` in that order — then ends it three ways: completed, `answered` 1;
failed with the data `'unreachable'`, `failed` 1; no router registered, the
invoke names a type nobody runs, `refused` 1 (W3C §6.4.1). Each ends in
`done`. Run on Rust, Go, Kotlin, Python and C11; not on C++, whose generated
router takes the request itself and is built only from a `deploy.yaml`.

`a_send_content_expr_is_the_payload` covers W3C §5.6.2 on a `<send>`: a
`<content expr>` is evaluated when the send is, and its VALUE is `_event.data`
— a number arrives as a number, an object as an object, a string as the
string. Its last send fails, and what that costs is §5.6.2's to say, not
§6.2's "discard the message": error.execution, and the empty string as the
content's value, so the event still arrives carrying `''`; like a failing
`<param>` (`a_bad_send_param_ends_its_block`), the error then ends the block,
which the `<assign>` after the send shows by not running. The empty string
travels in its JSON spelling on every channel, because a bare empty wire is
"no data" and binds nothing. Measured 2026-09-28, three engines — the
Interpreter, Go and Rust — never read the `expr`, Kotlin and Python discarded
the message on failure, and the C++ AOT sent it without ending the block.
Expected: `numberOk`, `objectOk`, `textOk`, `errors`, `badArrived` and
`badEmpty` 1, `afterBad` 0, ending in `done`.

`inline_content_is_read_by_its_data_model` covers W3C §B.2 on inline
`<content>` text, a `<send>`'s and a `<donedata>`'s: the reading is the data
model's. Under ECMAScript the text is read first as an expression, so `21`
arrives as the number 21 and `{"k": 7}` as the object, text that is no
expression arrives as the space-normalized string (`two words`), and XML is a
document the receiver builds from the text. The sends come from an inline
child, `emitter`, that needs a script engine for nothing, because that is the
shape where a send's reading used to differ; the document comes as the done
data of a second child, `reporter`, invoked by the state that reads it so its
done event cannot overtake the sends. Read in the templates on 2026-11-04, the Rust, Go
and C++ AOT templates chose a send's reading by whether the WHOLE machine
needed an engine, and took the last rung for one that needed none, while
Kotlin, Python and C11 evaluated the text through an engine such a machine is
not given; and every generated engine handed a `<donedata>`'s XML to its
engine as an expression, which raised error.execution. One classification
decides it now (`filters::inline_content_reading`), read by every send and
donedata template and by the analysis that says whether the machine carries an
engine: a literal is its value finished at build time, XML its text, and only
an expression of the document is evaluated, which for a send is then a
`send-content-expr` cause. A `<donedata>`'s inline text still costs its
machine an engine (`donedata-content`), since the C11 backend keeps done data
in the engine's state, which is where a parent lifts it from. The parent reads each payload
in a phase of its own with its own failure state (`failNumber`, `failText`,
`failObject`, `failDocument`), all inside the state that holds the invoke so
moving between them cancels nothing; it ends in `pass`.

`an_assignment_keeps_the_document_it_is_given` covers W3C §5.4 and §B.2 on
`<assign>` of a value that is not data: the session sends itself an event
whose `<content>` is XML, and the transition that consumes it assigns
`_event.data` to a bare name (`v`) and to a member path (`holder.doc`); two
eventless states then read the DOM through each. Read on 2026-11-06, both C++
engines lost it at the bare name: `AssignmentExecutionHelper` evaluated the
expression to a `ScriptValue` and wrote that back with `setVariable`, and a
`ScriptValue` has no kind for a DOM, so `v` held an empty object, while a
member path and the exact spelling `_event` (W3C test 329) were assigned
inside the engine. The engine now runs every assignment itself
(`IScriptEngine::assign`). The other channels already ran it inside their
engine for every location. Expected: `kept`; `nameLost` and `memberLost` name
the location that lost the document.

`a_send_reaches_only_what_its_target_names` covers W3C §6.2, §6.4 and C.1 on
where a `<send>` goes. A type the platform does not support is one of the
element's own arguments, refused before the payload is read, so a failing
`<content expr>` beside it costs nothing more — one error.execution, not two.
`#_nobody` names no invocation and `#_scxml_stranger` a session this
processor cannot reach: each raises error.communication, delivers nothing and
ends its block. The bare `#_scxml_` is this session's own queue (test 190).
A `<content expr>` sent to `#_kid` arrives there as a value, and the child's
reply to `#_parent` carries its own `<content expr>` back. Measured
2026-09-28, the channels disagreed on every row: the C++ AOT, Go, Python,
Kotlin and C11 dropped the unreachable targets in silence and Rust delivered
them to itself; the C++ AOT and C11 dropped the bare `#_scxml_`; the C++ AOT
and C11 sent the child no payload, and the Interpreter carried `<content>` to
neither end. Expected: `execErrors` 1, `commErrors` 2, `afterRefused`,
`afterNobody` and `afterStranger` 0, `bareArrived` and `pongOk` 1, ending in
`done`.

`a_delayed_send_reaches_what_its_target_names` covers W3C §6.2.4, §6.4 and C.1
on where a DELAYED `<send>` goes: a delay postpones the send, it does not
change where it goes. The target is resolved when the send is performed and
delivered to when it comes due. A delayed `#_internal` joins the internal
queue (`_event.type` is `internal`); a delayed `#_parent` reaches the parent
with its `<content>`; a delayed `#_kid` reaches the child, whose reply comes
back. `#_scxml_stranger` is refused when the send is performed, as the same
send without a delay is. A delayed send to `#_gone`, which reaches its final
state before the send is due, raises error.communication in the sender then.
Before 2026-09-28 no channel routed every delayed send by its target. A
delayed `#_internal` went at once in Rust, Go, Python and Kotlin, and to the
C++ AOT's own external queue. A delayed `#_parent` was queued to the sender
itself in Rust, Go and Python, lost its payload in the C++ AOT, and never
arrived in the Interpreter, which rescheduled it every time it fired. A
delayed `#_kid` went at once in the C++ AOT, Python and Kotlin, and to the
sender's own queue in Rust and Go; Kotlin and Python also sent a delayed
`#_scxml_` at once. C11 refused a delayed `#_internal`, `#_kid` and a
`#_parent` carrying a payload, and the Interpreter dropped the send to the
ended child in silence. Expected: `order` 31, `innerInternal`,
`lateOk`, `lateCount` and `pongOk` 1, `commErrors` 2, `lostArrived` and
`afterStranger` 0, ending in `done`.

`a_target_expression_is_routed_as_its_literal_is` covers W3C §6.2.4 and C.1 on
a `targetexpr`: whatever value it yields is routed as the same value written
in `target` is, sent at once or after a delay. `#_internal` joins the internal
queue (`_event.type` is `internal`), `#_kid` reaches the child and its reply
comes back through the child's own `targetexpr="'#_parent'"`, and the child's
`_event.origin` reaches the child as a session. `#_scxml_nosuch` names a
session this processor cannot reach (error.communication) and `bogus` is no
target at all (error.execution); each ends its block. Every channel reads the
value through one table — C++ `SendHelper::classifyTarget`, and its copy in
each runtime. Before 2026-09-29 none of the six generated channels routed a
dynamic `#_parent`, `#_<invokeid>` or foreign session anywhere but the
sender's own external queue (Python's and Kotlin's immediate `#_parent` and
Python's immediate child aside), Go put an immediate dynamic `#_internal` on
the external queue, no channel raised error.execution for `bogus`, and C11
refused every delayed dynamic target. Expected: `internalNow`,
`internalLater`, `kidNow`, `kidLater`, `sessNow` and `sessLater` 1,
`commErrors` 4 (the stranger and the session nothing invoked, each at once and
delayed), `execErrors` 2, the six `after*` 0, ending in `done`.

`a_session_is_reached_by_its_id_written_or_computed` covers W3C C.1 on a target that names a
session by its id, `#_scxml_<id>` or a published `sce://scxml/<id>`: it
reaches the sender, its parent or a running child, read by one function in
every lane whether it is written in `target` or computed by `targetexpr`
(docs/adr/0214, the amendment of 2026-12-09), and any other session is
error.communication, which ends its block. The parent invokes `kidA` and
`kidB` and keeps each child's origin. It reaches itself by the written bare
`#_scxml_`, by its id computed and by its location computed; `kidA` reaches
the parent by its id and its location, both computed from what the parent
handed it; the parent reaches `kidA` by its origin; `kidA` cannot reach
`kidB`, its sibling. A written `#_scxml_nosuch`, `sce://scxml/nosuch`,
`sce://scxml/%C3%A9t%C3%A9` (a text, and no session's id), `sce://scxml/%FF`
(no text) and the bare `sce://scxml/`, and a computed `'#_scxml_kidA'` (an
invoke id names no session), each raise error.communication. Before
2026-12-09 every generated lane compared a written `#_scxml_<id>` with its
own id and refused any other, so neither the parent nor a child was reached by
it; the C++ machine with no script engine refused even its own id; C read
`#_scxml_<invokeid>` as the invocation; a written location had no branch of
its own; and the Interpreter reached any session the process ran. Expected:
`selfBare`, `selfNamed`, `selfLocated`, `parentNamed`, `parentLocated`,
`childLocated` and `siblingRefused` 1, `siblingReached` 0, `commErrors` 6,
the six `after*` 0, ending in `done`.

`a_delayed_http_send_is_posted_when_due` covers W3C §6.2.4 and C.2: a delay is
a property of the send, not of the processor it names, so a delayed
`<send type="BasicHTTPEventProcessor">` is POSTed when the delay has elapsed —
not at once, not never — and `<cancel>` reaches it while it waits. The host
stands in for the HTTP transport and advances a manual clock, so the
assertions are the requests the transport was handed and when: `now` at once,
`later` at 100ms and not at 99ms, `dropped` (cancelled in the block that sent
it) never, and `dynamic` at 200ms with the target its `targetexpr` yielded and
its `<param>`. Every channel keeps the request in the queue every delayed send
waits in, as a host-served send does — its entry carries the BasicHTTP type,
and the deadline performs the POST through the channel's own HTTP path
(`performHttpSend`, and on C11 `_perform_basic_http`). Before 2026-09-30 the
C++ AOT, Rust, Go and Python channels POSTed a delayed send at once (and
`<cancel>` never reached it), Kotlin held it in a list of its own that the
asynchronous mode did not drain, and C11 raised error.execution for it.
The transport is a recording callback on the C++ AOT, Rust, Go, Kotlin and
Python channels. C11's client makes the POST itself, so its runner is its own
listener on 127.0.0.1:18081 (the port the fixture's targets name) and checks
the request as it arrived on the wire: the path, and the body
`_scxmleventname=<event>&<pairs>`. C11 now hands every BasicHTTP request —
undelayed or due — to that one `_perform_basic_http`, which builds the body
and makes the POST. The Interpreter delays every send in
`EventDispatcherImpl` before it resolves the target, so it needs no change and
has no driver here.

`invoke_expression_failure_is_reported` covers W3C §6.4.3: an `<invoke>` that
names its target through an expression must evaluate that expression when the
element fires, and raise `error.execution` when it cannot. The axis is the
FAILURE, not the value, and that is forced rather than chosen: the evaluated
string does not select the child on five of the six AOT channels, which spawn
an immediate-`<final>` stub fixed at build time (SCE_ACCEPTED_SUBSET.md
§2.13). A fixture resting on the value would answer `done.invoke` on those
channels whatever the expression said — green everywhere, measuring nothing.

`target` is declared and holds null so the expression fails at run time. An
undeclared bare identifier would be refused at build time (§3.6) and never
reach the clause, which is the nearest wrong way to write this document.

It is the first integration stem whose children include a hybrid `<invoke>`'s
stub: the one child kind the integration macro could not generate, because the
synth-invoke naming it knew does not cover `<stem>_hybrid<N>`. The W3C macro had
reached those children for as long as test216 has been registered; the
integration macro learned it here, and now learns every child the same way — it
asks the generator (`sce-codegen --plan generate`, run when the tree is
configured), which names the stub, the synthesized children and the candidates a
document declares alike, so a registration lists none of them. What the stub's
own generation writes is asked in the same answer (`--plan-children`): the
generator plans the stub from the text the parent's generation would write,
since no stub is on disk when the tree is configured, and the macro declares
that generation from the answer (`sce_codegen_plan(<P> FROM <plan> CHILD
<name>)`) rather than spelling the stub's machine by hand.

Measured 2026-09-20, before the fixture existed: four AOT backends evaluated
and raised, Kotlin evaluated and raised through its own loader, and Python did
not evaluate at all — so a document whose expression could not be computed
started its child there as though nothing were wrong. Nothing in the tree
could see it, because every other invoke fixture uses an expression that
evaluates.

`xml_data_is_a_dom_tree` covers W3C §B.2: a `<data>` element's XML content is
"the corresponding DOM structure" the appendix obliges the Processor to create,
and a document walks it with DOM Level 1 Core's vocabulary. Every backend
carried three methods instead — `getElementsByTagName`, `getAttribute` and a
non-standard `getTagName`, which are the two names the W3C IRP suite reads plus
one — so `doc.tagName`, `doc.firstChild` and `doc.childNodes.length` answered
nil on all seven channels with 204/204 W3C fixtures green.

What this fixture owns that the per-binding tests do not is the SEAM. Each
binding is measured directly against `tests/ecmascript/dom_read_surface.json`,
which every channel's unit test reads; a binding being right does not say a
document reaches it, because the path from document to binding is the generated
`<data>` initializer plus the guards the frontend lowered. For the C11 channel
the fixture is the ONLY witness there can be: `sce_lua_dom_push_object` and its
metatable have no caller but generated code.

It found one immediately. The C11 Lua binding's element metatable still pointed
`__index` at itself while the document metatable had been moved to the property
dispatcher, so a document handle answered every member and a node reached by
`documentElement` answered none — invisible to the unit tests, which measure the
tree layer, and to the W3C suite, whose two methods live on the metatable
either way.

Every transition in it is eventless, so the verdict is reached in the first
macrostep. That is deliberate: an event would pull in the `_event.data` payload
path that `event_data_arrives_as_sent` owns, and a failure there would surface
here as a DOM failure.

`late_tick_honours_cancel` covers W3C SCXML 6.2 + 6.3: `<cancel>` drops a
delayed `<send>` that has not been dispatched, and "not dispatched yet" is a
fact about the engine's delivery order rather than about the host's clock.
Every pull-driven backend keeps its scheduled sends in a queue ordered by fire
time and drains that queue inside `tick` (Python: `advance_time`); draining it
to exhaustion before running a macrostep puts everything past due on the
external queue together, and the `<cancel>` the first entry's transitions
execute then finds nothing left to drop. The fixture is the settle-timer shape
a supervising host actually writes — arm a long timer, cancel it when the short
signal arrives first — and every driver deliberately waits past BOTH fire times
before its first tick, because a host that wakes between them passes under
either dispatch order. That is why no existing suite saw it: measured
2026-08-19 the document reached `cancelLost` on Rust, Go, Python and C11 alike,
the Python one on a virtual clock where the host's step size alone decided it.

It owns only the dispatch order. `donedata_late_completion` owns delayed
completion detection, and this document reads no data model, hosts no
`<invoke>` and has no `<parallel>`, so a regression in any of those cannot
surface here. The verdict `finish` is itself scheduler-driven, so a channel
whose tick loop stopped working entirely fails rather than passing by never
leaving `waiting`. The Interpreter channel is asserted alongside the six
pull-driven ones for a different reason than usual: `EventSchedulerImpl` owns a
thread and fires each entry at its own deadline, so it cannot coalesce them —
it pins the verdict the document is supposed to reach, and a pull-driven
backend that disagrees is diverging from an engine in the same repository
rather than from a rule written only in a test.

`discarded_event_is_observable` covers W3C SCXML 3.1.2: "If no transition
matches in any state, the event is discarded." Discarding is the clause;
being unable to say that it happened is what the fixture is about. Three
outcomes leave the configuration byte-identical — a self transition (`poke`), a
targetless internal transition (`nudge`, which exits and enters nothing at all)
and a discard (`settle`, declared in `busy` and therefore nameable by the host
but unmatched in `idle`) — so a host that feeds a machine external events, which
is every host that supervises one, cannot tell them apart through any accessor
that existed before. Each driver asserts that indistinguishability directly, so
the fixture fails if it ever stops measuring what it claims.

The Interpreter channel is not a mirror here, it is the reason the axis exists:
`StateMachine::processEvent` has always returned a `TransitionResult` whose
`success` is false for the third case, and `getStatistics().failedTransitions`
has always counted them, while the six generated engines computed the same fact
at the same point of Appendix D's `mainEventLoop` and dropped it — so a document
that grew up on the Interpreter and shipped as AOT lost a signal its host was
reading. `nudge` is in the document because the generated engines' own
"did anything happen" bool means "the configuration changed": a count keyed off
it would report a handled event as discarded. Kotlin is asserted through its
sync entry point, and the coroutine mode's channel path records the same fact,
because that engine has two external-event entry points for one queue.

It owns only what the host learns about an event it injected: no delayed
`<send>`, no `<invoke>`, no `<parallel>`. `late_tick_honours_cancel` owns
scheduler dispatch order.

`undecodable_payload_is_reported` covers W3C SCXML B.2.8.1, which gives an
event payload three readings — XML document to DOM, structured data to the
corresponding value, "otherwise" a space-normalized string — and is the sibling
of the two entries around it in shape: the clause is satisfied, and being unable
to say what happened is what the fixture is about. A host serializes
`{"done":true}`, something truncates it to `{"done":`, and the content correctly
becomes a string. The document evaluates `_event.data.done`, finds nothing, and
takes the transition it would have taken had the host sent `{"ready":true}` —
valid JSON in which `done` is genuinely absent. Those two deliveries leave the
same state, the same configuration and the same datamodel counters, so each
driver asserts that indistinguishability directly and the fixture fails if it
ever stops measuring what it claims.

The four deliveries walk the readings the clause names. `note` with prose is the
third reading working — W3C test 562 sends exactly that shape and requires it to
arrive as a string — and must NOT be counted, because a diagnostic that fires
when nothing is wrong is one nobody reads. `answer` with `{"done":` and `note`
with `[1,2` are the same rung reached by content that asked for the second one,
under two event names so that a channel reporting "the last event" rather than
"the last event that lost a payload" cannot pass by accident. `answer` with the
intact object reaches `accepted`, which is how the drivers know the structured
read genuinely worked instead of merely not being counted, and the count must
not move for it.

Unlike the entry above, the Interpreter channel is not the reason this axis
exists — it was as silent as the six generated engines. What it does have is the
`TransitionResult` those engines lacked, and this fixture is where that report
is shown to be about the TRANSITION rather than the payload: every delivery here
matches a transition and returns success. Rung 1 (XML to DOM) is deliberately
absent because `xml_data_is_a_dom_tree` owns it and the ladder returns from it
before reaching the rule this fixture measures. It owns only what the host
learns about a payload the datamodel could not read.

`unseen_event_is_reported` covers W3C SCXML 3.13 and Appendix D's main event
loop, and completes the trio the two entries around it began. A host that sent
an event and saw nothing move has exactly three explanations, and until this
fixture it could distinguish only one of them: the event was dequeued and
nothing matched (`discarded_event_is_observable`'s axis, already counted); it
was dequeued, a transition matched, and that transition's guard said no
(nothing counted, correctly — a guard that refuses is the document working);
or it was never dequeued at all, because the machine had already reached a
top-level final state and the loop had ended. The third is this one, and it
was silent.

The document is deliberately thin — one targetless transition to prove a
delivery ran, one transition to a final state, and no guard anywhere — because
the axis is about the ENGINE's door rather than anything a document does. A
guard here would put the second explanation back inside a fixture whose whole
purpose is separating it from the third. Each driver asserts the
indistinguishability directly: every accessor a host had reads identically
before and after the refused delivery, and only the new count differs.

The Interpreter channel is not a mirror here either, but for the opposite
reason to `discarded_event_is_observable`'s: it already answers, through
`processEvent`'s `TransitionResult::success` and an `errorMessage` naming the
reason. Its driver pins both halves, because `success == false` is also what a
DISCARD returns — the boolean alone does not separate the two, which is exactly
why the count exists on all seven. C11 has a second reason to carry it: its
queues are fixed-size arrays, so a host that keeps feeding a halted machine
would otherwise silently overrun one.

Measured 2026-08-22, and the reason this earned a fixture rather than a
footnote: a consumer reported a guarded transition that "never fires" and spent
four rewrites of the guard on it, ending with a trivially true arithmetic one.
The same document driven here fired it on the first attempt, at that consumer's
own pinned revision. The guard was never the difference, and no accessor in any
of the seven engines could say what was.

`unhandled_error_is_observable` covers W3C SCXML 3.12.2: the processor MUST
signal its own failures by raising `error.*` events into the **internal** queue,
and the same paragraph says they "are ignored if no transition is found that
matches them". Being ignored is the clause; being unable to say it happened is
what this fixture is about. It is the sibling of the entry above and exists
because that one drew its boundary at the external queue, on the stated ground
that an unmatched internal event is the document's own business with both ends
inside the document. That reasoning is exactly right for an author's `<raise>`
and exactly wrong for an error event, whose sender is the **engine**: the host
never wrote the document, cannot see the failure anywhere in the configuration,
and is the only party positioned to act on it.

Four outcomes leave the configuration on the same state — `poke` (handled, no
error), `whisper` (the author's own `<raise event="unheard"/>`, unmatched and
deliberately **not** counted), `boom` in `idle` (error, unmatched, counted) and
`boom` in `guarded` (the same failure, answered by the document, not counted).
`boom` is one event name routed to two outcomes by state, so a count cannot be
keyed off the event or the action, only off what the configuration did with the
error. The failure itself is `<assign location="">` — W3C 5.3's invalid location,
which every backend rejects at generation time rather than through its script
engine, so the error is raised identically in all seven channels.

C11 answers the membership question differently on purpose: it has no
event-name table to consult at run time, so its generated code compares against
the `error.*` enum members the document declares, while the other five ask the
same question of a name they already carry. The Interpreter channel asserts the
parity claim from the other side — its raise sites pass the failure text and
run whether or not the document declares a handler.

It owns only what a host learns about an error its machine raised and dropped:
no delayed `<send>`, no `<invoke>`, no `<parallel>`.

`error_cascade_is_bounded` covers the other side of the same clause. W3C SCXML
3.12.2 bounds what happens to an error event nothing matches; it says nothing
about one that **is** matched, by a handler that fails the same way every time.
The failure raises `error.execution`, the same transition answers it, the
handler fails again, and the drain never empties. Measured 2026-08-19, that is
not a hang: the Python engine turned 37,000 links a second on a two-line
document while its configuration never moved and the machine reported itself
running, and the C++ Interpreter did not return from `processEvent` at all
(its executable content dispatches into the raiser again, so each link was a
stack frame). An unattended supervisor reads a healthy idle machine and a
pinned core.

Four outcomes again, and the third is the one that makes the count mean
something — `poke` (handled, no error), `boom` (one error, unmatched: the
sibling entry's own case, and the cascade count must **not** move for it),
`settle` (a chain that ends by itself after three links, when its
`repairs < 3` guard stops matching) and `spin` (a chain that cannot end). A
ceiling that could not tell `settle` from `spin` would report every document
that fails often as one that cannot stop failing, so the chain is measured
handler-to-handler rather than failure-to-failure: any other internal event
resets it, and a second entry into `runaway` buys a full chain again.

Both error states answer `poke` with a **targetless** transition on purpose —
a self transition would re-run `<onentry>`, start a fresh chain, and leave the
driver measuring its own probe instead of the engine.

It owns only the error a handler answers with the same failure forever: no
delayed `<send>`, no `<invoke>`, no `<parallel>`.

`eventless_macrostep_is_bounded` asks the same question of a chain built from
transitions that need no event at all. W3C SCXML 3.13 defines a macrostep as a
chain of microsteps ending in a configuration where nothing is enabled by NULL,
and Appendix D's Principles and Constraints then say that end need not exist:
*"A microstep always terminates. A macrostep may not. ... This is currently
allowed."* A document with a cyclic eventless transition is therefore
conformant, and an engine that runs it to the letter never returns — so a
ceiling is the engine declining a document the specification permits, which is
why the decline is published rather than logged.

Measured 2026-08-20, the seven engines answered it three ways: the Python
engine had no ceiling and did not return from `initialize()`; the C++ AOT
engine called `stop()`, so the same document came back dead there and merely
paused elsewhere; the other five stopped the chain and said nothing a program
could read. `truncated_macrosteps` and `last_truncated_macrostep_state` are the
seven-channel surface that separates a machine resting in a stable
configuration from one this engine stopped walking.

Four outcomes, and the second is what makes the count mean something — `poke`
(one ordinary transition), `bounded` (a chain that stops by itself after
exactly the ceiling's length, which is where an off-by-one lands: two engines
reported it as a runaway), `spin` (a chain that cannot stop) and `reset` (the
way back out, so a driver can run the chain twice). `reset` is a
state-changing transition on purpose: the two C++ engines complete a macrostep
only after a transition that moves the machine, so a targetless one would leave
the eventless chain unvisited on those two channels alone.

It owns only the macrostep that cannot end: no `<send>`, no `<invoke>`, no
`<parallel>`, and no failing expression.

`internal_chain_is_bounded` owns the other branch of that same inner loop. W3C
SCXML 3.13 ends a macrostep where nothing is enabled by NULL **and the internal
queue is empty**, so a `<raise>` answered by a transition that raises again
never reaches either condition — it is the same allowance Appendix D grants the
eventless cycle, reached by different code in every engine here. Measured
2026-08-20, six of the seven did not return from it at all (the eventless
ceiling budgeted the branch that was not running) and the Kotlin engine stopped
at a hundred internal iterations and said nothing.

Five outcomes: `poke` (the control), `bounded` (a chain exactly the ceiling's
length that ends on its own — the count must stay zero), `spin` (a chain that
cannot end), `resume` (a chain half again as long as the ceiling, which the
first macrostep refuses and the second finishes — the only outcome that can
tell a refusal that *left* the queue from one that swallowed it) and
`alternate` (one `<raise>` and one eventless transition, turn and turn about).

`alternate` is why the budget is one number. Neither branch reaches the ceiling
on its own there, so an engine that budgets them separately runs the document
forever with both counters half spent — which is what the Kotlin engine
shipped. `alts == 500`, half of the shared thousand, is the arithmetic that
holds it.

Every chain in this fixture is built from targetless transitions inside one
state, and each outcome has its own machine. That is not economy: the state a
truncation names has to be one all seven channels can agree on, and the C11
profile keeps its configuration in a bitmap with no current-state scalar to
report, so it names the source of the transition the drain last took. On a
chain that never leaves one state those readings are the same state.

**The ceiling moved from a hundred to a thousand when this fixture landed**, in
both bounded-chain fixtures and all seven engines. The general ceiling is a
backstop and it was sitting on top of a sharper one: `error_cascade_is_bounded`
allows a hundred links and a handler that logs before it fails costs two
microsteps a link, so an equal number here cut that document at fifty links and
its `error_cascade_events` never moved. A general ceiling has to be loose
enough for the specific ones to stay reachable.

It owns only the macrostep an internal chain cannot end: no `<send>`, no
`<invoke>`, no `<parallel>`, and no failing expression.

`targetless_transition_completes_macrostep` owns the other half of that
sentence — whether the chain is entered at all. W3C SCXML Appendix D's main
event loop returns to `selectEventlessTransitions()` after every microstep and
drains the internal queue in the same inner loop, without asking whether the
microstep moved the machine; W3C SCXML 3.13 defines a transition with no
`target` as one that exits and enters nothing and runs its content in place, so
that content can enable an eventless transition or raise an internal event and
both belong to the same macrostep.

Measured 2026-08-20, three of the seven engines ended the macrostep there, in
three different shapes: the C++ Interpreter never entered the chain, the C++ AOT
engine never entered it and also stranded the raise, and the Kotlin engine
entered the chain but stopped at its first targetless link — which its code
generator had dropped from `processNullEvent` while still emitting the
transition's actions.

Three outcomes, and the first is what makes the other two mean anything —
`quiet` (a targetless transition that enables nothing: the control that
separates a stopped macrostep from a lost event), `arm` (a targetless
transition that enables an eventless chain whose LAST link is targetless too,
so `chained == 1, polished == 0` names the engine that walks a chain only while
the machine keeps moving) and `ping` (a targetless transition whose `<raise>`
must be answered before the host gets control back).

It owns only whether a targetless transition ends the macrostep: no `<send>`,
no `<invoke>`, no `<parallel>`, no delay, and nothing that can fail.

`typed_reader_names` covers W3C SCXML 5.3 at the point a declared variable
becomes a host-language identifier: the typed reader each backend emits for it.
`<data id>` is an XML name and the data model is ECMAScript's, so an author may
write an id that is legal there and not as a method name somewhere — `box` in
Rust, `object` in Kotlin, `pass` in Python, `auto` or `screen-rules` in C++ —
or one that lands on a member the generated type already carries (`new` on a
Rust policy, `start` on a Kotlin machine, `t` beside C11's `<machine>_t`), or
two ids that one backend's case convention folds together (`a_b`, `a-b`). Each
of those generated code that did not compile, and Python's silently replaced
one method with another.

The names are decided once, in `sce-build/src/reader_names.rs`: an idiomatic
escape where the language has one (`r#box`, `` `object` ``, `pass_`), and
otherwise no reader in **any** backend, published in the manifest's
`unreadable_variables` with its reason — a reader's existence does not depend
on the backend. Each driver reads the four escaped readers and `a_b`, before and
after a `bump` that adds 10 to the four an expression can name, so a reader that
read a neighbour or the document's literal fails; `screen-rules` stays 4
because no ECMAScript expression can name it. That the drivers compile is the
proof no refused name was emitted. Measuring C11 found a second defect behind
the first: C11 initialised every variable with the chunk `<id> = (<expr>)`,
which Lua reads as a subtraction for `screen-rules`, so the variable was never
created; its data-model initialisation now evaluates the value and stores it
with `lua_setglobal`, keyed by the name as the other Lua backends do. The C++
initialiser likewise named a local after the id (`initExpr_<id>`) and now uses
one block per declaration.

`sce-build/tests/reader_names.rs` holds the other half: it renders documents
in every backend and requires every member the output defines to be one
`reader_names` reserves, so a member a template grows cannot become a reader's
name unnoticed.

The full uniformity roadmap (per-backend layout migration, AOT/Interpreter
two-channel parity, SSoT canonical fixture path) lives in
`claudedocs/rfc-donedata-5-backend-layout.md`. This document records the
**current state** at HEAD; rows update as each phase of that RFC lands.

## Why this layer exists

W3C SCXML §5.5 (`<donedata>`) and §6.3.1 (`done.invoke.<id>` event
emission) interact when an inline child machine reaches a top-level
`<final>` carrying `<donedata>` and the parent reads `_event.data` on
the `done.invoke.<id>` event. No public W3C IRP fixture exercises this
combination directly — the IRP `<donedata>` tests cover machine-level
done emission, not the child-invoke-to-parent round trip. A repository
grep `for f in resources/*/test*.txml; do donedata && invoke; done`
confirms zero W3C IRP fixtures combine both.

The mesh suite covers the same contract for the AOT wire-18 path via
`test_mesh_session_f_donedata`. The integration layer documented here
covers the parallel *local-invoke* path.

## Two architectural axes

The 6 backends differ along two orthogonal axes that the previous
revision of this document conflated under a single "Interpreter
first-class vs AOT-only" framing.

### Axis 1 — Committed generated tree vs build-time generation

| Backend | Committed generated tree? | Source |
|---|---|---|
| Rust | no — W3C `src/generated/` and integration `src/integration/` are written into `OUT_DIR` by the crate's `build.rs`, and the machines of `datamodel="sce-static"` by that of `backends/rust/scenarios` | declared trees (ADR 0097) `rust-w3c`, `rust-integration` and `rust-static-datamodel`, each materialized by the build script of one crate |
| Kotlin | no — W3C `backends/kotlin/w3c/…/com/sce/generated/` (a module of its own) and integration `backends/kotlin/tests/…/com/sce/integration/` (with the static datamodel's algorithms and the test profile's machines under that module's own `com/sce/generated/`) are written into each module's sources by its build and ignored by git | declared trees (ADR 0097) `kotlin-w3c`, `kotlin-integration` and `kotlin-static-datamodel`, materialized by `gradle/sce-generated-trees.gradle.kts` |
| Go | no — W3C `backends/go/tests/generated/` is `.gitignore`d (CI regen); the integration machines under `backends/go/tests/integration/` are written by `go generate ./integration` and ignored by git, beside the tests written by hand | W3C: CI regen; integration: declared trees (ADR 0097) `go-integration` and `go-static-datamodel`, materialized by `backends/go/tests/integration/generate.sh` |
| C++ | no — `${CMAKE_CURRENT_BINARY_DIR}/w3c_static_generated/` | CMake build-time |
| Python | no — `backends/python/tests/generated/` is `.gitignore`d | CI regen via `sce-codegen generate-w3c -l python` |
| C11 | no — `${CMAKE_CURRENT_BINARY_DIR}/backends/c/tests/generated/` | CMake build-time |

Committed-tree backends are §6.2.6 drift-gated (per-context source-hash
invariant via `b9_drift_detection::verify_passes_on_real_committed_*`, and
their content by `scripts/gate regen-reproduces`);
build-time backends rely on CMake to regenerate on every build, so the
build process itself is the §6.2.6 freshness invariant.

That invariant holds only while every codegen step declares the
templates as an input. CMake learns the SCXML dependency from `DEPENDS`
and the ~120 template dependencies only from a `DEPFILE` written by
`sce-codegen --write-deps`. Steps missing it were measured to reuse
stale artefacts after a template edit — 0 of 21 C++ integration outputs
regenerated, 74 of 270 C11 — while the build reported success. All ten
steps now carry it, and `sce-repository-tests/tests/codegen_depfile_coverage.rs`
holds them there; each site was individually mutated to confirm the gate
catches its removal.

### Axis 2 — Engine path (Interpreter vs AOT)

| Backend | Interpreter channel | AOT channel |
|---|---|---|
| Rust | n/a (AOT-only backend) | committed integration tree |
| Kotlin | n/a (AOT-only backend) | committed integration tree |
| Go | n/a (AOT-only backend) | committed integration tree |
| C++ | `tests/integration/DonedataLocalInvokeTest.cpp` (gtest against `runtime/StateMachine.h`) | `tests/integration/DonedataLocalInvokeAotTest.cpp` against build-time `${CMAKE_CURRENT_BINARY_DIR}/integration_static_generated/donedata_local_invoke_sm.h` (CMake `sce_generate_static_integration_test`) |
| Python | `backends/python/bindings/tests/test_donedata_local_invoke.py` (pybind11 wrapping `ReadySCXMLEngine` over C++ Interpreter, commit `0589bb35`) | `backends/python/tests/integration/donedata_local_invoke/test_donedata_local_invoke_aot.py` against gitignored `*_sm.py` (regen via `scripts/materialize.sh python-integration`) |
| C11 | n/a (AOT-only backend) | `backends/c/tests/integration/test_donedata_local_invoke.c` against build-time `${CMAKE_CURRENT_BINARY_DIR}/backends/c/tests/integration_generated/donedata_local_invoke_sm.{h,c}` (CMake `sce_generate_static_integration_c_test`) |

C++ and Python are the only backends with both engine paths in
production: Interpreter (embedded usage — consumer loads SCXML at
runtime) and AOT (codegen-compiled consumers). The layout RFC adds the
AOT channel without removing the Interpreter channel — both are
production code paths whose execution traces differ, so both are
verified independently.

The other 4 backends (Rust / Kotlin / Go / C11) are AOT-only — they
have no Interpreter and the AOT channel is the canonical contract test.

## Per-backend coverage at HEAD

| Backend | Coverage form | Location | Drift-verify CI gate |
|---|---|---|---|
| Rust | AOT build-time tree (ADR 0097) | `rust-integration` tree, `src/integration/donedata_local_invoke/` under the crate's `OUT_DIR/sce-trees` | yes (verified on its materialization) |
| Kotlin | AOT build-time tree (ADR 0097) | `kotlin-integration` tree, `backends/kotlin/tests/src/main/kotlin/com/sce/integration/donedata_local_invoke/`, written by the module's build and ignored by git | yes (verified on its materialization) |
| Go | AOT build-time tree (ADR 0097) | `go-integration` tree, `backends/go/tests/integration/donedata_local_invoke/`, written by `go generate ./integration` and ignored by git | yes (verified on its materialization) |
| C++ | Interpreter gtest + AOT build-time | Interpreter: `tests/integration/DonedataLocalInvokeTest.cpp`; AOT: `tests/integration/DonedataLocalInvokeAotTest.cpp` against `${CMAKE_CURRENT_BINARY_DIR}/integration_static_generated/` | n/a (build-time generation, freshness invariant = CMake build) |
| Python | Interpreter via pybind11 + Python AOT | pybind11: `backends/python/bindings/tests/test_donedata_local_invoke.py`; AOT: `backends/python/tests/integration/donedata_local_invoke/test_donedata_local_invoke_aot.py` against gitignored `*_sm.py` | n/a (`*_sm.py` gitignored, regenerated by CI before pytest; mirrors W3C IRP Python pattern) |
| C11 | codegen donedata literal-shape + AOT integration fixture | Literal-shape: `tools/codegen/templates/c/state_machine.c.jinja2` (`6eec3a95`), verified by W3C IRP donedata tests 294/527/528/529/176/179/186/578/298. Cross-SM `done.invoke.<id>._event.data` lift: `tools/codegen/templates/c/invoke_methods.jinja2` (Phase E) + `tools/codegen/templates/c/scriptengine.jinja2` (`_sce_donedata_to_lua_literal`). Integration fixture: `backends/c/tests/integration/test_donedata_local_invoke.c` against build-time `${CMAKE_CURRENT_BINARY_DIR}/backends/c/tests/integration_generated/` | n/a (build-time generation, freshness invariant = CMake build) |

No AOT-generated tree is committed: the Rust crate's build script writes
`rust-integration` into `OUT_DIR` on every build that a fixture or template
change reaches, the Kotlin tests module's build writes `kotlin-integration`
into its own sources, which git ignores, before it compiles them, and
`backends/go/tests/integration/generate.sh` (`go generate ./integration`)
writes `go-integration` beside the Go tests, which the w3c-go gate runs before
`go test`. `.github/workflows/drift-verify.yml` verifies each on its
materialization.

### C11 coverage detail

The c11 codegen template writes a `<donedata>` where the machine holds
it: its engine's `_sce_donedata` when it carries a script engine, its
own `done_data` buffer otherwise (inline `<content>` the build finished,
under any data model, and a `sce-static` machine's lowered pairs). A
parent asks every child it invoked through the child's
`_done_data_wire`, which answers from wherever the child holds it, so a
`null` or `sce-static` child's done data reaches `done.invoke` as an
engine child's does (2026-11-06; until then a `null` or `sce-static`
child's done data never reached its parent). W3C IRP donedata tests _294/527/528/529/176/179/186/578/298_ are
generated under the c11 backend at CMake build time and verify the
done-data contract end-to-end (`backends/c/tests/CMakeLists.txt`).

Phase E (LANDED) closed the `<donedata> + <invoke> +
done.invoke.<id>._event.data` *combination* contract that the W3C IRP
itself does not test (Phase 0 grep confirmed zero W3C IRP fixtures
combine all three). The fix added cross-SM payload carry at every
`done.invoke` raise site in `tools/codegen/templates/c/invoke_methods.jinja2`
(execute_pending_invokes scxml/hybrid + drive_active_children
scxml/hybrid, gated on `invoke_info.child_needs_script_engine`) plus a
generic Lua-source serializer (`_sce_donedata_to_lua_literal` in
`scriptengine.jinja2`'s `lua_init_engine`) that converts the child's
`_pending_donedata` lua global into a Lua-source expression. The
parent's existing `process_event_queues` external dequeue path
(`state_machine.c.jinja2:3493-3498`) rebinds `_event.data = (<literal>)`
on its own `sm->L` so the parent's `done.invoke.<id>` transition cond
(`_event.data.result === 42`, `_event.data === 'hello_content'`)
evaluates against the typed donedata value. Mirrors cpp's
`donedataAtFinal()` carried through `EventMetadataHelper::createDoneInvokeEvent`
— cpp ships JSON because `EventWithMetadata` is engine-agnostic; C11
ships Lua source per its P1 lock-in (Lua 5.4 only) which is the
round-trip-free equivalent producing a typed value rather than forcing
a re-parse.

The C11 integration fixture
(`backends/c/tests/integration/test_donedata_local_invoke.c`) drives both the
`<param name="result" expr="42"/>` (table-shaped donedata) and
`<content expr="'hello_content'"/>` (scalar-shaped donedata) cond
branches through the parent's `done.invoke.{inv_param,inv_content}`
transitions, asserting the run reaches the `pass` final state — a
regression on either the lift macro or the parent's external-dequeue
override trips the test immediately.

### Python coverage detail

The Python channel is `pybind11 → ReadySCXMLEngine → C++ Interpreter`.
Commit `0589bb35` 2026-04-24 added
`backends/python/bindings/tests/test_donedata_local_invoke.py` (109 LOC) and the
fixture (85 LOC) without any template or runtime change — the pybind11
binding wraps the C++ Interpreter's `pendingDonedataAtFinal_` +
`SCXMLInvokeHandler` completion path, so the donedata stash/lift
contract is inherited automatically. The script verifies both `<param>`
(=== 42) and `<content>` (=== `'hello_content'`) branches and was
authored with load-bearing bites (param 42→99 reaches fail; content
`'hello_content'`→`'goodbye_content'` reaches fail; both restored reach
pass), so a future regression in either the C++ Interpreter or the
pybind11 wrapper trips this script.

The Python AOT channel (Phase D of the layout RFC) is separate from
this pybind11 path and verifies the codegen-emitted Python state-table
code independently.

`invoke_param_seeds_declared_child_data` covers §scxml-6.4.3's two
sentences about what an `<invoke>` `<param>` puts in the invoked session's
data model: a name matching a top-level `<data>` id takes the param's
VALUE (and that `<data>`'s own expression is ignored), and a name matching
nothing is not added at all. The distinction the fixture exists for is
which session evaluates. The W3C IRP param and namelist surface — 226,
240, 241, 243, 244, 245, 276 — passes literals only, and a literal
evaluates the same in either data model, so a processor that hands the
child the author's expression TEXT is green across all seven of them. The
phases make the answers differ: one where the child declares a variable of
the same name with a different value, so a child-side evaluation reports a
shadow with no error raised anywhere; one where the expression names a
variable only the parent has, so the same defect surfaces as an absence;
one where a param names nothing in the child, whose `typeof` the child
reports so a leak is named rather than inferred; and one carrying a STRING
through `namelist`, where forwarding the rendered value as an expression
turns it into an identifier lookup.

It is the one axis on this list where a reference implementation was
already in the tree on the other side of the same language:
`InvokeExecutor` evaluates each param in the invoking session and passes
the resulting value, so the divergence was C++ Interpreter against C++
AOT. C11 was the other channel that had it right, and its template says
why in a comment predating the fixture.

Each child answers with an event of its own — `seed.ok`,
`seed.shadowed`, `seed.missing`, `seed.leaked` — rather than through
`<donedata>`, for the same reason `autoforward_event_fields` does. The
first draft used `<donedata>` and the C11 channel went red on a
`<donedata>` ordering question instead of on param seeding: a child whose
initial configuration is already its top-level `<final>` evaluates that
`<donedata>` inside the entry walk, and on that backend the walk runs
before the parent applies the params. Two axes in one verdict, exactly
what the rule above forbids. Deciding it in the child also puts the
comparison where the seeded value lives, and a bare event name carries
the answer with no payload path in between. The C11 ordering question was
recorded as its own debt, and docs/adr/0098 closed it: the child's start
now takes the params before it declares its datamodel, so the entry walk
reads them.

`host_event_reaches_the_child` covers the half of §scxml-D-mainEventLoop's
preliminary step that the four `autoforward_*` fixtures cannot reach. Those
four pin *which* events are forwarded, which are not, which fields survive
and *where in the loop* the forward sits — and all four let the machine
forward events it queued for itself, so every one of them drives the engine
through its external drain. Appendix D binds the step to the external event
the machine is about to select transitions for, not to the queue it arrived
on, so an engine with a second way in owes the step there too. This fixture
hands the machine an event from outside, through whatever entry point the
channel offers a host, and asks whether the `autoforward` child sees it.

Measured 2026-08-21: the C++ AOT engine had the step written inline in its
queue drain, so `processEvent()` skipped it — the identical machine
forwarded a `hostPing` raised onto the queue and dropped one handed to
`processEvent()`. Only the door differed. The remedy is the shared
`applyExternalEventPreamble`, which both doors now call; the same seam had
already lost `populatePolicyFromMetadata` once, for the same reason.

The other six channels answer this by construction — Rust `process_event`,
Go `ProcessEvent`, Python `send_event` and Kotlin `send` all raise onto the
external queue and let the drain take it, and C11 offers only
`_raise_external`. Their drivers are here to keep that true rather than to
report a divergence: an entry point added later that hands the event
straight to the transition selector goes red in the channel that adds it.

The verdict is decided by a race the child cannot lose either way, so
neither outcome depends on a timeout: the child answers `sawHostPing` if
the forwarded event reaches it and `sawMarkerOnly` if all it ever sees is
the `marker` the parent's own transition body sent. Both are top-level
`<final>` states of the child, following `autoforward_internal_queue`.

`single_region_deep_history`, `history_below_domain` and
`history_chain_below_domain` cover Appendix D as docs/adr/0191 amends it: a
state is entered only where it is not active. The recommendation's
computeEntrySet computes a transition's domain again after exitStates has
recorded a history, and enters what a history stands for with every ancestor
up to the history's parent; on these three charts the first leaves a parallel
state of one region out below its active region, and the second enters
ancestors that are active and were not exited, and fills an active parallel
state's region again beside the state active in it. The amended computeEntrySet
enters the ancestors of the targets that are not active, up to the scxml
element, and what a history stands for with its ancestors that are not active.
Each state's `<onentry>` counts its entries, and `check` lands each clause in
a `<final>` of its own, so the Kotlin and Swift channels, which see one current
leaf, are held to the counts; the other channels also hold the configuration
after the events to the one the amendment gives, each state once (`p`, `a`,
`a1`; `P`, `Q`, `R1`, `A`, `A1`, `R2`, `B2`; `Z`, `P`, `A`, `A1`, `R`,
`B2`). Every lane passed the W3C suite with the defect: no document of the
suite has either shape. The same charts are modelled in `docs/formal/documents`,
where taking either line of the amendment out is refused by TLC.

`onexit_runs_before_the_state_leaves` covers the per-state order inside
§scxml-D-exitStates: for each state in exitOrder the processor runs its
`<onexit>`, then cancels its invocations, then deletes it from the
configuration. So `In(s)` inside s's own `<onexit>` is true, the parent is
still active inside the child's, and the child is already gone inside the
parent's. The configuration after the microstep is identical whatever order
an engine used, which is why no existing fixture saw a difference: the two
handlers record what `In()` answered while they ran, and the document turns
those records into the `<final>` it reaches, one per clause.

Measured 2026-09-26 by reading the seven exits: the C++ Interpreter, Python
and C11 had the order; C++ AOT, Rust, Go and Kotlin removed the state from
the configuration first, cancelled its invocations next and ran the
`<onexit>` last. Kotlin split the defect across its runtime (`exitState`
removed before calling `onExit`) and its template (`onExit` cancelled before
the handler). C11 had one residue In() cannot see — a host-served invocation
was cancelled ahead of the handler — and that moved with the rest.

The axis is configuration removal only. Invocation cancellation moved to
after the handler in every channel too, but its order relative to the
handler needs a live invocation to observe and is not what this document
measures.

`the_run_ends_by_exiting_every_state` covers §scxml-D-exitInterpreter: a
run ends by exiting every state it is still in, innermost first, each the
way exitStates exits one, and the configuration ends empty. The procedure is
reached two ways and the drivers take both — the run enters a top-level
`<final>` after a step, and the host stops a run that has not ended. The
handlers record what ran (`order`, `finalExits`, `selfInFinal`); where the
run ended is read from the terminal-state accessor, since the configuration
cannot say.

Measured 2026-09-26: only Kotlin exited the final on the step path, and C++
AOT, Rust and Go ran the final's `<onexit>` only when the run ended inside
`initialize()`. Python ran it in the middle of the microstep that entered
the final. Every channel but the Interpreter ran no `<onexit>` on stop, C11
had no stop at all, and the Interpreter, Python and Kotlin
destroyed the script session in stop, so a stopped run's datamodel could
not be read back. A stopped run now leaves it readable in all seven, as
one that ended in a final does; the session is released at teardown or
when the next run starts.

`late_data_binds_on_first_entry` covers §scxml-D-enterStates under late
binding: `if binding == "late" and s.isFirstEntry` binds a state's `<data>`
on that state's first entry, after it joins the configuration and before its
`<onentry>`, and never again. The drivers enter `s`, change its `v`, leave
it and enter it again; its `<onentry>` records the `v` it saw each time, and
a second `<data>` bound from inline content catches a processor that binds
only `expr` data.

Measured 2026-09-26: the Interpreter and Python kept the first-entry rule in
their runtime, though the Interpreter assigned only `expr` data. C++ AOT,
Rust, Kotlin and C11 emitted the state's initialisers straight into its
entry code and so bound them on every entry, and Go never bound late data at
all. The rule now lives in each runtime (a per-run set of states already
bound, cleared when a run starts and seeded by a configuration restore); the
templates only say what binding means for each state.

`event_type_names_its_queue` covers §scxml-5.10.1: `_event.type` is
"internal" for an event taken off the internal queue, "external" for one
taken off the external queue, and "platform" for the processor's own error
and done events. The document queues an external event first and two
internal ones after it — the second a `<send target="#_internal">` with a
payload — so each event is processed while the other queue still holds
something, and records the type it saw as a code.

Measured 2026-09-26: C++ AOT and Rust set an "external" flag when an event
was enqueued and consumed it on whichever event was bound next, so the
first internal event was typed "external" and the external one "internal";
Python typed a payload-carrying `#_internal` send "external". Both engines
now decide at dequeue, where the queue is known (`isCurrentEventExternal` /
`is_current_event_external`), the flag and its generator field are gone
from all three templates that carried it, and Python's internal queue types
everything on it.

`cancelling_an_invoke_raises_nothing` covers §scxml-6.4: cancelling an
invocation places no event on the invoking session's queues. `p` invokes a
child that never ends; the host sends `leave`, which exits `p` and cancels
the child, and `s2` counts any `cancel.invoke` that reaches it before the
host sends `finish`.

Measured 2026-09-26: the analyzer listed `cancel.invoke` as a platform
event in every document with an scxml `<invoke>`, and C++ AOT and Rust
raised it internally whenever a still-running child was cancelled, so a
`*` or `cancel.*` transition in the next state took an event the spec never
defines. C11 in turn refused to autoforward an external event of that name.
The event is now an ordinary name everywhere: the analyzer no longer adds
or reserves it, both raises are gone, and the C11 forwarder filters no name.

`an_invoke_left_before_it_starts_raises_nothing` covers §scxml-6.4: an
invoke runs only for a state still active when its macrostep ends, so one
whose state has left is never attempted and its §scxml-6.4.1
error.execution is never raised. `s0` holds only an invoke of a type no
processor runs and leaves at once on an eventless transition; `s1` counts
any error.execution that reaches it before the host sends `finish`.

Measured 2026-09-26: Rust emitted no exit chain for a document whose only
`<invoke>` was refused, and C11 dropped a pending invoke on exit only for
the SCXML kinds, so in both the refused invoke outlived its state. C11 kept
a host-served invoke pending the same way, which the `passing` state of
`sce-build/tests/fixtures/host_processor/statechart_host_invoker.scxml`
now holds in all six host-invoker drivers. Both now drop every kind of
pending invoke when its state exits.

`a_bad_donedata_pair_is_ignored` covers §scxml-5.7: a `<param>` whose
location is not valid, or whose expr fails, raises error.execution and its
name and value are ignored — the clause withholds nothing else, so the
`<final>` still raises done.state.<parent> with the pairs that survive
(`{}` when none do) and still completes a `<parallel>` whose regions are
now all final. The fixture's `<donedata>` carries an empty `location`, a
good pair and an unknown location, in a region whose sibling starts final.

Measured 2026-09-27, the channels gave five answers. The Interpreter, Rust,
Go, Kotlin and C11 treated an empty `location` as a structural error that
withheld done.state.<parent>; Rust, Go and Kotlin still raised the
`<parallel>`'s done event, so they disagreed with themselves; C11 raised
one error for the whole `<donedata>` and evaluated no pair; Python raised
the event but dropped the pairs that had evaluated; and C++ AOT evaluated
the empty `location` as the identifier `none`. A `<param>` naming both or
neither of `expr` and `location` — which §scxml-5.7 forbids — was read four
ways; both the code generator and the Interpreter now refuse the document
(`validation/exactly-one-attribute`).

`a_bad_send_param_ends_its_block` covers §scxml-5.7.1 with §scxml-4.9:
when a `<send>`'s `<param>` cannot be read, the Processor raises
error.execution and ignores that name and value, and the message still
goes; but an error was raised while the element was processed, so none of
the block's remaining elements run. §scxml-6.2's "discard the message"
governs `<send>`'s own arguments, not its `<param>` children —
`send_param_payload` records the reading. The fixture's four `onentry`
blocks send with a failing `expr` before a good pair, a failing `location`
after one, an empty `location` on an external send, and a valid
`location`; every event arrives, the first two with the good pair and the
fourth with its value, and nothing after a failed `<param>` in its block
runs.

Measured 2026-09-27, every channel let the block run on after the error.
C11's external and delayed arms also stored `''` under the failed name and
raised nothing; Python, Kotlin and C11 never read a `location` (a valid one
arrived as null, vanished, or was read as `()`); Rust and Go read it
without lowering it and silently omitted a `location=""` pair; and C++ AOT
evaluated the absent `expr` in its place. An `<invoke>`'s `<param>` is
untouched here; §scxml-6.4's rule for it is a separate change.

`a_payload_rides_on_its_own_event` covers §scxml-5.10 with §scxml-6.2: a
`<send>`'s payload is the data of the event it sends and of no other, so a
data-less event dequeued before it — internal events drain first, and an
earlier raise is queued first — carries no data. Four `onentry` blocks
each pair a payload-carrying send (internal `<param>`, external `<param>`,
`namelist`, `<content>`) with a data-less `<raise>` dequeued ahead of it;
every payload event must arrive with its own payload and every raised one
empty.

Measured 2026-09-27, C11 staged the external `<param>`, `namelist` and
`<content>` payloads in one Lua global that the NEXT dequeue promoted onto
`_event.data`, whichever event that was: each `<raise>` behind such a send
was handed its data, and the `namelist` and `<content>` sends arrived with
none (the external `<param>` send also wrote the event's own `data[]`, so
it arrived intact while its raise got a copy). C11 now carries every
payload on the event record, as the `#_parent` and internal `<param>`
paths already did, and a payload too large for that record is refused with
error.execution rather than truncated.

`a_child_reply_arrives_without_a_tick` covers §scxml-6.4: an event an
invoked child sends to `#_parent` goes on the parent's external queue when
it is sent, so a host that only hands the machine events — and never
advances a clock — still sees a reply already sent, ahead of its own later
events. The child replies while it is being started, inside the parent's
own macrostep; that reply must be processed before the host's `finish`
ends the run.

Measured 2026-09-27, Python collected a child's parent-bound events only
inside `advance_time`, so a host driving the machine with `send_event`
alone saw `finish` overtake the reply. It now collects them in the main
event loop, after the macrostep's invokes start and before the external
queue is read — where Go and Rust already drained them. A reply the child
sends only after processing an event the parent forwards is not asserted:
whether the child session runs before the host's next event reaches the
parent is left open by the specification, and measured the same day
Python, which runs a forwarded event synchronously, answers it one way
while Rust, Go and Kotlin, which run the child on its own tick, answer it
the other.

`a_child_may_send_many_events_in_one_tick` covers the same clause from the
other side: it sets no limit on how many events a child may send before the
parent next takes one, so a platform's only bound is its own resources. The
child sends `tick` to its parent 110 times in one `<foreach>` while it is
being started, and all 110 must arrive before the host's `finish` ends the
run.

Measured 2026-09-27, Go wrote a child's parent-bound events into a channel
buffered at 100 with a blocking send, on the parent's own goroutine — the
one that drains it — so the 101st event of one tick blocked forever. The
queue is now the runtime's `ParentEventQueue`, a mutex-guarded slice that
never blocks its sender and hands the drain everything queued so far. C11
bounds every event queue at `SCE_MAX_EVENTS` (32 by default), which is that
backend's documented resource limit and is read only by generated code; its
test target raises the bound to 256, so what it measures there is the
delivery rather than the configuration.

`an_error_inside_a_foreach_ends_its_block` covers §scxml-4.6 with §4.9: an
element inside a `<foreach>` body that raises an error ends the iteration
and the block that contains the `<foreach>`, and its own error is the only
one raised — §4.6 names the errors a `<foreach>` raises of its own, a
collection it cannot walk and an item it cannot name, and a failing child is
neither. Three blocks each run a `<foreach>` whose first body counts the
iteration and then fails: a `<send>` with an unreadable `<param>` in
`<onentry>`, an `<assign>` to an unreadable location in `<onentry>`, and the
same `<send>` in transition content. Each block ends with an `<assign>` that
must not run.

Measured 2026-09-27 by reading every channel against this shape, only
Python and C11's `<send>` met all three halves. The C++ Interpreter raised
three errors (its own two over the element's); C++ AOT did not compile the
`<send>`, whose block exit was a bare `return;` inside the iteration lambda;
Rust raised a second error and ran the rest of the block; Go and Kotlin ran
the rest of the block, and Kotlin under Rhino raised a second error; C11's
`<assign>` raised none. Every channel now ends the block from however deep a
`<foreach>` the failure came — C++ AOT through the block's exit statement,
`return false;` inside the lambda; Rust by leaving a labelled
`'action_block`; Go by returning from the block's function; Kotlin by
throwing `ActionBlockAbort` to the `<foreach>`, which ends its own block;
C11 by returning from the block's function — and the shared C++
`ForeachHelper` reports whether the collection or the body stopped the
loop, so the `<foreach>` raises only for the former.

`an_error_ends_the_block_it_was_raised_in` carries §scxml-4.9 past
`<send>` and `<foreach>` to every element that can raise: a failing
`<assign>`, `<script>`, `<log expr>` (§5.9: an expression that fails raises
error.execution), `<cancel sendidexpr>`, and an `<assign>` inside an `<if>`
branch each end their own onentry block, the transition content on the
host's `t` ends its own, and none of them reaches another block — a single
failing onentry block of `p` still leaves `p`'s `<initial>` content to run.
A nested `<foreach>`, 2 x 2, walks all four pairs. Measured 2026-09-27 by
reading every channel: C++ AOT, Kotlin and C11 ran on after a failed
`<assign>`; the six generated channels logged a failed `<log expr>` or
`<cancel sendidexpr>` and raised nothing; the Interpreter raised nothing
for a failed `<script>`, `<cancel>` or send argument and ran the rest of an
`<if>` branch after a failure in it; Kotlin's single-block onentry left the
whole `onEntry` with a bare `return`, skipping the state's invoke deferral,
done event and `<initial>` content; and C11 and the QuickJS engine cached a
`<foreach>` collection in one global, so an inner loop overwrote the outer
one's. Two more blocks carry §4.9 to an `<if>` whose own `cond` fails, once
on the `<if>` and once on an `<elseif>` after a false `<if>`: §5.9.1 treats
the cond as false, so the `<if>` still selects its `<else>` (`ifElse` and
`elseifElse` 1), and the `<if>` is then the element that raised, so nothing
after it in the block runs (`afterIfCond` and `afterElseifCond` 0). A third
fails the `cond` of an `<if>` inside an outer `<if>`'s branch, and ends the
branch and the outer block alike (`afterNestedIf` and `afterOuterIf` 0). Before
2026-09-28 all seven channels raised, took the cond as false and ran the
rest of the block.

`a_bad_invoke_argument_is_reported_once` covers the arguments of an
`<invoke>`. A `<param>` follows §5.7.1 as `invoke_param_error_starts_the_child`
reads it — error.execution, the pair left out, the child started — and reads
its `location`, and one naming no location is the same failure; it is
evaluated whether or not the child declares its name. A namelist that names a
location that cannot be read is §6.4's argument error: one error.execution
for the element however many names are bad, no child, and its `<param>`s not
evaluated. Measured the same day, no channel read a valid
`<param location>` on an inline or file child (C11 raised a spurious error
for one), the Interpreter raised nothing for a bad namelist, Rust, Go and
Python raised once per bad name, Kotlin evaluated the params when the state
was entered rather than when the invoke started, and three channels skipped
a param whose name the child did not declare without evaluating it. A
hybrid (`srcexpr`) invoke's arguments are not covered here: the generated
channels do not evaluate them at all yet, which is its own round.

`a_bad_send_argument_discards_its_message` covers the arguments of a
`<send>` itself: a namelist naming undeclared locations, and an `eventexpr`,
`targetexpr`, `delayexpr`, `idlocation` and `typeexpr` that cannot be
evaluated, one per onentry block. Each is §6.2's argument error — one
error.execution carrying the send id, the message discarded (not sent under
a default delay, type or name), and, raised while the element was processed,
the end of its block (§4.9). A `<param>` is not one of these arguments
(`a_bad_send_param_ends_its_block`). The driver advances a manual clock a
full minute, so a message scheduled anyway would arrive and move `sent`.
Measured 2026-09-27 before the fix, Go and Python raised three errors where
six are due and delivered two messages; C++ AOT read `eventexpr` and
`delayexpr` as variable names, fell back to the default processor for a
failed `typeexpr` and kept going after a failed `targetexpr`, and C11 did
the same for `typeexpr`. The C++ AOT, Rust, Go, Kotlin and Python send
templates now evaluate the element's arguments once, in one prologue, and
their delivery arms read what the prologue left; C11's enumerated send arms
were corrected shape by shape, and composing them the same way is its own
round.

`a_delay_is_a_css2_time` covers how a `<send>` delay is read (ARCHITECTURE.md,
"Durations"; the cases every reader is held to are
`tests/durations/css2_time.json`). A static `delay="5"` and a `delayexpr` whose
value is the number 5 are bare numbers, not CSS2 times, so each is §6.2's
argument error — one error.execution, nothing scheduled, and the block ends.
Two valid delays then race: `a` after `delayexpr` `'0.57s'` (570 ms) and `b`
after `delay="569MS"` (569 ms, the unit in capitals). Exact decimal puts `b`
first; a reader that goes through a float reads `0.57s` as 569 ms, and the tie
lets `a`, scheduled first, arrive first. Measured 2026-09-28 before the fix,
the channels read a bare `5` as 5000 ms or as 5 ms and scheduled it either way,
and only the C++ reader had a test.

## Adding a new custom integration fixture

When a future SCXML contract requires this layer:

1. Author the source `.scxml` at the canonical fixture root:
   `integration_resources/<stem>/<stem>.scxml` (per-fixture dir,
   mirroring the W3C IRP `resources/<N>/test<N>.txml` convention).
   The top-level `integration_resources/` dir sits outside
   `resources/` because `compute_source_hash` recurses through the
   input root — nesting integration under `resources/` would fold
   the integration fixture into the W3C source-hash domain.
2. Write no script: the integration trees are declared (ADR 0097) in
   `tools/codegen/trees/{rust,go,kotlin,python,swift}-integration.toml`,
   which generate every `integration_resources/<stem>/` dir with its
   children (and, for Rust, the module index). A stem that needs a host
   declaration gets a generation of its own in each manifest.
3. Regenerate with `scripts/materialize.sh <language>-integration`. The
   `scripts/regen_all_committed_trees.sh` master script materializes
   every declared tree so a template touch lands one coherent commit
   across every drift context.
4. Register the new sub-module in each backend's integration entry
   point (Rust needs none: its build script declares every directory
   it placed), Kotlin
   `backends/kotlin/tests/src/main/kotlin/com/sce/integration/package-info.kt`,
   Go `backends/go/tests/integration/doc.go`.
5. Wire the §6.2.6 drift-verify CI gate to each backend's new
   generated directory in `.github/workflows/drift-verify.yml` and
   the `scripts/hooks/pre-commit` drift-verify trigger.
6. For cpp / C11 / Python pybind11 channels (no committed tree),
   wire the fixture into the per-backend build/CI entry point
   (`tests/CMakeLists.txt` for cpp; Python CI workflow;
   `backends/c/tests/CMakeLists.txt` for C11).

## RFC reference

The full long-term-correct end state is defined in
`claudedocs/rfc-donedata-5-backend-layout.md` (locked 2026-05-22, 9
Q-locks decided). Key end-state guarantees once all phases land:

- Single canonical fixture source `integration_resources/<stem>/<stem>.scxml`
  for all 6 backends (Q-8 + Q-8a per-fixture dir, separate top-level
  from W3C `resources/` to keep drift contexts disjoint).
- Committed-tree backends (Rust / Kotlin / Go) share canonical
  `integration/` layout sibling to W3C `generated/` (Q-1).
- Per-language anchor file convention: Rust `mod.rs` /
  Kotlin `package-info.kt` / Go `doc.go` (Q-1a).
- Build-time backends (C++ / C11) share canonical
  `sce_generate_static_integration_test` CMake function (Q-2).
- C++ / Python retain both Interpreter and AOT channels (Q-3, Q-4).
- `sce-codegen generate-integration -l <lang> [--stem <stem>]`
  subcommand parallel to `generate-w3c` (Q-6, LANDED; retired by ADR 0097,
  which declares every integration tree in `tools/codegen/trees`).
- `scripts/regen_all_committed_trees.sh` master regen script
  bundling W3C + integration + forge round-trip (Q-7, LANDED).
- Every backend has ≥1 channel for the `donedata_local_invoke`
  contract — "uncovered" eliminated.
