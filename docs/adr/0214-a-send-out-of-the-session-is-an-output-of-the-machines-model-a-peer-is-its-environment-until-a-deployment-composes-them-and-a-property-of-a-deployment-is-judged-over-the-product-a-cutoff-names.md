# ADR 0214 — A send out of the session is an output of the machine's model, a peer is its environment until a deployment composes them, and a property of a deployment is judged over the product a cutoff names

- Status: Accepted (2026-12-08, by the main session under the owner's standing rule: the most long-term correct
  structure, by the textbook, cost ignored, decided without asking, the reasons and the alternatives recorded here).
- Date: 2026-12-08
- Amended 2026-12-09: D2, a target that names a session by its id is read by one function in every lane.
- Amended 2027-01-02: S20, a child a state starts is started: the flat module left it unstarted.
- Amended 2027-01-02: S21, what a child sends `#_parent` by a `targetexpr` is composed as what it sends there by name.
- Amended 2027-01-02: S21, a literal an `<invoke>` hands its child by a `<param>` is where the child's `<data>` starts.
- Amended by: ADR 0261 (2027-01-02), in S21: a child of the standard library is composed, and one that sends to a
  peer, where its machine is judged alone, with a bound that names the events nothing gives it.
- Amended by: ADR 0240, in S15: a `sce-static` document reads `_event.invokeid` beside the origin, which the model of a
  document refuses by name.
- Amended by: ADR 0241 (2026-12-21, accepted, not yet built), in D6: a world a seam declares shareable, which the
  deployment shares among its members, is one copy in the product (D9 there).
- Amends ADR 0156 (it gains the line "Amended by: ADR 0214"): D8 (what a machine is checked alone against, and what
  the product a deployment is judged over is made of) and D17 (the parts of a `<send>` a `sce-static` document's
  model translates). Amends ADR 0190 (the same line): D4, whose "a send out of the session joins a step's calls" is
  now what the model does. Amends ADR 0115 (the same line): D15, the observation a property reads gains what the
  macrostep sent, and a properties and an exploration document may be of a deployment. Amends ADR 0169 (the same
  line): D3's row for a binding's promises names where the promise is read.
- Also amends `docs/formal/README.md` (the constructs a document's model translates, and the judgement of a
  deployment), `schemas/sce-forge-ext.xsd` (three elements, and the `host-processors` of an exploration's
  machine), `apis/forge-ast.v1.schema.json` (the two kinds' documents name a deployment, its members and the
  wire's most; an exploration names the processors its machine's host serves) and `docs/SCE_ACCEPTED_SUBSET.md`.
- Scope: `sce-build` (the module `formal`: `document_model`, `properties`, `behaviour`, `traces`, `observed`, and
  the new `properties::deployment` and `verdicts::deployment`; the forge parser's readers of the two kinds;
  `host_processor_analyzer`, whose declaration of a host's processors the model's reader applies; `sce-codegen
  model`, which takes the declaration),
  `sce-build/tests/fixtures/formal_properties`. No diagnostic code is added: every refusal here is
  `formal/no-translation`, `formal/declaration`, `formal/property-refused` or `formal/verdict`, whose meaning
  already covers it. Order step 7 (a delayed output, D2) changes the semantics modules: `Effects.tla` gains the
  timer `DelayOut` and a pending send's `out`, and `AppendixD.tla`'s `Due` tells it; every committed generated
  model holds the pending send's record and is written again (`EffectsLaws.tla` states the laws of the new
  timer), and `document_flat` and `document_jani` write the record so.
- Related: ADR 0156 (D6, a refinement of a promise; D8; D17), ADR 0115 (D15), ADR 0190 (D4), ADR 0114 (D1 and D5, a
  fact said into a journal), ADR 0169 (D3, D10), ADR 0170 (a seam is the chart's environment), ADR 0178 (a
  simulation host runs a deployment, each projection read alone "until a deployment's model is composed").
- Requested by: a downstream consumer, 2026-12-08. None of its 34 machines has a model. Of the 2581 constructs the
  generator names as untranslated, 1207 are a `<send>` with a target, about 240 a `<send>` with a `<content>`
  that hands on what an event carried, and 160 a `<send type="sce:journal">`; and what it must show of the
  application is mostly said of several machines at once (a key has at most one holder).

## Context

A document's model (ADR 0156, D17) translated a `<send>` that stays in its session: to the session's own external
queue or to `#_internal`, at once or after a delay. A send to anything else was refused by name
(`a <send> with a target`), because the model was written as a closed system with one opening, `Arrive(e)`,
through which an event comes from outside. A call of the host was the first second opening (D17: "an output with
no answer"), told as `told.called`. ADR 0190 then decided, for a run seen from outside, that a send out of the
session is the same kind of thing as a call of the host and joins a step's calls as one sequence of outputs; but no
model made one, so the judge of an observed run read a `send` observation as a value the model never has.

What the consumer writes is a set of machines that ask and answer each other. A request arrives, the machine asks a
peer to reserve something, the peer answers, the machine says a fact into its journal and hands the answer on to
whoever asked. Three things are missing, and they are one structure.

1. The send to the peer has no translation.
2. What the peer answers is, to the machine judged alone, an event from outside like any other; nothing says what
   may be assumed of it, or that nothing may.
3. A property of several machines has no document and no judge.

## The textbook structure

**An open system.** A component that talks to others is an input/output automaton (Lynch and Tuttle 1989): its
actions are inputs, which the environment controls and the component can never refuse; outputs, which the
component controls; and internal actions. Composition identifies an output of one component with the input of the
same name of another, and the composite's behaviours are those whose projection on each component is a behaviour
of it. A model of one machine is therefore complete without its peers, provided its outputs are kept: they are
what composition reads.

**The environment judged alone.** A component proved alone is proved against an assumption about its inputs. The
assumption that is always sound is the weakest: any input, at any moment. Every stronger assumption is a claim about
someone else, and has to be written, named, and either discharged against the component that is claimed to keep it
or reported as not discharged.

**Composition of proofs.** There are two ways to show a property of a composite, and they are complementary.

- Assume-guarantee (Misra and Chandy 1981; Abadi and Lamport, "Conjoining Specifications", 1995). Each component
  `i` is shown to keep its guarantee `G_i` while its assumption `A_i` holds. The composite keeps every `G_i` if
  the conjunction of the guarantees implies every assumption. The discharge may be circular, each component's
  assumption resting on the other's guarantee, under Abadi and Lamport's conditions: every `A_i` and `G_i` is a
  safety property, and each component keeps `G_i` for one step longer than `A_i` has held (their "while-plus"
  operator), which a component that cannot be blocked by its environment and whose guarantee constrains only its
  own outputs does. For progress the discharge must be well-founded.
- A model check of the product at a finite size. It needs no decomposition and proves nothing beyond the size.

The first scales with the number of components and needs a contract for each wire. The second finds what a wrong
contract hides. A system of 34 machines is not checked as a product; a pair or a triple that shares one contract is.

**A refinement of a promise** (ADR 0156, D6) is the form a guarantee about outputs takes when it has state: the
component's behaviours, mapped, are behaviours of a small specification a person wrote. It is already built, and
needs only that the mapping can read what was sent.

## Decision

### D1. A machine's model is an open system, and a send out of the session is an output

The model of one document has three kinds of action. `Arrive(e)` is an input: the environment gives an event,
and the model never refuses one (the count of arrivals an exploration names is a bound of the search, not a
refusal by the machine). A step of the interpreter is internal, and what it tells, `told.called`, is its outputs,
in the order the statements made them. An output is a call of the host or a send out of the session.

A send out of the session is the value

```
Variant("Send", [to |-> "<target>", via |-> "<type>", event |-> <the event, a value of $event>])
```

of the document's type `$call`, which gains the alternative `Send({to: Str, via: Str, event: $event})` exactly
when the document makes one. `to` is the `target` as written, `via` the `type` as written or the empty string
for the SCXML Event I/O Processor, and `event` the event with its data, built as the event of a send that stays in
the session is. The statement is `Effects.tla`'s `Called`: it changes nothing of the machine, as a send that leaves
the session changes nothing of it. `DocCallOK` holds a `Send` to the destinations the document writes and its
event to `DocEventOK`, so the type invariant covers it. The semantics modules are not changed: an output was
already a member of a step's told, and a second field beside `call` for the same kind of thing would have been a
second mechanism (ADR 0190, D4).

The model keeps the output in `told`, the state variable a step writes, and nowhere else. A record of every send a
run ever made would be an unbounded history in every model, paid by every proof. What a property needs of it is kept
by the module that judges properties (D4), as its other history variables are.

### D2. The parts of a `<send>`

Of a `sce-static` document. A document of another data model keeps the translation it had: a send that stays in
the session, and every other refused by name.

| Part | Translation |
|---|---|
| no `target` | the session's own external queue, as before |
| `target="#_internal"` | the internal queue, as before |
| `target` `#_parent`, `#_<invokeid>`, `#<peer>`, the origin of an instance | an output, `to` the target as written (D1) |
| `target` `#_scxml_<sessionid>`, `sce://scxml/<id>` | the session itself or nothing (the amendment of 2026-12-09, S9 to S12): the empty id, and the id the model chose for the session as it started, is the session's own external queue, as no `target` is; any other id raises `error.communication`, sends nothing and ends the block. A location is read by its percent-decoding to UTF-8; one whose encoding is not well formed, or whose bytes are no UTF-8 text, is refused, `a session's location that decodes to no text` |
| `targetexpr` | a choice among the values its `sce:targets` declare (ADR 0005, decision 3), by the text the expression computes: each declared value is the destination it would be as a written `target`, tried in the order declared. A text that is none of them, or is `undefined`, raises `error.communication` on the internal queue where the document declares the event, sends nothing and ends the block, judged before the event's data is read; an expression that fails raises `error.execution`. A declared value with no translation as a `target` is refused under that target's name, and one that is a peer of a deployment as `a targetexpr that may name a peer of a deployment or an instance of an open machine` (order step 9). The route to the instances of an open machine, `mesh://<machine>/{instance}`, is the output to the instance whose id the text names (the amendment of 2026-12-09, S17), and stays refused so for a processor of the host's |
| `event` | the event's variant, as before |
| `eventexpr` | where the expression is a text the document writes, or a choice among such texts (`c ? 'a' : 'b'`, nested as deep as it is written): the send of each name under the condition that chooses it, the condition a computation like any other. An empty name is the argument error (`error.execution`, nothing sent). Out of the session every name goes. To the session itself a name is delivered as the lanes resolve a computed name: where the document's events hold it or a token prefix of it, or a transition takes any event; else no transition could take it, every lane drops it, and the model puts it on no queue. An expression that reads its name from a text `<data>` is the send of each name the place can hold, chosen by the name it holds, where the document writes every one: its `expr` and each `<assign>` to it compute a text the document writes or a choice among such texts, and nothing else writes it (no input, value of the deployment, of the journal or of whoever opens the machine, no lift, generated id, `<foreach>` or other statement). The place holds one of them, so the last is chosen where it holds none of the others. An expression that reads any other place is refused, `an eventexpr that is no choice among names the document writes`: a model's events are the ones its document writes, the data model declares no set of names as it does of targets, and a text such a place holds may be any. An enum place is no name: an `eventexpr` is a text, which no enum is. A fact said into the journal names its event as written |
| `<param>`, `namelist` | the fields of the record the event's schema declares, each the value of the pair of its name, as before |
| `<content expr="P">`, `P` a place that holds a record (`_event.data`, a record `<data>`) | each field of the event's schema read from the field of `P` of its name: the value that came is the value that goes, field by field, so what is handed on is in the model as a flow of values and not as an opaque payload |
| `<content>` of another form (an expression that is no record place, a body) | the one value the event carries (docs/adr/0086, section 5.2): what the expression computes, or the text a body spells as every lane carries it, its whitespace normalised (`static_content_wire`). The event's data in the model is that value, of the kind it is (an integer, a boolean, a text, a byte string, the name of an enumeration's case), and a run says it in the form of one value the observed run and the run trace take (order step 10). A variant carries one type (`$event`), so every send of the event carries one value of one kind; refused, `one value of an event the document, its environment or the platform also gives in another form`, where the event's schema declares fields, the document raises it or sends it with no value or a record, the environment gives it (an event from outside, an event a member of a product sends) or the platform does (`done.`, `error.`, the answers of a seam's call, `done.invoke.<id>`, `error.seam.contract` and `error.seam.timeout`, among them); refused, `one value of an event an eventexpr computes`, where the name is computed, since a lane says the data of the events its document names (`events_with_data`); refused, `a <content> that is an XML document`, for a body that opens as XML, whose DOM no model holds; refused, `one value that may be absent, or of a kind that is no integer, boolean, enumeration, text or byte string`, for those values: every lane's wire spells a value of the kinds it takes in its saved form (a 64-bit integer as the text of its digits, a byte string as the Latin-1 text of its bytes, docs/adr/0086 section 3), which a lane's trace port says as its delivery carried it, so the model's run and a lane's run say one value alike |
| `delay`, `delayexpr` on a send that stays in the session | pending, and due, as before; `<cancel>` removes it |
| `delay`, `delayexpr` on an output | pending among the session's delayed sends, in the one list a send to its own queues waits in, under its id or none, and, when it comes due, the output told by the step that brings it due (`Effects.tla`'s `CalledLater`, `AppendixD.tla`'s `Due`), which gives the machine nothing. A `<cancel>` of its id removes it as it removes any send pending. Every lane's scheduler holds such a send beside the session's own (the Rust runtime's `schedule_routed_at`, `schedule_host_send_at`), so it counts toward the capacity of the delayed sends as they do. A `targetexpr` of such a send is read when the send is made, where every lane resolves it |
| `id` on an output | made at once: nothing, since an output made at once is never pending; one that waits is pending under it |
| `idlocation` | the id the machine generates is stored, as before, whatever the send is |
| `type` the SCXML Event I/O Processor, or none | `via` empty |
| `type="sce:journal"` | D5 |
| a `type` the build declares its host serves | an output, `via` the type as written and `to` the target as written, empty where the send names none. The target is the host's to read, so none is refused as naming a session |
| a `type` no processor of the build serves | refused: ``a <send> of type `T` ``, the type by name, with the declaration that would serve it |
| the BasicHTTP processor, `typeexpr` | refused by name, as before: `a type other than the SCXML Event I/O Processor` |

A target the SCXML Event I/O Processor cannot address is refused as before: every lane raises `error.execution`
for it, which is another statement.

**A target that names a session by its id, in the lanes (the amendment of 2026-12-09).** The model's refusal of
`#_scxml_<sessionid>` and `sce://scxml/<id>` stands: whether the id names the session itself is known when the
machine runs, not where the document is read. What the lanes do when it runs is one reading, the same in each, of
W3C SCXML C.1: such a target reaches the sending session (the bare `#_scxml_` and the session's own id or
location), the session that invoked it, or a child session it invoked that is still running, and nothing else; any
other id, a location whose percent-decoded id is empty or is no UTF-8 text (RFC 3986, section 2.5), and the bare
`sce://scxml/` raise `error.communication`, send nothing and end the block (4.9). An invoke id is no session id:
`#_scxml_kidA` names no session even where `#_kidA` names a running child.

- **One function in each lane reads the text**, and the lane's classifier of every target calls it: the Rust
  runtime's `session_address`, Go's `ClassifySessionTarget`, Kotlin's `SendHelper.classifySessionTarget`,
  Python's `classify_session_target`, Swift's `classifySessionTarget`, the C runtime's
  `sce_classify_send_target` and C++'s `SendHelper::classifySessionTarget`, which the Interpreter's target
  factory and its action executor call as well. `tests/send_target/session_target_cases.json` holds the readings
  and every lane's unit test reads it, so a lane that reads one text otherwise is red against the same row.
- **A written target is routed as a computed one is.** Before, every generated lane compared a written
  `#_scxml_<id>` with its own id in the template and refused any other, so a parent or a child was never reached
  by it; the C++ machine with no script engine refused even its own id; C read `#_scxml_<invokeid>` as the
  invocation; a written location had no branch of its own and fell to the self send in Python; and the
  Interpreter reached any session the process ran. Now a written session target is handed to the runtime's send
  to a target, the call a `targetexpr` makes, with the session's own id, and the reach is the runtime's: the
  parent through the route `#_parent` takes, a child through the invocation whose session it is.
- **The reader of the document says what the lanes will do**: a written session target other than the bare
  `#_scxml_` may address the parent and may raise `error.communication` (`may_address_parent`,
  `static_target_may_be_unreachable`), so the lanes generate the parent route and the error's handlers for it.
  `integration_resources/a_session_is_reached_by_its_id_written_or_computed/` asks every channel each reach and
  each refusal, written and computed.
