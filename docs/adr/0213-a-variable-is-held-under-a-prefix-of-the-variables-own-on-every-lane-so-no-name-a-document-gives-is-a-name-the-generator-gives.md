# ADR 0213 — A variable is held under a prefix of the variables' own on every lane, so no name a document gives is a name the generator gives

- Status: Accepted (2026-12-08) and implemented, under the owner's standing rule: the most long-term correct,
  textbook structure, cost ignored, decided and not asked. Every step of "Order of work" has landed, 1 to 8e
  (2026-12-08 to 2026-12-09), and so have the amendments D13 and D14.
- Requested by: a downstream consumer's claim, its item 29. A `datamodel="sce-static"` machine that declares
  `<data id="session_id" sce:type="string[36]" expr="''"/>` passes `sce-codegen check`, and the Rust machine
  generated from it does not compile: one struct declares `session_id` twice (E0124). The consumer renamed its
  variable. It asks that a name a document may use not depend on what one lane happens to generate.
- Amends: docs/SCE_ACCEPTED_SUBSET.md section 2.15 (the Rust paragraph: how a variable is held and read), and adds
  its section 2.14.2 (D9).
- Related: ADR 0097 (generated code is a build output), ADR 0098 (the values a parent hands a child).

## Context

Under `datamodel="sce-static"` a variable is a native member of the type the generator writes for the machine, and
that type also holds what the generator needs: the session's id, the host's actions, the queues, the invoked
children. Two parties name members of one type. The generator's names are fixed by its templates and its runtime;
the document's are whatever the author wrote, within the grammar of an identifier.

What each lane did before this record, read from `StaticTarget` (`sce-build/src/forge/static_lowering.rs`) and
the templates:

| Lane | The member that holds a variable | The function a host reads a published one through | State |
|---|---|---|---|
| Rust | `<snake_case id>`, a field of `<Machine>Policy`, and a local of that name in its constructor | `<snake_case id>()`, asked of nothing | **Shared.** Fixed here (step 2) |
| C++ | `v_<snake_case id>`, a member of the policy | the author's spelling, withheld where the type has the name (`reader_is_taken`) | Separate |
| C11 | `v_<snake_case id>`, a member of `<machine>_policy_t`, reached as `sm->policy.v_<id>` | `<machine>_get_<id>`; the generator writes no function named `get_…` | Separate |
| Kotlin | `v<PascalCase id>`, a private field of the machine | a property in camelCase, withheld for a reserved word and where the class holds the property (`kotlin_machine_holds_property`) | Separate |
| Go | `v<PascalCase id>`, an unexported field of the policy | `<PascalCase id>()`, withheld where the type has the name | Separate |
| Python | `v_<snake_case id>`, an attribute of the policy | a method of the author's spelling, withheld where the type has the name | Separate |
| Swift | `v<PascalCase id>`, a property of the machine | camelCase, withheld where the type has the name | Separate |
| Interpreter | a global of the session's script scope under the author's id (`JsTarget`) | the engine's variable read, by the id | **Shared** with the lowering's, the library's and the engine's names. Fixed here (step 5, D11); the language's own names are left open (step 5b) |

Rust was the one compiled lane that wrote the author's name bare, and it wrote it into three namespaces the
generator also names in:

- **The fields of the policy.** The template declares `session_id`, `actions`, `script_engine`,
  `pending_invokes`, `sce_inputs`, `sce_now_ms`, `test_context` and a dozen more, and fields built from an invoke's
  id (`child_<id>`, `invoke_starts_<id>`, `pending_done_invoke_<id>`). A variable of one of those names is a field
  declared twice: the claim.
- **The locals of the constructor.** Each variable is computed into a local of its name before the struct is built,
  beside the parameters `session_id`, `actions`, `script_engine`, `map_seed` and `deployment`. A variable of one of
  those names rebinds the parameter before the generator reads it.
- **The functions of the policy.** A published variable got a reader of its name whatever the policy already had. A
  variable `build` or `actions` is a function defined twice; one named as a function of the runtime's trait
  (`initial_state`, `within`) compiles, and a call on the policy then reaches the reader and not the trait's.

`sce-codegen check` passed all of them. It holds a `<data id>` to the grammar of a code identifier and to the
reserved words of the two lanes that write the name bare where a host reads it; it asks no lane for the names its
generator uses, and should not have to.

Reading the other lanes for the same fault found four more places where one name can be given twice. None is the
claim, and each is in the table of "Order of work":

- **A reader spelled as another variable's member.** The reader of a variable `v_x` is `v_x`, the member that holds
  a variable `x`. On Kotlin and Swift that is a property declared twice (`vX`); on Python the attribute hides the
  method without a word, so a host that reads one variable is answered with the other. C++ withholds it only
  because the scan of its templates reads `seed.v_{{ … }}` as a name built on `v_`. Rust, Go and C11 cannot meet
  it: a function and a field are apart, an exported name is not an unexported one, and `get_` is on every reader.
- **A fixed field in the shape of a built one.** The Rust policy declares `child_session_id` beside the fields it
  builds as `child_<invoke id>`, so an `<invoke id="session_id">` declares it twice. The fixed field is written
  once and read nowhere.
- **Two ids one fold makes equal.** `countMax` and `count_max` are two variables to the document and one member
  (`v_count_max`) to a lane that folds to snake_case; an id of underscores alone folds to nothing on a lane that
  folds to PascalCase. Both names are the document's, so this is not the generator's namespace, but it is the same
  kind of fault: a document the grammar accepts and a lane cannot hold.
- **The Interpreter.** A variable is a global of the script scope, beside the names the lowering installs there and
  the language's own.

## What the textbooks say

A translator that writes names of its own into a scope the source also names in must keep the two sets disjoint by
construction, not by a list of exceptions. The standard forms are a reserved spelling for one side (ISO C 7.1.3
reserves `__x` and `_X` for the implementation; yacc prefixes its own with `yy`; protoc's C++ member for a field
`foo` is `foo_`), a scope of its own for one side (a record inside the record), and renaming at expansion (hygienic
macro expansion, Kohlbecker et al. 1986, where the expander renames a binding so that it cannot capture). All three
make a collision impossible for every input; none asks the author to know the translator's names.

