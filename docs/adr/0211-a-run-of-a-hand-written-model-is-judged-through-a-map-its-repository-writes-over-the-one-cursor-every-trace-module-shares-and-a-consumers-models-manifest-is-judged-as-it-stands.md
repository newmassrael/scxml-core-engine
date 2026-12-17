# ADR 0211 — A run of a hand-written model is judged through a map its repository writes, over the one cursor every trace module shares, and a consumer's models manifest is judged as it stands

- Status: Accepted (2026-12-08, by the main session under the owner's standing rule: the most long-term correct
  structure, by the textbook, cost ignored, decided without asking, the reasons and the alternatives recorded here).
- Date: 2026-12-08
- Amends ADR 0146 (it gains the line "Amended by: ADR 0211"): D1 (what a judge's exit says of TLC's own statuses, a
  property a run violates among several, a module SANY refuses), D5 (the traces manifest gains `events`, and the
  event run format is a wire surface) and D7 (a consumer with several manifests). Amends ADR 0115 (the same line): D1
  and D2 (what a module refines need not be abstract), D4 (a run of code that is no document's, read against a model
  a person wrote) and D5 (a generated module beside a manifest names the semantics it was written against).
- Also amends `docs/formal/README.md` (a consumer's section), `SCE_WIRE_CONTRACTS.md` (one surface added, two
  amended) and the two formal manifests' schemas.