- **The reach is the one W3C SCXML asks for.** C.1 leaves the set of sessions a processor can reach by id to the
  platform, and 6.2.4 asks only that a target it cannot dispatch to raise `error.communication`. Of the IRP
  tests this repository runs, those that send by session id or location name the sender itself: 190 and 350
  (`#_scxml_` and its own id, computed), 501 (its own location), 336 and 349 (the origin of an event it sent
  itself). 496 and 521 name a session that does not exist and pass on `error.communication`. A parent and a
  child are reached by `#_parent` (187, 191, 192, 207, 226, 229, 230, 232, 233, 234, 236, 240, 241, 243, 244, 245,
  252, 253, 276, 338, 347, 422) and by `#_<invokeid>` (192, 253, 347), which this amendment leaves as they were. No test sends to a
  session that is neither the sender, its parent nor its child, so none relied on the reach the Interpreter had.

**A processor the host serves.** Which Event I/O Processors a machine has beside SCE's own is said by neither the
document nor the deployment: the build says it (`generate --host-processor T`, `host_processor_types` of the
`build.rs` facade), and a `<send type="T">` is then compiled to a dispatch into the handler the host registers
under `T`. The model's reader is given the same declaration, in the two places it is given the features a machine
is built with: `sce-codegen model --host-processor T`, and the `host-processors` of an exploration's
`<sce:machine>`, a space-separated list. A properties document never names it, and a type under `sce:` is refused
in either place as it is to `generate`, since it is SCE's own. A judgement is of one build: the machine's digest
covers the processors declared as it covers the features.

Read under the declaration, the send is one more output of D1, with `via` the type. Read without it, the site is
the one the generator reports as a `send-type` cause of `needs_host_processor`: the C lane refuses the document
there, by ``a <send> of type `T` ``, and every other lane compiles the send to `error.execution`. The model
refuses it in the C lane's words. A send no one is declared to perform is a build left unfinished, and a model
of its failure would be a model of a machine no one meant to run; one refusal for the site, from every front end
that refuses at all, is the answer that cannot drift.

Two things are the host's and stay named. What the host does with the output, and whatever it sends back, is the
environment's (D3): an answer is an event the exploration names, and one the machine takes that the exploration
gives none of is listed as a bound. And a host that registers no handler for a type its build declared makes every
lane raise `error.execution` at the send: that host has broken the build's declaration, and the judgement is of
the build as the exploration declares it, which is why the declaration is written there and not left to a flag
of the judge.

### D3. The environment of a machine judged alone is the weakest, and what is assumed beyond it is named

A machine judged alone has every peer in its environment. What a peer answers comes as `Arrive(e)`: at any moment,
any event of the exploration, with any data the exploration names for it. Nothing in the model ties an answer to a
question. A machine that waits for `claim.reserved` after asking for it is given `claim.reserved` before it asked,
twice, and never. That is the weakest assumption, and a guarantee that holds under it holds whatever the peers do.

Two things keep this from being silently stronger than it reads.

- **An event the machine takes and the exploration does not give is a bound, and is named.** For a machine that makes
  an output, every event a transition takes that no event of the exploration matches is listed in the verdict of
  every property that holds, as one more bound: `the events the machine takes that the exploration gives none of`,
  with their names. An environment that never answers is then a stated limit of the search, in the words of ADR
  0115 D15, and never a quiet assumption. Events the platform alone makes (those under `error` and `done`) are
  not listed: no sender is addressed to make them, and the model raises each where the document's own statements
  do.
- **A stronger assumption is written.** `<sce:assume>` of the machine's properties document already restricts what
  may come by a condition of the event that comes. Each is named by its `req` and reported as `assumed and not
  discharged` until a composition discharges it (D9). An assumption that ties what comes to what the machine sent
  (an answer comes only to a question) is a condition over the interface, the outputs as well as the inputs (Abadi
  and Lamport 1995), and it needs the history of the outputs not yet answered, which the last observation alone
  does not hold. The judge of one machine still refuses an assumption that reads the machine, `sent()` included;
  what crossed the interface is read by counts, which the judge that discharges the assumption reads too (D12, the
  amendment of 2026-12-09). A binding's promise (`ordering:`,
  `receipt:`, ADR 0169 D3) is read where the channel is modelled, in the product (D6); a machine judged alone is
  not given it, because alone there is no channel.

What the platform does with an output it cannot deliver (`error.communication`) is the environment's: the event,
where the machine takes it, is one the exploration names. It is under `error`, so the bound does not list it; an
exploration of a machine that handles it names it. One `error.communication` is the machine's own, and the model
raises it at the statement: that of a `targetexpr` whose text is none of the values the send declares (D2).

### D4. An observation says what the macrostep sent

The properties module (ADR 0115, D15) observes the machine at the end of each macrostep. For a machine that makes an
output, the observation gains `sent`: the outputs that are sends, of every step of the macrostep, each the record
`[to, via, event]` of D1. A history variable of the module, `sending`, gathers them, as `taking` gathers the event.
It is a set. A condition asks whether a send was told, which a set answers; and a macrostep that does not end and
sends in each step, a defect the judge must report (`every macrostep ends`), would make a sequence grow without
bound and the search with it, where the set leaves the search as finite as the machine's own. The order of the
sends and how many there were are the wire's to keep, in a product (D6), which reads each step's `told` and not
the observation.

A send out of the session that waits (D2) is told by the step that brings it due, which is no step of a macrostep.
Where the machine is at rest when it comes due, that step is an observation of its own (`ObserveDue`): the states
and the data as they are, no event taken, `sent` the sends it told, and the observation before it the last one;
a prophecy is chosen again there as at any observation. Where a macrostep is under way, the send joins those
`sending` gathers, and the observation at the macrostep's end holds it. Either way every send is held by some
observation, at the moment it left or at the end of the macrostep it left in, which is what the guarantees over
`sent` that D9 discharges with rely on (D10). The alternative, folding a send that comes due at rest into the
next macrostep's observation, would leave a send no later macrostep follows unobserved, and a guarantee that it is
never made would hold of a machine that makes it.

A condition reads it by one more call:

```
sent('<destination>', '<event>')
sent('<destination>', '<event>', {<field>: <expression>, ...})
```

true when the macrostep observed made a send of that event to that destination; with the third argument, one whose
data holds each field named equal to the expression, for a field that is an integer or a boolean (the kinds a
condition reads of the machine's own data). The destination is the `target` as written, or the `type` as written
for a send with none (`sce:journal`, or a processor the host serves, D2); a send to a target is read by the target,
whichever processor carries it. It is refused by name where the machine makes no such send, as a state the
machine has not is. `previous(sent(...))` reads the observation before, so `<sce:step>` relates what was sent to
what was sent last; a `<sce:refines>` mapping reads it as any condition does, which is how a guarantee about
outputs that has state is written (ADR 0156, D6).

A property that reads only `sent(...)` reads the machine, so it is not refused as vacuous; taking the send out of
the document makes the name refused, and making it conditional makes the property violated.

What a macrostep sent is a sequence, the order its steps told the sends in, and a guarantee of the order its machine
sends in reads it send by send (D16, the amendment of 2026-12-09); `sent` stays the set of that sequence's
elements, which `sent()` reads.

### D5. A fact said into the journal is an output, and the event it raises

`<send type="sce:journal" event="E">` does two things in the macrostep that runs it (ADR 0114, D1): it makes an
entry of the session's journal, and it puts `E` with the entry's data on the internal queue. The model's statement
is both, one `Effect` of `Effects.tla`: the event raised, as a `<raise>` raises it, and among its calls the one
output with `to` empty, `via` `"sce:journal"` and the event. A condition reads it as
`sent('sce:journal', 'E')` (D4). The entry's valid time and revision are no part of the event and are not
modelled. A field the schema makes optional that the send gives no `<param>` for has no value in the model's
event yet, and the send is refused by the name every event made short of its schema is.

The event a fact raises is one the machine takes, and a peer could send the session an event of that name as
well. So unless the exploration gives it from outside it is named in the bound of D3, like any other event the
machine takes: what was searched is the fact applied where the session said it, and nowhere else.

The output is an `Extend` of `docs/formal/JournalService.tla` by the session that says it: in a product the two
are one action. To a machine that follows a journal (`follows:` of its deployment), an entry is an event from
outside like any other: alone, the environment gives it, under the exploration's names; composed, the journal's
model gives it in the order the journal promises.

*In a product (D6).* Where the deployment entry of a member follows the journal of another member, the product
holds that journal as an instance of `JournalService.tla` (`J<n> == INSTANCE JournalService WITH ...`), one for
each pair of a member that keeps a journal and a member that follows it. The module is compiled into the generator
as the semantics modules are, and the judge stages it beside the product's. The session of the keeper the product
holds is the journal's one stream. A step of the keeper and the journal's `Extend` are one action: each fact among
the calls the step told becomes the stream's next entry, in the order told. The follower takes the next entry by
the journal's `Take`, which is its `Arrive` of the event the fact was said with: in the order said, each once,
none passed, none lost. No binding is read for it, since this is what a journal is, whatever the bindings between
the two declare. A fact the keeper says is then no event the follower's exploration gives (D7), and the two hold
the fact's data by one schema, as over a wire. The journal of a machine that is no member, and an observed stream
(`streams:`), stay the follower's environment's, under the names of its exploration.

A follower whose pool keys its sessions by a field of an entry's data (`sessions.key_from: data.<field>`) takes
the entries of its key alone, which the one session a product holds of a pool (D6) is not. It is refused by name;
a pool that keeps one session (`key_from: none`), which takes every entry, is judged. The family of sessions of
order step 9 is what lifts the refusal.

*By composition (D9).* A machine whose journal a member follows sends that member each fact it says. It is then
among the senders an assumption of the follower is held to, and a guarantee of it over
`sent('sce:journal', '<event>')` discharges one.

### D6. A deployment is the product of its machines, wired as it says

The product of a set of machines of one deployment (ADR 0156, D8) is the parallel composition of their models.

- **Members.** Each is the model of its document, instantiated with variables of its own, exactly as it is judged
  alone: the same module, the same semantics. The product's module instantiates the member's properties module
  (`M<k> == INSTANCE ... WITH`), giving each constant and each variable the member's modules declare, which are
  read from the modules as written: one the product has no value for is refused by name, never left to a default.
  Two members may be of one document, so a member's modules are named after the document and the member's place in
  the product (`<document>Member<k>`).
- **Wires.** An output to `#R` by the SCXML Event I/O Processor of a member `S`, where `R` is a member, is put on
  the wire from `S` to `R`. A delivery takes an event off the wire and is `R`'s `Arrive` of it. An input of `R`
  that no member sends it stays an input of the product, given by the environment under the names of `R`'s
  exploration; an output to no member, or by another processor, stays an output of the product. The event on a
  wire is the value the sender made, which the receiver reads by its own import of the event's schema: where the
  two hold the event's data by different schemas, the declaration is refused.
- **The meaning of a wire is its binding's.** The sender's binding for the target says what the channel promises,
  and the model gives it no more: in the order sent where it declares `ordering: required`, in any order where it
  does not; never lost where it declares `receipt: durable`, and where it does not the channel may drop any
  event it holds. Only what the binding declares is read: a transport that keeps order of itself gives the wire
  no order the binding does not declare, so a deployment that relies on the order says so. No wire duplicates:
  every binding's duplicate suppression is the Mesh core's own. A sender with no binding for a member it sends to
  is a problem of the declaration.
- **Causal groups.** An output to a route by a binding that declares `delivery: causal` is a change in the
  binding's group (ADR 0085, section 3), whatever the route names, and comes to each other member of the group's
  view the product holds. The group is an instance of `CausalGroup.tla`, what a member of one may rely on: the
  step that sends is its `Make`, a member taking a change its `Deliver`, so each change comes to each other member
  once and after each change its maker had delivered, and the changes of one maker in the order made. The
  mechanism (`CausalLayer.tla`: vectors, held changes, retention until stable) refines it. A machine of the view
  that is no member stays the environment, and what it makes the reader's exploration gives; a group no member
  reads a change of another in is no group of the product, and what is made in it is an output. The change is the
  value the sender made, which each reader reads by its own import of the event's schema, as on a wire.
- **Sessions.** A member is one session. A machine deployed as a keyed pool (`sessions:`) is in the product as one
  session of the pool, and one the deployment declares open as one of its instances; the verdict names either as a
  bound: what is shown is shown of one key, or of one instance. A child session an `<invoke>` starts
  (`invoked_by`) is part of its parent's model and is no member. As amended 2026-12-09, a member whose exploration
  names how many sessions it holds is a family of that many (S1 to S8).

Each wire is given the weakest channel its binding allows, so a safety property of the product holds of every
deployment with those bindings.

**Progress.** A progress guarantee of the product (`<sce:recurs>`, `<sce:leads-to>`, D8) is judged of the
behaviours that are fair as follows and of no others, and the judgement names each
(`progress is judged with: ...`):

- **A member** is owed what it is owed alone (ADR 0115, D15; ADR 0156, D17): its interpreter is not starved, and
  each delayed send of it comes due.
- **A wire** is owed what its binding promises. One whose binding declares `receipt: durable` delivers the event
  it has held longest (weak fairness of that delivery), which is what a durable receipt promises of what is sent
  (`DurableReceipt.tla`, `Delivered` under `Fair`); so each event it holds comes to be delivered, whatever order
  it delivers in. One whose binding declares none is owed nothing: it may hold or drop an event for ever.
- **A member that follows a journal** goes on taking its entries (weak fairness of the take), which is what a
  follower of a journal is (`EventJournal.tla`, `Followed` under `Fair`).
- **A member of a causal group** goes on taking the changes the others make (weak fairness of its delivery), which
  the group's retention and repair promise (`CausalLayer.tla`, `Delivered` under `LiveSpec`).
- **The environment** is owed nothing: no event from outside need ever come.

So that a receiver comes to act on what it was sent holds over a wire with a durable receipt and is violated over
one without, and the difference is the deployment's to declare. A behaviour that ends at a bound of the search is
neither proof nor violation of progress (ADR 0115, D15), so it satisfies a progress guarantee as written: a
member's own bound, as where it is judged alone; the count of a member that withholds an event a wire or a journal
holds for it, or a change of a causal group it has not delivered; a wire, a journal or a causal group at its most
(D7). A verdict that holds names the bounds the search reached.

### D7. The cutoff of a product is named by an exploration of the deployment

An exploration document may be of a deployment: `<sce:deployment src>` in place of `<sce:machine src>`, one
`<sce:member machine exploration>` for each machine of the product, naming the machine as the deployment does and
the exploration it is judged alone with, one `<sce:wire most>`, the most events a wire holds at once, one
`<sce:journal most>`, the most entries a journal a member follows holds (D5), which is the `MaxEntry` its
instance of `JournalService.tla` is given, and one `<sce:group most>`, the most changes a causal group of the
product holds (D6), which is the `MaxChange` its instance of `CausalGroup.tla` is given.

A member's exploration gives the product two things: the events and data the environment gives the member for the
inputs no member sends it, and `most`, the most events that arrive at it, from the environment, from the wires,
from the journals it follows and from the causal groups it reads alike. Nothing else of the search is chosen. A
verdict that holds where a count was reached holds within the counts, each named: the most events to each
member, the most a wire holds, the most entries a journal holds, the most changes a causal group holds.

One exploration of a member serves both judgements. Judged alone, the member's peers are its environment, and its
exploration names the events they may send it, which stand for them (D3). In the product a peer that is a member
sends those events itself, so what the member's exploration names for an event a member sends it is left out, and
the event comes off the wire with the data the sender gave it. A step that would put on a wire more than its most
ends the search there, and a run of its own says whether any did; a step that would say into a journal more
entries than its most ends it likewise, and one that would make in a causal group more changes than its most.
`<sce:wire>` is written where a member sends another, `<sce:journal>` where a member follows the journal of
another that says a fact, `<sce:group>` where a member reads a change another makes in a causal group, and a
member that any of them brings events names its
`most`: an exploration that leaves one out is a problem of the declaration, since no count is assumed.

### D8. A property of a deployment is a properties document of it

A properties document may be of a deployment: `<sce:deployment src>` in place of `<sce:machine src>`, and a
`<sce:guarantee>` whose conditions read the members by name, as a condition reads an observer:

```
first.In('holding')                      the member's last observation holds the state
first.count                              an integer or boolean <data> of the member, at its last observation
first.sent('#claim', 'claim.reserve')    the member's last observation sent it
```

Each member is observed as it is alone, at the end of each of its macrosteps, and a condition reads the last
observation of each: a state inside a macrostep is no state a user of the machine sees (ADR 0115, D15). A condition
says nothing until each machine it reads has made an observation, and a `<data>` it reads is one the machine
publishes, as of one machine.
A guarantee is written in any form one of a machine is, and judged over the product as that form is of one
machine: `<sce:always>` and `<sce:step>` as invariants of the product, `<sce:recurs>` and `<sce:leads-to>` as
properties of it under the fairness D6 names, and `<sce:possible>` as `AG EF` over the product's graph, a
violation said only of a space explored whole (ADR 0115, D9). One that holds is judged again with each part made
stronger, as of one machine. The members take their steps one at a time, so the product has no one step before:
in an `<sce:step>`, `previous(e)` reads each machine `e` reads at the observation before that machine's own
last, and the condition says nothing until each machine it reads has made two observations. A step that reads one
machine is so what it is in that machine's own properties, which is how the other route judges it (D9). A
possibility that holds has no witness written: a witness is a scenario, the run of one machine. `_event` in a
condition is refused by name, being of one machine's macrostep. On either route (D9) an `<sce:assume>`,
an observer and a `<sce:refines>` on a deployment's own properties are refused by name, each being of one machine
and written in that machine's properties, and so is a name read of no machine.

The judge is the one command, `sce-codegen formal properties`, given the two documents; it reads which it is given
from the documents. Its record, its scenarios and its coverage are of one machine's judgement, and each asked of a
deployment is refused by name: a scenario is the run of one machine every lane replays, and a violation of a
product is told with TLC's account of the run, the members named by the numbers its variables carry. That every
macrostep of a member ends is the member's own judgement alone and is not judged again over the product.

### D9. Two routes to a property of a deployment

**(a) Assume-guarantee, the main route.** For each machine: its properties document, judged alone under D3. Its
`<sce:assume>` entries are what it needs of its peers; its `<sce:guarantee>` entries and its `<sce:refines>`, read
over `sent` (D4), are what it gives them. A deployment's property then follows from the guarantees, by a proof
whose size does not grow with the product, provided every assumption is discharged: for each assumption `A` of a
machine `R` about what arrives from `S`, the guarantee of `S` about what it sends `R`, composed with the wire's
promise (ADR 0169, D3: `OrderingBuffer.tla`, `DurableReceipt.tla`, or the weakest channel of D6), implies `A`.
Assumptions and guarantees are safety properties over observations, a machine's guarantee reads only its own state
and outputs, and the model never refuses an input (D1): these are Abadi and Lamport's conditions, under which the
discharge may be circular. A `<sce:leads-to>` or `<sce:recurs>` is never discharged in a circle.

*How the argument is written.* Nothing is discharged that a document does not name. The properties of the
deployment (D8) name each machine's own properties, its contract, and each discharge, and an exploration of the
deployment that writes `<sce:composed/>` where `<sce:wire most>` and `<sce:journal most>` would stand asks for
this route:

```
<sce:contract machine="post" properties="guard_post_properties.scxml"/>
<sce:contract machine="gate" properties="guard_gate_properties.scxml"/>
<sce:discharge assume="POST-ENV-1" of="post" by="GATE-1" from="gate"/>
<sce:discharge assume="GATE-ENV-1" of="gate" by="POST-1" from="post"/>
```

The same properties document is judged over the product by an exploration that names a wire's most, which reads no
contract and no discharge: the two routes are two explorations of one set of properties, and each checks the other.

*What is judged.* Each member alone, by the judge of one machine, over the exploration the deployment's exploration
names for it: its contract's assumptions and guarantees, and after them each guarantee of the deployment's
properties that reads it. A guarantee of the deployment reads one machine by its name (`post.In('shut')`,
`previous(post.In('standing'))`) and may be of any form but `<sce:possible>`: judged alone a machine is given
every event its peers may send it, so a state it reaches alone it may not reach among them. A guarantee that reads
several machines is an `<sce:always>` that their guarantees imply, at every count the wires allow (D13, the
amendment of 2026-12-09), or an `<sce:recurs>` or an `<sce:leads-to>` that a guarantee of progress of one of them
implies with those (D18, the amendment of 2026-12-09), or an `<sce:step>` that they imply of each one's last
observation and the one before it (D19, the amendment of 2026-12-09).
Judged alone, a machine is given what its
peers send it by its own exploration, so an event a member sends it that its exploration gives none of is a
problem of the declaration. A fact a member says into a journal another follows (D5) is held to the same: the
follower's exploration names it, and one the follower takes by no transition is refused by name.

*What discharges what.* An assumption that is discharged is an `<sce:always>` of the event that comes: a safety
property of each input, which reads the event by its name. A guarantee that discharges it is an `<sce:always>` of
its machine over `sent('<destination>', '<event>')` alone: a safety property of the outputs of each macrostep,
that reads nothing else of the sender, since nothing else of it reaches the receiver. The discharge is the
implication *every set of sends the guarantee admits holds no event to the receiver the assumption excludes*, a
finite statement over the sender's sends that TLC decides in a module of its own (`<properties>Discharge`). It
stands where the implication holds, the guarantee holds as its machine was judged alone, and every macrostep of
that machine ends. An assumption a discharge names is held to every machine that sends its machine events, which
are the machines that bind it and the machines whose journal it follows: the sends that come to the receiver are
those to its name by the SCXML Event I/O Processor and, of a machine it follows, each fact said. For a
member no discharge names a guarantee of, the same module states that its document makes no send the assumption
excludes; a machine of the deployment that binds the receiver, or whose journal it follows, and is no member of
the exploration is read by nothing, and the assumption then does not stand. An `<sce:recurs>` named as the
assumption is discharged as D14 says (the amendment of 2026-12-09). Refused by name: a discharge of an
`<sce:recurs>` on a circle of discharges of progress (D14), a guarantee of another form than `<sce:always>` (an
`<sce:step>` says nothing of the first observation), one that reads a state, a `<data>`, `_event` or the data a
send carries. A change a member makes in a causal group whose view names another member comes to that member as an
event of the group, discharged over the group's promise as D17 says (the amendment of 2026-12-09). A send by a causal
binding is no event to the machine its route names but where the group's view names it, and a machine of the
deployment that is no member and makes changes in a group whose view names the receiver is read by nothing.

*The wire between a guarantee and an assumption.* The guarantee is of what was sent and the assumption of what
comes, and the wire's promise (D6) stands between them. An assumption of this kind says each event that comes is
among those allowed; a wire that reorders, drops or repeats what it holds brings no event that was not sent, so
the implication over what was sent carries to what comes over every wire that forges nothing, the weakest channel
of D6 among them, and the two bindings' promises are not read. A journal forges nothing either: an entry is a
fact its session said. An assumption of the order in which events come
compares what came of two events before the one now coming, and is discharged over a channel that keeps the order
sent and loses nothing, by the sender's guarantee of the order it sends in, read at each send (D16, the amendment of
2026-12-09): a wire whose binding declares `ordering: required` and `receipt: durable`, or the journal of a
machine the receiver follows where its pool takes every entry, or a route of a causal group (D17). One that an event
keeps coming needs
`receipt: durable` and the wire's fairness: over a wire that may
drop, *may not come* is part of what the receiver assumes, and D14 (the amendment of 2026-12-09) discharges it over
the channel's promise.
The events a member sends a machine are taken to come from the members alone, as the product takes them
(D7); what the assumption still excludes of the events its machine's exploration gives that no member sends is
named with the verdict as assumed of what is outside the deployment. An entry of an observed stream the machine
follows is among those, whatever member says an event of its name.