A list of refused names is the other family (a language's reserved words). It is right where the set is small,
closed and part of the language's definition. It is wrong for a generator's internals: the set is large, differs by
lane, and changes with any edit to a template, so a document valid today is refused after an edit its author never
sees.

## Decision

- **D1. A document's name and a generator's name are never in one namespace under one spelling.** A name a document
  gives reaches generated source in one of three forms and no other:
  1. *with the variables' prefix*, wherever the generator also names: the members of the type that holds the
     machine, and the locals of the function that builds it;
  2. *as the author spelled it* (in the lane's case), in a namespace that holds the document's names alone: the
     type of a snapshot's data, of the values a parent hands a child, of the values a deployment supplies, and the
     keys of a saved state;
  3. *as the host's reader*, in the type's functions, where the type has no member of that name. Where it has
     one, the reader is not written. The variable is still read, under the author's name, through form 2.
- **D2. The prefix is the one six lanes already use.** `v_<snake_case id>` on Rust, C++, C11 and Python,
  `v<PascalCase id>` on Kotlin, Go and Swift. Rust moves to it: the field of the policy, the local of the
  constructor, every read and write a lowered statement makes, and the fields of `<Machine>Inputs`.
- **D3. A host reads what it read.** On Rust, `policy.<snake_case id>()`, `snapshot().data.<snake_case id>`,
  `<Machine>InvokeParams.<snake_case id>`, `<Machine>Deployment.<snake_case id>` and the keys of a saved state keep
  the author's spelling. The templates spell them from the variable's id, not from the member's name.
- **D4. The generator's names are read from the generator.** No list is written by hand.
  `reader_names::reserved` reads every function the templates and the runtime of a lane declare;
  `reader_names::rust_policy_methods` reads the functions of the Rust policy alone (the `impl` blocks of the
  policy, the templates included into them, and the runtime's trait), because Rust keeps a type's functions apart
  from its fields and from the functions of the other types its templates write; `reader_names::rust_policy_fields`
  reads the fields of the policy struct; `kotlin_machine_properties` reads the properties of the Kotlin machine.
  `reader_names::machine_members` is all of them for a lane. A member the generator gains is held by the edit that
  adds it.
- **D5. The generator names nothing in the variables' prefix.** A test over `machine_members` holds every lane to
  it: no name the generator gives is the member of a variable, and no fixed half of a name it builds from a
  document id can begin one.
- **D6. On Rust a reader is withheld for a function of the policy, and for a name that begins `sce_`.** The first
  is D1 form 3. The second is the generator's own prefix for what it builds beside the templates
  (`sce_rebuild_view_<variable>`), which no template text shows.
- **D7. A reader spelled as a variable's member is withheld where the two are one namespace.** On Kotlin, Swift,
  Python and C++ the reader of `v_x` (`vX`) is not written, because that is what a variable `x` would be held in,
  whether or not the document declares `x`: a reader does not come and go with another variable's declaration.
  `StaticTarget::holds_a_variable_as` answers it from the target's own spelling of a member. Rust, Go and C11
  write the reader: there it cannot meet a member.
- **D8. Nothing is refused for being a name the generator gives.** No diagnostic is added for it and none changes.
  A document may name a variable anything the grammar of a code identifier accepts, less the reserved words of the
  languages that write the name in form 2 (`validation/reserved-code-identifier`, as before; those are the
  language's words, not the generator's), and less what "The Interpreter" below adds for the same reason: the
  words ECMAScript reserves, the Interpreter's language being asked as the other seven are, and an id that begins
  with `_`, which SCXML keeps for the processor. Neither is a name the generator gives. The one refusal this
  record adds between two names of the document's own is D9.
- **D9. Two names of one kind differ in snake_case, in camelCase and in PascalCase, and each of the three
  spellings of a name is a name.** It is a rule of the document language, stated without a lane, and a document
  that breaks it is refused where it is read, for every lane and for none, as `validation/folded-code-identifier`
  with the two names, the fold and the shared spelling in its message and a rename as its repair. "Two names a
  fold makes equal" below has the two ways weighed, the kinds of name it holds and the names other rules hold.
- **D10. A forge Procedure holds what its document names as a machine holds a variable, on every lane.** A datum
  and a helper are the member a statechart's variable is on that lane (`v_<snake_case name>` on Rust, C++,
  Python and C11, `v<PascalCase name>` on Kotlin, Go and Swift; `forge::generator::procedure_member`, held to
  `StaticTarget::field_name` by a test), in the procedure's record and among the parameters a caller gives by
  position. No template names anything so spelled. The setter a host calls and the parameter a host may name
  keep the author's name. "A forge Procedure" below has what was reached on each lane.
- **D11. Under the Interpreter a variable keeps its id, and every other name written into the script's scope
  holds a `$`.** The library, the turn's sample, the function the engine asks at an event's door and every name
  the lowering binds are spelled with a character no id has, and the `<data>` that installs the library takes
  an id the document writes nowhere. No variable is refused for its name there. "The Interpreter" below has what
  was read, the two ways weighed and what stays open.
- **D12. A name built from a typed host-run invoke's id stands behind a half no fixed name begins.** Where the
  typed completion stands among the engine's own functions it is `complete_invoke_<id>` (Rust, C11) or
  `completeInvoke<Id>` and `postCompleteInvoke<Id>` (C++, Kotlin), and C11's records are
  `<machine>_invoke_<id>_request_t` and `<machine>_invoke_<id>_result_t`. The runtime's names do not move.
  `start_<id>`, `cancel_<id>`, the records of the other lanes and the completions of Go, Swift and Python, which
  stand where nothing fixed begins as they do, keep their names. "What a lane builds from an invoke's id" has
  the two ways weighed on the seven lanes.

## Two names a fold makes equal (D9)

`countMax` and `count_max` are two variables to the document. A lane that writes snake_case holds both in
`v_count_max`: Python assigns one attribute twice and says nothing, and the others declare a member twice. A
variable `_` has no PascalCase or camelCase spelling at all. Both names are the document's, so D1 does not reach
it. Two ways close it.

**(a) Make each lane's spelling injective.** It is the better way if the name a host reads for an ordinary
variable stays what it is, and it cannot:

- A lane's convention is not its choice. Rust warns on a member that is not snake_case, Go exports only a name
  that begins with a capital, and a Kotlin or Swift host expects a property in camelCase. On a snake_case lane a
  host reads `count_max` as `count_max()` (the spelling is the identity on a lower-snake id) and reads `countMax`
  as `count_max()` (the convention, and what every machine generated so far declares). Those two requirements
  already give the two names one spelling. An injective spelling has to move one of them.
- Moving it for every document: the spelling keeps a lower-snake id and writes any other after a mark no
  lower-snake id holds, as `model::invoke_identifier` does for an invoke's id. Then `expiresAt` is no longer read
  as `expires_at()`. Of the 1,597 `<data id>` of the committed `sce-static` documents 95 (6%) are not lower-snake
  (`expiresAt` of `request_life.scxml` is one); their hosts would change for a pair no committed document
  declares. An invoke's id can be escaped because what a parent builds from it are members of the machine's own;
  the one place a host writes a name built from it is the typed host-invoke interface (step 8b).
- Moving it only where the document declares the pair: the name a host reads for `countMax` would then depend on
  whether some other variable is declared, so adding a variable renames a reader its author did not touch. D7
  rejected a reader that comes and goes with another declaration for the same reason.
- A name a fold leaves nothing of (`_`, `__`, and `_1x`, which is `1x`) needs an invented spelling in either
  form. A statechart's state may be named `_` because a state id is W3C's name and a conforming document is not
  refused (section 2.14.1 spells it `_Blank`); a variable's id is held to a grammar of SCE's own, and no host
  would guess the invented reader.

**(b) Refuse it, by a rule of the document language.** Taken. The rule:

> Two names of one kind declared in one scope differ in snake_case, in camelCase and in PascalCase, and each of
> those spellings of a name is itself a code identifier.

- **It names no lane and is read off none.** The three folds are `to_snake_case`, `to_camel_case` and
  `to_pascal_case` (`sce-build/src/filters.rs`), asked whatever any template writes. `check`, `check --lint`
  and every `--language` give one answer, and an edit to a template cannot change which documents are valid. This
  is what "Considered and rejected" asks of a refusal: the three conventions are a small, closed set fixed by the
  languages, not the generator's internals.
- **The dependency runs from the lanes to the rule.** A lane spells a name of a held kind as written or by one of
  the three folds, with or without something added. `name_folds::assert_no_spelling_joins_what_the_folds_keep_apart`
  holds each such spelling to that over every identifier of up to four characters of the shapes a fold tells
  apart: the member and the reader of a variable, the method of an action, the parameter of an argument and the
  types named from an alias, on all seven lanes. A lane that takes up a fourth convention fails there.
- **Three folds, not one coarser equivalence.** Comparing names with their case and underscores dropped refuses
  `countmax` beside `countMax`, which no convention joins. The three folds refuse exactly what some convention
  joins, and the refusal can show the spelling. camelCase joins no pair PascalCase leaves apart; it is asked
  before it so that a refusal names the convention an author is likelier to be reading, and it is the fold a name
  of underscores alone is nothing in.
- **The precedent.** protoc refuses two fields of a message whose lowerCamel JSON names are one, whatever
  language is generated; Smithy requires the members of a shape to differ without regard to case; Nim makes the
  fold part of what an identifier is. Each puts the rule in the interface language because the generated
  languages cannot each be asked.
- **A code of its own.** `scxml/generated-name-collision` (a statechart's states, history states and events) and
  `validation/colliding-code-identifier` (a forge document's declarations) refuse for every lane at once too, but
  each reads a table of how every lane spells a kind, names the lanes in its message and carries no repair. They
  hold spellings the three folds do not describe (sentinels, escapes, `UPPER_SNAKE`, a machine's prefix) and stay
  as they are. The new code names no lane and carries `rename_duplicate`.

What a document names, and the rule that keeps two of each apart:

| Name | Where two would meet | Kept apart by |
|---|---|---|
| A variable: `<data id>` of a `sce-static` statechart | the members and the readers of one machine | **D9**, scope the owning `<scxml>` |
| A host action: `<sce:action name>` where no seam is imported | the methods of one host interface. `doIt` beside `do_it` was one method declared twice on a snake_case lane, and an overload nobody wrote on C++, Kotlin and Swift where the arguments differed: the table of signatures is keyed by the name as written | **D9**, scope the owning `<scxml>`; a name at several calls is one action |
| An argument: `<sce:arg name>` | the parameters of one method | **D9**, scope the `<sce:action>` |
| An import's alias: `<sce:import as>` | the types a machine names from it (`<Machine><Alias>Enum`, `<Machine><Alias>Record`, C11's `<machine>_record_<alias>_t`), and the members a procedure or a validator holds the units of its imports in (`v_<snake_case alias>`, `v<PascalCase alias>`, step 6c). The aliases of a document are one namespace whatever each imports, as the refusal of one alias written twice has it | **D9**, scope the document |
| A member of a procedure: `<data id>`, `<sce:helper name>` and `<sce:import as>` of a forge procedure | the members of one record (`v_<snake_case name>`, `v<PascalCase name>`, D10), the parameters of the function that builds it and the setters a host calls (`set_<snake_case name>`, `set<PascalCase name>`). A datum, a helper and the unit of an import are one kind: all are members of the one record, so an alias `Frame` beside a datum `frame` is one `v_frame` (step 6c; an alias is asked as an import's alias too, the row above, and a declaration two kinds hold is asked of both). `seedKey` beside `seed_key` is refused before this rule is asked, by the table of `forge/declared_names.rs` (`validation/colliding-code-identifier`: Python's named parameter is the snake_case fold, the one column that table still claims for a procedure's member). `x1` beside `x_1` is one member `vX1` and one setter `setX1` on the PascalCase lanes and two parameters to Python; only Swift refused it, when Swift was generated | **D9**, scope the procedure, for what the table does not claim |
| An enum's variant: `<sce:variant name>` of an enum document | the enumerators of one type (PascalCase on Rust, C++ and Go, `UPPER_SNAKE` on Kotlin, Python and C11, camelCase on Swift) and the cases of every union over the enum. An exact duplicate stays `validation/enum-variant-duplicate-name`. A pair a fold joins passed `check`; the enum's own unit declared one enumerator twice, and each lane's union refused the pair in its own words where a union held the enum | **D9**, scope the enum, whichever `<data>` holds the variant. The refusals of a union's cases are removed |
| A state, a history state, an event | the members of the state and event types | `scxml/generated-name-collision` (section 2.14.1), by each lane's own spelling |
| An invoke's id | the fields a parent builds from it | `model::invoke_identifier`: injective, so nothing is refused. Against the members a lane fixes, and against each other: "What a lane builds from an invoke's id" |
| An input beside a host action | the methods of one interface | ADR 0172, D4 (`reject_input_named_as_an_act`) |
| A host action beside a child's host operation | the methods of one interface | `check_host_operations` |
| A record's field | the members of one record type | written as the author spelled it on every lane, so no fold joins two |
| `<param name>`, `namelist` | nothing: each refers to a variable or to a child's, and declares no name | not a declaration |
| A forge document's declarations | per kind | `validation/colliding-code-identifier` (section 2.14) |
| A `<data id>` under a script data model | the script engine's globals, as written | the engine tells every spelling apart |

Measured before the rule existed, over the 2,344 tracked `.scxml` documents: asked of 1,556 variables, 192 host
actions, 26 arguments, 1,653 import aliases and the 383 variants of 91 enums, it refuses none. The ten tracked
procedures declare 25 data and helpers between them, and no two of one procedure share a fold (read from the
documents, the folds computed beside the generator and not by it).

**What the rule replaced.** Eight places asked, lane by lane, whether two cases of a union were one name: the
unit of a union on each of the seven lanes (`render_union_*` of `forge/generator.rs`: "the cases `dot` and `Dot`
are both the Kotlin class `Dot`", and its like for a Rust variant, a Swift case, a Go constructor, a C++ struct,
a Python class and its proven read, a C11 member) and a machine's own union (`composed_lowering::union_definition`).
Each compared a fold of the variants at generation (a unit's as `generate/unsupported-feature`) and was reached
only by a document that held the enum in a union; the enum's own unit was asked nothing. With the enum held to the
rule where it is read, none of the eight can fire, and they are removed.
`no_backend_spells_two_variants_the_folds_keep_apart_as_one_case` and
`no_backend_spells_two_variants_the_folds_keep_apart_as_one_enumerator` hold each spelling they compared to the
folds in their place. What a union still refuses by name is what is not two variants of one spelling: a case
spelled as a word the language reserves, as a member or a constant the unit has, as the union's own struct, or
read by the name the tag is read by.

## A forge Procedure (D10)

A procedure (`sce:kind="procedure"`) is a forge document, and its names are judged by
`forge/declared_names.rs`, which holds two of the document's names apart and asks nothing about the template's.
On Rust the template declares a struct with the fields `service_handler`, `done_data` and `pending_event_data`
beside one field for each datum and each helper, spelled in snake_case, and a function `execute` whose
parameters are `handler` and then each helper and each input, and which builds the machine in a local `sm`.

**Reached.** `sce-codegen check` passes each of these, and the Rust written for it does not compile or does not
mean what the document says (read from the template; no document of the catalog is one):

- `<data id="doneData" sce:direction="internal">`, and `pendingEventData` or `serviceHandler` as an internal
  datum: the struct declares `done_data` (or the other) twice.
- an input or a helper `handler`: `execute` has two parameters of that name.
- an input or a helper `sm`: `let mut sm` hides the parameter before it is handed over, and the machine is
  handed to itself.

An input or a helper `service_handler` is refused before any lane is asked, by the rule Python's setter put there
(`validation/reserved-code-identifier`), so the two functions `set_service_handler` are not reached.

**Done.** The fields and the parameters carry the prefix. The setter is `set_<snake_case name>`, as it was: it is
what a host calls, and the one name of the struct's own in that shape is the refused one. An input
`pending_event_data` has the setter `set_pending_event_data`. The function of the runtime's trait that takes an
event's data had that name too, which Rust kept apart from the struct's own (`run_procedure` reached the trait's,
a host that wrote `machine.set_pending_event_data(…)` the input's); since step 6d it is
`sce_set_pending_event_data`. `declared_names.rs` no longer claims a spelling for Rust in the scope of a procedure's
members: the fold is the same behind a prefix its measurement cannot see, as a state's is on Go and C11, and the
pair `seedKey` beside `seed_key` is refused for every lane as before, by the lanes that are measured.

**The other lanes (step 6b).** Read from the templates before the move, and not compiled:

| Lane | A datum `doneData`, `pendingEventData`, `serviceHandler` was | Is |
|---|---|---|
| Rust | a second `done_data` of the struct | `v_done_data` (step 6) |
| Python | `self._done_data_`, shifted from the class's own by a list a test derived (`PYTHON_PROCEDURE_MEMBERS`) | `self.v_done_data`; the list and the shift are removed |
| Swift | refused when Swift was generated (`generate/unsupported-feature`, "the name of a member the class has") | `private var vDoneData`; the refusal is removed |
| C++ | `doneData_`, the member the template declares for the done data; `serviceHandler_` and `pendingEventData_` likewise | `v_done_data` |
| Go | `doneData`, a field of `policy` beside the template's `doneData`, `serviceHandler` and `pendingEventData` | `vDoneData` |
| Kotlin | `private var doneData`, in a class whose base holds `doneData`, `serviceHandler` and `pendingEventData` | `private var vDoneData` |
| C11 | `pending_event_data` and `service_handler`, members of the state struct beside the template's; an input `current` of a decision tree, the local the function walks with | `_st->v_done_data`; the parameter `v_current` |

One function spells the member for all seven (`forge::generator::procedure_member`), and
`a_procedure_holds_a_name_as_a_static_machine_holds_a_variable` holds it to the member a statechart's variable
has on the same lane. What each lane does with the other names a document's name reaches:

| Lane | The parameter of the function that builds the procedure | The setter a host calls |
|---|---|---|
| Rust | `v_<snake>`: `execute(handler, …)` is called by position | `set_<snake>`, as it was |
| C++ | `v_<snake>`: by position. It was the name as written, so an input `handler` or `sm` met the function's own | `set<Pascal>`, as it was |
| Go | `v<Pascal>` in `newPolicy` and `Execute`: by position. It was the name as written, beside `handler` and the local `p` | none: the values are handed to `Execute` |
| C11 | `v_<snake>`: by position. It was the snake_case name, beside the function's `_st` and `current` | none: the values are handed to the execute function |
| Swift | `_ v<Pascal>`: the parameters have no label, so a caller writes none | `set<Pascal>`, as it was |
| Kotlin | the name as written: a caller may name an argument, so it is the host's (D1 form 3). `handler` and `sm` are what the wrapper binds itself, and an input of either name is written with a `_` after it (`KOTLIN_PROCEDURE_WRAPPER_NAMES`); before, it was a parameter declared twice or the machine | `set<Pascal>`, as it was |
| Python | the snake_case name, shifted off `handler` and `sm` (`PYTHON_PROCEDURE_WRAPPER_NAMES`), as it was | `set_<snake>`, as it was |

Two refusals Swift gave for itself are gone with the move. A variable or a helper named for a member of the
class is now a property of its own. Two variables that share a setter (`x1` beside `x_1`) share a member on every
PascalCase lane, so the pair is D9's, refused where the document is read and for every lane. The third, whether
the alias of a held import is a member of the class or the property of a datum, went with step 6c ("A held
import", below).

An internal datum's initial value is written where the record is built, and it can read another datum only
where one is in reach there. Three lanes had one in reach and keep it, each by the renames that reach it: a
Kotlin property is initialised from the properties declared before it, Go's `newPolicy` holds an input and a
helper as its parameters, and C11's execute function has stored the inputs, the helpers and the internals before
it in its state (before, C11 read the input only where its id was already snake_case).
`an_initial_value_reads_an_input_where_the_backend_holds_it` pins the three. On Rust, C++, Python and Swift an
initial value that names another datum is written as the document wrote it, which nothing declares there; it
did not compile or run before this step either, `check` passes it, and it is recorded here because it was read,
not because a name causes it.

**Still shared, a setter.** A setter is the host's name and keeps the author's spelling, so an input or a helper
named for a setter the class has meets it. `service_handler` is refused for every lane
(`validation/reserved-code-identifier`, the rule Python's setter put there): the setter is the host's, which a
host calls. The C++ template also declared `setPendingEventData(std::string)`, the function the runtime hands an
event's data to, beside an input's `setPendingEventData(<its type>)` (an overload, or one function defined twice
where the input is text), and Kotlin's base held that data in a property whose protected setter is the JVM method
of that name. That function is no host's, and step 6d moves it out of the setters' shape ("Amendment,
2026-12-09: the function the runtime hands an event's data to").

**A held import (step 6c).** A procedure or a validator that imports a kind that keeps state (a codec, a filter)
holds one unit of it. An earlier text of this record said the unit was a public member under its alias on every
kind that holds one, and so the host's name (D1 form 3). Read from the templates, lane by lane, that was true of
three places, and in two more a host wrote a spelling that was the generator's:

| Lane | The unit of `<sce:import as="frame">` was | A host could name it | It is |
|---|---|---|---|
| Rust | `pub frame`, a field of a procedure's and a validator's struct, beside the template's `service_handler`, `done_data` and `pending_event_data` | by the alias: `sm.frame.msg_id = 7` | `v_frame`, private, read as `self.v_frame`; the host's reader is `frame()` |
| Python | `self.frame`, an attribute beside those of the class and its base (`_done_data`, `_service_handler`) and beside `self.v_<name>` | by the alias: `sm.frame.msg_id = 7` | `self.v_frame`; the host's reader is the property `frame` |
| Go | `Frame`: a field of a procedure's unexported `policy`, beside `doneData` and the method `DoneData`; an exported field of a validator's struct | of a validator, by the alias in PascalCase: `v.Frame` | `vFrame`, read as `p.vFrame` and `sceSelf.vFrame`; a validator's host reads `v.Frame()` |
| C++ | `frame_`: a private member of a procedure's class, beside `doneData_`, `serviceHandler_` and `pendingEventData_`; a member of a validator's `struct` | of a validator, by the generator's spelling: `v.frame_` | `v_frame`, read as `this->v_frame`; a validator's host writes `v.v_frame` |
| C11 | `frame_`, a member of the state: a local of the function that runs a procedure; a struct the host declares and hands to a validator | of a validator, by the generator's spelling: `st.frame_` | `v_frame`, read as `_st->v_frame`; a validator's host writes `st.v_frame` |
| Kotlin | `private val frame`, in a class whose base holds `doneData`, `serviceHandler` and `pendingEventData` | nowhere | `private val vFrame`, read as `this.vFrame` |
| Swift | `private var frame`; an alias named for a member of the class or for the property of a datum was refused when Swift was generated | nowhere | `private var vFrame`, read as `self.vFrame`; the refusal is removed |

So an alias `doneData` was a second `doneData_` of a C++ procedure, a field beside the method `DoneData` of a
Go one and a property that hid the base's on Kotlin; `_done_data` replaced the attribute of the Python base;
`service_handler` was a second field of a Rust procedure; and Swift refused what the others took.

- **The member is the variables'.** One function spells it for all seven lanes and both kinds
  (`procedure_member`, in `ImportContext::member_name`), and no template names anything in that prefix
  (`no_procedure_template_names_anything_in_the_variables_prefix` and its twin for a validator).
- **It is read through the object that holds it** (`forge::generator::held_import`: `self.`, `this->`, `this.`,
  the Go receiver, `_st->`). A validator's `validate` takes the document's inputs under the names the document
  gave them, and an input may be spelled as the member (`v_frame`, `vFrame`): where a method reads a member
  without its holder (C++, Kotlin, Swift) the bare member would be the parameter.
- **A host that named the unit by its alias reads it by a reader of that name** (D1 form 3): a function
  `frame(&mut self) -> &mut T` of a Rust struct, a property `frame` of a Python class, a method `Frame() *T` of
  a Go validator. The reader is not written where the type has the name for something else: a function of the
  Rust struct (`RUST_PROCEDURE_FUNCTIONS`, `RUST_VALIDATOR_FUNCTIONS`, read off the templates) or a setter the
  document names; a name of the Python class (one that begins with `_`, a method of the class or its base, an
  attribute or a setter spelled from the document, or `property`); the Go validator's `Validate`, or an alias
  PascalCase leaves no exported name of. On Go and Python such a document did not compile or replaced the
  method before. On Rust it compiled, since a field and a function of one name are apart there, and its host
  could name the field: an alias `validate`, `new` or `run_to_completion` has no reader now, and no tracked
  document imports under one (28 procedures and validators, 13 imports, read from the documents).
- **Where a host wrote the generator's spelling, it writes the new one.** The member of a C++ validator's
  `struct` and of the state a C11 validator is handed was `<alias>_`, which is no name the document gave. It is
  `v_<snake_case alias>`, a public member as before; nothing of the host's own stands where it could be kept.
- **An alias is a member of a procedure for D9**, compared with the data and the helpers: every alias, a
  stateless import's too, since whether an import keeps state is known only once the imported document is
  read, and the rule is asked of the one document. A validator declares no other name under the prefix, so the
  rule of the aliases is what keeps two of its units apart, and it has no row.
- **Two names are still built from an alias**, each behind a half of its own: the method a Swift procedure asks
  a codec for its bytes by (`sceEncode<PascalCase alias>`) and the function a C11 procedure wraps a codec's
  encode in (`<machine>__<alias>_encode`). `a_held_import_is_a_member_under_the_variables_prefix.rs` exchanges
  both with the member.

The words a lane reserves are still asked of an alias as it was spelled before (`IMPORT_AS`: as written on
Rust, Kotlin, Python and Swift, in PascalCase on Go). For a held unit that is stricter than the member needs
on Kotlin, Swift and Go; an alias is also the name of every other kind of import, which those columns are
for, and they are left as they are.

## The arms nothing reached

Three template arms wrote a location bare, as a member of the machine: `self.<snake_case location> = …` for a
Rust `<assign>` (`actions/assign.rs.jinja2`), the same for the id of a Rust `<send idlocation>`
(`actions/send.rs.jinja2`), and `<camelCase location> = …` for a Kotlin `<assign>` (`actions/assign.kt.jinja2`).
Each was the arm for a machine with no script engine whose statement the static lowering had not written. No
document is that machine:

- **Outside the static data model** an `<assign>` is itself a cause of a script engine
  (`ScriptEngineCauseKind::AssignAction`, raised for the element whatever it assigns), and so is a
  `<send idlocation>` (`SendDynamicAttr`). The analysis walks every block the model holds content in
  (`SCXMLModel::content_blocks`, and `Action::nested_blocks` below each action); a `<finalize>` is kept as text
  and holds no action. `needs_script_engine` is the list of causes read as a flag, and nothing clears it.
- **Under the static data model** those causes are the lowering's to pay, and it pays each or refuses the
  document: every way out of the `<assign>` arm of `static_lowering::lower_action` writes `native_code` or
  returns the refusal, and a `<send>` with an `idlocation` is given `native_idlocation`.

No committed generated tree holds a line either Rust arm wrote. The arms are removed, not prefixed: an arm that
cannot run cannot be tested, and one kept "in case" is where the next bare name is written. Without them a Rust
`<assign>` that were neither would be written through the script engine the machine does not have, which does
not compile, and that is the right failure for a state the analysis says cannot be. The two halves of the
argument are held by tests, since the templates now lean on them:
`an_assign_and_an_idlocation_cost_an_engine_wherever_they_are_written` (`script_engine_analyzer.rs`) and
`every_assign_and_idlocation_of_a_static_document_is_lowered_where_it_is_written` (`static_lowering.rs`).

Go and Swift have no such arm (their `<assign>` is the lowered statement or the engine's, and nothing else), and
C++, C11 and Python write a location only through the engine or the lowered statement.

## What a lane builds from an invoke's id

`model::invoke_identifier` gives every `<invoke>` an identifier that differs from every other invoke's in each case
a lane writes it in, and a lower snake id is its own identifier. So an id is a name of the document, as free as
a variable's, and what a lane builds from it has two ways to be a name twice: a member the lane fixes begins as
a built one does (Rust's `child_session_id` beside `child_<id>`, step 3), or two built shapes meet where one
goes on behind the id. The rule that excludes both is the one Rust already followed: **a name built from an
invoke's id ends in the id, behind a fixed half that begins no other built name of the lane and no member the
lane fixes.** Two such names are then one name only where their ids are one id.

Read off the templates of all seven lanes, and off the runtime types a generated machine extends:

| Lane | Where the names stand | The names | A fixed member begins as one | Two of them meet |
|---|---|---|---|---|
| Rust | fields and functions of the policy | `child_<id>`, `pending_done_invoke_<id>`, `invoke_starts_<id>`; `defer_invoke_<id>`, `settle_child_<id>` | no (it did: `child_session_id`, step 3) | no |
| C++ | data members of the policy, which end in `_` | `child_<id>_`, `invokeStarts_<id>_`, `_mesh_resolved_src_<id>_` | no | no |
| C11 | members of the machine's struct | `child_<id>`, `active_child_<id>`, `invoke_id_of_child_<id>`, `directory_of_child_<id>`, `invoke_starts_<id>`; `of_child_<id>` in the struct of a saved check | no | **they did**: the flag, the started id and the directory were `child_<id>_active`, `child_<id>_invoke_id` and `child_<id>_directory` |
| Go | fields and methods of the policy; a type of the package | `child<Id>`, `pendingDoneInvoke<Id>`, `invokeStarts<Id>`, `resumeChild<Id>`; `childEngineWrapper<Machine>_<Id>` | no | no |
| Kotlin | nowhere: an invoke is held by its id, a string | none | | |
| Python | attributes and methods of the policy; names of the module | `_invoke_starts_<id>`, `_resume_child_<id>`; `_child_module_<ID>`, `_child_opt_in_<ID>`, `_child_host_<ID>` | no | no |
| Swift | properties and functions of the policy | `sceInvokeChild<Id>`, `sceInvokeDone<Id>`, `sceInvokeStarts<Id>`, `sceInvokeStem<Id>`, `sceStartInvoke<Id>`, `sceStartHostInvoke<Id>`, `sceSettleInvoke<Id>`, `sceJudgeSavedChild<Id>` | no | no |

No fixed half begins as a variable's member does (`v_`, or `v` and an uppercase letter), so the names of an
invoke and the names of a variable do not meet either. A candidate of a hybrid invoke is named from
`<id>_0j_<stem>`, which is no invoke's identifier (`model::invoke_candidate_identifier`).

**C11.** A machine with `<invoke id="kid">` and `<invoke id="kid_active">` declared `child_kid_active` twice in
its struct, once as the flag of `kid` and once as the child of `kid_active`; `kid_invoke_id` and
`kid_directory` did the same against the started id and the directory. The three are now `active_child_<id>`,
`invoke_id_of_child_<id>` and `directory_of_child_<id>`. The other choice, a mark behind the id that no
identifier holds, would have kept the words in their order and written a member no C programmer would guess.

`a_name_built_from_an_invokes_id_ends_in_the_id_behind_a_half_of_its_own` (`reader_names.rs`) reads the rule off
every template of the tree, so the table is not kept by hand: more of a name behind an id, a fixed half that
begins another, or a member that begins as a built name does turns it red.

**The typed host-invoke interface (step 8b).** A document that types an invoke a host runs is given an interface
spelled from the invoke's identifier: `start_<id>` and `cancel_<id>` for the host to implement, a completion for
it to call, and the records `<Machine><Id>Request` and `<Machine><Id>Result`, each in the lane's case. A record
goes on behind the id, so the rule is read for a name with a tail: a name built as a half, the id and a tail is
a fixed name where that name begins with the half and ends with the tail, and two built shapes whose halves
begin one another are one name for some two ids where one tail ends the other. Read, not generated:

- C11 wrote `<machine>_complete_<id>` among the machine's functions, where `<machine>_complete_host_invoke`,
  `_complete_host_invoke_from` and `_complete_host_invoke_in` stand: an invoke of one of those three ids, typed
  with a result, defined a function twice. Its `<machine>_<id>_request_t` stood beside
  `<machine>_host_request_t`, which an `<invoke id="host">` typed with a request spelled, and the record of one
  invoke was the completion of another: `<invoke id="complete_x">`'s request and `<invoke id="x_request_t">`'s
  completion were both `<machine>_complete_x_request_t`.
- C++ and Kotlin wrote `complete<Id>` and `postComplete<Id>` as members of the machine, whose engine has
  `completeHostInvoke` and `completeHostInvokeIn`. On C++ the member hid the engine's function of that name,
  which its own body calls.
- Rust wrote `complete_<id>` as a function of a trait the engine implements, beside the engine's own
  `complete_host_invoke`, `_from`, `_in` and `complete_seam_call`, and the `complete_link_dial` of the state
  it derefs to, which a call by method syntax then reaches first.
- Go, Swift and Python write the completion as a function of the package or module, with the machine's name in
  it on Go and Swift; nothing fixed begins as it does. `start_<id>` and `cancel_<id>` are members of the
  interface the host implements, whose other members are the type's own (C11's `user_data`, `fallback` and
  `fallback_user_data`, none of which an id spells there). The records of every lane but C11 are types whose
  name holds the machine's or stands in a namespace of the invokes' records alone.

Two ways close it. One moves the runtime's names (`complete_host_invoke` and its like) under a half no
completion begins, and C11's `<machine>_host_request_t` with them; the other moves the names built from the id.
Each changes a name a host writes. Counted in the repository's own hosts and tests:

| Lane | What meets | The runtime's names move: hosts that call them (files / calls) | The built names move: hosts that call them (calls) |
|---|---|---|---|
| Rust | `complete_<id>` and four functions of the engine | 11 / 30 | 4 |
| C++ | `complete<Id>` and `completeHostInvoke`, `completeHostInvokeIn` | 12 / 60 | 5 |
| Kotlin | the same | 19 / 52 | 3 |
| C11 | `_complete_<id>` and three functions; `_<id>_request_t` and `_host_request_t`; a record and another invoke's completion | 8 / 35, and the record against a completion stays | 14 |
| Go | nothing | none needed (22 / 49 for one spelling on every lane) | none |
| Python | nothing | none needed (9 / 28) | none |
| Swift | nothing | none needed (17 / 38) | none |

The second is taken (D12). It changes three to fourteen calls on the four lanes where a name met, where the
first changes thirty to sixty on each and leaves C11 with a record that is another invoke's completion: that
meeting is between two built names, so no move of a fixed name closes it. The completion stands behind a half
of its own, `complete_invoke_<id>` on Rust and C11 and `completeInvoke<Id>`, `postCompleteInvoke<Id>` on C++
and Kotlin, and C11's records behind `invoke_` as `<machine>_invoke_<id>_request_t` and `_result_t`, with the
record's writer `<machine>_invoke_<id>_result_wire` beside them. No fixed name of those lanes begins with
`complete_invoke_`, `completeInvoke` or `postCompleteInvoke`, and the one fixed C11 name that begins with
`invoke_` (`invoke_params_t`) ends in neither record's tail. `<machine>_host_request_t` keeps its name: no host
writes it, and nothing built meets it now. Go, Swift and Python, `start_<id>` and `cancel_<id>`, and the
records of the other lanes keep theirs. The halves are constants of `forge::host_invoker_interface`
(`COMPLETION_HALF`, `COMPLETION_HALF_CAMEL`, `POSTED_COMPLETION_HALF`, `c11_record_stem`), which the
renderers and the test below both read.

`a_typed_host_invoke_is_named_apart_from_its_engine.rs` reads the ids off the engines and the machines, not off a
list: every name a runtime or a machine has that begins as a completion once did gives the rest of it as an id,
typed with a result, and every C11 type that ends as a record does gives what goes before the tail, typed with
that record. With the two ids whose C11 names met each other and a probe, one document types them all, and
each lane's interface is rendered from it and held to the rule.

**Left open.** Names built from what a host-run invoke is besides its id are another kind's: the invoker table,
the registration and the adapter are built from the invoke's `type` (`<machine>_<type>_invoker_t`,
`register_<type>_invoker`), and C11 holds in its one namespace names built from other kinds of document name as
well (an enum's `<name>_enum_t`, an algorithm's `<name>_result_t`). Whether a name of one kind meets a name of
another is not the rule of this step, which holds the names of one kind apart from each other and from the
fixed names.

Step 8c takes the rule across kinds for the names built from an invoke's `type` ("Amendment, 2026-12-09: the
names built from an invoke's type").

## The Interpreter (D11)

The Interpreter runs a `sce-static` document as the ECMAScript document `sce-codegen lower` writes for it
(`sce-build/src/forge/static_js.rs`). A variable is a global of the session's script scope under the author's id:
the `<data id>` is kept, and so is every `location`, `namelist` and `idlocation` that names it. Three other
parties wrote names into that scope, each of the shape an id has. Read from the lowering, the library
(`static_js/sce_static.js`) and the engine (`sce/src/runtime`); none of the faults was run:

| Who wrote it | The names | What a variable of that name met |
|---|---|---|
| The lowering: the library | `SceStatic` | Refused by the lowering alone ("rename the variable"), in a document `check` and every generated lane took |
| The lowering: the `<data>` that installs the library | the id `SceStaticInstalled` | The same refusal |
| The engine: a turn's sample, and the inputs a document declares | `SceTurn`, `SceTurnInputs` | The same refusal |
| The library: what the engine asks at an event's door | `__sceDequeued` | Not refused. The variable's `<data>` is initialised after the library is installed and wrote over the function, and the engine, which asks only where the name is a function, found no door |
| The lowering: the parameter or the local of a function it writes round a statement | `sceWrote`, `sceOutcome`, `sceLift`, `sceAt<n>` | Not refused. Inside the function the name was the function's, so the statement's write of the variable (`sceWrote = sceWrote.list`) wrote the parameter, and a key or a value that read the variable read the parameter |
| The lowering: the binding of a function it hands the library | `scePresent`, `sceElement`, `sceCopied` | Nothing: such a function reads its binding and the library alone. Moved with the rest, so the rule has no exception to keep true |
| The lowering of an algorithm: locals of the function it writes | `__wrote`, `__lent<n>`, `__w<n>`, `__i<n>` | Nothing: a parameter or a local of an algorithm that begins with two underscores is refused for every lane as a name C and C++ reserve (`validation/reserved-code-identifier`). Moved with the rest, so the separation rests on no other rule's refusal |
| The lowering of an algorithm: the library, in its list of names a parameter or a local may not take | `SceStatic` | Refused by the lowering alone, as a name "ECMAScript keeps" |

Two ways close it, as two did for the folds.

- **(a) Hold the variables under a prefix in the lowered document**, the form D1 gives the compiled lanes. Not
  taken. Under the Interpreter an id is more than the name of a member: the engine gives a child's `<data>` the
  value its parent hands under that id (`<param name>`, a `namelist` entry), sends a `namelist` entry under its
  id, and a host and every scenario replay read a variable by its id. The lowering would have to undo the prefix
  at each of those places, or the engine learn a second name for a variable; and a document under a script data
  model, which reaches the same engine with no lowering, would name its variables another way than a lowered one.
- **(b) Move the other parties' names to a shape no id has.** `$` is a character of an ECMAScript identifier and
  no character of an XML name, which a `<data id>` is under every data model. The lowering already wrote two
  names so (`$sceLent`, `$sceCalled`), for this reason.

(b) is taken, and is D1 for this lane read from the other side: the two sets are disjoint by construction, and the
author's names are the ones that do not move.

- The library is `$SceStatic`; the turn's sample and its declaration are `$SceTurn` and `$SceTurnInputs`, in the
  lowering and in the engine (`ActionExecutorImpl`); what the engine asks at a door is `$sceDequeued`, in the
  library and in the engine (`StateMachine`).
- Every name the lowering binds holds the `$`: `$sceWrote`, `$sceOutcome`, `$sceLift`, `$sceAt<n>`,
  `$scePresent`, `$sceElement`, `$sceCopied`, `$scePart`, and in an algorithm `$wrote`, `$lent<n>`, `$w<n>`,
  `$i<n>`.
- The id of the `<data>` that installs the library is an XML name and cannot hold a `$`. It is
  `SceStaticInstalled` with `_` after it until the text of the document holds it nowhere
  (`static_js::installer_id`): the id of no `<data>` the document declares and no name a `<foreach>` binds.
  Nothing reads it.
- The two refusals of a variable are removed, and the library's name leaves the list the lowering of an
  algorithm refuses (`static_js_algorithm::check_name`); nothing reaches them. One of them was also the only
  answer the lowering had for a document under a script data model whose doors were installed already (it
  declared `SceStaticInstalled`).
  Such a document is now returned as it is, the installing `<data>` told by what it installs, so lowering what
  was lowered changes nothing there either.

D8 holds for the Interpreter with it: no variable is refused for a name the lowering, the library or the engine
gives.

**The language's names and the processor's (step 5b).** The scope also holds what ECMAScript and the SCXML
processor put there, and those are not SCE's to move. Before this step a `<data id="Math">` was `v_math` on every
generated lane and, under the Interpreter, its initial value stood where the lowered `Math.trunc(...)` read; the
system variables were ids the grammar accepted; and a word ECMAScript reserves and no generated language does
(`function`, `instanceof`) passed `validation/reserved-code-identifier`, which asked the seven generated
languages. They are three kinds of name, and each is closed by a structure of its own (owner, 2026-12-08).

- **(i) The objects of the language, and `In`: read only as the library was handed them.** The library is a
  function of the objects it reads (`Array`, `BigInt`, `Error`, `In`, `Map`, `Math`, `Number`, `Object`,
  `String`, `SyntaxError`, `WeakMap`, `globalThis`, `isFinite`, `parseInt`): its first line names them as
  parameters and its last line is the call that hands them, so inside it each name is the library's own binding
  and not the scope's. The arguments are evaluated when the `<data>` that installs the library runs, and that
  `<data>` is the document's first (`static_js::installer_edit`, the one place both lowerings write it; a
  document that reads the library and declares no `<data>` is given a `<datamodel>` to hold it, where it was
  refused), so the library takes each object before any variable is initialised. The lowered text reads the six
  it needs as members of the library, a name that holds a `$`: `$SceStatic.Math`, `$SceStatic.String`,
  `$SceStatic.Number`, `$SceStatic.BigInt`, `$SceStatic.Error` and `$SceStatic.In` (`static_js::HELD_*`). The
  engine asked the door through `String(...)`; the door's reader answers a text itself, and the engine asks it
  bare. Nothing is refused: a `<data id="Math">` is a variable to the lowered text as it is to a generated
  lane, and the lowering of an algorithm no longer keeps `Math` from a parameter or a local.
- **(ii) The words ECMAScript reserves: the eighth language of `validation/reserved-code-identifier`.** The
  Interpreter is a lane that runs the document, and its language holds a variable, a loop's variable and the
  parameters, locals and constants of an algorithm under the name written. "One document, the same answer on
  every lane" is what that rule means, so the Interpreter's language is a row the rule lacked and not a new
  rule, and no diagnostic code is added: the message names `ecmascript` where it names a generated language.
  The words are ECMA-262's reserved words, the words strict code reserves, `arguments` and `eval`, and the three
  globals no script can write (`undefined`, `NaN`, `Infinity`) (`reader_names::ECMASCRIPT_RESERVED`). The
  generated languages are asked first, so a word one of them reserves too is still named for that language. The
  names a statechart's `<foreach>` binds are held by the judge of the static data model, for every lane
  (`static_datamodel`), as its other rules for them are. What a loop of an algorithm binds
  (`<sce:foreach item key>`) was a row the rule had for no language, each lane answering for it where it
  generated (Swift refused a word it reserves there, and the Interpreter's lowering a word ECMAScript reserves,
  `static_js_algorithm::check_name`); step 5d adds it, as a variable of the algorithm's ("Amendment, 2026-12-09:
  what a loop of an algorithm binds"). `new`, a variable the Rust policy could
  not hold before D2, is such a word and is now refused for every lane.
- **(iii) The system variables: an id that begins with `_` is no variable's.** SCXML keeps every name that
  begins with `_` for the processor (W3C SCXML 5.10, the system variables), so the grammar of a `sce-static`
  variable's id, and of the names a `<foreach>` binds, refuses one (`scxml_identifier::is_variable_identifier`,
  `validation/malformed-code-identifier`, the code the grammar already had). It is refused where the document is
  read, for `check` and for every lane alike. `_event`, `_sessionid`, `_name`, `_ioprocessors` and `_x` are
  therefore no variable, and neither is a name the processor may yet take. No tracked fixture declared one.

**The names the engine reads (step 5c).** The lowering and the library are not the only text the script
engine is handed. The engine composes script of its own while a document runs, and read objects of the language
in it by their names. Counted from `sce/src/scripting`, `sce/src/runtime` and `sce/include`, every text the
engine evaluates that no document wrote, before this step:

| Where | What it read | When | A variable of that name |
|---|---|---|---|
| `ScriptDialect::stringify`, `DataModelReadHelper::readJson` | `JSON.stringify(...)` | Each time a value that is no text is handed out: a `<log>`, a `<param>`, a host's read of a variable | `JSON`: the read fails |
| `ScriptDialect::isArray` (`ForeachHelper`, `ScriptResultUtils`) | `(...) instanceof Array` | A `<foreach>` over a value the engine does not hand back as an array | `Array`: the loop is refused |
| `JSEngine::defineReadOnlyView`, `setupEventObject` | `new Proxy(...)`, `Object.defineProperty(...)`, `new Error(...)`, `String(...)`, `console.log(...)` | When `_event` is built, on the first event bound, and when a script writes `_event` or `_ioprocessors` | `Proxy`: `_event` is not built. `Object` is no `sce-static` variable (Kotlin's reader is `object`) |
| The setters of the system variables (`setupSystemVariablesInternal`) | `Object.defineProperty(...)`, `console.log(...)`, `new Error(...)` | A write of a system variable | None in a lowered document: the typed language writes no name that begins with `_` |
| `JSEngine::setupMathObject` | `Math` | Never: nothing called it | None |

So three ids the rules accept (`JSON`, `Array`, `Proxy`) were lowered and not held to what the generated lanes
do with them, and a document under the `ecmascript` data model could declare every one of these names. Way (a)
is taken, in the shape (i) gives the library; (b) would refuse names the language gives, which the decision on
(i) set aside ("nothing is refused for a name the language gives").

- **The engine takes the objects when a session is created.** QuickJS (`JSEngine::holdLanguageObjects`) reads
  `JSON`, `Array`, `Object`, `Proxy`, `Error`, `String` and SCE's `console` where it installs `In` and
  `console`, before any text of a document, and holds them as the members of `$SceEngine`, a frozen object
  under a global no script can write.
- **Its own script is a function of the objects it reads.** Each setup the engine evaluates (the read-only view,
  `_event`, the system variables) names the objects it reads as parameters and is called with the held ones
  (`JSEngine::withLanguageObjects`), so inside it each name is its own binding: in the setup, and in every
  setter and trap it leaves behind.
- **The seam answers where an engine holds them.** `IScriptEngine::heldLanguageObjects` is the name an engine
  holds the objects under, empty for an engine that holds none, and `ScriptDialect::stringify` and `isArray`
  take the engine they are asked of and read `JSON` and `Array` as members of that name:
  `$SceEngine.JSON.stringify(x)` and `(x) instanceof $SceEngine.Array` for QuickJS. `readJson` asks through
  the dialect.
- The engine's other names in the scope (`_queueErrorEvent`, `_scxmlReadOnlyView`, `__eventData`, the stash
  of the system variables, `_tempArray`) begin with `_`, which (iii) keeps from every `sce-static` variable;
  what the engine asks at a door and of a turn holds a `$` since step 5. `setupMathObject` is removed.

D8 holds for the text the Interpreter's engine composes as it does for the lowering's.

**The Lua runtime's names (step 5c).** Under `LuaEngine`, and on every generated lane whose script engine is the
Lua runtime (Rust, Go, Python, Kotlin, Swift, C11), a variable is a Lua global of its id, in the table the runtime
reads Lua's own library and `JSON` from. A Lua name holds no `$`, but no variable's id begins with `_` (5b
(iii)), so the same guarantee is a name that begins with one. Counted before this step, the text that read a
global by a name an id may take while a document runs:

| Where | Lanes | Names read | A variable of that name |
|---|---|---|---|
| `ecma_semantics.lua` (113 reads) and `json_builtins.lua` (107) | All seven | `string`, `math`, `type`, `table`, `tostring`, `tonumber`, `pairs`, `ipairs`, `next`, `select`, `rawequal`, `rawset`, `setmetatable`, `error`; `JSON` inside the JSON file | Each operator and method the library implements fails; `rawset` was read by the write of every new global, so every later new variable failed |
| The emitter (`sce-build/src/ecmascript/lua.rs`, `filters.rs`) | All seven | `math` (`%`, `Math.*`), `table` (`push`, `join`), `pairs` (`for in`), `JSON`, `Object`, `error` (a refused expression) | The lowered expression fails |
| A lane's own text | C++ (`__add`, `ScriptDialect::stringify`), Rust and Python (`__add`, `read_json`, the `<data>` reader), Go (`ReadDatamodelJSON`, the `<data>` reader), Kotlin (`__add`, the payload, the plain copy, the DOM chunk, the helper), Swift (the DOM, the binder, the helper), C11 (39 reads in three templates, `lua_getglobal("JSON")`) | `tostring`, `JSON`, `pairs`, `rawget`, `rawset`, `setmetatable`, `table`, `error`, `ipairs`, `pcall`, `utf8`, `type`, `math` | The value is not handed out, or the step fails |

- **The runtime takes the names when a session is created.** `ecma_semantics.lua`, which every Lua engine loads
  first, holds Lua's library as the members of `_sce_engine` before any text of a document runs, and
  `json_builtins.lua` adds `JSON`, `ecma_semantics.lua` `Object`. Both files read every one of them there, the
  write of a new global included.
- **The emitter names the holder.** `ENGINE_OBJECTS` (`sce-build/src/ecmascript/lua.rs`) is `_sce_engine`, and
  the emitter writes `_sce_engine.math.fmod(a, b)`, `_sce_engine.JSON.stringify(x)`,
  `_sce_engine.table.insert` and `_sce_engine.error(...)`. The functions a document's own text calls
  (`String`, `Number`, `parseInt`) stay globals under their names: a document that declares one shadows it, as
  ECMAScript lets it.
- **A lane's own text reads the holder.** Text composed in Lua names `_sce_engine`, as it names `_isArray`;
  `read_json` on Rust, Go and Python asks the engine where it holds `JSON` (`held_language_objects`,
  `LanguageObjectHolder`), as C++ does, and the Lua engine answers `_sce_engine`. The C++ `LuaEngine` answers
  no holder: ECMAScript composed for it is lowered, and the lowering reads `_sce_engine.JSON`.

A document's variable named `JSON`, `Math` or `Object` is not read by a lowered `JSON.x`: the frontend takes
the three namespaces by name, as it did before this step. That is no change, and it is not the language's answer;
5b (i) is the decision about it, and step 5e gives the Lua runtime the same answer ("Amendment, 2026-12-09: the
objects of the language under the Lua runtime").

## Considered and rejected

- **`check` refuses each name a lane reserves, naming the lane and the field** (the claim's second form). It moves
  the failure from the compiler to the check and keeps the fault: which documents are valid depends on the lanes,
  and on the day they were generated. A field added to a template would refuse documents that no one edited.
- **The generator prefixes its own names and `check` refuses the prefix.** The generator's names include the
  runtime's traits (`initial_state`, `session_id`, `accept_params`), which every host calls; renaming them is a
  break for every consumer, and a prefix must still be refused in documents. Prefixing the document's side breaks
  no caller and refuses nothing.
- **The variables in a struct of their own on Rust (`self.data.count`).** It separates the fields as the prefix
  does and leaves the constructor's locals and the readers where they were. Six lanes spell the member by a
  prefix; a seventh spelling is one more thing to read, for no collision the prefix leaves open.
- **A reader under the prefix (`v_count()`).** It would never collide and it changes what every host of every
  consumer calls. The function a host reads through is part of the document's published surface.
- **A diagnostic where a reader is withheld.** The document is valid on every lane and the value is read through
  the snapshot. A refusal would be the lane-dependent verdict this record removes. Kotlin has withheld a reader
  this way since its machines extended the engine.

## Consequences

- The claim's document generates a Rust machine that compiles: the policy holds `session_id` and `v_session_id`,
  and `policy.session_id()` reads the variable.
- Every generated Rust machine with a `sce-static` variable changes text. A Rust machine is a build output (ADR
  0097); the two machines the specs crate commits (`tools/codegen/trees/specs.toml`) are generated again.
- The fixture `static_session_named` is a machine of every lane's committed static-datamodel tree (Go, Kotlin,
  Python, Swift), which are generated again to hold it.
- The shape and the text of a saved state do not change: both are written from the ids.

### Migration

- **No host changes for a document it compiled before**, with the one exception below. The fields of the policy
  were private; a host read a variable through its reader, the snapshot, the values handed or the saved state, all
  of which keep their names (D3).
- **A published variable named as a function of the Rust policy, or beginning `sce_`, has no reader** (D6). Such a
  document either did not compile (`new`, `build`, `actions`, `default`: a function defined twice) or compiled with
  the reader in front of the runtime's function for a caller that held the policy (`initial_state`, `within`).
  Its host reads `snapshot().data.<name>`. No document of the standard library or of the fixtures declares one
  (319 `sce-static` documents, 947 distinct ids, each asked of `rust_policy_methods`).
- **The Rust policy has no field `child_session_id`.** It was public, written where a parent builds a child and
  read by nothing generated and nothing in the runtime. A host that read it reads the child's `session_id`.
- **A published variable named as another variable's member has no reader on four lanes** (D7): `v_x` on C++
  and Python, `vX` (so also `v_x`, which folds to it) on Kotlin and Swift. Beside a variable `x` such a document
  did not compile on Kotlin and Swift and read the wrong variable on Python; alone it loses a reader it had, and its
  host reads the snapshot. C++ already withheld it. No document of the standard library or of the fixtures
  declares a variable of that shape.
- **A document with two variables, two host actions, two arguments of one action or two import aliases that a
  fold spells alike is refused** (D9), and so is one of them a fold leaves no name of. For variables and aliases
  no lane generated a machine that worked from such a document: a member or a type was declared twice, or, on
  Python, one attribute held both variables. Two host actions whose arguments differ were written as two
  methods of one name on C++, Kotlin and Swift, which those languages read as an overload; whether any host
  compiled against one was not measured. Rename one; the refusal names both and the spelling they share.
- **A C11 machine names the flag, the started id and the directory of an invoked child with the id last**:
  `sm->active_child_<id>`, `sm->invoke_id_of_child_<id>`, `sm->directory_of_child_<id>`, where it wrote
  `child_<id>_active`, `child_<id>_invoke_id` and `child_<id>_directory`. The child itself is still
  `sm->child_<id>`. A C11 machine is a build output, so only a host that read one of the three members by name
  changes; one test of the repository did.
- **A host completes a typed host-run invoke through `complete_invoke_<id>` on Rust and C11 and
  `completeInvoke<Id>` or `postCompleteInvoke<Id>` on C++ and Kotlin**, where it called `complete_<id>`,
  `complete<Id>` and `postComplete<Id>` (D12, step 8b), and a C11 host names the records
  `<machine>_invoke_<id>_request_t` and `<machine>_invoke_<id>_result_t` where it named
  `<machine>_<id>_request_t` and `<machine>_<id>_result_t`. The rename is mechanical; Go, Swift and Python
  hosts, the `start_<id>` and `cancel_<id>` a host implements, and the records of the other lanes change
  nothing. `docs/SCE_CODEC_CONSUMER_MIGRATION.md` has the table. Every generated machine with a typed host-run
  invoke changes text on those four lanes, and a committed tree that holds one is generated again.
- **A generated procedure holds its data and helpers under the variables' prefix on every lane** (D10, step 6b).
  The members were private, so a host that calls the setters, or `execute` by position, changes nothing. What a
  host or a test could have written and now writes differently: a C++, Go, C11 or Swift caller cannot name a
  positional parameter, so none there; a Python test that read `machine._<name>` reads `machine.v_<name>`; a
  Kotlin caller that passed an input named `handler` or `sm` by name (such a document did not compile) writes
  `handler_` or `sm_`. The committed procedure output of C++, Go, Kotlin, C11, Python and Swift is generated
  again.
- **A generated procedure or validator holds the unit of a stateful import under the variables' prefix** (D10,
  step 6c), on every lane. A Rust host that wrote `sm.frame` writes `sm.frame()` (a function that answers
  `&mut` of the unit, so the procedure or the validator is held mutably); a Python host writes `sm.frame` as
  before (a property; to replace the unit it assigns `sm.v_frame`); a host of a Go validator writes
  `v.Frame()` for `v.Frame`; a host of a C++ or a C11 validator writes `v.v_frame` for `v.frame_`. Nothing
  else could name the unit. The reader is not written for an alias the type has for something else (a function
  of the Rust struct, a name of the Python class, the Go validator's `Validate`); no tracked document imports
  under one. `docs/SCE_CODEC_CONSUMER_MIGRATION.md` has the table. The committed procedure and validator
  output of all seven lanes that holds an import is generated again.
- **A procedure whose import's alias and whose datum or helper a fold spells alike is refused where the document
  is read** (D9): `<sce:import as="Frame">` beside `<data id="frame">`. Before, the two were two members on
  every lane (the alias as written or in PascalCase, the datum under the prefix). No tracked procedure declares
  such a pair. Rename one.
- **Swift takes an import whose alias is a member of the procedure's class or the property of a datum**, where
  it was refused with `generate/unsupported-feature`. A consumer that matched that text no longer sees it.
- **A procedure with two data or helpers a fold spells alike is refused where the document is read** (D9), for
  every lane, and so is one a fold leaves no name of. A pair snake_case joins was refused already
  (`validation/colliding-code-identifier`). A pair only PascalCase joins (`x1` beside `x_1`) was two inputs of
  one setter `setX1` on C++ and Kotlin, was refused by Swift alone, and generated on Rust, Go, Python and C11,
  whose spellings kept the two apart; it is refused for those four as well now, as two variables of a
  statechart are. No tracked procedure declares one. Rename one.
- **Swift takes a procedure variable or helper named for a member of its class** (`doneData`, `serviceHandler`,
  `isFinal`), where it was refused with `generate/unsupported-feature` ("the name of a member the class has"). The
  refusal of two variables that share a setter is gone from Swift too: such a pair is refused for every lane, as
  above. A consumer that matched either text no longer sees it.
- **An enum with two variants a fold spells alike is refused where the enum is read**, for every lane. Before, it
  generated a unit that declared one enumerator twice on the lanes whose convention joined the two (`dot` and
  `Dot`: every lane but Swift), and a union over it was refused at generation with
  `generate/unsupported-feature`. A consumer that matched that refusal's text sees
  `validation/folded-code-identifier`, placed on the variant in the enum's document.
- **The Interpreter's library is `$SceStatic`, the turn's sample `$SceTurn` and `$SceTurnInputs`, and the
  function the engine asks at a door `$sceDequeued`.** The lowering and the engine change together: a document
  lowered before runs on this engine with no turn's sample and no door, so it is lowered again (no lowered
  document is committed in this repository). A host or a test that called the library by its name in the script
  engine (`SceStatic.algorithms.<name>(...)`) or read `SceTurn` writes the `$`.
- **A `sce-static` variable named `SceStatic`, `SceStaticInstalled`, `SceTurn` or `SceTurnInputs` is lowered
  for the Interpreter**, where it was refused with `generate/unsupported-feature` ("rename the variable"), and
  so is a local of an algorithm named `SceStatic`. A consumer that matched that text no longer sees it.
- **The `<data>` that installs the library is not always `SceStaticInstalled`**: a document that writes that
  name anywhere is given the name with `_` after it. Nothing read the id but tests.
- **A `sce-static` variable, or a name a `<foreach>` binds, that begins with `_` is refused**
  (`validation/malformed-code-identifier`), for `check` and every lane. Before, a generated lane held `_x` under
  its prefix and the Interpreter met the processor's own names. Rename it. No tracked fixture declared one.
- **A `sce-static` variable, a name a `<foreach>` binds, or a parameter, a local or a constant of an algorithm
  that is a word ECMAScript reserves is refused** (`validation/reserved-code-identifier`, the language named
  `ecmascript`), for `check` and every lane: `function`, `instanceof`, `new`, `delete`, `typeof`, `void`,
  `with`, `debugger`, `arguments`, `eval`, `undefined`, `NaN`, `Infinity` and the rest of
  `reader_names::ECMASCRIPT_RESERVED` that no generated language reserved for that name already. A generated
  lane took such a document before and the Interpreter did not run it. Rename it. No tracked fixture declared
  one; three test documents did (`new`, twice, and `debugger`) and were renamed.
- **A lowered document reads `$SceStatic.Math`, `$SceStatic.String`, `$SceStatic.Number`, `$SceStatic.BigInt`,
  `$SceStatic.Error` and `$SceStatic.In`** where it read the bare names, so a lowered document is lowered again
  (none is committed). A consumer that matched the text of a lowered expression (`In('s')`, `String(x)`,
  `Math.trunc(a / b)`) matches the new spelling. A document that reads the library and declares no `<data>`
  is lowered, where it was refused with `generate/unsupported-feature`.
- **A local or a parameter of an algorithm named `Math` is lowered for the Interpreter**, where it was
  refused as a name "ECMAScript keeps".
- **`IScriptEngine` has `heldLanguageObjects`, and `ScriptDialect::stringify` and `isArray` take the engine they
  are asked of.** A host's own engine answers the name it holds the objects of its language under, or the empty
  string where its composed text reads them by their names; a caller of the two questions hands the engine. A
  consumer that matched the text QuickJS was asked (`JSON.stringify(x)`) matches `$SceEngine.JSON.stringify(x)`.
  A session of QuickJS holds `$SceEngine`, which no `<data id>` can name.
- **A Lua session holds `_sce_engine`, and the Lua the frontend emits reads Lua's library and `JSON` there**
  (`_sce_engine.math.fmod(a, b)`, `_sce_engine.JSON.stringify(x)`). A consumer that matched the text of a
  lowered expression, or of the Lua a lane composes, matches the new spelling; a host's script that calls
  `string.format` or `JSON.parse` by name still can, where no variable takes the name. Every generated machine
  whose text reads the library changes text, and a committed tree that holds one is generated again. Rust's
  `IScriptEngine` has `held_language_objects`, Python's `held_language_objects`, and Go's engine may implement
  `LanguageObjectHolder`; an engine of a host's own that does not answers no holder, as before.

## Order of work

| Step | What | State |
|---|---|---|
| 1 | This record | Landed |
| 2 | Rust: the member under `v_` (D2), the host's names from the id (D3), `rust_policy_methods` and `rust_policy_fields` (D4), the reader withheld (D6); the tests of D5 over every lane; the claim's document as the fixture `static_session_named` | Landed |
| 3 | Kotlin, Swift, Python and C++: a reader spelled as a variable's member is withheld (D7); the Rust policy's fixed field `child_session_id` is removed | Landed |
| 4 | Two ids one fold makes equal, and an id a fold empties: refused where the document is read, for every lane, by a rule of the document language (D9): variables, host actions, arguments and import aliases, `validation/folded-code-identifier` | Landed |
| 4b | An enum's variants under the same rule, in place of the refusal each lane gave a union's cases | Landed |
| 5 | The Interpreter: the variables apart from the names the lowering, the library and the engine put in the script's scope, which hold a `$`; the installing `<data>` under an id the document does not write; the two refusals by name removed (D11) | Landed |
| 5b | The Interpreter: the variables apart from the names ECMAScript and the SCXML processor put in the same scope ("The Interpreter"): (i) the objects of the language and `In` read only as the library was handed them, by a first `<data>`; (ii) ECMAScript the eighth language `validation/reserved-code-identifier` asks; (iii) an id that begins with `_` no variable's | Landed |
| 5c | The Interpreter: the objects of the language the engine's own script reads while a document runs (`JSON`, `Array`, `Proxy`), taken by QuickJS when a session is created and held under `$SceEngine`; the engine's setups are functions of the objects they read, called with the held ones; `IScriptEngine::heldLanguageObjects` says where an engine holds them, and the dialect's `stringify` and `isArray` read them there ("The Interpreter", "The names the engine reads"); the Lua runtime holds Lua's library, `JSON` and `Object` under `_sce_engine` when a session is created, and the runtime, the emitter and each lane's composed Lua read them there ("The Lua runtime's names") | Landed |
| 5d | What a loop of an algorithm binds (`<sce:foreach item key>`) is held where the document is read to the code identifier and to the words the eight languages reserve, as a variable of the algorithm is: the row 5b (ii) left open ("Amendment, 2026-12-09: what a loop of an algorithm binds") | Landed |
| 5e | The Lua runtime installs `Math` as a global beside `JSON` and `Object`, and the frontend writes a reference to `Math`, `JSON`, `Object` or `Array` in the language object's vocabulary only where name resolution proves it is that object (no function binds the name, the document declares none of it, the source writes none of it); any other is a read of the name, so a document's variable of one of those names is its variable under the Lua runtime as under the Interpreter (`resolve::LanguageObjects`; "Amendment, 2026-12-09: the objects of the language under the Lua runtime") | Landed |
| 6 | A forge Procedure on Rust: its data and helpers held under the variables' prefix, in the struct and among the parameters of `execute` (D10) | Landed |
| 6b | A forge Procedure on C++, Go, Kotlin and C11 holds its data and helpers under the variables' prefix, as Rust does; Python's shift off a list and Swift's refusal by name are replaced by the same member; a procedure's data and helpers are one kind of D9 ("A forge Procedure") | Landed |
| 6c | The unit of a stateful import a procedure or a validator holds is a member under the variables' prefix on all seven lanes, read through its holder; a host that named it by the alias (Rust, Python, a Go validator) reads it by a reader of that name (D1 form 3); an alias is a member of a procedure for D9; Swift's refusal by name is removed ("A forge Procedure", "A held import") | Landed |
| 6d | The function the runtime hands an event's data to is in the generator's space (`sceSetPendingEventData`, `sce_set_pending_event_data`, `SceSetPendingEventData`), out of the shape of a setter a host calls; Kotlin's base keeps the property's setter private, and no lane refuses `pendingEventData` ("Still shared, a setter"; "Amendment, 2026-12-09: the function the runtime hands an event's data to") | Landed |
| 7 | The Rust `<assign>` and `<send idlocation>` arms, and the Kotlin `<assign>` arm, that wrote the location as a member of the machine where it has no script engine and no lowered statement: reached by no document, and removed ("The arms nothing reached") | Landed |
| 8 | The names every lane builds from an invoke's id for the machine that holds the invoke (`child_<id>` and its like), against the lane's fixed members and against each other: read for all seven, and C11's three names that went on behind the id are written with the id last ("What a lane builds from an invoke's id") | Landed |
| 8b | The typed host-invoke interface, spelled from an invoke's id in names a host writes, under the same rule: the completion behind a half of its own on Rust, C++, Kotlin and C11 (`complete_invoke_<id>`, `completeInvoke<Id>`, `postCompleteInvoke<Id>`) and C11's records behind `invoke_`; the runtime's names, `start_<id>`, `cancel_<id>` and the other lanes keep theirs (D12, "What a lane builds from an invoke's id") | Landed |
| 8c | The names built from an invoke's `type` (the invoker a host implements, its registration, and on C11 its table and adapter), against the names of every other kind in the namespace they are written to: spelled from an identifier distinct types never share (`model::invoke_type_identifier`); the registration behind a half of its own on Rust and Kotlin (`register_invoker_of_<type>`, `registerInvokerOf<Type>`), and C11's table, adapter and registration behind `invoker_of_`; C++, Python, Go and Swift keep theirs ("Amendment, 2026-12-09: the names built from an invoke's type") | Landed |
| 8d | Two documents of one C11 unit (`generate --with-imports`, a set) that write one file-scope identifier: refused as `manifest/c-identifier-collision`, naming both documents, both files and what each declares the name as, read off the files the unit writes (`c_unit_names`); no name changes, and two documents whose names begin alike and never meet are generated ("Amendment, 2026-12-09: two documents of one C unit (step 8d)") | Landed |
| 8e | A function of the Swift standard library the Swift generator calls (`print`, `min`, `abs`, `precondition`, `preconditionFailure`, `sequence`, `fatalError`) is written `Swift.<name>`, apart from a member or a local a document names; nothing is refused ("Amendment, 2026-12-09: a function of the Swift standard library (step 8e)") | Landed |

The tests, each of which reads the generator's names from the generator:

- `a_variables_member_is_no_member_the_generator_gives_a_machine` and
  `a_variables_reader_is_no_member_the_generator_gives_a_machine` (`static_lowering.rs`): D5 and D1 form 3, every
  lane.
- `a_variable_spelled_as_a_member_has_no_reader_where_the_two_would_meet` (`static_lowering.rs`) and
  `a_variable_spelled_as_another_variables_member_is_read_only_where_they_are_apart` (the file below): D7.
- `a_rust_policy_declares_each_member_once_whatever_the_variables_are_named`
  (`sce-build/tests/a_static_datamodel_holds_every_variable_to_a_type.rs`): every name the generator gives a Rust
  policy is declared as a variable, the machine is generated, and its syntax tree declares each field and each
  function as many times as the tree of a machine whose variables are named for nothing.
- `every_backend_takes_a_variable_named_as_a_member_any_generator_gives` (the same file): every lane passes a
  document whose variables are the names every lane's generator gives. It does not compile what the other six
  lanes write; for them the separation is the one D5 proves on the model, and the fixture is compiled by each
  lane's own suite once its committed tree is generated again. Which of those names one document declares
  together is D9's rule, asked of the generator (`name_folds::Apart`), not a filter of the test's.
- `every_backend_refuses_the_same_two_variables_for_their_folds` (the same file): D9 on the same names. Each
  generator's name that the rule refuses beside another's (`sessionId` beside `session_id`) is declared after
  it, and `check` and every lane refuse the document under the one code, on the later declaration.
- `no_backend_spells_two_variables_the_folds_keep_apart_as_one` and
  `no_backend_names_two_aliases_the_folds_keep_apart_by_one_type` (`static_lowering.rs`),
  `no_backend_spells_two_acts_or_two_arguments_the_folds_keep_apart_as_one` (`native_action.rs`): D9 the other
  way round, each lane's spelling held to the folds. The rule's own cases are the tests of
  `sce-build/src/name_folds.rs`.
- `no_backend_spells_two_variants_the_folds_keep_apart_as_one_enumerator` (`forge/enum_naming.rs`) and
  `no_backend_spells_two_variants_the_folds_keep_apart_as_one_case` (`forge/composed_lowering.rs`): the same
  for an enum's variants. `two_variants_of_one_<lane>_..._are_refused_where_the_enum_is_read` in the union
  tests of Kotlin, Rust, Swift and Go: a union over an enum of such a pair is refused at the enum, under the one
  code.
- `a_procedure_takes_every_name_its_template_gives_as_a_name_of_the_document`
  (`sce-build/tests/a_rust_procedure_dispatches_by_flat_ifs.rs`): D10. Every field, function, parameter and
  local the Rust procedure template writes, read off the template, is given to a catalog procedure as an
  internal datum, as an input and as a helper; each is refused by name before generation or generates a struct,
  an `impl` and an `execute` that declare each name once. `the_procedure_template_names_nothing_in_the_variables_prefix`
  (the same file) is D5 for that template.
- `a_cpp_procedure_takes_every_name_its_template_gives` and its five like, for Go, Kotlin, C11, Python and Swift
  (`sce-build/tests/a_procedure_holds_what_its_document_names_under_the_variables_prefix.rs`): step 6b. Every
  identifier the lane's procedure template writes in its code, read off the template, and the names the
  runtime's base holds are given to a catalog procedure as an internal datum, as an input and as a helper, and
  to a decision tree as an input. Each is refused where the document is validated, or generates code whose
  identifiers are the catalog procedure's, as often, with the member, the setter and the named parameter of the
  one name exchanged. The `…_holds_its_data_and_helpers_under_the_prefix` tests of the same file read the
  spellings off a catalog procedure, and `an_initial_value_reads_an_input_where_the_backend_holds_it` the three
  lanes whose initial value reaches an input.
  `a_procedure_holds_a_name_as_a_static_machine_holds_a_variable`,
  `no_procedure_template_names_anything_in_the_variables_prefix`,
  `no_backend_holds_two_procedure_members_the_folds_keep_apart_in_one`,
  `a_named_parameter_is_shifted_off_the_names_the_wrapper_binds` and
  `a_parameter_a_caller_may_name_is_none_the_wrapper_binds_itself` (`forge/generator.rs`): the member against
  `StaticTarget::field_name` on all seven lanes, D5 for each lane's template, D9 the other way round, and the two
  wrappers. `two_members_of_one_procedure_are_refused_whichever_element_declares_them` (`name_folds.rs`) and
  `two_variables_that_would_share_a_setter_are_refused_when_the_document_is_validated`
  (`sce-build/tests/a_swift_procedure_unit.rs`): the rule on a procedure's members.
- `a_rust_unit_takes_every_name_its_templates_give_for_an_alias` and its six like, for C++, Kotlin, Go, Python,
  C11 and Swift (`sce-build/tests/a_held_import_is_a_member_under_the_variables_prefix.rs`): step 6c. Every
  identifier the lane's procedure template and validator template write, and the names the runtime's base
  holds, are given to a catalog procedure and a catalog validator as the alias of the codec each imports. Each
  is refused where the document is validated, or generates code whose identifiers are the catalog document's,
  as often, with the member and the two names built from the alias exchanged, and with a reader only where no
  function of the generated type has the reader's name. `a_procedure_holds_the_unit_of_a_codec_under_the_prefix_on_every_backend`,
  its twin for a filter and `a_validator_holds_the_unit_of_an_import_under_the_prefix_on_every_backend` read the
  spellings off the catalog; `an_input_spelled_as_the_member_of_a_held_unit_is_read_as_the_input` gives a
  validator an input `v_frame` or `vFrame`; `a_host_reads_a_held_unit_by_its_alias_where_it_did_before` and
  `no_reader_is_written_under_a_name_the_type_already_has` are the reader.
  `a_held_import_is_a_member_under_the_prefix_read_through_its_holder`,
  `no_validator_template_names_anything_in_the_variables_prefix`,
  `a_reader_is_withheld_for_every_function_a_unit_has`,
  `a_go_validators_reader_is_an_exported_name_the_validator_has_not` and
  `a_python_property_is_withheld_for_every_name_the_class_has` (`forge/generator.rs`): the member and its
  holder on all seven lanes, D5 for a validator's template, and the lists a reader is withheld for against the
  templates. `the_names_a_generated_procedure_keeps_for_itself_are_the_ones_its_output_shows`
  (`sce-build/tests/a_python_kind_keeps_an_authors_names_apart_from_its_own.rs`) holds
  `PYTHON_PROCEDURE_PUBLIC_METHODS` to the runtime's base class.
  `an_import_alias_is_a_member_of_a_procedure_and_an_alias_of_any_document` (`name_folds.rs`): the rule.
- `a_name_built_from_an_invokes_id_ends_in_the_id_behind_a_half_of_its_own` (`reader_names.rs`) and
  `a_c11_machine_holds_invokes_whose_ids_differ_by_a_word_the_generator_writes`
  (`sce-build/tests/a_static_datamodel_holds_every_variable_to_a_type.rs`): step 8. The first reads every
  lane's templates; the second generates a C11 machine of four invokes whose ids are one id and that id with
  each word C11 wrote behind it, and counts the declarations of each member.
- `the_rust_engine_has_no_function_a_typed_completion_is_named`,
  `no_member_of_a_cpp_or_kotlin_machine_is_named_as_a_typed_completion` and
  `a_c11_machine_holds_every_name_of_its_typed_interface_once`
  (`sce-build/tests/a_typed_host_invoke_is_named_apart_from_its_engine.rs`): step 8b. One document types an
  invoke of every id that once spelled a name its engine or its machine has, read off the Rust runtime, the
  members of the C++ and Kotlin machines and the fixed names of C11; each lane's interface is rendered from it,
  and no name of it is a fixed name, no fixed name or other shape is one a shape spells, and C11 declares each
  type and defines each function once.
- `a_c11_machine_holds_the_names_built_from_an_invokes_type_apart` and
  `no_registration_of_a_typed_invoker_is_a_function_its_engine_has` (the same file), and
  `distinct_types_have_distinct_identifiers_in_every_case` (`model.rs`): step 8c.
- `a_state_and_an_enum_variant_spelled_as_one_constant_are_refused` and its two neighbours
  (`sce-build/tests/no_two_documents_of_a_c_unit_write_one_identifier.rs`): step 8d.
- `a_rust_machine_writes_a_location_only_to_the_member_of_its_variable`
  (`sce-build/tests/a_static_datamodel_holds_every_variable_to_a_type.rs`): two variables named as fields of the
  policy, written by an `<assign>` and a `<send idlocation>`, beside a twin named for nothing; the policy's own
  fields are written as often in both. With the two tests named in "The arms nothing reached", it is what stands
  where the removed arms were.
- `the_interpreter_takes_a_variable_named_as_anything_a_generator_or_its_lowering_names`
  (`sce-build/tests/a_static_datamodel_holds_every_variable_to_a_type.rs`): D11 on the names of the tests above.
  Every name any lane's generator gives, and the names the lowering once kept, are variables counted up through
  the library; the document is lowered, the installing `<data>` has no variable's id and each write reads the
  variable by its own name.
- `nothing_the_lowering_binds_beside_the_variables_is_a_name_a_document_can_give`
  (`sce-build/tests/a_static_datamodel_lowers_for_the_interpreter.rs`): D11 read from what the lowering writes.
  Over every fixture that lowers, each parameter and each `var` of a lowered statement or expression holds a
  `$`. The fixtures are found by what they declare.
- `every_name_written_into_the_scripts_scope_holds_a_dollar`,
  `a_variable_may_take_a_name_the_lowering_once_kept` and
  `the_installer_takes_an_id_the_document_writes_nowhere` (`forge/static_js.rs`),
  `a_local_may_be_named_as_the_library_was_and_as_an_object_of_the_language` (`forge/static_js_algorithm.rs`):
  the constants, each old name as a variable, and the installing id.
- `nothing_the_lowering_writes_reads_an_object_of_the_language_by_its_name`
  (`sce-build/tests/a_static_datamodel_lowers_for_the_interpreter.rs`): step 5b (i), read from what the lowering
  writes. Over every fixture that lowers, an expression reads a name of the script's scope (the constructors and
  functions of ECMA-262's global object, `console`, `In`) only as a variable the document declares or a name
  the expression binds; what the installer writes beside the library reads none; and the library reads each one
  as a parameter and is called with the objects of those names.
- `the_library_is_handed_the_objects_of_the_language_and_holds_those_the_lowered_text_reads`,
  `a_variable_may_be_named_as_an_object_of_the_language` and
  `a_document_that_declares_no_data_is_given_the_installer` (`forge/static_js.rs`): the library's parameters
  against its call and against `HELD_*`; variables `Math`, `String`, `Number`, `BigInt` and `Error` lowered,
  the installer first; a document with no `<data>`.
- `AVariableMayBeNamedAsAnObjectOfTheLanguage`
  (`tests/integration/AStaticDatamodelRunsLoweredUnderTheInterpreterTest.cpp`): the same five variables run
  under the engine: a division, a sum past its type, an ordering of two 64-bit variables and `In()`.
- `a_name_the_interpreter_holds_as_written_is_no_word_ecmascript_reserves` (`scxml_identifier.rs`),
  `the_interpreter_is_asked_of_the_document_it_runs` (`reader_names.rs`) and
  `a_variable_named_as_a_word_ecmascript_reserves_is_refused_the_same_for_every_backend`
  (`sce-build/tests/a_static_datamodel_holds_every_variable_to_a_type.rs`): step 5b (ii). `check` and every lane
  refuse the document under the one code, naming `ecmascript`.
- `a_static_variables_id_does_not_begin_with_an_underscore` (`scxml_identifier.rs`) and
  `a_variable_named_as_the_system_names_is_refused_the_same_for_every_backend` (the same file as above): step
  5b (iii), the five system variables and an id of the processor's shape.
- `AVariableMayTakeANameTheLoweringOnceKept`
  (`tests/integration/AStaticDatamodelRunsLoweredUnderTheInterpreterTest.cpp`): the one of these that runs the
  engine. Variables named `SceStatic`, `SceStaticInstalled`, `SceTurn`, `sceWrote` and `sceOutcome` are
  counted, appended to and read back, with the library beside them.
- `AComposedQuestionReadsTheObjectsTheEngineHolds` and `TheEnginesOwnScriptReadsTheObjectsItHolds`
  (`tests/engine/ScriptLanguageSeamTest.cpp`): step 5c on QuickJS. With `JSON` and `Array` globals of the
  session, the dialect's two questions answer and the bare one fails; with `Object`, `Proxy`, `Error`,
  `String` and `console` globals before the system variables and the first event are set up, `_event` is
  built and a write of `_sessionid` or `_event.name` is refused with the read-only variable's own error.
- `AVariableMayBeNamedAsAnObjectTheEngineReads`
  (`tests/integration/AStaticDatamodelRunsLoweredUnderTheInterpreterTest.cpp`): step 5c run. Variables named
  `JSON`, `Array`, `Proxy` and `console` are lowered and run; after an event `_event` reads, a list is read by
  `readJson` and written as a `<log>` writes it, and the probe of a `<foreach>` answers.
- The cases of the group `library-names` (`tests/ecmascript/ecma262_semantics.json`, and their rows in
  `ecma262_emitted_lua.json`): step 5c on the Lua runtime, on every reader of the table. With variables named
  `string`, `table`, `math`, `type`, `tostring`, `tonumber`, `pairs`, `ipairs`, `select`, `error`,
  `setmetatable`, `getmetatable`, `rawequal`, `rawget`, `next`, `pcall` and `rawset`, `%`, `Math`, `join`,
  `push`, `JSON`, `+` on a string, `==`, `typeof`, `Object.keys`, `concat`, ToBoolean and `parseInt` answer
  as ECMA-262 says.
- `TheLuaEngineReadsTheLibraryTheRuntimeHolds` (`tests/engine/ScriptLanguageSeamTest.cpp`) and
  `a_variable_named_like_the_library` (`backends/rust/lua/tests/`, `backends/go/lua/`,
  `backends/python/tests/ecmascript/`): step 5c on the Lua engines. With `JSON`, `tostring` and `rawset`
  globals of the session, `JSON.stringify` composed by the lane and `read_json` answer, a new global is written,
  and the bare `JSON.stringify` fails.

## Amendment, 2026-12-09: the parameters of a host operation (D13)

- Requested by: a fixture of a link that lends its frame's slot to a duty. The duty `forward` takes an argument
  `user_data`, and the C11 machine generated from it does not compile: the table's member declares
  `void (*forward)(void *user_data, uint16_t source, uint16_t target, const uint8_t *user_data, size_t
  user_data_len)`, two parameters of one name. The document was accepted.
- What each lane writes in the scope of a host operation's parameters, read off `forge/native_action.rs`:
  - C11: the first parameter of an act, which the table's `user_data` is handed back in, and the machine a
    traced thunk reads it as, `sm`;
  - Go: the receiver `a` and the local `arguments` of the traced host, the packages `sce` and `optional`;
  - Kotlin: the local `arguments` of the traced host and `Json`, `SavedValues`, `LinkedHashMap` of its runtime;
    the recorder's `recorded` and the type of its calls, `Call`;
  - C++: the local `arguments` of the traced host (its runtime is read under `::SCE::`, its members end in `_`,
    which no parameter's spelling does);
  - Python: `self` (a word Rust reserves, so refused already) and the `_sce_` names of the traced host;
  - Swift: `SavedValues` and `writeJSON` of its runtime; the recorder's `calls`, read unqualified;
  - Rust: the recorder's `tell`, which a variant's fields, bound by their names, hid, and its `arguments`.
- **D13. A host operation's parameter keeps the document's name; the generator's names beside it are in a space
  of the generator's own, and that space is refused to a parameter.** The space is `sce` and every name whose
  first word is `sce`: `sce_user_data` and `sce_sm` in C11, `sceTraced` and `sceArguments` in Go,
  `sceArguments` and `sceRecorded` in Kotlin, `sceArguments` in C++, `sce_tell` and `sce_arguments` in Rust, as
  the traced Kotlin, Swift and Python hosts already held `sceHost`, `sceTell` and `_sce_host`. The Swift
  recorder reads its calls as `self.calls`. A name of a runtime a body reads unqualified cannot be moved into
  that space, since it is the runtime's name, and a qualified one reads a first word a parameter could be named
  too: the few there are (Go `optional`, Kotlin `Call`, `Json`, `LinkedHashMap`, `SavedValues`, Swift
  `SavedValues`, `writeJSON`) are refused as they are. Either is refused at parse for every backend at once,
  as `validation/reserved-code-identifier` with the reason in the message, where `<sce:arg name>` is written
  (`scxml_identifier::host_operation_parameter`, `native_action::host_parameter_taken`). An argument of a call
  of a seam names its seam's parameter and is not held to this.
- Why not D1's form for a variable: a variable's member is the generator's to name, so it is moved under the
  variables' prefix and nothing is refused (D8). A parameter of a host operation is a name the host writes: the
  parameter of the method a Kotlin, Swift or Python host overrides, which Kotlin and Python callers may name, and
  the field of a recorded call a test compares. Prefixing it would change what every host writes, so the
  document's name is kept and the generator's moves, which is the other textbook form (a reserved spelling, as
  ISO C reserves `_X` to the implementation). D8 is unchanged for every name but a host operation's parameter.
- Tests: `a_c11_act_takes_an_argument_named_as_the_user_data_its_table_hands_back`,
  `a_traced_host_and_a_recorder_hold_their_own_names_apart_from_an_acts_parameters` and
  `a_host_parameter_is_refused_only_where_the_generator_cannot_hold_it_apart` (`forge/native_action.rs`),
  `a_host_acts_parameter_is_no_name_the_generator_gives_beside_it` (`scxml_identifier.rs`). The fixture
  `tests/forge/conformance/link_events/link_events_carrier.scxml` names its argument `user_data`, and its Rust
  and C11 tests hand the host the payload under that name.
- Migration: the generated Go, Kotlin and Swift trees that hold a traced host or a recorder are generated again;
  a C11 host's function takes its table's `user_data` under any name it chooses, so no host changes.

## Amendment, 2026-12-09: a name a C backend writes as a type (D14)

- Requested by: the review of D13. In a C11 or C++ parameter list a parameter's scope begins at its declarator,
  so a parameter a document names `size_t` makes the next parameter's type `size_t` read the parameter: the
  list `(void *sce_user_data, uint16_t size_t, size_t size_t_len)` does not compile. A C++ class member so named
  changes what the type's name means in the rest of the class, which C++ refuses. The document was accepted.
- **D14. A name a generated C11 or C++ translation unit writes unqualified as a type is a name those two
  backends reserve**, refused where the document declares it, as `validation/reserved-code-identifier`, a
  variable, an argument and a field alike, by the path every reserved word takes (`reader_names::is_reserved_word`
  and `reserved_in`). The message says it is the name of a type the generated code writes, and no keyword.
- The set is read from the generator, never listed (`reader_names::c_type_names`): every C-family template of
  the backend (C11's `c/`, `forge/c/`, `mesh_router/c/` and `_macros/c_*`; C++'s root templates,
  `actions/`, `forge/cpp/`, `mesh/cpp/` and `_macros/cpp_*`), with its comments, literals and template tags
  blanked, and the type each scalar `sce:type` is spelled as (`forge::generator::c_type`, `cpp_type`). A
  name counts when it has a type name's shape (a letter first, `_t` last) and is written where a scope's
  ordinary identifiers are looked up: not after `.`, `->` or `::`, not before `::`, not beside a template
  tag (a name built from the document) and not in the runtime's `sce_` space (D13). Read so on 2026-12-09, it is
  the fixed-width integers, `size_t` and `uintptr_t` on both, and on C11 also `irq_state_t`, `ErrorReason_t`,
  `handed_copy_t`, `handed_value_t` and `host_view_t`. `bool`, `true` and `false` were reserved already.
- Why a refusal and not a separation: a type's name is the C library's or the runtime's, which the generator
  cannot move, and a C or C++ name is looked up in one ordinary namespace per scope; D13 refuses a runtime name
  a body reads unqualified for the same reason. A standard type the output never writes cannot be met by a
  name of the document, and is not refused.
- Counted in the tree on 2026-12-09: no attribute of the 2551 tracked `.scxml` documents, and no document
  written inline in a test, names one of them, so no document changes.
- Tests: `the_c_type_names_are_read_from_what_the_generator_writes` and
  `a_type_name_is_read_where_a_scope_looks_it_up` (`reader_names.rs`),
  `a_name_a_c_backend_writes_as_a_type_is_refused` (`scxml_identifier.rs`), and
  `every_type_name_a_c_output_writes_unqualified_is_held` (`sce-build/tests/reader_names.rs`), which renders
  C11 and C++ machines and holds every type their output writes to the set, so a type an emitter comes to
  write by another path fails by name.

## Amendment, 2026-12-09: what a loop of an algorithm binds (step 5d)

- Requested by: 5b (ii), which left the row open. An algorithm's `<sce:foreach item="debugger" in="xs">` passed
  the reading of the document every lane shares; the Interpreter's lowering refused it
  (`static_js_algorithm::check_name`), Swift refused a word Swift reserves when Swift was generated, and the other
  lanes wrote the name where their function declares a local.
- What a lane writes: the item, and over a map the key (docs/adr/0108, D5), is a local of the function the
  algorithm becomes, declared and read through `forge_local_id`, the spelling its `<sce:var>` and `<sce:param>`
  take, and written as it stands by the lowering for the Interpreter. It is the same kind of name as a variable of
  the algorithm; only the element that declares it differs.
- **The row is the variable's.** `<sce:foreach item>` and `<sce:foreach key>` are code identifiers
  (`SCE_IDENTIFIER_ATTRIBUTES`), refused as `validation/malformed-code-identifier` otherwise, and in an algorithm
  `spellings_of` asks them as it asks a variable of the algorithm (`ALGORITHM_VAR`: snake_case on Rust, Python
  and C11, as written on C++, Kotlin, Go, Swift and the Interpreter). A word one of the eight languages reserves,
  or a type a C backend writes (D14), is refused where the document is read, for every lane, as
  `validation/reserved-code-identifier` naming that language. No code is added and none changes.
- Swift's refusal at generation and `static_js_algorithm::check_name` stay, as the guards a variable of the
  algorithm already had there; no document that is read reaches either.
- Counted on 2026-12-09: 249 `item` and `key` attributes in the tracked files, 81 names, each a code identifier.
  The one reserved word among them was the lowering's own test of `check_name`, which now reads the refusal where
  the document is read. No document changes.
- Tests: `what_a_loop_of_an_algorithm_binds_is_held_as_its_variables_are` (`scxml_identifier.rs`), and
  `a_name_a_loop_binds_is_refused_alike_on_every_backend` with two cases of
  `each_rule_names_the_row_and_column_of_its_attribute`
  (`sce-build/tests/an_algorithm_rule_is_refused_at_the_attribute_that_breaks_it.rs`): `check` refuses the item
  `debugger` for ECMAScript and the key `match` for Rust on every lane that generates algorithms, on the
  attribute's own row.

## Amendment, 2026-12-09: the function the runtime hands an event's data to (step 6d)

- Requested by: "Still shared, a setter", which left it open. Read from the templates and the runtimes, not
  compiled:
  - C++: the template declared `setPendingEventData(std::string)`, which `run_procedure`
    (`sce/forge/ProcedureStateMachine.h`) calls; an input `pendingEventData` has the setter
    `setPendingEventData(<its type>)` beside it, an overload, or one function defined twice where the input is
    text.
  - Rust: the trait `ProcedurePolicy` declared `set_pending_event_data(String)`, and an input
    `pending_event_data` has an inherent setter of that name; Rust kept the two apart, `run_procedure` reaching
    the trait's.
  - Go: the interface `ProcedurePolicy` declared `SetPendingEventData(string)`. A Go procedure has no setter, so
    nothing met it; the contract is the one the other runtimes mirror.
  - Kotlin: the base held the data in `protected var pendingEventData`, whose setter is the JVM method
    `setPendingEventData(String)`. The setter of an input `pendingEventData` of text is the same method, which the
    Kotlin compiler for the JVM rejects as an accidental override.
  - Swift, Python and C11 write the data to a property or a field (`pendingEventData`, `_pending_event_data`,
    `pending_event_data`), which is no setter's name.
- **The function is the generator's, and is named in the generator's space.** A setter a host calls is `set` and
  the author's name on every lane that has one. The function the runtime calls with an event's data is no host's,
  so it takes the first word D13 gave the generator: `sceSetPendingEventData` on C++, `sce_set_pending_event_data`
  on Rust, `SceSetPendingEventData` on Go. A name whose first word is `sce` does not begin with `set`, so no
  setter is spelled as it, whatever the document names. Kotlin's base is the property's only writer and makes its
  setter private, as its `serviceHandler`'s already is, so no JVM method of that name is left to override.
- Why not a refused row: refusing `pendingEventData` for every lane would take a name from the document for a name
  the generator chose, the inverse of D8 and D13. The generator's name moves and the document's stays.
- What the runtime calls on a procedure besides it (`initialState`, `doneData`, `executeEntryActions` and the
  rest) begins with `set` on no lane. `setServiceHandler` is the host's and stays refused as before.
- Tests: `an_input_named_for_the_runtimes_function_has_a_setter_of_its_own`
  (`sce-build/tests/a_procedure_holds_what_its_document_names_under_the_variables_prefix.rs`) generates
  `procedure_security_access` with its input named `pendingEventData` for C++, Rust and Go, counts one setter of
  that name on C++ and Rust and none on Go, and reads the runtime's function under its new name.
  `anInputNamedForTheEventDataHasASetterOfItsOwn` (the Kotlin runtime's `ProcedureStateMachineTest`, a jvmTest)
  declares the text setter beside the base's property, and does not compile while that property's setter is
  protected. `RUST_PROCEDURE_FUNCTIONS` lists the trait's new name
  (`a_reader_is_withheld_for_every_function_a_unit_has`).
- Migration: the goldens of the seven procedures in `tests/forge/expected` (`.h`, `.rs`, `.go`) are generated
  again. `ProcedureStateMachine.h` is an embed input and lands with the manifest it moves. No document changes.

## Amendment, 2026-12-09: the names built from an invoke's type (step 8c)

- Requested by: step 8's "Left open". Read from the renderers of `forge::host_invoker_interface` and the runtimes,
  not generated. A document that types an invoke a host runs is given, for each `type` it types one of, an
  invoker the host implements and a registration; C11 also writes the invoker's table and an adapter. Each was
  spelled from the type folded to snake or Pascal case, and on Rust, Kotlin and C11 the type stood between a half
  and a tail other names have:
  - Rust and Kotlin: `register_<type>_invoker`, `register<Type>Invoker`, a function of the engine and a member of
    the machine that extends it, where the engine's own `register_mesh_rpc_invoker`, `registerMeshRpcInvoker`
    stand. An `<invoke type="mesh-rpc">` the host serves was given the engine's function.
  - C11: `<machine>_<type>_invoker_t`, its tag `_s`, `<machine>_<type>_invoker_adapter` and
    `<machine>_register_<type>_invoker`, in the one namespace that holds the names built from an invoke's id and
    from a link's name. The adapter of `complete-invoke-q` was the completion of `<invoke id="q_invoker_adapter">`
    (`<machine>_complete_invoke_q_invoker_adapter`); the registration of `link-sender-x` was the registration of
    the sender of a link `x_invoker` (`<machine>_register_link_sender_x_invoker`); the registration of
    `mesh-rpc` was the machine's own.
  - Every lane: the fold made `camera-v1`, `camera_v1` and `camera.v1` one name, so a document that typed
    invokes of two of them declared one invoker and one registration twice. A type that holds a character no
    identifier holds (`:`) gave no identifier at all.
- **The rule of step 8, across kinds.** A name built from a document name is a half of its kind, the name's
  spelling and a tail of its kind; a fixed name is a shape with no name. For any two shapes written into one
  namespace, whatever kinds they are of (an invoke's id, an invoke's type, a link's name, a fixed name), it may
  not be that one half begins the other and one tail ends the other. The halves are then a prefix code: the half
  says the kind, and the kind's spelling says the name.
- **The type's identifier is distinct for distinct types** (`model::invoke_type_identifier`). A type in lower
  kebab case, every type the tree holds, gives its words joined by `_`, the spelling it always had. Any other
  gives `z0z` followed by its characters, escaped as an escaped invoke id's are (step 8). No plain identifier
  holds a digit followed by a letter, so an escaped one is never a plain one, and it begins with a letter, as a
  lane that writes the type first needs. Two types are never refused for their spelling: a type is the host's
  protocol string, and refusing a pair would take it from the host (D8, D13).
- **What moves.** Rust and Kotlin write the registration behind a half no function of either engine begins
  with: `register_invoker_of_<type>`, `registerInvokerOf<Type>`. C11 writes the table, its tag and the adapter
  behind `invoker_of_` (`<machine>_invoker_of_<type>_t`, `_s`, `_adapter`) and the registration as
  `<machine>_register_invoker_of_<type>`. No name C11 builds from another kind or fixes begins with
  `invoker_of_` or `register_invoker_of_`, and neither begins one of those. The constants are
  `REGISTRATION_HALF`, `REGISTRATION_HALF_CAMEL` and `C11_INVOKER_HALF`, which the renderers and the tests read.
- **What stays.** C++ keeps `register<Type>Invoker`: its static engine registers through `registerInvoker` alone.
  Python keeps `register_<type>_invoker`, a function of the generated module, where the engine's
  `register_mesh_rpc_invoker` is a method of another class. Go and Swift name the machine in theirs
  (`Register<Machine><Type>Invoker`). The invoker's own name (`<Machine><Type>Invoker`, `<Type>Invoker`) keeps its
  shape on every lane: its tail is no tail another kind's type has. Each of these changes its spelling only for a
  type outside lower kebab case.
- **Across documents** (C11): a document's names begin with its stem, and an algorithm a machine imports whose
  stem is `<machine>_invoke_<id>` writes `<machine>_invoke_<id>_result_t`, the record of the machine's typed
  invoke `<id>`. A half cannot keep two stems apart where one is the other and `_`; the generator refuses the two
  documents where they write one name (step 8d).
- Tests: `a_c11_machine_holds_the_names_built_from_an_invokes_type_apart` and
  `no_registration_of_a_typed_invoker_is_a_function_its_engine_has`
  (`sce-build/tests/a_typed_host_invoke_is_named_apart_from_its_engine.rs`) read the types off the engines, as
  step 8b reads the ids: every registration a runtime or a machine has, and every name C11 builds behind
  `register_` from another kind, gives a type; `complete-invoke-q` with the invoke `q_invoker_adapter`, the
  three spellings of `camera-v1` and a probe stand beside them. On C11 each type's four names are declared once,
  none is a name every machine has, and the probe type's shapes and the probe id's hold the rule against each
  other and against the fixed names and the prefixes of every other kind; on Rust, Kotlin and C++ each type is
  registered once under a name its engine or machine does not have. `distinct_types_have_distinct_identifiers_in_every_case`
  (`model.rs`) spells the types in every case a lane writes.
- Migration (docs/SCE_CODEC_CONSUMER_MIGRATION.md): a host on Rust, Kotlin or C11 that registers a typed invoker
  calls the new name, and a C11 host declares its table by the new type. The committed Kotlin trees that type a
  host-run invoke are generated again. No document changes.

## Amendment, 2026-12-09: two documents of one C unit (step 8d)

- Requested by: step 8c's "Across documents". C holds the file-scope names of a program in one namespace, and the
  C11 backend keeps one document's names apart from another's by a prefix of the document's name, the module
  prefix C programs use. A prefix does not hold two documents apart where one document's name is the other's and
  a word the generator writes behind it:
  - the machine `sm` writes `SM_STATE_X_0J_MIN_BYTES` for its state `x_0j.min_bytes`, and an enum named
    `sm_state_x_0j` writes the same constant for its variant `min_bytes`;
  - the machine's typed `<invoke id="kid">` writes the record `sm_invoke_kid_result_t` (step 8b), and an
    algorithm named `sm_invoke_kid` that may fail writes its result as the same type.

  The unit did not compile, and the compiler named two lines of generated code, neither of them the author's.
- **No name changes.** The convention is the textbook's for C, and a build catches what it lets through. Holding
  stems apart by rule (a stem may not be another stem and `_`) refuses pairs that write no name in common: `sm`
  and `sm_reading` never meet. So the generator refuses only a name both documents write.
- **The names are read off the files the unit writes** (`sce-build/src/c_unit_names.rs`), not gathered from the
  generator. A C11 unit's names are written by some seventy templates and the renderers of the forge kinds; a
  list kept beside them would be one more place a new name has to be entered, and a name left out of it would be
  let through. The text is what the compiler reads. The reader takes each file's directives and its declarations
  at file scope, and holds:
  - every header against every other, since a program may include any two;
  - each source file against the headers it includes, so a `static` function is held only where it is seen;
  - every definition the link joins (a function or an object neither `static` nor `inline`) against every other.

  What C lets be written twice is no collision: a macro defined again with the same replacement, a type defined
  again as the same type, a declaration that defines nothing, and a definition two documents write under one
  `#ifndef` guard of its own (the shared structures and build macros every header carries). Under that guard the
  name is still held against the same name written outside it. Two include guards of one name always collide.
- **The refusal** is `manifest/c-identifier-collision`, placed on the later document with the earlier one as its
  related site, as `manifest/artifact-path-collision` is: the identifier, what each file declares it as, both
  files and both documents. The author renames one of the two documents, or the state id, invoke id or declared
  name the identifier is spelled from.
- **Where it is asked.** `compile_scxml_with_imports` and `compile_set` (`orchestrate`, `check`) before any file
  is written, and `generate --with-imports` after the run has written its files, as it refuses a second writer of
  a path. A build that generates each document by a run of its own is not held to it across its documents: no
  run of it sees the unit.
- Tests: `a_state_and_an_enum_variant_spelled_as_one_constant_are_refused`,
  `a_typed_invokes_record_and_an_algorithm_of_its_name_are_refused` (an algorithm named as the record, since a C11
  algorithm declares no result type of its own after docs/adr/0175, D11) and
  `documents_whose_names_begin_as_the_machines_and_never_meet_them_are_generated`
  (`sce-build/tests/no_two_documents_of_a_c_unit_write_one_identifier.rs`) compile each set for C11 and read the
  identifier from the generator's own spelling (`to_c11_upper_ident`, `variant_ident`, `c11_record_stem`). The
  reader's own cases (`c_unit_names.rs`) take each rule of C above and its exception.
- Migration: none for a set that compiled. A set two of whose documents write one identifier, which did not
  compile, is refused by the generator. No name changes and no committed tree changes.

## Amendment, 2026-12-09: a function of the Swift standard library (step 8e)

- Requested by: the audit that followed step 8d, of the lanes the tests of "a name the generated code spells" do
  not read whole: the names Kotlin, Swift, Go and Python fix (their reserved words and the functions and types
  of their standard libraries) against the names a document gives. Read from the templates and the emitters, not
  generated. One lane writes such a name where a name of the document can hide it:
  - Swift looks a name up in the innermost scope that declares it, and a member of a type is nearer than the
    module: inside a class with a property `print`, `print("x")` calls the property, which the compiler refuses
    ("cannot call value of non-function type"). The generator wrote seven functions of the Swift module bare:
    `print` (a `<log>`), `min` (the next deadline of the children), `precondition` and
    `preconditionFailure` (the machine, its script session, its test component, a proven read of a union, a
    case no path reaches, a recording host's input), `abs` (a validator's rate of change), `sequence` (a
    bounded collection's walk) and `fatalError` (a procedure's helper the host has not set).
  - The document names what is nearer: a published variable of a `sce-static` machine is read through a
    property of its own spelling, a variant of a union is a case of the enum and a property of it, an input of a
    validator is a parameter of `validate`, and an input of a recording host is a method. A machine whose
    variable is `print` and which logs, a validator whose input is `abs`, and a union with a variant
    `preconditionFailure` were accepted and did not compile.
- **The generator writes the module before the name**, `Swift.print`, `Swift.preconditionFailure`, as the
  expression lowering already wrote `Swift.min` and `Swift.max`. The module's own name holds the function apart
  from every name a document gives, so nothing is refused and no name of a document moves (D8). The set is the
  functions the Swift module declares at its scope, which the language fixes.
- **What the other lanes do, read the same way.** None of them has the fault:
  - Kotlin resolves a call by levels and passes over a property that cannot be called, and its readers are
    properties; a local of a forge kind is held by `a_kotlin_kind_keeps_an_authors_names_apart_from_its_own`.
  - Go reaches a method or a field only through its receiver, so neither hides a predeclared function; a local
    of a forge kind is escaped (`go_local_spelling`) and held by `a_go_kind_keeps_an_authors_names_apart_from_its_own`.
  - Python reaches an attribute only through `self`; a local is escaped by a shift (`python_local_spelling`),
    held by the two Python oracles that run what they generate.
  - A reserved word of any of the four is refused where the document declares it
    (`validation/reserved-code-identifier`, `reader_names::is_reserved_word`).
  - Swift's own locals that begin with a capital, which would hide a type, are escaped already
    (`swift_local_spelling`).
- **Left open.** No Swift oracle compiles a forge kind with every name renamed, as the Go, Kotlin and Python
  oracles do; the template and emitter reads below stand where Swift is concerned, and a call of a function
  the Swift runtime modules declare at their scope (`SceForgeRuntime`, `SceRuntime`) is not read: none is
  written bare today.
- Tests: `no_swift_template_calls_a_function_of_the_standard_library_bare`,
  `no_swift_emitter_calls_a_function_of_the_standard_library_bare`,
  `a_machine_reads_a_variable_named_as_a_library_function_beside_the_call_of_it` and
  `a_validators_input_named_abs_is_read_beside_the_distance_it_keeps`
  (`sce-build/tests/a_swift_unit_calls_the_standard_library_by_its_module.rs`).
- Migration: the committed Swift trees are generated again. No document and no host changes.

## Amendment, 2026-12-09: the objects of the language under the Lua runtime (step 5e)

- Requested by: step 5c's last paragraph. Read from the frontend (`sce-build/src/ecmascript`), not generated. The
  emitter decided from the spelling alone: every `Math`, `JSON` and `Object` was the namespace, and `Array` after
  `instanceof` was the constructor. A document that declares one of those names as a variable (`<data id="Math">`,
  `<assign location="JSON">`, `<foreach item="Object">`, a script's `var Math`), or a function whose parameter is
  one, had its references:
  - written in Lua's library: `Math.PI` read `_sce_engine.math.pi`, not the variable;
  - asked the namespace's vocabulary: `Math.TAU`, `JSON.serialize(x)` and `Math` alone were refused, and
    `Object()` as a namespace no call reaches;
  - and answered as the constructor: `x instanceof Array` was `_isArray(x)` against a document's `Array`.

  Under the Interpreter the same document reads its variable (5b (i)), so one document answered two ways.
- **The objects are ordinary globals.** ECMA-262 makes `Math`, `JSON` and `Object` writable properties of the
  global object. The Lua runtime installs all three as globals of those names and holds each under `_sce_engine`
  too: `json_builtins.lua` `JSON`, `ecma_semantics.lua` `Object` and now `Math`, a table of the eight constants
  and seventeen functions the frontend lowers, each computed as the frontend lowers it (`Math.pow` is `^`,
  `Math.round` is `_scxml_round`). A variable of one of those names replaces the global, as it does in ECMAScript.
- **Name resolution proves, the emitter consumes.** `resolve::expression` and `resolve::script` answer, beside
  their refusals, which references are provably the language's object (`resolve::LanguageObjects`), and
  `lua::emit_value`, `emit_condition` and `emit_script` take that answer. A reference is proved when three facts
  hold:
  - no function around it binds the name (a parameter, a `var`, a function's own name);
  - the document declares none of it (`DocumentScope::binds`: the names a document or a caller declares, apart
    from those SCE installs);
  - the source being lowered writes none of it, anywhere in it (an assignment, an update, a `for-in` variable),
    since a later turn of a loop or a later run of the chunk reads what the write left.

  The emitter writes a proved reference in Lua's library and asks the vocabulary's refusals of it alone. Any other
  reference is an ordinary read of the name, which is the runtime's global until something replaces it, so no flow
  of the document is followed: the read answers what is there.
- **`instanceof`.** Only a reference proved to be the language's `Array` is answered (`_isArray`). A document's
  own `Array` is a value, and `x instanceof Array` against it is refused as the construct it is, as any other
  right-hand side is. The runtime installs no `Array`.
- **Where no scope is held.** `<assign location>` is lowered with no scope (`to_lua_location`), so nothing in it is
  proved and a reference there reads the global. The sweeps of `ecmascript_semantics.rs` read sources with no
  document and ask with nothing declared (`resolve::language_objects_in_expression`, `language_objects_in_script`),
  the reading they had before.
- **What moves.** A document that declares or writes one of the four names, a function that takes one as a
  parameter, and a source that writes one. None is in the tree: no committed tree and no case of the shared
  ECMA-262 table changes. A refusal such a document met for its variable (`expression/namespace-not-a-value`,
  `expression/namespace-not-callable`, `expression/unsupported-builtin` for a member) is no longer raised.
- Tests: `a_namespace_nothing_replaces_is_written_in_its_own_vocabulary`,
  `a_namespace_the_document_declares_is_its_variable`,
  `a_parameter_named_like_a_namespace_hides_it_inside_its_function`,
  `a_source_that_writes_a_namespace_reads_the_name` and `every_namespace_is_a_global_the_library_installs`
  (`sce-build/tests/ecmascript_identifier_scope.rs`); `a_namespace_read_by_its_name_answers_as_the_namespace_until_replaced`
  (`ecmascript_property_calls.rs`) runs the reads that are not proved on the Lua runtime, before and after a
  document replaces `Math`. `a_language_object_is_proved_before_its_vocabulary.cases` takes away each fact.
- Migration: none. No name a host writes changes, and a document the frontend refused for a variable of one of
  these names now generates.

## Amendment, 2026-12-13: a reader under a script data model on Rust (D6)

- Requested by: the C++ suites on main, which stopped compiling: `WhatAnotherThreadPostsEntersThroughTheInboxAotTest`
  reads `tests/integration/inbox_probe.scxml`'s `<data id="taken">` through `getPolicy().taken()`, and the policy
  had no such function. The C11 drivers of the same machine and of `a_script_machine_owns_each_event_text` read
  `<machine>_taken()` and lost it the same way.
- Cause: the door of host handles (2026-12-06) writes `fn taken` on `<Machine>HostHandles`. D6 asks a Rust
  reader of the policy's own functions (`rust_policy_methods`), and the readers of a `sce-static` variable were
  asked so; `reader_names::assign`, which names the readers under a script data model, still asked `reserved`,
  every function any Rust template declares. It refused `taken` on Rust as a `member-collision`, and since a
  reader exists in every backend or in none, it was withheld from all seven.
- **D6 holds under every data model.** One function, `reader_names::reader_meets_a_member`, answers whether a
  reader lands on a member of the type that holds the machine: on Rust the policy's functions and the `sce_`
  shape, on every other backend `reserved`. `assign` and `reader_is_taken` both ask it.
- What moves: a variable under a script data model whose name only some other generated Rust type has as a
  function gets its reader again in every backend (`taken`, `flush`, `end_run` and `machine_end` of the door,
  among others). No refusal another backend makes changes. Of the tracked documents under a script data model,
  the ones that declare `taken` are the only ones that move, and no committed generated tree holds one of them.
- Tests: `a_rust_reader_meets_the_policys_functions_and_no_other_types` (`reader_names.rs`);
  `a_variable_named_as_a_function_of_another_rust_type_keeps_its_reader`, which generates the C++, Rust and C11
  of `inbox_probe.scxml` and reads each reader in it, and `every_function_a_rust_policy_defines_is_one_a_reader_is_asked_of`,
  which holds every function a rendered Rust policy defines to the set D6 asks (`sce-build/tests/reader_names.rs`).