- Scope: `sce-build` (the module `formal`: `models`, `traces`, the generator's module heads), `schemas/`,
  `sce-build/tests/fixtures/formal_consumer` and `formal_events`. No diagnostic code is added: every refusal here is
  `formal/declaration` or `formal/verdict`, whose meaning already covers it. A generated machine's output does not
  change. Every committed generated model changes by one line (D6).
- Related: ADR 0146 (D1, D3, D5, D6, D7), ADR 0115 (D4, D5, D8), ADR 0111 (D1, D3: the door's and the link's runs),
  ADR 0156 (D17: the tables a document's model is evaluated over), ADR 0190 (a run seen from outside).
- Requested by: a downstream consumer, 2026-12-08. It keeps four models manifests, one in a directory and three in
  directories under it, and a gate of its own that runs their configurations until this judge reads them; and it
  keeps a checker of its own for the recorded runs of a C interface, read against a model it wrote by hand as the
  composition of two services. It asks for the judge to take both, so that the gate and the checker are deleted.
  The same day it asked that a module with runs of its own may be what another refines (D14).

## Context

**The models.** ADR 0146 made the judge one command that a repository runs on its own manifest. The consumer wrote
its manifests in the judge's keys and found four places where the judge did not take them as they stand.

1. A run that names the property it violates had to check that property alone. TLC reports a violated action
   property by where its formula is written (`Action property line 12, col 9 to line 12, col 40 of module M is
   violated`) and a violated temporal property by no name at all (`Temporal properties were violated`), so
   `models.rs` refused a configuration that checks a second property beside the one named. A configuration that a
   holding run and a violating run share, a part taken out between them, checks every property of the holding one.
2. A module the pinned TLC cannot parse reached the consumer as `expected no violation, and TLC answered 150 (no
   violation named)`. What SANY said was printed on the detail stream alone, which a record of the failure does not
   carry.
3. The commonest cause of that answer is a generated module kept from another revision: `sce-codegen model` writes
   `Ref == INSTANCE AppendixD WITH ...`, the judge stages its own `AppendixD.tla`, and a constant the semantics gained
   since has no substitution. The generated module said only "regenerate it, never edit it". Nothing said against
   what.
4. The consumer's gate read TLC's exit status as its verdict (12 or 13 for a property), and asked how the judge's
   exit relates to it, and who chooses the TLC that is run.

**The runs.** `sce-codegen formal traces` judged three kinds of run, each of the run trace format a lane's trace
port writes: a document's steps against its generated model, a door's steps against `HostHandle.tla`, and a link
table's against `LinkChannel.tla`. For each, the judge carries in Rust the map from a step to the model's action.
A repository whose code is no document's had no way in. The consumer therefore wrote the trace module by hand, with
its own cursor and its own acceptance invariant, and a program that writes the run into it, runs TLC, and reads
where the run was refused from a line a constraint prints. That is a second judge, and the fault ADR 0146 removed.

Read side by side, the three trace modules the judge writes and the one the consumer wrote are one module with
four maps: a sequence of rows, a cursor, a next-state relation that takes the action the row at the cursor maps to
and moves the cursor, perhaps steps the run does not record that leave it, and the invariant that the cursor has
not passed the last row.

**What is refined.** ADR 0115 D1 called the module a protocol refines its abstract module, and the models judge read
one mark, `abstract`, for two facts: that a module is what another refines, and that it has no run of its own. The
consumer's promise for one of its presets is a model with four holding runs and six that break it, each taking out one
part it assumes; a second module adds a clause to it and refines it, and a third refines the second. The judge refused
the two declarations (`refines .., which is no abstract module`), and marking the first module abstract would have
refused its ten runs.

## The textbook structure

Trace validation (Pressler 2018; Cirstea, Kuppe, Loillier and Merz, SEFM 2024) asks whether a recorded run is a
behaviour of a specification. The run is a sequence of events. A trace specification conjoins the specification's
next-state relation with a constraint that the step taken is the one the event at a cursor names, and the cursor
moves on. Steps of the specification that the log does not record are taken between events and leave the cursor.
The run is a behaviour exactly when some behaviour of the trace specification moves the cursor past the last
event, which a model checker finds as the violation of the invariant that it has not; and where none does, the
furthest the cursor reached names the first event no behaviour explains. The map from an event to an action is a
refinement mapping read backwards (Abadi and Lamport 1991): it is the one thing a person must write, and the one
thing that can be wrong, so the method keeps everything else out of it.

Two consequences follow, and the decisions below are these two.

- **The cursor and the acceptance are the judge's.** A map that could move the cursor or weaken the invariant
  could accept anything. A map is given one event and answers with an action of the model; it cannot say that a
  run is accepted.
- **Every step taken is a step of the specification.** The conjunction with the specification's next-state
  relation is what makes an accepted run a behaviour of the model and not merely of the map. A map that names an
  action with an argument the specification never quantifies over is then refused by the checker, not trusted.

For a property among several, the textbook answer is the one `models.rs` already gives a promise: to know that a
formula is the one violated, check it alone (Yu, Manolios and Lamport 1999 describe what TLC reports of each kind of
property, and it names none it can be held to).

## Decision

### D1. A models manifest binds nothing of this repository

Read again for this record, the judge of a models manifest reads: the manifest; every `.tla` and `.cfg` of the
manifest's directory; the eight modules of the semantics, which it carries and stages into every run
(`document_model::SEMANTICS_MODULES`); and the pinned tools. No path of this repository is read, and
`sce-build/tests/fixtures/formal_consumer` is judged from a copy outside the tree to hold that.

What a consumer's manifest is bound to is therefore the judge's revision and nothing else: the keys of
`schemas/sce-formal-models.v1.schema.json`, the rules of `models::declared` (every module and configuration of the
directory declared, a holding run recording its distinct states, each part taken out by a run), and the semantics
modules of that revision for a module that instantiates them (D6).

### D2. One manifest is one judgement, with one exit

A repository with several manifests, one in each directory of models, runs the judge once for each.
`--manifest` names one file. A directory is a universe of modules: a module of one name may differ between two
directories, `--only`, `--shard`, `--units` and `--record` are of one manifest, and a judgement leaves with one
status and one diagnostic record. A manifest in a directory under another's reads nothing of the one above.

Where a traces manifest's map module (D9) extends models that another directory holds, the entry names that
directory in `library`, and the judge stages its modules beside the manifest's for that entry's runs, as TLC reads
a library path. A models manifest has no such key: every module its runs read is declared by it or read by a module
it declares.

### D3. The judge's exit is its own, and TLC's statuses are what it reads

| The judge leaves with | Record | It means |
|---|---|---|
| 0 | none | every run answered as the manifest declares |
| 1 | `formal/declaration` | the manifest is not as its directory is; no tool was run |
| 1 | `formal/verdict` | a tool ran and a run answered otherwise than declared; each is a line of the record |
| 15 | `formal/tool-unavailable` | a tool is missing or is not the one pinned; nothing was judged, and this is no pass |
| 16 | `formal/tool-out-of-memory` | a tool ran out of the memory it was given; nothing was judged, and this is no pass (its own status since 2026-12-18, ADR 0146 D1) |
| 17 | `formal/tool-undecided` | a clock ended a tool before it decided; nothing was judged, and this is no pass (ADR 0217 D3) |

TLC's exit status is an input of the judge, never its exit. For each run of a models manifest:

| Declared | TLC must answer |
|---|---|
| `expect: holds` | 0, and the count of distinct states the run records |
| `expect: violates` with `invariant: I` | 12, naming `I` and no other invariant |
| `expect: violates` with `property: P` | 13; and, where the configuration checks another property beside `P`, a violation (12 or 13) of `P` checked alone (D4) |
| a `promise` said `broken` | a violation (12 or 13) of the promise checked alone |
| `expect: incomplete` | an action that leaves the variable named unassigned |

The pinned TLC answers 13 for a temporal property and for an action property (`[][A]_v`) alike, and 12 for a
conjunct `[]P` of a property whose `P` is a state predicate, which it checks as an invariant. 150 is SANY refusing a
module (D5); any other status judged nothing and is reported with the status.

The tools are the judge's (ADR 0146, D3, unchanged): TLC, Apalache and the Java they run on are pinned by digest in
`sce-build/src/formal/toolchain.json` and installed by `sce-codegen formal install`. A manifest that names a tool is
refused. A consumer pins one thing, the revision of this repository.

The output is unchanged (ADR 0146, D1; `SCE_ERROR_CONTRACT.md` section 10.2): one line a run, `ok   <run>: ...` or
`FAIL <run>: <why>`, and with `--error-format=json` the lines are the one record's.

### D4. A property violated among several is judged alone

A violating run that names `property: P` may check other properties beside it. The run is judged twice: its
configuration as written, which must answer 13; then the same configuration with its invariants and properties
replaced by `P` alone (`models::promise_only`, which judges a promise so), which must answer a violation. Where
`P` is the only property the configuration checks, the first run is the judgement, as before.

The first run says the configuration as a person runs it finds a violated property and no violated invariant. The
second says the violated one is `P`. A declaration that names a property that holds, beside one that does not, is
refused: `expected a violation of P, and checked alone TLC answered 0: the violation is of another property the
configuration checks`.

### D5. A module SANY refuses is refused by what SANY said

Where TLC leaves with 150, the run's line is SANY's report: the module it was reading and each error with its
place (`tlc::sany_report`), in the record and not on the detail stream alone. This holds for a run of a models
manifest and for a trace module, whose map a person wrote.

### D6. A generated module names the semantics it was written against

Every module `sce-codegen model` writes (the document's module, its flat module, its assumptions module and its
timed module) carries, after its head comment, the line

    \* sce-semantics-sha256: <64 hex digits>

the SHA-256 of the names and the texts of the semantics modules the generator carries. Before it runs a tool, the
judge compares that line with the digest of the modules it carries itself, in every module of the manifest's
directory and of an entry's library. A module that names another digest, and a module that says it was written by
`sce-codegen model` and names none, is `formal/declaration`:

    Transport.tla was written by sce-codegen model against other semantics modules than this judge carries (it
    names 3f2a..., and the judge's are 9c41...): regenerate it at this revision

The digest is of the semantics, not of the generator. A module written by an older generator against the same
semantics is still a module over them, and whether it is the module this generator writes of the document is a
question of regeneration (a drift check), not of the judge. The digest is of the whole text, comments among them:
a reading that left comments out would be a second lexer's opinion of what a comment is, and a regeneration costs
one command.

A module written by hand that instantiates the semantics carries no line, and is held by D5.

### D7. A trace judgement is rows, a map and a configuration, and the judge owns the cursor

One function writes the trace module of a door's run, of a link table's run and of an event run (D9)
(`traces::cursor::module`). It is given the rows, the definition of `TraceStep`, the predicate the run starts in,
and, where the kind has them, the steps the run does not record and the model's next-state relation. It writes:

    VARIABLE traceCursor
    TraceSteps == << row, ... >>
    TraceStep(e) == <the map>
    TraceInit == <init> /\ traceCursor = 1
    TraceNext ==
        /\ traceCursor <= Len(TraceSteps)
        /\ \/ /\ TraceStep(TraceSteps[traceCursor])
              /\ traceCursor' = traceCursor + 1
           \/ /\ <hidden>(TraceSteps[traceCursor])
              /\ UNCHANGED traceCursor
        /\ (<next> \/ UNCHANGED <vars>)
    TraceUnfinished == traceCursor <= Len(TraceSteps)

One function reads TLC's answer (`traces::judged`, unchanged): 12 with `TraceUnfinished` alone violated is the run
accepted; 0 is the run refused at the furthest place the cursor reached in the graph TLC wrote; an invariant of
the configuration violated is the run refused at the step that broke it; anything else judged nothing.

A kind of run is then three things: how its file is read into rows, its map, and how its configuration is made.

| Kind | Rows | Map | Hidden steps | Next conjoined |
|---|---|---|---|---|
| `doors` | the run trace's `handles`, entries numbered by the judge | the judge's, over `HostHandle` | none | no: each disjunct is one action of the model as written |
| `links` | the run trace's link steps, dials and instances numbered by the judge | the judge's, over `LinkChannel` | none | no, likewise |
| `events` | the event run's events as they are | the repository's module (D9) | the map's `hidden` | yes (D10) |
| `traces`, `observed` | the run trace's steps, each value typed by the model | the judge's, over `AppendixD` | `Due`, `Arrive`, `Call` | no |

The document's trace module is the same cursor and is not written by the shared function: it carries Apalache's
types on every definition, a second invariant for the search Apalache makes alone, and its hidden steps are of the
environment and not guarded by the row. Its text stays where its types are derived
(`traces::trace_module_to`); what it shares is the reading of the answer and the declarations of D12.

### D8. The event run format

An event run is a file of JSON Lines (`schemas/sce-event-run.v1.schema.json`, `pre-release`), written by the
repository's recorder or by hand, never by SCE.

- The first line is the header: `{"v": 1, "lost": 0}`, perhaps with `"constants": {"Name": value, ...}`. `lost` is
  how many events the recorder could not keep. A run that lost one judges nothing and is refused as a declaration:
  a gap may hide the event that breaks the model.
- Every other line is one event, an object with `"event"`, its kind, and whatever fields the kind has. The places of a
  run count its events from 0, the header left out. No line is empty, and a run of no event shows nothing and is
  refused.
- A value is a string of printable ASCII (the characters a module of TLA+ is written in), an integer TLC holds (32
  bits, signed, written with no fraction and no exponent), a boolean, a list or an object of values. The judge writes
  each into the trace module by its structure: an object as a record, a list as a sequence, and either with nothing in
  it as the function of no argument, which is one value in TLA+. A key is written as a record's field, so it is an
  identifier of TLA+ and no word TLA+ keeps. `null` and a number with a fraction are no value: a field that has none
  is left out.

The schema is of one line, a file of JSON Lines being no one JSON value: that the first line is the header and that no
line is empty are the reader's to hold. The words TLA+ keeps are stated in the judge and, since a schema imports
nothing, in the schema, and a test holds the two lists equal.

A header's constants are what the recorder knows before the run starts. What depends on the run is computed from
its events by the map module (D9), in TLA+.

### D9. `events`: a run of a hand-written model, through a map module

A traces manifest's `events` declares event runs. Each entry names:

- `trace`: the event run, a `.jsonl` file. Every `.jsonl` of the directory of a declared event run is declared.
- `module`: the map module, beside the manifest. It extends the model.
- `config`: a configuration of the map module. Its CONSTANTS are read; the judge writes the rest.
- `library` (optional): directories, relative to the manifest's, whose modules the map module reads (D2). A module is
  read from one place: one of a name that the manifest's directory or another library has too is refused, and so is a
  path that is not relative or is no directory.
- `map`: the names of the map's operators, each defined by the map module or by a module it reads with no prefix (one
  it extends, or instantiates under no name): `init`, the predicate the run starts in; `step`, of one argument, the
  action an event maps to; `hidden` (optional), of one argument, the steps the run does not record that may be taken
  before that event; `next` and `vars`, the model's next-state relation and the tuple of its variables, or its one
  variable (D10); `events` (optional), a constant the map module declares, which the judge gives the run's events as a
  sequence. A name that is not defined, or is defined of another number of arguments, is refused before a checker
  runs.
- `project` (optional): D11.
- `altered`, `unaltered`, `refused_at`: D12.

The judge writes `<module>Run`, which extends the map module, `Integers` and `Sequences`, by D7, with
`TraceStep(traceRow) == <step>(traceRow)`. Each constant it gives is substituted in the configuration: a header's and
a projection's by a definition of that module (`Name <- TraceGiven_Name`), and the events' by the rows themselves
(`<events> <- TraceSteps`). A constant the configuration gives too is refused, and so is one given twice and one the
modules do not declare. The names of that module are the judge's (`traceCursor`, `traceRow`, `TraceSteps`,
`TraceStep`, `TraceInit`, `TraceNext`, `TraceUnfinished` and every `TraceGiven_`): a module the map reads that defines
or declares one is refused, and so is a file named `<module>Run.tla`.

The map may declare variables of its own, start them in `init` and step them in `step` and `hidden`: what a call
is waiting for between its begin and its return is the map's to remember, not the model's.

TLC alone judges an event run. A hand-written model gives no types for Apalache to read, as a door's does not.

### D10. Every step the checker takes is a step of the model

`TraceNext` is conjoined with `<next> \/ UNCHANGED <vars>`. A step the map names that is neither a step of the
model nor a step that leaves the model's variables as they were has no successor, and the run is refused at the
event that asked for it. So an accepted run is a behaviour of the model for any map, and the map can make the
judge refuse too much and never accept too much.

An event that is no step of the model maps to `UNCHANGED <vars>`. An event that is two steps of the model is a
hidden step and a recorded one.

### D11. A run of several sessions is read once for each

Where the model is of one session and the run holds several, the entry names `project`: `{"field": F, "constant":
C}`. The run is judged once for each distinct value its events give `F`, in the order they first appear, with the
map module's constant `C` given that value. Every event is in every reading; the map decides what an event of
another session is to this one. The run is accepted when every reading accepts it, and refused at the earliest
event any reading refuses. A run none of whose events has `F` is refused as a declaration.

### D12. What a run declares, and what its altered runs do

The declarations of an event run are those of every other kind of run.

- A run with no `refused_at` must be accepted. A run with `refused_at: n` must be refused at the event at place
  `n`, and has no altered run: it is a control, the run of a defect.
- `altered` lists runs with one field of one event given another value: `{"at": n, "event": K, "field": F,
  "value": V}`. The event at `n` must be of kind `K`, `V` must differ from what the run says, and the altered run
  must be refused at `n`. Accepted, or refused later, the event says less than the judge needs (ADR 0115, D4).
- An alteration whose field is read at a later event names it: `"refused_at": m` with `m` after `n`, and
  `"why"`, which says where the field is read. The begin of a call whose effect the model takes at its return is
  the case. It must then be refused at exactly `m`.
- Every kind of event an accepted run holds has an altered run, or a line of `unaltered`: `{"K": "why no change
  of it is refused"}`, for a kind that is no step of the model. A kind with both is refused.

### D13. The surfaces

`schemas/sce-event-run.v1.schema.json` is added, `pre-release`, with its status constant beside its reader
(`sce-build/src/formal/event_run.rs`) and a row of `SCE_WIRE_CONTRACTS.md`. The reader is in the judge's module and
not beside the run trace's and the observed run's: SCE writes no event run, a runtime reads none, and the judge is its
one reader. The traces manifest's `events` is an addition the `pre-release` surface takes without a `v` bump, as
`observed`, `doors` and `links` were. The models manifest's shape does not change; what a `property` beside others
means does (D4), and what `refines` may name (D14), and its schema says both.

### D14. What a model refines is any other module of the manifest, and `abstract` says only that a module has no run

Refinement is a relation between two specifications, and it is transitive (Abadi and Lamport 1991): in a chain where A
implements B and B implements C, B is refined and refines. That a module has no run of its own is another fact. The
two are told apart.

- **`refines` names any module the manifest declares**, abstract or with runs of its own, and that module may refine a
  third. Refused by name: a module the manifest does not declare (`M: refines N, which the manifest does not
  declare`), and a module that refines itself, in one step or through others, said of each module on the circle (`M:
  refines S, which refines M: a module is not what it refines`). A model names one module, so what a manifest can
  write is chains that meet, never a module with two promises: a module that is a behaviour of two declares one as its
  promise and checks the other as a property, which ADR 0115 D5 gives a run that breaks it.
- **`abstract` says that a module has no run of its own**, and everything that followed from that stays: nothing
  judges it from above, so it is short and read whole by a person (ADR 0115 D1), the isolation judge holds it whole
  (ADR 0115 D11), it has no invariant to prove, and something refines it. It refines nothing: a refinement is shown by
  a run that checks it, and a module with such a run is a model (`S: an abstract module has no run that checks what it
  refines`). Before this record the judge took an abstract module that named another, and no run checked what it said.
- **What the requirement guarded, and what guards it for a model with runs.** Read from the judge and from ADR 0115,
  asking that the refined module be abstract gave three things. *It is declared*: now a rule of its own. *It is a text
  held whole*, against a promise weakened in the commit that changes the code: a model with runs is held from both
  sides and not by its text. Narrowed, it is refused by the run of what refines it; widened, by its own holding runs,
  which check its properties at recorded counts of states, each property with a run that breaks it and each part with
  a run without it (ADR 0115 D5; a model with no holding run is refused). What a user relies on at the top of a chain
  is an abstract module, whole, or the properties a model's holding runs check, and the isolation judge holds both as
  it did. The specification of a model in the middle is mechanism. *It has no part*: an abstract module has no run, so
  no constant of it can be a part, and a model with runs has parts. A holding run of a refining model whose
  configuration gives a part of a refined model another value than the one that keeps it in checks the promise of less
  than that model, and is refused (`M.cfg: holds, with ['Gate'] taken out of S, which M refines`), for every model
  along the chain. The judge reads the configuration: a constant named as a part of a refined model is that part, as
  it is in TLA+ for a module that extends the model, or instantiates it with no substitution for the constant; a
  substitution written in an `INSTANCE` is text of the module, read with the mapping. A run that takes a part out is
  not held to this. It says whether the promise is broken or kept, as before, and where the refined model has the part
  too, "kept" with its reason is how a run says that the two weaken together.
- **What a `refines` makes the judge run does not depend on what is refined.** The judge builds no run from `refines`.
  The module states the refinement as a temporal property, the `promise`, by extending the refined module or
  instantiating it under the mapping; every holding run checks it; a run that takes a part out is checked again with
  the promise alone where it says broken or kept. No step of that reads whether the refined module is abstract, and
  none is changed.
- **Not judged, as before**: that the property `promise` names states the specification of the module `refines` names.
  It is a definition of the module, read by a person and held by the isolation judge as a property a holding run
  checks.

In this repository nothing is declared again. Every module refined in `docs/formal/models.json` is abstract and has no
part. The three timed modules extend their untimed modules, and what `TimedRefines` states is Appendix D's
specification with its fairness earned from the clock, so `AppendixD` is the module they name.

## Consequences

- A repository reads the runs of any code against a model it wrote, by writing a map module and a manifest. It
  writes no cursor, no acceptance invariant, no program that runs TLC and no reader of TLC's output.
- The door's and the link's trace modules are written by the function a consumer's is. Their text does not change.
- A manifest written for one configuration shared by a holding and a violating run is judged as written.
- A generated model kept from another revision is refused before a tool runs, by a line that says what to do.
  Every committed generated model gains one line, and a change of a semantics module moves that line in each:
  `regen-formal-models` writes them.
- The traces judge still admits Apalache before it reads which kinds of run a manifest declares, so a manifest of
  event runs alone needs it installed though no run of it is asked. That is as it was for a manifest of doors'
  runs alone, and is not changed here.
- A promise may be a model with runs of its own, and a chain of refinements is declared as it is. A manifest this
  judge took is taken still, but for one shape: an abstract module that names what it refines, which no run checked.

## Alternatives rejected

- **Map TLC's place of a violated action property back to the property's name.** The place is of a formula, not
  of a name: two instances of one module print one place, a property that is a conjunction is reported by its
  conjunct's place, a temporal property by none. Resolving a place to a name is SANY's work, and a second reading
  of TLA+ in the judge is what ADR 0179 refused.
- **Check the configuration without the property, and require that it holds.** It says more (that nothing else is
  violated) and asks more than a run that names an invariant is asked: TLC stops at the first violation, so no
  violating run is held to what lies past it. Checking the property alone is the rule a promise already has.
- **`--manifest` given several times.** The exit, the record, `--only`, `--shard` and `--record` are of one
  manifest; a loop in the consumer's gate is what this repository's own gate is.
- **The consumer pins its own TLC.** Rejected by ADR 0146, and nothing here changes the reason.
- **A check that every constant of a semantics module has a substitution in a module that instantiates it.** It
  names the fault more finely, but it must read the substitutions of an `INSTANCE`, which end where an expression
  ends: a parser of TLA+ expressions. It also sees only a change of the constants, and a change of what a table
  means is as stale. D5 covers the hand-written module that this would have covered.
- **Stamp a generated module with the generator.** Every committed model would move with every generator source,
  the reason the sourcemap and the saved state carry none (`SCE_WIRE_CONTRACTS.md`).
- **Let a consumer's trace module keep its own cursor and acceptance, and have the judge only run it.** The judge
  would then accept whatever a module's invariant says, and the refusal point would be read from text a module
  prints. The cursor is the part of the method that is the same for every model.
- **Check that the map refines the model as a temporal property of the trace module.** TLC stops at the accepting
  violation before it checks an implied action of the last step, and with several workers the order is not fixed.
  Conjoined with the next-state relation, the condition is part of what a step is.
- **The judge runs a consumer's program to lower a run.** The judge would run code it does not pin. What a run
  needs computed is computed in TLA+ by the map module, from the events the judge gives it.
- **Express the document's, the door's and the link's maps as map modules on disk.** Each reads the run trace
  format through a lowering the judge does in Rust (rows numbered, values typed), and a module of this repository's
  `docs/formal` that no manifest's run declares would be refused by the models judge. They are the same module
  through the same writer (D7); the map is where its lowering is.
- **A mark on the refined module that lets it have runs** (the consumer's other form). The manifest says which module
  is refined in one place, the `refines` of the model that refines it, and the judge reads it there for an abstract
  module already (`an abstract module nothing refines`). A mark on the refined module would say it a second time, with
  a rule to hold the two equal: a marked module nothing refines, an unmarked one something does. `abstract` stays a
  mark because nothing else says it: that a person reads the module whole and no run is its own.
- **Read `abstract` off a module with no run.** A model whose runs were taken out would become a promise held by
  reading alone, with nobody having said so.
- **Hold a refined model whole, as an abstract module is held.** A model with runs holds the actions its violating
  runs put in place of its own, and its bounds; a change of any of them beside the configuration that uses it would be
  refused. What a user relies on is held already (D14).

## Order of work

Each step lands with a test that fails without it.

1. This record.
2. D4 and D5 in `models.rs` and `tlc.rs`; the consumer fixture gains a run that violates one of two properties.
3. D6: the line in the generator's four heads and the judge's refusal. The committed models are regenerated by the
   landing (`regen-formal-models`), not by this change.
4. D7: `traces::cursor`, with the door's and the link's modules written through it, their text unchanged.
5. D14: the rules of `refines` and `abstract` in `models.rs`.
6. D8: `formal/event_run.rs`, its schema and its registry row.
7. D9 to D12: `traces::events`, the manifest's schema, the fixture `sce-build/tests/fixtures/formal_events` (two
   services composed, a map module, an accepted run of two sessions with its altered runs, and two controls), and
   the gate.
8. `docs/formal/README.md`: what a consumer writes.

## Sources

Pressler, *Verifying Software Traces Against a Formal Specification with TLA+ and TLC*, 2018. Cirstea, Kuppe,
Loillier and Merz, *Validating Traces of Distributed Programs Against TLA+ Specifications*, SEFM 2024. Abadi and
Lamport, *The Existence of Refinement Mappings*, Theoretical Computer Science 82(2), 1991. Lamport, *Specifying
Systems*, 2002 (chapter 14, TLC; section 4.2, instantiation). Yu, Manolios and Lamport, *Model Checking TLA+
Specifications*, CHARME 1999. TLC 1.7.4 as pinned when this was written (`tlc2.output.EC`, the statuses of D3, read from
the pinned jar); the commit `932d35ec2b9f` of its 1.8 line, pinned since 2026-12-10, keeps those statuses (its
`tlc2.output.EC`, read from its source).
The rest is this repository's own record (ADR 0146; ADR 0115; `sce-build/src/formal/traces.rs` and
`traces/door.rs` as of 11ee6d3696a).