*What is said.* A guarantee of the deployment that its machine keeps alone, every discharge it rests on standing,
*holds of the deployment at every size of it*: no count of sessions and no most of a wire bounds it, since no
product was searched. What it rests on is its machine and, around each discharge of an assumption of a machine it
rests on, the machine whose guarantee discharges it. It holds within the bounds each of those machines was judged
alone within, each named with its machine, and a second line names the discharges and what those machines still
assume. Where a discharge it rests on does not stand it is not judged, the discharge and the reason named. Where
its machine breaks it alone it is not judged either: the run is one the machine's exploration gives and its peers
may not, so it is no run the deployment is known to have, and route (b) is what finds a violation. A discharge
that does not stand fails the judgement whether or not a guarantee rests on it.

*Not built.* The discharge as an obligation of the manifest of ADR 0169 D3 (`composition`), keyed by the two
documents and the binding: the judgement is run and reported, and not yet listed there. (An
assumption that reads what the machine sent, which a reply to a question needs, is built by counts of what crossed
the interface: D12; an `<sce:always>` over several machines by what their guarantees say of those counts: D13;
an `<sce:recurs>` or an `<sce:leads-to>` over several machines, through a guarantee of progress of one: D18;
an assumption that an event keeps coming, over the channel's promise: D14; an assumption of the order events come
in, over a channel that keeps it: D16; a change in a causal group, over the group's promise and after its past: D17;
an `<sce:step>` over several machines, over each one's observation before its last: D19; amendments of
2026-12-09.) The discharge as an obligation of the manifest of ADR 0169 D3 (`composition`), keyed by the two
documents and the binding, is built: D15, the amendment of 2026-12-09.

**(b) The product at a named cutoff, the cross-check.** D6 to D8. It needs no contract, so it is the first thing to
run on a pair of machines and the thing that shows a contract wrong. It proves nothing past its cutoff and does not
scale: the product of the consumer's 34 machines is not a search anyone runs. It is for the small sets that share one
conversation: the two requesters and the one holder of a key.

### D10. Why the verdicts are sound

A verdict of a machine judged alone is a statement about every behaviour of the open model within the exploration's
bounds. A behaviour of the machine in any deployment, projected on the machine, is a sequence of inputs, internal
steps and outputs. It is a behaviour of the open model if every input it is given is one `Arrive` can give, which
holds when the events its peers and its host send it are among the exploration's, with data among the values named:
the bound D3 names, together with the bounds on data ADR 0115 D15 already names. Outputs never restrict the
model (`Called` changes no variable a guard reads), so adding them removed no behaviour: a verdict of a machine
judged before it made outputs is the same verdict. A delayed output (D2) waits among the delayed sends, takes a
mark and a place of their capacity and is reached by a `<cancel>` of its id, as every lane's scheduler holds it
beside the session's own delayed sends; a model that refused it instead held no machine that makes one.

The product's verdict is sound for safety because each wire is the weakest channel its binding allows (D6), each
journal a member follows is what a reader of one may rely on and no more (D5), and each member is the module it is
alone: every behaviour of a deployment with those bindings, restricted to the members, within the counts, is a
behaviour of the product. An entry the follower has not taken yet stands for one not yet visible to it: `Take` is
an action of its own, so the journal's model gives the follower an entry at any moment after it was said and at no
moment before.

The product's verdict on progress is sound for the fairness it names (D6). A behaviour of a deployment with those
bindings in which no member is starved, each delayed send comes due, each wire with a durable receipt delivers
what it holds and each follower goes on reading is, restricted to the members, a fair behaviour of the product
while it is within the counts, and one that ends at a bound where it leaves them, of which a progress guarantee as
written says nothing. No fairness is given that a binding does not promise: a wire that may drop is owed no
delivery and the environment no arrival, so a guarantee that holds rests on neither. Weak fairness of the delivery
of the event held longest is implied by every held event coming to be delivered, in whatever order: the event held
longest stays so until it is delivered. A violation is a fair behaviour of the product, which a deployment with
those bindings may show: an event a wire with no receipt held or dropped is one such a channel may hold or drop.

The verdict by composition is sound by induction on the first assumption broken (Misra and Chandy; Abadi and
Lamport's `E` while-plus `M`). Suppose a behaviour of the deployment, each member within its own bounds, in which
some event that comes to a member `R` breaks an assumption every discharge of which stands, and take the first
such arrival. The event was sent by a member `S`, or said by it into a journal `R` follows, in a macrostep of `S`
before the arrival. Up to that macrostep
every event that came to `S` met the assumptions of `S` that are discharged, by the choice of the first, so that
prefix of `S` is a behaviour of `S` judged alone under its assumptions. An arrival changes no observation
(`PArrive` leaves `obs` as it is), so the guarantee of `S` cannot be broken by an arrival that breaks an
assumption before `S` has taken a step on it: it holds one step longer than the assumption, which is while-plus.
The macrostep ends, since every macrostep of `S` ends, so its observation is reached and holds the send; the
guarantee of `S` admits that observation, and the discharge says no observation it admits holds that event to
`R`. So no first such arrival exists, every discharged assumption holds throughout, and each member's behaviour in
the deployment is one of its behaviours alone under its assumptions, of which its verdicts speak. The circle is
allowed because both sides are safety properties; nothing here discharges progress. The assumptions that are not
discharged stay hypotheses of the verdict and are named with it.

### D11. A run of the code against a model that sends

A lane's trace port writes the calls of the host a step made and not the sends that left the session. A scenario a
verdict writes says what a lane's run says, so it says the host calls among `told.called` and leaves the sends
out; every lane replays it as before.

The judges of runs are held to the same rule (order step 4). The judge of a run trace compares a step's `called`
with the host calls among `told.called`, in the order told (`TraceHostCalls`, a fold that drops each `Send`); a
model whose `$call` has no `Send` is held to `told.called` whole, as before. A run seen from outside does see
sends (ADR 0190, D1), and its `send` observation is held to the next output of the step as a `call` is: shown
from the same list of what the step told, one at a time, a `Send` whose event, with its data, is the event seen.
The observed run format carries no destination, so the destination is not judged there; it is the model's, and
a property reads it (D4). A delayed send that comes due is hidden as before, but for the output it tells (D2),
which waits to be shown as a step's do. A `send` observation of a model that tells no send is still no behaviour
of it, refused at that observation with why (ADR 0190, D4).

## Consequences

- The largest group of the consumer's refusals has a translation, and each of its machines can be judged alone as
  soon as its other constructs are translated; what is shown alone is shown against peers that do anything.
- `$call` of a document that sends out of its session has one more alternative, so its generated modules change
  when it is regenerated. No document under `docs/formal` makes such a send, so no committed module changes for
  it.
- A delayed output (order step 7) adds a field to every send pending (`out`), which a flat module writes in each
  empty slot of its delayed sends, so every committed generated model is written again with it, and a properties
  module of a machine that sends out of its session observes a send that comes due at rest (D4).
- A verdict of a machine that makes an output may name one more bound. The fixtures that make none read as before.
- A model that tells sends has its runs judged (order step 4): a recorded run by the host calls among what each
  step told, an observed run's sends by the outputs. No committed declaration of runs names such a model yet,
  since no such document had a model before this record.
- A properties and an exploration document have two subjects. A reader that knows only `<sce:machine>` finds no
  `machine` in a document of a deployment (the field is absent from the AST, and `deployment` stands beside it),
  and the judges of one machine (`formal properties` given one, `formal paths`) refuse such a document by name.
- A run of a product is a search of several machines' interleavings, and each count the search may reach is a run
  of its own: a product's judgement costs several times a member's, which is why D9 keeps it for small sets.

## Alternatives rejected

- **A `sent` field of the effect record, beside `call`.** It is the same kind of thing as a call (ADR 0190, D4),
  it would change `Effects.tla` and `AppendixD.tla` and with them every committed model and every proof over
  them, and the order between a call and a send of one step would be lost.
- **A history of every send in the machine's model.** Unbounded, in every model, for a property few read. A
  history variable belongs to the module that needs it (D4), where its bound is the macrostep.
- **The peer's answer as a function of the request, inside the machine's model.** That is a model of the peer,
  written twice and trusted. Alone the peer is the environment; composed, it is its own model (D6).
- **Assuming that an event the exploration does not name never comes, and saying nothing.** It is how a model of a
  requester proves that it never times out. The bound is named (D3).
- **A new forge kind for a composition.** A deployment already says which machines there are and how they are bound;
  a second document saying it again would be a second source. What a judgement adds is properties and a cutoff,
  which are the two kinds ADR 0115 D15 made, with one more subject.
- **Only the product.** It does not scale to the application asked for. **Only assume-guarantee.** A contract no
  search ever contradicted is an untested model.
- **A lossless ordered wire by default.** It would prove properties no deployment that declares neither promise
  keeps.

## Order of work

1. This record. *(landed with it)*
2. D1 to D4, and D11's scenario: the open model of one `sce-static` machine, the weakest environment and its
   bound, the observation's `sent` and `sent()`. *(landed with it)*
3. D5: the journal send. *(landed with it)*
4. D11's judges of runs: a recorded run's `called` held to the host calls among `told.called`, and an observed
   `send` held to the next output, the outputs a delayed send tells when it comes due among them. *(landed)*
5. D6 to D8, route (b): the product of a deployment's machines, its two documents and their judge, for
   `<sce:always>`. *(landed with it)* Then route (a)'s discharge: a judge that reads each machine's properties
   and the discharges the deployment's properties name, and checks that the sender's guarantee implies the
   receiver's assumption of the event that comes. *(landed)* A guarantee of several machines, an `<sce:always>`
   their guarantees imply over the counts of what crossed each interface (D13). *(landed)* An assumption that an
   event keeps coming, discharged by the sender's guarantee that it keeps sending one and by the channel's promise,
   in no circle of discharges of progress (D14). *(landed)* An assumption of the order events come in, discharged by
   the sender's guarantee of the order it sends in, read at each send, over a channel that keeps the order sent and
   loses nothing (D16). *(landed)* The same over a causal group, after the past of each change (D17). *(landed)*
   An `<sce:recurs>` or an `<sce:leads-to>` of several machines, through a guarantee of progress of one of them
   with the guarantees of each (D18). *(landed)* An `<sce:step>` of several machines, over each one's observation
   before its last (D19). *(landed)* The obligation as a kind of ADR 0169 D3 (`composition`), keyed by the two
   documents and the binding (D15). *(landed)*
6. Progress over a product: the fairness a binding's promise gives a wire, and every form of a guarantee of a
   deployment (`<sce:step>`, `<sce:recurs>`, `<sce:leads-to>`, `<sce:possible>`). *(landed)* The journal's
   model (`JournalService.tla`) *(landed: the journal of a member another member follows, D5)* and the causal
   group's as members of a product (D6) *(landed: `CausalGroup.tla`, refined by `CausalLayer.tla`, the group a
   member reads a change of another in, `<sce:group most>`)*. A causal group by composition (D17), whose order
   D16 wrote the premises of (the changes of one maker in the order made, and the past of a change). *(landed)*
   The link's model (`LinkChannel.tla`) *(landed: the receive side of a link a member imports, the amendment of
   2026-12-09)*.
7. A delayed output: one pending list for every delayed send, whose due step tells the output where the send was
   made out of the session (D2), observed by the properties module where the machine is at rest (D4). It changes
   `$pending` and `Due` of the semantics modules, and with them every committed model. *(landed)* No machine of
   the consumer made such a send when it was taken (its five delayed sends are each to `#_internal`); it was
   taken with the rest of D2 so that no part of a `<send>` out of the session is left without a translation.
8. An output through a processor a build declares, with the declaration given to the model's reader (D2).
   *(landed)*
9. `targetexpr` over the destinations its `sce:targets` declare, and `eventexpr` over the names its expression
   writes or a text `<data>` the document writes only with such names can hold (D2). *(landed)*
10. A `<content>` that is one value (D2), in three parts, each landed on its own: *(landed)*
   - The observed run's `data`, of a `receive` and of a `send`, is one value (ADR 0190, the amendment of
     2026-12-09): the object of a record's fields where the model's type of the event's data is a record, as before,
     and otherwise the value that type reads, an integer, a boolean, a text, a byte string as an array of integers or
     the name of an enumeration's case. `null` is still no value. The schema, the reader and the judge take it; a
     value of another kind than the model's is no observation any behaviour makes, as before. *(landed)*
   - The run trace's `data`, of an event step and of a scenario's input, is one value in the saved form the same way
     (ADR 0156, D17, the amendment of 2026-12-09), and the format keeps version 3: a run written before reads as it
     did. The judge of runs, the writer of scenarios and the readers of the form read and write it by the type of the
     event's data. *(landed)*
   - The model carries the value (D2), and the list of the events whose data a run trace says
     (`events_with_data`) names each event the document sends as one value. Every lane's trace port says the data
     of such an event as the JSON its delivery carried, which is the value as it is, and every lane's replay of a
     scenario gives an input's data as the JSON it is, so no lane's writer or reader changes; the generated table of
     the traced events moves in each document that sends one value, and the committed trees are regenerated with it.
     The kinds are those whose wire form is their saved form (D2), which every kind the model carries as one value
     is: a 64-bit integer crosses as the text of its digits and a byte string as the Latin-1 text of its bytes in
     every lane. A byte string and an integer wider than 32 bits were first refused, on the belief that a lane
     carried a wide integer as a number and that the saved form of a byte string was an array. Neither held: every
     lane's wire spells the first as text, and every lane's saved state writes the second as its Latin-1 text, so
     what parted was the writer of scenarios, which wrote an array (ADR 0156, the amendment of 2026-12-09). It
     writes the text, and both kinds are carried. *(landed)*
11. A family of sessions (the amendment of 2026-12-09), in four parts, each landed on its own:
   - (a) S1 to S8: a keyed pool and an open machine as a family in the product, the sessions copies of the member's
     module, a pool's events given by their key, an open machine's instances opened by the environment, a wire from
     each session and a guarantee stated of each. *(landed)*
   - (b) A `targetexpr` over the instances of an open machine (`mesh://<machine>/{instance}`, ADR 0113, D2): each
     instance opened under an id, the ids the values the exploration names for the family, and a send to the text
     the sender computes taken by the instance that stands under it, or failing as the runtime fails it where none
     does (`error.communication`). *(S13 to S19; landed)*
   - (c) A target that names a session by its id (`#_scxml_<id>`, `sce://scxml/<id>`), written or among the
     `sce:targets` (S9 to S12): the session's id chosen once as it starts, among the ids its targets name and one
     no target names, a send to it the session's own and a send to any other id failing as the runtime fails it
     (`error.communication`). There is no route by a session's id between the members of a deployment, and the
     product makes none. *(S9 to S12; landed)*
   - (d) A child session an `<invoke>` of a SCXML document starts, inside its parent's model (D6): the child's
     document a copy for each `<invoke>` element, which holds at most one child at once, started when its state is
     entered and cancelled when it is left; `#_<invokeid>` taken to the copy, the child's `#_parent` to the parent,
     its end the parent's `done.invoke.<id>`. A document that invokes itself, at any depth, has no finite family and
     is refused by name. *(S20 to S28; landed)*
12. Left, for a reason of its own:
   - An assumption that reads what the machine sent (D3), by counts of what crossed the interface, and its discharge
     (D12, the amendment of 2026-12-09). *(landed)* An `<sce:always>` over several machines by composition (D13,
     the amendment of 2026-12-09). *(landed)* An `<sce:recurs>` or an `<sce:leads-to>` over several machines (D18,
     the amendment of 2026-12-09). *(landed)* An `<sce:step>` of several machines (D19, the amendment of
     2026-12-09). *(landed)*

## Amended: a family of sessions (2026-12-09)

D6 held a machine that runs as more than one session as one session of it, and left a target that names one session
of many, and a child session an `<invoke>` starts, without a translation (order step 11). This amendment gives the
product a family of sessions, by the textbook's construction: a finite set of sessions, each an indexed copy of one
model, the sessions that stand a subset of the set that grows as one starts, and a target read by a function from
what it names to an index (Lamport, *Specifying Systems*, section 4.4 and chapter 10, a parameterized instance; Ip
and Dill 1996, symmetry).

- **S1. A family is finite, and its size is the exploration's.** `<sce:member machine exploration sessions>` names
  how many sessions of the machine the product holds. Of a keyed pool it is the most keys a search gives a session:
  the pool's `max_live` bounds what it holds in memory, not its keys, since a session it saves and drops comes back
  as it was on the next input of its key (ADR 0109, D1). Of an open machine it is the most instances that stand at
  once, at most the `max_instances` its deployment declares. `sessions` written of a machine that runs as one
  session, of more than one for a pool keyed by nothing (`key_from: none`, which keeps one session), or of more
  than `max_instances`, is a problem of the declaration. A member whose `sessions` is not written is held as the one
  session of D6, which takes every input, and the verdict names that bound as before.
- **S2. Each session is an indexed copy of the member's module.** The product instantiates the member's module once
  for each index of its family, over variables of its own (`M<n> == INSTANCE ... WITH`), which is the
  parameterized instance `M(i)` over `1..N` written out for each `i`. It is written out because TLC assigns a
  primed variable only whole: an instance over `v[i]` would have each step of the copy write `v'[i]`, which TLC
  cannot step. The behaviours are the same.
- **S3. A session starts and ends as a change of the family's subset.** Every copy starts at its module's initial
  state, dormant; `f<k>`, a function from the family's indices to `<<>>` or `<<key>>`, says which stand and for
  what. A dormant copy takes no step and is given nothing. A session opens at the least dormant index: the dormant
  copies are alike, so the least is the canonical member of each set of states that differ by a renaming of the
  indices, a reduction by symmetry that keeps every behaviour up to such a renaming. A session whose interpreter has
  ended (`phase = "end"`) serves no more, and the next input of its key opens another, as a pool drops a session
  that ended.
- **S4. A target is read by a function from what it names to an index.** A pool keyed by a field of the data
  (`key_from: data.<field>`) gives an event to the session that serves the field's value, and where none does opens
  one for it; keyed by the client, by the name of the machine whose session sent it, the link every session of
  that machine sends over, and an event from outside under the empty key. Every event that comes to a pool keyed by
  a field carries the field, of one kind in every event, or the declaration has a problem. An instance of an open machine is opened by the environment, and an event from outside comes to an instance
  that stands. An input that would open a session where none is dormant ends the search (`WithinSessions`), and
  the verdict names the most sessions of the family as a bound it reached. A send to `#R` where `R` is an open
  machine names no instance, and is refused by name, as `generate` refuses it (ADR 0113, D2); an instance is reached
  by the route of its origin (S17, S18).
- **S5. Each session is a sender of its own.** A wire runs from each session of a family, and what its binding
  promises is promised of each.
- **S6. A guarantee is stated of every session of a family it reads.** A guarantee whose conditions read members
  held as families is stated once for each choice of a session of each, the copies alike, and holds as the
  conjunction of the statements; a possibility (`<sce:possible>`) holds as their disjunction, a state one of the
  sessions can come to. A dormant session is owed no step, so the fairness of its interpreter holds while it is
  dormant.
- **S7. TLC's `SYMMETRY` is not used.** It permutes the model values of a constant, and the sessions are copies of
  variables: a reduction by it would need the family held as a function over a set of model values, which S2
  rules out. S3's least dormant index is the reduction instead. A product is judged by TLC (ADR 0156, D17), and
  Apalache, which reads no `SYMMETRY`, judges none, so nothing is assumed of it.
- **S8. A journal is kept by one session.** A pool keyed by a field that follows a journal takes each entry into the
  session of the entry's key, as S4 gives it an event; a family keyed otherwise reads no key from an entry and is
  refused by name. A journal kept by a family of more than one session is refused by name until the product
  instantiates `JournalService.tla` with a stream for each session.

- **S9. There is no route by a session's id between the members of a deployment, and the product makes none.**
  Every lane's SCXML Event I/O Processor reads `#_scxml_<id>` and `sce://scxml/<id>` by one table: the empty id
  and the session's own id are its own external queue, the id of the session that invoked it is its parent, the id
  of a child it invoked that still runs is that child, and any other id is `error.communication`. A member of a
  deployment is a root session: it has no parent, and a child it invokes is inside its own model (S20); the members
  reach each other by name (`#<peer>`) over the wires D6 composes, never by a session's id. So the product adds no
  path the runtime does not have: a member's send to a session's id is judged inside the member's own model,
  alone or as a copy in a product, and a member that names another member's session by its id fails as the
  runtime fails it.
- **S10. A session's id is chosen once, as it starts.** The runtime gives a session the id its host gives, or one it
  draws, the text of a version 4 UUID. Which, the document does not say, so the model chooses it as the session
  starts, as it chooses a value the deployment supplies (ADR 0109, D12): one of the non-empty ids the document's
  session targets name (each written `#_scxml_<id>`, and each such value among the `sce:targets`, a location
  decoded), or one more, an id none of them names. That one is written in the shape of a drawn id
  (`00000000-0000-4000-8000-000000000000`) and moved, its last group counted up, until it is none of the named ids,
  so no target the document writes is it. The choice is held under a field of the model's own,
  `_x_sessionid`, which no `<data>` may take, as a text: the sequence of its code points, the one representation
  in which the model compares every text a `targetexpr` computes with the values it may take. A document that
  names no non-empty id holds no such field, and its model is the one it was.
- **S11. A send to a session's id is a send to the session itself, or fails.** The empty id (`#_scxml_`) is the
  session's own external queue, at once or when the delay is over, as a send of no target. A non-empty id is that,
  where the id chosen is it, and otherwise raises `error.communication` on the internal queue where the document
  declares the event, sends nothing and ends the block, judged before the event's data is read, as a computed
  target that is none of its values is (D2). A location is the id its percent-decoding to UTF-8 spells: an
  `sce://scxml/` with nothing after it addresses no session and is refused as a target the processor cannot
  address; one whose escapes are not each `%` and two hex digits, or whose bytes are no UTF-8 text, is refused by
  name, `a session's location that decodes to no text`.
- **S12. A run says no session's id.** No lane's run trace and no observed run names the id a session ran under. A
  recorded run's datamodel is the document's variables in the saved form (ADR 0156, D17), so the judge holds the
  model's datamodel to it over the fields the saved form has, and leaves the fields of the model's own to the model:
  the session's id, the turn's instant (ADR 0172, D3) and what a lift reads (ADR 0163, D15). The judge wrote the datamodel
  a run said against the model's whole record before, of which a run of a document whose model holds the instant
  or a lift's choice says no value. A scenario written from a behaviour (D11) gives
  no session's id, and a lane's session then runs under one it draws, the id no target names: a behaviour in which
  the session has an id a target names is no run a lane replays, and is refused as one in which a lift took the
  model's choice is (ADR 0163, D15).

## Amended: the origin of an event, and a send to an instance of an open machine (2026-12-09)

Order step 11 (b). A document of an open machine's peer answers an instance at the origin its event carried, `<send
targetexpr="_event.origin" sce:targets="mesh://<machine>/{instance}">` (ADR 0113, D2), so the model holds what
§scxml-5.10.1 calls the event's origin where it is read, and the product takes a send to an instance to the copy that
stands under its id. This amendment also amends `schemas/sce-forge-ext.xsd` (`<sce:origin>` under an exploration's
`<sce:event>`), `apis/forge-ast.v1.schema.json` (an exploration's `origins`), `docs/SCE_ACCEPTED_SUBSET.md` and
`docs/formal/README.md`. No semantics module changes: Appendix D reads an event by its tag alone.

- **S13. An event carries its origin where it can be read.** The event of such a model is the variant of its name
  whose value is the record `[data |-> D, origin |-> O]`: `D` its data, as the variant carried it before, and `O`
  a text, the sequence of the code points of its origin, empty where it has none. A model carries the origin where
  its document reads `_event.origin`, and in every member of a product that holds an open machine, so that an event
  on a wire is of one shape at both ends. Any other model is the one it was, byte for byte: an origin no expression
  reads changes nothing a property, a run or a step can tell.
- **S14. Each event's origin is the one the runtime gives it.** The runtime that runs a `sce-static` document that
  reads `_event.origin`, and that serves an open machine, is the Rust host core alone (ADR 0113, D7), so the origins
  are its own:
  - an event raised, sent to `#_internal`, or given by the platform (`done.state.<id>`, `error.execution`,
    `error.communication`, the answers of a seam's call, `done.invoke.<id>`): none, the empty text
    (`backends/rust/runtime/src/engine.rs`, `send_to_target`, the internal queue's arm);
  - an event the session sends to its own external queue, at once or when its delay is over: `sce://scxml/` and the
    session's id percent-encoded (RFC 3986, its unreserved characters as they stand and every other byte `%` with two
    upper-case hex digits; `scxml_origin`, `backends/rust/runtime/src/helpers/io_processors.rs` line 80), the id
    the model chose as the session started (S10) where it holds one, and otherwise the id no target names;
  - an event from outside: one of the origins the exploration names for it, `<sce:origin>` under its `<sce:event>`,
    each with each value of its data. A model whose document reads `_event.origin` refuses an event from outside
    whose `<sce:event>` names no origin, `an event from outside whose origin the exploration names none of`:
    an origin is a value the environment gives, and the judge names no value for it. A member whose document does
    not read it gives such an event the empty origin, which nothing in it reads;
  - in a product, an event off a wire: its sender's address, `mesh://<machine>` for a session of a machine that is
    one or a pool, and `mesh://<machine>/<id>` for an instance of an open machine (`mesh_event_metadata`,
    `backends/rust/runtime/src/host_processor.rs` line 335, of the envelope's source and instance);
  - in a product, an entry of a journal: `journal://<machine>/<key>/<position>`, the position numbered over every
    journal the store holds, which the product does not hold. A follower whose document reads `_event.origin` is
    refused by name, `the origin of an entry of a journal, whose position the store numbers over every journal it
    holds`; any other follower takes the entry with the empty origin.
- **S15. `_event.origin` reads the origin of the event being processed**, a text compared and stored as any text is;
  where no event is being processed (`NoEvent`, an `<onentry>` of the first configuration) it is empty.
- **S16. An instance's id is the text of its index.** An instance id is opaque, compared for equality alone, neither a
  key nor a person (ADR 0113, D1), and the instances of a family are copies alike that open at the least dormant
  index (S3). So the instance at index `j` stands under the decimal text of `j`, and its origin is
  `mesh://<machine>/<j>`: the reduction by symmetry S3 makes, applied to the ids.
- **S17. A `targetexpr` over the route of an open machine's instances.** A value the expression computes takes the
  route `mesh://<machine>/{instance}` where it is `mesh://<machine>/` and an instance id after it, 1 to 64 of
  `A-Z a-z 0-9 . _ -`, as the Rust core reads an origin (`origin_instance`,
  `backends/rust/runtime/src/helpers/send.rs` line 175), tried in the order the values are declared. Since the
  amendment of ADR 0116 of 2026-12-28 the address of an instance may also say for whom it was given, `;for=nobody` or
  `;for=` and a person's tag after the id: such a text takes the route too, and the output names the id alone. Whom it
  reaches there is judged by the server and is no part of the model. Such a send is
  the output `Variant("SendInstance", [machine |-> "<machine>", instance |-> <the id>, event |-> e])`, the id as
  its code points, of the type `$call`, which gains `SendInstance({machine: Str, instance: Seq(Int), event:
  $event})` exactly where the document makes one; the document's sends name it `to` the route as written. Judged
  alone the output is its environment's, as every output is (D3). A processor of the host's reads its target itself,
  and a route of instances among the values of its `targetexpr` stays refused.
- **S18. In a product, a send to an instance is taken by the instance that stands under its id.** The Rust router binds
  the name of an instance of an open machine under its machine's configuration while fewer than `max_instances` are
  bound (`bind`, `backends/rust/mesh/src/router.rs` lines 551 to 572); a send whose name it cannot bind raises
  `transportUnavailable` (`send`, the same file, lines 1325 to 1331), which the endpoint hands the engine as the
  event `error.communication` (`raise`, `backends/rust/mesh/src/endpoint.rs` lines 1202 to 1213), an external
  event whose origin is the sender's own machine. So, for a send to the id `<j>`:
  - an instance at index `j` that the environment opened and that has not ended takes it, over the wire from the
    sender's session to the family, with the sender's origin (S14);
  - an instance that opened and ended is still bound, and the router holds the event for a link no session reads:
    the product drops it;
  - an id no opened instance stands under is bound while the router has room, and held for an instance that may never
    come: the product drops it. Where the family holds `max_instances` sessions and none is dormant, the router has
    no room: the sender is given `error.communication`, with the origin `mesh://<the sender's machine>`, on its
    external queue as the delivery is made, as the endpoint raises it there. Its document declares that event,
    which the parser names among the events of every document that computes a target, and a configuration that
    takes no transition on it discards it, as the runtime does.

  An id the router binds for a send is a place among its `max_instances` that the product does not count, so a
  verdict of a product in which a member sends to an instance names the bound `the instances the router binds are
  the ones the product opens`.
- **S19. A run says no origin.** Neither a run trace nor an observed run says an event's origin. The judge of a run
  holds each event a step took, and each event an observation saw, to the model's over its name and its data, and
  leaves its origin to the model, as it leaves the session's id (S12): the module of the run compares the model's
  event with its origin cleared. The model gives an event from outside only the origins its exploration names, so a
  run is accepted only by a behaviour in which each such event came from one of them. A scenario written from a
  behaviour gives its inputs no origin, and a lane's replay gives each the empty one (`deliver_by_name` of a sender
  that is none): a behaviour in which an input came with another origin is no run a lane replays, and is refused as
  one in which the session has an id a target names is (S12).

## Amended: a child session inside its parent's model (2026-12-09)

Order step 11 (d). D6 left a child session an `<invoke>` starts out of the product, as part of its parent's model, and
the model of a document that invokes a child refused the `<invoke>`. The runtime drives a child within its parent's
step (docs/adr/0045): it starts the child as the macrostep that entered the invoking state ends, hands it an event
sent to it as the send is made, and lets it run until it is settled before the send returns, so that what the child
sent `#_parent` and its end are on the parent's external queue when the drive returns. This amendment gives the
parent's model its children by the textbook's composition, each child a copy of its document's model over variables
of its own (Lamport, *Specifying Systems*, chapter 10), with the order the runtime gives their steps. It also amends
`docs/SCE_ACCEPTED_SUBSET.md` and `docs/formal/README.md`. No semantics module changes: Appendix D's `Invokers` and
`CanInvoke` are the moment a state starts what it invokes, and its `OnExit` lists a state's blocks in order.

- **S20. A child is a copy of its document, one for each `<invoke>`.** The properties module of a machine whose
  document invokes a child holds each `<invoke>` of a SCXML document as a copy of that document's flat module,
  `C<n> == INSTANCE ... WITH` over the variables `c<n>_...`, numbered in pre-order over the tree of invocations:
  each `<invoke>` of the machine's document in document order, each followed by the copies its own document's
  `<invoke>`s make. A copy holds at most one session at once, as the runtime's slot of the `<invoke>` does:
  started where its state starts what it invokes, and reset to its start where its state exits. A document that is
  on the path from the machine to a copy invokes itself, and its tree of sessions is infinite: it is refused by
  name, `a document that invokes itself, whose sessions are no finite family`. The machine's own session is the
  one it was, of which a property, an observation and a scenario say what they said; a copy is said by none.

  *Amended 2027-01-02.* No copy started. The states that invoke were written twice: the table `Invokers` held those
  that call a seam and those that start a child, and the flat module's entries, which put a state among the ones left
  to invoke, asked for the first alone. So the machine's `Call` was never enabled for a child, every send to it raised
  `error.communication`, and a verdict was of a machine whose children were never there. One function answers both now
  (`ModelTables::invokes`). The fixture's `teller_desk.scxml` showed it: its `TELLER-2`, which holds only where the
  child starts and answers, was found violated. A property that holds whether or not a child starts shows nothing of
  one, so a pair that judges a composition states one that does not.
- **S21. What is composed.** An `<invoke>` of the SCXML processor that names a document beside the invoking one by
  its `src` and writes its `id`. Each other part of one is refused by name: `srcexpr` and `typeexpr`, a child
  written in `<content>` or taken from the standard library, `<param>` and `namelist` (values handed to the
  child), `autoforward`, `<finalize>`, `idlocation` and an id the platform makes, and two `<invoke>`s of one id
  in one document. A child is given nothing from outside, so its document is refused by name where its model
  chooses a value the environment gives (a value the deployment supplies, an input of the host's, the instant, what
  a lift reads, a session's id), calls a seam or the host, sends out of its session to any target but `#_parent`
  and a child of its own, says a fact into a journal, or is written against a feature model; and an event's origin
  read by a child, or by a document that invokes one, is refused by name.

  *Amended 2027-01-02.* A `targetexpr` is a choice among its `sce:targets` (D2), and each is the target it would be if
  written: `targetexpr="'#_parent'" sce:targets="#_parent"` is composed as `target="#_parent"` is, and a set that holds
  a target out of the family too is refused for that one. It was refused before, though the child's own model already
  held the output, because the parent's table of names was read from written targets alone. A document has a reason to
  compute it: one that writes `target="#_parent"` is generated as a machine that is only ever invoked, and one that
  declares it is also a host's to start. The names are read by the one function that reads where a send may go
  (`routes_of`, `document_model.rs`), so the two readings cannot part again. An event to `#_parent` whose name an
  `eventexpr` computes stays refused by name, as one to a child is: the parent's table of names holds the events its
  children name. The fixture's `teller_desk.scxml` and its child `teller_kid.scxml` are judged under TLC to hold.

  *Amended 2027-01-02.* A `<param>` whose `expr` is a literal (a number, after its sign or not, a text, a boolean,
  `null`) is composed. What an `<invoke>` hands its child is the initial value of the child's top-level `<data>` of
  that name (ADR 0098), and a literal is the same value in both documents and at every start, so the copy is of the
  child's document with that `<data>` starting at it (`start_with`, `properties/children.rs`): a `<data>` after it
  that reads it reads the value handed, and two `<invoke>`s of one document are two copies that start apart. A value
  the parent computes stays refused by name (`CHILD_HANDED`): one of its places, by `expr`, `location` or
  `namelist`, is read as the child starts, which the hand-off of a start would have to carry and the copy's start to
  read, and no document asks it yet. The fixture's `hall.scxml` starts `hall_clerk.scxml` twice, handing each its
  own values, and is judged under TLC to hold.
  *Amended 2027-01-02 by ADR 0261.* A child the `<invoke>` names in the standard library is the document of that name
  (D2 there). A child that sends to a peer is composed where its machine is judged alone (D3): the send is an output
  of the copy, and each event the child takes that its parent does not send it is a bound of every verdict that
  holds, since a peer may send it. In a product and a composition it stays refused by name.
- **S22. Whether a child runs is its parent's to hold.** The runtime's `#_<invokeid>` reaches a child that started
  and has not reached its final state (`is_invocation_running`). The model holds that under a field of the model's
  own for each `<invoke>` the document composes, `_x_invoked_<k>`, `k` its place among them from 1, a boolean no
  `<data>` may take and no run says (S12): set as the child starts, cleared as the child's session ends, and
  cleared by a block of the model's own that the state's `OnExit` lists after its `<onexit>`s, where Appendix D's
  exitStates cancels what the state invokes; the hand-off of the child's start sets it. A send to `#_<id>` with
  no delay reads it: where it holds, the send is the output to the target as written, which the composition hands
  the child (S23); where it does not, the send raises `error.communication` where the document declares the event
  and ends the block, as the runtime's send to an invocation that is not running does. A delayed send to a child
  is the output as it comes due, whether or not the child runs then, which the hand-off reads (S25).
- **S23. A child takes its steps inside the step that drives it.** Each step of a session that starts a child or
  sends one an event puts the hand-offs it made on `handing`, the hand-offs pending, at its front, in the order
  the step made them. A hand-off is made only where no session below its maker works; a session takes a step, and
  a delayed send of its comes due, only where no hand-off of it or of a session below it is pending and no session
  below it works. A session works where it was started and is not settled (Appendix D's `Settled`), which a session
  started and yet to take its first step is not. So each child takes what it is handed and runs until it is settled
  before the session that handed it goes on, and the children one step hands an event or a start take their turns
  in the order the step made them, as the runtime's drive does. An event from outside joins the machine's external
  queue at any moment, as it does with no child (ADR 0115, D15), but where the environment waits, which waits for
  every session to settle.
- **S24. What a child sends its parent, its end and its cancel.** What a child sends `#_parent` joins its parent's
  external queue at the child's step, in the order sent, and a delayed one when it comes due; the step in which the
  child's session ends (Appendix D's phase `end`) puts `done.invoke.<id>` after them, with no data, and clears the
  parent's field. Where the state exits, the copy and every copy below it are reset to their start and nothing is
  raised: the runtime stops the child and drops what it sent while stopping undrained (`invoke_cancel.rs.jinja2`,
  W3C test 252). Two orders the runtime gives are within a step of the model, which is taken whole, and a document
  that relies on either is refused by name: a send with no delay to a child from an `<onexit>`, which the runtime
  delivers before the child is cancelled or not as the states exit in order; and a document that sends to a child
  and, with no delay, to its own external queue, where the runtime puts the child's answers before the sends its
  block makes after the hand-off and the model puts a step's own sends there as the step ends.
- **S25. A hand-off that finds its child ended.** A delayed send to a child that comes due after the child ended
  raises `error.communication` on the sender's internal queue where its document declares the event, as the
  runtime's delivery of a send whose delay is over does (`deliver_routed`). An immediate send whose child a
  hand-off the same step made before it ended raised `error.communication` in the runtime as its block ran, and
  ended the block, which the step, taken whole, did not: such a hand-off is withheld (`WithinHandOffs`), and a
  verdict whose search reaches one names the bound `hand-off-withheld`.
- **S26. Progress.** A copy's steps, its calls and the hand-offs are each weakly fair, as the interpreter's steps
  are; each copy's delayed sends come due as the machine's do (its own `TimeGoesOn`); and the machine is owed a
  step only where one is enabled and no session below it works or waits for a hand-off. A behaviour that ends at a
  withheld hand-off judges nothing of a progress property, as one that ends at the cut of TLC's integers does.
- **S27. Where the copies are read.** In a product, a member's module holds its children, and the product takes a
  step inside it (`PInside`) as a step of the member that puts nothing on a wire, fair as the member's own steps.
  A scenario written from a behaviour (D11) says the machine's steps and leaves its children's to the lane, which
  drives them as the model does; a behaviour in which a child's delayed send came due is no run a lane replays,
  since a scenario gives no child a moment, and is refused as one in which the session has an id a target names is
  (S12). Every other model of one document, the one `sce-codegen model` writes and those a recorded or an observed
  run is judged against, holds no child, and refuses an `<invoke>` as it did.
- **S28. A child's run belongs to the step that drives it, and whether it ends is judged as the machine's macrostep
  is.** The runtime's drive returns from a step only where each child it handed something has settled (S23). So a
  child whose macrostep never ends, by eventless or internal transitions that never stop or by events it sends
  itself without end, holds its parent where it is, as the runtime is held. The model says so where it judges every
  machine. The machine rests (`MacrostepsEnd`), and settles again under the environment that waits
  (`SettlesAgain`), only where it does and `Clear` holds: no session below it works and no hand-off waits. A search
  that finds a behaviour in which a child never settles again finds `MacrostepsEnd` violated. Whether a macrostep
  ends is what the search decides of the machine's own (ADR 0115, D15), on the same finite model, and a child's is
  decided with it; a rule that refused such a document from its text would refuse loops that end by their data, or
  pass ones that do not. Nor does the machine go on beside a child that works. The specification lets an invoked
  session run beside its parent, and the runtime runs it inside the parent's step. A parent that went on would take
  steps no lane takes, and the property would hold of a machine whose runtime never returns. A child that waits for
  an event and never reaches its final state is settled, and holds nothing up.

## Sources

- N. Lynch and M. Tuttle, "An Introduction to Input/Output Automata", CWI Quarterly 2(3), 1989.
- J. Misra and K. M. Chandy, "Proofs of Networks of Processes", IEEE TSE 7(4), 1981.
- M. Abadi and L. Lamport, "Conjoining Specifications", ACM TOPLAS 17(3), 1995; "The Existence of Refinement
  Mappings", TCS 82(2), 1991.
- L. Lamport, "Specifying Systems", 2002, chapter 10 (composing specifications).
- ADR 0115 D15, ADR 0156 D6, D8 and D17, ADR 0190 D4, ADR 0114 D1, ADR 0169 D3.

## Amendment, 2026-12-09: a link a member imports is composed into the product

A machine that imports a link (ADR 0111, D1) is told by the link's host of each instance it opens, of each frame an
instance hands on, as the event of its row or as a refusal, and of each close. Judged alone, each of these is an
event from outside under its exploration's names, in any order: a row of an instance after its `closed`, or before
any open, is a run of the machine's environment that no host makes, and a property broken only by such a run is
broken of no deployment. What a host may post, and in what order, is `docs/formal/LinkChannel.tla`'s, whose receive
side (`Deliver`, `NoRowAfterClosed`, `NoCloseByRefusal`, `NothingAfterLost`) states it as of this date. A violation of a product was
said by TLC's account alone, which names actions and variables and no line of a document.

- **One instance of the link's model for each import.** For each `<sce:import kind="link">` of a member whose link
  names an `<sce:opened>`, the product holds the link as an instance of `LinkChannel.tla`
  (`K<n> == INSTANCE LinkChannel WITH ...`, over variables `k<n>_...`), as it holds a journal a member follows
  as one of `JournalService.tla` (D5). The module is compiled into the generator as that one is, and the judge
  stages it beside the product's. A link that names no `<sce:opened>` enters an instance only by a dial, and the
  model of a machine runs one session and refuses every `<invoke>` that calls no seam, a dial among them; its
  events stay the member's environment's.
- **What the host posts is the member's `Arrive`.** Each action below is one step of the link's model and the
  member's `Arrive` of the event that step posts, and nothing else of the product moves:
  - `Open<n>`: `HostOpen`, or `HostAccept` on one of its listeners where the link names them, and the arrival
    of the link's `opened` event;
  - `Hear<n>Row<r>`: `Deliver` of a frame as the event of the link's `r`-th row, and its arrival while the
    instance is open; a frame of an instance that is closed is discarded and arrives nowhere;
  - `Refuse<n>`, where the link declares `<sce:refused>`: `Deliver` of a refusal, and the arrival of its event;
    of a link whose framer's header can be refused, the refusal of a header too, which says the instance closes
    and after which the link hands on nothing more of it, the close itself the host's (`End<n>`);
  - `End<n>`: `HostClose` for the peer or the host, and the arrival of the link's `closed` event.

  The events are those the build reads from the import (`LinkKind`, its rows typed by
  `crate::forge::link_rows::type_rows`, in the order the rows first name them), so the product names no event of a
  link the build does not, and reads no row of the link document again.
- **The data are the exploration's.** Each event a link posts arrives with a value the member's exploration names
  for it, as an event of the environment does (D7). The handle an `opened` record or a row carries is such a
  value, not the instance's own: the link's model keeps which instance each post is of, and a machine that tells
  its instances apart by their handles is judged as though each handle the exploration names could be any
  instance's. An event of a link that no transition of the member takes is posted to no one in the product, as the
  exploration, which names only events the machine takes (ADR 0115, D15), gives it to no one alone; one a
  transition takes that the exploration names no value for is a problem of the declaration, since no data are
  assumed.
- **The engine's two promises are parts of the product.** `DiscardStale` (a frame of an instance no longer held
  is discarded) and `LostStops` (a stream that lost where its frames start hands on nothing more) are constants
  of the product's module, which every run of the judge gives `TRUE`. A configuration that gives one `FALSE` is
  the product without that promise, which is how a test shows the run the promise rules out.
- **Whether a refusal closes is the link's.** `RefusalKeepsOpen` is no promise but a fact of each link, given to
  its instance from the import: `FALSE` where the link frames a stream by its framer's header and a header can be
  refused (`LinkKind::refusal_closes`, read from the framer as the link's own generation reads it), since its
  generated link then hands on the refusal of a header with `closes` true and reads nothing more of the stream
  (`refuse_lost`, `refuse_short` and `is_lost` in Rust, `_refuse_header` and `deframe.lost` in C11), for the
  host to close the instance; `TRUE` for a link of datagrams and for a stream whose header refuses none, whose
  refusal has no `closes`. Given `TRUE` for every link, the product would hold no stream that loses its boundary;
  given `FALSE` for every link, it would hold refusals that close where the link's never do.
- **The cutoff is the member's.** An instance's open is an arrival at the member, and so is each frame posted,
  so the member's `most` (D7) bounds both: the link is given as many instances as the fewer of its capacity and
  that `most`, and each instance hands on at most `most` frames. A frame of a closed instance, discarded, moves
  nothing but the link's count of frames, so no behaviour within the `most` is cut. No count of its own is named.
- **What is left out.** The machine's claim of a handle (`Claim`, `Unclaim`) is not composed: an instance no
  transition claims is closed as unclaimed, and that close arrives as a `closed` with data the exploration names,
  which `End<n>` gives already. The transmit side (`<send type="sce:link">`, ADR 0111, D3) stays an output of
  the product, and a restore (ADR 0115, D4) is in no product.
- **Progress.** The host of a link is owed nothing, as the environment is: it need never open, hand on or close,
  and the judgement names it so.
- **A violation is placed in the documents.** The run TLC reports of a product is read back step by step
  (`Product::placed`): a step of a member at the lines of the transitions it took (its `told.fired`, each row the
  line its `<transition>` is written on in the member's document), a step of a link at the line of the
  `<sce:import>` that brings the link in, with the event it posted or why it posted none, and every other step by
  its member alone. The verdict says it before TLC's account, which it keeps.

## Amendment, 2026-12-09: an assumption that reads what the machine sent (D12)

- Requested by: order step 11. A machine that asks a peer and waits for the answer assumes the answer comes only to
  a question, once each. D3 refused that assumption, since it reads the machine, and the discharge of D9 reads an
  assumption of the one event that comes. The number D12 is this record's own, and no decision of ADR 0213.
- **D12. An assumption ties what comes to what the machine sent by counts of what crossed the interface, and a
  guarantee that discharges it bounds what its machine sent by what had come to it.** In the condition of an
  `<sce:always>`:
  - `cameCount('<event>')` is the number of events of that name that came to the machine: in an assumption, those
    before the event now coming; in a guarantee, those that had come when the macrostep observed began, the event it
    took among them;
  - `sentCount('<destination>', '<event>')` is the number of sends of that event the machine made so far to that
    destination, named as `sent()` names it (D4).

  The properties module holds them in three history variables, `sentSoFar`, `cameSoFar` and `cameBefore`. Each step
  of the interpreter counts the sends it tells and, where it begins a macrostep, keeps what had come by then; a send
  coming due counts what it tells; an arrival is counted after the assumptions read what came before it. Like the
  observations, they take every step and refuse none.
- The form. A count is compared, by `<`, `<=`, `>`, `>=`, `===`, `!==`, `==` or `!=`, with a count of the other side
  of the interface, each the whole of its side. Each other use is refused by what is wrong with it: a count
  compared with anything else or with one of its own side; one in any form but `<sce:always>`; one under
  `<sce:arrival when="settled"/>`, which counts no arrivals; one in a map or a constant of a refinement or inside
  `previous()`; `sentCount()` of a send the machine never makes. `sent()` in an assumption is still refused (D3):
  what the last observation says is the machine's, and the counts are the interface's.
- Why the search stays finite. What came is at most the most events that come (`PropMaxOutside`), and a count of
  what was sent is held at `PropMaxOutside + 1` once past it. Every comparison is with a count of what came, so it
  reads as it would of the count unheld, and a machine that keeps sending while nothing comes has a finite search,
  as it had.
- The discharge, route (a) of D9. A guarantee that discharges an assumption over counts bounds what its machine
  sent by what had come to it: each part a `sentCount()` at most or below a `cameCount()` (or the same turned
  around), joined by `&&` and `||`. For each sender the module of the discharges states `Counted<n>x<k>`: for each
  event the sender's sends bring the receiver, at every value of the counts it reads, where
  - what came to the receiver of each event it counts, the event now coming with it, is at most what the one member
    that sends it sent, by the destination those sends name;
  - what came to the sender of each event its guarantee counts is at most what the one member that sends it sent;
  - the guarantee holds of the sender's counts,

  the assumption lets the event come. A sender no discharge names a guarantee of is held by the wires alone. Each
  count ranges from 0 to the number of counts: every comparison is of two counts, or of a count and one past
  another, so whether it holds depends on how the counts are ordered alone, and every such order is found among
  those values. An event that two members send the receiver is refused: what came of it is no count of one
  sender's.
- Why it is sound: D10, with the interface's history the contract reads (Abadi and Lamport 1995, the composition
  rule over a history variable). Take the first arrival at a member `R` that breaks an assumption over counts every
  discharge of which stands, of an event a member `S` sent. Up to it every arrival met the discharged assumptions,
  so the prefix of each member is a behaviour of it judged alone, and its counts are what crossed its interface.
  The guarantee of `S` holds at each state of `S` once it has made an observation, since its counts take every
  step and an `<sce:always>` guarantee is an invariant of the module; inside the first macrostep it holds by the
  end of that macrostep, which is reached (D10), because what was sent only grows and what had come when the
  macrostep began does not move inside it. A wire forges and repeats nothing (D6), and a journal gives each entry
  to a follower once, so what came of an event to a member is at most what its one sender sent, the event now
  coming with it; and what had come to `S` when its macrostep began is at most what came by then. The counts at
  that moment meet the premise of `Counted<n>x<k>`, which says the assumption lets the event come: no first such
  arrival exists. A wire that reorders or drops raises no count, so neither promise of D6 is read. Only a bound of
  what was sent by what had come keeps holding from where the guarantee is read back to an arrival before it, which
  is why no other form discharges: a negation, or a bound the other way, may hold at the end of a macrostep and not
  inside it.
- Left: a guarantee over two machines by composition (D13 builds the `<sce:always>` of it), and an assumption of
  the order events come in or that one comes (D9), which the product judges meanwhile (D16 and D14 build them).
- Tests: `counts_of_what_crossed_the_interface_take_every_step` and
  `an_order_is_compared_where_its_moment_reads_both_counts` (`formal/properties.rs`, as D16 names it),
  `an_assumption_over_counts_is_discharged_by_what_its_sender_sent_and_had_come`,
  `only_a_bound_of_what_was_sent_by_what_had_come_discharges_counts` and
  `what_came_of_an_event_is_bounded_by_its_one_sender` (`formal/properties/composition.rs`). The yard's contracts
  over counts are written inline in the tests, so no fixture changes.
- Migration: none. A properties document that reads no count is written as it was, and one that reads a count was
  refused before.

## Amendment, 2026-12-09: a guarantee of several machines by composition (D13)

- Requested by: order step 5. D9 refused a guarantee of the deployment that reads two machines, since what two
  machines hold together is no consequence of what each keeps alone until the contracts speak of the history of a
  wire. D12 gave the contracts that history, as counts of what crossed each interface.
- **D13. An `<sce:always>` of the deployment that reads several machines holds where what their guarantees admit,
  at every count the wires allow, meets it.** The module of the discharges (D9) states `Joined<n>`: over each
  member's last observation as far as a condition reads it (its states, its sends by where they go and their event,
  and the boolean `<data>` it reads), and over each count the members' guarantees read, wherever
  - every `<sce:always>` guarantee of each member the condition reads holds of that member's observation and counts,
    each guarantee that reads nothing else being one (`Joined<n>Kept<k>`), and
  - what came of each event to a member is at most what its one sender sent, where a guarantee reads that sender's
    count too (`Joined<n>Admitted`),

  the guarantee holds. TLC decides it in the module's one state. The guarantee then holds of the deployment at
  every size of it, within the bounds each member it rests on was judged alone within, and a second line names the
  guarantees it rests on and the discharges of what those members assume; it is not judged where a guarantee it
  rests on does not hold as its machine was judged alone, or where a discharge of an assumption of those members
  does not stand, the reason named, nor where the statement does not hold, which route (b) then judges. Each part
  of it made stronger in turn is stated too (`Joined<n>Stronger<j>`, ADR 0115 D15): where one holds, it is vacuous.
- The form. The condition reads each machine by its name: `<machine>.In()`, `<machine>.sent()` of a destination
  and an event, and a boolean `<data>` it publishes, over which a statement of every observation is finite. An
  integer `<data>` and the data a send carries are refused by name, and so is a guarantee of several machines in
  another form: an `<sce:step>` reads the observation before of each, which no moment of another machine is held
  to, and progress is discharged by no guarantee of safety. A guarantee of a member that reads anything else (an
  integer `<data>`, `_event`, the data a send carries, an observer, `previous()`, or a count compared with
  anything but a count) is no premise, and the statement rests on the others.
- Why it is sound: D10 and D12. Each guarantee a statement rests on is an invariant of its member's module, its
  counts taking every step, so it holds at every state of the member once it has made an observation. Every
  behaviour of the deployment, projected on a member, is a behaviour of it judged alone under the assumptions its
  discharges hold it to (D10), so each premise holds of the member's last observation and counts at every moment
  of the deployment. A wire forges and repeats nothing (D6), so what had come of an event to a member when its
  macrostep began is at most what came, and that at most what its one sender sent. Every comparison a premise
  makes is of two counts, and the guarantee reads none, so whether the premises and the wires allow a moment
  depends on how the counts are ordered alone, and every such order is found among the values from 0 to their
  number. A count of what was sent is held at one past the most events that come (D12), and every comparison is
  with a count of what came, so it reads as it would of the count unheld. The statement ranges over every
  observation that differs in nothing it reads, the members' among them, so where it holds the guarantee holds at
  each moment at which each member it reads has made an observation. It holds within the bounds the members were
  judged alone within, since a premise is known of the behaviours those bounds reach.
- Left: a guarantee of several machines in another form, and an assumption of the order events come in or that one
  comes (D9), which the product judges meanwhile (D18, D19, D16 and D14 build them).
- Tests: `a_guarantee_of_several_machines_is_stated_over_their_guarantees`,
  `a_premise_reads_only_what_a_statement_of_several_machines_ranges_over` and
  `what_a_guarantee_of_several_machines_cannot_read_is_refused_by_name` (`formal/properties/composition.rs`),
  `a_guarantee_of_several_machines_rests_on_what_holds_of_each` and
  `a_guarantee_of_several_machines_is_said_as_its_statement_answered` (`formal/verdicts/composition.rs`), and the
  lending deployment of `lend_properties.scxml` in the formal models gate, judged over the product and by
  composition, its holder with and without its defect.
- Migration: none. A guarantee of several machines was refused before.

## Amendment, 2026-12-09: an event that keeps coming, discharged over the channel's promise (D14)

- Requested by: order step 5. D9 refused an `<sce:recurs>` named as the assumption of a discharge, since its
  discharge needs the wire's fairness and is sound in no circle, and left an assumption that an event comes to the
  product. The number D14 is this record's own.
- **D14. An assumption that an event keeps coming is discharged by the sender's guarantee that it keeps sending one
  and by the channel between them, the third part of the argument, and in no circle of discharges of progress.**
  - The form. The receiver's `<sce:recurs cond>` with no `unless` (D3) says an event that meets `cond` keeps coming.
    The guarantee that discharges it is the sender's `<sce:recurs cond>` with no `unless`, its condition over
    `sent('<destination>', '<event>')` alone, as a guarantee that discharges an `<sce:always>` is: an observation
    whose sends meet it keeps coming. One with an `unless`, which lets the machine stop, one of another form, and one
    that reads more than what was sent are refused by name.
  - The obligation. The module of the discharges states `Progress<n>x<k>`: every set of sends the guarantee's
    condition admits holds a send that comes to the receiver, by a wire to its name or as a fact of a journal it
    follows, of an event the assumption says keeps coming (`Recurring<n>`). TLC decides it in the module's one
    state. The discharge stands where it holds, the guarantee holds as its machine was judged alone, every macrostep
    of that machine ends, and the channel is owed the delivery of what it holds.
  - The channel's promise. A wire whose sender's binding declares `receipt: durable` delivers each event it holds
    (`DurableReceipt.tla`, the fairness D6 gives it over the product); over one whose binding does not, which may
    drop each, the discharge does not stand, `receipt: durable` named. A member that follows a journal goes on
    taking its entries (`JournalService.tla`, D5) where its pool takes every entry; a pool whose sessions each take
    the entries of their own key (`sessions.key_from: data.<field>`) is owed no fact of another key, and the
    discharge does not stand, the key named. The order the channel keeps is not read: an event that keeps coming
    comes whatever order the others come in. A route of a causal group whose view names the receiver delivers each
    change to it, which the group's retention and repair promise (D6, D17).
  - The senders. Each member a discharge names is held to it, and no other: another machine's sends exclude no
    event that keeps coming, so the assumption is held to no sender no discharge names and is assumed of nothing
    outside the deployment.
  - The circle. A guarantee of progress holds under the assumptions of progress of its machine, so the discharge of
    an assumption of `R` by a guarantee of `S` rests on the discharges of the assumptions of progress of `S`, and
    on theirs in turn. One whose chain leads back to `R` lies on a circle of discharges of progress and is refused
    by name, each discharge of the circle named in the order it leads (a shortest one), the discharge of a machine's
    assumption by its own guarantee being a circle of one: the product judges it. A circle that passes through a
    discharge of safety is none: a guarantee of safety holds of every prefix whatever progress its machine is owed,
    and whether every macrostep ends rests on no event that comes, since an arrival changes nothing a macrostep
    under way reads.
- Why it is sound: Abadi and Lamport 1995, the composition theorem, with D10. Every assumption of safety a discharge
  names holds of every behaviour of the deployment, around the circles of D9 too. The discharges of progress make no
  circle, so they order the members: one none of whose assumptions of progress is discharged rests on no other's
  progress, and what nothing discharges is named as still assumed. Take a discharge of an assumption of `R` by a
  guarantee of `S` and suppose every assumption of `S` holds of the behaviour, as it does by induction on that
  order. Its projection on `S` is a behaviour of `S` alone under all of them (D10), so the guarantee holds of it:
  an observation whose sends meet its condition keeps coming, within the bounds `S` was judged alone within. Each
  such observation sends `R` an event the assumption says keeps coming (`Progress<n>x<k>`), the channel delivers
  each event sent over it, and `R` takes what comes, since every macrostep of it ends: an event that meets the
  assumption keeps coming to `R`. A guarantee that rests on such a discharge holds within the bounds the machines
  it rests on were judged within, which its verdict names (D9).
- Left: an assumption of the order events come in, which needs a guarantee read at each send, a change of D4's
  observation (D16 builds it). A causal group by composition rests on it (D17 builds it). The obligation as a kind of
  ADR 0169 D3 (`composition`) is left as D9 leaves it: the binding's promise read here is the one D3's row names,
  and whether the connector keeps it is that row's obligation, not this judgement's.
- Tests: `an_event_that_keeps_coming_is_discharged_over_a_channel_that_delivers_it`,
  `a_fact_said_again_and_again_keeps_coming_to_its_follower`,
  `a_discharge_of_progress_on_a_circle_of_them_is_the_products_to_judge` and
  `what_a_discharge_of_progress_cannot_read_is_refused_by_name` (`formal/properties/composition.rs`),
  `a_discharge_of_progress_is_asked_of_the_event_that_keeps_coming` (`formal/verdicts/composition.rs`), and the
  yard of `guard_rung_properties.scxml` in the formal models gate, judged by composition over the deployment whose
  bell declares a durable receipt for the gate (`guard_rung_durable_properties.scxml`), where the gate's assumption
  that a check keeps coming is discharged, and over the one whose bindings declare none, where that discharge does
  not stand and neither guarantee of the deployment is judged.
- Migration: none. An `<sce:recurs>` named as the assumption of a discharge was refused before.

## Amendment, 2026-12-09: the obligation of a composition (D15)

- Requested by: order step 5. D9 ran each discharge and reported it, and listed none in the manifest of ADR 0169
  (D5), so a landing that judges the manifest could not know a composition owes anything. The number D15 is this
  record's own.
- **D15. Each statement the module of the discharges holds is an obligation of the properties of the deployment, of
  the kind `composition`, keyed by the module, what carries the events between the machines it is of, and the
  tools; the documents it reads are listed by their source hashes.** `sce-codegen formal obligations` derives them
  where the set of documents holds the properties of a deployment and an exploration of the same deployment that
  writes `<sce:composed/>`: the two documents of a judgement by composition, so the obligations are those the judge
  of D9 decides.
  - What is one. Each discharge, of each assumption a discharge names by each machine that sends its machine events
    (D9, D12, D14), and each guarantee of several machines (D13). Its statement is the invariant of the module that
    states it under the module's specification, `DischargeSpec => []<invariant>`, which TLC decides as the judge
    does. A discharge that can stand by nothing, by a machine that is no member or over a channel owed no delivery,
    is listed with the statement `FALSE` and why, so a manifest never reads as if it could be discharged; the judge
    of D9 fails it as before. Whether an assumption still excludes an event from outside the deployment is no
    obligation: it says what stays assumed. Whether each guarantee holds of its machine alone, and whether that
    machine's every macrostep ends, are that machine's own judgement, not this kind's.
  - The name. `composition:<properties>:/scxml:<machine>.<req>:<sender>` for a discharge, the assumption by the
    machine that assumes it and the machine whose sends discharge it, and
    `composition:<properties>:/scxml:<req>:<a>+<b>` for a guarantee of several machines, the machines it reads
    joined by `+`.
  - The key, by ADR 0169's amendment of 2026-12-07 (item 3): the statement, why it is false where it is, the text
    of the module of the discharges, the configuration of the run, the semantics the module extends, what carries
    the events between the machines it is of, and the pinned Apalache, TLC and Java. What carries the events is the
    sender's binding for each route its sends come to the receiver by, as the product reads it (a wire with its
    `ordering` and `receipt`, or the causal group of a route whose view names the receiver, D17, with the route)
    and the journal of the sender the receiver follows; of a guarantee of several machines, the same
    of each ordered pair of them. It is keyed even where the discharge reads none of it: a key that moves without
    need costs a run, and one that stays where it should move would keep a verdict that no longer holds. The inputs
    list the source hashes of the two documents, of the document each machine is read by (its contract, or its own
    document where its sends are read, the receiver first), and the sha256 of what carries the events, of the
    module and of the semantics. The exploration, which names each member's own exploration, is in the key through
    the module it gives.
  - One set, one statement of each. A properties document that two explorations of the set compose is refused as
    `formal/declaration`: the names of its obligations would be stated twice. An exploration that searches the
    product composes nothing and derives no obligation of this kind.
  - Wire form. `schemas/sce-obligations.v1.schema.json` (`pre-release`) gains the kind, the inputs of a composition
    beside those of an inductive obligation, each tied to its kind, the optional `why`, and the `composition` record
    of a document: the exploration, the module and its digest.
- Not in it: whether the connector keeps the promise its binding declares. That is D3's row of ADR 0169 for a
  binding, which is not derived yet (`underived`, `property`).
- Tests (`formal/obligations.rs`): `a_composition_states_each_discharge_as_an_obligation_of_its_properties`,
  `a_discharge_that_stands_by_nothing_is_false_and_says_why`,
  `a_composition_obligation_is_keyed_by_the_binding_it_rests_on`,
  `two_explorations_that_compose_one_properties_document_are_refused`,
  `a_product_exploration_derives_no_obligation_of_a_composition` and
  `the_obligations_schema_rejects_a_composition_the_generator_does_not_write`.
- Migration: none. A manifest of statecharts alone is what it was, byte for byte.

## Amendment, 2026-12-09: the order events come in, read send by send (D16)

- Requested by: order step 5, and what D14 left. An assumption of safety speaks of what its machine observes, and
  what the receiver of a channel that keeps order observes is the order its events come in. D12's counts could not
  say it: a count was compared only with one of the other side; a guarantee over counts was read where a step of
  its machine ended, while a wire takes each send as the step tells it; and a count of what was sent is held one
  past the most events that come, so two such counts did not compare as they would unheld. The number D16 is this
  record's own.
- **D16. What crosses the interface is a sequence of sends, read at each send; an assumption may say the order the
  events came in, a guarantee the order its machine sent in; and over a channel that keeps the order sent and loses
  nothing, what came before an event is what was sent before it.**
  - The observation (D4 amended). What a macrostep sent was observed as a set where the macrostep ended, and the
    counts of D12 where each step ended. The sends of a macrostep are a sequence, the order its steps told them and
    each step's in the order its statements made them, and that is the order a channel that keeps order gives them
    in. A guarantee that compares two counts of what was sent reads that sequence send by send: after each send out
    of the session, with the counts as the step that told it began and the sends of that step up to it (`SentAt`). The
    macrostep's sequence is so read whole, each step's sends after the counts of those before, and at each send the
    guarantee reads a finite prefix of the run's sends. No history holds the sequence of a macrostep: the sends one
    step tells are a sequence its statements bound (the step's `told.called`), and the module keeps besides only
    the counts as that step began (`sentBefore`). So no bound of the sends of a macrostep is needed, which would be
    proven only where the microsteps of one are (docs/adr/0076), and a macrostep that does not end, which the judge
    must report (`every macrostep ends`), grows no history. `sent()` still asks whether the macrostep told a send,
    which the set of the sequence's elements answers, and `sent` stays that set.
  - The assumption of order. In the condition of an `<sce:always>` assumption a `cameCount()` may be compared with
    another: the events of two names that came before the event now coming, which is the order the machine was
    given them in (`_event.name != 'b' || cameCount('b') < cameCount('a')`: a `b` comes only after more `a`).
    What came is at most the most events that come, so the comparison reads as it would unheld. A `sentCount()`
    compared with another in an assumption is refused: what the machine sent is no order it is given.
  - The guarantee of order. In the condition of an `<sce:always>` guarantee a `sentCount()` may be compared with
    another: the order the machine sends in. A condition that compares two is a guarantee of the order of sends; it
    compares counts of what was sent and nothing else, and is read at each send out of the session. One that also
    reads a `cameCount()`, a state, data or a send is refused by name: a guarantee is read where a step ends, and
    an order of sends at each send, which are two moments. A `cameCount()` compared with another in a guarantee is
    refused: what had come when a macrostep began is read in an assumption where each event comes.
  - The hold. A count of what was sent is held one past the most events that come (D12), so that a machine that
    keeps sending while nothing comes still has a finite search. A comparison of such a count with one of what came
    reads as it would unheld, as D12 says. A guarantee of the order of sends is read where no count it compares has
    passed the most events that come, and a run says whether one did (`SentCountsUnheld`): where one did, a verdict
    that holds holds within *the most sends of an event an order of sends counts* (that most), and what lies past it
    is not judged. No comparison reads a held count as one it is not: the hold bounds the search, and is named where
    the search reaches it.
  - The discharge. A channel keeps the order sent and loses nothing where it is a wire whose sender's binding
    declares `ordering: required` and `receipt: durable`, or the journal of the sender the receiver follows where
    the receiver's pool takes every entry (`JournalService.tla`: a session's entries are in the order it made
    them, and a reader takes them in order, each once, and passes none). Over such a channel what came to the
    receiver of an event the sender alone sends it over that channel, before an event that now comes over it, is
    what the sender had sent of it before that event: `came + [the event] = sent`, the sender's counts taken where
    it sent the event, where D12's `<=` held at any moment after. Where the discharge names a guarantee of the order
    of sends, `Counted<n>x<k>` states, for the events that come over the channel its sends go by, that premise for
    each event the receiver counts that the sender sends over that channel; `<=` for what comes from another
    member, as before; nothing for what the sender sends over another of its channels, since no order holds between
    two channels; and the guarantee read where the sender sent the event (`OrderKept<n>x<k>`). An event the sender
    sends over another channel is stated as D12 states it, with no premise of the guarantee, and a discharge that
    names a bound of what was sent by what had come (D12) is stated as D12 states it: such a bound already holds of
    any moment after the send, and reads no order.
  - What a guarantee of the order of sends discharges. One that compares counts of the sends over the one channel
    to the receiver that keeps order and loses nothing; one that compares sends of another channel, or of two, is
    refused by name. Over a channel that keeps no order the discharge does not stand, the key the binding lacks
    named (`ordering: required`, `receipt: durable`), or the key of the pool that takes the entries of its own,
    since the order the sender sends in is then not the order the receiver is given. The receiver's most is at most
    the sender's: the receiver takes at most its most events, so at each send it takes the counts the guarantee
    compares are at most that and within the sender's hold. A receiver whose exploration lets more come than its
    sender's is a problem of the declaration, both mosts named.
  - Why it is sound: D10 and D12, with the channel's promise read. Take the first arrival at a member `R` that
    breaks an assumption over counts every discharge of which stands, of an event `e` a member `S` sent over a
    channel that keeps order and loses nothing. Up to it every arrival met the discharged assumptions, so the prefix
    of each member is a behaviour of it alone. The channel gives `R` what `S` sent over it in the order sent, none
    lost and none repeated, so what came to `R` over it before `e` is what `S` sent over it before `e`, and what
    came of an event the receiver counts and `S` alone sends it over that channel is what `S` had sent of it before
    `e`. The guarantee of `S` holds where `S` sent `e`: it is read at each send, and within the hold, since `R` takes
    at most its most and that is at most the most of `S`. What came to `R` from other members is bounded as D12
    says. The counts at that moment meet the premise of `Counted<n>x<k>`, so the assumption lets `e` come: no first
    such arrival exists. Each comparison is of two counts, or of a count and one more than another, and so is each
    equality: values from 0 to the number of counts still find every order of them, since a count and one more than
    another are consecutive among those values exactly where they are among the counts.
  - The progress half (D14) on it. A discharge of progress reads of its sender whether an observation's sends meet a
    condition (`sent()`), which the set of the sequence's elements answers; reading the sequence send by send
    changes no set, and `Progress<n>x<k>` is stated over sets as before. Its channel reads no order: an event that
    keeps coming comes whatever order the others come in. A discharge of an order is one of safety, so it may lie on
    a circle of discharges as D9's do, and a circle of progress that passes through one is none (D14).
  - The causal group on it. A causal group (D6, `CausalGroup.tla`) keeps the changes of each maker in the order made,
    loses none, and gives a change to each member after every change its maker had delivered when it made it. An
    order over a group is so discharged by the premises above and one more: of a change another member makes, what
    came to the receiver before a change of the sender comes is at least what had come of it to the sender when the
    macrostep that made the change began, its past being delivered first; the sender's guarantee bounds what it made
    by what had come to it (D12). That is how an answer is discharged as coming after its question, and it rests on
    nothing D16 does not give: a count read at each send, the equality over the changes of one maker, and the past.
    D17 (the amendment of 2026-12-09) builds it; before it composition refused a change in a group whose view names
    another member, and the product judged it (D6, D9).
  - Left: a guarantee of the order of sends of several machines (D13 reads an order of sends of no member: it is read
    at each send of one machine, and at no moment of another); and an order of sends read together with what came.
- Tests: `an_order_of_sends_is_read_at_each_send_it_tells` and
  `an_order_is_compared_where_its_moment_reads_both_counts` (`formal/properties.rs`),
  `an_order_of_events_is_discharged_over_a_channel_that_keeps_it` and
  `an_order_of_sends_discharges_nothing_over_a_channel_that_keeps_none` (`formal/properties/composition.rs`),
  `a_verdict_names_the_hold_an_order_of_sends_reached` (`formal/verdicts.rs`), and the deployment of
  `order_properties.scxml` in the formal models gate: judged by composition where the sender's binding keeps order
  and loses nothing, the receiver's assumption that a second comes only after a first discharged by the sender's
  guarantee of the order it sends in, and over the deployment whose binding promises neither
  (`order_loose_properties.scxml`), where that discharge does not stand; and over the product of each, where the
  receiver keeps its guarantee over the ordered wire and breaks it over the other.
- Migration: none. A comparison of two counts of one side was refused before. A properties document that compares
  none is written as it was, and the module of one that reads no order of sends is the text it was.

## Amendment, 2026-12-09: a change in a causal group, discharged after its past (D17)

- Requested by: order step 6, and what D14 and D16 left. D9 refused a change a member makes in a causal group whose
  view names another member, since no machine judged alone is given the order the group keeps, and D16 wrote the
  premises an order over a group rests on: a count read at each send, the equality over the changes of one maker,
  and the past of a change. The number D17 is this record's own.
- **D17. A change a member makes in a causal group comes to each other member of the group's view as an event of
  the group. The group forges and repeats nothing, gives the changes of one maker in the order made with none
  passed, and gives a change after every change its maker had delivered, and a discharge reads each of those.**
  - What comes to whom. A send of a member by the SCXML Event I/O Processor to a route its binding declares
    `delivery: causal` for is a change in the binding's group (D6), and comes by that route to each member of the
    group's view other than its maker; it is no event to the machine the route names unless the view names that
    machine. So a member's sends come to another by the other's name where its binding for it is no causal one, and
    by each route of a causal binding whose group's view names the other. Judged alone, a member is given the changes
    of a group it reads by its own exploration, as it is given what a wire brings it: one its exploration gives none
    of is a problem of the declaration, named as a change in the group, and one it takes by no transition is refused.
  - Safety (D9). A group gives each change once and makes none, so the implication over what was sent carries to
    what comes over it, as over a wire that forges nothing.
  - Progress (D14). A member of a group goes on taking the changes the others make, which the group's retention and
    repair promise (D6; `CausalLayer.tla`, `Delivered` under `LiveSpec`): a route of a group whose view names the
    receiver is a channel owed the delivery of what it holds.
  - The order (D16). A route of a group gives a member the changes of one maker in the order made, each once, none
    passed (`CausalGroup.tla`): it is a channel that keeps the order sent and loses nothing, and a guarantee of the
    order of sends over one route of a group discharges an assumption of the order events come in as it does over a
    wire whose binding declares `ordering: required` and `receipt: durable`. A route is a way of its own, as a wire
    is: an order of sends that compares sends to two routes is refused as one over two ways is.
  - Counts and the past (D12). Where a discharge names a guarantee that bounds what the sender sent by what had come
    to it, or names none, the events that come by a route of a group are stated at the sender's counts where it made
    the change, as D16 states an order. `Counted<n>x<k>` holds for them the premises:
    - `came + [the event] = sent` for each event the receiver counts that the sender alone sends it by that route,
      since what came of the maker's changes before one of them is what it had made before it;
    - `<=` for each event the receiver counts that another member sends it, as D12 says, and nothing for what the
      sender sends it by another way, since no order holds between two ways;
    - the sender's guarantee over its counts, and what came to the sender at most what its one sender sent, as D12
      says: a bound of what was sent by what had come holds at every moment once it holds where the macrostep ends,
      the moment the change was made among them;
    - and the past: for each event the receiver counts that another member makes in the same group, by the one route
      by which it comes to the receiver and to the sender, what came of it to the receiver is at least what had come
      of it to the sender when the macrostep that made the change began (`p_r >= p_s`), where the sender's guarantee
      reads that count.
    An event that comes by no route of a group is stated as D12 states it, and one that comes by a route of a group
    under a guarantee of the order of sends as D16 states it.
  - Why it is sound: D10, D12 and D16, with the group's promise read. Take the first arrival at a member `R` that
    breaks an assumption over counts every discharge of which stands, of a change `e` a member `S` made in a group
    `G` by the route `r`. Up to it every arrival met the discharged assumptions, so the prefix of each member is a
    behaviour of it alone (D10), and the guarantee of `S` holds at each moment of it, the moment `S` made `e`
    among them. `G` gives `R` the changes `S` made by `r` in the order made, each once and none passed, so what came
    to `R` of an event `S` alone sends it by `r`, before `e`, is what `S` had made of it before `e`. What came to
    `R` of an event another member `M` alone sends it is at most what `M` sent, since no group and no wire forges
    or repeats (D12). Where `M` makes that event in `G` by a route by which it comes to `S` as well, each such
    change `S` had delivered when the macrostep that made `e` began is in the past of `e`, and `G` gives `R` the
    past of a change before the change: what came of it to `R` before `e` is at least what had come of it to `S`.
    The counts at that moment meet the premises of `Counted<n>x<k>`, so the assumption lets `e` come: no first such
    arrival exists. Each comparison and each equality is of two counts, or of a count and one more than another, so
    values from 0 to the number of counts still find every order of them (D16). The past is read of one group: a
    change of another group, or one that comes to the sender by another route than to the receiver, is in no past
    the group keeps for `e`, and no premise names it.
  - A machine of the deployment that is no member and makes changes in a group whose view names the receiver is read
    by nothing, as D9 says, and the assumption does not stand discharged for it.
- Left: a guarantee of the order of sends of several machines, and an order of sends read together with what came
  (D16).
- Tests: `a_change_in_a_causal_group_is_discharged_after_its_past` and
  `an_order_of_events_is_discharged_over_a_causal_group` (`formal/properties/composition.rs`), with
  `an_event_a_member_sends_is_one_its_receiver_is_judged_alone_with` and
  `an_event_that_keeps_coming_is_discharged_over_a_channel_that_delivers_it` extended to a causal binding; and the
  deployment of `talk_properties.scxml` in the formal models gate, judged by composition
  (`talk_composed_exploration.scxml`), where the reader's assumption that an answer comes only after more questions
  than answers came is discharged by the answerer's guarantee that it answers no more than the questions that came
  to it, and with the answerer built with `eager` (`talk_composed_eager_exploration.scxml`), which breaks that
  guarantee alone, so the discharge does not stand and TALK-ORDER-1 is not judged.
- Migration: none. A change in a causal group whose view names another member was refused by composition before;
  the module of the discharges of a deployment with no such change is the text it was.

## Amendment, 2026-12-09: a guarantee of progress of several machines, through one of theirs (D18)

- Requested by: order step 5. D13 stated an `<sce:always>` of several machines over their guarantees and refused
  every other form by name, since progress is discharged by no guarantee of safety. A member's guarantee of
  progress is one, and composition keeps each member's own guarantees (D9).
- **D18. An `<sce:recurs>` or an `<sce:leads-to>` of the deployment that reads several machines holds where a
  guarantee of progress of one machine it reads, with what the guarantees of each admit at every count the wires
  allow (D13), implies it.** For each guarantee of progress of a member it reads whose conditions read only the
  member's states, its sends by where they go and their event, and its boolean `<data>` (an `<sce:recurs>`, its
  `unless` too, or an `<sce:leads-to>`), in the order of the members and of each member's document, the module of
  the discharges defines its conditions over the member's observation (`Joined<n>Recurs<j>`, `Joined<n>Unless<j>`,
  `Joined<n>From<j>`, `Joined<n>To<j>`) and states `Joined<n>Through<j>`: over the observations and the counts D13
  ranges over, wherever `Joined<n>Admitted` holds,
  - of an `<sce:recurs cond unless>` through the member's `<sce:recurs>`: where the member's condition holds,
    `cond` holds, and where the member's `unless` holds, `unless` does (`FALSE` where the guarantee writes none);
  - of an `<sce:leads-to from to>` through the member's `<sce:recurs>`: where the member's condition or its
    `unless` holds, `to` holds;
  - of an `<sce:leads-to from to>` through the member's `<sce:leads-to>`: where `from` holds, the member's `from`
    holds, and where the member's `to` holds, `to` holds.

  An `<sce:recurs>` of the deployment rests on no `<sce:leads-to>` of a member, which says nothing of a condition's
  coming again unless its `from` comes again. `Joined<n>` is the disjunction of the `Joined<n>Through<j>`, `FALSE`
  where there is none, and TLC decides each in the module's one state. The guarantee holds through the first
  `Joined<n>Through<j>` that holds and whose guarantee holds as its machine was judged alone, with every premise D13
  names; the second line names that guarantee among those it rests on, and it holds within that member's bounds
  too. It is not judged where `Joined<n>` does not hold, the guarantees of progress it might have rested on named,
  nor where it holds through none whose guarantee holds alone, which route (b) then judges. Each part of it made
  stronger in turn (`from` made weaker) is stated over the same disjunction (`Joined<n>Stronger<k>`, ADR 0115 D15).
- The form. An `<sce:step>` of several machines is still refused by name: it reads the observation before of each,
  which no moment of another machine is held to. An `<sce:possible>` is refused as D9 says.
- Why it is sound: D6, D10, D13 and D14. A member's guarantee of progress holds of every fair behaviour of it judged
  alone under its assumptions, each of progress discharged as D14 says, and the fair behaviours of the deployment
  (D6), projected on the member, are such behaviours (D10), so it holds of the member in the deployment, within its
  bounds. At every moment at which each member a statement reads has made an observation, `Joined<n>Admitted`
  holds of their last observations and counts (D13). An `<sce:recurs>`: the member's condition holds of its last
  observation at infinitely many moments, the last observation of a member that stops making them standing for ever,
  or its `unless` does at every moment from some on; where the statement holds, `cond` holds at each of those
  moments, or `unless` at each from that one on. An `<sce:leads-to>` through an `<sce:recurs>`: after any moment,
  the member's condition, or its `unless`, holds of its last observation at a later one, where `to` then holds.
  Through an `<sce:leads-to>`: at a moment where `from` holds, the member's `from` holds of its last observation;
  that observation, or one the member makes later, meets the member's `to`, at that moment or at the later one it is
  made, and `to` holds there. A behaviour that ends at a bound of the search satisfies a guarantee of progress as
  written (ADR 0115, D15), the member's as the deployment's, so the guarantee holds within the bounds of the members
  it rests on.
- Left: an `<sce:step>` of several machines, which D19 builds.
- Tests: `a_guarantee_of_progress_of_several_machines_is_stated_through_one_of_theirs` and
  `a_guarantee_of_progress_of_several_machines_rests_only_on_what_it_may` (`formal/properties/composition.rs`), with
  `what_composition_cannot_say_of_a_deployment_is_refused_by_name` narrowed to the step, and
  `a_guarantee_of_progress_of_several_machines_is_said_through_the_one_it_rests_on`
  (`formal/verdicts/composition.rs`).
- Migration: none. A guarantee of progress of several machines was refused by composition before; the module of the
  discharges of a deployment with none is the text it was.

## Amendment, 2026-12-09: a step of several machines, over each one's observation before its last (D19)

- Requested by: order step 5. D13 and D18 refused an `<sce:step>` of several machines by name: it reads the
  observation before of each, and the observations before of two machines are of two moments, which no premise of
  D13 holds to each other. What holds of each such observation is its own machine's to say, and its guarantees say
  it.
- **D19. An `<sce:step>` of the deployment that reads several machines holds where what the guarantees of each admit
  of its last observation and the one before it, at every count the wires allow, meets it.** The module of the
  discharges (D9) states `Joined<n>` over each member's last observation and its observation before (`m<k>_before`,
  whose `observation` a condition reads inside `previous()`), as far as a condition reads them (D13), and over
  each count the members' guarantees read, wherever
  - the premises of D13 hold of the last observations and their counts (`Joined<n>Kept<k>`, `Joined<n>Admitted`),
  - each `<sce:always>` guarantee of a member that is such a premise and reads no count holds of its observation
    before (`Joined<n>Before<k>`), and
  - each `<sce:step>` guarantee of a member that reads only what a premise may (its states, its sends by where they
    go and their event, and its boolean `<data>`, inside `previous()` too) holds of the two (`Joined<n>Step<k>`),

  the guarantee holds. It is judged and said as D13 says of an `<sce:always>`: the second line names the guarantees
  it rests on, the members' `<sce:step>` guarantees among them, and each part of it made stronger in turn is stated
  too (`Joined<n>Stronger<j>`), a part inside `previous()` among them.
- Why it is sound: D8, D10 and D13. The product writes an `<sce:step>` of the deployment as an invariant of each
  member's last observation and the one before it, which says nothing until each member it reads has made both
  (D8). A member's observation before its last was its last at an earlier moment, at which each of its
  `<sce:always>` guarantees held of it (D13); one that reads no count holds of it whatever the counts were then. The
  two are consecutive observations of the member, which its module holds as `before.observation` and `obs`, so each
  of its `<sce:step>` guarantees, an invariant of its module, holds of them at every moment of the deployment, as
  D13 argues of an `<sce:always>` (D10). The counts the statement ranges over are those of the last observations,
  held to each other by the wires as D13 says. The observations before of two members are of two moments, and
  nothing a wire promises relates the counts at one to the counts at the other, so no premise over counts is held of
  an observation before: leaving a premise out keeps the statement sound, and one over the counts at two moments
  would range over twice the counts for an order of them no wire states. Every moment at which each member the
  guarantee reads has made its last two observations is therefore one the statement ranges over, and where it holds
  the guarantee holds there, within the bounds the members it rests on were judged alone within.
- Left: nothing of the forms of a guarantee of several machines; the discharge as an obligation of ADR 0169 D3
  (`composition`), as D9 says.
- Tests: `a_step_of_several_machines_is_stated_over_each_ones_observation_before` and
  `a_module_of_discharges_defines_no_operator_of_the_semantics` (`formal/properties/composition.rs`), with
  `what_composition_cannot_say_of_a_deployment_is_refused_by_name` no longer refusing a step, and
  `a_step_of_several_machines_is_said_as_an_always_of_them_is` (`formal/verdicts/composition.rs`).
- Migration: none. A step of several machines was refused by composition before; the module of the discharges of a
  deployment with none is the text it was.

## Amendment, 2026-12-11: what was sent, read by a field of any kind, and a map's text as a text (D20, D21, D22)

- Requested by: a downstream consumer, 2026-12-11, refining its service machines against hand-written promises
  through maps that read `sent()`. Three things stopped it. `sent()` refused a field that is neither an integer nor
  a boolean ("sent() reads those alone"), and every answer it maps is a text, a value of an enumeration, an optional
  value or a record. A map whose `<sce:otherwise value=""/>` gave the empty answer ended TLC with an evaluation error
  (75) at the promise's `told = <<>>` in `Init`: `value` was written as the TLA+ string `""` (ADR 0156, D6 as
  built, item 2), the promise holds every text as the machine's model does, its code points, and TLC refuses to
  compare a string with a sequence. And the run that ended so was told by its last twelve lines, which are the
  behaviour TLC printed after the error and say nothing of it.
- **D20. A field `sent()` holds a send's data to is of any kind the model holds, compared with what is written for
  it as a condition compares a value of that kind.** `sent('<destination>', '<event>', {field: expr, ...})` reads
  each field by the kind the event's schema declares (`Ty::of_held`), and holds it equal to `expr` by the one
  comparison a condition makes (`document_model::compare_terms`): an integer or a boolean as TLA+ compares them, and
  any other value through the comparison the model compares its own values by (`static_terms::compare_read`). The
  expression is read as the other side of a comparison is (`document_model::translate_against`): a string compared
  with a text is that text, its code points, and elsewhere an event's name (so a value of an enumeration is given as
  `Alias.variant`); `null` is the absent value of an optional field and of nothing else, and a value an optional
  field is compared with is present and equal; any other expression is read in the scope of the condition, the
  machine's `<data>` among it in a map (`{answer: 'reserved', holder_id: holder}`). A field held to a value of
  another kind is refused by the field and the event, in the words a condition's comparison is refused in.
- **D21. A text a map gives by `value` is a text, written as the model holds one, its code points.** This amends
  ADR 0156 D6 as built, item 2, whose `value` was "a text, written as a TLA+ string". A promise a machine refines is
  of the machine's values, so its texts are of the one form D17 writes a text in; `value=""` is `<<>>`, the empty
  text, wherever the map is taken, the observation not yet made among them. A map whose cases give a text the machine
  holds and a text by `value` gives values of that text's type. A text holds any character, so no `value` is
  refused for one. `sent()` in a map is defined at the observation not yet made as everywhere: that observation holds
  no send (`sent |-> {}` of `NoObservation`), so it is false there.
- **D22. A run of TLC that ends without a verdict is told by the error TLC named, then by its last lines.**
  `verdicts::not_answered` shows what a report shows of TLC's output (`tlc::reported`): SANY's report of a module it
  refused, or else each block above the last twelve lines that names an error, then `...`, then those lines. A block
  opens at TLC's `Error:` line, or at an evaluation error's message `Attempted to ...` where TLC printed it without
  one (`tlc::opens_error_block`), and runs through the places TLC was evaluating, up to the behaviour it prints.
- Why: D20 is the reading D17 already gives a condition, so a send's data is compared in the one form the model holds
  each value in, and no second encoding is written for `sent()`. D21 is D17's encoding of a text applied to the one
  place it was not: a refinement mapping's values are values of the implementation's state (Abadi and Lamport 1991),
  so they are written as the implementation's model writes them. D22: an error that ends a run is what a reader must
  act on, and TLC prints it before the behaviour that reached it.
- Tests: `a_map_reads_what_was_sent_by_a_field_of_every_kind`,
  `a_field_of_what_was_sent_is_held_to_a_value_of_its_kind` and
  `a_map_gives_the_empty_text_at_the_observation_not_yet_made` (`formal/properties/refinement.rs`), over the fixture's
  `keeper_refines_properties.scxml`, which `scripts/gates/formal-models.sh` judges under TLC to hold;
  `a_run_that_ends_without_a_verdict_is_told_by_the_error_tlc_named` (`formal/verdicts.rs`);
  `a_report_carries_an_evaluation_error_tlc_printed_without_error` (`formal/tlc.rs`); and the expectations of
  `sent()` in `formal/properties.rs`, each field now written as the comparison a condition writes.
- Migration: a map's `value` that a promise compared with a TLA+ string is now a text: a promise that held such a
  value as a string holds it as its code points. No fixture of this repository held one. A `sent()` field that was
  an integer or a boolean is written as before, inside the parentheses a comparison is written in.

## Amendment, 2026-12-14: a call of the host the macrostep made, read as what it sent is (D23, D24, D25)

- Requested by: a downstream consumer, 2026-12-14. A machine of its takes a fault, publishes the common cause it
  names and, in the same macrostep, passes a state whose entry calls the host's operation that acts on it
  (`<sce:action name="reinit_deserializer" effect="duty"/>`); the state leaves at once, so no observation is made in
  it, and `In()` of it holds of none. It asked for `<sce:possible from="... === CommonCause.reinit_deserializer"
  cond="called('reinit_deserializer')"/>` without a `<data>` that counts the calls, which would be state kept for
  the proof alone.
- **D23. `called('<operation>')` holds where a step of the macrostep the observation ends called that operation of
  the host, and is read by the one mechanism `sent()` is read by.** A call of the host is an output the step tells
  among its calls (ADR 0156, D17), as a send out of the session is (D1). Where a condition reads one, the properties
  module gathers, in the history variable `calling`, the calls of each operation a condition reads that the steps of
  a macrostep tell (`StepCalls`), and the observation at its end holds them (`called`), emptied where it is made,
  exactly as `sending` gathers sends (D4): one description of a gathered output (`Gathered`: the variable, the
  observation's field, the step's outputs) writes both. A send coming due tells no call, so where it is observed at
  rest the calls the observation holds are those gathered. The arguments a call must carry are written after the
  operation (`called('announce', {name: flavour})`), each by the name its `<sce:arg>` gives it and held to what is
  written for it by the comparison D20 holds a field of a send's data by (`held_to`, shared by both). Every effect
  counts: a duty and a notice are one call in the model, since what the host owes the machine is no value of it.
  `called()` is read wherever `sent()` is, a guarantee of one machine, a map of a refinement and a property of a
  deployment (`<member>.called(...)`, the member's module gathering each operation the product's guarantees read of
  it, found in their text before the member's module is written, `calls_read_of`), and refused where `sent()` is:
  of an operation the machine never calls, by name, since it would pass for nothing; in an invariant (ADR 0115,
  D16); in an assumption, which reads the event that comes. A guarantee of several machines by composition (D13)
  reads a member's calls by their operation alone, a field `called : SUBSET {...}` of the records its statement
  ranges over, and one held to the arguments a call carries is refused by name, as a send held to its data is. A
  machine whose conditions read no call keeps no `calling`, so every module written before is the text it was.
- **D24. A count of calls has no translation.** `calledCount()` is refused by name. D12's counts exist for an
  assumption that ties what comes to what the machine sent, discharged by a peer's guarantee over the wire between
  them; a call of the host goes to no peer and no event answers it, so no assumption could read such a count and no
  discharge could rest on it. Whether a macrostep made a call is what `called()` reads.
- **D25. `In()` of a state the machine leaves in the macrostep that enters it is refused by name.** A state that, or
  an ancestor of which, has a transition present in every variant that waits for no event, no condition and no guard
  of the host's is left wherever it is entered: that transition is enabled wherever the state is active, so the
  eventless transitions the macrostep selects there are never none, and no observation, made only where the machine is
  at rest, holds the state (`Facts::passing`). `In()` of it would be false of every observation, so a possibility
  over it would fail and a guarantee that it is never held would pass, each for nothing; it is refused,
  `formal/no-translation` as a state the machine does not have is, by the one reading every condition reads a state by
  (`Observed::state`): of one machine, of a member of a deployment, in a map of a refinement and in an invariant. A
  state left so only under a condition, or by a transition that waits for an event, is read as before, though some
  of them are rested in by no run either: deciding those is the search's, and the search says so of a possibility
  that fails.
- Why: an observation is made only where the machine is at rest, so what a state passed inside a macrostep does is
  read by its outputs or not at all; reading it by a `<data>` written for the purpose puts the proof's state into the
  product. The outputs of a step are the interface of an open system (Abadi and Lamport 1993), and a call of the host
  is one as a send is, so it is read by the same history and the same comparison, never a second encoding. Gathering
  only the operations a condition reads keeps the state space of every other judgement as it was.
- Tests: `an_observation_holds_the_calls_its_macrostep_made`,
  `called_of_an_operation_the_machine_no_longer_calls_is_refused_by_name`,
  `called_reads_a_call_the_machine_makes_and_nothing_else` and `an_invariant_reads_a_state_alone`
  (`formal/properties.rs`); `a_property_of_a_deployment_reads_a_call_a_member_made`
  (`formal/properties/deployment.rs`); `a_map_reads_a_call_of_the_host_as_a_guarantee_does`
  (`formal/properties/refinement.rs`); `what_a_guarantee_of_several_machines_cannot_read_is_refused_by_name`
  (`formal/properties/composition.rs`); `in_of_a_state_the_machine_never_rests_in_is_refused_by_name`
  (`formal/properties.rs`, D25); and the fixture's `common_cause_properties.scxml` and
  `common_cause_deployed_properties.scxml`, which `scripts/gates/formal-models.sh` judges under TLC to hold.
- Migration: none. A condition that wrote `called()` was refused before as a call with no translation, and the
  refusal of another call now names `called()` among those with one. No properties document of this repository reads
  `In()` of a state D25 refuses.
